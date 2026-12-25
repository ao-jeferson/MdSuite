use async_trait::async_trait;
use axum::extract::DefaultBodyLimit;
use ipp_printer_app::{
    default_state_path, DeviceBackend, DiscoveredDevice, JobFailure, JobOutcome, PrinterConfig,
    PrinterRegistry, Server, ServerOptions,
};
use printer_core::{
    ipc::{private_agent_socket_path, read_response, write_request_parts},
    OutputMode,
};
use std::{
    fs, io,
    os::unix::{
        fs::{FileTypeExt, MetadataExt},
        net::UnixStream,
    },
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

const MAX_JOB_BYTES: usize = 256 * 1024 * 1024;
const MAX_IPP_ENVELOPE_BYTES: usize = 64 * 1024;
const LISTEN_HOST: &str = "127.0.0.1";
const LISTEN_PORT: u16 = 8631;

struct VirtualPrinterBackend;

#[async_trait]
impl DeviceBackend for VirtualPrinterBackend {
    async fn list(&self) -> Vec<DiscoveredDevice> {
        ["report", "source"]
            .into_iter()
            .map(|variant| DiscoveredDevice {
                info: format!("Markdown Virtual Printer ({variant})"),
                uri: format!("mdvp://{variant}"),
                device_id: format!("MFG:Markdown Virtual Printer;MDL:{variant};"),
            })
            .collect()
    }

    fn driver_for_device(&self, _device_id: &str, device_uri: &str) -> Option<String> {
        device_uri
            .strip_prefix("mdvp://")
            .filter(|variant| matches!(*variant, "report" | "source"))
            .map(str::to_owned)
    }
}

fn printer_config(
    name: &str,
    _info: &str,
    driver: &str,
    uri: &str,
    device_id: &str,
) -> Option<PrinterConfig> {
    let display_name = match driver {
        "report" => "Markdown Virtual Printer (Report)",
        "source" => "Markdown Virtual Printer (Markdown source)",
        _ => return None,
    };
    Some(PrinterConfig {
        name: match driver {
            "report" => "mdvp_report".into(),
            "source" => "mdvp_source".into(),
            _ => name.to_owned(),
        },
        display_name: display_name.to_owned(),
        driver_name: driver.to_owned(),
        make_and_model: "Markdown Virtual Printer".into(),
        device_id: device_id.to_owned(),
        device_uri: uri.to_owned(),
        dpi: 300,
        printhead_width_dots: 2480,
        media_names: vec!["iso_a4_210x297mm".into(), "na_letter_8.5x11in".into()],
        media_sizes: vec![[21_000, 29_700], [21_590, 27_940]],
        media_size_min: [0, 0],
        media_size_max: [0, 0],
        darkness: 100,
        document_formats: vec![
            "application/pdf".into(),
            "text/plain".into(),
            "text/markdown".into(),
        ],
    })
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> io::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .try_init()
        .ok();

    let listener = tokio::net::TcpListener::bind(format!("{LISTEN_HOST}:{LISTEN_PORT}")).await?;
    let _save_agent = start_save_agent()?;
    let registry: PrinterRegistry = Arc::new(parking_lot::RwLock::new(Vec::new()));
    let backend = Arc::new(VirtualPrinterBackend);
    let state_path = state_path();
    Server::bootstrap_printers(&registry, backend.as_ref(), &state_path, printer_config).await;

    log::info!(
        "Starting loopback-only IPP printer at http://{LISTEN_HOST}:{LISTEN_PORT}; mDNS is disabled"
    );
    log::info!(
        "Use the report queue for formatted output and the source queue for Markdown source"
    );
    let app = Server::router(ServerOptions {
        host: LISTEN_HOST.into(),
        port: LISTEN_PORT,
        printers: registry,
        device_backend: backend,
        print_job: Arc::new(|ctx, document, _copies| {
            Box::pin(async move {
                if document.len() > MAX_JOB_BYTES {
                    return JobOutcome::Failed(JobFailure::other(
                        "print job exceeds the 256 MiB processing limit",
                    ));
                }
                if ctx.is_canceled() {
                    return JobOutcome::Failed(JobFailure::other("print job was canceled"));
                }

                let mode = if ctx.printer_name == "mdvp_source" {
                    OutputMode::MarkdownSource
                } else {
                    OutputMode::Formatted
                };
                let content_type = ctx.document_format;
                let mode = u8::from(mode == OutputMode::MarkdownSource);
                let title = document_title(ctx.job_name.as_deref());

                match tokio::task::spawn_blocking(move || {
                    submit_job(&document, &content_type, mode, &title)
                })
                .await
                {
                    Ok(Ok(())) => JobOutcome::Completed,
                    Ok(Err(error)) => {
                        log::warn!("IPP print job failed: {error}");
                        JobOutcome::Failed(JobFailure::other(error.to_string()))
                    }
                    Err(error) => {
                        log::error!("IPP job worker stopped: {error}");
                        JobOutcome::Failed(JobFailure::other("print job worker stopped"))
                    }
                }
            })
        }),
        media_change: None,
        state_path,
        advertise_mdns: false,
    })
    .layer(DefaultBodyLimit::max(
        MAX_JOB_BYTES + MAX_IPP_ENVELOPE_BYTES,
    ))
    .layer(tower::limit::ConcurrencyLimitLayer::new(2));
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
}

/// The printed document's name without its file extension.
fn document_title(job_name: Option<&str>) -> String {
    let name = job_name.unwrap_or("Markdown").trim();
    match name.rsplit_once('.') {
        Some((stem, extension))
            if !stem.is_empty()
                && (1..=8).contains(&extension.len())
                && extension.chars().all(|c| c.is_ascii_alphanumeric())
                && extension.chars().any(|c| c.is_ascii_alphabetic()) =>
        {
            stem.to_owned()
        }
        _ => name.to_owned(),
    }
}

fn submit_job(document: &[u8], content_type: &str, mode: u8, title: &str) -> io::Result<()> {
    if document.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "print job is empty",
        ));
    }
    let uid = unsafe { libc::getuid() };
    let instance_id = std::process::id();
    let socket = private_agent_socket_path(uid, instance_id);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match UnixStream::connect(&socket) {
            Ok(mut stream) => {
                stream.set_read_timeout(Some(Duration::from_secs(15 * 60)))?;
                stream.set_write_timeout(Some(Duration::from_secs(2 * 60)))?;
                write_request_parts(&mut stream, content_type, title, mode, document)?;
                return read_response(&mut stream);
            }
            Err(error) => {
                if Instant::now() >= deadline {
                    return Err(io::Error::new(
                        io::ErrorKind::NotConnected,
                        format!("cannot reach the private user-session save dialog: {error}"),
                    ));
                }
            }
        }
        thread::sleep(Duration::from_millis(50));
    }
}

struct SaveAgent(Child);

impl Drop for SaveAgent {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start_save_agent() -> io::Result<SaveAgent> {
    let current_exe = std::env::current_exe()?;
    let agent_path = current_exe
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("mdvp-agent");
    let uid = unsafe { libc::getuid() };
    let instance_id = std::process::id();
    let socket = private_agent_socket_path(uid, instance_id);
    let mut child = Command::new(agent_path)
        .arg(format!("--private-ipp={instance_id}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(metadata) = fs::symlink_metadata(&socket) {
            if metadata.file_type().is_socket()
                && metadata.uid() == uid
                && metadata.mode() & 0o777 == 0o600
            {
                return Ok(SaveAgent(child));
            }
        }
        if let Some(status) = child.try_wait()? {
            return Err(io::Error::other(format!(
                "Markdown Virtual Printer save agent exited before starting ({status})"
            )));
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "timed out waiting for the private save agent",
            ));
        }
        thread::sleep(Duration::from_millis(50));
    }
}

async fn shutdown_signal() {
    use tokio::signal::unix::{signal, SignalKind};

    let mut terminate = signal(SignalKind::terminate()).expect("install SIGTERM handler");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {},
        _ = terminate.recv() => {},
    }
}

fn state_path() -> PathBuf {
    let state = default_state_path("markdown-virtual-printer");
    if let Some(parent) = state.parent() {
        let _ = fs::create_dir_all(parent);
    }
    state
}

#[cfg(test)]
mod tests {
    use super::document_title;

    #[test]
    fn titles_drop_only_file_extensions() {
        assert_eq!(document_title(Some("Relatório.docx")), "Relatório");
        assert_eq!(document_title(Some("Version 1.2")), "Version 1.2");
        assert_eq!(
            document_title(Some("Hello. World wide")),
            "Hello. World wide"
        );
        assert_eq!(document_title(None), "Markdown");
    }
}

use printer_core::{
    ipc::{private_agent_socket_path, read_request, write_response},
    read_print_job, OutputMode, PrintedDocument,
};
use std::{
    fs, io,
    os::unix::{
        fs::{FileTypeExt, MetadataExt, PermissionsExt},
        net::UnixListener,
    },
    path::{Path, PathBuf},
};

const TEST_OUTPUT_DIR: &str = "MDVP_TEST_OUTPUT_DIR";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let uid = unsafe { libc::getuid() };
    let private_ipp_instance = std::env::args()
        .find_map(|arg| arg.strip_prefix("--private-ipp=").map(str::to_owned))
        .map(|value| value.parse::<u32>())
        .transpose()?;
    let socket = if let Some(instance_id) = private_ipp_instance {
        private_agent_socket_path(uid, instance_id)
    } else {
        socket_path(uid)
    };
    if socket.exists() {
        let metadata = fs::symlink_metadata(&socket)?;
        if !metadata.file_type().is_socket() || metadata.uid() != uid {
            return Err(format!(
                "refusing to replace unexpected socket path {}",
                socket.display()
            )
            .into());
        }
        fs::remove_file(&socket)?;
    }
    let listener = UnixListener::bind(&socket)?;
    let socket_mode = if private_ipp_instance.is_some() {
        0o600
    } else {
        0o666
    };
    fs::set_permissions(&socket, fs::Permissions::from_mode(socket_mode))?;
    eprintln!("Markdown Virtual Printer is listening for local print jobs.");

    for connection in listener.incoming() {
        let mut stream = match connection {
            Ok(stream) => stream,
            Err(error) => {
                eprintln!("CUPS connection failed: {error}");
                continue;
            }
        };
        let mut result = handle_job(&mut stream);
        if let Err(error) = &result {
            eprintln!("Print job was not saved: {error}");
            if private_ipp_instance.is_some() {
                // The person has been told, so the queue has nothing to retry.
                show_error(error);
                result = Ok(());
            }
        }
        let _ = write_response(&mut stream, result);
    }
    Ok(())
}

fn handle_job(stream: &mut std::os::unix::net::UnixStream) -> io::Result<()> {
    let job = read_request(stream)?;
    let mode = match job.mode {
        0 => OutputMode::Formatted,
        1 => OutputMode::MarkdownSource,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unknown output mode",
            ))
        }
    };
    let document = read_print_job(&job.data, &job.content_type, Some(&job.title), mode)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
    let safe_name = safe_filename(&job.title);
    // Lets automated tests print without anyone at the screen.
    if let Some(folder) = std::env::var_os(TEST_OUTPUT_DIR) {
        return save(&document, &PathBuf::from(folder).join(safe_name));
    }
    bring_to_front();
    let Some(path) = rfd::FileDialog::new()
        .set_title("Save Markdown print job")
        .add_filter("Markdown document", &["md"])
        .set_file_name(safe_name)
        .save_file()
    else {
        eprintln!("Saving was canceled.");
        return Ok(());
    };
    save(&document, &path)?;
    eprintln!("Saved Markdown print job to {}", path.display());
    Ok(())
}

/// Write the Markdown file, with its pictures in a folder beside it.
fn save(document: &PrintedDocument, path: &Path) -> io::Result<()> {
    let mut pictures = document.pictures().peekable();
    if pictures.peek().is_none() {
        return fs::write(path, document.markdown(None));
    }
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let folder = free_folder(path, &name)?;
    let folder_name = folder.file_name().unwrap_or_default().to_string_lossy();
    for (index, picture) in pictures.enumerate() {
        fs::write(folder.join(format!("{}.png", index + 1)), picture)?;
    }
    fs::write(path, document.markdown(Some(&folder_name)))
}

/// Create a folder with a name that is not taken, so no file is replaced.
fn free_folder(path: &Path, name: &str) -> io::Result<PathBuf> {
    let mut number = 1;
    loop {
        let suffix = if number == 1 {
            String::new()
        } else {
            format!("-{number}")
        };
        let folder = path.with_file_name(format!("{name}-images{suffix}"));
        match fs::create_dir(&folder) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
            result => return result.map(|()| folder),
        }
    }
}

fn show_error(error: &io::Error) {
    if std::env::var_os(TEST_OUTPUT_DIR).is_some() {
        return;
    }
    bring_to_front();
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Markdown Virtual Printer")
        .set_description(error.to_string())
        .show();
}

/// This process has no window of its own, so its dialogs would open unfocused.
fn bring_to_front() {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
        let main_thread = objc2::MainThreadMarker::new().expect("dialogs run on the main thread");
        let app = NSApplication::sharedApplication(main_thread);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        #[allow(deprecated)] // `activate` alone is ignored for background processes.
        app.activateIgnoringOtherApps(true);
    }
}

fn safe_filename(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.');
    if cleaned.is_empty() {
        "print-job.md".into()
    } else if cleaned.to_lowercase().ends_with(".md") {
        cleaned.into()
    } else {
        format!("{cleaned}.md")
    }
}

fn socket_path(uid: u32) -> PathBuf {
    #[cfg(target_os = "macos")]
    let dir = "/private/tmp";
    #[cfg(not(target_os = "macos"))]
    let dir = "/tmp";
    PathBuf::from(dir).join(format!("mdvp-{uid}.sock"))
}

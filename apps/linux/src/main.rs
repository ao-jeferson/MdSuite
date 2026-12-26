//! The Linux reader: GTK 4 and libadwaita over the shared Markdown engine.

#[cfg(target_os = "linux")]
mod files;
#[cfg(target_os = "linux")]
mod page;
#[cfg(target_os = "linux")]
mod view;
#[cfg(target_os = "linux")]
mod window;

#[cfg(target_os = "linux")]
fn main() -> gtk::glib::ExitCode {
    use adw::prelude::*;

    let app = adw::Application::builder()
        .application_id(window::APP_ID)
        .flags(gtk::gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    app.connect_startup(|app| {
        app.set_accels_for_action("win.open", &["<Control>o"]);
        app.set_accels_for_action("win.open-folder", &["<Control><Shift>o"]);
        app.set_accels_for_action("window.close", &["<Control>w"]);
    });
    app.connect_activate(|app| match app.active_window() {
        Some(window) => window.present(),
        None => window::Reader::show(app, Vec::new()),
    });
    app.connect_open(|app, files, _| {
        window::Reader::show(app, files.iter().filter_map(FileExt::path).collect());
    });
    app.run()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("This reader runs on Linux only.");
}

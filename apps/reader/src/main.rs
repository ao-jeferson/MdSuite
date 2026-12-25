// A release build is a GUI app on Windows, so it must not open a console.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod library;
mod links;
#[cfg(target_os = "macos")]
mod macos;
mod strings;
mod view;

use eframe::egui;

fn main() -> eframe::Result {
    let path = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 760.0])
            .with_min_inner_size([360.0, 300.0]),
        ..Default::default()
    };
    let create: eframe::AppCreator<'_> =
        Box::new(|cc| Ok(Box::new(app::Reader::new(&cc.egui_ctx, path))));
    #[cfg(target_os = "macos")]
    return macos::run(options, create);
    #[cfg(not(target_os = "macos"))]
    eframe::run_native(app::APP_NAME, options, create)
}

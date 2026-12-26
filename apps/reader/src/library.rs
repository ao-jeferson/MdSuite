use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

use eframe::egui::{self, Button, CollapsingHeader, Context, ScrollArea, TextEdit, Ui};

use mdsuite_desktop::library::{file_name, scan, Folder, Scan};
use mdsuite_desktop::strings::Strings;

/// The Markdown files of the folders the person opened.
pub struct Library {
    sources: Vec<PathBuf>,
    tree: Folder,
    truncated: bool,
    scan: Option<Receiver<Scan>>,
    /// Open the first document once the scan ends.
    open_first: bool,
    filter: String,
}

impl Library {
    /// Look for Markdown files in `sources`, which can mix folders and files,
    /// without blocking the window.
    pub fn open(ctx: &Context, sources: Vec<PathBuf>) -> Self {
        let mut library = Self {
            sources,
            tree: Folder::default(),
            truncated: false,
            scan: None,
            open_first: true,
            filter: String::new(),
        };
        library.refresh(ctx);
        library
    }

    fn refresh(&mut self, ctx: &Context) {
        let (sender, receiver) = channel();
        let sources = self.sources.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // The receiver is gone if another folder was opened meanwhile.
            if sender.send(scan(&sources)).is_ok() {
                ctx.request_repaint();
            }
        });
        self.scan = Some(receiver);
    }

    /// Take in a finished scan. Returns the document to open first, if any.
    pub fn poll(&mut self) -> Option<PathBuf> {
        match self.scan.as_ref()?.try_recv() {
            Ok(scan) => {
                self.tree = scan.tree;
                self.truncated = scan.truncated;
            }
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {}
        }
        self.scan = None;
        if std::mem::take(&mut self.open_first) {
            self.tree.first_document().cloned()
        } else {
            None
        }
    }

    /// Returns the file that was clicked, if any.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        strings: &Strings,
        current: Option<&Path>,
    ) -> Option<PathBuf> {
        ui.horizontal(|ui| {
            let refresh = ui.add_enabled(self.scan.is_none(), Button::new("⟳"));
            if refresh.on_hover_text(strings.refresh).clicked() {
                self.refresh(&ui.ctx().clone());
            }
            ui.add(
                TextEdit::singleline(&mut self.filter)
                    .hint_text(strings.filter)
                    .desired_width(f32::INFINITY),
            );
        });
        if self.scan.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(strings.scanning);
            });
        } else if self.tree.is_empty() {
            ui.label(strings.no_files);
        }
        if self.truncated {
            ui.label(strings.truncated);
        }

        let mut clicked = None;
        let filter = self.filter.trim().to_lowercase();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if filter.is_empty() {
                    show_folder(ui, &self.tree, true, current, &mut clicked);
                } else {
                    let mut matches = Vec::new();
                    self.tree.find(&filter, &mut matches);
                    for file in matches {
                        show_file(ui, file, current, &mut clicked);
                    }
                }
            });
        clicked
    }
}

fn show_folder(
    ui: &mut Ui,
    folder: &Folder,
    is_top: bool,
    current: Option<&Path>,
    clicked: &mut Option<PathBuf>,
) {
    for (index, child) in folder.folders.iter().enumerate() {
        CollapsingHeader::new(&child.name)
            .id_salt((index, &child.name))
            .default_open(is_top && folder.folders.len() == 1)
            .show(ui, |ui| show_folder(ui, child, false, current, clicked));
    }
    for file in &folder.files {
        show_file(ui, file, current, clicked);
    }
}

fn show_file(ui: &mut Ui, file: &Path, current: Option<&Path>, clicked: &mut Option<PathBuf>) {
    let button = Button::selectable(current == Some(file), file_name(file)).truncate();
    let response = ui.add_sized([ui.available_width(), 0.0], |ui: &mut Ui| {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(button)
        })
        .inner
    });
    if response.on_hover_text(file.to_string_lossy()).clicked() {
        *clicked = Some(file.to_owned());
    }
}

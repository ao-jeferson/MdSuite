use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

use eframe::egui::{self, Button, CollapsingHeader, Context, ScrollArea, TextEdit, Ui};

use crate::links::is_markdown;
use crate::strings::Strings;

/// Folders that hold installed packages or build output, not documents.
const SKIPPED_FOLDERS: &[&str] = &["node_modules", "target", "__pycache__"];
const MAX_DEPTH: usize = 64;
const MAX_FILES: usize = 20_000;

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

#[derive(Debug, Default, PartialEq)]
struct Folder {
    name: String,
    folders: Vec<Folder>,
    files: Vec<PathBuf>,
}

struct Scan {
    tree: Folder,
    truncated: bool,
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

impl Folder {
    fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.files.is_empty()
    }

    /// The README nearest the top, or else the first file in the list.
    fn first_document(&self) -> Option<&PathBuf> {
        self.files
            .iter()
            .find(|file| file_name(file).to_lowercase().starts_with("readme."))
            .or(self.files.first())
            .or_else(|| self.folders.iter().find_map(Folder::first_document))
    }

    fn find<'a>(&'a self, filter: &str, out: &mut Vec<&'a PathBuf>) {
        for folder in &self.folders {
            folder.find(filter, out);
        }
        let matches = |file: &&PathBuf| file_name(file).to_lowercase().contains(filter);
        out.extend(self.files.iter().filter(matches));
    }
}

fn scan(sources: &[PathBuf]) -> Scan {
    let mut tree = Folder::default();
    let mut left = MAX_FILES;
    for source in sources {
        if source.is_dir() {
            tree.folders.push(scan_folder(source, 0, &mut left));
        } else if is_markdown(source) {
            tree.files.push(source.clone());
        }
    }
    tree.folders.retain(|folder| !folder.is_empty());
    tree.files.sort_by_cached_key(|file| sort_key(file));
    Scan {
        tree,
        truncated: left == 0,
    }
}

/// Unreadable folders are skipped, and links to folders are not followed, so a
/// loop cannot trap the scan.
fn scan_folder(path: &Path, depth: usize, left: &mut usize) -> Folder {
    let mut folder = Folder {
        name: file_name(path),
        ..Folder::default()
    };
    let mut children = Vec::new();
    for entry in std::fs::read_dir(path).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let child = entry.path();
        if kind.is_dir() {
            if depth < MAX_DEPTH && !SKIPPED_FOLDERS.contains(&name.as_ref()) {
                children.push(child);
            }
        } else if is_markdown(&child) && child.is_file() {
            if *left == 0 {
                break;
            }
            *left -= 1;
            folder.files.push(child);
        }
    }
    folder.files.sort_by_cached_key(|file| sort_key(file));
    children.sort_by_cached_key(|child| sort_key(child));
    for child in children {
        if *left == 0 {
            break;
        }
        let child = scan_folder(&child, depth + 1, left);
        if !child.is_empty() {
            folder.folders.push(child);
        }
    }
    folder
}

fn sort_key(path: &Path) -> String {
    file_name(path).to_lowercase()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_markdown_in_subfolders_and_skips_the_rest() {
        let root = std::env::temp_dir().join(format!("mdsuite-library-{}", std::process::id()));
        for file in [
            "b.md",
            "README.md",
            "notes.txt",
            "docs/deep/A.MARKDOWN",
            "node_modules/x/readme.md",
            ".git/y.md",
            "empty/z.txt",
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&root, root.join("docs/loop")).unwrap();

        let found = scan(&[root.clone(), root.join("b.md"), root.join("notes.txt")]);
        let tree = &found.tree.folders[0];
        assert!(!found.truncated);
        assert_eq!(found.tree.files, [root.join("b.md")]);
        assert_eq!(tree.files, [root.join("b.md"), root.join("README.md")]);
        assert_eq!(tree.folders.len(), 1);
        assert_eq!(
            tree.folders[0].folders[0].files,
            [root.join("docs/deep/A.MARKDOWN")]
        );
        assert_eq!(tree.first_document(), Some(&root.join("README.md")));
        let mut matches = Vec::new();
        tree.find("a.mark", &mut matches);
        assert_eq!(matches, [&root.join("docs/deep/A.MARKDOWN")]);
        fs::remove_dir_all(root).unwrap();
    }
}

use std::path::{Path, PathBuf};

use crate::links::is_markdown;

/// Folders that hold installed packages or build output, not documents.
const SKIPPED_FOLDERS: &[&str] = &["node_modules", "target", "__pycache__"];
const MAX_DEPTH: usize = 64;
const MAX_FILES: usize = 20_000;

/// The Markdown files of a folder, without the folders that have none.
#[derive(Debug, Default, PartialEq)]
pub struct Folder {
    pub name: String,
    pub folders: Vec<Folder>,
    pub files: Vec<PathBuf>,
}

pub struct Scan {
    pub tree: Folder,
    /// The scan stopped at the file limit.
    pub truncated: bool,
}

impl Folder {
    pub fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.files.is_empty()
    }

    /// The README nearest the top, or else the first file in the list.
    pub fn first_document(&self) -> Option<&PathBuf> {
        self.files
            .iter()
            .find(|file| file_name(file).to_lowercase().starts_with("readme."))
            .or(self.files.first())
            .or_else(|| self.folders.iter().find_map(Folder::first_document))
    }

    /// Files whose name contains `filter`, which must be in lower case.
    pub fn find<'a>(&'a self, filter: &str, out: &mut Vec<&'a PathBuf>) {
        for folder in &self.folders {
            folder.find(filter, out);
        }
        let matches = |file: &&PathBuf| file_name(file).to_lowercase().contains(filter);
        out.extend(self.files.iter().filter(matches));
    }
}

/// Look for Markdown files in `sources`, which can mix folders and files.
pub fn scan(sources: &[PathBuf]) -> Scan {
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

pub fn file_name(path: &Path) -> String {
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

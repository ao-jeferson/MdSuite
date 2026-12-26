//! What the desktop readers share besides the engine, with no user interface.

pub mod library;
pub mod links;
pub mod strings;
pub mod theme;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use mdsuite_engine::Document;
use strings::Strings;

const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

pub struct OpenFile {
    pub path: PathBuf,
    pub modified: Option<SystemTime>,
    pub document: Document,
}

pub fn load(path: &Path, strings: &Strings) -> Result<OpenFile, String> {
    let modified = modified_time(path);
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_FILE_BYTES {
        return Err(strings.too_large.to_owned());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(OpenFile {
        path: path.to_owned(),
        modified,
        document: mdsuite_engine::parse(&mdsuite_engine::decode(&bytes)),
    })
}

pub fn modified_time(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

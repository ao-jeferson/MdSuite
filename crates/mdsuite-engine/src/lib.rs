//! Shared Markdown engine for MdSuite.
//!
//! Every app in the suite goes through this crate: the reader turns Markdown
//! into a [`Document`] it can draw, and the virtual printer turns extracted
//! print-job text into Markdown with [`format_as_markdown`]. The engine does no
//! I/O, so each app keeps control of files, dialogs, and the network.

mod decode;
mod document;
mod parse;
mod report;

pub use decode::decode;
pub use document::{Align, Block, Document, Heading, Inline, ListItem, Style};
pub use parse::parse;
pub use report::format_as_markdown;

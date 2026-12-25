//! Shared Markdown engine for MdSuite.
//!
//! Every app in the suite goes through this crate: the reader turns Markdown
//! into a [`Document`] it can draw, and the virtual printer turns extracted
//! print-job text into Markdown with [`format_as_markdown`]. The engine does no
//! I/O, so each app keeps control of files, dialogs, and the network.

mod color;
mod decode;
mod document;
mod highlight;
mod parse;
mod report;

pub use decode::decode;
pub use document::{
    Alert, Align, Block, Color, Document, Heading, Inline, ListItem, Style, Token, TokenKind,
};
pub use parse::parse;
pub use report::format_as_markdown;

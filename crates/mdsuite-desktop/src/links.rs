use std::path::{Path, PathBuf};

/// What clicking a link in a document should do.
#[derive(Debug, PartialEq)]
pub enum Target {
    /// Hand over to the browser or mail app.
    Web(String),
    /// Scroll to a heading in the open document.
    Section(String),
    /// Open another Markdown file, optionally at a heading.
    Document(PathBuf, Option<String>),
    /// Anything else, such as a program or an unknown URL scheme. A document
    /// must never be able to launch one.
    Unsupported,
}

pub fn resolve(url: &str, base: &Path) -> Target {
    let lower = url.to_ascii_lowercase();
    if ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
    {
        return Target::Web(url.to_owned());
    }
    if let Some(section) = url.strip_prefix('#') {
        return Target::Section(percent_decode(section));
    }
    let (path, section) = match url.split_once('#') {
        Some((path, section)) => (path, Some(percent_decode(section))),
        None => (url, None),
    };
    match local_path(path, base) {
        Some(path) if is_markdown(&path) => Target::Document(path, section),
        _ => Target::Unsupported,
    }
}

/// Resolve a relative URL or plain path against the document's folder. Returns
/// `None` for other schemes and for network shares, which would make Windows
/// contact a server chosen by the document.
pub fn local_path(url: &str, base: &Path) -> Option<PathBuf> {
    let path = percent_decode(url);
    let has_scheme = path.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    });
    let is_share = path.starts_with(['/', '\\']) && path[1..].starts_with(['/', '\\']);
    if path.is_empty() || has_scheme || is_share {
        return None;
    }
    Some(base.join(path))
}

pub fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| MARKDOWN_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

pub const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown", "mdown", "mkd", "mkdn"];

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| char::from(b).to_digit(16).map(|d| d as u8);
        if let [b'%', high, low, ..] = bytes[i..] {
            if let (Some(high), Some(low)) = (hex(high), hex(low)) {
                out.push(high * 16 + low);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_links_by_kind() {
        let base = Path::new("docs");
        let web = |s: &str| Target::Web(s.to_owned());
        assert_eq!(resolve("https://a.b/c", base), web("https://a.b/c"));
        assert_eq!(resolve("mailto:a@b.c", base), web("mailto:a@b.c"));
        assert_eq!(
            resolve("#instala%C3%A7%C3%A3o", base),
            Target::Section("instalação".into())
        );
        assert_eq!(
            resolve("guia%20b.md#uso", base),
            Target::Document(base.join("guia b.md"), Some("uso".into()))
        );
    }

    #[test]
    fn never_launches_programs_schemes_or_shares() {
        let base = Path::new("docs");
        for url in [
            "setup.exe",
            "javascript:alert(1)",
            "file:///etc/x.md",
            "//host/share/x.md",
            "\\\\host\\share\\x.md",
            "%5C%5Chost/x.md",
            "",
        ] {
            assert_eq!(resolve(url, base), Target::Unsupported, "{url}");
        }
    }
}

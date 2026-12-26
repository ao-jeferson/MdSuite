/// Format extracted text as a readable Markdown report. It recognizes explicit
/// Markdown headings, lists, quotes, and code fences, and joins wrapped PDF
/// lines inside paragraphs. It cannot recover visual styling absent from PDL.
pub fn format_as_markdown(text: &str, title: Option<&str>) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::new();
    if let Some(title) = title.map(str::trim).filter(|s| !s.is_empty()) {
        out.push_str("# ");
        out.push_str(title);
        out.push_str("\n\n");
    }

    let mut paragraph = Vec::<String>::new();
    let mut list = Vec::<String>::new();
    let mut in_code = false;

    fn flush_paragraph(out: &mut String, lines: &mut Vec<String>) {
        if !lines.is_empty() {
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push_str("\n\n");
            }
            out.push_str(&lines.join(" "));
            lines.clear();
        }
    }
    fn flush_list(out: &mut String, items: &mut Vec<String>) {
        if !items.is_empty() {
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push_str("\n\n");
            }
            out.push_str(&items.join("\n"));
            items.clear();
        }
    }

    for raw in normalized.lines() {
        let line = raw.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            flush_paragraph(&mut out, &mut paragraph);
            flush_list(&mut out, &mut list);
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push_str("\n\n");
            }
            out.push_str(line);
            out.push('\n');
            in_code = !in_code;
            continue;
        }
        if in_code {
            out.push_str(raw.trim_end());
            out.push('\n');
            continue;
        }
        if line.is_empty() {
            flush_paragraph(&mut out, &mut paragraph);
            flush_list(&mut out, &mut list);
            continue;
        }
        if is_list_item(line) {
            flush_paragraph(&mut out, &mut paragraph);
            list.push(line.to_owned());
            continue;
        }
        flush_list(&mut out, &mut list);
        if line.starts_with('#') && line.chars().take_while(|c| *c == '#').count() <= 6 {
            flush_paragraph(&mut out, &mut paragraph);
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push_str("\n\n");
            }
            out.push_str(line);
            continue;
        }
        if line.starts_with("> ") || line == ">" || line == "---" || line == "***" {
            flush_paragraph(&mut out, &mut paragraph);
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push_str("\n\n");
            }
            out.push_str(line);
            continue;
        }
        if looks_like_heading(line) {
            flush_paragraph(&mut out, &mut paragraph);
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push_str("\n\n");
            }
            out.push_str("## ");
            out.push_str(line.trim_end_matches(':'));
            continue;
        }
        paragraph.push(line.to_owned());
    }
    flush_paragraph(&mut out, &mut paragraph);
    flush_list(&mut out, &mut list);
    out.trim().to_owned()
}

fn is_list_item(line: &str) -> bool {
    let bytes = line.as_bytes();
    (line.starts_with("- ") || line.starts_with("* ") || line.starts_with("+ "))
        || bytes.iter().take_while(|b| b.is_ascii_digit()).count() > 0
            && bytes.iter().filter(|b| **b == b'.').count() > 0
            && line.find(". ").is_some()
}

fn looks_like_heading(line: &str) -> bool {
    line.len() <= 72
        && line.chars().any(char::is_alphabetic)
        && line
            .chars()
            .filter(|c| c.is_alphabetic())
            .all(char::is_uppercase)
}

//! Printed pages and the Markdown they become. Run with `UPDATE_PAGES=1` to
//! write the results again, then read the difference.

use std::{env, fs, path::Path};

use printer_core::{read_print_job, OutputMode};

fn check(name: &str, pictures: usize) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pages");
    let pdf = fs::read(folder.join(format!("{name}.pdf"))).unwrap();
    let mode = OutputMode::Formatted;
    let document = read_print_job(&pdf, "application/pdf", Some("Trabalho"), mode).unwrap();
    assert_eq!(document.pictures().count(), pictures);
    assert!(document.pictures().all(|png| png.starts_with(b"\x89PNG")));
    let result = document.markdown(Some("my pictures"));
    let expected = folder.join(format!("{name}.md"));
    if env::var_os("UPDATE_PAGES").is_some() {
        fs::write(&expected, &result).unwrap();
    }
    let expected = fs::read_to_string(expected).unwrap().replace("\r\n", "\n");
    assert_eq!(result, expected);
}

/// Headings, lists, tables, code, a quote, columns, links, and colors.
#[test]
fn document() {
    check("document", 0);
}

/// Cards side by side, pictures, and symbols of an icon font.
#[test]
fn cards() {
    check("cards", 10);
}

/// The wrong letters that macOS writes for joined and alternate ones.
#[test]
fn macos_letters() {
    check("macos-letters", 0);
    check("macos-digits", 0);
}

/// A table and a paragraph that go on in the next page, over a background.
#[test]
fn page_break() {
    check("page-break", 0);
}

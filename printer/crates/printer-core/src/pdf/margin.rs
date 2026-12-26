//! Leaves out what the browser or the program prints around each page.

use super::page::Page;
use super::text::{segments, Segment};

/// Part of the page height where a header or a footer can be.
const MARGIN: f64 = 0.075;

pub fn remove_repeated(pages: &mut [Page]) {
    let edges: Vec<Vec<Segment>> = pages
        .iter()
        .map(|page| {
            let glyphs = page.glyphs.iter().filter(|glyph| {
                glyph.baseline < page.height * MARGIN
                    || glyph.baseline > page.height * (1.0 - MARGIN)
            });
            segments(glyphs.cloned().collect(), &[])
        })
        .collect();
    let removed: Vec<Vec<f64>> = edges
        .iter()
        .enumerate()
        .map(|(index, lines)| {
            let is_repeated = |line: &Segment| {
                let text = without_numbers(&line.text());
                let others = edges
                    .iter()
                    .enumerate()
                    .filter(|(other, _)| *other != index);
                let same = others
                    .filter(|(_, lines)| {
                        lines.iter().any(|other| {
                            (other.baseline - line.baseline).abs() < 2.0
                                && without_numbers(&other.text()) == text
                        })
                    })
                    .count();
                same > 0 && same * 2 >= pages.len() - 1
            };
            lines
                .iter()
                .filter(|line| {
                    is_repeated(line) || (line.size < 11.0 && is_printed_by_browser(&line.text()))
                })
                .map(|line| line.baseline)
                .collect()
        })
        .collect();
    for (page, lines) in pages.iter_mut().zip(removed) {
        page.glyphs.retain(|glyph| {
            let near = |line: &f64| (line - glyph.baseline).abs() < glyph.size * 0.3;
            !lines.iter().any(near)
        });
    }
}

fn without_numbers(text: &str) -> String {
    text.chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// The date, the address, or the page number.
fn is_printed_by_browser(text: &str) -> bool {
    let text = text.trim().to_lowercase();
    let is_address = ["http://", "https://", "file://"]
        .iter()
        .any(|scheme| text.starts_with(scheme))
        && !text.contains(' ');
    let numbers: Vec<_> = text
        .split(|c: char| !c.is_ascii_digit())
        .filter(|n| !n.is_empty())
        .collect();
    let words = without_numbers(&text);
    let words = words.trim();
    let is_page_number = numbers.len() == 2
        && (words == "/" || ["page  of", "página  de", "page of", "página de"].contains(&words));
    let is_date = numbers.len() >= 4
        && words.matches('/').count() == 2
        && words.chars().filter(|c| c.is_alphabetic()).count() <= 2;
    is_address || is_page_number || is_date
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_what_browsers_print() {
        for text in [
            "25/12/26, 20:52",
            "12/25/26, 11:57 PM",
            "Page 1 of 2",
            "Página 1 de 2",
            "1/12",
            "https://example.com/#/",
        ] {
            assert!(is_printed_by_browser(text), "{text}");
        }
        for text in [
            "Veja https://example.com",
            "2026",
            "10 de maio de 2026",
            "Capítulo 1",
        ] {
            assert!(!is_printed_by_browser(text), "{text}");
        }
    }
}

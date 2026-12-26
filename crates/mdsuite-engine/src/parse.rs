use std::collections::HashSet;

use pulldown_cmark::{
    Alignment, BlockQuoteKind, CodeBlockKind, Event, Options, Parser, Tag, TagEnd,
};

use crate::color::{split_highlights, InlineTag, InlineTags};
use crate::document::{
    plain_text, Alert, Align, Block, Document, Heading, Inline, ListItem, Style,
};
use crate::highlight::highlight;

/// Containers nested deeper than this are flattened to text, so a hostile file
/// cannot exhaust the stack of the parser or of a recursive renderer.
const MAX_DEPTH: usize = 32;

/// Parse CommonMark plus the GitHub extensions (tables, task lists,
/// strikethrough, footnotes, alerts), YAML front matter, `==highlights==`, and
/// the HTML tags that color text.
pub fn parse(markdown: &str) -> Document {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut builder = Builder {
        events: Parser::new_ext(markdown, options),
        ids: HashSet::new(),
    };
    Document {
        blocks: builder.blocks(0).0,
    }
}

struct Builder<'a> {
    events: Parser<'a>,
    ids: HashSet<String>,
}

impl<'a> Builder<'a> {
    /// Read blocks until the enclosing container ends. Also returns the state
    /// of a task-list marker found directly in this container.
    fn blocks(&mut self, depth: usize) -> (Vec<Block>, Option<bool>) {
        let mut blocks = Vec::new();
        let mut checked = None;
        // Tight list items hold inline events without a paragraph around them.
        let mut loose = Inlines::default();
        while let Some(event) = self.events.next() {
            match event {
                Event::End(end) if !is_inline_end(end) => break,
                Event::TaskListMarker(state) => checked = Some(state),
                Event::Rule => {
                    loose.flush_into(&mut blocks);
                    blocks.push(Block::Rule);
                }
                Event::Start(tag) if !is_inline_start(&tag) => {
                    loose.flush_into(&mut blocks);
                    self.block(tag, depth, &mut blocks, &mut checked);
                }
                other => loose.push(other),
            }
        }
        loose.flush_into(&mut blocks);
        (blocks, checked)
    }

    fn block(
        &mut self,
        tag: Tag<'a>,
        depth: usize,
        out: &mut Vec<Block>,
        checked: &mut Option<bool>,
    ) {
        let is_container = matches!(
            tag,
            Tag::BlockQuote(_) | Tag::List(_) | Tag::FootnoteDefinition(_)
        );
        if is_container && depth >= MAX_DEPTH {
            let text = self.raw_text();
            if !text.trim().is_empty() {
                out.push(Block::Paragraph(vec![Inline::Text {
                    text,
                    style: Style::default(),
                    link: None,
                }]));
            }
            return;
        }
        match tag {
            Tag::Paragraph => {
                let content = self.inlines(checked);
                if !content.is_empty() {
                    out.push(Block::Paragraph(content));
                }
            }
            Tag::Heading { level, .. } => {
                let content = self.inlines(checked);
                let id = self.unique_id(&plain_text(&content));
                out.push(Block::Heading(Heading {
                    level: level as u8,
                    id,
                    content,
                }));
            }
            Tag::CodeBlock(kind) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split([' ', ',']).next().unwrap_or("").to_owned()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                let text = without_final_newline(self.raw_text());
                let tokens = highlight(&lang, &text);
                out.push(Block::Code { lang, tokens });
            }
            Tag::MetadataBlock(_) => {
                let text = without_final_newline(self.raw_text());
                out.push(Block::Code {
                    lang: "yaml".to_owned(),
                    tokens: highlight("yaml", &text),
                });
            }
            Tag::HtmlBlock => {
                let text = without_final_newline(self.raw_text());
                out.push(Block::Html(highlight("html", &text)));
            }
            Tag::BlockQuote(kind) => out.push(Block::Quote {
                alert: kind.map(|kind| match kind {
                    BlockQuoteKind::Note => Alert::Note,
                    BlockQuoteKind::Tip => Alert::Tip,
                    BlockQuoteKind::Important => Alert::Important,
                    BlockQuoteKind::Warning => Alert::Warning,
                    BlockQuoteKind::Caution => Alert::Caution,
                }),
                blocks: self.blocks(depth + 1).0,
            }),
            Tag::FootnoteDefinition(label) => out.push(Block::Footnote {
                label: label.into_string(),
                blocks: self.blocks(depth + 1).0,
            }),
            Tag::List(start) => {
                let mut items = Vec::new();
                while let Some(Event::Start(Tag::Item)) = self.events.next() {
                    let (blocks, checked) = self.blocks(depth + 1);
                    items.push(ListItem { checked, blocks });
                }
                out.push(Block::List { start, items });
            }
            Tag::Table(align) => {
                let align = align
                    .into_iter()
                    .map(|a| match a {
                        Alignment::Center => Align::Center,
                        Alignment::Right => Align::Right,
                        Alignment::Left | Alignment::None => Align::Left,
                    })
                    .collect();
                let mut header = Vec::new();
                let mut rows = Vec::new();
                while let Some(event) = self.events.next() {
                    match event {
                        Event::Start(Tag::TableHead) => header = self.table_cells(),
                        Event::Start(Tag::TableRow) => rows.push(self.table_cells()),
                        _ => break,
                    }
                }
                out.push(Block::Table {
                    align,
                    header,
                    rows,
                });
            }
            // Extensions that are not enabled above; keep their text.
            _ => {
                let content = self.inlines(checked);
                out.push(Block::Paragraph(content));
            }
        }
    }

    fn table_cells(&mut self) -> Vec<Vec<Inline>> {
        let mut cells = Vec::new();
        while let Some(Event::Start(Tag::TableCell)) = self.events.next() {
            cells.push(self.inlines(&mut None));
        }
        cells
    }

    fn inlines(&mut self, checked: &mut Option<bool>) -> Vec<Inline> {
        let mut inlines = Inlines::default();
        for event in self.events.by_ref() {
            match event {
                Event::End(end) if !is_inline_end(end) => break,
                Event::TaskListMarker(state) => *checked = Some(state),
                other => inlines.push(other),
            }
        }
        inlines.finish()
    }

    /// Collect the text of a container without building its structure.
    fn raw_text(&mut self) -> String {
        let mut text = String::new();
        let mut open = 1usize;
        for event in self.events.by_ref() {
            match event {
                Event::Start(_) => open += 1,
                Event::End(end) => {
                    open -= 1;
                    if open == 0 {
                        break;
                    }
                    if matches!(end, TagEnd::Paragraph | TagEnd::Item) {
                        text.push('\n');
                    }
                }
                Event::Text(t) | Event::Code(t) | Event::Html(t) | Event::InlineHtml(t) => {
                    text.push_str(&t)
                }
                Event::SoftBreak | Event::HardBreak => text.push('\n'),
                _ => {}
            }
        }
        text
    }

    fn unique_id(&mut self, text: &str) -> String {
        let base: String = text
            .trim()
            .to_lowercase()
            .chars()
            .filter_map(|c| match c {
                ' ' => Some('-'),
                '-' | '_' => Some(c),
                c if c.is_alphanumeric() => Some(c),
                _ => None,
            })
            .collect();
        let mut id = base.clone();
        let mut n = 1;
        while !self.ids.insert(id.clone()) {
            id = format!("{base}-{n}");
            n += 1;
        }
        id
    }
}

/// Flattens nested inline markup into styled runs.
#[derive(Default)]
struct Inlines {
    out: Vec<Inline>,
    strong: usize,
    emphasis: usize,
    strikethrough: usize,
    links: Vec<String>,
    tags: InlineTags,
    image: Option<(String, String)>,
    /// Images nested in the alt text of another image.
    nested_images: usize,
}

impl Inlines {
    fn push(&mut self, event: Event<'_>) {
        match event {
            Event::Start(Tag::Strong) => self.strong += 1,
            Event::End(TagEnd::Strong) => self.strong -= 1,
            Event::Start(Tag::Emphasis) => self.emphasis += 1,
            Event::End(TagEnd::Emphasis) => self.emphasis -= 1,
            Event::Start(Tag::Strikethrough) => self.strikethrough += 1,
            Event::End(TagEnd::Strikethrough) => self.strikethrough -= 1,
            Event::Start(Tag::Link { dest_url, .. }) => self.links.push(dest_url.into_string()),
            Event::End(TagEnd::Link) => {
                self.links.pop();
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                if self.image.is_some() {
                    self.nested_images += 1;
                } else {
                    self.image = Some((dest_url.into_string(), String::new()));
                }
            }
            Event::End(TagEnd::Image) => {
                if self.nested_images > 0 {
                    self.nested_images -= 1;
                } else if let Some((url, alt)) = self.image.take() {
                    self.out.push(Inline::Image { url, alt });
                }
            }
            Event::InlineHtml(t) if self.image.is_none() => {
                if self.tags.push(&t) == InlineTag::Unknown {
                    self.text(&t, false);
                }
            }
            Event::Text(t) | Event::InlineHtml(t) | Event::Html(t) => self.text(&t, false),
            Event::Code(t) => self.text(&t, true),
            Event::SoftBreak => self.text(" ", false),
            Event::HardBreak => match &mut self.image {
                Some((_, alt)) => alt.push(' '),
                None => self.out.push(Inline::LineBreak),
            },
            Event::FootnoteReference(label) => self.text(&format!("[{label}]"), false),
            _ => {}
        }
    }

    fn text(&mut self, text: &str, code: bool) {
        if let Some((_, alt)) = &mut self.image {
            alt.push_str(text);
            return;
        }
        let new_style = Style {
            strong: self.strong > 0,
            emphasis: self.emphasis > 0,
            strikethrough: self.strikethrough > 0,
            code,
            highlight: self.tags.highlight(),
            color: self.tags.color(),
        };
        let new_link = self.links.last();
        if let Some(Inline::Text {
            text: last,
            style,
            link,
        }) = self.out.last_mut()
        {
            if *style == new_style && link.as_ref() == new_link {
                last.push_str(text);
                return;
            }
        }
        self.out.push(Inline::Text {
            text: text.to_owned(),
            style: new_style,
            link: new_link.cloned(),
        });
    }

    fn finish(self) -> Vec<Inline> {
        split_highlights(self.out)
    }

    fn flush_into(&mut self, blocks: &mut Vec<Block>) {
        let content = std::mem::take(self).finish();
        if !content.is_empty() {
            blocks.push(Block::Paragraph(content));
        }
    }
}

fn is_inline_start(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. }
    )
}

fn is_inline_end(end: TagEnd) -> bool {
    matches!(
        end,
        TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link | TagEnd::Image
    )
}

fn without_final_newline(mut text: String) -> String {
    if text.ends_with('\n') {
        text.pop();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Inline {
        Inline::Text {
            text: text.to_owned(),
            style: Style::default(),
            link: None,
        }
    }

    #[test]
    fn styles_and_links_become_flat_runs() {
        let doc = parse("a **b _c_** [`d`](x.md) ~~e~~");
        let strong = Style {
            strong: true,
            ..Style::default()
        };
        let expected = vec![
            text("a "),
            Inline::Text {
                text: "b ".into(),
                style: strong,
                link: None,
            },
            Inline::Text {
                text: "c".into(),
                style: Style {
                    emphasis: true,
                    ..strong
                },
                link: None,
            },
            text(" "),
            Inline::Text {
                text: "d".into(),
                style: Style {
                    code: true,
                    ..Style::default()
                },
                link: Some("x.md".into()),
            },
            text(" "),
            Inline::Text {
                text: "e".into(),
                style: Style {
                    strikethrough: true,
                    ..Style::default()
                },
                link: None,
            },
        ];
        assert_eq!(doc.blocks, vec![Block::Paragraph(expected)]);
    }

    #[test]
    fn heading_ids_match_github_and_stay_unique() {
        let doc = parse("# Olá, Mundo!\n\n## Uso\n\n> ## Uso\n");
        let ids: Vec<_> = doc.outline().iter().map(|h| h.id.as_str()).collect();
        assert_eq!(ids, ["olá-mundo", "uso", "uso-1"]);
        assert_eq!(doc.outline()[0].text(), "Olá, Mundo!");
    }

    #[test]
    fn tight_and_loose_task_lists_keep_state_and_nesting() {
        for source in ["- [x] a\n  - b\n- [ ] c", "- [x] a\n\n  - b\n\n- [ ] c"] {
            let doc = parse(source);
            let [Block::List { start: None, items }] = doc.blocks.as_slice() else {
                panic!("expected one list: {doc:?}");
            };
            assert_eq!(items[0].checked, Some(true));
            assert_eq!(items[0].blocks[0], Block::Paragraph(vec![text("a")]));
            assert!(matches!(items[0].blocks[1], Block::List { .. }));
            assert_eq!(items[1].checked, Some(false));
        }
    }

    #[test]
    fn tables_keep_alignment_and_cells() {
        let doc = parse("| a | b |\n|:-:|--:|\n| 1 | 2 |\n| 3 | 4 |\n\nafter");
        let Block::Table {
            align,
            header,
            rows,
        } = &doc.blocks[0]
        else {
            panic!("expected a table: {doc:?}");
        };
        assert_eq!(align, &[Align::Center, Align::Right]);
        assert_eq!(header, &[vec![text("a")], vec![text("b")]]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1][1], vec![text("4")]);
        assert_eq!(doc.blocks[1], Block::Paragraph(vec![text("after")]));
    }

    #[test]
    fn code_front_matter_images_and_html() {
        let doc = parse(
            "---\ntitle: x\n---\n\n```rust ignore\nfn a() {}\n\n```\n\n![al *t*](i.png)\n\n<b>hi</b>\n\n<div>\nx\n</div>\n",
        );
        assert_eq!(
            doc.blocks,
            vec![
                Block::Code {
                    lang: "yaml".into(),
                    tokens: highlight("yaml", "title: x")
                },
                Block::Code {
                    lang: "rust".into(),
                    tokens: highlight("rust", "fn a() {}\n")
                },
                Block::Paragraph(vec![Inline::Image {
                    url: "i.png".into(),
                    alt: "al t".into()
                }]),
                Block::Paragraph(vec![text("<b>hi</b>")]),
                Block::Html(highlight("html", "<div>\nx\n</div>")),
            ]
        );
    }

    #[test]
    fn deep_nesting_is_flattened_without_losing_text() {
        let doc = parse(&format!("{} deep", ">".repeat(20_000)));
        assert!(format!("{doc:?}").contains("deep"));
        let doc = parse("- ".repeat(5_000).as_str());
        assert_eq!(doc.blocks.len(), 1);
    }

    #[test]
    fn footnotes_keep_label_and_body() {
        let doc = parse("a[^n]\n\n[^n]: body");
        assert_eq!(doc.blocks[0], Block::Paragraph(vec![text("a[n]")]));
        assert_eq!(
            doc.blocks[1],
            Block::Footnote {
                label: "n".into(),
                blocks: vec![Block::Paragraph(vec![text("body")])]
            }
        );
    }

    #[test]
    fn colors_highlights_and_alerts() {
        let runs = |source: &str| -> Vec<(String, bool, Option<u32>)> {
            let doc = parse(source);
            let [Block::Paragraph(content)] = doc.blocks.as_slice() else {
                panic!("expected one paragraph: {doc:?}");
            };
            content
                .iter()
                .map(|inline| match inline {
                    Inline::Text { text, style, .. } => {
                        (text.clone(), style.highlight, style.color.map(|c| c.light))
                    }
                    other => panic!("unexpected {other:?}"),
                })
                .collect()
        };
        let run = |text: &str, highlight, color| (text.to_owned(), highlight, color);
        assert_eq!(
            runs("a ==b c== <mark>d</mark>"),
            [
                run("a ", false, None),
                run("b c", true, None),
                run(" ", false, None),
                run("d", true, None)
            ]
        );
        assert_eq!(
            runs(
                "a <span style=\"font-size:2em; color: #F00\">b <font color=green>c</font></span>"
            ),
            [
                run("a ", false, None),
                run("b ", false, Some(0xff0000)),
                run("c", false, Some(0x008000))
            ]
        );
        // Anything else keeps its source, as the engine does not interpret HTML.
        for source in [
            "a == b == c",
            "<span>x</span>",
            "====",
            "a <b>b</b>",
            "x</span>",
        ] {
            assert_eq!(runs(source), [run(source, false, None)]);
        }
        let doc = parse("> [!WARNING]\n> x");
        assert_eq!(
            doc.blocks,
            [Block::Quote {
                alert: Some(Alert::Warning),
                blocks: vec![Block::Paragraph(vec![text("x")])]
            }]
        );
    }
}

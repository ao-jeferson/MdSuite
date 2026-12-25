/// A parsed Markdown file, independent of any user interface.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    pub blocks: Vec<Block>,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(
    feature = "serde",
    serde(tag = "type", content = "value", rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(Heading),
    Paragraph(Vec<Inline>),
    Code {
        lang: String,
        tokens: Vec<Token>,
    },
    Quote {
        alert: Option<Alert>,
        blocks: Vec<Block>,
    },
    List {
        /// First number of an ordered list, or `None` for a bullet list.
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Table {
        align: Vec<Align>,
        header: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Footnote {
        label: String,
        blocks: Vec<Block>,
    },
    /// Raw HTML, kept as source because the engine never interprets it.
    Html(Vec<Token>),
    Rule,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct Heading {
    pub level: u8,
    /// GitHub-style anchor, unique within the document.
    pub id: String,
    pub content: Vec<Inline>,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct ListItem {
    /// `Some` for task-list items.
    pub checked: Option<bool>,
    pub blocks: Vec<Block>,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(
    feature = "serde",
    serde(tag = "type", content = "value", rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Text {
        text: String,
        style: Style,
        link: Option<String>,
    },
    Image {
        url: String,
        alt: String,
    },
    LineBreak,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Style {
    pub strong: bool,
    pub emphasis: bool,
    pub strikethrough: bool,
    pub code: bool,
    /// `==text==` or `<mark>`.
    pub highlight: bool,
    /// Text color the author chose, with `<span style>` or `<font>`.
    pub color: Option<Color>,
}

/// A text color as `0xRRGGBB`, adjusted so it can be read on each background.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub light: u32,
    pub dark: u32,
}

/// The GitHub alerts, such as `> [!NOTE]`.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alert {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

/// A stretch of code that has one color.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: Option<TokenKind>,
    pub text: String,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Keyword,
    String,
    Comment,
    Number,
    Type,
    Function,
    Property,
    Added,
    Removed,
}

impl Heading {
    pub fn text(&self) -> String {
        plain_text(&self.content)
    }
}

impl Document {
    /// Headings in reading order, including those nested in quotes and lists.
    pub fn outline(&self) -> Vec<&Heading> {
        fn visit<'a>(blocks: &'a [Block], out: &mut Vec<&'a Heading>) {
            for block in blocks {
                match block {
                    Block::Heading(heading) => out.push(heading),
                    Block::Quote { blocks, .. } | Block::Footnote { blocks, .. } => {
                        visit(blocks, out)
                    }
                    Block::List { items, .. } => {
                        for item in items {
                            visit(&item.blocks, out);
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        visit(&self.blocks, &mut out);
        out
    }
}

pub(crate) fn plain_text(content: &[Inline]) -> String {
    content
        .iter()
        .map(|inline| match inline {
            Inline::Text { text, .. } => text.as_str(),
            Inline::Image { alt, .. } => alt.as_str(),
            Inline::LineBreak => " ",
        })
        .collect()
}

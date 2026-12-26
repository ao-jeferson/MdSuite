//! Rebuilds a document from its printed pages. A print job says where each
//! letter goes and nothing about headings, lists, or tables, so these are found
//! from the position, the size, and the style of the text.

mod layout;
mod margin;
mod markdown;
mod page;
mod picture;
mod repair;
mod text;

use layout::Piece;
pub use picture::Picture;

pub struct Document {
    pages: Vec<Vec<Piece>>,
    /// Named `1.png`, `2.png`, and so on in the picture folder.
    pub pictures: Vec<Picture>,
}

pub fn read(data: &[u8]) -> Result<Document, String> {
    let (mut pages, pictures) = page::read(data)?;
    margin::remove_repeated(&mut pages);
    let mut pages: Vec<_> = pages.into_iter().map(layout::read).collect();
    for page in &mut pages {
        // A background as large as the page holds all of it.
        while let [Piece::Group(_)] = page.as_slice() {
            if let Some(Piece::Group(inside)) = page.pop() {
                *page = inside;
            }
        }
    }
    markdown::join_tables(&mut pages);
    Ok(Document { pages, pictures })
}

impl Document {
    /// Without a picture folder, the pictures are left out.
    pub fn markdown(&self, title: Option<&str>, picture_folder: Option<&str>) -> String {
        let mut writer = markdown::Writer::new(&self.pages);
        for page in &self.pages {
            writer.pieces(page.clone());
        }
        writer.finish(title, picture_folder)
    }

    pub fn is_empty(&self) -> bool {
        self.pages.iter().all(Vec::is_empty)
    }

    /// The lines as printed, for a page that is all in a typewriter font.
    pub fn plain_text(&self) -> Option<String> {
        let (mut mono, mut letters) = (0, 0);
        layout::for_each_segment(self.pages.iter().flatten(), &mut |segment| {
            let count = segment.text().chars().count();
            letters += count;
            mono += if segment.is_mono() { count } else { 0 };
        });
        (letters > 0 && mono * 100 >= letters * 95).then(|| self.source())
    }

    /// The text of the pages with no Markdown added.
    pub fn source(&self) -> String {
        let pages = self.pages.iter().map(|page| markdown::plain(page));
        pages
            .collect::<Vec<_>>()
            .join("\n")
            .trim_matches('\n')
            .to_owned()
    }
}

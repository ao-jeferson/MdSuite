use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use eframe::egui::{
    self, epaint::text::VariationCoords, Color32, Context, FontData, FontDefinitions, FontFamily,
    FontId, FontTweak, Key, KeyboardShortcut, Modifiers, RichText, TextStyle, Ui,
};
use mdsuite_engine::Document;

use crate::library::Library;
use crate::links::{self, Target};
use crate::strings::{self, Strings};
use crate::view::DocumentView;

pub const APP_NAME: &str = "MdSuite Reader";
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const RELOAD_CHECK: Duration = Duration::from_secs(1);
const OPEN_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const OPEN_FOLDER_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::O);

pub struct Reader {
    strings: &'static Strings,
    open: Option<OpenFile>,
    library: Option<Library>,
    show_files: bool,
    show_outline: bool,
    message: Option<String>,
}

struct OpenFile {
    path: PathBuf,
    modified: Option<SystemTime>,
    document: Document,
    view: DocumentView,
}

impl Reader {
    pub fn new(ctx: &Context, path: Option<PathBuf>) -> Self {
        install_style(ctx);
        egui_extras::install_image_loaders(ctx);
        let mut reader = Self {
            strings: strings::for_system(),
            open: None,
            library: None,
            show_files: true,
            show_outline: true,
            message: None,
        };
        if let Some(path) = path {
            reader.open_paths(ctx, vec![path]);
        }
        reader
    }

    /// Open one file on its own, or list the documents of folders and of
    /// several files at once.
    fn open_paths(&mut self, ctx: &Context, paths: Vec<PathBuf>) {
        match paths.as_slice() {
            [] => {}
            [file] if !file.is_dir() => self.open_file(ctx, file.clone(), None),
            _ => {
                self.library = Some(Library::open(ctx, paths));
                self.show_files = true;
            }
        }
    }

    fn open_file(&mut self, ctx: &Context, path: PathBuf, section: Option<&str>) {
        match load(&path, self.strings) {
            Ok(file) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{name} – {APP_NAME}")));
                self.open = Some(file);
                self.message = None;
                if let Some(section) = section {
                    self.go_to_section(section);
                }
            }
            Err(reason) => {
                self.message = Some(format!(
                    "{} {}: {reason}",
                    self.strings.open_failed,
                    path.display()
                ));
            }
        }
    }

    fn go_to_section(&mut self, id: &str) {
        let Some(file) = &mut self.open else { return };
        self.message = if file.view.scroll_to_heading(&file.document, id) {
            None
        } else {
            Some(format!("{} {id}", self.strings.missing_section))
        };
    }

    fn follow(&mut self, ctx: &Context, url: &str) {
        let Some(file) = &self.open else { return };
        match links::resolve(url, folder_of(&file.path)) {
            Target::Web(url) => ctx.open_url(egui::OpenUrl::new_tab(url)),
            Target::Section(id) => self.go_to_section(&id),
            Target::Document(path, section) => self.open_file(ctx, path, section.as_deref()),
            Target::Unsupported => {
                self.message = Some(format!("{} {url}", self.strings.unsupported_link));
            }
        }
    }

    fn pick_file(&mut self, ctx: &Context) {
        let picked = rfd::FileDialog::new()
            .add_filter("Markdown", links::MARKDOWN_EXTENSIONS)
            .add_filter("*", &["*"])
            .pick_file();
        if let Some(path) = picked {
            self.open_file(ctx, path, None);
        }
    }

    fn pick_folder(&mut self, ctx: &Context) {
        if let Some(path) = rfd::FileDialog::new().pick_folder() {
            self.open_paths(ctx, vec![path]);
        }
    }

    /// Pick up edits made in another program, keeping the reading position.
    fn reload_if_changed(&mut self, ctx: &Context) {
        let Some(file) = &mut self.open else { return };
        ctx.request_repaint_after(RELOAD_CHECK);
        let modified = modified_time(&file.path);
        // A missing file is usually an editor saving; keep showing the last text.
        if modified.is_none() || modified == file.modified {
            return;
        }
        if let Ok(updated) = load(&file.path, self.strings) {
            *file = updated;
            ctx.forget_all_images();
        }
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let shortcut = ui.ctx().format_shortcut(&OPEN_SHORTCUT);
            if ui
                .button(self.strings.open)
                .on_hover_text(shortcut)
                .clicked()
            {
                self.pick_file(&ui.ctx().clone());
            }
            let shortcut = ui.ctx().format_shortcut(&OPEN_FOLDER_SHORTCUT);
            if ui
                .button(self.strings.open_folder)
                .on_hover_text(shortcut)
                .clicked()
            {
                self.pick_folder(&ui.ctx().clone());
            }
            if self.library.is_some() {
                ui.toggle_value(&mut self.show_files, self.strings.files);
            }
            if self.open.is_some() {
                ui.toggle_value(&mut self.show_outline, self.strings.outline);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let dark = ui.visuals().dark_mode;
                let theme = ui
                    .button(if dark { "☀" } else { "🌙" })
                    .on_hover_text(self.strings.theme);
                if theme.clicked() {
                    ui.ctx().set_theme(if dark {
                        egui::Theme::Light
                    } else {
                        egui::Theme::Dark
                    });
                }
            });
        });
    }

    fn outline(&mut self, ui: &mut Ui) {
        let Some(file) = &self.open else { return };
        let mut selected = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for heading in file.document.outline() {
                    ui.horizontal(|ui| {
                        ui.add_space(f32::from(heading.level - 1) * 12.0);
                        let label = egui::Button::selectable(false, heading.text()).truncate();
                        if ui.add(label).clicked() {
                            selected = Some(heading.id.clone());
                        }
                    });
                }
            });
        if let Some(id) = selected {
            self.go_to_section(&id);
        }
    }

    fn content(&mut self, ui: &mut Ui) {
        let Some(file) = &mut self.open else {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.35);
                ui.label(RichText::new(self.strings.welcome).heading());
                ui.add_space(8.0);
                ui.label(self.strings.welcome_hint);
            });
            return;
        };
        let clicked = egui::ScrollArea::vertical()
            .id_salt(&file.path)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                file.view.show(ui, &file.document, folder_of(&file.path))
            })
            .inner;
        if let Some(url) = clicked {
            self.follow(&ui.ctx().clone(), &url);
        }
    }
}

impl eframe::App for Reader {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.reload_if_changed(&ctx);
        // The longer shortcut goes first, because Cmd+O also matches Cmd+Shift+O.
        if ctx.input_mut(|i| i.consume_shortcut(&OPEN_FOLDER_SHORTCUT)) {
            self.pick_folder(&ctx);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&OPEN_SHORTCUT)) {
            self.pick_file(&ctx);
        }
        let dropped = ctx.input(|i| {
            let files = i.raw.dropped_files.iter();
            files.map(|file| file.path().to_owned()).collect()
        });
        self.open_paths(&ctx, dropped);
        #[cfg(target_os = "macos")]
        self.open_paths(&ctx, crate::macos::take_opened(&ctx));
        if let Some(path) = self.library.as_mut().and_then(Library::poll) {
            self.open_file(&ctx, path, None);
        }

        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_space(4.0);
            self.toolbar(ui);
            ui.add_space(4.0);
        });
        if let Some(message) = self.message.clone() {
            egui::Panel::bottom("message").show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("✖").clicked() {
                        self.message = None;
                    }
                    ui.label(RichText::new(message).color(ui.visuals().warn_fg_color));
                });
            });
        }
        if self.show_files {
            if let Some(library) = &mut self.library {
                let current = self.open.as_ref().map(|file| file.path.as_path());
                let clicked = egui::Panel::left("files")
                    .resizable(true)
                    .default_size(230.0)
                    .show(ui, |ui| {
                        ui.add_space(4.0);
                        library.show(ui, self.strings, current)
                    })
                    .inner;
                if let Some(path) = clicked {
                    self.open_file(&ctx, path, None);
                }
            }
        }
        if self.open.is_some() && self.show_outline {
            // Beside the text, so the two lists do not sit together.
            egui::Panel::right("outline")
                .resizable(true)
                .default_size(230.0)
                .show(ui, |ui| self.outline(ui));
        }
        egui::CentralPanel::default().show(ui, |ui| self.content(ui));
    }
}

fn load(path: &Path, strings: &Strings) -> Result<OpenFile, String> {
    let modified = modified_time(path);
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_FILE_BYTES {
        return Err(strings.too_large.to_owned());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let document = mdsuite_engine::parse(&mdsuite_engine::decode(&bytes));
    Ok(OpenFile {
        path: path.to_owned(),
        modified,
        view: DocumentView::new(&document),
        document,
    })
}

fn modified_time(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn folder_of(path: &Path) -> &Path {
    path.parent().unwrap_or(Path::new(""))
}

pub fn italic_family() -> FontFamily {
    FontFamily::Name("italic".into())
}

fn install_style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let bundled: [(&str, FontFamily, &'static [u8]); 2] = [
        (
            "SourceSans3",
            FontFamily::Proportional,
            include_bytes!("../assets/SourceSans3.ttf"),
        ),
        (
            "SourceSans3-Italic",
            italic_family(),
            include_bytes!("../assets/SourceSans3-Italic.ttf"),
        ),
    ];
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, family, bytes) in bundled {
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(FontData::from_static(bytes).tweak(FontTweak {
                // Variable fonts start at their thinnest weight unless told otherwise.
                coords: VariationCoords::new([(b"wght", 400.0)]),
                ..Default::default()
            })),
        );
        let chain = fonts
            .families
            .entry(family)
            .or_insert_with(|| fallback.clone());
        chain.insert(0, name.to_owned());
    }
    ctx.set_fonts(fonts);
    // The default body text is too faint for long reading.
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_gray(218);
    });
    ctx.style_mut_of(egui::Theme::Light, |style| {
        style.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_gray(32);
    });
    ctx.all_styles_mut(|style| {
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(17.0));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(15.0));
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(26.0));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::monospace(14.0));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Open a file, draw it for some frames without a window, and return the
    /// text of the last frame with the time each frame took.
    fn draw_frames(name: &str, markdown: &str, frames: usize) -> (String, Vec<Duration>) {
        let dir = std::env::temp_dir().join(format!("mdsuite-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.md");
        std::fs::write(&path, markdown).unwrap();
        let ctx = Context::default();
        let mut reader = Reader::new(&ctx, Some(path));
        assert_eq!(reader.message, None);
        let mut text = String::new();
        let mut times = Vec::new();
        for _ in 0..frames {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 700.0),
                )),
                ..Default::default()
            };
            let start = std::time::Instant::now();
            let mut output = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| reader.content(ui));
            });
            times.push(start.elapsed());
            output.textures_delta.clear();
            text.clear();
            for shape in &output.shapes {
                if let egui::Shape::Text(shape) = &shape.shape {
                    text.push_str(shape.galley.text());
                    text.push('\n');
                }
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
        (text, times)
    }

    fn draw(name: &str, markdown: &str) -> String {
        draw_frames(name, markdown, 3).0
    }

    /// Run with `cargo test --release -p mdsuite-reader -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn measure_large_file() {
        let source: String = (0..60_000)
            .map(|n| format!("Paragraph {n} with **bold** and `code`.\n\n"))
            .collect();
        let start = std::time::Instant::now();
        mdsuite_engine::parse(&source);
        println!(
            "{} KiB parsed in {:?}",
            source.len() / 1024,
            start.elapsed()
        );
        let (_, mut times) = draw_frames("measure", &source, 2000);
        println!("first frames {:?}", &times[..3]);
        times.sort();
        println!("median {:?}, slowest {:?}", times[1000], times[1999]);
    }

    #[test]
    fn draws_every_kind_of_block() {
        let text = draw(
            "blocks",
            "# Title\n\npara **bold** [link](x.md)\n\n- [x] task\n\n1. one\n\n> quote\n\n| a | b |\n|---|--:|\n| c1 | c2 |\n\n```rust\nfn f() {}\n```\n\n![remote](https://example.com/i.png)\n",
        );
        for expected in [
            "Title",
            "bold",
            "link",
            "☑",
            "1.",
            "quote",
            "c2",
            "fn f() {}",
            "remote",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
    }

    #[test]
    fn long_files_only_draw_the_visible_part() {
        let source: String = (0..5000).map(|n| format!("paragraph {n}\n\n")).collect();
        let text = draw("long", &source);
        assert!(text.contains("paragraph 0\n"));
        assert!(!text.contains("paragraph 4999"));
    }

    #[test]
    fn deeply_nested_files_do_not_crash() {
        draw(
            "deep",
            &format!("{}\n\n{} x", "- ".repeat(500), ">".repeat(500)),
        );
    }
}

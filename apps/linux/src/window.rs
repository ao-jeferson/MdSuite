use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::Duration;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use mdsuite_desktop::links::{self, Target};
use mdsuite_desktop::strings::{self, Strings};
use mdsuite_desktop::{library, load, modified_time, OpenFile};

use crate::files::FileList;
use crate::view::DocumentView;

pub const APP_ID: &str = "io.github.ao_jeferson.MdSuite";
const APP_NAME: &str = "MdSuite Reader";
const RELOAD_CHECK: Duration = Duration::from_secs(1);

const CSS: &str = "
textview.document { font-size: 1.12em; }
grid.table { border-top: 1px solid alpha(currentColor, 0.2); border-left: 1px solid alpha(currentColor, 0.2); }
grid.table label { padding: 6px 12px; border-bottom: 1px solid alpha(currentColor, 0.2); border-right: 1px solid alpha(currentColor, 0.2); }
grid.table label.header { font-weight: bold; background: alpha(currentColor, 0.07); }
";

pub struct Reader {
    strings: &'static Strings,
    window: adw::ApplicationWindow,
    title: adw::WindowTitle,
    toasts: adw::ToastOverlay,
    pages: gtk::Stack,
    view: DocumentView,
    files: Rc<FileList>,
    files_button: gtk::ToggleButton,
    outline: gtk::ListView,
    outline_button: gtk::ToggleButton,
    open: RefCell<Option<OpenFile>>,
    sources: RefCell<Vec<PathBuf>>,
    /// Counts scans, so the result of an old one is dropped.
    scan: Cell<u32>,
}

impl Reader {
    pub fn show(app: &adw::Application, paths: Vec<PathBuf>) {
        let strings = strings::for_system();
        load_css();
        let reader = Rc::new_cyclic(|weak: &Weak<Self>| Self::build(app, strings, weak));
        reader.add_actions();
        reader.accept_drops();
        let weak = Rc::downgrade(&reader);
        adw::StyleManager::default().connect_dark_notify(move |_| {
            if let Some(reader) = weak.upgrade() {
                reader.draw(true);
            }
        });
        let weak = Rc::downgrade(&reader);
        glib::timeout_add_local(RELOAD_CHECK, move || match weak.upgrade() {
            Some(reader) => {
                reader.reload_if_changed();
                glib::ControlFlow::Continue
            }
            None => glib::ControlFlow::Break,
        });
        reader.open_paths(paths);
        reader.window.present();
        // The window owns its reader, and drops it when it closes.
        let window = reader.window.clone();
        let owner = RefCell::new(Some(reader));
        window.connect_destroy(move |_| drop(owner.take()));
    }

    fn build(app: &adw::Application, strings: &'static Strings, weak: &Weak<Self>) -> Self {
        let on_link = weak.clone();
        let view = DocumentView::new(move |url| {
            if let Some(reader) = on_link.upgrade() {
                reader.follow(url);
            }
        });
        let on_file = weak.clone();
        let files = FileList::new(strings, move |path| {
            if let Some(reader) = on_file.upgrade() {
                reader.open_file(path, None);
            }
        });
        let outline = gtk::ListView::builder()
            .factory(&heading_factory())
            .single_click_activate(true)
            .css_classes(["navigation-sidebar"])
            .build();
        let on_heading = weak.clone();
        outline.connect_activate(move |list, position| {
            let heading = list.model().and_then(|rows| rows.item(position));
            if let (Some(reader), Some(heading)) = (on_heading.upgrade(), heading) {
                let heading = heading.downcast::<glib::BoxedAnyObject>().unwrap();
                reader.go_to_section(&heading.borrow::<Entry>().id);
            }
        });

        let pages = gtk::Stack::new();
        pages.add_named(
            &adw::StatusPage::builder()
                .icon_name("x-office-document-symbolic")
                .title(strings.welcome)
                .description(strings.welcome_hint)
                .build(),
            Some("welcome"),
        );
        pages.add_named(&view.widget, Some("document"));

        let outline_button = toggle("view-list-bullet-symbolic", strings.outline);
        let files_button = toggle("sidebar-show-symbolic", strings.files);
        let outline_pane = adw::OverlaySplitView::builder()
            .sidebar_position(gtk::PackType::End)
            .content(&pages)
            .sidebar(
                &gtk::ScrolledWindow::builder()
                    .hscrollbar_policy(gtk::PolicyType::Never)
                    .child(&outline)
                    .build(),
            )
            .show_sidebar(false)
            .build();
        let files_pane = adw::OverlaySplitView::builder()
            .content(&outline_pane)
            .sidebar(&files.widget)
            .show_sidebar(false)
            .build();
        for (button, pane) in [
            (&outline_button, &outline_pane),
            (&files_button, &files_pane),
        ] {
            button
                .bind_property("active", pane, "show-sidebar")
                .bidirectional()
                .build();
        }

        let title = adw::WindowTitle::new(APP_NAME, "");
        let header = adw::HeaderBar::builder().title_widget(&title).build();
        header.pack_start(&files_button);
        for (icon, text, action) in [
            ("document-open-symbolic", strings.open, "win.open"),
            ("folder-symbolic", strings.open_folder, "win.open-folder"),
        ] {
            header.pack_start(
                &gtk::Button::builder()
                    .icon_name(icon)
                    .tooltip_text(text)
                    .action_name(action)
                    .build(),
            );
        }
        header.pack_end(&outline_button);
        header.pack_end(
            &gtk::Button::builder()
                .icon_name("weather-clear-night-symbolic")
                .tooltip_text(strings.theme)
                .action_name("win.theme")
                .build(),
        );

        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&files_pane));
        let page = adw::ToolbarView::builder().content(&toasts).build();
        page.add_top_bar(&header);
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title(APP_NAME)
            .default_width(1100)
            .default_height(780)
            .width_request(360)
            .height_request(300)
            .content(&page)
            .build();
        // In a narrow window the side panes float over the text.
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            800.0,
            adw::LengthUnit::Sp,
        ));
        narrow.add_setter(&files_pane, "collapsed", Some(&true.to_value()));
        narrow.add_setter(&outline_pane, "collapsed", Some(&true.to_value()));
        window.add_breakpoint(narrow);

        Self {
            strings,
            window,
            title,
            toasts,
            pages,
            view,
            files,
            files_button,
            outline,
            outline_button,
            open: RefCell::default(),
            sources: RefCell::default(),
            scan: Cell::default(),
        }
    }

    fn add_actions(self: &Rc<Self>) {
        let add = |name: &str, run: fn(&Rc<Self>)| {
            let action = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(reader) = weak.upgrade() {
                    run(&reader);
                }
            });
            self.window.add_action(&action);
        };
        add("open", |reader| reader.pick(false));
        add("open-folder", |reader| reader.pick(true));
        add("refresh", |reader| reader.scan_sources(false));
        add("theme", |_| {
            let style = adw::StyleManager::default();
            style.set_color_scheme(if style.is_dark() {
                adw::ColorScheme::ForceLight
            } else {
                adw::ColorScheme::ForceDark
            });
        });
    }

    fn accept_drops(self: &Rc<Self>) {
        let drop = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        // Before the text view, which would take the drop as text.
        drop.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(self);
        drop.connect_drop(move |_, value, _, _| {
            let (Some(reader), Ok(files)) = (weak.upgrade(), value.get::<gdk::FileList>()) else {
                return false;
            };
            let files = files.files();
            reader.open_paths(files.iter().filter_map(FileExt::path).collect());
            true
        });
        self.window.add_controller(drop);
    }

    fn pick(self: &Rc<Self>, folder: bool) {
        let dialog = gtk::FileDialog::new();
        let weak = Rc::downgrade(self);
        let done = move |picked: Result<gio::File, glib::Error>| {
            // Closing the dialog is an error too, and needs no message.
            if let (Some(reader), Ok(file)) = (weak.upgrade(), picked) {
                reader.open_paths(file.path().into_iter().collect());
            }
        };
        let window = Some(&self.window);
        if folder {
            dialog.select_folder(window, gio::Cancellable::NONE, done);
            return;
        }
        let markdown = gtk::FileFilter::new();
        markdown.set_name(Some("Markdown"));
        for extension in links::MARKDOWN_EXTENSIONS {
            markdown.add_suffix(extension);
        }
        let any = gtk::FileFilter::new();
        any.set_name(Some("*"));
        any.add_pattern("*");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.extend_from_slice(&[markdown, any]);
        dialog.set_filters(Some(&filters));
        dialog.open(window, gio::Cancellable::NONE, done);
    }

    /// Open one file on its own, or list the documents of folders and of
    /// several files at once.
    fn open_paths(self: &Rc<Self>, paths: Vec<PathBuf>) {
        match paths.as_slice() {
            [] => {}
            [file] if !file.is_dir() => self.open_file(file, None),
            _ => {
                *self.sources.borrow_mut() = paths;
                self.files_button.set_visible(true);
                self.files_button.set_active(true);
                self.scan_sources(true);
            }
        }
    }

    fn scan_sources(self: &Rc<Self>, open_first: bool) {
        let scan = self.scan.get() + 1;
        self.scan.set(scan);
        self.files.set_status(Some(self.strings.scanning));
        let sources = self.sources.borrow().clone();
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let found = gio::spawn_blocking(move || library::scan(&sources)).await;
            let (Some(reader), Ok(found)) = (weak.upgrade(), found) else {
                return;
            };
            if reader.scan.get() != scan {
                return;
            }
            let first = found.tree.first_document().cloned();
            reader.files.set_status(match (&first, found.truncated) {
                (None, _) => Some(reader.strings.no_files),
                (_, true) => Some(reader.strings.truncated),
                _ => None,
            });
            reader.files.set_tree(found.tree);
            if let Some(first) = first.filter(|_| open_first) {
                reader.open_file(&first, None);
            }
        });
    }

    fn open_file(&self, path: &Path, section: Option<&str>) {
        match load(path, self.strings) {
            Ok(file) => {
                let name = library::file_name(path);
                self.window.set_title(Some(&format!("{name} – {APP_NAME}")));
                self.title.set_title(&name);
                let folder = folder_of(path).display().to_string();
                self.title.set_subtitle(&folder);
                *self.open.borrow_mut() = Some(file);
                self.pages.set_visible_child_name("document");
                if !self.outline_button.is_visible() {
                    self.outline_button.set_visible(true);
                    self.outline_button.set_active(true);
                }
                self.draw(false);
                if let Some(section) = section {
                    self.go_to_section(section);
                }
            }
            Err(reason) => {
                let failed = self.strings.open_failed;
                self.say(&format!("{failed} {}: {reason}", path.display()));
            }
        }
    }

    fn draw(&self, keep_position: bool) {
        let open = self.open.borrow();
        let Some(file) = &*open else { return };
        let position = self.view.position();
        let dark = adw::StyleManager::default().is_dark();
        self.view
            .show(&file.document, folder_of(&file.path), self.strings, dark);
        self.view
            .set_position(if keep_position { position } else { 0 });
        let headings = file.document.outline();
        let headings: Vec<_> = headings
            .into_iter()
            .map(|heading| {
                glib::BoxedAnyObject::new(Entry {
                    id: heading.id.clone(),
                    text: heading.text(),
                    level: heading.level,
                })
            })
            .collect();
        let rows = gio::ListStore::new::<glib::BoxedAnyObject>();
        rows.extend_from_slice(&headings);
        self.outline
            .set_model(Some(&gtk::NoSelection::new(Some(rows))));
    }

    /// Pick up edits made in another program, keeping the reading position.
    fn reload_if_changed(&self) {
        let updated = {
            let open = self.open.borrow();
            let Some(file) = &*open else { return };
            let modified = modified_time(&file.path);
            // A missing file is usually an editor saving; keep the last text.
            if modified.is_none() || modified == file.modified {
                return;
            }
            load(&file.path, self.strings)
        };
        if let Ok(updated) = updated {
            *self.open.borrow_mut() = Some(updated);
            self.draw(true);
        }
    }

    fn go_to_section(&self, id: &str) {
        if !self.view.scroll_to_heading(id) {
            self.say(&format!("{} {id}", self.strings.missing_section));
        }
    }

    fn follow(&self, url: &str) {
        let target = match &*self.open.borrow() {
            Some(file) => links::resolve(url, folder_of(&file.path)),
            None => return,
        };
        match target {
            Target::Web(url) => gtk::UriLauncher::new(&url).launch(
                Some(&self.window),
                gio::Cancellable::NONE,
                |_| {},
            ),
            Target::Section(id) => self.go_to_section(&id),
            Target::Document(path, section) => self.open_file(&path, section.as_deref()),
            Target::Unsupported => {
                self.say(&format!("{} {url}", self.strings.unsupported_link));
            }
        }
    }

    fn say(&self, message: &str) {
        let toast = adw::Toast::new(message);
        toast.set_use_markup(false);
        self.toasts.add_toast(toast);
    }
}

/// A heading in the outline.
struct Entry {
    id: String,
    text: String,
    level: u8,
}

fn heading_factory() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let label = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        item.set_child(Some(&label));
    });
    factory.connect_bind(|_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let heading = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
        let heading = heading.borrow::<Entry>();
        let label = item.child().and_downcast::<gtk::Label>().unwrap();
        label.set_text(&heading.text);
        label.set_margin_start(i32::from(heading.level - 1) * 12);
    });
    factory
}

fn toggle(icon: &str, text: &str) -> gtk::ToggleButton {
    gtk::ToggleButton::builder()
        .icon_name(icon)
        .tooltip_text(text)
        .visible(false)
        .build()
}

fn folder_of(path: &Path) -> &Path {
    path.parent().unwrap_or(Path::new(""))
}

fn load_css() {
    thread_local!(static LOADED: Cell<bool> = const { Cell::new(false) });
    let Some(display) = gdk::Display::default().filter(|_| !LOADED.replace(true)) else {
        return;
    };
    let css = gtk::CssProvider::new();
    css.load_from_string(CSS);
    let priority = gtk::STYLE_PROVIDER_PRIORITY_APPLICATION;
    gtk::style_context_add_provider_for_display(&display, &css, priority);
}

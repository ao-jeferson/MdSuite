//! The list of Markdown files of a folder.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use mdsuite_desktop::library::{file_name, Folder};
use mdsuite_desktop::strings::Strings;

/// One row. Folders are shared, so expanding one copies nothing.
#[derive(Clone)]
enum Entry {
    Folder(Rc<Node>),
    File(PathBuf),
}

struct Node {
    name: String,
    folders: Vec<Rc<Node>>,
    files: Vec<PathBuf>,
}

impl Node {
    fn new(folder: Folder) -> Rc<Self> {
        Rc::new(Self {
            name: folder.name,
            folders: folder.folders.into_iter().map(Node::new).collect(),
            files: folder.files,
        })
    }

    fn rows(&self) -> gio::ListStore {
        let folders = self.folders.iter().cloned().map(Entry::Folder);
        let files = self.files.iter().cloned().map(Entry::File);
        store(folders.chain(files))
    }

    fn find(&self, filter: &str, out: &mut Vec<Entry>) {
        for folder in &self.folders {
            folder.find(filter, out);
        }
        let matches = |file: &&PathBuf| file_name(file).to_lowercase().contains(filter);
        out.extend(self.files.iter().filter(matches).cloned().map(Entry::File));
    }
}

fn store(entries: impl Iterator<Item = Entry>) -> gio::ListStore {
    let store = gio::ListStore::new::<glib::BoxedAnyObject>();
    let rows: Vec<_> = entries.map(glib::BoxedAnyObject::new).collect();
    store.extend_from_slice(&rows);
    store
}

pub struct FileList {
    pub widget: gtk::Box,
    list: gtk::ListView,
    filter: gtk::SearchEntry,
    status: gtk::Label,
    tree: RefCell<Option<Rc<Node>>>,
}

impl FileList {
    pub fn new(strings: &'static Strings, open: impl Fn(&Path) + 'static) -> Rc<Self> {
        let filter = gtk::SearchEntry::builder()
            .placeholder_text(strings.filter)
            .hexpand(true)
            .build();
        let refresh = gtk::Button::builder()
            .icon_name("view-refresh-symbolic")
            .tooltip_text(strings.refresh)
            .action_name("win.refresh")
            .css_classes(["flat"])
            .build();
        let top = gtk::Box::builder()
            .spacing(6)
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(6)
            .margin_end(6)
            .build();
        top.append(&filter);
        top.append(&refresh);

        let list = gtk::ListView::builder()
            .factory(&row_factory())
            .single_click_activate(true)
            .css_classes(["navigation-sidebar"])
            .build();
        list.connect_activate(move |list, position| {
            let Some(row) = list.model().and_then(|rows| rows.item(position)) else {
                return;
            };
            let row = row.downcast::<gtk::TreeListRow>().unwrap();
            match entry(&row) {
                Entry::Folder(_) => row.set_expanded(!row.is_expanded()),
                Entry::File(path) => open(&path),
            }
        });
        let status = gtk::Label::builder()
            .wrap(true)
            .margin_start(12)
            .margin_end(12)
            .margin_bottom(6)
            .css_classes(["dim-label"])
            .visible(false)
            .build();
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        widget.append(&top);
        widget.append(&status);
        widget.append(
            &gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Never)
                .vexpand(true)
                .child(&list)
                .build(),
        );

        let files = Rc::new(Self {
            widget,
            list,
            filter,
            status,
            tree: RefCell::new(None),
        });
        let weak = Rc::downgrade(&files);
        files.filter.connect_search_changed(move |_| {
            if let Some(files) = weak.upgrade() {
                files.fill();
            }
        });
        files
    }

    pub fn set_status(&self, text: Option<&str>) {
        self.status.set_visible(text.is_some());
        self.status.set_text(text.unwrap_or_default());
    }

    pub fn set_tree(&self, tree: Folder) {
        *self.tree.borrow_mut() = Some(Node::new(tree));
        self.fill();
    }

    fn fill(&self) {
        let Some(tree) = self.tree.borrow().clone() else {
            return;
        };
        let filter = self.filter.text().to_lowercase();
        let rows = if filter.is_empty() {
            tree.rows()
        } else {
            let mut found = Vec::new();
            tree.find(&filter, &mut found);
            store(found.into_iter())
        };
        let rows = gtk::TreeListModel::new(rows, false, false, |row| {
            let row = row.downcast_ref::<glib::BoxedAnyObject>().unwrap();
            match &*row.borrow::<Entry>() {
                Entry::Folder(folder) => Some(folder.rows().upcast()),
                Entry::File(_) => None,
            }
        });
        if tree.folders.len() == 1 {
            if let Some(row) = rows.row(0) {
                row.set_expanded(true);
            }
        }
        self.list
            .set_model(Some(&gtk::NoSelection::new(Some(rows))));
    }
}

fn entry(row: &gtk::TreeListRow) -> Entry {
    let item = row.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
    let entry = item.borrow::<Entry>().clone();
    entry
}

fn row_factory() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        line.append(&gtk::Image::new());
        line.append(
            &gtk::Label::builder()
                .ellipsize(gtk::pango::EllipsizeMode::Middle)
                .xalign(0.0)
                .build(),
        );
        let expander = gtk::TreeExpander::builder().child(&line).build();
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        item.set_child(Some(&expander));
    });
    factory.connect_bind(|_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let row = item.item().and_downcast::<gtk::TreeListRow>().unwrap();
        let expander = item.child().and_downcast::<gtk::TreeExpander>().unwrap();
        expander.set_list_row(Some(&row));
        let line = expander.child().unwrap();
        let icon = line.first_child().and_downcast::<gtk::Image>().unwrap();
        let label = line.last_child().and_downcast::<gtk::Label>().unwrap();
        let (name, picture) = match entry(&row) {
            Entry::Folder(folder) => (folder.name.clone(), "folder-symbolic"),
            Entry::File(path) => (file_name(&path), "text-x-generic-symbolic"),
        };
        icon.set_icon_name(Some(picture));
        label.set_text(&name);
        expander.set_tooltip_text(Some(&name));
    });
    factory
}

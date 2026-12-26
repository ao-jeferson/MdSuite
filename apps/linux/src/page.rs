//! A text view that draws the boxes of code and the bars of quotes.

use std::cell::RefCell;

use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, prelude::*};

/// Room between the text of a band and its border.
const PADDING: f32 = 6.0;
const BAR_WIDTH: f32 = 4.0;

/// A stretch of text with something drawn behind it.
pub struct Band {
    pub start: i32,
    pub end: i32,
    pub indent: i32,
    pub color: gdk::RGBA,
    pub is_quote: bool,
}

glib::wrapper! {
    pub struct Page(ObjectSubclass<Imp>)
        @extends gtk::TextView, gtk::Widget,
        @implements gtk::Accessible, gtk::AccessibleText, gtk::Buildable,
            gtk::ConstraintTarget, gtk::Scrollable;
}

impl Page {
    pub fn set_bands(&self, bands: Vec<Band>) {
        *self.imp().bands.borrow_mut() = bands;
    }
}

#[derive(Default)]
pub struct Imp {
    bands: RefCell<Vec<Band>>,
}

#[glib::object_subclass]
impl ObjectSubclass for Imp {
    const NAME: &'static str = "MdSuitePage";
    type Type = Page;
    type ParentType = gtk::TextView;
}

impl ObjectImpl for Imp {}
impl WidgetImpl for Imp {}

impl TextViewImpl for Imp {
    fn snapshot_layer(&self, layer: gtk::TextViewLayer, snapshot: gtk::Snapshot) {
        if layer != gtk::TextViewLayer::BelowText {
            return;
        }
        let page = self.obj();
        let shown = page.visible_rect();
        let first = page.line_at_y(shown.y()).0.offset();
        let mut last = page.line_at_y(shown.y() + shown.height()).0;
        last.forward_line();
        let last = last.offset();
        let buffer = page.buffer();
        let left = page.left_margin();
        let width = page.width() - left - page.right_margin();
        for band in self.bands.borrow().iter() {
            if band.end <= first || band.start > last {
                continue;
            }
            let (top, _) = page.line_yrange(&buffer.iter_at_offset(band.start));
            let (y, height) = page.line_yrange(&buffer.iter_at_offset(band.end - 1));
            let x = (left + band.indent) as f32;
            let width = (width - band.indent) as f32;
            let (top, bottom) = (top as f32, (y + height) as f32);
            if band.is_quote {
                let bar = graphene::Rect::new(x, top, BAR_WIDTH, bottom - top);
                snapshot.append_color(&band.color, &bar);
                continue;
            }
            let area = graphene::Rect::new(x, top - PADDING, width, bottom - top + 2.0 * PADDING);
            snapshot.push_rounded_clip(&gsk::RoundedRect::from_rect(area, 6.0));
            snapshot.append_color(&band.color, &area);
            snapshot.pop();
        }
    }
}

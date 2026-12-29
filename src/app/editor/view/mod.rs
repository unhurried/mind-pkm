//! Rendering an editor window: the menu bar, the page as rendered blocks with
//! the active region as a text editor, the table being edited, the outline,
//! the status bar and dialogs.
//!
//! `document` lays out the page, `blocks` and `inline` render its blocks and
//! their text, `active` the region being edited, `chrome` the bars, menus,
//! outline and dialogs, and `theme` holds the colors, fonts and sizes.
//!
//! Text is laid out in pieces of one line (no line breaks inside), each in a
//! widget that reports where the pointer is in it, so that a click can be
//! mapped back to the source (`hit_test`).

mod active;
mod blocks;
mod chrome;
mod document;
mod heading;
mod hit;
mod image_menu;
mod inline;
mod rich;
mod table_widths;
mod theme;

pub use document::Placement;
#[cfg(test)]
pub use hit::HitRun;
pub use hit::{HitInfo, caret_in, hit_test, link_at, piece_key};
pub use table_widths::WidthCache;
pub use theme::{BODY_SIZE, Palette, TEXT_LINE_HEIGHT, code_font, code_text_style, region_text_style};

use super::modal::modal;
use super::render::RenderCache;
use super::{Editor, EditorMsg, EditorPrefs};
use crate::app::arrow_cursor::arrow_cursor;
use crate::app::press_point::press_at;
use crate::app::right_press::right_press_at;
use chrome::dialog_view;
use iced::widget::{Stack, column, container, mouse_area, row, space, stack};
use iced::{Color, Element, Fill, Font};

/// The link of a span: its destination and the source offset of its text.
#[derive(Debug, Clone, PartialEq)]
struct SpanLink {
    dest: String,
    at: usize,
}

/// What rendering needs besides the editor.
#[derive(Clone, Copy)]
struct Ctx<'a> {
    editor: &'a Editor,
    p: Palette,
    zoom: f32,
    renders: &'a RenderCache,
    /// The source offsets the find bar highlights.
    matches: &'a [std::ops::Range<usize>],
    /// The match that is selected (start, end).
    current: Option<(usize, usize)>,
}

impl Ctx<'_> {
    fn size(&self, scale: f32) -> f32 {
        BODY_SIZE * self.zoom * scale
    }
}

/// How a piece of text is set: its base size, font and color.
#[derive(Debug, Clone, Copy)]
struct TextBase {
    size: f32,
    font: Font,
    color: Color,
}

impl Editor {
    pub fn view<'a>(&'a self, prefs: &'a EditorPrefs, renders: &'a RenderCache) -> Element<'a, EditorMsg> {
        let p = Palette::new(prefs.dark);
        let matches = self.find.as_ref().filter(|b| !b.query.is_empty()).map_or(&[][..], |b| &b.matches[..]);
        let current = self.current_match().map(|m| (m.start, m.end));
        let ctx = Ctx { editor: self, p, zoom: prefs.zoom, renders, matches, current };
        let document = self.document(&ctx, prefs);
        // The outline and the find bar keep their places when hidden, so that
        // the page's widgets (its scroll position) stay where they are.
        let outline: Element<EditorMsg> = if self.outline { self.outline_view(&ctx) } else { space().into() };
        let assets: Element<EditorMsg> = match &self.assets {
            Some(pane) => self.assets_view(pane, p),
            None => space().into(),
        };
        let find: Element<EditorMsg> = match &self.find {
            Some(bar) => self.find_bar(bar, p),
            None => space().into(),
        };
        let body = row![outline, document, assets];
        let main = column![self.menu_bar(p), find, container(body).height(Fill), self.status_bar(p, prefs)];
        let main = container(main).style(move |_| container::background(p.bg).color(p.text));
        let mut layers: Stack<EditorMsg> = stack![main].width(Fill).height(Fill);
        if let Some(i) = self.menu {
            layers = layers.push(self.menu_dropdown(i, p, prefs));
        }
        if let Some(at) = self.table_ui.menu {
            layers = layers.push(self.cell_menu_view(at, p));
        }
        if let Some(at) = self.context_menu {
            layers = layers.push(self.context_menu_view(at, p));
        }
        if let Some((at, image)) = self.image_menu {
            layers = layers.push(self.image_menu_view(at, image, p));
        }
        if let Some(pane) = &self.assets {
            if let Some(menu) = &pane.menu {
                layers = layers.push(self.asset_menu_view(menu, p));
            }
            if let Some(drag) = pane.drag.as_ref().filter(|d| d.dragging) {
                layers = layers.push(self.drag_label(drag, p));
            }
        }
        if let Some(viewer) = &self.viewer {
            // Over everything, taking the keyboard from the page under it.
            layers = layers.push(modal(viewer.view(self.window_size, p.bg), EditorMsg::Key));
        }
        if let Some(dialog) = self.dialogs.front() {
            layers = layers.push(dialog_view(dialog, p, self.id("rename")));
        }
        // Where the pointer is while an item of the assets pane is pressed (a
        // dragged item follows it), else where a press is (a drag starts or an
        // item's menu opens there).
        let mut root = mouse_area(layers);
        if self.asset_pressed() {
            root = root.on_move(EditorMsg::PointerAt);
        }
        let root = press_at(root, EditorMsg::PointerAt);
        // Where a right click is, for the menu it opens.
        super::deferred_input::DeferredInput::wrap(
            arrow_cursor(right_press_at(root, EditorMsg::RightPressedAt)),
            self.id("deferred-input"),
            self.vertical_entry.is_some() || self.replaying_input,
        )
    }
}

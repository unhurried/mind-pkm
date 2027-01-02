//! Rendering: the menu bar, the mind map, the search panel, dialogs.
//!
//! The menus are in `MENUS`. Widgets are built only for the nodes near the
//! visible part of the map (`App::near_view`: the view as last told or
//! scrolled to, with a margin; `scroll_watch` tells the map where it is when
//! the visible part comes within half the margin of the edge of those). The
//! edges are drawn whole on one canvas.

use super::command::{Command, TaskCommand};
use super::dialog::{Dialog, MapChanged};
use super::doc::{Doc, Draft};
use super::drag::DropPlace;
use super::layout::{MapLayout, NodeBox};
use super::node_edit::{self, NODE_EDIT_ID};
use super::placed;
use super::scroll_watch::scroll_watch;
use super::search_panel::{RESULTS_SCROLL_ID, ROW_HEIGHT, SCOPES, SEARCH_INPUT_ID, SORTS, SearchMsg};
use super::ui::{self, DialogStyle, Menu, MenuStyle};
use super::{App, DIALOG_INPUT_ID, MAP_SCROLL_ID, MapMsg, Message};
use crate::mindmap::{ICON_CHECKMARK, MindMap, NodeId};
use crate::pkm;
use crate::pkm::closed::Closed;
use crate::search::{self, SearchHit, Snippet};
use iced::advanced::text::{Paragraph as _, Shaping, Wrapping};
use iced::widget::canvas::{self, Cache, Path, Stroke};
use iced::widget::text::{LineHeight, Span};
use iced::widget::{
    Column, Stack, button, canvas as canvas_widget, center, column, container, mouse_area, pick_list, pin, rich_text,
    row, scrollable, space, stack, text, text_editor, text_input, tooltip,
};
use iced::{
    Alignment, Background, Border, Color, Element, Fill, Font, Point, Rectangle, Renderer, Shadow, Size, Theme, Vector,
    border, mouse,
};
use std::collections::HashMap;

/// The font of the whole application (the default font, and the one node
/// texts are measured with). Where it is missing, the system fallback fonts
/// are used.
pub const APP_FONT: Font = Font::with_name("Meiryo UI");

// The node sizes at 100% zoom.
const NODE_FONT_SIZE: f32 = 14.0;
/// The line height of node texts and icons, relative to the font size.
const NODE_LINE_HEIGHT: f32 = 1.2;
/// Node texts wrap at this width; below root > ToDo (long sentences copied
/// from the Next Steps) at `TODO_ITEM_MAX_TEXT_WIDTH`.
const NODE_MAX_TEXT_WIDTH: f32 = 400.0;
const TODO_ITEM_MAX_TEXT_WIDTH: f32 = 800.0;
/// The width a node's text box has at least while its text is edited, and the
/// room it keeps for the caret at the end of a line (at 100% zoom).
const EDIT_MIN_WIDTH: f32 = 24.0;
const EDIT_CARET_ROOM: f32 = 3.0;
const NODE_PADDING: [f32; 2] = [1.0, 7.0];
const ICON_WIDTH: f32 = 18.0;
const ROW_SPACING: f32 = 3.0;
const LINK_FONT_SIZE: f32 = 13.0;
const NODE_RADIUS: f32 = 5.0;
const FOLD_MARKER_SIZE: f32 = 18.0;
const FOLD_MARKER_FONT_SIZE: f32 = 9.0;
const EDGE_WIDTH: f32 = 1.0;
/// Where the edges to a node's children branch: the share of the gap between
/// the node and its children.
const EDGE_BRANCH: f32 = 0.5;
/// The radius of the edges' corners (at 100% zoom).
const EDGE_RADIUS: f32 = 12.0;

const EDGE_COLOR: Color = Color::from_rgb(0.55, 0.58, 0.62);
pub const SELECTED_BG: Color = Color::from_rgb(0.80, 0.88, 1.0);
pub const SELECTED_BORDER: Color = Color::from_rgb(0.23, 0.48, 0.90);
pub const MAP_BG: Color = Color::WHITE;
pub const MUTED: Color = Color::from_rgb(0.40, 0.42, 0.46);
const CHECK_COLOR: Color = Color::from_rgb(0.13, 0.60, 0.25);
const HIGHLIGHT_BG: Color = Color::from_rgb(1.0, 0.878, 0.4);
pub const LINK_COLOR: Color = Color::from_rgb(0.2, 0.4, 0.8);
pub const RED: Color = Color::from_rgb(0.8, 0.2, 0.2);
/// The menu and status bars.
pub const BAR_BG: Color = Color::from_rgb(0.95, 0.96, 0.97);
pub const BAR_BORDER: Color = Color::from_rgb(0.85, 0.86, 0.88);
pub(in crate::app) const MENU_OPEN_BG: Color = Color::from_rgb(0.88, 0.90, 0.94);
const PANEL_BORDER: Color = Color::from_rgb(0.8, 0.82, 0.85);

/// The menu bar and menus.
const MENU_STYLE: MenuStyle = MenuStyle {
    padding: 10.0,
    label: None,
    bar: BAR_BG,
    bar_border: BAR_BORDER,
    open: MENU_OPEN_BG,
    width: 340.0,
    item_padding: [5.0, 12.0],
    mark_width: 14.0,
    item_text: Color::BLACK,
    shortcut: MUTED,
    item_hover: SELECTED_BG,
    background: Color::WHITE,
    border: Color::from_rgb(0.75, 0.77, 0.80),
    shadow: Some(Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, 0.2),
        offset: Vector::new(0.0, 2.0),
        blur_radius: 8.0,
    }),
};

const DIALOG_STYLE: DialogStyle = DialogStyle {
    background: Color::WHITE,
    border: Color::from_rgb(0.7, 0.72, 0.75),
    shadow: Some(Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, 0.3),
        offset: Vector::new(0.0, 4.0),
        blur_radius: 16.0,
    }),
    text: Some(Color::BLACK),
    button_width: 100.0,
};

pub const MENUS: &[Menu<Command>] = &[
    (
        "File",
        &[
            ("New", "", Command::New),
            ("Open...", "", Command::Open),
            ("Save", "Ctrl+S", Command::Save),
            ("Save As...", "Ctrl+Shift+S", Command::SaveAs),
            ("Exit", "Ctrl+Q", Command::Exit),
        ],
    ),
    (
        "Edit",
        &[
            ("Undo", "Ctrl+Z", Command::Undo),
            ("Redo", "Ctrl+Y", Command::Redo),
            ("New Child Node", "Tab / Insert", Command::NewChild),
            ("New Sibling Node", "Enter", Command::NewSibling),
            ("Edit Node Text", "Ctrl+E", Command::EditText),
            ("Cut", "Ctrl+X", Command::Cut),
            ("Copy", "Ctrl+C", Command::Copy),
            ("Paste", "Ctrl+V", Command::Paste),
            ("Move Up", "Ctrl+Up", Command::MoveUp),
            ("Move Down", "Ctrl+Down", Command::MoveDown),
            ("Make Child of Node Above", "Ctrl+Right", Command::Indent),
            ("Make Sibling of Parent", "Ctrl+Left", Command::Outdent),
            ("Fold / Unfold", "Space", Command::ToggleFold),
            ("Set Link...", "Ctrl+K", Command::SetLink),
            ("Center Selected Node", "Esc", Command::CenterSelected),
        ],
    ),
    (
        "View",
        &[
            ("Map", "", Command::ShowMap),
            ("Tasks", "", Command::ShowTasks),
            ("Switch between Map and Tasks", "Ctrl+T", Command::ToggleTasks),
            ("Show Archived & Done", "Ctrl+H", Command::ShowClosed),
            ("Zoom In", "Ctrl++", Command::ZoomIn),
            ("Zoom Out", "Ctrl+-", Command::ZoomOut),
            ("Reset Zoom", "Ctrl+0", Command::ZoomReset),
        ],
    ),
    (
        "PKM",
        &[
            ("Open", "F1 / Ctrl+O", Command::PkmOpen),
            ("Edit", "F2", Command::PkmEdit),
            ("Fold One Level", "F3", Command::FoldOneLevel),
            ("Unfold One Level", "F4", Command::UnfoldOneLevel),
            ("Filter", "F5 / Ctrl+Shift+F", Command::Filter),
            ("Search", "F6 / Ctrl+F", Command::Search),
            ("Toggle Checkmark", "F7", Command::ToggleCheckmark),
            ("Add to ToDo", "F8", Command::AddToToDo),
            ("Archive", "", Command::Archive),
            ("Unarchive", "", Command::Unarchive),
            ("New Page", "F9 / Ctrl+N", Command::NewPage),
            ("New Task Page", "", Command::NewTaskPage),
            ("Make Task", "", Command::MakeTask),
            ("New Directory", "F10 / Ctrl+Shift+N", Command::NewDirectory),
            ("Delete", "F11 / Delete", Command::PkmDelete),
            ("Delete without Confirmation", "Ctrl+F11 / Ctrl+Delete", Command::PkmDeleteNow),
            ("Update Next Steps and Search Index", "F12", Command::Update),
            ("Add Assets", "", Command::AddAssets),
            ("Open Assets Directory", "", Command::OpenAssetsDirectory),
            ("Find Unlinked", "", Command::FindUnlinked),
            ("Add / Update Claude Code Files", "", Command::AddClaudeFiles),
            ("Open Externally", "", Command::OpenExternally),
            ("Use Built-in Editor", "", Command::ToggleBuiltinEditor),
        ],
    ),
    (
        "Task",
        &[
            ("Complete", "Space", Command::Task(TaskCommand::Complete)),
            ("Open Page", "Enter / F1 / Ctrl+O", Command::Task(TaskCommand::OpenPage)),
            ("Show in Map", "", Command::Task(TaskCommand::ShowInMap)),
            ("New Task...", "Insert", Command::Task(TaskCommand::New)),
            ("New Task Page...", "", Command::Task(TaskCommand::NewPage)),
            ("Convert to Task Page...", "", Command::Task(TaskCommand::ToPage)),
            ("New Task in Page...", "", Command::Task(TaskCommand::NewInPage)),
            ("Cancel Task", "", Command::Task(TaskCommand::Cancel)),
            ("Archive Task", "", Command::Task(TaskCommand::Archive)),
            ("Edit Task...", "F2 / Ctrl+E", Command::Task(TaskCommand::Edit)),
            ("Due Date...", "Ctrl+D", Command::Task(TaskCommand::DueDate)),
            ("Move to Top", "", Command::Task(TaskCommand::MoveToTop)),
            ("Move Up", "Ctrl+Up", Command::Task(TaskCommand::MoveUp)),
            ("Move Down", "Ctrl+Down", Command::Task(TaskCommand::MoveDown)),
            ("Add to ToDo", "F8", Command::Task(TaskCommand::Add)),
            ("Remove from ToDo", "F11 / Delete", Command::Task(TaskCommand::Remove)),
            ("Show Done Tasks", "", Command::Task(TaskCommand::ShowDone)),
            ("Fold All", "", Command::Task(TaskCommand::FoldAll)),
            ("Unfold All", "", Command::Task(TaskCommand::UnfoldAll)),
        ],
    ),
    ("Migrate", &[("Convert archive Folders...", "", Command::ConvertArchiveFolders)]),
    ("Help", &[("About Mind PKM...", "", Command::About), ("Licenses...", "", Command::Licenses)]),
];

/// A node's right-click menu: commands of the menu bar, None for a separator.
pub const NODE_MENU: &[Option<Command>] = &[
    Some(Command::NewChild),
    Some(Command::NewSibling),
    Some(Command::EditText),
    None,
    Some(Command::Cut),
    Some(Command::Copy),
    Some(Command::Paste),
    None,
    Some(Command::ToggleFold),
    Some(Command::SetLink),
    None,
    Some(Command::PkmOpen),
    Some(Command::PkmEdit),
    Some(Command::ToggleCheckmark),
    Some(Command::AddToToDo),
    Some(Command::Archive),
    Some(Command::Unarchive),
    Some(Command::NewPage),
    Some(Command::NewTaskPage),
    Some(Command::MakeTask),
    Some(Command::NewDirectory),
    Some(Command::PkmDelete),
    Some(Command::OpenExternally),
    Some(Command::OpenAssetsDirectory),
];

/// The right-click menu of empty map space.
pub const MAP_MENU: &[Option<Command>] = &[
    Some(Command::Paste),
    None,
    Some(Command::CenterSelected),
    Some(Command::ZoomIn),
    Some(Command::ZoomOut),
    Some(Command::ZoomReset),
    None,
    Some(Command::Update),
];

/// Context menus are narrower than the menu bar's menus.
const CONTEXT_MENU_STYLE: MenuStyle = MenuStyle { width: 300.0, ..MENU_STYLE };

// --- Measuring ---

/// The size of a node's text as the text widget lays it out at the zoom (the
/// same font size for every node, the root included), not rounded.
fn measure_text(content: &str, max_width: f32, zoom: f32) -> Size {
    let content = if content.is_empty() { " " } else { content };
    let p = iced::advanced::graphics::text::Paragraph::with_text(iced::advanced::Text {
        content,
        bounds: Size::new(max_width * zoom, f32::INFINITY),
        size: (NODE_FONT_SIZE * zoom).into(),
        line_height: LineHeight::Relative(NODE_LINE_HEIGHT),
        font: APP_FONT,
        align_x: iced::advanced::text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: Shaping::Advanced,
        wrapping: Wrapping::WordOrGlyph,
    });
    p.min_bounds()
}

/// Whether the node is below the root's ToDo node (ToDo itself is not).
fn is_below_todo(map: &MindMap, id: NodeId) -> bool {
    let root = map.root();
    let mut node = id;
    while let Some(parent) = map.parent(node) {
        if parent == root {
            return node != id && map.text_ref(node) == pkm::TODO_NODE_NAME;
        }
        node = parent;
    }
    false
}

/// The width at 100% zoom a node's text wraps at.
fn max_text_width(map: &MindMap, id: NodeId) -> f32 {
    if is_below_todo(map, id) { TODO_ITEM_MAX_TEXT_WIDTH } else { NODE_MAX_TEXT_WIDTH }
}

/// The sizes of the node texts measured, at 100% zoom: by text, for the
/// narrower width and the wider one they wrap at (looked up by the text as
/// it is, without making a key).
#[derive(Debug, Default)]
pub struct MeasureCache {
    sizes: [HashMap<String, Size>; 2],
}

impl MeasureCache {
    /// The size of `text` at 100%, if it was measured; `wide`: wrapped at
    /// the wider width.
    pub fn get(&self, text: &str, wide: bool) -> Option<Size> {
        self.sizes[usize::from(wide)].get(text).copied()
    }

    fn insert(&mut self, text: &str, wide: bool, size: Size) {
        self.sizes[usize::from(wide)].insert(text.to_string(), size);
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.sizes.iter().map(HashMap::len).sum()
    }
}

/// The size of a node's text at the zoom, from its size at 100%: the text
/// layout is not hinted, so at any zoom the text breaks into the same lines
/// and every size grows with the font size. Rounded up, a pixel wider.
pub fn text_at_zoom(at_100: Size, zoom: f32) -> Size {
    Size::new((at_100.width * zoom).ceil() + 1.0, (at_100.height * zoom).ceil())
}

/// The size of a text at the zoom; `cache` holds the sizes at 100%, so that
/// a text is measured once, whatever the zoom.
fn text_size(cache: &mut MeasureCache, text: &str, wide: bool, zoom: f32) -> Size {
    let at_100 = match cache.get(text, wide) {
        Some(size) => size,
        None => {
            let max_width = if wide { TODO_ITEM_MAX_TEXT_WIDTH } else { NODE_MAX_TEXT_WIDTH };
            let size = measure_text(text, max_width, 1.0);
            cache.insert(text, wide, size);
            size
        }
    };
    text_at_zoom(at_100, zoom)
}

/// The size of the text box of a node being edited: the text typed so far (not
/// kept in the cache of measured sizes: it changes with every key), with room
/// for the caret at the end of a line, and not narrower than `EDIT_MIN_WIDTH`.
fn edited_text_size(text: &str, wide: bool, zoom: f32) -> Size {
    let max_width = if wide { TODO_ITEM_MAX_TEXT_WIDTH } else { NODE_MAX_TEXT_WIDTH };
    let size = text_at_zoom(measure_text(text, max_width, 1.0), zoom);
    Size::new(size.width.max(EDIT_MIN_WIDTH * zoom) + EDIT_CARET_ROOM * zoom, size.height)
}

/// The size of a node's box at the zoom: its text, icons and link marker,
/// with padding and the border.
pub fn node_size(
    cache: &mut MeasureCache,
    map: &MindMap,
    id: NodeId,
    zoom: f32,
    draft: Option<&Draft>,
    mark: Option<Closed>,
) -> Size {
    let wide = is_below_todo(map, id);
    let t = match draft.filter(|d| d.id == id) {
        Some(d) => edited_text_size(&d.text, wide, zoom),
        None => text_size(cache, &map.text_ref(id), wide, zoom),
    };
    let extras = map.icon_count(id) + usize::from(map.link(id).is_some()) + usize::from(mark.is_some());
    let pad = NODE_PADDING;
    Size::new(
        t.width + extras as f32 * (ICON_WIDTH + ROW_SPACING) * zoom + 2.0 * pad[1] * zoom + 2.0,
        t.height + 2.0 * pad[0] * zoom + 2.0,
    )
}

// --- The window ---

impl App {
    pub(super) fn view(&self, window: iced::window::Id) -> Element<'_, Message> {
        if !super::profile::enabled() {
            return self.window_view(window);
        }
        let name = if self.editors.contains_key(&window) { "editor" } else { "map" };
        let view = super::profile::time(super::profile::Phase::View, || name.into(), || self.window_view(window));
        super::profile::timed(name, view)
    }

    fn window_view(&self, window: iced::window::Id) -> Element<'_, Message> {
        if let Some(editor) = self.editors.get(&window) {
            return editor.view(&self.editor_prefs, &self.renders).map(move |m| Message::Editor(window, m));
        }
        if window != self.main_window {
            return space().into();
        }
        self.map_window().map(Message::Map)
    }

    /// The map window: the menu bar, the map (or a welcome), the search
    /// panel, the status bar, an open menu and the dialog on top.
    pub(super) fn map_window(&self) -> Element<'_, MapMsg> {
        let body: Element<MapMsg> = match &self.doc {
            None => self.welcome(),
            Some(doc) => {
                let map = if self.tasks.shown { self.tasks_view() } else { self.map_view(doc) };
                if self.search.open {
                    column![
                        container(map).height(Fill),
                        container(self.search_view()).height(self.search_panel_height())
                    ]
                    .into()
                } else {
                    map
                }
            }
        };
        let main = column![self.menu_bar(), body, self.status_bar()];
        let mut layers: Stack<MapMsg> = stack![main].width(Fill).height(Fill);
        if let Some(i) = self.menu {
            layers = layers.push(self.menu_dropdown(i));
        }
        if let Some(menu) = self.context_menu {
            let entries = self.context_entries(menu.of);
            layers = layers.push(ui::context_menu(
                &entries,
                menu.at,
                self.window_size,
                CONTEXT_MENU_STYLE,
                MapMsg::Command,
                MapMsg::CloseContextMenu,
            ));
        }
        if let Some(dialog) = self.dialogs.front() {
            layers = layers.push(self.dialog_view(dialog));
        }
        // Where a right click is, for the menu it opens; the pointer stays
        // the normal arrow everywhere.
        let layers = super::right_press::right_press_at(layers, MapMsg::RightPressedAt);
        super::arrow_cursor::arrow_cursor(layers).into()
    }

    fn welcome(&self) -> Element<'_, MapMsg> {
        center(
            column![
                text("Mind PKM").size(28),
                text("Open a Freeplane mind map (.mm), or start a new one.").color(MUTED),
                row![
                    button(text("Open...").size(12)).on_press(MapMsg::Command(Command::Open)),
                    button(text("New").size(12)).on_press(MapMsg::Command(Command::New)),
                ]
                .spacing(8),
            ]
            .spacing(14)
            .align_x(Alignment::Center),
        )
        .into()
    }

    fn menu_bar(&self) -> Element<'_, MapMsg> {
        ui::menu_bar(MENUS, self.menu, MENU_STYLE, MapMsg::Menu, self.view_tabs())
    }

    fn menu_dropdown(&self, index: usize) -> Element<'_, MapMsg> {
        let builtin = self.editor_prefs.builtin;
        let (has_map, tasks) = (self.doc.is_some(), self.tasks.shown);
        let show_done = self.tasks.show_done;
        let show_closed = self.doc.as_ref().is_some_and(|d| d.shows_closed());
        let checked = move |cmd| match cmd {
            Command::Task(TaskCommand::ShowDone) => show_done,
            Command::ShowClosed => show_closed,
            Command::ToggleBuiltinEditor => builtin,
            Command::ShowMap => has_map && !tasks,
            Command::ShowTasks => has_map && tasks,
            _ => false,
        };
        let on_command = |cmd| self.enabled(cmd).then_some(MapMsg::Command(cmd));
        ui::menu_dropdown(MENUS, index, MENU_STYLE, checked, on_command, MapMsg::Menu)
    }

    fn status_bar(&self) -> Element<'_, MapMsg> {
        if self.doc.is_some() && self.tasks.shown {
            let count = match self.tasks.selected().len() {
                0 => String::new(),
                n => format!("{n} selected"),
            };
            return status_line(row![
                text(count).size(11).color(MUTED).width(Fill),
                text(self.status.text().to_string()).size(11).color(MUTED).wrapping(Wrapping::None),
            ]);
        }
        let (filter, path) = match &self.doc {
            Some(doc) => (
                format!("Filter: {}", doc.filter_label()),
                if doc.map().exists(doc.focus()) { pkm::node_path_text(doc.map(), doc.focus()) } else { String::new() },
            ),
            None => (String::new(), String::new()),
        };
        status_line(row![
            container(text(path).size(11).color(MUTED).wrapping(Wrapping::None)).width(Fill).clip(true),
            text(self.status.text().to_string()).size(11).color(MUTED).wrapping(Wrapping::None),
            text(filter).size(11).color(MUTED),
            text(format!("Zoom: {:.0}%", self.viewport.zoom() * 100.0)).size(11).color(MUTED),
        ])
    }

    // --- The map ---

    fn map_view<'a>(&'a self, doc: &'a Doc) -> Element<'a, MapMsg> {
        let layout = doc.layout();
        let (size, zoom) = (layout.size, self.viewport.zoom());
        let mut layers: Stack<MapMsg> = Stack::new().width(size.width).height(size.height);
        layers = layers.push(
            canvas_widget(EdgeLayer { layout, cache: &self.viewport.edges, zoom })
                .width(size.width)
                .height(size.height),
        );
        // Widgets only for the nodes near the visible part of the map: a map
        // of thousands of nodes would mean thousands of widgets to build, lay
        // out and hand every event after every message.
        let near = self.near_view(size);
        let edited = self.node_edit.as_ref().map(|e| e.id());
        let mut nodes = placed::placed(size);
        // The branch point handles go under the nodes: a wide node next to a
        // narrow parent keeps its own clicks where it reaches into a handle.
        let root = doc.map().root();
        for b in layout.boxes.iter().filter(|b| b.id != root) {
            if let Some(point) = branch_point(layout, b)
                && let at = fold_button_rect(point, zoom)
                && at.intersects(&near)
            {
                nodes.push((b.id, Part::Handle), at.position(), branch_handle(b.id, zoom));
            }
        }
        for b in &layout.boxes {
            // The node being edited is always built: it has the keyboard.
            if b.rect.intersects(&near) || edited == Some(b.id) {
                nodes.push((b.id, Part::Node), b.rect.position(), self.node_view(doc, b));
            }
            if b.folded
                && let at = fold_button_rect(fold_marker_center(b, zoom), zoom)
                && at.intersects(&near)
            {
                nodes.push(
                    (b.id, Part::Marker),
                    at.position(),
                    fold_marker(b.id, doc.map().children(b.id).len(), zoom),
                );
            }
        }
        layers = layers.push(nodes);
        if let Some(target) = self.drop_indicator()
            && let Some(b) = doc.layout().get(target.node)
        {
            layers = layers.push(drop_indicator(b.rect, target.place));
        }
        // While a node drag is armed, pointer moves are reported in map
        // coordinates. A release here ends it even if it comes before the
        // drag subscription is in place (a quick click).
        let mut layers = mouse_area(layers).on_release(MapMsg::NodeDragEnd);
        if self.drag.is_some() {
            layers = layers.on_move(MapMsg::NodeDragMove);
        }
        let map = scrollable(layers)
            .id(MAP_SCROLL_ID)
            .direction(scrollable::Direction::Both {
                vertical: scrollable::Scrollbar::default(),
                horizontal: scrollable::Scrollbar::default(),
            })
            .width(Fill)
            .height(Fill);
        // Where the map is scrolled is followed without a message, and told
        // (building the view again) only when the visible part comes near the
        // edge of the nodes built: a message for every step of the wheel
        // would build every window again.
        let (band_x, band) = App::near_band(near);
        let viewport = &self.viewport;
        let map = scroll_watch(map, iced::widget::Id::new(MAP_SCROLL_ID), band, MapMsg::MapScrolled)
            .band_x(band_x)
            .tracking(move |visible| viewport.follow(visible));
        // Nodes, markers and scrollbars capture their own presses, so only a
        // press on empty map space reaches this area and starts a pan (a right
        // press: opens its menu; a node takes its own right press).
        let map = mouse_area(map).on_press(MapMsg::PanStart).on_right_press(MapMsg::MapRightClicked);
        // Ctrl+wheel zooms instead of scrolling.
        container(super::ctrl_wheel::ctrl_wheel(map, MapMsg::ZoomWheel))
            .style(|_| container::background(MAP_BG))
            .width(Fill)
            .height(Fill)
            .into()
    }

    fn node_view<'a>(&'a self, doc: &'a Doc, b: &NodeBox) -> Element<'a, MapMsg> {
        let id = b.id;
        let map = &doc.map();
        let label = map.text(id);
        let zoom = self.viewport.zoom();
        let edit = self.node_edit.as_ref().filter(|e| e.id() == id);
        let tsize = match edit {
            Some(e) => edited_text_size(&e.text(), is_below_todo(map, id), zoom),
            None => self
                .viewport
                .measured(&label, is_below_todo(map, id))
                .unwrap_or(Size::new(max_text_width(map, id), 20.0) * zoom),
        };
        let (font_size, icon_width) = (NODE_FONT_SIZE * zoom, ICON_WIDTH * zoom);
        let mut content = row![].spacing(ROW_SPACING * zoom).align_y(Alignment::Center);
        // Shown though over: muted, with why on the node that is it itself.
        let muted = doc.is_over(id);
        if let Some(mark) = doc.mark(id) {
            let glyph = match mark {
                Closed::Done => "✔",
                Closed::Cancelled => "✘",
                Closed::Archived => "▣",
            };
            content = content.push(
                text(glyph).size(font_size).line_height(NODE_LINE_HEIGHT).color(MUTED).width(icon_width).center(),
            );
        }
        for icon in map.icons(id) {
            let (glyph, color) = icon_glyph(&icon);
            content = content.push(
                text(glyph).size(font_size).line_height(NODE_LINE_HEIGHT).color(color).width(icon_width).center(),
            );
        }
        let label: Element<MapMsg> = match edit {
            Some(e) => text_editor(e.content())
                .id(NODE_EDIT_ID)
                .on_action(MapMsg::NodeEdit)
                .key_binding(node_edit::key_binding)
                .size(font_size)
                .line_height(NODE_LINE_HEIGHT)
                .font(APP_FONT)
                .padding(0)
                .wrapping(Wrapping::WordOrGlyph)
                .width(tsize.width)
                .style(|_, _| text_editor::Style {
                    background: Background::Color(Color::TRANSPARENT),
                    border: Border::default(),
                    placeholder: MUTED,
                    value: Color::BLACK,
                    selection: SELECTED_BORDER.scale_alpha(0.35),
                })
                .into(),
            None => text(label)
                .size(font_size)
                .line_height(NODE_LINE_HEIGHT)
                .font(APP_FONT)
                .shaping(Shaping::Advanced)
                .wrapping(Wrapping::WordOrGlyph)
                .width(tsize.width)
                .color(if muted || map.has_icon(id, ICON_CHECKMARK) { MUTED } else { Color::BLACK })
                .into(),
        };
        content = content.push(label);
        if map.link(id).is_some() {
            let glyph = if map.link_node(id).is_some() { "→" } else { "↗" };
            content = content.push(super::arrow_cursor::hand_cursor(
                button(text(glyph).size(LINK_FONT_SIZE * zoom).center())
                    .width(icon_width)
                    .padding(0)
                    .style(|_, status| button::Style {
                        text_color: if matches!(status, button::Status::Hovered) {
                            SELECTED_BORDER
                        } else {
                            LINK_COLOR
                        },
                        ..Default::default()
                    })
                    .on_press(MapMsg::LinkClicked(id)),
            ));
        }
        // The focused node is always among the selected ones.
        let selected = doc.selection().contains(&id);
        let border_width = if doc.focus() == id { 2 } else { 1 };
        // A node being edited keeps its border but gets no background.
        let selected_bg = selected && edit.is_none();
        let boxed = container(content)
            .padding(NODE_PADDING.map(|p| p * zoom))
            .width(b.rect.width)
            .height(b.rect.height)
            .align_y(Alignment::Center)
            .style(move |_| {
                if selected {
                    let frame = border::color(SELECTED_BORDER).width(border_width).rounded(NODE_RADIUS * zoom);
                    if selected_bg {
                        container::background(SELECTED_BG).border(frame)
                    } else {
                        container::Style::default().border(frame)
                    }
                } else {
                    container::Style::default()
                }
            });
        mouse_area(boxed)
            .on_press(MapMsg::NodeClicked(id))
            .on_double_click(MapMsg::NodeDoubleClicked(id))
            .on_right_press(MapMsg::NodeRightClicked(id))
            .into()
    }

    // --- Search panel ---

    fn search_view(&self) -> Element<'_, MapMsg> {
        let s = &self.search;
        let search = |m: SearchMsg| MapMsg::Search(m);
        let controls = row![
            text_input("Keyword", &s.query)
                .id(SEARCH_INPUT_ID)
                .on_input(|q| MapMsg::Search(SearchMsg::QueryChanged(q)))
                .on_submit(search(SearchMsg::Submit))
                .size(12)
                .padding(4)
                .width(Fill),
            pick_list(SCOPES, Some(s.scope), |v| MapMsg::Search(SearchMsg::Scope(v))).text_size(12),
            pick_list(SORTS, Some(s.sort), |v| MapMsg::Search(SearchMsg::Sort(v))).text_size(12),
            icon_button(
                PanelIcon::Search,
                "Search",
                button::primary,
                (!s.searching).then(|| search(SearchMsg::Submit))
            ),
            icon_button(PanelIcon::Close, "Close", button::secondary, Some(search(SearchMsg::Close))),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let header = row![
            text("File").size(10).color(MUTED).width(FILE_COLUMN),
            text("Modified").size(10).color(MUTED).width(DATE_COLUMN),
            text("Snippet").size(10).color(MUTED),
        ]
        .spacing(8)
        .padding([0, 6]);

        let mut rows = Column::new();
        for (i, hit) in s.hits.iter().enumerate() {
            rows = rows.push(result_row(i, hit, s.selected == Some(i)));
        }
        let selected = s.selected.is_some();
        let has_node = s.selected.and_then(|i| s.nodes.get(i).copied().flatten()).is_some();
        let footer = row![
            text(s.status.clone()).size(12).width(Fill),
            button(text("Open File").size(12)).on_press_maybe(selected.then(|| search(SearchMsg::OpenFile))),
            button(text("Select Node").size(12)).on_press_maybe(has_node.then(|| search(SearchMsg::SelectNode))),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        container(
            column![
                controls,
                header,
                container(scrollable(rows).id(RESULTS_SCROLL_ID).width(Fill).height(Fill))
                    .style(
                        |_| container::background(Color::WHITE).border(border::color(PANEL_BORDER).width(1).rounded(2))
                    )
                    .height(Fill),
                footer,
            ]
            .spacing(6),
        )
        .padding(8)
        .style(|_| {
            container::background(Color::from_rgb(0.97, 0.97, 0.98)).border(border::color(PANEL_BORDER).width(1))
        })
        .into()
    }

    // --- Dialogs ---

    fn dialog_view(&self, dialog: &Dialog) -> Element<'_, MapMsg> {
        let answer = |label, primary, message| ui::dialog_button(label, primary, DIALOG_STYLE, message);
        let ok = |label| answer(label, true, MapMsg::DialogOk);
        let cancel = |label| answer(label, false, MapMsg::DialogCancel);
        let (body, buttons): (Element<MapMsg>, Vec<Element<MapMsg>>) = match dialog {
            Dialog::Message(msg) => (text(msg.clone()).size(13).into(), vec![ok("OK")]),
            Dialog::Confirm { text: question, .. } => {
                (text(question.clone()).size(13).into(), vec![ok("Yes"), cancel("No")])
            }
            Dialog::Input { prompt, value, .. } => (
                column![
                    text(prompt.clone()).size(13).font(if prompt.contains('\n') { Font::MONOSPACE } else { APP_FONT }),
                    text_input("", value)
                        .id(DIALOG_INPUT_ID)
                        .on_input(MapMsg::DialogInput)
                        .on_submit(MapMsg::DialogOk)
                        .size(13)
                        .padding(6),
                ]
                .spacing(12)
                .into(),
                vec![ok("OK"), cancel("Cancel")],
            ),
            Dialog::UnsavedPages(pages) => (
                text(format!("These pages have unsaved changes: {}. Save them?", pages.join(", "))).size(13).into(),
                vec![
                    answer("Save", true, MapMsg::DialogSave),
                    answer("Don't Save", false, MapMsg::DialogDiscard),
                    cancel("Cancel"),
                ],
            ),
            Dialog::MapChanged(_, MapChanged::Noticed) => (
                text("The map file was changed by another application. Reload it, losing your changes?")
                    .size(13)
                    .into(),
                vec![answer("Reload", true, MapMsg::DialogDiscard), cancel("Keep Mine")],
            ),
            Dialog::MapChanged(_, MapChanged::Saving(_)) => (
                text(
                    "The map file was changed by another application. Overwrite it with your map, \
                     or reload it, losing your changes?",
                )
                .size(13)
                .into(),
                vec![
                    answer("Overwrite", false, MapMsg::DialogSave),
                    answer("Reload", false, MapMsg::DialogDiscard),
                    cancel("Cancel"),
                ],
            ),
            Dialog::Restore { text: question, .. } => (
                text(question.clone()).size(13).into(),
                vec![answer("Restore", true, MapMsg::DialogSave), answer("Discard", false, MapMsg::DialogDiscard)],
            ),
            Dialog::Unsaved(_) => (
                text("The map has unsaved changes. Save them?").size(13).into(),
                vec![
                    answer("Save", true, MapMsg::DialogSave),
                    answer("Don't Save", false, MapMsg::DialogDiscard),
                    cancel("Cancel"),
                ],
            ),
        };
        ui::dialog(vec![body], buttons, DIALOG_STYLE)
    }
}

/// The status bar with these texts.
fn status_line<'a>(texts: iced::widget::Row<'a, MapMsg>) -> Element<'a, MapMsg> {
    container(texts.spacing(16)).padding([3, 8]).width(Fill).clip(true).style(|_| container::background(BAR_BG)).into()
}

const FILE_COLUMN: f32 = 260.0;
const DATE_COLUMN: f32 = 110.0;

fn result_row(i: usize, hit: &SearchHit, selected: bool) -> Element<'_, MapMsg> {
    let modified = chrono::DateTime::from_timestamp_millis(hit.last_modified)
        .map(|d| d.with_timezone(&chrono::Local).format("%y/%m/%d %H:%M").to_string())
        .unwrap_or_default();
    let spans = highlighted_spans(&search::single_line(&hit.snippet));
    let cells = row![
        container(text(hit.relative_path.clone()).size(11).wrapping(Wrapping::None)).width(FILE_COLUMN).clip(true),
        container(text(modified).size(11).wrapping(Wrapping::None)).width(DATE_COLUMN).clip(true),
        container(rich_text(spans).size(11).wrapping(Wrapping::None)).width(Fill).clip(true),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    mouse_area(container(cells).padding([0, 6]).height(ROW_HEIGHT).width(Fill).align_y(Alignment::Center).style(
        move |_| container::Style {
            background: selected.then_some(Background::Color(SELECTED_BG)),
            ..Default::default()
        },
    ))
    .on_press(MapMsg::Search(SearchMsg::RowClicked(i)))
    .on_double_click(MapMsg::Search(SearchMsg::RowDoubleClicked(i)))
    .into()
}

/// The snippet's text with the matched terms highlighted.
fn highlighted_spans(snippet: &Snippet) -> Vec<Span<'static, (), Font>> {
    let mut spans = Vec::new();
    let mut pos = 0;
    for r in &snippet.highlights {
        if r.start > pos {
            spans.push(Span::new(snippet.text[pos..r.start].to_string()));
        }
        spans.push(
            Span::new(snippet.text[r.clone()].to_string())
                .background(Background::Color(HIGHLIGHT_BG))
                .color(Color::BLACK),
        );
        pos = r.end;
    }
    if pos < snippet.text.len() {
        spans.push(Span::new(snippet.text[pos..].to_string()));
    }
    spans
}

/// The child count shown right of a folded node; clicking it unfolds the node.
fn fold_marker<'a>(id: NodeId, count: usize, zoom: f32) -> Element<'a, MapMsg> {
    fold_button(count.to_string(), id, zoom, true)
}

/// Where the fold marker of the folded node `b` is centered.
fn fold_marker_center(b: &NodeBox, zoom: f32) -> Point {
    Point::new(b.rect.x + b.rect.width + (2.0 + FOLD_MARKER_SIZE / 2.0) * zoom, b.rect.center_y())
}

/// Where the edges from a node to its shown children branch: halfway to the
/// children, at the height of the node's underline. None without children.
fn branch_point(layout: &MapLayout, b: &NodeBox) -> Option<Point> {
    let first = layout.get(*layout.visible_children(b.id).first()?)?;
    let start = b.rect.x + b.rect.width;
    Some(Point::new(branch_x(start, first.rect.x), b.rect.y + b.rect.height))
}

fn branch_x(start: f32, child: f32) -> f32 {
    start + (child - start) * EDGE_BRANCH
}

/// The clickable branch point of an unfolded node: invisible until hovered,
/// then a circle like the fold marker; clicking it folds the node.
fn branch_handle<'a>(id: NodeId, zoom: f32) -> Element<'a, MapMsg> {
    fold_button("−".into(), id, zoom, false)
}

/// Where a fold button centered at `center` is.
fn fold_button_rect(center: Point, zoom: f32) -> Rectangle {
    let size = FOLD_MARKER_SIZE * zoom;
    Rectangle::new(center - Vector::new(size / 2.0, size / 2.0), Size::new(size, size))
}

/// A round button (at `fold_button_rect`) that folds or unfolds `id`; unless
/// `always_shown`, it shows only while hovered.
fn fold_button<'a>(label: String, id: NodeId, zoom: f32, always_shown: bool) -> Element<'a, MapMsg> {
    let size = FOLD_MARKER_SIZE * zoom;
    let button = button(text(label).size(FOLD_MARKER_FONT_SIZE * zoom).center())
        .width(size)
        .height(size)
        .padding(0)
        .style(move |_, status| {
            if always_shown || matches!(status, button::Status::Hovered | button::Status::Pressed) {
                button::Style {
                    background: Some(Background::Color(Color::WHITE)),
                    text_color: MUTED,
                    border: border::color(EDGE_COLOR).width(1).rounded(size / 2.0),
                    ..Default::default()
                }
            } else {
                button::Style { text_color: Color::TRANSPARENT, ..Default::default() }
            }
        })
        .on_press(MapMsg::FoldClicked(id));
    super::arrow_cursor::hand_cursor(button).into()
}

/// What a widget of the map stands for: a node, the fold marker of a folded
/// one, the branch handle of an unfolded one with children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Handle,
    Node,
    Marker,
}

/// Where dragged nodes would be dropped: an outline around the target for a
/// child, a line along its top or bottom edge for a sibling.
fn drop_indicator<'a>(r: Rectangle, place: DropPlace) -> Element<'a, MapMsg> {
    const LINE: f32 = 3.0;
    let line = || container(space()).width(r.width).height(LINE).style(|_| container::background(SELECTED_BORDER));
    let (marker, position): (Element<'a, MapMsg>, Point) = match place {
        DropPlace::Child => (
            container(space())
                .width(r.width)
                .height(r.height)
                .style(|_| container::Style::default().border(border::color(SELECTED_BORDER).width(2).rounded(5)))
                .into(),
            r.position(),
        ),
        DropPlace::Before => (line().into(), Point::new(r.x, r.y - LINE / 2.0)),
        DropPlace::After => (line().into(), Point::new(r.x, r.y + r.height - LINE / 2.0)),
    };
    pin(marker).position(position).into()
}

/// How a Freeplane built-in icon is shown.
fn icon_glyph(icon: &str) -> (&'static str, Color) {
    match icon {
        "button_ok" => ("✔", CHECK_COLOR),
        "button_cancel" => ("✘", RED),
        "help" => ("?", LINK_COLOR),
        "messagebox_warning" | "yes" => ("!", Color::from_rgb(0.85, 0.5, 0.0)),
        "idea" => ("☀", Color::from_rgb(0.85, 0.65, 0.0)),
        "flag" | "flag-red" => ("⚑", RED),
        "full-1" => ("1", MUTED),
        "full-2" => ("2", MUTED),
        "full-3" => ("3", MUTED),
        "full-4" => ("4", MUTED),
        "full-5" => ("5", MUTED),
        _ => ("●", MUTED),
    }
}

/// The edges from a parent's underline end `start` to its children's
/// underline starts `ends` (top to bottom): horizontally to a branch point,
/// vertically to each child's height and horizontally into the child, with
/// rounded corners. The edges share the horizontal part and the vertical one;
/// every shared part is drawn once, so it looks like a single line however
/// many children there are (overlapping strokes would darken it).
fn edges(builder: &mut canvas::path::Builder, start: Point, ends: &[Point], zoom: f32) {
    let Some(first) = ends.first() else { return };
    let x = branch_x(start.x, first.x);
    // A corner takes at most half the height, so that a child nearly level
    // with its parent gets a gentle S instead of a loop.
    let radius = |dy: f32| (EDGE_RADIUS * zoom).min(dy.abs() / 2.0).min(x - start.x).max(0.0);
    let sign = |y: f32| if y < start.y { -1.0 } else { 1.0 };
    // The farthest child above and below the parent; their edges make up the
    // vertical line.
    let up = (first.y < start.y).then_some(0);
    let down = ends.iter().rposition(|e| e.y >= start.y);
    let side_radius = |i: Option<usize>| i.map_or(0.0, |i| radius(ends[i].y - start.y));
    let (r_up, r_down) = (side_radius(up), side_radius(down));
    let trunk_end = Point::new(x - r_up.max(r_down), start.y);
    builder.move_to(start);
    builder.line_to(trunk_end);
    for (i, e) in ends.iter().enumerate() {
        let s = sign(e.y);
        let side_r = if e.y < start.y { r_up } else { r_down };
        if Some(i) == up || Some(i) == down {
            let r = side_r;
            builder.move_to(trunk_end);
            builder.line_to(Point::new(x - r, start.y));
            builder.quadratic_curve_to(Point::new(x, start.y), Point::new(x, start.y + s * r));
            builder.line_to(Point::new(x, e.y - s * r));
            builder.quadratic_curve_to(Point::new(x, e.y), Point::new(x + r, e.y));
        } else if (e.y - start.y).abs() > side_r {
            // Branch off the vertical line below the corner it leaves the
            // trunk with.
            let r = radius(e.y - start.y).min((e.y - start.y).abs() - side_r);
            builder.move_to(Point::new(x, e.y - s * r));
            builder.quadratic_curve_to(Point::new(x, e.y), Point::new(x + r, e.y));
        } else {
            // Nearly level with the parent, between children above and below.
            builder.move_to(trunk_end);
            builder.bezier_curve_to(Point::new(x, start.y), Point::new(x, e.y), Point::new(x + r_up.max(r_down), e.y));
        }
        builder.line_to(*e);
    }
}

/// A search panel button showing a drawn icon (no font has to carry the
/// glyph), with its name as a tooltip.
fn icon_button<'a>(
    icon: PanelIcon,
    name: &'a str,
    style: fn(&Theme, button::Status) -> button::Style,
    on_press: Option<MapMsg>,
) -> Element<'a, MapMsg> {
    let button = button(canvas_widget(icon).width(ICON_SIZE).height(ICON_SIZE))
        .padding([5, 10])
        .style(style)
        .on_press_maybe(on_press);
    tooltip(
        button,
        container(text(name).size(12)).padding([2, 6]).style(container::bordered_box),
        tooltip::Position::Bottom,
    )
    .into()
}

const ICON_SIZE: f32 = 14.0;

#[derive(Debug, Clone, Copy)]
enum PanelIcon {
    /// A magnifying glass.
    Search,
    /// A cross.
    Close,
}

impl canvas::Program<MapMsg> for PanelIcon {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let s = bounds.width.min(bounds.height);
        let path = match self {
            PanelIcon::Search => Path::new(|b| {
                b.circle(Point::new(s * 0.42, s * 0.42), s * 0.3);
                b.move_to(Point::new(s * 0.64, s * 0.64));
                b.line_to(Point::new(s * 0.92, s * 0.92));
            }),
            PanelIcon::Close => Path::new(|b| {
                b.move_to(Point::new(s * 0.18, s * 0.18));
                b.line_to(Point::new(s * 0.82, s * 0.82));
                b.move_to(Point::new(s * 0.82, s * 0.18));
                b.line_to(Point::new(s * 0.18, s * 0.82));
            }),
        };
        frame.stroke(&path, Stroke::default().with_width(1.8).with_color(Color::WHITE));
        vec![frame.into_geometry()]
    }
}

/// The edges between the nodes, drawn under them.
struct EdgeLayer<'a> {
    layout: &'a MapLayout,
    cache: &'a Cache,
    zoom: f32,
}

impl canvas::Program<MapMsg> for EdgeLayer<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let geometry = self.cache.draw(renderer, bounds.size(), |frame| {
            let stroke = Stroke::default().with_width((EDGE_WIDTH * self.zoom).max(1.0)).with_color(EDGE_COLOR);
            let path = Path::new(|builder| {
                for b in &self.layout.boxes {
                    let c = b.rect;
                    let bottom = c.y + c.height;
                    // Every node is underlined; the edge from its parent ends
                    // at the underline's left end.
                    builder.move_to(Point::new(c.x, bottom));
                    builder.line_to(Point::new(c.x + c.width, bottom));
                    let ends: Vec<Point> = self
                        .layout
                        .visible_children(b.id)
                        .iter()
                        .filter_map(|&id| self.layout.get(id))
                        .map(|child| Point::new(child.rect.x, child.rect.y + child.rect.height))
                        .collect();
                    edges(builder, Point::new(c.x + c.width, bottom), &ends, self.zoom);
                }
            });
            frame.stroke(&path, stroke);
        });
        vec![geometry]
    }
}

#[cfg(test)]
mod tests {
    use super::super::viewport::ZOOM_STEPS;
    use super::*;

    #[test]
    fn search_results_keep_four_to_ten_rows_when_the_window_is_resized() {
        use super::super::test_support::{headless_renderer, remove_in_temp};
        use iced::advanced::widget::{Id, Operation, operation::Scrollable};
        use iced_runtime::user_interface::{Cache, UserInterface};

        #[derive(Default)]
        struct ResultsHeight(Option<f32>);
        impl Operation for ResultsHeight {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }

            fn scrollable(
                &mut self,
                id: Option<&Id>,
                bounds: Rectangle,
                _content_bounds: Rectangle,
                _translation: Vector,
                _state: &mut dyn Scrollable,
            ) {
                if id == Some(&Id::new(RESULTS_SCROLL_ID)) {
                    self.0 = Some(bounds.height);
                }
            }
        }

        let mut app = App::new(remove_in_temp);
        let _ = app.set_doc(crate::mindmap::MindMap::new("root"), None);
        app.search.open = true;
        let mut renderer = headless_renderer();
        for (height, rows) in [(super::super::viewport::MIN_WINDOW_HEIGHT, 4.0), (2000.0, 10.0)] {
            app.window_size = Size::new(1280.0, height);
            let mut ui = UserInterface::build(app.map_window(), app.window_size, Cache::new(), &mut renderer);
            let mut results = ResultsHeight::default();
            ui.operate(&renderer, &mut results);
            let shown = results.0.expect("search results are visible") / ROW_HEIGHT;
            assert!(shown >= rows && shown < rows + 1.0, "window height {height}: {shown} rows");
        }
    }

    /// What zooming relies on: a text measured at 100% takes the same lines
    /// at every zoom step, its sizes grown with the font size.
    #[test]
    fn a_text_measured_at_100_percent_gives_its_size_at_every_zoom() {
        let texts = [
            "",
            "root",
            "07 プロジェクト Alpha 7 の資料と進め方",
            "日本語だけの長いノードのテキストで、折り返しが何度も起きるくらいの長さにして、さらに続けて三行目にも届くようにする。",
            "A long English node text that wraps at the maximum width of a node, four hundred pixels at 100%, and then goes on.",
            "24/05/01 a task with emoji 😀 and marks ✔ ✘",
            &"x".repeat(200),
        ];
        for text in texts {
            let at_100 = measure_text(text, NODE_MAX_TEXT_WIDTH, 1.0);
            for &zoom in ZOOM_STEPS {
                let exact = measure_text(text, NODE_MAX_TEXT_WIDTH, zoom);
                let scaled = at_100 * zoom;
                assert!(
                    (exact.width - scaled.width).abs() < 0.01 && (exact.height - scaled.height).abs() < 0.01,
                    "{text:?} at {zoom}: measured {exact:?}, scaled {scaled:?}"
                );
            }
        }
    }

    /// The width of a node's box at 100% zoom.
    fn width(map: &MindMap, id: NodeId) -> f32 {
        node_size(&mut MeasureCache::default(), map, id, 1.0, None, None).width
    }

    #[test]
    fn node_texts_wrap_at_400_px_and_below_todo_at_800() {
        let long = "word ".repeat(200);
        // The padding and the border around the text.
        let around = 2.0 * NODE_PADDING[1] + 2.0;
        let mut map = MindMap::new("root");
        let root = map.root();
        let other = map.add_child(root, &long);
        let todo = map.add_child(root, pkm::TODO_NODE_NAME);
        let item = map.add_child(todo, &long);
        let deeper = map.add_child(item, &long);
        let nested = map.add_child(other, pkm::TODO_NODE_NAME);
        let nested_child = map.add_child(nested, &long);

        assert!(width(&map, other) <= NODE_MAX_TEXT_WIDTH + 1.0 + around);
        assert!(width(&map, other) > NODE_MAX_TEXT_WIDTH * 0.9);
        for wide in [item, deeper] {
            assert!(width(&map, wide) <= TODO_ITEM_MAX_TEXT_WIDTH + 1.0 + around);
            assert!(width(&map, wide) > NODE_MAX_TEXT_WIDTH + 1.0 + around);
        }
        // ToDo itself, and a node named ToDo elsewhere, are ordinary nodes.
        assert!(!is_below_todo(&map, todo));
        assert!(!is_below_todo(&map, root));
        assert!(!is_below_todo(&map, nested));
        assert!(!is_below_todo(&map, nested_child));
    }

    #[test]
    fn a_text_is_measured_at_each_width() {
        let long = "word ".repeat(200);
        let mut cache = MeasureCache::default();
        let narrow = text_size(&mut cache, &long, false, 1.0);
        let wide = text_size(&mut cache, &long, true, 1.0);
        assert!(wide.width > narrow.width);
        assert!(wide.height < narrow.height);
        assert_eq!(cache.len(), 2);
    }
}

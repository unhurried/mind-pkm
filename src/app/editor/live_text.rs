//! The widget editing text in its rendered form: styled runs of text, images
//! and formulas laid out in lines (`flow`), with a caret and a selection
//! drawn over them. It owns no text: the editor gives it the runs and the
//! selection (offsets in the shown text) every time, and it turns clicks,
//! keys and the IME into messages - offsets where the layout is needed (a
//! click, Up/Down, Home/End), motions and insertions otherwise.

use super::address;
use super::decoration;
use super::flow::{self, Cluster, DECORATION_THICKNESS, Flow, Measured};
use super::keys::Bind;
use super::page_image;
use super::picture::{ImageLook, Picture};
use super::{EditorCommand, EditorMsg, ImageMsg, RightClick};
use crate::app::ime;
use iced::advanced::Renderer as _;
use iced::advanced::graphics::text::Paragraph;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::text::{self as core_text, Paragraph as _, Renderer as _};
use iced::advanced::widget::{self, Tree, Widget, operation, tree};
use iced::advanced::{Clipboard, Shell, input_method, mouse, svg as core_svg};
use iced::time::{Duration, Instant};
use iced::widget::text::{LineHeight, Shaping, Wrapping};
use iced::widget::text_editor::{Binding, KeyPress, Motion, Status};
use iced::{
    Alignment, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Task, Theme, keyboard,
    window,
};
use std::collections::HashMap;
use std::ops::Range;

/// What the widget asks of the editor.
#[derive(Debug, Clone, PartialEq)]
pub enum LiveMsg {
    /// A click at a shown offset (Shift: extending the selection).
    Click {
        at: usize,
        extend: bool,
    },
    Drag(usize),
    SelectWord(usize),
    SelectAll,
    /// The cursor to a shown offset the layout found (Up, Down, Home, End).
    MoveTo {
        at: usize,
        select: bool,
    },
    LineEnd {
        at: usize,
        select: bool,
        before_wrap: bool,
    },
    /// Up or Down at the last available visual line in that direction.
    VerticalEdge {
        down: bool,
        x: f32,
    },
    /// A motion that needs no layout (characters, words, the block's ends).
    Motion {
        motion: Motion,
        select: bool,
    },
    Insert(String),
}

/// How a piece of text looks.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLook {
    pub font: Font,
    pub size: f32,
    pub color: Color,
    pub underline: bool,
    pub strike: bool,
    pub background: Option<Color>,
    /// A link's destination and its source offset (Ctrl+click follows it).
    pub link: Option<(String, usize)>,
    pub wrap_address: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RunKind {
    /// Text; its characters are the shown text's.
    Text {
        text: String,
        look: TextLook,
    },
    /// One label standing for the run's shown range (a footnote number...).
    Label {
        text: String,
        look: TextLook,
    },
    /// An image of the page, written from `at` in the source.
    Image {
        picture: Picture,
        look: ImageLook,
        at: usize,
        link: Option<String>,
    },
    /// An SVG (a formula) of a size; `center`ed on the text, else on the
    /// baseline; `display` math in the middle of a line of its own.
    Svg {
        handle: core_svg::Handle,
        width: f32,
        height: f32,
        center: bool,
        display: bool,
    },
    Newline,
}

/// A run over the shown range `shown`; a preview (of an image or formula at
/// the cursor) has an empty range and takes no place in the text.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub shown: Range<usize>,
    pub kind: RunKind,
}

pub struct LiveText<'a> {
    grid: &'a decoration::Grid,
    id: widget::Id,
    runs: Vec<Run>,
    len: usize,
    /// (anchor, head) in the shown text.
    sel: (usize, usize),
    /// Ranges drawn with a background (find matches).
    marks: Vec<(Range<usize>, Color)>,
    /// The font, size and line height of an empty line.
    base: (Font, f32),
    vertical_entry: Option<VerticalEntry>,
    before_wrap: bool,
    line_height: f32,
    selection: Color,
    caret: Color,
    align_x: Alignment,
    cell_range_selected: bool,
    table_column_start: Option<f32>,
    /// The widget edits a table's cell.
    in_table: bool,
    /// The button is down from a press that began elsewhere (on the rendered
    /// block that became this one): moving the pointer selects from there.
    held: bool,
    key_binding: Box<dyn Fn(KeyPress) -> Option<Binding<EditorMsg>> + 'a>,
}

impl<'a> LiveText<'a> {
    pub(super) fn new(
        id: widget::Id,
        runs: Vec<Run>,
        len: usize,
        sel: (usize, usize),
        grid: &'a decoration::Grid,
    ) -> Self {
        LiveText {
            grid,
            id,
            runs,
            len,
            sel,
            marks: Vec::new(),
            base: (Font::DEFAULT, 16.0),
            vertical_entry: None,
            before_wrap: false,
            line_height: 1.6,
            selection: Color::from_rgba(0.25, 0.5, 0.95, 0.25),
            caret: Color::BLACK,
            align_x: Alignment::Start,
            cell_range_selected: false,
            table_column_start: None,
            in_table: false,
            held: false,
            key_binding: Box::new(Binding::from_key_press),
        }
    }

    pub fn base(mut self, font: Font, size: f32, line_height: f32) -> Self {
        self.base = (font, size);
        self.line_height = line_height;
        self
    }

    pub fn colors(mut self, selection: Color, caret: Color) -> Self {
        self.selection = selection;
        self.caret = caret;
        self
    }

    pub fn table_cell(mut self, align_x: Alignment, range_selected: bool, column_start: Option<f32>) -> Self {
        self.in_table = true;
        self.align_x = align_x;
        self.cell_range_selected = range_selected;
        self.table_column_start = column_start;
        self
    }

    pub fn marks(mut self, marks: Vec<(Range<usize>, Color)>) -> Self {
        self.marks = marks;
        self
    }

    /// Whether the button is down from a press made before this widget was
    /// shown (the press that made its block the active one).
    pub fn held(mut self, held: bool) -> Self {
        self.held = held;
        self
    }

    pub(super) fn vertical_entry(mut self, entry: Option<VerticalEntry>) -> Self {
        self.vertical_entry = entry;
        self
    }

    pub(super) fn before_wrap(mut self, before_wrap: bool) -> Self {
        self.before_wrap = before_wrap;
        self
    }

    pub fn key_binding(mut self, f: impl Fn(KeyPress) -> Option<Binding<EditorMsg>> + 'a) -> Self {
        self.key_binding = Box::new(f);
        self
    }
}

/// A shaped text: its paragraph (drawn), clusters and vertical metrics.
struct Shaped {
    paragraph: Paragraph,
    clusters: Vec<Cluster>,
    ascent: f32,
    descent: f32,
    /// The glyphs' own ascent and descent, without the line height's padding.
    glyph: (f32, f32),
    width: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ShapeKey {
    text: String,
    font: Font,
    size: u32,
    line_height: u32,
    wrap_address: bool,
}

struct Focus {
    updated_at: Instant,
    now: Instant,
    is_window_focused: bool,
}

impl Focus {
    const BLINK: u128 = 500;

    fn now() -> Focus {
        let now = Instant::now();
        Focus { updated_at: now, now, is_window_focused: true }
    }

    fn caret_visible(&self) -> bool {
        self.is_window_focused && ((self.now - self.updated_at).as_millis() / Self::BLINK).is_multiple_of(2)
    }
}

#[derive(Default)]
struct State {
    focus: Option<Focus>,
    last_click: Option<mouse::Click>,
    dragging: bool,
    /// The button was released since the editor last said it was held.
    released: bool,
    modifiers: keyboard::Modifiers,
    preedit: Option<input_method::Preedit>,
    cache: HashMap<ShapeKey, Shaped>,
    /// The keys of the runs as last laid out (None: not text).
    keys: Vec<Option<ShapeKey>>,
    items: Vec<Measured>,
    flow: Flow,
    /// The height above and below the baseline of an empty line.
    empty: (f32, f32),
    /// The x Up and Down keep.
    preferred_x: Option<f32>,
    vertical_request: Option<u64>,
    last_head: usize,
}

impl operation::Focusable for State {
    fn is_focused(&self) -> bool {
        self.focus.is_some()
    }

    fn focus(&mut self) {
        self.focus = Some(Focus::now());
    }

    fn unfocus(&mut self) {
        self.focus = None;
    }
}

/// The caret's rectangle in the window, reported to the scrolling operation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaretRect(pub Rectangle);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct VerticalEntry {
    pub request: u64,
    pub x: f32,
    pub down: bool,
    pub table_offset: Option<f32>,
}

impl VerticalEntry {
    fn hit(self, state: &State, origin_x: f32) -> usize {
        let line = if self.down { 0 } else { state.flow.lines.len().saturating_sub(1) };
        state.flow.vertical_hit(&state.items, line, self.x - origin_x)
    }
}

/// The position nearest the previous block's horizontal caret coordinate.
#[derive(Debug, Clone, Copy)]
pub enum VerticalHit {
    Live(usize),
    Source(Point),
    TableCell { row: usize, column: usize, offset: f32 },
}

struct HitVerticalEdge {
    target: widget::Id,
    entry: VerticalEntry,
    source_padding: Option<f32>,
    hit: Option<VerticalHit>,
}

impl widget::Operation<Option<VerticalHit>> for HitVerticalEdge {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn widget::Operation<Option<VerticalHit>>)) {
        operate(self);
    }

    fn custom(&mut self, id: Option<&widget::Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        if id == Some(&self.target)
            && let Some(state) = state.downcast_mut::<State>()
            && state.vertical_request == Some(self.entry.request)
        {
            self.hit = Some(VerticalHit::Live(self.entry.hit(state, bounds.x)));
            state.preferred_x = Some(self.entry.x - bounds.x);
        }
    }

    fn focusable(&mut self, id: Option<&widget::Id>, bounds: Rectangle, _: &mut dyn operation::Focusable) {
        if id == Some(&self.target)
            && let Some(padding) = self.source_padding
        {
            let x = (self.entry.x - bounds.x - padding).max(0.0);
            let y = if self.entry.down { 0.0 } else { (bounds.height - 2.0 * padding - 1.0).max(0.0) };
            self.hit = Some(VerticalHit::Source(Point::new(x, y)));
        }
    }

    fn finish(&self) -> operation::Outcome<Option<VerticalHit>> {
        operation::Outcome::Some(self.hit)
    }
}

pub(super) fn hit_vertical_edge(
    target: widget::Id,
    entry: VerticalEntry,
    source_padding: Option<f32>,
) -> Task<Option<VerticalHit>> {
    widget::operate(HitVerticalEdge { target, entry, source_padding, hit: None })
}

struct HitTableRow {
    scroll: widget::Id,
    cells: Vec<(widget::Id, Option<Rectangle>)>,
    row: usize,
    x: f32,
    saved_offset: f32,
    max_offset: f32,
}

impl widget::Operation<Option<VerticalHit>> for HitTableRow {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn widget::Operation<Option<VerticalHit>>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&widget::Id>, bounds: Rectangle) {
        if let Some((_, cell)) = self.cells.iter_mut().find(|(cell_id, _)| id == Some(cell_id)) {
            *cell = Some(bounds);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        content: Rectangle,
        _: iced::Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        if id == Some(&self.scroll) {
            self.max_offset = (content.width - bounds.width).max(0.0);
        }
    }

    fn finish(&self) -> operation::Outcome<Option<VerticalHit>> {
        let offset = self.saved_offset.clamp(0.0, self.max_offset);
        let x = self.x + offset;
        let column = self
            .cells
            .iter()
            .enumerate()
            .filter_map(|(i, (_, bounds))| {
                let bounds = (*bounds)?;
                Some((i, (bounds.x - x).max(x - bounds.x - bounds.width).max(0.0)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        operation::Outcome::Some(column.map(|column| VerticalHit::TableCell { row: self.row, column, offset }))
    }
}

pub(super) fn hit_table_row(
    scroll: widget::Id,
    cells: Vec<widget::Id>,
    row: usize,
    x: f32,
    saved_offset: f32,
) -> Task<Option<VerticalHit>> {
    widget::operate(HitTableRow {
        scroll,
        cells: cells.into_iter().map(|id| (id, None)).collect(),
        row,
        x,
        saved_offset,
        max_offset: 0.0,
    })
}

fn shape(text: &str, font: Font, size: f32, line_height: f32, shown_start: usize, wrap_address: bool) -> Shaped {
    // Shape addresses as in the rendered view, including at potential breaks
    // inside ligatures. The layout offsets still refer to the original text.
    let breaks: Vec<_> = if wrap_address { address::character_breaks(text).collect() } else { Vec::new() };
    let layout_text = (!breaks.is_empty()).then(|| address::layout_text(text, 0..text.len(), &breaks));
    let paragraph = Paragraph::with_text(core_text::Text {
        content: layout_text.as_deref().unwrap_or(text),
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: LineHeight::Relative(line_height),
        font,
        align_x: core_text::Alignment::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: Shaping::Advanced,
        wrapping: Wrapping::None,
    });
    let mut clusters: Vec<Cluster> = Vec::new();
    let mut ascent = size * line_height * 0.6;
    let mut descent = size * line_height * 0.4;
    let mut width: f32 = 0.0;
    let mut glyph = (ascent, descent);
    if let Some(line) = paragraph.buffer().lines.first().and_then(|l| l.layout_opt()).and_then(|l| l.first()) {
        glyph = (line.max_ascent, line.max_descent);
    }
    if let Some(run) = paragraph.buffer().layout_runs().next() {
        ascent = run.line_y - run.line_top;
        descent = run.line_height - ascent;
        width = run.line_w;
        for g in run.glyphs {
            let start = address::text_offset(g.start, &breaks);
            let end = address::text_offset(g.end, &breaks);
            if start == end {
                continue;
            }
            match clusters.last_mut() {
                Some(c) if c.start == shown_start + start => c.w = (g.x + g.w - c.x).max(c.w),
                _ => {
                    let ch = text[start..].chars().next().unwrap_or(' ');
                    clusters.push(Cluster {
                        start: shown_start + start,
                        end: shown_start + end,
                        x: g.x,
                        w: g.w,
                        space: !wrap_address && matches!(ch, ' ' | '\t' | '\u{3000}'),
                        break_before: wrap_address || flow::is_cjk(ch),
                        no_break_after: !wrap_address && flow::no_break_after(ch),
                        no_break_before: !wrap_address && flow::no_break_before(ch),
                    })
                }
            }
        }
    }
    clusters.sort_by_key(|c| c.start);
    // Every byte in a cluster: each one reaches the next.
    let end = shown_start + text.len();
    for i in 0..clusters.len() {
        clusters[i].end = clusters.get(i + 1).map_or(end, |n| n.start);
    }
    Shaped { paragraph, clusters, ascent, descent, glyph, width }
}

impl LiveText<'_> {
    fn key_of(&self, run: &Run) -> Option<ShapeKey> {
        match &run.kind {
            RunKind::Text { text, look } | RunKind::Label { text, look } => Some(ShapeKey {
                text: text.clone(),
                font: look.font,
                size: look.size.to_bits(),
                line_height: self.line_height.to_bits(),
                wrap_address: look.wrap_address,
            }),
            _ => None,
        }
    }

    fn empty_metrics(&self, state: &mut State) -> (f32, f32) {
        let key = ShapeKey {
            text: " ".into(),
            font: self.base.0,
            size: self.base.1.to_bits(),
            line_height: self.line_height.to_bits(),
            wrap_address: false,
        };
        let shaped =
            state.cache.entry(key).or_insert_with(|| shape(" ", self.base.0, self.base.1, self.line_height, 0, false));
        (shaped.ascent, shaped.descent)
    }

    fn measure(&self, state: &mut State, renderer: &Renderer, width: f32) {
        let mut keys = Vec::with_capacity(self.runs.len());
        let mut items = Vec::with_capacity(self.runs.len());
        for run in &self.runs {
            let key = self.key_of(run);
            let item = match &run.kind {
                RunKind::Text { text, look } => {
                    let k = key.clone().unwrap_or_else(|| unreachable!());
                    let shaped = state
                        .cache
                        .entry(k)
                        .or_insert_with(|| shape(text, look.font, look.size, self.line_height, 0, look.wrap_address));
                    let clusters = shaped
                        .clusters
                        .iter()
                        .map(|c| Cluster { start: c.start + run.shown.start, end: c.end + run.shown.start, ..*c })
                        .collect();
                    Measured::Text { clusters, ascent: shaped.ascent, descent: shaped.descent, glyph: shaped.glyph }
                }
                RunKind::Label { text, look } => {
                    let k = key.clone().unwrap_or_else(|| unreachable!());
                    let shaped = state
                        .cache
                        .entry(k)
                        .or_insert_with(|| shape(text, look.font, look.size, self.line_height, 0, false));
                    object_or_decoration(&run.shown, shaped.width, shaped.ascent, shaped.descent, false, false)
                }
                RunKind::Image { picture, look, .. } => {
                    let size = look.size(page_image::measure(renderer, picture), width);
                    let frame = 2.0 * look.frame();
                    object_or_decoration(&run.shown, size.width + frame, size.height + frame, 0.0, true, false)
                }
                RunKind::Svg { width: w, height: h, center, display, .. } => {
                    // A formula sits around the middle of the text's lowercase letters.
                    let axis = if *center { self.base.1 * 0.3 } else { 0.0 };
                    let ascent = if *center { h / 2.0 + axis } else { *h };
                    object_or_decoration(&run.shown, *w, ascent, (h - ascent).max(0.0), false, *display)
                }
                RunKind::Newline => Measured::Newline { at: run.shown.start },
            };
            keys.push(key);
            items.push(item);
        }
        let empty = self.empty_metrics(state);
        // Forget shapes no run uses any more (the empty line's stays).
        state.cache.retain(|k, _| k.text == " " || keys.iter().any(|x| x.as_ref() == Some(k)));
        state.flow = flow::layout(&items, width, empty, self.len);
        state.flow.align_x(width, self.align_x);
        state.empty = empty;
        state.items = items;
        state.keys = keys;
    }

    fn line(&self, state: &State, head: usize) -> usize {
        let line = state.flow.line_of(head);
        if self.before_wrap && line > 0 && state.flow.lines[line].shown.start == head {
            let previous = &state.flow.lines[line - 1];
            if !previous.hard && previous.shown.end == head {
                return line - 1;
            }
        }
        line
    }

    fn caret_rect(&self, state: &State, origin: Point, head: usize) -> Rectangle {
        let c = if self.before_wrap {
            state.flow.caret_on_line(&state.items, head, self.line(state, head))
        } else {
            state.flow.caret(&state.items, head)
        };
        let line = &state.flow.lines[c.line];
        Rectangle::new(Point::new(origin.x + c.x, origin.y + line.top), Size::new(1.5, line.height))
    }

    /// The caret rectangle for the IME: the composed text lines up with the
    /// line's base text (`ime::align`), not with the bottom of a taller line.
    fn ime_cursor(&self, state: &State, origin: Point) -> Rectangle {
        let head = self.vertical_entry.map_or(self.sel.1, |entry| entry.hit(state, origin.x));
        let rect = self.caret_rect(state, origin, head);
        let line = &state.flow.lines[self.line(state, head)];
        let (ascent, descent) = state.empty;
        ime::align(rect, origin.y + line.baseline + (descent - ascent) / 2.0, self.base.1)
    }
}

fn object_or_decoration(
    shown: &Range<usize>,
    width: f32,
    ascent: f32,
    descent: f32,
    block: bool,
    centered: bool,
) -> Measured {
    if shown.is_empty() {
        Measured::Decoration { at: shown.start, width, ascent, descent, block }
    } else {
        Measured::Object { shown: shown.clone(), width, ascent, descent, centered }
    }
}

impl Widget<EditorMsg, Theme, Renderer> for LiveText<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        let width = limits.max().width;
        let width = if width.is_finite() { width } else { 800.0 };
        self.measure(state, renderer, width);
        layout::Node::new(Size::new(width, state.flow.height))
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        if self.vertical_entry.is_none() {
            let mut caret = CaretRect(self.caret_rect(state, layout.bounds().position(), self.sel.1));
            operation.custom(Some(&self.id), layout.bounds(), &mut caret);
        }
        state.vertical_request = self.vertical_entry.map(|entry| entry.request);
        operation.custom(Some(&self.id), layout.bounds(), state);
        operation.focusable(Some(&self.id), layout.bounds(), state);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, EditorMsg>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        if !self.held {
            state.released = false;
        }
        let bounds = layout.bounds();
        let hit = |state: &State, p: Point| {
            let local = p - bounds.position();
            state.flow.hit(&state.items, local.x, local.y.clamp(0.0, (state.flow.height - 1.0).max(0.0)))
        };
        match event {
            Event::Window(window::Event::Unfocused) => {
                if let Some(f) = &mut state.focus {
                    f.is_window_focused = false;
                }
            }
            Event::Window(window::Event::Focused) => {
                if let Some(f) = &mut state.focus {
                    f.is_window_focused = true;
                    f.updated_at = Instant::now();
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if state.last_head != self.sel.1 {
                    state.last_head = self.sel.1;
                    if let Some(f) = &mut state.focus {
                        f.updated_at = *now;
                    }
                }
                if let Some(f) = &mut state.focus
                    && f.is_window_focused
                {
                    f.now = *now;
                    let wait = Focus::BLINK - (f.now - f.updated_at).as_millis() % Focus::BLINK;
                    shell.request_redraw_at(f.now + Duration::from_millis(wait as u64));
                }
                let method = match &state.focus {
                    Some(Focus { is_window_focused: true, .. }) => input_method::InputMethod::Enabled {
                        cursor: self.ime_cursor(state, bounds.position()),
                        purpose: input_method::Purpose::Normal,
                        preedit: state.preedit.as_ref().map(input_method::Preedit::as_ref),
                    },
                    _ => input_method::InputMethod::Disabled,
                };
                shell.request_input_method(&method);
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => state.modifiers = *m,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some((at, link)) =
                    cursor.position_over(bounds).and_then(|p| self.image_at(state, p - bounds.position()))
                {
                    state.focus = Some(Focus::now());
                    state.last_click = None;
                    shell.publish(EditorMsg::Image(ImageMsg::Pressed { at, link }));
                    shell.capture_event();
                } else if let Some(p) = cursor.position_over(bounds) {
                    let click = mouse::Click::new(p, mouse::Button::Left, state.last_click);
                    state.last_click = Some(click);
                    state.focus = Some(Focus::now());
                    state.preferred_x = None;
                    let at = hit(state, p);
                    let msg = match click.kind() {
                        mouse::click::Kind::Single => {
                            let link = (state.modifiers.control() || state.modifiers.command())
                                .then(|| self.link_at(state, p - bounds.position()))
                                .flatten();
                            match link {
                                Some((dest, source)) => EditorMsg::Link(dest, source),
                                None => {
                                    state.dragging = true;
                                    EditorMsg::Live(LiveMsg::Click { at, extend: state.modifiers.shift() })
                                }
                            }
                        }
                        mouse::click::Kind::Double => EditorMsg::Live(LiveMsg::SelectWord(at)),
                        mouse::click::Kind::Triple => EditorMsg::Live(LiveMsg::SelectAll),
                    };
                    shell.publish(msg);
                    shell.capture_event();
                } else if state.focus.is_some() {
                    state.focus = None;
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if let Some((at, _)) =
                    cursor.position_over(bounds).and_then(|p| self.image_at(state, p - bounds.position()))
                {
                    shell.publish(EditorMsg::Image(ImageMsg::RightClicked(at)));
                    shell.capture_event();
                } else if let Some(p) = cursor.position_over(bounds) {
                    state.focus = Some(Focus::now());
                    state.preferred_x = None;
                    let link = self.link_at(state, p - bounds.position()).map(|(dest, _)| dest);
                    shell.publish(EditorMsg::RightClicked(RightClick::Live(hit(state, p), link)));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging || (self.held && !state.released) => {
                if let Some(p) = cursor.position() {
                    let at = hit(state, p);
                    shell.publish(EditorMsg::Live(LiveMsg::Drag(at)));
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.dragging = false;
                state.released = true;
                if let Some((at, _)) =
                    cursor.position_over(bounds).and_then(|p| self.image_at(state, p - bounds.position()))
                {
                    shell.publish(EditorMsg::Image(ImageMsg::Released(at)));
                }
            }
            Event::InputMethod(event) => match event {
                input_method::Event::Opened | input_method::Event::Closed => {
                    state.preedit = matches!(event, input_method::Event::Opened).then(input_method::Preedit::new);
                    shell.request_redraw();
                }
                input_method::Event::Preedit(content, selection) if state.focus.is_some() => {
                    state.preedit = Some(input_method::Preedit {
                        content: content.clone(),
                        selection: selection.clone(),
                        text_size: Some(Pixels(self.base.1)),
                    });
                    shell.request_redraw();
                }
                input_method::Event::Commit(text) if state.focus.is_some() => {
                    state.preferred_x = None;
                    shell.publish(EditorMsg::Live(LiveMsg::Insert(text.clone())));
                    shell.capture_event();
                }
                _ => {}
            },
            Event::Keyboard(keyboard::Event::KeyPressed {
                key, modified_key, physical_key, modifiers, text, ..
            }) if state.focus.is_some() => {
                state.modifiers = *modifiers;
                let press = KeyPress {
                    key: key.clone(),
                    modified_key: modified_key.clone(),
                    physical_key: *physical_key,
                    modifiers: *modifiers,
                    text: text.clone(),
                    status: Status::Focused { is_hovered: cursor.is_over(bounds) },
                };
                if let Some(binding) = (self.key_binding)(press) {
                    if !matches!(binding, Binding::Unfocus) {
                        shell.capture_event();
                    }
                    // A horizontal scrollable passes its translated viewport to its content.
                    let offset = self.table_column_start.map_or(0.0, |start| viewport.x - (bounds.x - start));
                    self.apply(binding, state, shell, bounds.x - offset);
                    if let Some(f) = &mut state.focus {
                        f.updated_at = Instant::now();
                    }
                }
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let origin = bounds.position();
        let flow = &state.flow;
        let quad = |renderer: &mut Renderer, r: Rectangle, color: Color| {
            renderer.fill_quad(Quad { bounds: r, ..Quad::default() }, color);
        };
        // Backgrounds of styled text (code, highlight), then marks and the selection.
        for line in &flow.lines {
            for f in &line.frags {
                if let Some(Run { kind: RunKind::Text { look, .. } | RunKind::Label { look, .. }, .. }) =
                    self.runs.get(f.item)
                    && let Some(bg) = look.background
                {
                    let top = origin.y + line.baseline - look.size * 1.0;
                    quad(
                        renderer,
                        Rectangle::new(Point::new(origin.x + f.x, top), Size::new(f.width, look.size * 1.3)),
                        bg,
                    );
                }
            }
        }
        let rect = |(x, y, w, h): (f32, f32, f32, f32)| {
            Rectangle::new(Point::new(origin.x + x, origin.y + y), Size::new(w, h))
        };
        for (range, color) in &self.marks {
            for r in flow.rects(&state.items, range.clone()) {
                quad(renderer, rect(r), *color);
            }
        }
        let (a, h) = self.sel;
        for r in flow.rects(&state.items, a.min(h)..a.max(h)) {
            quad(renderer, rect(r), self.selection);
        }
        // Text, decorations and objects.
        for line in &flow.lines {
            let line_clip = Rectangle::new(
                Point::new(bounds.x - 1000.0, origin.y + line.top),
                Size::new(bounds.width + 2000.0, line.height.max(1.0)),
            );
            for f in &line.frags {
                let Some(run) = self.runs.get(f.item) else { continue };
                match &run.kind {
                    RunKind::Text { look, .. } | RunKind::Label { look, .. } => {
                        let Some(Some(key)) = state.keys.get(f.item) else { continue };
                        let Some(shaped) = state.cache.get(key) else { continue };
                        let continues_left = f.clusters.start > 0 && matches!(run.kind, RunKind::Text { .. });
                        let continues_right = match &state.items[f.item] {
                            Measured::Text { clusters, .. } => f.clusters.end < clusters.len(),
                            _ => false,
                        };
                        let left = if continues_left { origin.x + f.x } else { line_clip.x };
                        let right =
                            if continues_right { origin.x + f.x + f.width } else { line_clip.x + line_clip.width };
                        let clip = Rectangle::new(
                            Point::new(left, line_clip.y - line.height),
                            Size::new(right - left, line.height * 3.0),
                        );
                        let Some(clip) = clip.intersection(viewport) else { continue };
                        let position = Point::new(origin.x + f.x - f.run_x, origin.y + line.baseline - shaped.ascent);
                        renderer.fill_paragraph(&shaped.paragraph, position, look.color, clip);
                        let (underline, strike) = flow::decoration_tops(line.text_top, look.size, self.line_height);
                        for (drawn, y) in [(look.underline, underline), (look.strike, strike)] {
                            if drawn {
                                quad(
                                    renderer,
                                    Rectangle::new(
                                        Point::new(
                                            origin.x + f.x,
                                            self.grid.top(position.y, shaped.ascent, origin.y + y),
                                        ),
                                        Size::new(f.width, DECORATION_THICKNESS),
                                    ),
                                    look.color,
                                );
                            }
                        }
                    }
                    RunKind::Image { picture, look, .. } => {
                        if let Measured::Object { ascent, .. } | Measured::Decoration { ascent, .. } =
                            state.items[f.item]
                        {
                            let r = Rectangle::new(
                                Point::new(origin.x + f.x, origin.y + line.baseline - ascent),
                                Size::new(f.width, ascent),
                            );
                            page_image::draw(renderer, picture, r, look.frame(), *viewport);
                        }
                    }
                    RunKind::Svg { handle, height, .. } => {
                        if let Measured::Object { ascent, .. } | Measured::Decoration { ascent, .. } =
                            state.items[f.item]
                        {
                            let r = Rectangle::new(
                                Point::new(origin.x + f.x, origin.y + line.baseline - ascent),
                                Size::new(f.width, *height),
                            );
                            core_svg::Renderer::draw_svg(renderer, core_svg::Svg::new(handle.clone()), r, *viewport);
                        }
                    }
                    RunKind::Newline => {}
                }
            }
        }
        // The caret.
        if a == h
            && self.vertical_entry.is_none()
            && let Some(focus) = &state.focus
            && focus.caret_visible()
            && state.preedit.as_ref().is_none_or(|p| p.content.is_empty())
        {
            quad(renderer, self.caret_rect(state, origin, self.sel.1), self.caret);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        let over = cursor.position_over(layout.bounds()).map(|p| p - layout.bounds().position());
        match over.and_then(|p| self.image_at(state, p)) {
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::None,
        }
    }
}

impl LiveText<'_> {
    /// The image under a point of the layout: where it is written, and its
    /// link. The offsets in a table's cell are its own, so its images are
    /// only text there.
    fn image_at(&self, state: &State, p: iced::Vector) -> Option<(usize, Option<String>)> {
        if self.in_table {
            return None;
        }
        let line = state.flow.lines.iter().find(|l| p.y >= l.top && p.y < l.top + l.height)?;
        line.frags.iter().find_map(|f| {
            let RunKind::Image { at, link, .. } = &self.runs.get(f.item)?.kind else { return None };
            let (Measured::Object { ascent, .. } | Measured::Decoration { ascent, .. }) = state.items[f.item] else {
                return None;
            };
            let image = Rectangle::new(Point::new(f.x, line.baseline - ascent), Size::new(f.width, ascent));
            image.contains(Point::new(p.x, p.y)).then(|| (*at, link.clone()))
        })
    }

    /// The link under a point of the layout.
    fn link_at(&self, state: &State, p: iced::Vector) -> Option<(String, usize)> {
        let line = state.flow.lines.iter().find(|l| p.y >= l.top && p.y < l.top + l.height)?;
        let f = line.frags.iter().find(|f| p.x >= f.x && p.x < f.x + f.width)?;
        match &self.runs.get(f.item)?.kind {
            RunKind::Text { look, .. } | RunKind::Label { look, .. } => look.link.clone(),
            _ => None,
        }
    }

    /// Does what a key binding says.
    fn apply(&self, binding: Binding<EditorMsg>, state: &mut State, shell: &mut Shell<'_, EditorMsg>, origin_x: f32) {
        let vertical = |state: &mut State, down: bool| {
            let head = self.sel.1;
            let x = state
                .preferred_x
                .unwrap_or_else(|| state.flow.caret_on_line(&state.items, head, self.line(state, head)).x);
            state.preferred_x = Some(x);
            if self.before_wrap {
                state.flow.vertical_from(&state.items, self.line(state, head), x, down)
            } else {
                state.flow.vertical(&state.items, head, x, down)
            }
        };
        let line = |state: &State| self.line(state, self.sel.1);
        let live = |m: LiveMsg| EditorMsg::Live(m);
        match binding {
            Binding::Custom(EditorMsg::Bind(b @ (Bind::Up | Bind::Down | Bind::ShiftUp | Bind::ShiftDown))) => {
                let down = matches!(b, Bind::Down | Bind::ShiftDown);
                let select = matches!(b, Bind::ShiftUp | Bind::ShiftDown);
                let target = if select && self.cell_range_selected { None } else { vertical(state, down) };
                match target {
                    Some(at) => shell.publish(live(LiveMsg::MoveTo { at, select })),
                    None => {
                        shell.publish(if let Some(x) = state.preferred_x.filter(|_| !select) {
                            live(LiveMsg::VerticalEdge { down, x: origin_x + x })
                        } else {
                            state.preferred_x = None;
                            EditorMsg::Bind(b)
                        });
                    }
                }
            }
            Binding::Custom(m) => {
                state.preferred_x = None;
                shell.publish(m);
            }
            Binding::Move(m) | Binding::Select(m) => {
                let select = matches!(binding, Binding::Select(_));
                match m {
                    Motion::Up | Motion::Down => {
                        let down = m == Motion::Down;
                        match vertical(state, down) {
                            Some(at) => shell.publish(live(LiveMsg::MoveTo { at, select })),
                            None => shell.publish(EditorMsg::Bind(match (down, select) {
                                (true, true) => Bind::ShiftDown,
                                (true, false) => Bind::Down,
                                (false, true) => Bind::ShiftUp,
                                (false, false) => Bind::Up,
                            })),
                        }
                    }
                    Motion::Home => {
                        state.preferred_x = None;
                        shell.publish(live(LiveMsg::MoveTo { at: state.flow.line_start(line(state)), select }));
                    }
                    Motion::End => {
                        state.preferred_x = None;
                        let at = state.flow.line_end(&state.items, line(state));
                        shell.publish(live(LiveMsg::LineEnd {
                            at,
                            select,
                            before_wrap: state.flow.line_of(at) != line(state),
                        }));
                    }
                    Motion::PageUp => shell.publish(live(LiveMsg::MoveTo { at: 0, select })),
                    Motion::PageDown => shell.publish(live(LiveMsg::MoveTo { at: self.len, select })),
                    _ => {
                        state.preferred_x = None;
                        shell.publish(live(LiveMsg::Motion { motion: m, select }));
                    }
                }
            }
            Binding::Insert(c) => {
                state.preferred_x = None;
                shell.publish(live(LiveMsg::Insert(c.to_string())));
            }
            Binding::Enter => shell.publish(EditorMsg::Bind(Bind::Enter)),
            Binding::Backspace => shell.publish(EditorMsg::Bind(Bind::Backspace)),
            Binding::Delete => shell.publish(EditorMsg::Bind(Bind::Delete)),
            Binding::SelectAll => shell.publish(EditorMsg::Command(EditorCommand::SelectAll)),
            Binding::SelectWord => shell.publish(live(LiveMsg::SelectWord(self.sel.1))),
            Binding::SelectLine => shell.publish(live(LiveMsg::SelectAll)),
            Binding::Copy => shell.publish(EditorMsg::Command(EditorCommand::Copy)),
            Binding::Cut => shell.publish(EditorMsg::Command(EditorCommand::Cut)),
            Binding::Paste => shell.publish(EditorMsg::Command(EditorCommand::Paste)),
            Binding::Sequence(bindings) => {
                for b in bindings {
                    self.apply(b, state, shell, origin_x);
                }
            }
            Binding::Unfocus => state.focus = None,
        }
    }
}

impl<'a> From<LiveText<'a>> for Element<'a, EditorMsg> {
    fn from(w: LiveText<'a>) -> Self {
        Element::new(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::editor::view::code_font;
    use crate::app::view::APP_FONT;

    const SIZE: f32 = 15.0;
    const LINE_HEIGHT: f32 = 1.6;

    #[test]
    fn an_editable_address_wraps_at_its_next_character_including_punctuation() {
        let prefix = "[Link](";
        let url = "https://example.org/(long-path)";
        let addr = shape(url, APP_FONT, SIZE, LINE_HEIGHT, prefix.len(), true);
        let leading = shape(prefix, APP_FONT, SIZE, LINE_HEIGHT, 0, false);
        let len = prefix.len() + url.len();
        let cut = url.find(':').unwrap();
        let width = leading.width + addr.clusters[cut].x + addr.clusters[cut].w / 4.0;
        let metrics = (addr.ascent, addr.descent);
        let item =
            |s: Shaped| Measured::Text { clusters: s.clusters, ascent: s.ascent, descent: s.descent, glyph: s.glyph };
        let items = [item(leading), item(addr)];
        let flow = flow::layout(&items, width, metrics, len);
        let offset = prefix.len() + cut;
        assert_eq!(flow.lines[0].shown.end, offset);
        assert_eq!(flow.lines[1].shown.start, offset);
        assert_eq!(flow.caret(&items, offset).line, 1);
        assert_eq!(flow.hit(&items, 0.0, flow.lines[1].top + 1.0), offset);
    }

    type TestRun<'a> = (&'a str, f32, Font);

    /// The height of the runs as the rendered text widget lays them out.
    fn rendered_height(runs: &[TestRun]) -> f32 {
        let spans: Vec<iced::widget::text::Span<'_, (), Font>> =
            runs.iter().map(|(t, s, f)| iced::widget::text::Span::new(*t).size(*s).font(*f)).collect();
        let p = Paragraph::with_spans(core_text::Text {
            content: spans.as_slice(),
            bounds: Size::new(1000.0, f32::INFINITY),
            size: Pixels(SIZE),
            line_height: LineHeight::Relative(LINE_HEIGHT),
            font: APP_FONT,
            align_x: core_text::Alignment::Default,
            align_y: iced::alignment::Vertical::Top,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::WordOrGlyph,
        });
        p.min_bounds().height
    }

    /// The height of the same runs as the editing widget lays them out.
    fn editing_height(runs: &[TestRun]) -> f32 {
        let mut at = 0;
        let items: Vec<Measured> = runs
            .iter()
            .map(|(t, size, font)| {
                let shaped = shape(t, *font, *size, LINE_HEIGHT, at, false);
                at += t.len();
                Measured::Text {
                    clusters: shaped.clusters,
                    ascent: shaped.ascent,
                    descent: shaped.descent,
                    glyph: shaped.glyph,
                }
            })
            .collect();
        let empty = shape(" ", APP_FONT, SIZE, LINE_HEIGHT, 0, false);
        flow::layout(&items, 1000.0, (empty.ascent, empty.descent), at).height
    }

    /// Where the rendered blocks' text widget (`view::rich`) draws the
    /// underline and the strikethrough of the last run (the tops of the
    /// lines): from the top of the part of the span on the line, as the
    /// paragraph lays it out.
    fn rendered_decorations(runs: &[TestRun]) -> (f32, f32) {
        let spans: Vec<iced::widget::text::Span<'_, (), Font>> =
            runs.iter().map(|(t, s, f)| iced::widget::text::Span::new(*t).size(*s).font(*f)).collect();
        let p = Paragraph::with_spans(core_text::Text {
            content: spans.as_slice(),
            bounds: Size::new(1000.0, f32::INFINITY),
            size: Pixels(SIZE),
            line_height: LineHeight::Relative(LINE_HEIGHT),
            font: APP_FONT,
            align_x: core_text::Alignment::Default,
            align_y: iced::alignment::Vertical::Top,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::WordOrGlyph,
        });
        let region = p.span_bounds(runs.len() - 1)[0];
        flow::decoration_tops(region.y, runs[runs.len() - 1].1, LINE_HEIGHT)
    }

    /// Where the editing widget draws them, for the same runs.
    fn editing_decorations(runs: &[TestRun], object: Option<(f32, f32)>) -> (f32, f32) {
        let mut at = 0;
        let mut items: Vec<Measured> = Vec::new();
        if let Some((ascent, descent)) = object {
            items.push(Measured::Object { shown: 0..1, width: 10.0, ascent, descent, centered: false });
            at = 1;
        }
        for (t, size, font) in runs {
            let shaped = shape(t, *font, *size, LINE_HEIGHT, at, false);
            at += t.len();
            items.push(Measured::Text {
                clusters: shaped.clusters,
                ascent: shaped.ascent,
                descent: shaped.descent,
                glyph: shaped.glyph,
            });
        }
        let empty = shape(" ", APP_FONT, SIZE, LINE_HEIGHT, 0, false);
        let flow = flow::layout(&items, 1000.0, (empty.ascent, empty.descent), at);
        let line = &flow.lines[0];
        let (underline, strike) = flow::decoration_tops(line.text_top, runs[runs.len() - 1].1, LINE_HEIGHT);
        // Relative to a line without the object.
        let shift = line.baseline
            - flow::layout(&items[usize::from(object.is_some())..], 1000.0, (0.0, 0.0), at).lines[0].baseline;
        (underline - shift, strike - shift)
    }

    #[test]
    fn a_link_is_underlined_where_it_is_when_rendered() {
        let bold = Font { weight: iced::font::Weight::Bold, ..APP_FONT };
        let cases: [(&str, Vec<TestRun>); 5] = [
            ("plain", vec![("a link", SIZE, APP_FONT)]),
            ("after text", vec![("hello ", SIZE, APP_FONT), ("a link", SIZE, APP_FONT)]),
            ("code", vec![("hello ", SIZE, APP_FONT), ("x", SIZE, code_font())]),
            ("superscript", vec![("hello ", SIZE, APP_FONT), ("x", SIZE * 0.75, APP_FONT)]),
            ("bold", vec![("hello ", SIZE, APP_FONT), ("x", SIZE, bold)]),
        ];
        for (name, runs) in cases {
            let rendered = rendered_decorations(&runs);
            for object in [None, Some((SIZE * 3.0, SIZE))] {
                let editing = editing_decorations(&runs, object);
                assert!(
                    (rendered.0 - editing.0).abs() < 0.01 && (rendered.1 - editing.1).abs() < 0.01,
                    "{name} (object: {object:?}): rendered {rendered:?}, editing {editing:?}"
                );
            }
        }
    }

    #[test]
    fn an_underline_is_clear_of_the_baseline_and_inside_the_line() {
        for (name, font) in [("text", APP_FONT), ("code", code_font())] {
            let shaped = shape("a link", font, SIZE, LINE_HEIGHT, 0, false);
            let (underline, _) = flow::decoration_tops(0.0, SIZE, LINE_HEIGHT);
            let below = underline - shaped.ascent;
            assert!(below >= SIZE * 0.1, "{name}: {below} below the baseline");
            assert!(underline + DECORATION_THICKNESS <= shaped.ascent + shaped.descent, "{name}: below the line");
        }
    }

    #[test]
    fn a_line_is_as_tall_as_when_rendered_whatever_fonts_it_mixes() {
        let bold = Font { weight: iced::font::Weight::Bold, ..APP_FONT };
        let cases: [(&str, Vec<TestRun>); 5] = [
            ("plain", vec![("hello world", SIZE, APP_FONT)]),
            ("code", vec![("hello ", SIZE, APP_FONT), ("x", SIZE, code_font()), (" w", SIZE, APP_FONT)]),
            ("code only", vec![("x", SIZE, code_font())]),
            ("superscript", vec![("hello ", SIZE, APP_FONT), ("x", SIZE * 0.75, APP_FONT), (" w", SIZE, APP_FONT)]),
            ("bold", vec![("hello ", SIZE, APP_FONT), ("x", SIZE, bold)]),
        ];
        for (name, runs) in cases {
            let (rendered, editing) = (rendered_height(&runs), editing_height(&runs));
            assert!((rendered - editing).abs() < 0.01, "{name}: rendered {rendered}, editing {editing}");
        }
    }
}

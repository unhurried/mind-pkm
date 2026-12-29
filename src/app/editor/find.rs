//! The find bar: finding and replacing in the page's source.

use super::page::{content_sel, move_content};
use super::{Editor, EditorMsg};
use crate::markdown::edit::{self, Sel};
use crate::markdown::find;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::{Operation, Tree, Widget, operation::focusable, tree};
use iced::advanced::{Clipboard, Shell, overlay, renderer};
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::widget::{Id, operation};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Task, Theme, Vector, mouse};
use std::ops::Range;

#[derive(Debug, Clone, PartialEq)]
pub enum FindMsg {
    Query(String),
    Replacement(String),
    MatchCase(bool),
    Next,
    Previous,
    Replace,
    ReplaceAll,
    Close,
}

#[derive(Debug, Default)]
pub struct FindBar {
    pub query: String,
    pub replacement: String,
    /// Whether the replace field is shown.
    pub replacing: bool,
    pub match_case: bool,
    /// The matches in the page's source, found for `found`.
    pub matches: Vec<Range<usize>>,
    found: Option<(u64, String, bool)>,
}

impl FindBar {
    /// Whether the matches were found in this revision of the page, for the
    /// query as it is.
    fn found_in(&self, revision: u64) -> bool {
        self.found.as_ref().is_some_and(|(r, q, c)| *r == revision && *q == self.query && *c == self.match_case)
    }

    /// Finds the matches again if the page or the query changed.
    pub fn refresh(&mut self, text: &str, revision: u64) {
        if !self.found_in(revision) {
            self.matches = find::find_all(text, &self.query, self.match_case);
            self.found = Some((revision, self.query.clone(), self.match_case));
        }
    }
}

impl Editor {
    /// Ctrl+F / Ctrl+H: opens the bar with the selected text and puts the focus in it.
    pub(super) fn open_find(&mut self, replacing: bool) -> Task<EditorMsg> {
        let selected = self.selection_text();
        let bar = self.find.get_or_insert_with(FindBar::default);
        if !selected.is_empty() && !selected.contains('\n') {
            bar.query = selected;
        }
        bar.replacing = replacing;
        self.refresh_find();
        Task::batch([operation::focus(self.id("find")), operation::select_all(self.id("find"))])
    }

    /// The selected source (in source mode, of the source editor).
    fn selection_text(&self) -> String {
        match &self.source {
            Some(source) => source.selection().unwrap_or_default(),
            None => self.page.selected_source(),
        }
    }

    /// Finds the matches again if the find bar is open and the page or the
    /// query changed (after every message: the text is taken only then).
    pub(super) fn refresh_find(&mut self) {
        let revision = self.page.revision();
        let Some(bar) = self.find.as_mut().filter(|bar| !bar.found_in(revision)) else { return };
        match &self.source {
            Some(source) => bar.refresh(&source.text(), revision),
            None => bar.refresh(self.page.text(), revision),
        }
    }

    /// The cursor and selection, in source mode those of the source editor.
    fn current_sel(&self) -> Sel {
        match &self.source {
            Some(source) => content_sel(source, &source.text()),
            None => self.page.sel(),
        }
    }

    /// The match that is selected, if one is.
    pub(super) fn current_match(&self) -> Option<Range<usize>> {
        let bar = self.find.as_ref()?;
        let sel = self.current_sel().range();
        bar.matches.iter().find(|m| **m == sel).cloned()
    }

    pub(super) fn find_message(&mut self, msg: FindMsg) -> Task<EditorMsg> {
        match msg {
            FindMsg::Query(q) => {
                if let Some(bar) = &mut self.find {
                    bar.query = q;
                }
                self.refresh_find();
                Task::none()
            }
            FindMsg::Replacement(r) => {
                if let Some(bar) = &mut self.find {
                    bar.replacement = r;
                }
                Task::none()
            }
            FindMsg::MatchCase(on) => {
                if let Some(bar) = &mut self.find {
                    bar.match_case = on;
                }
                self.refresh_find();
                Task::none()
            }
            FindMsg::Next => self.find_next(false),
            FindMsg::Previous => self.find_next(true),
            FindMsg::Replace => self.replace_current(),
            FindMsg::ReplaceAll => self.replace_all(),
            FindMsg::Close => self.close_find(),
        }
    }

    /// F3 / Shift+F3 and Enter in the bar: selects the next (previous) match.
    pub(super) fn find_next(&mut self, back: bool) -> Task<EditorMsg> {
        if self.find.as_ref().is_none_or(|b| b.query.is_empty()) {
            return self.open_find(self.find.as_ref().is_some_and(|b| b.replacing));
        }
        self.refresh_find();
        let sel = self.current_sel().range();
        let Some(bar) = &self.find else { return Task::none() };
        let at = if back { sel.start } else { sel.end };
        let Some(i) = find::next_match(&bar.matches, at, back) else { return Task::none() };
        let m = bar.matches[i].clone();
        self.select_source(Sel { anchor: m.start, head: m.end });
        Task::none()
    }

    /// Selects a range of the source, in its block (or the source editor).
    fn select_source(&mut self, sel: Sel) {
        match &mut self.source {
            Some(source) => {
                let text = source.text();
                move_content(source, &text, sel);
                self.page.set_source_sel(sel);
            }
            None => self.page.place(sel),
        }
    }

    /// Replace: the selected match is replaced, then the next one selected.
    fn replace_current(&mut self) -> Task<EditorMsg> {
        let Some(m) = self.current_match() else { return self.find_next(false) };
        let with = self.find.as_ref().map(|b| b.replacement.clone()).unwrap_or_default();
        self.leave_source_for_history();
        let new = edit::splice(self.page.text(), m.clone(), &with);
        self.page.set_text(new, Sel::caret(m.start + with.len()));
        self.refresh_source();
        self.refresh_find();
        self.find_next(false)
    }

    /// Replace All: every match replaced, as one change.
    fn replace_all(&mut self) -> Task<EditorMsg> {
        let Some(bar) = &self.find else { return Task::none() };
        let (query, with, case) = (bar.query.clone(), bar.replacement.clone(), bar.match_case);
        self.leave_source_for_history();
        let (new, n) = find::replace_all(self.page.text(), &query, &with, case);
        if n > 0 {
            let head = self.page.sel().head.min(new.len());
            self.page.set_text(new, Sel::caret(head));
            self.page.deactivate();
            self.refresh_source();
        }
        self.status.set(format!("{n} replaced"));
        self.refresh_find();
        Task::none()
    }

    /// Esc: the bar closes, the focus goes back to the page with the match selected.
    pub(super) fn close_find(&mut self) -> Task<EditorMsg> {
        self.find = None;
        if self.source.is_none() && self.page.active().is_none() {
            return Task::none();
        }
        self.focus()
    }

    /// What the highlighter marks: the query and whether case matters.
    pub(super) fn find_query(&self) -> Option<(String, bool)> {
        self.find.as_ref().filter(|b| !b.query.is_empty()).map(|b| (b.query.clone(), b.match_case))
    }

    /// "3 of 5" (or how many there are when none is selected).
    pub(super) fn find_status(&self) -> String {
        let Some(bar) = &self.find else { return String::new() };
        if bar.query.is_empty() {
            return String::new();
        }
        let n = bar.matches.len();
        match self.current_match().and_then(|m| bar.matches.iter().position(|x| *x == m)) {
            Some(i) => format!("{} of {n}", i + 1),
            None if n == 0 => "No results".to_string(),
            None => format!("{n} found"),
        }
    }
}

/// Moves focus while the widget handles Tab. Iced can deliver the next
/// keystroke in the same batch, before the application runs a focus task.
pub(super) fn tab_between_fields<'a>(
    content: impl Into<Element<'a, EditorMsg>>,
    find: Id,
    replace: Id,
) -> Element<'a, EditorMsg> {
    Element::new(ReplaceFields { content: content.into(), find, replace })
}

struct ReplaceFields<'a> {
    content: Element<'a, EditorMsg>,
    find: Id,
    replace: Id,
}

impl Widget<EditorMsg, Theme, Renderer> for ReplaceFields<'_> {
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, op: &mut dyn Operation) {
        self.content.as_widget_mut().operate(tree, layout, renderer, op);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, EditorMsg>,
        viewport: &Rectangle,
    ) {
        let widget = self.content.as_widget_mut();
        if let Event::Keyboard(keyboard::Event::KeyPressed { key: Key::Named(Named::Tab), modifiers, .. }) = event
            && (modifiers.is_empty() || *modifiers == Modifiers::SHIFT)
            && !shell.is_event_captured()
        {
            let mut other = OtherField { find: &self.find, replace: &self.replace, next: None };
            widget.operate(tree, layout, renderer, &mut other);
            if let Some(next) = other.next {
                widget.operate(tree, layout, renderer, &mut focusable::focus(next));
                shell.capture_event();
                shell.request_redraw();
                return;
            }
        }
        widget.update(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, EditorMsg, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(tree, layout, renderer, viewport, translation)
    }
}

struct OtherField<'a> {
    find: &'a Id,
    replace: &'a Id,
    next: Option<Id>,
}

impl Operation for OtherField<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            if id == Some(self.find) {
                self.next = Some(self.replace.clone());
            } else if id == Some(self.replace) {
                self.next = Some(self.find.clone());
            }
        }
    }
}

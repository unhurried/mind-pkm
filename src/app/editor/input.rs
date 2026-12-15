//! Keys: the editor's shortcuts and Escape, keys while whole blocks are
//! selected, the key bindings of the active region (Enter, Backspace, the
//! arrows... by the editing rules), the text editor's own actions, and the
//! messages of the widget editing a block in its rendered form.

use super::keys::{self, Bind};
use super::live_text::{self, LiveMsg, VerticalEntry, VerticalHit};
use super::page::content_sel;
use super::{Editor, EditorMsg, EditorPrefs, Effect};
use crate::markdown::edit::{self, Sel};
use crate::markdown::{BlockKind, format};
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::widget::text_editor::{Action, Edit, Motion};
use iced::{Task, window};

impl Editor {
    /// A key no widget took: the editor's shortcuts, and moving into the
    /// page when no block is active.
    pub(super) fn on_key(
        &mut self,
        event: keyboard::Event,
        prefs: &EditorPrefs,
        effects: &mut Vec<Effect>,
    ) -> Task<EditorMsg> {
        let (key, physical, modifiers, text) = match event {
            keyboard::Event::ModifiersChanged(m) => {
                self.modifiers = m;
                return Task::none();
            }
            keyboard::Event::KeyPressed { key, physical_key, modifiers, text, .. } => {
                (key, physical_key, modifiers, text)
            }
            _ => return Task::none(),
        };
        self.modifiers = modifiers;
        if let Some(dialog) = self.dialogs.front() {
            return match key {
                Key::Named(Named::Enter) => self.dialog_answered(dialog.default_answer(), effects),
                _ => Task::none(),
            };
        }
        // The keys stop at an enlarged image (Escape comes on its own).
        if self.viewer.is_some() {
            return Task::none();
        }
        if let Some(cmd) = keys::command_for_key(&key, physical, modifiers) {
            self.menu = None;
            return self.run(cmd, prefs, effects);
        }
        if self.page.selected_blocks().is_some() {
            return self.blocks_key(&key, modifiers, text.as_deref());
        }
        // Nothing active: arrow keys and typing start at the cursor, and
        // what was typed goes in.
        let typed: Option<String> = text
            .as_deref()
            .map(|t| t.chars().filter(|c| !c.is_control()).collect::<String>())
            .filter(|t| !t.is_empty() && !(modifiers.control() || modifiers.alt()));
        let starts =
            matches!(key, Key::Named(Named::ArrowUp | Named::ArrowDown | Named::Enter | Named::Home | Named::End))
                || typed.is_some();
        if starts && self.page.active().is_none() && self.source.is_none() {
            self.page.place(self.page.sel());
            self.page.snap_to_shown();
            match key {
                Key::Named(Named::Home) => self.page.perform(Action::Move(Motion::Home)),
                Key::Named(Named::End) => self.page.perform(Action::Move(Motion::End)),
                _ => {}
            }
            if matches!(key, Key::Named(Named::Enter)) && self.page.pending().is_some() {
                return self.on_bind(Bind::Enter, prefs);
            }
            for c in typed.iter().flat_map(|t| t.chars()) {
                let _ = self.on_action(Action::Edit(Edit::Insert(c)));
            }
            return self.focus();
        }
        Task::none()
    }

    /// Whether a menu of the window is open: the menu bar's, a right-click
    /// menu (the page's, a cell's) or an item's of the assets pane.
    pub(super) fn menu_open(&self) -> bool {
        self.menu.is_some()
            || self.context_menu.is_some()
            || self.image_menu.is_some()
            || self.table_ui.menu.is_some()
            || self.assets.as_ref().is_some_and(|a| a.menu.is_some())
    }

    pub(super) fn on_escape(&mut self) -> Task<EditorMsg> {
        if !self.dialogs.is_empty() {
            self.dialogs.pop_front();
        } else if self.viewer.is_some() {
            self.viewer = None;
            return self.focus();
        } else if self.menu_open() {
            self.menu = None;
            self.context_menu = None;
            self.image_menu = None;
            self.table_ui.menu = None;
            if let Some(pane) = &mut self.assets {
                pane.menu = None;
            }
        } else if self.find.is_some() {
            return self.close_find();
        } else if self.page.selected_blocks().is_some() {
            self.page.deselect_blocks();
        } else if self.fullscreen {
            self.fullscreen = false;
            if let Some(id) = self.window {
                return window::set_mode(id, window::Mode::Windowed);
            }
        }
        Task::none()
    }

    /// Keys while whole blocks are selected.
    fn blocks_key(&mut self, key: &Key, m: Modifiers, text: Option<&str>) -> Task<EditorMsg> {
        let Some((anchor, head)) = self.page.selected_blocks() else { return Task::none() };
        let last = self.page.doc().blocks.len().saturating_sub(1);
        match key {
            Key::Named(Named::Tab) if !(m.control() || m.command() || m.alt()) => self.indent_selected_items(m.shift()),
            Key::Named(Named::ArrowUp | Named::ArrowDown) if m.shift() => {
                let up = *key == Key::Named(Named::ArrowUp);
                let head = if up { head.saturating_sub(1) } else { (head + 1).min(last) };
                self.page.set_blocks_head(head);
                Task::none()
            }
            Key::Named(Named::ArrowUp) | Key::Named(Named::ArrowLeft) => {
                let first = anchor.min(head);
                self.page.deselect_blocks();
                self.page.enter_block(first, true, None);
                self.focus()
            }
            Key::Named(Named::ArrowDown) | Key::Named(Named::ArrowRight) => {
                let end = anchor.max(head);
                self.page.deselect_blocks();
                self.page.enter_block(end, false, None);
                self.focus()
            }
            Key::Named(Named::Delete | Named::Backspace) => {
                self.delete_blocks(None);
                self.focus()
            }
            _ => match text.and_then(|t| t.chars().find(|c| !c.is_control())) {
                Some(c) if !(m.control() || m.alt()) => {
                    self.delete_blocks(Some(c));
                    self.focus()
                }
                _ => Task::none(),
            },
        }
    }

    fn indent_selected_items(&mut self, outdent: bool) -> Task<EditorMsg> {
        let Some((anchor, head)) = self.page.selected_blocks() else { return Task::none() };
        let doc = self.page.doc();
        let sel = Sel { anchor: doc.blocks[anchor].range.start, head: doc.blocks[head].range.start };
        if let Some(edited) =
            edit::indent_list_blocks(self.page.text(), doc, anchor.min(head), anchor.max(head), sel, outdent)
        {
            self.page.apply_to_blocks(edited);
        }
        self.focus()
    }

    pub(super) fn on_action(&mut self, action: Action) -> Task<EditorMsg> {
        self.menu = None;
        self.select_all_again = false;
        if let Some(source) = &mut self.source {
            let is_edit = action.is_edit();
            source.perform(action);
            if is_edit {
                let text = source.text();
                let sel = content_sel(source, &text);
                self.page.set_source_text(text, sel);
            }
            return Task::none();
        }
        if matches!(action, Action::Click(_)) {
            self.page.deselect_blocks();
        }
        self.page.perform(action);
        Task::none()
    }

    pub(super) fn on_bind(&mut self, bind: Bind, prefs: &EditorPrefs) -> Task<EditorMsg> {
        self.menu = None;
        self.select_all_again = false;
        if self.source.is_some() {
            return self.source_bind(bind, prefs);
        }
        if matches!(bind, Bind::Tab | Bind::ShiftTab) && self.page.selected_blocks().is_some() {
            return self.indent_selected_items(bind == Bind::ShiftTab);
        }
        let Some(active) = self.page.active() else { return Task::none() };
        let region = active.region.clone();
        let in_table = active.table().is_some();
        if in_table {
            return self.table_bind(bind);
        }
        // The rules work on the source: at the start / end of what a block
        // shows, that is its content's start / end.
        let sel = self.page.rule_sel();
        let sel = if matches!(bind, Bind::Enter | Bind::Delete)
            && sel.is_empty()
            && matches!(active.kind, BlockKind::Heading(_))
            && active.live().is_some_and(|l| !l.display.text.is_empty() && l.sel.head == l.display.text.len())
        {
            // Closing ATX markers and Setext underlines are hidden in the heading.
            Sel::caret(region.end)
        } else {
            sel
        };
        if bind == Bind::Enter && self.page.enter_blank_line(&region, sel) {
            return self.focus();
        }
        let text = self.page.text().to_string();
        let doc = self.page.doc();
        let pending = self.page.pending().is_some();
        match bind {
            Bind::Enter => match edit::nested(&text, doc, region, sel, edit::enter) {
                Some(e) => self.page.apply(e),
                None => self.page.perform(Action::Edit(Edit::Enter)),
            },
            Bind::ShiftEnter => {
                if pending {
                    return Task::none();
                }
                match edit::nested(&text, doc, region, sel, edit::shift_enter) {
                    Some(e) => self.page.apply(e),
                    None => self.page.perform(Action::Edit(Edit::Enter)),
                }
            }
            Bind::Tab | Bind::ShiftTab => {
                let outdent = bind == Bind::ShiftTab;
                if let Some(e) = edit::indent(&text, doc, region, sel, outdent) {
                    self.page.apply(e);
                }
            }
            Bind::Backspace => {
                if pending {
                    if self.page.delete_blank_paragraph(false) {
                        return self.focus();
                    }
                    // An empty new paragraph goes; the cursor to the end of the block before.
                    let before = self.page.neighbor(false);
                    self.page.deactivate();
                    match before {
                        Some(b) => self.page.enter_block(b, false, None),
                        None => self.page.place(Sel::caret(0)),
                    }
                    return self.focus();
                }
                // Where Backspace would leave the block, blank rows above it go one by one first.
                let leaves = |e: &Option<edit::Edited>| e.as_ref().is_none_or(|e| e.sel.head < region.start);
                let code = self.page.active().and_then(|a| a.code());
                // A math block's `$$` stay, like a code block's fences.
                let formula =
                    self.page.math_formula().filter(|f| sel.is_empty() && !(f.start + 1..=f.end).contains(&sel.head));
                if let Some(f) = formula.as_ref().filter(|f| sel.head > f.end) {
                    self.page.place(Sel::caret(f.end));
                } else if let Some(f) = formula {
                    if f.is_empty() {
                        self.page.remove_empty_code();
                    } else if !self.page.delete_blank_row_beside(false)
                        && let Some(e) = edit::backspace_nested(&text, self.page.doc(), region.clone(), region.start)
                    {
                        self.page.apply(e);
                    }
                } else if let Some(code) = code.filter(|c| sel.is_empty() && c.to_body(sel.head) == 0) {
                    // At the start of the code: an empty block goes, else to the block before.
                    if code.text().is_empty() {
                        self.page.remove_empty_code();
                    } else if !self.page.delete_blank_row_beside(false)
                        && let Some(e) = edit::backspace_nested(&text, self.page.doc(), region.clone(), region.start)
                    {
                        self.page.apply(e);
                    }
                } else if !sel.is_empty() {
                    self.page.perform(Action::Edit(Edit::Backspace));
                } else if let Some(e) = prefs.auto_pair.then(|| format::pair_backspace(&text, sel.head)).flatten() {
                    self.page.apply(e);
                } else {
                    let e = edit::backspace_nested(&text, doc, region.clone(), sel.head);
                    let at_start = e.is_some() || self.page.at_edge(false);
                    if at_start && leaves(&e) && self.page.delete_blank_row_beside(false) {
                        return self.focus();
                    }
                    match e {
                        Some(e) => {
                            self.page.apply(e);
                            // Into a math block from below: to the end of its formula.
                            if let Some(f) = self.page.math_formula().filter(|f| self.page.sel().head > f.end) {
                                self.page.place(Sel::caret(f.end));
                            }
                        }
                        None => self.page.perform(Action::Edit(Edit::Backspace)),
                    }
                }
            }
            Bind::Delete => {
                if pending {
                    if self.page.delete_blank_paragraph(true) {
                        return self.focus();
                    }
                    let after = self.page.neighbor(true);
                    self.page.deactivate();
                    if let Some(b) = after {
                        self.page.enter_block(b, true, None);
                    }
                    return self.focus();
                }
                // At the end of a math block's formula, or before it, only blank rows below go.
                if let Some(f) =
                    self.page.math_formula().filter(|f| sel.is_empty() && !(f.start..f.end).contains(&sel.head))
                {
                    if sel.head >= f.end {
                        self.page.delete_blank_row_beside(true);
                    }
                    return self.focus();
                }
                // At the end of the block, blank rows below it go one by one first.
                if self.page.at_edge(true) && self.page.delete_blank_row_beside(true) {
                    return self.focus();
                }
                let doc = self.page.doc();
                let delete = |t: &str, d: &crate::markdown::Document, r, s: Sel| edit::delete(t, d, r, s.head);
                match (sel.is_empty()).then(|| edit::nested(&text, doc, region, sel, delete)).flatten() {
                    Some(e) => self.page.apply(e),
                    None => self.page.perform(Action::Edit(Edit::Delete)),
                }
            }
            Bind::Up | Bind::Down => return self.vertical(bind == Bind::Down, None, prefs),
            Bind::ShiftUp | Bind::ShiftDown => return self.extend_vertically(bind == Bind::ShiftDown),
            Bind::Left | Bind::Right => return self.horizontal(bind == Bind::Right),
            Bind::ShiftLeft | Bind::ShiftRight => {
                self.page.perform(Action::Select(if bind == Bind::ShiftRight { Motion::Right } else { Motion::Left }));
            }
            Bind::Type(c) => {
                let code = self.page.active().is_some_and(|a| a.kind.is_code());
                match prefs.auto_pair.then(|| format::auto_pair(&text, sel, c, code)).flatten() {
                    Some(e) if !pending => self.page.apply_typed(e, c),
                    _ => self.page.perform(Action::Edit(Edit::Insert(c))),
                }
            }
        }
        self.focus()
    }

    /// Up / Down: within the region, or into the block before / after it.
    fn vertical(&mut self, down: bool, x: Option<f32>, prefs: &EditorPrefs) -> Task<EditorMsg> {
        if let Some(start) = self.active_table_start() {
            let task = self.table_bind(if down { Bind::Down } else { Bind::Up });
            if let Some(x) = x
                && self.active_table_start() != Some(start)
            {
                return self.position_vertical(x, down, prefs, None);
            }
            return task;
        }
        let motion = if down { Motion::Down } else { Motion::Up };
        let before = self.page.cursor_token();
        if self.page.pending().is_none() {
            self.page.perform(Action::Move(motion));
        }
        let after = self.page.cursor_token();
        if self.page.pending().is_some() || before == after {
            let column = self.page.column();
            // Below code ending a quote or list item, enter a row in that container first.
            let ends_container = down && self.page.ends_container();
            match self.page.neighbor(down) {
                _ if self.page.enter_blank_paragraph(down, ends_container) => {}
                _ if ends_container => self.page.new_paragraph_after(),
                Some(b) => self.page.enter_block(b, down, Some(column)),
                // Below the last block, when it is code: a new paragraph.
                None if down && self.page.pending().is_none() => {
                    self.page.new_paragraph_after();
                    if self.page.pending().is_none() {
                        return self.focus();
                    }
                }
                None => return self.focus(),
            }
            if let Some(x) = x {
                return self.position_vertical(x, down, prefs, None);
            }
        }
        self.focus()
    }

    /// After activating the destination, wait for its layout before setting the caret.
    fn position_vertical(
        &mut self,
        x: f32,
        down: bool,
        prefs: &EditorPrefs,
        table_offset: Option<f32>,
    ) -> Task<EditorMsg> {
        let Some(active) = self.page.active() else { return self.focus() };
        let padding = if active.code().is_some() {
            // The code box puts its padding outside the text editor.
            Some(0.0)
        } else {
            active.content().map(|_| super::view::region_text_style(&active.kind, prefs.zoom).2)
        };
        self.vertical_request = self.vertical_request.wrapping_add(1);
        let request = self.vertical_request;
        let entry = VerticalEntry { request, x, down, table_offset };
        let hit = if let Some(table) = active.table().filter(|_| table_offset.is_none()) {
            let row = if down { 0 } else { table.table.rows.len() - 1 };
            let cells = (0..table.table.columns()).map(|column| self.table_cell_id(row, column)).collect();
            let saved = self.table_x.filter(|t| t.0 == active.region.start).map_or(0.0, |t| t.1);
            live_text::hit_table_row(self.id("table-scroll"), cells, row, x, saved)
        } else {
            live_text::hit_vertical_edge(self.id("active"), entry, padding)
        };
        self.vertical_entry = Some(entry);
        self.page.hide_inline_for_navigation();
        let revision = self.page.revision();
        let fallback = self.page.sel();
        let hit = hit.map(move |hit| EditorMsg::VerticalHit { request, revision, fallback, hit });
        // Keep the IME active while live text is being laid out. Source text
        // editors show their caret as soon as they get focus, after the hit.
        if padding.is_none() { Task::batch([self.focus(), hit]) } else { hit }
    }

    /// Shift+Up / Shift+Down: selects within the region, then whole blocks.
    fn extend_vertically(&mut self, down: bool) -> Task<EditorMsg> {
        let motion = if down { Motion::Down } else { Motion::Up };
        let before = self.page.cursor_token();
        if self.page.pending().is_none() {
            self.page.perform(Action::Select(motion));
        }
        let after = self.page.cursor_token();
        if self.page.pending().is_some() || before == after {
            let anchor = self.page.active_block().or_else(|| self.page.neighbor(down));
            if let Some(anchor) = anchor {
                let head = self.page.neighbor(down).unwrap_or(anchor);
                self.page.select_blocks(anchor, head);
            }
        }
        Task::none()
    }

    /// Left at the start / Right at the end of the region move into the block before / after.
    fn horizontal(&mut self, right: bool) -> Task<EditorMsg> {
        if self.page.active().is_none() {
            return Task::none();
        }
        if self.page.at_edge(right) || self.page.pending().is_some() {
            match self.page.neighbor(right) {
                _ if self.page.enter_blank_paragraph(right, false) => {}
                Some(b) => self.page.enter_block(b, right, None),
                None if right && self.page.pending().is_none() => self.page.new_paragraph_after(),
                None => {}
            }
        } else {
            self.page.perform(Action::Move(if right { Motion::Right } else { Motion::Left }));
        }
        self.focus()
    }

    /// A message of the widget editing the active block in its rendered form.
    pub(super) fn live_message(&mut self, msg: LiveMsg, prefs: &EditorPrefs) -> Task<EditorMsg> {
        self.menu = None;
        self.select_all_again = false;
        let page = &mut self.page;
        match msg {
            LiveMsg::Click { at, extend } => page.live_move_to(at, extend),
            LiveMsg::Drag(at) => page.live_move_to(at, true),
            LiveMsg::MoveTo { at, select } | LiveMsg::LineEnd { at, select, .. } => {
                if !select && let Some(range) = page.cell_range_mut() {
                    *range = None;
                }
                page.live_move_to(at, select);
            }
            LiveMsg::VerticalEdge { down, x } => return self.vertical(down, Some(x), prefs),
            LiveMsg::SelectWord(at) => page.live_select_word(at),
            LiveMsg::SelectAll => page.live_select_shown(None),
            LiveMsg::Motion { motion, select } => {
                page.perform(if select { Action::Select(motion) } else { Action::Move(motion) })
            }
            LiveMsg::Insert(text) => {
                let mut chars = text.chars();
                let typed = chars.next().filter(|_| chars.next().is_none());
                page.live_insert(&text, typed);
            }
        }
        // An edit can put the block elsewhere among the widgets (a new
        // paragraph getting its text): the focus follows it.
        self.focus()
    }

    pub(super) fn vertical_hit(
        &mut self,
        request: u64,
        revision: u64,
        fallback: Sel,
        hit: Option<VerticalHit>,
        prefs: &EditorPrefs,
    ) -> Task<EditorMsg> {
        let Some(entry) = self.vertical_entry.filter(|entry| entry.request == request) else { return Task::none() };
        self.vertical_entry = None;
        if self.page.revision() != revision
            || self.page.sel() != fallback
            || self.source.is_some()
            || !self.dialogs.is_empty()
        {
            self.page.refresh_live();
            return Task::none();
        }
        match hit {
            Some(VerticalHit::Live(at)) => self.page.live_move_to(at, false),
            Some(VerticalHit::Source(point)) => self.page.perform(Action::Click(point)),
            Some(VerticalHit::TableCell { row, column, offset }) => {
                self.page.go_to_cell_at((row, column), !entry.down);
                return self.position_vertical(entry.x + offset, entry.down, prefs, Some(offset));
            }
            None => self.page.refresh_live(),
        }
        self.focus()
    }
}

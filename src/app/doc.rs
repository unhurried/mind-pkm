//! An open map with its view state: the selection, the filter, the layout and
//! the undo history, and the edits that only concern the map.
//!
//! The map and its state change only through `Doc`: every edit is recorded
//! for undo (`change`, `try_change`, `change_recorded_if`...), and the few
//! changes that are not say why (`unfold_to_navigate`, `reveal`,
//! `apply_refresh`, `set_new_node_text`).
//!
//! `change` records an edit for undo, `try_change` one that may fail
//! (recorded only if it succeeds), `change_recorded_if` and
//! `change_or_revert` one that may change nothing. Recording also marks the
//! map as edited, which schedules the periodic refresh, and keeps the
//! selection for Undo.
//!
//! The refresh applies its changes through `apply_refresh` to every map of
//! the undo and redo history too, so Undo takes back only the user's changes.
//! A step that also changed pages (`change_with_pages`) holds the `PageEdit`s
//! to make when it is gone to: `App::undo_or_redo` makes them and puts the
//! inverse of those that succeeded into the opposite step. A refresh computed
//! before such a change is outdated (`page_edits`) and is computed again.
//!
//! Undo entries carry a serial number (`new_child` and `new_sibling` return
//! it), by which `cancel_new_node` takes back a specific one. A selected node
//! that is gone hands the selection to its nearest neighbour (`relayout`), so
//! nothing needs to fall back to the root.

use super::layout::{self, MapLayout};
use super::view;
use crate::mindmap::{FileVersion, MindMap, NodeId};
use crate::pkm::closed::{self, Closed, PageStates};
use crate::pkm::steps::PageEdit;
use crate::pkm::{self, commands, filter::Filter};
use iced::{Rectangle, Size};
use std::borrow::Cow;
use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant};

const UNDO_LIMIT: usize = 100;

pub struct Doc {
    /// Distinguishes this document from a later one in background results.
    generation: u64,
    map: MindMap,
    /// The selected nodes, in the order they were selected.
    selection: Vec<NodeId>,
    /// The node single-node commands act on; always among the selection.
    focus: NodeId,
    filter: Filter,
    layout: MapLayout,
    /// What changed since last saved.
    unsaved: Unsaved,
    /// The map's file as last read or written, or as the user chose to
    /// overwrite it; None when it isn't known.
    file: Option<FileVersion>,
    /// When the last Next Steps / search index refresh started, and whether
    /// the map has been edited since.
    last_refresh: Instant,
    edited_since_refresh: bool,
    undo: VecDeque<Checkpoint>,
    redo: Vec<Selected>,
    /// The serial number of the last checkpoint.
    serial: u64,
    /// The map as last laid out: where a selected node that is gone was.
    shown: MindMap,
    /// What the layout was computed from.
    laid_out: Option<LayoutInputs>,
    /// The nodes the filter shows, for a version of the map and the filter.
    visible: Option<(u64, Filter, bool, u64, HashSet<NodeId>)>,
    /// What the pages say about being over, and how many times that changed.
    states: PageStates,
    states_version: u64,
    /// Show Archived & Done.
    show_closed: bool,
    /// The nodes that are over, as of the last layout.
    over: HashSet<NodeId>,
    /// The anchor of the last Shift+click range, with the selection it made:
    /// the next Shift+click starts from it while the selection is unchanged.
    range: Option<(NodeId, Vec<NodeId>)>,
}

/// What a map has that its file has not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Unsaved {
    Nothing,
    /// Only what the Next Steps refresh changed, which can be made again.
    Refresh,
    /// Edits of the user.
    Edits,
}

/// What a layout depends on: the map (its version), the filter, the margin,
/// the zoom and the text being edited.
#[derive(Debug, PartialEq)]
struct LayoutInputs {
    map: u64,
    filter: Filter,
    show_closed: bool,
    states: u64,
    margin: Size,
    zoom: f32,
    draft: Option<Draft>,
}

/// The text typed so far into a node being edited: the node is laid out with
/// it, and shown even if the filter hides it.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub id: NodeId,
    pub text: String,
}

/// The map as it was before a change, with the serial number identifying it
/// and the unsaved / edited marks it had.
struct Checkpoint {
    serial: u64,
    state: Selected,
    unsaved: Unsaved,
    edited: bool,
}

/// A map with the selection it had.
struct Selected {
    map: MindMap,
    selection: Vec<NodeId>,
    focus: NodeId,
    /// What is to be changed in pages when going to it.
    pages: Vec<PageEdit>,
}

/// The changes of pages that take `made` back.
fn inverses(made: &[PageEdit]) -> Vec<PageEdit> {
    made.iter().rev().map(PageEdit::inverse).collect()
}

impl Doc {
    pub(super) fn new(map: MindMap, generation: u64) -> Self {
        let root = map.root();
        Doc {
            generation,
            shown: map.clone(),
            map,
            selection: vec![root],
            focus: root,
            filter: Filter::HideArchive,
            layout: MapLayout::default(),
            unsaved: Unsaved::Nothing,
            file: None,
            last_refresh: Instant::now(),
            edited_since_refresh: false,
            undo: VecDeque::new(),
            redo: Vec::new(),
            serial: 0,
            laid_out: None,
            visible: None,
            states: PageStates::new(),
            states_version: 0,
            show_closed: false,
            over: HashSet::new(),
            range: None,
        }
    }

    // --- State ---

    /// Distinguishes this document from a later one in background results.
    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    pub(super) fn map(&self) -> &MindMap {
        &self.map
    }

    /// The selected nodes, in the order they were selected.
    pub(super) fn selection(&self) -> &[NodeId] {
        &self.selection
    }

    /// The node single-node commands act on; always among the selection.
    pub(super) fn focus(&self) -> NodeId {
        self.focus
    }

    pub(super) fn filter(&self) -> &Filter {
        &self.filter
    }

    pub(super) fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
    }

    /// What the status bar says the filter does.
    pub(super) fn filter_label(&self) -> String {
        match self.filter {
            Filter::HideArchive if self.show_closed => "hide ToDo".into(),
            _ => self.filter.label(),
        }
    }

    pub(super) fn shows_closed(&self) -> bool {
        self.show_closed
    }

    pub(super) fn set_show_closed(&mut self, show: bool) {
        self.show_closed = show;
    }

    /// Takes what was read of the pages.
    pub(super) fn set_states(&mut self, states: PageStates) {
        if self.states != states {
            self.states = states;
            self.states_version += 1;
        }
    }

    /// Whether the node is over, itself or with one above it.
    pub(super) fn is_over(&self, id: NodeId) -> bool {
        self.over.contains(&id)
    }

    /// Why the node itself is over, for its mark.
    pub(super) fn mark(&self, id: NodeId) -> Option<Closed> {
        self.over.contains(&id).then(|| closed::closed(&self.map, id, &self.states)).flatten()
    }

    /// Whether the filter shows all of these nodes.
    pub(super) fn shows(&self, nodes: &[NodeId]) -> bool {
        let over = if self.show_closed { HashSet::new() } else { closed::hidden(&self.map, &self.states) };
        let visible = self.filter.visible_without(&self.map, &over);
        nodes.iter().all(|n| visible.contains(n))
    }

    pub(super) fn layout(&self) -> &MapLayout {
        &self.layout
    }

    /// Changed since last saved.
    pub(super) fn dirty(&self) -> bool {
        self.unsaved != Unsaved::Nothing
    }

    /// Whether there are unsaved edits of the user: not only changes of the
    /// Next Steps refresh.
    pub(super) fn has_unsaved_edits(&self) -> bool {
        self.unsaved == Unsaved::Edits
    }

    // --- The file ---

    /// Takes `file` as the version of the map's file that is known, and may
    /// be overwritten.
    pub(super) fn set_file_version(&mut self, file: Option<FileVersion>) {
        self.file = file;
    }

    pub(super) fn file_version(&self) -> Option<FileVersion> {
        self.file
    }

    /// The version of the map's file if another application changed it.
    pub(super) fn file_changed(&mut self) -> Option<FileVersion> {
        self.file.as_mut()?.changed(self.map.path()?)
    }

    /// Reads the map's file again, losing what is unsaved. The nodes keep
    /// their ids, so the selection stays, and the folding stays as it is
    /// shown. The undo history ends: its steps would bring back the map
    /// without what the other application changed.
    pub(super) fn reload(&mut self) -> Result<(), String> {
        let path = self.map.path().ok_or("the map has no file")?;
        let (map, file) = MindMap::load_version(path)?;
        let mut map = map.renumbered_like(&self.map);
        for id in map.preorder(map.root()) {
            if self.map.exists(id) {
                map.set_folded(id, self.map.is_folded(id));
            }
        }
        self.map = map;
        self.file = Some(file);
        self.forget_undo();
        self.unsaved = Unsaved::Nothing;
        // The pages may have changed with the map.
        self.edited_since_refresh = true;
        Ok(())
    }

    /// The map is a recovery copy: its edits are unsaved.
    pub(super) fn mark_restored(&mut self) {
        self.unsaved = Unsaved::Edits;
        self.edited_since_refresh = true;
    }

    /// Whether the map has been edited since the last Next Steps / search
    /// index refresh started.
    #[cfg(test)]
    pub(super) fn edited_since_refresh(&self) -> bool {
        self.edited_since_refresh
    }

    /// Whether a refresh is due: the map has been edited since the last one,
    /// which started at least `interval` ago.
    pub(super) fn refresh_due(&self, interval: Duration) -> bool {
        self.edited_since_refresh && self.last_refresh.elapsed() >= interval
    }

    /// A Next Steps / search index refresh starts.
    pub(super) fn refresh_started(&mut self) {
        self.last_refresh = Instant::now();
        self.edited_since_refresh = false;
    }

    /// Saves the map to `path`; it has no unsaved changes then.
    pub(super) fn save(&mut self, path: &Path) -> Result<(), String> {
        let path_changed = self.map.path() != Some(path);
        self.file = Some(self.map.save(path)?);
        if path_changed {
            // A background refresh can resolve links in these maps before
            // Undo or Redo restores them.
            let undo_maps = self.undo.iter_mut().map(|checkpoint| &mut checkpoint.state.map);
            let redo_maps = self.redo.iter_mut().map(|state| &mut state.map);
            for map in undo_maps.chain(redo_maps) {
                map.set_path(path);
            }
        }
        self.unsaved = Unsaved::Nothing;
        Ok(())
    }

    // --- Undo ---

    /// Records the current map for undo; call before every change. Returns the
    /// checkpoint's serial number.
    fn checkpoint(&mut self) -> u64 {
        self.record(self.map.clone())
    }

    /// Records `before` as the map preceding a change just made (with the
    /// selection, which the change hasn't touched yet). Returns the
    /// checkpoint's serial number.
    fn record(&mut self, before: MindMap) -> u64 {
        self.push_undo(before);
        self.redo.clear();
        self.unsaved = Unsaved::Edits;
        self.edited_since_refresh = true;
        self.serial
    }

    fn push_undo(&mut self, map: MindMap) {
        self.serial += 1;
        let state = Selected { map, selection: self.selection.clone(), focus: self.focus, pages: Vec::new() };
        let checkpoint =
            Checkpoint { serial: self.serial, state, unsaved: self.unsaved, edited: self.edited_since_refresh };
        self.undo.push_back(checkpoint);
        if self.undo.len() > UNDO_LIMIT {
            self.undo.pop_front();
        }
    }

    /// Makes `state` current, returning the current map with its selection.
    /// The map is unsaved then, unless it is the same.
    fn restore(&mut self, state: Selected) -> Selected {
        if state.map.version() != self.map.version() {
            self.unsaved = Unsaved::Edits;
        }
        let map = self.replace_map(state.map);
        let selection = std::mem::replace(&mut self.selection, state.selection);
        let focus = std::mem::replace(&mut self.focus, state.focus);
        Selected { map, selection, focus, pages: Vec::new() }
    }

    /// Makes `map` (an earlier or later copy) the current map and returns the
    /// replaced one. Nodes created from now on get ids no node of the replaced
    /// map had, so a node id held from before never names another node.
    fn replace_map(&mut self, map: MindMap) -> MindMap {
        let bound = self.map.id_bound();
        let replaced = std::mem::replace(&mut self.map, map);
        self.map.reserve_ids(bound);
        replaced
    }

    /// Makes a change, recorded for undo.
    pub(super) fn change<T>(&mut self, change: impl FnOnce(&mut MindMap) -> T) -> T {
        self.checkpoint();
        change(&mut self.map)
    }

    /// Makes a change of the map that goes with changes just made in pages, as
    /// one undo step. The map is unsaved only if the change did something.
    pub(super) fn change_with_pages<T>(&mut self, made: Vec<PageEdit>, change: impl FnOnce(&mut MindMap) -> T) -> T {
        let (unsaved, version) = (self.unsaved, self.map.version());
        self.checkpoint();
        if let Some(step) = self.undo.back_mut() {
            step.state.pages = inverses(&made);
        }
        let result = change(&mut self.map);
        self.unsaved = if self.map.version() == version { unsaved } else { Unsaved::Edits };
        result
    }

    /// Makes a change, recorded for undo only when `recorded` says so (given
    /// the map before it, the map after it and the change's result): a change
    /// not recorded stays as it is.
    pub(super) fn change_recorded_if<T>(
        &mut self,
        change: impl FnOnce(&mut MindMap) -> T,
        recorded: impl FnOnce(&MindMap, &MindMap, &T) -> bool,
    ) -> T {
        let before = self.map.clone();
        let result = change(&mut self.map);
        if recorded(&before, &self.map, &result) {
            self.record(before);
        }
        result
    }

    /// Makes a change, recorded for undo when `kept` says so (given the map
    /// after it); else the map is put back as it was.
    pub(super) fn change_or_revert(&mut self, change: impl FnOnce(&mut MindMap), kept: impl FnOnce(&MindMap) -> bool) {
        let before = self.map.clone();
        change(&mut self.map);
        if kept(&self.map) {
            self.record(before);
        } else {
            self.map = before;
        }
    }

    /// Makes a change that may fail; only a successful one is recorded for undo.
    pub(super) fn try_change<T, E>(&mut self, change: impl FnOnce(&mut MindMap) -> Result<T, E>) -> Result<T, E> {
        let before = self.map.clone();
        let result = change(&mut self.map);
        if result.is_ok() {
            self.record(before);
        }
        result
    }

    /// Drops the undo and redo steps: after a change that also moved files,
    /// which undoing can't take back, so no step may bring back a map that
    /// names the files as they were.
    pub(super) fn forget_undo(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// Applies the changes of a background refresh (`apply` tells whether it
    /// made any). It is no undo step of its own: it is applied to the maps
    /// undo and redo go back to as well, so that undoing takes back the
    /// user's own changes and keeps the refresh. Unlike an edit, it doesn't
    /// call for another refresh.
    pub(super) fn apply_refresh(&mut self, mut apply: impl FnMut(&mut MindMap) -> bool) {
        if !apply(&mut self.map) {
            return;
        }
        self.unsaved = self.unsaved.max(Unsaved::Refresh);
        // Nodes the refresh creates in one map get ids no other map has.
        let mut bound = self.map.id_bound();
        let maps = self.undo.iter_mut().map(|c| {
            c.unsaved = c.unsaved.max(Unsaved::Refresh);
            &mut c.state.map
        });
        for map in maps.chain(self.redo.iter_mut().map(|r| &mut r.map)) {
            map.reserve_ids(bound);
            apply(map);
            bound = bound.max(map.id_bound());
        }
        self.map.reserve_ids(bound);
    }

    /// Takes back the creation of `node`, recorded by the checkpoint `serial`
    /// (a new node whose text dialog was cancelled). Changes recorded since
    /// (a background refresh) are kept; the node is deleted from them instead,
    /// so that no undo step brings it back. The nodes selected before the new
    /// node was created are selected again (those still there; else its parent).
    pub(super) fn cancel_new_node(&mut self, node: NodeId, serial: u64) {
        let parent = self.map.exists(node).then(|| self.map.parent(node)).flatten();
        match self.undo.iter().position(|c| c.serial == serial) {
            // Nothing happened since: back to the map before the node, parent's
            // fold, selection and unsaved mark included.
            Some(i) if i + 1 == self.undo.len() => {
                if let Some(before) = self.undo.pop_back() {
                    self.restore(before.state);
                    self.unsaved = before.unsaved;
                    self.edited_since_refresh = before.edited;
                }
            }
            Some(i) => {
                let before = self.undo.remove(i).map(|c| c.state);
                for c in self.undo.range_mut(i..) {
                    c.state.map.delete(node);
                }
                for r in &mut self.redo {
                    r.map.delete(node);
                }
                self.map.delete(node);
                match before {
                    Some(b) => self.select_again(b.selection, b.focus, parent),
                    None => self.select_again(Vec::new(), node, parent),
                }
            }
            None => {
                self.map.delete(node);
                self.select_again(Vec::new(), node, parent);
            }
        }
    }

    /// Selects `selection` again with its `focus`, leaving out the nodes that
    /// are gone; when none is left, `fallback` (if it is still there).
    fn select_again(&mut self, selection: Vec<NodeId>, focus: NodeId, fallback: Option<NodeId>) {
        let mut kept: Vec<NodeId> = selection.into_iter().filter(|&n| self.map.exists(n)).collect();
        if kept.is_empty() {
            kept.extend(fallback.filter(|&p| self.map.exists(p)));
        }
        let Some(&last) = kept.last() else { return };
        self.focus = if kept.contains(&focus) { focus } else { last };
        self.selection = kept;
    }

    /// What the next undo is to change in pages, before `undo_with`.
    pub(super) fn undo_pages(&self) -> Vec<PageEdit> {
        self.undo.back().map_or_else(Vec::new, |c| c.state.pages.clone())
    }

    /// What the next redo is to change in pages, before `redo_with`.
    pub(super) fn redo_pages(&self) -> Vec<PageEdit> {
        self.redo.last().map_or_else(Vec::new, |r| r.pages.clone())
    }

    /// Goes back to the map before the last change, with the selection it
    /// had; `made` is what was changed in pages for it.
    pub(super) fn undo_with(&mut self, made: Vec<PageEdit>) {
        if let Some(prev) = self.undo.pop_back() {
            let current = self.restore(prev.state);
            self.redo.push(Selected { pages: inverses(&made), ..current });
        }
    }

    /// Goes forward to the map after the change undone last, with the
    /// selection it had; `made` is what was changed in pages for it.
    pub(super) fn redo_with(&mut self, made: Vec<PageEdit>) {
        if let Some(next) = self.redo.pop() {
            let unsaved = self.unsaved;
            let state = Selected { pages: inverses(&made), ..self.restore(next) };
            self.serial += 1;
            self.undo.push_back(Checkpoint { serial: self.serial, state, unsaved, edited: true });
            if self.undo.len() > UNDO_LIMIT {
                self.undo.pop_front();
            }
        }
    }

    #[cfg(test)]
    pub(super) fn undo(&mut self) {
        self.undo_with(Vec::new());
    }

    #[cfg(test)]
    pub(super) fn redo(&mut self) {
        self.redo_with(Vec::new());
    }

    // --- Selection ---

    /// Selects just these nodes, focusing the last one; an empty list changes nothing.
    pub(super) fn select(&mut self, nodes: Vec<NodeId>) {
        if let Some(&last) = nodes.last() {
            self.focus = last;
            self.selection = nodes;
        }
    }

    /// Adds the node to the selection and focuses it (Shift).
    pub(super) fn extend_selection(&mut self, id: NodeId) {
        if !self.selection.contains(&id) {
            self.selection.push(id);
        }
        self.focus = id;
    }

    /// Selects the nodes from the anchor to `id`, both included, and focuses
    /// `id` (Shift+click): the siblings between them if they are siblings,
    /// else the shown nodes between them in document order. The anchor is the
    /// one of the last range while the selection is still that range, else
    /// the focused node.
    pub(super) fn select_range(&mut self, id: NodeId) {
        let (map, layout) = (&self.map, &self.layout);
        let usable = |n: NodeId| map.exists(n) && layout.contains(n);
        let anchor = match &self.range {
            Some((a, range)) if *range == self.selection && usable(*a) => *a,
            _ => self.focus,
        };
        if !usable(anchor) || !usable(id) {
            self.extend_selection(id);
            return;
        }
        let parent = map.parent(anchor);
        let order = match parent {
            Some(p) if parent == map.parent(id) => map.children(p),
            _ => map.preorder(map.root()),
        };
        let order: Vec<NodeId> = order.into_iter().filter(|&n| layout.contains(n)).collect();
        let (Some(from), Some(to)) = (order.iter().position(|&n| n == anchor), order.iter().position(|&n| n == id))
        else {
            self.extend_selection(id);
            return;
        };
        let mut nodes: Vec<NodeId> = order[from.min(to)..=from.max(to)].to_vec();
        if to < from {
            // The clicked node last, so that it is the focused one.
            nodes.reverse();
        }
        self.select(nodes);
        self.range = Some((anchor, self.selection.clone()));
    }

    /// Adds the node to the selection, or takes it out unless it is the only
    /// selected node (Ctrl).
    pub(super) fn toggle_selected(&mut self, id: NodeId) {
        if let Some(pos) = self.selection.iter().position(|&n| n == id) {
            if self.selection.len() > 1 {
                self.selection.remove(pos);
                self.focus = *self.selection.last().unwrap();
            }
        } else {
            self.selection.push(id);
            self.focus = id;
        }
    }

    /// The selection in document order, without nodes under another selected node.
    pub(super) fn sorted_selection(&self) -> Vec<NodeId> {
        pkm::sorted_selection(&self.map, &self.selection)
    }

    /// Drops deleted nodes from the selection. When none is left, the node
    /// nearest to where the focused one was is selected: its next sibling
    /// still there, else its previous one, else its nearest ancestor.
    fn fix_selection(&mut self) {
        let map = &self.map;
        self.selection.retain(|&n| map.exists(n));
        if !map.exists(self.focus) {
            self.focus = match self.selection.last() {
                Some(&n) => n,
                None => self.near(self.focus),
            };
        }
        if self.selection.is_empty() {
            self.selection = vec![self.focus];
        }
    }

    /// The node of the map nearest to where `gone` was in the map last laid
    /// out: a sibling still there, else the parent, else the same for the
    /// parent.
    fn near(&self, gone: NodeId) -> NodeId {
        let (map, shown) = (&self.map, &self.shown);
        let mut n = gone;
        while shown.exists(n) {
            let Some(parent) = shown.parent(n) else { break };
            let sibs = shown.children(parent);
            let pos = sibs.iter().position(|&s| s == n).unwrap_or(0);
            let sibling = sibs[pos + 1..].iter().chain(sibs[..pos].iter().rev()).find(|&&s| map.exists(s));
            if let Some(&s) = sibling {
                return s;
            }
            if map.exists(parent) {
                return parent;
            }
            n = parent;
        }
        map.root()
    }

    /// Hands the selection of a node the layout leaves out (hidden by the
    /// filter or a fold) to its nearest shown ancestor.
    fn select_shown(&mut self) {
        let (map, layout) = (&self.map, &self.layout);
        let shown = |n: NodeId| std::iter::once(n).chain(map.ancestors(n)).find(|&a| layout.contains(a));
        let shown = |n: NodeId| shown(n).unwrap_or(map.root());
        let mut selection: Vec<NodeId> = self.selection.iter().map(|&n| shown(n)).collect();
        selection.dedup();
        self.focus = shown(self.focus);
        if !selection.contains(&self.focus) {
            selection.push(self.focus);
        }
        self.selection = selection;
    }

    // --- Layout ---

    /// Lays out the shown part of the map at the zoom, with `margin` around
    /// it, unless nothing the layout depends on changed since the last time
    /// (the map, the filter, the margin, the zoom); text sizes are measured
    /// once and kept in `measure_cache`, at 100% (`view::text_at_zoom`).
    /// What the filter shows is kept for the map's version, and when the map
    /// and the zoom are the same as last time (only the text being edited,
    /// the filter or the margin changed), the nodes' sizes are those they
    /// were laid out with but for the node being edited.
    /// Either way the selection is kept to existing, shown nodes. Returns
    /// whether the map was laid out anew.
    pub(super) fn relayout(
        &mut self,
        margin: Size,
        zoom: f32,
        measure_cache: &mut view::MeasureCache,
        draft: Option<Draft>,
    ) -> bool {
        self.fix_selection();
        let inputs = LayoutInputs {
            map: self.map.version(),
            filter: self.filter.clone(),
            show_closed: self.show_closed,
            states: self.states_version,
            margin,
            zoom,
            draft,
        };
        let anew = self.laid_out.as_ref() != Some(&inputs);
        if anew {
            self.shown = self.map.clone();
            let same = |(v, f, show, states, _): &(u64, Filter, bool, u64, HashSet<NodeId>)| {
                *v == inputs.map && *f == inputs.filter && *show == inputs.show_closed && *states == inputs.states
            };
            if !self.visible.as_ref().is_some_and(same) {
                self.over = closed::hidden(&self.map, &self.states);
                let none = HashSet::new();
                let left_out = if self.show_closed { &none } else { &self.over };
                let visible = self.filter.visible_without(&self.map, left_out);
                self.visible = Some((inputs.map, inputs.filter.clone(), inputs.show_closed, inputs.states, visible));
            }
            let map = &self.map;
            let (over, states) = (&self.over, &self.states);
            let mut visible = Cow::Borrowed(&self.visible.as_ref().expect("just made").4);
            let draft = inputs.draft.as_ref().filter(|d| map.exists(d.id));
            if let Some(d) = draft {
                // The node being edited is shown, under its ancestors.
                for n in std::iter::once(d.id).chain(map.ancestors(d.id)) {
                    if !visible.contains(&n) {
                        visible.to_mut().insert(n);
                    }
                }
            }
            // The sizes the last layout gave, if they still hold.
            let previous =
                self.laid_out.as_ref().filter(|p| p.map == inputs.map && p.states == inputs.states && p.zoom == zoom);
            let edited = [previous.and_then(|p| p.draft.as_ref()).map(|d| d.id), draft.map(|d| d.id)];
            let last = &self.layout;
            let layout = layout::layout(map, &visible, margin, zoom, &mut |id| {
                let kept = previous.filter(|_| !edited.contains(&Some(id))).and_then(|_| last.get(id));
                match kept {
                    Some(b) => b.rect.size(),
                    None => {
                        let mark = over.contains(&id).then(|| closed::closed(map, id, states)).flatten();
                        view::node_size(measure_cache, map, id, zoom, draft, mark)
                    }
                }
            });
            self.layout = layout;
            self.laid_out = Some(inputs);
        }
        self.select_shown();
        anew
    }

    pub(super) fn focus_rect(&self) -> Option<Rectangle> {
        self.layout.get(self.focus).map(|b| b.rect)
    }

    // --- Edits ---

    /// Creates an empty child of the focused node and selects it. Returns the
    /// node and the serial number of the checkpoint before it.
    pub(super) fn new_child(&mut self) -> (NodeId, u64) {
        let serial = self.checkpoint();
        self.map.set_folded(self.focus, false);
        let n = self.map.create_child(self.focus, None);
        self.select(vec![n]);
        (n, serial)
    }

    /// Creates an empty node after the focused one (a child, for the root) and
    /// selects it. Returns the node and the serial number of the checkpoint before it.
    pub(super) fn new_sibling(&mut self) -> (NodeId, u64) {
        let serial = self.checkpoint();
        let focus = self.focus;
        let n = match self.map.parent(focus) {
            Some(p) => {
                let index = self.map.index_in_parent(focus).map(|i| i + 1);
                self.map.create_child(p, index)
            }
            None => self.map.create_child(focus, None),
        };
        self.select(vec![n]);
        (n, serial)
    }

    /// Moves each selected sibling block one place, keeping its order.
    pub(super) fn move_focus(&mut self, up: bool) {
        let nodes = self.sorted_selection();
        let selected: HashSet<_> = nodes.iter().copied().collect();
        let old: Vec<_> = nodes.iter().map(|&n| (self.map.parent(n), self.map.index_in_parent(n))).collect();
        self.change_or_revert(
            |map| {
                let order: Box<dyn Iterator<Item = &NodeId>> =
                    if up { Box::new(nodes.iter()) } else { Box::new(nodes.iter().rev()) };
                for &n in order {
                    let Some(parent) = map.parent(n) else { continue };
                    let i = map.index_in_parent(n).unwrap();
                    let next = if up { i.checked_sub(1) } else { Some(i + 1) };
                    if let Some(j) =
                        next.filter(|&j| map.children(parent).get(j).is_some_and(|s| !selected.contains(s)))
                    {
                        map.move_node(n, parent, Some(j));
                    }
                }
            },
            |map| nodes.iter().map(|&n| (map.parent(n), map.index_in_parent(n))).ne(old),
        );
    }

    /// Makes each selected sibling block children of its previous sibling.
    pub(super) fn indent_focus(&mut self) {
        let nodes = self.sorted_selection();
        let selected: HashSet<_> = nodes.iter().copied().collect();
        let moves: Vec<_> = nodes
            .iter()
            .filter_map(|&n| {
                let parent = self.map.parent(n)?;
                let siblings = self.map.children(parent);
                let mut i = self.map.index_in_parent(n)?;
                while i > 0 && selected.contains(&siblings[i - 1]) {
                    i -= 1;
                }
                i.checked_sub(1).map(|i| (n, siblings[i]))
            })
            .collect();
        if moves.is_empty() {
            return;
        }
        self.checkpoint();
        for (n, target) in moves {
            self.map.set_folded(target, false);
            self.map.move_node(n, target, None);
        }
    }

    /// Makes selected nodes siblings immediately after their respective parents.
    pub(super) fn outdent_focus(&mut self) {
        let moves: Vec<_> = self
            .sorted_selection()
            .into_iter()
            .rev()
            .filter_map(|n| {
                let parent = self.map.parent(n)?;
                let grandparent = self.map.parent(parent)?;
                Some((n, parent, grandparent))
            })
            .collect();
        if moves.is_empty() {
            return;
        }
        self.checkpoint();
        for (n, parent, grandparent) in moves {
            let index = self.map.index_in_parent(parent).unwrap() + 1;
            self.map.move_node(n, grandparent, Some(index));
        }
    }

    /// Folds the selected nodes with children, or unfolds them all when the
    /// first one is folded.
    pub(super) fn toggle_fold_selected(&mut self) {
        let targets: Vec<NodeId> = self.sorted_selection().into_iter().filter(|&n| self.map.has_children(n)).collect();
        let Some(&first) = targets.first() else { return };
        self.checkpoint();
        let fold = !self.map.is_folded(first);
        for n in targets {
            self.map.set_folded(n, fold);
        }
    }

    pub(super) fn toggle_folded(&mut self, id: NodeId) {
        let folded = self.map.is_folded(id);
        self.checkpoint();
        self.map.set_folded(id, !folded);
    }

    /// Fold One Level (F3) or Unfold One Level (F4) on every selected node.
    pub(super) fn fold_one_level(&mut self, fold: bool) {
        let selection = self.sorted_selection();
        let fold_one_level = if fold { commands::fold_one_level } else { commands::unfold_one_level };
        self.checkpoint();
        for n in selection {
            fold_one_level(&mut self.map, n);
        }
    }

    /// Names a node just created (`new_child`, `new_sibling`): part of the
    /// undo step of its creation.
    pub(super) fn set_new_node_text(&mut self, id: NodeId, text: &str) {
        self.map.set_text(id, text);
    }

    /// Unfolds a node the user goes into (Right on a folded node). Going
    /// there is no edit: no undo step, nothing marked as changed.
    pub(super) fn unfold_to_navigate(&mut self, id: NodeId) {
        self.map.set_folded(id, false);
    }

    /// Makes `id`, one of the selected nodes, the one single-node commands act on.
    pub(super) fn set_focus(&mut self, id: NodeId) {
        if self.selection.contains(&id) {
            self.focus = id;
        }
    }

    /// Unfolds the way to the node and selects it. Like going into a folded
    /// node, this is no edit: no undo step, nothing marked as changed.
    pub(super) fn reveal(&mut self, id: NodeId) {
        self.map.unfold_ancestors(id);
        self.select(vec![id]);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn selected_sibling_blocks_move_and_undo_together() {
        let mut doc = doc();
        let root = doc.map.root();
        let nodes: Vec<_> = ["a", "b", "c", "d", "e"].iter().map(|s| doc.map.add_child(root, s)).collect();
        let [a, b, c, d, e] = nodes[..] else { unreachable!() };
        doc.select(vec![b, c]);
        doc.move_focus(false);
        assert_eq!(doc.map.children(root), vec![a, d, b, c, e]);
        assert_eq!(doc.selection(), &[b, c]);
        doc.undo();
        assert_eq!(doc.map.children(root), nodes);
        doc.redo();
        assert_eq!(doc.map.children(root), vec![a, d, b, c, e]);
        doc.move_focus(true);
        assert_eq!(doc.map.children(root), nodes);
    }

    #[test]
    fn selected_nodes_indent_and_outdent_in_order() {
        let mut doc = doc();
        let root = doc.map.root();
        let a = doc.map.add_child(root, "a");
        let b = doc.map.add_child(root, "b");
        let child = doc.map.add_child(b, "child");
        let c = doc.map.add_child(root, "c");
        doc.map.set_folded(a, true);
        doc.select(vec![b, child, c]);
        doc.indent_focus();
        assert_eq!(doc.map.children(a), vec![b, c]);
        assert_eq!(doc.map.parent(child), Some(b));
        assert!(!doc.map.is_folded(a));
        assert_eq!(doc.selection(), &[b, child, c]);
        doc.undo();
        assert_eq!(doc.map.children(root), vec![a, b, c]);
        assert!(doc.map.is_folded(a));
        doc.redo();
        doc.outdent_focus();
        assert_eq!(doc.map.children(root), vec![a, b, c]);
        assert_eq!(doc.map.parent(child), Some(b));
    }

    #[test]
    fn immovable_blocks_do_not_prevent_other_blocks_or_create_undo() {
        let mut doc = doc();
        let root = doc.map.root();
        let a = doc.map.add_child(root, "a");
        let b = doc.map.add_child(root, "b");
        let c = doc.map.add_child(root, "c");
        doc.select(vec![a, c]);
        doc.move_focus(true);
        assert_eq!(doc.map.children(root), vec![a, c, b]);
        doc.undo();
        doc.select(vec![a]);
        let dirty = doc.dirty();
        let redo_len = doc.redo.len();
        doc.move_focus(true);
        doc.indent_focus();
        doc.outdent_focus();
        assert_eq!(doc.dirty(), dirty);
        assert!(doc.undo.is_empty());
        assert_eq!(doc.redo.len(), redo_len);
    }
    use super::*;
    use crate::pkm::steps::PageChange;

    fn doc() -> Doc {
        Doc::new(MindMap::new("root"), 1)
    }

    /// While a node's text is edited, only that node is measured again: the
    /// others keep the sizes they were laid out with, until the map or the
    /// zoom changes.
    #[test]
    fn only_the_node_being_edited_is_measured_again_while_typing() {
        let mut doc = doc();
        let root = doc.map.root();
        let a = doc.map.add_child(root, "a");
        let b = doc.map.add_child(root, "bb");
        let mut cache = view::MeasureCache::default();
        let draft = |text: &str| Some(Draft { id: a, text: text.into() });
        let width = |doc: &Doc, id| doc.layout.get(id).unwrap().rect.width;
        assert!(doc.relayout(Size::ZERO, 1.0, &mut cache, None));
        let (a_width, b_width) = (width(&doc, a), width(&doc, b));
        assert!(doc.relayout(Size::ZERO, 1.0, &mut cache, draft("a")));
        let typed = width(&doc, a);
        assert!(doc.relayout(Size::ZERO, 1.0, &mut cache, draft("a much longer text")));
        assert!(width(&doc, a) > typed);
        assert_eq!(width(&doc, b), b_width);
        // Cancelled: the node's own text again.
        assert!(doc.relayout(Size::ZERO, 1.0, &mut cache, None));
        assert_eq!((width(&doc, a), width(&doc, b)), (a_width, b_width));
        // Another node's text changed meanwhile (a new version of the map): measured again.
        doc.map.set_text(b, "b with a longer text");
        assert!(doc.relayout(Size::ZERO, 1.0, &mut cache, draft("a")));
        assert_eq!(width(&doc, b), box_width(&doc.map, b));
        // Another zoom: every node at it.
        assert!(doc.relayout(Size::ZERO, 2.0, &mut cache, draft("a")));
        let at_2 = view::node_size(&mut cache, &doc.map, b, 2.0, None, None).width;
        assert_eq!(width(&doc, b), at_2);
    }

    #[test]
    fn node_numbers_are_not_reused_after_undo() {
        let mut doc = doc();
        let root = doc.map.root();
        let (a, _) = doc.new_child();
        doc.undo();
        doc.select(vec![root]);
        let (b, _) = doc.new_child();
        assert_ne!(a, b);
        doc.undo();
        doc.redo();
        doc.select(vec![root]);
        let (c, _) = doc.new_child();
        assert!(c != a && c != b);
    }

    #[test]
    fn edits_call_for_a_refresh_but_the_refresh_itself_does_not() {
        let mut doc = doc();
        let root = doc.map.root();
        doc.apply_refresh(|map| {
            map.add_child(root, "from refresh");
            true
        });
        assert!(!doc.edited_since_refresh);
        assert!(doc.dirty());
        doc.new_child();
        assert!(doc.edited_since_refresh);
    }

    #[test]
    fn undo_takes_back_the_users_change_and_keeps_the_refresh() {
        let mut doc = doc();
        let root = doc.map.root();
        let a = doc.map.add_child(root, "a");
        doc.select(vec![a]);
        let (n, _) = doc.new_child();
        doc.map.set_text(n, "pasted");
        // The refresh renames nothing but adds a node, to every map.
        doc.apply_refresh(|map| {
            map.add_child(root, "from refresh");
            true
        });
        doc.undo();
        assert_eq!(doc.map.child_texts(root), vec!["a", "from refresh"]);
        assert!(doc.map.child_texts(a).is_empty());
        // The selection is the one before the change.
        assert_eq!((doc.focus, doc.selection.clone()), (a, vec![a]));
        doc.redo();
        assert_eq!(doc.map.child_texts(a), vec!["pasted"]);
        assert_eq!(doc.map.child_texts(root), vec!["a", "from refresh"]);
        assert_eq!(doc.focus, n);
        // Nothing older to undo; ids created in the maps are all different.
        doc.undo();
        doc.undo();
        assert_eq!(doc.map.child_texts(root), vec!["a", "from refresh"]);
        let refreshed = doc.map.children(root)[1];
        doc.redo();
        assert_ne!(doc.map.children(root)[1], refreshed);
    }

    fn edit(change: PageChange) -> PageEdit {
        PageEdit { file: "docs/P.md".into(), changes: vec![change] }
    }

    #[test]
    fn steps_carry_the_changes_of_pages_both_ways() {
        let mut doc = doc();
        let root = doc.map.root();
        let there = edit(PageChange::replace("a", "b"));
        doc.change_with_pages(vec![there.clone()], |map| map.add_child(root, "b"));
        assert_eq!(doc.redo_pages(), vec![]);
        // Undo asks for the opposite, and what was made of it is redone.
        let back = edit(PageChange::replace("b", "a"));
        assert_eq!(doc.undo_pages(), vec![back.clone()]);
        doc.undo_with(vec![back.clone()]);
        assert!(doc.map.child_texts(root).is_empty());
        assert_eq!((doc.undo_pages(), doc.redo_pages()), (vec![], vec![there.clone()]));
        doc.redo_with(vec![there]);
        assert_eq!(doc.map.child_texts(root), vec!["b"]);
        assert_eq!(doc.undo_pages(), vec![back]);
        // A page that couldn't take the change back isn't changed by redo either.
        doc.undo_with(vec![]);
        assert_eq!(doc.redo_pages(), vec![]);
    }

    #[test]
    fn a_step_of_pages_alone_leaves_the_map_saved() {
        let mut doc = doc();
        let change = edit(PageChange::remove("a"));
        doc.change_with_pages(vec![change.clone()], |_| ());
        assert!(!doc.dirty());
        // It is a step all the same, and the search index is to be updated.
        assert!(doc.edited_since_refresh);
        assert_eq!(doc.undo_pages(), vec![change.inverse()]);
        doc.undo_with(vec![change.inverse()]);
        assert!(!doc.dirty());
        doc.redo_with(vec![change]);
        assert!(!doc.dirty());
        let root = doc.map.root();
        doc.change_with_pages(vec![], |map| map.add_child(root, "a"));
        assert!(doc.dirty());
    }

    #[test]
    fn the_map_is_laid_out_again_only_when_its_layout_may_change() {
        let mut doc = doc();
        let root = doc.map.root();
        let a = doc.map.add_child(root, "a");
        let a1 = doc.map.add_child(a, "a1");
        let mut cache = view::MeasureCache::default();
        let mut relayout = |doc: &mut Doc, zoom: f32| doc.relayout(Size::ZERO, zoom, &mut cache, None);
        assert!(relayout(&mut doc, 1.0));
        assert!(!relayout(&mut doc, 1.0));
        // Selecting changes nothing laid out.
        doc.select(vec![a1]);
        assert!(!relayout(&mut doc, 1.0));
        // The map, the filter and the zoom do.
        doc.change(|map| map.set_text(a1, "a1 renamed"));
        assert!(relayout(&mut doc, 1.0));
        assert_eq!(doc.layout.get(a1).unwrap().rect.width, box_width(&doc.map, a1));
        doc.undo();
        assert!(relayout(&mut doc, 1.0));
        doc.set_filter(Filter::All);
        assert!(relayout(&mut doc, 1.0));
        assert!(relayout(&mut doc, 2.0));
        assert!(!relayout(&mut doc, 2.0));
        // A fold hiding the selected node: laid out anew, the selection to the folded node.
        doc.toggle_folded(a);
        assert!(relayout(&mut doc, 2.0));
        assert!(!doc.layout.contains(a1));
        assert_eq!(doc.focus, a);
    }

    /// The width of a node's box at 100%, as laid out.
    fn box_width(map: &MindMap, id: NodeId) -> f32 {
        view::node_size(&mut view::MeasureCache::default(), map, id, 1.0, None, None).width
    }

    #[test]
    fn a_selected_node_that_goes_hands_the_selection_to_a_neighbour() {
        let mut doc = doc();
        let root = doc.map.root();
        let a = doc.map.add_child(root, "a");
        let b = doc.map.add_child(root, "b");
        let b1 = doc.map.add_child(b, "b1");
        let c = doc.map.add_child(root, "c");
        let relayout = |doc: &mut Doc| doc.relayout(Size::ZERO, 1.0, &mut view::MeasureCache::default(), None);
        doc.select(vec![b]);
        relayout(&mut doc);
        doc.map.delete(b);
        relayout(&mut doc);
        assert_eq!(doc.focus, c);
        doc.map.delete(c);
        relayout(&mut doc);
        assert_eq!(doc.focus, a);
        // A deleted subtree: the parent's neighbour, or the ancestor.
        let d = doc.map.add_child(a, "d");
        let d1 = doc.map.add_child(d, "d1");
        doc.select(vec![d1]);
        relayout(&mut doc);
        doc.map.delete(d);
        relayout(&mut doc);
        assert_eq!(doc.focus, a);
        assert!(!doc.map.exists(b1));
    }

    #[test]
    fn cancelling_a_new_node_right_away_restores_the_map() {
        let mut doc = doc();
        let root = doc.map.root();
        let a = doc.map.add_child(root, "a");
        doc.map.add_child(a, "a1");
        doc.map.set_folded(a, true);
        doc.select(vec![a]);
        let before = doc.map.to_xml();
        let (n, serial) = doc.new_child();
        doc.cancel_new_node(n, serial);
        // The parent is folded again, and no undo step is left behind.
        assert_eq!(doc.map.to_xml(), before);
        doc.undo();
        assert_eq!(doc.map.to_xml(), before);
    }

    #[test]
    fn cancelling_a_new_node_keeps_changes_made_meanwhile() {
        let mut doc = doc();
        let root = doc.map.root();
        let before_tab = doc.map.to_xml();
        let (n, serial) = doc.new_child();
        // A Next Steps refresh lands while the text dialog is open.
        let mut refreshed = None;
        doc.apply_refresh(|map| {
            refreshed = Some(map.add_child(root, "from refresh"));
            true
        });
        let refreshed = refreshed.unwrap();
        doc.cancel_new_node(n, serial);
        assert!(!doc.map.exists(n));
        assert_eq!(doc.map.child_texts(root), vec!["from refresh"]);
        // No undo step brings the new node back or takes the refresh away.
        doc.undo();
        assert!(doc.map.exists(refreshed));
        assert!(!doc.map.exists(n));
        assert_ne!(doc.map.to_xml(), before_tab);
    }

    #[test]
    fn only_edits_of_the_user_are_unsaved_edits() {
        let mut doc = doc();
        let root = doc.map.root();
        doc.apply_refresh(|map| map.add_child(root, "refreshed") > 0);
        assert!(doc.dirty() && !doc.has_unsaved_edits());
        doc.change(|map| map.add_child(root, "edited"));
        doc.apply_refresh(|map| map.add_child(root, "again") > 0);
        assert!(doc.has_unsaved_edits());
    }

    #[test]
    fn reloading_keeps_the_selection_and_the_folding_and_ends_undo() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("map.mm");
        let mut doc = doc();
        let root = doc.map.root();
        let (a, b) = (doc.map.add_child(root, "a"), doc.map.add_child(root, "b"));
        doc.map.add_child(a, "a1");
        doc.map.set_folded(a, true);
        doc.save(&path).unwrap();
        doc.unfold_to_navigate(a);
        doc.select(vec![a, b]);
        assert_eq!(doc.file_changed(), None);

        let mut other = MindMap::load(&path).unwrap();
        other.add_child(other.root(), "from outside");
        other.save(&path).unwrap();
        doc.change(|map| map.set_text(b, "edited"));
        assert!(doc.file_changed().is_some());
        doc.reload().unwrap();
        assert_eq!(doc.map.child_texts(root), ["a", "b", "from outside"]);
        assert_eq!(doc.selection(), &[a, b]);
        assert!(!doc.map.is_folded(a) && !doc.dirty());
        assert_eq!(doc.file_changed(), None);
        doc.undo();
        assert_eq!(doc.map.child_texts(root), ["a", "b", "from outside"]);

        // Not a map: nothing changes.
        std::fs::write(&path, "<map><node TEXT=\"r").unwrap();
        assert!(doc.reload().is_err());
        assert_eq!(doc.map.child_texts(root), ["a", "b", "from outside"]);
        assert!(doc.file_changed().is_some());
    }
}

//! The Tasks view: the ToDo list and the Next Steps of all pages, shown in
//! the map window in place of the map, and the commands for tasks.
//!
//! What a task is and how its copies in ToDo change is in `pkm::tasks`,
//! how its line in a page changes in `pkm::steps`. Here a change goes through
//! both: the page is written first (its open editors saved before and read
//! again after), then the map is changed as one undo step that carries the
//! changes of the pages, and the pages are read again in the background.

mod view;

#[cfg(test)]
mod tests;

use super::command::{Command, TaskCommand, open_link_url};
use super::dialog::{ConfirmAction, InputAction};
use super::doc::Doc;
use super::search_panel::PanelFocus;
use super::ui::zoom_step;
use super::ui::{self, ContextEntry};
use super::view::{MAP_MENU, MENUS, NODE_MENU};
use super::viewport::{WHEEL_PIXELS_PER_STEP, ZOOM_STEPS};
use super::{App, MapContextMenu, MapMsg, MenuOf, Message, blocking, editor, settings};
use crate::mindmap::{MindMap, NodeId};
use crate::pkm::commands::{self, TASK_TEMPLATE};
use crate::pkm::next_steps::{self, PageSteps, TaskPage};
use crate::pkm::steps::{self, CannotChange, PageChange, PageEdit, Step};
use crate::pkm::taskpage::{self, Status, TaskState};
use crate::pkm::tasks::{self, Heading, MoveTo, PageItem, Section, TaskId};
use crate::pkm::{self, DocType, page_file};
use crate::{markdown, paths};
use chrono::{Local, NaiveDate};
use iced::keyboard::{Key, key::Named};
use iced::mouse::ScrollDelta;
use iced::widget::operation;
use iced::{Point, Task};
use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The ids of the scrollable list and of the focused task's row in it.
const TASKS_SCROLL_ID: &str = "tasks";
const FOCUSED_ROW_ID: &str = "focused-task";
/// How far the pointer has to move before a press becomes a drag.
const DRAG_THRESHOLD: f32 = 4.0;
/// How many of the lines deleted with a task the question shows.
const MAX_LINES_SHOWN: usize = 12;

/// A message of the Tasks view.
#[derive(Debug, Clone)]
pub enum TaskMsg {
    Clicked(TaskId),
    DoubleClicked(TaskId),
    RightClicked(TaskId),
    CheckClicked(TaskId),
    /// A click on the name of a task's page.
    PageClicked(TaskId),
    HeadingClicked(Heading),
    SpaceRightClicked,
    /// The pointer moved after a press on a task (until it is a drag).
    DragMove(Point),
    /// The pointer came over a task while one is dragged.
    DragOver(TaskId),
    DragEnd,
    DragCancel,
    /// Ctrl+wheel over the list, with the pointer's position in it.
    ZoomWheel(ScrollDelta, Point),
}

/// How large the list is shown, and the wheel movement not yet turned into a
/// zoom step, in notches.
#[derive(Debug, Clone, Copy)]
struct Zoom {
    level: f32,
    wheel: f32,
}

impl Default for Zoom {
    fn default() -> Self {
        Zoom { level: 1.0, wheel: 0.0 }
    }
}

/// How the list is shown: what is selected, and where it is scrolled.
#[derive(Debug, Default)]
struct Place {
    selection: Vec<TaskId>,
    /// The task the keys move from; among the selected ones.
    focus: Option<TaskId>,
    /// Where a range selected with Shift starts.
    anchor: Option<TaskId>,
    /// The tasks shown (not folded away), as last listed.
    order: Vec<TaskId>,
    scroll: Cell<f32>,
}

impl Place {
    fn select(&mut self, ids: Vec<TaskId>) {
        self.focus = ids.last().cloned();
        self.anchor = self.focus.clone();
        self.selection = ids;
    }

    /// Selects the tasks from the anchor to `id`.
    fn select_to(&mut self, id: TaskId) {
        let at = |id: &TaskId| self.order.iter().position(|o| o == id);
        match (self.anchor.as_ref().and_then(at), at(&id)) {
            (Some(from), Some(to)) => {
                self.selection = self.order[from.min(to)..=from.max(to)].to_vec();
                self.focus = Some(id);
            }
            _ => self.select(vec![id]),
        }
    }

    fn toggle(&mut self, id: TaskId) {
        match self.selection.iter().position(|s| *s == id) {
            Some(i) => {
                self.selection.remove(i);
                self.focus = self.selection.last().cloned();
            }
            None => {
                self.selection.push(id.clone());
                self.focus = Some(id.clone());
            }
        }
        self.anchor = Some(id);
    }

    /// An item of a page has another text now: it stays selected.
    fn renamed(&mut self, from: &TaskId, to: &TaskId) {
        let ids = self.selection.iter_mut().chain(&mut self.order).chain(&mut self.focus).chain(&mut self.anchor);
        ids.filter(|id| *id == from).for_each(|id| *id = to.clone());
    }

    /// The list shows the tasks `order` now. When no selected task is left,
    /// the one that took the place of the focused one is selected.
    fn relisted(&mut self, order: Vec<TaskId>) {
        let before = std::mem::replace(&mut self.order, order);
        let there: HashSet<&TaskId> = self.order.iter().collect();
        let had_selection = !self.selection.is_empty();
        self.selection.retain(|id| there.contains(id));
        if self.focus.as_ref().is_some_and(|f| there.contains(f)) {
            return;
        }
        if had_selection
            && self.selection.is_empty()
            && let Some(at) = before.iter().position(|id| Some(id) == self.focus.as_ref())
            && let Some(near) = before[at..].iter().chain(before[..at].iter().rev()).find(|id| there.contains(id))
        {
            self.selection.push(near.clone());
        }
        self.focus = self.selection.last().cloned();
        self.anchor = self.focus.clone();
    }
}

/// A press on a task that may become a drag.
#[derive(Debug)]
struct TaskDrag {
    /// The tasks of ToDo dragged; none when they can't be moved.
    nodes: Vec<NodeId>,
    /// The task pressed.
    from: TaskId,
    /// Where the pointer was first seen after the press.
    origin: Option<Point>,
    /// The pointer moved past the threshold.
    dragging: bool,
    /// Where the tasks go if dropped now.
    target: Option<MoveTo>,
    /// The task to select alone if the button is released without a drag.
    click: Option<TaskId>,
}

#[derive(Default)]
pub struct TaskView {
    /// Shown in place of the map.
    pub shown: bool,
    zoom: Zoom,
    place: Place,
    folded: HashSet<Heading>,
    /// The Next Steps of the pages as last read; None before that.
    pub(super) pages: Option<Vec<PageSteps>>,
    /// The task pages as last read.
    pub(super) task_pages: Vec<TaskPage>,
    /// Task pages that are done or cancelled are listed as well.
    pub(super) show_done: bool,
    /// Changes whenever `pages` or `task_pages` do.
    pub(super) pages_version: u64,
    /// The sections of the list shown.
    sections: Vec<Section>,
    /// What `sections` were made from: the map's and the pages' version.
    listed: Option<(u64, u64)>,
    /// Tasks new in the list are to be selected (those an undo brought back).
    select_new: bool,
    /// The focused task is to be scrolled into view.
    reveal: bool,
    /// A task page just made, to be selected once it is listed.
    select_page: Option<String>,
    drag: Option<TaskDrag>,
    /// How many times pages were changed here: what was read from the pages
    /// before the last time is outdated.
    pub(super) page_edits: u64,
    /// The readings started, and the number of the latest one taken.
    reads: Cell<u64>,
    pub(super) read_taken: u64,
    /// The pages are being read in the background, and are to be read again
    /// after that.
    reading: bool,
    read_again: bool,
}

impl TaskView {
    /// For another map: the same view, nothing else kept.
    pub(super) fn for_new_map(&self) -> TaskView {
        TaskView { shown: self.shown, zoom: self.zoom, ..TaskView::default() }
    }

    /// Takes the zoom the settings hold.
    pub(super) fn load_zoom(&mut self) {
        let level = settings::tasks_zoom().map_or(1.0, |z| zoom_step(ZOOM_STEPS, z, 0));
        self.zoom = Zoom { level, wheel: 0.0 };
    }

    pub(super) fn zoom(&self) -> f32 {
        self.zoom.level
    }

    #[cfg(test)]
    pub(super) fn set_scroll_for_test(&self, y: f32) {
        self.place().scroll.set(y);
    }

    #[cfg(test)]
    pub(super) fn scroll_for_test(&self) -> f32 {
        self.place().scroll.get()
    }

    pub(super) fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// Whether the pages have been read, for the list to hold Others.
    pub(super) fn pages_read(&self) -> bool {
        self.pages.is_some()
    }

    #[cfg(test)]
    fn reading(&self) -> bool {
        self.reading
    }

    fn place(&self) -> &Place {
        &self.place
    }

    fn place_mut(&mut self) -> &mut Place {
        &mut self.place
    }

    fn all_tasks(&self) -> impl Iterator<Item = &tasks::Task> {
        self.sections.iter().flat_map(|s| &s.tasks)
    }

    fn task(&self, id: &TaskId) -> Option<&tasks::Task> {
        self.all_tasks().find(|t| t.id == *id)
    }

    /// The selected tasks, in the order of the list.
    pub(super) fn selected(&self) -> Vec<&tasks::Task> {
        let selection: HashSet<&TaskId> = self.place().selection.iter().collect();
        self.all_tasks().filter(|t| selection.contains(&t.id)).collect()
    }

    /// The page the focused task belongs to, when the task is listed in
    /// Others (not in one of the sections of ToDo).
    fn page_for_new(&self) -> Option<String> {
        let task = self.place().focus.as_ref().and_then(|id| self.task(id))?;
        matches!(task.id, TaskId::Item(_) | TaskId::Page(_)).then(|| task.page.clone()).flatten()
    }

    /// The page of the one selected task that is an item of a page.
    fn page_of_item(&self) -> Option<String> {
        match self.selected()[..] {
            [task] => task.origin.as_ref().map(|o| o.page.clone()),
            _ => None,
        }
    }

    /// Makes the list anew if the map or what was read changed.
    pub(super) fn update_list(&mut self, doc: &Doc) {
        let map = doc.map();
        let now = (map.version(), self.pages_version);
        let select_new = std::mem::take(&mut self.select_new);
        if self.listed == Some(now) {
            return;
        }
        self.listed = Some(now);
        let doc_dir = pkm::load_doc_dir(map).ok();
        let today = Local::now().date_naive();
        self.sections =
            tasks::task_list(map, doc_dir.as_deref(), self.pages.as_deref(), &self.task_pages, self.show_done, today);
        let before: HashSet<TaskId> = self.place().order.iter().cloned().collect();
        self.relist();
        let new: Vec<TaskId> = self.place().order.iter().filter(|id| !before.contains(id)).cloned().collect();
        if select_new && !new.is_empty() {
            self.place_mut().select(new);
        }
        if let Some(name) = self.select_page.clone() {
            let id = TaskId::Page(name);
            if self.place().order.contains(&id) {
                self.place_mut().select(vec![id]);
                (self.select_page, self.reveal) = (None, true);
            }
        }
    }

    /// A page has another name now.
    fn page_renamed(&mut self, old: &str, new: &str) {
        for task in &mut self.task_pages {
            if task.name == old {
                task.name = new.into();
            }
            if task.parent.as_deref() == Some(old) {
                task.parent = Some(new.into());
            }
        }
        for steps in self.pages.iter_mut().flatten().filter(|p| p.page == old) {
            steps.page = new.into();
        }
        self.place.renamed(&TaskId::Page(old.into()), &TaskId::Page(new.into()));
        self.pages_version += 1;
    }

    /// Takes over which tasks are shown, after the list or its folds changed.
    fn relist(&mut self) {
        let sections = self.sections.iter();
        let shown = sections.filter(|s| !self.folded.contains(&s.heading));
        let order = shown.flat_map(|s| s.tasks.iter().map(|t| t.id.clone())).collect();
        self.place_mut().relisted(order);
    }

    fn fold_all(&mut self, fold: bool) {
        let headings: Vec<Heading> = self.sections.iter().map(|s| s.heading.clone()).collect();
        for heading in headings {
            if fold {
                self.folded.insert(heading);
            } else {
                self.folded.remove(&heading);
            }
        }
        self.relist();
    }

    /// What was changed in a page shows at once, before it is read again.
    fn page_changed(&mut self, page: &str, items: Vec<Step>, state: Option<TaskState>, changes: &[PageChange]) {
        self.page_edits += 1;
        if let Some(steps) = self.pages.iter_mut().flatten().find(|p| p.page == page) {
            steps.items = items;
            self.pages_version += 1;
        }
        if let (Some(state), Some(task)) = (state, self.task_pages.iter_mut().find(|t| t.name == page)) {
            task.state = state;
            self.pages_version += 1;
        }
        for change in changes {
            if let PageChange::Replaced { from, to } = change {
                let id = |item: &String| TaskId::Item(PageItem { page: page.into(), item: item.clone() });
                self.place.renamed(&id(from), &id(to));
            }
        }
    }

    /// Whether a command applies to all of what is selected.
    pub(super) fn applies(&self, cmd: TaskCommand) -> bool {
        let selected = self.selected();
        let all = |applies: fn(&tasks::Task) -> bool| !selected.is_empty() && selected.iter().all(|t| applies(t));
        match cmd {
            TaskCommand::Complete => !selected.is_empty(),
            TaskCommand::Cancel => all(|t| t.task_page.as_ref().is_some_and(|p| p.status != Status::Cancelled)),
            TaskCommand::Archive => all(|t| t.task_page.is_some()),
            TaskCommand::ShowDone | TaskCommand::NewPage | TaskCommand::New => true,
            TaskCommand::NewInPage => self.page_of_item().is_some(),
            TaskCommand::ToPage => selected.len() == 1 && all(|t| t.origin.is_some()),
            TaskCommand::OpenPage => all(|t| t.opens),
            TaskCommand::ShowInMap => all(|t| t.page.is_some()),
            TaskCommand::Edit | TaskCommand::DueDate => selected.len() == 1,
            TaskCommand::MoveToTop | TaskCommand::MoveUp | TaskCommand::MoveDown | TaskCommand::Remove => {
                all(|t| todo_node(t).is_some())
            }
            TaskCommand::Add => all(|t| addable(t).is_some() || addable_page(t).is_some()),
            TaskCommand::FoldAll | TaskCommand::UnfoldAll => true,
        }
    }

    /// The selected tasks that are direct children of root > ToDo.
    fn selected_in_todo(&self) -> Vec<NodeId> {
        self.selected().into_iter().filter_map(todo_node).collect()
    }

    /// Where the dragged tasks go if dropped now.
    pub(super) fn drop_place(&self) -> Option<MoveTo> {
        self.drag.as_ref().filter(|d| d.dragging).and_then(|d| d.target)
    }

    /// A press that may become a drag is being followed.
    pub(super) fn drag_armed(&self) -> bool {
        self.drag.is_some()
    }

    /// Esc: cancels a drag in progress (true), if there is one.
    pub(super) fn drag_cancel(&mut self) -> bool {
        self.drag.take().is_some_and(|d| d.dragging)
    }

    fn drag_over(&mut self, over: &TaskId) {
        let Some(drag) = &mut self.drag else { return };
        let target = self.sections.iter().flat_map(|s| &s.tasks).find(|t| t.id == *over).and_then(todo_node);
        let order = &self.place.order;
        let at = |id: &TaskId| order.iter().position(|o| o == id);
        drag.target = match target {
            Some(node) if !drag.nodes.is_empty() && !drag.nodes.contains(&node) => {
                Some(if at(over) < at(&drag.from) { MoveTo::Before(node) } else { MoveTo::After(node) })
            }
            _ => None,
        };
    }
}

/// The task's node, if it is a direct child of root > ToDo.
fn todo_node(task: &tasks::Task) -> Option<NodeId> {
    match task.id {
        TaskId::Node(id) if task.in_todo => Some(id),
        _ => None,
    }
}

/// The item Add to ToDo copies for the task: one of a page that is not there yet.
fn addable(task: &tasks::Task) -> Option<&PageItem> {
    task.origin.as_ref().filter(|_| !task.in_todo)
}

/// The name of the task page that Add to ToDo puts at the top of ToDo.
fn addable_page(task: &tasks::Task) -> Option<&str> {
    let page = task.page.as_deref()?;
    (matches!(task.id, TaskId::Page(_)) && !task.in_todo).then_some(page)
}

const TASK_MENU: &[Option<TaskCommand>] = &[
    Some(TaskCommand::Complete),
    Some(TaskCommand::Cancel),
    Some(TaskCommand::Archive),
    None,
    Some(TaskCommand::OpenPage),
    Some(TaskCommand::ShowInMap),
    None,
    Some(TaskCommand::Edit),
    Some(TaskCommand::DueDate),
    Some(TaskCommand::ToPage),
    Some(TaskCommand::NewInPage),
    None,
    Some(TaskCommand::MoveToTop),
    Some(TaskCommand::MoveUp),
    Some(TaskCommand::MoveDown),
    None,
    Some(TaskCommand::Add),
    Some(TaskCommand::Remove),
];

const LIST_MENU: &[Option<Command>] = &[
    Some(Command::Task(TaskCommand::New)),
    Some(Command::Task(TaskCommand::NewPage)),
    None,
    Some(Command::Task(TaskCommand::ShowDone)),
    Some(Command::Task(TaskCommand::FoldAll)),
    Some(Command::Task(TaskCommand::UnfoldAll)),
    None,
    Some(Command::Update),
];

/// The entries without separators that separate nothing.
fn tidy(entries: impl IntoIterator<Item = Option<Command>>) -> Vec<Option<Command>> {
    let mut tidied: Vec<Option<Command>> = Vec::new();
    for entry in entries {
        if entry.is_some() || tidied.last().is_some_and(Option::is_some) {
            tidied.push(entry);
        }
    }
    if tidied.last() == Some(&None) {
        tidied.pop();
    }
    tidied
}

// --- The view ---

impl App {
    /// Whether the command is one of what is shown, the map or the tasks.
    /// (Without a map, the map's commands find nothing to act on.)
    pub(super) fn in_view(&self, cmd: Command) -> bool {
        match cmd {
            Command::Task(_) => self.doc.is_some() && self.tasks.shown,
            Command::ShowMap | Command::ShowTasks | Command::ToggleTasks => self.doc.is_some(),
            Command::New
            | Command::Open
            | Command::Save
            | Command::SaveAs
            | Command::Exit
            | Command::Undo
            | Command::Redo
            | Command::Search
            | Command::Update
            | Command::ToggleBuiltinEditor
            | Command::AddClaudeFiles
            | Command::About
            | Command::Licenses => true,
            // They act on the view shown.
            Command::ZoomIn | Command::ZoomOut | Command::ZoomReset => true,
            _ => !self.tasks.shown,
        }
    }

    /// Whether a menu offers the command, or shows it dimmed.
    pub(super) fn enabled(&self, cmd: Command) -> bool {
        self.in_view(cmd)
            && match cmd {
                Command::Task(cmd) => self.tasks.applies(cmd),
                _ => true,
            }
    }

    /// The entries of a context menu.
    pub(super) fn context_entries(&self, of: MenuOf) -> Vec<ContextEntry<'static, Command>> {
        let commands = match of {
            MenuOf::Node => NODE_MENU.to_vec(),
            MenuOf::Map => MAP_MENU.to_vec(),
            MenuOf::Task => {
                tidy(TASK_MENU.iter().filter(|c| c.is_none_or(|c| self.tasks.applies(c))).map(|c| c.map(Command::Task)))
            }
            MenuOf::TaskList => LIST_MENU.to_vec(),
        };
        ui::context_entries(MENUS, &commands)
    }

    /// Shows the tasks, or the map, where it was left.
    pub(super) fn show_tasks(&mut self, shown: bool) -> Task<Message> {
        if self.doc.is_none() || self.tasks.shown == shown {
            return Task::none();
        }
        self.tasks.shown = shown;
        (self.drag, self.tasks.drag) = (None, None);
        settings::set_tasks_shown(shown);
        if shown {
            return Task::batch([self.scroll_tasks_back(), self.read_pages()]);
        }
        self.viewport.forget_size();
        self.scroll_to(self.viewport.scroll())
    }

    /// Scrolls the list just shown to where it was.
    fn scroll_tasks_back(&self) -> Task<Message> {
        let y = self.tasks.place().scroll.get();
        operation::scroll_to(TASKS_SCROLL_ID, operation::AbsoluteOffset { x: 0.0, y })
    }

    /// After a message was handled in the Tasks view: the list as it is now,
    /// the focused task in view if it is to be.
    pub(super) fn tasks_updated(&mut self) -> Task<Message> {
        let Some(doc) = &self.doc else { return Task::none() };
        self.tasks.update_list(doc);
        if std::mem::take(&mut self.tasks.reveal) && self.tasks.place().focus.is_some() {
            return editor::reveal_box(FOCUSED_ROW_ID.into(), TASKS_SCROLL_ID.into());
        }
        Task::none()
    }

    pub(super) fn on_task_msg(&mut self, msg: TaskMsg) -> Task<Message> {
        match &msg {
            TaskMsg::DragMove(_)
            | TaskMsg::DragOver(_)
            | TaskMsg::DragEnd
            | TaskMsg::DragCancel
            | TaskMsg::ZoomWheel(..) => {}
            _ => {
                (self.menu, self.context_menu) = (None, None);
                self.search.focus = PanelFocus::Map;
            }
        }
        match msg {
            TaskMsg::Clicked(id) => self.task_clicked(id),
            TaskMsg::DoubleClicked(id) | TaskMsg::PageClicked(id) => {
                self.tasks.drag = None;
                self.tasks.place_mut().select(vec![id]);
                return self.run_task_command(TaskCommand::OpenPage);
            }
            TaskMsg::RightClicked(id) => {
                let place = self.tasks.place_mut();
                if place.selection.contains(&id) {
                    place.focus = Some(id);
                } else {
                    place.select(vec![id]);
                }
                self.open_task_menu(MenuOf::Task);
            }
            TaskMsg::CheckClicked(id) => return self.complete_tasks(vec![id], false),
            TaskMsg::HeadingClicked(heading) => {
                if !self.tasks.folded.remove(&heading) {
                    self.tasks.folded.insert(heading);
                }
                self.tasks.relist();
            }
            TaskMsg::SpaceRightClicked => self.open_task_menu(MenuOf::TaskList),
            TaskMsg::DragMove(at) => {
                if let Some(drag) = &mut self.tasks.drag {
                    let origin = *drag.origin.get_or_insert(at);
                    drag.dragging |= origin.distance(at) > DRAG_THRESHOLD;
                }
            }
            TaskMsg::DragOver(id) => self.tasks.drag_over(&id),
            TaskMsg::DragEnd => self.task_drag_end(),
            TaskMsg::DragCancel => self.tasks.drag = None,
            TaskMsg::ZoomWheel(delta, at) => return self.zoom_tasks_wheel(delta, at),
        }
        Task::none()
    }

    /// Zoom In, Zoom Out or Reset Zoom with the Tasks view shown.
    pub(super) fn zoom_tasks(&mut self, cmd: Command) -> Task<Message> {
        let level = self.tasks.zoom.level;
        let zoom = match cmd {
            Command::ZoomIn => zoom_step(ZOOM_STEPS, level, 1),
            Command::ZoomOut => zoom_step(ZOOM_STEPS, level, -1),
            _ => 1.0,
        };
        self.set_tasks_zoom(zoom, 0.0)
    }

    /// Ctrl+wheel: zooms by the notches turned (pixel deltas are added up),
    /// keeping what is at the pointer, `at` in the list, where it is.
    fn zoom_tasks_wheel(&mut self, delta: ScrollDelta, at: Point) -> Task<Message> {
        let notches = match delta {
            ScrollDelta::Lines { y, .. } => y,
            ScrollDelta::Pixels { y, .. } => y / WHEEL_PIXELS_PER_STEP,
        };
        let zoom = &mut self.tasks.zoom;
        if notches * zoom.wheel < 0.0 {
            zoom.wheel = 0.0;
        }
        zoom.wheel += notches;
        let steps = zoom.wheel.trunc();
        zoom.wheel -= steps;
        let level = zoom_step(ZOOM_STEPS, zoom.level, steps as i32);
        self.set_tasks_zoom(level, at.y)
    }

    /// Shows the list at `zoom`, scrolled so that what was `at_y` below the
    /// top stays there as far as the wrapping of the texts allows.
    fn set_tasks_zoom(&mut self, zoom: f32, at_y: f32) -> Task<Message> {
        let old = self.tasks.zoom.level;
        if zoom == old {
            return Task::none();
        }
        self.tasks.zoom.level = zoom;
        settings::set_tasks_zoom(zoom);
        let scroll = &self.tasks.place().scroll;
        let y = ((scroll.get() + at_y) * zoom / old - at_y).max(0.0);
        scroll.set(y);
        operation::scroll_to(TASKS_SCROLL_ID, operation::AbsoluteOffset { x: 0.0, y })
    }

    fn open_task_menu(&mut self, of: MenuOf) {
        self.context_menu = Some(MapContextMenu { at: self.right_pressed_at, of });
    }

    /// A click selects the task; Ctrl adds or removes it, Shift selects the
    /// tasks up to it. A press on one of several selected tasks keeps them
    /// selected, so that they can be dragged, and selects just that one if
    /// the button is released without a drag.
    fn task_clicked(&mut self, id: TaskId) {
        let place = self.tasks.place_mut();
        let mut click = None;
        if self.modifiers.control() {
            return place.toggle(id);
        } else if self.modifiers.shift() {
            return place.select_to(id);
        } else if place.selection.len() > 1 && place.selection.contains(&id) {
            place.focus = Some(id.clone());
            click = Some(id.clone());
        } else {
            place.select(vec![id.clone()]);
        }
        let pressed_in_todo = self.tasks.task(&id).is_some_and(|t| todo_node(t).is_some());
        let nodes = if pressed_in_todo { self.tasks.selected_in_todo() } else { Vec::new() };
        self.tasks.drag = Some(TaskDrag { nodes, from: id, origin: None, dragging: false, target: None, click });
    }

    fn task_drag_end(&mut self) {
        let Some(drag) = self.tasks.drag.take() else { return };
        if !drag.dragging {
            if let Some(id) = drag.click {
                self.tasks.place_mut().select(vec![id]);
            }
        } else if let Some(target) = drag.target {
            self.move_tasks(&drag.nodes, target);
        }
    }

    /// The keys that move through the list (Shift extends the selection).
    pub(super) fn navigate_tasks(&mut self, key: &Key) {
        let shift = self.modifiers.shift();
        let place = self.tasks.place();
        let Some(last) = place.order.len().checked_sub(1) else { return };
        let at = place.focus.as_ref().and_then(|f| place.order.iter().position(|id| id == f));
        let to = match (key, at) {
            (Key::Named(Named::ArrowDown), Some(at)) => (at + 1).min(last),
            (Key::Named(Named::ArrowUp), Some(at)) => at.saturating_sub(1),
            (Key::Named(Named::ArrowDown | Named::Home), _) => 0,
            (Key::Named(Named::ArrowUp | Named::End), _) => last,
            _ => return,
        };
        let id = place.order[to].clone();
        let place = self.tasks.place_mut();
        if shift {
            place.select_to(id);
        } else {
            place.select(vec![id]);
        }
        self.tasks.reveal = true;
    }
}

// --- Reading the pages ---

impl App {
    /// What a refresh is to be computed from; `next_steps_taken` tells
    /// whether pages were changed here since.
    pub(super) fn pages_snapshot(&self, doc_dir: &Path) -> Option<next_steps::Snapshot> {
        let mut snapshot = next_steps::snapshot(self.doc.as_ref()?.map(), doc_dir);
        snapshot.page_edits = self.tasks.page_edits;
        self.tasks.reads.set(self.tasks.reads.get() + 1);
        snapshot.read = self.tasks.reads.get();
        Some(snapshot)
    }

    /// Reads the pages and refreshes the Next Steps in the background,
    /// without the search index; once more after that when it is asked for
    /// while they are being read.
    pub(super) fn read_pages(&mut self) -> Task<Message> {
        if self.tasks.reading {
            self.tasks.read_again = true;
            return Task::none();
        }
        let Some(snapshot) = self.doc_dir(false).and_then(|d| self.pages_snapshot(&d)) else { return Task::none() };
        let Some(doc) = &self.doc else { return Task::none() };
        let generation = doc.generation();
        let today = Local::now().date_naive();
        self.tasks.reading = true;
        Task::perform(blocking(move || next_steps::compute(&snapshot, today)), move |update| {
            MapMsg::PagesRead(generation, Box::new(update)).into()
        })
    }

    pub(super) fn pages_read(&mut self, generation: u64, update: &next_steps::Update) -> Task<Message> {
        if self.doc.as_ref().is_none_or(|d| d.generation() != generation) {
            return Task::none();
        }
        self.tasks.reading = false;
        let again = std::mem::take(&mut self.tasks.read_again);
        let refreshed = self.next_steps_computed(generation, update);
        if again { self.read_pages() } else { refreshed }
    }

    /// Applies a Next Steps refresh computed for the map, unless another map
    /// has been opened meanwhile. One computed before pages were changed here
    /// is outdated - it would delete what was reworded or put back - and the
    /// pages are read again instead.
    pub(super) fn next_steps_computed(&mut self, generation: u64, update: &next_steps::Update) -> Task<Message> {
        let Some(doc) = self.doc.as_mut().filter(|d| d.generation() == generation) else { return Task::none() };
        // One that a later reading has overtaken is not applied either.
        if update.read < self.tasks.read_taken {
            return Task::none();
        }
        if update.page_edits < self.tasks.page_edits {
            return self.read_pages();
        }
        doc.apply_refresh(|map| next_steps::apply(map, update));
        self.take_states(update);
        Task::none()
    }
}

// --- Changing tasks ---

impl App {
    pub(super) fn run_task_command(&mut self, cmd: TaskCommand) -> Task<Message> {
        match cmd {
            TaskCommand::Complete => {
                let ids = self.tasks.selected().into_iter().map(|t| t.id.clone()).collect();
                return self.complete_tasks(ids, false);
            }
            TaskCommand::Cancel => {
                let ids = self.tasks.selected().into_iter().map(|t| t.id.clone()).collect();
                return self.finish_tasks(ids, false, true);
            }
            TaskCommand::Archive => return self.archive_tasks(),
            TaskCommand::ShowDone => {
                self.tasks.show_done = !self.tasks.show_done;
                self.tasks.listed = None;
            }
            TaskCommand::NewPage => return self.ask_for_task_page(),
            TaskCommand::ToPage => return self.ask_for_converted_item(),
            TaskCommand::OpenPage => return self.open_tasks(),
            TaskCommand::ShowInMap => return self.show_tasks_in_map(),
            TaskCommand::Edit => {
                if let Some((id, text)) = self.single_task() {
                    return self.open_input("Task", text, InputAction::EditTask(id));
                }
            }
            TaskCommand::DueDate => {
                if let Some((id, text)) = self.single_task() {
                    let of_page = self.tasks.task(&id).filter(|t| t.task_page.is_some()).and_then(|t| t.due.clone());
                    let date = of_page
                        .map(|(_, date)| date)
                        .or_else(|| pkm::due_date_of(&text))
                        .unwrap_or_else(|| Local::now().date_naive());
                    let value = date.format(pkm::DATE_FORMAT).to_string();
                    let prompt = "Due date (yy/MM/dd, empty removes it)";
                    return self.open_input(prompt, value, InputAction::SetDueDate(id));
                }
            }
            TaskCommand::MoveToTop => self.move_tasks(&self.tasks.selected_in_todo(), MoveTo::Top),
            TaskCommand::MoveUp => self.move_tasks(&self.tasks.selected_in_todo(), MoveTo::Up),
            TaskCommand::MoveDown => self.move_tasks(&self.tasks.selected_in_todo(), MoveTo::Down),
            TaskCommand::Add => return self.add_tasks_to_todo(),
            TaskCommand::Remove => return self.remove_tasks(self.tasks.selected_in_todo(), false),
            TaskCommand::New => {
                return self.open_input("New task in ToDo", String::new(), InputAction::NewTask(None));
            }
            TaskCommand::NewInPage => {
                if let Some(page) = self.tasks.page_of_item() {
                    let prompt = format!("New task of the page {page}");
                    return self.open_input(&prompt, String::new(), InputAction::NewTask(Some(page)));
                }
            }
            TaskCommand::FoldAll | TaskCommand::UnfoldAll => self.tasks.fold_all(cmd == TaskCommand::FoldAll),
        }
        Task::none()
    }

    /// The one selected task with its whole text; a hint when it isn't one.
    fn single_task(&mut self) -> Option<(TaskId, String)> {
        let selected = self.tasks.selected();
        if let [task] = selected[..] {
            let id = task.id.clone();
            return self.task_text(&id).map(|text| (id, text));
        }
        if selected.len() > 1 {
            self.status.set("select a single task.");
        }
        None
    }

    /// The task's whole text, with its date but without the name of its page.
    fn task_text(&self, id: &TaskId) -> Option<String> {
        let task = self.tasks.task(id)?;
        if task.task_page.is_some() {
            return task.page.clone();
        }
        match (&task.origin, id) {
            (Some(origin), _) => Some(origin.item.clone()),
            (None, TaskId::Node(node)) => Some(self.doc.as_ref()?.map().text(*node)),
            (None, TaskId::Item(_) | TaskId::Page(_)) => None,
        }
    }

    fn open_tasks(&mut self) -> Task<Message> {
        let Some(doc) = &self.doc else { return Task::none() };
        let map = doc.map();
        let doc_dir = pkm::load_doc_dir(map).ok();
        let page_of = |page: &str| doc_dir.as_ref().map(|d| page_file(d, page));
        let mut files: Vec<PathBuf> = Vec::new();
        let mut urls = Vec::new();
        for task in self.tasks.selected() {
            let node = match task.id {
                TaskId::Node(id) => Some(id),
                TaskId::Item(_) | TaskId::Page(_) => None,
            };
            let linked = || node.and_then(|n| pkm::linked_file(map, n));
            match task.page.as_deref().and_then(page_of).or_else(linked) {
                Some(file) if !files.contains(&file) => files.push(file),
                Some(_) => {}
                None => urls.extend(node.filter(|_| task.opens).and_then(|n| map.link(n)).map(str::to_string)),
            }
        }
        if files.is_empty() && urls.is_empty() {
            self.status.set("no page to open.");
        }
        for url in urls {
            let opened = open_link_url(&url);
            self.report(opened);
        }
        Task::batch(files.iter().map(|f| self.open_page(f)).collect::<Vec<_>>())
    }

    fn show_tasks_in_map(&mut self) -> Task<Message> {
        let Some(doc_dir) = self.doc_dir(true) else { return Task::none() };
        let Some(doc) = &self.doc else { return Task::none() };
        let pages = self.tasks.selected().into_iter().filter_map(|t| t.page.clone());
        let mut nodes: Vec<NodeId> = pages.filter_map(|p| tasks::page_node(doc.map(), &doc_dir, &p)).collect();
        nodes.dedup();
        if nodes.is_empty() {
            self.status.set("no node of the page on the map.");
            return Task::none();
        }
        self.show_nodes(nodes)
    }

    /// Complete: takes the tasks' lines out of their pages and their nodes
    /// off the map, after asking when more than the tasks goes with them. A
    /// task page is marked done (or open again when it was done) instead.
    pub(super) fn complete_tasks(&mut self, ids: Vec<TaskId>, confirmed: bool) -> Task<Message> {
        self.finish_tasks(ids, confirmed, false)
    }

    /// Complete or, with `cancel`, cancel the task pages among `ids`.
    pub(super) fn finish_tasks(&mut self, ids: Vec<TaskId>, confirmed: bool, cancel: bool) -> Task<Message> {
        let tasks: Vec<tasks::Task> = ids.iter().filter_map(|id| self.tasks.task(id)).cloned().collect();
        if tasks.is_empty() {
            return Task::none();
        }
        if !confirmed {
            let action = |ids| if cancel { ConfirmAction::CancelTasks(ids) } else { ConfirmAction::CompleteTasks(ids) };
            if let Some(question) = self.open_tasks_question(&tasks, cancel) {
                self.ask(question, action(ids));
                return Task::none();
            }
            if !cancel && let Some(question) = self.question("Complete", "", &tasks, true) {
                self.ask(question, action(ids));
                return Task::none();
            }
        }
        let today = Local::now().date_naive();
        let mut items: Vec<(String, Vec<PageItem>)> = Vec::new();
        let mut nodes = Vec::new();
        let mut pages: Vec<(String, Status, Option<NodeId>)> = Vec::new();
        for task in &tasks {
            if let (Some(page), Some(name)) = (&task.task_page, &task.page) {
                let to = match (cancel, page.status) {
                    (true, _) => Status::Cancelled,
                    (false, Status::Open) => Status::Done,
                    (false, _) => Status::Open,
                };
                let node = match task.id {
                    TaskId::Node(node) if to != Status::Open => Some(node),
                    _ => None,
                };
                pages.push((name.clone(), to, node));
                continue;
            }
            match (&task.origin, &task.id) {
                (Some(origin), _) => match items.iter_mut().find(|(page, _)| *page == origin.page) {
                    Some((_, items)) if items.contains(origin) => {}
                    Some((_, items)) => items.push(origin.clone()),
                    None => items.push((origin.page.clone(), vec![origin.clone()])),
                },
                (None, TaskId::Node(node)) => nodes.push(*node),
                (None, TaskId::Item(_) | TaskId::Page(_)) => {}
            }
        }
        let reads = !items.is_empty() || !pages.is_empty();
        let (mut made, mut done) = (Vec::new(), Vec::new());
        for (page, items) in items {
            let removals = items.iter().map(|i| PageChange::remove(&i.item)).collect();
            match self.change_page(&page, |_| Ok(removals)) {
                Ok(edit) => {
                    made.push(edit);
                    done.extend(items);
                }
                Err(e) => self.message(e),
            }
        }
        let mut finished: Vec<(String, Status)> = Vec::new();
        // The nodes of task pages that are done now leave ToDo too.
        let mut page_nodes = Vec::new();
        for (name, to, node) in pages {
            match self.change_page(&name, |text| Ok(taskpage::status_changes(text, to, today))) {
                Ok(edit) => {
                    made.push(edit);
                    finished.push((name, to));
                    page_nodes.extend(node);
                }
                Err(e) => self.message(e),
            }
        }
        let texts: Vec<&str> = done
            .iter()
            .map(|i| i.item.as_str())
            .chain(tasks_text(&tasks, &nodes))
            .chain(finished.iter().map(|(name, _)| name.as_str()))
            .collect();
        let verb = match finished.as_slice() {
            [(_, Status::Cancelled)] if texts.len() == 1 => "cancelled",
            [(_, Status::Open)] if texts.len() == 1 => "opened again",
            _ => "completed",
        };
        match &texts[..] {
            [] => {}
            [one] => self.status.set(format!("{verb}: {one} (Ctrl+Z puts it back)")),
            several => self.status.set(format!("{verb} {} tasks (Ctrl+Z puts them back)", several.len())),
        }
        if !done.is_empty() || !nodes.is_empty() || !finished.is_empty() {
            self.change_map_with(made, |map, doc_dir| {
                done.iter().for_each(|item| tasks::delete_copies(map, doc_dir, item));
                for &n in nodes.iter().chain(&page_nodes) {
                    tasks::drop_from_todo(map, Some(doc_dir), n);
                }
            });
            self.tasks.reveal = true;
        }
        if reads { self.read_pages() } else { Task::none() }
    }

    /// The question before task pages are completed or cancelled while tasks
    /// below them are still open. None when there are none.
    fn open_tasks_question(&self, tasks: &[tasks::Task], cancel: bool) -> Option<String> {
        let finishing: Vec<&str> = tasks
            .iter()
            .filter(|t| t.task_page.as_ref().is_some_and(|p| cancel || p.status == Status::Open))
            .filter_map(|t| t.page.as_deref())
            .collect();
        let mut open: Vec<&str> = Vec::new();
        let mut above = finishing.clone();
        while let Some(parent) = above.pop() {
            for task in self.tasks.task_pages.iter().filter(|t| t.parent.as_deref() == Some(parent)) {
                let name = task.name.as_str();
                if task.state.status.is_open() && !open.contains(&name) && !finishing.contains(&name) {
                    open.push(name);
                }
                if !above.contains(&name) && !finishing.contains(&name) {
                    above.push(name);
                }
            }
        }
        if open.is_empty() {
            return None;
        }
        let verb = if cancel { "Cancel" } else { "Complete" };
        let mut lines: Vec<String> = open.iter().take(MAX_LINES_SHOWN).map(|name| format!("    {name}")).collect();
        if open.len() > MAX_LINES_SHOWN {
            lines.push(format!("    ... ({} more)", open.len() - MAX_LINES_SHOWN));
        }
        let what = match finishing[..] {
            [one] => format!("\"{one}\""),
            _ => format!("{} tasks", finishing.len()),
        };
        Some(format!("{verb} {what}? These tasks below are still open:\n\n{}", lines.join("\n")))
    }

    /// Remove from ToDo: takes the nodes off the map, after asking when
    /// there are others below them.
    pub(super) fn remove_tasks(&mut self, nodes: Vec<NodeId>, confirmed: bool) -> Task<Message> {
        let ids: Vec<TaskId> = nodes.iter().map(|&n| TaskId::Node(n)).collect();
        let tasks: Vec<tasks::Task> = ids.iter().filter_map(|id| self.tasks.task(id)).cloned().collect();
        if tasks.is_empty() {
            return Task::none();
        }
        if !confirmed && let Some(question) = self.question("Remove", " from ToDo", &tasks, false) {
            self.ask(question, ConfirmAction::RemoveTasks(nodes));
            return Task::none();
        }
        let Some(doc) = &mut self.doc else { return Task::none() };
        let doc_dir = pkm::load_doc_dir(doc.map()).ok();
        doc.change(|map| nodes.iter().for_each(|&n| tasks::drop_from_todo(map, doc_dir.as_deref(), n)));
        self.status.set(format!("removed from ToDo: {} (Ctrl+Z puts it back)", tasks.len()));
        self.tasks.reveal = true;
        // Which task pages are in ToDo is as of the pages read last.
        if tasks.iter().any(|t| t.task_page.is_some()) { self.read_pages() } else { Task::none() }
    }

    /// The question before `verb` deletes more than the tasks themselves:
    /// the lines below them, in the page (`notes`) and on the map. None
    /// when there are none.
    fn question(&self, verb: &str, from: &str, tasks: &[tasks::Task], notes: bool) -> Option<String> {
        let map = self.doc.as_ref()?.map();
        let doc_dir = pkm::load_doc_dir(map).ok();
        let below = |task: &tasks::Task| -> Vec<(usize, String)> {
            match (&task.origin, &doc_dir, &task.id) {
                (Some(item), Some(doc_dir), _) if notes => {
                    let step = self.steps_of(&page_file(doc_dir, &item.page)).into_iter().find(|s| s.text == item.item);
                    let mut lines = step.map_or_else(Vec::new, |s| tasks::note_lines(&s.notes));
                    lines.extend(tasks::children_of_copies(map, doc_dir, item));
                    lines
                }
                (_, doc_dir, TaskId::Node(node)) => tasks::lost_below(map, *node, doc_dir.as_deref()),
                _ => Vec::new(),
            }
        };
        let below: Vec<(&tasks::Task, Vec<(usize, String)>)> =
            tasks.iter().map(|t| (t, below(t))).filter(|(_, lines)| !lines.is_empty()).collect();
        if below.is_empty() {
            return None;
        }
        let indented = |depth: usize, line: &str| format!("{}{line}", "    ".repeat(depth));
        let mut lines: Vec<String> = Vec::new();
        let mut question = match tasks {
            [task] => format!("{verb} \"{}\"{from}? These notes are deleted with it:", task.text),
            _ => format!("{verb} {} tasks{from}? These notes are deleted with them:", tasks.len()),
        };
        for (task, notes) in below {
            if tasks.len() > 1 {
                lines.push(indented(1, &task.text));
            }
            let depth = if tasks.len() > 1 { 2 } else { 1 };
            lines.extend(notes.iter().map(|(d, line)| indented(d + depth, line)));
        }
        let more = lines.len().saturating_sub(MAX_LINES_SHOWN);
        lines.truncate(MAX_LINES_SHOWN);
        if more > 0 {
            lines.push(format!("    ... ({more} more)"));
        }
        question.push_str("\n\n");
        question.push_str(&lines.join("\n"));
        Some(question)
    }

    /// The Next Steps of a page as they are now, with what is not saved yet
    /// in its editor.
    pub(super) fn steps_of(&self, file: &Path) -> Vec<Step> {
        match self.editors_of(file).first().and_then(|id| self.editors.get(id)) {
            Some(editor) => steps::read(editor.page.text()),
            None => markdown::page::read_page(file).map(|text| steps::read(&text)).unwrap_or_default(),
        }
    }

    /// Edit Task: the new text, unless it is empty or the same.
    pub(super) fn reword_task(&mut self, id: &TaskId, text: &str) -> Task<Message> {
        let text = text.trim();
        let Some(old) = self.task_text(id) else { return Task::none() };
        if text.is_empty() || text == old {
            return Task::none();
        }
        self.tasks.reveal = true;
        if self.tasks.task(id).is_some_and(|t| t.task_page.is_some()) {
            return self.rename_task_page(&old, text);
        }
        let origin = self.tasks.task(id).and_then(|t| t.origin.clone());
        match (origin, id) {
            (Some(item), _) => {
                if !steps::is_item_text(text) {
                    self.message(NO_ITEM_TEXT);
                    return Task::none();
                }
                let replaced = PageChange::replace(&item.item, text);
                match self.change_page(&item.page, |_| Ok(vec![replaced])) {
                    Ok(edit) => {
                        let today = Local::now().date_naive();
                        self.change_map_with(vec![edit], |map, doc_dir| {
                            tasks::reword_copies(map, doc_dir, &item, text, today);
                        });
                    }
                    Err(e) => self.message(e),
                }
                self.read_pages()
            }
            (None, TaskId::Node(node)) => {
                if let Some(doc) = self.doc.as_mut().filter(|d| d.map().exists(*node)) {
                    doc.change(|map| map.set_text(*node, text));
                }
                Task::none()
            }
            (None, TaskId::Item(_) | TaskId::Page(_)) => Task::none(),
        }
    }

    /// Edit Task on a task page: renames the page, with its files, and the
    /// nodes that link it.
    fn rename_task_page(&mut self, old: &str, new: &str) -> Task<Message> {
        let Some(doc_dir) = self.doc_dir(true) else { return Task::none() };
        let Some(node) = self.doc.as_ref().and_then(|d| tasks::page_node(d.map(), &doc_dir, old)) else {
            self.status.set("no node of the page on the map.");
            return Task::none();
        };
        self.rename_doc(node, DocType::Page, new);
        if self.doc.as_ref().is_some_and(|d| d.map().text(node) == new) {
            self.tasks.page_renamed(old, new);
        }
        self.read_pages()
    }

    /// Due Date: the date in front of the task's text; empty for none.
    pub(super) fn set_due_date(&mut self, id: &TaskId, date: &str) -> Task<Message> {
        let Some(text) = self.task_text(id) else { return Task::none() };
        let date = match (date.trim(), tasks::parse_date(date)) {
            ("", _) => None,
            (_, Some(date)) => Some(date),
            (wrong, None) => {
                self.message(format!("not a date (yy/MM/dd): {wrong}"));
                return Task::none();
            }
        };
        if let Some(task) = self.tasks.task(id).filter(|t| t.task_page.is_some()) {
            let (name, current) = (task.page.clone().unwrap_or_default(), task.due.as_ref().map(|d| d.1));
            return if current == date { Task::none() } else { self.set_page_due(&name, date) };
        }
        self.reword_task(id, &tasks::with_date(&text, date))
    }

    /// Due Date of a task page: the date in its front matter.
    fn set_page_due(&mut self, page: &str, date: Option<NaiveDate>) -> Task<Message> {
        match self.change_page(page, |text| Ok(taskpage::due_changes(text, date))) {
            Ok(edit) => self.change_map_with(vec![edit], |_, _| ()),
            Err(e) => self.message(e),
        }
        self.tasks.reveal = true;
        self.read_pages()
    }

    /// New Task: an item of the page given, or a task page in ToDo.
    pub(super) fn new_task(&mut self, page: Option<&str>, text: &str) -> Task<Message> {
        let text = text.trim();
        if text.is_empty() {
            return Task::none();
        }
        let Some(page) = page else { return self.new_task_in_todo(text) };
        if !steps::is_item_text(text) {
            self.message(NO_ITEM_TEXT);
            return Task::none();
        }
        match self.change_page(page, |page| Ok(vec![PageChange::insert_first(page, text)?])) {
            Ok(edit) => {
                self.change_map_with(vec![edit], |_, _| ());
                let id = TaskId::Item(PageItem { page: page.into(), item: text.into() });
                self.select_task(Heading::Others, id);
            }
            Err(e) => self.message(e),
        }
        self.read_pages()
    }

    /// Selects a task just made, in the section it is in.
    fn select_task(&mut self, heading: Heading, id: TaskId) {
        self.tasks.folded.remove(&heading);
        self.tasks.place_mut().select(vec![id]);
        self.tasks.reveal = true;
    }

    fn add_tasks_to_todo(&mut self) -> Task<Message> {
        let selected = self.tasks.selected();
        let items: Vec<PageItem> = selected.iter().copied().filter_map(addable).cloned().collect();
        let pages: Vec<String> = selected.iter().copied().filter_map(addable_page).map(str::to_string).collect();
        if items.is_empty() && pages.is_empty() {
            return Task::none();
        }
        let Some(doc_dir) = self.doc_dir(true) else { return Task::none() };
        let Some(doc) = &mut self.doc else { return Task::none() };
        let added = doc.try_change(|map| {
            let mut added = tasks::add_to_todo(map, &doc_dir, &items)?;
            added.extend(tasks::add_pages_to_todo(map, &doc_dir, &pages)?);
            Ok::<_, String>(added)
        });
        if let Some(added) = self.report(added) {
            self.status.set(format!("added to ToDo: {}", added.len()));
        }
        // Which task pages are in ToDo is as of the pages read last.
        if pages.is_empty() { Task::none() } else { self.read_pages() }
    }

    fn move_tasks(&mut self, nodes: &[NodeId], to: MoveTo) {
        let Some(doc) = &mut self.doc else { return };
        let moved = |before: &MindMap, after: &MindMap, _: &()| before.version() != after.version();
        doc.change_recorded_if(|map| tasks::move_tasks(map, nodes, to), moved);
        self.tasks.reveal = true;
    }
}

impl App {
    /// New Task Page: asks for the name; the page of the selected task in
    /// Others is its parent (else it goes to ToDo).
    fn ask_for_task_page(&mut self) -> Task<Message> {
        let parent = self.tasks.page_for_new();
        let prompt = match &parent {
            Some(page) => format!("New task page below {page}"),
            None => "New task page in ToDo".to_string(),
        };
        self.open_input(&prompt, String::new(), InputAction::NewTaskPage(parent))
    }

    /// New Task Page: makes the page of a new task below the node of `parent`,
    /// or at the top of ToDo, and opens it.
    pub(super) fn new_task_page(&mut self, parent: Option<&str>, name: &str) -> Task<Message> {
        let name = name.trim();
        if name.is_empty() {
            return Task::none();
        }
        let template = taskpage::made_task(markdown::page::strip_bom(TASK_TEMPLATE), None);
        let Some((node, file)) = self.make_task_page(parent, name, &template) else { return Task::none() };
        match parent {
            Some(_) => {
                self.tasks.folded.remove(&Heading::Others);
                self.tasks.select_page = Some(name.into());
            }
            None => self.select_task(Heading::ToDo, TaskId::Node(node)),
        }
        Task::batch([self.open_page(&file), self.read_pages()])
    }

    /// New Task: a task page named after the text, at the top of ToDo, made as
    /// Convert to Task Page makes one of an item: a leading date becomes `due`,
    /// and the whole text is kept under Contents when the name differs. It is
    /// not opened, so that the next task can be entered.
    fn new_task_in_todo(&mut self, text: &str) -> Task<Message> {
        let title = tasks::with_date(text, None);
        let name = tasks::page_name_for(&title);
        if !pkm::is_valid_name(&name) {
            self.message(format!("no page can be named after the task: {text}"));
            return Task::none();
        }
        let notes = if title == name { Vec::new() } else { vec![(0, title)] };
        let template = taskpage::made_task(markdown::page::strip_bom(TASK_TEMPLATE), pkm::due_date_of(text));
        let template = taskpage::with_notes(&template, &notes);
        let Some((node, _)) = self.make_task_page(None, &name, &template) else { return Task::none() };
        self.select_task(Heading::ToDo, TaskId::Node(node));
        self.read_pages()
    }

    /// Makes a task page with its nodes: below the node of `parent`, or at the
    /// top of ToDo and below root > Tasks. None when it cannot be made, which
    /// is reported.
    fn make_task_page(&mut self, parent: Option<&str>, name: &str, template: &str) -> Option<(NodeId, PathBuf)> {
        let doc_dir = self.doc_dir(true)?;
        let today = Local::now().date_naive();
        let doc = self.doc.as_mut()?;
        let made = doc.try_change(|map| {
            let node = match parent {
                Some(page) => {
                    let at = tasks::page_node(map, &doc_dir, page).ok_or("no node of the page on the map.")?;
                    map.add_child(at, name)
                }
                None => tasks::new_task(map, name)?,
            };
            match commands::new_page(map, node, template, today) {
                Ok(file) => {
                    // A task page keeps a node outside ToDo: its own, or below
                    // that of its page.
                    match parent {
                        None => {
                            tasks::add_home(map, &doc_dir, name);
                        }
                        Some(page) => {
                            tasks::give_home(map, &doc_dir, page);
                            let at = tasks::page_node(map, &doc_dir, page);
                            if let Some(at) = at.filter(|&at| map.parent(node) != Some(at)) {
                                map.move_node(node, at, None);
                            }
                        }
                    }
                    Ok((node, file))
                }
                Err(e) => {
                    map.delete(node);
                    Err(e)
                }
            }
        });
        self.report(made)
    }

    /// Make Task: gives the pages of the selected page nodes the front matter
    /// of an open task. It can be taken back, but a task page is never made an
    /// ordinary page again otherwise.
    pub(super) fn make_tasks(&mut self) -> Task<Message> {
        let Some(doc_dir) = self.doc_dir(true) else { return Task::none() };
        let Some(doc) = &self.doc else { return Task::none() };
        let map = doc.map();
        let mut pages: Vec<String> = Vec::new();
        for node in doc.sorted_selection() {
            let name = map.text(node);
            if pkm::doc_type(map, node, &doc_dir) == Some(DocType::Page) && !pages.contains(&name) {
                pages.push(name);
            }
        }
        if pages.is_empty() {
            self.status.set("select a page node to make a task of.");
            return Task::none();
        }
        let make = [PageChange::front(taskpage::STATUS_KEY, None, Some(Status::Open.as_str()))];
        let (mut made, mut names) = (Vec::new(), Vec::new());
        for name in pages {
            let file = page_file(&doc_dir, &name);
            if markdown::page::read_page(&file).ok().and_then(|text| taskpage::read(&text)).is_some() {
                continue;
            }
            match self.change_page_file(&file, &doc_dir, |_| Ok(make.to_vec())) {
                Ok(edit) => {
                    made.push(edit);
                    names.push(name);
                }
                Err(e) => self.message(e),
            }
        }
        if made.is_empty() {
            return Task::none();
        }
        self.status.set(format!("made tasks: {} (Ctrl+Z takes it back)", made.len()));
        self.change_map_with(made, |map, doc_dir| names.iter().for_each(|name| tasks::give_home(map, doc_dir, name)));
        self.read_pages()
    }

    /// Convert to Task Page: asks for the name of the page of the selected item.
    fn ask_for_converted_item(&mut self) -> Task<Message> {
        let Some(item) = self.tasks.selected().into_iter().find_map(|t| t.origin.clone()) else { return Task::none() };
        let name = tasks::page_name_for(&tasks::with_date(&item.item, None));
        self.open_input("Name of the task page", name, InputAction::ConvertItem(item))
    }

    /// Makes a task page of an item of Next Steps: the page below the node of
    /// the item's page, with the item's date and notes; the item is taken out
    /// of its page. The page file stays if the change is undone.
    pub(super) fn convert_item(&mut self, item: &PageItem, name: &str) -> Task<Message> {
        let name = name.trim();
        if name.is_empty() {
            return Task::none();
        }
        let Some(doc_dir) = self.doc_dir(true) else { return Task::none() };
        let source = page_file(&doc_dir, &item.page);
        let Some(step) = self.steps_of(&source).into_iter().find(|s| s.text == item.item) else {
            self.message(format!("{} no longer lists the task: {}", item.page, item.item));
            return Task::none();
        };
        let title = tasks::with_date(&item.item, None);
        let mut notes = tasks::note_lines(&step.notes);
        if title != name {
            notes.insert(0, (0, title));
        }
        let today = Local::now().date_naive();
        let template = taskpage::made_task(markdown::page::strip_bom(TASK_TEMPLATE), pkm::due_date_of(&item.item));
        let template = taskpage::with_notes(&template, &notes);
        if let Err(e) = commands::new_page_file(&doc_dir, name, &template, today) {
            self.message(e);
            return Task::none();
        }
        let removal = PageChange::remove(&item.item);
        match self.change_page(&item.page, |_| Ok(vec![removal])) {
            Ok(edit) => self.change_map_with(vec![edit], |map, doc_dir| {
                tasks::delete_copies(map, doc_dir, item);
                tasks::give_home(map, doc_dir, &item.page);
                match tasks::page_node(map, doc_dir, &item.page) {
                    Some(at) => {
                        let node = map.add_child(at, name);
                        map.set_link_file(node, &page_file(doc_dir, name));
                    }
                    None => {
                        tasks::add_home(map, doc_dir, name);
                    }
                }
            }),
            Err(e) => self.message(format!("{e} The page {name} was made.")),
        }
        self.tasks.folded.remove(&Heading::Others);
        self.tasks.select_page = Some(name.into());
        self.read_pages()
    }
}

const NO_ITEM_TEXT: &str = "A task of a page is one line of at least 2 characters.";

/// The texts of the tasks of the map alone among `tasks`.
fn tasks_text<'a>(tasks: &'a [tasks::Task], nodes: &'a [NodeId]) -> impl Iterator<Item = &'a str> {
    tasks.iter().filter(|t| matches!(t.id, TaskId::Node(n) if nodes.contains(&n))).map(|t| t.text.as_str())
}

// --- Pages and the map together ---

impl App {
    /// Changes the Next Steps of a page: its open editors are saved before -
    /// unless the file was changed elsewhere too - and read it again after.
    fn change_page(
        &mut self,
        page: &str,
        changes: impl FnOnce(&str) -> Result<Vec<PageChange>, CannotChange>,
    ) -> Result<PageEdit, String> {
        let doc_dir = pkm::load_doc_dir(self.doc.as_ref().expect("a task has a map").map())?;
        let file = page_file(&doc_dir, page);
        self.change_page_file(&file, &doc_dir, changes)
    }

    pub(super) fn change_page_file(
        &mut self,
        file: &Path,
        doc_dir: &Path,
        changes: impl FnOnce(&str) -> Result<Vec<PageChange>, CannotChange>,
    ) -> Result<PageEdit, String> {
        let page = paths::file_stem(file);
        let editors = self.editors_of(file);
        if editors.iter().any(|id| self.editors[id].page.is_dirty() && self.editors[id].page.changed_on_disk()) {
            return Err(format!("{page} has unsaved changes in the editor and was changed by another program."));
        }
        self.save_editors_of(&[file.to_path_buf()])?;
        let (items, changes) = steps::change_page(file, doc_dir, changes)?;
        self.editors_reload(file);
        let state = markdown::page::read_page(file).ok().and_then(|text| taskpage::read(&text));
        self.tasks.page_changed(&page, items, state, &changes);
        Ok(PageEdit { file: file.to_path_buf(), changes })
    }

    /// Changes the map (given its document directory) along with the changes
    /// just made in pages, as one undo step.
    pub(super) fn change_map_with(&mut self, made: Vec<PageEdit>, change: impl FnOnce(&mut MindMap, &Path)) {
        let doc_dir = self.doc_dir(false).unwrap_or_default();
        if let Some(doc) = &mut self.doc {
            doc.change_with_pages(made, |map| change(map, &doc_dir));
        }
    }

    /// Makes changes in pages for an undo or a redo; those made. A page that
    /// can't take its changes is left as it is, and the user told.
    fn repeat_page_edits(&mut self, edits: Vec<PageEdit>) -> Vec<PageEdit> {
        let mut made = Vec::new();
        for PageEdit { file, changes } in edits {
            let result = match self.doc_dir(false) {
                Some(doc_dir) => self.change_page_file(&file, &doc_dir, |_| Ok(changes)),
                None => {
                    Err(format!("{} was left as it is: the document directory is missing.", paths::file_stem(&file)))
                }
            };
            made.extend(self.report(result));
        }
        made
    }

    /// Undo and Redo, of the map and of what went with it in pages.
    pub(super) fn undo_or_redo(&mut self, undo: bool) -> Task<Message> {
        let Some(doc) = &self.doc else { return Task::none() };
        let edits = if undo { doc.undo_pages() } else { doc.redo_pages() };
        let reads = !edits.is_empty();
        // It tells of the change taken back, and how to take it back.
        self.status.clear();
        let made = self.repeat_page_edits(edits);
        if let Some(doc) = &mut self.doc {
            if undo { doc.undo_with(made) } else { doc.redo_with(made) }
        }
        (self.tasks.select_new, self.tasks.reveal) = (true, true);
        if reads { self.read_pages() } else { Task::none() }
    }
}

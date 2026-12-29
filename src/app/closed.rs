//! Putting what is over out of sight: Show Archived & Done, Archive and
//! Unarchive, and the conversion of the folders `archive` of former versions.

use super::dialog::ConfirmAction;
use super::{App, MapMsg, Message, blocking};
use crate::markdown::page::read_page;
use crate::mindmap::{MindMap, NodeId};
use crate::pkm::closed::{self, ARCHIVED_KEY};
use crate::pkm::steps::{PageChange, PageEdit};
use crate::pkm::taskpage::{self, Status};
use crate::pkm::{self, DocType, TODO_NODE_NAME, front, migrate, next_steps, page_file, tasks};
use chrono::Local;
use iced::Task;
use std::collections::HashSet;
use std::path::Path;

/// The most names a question lists.
const MAX_NAMES: usize = 10;

impl App {
    /// Reads what the pages say about being over, for the map; unlike
    /// `read_pages` it changes nothing on the map.
    pub(super) fn read_states(&mut self) -> Task<Message> {
        let Some(snapshot) = self.doc_dir(false).and_then(|d| self.pages_snapshot(&d)) else { return Task::none() };
        let Some(doc) = &self.doc else { return Task::none() };
        let generation = doc.generation();
        let today = Local::now().date_naive();
        Task::perform(blocking(move || next_steps::compute(&snapshot, today)), move |update| {
            MapMsg::StatesRead(generation, Box::new(update)).into()
        })
    }

    pub(super) fn states_read(&mut self, generation: u64, update: &next_steps::Update) -> Task<Message> {
        let current = self.doc.as_ref().is_some_and(|d| d.generation() == generation);
        if current && update.page_edits >= self.tasks.page_edits {
            self.take_states(update);
            self.relayout();
        }
        Task::none()
    }

    /// Takes what was read of the pages, unless a later reading was taken.
    pub(super) fn take_states(&mut self, update: &next_steps::Update) {
        if update.read < self.tasks.read_taken {
            return;
        }
        self.tasks.read_taken = update.read;
        if let Some(doc) = &mut self.doc {
            doc.set_states(update.states.clone());
        }
        self.tasks.pages = Some(update.pages.clone());
        self.tasks.task_pages = update.task_pages.clone();
        self.tasks.pages_version += 1;
    }

    /// View > Show Archived & Done.
    pub(super) fn toggle_show_closed(&mut self) {
        if let Some(doc) = &mut self.doc {
            doc.set_show_closed(!doc.shows_closed());
        }
    }

    /// Archive, or with `on` false Unarchive, of the selected nodes.
    pub(super) fn archive_selection(&mut self, on: bool) -> Task<Message> {
        let Some(doc) = &self.doc else { return Task::none() };
        let nodes = doc.sorted_selection();
        self.archive_nodes(nodes, on, false)
    }

    /// Archive Task: of the pages of the selected task pages.
    pub(super) fn archive_tasks(&mut self) -> Task<Message> {
        let Some(doc_dir) = self.doc_dir(true) else { return Task::none() };
        let Some(doc) = &self.doc else { return Task::none() };
        let pages = self.tasks.selected().into_iter().filter_map(|t| t.page.clone());
        let nodes: Vec<NodeId> = pages.filter_map(|p| tasks::page_node(doc.map(), &doc_dir, &p)).collect();
        self.archive_nodes(nodes, true, false)
    }

    /// Marks the nodes with today, or takes the mark off: the page of a page
    /// node, else the node itself. One step to undo, with the pages.
    pub(super) fn archive_nodes(&mut self, nodes: Vec<NodeId>, on: bool, confirmed: bool) -> Task<Message> {
        let Some(doc_dir) = self.doc_dir(true) else { return Task::none() };
        let Some(doc) = &self.doc else { return Task::none() };
        let map = doc.map();
        let nodes: Vec<NodeId> = nodes.into_iter().filter(|&n| map.exists(n)).collect();
        if nodes.is_empty() {
            return Task::none();
        }
        // A page can be archived wherever its node is.
        let is_page = |n: NodeId| pkm::doc_type(map, n, &doc_dir) == Some(DocType::Page);
        if on && nodes.iter().any(|&n| !is_page(n) && !can_be_archived(map, n)) {
            self.message("root, config and ToDo cannot be archived.");
            return Task::none();
        }
        if on
            && !confirmed
            && let Some(question) = self.archive_question(&nodes, &doc_dir)
        {
            self.ask(question, ConfirmAction::Archive(nodes));
            return Task::none();
        }
        let Some(doc) = &self.doc else { return Task::none() };
        let map = doc.map();
        let (mut pages, mut marks, mut unmarks) = (Vec::<String>::new(), Vec::new(), Vec::new());
        for &node in &nodes {
            if pkm::doc_type(map, node, &doc_dir) == Some(DocType::Page) {
                let name = map.text(node);
                if !pages.contains(&name) {
                    pages.push(name);
                }
                if !on {
                    unmarks.push(node);
                }
            } else if on {
                marks.push(node);
            } else {
                unmarks.push(node);
            }
        }
        let day = taskpage::written(Local::now().date_naive());
        let to = on.then_some(day.as_str());
        let (made, failed) = self.mark_pages(&pages, &doc_dir, to);
        let archived_tasks: Vec<String> =
            pages.iter().filter(|p| on && !failed.contains(*p) && is_task_page(&doc_dir, p)).cloned().collect();
        let count = made.len() + marks.len() + unmarks.iter().filter(|&&n| is_marked(self, n)).count();
        if count == 0 {
            return Task::none();
        }
        self.change_map_with(made, |map, doc_dir| {
            marks.iter().for_each(|&n| map.set_attribute(n, ARCHIVED_KEY, to));
            unmarks.iter().for_each(|&n| map.set_attribute(n, ARCHIVED_KEY, None));
            archived_tasks.iter().for_each(|page| drop_todo_nodes(map, doc_dir, page));
        });
        let verb = if on { "archived" } else { "unarchived" };
        self.status.set(format!("{verb} (Ctrl+Z takes it back)"));
        if !on {
            self.tell_what_still_hides(&nodes);
        }
        if self.tasks.shown { self.read_pages() } else { self.read_states() }
    }

    /// Writes (or with no `to` removes) `archived` in the pages, where that
    /// changes them; the edits made, and the pages that could not be changed.
    fn mark_pages(&mut self, pages: &[String], doc_dir: &Path, to: Option<&str>) -> (Vec<PageEdit>, HashSet<String>) {
        let (mut made, mut failed) = (Vec::new(), HashSet::new());
        for name in pages {
            let file = page_file(doc_dir, name);
            let from = read_page(&file).ok().and_then(|text| front::get(&text, ARCHIVED_KEY));
            let is_archived = from.as_deref().is_some_and(closed::is_set);
            if is_archived == to.is_some() {
                continue;
            }
            let change = PageChange::front(ARCHIVED_KEY, from.as_deref(), to);
            match self.change_page_file(&file, doc_dir, |_| Ok(vec![change])) {
                Ok(edit) => made.push(edit),
                Err(e) => {
                    failed.insert(name.clone());
                    self.message(e);
                }
            }
        }
        (made, failed)
    }

    /// The question before what has open tasks below is archived, or takes a
    /// task page with notes out of ToDo. None without either.
    fn archive_question(&self, nodes: &[NodeId], doc_dir: &Path) -> Option<String> {
        let map = self.doc.as_ref()?.map();
        let mut open: Vec<String> = Vec::new();
        let mut tasks_archived: Vec<String> = Vec::new();
        for &top in nodes {
            for node in map.preorder(top) {
                if pkm::doc_type(map, node, doc_dir) != Some(DocType::Page) {
                    continue;
                }
                let name = map.text(node);
                if node == top && is_task_page(doc_dir, &name) {
                    tasks_archived.push(name.clone());
                }
                // Read now, so that nothing written since the last reading is
                // missed; an archived page has no tasks.
                let file = page_file(doc_dir, &name);
                let Ok(text) = read_page(&file) else { continue };
                let state = closed::read_state(&text);
                if state.archived {
                    continue;
                }
                if node != top && state.task == Some(Status::Open) && !open.contains(&name) {
                    open.push(name);
                }
                for step in self.steps_of(&file) {
                    if !open.contains(&step.text) {
                        open.push(step.text);
                    }
                }
            }
        }
        let lost = notes_in_todo(map, doc_dir, &tasks_archived);
        if open.is_empty() && lost.is_empty() {
            return None;
        }
        let what = match nodes {
            [one] => format!("\"{}\"", map.text(*one)),
            _ => format!("{} nodes", nodes.len()),
        };
        let mut question = format!("Archive {what}?");
        if !open.is_empty() {
            question.push_str(&format!(" These tasks are still open:\n\n{}", listed(&open)));
        }
        if !lost.is_empty() {
            question.push_str(&format!("\n\nThese notes in ToDo are deleted:\n\n{}", listed(&lost)));
        }
        Some(question)
    }

    /// After Unarchive: says what keeps a node out of sight all the same.
    fn tell_what_still_hides(&mut self, nodes: &[NodeId]) {
        let Some(doc) = &self.doc else { return };
        let map = doc.map();
        let above = nodes.iter().flat_map(|&n| map.ancestors(n)).find(|&a| {
            closed::is_archive_folder(map, a) || map.attribute(a, ARCHIVED_KEY).is_some_and(|v| closed::is_set(&v))
        });
        if let Some(above) = above {
            self.status.set(format!("still below what is archived: {}", map.text(above)));
        }
    }

    /// Migrate > Convert archive Folders.
    pub(super) fn convert_archive_folders(&mut self, confirmed: bool) -> Task<Message> {
        let Some(doc_dir) = self.doc_dir(true) else { return Task::none() };
        let Some(doc) = &self.doc else { return Task::none() };
        let plan = migrate::plan_archive_folders(doc.map(), &doc_dir);
        if plan.is_empty() {
            self.message("no archive folder to convert.");
            return Task::none();
        }
        let tasks_marked: Vec<String> =
            plan.pages.iter().map(|(_, name)| name.clone()).filter(|p| is_task_page(&doc_dir, p)).collect();
        if !confirmed {
            let question = format!(
                "Convert the archive folders?\n\n    folders to take apart: {}\n    folders with a link or a note, marked and kept: {}\n    pages that get `archived` in their front \
                 matter: {}\n    other nodes that get the attribute: {}\n\nWhat the folders hold takes their places. \
                 Ctrl+Z takes it back.",
                plan.folders.len(),
                plan.kept.len(),
                plan.pages.len(),
                plan.nodes.len()
            );
            let lost = notes_in_todo(doc.map(), &doc_dir, &tasks_marked);
            let question = match lost.as_slice() {
                [] => question,
                lost => format!("{question}\n\nThese notes in ToDo are deleted:\n\n{}", listed(lost)),
            };
            self.ask(question, ConfirmAction::ConvertArchiveFolders);
            return Task::none();
        }
        let day = taskpage::written(Local::now().date_naive());
        let names: Vec<String> = plan.pages.iter().map(|(_, name)| name.clone()).collect();
        let (made, failed) = self.mark_pages(&names, &doc_dir, Some(&day));
        let left: HashSet<NodeId> =
            plan.pages.iter().filter(|(_, name)| failed.contains(name)).map(|(node, _)| *node).collect();
        self.change_map_with(made, |map, doc_dir| {
            migrate::apply_archive_folders(map, &plan, &day, &left);
            let marked = tasks_marked.iter().filter(|p| !failed.contains(*p));
            marked.for_each(|page| drop_todo_nodes(map, doc_dir, page));
        });
        let folders = plan.folders.len() + plan.kept.len();
        self.status.set(format!("converted {folders} archive folders (Ctrl+Z takes it back)"));
        if self.tasks.shown { self.read_pages() } else { self.read_states() }
    }
}

fn is_marked(app: &App, node: NodeId) -> bool {
    app.doc.as_ref().is_some_and(|d| d.map().attribute(node, ARCHIVED_KEY).is_some())
}

/// Whether the node is one the application keeps its own things in.
fn can_be_archived(map: &MindMap, node: NodeId) -> bool {
    let special =
        |n: NodeId| map.parent(n) == Some(map.root()) && [TODO_NODE_NAME, "config"].contains(&map.text(n).as_str());
    node != map.root() && !std::iter::once(node).chain(map.ancestors(node)).any(special)
}

fn is_task_page(doc_dir: &Path, name: &str) -> bool {
    read_page(&page_file(doc_dir, name)).is_ok_and(|text| taskpage::read(&text).is_some())
}

fn listed(lines: &[String]) -> String {
    let mut listed: Vec<String> = lines.iter().take(MAX_NAMES).map(|line| format!("    {line}")).collect();
    if lines.len() > MAX_NAMES {
        listed.push(format!("    ... ({} more)", lines.len() - MAX_NAMES));
    }
    listed.join("\n")
}

/// The nodes of the task page in ToDo, at any depth.
fn todo_nodes(map: &MindMap, doc_dir: &Path, page: &str) -> Vec<NodeId> {
    let Some(todo) = map.find_child_by_text(map.root(), TODO_NODE_NAME) else { return Vec::new() };
    map.preorder(todo)
        .into_iter()
        .skip(1)
        .filter(|&n| map.text(n) == page && pkm::doc_type(map, n, doc_dir) == Some(DocType::Page))
        .collect()
}

/// What is deleted with the ToDo nodes of these task pages.
fn notes_in_todo(map: &MindMap, doc_dir: &Path, pages: &[String]) -> Vec<String> {
    let nodes = pages.iter().flat_map(|page| todo_nodes(map, doc_dir, page));
    nodes.flat_map(|n| tasks::lost_below(map, n, Some(doc_dir))).map(|(_, text)| text).collect()
}

/// Takes the archived task page out of ToDo.
fn drop_todo_nodes(map: &mut MindMap, doc_dir: &Path, page: &str) {
    for node in todo_nodes(map, doc_dir, page) {
        tasks::drop_from_todo(map, Some(doc_dir), node);
    }
}

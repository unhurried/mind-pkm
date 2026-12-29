//! The tasks of the Tasks view: the lists made from the map and the pages'
//! Next Steps, and the changes of the map that go with a change of a task.
//!
//! A task of a page is an item of its Next Steps; the map holds copies of it:
//! under root > ToDo (`<item> (<page>)`, linking the page), under its Due
//! Today and Past Due, and among the children of the page's node. The page's
//! line is the original (see `steps`), so a change is made there first.

use super::next_steps::{PageSteps, TaskPage};
use super::steps::Step;
use super::taskpage::{self, Status};
use super::{
    DATE_FORMAT, DUE_TODAY_NODE_NAME, DocType, PAST_DUE_NODE_NAME, TASKS_NODE_NAME, TODO_NODE_NAME, doc_type,
    due_date_of, linked_file, page_file, page_name_of, todo_item_suffix, todo_item_text,
};
use crate::markdown::page::read_page;
use crate::mindmap::{ICON_CHECKMARK, MindMap, NodeId};
use crate::paths;
use chrono::NaiveDate;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// The length of a date at the start of a task, `yy/MM/dd`.
const DATE_LENGTH: usize = 8;

/// An item of a page's Next Steps.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PageItem {
    pub page: String,
    pub item: String,
}

/// What a task is known by, whatever changes around it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TaskId {
    /// A node below root > ToDo.
    Node(NodeId),
    /// An item of a page, in the list of all Next Steps.
    Item(PageItem),
    /// A task page, by its name, outside root > ToDo.
    Page(String),
}

/// What a section of a list is headed with.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Heading {
    ToDo,
    DueToday,
    PastDue,
    /// What is in none of the sections above: the Next Steps items and task
    /// pages that are not in ToDo.
    Others,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub heading: Heading,
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub id: TaskId,
    /// The date it starts with, as written and as a date.
    pub due: Option<(String, NaiveDate)>,
    /// Without the date and the name of the page.
    pub text: String,
    /// The item it is, or is a copy of; None for a task of the map alone.
    pub origin: Option<PageItem>,
    /// The page it belongs to: that of its item, or the one its node links.
    pub page: Option<String>,
    /// Whether Open has something to open.
    pub opens: bool,
    /// Has the checkmark icon.
    pub checked: bool,
    /// Is a direct child of root > ToDo, or has a copy there.
    pub in_todo: bool,
    /// Set when it is a task page: the page `page` is the task itself.
    pub task_page: Option<TaskPageRef>,
}

/// What a task that is a page knows of itself.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskPageRef {
    pub status: Status,
    /// The page its node is below.
    pub parent: Option<String>,
}

/// Where tasks of root > ToDo are moved to among each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveTo {
    Top,
    Up,
    Down,
    Before(NodeId),
    After(NodeId),
}

/// The columns a tab counts for in the indentation of notes.
const NOTE_TAB_WIDTH: usize = 4;

const NO_TODO_NODE: &str = "ToDo node is missing.";

impl Task {
    /// The task of a node below root > ToDo.
    fn of_node(map: &MindMap, id: NodeId, doc_dir: Option<&Path>, in_todo: bool, pages: &TaskPages) -> Task {
        let origin = doc_dir.and_then(|d| origin_of(map, id, d));
        let text = map.text(id);
        let page = origin.as_ref().map(|o| o.page.clone()).or_else(|| page_linked(map, id, doc_dir?));
        // A task page put into ToDo: its date and state are the page's.
        let task_page = origin.is_none().then(|| page.as_ref().and_then(|p| pages.get(p.as_str()))).flatten();
        let (due, text) = match task_page {
            Some(tp) => (tp.state.due.clone(), text),
            None => split_date(origin.as_ref().map_or(&text, |o| &o.item)),
        };
        Task {
            id: TaskId::Node(id),
            due,
            text,
            page,
            task_page: task_page.map(|tp| TaskPageRef { status: tp.state.status, parent: tp.parent.clone() }),
            opens: linked_file(map, id).is_some() || (map.link(id).is_some() && map.link_node(id).is_none()),
            origin,
            checked: map.has_icon(id, ICON_CHECKMARK) || task_page.is_some_and(|tp| !tp.state.status.is_open()),
            in_todo,
        }
    }

    /// The task of a task page, listed by its name.
    fn of_page(tp: &TaskPage) -> Task {
        Task {
            id: TaskId::Page(tp.name.clone()),
            due: tp.state.due.clone(),
            text: tp.name.clone(),
            origin: None,
            page: Some(tp.name.clone()),
            opens: true,
            checked: !tp.state.status.is_open(),
            in_todo: tp.in_todo,
            task_page: Some(TaskPageRef { status: tp.state.status, parent: tp.parent.clone() }),
        }
    }
}

/// The task pages by name.
type TaskPages<'a> = HashMap<&'a str, &'a TaskPage>;

fn by_name(task_pages: &[TaskPage]) -> TaskPages<'_> {
    task_pages.iter().map(|t| (t.name.as_str(), t)).collect()
}

/// The page of the document directory a node links, directly or through
/// another node.
fn page_linked(map: &MindMap, id: NodeId, doc_dir: &Path) -> Option<String> {
    let file = linked_file(map, id)?;
    let page = page_name_of(&file)?;
    paths::same_file(&file, &page_file(doc_dir, &page)).then_some(page)
}

/// The notes of an item as they are read: without their list markers and
/// blank lines, each with its depth by its indentation.
pub fn note_lines(notes: &[String]) -> Vec<(usize, String)> {
    let mut indents: Vec<usize> = Vec::new();
    let lines = notes.iter().filter(|l| !l.trim().is_empty());
    lines
        .map(|line| {
            let text = line.trim_start();
            let indent =
                line[..line.len() - text.len()].chars().map(|c| if c == '\t' { NOTE_TAB_WIDTH } else { 1 }).sum();
            while indents.last().is_some_and(|&i| i >= indent) {
                indents.pop();
            }
            indents.push(indent);
            let text = text.strip_prefix("* ").or_else(|| text.strip_prefix("- ")).unwrap_or(text);
            (indents.len() - 1, text.trim_end().to_string())
        })
        .collect()
}

fn todo_node(map: &MindMap) -> Option<NodeId> {
    map.find_child_by_text(map.root(), TODO_NODE_NAME)
}

/// Whether the node, a child of root > ToDo, is its Due Today or Past Due.
fn is_collection(map: &MindMap, id: NodeId) -> bool {
    [DUE_TODAY_NODE_NAME, PAST_DUE_NODE_NAME].contains(&map.text_ref(id).as_ref())
}

/// The date a task's text starts with, and the text after it.
fn split_date(text: &str) -> (Option<(String, NaiveDate)>, String) {
    match due_date_of(text) {
        Some(date) => (Some((text[..DATE_LENGTH].to_string(), date)), text[DATE_LENGTH..].trim_start().to_string()),
        None => (None, text.to_string()),
    }
}

/// The sections of the list of tasks: Past Due, Due Today and ToDo (when the
/// map has a ToDo node), then Others (once the pages are read, and when it
/// has tasks). Open task pages that are due join the collections of the map
/// (those in ToDo are in its section already); done and cancelled task pages
/// are listed in Others only with `show_done`.
pub fn task_list(
    map: &MindMap,
    doc_dir: Option<&Path>,
    pages: Option<&[PageSteps]>,
    task_pages: &[TaskPage],
    show_done: bool,
    today: NaiveDate,
) -> Vec<Section> {
    let mut sections = todo_sections(map, doc_dir, task_pages, today);
    if let Some(pages) = pages {
        let tasks = others(map, doc_dir, pages, task_pages, show_done, today);
        if !tasks.is_empty() {
            sections.push(Section { heading: Heading::Others, tasks });
        }
    }
    sections
}

/// ToDo, Due Today and Past Due; none when the map has no ToDo node.
fn todo_sections(map: &MindMap, doc_dir: Option<&Path>, task_pages: &[TaskPage], today: NaiveDate) -> Vec<Section> {
    let Some(todo) = todo_node(map) else { return Vec::new() };
    let pages = by_name(task_pages);
    let tasks = |nodes: Vec<NodeId>, in_todo| -> Vec<Task> {
        nodes.into_iter().map(|n| Task::of_node(map, n, doc_dir, in_todo, &pages)).collect()
    };
    let collection = |name| map.find_child_by_text(todo, name).map_or_else(Vec::new, |n| tasks(map.children(n), false));
    let own = map.children(todo).into_iter().filter(|&n| !is_collection(map, n)).collect();
    let due = |wanted: fn(NaiveDate, NaiveDate) -> bool| {
        let open = task_pages.iter().filter(|t| t.state.status.is_open() && !t.in_todo);
        open.filter(move |t| t.state.due.as_ref().is_some_and(|(_, d)| wanted(*d, today))).map(Task::of_page)
    };
    let mut past_due = collection(PAST_DUE_NODE_NAME);
    past_due.extend(due(|d, today| d < today));
    // Newest first; the sort is stable, so the nodes of the map keep their order.
    past_due.sort_by_key(|t| std::cmp::Reverse(t.due.as_ref().map(|d| d.1)));
    let mut due_today = collection(DUE_TODAY_NODE_NAME);
    due_today.extend(due(|d, today| d == today));
    vec![
        Section { heading: Heading::ToDo, tasks: tasks(own, true) },
        Section { heading: Heading::DueToday, tasks: due_today },
        Section { heading: Heading::PastDue, tasks: past_due },
    ]
}

/// The items that have a copy among the direct children of root > ToDo.
fn items_in_todo(map: &MindMap, doc_dir: &Path) -> HashSet<PageItem> {
    let nodes = todo_node(map).map_or_else(Vec::new, |t| map.children(t));
    nodes.into_iter().filter_map(|n| origin_of(map, n, doc_dir)).collect()
}

/// The items that have a copy below root > ToDo, in a collection or not.
fn items_below_todo(map: &MindMap, doc_dir: &Path) -> HashSet<PageItem> {
    let Some(todo) = todo_node(map) else { return HashSet::new() };
    let nodes =
        map.children(todo).into_iter().flat_map(|n| if is_collection(map, n) { map.children(n) } else { vec![n] });
    nodes.filter_map(|n| origin_of(map, n, doc_dir)).collect()
}

/// The tasks of Others: the items of each page and the task pages below its
/// node, then the task pages below no page; without those that are in an
/// earlier section.
fn others(
    map: &MindMap,
    doc_dir: Option<&Path>,
    pages: &[PageSteps],
    task_pages: &[TaskPage],
    show_done: bool,
    today: NaiveDate,
) -> Vec<Task> {
    let below_todo = doc_dir.map(|d| items_below_todo(map, d)).unwrap_or_default();
    let listed = |t: &&TaskPage| {
        let due_by_today = t.state.status.is_open() && t.state.due.as_ref().is_some_and(|(_, d)| *d <= today);
        (show_done || t.state.status.is_open()) && !t.in_todo && !due_by_today
    };
    let item = |p: &PageSteps, step: &Step| {
        let origin = PageItem { page: p.page.clone(), item: step.text.clone() };
        let (due, text) = split_date(&step.text);
        Task {
            id: TaskId::Item(origin.clone()),
            due,
            text,
            in_todo: false,
            origin: Some(origin),
            page: Some(p.page.clone()),
            opens: true,
            checked: false,
            task_page: None,
        }
    };
    let mut tasks = Vec::new();
    for p in pages {
        let items = p.items.iter().map(|step| item(p, step));
        tasks.extend(items.filter(|t| t.origin.as_ref().is_some_and(|o| !below_todo.contains(o))));
        let below = task_pages.iter().filter(listed).filter(|t| t.parent.as_deref() == Some(p.page.as_str()));
        tasks.extend(below.map(Task::of_page));
    }
    tasks.extend(task_pages.iter().filter(listed).filter(|t| t.parent.is_none()).map(Task::of_page));
    tasks
}

/// The item of a page the node is a copy of: `<item> (<page>)` linking
/// `<docDir>/<page>.md`.
pub fn origin_of(map: &MindMap, id: NodeId, doc_dir: &Path) -> Option<PageItem> {
    let file = map.link_file(id)?;
    let page = page_name_of(&file)?;
    let item = map.text_ref(id).strip_suffix(&todo_item_suffix(&page))?.to_string();
    paths::same_file(&file, &page_file(doc_dir, &page)).then_some(PageItem { page, item })
}

/// The copies of an item under root > ToDo, with whether each is in one of
/// the collections there.
fn copies_in_todo(map: &MindMap, doc_dir: &Path, item: &PageItem) -> Vec<(NodeId, bool)> {
    let Some(todo) = todo_node(map) else { return Vec::new() };
    let mut nodes = Vec::new();
    for n in map.children(todo) {
        if is_collection(map, n) {
            nodes.extend(map.children(n).into_iter().map(|c| (c, true)));
        } else {
            nodes.push((n, false));
        }
    }
    nodes.retain(|&(n, _)| origin_of(map, n, doc_dir).as_ref() == Some(item));
    nodes
}

/// The nodes that stand for the page, in the order of the map.
fn page_nodes<'a>(map: &'a MindMap, doc_dir: &'a Path, page: &'a str) -> impl Iterator<Item = NodeId> + 'a {
    map.preorder(map.root())
        .into_iter()
        .filter(move |&n| map.text_ref(n) == page && doc_type(map, n, doc_dir) == Some(DocType::Page))
}

/// Takes the copies of an item in ToDo off the map.
pub fn delete_copies(map: &mut MindMap, doc_dir: &Path, item: &PageItem) {
    for (n, _) in copies_in_todo(map, doc_dir, item) {
        drop_from_todo(map, Some(doc_dir), n);
    }
}

/// Changes the text of the copies of an item, which stay where they are;
/// only those in Due Today and Past Due go when the new date isn't theirs.
pub fn reword_copies(map: &mut MindMap, doc_dir: &Path, item: &PageItem, new: &str, today: NaiveDate) {
    let due = due_date_of(new);
    for (n, collected) in copies_in_todo(map, doc_dir, item) {
        let collection = map.parent(n).filter(|_| collected).map(|p| map.text(p));
        let fits = match collection.as_deref() {
            Some(DUE_TODAY_NODE_NAME) => due == Some(today),
            Some(_) => due.is_some_and(|d| d < today),
            None => true,
        };
        if fits {
            map.set_text(n, &todo_item_text(new, &item.page));
        } else {
            drop_from_todo(map, Some(doc_dir), n);
        }
    }
}

/// Puts items of pages at the top of root > ToDo, in order, but those there
/// already. Returns the new nodes.
pub fn add_to_todo(map: &mut MindMap, doc_dir: &Path, items: &[PageItem]) -> Result<Vec<NodeId>, String> {
    let todo = todo_node(map).ok_or(NO_TODO_NODE)?;
    let there = items_in_todo(map, doc_dir);
    let mut added = Vec::new();
    for item in items.iter().filter(|i| !there.contains(i)) {
        // In ToDo itself it is no longer listed in a collection.
        for (n, _) in copies_in_todo(map, doc_dir, item) {
            drop_from_todo(map, Some(doc_dir), n);
        }
        let n = map.create_child(todo, Some(added.len()));
        map.set_text(n, &todo_item_text(&item.item, &item.page));
        map.set_link_file(n, &page_file(doc_dir, &item.page));
        added.push(n);
    }
    Ok(added)
}

/// Puts task pages at the top of root > ToDo, in order, as nodes named like the
/// page and linking it, but those there already. Returns the new nodes.
pub fn add_pages_to_todo(map: &mut MindMap, doc_dir: &Path, names: &[String]) -> Result<Vec<NodeId>, String> {
    let todo = todo_node(map).ok_or(NO_TODO_NODE)?;
    let there: HashSet<String> =
        map.children(todo).into_iter().filter_map(|n| map.link_file(n)).map(|f| paths::key(&f)).collect();
    let mut added = Vec::new();
    for name in names.iter().filter(|n| !there.contains(&paths::key(&page_file(doc_dir, n)))) {
        let n = map.create_child(todo, Some(added.len()));
        map.set_text(n, name);
        map.set_link_file(n, &page_file(doc_dir, name));
        added.push(n);
    }
    Ok(added)
}

/// Adds a task of the map alone at the top of root > ToDo.
pub fn new_task(map: &mut MindMap, text: &str) -> Result<NodeId, String> {
    let todo = todo_node(map).ok_or(NO_TODO_NODE)?;
    let n = map.create_child(todo, Some(0));
    map.set_text(n, text);
    Ok(n)
}

/// Moves tasks of root > ToDo among each other, keeping their order; Due
/// Today and Past Due stay where they are among the children (but below a
/// task moved to the top).
pub fn move_tasks(map: &mut MindMap, nodes: &[NodeId], to: MoveTo) {
    let Some(todo) = todo_node(map) else { return };
    let children = map.children(todo);
    let mut order: Vec<NodeId> = children.iter().copied().filter(|&n| !is_collection(map, n)).collect();
    let moved: Vec<NodeId> = order.iter().copied().filter(|n| nodes.contains(n)).collect();
    let is_moved = |n: &NodeId| moved.contains(n);
    match to {
        MoveTo::Top => {
            let rest = children.iter().copied().filter(|n| !is_moved(n));
            let all: Vec<NodeId> = moved.iter().copied().chain(rest).collect();
            return reorder(map, todo, &all);
        }
        MoveTo::Up => {
            for i in 1..order.len() {
                if is_moved(&order[i]) && !is_moved(&order[i - 1]) {
                    order.swap(i, i - 1);
                }
            }
        }
        MoveTo::Down => {
            for i in (1..order.len()).rev() {
                if is_moved(&order[i - 1]) && !is_moved(&order[i]) {
                    order.swap(i, i - 1);
                }
            }
        }
        MoveTo::Before(target) | MoveTo::After(target) => {
            if is_moved(&target) || !order.contains(&target) {
                return;
            }
            order.retain(|n| !is_moved(n));
            let at = order.iter().position(|&n| n == target).expect("kept") + usize::from(to == MoveTo::After(target));
            order.splice(at..at, moved.iter().copied());
        }
    }
    let mut tasks = order.into_iter();
    let all: Vec<NodeId> = children
        .iter()
        .map(|&n| if is_collection(map, n) { n } else { tasks.next().expect("as many tasks as before") })
        .collect();
    reorder(map, todo, &all);
}

/// Puts the children of `parent` in the order given, touching only those
/// that are not in place.
fn reorder(map: &mut MindMap, parent: NodeId, order: &[NodeId]) {
    for (i, &n) in order.iter().enumerate() {
        if map.index_in_parent(n) != Some(i) {
            map.move_node(n, parent, Some(i));
        }
    }
}

/// The node of the page `page`, for showing it on the map: one outside root
/// > ToDo if there is one.
pub fn page_node(map: &MindMap, doc_dir: &Path, page: &str) -> Option<NodeId> {
    let todo = todo_node(map);
    let nodes: Vec<NodeId> = page_nodes(map, doc_dir, page).collect();
    let outside = nodes.iter().find(|&&n| todo.is_none_or(|t| !map.is_ancestor(t, n)));
    outside.or(nodes.first()).copied()
}

/// Whether the node is in ToDo and all that the map has left of a task page
/// outside it: deleting it would lose the task.
fn is_last_of_task(map: &MindMap, doc_dir: &Path, id: NodeId) -> bool {
    let Some(todo) = todo_node(map) else { return false };
    if !map.is_ancestor(todo, id) || doc_type(map, id, doc_dir) != Some(DocType::Page) {
        return false;
    }
    let name = map.text(id);
    if !page_nodes(map, doc_dir, &name).all(|n| map.is_ancestor(todo, n)) {
        return false;
    }
    let text = paths::resolve_inside(&page_file(doc_dir, &name), doc_dir).and_then(|file| read_page(&file));
    text.is_ok_and(|text| taskpage::read(&text).is_some())
}

/// Whether deleting the node with what is below it would lose a task page.
pub fn holds_last_of_task(map: &MindMap, doc_dir: &Path, id: NodeId) -> bool {
    map.preorder(id).into_iter().any(|n| is_last_of_task(map, doc_dir, n))
}

/// Deletes a node of ToDo with what is below it, but for the nodes that are all
/// that is left of a task page: those are moved below root > Tasks, with their
/// children.
pub fn drop_from_todo(map: &mut MindMap, doc_dir: Option<&Path>, id: NodeId) {
    if !map.exists(id) {
        return;
    }
    if doc_dir.is_some_and(|dir| is_last_of_task(map, dir, id)) {
        let tasks = tasks_node(map);
        map.move_node(id, tasks, None);
        return;
    }
    for child in map.children(id) {
        drop_from_todo(map, doc_dir, child);
    }
    map.delete(id);
}

/// The texts `drop_from_todo` deletes below the node, with their depth.
pub fn lost_below(map: &MindMap, id: NodeId, doc_dir: Option<&Path>) -> Vec<(usize, String)> {
    let kept = |n| doc_dir.is_some_and(|dir| is_last_of_task(map, dir, n));
    let mut lost = Vec::new();
    let mut stack: Vec<(usize, NodeId)> = Vec::new();
    let push = |stack: &mut Vec<(usize, NodeId)>, depth, of| {
        stack.extend(map.children(of).into_iter().rev().map(|c| (depth, c)));
    };
    if !kept(id) {
        push(&mut stack, 0, id);
    }
    while let Some((depth, n)) = stack.pop() {
        if !kept(n) {
            lost.push((depth, map.text(n)));
            push(&mut stack, depth + 1, n);
        }
    }
    lost
}

/// root > Tasks, made when missing.
fn tasks_node(map: &mut MindMap) -> NodeId {
    let root = map.root();
    map.find_child_by_text(root, TASKS_NODE_NAME).unwrap_or_else(|| map.add_child(root, TASKS_NODE_NAME))
}

/// Adds a node of the page below root > Tasks.
pub fn add_home(map: &mut MindMap, doc_dir: &Path, page: &str) -> NodeId {
    let tasks = tasks_node(map);
    let node = map.add_child(tasks, page);
    map.set_link_file(node, &page_file(doc_dir, page));
    node
}

/// Gives a page whose nodes are all in root > ToDo one below root > Tasks, so
/// that it stays on the map without its ToDo node.
pub fn give_home(map: &mut MindMap, doc_dir: &Path, page: &str) {
    let todo = todo_node(map);
    if page_node(map, doc_dir, page).is_some_and(|n| todo.is_some_and(|t| map.is_ancestor(t, n))) {
        add_home(map, doc_dir, page);
    }
}

/// What is below the copies of an item under root > ToDo, and is deleted
/// with them.
pub fn children_of_copies(map: &MindMap, doc_dir: &Path, item: &PageItem) -> Vec<(usize, String)> {
    copies_in_todo(map, doc_dir, item).into_iter().flat_map(|(n, _)| lost_below(map, n, Some(doc_dir))).collect()
}

/// A page name made of a task's text: reserved characters become spaces, and
/// the name is not longer than a page name should be.
pub fn page_name_for(text: &str) -> String {
    const MAX_CHARS: usize = 80;
    let cleaned: String =
        text.chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { ' ' } else { c }).collect();
    cleaned.trim().chars().take(MAX_CHARS).collect::<String>().trim().to_string()
}

/// The date an answer names: `yy/MM/dd`, a day there is.
pub fn parse_date(text: &str) -> Option<NaiveDate> {
    let text = text.trim();
    // `due_date_of` takes a day past the end of its month as the last one.
    due_date_of(text).filter(|d| d.format(DATE_FORMAT).to_string() == text)
}

/// The task's text with `date` in front, in place of the date there.
pub fn with_date(text: &str, date: Option<NaiveDate>) -> String {
    let (_, text) = split_date(text);
    match date {
        Some(date) => format!("{} {text}", date.format(DATE_FORMAT)),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::super::next_steps;
    use super::super::taskpage::TaskState;
    use super::super::testutil::Fixture;
    use super::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2024, 5, 10).unwrap()
    }

    fn item(page: &str, item: &str) -> PageItem {
        PageItem { page: page.into(), item: item.into() }
    }

    /// A page with these Next Steps, and its node below the root.
    fn page(f: &mut Fixture, name: &str, items: &[&str]) -> NodeId {
        let lines: String = items.iter().map(|i| format!("* {i}\n")).collect();
        f.write_page(name, &format!("### Next Steps\n\n{lines}"));
        let root = f.map.root();
        f.add_page_node(root, name)
    }

    /// `<text> (<page>)` linking the page, below `parent`.
    fn copy(f: &mut Fixture, parent: NodeId, text: &str, page: &str) -> NodeId {
        let n = f.add_page_node(parent, page);
        f.map.set_text(n, &todo_item_text(text, page));
        n
    }

    fn refresh(f: &mut Fixture) -> Vec<PageSteps> {
        let update = next_steps::compute(&next_steps::snapshot(&f.map, &f.doc_dir), today());
        next_steps::apply(&mut f.map, &update);
        update.pages
    }

    fn headings(sections: &[Section]) -> Vec<(Heading, usize)> {
        sections.iter().map(|s| (s.heading.clone(), s.tasks.len())).collect()
    }

    fn texts(section: &Section) -> Vec<&str> {
        section.tasks.iter().map(|t| t.text.as_str()).collect()
    }

    fn todo_texts(f: &Fixture) -> Vec<String> {
        let due = [DUE_TODAY_NODE_NAME, PAST_DUE_NODE_NAME];
        f.texts(f.todo).into_iter().filter(|t| !due.contains(&t.as_str())).collect()
    }

    #[test]
    fn the_todo_list_has_its_three_sections_in_order() {
        let mut f = Fixture::new();
        page(&mut f, "P", &["step A", "24/05/09 pay the bill", "24/05/01 late"]);
        let todo = f.todo;
        copy(&mut f, todo, "step A", "P");
        f.add_child(todo, "call the bank");
        copy(&mut f, todo, "24/05/01 late", "P");
        refresh(&mut f);
        let list = task_list(&f.map, Some(&f.doc_dir), None, &[], false, today());
        assert_eq!(headings(&list), [(Heading::ToDo, 3), (Heading::DueToday, 0), (Heading::PastDue, 1)]);
        // The overdue item in ToDo is listed there, at its place.
        assert_eq!(texts(&list[0]), ["step A", "call the bank", "late"]);
        let [past, step, bank] = [&list[2].tasks[0], &list[0].tasks[0], &list[0].tasks[1]];
        assert_eq!(past.due, Some(("24/05/09".into(), NaiveDate::from_ymd_opt(2024, 5, 9).unwrap())));
        assert_eq!(
            (past.text.as_str(), past.origin.clone()),
            ("pay the bill", Some(item("P", "24/05/09 pay the bill")))
        );
        assert!(!past.in_todo && step.in_todo && past.opens);
        assert_eq!((&bank.due, &bank.origin, bank.opens), (&None, &None, false));
    }

    #[test]
    fn a_map_without_todo_has_no_todo_sections() {
        assert_eq!(task_list(&MindMap::new("root"), None, None, &[], false, today()), []);
        // Others is there once the pages are read, if it has tasks.
        let pages = [PageSteps { page: "P".into(), items: vec![Step { text: "step A".into(), notes: Vec::new() }] }];
        let list = task_list(&MindMap::new("root"), None, Some(&pages), &[], false, today());
        assert_eq!(headings(&list), [(Heading::Others, 1)]);
        assert_eq!(task_list(&MindMap::new("root"), None, Some(&[]), &[], false, today()), []);
    }

    #[test]
    fn a_todo_row_shows_the_checkmark() {
        let mut f = Fixture::new();
        let todo = f.todo;
        let a = f.add_child(todo, "a");
        let a1 = f.add_child(a, "a1");
        f.add_child(a1, "a11");
        f.add_child(a, "a2");
        f.map.add_icon(a, ICON_CHECKMARK);
        let list = task_list(&f.map, None, None, &[], false, today());
        let task = &list[0].tasks[0];
        assert!(task.checked);
    }

    #[test]
    fn only_a_copy_of_an_item_has_an_origin() {
        let mut f = Fixture::new();
        let node = page(&mut f, "P", &["step A"]);
        let todo = f.todo;
        let dir = f.doc_dir.clone();
        let good = copy(&mut f, todo, "step A", "P");
        assert_eq!(origin_of(&f.map, good, &dir), Some(item("P", "step A")));
        // Its text doesn't name the page it links.
        let other = copy(&mut f, todo, "step A", "P");
        f.map.set_text(other, "step A (Q)");
        // It links a file outside the document directory.
        let outside = f.add_child(todo, "read it (notes)");
        let file = f.dir.path().join("notes.md");
        f.map.set_link_file(outside, &file);
        // It links the node of a page.
        let whole = f.add_child(todo, "P");
        let link = format!("#{}", f.map.freeplane_id(node));
        f.map.set_link(whole, Some(&link));
        for n in [other, outside, whole] {
            assert_eq!(origin_of(&f.map, n, &dir), None);
        }
        // All of them have something to open, though.
        let list = task_list(&f.map, Some(&dir), None, &[], false, today());
        assert!(list[0].tasks.iter().all(|t| t.opens));
    }

    #[test]
    fn others_lists_the_next_steps_by_page_in_the_order_of_the_map() {
        let mut f = Fixture::new();
        let todo = f.todo;
        f.write_page("Only", "### Next Steps\n* from todo\n");
        f.add_page_node(todo, "Only");
        page(&mut f, "B", &["one", "two", "three", "24/05/09 four", "five"]);
        page(&mut f, "A", &["step A"]);
        page(&mut f, "Empty", &[]);
        // Linked again, and only from an archive.
        let root = f.map.root();
        f.add_page_node(root, "B");
        let archive = f.add_child(root, "Archive");
        f.write_page("Old", "### Next Steps\n* old step\n");
        f.add_page_node(archive, "Old");
        copy(&mut f, todo, "24/05/09 four", "B");
        let pages = refresh(&mut f);
        let list = task_list(&f.map, Some(&f.doc_dir), Some(&pages), &[], false, today());
        let others = list.last().unwrap();
        assert_eq!(others.heading, Heading::Others);
        // The item with a copy in ToDo is there only.
        assert_eq!(texts(others), ["one", "two", "three", "five", "step A", "from todo"]);
        assert_eq!(others.tasks[0].id, TaskId::Item(item("B", "one")));
        assert!(others.tasks.iter().all(|t| !t.in_todo));
        let below_todo = texts(&list[0]);
        assert!(below_todo.contains(&"four"), "{below_todo:?}");
    }

    #[test]
    fn an_item_in_a_collection_is_not_in_others_either() {
        let mut f = Fixture::new();
        page(&mut f, "P", &["24/05/09 late", "step A"]);
        let pages = refresh(&mut f);
        let list = task_list(&f.map, Some(&f.doc_dir), Some(&pages), &[], false, today());
        assert_eq!(
            headings(&list),
            [(Heading::ToDo, 0), (Heading::DueToday, 0), (Heading::PastDue, 1), (Heading::Others, 1)]
        );
        assert_eq!(texts(&list[3]), ["step A"]);
    }

    fn task_page(name: &str, parent: Option<&str>, due: Option<&str>, in_todo: bool) -> TaskPage {
        let due = due.map(|d| (d.to_string(), parse_date(d).unwrap()));
        let state = TaskState { status: Status::Open, due };
        TaskPage { name: name.into(), state, parent: parent.map(String::from), in_todo }
    }

    #[test]
    fn task_pages_are_in_others_below_their_page_unless_listed_earlier() {
        let mut f = Fixture::new();
        page(&mut f, "P", &["step A"]);
        page(&mut f, "Q", &["step Q"]);
        let task_pages = [
            task_page("Loose", None, None, false),
            task_page("Below Q", Some("Q"), Some("24/06/01"), false),
            task_page("Below P", Some("P"), None, false),
            task_page("Late", Some("P"), Some("24/05/01"), false),
            task_page("Pinned", Some("P"), None, true),
        ];
        let pages = refresh(&mut f);
        let list = task_list(&f.map, Some(&f.doc_dir), Some(&pages), &task_pages, false, today());
        assert_eq!(texts(list.last().unwrap()), ["step A", "Below P", "step Q", "Below Q", "Loose"]);
        // The late one is in Past Due, the pinned one is in ToDo only.
        assert_eq!(texts(&list[2]), ["Late"]);
    }

    #[test]
    fn done_task_pages_are_in_others_only_with_show_done() {
        let mut f = Fixture::new();
        page(&mut f, "P", &["step A"]);
        let mut done = task_page("Done", Some("P"), None, false);
        done.state.status = Status::Done;
        let pages = refresh(&mut f);
        let with = |show| task_list(&f.map, Some(&f.doc_dir), Some(&pages), std::slice::from_ref(&done), show, today());
        assert_eq!(texts(with(false).last().unwrap()), ["step A"]);
        let shown = with(true);
        assert_eq!(texts(shown.last().unwrap()), ["step A", "Done"]);
        assert!(shown.last().unwrap().tasks[1].checked);
    }

    #[test]
    fn deleting_the_copies_leaves_the_nodes_of_pages() {
        let mut f = Fixture::new();
        let node = page(&mut f, "P", &["24/05/09 step A", "step B"]);
        let kept = f.add_child(node, "24/05/09 step A");
        f.add_child(kept, "written by hand");
        page(&mut f, "Q", &["24/05/09 step A"]);
        refresh(&mut f);
        let todo = f.todo;
        copy(&mut f, todo, "24/05/09 step A", "P");
        f.add_child(todo, "24/05/09 step A (P)");
        let dir = f.doc_dir.clone();
        delete_copies(&mut f.map, &dir, &item("P", "24/05/09 step A"));
        assert_eq!(f.texts(node), ["24/05/09 step A"]);
        // The one that links nothing is no copy.
        assert_eq!(todo_texts(&f), ["24/05/09 step A (P)"]);
        let past_due = f.map.find_child_by_text(todo, PAST_DUE_NODE_NAME).unwrap();
        assert_eq!(f.texts(past_due), ["24/05/09 step A (Q)"]);
    }

    const TASK: &str = "---\nstatus: open\n---\n";

    fn task_node(f: &mut Fixture, parent: NodeId, name: &str) -> NodeId {
        f.write_page(name, TASK);
        f.add_page_node(parent, name)
    }

    fn tasks_texts(f: &Fixture) -> Vec<String> {
        f.map.find_child_by_text(f.map.root(), TASKS_NODE_NAME).map_or_else(Vec::new, |n| f.texts(n))
    }

    #[test]
    fn a_task_page_with_no_other_node_is_moved_to_tasks_instead_of_deleted() {
        let mut f = Fixture::new();
        let (todo, dir) = (f.todo, f.doc_dir.clone());
        let t = task_node(&mut f, todo, "T");
        f.add_child(t, "a note");
        assert!(lost_below(&f.map, t, Some(&dir)).is_empty());
        drop_from_todo(&mut f.map, Some(&dir), t);
        assert_eq!(tasks_texts(&f), ["T"]);
        assert_eq!(f.texts(t), ["a note"]);
        assert!(todo_texts(&f).is_empty());
    }

    #[test]
    fn a_task_page_with_a_node_elsewhere_loses_only_the_one_in_todo() {
        let mut f = Fixture::new();
        let (root, todo, dir) = (f.map.root(), f.todo, f.doc_dir.clone());
        // Also below an archive: the user put it there.
        let archive = f.add_child(root, "archive");
        task_node(&mut f, archive, "T");
        let t = f.add_page_node(todo, "T");
        f.add_child(t, "a note");
        assert_eq!(lost_below(&f.map, t, Some(&dir)), [(0, "a note".into())]);
        drop_from_todo(&mut f.map, Some(&dir), t);
        assert!(!f.map.exists(t));
        assert!(tasks_texts(&f).is_empty());
    }

    #[test]
    fn a_task_page_below_a_dropped_node_is_moved_to_tasks() {
        let mut f = Fixture::new();
        let (todo, dir) = (f.todo, f.doc_dir.clone());
        let by_hand = f.add_child(todo, "group");
        f.add_child(by_hand, "remark");
        task_node(&mut f, by_hand, "Sub");
        f.write_page("Plain", "text\n");
        f.add_page_node(by_hand, "Plain");
        assert_eq!(lost_below(&f.map, by_hand, Some(&dir)), [(0, "remark".into()), (0, "Plain".into())]);
        drop_from_todo(&mut f.map, Some(&dir), by_hand);
        assert!(!f.map.exists(by_hand));
        assert_eq!(tasks_texts(&f), ["Sub"]);
    }

    #[test]
    fn a_page_only_in_todo_is_given_a_node_below_tasks() {
        let mut f = Fixture::new();
        let (root, todo, dir) = (f.map.root(), f.todo, f.doc_dir.clone());
        let t = task_node(&mut f, todo, "T");
        give_home(&mut f.map, &dir, "T");
        give_home(&mut f.map, &dir, "T");
        assert_eq!(tasks_texts(&f), ["T"]);
        assert!(f.map.exists(t));
        assert_ne!(page_node(&f.map, &dir, "T"), Some(t));
        task_node(&mut f, root, "Elsewhere");
        give_home(&mut f.map, &dir, "Elsewhere");
        give_home(&mut f.map, &dir, "Missing");
        assert_eq!(tasks_texts(&f), ["T"]);
    }

    #[test]
    fn rewording_keeps_the_nodes_and_their_place() {
        let mut f = Fixture::new();
        let node = page(&mut f, "P", &["step A", "step B"]);
        refresh(&mut f);
        f.add_child(node, "step A");
        let todo = f.todo;
        f.map.set_text(todo, TODO_NODE_NAME);
        let first = f.map.create_child(todo, Some(0));
        f.map.set_text(first, "first");
        let a = copy(&mut f, todo, "step A", "P");
        f.map.move_node(a, todo, Some(1));
        f.map.add_icon(a, "idea");
        let dir = f.doc_dir.clone();
        reword_copies(&mut f.map, &dir, &item("P", "step A"), "step A with Bob", today());
        assert_eq!(f.map.children(todo)[1], a);
        assert_eq!(f.map.text(a), "step A with Bob (P)");
        assert!(f.map.has_icon(a, "idea"));
        assert_eq!(f.texts(node), ["step A"]);
    }

    #[test]
    fn a_task_page_below_a_due_entry_survives_its_new_date() {
        let mut f = Fixture::new();
        page(&mut f, "P", &["24/05/09 pay"]);
        refresh(&mut f);
        let past_due = f.map.find_child_by_text(f.todo, PAST_DUE_NODE_NAME).unwrap();
        let entry = f.map.children(past_due)[0];
        task_node(&mut f, entry, "T");
        let dir = f.doc_dir.clone();
        reword_copies(&mut f.map, &dir, &item("P", "24/05/09 pay"), "24/06/01 pay", today());
        assert!(f.texts(past_due).is_empty());
        assert_eq!(tasks_texts(&f), ["T"]);
    }

    #[test]
    fn a_reworded_task_leaves_past_due_when_it_is_no_longer_overdue() {
        let mut f = Fixture::new();
        page(&mut f, "P", &["24/05/09 pay", "24/05/08 call"]);
        refresh(&mut f);
        let dir = f.doc_dir.clone();
        reword_copies(&mut f.map, &dir, &item("P", "24/05/09 pay"), "24/06/01 pay", today());
        reword_copies(&mut f.map, &dir, &item("P", "24/05/08 call"), "24/05/07 call", today());
        let past_due = f.map.find_child_by_text(f.todo, PAST_DUE_NODE_NAME).unwrap();
        assert_eq!(f.texts(past_due), ["24/05/07 call (P)"]);
    }

    #[test]
    fn items_are_added_at_the_top_of_todo_once() {
        let mut f = Fixture::new();
        page(&mut f, "P", &["a1", "b1", "24/05/09 c1"]);
        let todo = f.todo;
        copy(&mut f, todo, "b1", "P");
        refresh(&mut f);
        let dir = f.doc_dir.clone();
        let items = ["a1", "b1", "24/05/09 c1"].map(|i| item("P", i));
        let added = add_to_todo(&mut f.map, &dir, &items).unwrap();
        assert_eq!(added.len(), 2);
        assert_eq!(f.map.children(todo)[..2], added[..]);
        assert_eq!(todo_texts(&f), ["a1 (P)", "24/05/09 c1 (P)", "b1 (P)"]);
        assert!(paths::same_file(&f.map.link_file(added[0]).unwrap(), &page_file(&dir, "P")));
        // It is listed once: no longer in Past Due.
        let past_due = f.map.find_child_by_text(todo, PAST_DUE_NODE_NAME).unwrap();
        assert!(f.texts(past_due).is_empty());
        assert_eq!(add_to_todo(&mut MindMap::new("root"), &dir, &items), Err("ToDo node is missing.".into()));
    }

    #[test]
    fn a_new_task_is_the_first_of_todo() {
        let mut f = Fixture::new();
        let todo = f.todo;
        f.add_child(todo, "old");
        let n = new_task(&mut f.map, "call the bank").unwrap();
        assert_eq!(f.texts(todo), ["call the bank", "old"]);
        assert_eq!(f.map.link(n), None);
        assert_eq!(new_task(&mut MindMap::new("root"), "x"), Err("ToDo node is missing.".into()));
    }

    #[test]
    fn tasks_move_among_each_other_past_the_collections() {
        let mut f = Fixture::new();
        let todo = f.todo;
        let [a, b, due, c, d] = ["a", "b", DUE_TODAY_NODE_NAME, "c", "d"].map(|t| f.add_child(todo, t));
        let moved = |nodes: &[NodeId], to: MoveTo| {
            let mut map = f.map.clone();
            move_tasks(&mut map, nodes, to);
            map.child_texts(todo).join(" ")
        };
        assert_eq!(moved(&[c], MoveTo::Up), "a c Due Today b d");
        assert_eq!(moved(&[b], MoveTo::Down), "a c Due Today b d");
        assert_eq!(moved(&[a], MoveTo::Up), "a b Due Today c d");
        // A block moves as one, and stops at the end together.
        assert_eq!(moved(&[c, d], MoveTo::Up), "a c Due Today d b");
        assert_eq!(moved(&[c, d], MoveTo::Down), "a b Due Today c d");
        assert_eq!(moved(&[a, c], MoveTo::Down), "b a Due Today d c");
        assert_eq!(moved(&[d, b], MoveTo::Top), "b d a Due Today c");
        assert_eq!(moved(&[d], MoveTo::Before(b)), "a d Due Today b c");
        assert_eq!(moved(&[a], MoveTo::After(c)), "b c Due Today a d");
        // Onto itself, or a node that is no task: nothing.
        assert_eq!(moved(&[a, b], MoveTo::After(b)), "a b Due Today c d");
        assert_eq!(moved(&[a], MoveTo::After(due)), "a b Due Today c d");
    }

    #[test]
    fn a_page_is_shown_at_its_own_node() {
        let mut f = Fixture::new();
        let todo = f.todo;
        copy(&mut f, todo, "step A", "P");
        let in_todo = f.add_page_node(todo, "P");
        let dir = f.doc_dir.clone();
        f.write_page("P", "");
        assert_eq!(page_node(&f.map, &dir, "P"), Some(in_todo));
        let node = page(&mut f, "P", &["step A"]);
        assert_eq!(page_node(&f.map, &dir, "P"), Some(node));
        assert_eq!(page_node(&f.map, &dir, "Q"), None);
    }

    #[test]
    fn every_child_is_lost_with_its_node() {
        let mut f = Fixture::new();
        let node = page(&mut f, "P", &["step A"]);
        refresh(&mut f);
        let (todo, dir) = (f.todo, f.doc_dir.clone());
        let a = f.add_child(todo, "a");
        assert!(lost_below(&f.map, a, Some(&dir)).is_empty());
        f.add_child(a, "note");
        assert_eq!(lost_below(&f.map, a, Some(&dir)), [(0, "note".into())]);
        f.add_child(node, "written by hand");
        assert_eq!(lost_below(&f.map, node, Some(&dir)), [(0, "written by hand".into())]);
        // Those of an item's copies in ToDo.
        let copied = copy(&mut f, todo, "step A", "P");
        let below = f.add_child(copied, "ask Bob");
        f.add_child(below, "today");
        assert_eq!(
            children_of_copies(&f.map, &dir, &item("P", "step A")),
            [(0, "ask Bob".into()), (1, "today".into())]
        );
        assert!(children_of_copies(&f.map, &dir, &item("P", "step B")).is_empty());
    }

    #[test]
    fn a_task_knows_the_page_it_belongs_to() {
        let mut f = Fixture::new();
        let node = page(&mut f, "P", &["step A"]);
        let todo = f.todo;
        copy(&mut f, todo, "step A", "P");
        let whole = f.add_child(todo, "P");
        let link = format!("#{}", f.map.freeplane_id(node));
        f.map.set_link(whole, Some(&link));
        let outside = f.add_child(todo, "notes");
        let file = f.dir.path().join("notes.md");
        f.map.set_link_file(outside, &file);
        f.add_child(todo, "call");
        let list = task_list(&f.map, Some(&f.doc_dir), None, &[], false, today());
        let pages: Vec<Option<&str>> = list[0].tasks.iter().map(|t| t.page.as_deref()).collect();
        assert_eq!(pages, [Some("P"), Some("P"), None, None]);
    }

    #[test]
    fn the_notes_of_an_item_are_read_with_their_depth() {
        let notes = ["  * ask Bob", "", "    - by phone", "\tcall", "  later"].map(String::from);
        let below = [(0, "ask Bob"), (1, "by phone"), (1, "call"), (0, "later")].map(|(d, t)| (d, t.to_string()));
        assert_eq!(note_lines(&notes), below);
    }

    #[test]
    fn dates_are_read_and_put_in_front() {
        assert_eq!(parse_date(" 24/06/01 "), NaiveDate::from_ymd_opt(2024, 6, 1));
        for bad in ["24/13/01", "24/02/30", "24/6/1", "tomorrow", "24/06/01 x", ""] {
            assert_eq!(parse_date(bad), None, "{bad}");
        }
        let june = parse_date("24/06/01");
        assert_eq!(with_date("24/05/09 pay", june), "24/06/01 pay");
        assert_eq!(with_date("pay", june), "24/06/01 pay");
        assert_eq!(with_date("24/05/09 pay", None), "pay");
        assert_eq!(with_date("24/13/40 pay", june), "24/06/01 24/13/40 pay");
    }
}

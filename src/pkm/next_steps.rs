//! The Next Steps refresh.
//!
//! The list items under a page's `### Next Steps` heading are read, not put
//! on the map; the copies former versions put below page nodes are taken off
//! once. The refresh deletes the root > ToDo items (`<item> (<page>)`
//! linking the page file) whose text is no longer among *all* the page's Next
//! Steps items, or whose page is gone. It then fills root > ToDo > Due Today /
//! Past Due (created when missing) with the Next Steps items whose leading
//! `yy/MM/dd` date is today / before today, minus those already among ToDo's
//! direct children.
//!
//! The work is split in three so that file I/O stays off the UI thread:
//! [`snapshot`] copies what is needed from the map, [`compute`] reads the pages
//! (on a background thread) and [`apply`] makes the changes to the map.

use super::closed::{self, PageState, PageStates};
use super::steps::{self, Step};
use super::taskpage::{self, Status, TaskState};
use super::{
    CONFIG_NODE_NAME, COPIES_REMOVED_NODE_NAME, DUE_TODAY_NODE_NAME, DocType, PAST_DUE_NODE_NAME, TODO_NODE_NAME,
    doc_type_of, page_file, page_name_of, tasks, todo_item_text,
};
use crate::markdown::page::read_page;
use crate::mindmap::{MindMap, NodeId};
use crate::paths;
use chrono::NaiveDate;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The Next Steps of a page: all of its items.
#[derive(Debug, Clone, PartialEq)]
pub struct PageSteps {
    pub page: String,
    pub items: Vec<Step>,
}

/// A task page: a page whose front matter has a status.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskPage {
    pub name: String,
    pub state: TaskState,
    /// The page whose node its node is below, if any.
    pub parent: Option<String>,
    /// Has a node among the direct children of root > ToDo.
    pub in_todo: bool,
}

/// What is read of a page.
#[derive(Debug, Clone)]
struct PageRead {
    items: Vec<Step>,
    task: Option<TaskState>,
    state: PageState,
}

#[derive(Debug, Clone)]
struct LinkedNode {
    id: NodeId,
    text: String,
    file: PathBuf,
    /// It has the attribute `archived`.
    marked: bool,
    /// A node between it and its `parent` has it.
    marked_above: bool,
    /// Below a folder `archive`, or such a folder itself.
    in_folder: bool,
    /// Below root > ToDo.
    in_todo: bool,
    /// The nearest ancestor that links something.
    parent: Option<NodeId>,
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    doc_dir: PathBuf,
    /// Every node of the map with a linked file.
    nodes: Vec<LinkedNode>,
    /// The direct children of root > ToDo: (node, text, directly linked file).
    todo_items: Vec<(NodeId, String, Option<PathBuf>)>,
    /// How many times the application had changed pages when it was taken.
    pub page_edits: u64,
    /// The number of this reading, a later one's being higher.
    pub read: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Update {
    /// As in the snapshot.
    pub read: u64,
    doc_dir: PathBuf,
    /// As in the snapshot: one made since makes the update outdated.
    pub page_edits: u64,
    /// Page nodes (with their text when read) and their Next Steps items, of
    /// which plain copies among their children are taken off the map.
    copies: Vec<(NodeId, String, Vec<String>)>,
    stale_todo_items: Vec<NodeId>,
    /// The pages with Next Steps that are not only linked from an archive,
    /// in the order of the map (those linked from ToDo alone last).
    pub pages: Vec<PageSteps>,
    /// The task pages that are not archived, in the order of the map.
    pub task_pages: Vec<TaskPage>,
    /// What the pages of the page nodes say about being over.
    pub states: PageStates,
    due_today: Vec<DueItem>,
    past_due: Vec<DueItem>,
}

#[derive(Debug, Clone, PartialEq)]
struct DueItem {
    page: String,
    item: String,
    due: NaiveDate,
}

pub fn snapshot(map: &MindMap, doc_dir: &Path) -> Snapshot {
    let todo = map.find_child_by_text(map.root(), TODO_NODE_NAME);
    let node = |id: NodeId| {
        let file = super::linked_file(map, id)?;
        let in_folder = std::iter::once(id).chain(map.ancestors(id)).any(|n| closed::is_archive_folder(map, n));
        let marked = is_marked(map, id);
        let in_todo = todo.is_some_and(|t| map.is_ancestor(t, id));
        let (text, parent, marked_above) = (map.text(id), None, false);
        Some(LinkedNode { id, text, file, marked, marked_above, in_folder, in_todo, parent })
    };
    let mut nodes: Vec<LinkedNode> = map.preorder(map.root()).into_iter().filter_map(node).collect();
    let linked: HashSet<NodeId> = nodes.iter().map(|n| n.id).collect();
    for node in &mut nodes {
        node.parent = map.ancestors(node.id).find(|a| linked.contains(a));
        node.marked_above = map.ancestors(node.id).take_while(|a| !linked.contains(a)).any(|a| is_marked(map, a));
    }
    let todo_items = todo
        .map(|todo| map.children(todo).into_iter().map(|c| (c, map.text(c), map.link_file(c))).collect())
        .unwrap_or_default();
    Snapshot { doc_dir: doc_dir.to_path_buf(), nodes, todo_items, page_edits: 0, read: 0 }
}

/// Whether the node has the attribute that archives.
fn is_marked(map: &MindMap, id: NodeId) -> bool {
    map.attribute(id, closed::ARCHIVED_KEY).is_some_and(|value| closed::is_set(&value))
}

/// The page's Next Steps items. None when the file can't be read, so one
/// broken link doesn't interrupt the scan of the rest of the map.
pub fn read_next_step_items(page_file: &Path) -> Option<Vec<Step>> {
    Some(steps::read(&read_page(page_file).ok()?))
}

/// The pages read so far.
struct Reads<'a> {
    dir: &'a Path,
    by_file: HashMap<String, Option<PageRead>>,
}

impl Reads<'_> {
    fn of(&mut self, file: &Path) -> Option<PageRead> {
        let dir = self.dir;
        self.by_file
            .entry(paths::key(file))
            .or_insert_with(|| {
                let text = read_page(&paths::resolve_inside(file, dir).ok()?).ok()?;
                let state = closed::read_state(&text);
                Some(PageRead { items: steps::read(&text), task: taskpage::read(&text), state })
            })
            .clone()
    }
}

/// Reads the pages; runs off the UI thread.
pub fn compute(snapshot: &Snapshot, today: NaiveDate) -> Update {
    let dir = &snapshot.doc_dir;
    // Every page is read once, whether page nodes or ToDo items (or both) refer to it.
    let mut reads = Reads { dir, by_file: HashMap::new() };

    let mut update =
        Update { read: snapshot.read, doc_dir: dir.clone(), page_edits: snapshot.page_edits, ..Update::default() };
    let mut pages: Vec<String> = Vec::new();
    // Those listed, outside ToDo and only there.
    let mut listed: [Vec<String>; 2] = Default::default();
    // The nodes of pages, with what they are below.
    let mut page_nodes: Vec<&LinkedNode> = Vec::new();
    // Those whose page is left out of the lists: it is archived, or the node
    // is below what is. The nodes come in the order of the map.
    let mut archived_nodes: HashSet<NodeId> = HashSet::new();
    for node in &snapshot.nodes {
        let LinkedNode { id, text, file, marked, marked_above, in_folder, in_todo, parent } = node;
        let is_page = doc_type_of(text, file, dir) == Some(DocType::Page);
        let read = if is_page { reads.of(&page_file(dir, text)) } else { None };
        let state = read.as_ref().map(|r| r.state).unwrap_or_default();
        let own = *marked || state.archived;
        // An open task page is listed also below what is archived.
        let open_task = !own && state.task == Some(Status::Open);
        let above = *marked_above || parent.is_some_and(|p| archived_nodes.contains(&p));
        let archived = *in_folder || (!open_task && (own || above));
        if archived {
            archived_nodes.insert(*id);
        }
        if let Some(read) = read {
            update.states.insert(paths::key(&page_file(dir, text)), state);
            let first = read.items.into_iter().map(|s| s.text).collect();
            update.copies.push((*id, text.clone(), first));
            page_nodes.push(node);
            if !pages.contains(text) {
                pages.push(text.clone());
            }
            let listed = &mut listed[usize::from(*in_todo)];
            if !archived && !listed.contains(text) {
                listed.push(text.clone());
            }
        }
    }

    update.task_pages = task_pages(snapshot, &page_nodes, &archived_nodes, &mut reads);
    let parents: HashSet<&str> = update.task_pages.iter().filter_map(|t| t.parent.as_deref()).collect();

    let [outside, in_todo] = &listed;
    // An archived page gives no items, but still heads the open task pages
    // below it.
    let archived_parent = |p: &&String| parents.contains(p.as_str()) && !outside.contains(p) && !in_todo.contains(p);
    let heads = outside.iter().chain(pages.iter().filter(archived_parent));
    for page in heads.chain(in_todo.iter().filter(|p| !outside.contains(p))) {
        let listed = outside.contains(page) || in_todo.contains(page);
        let items =
            if listed { reads.of(&page_file(dir, page)).map(|r| r.items).unwrap_or_default() } else { Vec::new() };
        if !items.is_empty() || parents.contains(page.as_str()) {
            update.pages.push(PageSteps { page: page.clone(), items });
        }
    }

    for (node, text, linked) in &snapshot.todo_items {
        let Some(linked) = linked else { continue };
        let Some(page) = page_name_of(linked) else { continue };
        if !paths::same_file(linked, &page_file(dir, &page)) || paths::resolve_inside(linked, dir).is_err() {
            continue;
        }
        let read = reads.of(linked);
        let stale = match &read {
            None => true,
            // A task page put into ToDo is not a copy of an item.
            Some(r) if r.task.is_some() && *text == page => false,
            Some(r) => !r.items.iter().any(|i| todo_item_text(&i.text, &page) == *text),
        };
        if stale {
            update.stale_todo_items.push(*node);
        }
    }

    let listed = |page: &String| outside.contains(page) || in_todo.contains(page);
    for page in pages.into_iter().filter(listed) {
        let items = reads.of(&page_file(dir, &page)).map(|r| r.items).unwrap_or_default();
        for Step { text: item, .. } in items {
            let Some(due) = super::due_date_of(&item) else { continue };
            let entry = DueItem { page: page.clone(), item, due };
            if due == today {
                update.due_today.push(entry);
            } else if due < today {
                update.past_due.push(entry);
            }
        }
    }
    // Newest first; the sort is stable, so items of a date stay in page order.
    update.past_due.sort_by_key(|e| Reverse(e.due));
    update
}

/// The task pages among the page nodes (in the order of the map): those
/// with a node that is not archived, with the page their node is below.
fn task_pages(
    snapshot: &Snapshot,
    page_nodes: &[&LinkedNode],
    archived: &HashSet<NodeId>,
    reads: &mut Reads,
) -> Vec<TaskPage> {
    let dir = &snapshot.doc_dir;
    let by_id: HashMap<NodeId, &LinkedNode> = snapshot.nodes.iter().map(|n| (n.id, n)).collect();
    let page_ids: HashSet<NodeId> = page_nodes.iter().map(|n| n.id).collect();
    // The page whose node the node is below.
    let parent_of = |node: &LinkedNode| -> Option<String> {
        let mut above = node.parent;
        while let Some(id) = above {
            if page_ids.contains(&id) {
                return by_id.get(&id).map(|n| n.text.clone());
            }
            above = by_id.get(&id).and_then(|n| n.parent);
        }
        None
    };
    let in_todo: HashSet<String> =
        snapshot.todo_items.iter().filter_map(|(_, _, linked)| linked.as_ref().map(|f| paths::key(f))).collect();
    let mut names: Vec<&str> = Vec::new();
    for node in page_nodes {
        if !names.contains(&node.text.as_str()) {
            names.push(&node.text);
        }
    }
    let mut task_pages = Vec::new();
    for name in names {
        let Some(state) = reads.of(&page_file(dir, name)).and_then(|r| r.task) else { continue };
        let nodes = || page_nodes.iter().filter(|n| n.text == name && !archived.contains(&n.id));
        let outside = nodes().find(|n| !n.in_todo);
        let todo_only = nodes().next();
        let parent = outside.and_then(|n| parent_of(n)).filter(|p| p != name);
        let is_in_todo = in_todo.contains(&paths::key(&page_file(dir, name)));
        if outside.or(todo_only).is_some() {
            task_pages.push(TaskPage { name: name.to_string(), state, parent, in_todo: is_in_todo });
        }
    }
    task_pages
}

/// Applies the update to the map; nodes deleted or renamed since the snapshot
/// are skipped. Returns whether anything changed.
pub fn apply(map: &mut MindMap, update: &Update) -> bool {
    let mut changed = take_off_copies(map, update);
    for &stale in &update.stale_todo_items {
        // Deleting it would lose a task page below it, and the refresh moves
        // nothing: it stays until the user takes it out of ToDo.
        if map.exists(stale) && !tasks::holds_last_of_task(map, &update.doc_dir, stale) {
            map.delete(stale);
            changed = true;
        }
    }
    changed | apply_due_items(map, update)
}

/// Former versions copied the items below the page nodes. Those copies are
/// taken off once, which is noted below `config`: a node that is added later
/// is the user's, whatever it says.
fn take_off_copies(map: &mut MindMap, update: &Update) -> bool {
    let Some(config) = map.find_child_by_text(map.root(), CONFIG_NODE_NAME) else { return false };
    if map.find_child_by_text(config, COPIES_REMOVED_NODE_NAME).is_some() {
        return false;
    }
    for (node, text, items) in &update.copies {
        if !map.exists(*node) || map.text(*node) != *text {
            continue;
        }
        for child in map.children(*node) {
            if map.is_plain_leaf(child) && items.contains(&map.text(child)) {
                map.delete(child);
            }
        }
    }
    map.add_child(config, COPIES_REMOVED_NODE_NAME);
    true
}

fn apply_due_items(map: &mut MindMap, update: &Update) -> bool {
    let doc_dir = &update.doc_dir;
    let Some(todo) = map.find_child_by_text(map.root(), TODO_NODE_NAME) else { return false };
    let listed: HashSet<(String, Option<String>)> =
        map.children(todo).into_iter().map(|c| (map.text(c), map.link_file(c).map(|f| paths::key(&f)))).collect();
    let mut changed = false;
    for (name, items) in [(DUE_TODAY_NODE_NAME, &update.due_today), (PAST_DUE_NODE_NAME, &update.past_due)] {
        // The items not listed yet, as ToDo items: the text and the page linked.
        let pending: Vec<(String, PathBuf)> = items
            .iter()
            .map(|i| (todo_item_text(&i.item, &i.page), page_file(doc_dir, &i.page)))
            .filter(|(text, page)| !listed.contains(&(text.clone(), Some(paths::key(page)))))
            .collect();
        let holder = match map.find_child_by_text(todo, name) {
            Some(h) => h,
            None => {
                changed = true;
                map.add_child(todo, name)
            }
        };
        // A node that holds the last one of a task page is not deleted.
        let listed = |c: &NodeId| {
            pending.iter().any(|(text, _)| *text == map.text(*c)) || !tasks::holds_last_of_task(map, doc_dir, *c)
        };
        if map.children(holder).into_iter().filter(listed).map(|c| map.text(c)).eq(pending.iter().map(|p| p.0.clone()))
        {
            continue;
        }
        sync_children(map, doc_dir, holder, pending.iter().map(|(text, page)| (text.as_str(), page.as_path())));
        changed = true;
    }
    changed
}

/// Makes the children of `parent` the given texts linking their files, in
/// order: a child whose text is wanted stays (with its id, icons and
/// attributes) and is moved into place, the others are deleted, and the
/// missing texts are added. A child that holds the last node of a task page is
/// not deleted: it follows the wanted ones.
fn sync_children<'a>(
    map: &mut MindMap,
    doc_dir: &Path,
    parent: NodeId,
    wanted: impl Iterator<Item = (&'a str, &'a Path)>,
) {
    let mut old = map.children(parent);
    for (index, (text, file)) in wanted.enumerate() {
        let child = match old.iter().position(|&c| map.text(c) == text) {
            Some(i) => {
                let c = old.remove(i);
                map.move_node(c, parent, Some(index));
                c
            }
            None => {
                let c = map.create_child(parent, Some(index));
                map.set_text(c, text);
                map.set_link_file(c, file);
                c
            }
        };
        debug_assert_eq!(map.index_in_parent(child), Some(index));
    }
    for c in old {
        if !tasks::holds_last_of_task(map, doc_dir, c) {
            map.delete(c);
        }
    }
}

/// The whole refresh, synchronously.
#[cfg(test)]
pub fn refresh(map: &mut MindMap, doc_dir: &Path, today: NaiveDate) -> bool {
    let snap = snapshot(map, doc_dir);
    let update = compute(&snap, today);
    apply(map, &update)
}

#[cfg(test)]
mod tests {
    use super::super::testutil::Fixture;
    use super::*;
    use chrono::Days;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2024, 5, 10).unwrap()
    }

    fn day(offset: i64) -> String {
        let d = if offset >= 0 {
            today().checked_add_days(Days::new(offset as u64))
        } else {
            today().checked_sub_days(Days::new((-offset) as u64))
        };
        d.unwrap().format(super::super::DATE_FORMAT).to_string()
    }

    fn refresh_fixture(f: &mut Fixture) -> bool {
        let dir = f.doc_dir.clone();
        refresh(&mut f.map, &dir, today())
    }

    fn page(f: &mut Fixture, name: &str, text: &str, children: &[&str]) -> NodeId {
        f.write_page(name, text);
        let root = f.map.root();
        let n = f.add_page_node(root, name);
        for c in children {
            f.add_child(n, c);
        }
        n
    }

    fn todo_item(f: &mut Fixture, item: &str, page_name: &str, parent: Option<NodeId>) -> NodeId {
        let parent = parent.unwrap_or(f.todo);
        let n = f.add_page_node(parent, page_name);
        f.map.set_text(n, &todo_item_text(item, page_name));
        n
    }

    fn todo_items(f: &Fixture) -> Vec<NodeId> {
        f.map
            .children(f.todo)
            .into_iter()
            .filter(|&c| ![DUE_TODAY_NODE_NAME, PAST_DUE_NODE_NAME].contains(&f.map.text(c).as_str()))
            .collect()
    }

    #[test]
    fn makes_no_copies_of_the_items() {
        let mut f = Fixture::new();
        let n = page(&mut f, "Task", "### Next Steps\n* One\n* Two\n", &[]);
        refresh_fixture(&mut f);
        assert!(f.texts(n).is_empty());
    }

    #[test]
    fn takes_the_plain_copies_of_items_off_page_nodes() {
        let mut f = Fixture::new();
        let n = page(&mut f, "Task", "### Next Steps\r\n* One\r\n* Two\r\n", &["One", "Two", "mine"]);
        refresh_fixture(&mut f);
        assert_eq!(f.texts(n), ["mine"]);
        assert!(!refresh_fixture(&mut f));
    }

    #[test]
    fn keeps_a_child_that_holds_more_than_its_text() {
        let mut f = Fixture::new();
        let text = "### Next Steps\n* notes\n* icon\n* web\n* Child\n";
        let n = page(&mut f, "Task", text, &["notes", "icon", "web"]);
        let [notes, icon, web] = f.map.children(n)[..] else { panic!() };
        f.add_child(notes, "a note");
        f.map.add_icon(icon, "button_ok");
        f.map.set_link(web, Some("https://example.org"));
        f.write_page("Child", "text\n");
        f.add_page_node(n, "Child");
        refresh_fixture(&mut f);
        assert_eq!(f.texts(n), ["notes", "icon", "web", "Child"]);
    }

    /// What the page does not list is the user's.
    #[test]
    fn keeps_the_children_of_a_page_without_steps() {
        let mut f = Fixture::new();
        let n = page(&mut f, "Task", "nothing\n", &["old"]);
        refresh_fixture(&mut f);
        assert_eq!(f.texts(n), ["old"]);
    }

    #[test]
    fn takes_copies_off_once_only() {
        let mut f = Fixture::new();
        let n = page(&mut f, "Task", "### Next Steps\n* One\n", &["One"]);
        refresh_fixture(&mut f);
        // Written by hand afterwards: the user's, whatever it says.
        let own = f.add_child(n, "One");
        refresh_fixture(&mut f);
        assert_eq!(f.map.children(n), [own]);
    }

    /// Deleting them would lose a task page: the refresh moves nothing.
    #[test]
    fn keeps_a_stale_todo_item_that_holds_the_last_node_of_a_task_page() {
        let mut f = Fixture::new();
        page(&mut f, "P", "text\n", &[]);
        f.write_page("T", "---\nstatus: open\n---\n");
        let gone = todo_item(&mut f, "Gone step", "P", None);
        let t = f.add_page_node(gone, "T");
        refresh_fixture(&mut f);
        assert!(f.map.exists(t));
        // With another node of the page outside ToDo, the item goes.
        let root = f.map.root();
        f.add_page_node(root, "T");
        refresh_fixture(&mut f);
        assert!(!f.map.exists(gone));
    }

    #[test]
    fn keeps_a_due_entry_that_holds_the_last_node_of_a_task_page() {
        let mut f = Fixture::new();
        f.write_page("T", "---\nstatus: open\n---\n");
        let old = format!("{} call", day(-1));
        let n = page(&mut f, "P", &format!("### Next Steps\n* {old}\n"), &[]);
        refresh_fixture(&mut f);
        let past_due = f.map.find_child_by_text(f.todo, PAST_DUE_NODE_NAME).unwrap();
        let entry = f.map.children(past_due)[0];
        let t = f.add_page_node(entry, "T");
        f.write_page("P", "### Next Steps\n");
        refresh_fixture(&mut f);
        assert!(f.map.exists(t));
        // Nothing is left to change.
        assert!(!refresh_fixture(&mut f));
        assert!(f.map.exists(n));
    }

    /// Also those that are due: what is archived is no longer anyone's to do.
    #[test]
    fn archived_pages_give_no_tasks_but_open_task_pages_below_do() {
        let mut f = Fixture::new();
        let old = format!("{} call", day(-1));
        let n = page(&mut f, "Old", &format!("---\narchived: 27/01/05\n---\n### Next Steps\n* {old}\n"), &[]);
        f.write_page("Open", "---\nstatus: open\n---\n### Next Steps\n* inner\n");
        f.add_page_node(n, "Open");
        f.write_page("Done", "---\nstatus: done\n---\n");
        f.add_page_node(n, "Done");
        f.write_page("Hold", "---\nstatus: open\narchived: 27/01/05\n---\n");
        let root = f.map.root();
        f.add_page_node(root, "Hold");
        let marked = f.add_child(root, "group");
        f.map.set_attribute(marked, "archived", Some("27/01/05"));
        f.write_page("Under", &format!("### Next Steps\n* {old}\n"));
        f.add_page_node(marked, "Under");
        let update = compute_fixture(&f);
        assert_eq!(update.task_pages.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Open"]);
        assert_eq!(update.pages.iter().map(|p| p.page.as_str()).collect::<Vec<_>>(), ["Open", "Old"]);
        assert!(update.pages[1].items.is_empty(), "{:?}", update.pages[1]);
        assert!(update.past_due.is_empty(), "{:?}", update.past_due);
        assert_eq!(update.states.len(), 5);
    }

    #[test]
    fn deletes_stale_todo_items_only() {
        let mut f = Fixture::new();
        page(&mut f, "Task", "### Next Steps\n\n* Kept step\n* One\n* Two\n* Four\n", &[]);
        let gone = todo_item(&mut f, "Gone step", "Task", None);
        f.map.add_icon(gone, "button_ok");
        let kept = todo_item(&mut f, "Kept step", "Task", None);
        let fourth = todo_item(&mut f, "Four", "Task", None);
        let todo = f.todo;
        let unlinked = f.add_child(todo, "call the plumber");
        let external = f.add_child(todo, "read it (notes)");
        let outside = f.dir.path().join("notes.md");
        f.map.set_link_file(external, &outside);
        let orphan = todo_item(&mut f, "Some step", "Removed Page", None);
        let note = todo_item(&mut f, "Gone step", "Task", Some(kept));
        refresh_fixture(&mut f);
        assert!(!f.map.exists(gone));
        assert!(!f.map.exists(orphan));
        assert!(f.map.exists(note));
        assert_eq!(todo_items(&f), vec![kept, fourth, unlinked, external]);
    }

    fn compute_fixture(f: &Fixture) -> Update {
        compute(&snapshot(&f.map, &f.doc_dir), today())
    }

    #[test]
    fn finds_task_pages_and_the_page_their_node_is_below() {
        let mut f = Fixture::new();
        let root = f.map.root();
        let p = page(&mut f, "P", "### Next Steps\n* One\n", &[]);
        f.write_page("T1", "---\nstatus: open\ndue: 24/05/20\n---\nbody\n");
        let t1 = f.add_page_node(p, "T1");
        f.write_page("Sub", "---\nstatus: open\n---\n### Next Steps\n* inner step\n");
        f.add_page_node(t1, "Sub");
        f.write_page("T2", "---\nstatus: done\n---\n");
        f.add_page_node(root, "T2");
        f.write_page("Old", "---\nstatus: open\n---\n");
        let archive = f.add_child(root, "archive");
        f.add_page_node(archive, "Old");
        f.write_page("Plain", "text\n");
        f.add_page_node(root, "Plain");
        let update = compute_fixture(&f);
        let found: Vec<_> = update.task_pages.iter().map(|t| (t.name.as_str(), t.parent.as_deref())).collect();
        assert_eq!(found, [("T1", Some("P")), ("Sub", Some("T1")), ("T2", None)]);
        assert_eq!(update.task_pages[0].state.due.as_ref().map(|d| d.0.as_str()), Some("24/05/20"));
        let pages: Vec<_> = update.pages.iter().map(|p| (p.page.as_str(), p.items.len())).collect();
        // T1 has no steps but a task page below it; Sub has a step.
        assert_eq!(pages, [("P", 1), ("T1", 0), ("Sub", 1)]);
    }

    #[test]
    fn a_task_page_in_todo_is_marked_and_not_deleted() {
        let mut f = Fixture::new();
        f.write_page("T", "---\nstatus: open\n---\n");
        let todo = f.todo;
        let node = f.add_page_node(todo, "T");
        let copy = todo_item(&mut f, "gone", "T", None);
        let update = compute_fixture(&f);
        assert_eq!(update.task_pages.iter().map(|t| (t.name.as_str(), t.in_todo)).collect::<Vec<_>>(), [("T", true)]);
        let mut map = f.map.clone();
        assert!(apply(&mut map, &update));
        assert!(map.exists(node) && !map.exists(copy));
    }

    #[test]
    fn files_due_items() {
        let mut f = Fixture::new();
        let today_item = format!("{} send the report", day(0));
        let yesterday = format!("{} pay the bill", day(-1));
        let last_week = format!("{} call back", day(-7));
        page(
            &mut f,
            "Task",
            &format!("### Next Steps\n\n* {} review\n* {yesterday}\n* undated step\n* {today_item}\n", day(1)),
            &[],
        );
        page(&mut f, "Other", &format!("### Next Steps\n\n* {last_week}\n* 26/13/40 not a date\n"), &[]);
        assert!(refresh_fixture(&mut f));
        let due_today = f.map.find_child_by_text(f.todo, DUE_TODAY_NODE_NAME).unwrap();
        let past_due = f.map.find_child_by_text(f.todo, PAST_DUE_NODE_NAME).unwrap();
        assert_eq!(f.texts(due_today), vec![todo_item_text(&today_item, "Task")]);
        assert_eq!(f.texts(past_due), vec![todo_item_text(&yesterday, "Task"), todo_item_text(&last_week, "Other")]);
        let link = f.map.link_file(f.map.children(due_today)[0]).unwrap();
        assert!(paths::same_file(&link, &page_file(&f.doc_dir, "Task")));
        // A second run changes nothing.
        assert!(!refresh_fixture(&mut f));
    }

    #[test]
    fn lists_past_due_items_newest_first() {
        let mut f = Fixture::new();
        let older = format!("{} call back", day(-7));
        let first = format!("{} pay the bill", day(-1));
        let second = format!("{} water the plants", day(-1));
        page(&mut f, "Task", &format!("### Next Steps\n\n* {older}\n* {first}\n* {second}\n"), &[]);
        refresh_fixture(&mut f);
        let past_due = f.map.find_child_by_text(f.todo, PAST_DUE_NODE_NAME).unwrap();
        // Items of the same date stay in the page's order.
        let expected: Vec<String> = [&first, &second, &older].map(|i| todo_item_text(i, "Task")).to_vec();
        assert_eq!(f.texts(past_due), expected);
    }

    #[test]
    fn leaves_out_due_items_already_in_todo() {
        let mut f = Fixture::new();
        let today_item = format!("{} send the report", day(0));
        let yesterday = format!("{} pay the bill", day(-1));
        page(&mut f, "Task", &format!("### Next Steps\n\n* {today_item}\n* {yesterday}\n"), &[]);
        todo_item(&mut f, &yesterday, "Task", None);
        refresh_fixture(&mut f);
        let past_due = f.map.find_child_by_text(f.todo, PAST_DUE_NODE_NAME).unwrap();
        assert!(f.texts(past_due).is_empty());
        let due_today = f.map.find_child_by_text(f.todo, DUE_TODAY_NODE_NAME).unwrap();
        assert_eq!(f.texts(due_today), vec![todo_item_text(&today_item, "Task")]);
    }

    #[test]
    fn creates_holders_when_missing() {
        let mut f = Fixture::new();
        assert!(refresh_fixture(&mut f));
        assert_eq!(f.texts(f.todo), vec![DUE_TODAY_NODE_NAME, PAST_DUE_NODE_NAME]);
    }
}

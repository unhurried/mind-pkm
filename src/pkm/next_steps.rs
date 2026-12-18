//! The Next Steps refresh.
//!
//! The list items under a page's `### Next Steps` heading are synced into
//! the page node's first children; children that link something (the node of
//! a page below it) stay after them, and a page whose children already match
//! is left untouched. The same refresh deletes the root > ToDo items (`<item> (<page>)`
//! linking the page file) whose text is no longer among *all* the page's Next
//! Steps items, or whose page is gone. It then fills root > ToDo > Due Today /
//! Past Due (created when missing) with the Next Steps items whose leading
//! `yy/MM/dd` date is today / before today, minus those already among ToDo's
//! direct children.
//!
//! The work is split in three so that file I/O stays off the UI thread:
//! [`snapshot`] copies what is needed from the map, [`compute`] reads the pages
//! (on a background thread) and [`apply`] makes the changes to the map.

use super::steps::{self, Step};
use super::{
    DUE_TODAY_NODE_NAME, DocType, PAST_DUE_NODE_NAME, TODO_NODE_NAME, doc_type_of, filter, page_file, page_name_of,
    todo_item_text,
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

#[derive(Debug, Clone)]
struct LinkedNode {
    id: NodeId,
    text: String,
    file: PathBuf,
    /// Below a node named `archive`.
    archived: bool,
    /// Below root > ToDo.
    in_todo: bool,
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
}

#[derive(Debug, Clone, Default)]
pub struct Update {
    doc_dir: PathBuf,
    /// As in the snapshot: one made since makes the update outdated.
    pub page_edits: u64,
    /// Page nodes (with their text when read) and their Next Steps items.
    next_steps: Vec<(NodeId, String, Vec<String>)>,
    stale_todo_items: Vec<NodeId>,
    /// The pages with Next Steps that are not only linked from an archive,
    /// in the order of the map (those linked from ToDo alone last).
    pub pages: Vec<PageSteps>,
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
        let archived = std::iter::once(id).chain(map.ancestors(id)).any(|n| filter::is_archive(map, n));
        let in_todo = todo.is_some_and(|t| map.is_ancestor(t, id));
        Some(LinkedNode { id, text: map.text(id), file, archived, in_todo })
    };
    let nodes = map.preorder(map.root()).into_iter().filter_map(node).collect();
    let todo_items = todo
        .map(|todo| map.children(todo).into_iter().map(|c| (c, map.text(c), map.link_file(c))).collect())
        .unwrap_or_default();
    Snapshot { doc_dir: doc_dir.to_path_buf(), nodes, todo_items, page_edits: 0 }
}

/// The page's Next Steps items. None when the file can't be read, so one
/// broken link doesn't interrupt the scan of the rest of the map.
pub fn read_next_step_items(page_file: &Path) -> Option<Vec<Step>> {
    Some(steps::read(&read_page(page_file).ok()?))
}

/// Reads the pages; runs off the UI thread.
pub fn compute(snapshot: &Snapshot, today: NaiveDate) -> Update {
    let dir = &snapshot.doc_dir;
    // Every page is read once, whether page nodes or ToDo items (or both) refer to it.
    let mut items_by_file: HashMap<String, Option<Vec<Step>>> = HashMap::new();
    let mut items_of = |file: &Path| -> Option<Vec<Step>> {
        items_by_file
            .entry(paths::key(file))
            .or_insert_with(|| read_next_step_items(&paths::resolve_inside(file, dir).ok()?))
            .clone()
    };

    let mut update = Update { doc_dir: dir.clone(), page_edits: snapshot.page_edits, ..Update::default() };
    let mut pages: Vec<String> = Vec::new();
    // Those listed, outside ToDo and only there.
    let mut listed: [Vec<String>; 2] = Default::default();
    for LinkedNode { id, text, file, archived, in_todo } in &snapshot.nodes {
        if doc_type_of(text, file, dir) != Some(DocType::Page) {
            continue;
        }
        if let Some(items) = items_of(&page_file(dir, text)) {
            let first = items.into_iter().map(|s| s.text).collect();
            update.next_steps.push((*id, text.clone(), first));
            if !pages.contains(text) {
                pages.push(text.clone());
            }
            let listed = &mut listed[usize::from(*in_todo)];
            if !archived && !listed.contains(text) {
                listed.push(text.clone());
            }
        }
    }

    let [outside, in_todo] = &listed;
    for page in outside.iter().chain(in_todo.iter().filter(|p| !outside.contains(p))) {
        let items = items_of(&page_file(dir, page)).unwrap_or_default();
        if !items.is_empty() {
            update.pages.push(PageSteps { page: page.clone(), items });
        }
    }

    for (node, text, linked) in &snapshot.todo_items {
        let Some(linked) = linked else { continue };
        let Some(page) = page_name_of(linked) else { continue };
        if !paths::same_file(linked, &page_file(dir, &page)) || paths::resolve_inside(linked, dir).is_err() {
            continue;
        }
        let stale = match items_of(linked) {
            None => true,
            Some(items) => !items.iter().any(|i| todo_item_text(&i.text, &page) == *text),
        };
        if stale {
            update.stale_todo_items.push(*node);
        }
    }

    for page in pages {
        for Step { text: item, .. } in items_of(&page_file(dir, &page)).unwrap_or_default() {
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

/// Applies the update to the map; nodes deleted or renamed since the snapshot
/// are skipped. Returns whether anything changed.
pub fn apply(map: &mut MindMap, update: &Update) -> bool {
    let mut changed = false;
    for (node, text, lines) in &update.next_steps {
        if !map.exists(*node) || map.text(*node) != *text {
            continue;
        }
        if !copies_match(map, *node, lines) {
            sync_children(map, *node, lines.iter().map(|l| (l.as_str(), None)), true);
            changed = true;
        }
    }
    for &stale in &update.stale_todo_items {
        if map.exists(stale) {
            map.delete(stale);
            changed = true;
        }
    }
    changed | apply_due_items(map, update)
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
        if map.child_texts(holder).iter().eq(pending.iter().map(|(text, _)| text)) {
            continue;
        }
        sync_children(map, holder, pending.iter().map(|(text, page)| (text.as_str(), Some(page.as_path()))), false);
        changed = true;
    }
    changed
}

/// Whether the children of a page node are the copies `lines`, then the
/// children that link something.
fn copies_match(map: &MindMap, node: NodeId, lines: &[String]) -> bool {
    let children = map.children(node);
    let copies = children.iter().take_while(|&&c| super::linked_file(map, c).is_none()).count();
    copies == lines.len()
        && children[copies..].iter().all(|&c| super::linked_file(map, c).is_some())
        && children[..copies].iter().zip(lines).all(|(&c, line)| map.text_ref(c) == line.as_str())
}

/// Makes the children of `parent` the given texts, in order: a child whose
/// text is wanted stays (with its id, icons and attributes) and is moved into
/// place, the others are deleted, and the missing texts are added (linking
/// the file given). With `keep_linked`, children that link something are not
/// touched: they follow the wanted ones.
fn sync_children<'a>(
    map: &mut MindMap,
    parent: NodeId,
    wanted: impl Iterator<Item = (&'a str, Option<&'a Path>)>,
    keep_linked: bool,
) {
    let mut old = map.children(parent);
    if keep_linked {
        old.retain(|&c| super::linked_file(map, c).is_none());
    }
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
                if let Some(file) = file {
                    map.set_link_file(c, file);
                }
                c
            }
        };
        debug_assert_eq!(map.index_in_parent(child), Some(index));
    }
    for c in old {
        map.delete(c);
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
    fn syncs_all_items_under_the_heading() {
        let mut f = Fixture::new();
        let text = "[assets](Task.assets)\n\n## Contents\n\n### Next Steps\n\n* First step\n- Second step\n* x\n* Third step\n* Fourth step\n\n## Journal\n";
        let n = page(&mut f, "Task", text, &[]);
        refresh_fixture(&mut f);
        assert_eq!(f.texts(n), vec!["First step", "Second step", "Third step", "Fourth step"]);
    }

    #[test]
    fn linked_children_are_kept_after_the_items() {
        let mut f = Fixture::new();
        let n = page(&mut f, "Task", "### Next Steps\n* One\n* Two\n", &[]);
        f.write_page("Child", "text\n");
        let child = f.add_page_node(n, "Child");
        let loose = f.add_child(n, "loose");
        refresh_fixture(&mut f);
        assert_eq!(f.texts(n), vec!["One", "Two", "Child"]);
        assert_eq!(f.map.children(n)[2], child);
        assert!(!f.map.exists(loose));
        // Nothing left to do: the node and its child are untouched.
        let before = f.map.children(n);
        assert!(!refresh_fixture(&mut f));
        assert_eq!(f.map.children(n), before);
    }

    #[test]
    fn copies_go_in_front_of_a_linked_child_that_was_first() {
        let mut f = Fixture::new();
        let n = page(&mut f, "Task", "### Next Steps\n* One\n", &[]);
        f.write_page("Child", "text\n");
        let child = f.add_page_node(n, "Child");
        let one = f.add_child(n, "One");
        refresh_fixture(&mut f);
        assert_eq!(f.map.children(n), vec![one, child]);
    }

    #[test]
    fn a_page_without_heading_keeps_its_linked_children() {
        let mut f = Fixture::new();
        let n = page(&mut f, "Task", "nothing\n", &["old"]);
        f.write_page("Child", "text\n");
        let child = f.add_page_node(n, "Child");
        refresh_fixture(&mut f);
        assert_eq!(f.map.children(n), vec![child]);
    }

    #[test]
    fn stops_at_the_next_heading_and_handles_crlf() {
        let mut f = Fixture::new();
        let n = page(&mut f, "Task", "### Next Steps\r\n* One\r\n#### Sub\r\n* Two\r\n", &["old"]);
        refresh_fixture(&mut f);
        assert_eq!(f.texts(n), vec!["One"]);
    }

    #[test]
    fn leaves_a_matching_page_alone() {
        let mut f = Fixture::new();
        let n = page(&mut f, "Task", "### Next Steps\n* One\n", &["One"]);
        let child = f.map.children(n)[0];
        refresh_fixture(&mut f);
        assert_eq!(f.map.children(n), vec![child]);
    }

    #[test]
    fn children_still_wanted_keep_their_nodes() {
        let mut f = Fixture::new();
        let n = page(&mut f, "Task", "### Next Steps\n* step B\n* step C\n* step A\n", &["step A", "old", "step B"]);
        let [a, old, b] = f.map.children(n)[..] else { panic!() };
        f.map.add_icon(a, "button_ok");
        refresh_fixture(&mut f);
        assert_eq!(f.texts(n), vec!["step B", "step C", "step A"]);
        let children = f.map.children(n);
        assert_eq!((children[0], children[2]), (b, a));
        assert!(f.map.has_icon(a, "button_ok"));
        assert!(!f.map.exists(old));
    }

    #[test]
    fn a_page_without_heading_loses_its_children() {
        let mut f = Fixture::new();
        let n = page(&mut f, "Task", "nothing\n", &["old"]);
        refresh_fixture(&mut f);
        assert!(f.texts(n).is_empty());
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

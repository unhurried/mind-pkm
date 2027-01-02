//! What is over and kept out of sight: archived pages and nodes, and done or
//! cancelled task pages.
//!
//! A page is archived by the front matter key `archived`, a node without a page
//! by the node attribute of that name; `status` stays the progress of a task.
//! What is below is over with it, but for open task pages that are not archived
//! themselves. A node named `archive` is the folder of former versions, which
//! keeps everything below it out of sight until it is converted.
//!
//! The map's filter counts all of these, the task lists only archiving. The
//! page states are read off the UI thread with the refresh, and by
//! `App::read_states` for the map without changing it.

use super::taskpage::{self, Status};
use super::{front, linked_file, page_name_of};
use crate::mindmap::{MindMap, NodeId};
use crate::paths;
use std::collections::{HashMap, HashSet};

/// The front matter key and the node attribute that archive.
pub const ARCHIVED_KEY: &str = "archived";

/// Whether a value of `archived` archives: any but an empty one, `false` and
/// `no`, so that one written by hand counts.
pub fn is_set(value: &str) -> bool {
    !matches!(value.trim().to_lowercase().as_str(), "" | "false" | "no")
}

/// What a page says about being over.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PageState {
    pub archived: bool,
    /// The status of a task page.
    pub task: Option<Status>,
}

pub fn read_state(text: &str) -> PageState {
    PageState {
        archived: front::get(text, ARCHIVED_KEY).is_some_and(|value| is_set(&value)),
        task: taskpage::read(text).map(|task| task.status),
    }
}

/// The states of the pages that were read, by [`paths::key`] of the page file.
pub type PageStates = HashMap<String, PageState>;

/// The state of the page the node stands for: it links `<name>.md` and is
/// named like it.
pub fn page_state(map: &MindMap, id: NodeId, states: &PageStates) -> Option<PageState> {
    let file = linked_file(map, id)?;
    let state = states.get(&paths::key(&file))?;
    (page_name_of(&file)? == map.text(id)).then_some(*state)
}

/// Why a node itself is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closed {
    Archived,
    Done,
    Cancelled,
}

/// Whether the node is a folder `archive` of former versions.
pub fn is_archive_folder(map: &MindMap, id: NodeId) -> bool {
    map.text(id).to_lowercase() == "archive"
}

/// Why the node itself is over, not counting what is above it.
pub fn closed(map: &MindMap, id: NodeId, states: &PageStates) -> Option<Closed> {
    let page = page_state(map, id, states).unwrap_or_default();
    if page.archived || map.attribute(id, ARCHIVED_KEY).is_some_and(|value| is_set(&value)) {
        return Some(Closed::Archived);
    }
    match page.task? {
        Status::Open => None,
        Status::Done => Some(Closed::Done),
        Status::Cancelled => Some(Closed::Cancelled),
    }
}

/// The nodes that are over, themselves or with a node above them.
pub fn hidden(map: &MindMap, states: &PageStates) -> HashSet<NodeId> {
    let mut hidden = HashSet::new();
    // With whether the parent is hidden, and whether it is in a folder.
    let mut stack = vec![(map.root(), false, false)];
    while let Some((id, above, in_folder)) = stack.pop() {
        let in_folder = in_folder || is_archive_folder(map, id);
        let own = closed(map, id, states).is_some();
        let open_task = !own && page_state(map, id, states).is_some_and(|p| p.task == Some(Status::Open));
        let over = in_folder || (!open_task && (own || above));
        if over {
            hidden.insert(id);
        }
        stack.extend(map.children(id).into_iter().map(|child| (child, over, in_folder)));
    }
    hidden
}

#[cfg(test)]
mod tests {
    use super::super::testutil::Fixture;
    use super::*;

    fn states(f: &Fixture, pages: &[(&str, &str)]) -> PageStates {
        pages
            .iter()
            .map(|(name, text)| (paths::key(&super::super::page_file(&f.doc_dir, name)), read_state(text)))
            .collect()
    }

    #[test]
    fn reads_the_state_of_a_page() {
        let state = |text: &str| read_state(text);
        assert_eq!(state("text"), PageState::default());
        assert_eq!(state("---\narchived: 27/01/05\n---\n"), PageState { archived: true, task: None });
        assert_eq!(
            state("---\narchived: True\nstatus: done\n---\n"),
            PageState { archived: true, task: Some(Status::Done) }
        );
        for value in ["", "false", "No"] {
            assert!(!state(&format!("---\narchived: {value}\n---\n")).archived, "{value:?}");
        }
    }

    #[test]
    fn what_is_over_takes_what_is_below_but_open_tasks() {
        let mut f = Fixture::new();
        let root = f.map.root();
        let archived = f.add_page_node(root, "Old");
        let note = f.add_child(archived, "note");
        let open = f.add_page_node(archived, "Open");
        let step = f.add_child(open, "below the open task");
        let done = f.add_page_node(root, "Done");
        let under_done = f.add_child(done, "kept notes");
        let marked = f.add_child(root, "marked");
        f.map.set_attribute(marked, ARCHIVED_KEY, Some("27/01/05"));
        let below_marked = f.add_child(marked, "x");
        // The same page under another name is no page node.
        let other = f.add_page_node(root, "Old");
        f.map.set_text(other, "read this");
        let states = states(
            &f,
            &[
                ("Old", "---\narchived: 27/01/05\n---\n"),
                ("Open", "---\nstatus: open\n---\n"),
                ("Done", "---\nstatus: done\n---\n"),
            ],
        );
        let over = hidden(&f.map, &states);
        for (node, is_over) in [
            (archived, true),
            (note, true),
            (open, false),
            (step, false),
            (done, true),
            (under_done, true),
            (marked, true),
            (below_marked, true),
            (other, false),
            (root, false),
        ] {
            assert_eq!(over.contains(&node), is_over, "{}", f.map.text(node));
        }
        assert_eq!(closed(&f.map, done, &states), Some(Closed::Done));
        assert_eq!(closed(&f.map, note, &states), None);
    }

    /// Until converted, a folder hides open tasks too, as it did.
    #[test]
    fn a_folder_of_former_versions_hides_everything_below() {
        let mut f = Fixture::new();
        let root = f.map.root();
        let folder = f.add_child(root, "Archive");
        let open = f.add_page_node(folder, "Open");
        let states = states(&f, &[("Open", "---\nstatus: open\n---\n")]);
        let over = hidden(&f.map, &states);
        assert!(over.contains(&folder) && over.contains(&open));
    }
}

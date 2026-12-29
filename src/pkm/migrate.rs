//! Conversions of a map to what the application writes now, run only when the
//! user asks for them (the Migrate menu).

use super::closed::{ARCHIVED_KEY, is_archive_folder};
use super::{DocType, TODO_NODE_NAME, doc_type, linked_file, page_file};
use crate::mindmap::{MindMap, NodeId};
use crate::paths;
use std::collections::HashSet;
use std::path::Path;

/// What converting the folders `archive` of former versions does.
#[derive(Debug, Default)]
pub struct ArchiveFolders {
    /// The folders to take apart, those inside another one first.
    pub folders: Vec<NodeId>,
    /// Folders with a link, a note or an icon of their own - a directory of old
    /// files, say: they are marked and stay as they are.
    pub kept: Vec<NodeId>,
    /// The page nodes whose page is to be marked.
    pub pages: Vec<(NodeId, String)>,
    /// The nodes to be marked themselves: those of no page, and those of a page
    /// that has a node elsewhere, which stays in sight.
    pub nodes: Vec<NodeId>,
}

impl ArchiveFolders {
    pub fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.kept.is_empty()
    }
}

/// What there is to convert, outside root > ToDo.
pub fn plan_archive_folders(map: &MindMap, doc_dir: &Path) -> ArchiveFolders {
    let todo = map.find_child_by_text(map.root(), TODO_NODE_NAME);
    let in_todo = |n: NodeId| todo.is_some_and(|t| n == t || map.is_ancestor(t, n));
    let all = map.preorder(map.root());
    let mut folders: Vec<NodeId> =
        all.iter().copied().filter(|&n| n != map.root() && is_archive_folder(map, n) && !in_todo(n)).collect();
    folders.reverse();
    let (mut kept, folders): (Vec<NodeId>, Vec<NodeId>) = folders.into_iter().partition(|&f| map.has_content(f));
    kept.retain(|&f| map.attribute(f, ARCHIVED_KEY).is_none());
    let inside: HashSet<NodeId> = folders.iter().flat_map(|&f| map.preorder(f)).collect();
    let elsewhere = |file: &Path| {
        let key = paths::key(file);
        all.iter()
            .any(|&n| !inside.contains(&n) && !in_todo(n) && linked_file(map, n).is_some_and(|f| paths::key(&f) == key))
    };
    let mut plan = ArchiveFolders { folders, kept, ..ArchiveFolders::default() };
    for &folder in &plan.folders {
        for child in map.children(folder).into_iter().filter(|&c| !is_archive_folder(map, c)) {
            let name = map.text(child);
            let page = doc_type(map, child, doc_dir) == Some(DocType::Page);
            if page && !elsewhere(&page_file(doc_dir, &name)) {
                plan.pages.push((child, name));
            } else {
                plan.nodes.push(child);
            }
        }
    }
    plan
}

/// Marks the nodes with `day`, moves what the folders hold to their places and
/// deletes the folders left empty. The `left` nodes stay where they are (their
/// pages could not be marked), and so do their folders. The pages are marked by
/// the caller.
pub fn apply_archive_folders(map: &mut MindMap, plan: &ArchiveFolders, day: &str, left: &HashSet<NodeId>) {
    for &node in plan.nodes.iter().chain(&plan.kept) {
        map.set_attribute(node, ARCHIVED_KEY, Some(day));
    }
    for &folder in &plan.folders {
        let (Some(parent), Some(mut index)) = (map.parent(folder), map.index_in_parent(folder)) else { continue };
        for child in map.children(folder).into_iter().filter(|c| !left.contains(c)) {
            map.move_node(child, parent, Some(index));
            index += 1;
        }
        // It keeps what could not be marked.
        if !map.has_children(folder) {
            map.delete(folder);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::Fixture;
    use super::*;

    #[test]
    fn folders_give_way_to_what_they_hold() {
        let mut f = Fixture::new();
        let root = f.map.root();
        let trips = f.add_child(root, "Trips");
        let now = f.add_child(trips, "now");
        let folder = f.add_child(trips, "Archive");
        let last = f.add_child(trips, "last");
        f.write_page("Kyoto", "text\n");
        f.write_page("Both", "text\n");
        let kyoto = f.add_page_node(folder, "Kyoto");
        let note = f.add_child(folder, "note");
        let inner = f.add_child(folder, "archive");
        let old = f.add_child(inner, "older");
        let both = f.add_page_node(folder, "Both");
        f.add_page_node(now, "Both");
        let below = f.add_child(note, "below");
        let todo = f.todo;
        let untouched = f.add_child(todo, "archive");
        let plan = plan_archive_folders(&f.map, &f.doc_dir);
        assert_eq!(plan.folders, [inner, folder]);
        assert_eq!(plan.pages, [(kyoto, "Kyoto".to_string())]);
        assert_eq!(plan.nodes, [old, note, both]);
        apply_archive_folders(&mut f.map, &plan, "27/01/05", &HashSet::new());
        assert_eq!(f.map.children(trips), [now, kyoto, note, old, both, last]);
        assert_eq!(f.map.children(note), [below]);
        for node in [note, old, both] {
            assert_eq!(f.map.attribute(node, ARCHIVED_KEY).as_deref(), Some("27/01/05"));
        }
        assert_eq!(f.map.attribute(kyoto, ARCHIVED_KEY), None);
        assert!(f.map.exists(untouched) && !f.map.exists(folder));
        assert!(plan_archive_folders(&f.map, &f.doc_dir).folders.is_empty());
    }

    /// A folder that links a directory (or has a note or an icon) is not taken
    /// apart: it is marked, and converting again finds nothing to do.
    #[test]
    fn a_folder_with_something_of_its_own_is_marked_and_stays() {
        let mut f = Fixture::new();
        let root = f.map.root();
        let linked = f.add_child(root, "archive");
        f.map.set_link(linked, Some("old/files"));
        let file = f.add_child(linked, "readme");
        let empty = f.add_child(root, "archive");
        f.map.set_link(empty, Some("older"));
        let plan = plan_archive_folders(&f.map, &f.doc_dir);
        assert_eq!((plan.folders.len(), plan.pages.len(), plan.nodes.len()), (0, 0, 0));
        assert_eq!(plan.kept, [empty, linked]);
        apply_archive_folders(&mut f.map, &plan, "27/01/05", &HashSet::new());
        assert_eq!(f.map.children(linked), [file]);
        assert_eq!(f.map.attribute(linked, ARCHIVED_KEY).as_deref(), Some("27/01/05"));
        assert_eq!(f.map.attribute(file, ARCHIVED_KEY), None);
        assert!(plan_archive_folders(&f.map, &f.doc_dir).is_empty());
    }

    #[test]
    fn a_page_that_is_left_keeps_its_folder() {
        let mut f = Fixture::new();
        let root = f.map.root();
        let folder = f.add_child(root, "archive");
        f.write_page("Locked", "text\n");
        let locked = f.add_page_node(folder, "Locked");
        let plan = plan_archive_folders(&f.map, &f.doc_dir);
        apply_archive_folders(&mut f.map, &plan, "27/01/05", &HashSet::from([locked]));
        assert_eq!(f.map.children(folder), [locked]);
    }
}

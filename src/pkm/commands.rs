//! The PKM commands (one per menu entry of the former Freeplane add-on),
//! independent of the UI: an `Err` is the message to show the user, and the
//! commands that ask something first are split into a check and an execution.
//!
//! Error messages are the add-on's, verbatim. A command that asks first is
//! split like `delete_targets` / `delete_question` / `delete_execute`.

use super::*;
use crate::markdown::page::read_page;
use crate::mindmap::ICON_CHECKMARK;
use chrono::NaiveDate;

/// The page template shipped with the application.
pub const DEFAULT_TEMPLATE: &str = include_str!("../../assets/template.md");
/// The template of a task page (to be preceded by its front matter): the
/// journal alone.
pub const TASK_TEMPLATE: &str = include_str!("../../assets/task-template.md");

/// The standard instructions for AI agents on a document directory, written by
/// Add / Update Claude Code Files: UTF-8, LF, no byte-order mark.
pub const AGENT_INSTRUCTIONS: &str = include_str!("../../assets/agent-instructions.md");
/// What Add / Update Claude Code Files writes, by the path in the document
/// directory: the instructions as a rules file of Claude Code, which it reads
/// beside the user's own `CLAUDE.md` or `AGENTS.md`, and the skill with its
/// script.
pub const AGENT_FILES: [(&str, &str); 3] = [
    (".claude/rules/mind-pkm.md", AGENT_INSTRUCTIONS),
    (".claude/skills/mind-pkm/SKILL.md", include_str!("../../assets/agent-skill/SKILL.md")),
    (".claude/skills/mind-pkm/scripts/mind_pkm.py", include_str!("../../assets/agent-skill/scripts/mind_pkm.py")),
];

const UNLINKED_NODE_NAME: &str = "unlinked";

fn checked_path(path: &Path, root: &Path) -> Result<PathBuf, String> {
    paths::resolve_inside(path, root).map_err(|e| format!("{}: {e}", path.display()))
}

// Retain the requested last component for case-only renames on Windows.
fn rename_destination(path: &Path, root: &Path) -> Result<PathBuf, String> {
    Ok(checked_path(path, root)?.with_file_name(paths::file_name(path)))
}

fn doc_dir_if_linked(map: &MindMap, id: NodeId) -> Result<Option<PathBuf>, String> {
    if linked_file(map, id).is_none() { Ok(None) } else { load_doc_dir(map).map(Some) }
}

// --- Open (F1) ---

/// The files of the selected page and directory nodes; other nodes are skipped.
pub fn open_targets(map: &MindMap, selection: &[NodeId]) -> Result<Vec<PathBuf>, String> {
    let doc_dir = load_doc_dir(map)?;
    Ok(selection
        .iter()
        .filter(|&&n| doc_type(map, n, &doc_dir).is_some())
        .filter_map(|&n| linked_file(map, n))
        .collect())
}

// --- Edit (F2) ---

/// What Edit does with a node: a page or directory node is renamed on disk
/// (editing the text alone would desynchronize it from the file system);
/// any other node just gets its text edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    Text,
    Rename(DocType),
}

pub fn edit_kind(map: &MindMap, selection: &[NodeId], id: NodeId) -> Result<EditKind, String> {
    if selection.len() > 1 {
        return Err("select a single node to edit.".into());
    }
    let Some(doc_dir) = doc_dir_if_linked(map, id)? else { return Ok(EditKind::Text) };
    Ok(doc_type(map, id, &doc_dir).map(EditKind::Rename).unwrap_or(EditKind::Text))
}

/// Renames the page or directory of a node to `new_name`, with the node.
pub fn rename(map: &mut MindMap, id: NodeId, kind: DocType, new_name: &str) -> Result<(), String> {
    let valid = match kind {
        DocType::Page => is_valid_name(new_name),
        DocType::Directory => is_valid_directory_name(new_name),
    };
    if !valid {
        return Err("new name includes invalid characters".into());
    }
    let doc_dir = load_doc_dir(map)?;
    if doc_type(map, id, &doc_dir) != Some(kind) {
        return Err("target is not a page or directory inside the document directory.".into());
    }
    match kind {
        DocType::Page => rename_page(map, &doc_dir, id, new_name),
        DocType::Directory => rename_directory(map, &doc_dir, id, new_name),
    }
}

fn rename_page(map: &mut MindMap, doc_dir: &Path, id: NodeId, new_name: &str) -> Result<(), String> {
    let old_name = map.text(id);
    let page_link = page_file(doc_dir, &old_name);
    let assets_link = assets_dir(doc_dir, &old_name);
    let new_page_link = page_file(doc_dir, new_name);
    let new_page = rename_destination(&new_page_link, doc_dir)?;
    let new_assets_link = assets_dir(doc_dir, new_name);
    let new_assets = rename_destination(&new_assets_link, doc_dir)?;
    let page = checked_path(&page_link, doc_dir)?;
    let assets = checked_path(&assets_link, doc_dir)?;

    // A case-only rename on a case-insensitive file system names the same file.
    let same = paths::same_file(&page, &new_page);
    if new_page.exists() && !same {
        return Err("new page file already exists.".into());
    }
    if new_assets.exists() && !paths::same_file(&assets, &new_assets) {
        return Err("new page assets directory already exists.".into());
    }
    // The other nodes of the page, found while its file is still there.
    let same_page: Vec<NodeId> = map
        .preorder(map.root())
        .into_iter()
        .filter(|&n| {
            n != id && map.text(n) == old_name && linked_file(map, n).is_some_and(|f| paths::same_file(&f, &page_link))
        })
        .collect();
    let prepared = prepare_renamed_page(&page, &page_link, &assets_link, &new_page_link, &new_assets_link)
        .map_err(|e| e.to_string())?;
    let has_assets = assets.try_exists().map_err(|e| e.to_string())?;
    std::fs::rename(&page, &new_page).map_err(|_| "failed to rename page file.")?;
    if has_assets && std::fs::rename(&assets, &new_assets).is_err() {
        return Err(restore_rename("failed to rename page assets directory.".into(), &new_page, &page));
    }
    if let Err(e) = prepared.persist(&new_page) {
        let mut error = e.error.to_string();
        if has_assets {
            error = restore_rename(error, &new_assets, &assets);
        }
        return Err(restore_rename(error, &new_page, &page));
    }

    for node in same_page {
        map.set_text(node, new_name);
        // A node that links another node keeps that link.
        if map.link_node(node).is_none() {
            map.set_link_file(node, &new_page_link);
        }
    }
    map.set_text(id, new_name);
    map.set_link_file(id, &new_page_link);
    // The ToDo items copied from this page name it too.
    rename_todo_items(map, doc_dir, &old_name, new_name);
    Ok(())
}

/// Finish all content I/O before moving either original. Publishing the temporary
/// file then either replaces the complete page or leaves the original intact.
fn prepare_renamed_page(
    page: &Path,
    page_link: &Path,
    assets: &Path,
    new_page: &Path,
    new_assets: &Path,
) -> std::io::Result<tempfile::NamedTempFile> {
    use std::io::Read;
    let mut original = std::fs::OpenOptions::new().read(true).write(true).open(page)?;
    let permissions = original.metadata()?.permissions();
    if permissions.readonly() {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    let mut text = String::new();
    original.read_to_string(&mut text)?;
    let text =
        crate::markdown::images::rename_page_references(page_link, assets, new_page, new_assets, strip_bom(&text));
    crate::markdown::page::stage_page(page, &text, permissions)
}

fn restore_rename(error: String, from: &Path, to: &Path) -> String {
    match std::fs::rename(from, to) {
        Ok(()) => error,
        Err(e) => format!("{error} Failed to restore {} to {}: {e}", from.display(), to.display()),
    }
}

fn rename_directory(map: &mut MindMap, doc_dir: &Path, id: NodeId, new_name: &str) -> Result<(), String> {
    let old = checked_path(&directory_dir(doc_dir, &map.text(id)), doc_dir)?;
    let new_link = directory_dir(doc_dir, new_name);
    let new = rename_destination(&new_link, doc_dir)?;
    if new.exists() && !paths::same_file(&old, &new) {
        return Err("new directory already exists.".into());
    }
    std::fs::rename(&old, &new).map_err(|_| "failed to rename directory.")?;
    map.set_text(id, new_name);
    map.set_link_file(id, &new_link);
    Ok(())
}

// --- New Page (F9) / New Directory (F10) ---

/// Creates the page `<docDir>/<text>.md` from the template, with its assets
/// directory, and links the node to it. Returns the page file (to be opened).
pub fn new_page(map: &mut MindMap, id: NodeId, template: &str, today: NaiveDate) -> Result<PathBuf, String> {
    let doc_dir = load_doc_dir(map)?;
    let name = map.text(id);
    if is_valid_name(&name) {
        let page_link = page_file(&doc_dir, &name);
        let page = checked_path(&page_link, &doc_dir)?;
        if page.exists() && page.is_file() {
            map.set_link_file(id, &page_link);
            return Err("page file already exists.".into());
        }
    }
    let page_link = new_page_file(&doc_dir, &name, template, today)?;
    map.set_link_file(id, &page_link);
    Ok(page_link)
}

/// Creates the page `<docDir>/<name>.md` from the template, with its assets
/// directory, and returns the page file. An existing page is an error.
pub fn new_page_file(doc_dir: &Path, name: &str, template: &str, today: NaiveDate) -> Result<PathBuf, String> {
    if !is_valid_name(name) {
        return Err("page name includes invalid characters".into());
    }
    let page_link = page_file(doc_dir, name);
    let page = checked_path(&page_link, doc_dir)?;
    if page.exists() {
        return Err("page file already exists.".into());
    }
    let assets = checked_path(&assets_dir(doc_dir, name), doc_dir)?;
    if assets.exists() {
        return Err("page assets directory already exists.".into());
    }
    let template = strip_bom(template);
    let text = template.replace("${today}", &today.format(DATE_FORMAT).to_string());
    let mut builder = tempfile::Builder::new();
    builder.prefix(".mind-pkm-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Match an ordinary new page's permissions, subject to the user's umask.
        builder.permissions(std::fs::Permissions::from_mode(0o666));
    }
    let mut staged = builder.tempfile_in(page.parent().unwrap()).map_err(|e| e.to_string())?;
    crate::markdown::page::write_page_to(&mut staged, &text).map_err(|e| e.to_string())?;
    std::fs::create_dir(&assets).map_err(|e| e.to_string())?;
    if let Err(e) = staged.persist_noclobber(&page) {
        return Err(undo_assets_creation(e.error, &assets));
    }
    Ok(page_link)
}

/// Creates the directory `<docDir>/<text>/` and links the node to it.
pub fn new_directory(map: &mut MindMap, id: NodeId) -> Result<PathBuf, String> {
    let doc_dir = load_doc_dir(map)?;
    let name = map.text(id);
    if !is_valid_directory_name(&name) {
        return Err("directory name includes invalid characters".into());
    }
    let dir_link = directory_dir(&doc_dir, &name);
    let dir = checked_path(&dir_link, &doc_dir)?;
    if dir.exists() {
        return Err("directory already exists.".into());
    }
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    map.set_link_file(id, &dir_link);
    Ok(dir_link)
}

// --- Delete (F11) ---

/// The nodes to delete (a node under another selected node goes with that
/// node; the root is never deleted), each with the kind of document it links
/// when it is a page or directory node: their files go too, any other node is
/// deleted alone.
pub fn delete_targets(map: &MindMap, selection: &[NodeId]) -> Vec<(NodeId, Option<DocType>)> {
    let doc_dir = load_doc_dir(map).ok();
    let nodes: Vec<NodeId> = selection.iter().copied().filter(|&n| n != map.root()).collect();
    sorted_selection(map, &nodes)
        .into_iter()
        .map(|n| (n, doc_dir.as_deref().and_then(|d| doc_type(map, n, d))))
        .collect()
}

pub fn delete_question(map: &MindMap, targets: &[(NodeId, Option<DocType>)]) -> String {
    let describe = |(n, t): &(NodeId, Option<DocType>)| match t {
        Some(DocType::Page) => format!("\"{}\"", map.text(*n)),
        Some(DocType::Directory) => format!("directory \"{}\"", map.text(*n)),
        None => format!("node \"{}\"", map.text(*n)),
    };
    if targets.len() == 1 {
        format!("Are you sure to delete {}?", describe(&targets[0]))
    } else {
        let list: Vec<String> = targets.iter().map(describe).collect();
        format!("Are you sure to delete the following?\n{}", list.join("\n"))
    }
}

/// Deletes the targets' files with `remove` (given the existing files of one
/// target at a time: a page and its assets directory, or a directory; the
/// application moves them to the Recycle Bin), then their nodes. A target
/// whose files can't be removed keeps its node and is reported; a node that
/// is neither a page nor a directory has no files and simply goes.
pub fn delete_execute(
    map: &mut MindMap,
    targets: &[(NodeId, Option<DocType>)],
    remove: &mut dyn FnMut(&[PathBuf]) -> Result<(), String>,
) -> Result<(), String> {
    let doc_dir = if targets.iter().any(|(_, t)| t.is_some()) { Some(load_doc_dir(map)?) } else { None };
    let (mut failed_pages, mut failed_dirs) = (Vec::new(), Vec::new());
    for &(n, t) in targets {
        if !map.exists(n) {
            continue;
        }
        let name = map.text(n);
        let (Some(t), Some(doc_dir)) = (t, &doc_dir) else {
            map.delete(n);
            continue;
        };
        let (files, failed) = match t {
            DocType::Page => (vec![page_file(doc_dir, &name), assets_dir(doc_dir, &name)], &mut failed_pages),
            DocType::Directory => (vec![directory_dir(doc_dir, &name)], &mut failed_dirs),
        };
        // Checked again, whatever the targets came from: nothing outside the
        // document directory, nor the directory itself, is ever removed.
        let resolved: Result<Vec<_>, _> = files.iter().map(|f| paths::resolve_inside(f, doc_dir)).collect();
        let inside = resolved.is_ok();
        let files: Vec<PathBuf> = resolved.unwrap_or_default().into_iter().filter(|f| f.exists()).collect();
        if !inside || (!files.is_empty() && remove(&files).is_err()) {
            failed.push(name);
            continue;
        }
        map.delete(n);
    }
    let mut errors = Vec::new();
    if !failed_pages.is_empty() {
        errors.push(format!("failed to delete page: {}", failed_pages.join(", ")));
    }
    if !failed_dirs.is_empty() {
        errors.push(format!("failed to delete directory: {}", failed_dirs.join(", ")));
    }
    if errors.is_empty() { Ok(()) } else { Err(errors.join("\n")) }
}

// --- Add Assets ---

/// The existing assets directory of the selected page.
pub fn assets_open_target(map: &MindMap, selection: &[NodeId], id: NodeId) -> Result<PathBuf, String> {
    if selection.len() != 1 {
        return Err("select a single page to open its assets directory.".into());
    }
    let doc_dir = load_doc_dir(map)?;
    if doc_type(map, id, &doc_dir) != Some(DocType::Page) {
        return Err("target node is not a page.".into());
    }
    let assets = assets_dir(&doc_dir, &map.text(id));
    checked_path(&assets, &doc_dir)?;
    if !assets.is_dir() {
        return Err("page assets directory is missing.".into());
    }
    Ok(assets)
}

/// Creates the page's assets directory and links it from the top of the page.
pub fn add_assets(map: &MindMap, selection: &[NodeId], id: NodeId) -> Result<(), String> {
    if selection.len() > 1 {
        return Err("select a single page to add assets to.".into());
    }
    let doc_dir = load_doc_dir(map)?;
    if doc_type(map, id, &doc_dir) != Some(DocType::Page) {
        return Err("target node is not a page.".into());
    }
    let name = map.text(id);
    let page = checked_path(&page_file(&doc_dir, &name), &doc_dir)?;
    let assets = checked_path(&assets_dir(&doc_dir, &name), &doc_dir)?;
    if assets.exists() {
        return Err("page assets directory already exists.".into());
    }
    use std::io::Read;
    let mut original = std::fs::OpenOptions::new().read(true).write(true).open(&page).map_err(|e| e.to_string())?;
    let permissions = original.metadata().map_err(|e| e.to_string())?.permissions();
    let mut text = String::new();
    original.read_to_string(&mut text).map_err(|e| e.to_string())?;
    drop(original);
    let line_end = if text.find('\n').is_some_and(|i| text[..i].ends_with('\r')) { "\r\n" } else { "\n" };
    let text = format!("[assets]({}){line_end}{line_end}{}", paths::file_name(&assets), strip_bom(&text));
    let staged = crate::markdown::page::stage_page(&page, &text, permissions).map_err(|e| e.to_string())?;
    std::fs::create_dir(&assets).map_err(|e| e.to_string())?;
    staged.persist(&page).map(|_| ()).map_err(|e| undo_assets_creation(e.error, &assets))
}

fn undo_assets_creation(error: std::io::Error, assets: &Path) -> String {
    match std::fs::remove_dir(assets) {
        Ok(()) => error.to_string(),
        Err(e) => format!("{error}. Failed to remove {}: {e}", assets.display()),
    }
}

// --- Add to ToDo (F8) ---

/// Puts the selected task pages at the top of root > ToDo, keeping their order,
/// but those there already. Returns the new nodes.
pub fn add_to_todo(map: &mut MindMap, selection: &[NodeId]) -> Result<Vec<NodeId>, String> {
    map.find_child_by_text(map.root(), TODO_NODE_NAME).ok_or("ToDo node is missing.")?;
    let doc_dir = load_doc_dir(map)?;
    let is_task = |n: NodeId| {
        doc_type(map, n, &doc_dir) == Some(DocType::Page)
            && checked_path(&page_file(&doc_dir, &map.text(n)), &doc_dir)
                .ok()
                .and_then(|file| read_page(&file).ok())
                .is_some_and(|text| taskpage::read(&text).is_some())
    };
    let others: Vec<String> = selection.iter().filter(|&&n| !is_task(n)).map(|&n| map.text(n)).collect();
    if !others.is_empty() {
        return Err(format!("not a task page: {}", others.join(", ")));
    }
    let names: Vec<String> = selection.iter().map(|&n| map.text(n)).collect();
    tasks::add_pages_to_todo(map, &doc_dir, &names)
}

// --- Toggle Checkmark (F7) ---

pub fn toggle_checkmark(map: &mut MindMap, selection: &[NodeId]) {
    for &n in selection {
        if map.has_icon(n, ICON_CHECKMARK) {
            map.remove_icon(n, ICON_CHECKMARK);
        } else {
            map.add_icon(n, ICON_CHECKMARK);
        }
    }
}

// --- Fold One Level (F3) / Unfold One Level (F4) ---
// The same algorithm as Freeplane's FoldOneLevelAction / UnfoldOneLevelAction.

fn max_depth(map: &MindMap, n: NodeId) -> usize {
    if map.is_folded(n) || !map.has_children(n) {
        return map.depth(n);
    }
    map.children(n).iter().map(|&c| max_depth(map, c)).max().unwrap_or(0)
}

fn min_depth(map: &MindMap, n: NodeId) -> usize {
    if map.is_folded(n) {
        return map.depth(n);
    }
    map.children(n).iter().map(|&c| min_depth(map, c)).min().unwrap_or(usize::MAX)
}

fn fold_all(map: &mut MindMap, n: NodeId) {
    for d in map.preorder(n) {
        if map.has_children(d) {
            map.set_folded(d, true);
        }
    }
}

fn fold_stage(map: &mut MindMap, n: NodeId, stage: usize) {
    if map.depth(n) < stage {
        map.set_folded(n, false);
        for c in map.children(n) {
            fold_stage(map, c, stage);
        }
    } else {
        fold_all(map, n);
    }
}

pub fn fold_one_level(map: &mut MindMap, n: NodeId) {
    let stage = max_depth(map, n).saturating_sub(1);
    fold_stage(map, n, stage);
}

pub fn unfold_one_level(map: &mut MindMap, n: NodeId) {
    let stage = min_depth(map, n).saturating_add(1);
    fold_stage(map, n, stage);
}

// --- Find Unlinked ---

/// Whether the file is one AI agents read their instructions from, no page of
/// the user's.
fn is_agent_instructions(file: &Path) -> bool {
    let name = paths::file_name(file);
    ["CLAUDE.md", "CLAUDE.local.md", "AGENTS.md"].iter().any(|n| name.eq_ignore_ascii_case(n))
}

/// Lists the pages, directories and orphaned assets directories of the document
/// directory that no node links under root > unlinked (rebuilt on each run),
/// but for the instructions for AI agents.
pub fn find_unlinked(map: &mut MindMap) -> Result<NodeId, String> {
    let doc_dir = load_doc_dir(map)?;
    let root = map.root();
    // Prepared before collecting the linked files, so that the previous
    // unlinked node's own links don't count as "linked".
    let unlinked = match map.find_child_by_text(root, UNLINKED_NODE_NAME) {
        Some(n) => {
            map.delete_children(n);
            n
        }
        // A child of the root goes to the right side.
        None => map.add_child(root, UNLINKED_NODE_NAME),
    };
    let linked = collect_nodes_by_linked_file(map, root);
    let is_linked = |p: &Path| linked.contains_key(&paths::key(p));

    let mut entries: Vec<PathBuf> =
        std::fs::read_dir(&doc_dir).map_err(|e| e.to_string())?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    let (mut pages, mut dirs, mut assets) = (Vec::new(), Vec::new(), Vec::new());
    for entry in entries {
        // The search index, the skill for AI agents, .git: no documents.
        if entry.is_dir() && paths::file_name(&entry).starts_with('.') {
            continue;
        }
        if entry.is_file() {
            if let Some(name) = page_name_of(&entry)
                && !is_linked(&entry)
                && !is_agent_instructions(&entry)
            {
                pages.push((name, entry));
            }
        } else if let Some(page) = page_file_of_assets_dir(&entry) {
            if !page.exists() {
                assets.push((paths::file_name(&entry), entry));
            }
        } else if !is_linked(&entry) {
            dirs.push((paths::file_name(&entry), entry));
        }
    }
    for (label, items) in [("page", pages), ("directory", dirs), ("asset", assets)] {
        let category = map.add_child(unlinked, label);
        for (name, path) in items {
            let c = map.add_child(category, &name);
            map.set_link_file(c, &path);
        }
    }
    Ok(unlinked)
}

// --- Add / Update Claude Code Files ---

/// How the standard files for AI agents in a document directory differ from
/// those of this version, by their paths in `AGENT_FILES`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct AgentFiles {
    pub missing: Vec<&'static str>,
    /// Something else is there (a link is not read: it may lead out of the directory).
    pub differing: Vec<&'static str>,
}

/// The sentence of the `CLAUDE.md` that earlier versions wrote to the document
/// directory, in place of the rules file.
pub const EARLIER_INSTRUCTIONS_MARK: &str = "This file is written by Mind PKM (PKM > Add / Update CLAUDE.md)";

/// The `CLAUDE.md` an earlier version wrote, if it is there: a file that says
/// so. A link is not read, as it may lead out of the directory.
pub fn earlier_instructions(doc_dir: &Path) -> Option<PathBuf> {
    let file = doc_dir.join("CLAUDE.md");
    if !std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file()) {
        return None;
    }
    let text = std::fs::read(&file).ok()?;
    String::from_utf8_lossy(&text).contains(EARLIER_INSTRUCTIONS_MARK).then_some(file)
}

/// Looks at the standard files in `doc_dir` without changing anything.
pub fn agent_files_check(doc_dir: &Path) -> Result<AgentFiles, String> {
    let mut found = AgentFiles::default();
    for (name, text) in AGENT_FILES {
        let failed = |e: std::io::Error| format!("could not read {name}: {e}");
        let file = doc_dir.join(name);
        // No directory on the way may be a link.
        let parent = file.parent().filter(|p| *p != doc_dir);
        parent.map_or(Ok(PathBuf::new()), |p| paths::resolve_inside(p, doc_dir)).map_err(failed)?;
        match std::fs::symlink_metadata(&file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => found.missing.push(name),
            Err(e) => return Err(failed(e)),
            Ok(m) if m.is_dir() => return Err(format!("{name} is a directory.")),
            Ok(m) if m.is_file() && std::fs::read(&file).map_err(failed)? == text.as_bytes() => {}
            Ok(_) => found.differing.push(name),
        }
    }
    Ok(found)
}

/// Writes the standard files to `doc_dir`, replacing what is there. Each goes
/// through a file of the same directory that is then renamed, so a failure
/// keeps the old file and a link of that name is replaced, never followed.
pub fn agent_files_write(doc_dir: &Path) -> Result<(), String> {
    // Nothing is written when one of the places can't be, whoever asks.
    let AgentFiles { missing, differing } = agent_files_check(doc_dir)?;
    for (name, text) in AGENT_FILES.iter().filter(|(n, _)| missing.contains(n) || differing.contains(n)) {
        let file = doc_dir.join(name);
        let temporary = file.with_file_name(format!(".{}.tmp", paths::file_name(&file)));
        let made = file.parent().map_or(Ok(()), std::fs::create_dir_all);
        let result =
            made.and_then(|()| std::fs::write(&temporary, text)).and_then(|()| std::fs::rename(&temporary, &file));
        if let Err(e) = result {
            let _ = std::fs::remove_file(&temporary);
            return Err(format!("could not write {name}: {e}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testutil::Fixture;
    use super::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2024, 5, 10).unwrap()
    }

    /// Removes the files for good (the application moves them to the Recycle Bin).
    fn remove_files(files: &[PathBuf]) -> Result<(), String> {
        for f in files {
            let result = if f.is_dir() { std::fs::remove_dir_all(f) } else { std::fs::remove_file(f) };
            result.map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    #[test]
    fn open_assets_requires_one_page_with_an_existing_directory() {
        let mut f = Fixture::new();
        let root = f.map.root();
        let page = f.add_page_node(root, "My Page");
        f.write_page("My Page", "content");
        let assets = f.doc_dir.join("My Page.assets");
        assert_eq!(assets_open_target(&f.map, &[page], page).unwrap_err(), "page assets directory is missing.");
        assert!(!assets.exists());
        std::fs::create_dir(&assets).unwrap();
        assert_eq!(assets_open_target(&f.map, &[page], page).unwrap(), assets);
        assert_eq!(
            assets_open_target(&f.map, &[page, root], page).unwrap_err(),
            "select a single page to open its assets directory."
        );
        assert_eq!(assets_open_target(&f.map, &[root], root).unwrap_err(), "target node is not a page.");
    }

    #[test]
    fn new_page_creates_page_from_template() {
        let mut f = Fixture::new();
        let root = f.map.root();
        let n = f.add_child(root, "My Page");
        let page = new_page(&mut f.map, n, DEFAULT_TEMPLATE, today()).unwrap();
        assert!(f.doc_dir.join("My Page.assets").is_dir());
        let text = read_page(&page).unwrap();
        assert_eq!(text, "## Contents\r\n\r\n");
        assert_eq!(doc_type(&f.map, n, &f.doc_dir), Some(DocType::Page));
    }

    #[test]
    fn a_task_page_template_has_a_journal_for_today_alone() {
        let mut f = Fixture::new();
        let root = f.map.root();
        let n = f.add_child(root, "My Task");
        let template = crate::pkm::taskpage::made_task(strip_bom(TASK_TEMPLATE), None);
        let page = new_page(&mut f.map, n, &template, today()).unwrap();
        let text = read_page(&page).unwrap();
        assert_eq!(text, "---\r\nstatus: open\r\n---\r\n## Journal\r\n\r\n### 24/05/10\r\n\r\n* \r\n");
        assert!(crate::pkm::taskpage::read(&text).is_some());
    }

    #[test]
    fn new_page_links_an_existing_page_instead_of_overwriting() {
        let mut f = Fixture::new();
        let root = f.map.root();
        f.write_page("P", "keep");
        let n = f.add_child(root, "P");
        assert_eq!(new_page(&mut f.map, n, DEFAULT_TEMPLATE, today()).unwrap_err(), "page file already exists.");
        assert_eq!(read_page(&page_file(&f.doc_dir, "P")).unwrap(), "keep");
        assert_eq!(doc_type(&f.map, n, &f.doc_dir), Some(DocType::Page));
        let bad = f.add_child(root, "a/b");
        assert!(new_page(&mut f.map, bad, DEFAULT_TEMPLATE, today()).is_err());
    }

    #[test]
    fn rename_page_moves_files_and_rewrites_references() {
        let mut f = Fixture::new();
        let root = f.map.root();
        f.write_page("C++ Memo", "[assets](C++ Memo.assets)\nsee C++ Memo.md\n");
        std::fs::create_dir(assets_dir(&f.doc_dir, "C++ Memo")).unwrap();
        let n = f.add_page_node(root, "C++ Memo");
        let todo = f.todo;
        let item = f.add_page_node(todo, "C++ Memo");
        f.map.set_text(item, "step (C++ Memo)");
        let sel = [n];
        assert_eq!(edit_kind(&f.map, &sel, n).unwrap(), EditKind::Rename(DocType::Page));
        rename(&mut f.map, n, DocType::Page, "Rust Memo").unwrap();
        assert!(!page_file(&f.doc_dir, "C++ Memo").exists());
        assert!(assets_dir(&f.doc_dir, "Rust Memo").is_dir());
        assert_eq!(
            read_page(&page_file(&f.doc_dir, "Rust Memo")).unwrap(),
            "[assets](Rust Memo.assets)\nsee Rust Memo.md\n"
        );
        assert_eq!(f.map.text(n), "Rust Memo");
        assert_eq!(doc_type(&f.map, n, &f.doc_dir), Some(DocType::Page));
        assert_eq!(f.map.text(item), "step (Rust Memo)");
    }

    #[cfg(unix)]
    #[test]
    fn pkm_page_commands_refuse_linked_page_entries() {
        use std::os::unix::fs::symlink;

        let mut f = Fixture::new();
        let destination = f.dir.path().join("discard.md");
        let path = page_file(&f.doc_dir, "Draft");
        symlink(&destination, &path).unwrap();
        let root = f.map.root();
        let node = f.add_page_node(root, "Draft");
        assert!(new_page(&mut f.map, node, DEFAULT_TEMPLATE, today()).is_err());
        assert!(!destination.exists());
        assert!(!assets_dir(&f.doc_dir, "Draft").exists());

        write_page(&destination, "outside").unwrap();
        assert!(add_assets(&f.map, &[node], node).is_err());
        assert!(rename(&mut f.map, node, DocType::Page, "Renamed").is_err());
        assert_eq!(read_page(&destination).unwrap(), "outside");
        assert!(path.symlink_metadata().unwrap().is_symlink());
    }

    #[test]
    fn rename_page_preserves_other_files_and_only_rewrites_original_references_once() {
        let mut f = Fixture::new();
        let page = f.write_page(
            "Note",
            concat!(
                "[self](./Note.md#part) ![photo](Note.assets/p.png)\r\n",
                "[other](OtherNote.md) ![other](OtherNote.assets/p.png) [space](My Note.md)\r\n",
                "[subdir](sub/Note.md) [web](https://example.org/Note.md) [backup](Note.md.bak)\r\n\r\n",
                "[ref]: <My Note.md>\r\n[self]: ./Note.md#top\r\n\r\n",
                "See Note.md, OtherNote.md and Note.md.bak.\r\n",
            ),
        );
        let root = f.map.root();
        let n = f.add_page_node(root, "Note");
        rename(&mut f.map, n, DocType::Page, "Note.assets copy").unwrap();
        assert!(!page.exists());
        assert_eq!(
            read_page(&f.doc_dir.join("Note.assets copy.md")).unwrap(),
            concat!(
                "[self](./Note.assets copy.md#part) ![photo](Note.assets copy.assets/p.png)\r\n",
                "[other](OtherNote.md) ![other](OtherNote.assets/p.png) [space](My Note.md)\r\n",
                "[subdir](sub/Note.md) [web](https://example.org/Note.md) [backup](Note.md.bak)\r\n\r\n",
                "[ref]: <My Note.md>\r\n[self]: <./Note.assets copy.md#top>\r\n\r\n",
                "See Note.assets copy.md, OtherNote.md and Note.md.bak.\r\n",
            )
        );
    }

    #[test]
    fn rename_page_failure_keeps_original_files_and_links_for_retry() {
        let mut f = Fixture::new();
        let page = f.write_page("Note", "[self](Note.md)");
        let assets = assets_dir(&f.doc_dir, "Note");
        std::fs::create_dir(&assets).unwrap();
        std::fs::write(assets.join("photo"), b"attachment").unwrap();
        let root = f.map.root();
        let n = f.add_page_node(root, "Note");
        let todo = f.todo;
        let item = f.add_page_node(todo, "Note");
        f.map.set_text(item, "step (Note)");
        let original = std::fs::read(&page).unwrap();
        let permissions = std::fs::metadata(&page).unwrap().permissions();
        let mut readonly = permissions.clone();
        readonly.set_readonly(true);
        std::fs::set_permissions(&page, readonly).unwrap();
        assert!(rename(&mut f.map, n, DocType::Page, "Memo").is_err());
        assert_eq!(std::fs::read(&page).unwrap(), original);
        assert_eq!(std::fs::read(assets.join("photo")).unwrap(), b"attachment");
        assert!(!f.doc_dir.join("Memo.md").exists());
        assert!(!f.doc_dir.join("Memo.assets").exists());
        assert_eq!(f.map.text(n), "Note");
        assert_eq!(f.map.text(item), "step (Note)");
        assert_eq!(f.map.link_file(n).unwrap(), page);
        assert_eq!(f.map.link_file(item).unwrap(), page);
        std::fs::set_permissions(&page, permissions).unwrap();
        rename(&mut f.map, n, DocType::Page, "Memo").unwrap();
        assert_eq!(read_page(&f.doc_dir.join("Memo.md")).unwrap(), "[self](Memo.md)");
        assert_eq!(std::fs::read(f.doc_dir.join("Memo.assets/photo")).unwrap(), b"attachment");
    }

    #[test]
    fn rename_page_renames_its_past_due_items() {
        let mut f = Fixture::new();
        let root = f.map.root();
        f.write_page("Task", "### Next Steps\n\n* 24/05/09 pay the bill\n");
        let n = f.add_page_node(root, "Task");
        let todo = f.todo;
        let item = f.add_page_node(todo, "Task");
        f.map.set_text(item, "24/05/09 pay the bill (Task)");
        rename(&mut f.map, n, DocType::Page, "Chores").unwrap();
        assert_eq!(f.map.text(item), "24/05/09 pay the bill (Chores)");
        assert!(paths::same_file(&f.map.link_file(item).unwrap(), &page_file(&f.doc_dir, "Chores")));
    }

    #[test]
    fn rename_refuses_conflicts_and_bad_names() {
        let mut f = Fixture::new();
        let root = f.map.root();
        f.write_page("A", "");
        f.write_page("B", "");
        let n = f.add_page_node(root, "A");
        assert_eq!(rename(&mut f.map, n, DocType::Page, "B").unwrap_err(), "new page file already exists.");
        std::fs::create_dir(assets_dir(&f.doc_dir, "C")).unwrap();
        assert_eq!(rename(&mut f.map, n, DocType::Page, "C").unwrap_err(), "new page assets directory already exists.");
        assert_eq!(rename(&mut f.map, n, DocType::Page, "x:y").unwrap_err(), "new name includes invalid characters");
        let plain = f.add_child(root, "plain");
        assert_eq!(edit_kind(&f.map, &[plain], plain).unwrap(), EditKind::Text);
        assert!(edit_kind(&f.map, &[plain, n], plain).is_err());
    }

    #[test]
    fn rename_directory() {
        let mut f = Fixture::new();
        let root = f.map.root();
        std::fs::create_dir(f.doc_dir.join("D")).unwrap();
        let n = f.add_dir_node(root, "D");
        rename(&mut f.map, n, DocType::Directory, "E").unwrap();
        assert!(f.doc_dir.join("E").is_dir());
        assert_eq!(doc_type(&f.map, n, &f.doc_dir), Some(DocType::Directory));
    }

    #[test]
    fn delete_pages_and_directories() {
        let mut f = Fixture::new();
        let root = f.map.root();
        f.write_page("P", "");
        std::fs::create_dir(assets_dir(&f.doc_dir, "P")).unwrap();
        std::fs::create_dir_all(f.doc_dir.join("D")).unwrap();
        f.write_page("Q", "");
        let p = f.add_page_node(root, "P");
        let d = f.add_dir_node(root, "D");
        let q = f.add_page_node(d, "Q");
        let plain = f.add_child(root, "plain");
        let targets = delete_targets(&f.map, &[q, p, d, root]);
        assert_eq!(targets, vec![(p, Some(DocType::Page)), (d, Some(DocType::Directory))]);
        assert_eq!(delete_question(&f.map, &targets), "Are you sure to delete the following?\n\"P\"\ndirectory \"D\"");
        let mut removed = Vec::new();
        delete_execute(&mut f.map, &targets, &mut |files| {
            removed.push(files.to_vec());
            remove_files(files)
        })
        .unwrap();
        // One removal per target: a page with its assets directory, a directory.
        let d = f.doc_dir.canonicalize().unwrap();
        assert_eq!(removed, vec![vec![d.join("P.md"), d.join("P.assets")], vec![d.join("D")]]);
        assert!(!page_file(&f.doc_dir, "P").exists() && !assets_dir(&f.doc_dir, "P").exists());
        assert!(!f.doc_dir.join("D").exists());
        assert!(!f.map.exists(p) && !f.map.exists(q) && f.map.exists(plain));
    }

    #[test]
    fn delete_plain_nodes() {
        let mut f = Fixture::new();
        let root = f.map.root();
        f.write_page("P", "");
        let p = f.add_page_node(root, "P");
        let plain = f.add_child(root, "plain");
        let below = f.add_child(plain, "below");
        let targets = delete_targets(&f.map, &[plain, below, p]);
        assert_eq!(targets, vec![(p, Some(DocType::Page)), (plain, None)]);
        assert_eq!(delete_question(&f.map, &targets), "Are you sure to delete the following?\n\"P\"\nnode \"plain\"");
        assert_eq!(delete_question(&f.map, &targets[1..]), "Are you sure to delete node \"plain\"?");
        let mut removed = Vec::new();
        delete_execute(&mut f.map, &targets, &mut |files| {
            removed.push(files.to_vec());
            remove_files(files)
        })
        .unwrap();
        // Only the page has files.
        assert_eq!(removed.len(), 1);
        assert!(!f.map.exists(p) && !f.map.exists(plain) && !f.map.exists(below));
        // Without a document directory every node is a plain one.
        let mut g = Fixture::new();
        let config = g.map.children(g.map.root())[0];
        g.map.delete(config);
        let n = g.add_child(g.map.root(), "n");
        let targets = delete_targets(&g.map, &[n]);
        assert_eq!(targets, vec![(n, None)]);
        delete_execute(&mut g.map, &targets, &mut remove_files).unwrap();
        assert!(!g.map.exists(n));
        assert!(delete_targets(&g.map, &[g.map.root()]).is_empty());
    }

    #[test]
    fn a_failed_removal_keeps_the_node() {
        let mut f = Fixture::new();
        let root = f.map.root();
        f.write_page("P", "");
        std::fs::create_dir(f.doc_dir.join("D")).unwrap();
        let p = f.add_page_node(root, "P");
        let d = f.add_dir_node(root, "D");
        let targets = delete_targets(&f.map, &[p, d]);
        let err = delete_execute(&mut f.map, &targets, &mut |_| Err("in use".into())).unwrap_err();
        assert_eq!(err, "failed to delete page: P\nfailed to delete directory: D");
        assert!(f.map.exists(p) && f.map.exists(d));
        assert!(page_file(&f.doc_dir, "P").exists() && f.doc_dir.join("D").is_dir());
    }

    /// Whatever the nodes' texts and links, F11 never removes the document
    /// directory or anything outside it - not even when handed targets directly.
    #[test]
    fn delete_never_leaves_the_document_directory() {
        // Texts that, joined to the document directory, resolve to it, its
        // parent or a sibling (Windows strips trailing dots and spaces).
        let texts = ["", " ", ".", "..", "...", ". ", "../outside", "../docs", "a/../..", "CON"];
        for text in texts {
            let mut f = Fixture::new();
            let (doc_dir, parent) = (f.doc_dir.clone(), f.dir.path().to_path_buf());
            let map_file = parent.join("map.mm");
            let outside = parent.join("outside");
            std::fs::create_dir(&outside).unwrap();
            std::fs::write(outside.join("keep.md"), "").unwrap();
            std::fs::write(parent.join("outside.md"), "").unwrap();
            let kept_page = f.write_page("kept", "");
            let root = f.map.root();
            let links = [
                doc_dir.clone(),
                parent.clone(),
                outside.clone(),
                parent.join("outside.md"),
                page_file(&doc_dir, text),
                directory_dir(&doc_dir, text),
            ];
            let nodes: Vec<NodeId> = links
                .iter()
                .map(|link| {
                    let n = f.add_child(root, text);
                    f.map.set_link_file(n, link);
                    n
                })
                .collect();
            for n in nodes {
                let targets = delete_targets(&f.map, &[n]);
                let _ = delete_execute(&mut f.map, &targets, &mut remove_files);
                let forced = [(n, Some(DocType::Page)), (n, Some(DocType::Directory))];
                let _ = delete_execute(&mut f.map, &forced, &mut remove_files);
            }
            for kept in [&doc_dir, &kept_page, &outside.join("keep.md"), &parent.join("outside.md"), &map_file] {
                assert!(kept.exists(), "{text:?} removed {}", kept.display());
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn delete_rechecks_links_inserted_after_target_selection() {
        use std::os::unix::fs::symlink;
        let mut f = Fixture::new();
        f.write_page("P", "page");
        let assets = assets_dir(&f.doc_dir, "P");
        std::fs::create_dir(&assets).unwrap();
        let root = f.map.root();
        let p = f.add_page_node(root, "P");
        let targets = delete_targets(&f.map, &[p]);
        let outside = f.dir.path().join("outside");
        std::fs::create_dir(&outside).unwrap();
        std::fs::write(outside.join("keep.txt"), "keep").unwrap();
        std::fs::remove_dir(&assets).unwrap();
        symlink(&outside, &assets).unwrap();
        assert!(delete_execute(&mut f.map, &targets, &mut |_| panic!("must not call remover")).is_err());
        assert!(f.map.exists(p));
        assert_eq!(std::fs::read_to_string(outside.join("keep.txt")).unwrap(), "keep");
        assert!(page_file(&f.doc_dir, "P").exists());
    }

    #[test]
    fn rejects_names_the_file_system_would_resolve_differently() {
        let mut f = Fixture::new();
        let root = f.map.root();
        for name in ["", "aux", "..", "a\nb"] {
            let n = f.add_child(root, name);
            assert_eq!(
                new_page(&mut f.map, n, DEFAULT_TEMPLATE, today()).unwrap_err(),
                "page name includes invalid characters"
            );
            assert_eq!(new_directory(&mut f.map, n).unwrap_err(), "directory name includes invalid characters");
        }
        let dotted = f.add_child(root, "Plan.");
        assert_eq!(new_directory(&mut f.map, dotted).unwrap_err(), "directory name includes invalid characters");
        // A page name may end with a dot: its files end in ".md" / ".assets".
        let page = new_page(&mut f.map, dotted, DEFAULT_TEMPLATE, today()).unwrap();
        assert_eq!(page, f.doc_dir.join("Plan..md"));
        std::fs::create_dir(f.doc_dir.join("D")).unwrap();
        let d = f.add_dir_node(root, "D");
        assert_eq!(
            rename(&mut f.map, d, DocType::Directory, "E.").unwrap_err(),
            "new name includes invalid characters"
        );
        assert_eq!(
            rename(&mut f.map, d, DocType::Directory, "..").unwrap_err(),
            "new name includes invalid characters"
        );
        assert!(f.doc_dir.join("D").is_dir());
        // Nothing but the two pages' files and D was created.
        let mut entries: Vec<String> =
            std::fs::read_dir(&f.doc_dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into()).collect();
        entries.sort();
        assert_eq!(entries, vec!["D", "Plan..assets", "Plan..md"]);
    }

    #[test]
    fn add_assets_links_directory_from_page() {
        let mut f = Fixture::new();
        let root = f.map.root();
        f.write_page("P", "body\n");
        let p = f.add_page_node(root, "P");
        add_assets(&f.map, &[p], p).unwrap();
        assert_eq!(read_page(&page_file(&f.doc_dir, "P")).unwrap(), "[assets](P.assets)\n\nbody\n");
        assert_eq!(add_assets(&f.map, &[p], p).unwrap_err(), "page assets directory already exists.");
    }

    #[test]
    fn add_to_todo_takes_task_pages() {
        let mut f = Fixture::new();
        let root = f.map.root();
        let todo = f.todo;
        f.add_child(todo, "existing");
        f.write_page("P", "### Next Steps\n* a\n");
        let p = f.add_page_node(root, "P");
        f.write_page("T", "---\nstatus: open\n---\n");
        let t = f.add_page_node(p, "T");
        f.write_page("U", "---\nstatus: done\n---\n");
        let u = f.add_page_node(root, "U");
        let a = f.add_child(p, "a");
        assert_eq!(add_to_todo(&mut f.map, &[t, a, p]).unwrap_err(), "not a task page: a, P");
        assert_eq!(add_to_todo(&mut f.map, &[t, u]).unwrap().len(), 2);
        assert_eq!(f.texts(todo), ["T", "U", "existing"]);
        assert!(add_to_todo(&mut f.map, &[t]).unwrap().is_empty());
    }

    #[test]
    fn renaming_a_page_renames_every_node_that_links_it() {
        let mut f = Fixture::new();
        let (root, todo) = (f.map.root(), f.todo);
        f.write_page("Old", "text\n");
        let first = f.add_page_node(root, "Old");
        let second = f.add_page_node(todo, "Old");
        let other = f.add_page_node(root, "Old");
        f.map.set_text(other, "read this");
        rename(&mut f.map, second, DocType::Page, "New").unwrap();
        for node in [first, second] {
            assert_eq!(f.map.text(node), "New");
            assert_eq!(doc_type(&f.map, node, &f.doc_dir), Some(DocType::Page));
        }
        assert_eq!(f.map.text(other), "read this");
    }

    /// The page is found by the path the map links, also where it resolves to
    /// another one (as every path does on Windows).
    #[cfg(unix)]
    #[test]
    fn renaming_renames_every_node_also_through_a_linked_document_directory() {
        let mut f = Fixture::new();
        let alias = f.dir.path().join("alias");
        std::os::unix::fs::symlink(&f.doc_dir, &alias).unwrap();
        let config = f.map.find_child_by_text(f.map.root(), "config").unwrap();
        let key = f.map.find_child_by_text(config, "docDirPath").unwrap();
        let value = f.map.children(key)[0];
        f.map.set_text(value, &alias.display().to_string());
        std::fs::write(alias.join("Old.md"), "text\n").unwrap();
        let root = f.map.root();
        let nodes: Vec<NodeId> = (0..2).map(|_| f.add_child(root, "Old")).collect();
        for &node in &nodes {
            f.map.set_link_file(node, &page_file(&alias, "Old"));
        }
        rename(&mut f.map, nodes[1], DocType::Page, "New").unwrap();
        assert_eq!((f.map.text(nodes[0]), f.map.text(nodes[1])), ("New".into(), "New".into()));
    }

    #[test]
    fn find_unlinked_leaves_out_the_instructions_for_agents() {
        let mut f = Fixture::new();
        for name in ["CLAUDE", "CLAUDE.local", "Agents", "Lonely", "CLAUDE notes"] {
            f.write_page(name, "text\n");
        }
        let unlinked = find_unlinked(&mut f.map).unwrap();
        let pages = f.map.children(unlinked)[0];
        assert_eq!(f.texts(pages), ["CLAUDE notes", "Lonely"]);
    }

    #[test]
    fn fold_and_unfold_one_level() {
        let mut f = Fixture::new();
        let root = f.map.root();
        let a = f.add_child(root, "a");
        let b = f.add_child(a, "b");
        f.add_child(b, "c");
        fold_one_level(&mut f.map, root);
        assert!(f.map.is_folded(b) && !f.map.is_folded(a));
        fold_one_level(&mut f.map, root);
        assert!(f.map.is_folded(a));
        unfold_one_level(&mut f.map, root);
        assert!(!f.map.is_folded(a) && f.map.is_folded(b));
        unfold_one_level(&mut f.map, root);
        assert!(!f.map.is_folded(b));
    }

    #[test]
    fn find_unlinked_sorts_entries() {
        let mut f = Fixture::new();
        let root = f.map.root();
        f.write_page("Linked", "");
        f.add_page_node(root, "Linked");
        f.write_page("Lonely", "");
        std::fs::create_dir_all(f.doc_dir.join("Dir")).unwrap();
        std::fs::create_dir_all(f.doc_dir.join("Gone.assets")).unwrap();
        std::fs::create_dir_all(f.doc_dir.join("Linked.assets")).unwrap();
        std::fs::create_dir_all(f.doc_dir.join(super::super::INDEX_DIR_NAME)).unwrap();
        std::fs::create_dir_all(f.doc_dir.join(".claude/skills")).unwrap();
        let unlinked = find_unlinked(&mut f.map).unwrap();
        let cats = f.map.children(unlinked);
        assert_eq!(f.texts(cats[0]), vec!["Lonely"]);
        assert_eq!(f.texts(cats[1]), vec!["Dir"]);
        assert_eq!(f.texts(cats[2]), vec!["Gone.assets"]);
        // Running again rebuilds it without counting its own links.
        let again = find_unlinked(&mut f.map).unwrap();
        assert_eq!(again, unlinked);
        assert_eq!(f.texts(f.map.children(unlinked)[0]), vec!["Lonely"]);
    }

    #[test]
    fn toggles_checkmark() {
        let mut f = Fixture::new();
        let root = f.map.root();
        let a = f.add_child(root, "a");
        toggle_checkmark(&mut f.map, &[a]);
        assert!(f.map.has_icon(a, ICON_CHECKMARK));
        toggle_checkmark(&mut f.map, &[a]);
        assert!(!f.map.has_icon(a, ICON_CHECKMARK));
    }

    #[test]
    fn agent_instructions_are_plain_general_text() {
        let text = AGENT_INSTRUCTIONS;
        assert!(!text.starts_with('\u{feff}'), "no byte-order mark");
        assert!(!text.contains('\r'), "LF line endings");
        assert!(text.ends_with('\n') && !text.ends_with("\n\n"));
        // Nothing of one machine: no home directory, drive letter or WSL path.
        for needle in ["/home/", "/mnt/", "C:\\", "C:/", "%APPDATA%"] {
            assert!(!text.contains(needle), "{needle}");
        }
        // It describes the page headings the application makes.
        for heading in DEFAULT_TEMPLATE.lines().chain(TASK_TEMPLATE.lines()).map(|l| l.trim_start_matches('\u{feff}')) {
            if heading.starts_with("## ") || heading.starts_with("### Next") {
                assert!(text.contains(heading), "the text does not mention {heading}");
            }
        }
    }

    /// It shows the page New Task Page makes, and names what the application
    /// writes to a task page later.
    #[test]
    fn agent_instructions_describe_task_pages() {
        use crate::pkm::taskpage::{self, Status};
        let (_, rest) = AGENT_INSTRUCTIONS.split_once("\n## Task pages\n").expect("a chapter about task pages");
        let (chapter, _) = rest.split_once("\n## Creating a page\n").expect("the chapter after it");
        let due = chrono::NaiveDate::from_ymd_opt(2026, 12, 20);
        let template = TASK_TEMPLATE.trim_start_matches('\u{feff}').replace('\r', "");
        let page = taskpage::made_task(&template, due).replace("${today}", "26/12/01");
        assert!(chapter.contains(&page), "the chapter does not show a new task page:\n{page}");
        for status in [Status::Open, Status::Done, Status::Cancelled] {
            assert!(chapter.contains(&format!("`{}`", status.as_str())), "{}", status.as_str());
        }
        for key in [taskpage::STATUS_KEY, taskpage::DUE_KEY, taskpage::DONE_KEY] {
            assert!(chapter.contains(&format!("`{key}`")), "{key}");
        }
        // A new task is one, made with the skill's command.
        assert!(chapter.contains("**A new task is a task page**") && chapter.contains("`add-task`"));
    }

    /// The skill is made for any machine too, and its script finds the document
    /// directory by the place it is written to.
    #[test]
    fn the_agent_skill_is_plain_general_text() {
        for (name, text) in AGENT_FILES {
            assert!(!text.starts_with('\u{feff}') && !text.contains('\r') && text.ends_with('\n'), "{name}");
            for needle in ["/home/", "/mnt/", "C:\\", "C:/", "%APPDATA%"] {
                assert!(!text.contains(needle), "{name}: {needle}");
            }
        }
        let [(rules_file, rules), (_, skill), (script, _)] = AGENT_FILES;
        // A rules file of Claude Code: the user's CLAUDE.md and AGENTS.md stay theirs.
        assert_eq!(rules_file, ".claude/rules/mind-pkm.md");
        assert!(skill.starts_with("---\nname: mind-pkm\ndescription: "));
        assert!(skill.contains(script) && rules.contains(script));
        assert!(skill.contains(rules_file));
        // It is no earlier CLAUDE.md, and it gives way to the user's own rules.
        assert!(!rules.contains(EARLIER_INSTRUCTIONS_MARK));
        assert!(rules.contains("Where they differ from this file, they come first."));
    }

    fn assert_standard(doc_dir: &Path) {
        for (name, text) in AGENT_FILES {
            assert_eq!(std::fs::read_to_string(doc_dir.join(name)).unwrap(), text, "{name}");
        }
        assert_eq!(agent_files_check(doc_dir).unwrap(), AgentFiles::default());
    }

    #[test]
    fn agent_files_are_added_replaced_and_found_up_to_date() {
        let f = Fixture::new();
        let names = AGENT_FILES.map(|(name, _)| name);
        let none = AgentFiles { missing: names.to_vec(), differing: Vec::new() };
        assert_eq!(agent_files_check(&f.doc_dir).unwrap(), none);
        agent_files_write(&f.doc_dir).unwrap();
        assert_standard(&f.doc_dir);
        // The instructions of the user stay, wherever they are.
        let own = [".claude/CLAUDE.md", "CLAUDE.md", "AGENTS.md"].map(|name| f.doc_dir.join(name));
        own.iter().for_each(|file| std::fs::write(file, "my own rules\r\n").unwrap());
        std::fs::write(f.doc_dir.join(names[0]), "changed").unwrap();
        std::fs::remove_file(f.doc_dir.join(names[1])).unwrap();
        let mixed = AgentFiles { missing: vec![names[1]], differing: vec![names[0]] };
        assert_eq!(agent_files_check(&f.doc_dir).unwrap(), mixed);
        agent_files_write(&f.doc_dir).unwrap();
        assert_standard(&f.doc_dir);
        own.iter().for_each(|file| assert_eq!(std::fs::read_to_string(file).unwrap(), "my own rules\r\n"));
        // Nothing is left beside them.
        let scripts = f.doc_dir.join(names[2]);
        assert_eq!(std::fs::read_dir(scripts.parent().unwrap()).unwrap().count(), 1);
        assert_eq!(std::fs::read_dir(&f.doc_dir).unwrap().count(), 3);
    }

    #[test]
    fn a_directory_in_place_of_an_agent_file_is_an_error_and_nothing_is_written() {
        for (name, _) in AGENT_FILES {
            let f = Fixture::new();
            let dir = f.doc_dir.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("keep.txt"), "x").unwrap();
            let error = format!("{name} is a directory.");
            assert_eq!(agent_files_check(&f.doc_dir).unwrap_err(), error);
            assert_eq!(agent_files_write(&f.doc_dir).unwrap_err(), error);
            assert!(dir.join("keep.txt").exists());
            assert_eq!(std::fs::read_dir(&f.doc_dir).unwrap().count(), 1);
        }
    }

    #[cfg(unix)]
    #[test]
    fn links_in_place_of_agent_files_are_replaced_not_followed() {
        let f = Fixture::new();
        let outside = f.dir.path().join("outside.md");
        std::fs::write(&outside, "outside").unwrap();
        agent_files_write(&f.doc_dir).unwrap();
        for (name, _) in AGENT_FILES {
            let file = f.doc_dir.join(name);
            std::fs::remove_file(&file).unwrap();
            std::os::unix::fs::symlink(&outside, &file).unwrap();
        }
        assert_eq!(agent_files_check(&f.doc_dir).unwrap().differing.len(), AGENT_FILES.len());
        agent_files_write(&f.doc_dir).unwrap();
        assert_standard(&f.doc_dir);
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "outside");

        // A linked directory on the way leads out: nothing is written at all.
        let f = Fixture::new();
        let elsewhere = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), f.doc_dir.join(".claude")).unwrap();
        assert!(agent_files_write(&f.doc_dir).unwrap_err().contains("contains a link"));
        assert_eq!(std::fs::read_dir(elsewhere.path()).unwrap().count(), 0);
        assert!(!f.doc_dir.join(AGENT_FILES[0].0).exists());
    }

    #[test]
    fn a_claude_md_is_an_earlier_one_of_the_application_by_what_it_says() {
        let f = Fixture::new();
        let file = f.doc_dir.join("CLAUDE.md");
        assert_eq!(earlier_instructions(&f.doc_dir), None);
        std::fs::write(&file, "# Mine\n\nSee AGENTS.md. Written for Mind PKM.\n").unwrap();
        assert_eq!(earlier_instructions(&f.doc_dir), None);
        // Also one the user has added to, or with other line endings.
        std::fs::write(&file, format!("# Mind PKM\r\n\r\n{EARLIER_INSTRUCTIONS_MARK} and replaced.\r\nmine\r\n"))
            .unwrap();
        assert_eq!(earlier_instructions(&f.doc_dir), Some(file.clone()));
        // A link is not read: it may lead out of the directory.
        #[cfg(unix)]
        {
            let outside = f.dir.path().join("outside.md");
            std::fs::rename(&file, &outside).unwrap();
            std::os::unix::fs::symlink(&outside, &file).unwrap();
            assert_eq!(earlier_instructions(&f.doc_dir), None);
        }
    }
}

//! The commands of the menus and keyboard shortcuts.

use super::dialog::{ConfirmAction, InputAction};
use super::file::{AfterUnsaved, FileAction};
use super::node_edit::EditFor;
use super::ui::zoom_step;
use super::{App, MapMsg, Message, blocking, viewport};
use crate::markdown::page::strip_bom;
use crate::mindmap::{MindMap, NodeId, Subtree};
use crate::paths;
use crate::pkm::commands::{self, AgentFiles, DEFAULT_TEMPLATE, EditKind, TASK_TEMPLATE};
use crate::pkm::filter::FILTER_HELP_MESSAGE;
use crate::pkm::{self, next_steps, taskpage};
use chrono::Local;
use iced::Task;
use std::path::{Path, PathBuf};

const NEW_NAME_PROMPT: &str = "New Name";
const LINK_PROMPT: &str = "Link (a file path, URL, or #ID of a node; empty removes it)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
    Exit,
    Undo,
    Redo,
    NewChild,
    NewSibling,
    EditText,
    Cut,
    Copy,
    Paste,
    MoveUp,
    MoveDown,
    Indent,
    Outdent,
    ToggleFold,
    SetLink,
    CenterSelected,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    About,
    Licenses,
    // PKM
    PkmOpen,
    PkmEdit,
    FoldOneLevel,
    UnfoldOneLevel,
    Filter,
    Search,
    ToggleCheckmark,
    AddToToDo,
    NewPage,
    NewTaskPage,
    MakeTask,
    NewDirectory,
    PkmDelete,
    PkmDeleteNow,
    Update,
    AddAssets,
    OpenAssetsDirectory,
    FindUnlinked,
    /// Shows or hides what is archived, done or cancelled.
    ShowClosed,
    Archive,
    Unarchive,
    /// Converts the folders `archive` of former versions.
    ConvertArchiveFolders,
    /// Adds or updates the standard files for Claude Code in the document directory.
    AddClaudeFiles,
    OpenExternally,
    ToggleBuiltinEditor,
    // The Tasks view
    ShowMap,
    ShowTasks,
    ToggleTasks,
    Task(TaskCommand),
}

/// The commands for what is selected in the Tasks view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskCommand {
    Complete,
    OpenPage,
    ShowInMap,
    Edit,
    DueDate,
    MoveToTop,
    MoveUp,
    MoveDown,
    /// Add to ToDo.
    Add,
    /// Remove from ToDo.
    Remove,
    New,
    /// Add a task to the Next Steps of the selected task's page.
    NewInPage,
    /// Make a new task page.
    NewPage,
    /// Cancel a task page.
    Cancel,
    /// Archive a task page.
    Archive,
    /// Make a page of an item of Next Steps.
    ToPage,
    /// List the task pages that are done or cancelled too.
    ShowDone,
    FoldAll,
    UnfoldAll,
}

/// What New Page, New Task Page and New Directory make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NewDoc {
    Page,
    TaskPage,
    Directory,
}

/// What was last cut or copied here: the subtrees, and the plain text put on
/// the system clipboard.
pub struct Clipboard {
    text: String,
    subtrees: Vec<Subtree>,
}

impl Clipboard {
    /// The subtrees, unless the system clipboard (`text`, None when it can't
    /// be read) holds something else by now.
    fn subtrees_for(&self, text: Option<&str>) -> Option<&[Subtree]> {
        match text {
            Some(t) if t.replace("\r\n", "\n").trim_end() != self.text.trim_end() => None,
            _ => Some(&self.subtrees),
        }
    }
}

impl App {
    pub(super) fn run_command(&mut self, cmd: Command) -> Task<Message> {
        if !self.in_view(cmd) {
            return Task::none();
        }
        match cmd {
            Command::New => return self.guard_unsaved(AfterUnsaved::New),
            Command::Open => return self.guard_unsaved(AfterUnsaved::Open),
            Command::Exit => return self.guard_unsaved(AfterUnsaved::Exit),
            Command::About => {
                self.message(concat!("Mind PKM\nVersion ", env!("CARGO_PKG_VERSION")));
                return Task::none();
            }
            Command::Licenses => {
                if let Err(error) = super::licenses::open() {
                    self.message(format!("Could not open licenses: {error}"));
                }
                return Task::none();
            }
            Command::ToggleBuiltinEditor => {
                let prefs =
                    super::editor::EditorPrefs { builtin: !self.editor_prefs.builtin, ..self.editor_prefs.clone() };
                self.set_editor_prefs(prefs);
                return Task::none();
            }
            Command::ShowMap => return self.show_tasks(false),
            Command::ShowTasks => return self.show_tasks(true),
            Command::ToggleTasks => return self.show_tasks(!self.tasks.shown),
            Command::Task(cmd) => return self.run_task_command(cmd),
            Command::ZoomIn | Command::ZoomOut | Command::ZoomReset if self.tasks.shown => {
                return self.zoom_tasks(cmd);
            }
            Command::Undo | Command::Redo => return self.undo_or_redo(cmd == Command::Undo),
            _ => {}
        }
        let Some(doc) = &mut self.doc else { return Task::none() };
        let focus = doc.focus();
        match cmd {
            Command::New
            | Command::Open
            | Command::Exit
            | Command::About
            | Command::Licenses
            | Command::ToggleBuiltinEditor
            | Command::ShowMap
            | Command::ShowTasks
            | Command::ToggleTasks
            | Command::Task(_)
            | Command::Undo
            | Command::Redo => Task::none(),
            Command::Save => self.save(None),
            Command::SaveAs => self.choose_file(FileAction::SaveAs(None)),
            Command::NewChild => {
                let (n, serial) = doc.new_child();
                self.start_node_edit(n, "", EditFor::NewNode(serial))
            }
            Command::NewSibling => {
                let (n, serial) = doc.new_sibling();
                self.start_node_edit(n, "", EditFor::NewNode(serial))
            }
            Command::EditText => {
                let text = doc.map().text(focus);
                self.start_node_edit(focus, &text, EditFor::Text)
            }
            Command::Cut => self.cut_or_copy(true),
            Command::Copy => self.cut_or_copy(false),
            Command::Paste => iced::clipboard::read().map(|text| MapMsg::ClipboardRead(text).into()),
            Command::MoveUp | Command::MoveDown => {
                doc.move_focus(cmd == Command::MoveUp);
                self.viewport.keep_parent_in_place = true;
                Task::none()
            }
            Command::Indent => {
                doc.indent_focus();
                self.viewport.keep_parent_in_place = true;
                Task::none()
            }
            Command::Outdent => {
                doc.outdent_focus();
                self.viewport.keep_parent_in_place = true;
                Task::none()
            }
            Command::ToggleFold => {
                doc.toggle_fold_selected();
                Task::none()
            }
            Command::SetLink => {
                let link = doc.map().link(focus).unwrap_or("").to_string();
                self.open_input(LINK_PROMPT, link, InputAction::SetLink(focus))
            }
            Command::CenterSelected => self.center_on_focus(),
            // The relayout after the command keeps the focused node in place.
            Command::ZoomIn | Command::ZoomOut | Command::ZoomReset => {
                let zoom = match cmd {
                    Command::ZoomIn => zoom_step(viewport::ZOOM_STEPS, self.viewport.zoom(), 1),
                    Command::ZoomOut => zoom_step(viewport::ZOOM_STEPS, self.viewport.zoom(), -1),
                    _ => 1.0,
                };
                self.viewport.set_zoom(zoom);
                Task::none()
            }

            // --- PKM ---
            Command::PkmOpen | Command::OpenExternally => {
                let result = commands::open_targets(doc.map(), &doc.sorted_selection());
                let files = self.report(result).unwrap_or_default();
                if cmd == Command::OpenExternally {
                    files.iter().for_each(|f| self.open_in_desktop(f));
                    return Task::none();
                }
                Task::batch(files.iter().map(|f| self.open_page(f)).collect::<Vec<_>>())
            }

            Command::PkmEdit => self.pkm_edit(),
            Command::FoldOneLevel | Command::UnfoldOneLevel => {
                doc.fold_one_level(cmd == Command::FoldOneLevel);
                Task::none()
            }
            Command::Filter => self.open_input(FILTER_HELP_MESSAGE, String::new(), InputAction::Filter),
            Command::ShowClosed => {
                self.toggle_show_closed();
                Task::none()
            }
            Command::Archive => self.archive_selection(true),
            Command::Unarchive => self.archive_selection(false),
            Command::ConvertArchiveFolders => self.convert_archive_folders(false),
            Command::Search => self.open_search(),
            Command::ToggleCheckmark => {
                let selection = doc.sorted_selection();
                doc.change(|map| commands::toggle_checkmark(map, &selection));
                Task::none()
            }
            Command::AddToToDo => {
                // In the order the nodes were selected.
                let selection = doc.selection().to_vec();
                match doc.try_change(|map| commands::add_to_todo(map, &selection)) {
                    // ToDo is hidden by the default filter: the selection stays.
                    Ok(created) => self.status.set(format!("added to ToDo: {}", created.len())),
                    Err(e) => self.message(e),
                }
                Task::none()
            }
            Command::NewPage => self.create_documents(NewDoc::Page),
            Command::NewTaskPage => self.create_documents(NewDoc::TaskPage),
            Command::MakeTask => self.make_tasks(),
            Command::NewDirectory => self.create_documents(NewDoc::Directory),
            Command::PkmDelete | Command::PkmDeleteNow => {
                let targets = commands::delete_targets(doc.map(), &doc.sorted_selection());
                if targets.is_empty() {
                    return Task::none();
                }
                if cmd == Command::PkmDeleteNow {
                    return self.delete_docs(&targets);
                }
                let text = commands::delete_question(doc.map(), &targets);
                self.ask(text, ConfirmAction::DeleteDocs(targets));
                Task::none()
            }
            Command::Update => self.start_update(true),
            Command::AddAssets => {
                // The page gets a link to its assets: saved first, read again after.
                let page = self.doc_path_of(focus);
                if let Err(e) = self.save_editors_of(page.as_slice()) {
                    self.message(e);
                    return Task::none();
                }
                let Some(doc) = &self.doc else { return Task::none() };
                let result = commands::add_assets(doc.map(), &doc.sorted_selection(), focus);
                if let (Ok(()), Some(page)) = (&result, &page) {
                    self.editors_reload(page);
                }
                self.report(result);
                Task::none()
            }
            Command::OpenAssetsDirectory => {
                let result = commands::assets_open_target(doc.map(), &doc.sorted_selection(), focus);
                if let Some(path) = self.report(result) {
                    self.open_in_desktop(&path);
                }
                Task::none()
            }
            Command::AddClaudeFiles => {
                self.add_claude_files();
                Task::none()
            }
            Command::FindUnlinked => {
                let unlinked = doc.try_change(|map| {
                    let n = commands::find_unlinked(map)?;
                    map.set_folded(n, false);
                    Ok::<_, String>(n)
                });
                match unlinked {
                    Ok(n) => doc.select(vec![n]),
                    Err(e) => self.message(e),
                }
                Task::none()
            }
        }
    }

    /// Puts the selected subtrees (but the root, for Cut) on the clipboard,
    /// and as indented text on the system clipboard.
    fn cut_or_copy(&mut self, cut: bool) -> Task<Message> {
        let Some(doc) = &mut self.doc else { return Task::none() };
        let root = doc.map().root();
        let nodes: Vec<NodeId> = doc.sorted_selection().into_iter().filter(|&n| !cut || n != root).collect();
        if nodes.is_empty() {
            return Task::none();
        }
        let subtrees = nodes.iter().map(|&n| doc.map().extract_subtree(n)).collect();
        let text = plain_text_outline(doc.map(), &nodes);
        if cut {
            let parent = doc.map().parent(nodes[0]);
            doc.change(|map| nodes.iter().for_each(|&n| map.delete(n)));
            if let Some(p) = parent {
                doc.select(vec![p]);
            }
        }
        self.clipboard = Some(Clipboard { text: text.clone(), subtrees });
        iced::clipboard::write(text)
    }

    /// Pastes the subtrees last cut/copied here, or else the clipboard text,
    /// one node per line (indentation nests them), under the focused node.
    pub(super) fn paste(&mut self, text: Option<String>) -> Task<Message> {
        let subtrees = self.clipboard.as_ref().and_then(|c| c.subtrees_for(text.as_deref())).map(<[Subtree]>::to_vec);
        let text = text.filter(|t| t.lines().any(|l| !l.trim().is_empty()));
        let Some(doc) = &mut self.doc else { return Task::none() };
        if subtrees.is_none() && text.is_none() {
            return Task::none();
        }
        let focus = doc.focus();
        let pasted = doc.change(|map| {
            map.set_folded(focus, false);
            match subtrees {
                Some(subtrees) => subtrees.iter().map(|s| map.insert_subtree(focus, None, s)).collect(),
                None => insert_outline(map, focus, text.as_deref().unwrap_or_default()),
            }
        });
        doc.select(pasted.clone());
        Task::none()
    }

    /// Edit (F2): renames a page or directory node with its file, else edits the text.
    fn pkm_edit(&mut self) -> Task<Message> {
        let Some(doc) = &self.doc else { return Task::none() };
        let focus = doc.focus();
        let text = doc.map().text(focus);
        match commands::edit_kind(doc.map(), doc.selection(), focus) {
            Ok(EditKind::Text) => self.start_node_edit(focus, &text, EditFor::Text),
            Ok(EditKind::Rename(kind)) => self.open_input(NEW_NAME_PROMPT, text, InputAction::Rename(focus, kind)),
            Err(e) => {
                self.message(e);
                Task::none()
            }
        }
    }

    /// New Page (F9) / New Directory (F10) for every selected node; opens what
    /// was created.
    fn create_documents(&mut self, kind: NewDoc) -> Task<Message> {
        let Some(doc) = &mut self.doc else { return Task::none() };
        let pages = kind != NewDoc::Directory;
        let template = match kind {
            NewDoc::TaskPage => taskpage::made_task(strip_bom(TASK_TEMPLATE), None),
            _ => DEFAULT_TEMPLATE.to_string(),
        };
        let today = Local::now().date_naive();
        let selection = doc.sorted_selection();
        let create = |map: &mut MindMap| -> Vec<Result<PathBuf, String>> {
            selection
                .into_iter()
                .map(|n| {
                    if pages {
                        let made = commands::new_page(map, n, &template, today);
                        if let (NewDoc::TaskPage, Ok(_), Ok(doc_dir)) = (kind, &made, pkm::load_doc_dir(map)) {
                            pkm::tasks::give_home(map, &doc_dir, &map.text(n));
                        }
                        made
                    } else {
                        commands::new_directory(map, n)
                    }
                })
                .collect()
        };
        // An undo step only when the map changed: also by a page that exists
        // already, which is only linked (and reported).
        let results = doc.change_recorded_if(create, |before, after, _| before.to_xml() != after.to_xml());
        let mut tasks = Vec::new();
        for result in results {
            if let Some(path) = self.report(result) {
                tasks.push(self.open_page(&path));
            }
        }
        Task::batch(tasks)
    }

    pub(super) fn open_in_desktop(&mut self, path: &Path) {
        let opened = open_with_default(path);
        self.report(opened);
    }

    /// Opens what the node links: a file or directory, a URL, or another node.
    pub(super) fn follow_link(&mut self, id: NodeId) -> Task<Message> {
        let Some(doc) = &mut self.doc else { return Task::none() };
        if let Some(target) = doc.map().link_node(id) {
            doc.reveal(target);
            self.relayout();
            return self.center_on_focus();
        }
        if let Some(file) = doc.map().link_file(id) {
            return self.open_page(&file);
        } else if let Some(link) = doc.map().link(id) {
            let opened = open_link_url(link);
            self.report(opened);
        }
        Task::none()
    }

    /// The document directory of the open map. When it can't be had, the
    /// reason is shown if `report`.
    pub(super) fn doc_dir(&mut self, report: bool) -> Option<PathBuf> {
        let result = pkm::load_doc_dir(self.doc.as_ref()?.map());
        if report { self.report(result) } else { result.ok() }
    }

    /// Add / Update Claude Code Files: writes the standard files at once when
    /// none is replaced by it, asks first when one is.
    fn add_claude_files(&mut self) {
        let Some(doc_dir) = self.doc_dir(true) else { return };
        let Some(AgentFiles { missing, differing }) = self.report(commands::agent_files_check(&doc_dir)) else {
            return;
        };
        if differing.is_empty() && missing.is_empty() {
            let all = commands::AGENT_FILES.map(|(name, _)| name);
            self.status.set(format!("{} are up to date", agent_files_text(&all)));
            self.offer_to_remove_earlier_instructions(&doc_dir);
        } else if differing.is_empty() {
            self.write_agent_files(&doc_dir, &format!("added {}", agent_files_text(&missing)));
        } else {
            let these = agent_files_text(&differing);
            let (exist, them, ones) =
                if these.contains(" and ") { ("exist", "them", "ones") } else { ("exists", "it", "one") };
            self.ask(
                format!(
                    "In the document directory, {these} already {exist}.\nReplace {them} with the standard {ones} of Mind PKM? Changes made to {them} will be lost."
                ),
                ConfirmAction::ReplaceAgentFiles(doc_dir),
            );
        }
    }

    /// Writes the standard files for Claude Code and tells what was done.
    pub(super) fn write_agent_files(&mut self, doc_dir: &Path, done: &str) {
        if self.report(commands::agent_files_write(doc_dir)).is_some() {
            self.status.set(done);
            self.offer_to_remove_earlier_instructions(doc_dir);
        }
    }

    /// The `CLAUDE.md` of an earlier version says the same as the rules file,
    /// and keeps Claude Code from reading an `AGENTS.md`.
    fn offer_to_remove_earlier_instructions(&mut self, doc_dir: &Path) {
        if commands::earlier_instructions(doc_dir).is_some() {
            self.ask(
                "CLAUDE.md in the document directory was written by an earlier Mind PKM. Its instructions are now in .claude/rules/mind-pkm.md.\nMove CLAUDE.md to the Recycle Bin? Changes made to it go with it."
                    .into(),
                ConfirmAction::RemoveEarlierInstructions(doc_dir.into()),
            );
        }
    }

    /// Yes to the question above, unless the file is no longer such a one.
    pub(super) fn remove_earlier_instructions(&mut self, doc_dir: &Path) {
        let Some(file) = commands::earlier_instructions(doc_dir) else { return };
        if self.report((self.remover)(&[file])).is_some() {
            self.status.set("moved CLAUDE.md to the Recycle Bin");
        }
    }

    /// Refreshes the Next Steps children and the search index in the background.
    pub(super) fn start_update(&mut self, show_errors: bool) -> Task<Message> {
        let Some(doc) = &mut self.doc else { return Task::none() };
        doc.refresh_started();
        let Some(doc_dir) = self.doc_dir(show_errors) else { return Task::none() };
        let Some(snapshot) = self.pages_snapshot(&doc_dir) else { return Task::none() };
        let Some(doc) = &self.doc else { return Task::none() };
        let generation = doc.generation();
        let today = Local::now().date_naive();
        self.search.updating = true;
        Task::batch([
            Task::perform(blocking(move || next_steps::compute(&snapshot, today)), move |u| {
                MapMsg::NextStepsComputed(generation, Box::new(u)).into()
            }),
            Task::perform(blocking(move || crate::search::update_index(&doc_dir)), |r| MapMsg::IndexUpdated(r).into()),
        ])
    }
}

/// The standard files as the user is told of them: the rules file and the
/// skill, whichever of its files.
fn agent_files_text(names: &[&str]) -> String {
    let mut parts: Vec<&str> = names.iter().copied().filter(|n| !n.starts_with(".claude/skills/")).collect();
    if parts.len() < names.len() {
        parts.push("the mind-pkm skill");
    }
    parts.join(" and ")
}

/// Open only web and email URLs from documents.
pub(super) fn open_link_url(link: &str) -> Result<(), String> {
    let link = link.trim();
    let allowed = paths::scheme_of(link)
        .is_some_and(|scheme| ["https", "http", "mailto"].iter().any(|s| scheme.eq_ignore_ascii_case(s)));
    if !allowed || link.contains(char::is_control) {
        return Err(format!("blocked an unsupported link: {link}"));
    }
    opener::open(link).map_err(|e| format!("failed to open {link}: {e}"))
}

/// Only known document and media types can be handed to the operating system.
/// Check the resolved target as well, since a link can point to another file type.
pub(super) fn open_with_default(path: &Path) -> Result<(), String> {
    const OPENABLE: &[&str] = &[
        "md", "markdown", "txt", "pdf", "csv", "docx", "xlsx", "pptx", "odt", "ods", "odp", "mp3", "mp4", "wav",
        "flac", "ogg", "webm", "mov",
    ];
    let blocked = || format!("blocked an unsupported file or location: {}", path.display());
    let path = paths::normalize(path);
    if !paths::is_local_disk_path(&path) {
        return Err(blocked());
    }
    let resolved = path.canonicalize().map_err(|e| format!("failed to open {}: {e}", path.display()))?;
    let supported = |p: &Path| {
        crate::markdown::images::is_image(p)
            || p.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| OPENABLE.iter().any(|s| ext.eq_ignore_ascii_case(s)))
    };
    if !resolved.is_dir() && !(resolved.is_file() && supported(&path) && supported(&resolved)) {
        return Err(blocked());
    }
    opener::open(&resolved).map_err(|e| format!("failed to open {}: {e}", path.display()))
}

/// The subtrees as indented text, one node per line (the format `insert_outline` reads).
fn plain_text_outline(map: &MindMap, nodes: &[NodeId]) -> String {
    fn walk(map: &MindMap, n: NodeId, depth: usize, out: &mut String) {
        out.push_str(&"\t".repeat(depth));
        out.push_str(&map.text(n).replace('\n', " "));
        out.push('\n');
        for c in map.children(n) {
            walk(map, c, depth + 1, out);
        }
    }
    let mut out = String::new();
    for &n in nodes {
        walk(map, n, 0, &mut out);
    }
    out
}

/// Creates a node under `parent` for every non-blank line of `text`, a line
/// indented deeper than the one before it becoming its child. Returns the new
/// direct children of `parent`.
fn insert_outline(map: &mut MindMap, parent: NodeId, text: &str) -> Vec<NodeId> {
    let mut top = Vec::new();
    // The nodes the next line may go under, with their indentation.
    let mut stack: Vec<(usize, NodeId)> = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        while stack.last().is_some_and(|&(i, _)| i >= indent) {
            stack.pop();
        }
        let under = stack.last().map(|&(_, n)| n).unwrap_or(parent);
        let n = map.add_child(under, line.trim());
        if under == parent {
            top.push(n);
        }
        stack.push((indent, n));
    }
    top
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_text_round_trips() {
        let mut map = MindMap::new("root");
        let root = map.root();
        let a = map.add_child(root, "a");
        let a1 = map.add_child(a, "a1");
        map.add_child(a1, "a11");
        let b = map.add_child(root, "b");
        let text = plain_text_outline(&map, &[a, b]);
        assert_eq!(text, "a\n\ta1\n\t\ta11\nb\n");

        let target = map.add_child(root, "target");
        let pasted = insert_outline(&mut map, target, &format!("{text}\n  \n"));
        assert_eq!(map.child_texts(target), vec!["a", "b"]);
        assert_eq!(plain_text_outline(&map, &pasted), text);
    }
}

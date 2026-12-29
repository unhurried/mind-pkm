//! Modal dialogs: messages, confirmations, text input and the unsaved changes
//! question. They queue up; the first one is shown.

use super::file::AfterUnsaved;
use super::{App, DIALOG_INPUT_ID, Message};
use crate::mindmap::{FileVersion, MindMap, NodeId};
use crate::pkm::commands;
use crate::pkm::tasks::{PageItem, TaskId};
use crate::pkm::{DocType, filter::Filter};
use chrono::Local;
use iced::Task;
use iced::widget::operation;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum Dialog {
    Message(String),
    Confirm {
        text: String,
        action: ConfirmAction,
    },
    Input {
        prompt: String,
        value: String,
        action: InputAction,
    },
    Unsaved(AfterUnsaved),
    /// Ending the application with pages that have unsaved changes: their names.
    UnsavedPages(Vec<String>),
    /// The map has unsaved edits, and another application changed its file to
    /// this version.
    MapChanged(FileVersion, MapChanged),
    /// A recovery copy was left; `then` is the map to open if it is discarded.
    Restore {
        text: String,
        then: Option<PathBuf>,
    },
}

impl Dialog {
    /// Whether it is answered only by its own buttons, not by Enter.
    fn needs_a_choice(&self) -> bool {
        use Dialog::{MapChanged, Restore, Unsaved, UnsavedPages};
        matches!(self, Unsaved(_) | UnsavedPages(_) | MapChanged(..) | Restore { .. })
    }
}

/// What a question about the map's changed file goes on with.
#[derive(Debug, Clone, Copy)]
pub enum MapChanged {
    /// It was noticed; nothing waits for it.
    Noticed,
    /// Saving, and then what saving was for.
    Saving(Option<AfterUnsaved>),
}

/// What a confirmation dialog does on Yes.
#[derive(Debug, Clone)]
pub enum ConfirmAction {
    DeleteDocs(Vec<(NodeId, Option<DocType>)>),
    CompleteTasks(Vec<TaskId>),
    /// Cancels these task pages.
    CancelTasks(Vec<TaskId>),
    /// Takes these tasks out of root > ToDo.
    RemoveTasks(Vec<NodeId>),
    /// Archives these nodes, which have open tasks below.
    Archive(Vec<NodeId>),
    ConvertArchiveFolders,
    /// Replaces the files for Claude Code in this document directory.
    ReplaceAgentFiles(PathBuf),
    /// Removes the CLAUDE.md of an earlier version from this document directory.
    RemoveEarlierInstructions(PathBuf),
}

/// What an input dialog's value is for.
#[derive(Debug, Clone)]
pub enum InputAction {
    Rename(NodeId, DocType),
    Filter,
    SetLink(NodeId),
    EditTask(TaskId),
    SetDueDate(TaskId),
    /// A new task of a page, or of ToDo.
    NewTask(Option<String>),
    /// A new task page below the page given, or in ToDo.
    NewTaskPage(Option<String>),
    /// A page for an item of Next Steps: its name.
    ConvertItem(PageItem),
}

impl App {
    /// Shows a message to the user.
    pub(super) fn message(&mut self, text: impl Into<String>) {
        self.dialogs.push_back(Dialog::Message(text.into()));
    }

    /// Shows the error of a failed command, if it failed.
    pub(super) fn report<T>(&mut self, result: Result<T, String>) -> Option<T> {
        result.map_err(|e| self.message(e)).ok()
    }

    pub(super) fn ask(&mut self, text: String, action: ConfirmAction) {
        self.dialogs.push_back(Dialog::Confirm { text, action });
    }

    pub(super) fn open_input(&mut self, prompt: &str, value: String, action: InputAction) -> Task<Message> {
        self.dialogs.push_back(Dialog::Input { prompt: prompt.into(), value, action });
        if self.dialogs.len() == 1 { focus_dialog_input() } else { Task::none() }
    }

    /// Closes the unsaved changes question, if it is the shown dialog.
    fn take_unsaved_dialog(&mut self) -> Option<AfterUnsaved> {
        let &Dialog::Unsaved(after) = self.dialogs.front()? else { return None };
        self.dialogs.pop_front();
        Some(after)
    }

    /// Focus for the next dialog in the queue, if it has an input.
    fn after_dialog(&self) -> Task<Message> {
        match self.dialogs.front() {
            Some(Dialog::Input { .. }) => focus_dialog_input(),
            _ => Task::none(),
        }
    }

    pub(super) fn dialog_input(&mut self, value: String) {
        if let Some(Dialog::Input { value: v, .. }) = self.dialogs.front_mut() {
            *v = value;
        }
    }

    pub(super) fn dialog_ok(&mut self) -> Task<Message> {
        if self.dialogs.front().is_some_and(Dialog::needs_a_choice) {
            return Task::none();
        }
        let task = match self.dialogs.pop_front() {
            Some(Dialog::Confirm { action, .. }) => match action {
                ConfirmAction::DeleteDocs(targets) => self.delete_docs(&targets),
                ConfirmAction::CompleteTasks(ids) => self.complete_tasks(ids, true),
                ConfirmAction::CancelTasks(ids) => self.finish_tasks(ids, true, true),
                ConfirmAction::Archive(nodes) => self.archive_nodes(nodes, true, true),
                ConfirmAction::ConvertArchiveFolders => self.convert_archive_folders(true),
                ConfirmAction::ReplaceAgentFiles(doc_dir) => {
                    self.write_agent_files(&doc_dir, "updated .claude/rules/mind-pkm.md and the mind-pkm skill");
                    Task::none()
                }
                ConfirmAction::RemoveEarlierInstructions(doc_dir) => {
                    self.remove_earlier_instructions(&doc_dir);
                    Task::none()
                }
                ConfirmAction::RemoveTasks(nodes) => self.remove_tasks(nodes, true),
            },
            Some(Dialog::Input { value, action, .. }) => self.input_done(Some(value), action),
            _ => Task::none(),
        };
        Task::batch([task, self.after_dialog()])
    }

    /// Cancel, No, or Esc: closes the shown dialog (the unsaved changes
    /// question keeping the changes, the one about a changed map file the open
    /// map). The question about a recovery copy stays: it has no such answer.
    pub(super) fn dialog_cancel(&mut self) -> Task<Message> {
        if matches!(self.dialogs.front(), Some(Dialog::Restore { .. })) {
            return Task::none();
        }
        let task = match self.dialogs.pop_front() {
            Some(Dialog::MapChanged(seen, MapChanged::Noticed)) => {
                self.accept_map_file(seen);
                Task::none()
            }
            Some(Dialog::Input { action, .. }) => self.input_done(None, action),
            _ => Task::none(),
        };
        Task::batch([task, self.after_dialog()])
    }

    /// Unsaved changes: save them (choosing a file first for a new map), then
    /// go on unless saving failed or was cancelled.
    pub(super) fn dialog_save(&mut self) -> Task<Message> {
        if matches!(self.dialogs.front(), Some(Dialog::UnsavedPages(_))) {
            self.dialogs.pop_front();
            let errors = self.save_all_pages();
            if errors.is_empty() {
                return self.exit();
            }
            errors.into_iter().for_each(|e| self.message(e));
            return Task::none();
        }
        match self.dialogs.front() {
            Some(Dialog::Restore { .. }) => {
                self.dialogs.pop_front();
                return self.restore_recovery();
            }
            Some(&Dialog::MapChanged(seen, MapChanged::Saving(then))) => {
                self.dialogs.pop_front();
                self.accept_map_file(seen);
                return self.save(then);
            }
            _ => {}
        }
        let Some(after) = self.take_unsaved_dialog() else { return Task::none() };
        self.save(Some(after))
    }

    /// The open map is to replace this version of its file: only another
    /// change of the file is asked about again.
    fn accept_map_file(&mut self, seen: FileVersion) {
        if let Some(doc) = &mut self.doc {
            doc.set_file_version(Some(seen));
        }
    }

    /// Unsaved changes: discard them and go on. The map stays marked as
    /// unsaved: going on may still be cancelled (the unsaved pages question),
    /// and a new or opened map replaces it anyway.
    pub(super) fn dialog_discard(&mut self) -> Task<Message> {
        if matches!(self.dialogs.front(), Some(Dialog::UnsavedPages(_))) {
            self.dialogs.pop_front();
            return self.exit();
        }
        match self.dialogs.front() {
            Some(Dialog::Restore { then, .. }) => {
                let then = then.clone();
                self.dialogs.pop_front();
                return self.discard_recovery(then);
            }
            Some(Dialog::MapChanged(..)) => {
                self.dialogs.pop_front();
                let reloaded = self.reload_map();
                return self.report(reloaded).unwrap_or_else(Task::none);
            }
            _ => {}
        }
        let Some(after) = self.take_unsaved_dialog() else { return Task::none() };
        self.after_unsaved(after)
    }

    /// Deletes the nodes confirmed for deletion (F11, Delete), moving the files
    /// of pages and directories to the Recycle Bin.
    pub(super) fn delete_docs(&mut self, targets: &[(NodeId, Option<DocType>)]) -> Task<Message> {
        // Open pages are saved first (to the Recycle Bin with their changes), their editors close.
        let paths: Vec<_> = targets.iter().filter_map(|&(n, _)| self.doc_path_of(n)).collect();
        if let Err(e) = self.save_editors_of(&paths) {
            self.message(e);
            return Task::none();
        }
        let remove = self.remover;
        let Some(doc) = &mut self.doc else { return Task::none() };
        let delete = |map: &mut MindMap| commands::delete_execute(map, targets, &mut |files| remove(files));
        // An undo step only when a node went; the selection moves next to it.
        let went = |before: &MindMap, after: &MindMap, _: &_| {
            targets.iter().any(|&(n, _)| before.exists(n) && !after.exists(n))
        };
        let result = doc.change_recorded_if(delete, went);
        self.report(result);
        self.close_deleted_editors(&paths)
    }

    /// Acts on an input dialog's value; None when it was cancelled.
    fn input_done(&mut self, value: Option<String>, action: InputAction) -> Task<Message> {
        let (Some(value), Some(doc)) = (value, &mut self.doc) else { return Task::none() };
        match action {
            InputAction::Rename(id, kind) => {
                if !value.is_empty() {
                    self.rename_doc(id, kind, &value);
                }
            }
            InputAction::Filter => doc.set_filter(Filter::parse(&value, Local::now().date_naive())),
            InputAction::SetLink(id) => {
                if doc.map().exists(id) {
                    let v = value.trim();
                    doc.change(|map| map.set_link(id, if v.is_empty() { None } else { Some(v) }));
                }
            }
            InputAction::EditTask(id) => return self.reword_task(&id, &value),
            InputAction::SetDueDate(id) => return self.set_due_date(&id, &value),
            InputAction::NewTask(page) => return self.new_task(page.as_deref(), &value),
            InputAction::NewTaskPage(parent) => return self.new_task_page(parent.as_deref(), &value),
            InputAction::ConvertItem(item) => return self.convert_item(&item, &value),
        }
        Task::none()
    }
}

impl App {
    /// Edit (F2) on a page or directory node: renames it with its files; open
    /// pages are saved first and follow. The files stay renamed, so the map's
    /// undo history ends here.
    pub(super) fn rename_doc(&mut self, id: NodeId, kind: DocType, name: &str) {
        if !self.doc.as_ref().is_some_and(|d| d.map().exists(id)) {
            return;
        }
        let old = self.doc_path_of(id);
        if let Err(e) = self.save_editors_of(old.as_slice()) {
            self.message(e);
            return;
        }
        let Some(doc) = &mut self.doc else { return };
        let result = doc.try_change(|map| commands::rename(map, id, kind, name));
        let renamed = result.is_ok();
        if renamed {
            doc.forget_undo();
        }
        self.report(result);
        if renamed && let (Some(old), Some(new)) = (old, self.doc_path_of(id)) {
            self.editors_renamed(&old, &new);
        }
    }
}

fn focus_dialog_input() -> Task<Message> {
    Task::batch([operation::focus(DIALOG_INPUT_ID), operation::select_all(DIALOG_INPUT_ID)])
}

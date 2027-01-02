//! The document lifecycle: new, open, save, following the file when another
//! application changes it, and the unsaved changes guard.
//!
//! `Doc` knows the `FileVersion` it last read or wrote and tells what is
//! unsaved apart from what the refresh changed; `App::check_map_file` (focus,
//! tick) and `App::save` compare it. `Doc::reload` gives the nodes of the
//! file the `NodeId`s of the open map's nodes with the same Freeplane IDs
//! (`MindMap::renumbered_like`), so ids held elsewhere stay valid, and drops
//! the undo history. `recovery` keeps the copy of unsaved edits; whatever
//! saves or discards edits removes it.

use super::dialog::{Dialog, MapChanged};
use super::doc::Doc;
use super::editor::is_markdown;
use super::search_panel::SearchPanel;
use super::settings::{self, MapView};
use super::{App, MapMsg, Message};
use crate::mindmap::MindMap;
use crate::pkm;
use iced::{Task, Vector};
use std::path::{Path, PathBuf};

/// Root text and document directory of a new map.
const NEW_MAP_ROOT_TEXT: &str = "Map";
const NEW_MAP_DOC_DIR: &str = "docs";

/// What a file dialog was opened for.
#[derive(Debug, Clone, Copy)]
pub enum FileAction {
    Open,
    /// Save As, then what the unsaved changes question was asked for, if anything.
    SaveAs(Option<AfterUnsaved>),
}

/// What to do once the user dealt with unsaved changes.
#[derive(Debug, Clone, Copy)]
pub enum AfterUnsaved {
    New,
    Open,
    Exit,
}

impl App {
    pub(super) fn open_path(&mut self, path: PathBuf) -> Task<Message> {
        match MindMap::load_version(&path) {
            Ok((map, file)) => {
                settings::set_last_file(&path);
                let view = settings::map_view(&path);
                self.recovery.remove();
                let shown = self.set_doc(map, view);
                if let Some(doc) = &mut self.doc {
                    doc.set_file_version(Some(file));
                }
                self.hold_recovery();
                shown
            }
            Err(e) => {
                self.message(format!("failed to open the map: {e}"));
                Task::none()
            }
        }
    }

    /// Shows `map` in place of the open one (whose view is remembered first):
    /// as `view` says, else at the current zoom with the root centered.
    pub(super) fn set_doc(&mut self, map: MindMap, view: Option<MapView>) -> Task<Message> {
        self.remember_view();
        self.next_generation += 1;
        let mut doc = Doc::new(map, self.next_generation);
        if let Some(view) = &view {
            self.viewport.set_zoom(super::ui::zoom_step(super::viewport::ZOOM_STEPS, view.zoom, 0));
            // Nodes gone since are left out; hidden ones are handed to a shown ancestor by the relayout.
            doc.select(view.selection.iter().filter_map(|id| doc.map().find_by_freeplane_id(id)).collect());
        }
        self.doc = Some(doc);
        self.search = SearchPanel::default();
        self.tasks = self.tasks.for_new_map();
        self.relayout();
        let scrolled = match view {
            Some(view) => self.scroll_to(Vector::new(view.scroll.0.max(0.0), view.scroll.1.max(0.0))),
            None => self.center_on_focus(),
        };
        if self.tasks.shown { self.read_pages() } else { Task::batch([scrolled, self.read_states()]) }
    }

    /// How the open map is shown, if it has a file to be remembered by.
    pub(super) fn current_view(&self) -> Option<(PathBuf, MapView)> {
        let doc = self.doc.as_ref()?;
        let path = doc.map().path()?.to_path_buf();
        // The focused node last.
        let nodes = doc.selection().iter().copied().filter(|&n| n != doc.focus()).chain([doc.focus()]);
        let selection = nodes.map(|n| doc.map().freeplane_id(n).to_string()).collect();
        let scroll = (self.viewport.scroll().x, self.viewport.scroll().y);
        Some((path, MapView { zoom: self.viewport.zoom(), scroll, selection }))
    }

    /// Remembers how the open map is shown, for when it is opened again.
    fn remember_view(&self) {
        if let Some((path, view)) = self.current_view() {
            settings::set_map_view(&path, view);
        }
    }

    /// Quits the application, after asking about pages with unsaved changes.
    fn exit_checking_pages(&mut self) -> Task<Message> {
        let pages = self.unsaved_pages();
        if pages.is_empty() {
            return self.exit();
        }
        self.dialogs.push_back(Dialog::UnsavedPages(pages));
        Task::none()
    }

    /// Quits the application, remembering how the map and the map window
    /// are shown - unless it ran without a map window, which leaves them as
    /// they were.
    pub(super) fn exit(&mut self) -> Task<Message> {
        self.exiting = true;
        self.recovery.remove();
        if !self.editors_only {
            self.remember_view();
            settings::set_window(&self.window);
        }
        iced::exit()
    }

    /// Saves to the map's file (or asks for one first), then goes on with `then`.
    pub(super) fn save(&mut self, then: Option<AfterUnsaved>) -> Task<Message> {
        let Some(doc) = &mut self.doc else { return Task::none() };
        let Some(path) = doc.map().path().map(Path::to_path_buf) else {
            return self.choose_file(FileAction::SaveAs(then));
        };
        if let Some(seen) = doc.file_changed() {
            // Nothing of the user's to save: the file's version is the newer one.
            if !doc.has_unsaved_edits()
                && let Ok(reloaded) = self.reload_map()
            {
                return Task::batch([reloaded, then.map_or_else(Task::none, |after| self.after_unsaved(after))]);
            }
            self.dialogs.push_back(Dialog::MapChanged(seen, MapChanged::Saving(then)));
            return Task::none();
        }
        self.save_to(&path, then)
    }

    /// Looks whether another application changed the map's file: reads it
    /// again, or asks when there are unsaved edits. Something the user is in
    /// the middle of comes first; the next look does it then. None when
    /// nothing was read.
    pub(super) fn check_map_file(&mut self) -> Option<Task<Message>> {
        if !self.dialogs.is_empty() || self.node_edit.is_some() || self.drag.is_some() || self.tasks.drag_armed() {
            return None;
        }
        let doc = self.doc.as_mut()?;
        let seen = doc.file_changed()?;
        if doc.has_unsaved_edits() {
            self.dialogs.push_back(Dialog::MapChanged(seen, MapChanged::Noticed));
            return None;
        }
        // The messages this comes with lay nothing out themselves.
        let anchor = self.focus_anchor(false);
        match self.reload_map() {
            Ok(read) => {
                self.relayout();
                let shown = if self.tasks.shown { self.tasks_updated() } else { self.keep_in_place(anchor) };
                Some(Task::batch([read, shown]))
            }
            Err(e) => {
                self.status.set(format!("the map file was changed, but can't be read: {e}"));
                None
            }
        }
    }

    /// Reads the map's file again, losing unsaved changes, and the pages for
    /// the Next Steps refresh. The layout is the
    /// caller's to recompute.
    pub(super) fn reload_map(&mut self) -> Result<Task<Message>, String> {
        let Some(doc) = &mut self.doc else { return Ok(Task::none()) };
        doc.reload()?;
        let name = doc.map().path().map(file_name).unwrap_or_default();
        self.recovery.remove();
        self.status.set(format!("reloaded {name}, changed by another application"));
        // What the last refresh took from the pages is gone with the old map.
        Ok(self.read_pages())
    }

    /// Saves the map to `path`, then goes on with `then`; a failure is shown
    /// to the user instead.
    fn save_to(&mut self, path: &Path, then: Option<AfterUnsaved>) -> Task<Message> {
        let Some(doc) = &mut self.doc else { return Task::none() };
        let moved = doc.map().path() != Some(path);
        if let Err(e) = doc.save(path) {
            self.message(format!("failed to save the map: {e}"));
            return Task::none();
        }
        self.recovery.remove();
        if moved {
            // A copy left of the file just written over is of no use any more.
            self.recovery.hold(Some(path));
            self.recovery.discard();
        }
        settings::set_last_file(path);
        self.remember_view();
        self.status.set(format!("saved {}", file_name(path)));
        match then {
            Some(after) => self.after_unsaved(after),
            None => Task::none(),
        }
    }

    pub(super) fn choose_file(&self, action: FileAction) -> Task<Message> {
        let dir = self.doc.as_ref().and_then(|d| d.map().path()).and_then(|p| p.parent()).map(|p| p.to_path_buf());
        Task::perform(
            async move {
                let mut dialog = rfd::AsyncFileDialog::new();
                if let Some(dir) = dir {
                    dialog = dialog.set_directory(dir);
                }
                let handle = match action {
                    FileAction::Open => {
                        dialog
                            .add_filter("Mind map or Markdown", &["mm", "md"])
                            .add_filter("Mind map", &["mm"])
                            .add_filter("Markdown", &["md"])
                            .pick_file()
                            .await
                    }
                    FileAction::SaveAs(_) => {
                        dialog.add_filter("Mind map", &["mm"]).set_file_name("map.mm").save_file().await
                    }
                };
                handle.map(|h| h.path().to_path_buf())
            },
            move |path| MapMsg::FileChosen(action, path).into(),
        )
    }

    /// The file dialog closed, with the chosen file unless it was cancelled.
    pub(super) fn file_chosen(&mut self, action: FileAction, path: Option<PathBuf>) -> Task<Message> {
        let Some(path) = path else { return Task::none() };
        match action {
            // A Markdown file opens in an editor window, next to the map.
            FileAction::Open if is_markdown(&path) => self.open_in_editor(&path),
            FileAction::Open => self.open_path(path),
            FileAction::SaveAs(then) => {
                let path = if path.extension().is_none() { path.with_extension("mm") } else { path };
                self.save_to(&path, then)
            }
        }
    }

    /// Runs `after` now, or once the user dealt with unsaved changes.
    pub(super) fn guard_unsaved(&mut self, after: AfterUnsaved) -> Task<Message> {
        if self.doc.as_ref().is_some_and(|d| d.dirty()) {
            self.dialogs.push_back(Dialog::Unsaved(after));
            return Task::none();
        }
        self.after_unsaved(after)
    }

    pub(super) fn after_unsaved(&mut self, after: AfterUnsaved) -> Task<Message> {
        match after {
            AfterUnsaved::New => {
                self.recovery.remove();
                let shown = self.set_doc(pkm::new_map(NEW_MAP_ROOT_TEXT, NEW_MAP_DOC_DIR), None);
                self.hold_recovery();
                shown
            }
            AfterUnsaved::Open => self.choose_file(FileAction::Open),
            AfterUnsaved::Exit => self.exit_checking_pages(),
        }
    }
}

/// The last part of a path, for messages.
pub(super) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

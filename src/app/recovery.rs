//! The recovery copy of a map with unsaved edits: an ordinary `.mm` file in
//! the settings directory, written every tick while there are any and removed
//! once they are saved or discarded. One left when a map is opened is of an
//! application that ended without either, and is offered for restoring.
//! Next to it, a `.base` file tells the version of the map's file its edits
//! were made on, so that a restored map doesn't overwrite another
//! application's change unasked.
//!
//! The application holds a lock per open map, so that the copy of a map open
//! in another running application is neither offered nor written over.

use super::dialog::Dialog;
use super::file::file_name;
use super::{App, Message};
use crate::mindmap::{FileVersion, MindMap};
use crate::paths;
use iced::Task;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const RECOVERY_DIR_NAME: &str = "recovery";
/// The copy of a map that has never been saved.
const UNTITLED_NAME: &str = "untitled";

/// The recovery copy of the open map.
#[derive(Default)]
pub struct Recovery {
    /// The settings directory; without one no copies are kept.
    config_dir: Option<PathBuf>,
    held: Option<Held>,
}

struct Held {
    copy: PathBuf,
    base: PathBuf,
    /// Locked as long as the map is open.
    _lock: File,
    state: State,
}

enum State {
    /// There is no copy.
    None,
    /// The copy holds this version of the open map, whose file is known in
    /// this version.
    Written(u64, Option<FileVersion>),
    /// The copy was left by an application that is gone, and the user hasn't
    /// said yet what to do with it: it stays as it is.
    Left,
}

impl Recovery {
    pub fn new(config_dir: Option<PathBuf>) -> Self {
        Recovery { config_dir, held: None }
    }

    /// Takes over the copy of the map at `path` (None: never saved) in place
    /// of the one held. Returns when a copy left there was made.
    pub fn hold(&mut self, path: Option<&Path>) -> Option<SystemTime> {
        // Unlocked first: it may be the same map again.
        self.held = None;
        let dir = self.config_dir.as_ref()?.join(RECOVERY_DIR_NAME);
        let name = path.map_or(UNTITLED_NAME.into(), |p| format!("{:x}", Sha256::digest(paths::key(p))));
        std::fs::create_dir_all(&dir).ok()?;
        let lock = dir.join(format!("{name}.lock"));
        let lock = File::options().read(true).write(true).create(true).truncate(false).open(lock).ok()?;
        lock.try_lock().ok()?;
        let copy = dir.join(format!("{name}.mm"));
        let left = std::fs::metadata(&copy).and_then(|m| m.modified()).ok();
        let state = if left.is_some() { State::Left } else { State::None };
        self.held = Some(Held { base: copy.with_extension("base"), copy, _lock: lock, state });
        left
    }

    /// Copies the map, unless the copy is up to date or waits for the user.
    /// `file` is the version of the map's file that is known. A copy that
    /// can't be written is tried again the next time.
    pub fn write(&mut self, map: &MindMap, file: Option<FileVersion>) {
        let Some(held) = &mut self.held else { return };
        let current = match held.state {
            State::Left => true,
            State::Written(version, base) => (version, base) == (map.version(), file),
            State::None => false,
        };
        if current {
            return;
        }
        // The base first, so that no copy is without it.
        let base = file.map_or(Ok(()), |f| std::fs::write(&held.base, f.to_text()));
        if base.is_ok() && map.write_copy(&held.copy).is_ok() {
            held.state = State::Written(map.version(), file);
        }
    }

    /// Removes the copy: the edits are saved or discarded. One that waits for
    /// the user stays.
    pub fn remove(&mut self) {
        if let Some(held) = &mut self.held
            && matches!(held.state, State::Written(..))
        {
            held.remove();
        }
    }

    /// The version of the map's file the edits of the copy left were made on;
    /// one that no file has when it isn't told.
    fn base(&self) -> FileVersion {
        let text = self.held.as_ref().and_then(|h| std::fs::read_to_string(&h.base).ok());
        text.and_then(|t| FileVersion::from_text(&t)).unwrap_or_default()
    }

    /// The map in the copy left; the copy stays until its edits are saved or
    /// discarded.
    fn restore(&mut self) -> Result<MindMap, String> {
        let held = self.held.as_mut().ok_or("there is no recovery copy")?;
        let map = MindMap::load(&held.copy)?;
        held.state = State::Written(map.version(), None);
        Ok(map)
    }

    /// Removes the copy left: the user doesn't want it.
    pub fn discard(&mut self) {
        if let Some(held) = &mut self.held {
            held.remove();
        }
    }
}

impl Held {
    fn remove(&mut self) {
        let _ = std::fs::remove_file(&self.copy);
        let _ = std::fs::remove_file(&self.base);
        self.state = State::None;
    }
}

impl App {
    /// Takes over the recovery copy of the map just opened, and asks what to
    /// do with one left there.
    pub(super) fn hold_recovery(&mut self) {
        let Some(doc) = &self.doc else { return };
        let path = doc.map().path().map(Path::to_path_buf);
        let Some(made) = self.recovery.hold(path.as_deref()) else { return };
        // The same map as in the file: it was saved after all.
        let copy = self.recovery.held.as_ref().and_then(|h| MindMap::load(&h.copy).ok());
        if path.is_some() && copy.is_some_and(|copy| copy.to_xml() == doc.map().to_xml()) {
            self.recovery.discard();
            return;
        }
        self.ask_to_restore(path, made, None);
    }

    /// Asks about a copy left of a map that was never saved; `then` is the
    /// map to open if it is discarded. False when there is none.
    pub(super) fn offer_untitled(&mut self, then: Option<PathBuf>) -> bool {
        let Some(made) = self.recovery.hold(None) else { return false };
        self.ask_to_restore(None, made, then);
        true
    }

    fn ask_to_restore(&mut self, map: Option<PathBuf>, made: SystemTime, then: Option<PathBuf>) {
        let name = map.as_deref().map_or("a new map".into(), file_name);
        let at = chrono::DateTime::<chrono::Local>::from(made).format("%y/%m/%d %H:%M");
        let mut text = format!("Mind PKM ended without saving the changes to {name}. Restore them, as of {at}?");
        if map.is_some_and(|path| self.recovery.base().changed(&path).is_some()) {
            text +=
                "\nAnother application changed the map file since: after restoring you are asked which one to keep.";
        }
        self.dialogs.push_back(Dialog::Restore { text, then });
    }

    /// Restore: shows the copy as the open map, with unsaved edits made on
    /// the version of the file the copy tells.
    pub(super) fn restore_recovery(&mut self) -> Task<Message> {
        let base = self.recovery.base();
        let mut map = match self.recovery.restore() {
            Ok(map) => map,
            Err(e) => {
                self.message(format!("failed to restore the map: {e}"));
                return Task::none();
            }
        };
        let path = self.doc.as_ref().and_then(|doc| doc.map().path()).map(Path::to_path_buf);
        match &path {
            Some(path) => map.set_path(path),
            None => map.clear_path(),
        }
        let view = path.as_deref().and_then(super::settings::map_view);
        let task = self.set_doc(map, view);
        if let Some(doc) = &mut self.doc {
            doc.set_file_version(path.is_some().then_some(base));
            doc.mark_restored();
        }
        task
    }

    /// Discard: removes the copy, then opens the map that waited for it.
    pub(super) fn discard_recovery(&mut self, then: Option<PathBuf>) -> Task<Message> {
        self.recovery.discard();
        then.map_or_else(Task::none, |path| self.open_path(path))
    }

    /// Every tick: copies the map while it has unsaved edits.
    pub(super) fn recovery_tick(&mut self) {
        match &self.doc {
            Some(doc) if doc.has_unsaved_edits() => self.recovery.write(doc.map(), doc.file_version()),
            _ => self.recovery.remove(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left(dir: &Path) -> Vec<String> {
        let files = std::fs::read_dir(dir.join(RECOVERY_DIR_NAME)).unwrap();
        files.map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|n| !n.ends_with(".lock")).collect()
    }

    #[test]
    fn a_copy_left_behind_is_found_and_kept_until_it_is_dealt_with() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Plan.mm");
        let mut map = MindMap::new("root");
        let mut crashed = Recovery::new(Some(dir.path().into()));
        assert_eq!(crashed.hold(Some(&path)), None);
        crashed.write(&map, None);
        map.add_child(map.root(), "edited");
        let base = FileVersion::from_text("12 ab");
        crashed.write(&map, base);
        assert_eq!(left(dir.path()).len(), 2);
        // Held by a running application: not offered, and not touched.
        let mut second = Recovery::new(Some(dir.path().into()));
        assert_eq!(second.hold(Some(&path)), None);
        second.write(&MindMap::new("other"), None);
        second.remove();
        drop(crashed);

        assert_eq!(second.hold(None), None);
        assert!(second.hold(Some(&path)).is_some());
        second.write(&MindMap::new("other"), None);
        second.remove();
        assert_eq!(Some(second.base()), base);
        assert_eq!(second.restore().unwrap().to_xml(), map.to_xml());
        second.remove();
        assert!(left(dir.path()).is_empty());
        assert_eq!(second.hold(Some(&path)), None);
    }

    #[test]
    fn without_a_settings_directory_nothing_is_kept() {
        let mut recovery = Recovery::default();
        assert_eq!(recovery.hold(None), None);
        recovery.write(&MindMap::new("root"), None);
        recovery.remove();
    }
}

//! Keyboard input: the shortcuts and arrow key navigation.
//!
//! `command_for_key` holds the key bindings, and `task_command_for_key` those
//! while the tasks are shown.

use super::command::{Command, TaskCommand};
use super::search_panel::{PanelFocus, SearchMsg};
use super::{App, Message};
use crate::mindmap::NodeId;
use iced::Task;
use iced::keyboard::{self, Key, Modifiers, key::Named};

impl App {
    pub(super) fn on_key(&mut self, event: keyboard::Event) -> Task<Message> {
        let (key, modifiers) = match event {
            keyboard::Event::ModifiersChanged(m) => {
                self.modifiers = m;
                return Task::none();
            }
            keyboard::Event::KeyPressed { key, modifiers, .. } => (key, modifiers),
            _ => return Task::none(),
        };
        // Handled by MapMsg::Escape.
        if key == Key::Named(Named::Escape) {
            return Task::none();
        }
        self.modifiers = modifiers;
        if !self.dialogs.is_empty() {
            return match key {
                Key::Named(Named::Enter) => self.dialog_ok(),
                _ => Task::none(),
            };
        }
        // While a node's text is edited the map's keys don't act.
        if self.node_edit.is_some() {
            self.node_edit_key(&key);
            return Task::none();
        }
        if self.menu.is_some() || self.context_menu.is_some() {
            return Task::none();
        }
        if self.search.focus == PanelFocus::Results {
            match key {
                Key::Named(Named::ArrowUp) => return self.on_search(SearchMsg::Move(-1)),
                Key::Named(Named::ArrowDown) => return self.on_search(SearchMsg::Move(1)),
                Key::Named(Named::Enter) if modifiers.control() => return self.on_search(SearchMsg::SelectNode),
                Key::Named(Named::Enter) => return self.on_search(SearchMsg::OpenFile),
                _ => {}
            }
        }
        let tasks = self.tasks.shown && self.doc.is_some();
        let command = if tasks { task_command_for_key(&key, modifiers) } else { command_for_key(&key, modifiers) };
        // While typing in the search box only the function keys (and Ctrl+F,
        // which focuses the box again) reach the map.
        if self.search.focus == PanelFocus::Input && !is_function_key(&key) && command != Some(Command::Search) {
            return Task::none();
        }
        match command {
            Some(cmd) => self.run_command(cmd),
            None if tasks => {
                self.navigate_tasks(&key);
                Task::none()
            }
            None => {
                self.navigate(&key);
                Task::none()
            }
        }
    }

    /// Escape closes what is open on top - a dialog, a menu, the search
    /// panel - or else centers the selected node.
    pub(super) fn on_escape(&mut self) -> Task<Message> {
        if self.drag_cancel() || self.tasks.drag_cancel() {
            Task::none()
        } else if !self.dialogs.is_empty() {
            self.dialog_cancel()
        } else if self.node_edit.is_some() {
            self.cancel_node_edit();
            Task::none()
        } else if self.menu.is_some() || self.context_menu.is_some() {
            (self.menu, self.context_menu) = (None, None);
            Task::none()
        } else if self.search.open {
            self.on_search(SearchMsg::Close)
        } else {
            self.run_command(Command::CenterSelected)
        }
    }

    /// Arrow key navigation between the shown nodes (Shift extends the selection).
    fn navigate(&mut self, key: &Key) {
        let Some(doc) = &mut self.doc else { return };
        let focus = doc.focus();
        let Some(b) = doc.layout().get(focus) else { return };
        let root = doc.map().root();
        let target = match key {
            Key::Named(Named::ArrowUp) | Key::Named(Named::ArrowDown) => {
                let up = *key == Key::Named(Named::ArrowUp);
                doc.layout().neighbor_on_level(focus, up)
            }
            Key::Named(Named::ArrowRight) => {
                if doc.map().is_folded(focus) && focus != root {
                    doc.unfold_to_navigate(focus);
                    None
                } else {
                    // The child nearest to the node's vertical center.
                    let cy = b.rect.center_y();
                    let distance = |n: NodeId| (doc.layout().get(n).unwrap().rect.center_y() - cy).abs();
                    doc.layout()
                        .visible_children(focus)
                        .iter()
                        .copied()
                        .min_by(|&x, &y| distance(x).total_cmp(&distance(y)))
                }
            }
            Key::Named(Named::ArrowLeft) => b.parent,
            Key::Named(Named::Home) => Some(root),
            _ => None,
        };
        if let Some(t) = target {
            if self.modifiers.shift() {
                doc.extend_selection(t);
            } else {
                doc.select(vec![t]);
            }
        }
    }
}

/// Whether a key event no widget took goes to the application as a message.
/// Every message builds every window again, so those nothing acts on stay
/// out: a key's release, and the keys an input method takes while it
/// composes text (on Windows each of them comes as `Process`) - the text
/// it composes comes to the focused widget on its own.
pub(super) fn forwarded(event: &keyboard::Event) -> bool {
    match event {
        keyboard::Event::KeyPressed { key, .. } => *key != Key::Named(Named::Process),
        keyboard::Event::KeyReleased { .. } => false,
        keyboard::Event::ModifiersChanged(_) => true,
    }
}

fn is_function_key(key: &Key) -> bool {
    matches!(
        key,
        Key::Named(
            Named::F1
                | Named::F2
                | Named::F3
                | Named::F4
                | Named::F5
                | Named::F6
                | Named::F7
                | Named::F8
                | Named::F9
                | Named::F10
                | Named::F11
                | Named::F12
        )
    )
}

/// The keyboard shortcuts. F1-F12 are the PKM commands of the former add-on.
pub fn command_for_key(key: &Key, m: Modifiers) -> Option<Command> {
    use Command::*;
    let ctrl = m.control() || m.command();
    Some(match key {
        Key::Named(named) => match (named, ctrl, m.shift()) {
            (Named::F1, false, _) => PkmOpen,
            (Named::F2, false, _) => PkmEdit,
            (Named::F3, false, _) => FoldOneLevel,
            (Named::F4, false, _) => UnfoldOneLevel,
            (Named::F5, false, _) => Filter,
            (Named::F6, false, _) => Search,
            (Named::F7, false, _) => ToggleCheckmark,
            (Named::F8, false, _) => AddToToDo,
            (Named::F9, false, _) => NewPage,
            (Named::F10, false, _) => NewDirectory,
            (Named::F12, false, _) => Update,
            (Named::Insert | Named::Tab, false, false) => NewChild,
            (Named::Enter, false, false) => NewSibling,
            (Named::F11 | Named::Delete, false, _) => PkmDelete,
            (Named::F11 | Named::Delete, true, _) => PkmDeleteNow,
            (Named::Space, false, _) => ToggleFold,
            (Named::ArrowUp, true, _) => MoveUp,
            (Named::ArrowDown, true, _) => MoveDown,
            (Named::ArrowRight, true, false) => Indent,
            (Named::ArrowLeft, true, false) => Outdent,
            _ => return None,
        },
        Key::Character(c) if ctrl => match (c.to_lowercase().as_str(), m.shift()) {
            // Ctrl aliases of the PKM function keys.
            ("o", _) => PkmOpen,
            ("f", false) => Search,
            ("f", true) => Filter,
            ("n", false) => NewPage,
            ("n", true) => NewDirectory,
            ("s", false) => Save,
            ("s", true) => SaveAs,
            ("z", false) => Undo,
            ("z", true) | ("y", _) => Redo,
            ("x", _) => Cut,
            ("c", _) => Copy,
            ("v", _) => Paste,
            ("k", _) => SetLink,
            ("e", _) => EditText,
            ("q", _) => Exit,
            ("t", _) => ToggleTasks,
            ("h", _) => ShowClosed,
            // `+` is Shift+`=` (US) or Shift+`;` (Japanese); the unshifted key works too.
            ("+" | "=" | ";", _) => ZoomIn,
            ("-", _) => ZoomOut,
            ("0", _) => ZoomReset,
            _ => return None,
        },
        _ => return None,
    })
}

/// The keyboard shortcuts while the tasks are shown: the commands for tasks on
/// the keys their counterparts have on the map.
pub fn task_command_for_key(key: &Key, m: Modifiers) -> Option<Command> {
    use TaskCommand::*;
    let ctrl = m.control() || m.command();
    Some(Command::Task(match key {
        Key::Named(named) => match (named, ctrl) {
            (Named::Enter | Named::F1, false) => OpenPage,
            (Named::F2, false) => Edit,
            (Named::Space, false) => Complete,
            (Named::Insert, false) => New,
            (Named::F8, false) => Add,
            (Named::F11 | Named::Delete, false) => Remove,
            (Named::ArrowUp, true) => MoveUp,
            (Named::ArrowDown, true) => MoveDown,
            (Named::F6, false) => return Some(Command::Search),
            (Named::F12, false) => return Some(Command::Update),
            _ => return None,
        },
        Key::Character(c) if ctrl => match c.to_lowercase().as_str() {
            "o" => OpenPage,
            "e" => Edit,
            "d" => DueDate,
            _ => return command_for_key(key, m),
        },
        _ => return None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key a menu shortcut label ("Ctrl+Shift+S", "F1", "Ctrl++") names.
    fn parse_shortcut(label: &str) -> (Key, Modifiers) {
        let mut modifiers = Modifiers::empty();
        let mut rest = label;
        loop {
            if let Some(r) = rest.strip_prefix("Ctrl+").filter(|r| !r.is_empty()) {
                modifiers |= Modifiers::CTRL;
                rest = r;
            } else if let Some(r) = rest.strip_prefix("Shift+").filter(|r| !r.is_empty()) {
                modifiers |= Modifiers::SHIFT;
                rest = r;
            } else {
                break;
            }
        }
        let named = match rest {
            "Tab" => Some(Named::Tab),
            "Insert" => Some(Named::Insert),
            "Enter" => Some(Named::Enter),
            "Delete" => Some(Named::Delete),
            "Space" => Some(Named::Space),
            "Up" => Some(Named::ArrowUp),
            "Down" => Some(Named::ArrowDown),
            "Right" => Some(Named::ArrowRight),
            "Left" => Some(Named::ArrowLeft),
            f if f.starts_with('F') && f.len() > 1 => {
                let n: usize = f[1..].parse().expect(label);
                Some(
                    [
                        Named::F1,
                        Named::F2,
                        Named::F3,
                        Named::F4,
                        Named::F5,
                        Named::F6,
                        Named::F7,
                        Named::F8,
                        Named::F9,
                        Named::F10,
                        Named::F11,
                        Named::F12,
                    ][n - 1],
                )
            }
            _ => None,
        };
        let key = match named {
            Some(n) => Key::Named(n),
            None => {
                assert_eq!(rest.chars().count(), 1, "unknown key in shortcut {label:?}");
                Key::Character(rest.to_lowercase().into())
            }
        };
        (key, modifiers)
    }

    /// Every shortcut a menu shows is the key binding of its command (the
    /// menu, `command_for_key` and the README must not drift apart).
    #[test]
    fn menu_shortcuts_match_the_key_bindings() {
        let mut seen = Vec::new();
        for (_, items) in super::super::view::MENUS {
            for &(label, shortcut, cmd) in items.iter() {
                assert!(!seen.contains(&cmd), "{label}: {cmd:?} is in the menus twice");
                seen.push(cmd);
                // Escape is handled before the key bindings (it closes what is open first).
                if shortcut.is_empty() || shortcut == "Esc" {
                    continue;
                }
                for alternative in shortcut.split(" / ") {
                    let (key, modifiers) = parse_shortcut(alternative);
                    let bound = match cmd {
                        Command::Task(_) => task_command_for_key(&key, modifiers),
                        _ => command_for_key(&key, modifiers),
                    };
                    assert_eq!(bound, Some(cmd), "{label}: {alternative}");
                }
            }
        }
        assert_eq!(command_for_key(&Key::Named(Named::Escape), Modifiers::empty()), None);
    }

    /// What works in both views has the same keys in both.
    #[test]
    fn common_commands_have_the_same_keys_in_the_tasks_view() {
        use super::super::view::MENUS;
        let common = ["Save", "Save As...", "Exit", "Undo", "Redo", "Search", "Update Next Steps and Search Index"];
        let switch = "Switch between Map and Tasks";
        let items = || MENUS.iter().flat_map(|(_, items)| items.iter());
        for name in common.into_iter().chain([switch]) {
            let (_, shortcut, cmd) = items().find(|(label, ..)| *label == name).unwrap();
            for alternative in shortcut.split(" / ") {
                let (key, modifiers) = parse_shortcut(alternative);
                assert_eq!(task_command_for_key(&key, modifiers), Some(*cmd), "{name}: {alternative}");
            }
        }
    }

    /// The README's tables of commands list the PKM and Task menus as they are.
    #[test]
    fn readme_lists_the_pkm_and_task_menus() {
        let readme = include_str!("../../README.md");
        let rows: Vec<String> = readme
            .lines()
            .filter(|l| l.starts_with('|'))
            .map(|l| l.split('|').map(str::trim).collect::<Vec<_>>().join("|"))
            .collect();
        let menus = super::super::view::MENUS.iter().filter(|(name, _)| ["PKM", "Task"].contains(name));
        for (label, shortcut, _) in menus.flat_map(|(_, items)| items.iter()) {
            let row = format!("|{shortcut}|{label}|");
            assert!(rows.contains(&row), "README has no row {row}");
        }
    }

    #[test]
    fn ctrl_aliases_of_the_pkm_function_keys() {
        let key = |c: &str, m: Modifiers| command_for_key(&Key::Character(c.into()), m);
        let (ctrl, shifted) = (Modifiers::CTRL, Modifiers::CTRL | Modifiers::SHIFT);
        assert_eq!(key("o", ctrl), Some(Command::PkmOpen));
        assert_eq!(key("f", ctrl), Some(Command::Search));
        assert_eq!(key("f", shifted), Some(Command::Filter));
        assert_eq!(key("n", ctrl), Some(Command::NewPage));
        assert_eq!(key("n", shifted), Some(Command::NewDirectory));
        assert_eq!(key("f", Modifiers::empty()), None);
    }

    #[test]
    fn zoom_keys() {
        let ctrl = Modifiers::CTRL;
        let key = |c: &str| Key::Character(c.into());
        for c in ["+", "=", ";"] {
            assert_eq!(command_for_key(&key(c), ctrl), Some(Command::ZoomIn));
            assert_eq!(command_for_key(&key(c), ctrl | Modifiers::SHIFT), Some(Command::ZoomIn));
        }
        assert_eq!(command_for_key(&key("-"), ctrl), Some(Command::ZoomOut));
        assert_eq!(command_for_key(&key("0"), ctrl), Some(Command::ZoomReset));
        assert_eq!(command_for_key(&key("+"), Modifiers::empty()), None);
    }

    #[test]
    fn only_key_events_something_acts_on_become_messages() {
        use keyboard::key::{NativeCode, Physical};
        let physical = Physical::Unidentified(NativeCode::Unidentified);
        let pressed = |key: Key, text: Option<&str>| keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: physical,
            location: keyboard::Location::Standard,
            modifiers: Modifiers::empty(),
            text: text.map(Into::into),
            repeat: false,
        };
        let released = |key: Key| keyboard::Event::KeyReleased {
            key: key.clone(),
            modified_key: key,
            physical_key: physical,
            location: keyboard::Location::Standard,
            modifiers: Modifiers::empty(),
        };
        assert!(forwarded(&pressed(Key::Character("a".into()), Some("a"))));
        assert!(forwarded(&pressed(Key::Named(Named::F1), None)));
        assert!(forwarded(&pressed(Key::Named(Named::ArrowDown), None)));
        assert!(forwarded(&keyboard::Event::ModifiersChanged(Modifiers::SHIFT)));
        // Nothing acts on a release.
        assert!(!forwarded(&released(Key::Character("a".into()))));
        assert!(!forwarded(&released(Key::Named(Named::F1))));
        // A key an input method takes while composing text.
        assert!(!forwarded(&pressed(Key::Named(Named::Process), None)));
    }
}

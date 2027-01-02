//! The Tasks view driven by its messages, without a window: what the user
//! does with tasks, and what it makes of the pages and the map.

use super::*;
use crate::app::command::TaskCommand as T;
use crate::app::dialog::Dialog;
use crate::app::editor::{EditorMsg, EditorPrefs};
use crate::app::search_panel::SearchMsg;
use crate::app::test_support::{key_event, remove_in_temp, send};
use crate::app::{MenuOf, WindowEvent};
use crate::mindmap::MindMap;
use crate::pkm::filter::Filter;
use crate::pkm::testutil::Fixture;
use crate::pkm::todo_item_text;
use iced::keyboard::{Key, Modifiers, key::Named};
use std::path::PathBuf;

/// The text of page `P` in most tests.
const PAGE: &str = "# P\n\n### Next Steps\n\n* step A\n  * ask Bob first\n* step B\n* step C\n* step D\n* step E\n\n### Journal\n\nbegun\n";

struct Test {
    app: App,
    f: Fixture,
}

/// A map with the pages given below the root, refreshed; the Tasks view is shown.
fn test_with(pages: &[(&str, &str)], prepare: impl FnOnce(&mut Fixture)) -> Test {
    let mut f = Fixture::new();
    let root = f.map.root();
    for (name, text) in pages {
        // Without a byte-order mark: no change may add one.
        std::fs::write(f.doc_dir.join(format!("{name}.md")), text).unwrap();
        f.add_page_node(root, name);
    }
    prepare(&mut f);
    let mut app = App::new(remove_in_temp);
    let path = f.dir.path().join("map.mm");
    f.map.save(&path).unwrap();
    let _ = app.set_doc(MindMap::load(&path).unwrap(), None);
    let mut t = Test { app, f };
    t.run(Command::ShowTasks);
    t.read_pages();
    // What the first refresh added is saved.
    t.run(Command::Save);
    t.app.status.clear();
    t
}

/// Page `P` with `step A` and `step B` in ToDo, in this order, after `first`.
fn with_todo() -> Test {
    test_with(&[("P", PAGE)], |f| {
        let todo = f.todo;
        f.add_child(todo, "first");
        copy(f, "step A", "P");
        copy(f, "step B", "P");
    })
}

/// `<text> (<page>)` linking the page, as the last item of ToDo.
fn copy(f: &mut Fixture, text: &str, page: &str) {
    let n = f.add_page_node(f.todo, page);
    f.map.set_text(n, &todo_item_text(text, page));
}

impl Test {
    fn run(&mut self, command: Command) {
        send(&mut self.app, MapMsg::Command(command));
    }

    fn task(&mut self, command: T) {
        self.run(Command::Task(command));
    }

    fn msg(&mut self, msg: TaskMsg) {
        send(&mut self.app, MapMsg::Tasks(msg));
    }

    fn press(&mut self, key: Named) {
        self.press_with(Key::Named(key), Modifiers::empty());
    }

    fn press_with(&mut self, key: Key, modifiers: Modifiers) {
        send(&mut self.app, MapMsg::Key(key_event(key, modifiers)));
        // Released again.
        send(&mut self.app, MapMsg::Key(iced::keyboard::Event::ModifiersChanged(Modifiers::empty())));
    }

    fn ctrl(&mut self, c: &str) {
        self.press_with(Key::Character(c.into()), Modifiers::CTRL);
    }

    /// What reading the pages in the background started last would deliver.
    fn update(&self) -> (u64, Box<next_steps::Update>) {
        let snapshot = self.app.pages_snapshot(&self.f.doc_dir).unwrap();
        let generation = self.app.doc.as_ref().unwrap().generation();
        (generation, Box::new(next_steps::compute(&snapshot)))
    }

    /// The background reading of the pages comes back.
    fn read_pages(&mut self) {
        let (generation, update) = self.update();
        send(&mut self.app, MapMsg::PagesRead(generation, update));
    }

    /// The rows of the list shown: `text [page]`, and the headings.
    fn rows(&self) -> Vec<String> {
        let name = |h: &Heading| match h {
            Heading::PastDue => "Past Due".to_string(),
            Heading::DueToday => "Due Today".into(),
            Heading::ToDo => "ToDo".into(),
            Heading::Others => "Others".into(),
        };
        let sections = self.app.tasks.sections();
        sections
            .iter()
            .flat_map(|s| {
                let tasks = s.tasks.iter().map(|t| t.text.clone());
                std::iter::once(format!("# {} ({})", name(&s.heading), s.tasks.len())).chain(tasks)
            })
            .collect()
    }

    /// The task shown with this text.
    fn id(&self, text: &str) -> TaskId {
        let sections = self.app.tasks.sections();
        let found = sections.iter().flat_map(|s| &s.tasks).find(|t| t.text == text);
        found.unwrap_or_else(|| panic!("no task {text}: {:?}", self.rows())).id.clone()
    }

    fn click(&mut self, text: &str) {
        let id = self.id(text);
        self.msg(TaskMsg::Clicked(id));
        self.msg(TaskMsg::DragEnd);
    }

    fn click_with(&mut self, text: &str, modifiers: Modifiers) {
        self.app.modifiers = modifiers;
        self.click(text);
        self.app.modifiers = Modifiers::empty();
    }

    /// The texts of the selected tasks, in the order of the list.
    fn selected(&self) -> Vec<String> {
        self.app.tasks.selected().iter().map(|t| t.text.clone()).collect()
    }

    fn file(&self, page: &str) -> PathBuf {
        self.f.doc_dir.join(format!("{page}.md"))
    }

    fn text(&self, page: &str) -> String {
        std::fs::read_to_string(self.file(page)).unwrap()
    }

    fn write(&self, page: &str, text: &str) {
        std::fs::write(self.file(page), text).unwrap();
    }

    fn map(&self) -> &MindMap {
        self.app.doc.as_ref().unwrap().map()
    }

    /// The children of ToDo.
    fn todo(&self) -> Vec<String> {
        let map = self.map();
        map.child_texts(map.find_child_by_text(map.root(), "ToDo").unwrap())
    }

    fn children_of(&self, page: &str) -> Vec<String> {
        let map = self.map();
        map.child_texts(map.find_child_by_text(map.root(), page).unwrap())
    }

    fn dialog(&self) -> Option<&str> {
        self.app.dialogs.front().map(|d| match d {
            Dialog::Message(text) | Dialog::Confirm { text, .. } => text.as_str(),
            Dialog::Input { prompt, .. } => prompt.as_str(),
            _ => panic!("another dialog"),
        })
    }

    /// Answers the input dialog shown; the value it had.
    fn enter(&mut self, text: &str) -> String {
        let Some(Dialog::Input { value, .. }) = self.app.dialogs.front() else {
            panic!("no input: {:?}", self.dialog())
        };
        let value = value.clone();
        send(&mut self.app, MapMsg::DialogInput(text.into()));
        send(&mut self.app, MapMsg::DialogOk);
        value
    }

    fn dirty(&self) -> bool {
        self.app.doc.as_ref().unwrap().dirty()
    }

    /// Opens `page` in an editor window; returns the window.
    fn open(&mut self, page: &str) -> iced::window::Id {
        self.app.editor_prefs = EditorPrefs { builtin: true, ..EditorPrefs::default() };
        let file = self.file(page);
        let _ = self.app.open_page(&file);
        *self.app.editors.keys().last().unwrap()
    }
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

fn day(days: i64) -> String {
    (today() + chrono::Duration::days(days)).format("%y/%m/%d").to_string()
}

// --- Switching ---

#[test]
fn ctrl_t_switches_there_and_back() {
    let mut t = with_todo();
    t.run(Command::ShowMap);
    let p = t.map().find_child_by_text(t.map().root(), "P").unwrap();
    t.app.doc.as_mut().unwrap().select(vec![p]);
    t.ctrl("t");
    assert!(t.app.tasks.shown);
    assert_eq!(t.rows().len(), 10);
    t.ctrl("t");
    assert!(!t.app.tasks.shown);
    assert_eq!(t.app.doc.as_ref().unwrap().selection(), &[p]);
}

#[test]
fn without_a_map_there_are_no_tasks_to_switch_to() {
    let mut app = App::new(remove_in_temp);
    send(&mut app, MapMsg::Command(Command::ToggleTasks));
    assert!(!app.tasks.shown);
}

#[test]
fn map_commands_do_nothing_in_the_tasks_view_and_task_commands_nothing_on_the_map() {
    let mut t = with_todo();
    t.click("step A");
    let before = t.map().to_xml();
    for key in [Named::Tab, Named::F3, Named::F5, Named::F9, Named::F10] {
        t.press(key);
    }
    for cmd in [Command::NewChild, Command::Paste, Command::PkmDeleteNow, Command::Filter] {
        assert!(!t.app.enabled(cmd), "{cmd:?}");
        t.run(cmd);
    }
    assert_eq!(t.map().to_xml(), before);
    assert!(t.app.dialogs.is_empty() && t.app.node_edit.is_none());
    for cmd in
        [Command::Save, Command::Undo, Command::Search, Command::Update, Command::ZoomIn, Command::Task(T::Complete)]
    {
        assert!(t.app.enabled(cmd), "{cmd:?}");
    }
    t.run(Command::ShowMap);
    assert!(!t.app.enabled(Command::Task(T::Complete)) && t.app.enabled(Command::NewChild));
    t.task(T::Complete);
    assert_eq!(t.text("P"), PAGE);
}

#[test]
fn the_sections_come_in_the_order_todo_due_today_past_due_others() {
    let t = with_todo();
    let headings: Vec<String> = t.rows().into_iter().filter(|r| r.starts_with("# ")).collect();
    let names: Vec<&str> = headings.iter().map(|h| h[2..].split(" (").next().unwrap()).collect();
    assert_eq!(names, ["ToDo", "Due Today", "Past Due", "Others"]);
}

#[test]
fn the_tasks_view_zooms_apart_from_the_map() {
    let mut t = with_todo();
    let map_zoom = t.app.viewport.zoom();
    assert_eq!(t.app.tasks.zoom(), 1.0);
    t.ctrl("+");
    t.ctrl("+");
    assert_eq!(t.app.tasks.zoom(), 1.25);
    t.ctrl("-");
    assert_eq!(t.app.tasks.zoom(), 1.1);
    t.ctrl("0");
    assert_eq!(t.app.tasks.zoom(), 1.0);
    t.run(Command::ZoomOut);
    assert_eq!(t.app.tasks.zoom(), 0.9);
    assert_eq!(t.app.viewport.zoom(), map_zoom);
    // On the map, the commands zoom the map and leave the list alone.
    t.run(Command::ShowMap);
    t.run(Command::ZoomIn);
    assert_eq!(t.app.tasks.zoom(), 0.9);
    assert_eq!(t.app.viewport.zoom(), 1.1);
}

#[test]
fn ctrl_wheel_zooms_the_list_in_steps_and_keeps_the_point_under_the_pointer() {
    let mut t = with_todo();
    let up = |y| {
        MapMsg::Tasks(TaskMsg::ZoomWheel(iced::mouse::ScrollDelta::Lines { x: 0.0, y }, iced::Point::new(10.0, 100.0)))
    };
    t.app.tasks.set_scroll_for_test(200.0);
    send(&mut t.app, up(1.0));
    assert_eq!(t.app.tasks.zoom(), 1.1);
    assert_eq!(t.app.tasks.scroll_for_test(), (200.0 + 100.0) * 1.1 - 100.0);
    // A movement of less than a notch does nothing until it adds up.
    send(&mut t.app, up(0.5));
    assert_eq!(t.app.tasks.zoom(), 1.1);
    send(&mut t.app, up(0.5));
    assert_eq!(t.app.tasks.zoom(), 1.25);
    send(&mut t.app, up(-2.0));
    assert_eq!(t.app.tasks.zoom(), 1.0);
}

#[test]
fn a_new_map_starts_with_its_own_list() {
    let mut t = with_todo();
    t.click("step B");
    let _ = t.app.set_doc(crate::pkm::new_map("other", "docs"), None);
    // The view stays the one shown.
    assert!(t.app.tasks.shown);
    assert_eq!((t.rows(), t.selected()), (vec![], vec![]));
}

// --- Keeping the lists current ---

#[test]
fn others_lists_the_items_that_are_not_in_todo() {
    let t = with_todo();
    assert_eq!(
        t.rows(),
        [
            "# ToDo (3)",
            "first",
            "step A",
            "step B",
            "# Due Today (0)",
            "# Past Due (0)",
            "# Others (3)",
            "step C",
            "step D",
            "step E"
        ]
    );
    let ids: Vec<bool> = t.app.tasks.sections()[3].tasks.iter().map(|t| matches!(t.id, TaskId::Item(_))).collect();
    assert_eq!(ids, [true, true, true]);
}

#[test]
fn the_pages_are_read_when_the_window_gets_the_keyboard() {
    let mut t = with_todo();
    t.click("step B");
    assert!(!t.app.tasks.reading());
    t.write("P", "### Next Steps\n* step B\n");
    let window = t.app.main_window;
    send(&mut t.app, Message::Window(window, WindowEvent::Focused));
    assert!(t.app.tasks.reading());
    t.read_pages();
    assert!(!t.app.tasks.reading());
    assert_eq!(t.todo(), ["first", "step B (P)"]);
    assert_eq!(t.selected(), ["step B"]);
    // On the map it has nothing to read for.
    t.run(Command::ShowMap);
    send(&mut t.app, Message::Window(window, WindowEvent::Focused));
    assert!(!t.app.tasks.reading());
}

#[test]
fn saving_a_page_in_an_editor_reads_the_pages() {
    let mut t = with_todo();
    let id = t.open("P");
    let editor = t.app.editors.get_mut(&id).unwrap();
    let text = editor.page.text().replace("* step B\n", "");
    let sel = editor.page.sel();
    editor.page.set_text(text, sel);
    send(&mut t.app, Message::Editor(id, EditorMsg::Focused));
    assert!(!t.app.tasks.reading());
    let save = EditorMsg::Command(crate::app::editor::EditorCommand::Save);
    send(&mut t.app, Message::Editor(id, save));
    assert!(t.app.tasks.reading());
    t.read_pages();
    assert_eq!(t.todo(), ["first", "step A (P)"]);
}

#[test]
fn pages_read_before_a_change_are_not_taken() {
    let mut t = with_todo();
    let (generation, outdated) = t.update();
    t.click("step B");
    t.task(T::Edit);
    t.enter("step B with Bob");
    assert_eq!(t.todo(), ["first", "step A (P)", "step B with Bob (P)"]);
    send(&mut t.app, MapMsg::NextStepsComputed(generation, outdated));
    // The reworded item is not deleted as one the page no longer has.
    assert_eq!(t.todo(), ["first", "step A (P)", "step B with Bob (P)"]);
    assert!(t.app.tasks.reading());
    t.read_pages();
    assert_eq!(t.todo(), ["first", "step A (P)", "step B with Bob (P)"]);
}

// --- Selecting ---

#[test]
fn tasks_are_selected_with_the_mouse_like_nodes() {
    let mut t = with_todo();
    t.click("step B");
    t.click_with("step D", Modifiers::SHIFT);
    assert_eq!(t.selected(), ["step B", "step C", "step D"]);
    t.click_with("step C", Modifiers::CTRL);
    assert_eq!(t.selected(), ["step B", "step D"]);
    t.click_with("step A", Modifiers::CTRL);
    assert_eq!(t.selected(), ["step A", "step B", "step D"]);
    // A right click keeps the selection on one of them, else selects the task.
    let d = t.id("step D");
    t.msg(TaskMsg::RightClicked(d));
    assert_eq!(t.selected().len(), 3);
    send(&mut t.app, MapMsg::CloseContextMenu);
    let e = t.id("step E");
    t.msg(TaskMsg::RightClicked(e));
    assert_eq!(t.selected(), ["step E"]);
}

#[test]
fn the_arrow_keys_move_through_the_tasks() {
    let mut t = with_todo();
    t.press(Named::ArrowDown);
    assert_eq!(t.selected(), ["first"]);
    t.press(Named::ArrowDown);
    t.press_with(Key::Named(Named::ArrowDown), Modifiers::SHIFT);
    assert_eq!(t.selected(), ["step A", "step B"]);
    t.press_with(Key::Named(Named::ArrowUp), Modifiers::SHIFT);
    assert_eq!(t.selected(), ["step A"]);
    t.press(Named::End);
    assert_eq!(t.selected(), ["step E"]);
    t.press(Named::ArrowDown);
    assert_eq!(t.selected(), ["step E"]);
    t.press(Named::Home);
    assert_eq!(t.selected(), ["first"]);
}

#[test]
fn folded_sections_are_skipped() {
    let mut t = with_todo();
    t.click("step B");
    t.press(Named::ArrowDown);
    assert_eq!(t.selected(), ["step C"]);
    t.click("step B");
    t.msg(TaskMsg::HeadingClicked(Heading::Others));
    t.press(Named::ArrowDown);
    assert_eq!(t.selected(), ["step B"]);
    t.msg(TaskMsg::HeadingClicked(Heading::Others));
    t.press(Named::ArrowDown);
    assert_eq!(t.selected(), ["step C"]);
    t.task(T::FoldAll);
    assert!(t.selected().is_empty());
    t.task(T::UnfoldAll);
    assert_eq!(t.rows().len(), 10);
}

// --- Opening ---

#[test]
fn a_tasks_page_is_opened() {
    let mut t = with_todo();
    t.app.editor_prefs = EditorPrefs { builtin: true, ..EditorPrefs::default() };
    let a = t.id("step A");
    t.msg(TaskMsg::DoubleClicked(a));
    assert!(t.app.dialogs.is_empty());
    let pages: Vec<_> = t.app.editors.values().map(|e| e.page.path().to_path_buf()).collect();
    assert_eq!(pages.len(), 1);
    assert!(crate::paths::same_file(&pages[0], &t.file("P")));
    t.click("first");
    t.press(Named::Enter);
    assert_eq!(t.app.status.text(), "no page to open.");
    assert_eq!(t.app.editors.len(), 1);
}

#[test]
fn show_in_map_selects_the_node_of_the_page() {
    let mut t = with_todo();
    t.app.doc.as_mut().unwrap().set_filter(Filter::Keyword("first".into()));
    t.click("step A");
    t.task(T::ShowInMap);
    assert!(!t.app.tasks.shown);
    let doc = t.app.doc.as_ref().unwrap();
    assert_eq!(doc.map().text(doc.focus()), "P");
    assert_eq!(*doc.filter(), Filter::All);
}

#[test]
fn selecting_a_search_results_node_shows_the_map() {
    let mut t = with_todo();
    let p = t.map().find_child_by_text(t.map().root(), "P").unwrap();
    t.app.search.hits = vec![crate::search::SearchHit {
        file: t.file("P"),
        relative_path: "P.md".into(),
        last_modified: 0,
        snippet: Default::default(),
    }];
    t.app.search.nodes = vec![Some(p)];
    t.app.search.selected = Some(0);
    send(&mut t.app, MapMsg::Search(SearchMsg::SelectNode));
    assert!(!t.app.tasks.shown);
    assert_eq!(t.app.doc.as_ref().unwrap().focus(), p);
}

// --- Completing ---

#[test]
fn completing_a_task_takes_its_line_and_its_copy_in_todo() {
    let mut t = with_todo();
    t.click("step B");
    t.press(Named::Space);
    assert!(t.app.dialogs.is_empty());
    assert_eq!(t.text("P"), PAGE.replace("* step B\n", ""));
    assert_eq!(t.todo(), ["first", "step A (P)"]);
    assert!(t.app.status.text().contains("step B") && t.app.status.text().contains("Ctrl+Z"));
    assert!(t.app.tasks.reading());
}

/// A node the user wrote below a page node is none of the task's, whatever it
/// is named.
#[test]
fn completing_a_task_leaves_what_is_below_its_page_node() {
    let mut t = test_with(&[("P", PAGE)], |f| {
        let page = node_named(f, "P");
        let own = f.add_child(page, "step B");
        f.add_child(own, "written by hand");
    });
    t.click("step B");
    t.press(Named::Space);
    assert!(t.app.dialogs.is_empty(), "{:?}", t.dialog());
    assert_eq!(t.text("P"), PAGE.replace("* step B\n", ""));
    assert_eq!(t.children_of("P"), ["step B"]);
}

#[test]
fn the_task_in_place_of_a_completed_one_is_selected() {
    let mut t = test_with(&[("P", PAGE)], |_| ());
    t.click("step B");
    t.press(Named::Space);
    assert_eq!(t.selected(), ["step C"]);
    t.click("step E");
    t.press(Named::Space);
    assert_eq!(t.selected(), ["step D"]);
}

#[test]
fn completing_a_task_with_notes_asks_first() {
    let mut t = with_todo();
    let a = t.id("step A");
    t.msg(TaskMsg::CheckClicked(a.clone()));
    assert!(t.dialog().unwrap().contains("step A") && t.dialog().unwrap().contains("ask Bob first"));
    let before = t.map().to_xml();
    send(&mut t.app, MapMsg::DialogCancel);
    assert_eq!((t.text("P"), t.map().to_xml(), t.dirty()), (PAGE.into(), before, false));
    assert_eq!(t.app.doc.as_ref().unwrap().undo_pages(), vec![]);
    t.msg(TaskMsg::CheckClicked(a));
    send(&mut t.app, MapMsg::DialogOk);
    assert_eq!(t.text("P"), PAGE.replace("* step A\n  * ask Bob first\n", ""));
    assert_eq!(t.todo(), ["first", "step B (P)"]);
}

#[test]
fn a_click_on_the_check_box_completes_only_that_task() {
    let mut t = with_todo();
    t.click("first");
    let b = t.id("step B");
    t.msg(TaskMsg::CheckClicked(b));
    assert_eq!(t.todo(), ["first", "step A (P)"]);
}

#[test]
fn a_task_of_the_map_alone_goes_without_touching_a_file() {
    let mut t = test_with(&[("P", PAGE)], |f| {
        let todo = f.todo;
        let first = f.add_child(todo, "first");
        f.add_child(first, "a note");
        // The page as a whole.
        let node = f.map.find_child_by_text(f.map.root(), "P").unwrap();
        let link = format!("#{}", f.map.freeplane_id(node));
        let whole = f.add_child(todo, "P");
        f.map.set_link(whole, Some(&link));
    });
    t.click("P");
    t.press(Named::Space);
    assert!(t.app.dialogs.is_empty());
    assert_eq!(t.todo(), ["first"]);
    assert_eq!((t.text("P"), t.children_of("P").len()), (PAGE.into(), 0));
    t.click("first");
    t.press(Named::Space);
    assert!(t.dialog().unwrap().contains("a note"));
    send(&mut t.app, MapMsg::DialogOk);
    assert!(t.todo().is_empty());
}

#[test]
fn several_tasks_are_completed_as_one_step() {
    let other = "### Next Steps\r\n* other\r\n";
    let mut t = test_with(&[("P", PAGE), ("Q", other)], |f| {
        copy(f, "step B", "P");
        copy(f, "other", "Q");
        copy(f, "step C", "P");
    });
    t.click("step B");
    t.click_with("step C", Modifiers::SHIFT);
    t.press(Named::Space);
    assert_eq!(t.text("P"), PAGE.replace("* step B\n* step C\n", ""));
    assert_eq!(t.text("Q"), "### Next Steps\r\n");
    assert!(t.todo().is_empty());
    t.ctrl("z");
    assert_eq!((t.text("P"), t.text("Q")), (PAGE.into(), other.into()));
    assert_eq!(t.todo(), ["step B (P)", "other (Q)", "step C (P)"]);
}

#[test]
fn a_line_that_is_gone_already_is_told() {
    let mut t = with_todo();
    let without = PAGE.replace("* step B\n", "");
    t.write("P", &without);
    t.click("step B");
    t.press(Named::Space);
    assert!(t.dialog().unwrap().contains("step B"));
    assert_eq!(t.text("P"), without);
    assert!(!t.dirty());
    // The lists are read again, which drops it.
    assert!(t.app.tasks.reading());
    t.read_pages();
    assert_eq!(t.todo(), ["first", "step A (P)"]);
}

#[test]
fn a_page_that_cannot_be_written_keeps_its_task() {
    let mut t = test_with(&[("P", PAGE), ("Q", "### Next Steps\n* other\n")], |f| {
        copy(f, "step B", "P");
        copy(f, "other", "Q");
    });
    let mut permissions = std::fs::metadata(t.file("P")).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(t.file("P"), permissions.clone()).unwrap();
    if std::fs::OpenOptions::new().write(true).open(t.file("P")).is_ok() {
        return; // Running as root: every file can be written.
    }
    t.click("step B");
    t.click_with("other", Modifiers::SHIFT);
    t.press(Named::Space);
    assert!(t.dialog().unwrap().contains("failed to save P"));
    assert_eq!(t.todo(), ["step B (P)"]);
    assert_eq!((t.text("P"), t.text("Q")), (PAGE.into(), "### Next Steps\n".into()));
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    std::fs::set_permissions(t.file("P"), permissions).unwrap();
}

#[test]
fn an_open_page_is_saved_first_and_shows_the_change() {
    let mut t = with_todo();
    let id = t.open("P");
    let editor = t.app.editors.get_mut(&id).unwrap();
    let text = editor.page.text().replace("begun", "begun and unsaved");
    let sel = editor.page.sel();
    editor.page.set_text(text, sel);
    t.click("step B");
    t.press(Named::Space);
    let expected = PAGE.replace("begun", "begun and unsaved").replace("* step B\n", "");
    assert_eq!(t.text("P").trim_start_matches('\u{feff}'), expected);
    let editor = &t.app.editors[&id];
    assert_eq!((editor.page.text(), editor.page.is_dirty()), (expected.as_str(), false));
}

#[test]
fn a_page_changed_by_another_program_under_unsaved_text_is_left_alone() {
    let mut t = with_todo();
    let id = t.open("P");
    let editor = t.app.editors.get_mut(&id).unwrap();
    let text = editor.page.text().replace("begun", "begun and unsaved");
    let sel = editor.page.sel();
    editor.page.set_text(text.clone(), sel);
    let elsewhere = PAGE.replace("begun", "from elsewhere");
    t.write("P", &elsewhere);
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::File::options().write(true).open(t.file("P")).unwrap().set_modified(later).unwrap();
    t.click("step B");
    t.press(Named::Space);
    assert!(t.dialog().unwrap().contains("changed by another program"), "{:?}", t.dialog());
    assert_eq!(t.text("P"), elsewhere);
    assert_eq!(t.app.editors[&id].page.text(), text);
    assert_eq!(t.todo().len(), 3);
}

// --- Editing ---

#[test]
fn a_task_is_reworded_in_the_page_and_on_the_map() {
    let mut t = with_todo();
    t.click("step A");
    t.press(Named::F2);
    assert_eq!(t.enter("step A with Bob"), "step A");
    assert_eq!(t.text("P"), PAGE.replace("step A", "step A with Bob"));
    assert_eq!(t.todo(), ["first", "step A with Bob (P)", "step B (P)"]);
    assert_eq!(t.selected(), ["step A with Bob"]);
    t.read_pages();
    assert_eq!(t.todo(), ["first", "step A with Bob (P)", "step B (P)"]);
    // A task of the map alone.
    t.click("first");
    t.ctrl("e");
    assert_eq!(t.enter("first of all"), "first");
    assert_eq!(t.todo()[0], "first of all");
}

#[test]
fn texts_that_make_no_task_are_refused() {
    let mut t = with_todo();
    t.click("step A");
    t.task(T::Edit);
    t.enter("  ");
    assert!(t.app.dialogs.is_empty());
    t.task(T::Edit);
    t.enter("x");
    assert!(t.dialog().unwrap().contains("at least 2 characters"));
    assert_eq!((t.text("P"), t.todo().len(), t.dirty()), (PAGE.into(), 3, false));
}

#[test]
fn a_reworded_item_stays_selected_in_all_next_steps() {
    let mut t = with_todo();
    t.click("step D");
    t.task(T::Edit);
    t.enter("step D later");
    assert_eq!(t.selected(), ["step D later"]);
    t.ctrl("z");
    assert_eq!(t.selected(), ["step D"]);
    assert_eq!(t.text("P"), PAGE);
}

#[test]
fn the_due_date_is_put_in_front_of_the_task() {
    let (late, soon) = (day(-1), day(30));
    let page = format!("### Next Steps\n- {late} pay the bill\n");
    let mut t = test_with(&[("Task", &page)], |_| ());
    assert_eq!(t.rows()[2..], ["# Past Due (1)", "pay the bill"]);
    t.click("pay the bill");
    t.ctrl("d");
    assert_eq!(t.enter(&soon), late);
    assert_eq!(t.text("Task"), format!("### Next Steps\n- {soon} pay the bill\n"));
    assert_eq!(t.rows(), ["# ToDo (0)", "# Due Today (0)", "# Past Due (0)", "# Others (1)", "pay the bill"]);
    t.ctrl("z");
    t.click("pay the bill");
    t.ctrl("d");
    t.enter("24/13/01");
    assert!(t.dialog().unwrap().contains("24/13/01"));
    send(&mut t.app, MapMsg::DialogOk);
    assert_eq!(t.text("Task"), page);
    // Empty: no date.
    t.ctrl("d");
    t.enter("");
    assert_eq!(t.text("Task"), "### Next Steps\n- pay the bill\n");
}

#[test]
fn a_new_task_page_from_a_due_item_goes_to_todo() {
    let page = format!("### Next Steps\n- {} pay the bill\n", day(-1));
    let mut t = test_with(&[("Task", &page)], |_| ());
    t.click("pay the bill");
    assert_eq!(t.app.tasks.page_for_new(), None);
}

#[test]
fn a_task_without_a_date_is_asked_for_one_from_today() {
    let mut t = with_todo();
    t.click("first");
    t.task(T::DueDate);
    let today = day(0);
    assert_eq!(t.enter(&today), today);
    assert_eq!(t.todo()[0], format!("{today} first"));
}

// --- New tasks ---

#[test]
fn a_new_task_of_todo_is_a_task_page_at_its_top() {
    let mut t = with_todo();
    t.press(Named::Insert);
    t.enter("call the bank");
    assert_eq!(t.todo(), ["call the bank", "first", "step A (P)", "step B (P)"]);
    assert_eq!((t.selected(), t.text("P")), (vec!["call the bank".to_string()], PAGE.into()));
    assert!(t.text("call the bank").starts_with("\u{feff}---\r\nstatus: open\r\n---\r\n"));
    assert!(t.f.doc_dir.join("call the bank.assets").is_dir());
    assert_eq!(in_tasks(&t), ["call the bank"]);
    // To go on with the next one, no editor opens; the list learns of the page.
    assert!(t.app.editors.is_empty());
    assert!(t.app.tasks.reading());
    t.read_pages();
    assert!(t.app.tasks.task(&t.id("call the bank")).unwrap().task_page.is_some());
    // Empty or cancelled: nothing.
    t.press(Named::Insert);
    t.enter(" ");
    t.press(Named::Insert);
    send(&mut t.app, MapMsg::DialogCancel);
    assert_eq!(t.todo().len(), 4);
}

#[test]
fn a_new_task_takes_its_date_and_keeps_a_text_that_is_no_file_name() {
    let mut t = with_todo();
    t.press(Named::Insert);
    t.enter("99/12/25 call: the inn");
    assert_eq!(t.todo()[0], "call  the inn");
    let page = t.text("call  the inn");
    assert!(
        page.contains("due: 99/12/25\r\n") && page.contains("---\r\n* call: the inn\r\n\r\n## Journal"),
        "{page:?}"
    );
}

#[test]
fn a_new_task_no_page_can_be_made_for_changes_nothing() {
    let mut t = with_todo();
    let before = t.map().to_xml();
    for (text, message) in
        [("P", "page file already exists."), ("99/12/25", "no page can be named"), ("..", "no page can be named")]
    {
        t.press(Named::Insert);
        t.enter(text);
        assert!(t.dialog().unwrap().contains(message), "{text}: {:?}", t.dialog());
        send(&mut t.app, MapMsg::DialogCancel);
    }
    assert_eq!((t.map().to_xml(), t.text("P")), (before, PAGE.into()));
}

#[test]
fn a_new_task_of_a_page_is_the_first_of_its_next_steps() {
    let mut t = test_with(&[("P", "### Next Steps\n- step A\n"), ("Q", "### Next Steps\n* other\n")], |_| ());
    // Nothing selected says which page.
    assert!(!t.app.enabled(Command::Task(T::NewInPage)));
    t.click("step A");
    t.task(T::NewInPage);
    assert!(t.dialog().unwrap().contains('P'));
    t.enter("step 0");
    assert_eq!(t.text("P"), "### Next Steps\n- step 0\n- step A\n");
    assert_eq!(t.selected(), ["step 0"]);
    assert_eq!(t.rows()[3..], ["# Others (3)", "step 0", "step A", "other"]);
    // Only the page changed: the map is as saved until the refresh.
    assert!(!t.dirty());
    // Next to a selected task of another page.
    t.click("other");
    t.task(T::NewInPage);
    t.enter("another");
    assert_eq!(t.text("Q"), "### Next Steps\n* another\n* other\n");
    t.ctrl("z");
    t.ctrl("z");
    assert_eq!(
        (t.text("P").as_str(), t.text("Q").as_str()),
        ("### Next Steps\n- step A\n", "### Next Steps\n* other\n")
    );
    // Insert adds to ToDo, whatever is selected.
    t.click("other");
    t.press(Named::Insert);
    assert!(t.dialog().unwrap().contains("ToDo"));
}

// --- What is over ---

/// Whether the map shows the node.
fn shown(t: &Test, id: crate::mindmap::NodeId) -> bool {
    t.app.doc.as_ref().unwrap().layout().get(id).is_some()
}

#[test]
fn a_completed_task_page_leaves_the_map_until_it_is_asked_for() {
    let mut t = with_task_page();
    let task = node_named(&t.f, "P");
    let task = t.map().children(task)[0];
    t.run(Command::ShowMap);
    assert!(shown(&t, task));
    t.run(Command::ShowTasks);
    t.click("T");
    t.press(Named::Space);
    t.read_pages();
    t.run(Command::ShowMap);
    assert!(!shown(&t, task));
    t.run(Command::ShowClosed);
    assert!(shown(&t, task) && t.app.doc.as_ref().unwrap().is_over(task));
    t.run(Command::ShowClosed);
    assert!(!shown(&t, task));
    // Going there shows it.
    t.run(Command::ShowTasks);
    t.task(T::ShowDone);
    t.click("T");
    t.task(T::ShowInMap);
    assert!(shown(&t, task) && t.app.doc.as_ref().unwrap().shows_closed());
}

#[test]
fn archive_marks_the_page_or_the_node_and_takes_it_back() {
    let mut t = test_with(&[("P", "text\n")], |f| {
        let root = f.map.root();
        f.add_child(root, "plain");
    });
    t.run(Command::ShowMap);
    let (page, plain) = (node_named(&t.f, "P"), node_named(&t.f, "plain"));
    t.app.doc.as_mut().unwrap().select(vec![page, plain]);
    t.run(Command::Archive);
    assert!(t.app.dialogs.is_empty(), "{:?}", t.dialog());
    let marked = format!("---\narchived: {}\n---\ntext\n", day(0));
    assert_eq!(t.text("P"), marked);
    assert_eq!(t.map().attribute(plain, "archived"), Some(day(0)));
    assert_eq!(t.map().attribute(page, "archived"), None);
    t.read_pages();
    assert!(!shown(&t, page) && !shown(&t, plain));
    t.ctrl("z");
    assert_eq!((t.text("P"), t.map().attribute(plain, "archived")), ("text\n".into(), None));
    t.ctrl("y");
    assert_eq!(t.text("P"), marked);
    t.run(Command::ShowClosed);
    t.app.doc.as_mut().unwrap().select(vec![page, plain]);
    t.run(Command::Unarchive);
    assert_eq!((t.text("P"), t.map().attribute(plain, "archived")), ("text\n".into(), None));
}

#[test]
fn archiving_what_has_open_tasks_asks_first() {
    let mut t = test_with(&[("P", PAGE)], |_| ());
    t.run(Command::ShowMap);
    let page = node_named(&t.f, "P");
    t.app.doc.as_mut().unwrap().select(vec![page]);
    t.run(Command::Archive);
    assert!(t.dialog().unwrap().contains("step B"), "{:?}", t.dialog());
    send(&mut t.app, MapMsg::DialogCancel);
    assert_eq!(t.text("P"), PAGE);
    t.run(Command::Archive);
    send(&mut t.app, MapMsg::DialogOk);
    assert!(t.text("P").starts_with("---\narchived: "));
    t.read_pages();
    t.run(Command::ShowTasks);
    assert!(!t.rows().contains(&"step B".to_string()), "{:?}", t.rows());
}

#[test]
fn archive_task_puts_it_on_hold_and_out_of_todo() {
    let mut t = with_task_page_in_todo();
    t.click("T");
    t.task(T::Archive);
    send(&mut t.app, MapMsg::DialogOk);
    assert!(t.text("T").contains("status: open\n") && t.text("T").contains("archived: "), "{:?}", t.text("T"));
    assert!(t.todo().is_empty());
    assert_eq!(in_tasks(&t), ["T"]);
    t.read_pages();
    assert!(!t.rows().contains(&"T".to_string()), "{:?}", t.rows());
}

#[test]
fn archiving_a_task_page_names_the_notes_that_leave_todo_with_it() {
    let mut t = test_with(&[("T", "---\nstatus: open\n---\n")], |f| {
        let todo = f.todo;
        let node = f.add_page_node(todo, "T");
        f.add_child(node, "ask Bob first");
    });
    t.click("T");
    t.task(T::Archive);
    assert!(t.dialog().is_some_and(|q| q.contains("ask Bob first")), "{:?}", t.dialog());
    send(&mut t.app, MapMsg::DialogCancel);
    assert!(!t.text("T").contains("archived"));
}

#[test]
fn archiving_reads_the_pages_as_they_are_now() {
    let mut t = test_with(&[("P", "text\n")], |_| ());
    t.run(Command::ShowMap);
    t.write("P", "### Next Steps\n* written since\n");
    let page = node_named(&t.f, "P");
    t.app.doc.as_mut().unwrap().select(vec![page]);
    t.run(Command::Archive);
    assert!(t.dialog().is_some_and(|q| q.contains("written since")), "{:?}", t.dialog());
}

#[test]
fn a_read_that_ends_after_a_newer_one_is_not_taken() {
    let mut t = test_with(&[("P", "text\n")], |_| ());
    t.run(Command::ShowMap);
    let (generation, older) = t.update();
    t.write("P", "---\narchived: 27/01/05\n---\ntext\n");
    let (_, newer) = t.update();
    send(&mut t.app, MapMsg::StatesRead(generation, newer));
    send(&mut t.app, MapMsg::StatesRead(generation, older));
    assert!(!shown(&t, node_named(&t.f, "P")));
}

#[test]
fn an_older_reading_changes_nothing_on_the_map() {
    let mut t = with_todo();
    t.write("P", &PAGE.replace("* step B\n", ""));
    let (generation, older) = t.update();
    t.write("P", PAGE);
    let (_, newer) = t.update();
    send(&mut t.app, MapMsg::PagesRead(generation, newer));
    send(&mut t.app, MapMsg::PagesRead(generation, older));
    assert_eq!(t.todo(), ["first", "step A (P)", "step B (P)"]);
}

#[test]
fn converting_takes_an_archived_task_page_out_of_todo() {
    let mut t = test_with(&[("T", "---\nstatus: open\n---\n")], |f| {
        let folder = f.add_child(f.map.root(), "archive");
        let page = node_named(f, "T");
        f.map.move_node(page, folder, None);
        let todo = f.todo;
        let node = f.add_page_node(todo, "T");
        f.add_child(node, "ask Bob first");
    });
    t.run(Command::ShowMap);
    t.run(Command::ConvertArchiveFolders);
    assert!(t.dialog().unwrap().contains("ask Bob first"), "{:?}", t.dialog());
    send(&mut t.app, MapMsg::DialogOk);
    assert!(t.todo().is_empty(), "{:?}", t.todo());
    assert!(t.text("T").contains("archived: "));
}

#[test]
fn archive_folders_are_converted_after_a_question_and_taken_back() {
    let mut t = test_with(&[("P", "text\n"), ("Q", "text\n")], |f| {
        let folder = f.add_child(f.map.root(), "archive");
        let page = node_named(f, "Q");
        f.map.move_node(page, folder, None);
        f.add_child(folder, "note");
    });
    t.run(Command::ShowMap);
    let before = t.map().to_xml();
    t.run(Command::ConvertArchiveFolders);
    let question = t.dialog().unwrap().to_string();
    assert!(question.contains("apart: 1") && question.contains("matter: 1"), "{question}");
    send(&mut t.app, MapMsg::DialogCancel);
    assert_eq!((t.map().to_xml(), t.text("Q")), (before.clone(), "text\n".into()));
    t.run(Command::ConvertArchiveFolders);
    send(&mut t.app, MapMsg::DialogOk);
    let texts = t.map().child_texts(t.map().root());
    assert!(texts.contains(&"Q".to_string()) && texts.contains(&"note".to_string()), "{texts:?}");
    assert!(!texts.contains(&"archive".to_string()), "{texts:?}");
    assert!(t.text("Q").starts_with("---\narchived: "));
    t.run(Command::ConvertArchiveFolders);
    assert!(t.dialog().unwrap().contains("no archive folder"));
    send(&mut t.app, MapMsg::DialogCancel);
    t.ctrl("z");
    assert_eq!((t.map().to_xml(), t.text("Q")), (before, "text\n".into()));
}

// --- Undo ---

#[test]
fn undo_puts_a_completed_task_back_after_a_refresh_and_other_edits() {
    let mut t = with_todo();
    t.click("step A");
    t.press(Named::Space);
    send(&mut t.app, MapMsg::DialogOk);
    t.read_pages();
    t.write("P", &t.text("P").replace("begun", "begun\nmore"));
    t.ctrl("z");
    assert_eq!(t.text("P"), PAGE.replace("begun", "begun\nmore"));
    assert_eq!(t.todo(), ["first", "step A (P)", "step B (P)"]);
    assert_eq!(t.selected(), ["step A"]);
    t.read_pages();
    assert_eq!(t.todo(), ["first", "step A (P)", "step B (P)"]);
    t.ctrl("y");
    t.read_pages();
    assert_eq!(t.text("P"), PAGE.replace("* step A\n  * ask Bob first\n", "").replace("begun", "begun\nmore"));
    assert_eq!(t.todo(), ["first", "step B (P)"]);
    t.ctrl("z");
    t.read_pages();
    assert_eq!(t.text("P"), PAGE.replace("begun", "begun\nmore"));
    assert_eq!(t.todo(), ["first", "step A (P)", "step B (P)"]);
}

#[test]
fn undo_ends_the_message_about_what_was_done() {
    let mut t = with_todo();
    t.click("step B");
    t.press(Named::Space);
    assert_eq!(t.app.status.text(), "completed: step B (Ctrl+Z puts it back)");
    t.ctrl("z");
    assert_eq!(t.app.status.text(), "");
}

#[test]
fn undo_leaves_a_page_without_next_steps_alone_and_says_so() {
    let mut t = with_todo();
    t.click("step B");
    t.press(Named::Space);
    t.write("P", "# P\n");
    t.ctrl("z");
    assert_eq!(t.text("P"), "# P\n");
    let message = t.dialog().unwrap();
    assert!(message.contains('P') && message.contains("step B"), "{message}");
}

#[test]
fn undo_on_the_map_takes_back_a_change_of_a_page_too() {
    let mut t = with_todo();
    t.click("step B");
    t.press(Named::Space);
    t.run(Command::ShowMap);
    t.ctrl("z");
    assert_eq!(t.text("P"), PAGE);
    assert!(t.app.tasks.reading());
}

// --- ToDo ---

#[test]
fn any_item_of_a_page_can_be_added_to_todo() {
    let mut t = with_todo();
    t.click("step D");
    t.click_with("step E", Modifiers::CTRL);
    t.click_with("step A", Modifiers::CTRL);
    t.press(Named::F8);
    assert_eq!(t.todo(), ["step D (P)", "step E (P)", "first", "step A (P)", "step B (P)"]);
    assert_eq!(t.app.status.text(), "added to ToDo: 2");
    let before = t.map().version();
    t.press(Named::F8);
    assert_eq!(t.map().version(), before);
    t.read_pages();
    assert_eq!(t.todo().len(), 5);
}

#[test]
fn removing_from_todo_leaves_the_page() {
    let mut t = with_todo();
    t.click("step A");
    t.press(Named::Delete);
    assert_eq!((t.todo(), t.text("P")), (vec!["first".into(), "step B (P)".into()], PAGE.into()));
    assert_eq!(t.selected(), ["step B"]);
    assert!(t.rows().contains(&"step A".to_string()));
    // Nothing to remove from ToDo for a task of Others.
    t.click("step C");
    t.press(Named::Delete);
    assert_eq!(t.todo(), ["first", "step B (P)"]);
}

#[test]
fn removing_a_task_with_nodes_below_it_asks_first() {
    let mut t = with_todo();
    let first = t.map().find_child_by_text(t.f.todo, "first");
    let map_first = first.unwrap_or_else(|| {
        let todo = t.map().find_child_by_text(t.map().root(), "ToDo").unwrap();
        t.map().find_child_by_text(todo, "first").unwrap()
    });
    t.app.doc.as_mut().unwrap().change(|map| map.add_child(map_first, "a note"));
    t.click("step B");
    t.click("first");
    t.press(Named::Delete);
    assert!(t.dialog().unwrap().contains("a note"));
    send(&mut t.app, MapMsg::DialogCancel);
    assert_eq!(t.todo().len(), 3);
    t.press(Named::Delete);
    send(&mut t.app, MapMsg::DialogOk);
    assert_eq!(t.todo(), ["step A (P)", "step B (P)"]);
}

#[test]
fn tasks_of_todo_are_ordered() {
    let mut t = with_todo();
    t.click("step B");
    t.press_with(Key::Named(Named::ArrowUp), Modifiers::CTRL);
    assert_eq!(t.todo(), ["first", "step B (P)", "step A (P)"]);
    assert_eq!(t.selected(), ["step B"]);
    t.press_with(Key::Named(Named::ArrowDown), Modifiers::CTRL);
    t.task(T::MoveToTop);
    assert_eq!(t.todo(), ["step B (P)", "first", "step A (P)"]);
    // Already there: no step to undo.
    t.task(T::MoveToTop);
    t.ctrl("z");
    assert_eq!(t.todo(), ["first", "step A (P)", "step B (P)"]);
}

#[test]
fn a_task_is_dragged_to_another_place() {
    let mut t = with_todo();
    let point = |y: f32| iced::Point::new(100.0, y);
    let drag = |t: &mut Test, from: &str, over: &str| {
        let (from, over) = (t.id(from), t.id(over));
        t.msg(TaskMsg::Clicked(from));
        t.msg(TaskMsg::DragMove(point(10.0)));
        t.msg(TaskMsg::DragMove(point(60.0)));
        t.msg(TaskMsg::DragOver(over));
    };
    drag(&mut t, "step B", "first");
    assert!(matches!(t.app.tasks.drop_place(), Some(MoveTo::Before(_))));
    t.msg(TaskMsg::DragEnd);
    assert_eq!(t.todo(), ["step B (P)", "first", "step A (P)"]);
    drag(&mut t, "step B", "first");
    assert!(matches!(t.app.tasks.drop_place(), Some(MoveTo::After(_))));
    // Esc cancels.
    send(&mut t.app, MapMsg::Escape);
    t.msg(TaskMsg::DragEnd);
    assert_eq!(t.todo(), ["step B (P)", "first", "step A (P)"]);
    // A press that hardly moves is a click.
    let (first, b) = (t.id("first"), t.id("step B"));
    t.msg(TaskMsg::Clicked(first));
    t.msg(TaskMsg::DragMove(point(10.0)));
    t.msg(TaskMsg::DragMove(point(12.0)));
    t.msg(TaskMsg::DragOver(b));
    t.msg(TaskMsg::DragEnd);
    assert_eq!(t.todo(), ["step B (P)", "first", "step A (P)"]);
}

#[test]
fn several_selected_tasks_are_dragged_together() {
    let mut t = with_todo();
    t.click("step A");
    t.click_with("step B", Modifiers::SHIFT);
    let (a, first) = (t.id("step A"), t.id("first"));
    t.msg(TaskMsg::Clicked(a));
    t.msg(TaskMsg::DragMove(iced::Point::new(0.0, 90.0)));
    t.msg(TaskMsg::DragMove(iced::Point::new(0.0, 20.0)));
    t.msg(TaskMsg::DragOver(first));
    t.msg(TaskMsg::DragEnd);
    assert_eq!(t.todo(), ["step A (P)", "step B (P)", "first"]);
    assert_eq!(t.selected(), ["step A", "step B"]);
    // Released without a drag: the pressed one alone.
    t.click("step A");
    assert_eq!(t.selected(), ["step A"]);
}

// --- Context menus ---

/// The labels of the context menu shown.
fn menu(t: &Test) -> Vec<&'static str> {
    let entries = t.app.context_entries(t.app.context_menu.unwrap().of);
    entries.into_iter().flatten().map(|(label, _, _)| label).collect()
}

#[test]
fn the_menu_of_a_task_offers_what_applies_to_it() {
    let late = format!("{} late", day(-2));
    let mut t = test_with(&[("P", PAGE), ("Q", &format!("### Next Steps\n* {late}\n"))], |f| {
        let todo = f.todo;
        f.add_child(todo, "first");
        copy(f, "step A", "P");
    });
    let mut menu_of = |text: &str| {
        let id = t.id(text);
        t.msg(TaskMsg::RightClicked(id));
        let labels = menu(&t);
        send(&mut t.app, MapMsg::CloseContextMenu);
        labels
    };
    let moves = ["Move to Top", "Move Up", "Move Down"];
    assert_eq!(
        menu_of("first"),
        [&["Complete", "Edit Task...", "Due Date..."][..], &moves, &["Remove from ToDo"]].concat()
    );
    assert_eq!(
        menu_of("step A"),
        [
            &[
                "Complete",
                "Open Page",
                "Show in Map",
                "Edit Task...",
                "Due Date...",
                "Convert to Task Page...",
                "New Task in Page...",
            ][..],
            &moves,
            &["Remove from ToDo"],
        ]
        .concat()
    );
    assert_eq!(
        menu_of("late"),
        [
            "Complete",
            "Open Page",
            "Show in Map",
            "Edit Task...",
            "Due Date...",
            "Convert to Task Page...",
            "New Task in Page...",
            "Add to ToDo"
        ]
    );
    // Several: only what applies to all of them.
    t.click("first");
    t.click_with("step A", Modifiers::CTRL);
    let id = t.id("step A");
    t.msg(TaskMsg::RightClicked(id));
    assert_eq!(menu(&t), [&["Complete"][..], &moves, &["Remove from ToDo"]].concat());
    assert_eq!(t.app.context_menu.unwrap().of, MenuOf::Task);
}

#[test]
fn the_menus_beside_the_tasks() {
    let mut t = with_todo();
    let update = "Update Next Steps and Search Index";
    let all = ["New Task...", "New Task Page...", "Show Done Tasks", "Fold All", "Unfold All", update];
    t.msg(TaskMsg::SpaceRightClicked);
    assert_eq!(menu(&t), all);
    // A heading opens the same menu (a right-click on it is one on the space).
    t.msg(TaskMsg::SpaceRightClicked);
    assert_eq!(menu(&t), all);
}

// --- Drawing ---

/// The list is laid out and drawn, whatever is in it.
#[test]
fn the_view_is_drawn() {
    use crate::app::test_support::headless_renderer;
    use iced_runtime::user_interface::{Cache, UserInterface};
    let mut t = with_todo();
    let mut renderer = headless_renderer();
    t.click("step A");
    for width in [400.0, 1280.0] {
        let size = iced::Size::new(width, 800.0);
        t.app.window_size = size;
        let _ = UserInterface::build(t.app.map_window(), size, Cache::new(), &mut renderer);
    }
}

// --- Task pages ---

/// A task page with a step of its own, due far in the future.
const TASK_PAGE: &str = "---\nstatus: open\ndue: 99/01/01\n---\n[assets](T.assets)\n\n## Contents\n\n### Next Steps\n\n* inner step\n\n## Journal\n";

fn node_named(f: &Fixture, name: &str) -> crate::mindmap::NodeId {
    f.map.find_child_by_text(f.map.root(), name).unwrap()
}

/// Page `P`, with the node of the task page `T` below it; the lists of all tasks are shown.
fn with_task_page() -> Test {
    test_with(&[("P", PAGE), ("T", TASK_PAGE)], |f| {
        let (p, task) = (node_named(f, "P"), node_named(f, "T"));
        f.map.move_node(task, p, None);
    })
}

#[test]
fn a_task_page_is_listed_with_the_tasks_of_the_page_it_is_below() {
    let t = with_task_page();
    assert_eq!(t.rows()[3..], ["# Others (7)", "step A", "step B", "step C", "step D", "step E", "T", "inner step"]);
    // The node of the task page is the only one below that of the page.
    assert_eq!(t.children_of("P"), ["T"]);
    let task = t.app.tasks.task(&t.id("T")).unwrap();
    assert_eq!(
        (task.page.as_deref(), task.due.as_ref().map(|d| d.0.as_str()), task.checked),
        (Some("T"), Some("99/01/01"), false)
    );
    assert_eq!(task.task_page.as_ref().and_then(|p| p.parent.as_deref()), Some("P"));
}

#[test]
fn completing_a_task_page_marks_it_done_and_keeps_page_and_node() {
    let mut t = with_task_page();
    t.click("T");
    t.press(Named::Space);
    // The inner step of T is open, but that is a step, not a task page: no question.
    assert!(t.app.dialogs.is_empty());
    let done = format!("status: done\ndue: 99/01/01\ndone: {}\n", day(0));
    assert_eq!(t.text("T"), TASK_PAGE.replace("status: open\ndue: 99/01/01\n", &done));
    assert!(t.app.status.text().contains("completed: T"));
    assert!(t.children_of("P").contains(&"T".to_string()));
    assert!(!t.rows().contains(&"T".to_string()));
    // Shown with the done tasks, checked.
    t.task(T::ShowDone);
    assert!(t.rows().contains(&"T".to_string()));
    assert!(t.app.tasks.task(&t.id("T")).unwrap().checked);
    // Undo puts the page back as it was.
    t.ctrl("z");
    assert_eq!(t.text("T"), TASK_PAGE);
    // Completing it again and then opening it again by the check box.
    t.click("T");
    t.press(Named::Space);
    assert!(t.text("T").contains("status: done"));
    t.msg(TaskMsg::CheckClicked(t.id("T")));
    assert_eq!(t.text("T"), TASK_PAGE);
}

#[test]
fn cancelling_marks_the_page_cancelled() {
    let mut t = with_task_page();
    t.click("T");
    t.task(T::Cancel);
    assert!(t.text("T").contains("status: cancelled"));
    assert!(t.text("T").contains(&format!("done: {}", day(0))));
    // Not for a task that is cancelled, nor for an item.
    t.task(T::ShowDone);
    t.click("T");
    assert!(!t.app.enabled(Command::Task(T::Cancel)));
    t.click("step A");
    assert!(!t.app.enabled(Command::Task(T::Cancel)));
}

#[test]
fn completing_a_task_page_with_open_tasks_below_asks_first() {
    let mut t = test_with(&[("P", PAGE), ("T", TASK_PAGE), ("U", "---\nstatus: open\n---\n")], |f| {
        let (p, task, sub) = (node_named(f, "P"), node_named(f, "T"), node_named(f, "U"));
        f.map.move_node(task, p, None);
        f.map.move_node(sub, task, None);
    });
    t.click("T");
    t.press(Named::Space);
    assert!(t.dialog().unwrap().contains('U'), "{:?}", t.dialog());
    assert_eq!(t.text("T"), TASK_PAGE);
    send(&mut t.app, MapMsg::DialogCancel);
    t.press(Named::Space);
    send(&mut t.app, MapMsg::DialogOk);
    assert!(t.text("T").contains("status: done"));
    // U stays open.
    assert_eq!(t.text("U"), "---\nstatus: open\n---\n");
}

#[test]
fn the_due_date_of_a_task_page_is_in_its_front_matter() {
    let mut t = with_task_page();
    t.click("T");
    t.task(T::DueDate);
    assert_eq!(t.enter("24/05/09"), "99/01/01");
    assert_eq!(t.text("T"), TASK_PAGE.replace("99/01/01", "24/05/09"));
    // Past due: in the list ToDo.
    assert_eq!(t.rows()[2..4], ["# Past Due (1)", "T"]);
    t.ctrl("z");
    assert_eq!(t.text("T"), TASK_PAGE);
    t.click("T");
    t.task(T::DueDate);
    t.enter("");
    assert_eq!(t.text("T"), TASK_PAGE.replace("due: 99/01/01\n", ""));
}

#[test]
fn a_task_page_is_renamed_with_its_files() {
    let mut t = with_task_page();
    std::fs::create_dir(t.f.doc_dir.join("T.assets")).unwrap();
    t.click("T");
    t.task(T::Edit);
    assert_eq!(t.enter("Task Two"), "T");
    assert!(t.file("Task Two").is_file() && !t.file("T").exists());
    assert!(t.f.doc_dir.join("Task Two.assets").is_dir());
    t.read_pages();
    assert_eq!(t.children_of("P").last().map(String::as_str), Some("Task Two"));
    assert!(t.rows().contains(&"Task Two".to_string()));
    assert!(t.text("Task Two").contains("[assets](Task Two.assets)"));
}

#[test]
fn a_task_page_goes_to_todo_and_comes_out_again() {
    let mut t = with_task_page();
    t.click("T");
    t.press(Named::F8);
    assert_eq!(t.todo(), ["T"]);
    t.read_pages();
    // In ToDo it is listed there and no longer in Others, so it is not added again.
    assert!(t.app.tasks.task(&t.id("T")).unwrap().in_todo);
    t.click("T");
    assert!(!t.app.enabled(Command::Task(T::Add)));
    // The refresh keeps the node.
    assert_eq!(t.todo(), ["T"]);
    assert_eq!(t.rows()[..4], ["# ToDo (1)", "T", "# Due Today (0)", "# Past Due (0)"]);
    assert_eq!(t.rows().len(), 4 + 1 + 6);
    t.click("T");
    t.press(Named::Space);
    // Done: out of ToDo, the page marked.
    assert_eq!(t.todo(), Vec::<String>::new());
    assert!(t.text("T").contains("status: done"));
    t.ctrl("z");
    assert_eq!(t.todo(), ["T"]);
    assert_eq!(t.text("T"), TASK_PAGE);
}

#[test]
fn a_new_task_page_is_made_below_the_page() {
    let mut t = with_task_page();
    t.click("step A");
    t.task(T::NewPage);
    assert!(t.dialog().unwrap().contains("below P"));
    t.enter("New one");
    let page = t.text("New one");
    assert!(page.starts_with("\u{feff}---\r\nstatus: open\r\n---\r\n"), "{page:?}");
    assert!(page.contains("## Journal") && !page.contains("## Contents") && !page.contains("Next Steps"), "{page:?}");
    assert!(t.f.doc_dir.join("New one.assets").is_dir());
    assert_eq!(t.children_of("P").last().map(String::as_str), Some("New one"));
    t.read_pages();
    assert!(t.rows().contains(&"New one".to_string()));
    assert_eq!(t.selected(), ["New one"]);
    // The name is taken.
    t.click("step A");
    t.task(T::NewPage);
    t.enter("New one");
    assert_eq!(t.dialog(), Some("page file already exists."));
    assert_eq!(t.children_of("P").iter().filter(|c| *c == "New one").count(), 1);
}

/// The texts of the children of root > Tasks.
fn in_tasks(t: &Test) -> Vec<String> {
    let map = t.map();
    map.find_child_by_text(map.root(), "Tasks").map_or_else(Vec::new, |n| map.child_texts(n))
}

/// Page `P`, and the task page `T` with a node in ToDo alone, as made by hand.
fn with_task_page_in_todo() -> Test {
    test_with(&[("P", PAGE), ("T", TASK_PAGE)], |f| {
        let (task, todo) = (node_named(f, "T"), f.todo);
        f.map.move_node(task, todo, None);
    })
}

#[test]
fn completing_a_task_page_with_no_node_but_in_todo_keeps_one_below_tasks() {
    let mut t = with_task_page_in_todo();
    let before = t.map().to_xml();
    t.click("T");
    t.press(Named::Space);
    assert!(t.app.dialogs.is_empty(), "{:?}", t.dialog());
    assert!(t.text("T").contains("status: done"));
    assert!(t.todo().is_empty());
    assert_eq!(in_tasks(&t), ["T"]);
    // Listed with the done tasks.
    t.read_pages();
    t.task(T::ShowDone);
    assert!(t.rows().contains(&"T".to_string()), "{:?}", t.rows());
    t.ctrl("z");
    assert_eq!(t.text("T"), TASK_PAGE);
    assert_eq!(t.map().to_xml(), before);
}

#[test]
fn removing_a_task_page_from_todo_keeps_it_listed() {
    let mut t = with_task_page_in_todo();
    t.click("T");
    t.press(Named::Delete);
    assert!(t.app.dialogs.is_empty(), "{:?}", t.dialog());
    assert!(t.todo().is_empty());
    assert_eq!(in_tasks(&t), ["T"]);
    // Read again, so that it is in Others at once.
    assert!(t.app.tasks.reading());
    t.read_pages();
    assert!(t.rows().contains(&"T".to_string()), "{:?}", t.rows());
}

#[test]
fn a_task_page_put_into_todo_is_read_again_at_once() {
    let mut t = with_task_page();
    t.click("T");
    t.press(Named::F8);
    assert_eq!(t.todo(), ["T"]);
    assert!(t.app.tasks.reading());
    t.read_pages();
    assert_eq!(t.rows().iter().filter(|r| *r == "T").count(), 1, "{:?}", t.rows());
}

#[test]
fn a_new_task_page_on_the_map_in_todo_gets_a_node_below_tasks() {
    let mut t = test_with(&[("P", PAGE)], |f| {
        let group = f.add_child(f.todo, "group");
        f.add_child(group, "Fresh");
    });
    t.run(Command::ShowMap);
    let map = t.map();
    let todo = map.find_child_by_text(map.root(), "ToDo").unwrap();
    let group = map.find_child_by_text(todo, "group").unwrap();
    let node = map.find_child_by_text(group, "Fresh").unwrap();
    t.app.doc.as_mut().unwrap().select(vec![node]);
    t.run(Command::NewTaskPage);
    assert_eq!(in_tasks(&t), ["Fresh"]);
}

#[test]
fn converting_an_item_of_a_page_of_todo_puts_the_task_below_tasks() {
    let mut t = test_with(&[("P", PAGE)], |f| {
        let (page, group) = (node_named(f, "P"), f.add_child(f.todo, "group"));
        f.map.move_node(page, group, None);
    });
    t.click("step B");
    t.task(T::ToPage);
    t.enter("Step B page");
    assert_eq!(in_tasks(&t), ["P"]);
    let map = t.map();
    let tasks = map.find_child_by_text(map.root(), "Tasks").unwrap();
    let parent = map.find_child_by_text(tasks, "P").unwrap();
    assert_eq!(map.child_texts(parent), ["Step B page"]);
}

#[test]
fn make_task_in_todo_gives_the_page_a_node_below_tasks() {
    let mut t = test_with(&[("P", PAGE)], |f| {
        let (page, todo) = (node_named(f, "P"), f.todo);
        let group = f.add_child(todo, "group");
        f.map.move_node(page, group, None);
    });
    t.run(Command::ShowMap);
    let map = t.map();
    let todo = map.find_child_by_text(map.root(), "ToDo").unwrap();
    let group = map.find_child_by_text(todo, "group").unwrap();
    let page = map.find_child_by_text(group, "P").unwrap();
    t.app.doc.as_mut().unwrap().select(vec![page]);
    t.run(Command::MakeTask);
    assert_eq!(in_tasks(&t), ["P"]);
}

#[test]
fn a_new_task_page_below_a_page_of_todo_is_below_its_node_in_tasks() {
    let mut t = with_task_page_in_todo();
    let message = t.app.new_task_page(Some("T"), "Sub");
    drop(message);
    assert_eq!(in_tasks(&t), ["T"]);
    let map = t.map();
    let tasks = map.find_child_by_text(map.root(), "Tasks").unwrap();
    let parent = map.find_child_by_text(tasks, "T").unwrap();
    assert_eq!(map.child_texts(parent), ["Sub"]);
}

#[test]
fn a_new_task_page_in_todo_goes_to_the_top() {
    let mut t = with_todo();
    t.task(T::NewPage);
    assert!(t.dialog().unwrap().contains("in ToDo"));
    t.enter("Do it");
    assert_eq!(t.todo(), ["Do it", "first", "step A (P)", "step B (P)"]);
    assert!(t.text("Do it").contains("status: open"));
    assert_eq!(t.selected(), ["Do it"]);
    // Its own node, which stays when the one in ToDo goes.
    assert_eq!(in_tasks(&t), ["Do it"]);
}

#[test]
fn an_item_becomes_a_task_page_with_its_date_and_notes() {
    let mut t = with_todo();
    t.click("step A");
    t.task(T::ToPage);
    assert_eq!(t.enter("Step A page"), "step A");
    let page = t.text("Step A page");
    assert!(page.starts_with("\u{feff}---\r\nstatus: open\r\n---\r\n"), "{page:?}");
    assert!(page.contains("* step A\r\n") && page.contains("* ask Bob first"), "{page:?}");
    // Taken out of the page and from ToDo; the page is below the node of P.
    assert_eq!(t.text("P"), PAGE.replace("* step A\n  * ask Bob first\n", ""));
    assert_eq!(t.todo(), ["first", "step B (P)"]);
    assert_eq!(t.children_of("P").last().map(String::as_str), Some("Step A page"));
    t.read_pages();
    assert_eq!(t.selected(), ["Step A page"]);
    // One undo step puts the line back; the page file stays, the node goes.
    t.ctrl("z");
    assert_eq!(t.text("P"), PAGE);
    assert_eq!(t.todo(), ["first", "step A (P)", "step B (P)"]);
    assert!(!t.children_of("P").contains(&"Step A page".to_string()));
}

#[test]
fn a_dated_item_gives_its_date_to_the_page() {
    let date = day(3);
    let page = format!("### Next Steps\n\n* {date} pay the bill\n");
    let mut t = test_with(&[("P", &page)], |_| ());
    t.click("pay the bill");
    t.task(T::ToPage);
    assert_eq!(t.enter("Pay"), "pay the bill");
    assert!(t.text("Pay").contains(&format!("due: {date}")), "{}", t.text("Pay"));
    assert!(!t.text("P").contains("pay the bill"));
}

#[test]
fn make_task_gives_a_page_the_front_matter_and_can_be_taken_back() {
    let mut t = test_with(&[("P", PAGE)], |_| ());
    t.run(Command::ShowMap);
    let p = t.map().find_child_by_text(t.map().root(), "P").unwrap();
    t.app.doc.as_mut().unwrap().select(vec![p]);
    t.run(Command::MakeTask);
    assert_eq!(t.text("P"), format!("---\nstatus: open\n---\n{PAGE}"));
    // Again: it is a task already.
    t.run(Command::MakeTask);
    assert_eq!(t.text("P"), format!("---\nstatus: open\n---\n{PAGE}"));
    t.run(Command::Undo);
    assert_eq!(t.text("P"), PAGE);
}

#[test]
fn the_map_makes_a_task_page_from_a_node() {
    let mut t = test_with(&[("P", PAGE)], |_| ());
    t.run(Command::ShowMap);
    let doc = t.app.doc.as_mut().unwrap();
    let root = doc.map().root();
    let node = doc.try_change(|map| Ok::<_, String>(map.add_child(root, "Fresh"))).unwrap();
    doc.select(vec![node]);
    t.run(Command::NewTaskPage);
    assert!(t.text("Fresh").starts_with("\u{feff}---\r\nstatus: open\r\n---\r\n"), "{:?}", t.text("Fresh"));
}

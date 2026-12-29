//! The application driven by its messages, without a window: what the user
//! does (keys, commands, dialog answers) and what arrives from the background.

use super::command::Command;
use super::dialog::Dialog;
use super::file::{AfterUnsaved, FileAction};
use super::scroll_watch::Visible;
use super::test_support::{key_event, remove_in_temp, send, type_node_text};
use super::{App, MapMsg, settings};
use crate::mindmap::MindMap;
use crate::pkm::filter::Filter;
use crate::pkm::next_steps;
use crate::pkm::testutil::Fixture;
use iced::keyboard::{Key, Modifiers, key::Named};

fn app_with(map: MindMap) -> App {
    let mut app = App::new(remove_in_temp);
    let _ = app.set_doc(map, None);
    app
}

fn press(app: &mut App, key: Named) {
    send(app, MapMsg::Key(key_event(Key::Named(key), Modifiers::empty())));
}

fn map(app: &App) -> &MindMap {
    app.doc.as_ref().unwrap().map()
}

fn root_texts(app: &App) -> Vec<String> {
    map(app).child_texts(map(app).root())
}

#[test]
fn a_new_node_asks_for_its_text_and_undo_removes_it() {
    let mut app = app_with(MindMap::new("root"));
    press(&mut app, Named::Tab);
    assert!(app.dialogs.is_empty() && app.node_edit.is_some());
    type_node_text(&mut app, "child");
    press(&mut app, Named::Enter);
    assert!(app.dialogs.is_empty() && app.node_edit.is_none());
    assert_eq!(root_texts(&app), vec!["child"]);
    assert!(app.doc.as_ref().unwrap().dirty());
    send(&mut app, MapMsg::Command(Command::Undo));
    assert!(root_texts(&app).is_empty());
}

#[test]
fn cancelling_a_new_node_leaves_the_map_as_it_was() {
    let mut app = app_with(MindMap::new("root"));
    let before = map(&app).to_xml();
    press(&mut app, Named::Tab);
    send(&mut app, MapMsg::Escape);
    assert!(app.dialogs.is_empty());
    assert_eq!(map(&app).to_xml(), before);
    // Still saved, and no refresh is called for.
    let doc = app.doc.as_ref().unwrap();
    assert!(!doc.dirty() && !doc.edited_since_refresh());
    // Leaving the text empty removes it too.
    press(&mut app, Named::Enter);
    send(&mut app, MapMsg::NodeEditConfirm);
    assert_eq!(map(&app).to_xml(), before);
}

#[test]
fn cancelling_a_new_sibling_selects_the_node_it_was_added_after() {
    let mut map = MindMap::new("root");
    let root = map.root();
    let a = map.add_child(root, "a");
    map.add_child(a, "a1");
    let mut app = app_with(map);
    app.doc.as_mut().unwrap().select(vec![a]);
    // Enter, then Esc: `a` is selected again, not its parent.
    press(&mut app, Named::Enter);
    send(&mut app, MapMsg::Escape);
    assert_eq!(app.doc.as_ref().unwrap().selection(), &[a]);
    // So is a new sibling left empty.
    press(&mut app, Named::Enter);
    send(&mut app, MapMsg::NodeEditConfirm);
    assert_eq!(app.doc.as_ref().unwrap().selection(), &[a]);
    assert_eq!(root_texts(&app), vec!["a"]);
}

#[test]
fn a_new_sibling_cancelled_after_a_refresh_selects_the_node_it_was_added_after() {
    let mut f = Fixture::new();
    let root = f.map.root();
    f.write_page("Task", "### Next Steps\n* One\n");
    let page = f.add_page_node(root, "Task");
    f.add_child(page, "One");
    let update = next_steps::compute(&next_steps::snapshot(&f.map, &f.doc_dir), chrono::Local::now().date_naive());
    let mut app = app_with(f.map.clone());
    app.doc.as_mut().unwrap().select(vec![page]);
    press(&mut app, Named::Enter);
    let generation = app.doc.as_ref().unwrap().generation();
    send(&mut app, MapMsg::NextStepsComputed(generation, Box::new(update)));
    send(&mut app, MapMsg::Escape);
    assert!(map(&app).child_texts(page).is_empty());
    assert_eq!(app.doc.as_ref().unwrap().selection(), &[page]);
}

#[test]
fn a_refresh_landing_while_a_new_node_is_named_is_kept() {
    let mut f = Fixture::new();
    let root = f.map.root();
    f.write_page("Task", "### Next Steps\n* One\n");
    let page = f.add_page_node(root, "Task");
    f.add_child(page, "One");
    let update = next_steps::compute(&next_steps::snapshot(&f.map, &f.doc_dir), chrono::Local::now().date_naive());
    let mut app = app_with(f.map.clone());
    press(&mut app, Named::Tab);
    let generation = app.doc.as_ref().unwrap().generation();
    send(&mut app, MapMsg::NextStepsComputed(generation, Box::new(update)));
    send(&mut app, MapMsg::Escape);
    assert!(map(&app).child_texts(page).is_empty());
    assert_eq!(root_texts(&app), vec!["config", "ToDo", "Task"]);
    // The refresh is no undo step, and no undo step brings the new node back.
    send(&mut app, MapMsg::Command(Command::Undo));
    assert!(map(&app).child_texts(page).is_empty());
    assert_eq!(root_texts(&app), vec!["config", "ToDo", "Task"]);
}

#[test]
fn a_new_page_that_fails_changes_nothing() {
    let mut f = Fixture::new();
    let root = f.map.root();
    f.add_child(root, "bad/name");
    let mut app = app_with(f.map.clone());
    let bad = map(&app).find_child_by_text(root, "bad/name").unwrap();
    app.doc.as_mut().unwrap().select(vec![bad]);
    for command in [Command::NewPage, Command::NewDirectory] {
        send(&mut app, MapMsg::Command(command));
    }
    let doc = app.doc.as_ref().unwrap();
    assert!(!doc.dirty() && !doc.edited_since_refresh());
    // No empty undo step either: Undo has nothing to take back.
    let before = map(&app).to_xml();
    send(&mut app, MapMsg::Command(Command::Undo));
    assert_eq!(map(&app).to_xml(), before);
    assert!(!app.doc.as_ref().unwrap().dirty());
}

#[test]
fn a_new_page_that_already_exists_links_the_node_as_a_change_to_undo() {
    let mut f = Fixture::new();
    let root = f.map.root();
    f.write_page("Existing", "# Existing\n");
    f.add_child(root, "Existing");
    let mut app = app_with(f.map.clone());
    let node = map(&app).find_child_by_text(root, "Existing").unwrap();
    let before = map(&app).to_xml();
    assert_eq!(map(&app).link_file(node), None);
    app.doc.as_mut().unwrap().select(vec![node]);
    send(&mut app, MapMsg::Command(Command::NewPage));
    // Linked, and the user is told so ...
    assert!(map(&app).link_file(node).is_some());
    assert!(matches!(app.dialogs.front(), Some(Dialog::Message(m)) if m == "page file already exists."));
    // ... as a change: the map is unsaved, and Undo takes the link back.
    assert!(app.doc.as_ref().unwrap().dirty());
    send(&mut app, MapMsg::Command(Command::Undo));
    assert_eq!(map(&app).to_xml(), before);
}

#[test]
fn undo_selects_what_was_selected_before_the_change() {
    let mut app = app_with(MindMap::new("root"));
    press(&mut app, Named::Tab);
    type_node_text(&mut app, "a");
    press(&mut app, Named::Enter);
    let a = app.doc.as_ref().unwrap().focus();
    press(&mut app, Named::Tab);
    type_node_text(&mut app, "b");
    press(&mut app, Named::Enter);
    send(&mut app, MapMsg::Command(Command::Undo));
    assert_eq!(app.doc.as_ref().unwrap().focus(), a);
}

#[test]
fn a_refresh_takes_plain_copies_off_and_keeps_the_selection() {
    let mut f = Fixture::new();
    let root = f.map.root();
    f.write_page("Task", "### Next Steps\n* step A\n* step B\n");
    let page = f.add_page_node(root, "Task");
    let a = f.add_child(page, "step A");
    f.add_child(page, "step B");
    f.map.add_icon(a, "button_ok");
    let mut app = app_with(f.map.clone());
    app.doc.as_mut().unwrap().select(vec![a]);
    let update = next_steps::compute(&next_steps::snapshot(map(&app), &f.doc_dir), chrono::Local::now().date_naive());
    let generation = app.doc.as_ref().unwrap().generation();
    send(&mut app, MapMsg::NextStepsComputed(generation, Box::new(update)));
    assert_eq!(map(&app).child_texts(page), vec!["step A"]);
    assert_eq!(app.doc.as_ref().unwrap().focus(), a);
}

#[test]
fn adding_to_todo_keeps_the_selection_and_tells_how_many() {
    let mut f = Fixture::new();
    let root = f.map.root();
    f.write_page("aa", "---\nstatus: open\n---\n");
    f.write_page("bb", "---\nstatus: open\n---\n");
    let (a, b) = (f.add_page_node(root, "aa"), f.add_page_node(root, "bb"));
    let mut app = app_with(f.map.clone());
    app.doc.as_mut().unwrap().select(vec![b, a]);
    press(&mut app, Named::F8);
    assert_eq!(map(&app).child_texts(f.todo), vec!["bb", "aa"]);
    assert_eq!(app.doc.as_ref().unwrap().selection(), &[b, a]);
    assert_eq!(app.status.text(), "added to ToDo: 2");
}

fn edited_app() -> App {
    let mut app = app_with(MindMap::new("root"));
    press(&mut app, Named::Tab);
    type_node_text(&mut app, "x");
    press(&mut app, Named::Enter);
    app
}

#[test]
fn closing_with_unsaved_changes_asks_and_cancel_keeps_them() {
    let mut app = edited_app();
    send(&mut app, MapMsg::CloseRequested);
    assert!(matches!(app.dialogs.front(), Some(Dialog::Unsaved(AfterUnsaved::Exit))));
    // Enter doesn't answer this question; Cancel and Esc keep the map.
    press(&mut app, Named::Enter);
    assert_eq!(app.dialogs.len(), 1);
    send(&mut app, MapMsg::DialogCancel);
    assert!(app.dialogs.is_empty());
    assert_eq!(root_texts(&app), vec!["x"]);
    assert!(app.doc.as_ref().unwrap().dirty());
    send(&mut app, MapMsg::CloseRequested);
    send(&mut app, MapMsg::Escape);
    assert!(app.dialogs.is_empty());
    assert_eq!(root_texts(&app), vec!["x"]);
}

#[test]
fn a_new_map_names_a_document_directory_relative_to_the_map() {
    let mut app = edited_app();
    send(&mut app, MapMsg::Command(Command::New));
    send(&mut app, MapMsg::DialogDiscard);
    let config = map(&app).find_child_by_text(map(&app).root(), "config").unwrap();
    let key = map(&app).find_child_by_text(config, "docDirPath").unwrap();
    assert_eq!(map(&app).child_texts(key), vec!["docs"]);
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn a_pkm_folder_moved_as_a_whole_keeps_working() {
    use crate::markdown::page::write_page;
    use crate::pkm::{self, DocType};
    let source = tempfile::tempdir().unwrap();
    let docs = source.path().join("docs");
    std::fs::create_dir(&docs).unwrap();
    let mut built = pkm::new_map("Map", "docs");
    // Links are relative to the map file once it has one.
    built.save(&source.path().join("Map.mm")).unwrap();
    let root = built.root();
    let plan = built.add_child(root, "Plan");
    built.set_link_file(plan, &pkm::page_file(&docs, "Plan"));
    built.add_child(root, "Fresh");
    write_page(&pkm::page_file(&docs, "Plan"), "### Next Steps\n* One\n").unwrap();
    built.save(&source.path().join("Map.mm")).unwrap();
    let saved = std::fs::read_to_string(source.path().join("Map.mm")).unwrap();
    assert!(saved.contains("LINK=\"docs/Plan.md\"") && !saved.contains(&*source.path().to_string_lossy()));

    // Move the folder: copy it elsewhere and drop the original.
    let moved = tempfile::tempdir().unwrap();
    copy_dir(source.path(), moved.path());
    drop(source);

    let mut app = App::new(remove_in_temp);
    let _ = app.start(Some(moved.path().join("Map.mm")), super::INITIAL_WINDOW);
    let doc_dir = pkm::load_doc_dir(map(&app)).unwrap();
    assert_eq!(doc_dir, crate::paths::normalize(&moved.path().join("docs")));
    let plan = map(&app).find_child_by_text(root, "Plan").unwrap();
    assert_eq!(pkm::doc_type(map(&app), plan, &doc_dir), Some(DocType::Page));

    // The Next Steps are read from the moved page.
    let update = next_steps::compute(&next_steps::snapshot(map(&app), &doc_dir), chrono::Local::now().date_naive());
    assert_eq!(update.pages[0].items[0].text, "One");
    let generation = app.doc.as_ref().unwrap().generation();
    send(&mut app, MapMsg::NextStepsComputed(generation, Box::new(update)));

    // New Page writes into the moved document directory and links relative to the map.
    let fresh = map(&app).find_child_by_text(root, "Fresh").unwrap();
    app.doc.as_mut().unwrap().select(vec![fresh]);
    send(&mut app, MapMsg::Command(Command::NewPage));
    assert!(moved.path().join("docs").join("Fresh.md").is_file());
    assert_eq!(map(&app).link(fresh), Some("docs/Fresh.md"));
}

#[test]
fn new_map_with_unsaved_changes_can_discard_them() {
    let mut app = edited_app();
    send(&mut app, MapMsg::Command(Command::New));
    assert!(matches!(app.dialogs.front(), Some(Dialog::Unsaved(AfterUnsaved::New))));
    send(&mut app, MapMsg::DialogDiscard);
    let doc = app.doc.as_ref().unwrap();
    assert!(!doc.dirty() && doc.map().path().is_none());
    assert_eq!(doc.map().text(doc.map().root()), "Map");
    assert_eq!(root_texts(&app), vec!["config", "ToDo"]);
}

#[test]
fn saving_a_new_map_from_the_unsaved_changes_question_goes_on_once_saved() {
    let mut app = edited_app();
    send(&mut app, MapMsg::Command(Command::New));
    // The map has no file yet: Save asks for one first.
    send(&mut app, MapMsg::DialogSave);
    assert!(app.dialogs.is_empty());
    assert_eq!(root_texts(&app), vec!["x"]);
    let dir = tempfile::tempdir().unwrap();
    send(&mut app, MapMsg::FileChosen(FileAction::SaveAs(Some(AfterUnsaved::New)), Some(dir.path().join("saved"))));
    let saved = MindMap::load(&dir.path().join("saved.mm")).unwrap();
    assert_eq!(saved.child_texts(saved.root()), vec!["x"]);
    // Then the new map.
    assert!(map(&app).path().is_none());
    assert_eq!(root_texts(&app), vec!["config", "ToDo"]);
}

#[test]
fn undo_after_save_as_saves_the_copy_and_preserves_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("Original.mm");
    let copy = dir.path().join("Copy.mm");
    let mut original_map = MindMap::new("root");
    original_map.save(&original).unwrap();
    let original_xml = std::fs::read_to_string(&original).unwrap();
    let mut app = app_with(original_map);

    press(&mut app, Named::Tab);
    type_node_text(&mut app, "child");
    press(&mut app, Named::Enter);
    let first_edit = map(&app).to_xml();
    press(&mut app, Named::F7);
    let second_edit = map(&app).to_xml();
    assert_ne!(first_edit, second_edit);
    send(&mut app, MapMsg::FileChosen(FileAction::SaveAs(None), Some(copy.clone())));
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), second_edit);

    send(&mut app, MapMsg::Command(Command::Undo));
    send(&mut app, MapMsg::Command(Command::Save));

    assert_eq!(std::fs::read_to_string(&original).unwrap(), original_xml);
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), first_edit);
    assert_eq!(map(&app).path(), Some(copy.as_path()));
}

#[test]
fn redo_after_the_first_save_uses_the_chosen_file() {
    let mut app = edited_app();
    let edited_xml = map(&app).to_xml();
    send(&mut app, MapMsg::Command(Command::Undo));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Plan.mm");
    send(&mut app, MapMsg::FileChosen(FileAction::SaveAs(None), Some(path.clone())));
    assert_ne!(std::fs::read_to_string(&path).unwrap(), edited_xml);

    send(&mut app, MapMsg::Command(Command::Redo));
    send(&mut app, MapMsg::Command(Command::Save));

    assert_eq!(std::fs::read_to_string(&path).unwrap(), edited_xml);
    assert_eq!(map(&app).path(), Some(path.as_path()));
}

/// A Markdown file `Notes.md` in a temporary directory.
fn markdown_file() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let notes = dir.path().join("Notes.md");
    std::fs::write(&notes, "# Notes\n").unwrap();
    (dir, notes)
}

#[test]
fn a_markdown_file_chosen_in_file_open_opens_in_an_editor_and_keeps_the_map() {
    let mut app = edited_app();
    let (_dir, notes) = markdown_file();
    send(&mut app, MapMsg::Command(Command::Open));
    assert!(matches!(app.dialogs.front(), Some(Dialog::Unsaved(AfterUnsaved::Open))));
    send(&mut app, MapMsg::DialogDiscard);
    send(&mut app, MapMsg::FileChosen(FileAction::Open, Some(notes.clone())));
    assert!(app.dialogs.is_empty(), "{:?}", app.dialogs);
    assert_eq!(app.editors.len(), 1);
    assert!(app.editors.values().any(|e| e.page.path() == notes));
    // The map is still there, with its unsaved changes.
    assert!(app.doc.as_ref().unwrap().dirty());
    assert_eq!(root_texts(&app), vec!["x"]);
}

#[test]
fn a_markdown_file_chosen_in_file_open_uses_the_built_in_editor_even_when_it_is_turned_off() {
    let mut app = app_with(MindMap::new("root"));
    let (_dir, notes) = markdown_file();
    send(&mut app, MapMsg::Command(Command::ToggleBuiltinEditor));
    send(&mut app, MapMsg::FileChosen(FileAction::Open, Some(notes.clone())));
    assert!(app.editors.values().any(|e| e.page.path() == notes));
}

#[test]
fn started_with_a_markdown_file_only_its_editor_window_opens() {
    let (_dir, notes) = markdown_file();
    let mut app = App::new(remove_in_temp);
    let _ = app.start(Some(notes.clone()), super::INITIAL_WINDOW);
    assert!(app.editors_only, "no map window");
    assert!(app.doc.is_none());
    assert_eq!(app.editors.len(), 1);
    assert!(app.editors.values().any(|e| e.page.path() == notes));
    assert!(app.dialogs.is_empty());
}

#[test]
fn started_with_a_markdown_file_it_uses_the_built_in_editor_even_when_it_is_turned_off() {
    let (_dir, notes) = markdown_file();
    let mut app = App::new(remove_in_temp);
    app.editor_prefs.builtin = false;
    let _ = app.start(Some(notes.clone()), super::INITIAL_WINDOW);
    assert!(app.editors_only);
    assert!(app.editors.values().any(|e| e.page.path() == notes));
}

#[test]
fn opening_a_task_page_makes_its_journal_ready_for_today() {
    let dir = tempfile::tempdir().unwrap();
    let (task, plain) = (dir.path().join("Task.md"), dir.path().join("Plain.md"));
    let page = "\u{feff}---\r\nstatus: open\r\n---\r\n\r\n## Journal\r\n\r\n### 20/01/02\r\n\r\n* \r\n\r\n### 20/01/01\r\n\r\n* did it\r\n";
    std::fs::write(&task, page).unwrap();
    std::fs::write(&plain, "## Journal\n\n### 20/01/02\n\n* \n").unwrap();
    let mut app = App::new(remove_in_temp);
    let _ = app.start(Some(task.clone()), super::INITIAL_WINDOW);
    let today = chrono::Local::now().format("%y/%m/%d");
    let expected = format!(
        "\u{feff}---\r\nstatus: open\r\n---\r\n\r\n## Journal\r\n\r\n### {today}\r\n\r\n* \r\n\r\n### 20/01/01\r\n\r\n* did it\r\n"
    );
    assert_eq!(std::fs::read_to_string(&task).unwrap(), expected);
    let editor = app.editors.values().find(|e| e.page.path() == task).unwrap();
    assert!(editor.page.text().contains(&format!("### {today}")) && !editor.page.text().contains("20/01/02"));
    assert!(!editor.page.is_dirty(), "opening is no unsaved change");
    // A page that is no task page is only opened.
    let _ = app.open_in_editor(&plain);
    assert_eq!(std::fs::read_to_string(&plain).unwrap(), "## Journal\n\n### 20/01/02\n\n* \n");
}

#[test]
fn started_with_a_markdown_file_that_cannot_be_opened_it_starts_as_usual_and_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(remove_in_temp);
    let _ = app.start(Some(dir.path().join("Gone.md")), super::INITIAL_WINDOW);
    assert!(!app.editors_only, "the map window opens");
    assert!(app.editors.is_empty());
    assert!(
        matches!(app.dialogs.front(), Some(Dialog::Message(m)) if m.starts_with("failed to open") && m.contains("Gone.md")),
        "{:?}",
        app.dialogs
    );
}

#[test]
fn started_with_a_map_file_it_shows_the_map() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.mm");
    MindMap::new("root").save(&path).unwrap();
    let mut app = App::new(remove_in_temp);
    let _ = app.start(Some(path.clone()), super::INITIAL_WINDOW);
    assert!(!app.editors_only);
    assert!(app.editors.is_empty());
    assert_eq!(map(&app).path(), Some(path.as_path()));
}

#[test]
fn cancelling_save_as_from_the_unsaved_changes_question_keeps_the_changes() {
    let mut app = edited_app();
    send(&mut app, MapMsg::CloseRequested);
    send(&mut app, MapMsg::DialogSave);
    send(&mut app, MapMsg::FileChosen(FileAction::SaveAs(Some(AfterUnsaved::Exit)), None));
    assert!(app.doc.as_ref().unwrap().dirty());
    assert_eq!(root_texts(&app), vec!["x"]);
}

#[test]
fn the_filter_dialog_sets_the_filter_and_cancel_keeps_it() {
    let mut app = app_with(MindMap::new("root"));
    assert_eq!(*app.doc.as_ref().unwrap().filter(), Filter::HideArchive);
    press(&mut app, Named::F5);
    send(&mut app, MapMsg::DialogInput("t".into()));
    send(&mut app, MapMsg::DialogOk);
    assert_eq!(*app.doc.as_ref().unwrap().filter(), Filter::ToDo);
    press(&mut app, Named::F5);
    send(&mut app, MapMsg::Escape);
    assert_eq!(*app.doc.as_ref().unwrap().filter(), Filter::ToDo);
    assert!(app.dialogs.is_empty());
}

#[test]
fn typing_in_the_search_box_reaches_the_map_only_through_function_keys() {
    let mut app = app_with(MindMap::new("root"));
    app.search.open = true;
    app.search.focus = super::search_panel::PanelFocus::Input;
    let before = map(&app).to_xml();
    for key in [Named::Tab, Named::Enter, Named::Delete, Named::Space] {
        press(&mut app, key);
    }
    assert!(app.dialogs.is_empty());
    assert_eq!(map(&app).to_xml(), before);
    press(&mut app, Named::F7);
    let root = map(&app).root();
    assert!(map(&app).has_icon(root, crate::mindmap::ICON_CHECKMARK));
}

fn press_char(app: &mut App, c: &str, modifiers: Modifiers) {
    send(app, MapMsg::Key(key_event(Key::Character(c.into()), modifiers)));
}

#[test]
fn ctrl_shift_f_asks_for_a_filter_like_f5() {
    let mut app = app_with(MindMap::new("root"));
    press_char(&mut app, "f", Modifiers::CTRL | Modifiers::SHIFT);
    send(&mut app, MapMsg::DialogInput("t".into()));
    send(&mut app, MapMsg::DialogOk);
    assert_eq!(*app.doc.as_ref().unwrap().filter(), Filter::ToDo);
}

#[test]
fn in_the_search_box_ctrl_f_reaches_the_map_but_other_ctrl_keys_do_not() {
    let mut app = app_with(MindMap::new("root"));
    app.search.open = true;
    app.search.focus = super::search_panel::PanelFocus::Input;
    press_char(&mut app, "n", Modifiers::CTRL);
    press_char(&mut app, "o", Modifiers::CTRL);
    assert!(app.dialogs.is_empty());
    // The map has no document directory, so the search command reports it.
    press_char(&mut app, "f", Modifiers::CTRL);
    assert!(!app.dialogs.is_empty());
}

#[test]
fn folding_by_click_is_one_undo_step() {
    let mut m = MindMap::new("root");
    let root = m.root();
    let a = m.add_child(root, "a");
    m.add_child(a, "a1");
    let mut app = app_with(m);
    send(&mut app, MapMsg::FoldClicked(a));
    assert!(map(&app).is_folded(a));
    assert!(!app.doc.as_ref().unwrap().layout().contains(map(&app).children(a)[0]));
    send(&mut app, MapMsg::Command(Command::Undo));
    assert!(!map(&app).is_folded(a));
}

#[test]
fn up_and_down_cross_to_cousins() {
    let mut m = MindMap::new("root");
    let root = m.root();
    let a = m.add_child(root, "a");
    let a1 = m.add_child(a, "a1");
    let a2 = m.add_child(a, "a2");
    let b = m.add_child(root, "b");
    let b1 = m.add_child(b, "b1");
    let mut app = app_with(m);
    app.doc.as_mut().unwrap().select(vec![a2]);
    press(&mut app, Named::ArrowDown);
    assert_eq!(app.doc.as_ref().unwrap().focus(), b1);
    press(&mut app, Named::ArrowDown);
    assert_eq!(app.doc.as_ref().unwrap().focus(), b1);
    press(&mut app, Named::ArrowUp);
    assert_eq!(app.doc.as_ref().unwrap().focus(), a2);
    press(&mut app, Named::ArrowUp);
    assert_eq!(app.doc.as_ref().unwrap().focus(), a1);
    press(&mut app, Named::ArrowUp);
    assert_eq!(app.doc.as_ref().unwrap().focus(), a1);
}

fn click(app: &mut App, id: crate::mindmap::NodeId, modifiers: Modifiers) {
    send(app, MapMsg::Key(iced::keyboard::Event::ModifiersChanged(modifiers)));
    send(app, MapMsg::NodeClicked(id));
    send(app, MapMsg::NodeDragEnd);
    send(app, MapMsg::Key(iced::keyboard::Event::ModifiersChanged(Modifiers::empty())));
}

fn selected(app: &App) -> (Vec<crate::mindmap::NodeId>, crate::mindmap::NodeId) {
    let doc = app.doc.as_ref().unwrap();
    (doc.selection().to_vec(), doc.focus())
}

#[test]
fn shift_click_selects_the_siblings_between_without_their_descendants() {
    let mut m = MindMap::new("root");
    let root = m.root();
    let a = m.add_child(root, "a");
    let b = m.add_child(root, "b");
    m.add_child(b, "b1");
    let c = m.add_child(root, "c");
    let d = m.add_child(root, "d");
    let mut app = app_with(m);
    click(&mut app, a, Modifiers::empty());
    click(&mut app, d, Modifiers::SHIFT);
    assert_eq!(selected(&app), (vec![a, b, c, d], d));
    // Backwards: the clicked node is the focused one.
    click(&mut app, d, Modifiers::empty());
    click(&mut app, b, Modifiers::SHIFT);
    assert_eq!(selected(&app), (vec![d, c, b], b));
}

#[test]
fn shift_click_under_another_parent_selects_the_shown_nodes_between() {
    let mut m = MindMap::new("root");
    let root = m.root();
    let p = m.add_child(root, "p");
    let a = m.add_child(p, "a");
    let b = m.add_child(p, "b");
    let q = m.add_child(root, "q");
    let folded = m.add_child(q, "folded");
    m.add_child(folded, "hidden");
    m.set_folded(folded, true);
    let c = m.add_child(q, "c");
    let mut app = app_with(m);
    click(&mut app, a, Modifiers::empty());
    click(&mut app, c, Modifiers::SHIFT);
    assert_eq!(selected(&app), (vec![a, b, q, folded, c], c));
    // From the root, everything shown above the clicked node.
    click(&mut app, root, Modifiers::empty());
    click(&mut app, b, Modifiers::SHIFT);
    assert_eq!(selected(&app), (vec![root, p, a, b], b));
}

#[test]
fn consecutive_shift_clicks_keep_the_anchor() {
    let mut m = MindMap::new("root");
    let root = m.root();
    let a = m.add_child(root, "a");
    let b = m.add_child(root, "b");
    let c = m.add_child(root, "c");
    let d = m.add_child(root, "d");
    let mut app = app_with(m);
    click(&mut app, b, Modifiers::empty());
    click(&mut app, d, Modifiers::SHIFT);
    click(&mut app, a, Modifiers::SHIFT);
    assert_eq!(selected(&app), (vec![b, a], a));
    click(&mut app, c, Modifiers::SHIFT);
    assert_eq!(selected(&app), (vec![b, c], c));
    // Another change of the selection makes the focused node the anchor.
    click(&mut app, a, Modifiers::CTRL);
    assert_eq!(selected(&app), (vec![b, c, a], a));
    click(&mut app, d, Modifiers::SHIFT);
    assert_eq!(selected(&app), (vec![a, b, c, d], d));
    // A click within the selection, released without a drag, selects just the node.
    click(&mut app, c, Modifiers::empty());
    assert_eq!(selected(&app), (vec![c], c));
    click(&mut app, a, Modifiers::SHIFT);
    assert_eq!(selected(&app), (vec![c, b, a], a));
}

#[test]
fn a_map_opens_as_it_was_last_shown() {
    let mut f = Fixture::new();
    let root = f.map.root();
    let a = f.add_child(root, "a");
    let b = f.add_child(a, "b");
    let c = f.add_child(root, "c");
    let mut app = app_with(f.map.clone());
    send(&mut app, MapMsg::Command(Command::ZoomIn));
    send(&mut app, MapMsg::Command(Command::ZoomIn));
    app.doc.as_mut().unwrap().select(vec![c, b]);
    app.viewport.set_scroll(iced::Vector::new(30.0, 40.0));
    let (path, view) = app.current_view().unwrap();
    assert_eq!(path, f.dir.path().join("map.mm"));
    assert_eq!(view.zoom, 1.25);

    let mut reopened = App::new(remove_in_temp);
    let _ = reopened.set_doc(f.map.clone(), Some(view.clone()));
    let doc = reopened.doc.as_ref().unwrap();
    assert_eq!((doc.selection().to_vec(), doc.focus()), (vec![c, b], b));
    assert_eq!(reopened.viewport.zoom(), 1.25);
    assert_eq!(reopened.viewport.scroll(), iced::Vector::new(30.0, 40.0));

    // A node gone since leaves the root selected; a folded one, its shown ancestor.
    let mut gone = f.map.clone();
    gone.delete(b);
    gone.delete(c);
    let mut reopened = App::new(remove_in_temp);
    let _ = reopened.set_doc(gone, Some(view.clone()));
    assert_eq!(reopened.doc.as_ref().unwrap().focus(), root);
    let mut folded = f.map.clone();
    folded.set_folded(a, true);
    let mut reopened = App::new(remove_in_temp);
    let _ = reopened.set_doc(folded, Some(view));
    assert_eq!(reopened.doc.as_ref().unwrap().focus(), a);
}

#[test]
fn an_untitled_map_has_no_view_to_remember() {
    let app = app_with(MindMap::new("root"));
    assert!(app.current_view().is_none());
}

#[test]
fn the_window_is_restored_as_it_was_before_maximizing_or_minimizing() {
    use iced::{Point, Size};
    let mut app = app_with(MindMap::new("root"));
    send(&mut app, MapMsg::WindowResized(Size::new(900.0, 600.0)));
    send(&mut app, MapMsg::WindowMoved(Point::new(50.0, 60.0)));
    send(&mut app, MapMsg::WindowState { maximized: false, minimized: false });
    let normal = app.window;
    assert_eq!(
        (normal.size, normal.position, normal.maximized),
        (Size::new(900.0, 600.0), Some(Point::new(50.0, 60.0)), false)
    );

    // Maximized: only that is noted.
    send(&mut app, MapMsg::WindowResized(Size::new(1920.0, 1040.0)));
    send(&mut app, MapMsg::WindowMoved(Point::new(-8.0, -8.0)));
    send(&mut app, MapMsg::WindowState { maximized: true, minimized: false });
    assert_eq!(app.window, settings::WindowGeometry { maximized: true, ..normal });

    // Minimized: nothing changes.
    send(&mut app, MapMsg::WindowResized(Size::new(0.0, 0.0)));
    send(&mut app, MapMsg::WindowMoved(Point::new(-32000.0, -32000.0)));
    send(&mut app, MapMsg::WindowState { maximized: false, minimized: true });
    assert_eq!(app.window, settings::WindowGeometry { maximized: true, ..normal });
}

#[test]
fn only_edits_call_for_the_periodic_refresh() {
    let mut app = app_with(MindMap::new("root"));
    let edited = |app: &App| app.doc.as_ref().unwrap().edited_since_refresh();
    send(&mut app, MapMsg::Command(Command::ZoomIn));
    press(&mut app, Named::F5);
    send(&mut app, MapMsg::DialogOk);
    press(&mut app, Named::F2);
    send(&mut app, MapMsg::Escape);
    assert!(!edited(&app));
    press(&mut app, Named::F7);
    assert!(edited(&app));
}

fn press_ctrl(app: &mut App, key: Named) {
    send(app, MapMsg::Key(key_event(Key::Named(key), Modifiers::CTRL)));
}

#[test]
fn moving_a_node_among_its_siblings_scrolls_only_to_keep_it_in_view() {
    let mut m = MindMap::new("root");
    let root = m.root();
    let kids: Vec<_> = (0..40).map(|i| m.add_child(root, &format!("node {i}"))).collect();
    let mut app = app_with(m);
    let seen = |scroll: iced::Vector| Visible { top: scroll.y, height: 400.0, left: scroll.x, width: 800.0 };
    app.viewport.follow(seen(iced::Vector::ZERO));
    let rect = |app: &App, n| app.doc.as_ref().unwrap().layout().get(n).unwrap().rect;

    // Well inside the view: the map stays where it is and the node moves.
    let n = kids[20];
    app.doc.as_mut().unwrap().select(vec![n]);
    let start = iced::Vector::new(0.0, rect(&app, n).center_y() - 200.0);
    app.viewport.follow(seen(start));
    let before = rect(&app, n);
    press_ctrl(&mut app, Named::ArrowDown);
    assert_eq!(map(&app).index_in_parent(n), Some(21));
    assert_eq!(app.viewport.scroll(), start);
    assert!(rect(&app, n).y > before.y);
    press_ctrl(&mut app, Named::ArrowUp);
    press_ctrl(&mut app, Named::ArrowUp);
    assert_eq!(map(&app).index_in_parent(n), Some(19));
    assert_eq!(app.viewport.scroll(), start);

    // At the bottom edge: scrolled just enough to keep the node in view.
    let bottom = rect(&app, n).y + rect(&app, n).height;
    app.viewport.follow(seen(iced::Vector::new(0.0, bottom - 400.0 + 24.0)));
    press_ctrl(&mut app, Named::ArrowDown);
    let r = rect(&app, n);
    assert!(r.y + r.height > bottom);
    assert_eq!(app.viewport.scroll(), iced::Vector::new(0.0, r.y + r.height + 24.0 - 400.0));
}

#[test]
fn ctrl_right_makes_the_node_the_last_child_of_the_node_above() {
    let mut m = MindMap::new("root");
    let root = m.root();
    let (a, b, c) = (m.add_child(root, "a"), m.add_child(root, "b"), m.add_child(root, "c"));
    m.add_child(a, "a1");
    m.set_folded(a, true);
    let mut app = app_with(m);

    // The first child has no node above, and neither has the root: nothing happens.
    app.doc.as_mut().unwrap().select(vec![a]);
    press_ctrl(&mut app, Named::ArrowRight);
    app.doc.as_mut().unwrap().select(vec![root]);
    press_ctrl(&mut app, Named::ArrowRight);
    assert_eq!(root_texts(&app), vec!["a", "b", "c"]);
    assert!(!app.doc.as_ref().unwrap().dirty());

    // b goes under a (after a1), which is unfolded; the selection stays on b.
    app.doc.as_mut().unwrap().select(vec![b]);
    press_ctrl(&mut app, Named::ArrowRight);
    assert_eq!(root_texts(&app), vec!["a", "c"]);
    assert_eq!(map(&app).child_texts(a), vec!["a1", "b"]);
    assert_eq!(map(&app).parent(b), Some(a));
    assert!(!map(&app).is_folded(a));
    assert_eq!(app.doc.as_ref().unwrap().focus(), b);

    // c goes under a as well; Ctrl+Z takes back one move at a time.
    app.doc.as_mut().unwrap().select(vec![c]);
    press_ctrl(&mut app, Named::ArrowRight);
    assert_eq!(map(&app).child_texts(a), vec!["a1", "b", "c"]);
    send(&mut app, MapMsg::Command(Command::Undo));
    assert_eq!(root_texts(&app), vec!["a", "c"]);
    send(&mut app, MapMsg::Command(Command::Undo));
    assert_eq!(root_texts(&app), vec!["a", "b", "c"]);
    assert_eq!(map(&app).child_texts(a), vec!["a1"]);
    assert!(map(&app).is_folded(a));
}

#[test]
fn ctrl_left_makes_the_node_the_next_sibling_of_its_parent() {
    let mut m = MindMap::new("root");
    let root = m.root();
    let a = m.add_child(root, "a");
    m.add_child(root, "c");
    m.add_child(a, "a1");
    let a2 = m.add_child(a, "a2");
    m.add_child(a, "a3");
    m.add_child(a2, "a21");
    let mut app = app_with(m);

    // The root and a child of the root have no grandparent: nothing happens.
    for n in [root, a] {
        app.doc.as_mut().unwrap().select(vec![n]);
        press_ctrl(&mut app, Named::ArrowLeft);
    }
    assert_eq!(root_texts(&app), vec!["a", "c"]);
    assert!(!app.doc.as_ref().unwrap().dirty());

    // a2 goes right after a, with its subtree; the selection stays on it.
    app.doc.as_mut().unwrap().select(vec![a2]);
    press_ctrl(&mut app, Named::ArrowLeft);
    assert_eq!(root_texts(&app), vec!["a", "a2", "c"]);
    assert_eq!(map(&app).child_texts(a), vec!["a1", "a3"]);
    assert_eq!(map(&app).child_texts(a2), vec!["a21"]);
    assert_eq!(app.doc.as_ref().unwrap().focus(), a2);

    // Ctrl+Z takes it back to its place.
    send(&mut app, MapMsg::Command(Command::Undo));
    assert_eq!(root_texts(&app), vec!["a", "c"]);
    assert_eq!(map(&app).child_texts(a), vec!["a1", "a2", "a3"]);
}

#[test]
fn delete_and_f11_ask_first_and_ctrl_skips_the_question() {
    for key in [Named::Delete, Named::F11] {
        let mut m = MindMap::new("root");
        let root = m.root();
        let (a, b, c) = (m.add_child(root, "a"), m.add_child(root, "b"), m.add_child(root, "c"));
        let mut app = app_with(m);
        app.doc.as_mut().unwrap().select(vec![b]);
        press(&mut app, key);
        // Asked, nothing deleted yet; No (Cancel) keeps the node.
        assert!(
            matches!(app.dialogs.front(), Some(Dialog::Confirm { text, .. }) if text == "Are you sure to delete node \"b\"?")
        );
        assert_eq!(root_texts(&app), vec!["a", "b", "c"]);
        send(&mut app, MapMsg::DialogCancel);
        assert_eq!(root_texts(&app), vec!["a", "b", "c"]);
        // Yes deletes it and selects the next sibling; Undo brings it back.
        press(&mut app, key);
        send(&mut app, MapMsg::DialogOk);
        assert_eq!(root_texts(&app), vec!["a", "c"]);
        assert_eq!(app.doc.as_ref().unwrap().focus(), c);
        send(&mut app, MapMsg::Command(Command::Undo));
        assert_eq!(root_texts(&app), vec!["a", "b", "c"]);
        // Ctrl: no question.
        app.doc.as_mut().unwrap().select(vec![a, b]);
        press_ctrl(&mut app, key);
        assert!(app.dialogs.is_empty());
        assert_eq!(root_texts(&app), vec!["c"]);
        assert_eq!(app.doc.as_ref().unwrap().focus(), c);
        // The root is never deleted, and nothing is asked for it.
        app.doc.as_mut().unwrap().select(vec![root]);
        press(&mut app, key);
        press_ctrl(&mut app, key);
        assert!(app.dialogs.is_empty());
        assert_eq!(root_texts(&app), vec!["c"]);
    }
}

#[test]
fn deleting_a_page_removes_its_files_with_the_remover_of_the_application() {
    let mut f = Fixture::new();
    let root = f.map.root();
    let page = f.write_page("Plan", "x\n");
    let node = f.add_page_node(root, "Plan");
    // A remover that fails: the page and its node stay, and the user is told.
    let mut app = App::new(|_| Err("in use".into()));
    let _ = app.set_doc(f.map.clone(), None);
    app.doc.as_mut().unwrap().select(vec![node]);
    press_ctrl(&mut app, Named::F11);
    assert!(page.exists());
    assert!(map(&app).exists(node));
    assert!(matches!(app.dialogs.front(), Some(Dialog::Message(m)) if m == "failed to delete page: Plan"));
    // The remover of the tests removes it in the temporary directory.
    send(&mut app, MapMsg::DialogOk);
    app.remover = remove_in_temp;
    press_ctrl(&mut app, Named::F11);
    assert!(!page.exists());
    assert!(!map(&app).exists(node));
}

#[test]
fn a_failed_index_update_is_logged_and_the_status_bar_leaves_out_its_details() {
    let dir = tempfile::tempdir().unwrap();
    crate::error_log::redirect(dir.path());
    let mut app = app_with(MindMap::new("root"));
    send(&mut app, MapMsg::IndexUpdated(Err("disk full at D:\\docs\\.search-index".into())));
    assert_eq!(app.status.text(), "search index update failed (see error log)");
    let log = std::fs::read_to_string(dir.path().join(crate::error_log::FILE_NAME)).unwrap();
    assert!(log.contains("search index update failed: disk full at D:\\docs\\.search-index"), "{log}");
}

#[test]
fn a_successful_index_update_logs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    crate::error_log::redirect(dir.path());
    let mut app = app_with(MindMap::new("root"));
    send(&mut app, MapMsg::IndexUpdated(Ok(())));
    assert_eq!(app.status.text(), "");
    assert!(!dir.path().join(crate::error_log::FILE_NAME).exists());
}

/// A map with the root's children `a`, `b` and `c`, `a` and `b` selected.
fn app_with_two_selected() -> (App, [crate::mindmap::NodeId; 3]) {
    let mut m = MindMap::new("root");
    let root = m.root();
    let nodes = [m.add_child(root, "a"), m.add_child(root, "b"), m.add_child(root, "c")];
    let mut app = app_with(m);
    app.doc.as_mut().unwrap().select(vec![nodes[0], nodes[1]]);
    (app, nodes)
}

fn selection(app: &App) -> Vec<crate::mindmap::NodeId> {
    let mut s = app.doc.as_ref().unwrap().selection().to_vec();
    s.sort();
    s
}

#[test]
fn a_right_click_on_an_unselected_node_selects_only_it() {
    let (mut app, [_, _, c]) = app_with_two_selected();
    send(&mut app, MapMsg::RightPressedAt(iced::Point::new(120.0, 80.0)));
    send(&mut app, MapMsg::NodeRightClicked(c));
    assert_eq!(selection(&app), vec![c]);
    assert_eq!(
        app.context_menu,
        Some(super::MapContextMenu { at: iced::Point::new(120.0, 80.0), of: super::MenuOf::Node })
    );
    // Its command acts on the node.
    send(&mut app, MapMsg::Command(Command::NewChild));
    assert_eq!(app.context_menu, None);
    assert!(app.node_edit.is_some());
    type_node_text(&mut app, "child");
    send(&mut app, MapMsg::NodeEditConfirm);
    assert_eq!(map(&app).child_texts(c), vec!["child"]);
}

#[test]
fn a_right_click_on_a_selected_node_keeps_the_selection() {
    let (mut app, [a, b, _]) = app_with_two_selected();
    send(&mut app, MapMsg::NodeRightClicked(b));
    assert_eq!(selection(&app), vec![a, b]);
    assert_eq!(app.doc.as_ref().unwrap().focus(), b, "the right-clicked node is the focused one");
    send(&mut app, MapMsg::Command(Command::Cut));
    assert_eq!(root_texts(&app), vec!["c"], "both selected nodes are cut");
}

#[test]
fn a_right_click_on_empty_space_keeps_the_selection_and_esc_closes_the_menu() {
    let (mut app, [a, b, _]) = app_with_two_selected();
    send(&mut app, MapMsg::Menu(Some(0)));
    send(&mut app, MapMsg::RightPressedAt(iced::Point::new(300.0, 200.0)));
    send(&mut app, MapMsg::MapRightClicked);
    assert_eq!(app.menu, None, "the menu bar's menu closes");
    assert_eq!(
        app.context_menu,
        Some(super::MapContextMenu { at: iced::Point::new(300.0, 200.0), of: super::MenuOf::Map })
    );
    assert_eq!(selection(&app), vec![a, b]);
    // Keys do nothing while it is open; Esc only closes it.
    press(&mut app, Named::Delete);
    assert_eq!(root_texts(&app), vec!["a", "b", "c"]);
    send(&mut app, MapMsg::Escape);
    assert_eq!(app.context_menu, None);
    assert_eq!(selection(&app), vec![a, b]);
    // A press beside it closes it too.
    send(&mut app, MapMsg::MapRightClicked);
    send(&mut app, MapMsg::CloseContextMenu);
    assert_eq!(app.context_menu, None);
}

#[test]
fn context_menu_items_are_commands_of_the_menu_bar() {
    use super::view::{MAP_MENU, MENUS, NODE_MENU};
    for cmd in NODE_MENU.iter().chain(MAP_MENU).flatten() {
        assert!(super::ui::entry_of(MENUS, *cmd).is_some(), "{cmd:?} is not in the menu bar");
    }
}

#[test]
fn help_shows_the_running_version_without_an_open_map() {
    let mut app = App::new(remove_in_temp);
    let (menu, (_, entries)) = super::view::MENUS.iter().enumerate().find(|(_, (label, _))| *label == "Help").unwrap();
    let &(_, _, command) = entries.iter().find(|(label, _, _)| *label == "About Mind PKM...").unwrap();

    send(&mut app, MapMsg::Menu(Some(menu)));
    send(&mut app, MapMsg::Command(command));
    assert_eq!(app.menu, None);
    assert!(matches!(
        app.dialogs.front(),
        Some(Dialog::Message(text)) if text == concat!("Mind PKM\nVersion ", env!("CARGO_PKG_VERSION"))
    ));

    send(&mut app, MapMsg::DialogOk);
    assert!(app.dialogs.is_empty());
    assert!(app.doc.is_none());
}

// --- Editing a node's text in the node ---

fn app_with_child(text: &str) -> (App, crate::mindmap::NodeId) {
    let mut m = MindMap::new("root");
    let root = m.root();
    let a = m.add_child(root, text);
    let mut app = app_with(m);
    app.doc.as_mut().unwrap().select(vec![a]);
    (app, a)
}

fn ctrl_e(app: &mut App) {
    press_char(app, "e", Modifiers::CTRL);
}

#[test]
fn ctrl_e_edits_the_text_in_the_node_and_enter_confirms_as_one_undo_step() {
    let (mut app, a) = app_with_child("a");
    ctrl_e(&mut app);
    assert!(app.dialogs.is_empty());
    assert_eq!(app.node_edit.as_ref().unwrap().id(), a);
    type_node_text(&mut app, "b");
    // Nothing changed in the map before the text is confirmed.
    assert_eq!(map(&app).text(a), "a");
    assert!(!app.doc.as_ref().unwrap().dirty());
    press(&mut app, Named::Enter);
    assert!(app.node_edit.is_none());
    assert_eq!(map(&app).text(a), "b");
    send(&mut app, MapMsg::Command(Command::Undo));
    assert_eq!(map(&app).text(a), "a");
}

#[test]
fn escape_cancels_an_edit() {
    let (mut app, a) = app_with_child("a");
    ctrl_e(&mut app);
    type_node_text(&mut app, "b");
    send(&mut app, MapMsg::Escape);
    assert!(app.node_edit.is_none());
    assert_eq!(map(&app).text(a), "a");
    assert!(!app.doc.as_ref().unwrap().dirty());
}

#[test]
fn f2_and_a_double_click_edit_a_plain_node_in_place_but_a_page_node_asks_for_a_name() {
    let (mut app, a) = app_with_child("a");
    press(&mut app, Named::F2);
    assert_eq!(app.node_edit.as_ref().map(|e| e.id()), Some(a));
    send(&mut app, MapMsg::Escape);
    send(&mut app, MapMsg::NodeDoubleClicked(a));
    assert_eq!(app.node_edit.as_ref().map(|e| e.id()), Some(a));
    send(&mut app, MapMsg::Escape);

    let mut f = Fixture::new();
    let root = f.map.root();
    f.write_page("Plan", "x\n");
    let page = f.add_page_node(root, "Plan");
    let mut app = app_with(f.map.clone());
    send(&mut app, MapMsg::NodeDoubleClicked(page));
    assert!(app.node_edit.is_none());
    assert!(matches!(app.dialogs.front(), Some(Dialog::Input { .. })));
}

#[test]
fn the_text_box_holds_the_text_selected() {
    let (mut app, _) = app_with_child("old");
    ctrl_e(&mut app);
    assert_eq!(app.node_edit.as_ref().unwrap().content().selection().as_deref(), Some("old"));
}

#[test]
fn keys_of_the_map_do_not_act_while_a_text_is_edited() {
    let (mut app, a) = app_with_child("a");
    ctrl_e(&mut app);
    let before = map(&app).to_xml();
    for key in [Named::Tab, Named::Delete, Named::Space, Named::F7, Named::F11, Named::ArrowLeft] {
        press(&mut app, key);
    }
    press_char(&mut app, "z", Modifiers::CTRL);
    assert!(app.node_edit.is_some() && app.dialogs.is_empty());
    assert_eq!(app.doc.as_ref().unwrap().focus(), a);
    assert_eq!(map(&app).to_xml(), before);
}

#[test]
fn clicking_elsewhere_confirms_the_text() {
    let mut m = MindMap::new("root");
    let root = m.root();
    let a = m.add_child(root, "a");
    let b = m.add_child(root, "b");
    let mut app = app_with(m);
    app.doc.as_mut().unwrap().select(vec![a]);
    ctrl_e(&mut app);
    type_node_text(&mut app, "a2");
    // Ctrl is released again.
    send(&mut app, MapMsg::Key(iced::keyboard::Event::ModifiersChanged(Modifiers::empty())));
    send(&mut app, MapMsg::NodeClicked(b));
    assert!(app.node_edit.is_none());
    assert_eq!(map(&app).text(a), "a2");
    assert_eq!(app.doc.as_ref().unwrap().selection(), &[b]);
    // Empty map space too.
    ctrl_e(&mut app);
    type_node_text(&mut app, "b2");
    send(&mut app, MapMsg::PanStart);
    assert_eq!(map(&app).text(b), "b2");
}

#[test]
fn a_menu_command_confirms_the_text_first() {
    let (mut app, a) = app_with_child("a");
    ctrl_e(&mut app);
    type_node_text(&mut app, "b");
    send(&mut app, MapMsg::Command(Command::Undo));
    // The text was confirmed, then Undo took it back.
    assert!(app.node_edit.is_none());
    assert_eq!(map(&app).text(a), "a");
}

#[test]
fn an_emptied_text_leaves_a_node_as_it_was_and_removes_a_new_one() {
    let (mut app, a) = app_with_child("a");
    ctrl_e(&mut app);
    type_node_text(&mut app, "");
    press(&mut app, Named::Enter);
    assert_eq!(map(&app).text(a), "a");
    press(&mut app, Named::Tab);
    press(&mut app, Named::Enter);
    assert_eq!(map(&app).children(a).len(), 0);
}

#[test]
fn line_breaks_become_spaces() {
    let (mut app, a) = app_with_child("a");
    ctrl_e(&mut app);
    type_node_text(&mut app, "x\ny\r\nz");
    assert_eq!(app.node_edit.as_ref().unwrap().text(), "x y z");
    send(&mut app, MapMsg::NodeEdit(iced::widget::text_editor::Action::Edit(iced::widget::text_editor::Edit::Enter)));
    send(
        &mut app,
        MapMsg::NodeEdit(iced::widget::text_editor::Action::Edit(iced::widget::text_editor::Edit::Insert('\n'))),
    );
    assert_eq!(app.node_edit.as_ref().unwrap().text(), "x y z");
    send(&mut app, MapMsg::NodeEditConfirm);
    assert_eq!(map(&app).text(a), "x y z");
}

#[test]
fn the_node_grows_with_its_text_and_is_shown_despite_the_filter() {
    let (mut app, a) = app_with_child("a");
    let width = |app: &App, n| app.doc.as_ref().unwrap().layout().get(n).unwrap().rect.width;
    let before = width(&app, a);
    ctrl_e(&mut app);
    type_node_text(&mut app, "a much longer text than before");
    app.relayout();
    assert!(width(&app, a) > before + 50.0);
    let long = "word ".repeat(200);
    type_node_text(&mut app, &long);
    app.relayout();
    let wrapped = app.doc.as_ref().unwrap().layout().get(a).unwrap().rect;
    assert!(wrapped.width < 420.0 && wrapped.height > 100.0, "{wrapped:?}");
    send(&mut app, MapMsg::Escape);

    // A filter hiding the new, empty node.
    app.doc.as_mut().unwrap().set_filter(Filter::ToDo);
    app.relayout();
    press(&mut app, Named::Tab);
    let n = app.node_edit.as_ref().unwrap().id();
    app.relayout();
    assert!(app.doc.as_ref().unwrap().layout().contains(n));
    send(&mut app, MapMsg::Escape);
    assert!(!map(&app).exists(n) || !app.doc.as_ref().unwrap().layout().contains(n));
}

#[test]
fn add_claude_code_files_writes_at_once_asks_before_replacing_and_keeps_on_no() {
    let f = Fixture::new();
    let mut app = app_with(f.map.clone());
    let file = f.doc_dir.join(".claude/rules/mind-pkm.md");
    let standard = crate::pkm::commands::AGENT_INSTRUCTIONS.as_bytes();
    let own = ["CLAUDE.md", "AGENTS.md"].map(|name| f.doc_dir.join(name));
    own.iter().for_each(|file| std::fs::write(file, "my rules").unwrap());

    // None yet: written without a question, and the user's instructions stay.
    send(&mut app, MapMsg::Command(Command::AddClaudeFiles));
    assert!(app.dialogs.is_empty());
    assert_eq!(std::fs::read(&file).unwrap(), standard);
    assert_eq!(app.status.text(), "added .claude/rules/mind-pkm.md and the mind-pkm skill");
    own.iter().for_each(|file| assert_eq!(std::fs::read_to_string(file).unwrap(), "my rules"));
    let skill = f.doc_dir.join(".claude/skills/mind-pkm/SKILL.md");
    assert!(skill.exists());

    // Up to date: nothing to ask.
    app.status.clear();
    send(&mut app, MapMsg::Command(Command::AddClaudeFiles));
    assert!(app.dialogs.is_empty());
    assert_eq!(app.status.text(), ".claude/rules/mind-pkm.md and the mind-pkm skill are up to date");

    // Only something missing: no question either.
    std::fs::remove_file(&skill).unwrap();
    send(&mut app, MapMsg::Command(Command::AddClaudeFiles));
    assert!(app.dialogs.is_empty() && skill.exists());
    assert_eq!(app.status.text(), "added the mind-pkm skill");

    // Another text: asked; No keeps it.
    std::fs::write(&file, "changed").unwrap();
    std::fs::remove_file(&skill).unwrap();
    send(&mut app, MapMsg::Command(Command::AddClaudeFiles));
    assert!(
        matches!(app.dialogs.front(), Some(Dialog::Confirm { text, .. }) if text.contains("Changes made to it will be lost"))
    );
    send(&mut app, MapMsg::DialogCancel);
    assert!(app.dialogs.is_empty());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "changed");
    assert!(!skill.exists());

    // Yes replaces it.
    send(&mut app, MapMsg::Command(Command::AddClaudeFiles));
    send(&mut app, MapMsg::DialogOk);
    assert_eq!(std::fs::read(&file).unwrap(), standard);
    assert_eq!(app.status.text(), "updated .claude/rules/mind-pkm.md and the mind-pkm skill");
    assert!(skill.exists());

    // The question names what is replaced.
    for (changed, asked) in [
        (vec![&skill], "In the document directory, the mind-pkm skill already exists."),
        (
            vec![&file, &skill],
            "In the document directory, .claude/rules/mind-pkm.md and the mind-pkm skill already exist.",
        ),
    ] {
        changed.iter().for_each(|f| std::fs::write(f, "mine").unwrap());
        send(&mut app, MapMsg::Command(Command::AddClaudeFiles));
        assert!(matches!(app.dialogs.front(), Some(Dialog::Confirm { text, .. }) if text.starts_with(asked)));
        send(&mut app, MapMsg::DialogOk);
    }
}

#[test]
fn add_claude_code_files_offers_to_remove_the_claude_md_of_an_earlier_version() {
    let f = Fixture::new();
    let mut app = app_with(f.map.clone());
    let earlier = f.doc_dir.join("CLAUDE.md");
    let text = format!("{}.\n", crate::pkm::commands::EARLIER_INSTRUCTIONS_MARK);
    std::fs::write(&earlier, &text).unwrap();
    let rules = f.doc_dir.join(".claude/rules/mind-pkm.md");
    let asked = |app: &App| matches!(app.dialogs.front(), Some(Dialog::Confirm { text, .. }) if text.contains("Move CLAUDE.md to the Recycle Bin?"));

    // Asked after the files are written; No keeps it.
    send(&mut app, MapMsg::Command(Command::AddClaudeFiles));
    assert!(rules.exists() && asked(&app));
    send(&mut app, MapMsg::DialogCancel);
    assert!(app.dialogs.is_empty());
    assert_eq!(std::fs::read_to_string(&earlier).unwrap(), text);

    // Asked again when all is up to date; Yes removes it.
    send(&mut app, MapMsg::Command(Command::AddClaudeFiles));
    assert!(asked(&app));
    send(&mut app, MapMsg::DialogOk);
    assert!(!earlier.exists() && app.dialogs.is_empty());
    assert_eq!(app.status.text(), "moved CLAUDE.md to the Recycle Bin");

    // With a file to replace: that question first; after No, nothing more.
    std::fs::write(&earlier, &text).unwrap();
    std::fs::write(&rules, "changed").unwrap();
    send(&mut app, MapMsg::Command(Command::AddClaudeFiles));
    assert!(!asked(&app));
    send(&mut app, MapMsg::DialogCancel);
    assert!(app.dialogs.is_empty() && earlier.exists());
    send(&mut app, MapMsg::Command(Command::AddClaudeFiles));
    send(&mut app, MapMsg::DialogOk);
    assert!(asked(&app));

    // One that has become the user's own while the question was open stays.
    std::fs::write(&earlier, "my rules").unwrap();
    send(&mut app, MapMsg::DialogOk);
    assert_eq!(std::fs::read_to_string(&earlier).unwrap(), "my rules");
}

#[test]
fn add_claude_code_files_reports_a_missing_document_directory_and_works_in_the_tasks_view() {
    let mut f = Fixture::new();
    let mut app = app_with(f.map.clone());
    send(&mut app, MapMsg::Command(Command::ShowTasks));
    send(&mut app, MapMsg::Command(Command::AddClaudeFiles));
    assert!(f.doc_dir.join(".claude/rules/mind-pkm.md").exists());

    let config = f.map.children(f.map.root())[0];
    let value = f.map.children(f.map.children(config)[0])[0];
    f.map.set_text(value, &f.dir.path().join("gone").to_string_lossy());
    let mut app = app_with(f.map.clone());
    send(&mut app, MapMsg::Command(Command::AddClaudeFiles));
    assert!(matches!(app.dialogs.front(), Some(Dialog::Message(m)) if m == "document directory is missing."));
}

// --- The map's file changed by another application, and the recovery copy ---

/// A saved map with the children `a` and `b`, open.
fn app_with_file(dir: &std::path::Path) -> (App, std::path::PathBuf) {
    let path = dir.join("Plan.mm");
    let mut map = MindMap::new("root");
    for text in ["a", "b"] {
        map.add_child(map.root(), text);
    }
    map.save(&path).unwrap();
    let mut app = App::new(remove_in_temp);
    app.recovery = super::recovery::Recovery::new(Some(dir.into()));
    let _ = app.open_path(path.clone());
    app.relayout();
    (app, path)
}

/// Another application adds a node to the map's file.
fn add_from_outside(path: &std::path::Path, text: &str) {
    let mut map = MindMap::load(path).unwrap();
    map.add_child(map.root(), text);
    map.save(path).unwrap();
}

fn add_node(app: &mut App, text: &str) {
    app.doc.as_mut().unwrap().change(|map| map.add_child(map.root(), text));
}

fn file_texts(path: &std::path::Path) -> Vec<String> {
    let map = MindMap::load(path).unwrap();
    map.child_texts(map.root())
}

#[test]
fn a_map_changed_from_outside_is_read_again() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, path) = app_with_file(dir.path());
    let b = map(&app).children(map(&app).root())[1];
    app.doc.as_mut().unwrap().select(vec![b]);
    add_from_outside(&path, "c");
    // Not in the middle of something.
    press(&mut app, Named::F2);
    send(&mut app, MapMsg::Tick);
    assert_eq!(root_texts(&app), ["a", "b"]);
    send(&mut app, MapMsg::Escape);
    send(&mut app, MapMsg::Focused);
    assert_eq!(root_texts(&app), ["a", "b", "c"]);
    let doc = app.doc.as_ref().unwrap();
    assert_eq!(doc.selection(), &[b]);
    assert!(!doc.dirty() && app.dialogs.is_empty());
    let new = doc.map().children(doc.map().root())[2];
    assert!(doc.layout().contains(new));
    // Saving writes that version, not the one opened first.
    add_node(&mut app, "mine");
    send(&mut app, MapMsg::Command(Command::Save));
    assert_eq!(file_texts(&path), ["a", "b", "c", "mine"]);
    // Half a file is left for later.
    let whole = std::fs::read(&path).unwrap();
    std::fs::write(&path, &whole[..whole.len() / 2]).unwrap();
    send(&mut app, MapMsg::Tick);
    assert_eq!(root_texts(&app).len(), 4);
    std::fs::write(&path, &whole).unwrap();
    add_from_outside(&path, "d");
    send(&mut app, MapMsg::Tick);
    assert_eq!(root_texts(&app).len(), 5);
}

#[test]
fn a_map_changed_on_both_sides_is_asked_about() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, path) = app_with_file(dir.path());
    add_node(&mut app, "mine");
    add_from_outside(&path, "theirs");
    send(&mut app, MapMsg::Focused);
    send(&mut app, MapMsg::Tick);
    assert_eq!(app.dialogs.len(), 1);
    // Enter chooses nothing; Keep Mine keeps the edit, and saving writes it.
    send(&mut app, MapMsg::DialogOk);
    assert_eq!(app.dialogs.len(), 1);
    send(&mut app, MapMsg::DialogCancel);
    send(&mut app, MapMsg::Tick);
    assert!(app.dialogs.is_empty());
    assert_eq!(root_texts(&app), ["a", "b", "mine"]);
    // Changed once more: asked again.
    add_from_outside(&path, "more");
    send(&mut app, MapMsg::Tick);
    assert!(matches!(app.dialogs.front(), Some(Dialog::MapChanged(..))));
    send(&mut app, MapMsg::DialogDiscard);
    assert_eq!(root_texts(&app), ["a", "b", "theirs", "more"]);
    assert!(!app.doc.as_ref().unwrap().dirty() && app.dialogs.is_empty());
}

#[test]
fn saving_asks_before_it_overwrites_a_changed_file() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, path) = app_with_file(dir.path());
    add_node(&mut app, "mine");
    add_from_outside(&path, "theirs");
    send(&mut app, MapMsg::Command(Command::Save));
    send(&mut app, MapMsg::DialogCancel);
    assert_eq!(file_texts(&path), ["a", "b", "theirs"]);
    assert!(app.doc.as_ref().unwrap().dirty());
    // Closing: Reload calls it off.
    send(&mut app, MapMsg::CloseRequested);
    send(&mut app, MapMsg::DialogSave);
    assert!(matches!(app.dialogs.front(), Some(Dialog::MapChanged(..))));
    send(&mut app, MapMsg::DialogDiscard);
    assert!(!app.exiting && root_texts(&app) == ["a", "b", "theirs"]);
    // Overwriting goes on with it.
    add_node(&mut app, "mine");
    add_from_outside(&path, "more");
    send(&mut app, MapMsg::CloseRequested);
    send(&mut app, MapMsg::DialogSave);
    send(&mut app, MapMsg::DialogSave);
    assert!(app.exiting);
    assert_eq!(file_texts(&path), ["a", "b", "theirs", "mine"]);
}

/// The application is gone without saving (its locks with it), and the map
/// is opened again.
fn crash_and_open(app: App, path: &std::path::Path, dir: &std::path::Path) -> App {
    drop(app);
    let mut app = App::new(remove_in_temp);
    app.recovery = super::recovery::Recovery::new(Some(dir.into()));
    let _ = app.open_path(path.into());
    app
}

#[test]
fn edits_lost_in_a_crash_are_restored() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, path) = app_with_file(dir.path());
    add_node(&mut app, "mine");
    send(&mut app, MapMsg::Tick);
    let mut app = crash_and_open(app, &path, dir.path());
    assert_eq!(root_texts(&app), ["a", "b"]);
    // Neither Esc nor Enter answers, and leaving it open asks again.
    send(&mut app, MapMsg::DialogCancel);
    send(&mut app, MapMsg::DialogOk);
    send(&mut app, MapMsg::Tick);
    let _ = app.exit();
    let mut app = crash_and_open(app, &path, dir.path());
    assert!(
        matches!(app.dialogs.front(), Some(Dialog::Restore { text, .. }) if !text.contains("changed the map file"))
    );
    send(&mut app, MapMsg::DialogSave);
    assert_eq!(root_texts(&app), ["a", "b", "mine"]);
    assert!(app.doc.as_ref().unwrap().has_unsaved_edits());
    assert_eq!(file_texts(&path), ["a", "b"]);
    // Still protected, until it is saved to the map's own file.
    let mut app = crash_and_open(app, &path, dir.path());
    send(&mut app, MapMsg::DialogSave);
    send(&mut app, MapMsg::Command(Command::Save));
    assert_eq!(file_texts(&path), ["a", "b", "mine"]);
    assert!(crash_and_open(app, &path, dir.path()).dialogs.is_empty());
}

#[test]
fn restored_edits_do_not_overwrite_a_changed_file_unasked() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, path) = app_with_file(dir.path());
    add_node(&mut app, "mine");
    add_from_outside(&path, "theirs");
    // The copy is newer than the file, but made while the question was open.
    send(&mut app, MapMsg::Tick);
    let mut app = crash_and_open(app, &path, dir.path());
    send(&mut app, MapMsg::DialogSave);
    assert!(app.dialogs.is_empty());
    send(&mut app, MapMsg::Command(Command::Save));
    assert!(matches!(app.dialogs.front(), Some(Dialog::MapChanged(..))));
    assert_eq!(file_texts(&path), ["a", "b", "theirs"]);
}

#[test]
fn discarded_edits_are_not_offered() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, path) = app_with_file(dir.path());
    add_node(&mut app, "mine");
    send(&mut app, MapMsg::Tick);
    // Closed with Don't Save.
    send(&mut app, MapMsg::CloseRequested);
    send(&mut app, MapMsg::DialogDiscard);
    assert!(app.exiting);
    let mut app = crash_and_open(app, &path, dir.path());
    assert!(app.dialogs.is_empty());
    // Lost, while the file was changed later: the question says so.
    add_node(&mut app, "mine");
    send(&mut app, MapMsg::Tick);
    add_from_outside(&path, "theirs");
    let mut app = crash_and_open(app, &path, dir.path());
    assert!(matches!(app.dialogs.front(), Some(Dialog::Restore { text, .. }) if text.contains("changed the map file")));
    send(&mut app, MapMsg::DialogDiscard);
    assert_eq!(root_texts(&app), ["a", "b", "theirs"]);
    assert!(crash_and_open(app, &path, dir.path()).dialogs.is_empty());
}

#[test]
fn a_new_map_lost_in_a_crash_is_offered_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, path) = app_with_file(dir.path());
    send(&mut app, MapMsg::Command(Command::New));
    add_node(&mut app, "mine");
    send(&mut app, MapMsg::Tick);
    drop(app);
    for restore in [true, false] {
        let mut app = App::new(remove_in_temp);
        app.recovery = super::recovery::Recovery::new(Some(dir.path().into()));
        assert!(app.offer_untitled(Some(path.clone())));
        if restore {
            send(&mut app, MapMsg::DialogSave);
            assert!(root_texts(&app).contains(&"mine".to_string()));
            assert!(map(&app).path().is_none() && app.doc.as_ref().unwrap().has_unsaved_edits());
        } else {
            // The last opened map comes after it.
            send(&mut app, MapMsg::DialogDiscard);
            assert_eq!(map(&app).path(), Some(path.as_path()));
            assert!(!app.offer_untitled(None));
        }
    }
}

//! Tables edited cell by cell.

use super::*;

const TABLE: &str = "| a | b |\n| --- | --- |\n| 1 | 2 |\n| 3 | 4 |\n";

fn table_of(app: &App, id: window::Id) -> crate::markdown::table::Table {
    crate::markdown::table::Table::parse(&page_text(app, id)).expect("a table")
}

fn cell_range(app: &App, id: window::Id) -> Option<crate::markdown::table::CellRange> {
    app.editors[&id].page.active().unwrap().table().unwrap().range
}

fn rows(app: &App, id: window::Id) -> Vec<Vec<String>> {
    table_of(app, id).rows
}

#[test]
fn enter_completes_a_header_typed_in_a_top_level_paragraph() {
    let (mut app, _f, _, _) = app_with_page("Intro\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "Intro");
    editor(&mut app, id, EditorMsg::Bind(Bind::Enter));
    type_keys(&mut app, id, "| A | B |");
    editor(&mut app, id, EditorMsg::Bind(Bind::Enter));
    assert_eq!(cell(&app, id), (1, 0));
    type_keys(&mut app, id, "X");
    assert_eq!(page_text(&app, id), "Intro\n\n| A   | B   |\n| --- | --- |\n| X   |     |\n");
}

#[test]
fn arrows_past_the_final_table_start_a_paragraph_when_typed_into() {
    for (key, source, expected) in [
        (Bind::Down, "| H |\n| --- |\n| C |", "| H |\n| --- |\n| C |\n\nX"),
        (Bind::Right, "| H |\n| --- |\n| C |\n", "| H |\n| --- |\n| C |\n\nX\n"),
        (Bind::Down, "- item\n  | H |\n  | --- |\n  | C |\n", "- item\n  | H |\n  | --- |\n  | C |\n\n  X\n"),
    ] {
        let (mut app, _f, _, _) = app_with_page(source);
        let id = open_with_f1(&mut app);
        click_after(&mut app, id, "C");
        editor(&mut app, id, EditorMsg::Bind(key));
        assert!(app.editors[&id].page.pending().is_some());
        assert_eq!(page_text(&app, id), source);
        type_keys(&mut app, id, "X");
        assert_eq!(page_text(&app, id), expected);
        editor(&mut app, id, EditorMsg::Command(EditorCommand::Undo));
        assert_eq!(page_text(&app, id), source);
    }
}

#[test]
fn arrows_out_of_a_table_enter_the_adjacent_editable_blank_row() {
    let source = format!("before\n\n\n\n{TABLE}\n\n\nafter\n");
    let (mut app, _f, _, _) = app_with_page(&source);
    let id = open_with_f1(&mut app);
    let edges = [
        (Bind::Up, (0, 0), true, 1),
        (Bind::Left, (0, 0), false, 1),
        (Bind::Down, (2, 1), true, 2),
        (Bind::Right, (2, 1), true, 2),
    ];
    for (key, (row, column), at_end, blank) in edges {
        editor(&mut app, id, EditorMsg::TableCellPressed(1, row, column));
        if !at_end {
            live(&mut app, id, LiveMsg::MoveTo { at: 0, select: false });
        }
        editor(&mut app, id, EditorMsg::Bind(key.clone()));
        let page = &app.editors[&id].page;
        assert!(page.pending().is_some(), "{key:?}");
        assert_eq!(page.sel().head, page.blank_lines()[blank].at, "{key:?}");
        assert_eq!(page.text(), source);
    }
}

fn named(app: &mut App, id: window::Id, key: Named, modifiers: Modifiers) {
    send(app, Message::Window(id, WindowEvent::Key(key_event(Key::Named(key), modifiers))));
}

fn strings(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect()
}

#[test]
fn rows_are_inserted_deleted_and_moved_with_keys() {
    let (mut app, _f, _, _) = app_with_page(TABLE);
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "1");
    assert_eq!(cell(&app, id), (1, 0));
    // Ctrl+Enter: an empty row below.
    named(&mut app, id, Named::Enter, Modifiers::CTRL);
    assert_eq!(rows(&app, id), strings(&[&["a", "b"], &["1", "2"], &["", ""], &["3", "4"]]));
    assert_eq!(cell(&app, id), (2, 0));
    // Ctrl+Shift+Backspace: deleted; the cursor in the row that followed.
    named(&mut app, id, Named::Backspace, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(rows(&app, id), strings(&[&["a", "b"], &["1", "2"], &["3", "4"]]));
    assert_eq!(cell(&app, id), (2, 0));
    // Alt+Up moves the row.
    named(&mut app, id, Named::ArrowUp, Modifiers::ALT);
    assert_eq!(rows(&app, id), strings(&[&["a", "b"], &["3", "4"], &["1", "2"]]));
    assert_eq!(cell(&app, id), (1, 0));
    // The header stays where it is.
    named(&mut app, id, Named::ArrowUp, Modifiers::ALT);
    assert_eq!(rows(&app, id)[0], vec!["a".to_string(), "b".to_string()]);
}

#[test]
fn moving_a_column_takes_its_alignment() {
    let (mut app, _f, _, _) = app_with_page("| a | b |\n| :-- | --: |\n| 1 | 2 |\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "1");
    named(&mut app, id, Named::ArrowRight, Modifiers::ALT);
    let t = table_of(&app, id);
    assert_eq!(t.rows, strings(&[&["b", "a"], &["2", "1"]]));
    use crate::markdown::table::Align;
    assert_eq!(t.align, vec![Align::Right, Align::Left]);
    assert_eq!(cell(&app, id), (1, 1));
}

#[test]
fn table_menu_commands() {
    let (mut app, _f, _, _) = app_with_page(TABLE);
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "2");
    let cmd = |app: &mut App, c: EditorCommand| editor(app, id, EditorMsg::Command(c));
    cmd(&mut app, EditorCommand::ColumnLeft);
    assert_eq!(rows(&app, id), strings(&[&["a", "", "b"], &["1", "", "2"], &["3", "", "4"]]));
    cmd(&mut app, EditorCommand::DeleteColumn);
    cmd(&mut app, EditorCommand::ColumnRight);
    assert_eq!(rows(&app, id), strings(&[&["a", "b", ""], &["1", "2", ""], &["3", "4", ""]]));
    assert_eq!(cell(&app, id), (1, 2));
    cmd(&mut app, EditorCommand::RowAbove);
    assert_eq!(rows(&app, id)[1], vec![String::new(); 3]);
    cmd(&mut app, EditorCommand::DeleteRow);
    cmd(&mut app, EditorCommand::DeleteColumn);
    assert_eq!(rows(&app, id), strings(&[&["a", "b"], &["1", "2"], &["3", "4"]]));
    // Delete Table.
    cmd(&mut app, EditorCommand::DeleteTable);
    assert_eq!(page_text(&app, id), "");
}

#[test]
fn aligning_the_columns_of_a_range() {
    let (mut app, _f, _, _) = app_with_page(TABLE);
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "1");
    editor(&mut app, id, EditorMsg::Bind(Bind::ShiftRight));
    editor(&mut app, id, EditorMsg::Bind(Bind::ShiftRight));
    assert_eq!(cell_range(&app, id), Some(crate::markdown::table::CellRange::new((1, 0), (1, 1))));
    editor(&mut app, id, EditorMsg::Command(EditorCommand::AlignCenter));
    assert!(page_text(&app, id).contains("| :---: | :---: |"), "{}", page_text(&app, id));
    // The range stays for the next command.
    assert!(cell_range(&app, id).is_some());
}

#[test]
fn ranges_are_cleared_copied_and_pasted() {
    let (mut app, _f, _, _) = app_with_page(TABLE);
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "1");
    // Dragging from a cell to another selects the cells between.
    editor(&mut app, id, EditorMsg::CellPressed(1, 0));
    editor(&mut app, id, EditorMsg::Table(TableMsg::Entered(2, 1)));
    editor(&mut app, id, EditorMsg::Table(TableMsg::Released));
    editor(&mut app, id, EditorMsg::Table(TableMsg::Entered(1, 1)));
    let range = crate::markdown::table::CellRange::new((1, 0), (2, 1));
    assert_eq!(cell_range(&app, id), Some(range), "moving after the release changes nothing");
    press(&mut app, id, "c", Modifiers::CTRL);
    assert_eq!(clipboard(&app).text.as_deref(), Some("1\t2\n3\t4"));
    assert!(clipboard(&app).html.as_deref().is_some_and(|h| h.contains("<td>4</td>")));
    // Delete empties them.
    editor(&mut app, id, EditorMsg::Bind(Bind::Delete));
    assert_eq!(rows(&app, id), strings(&[&["a", "b"], &["", ""], &["", ""]]));
    assert_eq!(cell_range(&app, id), None);
    // A spreadsheet range pasted into the last row grows the table.
    editor(&mut app, id, EditorMsg::CellPressed(2, 0));
    pasted(&mut app, id, "x\ty\nz\tw\nu\tv\n", None, false);
    assert_eq!(rows(&app, id), strings(&[&["a", "b"], &["", ""], &["x", "y"], &["z", "w"], &["u", "v"]]));
}

#[test]
fn clicking_a_cell_of_an_inactive_table_puts_the_cursor_in_that_cell() {
    let (mut app, _f, _, _) = app_with_page(&format!("Intro\n\n{TABLE}"));
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "Intro");
    let table = app.editors[&id].page.doc().blocks.iter().position(|b| b.kind == crate::markdown::BlockKind::Table);
    editor(&mut app, id, EditorMsg::TableCellPressed(table.unwrap(), 2, 1));
    assert_eq!(cell(&app, id), (2, 1));
    typing(&mut app, id, "Q");
    let text = page_text(&app, id);
    let table = crate::markdown::table::Table::parse(&text[text.find('|').unwrap()..]).unwrap();
    assert_eq!(table.rows, strings(&[&["a", "b"], &["1", "2"], &["3", "4Q"]]), "typed after the cell's text");
}

#[test]
fn rows_and_columns_from_the_cell_menu() {
    let (mut app, _f, _, _) = app_with_page(TABLE);
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "1");
    editor(&mut app, id, EditorMsg::RightPressedAt(iced::Point::new(100.0, 200.0)));
    editor(&mut app, id, EditorMsg::Table(TableMsg::Menu(2, 1)));
    assert_eq!(app.editors[&id].table_ui.menu, Some(iced::Point::new(100.0, 200.0)));
    assert_eq!(cell(&app, id), (2, 1), "the right-clicked cell");
    editor(&mut app, id, EditorMsg::Table(TableMsg::MenuItem(crate::app::editor::keys::TableMenuItem::CopyColumn)));
    assert_eq!(clipboard(&app).text.as_deref(), Some("b\n2\n4"));
    assert_eq!(app.editors[&id].table_ui.menu, None);
    editor(&mut app, id, EditorMsg::Table(TableMsg::Menu(1, 0)));
    let item = crate::app::editor::keys::TableMenuItem::Command(EditorCommand::RowBelow);
    editor(&mut app, id, EditorMsg::Table(TableMsg::MenuItem(item)));
    assert_eq!(rows(&app, id).len(), 4);
    // Ctrl+L selects the row.
    press(&mut app, id, "l", Modifiers::CTRL);
    assert_eq!(cell_range(&app, id), Some(crate::markdown::table::CellRange::new((2, 0), (2, 1))));
}

#[test]
fn resizing_from_the_toolbar() {
    let (mut app, _f, _, _) = app_with_page("| a | b |\n| --- | --- |\n| 1 | 2 |\n| 3 | 4 |\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "1");
    assert_eq!(app.editors[&id].resize_values(), ("2".to_string(), "2".to_string()));
    editor(&mut app, id, EditorMsg::Table(TableMsg::Rows("3".into())));
    editor(&mut app, id, EditorMsg::Table(TableMsg::Columns("3".into())));
    editor(&mut app, id, EditorMsg::Table(TableMsg::Resize));
    assert_eq!(rows(&app, id), strings(&[&["a", "b", ""], &["1", "2", ""], &["3", "4", ""], &["", "", ""]]));
    // Not a number: nothing changes.
    editor(&mut app, id, EditorMsg::Table(TableMsg::Rows("x".into())));
    editor(&mut app, id, EditorMsg::Table(TableMsg::Resize));
    assert_eq!(rows(&app, id).len(), 4);
}

#[test]
fn typing_in_cells() {
    let (mut app, _f, _, _) = app_with_page("|a|b|\n|-|-|\n|1|2|\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "a");
    typing(&mut app, id, "x|y");
    editor(&mut app, id, EditorMsg::Bind(Bind::ShiftEnter));
    typing(&mut app, id, "z");
    assert_eq!(rows(&app, id)[0][0], "ax\\|y<br>z");
    // Tab to the next cell selects its text; at the end a row is added.
    editor(&mut app, id, EditorMsg::Bind(Bind::Tab));
    assert_eq!(app.editors[&id].page.selected_source(), "b");
    editor(&mut app, id, EditorMsg::Bind(Bind::Tab));
    editor(&mut app, id, EditorMsg::Bind(Bind::Tab));
    editor(&mut app, id, EditorMsg::Bind(Bind::Tab));
    assert_eq!(rows(&app, id).len(), 3);
    assert_eq!(cell(&app, id), (2, 0));
    // Right at the end of a cell goes to the next one.
    typing(&mut app, id, "q");
    editor(&mut app, id, EditorMsg::Bind(Bind::Right));
    assert_eq!(cell(&app, id), (2, 1));
    editor(&mut app, id, EditorMsg::Bind(Bind::Left));
    assert_eq!(cell(&app, id), (2, 0));
    let text = page_text(&app, id);
    assert_eq!(text.lines().next(), Some("| ax\\|y<br>z | b   |"));
}

#[test]
fn a_line_break_in_a_cell() {
    let (mut app, _f, _, _) = app_with_page("|ab|b|\n|-|-|\n|1|2|\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "a");
    editor(&mut app, id, EditorMsg::Bind(Bind::ShiftEnter));
    assert_eq!(rows(&app, id)[0][0], "a<br>b");
    let shown = |app: &App| app.editors[&id].page.active().and_then(|a| a.live()).unwrap().display.text.clone();
    assert_eq!(shown(&app), "a<br>\nb");
    editor(&mut app, id, EditorMsg::Bind(Bind::Backspace));
    assert_eq!(rows(&app, id)[0][0], "ab");
}

#[test]
fn arrows_cross_cell_edges_with_a_caret() {
    use crate::markdown::edit::Sel;

    let (mut app, _f, _, _) = app_with_page("| 見出し | Detail |\n| --- | ---: |\n| α | **β** |\n| | 終 |\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "α");
    let check = |app: &mut App, bind: Bind, (r, c), at| {
        editor(app, id, EditorMsg::Bind(bind.clone()));
        let page = &app.editors[&id].page;
        assert_eq!(cell(app, id), (r, c), "{bind:?}");
        assert_eq!(page.live_sel(), Sel::caret(at), "{bind:?}");
    };
    check(&mut app, Bind::Right, (1, 1), 0);
    check(&mut app, Bind::Up, (0, 1), "Detail".len());
    check(&mut app, Bind::Down, (1, 1), 0);
    check(&mut app, Bind::Left, (1, 0), "α".len());
    check(&mut app, Bind::Down, (2, 0), 0);
    check(&mut app, Bind::Up, (1, 0), "α".len());

    editor(&mut app, id, EditorMsg::Bind(Bind::Tab));
    assert_eq!(app.editors[&id].page.selected_source(), "**β**");
    check(&mut app, Bind::Down, (2, 1), 0);
    check(&mut app, Bind::Up, (1, 1), "**β**".len());
    assert_eq!(rows(&app, id), strings(&[&["見出し", "Detail"], &["α", "**β**"], &["", "終"]]));
}

#[test]
fn dragging_from_a_rendered_table_selects_cells() {
    let (mut app, _f, _, _) = app_with_page("| a | b |\n|---|---|\n| c | d |\n");
    let id = open_with_f1(&mut app);
    editor(&mut app, id, EditorMsg::TableCellPressed(0, 0, 0));
    assert!(app.editors[&id].table_ui.drag);
    editor(&mut app, id, EditorMsg::Table(TableMsg::Entered(1, 1)));
    assert_eq!(cell_range(&app, id), Some(crate::markdown::table::CellRange::new((0, 0), (1, 1))));
    editor(&mut app, id, EditorMsg::Released);
    assert!(!app.editors[&id].table_ui.drag);
}

#[test]
fn insert_table_puts_the_cursor_in_the_first_header_cell() {
    let (mut app, _f, _, _) = app_with_page("Intro\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "Intro");
    editor(&mut app, id, EditorMsg::Command(EditorCommand::InsertTable));
    assert_eq!(cell(&app, id), (0, 0));
    typing(&mut app, id, "X");
    let text = page_text(&app, id);
    let table = crate::markdown::table::Table::parse(&text[text.find('|').unwrap()..]).unwrap();
    assert_eq!(table.rows, strings(&[&["X", ""], &["", ""], &["", ""]]));
    // Also in a list item, under its text.
    let (mut app, _f, _, _) = app_with_page("* a\n* b\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "a");
    editor(&mut app, id, EditorMsg::Command(EditorCommand::InsertTable));
    assert_eq!(cell(&app, id), (0, 0));
    typing(&mut app, id, "Y");
    assert_eq!(page_text(&app, id), "* a\n  | Y   |     |\n  | --- | --- |\n  |     |     |\n  |     |     |\n* b\n");
}

//! The page's right-click menu: where it opens, where it leaves the cursor,
//! its commands, and the table cell's menu.

use super::*;
use crate::app::editor::RightClick;
use crate::markdown::edit::Sel;
use iced::Point;

const AT: Point = Point::new(140.0, 90.0);

/// A right click at `AT` in the window landing on `target`.
fn right_click(app: &mut App, id: window::Id, target: RightClick) {
    editor(app, id, EditorMsg::RightPressedAt(AT));
    editor(app, id, EditorMsg::RightClicked(target));
}

fn context_menu(app: &App, id: window::Id) -> Option<Point> {
    app.editors[&id].context_menu
}

fn sel(app: &App, id: window::Id) -> Sel {
    app.editors[&id].page.sel()
}

/// The pointer over the rendered text `text` of `block`, which stands for
/// `source`, at its start.
fn over_text(app: &mut App, id: window::Id, block: usize, text: &str, source: std::ops::Range<usize>) {
    over_link(app, id, block, text, source, None);
}

/// As `over_text`, the text being a link to `link`.
fn over_link(
    app: &mut App,
    id: window::Id,
    block: usize,
    text: &str,
    source: std::ops::Range<usize>,
    link: Option<&str>,
) {
    let info = crate::app::editor::view::HitInfo {
        block,
        runs: vec![crate::app::editor::view::HitRun {
            text: text.into(),
            breaks: Vec::new(),
            size: crate::app::editor::view::BODY_SIZE,
            font: crate::app::view::APP_FONT,
            map: Some(crate::markdown::content::source_map(text.len(), source)),
            link: link.map(Into::into),
        }],
        width: 600.0,
        align_x: Default::default(),
    };
    editor(app, id, EditorMsg::PointerOver(std::sync::Arc::new(info), Point::new(0.0, 5.0)));
}

#[test]
fn a_right_click_inside_the_selection_keeps_it_for_the_menus_commands() {
    let (mut app, _f, _, _) = app_with_page("hello world\n\nOther\n");
    let id = open_with_f1(&mut app);
    select(&mut app, id, "world");
    // Shown offset 8: between `wo` and `rld`.
    right_click(&mut app, id, RightClick::Live(8, None));
    assert_eq!(context_menu(&app, id), Some(AT));
    assert_eq!(sel(&app, id), Sel { anchor: 6, head: 11 });
    editor(&mut app, id, EditorMsg::Command(EditorCommand::Bold));
    assert_eq!(page_text(&app, id), "hello **world**\n\nOther\n");
    assert_eq!(context_menu(&app, id), None, "choosing an item closes the menu");
}

#[test]
fn a_right_click_outside_the_selection_moves_the_cursor_there() {
    let (mut app, _f, _, _) = app_with_page("hello world\n\nOther\n");
    let id = open_with_f1(&mut app);
    // In the same block: the cursor goes to the clicked place.
    select(&mut app, id, "world");
    right_click(&mut app, id, RightClick::Live(2, None));
    assert_eq!(sel(&app, id), Sel::caret(2));
    assert_eq!(context_menu(&app, id), Some(AT));
    // On another rendered block's text: into that block, where a click puts it.
    select(&mut app, id, "world");
    let other = page_text(&app, id).find("Other").unwrap();
    over_text(&mut app, id, 1, "Other", other..other + 5);
    right_click(&mut app, id, RightClick::Text);
    assert_eq!(sel(&app, id), Sel::caret(other));
    assert_eq!(active_kind(&app, id), crate::markdown::BlockKind::Paragraph);
    assert_eq!(context_menu(&app, id), Some(AT));
    // Beside a line: at its end. Nothing is being selected afterwards.
    editor(&mut app, id, EditorMsg::Released);
    right_click(&mut app, id, RightClick::At(11));
    assert_eq!(sel(&app, id), Sel::caret(11));
    assert!(!app.editors[&id].pressed(), "a right click starts no drag");
}

#[test]
fn a_right_click_on_selected_blocks_keeps_them() {
    let (mut app, _f, _, _) = app_with_page("one\n\ntwo\n\nthree\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "one");
    app.editors.get_mut(&id).unwrap().page.select_blocks(0, 1);
    right_click(&mut app, id, RightClick::Block(1));
    assert_eq!(app.editors[&id].page.selected_blocks(), Some((0, 1)));
    assert!(app.editors[&id].context_menu_blocks);
    editor(&mut app, id, EditorMsg::Command(EditorCommand::Copy));
    assert_eq!(clipboard(&app).text.as_deref(), Some("one\n\ntwo"));
    // A block outside them: the cursor goes into it.
    app.editors.get_mut(&id).unwrap().page.select_blocks(0, 1);
    right_click(&mut app, id, RightClick::Block(2));
    assert_eq!(app.editors[&id].page.selected_blocks(), None);
    assert!(!app.editors[&id].context_menu_blocks);
    assert_eq!(sel(&app, id), Sel::caret(page_text(&app, id).find("three").unwrap()));
}

#[test]
fn right_click_on_selected_text_and_gap_opens_the_paragraph_menu() {
    let (mut app, _f, _, _) = app_with_page("one\n\ntwo\n\nthree\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "one");
    app.editors.get_mut(&id).unwrap().page.select_blocks(1, 0);
    over_text(&mut app, id, 1, "two", 5..8);
    right_click(&mut app, id, RightClick::Text);
    assert!(app.editors[&id].context_menu_blocks);
    assert_eq!(app.editors[&id].page.selected_blocks(), Some((1, 0)));
    right_click(&mut app, id, RightClick::At(4));
    assert!(app.editors[&id].context_menu_blocks);
    assert_eq!(app.editors[&id].page.selected_blocks(), Some((1, 0)));
    editor(&mut app, id, EditorMsg::Command(EditorCommand::BulletList));
    assert!(page_text(&app, id).contains("- one\n- two"));
}

#[test]
fn right_click_on_a_selected_table_preserves_the_block_selection() {
    let (mut app, _f, _, _) = app_with_page("Intro\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n");
    let id = open_with_f1(&mut app);
    app.editors.get_mut(&id).unwrap().page.select_blocks(0, 1);
    right_click(&mut app, id, RightClick::TableCell(1, 1, 1));
    assert_eq!(app.editors[&id].page.selected_blocks(), Some((0, 1)));
    assert!(app.editors[&id].context_menu_blocks);
    assert_eq!(app.editors[&id].table_ui.menu, None);
}

#[test]
fn esc_and_a_press_beside_close_the_menu() {
    let (mut app, _f, _, _) = app_with_page("hello world\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "hello");
    right_click(&mut app, id, RightClick::Page);
    assert_eq!(sel(&app, id), Sel::caret(5), "elsewhere on the page the cursor stays");
    assert_eq!(context_menu(&app, id), Some(AT));
    editor(&mut app, id, EditorMsg::Escape);
    assert_eq!(context_menu(&app, id), None);
    assert_eq!(page_text(&app, id), "hello world\n");
    assert!(app.editors.contains_key(&id), "Esc only closed the menu");
    right_click(&mut app, id, RightClick::Page);
    editor(&mut app, id, EditorMsg::CloseContextMenu);
    assert_eq!(context_menu(&app, id), None);
    // Typing closes it too.
    right_click(&mut app, id, RightClick::Page);
    typing(&mut app, id, "!");
    assert_eq!(context_menu(&app, id), None);
}

#[test]
fn the_menu_opens_in_source_mode() {
    let (mut app, _f, _, _) = app_with_page("hello world\n");
    let id = open_with_f1(&mut app);
    editor(&mut app, id, EditorMsg::Command(EditorCommand::SourceMode));
    right_click(&mut app, id, RightClick::Editor(Point::new(5.0, 5.0)));
    assert_eq!(context_menu(&app, id), Some(AT));
    editor(&mut app, id, EditorMsg::Command(EditorCommand::SelectAll));
    editor(&mut app, id, EditorMsg::Command(EditorCommand::Copy));
    assert_eq!(clipboard(&app).text.as_deref(), Some("hello world\n"));
}

#[test]
fn a_right_click_on_a_rendered_table_opens_the_cell_menu() {
    let (mut app, _f, _, _) = app_with_page("Intro\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "Intro");
    right_click(&mut app, id, RightClick::TableCell(1, 1, 1));
    assert_eq!(cell(&app, id), (1, 1));
    assert_eq!(app.editors[&id].table_ui.menu, Some(AT));
    assert_eq!(context_menu(&app, id), None);
    // Choosing an item closes it.
    editor(&mut app, id, EditorMsg::Command(EditorCommand::RowBelow));
    assert_eq!(app.editors[&id].page.active().unwrap().table().unwrap().table.rows.len(), 3);
    assert_eq!(app.editors[&id].table_ui.menu, None);
    // In the cell being edited: the cell's menu too.
    right_click(&mut app, id, RightClick::Live(0, None));
    assert_eq!(app.editors[&id].table_ui.menu, Some(AT));
}

#[test]
fn copying_a_cell_range_from_the_cell_menu() {
    let (mut app, _f, _, _) = app_with_page("| a | b |\n| --- | --- |\n| 1 | 2 |\n| 3 | 4 |\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "1");
    editor(&mut app, id, EditorMsg::CellPressed(1, 0));
    editor(&mut app, id, EditorMsg::Table(TableMsg::Entered(2, 1)));
    editor(&mut app, id, EditorMsg::Table(TableMsg::Released));
    editor(&mut app, id, EditorMsg::RightPressedAt(AT));
    editor(&mut app, id, EditorMsg::Table(TableMsg::Menu(2, 0)));
    assert_eq!(app.editors[&id].table_ui.menu, Some(AT));
    editor(&mut app, id, EditorMsg::Command(EditorCommand::Copy));
    assert_eq!(clipboard(&app).text.as_deref(), Some("1\t2\n3\t4"));
}

#[test]
fn right_clicking_a_rendered_link_offers_open_link() {
    let (mut app, f, _, _) = app_with_page("see [other](Other.md)\n\nplain\n");
    let other = f.write_page("Other", "x");
    let id = open_with_f1(&mut app);
    // The link is in the rendered paragraph, the cursor in the other block.
    click_after(&mut app, id, "plain");
    over_link(&mut app, id, 0, "other", 5..10, Some("Other.md"));
    right_click(&mut app, id, RightClick::Text);
    assert_eq!(context_menu(&app, id), Some(AT));
    assert_eq!(app.editors[&id].context_link.as_deref(), Some("Other.md"));
    editor(&mut app, id, EditorMsg::OpenLink);
    assert_eq!(context_menu(&app, id), None, "choosing Open Link closes the menu");
    assert_eq!(app.editors.len(), 2);
    assert!(app.editors.values().any(|e| e.page.path() == other));
}

#[test]
fn right_clicking_a_link_in_the_active_block_offers_open_link() {
    let (mut app, _f, _, _) = app_with_page("see [other](Other.md)\n");
    let id = open_with_f1(&mut app);
    right_click(&mut app, id, RightClick::Live(6, Some("Other.md".into())));
    assert_eq!(app.editors[&id].context_link.as_deref(), Some("Other.md"));
    // Another right click, off the link, forgets it.
    right_click(&mut app, id, RightClick::Live(1, None));
    assert_eq!(app.editors[&id].context_link, None);
}

#[test]
fn open_link_follows_a_heading_anchor_and_needs_no_ctrl() {
    let (mut app, _f, _, _) = app_with_page("[go](#part-b)\n\n# Part A\n\n# Part B\n");
    let id = open_with_f1(&mut app);
    over_link(&mut app, id, 0, "go", 1..3, Some("#part-b"));
    right_click(&mut app, id, RightClick::Text);
    editor(&mut app, id, EditorMsg::OpenLink);
    let at = page_text(&app, id).find("# Part B").unwrap();
    assert_eq!(sel(&app, id), Sel::caret(at));
}

#[test]
fn right_clicking_text_that_is_no_link_or_selected_blocks_offers_no_open_link() {
    let (mut app, _f, _, _) = app_with_page("see [other](Other.md)\n\nplain\n");
    let id = open_with_f1(&mut app);
    over_text(&mut app, id, 1, "plain", 23..28);
    right_click(&mut app, id, RightClick::Text);
    assert_eq!(app.editors[&id].context_link, None);
    editor(&mut app, id, EditorMsg::OpenLink);
    assert_eq!(app.editors.len(), 1, "nothing to open");
    // A link inside a whole-block selection gets the Paragraph menu instead.
    app.editors.get_mut(&id).unwrap().page.select_blocks(0, 1);
    over_link(&mut app, id, 0, "other", 5..10, Some("Other.md"));
    right_click(&mut app, id, RightClick::Text);
    assert!(app.editors[&id].context_menu_blocks);
    assert_eq!(app.editors[&id].context_link, None);
}

//! The page's images: clicking enlarges one, right-clicking opens its menu.

use super::*;
use crate::app::editor::{ImageMsg, RightClick};
use crate::markdown::edit::Sel;
use crate::markdown::image_tag::ImageChange;
use iced::{Point, Size, Vector};

const AT: Point = Point::new(140.0, 90.0);
const PAGE: &str = "first\n\n![a](a.png)\n\nlast\n";

/// An open page holding `text` next to `a.png` (4 by 2 pixels), with the
/// cursor after `first`.
fn open(text: &str) -> (App, Fixture, window::Id) {
    let (mut app, f, _, page) = app_with_page(text);
    image::RgbaImage::from_pixel(4, 2, image::Rgba([1, 2, 3, 255])).save(page.with_file_name("a.png")).unwrap();
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "first");
    (app, f, id)
}

fn image(app: &mut App, id: window::Id, msg: ImageMsg) {
    editor(app, id, EditorMsg::Image(msg));
}

fn at(app: &App, id: window::Id) -> usize {
    let text = page_text(app, id);
    text.find("![").or_else(|| text.find("<img")).unwrap()
}

fn sel(app: &App, id: window::Id) -> Sel {
    app.editors[&id].page.sel()
}

fn click_image(app: &mut App, id: window::Id) {
    let at = at(app, id);
    image(app, id, ImageMsg::Pressed { at, link: None });
    editor(app, id, EditorMsg::Released);
    image(app, id, ImageMsg::Released(at));
}

fn right_click_image(app: &mut App, id: window::Id) {
    let at = at(app, id);
    editor(app, id, EditorMsg::RightPressedAt(AT));
    image(app, id, ImageMsg::RightClicked(at));
}

fn viewing(app: &App, id: window::Id) -> bool {
    app.editors[&id].viewer.is_some()
}

#[test]
fn a_click_enlarges_the_image_and_leaves_the_cursor() {
    let (mut app, _f, id) = open(PAGE);
    let before = sel(&app, id);
    click_image(&mut app, id);
    assert!(viewing(&app, id));
    assert_eq!(sel(&app, id), before);
    let viewer = app.editors[&id].viewer.as_ref().unwrap();
    assert_eq!((viewer.name.as_str(), viewer.natural), ("a.png", Size::new(4.0, 2.0)));
}

#[test]
fn escape_closes_only_the_view_and_keys_do_not_edit_the_page_meanwhile() {
    let (mut app, _f, id) = open(PAGE);
    press(&mut app, id, "f", Modifiers::CTRL);
    click_image(&mut app, id);
    editor(&mut app, id, EditorMsg::Key(typing_event(Key::Character("x".into()), Modifiers::empty(), "x")));
    press(&mut app, id, "b", Modifiers::CTRL);
    assert_eq!(page_text(&app, id), PAGE);
    // The window reports Escape both as a key and on its own.
    editor(&mut app, id, EditorMsg::Key(key_event(Key::Named(Named::Escape), Modifiers::empty())));
    editor(&mut app, id, EditorMsg::Escape);
    assert!(!viewing(&app, id));
    assert!(app.editors[&id].find.is_some(), "the find bar under the view stays");
    typing(&mut app, id, "x");
    assert_eq!(page_text(&app, id), "firstx\n\n![a](a.png)\n\nlast\n");
}

#[test]
fn zooming_keeps_the_point_under_the_pointer_and_dragging_moves_the_image() {
    let (mut app, _f, id) = open(PAGE);
    click_image(&mut app, id);
    let window = Size::new(1000.0, 800.0);
    editor(&mut app, id, EditorMsg::Resized(window));
    let pointer = Point::new(501.0, 400.0);
    let before = app.editors[&id].viewer.as_ref().unwrap().rect(window);
    assert_eq!(before.size(), Size::new(4.0, 2.0), "a small image is not stretched");
    image(&mut app, id, ImageMsg::Zoom { steps: 5.0, at: pointer });
    let after = app.editors[&id].viewer.as_ref().unwrap().rect(window);
    assert!(after.width > before.width);
    let part = |r: iced::Rectangle| (pointer.x - r.x) / r.width;
    assert!((part(before) - part(after)).abs() < 1e-3);
    image(&mut app, id, ImageMsg::Pan(Vector::new(10.0, -5.0)));
    let moved = app.editors[&id].viewer.as_ref().unwrap().rect(window);
    assert_eq!((moved.x - after.x, moved.y - after.y), (10.0, -5.0));
    image(&mut app, id, ImageMsg::CloseViewer);
    assert!(!viewing(&app, id));
}

#[test]
fn dragging_from_an_image_selects_blocks() {
    let (mut app, _f, id) = open(PAGE);
    let at = at(&app, id);
    image(&mut app, id, ImageMsg::Pressed { at, link: None });
    assert!(!app.editors[&id].pressed(), "the block being edited is not dragged over");
    editor(&mut app, id, EditorMsg::BlockEntered(2));
    editor(&mut app, id, EditorMsg::Released);
    assert_eq!(app.editors[&id].page.selected_blocks(), Some((1, 2)));
    assert!(!viewing(&app, id));
    // A text press afterwards drags again.
    editor(&mut app, id, EditorMsg::BlockPressed(0));
    assert!(app.editors[&id].pressed());
}

#[test]
fn a_release_over_an_image_without_a_press_on_it_does_nothing() {
    let (mut app, _f, id) = open(PAGE);
    let at = at(&app, id);
    image(&mut app, id, ImageMsg::Released(at));
    assert!(!viewing(&app, id));
}

#[test]
fn a_right_click_opens_the_images_menu_and_leaves_the_cursor() {
    let (mut app, _f, id) = open(PAGE);
    let before = sel(&app, id);
    right_click_image(&mut app, id);
    let at = at(&app, id);
    assert_eq!(app.editors[&id].image_menu, Some((AT, at)));
    assert_eq!(app.editors[&id].context_menu, None);
    assert_eq!(sel(&app, id), before);
    editor(&mut app, id, EditorMsg::Escape);
    assert_eq!(app.editors[&id].image_menu, None);
}

#[test]
fn a_right_click_on_an_image_in_selected_blocks_shows_the_paragraph_menu() {
    let (mut app, _f, id) = open(PAGE);
    app.editors.get_mut(&id).unwrap().page.select_blocks(0, 2);
    right_click_image(&mut app, id);
    assert_eq!(app.editors[&id].image_menu, None);
    assert_eq!(app.editors[&id].context_menu, Some(AT));
}

#[test]
fn choosing_a_size_or_a_border_rewrites_the_image_as_one_undoable_change() {
    let (mut app, _f, id) = open(PAGE);
    let at = at(&app, id);
    right_click_image(&mut app, id);
    image(&mut app, id, ImageMsg::Change(at, ImageChange::Size(50)));
    let half = "first\n\n<img src=\"a.png\" alt=\"a\" style=\"zoom:50%;\" />\n\nlast\n";
    assert_eq!(page_text(&app, id), half);
    assert_eq!(app.editors[&id].image_menu, None);
    image(&mut app, id, ImageMsg::Change(at, ImageChange::Border(true)));
    assert!(page_text(&app, id).contains("style=\"zoom:50%; border:1px solid black;\""));
    press(&mut app, id, "z", Modifiers::CTRL);
    assert_eq!(page_text(&app, id), half);
    press(&mut app, id, "z", Modifiers::CTRL);
    assert_eq!(page_text(&app, id), PAGE);
}

#[test]
fn a_size_chosen_keeps_the_cursor_in_its_text() {
    let (mut app, _f, id) = open(PAGE);
    click_after(&mut app, id, "la");
    let at = at(&app, id);
    image(&mut app, id, ImageMsg::Change(at, ImageChange::Size(50)));
    typing(&mut app, id, "X");
    assert!(page_text(&app, id).ends_with("\n\nlaXst\n"), "{}", page_text(&app, id));
}

#[test]
fn edit_source_puts_the_cursor_at_the_image() {
    let (mut app, _f, id) = open(PAGE);
    let at = at(&app, id);
    right_click_image(&mut app, id);
    image(&mut app, id, ImageMsg::EditSource(at));
    assert_eq!(sel(&app, id), Sel::caret(at));
    assert_eq!(app.editors[&id].image_menu, None);
}

#[test]
fn copy_asks_for_the_images_file_and_a_failure_is_reported() {
    let (mut app, _f, id) = open(PAGE);
    let at = at(&app, id);
    let prefs = app.editor_prefs.clone();
    let mut effects = Vec::new();
    let editor_ = app.editors.get_mut(&id).unwrap();
    let _ = editor_.update(EditorMsg::Image(ImageMsg::Copy(at)), &prefs, &mut effects);
    match effects.as_slice() {
        [Effect::CopyImage(crate::app::editor::picture::ImageData::File(path))] => {
            assert_eq!(path.file_name().unwrap(), "a.png")
        }
        other => panic!("{other:?}"),
    }
    image(&mut app, id, ImageMsg::Copied(Err("no clipboard".into())));
    assert_eq!(app.editors[&id].dialogs.front(), Some(&EditorDialog::Message("no clipboard".into())));
}

#[test]
fn an_offset_with_no_image_does_nothing() {
    let (mut app, _f, id) = open(PAGE);
    for msg in [ImageMsg::Enlarge(0), ImageMsg::Change(0, ImageChange::Size(50)), ImageMsg::EditSource(999)] {
        image(&mut app, id, msg);
    }
    assert!(!viewing(&app, id));
    assert_eq!(page_text(&app, id), PAGE);
}

#[test]
fn a_right_click_on_the_page_elsewhere_still_opens_the_pages_menu() {
    let (mut app, _f, id) = open(PAGE);
    right_click_image(&mut app, id);
    editor(&mut app, id, EditorMsg::RightClicked(RightClick::Page));
    assert_eq!(app.editors[&id].image_menu, None);
    assert!(app.editors[&id].context_menu.is_some());
}

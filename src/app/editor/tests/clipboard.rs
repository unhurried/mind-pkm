//! Copying, cutting and pasting, and inserting files.

use super::*;

#[test]
fn copy_puts_markdown_and_html_on_the_clipboard() {
    let (mut app, _f, _, _) = app_with_page("a **bold** word\n");
    let id = open_with_f1(&mut app);
    select(&mut app, id, "**bold** word");
    press(&mut app, id, "c", Modifiers::CTRL);
    let c = clipboard(&app);
    assert_eq!(c.text.as_deref(), Some("**bold** word"));
    assert!(c.html.as_deref().is_some_and(|h| h.contains("<strong>bold</strong>")), "{c:?}");
    // Copy as Markdown: no HTML.
    press(&mut app, id, "c", Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(clipboard(&app).html, None);
    // Pasted back here: exactly the Markdown.
    click_after(&mut app, id, "word");
    pasted(&mut app, id, "**bold** word", Some("<strong>bold</strong> word"), false);
    assert_eq!(page_text(&app, id), "a **bold** word**bold** word\n");
}

#[test]
fn copying_code_uses_the_selected_body_text() {
    for (source, selected_source, expected) in [
        (
            "- item\n\n  ```sh\n  echo one\n    echo two\n  echo three\n  ```\n",
            "one\n    echo two\n  echo",
            "one\n  echo two\necho",
        ),
        ("> ```\n> <tag>&\n> \n> \tsecond\n> ```\n", "<tag>&\n> \n> \tsecond", "<tag>&\n\n\tsecond"),
        ("  ```\n  one\n   two\n  ```\n", "one\n   two", "one\n two"),
        ("    one\n      two\n    three\n", "one\n      two\n    three", "one\n  two\nthree"),
    ] {
        let (mut app, _f, _, _) = app_with_page(source);
        let id = open_with_f1(&mut app);
        select(&mut app, id, selected_source);

        press(&mut app, id, "c", Modifiers::CTRL);
        let copied = clipboard(&app);
        assert_eq!(copied.text.as_deref(), Some(expected), "{source:?}");
        assert!(copied.html.as_deref().is_some_and(|html| html.starts_with("<pre><code>")), "{copied:?}");
        if expected.contains('<') {
            assert_eq!(copied.html.as_deref(), Some("<pre><code>&lt;tag&gt;&amp;\n\n\tsecond</code></pre>"));
        }

        press(&mut app, id, "c", Modifiers::CTRL | Modifiers::SHIFT);
        let copied = clipboard(&app);
        assert_eq!(copied.text.as_deref(), Some(expected));
        assert_eq!(copied.html, None);
        assert_eq!(page_text(&app, id), source);
    }
}

#[test]
fn html_from_other_applications_is_pasted_as_markdown() {
    let (mut app, _f, _, _) = app_with_page("x\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "x");
    pasted(&mut app, id, "bold and link", Some("<b>bold</b> and <a href=\"https://x.org\">link</a>"), false);
    assert_eq!(page_text(&app, id), "x**bold** and [link](https://x.org)\n");
    // Paste as plain text keeps the text.
    pasted(&mut app, id, " plain", Some("<b>plain</b>"), true);
    assert_eq!(page_text(&app, id), "x**bold** and [link](https://x.org) plain\n");
}

#[test]
fn html_pasted_into_a_code_block_is_inserted_as_plain_text() {
    // What VS Code puts on the clipboard.
    let html = "<div><div><span>let a_b = c*d;</span></div><div><span>x &lt; y</span></div></div>";
    let (mut app, _f, _, _) = app_with_page("```\nfoo\n```\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "foo");
    // Both flavors: the text one.
    pasted(&mut app, id, "let a_b = c*d;\nx < y", Some(html), false);
    assert_eq!(page_text(&app, id), "```\nfoolet a_b = c*d;\nx < y\n```\n");
    // The HTML flavor only: its text.
    let content = crate::app::editor::clipboard::ClipboardContent { html: Some(html.into()), ..Default::default() };
    editor(&mut app, id, EditorMsg::Pasted(content, false));
    assert_eq!(page_text(&app, id), "```\nfoolet a_b = c*d;\nx < ylet a_b = c*d;\nx < y\n```\n");
}

#[test]
fn a_spreadsheet_range_pasted_outside_a_table_becomes_a_table() {
    let (mut app, _f, _, _) = app_with_page("before\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "before");
    pasted(&mut app, id, "a\tb\n1\t2\n", None, false);
    assert_eq!(page_text(&app, id), "before\n\n| a   | b   |\n| --- | --- |\n| 1   | 2   |\n");
}

#[test]
fn tab_indented_text_is_pasted_as_text() {
    let (mut app, _f, _, _) = app_with_page("x\n\n```\nfoo\n```\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "x");
    pasted(&mut app, id, "def g():\n\treturn 1", None, false);
    assert!(!page_text(&app, id).contains('|'), "{}", page_text(&app, id));
    assert!(page_text(&app, id).starts_with("xdef g():\n"), "{}", page_text(&app, id));
    // In a code block: verbatim, even a grid.
    click_after(&mut app, id, "foo");
    pasted(&mut app, id, "a\tb\n1\t2", None, false);
    assert!(page_text(&app, id).ends_with("```\nfooa\tb\n1\t2\n```\n"), "{}", page_text(&app, id));
}

#[test]
fn html_around_a_table_is_kept() {
    let html = "<p>Hello <b>bold</b> and <a href=\"https://example.com\">site</a></p>\n\
                <ul><li>one</li><li>two</li></ul>\n\
                <table><tr><th>H1</th><th>H2</th></tr><tr><td>c1</td><td>c2</td></tr></table>";
    let (mut app, _f, _, _) = app_with_page("x\n");
    let id = open_with_f1(&mut app);
    select(&mut app, id, "x");
    pasted(&mut app, id, "Hello bold and site\none\ntwo\nH1\tH2\nc1\tc2", Some(html), false);
    assert_eq!(
        page_text(&app, id).trim_end(),
        "Hello **bold** and [site](https://example.com)\n\n*   one\n*   two\n\n| H1  | H2  |\n| --- | --- |\n| c1  | c2  |"
    );
    // A table alone (with the head a spreadsheet adds) is still a table.
    let (mut app, _f, _, _) = app_with_page("x\n");
    let id = open_with_f1(&mut app);
    select(&mut app, id, "x");
    let sheet = "<html><head><style>td { color: red }</style></head><body><table><tr><td>a</td><td>b</td></tr></table></body></html>";
    pasted(&mut app, id, "a\tb", Some(sheet), false);
    assert_eq!(page_text(&app, id).trim(), "x\n\n| a   | b   |\n| --- | --- |\n|     |     |");
}

#[test]
fn cutting_whole_blocks() {
    let (mut app, _f, _, _) = app_with_page("one\n\ntwo\n\nthree\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "one");
    editor(&mut app, id, EditorMsg::Bind(Bind::ShiftDown));
    assert_eq!(app.editors[&id].page.selected_blocks(), Some((0, 1)));
    press(&mut app, id, "x", Modifiers::CTRL);
    assert_eq!(clipboard(&app).text.as_deref(), Some("one\n\ntwo"));
    assert_eq!(page_text(&app, id), "three\n");
}

#[test]
fn inserted_images_go_one_per_line() {
    let (mut app, _f, _, _) = app_with_page("x\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "x");
    editor(&mut app, id, EditorMsg::Bind(Bind::Enter));
    editor(
        &mut app,
        id,
        EditorMsg::Inserted(Ok(vec!["![](Plan.assets/a.png)".into(), "![](Plan.assets/b.jpg)".into()])),
    );
    assert_eq!(page_text(&app, id), "x\n\n![](Plan.assets/a.png)\n![](Plan.assets/b.jpg)\n");
    // Errors are shown.
    editor(&mut app, id, EditorMsg::Inserted(Err("failed to copy x".into())));
    assert_eq!(app.editors[&id].dialogs.front(), Some(&EditorDialog::Message("failed to copy x".into())));
}

#[test]
fn pasted_images_are_copied_and_other_pasted_files_are_linked_in_place() {
    let (_app, f, _, page) = app_with_page("x\n");
    let picture = f.dir.path().join("photo.png");
    std::fs::write(&picture, b"png").unwrap();
    let pdf = f.dir.path().join("doc.pdf");
    std::fs::write(&pdf, b"pdf").unwrap();
    let opts = crate::markdown::images::ImageOptions::default();
    let md = crate::markdown::images::files_markdown(&page, "x\n", &[picture, pdf], &opts).unwrap();
    assert_eq!(md, vec!["![](Plan.assets/photo.png)".to_string(), "[doc.pdf](../doc.pdf)".to_string()]);
    assert!(f.doc_dir.join("Plan.assets").join("photo.png").is_file());
}

#[test]
fn dropped_attachment_is_copied_and_linked_without_overwriting_existing_files() {
    use crate::markdown::images::{ImageOptions, dropped_attachment_markdown, local_path};
    use crate::markdown::parse::Document;
    use pulldown_cmark::{Event, Tag};

    let (_app, f, _, page) = app_with_page("x\n");
    let source = f.dir.path().join("report [draft] #1.pdf");
    std::fs::write(&source, b"first").unwrap();
    let opts = ImageOptions { copy: false, folder: "images".into(), ..ImageOptions::default() };
    let md = dropped_attachment_markdown(&page, &source, &opts).unwrap();
    let assets = f.doc_dir.join("Plan.assets");
    let stored = assets.join(source.file_name().unwrap());
    assert_eq!(std::fs::read(&stored).unwrap(), b"first");
    let doc = Document::parse(&md);
    let destination = doc.events.iter().find_map(|(event, _)| match event {
        Event::Start(Tag::Link { dest_url, .. }) => local_path(&page, dest_url, None),
        _ => None,
    });
    assert_eq!(destination.as_deref(), Some(stored.as_path()));
    assert_eq!(dropped_attachment_markdown(&page, &stored, &opts).unwrap(), md);
    assert_eq!(std::fs::read_dir(&assets).unwrap().count(), 1);

    std::fs::write(&source, b"second").unwrap();
    let second = dropped_attachment_markdown(&page, &source, &opts).unwrap();
    assert!(second.ends_with("-1.pdf)"));
    assert_eq!(std::fs::read(assets.join("report [draft] #1-1.pdf")).unwrap(), b"second");
    assert_eq!(std::fs::read(&source).unwrap(), b"second");
    assert_eq!(std::fs::read(&stored).unwrap(), b"first");
}

#[test]
fn insert_link_takes_a_url_or_a_path_from_the_clipboard() {
    let (mut app, _f, _, _) = app_with_page("see docs and the report\n");
    let id = open_with_f1(&mut app);
    let set = |app: &mut App, text: &str| app.system_clipboard.lock().unwrap().write(text, None);
    // Ctrl+K alone changes nothing until the clipboard's text arrives.
    select(&mut app, id, "docs");
    press(&mut app, id, "k", Modifiers::CTRL);
    assert_eq!(page_text(&app, id), "see docs and the report\n");
    // A URL around the selection: the cursor after the link.
    set(&mut app, "https://example.com/docs\n");
    editor(&mut app, id, EditorMsg::LinkClipboard(Some("https://example.com/docs\n".into())));
    assert_eq!(page_text(&app, id), "see [docs](https://example.com/docs) and the report\n");
    typing(&mut app, id, "!");
    assert_eq!(page_text(&app, id), "see [docs](https://example.com/docs)! and the report\n");
    // A path copied as a path: without its quotes, with `/`.
    set(&mut app, "\"C:\\Work\\report.pdf\"");
    select(&mut app, id, "report");
    insert_link(&mut app, id);
    assert_eq!(page_text(&app, id), "see [docs](https://example.com/docs)! and the [report](C:/Work/report.pdf)\n");
    // Without a selection: the cursor in the empty link text.
    set(&mut app, "https://x.org");
    click_after(&mut app, id, "see");
    insert_link(&mut app, id);
    typing(&mut app, id, "x");
    assert!(page_text(&app, id).starts_with("see[x](https://x.org) [docs]"), "{}", page_text(&app, id));
    // Other text: an empty destination, as without a clipboard.
    set(&mut app, "just words");
    select(&mut app, id, "and");
    insert_link(&mut app, id);
    typing(&mut app, id, "u");
    assert!(page_text(&app, id).contains("! [and](u) the"), "{}", page_text(&app, id));
}

#[test]
fn insert_link_in_source_mode_takes_the_clipboard_url() {
    let (mut app, _f, _, _) = app_with_page("a word\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "a ");
    press(&mut app, id, "/", Modifiers::CTRL);
    assert!(app.editors[&id].source.is_some());
    app.system_clipboard.lock().unwrap().write("https://x.org", None);
    insert_link(&mut app, id);
    typing(&mut app, id, "x");
    assert_eq!(page_text(&app, id), "a [x](https://x.org)word\n");
}

/// Pastes `clip` with the cursor after `after` in `page`; the page then.
fn paste_after(page: &str, after: &str, clip: &str) -> String {
    let (mut app, _f, _, _) = app_with_page(page);
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, after);
    pasted(&mut app, id, clip, None, false);
    page_text(&app, id)
}

#[test]
fn several_lines_pasted_in_quotes_and_list_items_stay_in_them() {
    for (page, after, clip, expected) in [
        ("> a\n", "a", "b1\n\nb2", "> ab1\n>\n> b2\n"),
        // Text after the cursor stays in the quote, on the last line pasted.
        ("> ac\n", "a", "b1\n\nb2", "> ab1\n>\n> b2c\n"),
        ("> ac\n", "a", "b1\n", "> ab1\n> c\n"),
        ("> a\n", "a", "b1\nb2", "> ab1\n> b2\n"),
        ("> > a\n", "a", "b1\n\nb2", "> > ab1\n> >\n> > b2\n"),
        ("- a\n- z\n", "a", "b1\n\nb2", "- ab1\n\n  b2\n- z\n"),
        ("- ac\n", "a", "b1\n", "- ab1\n  c\n"),
        ("- [ ] a\n", "a", "b1\n\nb2", "- [ ] ab1\n\n  b2\n"),
        ("- p\n  - a\n", "a", "b1\n\nb2", "- p\n  - ab1\n\n    b2\n"),
        ("- a\n\n  c\n", "c", "b1\n\nb2", "- a\n\n  cb1\n\n  b2\n"),
        ("> 1. a\n", "a", "b1\n\nb2", "> 1. ab1\n>\n>    b2\n"),
        ("> # T\n", "T", "b1\n\nb2", "> # Tb1\n>\n> b2\n"),
        ("t[^n]\n\n[^n]: a\n", "[^n]: a", "b1\n\nb2", "t[^n]\n\n[^n]: ab1\n\n    b2\n"),
        // At the top level, the text goes in as it is.
        ("a\n", "a", "b1\n\nb2", "ab1\n\nb2\n"),
    ] {
        assert_eq!(paste_after(page, after, clip), expected, "{clip:?} after {after:?} in {page:?}");
    }
}

#[test]
fn html_and_files_inserted_in_a_quote_stay_in_it() {
    let (mut app, _f, _, _) = app_with_page("> a\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "a");
    pasted(&mut app, id, "b1\nb2", Some("<p>b1</p><p>b2</p>"), false);
    assert_eq!(page_text(&app, id), "> ab1\n>\n> b2\n");

    let (mut app, _f, _, _) = app_with_page("- a\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "a");
    editor(&mut app, id, EditorMsg::Inserted(Ok(vec!["![x](x.png)".into(), "![y](y.png)".into()])));
    assert_eq!(page_text(&app, id), "- a![x](x.png)\n  ![y](y.png)\n");
}

#[test]
fn several_lines_pasted_over_a_selection_in_a_quote_stay_in_it() {
    let (mut app, _f, _, _) = app_with_page("> aXc\n");
    let id = open_with_f1(&mut app);
    select(&mut app, id, "X");
    pasted(&mut app, id, "b1\n\nb2", None, false);
    assert_eq!(page_text(&app, id), "> ab1\n>\n> b2c\n");
}

/// A page with the blocks `from` to `to` selected.
fn with_blocks(page: &str, from: usize, to: usize) -> (App, Fixture, window::Id) {
    let (mut app, f, _, _) = app_with_page(page);
    let id = open_with_f1(&mut app);
    app.editors.get_mut(&id).unwrap().page.select_blocks(from, to);
    (app, f, id)
}

const QUOTE: &str = "> a\n>\n> b\n>\n> c\n\nz\n";

#[test]
fn pasting_or_typing_over_selected_blocks_keeps_their_quote() {
    for (page, from, to, expected) in [
        (QUOTE, 1, 2, "> a\n>\n> x\n>\n> y\n\nz\n"),
        (QUOTE, 0, 1, "> x\n>\n> y\n>\n> c\n\nz\n"),
        // Into the containers of the first selected block.
        (QUOTE, 2, 3, "> a\n>\n> b\n>\n> x\n>\n> y\n"),
        ("z\n\n> a\n>\n> b\n", 0, 1, "x\n\ny\n\n> b\n"),
        ("- a\n\n  b\n\n  c\n", 1, 2, "- a\n\n  x\n\n  y\n"),
    ] {
        let (mut app, _f, id) = with_blocks(page, from, to);
        pasted(&mut app, id, "x\n\ny", None, false);
        assert_eq!(page_text(&app, id), expected, "blocks {from}..={to} of {page:?}");
    }
    let (mut app, _f, id) = with_blocks(QUOTE, 1, 2);
    let event = crate::app::test_support::typing_event(Key::Character("x".into()), Modifiers::empty(), "x");
    send(&mut app, Message::Window(id, WindowEvent::Key(event)));
    assert_eq!(page_text(&app, id), "> a\n>\n> x\n\nz\n");
    typing(&mut app, id, "y");
    assert_eq!(page_text(&app, id), "> a\n>\n> xy\n\nz\n");
}

#[test]
fn deleting_selected_blocks_leaves_no_empty_quote_lines() {
    for (page, from, to, expected) in [
        (QUOTE, 0, 1, "> c\n\nz\n"),
        (QUOTE, 1, 1, "> a\n>\n> c\n\nz\n"),
        (QUOTE, 1, 2, "> a\n\nz\n"),
        (QUOTE, 2, 3, "> a\n>\n> b\n"),
        (QUOTE, 0, 2, "z\n"),
        ("z\n\n> a\n>\n> b\n", 1, 1, "z\n\n> b\n"),
        // Separate quotes stay separate.
        ("> a\n\nb\n\n> c\n", 1, 1, "> a\n\n> c\n"),
        ("> > a\n> >\n> > b\n>\n> c\n", 1, 1, "> > a\n>\n> c\n"),
        // The top level as before: blank rows before the blocks stay.
        ("a\n\n\n\nb\n\nc\n", 1, 1, "a\n\n\n\nc\n"),
    ] {
        let (mut app, _f, id) = with_blocks(page, from, to);
        press(&mut app, id, "x", Modifiers::CTRL);
        assert_eq!(page_text(&app, id), expected, "blocks {from}..={to} of {page:?}");
    }
}

#[test]
fn copying_leaves_out_the_prefixes_of_containers_partly_selected() {
    for (page, from, to, expected) in [
        (QUOTE, 0, 1, "a\n\nb"),
        (QUOTE, 1, 2, "b\n\nc"),
        (QUOTE, 0, 2, "> a\n>\n> b\n>\n> c"),
        (QUOTE, 2, 3, "c\n\nz"),
        (QUOTE, 0, 3, "> a\n>\n> b\n>\n> c\n\nz"),
        ("> a\n>\n> > b\n> >\n> > c\n", 1, 2, "> b\n>\n> c"),
        ("- a\n  - b\n  - c\n", 1, 2, "- b\n- c"),
        ("- a\n  - b\n    - c\n", 1, 2, "- b\n  - c"),
        ("- a\n\n  b\n\n  c\n", 1, 2, "b\n\nc"),
        ("- a\n\n  > b\n  >\n  > c\n", 1, 2, "> b\n>\n> c"),
    ] {
        let (mut app, _f, id) = with_blocks(page, from, to);
        press(&mut app, id, "c", Modifiers::CTRL);
        let copied = clipboard(&app);
        assert_eq!(copied.text.as_deref(), Some(expected), "blocks {from}..={to} of {page:?}");
        assert_eq!(copied.html, Some(crate::markdown::html::fragment(expected)));
        assert_eq!(page_text(&app, id), page);
    }
}

#[test]
fn copying_a_wrapped_line_leaves_out_its_prefixes() {
    for (page, selected, expected) in [
        ("> one\n> two\n", "one\n> two", "one\ntwo"),
        ("- one\n  two\n", "one\n  two", "one\ntwo"),
        ("> - one\n>   two\n", "one\n>   two", "one\ntwo"),
        ("one\ntwo\n", "one\ntwo", "one\ntwo"),
    ] {
        let (mut app, _f, _, _) = app_with_page(page);
        let id = open_with_f1(&mut app);
        select(&mut app, id, selected);
        press(&mut app, id, "c", Modifiers::CTRL);
        assert_eq!(clipboard(&app).text.as_deref(), Some(expected), "{page:?}");
    }
}

/// The text of the text editor of the active region.
fn shown(app: &App, id: window::Id) -> String {
    app.editors[&id].page.active().and_then(|a| a.content()).map(|c| c.text()).unwrap_or_default()
}

#[test]
fn math_and_html_blocks_in_containers_are_edited_without_prefixes() {
    for (page, after, body, expected) in [
        ("> $$\n> x\n> $$\n", "x", "$$\nx\n$$", "> $$\n> x\n> y\n> $$\n"),
        ("> <div>\n> x\n> </div>\n", "x", "<div>\nx\n</div>", "> <div>\n> x\n> y\n> </div>\n"),
        ("- a\n\n  $$\n  x\n  $$\n", "x", "$$\nx\n$$", "- a\n\n  $$\n  x\n  y\n  $$\n"),
        ("$$\nx\n$$\n", "x", "$$\nx\n$$", "$$\nx\ny\n$$\n"),
    ] {
        let (mut app, _f, _, _) = app_with_page(page);
        let id = open_with_f1(&mut app);
        click_after(&mut app, id, after);
        assert_eq!(shown(&app, id), body, "{page:?}");
        pasted(&mut app, id, "\ny", None, false);
        assert_eq!(page_text(&app, id), expected, "{page:?}");
        assert_eq!(shown(&app, id), body.replace('x', "x\ny"), "{page:?}");
        // What is selected in it is copied without the prefixes too.
        press(&mut app, id, "a", Modifiers::CTRL);
        editor(&mut app, id, EditorMsg::Action(Action::SelectAll));
        press(&mut app, id, "c", Modifiers::CTRL);
        assert_eq!(clipboard(&app).text, Some(body.replace('x', "x\ny")), "{page:?}");
    }
}

#[test]
fn several_lines_pasted_into_a_paragraph_emptied_in_a_quote_stay_in_it() {
    let (mut app, _f, _, _) = app_with_page("> a\n>\n> b\n>\n> c\n");
    let id = open_with_f1(&mut app);
    select(&mut app, id, "b");
    editor(&mut app, id, EditorMsg::Bind(Bind::Delete));
    pasted(&mut app, id, "x\n\ny", None, false);
    assert_eq!(page_text(&app, id), "> a\n>\n> x\n>\n> y\n>\n> c\n");
}

#[test]
fn pasted_block_elements_are_blocks_of_their_own() {
    let list = "- i1\n- i2";
    let code = "```\nk\n\nm\n```";
    for (page, after, clip, expected) in [
        ("ac\n", "a", list, "a\n\n- i1\n- i2\n\nc\n"),
        ("a\n", "a", list, "a\n\n- i1\n- i2\n"),
        ("> ac\n", "a", "- i", "> a\n>\n> - i\n>\n> c\n"),
        // A paragraph first or last joins the text on its side.
        ("ac\n", "a", "# H\n\nbody", "a\n\n# H\n\nbodyc\n"),
        ("ac\n", "a", "x\n\n- i", "ax\n\n- i\n\nc\n"),
        ("# ac\n", "a", "- x", "# a\n\n- x\n\nc\n"),
        ("# abc\n", "# ", "- x", "- x\n\n# abc\n"),
        ("> a\n", "a", "> q", "> a\n>\n> > q\n"),
        ("a\n", "a", "---", "a\n\n---\n"),
        // What follows on the next line stays apart too.
        ("# T\nbody\n", "T", "- x", "# T\n\n- x\n\nbody\n"),
        // At the end of a line of a wrapped paragraph.
        ("> a\n> b\n", "a", "- x", "> a\n>\n> - x\n>\n> b\n"),
        // In a list item, other blocks go inside it.
        ("- ac\n", "a", code, "- a\n  ```\n  k\n\n  m\n  ```\n  c\n"),
        ("- a\n\n  bd\n", "b", "- x", "- a\n\n  b\n\n  - x\n\n  d\n"),
        // Text that only looks like a marker.
        ("ac\n", "a", "-", "a-c\n"),
        ("ac\n", "a", "#", "a#c\n"),
        ("ac\n", "a", "1984. A year", "a1984. A yearc\n"),
    ] {
        assert_eq!(paste_after(page, after, clip), expected, "{clip:?} after {after:?} in {page:?}");
    }
}

#[test]
fn list_items_pasted_into_a_list_item_join_its_list() {
    let items = "- x\n- y";
    for (page, after, clip, expected) in [
        ("- a\n", "a", items, "- a\n- x\n- y\n"),
        ("- ac\n", "a", "- x", "- a\n- x\n- c\n"),
        ("- abc\n", "- ", "- x", "- x\n- abc\n"),
        ("- [x] ac\n", "a", "- x", "- [x] a\n- x\n- [x] c\n"),
        ("- p\n  - a\n", "- a", items, "- p\n  - a\n  - x\n  - y\n"),
        // Before the nested items, as nested items.
        ("- a\n  - c\n", "a", "- x", "- a\n  - x\n  - c\n"),
        // Their own nesting stays.
        ("- a\n", "a", "  - x\n    - y", "- a\n- x\n  - y\n"),
        ("> - a\n", "a", items, "> - a\n> - x\n> - y\n"),
        // A single ordered line other than 1 is text.
        ("1. ac\n", "a", "2. x", "1. a2. xc\n"),
    ] {
        assert_eq!(paste_after(page, after, clip), expected, "{clip:?} after {after:?} in {page:?}");
    }
}

#[test]
fn list_items_pasted_into_an_empty_item_replace_it() {
    let (mut app, _f, _, _) = app_with_page("- a\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "a");
    editor(&mut app, id, EditorMsg::Bind(Bind::Enter));
    pasted(&mut app, id, "- x\n- y", None, false);
    assert_eq!(page_text(&app, id), "- a\n- x\n- y\n");
    // One undo takes the paste back.
    press(&mut app, id, "z", Modifiers::CTRL);
    assert_eq!(page_text(&app, id), "- a\n- \n");
}

#[test]
fn a_selection_is_replaced_by_pasted_blocks_and_plain_paste_stays_inline() {
    let (mut app, _f, _, _) = app_with_page("aXc\n");
    let id = open_with_f1(&mut app);
    select(&mut app, id, "X");
    pasted(&mut app, id, "- i", None, false);
    assert_eq!(page_text(&app, id), "a\n\n- i\n\nc\n");

    let (mut app, _f, _, _) = app_with_page("ac\n");
    let id = open_with_f1(&mut app);
    click_after(&mut app, id, "a");
    pasted(&mut app, id, "- i", None, true);
    assert_eq!(page_text(&app, id), "a- ic\n");
}

#[test]
fn pasted_blocks_do_not_cut_off_the_markup_around_the_text() {
    for (page, after, clip, expected) in [
        ("**ab**\n", "ab", "- x", "**ab**\n\n- x\n"),
        ("**ab** c\n", "**", "- x", "- x\n\n**ab** c\n"),
        ("a [b](u)\n", "[b", "- x", "a [b](u)\n\n- x\n"),
        ("abc\n===\n", "abc", "- x", "abc\n===\n\n- x\n"),
        ("# abc #\n", "abc", "- x", "# abc #\n\n- x\n"),
        ("- **ab**\n", "ab", "- x", "- **ab**\n- x\n"),
    ] {
        assert_eq!(paste_after(page, after, clip), expected, "{clip:?} after {after:?} in {page:?}");
    }
}

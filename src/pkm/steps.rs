//! The items under a page's `### Next Steps` heading: finding them, with the
//! notes below them, and changing them in the page.
//!
//! The items are read here for the Next Steps refresh and for the Tasks view
//! alike. A change touches only the lines concerned: it works on the text as
//! it is in the file, every line with its own ending, and says what it did
//! ([`PageChange`]), so that it can be taken back - also in a page edited
//! elsewhere meanwhile.
//!
//! A change decodes nothing but UTF-8 and adds no byte-order mark, unlike
//! `markdown::page::write_page`. The inverse of a `PageChange` finds its
//! place by the neighbouring items.

use super::front;
use crate::markdown::page::{self, strip_bom};
use crate::paths;
use std::ops::Range;
use std::path::{Path, PathBuf};

const NEXT_STEPS_HEADING: &str = "### Next Steps";
// "* " / "- " plus at least 2 more characters, so "* x" isn't a list item.
const MIN_LIST_ITEM_LENGTH: usize = 3;

/// An item of a page's Next Steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// Without the list marker.
    pub text: String,
    /// The lines indented below it, as they are in the page.
    pub notes: Vec<String>,
}

/// A change of one item in a page's Next Steps, as it was made: what is needed
/// to repeat it, or to take it back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageChange {
    /// The item and its notes were taken out.
    Removed(Lines),
    /// The item (and its notes) were put in.
    Inserted(Lines),
    /// The item's text was changed.
    Replaced { from: String, to: String },
    /// A key of the page's front matter was set (None: not there, or removed).
    Front { key: String, from: Option<String>, to: Option<String> },
}

/// Changes of one page, in the order they are made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageEdit {
    pub file: PathBuf,
    pub changes: Vec<PageChange>,
}

impl PageEdit {
    /// The changes that take these back.
    pub fn inverse(&self) -> PageEdit {
        PageEdit { file: self.file.clone(), changes: self.changes.iter().rev().map(PageChange::inverse).collect() }
    }
}

/// The lines of an item with its notes, and where they were among the others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lines {
    item: String,
    /// As in the file, with their line endings.
    raw: String,
    /// How many lines below the heading they start.
    at: usize,
    /// The items before and after them.
    previous: Option<String>,
    next: Option<String>,
}

/// Why a change can't be made to a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CannotChange {
    /// The Next Steps don't have the item (any more).
    NoItem,
    /// The page has no Next Steps heading.
    NoHeading,
    /// The front matter doesn't have the value it had when the change was made.
    Front,
}

/// The Next Steps items of a page's text; none without the heading.
pub fn read(text: &str) -> Vec<Step> {
    let Some(section) = Section::of(text) else { return Vec::new() };
    let step = |b: &Block| Step {
        text: text[b.text.clone()].to_string(),
        notes: section.lines[b.lines.start + 1..b.lines.end].iter().map(|l| text[l.content()].to_string()).collect(),
    };
    section.items.iter().map(step).collect()
}

/// Whether `text` can be the text of an item: one line, long enough to be
/// read as an item.
pub fn is_item_text(text: &str) -> bool {
    !text.contains(['\n', '\r']) && is_list_item(&format!("* {text}"))
}

fn is_list_item(line: &str) -> bool {
    (line.starts_with("* ") || line.starts_with("- ")) && line.encode_utf16().count() > MIN_LIST_ITEM_LENGTH
}

/// A line of a text: where it starts, where its content ends and where it
/// ends with its line ending.
#[derive(Debug, Clone, Copy)]
struct Line {
    start: usize,
    content_end: usize,
    end: usize,
}

impl Line {
    fn content(self) -> Range<usize> {
        self.start..self.content_end
    }
}

/// The lines of `text`, split as `str::lines` does.
fn lines(text: &str) -> Vec<Line> {
    let mut start = 0;
    text.split_inclusive('\n')
        .map(|raw| {
            let content = raw.strip_suffix('\n').map_or(raw, |l| l.strip_suffix('\r').unwrap_or(l));
            let line = Line { start, content_end: start + content.len(), end: start + raw.len() };
            start = line.end;
            line
        })
        .collect()
}

/// An item: its lines (with its notes) among those of the section, and the
/// place of its text.
#[derive(Debug, Clone)]
struct Block {
    lines: Range<usize>,
    text: Range<usize>,
}

/// The lines between the Next Steps heading and the next one.
struct Section<'a> {
    text: &'a str,
    heading: Line,
    lines: Vec<Line>,
    items: Vec<Block>,
}

impl<'a> Section<'a> {
    fn of(text: &'a str) -> Option<Section<'a>> {
        let all = lines(text);
        let heading = all.iter().position(|l| text[l.content()] == *NEXT_STEPS_HEADING)?;
        let lines: Vec<Line> =
            all[heading + 1..].iter().copied().take_while(|l| !text[l.content()].starts_with('#')).collect();
        let mut items = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            if !is_list_item(&text[line.content()]) {
                continue;
            }
            // The notes: indented lines and the blank ones between them.
            let mut end = i + 1;
            for (j, below) in lines.iter().enumerate().skip(i + 1) {
                let below = &text[below.content()];
                if below.trim().is_empty() {
                    continue;
                }
                if !below.starts_with([' ', '\t']) {
                    break;
                }
                end = j + 1;
            }
            items.push(Block { lines: i..end, text: line.start + 2..line.content_end });
        }
        Some(Section { text, heading: all[heading], lines, items })
    }

    fn find(&self, item: &str) -> Option<usize> {
        self.items.iter().position(|b| self.text[b.text.clone()] == *item)
    }

    fn item_text(&self, index: usize) -> Option<String> {
        self.items.get(index).map(|b| self.text[b.text.clone()].to_string())
    }

    /// Where the line `index` of the section starts (its end, past the last one).
    fn offset(&self, index: usize) -> usize {
        match self.lines.get(index) {
            Some(line) => line.start,
            None => self.lines.last().map_or(self.heading.end, |l| l.end),
        }
    }

    /// The line the lines taken from a page go to: where they were, if the
    /// items around that place are still those; else before the item that
    /// followed them, else after the one before them, else above the first.
    fn place(&self, gone: &Lines) -> usize {
        let after = self.items.iter().take_while(|b| b.lines.start < gone.at).count();
        let around = (after.checked_sub(1).and_then(|i| self.item_text(i)), self.item_text(after));
        let outside_notes = after == 0 || self.items[after - 1].lines.end <= gone.at;
        if gone.at <= self.lines.len() && outside_notes && around == (gone.previous.clone(), gone.next.clone()) {
            return gone.at;
        }
        let find = |item: &Option<String>| item.as_ref().and_then(|i| self.find(i));
        if let Some(next) = find(&gone.next) {
            self.items[next].lines.start
        } else if let Some(previous) = find(&gone.previous) {
            self.items[previous].lines.end
        } else {
            self.items.first().map_or(gone.at.min(self.lines.len()), |b| b.lines.start)
        }
    }

    /// The line ending used around the line `index`.
    fn ending(&self, index: usize) -> &'static str {
        let near = [self.lines.get(index), index.checked_sub(1).and_then(|i| self.lines.get(i)), Some(&self.heading)];
        let endings = near.into_iter().flatten().map(|l| &self.text[l.content_end..l.end]);
        match endings.into_iter().find(|e| !e.is_empty()) {
            Some("\r\n") => "\r\n",
            _ => "\n",
        }
    }
}

impl PageChange {
    /// Taking the item `item` out, with its notes.
    pub fn remove(item: &str) -> PageChange {
        PageChange::Removed(Lines { item: item.into(), raw: String::new(), at: 0, previous: None, next: None })
    }

    /// Changing the text of the item `from` to `to`.
    pub fn replace(from: &str, to: &str) -> PageChange {
        PageChange::Replaced { from: from.into(), to: to.into() }
    }

    /// Setting `key` in the front matter from the value `from` it has to `to`.
    pub fn front(key: &str, from: Option<&str>, to: Option<&str>) -> PageChange {
        PageChange::Front { key: key.into(), from: from.map(Into::into), to: to.map(Into::into) }
    }

    /// Putting a new item above the first one of `text`, with its marker.
    pub fn insert_first(text: &str, item: &str) -> Result<PageChange, CannotChange> {
        let section = Section::of(text).ok_or(CannotChange::NoHeading)?;
        let at = section.items.first().map_or(section.lines.len(), |b| b.lines.start);
        let marker = section.items.first().map_or("* ", |b| &text[b.text.start - 2..b.text.start]);
        let raw = format!("{marker}{item}{}", section.ending(at));
        Ok(PageChange::Inserted(Lines { item: item.into(), raw, at, previous: None, next: section.item_text(0) }))
    }

    /// The change that takes this one back.
    pub fn inverse(&self) -> PageChange {
        match self.clone() {
            PageChange::Removed(lines) => PageChange::Inserted(lines),
            PageChange::Inserted(lines) => PageChange::Removed(lines),
            PageChange::Replaced { from, to } => PageChange::Replaced { from: to, to: from },
            PageChange::Front { key, from, to } => PageChange::Front { key, from: to, to: from },
        }
    }

    /// The item as it is before the change (as it will be, for a new one).
    pub fn item(&self) -> &str {
        match self {
            PageChange::Removed(lines) | PageChange::Inserted(lines) => &lines.item,
            PageChange::Replaced { from, .. } => from,
            PageChange::Front { key, .. } => key,
        }
    }

    /// Makes the change in `text`: the new text, and the change as it was made there.
    pub fn apply(&self, text: &str) -> Result<(String, PageChange), CannotChange> {
        if let PageChange::Front { key, from, to } = self {
            let current = front::get(text, key);
            // What is there already is as good as what is wanted.
            if current != *from && current != *to {
                return Err(CannotChange::Front);
            }
            return Ok((front::set(text, key, to.as_deref()), self.clone()));
        }
        let section = Section::of(text).ok_or(CannotChange::NoHeading)?;
        match self {
            PageChange::Removed(Lines { item, .. }) => {
                let index = section.find(item).ok_or(CannotChange::NoItem)?;
                let block = section.items[index].lines.clone();
                let bytes = section.offset(block.start)..section.offset(block.end);
                let gone = Lines {
                    item: item.clone(),
                    raw: text[bytes.clone()].to_string(),
                    at: block.start,
                    previous: index.checked_sub(1).and_then(|i| section.item_text(i)),
                    next: section.item_text(index + 1),
                };
                Ok((text[..bytes.start].to_string() + &text[bytes.end..], PageChange::Removed(gone)))
            }
            PageChange::Inserted(lines) => {
                let at = section.place(lines);
                let offset = section.offset(at);
                let (before, after) = text.split_at(offset);
                let ending = section.ending(at);
                // A line before or after that has no ending yet gets one.
                let start = if before.is_empty() || before.ends_with('\n') { "" } else { ending };
                let end = if lines.raw.ends_with('\n') || after.is_empty() { "" } else { ending };
                let put = Lines { at, ..lines.clone() };
                Ok((format!("{before}{start}{}{end}{after}", lines.raw), PageChange::Inserted(put)))
            }
            PageChange::Replaced { from, to } => {
                let index = section.find(from).ok_or(CannotChange::NoItem)?;
                let place = section.items[index].text.clone();
                Ok((format!("{}{to}{}", &text[..place.start], &text[place.end..]), self.clone()))
            }
            PageChange::Front { .. } => unreachable!("made above"),
        }
    }
}

/// Makes the changes `changes` gives for its text in the page `file` inside
/// `doc_dir`, all of them or none, replacing the file at once. Returns the
/// page's items after them and the changes as they were made.
pub fn change_page(
    file: &Path,
    doc_dir: &Path,
    changes: impl FnOnce(&str) -> Result<Vec<PageChange>, CannotChange>,
) -> Result<(Vec<Step>, Vec<PageChange>), String> {
    let name = paths::file_stem(file);
    let failed = |e: std::io::Error| format!("failed to save {name}: {e}");
    let path = paths::resolve_inside(file, doc_dir).map_err(failed)?;
    // Replacing the file would not need it to be writable.
    let permissions =
        std::fs::OpenOptions::new().write(true).open(&path).and_then(|f| f.metadata()).map_err(failed)?.permissions();
    let original = String::from_utf8(std::fs::read(&path).map_err(failed)?)
        .map_err(|_| format!("failed to open {name}: not a UTF-8 text file"))?;
    let mut text = strip_bom(&original).to_string();
    let mark = &original[..original.len() - text.len()];
    let mut made = Vec::new();
    for change in changes(&text).map_err(|_| format!("{name} has no Next Steps heading."))? {
        let (changed, done) = change.apply(&text).map_err(|e| match e {
            CannotChange::NoItem => format!("{name} no longer lists the task: {}", change.item()),
            CannotChange::NoHeading => format!("{name} has no Next Steps heading for the task: {}", change.item()),
            CannotChange::Front => format!("{name} has another {} than the task had.", change.item()),
        })?;
        text = changed;
        made.push(done);
    }
    page::stage(&path, format!("{mark}{text}").as_bytes(), permissions)
        .and_then(|staged| staged.persist(&path).map_err(|e| e.error))
        .map_err(failed)?;
    Ok((read(&text), made))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "[assets](P.assets)\n\n## Contents\n\n### Next Steps\n\n* step A\n  * ask Bob first\n\n  and then Carol\n- step B\n* x\n* step C\n\n### Other\n\n* step A\n";

    fn texts(text: &str) -> Vec<String> {
        read(text).into_iter().map(|s| s.text).collect()
    }

    fn apply(change: &PageChange, text: &str) -> (String, PageChange) {
        change.apply(text).unwrap()
    }

    #[test]
    fn items_have_the_lines_indented_below_them_as_notes() {
        let steps = read(PAGE);
        assert_eq!(texts(PAGE), ["step A", "step B", "step C"]);
        assert_eq!(steps[0].notes, ["  * ask Bob first", "", "  and then Carol"]);
        assert!(steps[1].notes.is_empty() && steps[2].notes.is_empty());
    }

    #[test]
    fn notes_end_at_text_that_is_not_indented_and_leave_the_blank_lines_after_them() {
        let text = "### Next Steps\r\n* step A\r\n\tnote\r\n \t \r\nplain\r\n  not a note\r\n* step B\r\n";
        let steps = read(text);
        assert_eq!(steps[0].notes, ["\tnote"]);
        assert_eq!(steps[1].text, "step B");
    }

    #[test]
    fn no_heading_no_items() {
        assert!(read("* step A\n").is_empty());
        assert!(read("#### Next Steps\n* step A\n").is_empty());
    }

    #[test]
    fn removing_takes_the_item_and_its_notes_only() {
        let (text, _) = apply(&PageChange::remove("step A"), PAGE);
        assert_eq!(text, PAGE.replacen("* step A\n  * ask Bob first\n\n  and then Carol\n", "", 1));
    }

    #[test]
    fn line_endings_and_the_end_of_the_file_stay() {
        for (text, expected) in [
            ("a\r\n### Next Steps\r\n* aa\r\n* bb\r\nrest", "a\r\n### Next Steps\r\n* bb\r\nrest"),
            ("a\r\n### Next Steps\n* aa\r\n* bb\n", "a\r\n### Next Steps\n* bb\n"),
            ("### Next Steps\n* bb\n* aa", "### Next Steps\n* bb\n"),
        ] {
            let (changed, done) = apply(&PageChange::remove("aa"), text);
            assert_eq!(changed, expected);
            assert_eq!(apply(&done.inverse(), &changed).0, text);
        }
    }

    #[test]
    fn replacing_keeps_the_marker_the_notes_and_the_ending() {
        let text = "### Next Steps\r\n- step A\r\n  note\r\n* step B";
        let (changed, done) = apply(&PageChange::replace("step A", "step A with Bob"), text);
        assert_eq!(changed, "### Next Steps\r\n- step A with Bob\r\n  note\r\n* step B");
        assert_eq!(apply(&done.inverse(), &changed).0, text);
        let (changed, _) = apply(&PageChange::replace("step B", "last"), text);
        assert_eq!(changed, "### Next Steps\r\n- step A\r\n  note\r\n* last");
    }

    #[test]
    fn front_matter_changes_are_made_and_taken_back() {
        let text = "---\r\nstatus: open\r\n---\r\n[assets](P.assets)\r\n";
        let done = PageChange::front("status", Some("open"), Some("done"));
        let (changed, made) = apply(&done, text);
        assert_eq!(changed, "---\r\nstatus: done\r\n---\r\n[assets](P.assets)\r\n");
        let (back, _) = apply(&made.inverse(), &changed);
        assert_eq!(back, text);
        // A key that was not there goes in, and out again.
        let date = PageChange::front("done", None, Some("26/12/25"));
        let (changed, made) = apply(&date, text);
        assert_eq!(changed, "---\r\nstatus: open\r\ndone: 26/12/25\r\n---\r\n[assets](P.assets)\r\n");
        assert_eq!(apply(&made.inverse(), &changed).0, text);
        // Another value than it had stops the change; the same as wanted is no problem.
        assert_eq!(done.apply("---\nstatus: cancelled\n---\n"), Err(CannotChange::Front));
        assert_eq!(apply(&done, "---\nstatus: done\n---\n").0, "---\nstatus: done\n---\n");
        assert_eq!(done.apply("text"), Err(CannotChange::Front));
    }

    #[test]
    fn a_new_item_goes_above_the_first_with_its_marker_and_ending() {
        let text = "### Next Steps\r\n\r\n- step A\r\n* step B\r\n";
        let change = PageChange::insert_first(text, "step 0").unwrap();
        let (changed, done) = apply(&change, text);
        assert_eq!(changed, "### Next Steps\r\n\r\n- step 0\r\n- step A\r\n* step B\r\n");
        assert_eq!(apply(&done.inverse(), &changed).0, text);
        // Above the only line, which has no ending of its own.
        let text = "### Next Steps\n* aa";
        let (changed, _) = apply(&PageChange::insert_first(text, "bb").unwrap(), text);
        assert_eq!(changed, "### Next Steps\n* bb\n* aa");
    }

    #[test]
    fn a_change_to_an_item_that_is_gone_is_refused() {
        assert_eq!(PageChange::remove("step D").apply(PAGE), Err(CannotChange::NoItem));
        assert_eq!(PageChange::replace("step D", "step E").apply(PAGE), Err(CannotChange::NoItem));
        // `x` is too short to be an item.
        assert_eq!(PageChange::remove("x").apply(PAGE), Err(CannotChange::NoItem));
    }

    #[test]
    fn an_item_goes_back_to_its_place_in_a_page_edited_meanwhile() {
        let text = "### Next Steps\n\n* aa\n* bb\n* cc\n\n## Journal\n";
        let (removed, done) = apply(&PageChange::remove("bb"), text);
        let back = done.inverse();
        // Elsewhere, above and below.
        let edited = format!("new first line\n{removed}and more\n");
        assert_eq!(apply(&back, &edited).0, format!("new first line\n{text}and more\n"));
        // Before the item that followed it, wherever that is now.
        let edited = removed.replace("* aa\n", "").replace("* cc\n", "* dd\n* cc\n");
        assert_eq!(texts(&apply(&back, &edited).0), ["dd", "bb", "cc"]);
        // After the one before it.
        let edited = removed.replace("* cc\n", "* dd\n").replace("* aa\n", "* aa\n  note\n");
        assert_eq!(texts(&apply(&back, &edited).0), ["aa", "bb", "dd"]);
        assert_eq!(read(&apply(&back, &edited).0)[0].notes, ["  note"]);
        // At the top when both are gone, above the items there are.
        let edited = removed.replace("* aa\n* cc\n", "* dd\n* ee\n");
        assert_eq!(texts(&apply(&back, &edited).0), ["bb", "dd", "ee"]);
    }

    #[test]
    fn the_only_item_goes_back_where_it_was() {
        let text = "### Next Steps\n\n* aa\n\n## Journal\n";
        let (removed, done) = apply(&PageChange::remove("aa"), text);
        assert_eq!(removed, "### Next Steps\n\n\n## Journal\n");
        assert_eq!(apply(&done.inverse(), &removed).0, text);
        // Never out of the section, however short it became.
        let (back, _) = apply(&done.inverse(), "### Next Steps\n## Journal\n");
        assert_eq!(back, "### Next Steps\n* aa\n## Journal\n");
        let (back, _) = apply(&done.inverse(), "### Next Steps");
        assert_eq!(back, "### Next Steps\n* aa\n");
    }

    #[test]
    fn nothing_goes_back_without_the_heading() {
        let (removed, done) = apply(&PageChange::remove("step B"), PAGE);
        let edited = removed.replace("### Next Steps", "### Later");
        assert_eq!(done.inverse().apply(&edited), Err(CannotChange::NoHeading));
    }

    #[test]
    fn a_removal_repeated_takes_the_notes_there_are_then() {
        let text = "### Next Steps\n* aa\n* bb\n";
        let (removed, done) = apply(&PageChange::remove("aa"), text);
        let (back, undone) = apply(&done.inverse(), &removed);
        let edited = back.replace("* aa\n", "* aa\n  note\n");
        let (again, done) = apply(&undone.inverse(), &edited);
        assert_eq!(again, removed);
        assert_eq!(apply(&done.inverse(), &again).0, edited);
    }

    #[test]
    fn item_texts_have_two_characters() {
        assert!(is_item_text("ab") && is_item_text("支払"));
        assert!(!is_item_text("a") && !is_item_text(""));
        // Nothing that would end the line.
        assert!(!is_item_text("ab\ncd"));
    }

    mod files {
        use super::*;

        fn page(bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("P.md");
            std::fs::write(&file, bytes).unwrap();
            (dir, file)
        }

        fn remove(file: &Path, dir: &Path, item: &str) -> Result<(Vec<Step>, Vec<PageChange>), String> {
            change_page(file, dir, |_| Ok(vec![PageChange::remove(item)]))
        }

        #[test]
        fn the_byte_order_mark_stays_or_stays_away() {
            for bom in ["", "\u{feff}"] {
                let (dir, file) = page(format!("{bom}### Next Steps\r\n* aa\r\n* bb\r\n").as_bytes());
                let (steps, changes) = remove(&file, dir.path(), "aa").unwrap();
                assert_eq!(steps.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["bb"]);
                assert_eq!(changes.len(), 1);
                assert_eq!(std::fs::read_to_string(&file).unwrap(), format!("{bom}### Next Steps\r\n* bb\r\n"));
            }
        }

        #[test]
        fn several_changes_are_made_together_or_not_at_all() {
            let text = "### Next Steps\n* aa\n* bb\n* cc\n";
            let (dir, file) = page(text.as_bytes());
            let both =
                |second: &'static str| move |_: &str| Ok(vec![PageChange::remove("aa"), PageChange::remove(second)]);
            let error = change_page(&file, dir.path(), both("dd")).unwrap_err();
            assert_eq!(error, "P no longer lists the task: dd");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
            change_page(&file, dir.path(), both("cc")).unwrap();
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "### Next Steps\n* bb\n");
        }

        #[test]
        fn a_read_only_page_is_not_replaced() {
            let (dir, file) = page(b"### Next Steps\n* aa\n");
            let mut permissions = std::fs::metadata(&file).unwrap().permissions();
            permissions.set_readonly(true);
            std::fs::set_permissions(&file, permissions.clone()).unwrap();
            assert!(remove(&file, dir.path(), "aa").is_err());
            assert_eq!(std::fs::read(&file).unwrap(), b"### Next Steps\n* aa\n");
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "no temporary file is left");
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(false);
            std::fs::set_permissions(&file, permissions).unwrap();
        }

        #[test]
        fn a_page_outside_the_document_directory_is_not_changed() {
            let (_outside, file) = page(b"### Next Steps\n* aa\n");
            let docs = tempfile::tempdir().unwrap();
            assert!(remove(&file, docs.path(), "aa").is_err());
            #[cfg(unix)]
            {
                let link = docs.path().join("P.md");
                std::os::unix::fs::symlink(&file, &link).unwrap();
                assert!(remove(&link, docs.path(), "aa").is_err());
            }
            assert_eq!(std::fs::read(&file).unwrap(), b"### Next Steps\n* aa\n");
        }

        #[test]
        fn a_file_that_is_not_utf8_is_not_changed() {
            let (dir, file) = page(&[b'#', 0x93, 0xfa]);
            assert!(remove(&file, dir.path(), "aa").is_err());
            assert_eq!(std::fs::read(&file).unwrap(), [b'#', 0x93, 0xfa]);
        }
    }

    proptest::proptest! {
        /// Whatever the page: a removal takes lines out and nothing else, and
        /// its inverse gives the page as it was.
        #[test]
        fn any_removal_can_be_taken_back(
            lines in proptest::collection::vec((0usize..8, 0usize..2), 0..24),
            last_ending in proptest::bool::ANY,
            pick in 0usize..24,
        ) {
            let kinds = ["* aa", "- bb", "* cc", "  note", "", "text", "## Head", "\t* dd"];
            let mut text = String::from("intro\n### Next Steps\r\n");
            for (i, (kind, ending)) in lines.iter().enumerate() {
                text.push_str(kinds[*kind]);
                // Every item has a text of its own.
                if matches!(kind, 0..=2) { text.push_str(&i.to_string()); }
                if i + 1 < lines.len() || last_ending { text.push_str(["\n", "\r\n"][*ending]); }
            }
            let steps = read(&text);
            proptest::prop_assume!(!steps.is_empty());
            let step = &steps[pick % steps.len()];
            let (removed, done) = PageChange::remove(&step.text).apply(&text).unwrap();
            let PageChange::Removed(gone) = &done else { panic!() };
            proptest::prop_assert_eq!(text.replacen(&gone.raw, "", 1), removed.clone());
            proptest::prop_assert_eq!(gone.raw.lines().count(), 1 + step.notes.len());
            proptest::prop_assert_eq!(done.inverse().apply(&removed).unwrap().0, text);
        }
    }
}

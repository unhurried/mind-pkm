//! Task pages: pages whose front matter has a `status`.
//!
//! ```text
//! ---
//! status: open        # open / done / cancelled
//! due: 26/12/20       # optional
//! done: 26/12/25      # when it was completed or cancelled; set by the app
//! ---
//! ```
//!
//! A page is made a task when it is created (or by Make Task) and never made
//! an ordinary page again; the page is the original of its state, the map
//! only holds its node.
//!
//! The nodes of a task page, which link it and are named like it, are how the
//! Tasks view finds it (the `task_pages` of `next_steps::compute`). It always
//! has one outside ToDo, below a page node or `root > Tasks`; a node in ToDo
//! is only a reference. Opening a task page in an editor runs `open_journal`
//! before the page is read (`App::try_open_in_editor`); a failure there is
//! only logged.
//!
//! A page converted or made leaves its file when that is undone.

use super::steps::PageChange;
use super::{DATE_FORMAT, due_date_of, front};
use chrono::NaiveDate;

pub const STATUS_KEY: &str = "status";
pub const DUE_KEY: &str = "due";
pub const DONE_KEY: &str = "done";
const JOURNAL_HEADING: &str = "## Journal";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    Open,
    Done,
    Cancelled,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Open => "open",
            Status::Done => "done",
            Status::Cancelled => "cancelled",
        }
    }

    /// A status as written; anything else counts as open, so that a page
    /// written by hand is not lost from the lists.
    pub fn parse(text: &str) -> Status {
        match text.trim().to_lowercase().as_str() {
            "done" => Status::Done,
            "cancelled" | "canceled" => Status::Cancelled,
            _ => Status::Open,
        }
    }

    pub fn is_open(self) -> bool {
        self == Status::Open
    }
}

/// What a task page says about itself.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskState {
    pub status: Status,
    /// The due date as written and as a date.
    pub due: Option<(String, NaiveDate)>,
}

/// The state of the page, None when it is no task page.
pub fn read(text: &str) -> Option<TaskState> {
    let status = Status::parse(&front::get(text, STATUS_KEY)?);
    let due = front::get(text, DUE_KEY).and_then(|written| due_date_of(&written).map(|date| (written, date)));
    Some(TaskState { status, due })
}

/// The date as written in a page.
pub fn written(date: NaiveDate) -> String {
    date.format(DATE_FORMAT).to_string()
}

/// The changes of a page's text that give the task `status`, with the day it
/// was completed or cancelled (and none when it is open again).
pub fn status_changes(text: &str, status: Status, today: NaiveDate) -> Vec<PageChange> {
    let (from, done) = (front::get(text, STATUS_KEY), front::get(text, DONE_KEY));
    let day = (!status.is_open()).then(|| written(today));
    let mut changes = vec![PageChange::front(STATUS_KEY, from.as_deref(), Some(status.as_str()))];
    if done != day {
        changes.push(PageChange::front(DONE_KEY, done.as_deref(), day.as_deref()));
    }
    changes
}

/// The change of a page's text that gives the task the due date (none removes it).
pub fn due_changes(text: &str, due: Option<NaiveDate>) -> Vec<PageChange> {
    let from = front::get(text, DUE_KEY);
    vec![PageChange::front(DUE_KEY, from.as_deref(), due.map(written).as_deref())]
}

/// The notes of a task (lines with their depth) put in front of the page's
/// `## Journal` heading, or at its end without one.
pub fn with_notes(text: &str, notes: &[(usize, String)]) -> String {
    if notes.is_empty() {
        return text.to_string();
    }
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block: String = notes.iter().map(|(depth, line)| format!("{}* {line}{eol}", "  ".repeat(*depth))).collect();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if line.trim_end() == JOURNAL_HEADING {
            return format!("{}{block}{eol}{}", &text[..offset], &text[offset..]);
        }
        offset += line.len();
    }
    let lead = if text.is_empty() || text.ends_with('\n') { "" } else { eol };
    format!("{text}{lead}{eol}{block}")
}

/// A page's text as a task page: with the front matter an open task has.
pub fn made_task(text: &str, due: Option<NaiveDate>) -> String {
    let text = front::set(text, STATUS_KEY, Some(Status::Open.as_str()));
    match due {
        Some(due) => front::set(&text, DUE_KEY, Some(&written(due))),
        None => text,
    }
}

// --- The journal ---

/// A line of a page with the heading it is, if it is one outside a code block.
struct Row<'a> {
    start: usize,
    content: &'a str,
    /// The level and the text of an ATX heading.
    heading: Option<(usize, &'a str)>,
}

fn rows(text: &str) -> Vec<Row<'_>> {
    let mut fence = None::<char>;
    let mut start = 0;
    text.split_inclusive('\n')
        .map(|line| {
            let content = line.trim_end_matches(['\n', '\r']);
            let row_start = start;
            start += line.len();
            let marker = content.trim_start().chars().next().filter(|c| matches!(c, '`' | '~'));
            let fenced = marker.filter(|c| content.trim_start().starts_with(&c.to_string().repeat(3)));
            let heading = match (fence, fenced) {
                (None, Some(c)) => {
                    fence = Some(c);
                    None
                }
                (Some(open), Some(c)) if open == c => {
                    fence = None;
                    None
                }
                (Some(_), _) => None,
                (None, None) => {
                    let level = content.chars().take_while(|&c| c == '#').count();
                    let rest = &content[level..];
                    ((1..=6).contains(&level) && rest.starts_with([' ', '\t'])).then(|| (level, rest.trim()))
                }
            };
            Row { start: row_start, content, heading }
        })
        .collect()
}

/// Whether the lines have no text: blank, or a list marker alone.
fn is_empty_body(rows: &[Row]) -> bool {
    rows.iter().all(|r| matches!(r.content.trim(), "" | "*" | "-" | "+"))
}

/// The date of a heading `yy/MM/dd` alone.
fn chapter_date(title: &str) -> Option<NaiveDate> {
    (title.len() == 8).then(|| due_date_of(title)).flatten()
}

/// The text of a task page with its journal ready for `today`: the date
/// chapters before today that are empty are gone and a chapter for today is
/// the first of the `## Journal` chapter (made at the end of the page when it
/// has none). None when that changes nothing or the page is no task page.
/// Every other byte of the text stays, lines added end like the others.
pub fn journal_for(text: &str, today: NaiveDate) -> Option<String> {
    read(text)?;
    let eol = if text.find('\n').is_some_and(|i| i > 0 && text.as_bytes()[i - 1] == b'\r') { "\r\n" } else { "\n" };
    let chapter = format!("### {}{eol}{eol}* {eol}", written(today));
    let rows = rows(text);
    let heading_to = |r: &Row, level: usize| r.heading.is_some_and(|h| h.0 <= level);
    let Some(journal) = rows.iter().position(|r| r.heading == Some((2, "Journal"))) else {
        let lead = match text {
            "" => "",
            t if t.ends_with("\n\n") || t.ends_with("\r\n\r\n") => "",
            t if t.ends_with('\n') => eol,
            _ => &format!("{eol}{eol}"),
        };
        return Some(format!("{text}{lead}{JOURNAL_HEADING}{eol}{eol}{chapter}"));
    };
    let section_end = (journal + 1..rows.len()).find(|&i| heading_to(&rows[i], 2)).unwrap_or(rows.len());
    let mut deleted = Vec::new();
    let mut today_there = false;
    for i in journal + 1..section_end {
        let Some(date) = rows[i].heading.filter(|h| h.0 == 3).and_then(|h| chapter_date(h.1)) else { continue };
        let end = (i + 1..section_end).find(|&k| heading_to(&rows[k], 3)).unwrap_or(section_end);
        today_there |= date == today;
        if date < today && is_empty_body(&rows[i + 1..end]) {
            deleted.push((rows[i].start, rows.get(end).map_or(text.len(), |r| r.start)));
        }
    }
    let first = (journal + 1..section_end).find(|&i| !rows[i].content.trim().is_empty()).unwrap_or(section_end);
    let at = rows.get(first).map_or(text.len(), |r| r.start);
    if deleted.is_empty() && today_there {
        return None;
    }
    let mut result = String::with_capacity(text.len() + chapter.len());
    let mut from = 0;
    if !today_there {
        result.push_str(&text[..at]);
        from = at;
        let gone: usize = deleted.iter().map(|(start, end)| end - start).sum();
        insert_chapter(&mut result, &chapter, eol, text.len() - at > gone);
    }
    for (start, end) in deleted {
        result.push_str(&text[from..start]);
        from = end;
    }
    result.push_str(&text[from..]);
    Some(result)
}

/// Puts the chapter at the end of `result`, which ends with the line of the
/// `## Journal` heading or a line after it: after a blank line, and before
/// what follows with a blank line between.
fn insert_chapter(result: &mut String, chapter: &str, eol: &str, followed: bool) {
    if !result.ends_with('\n') {
        result.push_str(eol);
    }
    if !result.ends_with("\n\n") && !result.ends_with("\n\r\n") {
        result.push_str(eol);
    }
    result.push_str(chapter);
    if followed {
        result.push_str(eol);
    }
}

/// Opens a task page's journal for today in its file (see `journal_for`),
/// keeping the page's byte-order mark and line endings. Nothing for a page
/// that is no task page, is read-only or is not UTF-8.
pub fn open_journal(path: &std::path::Path, today: NaiveDate) -> std::io::Result<()> {
    const BOM: &str = "\u{feff}";
    let bytes = std::fs::read(path)?;
    let Ok(all) = std::str::from_utf8(&bytes) else { return Ok(()) };
    let (bom, text) = match all.strip_prefix(BOM) {
        Some(text) => (BOM, text),
        None => ("", all),
    };
    let Some(text) = journal_for(text, today) else { return Ok(()) };
    let permissions = std::fs::metadata(path)?.permissions();
    if permissions.readonly() {
        return Ok(());
    }
    let staged = crate::markdown::page::stage(path, format!("{bom}{text}").as_bytes(), permissions)?;
    staged.persist(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_a_task_with_a_status() {
        assert_eq!(read("text"), None);
        assert_eq!(read("---\ndue: 26/12/20\n---\n"), None);
        let state = read("---\nstatus: done\ndue: 26/12/20\n---\n").unwrap();
        assert_eq!(state.status, Status::Done);
        assert_eq!(state.due, Some(("26/12/20".into(), NaiveDate::from_ymd_opt(2026, 12, 20).unwrap())));
    }

    #[test]
    fn other_statuses_are_open_and_a_wrong_date_is_none() {
        let state = read("---\nstatus: hold\ndue: soon\n---\n").unwrap();
        assert_eq!((state.status, state.due), (Status::Open, None));
        assert_eq!(read("---\nstatus: Canceled\n---\n").unwrap().status, Status::Cancelled);
    }

    #[test]
    fn status_and_due_changes_write_the_front_matter_and_take_it_back() {
        let text = "---\nstatus: open\ndue: 26/12/20\n---\nbody\n";
        let today = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let mut changed = text.to_string();
        let mut made = Vec::new();
        for change in status_changes(text, Status::Done, today) {
            let (next, done) = change.apply(&changed).unwrap();
            changed = next;
            made.push(done);
        }
        assert_eq!(changed, "---\nstatus: done\ndue: 26/12/20\ndone: 26/12/25\n---\nbody\n");
        assert_eq!(read(&changed).unwrap().status, Status::Done);
        // Open again: the day goes.
        let reopened: String = status_changes(&changed, Status::Open, today)
            .iter()
            .fold(changed.clone(), |text, change| change.apply(&text).unwrap().0);
        assert_eq!(reopened, text);
        for change in made.iter().rev() {
            changed = change.inverse().apply(&changed).unwrap().0;
        }
        assert_eq!(changed, text);
        let postponed = due_changes(text, NaiveDate::from_ymd_opt(2027, 1, 5))[0].apply(text).unwrap().0;
        assert_eq!(postponed, text.replace("26/12/20", "27/01/05"));
        let removed = due_changes(text, None)[0].apply(text).unwrap().0;
        assert_eq!(removed, "---\nstatus: open\n---\nbody\n");
    }

    #[test]
    fn notes_go_in_front_of_the_journal() {
        let notes = [(0, "ask Bob first".to_string()), (1, "today".to_string())];
        let page = "---\r\nstatus: open\r\n---\r\n## Journal\r\n\r\n### 26/12/20\r\n";
        assert_eq!(
            with_notes(page, &notes),
            "---\r\nstatus: open\r\n---\r\n* ask Bob first\r\n  * today\r\n\r\n## Journal\r\n\r\n### 26/12/20\r\n"
        );
        assert_eq!(with_notes("text", &notes), "text\n\n* ask Bob first\n  * today\n");
        assert_eq!(with_notes("text", &[]), "text");
    }

    #[test]
    fn making_a_task_adds_the_block_in_front() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 20);
        assert_eq!(made_task("text\n", day), "---\nstatus: open\ndue: 26/12/20\n---\ntext\n");
        assert_eq!(made_task("text\n", None), "---\nstatus: open\n---\ntext\n");
    }

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    const TASK: &str = "---\nstatus: open\n---\n\n## Journal\n\n";

    #[test]
    fn a_new_day_gets_a_chapter_first_and_empty_past_chapters_go() {
        let page = format!(
            "{TASK}### 26/12/19\n\n* \n\n### 26/12/18\n\n* \n\n### 26/12/17\n\n* did it\n\n### 26/12/16\n\n*\n"
        );
        assert_eq!(
            journal_for(&page, day(20)).unwrap(),
            format!("{TASK}### 26/12/20\n\n* \n\n### 26/12/17\n\n* did it\n\n")
        );
    }

    #[test]
    fn opening_again_changes_nothing() {
        let page = format!("{TASK}### 26/12/17\n\n* did it\n");
        let once = journal_for(&page, day(20)).unwrap();
        assert_eq!(once, format!("{TASK}### 26/12/20\n\n* \n\n### 26/12/17\n\n* did it\n"));
        assert_eq!(journal_for(&once, day(20)), None);
    }

    #[test]
    fn todays_and_later_chapters_stay_empty_or_not() {
        let page = format!("{TASK}### 26/12/25\n\n* \n\n### 26/12/20\n\n* \n");
        assert_eq!(journal_for(&page, day(20)), None);
        let page = format!("{TASK}### 26/12/25\n\n* \n\n### 26/12/20\n\n* \n\n### 26/12/18\n");
        assert_eq!(journal_for(&page, day(20)).unwrap(), format!("{TASK}### 26/12/25\n\n* \n\n### 26/12/20\n\n* \n\n"));
    }

    #[test]
    fn chapters_with_text_or_subheadings_stay() {
        let page = format!(
            "{TASK}### 26/12/19\n\n#### Notes\n\n### 26/12/18\n\n* \n\n### 26/12/17\n\n```\n### 26/12/16\n```\n"
        );
        assert_eq!(
            journal_for(&page, day(19)).unwrap(),
            format!("{TASK}### 26/12/19\n\n#### Notes\n\n### 26/12/17\n\n```\n### 26/12/16\n```\n")
        );
    }

    #[test]
    fn other_chapters_and_other_headings_are_left_alone() {
        let page = "---\nstatus: open\n---\n## Contents\n\n### 26/12/01\n\n* \n\n## Journal\n\n### Plan\n\n* \n\n### 26/12/02\n\n* \n\n## After\n\n### 26/12/03\n\n* \n";
        assert_eq!(
            journal_for(page, day(20)).unwrap(),
            "---\nstatus: open\n---\n## Contents\n\n### 26/12/01\n\n* \n\n## Journal\n\n### 26/12/20\n\n* \n\n### Plan\n\n* \n\n## After\n\n### 26/12/03\n\n* \n"
        );
    }

    #[test]
    fn a_page_without_a_journal_gets_one_at_its_end() {
        let ends = ["## Contents\n", "## Contents\n\n", "## Contents"];
        for end in ends {
            let page = format!("---\nstatus: open\n---\n{end}");
            let made = journal_for(&page, day(20)).unwrap();
            assert_eq!(made, "---\nstatus: open\n---\n## Contents\n\n## Journal\n\n### 26/12/20\n\n* \n");
            assert_eq!(journal_for(&made, day(20)), None);
        }
    }

    #[test]
    fn an_empty_journal_chapter_gets_todays_chapter() {
        for page in [
            "---\nstatus: open\n---\n## Journal",
            "---\nstatus: open\n---\n## Journal\n",
            "---\nstatus: open\n---\n## Journal\n\n",
        ] {
            assert_eq!(
                journal_for(page, day(20)).unwrap(),
                "---\nstatus: open\n---\n## Journal\n\n### 26/12/20\n\n* \n",
                "{page:?}"
            );
        }
    }

    #[test]
    fn a_page_that_is_no_task_page_is_left_alone() {
        assert_eq!(journal_for("## Journal\n\n### 26/12/17\n\n* \n", day(20)), None);
        assert_eq!(journal_for("---\ndue: 26/12/20\n---\n## Journal\n", day(20)), None);
    }

    #[test]
    fn the_journal_keeps_crlf() {
        let page = "---\r\nstatus: open\r\n---\r\n\r\n## Journal\r\n\r\n### 26/12/19\r\n\r\n* \r\n\r\n### 26/12/17\r\n\r\ntext\r\n";
        assert_eq!(
            journal_for(page, day(20)).unwrap(),
            "---\r\nstatus: open\r\n---\r\n\r\n## Journal\r\n\r\n### 26/12/20\r\n\r\n* \r\n\r\n### 26/12/17\r\n\r\ntext\r\n"
        );
    }

    #[test]
    fn opening_the_file_keeps_the_bom_or_its_absence() {
        let dir = tempfile::tempdir().unwrap();
        for bom in ["\u{feff}", ""] {
            let path = dir.path().join("t.md");
            std::fs::write(&path, format!("{bom}{TASK}### 26/12/19\n\n* \n")).unwrap();
            open_journal(&path, day(20)).unwrap();
            assert_eq!(std::fs::read_to_string(&path).unwrap(), format!("{bom}{TASK}### 26/12/20\n\n* \n"));
            let before = std::fs::read(&path).unwrap();
            open_journal(&path, day(20)).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }
        let plain = dir.path().join("p.md");
        std::fs::write(&plain, "## Journal\n").unwrap();
        open_journal(&plain, day(20)).unwrap();
        assert_eq!(std::fs::read_to_string(&plain).unwrap(), "## Journal\n");
    }

    #[test]
    fn a_read_only_page_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.md");
        std::fs::write(&path, format!("{TASK}### 26/12/19\n")).unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&path, permissions).unwrap();
        open_journal(&path, day(20)).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), format!("{TASK}### 26/12/19\n"));
    }

    #[test]
    fn the_notes_of_a_converted_item_go_in_front_of_the_journal_of_the_template() {
        let template = made_task(crate::markdown::page::strip_bom(crate::pkm::commands::TASK_TEMPLATE), None);
        let page = with_notes(&template, &[(0, "ask Bob first".to_string())]);
        assert_eq!(
            page,
            "---\r\nstatus: open\r\n---\r\n* ask Bob first\r\n\r\n## Journal\r\n\r\n### ${today}\r\n\r\n* \r\n"
        );
    }
}

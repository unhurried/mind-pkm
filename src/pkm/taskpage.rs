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

use super::steps::PageChange;
use super::{DATE_FORMAT, due_date_of, front};
use chrono::NaiveDate;

pub const STATUS_KEY: &str = "status";
pub const DUE_KEY: &str = "due";
pub const DONE_KEY: &str = "done";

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

/// The notes of a task (lines with their depth) put under the page's
/// `## Contents` heading, or at its end without one.
pub fn with_notes(text: &str, notes: &[(usize, String)]) -> String {
    if notes.is_empty() {
        return text.to_string();
    }
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let block: String = notes.iter().map(|(depth, line)| format!("{}* {line}{eol}", "  ".repeat(*depth))).collect();
    let mut offset = 0;
    let mut lines = text.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        offset += line.len();
        if line.trim_end() == "## Contents" {
            if let Some(blank) = lines.peek().filter(|l| l.trim().is_empty()) {
                offset += blank.len();
            }
            return format!("{}{block}{eol}{}", &text[..offset], &text[offset..]);
        }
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
    fn notes_go_under_the_contents_heading() {
        let notes = [(0, "ask Bob first".to_string()), (1, "today".to_string())];
        let page = "---\r\nstatus: open\r\n---\r\n\r\n## Contents\r\n\r\n### Next Steps\r\n";
        assert_eq!(
            with_notes(page, &notes),
            "---\r\nstatus: open\r\n---\r\n\r\n## Contents\r\n\r\n* ask Bob first\r\n  * today\r\n\r\n### Next Steps\r\n"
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
}

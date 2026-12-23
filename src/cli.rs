//! The commands run without a window, for AI agents and scripts: searching
//! the documents, listing the tasks and adding one to ToDo. They print JSON.

use crate::app::settings;
use crate::mindmap::{FileVersion, MindMap};
use crate::pkm::steps::{self, PageChange};
use crate::pkm::tasks::{self, Heading, PageItem, Section};
use crate::pkm::{self, next_steps};
use crate::search::{self, SearchHit, SearchScope, SearchSort};
use crate::{markdown::page::read_page, paths};
use chrono::{DateTime, Local, NaiveDate, SecondsFormat};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
Usage: mind-pkm [FILE]                 open a map (.mm) or a page (.md)
       mind-pkm search KEYWORD...      search the documents
           --scope pages|attachments|all    (default: pages)
           --sort modified|relevance        (default: modified)
           --limit N                        (default: 20)
       mind-pkm tasks                  list the tasks: ToDo, Due Today, Past Due, Others
           --done                           with the finished task pages
       mind-pkm add-todo TEXT          add a task at the top of ToDo
           --page NAME                      and of this page's Next Steps
       mind-pkm help | --version

Options of every command:
           --map FILE    the map (default: the one last opened in Mind PKM)
           --dir DIR     the document directory (default: the one the map names)

Results are printed as JSON.";

const DEFAULT_LIMIT: usize = 20;
const MAX_LIMIT: usize = 1000;
/// How often add-todo starts again when the map's file changes meanwhile.
const MAX_ATTEMPTS: usize = 5;

/// Why a command failed.
#[derive(Debug, PartialEq)]
enum Failure {
    /// The arguments are wrong: said with the usage.
    Usage(String),
    Error(String),
}

impl From<String> for Failure {
    fn from(e: String) -> Self {
        Failure::Error(e)
    }
}

fn usage<T>(message: impl Into<String>) -> Result<T, Failure> {
    Err(Failure::Usage(message.into()))
}

/// Runs the command the arguments (without the program's name) start with;
/// None when they are none: a file to open, or nothing.
pub fn run(args: &[OsString]) -> Option<ExitCode> {
    let command = args.first()?.to_str()?;
    if !["search", "tasks", "add-todo", "help", "--help", "-h", "--version"].contains(&command) {
        return None;
    }
    attach_console();
    Some(match output(command, &args[1..]) {
        Ok(text) => {
            // A reader that has seen enough is no failure.
            let _ = writeln!(std::io::stdout(), "{text}");
            ExitCode::SUCCESS
        }
        Err(Failure::Error(e)) => {
            let _ = writeln!(std::io::stderr(), "mind-pkm: {e}");
            ExitCode::from(1)
        }
        Err(Failure::Usage(e)) => {
            let _ = writeln!(std::io::stderr(), "mind-pkm: {e}\n\n{USAGE}");
            ExitCode::from(2)
        }
    })
}

/// On Windows the application has no console of its own: without a redirected
/// output it writes to the terminal it was started from, if any.
fn attach_console() {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn AttachConsole(process: u32) -> i32;
        }
        const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
        if std::io::stdout().as_raw_handle().is_null() {
            // SAFETY: a call without pointers; failing (no terminal) is fine.
            unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
        }
    }
}

fn output(command: &str, args: &[OsString]) -> Result<String, Failure> {
    let options = match command {
        "help" | "--help" | "-h" => return Ok(USAGE.into()),
        "--version" => return Ok(concat!("mind-pkm ", env!("CARGO_PKG_VERSION")).into()),
        _ => Options::parse(command, args)?,
    };
    let today = Local::now().date_naive();
    match command {
        "search" => {
            let doc_dir = match &options.dir {
                Some(dir) => existing_dir(dir)?,
                None => options.open()?.1,
            };
            search::update_index(&doc_dir)?;
            let query = options.words.join(" ");
            let hits = search::search(&doc_dir, &query, options.sort, options.scope, options.limit)?;
            Ok(hits_json(&hits))
        }
        "tasks" => {
            let (map, doc_dir) = options.open()?;
            Ok(sections_json(&task_sections(map, &doc_dir, options.done, today)))
        }
        _ => {
            let text = options.words.join(" ");
            let added = add_todo(&options, text.trim(), options.page.as_deref())?;
            Ok(object(&[("added", string(&added))]))
        }
    }
}

/// The options and words of a command.
#[derive(Debug, PartialEq)]
struct Options {
    words: Vec<String>,
    map: Option<PathBuf>,
    dir: Option<PathBuf>,
    scope: SearchScope,
    sort: SearchSort,
    limit: usize,
    done: bool,
    page: Option<String>,
}

impl Options {
    fn parse(command: &str, args: &[OsString]) -> Result<Options, Failure> {
        let mut options = Options {
            words: Vec::new(),
            map: None,
            dir: None,
            scope: SearchScope::Pages,
            sort: SearchSort::Modified,
            limit: DEFAULT_LIMIT,
            done: false,
            page: None,
        };
        let mut args = args.iter();
        let mut only_words = false;
        while let Some(arg) = args.next() {
            let Some(arg) = arg.to_str() else { return usage("an argument is not valid Unicode") };
            if only_words || !arg.starts_with("--") {
                options.words.push(arg.to_string());
                continue;
            }
            let mut value = || args.next().ok_or(Failure::Usage(format!("{arg} needs a value")));
            match (arg, command) {
                ("--", _) => only_words = true,
                ("--map", _) => options.map = Some(value()?.into()),
                ("--dir", _) => options.dir = Some(value()?.into()),
                ("--done", "tasks") => options.done = true,
                ("--page", "add-todo") => options.page = Some(value()?.to_string_lossy().into_owned()),
                ("--scope", "search") => {
                    options.scope = match value()?.to_str() {
                        Some("pages") => SearchScope::Pages,
                        Some("attachments") => SearchScope::Assets,
                        Some("all") => SearchScope::All,
                        _ => return usage("--scope is pages, attachments or all"),
                    }
                }
                ("--sort", "search") => {
                    options.sort = match value()?.to_str() {
                        Some("modified") => SearchSort::Modified,
                        Some("relevance") => SearchSort::Relevance,
                        _ => return usage("--sort is modified or relevance"),
                    }
                }
                ("--limit", "search") => {
                    let limit = value()?.to_str().and_then(|v| v.parse().ok());
                    let Some(limit) = limit.filter(|n| (1..=MAX_LIMIT).contains(n)) else {
                        return usage(format!("--limit is a number from 1 to {MAX_LIMIT}"));
                    };
                    options.limit = limit;
                }
                _ => return usage(format!("{command} has no option {arg}")),
            }
        }
        match (command, options.words.is_empty()) {
            ("search", true) => usage("search needs a keyword"),
            ("add-todo", true) => usage("add-todo needs a text"),
            ("tasks", false) => usage("tasks takes no text"),
            _ => Ok(options),
        }
    }

    /// The map as it is in its file, and the document directory.
    fn open(&self) -> Result<(MindMap, PathBuf), String> {
        self.open_version().map(|(map, doc_dir, _)| (map, doc_dir))
    }

    /// The same with the version of the map's file.
    fn open_version(&self) -> Result<(MindMap, PathBuf, FileVersion), String> {
        let path = self.map.clone().or_else(settings::last_file).ok_or("no map: name one with --map")?;
        let (map, file) = MindMap::load_version(&paths::normalize(&path))?;
        let doc_dir = match &self.dir {
            Some(dir) => existing_dir(dir)?,
            None => pkm::load_doc_dir(&map).map_err(|e| format!("{e} (--dir names another one)"))?,
        };
        Ok((map, doc_dir, file))
    }
}

fn existing_dir(dir: &Path) -> Result<PathBuf, String> {
    if dir.is_dir() { Ok(paths::normalize(dir)) } else { Err(format!("{}: not a directory", dir.display())) }
}

/// The sections of the Tasks view, with the pages as they are now.
fn task_sections(mut map: MindMap, doc_dir: &Path, done: bool, today: NaiveDate) -> Vec<Section> {
    let update = next_steps::compute(&next_steps::snapshot(&map, doc_dir), today);
    next_steps::apply(&mut map, &update);
    tasks::task_list(&map, Some(doc_dir), Some(&update.pages), &update.task_pages, done, today)
}

/// Adds a task to the top of ToDo in the map's file; one of `page` to its
/// Next Steps as well, unless it is there. Returns the text of the ToDo item.
fn add_todo(options: &Options, text: &str, page: Option<&str>) -> Result<String, String> {
    if !steps::is_item_text(text) {
        return Err("the text of a task is one line that is not empty".into());
    }
    for _ in 0..MAX_ATTEMPTS {
        let (mut map, doc_dir, mut file) = options.open_version()?;
        let path = map.path().ok_or("the map has no file")?.to_path_buf();
        // The map first, in memory: without a ToDo node nothing is written.
        let added = match page {
            Some(page) => {
                let item = PageItem { page: page.into(), item: text.into() };
                if tasks::add_to_todo(&mut map, &doc_dir, std::slice::from_ref(&item))?.is_empty() {
                    return Err(format!("ToDo has the task already: {}", pkm::todo_item_text(text, page)));
                }
                add_to_page(&doc_dir, &item)?;
                pkm::todo_item_text(text, page)
            }
            None => {
                tasks::new_task(&mut map, text)?;
                text.to_string()
            }
        };
        if file.changed(&path).is_none() {
            map.save(&path)?;
            return Ok(added);
        }
    }
    Err("the map file keeps being changed by another application".into())
}

/// Puts the item at the top of its page's Next Steps, unless it is there.
fn add_to_page(doc_dir: &Path, item: &PageItem) -> Result<(), String> {
    let file = pkm::page_file(doc_dir, &item.page);
    if !pkm::is_valid_name(&item.page) || !file.is_file() {
        return Err(format!("there is no page {}", item.page));
    }
    let text = read_page(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    if steps::read(&text).iter().any(|step| step.text == item.item) {
        return Ok(());
    }
    steps::change_page(&file, doc_dir, |text| Ok(vec![PageChange::insert_first(text, &item.item)?])).map(|_| ())
}

// --- JSON ---

fn hits_json(hits: &[SearchHit]) -> String {
    let hit = |h: &SearchHit| {
        let modified = DateTime::from_timestamp_millis(h.last_modified)
            .map(|t| t.with_timezone(&Local).to_rfc3339_opts(SecondsFormat::Secs, false));
        object(&[
            ("path", string(&h.relative_path)),
            ("file", string(&h.file.display().to_string())),
            ("modified", optional(modified.as_deref())),
            ("snippet", string(&search::single_line(&h.snippet).text)),
        ])
    };
    array(hits.iter().map(hit))
}

fn sections_json(sections: &[Section]) -> String {
    let task = |t: &tasks::Task| {
        let page = t.task_page.as_ref();
        object(&[
            ("text", string(&t.text)),
            ("due", optional(t.due.as_ref().map(|(date, _)| date.as_str()))),
            ("page", optional(t.page.as_deref())),
            ("status", optional(page.map(|p| p.status.as_str()))),
            ("parent", optional(page.and_then(|p| p.parent.as_deref()))),
        ])
    };
    let section = |s: &Section| {
        let name = match s.heading {
            Heading::ToDo => "ToDo",
            Heading::DueToday => "Due Today",
            Heading::PastDue => "Past Due",
            Heading::Others => "Others",
        };
        object(&[("section", string(name)), ("tasks", array(s.tasks.iter().map(task)))])
    };
    array(sections.iter().map(section))
}

fn array(values: impl Iterator<Item = String>) -> String {
    format!("[{}]", values.collect::<Vec<_>>().join(",\n"))
}

fn object(members: &[(&str, String)]) -> String {
    let members: Vec<String> = members.iter().map(|(key, value)| format!("{}: {value}", string(key))).collect();
    format!("{{{}}}", members.join(", "))
}

fn optional(text: Option<&str>) -> String {
    text.map_or_else(|| "null".into(), string)
}

fn string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pkm::testutil::Fixture;

    fn parse(line: &str) -> Result<Options, Failure> {
        let args: Vec<OsString> = line.split(' ').map(Into::into).collect();
        Options::parse(&line[..line.find(' ').unwrap_or(line.len())], &args[1..])
    }

    #[test]
    fn a_file_to_open_is_no_command() {
        assert!(run(&[]).is_none());
        assert!(run(&["C:\\notes\\search.mm".into()]).is_none());
        assert!(run(&["Plan.md".into()]).is_none());
    }

    #[test]
    fn options_are_those_of_the_command() {
        let search = parse("search a b --scope all --sort relevance --limit 5 --dir d -- --c").unwrap();
        assert_eq!(search.words, ["a", "b", "--c"]);
        assert_eq!((search.scope, search.sort, search.limit), (SearchScope::All, SearchSort::Relevance, 5));
        assert_eq!(search.dir, Some("d".into()));
        for bad in [
            "search",
            "search a --limit 0",
            "search a --limit",
            "search a --scope notes",
            "search a --done",
            "tasks --page x",
            "tasks x",
            "add-todo --page x",
        ] {
            assert!(matches!(parse(bad), Err(Failure::Usage(_))), "{bad}");
        }
    }

    #[test]
    fn strings_are_escaped() {
        assert_eq!(string("a\"b\\c\nd\te\u{1}日本"), "\"a\\\"b\\\\c\\nd\\u0009e\\u0001日本\"");
        assert_eq!(object(&[("a", array(std::iter::empty())), ("b", optional(None))]), "{\"a\": [], \"b\": null}");
    }

    /// The fixture's map saved, with the page `Plan` on it.
    fn fixture(page: &str) -> (Fixture, PathBuf) {
        let mut f = Fixture::new();
        f.write_page("Plan", page);
        let root = f.map.root();
        f.add_page_node(root, "Plan");
        let path = f.map.path().unwrap().to_path_buf();
        f.map.save(&path).unwrap();
        (f, path)
    }

    fn opening(f: &Fixture, path: &Path) -> Options {
        Options { map: Some(path.into()), dir: Some(f.doc_dir.clone()), ..parse("tasks").unwrap() }
    }

    #[test]
    fn tasks_are_listed_as_the_pages_are_now() {
        let (f, path) = fixture("### Next Steps\r\n* 26/12/23 call\r\n* later\r\n");
        f.write_page("Trip", "---\nstatus: open\ndue: 26/12/20\n---\n");
        let mut map = MindMap::load(&path).unwrap();
        let n = map.add_child(map.root(), "Trip");
        map.set_link_file(n, &f.doc_dir.join("Trip.md"));
        map.save(&path).unwrap();
        let before = std::fs::read(&path).unwrap();
        let (map, doc_dir) = opening(&f, &path).open().unwrap();
        let json = sections_json(&task_sections(map, &doc_dir, false, NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()));
        let task = |text: &str, due: &str, page: &str, status: &str| {
            format!(
                "{{\"text\": \"{text}\", \"due\": {due}, \"page\": \"{page}\", \"status\": {status}, \"parent\": null}}"
            )
        };
        let expected = [
            ("ToDo", String::new()),
            ("Due Today", task("call", "\"26/12/23\"", "Plan", "null")),
            ("Past Due", task("Trip", "\"26/12/20\"", "Trip", "\"open\"")),
            ("Others", task("later", "null", "Plan", "null")),
        ];
        let expected = expected.map(|(name, tasks)| format!("{{\"section\": \"{name}\", \"tasks\": [{tasks}]}}"));
        assert_eq!(json, format!("[{}]", expected.join(",\n")));
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    fn todo_texts(path: &Path) -> Vec<String> {
        let map = MindMap::load(path).unwrap();
        map.child_texts(map.find_child_by_text(map.root(), "ToDo").unwrap())
    }

    #[test]
    fn a_task_of_a_page_goes_into_the_page_and_todo() {
        let (f, path) = fixture("### Next Steps\r\n* later\r\n");
        let page = f.doc_dir.join("Plan.md");
        assert_eq!(add_todo(&opening(&f, &path), "alone", None).unwrap(), "alone");
        assert_eq!(add_todo(&opening(&f, &path), "26/12/25 call", Some("Plan")).unwrap(), "26/12/25 call (Plan)");
        assert_eq!(todo_texts(&path)[..2], ["26/12/25 call (Plan)", "alone"]);
        let text = "\u{feff}### Next Steps\r\n* 26/12/25 call\r\n* later\r\n";
        assert_eq!(std::fs::read_to_string(&page).unwrap(), text);
        // The next refresh keeps it: it is an item of the page.
        let (mut map, doc_dir) = opening(&f, &path).open().unwrap();
        let update = next_steps::compute(&next_steps::snapshot(&map, &doc_dir), Local::now().date_naive());
        next_steps::apply(&mut map, &update);
        let todo = map.find_child_by_text(map.root(), "ToDo").unwrap();
        assert_eq!(map.link_file(map.children(todo)[0]), Some(page.clone()));
        // An item of the page already is only put into ToDo; twice is an error.
        add_todo(&opening(&f, &path), "later", Some("Plan")).unwrap();
        assert!(add_todo(&opening(&f, &path), "later", Some("Plan")).is_err());
        assert_eq!(std::fs::read_to_string(&page).unwrap(), text);
    }

    #[test]
    fn a_task_that_cannot_be_added_changes_nothing() {
        let (f, path) = fixture("no heading\n");
        let before = std::fs::read(&path).unwrap();
        for (text, page) in
            [("x", Some("Plan")), ("x", Some("Missing")), ("x", Some("../Plan")), ("a\nb", None), ("", None)]
        {
            assert!(add_todo(&opening(&f, &path), text, page).is_err(), "{text:?} {page:?}");
        }
        assert_eq!(std::fs::read(&path).unwrap(), before);
        // Without a ToDo node the page stays as it is too.
        let page = f.write_page("Plan", "### Next Steps\n* later\n");
        let mut map = MindMap::load(&path).unwrap();
        map.delete(map.find_child_by_text(map.root(), "ToDo").unwrap());
        map.save(&path).unwrap();
        let before = std::fs::read(&page).unwrap();
        assert!(add_todo(&opening(&f, &path), "x", Some("Plan")).is_err());
        assert_eq!(std::fs::read(&page).unwrap(), before);
    }
}

//! The script of the agent skill (`assets/agent-skill/`), written to a
//! document directory and run as an agent runs it. It has rules of the
//! application in Python; here both work on the same documents and must agree.
//!
//! The script uses the standard library only. It changes the map as text,
//! only where the new node goes, and reads the result back before writing.

use chrono::{Days, Local, NaiveDate};
use mind_pkm::mindmap::{MindMap, NodeId};
use mind_pkm::pkm::tasks::{self, Heading, PageItem};
use mind_pkm::pkm::{commands, next_steps, taskpage};
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::OnceLock;

/// The Python to run the script with (`tools/check.sh` needs one as well).
/// On Windows `python3` may be a stub that only opens the Store.
fn python() -> &'static str {
    static PYTHON: OnceLock<&str> = OnceLock::new();
    PYTHON.get_or_init(|| {
        let works = |name: &&str| {
            let check = "import sys; sys.exit(sys.version_info < (3, 9))";
            Command::new(name).args(["-c", check]).output().is_ok_and(|o| o.status.success())
        };
        ["python3", "python"].into_iter().find(works).expect("Python 3.9 or later")
    })
}

struct Documents {
    _dir: tempfile::TempDir,
    doc_dir: PathBuf,
    path: PathBuf,
    map: MindMap,
}

impl Documents {
    /// A document directory next to its map, with the skill in it.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let doc_dir = dir.path().join("文書 1");
        std::fs::create_dir(&doc_dir).unwrap();
        commands::agent_files_write(&doc_dir).unwrap();
        let mut map = MindMap::new("root");
        let mut parent = map.root();
        for text in ["config", "docDirPath", "文書 1"] {
            parent = map.add_child(parent, text);
        }
        map.add_child(map.root(), "ToDo");
        let path = dir.path().join("map.mm");
        map.save(&path).unwrap();
        Documents { _dir: dir, doc_dir, path, map }
    }

    fn page(&mut self, parent: NodeId, name: &str, text: &str) -> NodeId {
        let file = self.doc_dir.join(format!("{name}.md"));
        std::fs::write(&file, text).unwrap();
        let node = self.map.add_child(parent, name);
        self.map.set_link_file(node, &file);
        node
    }

    fn todo(&self) -> NodeId {
        self.map.find_child_by_text(self.map.root(), "ToDo").unwrap()
    }

    fn save(&mut self) {
        self.map.save(&self.path).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        let script = self.doc_dir.join(".claude/skills/mind-pkm/scripts/mind_pkm.py");
        Command::new(python()).arg(script).args(args).output().unwrap()
    }

    fn output(&self, args: &[&str]) -> String {
        let done = self.run(args);
        assert!(done.status.success(), "{args:?}: {}", String::from_utf8_lossy(&done.stderr));
        String::from_utf8(done.stdout).unwrap().trim_end().to_string()
    }

    /// What the script says is wrong.
    fn error(&self, args: &[&str]) -> String {
        let done = self.run(args);
        assert_eq!((done.status.code(), done.stdout.len()), (Some(1), 0), "{args:?}");
        String::from_utf8(done.stderr).unwrap()
    }

    /// The tasks as the application lists them, written like the script does.
    fn tasks(&self, show_done: bool, today: NaiveDate) -> String {
        let mut map = MindMap::load(&self.path).unwrap();
        let update = next_steps::compute(&next_steps::snapshot(&map, &self.doc_dir));
        next_steps::apply(&mut map, &update);
        let pages = Some(update.pages.as_slice());
        let sections = tasks::task_list(&map, Some(&self.doc_dir), pages, &update.task_pages, show_done, today);
        let task = |t: &tasks::Task| {
            let page = t.task_page.as_ref();
            format!(
                "{{\"text\": {}, \"due\": {}, \"page\": {}, \"status\": {}, \"parent\": {}}}",
                json(Some(&t.text)),
                json(t.due.as_ref().map(|(date, _)| date.as_str())),
                json(t.page.as_deref()),
                json(page.map(|p| p.status.as_str())),
                json(page.and_then(|p| p.parent.as_deref())),
            )
        };
        let section = |s: &tasks::Section| {
            let name = match s.heading {
                Heading::ToDo => "ToDo",
                Heading::DueToday => "Due Today",
                Heading::PastDue => "Past Due",
                Heading::Others => "Others",
            };
            let tasks: Vec<String> = s.tasks.iter().map(task).collect();
            format!("{{\"section\": \"{name}\", \"tasks\": [{}]}}", tasks.join(",\n"))
        };
        format!("[{}]", sections.iter().map(section).collect::<Vec<_>>().join(",\n"))
    }
}

fn json(text: Option<&str>) -> String {
    text.map_or("null".into(), |t| format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\"")))
}

/// Documents with every kind of task there is.
fn many_tasks(today: NaiveDate) -> Documents {
    let mut d = Documents::new();
    let day = |offset: i64| {
        let days = Days::new(offset.unsigned_abs());
        let date = if offset < 0 { today - days } else { today + days };
        date.format("%y/%m/%d").to_string()
    };
    let root = d.map.root();
    let (now, past, older, later) = (day(0), day(-3), day(-9), day(5));
    let trip = d.page(
        root,
        "旅行 #1",
        &format!(
            "\u{feff}## Contents\r\n\r\n### Next Steps\r\n\r\n* {now} 予約 \"A\\B\"\r\n  * 注意\r\n\r\n  * more\r\n* {older} old\r\n- in ToDo\r\n* x\r\n* 😀\r\n*  two  \r\n\r\n### Other\r\n* no step\r\n"
        ),
    );
    d.page(
        trip,
        "Pack",
        &format!("---\nstatus: open # now\ndue: \"{past}\"\n---\n### Next Steps\n* {past} socks\n* bag\n"),
    );
    d.page(trip, "Paid", "---\nstatus: Done\n---\n");
    d.page(trip, "Later", &format!("---\r\nother: x\r\ndue: {later}\r\nstatus: whatever\r\n...\r\ntext"));
    let group = d.map.add_child(root, "group");
    d.page(group, "Alone", "---\nstatus:\n---\n### Next Steps");
    d.page(group, "Odd date", "### Next Steps\n* 24/02/31 clamped\n* 24/13/01 no date\n* 240101 none");
    d.page(group, "No steps", "* loose\n");
    let archive = d.map.add_child(root, "Archive");
    d.page(archive, "Old", &format!("### Next Steps\n* {past} archived but due\n* archived\n"));
    d.page(archive, "Old task", "---\nstatus: open\n---\n");
    // What is archived: a page, with an open task page below it, a done one and
    // a node with the attribute above a page; a task on hold.
    let dusty =
        d.page(root, "Dusty", &format!("---\narchived: 27/01/05\n---\n### Next Steps\n* {past} dusty\n* dust\n"));
    d.page(dusty, "Still open", "---\nstatus: open\n---\n### Next Steps\n* goes on\n");
    d.page(dusty, "Long done", "---\nstatus: done\n---\n");
    d.page(root, "On hold", &format!("---\nstatus: open\ndue: {past}\narchived: yes\n---\n"));
    d.page(root, "Not archived", "---\narchived: no\n---\n### Next Steps\n* stays\n");
    let shelf = d.map.add_child(root, "shelf");
    d.map.set_attribute(shelf, "archived", Some("27/01/05"));
    d.page(shelf, "Shelved", &format!("### Next Steps\n* {past} shelved\n"));
    // Links that make no page: a missing file, another name, a file elsewhere.
    let broken = d.page(root, "Gone", "### Next Steps\n* gone\n");
    std::fs::remove_file(d.doc_dir.join("Gone.md")).unwrap();
    d.map.add_child(broken, "kept");
    let renamed = d.page(root, "Named", "### Next Steps\n* named\n");
    d.map.set_text(renamed, "another name");
    let web = d.map.add_child(root, "web");
    d.map.set_link(web, Some("https://example.org/a.md"));
    // A node that links another node stands for its page.
    let id = format!("#{}", d.map.freeplane_id(trip));
    let alias = d.map.add_child(group, "旅行 #1");
    d.map.set_link(alias, Some(&id));

    let todo = d.todo();
    let item = |page: &str, item: &str| PageItem { page: page.into(), item: item.into() };
    let dir = d.doc_dir.clone();
    tasks::add_to_todo(&mut d.map, &dir, &[item("旅行 #1", "in ToDo"), item("Pack", "no longer there")]).unwrap();
    tasks::add_pages_to_todo(&mut d.map, &dir, &["Alone".into()]).unwrap();
    d.map.add_child(todo, &format!("{later} by hand <&>"));
    let linked = d.map.add_child(todo, "linked");
    d.map.set_link(linked, Some("https://example.org"));
    let past_due = d.map.add_child(todo, "Past Due");
    d.map.add_child(past_due, "from an earlier day");
    // Of an earlier version: copies alone.
    let due_today = d.map.add_child(todo, "Due Today");
    let copy = d.map.add_child(due_today, &format!("{now} gone (旅行 #1)"));
    d.map.set_link_file(copy, &d.doc_dir.join("旅行 #1.md"));
    d.page(todo, "Only in ToDo", "---\nstatus: open\n---\n### Next Steps\n* its step\n");
    d.save();
    d
}

#[test]
fn the_script_lists_the_tasks_the_application_lists() {
    let today = Local::now().date_naive();
    let d = many_tasks(today);
    let before = std::fs::read(&d.path).unwrap();
    for show_done in [false, true] {
        let args: &[&str] = if show_done { &["tasks", "--done"] } else { &["tasks"] };
        let (listed, expected) = (d.output(args), d.tasks(show_done, today));
        // Not at midnight.
        if Local::now().date_naive() == today {
            assert_eq!(listed, expected);
            for part in [
                "予約 \\\"A\\\\B\\\"",
                "socks",
                "Still open",
                "goes on",
                "stays",
                "clamped",
                "😀",
                "by hand <&>",
                "its step",
            ] {
                assert!(expected.contains(part), "{part} is in none of the lists");
            }
            for part in ["dust", "On hold", "shelved", "archived but due"] {
                assert!(!expected.contains(part), "{part} is in a list");
            }
            assert_eq!(expected.contains("\"done\""), show_done);
        }
    }
    assert_eq!(std::fs::read(&d.path).unwrap(), before);
}

/// The map as the application writes it, with the ids and times of
/// new nodes left out.
fn without_ids(map: &MindMap, known: &str) -> String {
    let text = map.to_xml();
    let line = |l: &str| {
        let id = l.split(" ID=\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or_default();
        let new = !id.is_empty() && !known.contains(id);
        let kept = l.split(' ').filter(|a| !new || !["ID=", "CREATED=", "MODIFIED="].iter().any(|n| a.starts_with(n)));
        kept.collect::<Vec<_>>().join(" ").replace("/>", ">")
    };
    text.lines().map(line).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_script_adds_a_task_as_the_application_does() {
    let today = Local::now().date_naive();
    let d = many_tasks(today);
    // As the application saves it after a refresh.
    let mut map = MindMap::load(&d.path).unwrap();
    let update = next_steps::compute(&next_steps::snapshot(&map, &d.doc_dir));
    next_steps::apply(&mut map, &update);
    map.save(&d.path).unwrap();
    let known = std::fs::read_to_string(&d.path).unwrap();
    let due = format!("{} old", (today - Days::new(9)).format("%y/%m/%d"));

    let new = "26/12/25 電話 \"x\" <&> 😀";
    let item = |item: &str| PageItem { page: "旅行 #1".into(), item: item.into() };
    tasks::new_task(&mut map, "alone").unwrap();
    // One already due goes there like any other.
    tasks::add_to_todo(&mut map, &d.doc_dir, &[item(&due)]).unwrap();
    tasks::add_to_todo(&mut map, &d.doc_dir, &[item(new)]).unwrap();

    assert_eq!(d.output(&["add-todo", "alone", "--item"]), "{\"added\": \"alone\"}");
    let page = d.doc_dir.join("旅行 #1.md");
    let text = std::fs::read_to_string(&page).unwrap();
    d.output(&["add-todo", &due, "--page", "旅行 #1", "--item"]);
    assert_eq!(std::fs::read_to_string(&page).unwrap(), text);
    d.output(&["add-todo", new, "--page", "旅行 #1", "--item"]);
    assert_eq!(without_ids(&MindMap::load(&d.path).unwrap(), &known), without_ids(&map, &known));
    // Every line that was there is there as it was.
    let after = std::fs::read_to_string(&d.path).unwrap();
    let gone: Vec<&str> = known.lines().filter(|l| !after.lines().any(|a| a == *l)).collect();
    assert_eq!(gone, Vec::<&str>::new());
    // The page has it as its first step, with its line endings and mark.
    let expected = text.replacen("\r\n* ", &format!("\r\n* {new}\r\n* "), 1);
    assert_eq!(std::fs::read_to_string(&page).unwrap(), expected);
    assert!(d.error(&["add-todo", new, "--page", "旅行 #1", "--item"]).contains("already"));
}

/// The nodes of ToDo with what is below them, as (depth, text, link).
fn todo_tree(map: &MindMap) -> Vec<(usize, String, Option<String>)> {
    let todo = map.find_child_by_text(map.root(), "ToDo").unwrap();
    let below = map.preorder(todo).into_iter().skip(1);
    below
        .map(|n| (map.ancestors(n).take_while(|&a| a != todo).count(), map.text(n), map.link(n).map(str::to_string)))
        .collect()
}

#[test]
fn the_script_refreshes_todo_as_the_application_does() {
    let mut d = many_tasks(Local::now().date_naive());
    let (todo, dir) = (d.todo(), d.doc_dir.clone());
    let trip = dir.join("旅行 #1.md");
    let copy = |d: &mut Documents, parent: NodeId, text: &str| {
        let node = d.map.add_child(parent, &format!("{text} (旅行 #1)"));
        d.map.set_link_file(node, &trip);
        node
    };
    // A stale item, and one that holds the only node of a task page.
    copy(&mut d, todo, "gone");
    let holder = copy(&mut d, todo, "gone too");
    d.page(holder, "Only here", "---\nstatus: open\n---\n");
    // A former collection with something of the user's.
    let past_due = d.map.find_child_by_text(todo, "Past Due").unwrap();
    let noted = copy(&mut d, past_due, "noted");
    d.map.add_child(noted, "ask Bob");
    copy(&mut d, past_due, "plain");
    d.save();
    let before = std::fs::read(&d.path).unwrap();

    let removed = "\"removed\": [\"no longer there (Pack)\", \"plain (旅行 #1)\", \"Due Today\", \"gone (旅行 #1)\"]";
    let expected = format!("{{\"changed\": true, {removed}}}");
    assert_eq!(d.output(&["refresh", "--dry-run"]), expected);
    assert_eq!(std::fs::read(&d.path).unwrap(), before);

    let mut map = MindMap::load(&d.path).unwrap();
    let update = next_steps::compute(&next_steps::snapshot(&map, &d.doc_dir));
    next_steps::apply(&mut map, &update);
    assert_eq!(d.output(&["refresh"]), expected);
    assert_eq!(todo_tree(&MindMap::load(&d.path).unwrap()), todo_tree(&map));
    // Only lines of what was removed are gone, and nothing is new.
    let (before, after) = (String::from_utf8(before).unwrap(), std::fs::read_to_string(&d.path).unwrap());
    assert!(after.lines().all(|l| before.lines().any(|b| b == l)));

    let after = std::fs::read(&d.path).unwrap();
    assert_eq!(d.output(&["refresh"]), "{\"changed\": false, \"removed\": []}");
    assert_eq!(std::fs::read(&d.path).unwrap(), after);
}

#[test]
fn a_first_step_goes_where_the_application_puts_it() {
    use mind_pkm::pkm::steps::PageChange;
    let texts = [
        "### Next Steps",
        "### Next Steps\n",
        "### Next Steps\r\n\r\n* \r\n\r\n### Other\r\ntext",
        "a\n### Next Steps\n\n  note\n- one\n* two",
        "### Next Steps\n* one\r\n* two\n",
        "### Next Steps\n## Journal\n",
    ];
    for text in texts {
        let mut d = Documents::new();
        let root = d.map.root();
        d.page(root, "Plan", text);
        d.save();
        d.output(&["add-todo", "new", "--page", "Plan", "--item"]);
        let expected = PageChange::insert_first(text, "new").and_then(|c| c.apply(text)).unwrap().0;
        assert_eq!(std::fs::read_to_string(d.doc_dir.join("Plan.md")).unwrap(), expected, "{text:?}");
    }
}

/// The task page the application makes, `title` in front of the journal when given.
fn app_task_page(doc_dir: &std::path::Path, name: &str, due: Option<NaiveDate>, title: Option<&str>) -> Vec<u8> {
    let template = commands::TASK_TEMPLATE.trim_start_matches('\u{feff}');
    let page = taskpage::made_task(template, due);
    let notes: Vec<(usize, String)> = title.map(|t| (0, t.to_string())).into_iter().collect();
    let scratch = tempfile::tempdir_in(doc_dir.parent().unwrap()).unwrap();
    let today = Local::now().date_naive();
    let file = commands::new_page_file(scratch.path(), name, &taskpage::with_notes(&page, &notes), today).unwrap();
    std::fs::read(file).unwrap()
}

#[test]
fn the_script_makes_a_task_page_as_the_application_does() {
    let today = Local::now().date_naive();
    let d = many_tasks(today);
    let mut map = MindMap::load(&d.path).unwrap();
    let known = std::fs::read_to_string(&d.path).unwrap();
    let trip = std::fs::read(d.doc_dir.join("旅行 #1.md")).unwrap();
    let file = |name: &str| d.doc_dir.join(format!("{name}.md"));

    // Without a page: at the top of ToDo, and a node of its own below root >
    // Tasks, made then.
    let node = tasks::new_task(&mut map, "Book a hotel").unwrap();
    map.set_link_file(node, &file("Book a hotel"));
    tasks::add_home(&mut map, &d.doc_dir, "Book a hotel");
    assert_eq!(d.output(&["add-task", "Book a hotel"]), "{\"added\": \"Book a hotel\", \"page\": \"Book a hotel.md\"}");
    assert_eq!(std::fs::read(file("Book a hotel")).unwrap(), app_task_page(&d.doc_dir, "Book a hotel", None, None));
    assert!(d.doc_dir.join("Book a hotel.assets").is_dir());

    // Of a page: below its node only, the date as due and the text kept.
    let at = tasks::page_node(&map, &d.doc_dir, "旅行 #1").unwrap();
    let node = map.add_child(at, "call  the inn");
    map.set_link_file(node, &file("call  the inn"));
    d.output(&["add-task", "26/12/25 call: the inn", "--page", "旅行 #1"]);
    let due = NaiveDate::from_ymd_opt(2026, 12, 25);
    let expected = app_task_page(&d.doc_dir, "call  the inn", due, Some("call: the inn"));
    assert_eq!(std::fs::read(file("call  the inn")).unwrap(), expected);

    // Another one of no page, below the Tasks node that is there now.
    let top = tasks::new_task(&mut map, "Loose").unwrap();
    map.set_link_file(top, &file("Loose"));
    tasks::add_home(&mut map, &d.doc_dir, "Loose");
    d.output(&["add-task", "Loose"]);

    // Below a page whose node is in ToDo alone: that page gets one of its own.
    tasks::give_home(&mut map, &d.doc_dir, "Only in ToDo");
    let at = tasks::page_node(&map, &d.doc_dir, "Only in ToDo").unwrap();
    let below = map.add_child(at, "Inner");
    map.set_link_file(below, &file("Inner"));
    d.output(&["add-task", "Inner", "--page", "Only in ToDo"]);

    // In both; `add-todo` is `add-task --todo`.
    for (command, todo, name) in [("add-task", Some("--todo"), "Pay"), ("add-todo", None, "Pay more")] {
        let at = tasks::page_node(&map, &d.doc_dir, "旅行 #1").unwrap();
        let below = map.add_child(at, name);
        map.set_link_file(below, &file(name));
        let top = tasks::new_task(&mut map, name).unwrap();
        map.set_link_file(top, &file(name));
        let args: Vec<&str> = [command, name, "--page", "旅行 #1"].into_iter().chain(todo).collect();
        d.output(&args);
    }
    assert_eq!(without_ids(&MindMap::load(&d.path).unwrap(), &known), without_ids(&map, &known));
    assert_eq!(std::fs::read(file("旅行 #1")).unwrap(), trip);
    let listed = d.output(&["tasks"]);
    let inn = "{\"text\": \"call  the inn\", \"due\": \"26/12/25\", \"page\": \"call  the inn\", \"status\": \"open\", \"parent\": \"旅行 #1\"}";
    assert!(listed.contains(inn) || today >= due.unwrap(), "{listed}");
}

/// The names in the document directory and the bytes of the map.
fn files(d: &Documents) -> (Vec<std::ffi::OsString>, Vec<u8>) {
    let mut names: Vec<_> = std::fs::read_dir(&d.doc_dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    names.sort();
    (names, std::fs::read(&d.path).unwrap())
}

#[test]
fn a_task_page_that_cannot_be_added_leaves_nothing() {
    let mut d = Documents::new();
    let root = d.map.root();
    d.page(root, "Plan", "### Next Steps\n");
    d.save();
    std::fs::write(d.doc_dir.join("Unlinked.md"), "x").unwrap();
    std::fs::create_dir(d.doc_dir.join("Kept.assets")).unwrap();
    let before = files(&d);
    assert!(d.error(&["add-task", "Plan"]).contains("already exists"));
    assert!(d.error(&["add-task", "Kept"]).contains("already exists"));
    assert!(d.error(&["add-task", ".."]).contains("no page can be named"));
    assert!(d.error(&["add-task", "26/12/25 "]).contains("no page can be named"));
    assert!(d.error(&["add-task", "a\nb"]).contains("one line"));
    assert!(d.error(&["add-task", "new", "--page", "Missing"]).contains("no page Missing"));
    assert!(d.error(&["add-task", "new", "--page", "Unlinked"]).contains("no node of the page"));
    assert_eq!(files(&d), before);
    d.map.delete(d.todo());
    d.save();
    let before = files(&d);
    assert!(d.error(&["add-task", "new"]).contains("ToDo node is missing."));
    assert!(d.error(&["add-task", "new", "--page", "Plan", "--todo"]).contains("ToDo node is missing."));
    assert_eq!(files(&d), before);
    // Without ToDo a page still takes a task of its own.
    d.output(&["add-task", "new", "--page", "Plan"]);
}

#[test]
fn a_one_line_task_of_a_page_need_not_be_in_todo() {
    let mut d = Documents::new();
    let root = d.map.root();
    d.page(root, "Plan", "### Next Steps\n* one\n");
    d.save();
    let map = std::fs::read(&d.path).unwrap();
    d.output(&["add-task", "two", "--page", "Plan", "--item"]);
    assert_eq!(std::fs::read_to_string(d.doc_dir.join("Plan.md")).unwrap(), "### Next Steps\n* two\n* one\n");
    assert_eq!(std::fs::read(&d.path).unwrap(), map);
    assert!(d.error(&["add-task", "two", "--page", "Plan", "--item"]).contains("already"));
}

#[test]
fn what_cannot_be_added_changes_nothing() {
    let mut d = Documents::new();
    let root = d.map.root();
    d.page(root, "Plan", "no heading\n");
    d.page(root, "Steps", "### Next Steps\n* one\n");
    d.save();
    let before = std::fs::read(&d.path).unwrap();
    assert!(d.error(&["add-todo", "new", "--page", "Plan", "--item"]).contains("no Next Steps heading"));
    assert!(d.error(&["add-todo", "new", "--page", "Missing", "--item"]).contains("no page Missing"));
    assert!(d.error(&["add-todo", "new", "--page", "../文書 1/Steps", "--item"]).contains("no page"));
    assert!(d.error(&["add-todo", "a\nb", "--item"]).contains("one line"));
    assert!(d.error(&["add-todo", " ", "--item"]).contains("one line"));
    assert_eq!(std::fs::read(&d.path).unwrap(), before);
    // Without a ToDo node the page stays as it is too; nor is half a map changed.
    d.map.delete(d.todo());
    d.save();
    assert!(d.error(&["add-todo", "new", "--page", "Steps", "--item"]).contains("ToDo node is missing."));
    std::fs::write(&d.path, &before[..before.len() - 20]).unwrap();
    let map = d.path.display().to_string();
    assert!(d.error(&["add-todo", "new", "--page", "Steps", "--item", "--map", &map]).contains("not a complete map"));
    assert_eq!(std::fs::read_to_string(d.doc_dir.join("Steps.md")).unwrap(), "### Next Steps\n* one\n");
    assert_eq!(d.run(&["tasks", "--nope"]).status.code(), Some(2));
}

/// Maps written by Freeplane: rich text, an emoji as two references, icons
/// and a path of another machine.
#[test]
fn a_map_of_freeplane_on_another_machine_is_read_and_changed() {
    let d = Documents::new();
    std::fs::write(d.doc_dir.join("Plan.md"), "### Next Steps\n* one\n").unwrap();
    let map = "<map version=\"freeplane 1.12.1\">\n<!-- <node TEXT=\"no\"> -->\n<node LOCALIZED_TEXT=\"r\" ID=\"ID_1\"><hook NAME=\"x\"/>\n\
        <node TEXT=\"config\" ID=\"ID_2\">\n<node TEXT=\"docDirPath\" ID=\"ID_3\">\n<node TEXT=\"C:\\Notes\\&#x6587;&#x66f8; 1\" ID=\"ID_4\"/>\n</node>\n</node>\n\
        <node ID=\"ID_5\" LINK=\"file:/C:/Notes/%E6%96%87%E6%9B%B8%201/Plan.md\"><richcontent TYPE=\"NODE\">\n<html><head><style>p { }</style></head><body><p>\n  Plan\n</p></body></html>\n</richcontent>\n</node>\n\
        <node TEXT='ToDo' FOLDED=\"true\" ID=\"ID_6\"><icon BUILTIN=\"idea\"/>\n</node>\n<node TEXT=\"&#xd83d;&#xde00;\" ID=\"ID_7\"/>\n</node>\n</map>\n";
    std::fs::write(&d.path, map).unwrap();
    let listed = d.output(&["tasks"]);
    assert!(listed.contains("{\"text\": \"one\", \"due\": null, \"page\": \"Plan\""), "{listed}");
    d.output(&["add-todo", "two", "--page", "Plan", "--item"]);
    let changed = std::fs::read_to_string(&d.path).unwrap();
    let (before, rest) = changed.split_once("<node TEXT=\"two (Plan)\" ").unwrap();
    let (new, after) = rest.split_once("/>\n").unwrap();
    assert_eq!(format!("{before}{after}"), map);
    assert!(new.ends_with("LINK=\"%E6%96%87%E6%9B%B8%201/Plan.md\""), "{new}");
    let read = MindMap::load(&d.path).unwrap();
    let todo = read.find_child_by_text(read.root(), "ToDo").unwrap();
    assert_eq!(read.child_texts(todo), ["two (Plan)"]);
}

#[test]
fn search_finds_pages_and_attachments_by_every_keyword() {
    use std::io::Write;
    let mut d = Documents::new();
    let root = d.map.root();
    d.page(root, "計画", "\u{feff}一行目\r\n予約した ＨＯＴＥＬ です\r\n");
    d.page(root, "予約 hotel", "nothing\n");
    d.page(root, "Other", "予約 only\n");
    let assets = d.doc_dir.join("計画.assets");
    std::fs::create_dir(&assets).unwrap();
    std::fs::write(assets.join("note.md"), "hotel 予約\n").unwrap();
    std::fs::write(assets.join("broken.docx"), "no archive").unwrap();
    let mut docx = zip::ZipWriter::new(std::fs::File::create(assets.join("letter.docx")).unwrap());
    docx.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    docx.write_all("<w:p><w:r><w:t>first</w:t></w:r></w:p><w:p><w:t xml:space=\"preserve\">予</w:t><w:t>約 &amp; hotel</w:t></w:p>".as_bytes()).unwrap();
    docx.finish().unwrap();

    let paths = |args: &[&str]| -> Vec<String> {
        let out = d.output(args);
        out.lines().map(|l| l.split("\"path\": \"").nth(1).unwrap().split('"').next().unwrap().to_string()).collect()
    };
    // The one named so first; the skill and dot-directories are no documents.
    assert_eq!(paths(&["search", "予約", "Hotel"]), ["予約 hotel.md", "計画.md"]);
    assert_eq!(paths(&["search", "予約　hotel", "--limit", "1"]), ["予約 hotel.md"]);
    let mut attachments = paths(&["search", "予約", "hotel", "--scope", "attachments"]);
    attachments.sort();
    assert_eq!(attachments, ["計画.assets/letter.docx", "計画.assets/note.md"]);
    assert_eq!(paths(&["search", "予約", "hotel", "--scope", "all"]).len(), 4);
    assert!(!d.output(&["search", "mind_pkm"]).contains("\"path\""));
    assert!(
        d.output(&["search", "です"]).contains("\"matches\": [{\"line\": 2, \"text\": \"予約した ＨＯＴＥＬ です\"}]")
    );
    assert!(d.output(&["search", "letter", "--scope", "all"]).contains("\"matches\": []"));
}

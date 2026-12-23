//! The commands without a window, run as an agent runs them: the built
//! executable with its output captured (on Windows a program of the GUI
//! subsystem). Search is left out: it would use the user's own index.

use mind_pkm::mindmap::MindMap;
use std::path::Path;
use std::process::{Command, Output};

fn mind_pkm(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mind-pkm")).args(args).output().unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

/// A map whose docDirPath doesn't exist here, next to the page `計画`.
fn sample(dir: &Path) -> String {
    std::fs::write(dir.join("計画.md"), "\u{feff}### Next Steps\r\n* later\r\n").unwrap();
    let mut map = MindMap::new("root");
    let root = map.root();
    let mut parent = root;
    for name in ["config", "docDirPath", "/nowhere/at/all"] {
        parent = map.add_child(parent, name);
    }
    map.add_child(root, "ToDo");
    let page = map.add_child(root, "計画");
    let path = dir.join("map.mm");
    map.save(&path).unwrap();
    map.set_link_file(page, &dir.join("計画.md"));
    map.save(&path).unwrap();
    path.display().to_string()
}

#[test]
fn tasks_are_added_and_listed() {
    let dir = tempfile::tempdir().unwrap();
    let map = sample(dir.path());
    let doc_dir = dir.path().display().to_string();
    let missing = mind_pkm(&["tasks", "--map", &map]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(text(&missing.stderr).contains("document directory is missing.") && missing.stdout.is_empty());

    let added = mind_pkm(&["add-todo", "電話", "--page", "計画", "--map", &map, "--dir", &doc_dir]);
    assert_eq!((added.status.code(), text(&added.stdout)), (Some(0), "{\"added\": \"電話 (計画)\"}\n"));
    let listed = mind_pkm(&["tasks", "--map", &map, "--dir", &doc_dir]);
    assert_eq!(listed.status.code(), Some(0));
    let json = text(&listed.stdout);
    assert!(
        json.starts_with("[{\"section\": \"ToDo\", \"tasks\": [{\"text\": \"電話\", \"due\": null, \"page\": \"計画\"")
    );
    assert!(json.contains("\"later\""));
}

#[test]
fn wrong_arguments_are_told_on_standard_error() {
    let wrong = mind_pkm(&["tasks", "--nope"]);
    assert_eq!(wrong.status.code(), Some(2));
    assert!(text(&wrong.stderr).contains("--nope") && text(&wrong.stderr).contains("Usage:"));
    assert!(wrong.stdout.is_empty());
    let version = mind_pkm(&["--version"]);
    assert_eq!(text(&version.stdout).trim_end(), concat!("mind-pkm ", env!("CARGO_PKG_VERSION")));
}

# Tasks

## 1. Page edits (`pkm::tasks`)

- [x] 1.1 Share one scanner for Next Steps items with their notes between `next_steps` and `tasks`; verify that the existing `next_steps` tests pass unchanged and new ones cover notes, blank lines and the next heading
- [x] 1.2 Remove, replace and insert an item on the raw text, with `PageChange` and its inverse; verify with unit tests of each scenario (BOM and none, CRLF, LF, mixed, no newline at the end) and a property test that every other line stays and that the inverse restores the text
- [x] 1.3 Put a change back into a page that was edited meanwhile, and fail without the heading; verify with unit tests
- [x] 1.4 Write the page in one step inside the document directory only; verify with tests for a read-only page, a symbolic link and a page outside

## 2. Map, refresh and undo

- [x] 2.1 Build the rows of both lists from the map and the items read; verify with unit tests of the list scenarios (sections, overdue in ToDo, archived page, page linked twice, nodes with children, node links)
- [x] 2.2 Change the copies of a task on the map (complete, edit, date, add, remove, order), keeping node, icons and place; verify with unit tests
- [x] 2.3 Let undo steps carry page changes, and the refresh leave restorable items in the stored maps; verify with `Doc` tests for complete, refresh, undo, redo in every order
- [x] 2.4 Refresh of the pages only, carrying all items, and dropping outdated results; verify with app tests that deliver a result computed before an edit
- [x] 2.5 Hide `root > ToDo` by default and keep the selection on F8; update the existing filter and F8 tests and README sections, and verify with `cargo test filter` and `cargo test add_to_todo`

## 3. The Tasks view

- [x] 3.1 Tabs, View menu items, Ctrl+T, dimmed commands and the remembered view; verify with app and settings tests
- [x] 3.2 Draw both lists with sections, dates, pages, notes and folding; verify with screenshots of `tools/gui.sh` at normal and narrow widths, and an `app::perf` case with 1,000 items
- [x] 3.3 Selecting with mouse and keys, scrolling the focused row into view, selection after a task is gone; verify with app message tests
- [x] 3.4 Open Page, Show in Map, and choosing a search result's node from the Tasks view; verify with app tests
- [x] 3.5 Refresh on switching, on focus and after an editor saves; verify with app tests

## 4. Task commands

- [x] 4.1 Complete with the question about notes, for one and several tasks and pages, with open editors saved and reloaded; verify with app tests of each scenario, including a failed write
- [x] 4.2 Edit Task, Due Date and New Task with their dialogs; verify with app tests, including refused input
- [x] 4.3 Undo and redo of 4.1 and 4.2 through the files; verify with app tests for the scenarios of "Undoing changes to tasks"
- [x] 4.4 Add to ToDo, Remove from ToDo, Move to Top, Up, Down; verify with app tests
- [x] 4.5 Reorder by dragging, with the line and Esc; verify with app message tests
- [x] 4.6 The context menus for tasks, headings and empty space; verify with tests of the entries for each kind of selection
- [x] 4.7 Describe the view, its shortcuts and what it writes to pages in the README and `docs/editing-and-compatibility.md`; verify that every shortcut listed matches `keys.rs`

## 5. Integration

- [x] 5.1 In the running application (verify-in-app), on a disposable document: complete, undo, edit, postpone, add, reorder, save, and compare the pages and the map byte for byte with the originals
- [x] 5.2 Run `bash tools/check.sh` in full

## Workflow follow-up

- Merge the deltas into `openspec/specs/` and archive the change.
- Push, wait for the Release workflow, and confirm the published release.

# Proposal

## Why

Every new page started with both a `## Contents` and a `## Journal` chapter, although an ordinary page rarely needs a journal and a task page rarely needs the Contents chapter. A task's journal is the place for what was done on a day, so opening a task should make it ready for today's entry; and a day opened but never written would leave an empty dated chapter behind, so those should not pile up.

## What Changes

- A new ordinary page (New Page) no longer gets a `## Journal` chapter: it has `## Contents` with `### Next Steps` only.
- A new task page (New Task Page, Tasks view's New Task Page, Convert to Task Page) no longer gets a `## Contents` chapter (nor its `### Next Steps`): it has the front matter and a `## Journal` chapter with today's date chapter. Notes of a converted item are put in front of the Journal chapter instead of under Contents.
- Opening a task page in the page editor adds the chapter `### yy/MM/dd` for today at the top of its `## Journal` chapter (making the chapter when the page has none) and deletes the dated chapters before today that are empty. The page is written when it changed.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `document-management`: New Page's template has no Journal chapter.
- `task-page`: New Task Page's template has no Contents chapter; opening a task page keeps its journal tidy.

## Impact

- `assets/template.md` (and a template for task pages), `src/pkm/taskpage.rs`, `src/pkm/commands.rs`, `src/app/command.rs`, `src/app/tasks/mod.rs`, `src/app/editors.rs` and their tests.
- `README.md` (New Page description, task pages) and `docs/editing-and-compatibility.md`.

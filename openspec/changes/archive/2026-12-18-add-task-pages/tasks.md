# Tasks

## 1. Front matter and task pages

- [x] 1.1 `pkm::front`: read, set and remove keys keeping every other byte; verify with unit tests (comments, quotes, CRLF, no ending at the end, a missing or unclosed block, removing the last key)
- [x] 1.2 `pkm::taskpage`: status, due date, changes for both, notes, template; verify with unit tests including taking each change back
- [x] 1.3 `PageChange::Front` in `pkm::steps`; verify with a test of making and taking back, and of a value changed meanwhile

## 2. Finding and listing

- [x] 2.1 The refresh reads task pages and their parents, keeps their ToDo nodes, and lists pages with task pages below them; verify with `next_steps` tests
- [x] 2.2 The ToDo list and the list All Tasks with task pages, Others and Show Done Tasks; verify with Tasks view tests
- [x] 2.3 Rows draw the page tag, the parent and the state; verify the view is drawn and in the running application

## 3. Commands

- [x] 3.1 Complete, reopen, Cancel Task with the question about open tasks below; Due Date; Edit Task renames; Add to ToDo; verify with Tasks view tests including undo
- [x] 3.2 New Task Page (view and map), Make Task, Convert to Task Page; verify with Tasks view tests including undo
- [x] 3.3 Menus, README and `docs/editing-and-compatibility.md`; verify with the key and README tests

## 4. Integration

- [x] 4.1 In the running application (verify-in-app) on a disposable document
- [x] 4.2 Run `bash tools/check.sh` in full

## Workflow follow-up

- Merge the deltas into `openspec/specs/` and archive the change.
- Push, wait for the Release workflow, and confirm the published release.

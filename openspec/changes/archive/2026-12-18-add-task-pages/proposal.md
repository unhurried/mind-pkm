# Proposal

## Why

A task is a line of a page's Next Steps: it has no notes of its own beyond indented lines, no attachments, no journal, and completing it deletes it. The data model under discussion (tasks as pages that keep their journal and stay as a record) needs the page itself to be the task. The first step is to support both: the lines as they are, and pages that are tasks, so that the use of both can be judged before going further. Nothing that exists is removed.

## What Changes

- A **task page** is a page whose front matter has a `status` (`open`, `done`, `cancelled`), optionally a `due` date (`yy/MM/dd`) and a `done` date written by the app. The page is the original; the map only holds its node. A page is made a task when it is created or by Make Task, and not made an ordinary page again.
- A task page can be anywhere on the map, also below the node of another page (the refresh now keeps such nodes, see `list-all-next-steps-on-the-map`). The Tasks view collects the open task pages by itself.
- The list **All Next Steps** becomes **All Tasks**: under each page's heading, its items and the task pages below its node; task pages below no page are under Others; Show Done Tasks lists done and cancelled ones.
- Task pages that are due join Past Due and Due Today of the ToDo list; one put into `root > ToDo` (Add to ToDo) is in the section ToDo, where it is ordered by hand.
- **Complete** marks a task page done (`status: done`, `done: <today>`) and keeps page and node; on a done or cancelled one it opens it again. **Cancel Task** marks it cancelled. A question comes first when tasks below it are still open. **Due Date** writes `due:`; **Edit Task** renames the page. Undo and redo take all of it back.
- New: **New Task Page** (PKM menu on the map, and in the Tasks view below the selected page or in ToDo), **Make Task** (adds the front matter to the selected page nodes), and **Convert to Task Page** (an item of Next Steps becomes a task page below its page's node, with its date as `due` and its notes in the page).
- Out of scope: recurring tasks, a hold state, archiving single tasks, change history, collecting the journals of tasks below a page, and limiting where a journal can be written.

## Capabilities

### New Capabilities
- `task-page`: the front matter of a task page, how task pages are found, and the commands that make them.

### Modified Capabilities
- `task-view`: the lists, rows, menus, completing, editing, dating, adding to ToDo, with task pages.
- `task-management`: a task page put into ToDo is no stale copy.
- `document-management`: renaming a page also renames a ToDo node named like it.

## Impact

`src/pkm/` (new `front` and `taskpage` modules; `steps` gets a front matter change; `next_steps` reads task pages; `tasks` builds their rows; `commands` splits the creation of a page file), `src/app/` (the Tasks view, commands, menus, dialogs), `README.md`, `docs/editing-and-compatibility.md`. No new dependencies. Pages written by this feature have a front matter block at their very top, before the `[assets]` line; older versions show it as text.

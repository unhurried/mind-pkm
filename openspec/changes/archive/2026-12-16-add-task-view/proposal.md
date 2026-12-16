# Proposal

## Why

Tasks are shown as map nodes, where they are hard to work with: the node menu is about structure (child nodes, folding, links), Open does nothing on a ToDo item copied from a page, rewording such an item makes the next refresh delete it, and finishing a task means opening its page and deleting the line by hand. The map also shows only the first three Next Steps of each page, so the rest can neither be seen nor added to ToDo.

## What Changes

- A **Tasks view** in the map window, switched with the map (tabs in the menu bar, Ctrl+T). It shows the same `.mm` nodes and pages; no file format changes.
- Two lists: **ToDo** (Past Due, Due Today and the hand-ordered ToDo items) and **All Next Steps** (every item of every page, grouped by page).
- **Complete** removes a task from its page's Next Steps as well as from ToDo, asking first only when notes are indented below it. **Edit Task** and **Due Date** change the page too. All of them can be undone.
- **New Task** adds to the top of ToDo, or to the top of a page's Next Steps.
- A right-click menu made for tasks, without the structural map commands.
- The map's default filter hides `root > ToDo`; `a` and `t` (F5) still show it. Add to ToDo (F8) therefore keeps the selection on the map instead of selecting the copies.
- Out of scope: a panel beside the map or a window of its own, recording finished tasks in the Journal, recurring tasks, priorities, and searching or filtering within the lists.

## Capabilities

### New Capabilities
- `task-view`: the Tasks view, its lists, commands and right-click menus, and the changes it makes to pages.

### Modified Capabilities
- `task-management`: Add to ToDo (F8) keeps the selection; a refresh also follows the Tasks view's changes to pages.
- `map-filter`: the default filter also hides `root > ToDo`.
- `mindmap-editing`: Undo and Redo also take back and repeat the Tasks view's changes to pages.
- `application-shell`: the menu bar holds the view tabs; the view last shown is remembered.

## Impact

`src/pkm/` (a module for changing a page's Next Steps, the refresh, the filter, Add to ToDo), `src/app/` (a module for the Tasks view, undo history, menus, keys, dialogs, settings), `README.md` and `docs/editing-and-compatibility.md`. No new dependencies. Until now only renaming a page, Add Assets and the page editor wrote to existing pages; the Tasks view becomes another writer.

# Proposal

## Why

The map shows only the first three Next Steps of a page as children of its node. That limit came from the add-on, where a longer list cluttered the map; here the Tasks view lists every item, and the limit now only keeps the remaining items off the map (they cannot be put into ToDo with F8 or found with Show in Map). It also blocks the next steps toward tasks as pages: a page node's children are replaced wholesale by the refresh, so a page placed below another page node (a task page below its project page) would be deleted at the next refresh.

## What Changes

- The refresh makes a page node's children **all** of the page's Next Steps items, not the first three.
- The refresh only manages the children that link nothing (the copies of items). Children that link a file, a directory or another node, such as the node of a page put below a page node, are kept and stay after the items.
- The status bar warning for nodes put under a page node says that only children linking nothing are replaced.
- Out of scope: any new kind of page (see the changes that follow), and a limit that could be set per page.

## Capabilities

### Modified Capabilities
- `task-management`: Next Steps sync (all items, linked children kept), Nodes put under a page node (warning), Stale ToDo items and Due Today and Past Due (wording).

## Impact

`src/pkm/next_steps.rs` (the sync), `src/pkm/tasks.rs` (finding the copy of an item below a page node, and what is deleted with a page node), `src/app/command.rs` (the warning), `README.md` and `docs/editing-and-compatibility.md`. No file format change; a map refreshed by this version shows more children than before, which an older version reduces to three again.

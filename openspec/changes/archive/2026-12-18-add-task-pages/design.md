# Design

## Context

The page is the original of a task's state, as a line of Next Steps is for an item: the map holds only the node that links the page. `pkm::steps` already changes a page by exactly the lines concerned and gives a `PageChange` whose inverse takes it back; `Doc` keeps undo steps that carry such changes; the refresh reads every page once in the background.

## Decisions

- **Front matter, written once.** `pkm::front` reads and sets single keys of the block between `---` lines at the top of the page without touching anything else (other keys and their comments, line endings, the byte-order mark). Removing the last key removes the block, so that taking back Make Task leaves the page as it was.
- **A task page has a `status`.** `pkm::taskpage` reads it (`open` for any value but `done` and `cancelled`, so that a page written by hand is not lost), the due date as written, and builds the changes for a status and a due date. The template of the page gets the block in front (`made_task`): a custom `template.md` keeps working.
- **One more page change.** `PageChange::Front { key, from, to }` sets a key; it is made only when the key has `from` or `to` already, so that taking it back works on a page edited since and fails visibly on one whose status changed meanwhile.
- **The refresh finds task pages.** `Update.task_pages` has every task page with a node outside `archive` (name, state, the page its node is below, whether it has a node among ToDo's children); a ToDo node named like a task page and linking it is no stale copy. Reading is the same single pass as for Next Steps.
- **The map lists, the pages decide.** `tasks::todo_list` and `tasks::page_list` build rows from the map and these task pages. A task page not in ToDo is the row `TaskId::Page(name)`; one in ToDo is the node's row (`TaskId::Node`) so that ordering and removing work as for any ToDo node.
- **A done task leaves ToDo.** Completing a task page whose node is in ToDo deletes that node (as completing a task deletes its copy); the page node elsewhere stays. Undo brings both back as one step.
- **Rename reuses Edit (F2)** of the map (`App::rename_doc`), which forgets the undo history as it does there.
- **Creating** reuses `commands::new_page`'s file creation (`new_page_file`); Convert to Task Page creates the page first and then removes the item as one step with the map change; undoing it leaves the page file (as an undone New Page does).
- **Alternatives:** the status in a `### Task` section of the body keeps the `[assets]` line first but can be deleted by accident and is more work to parse; the state on the map (icons, node text) is not in the page. Neither lets the page be the original.

## Risks / Trade-offs

- [The front matter is above the `[assets]` link line] → Typora and the page editor show it as a block; the line stays the first line of the body.
- [Page names are file names: equal names collide] → creating refuses an existing page and says so.
- [A task page below a page node makes the map longer] → the filter and folding apply as before.

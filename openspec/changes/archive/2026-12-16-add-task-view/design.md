# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- A ToDo item is a copy (`<item> (<page>)` linking the page); the page's line is the original. The refresh (`pkm::next_steps`: `snapshot`, `compute` off the UI thread, `apply`) deletes copies whose text is gone from the page, so a task can only be changed by changing both.
- `Doc` keeps undo and redo as whole maps, and `apply_refresh` applies a refresh to those maps too. Files are never undone; a page rename calls `forget_undo`.
- Commands that write pages save and reload the open editors around it (`save_editors_of`, `editors_reload`).
- `PageText` and `write_page` normalize a page (they add the byte-order mark), which is fine for the editor but more than a one-line change may do.

## Goals / Non-Goals

**Goals:** the `.mm` nodes and the pages stay the only storage, so Freeplane, the refresh and other tools reading `root > ToDo` keep working; the rules for changing pages are pure functions, testable without windows.

**Non-Goals:** a general undo for files; caching tasks on disk; a virtualized list (about 200 rows of text in practice; `app::perf` tells whether it is enough).

## Approaches considered

| | Trade-off |
|---|---|
| **A. A second view in the map window (chosen)** | Full width for long texts; shares saving, undo, search and dialogs. Map and tasks are not visible together. |
| B. A panel beside the map | Both visible, but task texts (up to some 60 characters) get little room and the map shrinks. |
| C. A window of its own | Fits beside an editor, but needs its own focus, geometry, dialogs and closing rules, and two windows editing one undo history. |

The list is built as one function from the state to a widget, so that B or C stays possible.

## Decisions

- **`pkm::steps` and `pkm::tasks`: page edits and rows without UI.** `steps` holds the scanner for items and the page edits `remove`, `replace` and `insert` as functions from text to text plus a `PageChange` describing what was done, and writes the page. `next_steps` uses the same scanner, so both agree on what an item is. `tasks` builds the rows of both lists from the map and the items read, and changes the copies of a task on the map. Items are found by text, the first match counting; a page has no reason to list the same text twice.
- **Page edits work on the raw text** (after decoding UTF-8) by line ranges, each line with its own ending, so the byte-order mark and mixed line endings stay. An inserted line takes the ending of its neighbour. The file is replaced through a staged file in the same directory, with a variant of `stage_page` that writes the bytes as given, after `paths::resolve_inside`.
- **Order of a change:** save the page's open editors (refusing when one is dirty and its file changed on disk), write the page, reload the editors, then change the map as one recorded step. A failed write leaves map and history alone. With tasks of several pages, those whose page fails stay and are reported; the others are one step.
- **The map is changed directly** (the ToDo copy, the copies in Due Today and Past Due, the page node's child), not left to the refresh, so the list answers at once and a hand-ordered item keeps its node. The refresh that follows only fills the gaps, such as the new third child.
- **Undo steps carry their page changes.** Each step of the undo and redo history has the `PageEdit`s (a file and its `PageChange`s) to make when it is gone to: the inverse of those made. `App` makes them in the files and `Doc` puts the inverse of those that succeeded into the opposite step. A change is inverted by what it did, not by restoring the old file: a removed block goes back in front of the item that followed it, else behind the one before it, else to the top of the Next Steps; without the heading it fails with a message. Alternative: keep the whole page text - it would drop whatever was written to the page since.
- **The refresh leaves restorable items in stored maps as it is.** A refresh deletes stale items by the node ids found in the current map, where a completed task has no node any more, so the copies in the stored maps stay without further rules (covered by tests).
- **Outdated refreshes are dropped.** `App` counts page edits; a refresh carries the count it started with and is thrown away and started again when it differs. Otherwise a node reworded meanwhile would be deleted by its id.
- **Two kinds of refresh:** the existing one (pages and search index) and one of the pages only, for the Tasks view's triggers. `Update` also carries all items of each page with their notes, which the list All Next Steps shows.
- **State** lives in `app/tasks/` (`TaskView`: shown or not, the list, and of each list the selection and scroll position; folded headings). Its commands are also in a menu of the menu bar, Task, where they can be found and learned without a right-click. A selected row is known by its node in ToDo, else by page and item text, so it survives a refresh. The map's selection is left alone.
- **Commands:** `Command` gets the task commands and the view switches; `keys.rs` maps keys by the view shown. `MENUS` stays one table: `menu_dropdown` already dims an item whose `on_command` gives None. The task menu's entries are computed from the selection, unlike the constant `NODE_MENU`. Labels are English like the other menus.
- **Dialogs, not editing in the row,** for a task's text, date and new tasks: `Dialog::Input` exists and handles input methods; the in-place editor is tied to the map's nodes.
- **`Filter::HideArchive` hides `root > ToDo`**; its label becomes `hide archive and ToDo`. F8 on the map would otherwise select hidden nodes and throw the selection to the root, hence the changed F8. The `t` and `d` filters stay for those who use them.

## Risks / Trade-offs

- [A click on a check box deletes a line from a page] → the status bar names the task and Ctrl+Z; notes are asked about; the page edit is tested as a property (nothing else changes) and against byte-exact fixtures.
- [The page is written at once, the map only when saved] → closing without saving leaves the ToDo copy in the file; the next refresh deletes it as stale. A task without a page comes back, as any unsaved edit does.
- [Existing maps open without ToDo on the map] → the Tasks tab is always visible, and the filter `a` shows it; the README says so.
- [Page edits on the UI thread] → one small file per page, as Add Assets does today.
- [Reading every page when the window gets the keyboard back] → in the background, and at most one at a time.

## Migration Plan

None: no format or settings change that older versions could not read. A setting that is missing means the map is shown, as today.

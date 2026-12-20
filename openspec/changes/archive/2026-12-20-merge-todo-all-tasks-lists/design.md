# Design

## Context

`pkm::tasks::todo_list` builds the sections Past Due, Due Today and ToDo from the map alone; `page_list` builds the headed sections of All Tasks from the pages read in the background. `TaskView` keeps a `TaskList` (saved in the settings), a `Place` (selection, focus, scroll) per list, and the sections of the list shown. `Task.children` (child nodes, or the notes of an item) is read only by the row view. See proposal.md for the motivation.

## Goals / Non-Goals

**Goals:**
- One function builds all four sections; the app keeps one place for selection and scroll.
- Everything that works on ToDo (ordering, drag, Add/Remove, completion, undo) keeps working on the section ToDo as it is.

**Non-Goals:**
- No change to the Next Steps refresh, the Past Due / Due Today collections, task pages or what is written to pages and the map.
- No change to the completion question (it reads the notes and children from the pages and the map, not from `Task.children`).

## Decisions

- **One builder.** `todo_list` and `page_list` become one `task_list(map, doc_dir, pages: Option<&[PageSteps]>, task_pages, show_done, today)`. The ToDo sections are made as before (and exist only with a ToDo node); Others is appended when `pages` is read. When the map has no ToDo node and the pages are not read, the list is empty and shows `Reading the pages...`; when both are done and nothing is listed, `No tasks.`.
- **Others is the old All Tasks without headings.** Its pages and their order are those of `page_list`; the rows of all pages are flattened into one section. Duplicates are dropped by `PageItem`: items with a copy among the children of `root > ToDo` or of its two collections (`items_in_todo` also reads the collections), and task pages that are `in_todo` or open and due up to today (those are in Past Due / Due Today). Done and cancelled task pages (Show Done Tasks) are listed in Others unless in ToDo.
- **`Heading` loses `Page(_)`.** The headings are PastDue, DueToday, ToDo, Others; the heading-selected state of `Place` and the click handlers stay for them. The right-click of a heading opens the list menu, so the `Page` menu, `MenuOf::Page` and `selected_page` go.
- **`Task.children` goes.** The row view no longer reads it; `own_children`, `children_of_copies` and `note_lines` stay for the completion question. `Task.in_todo` stays: it separates the ToDo section's own nodes (movable, removable) from copies in the collections, and tells Add to ToDo what is already there. Only its `in ToDo` label in the row is dropped.
- **One `Place`, no `TaskList`.** `TaskView::list`, `places: [Place; 2]`, `TaskMsg::List`, `show_list`, the list bar and `settings::task_list/set_task_list` are removed; the `task_list=` line of an old settings file is not read. `listed` no longer includes the list.
- **New Task in Page** is a `TaskCommand` that reuses `InputAction::NewTask(Some(page))` with the page of the focused task. New Task uses `NewTask(None)`; New Task Page uses `page_for_new` (the focused task's page when that task is not in the ToDo sections, else none), which replaces the heading-based rule.
- **Page names on one line.** The cell at the right end is no longer a share of the row (`PAGE_PORTION`); it is as wide as its text, with the name cut to a fixed number of display columns (wide characters count double) and `…` appended, wrapped in a tooltip showing the full name. The text takes the rest of the row. The task page mark `<page> · page · <state>` is cut the same way.
- **Alternatives.** Measuring the text with iced to cut at the available width was rejected: it needs the row's final width at layout time and the fixed cut is predictable; the tooltip keeps the full name reachable. Keeping a hidden second list behind a shortcut was rejected as the switch is what is being removed.

## Risks / Trade-offs

- [A task listed once may be harder to find under the page it belongs to] → every row shows its page at the right end, and Show in Map and Open Page work from any row.
- [The fixed cut of page names may cut a name that would have fitted, or leave long names in narrow windows] → the full name is in the tooltip; the cut is a constant that is easy to tune.
- [Selection and scroll were remembered per list] → one list, so a single place is enough.

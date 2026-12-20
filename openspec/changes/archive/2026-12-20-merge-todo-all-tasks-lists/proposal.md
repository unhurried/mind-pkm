# Proposal

## Why

The Tasks view has two lists, ToDo and All Tasks, switched with a bar of its own that takes a row of the window. Each page's tasks are split under their own headings, rows repeat the notes and child nodes of their tasks, and long page names wrap to a second line, so a list of tasks grows long and is hard to scan. One list that shows everything, one task per row, is wanted instead.

## What Changes

- The Tasks view shows a single list in four sections: Past Due, Due Today, ToDo and Others. The switch between ToDo and All Tasks, its bar, and the persisted choice of list are gone.
- ToDo holds what it holds today (the other children of `root > ToDo`) and stays freely orderable. Others holds the Next Steps items and open task pages that are in no earlier section, in the order of the pages on the map, without a heading per page.
- A task appears once: an item or task page that is in ToDo, Past Due or Due Today is not listed again in Others. The `in ToDo` mark and the page headings (with their context menu and the heading-based New Task) are removed.
- A task row never shows the child nodes of its node or the notes of its item. The question asked before completing a task with notes or children still lists what is deleted.
- The page name at the right end of a row stays on one line: a long name is cut with an ellipsis and shown in full when the pointer rests on it. A task page's mark reads `<parent page> · page · <state>`.
- New Task always adds to the top of ToDo. A new command New Task in Page adds an item to the first place of the Next Steps of the selected task's page. New Task Page goes below the page of the selected task in Others, and to the top of ToDo otherwise.
- Show Done Tasks is available at all times.
- Without a ToDo node the list shows Others alone instead of a message; while the pages are being read, it shows the sections of ToDo without Others.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `task-view`: one list of four sections instead of the lists ToDo and All Tasks; rows without children or notes and with a one-line page name; New Task, New Task in Page, New Task Page, Show Done Tasks and the context menus adapted.
- `application-shell`: the settings remember only whether the map or the Tasks view was shown, not a list.

## Impact

- `src/pkm/tasks.rs` (one list function, `Heading`), `src/app/tasks/mod.rs` and `view.rs` (no list switch, one place for selection and scroll, new command, menus, row layout), `src/app/settings.rs`, `src/app/command.rs`, `src/app/view.rs` (menus), `src/app/perf.rs`, their tests, `README.md`.
- No change to the map file, the pages or the Next Steps synchronization.

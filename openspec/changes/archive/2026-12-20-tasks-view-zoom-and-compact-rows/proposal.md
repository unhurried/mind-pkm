# Proposal

## Why

The Tasks view has a fixed text size, so it cannot be enlarged for reading or shrunk to see more tasks at once, while the map and the page editor can. Its rows also leave a lot of empty space above and below each task, so fewer tasks fit on the screen. The sections are ordered Past Due, Due Today, ToDo, Others, which puts the tasks the user plans to do (ToDo) below what is already overdue; ToDo should come first.

## What Changes

- The Tasks view can be zoomed like the map: Ctrl+wheel, View → Zoom In / Zoom Out / Reset Zoom and Ctrl++ / Ctrl+- / Ctrl+0 act on the view shown. The zoom of the Tasks view is its own, kept apart from the map's, and is remembered across restarts.
- The space above and below each task row is smaller.
- The sections are ordered ToDo, Due Today, Past Due, Others.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `task-view`: zooming the list, tighter rows, the new order of the sections.
- `application-shell`: the settings also hold the zoom of the Tasks view.

## Impact

- `src/pkm/tasks.rs` (order of the sections), `src/app/tasks/view.rs` and `mod.rs` (zoom, spacing), `src/app/command.rs`, `src/app/settings.rs`, `README.md`, and their tests.
- No change to the map file, the pages or the Next Steps synchronization.

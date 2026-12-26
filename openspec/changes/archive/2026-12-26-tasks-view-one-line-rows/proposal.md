# Proposal

## Why

Task texts wrap, so rows have uneven heights and it is hard to see where one task ends and the next begins. When the list scrolls, the scroll bar is drawn over the right margin and leaves only 2px of it.

## What Changes

- Each task is one line. A text that does not fit ends with `…`, and the whole text is shown while the pointer rests on it.
- A thin horizontal line separates adjacent tasks of a section, and each row gets 1px more room above and below its text.
- While the scroll bar is shown, the list is narrowed by its width, so that the right margin stays.

## Capabilities

### New Capabilities

### Modified Capabilities
- `task-view`: task rows are one line instead of wrapped; new requirements for the lines between tasks and for the room beside the scroll bar.

## Impact

`src/app/tasks/view.rs` and a new widget for a line cut to its width (iced 0.14 has no ellipsis). No change to files, maps or pages.

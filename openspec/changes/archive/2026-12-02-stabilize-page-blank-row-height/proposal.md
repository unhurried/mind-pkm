## Why

Typing on an editable row in a run of blank rows can move the caret or neighboring blocks when the row becomes a paragraph.

## What Changes

- Give each editable blank row the same spacing as a one-line body paragraph at that position.
- Keep the layout stable when a blank row is focused and filled with text that fits on one line.

## Capabilities

### Modified Capabilities

- `page-editor` covers the spacing and layout of editable blank rows.

## Impact

Page view layout and its regression tests.

## Why

A blank row can sit flush against the preceding block until text is typed. Enter at the end of a list item's text can also skip over its table or other child blocks.

## What Changes

- Give the first editable blank row after a block the spacing of a paragraph.
- Insert an editable blank row inside a list item before its first child block when that child is a table or another non-list block.

## Capabilities

### Modified Capabilities

- `page-editor`: Specify blank-row spacing and Enter before child blocks.

## Impact

Rendered page editing, Markdown blank rows, and list-item Enter behavior.

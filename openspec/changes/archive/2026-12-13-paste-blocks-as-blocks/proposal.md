# Proposal

## Why

Pasting a list, a heading or a code block in the middle of a line of the page view glues its first and last lines to the text around the cursor: `ac` with a list pasted after `a` reads `a- i1` / `- i2c`, and a list pasted into a new list item gives `- - x`.

## What Changes

- Block elements pasted with Ctrl+V into a paragraph, heading, list item or footnote definition become blocks of their own, the text around the cursor split off from them.
- List items pasted into a list item become items of that list, replacing an empty one.
- Ctrl+Shift+V keeps inserting the text at the cursor as it is.

## Capabilities

### New Capabilities

### Modified Capabilities

- `page-editor`: pasting block elements.

## Impact

`src/markdown/fragment.rs`, `src/app/editor/copy_paste.rs` and `page.rs`. No file format change.

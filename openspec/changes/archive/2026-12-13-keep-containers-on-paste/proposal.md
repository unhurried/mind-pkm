# Proposal

## Why

In the page view, text of several lines that goes into or out of a quote or list item loses the structure: pasting two paragraphs into a quote leaves the second one outside it, replacing or deleting selected blocks breaks the quote, and copying from a quote puts stray `>` markers on the clipboard. Quotes and list items are expressed by line prefixes (`>`, indentation), and only some editing paths add or remove them.

## What Changes

- Text of several lines pasted or inserted (files, images, dragged assets) into a block gets the prefixes of the quotes and list item the block is in.
- Pasting or typing over selected blocks, and deleting them, keeps the remaining quotes intact.
- Copying leaves out the prefixes of the containers the selection is only a part of; a quote selected as a whole keeps its `>`.
- Math and HTML blocks inside quotes and list items are edited without the prefixes, as the specification already requires.

Out of scope: inserting pasted block elements (lists, headings, code) as blocks of their own in the middle of a line of text.

## Capabilities

### New Capabilities

### Modified Capabilities

- `page-editor`: pasting, copying, replacing and deleting inside quotes and list items.

## Impact

`src/markdown/` (a new module for moving text in and out of containers), `src/app/editor/page.rs`, `editing.rs`, `copy_paste.rs` and `view/`. No file format change.

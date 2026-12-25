# Proposal

## Why

Shift+Enter breaks a line with a newline in the source, which other Markdown viewers show as a space. And while the cursor touches a `<br>` tag, the page shows the tag without breaking the line, so the lines jump together.

## What Changes

- Shift+Enter in a paragraph, list item or quote inserts `<br>` on the same source line. Headings, code-like blocks, table cells (already `<br>`) and the source mode stay as they are.
- Where a `<br>` would not be read as a tag (inline code, inline math) Shift+Enter keeps inserting a newline; in an empty list item or quote line it does nothing.
- A `<br>` shown as written at the cursor is followed by a line break, in paragraphs, headings, list items, quotes and table cells.
- A press on an empty line made by `<br>` tags puts the cursor after the tag, not at the start of the block.
- Backspace right after a `<br>` and Delete right before it remove the whole tag.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `page-editor`: Shift+Enter, how a `<br>` at the cursor is shown, and how it is deleted.

## Impact

- `src/markdown/edit.rs` (Shift+Enter), `src/markdown/live.rs` (the revealed tag), `src/app/editor/page.rs` (Backspace / Delete), `src/app/editor/view/inline.rs` (presses on empty lines).
- Existing files are not rewritten; their newlines still show as line breaks.

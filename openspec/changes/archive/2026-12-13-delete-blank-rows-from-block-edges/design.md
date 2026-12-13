# Design

## Context

Editable blank rows have their source range, and the arrow keys already find the row shown next to the active block (`Page::enter_blank_paragraph`). See proposal.md for the motivation.

## Goals / Non-Goals

**Goals:** remove one blank row when Backspace or Delete at a block's edge would otherwise cross the rows.

**Non-Goals:** change what Backspace does to block markers (headings, quotes, list items), or Delete next to code blocks and tables without blank rows.

## Decisions

- Take the row the arrow keys would enter: the nearest shown row between the block and the block before (Backspace) or after (Delete), also at the start or end of the page.
- Backspace removes a row only where its own rule would leave the block: the rule's caret lands before the block, or no rule applies at the shown start. So a heading's `#` or a list item's marker goes first, as before. An empty code block is removed, as before.
- Delete removes a row with the caret at the shown end of the block, nothing selected.
- The caret keeps its place in the block: after Backspace it shifts back by the removed length. Each removal is one undoable edit.

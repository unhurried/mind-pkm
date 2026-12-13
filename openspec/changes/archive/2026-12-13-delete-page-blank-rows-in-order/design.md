# Design

## Context

Each blank row has its source range and the index of the block after it, so rows with the same index lie between the same two blocks. See proposal.md for the motivation.

## Goals / Non-Goals

**Goals:** choose the caret position after a blank row is deleted.

**Non-Goals:** change which source line is removed, or how blank rows are found and shown.

## Decisions

- Take the neighboring row from the rows of the page before the edit: the previous one for Backspace, the next one for Delete, if it lies between the same blocks. A row above keeps its offset and a row below shifts by the removed length, so the page need not be parsed a second time.
- Move to a neighboring row even when its quote or list container differs. It is the row shown next to the deleted one.

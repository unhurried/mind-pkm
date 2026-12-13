# Proposal

## Why

Backspace at the start of a block removes every editable blank row above it at once and joins the block to the one before, although the rows are shown and edited one by one. Delete at the end of a block does the same with the rows below, and does nothing at the end of the last block when blank rows follow it.

## What Changes

- Backspace where it would join the block to the one before, or move the caret into it, removes only the nearest editable blank row above the block. The caret stays at the start of the block.
- Delete at the end of a block removes only the nearest editable blank row below it. The caret stays at the end of the block.
- Without such a row, Backspace and Delete work as now.

## Capabilities

### New Capabilities

### Modified Capabilities

- `page-editor`: Backspace and Delete at the edges of a block next to editable blank rows, which no longer join across them.

## Impact

Backspace and Delete in the page view and their regression tests. Blocks without editable blank rows beside them are edited as before.

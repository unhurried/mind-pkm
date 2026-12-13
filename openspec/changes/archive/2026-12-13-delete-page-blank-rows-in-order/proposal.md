# Proposal

## Why

Backspace in a blank row of the page view removes the row, but moves the caret past the remaining blank rows to the end of the block before. Pressing it again to remove the next row deletes that block's text. Delete does the same toward the block after.

## What Changes

- After Backspace removes a blank row, the caret moves to the blank row directly above it between the same blocks. Without one, it goes where it does now.
- After Delete removes a blank row, the caret moves to the blank row directly below it between the same blocks. Without one, it goes where it does now.

## Capabilities

### New Capabilities

### Modified Capabilities

- `page-editor`: where the caret goes after a displayed empty paragraph is deleted.

## Impact

Deletion of blank rows in the page view and its regression tests. The saved Markdown is the same as before.

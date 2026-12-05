## Why

Undoing an attachment rename can break the page's links to the attachment. Moving from Find to Replace with the keyboard currently requires a mouse click.

## What Changes

- Undo and redo an attachment's new name and the corresponding Markdown destinations together.
- Move keyboard focus between the Find and Replace fields with Tab and Shift+Tab.

## Capabilities

### Modified Capabilities

- `page-assets` covers undo and redo for attachment renames.
- `page-editor` covers keyboard focus in the find and replace bar.

## Impact

The page editor's undo history, assets pane, and keyboard handling.

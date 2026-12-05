# Proposal

## Why

The page editor displays the first blank line between a heading and its paragraph as an editable row. Deleting that row and saving removes a conventional Markdown separator even though the parser still recognizes both blocks.

## What Changes

- Represent one existing blank line between independent Markdown blocks as block spacing in the page view, including where the parser accepts adjacent blocks without it.
- Keep additional blank rows editable. Preserve list spacing, quote ownership, and blank lines belonging to code, math, or YAML.
- Apply the same separator rule when an Enter command adds an empty row beside a block or when typing into a blank row creates a new paragraph. Keep those changes local and undoable.
- Preserve existing source when opening or saving a page without edits. Source mode remains direct editing of the Markdown file.

## Capabilities

### New Capabilities

### Modified Capabilities

- `page-editor` covers the display, editing, and protection of block separators.

## Impact

The change affects Markdown blank-line classification, page-view navigation and editing, and their regression tests. It uses the existing source-edit and save paths.

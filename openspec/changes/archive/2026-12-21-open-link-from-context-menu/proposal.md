# Proposal

## Why

A link in the page view can be followed only with Ctrl+click, which is easy to miss and awkward on a trackpad. Right-clicking a link should offer to open it, as in other editors.

## What Changes

- Right-clicking a rendered link, in a rendered block or in the active block shown as rendered text, adds Open Link at the top of the page's right-click menu. Choosing it follows the link as Ctrl+click does.
- The rest of the menu and where the right click leaves the cursor are unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `page-editor`: the page context menu offers Open Link on a link (a new requirement).

## Impact

- `src/app/editor` (pointer, message, menu view, hit info of rendered text, live text widget) and their tests.
- No change to the Markdown, the map file or the document directory.

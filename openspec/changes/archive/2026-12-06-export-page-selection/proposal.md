## Why

The page editor can export a full page as HTML or PDF. Selection export would let users share an excerpt, including a nested list whose selected items start at the top level of the exported document.

## What Changes

- Add **Export Selection as HTML…** and **Export Selection as PDF…** to the page view's File menu.
- Export the selected text or blocks with their formatting. Keep the relative nesting of selected list items and promote items whose ancestors fall outside the selection.
- Use the existing export styling, resource loading rules, and background PDF generation for selection exports.

## Capabilities

### Modified Capabilities

- `page-export` gains selection export in HTML and PDF.

## Impact

The page editor captures the selection when the command is invoked. Both output formats use the same excerpt and the existing export pipeline. The default file names are `<page>-selection.html` and `<page>-selection.pdf`.

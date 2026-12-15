# Proposal

## Why

Images in the page view are scaled down to the column, so details of screenshots and diagrams cannot be read, and there is no way to copy a shown image or to change how large and how framed it appears.

## What Changes

- Clicking a shown image enlarges it over the editor window (wheel zoom, drag pan, Esc / × / outside click close). **The click no longer places the cursor.**
- Right-clicking a shown image opens a menu of its own: enlarge, copy the image, edit its source, add or remove a 1px black border, and pick a display size of 25–200% of the image's original size (never wider than the page).
- Size and border are stored in the page as `<img style="zoom:50%; border:1px solid black;">`; the image returns to `![]()` when neither applies.
- The editor honors `zoom` and `border` on `<img>`, as do HTML and PDF exports.
- Renaming an asset also rewrites `<img src>` references.
- Images inside table cells are out of scope (a table cell shows its image only while it is edited), as are stepping between images and enlarging Mermaid diagrams.

## Capabilities

### New Capabilities
- `image-view`: enlarging a shown image and the actions of its right-click menu.

### Modified Capabilities
- `markdown-rendering`: size and border of `<img>` with `zoom` / `border` styles.
- `page-editor`: the page context menu does not open on images.
- `page-assets`: renaming rewrites `<img src>` too.
- `page-export`: exports keep size and a 1px border.

## Impact

`src/app/editor/` (page image widget, viewer, menu, clipboard), `src/markdown/` (image attributes, rewriting an image, rename, export sanitizer). `resvg` becomes a direct dependency (already in the tree) to copy SVG images as bitmaps.

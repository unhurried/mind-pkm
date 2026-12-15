# Design

## Context

Rendered images are iced `image` / `svg` widgets (`view/blocks.rs`), the block being edited draws them itself (`live_text.rs`), and a table cell draws one only while it is edited. A press on an image places the cursor. `<img>` keeps only `width`.

## Goals / Non-Goals

Goals: see proposal. Non-Goals: images in table cells, stepping between images, Mermaid diagrams, resizing by dragging.

## Decisions

- **One sizing rule.** `ImageLook::size(natural, limit)` serves the rendered widget and the live text, so an image does not change size when its block becomes active. The natural size is measured in layout. `zoom` is relative to image pixels and is not multiplied by the editor's zoom, like an image without attributes today.
- **Own widget for rendered images** (`page_image.rs`): measures, draws the frame, and reports press, release over the image (a click) and right press. Alternative: wrap iced's widgets in `mouse_area` - they cannot scale by a fraction of the natural size.
- **The viewer is editor state plus a drawing widget.** Scale and offset are pure functions of the window size and the natural size, testable without windows. Alternative: iced's `image::Viewer` - no SVG, no percentage, no initial "not larger than original".
- **Keys** go through the existing `modal` wrapper, as for dialogs.
- **An image is identified by its source offset**, resolved again when an action runs; a stale offset does nothing.
- **Storage** is Typora's `style="zoom:N%"`. Rewriting edits only the `style`, `width` and `height` attributes of an existing tag. Attribute values are entity-decoded when read.
- **Export** allows `zoom` and `border` through the sanitizer and compensates the border width for the zoom so it stays 1px.
- **Copying** decodes in a background task and writes RGBA with arboard; SVG is rasterized with resvg.
- Menu labels are English like the other menus.

## Risks / Trade-offs

- A click no longer places the cursor on an image → Edit Source, clicks beside the image and arrow keys do.
- Typora scales a border together with `zoom` → accepted; the file stays plain HTML.

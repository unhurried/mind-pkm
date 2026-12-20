# Design

## Decisions

- **A zoom of its own.** `TaskView` holds `zoom` (levels of `viewport::ZOOM_STEPS`, 100% default), loaded from the settings (`tasks_zoom=`) and saved when it changes. The map's zoom is untouched.
- **Commands follow the view shown.** Zoom In, Zoom Out and Reset Zoom are available in both views; with the Tasks view shown they change `TaskView::zoom`. Ctrl+wheel over the list sends a message that does the same, with the notches accumulated like the map's.
- **What scales.** Font sizes, the check box, the date column, spacings and paddings are multiplied by the zoom when the rows are drawn; nothing is stored per row. The list is scrolled so that the content at the pointer (the top of the list for keys) stays where it is, approximately, because wrapped text changes row heights.
- **Tighter rows.** The padding above and below a row's content and the always-present drop-indicator lines above and below it shrink (from 2 px each to 1 px), keeping the room for the indicator so that dragging does not move rows.
- **Section order.** `todo_sections` builds ToDo, Due Today, Past Due; Others follows as before. Selection, folding and ordering use the headings, not positions, so they are unaffected.

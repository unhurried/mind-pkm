# Design

## Context

`task_row` (`src/app/tasks/view.rs`) shows the text with `Wrapping::WordOrGlyph`. Each row has a 1px slot above and below for the drop line of a drag. iced 0.14 has no ellipsis, and its scrollable draws the scroll bar over the content unless the bar is given a `spacing`.

## Goals / Non-Goals

**Goals:** the behavior in the spec delta, without shaping every text again on every message.

**Non-Goals:** changing how page names are cut (by columns), or the other scroll bars of the application.

## Decisions

- **A widget of its own for the text** (`app/one_line.rs`): it shapes the text without wrapping, and when that is wider than its room, searches the longest prefix of graphemes that fits with `…`, starting at the share of the width. The result is kept in the widget state until the text, size or width changes. Alternatives: cut by columns as page names are (does not follow the window's width); clip without an ellipsis (does not show that there is more); `responsive` (builds and shapes anew at every layout).
- **The tooltip is iced's `tooltip`**, held by the widget and given an overlay only while the text is cut. While tasks are dragged it is empty, so that it does not hide where they go.
- **The line uses the drop slot above a row**: from the second task of a section on, it is drawn in the border color, and in the drop color while it shows the drop place. `ROW_PADDING_Y` goes from 1 to 2. The line is at least 1px when zoomed out, so that it does not vanish.
- **`Scrollbar::spacing(0)`**: iced then narrows the content by the bar's width while the bar is shown. Alternative: a wider right padding always (a wide right margin on short lists).

## Risks / Trade-offs

- [Shaping several prefixes of many long texts while the window is resized] → the search starts near the answer, only cut texts are searched, and the tasks benchmark in `app::perf` is compared before and after.
- [A very long node text] → only as many graphemes as could fit the width are shaped.

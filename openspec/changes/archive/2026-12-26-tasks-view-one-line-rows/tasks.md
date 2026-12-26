# Tasks

## 1. Text on one line

- [x] 1.1 Add `app/one_line.rs`: the cutting of a text to a width, verified by unit tests (fits, cut with `…`, graphemes kept whole, line breaks, very long texts)
- [x] 1.2 Add the widget with its tooltip and use it for the text of task rows; verified by a test that lays it out at a narrow and a wide width with a headless renderer

## 2. Lines and margin

- [x] 2.1 Draw the lines between the tasks of a section and raise `ROW_PADDING_Y` to 2; verified in the application (first and last row, selection, drag, zoom 50%)
- [x] 2.2 Give the scroll bar of the list its own room; verified in the application with a long and a folded list

## 3. Integration

- [x] 3.1 Compare the tasks benchmark before and after, and run `bash tools/check.sh`
- [x] 3.2 Run the application: narrow and wide window, hover over a cut text, click, double-click and drag on it


# Tasks

## 1. Classify and display block separators

- [x] 1.1 Update the Markdown blank-row classifier to reserve an existing separator at an independent block boundary using the parsed containers and list rules. Add parser-level cases for one and two blank lines at heading, fence, and table boundaries, and verify mixed quote prefixes, tight and loose lists, document edges, and blank lines inside code, YAML, and math.
- [x] 1.2 Keep layout and caret movement on the shared row classification. Verify through page-editor tests that clicking and navigating across an ordinary separator goes to a neighboring block and that an extra row can still take the caret.

## 2. Edit blank rows and preserve source

- [x] 2.1 Use the shared separator rule when Enter inserts an editable row or text replaces one. Verify that Enter adds one visible row at both compact and spaced boundaries, typing into an extra row before a fence creates a separate paragraph with both separators, and Undo restores the source and caret.
- [x] 2.2 Test Backspace and Delete on the extra row below a heading, including save, reopen, and Undo. Test that deleting a quote's trailing editable row preserves the outer separator and the neighboring blocks.
- [x] 2.3 Verify source mode can edit the separator directly and that opening and saving existing compact and spaced files preserves their blank lines and CRLF convention. Run the Rust test suite and strict OpenSpec validation.

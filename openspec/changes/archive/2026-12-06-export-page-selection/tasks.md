## 1. Editor commands

- [x] 1.1 Add the two File menu commands, detect rendered page selections, and capture the excerpt and source page before opening the save dialog.
- [x] 1.2 Set the selection-specific file names and reuse the existing save, cancellation, and error reporting behavior.

## 2. Excerpt rendering

- [x] 2.1 Extract text, block, code, and table selections using their source context.
- [x] 2.2 Promote list items with unselected ancestors while preserving selected ancestry, order, numbering, and task states.
- [x] 2.3 Feed the excerpt through the existing HTML and PDF export paths.

## 3. Verification

- [x] 3.1 Cover selection boundaries, nested and mixed lists, ordered and task lists, and table and code selections.
- [x] 3.2 Verify both formats in the page editor, including cancellation, empty selection, and full-page export. Update the README.

The shared Linux desktop check confirmed HTML export, disabled commands with no selection, cancellation, and full-page HTML export. The selection PDF was generated from the editor with a temporary Chromium DevTools adapter because the Linux browser's command-line print path failed on a minimal document as well. Windows Edge was unavailable in this environment.

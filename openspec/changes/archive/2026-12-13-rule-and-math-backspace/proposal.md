# Proposal

## Why

Delete at the end of a block removes a thematic break after it with one press. Backspace at the start of the block after a rule does not do the reverse: it moves the caret behind the `---`, and the next press turns the rule into the paragraph `--`.

Backspace at the start of a paragraph after a math block moves the caret behind the closing `$$`, and the next press deletes a `$`, so the formula runs into the text after it. A code block puts the caret at the end of its code instead and never shows its fences.

The specification does not say what Delete does at the end of a paragraph before a code block, table, math block or footnote definition, or at the end of a code block (it does nothing), or where Backspace moves the caret in the other direction.

## What Changes

- Backspace at the start of a block right after a thematic break removes the break.
- A math block keeps its `$$` like a code block keeps its fences:
  - Backspace from the paragraph below moves the caret to the end of the formula.
  - Backspace at the start of an empty formula turns the block into an empty paragraph.
  - Backspace at the start of a formula with text moves to the block before.
  - Delete at the end of the formula does nothing.
- The current behavior of Delete before and at the end of code-like blocks, tables and footnote definitions, and of Backspace after them, is written down.

## Capabilities

### New Capabilities

### Modified Capabilities

- `page-editor`: Backspace and Delete next to thematic breaks, code-like blocks, tables and footnote definitions, and at the edges of a math block's formula.

## Impact

Backspace and Delete in the page view and their regression tests. HTML blocks have no fences and are already edited like code. Front matter is not changed.

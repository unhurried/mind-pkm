# Design

## Context

`edit::backspace` joins two text blocks. When the block before is not text, it moves the caret to that block's end. `edit::delete` already removes a thematic break after the block. A math block is edited as its whole source, `$$` included (`Mode::Source`). A code block is edited as its code (`Mode::Code`), and Backspace at the start of its code removes it when empty, or else leaves it. See proposal.md for the motivation.

## Goals / Non-Goals

**Goals:**

- Backspace removes a rule before the block.
- Single Backspace and Delete presses do not remove a math block's `$$`.

**Non-Goals:**

- Hide the `$$` of the active math block.
- Change HTML blocks, whose whole source is their content.
- Change front matter.
- Change Delete next to code-like blocks and tables.

## Decisions

- **Rule removal:** `edit::backspace` removes the rule's line and the lines up to the block. It works inside containers through `backspace_nested`. If the line before the rule is not blank, one blank line stays, so that a paragraph above does not run into the block. Blank rows between the rule and the block go first (the existing rule for empty rows).
- **The formula:** it is the source between the first and the last `$$`, without the line break right after the opening `$$` and right before the closing one. An empty formula sits at the start of the closing line.
- **Entering a math block from below:** `edit::backspace` puts the caret at the end of the previous math block's formula instead of after its closing `$$`.
- **Backspace in a math block (nothing selected):**
  - At or before the formula's start, it does what Backspace does at the start of a code block: an empty formula removes the block, leaving an empty paragraph, with the same rule as an empty code block (`remove_empty_code`). Otherwise blank rows above go first, then the caret moves to the block before.
  - After the formula's end, on the closing `$$`, it only moves the caret to the formula's end.
- **Delete in a math block (nothing selected):**
  - At or after the formula's end, blank rows below go first, else nothing happens.
  - Before the formula's start, nothing happens.
- Selections are deleted as before.

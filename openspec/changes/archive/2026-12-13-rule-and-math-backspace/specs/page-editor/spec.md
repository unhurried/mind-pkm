## MODIFIED Requirements

### Requirement: Backspace and Delete across blocks
Backspace at the start of the text of a heading, quote or the first list item at the top level SHALL remove its block marker (`# `, `- `, `1. `, `> `), making the block a paragraph. Backspace at the very start of a paragraph SHALL join it to the end of the previous paragraph, heading or list item, and otherwise go into it (see Backspace and Delete next to other blocks). Delete at the very end of a block SHALL join the next block's text in the same way. Empty rows between them SHALL go first.

#### Scenario: Removing a heading marker
- **WHEN** the cursor is at the start of the heading `Plan` (source `## Plan`) and Backspace is pressed
- **THEN** the block becomes the paragraph `Plan`

#### Scenario: Joining paragraphs
- **WHEN** the cursor is at the start of the paragraph `two` that follows the paragraph `one` and Backspace is pressed
- **THEN** the two paragraphs become one paragraph `onetwo` with the cursor between them

## ADDED Requirements

### Requirement: Backspace and Delete next to other blocks
Backspace at the start of a block right after a thematic break, and Delete at the end of a paragraph, heading or list item right before one, SHALL remove the break. Backspace at the start of a paragraph after another code-like block, table or footnote definition SHALL move the cursor to the end of its content, such as a code block's code or a math block's formula. Delete at the end of a paragraph, heading or list item before such a block, or at the end of such a block, SHALL do nothing.

#### Scenario: Backspace after a rule
- **WHEN** the source is `one`, a blank line, `---`, a blank line, `two`, the cursor is at the start of `two` and Backspace is pressed
- **THEN** the rule is gone, `one` and `two` stay separate paragraphs with one blank line between them, and the cursor is at the start of `two`

#### Scenario: Delete before a rule
- **WHEN** the source is `one`, a blank line, `---`, a blank line, `two`, the cursor is at the end of `one` and Delete is pressed
- **THEN** the rule is gone and the cursor stays at the end of `one`

#### Scenario: Backspace after a code block
- **WHEN** the cursor is at the start of the paragraph `two` right after a code block holding `code` and Backspace is pressed
- **THEN** the page is unchanged and the cursor is at the end of `code` in the code block

#### Scenario: Delete before a code block or a table
- **WHEN** the cursor is at the end of the paragraph `one` right before a code block, a math block, a table or a footnote definition and Delete is pressed
- **THEN** the page is unchanged and the cursor stays at the end of `one`

#### Scenario: Delete at the end of a code block
- **WHEN** the cursor is at the end of the code of a code block followed by the paragraph `two` and Delete is pressed
- **THEN** the page is unchanged and the cursor stays in the code block

### Requirement: Fences of a math block
Backspace and Delete with nothing selected SHALL NOT remove the `$$` of a math block, as with a code block's fences. Backspace at the start of the formula SHALL remove an empty math block, leaving an empty paragraph, and otherwise move the cursor to the block before it. Backspace on the closing `$$` SHALL move the cursor to the end of the formula. Delete at the end of the formula, or before its start, SHALL do nothing.

#### Scenario: Backspace from below a math block
- **WHEN** the cursor is at the start of the paragraph `two` right after the math block `$$` / `x` / `$$` and Backspace is pressed twice
- **THEN** the first press moves the cursor to the end of `x` and the second deletes `x`, leaving the math block `$$`, an empty line, `$$`
- **AND** a third press turns the math block into an empty paragraph

#### Scenario: Backspace at the start of a formula
- **WHEN** the cursor is at the start of `x` in the math block `$$` / `x` / `$$` after the paragraph `one` and Backspace is pressed
- **THEN** the page is unchanged and the cursor is at the end of `one`

#### Scenario: Delete at the end of a formula
- **WHEN** the cursor is at the end of `x` in the math block `$$` / `x` / `$$` and Delete is pressed
- **THEN** the page is unchanged

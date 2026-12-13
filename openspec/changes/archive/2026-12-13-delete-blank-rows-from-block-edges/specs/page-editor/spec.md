# Spec Delta

## MODIFIED Requirements

### Requirement: Backspace and Delete across blocks
Backspace at the start of the text of a heading, quote or the first list item at the top level SHALL remove its block marker (`# `, `- `, `1. `, `> `), making the block a paragraph. Backspace at the very start of a paragraph SHALL join it to the end of the previous paragraph, heading or list item, and otherwise move the cursor to the end of the previous block. Delete at the very end of a block SHALL join the next block's text in the same way. Empty rows between them SHALL go first.

#### Scenario: Removing a heading marker
- **WHEN** the cursor is at the start of the heading `Plan` (source `## Plan`) and Backspace is pressed
- **THEN** the block becomes the paragraph `Plan`

#### Scenario: Joining paragraphs
- **WHEN** the cursor is at the start of the paragraph `two` that follows the paragraph `one` and Backspace is pressed
- **THEN** the two paragraphs become one paragraph `onetwo` with the cursor between them

## ADDED Requirements

### Requirement: Backspace and Delete next to empty rows
Where Backspace at the start of a block would join it to the block before or move the caret there, and displayed empty paragraphs lie between them or above it at the start of the page, Backspace SHALL remove only the nearest of them. Delete at the end of a block SHALL likewise remove only the nearest displayed empty paragraph below it. The caret SHALL stay in the block and each removal SHALL be one undoable edit.

#### Scenario: Backspace at the start of a paragraph below empty rows

- **WHEN** the source contains four blank lines between the paragraphs `one` and `two`, the caret is at the start of `two` and Backspace is pressed
- **THEN** one empty paragraph is removed, two remain, and the caret is at the start of `two`
- **AND** after two more presses no empty paragraph remains and the paragraphs are still distinct, and a fourth press joins them

#### Scenario: Delete at the end of a paragraph above empty rows

- **WHEN** the source contains four blank lines between `one` and `two`, the caret is at the end of `one` and Delete is pressed
- **THEN** one empty paragraph is removed and the caret is at the end of `one`
- **AND** Undo restores it

#### Scenario: Empty rows at the end of the page

- **WHEN** blank lines follow the last paragraph, the caret is at its end and Delete is pressed
- **THEN** the empty paragraph directly below it is removed

#### Scenario: A heading marker goes first

- **WHEN** empty paragraphs lie above the heading `## Plan`, the caret is at the start of its text and Backspace is pressed
- **THEN** the heading becomes the paragraph `Plan` and the empty paragraphs remain

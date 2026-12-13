# Spec Delta

## MODIFIED Requirements

### Requirement: Deleting displayed empty paragraphs
With the caret in a displayed empty paragraph backed by Markdown source, Backspace and Delete SHALL remove exactly one Markdown blank line for that row, preserving the adjacent blocks and their required separators. The caret SHALL move to the empty row above (Backspace) or below (Delete) between the same blocks, else to the preceding block end (Backspace) or following block start (Delete), or the other if that block is absent. Each deletion SHALL be one undoable edit.

#### Scenario: Empty paragraph between two paragraphs

- **WHEN** the source contains two blank lines between the paragraphs `one` and `two` and the user clicks the displayed empty paragraph and presses Delete
- **THEN** one blank source line remains, the paragraphs remain distinct, and the caret is at the start of `two`
- **AND** Undo restores the deleted empty paragraph and its caret position

#### Scenario: Backspace through consecutive empty paragraphs

- **WHEN** the source contains four blank lines between `one` and `two`, the caret is in the lowest of the three displayed empty paragraphs and Backspace is pressed three times
- **THEN** each press removes one empty paragraph, the caret moving to the one above and after the last to the end of `one`
- **AND** the text of `one` is unchanged

#### Scenario: Delete through consecutive empty paragraphs

- **WHEN** the source contains four blank lines between `one` and `two`, the caret is in the highest of the three displayed empty paragraphs and Delete is pressed three times
- **THEN** each press removes one empty paragraph, the caret moving to the one below and after the last to the start of `two`
- **AND** the text of `two` is unchanged

#### Scenario: Several empty paragraphs above a heading

- **WHEN** the user moves the caret from a heading into the closest of two empty paragraphs at the start of a page and presses Backspace
- **THEN** one empty paragraph remains and the caret is in it

#### Scenario: Empty paragraph in a container

- **WHEN** the caret is in a displayed empty paragraph inside a quote or list item and the user presses Backspace or Delete
- **THEN** the neighbouring blocks keep their quote markers or list indentation and remain in their original containers

#### Scenario: Deleting a trailing blank row or a row in a blank page
- **WHEN** Backspace or Delete is pressed on a displayed blank row at the end of the document or in a document consisting entirely of blank lines
- **THEN** that source line is removed and the caret stays at a valid editing position

# Page editor spec delta

## MODIFIED Requirements

### Requirement: Displaying Markdown blank lines
In the rendered page, one existing blank line between independent blocks SHALL appear as block spacing, including where Markdown permits adjacency. A separator in a loose list or one needed to preserve Markdown structure SHALL also appear as block spacing. Extra blank lines and blank lines at document edges SHALL each have an editable row. Blank lines inside a code, YAML, or math block SHALL belong to that block.

#### Scenario: A single separator between independently parsed blocks
- **WHEN** a heading and a paragraph, a paragraph and a fenced code block, or a paragraph and a table are separated by one blank source line
- **THEN** the page shows the usual spacing between the two blocks with zero editable blank rows
- **AND** a click in that spacing or arrow navigation across it places the caret in a neighboring block

#### Scenario: Extra lines between paragraphs
- **WHEN** two paragraphs have three blank source lines between them
- **THEN** the page shows the paragraph separation and two editable blank rows

#### Scenario: Blank rows beside a code block and at the end of the page
- **WHEN** extra blank lines appear before a fenced code block or after the last block
- **THEN** each extra line is an editable row
- **AND** a newline terminating the final nonempty source line contributes no blank row

#### Scenario: Blank rows in and around containers
- **WHEN** extra blank lines occur in a quote, in a list item, or outside those containers
- **THEN** each row is displayed and editable within the container it belongs to, or at the page level if outside

#### Scenario: Blank lines at a quote boundary
- **WHEN** a quote's final block is followed by a quote-only line, one unmarked blank line, and an outside block
- **THEN** the quote-only line is an editable row inside the quote and the unmarked line is the separator between the quote and the outside block

#### Scenario: Tight and loose lists
- **WHEN** a page contains a tight list and a loose list with one blank line between items
- **THEN** the tight list has compact item spacing and the loose list has its usual spacing with zero editable rows between those items

#### Scenario: Opening and saving existing blank lines
- **WHEN** a page with blank lines is opened and saved without editing
- **THEN** its blank lines are preserved

#### Scenario: Opening and saving an existing compact boundary
- **WHEN** a page holds an ATX heading immediately followed by a paragraph and is opened and saved without editing
- **THEN** the rendered page shows two blocks with their usual spacing and the saved source keeps the compact boundary

### Requirement: Editing Markdown blank lines
The user SHALL be able to click or move the caret into each visible blank row. Enter in a source-backed blank row SHALL add one blank line in its container and move the caret to the new row. Each insertion SHALL be undoable. Text typed on a blank row SHALL become a paragraph with a separator at each new block boundary where the page view uses one, while preserving the neighboring blocks and other editable rows.

#### Scenario: Repeated Enter and reopening
- **WHEN** the caret is on a displayed blank line and Enter is pressed twice
- **THEN** two blank lines are added, the caret moves to the last new row, and both lines remain visible after saving and reopening
- **AND** each Undo takes back one insertion and restores the caret

#### Scenario: Adding a blank row at an existing block boundary
- **WHEN** Enter is pressed at the end of a top-level heading directly followed by a paragraph in the source
- **THEN** there are two blank source lines between the blocks and the caret moves into the one editable row
- **AND** Undo restores the original compact boundary

#### Scenario: Deleting an extra row below a heading
- **WHEN** a heading and its paragraph have two blank source lines between them and the user presses Backspace or Delete on the editable row
- **THEN** one blank source line remains as the separator after saving and reopening
- **AND** Undo restores the extra row

#### Scenario: Typing on a blank line
- **WHEN** text is typed into an editable blank row between paragraphs
- **THEN** it becomes a separate paragraph and the neighboring paragraphs remain distinct

#### Scenario: Typing into an extra row before a code fence
- **WHEN** a paragraph and a fenced code block have two blank source lines between them and the user types into the editable row
- **THEN** the new paragraph has one blank source line on either side and the code body is preserved

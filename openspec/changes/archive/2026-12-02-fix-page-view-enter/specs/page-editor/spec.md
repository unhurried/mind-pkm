# Page editor spec delta

## MODIFIED Requirements

### Requirement: Enter in lists, quotes and code
Except at the end before child blocks, Enter SHALL split a list item at the caret and activate the second item. New empty task items SHALL be unchecked. Split parts retaining completed task text SHALL stay checked. Ordered items SHALL count from the list's first number. Enter in an empty item SHALL end the list or outdent a nested item. Enter SHALL add paragraphs inside a quote until Enter in an empty one. Enter SHALL preserve indentation in code and source blocks.

#### Scenario: Next task item
- **WHEN** Enter is pressed at the end of `- [x] done`
- **THEN** a new item `- [ ] ` follows with the cursor after it

#### Scenario: Ending a list
- **WHEN** Enter is pressed in an empty bullet item at the end of a list
- **THEN** the empty item becomes an empty paragraph after the list

#### Scenario: Leaving a quote
- **WHEN** Enter is pressed twice at the end of the quote `> one` and `after` is typed
- **THEN** the source reads `> one`, a blank line and `after`

#### Scenario: Splitting a completed task
- **WHEN** Enter is pressed at the start of `- [x] Done`
- **THEN** an unchecked empty task appears before `- [x] Done` and the caret stays before `Done`
- **AND** splitting a completed task in the middle leaves both text parts checked

#### Scenario: Splitting an ordered item
- **WHEN** Enter is pressed at the start of the first item in a list starting with `3. First` followed by `3. Next`
- **THEN** the source reads `3. `, `4. First`, and `5. Next`, with the caret before `First`

#### Scenario: Enter at the start of a code block
- **WHEN** Enter is pressed before the first character in a fenced or indented code block
- **THEN** the code box shows a new blank first line and the caret stays before the original code
- **AND** the saved code keeps its fenced or indented form, with the leading blank line visible when reopened

#### Scenario: Enter inside front matter or display math
- **WHEN** Enter is pressed at the start of the first body line inside existing YAML front matter or a standalone display math block
- **THEN** a blank line is added inside the delimiters and the block keeps its kind
- **AND** the opening delimiter stays intact if Enter is pressed on its own line

#### Scenario: Enter in legacy front matter without a mapping
- **WHEN** Enter is pressed at the start of the first body line of a front matter block whose body is a YAML scalar
- **THEN** the blank line is added after the first body line and the page keeps the front matter block

### Requirement: Enter at the end of a list item with blocks below
Enter at the end of a list item's text SHALL use the first child block:
- If it is a nested item, insert and activate a new item after the text. Move the blocks below into the new item at their existing depth and place any intervening blank line before it.
- Otherwise, insert and activate a saved blank row inside the item before the child block. Keep the child blocks in their original item.

#### Scenario: New item above a nested item
- **WHEN** Enter is pressed at the end of `a` in the list item `a` with the nested item `b`
- **THEN** a new empty item follows `a` at its level, with the cursor in it, and `b` stays nested below the new item

#### Scenario: Nested item after a blank line
- **WHEN** Enter is pressed at the end of `a` in the list item `a` whose nested item `b` follows after a blank line
- **THEN** the blank line comes before the new empty item, and `b` stays nested right below it

#### Scenario: Enter before a child table
- **WHEN** Enter is pressed at the end of an item whose first child block is a table
- **THEN** the caret moves to a blank row at the item's content indentation between the item text and the table
- **AND** text typed on the row becomes a paragraph of the same item before the table

#### Scenario: An item with a code block below its text
- **WHEN** Enter is pressed at the end of an item with a code block below its text
- **THEN** the caret moves to a blank row inside the item above the code block

#### Scenario: Enter before another child block
- **WHEN** Enter is pressed at the end of an item whose first child block is a paragraph, code block, heading, or quote
- **THEN** the caret moves to a blank row before that block inside the item
- **AND** undo restores the original source and caret

## ADDED Requirements

### Requirement: Spacing above editable blank rows
The first editable blank row in a run following a rendered block SHALL have the preceding spacing of a paragraph. Subsequent rows in the run SHALL each occupy one line. Leading blank rows SHALL occupy one line each.

#### Scenario: Typing on the first blank row below a heading
- **WHEN** Enter is pressed at the end of a rendered heading and text is typed on the resulting blank row
- **THEN** the preceding spacing is the same before and after typing, whether the heading ends the page or another block follows

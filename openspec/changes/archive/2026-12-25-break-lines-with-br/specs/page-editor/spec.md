# Spec Delta

## MODIFIED Requirements

### Requirement: Enter and Shift+Enter
At the start of a nonempty rendered paragraph or heading with a collapsed selection, Enter SHALL insert an empty paragraph above it and keep the caret with the text. Elsewhere in a paragraph, Enter SHALL split it at the caret and activate the second paragraph. Enter at the end of a top-level paragraph or heading SHALL create and activate a saved blank row below it. Shift+Enter SHALL break the line inside a paragraph.

#### Scenario: New paragraph
- **WHEN** the cursor is in the middle of `onetwo` (after `one`) and Enter is pressed
- **THEN** the source reads `one`, a blank line, `two`, with the cursor at the start of `two`

#### Scenario: Line break in a paragraph
- **WHEN** Shift+Enter is pressed after `one` in `onetwo`
- **THEN** the paragraph's source reads `one<br>two` on one line and it is shown with a line break

#### Scenario: Enter at the start of a heading
- **WHEN** the caret is before the first character of `## Plan` and Enter is pressed
- **THEN** an empty paragraph appears above the heading, which keeps its level and text
- **AND** the caret stays before `Plan`, so typing `New ` makes the heading read `## New Plan`

#### Scenario: Typing in the empty paragraph above a heading
- **WHEN** Enter is pressed at the start of a heading and the user presses Up or clicks the empty paragraph above it
- **THEN** the caret enters the empty paragraph and typing adds text there

#### Scenario: Saving an empty paragraph above a heading
- **WHEN** an empty paragraph is created with Enter at the start of a heading and the page is saved and reopened
- **THEN** the empty paragraph is visible above the heading

#### Scenario: Undoing an empty paragraph above a heading
- **WHEN** Enter is pressed at the start of a heading and is immediately undone
- **THEN** the empty paragraph disappears and the caret returns to its original position

#### Scenario: Enter at the end of a heading
- **WHEN** Enter is pressed after `Plan` in the rendered heading `## Plan`
- **THEN** the caret is in a new empty paragraph below the heading and it is visible after saving and reopening

#### Scenario: Enter at the start of a paragraph or quote
- **WHEN** Enter is pressed before the first character of a nonempty paragraph, including one in a quote or a list item
- **THEN** an editable empty paragraph appears above it in the same container
- **AND** the caret stays before the original text and the empty paragraph stays visible when the page is saved and reopened

## ADDED Requirements

### Requirement: Shift+Enter inserts a br tag
In a paragraph, list item or quote, Shift+Enter SHALL replace the selection with `<br>` on the same source line. Where the tag would not be read as one (inline code, inline math), it SHALL insert a newline with the block's prefixes. Where the tag would be the whole of an empty list item or quote line, it SHALL change nothing. Headings, code-like blocks, table cells and the source mode are not affected.

#### Scenario: In a list item
- **WHEN** Shift+Enter is pressed at the end of `- one` and `two` is typed
- **THEN** the source reads `- one<br>two`

#### Scenario: In inline code
- **WHEN** Shift+Enter is pressed between `a` and `b` in `` `ab` ``
- **THEN** the source gets a newline there and no `<br>`

#### Scenario: In an empty list item
- **WHEN** Shift+Enter is pressed in an empty list item
- **THEN** the source is unchanged

### Requirement: A br tag at the cursor breaks the line
While a `<br>` tag is shown as written because the cursor touches it, the text after it SHALL be shown on the next line, in blocks and in table cells. The cursor before the tag SHALL be on the first line and the cursor after it on the second. Up, End and a press past the end of the tag's line SHALL put the cursor before the tag.

#### Scenario: Cursor after the tag
- **WHEN** the cursor is right after the tag in `one<br>two`
- **THEN** `one<br>` is shown on one line and `two` on the next, with the cursor before `two`

#### Scenario: Moving back over the break
- **WHEN** Left is pressed with the cursor right after the tag
- **THEN** the cursor moves inside the tag, before `>`

#### Scenario: In a table cell
- **WHEN** Shift+Enter is pressed between `a` and `b` in a cell
- **THEN** the cell shows `a<br>` and `b` on two lines

### Requirement: Deleting a br tag
With a collapsed selection, Backspace right after a `<br>` tag and Delete right before it SHALL remove the whole tag. With the cursor inside the tag they SHALL delete one character.

#### Scenario: Backspace after Shift+Enter
- **WHEN** Shift+Enter is pressed after `one` in `onetwo` and then Backspace
- **THEN** the source reads `onetwo`

#### Scenario: Delete before the tag
- **WHEN** Delete is pressed with the cursor before the tag in `one<br>two`
- **THEN** the source reads `onetwo`

### Requirement: Pressing an empty line made by br tags
In a rendered paragraph, heading, list item or quote, a press on an empty line that a `<br>` starts SHALL put the cursor right after that tag.

#### Scenario: Below a trailing tag
- **WHEN** the empty line below `apple` in the list item `apple<br>` is pressed and `x` is typed
- **THEN** the source reads `apple<br>x`

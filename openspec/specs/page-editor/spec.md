# page-editor Specification

## Purpose
The built-in Markdown editor: windows that show and edit a Markdown file as a live preview, with the editing commands, view options and saving behavior of a WYSIWYG editor, kept in step with the PKM commands that touch the file.

Terms used below: *blocks* are paragraphs, headings, single list items, code-like blocks, tables and footnote definitions, also inside quotes and list items (see Blocks inside quotes and list items). *Code-like blocks* are code blocks (Mermaid diagrams included), math blocks, front matter, HTML blocks, thematic breaks and `[toc]`. The *active block* is the block holding the cursor.

## Requirements

### Requirement: Editor windows
Each Markdown file SHALL be edited in a window of its own, titled with the file name (`*` appended while it has unsaved changes) and ending with "Mind PKM". Opening a file that is already open SHALL bring its window to the front instead of opening another. A new editor window SHALL open with the size the last editor window was given.

#### Scenario: Opening the same page twice
- **WHEN** a page is opened in the editor and opened again from the map
- **THEN** the existing window comes to the front and no second window opens

#### Scenario: Title with unsaved changes
- **WHEN** `Plan.md` is edited and not saved
- **THEN** the window title is `Plan.md * - Mind PKM`

### Requirement: Files the editor opens
The editor SHALL open UTF-8 files, with or without a byte-order mark; a file that is not valid UTF-8 or cannot be read SHALL be reported (`failed to open <path>: <reason>`) and no window SHALL open.

#### Scenario: Not UTF-8
- **WHEN** a `.md` file encoded in Shift_JIS is opened
- **THEN** an error naming the file is shown and no editor window opens

### Requirement: Opening files from an editor
File → Open... (Ctrl+Shift+O) in an editor window SHALL pick a `.md` file in a file dialog that starts in the folder of the window's file, and open it in an editor window of its own (bringing its window to the front when it is open already), in the built-in editor whatever Use Built-in Editor says. It SHALL work alike with and without a map window.

#### Scenario: Opening another file
- **WHEN** Ctrl+Shift+O is pressed in the editor of `Notes.md` and `Other.md` is chosen
- **THEN** `Other.md` opens in a new editor window and the window of `Notes.md` stays open

#### Scenario: A file that is open already
- **WHEN** `Other.md` is open in an editor window, Ctrl+Shift+O is pressed in the editor of `Notes.md` and `Other.md` is chosen
- **THEN** the window of `Other.md` comes to the front and no second window opens

#### Scenario: Cancelling the dialog
- **WHEN** Ctrl+Shift+O is pressed in an editor window and the file dialog is cancelled
- **THEN** nothing opens and the page is unchanged

### Requirement: Errors of opening from an editor
When a file cannot be opened from an editor window - chosen with File → Open... or a link that is followed - the error SHALL be shown in that editor window, not in the map window.

#### Scenario: A file that is not UTF-8
- **WHEN** Ctrl+Shift+O is pressed in the editor of `Notes.md` and a `.md` file encoded in Shift_JIS is chosen
- **THEN** the editor of `Notes.md` shows an error naming the file and no editor window opens

#### Scenario: A link to a missing page
- **WHEN** `[see](Gone.md)` is Ctrl+clicked and `Gone.md` does not exist
- **THEN** the editor window holding the link shows an error naming `Gone.md`

### Requirement: Opening the assets directory
The File menu SHALL offer Open Assets Directory immediately after Save. It SHALL open the current page's existing assets directory in the system file manager, or show an error if the directory is missing or cannot be opened.

#### Scenario: Opening the current page's assets folder
- **WHEN** the user chooses File → Open Assets Directory in `Trip.md` and `Trip.assets/` exists
- **THEN** the system file manager opens `Trip.assets/`

### Requirement: Saving pages
The editor SHALL write a page only when it is saved - by Ctrl+S, by Save in a question about unsaved changes, or before a PKM command that touches it (see PKM commands on open pages) - never on its own. It SHALL write the page as UTF-8 with a byte-order mark, keeping the file's line endings (CRLF when the file used CRLF), so that only the text the user changed differs in the saved file.

#### Scenario: Saving a CRLF page
- **WHEN** a page with CRLF line endings and a BOM gets one word changed and is saved
- **THEN** the file differs from before only in that word, still with CRLF and the BOM

### Requirement: Unsaved changes in an editor
Closing an editor window with unsaved changes (also with Ctrl+W) SHALL ask whether to save, discard or cancel.

#### Scenario: Cancel closing
- **WHEN** an edited page's window is closed and Cancel is chosen
- **THEN** the window stays open with the changes

### Requirement: Dialogs of an editor are modal
While a dialog (a message, the question about unsaved changes, the question about a file changed on disk) is shown in an editor window, no key and no text from an input method SHALL change the page behind it. Enter SHALL choose the dialog's default button (OK, Save, Reload respectively) and Escape SHALL cancel it.

#### Scenario: Typing while the unsaved changes question is shown
- **WHEN** an edited page's window is closed with Ctrl+W and `LEAK` is typed while the question is shown
- **THEN** the page does not change and the question stays

#### Scenario: Enter saves
- **WHEN** an edited page's window is closed with Ctrl+W and Enter is pressed
- **THEN** the page is saved and the window closes

### Requirement: Files changed on disk
When an open file changes on disk, the editor SHALL reload it if it has no unsaved changes, keeping the cursor near where it was; with unsaved changes it SHALL ask whether to reload (losing them) or keep the editor's text.

#### Scenario: Changed by another application
- **WHEN** an unchanged open page is modified by another application and the editor window is activated
- **THEN** the editor shows the new text

### Requirement: PKM commands on open pages
Edit (F2) renaming a page or a directory, Add Assets and Delete (F11) SHALL first save the open editors of the affected files that have unsaved changes. Afterwards a renamed page's editor SHALL show the renamed file with its updated text, Add Assets' page SHALL be reloaded, and the editors of deleted files SHALL close. When a rename changed the text of an open page, Undo in its editor SHALL NOT go back across that change.

#### Scenario: Renaming an open page
- **WHEN** page `A` is open with unsaved changes and renamed to `B` with F2
- **THEN** the changes are saved, `B.md` holds them with `A.assets` references renamed, and the editor shows `B.md`

#### Scenario: Undo after renaming an open page
- **WHEN** page `A` with a reference `A.assets` is open, renamed to `B` with F2 and Undo is pressed in its editor
- **THEN** the page still references `B.assets`

#### Scenario: Deleting an open page
- **WHEN** page `P` is open in an editor and deleted with F11
- **THEN** its editor window closes without asking

### Requirement: Block-level live preview
The editor SHALL show the document as a sequence of rendered blocks (see markdown-rendering). The active block SHALL stay rendered, showing as Markdown only the inline elements touching the cursor; a code block SHALL show its code (see Editing code blocks) and the other code-like blocks their whole source while active.

#### Scenario: Leaving a paragraph
- **WHEN** the cursor is in the paragraph `some **bold** text` and moves to the next block
- **THEN** the paragraph shows `some bold text` with `bold` in bold and no asterisks

#### Scenario: Cursor in a bold word
- **WHEN** the cursor is moved into `bold` in the paragraph `some **bold** text`
- **THEN** the paragraph shows `some **bold** text` with the asterisks dimmed and `some` and `text` rendered

#### Scenario: Cursor elsewhere in the paragraph
- **WHEN** the cursor is in `some` of the paragraph `some **bold** [link](x.md)`
- **THEN** `bold` is shown in bold and `link` as a link, without their Markdown

#### Scenario: Entering a list item
- **WHEN** a rendered task list item is clicked
- **THEN** the item stays rendered with its checkbox and without `- [ ]`, with the cursor in its text

### Requirement: Styled source of the active block
Markdown shown in the active block - the source of an inline element at the cursor, and the source of a code-like block - SHALL be styled like the rendering where text can show it: bold and italic text in bold and italic, code in the code font, links in the link color, and Markdown markers dimmed. Block markers (`#`, list markers and task boxes, `>`) SHALL NOT be shown in the active block: a heading keeps its size, a list item its bullet, number or checkbox, a quote its bar.

#### Scenario: Heading being edited
- **WHEN** the cursor is in the heading `## Plan`
- **THEN** `Plan` is shown at the size of a level-2 heading, without `##`

#### Scenario: Image at the cursor
- **WHEN** the cursor is moved next to the image `![map](Trip.assets/map.png)` in a paragraph
- **THEN** its source is shown dimmed in front of the rendered image

### Requirement: Stable line height
A line of text SHALL be as tall while its block is active as when it is not, whatever fonts and sizes its inline elements mix, so that moving the cursor never shifts the blocks below.

#### Scenario: Inline code in a list item
- **WHEN** the cursor moves into or out of a list item containing `` `code` `` between plain text
- **THEN** the item, and so the items below it, keep their height

### Requirement: Blocks inside quotes and list items
Every block of a quote, and every block of a list item after its first one, SHALL be a block of its own, shown and edited like a block at the top level inside the quote's bar or the item's indentation: a list or heading inside a quote, and a quote, code block or paragraph inside a list item, are edited in their rendered form (or as source, for code-like blocks) without the quote's `>` or the item's indentation.

#### Scenario: A list inside a quote
- **WHEN** the item `b` of the quote `> - a` / `> - b` is clicked
- **THEN** the item is edited with its bullet inside the quote's bar, without `>` and `-`, and the item `a` stays rendered

#### Scenario: A heading inside a quote
- **WHEN** the cursor is in the heading of the quote `> ## Plan`
- **THEN** `Plan` is shown at the size of a level-2 heading inside the quote's bar

#### Scenario: A math block inside a quote
- **WHEN** the cursor is in the math block `> $$` / `> x` / `> $$` and a line `y` is pasted after `x`
- **THEN** the editor shows `$$`, `x`, `y`, `$$` without `>`, and every line of the block in the source starts with `>`

### Requirement: Cursor in a block's hidden syntax
A cursor placed in a block edited rendered, in syntax the block does not show (a heading's `#`s, a list item's marker, a quote's `>`), SHALL be where the block shows it: at the start of its text. This holds however the cursor got there - an arrow key from a neighbouring block, a press beside the text, leaving selected blocks - so that typed text goes into the block's text.

#### Scenario: Moving into a heading
- **WHEN** the cursor is at the end of the paragraph before the heading `### aaa`, Right is pressed and `bbb ` is typed
- **THEN** the heading reads `### bbb aaa`

### Requirement: Clicking places the cursor
Clicking SHALL place the cursor:
- on text, at the clicked position with the block rendered;
- in an empty list item, at the start of its text;
- to the right of a line within the column, at its end, including math and image lines;
- in an editable blank row, in that row;
- in block spacing, at the end of the block above or the start of the one below, whichever is closer;
- in a side margin, at the start of the line at the click's height.

#### Scenario: Click in the middle of a word
- **WHEN** the rendered paragraph `hello world` is clicked between `wor` and `ld`
- **THEN** the cursor is between `wor` and `ld` and the paragraph stays rendered

#### Scenario: Click beside an empty list item
- **WHEN** an empty list item `* ` is clicked far to the right of its bullet and `step` is typed
- **THEN** the item becomes `* step`

#### Scenario: Click right of a line with math
- **WHEN** the paragraph `Inline $x^2$ math` is clicked to the right of its text and `!` is typed
- **THEN** the paragraph becomes `Inline $x^2$ math!`

#### Scenario: Click in the gap between blocks
- **WHEN** the gap between the list item `two` and the paragraph `After` is clicked in its upper half and `!` is typed
- **THEN** the item becomes `two!`
- **WHEN** the same gap is clicked in its lower half and `?` is typed
- **THEN** the paragraph becomes `?After`

#### Scenario: Click in the margin beside a line
- **WHEN** the margin right of the paragraph `hello world` is clicked at the height of its line and `!` is typed
- **THEN** the paragraph becomes `!hello world`
- **WHEN** the margin left of a line of a paragraph of several lines is clicked and `?` is typed
- **THEN** `?` is inserted at the start of that line

### Requirement: Typing with no block active
When no block is active (as right after a page opens), typing a character, Up, Down, Enter, Home or End SHALL start editing at the cursor, in what the block there shows (in a heading, after its marker). A typed character SHALL be typed into the block; Home and End SHALL move to the start or end of the line.

#### Scenario: Typing right after opening a page
- **WHEN** the page `# Page1` is opened and `abc` is typed without clicking into it
- **THEN** the page reads `# abcPage1` and the heading stays a heading

#### Scenario: End right after opening a page
- **WHEN** the page `# Page1` is opened, End is pressed and ` unsaved` is typed
- **THEN** the page reads `# Page1 unsaved`

### Requirement: Moving between blocks with the keyboard
Up and Down on the first and last line of a block, Left at its start and Right at its end SHALL move the cursor into the adjacent editable blank row or the previous or next block. Up/Down SHALL keep the cursor's horizontal position where the line is long enough.

#### Scenario: Down out of a block
- **WHEN** the cursor is on the last line of a paragraph and Down is pressed
- **THEN** the cursor is on the first line of the next block

### Requirement: Scrolling and the cursor
The page SHALL scroll to keep the cursor in view when the cursor moves, the selection changes or the text is edited. Otherwise the mouse wheel and the scroll bar SHALL scroll the page freely, also taking the cursor out of view.

#### Scenario: Reading on past the cursor
- **WHEN** the cursor is in a paragraph near the top of a long page and the page is scrolled down with the mouse wheel
- **THEN** the page keeps scrolling, past the cursor's line

#### Scenario: Typing after scrolling away
- **WHEN** the cursor's line has been scrolled out of view and a character is typed
- **THEN** the page scrolls back to show the cursor

### Requirement: Selecting several blocks
Outside source mode, a selection reaching beyond a block SHALL select whole blocks: Shift+Up/Down at the first/last line of a block, Shift+click on another block, dragging the mouse from a block onto another, and Ctrl+A pressed a second time (the first selects the active block's text) SHALL select a range of blocks, shown highlighted. Copy, Cut, Delete and typing SHALL act on all selected blocks.

#### Scenario: Deleting three blocks
- **WHEN** three paragraphs are selected with Shift+Down and Delete is pressed
- **THEN** the three paragraphs are removed and the cursor is in the block that followed them

#### Scenario: Selected block with a background of its own
- **WHEN** a level-2 heading (a light band), a code block or a table is among the selected blocks
- **THEN** the highlight is drawn over the block's own background as well, so the block is as visibly selected as a paragraph

#### Scenario: Selected blocks are one highlighted band
- **WHEN** a paragraph, a list item and a paragraph inside a quote are selected together
- **THEN** the highlight spans the page's width, a list item's indentation and a quote's bar included, and fills the space between the selected blocks, so the selection reads as one uninterrupted band

#### Scenario: Dragging over blocks
- **WHEN** the mouse button is pressed in the text of the second of four paragraphs and the pointer is dragged onto the fourth
- **THEN** the second to fourth paragraphs are selected, and moving the pointer back onto the third leaves the second and third selected until the button is released

#### Scenario: Dragging within a block that is not the active one
- **WHEN** the mouse button is pressed in the rendered text of a paragraph other than the active one and the pointer is dragged along the text with the button held
- **THEN** the paragraph becomes the active block and the text between the pressed point and the pointer is selected, as when dragging in the active block

#### Scenario: Dragging within a code block or a table that is not the active one
- **WHEN** the mouse button is pressed in a rendered code block or math block other than the active one and the pointer is dragged along its source with the button held
- **THEN** the block becomes the active block and the text between the pressed point and the pointer is selected
- **WHEN** the button is pressed in a cell of a rendered table and the pointer is dragged onto other cells
- **THEN** the table becomes the active block and the cells between are selected

### Requirement: Selection helpers
Edit → Select Word SHALL select the word at the cursor (it has no shortcut; a double click selects a word too); Ctrl+L SHALL select the line (in a table, the row); Ctrl+E SHALL select the formatted span the cursor is in (in a table, the cell).

#### Scenario: Selecting a styled span
- **WHEN** the cursor is inside `**bold text**` and Ctrl+E is pressed
- **THEN** `bold text` is selected

### Requirement: Editing rendered text
Paragraphs, headings, list items, quotes and footnote definitions SHALL be edited in their rendered form, with a blinking text cursor and the selection drawn over the rendered text, rendered images and math included. Deleting part of a formatted text SHALL keep its formatting, and deleting all of it SHALL remove its Markdown markers too. Text typed at the cursor SHALL go where the source shown at the cursor puts it.

#### Scenario: Full-width spaces at the end of a block
- **WHEN** full-width spaces (U+3000) and more text are typed at the end of a paragraph, heading or list item, including an item inside a quote
- **THEN** the spaces and the following text stay in the same block, with no added line break or paragraph

#### Scenario: Deleting the start of a bold word
- **WHEN** `bo` is selected in the rendered `**bold**` and deleted
- **THEN** the source reads `**ld**` and `ld` is shown in bold

#### Scenario: Deleting a whole bold word
- **WHEN** all of the bold `bold` in `a **bold** b` is selected and deleted
- **THEN** the source reads `a  b`

#### Scenario: Typing in Japanese
- **WHEN** Japanese text is composed with the IME in a paragraph being edited and committed
- **THEN** the composition is shown at the cursor and the committed text is inserted there

### Requirement: Block markers converted by a space
A block marker typed at the start of a block's text (`#` to `######`, `-`, `*`, `+`, `1.`, `>`, a list item's `[ ]`), also inside quotes and list items, SHALL show as typed until the space after it; then the block SHALL become that element, edited rendered without the marker.

#### Scenario: Heading as it is typed
- **WHEN** `# ` is typed at the start of an empty paragraph
- **THEN** the block is shown at the size of a level-1 heading while the title is typed

#### Scenario: A marker before its space
- **WHEN** `#` is typed in an empty paragraph
- **THEN** the paragraph shows `#`, and typing `tag` after it keeps the paragraph `#tag`

#### Scenario: A list as it is typed
- **WHEN** `*`, a space and `item` are typed at the start of an empty paragraph
- **THEN** `*` is shown until the space is typed, and then the block is a bullet list item showing `item` beside its bullet, without `*`

#### Scenario: A list in a quote as it is typed
- **WHEN** `> `, `- ` and `x` are typed in an empty paragraph
- **THEN** the block is a list item `x` with its bullet inside a quote's bar, edited rendered

### Requirement: Line syntax completed by Enter
A line making a code fence (with an optional info string), a thematic break (`---`, `***`, `___`), a setext heading underline, `[toc]`, an HTML block or an indented code block SHALL show as typed, leaving the rest of the page as it was, until Enter or the cursor leaves the block. Enter after a code fence or `$$` SHALL add the closing fence with the cursor inside; after `---`, start front matter on the document's first line and elsewhere make a thematic break and a new paragraph.

#### Scenario: Code fence before Enter
- **WHEN** ` ``` ` is typed in an empty paragraph followed by other paragraphs
- **THEN** ` ``` ` is shown as text in the paragraph being edited and the following paragraphs stay rendered as paragraphs

#### Scenario: Code fence
- **WHEN** ` ```rust ` is typed in an empty paragraph and Enter is pressed
- **THEN** the source reads ` ```rust `, an empty line with the cursor, and ` ``` `, and the block is a Rust code block

#### Scenario: Thematic break
- **WHEN** `---` is typed in an empty paragraph after other text and Enter is pressed
- **THEN** `---` is shown as text until Enter, and then a thematic break is shown with the cursor in a new paragraph after it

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

### Requirement: Backspace and Delete across blocks
Backspace at the start of the text of a heading, quote or the first list item at the top level SHALL remove its block marker (`# `, `- `, `1. `, `> `), making the block a paragraph. Backspace at the very start of a paragraph SHALL join it to the end of the previous paragraph, heading or list item, and otherwise go into it (see Backspace and Delete next to other blocks). Delete at the very end of a block SHALL join the next block's text in the same way. Empty rows between them SHALL go first.

#### Scenario: Removing a heading marker
- **WHEN** the cursor is at the start of the heading `Plan` (source `## Plan`) and Backspace is pressed
- **THEN** the block becomes the paragraph `Plan`

#### Scenario: Joining paragraphs
- **WHEN** the cursor is at the start of the paragraph `two` that follows the paragraph `one` and Backspace is pressed
- **THEN** the two paragraphs become one paragraph `onetwo` with the cursor between them

### Requirement: Blocks under a list item
Backspace at the start of the text of a list item that follows another item of its list, or that is the first item of a nested list, SHALL make it a block of that item (the previous item, or the item its list is nested in): an empty item SHALL become a new empty paragraph inside that item, where any block can be typed, and an item with text a paragraph of that item.

#### Scenario: A table under a list item
- **WHEN** Enter is pressed at the end of the list item `aaa`, then Backspace, then `| bbb | ccc |` is typed and Enter is pressed
- **THEN** the table with the header `bbb`, `ccc` is a block of the item `aaa`, shown below its text at its indentation, with the cursor in its first empty cell, and no blank line is written before the table

#### Scenario: An item into the item before
- **WHEN** the cursor is at the start of `b` in the list `- a` / `- b` / `- c` and Backspace is pressed
- **THEN** `b` is a second paragraph of the item `a`, `c` stays the next item of the list, and the list is written loose: one blank line before `b` and one before `- c`

### Requirement: Backspace in a task item
Backspace at the start of the text of a task item with text SHALL remove only its box, leaving a plain list item. Backspace at the start of an empty task item SHALL remove its box and its bullet with one press, doing what Backspace does at the start of an empty plain item (see Blocks under a list item, and Backspace and Delete across blocks): no empty item without its box SHALL be left in between.

#### Scenario: A task item with text
- **WHEN** the cursor is at the start of `call` in the task item `- [ ] call` and Backspace is pressed
- **THEN** the item becomes the plain list item `- call`

#### Scenario: An empty task item
- **WHEN** Enter is pressed at the end of the task item `- [ ] a`, which starts the empty task item `- [ ] `, and Backspace is pressed
- **THEN** the empty task item is gone and the cursor is in a new empty paragraph inside the item `a`, where `more` typed becomes its second paragraph

#### Scenario: An empty task item at the top of a page
- **WHEN** the page holds only the empty task item `- [ ] ` and Backspace is pressed at its start
- **THEN** the page holds an empty paragraph

### Requirement: Blank lines in edited lists
An edited list SHALL use one form for all its items: tight, with no blank lines between items or before blocks inside items, or loose, with one separator blank line in each place. It SHALL keep extra blank rows. A nested list SHALL take its own form. The form SHALL be applied after an editing command other than blank row insertion and deletion and when the caret leaves a block whose text was edited. Lists no edit changed, and pages only opened or saved, SHALL keep their source.

#### Scenario: A new item in a list with mixed blank lines
- **WHEN** the source is `* a`, a blank line, `* b`, `* c`, the list holds only single-line items, and Enter is pressed at the end of `c` and `d` is typed
- **THEN** the source reads `* a` / `* b` / `* c` / `* d` with no blank lines

#### Scenario: A nested list keeps its own form
- **WHEN** an item of the outer list gets a second paragraph while its nested list `* x` / `* y` has no blank lines
- **THEN** the outer list's items and blocks are separated by one blank line each, and `* x` / `* y` stay without a blank line between them

#### Scenario: A list nobody edited
- **WHEN** a page holds a list `* a`, a blank line, `* b`, `* c` and text is typed into a paragraph after the list
- **THEN** the list's source is unchanged

#### Scenario: A list inside a quote
- **WHEN** a list inside a quote is written loose
- **THEN** each blank line between its items keeps the quote's `>`

#### Scenario: An empty paragraph before a heading inside an item
- **WHEN** Enter is pressed at the start of a rendered heading under a list item's text
- **THEN** the empty paragraph and the heading are inside the same item, and the caret stays at the start of the heading

### Requirement: Loose only where blank lines are needed
An edited list SHALL be loose when an item contains an empty paragraph or when a block needs a preceding blank line to stay distinct, such as a paragraph, an image or math on its own lines, or a `---` rule. It SHALL otherwise be tight, including when code blocks, tables, quotes, headings or nested lists can remain distinct without blank lines.

#### Scenario: A code block under an item keeps the list tight
- **WHEN** in the list `* a` / `* b` / `* c` Enter is pressed at the end of `b`, then Backspace, then ```` ``` ```` is typed and Enter is pressed, and `x` is typed in the code block
- **THEN** the source reads `* a`, `* b`, the code block holding `x` indented under `b`, `* c`, with no blank lines, and the items are shown close together

#### Scenario: A paragraph under an item makes the list loose
- **WHEN** in the list `* a` / `* b` / `* c` Enter is pressed at the end of `b`, then Backspace, `more` is typed and the cursor leaves the paragraph
- **THEN** the source reads `* a`, `* b`, `more` indented under `b`, `* c`, with one blank line between every two of them, and every item is shown with room around it

#### Scenario: A rule under an item
- **WHEN** a horizontal rule is inserted while the item `b` of the tight list `* a` / `* b` is active
- **THEN** the rule is written `---` after a blank line and the list is written loose, so that `b` stays an item's text and does not become a heading

#### Scenario: Back to tight
- **WHEN** a list is loose only because of the paragraph `more` under its item `b`, and `more` is deleted and the cursor leaves the paragraph
- **THEN** the list is written tight again

#### Scenario: A loose list that needs no blank lines
- **WHEN** a list of single-line items written with blank lines between them is edited with Enter
- **THEN** the list is written tight

### Requirement: Blocks inserted in a list item
Inserting a code block, a math block, a horizontal rule or a table (also pasting cells as a table) while a list item's text is the active block SHALL put the new block into that item, right below its text and before the item's other blocks, at the item's indentation; the list SHALL stay one list.

#### Scenario: A code block inserted in an item
- **WHEN** the cursor is in the item `b` of the list `* a` / `* b` / `* c` and Ctrl+Shift+K is pressed
- **THEN** an empty code block is a block of the item `b`, the cursor is in it, `* c` is still an item of the same list, and the list stays tight

#### Scenario: An ordered list stays numbered
- **WHEN** the cursor is in the item `2.` of the list `1.` / `2.` / `3.` and Ctrl+T is pressed
- **THEN** the table is a block of the item `2.`, and the items keep the numbers 1, 2 and 3 of one list

### Requirement: Editing inside quotes and list items
Inside a quote or list item, Enter, Shift+Enter, Tab, Backspace and Delete SHALL work as at the top level, keeping the quote's `>` and the item's indentation on the lines they change or add; the previous and next blocks are those inside it. Enter in an empty new paragraph inside a quote or list item SHALL leave it. Backspace at the start of the first block of a quote SHALL take that block out of the quote, and at the start of the first block of a list item after its text SHALL join that text.

#### Scenario: Next item in a quote
- **WHEN** Enter is pressed at the end of the item `a` of the quote `> - a`
- **THEN** the source reads `> - a` and `> - ` with the cursor after it

#### Scenario: Out of a quote
- **WHEN** the cursor is at the start of `one` in the quote `> one` / `>` / `> two` and Backspace is pressed
- **THEN** the source reads `one`, a blank line and `> two`

#### Scenario: A paragraph in a list item
- **WHEN** Enter is pressed at the end of the second paragraph of a list item and `x` is typed
- **THEN** `x` is a new paragraph of the same item, indented like it

### Requirement: Indenting list items
In the rendered editor, Tab with a caret or text selection in a list item SHALL nest that item under its previous sibling, moving its descendants with it in their existing order. Tab on a whole-block selection SHALL deepen the selected items in place by one level. Shift+Tab SHALL outdent the active item or the selected range by one level. Each indentation change SHALL be a single undoable edit.

#### Scenario: Tab at a parent
- **WHEN** the list has top-level items `aaa` and `bbb`, with children `ccc` and `ddd` under `bbb` in that order, and Tab is pressed with a caret in `bbb`
- **THEN** `bbb` becomes a child of `aaa`, the caret stays in `bbb`, and `ccc` and `ddd` remain children of `bbb` in that order

#### Scenario: Tab on a selected parent and child
- **WHEN** `bbb` and `ccc` in that same list are selected as whole blocks and Tab is pressed
- **THEN** `bbb` becomes a child of `aaa`, `ccc` stays a child of `bbb`, `ddd` stays at its original depth as a sibling of `bbb`, and the selection stays on `bbb` and `ccc`

#### Scenario: Different marker widths
- **WHEN** a selected parent and child are indented under an ordered item with a wider marker
- **THEN** the selected items deepen by one level, and following unselected items keep their original depth

#### Scenario: Indenting task items
- **WHEN** Tab moves one or more task items
- **THEN** each item keeps its checkbox state

#### Scenario: Nesting sibling items together
- **WHEN** one or more consecutive sibling items after the first are selected as whole blocks and Tab is pressed
- **THEN** they are nested at the same level under the item before the selection

#### Scenario: Nesting an item
- **WHEN** the second item of a bullet list is a leaf, has the cursor and Tab is pressed
- **THEN** it becomes a nested item of the first one

#### Scenario: No sibling for the move
- **WHEN** Tab is pressed on an item or selection without a preceding sibling in its list at its starting level
- **THEN** the list structure and selection stay as they are

#### Scenario: Selection crosses a list boundary
- **WHEN** Tab is pressed on a whole-block selection ending outside the list of the first selected item and its descendants
- **THEN** the list structure and selection stay as they are

#### Scenario: Nesting an empty item
- **WHEN** Enter starts a new item below an item and Tab is pressed, at any depth, before anything is typed
- **THEN** the empty item stays a list item, shown without its marker as typed text, and what is typed next goes into it

#### Scenario: Indenting code or math
- **WHEN** Tab or Shift+Tab is pressed while editing a code or math block
- **THEN** Tab indents and Shift+Tab unindents its lines

### Requirement: Editing code blocks
A code block other than a diagram SHALL be edited as its code, in its box with its highlighting: its fences, the indentation of its lines and the prefixes of a quote or list item it is in are not shown, and lines typed get them. A field SHALL show and change its language. The field SHALL float just below the right edge of the box without taking up space in the page. Backspace in an empty code block SHALL turn it into an empty paragraph.

#### Scenario: Editing a code block
- **WHEN** the cursor is in a fenced code block
- **THEN** the block shows its code in its box, without the fences, and its language in a field floating below the box

#### Scenario: Typing in a code block
- **WHEN** the cursor is at the end of `let x = 1;` in the quoted code block `> ```rust` / `> let x = 1;` / `> ```` and Enter and `x` are typed
- **THEN** the block shows `let x = 1;` and `x` without fences, and the source reads `> let x = 1;` and `> x` between the fences

#### Scenario: Changing the language
- **WHEN** `python` is entered in the language field of the code block ` ```rust `
- **THEN** its opening fence reads ` ```python ` and the code is highlighted as Python

#### Scenario: Removing an empty code block
- **WHEN** Backspace is pressed in a code block holding no code
- **THEN** the code block is gone and the cursor is in an empty paragraph in its place

#### Scenario: Entering and leaving a code block
- **WHEN** the cursor enters and then leaves a code block followed by a paragraph
- **THEN** the language field appears and disappears, and the paragraph stays in place

#### Scenario: Scrolling the active code block
- **WHEN** the code block is partly scrolled out of view
- **THEN** the language field stays within the visible page area whenever it fits beside or over the code box

#### Scenario: Opening a menu or dialog
- **WHEN** a window menu or dialog is open while the cursor is in a code block
- **THEN** the language field is hidden

### Requirement: Down at the end of a code block
Down at the last line of a code block SHALL start a new empty paragraph after it when the block ends the page, or when it is the last block of a list item or quote, inside that item or quote, where any block can be typed. Down in that paragraph while it is empty SHALL move on to the next block, leaving the page unchanged.

#### Scenario: A block after code ending a list item
- **WHEN** Down is pressed at the last line of a code block that is the last block of a list item followed by a paragraph outside the list, and `z` is typed
- **THEN** `z` is a new paragraph of the list item, after the code block, indented like it

#### Scenario: Moving on past the item
- **WHEN** Down is pressed twice at the last line of a code block that is the last block of a list item followed by the paragraph `next`
- **THEN** the cursor is in `next` and the page is unchanged

### Requirement: Auto-pairing
Typing `(`, `[`, `{`, `"`, `'`, `` ` ``, `（`, `「`, `『`, `【` SHALL insert the closing character after the cursor; in code and math blocks only `(`, `[`, `{`, `"`, `'` SHALL be paired. With text selected, `*`, `_`, `~`, `$` (and the opening characters) SHALL enclose the selection. Typing a closing character right before the same one SHALL move over it, and Backspace between an empty pair SHALL delete both. The Edit menu SHALL turn auto-pairing off and on, remembered across starts.

#### Scenario: Pairing a parenthesis
- **WHEN** `(` is typed and then `x` and `)`
- **THEN** the text is `(x)` with the cursor after `)`

#### Scenario: Enclosing a selection
- **WHEN** `word` is selected and `*` is typed
- **THEN** the text becomes `*word*`

### Requirement: Undo and redo
Ctrl+Z SHALL undo and Ctrl+Y (or Ctrl+Shift+Z) SHALL redo the editor's changes, consecutive typing counting as one change, and SHALL put the cursor where the change was. The undo history SHALL be shared by the live preview and source mode.

#### Scenario: Undoing typing
- **WHEN** `hello` is typed into a paragraph and Ctrl+Z is pressed
- **THEN** the paragraph is as before `hello` was typed

### Requirement: Paragraph shortcuts
Ctrl+1 to Ctrl+6 SHALL make the active block a heading of that level and Ctrl+0 a paragraph; Ctrl+= and Ctrl+- SHALL raise and lower the heading level (a paragraph becomes a level-6 heading with Ctrl+=, a level-6 heading a paragraph with Ctrl+-). Ctrl+Shift+K SHALL insert a code block, Ctrl+Shift+M a math block, Ctrl+T a table (see table-editing); Ctrl+Shift+Q SHALL toggle a quote, Ctrl+Shift+[ an ordered list and Ctrl+Shift+] a bullet list on the selected blocks or the active one.

#### Scenario: Heading by shortcut
- **WHEN** the cursor is in the paragraph `Plan` and Ctrl+2 is pressed
- **THEN** the block becomes `## Plan`

#### Scenario: Bullet list over several blocks
- **WHEN** two paragraphs are selected and Ctrl+Shift+] is pressed
- **THEN** both become items of one bullet list

### Requirement: Format shortcuts
Ctrl+B, Ctrl+I, Ctrl+U, Ctrl+Shift+` and Alt+Shift+5 SHALL toggle bold (`**`), italic (`*`), underline (`<u>`), inline code (`` ` ``) and strikethrough (`~~`) around the selection, or around the word at the cursor when nothing is selected; applying one where it already applies SHALL remove it. Ctrl+K SHALL insert a link (see Inserting links); Ctrl+Shift+I SHALL insert images (see image-insertion).

#### Scenario: Bold and back
- **WHEN** `word` is selected and Ctrl+B is pressed twice
- **THEN** the text is `**word**` after the first press and `word` after the second

### Requirement: Inserting links
Ctrl+K SHALL insert a link `[text](url)` around the selection with the cursor in the URL. When the clipboard holds a URL (`scheme://...`, `mailto:`, `file:`) or a file path (`C:\...`, `\\server\...`, `/...`, `./...`, `../...`), Ctrl+K SHALL make it the URL instead, with the cursor after the link, or in the empty link text when nothing is selected. A path in double quotes SHALL be taken without them, its backslashes written as `/`.

#### Scenario: Link from a selection
- **WHEN** `docs` is selected, the clipboard holds no URL or path and Ctrl+K is pressed
- **THEN** the text becomes `[docs]()` with the cursor between the parentheses

#### Scenario: Link to a URL on the clipboard
- **WHEN** `docs` is selected, the clipboard holds `https://example.com/docs` and Ctrl+K is pressed
- **THEN** the text becomes `[docs](https://example.com/docs)` with the cursor after it

#### Scenario: Link to a URL without a selection
- **WHEN** nothing is selected, the clipboard holds `https://example.com` and Ctrl+K is pressed
- **THEN** `[](https://example.com)` is inserted with the cursor between the brackets

#### Scenario: Link to a copied path
- **WHEN** `report` is selected, the clipboard holds `"C:\Work\report.pdf"` and Ctrl+K is pressed
- **THEN** the text becomes `[report](C:/Work/report.pdf)`

### Requirement: Clear formatting
Ctrl+\ SHALL remove the inline formatting (bold, italic, underline, strikethrough, highlight, inline code, sub/superscript and inline HTML tags) from the selection, or from the active block when nothing is selected, keeping the text and the links.

#### Scenario: Clearing a sentence
- **WHEN** `a **b** _c_ <u>d</u>` is selected and Ctrl+\ is pressed
- **THEN** the text becomes `a b c d`

### Requirement: Clipboard
Ctrl+C SHALL put the selection on the clipboard as HTML (rich text) together with its Markdown as plain text; Ctrl+Shift+C SHALL copy the Markdown only. Ctrl+V SHALL paste text as Markdown, an HTML clipboard from another application converted to Markdown (Smart Paste), image data and copied image files as inserted images (see image-insertion); Ctrl+Shift+V SHALL paste the plain text only.

#### Scenario: Smart Paste
- **WHEN** a web page's `<b>bold</b> and <a href="https://x.org">link</a>` is copied in a browser and pasted
- **THEN** `**bold** and [link](https://x.org)` is inserted

#### Scenario: Pasting what was copied here
- **WHEN** a selection is copied in the editor and pasted elsewhere in it
- **THEN** exactly the copied Markdown is inserted

#### Scenario: Copying text inside a code block
- **WHEN** multiple lines of code are selected in a code block inside a list item and copied
- **THEN** the clipboard contains the selected code with its own indentation, excluding the list item's indentation and the fences
- **AND** when copied with Ctrl+C, the HTML contains the same code as preformatted text

### Requirement: Pasting into code
Inside a code block, math block, front matter or HTML block, Ctrl+V SHALL paste the clipboard's plain text as it is, without converting an HTML flavor to Markdown. A clipboard holding HTML only SHALL paste the text of that HTML, one line per block element.

#### Scenario: Pasting code into a code block
- **WHEN** code copied from VS Code (HTML and plain text) is pasted into a code block
- **THEN** the plain text is inserted without backslash escapes or extra blank lines

#### Scenario: Pasting HTML only into a code block
- **WHEN** a clipboard holding only `<div><span>let a_b = c*d;</span></div><div><span>x &lt; y</span></div>` is pasted into a code block
- **THEN** `let a_b = c*d;` and `x < y` are inserted on two lines

### Requirement: Find and replace
Ctrl+F SHALL open Find with the selected text. Ctrl+H SHALL also show Replace. Tab and Shift+Tab SHALL move between the two fields while either has focus. Find SHALL highlight matches, ignoring case unless Match case is on. Enter in Find and F3 SHALL select the next match in its block, and Shift+F3 the previous match. Replace SHALL change the current match and select the next. Replace All SHALL replace every match as one undoable edit. Esc SHALL close the bar.

#### Scenario: Keyboard focus in replace mode
- **WHEN** Ctrl+H opens the bar and the user presses Tab
- **THEN** typing goes into Replace
- **AND** Shift+Tab returns focus to Find

#### Scenario: Replace all
- **WHEN** the page contains `foo` three times and Replace All with `bar` is used
- **THEN** all three become `bar` and one Ctrl+Z restores them

### Requirement: Links and task boxes in rendered blocks
Ctrl+click on a rendered link SHALL follow it: a relative `.md` file opens in the editor, `#anchor` scrolls to the heading with that anchor, another file or directory opens with the default application, a URL in the browser. Clicking the box of a rendered task item SHALL check or uncheck it as one undoable change.

#### Scenario: Link to another page
- **WHEN** `[see](Other.md)` is Ctrl+clicked
- **THEN** `Other.md` (next to the page) opens in an editor window

#### Scenario: Checking a task
- **WHEN** the box of `- [ ] call` is clicked
- **THEN** the source becomes `- [x] call` and the item shows a checked box

### Requirement: Word and character counts
The status bar SHALL show the document's word and character count (Markdown markers excluded; each CJK character counts as a word), and the counts of the selection while text or blocks are selected.

#### Scenario: Counting a selection
- **WHEN** `two words` is selected
- **THEN** the status bar shows the selection's 2 words and 9 characters

### Requirement: Source mode
Ctrl+/ SHALL switch between the live preview and a source mode that shows the whole file as Markdown text with the same styling, and back, keeping the cursor at the same place in the text.

#### Scenario: Selecting across paragraphs
- **WHEN** Ctrl+/ is pressed and text spanning three paragraphs is selected and copied
- **THEN** the clipboard holds the Markdown of exactly the selected text

### Requirement: Outline
Ctrl+O SHALL show and hide an outline beside the document listing only top-level headings, indented by level. Clicking an entry SHALL scroll to that heading. Each editor window SHALL show or hide its own outline. A window that opens SHALL show the outline if it was last shown in any editor window and hide it if it was last hidden, remembered across starts.

#### Scenario: Jumping to a heading
- **WHEN** the outline is shown and `Journal` is clicked in it
- **THEN** the document scrolls so that the heading `Journal` is at the top

#### Scenario: Headings inside blocks
- **WHEN** the outline is shown on a page with a top-level heading and headings inside a list item and a quote
- **THEN** the outline lists only the top-level heading

#### Scenario: The next window shows the outline
- **WHEN** Ctrl+O shows the outline in the editor of `Trip.md` and `Plan.md` is opened
- **THEN** the editor of `Plan.md` opens with the outline shown

#### Scenario: The next window hides the outline
- **WHEN** the outline is shown in the editors of `Trip.md` and `Plan.md`, Ctrl+O hides it in the editor of `Plan.md` and `Notes.md` is opened
- **THEN** the editor of `Notes.md` opens without the outline and the editor of `Trip.md` keeps it

#### Scenario: Remembered across starts
- **WHEN** the outline was last shown, the application is closed and started again and a page is opened
- **THEN** the page's editor opens with the outline shown

### Requirement: Folding the outline
An outline entry followed by headings of a lower level (up to the next heading of the same or a higher level) SHALL have an arrow that folds and unfolds the entries under it, without scrolling the document. By default the outline SHALL be unfolded down to H3: entries of H1 and H2 unfolded, those of H3 and below folded. What was folded or unfolded SHALL be kept while the page is edited, as long as the heading's text stays the same.

#### Scenario: Unfolded down to H3 by default
- **WHEN** the outline is shown for a page with `# A`, `## B`, `### C` and `#### D`
- **THEN** the outline lists `A`, `B` and `C`, with `C` folded and `D` hidden under it

#### Scenario: Unfolding an entry
- **WHEN** the arrow of the folded entry `C` is clicked
- **THEN** `D` is listed under `C` and the document does not scroll

#### Scenario: Folding an entry
- **WHEN** the arrow of the unfolded entry `A` is clicked
- **THEN** only `A` is listed, the headings under it hidden

#### Scenario: Editing the page
- **WHEN** `C` was unfolded and text is typed into a paragraph of the page
- **THEN** `C` stays unfolded

### Requirement: Full screen and zoom
F11 SHALL switch the editor window between full screen and its normal size. Ctrl+Shift+= and Ctrl+Shift+- SHALL zoom the document in and out, and Ctrl+Shift+0 SHALL reset it to 100%; the zoom level SHALL be shown in the status bar and remembered for new editor windows.

#### Scenario: Zooming in
- **WHEN** Ctrl+Shift+= is pressed in an editor at 100%
- **THEN** the document's text is shown larger and the status bar shows the new zoom level

### Requirement: Light and dark themes
The editor's View menu SHALL switch every editor window between a light and a dark theme, remembered across starts. The map window SHALL stay light.

#### Scenario: Dark theme
- **WHEN** the dark theme is chosen in one editor window
- **THEN** all editor windows show light text on a dark background

### Requirement: Editor menus
An editor window SHALL have a menu bar with File, Edit, Paragraph, Format, Table and View menus listing every editor command with its shortcut.

#### Scenario: Shortcut shown
- **WHEN** the Format menu is opened
- **THEN** Bold is listed with Ctrl+B

### Requirement: Page context menu
Right-clicking the page SHALL open a menu (see application-shell, Context menus) offering Cut, Copy, Copy as Markdown, Paste, Paste as Plain Text, Select All, Bold, Italic, Underline, Code, Strikethrough, Link and Clear Formatting, in rendered blocks, in the active block and in source mode alike. A shown image SHALL have its own menu instead (see image-view).

#### Scenario: Formatting the selection
- **WHEN** `world` is selected in the paragraph `hello world`, the selection is right-clicked and Bold is chosen
- **THEN** the paragraph becomes `hello **world**`

#### Scenario: Right-clicking an image
- **WHEN** a shown image is right-clicked
- **THEN** the image menu opens, not the page's

### Requirement: Opening a link from the page menu
Right-clicking a rendered link, in a rendered block or in the active block, SHALL add Open Link at the top of the page's context menu, which follows the link as Ctrl+click does. Right-clicking elsewhere, inside a whole-block selection, or in source mode SHALL NOT add it.

#### Scenario: Opening a link
- **WHEN** the rendered link `[see](Other.md)` is right-clicked and Open Link is chosen
- **THEN** `Other.md` (next to the page) opens in an editor window

#### Scenario: Open Link in the active block
- **WHEN** a link in the block being edited is right-clicked
- **THEN** the menu shows Open Link above the usual entries

#### Scenario: No link under the pointer
- **WHEN** text beside a link, or a plain paragraph, is right-clicked
- **THEN** the menu opens without Open Link

### Requirement: Right-clicking a page selection
Right-clicking inside a whole-block selection SHALL show the commands of the Paragraph menu. A right-click inside the selection SHALL keep it; a right-click anywhere else on the page SHALL first put the cursor where a click there would, without starting to select.

#### Scenario: Right-click selected blocks
- **WHEN** multiple blocks are selected and the highlighted selection is right-clicked
- **THEN** the selection remains and the Paragraph menu commands are shown

#### Scenario: Right-click outside the selection
- **WHEN** text in one paragraph is selected and another rendered paragraph is right-clicked
- **THEN** the cursor is in the right-clicked paragraph where it was clicked, nothing is selected, and the menu is open

### Requirement: A click ends with its release
A click on the page SHALL end with the release of the button, however soon the release follows the press: moving the pointer afterwards SHALL NOT select text, and a block that is edited as its source later (a paragraph that typing turns into a math block) SHALL keep the cursor where it is rather than where the block was clicked.

#### Scenario: Pointer moved after a quick click
- **WHEN** the paragraph `see link end` (with `link` a link) is clicked quickly, Home is pressed and the pointer is moved over `link`, which is Ctrl+clicked
- **THEN** no text is selected

#### Scenario: A paragraph completed into a math block
- **WHEN** the paragraph `$$` / `\frac{1}{0` / `$$` is clicked quickly before `rac`, End is pressed on its second line and `}X` is typed
- **THEN** the source is `$$` / `\frac{1}{0}X` / `$$`

### Requirement: Position kept as the page is laid out anew
When blocks above the visible part of the page change height without being edited - the page zoomed or its window resized, math or a diagram rendered, a block's height measured - the page SHALL scroll with them, so that the block at the top of the visible part stays where it is; after zooming or resizing, as far into that block as before for its new height. Opening, zooming or resizing a long page SHALL NOT wait for every block of the page to be laid out.

#### Scenario: Zooming a scrolled page
- **WHEN** a long page is scrolled down so that the heading `Section 30` is at the top and Ctrl+Shift+= is pressed
- **THEN** the heading `Section 30` stays at the top of the visible part

#### Scenario: Math rendered above the visible part
- **WHEN** a page is scrolled below a display math block, and the math is rendered taller than its source was shown
- **THEN** the text in view stays where it is

### Requirement: Moving list items
Ctrl+Up and Ctrl+Down in a list item (bullet, ordered or task item, at any depth, inside quotes and list items too) SHALL swap the item, together with its nested items and the blocks under it, with the previous and next item of the same list, keeping the cursor where it was in the item's text. The items of an ordered list SHALL keep the numbers in their places. Where the item has no such neighbor, and outside list items, the keys SHALL change nothing.

#### Scenario: Moving a task up
- **WHEN** the cursor is in `- [ ] b` of `- [x] a` / `- [ ] b` and Ctrl+Up is pressed
- **THEN** the list is `- [ ] b` / `- [x] a`, and the cursor is still in `b`

#### Scenario: An item with nested items
- **WHEN** the cursor is in `- a` of `- a` / `  - a1` / `- b` and Ctrl+Down is pressed
- **THEN** the list is `- b` / `- a` / `  - a1`

#### Scenario: A nested item stays under its parent
- **WHEN** the cursor is in the first of the nested items of `- a`, which is followed by `- b`, and Ctrl+Up is pressed
- **THEN** nothing changes

#### Scenario: An ordered list keeps its numbers
- **WHEN** the cursor is in `2. b` of `1. a` / `2. b` and Ctrl+Up is pressed
- **THEN** the list is `1. b` / `2. a`

### Requirement: Move item commands
The Paragraph menu SHALL offer Move Item Up (Ctrl+Up) and Move Item Down (Ctrl+Down). In the source mode they SHALL move the list item at the cursor alike.

#### Scenario: Moving in the source mode
- **WHEN** the source mode is on, the cursor is in `- b` of `- a` / `- b` and Ctrl+Up is pressed
- **THEN** the page is `- b` / `- a`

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

### Requirement: Spacing above editable blank rows
Each editable blank row SHALL have the height and surrounding spacing of a one-line body paragraph at its position. Focusing the row and filling it with text that fits on one body line SHALL preserve its vertical position and the positions of neighboring blocks.

#### Scenario: Typing on the first blank row below a heading
- **WHEN** Enter is pressed at the end of a rendered heading and text is typed on the resulting blank row
- **THEN** the preceding spacing is the same before and after typing, whether the heading ends the page or another block follows

#### Scenario: Typing within consecutive blank rows
- **WHEN** several editable rows appear consecutively and a user fills any one of them with one line of body text
- **THEN** the row and the following content stay at the same height and position
- **AND** the remaining blank rows are still editable

### Requirement: Safe external page links
Following a page link or opening an attachment SHALL pass only HTTP, HTTPS and mailto URLs, directories and recognized document, image and media files to the desktop. Unsupported schemes, launchable file types and Windows network paths SHALL produce an error in the editor.

#### Scenario: Unsupported page link
- **WHEN** the user follows a page link with an unsupported URL scheme
- **THEN** the editor shows an error without opening the destination

### Requirement: Inserting several lines in quotes and list items
Text of several lines pasted or inserted into a block inside a quote or list item SHALL stay in it: each added line SHALL get the quote's `>` and the item's indentation. This applies to pasted text and HTML, to inserted files and images and to dragged assets.

#### Scenario: Two paragraphs into a quote
- **WHEN** `b1`, a blank line and `b2` are pasted at the end of the quote `> a`
- **THEN** the source reads `> ab1`, `>` and `> b2`

#### Scenario: Paragraphs into a list item
- **WHEN** `b1`, a blank line and `b2` are pasted at the end of the item `- a`
- **THEN** the source reads `- ab1`, a blank line and `  b2`

### Requirement: Replacing and deleting selected blocks in quotes
Text pasted or typed over selected blocks SHALL go into the quotes and list item of the first selected block. Deleting selected blocks SHALL leave the blocks around them in their quotes, with no empty quoted line left over.

#### Scenario: Pasting over blocks of a quote
- **WHEN** `b` and `c` of the quote of paragraphs `a`, `b`, `c` are selected and two paragraphs are pasted
- **THEN** the two paragraphs follow `a` inside the quote

#### Scenario: Deleting the end of a quote
- **WHEN** `b` and `c` of that quote are selected and Delete is pressed, with the paragraph `z` after the quote
- **THEN** the source reads `> a`, a blank line and `z`

### Requirement: Copying from quotes and list items
Copied Markdown SHALL NOT contain the `>` of a quote, or the indentation of a list item, that the selection is only a part of. A quote whose blocks are all selected SHALL keep its `>`. The HTML on the clipboard SHALL match the Markdown.

#### Scenario: Part of a quote
- **WHEN** `a` and `b` of the quote of paragraphs `a`, `b`, `c` are selected and copied
- **THEN** the clipboard holds `a`, a blank line and `b`

#### Scenario: A whole quote
- **WHEN** all blocks of that quote are selected and copied
- **THEN** the clipboard holds the quote with its `>`

#### Scenario: A wrapped line in a quote
- **WHEN** text running over the lines `> one` and `> two` of one paragraph is selected and copied
- **THEN** the clipboard holds `one` and `two` on two lines without `>`

#### Scenario: Nested list items
- **WHEN** two items nested under the same item are selected and copied
- **THEN** the clipboard holds them as top-level items

#### Scenario: Part of a quote and the text after it
- **WHEN** the last block of that quote and the paragraph after the quote are selected and copied
- **THEN** the clipboard holds the two paragraphs without `>`

### Requirement: Pasting block elements
Ctrl+V of Markdown that starts or ends with a block element (a list item, heading, quote, code block, table, math block or thematic break) into a paragraph, heading, list item or footnote definition SHALL keep that element a block of its own, apart from the text before and after the cursor, within the block's quotes and list item. Ctrl+Shift+V SHALL insert the text at the cursor.

#### Scenario: A list into a paragraph
- **WHEN** the items `- i1` and `- i2` are pasted between `a` and `c` of the paragraph `ac`
- **THEN** the source reads `a`, a blank line, the two items, a blank line and `c`

#### Scenario: A code block into a list item
- **WHEN** a fenced code block is pasted at the end of the item `- a`
- **THEN** it is a code block of that item

#### Scenario: At the end of formatted text
- **WHEN** a list item is pasted at the end of the paragraph `**ab**`, its markers shown around the cursor
- **THEN** it follows `**ab**`, which stays bold

#### Scenario: Plain paste
- **WHEN** `- i` is pasted with Ctrl+Shift+V between `a` and `c` of the paragraph `ac`
- **THEN** the source reads `a- ic`

#### Scenario: Text that only looks like a marker
- **WHEN** `-` or `1984. A year` is pasted in the middle of a paragraph
- **THEN** it is inserted at the cursor

### Requirement: Pasting list items into a list item
List items pasted into a list item SHALL become items of its list: after the cursor's text, with the text after the cursor as an item following them, before the item at the start of its text, and in place of an empty item. At the end of an item with nested items they SHALL go before those, as nested items.

#### Scenario: In the middle of an item
- **WHEN** `- x` is pasted between `a` and `c` of the item `- ac`
- **THEN** the items are `a`, `x` and `c`

#### Scenario: Into an empty item
- **WHEN** the items `- x` and `- y` are pasted into an empty item after `- a`
- **THEN** the list reads `- a`, `- x`, `- y`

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

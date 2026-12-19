# task-page Specification

## Purpose
A task kept as a page of its own: its status and due date live in the page's front matter, the map and the Tasks view list it, and it can be completed, cancelled, dated, renamed and made from a page or a Next Steps item.

## Requirements

### Requirement: Task pages
A task page SHALL be a page whose front matter, the block between a first line `---` and the next line `---` or `...`, has the key `status`. Its value SHALL be `open`, `done` or `cancelled`; any other value SHALL count as `open`. The optional key `due` SHALL hold a due date as `yy/MM/dd`, read like other due dates; the key `done` holds the day a task was completed or cancelled.

#### Scenario: A task page
- **WHEN** a page starts with `---`, `status: done`, `due: 26/12/20` and `---`
- **THEN** it is a done task page due on 2026-12-20

#### Scenario: A status written by hand
- **WHEN** the front matter says `status: hold`
- **THEN** the page is an open task page

#### Scenario: No status
- **WHEN** the front matter has only `due: 26/12/20`, or the page has none
- **THEN** the page is no task page

### Requirement: Changes to a task page keep everything else
Setting or removing a key of the front matter SHALL change only the line of that key; a missing key SHALL be added before the closing line, with the line ending of the block. Removing the last key SHALL remove the block. Other keys with their comments and quotes, the byte-order mark, line endings and the text below SHALL stay.

#### Scenario: Completing in a page with comments
- **WHEN** `status: open   # open / done` is set to `done`
- **THEN** that line is `status: done` and no other line of the page changes

#### Scenario: Taking Make Task back
- **WHEN** a page without front matter is made a task and the change is taken back
- **THEN** the page is as it was, without a block

### Requirement: Finding task pages
The refresh SHALL find the task pages that have a node outside `archive` nodes, each with the page whose node is the nearest page node above its node, if any, and whether it has a node among the direct children of `root > ToDo`. A ToDo child that links a task page and is named like it SHALL be kept by the refresh.

#### Scenario: Below a page node
- **WHEN** the node of task page `T` is a child of the node of page `P`
- **THEN** `T` is a task page below `P`

#### Scenario: In an archive
- **WHEN** the only node of a task page is below a node named `archive`
- **THEN** the task page is not found

#### Scenario: In ToDo
- **WHEN** ToDo has a child `T` linking the task page `T`
- **THEN** the refresh keeps it and `T` is marked as being in ToDo

### Requirement: Make Task
Make Task in the PKM menu SHALL give the pages of the selected page nodes that are no task pages the front matter `status: open`, in front of everything else in the page, as one undoable step. It SHALL leave task pages alone and tell when no page node is selected.

#### Scenario: A page
- **WHEN** page `P` is selected and Make Task is run twice
- **THEN** `P.md` starts with `---`, `status: open`, `---` once, followed by its former text

### Requirement: New Task Page
New Task Page in the PKM menu SHALL do what New Page does, with the front matter `status: open` followed by a task page template: a `## Contents` chapter without `### Next Steps`, then a `## Journal` chapter with the chapter `### yy/MM/dd` for today (substituted like `${today}`). The tasks view's New Task Page and Convert to Task Page SHALL make their pages from the same template; the notes of a converted item SHALL be put under `## Contents`.

#### Scenario: New task page
- **WHEN** node `Fresh` is selected and New Task Page is run on 2024-05-10
- **THEN** `Fresh.md` starts with the front matter, followed by `## Contents`, `## Journal` and `### 24/05/10`, has no `### Next Steps`, `Fresh.assets/` exists and the node links the page

#### Scenario: Converting an item with notes
- **WHEN** a Next Steps item with a note is converted to a task page
- **THEN** the note is a list item under `## Contents`

### Requirement: Today's chapter in an opened task page
Opening a task page in the page editor, when no window has it open yet, SHALL add the chapter `### yy/MM/dd` for today, with an empty list item, as the first chapter of its `## Journal` chapter (newest first), unless one for today exists, and write the page when that changed it. A page without a `## Journal` chapter SHALL get it at its end; a page that is no task page SHALL be left alone.

#### Scenario: Opening on a new day
- **WHEN** a task page has `## Journal` with the chapter `### 26/12/17` with text, and it is opened on 2026-12-20
- **THEN** the page has `### 26/12/20` with an empty list item first, then `### 26/12/17` with its text

#### Scenario: Opening twice on a day
- **WHEN** a task page is opened, closed unchanged and opened again on the same day
- **THEN** the second opening leaves the page as the first made it

#### Scenario: Today's chapter is there
- **WHEN** a task page has a `### 26/12/20` chapter and it is opened on 2026-12-20
- **THEN** no second chapter for today is added

#### Scenario: A page without a Journal chapter
- **WHEN** a task page ends with its Contents chapter and it is opened on 2026-12-20
- **THEN** the page ends with `## Journal`, `### 26/12/20` and an empty list item

#### Scenario: An ordinary page
- **WHEN** a page without `status` in its front matter is opened
- **THEN** the page file is not changed

### Requirement: Empty past chapters of an opened task page
Opening a task page SHALL delete the date chapters of its Journal that are before today and empty, that is, whose lines are only blank or list markers without text. Chapters of today or later, chapters with any text, and everything else in the page SHALL stay.

#### Scenario: Empty days
- **WHEN** a task page has the chapters `### 26/12/18` and `### 26/12/19`, each with only `* `, and `### 26/12/17` with text, and it is opened on 2026-12-20
- **THEN** `### 26/12/18` and `### 26/12/19` are gone and `### 26/12/17` stays

#### Scenario: Today and later
- **WHEN** an empty `### 26/12/20` and an empty `### 26/12/25` chapter exist and the page is opened on 2026-12-20
- **THEN** both stay

### Requirement: Opening keeps the page's bytes
The tidying of an opened task page SHALL keep the byte-order mark (or its absence) and the line endings of the page, adding lines with the page's line ending, and SHALL change nothing outside the chapters it adds or deletes. A page that cannot be written SHALL still open.

#### Scenario: Line endings
- **WHEN** a task page with CRLF line endings and a byte-order mark gets today's chapter
- **THEN** the lines added end with CRLF and the byte-order mark stays

#### Scenario: A read-only page
- **WHEN** a task page is read-only and has no chapter for today
- **THEN** the page opens and the file is unchanged

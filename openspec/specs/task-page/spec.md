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
New Task Page in the PKM menu SHALL do what New Page does, with the page template preceded by the front matter `status: open`.

#### Scenario: New task page
- **WHEN** node `Fresh` is selected and New Task Page is run
- **THEN** `Fresh.md` starts with the front matter, followed by the page template, `Fresh.assets/` exists and the node links the page

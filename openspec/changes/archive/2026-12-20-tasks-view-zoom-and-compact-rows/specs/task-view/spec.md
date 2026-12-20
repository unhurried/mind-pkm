## ADDED Requirements

### Requirement: Zooming the list
The Tasks view SHALL be zoomable with Ctrl+wheel and, while it is shown, with Zoom In, Zoom Out and Reset Zoom (Ctrl++, Ctrl+-, Ctrl+0; View menu), in the same steps as the map, from 50% to 300%. The zoom SHALL scale the text, check boxes, dates, spacings and the page names of the rows and the section headings, keep the content under the pointer in place as far as it can, and be kept apart from the map's zoom. The Tasks view's zoom SHALL be remembered across restarts.

#### Scenario: Ctrl+wheel
- **WHEN** the wheel is turned up one notch over the list with Ctrl held, at 100%
- **THEN** the list is shown at 110%, and the map's zoom is unchanged

#### Scenario: Keys
- **WHEN** Ctrl++ is pressed twice and then Ctrl+0 in the Tasks view
- **THEN** the list is shown at 125% and then at 100%

#### Scenario: Apart from the map
- **WHEN** the Tasks view is zoomed to 150% and the map is shown
- **THEN** the map is at its own zoom

### Requirement: Compact rows
The rows of the list SHALL leave little room above and below their text, so that many tasks fit on the screen at once.

#### Scenario: Close rows
- **WHEN** a section lists several one-line tasks
- **THEN** less than half a line's height separates the text of one row from the next

## MODIFIED Requirements

### Requirement: The list of tasks
The Tasks view SHALL show one list in the sections ToDo, Due Today, Past Due and Others, in this order, each with its number of tasks, and no switch between lists. The first three SHALL hold the other children of `root > ToDo`, the children of `root > ToDo > Due Today`, and the children of `root > ToDo > Past Due`, in the order of the map; open task pages that are due join Due Today and Past Due. A click on a heading SHALL fold or unfold its section.

#### Scenario: Sections
- **WHEN** ToDo has the children `a (P)`, `b`, an empty Due Today, and Past Due with one item, and page `P` lists `a` and `c`
- **THEN** the list shows ToDo (2) with `a` above `b`, Due Today (0), Past Due (1), and Others (1) with `c`

#### Scenario: Overdue item in ToDo
- **WHEN** a direct child of ToDo starts with a date before today
- **THEN** it is listed once, at its place in the section ToDo

#### Scenario: Without a ToDo node
- **WHEN** the map has no ToDo node and page `P` lists an item
- **THEN** the list shows Others with the item, and no ToDo, Due Today or Past Due

#### Scenario: Nothing to list
- **WHEN** the map has no ToDo node and no page has a task
- **THEN** the view shows `No tasks.`, or `Reading the pages...` until the pages are read

#### Scenario: Pages not read yet
- **WHEN** the Tasks view is shown before the pages have been read
- **THEN** ToDo, Due Today and Past Due are shown, and Others appears once the pages are read

### Requirement: Task rows
A task SHALL be a row with a check box, its due date, its text wrapped to the window's width, and the name of its page at the right end, on one line and cut with an ellipsis when too long. The date and the ` (<page>)` ending SHALL NOT be repeated in the text. A date before today SHALL be shown in red. A task whose node has Freeplane's `button_ok` icon SHALL be shown checked and dimmed. A row SHALL NOT show the child nodes of its node or the notes of its item.

#### Scenario: A task copied from a page
- **WHEN** Past Due holds `24/05/09 pay the bill (Task)` linking `Task.md`
- **THEN** its row shows the date `24/05/09` in red, the text `pay the bill` and the page `Task`

#### Scenario: A task without a page
- **WHEN** ToDo holds the node `call the bank` without a link
- **THEN** its row shows neither a date nor a page

#### Scenario: Children and notes
- **WHEN** a task of ToDo has two child nodes, and an item in Others has notes below it in its page
- **THEN** their rows show the task's text alone, without the children or the notes

#### Scenario: A long page name
- **WHEN** the page of a task has a name too long for the room at the right end of its row
- **THEN** the name is shown on one line, cut with an ellipsis, and in full while the pointer rests on it

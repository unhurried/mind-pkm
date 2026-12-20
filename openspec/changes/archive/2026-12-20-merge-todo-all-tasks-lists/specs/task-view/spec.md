## ADDED Requirements

### Requirement: The list of tasks
The Tasks view SHALL show one list in the sections Past Due, Due Today, ToDo and Others, each with its number of tasks, and no switch between lists. The first three SHALL hold the children of `root > ToDo > Past Due`, of `root > ToDo > Due Today`, and the other children of `root > ToDo`, in the order of the map; open task pages that are due join the first two. A click on a heading SHALL fold or unfold its section.

#### Scenario: Sections
- **WHEN** ToDo has the children `a (P)`, `b`, an empty Due Today, and Past Due with one item, and page `P` lists `a` and `c`
- **THEN** the list shows Past Due (1), Due Today (0), ToDo (2) with `a` above `b`, and Others (1) with `c`

#### Scenario: Overdue item in ToDo
- **WHEN** a direct child of ToDo starts with a date before today
- **THEN** it is listed once, at its place in the section ToDo

#### Scenario: Without a ToDo node
- **WHEN** the map has no ToDo node and page `P` lists an item
- **THEN** the list shows Others with the item, and no Past Due, Due Today or ToDo

#### Scenario: Nothing to list
- **WHEN** the map has no ToDo node and no page has a task
- **THEN** the view shows `No tasks.`, or `Reading the pages...` until the pages are read

#### Scenario: Pages not read yet
- **WHEN** the Tasks view is shown before the pages have been read
- **THEN** Past Due, Due Today and ToDo are shown, and Others appears once the pages are read

### Requirement: Others
Others SHALL hold the Next Steps items of the pages linked by page nodes outside `archive` nodes, and the open task pages, that are in no other section. Pages come in the order of the map, each with its items and then the task pages below its node; pages linked only by items of ToDo follow, and task pages below no page come last. Items copied below `root > ToDo` and task pages in ToDo, Past Due or Due Today SHALL NOT be listed. Without a ToDo node the list SHALL show Others alone.

#### Scenario: More than three items
- **WHEN** the Next Steps of page `P` lists five items, the fourth of which has a copy in ToDo
- **THEN** Others lists the other four, and the fourth is in ToDo only

#### Scenario: A task page below a page
- **WHEN** the node of the open task page `T` is a child of the node of `P`, which lists two items
- **THEN** Others lists the two items and then `T`, and `T` shows `P` at its right end

#### Scenario: Archived page
- **WHEN** a page is linked only by a node below a node named `archive`
- **THEN** its items are not listed

### Requirement: New Task in Page
New Task in Page SHALL ask for a text and add it as the first item of the Next Steps of the selected task's page, with the marker of the item it is put before. It SHALL be offered, in the menu of the right-click and in the Task menu, when one item of a page is selected (also a copy of it in ToDo). The new item SHALL be selected once it is listed. An empty or cancelled text SHALL add nothing.

#### Scenario: Below a task of a page
- **WHEN** the item `step A` of `P` is selected, whose first item in `P.md` is `- step A`, and New Task in Page is run with `step 0`
- **THEN** `P.md` has the line `- step 0` directly above `- step A`

### Requirement: Context menu of the list
Right-clicking empty space or a section's heading SHALL offer New Task, New Task Page, Show Done Tasks, Fold All, Unfold All and Update Next Steps and Search Index.

#### Scenario: Section heading
- **WHEN** the heading ToDo is right-clicked and New Task is chosen
- **THEN** a dialog asks for the text of a task to add to ToDo

### Requirement: New Task in ToDo
New Task (Insert) SHALL ask for a text and add it as the first child of `root > ToDo` without a link, whatever is selected. The new task SHALL be selected. An empty or cancelled text SHALL add nothing.

#### Scenario: In ToDo
- **WHEN** New Task is run and `call the bank` is entered
- **THEN** `call the bank` is the first task of the section ToDo and no page is changed

#### Scenario: Cancelled
- **WHEN** New Task is run and the dialog is cancelled
- **THEN** nothing is added

## MODIFIED Requirements

### Requirement: Task rows
A task SHALL be a row with a check box, its due date, its text wrapped to the window's width, and the name of its page at the right end. The date and the ` (<page>)` ending SHALL NOT be repeated in the text. The name of the page SHALL stay on one line: one too long for its room SHALL be cut with an ellipsis and shown in full while the pointer rests on it. A date before today SHALL be shown in red. A task whose node has Freeplane's `button_ok` icon SHALL be shown checked and dimmed. A row SHALL NOT show the child nodes of its task's node or the notes of its item.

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

### Requirement: Task context menu
Right-clicking a task SHALL offer Complete, Cancel Task, Open Page, Show in Map, Edit Task, Due Date, Convert to Task Page, New Task in Page, Move to Top, Move Up, Move Down, Add to ToDo and Remove from ToDo, each with its shortcut. An item SHALL be left out when it does not apply to every selected task; Edit Task, Due Date, Convert to Task Page and New Task in Page also when several are selected. Commands on the structure of the map SHALL NOT be offered.

#### Scenario: A task without a page
- **WHEN** a task of the section ToDo that links nothing is right-clicked
- **THEN** the menu has no Open Page, Show in Map, New Task in Page or Add to ToDo

#### Scenario: A past due task
- **WHEN** a task in the section Past Due is right-clicked
- **THEN** the menu has Add to ToDo, but not Remove from ToDo or the Move items

### Requirement: Show Done Tasks
The Task menu SHALL offer Show Done Tasks, checked while it is on. While it is on, done and cancelled task pages SHALL be listed in Others with the open ones.

#### Scenario: A done task page
- **WHEN** `T` is done and Show Done Tasks is turned on
- **THEN** `T` is listed checked in Others, and turned off it is gone again

### Requirement: New Task Page
New Task Page SHALL ask for a name and make a task page of it as New Task Page on the map does. Its node SHALL be a child of the node of the page of the selected task when that task is in Others and has a page, and the first child of ToDo otherwise. The new task SHALL be selected.

#### Scenario: Below a page
- **WHEN** an item of `P` in Others is selected, New Task Page is chosen and `New one` is entered
- **THEN** `New one.md` is a task page, its node is a child of the node of `P`, and it is listed in Others after the items of `P`

#### Scenario: In ToDo
- **WHEN** a task of the section ToDo is selected and New Task Page is chosen with `New one`
- **THEN** the node of `New one` is the first child of ToDo

#### Scenario: Name taken
- **WHEN** the name entered is a page that exists
- **THEN** a message says so and nothing changes

### Requirement: Adding to and removing from ToDo
Add to ToDo (F8) SHALL put the selected tasks of pages that are not in `root > ToDo` at its top, as F8 does on the map; a task page becomes a child named like it that links it. Remove from ToDo (Delete or F11) SHALL delete the selected tasks of the section ToDo from the map and leave their pages as they are; a task without a page, which is deleted for good, SHALL be asked about when its node has children. A task removed from ToDo SHALL be listed in Others again.

#### Scenario: The fifth item of a page
- **WHEN** the fifth item `e` of page `P` is selected in Others and F8 is pressed
- **THEN** ToDo starts with `e (P)` linking `P.md`, and `e` is no longer in Others

#### Scenario: A task page
- **WHEN** the task page `T` is selected in Others and F8 is pressed
- **THEN** ToDo starts with `T` linking `T.md`, and `T` is no longer in Others

#### Scenario: Not now after all
- **WHEN** `step A (P)` is removed from ToDo
- **THEN** it is gone from ToDo, `P.md` still lists it and Others lists it

### Requirement: Ordering ToDo
The selected tasks of the section ToDo SHALL be moved up and down with Ctrl+Up and Ctrl+Down, to the top with Move to Top, and to another place in the section by dragging, with a line showing where they will go and Esc cancelling. The order SHALL be that of the nodes on the map. Tasks of other sections, Others included, SHALL NOT be moved.

#### Scenario: Move to Top
- **WHEN** the third task of the section ToDo is moved to the top
- **THEN** its node is the first child of `root > ToDo`

#### Scenario: A task of Others
- **WHEN** a task of Others is selected and Move Up is chosen
- **THEN** the order of the list does not change

### Requirement: Task pages as tasks
A task page (see task-page) SHALL be a task as well: its row shows its name as the text, its `due` date as the date and, at the right end, `<page> · page · <state>`, with the page its node is below and its state when it is not open, each left out when it does not apply. A done or cancelled one SHALL be shown checked and dimmed. Open task pages with a due date before today, respectively today, that are not in ToDo SHALL be in Past Due, respectively Due Today, after the nodes there.

#### Scenario: Due yesterday
- **WHEN** an open task page `T` is due yesterday and has no node in ToDo
- **THEN** Past Due lists `T` with its date in red, and Others does not list it

#### Scenario: Not yet due
- **WHEN** an open task page is due next week
- **THEN** it is in neither Past Due nor Due Today, but in Others

## REMOVED Requirements

### Requirement: ToDo list
**Reason**: The lists ToDo and All Tasks are merged into one list (see "The list of tasks").
**Migration**: Past Due, Due Today and ToDo are the first three sections of the one list.

### Requirement: All Tasks list
**Reason**: The list All Tasks is merged into the section Others of the one list (see "The list of tasks").
**Migration**: The items of Next Steps and task pages that are not in ToDo are in Others, without a heading per page.

### Requirement: Items and headings of All Tasks
**Reason**: Rows show no notes, tasks are no longer marked `in ToDo`, and there are no headings of pages to fold.
**Migration**: Sections are folded by a click on their heading.

### Requirement: Context menus beside the tasks
**Reason**: There are no headings of pages any more; the menu of a section's heading and of empty space is "Context menu of the list".
**Migration**: New Task Page and New Task in Page are chosen on a task of the page.

### Requirement: New task
**Reason**: New Task no longer adds to a page; it always adds to ToDo (see "New Task in ToDo"), and adding to a page is "New Task in Page".
**Migration**: Select a task of the page and run New Task in Page.

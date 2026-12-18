# Spec Delta

## RENAMED Requirements
- FROM: `### Requirement: All Next Steps list`
- TO: `### Requirement: All Tasks list`
- FROM: `### Requirement: Items and headings of All Next Steps`
- TO: `### Requirement: Items and headings of All Tasks`

## ADDED Requirements

### Requirement: Task pages as tasks
A task page (see task-page) SHALL be a task as well: its row shows its name as the text, its `due` date as the date and the mark `page`, with the page its node is below and its state when it is not open. A done or cancelled one SHALL be shown checked and dimmed. Open task pages with a due date before today, respectively today, that are not in ToDo SHALL be in Past Due, respectively Due Today, after the nodes there.

#### Scenario: Due yesterday
- **WHEN** an open task page `T` is due yesterday and has no node in ToDo
- **THEN** Past Due lists `T` with its date in red

#### Scenario: Not yet due
- **WHEN** an open task page is due next week
- **THEN** it is in neither Past Due nor Due Today, but in All Tasks

### Requirement: Completing and cancelling a task page
Complete SHALL give a task page the status `done` and the day as `done`; applied to a done or cancelled task page it SHALL open it again and remove `done`. Cancel Task SHALL give it the status `cancelled`. Page and node SHALL stay, except that the node of a finished task page among the children of ToDo SHALL be deleted. When open task pages are below the one finished, a question SHALL list them first.

#### Scenario: Completing
- **WHEN** the open task page `T` is completed
- **THEN** `T.md` has `status: done` and `done: <today>`, `T` is gone from the lists and its node is still on the map

#### Scenario: Open tasks below
- **WHEN** the task page `T` has an open task page `U` below its node and `T` is completed
- **THEN** a question lists `U`, and after No nothing changes

#### Scenario: Opened again
- **WHEN** a done task page is completed
- **THEN** `T.md` has `status: open` and no `done`

### Requirement: Show Done Tasks
The Task menu SHALL offer Show Done Tasks, checked while it is on, in the list All Tasks only. While it is on, done and cancelled task pages SHALL be listed with the open ones.

#### Scenario: A done task page
- **WHEN** `T` is done and Show Done Tasks is turned on
- **THEN** `T` is listed checked, and turned off it is gone again

### Requirement: New Task Page
New Task Page SHALL ask for a name and make a task page of it as New Task Page on the map does. Its node SHALL be a child of the node of the page of the selected heading or task in All Tasks, and the first child of ToDo in the list ToDo. The new task SHALL be selected.

#### Scenario: Below a page
- **WHEN** New Task Page is chosen on the heading of `P` and `New one` is entered
- **THEN** `New one.md` is a task page, its node is a child of the node of `P`, and it is listed under `P`

#### Scenario: Name taken
- **WHEN** the name entered is a page that exists
- **THEN** a message says so and nothing changes

### Requirement: Convert to Task Page
Convert to Task Page SHALL make a task page of the selected item, named by the user, with the item's date as `due` and its notes under `## Contents`. It SHALL take the item out of its page and its copies off the map, and put a node of the new page below the page's node, as one undo step. It SHALL refuse a name a page has.

#### Scenario: An item
- **WHEN** the item `24/12/20 pay the bill` of `P` is converted to `Pay`
- **THEN** `Pay.md` has `due: 24/12/20`, `P.md` no longer lists the item, and Ctrl+Z puts the item back

#### Scenario: Name taken
- **WHEN** the name entered is a page that exists
- **THEN** a message says so and nothing changes

## MODIFIED Requirements

### Requirement: ToDo list
The Tasks view SHALL open with its list ToDo: the sections Past Due, Due Today and ToDo, in this order, each with its number of tasks, holding the children of `root > ToDo > Past Due`, of `root > ToDo > Due Today`, and the other children of `root > ToDo`, in the order of the map; open task pages that are due join the first two. A click on a section's heading SHALL fold or unfold it. If the map has no ToDo node, the list SHALL show `ToDo node is missing.`

#### Scenario: Sections
- **WHEN** ToDo has the children `a (P)`, `b`, an empty Due Today, and Past Due with one item
- **THEN** the list shows Past Due (1), Due Today (0) and ToDo (2) with `a` above `b`

#### Scenario: Overdue item in ToDo
- **WHEN** a direct child of ToDo starts with a date before today
- **THEN** it is listed once, at its place in the section ToDo

### Requirement: All Tasks list
The list All Tasks SHALL show, under a heading with the page's name and its number of tasks, every Next Steps item of the pages linked by page nodes outside `archive` nodes and the open task pages whose node is below that page's node, pages in the order of the map, items first. Task pages below no page SHALL be under the heading Others, last. Pages without tasks SHALL NOT be listed; pages linked only by items of ToDo come after the others.

#### Scenario: More than three items
- **WHEN** the Next Steps of page `P` lists five items, the fourth of which is in ToDo
- **THEN** the heading `P (5)` is followed by all five, the fourth marked as being in ToDo

#### Scenario: A task page below a page
- **WHEN** the node of the open task page `T` is a child of the node of `P`, which lists five items
- **THEN** the heading `P (6)` is followed by the five items and `T`

#### Scenario: Archived page
- **WHEN** a page is linked only by a node below a node named `archive`
- **THEN** its items are not listed

### Requirement: Items and headings of All Tasks
In All Tasks, the notes of an item SHALL be shown indented below it, and items and task pages that are in `root > ToDo` SHALL be marked `in ToDo`. A click on a page's heading SHALL fold or unfold it.

#### Scenario: Folded page
- **WHEN** the heading `P (5)` is clicked
- **THEN** the five items are hidden, and the heading with its number stays

### Requirement: Task context menu
Right-clicking a task SHALL offer Complete, Cancel Task, Open Page, Show in Map, Edit Task, Due Date, Convert to Task Page, Move to Top, Move Up, Move Down, Add to ToDo and Remove from ToDo, each with its shortcut. An item SHALL be left out when it does not apply to every selected task; Edit Task, Due Date and Convert to Task Page also when several are selected. Commands on the structure of the map SHALL NOT be offered.

#### Scenario: A task without a page
- **WHEN** a task of the section ToDo that links nothing is right-clicked
- **THEN** the menu has no Open Page, Show in Map or Add to ToDo

#### Scenario: A past due task
- **WHEN** a task in the section Past Due is right-clicked
- **THEN** the menu has Add to ToDo, but not Remove from ToDo or the Move items

### Requirement: Context menus beside the tasks
Right-clicking a page's heading in All Tasks SHALL offer New Task, New Task Page, Open Page, Show in Map, Fold All and Unfold All. Right-clicking empty space or a section's heading SHALL offer New Task and New Task Page (in the list ToDo only), Show Done Tasks (in All Tasks only), Fold All, Unfold All and Update Next Steps and Search Index.

#### Scenario: Page heading
- **WHEN** the heading of page `P` is right-clicked and New Task is chosen
- **THEN** a dialog asks for the text of a task to add to `P`

### Requirement: Editing a task
Edit Task (F2 or Ctrl+E) SHALL ask for the whole text of the selected task, its date included and the ` (<page>)` ending left out. For a task of a page it SHALL replace the item's text in the Next Steps, keeping its marker and notes, and the text of its copies on the map, which keep their place, icons and attributes. For a task page it SHALL rename the page as Edit does on the map. An empty text SHALL change nothing; a text of one character SHALL be refused for an item.

#### Scenario: Rewording a task in ToDo
- **WHEN** `step A (P)`, the second item of ToDo, is changed to `step A with Bob`
- **THEN** `P.md` lists `step A with Bob`, the second item of ToDo is `step A with Bob (P)`, and it is still there after the next refresh

#### Scenario: Renaming a task page
- **WHEN** the task page `T` is edited to `T2`
- **THEN** `T2.md` and `T2.assets` replace `T.md` and `T.assets`, and the list shows `T2`

### Requirement: Setting the due date
Due Date (Ctrl+D) SHALL ask for a date as `yy/MM/dd`, starting with the task's date or today's, and put it in front of the task's text in place of the date there, or in the key `due` of a task page; an empty answer SHALL remove the date. Anything else SHALL be refused with a message. The change SHALL reach the page and the map as Edit Task's does.

#### Scenario: Postponing
- **WHEN** the date of the past due task `24/05/09 pay the bill` of page `Task` is set to `24/06/01` on 2024-05-10
- **THEN** `Task.md` lists `24/06/01 pay the bill` and the task is no longer in Past Due

#### Scenario: A task page
- **WHEN** the due date of the task page `T` is set to `24/06/01`
- **THEN** `T.md` has `due: 24/06/01` and nothing else of it changes

#### Scenario: Not a date
- **WHEN** `24/13/01` is entered
- **THEN** a message is shown and the task is unchanged

### Requirement: New task
New Task (Insert) SHALL ask for a text and add it, in the list ToDo, as the first child of `root > ToDo` without a link, and in All Tasks, as the first item of the Next Steps of the page whose heading was right-clicked or whose task is selected, with the marker of the item it is put before. The new task SHALL be selected. With nothing selected in All Tasks, the status bar SHALL ask to select a task of the page. An empty or cancelled text SHALL add nothing.

#### Scenario: In ToDo
- **WHEN** New Task is run in the list ToDo and `call the bank` is entered
- **THEN** `call the bank` is the first task of the section ToDo and no page is changed

#### Scenario: In a page
- **WHEN** New Task is chosen on the heading of `P`, whose first item is `- step A`, and `step 0` is entered
- **THEN** `P.md` has the line `- step 0` directly above `- step A`

### Requirement: Adding to and removing from ToDo
Add to ToDo (F8) SHALL put the selected tasks of pages that are not in `root > ToDo` at its top, as F8 does on the map; a task page becomes a child named like it that links it. Remove from ToDo (Delete or F11) SHALL delete the selected tasks of the section ToDo from the map and leave their pages as they are; a task without a page, which is deleted for good, SHALL be asked about when its node has children.

#### Scenario: The fifth item of a page
- **WHEN** the fifth item `e` of page `P` is selected in All Tasks and F8 is pressed
- **THEN** ToDo starts with `e (P)` linking `P.md`

#### Scenario: A task page
- **WHEN** the task page `T` is selected in All Tasks and F8 is pressed
- **THEN** ToDo starts with `T` linking `T.md`, and it is marked `in ToDo`

#### Scenario: Not now after all
- **WHEN** `step A (P)` is removed from ToDo
- **THEN** it is gone from ToDo, `P.md` still lists it and All Tasks still shows it

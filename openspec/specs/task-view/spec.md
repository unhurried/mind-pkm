# task-view Specification

## Purpose
Working with tasks in a list of their own instead of on the map: seeing the ToDo list and the Next Steps of all pages, and completing, editing, dating, adding and ordering tasks with commands made for them.

## Requirements

### Requirement: Switching between the map and the tasks
The map window SHALL show either the map or the Tasks view, switched with the tabs Map and Tasks at the right end of the menu bar, with View → Map / Tasks, or with Ctrl+T. The search panel, dialogs, status bar, saving and undo history SHALL be the same in both. Each view SHALL keep its selection and scroll position while the other is shown. Without an open map there SHALL be no tabs.

#### Scenario: There and back
- **WHEN** a node is selected on the map and Ctrl+T is pressed twice
- **THEN** the Tasks view is shown, then the map at the same place with the same node selected

#### Scenario: Tabs need a map
- **WHEN** the welcome screen is shown
- **THEN** the menu bar has no tabs, and they appear once a map is opened

### Requirement: ToDo list
The Tasks view SHALL open with its list ToDo: the sections Past Due, Due Today and ToDo, in this order, each with its number of tasks, holding the children of `root > ToDo > Past Due`, of `root > ToDo > Due Today`, and the other children of `root > ToDo`, in the order of the map. A click on a section's heading SHALL fold or unfold it. If the map has no ToDo node, the list SHALL show `ToDo node is missing.`

#### Scenario: Sections
- **WHEN** ToDo has the children `a (P)`, `b`, an empty Due Today, and Past Due with one item
- **THEN** the list shows Past Due (1), Due Today (0) and ToDo (2) with `a` above `b`

#### Scenario: Overdue item in ToDo
- **WHEN** a direct child of ToDo starts with a date before today
- **THEN** it is listed once, at its place in the section ToDo

### Requirement: Task rows
A task SHALL be a row with a check box, its due date, its text wrapped to the window's width, and the name of its page. The date and the ` (<page>)` ending SHALL NOT be repeated in the text. A date before today SHALL be shown in red. A task whose node has Freeplane's `button_ok` icon SHALL be shown checked and dimmed. Children of a task's node SHALL be shown indented below it, without a check box.

#### Scenario: A task copied from a page
- **WHEN** Past Due holds `24/05/09 pay the bill (Task)` linking `Task.md`
- **THEN** its row shows the date `24/05/09` in red, the text `pay the bill` and the page `Task`

#### Scenario: A task without a page
- **WHEN** ToDo holds the node `call the bank` without a link
- **THEN** its row shows neither a date nor a page

### Requirement: All Next Steps list
The list All Next Steps SHALL show every Next Steps item (not only the first three) of the pages linked by page nodes outside `archive` nodes, under a heading with the page's name and its number of items, pages in the order of the map and items in the order of the page. Each page SHALL be listed once, and pages without items not at all. Pages linked only by items of ToDo SHALL come last.

#### Scenario: More than three items
- **WHEN** the Next Steps of page `P` lists five items, the fourth of which is in ToDo
- **THEN** the heading `P (5)` is followed by all five, the fourth marked as being in ToDo

#### Scenario: Archived page
- **WHEN** a page is linked only by a node below a node named `archive`
- **THEN** its items are not listed

### Requirement: Items and headings of All Next Steps
In All Next Steps, the notes of an item SHALL be shown indented below it, and items that are in `root > ToDo` SHALL be marked `in ToDo`. A click on a page's heading SHALL fold or unfold it.

#### Scenario: Folded page
- **WHEN** the heading `P (5)` is clicked
- **THEN** the five items are hidden, and the heading with its number stays

### Requirement: Keeping the lists current
While the Tasks view is shown, the pages SHALL be read again and the Next Steps refresh applied when the view is switched to, when the window gets the keyboard back, when a page is saved in an editor window, and after each change the view makes to a page. This SHALL happen in the background, without updating the search index, and SHALL keep the selection and the scroll position.

#### Scenario: A step removed in the editor
- **WHEN** a task's line is deleted in an editor window, the page is saved and the map window is clicked
- **THEN** the task is gone from the list

### Requirement: Selecting tasks
A click SHALL select a task, Ctrl+click add or remove one, and Shift+click select a range; Up and Down SHALL move the selection, with Shift extending it, and Home and End go to the first and last task. Keys SHALL scroll the focused task into view. A right-click SHALL select an unselected task first and keep the selection on a selected one. When the selected tasks disappear, the task that takes their place SHALL be selected.

#### Scenario: Completing from the keyboard
- **WHEN** the second of four tasks is selected and completed
- **THEN** the task that was third is selected

### Requirement: Opening a task's page
Enter, F1, Ctrl+O, a double-click on the row, a click on the page's name and the menu item Open Page SHALL open the pages of the selected tasks as Open (F1) does for page nodes. A task without a page SHALL show `no page to open.` in the status bar.

#### Scenario: Double-click
- **WHEN** the row of `pay the bill (Task)` is double-clicked
- **THEN** `Task.md` is opened and the task's text is not edited

### Requirement: Task context menu
Right-clicking a task SHALL offer Complete, Open Page, Show in Map, Edit Task, Due Date, Move to Top, Move Up, Move Down, Add to ToDo and Remove from ToDo, each with its shortcut. An item SHALL be left out when it does not apply to every selected task, and Edit Task and Due Date also when several are selected. Commands on the structure of the map SHALL NOT be offered.

#### Scenario: A task without a page
- **WHEN** a task of the section ToDo that links nothing is right-clicked
- **THEN** the menu has no Open Page, Show in Map or Add to ToDo

#### Scenario: A past due task
- **WHEN** a task in the section Past Due is right-clicked
- **THEN** the menu has Add to ToDo, but not Remove from ToDo or the Move items

### Requirement: Context menus beside the tasks
Right-clicking a page's heading in All Next Steps SHALL offer New Task, Open Page, Show in Map, Fold All and Unfold All. Right-clicking empty space or a section's heading SHALL offer New Task (in the list ToDo only), Fold All, Unfold All and Update Next Steps and Search Index.

#### Scenario: Page heading
- **WHEN** the heading of page `P` is right-clicked and New Task is chosen
- **THEN** a dialog asks for the text of a task to add to `P`

### Requirement: Completing a task of a page
Complete (a click on the check box, Space or the menu) SHALL delete the task's line from its page's Next Steps, save the page, and remove the task from every list and from the page node's children. The status bar SHALL tell that it can be undone. If the page no longer has the item, the page SHALL be left as it is, a message SHALL say so, and the lists SHALL be read again.

#### Scenario: A task in ToDo
- **WHEN** `step A (P)` is completed in the ToDo list
- **THEN** `P.md` no longer lists `step A`, and neither ToDo nor the children of the page node `P` hold it

#### Scenario: The line is gone already
- **WHEN** `step A` was deleted from `P.md` by another program and is completed before the lists were read again
- **THEN** `P.md` is not written and a message names the task

### Requirement: Completing a task with notes
The lines below an item that start with a space or tab, up to the next line that does not, with the blank lines between them, SHALL be its notes. Completing a task with notes, or a task whose node in ToDo has children of its own, SHALL first ask, showing what will be deleted with it; after Yes both SHALL go, after No nothing SHALL change. Tasks without either SHALL be completed without a question. Several tasks completed together SHALL be asked about once.

#### Scenario: Notes below the item
- **WHEN** `* step A` followed by `  * ask Bob first` and `* step B` is in the Next Steps and `step A` is completed and confirmed
- **THEN** the dialog showed `ask Bob first`, and the page keeps `* step B` but neither of the other lines

#### Scenario: A page put into ToDo
- **WHEN** a page node `P` in ToDo, whose children are only copies of its Next Steps, is completed
- **THEN** it is deleted from ToDo without a question, and `P.md` is unchanged

#### Scenario: Declined
- **WHEN** the question is answered with No
- **THEN** the page, the map and the undo history are unchanged

### Requirement: Completing a task without a page
Completing a task of ToDo that is not an item of a page's Next Steps SHALL delete its node from the map and change no file, also when the node links a page, a directory or another node.

#### Scenario: A page put into ToDo as a whole
- **WHEN** ToDo holds a node that links the node of page `P`, and it is completed
- **THEN** the node is gone from ToDo, and `P.md` and the node of `P` are unchanged

### Requirement: Editing a task
Edit Task (F2 or Ctrl+E) SHALL ask for the whole text of the selected task, its date included and the ` (<page>)` ending left out. For a task of a page it SHALL replace the item's text in the Next Steps, keeping its marker and notes, and the text of its copies on the map, which keep their place, icons and attributes. An empty text SHALL change nothing; for a task of a page, a text of one character SHALL be refused.

#### Scenario: Rewording a task in ToDo
- **WHEN** `step A (P)`, the second item of ToDo, is changed to `step A with Bob`
- **THEN** `P.md` lists `step A with Bob`, the second item of ToDo is `step A with Bob (P)`, and it is still there after the next refresh

### Requirement: Setting the due date
Due Date (Ctrl+D) SHALL ask for a date as `yy/MM/dd`, starting with the task's date or today's, and put it in front of the task's text in place of the date there; an empty answer SHALL remove the date. Anything else SHALL be refused with a message. The change SHALL reach the page and the map as Edit Task's does.

#### Scenario: Postponing
- **WHEN** the date of the past due task `24/05/09 pay the bill` of page `Task` is set to `24/06/01` on 2024-05-10
- **THEN** `Task.md` lists `24/06/01 pay the bill` and the task is no longer in Past Due

#### Scenario: Not a date
- **WHEN** `24/13/01` is entered
- **THEN** a message is shown and the task is unchanged

### Requirement: New task
New Task (Insert) SHALL ask for a text and add it, in the list ToDo, as the first child of `root > ToDo` without a link, and in All Next Steps, as the first item of the Next Steps of the page whose heading was right-clicked or whose task is selected, with the marker of the item it is put before. The new task SHALL be selected. With nothing selected in All Next Steps, the status bar SHALL ask to select a task of the page. An empty or cancelled text SHALL add nothing.

#### Scenario: In ToDo
- **WHEN** New Task is run in the list ToDo and `call the bank` is entered
- **THEN** `call the bank` is the first task of the section ToDo and no page is changed

#### Scenario: In a page
- **WHEN** New Task is chosen on the heading of `P`, whose first item is `- step A`, and `step 0` is entered
- **THEN** `P.md` has the line `- step 0` directly above `- step A`

### Requirement: Adding to and removing from ToDo
Add to ToDo (F8) SHALL put the selected tasks of pages that are not in `root > ToDo` at its top, as F8 does on the map. Remove from ToDo (Delete or F11) SHALL delete the selected tasks of the section ToDo from the map and leave their pages as they are; a task without a page, which is deleted for good, SHALL be asked about when its node has children.

#### Scenario: The fifth item of a page
- **WHEN** the fifth item `e` of page `P` is selected in All Next Steps and F8 is pressed
- **THEN** ToDo starts with `e (P)` linking `P.md`

#### Scenario: Not now after all
- **WHEN** `step A (P)` is removed from ToDo
- **THEN** it is gone from ToDo, `P.md` still lists it and All Next Steps still shows it

### Requirement: Ordering ToDo
The selected tasks of the section ToDo SHALL be moved up and down with Ctrl+Up and Ctrl+Down, to the top with Move to Top, and to another place in the section by dragging, with a line showing where they will go and Esc cancelling. The order SHALL be that of the nodes on the map. Tasks of other sections and of All Next Steps SHALL NOT be moved.

#### Scenario: Move to Top
- **WHEN** the third task of the section ToDo is moved to the top
- **THEN** its node is the first child of `root > ToDo`

### Requirement: Show in Map
Show in Map SHALL switch to the map and select and center the node of the task's page, unfolding its ancestors, and showing all nodes if the filter hides it.

#### Scenario: From a task to its page node
- **WHEN** Show in Map is chosen on `step A (P)`
- **THEN** the map is shown with the page node `P` selected and centered

### Requirement: Changes to pages keep everything else
A change to a page from the Tasks view SHALL touch only the lines of the tasks concerned: every other byte, including the byte-order mark or its absence, the line endings and the end of the file, SHALL stay. The page SHALL be replaced in one step, so that a failure leaves it whole. Only pages inside the document directory that are not reached through symbolic links or Windows reparse points below it SHALL be changed.

#### Scenario: A page without a byte-order mark
- **WHEN** a task is completed in a page with CRLF line endings and no byte-order mark
- **THEN** the file differs from before only by the task's line

#### Scenario: Read-only page
- **WHEN** a task of a page that cannot be written is completed
- **THEN** the error is shown and the task stays in the page and on the map

### Requirement: Pages open in an editor
When the page to be changed is open in an editor window with unsaved changes, these SHALL be saved first, and the editor SHALL show the changed page. If that file was also changed by another program, the task SHALL NOT be changed and a message SHALL say why.

#### Scenario: Unsaved text in the editor
- **WHEN** `P` is open with an unsaved sentence and `step A` is completed in the Tasks view
- **THEN** `P.md` has the sentence and no longer `step A`, and the editor shows the same without unsaved changes

### Requirement: Undoing changes to tasks
Ctrl+Z SHALL take back a change made in the Tasks view in one step, in the map and in the pages, and Ctrl+Y SHALL repeat it. Taking back a completion SHALL put the line and its notes back where they were, also when other parts of the page were changed meanwhile, and the task back to its place in ToDo, also when a refresh ran in between. If a page can no longer take the change, the page SHALL be left as it is and a message SHALL say so.

#### Scenario: Completed by mistake
- **WHEN** `step A (P)`, the second item of ToDo, is completed, a refresh runs, text is added to the Journal of `P`, and Ctrl+Z is pressed
- **THEN** `step A` is back at its place in the Next Steps of `P.md`, the Journal keeps the new text, `step A (P)` is the second item of ToDo, and the status bar no longer tells of the completion

#### Scenario: The section is gone
- **WHEN** the Next Steps heading was deleted from `P.md` after the completion and Ctrl+Z is pressed
- **THEN** `P.md` is not changed and a message names the page and the task

### Requirement: Commands in the Tasks view
The menu bar SHALL have a menu Task with the commands of the Tasks view, each with its shortcut, dimmed on the map and when they do not apply to the selection. While the Tasks view is shown, the menu bar's items that act on map nodes only SHALL be dimmed, and their shortcuts SHALL do nothing; File commands, Undo, Redo, Search, Update and the commands the Tasks view has of its own SHALL work. Choosing a node in the search panel SHALL switch to the map.

#### Scenario: Tab in the Tasks view
- **WHEN** Tab is pressed with a task selected
- **THEN** no node is created

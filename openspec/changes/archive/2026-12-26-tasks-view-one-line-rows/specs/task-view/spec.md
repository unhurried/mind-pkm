# Spec Delta

## MODIFIED Requirements

### Requirement: Task rows
A task SHALL be a row with a check box, its due date, its text and the name of its page at the right end. The text and the name SHALL each be on one line, cut with an ellipsis when too long. The date and the ` (<page>)` ending SHALL NOT be repeated in the text. A date before today SHALL be shown in red. A task whose node has Freeplane's `button_ok` icon SHALL be shown checked and dimmed. A row SHALL NOT show the child nodes of its node or the notes of its item.

#### Scenario: A task copied from a page
- **WHEN** Past Due holds `24/05/09 pay the bill (Task)` linking `Task.md`
- **THEN** its row shows the date `24/05/09` in red, the text `pay the bill` and the page `Task`

#### Scenario: A task without a page
- **WHEN** ToDo holds the node `call the bank` without a link
- **THEN** its row shows neither a date nor a page

#### Scenario: Children and notes
- **WHEN** a task of ToDo has two child nodes, and an item in Others has notes below it in its page
- **THEN** their rows show the task's text alone, without the children or the notes

#### Scenario: A long text
- **WHEN** the text of a task is too long for its row
- **THEN** it is shown on one line, cut with an ellipsis, and in full while the pointer rests on it

#### Scenario: Dragging
- **WHEN** a task is dragged over a cut task
- **THEN** its whole text does not appear over the list

#### Scenario: Room again
- **WHEN** the window is made wide enough for the text of a cut task
- **THEN** the whole text is shown, and nothing appears while the pointer rests on it

#### Scenario: A text of several lines
- **WHEN** the node of a task in ToDo has a line break in its text
- **THEN** its row shows both lines as one, with a space between them

#### Scenario: A long page name
- **WHEN** the page of a task has a name too long for the room at the right end of its row
- **THEN** the name is shown on one line, cut with an ellipsis, and in full while the pointer rests on it

## ADDED Requirements

### Requirement: Lines between tasks
A thin horizontal line SHALL separate each two adjacent tasks of a section. There SHALL be no line between a heading and a task.

#### Scenario: A section of three tasks
- **WHEN** ToDo has three tasks
- **THEN** there is a line between the first and the second and between the second and the third, and none above the first or below the third

### Requirement: Room beside the scroll bar
While the list shows a scroll bar, the bar SHALL NOT cover the list or its right margin: the margin between the rows and the bar SHALL be as wide as the one at the left. Without a scroll bar the list SHALL use the whole width.

#### Scenario: A long list
- **WHEN** the tasks do not fit in the window
- **THEN** the headings and rows end as far left of the scroll bar as they begin from the left edge

#### Scenario: Folded until it fits
- **WHEN** sections are folded until the list fits in the window
- **THEN** the scroll bar is gone and the right margin is as wide as the left

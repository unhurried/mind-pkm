# Spec Delta

## MODIFIED Requirements

### Requirement: Undo
Every change to the map, including changes made by PKM commands, SHALL be undoable with Ctrl+Z and redoable with Ctrl+Y (or Ctrl+Shift+Z), at least 100 steps back, and Undo and Redo SHALL select the nodes that were selected at that point.

#### Scenario: Undo and Redo
- **WHEN** a selected node is deleted, another node is selected, and Ctrl+Z and then Ctrl+Y are pressed
- **THEN** the node is back and selected after Ctrl+Z, and gone again after Ctrl+Y

## ADDED Requirements

### Requirement: Undo and files
Changes to files in the document directory SHALL NOT be undone, except those made to tasks in the Tasks view (see task-view, Undoing changes to tasks). Renaming a page or directory with Edit (F2) SHALL therefore end the undo history, so that Undo and Redo never bring back a map naming the files as they were.

#### Scenario: Undo after renaming a page
- **WHEN** a page node is renamed with F2 and Ctrl+Z is pressed
- **THEN** the node, its link and the ToDo items keep the new name, matching the renamed files

#### Scenario: Undoing a task on the map
- **WHEN** a task is completed in the Tasks view, the map is shown and Ctrl+Z is pressed
- **THEN** the task is back on the map and in its page

# Spec Delta

## ADDED Requirements

### Requirement: Refresh after a change to a page's tasks
When the Tasks view has changed a page (see task-view) while a refresh is under way, the result of that refresh SHALL be dropped and the pages read again, so that no task changed meanwhile is deleted, restored or listed with its old text.

#### Scenario: Edited during a refresh
- **WHEN** a refresh is reading the pages and `step A (P)` in ToDo is changed to `step B`
- **THEN** once the refresh is done, ToDo holds `step B (P)` and not `step A (P)`

## MODIFIED Requirements

### Requirement: Add to ToDo (F8)
Add to ToDo SHALL copy the selected nodes, which must all be children of page nodes, to the top of `root > ToDo` in selection order as `<item> (<page>)` linking the page, keep the selection, and show `added to ToDo: <number>` in the status bar. It SHALL report `ToDo node is missing.` or the nodes that are not items of a page and copy nothing.

#### Scenario: Two items
- **WHEN** items `a` and `b` of page `P` are selected and F8 is pressed
- **THEN** ToDo starts with `a (P)` and `b (P)`, both linking `P.md`

#### Scenario: Going on from the map
- **WHEN** item `a` of page `P` is selected on the map and F8 is pressed
- **THEN** the status bar shows `added to ToDo: 1` and the node `a` below `P` is still selected

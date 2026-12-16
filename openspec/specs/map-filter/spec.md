# map-filter Specification

## Purpose
Showing only part of the mind map by a condition (F5), so that archived material stays out of the way and the task list or due items can be viewed on their own.

## Requirements

### Requirement: Filter commands
F5 or Ctrl+Shift+F SHALL ask for a filter command and apply it: `a` shows all nodes; `t` shows `root > ToDo` with its ancestors and descendants; `d` shows the nodes whose text starts with a `yy/MM/dd` date on or before today, with their ancestors and descendants; any other text shows the nodes containing it, case-insensitively, with their ancestors and descendants. The status bar SHALL show the active filter; cancelling the dialog SHALL keep it.

#### Scenario: Keyword filter
- **WHEN** the filter command `stuff` is entered
- **THEN** a node `old stuff` under `Project > Archive` is shown together with `Project` and `Archive`, and unrelated nodes are hidden

#### Scenario: Due items
- **WHEN** the command `d` is entered on 2024-05-10
- **THEN** `24/05/01 old task` is shown and `24/06/01 later` is hidden

#### Scenario: Cancelled
- **WHEN** the filter dialog is cancelled
- **THEN** the previous filter stays in effect

### Requirement: Archive filter
The empty filter command SHALL hide every node named `archive` (case-insensitive) and everything under it, as well as `root > ToDo` and everything under it (shown in the Tasks view, see task-view), and show all other nodes. A map SHALL open with this filter active.

#### Scenario: Empty command
- **WHEN** the filter dialog is confirmed with an empty command
- **THEN** `Project > Archive` and its subtree are hidden and everything else but `root > ToDo` is shown

#### Scenario: Opening a map
- **WHEN** a map with an `archive` node is opened
- **THEN** the archive node and its subtree are hidden

#### Scenario: ToDo on the map
- **WHEN** a map with a ToDo node is opened and the filter command `a` is entered
- **THEN** `root > ToDo` is hidden at first and shown after the command

#### Scenario: A node named ToDo elsewhere
- **WHEN** a map with the node `root > Project > ToDo` is opened
- **THEN** that node is shown

### Requirement: Filter stays current
The filter SHALL be applied to the map as it changes: nodes created, edited or deleted after the filter was set SHALL be shown or hidden by the same condition. The root SHALL always be shown, and a shown node whose parent is hidden SHALL be shown under its nearest shown ancestor.

#### Scenario: New node under an archive
- **WHEN** a node is added under `archive` while the archive-hiding filter is active
- **THEN** the new node is hidden

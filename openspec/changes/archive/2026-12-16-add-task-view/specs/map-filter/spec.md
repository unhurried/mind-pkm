# Spec Delta

## MODIFIED Requirements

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

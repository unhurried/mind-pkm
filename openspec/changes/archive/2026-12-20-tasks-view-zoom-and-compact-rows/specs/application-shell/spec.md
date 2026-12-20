## MODIFIED Requirements

### Requirement: View kept
The settings SHALL also hold whether the map or the Tasks view was last shown and the Tasks view's zoom, and the next start SHALL show the same. A list chosen in an earlier version SHALL be ignored.

#### Scenario: Tasks view kept
- **WHEN** the application is closed with the Tasks view shown and started again
- **THEN** the map opens in the Tasks view

#### Scenario: Tasks zoom kept
- **WHEN** the Tasks view is zoomed to 150% and the application is closed and started again
- **THEN** the Tasks view is shown at 150%

#### Scenario: Setting of an earlier version
- **WHEN** the settings still hold the list `task_list=all` and the application is started
- **THEN** it starts normally, and the Tasks view shows its one list

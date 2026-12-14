# Spec Delta

## MODIFIED Requirements

### Requirement: Due Today and Past Due
The refresh SHALL fill `root > ToDo > Due Today` and `root > ToDo > Past Due` (created when missing) with the Next Steps items whose leading date is today, respectively before today, taken from all items (not only the first three) of the pages linked by page nodes, as `<item> (<page>)` nodes linking the page, past-due items ordered by date, newest first. Items already among ToDo's direct children SHALL be left out, and a collection whose content already matches SHALL be left untouched.

#### Scenario: Yesterday's task
- **WHEN** page `Task` lists `24/05/09 pay the bill` and today is 2024-05-10
- **THEN** Past Due holds `24/05/09 pay the bill (Task)` linking `Task.md`

#### Scenario: Already in ToDo
- **WHEN** `24/05/09 pay the bill (Task)` is already a direct child of ToDo
- **THEN** Past Due does not list it again

#### Scenario: Newest past-due date first
- **WHEN** pages list `24/05/03 call back` and `24/05/09 pay the bill` and today is 2024-05-10
- **THEN** Past Due holds the `24/05/09` item above the `24/05/03` item

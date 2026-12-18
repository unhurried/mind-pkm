# Spec Delta

## MODIFIED Requirements

### Requirement: Next Steps sync
A page's Next Steps items SHALL be the lines below its line `### Next Steps`, up to the next line starting with `#`, that start with `* ` or `- ` followed by at least two characters, taken without that marker (`* x` is no item). For every page node, the refresh SHALL make the first children of the node the page's items, all of them, in the page's order. Children that link a file, a directory or another node SHALL be kept and stay after the items; the other children SHALL be deleted. A page without the heading SHALL get no item children; a page node whose children already match SHALL be left untouched.

#### Scenario: More than three items
- **WHEN** a page's Next Steps lists `* One`, `- Two`, `* x`, `* Three`, `* Four`
- **THEN** the page node's children are `One`, `Two`, `Three`, `Four`

#### Scenario: A page below a page node
- **WHEN** the node of page `Child`, which links `Child.md`, is a child of the node of page `P`, and `P` lists the items `a` and `b`
- **THEN** after the refresh the children of `P` are `a`, `b` and `Child`, and the node of `Child` is still the same node

#### Scenario: A node that is no copy
- **WHEN** a child of a page node links nothing and its text is no item of the page
- **THEN** the refresh deletes it

### Requirement: Nodes put under a page node
Adding, pasting or dropping nodes under a page node SHALL show a warning in the status bar that the refresh replaces the children of a page node that link nothing with its Next Steps.

#### Scenario: A node added under a page node
- **WHEN** Tab is pressed on a page node
- **THEN** the status bar warns that the page node's children that link nothing are replaced by its Next Steps on the next refresh

### Requirement: Stale ToDo items
The refresh SHALL delete the direct children of `root > ToDo` that link a page file `<docDir>/<page>.md` and whose text is no longer `<item> (<page>)` for any of that page's Next Steps items, or whose page cannot be read. ToDo children linking nothing or linking files outside the document directory, and nodes deeper under ToDo, SHALL be left alone.

#### Scenario: Task removed from its page
- **WHEN** ToDo holds `Gone step (Task)` linking `Task.md` and `Task.md` no longer lists `Gone step`
- **THEN** the refresh deletes that ToDo item, even when it is checked

### Requirement: Due Today and Past Due
The refresh SHALL fill `root > ToDo > Due Today` and `root > ToDo > Past Due` (created when missing) with the Next Steps items whose leading date is today, respectively before today, taken from the pages linked by page nodes, as `<item> (<page>)` nodes linking the page, past-due items ordered by date, newest first. Items already among ToDo's direct children SHALL be left out, and a collection whose content already matches SHALL be left untouched.

#### Scenario: Yesterday's task
- **WHEN** page `Task` lists `24/05/09 pay the bill` and today is 2024-05-10
- **THEN** Past Due holds `24/05/09 pay the bill (Task)` linking `Task.md`

#### Scenario: Already in ToDo
- **WHEN** `24/05/09 pay the bill (Task)` is already a direct child of ToDo
- **THEN** Past Due does not list it again

#### Scenario: Newest past-due date first
- **WHEN** pages list `24/05/03 call back` and `24/05/09 pay the bill` and today is 2024-05-10
- **THEN** Past Due holds the `24/05/09` item above the `24/05/03` item

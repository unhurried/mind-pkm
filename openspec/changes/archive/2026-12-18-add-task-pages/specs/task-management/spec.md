# Spec Delta

## MODIFIED Requirements

### Requirement: Stale ToDo items
The refresh SHALL delete the direct children of `root > ToDo` that link a page file `<docDir>/<page>.md` and whose text is no longer `<item> (<page>)` for any of that page's Next Steps items, or whose page cannot be read. A child that links a task page and is named like it, children linking nothing or files outside the document directory, and nodes deeper under ToDo SHALL be left alone.

#### Scenario: Task removed from its page
- **WHEN** ToDo holds `Gone step (Task)` linking `Task.md` and `Task.md` no longer lists `Gone step`
- **THEN** the refresh deletes that ToDo item, even when it is checked

#### Scenario: A task page in ToDo
- **WHEN** ToDo holds `T` linking the task page `T.md`
- **THEN** the refresh keeps it

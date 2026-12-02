## MODIFIED Requirements

### Requirement: Edit (F2) renames pages and directories
Edit on a page or directory node SHALL ask for a new name and rename the page file and its assets directory (if any), or the directory, together with the node text and link. For a page it SHALL also update links to the page and its assets and standalone mentions of their filenames, preserving references to other files and update the ToDo items copied from the page - the direct children of `root > ToDo` and the items of `ToDo > Due Today` and `ToDo > Past Due` - to name and link the renamed page.

#### Scenario: Renaming a page
- **WHEN** page node `C++ Memo` (with `C++ Memo.assets/`) is renamed to `Rust Memo`
- **THEN** the files become `Rust Memo.md` and `Rust Memo.assets/`, `[assets](C++ Memo.assets)` in the page becomes `[assets](Rust Memo.assets)`, and the ToDo item `step (C++ Memo)` becomes `step (Rust Memo)` linking the new file

#### Scenario: Other filenames contain the old name
- **WHEN** `Note.md` contains a self-link and links to `OtherNote.md` and `OtherNote.assets/photo.png`, and the page is renamed to `Memo`
- **THEN** the self-link points to `Memo.md` and the other links keep their original destinations

#### Scenario: Renaming a page with a past-due step
- **WHEN** Past Due holds `24/05/09 pay the bill (Task)` linking `Task.md` and page node `Task` is renamed to `Chores`
- **THEN** Past Due holds `24/05/09 pay the bill (Chores)` linking `Chores.md`, without waiting for the next refresh

### Requirement: Edit (F2) refuses unsafe renames
Edit SHALL refuse an invalid page or directory name, a target page, assets directory or directory that already exists, and a multi-selection (`select a single node to edit.`), changing nothing. A failed page rename SHALL leave the page content, page and assets names, and map links as they were.

#### Scenario: Page is read-only
- **WHEN** the page file is read-only and the containing directory permits renames
- **THEN** the operation reports an error and the page, assets and map keep their original names and contents

#### Scenario: Target exists
- **WHEN** a page is renamed to the name of another existing page
- **THEN** `new page file already exists.` is shown and nothing changes

#### Scenario: Invalid name
- **WHEN** a page is renamed to `..`
- **THEN** `new name includes invalid characters` is shown and nothing changes

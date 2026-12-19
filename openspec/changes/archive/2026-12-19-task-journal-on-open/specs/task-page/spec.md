## MODIFIED Requirements

### Requirement: New Task Page
New Task Page in the PKM menu SHALL do what New Page does, with the front matter `status: open` followed by a task page template: a `## Journal` chapter with the chapter `### yy/MM/dd` for today (substituted like `${today}`), and no `## Contents` chapter. The tasks view's New Task Page and Convert to Task Page SHALL make their pages from the same template; the notes of a converted item SHALL be put in front of the Journal chapter.

#### Scenario: New task page
- **WHEN** node `Fresh` is selected and New Task Page is run on 2024-05-10
- **THEN** `Fresh.md` starts with the front matter, followed by `## Journal` and `### 24/05/10` and no `## Contents`, `Fresh.assets/` exists and the node links the page

#### Scenario: Converting an item with notes
- **WHEN** a Next Steps item with a note is converted to a task page
- **THEN** the note is a list item between the front matter and `## Journal`

## ADDED Requirements

### Requirement: Today's chapter in an opened task page
Opening a task page in the page editor, when no window has it open yet, SHALL add the chapter `### yy/MM/dd` for today, with an empty list item, as the first chapter of its `## Journal` chapter (newest first), unless one for today exists, and write the page when that changed it. A page without a `## Journal` chapter SHALL get it at its end; a page that is no task page SHALL be left alone.

#### Scenario: Opening on a new day
- **WHEN** a task page has `## Journal` with the chapter `### 26/12/17` with text, and it is opened on 2026-12-20
- **THEN** the page has `### 26/12/20` with an empty list item first, then `### 26/12/17` with its text

#### Scenario: Opening twice on a day
- **WHEN** a task page is opened, closed unchanged and opened again on the same day
- **THEN** the second opening leaves the page as the first made it

#### Scenario: Today's chapter is there
- **WHEN** a task page has a `### 26/12/20` chapter and it is opened on 2026-12-20
- **THEN** no second chapter for today is added

#### Scenario: A page without a Journal chapter
- **WHEN** a task page ends with its Contents chapter and it is opened on 2026-12-20
- **THEN** the page ends with `## Journal`, `### 26/12/20` and an empty list item

#### Scenario: An ordinary page
- **WHEN** a page without `status` in its front matter is opened
- **THEN** the page file is not changed

### Requirement: Empty past chapters of an opened task page
Opening a task page SHALL delete the date chapters of its Journal that are before today and empty, that is, whose lines are only blank or list markers without text. Chapters of today or later, chapters with any text, and everything else in the page SHALL stay.

#### Scenario: Empty days
- **WHEN** a task page has the chapters `### 26/12/18` and `### 26/12/19`, each with only `* `, and `### 26/12/17` with text, and it is opened on 2026-12-20
- **THEN** `### 26/12/18` and `### 26/12/19` are gone and `### 26/12/17` stays

#### Scenario: Today and later
- **WHEN** an empty `### 26/12/20` and an empty `### 26/12/25` chapter exist and the page is opened on 2026-12-20
- **THEN** both stay

### Requirement: Opening keeps the page's bytes
The tidying of an opened task page SHALL keep the byte-order mark (or its absence) and the line endings of the page, adding lines with the page's line ending, and SHALL change nothing outside the chapters it adds or deletes. A page that cannot be written SHALL still open.

#### Scenario: Line endings
- **WHEN** a task page with CRLF line endings and a byte-order mark gets today's chapter
- **THEN** the lines added end with CRLF and the byte-order mark stays

#### Scenario: A read-only page
- **WHEN** a task page is read-only and has no chapter for today
- **THEN** the page opens and the file is unchanged

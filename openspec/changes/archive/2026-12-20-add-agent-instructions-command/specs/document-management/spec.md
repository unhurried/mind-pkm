# Spec Delta

## ADDED Requirements

### Requirement: Add / Update CLAUDE.md
The PKM menu SHALL offer Add / Update CLAUDE.md (without a shortcut), in the map and in the Tasks view, which writes the standard `CLAUDE.md` of the application to the file `CLAUDE.md` directly in the document directory. It SHALL report the document directory's errors like other PKM commands and, when the file is written, tell so in the status bar.

#### Scenario: No CLAUDE.md yet
- **WHEN** the document directory has no `CLAUDE.md` and Add / Update CLAUDE.md is run
- **THEN** `<docDir>/CLAUDE.md` is created with the standard text, without a question, and the status bar says it was added

#### Scenario: Document directory is missing
- **WHEN** docDirPath names a directory that does not exist and Add / Update CLAUDE.md is run
- **THEN** the message `document directory is missing.` is shown and nothing is written

#### Scenario: In the Tasks view
- **WHEN** the Tasks view is shown and PKM > Add / Update CLAUDE.md is chosen
- **THEN** the command runs as in the map

### Requirement: Replacing an existing CLAUDE.md
When `CLAUDE.md` already exists in the document directory, Add / Update CLAUDE.md SHALL ask whether to replace it, saying that changes made to it will be lost. Yes SHALL replace the file with the standard text; No or Esc SHALL leave it untouched. If the name is taken by a directory, the command SHALL show an error and change nothing.

#### Scenario: Replacing
- **WHEN** `CLAUDE.md` holds other text and Add / Update CLAUDE.md is run and Yes is chosen
- **THEN** the file holds exactly the standard text and the status bar says it was updated

#### Scenario: Declining
- **WHEN** `CLAUDE.md` holds other text and Add / Update CLAUDE.md is run and No is chosen
- **THEN** the file is unchanged

#### Scenario: Up to date
- **WHEN** `CLAUDE.md` already holds exactly the standard text
- **THEN** the command writes nothing and says that it is up to date, without a question

#### Scenario: A directory named CLAUDE.md
- **WHEN** `<docDir>/CLAUDE.md` is a directory
- **THEN** an error message is shown and the directory is unchanged

### Requirement: Content of the standard CLAUDE.md
The standard `CLAUDE.md` SHALL be UTF-8 without a byte-order mark and with LF line endings, and SHALL give an agent what it needs to work on a document directory: the layout (pages, `.assets` directories, directories, the generated search index), the page format, how the map links pages, directories and tasks, and the rules for editing them without breaking the map, the pages' bytes or the links. It SHALL hold nothing specific to one user or machine, such as a name, a path or a language.

#### Scenario: Written form
- **WHEN** Add / Update CLAUDE.md has written the file
- **THEN** the file's bytes are the standard text, do not start with a byte-order mark and contain no carriage return

#### Scenario: Nothing personal
- **WHEN** the standard text is searched for absolute paths and drive letters
- **THEN** it holds none

### Requirement: Add / Update CLAUDE.md stays in the document directory
Add / Update CLAUDE.md SHALL touch nothing but the file `CLAUDE.md` directly in the document directory, whatever the map holds. It SHALL never write through a link or shortcut named `CLAUDE.md` to a file outside the document directory.

#### Scenario: A link named CLAUDE.md
- **WHEN** `<docDir>/CLAUDE.md` is a symbolic link to a file outside the document directory and the replacement is confirmed
- **THEN** the link is replaced by a file with the standard text and the file it pointed to is unchanged

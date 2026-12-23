# Spec Delta

## MODIFIED Requirements

### Requirement: Add / Update CLAUDE.md
The PKM menu SHALL offer Add / Update CLAUDE.md (without a shortcut), in the map and in the Tasks view, which writes the application's standard files for AI agents to the document directory: `CLAUDE.md` directly in it, and the skill of `agent-skill`. It SHALL report the document directory's errors like other PKM commands and, when files are written, tell so in the status bar.

#### Scenario: No CLAUDE.md yet
- **WHEN** the document directory has neither `CLAUDE.md` nor the skill and Add / Update CLAUDE.md is run
- **THEN** all files are created with the standard text, without a question, and the status bar says what was added

#### Scenario: Document directory is missing
- **WHEN** docDirPath names a directory that does not exist and Add / Update CLAUDE.md is run
- **THEN** the message `document directory is missing.` is shown and nothing is written

#### Scenario: In the Tasks view
- **WHEN** the Tasks view is shown and PKM > Add / Update CLAUDE.md is chosen
- **THEN** the command runs as in the map

#### Scenario: Only the skill is missing
- **WHEN** `CLAUDE.md` holds the standard text, the skill is missing and Add / Update CLAUDE.md is run
- **THEN** the skill is written without a question

### Requirement: Replacing an existing CLAUDE.md
When a file to be written exists with other content, Add / Update CLAUDE.md SHALL ask whether to replace it, naming what is replaced (`CLAUDE.md`, the skill or both) and saying that changes made to it will be lost. Yes SHALL write all files that differ or are missing; No or Esc SHALL write nothing. If the place of a file is taken by a directory, the command SHALL show an error and change nothing.

#### Scenario: Replacing
- **WHEN** `CLAUDE.md` holds other text and Add / Update CLAUDE.md is run and Yes is chosen
- **THEN** the file holds exactly the standard text and the status bar says it was updated

#### Scenario: Declining
- **WHEN** `CLAUDE.md` holds other text and Add / Update CLAUDE.md is run and No is chosen
- **THEN** the file is unchanged and a missing skill is not written

#### Scenario: Up to date
- **WHEN** all files already hold exactly the standard text
- **THEN** the command writes nothing and says that they are up to date, without a question

#### Scenario: A directory named CLAUDE.md
- **WHEN** `<docDir>/CLAUDE.md` is a directory
- **THEN** an error message is shown and the directory is unchanged

### Requirement: Add / Update CLAUDE.md stays in the document directory
Add / Update CLAUDE.md SHALL touch nothing but its own files, `CLAUDE.md` and those of `.claude/skills/mind-pkm/`, whatever the map holds. It SHALL never write through a link or shortcut to a file outside the document directory: a link in place of a file is replaced, and a link in place of a directory on the way is an error that changes nothing.

#### Scenario: A link named CLAUDE.md
- **WHEN** `<docDir>/CLAUDE.md` is a symbolic link to a file outside the document directory and the replacement is confirmed
- **THEN** the link is replaced by a file with the standard text and the file it pointed to is unchanged

#### Scenario: A linked .claude directory
- **WHEN** `<docDir>/.claude` is a symbolic link to a directory elsewhere and Add / Update CLAUDE.md is run
- **THEN** an error message is shown and nothing is written, neither there nor in the document directory

### Requirement: Find Unlinked
Find Unlinked SHALL rebuild `root > unlinked` (created on the right when missing) with three category nodes - `page`, `directory`, `asset` - listing the `.md` files and directories directly in the document directory that no node links, and the `.assets` directories whose page no longer exists, each entry linking its file. Directories whose name starts with a dot (the search index, `.claude`) SHALL never be listed, and links held by the previous `unlinked` subtree SHALL not count as links.

#### Scenario: Running twice
- **WHEN** Find Unlinked is run twice in a row
- **THEN** the second run lists the same entries as the first

## REMOVED Requirements

### Requirement: Commands in the standard CLAUDE.md
**Reason**: The commands are in the skill.
**Migration**: The skill `mind-pkm`.

## ADDED Requirements

### Requirement: Skill in the standard CLAUDE.md
The standard `CLAUDE.md` SHALL point an agent to the script of the skill `mind-pkm` for searching, listing tasks and adding a ToDo item, so that agents that do not load skills find it too.

#### Scenario: An agent looks for a note
- **WHEN** an agent reads the standard `CLAUDE.md`
- **THEN** it finds the command that searches the documents

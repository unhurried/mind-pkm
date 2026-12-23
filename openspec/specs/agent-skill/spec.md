# agent-skill Specification

## Purpose
The skill `mind-pkm` that Add / Update CLAUDE.md writes to the document directory: a script with which AI agents search the documents, list the tasks and add one to ToDo, wherever the directory is.

## Requirements

### Requirement: Skill in the document directory
The skill `mind-pkm` SHALL consist of `.claude/skills/mind-pkm/SKILL.md`, which tells an agent when and how to use it, and `.claude/skills/mind-pkm/scripts/mind_pkm.py`, which runs with Python 3.9 or later without any package. Neither SHALL hold anything specific to one user or machine.

#### Scenario: Copy of the directory on another machine
- **WHEN** the document directory is copied to a machine without Mind PKM, with the map in it or next to it
- **THEN** the script works there without naming the map or the directory

### Requirement: Output of the script
The script SHALL print its result as one JSON value in UTF-8 on standard output. An error SHALL be printed on standard error with exit code 1, wrong arguments with exit code 2.

#### Scenario: Wrong option
- **WHEN** the script is run with `tasks --nope`
- **THEN** the exit code is 2 and standard output is empty

### Requirement: Map of the script
The script SHALL use the map given with `--map`, else the one map in the document directory or next to it whose `docDirPath` names the directory, or names a path that does not exist on this machine. When several fit, it SHALL stop with an error naming them. Links to files below the path the map names SHALL be taken as links to the files of this directory.

#### Scenario: Map written on Windows
- **WHEN** the map names `C:\Notes`, links `file:/C:/Notes/Plan.md` and is in the document directory on Linux
- **THEN** the node stands for the page `Plan` of this directory

### Requirement: Search of the script
`search <keywords>` SHALL list the files whose text or name holds every keyword, ignoring case and full or half width, those named so first, then the newest, with path, modification time and up to three matching lines. `--scope pages|attachments|all` (pages by default) and `--limit <n>` (20 by default) SHALL narrow them. Text SHALL be read from Markdown, text, CSV and current-format Office files; other files SHALL be found by name. Dot-directories and links SHALL be left out.

#### Scenario: Two keywords
- **WHEN** `search` is run with two keywords, one page holds both, one page is named with both and one holds only one
- **THEN** the page named with both comes first, the page holding both second, and the third is left out

### Requirement: Tasks of the script
`tasks` SHALL list the sections of the Tasks view as the application would show them now, each task with its text, due date and page, and the status and parent of a task page, and write nothing. `--done` SHALL add the finished task pages.

#### Scenario: Same lists
- **WHEN** the script and the application list the tasks of the same documents on the same day
- **THEN** both give the same sections with the same tasks in the same order

### Requirement: Adding a task with the script
`add-todo <text>` SHALL add a task at the top of `root > ToDo`. With `--page <name>` the task SHALL be a ToDo item of that page, linking it, no longer be listed under Due Today or Past Due, and be the first item of the page's Next Steps unless it is there already. Every other byte of the map and the page SHALL stay as it is.

#### Scenario: Task of a page
- **WHEN** `add-todo "26/12/25 call" --page Plan` is run
- **THEN** `Plan.md` has `26/12/25 call` as the first item of its Next Steps and the first child of `root > ToDo` is `26/12/25 call (Plan)`, linking `Plan.md`

#### Scenario: Map open in the application
- **WHEN** the map is open in the application without unsaved edits and the script adds a task
- **THEN** the application shows the task once it notices the changed file

### Requirement: Adding a task safely
`add-todo` SHALL change nothing when the map has no ToDo node or is not complete, the page does not exist or has no Next Steps heading, the text is not one line, or ToDo has the task already. It SHALL NOT overwrite a map file changed since it was read.

#### Scenario: Missing page
- **WHEN** `add-todo call --page Missing` is run and there is no such page
- **THEN** the exit code is 1 and the map file is unchanged

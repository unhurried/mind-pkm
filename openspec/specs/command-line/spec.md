# command-line Specification

## Purpose
Commands of the application that run without a window and print JSON, so that AI agents and scripts can search the documents, list the tasks and add one to ToDo.

## Requirements

### Requirement: Commands without a window
Started with `search`, `tasks`, `add-todo`, `help` or `--version` as its first argument, the application SHALL run that command without opening a window and end. Results SHALL be printed as one JSON value in UTF-8 on standard output. An error SHALL be printed on standard error with exit code 1, wrong arguments with exit code 2. Any other first argument SHALL be opened as a file.

#### Scenario: Wrong option
- **WHEN** `mind-pkm tasks --nope` is run
- **THEN** the exit code is 2, standard error tells the option and how to use the command, and standard output is empty

### Requirement: Map and document directory of a command
A command SHALL use the map given with `--map`, else the map last opened in the application, and the document directory given with `--dir`, else the one the map names.

#### Scenario: Copy of the directory on another machine
- **WHEN** the map's `docDirPath` names a directory that does not exist and `--dir` names the copy
- **THEN** the command works on the copy

### Requirement: Search command
`mind-pkm search <keywords>` SHALL update the search index and print the matching files as the search panel finds them: file, path relative to the document directory, modification time and snippet. `--scope pages|attachments|all` (pages by default), `--sort modified|relevance` (modified by default) and `--limit <n>` (20 by default) SHALL narrow and order them.

#### Scenario: Japanese keyword
- **WHEN** a page contains `読んだ` and `mind-pkm search 読む` is run
- **THEN** the page is in the result

### Requirement: Tasks command
`mind-pkm tasks` SHALL print the sections of the Tasks view (ToDo, Due Today, Past Due, Others) with each task's text, due date and page, and a task page's status, reading the pages as they are now and writing nothing. `--done` SHALL add the finished task pages.

#### Scenario: Item due today
- **WHEN** a page's Next Steps hold an item dated today and `mind-pkm tasks` is run
- **THEN** the item is in the section Due Today with its page, and the map file is unchanged

### Requirement: Add ToDo command
`mind-pkm add-todo <text>` SHALL add a task at the top of `root > ToDo` in the map file. With `--page <name>` it SHALL also be an item at the top of that page's Next Steps, unless it is there already, and the ToDo item SHALL link the page. Everything else in the map and the page SHALL stay as it is. A map without a ToDo node, or a missing page, SHALL be an error that changes nothing.

#### Scenario: Task of a page
- **WHEN** `mind-pkm add-todo "26/12/25 call" --page Plan` is run
- **THEN** `Plan.md` has `26/12/25 call` as the first item of its Next Steps and the first child of `root > ToDo` is `26/12/25 call (Plan)`, linking `Plan.md`

#### Scenario: Map open in the application
- **WHEN** the map is open in the application without unsaved edits and `mind-pkm add-todo` adds a task to it
- **THEN** the application shows the task once it notices the changed file

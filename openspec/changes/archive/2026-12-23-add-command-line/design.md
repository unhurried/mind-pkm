# Design

## Context

Search, tasks and the map are UI-free modules already. The application is one Windows executable of the GUI subsystem.

## Goals / Non-Goals

**Goals:** give agents and scripts what the application knows and they can't easily work out.

**Non-Goals:** an MCP server (agents with a shell can run commands; one can wrap these later), completing or editing tasks, renaming pages, a separate console executable.

## Decisions

- **Subcommands of the same executable**, chosen by the first argument; anything else is a file to open, as before. A GUI-subsystem program writes to a redirected or piped output like any other, which is how agents and scripts run it. Without one it attaches to the terminal it was started from.
- **JSON only**, one value on standard output; errors are plain text on standard error with exit code 1 (2 for wrong arguments).
- **Which map:** `--map`, else the map the application opened last. `--dir` names the document directory in place of the map's `docDirPath`, for a copy of the directory on another machine, where the path in the map does not exist. `search` needs only the directory.
- **Search** updates the index first, as the search panel does. It uses the application's index in the settings folder.
- **Tasks** are the sections of the Tasks view, computed in memory: the refresh is applied to the map read, and nothing is written.
- **add-todo** puts a task at the top of `root > ToDo`, as New Task does; with `--page` it puts the item at the top of the page's Next Steps too, since a ToDo item missing there is dropped by the next refresh. The page is written first, as in the Tasks view. The map is read, changed and written at once, unless its file changed in between. The running application notices the change (application-shell).

## Risks / Trade-offs

- PowerShell and cmd don't wait for a GUI program whose output isn't captured. The README says to pipe it.

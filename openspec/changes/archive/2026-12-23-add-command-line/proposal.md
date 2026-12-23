# Proposal

## Why

AI agents working on a document directory can only grep the pages. They cannot use the full-text index (Japanese morphological matching, text of PDF and Office files), have to rebuild the task lists from the map's XML and the pages themselves, and add a ToDo item by editing the `.mm` file by hand, which takes many steps and is easy to get wrong.

## What Changes

- `mind-pkm search`, `mind-pkm tasks` and `mind-pkm add-todo` run without a window and print JSON.
- `CLAUDE.md` (PKM → Add / Update CLAUDE.md) tells agents about the commands, and no longer asks them to have the user reopen a changed map.

## Capabilities

### New Capabilities

- `command-line`: searching, listing tasks and adding a ToDo item without a window.

### Modified Capabilities

- `document-management`: the standard `CLAUDE.md` mentions the commands.

## Impact

- `src/cli.rs`, `src/main.rs`, `assets/agent-instructions.md`, README. No new dependency, no change to file formats, to the release files or to starting the application with a file.

# Proposal

## Why

The commands for AI agents (`search`, `tasks`, `add-todo`) are part of the Windows executable. Agents mostly work where that can't run - a Linux container with a copy of the document directory - and there the map and the directory have to be named, since the map holds the path of another machine. An agent also has to be told that the commands exist.

A skill in the document directory goes wherever the directory goes, is found by Claude Code by itself, and knows its directory by where it is.

## What Changes

- Add / Update CLAUDE.md also writes the skill `mind-pkm` to `.claude/skills/mind-pkm/`: `SKILL.md` and a Python script with `search`, `tasks` and `add-todo`.
- The commands of the executable are removed. They were released only in 0.51.0, on the day of this change; the user decided to release the removal as a minor version.
- Find Unlinked no longer lists directories starting with a dot, as search already leaves them out: the application makes one of them now.

## Capabilities

### New Capabilities

- `agent-skill`: the skill and its script.

### Modified Capabilities

- `command-line`: removed.
- `document-management`: Add / Update CLAUDE.md writes several files; Find Unlinked.

## Impact

- `assets/agent-skill/`, `assets/agent-instructions.md`, `src/pkm/commands.rs`, `src/app/command.rs`, `dialog.rs`; `src/cli.rs` and `tests/command_line.rs` go, `tests/agent_skill.rs` comes. README and the compatibility guide.

# Proposal

## Why

AI agents (Claude Code and similar) can already work on a Mind PKM document directory, but they have to be told how it is laid out and which edits would break the link between the map and the files. Today that knowledge lives in a hand-written `CLAUDE.md` / `AGENTS.md` that each user writes for their own environment. Mind PKM should ship a general-purpose one and put it into the document directory on request.

## What Changes

- Mind PKM contains a standard `CLAUDE.md` text: the layout of the document directory, the page format, how the map links to pages, directories and tasks, and the rules for editing without breaking them. It is general: nothing about one person's machine, language, repository or notes.
- The PKM menu gets **Add / Update CLAUDE.md** (no shortcut). It writes that text to `CLAUDE.md` directly in the document directory.
- When `CLAUDE.md` already exists, the command asks before replacing it; No leaves it alone.
- The command works in the map and in the Tasks view, as it only needs the document directory.

## Capabilities

### New Capabilities

### Modified Capabilities
- `document-management`: a new requirement for the command and one for the content and form of the file it writes.

## Impact

- `assets/` gets the standard text; `src/pkm/commands.rs` gets the file operation (UI-free, inside the document directory only); `src/app/command.rs`, `view.rs`, `dialog.rs` and `tasks/mod.rs` get the command, its menu entry and its confirmation.
- README (PKM command table and description) and the user-facing docs mention the command.
- No change to the `.mm` format, to pages or to the document directory layout. Replacing a `CLAUDE.md` loses edits the user made to it.

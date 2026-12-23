# Proposal

## Why

The application reads the map once and writes it whole on Save. When another application (an AI agent, a sync tool, Freeplane) changes the `.mm` file meanwhile, Save silently overwrites that change. Pages already notice such changes; the map does not.

The map is also written only on Save, so a crash loses every edit since then, while changes the Tasks view made to pages are already on disk.

## What Changes

- The application notices that the open map's file changed: when the map window gets the keyboard, periodically, and right before saving.
- Without unsaved edits the map is read again, keeping the selection, the scroll position, the filter and the folding. With unsaved edits the user chooses between the two versions. Save asks before it overwrites a changed file.
- While the map has unsaved edits, a recovery copy is kept in the settings folder. It is removed when the edits are saved or discarded. When it is still there the next time the map is opened, the user is asked whether to restore it.
- The map file itself is still written only by Save.

## Capabilities

### New Capabilities

### Modified Capabilities

- `application-shell`: requirements for a map changed by another application and for the recovery copy.

## Impact

- `src/mindmap.rs` (the version of a map file, reading a map again with the same node ids), `src/app/doc.rs`, `file.rs`, `dialog.rs`, `view.rs`, `mod.rs` and a new `src/app/recovery.rs`.
- README. No change to the `.mm` format or to pages.

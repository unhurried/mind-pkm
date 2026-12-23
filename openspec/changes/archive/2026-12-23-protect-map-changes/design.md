# Design

## Context

`Doc` holds the open map; node ids (`NodeId`) are held by the selection, the Tasks view, the search results and dialogs. The periodic Next Steps refresh changes the map without the user doing anything, and marks it as unsaved.

## Goals / Non-Goals

**Goals:** never overwrite another application's change to the map without a question; lose at most the last seconds of edits in a crash.

**Non-Goals:** merging two versions of the map; recovering unsaved edits of pages; writing the map file automatically.

## Decisions

- **What counts as changed.** `Doc` keeps the modification time, length and a hash of the content last read or written. The file is read only when time or length differ, and has changed only when the hash differs too, so that a sync tool touching the file causes no question. A missing file is no change: Save writes it again.
- **Unsaved edits.** `Doc`'s unsaved mark becomes `Saved`, `Refreshed` (only the Next Steps refresh changed the map) or `Edited`. A refresh can be made again from the pages, so a map that is only `Refreshed` is read again without a question.
- **Reading again.** A node of the file gets the `NodeId` of the open map's node with the same Freeplane ID, others get ids never used before, so everything that holds node ids stays valid. Folding stays as shown. Undo history is dropped: its steps would bring back the map without the other application's change. The pages are read right after, for the changes of the refresh that went with the old map.
- **When.** On focus and every tick (20 s), unless a dialog is open, a node's text is being edited or a node is dragged; then the next check does it. A file that cannot be read (half written) leaves the map as it is, says so in the status bar and is tried again.
- **Questions.** On focus or tick: Reload / Keep Mine, as for pages. On Save: Overwrite / Reload / Cancel; Reload ends what Save was part of (closing, opening), so that the user sees the other version first. The accepted version is the one the question was about; a later change asks again.
- **Recovery copy.** `<settings>/recovery/<hash of the map's path>.mm`, or `untitled.mm`, written from the tick through a temporary file when the map changed since the last copy (as large and as quick as a Save, and never finishing after the copy was removed). It is an ordinary `.mm` file, so it can also be opened by hand.
- **Crash or running?** The process that has a map open holds a lock on `<name>.lock`. Only the holder writes, offers and removes the copy; a second process with the same map open has no recovery copy.
- **Restoring.** A `.base` file next to the copy holds the version of the map file its edits were made on; the time of the copy says nothing about that, as it is also written while the question about a changed file is open. The question tells the time of the copy, and whether the map file is another version now. Restore makes the copy the open map with unsaved edits made on that version, so that a changed file is asked about as always; the map file stays as it is until Save. A copy equal to the map file is removed without a question. Until the question is answered no new copy is written, and ending the application keeps the copy.

Alternative for saving: write the map file itself automatically. Rejected: the user decides when the map is written, and closing without saving is a way to discard edits.

## Risks / Trade-offs

- A change between the check and the write is not noticed; the time between them is a few milliseconds.
- Undo steps are lost when the map is read again.

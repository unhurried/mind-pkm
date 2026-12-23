# Tasks

## 1. The map file's version

- [x] 1.1 In `src/mindmap.rs` add the file version (read with the map, returned by `save`) and `reloaded_as`, giving nodes with the same Freeplane ID the same `NodeId`; verify with unit tests for a touched, changed and missing file and for kept, new and gone nodes.
- [x] 1.2 Turn `Doc`'s unsaved mark into Saved / Refreshed / Edited and add `Doc::reload`; verify with the existing `doc.rs` tests and new ones for a refresh, undo and folding.

## 2. Following the file

- [x] 2.1 Check the file on focus, tick and save, with the two questions; verify with `src/app/tests.rs` tests for every scenario of the delta.

## 3. Recovery copy

- [x] 3.1 Add `src/app/recovery.rs` (lock, copy, removal, finding a left copy); verify with unit tests, including a copy held by another lock.
- [x] 3.2 Write it from the tick, remove it on save and discard, and ask on opening; verify with `src/app/tests.rs` tests for every scenario of the delta.

## 4. Documentation and delivery

- [x] 4.1 Describe both in the README and the compatibility guide.
- [x] 4.2 In the real application: add a node from outside with and without unsaved edits, save over a changed file, and kill the application and restore; verify with screenshots and the files.
- [x] 4.3 Merge the delta, run `bash tools/check.sh` and archive the change.

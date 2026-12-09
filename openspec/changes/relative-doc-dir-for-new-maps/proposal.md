# Proposal

## Why

A map stores its links relative to the `.mm` file, but File → New writes an absolute placeholder (`C:\path\to\documents`) into `config > docDirPath`. A user who edits that into another absolute path ties the whole PKM folder to one location: after the folder is moved or copied, the document directory is reported missing and no node is recognised as a page. Making the default relative lets the map and its document directory move together, and the relative form needs the test coverage it lacks today.

## What Changes

- File → New creates the `docDirPath` child as the relative path `docs` instead of `C:\path\to\documents`.
- The document directory stays a subfolder next to the map file, so a PKM folder holding `Map.mm` and `docs/` can be moved or copied as a whole and keeps working (pages, directories, assets, ToDo links, search).
- Tests pin the existing behaviour of a relative `docDirPath` (resolved against the map file, not the working directory) and of the whole folder being moved.
- The README describes the relative default and how to make an existing map portable.

No existing map is rewritten, and an absolute `docDirPath` keeps working.

## Capabilities

### New Capabilities

### Modified Capabilities
- `application-shell`: File → New creates `docDirPath` with the relative path `docs`.
- `document-management`: a relative document directory keeps a PKM folder portable (new requirement; the existing behaviour is only pinned, not changed).

## Impact

- `src/app/file.rs` (`NEW_MAP_DOC_DIR`), README (File → New and document directory lines).
- Tests in `src/pkm/mod.rs` and `src/app/tests.rs`.
- No change to the `.mm` format, the document directory layout or the Freeplane add-on's files. The original Freeplane add-on may not resolve a relative `docDirPath`, so a map created by File → New is meant for Mind PKM.

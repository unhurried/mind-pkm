# Design

## Context

`load_doc_dir` already resolves a relative `docDirPath` against the map file's folder (`MindMap::base_dir`), and page links are written relative to the map file (`paths::path_to_link`). The only absolute piece a new map carries is the placeholder written by File → New (`NEW_MAP_DOC_DIR`). The search cache is keyed by the document directory's path under the user settings folder, so a move rebuilds it and loses nothing. See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- New maps default to a relative `docDirPath` so the PKM folder is portable.
- Pin the relative-path behaviour, including a move of the whole folder, with tests.

**Non-Goals:**
- Rewriting `docDirPath` of existing maps, or converting an absolute value to a relative one automatically.
- Creating the `docs` folder when the map is first saved (see Risks).
- Compatibility with the Freeplane add-on for relative `docDirPath` values.

## Decisions

- **Default `docs`.** The value matches the folder `tools/gui.sh sample` already makes and reads naturally next to the map. Alternative: `.` (the map's own folder) - rejected because the map file, the search cache of older versions and the pages would then share one folder, and a separate `docs` folder keeps the map and the documents apart.
- **No code change to resolution.** Resolution already works; the change is the constant plus tests, which keeps the `.mm` reader/writer and the round-trip test untouched.
- **Tests at two levels.** A unit test of `load_doc_dir` (relative value, map with a path, working directory elsewhere, map without a path) and an app-level test that builds a PKM folder, copies it to a second temporary location and checks that page nodes are recognised and a command (Open / New Page) acts on the copy.

## Risks / Trade-offs

- **Unsaved new map has no folder to be relative to** → until it is saved the relative path resolves against the working directory, which for a new map is as unusable as the old placeholder (`document directory is missing.`); no regression.
- **`docs` does not exist next to a freshly saved map** → PKM commands report `document directory is missing.` until the user creates it, exactly as with the placeholder. Creating it on save is left out to avoid writing files the user did not ask for.
- **Freeplane add-on cannot read relative values** → documented in the README; users who share a map with the add-on keep an absolute path.

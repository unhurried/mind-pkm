# Proposal

## Why

A new page started with a link to its assets directory (`[assets](<name>.assets)`). Since the page view can show the assets directory in its right pane, the link at the top of a new page is no longer needed. The user-replaceable `template.md` is a feature that costs maintenance (placeholders, a legacy-directory fallback, extra paths to test) for little use, so it is removed.

## What Changes

- The built-in page template no longer starts with the assets link: a new page begins with `## Contents`.
- **BREAKING**: a `template.md` in `%APPDATA%\mind-pkm\` (or `%APPDATA%\freeplane-pkm\`) is no longer read. New Page and New Task Page always use the built-in template.
- The `${page_assets_name}` placeholder is dropped with the link; `${today}` stays in the built-in template.
- The assets directory is still created with the page. Add Assets still inserts the link into a page that has none.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `application-shell`: per-user settings no longer include `template.md`.
- `document-management`: New Page creates the page from the built-in template without the assets link.

## Impact

- `assets/template.md`, `src/pkm/commands.rs`, `src/app/settings.rs`, `src/app/command.rs`, `src/app/tasks/mod.rs` and their tests.
- `README.md` (New Page description and the task page example).

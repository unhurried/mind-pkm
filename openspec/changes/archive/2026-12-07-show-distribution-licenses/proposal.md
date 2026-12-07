# Proposal

## Why

A user downloading the standalone executable needs to receive third-party notices and instructions for obtaining the corresponding source. The current Windows release bundles the notices and executable in a ZIP.

## What Changes

- Add Help → Licenses… to the map and page editor, including the welcome screen.
- Publish the signed Windows executable directly, with a separate archive for third-party notices and corresponding source.

- Keep PDF body search for text with a document-provided ToUnicode mapping and remove the bundled glyph-name tables with unresolved redistribution terms.

## Capabilities

### Modified Capabilities

- `application-shell`: License notices and access to corresponding source for the standalone Windows build.

- `document-search`: Limit PDF extraction to document-provided Unicode mappings.

## Impact

Application menu commands, distribution notices, and GitHub Release packaging.

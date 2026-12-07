# Proposal

## Why

A user downloading the standalone executable needs to receive third-party notices and instructions for obtaining the corresponding source. The current Windows release bundles the notices and executable in a ZIP.

## What Changes

- Add Help → Licenses… to the map and page editor, including the welcome screen.
- Publish the signed Windows executable directly, with a separate archive for third-party notices and corresponding source.

## Capabilities

### Modified Capabilities

- `application-shell`: License notices and access to corresponding source for the standalone Windows build.

## Impact

Application menu commands, distribution notices, and GitHub Release packaging.

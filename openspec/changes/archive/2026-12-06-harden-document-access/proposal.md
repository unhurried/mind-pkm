## Why

Documents can direct the desktop app to launch applications, probe network shares, and perform PKM file operations through linked paths.

## What Changes

- Restrict external link schemes and the file types passed to the desktop.
- Block Windows network image paths and disable external resources within SVG previews.
- Validate PKM page paths before reading or modifying them and publish new pages without overwriting existing entries.

## Capabilities

### Modified Capabilities

- `mindmap-editing`
- `page-editor`
- `markdown-rendering`
- `document-management`
- `task-management`

## Impact

Map links, Markdown links and previews, PKM page commands and Next Steps refresh.

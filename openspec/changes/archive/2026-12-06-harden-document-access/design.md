## Context

Mind PKM opens both Freeplane maps and Markdown files received from other users. OS launch, image loading and PKM file operations need explicit boundaries at the call sites.

## Decisions

- Pass only HTTP, HTTPS and mailto URLs to the OS. For file paths, allow directories and recognized document, image and media formats. Check the resolved filename before launch.
- Check Windows paths before looking up image files. Reject mapped network drives and paths through reparse points. Render SVGs with external image references disabled, including SVG data URLs.
- Apply the existing document containment check to PKM operations. Publish new pages without overwriting existing files, and stage replacements before the original page changes.

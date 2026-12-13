# Design

## Context

Pasted Markdown is inserted at the cursor, its later lines prefixed with the block's containers (`markdown::fragment`).

## Decisions

- **What is a block element** follows the Markdown parser on the pasted text alone: its first (last) block is in a quote or list item, or is a list item, heading, fenced code, table, math over several lines or thematic break. As in CommonMark's rules for interrupting a paragraph, a single line holding an empty marker, or an ordered marker other than 1, is text. Indented code and HTML stay inline: indented or tagged snippets are common inside sentences.
- **Separation** is a blank line with the containers' prefix, only where there is text on that side. A heading has its marker before the cursor, so pasting at the start of its text puts the blocks before the heading.
- **List items into a list item** take the target's indentation (the content column when going under an item with nested items); the split-off text gets a copy of the target's marker. Other blocks go inside the item.
- `fragment::paste_blocks` returns nothing when plain insertion gives the right result, so the existing path stays for all other text.
- **Markdown around the text:** with no rendered text after (before) the cursor, the blocks go after (before) the markers there too. In the middle of formatted text the split is as Enter's.
- Plain paste is the way to insert such text literally.

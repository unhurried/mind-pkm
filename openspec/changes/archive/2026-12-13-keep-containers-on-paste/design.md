# Design

## Context

The page text is the source of truth. A block's containers are quote and list item prefixes on every line. `Pending`, `edit::nested` and `CodeBody` already add and remove them; insertion into a block with text, block selection operations, copying and the source editor of math and HTML blocks splice raw text instead.

## Goals / Non-Goals

**Goals:** one UI-free module, `markdown::fragment`, that all these paths use.

**Non-Goals:** splitting a line so that pasted block elements become blocks of their own; the source mode, which edits the raw text by design.

## Decisions

- **Insertion** uses the containers of the block at the cursor, plus the list item itself when the block is an item's first one (its content column), which `Block::outer` does not list. A footnote definition counts as an item indented by four. The first inserted line joins the current line; a later empty line gets the blank prefix, except the last one when text follows it.
- **Block selection** takes the containers of the first selected block as the target of a replacement. Blank lines between the changed blocks and their neighbours are reduced to the containers the two neighbours share, so no quoted blank line stays behind and separate quotes stay separate. At the top level the result is unchanged.
- **Copy** drops, from the containers common to all selected blocks, every list item and every quote with an unselected block. Text selected within a block drops all of the block's prefixes. Nested list items also lose the indentation all copied lines share. `selected_source` stays as it is for Find and links, which search the page text.
- **Math and HTML blocks** are edited through `CodeBody` (lines without prefixes, put back on edit), with no fences or language. Top-level blocks map one to one.

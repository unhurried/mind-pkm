# Design

## Context

In CommonMark, intervening blank lines produce no separate rendered element. A blank line separates adjacent paragraphs, while an ATX heading or a fenced code block can be adjacent to a paragraph and still parse independently. Blank lines inside lists can affect whether the list is tight or loose. Leaving one blank line around headings and fences is also a source-formatting convention. [CommonMark paragraphs](https://spec.commonmark.org/0.31.2/#paragraphs), [blank lines](https://spec.commonmark.org/0.31.2/#blank-lines), [ATX headings](https://spec.commonmark.org/0.31.2/#atx-headings), [fenced code](https://spec.commonmark.org/0.31.2/#fenced-code-blocks), [lists](https://spec.commonmark.org/0.31.2/#lists), [markdownlint MD022](https://github.com/DavidAnson/markdownlint/blob/main/doc/md022.md), [MD031](https://github.com/DavidAnson/markdownlint/blob/main/doc/md031.md).

A reproduction at `b375c15` exercised `Page::open`, the rendered column entries, caret placement, blank-row deletion, and save and reopen on disposable files. The heading and paragraph in `# Plan\n\nBody\n` had one editable row between them. Deleting it saved `# Plan\nBody\n`. The same happened around a fence and before a table or a list. Two paragraphs separated by one blank line and one loose-list separator already produced zero editable rows. Two blank lines between a heading and a paragraph currently produce two editable rows.

`blank_rows` reserves one row when the gap is a list separator or the local parse changes after the gap is removed. This reserves syntax-sensitive whitespace and leaves conventional separators editable where both blocks still parse. The column creates an entry for each editable row. The page editor deletes the selected row's exact source range and saves the resulting text. [Classifier](../../../src/markdown/blanks.rs#L63), [column entries](../../../src/app/editor/column.rs#L80), [row deletion](../../../src/app/editor/page.rs#L1429).

## Goals and scope

- Keep the source ranges used by layout, navigation, and blank-row editing consistent.
- Preserve the source as the authority for existing formatting, including compact boundaries and direct edits in source mode. Apply the separator convention locally when a rendered blank-row edit creates a new boundary or inserts an editable row at an existing boundary.

## Decisions

1. Classify separators in the existing blank-line model. Reserve an existing blank line between independent blocks at their common container level. Prefer the unmarked line when a gap separates a quote from an outside block, and a quote-marked line for a boundary inside the same quote. Keep the structural check for ambiguous gaps and the existing loose-list rules. A structural check must account for actual row prefixes, neighboring block content, and container ownership. A rendered row can then use the same source range for layout, clicking, arrows, and deletion. The existing block gap already supplies the visual spacing.
2. Apply the same rule when inserting an editable row or replacing one with text. If Enter inserts an editable row at an existing compact boundary, it must supply the separator as part of that undoable edit. When typing splits a gap around a new paragraph, retain the old separator on its side and supply the separator on the other side where needed. Keep any other explicitly editable rows visible. Use the existing container-prefix and offset mapping helpers, and preserve the list form required by the edited content.
3. Keep blank-row deletion a single source splice with the existing caret and undo behavior. Verify the neighboring blocks and their containers survive the splice, especially in mixed-prefix gaps. Keep the existing block-join commands and source-mode editing paths. The source is updated during the user edit and the existing save path writes it.

## Risks and trade-offs

- The flattened block list can place a quote's trailing empty row next to an outer separator. Cover a mixed gap in which the quote-marked row stays editable and the unmarked row protects the outer boundary.
- A tight list can become loose when whitespace is added. Use the existing list rules for boundaries within a list and check loose-list spacing independently of outer block spacing.
- Re-parsing a full page for every gap would add work to the editor's layout. Use the cached row classification and the parsed container ranges. Use contextual parsing where the local edit can change block ownership or interpretation.
- Previously saved compact source stays compact on open and save. Its original spacing is unknown, and automatically restoring it would change files edited intentionally.

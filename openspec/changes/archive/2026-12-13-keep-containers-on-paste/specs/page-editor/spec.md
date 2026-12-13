# Spec Delta

## MODIFIED Requirements

### Requirement: Blocks inside quotes and list items
Every block of a quote, and every block of a list item after its first one, SHALL be a block of its own, shown and edited like a block at the top level inside the quote's bar or the item's indentation: a list or heading inside a quote, and a quote, code block or paragraph inside a list item, are edited in their rendered form (or as source, for code-like blocks) without the quote's `>` or the item's indentation.

#### Scenario: A list inside a quote
- **WHEN** the item `b` of the quote `> - a` / `> - b` is clicked
- **THEN** the item is edited with its bullet inside the quote's bar, without `>` and `-`, and the item `a` stays rendered

#### Scenario: A heading inside a quote
- **WHEN** the cursor is in the heading of the quote `> ## Plan`
- **THEN** `Plan` is shown at the size of a level-2 heading inside the quote's bar

#### Scenario: A math block inside a quote
- **WHEN** the cursor is in the math block `> $$` / `> x` / `> $$` and a line `y` is pasted after `x`
- **THEN** the editor shows `$$`, `x`, `y`, `$$` without `>`, and every line of the block in the source starts with `>`

## ADDED Requirements

### Requirement: Inserting several lines in quotes and list items
Text of several lines pasted or inserted into a block inside a quote or list item SHALL stay in it: each added line SHALL get the quote's `>` and the item's indentation. This applies to pasted text and HTML, to inserted files and images and to dragged assets.

#### Scenario: Two paragraphs into a quote
- **WHEN** `b1`, a blank line and `b2` are pasted at the end of the quote `> a`
- **THEN** the source reads `> ab1`, `>` and `> b2`

#### Scenario: Paragraphs into a list item
- **WHEN** `b1`, a blank line and `b2` are pasted at the end of the item `- a`
- **THEN** the source reads `- ab1`, a blank line and `  b2`

### Requirement: Replacing and deleting selected blocks in quotes
Text pasted or typed over selected blocks SHALL go into the quotes and list item of the first selected block. Deleting selected blocks SHALL leave the blocks around them in their quotes, with no empty quoted line left over.

#### Scenario: Pasting over blocks of a quote
- **WHEN** `b` and `c` of the quote of paragraphs `a`, `b`, `c` are selected and two paragraphs are pasted
- **THEN** the two paragraphs follow `a` inside the quote

#### Scenario: Deleting the end of a quote
- **WHEN** `b` and `c` of that quote are selected and Delete is pressed, with the paragraph `z` after the quote
- **THEN** the source reads `> a`, a blank line and `z`

### Requirement: Copying from quotes and list items
Copied Markdown SHALL NOT contain the `>` of a quote, or the indentation of a list item, that the selection is only a part of. A quote whose blocks are all selected SHALL keep its `>`. The HTML on the clipboard SHALL match the Markdown.

#### Scenario: Part of a quote
- **WHEN** `a` and `b` of the quote of paragraphs `a`, `b`, `c` are selected and copied
- **THEN** the clipboard holds `a`, a blank line and `b`

#### Scenario: A whole quote
- **WHEN** all blocks of that quote are selected and copied
- **THEN** the clipboard holds the quote with its `>`

#### Scenario: A wrapped line in a quote
- **WHEN** text running over the lines `> one` and `> two` of one paragraph is selected and copied
- **THEN** the clipboard holds `one` and `two` on two lines without `>`

#### Scenario: Nested list items
- **WHEN** two items nested under the same item are selected and copied
- **THEN** the clipboard holds them as top-level items

#### Scenario: Part of a quote and the text after it
- **WHEN** the last block of that quote and the paragraph after the quote are selected and copied
- **THEN** the clipboard holds the two paragraphs without `>`

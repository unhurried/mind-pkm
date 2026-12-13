# Spec Delta

## ADDED Requirements

### Requirement: Pasting block elements
Ctrl+V of Markdown that starts or ends with a block element (a list item, heading, quote, code block, table, math block or thematic break) into a paragraph, heading, list item or footnote definition SHALL keep that element a block of its own, apart from the text before and after the cursor, within the block's quotes and list item. Ctrl+Shift+V SHALL insert the text at the cursor.

#### Scenario: A list into a paragraph
- **WHEN** the items `- i1` and `- i2` are pasted between `a` and `c` of the paragraph `ac`
- **THEN** the source reads `a`, a blank line, the two items, a blank line and `c`

#### Scenario: A code block into a list item
- **WHEN** a fenced code block is pasted at the end of the item `- a`
- **THEN** it is a code block of that item

#### Scenario: At the end of formatted text
- **WHEN** a list item is pasted at the end of the paragraph `**ab**`, its markers shown around the cursor
- **THEN** it follows `**ab**`, which stays bold

#### Scenario: Plain paste
- **WHEN** `- i` is pasted with Ctrl+Shift+V between `a` and `c` of the paragraph `ac`
- **THEN** the source reads `a- ic`

#### Scenario: Text that only looks like a marker
- **WHEN** `-` or `1984. A year` is pasted in the middle of a paragraph
- **THEN** it is inserted at the cursor

### Requirement: Pasting list items into a list item
List items pasted into a list item SHALL become items of its list: after the cursor's text, with the text after the cursor as an item following them, before the item at the start of its text, and in place of an empty item. At the end of an item with nested items they SHALL go before those, as nested items.

#### Scenario: In the middle of an item
- **WHEN** `- x` is pasted between `a` and `c` of the item `- ac`
- **THEN** the items are `a`, `x` and `c`

#### Scenario: Into an empty item
- **WHEN** the items `- x` and `- y` are pasted into an empty item after `- a`
- **THEN** the list reads `- a`, `- x`, `- y`

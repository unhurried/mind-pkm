## ADDED Requirements

### Requirement: Export a page selection

The rendered page view SHALL offer File → Export Selection as HTML and File → Export Selection as PDF for a non-empty selection. Each command SHALL export the selection captured when invoked, including whole blocks for a block selection, with the corresponding full-page export's styling, resource handling, and error reporting. The full-page commands SHALL continue to export the entire page.

#### Scenario: Default export file name

- **WHEN** a selection export opens its save dialog
- **THEN** the dialog defaults to `<page>-selection.html` or `<page>-selection.pdf` in the page's directory

#### Scenario: Export part of a paragraph

- **WHEN** part of a formatted paragraph is selected and exported
- **THEN** the export contains the selected characters with their formatting and links preserved

#### Scenario: Export blocks containing images and code

- **WHEN** blocks containing an image and a code block are selected and exported
- **THEN** the selected blocks appear in document order with the image and code formatting provided by the corresponding full-page export

#### Scenario: Export a table cell range

- **WHEN** a rectangular range of table cells is selected and exported
- **THEN** the export contains that range as a table and includes a header row only if the range includes it

#### Scenario: No selection or cancelled save

- **WHEN** the rendered page has only a caret, or the selection export's save dialog is cancelled
- **THEN** no selection export file is written

### Requirement: Normalize the selected list hierarchy

Selection export SHALL preserve the order, bullet or ordered list type, displayed ordered numbers, and task checkbox states of included list items. Each included item SHALL be nested under its nearest included ancestor, or placed at the top list level if it has none. Selection of a descendant alone SHALL exclude the ancestor's content.

#### Scenario: Select only a nested list item

- **WHEN** only a nested list item is selected
- **THEN** it is exported as a top-level list item

#### Scenario: Select a child and its child

- **WHEN** a list item and its child are selected but their ancestor is outside the selection
- **THEN** the selected item becomes a top-level item and its selected child stays nested under it

#### Scenario: Select the end of a nested branch and the next top-level item

- **WHEN** a block selection starts at a nested item and ends at the next top-level item
- **THEN** each selected item without a selected ancestor appears at the top level in document order

#### Scenario: Select part of an ordered task list

- **WHEN** selected ordered task items start at a number other than 1
- **THEN** HTML and PDF show the original displayed numbers and checkbox states

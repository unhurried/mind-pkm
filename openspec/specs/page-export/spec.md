# page-export Specification

## Purpose
Exporting a page from the built-in editor to HTML and PDF, the only export formats offered, so that a page can be shared or printed outside the application.

## Requirements

### Requirement: HTML export
File → Export HTML SHALL ask for a file name (the page's name with `.html`, next to the page, by default) and write a self-contained HTML document of the page: its title, a style sheet, the rendered Markdown, math and Mermaid diagrams embedded as SVG images, and images referenced relative to the HTML file's location (absolute `file:` URIs where no relative path exists).

#### Scenario: Exporting a page
- **WHEN** `Trip.md` with a heading, a math block and an image in `Trip.assets/` is exported next to it
- **THEN** `Trip.html` shows the heading, the typeset formula and the image when opened in a browser, without network access

### Requirement: Export style sheet
The exported HTML SHALL use the built-in style sheet unless `%APPDATA%\mind-pkm\export.css` exists, which SHALL replace it for HTML and PDF export.

#### Scenario: Custom style sheet
- **WHEN** `export.css` sets `body { font-family: serif }` and a page is exported
- **THEN** the HTML embeds that style sheet instead of the built-in one

### Requirement: Exported heading design
The built-in export style sheet SHALL draw headings as the page view does (in its light theme), in HTML and PDF alike: the same sizes relative to the body text, in bold, and decorated by level as the scenarios say. The decorations SHALL be printed in PDF export.

#### Scenario: Level-1 heading
- **WHEN** a page containing `# Plan` is exported
- **THEN** a 3px rule in the heading color runs below `Plan` across the page's width

#### Scenario: Level-2 heading
- **WHEN** a page containing `## Plan` is exported
- **THEN** `Plan` is shown in a light band across the page's width, with an 8px chip in the heading color at the band's left edge

#### Scenario: Level-3 heading
- **WHEN** a page containing `### Plan` is exported
- **THEN** an 8px chip in the heading color stands at the left of `Plan` and a 1px gray rule runs below it

#### Scenario: Level-4 heading
- **WHEN** a page containing `#### Plan` is exported
- **THEN** a 4px gray chip stands at the left of `Plan`

#### Scenario: Levels 5 and 6
- **WHEN** a page containing `##### Plan` and `###### Plan` is exported
- **THEN** both are shown without decoration at the body text size, the level-6 one in the muted text color

#### Scenario: Band in a PDF
- **WHEN** a page containing `## Plan` is exported to PDF
- **THEN** the PDF shows the light band and the chip behind and beside `Plan`

### Requirement: PDF export
File → Export PDF SHALL ask for a file name (the page's name with `.pdf` by default) and write a PDF of the page as exported to HTML, printed by Microsoft Edge (or Google Chrome) in the background without opening a browser window. When neither browser is found, it SHALL report `PDF export needs Microsoft Edge or Google Chrome.` and write nothing.

#### Scenario: Exporting to PDF
- **WHEN** a page is exported to PDF on Windows 11
- **THEN** the PDF file is written and the status bar reports where

#### Scenario: No browser
- **WHEN** PDF export is chosen on a system without Edge or Chrome
- **THEN** `PDF export needs Microsoft Edge or Google Chrome.` is shown and no file is written

### Requirement: Exported code font
The built-in export style sheet SHALL set code blocks, inline code and keys in BIZ UDGothic, in HTML and PDF alike, falling back to Consolas and then to the browser's monospace font where it is missing.

#### Scenario: Japanese in exported code
- **WHEN** a page with a code block holding `日本 ab` is exported with the built-in style sheet on a system with BIZ UDGothic
- **THEN** the code block is shown in BIZ UDGothic, kanji and ASCII alike

### Requirement: Passive exported content
HTML and PDF exports SHALL retain passive formatting while removing scripts, event handlers, embedded browsing contexts, forms, document redirects and unsupported URL schemes from page content. Generated math and diagram SVGs SHALL be embedded as passive images. Exported documents SHALL include a Content Security Policy that blocks scripts, objects, frames, connections, forms and base URL changes.

#### Scenario: Untrusted page content
- **WHEN** a page containing script elements, event handlers and JavaScript links is exported
- **THEN** the exported page does not execute that content and safe text, formatting and images remain visible

#### Scenario: PDF resource loading
- **WHEN** a page containing remote images is exported to PDF
- **THEN** the printing browser disables JavaScript and does not load remote page resources, while local and embedded images remain available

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

### Requirement: Image size and border in exports
HTML and PDF exports SHALL show an `<img>` at the `zoom` of its style, not wider than the page, and SHALL frame a bordered image with a 1px line at any zoom.

#### Scenario: Exporting a resized, framed image
- **WHEN** a page with `<img src="a.png" style="zoom:200%; border:1px solid black;" />` is exported
- **THEN** the exported image is twice its original size where that fits, with a 1px frame

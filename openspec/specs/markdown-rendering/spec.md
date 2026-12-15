# markdown-rendering Specification

## Purpose
What the built-in editor understands of Markdown and HTML and how it shows each element when it is not being edited: CommonMark with GitHub's extensions and Typora's additions, including math, Mermaid diagrams and images.

## Requirements

### Requirement: Block elements
The editor SHALL render paragraphs, headings of levels 1-6 (ATX and setext), block quotes (nested ones included), bullet lists (`*`, `+`, `-`), ordered lists (numbered from their start number), task lists (`- [ ]`, `- [x]`, with a box), code blocks (fenced and indented), thematic breaks (`***`, `---`, `___`), footnote definitions and HTML blocks. An empty list item (also a task item) SHALL be as tall as an item with a line of text.

#### Scenario: Ordered list numbering
- **WHEN** a list is written `3.`, `1.`, `1.`
- **THEN** its items are shown numbered 3, 4, 5

#### Scenario: Nested quote
- **WHEN** a block reads `> a` and `> > b`
- **THEN** `b` is shown in a quote inside the quote holding `a`

#### Scenario: Empty task item
- **WHEN** a task list has an empty item (`- [ ]`) between items with text
- **THEN** the empty item is shown with its box, in a row as tall as the others, so the items stay evenly spaced

### Requirement: Heading design
Headings SHALL be set in bold at 2, 1.5, 1.25, 1.125, 1 and 1 times the body text size (levels 1 to 6) in the colors of the theme, level 6 in the muted text color, and decorated by level as the scenarios say. A heading being edited SHALL look as it does rendered, so that its text stays where it is when the cursor enters or leaves it.

#### Scenario: Level-1 heading
- **WHEN** a page contains `# Plan`
- **THEN** a 3px rule in the text color runs below `Plan` across the page's width

#### Scenario: Level-2 heading
- **WHEN** a page contains `## Plan`
- **THEN** `Plan` is shown in a light band across the page's width, with an 8px chip in the text color at the band's left edge and the text after it

#### Scenario: Level-3 heading
- **WHEN** a page contains `### Plan`
- **THEN** an 8px chip in the text color stands at the left of `Plan` and a 1px gray rule runs below it

#### Scenario: Level-4 heading
- **WHEN** a page contains `#### Plan`
- **THEN** a 4px gray chip stands at the left of `Plan`

#### Scenario: Levels 5 and 6
- **WHEN** a page contains `##### Plan` and `###### Plan`
- **THEN** both are shown without decoration, the level-6 one in the muted text color

#### Scenario: Heading being edited
- **WHEN** the cursor enters the heading `### Plan`
- **THEN** its chip, its rule and its text stay where they were

### Requirement: Code highlighting
A fenced code block with a language SHALL be shown in the code font with syntax highlighting for that language; an unknown or missing language SHALL be shown without highlighting.

#### Scenario: Rust code
- **WHEN** a ` ```rust ` block contains `fn main() {}`
- **THEN** `fn` is colored as a keyword

### Requirement: Tables
GFM tables SHALL be rendered as a grid with a header row, each column aligned left, center or right as its delimiter row says (`:---`, `:---:`, `---:`).

#### Scenario: Centered column
- **WHEN** a table's delimiter row is `| --- | :---: |`
- **THEN** the second column's cells are centered

### Requirement: Table column widths
Each column of a table SHALL be as wide as its widest cell on one line when that is within a fixed maximum column width, and the maximum width otherwise, its cells wrapping inside it. A table narrower than the page SHALL be widened to the page's width, each column in proportion to its width. A table wider than the page SHALL keep its column widths and scroll sideways.

#### Scenario: Short and long columns
- **WHEN** a table has a column of one-digit numbers and a column of sentences longer than the maximum column width
- **THEN** the number column is much narrower than the sentence column, the sentences wrap, and the table is as wide as the page

#### Scenario: Short columns only
- **WHEN** a table has two columns whose cells all fit on one line, the second column's cells wider than the first's
- **THEN** the table is as wide as the page and the second column is wider than the first

#### Scenario: Wide table
- **WHEN** a table has so many columns that their widths add up to more than the page's width
- **THEN** the table keeps its column widths, a horizontal scroll bar is shown under it, and scrolling it sideways shows the columns beyond the page's edge while the rest of the page does not move

### Requirement: Front matter and table of contents
YAML front matter (`---` ... `---` at the start of the file) SHALL be shown as a code-styled box. Blank lines before a YAML mapping inside the delimiters SHALL be part of the front matter. A paragraph consisting of `[toc]` (any case) SHALL be shown as a table of contents listing only the document's top-level headings, each clickable to scroll to it.

#### Scenario: Table of contents
- **WHEN** a page contains `[toc]`, the top-level headings `A` and `B`, and headings inside a list item and a quote
- **THEN** a list containing only `A` and `B` is shown where `[toc]` is

#### Scenario: Leading blank line inside YAML front matter
- **WHEN** the file starts with `---`, a blank line, `title: Plan`, and `---`
- **THEN** the delimiters, blank line, and mapping are shown together as one front matter block

### Requirement: Span elements
The editor SHALL render italic (`*a*`, `_a_`), bold (`**a**`, `__a__`), strikethrough (`~~a~~`), inline code and underline (`<u>a</u>`) in their styles; subscript (`~a~`) and superscript (`^a^`) as smaller text; highlight (`==a==`) with a highlight background; emoji shortcodes (`:smile:`, GitHub's names) as the emoji; footnote references as superscript numbers linked to their definition; and line breaks inside a paragraph (a single newline included) as line breaks.

#### Scenario: Emoji shortcode
- **WHEN** a paragraph contains `:smile:`
- **THEN** it is shown as 😄

#### Scenario: Unknown shortcode
- **WHEN** a paragraph contains `:not-an-emoji:`
- **THEN** it is shown as written

#### Scenario: Text decorations at reduced zoom
- **WHEN** a page contains repeated underlined or struck-through text at 70%, 80% or 90% zoom
- **THEN** each decoration keeps the same distance from its text's baseline across rows, including wrapped lines and the block being edited, after scrolling and at different display scale factors

### Requirement: Links
Inline links (`[t](url "title")`), reference links (`[t][id]` with `[id]: url`), links to headings (`[t](#anchor)`, the anchor being the heading text in lower case with spaces as `-`), autolinks (`<url>`) and bare `http://`, `https://` and `www.` URLs SHALL be shown as links. A link destination containing spaces without angle brackets (as in `[assets](My Page.assets)`) SHALL be accepted as a link. Link reference definitions SHALL be shown dimmed as written.

#### Scenario: Destination with spaces
- **WHEN** a page starts with `[assets](My Page.assets)`
- **THEN** `assets` is shown as a link to `My Page.assets`

#### Scenario: Bare URL
- **WHEN** a paragraph contains `see https://example.com now`
- **THEN** `https://example.com` is shown as a link

#### Scenario: Link underlines at reduced zoom
- **WHEN** a nested list repeats the same link text at 70%, 80% or 90% zoom
- **THEN** the underlines keep the same distance from the text's baseline in every item, including after scrolling or entering an item to edit it

### Requirement: Inline HTML
Inline HTML SHALL be kept in the file as written. `<u>`, `<s>`, `<del>`, `<b>`, `<strong>`, `<i>`, `<em>`, `<mark>`, `<sub>`, `<sup>`, `<kbd>`, `<br>`, `<span style="color: ...">` and `<img src="..." width="...">` SHALL be rendered; `<iframe>`, `<video>`, `<audio>` and `<embed>` SHALL be shown as a placeholder naming the element with a link to its source; any other tag SHALL be shown dimmed as written.

#### Scenario: Colored text
- **WHEN** a paragraph contains `<span style="color:red">warning</span>`
- **THEN** `warning` is shown in red

#### Scenario: Embedded video
- **WHEN** a page contains `<iframe src="https://www.youtube.com/embed/x"></iframe>`
- **THEN** a placeholder reading iframe with a link to that URL is shown, and the tag stays in the file unchanged

### Requirement: Mermaid diagrams
A ` ```mermaid ` code block SHALL be shown as the diagram it describes. A diagram that cannot be rendered SHALL show the error below the block's source instead, keeping the source. While the block is being edited, its diagram (or the error) SHALL be shown below its source, following the source as it changes.

#### Scenario: Flowchart
- **WHEN** a block reads ` ```mermaid `, `flowchart LR`, `A --> B`, ` ``` `
- **THEN** a diagram with boxes A and B joined by an arrow is shown

#### Scenario: Syntax error
- **WHEN** a mermaid block contains `flowchart LR` and `A -->`
- **THEN** its source is shown with an error message below it

#### Scenario: Editing a diagram
- **WHEN** the cursor is in a block reading ` ```mermaid `, `graph TD`, `A-->B`, ` ``` `
- **THEN** the diagram with A and B is shown below the source being edited

### Requirement: Math
Inline math (`$...$`) and math blocks (`$$` ... `$$`) SHALL be typeset from their LaTeX. Blank lines in the body of a standalone display math block SHALL stay inside its delimiters. An expression that cannot be typeset SHALL show its source with the error, inline as code-styled text and for blocks below the source.

#### Scenario: Math block
- **WHEN** a math block contains `\frac{1}{2}`
- **THEN** a fraction with 1 over 2 is shown

#### Scenario: Blank lines inside a math block
- **WHEN** two standalone `$$` lines enclose a LaTeX expression with an empty line before or inside it
- **THEN** the expression is displayed as one math block

### Requirement: Images
`![alt](src "title")` and `<img src>` SHALL show the image file (PNG, JPEG, GIF, BMP, WebP, ICO, TIFF, SVG), scaled down to the width of the document when wider. A missing file SHALL show the alt text with a broken-image mark; `http`/`https` images SHALL NOT be downloaded but shown as their alt text with a link to the URL.

#### Scenario: Image in the assets folder
- **WHEN** the page `Trip.md` contains `![](Trip.assets/map.png)` and that file exists
- **THEN** the image is shown

#### Scenario: Remote image
- **WHEN** a page contains `![logo](https://example.com/logo.png)`
- **THEN** `logo` is shown with a link to the URL and nothing is downloaded

### Requirement: Embedded images
An image whose `src` is a `data:` URL of an image media type, base64- or percent-encoded, SHALL show the image the URL holds, like an image file. A `data:` URL that holds no image or cannot be decoded SHALL show the alt text with a broken-image mark.

#### Scenario: Embedded image
- **WHEN** a page contains `![dot](data:image/png;base64,iVBORw0KGgo...)` holding a PNG
- **THEN** the PNG is shown

#### Scenario: Broken embedded image
- **WHEN** a page contains `![dot](data:text/plain,hello)`
- **THEN** `dot` is shown with a broken-image mark

### Requirement: Image locations
A relative image `src` SHALL be resolved against the page's directory with percent-escapes decoded, a `src` starting with `/` against the front matter's `typora-root-url` (itself relative to the page's directory or absolute), and `file:` URIs and absolute paths as they are.

#### Scenario: Escaped name
- **WHEN** the page contains `![](My%20Page.assets/a.png)` and `My Page.assets/a.png` exists
- **THEN** the image is shown

#### Scenario: Root-relative image
- **WHEN** the front matter has `typora-root-url: ../site` and the page contains `![](/img/a.png)`
- **THEN** `../site/img/a.png` (relative to the page) is shown

### Requirement: Code font
Text shown in the code font - code blocks, inline code, keys (`<kbd>`) and the source of code-like blocks being edited - SHALL be set in BIZ UDGothic, half-width and full-width characters alike, so that a full-width character takes exactly the width of two half-width characters. Where BIZ UDGothic is not installed, the code font SHALL be Consolas on Windows and the system's monospace font elsewhere.

#### Scenario: Japanese in a code block
- **WHEN** a code block holds the lines `ab` and `日本` and BIZ UDGothic is installed
- **THEN** both lines are shown in BIZ UDGothic, kanji included, and `日本` is exactly twice as wide as `ab`

#### Scenario: Inline code
- **WHEN** a paragraph contains `` `値 = 1` `` and BIZ UDGothic is installed
- **THEN** the inline code, `値` included, is shown in BIZ UDGothic, while the text around it keeps the application font

#### Scenario: Editing a code block
- **WHEN** the cursor is in a code block holding Japanese text
- **THEN** the code being edited is shown in BIZ UDGothic, as wide as when it is rendered

#### Scenario: Font not installed
- **WHEN** BIZ UDGothic is not installed on Windows
- **THEN** code is shown in Consolas

### Requirement: URL wrapping in the page view

The page view SHALL allow a line to break between adjacent visible characters within a URL. It SHALL fill the available line width with as many of the URL's characters as fit, including when the cursor reveals a Markdown link destination and when the URL is in a table cell. The break positions SHALL leave the Markdown source and link destination intact.

#### Scenario: A URL in a paragraph reaches the margin
- **WHEN** a bare URL or an autolink follows text on a line and extends past the right margin
- **THEN** the first part of the URL fills the remaining width and the next line starts with the first character that did not fit

#### Scenario: A revealed destination is edited
- **WHEN** the cursor reveals an inline link and its destination reaches the margin
- **THEN** the destination wraps between the last character that fits and the next one, including alongside URL punctuation, and the cursor can edit the address on either line

#### Scenario: A long URL is in a table cell
- **WHEN** a table cell displays a URL wider than its text area
- **THEN** the address wraps at character boundaries within that area both while the cell is displayed and while it is edited

### Requirement: Local image previews
The Windows editor SHALL leave image files on network shares, mapped network drives, or paths containing reparse points unavailable in previews, without accessing the remote file. SVG previews SHALL render without loading external image resources.

#### Scenario: Windows image link to a network share
- **WHEN** a Markdown image points to a Windows network share
- **THEN** the editor shows an unavailable image placeholder without contacting the share

#### Scenario: SVG with an external image reference
- **WHEN** a local SVG file or embedded SVG references an external image file
- **THEN** the preview does not load the external image file

### Requirement: Image size and border
An `<img>` whose style has `zoom` SHALL be shown at that fraction of its original size (of its `width` when it has one), and narrower when that exceeds the page's width. An `<img>` whose style has a `border` other than none SHALL be shown with a 1px black frame.

#### Scenario: Zoomed image wider than the page
- **WHEN** a 4000 pixel wide image has `style="zoom:50%;"` in an 800 pixel column
- **THEN** it is shown as wide as the column

#### Scenario: Framed image
- **WHEN** an image has `style="border:1px solid black;"`
- **THEN** a 1px black frame surrounds it

## MODIFIED Requirements

### Requirement: Page context menu
Right-clicking the page SHALL open a menu (see application-shell, Context menus) offering Cut, Copy, Copy as Markdown, Paste, Paste as Plain Text, Select All, Bold, Italic, Underline, Code, Strikethrough, Link and Clear Formatting, in rendered blocks, in the active block and in source mode alike. A shown image SHALL have its own menu instead (see image-view).

#### Scenario: Formatting the selection
- **WHEN** `world` is selected in the paragraph `hello world`, the selection is right-clicked and Bold is chosen
- **THEN** the paragraph becomes `hello **world**`

#### Scenario: Right-clicking an image
- **WHEN** a shown image is right-clicked
- **THEN** the image menu opens, not the page's

## ADDED Requirements

### Requirement: Opening a link from the page menu
Right-clicking a rendered link, in a rendered block or in the active block, SHALL add Open Link at the top of the page's context menu, which follows the link as Ctrl+click does. Right-clicking elsewhere, inside a whole-block selection, or in source mode SHALL NOT add it.

#### Scenario: Opening a link
- **WHEN** the rendered link `[see](Other.md)` is right-clicked and Open Link is chosen
- **THEN** `Other.md` (next to the page) opens in an editor window

#### Scenario: Open Link in the active block
- **WHEN** a link in the block being edited is right-clicked
- **THEN** the menu shows Open Link above the usual entries

#### Scenario: No link under the pointer
- **WHEN** text beside a link, or a plain paragraph, is right-clicked
- **THEN** the menu opens without Open Link

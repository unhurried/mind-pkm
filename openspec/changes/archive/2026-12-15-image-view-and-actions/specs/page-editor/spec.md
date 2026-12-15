# Spec Delta

## MODIFIED Requirements

### Requirement: Page context menu
Right-clicking the page SHALL open a menu (see application-shell, Context menus) offering Cut, Copy, Copy as Markdown, Paste, Paste as Plain Text, Select All, Bold, Italic, Underline, Code, Strikethrough, Link and Clear Formatting, in rendered blocks, in the active block and in source mode alike. A shown image SHALL have its own menu instead (see image-view).

#### Scenario: Formatting the selection
- **WHEN** `world` is selected in the paragraph `hello world`, the selection is right-clicked and Bold is chosen
- **THEN** the paragraph becomes `hello **world**`

#### Scenario: Right-clicking an image
- **WHEN** a shown image is right-clicked
- **THEN** the image menu opens, not the page's

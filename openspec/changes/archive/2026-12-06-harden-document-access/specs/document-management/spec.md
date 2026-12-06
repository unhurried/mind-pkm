## ADDED Requirements

### Requirement: PKM file boundaries
PKM page and directory operations SHALL reject paths below the document directory that traverse symbolic links or Windows reparse points. New Page SHALL publish a page only if its file name is unoccupied. Add Assets SHALL stage its replacement page before updating the file.

#### Scenario: Linked page in the document directory
- **WHEN** a page filename in the document directory is a filesystem link
- **THEN** PKM commands do not treat it as a managed page or modify the linked file

#### Scenario: New page at an occupied link
- **WHEN** New Page finds a filesystem link at the destination, even if its target does not exist
- **THEN** the operation fails without creating a page or assets folder

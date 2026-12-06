## ADDED Requirements

### Requirement: Next Steps uses managed page paths
Next Steps refresh SHALL read only page files under the document directory that do not traverse symbolic links or Windows reparse points below that directory.

#### Scenario: ToDo item linked through a filesystem link
- **WHEN** a ToDo item's linked page is a symbolic link under the document directory
- **THEN** the refresh skips the linked page without reading its contents

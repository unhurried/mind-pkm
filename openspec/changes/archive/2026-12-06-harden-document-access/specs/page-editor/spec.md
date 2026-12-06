## ADDED Requirements

### Requirement: Safe external page links
Following a page link or opening an attachment SHALL pass only HTTP, HTTPS and mailto URLs, directories and recognized document, image and media files to the desktop. Unsupported schemes, launchable file types and Windows network paths SHALL produce an error in the editor.

#### Scenario: Unsupported page link
- **WHEN** the user follows a page link with an unsupported URL scheme
- **THEN** the editor shows an error without opening the destination

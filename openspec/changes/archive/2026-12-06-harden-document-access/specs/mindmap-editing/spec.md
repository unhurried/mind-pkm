## ADDED Requirements

### Requirement: Safe external map links
Map links passed to the desktop SHALL support HTTP, HTTPS and mailto URLs, directories and recognized document, image and media files. Unsupported URL schemes, launchable file types and Windows network paths SHALL produce an error without opening the destination.

#### Scenario: Unsupported map link
- **WHEN** the user follows a link to a Windows executable or an unsupported URL scheme
- **THEN** the map shows an error and the operating system is not asked to open the destination

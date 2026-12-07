## ADDED Requirements

### Requirement: Distribution licenses
The map window and page editor SHALL offer Help → Licenses… to open the license and copyright notices embedded in the executable. The notices SHALL identify bundled data and provide links to corresponding source for components that require source distribution. New Windows releases SHALL offer the signed `mind-pkm.exe` as a direct download alongside the corresponding source archive.

#### Scenario: Reading notices from a standalone executable
- **WHEN** a user starts the executable on its own and chooses Help → Licenses… from the welcome screen, map or page editor
- **THEN** the license notices are readable without downloading a separate file or connecting to the Internet

#### Scenario: Obtaining corresponding source
- **WHEN** a user reads the license notices from a published Windows build
- **THEN** the notices link to the corresponding source for that build through its versioned release

#### Scenario: Downloading a new Windows release
- **WHEN** a user opens the release page for a new Windows build
- **THEN** they can download the signed executable directly and obtain the notices and corresponding source as a separate asset

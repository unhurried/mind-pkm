## MODIFIED Requirements

### Requirement: Per-user settings
The application SHALL keep its settings in `%APPDATA%\mind-pkm\`: the last opened map, the window's size, position and maximized state, how each map was last shown (zoom, scroll position, selection; not in the map file), the page editor's settings, and an optional `export.css` (the export style sheet) file. A settings file that is not there SHALL be read from `%APPDATA%\freeplane-pkm\`, where versions under the former name kept it.

#### Scenario: Custom page template
- **WHEN** `%APPDATA%\mind-pkm\template.md` exists
- **THEN** New Page still creates pages from the built-in template, which no file replaces

#### Scenario: Settings from the former name
- **WHEN** only `%APPDATA%\freeplane-pkm\` holds the last opened map
- **THEN** that map is opened on start

#### Scenario: Editor theme kept
- **WHEN** the dark theme is chosen in an editor window and the application is started again
- **THEN** pages open in the dark theme

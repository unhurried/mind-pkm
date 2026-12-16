# Spec Delta

## MODIFIED Requirements

### Requirement: Menus and shortcuts
The map window's menu bar SHALL offer File, Edit, View, PKM, Task and Help menus listing every command with its shortcut when one is assigned; in every window, the menu names SHALL be evenly spaced. The PKM commands SHALL keep the add-on's function-key assignments (F1 Open, F2 Edit, F3 Fold One Level, F4 Unfold One Level, F5 Filter, F6 Search, F7 Toggle Checkmark, F8 Add to ToDo, F9 New Page, F10 New Directory, F11 Delete, F12 Update Next Steps and Search Index).

#### Scenario: Even spacing
- **WHEN** the menu bar of the map window or of an editor window is shown
- **THEN** the gap between each two neighbouring menu names is the same, whatever their lengths

### Requirement: Per-user settings
The application SHALL keep its settings in `%APPDATA%\mind-pkm\`: the last opened map, the window's size, position and maximized state, how each map was last shown (zoom, scroll position, selection; not in the map file), the page editor's settings, and optional `template.md` (the New Page template) and `export.css` (the export style sheet) files. A settings file that is not there SHALL be read from `%APPDATA%\freeplane-pkm\`, where versions under the former name kept it.

#### Scenario: Custom page template
- **WHEN** `%APPDATA%\mind-pkm\template.md` exists
- **THEN** New Page creates pages from it instead of the built-in template

#### Scenario: Settings from the former name
- **WHEN** only `%APPDATA%\freeplane-pkm\` holds the last opened map and a `template.md`
- **THEN** that map is opened on start and New Page uses that template

#### Scenario: Editor theme kept
- **WHEN** the dark theme is chosen in an editor window and the application is started again
- **THEN** pages open in the dark theme

## ADDED Requirements

### Requirement: View kept
The settings SHALL also hold whether the map or the Tasks view was last shown, and with which list, and the next start SHALL show the same.

#### Scenario: Tasks view kept
- **WHEN** the application is closed with the list All Next Steps shown and started again
- **THEN** the map opens in the Tasks view with that list

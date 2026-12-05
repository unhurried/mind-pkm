## MODIFIED Requirements

### Requirement: Opening the assets directory
The File menu SHALL offer Open Assets Directory immediately after Save. It SHALL open the current page's existing assets directory in the system file manager, or show an error if the directory is missing or cannot be opened.

#### Scenario: Opening the current page's assets folder
- **WHEN** the user chooses File → Open Assets Directory in `Trip.md` and `Trip.assets/` exists
- **THEN** the system file manager opens `Trip.assets/`

### Requirement: Find and replace
Ctrl+F SHALL open Find with the selected text. Ctrl+H SHALL also show Replace. Tab and Shift+Tab SHALL move between the two fields while either has focus. Find SHALL highlight matches, ignoring case unless Match case is on. Enter in Find and F3 SHALL select the next match in its block, and Shift+F3 the previous match. Replace SHALL change the current match and select the next. Replace All SHALL replace every match as one undoable edit. Esc SHALL close the bar.

#### Scenario: Keyboard focus in replace mode
- **WHEN** Ctrl+H opens the bar and the user presses Tab
- **THEN** typing goes into Replace
- **AND** Shift+Tab returns focus to Find

#### Scenario: Replace all
- **WHEN** the page contains `foo` three times and Replace All with `bar` is used
- **THEN** all three become `bar` and one Ctrl+Z restores them

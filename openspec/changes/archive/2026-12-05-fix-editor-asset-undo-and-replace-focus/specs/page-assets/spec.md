## MODIFIED Requirements

### Requirement: Renaming assets
Right-clicking an item SHALL offer Rename with its current name filled in. Rename SHALL change the name in the same folder and rewrite this page's links and images pointing to the item or its descendants, preserving `./` and `%20`. The name and link changes SHALL undo and redo together. Text changes SHALL follow normal save behavior. If undo or redo fails, the editor SHALL report the error and keep the page and history entry intact. Links in other files SHALL be left as they are.

#### Scenario: Renaming a linked image
- **WHEN** `Trip.md` holds `![](Trip.assets/map.png)` and `map.png` is renamed to `route.png` in the pane
- **THEN** the file is `Trip.assets/route.png` and the page holds `![](Trip.assets/route.png)` with unsaved changes
- **AND** Undo restores the file and the image destination to `map.png`, and Redo changes both back to `route.png`

#### Scenario: Renaming a folder
- **WHEN** `Trip.md` holds `[raw](./Trip.assets/raw/a%20b.txt)` and the folder `raw` is renamed to `source`
- **THEN** the page holds `[raw](./Trip.assets/source/a%20b.txt)`
- **AND** Undo restores the folder and the link destination to `raw`

#### Scenario: Name taken when undoing
- **WHEN** Undo would rename `route.png` to `map.png` and another file has been placed at `map.png`
- **THEN** both files stay in place, the page still links to `route.png`, and the user can retry Undo after resolving the conflict

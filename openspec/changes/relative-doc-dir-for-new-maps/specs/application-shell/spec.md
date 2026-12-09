# Spec Delta

## MODIFIED Requirements

### Requirement: Opening maps
On start the application SHALL open the map given as the first command-line argument (so `.mm` files can be opened with it from Explorer), else the last opened map if it still exists, else show a welcome screen with Open and New. File → Open SHALL pick a `.mm` file; File → New SHALL create a map with `config > docDirPath > docs` (a path relative to the map file) and `ToDo` nodes. A map opens with the default filter (see map-filter) and the root centered, unless its last view is restored (see Restoring the view).

#### Scenario: Restart
- **WHEN** the application is closed with a map open and started again without arguments
- **THEN** the same map is opened

#### Scenario: New map
- **WHEN** File → New is chosen
- **THEN** the new map has `config > docDirPath` with the single child `docs` and a `ToDo` node, and no absolute path

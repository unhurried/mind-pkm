# Spec Delta

## ADDED Requirements

### Requirement: Portable document directory
When `docDirPath` is a relative path, the document directory SHALL be that path taken relative to the folder of the map file, whatever the working directory is, and the links the application writes SHALL be relative to the map file too, so that moving or copying the map file together with the document directory to another location SHALL leave every page and directory node, page, attachment and ToDo link working.

#### Scenario: Folder moved
- **GIVEN** a map `Map.mm` with `docDirPath` `docs`, a page node `Plan` linking `docs/Plan.md`, and `docs/Plan.md` next to it
- **WHEN** the folder holding `Map.mm` and `docs` is moved to another location and the map is opened from there
- **THEN** `Plan` is still a page node, its Next Steps are synced and Open (F3) opens `docs/Plan.md` in the new location

#### Scenario: Working directory elsewhere
- **WHEN** the application is started from a folder other than the map's and the map has a relative `docDirPath`
- **THEN** the document directory is the one next to the map file

#### Scenario: Page created after the move
- **WHEN** New Page is run on a node after the folder was moved
- **THEN** the page is created in the moved document directory and linked relative to the map file

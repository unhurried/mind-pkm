# Spec Delta

## ADDED Requirements

### Requirement: Map changed by another application
The application SHALL notice that the content of the open map's file was changed by another application: when the map window gets the keyboard, periodically, and before saving. While a dialog is open, a node's text is being edited or a node is dragged, this SHALL wait. A file that cannot be read as a map SHALL leave the open map as it is.

#### Scenario: File only touched
- **WHEN** the file's modification time changes but not its content
- **THEN** nothing is asked and the map is not read again

#### Scenario: File half written
- **WHEN** the map's file holds no complete map when it is checked
- **THEN** the open map stays as it is, and the file is read once it is complete

### Requirement: Reading a changed map again
Without unsaved edits a changed map SHALL be read again, keeping the selected nodes that still exist, the filter, the folding shown and the place on screen, and ending the undo history. Changes only the Next Steps refresh made SHALL NOT count as unsaved edits.

#### Scenario: A node added by an AI agent
- **WHEN** another application adds a node to the file of the open map, which has no unsaved edits, and the map window gets the keyboard
- **THEN** the map shows the added node, the same nodes stay selected and the map has no unsaved changes

### Requirement: Map changed on both sides
When the map has unsaved edits and its file was changed, the application SHALL ask whether to reload the file, losing them, or to keep the open map, which the next save then writes.

#### Scenario: Both changed
- **WHEN** the map has an unsaved edit, its file is changed by another application and the map window gets the keyboard
- **THEN** a question offers Reload and Keep Mine; Reload shows the file's version, Keep Mine keeps the edit

### Requirement: Saving over a changed map file
Save SHALL NOT overwrite a map file whose content another application changed since it was last read or written without asking. The question SHALL offer to overwrite it, to reload it, losing the unsaved edits, or to cancel. Reload and Cancel SHALL also call off closing the window or opening another map when Save was part of it.

#### Scenario: Overwriting
- **WHEN** the map has an unsaved edit, its file was changed by another application, Ctrl+S is pressed and Overwrite is chosen
- **THEN** the file holds the open map

#### Scenario: Cancelling
- **WHEN** Cancel is chosen in that question
- **THEN** the file keeps the other application's change and the map keeps its unsaved edit

#### Scenario: Closing the window
- **WHEN** the window is closed with an unsaved edit, Save is chosen, the file was changed by another application and Reload is chosen
- **THEN** the application stays open and shows the file's version

### Requirement: Recovery copy of unsaved edits
While the map has unsaved edits, the application SHALL keep a copy of it in the settings folder, at most about 20 seconds old, without writing the map file. The copy SHALL be removed when the edits are saved or discarded.

#### Scenario: Saved or discarded edits
- **WHEN** edits are saved, or the window is closed with Don't Save
- **THEN** the next start asks nothing

### Requirement: Restoring unsaved edits
When a recovery copy is left from a process that ended without saving or discarding the edits, opening the map (for a map never saved: the next start) SHALL ask whether to restore it, telling when it was made and whether another application changed the map file since. Restore SHALL show the copy as the map with unsaved edits; Discard SHALL remove it. A map open in another running process SHALL NOT be offered.

#### Scenario: Restoring after a crash
- **WHEN** the application ended abnormally with unsaved edits in `Plan.mm`, `Plan.mm` is opened again and Restore is chosen
- **THEN** the map shows the edits as unsaved and `Plan.mm` is unchanged until it is saved

#### Scenario: The map file changed too
- **WHEN** the copy is restored and the map file was changed by another application since the edits were begun
- **THEN** the application asks which one to keep before the file is overwritten

#### Scenario: Discarding the copy
- **WHEN** Discard is chosen
- **THEN** the map is shown as it is in its file, and opening it again asks nothing

#### Scenario: Leaving the question open
- **WHEN** the application is closed while it asks whether to restore a copy
- **THEN** the next time the map is opened it asks again

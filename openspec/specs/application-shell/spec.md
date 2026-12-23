# application-shell Specification

## Purpose
The application as a standalone Windows program: starting it, opening and saving maps, the menus and shortcuts, the dialogs, and the per-user settings.

## Requirements

### Requirement: Standalone Windows executable
The application SHALL be a single Windows executable that needs no installer, runtime, Freeplane or Java, with everything (including the search dictionary) embedded. It SHALL show no console window and SHALL carry the application icon in the executable and on its window.

#### Scenario: First run
- **WHEN** the executable is copied to a machine and started
- **THEN** it runs without installing anything else

### Requirement: Opening maps
On start the application SHALL open the map given as the first command-line argument (so `.mm` files can be opened with it from Explorer), else the last opened map if it still exists, else show a welcome screen with Open and New. File → Open SHALL pick a `.mm` file; File → New SHALL create a map with `config > docDirPath > docs` and `ToDo` nodes. A map opens with the default filter (see map-filter) and the root centered, unless its last view is restored (see Restoring the view).

#### Scenario: Restart
- **WHEN** the application is closed with a map open and started again without arguments
- **THEN** the same map is opened

#### Scenario: New map
- **WHEN** File → New is chosen
- **THEN** the new map has `config > docDirPath` with the single child `docs` and a `ToDo` node, and no absolute path

### Requirement: Opening Markdown files with File → Open
File → Open in the map window SHALL also offer `.md` files: a chosen Markdown file SHALL open in an editor window, in the built-in editor whatever Use Built-in Editor says, and the open map SHALL stay as it is.

#### Scenario: Opening a Markdown file with File → Open
- **WHEN** a map with unsaved changes is open, File → Open is chosen, Don't Save is answered and `Notes.md` is chosen in the file dialog
- **THEN** `Notes.md` opens in an editor window, and the map is still shown with its unsaved changes

#### Scenario: Choosing a Markdown file with the built-in editor turned off
- **WHEN** Use Built-in Editor is unchecked and `Notes.md` is chosen in File → Open
- **THEN** `Notes.md` opens in an editor window of the application, not with the default application

### Requirement: Restoring the view
A map opened again SHALL be shown with the zoom level, scroll position and selected nodes it was last shown with, remembered when the application exits, when another map takes its place, and when the map is saved. Selected nodes that no longer exist SHALL be left out (the root is selected if none is left).

#### Scenario: Restart keeps the view
- **WHEN** the map is zoomed to 150%, scrolled, a node is selected, and the application is closed and started again
- **THEN** the map is shown at 150% at the same scroll position with the same node selected

#### Scenario: Selected node gone
- **WHEN** the node selected when the map was last shown no longer exists in the map file
- **THEN** the map opens with the root selected

### Requirement: Saving and unsaved changes
The map SHALL be written only when saved: Ctrl+S (Save As for a new map) or Ctrl+Shift+S. The window title SHALL show the map name with `*` while there are unsaved changes. Creating or opening another map, or closing the window, with unsaved changes SHALL ask whether to save, discard or cancel, and SHALL go on once the map is saved, also after Save As for a new map.

Undo and Redo SHALL keep the map file chosen by the most recent successful Save As, including the first save of an untitled map.

#### Scenario: Closing with unsaved changes
- **WHEN** the window is closed with unsaved changes and Cancel is chosen
- **THEN** the application stays open with the changes

#### Scenario: Saving a new map before creating another
- **WHEN** a map that has never been saved has changes, New is chosen, Save is answered and a file is chosen in Save As
- **THEN** the map is written to that file and the new map is shown

#### Scenario: Save As cancelled
- **WHEN** a map that has never been saved has changes, the window is closed, Save is answered and Save As is cancelled
- **THEN** the application stays open with the changes

#### Scenario: Undo and save a copy
- **WHEN** a user makes two edits to `Original.mm`, saves it as `Copy.mm`, then presses Ctrl+Z and Ctrl+S
- **THEN** `Copy.mm` contains only the first edit and `Original.mm` retains its contents from before the edits

#### Scenario: Redo after the first save
- **WHEN** a user undoes an edit to an untitled map, saves it as `Plan.mm`, then presses Ctrl+Y and Ctrl+S
- **THEN** `Plan.mm` contains the redone edit and stays open under that name

### Requirement: Menus and shortcuts
The map window's menu bar SHALL offer File, Edit, View, PKM, Task and Help menus listing every command with its shortcut when one is assigned; in every window, the menu names SHALL be evenly spaced. The PKM commands SHALL keep the add-on's function-key assignments (F1 Open, F2 Edit, F3 Fold One Level, F4 Unfold One Level, F5 Filter, F6 Search, F7 Toggle Checkmark, F8 Add to ToDo, F9 New Page, F10 New Directory, F11 Delete, F12 Update Next Steps and Search Index).

#### Scenario: Even spacing
- **WHEN** the menu bar of the map window or of an editor window is shown
- **THEN** the gap between each two neighbouring menu names is the same, whatever their lengths

### Requirement: Application version information
The map window SHALL offer About Mind PKM... in its Help menu, including when no map is open. Choosing the command SHALL show a modal dialog with the application name and the version of the running build. OK, Enter and Esc SHALL dismiss the dialog.

#### Scenario: Viewing the application version
- **WHEN** the user chooses Help → About Mind PKM... with a map open
- **THEN** the dialog shows Mind PKM and the running version
- **AND** dismissing the dialog returns to the same map

#### Scenario: Viewing the version from the welcome screen
- **WHEN** the user chooses Help → About Mind PKM... on the welcome screen
- **THEN** the dialog shows Mind PKM and the running version

### Requirement: Ctrl shortcuts for PKM commands
Some PKM commands SHALL also be reachable by Ctrl shortcuts: Ctrl+O (Open), Ctrl+Shift+F (Filter), Ctrl+F (Search), Ctrl+N (New Page) and Ctrl+Shift+N (New Directory). File → New and File → Open SHALL have no shortcut.

#### Scenario: Ctrl+O opens the page
- **WHEN** Ctrl+O is pressed with a page node selected
- **THEN** the page is opened as with F1

#### Scenario: Ctrl+N creates a page
- **WHEN** Ctrl+N is pressed with a node selected
- **THEN** the New Page command runs as with F9

#### Scenario: Map commands have no Ctrl+N
- **WHEN** the File menu is opened
- **THEN** New and Open are listed without a shortcut

### Requirement: Dialogs
Errors, confirmations and text input SHALL be shown as modal dialogs inside the window (for editor windows, see page-editor); several messages SHALL be shown one after another. Enter SHALL confirm and Esc SHALL cancel, also while a dialog's text box has the keyboard. The text of a node is no dialog input: it is edited in the node (see mindmap-editing, In-place text editing).

#### Scenario: Errors for several nodes
- **WHEN** New Page fails for two selected nodes
- **THEN** two error messages are shown one after the other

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

### Requirement: View kept
The settings SHALL also hold whether the map or the Tasks view was last shown and the Tasks view's zoom, and the next start SHALL show the same. A list chosen in an earlier version SHALL be ignored.

#### Scenario: Tasks view kept
- **WHEN** the application is closed with the Tasks view shown and started again
- **THEN** the map opens in the Tasks view

#### Scenario: Tasks zoom kept
- **WHEN** the Tasks view is zoomed to 150% and the application is closed and started again
- **THEN** the Tasks view is shown at 150%

#### Scenario: Setting of an earlier version
- **WHEN** the settings still hold the list `task_list=all` and the application is started
- **THEN** it starts normally, and the Tasks view shows its one list

### Requirement: Arrow pointer
The mouse pointer SHALL be the normal arrow everywhere in every window of the application - over the map and its nodes, the editor's text, buttons, menus, text boxes and open drop-down lists - and SHALL NOT change shape while dragging the map.

#### Scenario: Pointer over a node
- **WHEN** the pointer is moved over a node or a button
- **THEN** it stays the normal arrow

#### Scenario: Pointer over a text box
- **WHEN** the pointer is moved over the search keyword box
- **THEN** it stays the normal arrow

#### Scenario: Pointer over a page's text
- **WHEN** the pointer is moved over the text of a page in an editor window
- **THEN** it stays the normal arrow

### Requirement: Application name
The application SHALL be named Mind PKM: the window title SHALL end with "Mind PKM", the welcome screen SHALL show it, and the executable SHALL be `mind-pkm.exe`.

#### Scenario: Window title
- **WHEN** the map `notes.mm` is open without unsaved changes
- **THEN** the window title is `notes.mm - Mind PKM`

### Requirement: Restoring the window
The application SHALL open its window with the size, position and maximized state it had when it last exited; without a remembered window it SHALL open at 1280×800. A window that was maximized SHALL open maximized and return to the size and position it had before being maximized when it is restored. The size and position of a minimized window SHALL NOT be remembered.

#### Scenario: Restart keeps the window
- **WHEN** the window is resized to 900×600, moved, and the application is closed and started again
- **THEN** the window opens at 900×600 at the same position

#### Scenario: Restart while maximized
- **WHEN** the application is closed while its window is maximized and started again
- **THEN** the window opens maximized, and restoring it returns to the size and position it had before being maximized

### Requirement: Map window and editor windows
The application SHALL have at most one map window and any number of editor windows. Closing the map window (or File → Exit) SHALL end the application, closing every editor window; closing an editor window SHALL close only that window. When the application runs without a map window (see Starting with a Markdown file), closing its last editor window SHALL end the application.

#### Scenario: Closing the map window
- **WHEN** two pages are open in editor windows without unsaved changes and the map window is closed
- **THEN** the application ends and both editor windows close

#### Scenario: Closing the last editor window without a map window
- **WHEN** the application was started with `Notes.md`, `Other.md` was opened from it, and both editor windows are closed
- **THEN** the application ends when the second window closes, and not before

### Requirement: Starting with a Markdown file
When the first command-line argument is a `.md` file (for example a Markdown file opened with the application from Explorer), the application SHALL open that file in an editor window and SHALL NOT open the map window, in the built-in editor whatever Use Built-in Editor says. The last opened map and the remembered map window SHALL stay as they were. When the file cannot be opened, the application SHALL start as it does without arguments and show the error in the map window.

#### Scenario: Opening a Markdown file from Explorer
- **WHEN** the application is started with `C:\notes\Notes.md` as its argument
- **THEN** `Notes.md` is shown in an editor window and no map window opens

#### Scenario: The last map is kept
- **WHEN** the application is started with `Notes.md`, its editor window is closed, and the application is started again without arguments
- **THEN** the map opened last before is opened, in its window as it was then

#### Scenario: Built-in editor turned off
- **WHEN** Use Built-in Editor is unchecked and the application is started with `Notes.md`
- **THEN** `Notes.md` opens in an editor window of the application, not with the default application

#### Scenario: A file that cannot be opened
- **WHEN** the application is started with a `.md` file that does not exist
- **THEN** the map window opens as at a start without arguments and shows an error naming the file

### Requirement: Exiting with unsaved pages
Ending the application while editor windows have unsaved changes SHALL ask, after any question about the map, whether to save them, naming the pages: Save saves every changed page and ends the application (unless a page cannot be saved, which is reported), Don't Save ends it discarding the changes, Cancel keeps the application open.

#### Scenario: Cancelling the exit
- **WHEN** a page has unsaved changes, the map window is closed and Cancel is chosen
- **THEN** the application stays open with the page's changes

#### Scenario: Saving on exit
- **WHEN** two pages have unsaved changes, the map window is closed and Save is chosen
- **THEN** both pages are written and the application ends

#### Scenario: Cancelling the exit after discarding the map's changes
- **WHEN** the map and a page have unsaved changes, the map window is closed, Don't Save is answered for the map and Cancel for the pages
- **THEN** the application stays open, the map is still shown as having unsaved changes and closing the window again asks about the map

### Requirement: Status bar messages
Messages in the status bar of the map window and of an editor window, such as `saved <file name>` or `2 replaced`, SHALL name a file by its name only, SHALL be cut off rather than drawn over the rest of the status bar (in an editor, the word and character counts), and SHALL disappear after about ten seconds - in an editor window also with the next edit of the page.

#### Scenario: Saving the map
- **WHEN** the map `notes.mm` is saved with Ctrl+S
- **THEN** the status bar shows `saved notes.mm`, and some ten seconds later no message

#### Scenario: Saving a page with a long path
- **WHEN** a page deep in the document directory is saved with Ctrl+S
- **THEN** the editor's status bar shows `saved <page>.md` without overlapping the counts

#### Scenario: Editing after saving
- **WHEN** a page is saved and a character is typed
- **THEN** the saved message is gone

### Requirement: Error log
When the application crashes (a panic on any thread), fails to start or run, or fails to update the search index, it SHALL append an entry with the time, the application version and the details to the file `mind-pkm-error.log` in the folder of the executable, or in the system's temporary folder if the executable's folder cannot be written to. Writing the log SHALL never itself show an error or stop the application.

#### Scenario: A crash
- **WHEN** the application panics
- **THEN** `mind-pkm-error.log` next to the executable gets an entry with the panic's message and location

#### Scenario: Folder not writable
- **WHEN** the folder of the executable cannot be written to and the application crashes
- **THEN** the entry is written to `mind-pkm-error.log` in the system's temporary folder

#### Scenario: Search index update fails
- **WHEN** updating the search index fails
- **THEN** the log gets an entry with the error's details, and the status bar shows `search index update failed (see error log)` without them

### Requirement: Size of the error log
The error log file SHALL be created by the first entry only. Once it is larger than 1 MiB, the next entry SHALL keep it as `mind-pkm-error.log.old` (replacing an older one) and start a new `mind-pkm-error.log`.

#### Scenario: No errors
- **WHEN** the application runs without any of these errors
- **THEN** no log file is created

#### Scenario: Large log
- **WHEN** an error occurs while `mind-pkm-error.log` is larger than 1 MiB
- **THEN** it is kept as `mind-pkm-error.log.old` and the entry starts a new `mind-pkm-error.log`

### Requirement: Context menus
A right-click menu, in the map window or an editor window, SHALL open at the pointer, moved inside the window when it would not fit. Each item SHALL show the shortcut of its command, if it has one, and run the command as the menu bar does. The menu SHALL close when an item is chosen, when the pointer is pressed beside it, or with Esc, which then does nothing else.

#### Scenario: Near the window's edge
- **WHEN** a node near the bottom right corner of the window is right-clicked
- **THEN** the menu opens above and to the left of the pointer, entirely inside the window

#### Scenario: Closing with Esc
- **WHEN** a context menu of the map is open and Esc is pressed
- **THEN** the menu closes and the view is not centered on the selected node

#### Scenario: Pressing beside the menu
- **WHEN** a context menu is open and the pointer is pressed outside it
- **THEN** the menu closes and no command runs

### Requirement: Minimum map window height
The map window SHALL have a minimum height that leaves room for the search panel at its minimum height, the menu and status bars, and a usable map area. A remembered window height below this minimum SHALL be raised to the minimum when restored.

#### Scenario: Resizing a short window
- **WHEN** the map window is resized shorter with the search panel open
- **THEN** resizing stops while the panel controls and a map area remain visible

#### Scenario: Restoring an older small window
- **WHEN** a remembered map window height is below the minimum
- **THEN** the map window opens at the minimum height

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

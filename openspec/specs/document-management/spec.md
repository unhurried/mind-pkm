# document-management Specification

## Purpose
Keeping mind map nodes and the files of the document directory in step: the conventions linking page and directory nodes to Markdown files and directories, and the PKM commands that open, create, rename and delete them.

## Requirements

### Requirement: Document directory
The document directory SHALL be read from the map: the text of the first child of `root > config > docDirPath` (a relative path is taken relative to the map file). Commands that need it SHALL report `config node is missing.`, `docDirPath node is missing.` or `document directory is missing.` when the respective part is absent.

#### Scenario: Directory does not exist
- **WHEN** docDirPath names a directory that does not exist and a PKM command needing it is run
- **THEN** the message `document directory is missing.` is shown and nothing changes

### Requirement: Page and directory nodes
A node SHALL be a page node when it links (directly, or through a node link) the existing file `<docDir>/<text>.md`, and a directory node when it links the existing directory `<docDir>/<text>/`, as long as that file or directory lies inside the document directory and is not the document directory itself. A page's attachments SHALL live in `<docDir>/<text>.assets/`. Pages SHALL be read and written as UTF-8 with a byte-order mark.

#### Scenario: Node linking a missing file
- **WHEN** a node `Plan` links `<docDir>/Plan.md` but the file does not exist
- **THEN** the node is neither a page nor a directory node

#### Scenario: Node resolving to the document directory
- **WHEN** a node whose text is empty or `.` links the document directory
- **THEN** the node is neither a page nor a directory node

### Requirement: Page and directory names
New Page, New Directory and Edit (F2) SHALL reject a page or directory name that is empty or blank, is `.` or `..`, contains a control character or any of `\ / : * ? " < > |`, or is a Windows device name (`CON`, `PRN`, `AUX`, `NUL`, `COM1`-`COM9`, `LPT1`-`LPT9`, in any case, also followed by an extension). A directory name ending with a dot or a space SHALL be rejected as well.

#### Scenario: Device name
- **WHEN** New Page is run on a node `aux`
- **THEN** `page name includes invalid characters` is shown and no file is created

#### Scenario: Directory name ending with a dot
- **WHEN** New Directory is run on a node `Plan.`
- **THEN** `directory name includes invalid characters` is shown and no directory is created

#### Scenario: Page name ending with a dot
- **WHEN** New Page is run on a node `Mr.`
- **THEN** `Mr..md` is created and the node links it

### Requirement: Choosing the page editor
The PKM menu SHALL offer Use Built-in Editor, checked by default and remembered across starts. While it is checked, Markdown (`.md`) files opened from the map window - by Open (F1), New Page (F9), link markers and search results - SHALL open in the built-in editor; while it is unchecked, with the default application.

#### Scenario: Back to the default application
- **WHEN** Use Built-in Editor is unchecked and F1 is pressed on a page node
- **THEN** the page opens with the default application, also after a restart

### Requirement: Open (F1)
Open SHALL open the file of every selected page node in the page editor (see Choosing the page editor) and the directory of every selected directory node with the default application, skipping other nodes.

#### Scenario: Mixed selection
- **WHEN** a page node and a plain node are selected and F1 is pressed
- **THEN** only the page's `.md` file is opened, in an editor window

#### Scenario: Directory node
- **WHEN** a directory node is selected and F1 is pressed
- **THEN** the directory opens in Explorer

### Requirement: Open Externally
The PKM menu SHALL offer Open Externally (without a shortcut), which opens the files of the selected page nodes and the directories of the selected directory nodes with the default application, skipping other nodes, whatever editor Open uses.

#### Scenario: Page in the default application
- **WHEN** a page node is selected and Open Externally is chosen
- **THEN** its `.md` file opens in the application Windows associates with `.md`

### Requirement: Edit (F2) renames pages and directories
Edit on a page or directory node SHALL ask for a new name and rename the page file and its assets directory (if any), or the directory, together with the node text and link. For a page it SHALL also update links to the page and its assets and standalone mentions of their filenames, preserving references to other files.

#### Scenario: Renaming a page
- **WHEN** page node `C++ Memo` (with `C++ Memo.assets/`) is renamed to `Rust Memo`
- **THEN** the files become `Rust Memo.md` and `Rust Memo.assets/`, `[assets](C++ Memo.assets)` in the page becomes `[assets](Rust Memo.assets)`, and the ToDo item `step (C++ Memo)` becomes `step (Rust Memo)` linking the new file

#### Scenario: Other filenames contain the old name
- **WHEN** `Note.md` contains a self-link and links to `OtherNote.md` and `OtherNote.assets/photo.png`, and the page is renamed to `Memo`
- **THEN** the self-link points to `Memo.md` and the other links keep their original destinations

#### Scenario: Renaming a page with a past-due step
- **WHEN** Past Due holds `24/05/09 pay the bill (Task)` linking `Task.md` and page node `Task` is renamed to `Chores`
- **THEN** Past Due holds `24/05/09 pay the bill (Chores)` linking `Chores.md`, without waiting for the next refresh

#### Scenario: A task page in ToDo
- **WHEN** ToDo has a child `T` linking `T.md` and page node `T` is renamed to `T2`
- **THEN** that child is named `T2` and links `T2.md`

### Requirement: Edit (F2) updates the ToDo copies of a renamed page
Renaming a page SHALL update the ToDo items copied from it - the direct children of `root > ToDo` and the items of `ToDo > Due Today` and `ToDo > Past Due` - and a ToDo child named like the page, to name and link the renamed page.

#### Scenario: A task page in ToDo
- **WHEN** the task page `T` has a child of ToDo named `T` linking it and is renamed to `T2`
- **THEN** the child is named `T2` and links `T2.md`

### Requirement: Edit (F2) refuses unsafe renames
Edit SHALL refuse an invalid page or directory name, a target page, assets directory or directory that already exists, and a multi-selection (`select a single node to edit.`), changing nothing. A failed page rename SHALL leave the page content, page and assets names, and map links as they were.

#### Scenario: Page is read-only
- **WHEN** the page file is read-only and the containing directory permits renames
- **THEN** the operation reports an error and the page, assets and map keep their original names and contents

#### Scenario: Target exists
- **WHEN** a page is renamed to the name of another existing page
- **THEN** `new page file already exists.` is shown and nothing changes

#### Scenario: Invalid name
- **WHEN** a page is renamed to `..`
- **THEN** `new name includes invalid characters` is shown and nothing changes

### Requirement: Edit (F2) on other nodes
Edit on a node that is neither a page nor a directory node SHALL edit its text in the node on the map (see mindmap-editing, In-place text editing); double-clicking a node SHALL do the same as Edit.

#### Scenario: Plain node
- **WHEN** F2 is pressed on a node without a link and a new text is entered in the node
- **THEN** only the node's text changes

#### Scenario: Double-clicking a page node
- **WHEN** a node that links a page is double-clicked
- **THEN** the dialog asking for a new name is shown, as with F2

### Requirement: New Page (F9)
New Page SHALL, for each selected node, create `<docDir>/<text>.md` from the built-in page template (substituting `${today}` with today's date as `yy/MM/dd`), create the empty `<text>.assets/` directory, link the node to the page and open the page as Open (F1) does. When the page already exists it SHALL only link the node and report `page file already exists.`; when the assets directory already exists it SHALL report it and create nothing.

#### Scenario: New page
- **WHEN** node `Weekly Review` is selected and F9 is pressed on 2024-05-10
- **THEN** `Weekly Review.md` is created starting with `## Contents` and `### Next Steps` (no link to its assets directory) and without a `## Journal` chapter or a dated chapter, `Weekly Review.assets/` exists, the node links the page, and the page opens in an editor window

### Requirement: New Directory (F10)
New Directory SHALL, for each selected node, create `<docDir>/<text>/`, link the node to it and open it, and report `directory already exists.` when it exists.

#### Scenario: New directory
- **WHEN** node `Projects` is selected and F10 is pressed
- **THEN** `<docDir>/Projects/` is created and the node links it

### Requirement: Delete (F11)
Delete (F11 or the Delete key) SHALL delete the selected nodes after one confirmation listing them all; with Ctrl held (Ctrl+F11, Ctrl+Delete) it SHALL delete them without the confirmation. A selected node under another selected node SHALL go with that node, and the root SHALL never be deleted. A node that is neither a page nor a directory node SHALL be deleted without touching files.

#### Scenario: Two targets
- **WHEN** page `P` and directory `D` are selected and F11 is confirmed
- **THEN** the question lists `"P"` and `directory "D"`, and afterwards `P.md`, `P.assets/`, `D/` and both nodes are gone

#### Scenario: A plain node
- **WHEN** a node that links no page or directory is selected and Delete is pressed
- **THEN** the question names it as a node, and once confirmed the node is gone and no file is touched

#### Scenario: Ctrl skips the question
- **WHEN** Ctrl+Delete (or Ctrl+F11) is pressed with page `P` selected
- **THEN** no confirmation is shown and `P.md`, `P.assets/` and the node are gone

#### Scenario: Root selected
- **WHEN** only the root is selected and Delete or Ctrl+Delete is pressed
- **THEN** nothing is asked and nothing is deleted

### Requirement: Deleted files go to the Recycle Bin
Delete SHALL delete the files of page and directory nodes with them - a page with its assets directory, a directory with its contents - by moving them to the Recycle Bin (the platform's trash), so that they can be restored from there. A page or directory whose files cannot be deleted SHALL keep its node and be reported.

#### Scenario: Restoring a deleted page
- **WHEN** page `P` with `P.assets/` is deleted with F11
- **THEN** `P.md` and `P.assets/` are in the Recycle Bin and can be restored from there

#### Scenario: Files that cannot be deleted
- **WHEN** F11 is confirmed for page `P` and its files cannot be moved to the Recycle Bin
- **THEN** `failed to delete page: P` is shown, and the node `P` and its files stay

### Requirement: Deletion stays inside the document directory
Delete SHALL never remove the document directory itself, nor any file or directory outside it, whatever the texts and links of the selected nodes are.

#### Scenario: Node linking the document directory
- **WHEN** a node whose text is empty links the document directory and Delete is pressed on it
- **THEN** the node is deleted as a plain node and no file or directory is removed

#### Scenario: Node linking the parent of the document directory
- **WHEN** a node `..` links the directory containing the document directory and Delete is pressed on it
- **THEN** the node is deleted as a plain node and no file or directory is removed

### Requirement: Add Assets
Add Assets SHALL create the selected page's assets directory and insert `[assets](<name>.assets)` and a blank line at the top of the page. It SHALL refuse a multi-selection, a node that is not a page, and an existing assets directory.

#### Scenario: Adding assets
- **WHEN** Add Assets runs on page `P` whose text is `body`
- **THEN** `P.assets/` exists and the page reads `[assets](P.assets)`, a blank line, `body`

### Requirement: Find Unlinked
Find Unlinked SHALL rebuild `root > unlinked` (created on the right when missing) with three category nodes - `page`, `directory`, `asset` - listing the `.md` files and directories directly in the document directory that no node links, and the `.assets` directories whose page no longer exists, each entry linking its file. Directories whose name starts with a dot (the search index, `.claude`) SHALL never be listed, and links held by the previous `unlinked` subtree SHALL not count as links.

#### Scenario: Running twice
- **WHEN** Find Unlinked is run twice in a row
- **THEN** the second run lists the same entries as the first

### Requirement: PKM file boundaries
PKM page and directory operations SHALL reject paths below the document directory that traverse symbolic links or Windows reparse points. New Page SHALL publish a page only if its file name is unoccupied. Add Assets SHALL stage its replacement page before updating the file.

#### Scenario: Linked page in the document directory
- **WHEN** a page filename in the document directory is a filesystem link
- **THEN** PKM commands do not treat it as a managed page or modify the linked file

#### Scenario: New page at an occupied link
- **WHEN** New Page finds a filesystem link at the destination, even if its target does not exist
- **THEN** the operation fails without creating a page or assets folder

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

### Requirement: Add / Update CLAUDE.md
The PKM menu SHALL offer Add / Update CLAUDE.md (without a shortcut), in the map and in the Tasks view, which writes the application's standard files for AI agents to the document directory: `CLAUDE.md` directly in it, and the skill of `agent-skill`. It SHALL report the document directory's errors like other PKM commands and, when files are written, tell so in the status bar.

#### Scenario: No CLAUDE.md yet
- **WHEN** the document directory has neither `CLAUDE.md` nor the skill and Add / Update CLAUDE.md is run
- **THEN** all files are created with the standard text, without a question, and the status bar says what was added

#### Scenario: Document directory is missing
- **WHEN** docDirPath names a directory that does not exist and Add / Update CLAUDE.md is run
- **THEN** the message `document directory is missing.` is shown and nothing is written

#### Scenario: In the Tasks view
- **WHEN** the Tasks view is shown and PKM > Add / Update CLAUDE.md is chosen
- **THEN** the command runs as in the map

#### Scenario: Only the skill is missing
- **WHEN** `CLAUDE.md` holds the standard text, the skill is missing and Add / Update CLAUDE.md is run
- **THEN** the skill is written without a question

### Requirement: Replacing an existing CLAUDE.md
When a file to be written exists with other content, Add / Update CLAUDE.md SHALL ask whether to replace it, naming what is replaced (`CLAUDE.md`, the skill or both) and saying that changes made to it will be lost. Yes SHALL write all files that differ or are missing; No or Esc SHALL write nothing. If the place of a file is taken by a directory, the command SHALL show an error and change nothing.

#### Scenario: Replacing
- **WHEN** `CLAUDE.md` holds other text and Add / Update CLAUDE.md is run and Yes is chosen
- **THEN** the file holds exactly the standard text and the status bar says it was updated

#### Scenario: Declining
- **WHEN** `CLAUDE.md` holds other text and Add / Update CLAUDE.md is run and No is chosen
- **THEN** the file is unchanged and a missing skill is not written

#### Scenario: Up to date
- **WHEN** all files already hold exactly the standard text
- **THEN** the command writes nothing and says that they are up to date, without a question

#### Scenario: A directory named CLAUDE.md
- **WHEN** `<docDir>/CLAUDE.md` is a directory
- **THEN** an error message is shown and the directory is unchanged

### Requirement: Content of the standard CLAUDE.md
The standard `CLAUDE.md` SHALL be UTF-8 without a byte-order mark and with LF line endings, and SHALL give an agent what it needs to work on a document directory: the layout (pages, `.assets` directories, directories, the generated search index), the page format, how the map links pages, directories and tasks, and the rules for editing them without breaking the map, the pages' bytes or the links. It SHALL hold nothing specific to one user or machine, such as a name, a path or a language.

#### Scenario: Written form
- **WHEN** Add / Update CLAUDE.md has written the file
- **THEN** the file's bytes are the standard text, do not start with a byte-order mark and contain no carriage return

#### Scenario: Nothing personal
- **WHEN** the standard text is searched for absolute paths and drive letters
- **THEN** it holds none

### Requirement: Add / Update CLAUDE.md stays in the document directory
Add / Update CLAUDE.md SHALL touch nothing but its own files, `CLAUDE.md` and those of `.claude/skills/mind-pkm/`, whatever the map holds. It SHALL never write through a link or shortcut to a file outside the document directory: a link in place of a file is replaced, and a link in place of a directory on the way is an error that changes nothing.

#### Scenario: A link named CLAUDE.md
- **WHEN** `<docDir>/CLAUDE.md` is a symbolic link to a file outside the document directory and the replacement is confirmed
- **THEN** the link is replaced by a file with the standard text and the file it pointed to is unchanged

#### Scenario: A linked .claude directory
- **WHEN** `<docDir>/.claude` is a symbolic link to a directory elsewhere and Add / Update CLAUDE.md is run
- **THEN** an error message is shown and nothing is written, neither there nor in the document directory

### Requirement: Skill in the standard CLAUDE.md
The standard `CLAUDE.md` SHALL point an agent to the script of the skill `mind-pkm` for searching, listing tasks and adding a ToDo item, so that agents that do not load skills find it too.

#### Scenario: An agent looks for a note
- **WHEN** an agent reads the standard `CLAUDE.md`
- **THEN** it finds the command that searches the documents

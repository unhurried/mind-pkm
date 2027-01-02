# Mind PKM

Mind PKM (formerly Freeplane PKM) is a personal knowledge management (PKM) application built around a mind map. It started as a set of [Freeplane](https://freeplane.org/) add-on scripts ([unhurried/freeplane-pkm](https://github.com/unhurried/freeplane-pkm)); this is the same system rebuilt as a standalone Windows application in Rust with [iced](https://iced.rs/), so Freeplane (and Java) are no longer needed.

It reads and writes the same files as the add-on: your Freeplane `.mm` map and the document directory of Markdown pages, directories and attachments stay exactly as they are, and the map can still be opened in Freeplane at any time.

### Key Features

- **Mind Map Editing**: View and edit Freeplane `.mm` maps - nodes, folding, icons, links, undo/redo, cut/copy/paste
- **Document Management**: Manage links between mind map nodes and Markdown files/directories
- **Page Editor**: A built-in Markdown editor in the style of Typora - the page rendered block by block and edited in that form, with the Markdown of only the inline element at the cursor shown; tables, images, math, Mermaid diagrams, HTML/PDF export - see [Page Editor](#page-editor) below
- **Full-Text Document Search**: Indexed keyword search across your Markdown, PDF and Office document files, with Japanese morphological analysis - see [Full-Text Document Search](#full-text-document-search) below
- **Mind Map Search and Filtering**: Filter mind map nodes by conditions
- **Task Management**: Collect the tasks written in Markdown files; ToDo items whose task has been removed from its page are dropped automatically. A view of their own lists the tasks, those due by a `yy/MM/dd` date first after ToDo, to complete, reword, date and order them - see [Tasks View](#tasks-view) below

## Installation

1. Download `mind-pkm.exe` from the [latest release](../../releases/latest). Betas of the next version are on the [releases page](../../releases), marked as pre-releases.
2. Run it, and open your map with File → Open. The last opened map is reopened on the next start, with the zoom level, scroll position and selected nodes it was last shown with (remembered per map in `%APPDATA%\mind-pkm\views.txt`), in a window of the size and position it last had (`window=` in `%APPDATA%\mind-pkm\settings.txt`; remove that line if the window ends up off-screen); a map path given on the command line (or opening a `.mm` file with the exe from Explorer) takes precedence, and a `.md` file opens in the page editor alone (see [Opening Markdown Files](#opening-markdown-files)).

The UI uses the Meiryo UI font; where it is missing, the system's fallback fonts are used. Code in pages (code blocks, inline code, keys) is set in BIZ UDGothic, half-width and full-width characters alike, so that Japanese and ASCII line up (a full-width character is two half-width ones wide); where BIZ UDGothic is missing, in Consolas.

There is nothing to install and no runtime to set up: the exe embeds everything, including the Japanese dictionary for the search index.

If the application crashes, fails to start, or fails to update the search index, the details are appended to `mind-pkm-error.log` next to the exe (in the temporary folder if that folder cannot be written to; a log past 1 MiB is kept as `mind-pkm-error.log.old`). The file only exists once an error has happened.

### Opening Markdown Files

Mind PKM is also a Markdown editor on its own. Start it with a `.md` file - on the command line, or from Explorer with right-click → Open with → Choose another app → More apps → Look for another app on this PC → `mind-pkm.exe` (tick "Always use this app" to make it the default for `.md` files). The file opens in an editor window (see [Page Editor](#page-editor)) and no map window opens, whatever PKM → Use Built-in Editor says. The last opened map and the map window's size and position stay as they were for the next start with a map.

From there, File → Open... (Ctrl+Shift+O) and Ctrl+click on a link to another page open more files, each in a window of its own, and closing the last window ends the application. Each file opened from Explorer starts an application of its own. Without a map there is no document directory, so the assets pane doesn't rename or delete files. A file that can't be opened (missing, or not UTF-8) is reported in the map window of an ordinary start instead.

### Code Signing Certificate

`mind-pkm.exe` is signed with a self-signed certificate, `Mind PKM Code Signing` (SHA-1 thumbprint `8A2D49B3A38A3F6933F3367FA23663A694A5C597`, valid until 2036-10-11). Windows doesn't know that certificate, so until you install it the signature shows as untrusted. The certificate, `codesign.cer`, is attached to each release (it is also [`assets/codesign.cer`](assets/codesign.cer) in this repository).

To trust it for the current user only (no administrator rights needed), install it into the current user's **Trusted Root Certification Authorities** and **Trusted Publishers** stores. In PowerShell, in the folder holding `codesign.cer`:

```powershell
Import-Certificate -FilePath .\codesign.cer -CertStoreLocation Cert:\CurrentUser\Root
Import-Certificate -FilePath .\codesign.cer -CertStoreLocation Cert:\CurrentUser\TrustedPublisher
```

Windows asks for confirmation when a root certificate is added: check that the thumbprint shown matches the one above, and answer **Yes**. (`certutil -user -addstore Root codesign.cer` and `certutil -user -addstore TrustedPublisher codesign.cer` do the same from a command prompt.)

Or without a command line: double-click `codesign.cer` → **Install Certificate...** → Store Location **Current User** → **Place all certificates in the following store** → **Browse...** → **Trusted Root Certification Authorities** → **Finish**, and repeat the same with **Trusted Publishers**.

Check the result with `Get-AuthenticodeSignature .\mind-pkm.exe`: its `Status` is `Valid` once the certificate is trusted (the exe's Properties → Digital Signatures tab says "This digital signature is OK" as well). The certificate can't issue other certificates (it is not a CA), so trusting it trusts only what is signed with this certificate. To remove it again:

```powershell
Get-ChildItem Cert:\CurrentUser\Root, Cert:\CurrentUser\TrustedPublisher |
  Where-Object Thumbprint -eq 8A2D49B3A38A3F6933F3367FA23663A694A5C597 | Remove-Item
```

SmartScreen judges downloads by reputation rather than by the certificate, so it may still warn the first time you run a downloaded exe ("More info" → "Run anyway").

## The Map and the Document Directory

The conventions are those of the add-on, unchanged:

- The document directory is read from the map: `root > config > docDirPath > <path>` (an absolute path, or a path relative to the map file, such as `docs`).
- **Page node**: a node whose text is `<name>` and which links `<docDir>/<name>.md`. **Directory node**: links the directory `<docDir>/<name>/`. A page's attachments live in `<docDir>/<name>.assets/`. Pages are UTF-8 with a BOM.
- `root > ToDo` holds the task list, shown in the [Tasks view](#tasks-view). It and what is over (see [Archiving](#archiving-and-finished-tasks)) are hidden on the map by the default filter. Dates are written `yy/MM/dd`.
- The map grows to the right only: every child of the root is shown on the right of it (a node Freeplane placed on the left included), and nodes added, pasted or moved under the root get `POSITION` "right", so Freeplane shows them on the right too.
- Links are written the way Freeplane writes them (relative to the map file), and anything in the map this application doesn't use itself - styles, attributes, rich text, hooks - is kept as it is when the map is saved.
- Supplementary Unicode characters (such as emoji) are saved as UTF-8, so ordinary XML parsers can read them. Existing maps with Freeplane-style surrogate-pair character references can still be opened and are normalized on save. Some Freeplane versions write those nonstandard references again when they save a map.

File → New creates a map skeleton with `config > docDirPath > docs` and `ToDo`. `docs` is relative to the map file: create that folder next to the map after saving it (or edit the child to another path).

To move a PKM folder to another place, keep the map file and its document directory together and use a relative `docDirPath` (for a map made earlier, replace the absolute path in the child of `docDirPath`, e.g. with `docs`): the links in the map are relative to the map file too, so nothing else changes. The original Freeplane add-on may not resolve a relative `docDirPath`, so keep an absolute one for a map that is shared with it.

File → Open opens a map (`.mm`) in place of the open one, or a Markdown file (`.md`) in an editor window of its own (see [Page Editor](#page-editor)), leaving the map as it is.

Help → About Mind PKM... shows the running application's version, including on the welcome screen.

## PKM Commands

The PKM menu holds the commands of the former add-on, with the same function keys (and Ctrl shortcuts as aliases for some):

| Shortcut | Menu entry |
| --- | --- |
| F1 / Ctrl+O | Open |
| F2 | Edit |
| F3 | Fold One Level |
| F4 | Unfold One Level |
| F5 / Ctrl+Shift+F | Filter |
| F6 / Ctrl+F | Search |
| F7 | Toggle Checkmark |
| F8 | Add to ToDo |
| | Archive |
| | Unarchive |
| F9 / Ctrl+N | New Page |
| | New Task Page |
| | Make Task |
| F10 / Ctrl+Shift+N | New Directory |
| F11 / Delete | Delete |
| Ctrl+F11 / Ctrl+Delete | Delete without Confirmation |
| F12 | Update Next Steps and Search Index |
| | Add Assets |
| | Open Assets Directory |
| | Find Unlinked |
| | Add / Update Claude Code Files |
| | Open Externally |
| | Use Built-in Editor |

- **Open**: opens the selected page nodes' `.md` files in the built-in editor (see [Page Editor](#page-editor)) and directory nodes' directories in Explorer.
- **Edit**: renames a page (its `.md` file, its `.assets` directory, the references inside the page, every node that links it and the ToDo items copied from it) or a directory along with the node; any other node just gets its text edited. Pages open in the editor are saved first and stay open under their new name.
- **Fold / Unfold One Level**: folds the deepest unfolded level / unfolds the shallowest folded level under the selected node.
- **Filter**: `a` shows all nodes, `t` the ToDo list, `d` the items due today or overdue, any other text the nodes containing it (case-insensitive); an empty command hides `root > ToDo` and what is archived, done or cancelled (the default). Cancel keeps the current filter.
- **Toggle Checkmark**: toggles Freeplane's checkmark icon.
- **Add to ToDo**: puts the selected [task pages](#task-pages) at the top of `root > ToDo`, as nodes named like the page and linking it. The selection stays; the status bar tells how many were added.
- **New Page**: creates `<docDir>/<text>.md` from the page template and the page's `.assets` directory, links the node to it and opens the page in the editor. The page starts with an empty `## Contents` chapter (a task page has a journal instead, see Task Pages); the assets directory is shown in the assets pane (Ctrl+D). Settings left in `%APPDATA%\freeplane-pkm\` by versions under the former name are still read.
- **New Directory**: creates `<docDir>/<text>/`, links the node to it and opens it.
- **Delete**: deletes the selected nodes, after one confirmation listing them all, and moves the files of page and directory nodes to the Recycle Bin (where they can be restored from); any other node is deleted without touching files. A page or directory whose files can't be moved there keeps its node. It never touches the document directory itself or anything outside it. Open editors of deleted pages are saved first and close.
- **Delete without Confirmation**: Delete, but without the confirmation (hold Ctrl with F11 or Delete).
- **Update Next Steps and Search Index**: reads the list items under each page's `### Next Steps` heading (they are listed in the [Tasks view](#tasks-view), not on the map: the first refresh of a map takes off the copies former versions put below page nodes, but for those with anything below them or set on them), drops the ToDo items whose task is gone from their page, removes the ToDo > Due Today / Past Due nodes former versions made (what was added to them by hand stays), and updates the search index. This also runs automatically every few minutes while the map is being changed.
- **Add Assets**: creates the page's `.assets` directory and links it from the top of the page (an open editor of the page is saved first and shows the link afterwards).
- **Find Unlinked**: lists the pages, directories and orphaned `.assets` directories of the document directory that no node links, under `root > unlinked`. `CLAUDE.md`, `CLAUDE.local.md` and `AGENTS.md` are left out.
- **Add / Update Claude Code Files**: writes Mind PKM's standard files for Claude Code into the document directory: the rules file `.claude/rules/mind-pkm.md` (the layout of the directory, the page format, how the map links pages, directories and tasks, and the rules for editing without breaking them) and the skill `mind-pkm` (see [AI Agents](#ai-agents)). Your `CLAUDE.md` and `AGENTS.md` are never written: Claude Code reads the rules file beside them. Missing files are written at once; different ones are replaced after a question (changes made to them are lost). A `CLAUDE.md` that an earlier version wrote is moved to the Recycle Bin after a question. It works in the Tasks view too.
- **Open Externally**: opens the selected pages (and directories) with the application Windows associates with them, whatever editor Open uses.
- **Use Built-in Editor**: checked by default; unchecked, Open, New Page, search results and link markers open pages with the default application (as versions before 0.12 did). The choice is remembered.

Page and directory names can't be empty, `.` or `..`, contain control characters or `\ / : * ? " < > |`, or be Windows device names (`CON`, `AUX`, `NUL`, `COM1`, ...); directory names can't end with a dot or a space either.

With several nodes selected, Open, Delete and Add to ToDo act on all of them (Delete asks once, listing every target, unless Ctrl is held), Toggle Checkmark, Fold/Unfold, New Page and New Directory run on each, and Edit and Add Assets ask for a single node to be selected.

## Tasks View

The tabs at the right end of the menu bar (or View → Map / Tasks, or Ctrl+T) switch the window between the map and the tasks. Saving, undo, the search panel and the dialogs are the same in both; the view last shown comes back on the next start. A task is either an item under a page's `### Next Steps` heading, or a [task page](#task-pages). They are in one list of four sections, each with its number of tasks and folded or unfolded with a click on its heading:

- **ToDo**: the other children of `root > ToDo`, in the order of the map, which you change with Move.
- **Due Today**, **Past Due**: the Next Steps items dated today, or before today, that are not in ToDo, and the open task pages due then; Past Due lists the newest date first. They are read from the pages, not kept on the map.
- **Others**: the items under the `### Next Steps` heading of every page on the map that is not archived, and the open task pages, that are in none of the sections above: pages in the order of the map, each with its items and then the task pages whose node is below its node, and task pages below no page last. Show Done Tasks lists the finished task pages too.

A task is listed once. A row shows the due date, the text and, at the right end, the name of the page (cut with an ellipsis when it is long; the pointer resting on it shows it whole), but not the child nodes of its node or the notes of its item. Ctrl+wheel, Ctrl++, Ctrl+- and Ctrl+0 (View → Zoom In / Zoom Out / Reset Zoom) zoom the list; its zoom is its own, apart from the map's, and comes back on the next start.

The pages are read again whenever the view is opened, the window gets the keyboard back or a page is saved in the editor; F12 updates the search index as well.

The Task menu, and the menu of a right-click on the tasks, hold:

| Shortcut | Menu entry |
| --- | --- |
| Space | Complete |
| Enter / F1 / Ctrl+O | Open Page |
| | Show in Map |
| Insert | New Task... |
| | New Task Page... |
| | Convert to Task Page... |
| | New Task in Page... |
| | Cancel Task |
| | Archive Task |
| F2 / Ctrl+E | Edit Task... |
| Ctrl+D | Due Date... |
| | Move to Top |
| Ctrl+Up | Move Up |
| Ctrl+Down | Move Down |
| F8 | Add to ToDo |
| F11 / Delete | Remove from ToDo |
| | Show Done Tasks |
| | Fold All |
| | Unfold All |

- **Complete** (also a click on the check box): deletes the task's line from its page's Next Steps and the task from the lists and ToDo. Notes below the line are shown first and deleted with it after Yes. A task without a page is deleted from ToDo only. A task page is marked done instead (its page and node stay), after asking when tasks below it are still open; Complete on a done or cancelled task page opens it again.
- **Cancel Task**: marks a task page cancelled, as Complete marks it done.
- **New Task Page**, **Convert to Task Page**: make a [task page](#task-pages) below the page of the selected task in Others (otherwise at the top of ToDo), or of the selected item, which is taken out of its page with its date and notes.
- **Open Page** (also a double-click on the task or a click on the page's name), **Show in Map**: opens the task's page; switches to the map with the page's node selected.
- **New Task**: a [task page](#task-pages) named after the text you enter, at the top of ToDo. A leading `yy/MM/dd` becomes its `due` date; characters a file name cannot have become spaces, and the full text is then kept in front of the Journal. The page is not opened (`Enter` opens it). **New Task in Page**: an item at the top of the Next Steps of the selected item's page.
- **Edit Task**, **Due Date**: change the text, or the `yy/MM/dd` date in front of it, in the page and on the map. An empty date removes it. For a task page, Edit Task renames the page (as Edit does on the map) and Due Date writes `due:` in its front matter.
- **Move** (also dragging): orders the section ToDo, which is the order of the nodes on the map.
- **Add to ToDo**, **Remove from ToDo**: put tasks of pages at the top of ToDo; take tasks out of it, leaving their pages as they are. A task page never loses its last node: one with no node but in ToDo moves below `root > Tasks`.

Ctrl+Click and Shift+Click select several tasks; Up, Down, Home and End move the selection, with Shift extending it.

Changes to a page are saved at once, unlike those to the map, and touch nothing but the lines of the task. Ctrl+Z takes back either in one step: a completed task returns to its place in the page and in ToDo, also when the page was edited elsewhere meanwhile. Unsaved changes in an editor window of the page are saved first.

## Task Pages

A task page is a page whose front matter has a `status`:

```
---
status: open        # open / done / cancelled
due: 26/12/20       # optional, yy/MM/dd
done: 26/12/25      # when it was completed or cancelled; set by the app
---
## Journal

### 26/12/20

* 
```

Make one with **PKM → New Task Page** (like New Page, with the front matter in front of a template that has a `## Journal` chapter with today's date chapter, `yy/MM/dd`, and no `## Contents`), **PKM → Make Task** (adds the front matter to the selected pages) or the Tasks view's New Task, New Task Page and Convert to Task Page. A task page made without a parent page has its node below `root > Tasks`, and another in ToDo while it is there. A page stays a task page; a task page below a page node (any node, also of another task page) is listed with that page's tasks, so tasks of any depth can be kept. Completing, cancelling and dating a task page write its front matter and nothing else; everything else in the page, also other keys, comments and line endings, stays as it is. Pages written by hand are task pages as soon as they have a `status` (any other value than `done` and `cancelled` counts as open).

Opening a task page in the editor makes its journal ready for the day: the date chapter (`### yy/MM/dd`) of days before today that are empty (blank or an empty list item) are deleted, and a chapter for today is added at the top of `## Journal` (the chapter is made at the end of a page that has none). The page file is written when that changed it, keeping its byte-order mark and line endings.

## Archiving and finished tasks

What is over leaves the map without being deleted: **archived** pages and nodes, and **done** or **cancelled** task pages, each with what is below it. **View → Show Archived & Done** (`Ctrl+H`) shows them again, muted, with `▣`, `✔` or `✘`; it is off when a map is opened, and going to a hidden node from the search panel or with Show in Map turns it on. An open task page that is not archived stays in sight also below what is over.

- **Archive** (PKM menu, a node's right-click menu; **Archive Task** in the Tasks view) writes `archived: yy/MM/dd` in the front matter of a page node's page; a node without a page gets the Freeplane attribute `archived`. It asks first when open tasks are below. `status` stays as it is: an archived open task is on hold, and Unarchive brings it back.
- **Unarchive** takes the mark off (turn Show Archived & Done on to select the node).
- The Tasks view lists nothing of archived pages, also no due items.
- A node named `archive`, the way of former versions, still hides everything below it. **Migrate → Convert archive Folders** marks what those folders hold, moves it to their places and deletes them; a folder with a link, a note or an icon of its own (a directory of old files, say) is only marked and stays. It asks first, with the numbers; `Ctrl+Z` takes it back.

## Editing the Map

| Shortcut | Action |
| --- | --- |
| Click / Ctrl+Click / Shift+Click | Select a node / toggle it in the selection / select the nodes from the last clicked one to it (the siblings between, else the shown nodes between in outline order) |
| Right-click | A node's menu (new child / sibling, edit text, cut / copy / paste, fold, link and the PKM commands); on empty map space: paste, center, zoom and update. A node outside the selection becomes the only selected one; a selected node keeps the selection |
| Drag empty map space | Scroll (pan) the map |
| Drag a node onto another | Move the selected nodes: onto the middle of the target as its last child, onto its top / bottom edge before / after it (Esc cancels) |
| Double-click | Edit (as F2) |
| Arrow keys, Home | Move between nodes, go to the root |
| Tab / Insert | New child node |
| Enter | New sibling node |
| Ctrl+E | Edit node text, in the node itself (also for a new node and F2 / double-click on other nodes): Enter or a click elsewhere confirms, Esc cancels |
| Delete / Ctrl+Delete | Delete the selected nodes and the files of pages and directories, with / without a confirmation (as F11) |
| Space | Fold / unfold |
| Ctrl+Up / Ctrl+Down | Move selected sibling blocks up / down among their siblings |
| Ctrl+Right | Make each selected sibling block the last children of the preceding sibling |
| Ctrl+Left | Make selected nodes siblings after their parents (move them up a level) |
| Ctrl+X / Ctrl+C / Ctrl+V | Cut / copy / paste nodes (text from other applications is pasted one node per line) |
| Ctrl+K | Set or remove a node's link |
| Ctrl+Z / Ctrl+Y | Undo / redo |
| Esc | Center the selected node (or close a menu / the search panel / a dialog) |
| Ctrl+Plus / Ctrl+Minus / Ctrl+0, Ctrl+mouse wheel | Zoom in / zoom out / reset to 100% (View menu); the wheel zooms around the pointer |
| Ctrl+S / Ctrl+Shift+S | Save / save as |

Clicking a node's link marker opens the linked file, directory or URL, or jumps to the linked node; clicking the point where the lines to a node's children branch folds the node, and clicking the number next to a folded node unfolds it. The map is only written when you save; closing the window with unsaved changes asks first.

When another application (an AI agent, a sync tool, Freeplane) changes the file of the open map, the map is read again within seconds, keeping the selection, the filter, the folding and the place on screen; the undo history ends there. With unsaved changes of your own you are asked which version to keep, and saving asks before it overwrites a file changed meanwhile. The two versions are not merged.

While the map has unsaved changes, a copy of it is kept in `%APPDATA%\mind-pkm\recovery\`, at most about 20 seconds old, and removed once they are saved or discarded. If the application or the computer crashes, opening the map again offers to restore them (a map never saved: the next start); the map file itself stays as it is until you save. Unsaved changes of pages have no such copy.

## Page Editor

Open (F1), New Page (F9), search results and link markers open a page in a window of its own, as do File → Open in the map window or an editor and a `.md` file the application is started with (see [Opening Markdown Files](#opening-markdown-files)), one per page (opening a page that is open brings its window to the front). The page is shown rendered, block by block - paragraphs, headings, lists and task lists, quotes, code with syntax highlighting, tables, images, math, Mermaid diagrams, footnotes, front matter, `[toc]` - and you edit it in that form, as in Typora: only the inline element at the cursor (bold text, a link, an image, a formula...) shows its Markdown, dimmed, until the cursor moves on; headings keep their size, list items their bullet or checkbox, quotes their bar, without `#`, `-` or `>`, also inside quotes and list items (a list or a heading in a quote, a quote or code in a list item are blocks of their own). A code block is edited as its code, in its box and highlighting, without the fences, with a field for its language at the bottom right (Down at the last line of a code block that ends the page starts a new paragraph after it; Backspace in an empty one removes it). Math blocks, diagrams, front matter and HTML blocks show their source while the cursor is in them.

Blocks are started by typing their Markdown at the start of a line: `#` shows as you typed it until the space after it makes the line a heading (`# `), and likewise `- `, `* `, `1. `, `- [ ] ` and `> ` make a list item, a task or a quote, which you then keep typing into rendered. ` ``` `, `$$`, `---`, a setext underline or `[toc]` stay text until Enter completes them (Enter after ` ``` ` adds the closing fence; after `---`, a horizontal rule and a new paragraph). Inline Markdown (`**bold**`, `[link](x.md)`, `$x^2$`...) is rendered as soon as it is complete, and shows its Markdown, dimmed around the styled text, while the cursor touches it. Click into a block to edit it; Ctrl+click follows a link (a page opens in the editor, `#anchor` jumps to its heading, anything else opens with its default application); clicking a task box ticks it.

The file stays plain Markdown and only the edited parts change: the UTF-8 BOM and the line endings (CRLF or LF) are kept. Ctrl+S saves (the title shows `*` while there are unsaved changes); closing the window or the application with unsaved changes asks first. A page changed on disk by another application is reloaded when the window is activated, or - with unsaved changes - you are asked which version to keep. Files other than `.md`, and every page when PKM → Use Built-in Editor is unchecked, open with their default application instead.

| Shortcut | Action |
| --- | --- |
| Enter / Shift+Enter | New paragraph (continuing a list or quote; an empty item ends the list, an empty paragraph leaves the quote or list item) / line break within the block, written as `<br>` in text |
| Tab / Shift+Tab | Indent / outdent a list item or selection. In a table, move to the next / previous cell. |
| Ctrl+Up / Ctrl+Down | Move a list or task item, with its nested items, up / down among the items of its list (an ordered list keeps its numbers in place) |
| Up / Down at a block's edge, Shift+Up / Shift+Down | Into the next block; select whole blocks |
| Ctrl+Z / Ctrl+Y | Undo / redo |
| Ctrl+X / Ctrl+C / Ctrl+V | Cut / copy (as rich text and Markdown) / paste (HTML from other applications becomes Markdown, a spreadsheet range a table, an image an inserted image) |
| Ctrl+Shift+C / Ctrl+Shift+V | Copy as Markdown / paste as plain text |
| Ctrl+A (twice: all blocks), Ctrl+L, Ctrl+E | Select the block's text, a line (a table row), styled text (a table cell); Edit → Select Word (or a double click) selects a word |
| Ctrl+F / Ctrl+H, F3 / Shift+F3 | Find / replace, next / previous match. Tab and Shift+Tab move between the Find and Replace fields. |
| Ctrl+1 ... Ctrl+6, Ctrl+0, Ctrl+= / Ctrl+- | Heading level, paragraph, raise / lower the heading level |
| Ctrl+T, Ctrl+Shift+K, Ctrl+Shift+M, Ctrl+Shift+Q, Ctrl+Shift+[ / ] | Table, code block, math block, quote, ordered / bullet list |
| Ctrl+B / Ctrl+I / Ctrl+U, Ctrl+Shift+\`, Alt+Shift+5, Ctrl+K, Ctrl+\\ | Bold / italic / underline, code, strikethrough, link (to the URL or file path on the clipboard, if it holds one), clear formatting |
| Ctrl+Shift+I | Insert images |
| Ctrl+/ | Source mode (the whole page as Markdown) |
| Ctrl+O, Ctrl+D, F11, Ctrl+Shift+= / - / 0 | Outline, assets pane, full screen, zoom in / out / reset |
| Ctrl+Shift+O, Ctrl+S, Ctrl+W | Open another Markdown file (in a window of its own), save, close |
| Right-click | Cut / copy / paste (also as Markdown / plain text), select all and the inline formats; outside the selection it first puts the cursor where it was clicked. On a link, Open Link comes first and follows it like Ctrl+click |

The menus (File, Edit, Paragraph, Format, Table, View) hold every command with its shortcut, among them Open... (any `.md` file, in the built-in editor even when PKM → Use Built-in Editor is unchecked; an error opening it is shown in the window it was opened from), Export HTML / PDF, Highlight, Inline Math, Horizontal Rule, Auto-Pair Brackets and Dark Theme. On a Japanese keyboard the shortcuts with `=` and `` ` `` also work on the keys printed `;` and `@`. Brackets and quotes are closed as you type them (Edit → Auto-Pair Brackets turns that off); with text selected, `*`, `_`, `~` and `$` enclose it. The status bar counts words and characters of the page (or the selection), each CJK character counting as a word.

- **Tables**: each column is as wide as its widest cell, up to a maximum width at which longer text wraps; a table narrower than the page is widened to it, and one wider scrolls sideways (Shift+wheel or its scroll bar). While the cursor is in a table, it is edited as a grid of rendered cells (the cell being edited shows the Markdown at its cursor, like any block): Tab / Shift+Tab / Enter move between cells (adding a row at the end), Shift+Enter breaks a line in a cell (stored as `<br>`), Ctrl+Enter adds a row, Ctrl+Shift+Backspace deletes it, Alt+arrows move the row or column. Drag over cells, Shift+click or Shift+arrows select a range of cells, which Delete empties and Ctrl+C copies as tab-separated text and an HTML table. The columns follow what is typed into them. The toolbar floating just above the table (over the page, so going into a table moves nothing; at the top of the page's view while the table's top is scrolled out of it) aligns columns, resizes the table and deletes it; the Table menu and the cells' right-click menu (which also cuts, copies, pastes and selects) insert, delete and move rows and columns. A changed table is written with aligned pipes.
- **Images**: type `![alt](path)`, drop image files on the window, choose Format → Image..., or paste a screenshot or copied image files. Images are copied into the page's `<name>.assets/` folder (a taken name gets a number, pasted image data is saved as `image-<date and time>.png`) and referenced relatively, like `![](My Page.assets/photo 1.png)`, so that renaming the page (F2) keeps them working. Images embedded in the page as `data:` URLs (`![](data:image/png;base64,...)`, also in `<img src>`) are shown as well. Remote images are not downloaded: their alt text is shown with a link.
- **Outline**: View → Outline (Ctrl+O) lists the page's headings on the left; clicking one scrolls to it. It is unfolded down to H3 (the headings under an H3 are hidden); the arrow before a heading folds or unfolds the headings under it.
- **Viewing and sizing images**: click an image to enlarge it over the window - the wheel zooms, dragging moves it, Esc, × or a click outside closes it. Right-click it for Enlarge Image, Copy Image (the original pixels, without the border), Edit Source, Add Border / Remove Border (a 1px black frame) and a display size of 25-200% of the image's original size, never wider than the page. Size and border are kept in the page as `<img src="..." style="zoom:50%; border:1px solid black;" />`, which exports show too; at 100% without a border it is `![...](...)` again. Images in table cells are left as they were: a cell shows its image only while it is being edited, and it has neither the view nor the menu.
- **Assets pane**: View → Assets (Ctrl+D) shows the page's `<name>.assets/` folder as a tree on the right of the window. Double-click opens a file (a `.md` file in the editor), right-click renames it (rewriting the page's links to it) or deletes it to the Recycle Bin, and dragging it onto the page inserts a link to it where it is dropped (an image as `![](...)`). Undo and redo change an attachment's name and its page links together.
- **Math and diagrams**: `$...$` and `$$` blocks (LaTeX) and ` ```mermaid ` blocks are drawn below their source while you edit them, with any error shown there.
- **Export**: File → Export HTML... writes a self-contained HTML file (math and diagrams as embedded SVG images, images referenced relative to it). File → Export PDF... prints that page to a PDF with Microsoft Edge (or Google Chrome) in the background. Exports keep passive HTML formatting but remove scripts, event handlers, frames, forms and unsafe URL schemes; a Content Security Policy also blocks active content. PDF printing disables JavaScript and loads only local or embedded images and fonts, so remote images are omitted. The style sheet can be replaced by an `export.css` in `%APPDATA%\mind-pkm\`; external style sheets and network fonts are blocked.
- **Selection export**: Select text, blocks, or a range of table cells in the page view, then choose File → Export Selection as HTML... or Export Selection as PDF.... List items whose ancestors are outside the selection move to the top level and keep their selected descendants, numbering, and task states. The save dialog defaults to `<page>-selection.html` or `<page>-selection.pdf`.
- **HTML in pages**: `<u>`, `<mark>`, `<sub>`, `<sup>`, `<kbd>`, `<br>`, `<img>` and `<span style="color: ...">` are rendered; other tags (`<iframe>`, `<video>`, ...) show as a placeholder with a link.

The editor remembers its window size, zoom, theme and the auto-pairing switch, and whether the outline and the assets pane were last shown: a page opens with them shown or hidden as they were in the last window that showed or hid them (windows already open keep theirs). These lines in `%APPDATA%\mind-pkm\settings.txt` change how images are inserted:

| Setting | Effect |
| --- | --- |
| `image_copy=0` | Reference images where they are instead of copying them |
| `image_folder=<folder>` | Copy images into `<folder>` (relative to the page; `${filename}` is the page's name) instead of `${filename}.assets` |
| `image_dot_slash=1` | Write paths as `./My Page.assets/...` |
| `image_escape=1` | Escape spaces and other special characters in paths (`%20`) |

A page's front matter can set its own image folder with `typora-copy-images-to: <folder>`, and `typora-root-url: <folder>` resolves image paths starting with `/`.

## Full-Text Document Search

Press `F6` (or `Ctrl+F`) to open the search panel under the map: type keywords and press Enter, and matching files show up in a result list with a short content snippet, the matched keywords highlighted. Double-click a result (or select it and press Enter) to open it: a page in the editor, anything else with its default application.

- **Formats**: Markdown/plain text, PDF text with a Unicode mapping embedded in the document, and current-format Office documents (`.docx`, `.xlsx`, `.pptx`). Scanned PDFs and PDFs without searchable text, as well as other file types, are searchable by file name.
- **Matching**: multiple space-separated keywords (a full-width space works too) are combined with AND, matched case-insensitively against both file content and file name. Japanese is analyzed morphologically (with the IPADIC dictionary), so `京都` doesn't match `東京都` and `読む` matches `読んだ`.
- **Sorting**: pages whose file names match every keyword appear first. Within those pages and within the remaining results, the order box sorts by last-modified time, newest first (the default), or by relevance, with greater weight for file-name matches.
- **Filtering**: the scope box (`Pages` / `Attachments` / `Both`) limits results to pages (the default), attachments, or both. A page is a `.md` file outside any `<page>.assets/` directory; every other file counts as an attachment.
- **Jumping to the map node**: a result's node is the node that links its file, its containing directory, or - for a file under a page's `.assets/` directory - its page. Select the result and press `Ctrl+Enter` or use `Select Node` to select and center that node in the map.
- **Index**: each document directory has a cache in `<settings folder>/.search-index/<document directory ID>/`. On Windows the settings folder is `%APPDATA%\mind-pkm\`. The cache contains `tantivy/` and `tantivy.meta`, which records each indexed file's last-modified time so the next update can skip unchanged files. The index is refreshed whenever the search panel opens, every few minutes while the map is being changed, and on F12. The first update builds the cache from the documents. Existing Tantivy and Freeplane Lucene indexes in the document directory stay in place.
- **Links and cache safety**: search skips symbolic links and Windows reparse points (including junctions); the assets pane also omits them and refuses rename/delete through them. A linked search cache is rejected, and an unrelated nonempty `tantivy/` folder is preserved rather than deleted. Existing version 1 indexes are rebuilt once to discard content previously collected through links.

These checks inspect paths again before use. They do not provide a filesystem sandbox against another process concurrently replacing directories between a check and an operation.

## AI Agents

PKM → Add / Update Claude Code Files prepares the document directory for Claude Code. It is read when Claude Code is started in the document directory; added to a session of another directory, the rules file is read only with `--add-dir` and `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD=1`. Next to the rules file it writes the skill `mind-pkm` to `.claude/skills/mind-pkm/`: a `SKILL.md` and a Python script (3.9 or later, no packages), which agents run themselves and which works on any machine the directory is copied to:

```
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py search KEYWORD... [--scope pages|attachments|all] [--limit N]
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py tasks [--done]
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py add-task TEXT [--page NAME] [--todo] [--item]
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py refresh [--dry-run]
```

- **search** lists the files holding every keyword in their text or name, with the matching lines. Unlike the application's search it finds keywords only as they are written, and PDF files only by name.
- **tasks** lists the sections of the [Tasks view](#tasks-view), with the pages as they are. It writes nothing.
- **add-task** adds a new task as a task page: its node goes below the node of `--page`, and with `--todo` to the top of `root > ToDo` too; without `--page` it goes below `root > Tasks` and to the top of ToDo. `--item` adds a one-line task instead, at the top of that page's Next Steps (with `--todo` also in ToDo), or without `--page` in ToDo alone. `add-todo` is `add-task --todo`. An open Mind PKM shows the change within seconds.
- **refresh** does on the map what Update Next Steps does to ToDo: it drops the items whose task is gone from their page and the former Due Today / Past Due nodes, and says what it removed. `--dry-run` writes nothing.

The script works on the directory it is in, and on the map in or next to it that names it (`--map FILE` names another one). It prints JSON. The commands `search`, `tasks` and `add-todo` of `mind-pkm.exe` 0.51 are gone.

## Development

This repository receives one commit per published version: `main` holds the stable versions and `beta` the betas. Issues and pull requests are welcome; the changes of a pull request are taken over into development and appear here with the next version.

To build Mind PKM, install Rust (the version in `rust-toolchain.toml`; see [rustup.rs](https://rustup.rs/)) and Python 3.11 or later for the checks.

```bash
cargo build --release            # target/release/mind-pkm(.exe)
bash tools/check.sh              # the checks CI runs; --fast skips the performance tests
```

The first build downloads the IPADIC dictionary into `.cache/lindera/` and embeds it into the binary. The application is developed for Windows but builds and runs on Linux too.

## License

MIT - see [LICENSE](LICENSE).

Choose **Help → Licenses...** in the map window or page editor to read the
embedded license notices offline. The page links to `third-party-sources.zip`
for that release. See [third-party notices and source](licenses/README.md).

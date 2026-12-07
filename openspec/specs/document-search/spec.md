# document-search Specification

## Purpose
Indexed full-text search over the document directory (F6): finding pages and attachments by keywords in their content or file name, with Japanese-aware matching, and jumping from a result to its mind map node.

## Requirements

### Requirement: Indexed formats
The index SHALL cover every file under the document directory except those inside directories whose name starts with `.`: the content of Markdown and plain-text files (`.md`, `.markdown`, `.txt`), the decodable text of PDF files, the content of `.docx`, `.xlsx` and `.pptx` files, and the file name of every file. PDF text SHALL only be decoded using a ToUnicode mapping provided in the PDF. Unmapped text SHALL be skipped. A file that cannot be parsed or has no decodable text SHALL be indexed by name only, and content beyond two million characters SHALL be ignored.

#### Scenario: Broken PDF
- **WHEN** the document directory holds a corrupt `report.pdf`
- **THEN** indexing completes and `report.pdf` is still found by the keyword `report`

#### Scenario: PDF with mapped and unmapped text
- **WHEN** a PDF contains text with a usable ToUnicode mapping and text without one
- **THEN** the mapped text remains searchable and the file remains searchable by name
- **AND** the unmapped text does not produce search hits

#### Scenario: Upgrade from an older PDF search index
- **WHEN** the application opens search with an index built before PDF extraction was restricted to ToUnicode
- **THEN** it rebuilds the index using the current rules before serving results from it

### Requirement: Document link boundaries
The walk SHALL skip symbolic links and Windows reparse points, including junctions, for both files and directories. Files and parent paths SHALL be checked again before extraction. A prior result whose path now traverses a link SHALL be omitted, and the next update SHALL remove it from the index.

#### Scenario: Linked external attachment
- **WHEN** an assets folder or text file below the document directory links outside it
- **THEN** neither its name nor the linked content is indexed

### Requirement: Keyword matching
A query SHALL be split into keywords at whitespace, including the full-width space; a file SHALL match when every keyword matches its content or its file name (AND). Keywords SHALL be literal text, never query syntax, and a keyword of several words SHALL match as a phrase.

#### Scenario: AND across keywords
- **WHEN** the query is `東京　空港`
- **THEN** only files containing both `東京` and `空港` are listed

### Requirement: Japanese-aware tokenization
Matching SHALL be case-insensitive, fold full-width and half-width forms, and use Japanese morphological analysis, so that a word matches only as a word and inflected forms match their dictionary form. File names SHALL also be split at case changes and between letters and digits.

#### Scenario: No partial-word match
- **WHEN** the query is `京都` and a page mentions only `東京都`
- **THEN** the page is not listed

#### Scenario: Inflected form
- **WHEN** the query is `読む` and a page contains `読んだ`
- **THEN** the page is listed

#### Scenario: File name parts
- **WHEN** the query is `report` and the directory holds `QuarterlyReport2024.txt`
- **THEN** that file is listed

### Requirement: Scope and order
The search SHALL be limited to pages (the default), attachments, or both. Pages are `.md` files outside any `<page>.assets/` directory. All other files are attachments. Results SHALL list pages whose file names match every keyword first. Within each group, order SHALL be by last-modified time, newest first (the default), or by relevance with greater weight for file-name matches. At most 100 results SHALL be listed. Changing the scope or order SHALL re-run the current query.

#### Scenario: Attachments only
- **WHEN** the scope is Attachments and the keyword appears in `P.assets/memo.txt` and in `P.md`
- **THEN** only `P.assets/memo.txt` is listed

#### Scenario: All keywords in a page file name
- **WHEN** the query is `airport　guide`, an older page is named `Guide to the Airport.md`, and newer results match at least one keyword only in their content
- **THEN** the older page appears above those results in both sort orders, even if the newer results would otherwise fill the list

#### Scenario: Order within the prioritized pages
- **WHEN** the sort order is Last modified and multiple page file names match every keyword
- **THEN** those pages appear first, newest to oldest, followed by the other matches from newest to oldest

#### Scenario: Pages and attachments together
- **WHEN** the scope is Both and a page and an attachment each match every keyword in their file names
- **THEN** the page appears above the attachment

### Requirement: Result list
Each result SHALL show the file's path relative to the document directory, its last-modified time (`yy/MM/dd HH:mm`), and a one-line snippet of up to about 160 characters around the match with the matched terms highlighted, or the start of the content when only the name matched.

#### Scenario: Highlighted snippet
- **WHEN** the query `tokyo` matches `notes about 空港 and tokyo`
- **THEN** the snippet shows that text with `tokyo` highlighted

### Requirement: Opening a result
Double-click, or Enter on the selected result, SHALL open a Markdown (`.md`) file in the page editor (see document-management, Choosing the page editor) and any other file with its default application, and SHALL report a file that no longer exists instead.

#### Scenario: Deleted since indexing
- **WHEN** a result's file was deleted and the result is opened
- **THEN** `file no longer exists: <path>` is shown in the panel

#### Scenario: Page result
- **WHEN** a result that is a page is double-clicked
- **THEN** the page opens in an editor window

### Requirement: Jumping to the node
Ctrl+Enter or Select Node SHALL select and center the node linking the result's file, else the node linking its nearest containing directory, else - for a file under `<page>.assets/` - the page's node, unfolding its ancestors and switching to the show-all filter when the current filter hides it.

#### Scenario: Jumping to the page of an attachment
- **WHEN** Select Node is used on the result `P.assets/memo.txt` and node `P` links `P.md`
- **THEN** node `P` is selected and centered

### Requirement: Index location
Each document directory SHALL have a cache in `<settings folder>/.search-index/<document directory ID>/`. The ID SHALL be derived from its resolved absolute path. The cache SHALL hold `tantivy/` and `tantivy.meta`, which records the schema version and file modification times. The first update without this cache SHALL build it from the documents and preserve the files under the document directory's `.search-index/`.

#### Scenario: Used next to the add-on
- **WHEN** the index is updated in a document directory that holds an old Tantivy index and the Freeplane add-on's index
- **THEN** a new index is built from the documents under the settings folder, and the old Tantivy and Lucene files remain in the document directory

#### Scenario: Document directories with the same name
- **WHEN** two document directories have the same name under different parent folders
- **THEN** each uses its own cache and searches return results from the chosen directory

### Requirement: Cache link boundaries and ownership
Cache reads, writes and rebuilds SHALL refuse links and reparse points below the app's settings directory in the cache path, metadata, and Tantivy contents. Rebuild SHALL remove a nonempty Tantivy cache only when it carries the application's ownership marker or is an earlier index with the application's schema. Unrecognized nonempty folders SHALL be preserved and an error returned. Index version 1 SHALL be rebuilt before results are exposed, discarding content previously collected through links.

#### Scenario: The cache path links to another folder
- **WHEN** the settings folder's `.search-index` links to another folder
- **THEN** update and search return an error and the linked folder is preserved

#### Scenario: Cache root links outside the document directory
- **WHEN** `.search-index` in the document directory links to an external folder
- **THEN** update and search use the settings-folder cache and preserve the external folder

#### Scenario: Unrecognized cache contents
- **WHEN** the new cache's `tantivy/` folder contains unrelated files and is not an application-owned index
- **THEN** rebuild returns an error and preserves those files

### Requirement: Index updates
Index updates SHALL be incremental (re-indexing only new and modified files and dropping deleted ones), SHALL rebuild everything when the recorded schema version differs or the index is missing, and SHALL run in the background when the search panel opens, on F12, and with the periodic refresh.

#### Scenario: Deleted file
- **WHEN** an indexed file is deleted and the index is updated
- **THEN** the file is no longer found

#### Scenario: Index removed by hand
- **WHEN** a document directory's `tantivy/` folder under the settings folder is deleted and the index is updated
- **THEN** every file is indexed again

### Requirement: Search panel
F6 or Ctrl+F SHALL show the search panel under the map with the keyword box focused (also while the box already has the keyboard), keeping the previous query and results when it is shown again; Esc or Close SHALL hide it. While the keyword box has the keyboard, only the function keys and Ctrl+F SHALL run map commands; other keys go to the box. Searching while the index is being updated SHALL work against the index on disk.

#### Scenario: Reopening the panel
- **WHEN** the panel is closed after a search and F6 is pressed again
- **THEN** the panel shows the same query and results

#### Scenario: Typing in the keyword box
- **WHEN** Tab or Delete is pressed while typing a search keyword
- **THEN** no node is created or deleted

#### Scenario: Ctrl+F in the keyword box
- **WHEN** Ctrl+F is pressed while the keyword box has the keyboard
- **THEN** the keyword box stays focused with its text selected

### Requirement: Search panel height bounds
The search panel SHALL follow the map window's height between a minimum showing approximately four result rows and a maximum showing approximately ten result rows, with the keyword controls, headings and footer visible at both bounds.

#### Scenario: Short window
- **WHEN** the map window is reduced to its minimum height with search open
- **THEN** the panel has room for approximately four result rows and its controls remain visible

#### Scenario: Tall window
- **WHEN** the map window is made taller after the search panel reaches its maximum height
- **THEN** the panel stays at a height showing approximately ten result rows and the extra height goes to the map

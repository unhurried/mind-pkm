# Changelog

## 0.62.0-beta.1 (2027-01-02)

### Features

* feat(tasks): stop putting due items on the map and add a refresh command to the agent skill

## 0.61.0 (2026-12-29)

No changes to the application.

## 0.60.0 (2026-12-28)

### Features

* feat(pkm): write the agent instructions as a Claude Code rules file, leaving CLAUDE.md to the user

## 0.59.0 (2026-12-28)

### Features

* feat(pages): leave Next Steps out of new pages and Contents out of new task pages

## 0.58.0 (2026-12-27)

### Features

* feat(pkm): hide archived and finished pages on the map, with the state in the page

## 0.57.0 (2026-12-27)

### Features

* feat(tasks): make a task page with New Task in the Tasks view

## 0.56.0 (2026-12-27)

### Features

* feat(tasks): stop copying the Next Steps of pages onto the map

### Bug Fixes

* fix(pkm): rename every node of a page where its path resolves to another one

## 0.55.0 (2026-12-27)

### Features

* feat(pkm): make a task page the default for tasks added by AI agents

## 0.54.1 (2026-12-27)

### Bug Fixes

* fix(pkm): describe task pages in the CLAUDE.md written for agents

## 0.54.0 (2026-12-26)

### Features

* feat(tasks): show each task on one line, separated by lines, with room beside the scroll bar

## 0.53.0 (2026-12-25)

### Features

* feat(editor): break lines with a br tag on Shift+Enter and keep the break while the tag is shown

## 0.52.1 (2026-12-25)

### Bug Fixes

* fix(deps): update the toolchain and dependencies to fix reported vulnerabilities

## 0.52.0 (2026-12-23)

### Features

* feat(pkm): write an agent skill with CLAUDE.md and remove the search, tasks and add-todo commands of the exe

## 0.51.0 (2026-12-23)

### Features

* feat(cli): add search, tasks and add-todo commands that print JSON
* feat(map): follow outside changes to the map file and recover unsaved edits after a crash

### Bug Fixes

* fix(editor): paste one line that starts with a tab as text

## 0.50.0 (2026-12-21)

### Features

* feat(editor): add Open Link to the page's right-click menu on a link

## 0.49.1 (2026-12-20)

### Bug Fixes

* fix(tasks): match the Map and Tasks tabs to the menu bar look

## 0.49.0 (2026-12-20)

### Features

* feat(pkm): add the PKM command Add / Update CLAUDE.md

## 0.48.0 (2026-12-20)

### Features

* feat(tasks): zoom the Tasks view, tighten its rows and list ToDo first

## 0.47.0 (2026-12-20)

### Features

* feat(tasks): merge ToDo and All Tasks into one list without notes in rows

## 0.46.0 (2026-12-19)

### Features

* feat(pages): add an empty Contents chapter to new task pages

## 0.45.0 (2026-12-19)

### Features

* feat(pages): drop the Journal from new pages and the Contents from new task pages, and tidy a task's journal on open

## 0.44.0 (2026-12-19)

### Features

* feat(pages): remove the assets link from the page template and the custom template.md

## 0.43.0 (2026-12-18)

### Features

* feat(tasks): add task pages with front matter, listing, completing and creation
* feat(tasks): show every Next Steps item below a page node and keep linked children

## 0.42.0 (2026-12-17)

### Features

* feat(tasks): add a Tasks view to complete, edit, date and order tasks

## 0.41.0 (2026-12-15)

### Features

* feat(editor): enlarge, copy, resize and frame images in the page view

## 0.40.0 (2026-12-14)

### Features

* feat(todo): list Past Due items newest first

## 0.39.6 (2026-12-13)

### Bug Fixes

* fix(editor): remove a rule with Backspace and keep a math block's $$ like code fences

## 0.39.5 (2026-12-13)

### Bug Fixes

* fix(editor): remove one blank row at a time with Backspace and Delete at block edges

## 0.39.4 (2026-12-13)

### Bug Fixes

* fix(editor): delete consecutive blank rows without jumping to the text

## 0.39.3 (2026-12-13)

### Bug Fixes

* fix(editor): paste block elements as blocks of their own

## 0.39.2 (2026-12-13)

### Bug Fixes

* fix(editor): keep quotes and list items when pasting, deleting and copying

## 0.39.1 (2026-12-12)

### Bug Fixes

* fix(tools): install libxcursor1 for the GUI check

## 0.39.0 (2026-12-10)

### Features

* feat(editor): create new maps with a relative document directory

### Bug Fixes

* fix(agents): give the pre-push hook the mise shims on its PATH

## 0.38.0 (2026-12-07)

### Features

* feat(licenses): bundle notices in standalone releases

### Bug Fixes

* fix(search): index PDF text using embedded Unicode mappings

## 0.37.0 (2026-12-06)

### Features

* feat(editor): export page selections as HTML and PDF

### Bug Fixes

* fix(release): include third-party license notices
* fix(security): restrict document-directed file access

## 0.36.0 (2026-12-05)

### Features

* feat(editor): add open assets folder button
* feat(editor): open page assets directory
* feat(map): open page assets directory

### Bug Fixes

* fix(editor): undo asset renames and navigate replace fields

## 0.35.1 (2026-12-05)

### Bug Fixes

* fix(editor): show paragraph menu for selected blocks
* fix(editor): preserve list hierarchy on conversion

## 0.35.0 (2026-12-05)

### Features

* feat(editor): add todo list menu command

## 0.34.4 (2026-12-04)

### Bug Fixes

* fix(editor): preserve nested list indentation on deletion

## 0.34.3 (2026-12-04)

### Bug Fixes

* fix(editor): keep page caret navigation and input in order

## 0.34.2 (2026-12-04)


### Bug Fixes

* **ci:** sync release pull request labels after publishing
* **editor:** stabilize vertical caret movement in page view

## 0.34.1 (2026-12-04)


### Bug Fixes

* **editor:** correct table navigation and parent list indentation

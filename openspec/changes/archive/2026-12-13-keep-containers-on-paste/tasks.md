# Tasks

## 1. Insertion

- [x] 1.1 Failing tests for pasting and inserting several lines in quotes, list items and footnotes
- [x] 1.2 `markdown::fragment`: continuation containers and prefixing; use it in the live editor's insertion

## 2. Selected blocks

- [x] 2.1 Failing tests for pasting, typing and deleting over selected blocks in quotes
- [x] 2.2 Replace and delete selected blocks through `markdown::fragment`

## 3. Copy

- [x] 3.1 Failing tests for copying blocks and text from quotes and lists
- [x] 3.2 Copy without the prefixes of partly selected containers

## 4. Math and HTML blocks

- [x] 4.1 Failing tests for editing them inside quotes and list items
- [x] 4.2 Edit them without prefixes (editor, caret, preview, copy)

## 5. Verification

- [x] 5.1 Property test: an inserted fragment stays in the containers of where it went
- [x] 5.2 `bash tools/check.sh` and a check in the running application

# Tasks

## 1. Shift+Enter

- [x] 1.1 Insert `<br>` in paragraphs, list items and quotes, with the inline code and empty item cases; verify with tests in `markdown::edit` and `app::editor`

## 2. The tag at the cursor

- [x] 2.1 Break the line after a revealed `<br>` and map the offsets around it; verify with tests in `markdown::live`
- [x] 2.2 Remove the whole tag with Backspace / Delete next to it; verify with tests in `app::editor`, a table cell included
- [x] 2.3 Put the cursor after the tag on a press on an empty line; verify with a test in `app::editor::view::inline` and in the application

## 3. Integration

- [x] 3.1 Check the behavior in the running application (verify-in-app) and run `bash tools/check.sh`

# Tasks

## 1. Markdown

- [x] 1.1 Read `zoom` and `border` of `<img>` and decode attribute entities; verify with `cargo test markdown::`
- [x] 1.2 Rewrite an image for a size or border, adding the empty line where needed; verify with unit tests of each scenario
- [x] 1.3 Rename rewrites `<img src>`; verify with unit tests for asset and page rename
- [x] 1.4 Export keeps `zoom` and a 1px border; verify with unit tests (the development machine has no browser, so printed widths were not measured)

## 2. Editor

- [x] 2.1 Size and frame images in rendered and active blocks; verify with sizing unit tests
- [x] 2.2 Click, drag, Shift and Ctrl+click on images; verify with editor message tests
- [x] 2.3 The enlarged view; verify with geometry and editor message tests
- [x] 2.4 The image menu, size, border and Edit Source; verify with editor message tests
- [x] 2.5 Copy Image; verify with tests of decoding and the memory clipboard
- [x] 2.6 Verify in the running application (verify-in-app) and update the README

# Tasks

## 1. Order of the sections

- [x] 1.1 Build the sections as ToDo, Due Today, Past Due, Others (`src/pkm/tasks.rs`) and update its tests. Verify with `cargo test -q pkm::tasks` and `cargo test -q app::tasks`

## 2. Zoom

- [x] 2.1 Add `tasks_zoom` to the settings, `TaskView::zoom`, the zoom commands and Ctrl+wheel for the Tasks view, and scale the rows. Verify with tests in `app::tasks` (keys, menu commands, wheel, persistence helper) and by running the app

## 3. Spacing

- [x] 3.1 Reduce the space above and below the rows. Verify by running the app (`verify-in-app`) and comparing the screenshots

## 4. Documentation and checks

- [x] 4.1 Update the Tasks View section of `README.md`. Verify with `bash tools/check.sh`
- [x] 4.2 Archive the change after the specs are merged (`openspec archive tasks-view-zoom-and-compact-rows`)

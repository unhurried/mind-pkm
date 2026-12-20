# Tasks

## 1. List model (`src/pkm/tasks.rs`)

- [x] 1.1 Replace `todo_list` and `page_list` by one `task_list` building Past Due, Due Today, ToDo and Others (flattened pages, duplicates dropped, no ToDo sections without a ToDo node); drop `Heading::Page`, `Task.children`. Verify with unit tests for the scenarios of "The list of tasks" and "Others" (`cargo test -q pkm::tasks`)

## 2. Tasks view (`src/app/tasks`)

- [x] 2.1 Remove `TaskList`, the list bar, `TaskMsg::List`, `show_list`, the per-list places and the `task_list` setting; keep one place; make the list menu and Show Done Tasks independent of a list. Verify with `cargo test -q app::tasks` and `settings` tests (an old `task_list=all` is ignored)
- [x] 2.2 Remove the page headings' menu (`MenuOf::Page`, `selected_page`, the heading-based New Task) and make `page_for_new` use the focused task; New Task always goes to ToDo, New Task Page follows the new rule. Verify with tests for "New Task in ToDo" and "New Task Page"
- [x] 2.3 Add the command New Task in Page (Task menu, task context menu, enabled when one task with a page is selected). Verify with a test for "New Task in Page"
- [x] 2.4 Rows: drop children and notes, the `in ToDo` label and the page share; show the page name on one line, cut with `…` and a tooltip; the same for the mark of a task page. Verify with tests of the row data and by running the app (`verify-in-app`: a long page name, a task with children, the list without the bar)

## 3. Documentation and checks

- [x] 3.1 Update the Tasks View section of `README.md` and the tests (`app::tests`, `app::perf`) that used All Tasks. Verify with `bash tools/check.sh`
- [x] 3.2 Archive the change after the specs are merged (`openspec archive merge-todo-all-tasks-lists`)

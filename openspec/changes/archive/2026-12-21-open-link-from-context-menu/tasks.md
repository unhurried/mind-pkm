# Tasks

## 1. Open Link

- [x] 1.1 Give `HitRun` the destination of its link, find the right-clicked link (`hit::link_at`, `RightClick::Live` with the link) and keep it as `context_link` while the menu is open. Verify with tests in `app::editor::tests::context_menu`
- [x] 1.2 Split `follow_link` from `link_clicked`, add `EditorMsg::OpenLink` and the Open Link entry at the top of the page's menu. Verify with tests and by running the app (`verify-in-app`)

## 2. Documentation and checks

- [x] 2.1 Mention Open Link in the right-click row of the page editor table of `README.md`. Verify with `bash tools/check.sh`
- [x] 2.2 Archive the change after the specs are merged (`openspec archive open-link-from-context-menu`)

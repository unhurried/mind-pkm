# Tasks

## 1. The standard text and the file operation

- [x] 1.1 Add `assets/agent-instructions.md` (the draft of design.md, reviewed with the user) and pin it to LF in `.gitattributes`; verify with a unit test that it has no BOM and no CR, no absolute path or drive letter, and mentions every heading of `assets/template.md`.
- [x] 1.2 In `src/pkm/commands.rs` add `claude_md_check` and `claude_md_write` (temporary file + rename, directory of that name is an error, a link is replaced); verify with unit tests for missing, up to date, differs, a directory, a symlink out of the directory (unix) and a missing document directory.

## 2. The command

- [x] 2.1 Add `Command::AddClaudeMd`, its PKM menu entry after Find Unlinked, `in_view` for both views, `ConfirmAction::ReplaceClaudeMd` and the status bar messages; verify with `src/app/tests.rs` tests: written at once when missing, asks when different, Yes replaces, No keeps, up to date says so, works with the Tasks view shown.
- [x] 2.2 Add the entry to the README's PKM command table and the command list, and to the `keys.rs` agreement test if it enumerates menu entries; verify with `cargo test -q keys::`.

## 3. Spec and delivery

- [x] 3.1 Run the command in the real application on a disposable document (`tools/gui.sh sample DIR`) and check the menu entry, the question and the written file; verify with the screenshots and `cmp` against `assets/agent-instructions.md`.
- [x] 3.2 Merge the delta into `openspec/specs/document-management/spec.md`, run `bash tools/check.sh` and verify it passes, then archive the change.

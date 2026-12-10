# Tasks

## 1. Tests for a relative document directory

- [x] 1.1 In `src/pkm/mod.rs` add `load_doc_dir` tests for a relative `docDirPath`: resolved against the map file's folder with the working directory elsewhere, `./docs` and `../docs` forms normalised, and a missing folder reporting `document directory is missing.`; verify with `cargo test -q pkm::tests::load_doc_dir`.
- [x] 1.2 In `src/app/tests.rs` add a test that builds a PKM folder (map with `docDirPath` `docs`, a page node with a relative link, the page file), copies it to a second temporary location, opens the copy and checks that the node is a page, Next Steps sync and New Page write into the copy and link relative to its map; verify with `cargo test -q app::tests`.

## 2. New maps get a relative document directory

- [x] 2.1 Change `NEW_MAP_DOC_DIR` in `src/app/file.rs` to `docs` and add a test that File → New yields a map whose `docDirPath` child is `docs`; verify with `cargo test -q app::tests`.
- [x] 2.2 Update the README's document directory and File → New lines (relative default, how to make an existing map portable by editing the `docDirPath` child, note on the Freeplane add-on) and verify the README still agrees with the key tests via `bash tools/check.sh --fast`.

## 3. Verification

- [x] 3.1 Run `bash tools/check.sh`, then check in the app (`verify-in-app`, `tools/gui.sh sample DIR`): open the sample, copy `DIR` to another place, open the copy and confirm the page node opens; File → New shows `docs` under `docDirPath`.

## Workflow follow-up

- Merge the delta specs into `openspec/specs/` and archive the change after delivery.

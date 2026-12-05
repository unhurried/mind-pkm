# Development guidelines

For changes to the map or page editor, follow the [compatibility and editing conventions](CLAUDE.md#conventions-not-discoverable-from-the-code-alone) and [file-operation guardrails](CLAUDE.md#guardrails-never). In particular, preserve Freeplane XML round trips, the document directory layout, and a page's BOM, line endings and unedited text.

## Commit and pull request messages

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for every commit you create. Write the subject as `type(scope): summary`, with the scope optional. Choose the type from the actual change because the Release workflow calculates the next version from the commit messages on `main`.

- `feat` for a user-facing feature. Example `feat(editor): add CSV export`.
- `fix` for a bug fix. Example `fix(editor): preserve cursor position on save`.
- `docs`, `test`, `ci`, `build`, `refactor`, `perf`, or `chore` when that type best describes the change.
- Mark breaking changes with `!` in the subject and explain the impact and any migration steps in a `BREAKING CHANGE: ...` footer. Example `feat(storage)!: change the workspace file format`.

Use the same format for PR titles. When squash-merging, check that the final commit subject carries the appropriate type and that the final message preserves any breaking-change information. Before committing or merging, verify that the message describes the changes being included.

The Release workflow publishes automatically after a push to `main` when the commits since the last release include a breaking change (major), `feat` (minor), or `fix` (patch). The highest applicable bump wins. The workflow updates `Cargo.toml`, `Cargo.lock`, and `CHANGELOG.md` in a release commit. Change these versions manually only when explicitly requested.

## Verification

The [CI checks](.github/actions/check/action.yml) run `openspec validate --all --strict`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked`. For release workflow changes, also run `python .github/scripts/test_release.py`. The [cloud development guide](tools/cloud/README.md#codex) covers environment activation and launching the GUI on the shared display.

When verifying application behavior or confirming a fix, use the shared desktop to run and interact with the actual application, and check the relevant behavior and visible result. Use a disposable document when appropriate. Run automated tests as well when relevant. If the shared desktop is unavailable, report what prevented the check and what was verified instead.

## Completing tasks with file changes

- For a behavior change, compare its OpenSpec delta with the current requirements and scenarios in `openspec/specs/`. Merge any missing behavior, preserve subsequent changes, and archive the completed change. If it is already reflected in the main specs, archive with `openspec archive <change> --skip-specs`. If a separate review is pending, leave the change open and report what awaits review.
- Run the relevant checks and review the diff. Commit only the changes for the current task.
- Fetch the latest `origin/main` before pushing. Verify that the commits to be pushed contain only changes for the current task, then push directly to `origin/main` with `git push origin HEAD:refs/heads/main` without opening a PR. Never force-push.
- Consider the task complete once the push succeeds. Report the commit SHA and check results. If the push fails, report that the commit has not reached `origin/main` and explain why.
- Follow any different delivery instructions the user gives for the current task.

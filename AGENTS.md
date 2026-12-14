# Development guidelines

For changes to the map, page editor or document file operations, follow the [editing and compatibility guide](docs/editing-and-compatibility.md). Preserve Freeplane XML round trips, the document directory layout, and a page's BOM, line endings and unedited text. Keep document management operations strictly inside the document directory.

See the [README's development section](README.md#development) for build commands, the source layout and environment setup.

## Commit and pull request messages

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for every commit you create. Write the subject as `type(scope): summary`, with the scope optional. Choose the type from the actual change because the Release workflow calculates the next version from the commit messages on `main`.

- `feat` for a user-facing feature. Example `feat(editor): add CSV export`.
- `fix` for a bug fix. Example `fix(editor): preserve cursor position on save`.
- `docs`, `test`, `ci`, `build`, `refactor`, `perf`, or `chore` when that type best describes the change.
- Mark breaking changes with `!` in the subject and explain the impact and any migration steps in a `BREAKING CHANGE: ...` footer. Example `feat(storage)!: change the workspace file format`.

Use the same format for PR titles and write PR titles and descriptions in English. When squash-merging, check that the final commit subject carries the appropriate type and that the final message preserves any breaking-change information. Before committing or merging, verify that the message describes the changes being included.

The Release workflow publishes automatically after a push to `main` when the commits since the last release include a breaking change (major), `feat` (minor), or `fix` (patch). The highest applicable bump wins. The workflow updates `Cargo.toml`, `Cargo.lock`, and `CHANGELOG.md` in a release commit. Change these versions manually only when explicitly requested.

## Verification

`bash tools/check.sh` runs the checks CI runs: the license review fingerprint, the release script tests, OpenSpec validation, formatting, Clippy and the tests. While iterating, run `bash tools/check.sh --fast`, which skips the `app::perf` tests (nearly all of the test time), or the tests of the module you changed (`cargo test -q markdown::`). Run `bash tools/check.sh` in full before pushing. In Claude Code, a hook runs it before each `git push` and blocks a push that would fail; it does not repeat a full run that already passed for the same files. Fix the cause of any failed check and keep the existing test, lint and OpenSpec validation coverage. When updating the pinned Rust toolchain, address new lints in the same change.

When verifying application behavior or confirming a fix, run and interact with the actual application, and check the relevant behavior and visible result: on the shared desktop where there is one (Codex: the [cloud development guide](tools/cloud/README.md#codex) covers environment activation and launching the GUI on the shared display), otherwise on a virtual display with `tools/gui.sh` (Claude Code cloud sessions: the `verify-in-app` skill). Use a disposable document when appropriate (`tools/gui.sh sample DIR`). Run automated tests as well when relevant. If the application cannot be run, report what prevented the check and what was verified instead.

## Specifications (OpenSpec)

Before implementing a behavior change, create or review its proposal, specification delta, design and tasks in `openspec/changes/`. Use `openspec/specs/<capability>/spec.md` for the current behavior. Write requirements and scenarios in terms of observable behavior. Pure refactors and tooling changes need no specification change. The [README's specifications section](README.md#specifications) covers setup and commands.

## Completing tasks with file changes

- For a behavior change, compare its OpenSpec delta with the current requirements and scenarios in `openspec/specs/`. Merge any missing behavior, preserve subsequent changes, and archive the completed change. If it is already reflected in the main specs, archive with `openspec archive <change> --skip-specs`. If a separate review is pending, leave the change open and report what awaits review.
- Run `bash tools/check.sh` and review the diff. Commit only the changes for the current task.
- Fetch the latest `origin/main` before pushing. Verify that the commits to be pushed contain only changes for the current task, then push directly to `origin/main` with `git push origin HEAD:refs/heads/main` without opening a PR. Never force-push.
- After the push, wait for the CI of the pushed commit with `bash tools/ci-status.sh --wait <sha>`. On `main` this is the Release workflow, the only CI that runs the checks on Windows for a direct push. If it fails, fix the cause in a new commit and push again. If the push fails, report that the commit has not reached `origin/main` and explain why.
- For `feat`, `fix` and breaking changes, the task is complete once that CI run succeeds and the GitHub release containing the commit is published with `mind-pkm.exe` (`git fetch --tags && git tag --contains <sha>`, then `gh release view <tag>`). Other commits are complete once the run succeeds. Report the commit SHA, the local check results, the CI result and, when there is one, the released version. If you cannot wait, report what is still running or unpublished and give its URL.
- Follow any different delivery instructions the user gives for the current task.

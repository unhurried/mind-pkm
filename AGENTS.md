# Commit and pull request messages

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for every commit you create. Write the subject as `type(scope): summary`, with the scope optional. Choose the type from the actual change because Release Please calculates the next version from the commit messages on `main`.

- `feat` for a user-facing feature. Example `feat(editor): add CSV export`.
- `fix` for a bug fix. Example `fix(editor): preserve cursor position on save`.
- `docs`, `test`, `ci`, `build`, `refactor`, `perf`, or `chore` when that type best describes the change.
- Mark breaking changes with `!` in the subject and explain the impact and any migration steps in a `BREAKING CHANGE: ...` footer. Example `feat(storage)!: change the workspace file format`.

Use the same format for PR titles. When squash-merging, check that the final commit subject carries the appropriate type and that the final message preserves any breaking-change information. Before committing or merging, verify that the message describes the changes being included.

Let Release Please update the package version in `Cargo.toml` and `Cargo.lock` through its release PR. Change these versions manually only when explicitly requested.

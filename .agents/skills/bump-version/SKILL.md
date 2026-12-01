---
name: bump-version
description: Create a commit that bumps the Mind PKM application version. Use when asked to bump or update the project version or prepare a version-up commit.
---

# Create a version bump commit

1. Check `git status --short`, the current `[package]` version in `Cargo.toml`, and recent version bump commits. Preserve unrelated work, including already staged changes; never include it in the version commit.
2. Determine the requested target version. If it is not specified and cannot be determined from the user's instructions, ask before changing files. Verify it is newer than the current version and does not conflict with an existing `v<version>` release tag; investigate rather than guessing if the available tag information is insufficient.
3. Change only the `[package]` version in `Cargo.toml` and update the `mind-pkm` package version in `Cargo.lock`, for example by running `cargo check`. Do not upgrade dependencies as part of the bump. If unrelated changes already exist in either file, take care to preserve them and commit only the version changes; if that cannot be done safely, stop and explain.
4. Check that the two versions match the requested version and inspect the diff. Run `cargo check --locked` to verify the manifest and lockfile agree. If verification cannot run, report the reason rather than claiming it passed.
5. Stage only the version changes, inspect `git diff --cached` to ensure the commit contains nothing else, then create a commit named `Bump version to <version>`. If unrelated changes were already staged, preserve their staged state and use a safe method to exclude them; stop if that cannot be done safely.
6. Report the version, commit ID, and verification result. Do not push, tag, or publish unless separately requested. The Release workflow runs after a push to `main`; for a new version it creates the `v<version>` release and its assets after checks pass. See `README.md` for release and recovery details.

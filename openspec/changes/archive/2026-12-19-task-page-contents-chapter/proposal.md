# Proposal

## Why

A new task page was made without a `## Contents` chapter. The chapter is wanted on a task page after all, as the place for notes, but its `### Next Steps` section is not.

## What Changes

- The task page template has a `## Contents` chapter, without `### Next Steps`, in front of the `## Journal` chapter.
- The notes of a converted item go under `## Contents` again (as they did before), not in front of `## Journal`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `task-page`: New Task Page's template has an empty `## Contents` chapter.

## Impact

- `assets/task-template.md`, `src/pkm/taskpage.rs` (notes), their tests, `README.md`.

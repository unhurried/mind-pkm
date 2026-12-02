## Context

The page column calculates block spacing for both rendered and active rows. The Markdown parser records the containers that own each child block.

## Decisions

- Apply paragraph spacing before the first editable blank row in a run. Consecutive blank rows retain single-line spacing, and the following block keeps its own spacing.
- Use the parsed list-item container to find the insertion point. Write an editable Markdown blank row immediately before the first child block, preserving the existing child structure.
- Keep list splitting for a first child that is itself a nested list.

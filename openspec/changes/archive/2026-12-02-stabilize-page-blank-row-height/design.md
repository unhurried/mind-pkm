## Context

The page column gives a run of blank rows one paragraph gap above its first row. Filling a row introduces a paragraph gap above its text or above the remaining blank rows, depending on the row's position.

## Decision

Calculate gaps from consecutive visible entries. Treat each editable blank row and its active editor as a one-line body paragraph for spacing. Normal block spacing still applies according to the next block's kind. The layout uses the same rule after reopening, based on the Markdown source.

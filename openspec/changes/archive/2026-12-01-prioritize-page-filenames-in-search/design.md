# Design

## Context

The search panel queries a Tantivy index with separate fields for the file name, content, and file kind. The current collectors take the top results by timestamp or relevance before loading result rows.

## Goals

Use the indexed file-name tokens and the current keyword matching rules to prioritize pages in both sort orders.

## Decisions

- Build the priority filter from the same file-name clauses used by the main keyword query. Require every searchable keyword and the page kind.
- Collect the prioritized pages first and use the remaining result slots for the other matches. Each collection uses the selected sort order and the original relevance query. The priority filter contributes zero to the score.
- Keep the current index schema. The file-name and file-kind fields contain everything needed for the priority filter.

## Risks / Trade-offs

Searches can use two bounded collections against the same index snapshot. The second collection is skipped when the prioritized pages fill the result limit or when the query has no priority filter.

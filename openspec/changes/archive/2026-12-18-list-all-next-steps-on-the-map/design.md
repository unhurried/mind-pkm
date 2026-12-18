# Design

## Context

`pkm::next_steps::apply` sets the children of each page node to the first three Next Steps items with `sync_children`, which deletes every other child. `pkm::tasks` finds the copy of an item below a page node as the first child with the item's text.

## Decisions

- **No limit.** `MAX_NEXT_STEPS` goes; the copies are all items, in the page's order.
- **Linked children are not copies.** A copy of an item is a child that links nothing (`linked_file` is None). `sync_children` gets a flag: for a page node it sees only the unlinked children as candidates to keep, move or delete, and puts the wanted ones at the first places, so the linked children follow them. For the Due Today and Past Due collections, whose children all link their page, nothing changes.
- **A node is in sync** when its first children are exactly the items (unlinked) and the rest link something; a page node in sync is left untouched, as before.
- **Finding a copy** (`copies_below_pages`) takes the first unlinked child with the item's text, so a page node below the page named like an item is not mistaken for a copy.
- **What deleting a page node loses** (`own_children`): the nodes below its linked children, since the copies are rebuilt from the page.

## Risks / Trade-offs

- [A page with many items makes many nodes] → accepted; the map's default filter and folding apply as before.
- [A manually added unlinked node below a page node is still deleted] → unchanged; the warning says so.

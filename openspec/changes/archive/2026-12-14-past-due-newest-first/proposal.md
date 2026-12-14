# Proposal

## Why

`ToDo > Past Due` lists overdue steps oldest first, so the steps that slipped most recently, usually the ones still worth acting on, sit at the bottom under long-overdue ones.

## What Changes

- The refresh orders the items of `ToDo > Past Due` by due date, newest first (previously oldest first).
- Items with the same due date keep their current order relative to each other.
- An existing map is reordered by its next refresh.

## Capabilities

### New Capabilities

### Modified Capabilities

- `task-management`: the order of the Past Due items.

## Impact

The Next Steps refresh (`src/pkm/next_steps.rs`). No change to the `.mm` format or the document directory layout.

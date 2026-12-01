# Proposal

## Why

Keyboard moves currently affect only the focused node, even when several nodes are selected.

## What Changes

- Apply Ctrl+arrow structural moves to the selected subtrees while preserving their order and selection.
- Treat each operation as one undo step and leave immovable nodes in place.

## Capabilities

### Modified Capabilities

- `mindmap-editing`: move multiple selected nodes with Ctrl+arrow keys.

## Impact

Map editing, its keyboard documentation, and undo behavior.

## MODIFIED Requirements

### Requirement: Structural editing
The application SHALL support: a new child node (Tab or Insert), a new sibling after the selected node (Enter), editing node text (Ctrl+E), deleting the selected nodes (Delete, see Delete (F11)), moving the selected nodes up or down among their siblings (Ctrl+Up / Ctrl+Down), and setting or removing a node's link (Ctrl+K). A new node SHALL ask for its text at once, in the node (see In-place text editing); cancelling, or leaving it empty, SHALL remove the node again and keep the map's unsaved state.

#### Scenario: Cancelling a new node
- **WHEN** Tab is pressed on a saved map and Esc is pressed in the new node
- **THEN** no node is added, the previously selected node is selected again, and the map has no unsaved changes

#### Scenario: Cancelling a new node while the map changes
- **WHEN** Tab is pressed, the Next Steps refresh changes the map while the new node is edited, and Esc is pressed
- **THEN** the new node is gone and the refresh's changes stay, and Ctrl+Z neither brings the new node back nor takes the refresh's changes away

### Requirement: Indenting a node
Ctrl+Right (Edit → Make Child of Node Above) SHALL move each selected sibling block, with its subtrees, to the end of the children of its previous unselected sibling and unfold that sibling. The move SHALL keep the nodes' IDs and SHALL be one undo step. A block beginning with the first child and the root SHALL stay in place.

#### Scenario: Making a node a child of the node above
- **WHEN** the root has the children `a`, `b` and `c` and Ctrl+Right is pressed on `b`
- **THEN** `b` is the last child of `a`, the root's children are `a` and `c`, and Ctrl+Z restores them

#### Scenario: A first child
- **WHEN** Ctrl+Right is pressed on the first child of a node
- **THEN** nothing changes and the map has no unsaved changes

### Requirement: Outdenting a node
Ctrl+Left (Edit → Make Sibling of Parent) SHALL move each selected node, with its subtree, up one level: right after its parent, among the children of its grandparent. The move SHALL keep the nodes' IDs and SHALL be one undo step. For the root and for a child of the root nothing SHALL happen.

#### Scenario: Making a node a sibling of its parent
- **WHEN** the root has the children `a` and `c`, `a` has the children `a1`, `a2` and `a3`, and Ctrl+Left is pressed on `a2`
- **THEN** the root's children are `a`, `a2` and `c`, `a` has the children `a1` and `a3`, and Ctrl+Z restores them

#### Scenario: A child of the root
- **WHEN** Ctrl+Left is pressed on a child of the root, or on the root
- **THEN** nothing changes and the map has no unsaved changes

## ADDED Requirements

### Requirement: Moving a multiple selection with the keyboard
Ctrl+Up and Ctrl+Down SHALL move each selected sibling block one place. All four keys SHALL preserve the order of selected siblings moved to the same parent. A selected descendant SHALL move only with its selected ancestor. Immovable nodes SHALL stay in place while other selected nodes move. The selection and focus SHALL be kept. Each effective operation SHALL be one undo step; a move that changes nothing SHALL create no undo step or unsaved changes.

#### Scenario: Move a sibling block
- **WHEN** siblings `a`, `b`, `c`, `d` are in that order, `b` and `c` are selected, and Ctrl+Down is pressed
- **THEN** they are ordered `a`, `d`, `b`, `c`, and one Undo restores their original order and selection

#### Scenario: Indent and outdent a sibling block
- **WHEN** siblings `a`, `b`, `c` are in that order, `b` and `c` are selected, and Ctrl+Right is pressed
- **THEN** `b` and `c` become the last children of `a` in that order, and Ctrl+Left makes them siblings immediately after `a` again

#### Scenario: Nodes at a boundary
- **WHEN** the first child and another movable sibling block are selected and Ctrl+Up is pressed
- **THEN** the first child stays in place and the other block moves up one place

#### Scenario: Selected ancestor and descendant
- **WHEN** a node and its descendant are selected and Ctrl+Right is pressed
- **THEN** the ancestor moves with its subtree and the descendant remains under it

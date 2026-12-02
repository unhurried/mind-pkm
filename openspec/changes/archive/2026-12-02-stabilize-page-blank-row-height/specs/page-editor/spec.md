## MODIFIED Requirements

### Requirement: Spacing above editable blank rows
Each editable blank row SHALL have the height and surrounding spacing of a one-line body paragraph at its position. Focusing the row and filling it with text that fits on one body line SHALL preserve its vertical position and the positions of neighboring blocks.

#### Scenario: Typing on the first blank row below a heading
- **WHEN** Enter is pressed at the end of a rendered heading and text is typed on the resulting blank row
- **THEN** the preceding spacing is the same before and after typing, whether the heading ends the page or another block follows

#### Scenario: Typing within consecutive blank rows
- **WHEN** several editable rows appear consecutively and a user fills any one of them with one line of body text
- **THEN** the row and the following content stay at the same height and position
- **AND** the remaining blank rows are still editable

# Spec Delta

## ADDED Requirements

### Requirement: Image size and border
An `<img>` whose style has `zoom` SHALL be shown at that fraction of its original size (of its `width` when it has one), and narrower when that exceeds the page's width. An `<img>` whose style has a `border` other than none SHALL be shown with a 1px black frame.

#### Scenario: Zoomed image wider than the page
- **WHEN** a 4000 pixel wide image has `style="zoom:50%;"` in an 800 pixel column
- **THEN** it is shown as wide as the column

#### Scenario: Framed image
- **WHEN** an image has `style="border:1px solid black;"`
- **THEN** a 1px black frame surrounds it

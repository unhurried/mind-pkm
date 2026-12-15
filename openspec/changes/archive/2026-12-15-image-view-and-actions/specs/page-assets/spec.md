# Spec Delta

## ADDED Requirements

### Requirement: Renaming follows image tags
Renaming an item SHALL also rewrite the `src` of this page's `<img>` tags pointing to the item or its descendants, keeping the rest of each tag.

#### Scenario: Renaming a resized image
- **WHEN** `Trip.assets/map.png`, shown by `<img src="Trip.assets/map.png" style="zoom:50%;" />`, is renamed to `route.png`
- **THEN** the tag reads `<img src="Trip.assets/route.png" style="zoom:50%;" />`

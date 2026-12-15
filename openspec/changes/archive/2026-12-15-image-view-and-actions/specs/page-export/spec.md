# Spec Delta

## ADDED Requirements

### Requirement: Image size and border in exports
HTML and PDF exports SHALL show an `<img>` at the `zoom` of its style, not wider than the page, and SHALL frame a bordered image with a 1px line at any zoom.

#### Scenario: Exporting a resized, framed image
- **WHEN** a page with `<img src="a.png" style="zoom:200%; border:1px solid black;" />` is exported
- **THEN** the exported image is twice its original size where that fits, with a 1px frame

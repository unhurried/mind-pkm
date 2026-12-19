## MODIFIED Requirements

### Requirement: New Page (F9)
New Page SHALL, for each selected node, create `<docDir>/<text>.md` from the built-in page template (substituting `${today}` with today's date as `yy/MM/dd`), create the empty `<text>.assets/` directory, link the node to the page and open the page as Open (F1) does. When the page already exists it SHALL only link the node and report `page file already exists.`; when the assets directory already exists it SHALL report it and create nothing.

#### Scenario: New page
- **WHEN** node `Weekly Review` is selected and F9 is pressed on 2024-05-10
- **THEN** `Weekly Review.md` is created starting with `## Contents` and `### Next Steps` (no link to its assets directory) and without a `## Journal` chapter or a dated chapter, `Weekly Review.assets/` exists, the node links the page, and the page opens in an editor window

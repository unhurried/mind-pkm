## MODIFIED Requirements

### Requirement: New Task Page
New Task Page in the PKM menu SHALL do what New Page does, with the front matter `status: open` followed by a task page template: a `## Contents` chapter without `### Next Steps`, then a `## Journal` chapter with the chapter `### yy/MM/dd` for today (substituted like `${today}`). The tasks view's New Task Page and Convert to Task Page SHALL make their pages from the same template; the notes of a converted item SHALL be put under `## Contents`.

#### Scenario: New task page
- **WHEN** node `Fresh` is selected and New Task Page is run on 2024-05-10
- **THEN** `Fresh.md` starts with the front matter, followed by `## Contents`, `## Journal` and `### 24/05/10`, has no `### Next Steps`, `Fresh.assets/` exists and the node links the page

#### Scenario: Converting an item with notes
- **WHEN** a Next Steps item with a note is converted to a task page
- **THEN** the note is a list item under `## Contents`

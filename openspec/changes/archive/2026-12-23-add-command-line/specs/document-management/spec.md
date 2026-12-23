# Spec Delta

## ADDED Requirements

### Requirement: Commands in the standard CLAUDE.md
The standard `CLAUDE.md` SHALL tell an agent the commands of `command-line` for searching, listing tasks and adding a ToDo item, that they may not be available, and how to name the map and the document directory.

#### Scenario: An agent looks for a note
- **WHEN** an agent reads the standard `CLAUDE.md` in a document directory where `mind-pkm` can be run
- **THEN** it finds the command that searches the documents and its options for the map and the directory

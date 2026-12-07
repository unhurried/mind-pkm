## MODIFIED Requirements

### Requirement: Indexed formats
The index SHALL cover every file under the document directory except those inside directories whose name starts with `.`: the content of Markdown and plain-text files (`.md`, `.markdown`, `.txt`), the decodable text of PDF files, the content of `.docx`, `.xlsx` and `.pptx` files, and the file name of every file. PDF text SHALL only be decoded using a ToUnicode mapping provided in the PDF. Unmapped text SHALL be skipped. A file that cannot be parsed or has no decodable text SHALL be indexed by name only, and content beyond two million characters SHALL be ignored.

#### Scenario: Broken PDF
- **WHEN** the document directory holds a corrupt `report.pdf`
- **THEN** indexing completes and `report.pdf` is still found by the keyword `report`

#### Scenario: PDF with mapped and unmapped text
- **WHEN** a PDF contains text with a usable ToUnicode mapping and text without one
- **THEN** the mapped text remains searchable and the file remains searchable by name
- **AND** the unmapped text does not produce search hits

#### Scenario: Upgrade from an older PDF search index
- **WHEN** the application opens search with an index built before PDF extraction was restricted to ToUnicode
- **THEN** it rebuilds the index using the current rules before serving results from it

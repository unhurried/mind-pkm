## ADDED Requirements

### Requirement: Local image previews
The Windows editor SHALL leave image files on network shares, mapped network drives, or paths containing reparse points unavailable in previews, without accessing the remote file. SVG previews SHALL render without loading external image resources.

#### Scenario: Windows image link to a network share
- **WHEN** a Markdown image points to a Windows network share
- **THEN** the editor shows an unavailable image placeholder without contacting the share

#### Scenario: SVG with an external image reference
- **WHEN** a local SVG file or embedded SVG references an external image file
- **THEN** the preview does not load the external image file

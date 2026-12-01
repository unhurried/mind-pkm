# Spec Delta

## MODIFIED Requirements

### Requirement: Scope and order
The search SHALL be limited to pages (the default), attachments, or both. Pages are `.md` files outside any `<page>.assets/` directory. All other files are attachments. Results SHALL list pages whose file names match every keyword first. Within each group, order SHALL be by last-modified time, newest first (the default), or by relevance with greater weight for file-name matches. At most 100 results SHALL be listed. Changing the scope or order SHALL re-run the current query.

#### Scenario: Attachments only
- **WHEN** the scope is Attachments and the keyword appears in `P.assets/memo.txt` and in `P.md`
- **THEN** only `P.assets/memo.txt` is listed

#### Scenario: All keywords in a page file name
- **WHEN** the query is `airport　guide`, an older page is named `Guide to the Airport.md`, and newer results match at least one keyword only in their content
- **THEN** the older page appears above those results in both sort orders, even if the newer results would otherwise fill the list

#### Scenario: Order within the prioritized pages
- **WHEN** the sort order is Last modified and multiple page file names match every keyword
- **THEN** those pages appear first, newest to oldest, followed by the other matches from newest to oldest

#### Scenario: Pages and attachments together
- **WHEN** the scope is Both and a page and an attachment each match every keyword in their file names
- **THEN** the page appears above the attachment

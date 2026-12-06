## Approach

Capture the current rendered page selection and its source page path before opening the save dialog. The editor already tracks source offsets for text and block selections. It also tracks code selections and table selections separately. Use those selection types to produce one excerpt for both HTML and PDF.

Build the excerpt with the parsed document and source ranges. A raw Markdown slice can lose syntax that starts before the selection, such as an emphasis marker, a link destination, or an enclosing list. Use the original structure to preserve formatting at the selection boundaries. Treat fully selected images, math, and diagrams as complete objects. Use preformatted text for a partial code selection. Render a selected cell range as a table fragment and retain a header row only if it was selected.

Determine list ancestry from the source structure and test selection against an item's own content. The span of an item's descendants can overlap the selection even when the item itself falls outside it. Attach each included item to its nearest included ancestor, or to the top level if it has none. Keep document order, list types, task states, and the displayed numbers of ordered items. Apply the rule independently across list branches.

Use the existing export pipeline for document styling, image paths, sanitization, save results, and background PDF generation. Resolve reference-style links using the source page's definitions. Build an included table of contents from headings in the excerpt.

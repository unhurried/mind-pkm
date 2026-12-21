# Design

## Decisions

- **Which link.** `HitRun` of rendered text gets the destination of its link. The right click finds the run under the pointer with the paragraph's `hit_span`, the way the rich text widget finds a link to click, so the area beside a link does not count. In the active block, the live text widget already knows the link under a point (`link_at`) and passes it with `RightClick::Live`.
- **Where it shows.** The editor keeps the destination of the right-clicked link (`context_link`) while the menu is open. `context_menu_view` puts Open Link and a separator before the usual entries. Inside a whole-block selection the Paragraph menu is shown as before, without it. Footnote references and links in table cells are not covered, as the table has its own menu.
- **Following.** The part of `link_clicked` that follows a link after the Ctrl check becomes `follow_link`, which Open Link calls, so a page, a file, a URL and `#anchor` behave as with Ctrl+click and the same safety rules apply.

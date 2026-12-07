# Design

Generate a single local HTML document from the Windows Cargo notices, the app's MIT license, and reviewed notices for embedded code and data. Both menus open that document in the default browser. The build version identifies the release link.

Publish the source archives and notices separately from the signed executable. Retain the asset rules for historical release recovery. Compare packaged MPL sources with the Cargo lockfile and check the license review fingerprint before packaging.

Use a local copy of lopdf with its glyph-name tables removed and decode PDF text
only through the font's ToUnicode stream. Rebuild the search cache when upgrading
so old PDF terms do not remain searchable. Verify the release dependency graph
and check the executable for signatures of the removed glyph tables before
publishing.

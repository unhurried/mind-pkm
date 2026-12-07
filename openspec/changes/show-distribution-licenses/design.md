# Design

Generate a single local HTML document from the Windows Cargo notices, the app's MIT license, and reviewed notices for embedded code and data. Both menus open that document in the default browser. The build version identifies the release link.

Publish the source archives and notices separately from the signed executable. Retain the asset rules for historical release recovery. Compare packaged MPL sources with the Cargo lockfile and check the license review fingerprint before packaging.

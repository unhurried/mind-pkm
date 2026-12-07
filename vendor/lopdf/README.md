# lopdf for Mind PKM

This copy is based on lopdf 0.42.0 (registry SHA-256
`25aab26d99567469098e64a02f42679f8965c6401263eefa31d8f2dcc37a221c`), licensed under MIT. The published crate identifies
upstream commit `b68476c2a067f3b5158de60cd8ebce69f72068c8`.

Mind PKM uses the PDF reader with default features disabled. The glyph-name
database and the font encoding tables that used it are omitted. Font text
requires a ToUnicode CMap from the document. PDFDocEncoding for object strings
and passwords is retained as the numeric mapping specified in ISO 32000-1.
CMap reading uses the code spaces to skip unmapped codes and does not build a
reverse lookup table during extraction. Page-by-page extraction lets the caller
stop at its search index limit.

When updating this copy, reapply and review these changes before accepting an
upstream release. Keep the upstream LICENSE.

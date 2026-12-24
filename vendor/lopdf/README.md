# lopdf for Mind PKM

This copy is based on lopdf 0.48.0 (registry SHA-256
`e32d92ba4102ffe82657c3a174078dac23c6ba3190357ff0dd4e8c10585a3328`), licensed under MIT. The published crate identifies
upstream commit `554d6f2c0a68f39feae3b8fdc19d43bfbdbd07b1`.

Mind PKM uses the PDF reader with default features disabled. The glyph-name
database and the font encoding tables that used it are omitted. Font text
requires a ToUnicode CMap from the document. PDFDocEncoding for object strings
and passwords is retained as the numeric mapping specified in ISO 32000-1.
The reverse lookup table of a CMap is built when text is first encoded, not
during extraction. Page-by-page extraction (`extract_page_text_chunks`) lets the
caller stop at its search index limit.

When updating this copy, reapply and review these changes before accepting an
upstream release. Keep the upstream LICENSE.

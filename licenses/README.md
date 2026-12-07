# Third-party notices and corresponding source

The Windows executable includes these notices. Choose **Help → Licenses...**
in the map or page editor to open them offline. Each new GitHub Release
provides the signed `mind-pkm.exe` directly and a separate
`third-party-sources.zip` with the notices and corresponding source for that
version.

| Material | License and distribution |
| --- | --- |
| Windows Rust dependencies | `third-party.html` is the reviewed cargo-about report. `embedded/` includes additional copyright notices, including the BSD-2-Clause terms for `kamadak-exif` and `mutate_once` omitted by cargo-about. |
| `cssparser 0.38.0`, `dtoa-short 0.3.5`, `option-ext 0.2.0` | MPL 2.0. The original registry source archives in `mpl-source/` are included in the release asset and checked against `Cargo.lock`. |
| LaTeX-Rust `dvipsnames.tsv` | LPPL 1.3c or later. The exact modified table, its upstream modification notice and the LPPL text are included in `embedded/`. The [complete original LaTeX graphics bundle](https://ctan.org/pkg/latex-graphics) contains `drivers.dtx` and is linked from the license display. |
| Lindera IPADIC | The compiled dictionary comes from [IPADIC 2.7.0-20250920](https://lindera.dev/mecab-ipadic-2.7.0-20250920.tar.gz). `embedded/` contains the NAIST and ICOT notices from the source archive and the Lindera crate. |
| STIX Two Math and Iced icons | STIX Two Math and the Font Awesome glyphs in Iced-Icons carry SIL OFL 1.1 notices. Iced's application logo and the Fontello-generated font's attribution are listed separately. Fira Sans is behind an unused Iced feature. The Meiryo UI, BIZ UDGothic and other system fonts are loaded from the OS. |
| Syntax highlighting | The full notices for the two-face syntax and theme data come from [two-face 0.5.2+bat-0.26.1](https://codeberg.org/CosmicHarper/two-face/src/tag/v0.5.2%2Bbat-0.26.1/generated/acknowledgements_full.md). Mind PKM loads the two-face asset sets. |
| Unicode data | ICU4X, emoji, IDNA, normalization, segmentation, regex and related Unicode tables are included in the report and accompanying Unicode notices. |
| Linked and bundled code | Additional notices cover the Rust standard library, Zstandard's bundled C implementation, libm (including musl and FreeBSD origins), Iced's Druid layout and tracing-core's spin lock. |
| PDF indexing | Adobe Glyph List, core font metrics and Apache PDFBox notices are included. See the provenance issue below. |
| Project assets | The application icon, template, export stylesheet and public signing certificate are project assets. PDF export invokes an installed browser. |

For licenses offered as alternatives, the report records a selected option.
For example, `htmlescape` is used under MIT and `self_cell` under Apache 2.0.
The reviewed binary is `x86_64-pc-windows-msvc` with the default project
features. Developer builds on other platforms have platform-specific
dependencies and need a corresponding review before distributing binaries.
Build tools and development dependencies are checked for data or code
included in the output, including the generated IPADIC dictionary. They do
not otherwise ship with the executable.

## PDF indexing provenance

The license metadata for `pdf-extract 0.12.1` and `lopdf 0.42.0` declares MIT.
The generated `pdf-extract` glyph table also identifies the Adobe-derived
htfgen list, LCDF's supplemental TeX glyph table and Apache PDFBox. The two
PDF crates contain glyph mappings shared with the LCDF table. LCDF's
repository declares GPL-2.0-only for its code, and the TeX table itself
does not carry a separate grant. The htfgen additions also lack an explicit
grant in the source we inspected. The crate metadata and attribution alone
do not resolve the terms for those additions. Confirm their terms or use
tables with verified redistribution terms before treating the audit as closed.

- [pdf-extract's source comments](https://docs.rs/crate/pdf-extract/0.12.1/source/src/glyphnames.rs)
- [htfgen input](https://github.com/michal-h21/htfgen/blob/7c95ba3f265b9641802ca3cfe05c9afc873ad467/glyphlist-extended.txt)
- [LCDF table](https://github.com/kohler/lcdf-typetools/blob/master/texglyphlist.txt) and [project license](https://github.com/kohler/lcdf-typetools#copyright-and-license)
- [Adobe Glyph List](https://github.com/adobe-type-tools/agl-aglfn) and [Adobe core font metrics terms](https://issues.apache.org/jira/browse/LEGAL-35)

## Updating the inventory

1. Run `cargo tree --locked --target x86_64-pc-windows-msvc -e normal,no-proc-macro`
   for the runtime graph and repeat with `-e normal,build` to review generated data
   and native dependencies. Check changes to features, the Rust toolchain,
   bundled assets and any inputs downloaded at build time.
2. Run `cargo about generate --locked about.hbs` with cargo-about 0.8.4.
   Compare the result with the graph and existing report. Check upstream
   copyright and attribution files as needed. In particular, preserve notices
   for packages or data that the automated scan omits.
3. Update `embedded/`, the corresponding source archives, and
   `source-index.html` as needed. Preserve attribution and change notices
   for original and modified data. Refresh the license review fingerprint with
   `python tools/check_licenses.py --update`.

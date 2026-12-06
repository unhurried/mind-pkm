# Third-party notices for the Windows release

`third-party.html` lists Rust dependency licenses for the Windows build. The
`embedded` directory includes additional copyright notices and licenses for
embedded data, including IPADIC, STIX Two Math, LaTeX-Rust's modified dvips
color table, and two-face's syntax and theme data. The `.crate` archives in
`mpl-source` are the unmodified corresponding MPL-2.0 source packages from
crates.io, provided as the source for those components.

When dependencies or features change, review the release's dependency graph,
license terms, bundled assets and source obligations. Regenerate the HTML with
`cargo-about 0.8.4` using `cargo about generate --locked about.hbs`, update the
extra notices and MPL sources as necessary, and refresh the fingerprint with
`python tools/check_licenses.py --update` after review. The fingerprint check is
a reminder to review changes; it is not a license compliance audit.

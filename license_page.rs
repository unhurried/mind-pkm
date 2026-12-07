//! Assemble the offline license page from the reviewed release materials.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

pub fn build() -> io::Result<()> {
    println!("cargo:rerun-if-changed=licenses");
    println!("cargo:rerun-if-changed=LICENSE");
    let out_dir = env::var_os("OUT_DIR").expect("Cargo provides OUT_DIR");
    let mut page = fs::File::create(Path::new(&out_dir).join("licenses.html"))?;
    let report = fs::read_to_string("licenses/third-party.html")?;
    let (header, dependencies) = report
        .split_once("<!-- embedded notices -->")
        .expect("cargo-about report is missing the embedded notices marker");
    page.write_all(header.as_bytes())?;
    let version = env::var("CARGO_PKG_VERSION").expect("Cargo provides CARGO_PKG_VERSION");
    let index = fs::read_to_string("licenses/source-index.html")?;
    page.write_all(index.replace("@VERSION@", &version).as_bytes())?;
    write_notice(&mut page, "Mind PKM (MIT)", &fs::read_to_string("LICENSE")?)?;

    writeln!(page, "<h2 id=\"embedded\">Bundled data and additional notices</h2>")?;
    let mut files = fs::read_dir("licenses/embedded")?.collect::<Result<Vec<_>, _>>()?;
    files.sort_unstable_by_key(|entry| entry.file_name());
    for entry in files {
        let name = entry.file_name();
        write_notice(&mut page, &name.to_string_lossy(), &fs::read_to_string(entry.path())?)?;
    }
    page.write_all(dependencies.as_bytes())
}

fn write_notice(page: &mut impl Write, name: &str, notice: &str) -> io::Result<()> {
    writeln!(page, "<details><summary>{}</summary><pre>{}</pre></details>", escape_html(name), escape_html(notice))
}

fn escape_html(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

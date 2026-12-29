//! Open the embedded license page using the system's HTML viewer.

use std::fs;
use std::io::{self, Write};

pub(super) fn open() -> io::Result<()> {
    let dir = crate::paths::user_config_dir()
        .ok_or_else(|| io::Error::other("the user configuration folder is unavailable"))?
        .join("licenses");
    fs::create_dir_all(&dir)?;
    let path = dir.join(concat!("mind-pkm-", env!("CARGO_PKG_VERSION"), ".html"));
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(include_bytes!(concat!(env!("OUT_DIR"), "/licenses.html")))?;
    // Publish a complete file before launching the viewer, even with multiple app instances.
    file.persist(&path).map_err(|error| error.error)?;
    opener::open(&path).map_err(io::Error::other)
}

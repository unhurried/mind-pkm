// No console window behind the application on Windows.
#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    mind_pkm::error_log::install();
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    // A command (search, tasks, ...) runs without a window.
    if let Some(done) = mind_pkm::cli::run(&args) {
        return done;
    }
    // The map to open: the first argument (e.g. a .mm file opened with this
    // application from Explorer), else the last opened map.
    let initial = args.first().map(PathBuf::from);
    let result = mind_pkm::app::run(initial);
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            mind_pkm::error_log::write(&format!("the application failed to run: {e}"));
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

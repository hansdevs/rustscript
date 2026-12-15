use std::process::ExitCode;

use rustscript_core::App;

pub fn open(app: App, title: &str) -> ExitCode {
    match rustscript_native::launch(app, title) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

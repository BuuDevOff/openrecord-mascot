//! The program OpenRecord starts. It works in its data folder, where the
//! skins chosen by the user are.

use std::io;
use std::path::Path;
use std::process::ExitCode;

use openrecord_mascot::app;
use openrecord_plugin_kit::sdk::SdkError;

fn main() -> ExitCode {
    let (input, output) = (io::stdin().lock(), io::stdout().lock());
    match app::run(input, output, Path::new(".")) {
        Ok(()) | Err(SdkError::Shutdown) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

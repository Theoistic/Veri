//! The `veri` command.

use std::process::ExitCode;

use verilang_core::syntax::LANGUAGE_NAME;

/// The exit code for a command that was used wrongly (output.md section 7).
const USED_WRONGLY: u8 = 2;

fn main() -> ExitCode {
    eprintln!(
        "{LANGUAGE_NAME} {}: this build has no commands yet; `veri run` arrives with milestone 1",
        env!("CARGO_PKG_VERSION")
    );
    ExitCode::from(USED_WRONGLY)
}

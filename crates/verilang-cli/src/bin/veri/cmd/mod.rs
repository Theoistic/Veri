//! The commands of `veri`, each on top of the library crate: here is only
//! what touches the file system, the standard streams and the system clock.

pub mod format;
pub mod repl;
pub mod run;

use verilang_cli::{Io, SystemClock};

/// The real file system and standard input.
pub struct SystemIo;

impl Io for SystemIo {
    fn read_file(&mut self, path: &str) -> Result<String, String> {
        run::read_file(path)
    }

    fn write_file(&mut self, path: &str, text: &str) -> Result<(), String> {
        format::write_file(path, text)
    }

    fn read_stdin(&mut self) -> Result<String, String> {
        format::read_stdin()
    }

    fn system_clock(&self) -> Option<SystemClock> {
        Some(run::system_seconds)
    }
}

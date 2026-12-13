//! `veri run`: the part that touches the file system. Everything else is in
//! `verilang_cli::run`, which the tests use directly.

use std::io::ErrorKind;

/// Reads a file as text, or says why it cannot be read: `no such file`,
/// `not UTF-8 text`, or the system's own message.
pub fn read_file(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| match e.kind() {
        ErrorKind::NotFound => "no such file".to_string(),
        ErrorKind::InvalidData => "not UTF-8 text".to_string(),
        _ => e.to_string(),
    })
}

//! `veri format`: the parts that write a file and read standard input.
//! Everything else is in `verilang_cli::format`, which the tests use
//! directly.

use std::io::{ErrorKind, Read as _};

/// Replaces the text of a file, or says why it cannot.
pub fn write_file(path: &str, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| match e.kind() {
        ErrorKind::NotFound => "no such folder".to_string(),
        ErrorKind::PermissionDenied => "permission denied".to_string(),
        _ => e.to_string(),
    })
}

/// All of standard input as text, or why it cannot be read.
pub fn read_stdin() -> Result<String, String> {
    let mut text = String::new();
    std::io::stdin()
        .lock()
        .read_to_string(&mut text)
        .map(|_| text)
        .map_err(|e| match e.kind() {
            ErrorKind::InvalidData => "not UTF-8 text".to_string(),
            _ => e.to_string(),
        })
}

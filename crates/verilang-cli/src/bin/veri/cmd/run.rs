//! `veri run`: the parts that touch the file system and the system clock.
//! Everything else is in `verilang_cli::run`, which the tests use directly.

use std::io::ErrorKind;
use std::time::{SystemTime, UNIX_EPOCH};

/// The system clock: whole seconds since 1970-01-01 00:00:00 UTC, rounded
/// down. The only place in the workspace that reads a clock.
pub fn system_seconds() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_secs()).unwrap_or(i64::MAX),
        Err(before) => {
            let d = before.duration();
            let whole = i64::try_from(d.as_secs()).unwrap_or(i64::MAX);
            // Before 1970 a part second rounds down, away from zero.
            if d.subsec_nanos() > 0 {
                whole.saturating_neg().saturating_sub(1)
            } else {
                whole.saturating_neg()
            }
        }
    }
}

/// Reads a file as text, or says why it cannot be read: `no such file`,
/// `not UTF-8 text`, or the system's own message.
pub fn read_file(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| match e.kind() {
        ErrorKind::NotFound => "no such file".to_string(),
        ErrorKind::InvalidData => "not UTF-8 text".to_string(),
        _ => e.to_string(),
    })
}

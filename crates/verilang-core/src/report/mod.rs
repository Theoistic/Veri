//! A result as text and as JSON.
//!
//! Trusted for: writing a result exactly as output.md fixes it. The text
//! form ([`to_text`], `RunResult::to_text`) is the primary output; the JSON
//! form ([`to_json`], `RunResult::to_json`) carries the same information,
//! with the tool log and the typed values, for programs to read.
//!
//! Both take the program text as well as the result: an error's line and
//! column, and a check's line, are counted in it.

mod json;
mod text;

#[cfg(test)]
mod tests;

pub use json::{Object, array, error as error_json, number as number_json, string as json_string};
pub use json::{to_json, value as value_json, write_string as write_json_string};
pub use text::{check_line, prove_detail, prove_line, to_text};

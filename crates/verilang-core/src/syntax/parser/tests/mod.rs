//! Tests of the parser: text against a compact print of the tree, and text
//! against the exact rendered error.

mod depth;
mod errors;
mod examples;
mod grammar;
mod random;
mod roundtrip;
mod sexp;
mod trivia;

use super::super::ast::Program;
use super::{UnitNames, parse};

/// The unit spellings the tests know, standing in for the unit table, in a
/// fixed order: some built-in ones, then two a host might declare.
pub(super) const TEST_UNITS: &[&str] = &[
    "m", "km", "cm", "mm", "s", "min", "h", "day", "days", "g", "kg", "L", "mL", "inch", "inches",
    "N", "USD", "EUR", "degC", "degF", "months", "apples",
];

/// Rejected spellings and their hints, as units.md section 8 has them.
pub(super) const TEST_REJECTED: &[(&str, &str)] = &[
    ("gallon", "say which: us_gallon or imperial_gallon"),
    ("gallons", "say which: us_gallon or imperial_gallon"),
    ("ton", "say which: tonne (1000 kg), short_ton or long_ton"),
    ("l", "use L for litre"),
];

/// The units the tests read with.
pub(super) fn units() -> UnitNames {
    let mut u = UnitNames::new();
    for s in TEST_UNITS {
        u.add(s);
    }
    for (s, h) in TEST_REJECTED {
        u.reject(s, h);
    }
    u
}

/// Parses with the test units, failing the test on an error.
pub(super) fn tree(source: &str) -> Program {
    match parse(source, &units()) {
        Ok(p) => p,
        Err(d) => panic!("{source:?} did not parse:\n{}", d.render(source)),
    }
}

/// The program as a compact print, one statement per line.
pub(super) fn sx(source: &str) -> String {
    sexp::program(&tree(source))
}

/// The error of `source` as printed, or `(no error)`.
pub(super) fn err(source: &str) -> String {
    match parse(source, &units()) {
        Ok(_) => "(no error)".to_string(),
        Err(d) => d.render(source),
    }
}

/// The kind name of the error of `source`, or `ok`.
pub(super) fn kind(source: &str) -> &'static str {
    match parse(source, &units()) {
        Ok(_) => "ok",
        Err(d) => d.kind.name(),
    }
}

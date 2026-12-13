//! Setup files: output.md section 7, "Setup files".
//!
//! [`parse_setup`] turns the text of a `.setup` file into a [`Setup`]. The
//! tool signatures and unit lines are read with the parser of
//! `verilang-core` so that a malformed one is reported here, with its line;
//! the canned arguments and results are Veri values, kept as text with their
//! line numbers for the interpreter to read.
//!
//! Decisions where the document is silent:
//!
//! - A line is ended by a line feed; a carriage return before it, spaces at
//!   its end, and a byte-order mark at the very start are ignored. Blank lines
//!   are ignored everywhere, also between a tool and its result lines.
//! - The document gives no comments for setup files, so there are none: a
//!   line starting with `--` is not a setup line.
//! - A line is indented when it starts with a space or a tab. An indented line
//!   is a result line of the last `tool` line, and must have one directly
//!   above it, blank lines aside.
//! - `unit <unit body>` declares a unit, as a `unit` statement does and as a
//!   host's `Session::declare_unit` does (implementation-guide.md section
//!   6.10); output.md does not list this line. Its spellings may be used in
//!   later tool signatures.
//! - Arguments are split at commas outside brackets and text, and each is
//!   trimmed, so `"a",  "b"` is read like `"a", "b"`. Results are split from
//!   the arguments at the first ` -> ` outside brackets and text. A tool with
//!   no parameters has result lines `-> value`.
//! - `now <moment>` fixes the clock that `today()` and `now()` read, as
//!   `--now` does (see `clock`); it may appear once. The moment is kept as
//!   text, read when the session is set up.
//! - Each limit, `without math`, and each tool name may appear once. Two
//!   result lines of one tool may not have the same argument texts; whether
//!   two different texts are the same value (`2.5` and `2.50`) is for the
//!   interpreter to decide when it reads them.

use verilang_core::library::UnitRegistry;
use verilang_core::syntax::{UnitNames, parse_tool_signature, parse_unit_body};

use crate::args::{LIMIT_NAMES, LimitSettings, LimitValueError};

/// The contents of a setup file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Setup {
    /// The limits the file sets.
    pub limits: LimitSettings,
    /// `without math`: leave the mathematics library out.
    pub without_math: bool,
    /// The `unit` lines, the text after `unit `, in order.
    pub units: Vec<SetupLine>,
    /// The tools, in order.
    pub tools: Vec<SetupTool>,
    /// `now <moment>`: the moment the clock is fixed to, as written.
    pub now: Option<SetupLine>,
}

/// A piece of text from one line of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupLine {
    /// The line, counted from 1.
    pub line: usize,
    /// The text.
    pub text: String,
}

/// A `tool` line and the result lines below it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupTool {
    /// The line of `tool`, counted from 1.
    pub line: usize,
    /// The tool's name.
    pub name: String,
    /// How many parameters the signature has.
    pub params: usize,
    /// The signature as written, without `tool`: what
    /// `Session::declare_tool` takes.
    pub signature: String,
    /// The canned results, in order.
    pub results: Vec<CannedResult>,
}

/// One indented line below a tool: the arguments of one call and its result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CannedResult {
    /// The line, counted from 1.
    pub line: usize,
    /// The arguments as written, one text per parameter.
    pub arguments: Vec<String>,
    /// The result as written.
    pub result: String,
}

/// A line of a setup file that cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupError {
    /// The line, counted from 1.
    pub line: usize,
    /// What is wrong, lower case, with no full stop.
    pub message: String,
}

impl core::fmt::Display for SetupError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// Reads the text of a setup file.
///
/// Never panics, on any text.
pub fn parse_setup(text: &str) -> Result<Setup, SetupError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut setup = Setup::default();
    let mut units = UnitRegistry::new().unit_names();
    // The lines where each limit and `without math` were set.
    let mut set_at: Vec<(&str, usize)> = Vec::new();
    // Whether result lines may follow: true after a `tool` line.
    let mut in_tool = false;
    for (index, raw) in text.split('\n').enumerate() {
        let line = index.saturating_add(1);
        let raw = raw.strip_suffix('\r').unwrap_or(raw).trim_end();
        let fail = |message: String| SetupError { line, message };
        if raw.trim_start().is_empty() {
            continue;
        }
        if raw.starts_with([' ', '\t']) {
            let tool = match setup.tools.last_mut() {
                Some(tool) if in_tool => tool,
                _ => return Err(fail("a result line must follow a tool line".into())),
            };
            let result = canned(raw.trim_start(), tool, line).map_err(fail)?;
            tool.results.push(result);
            continue;
        }
        in_tool = false;
        let (word, rest) = match raw.split_once([' ', '\t']) {
            Some((word, rest)) => (word, rest.trim_start()),
            None => (raw, ""),
        };
        if word == "without" && rest == "math" {
            if let Some(first) = first_line(&set_at, "without math") {
                return Err(fail(format!(
                    "without math is given twice, first at line {first}"
                )));
            }
            set_at.push(("without math", line));
            setup.without_math = true;
        } else if let Some(&name) = LIMIT_NAMES.iter().find(|n| **n == word) {
            if let Some(first) = first_line(&set_at, name) {
                return Err(fail(format!("{name} is set twice, first at line {first}")));
            }
            if rest.is_empty() {
                return Err(fail(format!("{name} needs a whole number")));
            }
            setup.limits.set(name, rest).map_err(|e| match e {
                LimitValueError::NotWhole => {
                    fail(format!("{name} needs a whole number, found {rest}"))
                }
                LimitValueError::TooLarge => fail(format!("{name} is too large: {rest}")),
            })?;
            set_at.push((name, line));
        } else if word == "now" {
            if let Some(first) = &setup.now {
                return Err(fail(format!(
                    "now is given twice, first at line {}",
                    first.line
                )));
            }
            if rest.is_empty() {
                return Err(fail("now needs a moment".into()));
            }
            setup.now = Some(SetupLine {
                line,
                text: rest.to_string(),
            });
        } else if word == "tool" {
            if rest.is_empty() {
                return Err(fail("tool needs a signature".into()));
            }
            let signature = parse_tool_signature(rest, &units)
                .map_err(|d| fail(format!("in the tool signature: {d}")))?;
            let name = signature.name.as_str();
            if let Some(first) = setup.tools.iter().find(|t| t.name == name) {
                return Err(fail(format!(
                    "tool {name} is declared twice, first at line {}",
                    first.line
                )));
            }
            setup.tools.push(SetupTool {
                line,
                name: name.to_string(),
                params: signature.params.len(),
                signature: rest.to_string(),
                results: Vec::new(),
            });
            in_tool = true;
        } else if word == "unit" {
            if rest.is_empty() {
                return Err(fail("unit needs a unit".into()));
            }
            let decl = parse_unit_body(rest, &units)
                .map_err(|d| fail(format!("in the unit line: {d}")))?;
            add_units(&mut units, &decl.spellings);
            setup.units.push(SetupLine {
                line,
                text: rest.to_string(),
            });
        } else {
            return Err(fail(format!("not a setup line: {raw}")));
        }
    }
    Ok(setup)
}

fn add_units(units: &mut UnitNames, spellings: &[verilang_core::syntax::ast::Ident]) {
    for s in spellings {
        units.add(s.as_str());
    }
}

fn first_line(set_at: &[(&str, usize)], name: &str) -> Option<usize> {
    set_at.iter().find(|(n, _)| *n == name).map(|(_, l)| *l)
}

/// Reads one result line, without its indentation, for `tool`.
fn canned(text: &str, tool: &SetupTool, line: usize) -> Result<CannedResult, String> {
    let (arguments, result) = if let Some(result) = text.strip_prefix("-> ") {
        ("", result)
    } else {
        match top_level_find(text, " -> ") {
            Some(at) => (
                text.get(..at).unwrap_or(""),
                text.get(at.saturating_add(4)..).unwrap_or(""),
            ),
            None => {
                return Err("a result line needs -> between the arguments and the result".into());
            }
        }
    };
    let result = result.trim();
    if result.is_empty() {
        return Err("a result line needs a result after ->".into());
    }
    let arguments: Vec<String> = if arguments.trim().is_empty() {
        Vec::new()
    } else {
        split_top_level_commas(arguments)
            .into_iter()
            .map(|a| a.trim().to_string())
            .collect()
    };
    if arguments.iter().any(String::is_empty) {
        return Err("a result line has an empty argument".into());
    }
    if arguments.len() != tool.params {
        let plural = if tool.params == 1 { "" } else { "s" };
        return Err(format!(
            "{} takes {} argument{plural}, found {}",
            tool.name,
            tool.params,
            arguments.len()
        ));
    }
    if let Some(first) = tool.results.iter().find(|r| r.arguments == arguments) {
        let call = if arguments.is_empty() {
            "the call with no arguments".to_string()
        } else {
            arguments.join(", ")
        };
        return Err(format!(
            "{call} already has a result, at line {}",
            first.line
        ));
    }
    Ok(CannedResult {
        line,
        arguments,
        result: result.to_string(),
    })
}

/// The byte offsets of `text` that are outside brackets and text literals,
/// each with its character.
fn top_level(text: &str) -> Vec<(usize, char)> {
    let mut out = Vec::new();
    let mut depth: u32 = 0;
    let mut in_text = false;
    let mut escaped = false;
    for (at, c) in text.char_indices() {
        if in_text {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_text = false;
            }
            continue;
        }
        match c {
            '"' => in_text = true,
            '(' | '[' | '{' => depth = depth.saturating_add(1),
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push((at, c)),
            _ => {}
        }
    }
    out
}

/// The first byte offset of `needle` in `text` that starts outside brackets
/// and text literals.
fn top_level_find(text: &str, needle: &str) -> Option<usize> {
    top_level(text)
        .into_iter()
        .map(|(at, _)| at)
        .find(|&at| text.get(at..).is_some_and(|rest| rest.starts_with(needle)))
}

/// `text` split at commas outside brackets and text literals.
fn split_top_level_commas(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (at, c) in top_level(text) {
        if c == ',' {
            parts.push(text.get(start..at).unwrap_or(""));
            start = at.saturating_add(1);
        }
    }
    parts.push(text.get(start..).unwrap_or(""));
    parts
}

#[cfg(test)]
mod tests;

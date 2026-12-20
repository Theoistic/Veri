//! The interactive prompt: `veri` with no arguments (output.md section 7:
//! "keeps the text entered so far and runs it again with each new line").
//!
//! [`repl`] is a function over a line reader and an output writer, so the
//! tests drive it with scripted input. Each line is added to the text kept
//! so far, and the whole text is run again in a fresh run of one session
//! (the mathematics library installed, the default limits, the clock of the
//! clock flags or the system clock); its result is printed as `veri run`
//! prints it. Each run reads the clock afresh.
//!
//! Decisions where the document is silent:
//!
//! - **What is kept.** A line is kept when the text with it runs without
//!   error, or when the only error is `no_output` (`let x = 3` alone has
//!   nothing to report yet). Then nothing is printed for `no_output`, and the
//!   whole result otherwise, every `check` line again included, since the
//!   text is run again.
//! - **Errors.** A line whose text ends in any other error is not kept: the
//!   error is printed, with its line and column counted in the whole text,
//!   and the text kept so far stays as it was, so the line can be typed
//!   again.
//! - **Statements over several lines.** When the text with a line fails only
//!   because it ends too soon (an error at the very end of the text, or a
//!   bracket not yet closed), the line is held and the next line continues
//!   it, so a long statement may be typed over several lines. An empty line
//!   ends the wait: the held lines are run, and their error, if any, shown.
//! - **Blank lines and the end.** An empty line with nothing held does
//!   nothing. The prompt ends at the end of the input; held lines are then
//!   run as they are.
//! - **The prompt** `> ` (`. ` while lines are held) is printed before each
//!   line when `prompt` is set: `main.rs` sets it when standard input is a
//!   terminal.

use std::io::{self, BufRead, Write};

use verilang_core::Session;
use verilang_core::syntax::{Diagnostic, ErrorKind, Phase};

use crate::args::LimitSettings;
use crate::clock::ClockOptions;
use crate::run::configure_with_clock;
use crate::setup::Setup;

/// The prompt before a line.
const PROMPT: &str = "> ";
/// The prompt before a line that continues held lines.
const CONTINUE: &str = ". ";

/// True when `error` only says that `text` ends too soon.
fn ends_too_soon(error: &Diagnostic, text: &str) -> bool {
    if error.kind.info().phase != Phase::Reading {
        return false;
    }
    if error.kind == ErrorKind::UnclosedBracket {
        return true;
    }
    error
        .span
        .is_some_and(|s| usize::try_from(s.start).unwrap_or(usize::MAX) >= text.trim_end().len())
}

/// What one run of the text gives.
enum Outcome {
    /// Keep the text and print this (maybe nothing).
    Keep(String),
    /// Hold the line: the statement goes on.
    Hold,
    /// Drop the line and print the error.
    Drop(String),
}

fn run(session: &mut Session, text: &str, may_hold: bool) -> Outcome {
    let result = session.run(text);
    match &result.error {
        None => Outcome::Keep(result.to_text(text)),
        Some(e) if e.kind == ErrorKind::NoOutput => Outcome::Keep(String::new()),
        Some(e) if may_hold && ends_too_soon(e, text) => Outcome::Hold,
        Some(_) => Outcome::Drop(result.to_text(text)),
    }
}

/// Runs the interactive prompt over `input` until its end, writing results
/// (and, with `prompt`, the prompts) to `out`. The runs use the session's
/// default stack allowance, which a thread of 1 MB holds, and have no clock.
pub fn repl<R: BufRead, W: Write>(input: R, out: &mut W, prompt: bool) -> io::Result<()> {
    repl_with_stack(input, out, prompt, None, &ClockOptions::default())
}

/// [`repl`], each run allowed `stack_allowance` bytes of native stack when
/// given (`Session::set_stack_allowance`): what a thread with a larger stack
/// may allow, as `veri`'s own thread does with
/// [`crate::run::stack_allowance`]; the clock set from `clock`. A clock
/// that cannot be used is an error of kind `InvalidInput`.
pub fn repl_with_stack<R: BufRead, W: Write>(
    mut input: R,
    out: &mut W,
    prompt: bool,
    stack_allowance: Option<usize>,
    clock: &ClockOptions,
) -> io::Result<()> {
    let mut session = configure_with_clock(&Setup::default(), &LimitSettings::default(), clock)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    if let Some(bytes) = stack_allowance {
        session.set_stack_allowance(bytes);
    }
    let mut kept = String::new();
    let mut held = String::new();
    let mut line = String::new();
    loop {
        if prompt {
            out.write_all(if held.is_empty() { PROMPT } else { CONTINUE }.as_bytes())?;
            out.flush()?;
        }
        line.clear();
        let at_end = input.read_line(&mut line)? == 0;
        let text = line.trim_end_matches(['\n', '\r']);
        let finishing = at_end || text.trim().is_empty();
        if finishing && held.is_empty() {
            if at_end {
                return Ok(());
            }
            continue;
        }
        let mut candidate = format!("{kept}{held}");
        if !finishing {
            candidate.push_str(text);
            candidate.push('\n');
        }
        match run(&mut session, &candidate, !finishing) {
            Outcome::Keep(shown) => {
                kept = candidate;
                held.clear();
                if !shown.is_empty() {
                    writeln!(out, "{shown}")?;
                }
            }
            Outcome::Hold => {
                held.push_str(text);
                held.push('\n');
            }
            Outcome::Drop(shown) => {
                held.clear();
                writeln!(out, "{shown}")?;
            }
        }
        out.flush()?;
        if at_end {
            return Ok(());
        }
    }
}

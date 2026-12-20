//! `veri run`: a program and its setup file in, the result out
//! (output.md section 7, "Command-line behaviour").
//!
//! The work is done by functions from text to text, so that the corpus
//! runner and the snapshot tests use exactly what `veri run` uses:
//!
//! - [`configure`] turns a [`Setup`] and the limit flags into a [`Session`],
//!   and [`configure_with_clock`] also sets its clock from the clock flags
//!   and the system clock (`clock`);
//! - [`run_program`] runs a program text with a setup text, on a thread with
//!   a larger stack, and gives the standard output, standard error and exit
//!   code; its clock is only the setup file's `now` line, as the corpus
//!   runner needs, and [`run_program_with_clock`] takes the clock options
//!   of `veri run`;
//! - [`run_command`] does the same for a [`RunArgs`], reading the files with
//!   the reader it is given;
//!
//! Decisions where the documents are silent:
//!
//! - A setup file that cannot be used (a malformed line, a unit or tool that
//!   cannot be declared, a canned value that is not a value) is a command
//!   used wrongly: nothing on standard output, a message on standard error
//!   naming the file and line, exit code 2.
//! - Canned arguments and results are read as Veri values by running
//!   `answer <text>` in a scratch session with the default limits and the
//!   setup's units. A call's arguments match a canned line when they are
//!   equal values (`value::Value`'s equality: `2.5` matches `2.50`, `1 km`
//!   matches `1000 m`). The result is returned as written; the evaluator
//!   checks it against the declared type.
//! - A call with no canned line fails with `no result given for …`, the
//!   arguments printed in full and joined by `, ` (output.md section 7).
//! - The interpreter runs on a thread with a 1 GiB stack (reserved, not
//!   committed: only what a run touches takes memory), and a run may use as
//!   much of it as its memory limit, at least [`STACK_FLOOR`] and at most
//!   all of it but 16 MiB ([`STACK_ALLOWANCE`]), before it stops with
//!   `too_deep_calls` ([`stack_allowance`]). If that thread cannot be started or ends by
//!   unwinding, the output is the `internal` error and the exit code 1.
//! - A file that cannot be read gives `cannot read <file>: <why>` on
//!   standard error, with `no such file` and `not UTF-8 text` for the two
//!   common causes, and exit code 2.

use std::rc::Rc;

use verilang_core::budget::Limits;
use verilang_core::host::ToolError;
use verilang_core::syntax::{Diagnostic, ErrorKind};
use verilang_core::types::Types;
use verilang_core::{Session, Value};

use crate::args::{LimitSettings, RunArgs};
use crate::clock::{ClockOptions, SystemClock, set_clock};
use crate::exit::Exit;
use crate::setup::{Setup, SetupTool, parse_setup};

/// What a command prints and how it ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// Standard output.
    pub stdout: String,
    /// Standard error.
    pub stderr: String,
    /// The exit code.
    pub exit: Exit,
}

impl Output {
    /// Nothing on standard output, `message` and a line feed on standard
    /// error, exit code 2.
    pub(crate) fn used_wrongly(message: impl Into<String>) -> Output {
        let mut stderr = message.into();
        stderr.push('\n');
        Output {
            stdout: String::new(),
            stderr,
            exit: Exit::UsedWrongly,
        }
    }
}

/// The stack of the thread the interpreter runs on: 1 GiB, reserved and
/// committed only as it is used.
pub const STACK_BYTES: usize = 1024 * 1024 * 1024;

/// The native stack a run on that thread may use
/// (`Session::set_stack_allowance`): all of it but a margin of 16 MiB, which
/// holds what a run does after its last check of the stack, and the
/// command's own frames below the run.
pub const STACK_ALLOWANCE: usize = STACK_BYTES - 16 * 1024 * 1024;

/// The least native stack a run may use, whatever its memory limit.
pub const STACK_FLOOR: usize = 64 * 1024 * 1024;

/// The native stack a run with this memory limit may use: the memory limit,
/// so that the stack too is inside the memory budget, but at least
/// [`STACK_FLOOR`] and at most [`STACK_ALLOWANCE`].
pub fn stack_allowance(limits: &Limits) -> usize {
    usize::try_from(limits.memory_bytes)
        .unwrap_or(usize::MAX)
        .clamp(STACK_FLOOR, STACK_ALLOWANCE)
}

/// The limits of a run: the defaults, then the setup file's, then the flags'.
pub fn limits(setup: &Setup, flags: &LimitSettings) -> Limits {
    flags.apply(setup.limits.apply(Limits::DEFAULT))
}

/// A canned call: the arguments and the result, as values.
type Canned = Vec<(Vec<Value>, Value)>;

/// Reads one canned text as a value, in `scratch`.
fn canned_value(scratch: &mut Session, text: &str, line: usize) -> Result<Value, String> {
    let program = format!("answer {text}");
    let result = scratch.run(&program);
    match (&result.error, &result.answer) {
        (None, Some(v)) => Ok(v.clone()),
        (Some(d), _) => Err(format!("line {line}: {text} is not a value: {d}")),
        (None, None) => Err(format!("line {line}: {text} is not a value")),
    }
}

/// The canned calls of one tool, read as values.
fn canned_calls(scratch: &mut Session, tool: &SetupTool) -> Result<Canned, String> {
    let mut calls = Vec::with_capacity(tool.results.len());
    for r in &tool.results {
        let mut arguments = Vec::with_capacity(r.arguments.len());
        for a in &r.arguments {
            arguments.push(canned_value(scratch, a, r.line)?);
        }
        let result = canned_value(scratch, &r.result, r.line)?;
        calls.push((arguments, result));
    }
    Ok(calls)
}

/// The tool function of a setup tool: looks the call's arguments up among
/// the canned calls.
fn canned_tool(calls: Canned) -> impl FnMut(&[Value]) -> Result<Value, ToolError> + 'static {
    let types = Rc::new(Types::new());
    move |args: &[Value]| {
        calls
            .iter()
            .find(|(canned, _)| canned.as_slice() == args)
            .map(|(_, result)| result.clone())
            .ok_or_else(|| {
                let written: Vec<String> = args.iter().map(|a| a.full_text(&types)).collect();
                ToolError::new(format!("no result given for {}", written.join(", ")))
            })
    }
}

/// A session configured as a setup file and the limit flags say: limits in
/// the order defaults, setup, flags; the mathematics library unless the
/// setup says `without math`; the setup's units; its tools with their canned
/// results; the clock its `now` line fixes, and no clock without one. The
/// error names the line of the setup file.
pub fn configure(setup: &Setup, flags: &LimitSettings) -> Result<Session, String> {
    configure_with_clock(setup, flags, &ClockOptions::default())
}

/// [`configure`], the clock set from the clock flags, the setup file's
/// `now` line and the system clock, in that order (`clock`). An error about
/// `--now` names the flag, and one about a setup line its line.
pub fn configure_with_clock(
    setup: &Setup,
    flags: &LimitSettings,
    clock: &ClockOptions,
) -> Result<Session, String> {
    let mut session = Session::new(limits(setup, flags));
    if !setup.without_math {
        session.install_math(verilang_core::math::engine());
    }
    let mut scratch = Session::new(Limits::DEFAULT);
    for unit in &setup.units {
        let declare = |s: &mut Session| {
            s.declare_unit(&unit.text)
                .map_err(|d| format!("line {}: in the unit line: {d}", unit.line))
        };
        declare(&mut session)?;
        declare(&mut scratch)?;
    }
    for tool in &setup.tools {
        let calls = canned_calls(&mut scratch, tool)?;
        session
            .declare_tool(&tool.signature, "", canned_tool(calls))
            .map_err(|d| format!("line {}: in the tool signature: {d}", tool.line))?;
    }
    set_clock(&mut session, &mut scratch, setup.now.as_ref(), clock)?;
    Ok(session)
}

/// The `internal` error as the text form prints it.
pub(crate) fn internal_text() -> String {
    internal_diagnostic().render("")
}

pub(crate) fn internal_diagnostic() -> Diagnostic {
    Diagnostic::nowhere(ErrorKind::Internal, &[]).hint(0, &[])
}

/// Runs a program: what `veri run` does once its files are read. `setup` is
/// the setup file's name, for messages, and its text. The text form (or the
/// JSON form with `json`) and a line feed go to standard output; the exit
/// code is 1 when the program has an error.
pub fn run_program(
    program: &str,
    setup: Option<(&str, &str)>,
    flags: &LimitSettings,
    json: bool,
) -> Output {
    run_program_with_clock(program, setup, flags, json, &ClockOptions::default())
}

/// [`run_program`] with the clock options of `veri run`. A clock that
/// cannot be used is a command used wrongly; the message names `--now`, or
/// the setup file and its line.
pub fn run_program_with_clock(
    program: &str,
    setup: Option<(&str, &str)>,
    flags: &LimitSettings,
    json: bool,
    clock: &ClockOptions,
) -> Output {
    let (setup_name, parsed) = match setup {
        None => (String::new(), Setup::default()),
        Some((name, text)) => match parse_setup(text) {
            Ok(s) => (name.to_string(), s),
            Err(e) => return Output::used_wrongly(format!("{name}: {e}")),
        },
    };
    let program = program.to_string();
    let flags = *flags;
    let clock = clock.clone();
    let work = move || -> Result<(String, bool), String> {
        let mut session = configure_with_clock(&parsed, &flags, &clock)
            .map_err(|e| with_setup_name(&setup_name, e))?;
        session.set_stack_allowance(stack_allowance(&session.limits()));
        let result = session.run(&program);
        let text = if json {
            result.to_json(&program)
        } else {
            result.to_text(&program)
        };
        Ok((text, result.is_ok()))
    };
    let joined = std::thread::Builder::new()
        .name("veri".to_string())
        .stack_size(STACK_BYTES)
        .spawn(work)
        .map(|handle| handle.join());
    match joined {
        Ok(Ok(Ok((mut text, ok)))) => {
            text.push('\n');
            Output {
                stdout: text,
                stderr: String::new(),
                exit: if ok { Exit::Success } else { Exit::Failure },
            }
        }
        Ok(Ok(Err(setup_problem))) => Output::used_wrongly(setup_problem),
        Ok(Err(_)) | Err(_) => Output {
            stdout: if json {
                verilang_core::session::failed(internal_diagnostic()).to_json("") + "\n"
            } else {
                format!("{}\n", internal_text())
            },
            stderr: String::new(),
            exit: Exit::Failure,
        },
    }
}

/// A message about the session's setup, with the setup file's name in front
/// unless it is about `--now` or the system clock, which no setup file
/// holds.
pub(crate) fn with_setup_name(setup_name: &str, message: String) -> String {
    if message.starts_with("--now")
        || message.starts_with("the system clock")
        || setup_name.is_empty()
    {
        message
    } else {
        format!("{setup_name}: {message}")
    }
}

/// Reads a file for a command: its text, or why it cannot be read.
pub type ReadFile<'a> = dyn FnMut(&str) -> Result<String, String> + 'a;

/// `veri run` with its arguments, reading the program and the setup file
/// with `read`; `system` is the system clock, if there is one.
pub fn run_command(args: &RunArgs, read: &mut ReadFile<'_>, system: Option<SystemClock>) -> Output {
    let program = match read(&args.file) {
        Ok(t) => t,
        Err(why) => return Output::used_wrongly(format!("cannot read {}: {why}", args.file)),
    };
    let setup = match &args.setup {
        None => None,
        Some(name) => match read(name) {
            Ok(t) => Some((name.as_str(), t)),
            Err(why) => return Output::used_wrongly(format!("cannot read {name}: {why}")),
        },
    };
    let clock = ClockOptions {
        flags: args.clock.clone(),
        system,
    };
    run_program_with_clock(
        &program,
        setup.as_ref().map(|(name, text)| (*name, text.as_str())),
        &args.limits,
        args.json,
        &clock,
    )
}

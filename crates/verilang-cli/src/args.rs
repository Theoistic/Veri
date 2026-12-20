//! The command line, as output.md section 7, "Command-line behaviour", gives
//! it: commands, flags and limit flags.
//!
//! [`parse_args`] is a pure function from the arguments after the program
//! name to a [`Command`] or a [`UsageError`]. It reads no file.
//!
//! Decisions where the document is silent:
//!
//! - Flags and the file may come in any order; each flag at most once; a
//!   flag's value is the next argument (`--steps 5000`, not `--steps=5000`).
//! - The standard input marker works for running, checking and formatting.
//! - A limit flag wins over the same limit in a setup file: the flag changes
//!   one limit "for a single run", the setup file is the case's standing
//!   configuration. The clock flags win over a setup file's `now` line in
//!   the same way.
//! - The interactive prompt takes the clock flags too: `veri --offset 1`.
//! - `--now` and `--offset` cannot be used together, nor either with
//!   `--no-clock`; `--offset` reads a number as `offset(…)` takes it, and
//!   `--now` is read when the session is set up (`clock`).
//! - `veri batch` takes the flags of `veri run` but `--json` and the file,
//!   and applies them to every request of the stream.

use verilang_core::budget::Limits;

use crate::clock::{ClockFlags, parse_offset};

/// What `main` prints on standard error after a usage error.
pub const USAGE: &str = "usage:
  veri run [--json] [--setup <file>] [--now <moment> | --offset <hours> | --no-clock] [--steps N] [--memory N] [--tool-calls N] [--depth N] [--digits N] <file>
  veri check [--json] [--setup <file>] [--now <moment> | --offset <hours> | --no-clock] <file>
  veri format <file>
  veri format -
  veri format --check <file>
  veri grammar [--ebnf | --textmate | --model]
  veri batch [--setup <file>] [--now <moment> | --offset <hours> | --no-clock] [--steps N] [--memory N] [--tool-calls N] [--depth N] [--digits N]
  veri capabilities | --version | --help
  Use - as the program file to read standard input.
  veri [--now <moment> | --offset <hours> | --no-clock]";

/// One command line, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Print command usage.
    Help,
    /// Print the package version.
    Version,
    /// Describe the interpreter for a host.
    Capabilities,
    /// Stream JSON strings in and JSON reports out.
    Batch(BatchArgs),
    /// `veri run <file>`.
    Run(RunArgs),
    /// `veri check <file>`.
    Check(CheckArgs),
    /// `veri format <file>`, `veri format -`, `veri format --check <file>`.
    Format(FormatArgs),
    /// `veri grammar`, with `--ebnf`, `--textmate` or `--model`.
    Grammar(GrammarForm),
    /// `veri` alone, or with the clock flags: the interactive prompt.
    Repl(ClockFlags),
}

/// The arguments of `veri run`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunArgs {
    /// The program file.
    pub file: String,
    /// `--json`: print the JSON form.
    pub json: bool,
    /// `--setup <file>`.
    pub setup: Option<String>,
    /// The limit flags given.
    pub limits: LimitSettings,
    /// `--now <moment>` or `--offset <hours>`.
    pub clock: ClockFlags,
}

/// The arguments of `veri batch`, applied to every request of the stream.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatchArgs {
    /// `--setup <file>`.
    pub setup: Option<String>,
    /// The limit flags given.
    pub limits: LimitSettings,
    /// `--now <moment>`, `--offset <hours>` or `--no-clock`.
    pub clock: ClockFlags,
}

/// The arguments of `veri check`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckArgs {
    /// Return a structured diagnostic.
    pub json: bool,
    /// The program file.
    pub file: String,
    /// `--setup <file>`.
    pub setup: Option<String>,
    /// `--now <moment>` or `--offset <hours>`.
    pub clock: ClockFlags,
}

/// The arguments of `veri format`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatArgs {
    /// Where the program comes from.
    pub input: Input,
    /// `--check`: write nothing, exit with 1 if the text is not canonical.
    pub check: bool,
}

/// Where `veri format` reads its program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// A file, rewritten in place unless `--check` is given.
    File(String),
    /// `-`: standard input, written to standard output.
    Stdin,
}

/// Which grammar `veri grammar` prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrammarForm {
    /// GBNF, the default.
    Gbnf,
    /// `--ebnf`: W3C EBNF.
    Ebnf,
    /// `--textmate`: the TextMate grammar.
    TextMate,
    /// `--model`: the GBNF profile for generation, in canonical layout.
    Model,
}

/// The limits a command line or a setup file sets; `None` keeps the value
/// already there (output.md section 7, "Limits").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LimitSettings {
    /// `--steps N` / `steps N`.
    pub steps: Option<u64>,
    /// `--memory N` / `memory N`, in MiB.
    pub memory_mib: Option<u64>,
    /// `--tool-calls N` / `tool-calls N`.
    pub tool_calls: Option<u32>,
    /// `--depth N` / `depth N`.
    pub depth: Option<u32>,
    /// `--digits N` / `digits N`.
    pub digits: Option<u64>,
}

/// The names of the limits, as flags without their dashes and as setup lines.
pub(crate) const LIMIT_NAMES: [&str; 5] = ["steps", "memory", "tool-calls", "depth", "digits"];

/// Why a limit value was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LimitValueError {
    /// Not a whole number written with digits alone.
    NotWhole,
    /// More than the limit can hold.
    TooLarge,
}

impl LimitSettings {
    /// The limits `base` with every limit set here put in its place.
    pub fn apply(&self, base: Limits) -> Limits {
        let mut limits = base;
        if let Some(steps) = self.steps {
            limits.steps = steps;
        }
        if let Some(mib) = self.memory_mib {
            // `set` refuses a value whose bytes overflow, so this holds.
            limits.memory_bytes = mib.saturating_mul(MIB);
        }
        if let Some(n) = self.tool_calls {
            limits.tool_calls = n;
        }
        if let Some(n) = self.depth {
            limits.depth = n;
        }
        if let Some(n) = self.digits {
            limits.number_digits = n;
        }
        limits
    }

    /// Whether the limit `name` (one of [`LIMIT_NAMES`]) is already set.
    pub(crate) fn is_set(&self, name: &str) -> bool {
        match name {
            "steps" => self.steps.is_some(),
            "memory" => self.memory_mib.is_some(),
            "tool-calls" => self.tool_calls.is_some(),
            "depth" => self.depth.is_some(),
            "digits" => self.digits.is_some(),
            _ => false,
        }
    }

    /// Sets the limit `name` (one of [`LIMIT_NAMES`]) from the text `value`.
    pub(crate) fn set(&mut self, name: &str, value: &str) -> Result<(), LimitValueError> {
        let n = whole(value)?;
        let small = || u32::try_from(n).map_err(|_| LimitValueError::TooLarge);
        match name {
            "steps" => self.steps = Some(n),
            "memory" => {
                if n.checked_mul(MIB).is_none() {
                    return Err(LimitValueError::TooLarge);
                }
                self.memory_mib = Some(n);
            }
            "tool-calls" => self.tool_calls = Some(small()?),
            "depth" => self.depth = Some(small()?),
            "digits" => self.digits = Some(n),
            _ => return Err(LimitValueError::NotWhole),
        }
        Ok(())
    }
}

/// Bytes in a MiB.
const MIB: u64 = 1024 * 1024;

/// A whole number written with ASCII digits alone, no sign.
fn whole(text: &str) -> Result<u64, LimitValueError> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(LimitValueError::NotWhole);
    }
    text.parse::<u64>().map_err(|_| LimitValueError::TooLarge)
}

/// A command line that cannot be used. Its text is the message `main`
/// prints on standard error; the exit code is 2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageError {
    /// The message, lower case, with no full stop.
    pub message: String,
}

impl UsageError {
    fn new(message: impl Into<String>) -> UsageError {
        UsageError {
            message: message.into(),
        }
    }
}

impl core::fmt::Display for UsageError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.message)
    }
}

/// Reads the arguments that follow the program name.
pub fn parse_args<S: AsRef<str>>(args: &[S]) -> Result<Command, UsageError> {
    let args: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
    let Some((&command, rest)) = args.split_first() else {
        return Ok(Command::Repl(ClockFlags::default()));
    };
    match command {
        "--help" | "-h" if rest.is_empty() => Ok(Command::Help),
        "--version" | "-V" if rest.is_empty() => Ok(Command::Version),
        "capabilities" if rest.is_empty() => Ok(Command::Capabilities),
        "batch" => batch(rest),
        "run" => run(rest),
        "check" => check(rest),
        "format" => format(rest),
        "grammar" => grammar(rest),
        _ if is_flag(command) => repl(&args),
        _ => Err(UsageError::new(format!("unknown command: {command}"))),
    }
}

/// Reads `--now <moment>`, `--offset <hours>` or `--no-clock` at `args[i]`:
/// the index of the flag's last argument, or `None` when `args[i]` is none
/// of them.
fn clock_flag(
    args: &[&str],
    i: usize,
    clock: &mut ClockFlags,
) -> Result<Option<usize>, UsageError> {
    let Some(&arg) = args.get(i) else {
        return Ok(None);
    };
    let next = i.saturating_add(1);
    let at = match arg {
        "--no-clock" => {
            if clock.no_clock {
                return Err(twice(arg));
            }
            clock.no_clock = true;
            i
        }
        "--now" => {
            if clock.now.is_some() {
                return Err(twice(arg));
            }
            let Some(&value) = args.get(next) else {
                return Err(UsageError::new("--now needs a moment"));
            };
            clock.now = Some(value.to_string());
            next
        }
        "--offset" => {
            if clock.offset_minutes.is_some() {
                return Err(twice(arg));
            }
            let Some(&value) = args.get(next) else {
                return Err(UsageError::new("--offset needs a number of hours"));
            };
            clock.offset_minutes = Some(parse_offset(value).map_err(UsageError::new)?);
            next
        }
        _ => return Ok(None),
    };
    if clock.now.is_some() && clock.offset_minutes.is_some() {
        return Err(UsageError::new(
            "--now and --offset cannot be used together",
        ));
    }
    if clock.no_clock && (clock.now.is_some() || clock.offset_minutes.is_some()) {
        return Err(UsageError::new(
            "--no-clock cannot be used with --now or --offset",
        ));
    }
    Ok(Some(at))
}

/// `veri` with flags: the interactive prompt, which takes only the clock
/// flags.
fn repl(args: &[&str]) -> Result<Command, UsageError> {
    let mut clock = ClockFlags::default();
    let mut i = 0;
    while let Some(&arg) = args.get(i) {
        match clock_flag(args, i, &mut clock)? {
            Some(at) => i = at,
            None if is_flag(arg) => {
                return Err(UsageError::new(format!("unknown flag for veri: {arg}")));
            }
            None => {
                return Err(UsageError::new(format!(
                    "the interactive prompt takes no file, found {arg}"
                )));
            }
        }
        i = i.saturating_add(1);
    }
    Ok(Command::Repl(clock))
}

/// Collects the one file argument of `cmd`.
fn take_file(cmd: &str, file: &mut Option<String>, arg: &str) -> Result<(), UsageError> {
    if let Some(first) = file {
        return Err(UsageError::new(format!(
            "veri {cmd} takes one file, found {first} and {arg}"
        )));
    }
    *file = Some(arg.to_string());
    Ok(())
}

/// The required program file or standard input marker.
fn need_file(cmd: &str, file: Option<String>) -> Result<String, UsageError> {
    match file.filter(|f| !f.is_empty()) {
        None => Err(UsageError::new(format!("veri {cmd} needs a file"))),
        Some(f) => Ok(f),
    }
}

/// True for an argument that looks like a flag: it starts with `-` and is
/// not `-` alone.
fn is_flag(arg: &str) -> bool {
    arg.starts_with('-') && arg != "-"
}

fn twice(flag: &str) -> UsageError {
    UsageError::new(format!("{flag} is given twice"))
}

fn unknown_flag(cmd: &str, flag: &str) -> UsageError {
    UsageError::new(format!("unknown flag for veri {cmd}: {flag}"))
}

/// Reads `--setup <file>` at `args[i]`; returns the index of the value.
fn setup_flag(args: &[&str], i: usize, setup: &mut Option<String>) -> Result<usize, UsageError> {
    if setup.is_some() {
        return Err(twice("--setup"));
    }
    let next = i.saturating_add(1);
    match args.get(next) {
        Some(value) if !value.starts_with("--") => {
            *setup = Some((*value).to_string());
            Ok(next)
        }
        _ => Err(UsageError::new("--setup needs a file")),
    }
}

/// Reads a limit flag and its value at `args[i]`: the index of the value,
/// or `None` when `args[i]` is no limit flag.
fn limit_flag(
    args: &[&str],
    i: usize,
    limits: &mut LimitSettings,
) -> Result<Option<usize>, UsageError> {
    let Some(&arg) = args.get(i) else {
        return Ok(None);
    };
    let Some(name) = arg
        .strip_prefix("--")
        .filter(|name| LIMIT_NAMES.contains(name))
    else {
        return Ok(None);
    };
    if limits.is_set(name) {
        return Err(twice(arg));
    }
    let next = i.saturating_add(1);
    let Some(&value) = args.get(next) else {
        return Err(UsageError::new(format!("{arg} needs a whole number")));
    };
    limits.set(name, value).map_err(|e| match e {
        LimitValueError::NotWhole => {
            UsageError::new(format!("{arg} needs a whole number, found {value}"))
        }
        LimitValueError::TooLarge => UsageError::new(format!("{arg} is too large: {value}")),
    })?;
    Ok(Some(next))
}

fn run(args: &[&str]) -> Result<Command, UsageError> {
    let mut out = RunArgs::default();
    let mut file = None;
    let mut i = 0;
    while let Some(&arg) = args.get(i) {
        if arg == "--json" {
            if out.json {
                return Err(twice(arg));
            }
            out.json = true;
        } else if arg == "--setup" {
            i = setup_flag(args, i, &mut out.setup)?;
        } else if let Some(at) = clock_flag(args, i, &mut out.clock)? {
            i = at;
        } else if let Some(at) = limit_flag(args, i, &mut out.limits)? {
            i = at;
        } else if is_flag(arg) {
            return Err(unknown_flag("run", arg));
        } else {
            take_file("run", &mut file, arg)?;
        }
        i = i.saturating_add(1);
    }
    out.file = need_file("run", file)?;
    Ok(Command::Run(out))
}

fn batch(args: &[&str]) -> Result<Command, UsageError> {
    let mut out = BatchArgs::default();
    let mut i = 0;
    while let Some(&arg) = args.get(i) {
        if arg == "--setup" {
            i = setup_flag(args, i, &mut out.setup)?;
        } else if let Some(at) = clock_flag(args, i, &mut out.clock)? {
            i = at;
        } else if let Some(at) = limit_flag(args, i, &mut out.limits)? {
            i = at;
        } else if is_flag(arg) {
            return Err(unknown_flag("batch", arg));
        } else {
            return Err(UsageError::new(format!(
                "veri batch takes no file, found {arg}"
            )));
        }
        i = i.saturating_add(1);
    }
    Ok(Command::Batch(out))
}

fn check(args: &[&str]) -> Result<Command, UsageError> {
    let mut out = CheckArgs::default();
    let mut file = None;
    let mut i = 0;
    while let Some(&arg) = args.get(i) {
        if arg == "--json" {
            if out.json {
                return Err(twice(arg));
            }
            out.json = true;
        } else if arg == "--setup" {
            i = setup_flag(args, i, &mut out.setup)?;
        } else if let Some(at) = clock_flag(args, i, &mut out.clock)? {
            i = at;
        } else if is_flag(arg) {
            return Err(unknown_flag("check", arg));
        } else {
            take_file("check", &mut file, arg)?;
        }
        i = i.saturating_add(1);
    }
    out.file = need_file("check", file)?;
    Ok(Command::Check(out))
}

fn format(args: &[&str]) -> Result<Command, UsageError> {
    let mut check = false;
    let mut file = None;
    for &arg in args {
        if arg == "--check" {
            if check {
                return Err(twice(arg));
            }
            check = true;
        } else if is_flag(arg) {
            return Err(unknown_flag("format", arg));
        } else {
            take_file("format", &mut file, arg)?;
        }
    }
    let input = match file {
        None => {
            return Err(UsageError::new(
                "veri format needs a file, or - for standard input",
            ));
        }
        Some(f) if f == "-" => Input::Stdin,
        Some(f) => Input::File(f),
    };
    Ok(Command::Format(FormatArgs { input, check }))
}

fn grammar(args: &[&str]) -> Result<Command, UsageError> {
    let mut form = GrammarForm::Gbnf;
    for &arg in args {
        let wanted = match arg {
            "--ebnf" => GrammarForm::Ebnf,
            "--textmate" => GrammarForm::TextMate,
            "--model" => GrammarForm::Model,
            _ if is_flag(arg) => return Err(unknown_flag("grammar", arg)),
            _ => {
                return Err(UsageError::new(format!(
                    "veri grammar takes no file, found {arg}"
                )));
            }
        };
        if form == wanted {
            return Err(twice(arg));
        }
        if form != GrammarForm::Gbnf {
            return Err(UsageError::new(
                "--ebnf, --textmate and --model cannot be used together",
            ));
        }
        form = wanted;
    }
    Ok(Command::Grammar(form))
}

#[cfg(test)]
mod tests;

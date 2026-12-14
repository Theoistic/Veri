//! `veri check`: reads and checks a program without running it
//! (output.md section 7, "Command-line behaviour").
//!
//! - No error: `ok` on standard output, exit code 0.
//! - An error while reading or checking: the error as the text form prints
//!   it, exit code 1. It is the same text `veri run` prints for that error.
//! - A file that cannot be read, or a setup file that cannot be used: a
//!   message on standard error, exit code 2.
//!
//! Decision where the document is silent: `--setup <file>` configures the
//! session as `veri run --setup` does (limits, `without math`, units,
//! tools), so that a program's `tool` statements and host units check.
//! Errors the checker reports from literal arguments before a run (output.md
//! section 5) are reported here too; errors that need the program to run
//! are not.

use crate::args::{CheckArgs, LimitSettings};
use crate::clock::ClockOptions;
use crate::command::{Io, on_big_stack};
use crate::exit::Exit;
use crate::run::{Output, configure_with_clock, internal_diagnostic, with_setup_name};
use crate::setup::{Setup, parse_setup};

/// Checks a program: what `veri check` does once its files are read.
/// `setup` is the setup file's name, for messages, and its text. The only
/// clock is the one the setup file's `now` line fixes.
pub fn check_program(program: &str, setup: Option<(&str, &str)>) -> Output {
    check_program_with_clock(program, setup, &ClockOptions::default())
}

/// [`check_program`] with the clock options of `veri check`: a program that
/// calls `today()` or `now()` checks only when there is a clock.
pub fn check_program_with_clock(
    program: &str,
    setup: Option<(&str, &str)>,
    clock: &ClockOptions,
) -> Output {
    check_report(program, setup, clock, false)
}

fn check_report(
    program: &str,
    setup: Option<(&str, &str)>,
    clock: &ClockOptions,
    json: bool,
) -> Output {
    let (setup_name, parsed) = match setup {
        None => (String::new(), Setup::default()),
        Some((name, text)) => match parse_setup(text) {
            Ok(s) => (name.to_string(), s),
            Err(e) => return Output::used_wrongly(format!("{name}: {e}")),
        },
    };
    let program = program.to_string();
    let clock = clock.clone();
    let work = move || -> Result<Result<(), String>, String> {
        let session = configure_with_clock(&parsed, &LimitSettings::default(), &clock)
            .map_err(|e| with_setup_name(&setup_name, e))?;
        Ok(session
            .check(&program)
            .map_err(|d| diagnostic(&d, &program, json)))
    };
    match on_big_stack(work) {
        Some(Ok(Ok(()))) => Output {
            stdout: if json {
                "{\"ok\": true, \"error\": null}\n".into()
            } else {
                "ok\n".into()
            },
            stderr: String::new(),
            exit: Exit::Success,
        },
        Some(Ok(Err(error))) => Output {
            stdout: format!("{error}\n"),
            stderr: String::new(),
            exit: Exit::Failure,
        },
        Some(Err(setup_problem)) => Output::used_wrongly(setup_problem),
        None => Output {
            stdout: diagnostic(&internal_diagnostic(), "", json) + "\n",
            stderr: String::new(),
            exit: Exit::Failure,
        },
    }
}

/// `veri check` with its arguments, reading the files through `io`.
pub fn check_command(args: &CheckArgs, io: &mut dyn Io) -> Output {
    let program = match if args.file == "-" {
        io.read_stdin()
    } else {
        io.read_file(&args.file)
    } {
        Ok(t) => t,
        Err(why) => return Output::used_wrongly(format!("cannot read {}: {why}", args.file)),
    };
    let setup = match &args.setup {
        None => None,
        Some(name) => match io.read_file(name) {
            Ok(t) => Some((name.as_str(), t)),
            Err(why) => return Output::used_wrongly(format!("cannot read {name}: {why}")),
        },
    };
    let clock = ClockOptions {
        flags: args.clock.clone(),
        system: io.system_clock(),
    };
    check_report(
        &program,
        setup.as_ref().map(|(name, text)| (*name, text.as_str())),
        &clock,
        args.json,
    )
}

fn diagnostic(d: &verilang_core::syntax::Diagnostic, program: &str, json: bool) -> String {
    if json {
        verilang_core::report::Object::new()
            .bool("ok", false)
            .raw(
                "error",
                &verilang_core::report::error_json(Some(d), program),
            )
            .end()
    } else {
        d.render(program)
    }
}

//! A whole command line, carried out in process (output.md section 7,
//! "Command-line behaviour").
//!
//! [`execute`] reads the arguments and runs the command, reaching files and
//! standard input only through an [`Io`]: `main.rs` gives it the real file
//! system, the tests a table. The interactive prompt reads its lines as they
//! come; `main.rs` runs it directly (`repl::repl`), and [`execute`] runs it
//! over the whole of standard input, as a pipe would give it.

use crate::args::{Command, USAGE, parse_args};
use crate::check::check_command;
use crate::clock::{ClockOptions, SystemClock};
use crate::exit::Exit;
use crate::format::format_command;
use crate::grammar::grammar_text;
use crate::repl::repl_with_stack;
use crate::run::{Output, STACK_BYTES, run_command};

/// What a command may reach outside itself.
pub trait Io {
    /// The text of a file, or why it cannot be read.
    fn read_file(&mut self, path: &str) -> Result<String, String>;
    /// Replaces a file's text, or says why it cannot.
    fn write_file(&mut self, path: &str, text: &str) -> Result<(), String>;
    /// All of standard input, or why it cannot be read.
    fn read_stdin(&mut self) -> Result<String, String>;
    /// The system clock, which `veri run`, `veri check` and the interactive
    /// prompt read unless a flag or a setup file fixes the clock. `None`,
    /// the default, is no system clock: the tests have none.
    fn system_clock(&self) -> Option<SystemClock> {
        None
    }
}

/// Runs `work` on a thread with the interpreter's large stack. `None` when
/// the thread cannot be started or ends by unwinding.
pub(crate) fn on_big_stack<T, F>(work: F) -> Option<T>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    std::thread::Builder::new()
        .name("veri".to_string())
        .stack_size(STACK_BYTES)
        .spawn(work)
        .ok()?
        .join()
        .ok()
}

/// A whole command line, the arguments after the program name.
pub fn execute<S: AsRef<str>>(args: &[S], io: &mut dyn Io) -> Output {
    let success = |stdout| Output {
        stdout,
        stderr: String::new(),
        exit: Exit::Success,
    };
    match parse_args(args) {
        Ok(Command::Help) => success(format!("{USAGE}\n")),
        Ok(Command::Version) => success(format!("veri {}\n", env!("CARGO_PKG_VERSION"))),
        Ok(Command::Capabilities) => success(crate::batch::capabilities()),
        Ok(Command::Batch(batch)) => {
            let setup = match &batch.setup {
                None => None,
                Some(name) => match io.read_file(name) {
                    Ok(t) => Some((name.clone(), t)),
                    Err(why) => return Output::used_wrongly(format!("cannot read {name}: {why}")),
                },
            };
            let text = match io.read_stdin() {
                Ok(s) => s,
                Err(e) => return Output::used_wrongly(e),
            };
            let clock = io.system_clock();
            let result = on_big_stack(move || {
                let setup = setup.as_ref().map(|(n, t)| (n.as_str(), t.as_str()));
                let session = crate::batch::session(&batch, setup, clock).map_err(Some)?;
                let mut out = Vec::new();
                crate::batch::stream_with(text.as_bytes(), &mut out, session)
                    .map(|()| out)
                    .map_err(|_| None::<String>)
            });
            match result {
                Some(Ok(out)) => success(String::from_utf8_lossy(&out).into_owned()),
                Some(Err(Some(setup_problem))) => Output::used_wrongly(setup_problem),
                _ => Output::used_wrongly("batch input or output failed"),
            }
        }
        Err(e) => Output::used_wrongly(format!("{e}\n{USAGE}")),
        Ok(Command::Run(run)) => {
            let system = io.system_clock();
            run_command(
                &run,
                &mut |path| {
                    if path == "-" {
                        io.read_stdin()
                    } else {
                        io.read_file(path)
                    }
                },
                system,
            )
        }
        Ok(Command::Check(check)) => check_command(&check, io),
        Ok(Command::Format(format)) => format_command(&format, io),
        Ok(Command::Grammar(form)) => Output {
            stdout: grammar_text(form),
            stderr: String::new(),
            exit: Exit::Success,
        },
        Ok(Command::Repl(flags)) => {
            let clock = ClockOptions {
                flags,
                system: io.system_clock(),
            };
            let input = match io.read_stdin() {
                Ok(t) => t,
                Err(why) => {
                    return Output::used_wrongly(format!("cannot read standard input: {why}"));
                }
            };
            let mut out = Vec::new();
            match repl_with_stack(input.as_bytes(), &mut out, false, None, &clock) {
                Ok(()) => Output {
                    stdout: String::from_utf8_lossy(&out).into_owned(),
                    stderr: String::new(),
                    exit: Exit::Success,
                },
                Err(e) => Output::used_wrongly(format!("the interactive prompt failed: {e}")),
            }
        }
    }
}

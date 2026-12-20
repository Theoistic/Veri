//! The `veri` command (output.md section 7, "Command-line behaviour").
//!
//! Reads the arguments and carries the command out with
//! `verilang_cli::execute`, giving it the file system and standard input,
//! then writes what it gives to the standard streams. `veri` with no
//! arguments, or with only the clock flags, is the interactive prompt,
//! which reads standard input line by line as it comes (`cmd::repl`).

mod cmd;

use std::io::Write as _;
use std::process::ExitCode;

use verilang_cli::{Command, Exit, Output, execute, parse_args};

fn main() -> ExitCode {
    let mut args = Vec::new();
    for arg in std::env::args_os().skip(1) {
        match arg.into_string() {
            Ok(a) => args.push(a),
            Err(raw) => {
                let out = Output {
                    stdout: String::new(),
                    stderr: format!(
                        "arguments must be UTF-8 text, found {}\n",
                        raw.to_string_lossy()
                    ),
                    exit: Exit::UsedWrongly,
                };
                return finish(&out);
            }
        }
    }
    if let Ok(Command::Batch(batch)) = parse_args(&args) {
        let setup = match &batch.setup {
            None => None,
            Some(name) => match cmd::run::read_file(name) {
                Ok(t) => Some((name.clone(), t)),
                Err(why) => {
                    return used_wrongly(format!("cannot read {name}: {why}"));
                }
            },
        };
        let worker = std::thread::Builder::new()
            .stack_size(verilang_cli::STACK_BYTES)
            .spawn(move || {
                let setup = setup.as_ref().map(|(n, t)| (n.as_str(), t.as_str()));
                let session =
                    verilang_cli::batch::session(&batch, setup, Some(cmd::run::system_seconds))
                        .map_err(Some)?;
                verilang_cli::batch::stream_with(
                    std::io::stdin().lock(),
                    std::io::stdout().lock(),
                    session,
                )
                .map_err(|_| None::<String>)
            });
        return match worker.map(|t| t.join()) {
            Ok(Ok(Ok(()))) => ExitCode::SUCCESS,
            Ok(Ok(Err(Some(setup_problem)))) => used_wrongly(setup_problem),
            _ => {
                eprintln!("batch input or output failed");
                ExitCode::FAILURE
            }
        };
    }
    if let Ok(Command::Repl(flags)) = parse_args(&args) {
        return ExitCode::from(cmd::repl::interactive(flags));
    }
    let out = execute(&args, &mut cmd::SystemIo);
    finish(&out)
}

/// Nothing on standard output, `message` on standard error, exit code 2.
fn used_wrongly(message: String) -> ExitCode {
    finish(&Output {
        stdout: String::new(),
        stderr: format!("{message}\n"),
        exit: Exit::UsedWrongly,
    })
}

/// Writes the output and gives the exit code. A stream that cannot be
/// written to (a closed pipe) is ignored: there is nowhere left to report it.
fn finish(out: &Output) -> ExitCode {
    let _ = std::io::stdout().lock().write_all(out.stdout.as_bytes());
    let _ = std::io::stdout().lock().flush();
    let _ = std::io::stderr().lock().write_all(out.stderr.as_bytes());
    ExitCode::from(out.exit)
}

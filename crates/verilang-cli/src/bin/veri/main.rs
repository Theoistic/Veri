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
    if let Ok(Command::Batch) = parse_args(&args) {
        let worker = std::thread::Builder::new()
            .stack_size(verilang_cli::STACK_BYTES)
            .spawn(|| {
                verilang_cli::batch::stream(
                    std::io::stdin().lock(),
                    std::io::stdout().lock(),
                    Some(cmd::run::system_seconds),
                )
            });
        return match worker.map(|t| t.join()) {
            Ok(Ok(Ok(()))) => ExitCode::SUCCESS,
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

/// Writes the output and gives the exit code. A stream that cannot be
/// written to (a closed pipe) is ignored: there is nowhere left to report it.
fn finish(out: &Output) -> ExitCode {
    let _ = std::io::stdout().lock().write_all(out.stdout.as_bytes());
    let _ = std::io::stdout().lock().flush();
    let _ = std::io::stderr().lock().write_all(out.stderr.as_bytes());
    ExitCode::from(out.exit)
}

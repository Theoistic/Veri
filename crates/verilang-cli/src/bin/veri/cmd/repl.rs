//! The interactive prompt on the real standard streams. The prompt itself
//! is `verilang_cli::repl`, which the tests drive with scripted input.

use std::io::{IsTerminal as _, Write as _};

use verilang_cli::{ClockFlags, ClockOptions, Exit, STACK_BYTES, repl_with_stack, stack_allowance};
use verilang_core::budget::Limits;

/// Runs the prompt until the end of standard input, with the clock the
/// flags give or the system clock; gives the exit code. The prompts are
/// printed only when standard input is a terminal.
pub fn interactive(flags: ClockFlags) -> u8 {
    let clock = ClockOptions {
        flags,
        system: Some(super::run::system_seconds),
    };
    let work = move || {
        let stdin = std::io::stdin();
        let prompt = stdin.is_terminal();
        let mut out = std::io::stdout().lock();
        repl_with_stack(
            stdin.lock(),
            &mut out,
            prompt,
            Some(stack_allowance(&Limits::DEFAULT)),
            &clock,
        )
        .map_err(|e| e.to_string())
    };
    let joined = std::thread::Builder::new()
        .name("veri".to_string())
        .stack_size(STACK_BYTES)
        .spawn(work)
        .map(|handle| handle.join());
    let problem = match joined {
        Ok(Ok(Ok(()))) => return Exit::Success.code(),
        Ok(Ok(Err(e))) => format!("the interactive prompt failed: {e}"),
        Ok(Err(_)) => "the interactive prompt failed".to_string(),
        Err(e) => format!("the interactive prompt cannot start: {e}"),
    };
    let _ = writeln!(std::io::stderr().lock(), "{problem}");
    Exit::UsedWrongly.code()
}

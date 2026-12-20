//! Veri: what the `veri` command shares between its commands.
//!
//! This is the only crate that touches files and the standard streams. The
//! parts here read no file and no stream themselves: [`args`] turns the
//! command line into a [`Command`], and [`setup`] turns the text of a
//! `.setup` file into a [`Setup`] (output.md section 7, "Command-line
//! behaviour"), [`clock`] sets the clock `today()` and `now()` read, and
//! [`run`], [`check`], [`mod@format`] and [`grammar`] carry out
//! their commands from text to text; [`command`] reads a whole command line,
//! reaching files only through an [`Io`]; [`repl()`] is the interactive
//! prompt over a line reader and a writer. `main.rs` does the reading and
//! writing.

pub mod args;
pub mod batch;
pub mod check;
pub mod clock;
pub mod command;
pub mod exit;
pub mod format;
pub mod grammar;
pub mod repl;
pub mod run;
pub mod setup;

pub use args::{
    BatchArgs, CheckArgs, Command, FormatArgs, GrammarForm, Input, LimitSettings, RunArgs, USAGE,
    UsageError, parse_args,
};
pub use check::{check_command, check_program, check_program_with_clock};
pub use clock::{ClockFlags, ClockOptions, SystemClock};
pub use command::{Io, execute};
pub use exit::Exit;
pub use format::{format_command, format_text, format_with_units};
pub use grammar::{committed, grammar_text};
pub use repl::{repl, repl_with_stack};
pub use run::{
    Output, ReadFile, STACK_ALLOWANCE, STACK_BYTES, STACK_FLOOR, configure, configure_with_clock,
    limits, run_command, run_program, run_program_with_clock, stack_allowance,
};
pub use setup::{CannedResult, Setup, SetupError, SetupLine, SetupTool, parse_setup};

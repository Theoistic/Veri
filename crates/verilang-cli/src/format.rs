//! `veri format`: the canonical layout of grammar.md section 7
//! (output.md section 7, "Command-line behaviour").
//!
//! - `veri format <file>` rewrites the file in place and prints nothing.
//! - `veri format -` reads standard input and prints the program in the
//!   canonical layout on standard output.
//! - `--check` writes nothing and prints nothing; the exit code is 1 when the
//!   text is not already canonical.
//! - A program that does not parse: its error on standard output, exit code
//!   1, the file left unchanged.
//!
//! Decisions where the document is silent:
//!
//! - The program is read with the built-in units only. The document gives
//!   `format` no `--setup`, so a program that uses units a host declares does
//!   not parse here (`unknown_unit`); its own `unit` statements are read as
//!   usual.
//! - `--check` on a program that does not parse prints the error, as plain
//!   `format` does, and exits with 1.
//! - `--check -` checks standard input.
//! - A file already canonical is not written again.
//! - A text that is not canonical only because of carriage returns, a
//!   byte-order mark or trailing spaces is not canonical: the layout has
//!   none of them.

use verilang_core::library::UnitRegistry;
use verilang_core::syntax::{Diagnostic, ErrorKind, UnitNames, parse, print};

use crate::args::{FormatArgs, Input};
use crate::command::{Io, on_big_stack};
use crate::exit::Exit;
use crate::run::{Output, internal_text};

/// The canonical layout of `text`, read with the unit spellings `units`
/// (the program's own `unit` statements are added as they are met), or the
/// error that stops the reading.
pub fn format_with_units(text: &str, units: &UnitNames) -> Result<String, Diagnostic> {
    let formatted = print(&parse(text, units)?);
    // Neither the file writer nor format-on-save may replace a valid
    // program with text that crosses the parser's nesting limit. Only the
    // brackets the layout adds can do that (grammar.md section 7.3), and
    // then the program is left as written.
    match parse(&formatted, units) {
        Ok(_) => Ok(formatted),
        Err(d) if d.kind == ErrorKind::TooDeep => Ok(text.to_string()),
        Err(d) => Err(d),
    }
}

/// The canonical layout of `text`, read with the built-in units, or the
/// error as the text form prints it. Runs on a thread with a large stack.
pub fn format_text(text: &str) -> Result<String, String> {
    let source = text.to_string();
    let work = move || {
        let units = UnitRegistry::new().unit_names();
        format_with_units(&source, &units).map_err(|d| d.render(&source))
    };
    on_big_stack(work).unwrap_or_else(|| Err(internal_text()))
}

/// `veri format` with its arguments, reading and writing through `io`.
pub fn format_command(args: &FormatArgs, io: &mut dyn Io) -> Output {
    let text = match &args.input {
        Input::File(path) => match io.read_file(path) {
            Ok(t) => t,
            Err(why) => return Output::used_wrongly(format!("cannot read {path}: {why}")),
        },
        Input::Stdin => match io.read_stdin() {
            Ok(t) => t,
            Err(why) => return Output::used_wrongly(format!("cannot read standard input: {why}")),
        },
    };
    let canonical = match format_text(&text) {
        Ok(c) => c,
        Err(error) => {
            return Output {
                stdout: format!("{error}\n"),
                stderr: String::new(),
                exit: Exit::Failure,
            };
        }
    };
    let quiet = |exit| Output {
        stdout: String::new(),
        stderr: String::new(),
        exit,
    };
    if args.check {
        return quiet(if canonical == text {
            Exit::Success
        } else {
            Exit::Failure
        });
    }
    match &args.input {
        Input::Stdin => Output {
            stdout: canonical,
            stderr: String::new(),
            exit: Exit::Success,
        },
        Input::File(path) => {
            if canonical != text
                && let Err(why) = io.write_file(path, &canonical)
            {
                return Output::used_wrongly(format!("cannot write {path}: {why}"));
            }
            quiet(Exit::Success)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::format_text;

    /// `1 + if true then 1 else …`, `n` times: two levels each, and one
    /// more pair of brackets each in the canonical layout.
    fn nested_ifs(n: usize) -> String {
        format!("answer {}1\n", "1 + if true then 1 else ".repeat(n))
    }

    #[test]
    fn brackets_the_layout_adds_never_make_a_valid_program_fail() {
        // Within the limit as written, beyond it with the layout's brackets:
        // left as written.
        let program = nested_ifs(100);
        assert_eq!(format_text(&program), Ok(program));
        // Shallow enough for the brackets: formatted.
        let formatted = format_text(&nested_ifs(3)).unwrap();
        assert!(formatted.starts_with("answer 1 + (if true then 1 else 1 + (if"));
        // Beyond the limit as written: the error, in the program's own text.
        let deep = nested_ifs(101);
        let error = format_text(&deep).unwrap_err();
        assert!(error.starts_with("error at line 1, column 2410\n  nested deeper"));
    }
}

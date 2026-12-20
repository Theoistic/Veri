//! The clock that `veri run`, `veri check` and the interactive prompt give a
//! session (output.md section 7, "Command-line behaviour"): what `today()`
//! and `now()` read.
//!
//! The clock is one of:
//!
//! - **fixed** to a moment written as a Veri expression, by `--now <moment>`
//!   or by a setup file's `now <moment>` line;
//! - **the system clock**, shown at the offset `--offset <hours>` gives, or
//!   at offset 0 (UTC) without the flag. Nothing detects the machine's time
//!   zone;
//! - **none**, as `--no-clock` asks: `today()` and `now()` are then the
//!   error `no_clock`.
//!
//! This module never reads the system clock itself: whoever calls it passes
//! a [`SystemClock`], and only `main.rs` has one. The corpus runner and the
//! tests pass none, so a case has a clock only when its setup file has a
//! `now` line.
//!
//! Decisions where the documents are silent:
//!
//! - **Precedence.** `--now`, `--offset` or `--no-clock` replaces a setup
//!   file's `now` line, as a limit flag wins over the same limit in a setup file; with
//!   neither flag the setup file's line is used; with none of the three the
//!   system clock at offset 0, when there is one.
//! - **Reading `--now`.** The text is run as `answer <text>` in a session
//!   with the default limits, the setup file's units, no tools, no clock and
//!   no mathematics library, so it is built from literals and library
//!   calls. It must give a moment to the whole second, and be on one line:
//!   a line break would let a second statement follow the expression.
//! - **The system clock** is read when the run first calls `today()` or
//!   `now()`, to the whole second, rounding down. It is also read once when
//!   the session is set up, so that a clock outside the years 1 to 9999 is
//!   reported as a command used wrongly; a later reading that is refused
//!   gives that first one.

use verilang_core::Session;
use verilang_core::Value;
use verilang_core::host::ClockReading;
use verilang_core::library::offset_minutes;
use verilang_core::num::Rat;

use crate::setup::SetupLine;

/// Reads the system clock: the whole seconds since 1970-01-01 00:00:00 UTC.
pub type SystemClock = fn() -> i64;

/// The clock flags of `veri run`, `veri check`, `veri batch` and the
/// interactive prompt. At most one of the three is set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClockFlags {
    /// `--now <moment>`: the clock fixed to this moment, as written.
    pub now: Option<String>,
    /// `--offset <hours>`: the system clock shown at this offset, in minutes
    /// from UTC.
    pub offset_minutes: Option<i32>,
    /// `--no-clock`: no clock at all, not even a setup file's `now` line.
    pub no_clock: bool,
}

/// Where a command's clock comes from: its flags, and the system clock if
/// the caller has one.
#[derive(Clone, Debug, Default)]
pub struct ClockOptions {
    /// The clock flags given.
    pub flags: ClockFlags,
    /// The system clock; `None` in the tests and the corpus runner.
    pub system: Option<SystemClock>,
}

/// The longest number of digits `--offset` reads.
const OFFSET_DIGITS: u64 = 100;

/// Reads the value of `--offset`: a number of hours, written as a number
/// literal with an optional leading `-`, from -14 to 14 in whole minutes,
/// as `offset(…)` takes it. The minutes from UTC, or the message.
pub(crate) fn parse_offset(text: &str) -> Result<i32, String> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let hours = Rat::parse_literal(digits, OFFSET_DIGITS)
        .map_err(|_| format!("--offset needs a number of hours, found {text}"))?;
    let hours = if negative { hours.neg() } else { hours };
    offset_minutes(&hours).map(i32::from).map_err(|_| {
        format!("--offset needs a whole number of minutes from -14 to 14 hours, found {text}")
    })
}

/// The reading a moment written in Veri gives, read in `scratch`, which has
/// no clock. `what` names where the text comes from in the message:
/// `--now` or `line 3: now`.
pub(crate) fn fixed_reading(
    scratch: &mut Session,
    what: &str,
    text: &str,
) -> Result<ClockReading, String> {
    let needs = format!("{what} needs a moment");
    if text.contains(['\n', '\r']) {
        return Err(format!("{needs} on one line"));
    }
    let program = format!("answer {text}");
    let result = scratch.run(&program);
    match (&result.error, &result.answer) {
        (None, Some(Value::Moment(m))) => {
            ClockReading::from_moment(m).map_err(|e| format!("{needs}, found {text}: {e}"))
        }
        (Some(d), _) => Err(format!("{needs}, found {text}: {d}")),
        _ => Err(format!("{needs}, found {text}")),
    }
}

/// Sets the clock of `session`: the flags first, then the setup file's
/// `now` line, then the system clock at offset 0 (see the module comment).
/// `scratch` reads a fixed moment. The error is the message for standard
/// error.
pub(crate) fn set_clock(
    session: &mut Session,
    scratch: &mut Session,
    setup_now: Option<&SetupLine>,
    clock: &ClockOptions,
) -> Result<(), String> {
    if clock.flags.no_clock {
        return Ok(());
    }
    if let Some(text) = &clock.flags.now {
        let reading = fixed_reading(scratch, "--now", text)?;
        session.set_clock(move || reading.clone());
        return Ok(());
    }
    if clock.flags.offset_minutes.is_none()
        && let Some(line) = setup_now
    {
        let what = format!("line {}: now", line.line);
        let reading = fixed_reading(scratch, &what, &line.text)?;
        session.set_clock(move || reading.clone());
        return Ok(());
    }
    let Some(read) = clock.system else {
        return Ok(());
    };
    let offset = clock.flags.offset_minutes.unwrap_or(0);
    let first = ClockReading::new(read(), offset)
        .map_err(|e| format!("the system clock cannot be used: {e}"))?;
    session.set_clock(move || ClockReading::new(read(), offset).unwrap_or_else(|_| first.clone()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use verilang_core::budget::Limits;

    #[test]
    fn offsets_are_read_as_offset_takes_them() {
        assert_eq!(parse_offset("0"), Ok(0));
        assert_eq!(parse_offset("1"), Ok(60));
        assert_eq!(parse_offset("5.5"), Ok(330));
        assert_eq!(parse_offset("-3"), Ok(-180));
        assert_eq!(parse_offset("14"), Ok(840));
        assert_eq!(parse_offset("-14"), Ok(-840));
        for bad in ["15", "-14.5", "0.01", "abc", "", "-", "+1", "1 h"] {
            assert!(parse_offset(bad).is_err(), "{bad:?} is accepted");
        }
    }

    #[test]
    fn a_fixed_moment_must_be_a_whole_second() {
        let mut scratch = Session::new(Limits::DEFAULT);
        let r = fixed_reading(
            &mut scratch,
            "--now",
            "moment(date(2026, 12, 13), time(14, 30), offset(1))",
        )
        .expect("a moment");
        assert_eq!(r.offset_minutes(), 60);
        assert_eq!(r.unix_seconds(), 1_797_168_600);
        let e = fixed_reading(
            &mut scratch,
            "--now",
            "moment(date(2026, 12, 13), time(14, 30, 0.5), offset(1))",
        )
        .expect_err("half a second");
        assert!(e.contains("whole second"), "{e}");
        let e = fixed_reading(
            &mut scratch,
            "--now",
            "moment(date(2026, 12, 13), time(14, 30), offset(1))\nlet x = 1",
        )
        .expect_err("a second statement");
        assert!(e.contains("on one line"), "{e}");
        let e = fixed_reading(&mut scratch, "--now", "date(2026, 12, 13)").expect_err("a date");
        assert_eq!(e, "--now needs a moment, found date(2026, 12, 13)");
        let e = fixed_reading(&mut scratch, "--now", "now()").expect_err("no clock");
        assert!(
            e.starts_with("--now needs a moment, found now(): now needs a clock"),
            "{e}"
        );
    }
}

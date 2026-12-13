//! The starting library: the functions on dates and times. The calendar itself is in `date.rs`.
//!
//! The functions of library.md section 5, "Dates and times". `library/call.rs` states the
//! calling convention.
//!
//! Every argument range is checked by one validation function per function
//! (`check_date`, `check_time`, `check_offset`, `check_month`), used both by
//! [`call`] and by [`precheck`], so the error a literal argument raises
//! before the program runs is the one the call would raise. The range checks
//! themselves, and their wording, are those of `date.rs`.
//!
//! **Choices where the documents are silent** (each also noted at its code):
//! an argument error points at the function name, as the corpus case
//! `errors/invalid-argument-time` does; `is_leap_year` and `days_in_month`
//! take any whole year, since library.md states no range for it (the
//! Gregorian rule repeats every 400 years); a month of `days_in_month`
//! outside 1 to 12 is `invalid_argument` with the wording `date` uses,
//! `days_in_month needs a month from 1 to 12, found 13`.

use std::rc::Rc;

use super::call::{LibCx, LibError};
use super::date::{
    self, Date, Moment, days_in_month, is_leap_year, make_date, make_time, offset_minutes,
    time_parts,
};
use super::precheck::LiteralProblem;
use super::unit::{Problem, QuantityError};
use crate::num::{Int, Rat};
use crate::syntax::ErrorKind;
use crate::types::TypeId;
use crate::value::Value;

/// What `days_in_month` needs of its month: the wording of `date`.
const MONTH_RANGE: &str = "a month from 1 to 12";

/// The period of the Gregorian calendar in years.
const GREGORIAN_PERIOD: i64 = 400;

/// Calls the function `name` if this file holds it.
pub(super) fn call(
    name: &str,
    row: usize,
    overload: usize,
    args: &[Value],
    cx: &mut LibCx<'_>,
) -> Option<Result<Value, LibError>> {
    // The forms of one name differ by their argument count and types, which
    // the values carry; the row and overload add nothing.
    let _ = (row, overload);
    let result = match name {
        "date" => call_date(args, cx),
        "time" => call_time(args, cx),
        "offset" => call_offset(args, cx),
        "moment" => call_moment(args),
        "at_offset" => call_at_offset(args, cx),
        "weekday" => match args {
            [Value::Date(y, m, d)] => Ok(weekday_value((*y, *m, *d))),
            _ => Err(mismatch()),
        },
        "year" | "month" | "day" => call_date_part(name, args),
        "hour" | "minute" => call_time_part(name, args),
        "is_leap_year" => call_is_leap_year(args, cx),
        "days_in_month" => call_days_in_month(args, cx),
        // The evaluator answers these from the host's clock and never
        // calls the library for them.
        "today" | "now" => Err(LibError::Problem(LiteralProblem::new(
            ErrorKind::Internal,
            vec![format!("{name} is read from the clock by the evaluator")],
        ))),
        _ => return None,
    };
    Some(result)
}

/// The literal rules of the function `name`, if this file holds it.
///
/// An argument is checked only when it and every argument checked before it
/// are literals; the arguments that are not literals are given a value that
/// passes every check, so any error found is the error the call raises,
/// whatever those arguments turn out to be.
pub(super) fn precheck(name: &str, row: usize, args: &[Option<Value>]) -> Option<LiteralProblem> {
    let _ = row;
    match name {
        "date" if args.len() == 3 => {
            let [y, m, d] = literal_prefix(args, &[2000, 1, 1])?;
            check_date(&y, &m, &d).err()
        }
        "time" if args.len() == 2 || args.len() == 3 => {
            let whole_args = args.get(..2)?;
            let [h, m] = literal_prefix(whole_args, &[0, 0])?;
            // The second is checked last, and only when the hour and minute
            // are literals too.
            let second = match args.get(2) {
                Some(Some(v)) if h_m_literal(whole_args) => number_of(v)?.clone(),
                _ => Rat::zero(),
            };
            check_time(&h, &m, &second).err()
        }
        "offset" => match args {
            [Some(v)] => check_offset(number_of(v)?).err(),
            _ => None,
        },
        "days_in_month" => match args {
            // The year is never checked, so the month decides alone.
            [_, Some(m)] => check_month(&whole_of(m)?).err(),
            _ => None,
        },
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// The validations, shared by `call` and `precheck`
// ---------------------------------------------------------------------------

/// `date(y, m, d)`: the ranges of library.md section 5 and the end of the
/// month (`invalid_date`).
fn check_date(year: &Int, month: &Int, day: &Int) -> Result<Date, LiteralProblem> {
    make_date(year, month, day).map_err(problem)
}

/// `time(h, m)` and `time(h, m, s)`: hour 0 to 23, minute 0 to 59, second
/// from 0 up to but not including 60.
fn check_time(hour: &Int, minute: &Int, second: &Rat) -> Result<Rat, LiteralProblem> {
    make_time(hour, minute, second).map_err(problem)
}

/// `offset(hours)`: from -14 to 14, in whole minutes.
fn check_offset(hours: &Rat) -> Result<i16, LiteralProblem> {
    offset_minutes(hours).map_err(problem)
}

/// The month of `days_in_month`: 1 to 12.
fn check_month(month: &Int) -> Result<u8, LiteralProblem> {
    month
        .to_i64()
        .and_then(|m| u8::try_from(m).ok())
        .filter(|m| (1..=12).contains(m))
        .ok_or_else(|| {
            LiteralProblem::new(
                ErrorKind::InvalidArgument,
                vec![
                    "days_in_month".to_string(),
                    MONTH_RANGE.to_string(),
                    month.to_string(),
                ],
            )
        })
}

/// An error of the calendar as an error of a library call. The error points
/// at the function name.
fn problem(e: QuantityError) -> LiteralProblem {
    match e.problem {
        Problem::InvalidArgument { what, needs, found } => {
            LiteralProblem::new(ErrorKind::InvalidArgument, vec![what, needs, found])
        }
        Problem::InvalidDate { found } => LiteralProblem::new(ErrorKind::InvalidDate, vec![found]),
        Problem::NotWhole { what, found } => {
            LiteralProblem::new(ErrorKind::NotAWholeNumber, vec![what, found])
        }
        Problem::DivisionByZero => LiteralProblem::new(ErrorKind::DivisionByZero, vec![]),
        Problem::TooLarge { limit } => {
            LiteralProblem::new(ErrorKind::NumberTooLarge, vec![limit.to_string()])
        }
        Problem::KindMismatch {
            left,
            right,
            temperature,
        } => {
            let mut p = LiteralProblem::new(ErrorKind::KindMismatch, vec![left, right]);
            if temperature {
                p.hint = Some((0, vec![]));
            }
            p
        }
        // The calendar raises no other kind.
        _ => LiteralProblem::new(ErrorKind::Internal, vec![]),
    }
}

/// The values of a run of whole-number literals, with `fill` for every
/// argument from the first that is not a whole-number literal on. `None`
/// when the first argument is not one, since nothing is then decided.
fn literal_prefix<const N: usize>(args: &[Option<Value>], fill: &[i64; N]) -> Option<[Int; N]> {
    let mut out: [Int; N] =
        std::array::from_fn(|i| Int::from_i64(fill.get(i).copied().unwrap_or(0)));
    let mut any = false;
    for (slot, arg) in out.iter_mut().zip(args) {
        match arg.as_ref().and_then(whole_of) {
            Some(n) => {
                *slot = n;
                any = true;
            }
            None => break,
        }
    }
    any.then_some(out)
}

/// Whether the hour and the minute of a `time` call are both whole-number
/// literals.
fn h_m_literal(args: &[Option<Value>]) -> bool {
    args.iter().all(|a| a.as_ref().and_then(whole_of).is_some())
}

fn number_of(v: &Value) -> Option<&Rat> {
    match v {
        Value::Number(n) => Some(n),
        _ => None,
    }
}

fn whole_of(v: &Value) -> Option<Int> {
    number_of(v)?.to_int()
}

// ---------------------------------------------------------------------------
// The functions
// ---------------------------------------------------------------------------

/// Arguments the checker should not have let through: a bug in the
/// interpreter.
fn mismatch() -> LibError {
    LibError::Problem(LiteralProblem::new(ErrorKind::Internal, vec![]))
}

/// A whole-number argument, charged as one comparison per range it is
/// checked against.
fn whole_arg(v: &Value, cx: &mut LibCx<'_>, compares: u64) -> Result<Int, LibError> {
    let Value::Number(n) = v else {
        return Err(mismatch());
    };
    for _ in 0..compares {
        cx.budget.charge_add_like(&[n])?;
    }
    n.to_int().ok_or_else(mismatch)
}

fn call_date(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    match args {
        [y, m, d] => {
            // Two comparisons per range: below and above.
            let (y, m, d) = (
                whole_arg(y, cx, 2)?,
                whole_arg(m, cx, 2)?,
                whole_arg(d, cx, 2)?,
            );
            let (y, m, d) = check_date(&y, &m, &d)?;
            Ok(Value::Date(y, m, d))
        }
        [Value::Moment(moment)] => {
            let (y, m, d) = moment.date();
            Ok(Value::Date(y, m, d))
        }
        _ => Err(mismatch()),
    }
}

fn call_time(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let (h, m, s) = match args {
        [Value::Moment(moment)] => return Ok(Value::Time(moment.time().clone())),
        [h, m] => (whole_arg(h, cx, 2)?, whole_arg(m, cx, 2)?, Rat::zero()),
        [h, m, Value::Number(s)] => {
            let (h, m) = (whole_arg(h, cx, 2)?, whole_arg(m, cx, 2)?);
            cx.budget.charge_add_like(&[s])?;
            cx.budget.charge_add_like(&[s])?;
            (h, m, s.clone())
        }
        _ => return Err(mismatch()),
    };
    let t = check_time(&h, &m, &s)?;
    // The seconds since midnight: one addition.
    cx.budget.charge_add_like(&[&s, &t])?;
    cx.budget.check_digits(&t)?;
    Ok(Value::Time(t))
}

fn call_offset(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let [Value::Number(hours)] = args else {
        return Err(mismatch());
    };
    // One comparison of the size, one multiplication by 60.
    cx.budget.charge_add_like(&[hours])?;
    cx.budget.charge_other_op(&[hours])?;
    Ok(Value::Offset(check_offset(hours)?))
}

fn call_moment(args: &[Value]) -> Result<Value, LibError> {
    let [Value::Date(y, m, d), Value::Time(t), Value::Offset(o)] = args else {
        return Err(mismatch());
    };
    let moment = Moment::new((*y, *m, *d), t.clone(), *o).map_err(problem)?;
    Ok(Value::Moment(Rc::new(moment)))
}

fn call_at_offset(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let [Value::Moment(m), Value::Offset(o)] = args else {
        return Err(mismatch());
    };
    // The instant, then the local time in the new offset: two additions and
    // a division by the length of a day.
    let instant = m.instant();
    cx.budget.charge_add_like(&[&instant])?;
    cx.budget.charge_add_like(&[&instant])?;
    cx.budget.charge_other_op(&[&instant])?;
    let shown = m.at_offset(*o).map_err(problem)?;
    Ok(Value::Moment(Rc::new(shown)))
}

/// `weekday(d)`: the named value of the built-in `Weekday`, Monday first.
fn weekday_value(d: Date) -> Value {
    Value::Named(TypeId::WEEKDAY, u32::from(date::weekday(d)))
}

fn call_date_part(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let (y, m, d) = match args {
        [Value::Date(y, m, d)] => (*y, *m, *d),
        [Value::Moment(moment)] => moment.date(),
        _ => return Err(mismatch()),
    };
    let n = match name {
        "year" => i64::from(y),
        "month" => i64::from(m),
        _ => i64::from(d),
    };
    Ok(Value::Number(Rat::from_i64(n)))
}

fn call_time_part(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let t = match args {
        [Value::Time(t)] => t,
        [Value::Moment(moment)] => moment.time(),
        _ => return Err(mismatch()),
    };
    let (h, m, _) = time_parts(t);
    let n = if name == "hour" { h } else { m };
    Ok(Value::Number(Rat::from_i64(i64::from(n))))
}

/// The year reduced to one Gregorian period, 0 to 399, charged as one
/// remainder: the calendar repeats every 400 years.
fn year_in_period(v: &Value, cx: &mut LibCx<'_>) -> Result<i64, LibError> {
    let year = whole_arg(v, cx, 0)?;
    if let Value::Number(n) = v {
        cx.budget.charge_other_op(&[n])?;
    }
    year.mod_floor(&Int::from_i64(GREGORIAN_PERIOD))
        .ok()
        .and_then(|r| r.to_i64())
        .ok_or_else(mismatch)
}

fn call_is_leap_year(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let [year] = args else {
        return Err(mismatch());
    };
    Ok(Value::Bool(is_leap_year(year_in_period(year, cx)?)))
}

fn call_days_in_month(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let [year, month] = args else {
        return Err(mismatch());
    };
    let y = year_in_period(year, cx)?;
    let m = check_month(&whole_arg(month, cx, 2)?)?;
    Ok(Value::Number(Rat::from_i64(i64::from(days_in_month(y, m)))))
}

#[cfg(test)]
#[path = "calendar_tests.rs"]
mod tests;

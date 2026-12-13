//! Dates, times and moments with fixed offsets; the Gregorian calendar extended backwards.
//!
//! A date is `(year, month, day)` with the year from 1 to 9999. Arithmetic
//! goes through a day number, the days since 0001-01-01, which is a Monday.
//! A time of day is a [`Rat`] of seconds since midnight, from 0 up to but not
//! including 86 400. An offset is a whole number of minutes from UTC, at
//! most 14 hours either way. A [`Moment`] is a date, a time and an offset;
//! it is equal to, ordered and hashed with others by the instant it names.
//! A day is always 86 400 seconds: no leap seconds, no daylight saving.
//!
//! Errors are [`QuantityError`]s, as in the unit module: the caller gives
//! the span with [`QuantityError::diagnostic`]. Choices where the documents
//! are silent: `invalid_date` writes the date as Veri does,
//! `no such date: date(2026, 2, 30)`; a date or moment plus a calendar step
//! that is not a whole number of months, such as `1.5 months`, is
//! `invalid_argument`, as a duration that is not a whole number of days is.

use std::cmp::Ordering;
use std::fmt;

use super::unit::{CompoundUnit, Dimension, Problem, Quantity, QuantityError};
use crate::num::{Int, Rat};

/// A calendar date: year, month, day.
pub type Date = (i32, u8, u8);

/// The first year a date may have.
pub const MIN_YEAR: i32 = 1;
/// The last year a date may have.
pub const MAX_YEAR: i32 = 9999;
/// Seconds in a day.
pub const DAY_SECONDS: i64 = 86_400;
/// The largest offset from UTC, in minutes: 14 hours.
pub const MAX_OFFSET_MINUTES: i16 = 840;

/// Day numbers further than this from 0 cannot name a date in range and are
/// not worked out, so no arithmetic below can overflow.
const FAR: i64 = 1_000_000_000_000;

fn invalid(what: &str, needs: &str, found: impl fmt::Display) -> QuantityError {
    Problem::InvalidArgument {
        what: what.to_string(),
        needs: needs.to_string(),
        found: found.to_string(),
    }
    .into()
}

fn no_such_date(found: String) -> QuantityError {
    Problem::InvalidDate { found }.into()
}

// ---------------------------------------------------------------------------
// The calendar
// ---------------------------------------------------------------------------

/// Whether `year` is a leap year in the Gregorian calendar.
pub fn is_leap_year(year: i64) -> bool {
    (year.rem_euclid(4) == 0 && year.rem_euclid(100) != 0) || year.rem_euclid(400) == 0
}

/// The days in `month` of `year`; 0 for a month outside 1 to 12.
pub fn days_in_month(year: i64, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Whether `date` exists and has a year from 1 to 9999.
pub fn is_valid_date(date: Date) -> bool {
    let (y, m, d) = date;
    (MIN_YEAR..=MAX_YEAR).contains(&y) && d >= 1 && d <= days_in_month(i64::from(y), m)
}

/// Days since 1970-01-01 of a date in the extended calendar, for any `y` of
/// at most 10^9 in size.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date in the extended calendar `z` days after 1970-01-01, for `|z|`
/// at most [`FAR`].
fn civil_from_days(z: i64) -> (i64, u8, u8) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (
        y,
        u8::try_from(m).unwrap_or(1),
        u8::try_from(d).unwrap_or(1),
    )
}

/// Days from 1970-01-01 back to 0001-01-01.
const EPOCH: i64 = -719_162;

/// The day number of a date: days since 0001-01-01, which is 0.
pub fn day_number(date: Date) -> i64 {
    let (y, m, d) = date;
    days_from_civil(i64::from(y), i64::from(m), i64::from(d)) - EPOCH
}

/// How `invalid_date` writes a date outside the years 1 to 9999.
fn far_date(y: i64, m: u8, d: u8) -> String {
    format!("date({y}, {m}, {d})")
}

/// The date with day number `n`; `invalid_date` outside the years 1 to
/// 9999.
pub fn from_day_number(n: i64) -> Result<Date, QuantityError> {
    if n.unsigned_abs() > FAR.unsigned_abs() {
        return Err(no_such_date(format!("day {n}")));
    }
    let (y, m, d) = civil_from_days(n + EPOCH);
    match i32::try_from(y) {
        Ok(y) if (MIN_YEAR..=MAX_YEAR).contains(&y) => Ok((y, m, d)),
        _ => Err(no_such_date(far_date(y, m, d))),
    }
}

/// The day of the week: 0 for Monday up to 6 for Sunday.
pub fn weekday(date: Date) -> u8 {
    u8::try_from(day_number(date).rem_euclid(7)).unwrap_or(0)
}

/// `date(y, m, d)` (library.md section 5): a year outside 1 to 9999, a month
/// outside 1 to 12 or a day outside 1 to 31 is `invalid_argument`; a day past
/// the end of its month is `invalid_date`.
pub fn make_date(year: &Int, month: &Int, day: &Int) -> Result<Date, QuantityError> {
    let y = year
        .to_i64()
        .and_then(|y| i32::try_from(y).ok())
        .filter(|y| (MIN_YEAR..=MAX_YEAR).contains(y))
        .ok_or_else(|| invalid("date", "a year from 1 to 9999", year))?;
    let m = month
        .to_i64()
        .and_then(|m| u8::try_from(m).ok())
        .filter(|m| (1..=12).contains(m))
        .ok_or_else(|| invalid("date", "a month from 1 to 12", month))?;
    let d = day
        .to_i64()
        .and_then(|d| u8::try_from(d).ok())
        .filter(|d| (1..=31).contains(d))
        .ok_or_else(|| invalid("date", "a day from 1 to 31", day))?;
    if d > days_in_month(i64::from(y), m) {
        return Err(no_such_date(fmt_date((y, m, d))));
    }
    Ok((y, m, d))
}

/// `date + days`; `invalid_date` when the result leaves the years 1 to
/// 9999.
pub fn add_days(date: Date, days: &Int) -> Result<Date, QuantityError> {
    let far = || no_such_date(format!("{} + {days} days", fmt_date(date)));
    let n = days
        .to_i64()
        .filter(|n| n.unsigned_abs() <= FAR.unsigned_abs())
        .ok_or_else(far)?;
    from_day_number(day_number(date) + n)
}

/// `date + months`, clamped to the last day of the month it lands in:
/// `date(2026, 1, 31) + 1 month` is `date(2026, 2, 28)`. `invalid_date`
/// when the result leaves the years 1 to 9999.
pub fn add_months(date: Date, months: &Int) -> Result<Date, QuantityError> {
    let (y, m, d) = date;
    let far = || no_such_date(format!("{} + {months} months", fmt_date(date)));
    let n = months
        .to_i64()
        .filter(|n| n.unsigned_abs() <= FAR.unsigned_abs())
        .ok_or_else(far)?;
    let total = i64::from(y) * 12 + i64::from(m) - 1 + n;
    let y2 = total.div_euclid(12);
    let m2 = u8::try_from(total.rem_euclid(12) + 1).unwrap_or(1);
    let d2 = d.min(days_in_month(y2, m2));
    match i32::try_from(y2) {
        Ok(y2) if (MIN_YEAR..=MAX_YEAR).contains(&y2) => Ok((y2, m2, d2)),
        _ => Err(no_such_date(far_date(y2, m2, d2))),
    }
}

/// A duration as a whole number of days, or a calendar step as a whole
/// number of months, for date arithmetic.
enum Step {
    Days(Int),
    Months(Int),
}

fn step_of(
    left: &str,
    q: &Quantity,
    subtract: bool,
    calendar: bool,
) -> Result<Step, QuantityError> {
    let dim = q.dimension();
    let whole = |per: &Rat, needs: &str| -> Result<Int, QuantityError> {
        let n = q
            .base_value()
            .checked_div(per)
            .ok()
            .and_then(|n| n.to_int())
            .ok_or_else(|| invalid("date arithmetic", needs, q))?;
        Ok(if subtract { n.neg() } else { n })
    };
    if dim.is_base(&super::unit::BaseKind::Duration) {
        return Ok(Step::Days(whole(
            &Rat::from_i64(DAY_SECONDS),
            "a whole number of days",
        )?));
    }
    if calendar && dim.is_base(&super::unit::BaseKind::CalendarStep) {
        return Ok(Step::Months(whole(
            &Rat::one(),
            "a whole number of months",
        )?));
    }
    Err(step_kind_error(left, dim, Some(q.unit())))
}

fn step_kind_error(left: &str, dim: &Dimension, shown: Option<&CompoundUnit>) -> QuantityError {
    Problem::KindMismatch {
        left: left.to_string(),
        right: dim.kind_name_shown(shown),
        temperature: dim.involves_temperature(),
    }
    .into()
}

/// `date + q` or, with `subtract`, `date - q`: a duration of a whole number
/// of days, or a calendar step of a whole number of months. Any other kind
/// is `kind_mismatch`.
pub fn date_step(date: Date, q: &Quantity, subtract: bool) -> Result<Date, QuantityError> {
    match step_of("Date", q, subtract, true)? {
        Step::Days(n) => add_days(date, &n),
        Step::Months(n) => add_months(date, &n),
    }
}

/// `a - b`: the days between, printed in `days`: `45 days`.
pub fn date_diff(a: Date, b: Date) -> Result<Quantity, QuantityError> {
    let n = day_number(a) - day_number(b);
    in_builtin(Rat::from_i64(n), "days")
}

fn in_builtin(value: Rat, spelling: &str) -> Result<Quantity, QuantityError> {
    let unit = CompoundUnit::builtin(spelling).ok_or_else(|| {
        QuantityError::from(Problem::UnknownUnit {
            spelling: spelling.to_string(),
        })
    })?;
    Quantity::of(value, unit)
}

/// Whether a date can be added to or reduced by a quantity of `d`: a
/// duration or a calendar step. Also the check for a moment.
pub fn dim_date_step(d: &Dimension) -> Result<(), QuantityError> {
    if d.is_base(&super::unit::BaseKind::Duration)
        || d.is_base(&super::unit::BaseKind::CalendarStep)
    {
        return Ok(());
    }
    Err(step_kind_error("Date", d, None))
}

/// Whether a time can be added to or reduced by a quantity of `d`: a
/// duration only.
pub fn dim_time_step(d: &Dimension) -> Result<(), QuantityError> {
    if d.is_base(&super::unit::BaseKind::Duration) {
        return Ok(());
    }
    Err(step_kind_error("Time", d, None))
}

/// How a date prints: `date(2027, 1, 25)`.
pub fn fmt_date(date: Date) -> String {
    let (y, m, d) = date;
    format!("date({y}, {m}, {d})")
}

// ---------------------------------------------------------------------------
// Times and offsets
// ---------------------------------------------------------------------------

fn day_seconds() -> Rat {
    Rat::from_i64(DAY_SECONDS)
}

/// `time(h, m)` and `time(h, m, s)`: seconds since midnight. Hour 0 to 23,
/// minute 0 to 59, second from 0 up to but not including 60; otherwise
/// `invalid_argument`: `time needs an hour from 0 to 23, found 25`.
pub fn make_time(hour: &Int, minute: &Int, second: &Rat) -> Result<Rat, QuantityError> {
    let h = hour
        .to_i64()
        .filter(|h| (0..=23).contains(h))
        .ok_or_else(|| invalid("time", "an hour from 0 to 23", hour))?;
    let m = minute
        .to_i64()
        .filter(|m| (0..=59).contains(m))
        .ok_or_else(|| invalid("time", "a minute from 0 to 59", minute))?;
    if second.is_negative() || *second >= Rat::from_i64(60) {
        return Err(invalid(
            "time",
            "a second from 0 up to but not including 60",
            second,
        ));
    }
    Ok(&Rat::from_i64(h * 3600 + m * 60) + second)
}

/// The hour, minute and second of a time of day.
pub fn time_parts(t: &Rat) -> (u8, u8, Rat) {
    let whole = t.floor().to_i64().unwrap_or(0).clamp(0, DAY_SECONDS - 1);
    let h = whole / 3600;
    let m = (whole % 3600) / 60;
    let s = t - &Rat::from_i64(h * 3600 + m * 60);
    (
        u8::try_from(h).unwrap_or(0),
        u8::try_from(m).unwrap_or(0),
        s,
    )
}

/// `t + q` or, with `subtract`, `t - q` for a duration `q`, wrapping past
/// midnight: `time(23, 0) + 2 h` is `time(1, 0)`.
pub fn time_step(t: &Rat, q: &Quantity, subtract: bool) -> Result<Rat, QuantityError> {
    if !q.dimension().is_base(&super::unit::BaseKind::Duration) {
        return Err(step_kind_error("Time", q.dimension(), Some(q.unit())));
    }
    let s = if subtract {
        t - q.base_value()
    } else {
        t + q.base_value()
    };
    s.mod_floor(&day_seconds())
        .map_err(|_| Problem::DivisionByZero.into())
}

/// `a - b`: a signed duration in `min`: `time(17, 0) - time(14, 30)` is
/// `150 min`.
pub fn time_diff(a: &Rat, b: &Rat) -> Result<Quantity, QuantityError> {
    let minutes = (a - b)
        .checked_div(&Rat::from_i64(60))
        .map_err(|_| QuantityError::from(Problem::DivisionByZero))?;
    in_builtin(minutes, "min")
}

/// How a time prints: `time(14, 30)`, with the seconds only when they are
/// not zero: `time(14, 30, 15)`, `time(14, 30, 7.5)`.
pub fn fmt_time(t: &Rat) -> String {
    let (h, m, s) = time_parts(t);
    if s.is_zero() {
        format!("time({h}, {m})")
    } else {
        format!("time({h}, {m}, {s})")
    }
}

/// `offset(hours)`: minutes from UTC. The hours must be between -14 and 14
/// and a whole number of minutes; otherwise `invalid_argument`.
pub fn offset_minutes(hours: &Rat) -> Result<i16, QuantityError> {
    let limit = Rat::from_i64(i64::from(MAX_OFFSET_MINUTES / 60));
    if hours.abs() > limit {
        return Err(invalid("offset", "a number of hours from -14 to 14", hours));
    }
    let minutes = hours * &Rat::from_i64(60);
    minutes
        .to_int()
        .and_then(|m| m.to_i64())
        .and_then(|m| i16::try_from(m).ok())
        .ok_or_else(|| invalid("offset", "a whole number of minutes", hours))
}

/// The offset in hours, as `offset` takes it.
fn offset_hours(minutes: i16) -> Rat {
    Rat::from_i64(i64::from(minutes))
        .checked_div(&Rat::from_i64(60))
        .unwrap_or_default()
}

/// How an offset prints: hours from UTC as a number, `offset(1)`,
/// `offset(5.5)`, `offset(-3)`.
pub fn fmt_offset(minutes: i16) -> String {
    format!("offset({})", offset_hours(minutes))
}

// ---------------------------------------------------------------------------
// Moments
// ---------------------------------------------------------------------------

/// A date, a time of day and a fixed offset from UTC: one instant shown in
/// one offset. Equality, order and hash are by instant, so two moments that
/// show the same instant in different offsets are equal.
#[derive(Clone, Debug)]
pub struct Moment {
    date: Date,
    time: Rat,
    offset: i16,
}

impl Moment {
    /// `moment(d, t, o)`. The parts are checked: a date that does not exist
    /// is `invalid_date`, a time outside the day or an offset beyond 14
    /// hours `invalid_argument`.
    pub fn new(date: Date, time: Rat, offset: i16) -> Result<Moment, QuantityError> {
        if !is_valid_date(date) {
            let (y, m, d) = date;
            return Err(no_such_date(far_date(i64::from(y), m, d)));
        }
        if time.is_negative() || time >= day_seconds() {
            return Err(invalid("moment", "a time of day", fmt_time(&time)));
        }
        if offset.unsigned_abs() > MAX_OFFSET_MINUTES.unsigned_abs() {
            return Err(invalid(
                "moment",
                "an offset from -14 to 14 hours",
                fmt_offset(offset),
            ));
        }
        Ok(Moment { date, time, offset })
    }

    /// The date part, in the moment's own offset.
    pub fn date(&self) -> Date {
        self.date
    }

    /// The time of day in seconds since midnight, in the moment's own offset.
    pub fn time(&self) -> &Rat {
        &self.time
    }

    /// The offset from UTC in minutes.
    pub fn offset(&self) -> i16 {
        self.offset
    }

    /// Seconds since 0001-01-01 at midnight in the moment's own offset.
    fn local_seconds(&self) -> Rat {
        &Rat::from_i64(day_number(self.date) * DAY_SECONDS) + &self.time
    }

    /// The instant: seconds since 0001-01-01 at midnight UTC.
    pub fn instant(&self) -> Rat {
        &self.local_seconds() - &Rat::from_i64(i64::from(self.offset) * 60)
    }

    /// The moment at `local` seconds since 0001-01-01 in `offset`.
    fn from_local(local: &Rat, offset: i16) -> Result<Moment, QuantityError> {
        let day = local
            .div_floor(&day_seconds())
            .map_err(|_| QuantityError::from(Problem::DivisionByZero))?;
        let n = day
            .to_i64()
            .ok_or_else(|| no_such_date(format!("day {day}")))?;
        let date = from_day_number(n)?;
        let time = local - &Rat::from_i64(n * DAY_SECONDS);
        Ok(Moment { date, time, offset })
    }

    /// `at_offset(m, o)`: the same instant shown in offset `o`.
    /// `invalid_date` when its date there leaves the years 1 to 9999.
    pub fn at_offset(&self, offset: i16) -> Result<Moment, QuantityError> {
        if offset.unsigned_abs() > MAX_OFFSET_MINUTES.unsigned_abs() {
            return Err(invalid(
                "at_offset",
                "an offset from -14 to 14 hours",
                fmt_offset(offset),
            ));
        }
        let local = &self.instant() + &Rat::from_i64(i64::from(offset) * 60);
        Moment::from_local(&local, offset)
    }

    /// `m + q` or, with `subtract`, `m - q`: a duration moves the instant and
    /// keeps the offset; a calendar step of whole months moves the date,
    /// clamped to the end of the month, and keeps the time and the offset.
    /// Any other kind is `kind_mismatch`.
    pub fn step(&self, q: &Quantity, subtract: bool) -> Result<Moment, QuantityError> {
        let dim = q.dimension();
        if dim.is_base(&super::unit::BaseKind::Duration) {
            let local = if subtract {
                &self.local_seconds() - q.base_value()
            } else {
                &self.local_seconds() + q.base_value()
            };
            return Moment::from_local(&local, self.offset);
        }
        match step_of("Moment", q, subtract, true)? {
            Step::Months(n) => Ok(Moment {
                date: add_months(self.date, &n)?,
                time: self.time.clone(),
                offset: self.offset,
            }),
            Step::Days(n) => Ok(Moment {
                date: add_days(self.date, &n)?,
                time: self.time.clone(),
                offset: self.offset,
            }),
        }
    }

    /// `self - other`: the seconds between the two instants, in `s`, correct
    /// across offsets.
    pub fn diff(&self, other: &Moment) -> Result<Quantity, QuantityError> {
        in_builtin(&self.instant() - &other.instant(), "s")
    }
}

impl PartialEq for Moment {
    fn eq(&self, other: &Moment) -> bool {
        self.instant() == other.instant()
    }
}

impl Eq for Moment {}

impl PartialOrd for Moment {
    fn partial_cmp(&self, other: &Moment) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Moment {
    /// By instant.
    fn cmp(&self, other: &Moment) -> Ordering {
        self.instant().cmp(&other.instant())
    }
}

impl std::hash::Hash for Moment {
    /// By instant, as equality.
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.instant().hash(state);
    }
}

impl fmt::Display for Moment {
    /// `moment(date(2026, 12, 11), time(14, 30), offset(1))`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "moment({}, {}, {})",
            fmt_date(self.date),
            fmt_time(&self.time),
            fmt_offset(self.offset)
        )
    }
}

#[cfg(test)]
#[path = "date_tests.rs"]
mod tests;

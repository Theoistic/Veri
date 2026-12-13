//! Tests of the calendar, times, offsets and moments: the whole range of
//! dates against a day-by-day count, the documents' examples, and hostile
//! inputs.

use std::hash::{BuildHasher, Hash};

use super::*;
use crate::fixed_hash::FixedState;
use crate::library::unit::Measure;
use crate::syntax::Span;
use crate::testkit::{Rng, property};

fn int(v: i64) -> Int {
    Int::from_i64(v)
}

fn rat(v: &str) -> Rat {
    match v.split_once('/') {
        Some((a, b)) => Rat::new(int(a.parse().unwrap()), int(b.parse().unwrap())).unwrap(),
        None => match v.strip_prefix('-') {
            Some(rest) => Rat::parse_literal(rest, 1000).unwrap().neg(),
            None => Rat::parse_literal(v, 1000).unwrap(),
        },
    }
}

/// `45 days`, `2 h`, `3 months`: one built-in unit.
fn dur(text: &str) -> Quantity {
    let (n, u) = text.split_once(' ').unwrap();
    match Quantity::measure(rat(n), CompoundUnit::builtin(u).unwrap()).unwrap() {
        Measure::Quantity(q) => q,
        Measure::Number(_) => unreachable!(),
    }
}

fn err_text(e: &QuantityError) -> String {
    e.diagnostic(Span::at(0)).to_string()
}

fn hash<T: Hash>(t: &T) -> u64 {
    FixedState.hash_one(t)
}

/// The leap-year rule written another way.
fn slow_leap(y: i32) -> bool {
    if y % 400 == 0 {
        true
    } else if y % 100 == 0 {
        false
    } else {
        y % 4 == 0
    }
}

fn slow_month_days(y: i32, m: u8) -> u8 {
    const DAYS: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if m == 2 && slow_leap(y) {
        29
    } else {
        DAYS[usize::from(m - 1)]
    }
}

/// The next day, by counting.
fn next_day(d: Date) -> Date {
    let (y, m, day) = d;
    if day < slow_month_days(y, m) {
        (y, m, day + 1)
    } else if m < 12 {
        (y, m + 1, 1)
    } else {
        (y + 1, 1, 1)
    }
}

// ---------------------------------------------------------------------------
// The calendar
// ---------------------------------------------------------------------------

#[test]
fn every_date_from_year_1_to_9999_against_a_day_by_day_count() {
    let mut d: Date = (1, 1, 1);
    let mut n: i64 = 0;
    loop {
        assert_eq!(day_number(d), n, "{d:?}");
        assert_eq!(from_day_number(n).unwrap(), d, "day {n}");
        assert_eq!(i64::from(weekday(d)), n % 7, "{d:?}");
        assert!(is_valid_date(d));
        if d == (9999, 12, 31) {
            break;
        }
        d = next_day(d);
        n += 1;
    }
    assert_eq!(n, 3_652_058);
    assert!(from_day_number(n + 1).is_err());
    assert!(from_day_number(-1).is_err());
    assert!(from_day_number(i64::MAX).is_err());
    assert!(from_day_number(i64::MIN).is_err());
}

#[test]
fn known_weekdays() {
    // 0 is Monday.
    assert_eq!(weekday((1, 1, 1)), 0);
    assert_eq!(weekday((1970, 1, 1)), 3);
    assert_eq!(weekday((2000, 1, 1)), 5);
    assert_eq!(weekday((2026, 12, 11)), 4);
    assert_eq!(weekday((2027, 1, 25)), 0);
}

#[test]
fn leap_years_and_month_lengths() {
    for (y, leap) in [
        (1900, false),
        (2000, true),
        (2024, true),
        (2100, false),
        (2023, false),
    ] {
        assert_eq!(is_leap_year(y), leap, "{y}");
        assert_eq!(days_in_month(y, 2), if leap { 29 } else { 28 });
    }
    for y in 1..=2400 {
        assert_eq!(is_leap_year(i64::from(y)), slow_leap(y));
        for m in 1..=12 {
            assert_eq!(days_in_month(i64::from(y), m), slow_month_days(y, m));
        }
    }
    assert_eq!(days_in_month(2026, 0), 0);
    assert_eq!(days_in_month(2026, 13), 0);
    assert!(is_leap_year(0) && is_leap_year(-4) && !is_leap_year(-100));
}

#[test]
fn making_dates() {
    assert_eq!(
        make_date(&int(2026), &int(12), &int(11)).unwrap(),
        (2026, 12, 11)
    );
    assert_eq!(
        make_date(&int(2024), &int(2), &int(29)).unwrap(),
        (2024, 2, 29)
    );
    let e = make_date(&int(2026), &int(2), &int(30)).unwrap_err();
    assert_eq!(err_text(&e), "no such date: date(2026, 2, 30)");
    assert_eq!(
        e.diagnostic(Span::at(0)).kind,
        crate::syntax::ErrorKind::InvalidDate
    );
    assert!(make_date(&int(2023), &int(2), &int(29)).is_err());
    assert!(make_date(&int(1900), &int(2), &int(29)).is_err());
    assert!(make_date(&int(2000), &int(2), &int(29)).is_ok());
    let cases = [
        ((0, 1, 1), "date needs a year from 1 to 9999, found 0"),
        (
            (10000, 1, 1),
            "date needs a year from 1 to 9999, found 10000",
        ),
        ((2026, 13, 1), "date needs a month from 1 to 12, found 13"),
        ((2026, 0, 1), "date needs a month from 1 to 12, found 0"),
        ((2026, 1, 32), "date needs a day from 1 to 31, found 32"),
        ((2026, 1, 0), "date needs a day from 1 to 31, found 0"),
        ((2026, 1, -1), "date needs a day from 1 to 31, found -1"),
    ];
    for ((y, m, d), text) in cases {
        let e = make_date(&int(y), &int(m), &int(d)).unwrap_err();
        assert_eq!(err_text(&e), text);
        assert_eq!(
            e.diagnostic(Span::at(0)).kind,
            crate::syntax::ErrorKind::InvalidArgument
        );
    }
    let huge = Int::parse_decimal("99999999999999999999999999").unwrap();
    assert!(make_date(&huge, &int(1), &int(1)).is_err());
    assert!(make_date(&int(1), &huge, &int(1)).is_err());
    assert!(make_date(&int(1), &int(1), &huge.neg()).is_err());
}

#[test]
fn date_arithmetic_examples() {
    // let due = date(2026, 12, 11) + 45 days; weekday(due) is monday.
    let due = date_step((2026, 12, 11), &dur("45 days"), false).unwrap();
    assert_eq!(due, (2027, 1, 25));
    assert_eq!(weekday(due), 0);
    assert_eq!(fmt_date(due), "date(2027, 1, 25)");
    assert_eq!(
        date_diff(due, (2026, 12, 11)).unwrap().to_string(),
        "45 days"
    );
    assert_eq!(
        date_diff((2026, 12, 11), due).unwrap().to_string(),
        "-45 days"
    );
    // Month ends clamp.
    let plus = |d: Date, q: &str| date_step(d, &dur(q), false).unwrap();
    let minus = |d: Date, q: &str| date_step(d, &dur(q), true).unwrap();
    assert_eq!(plus((2026, 1, 31), "1 month"), (2026, 2, 28));
    assert_eq!(plus((2024, 1, 31), "1 month"), (2024, 2, 29));
    assert_eq!(plus((2024, 2, 29), "1 year"), (2025, 2, 28));
    assert_eq!(plus((2024, 2, 29), "4 years"), (2028, 2, 29));
    assert_eq!(minus((2026, 3, 31), "1 month"), (2026, 2, 28));
    assert_eq!(minus((2026, 1, 15), "1 year"), (2025, 1, 15));
    assert_eq!(plus((2026, 1, 15), "1 decade"), (2036, 1, 15));
    assert_eq!(plus((2026, 1, 15), "0.5 years"), (2026, 7, 15));
    assert_eq!(plus((2026, 12, 31), "1 d"), (2027, 1, 1));
    assert_eq!(plus((2026, 12, 31), "48 h"), (2027, 1, 2));
    assert_eq!(plus((2026, 12, 31), "1 wk"), (2027, 1, 7));
    assert_eq!(minus((2026, 3, 1), "1 day"), (2026, 2, 28));
    // Not a whole number of days or months.
    let e = date_step((2026, 1, 1), &dur("36 h"), false).unwrap_err();
    assert_eq!(
        err_text(&e),
        "date arithmetic needs a whole number of days, found 36 h"
    );
    let e = date_step((2026, 1, 1), &dur("1.5 months"), false).unwrap_err();
    assert_eq!(
        err_text(&e),
        "date arithmetic needs a whole number of months, found 1.5 months"
    );
    // Another kind.
    let e = date_step((2026, 1, 1), &dur("3 m"), false).unwrap_err();
    assert_eq!(err_text(&e), "cannot combine Date and Length");
    let e = date_step((2026, 1, 1), &dur("3 delta_K"), false).unwrap_err();
    assert!(err_text(&e).ends_with("use delta_degC for a change in temperature"));
    // Leaving the years 1 to 9999.
    let e = date_step((9999, 12, 31), &dur("1 day"), false).unwrap_err();
    assert_eq!(err_text(&e), "no such date: date(10000, 1, 1)");
    let e = date_step((1, 1, 1), &dur("1 day"), true).unwrap_err();
    assert_eq!(err_text(&e), "no such date: date(0, 12, 31)");
    let e = date_step((9999, 12, 1), &dur("1 month"), false).unwrap_err();
    assert_eq!(err_text(&e), "no such date: date(10000, 1, 1)");
    let e = date_step((1, 1, 31), &dur("1 month"), true).unwrap_err();
    assert_eq!(err_text(&e), "no such date: date(0, 12, 31)");
    let huge = dur("99999999999999999999999 days");
    assert!(date_step((2026, 1, 1), &huge, false).is_err());
    assert!(date_step((2026, 1, 1), &dur("99999999999999999999999 months"), true).is_err());
    assert!(add_days((2026, 1, 1), &int(i64::MAX)).is_err());
    assert!(add_months((2026, 1, 1), &int(i64::MIN)).is_err());
    // Type-level checks.
    assert!(dim_date_step(dur("1 h").dimension()).is_ok());
    assert!(dim_date_step(dur("1 year").dimension()).is_ok());
    assert!(dim_date_step(dur("1 kg").dimension()).is_err());
    assert!(dim_time_step(dur("1 year").dimension()).is_err());
    assert!(dim_time_step(dur("1 min").dimension()).is_ok());
}

/// `date + months` by stepping one month at a time, then clamping.
fn slow_add_months(d: Date, n: i64) -> Option<Date> {
    let (mut y, mut m, day) = (i64::from(d.0), i64::from(d.1), d.2);
    for _ in 0..n.unsigned_abs() {
        if n > 0 {
            m += 1;
            if m == 13 {
                m = 1;
                y += 1;
            }
        } else {
            m -= 1;
            if m == 0 {
                m = 12;
                y -= 1;
            }
        }
    }
    if !(1..=9999).contains(&y) {
        return None;
    }
    let y = i32::try_from(y).ok()?;
    let m = u8::try_from(m).ok()?;
    Some((y, m, day.min(slow_month_days(y, m))))
}

fn random_date(rng: &mut Rng) -> Date {
    let y = i32::try_from(rng.range_i64(1, 9999)).unwrap();
    let m = u8::try_from(rng.range_i64(1, 12)).unwrap();
    let d = u8::try_from(rng.range_i64(1, i64::from(slow_month_days(y, m)))).unwrap();
    (y, m, d)
}

#[test]
fn month_steps_against_stepping() {
    property("add_months", 0xda7e_0001, 2000, |rng| {
        let d = if rng.chance(1, 4) {
            let y = if rng.chance(1, 2) { 1 } else { 9999 };
            let m = u8::try_from(rng.range_i64(1, 12)).unwrap();
            (y, m, slow_month_days(y, m))
        } else {
            random_date(rng)
        };
        let n = rng.range_i64(-3000, 3000);
        let got = add_months(d, &int(n)).ok();
        let want = slow_add_months(d, n);
        (got == want)
            .then_some(())
            .ok_or_else(|| format!("{d:?} + {n} months: {got:?} != {want:?}"))
    });
}

#[test]
fn day_steps_against_counting() {
    property("add_days", 0xda7e_0002, 2000, |rng| {
        let d = random_date(rng);
        let n = if rng.chance(1, 2) {
            rng.range_i64(-40, 40)
        } else {
            rng.range_i64(-4_000_000, 4_000_000)
        };
        let got = add_days(d, &int(n));
        let target = day_number(d) + n;
        let in_range = (0..=3_652_058).contains(&target);
        match got {
            Ok(r) if in_range => {
                if day_number(r) != target || !is_valid_date(r) {
                    return Err(format!("{d:?} + {n} days = {r:?}"));
                }
                if n.abs() <= 40 {
                    // Count the days one by one.
                    let mut c = if n >= 0 { d } else { r };
                    for _ in 0..n.abs() {
                        c = next_day(c);
                    }
                    let end = if n >= 0 { r } else { d };
                    if c != end {
                        return Err(format!("{d:?} + {n} days: counting gives {c:?}"));
                    }
                }
                let back = date_diff(r, d).map_err(|e| format!("{e:?}"))?;
                if back.value() != &Rat::from_i64(n) {
                    return Err(format!("{r:?} - {d:?} = {back}"));
                }
                Ok(())
            }
            Err(_) if !in_range => Ok(()),
            other => Err(format!("{d:?} + {n} days gave {other:?}")),
        }
    });
}

// ---------------------------------------------------------------------------
// Times and offsets
// ---------------------------------------------------------------------------

fn hm(h: i64, m: i64) -> Rat {
    make_time(&int(h), &int(m), &Rat::zero()).unwrap()
}

#[test]
fn times() {
    assert_eq!(fmt_time(&hm(14, 30)), "time(14, 30)");
    let t = make_time(&int(14), &int(30), &rat("15")).unwrap();
    assert_eq!(fmt_time(&t), "time(14, 30, 15)");
    let t = make_time(&int(14), &int(30), &rat("7.5")).unwrap();
    assert_eq!(fmt_time(&t), "time(14, 30, 7.5)");
    let t = make_time(&int(0), &int(0), &rat("1/3")).unwrap();
    assert_eq!(fmt_time(&t), "time(0, 0, 1/3)");
    assert_eq!(time_parts(&hm(23, 59)), (23, 59, Rat::zero()));
    // time(23, 0) + 2 h is time(1, 0).
    let t = time_step(&hm(23, 0), &dur("2 h"), false).unwrap();
    assert_eq!(fmt_time(&t), "time(1, 0)");
    let t = time_step(&hm(0, 30), &dur("45 min"), true).unwrap();
    assert_eq!(fmt_time(&t), "time(23, 45)");
    let t = time_step(&hm(12, 0), &dur("3 d"), false).unwrap();
    assert_eq!(fmt_time(&t), "time(12, 0)");
    let t = time_step(&hm(12, 0), &dur("0.5 s"), true).unwrap();
    assert_eq!(fmt_time(&t), "time(11, 59, 59.5)");
    // time(17, 0) - time(14, 30) is 150 min, and the other way -150 min.
    assert_eq!(
        time_diff(&hm(17, 0), &hm(14, 30)).unwrap().to_string(),
        "150 min"
    );
    assert_eq!(
        time_diff(&hm(14, 30), &hm(17, 0)).unwrap().to_string(),
        "-150 min"
    );
    let half = make_time(&int(0), &int(0), &rat("30")).unwrap();
    assert_eq!(time_diff(&half, &hm(0, 0)).unwrap().to_string(), "0.5 min");
    assert!(hm(9, 0) < hm(10, 0));
    // Errors.
    let e = make_time(&int(25), &int(0), &Rat::zero()).unwrap_err();
    assert_eq!(err_text(&e), "time needs an hour from 0 to 23, found 25");
    assert!(make_time(&int(-1), &int(0), &Rat::zero()).is_err());
    assert!(make_time(&int(0), &int(60), &Rat::zero()).is_err());
    assert!(make_time(&int(0), &int(0), &rat("60")).is_err());
    assert!(make_time(&int(0), &int(0), &rat("-1/2")).is_err());
    assert!(make_time(&int(0), &int(0), &rat("59.999")).is_ok());
    let e = time_step(&hm(1, 0), &dur("1 month"), false).unwrap_err();
    assert_eq!(err_text(&e), "cannot combine Time and Quantity in months");
}

#[test]
fn time_steps_wrap() {
    property("time wrap", 0xda7e_0003, 1000, |rng| {
        let t = Rat::new(int(rng.range_i64(0, 86_399_999)), int(1000)).unwrap();
        let s = Rat::new(int(rng.range_i64(-1_000_000_000, 1_000_000_000)), int(7)).unwrap();
        let q = match Quantity::measure(s.clone(), CompoundUnit::builtin("s").unwrap()).unwrap() {
            Measure::Quantity(q) => q,
            Measure::Number(_) => return Err("number".into()),
        };
        let up = time_step(&t, &q, false).map_err(|e| format!("{e:?}"))?;
        let down = time_step(&up, &q, true).map_err(|e| format!("{e:?}"))?;
        if down != t {
            return Err(format!("{t:?} + {s:?} - {s:?} = {down:?}"));
        }
        if up.is_negative() || up >= Rat::from_i64(86_400) {
            return Err(format!("{up:?} is outside the day"));
        }
        // The difference is a whole number of days.
        let days = (&(&t + &s) - &up)
            .checked_div(&Rat::from_i64(86_400))
            .unwrap();
        if !days.is_whole() {
            return Err(format!("{t:?} + {s:?} = {up:?}"));
        }
        Ok(())
    });
}

#[test]
fn offsets() {
    assert_eq!(offset_minutes(&rat("1")).unwrap(), 60);
    assert_eq!(offset_minutes(&rat("5.5")).unwrap(), 330);
    assert_eq!(offset_minutes(&rat("-3")).unwrap(), -180);
    assert_eq!(offset_minutes(&rat("14")).unwrap(), 840);
    assert_eq!(offset_minutes(&rat("-14")).unwrap(), -840);
    assert_eq!(offset_minutes(&rat("5.75")).unwrap(), 345);
    assert_eq!(offset_minutes(&rat("1/3")).unwrap(), 20);
    assert_eq!(fmt_offset(60), "offset(1)");
    assert_eq!(fmt_offset(330), "offset(5.5)");
    assert_eq!(fmt_offset(-180), "offset(-3)");
    assert_eq!(fmt_offset(0), "offset(0)");
    assert_eq!(fmt_offset(20), "offset(1/3)");
    let e = offset_minutes(&rat("15")).unwrap_err();
    assert_eq!(
        err_text(&e),
        "offset needs a number of hours from -14 to 14, found 15"
    );
    assert!(offset_minutes(&rat("-14.01")).is_err());
    let e = offset_minutes(&rat("0.01")).unwrap_err();
    assert_eq!(
        err_text(&e),
        "offset needs a whole number of minutes, found 0.01"
    );
}

// ---------------------------------------------------------------------------
// Moments
// ---------------------------------------------------------------------------

fn moment(d: Date, h: i64, m: i64, offset_hours: &str) -> Moment {
    Moment::new(d, hm(h, m), offset_minutes(&rat(offset_hours)).unwrap()).unwrap()
}

#[test]
fn moments() {
    let meeting = moment((2026, 12, 11), 14, 30, "1");
    assert_eq!(
        meeting.to_string(),
        "moment(date(2026, 12, 11), time(14, 30), offset(1))"
    );
    // The same instant in another offset is equal.
    let utc = moment((2026, 12, 11), 13, 30, "0");
    assert_eq!(meeting, utc);
    assert_eq!(hash(&meeting), hash(&utc));
    assert_eq!(meeting.cmp(&utc), Ordering::Equal);
    let shown = meeting.at_offset(120).unwrap();
    assert_eq!(
        shown.to_string(),
        "moment(date(2026, 12, 11), time(15, 30), offset(2))"
    );
    assert_eq!(shown, meeting);
    // Across midnight and the year end.
    let late = moment((2026, 12, 31), 23, 30, "0");
    assert_eq!(
        late.at_offset(60).unwrap().to_string(),
        "moment(date(2027, 1, 1), time(0, 30), offset(1))"
    );
    assert_eq!(
        late.at_offset(-330).unwrap().to_string(),
        "moment(date(2026, 12, 31), time(18, 0), offset(-5.5))"
    );
    assert_eq!(
        late.step(&dur("1.5 h"), false).unwrap().to_string(),
        "moment(date(2027, 1, 1), time(1, 0), offset(0))"
    );
    assert_eq!(
        late.step(&dur("1 d"), true).unwrap().to_string(),
        "moment(date(2026, 12, 30), time(23, 30), offset(0))"
    );
    // Calendar steps keep the time and the offset; the date clamps.
    let end = moment((2026, 1, 31), 9, 15, "-3");
    assert_eq!(
        end.step(&dur("1 month"), false).unwrap().to_string(),
        "moment(date(2026, 2, 28), time(9, 15), offset(-3))"
    );
    assert_eq!(
        end.step(&dur("1 year"), true).unwrap().to_string(),
        "moment(date(2025, 1, 31), time(9, 15), offset(-3))"
    );
    // moment - moment, in s, across offsets.
    let a = moment((2026, 12, 11), 14, 30, "1");
    let b = moment((2026, 12, 11), 14, 30, "2");
    assert_eq!(a.diff(&b).unwrap().to_string(), "3600 s");
    assert_eq!(b.diff(&a).unwrap().to_string(), "-3600 s");
    assert!(b < a);
    // Errors.
    let e = end.step(&dur("2 kg"), false).unwrap_err();
    assert_eq!(err_text(&e), "cannot combine Moment and Mass");
    assert!(end.step(&dur("0.5 months"), false).is_err());
    let first = moment((1, 1, 1), 0, 0, "14");
    assert!(first.at_offset(-840).is_err());
    assert!(first.step(&dur("1 s"), true).is_err());
    assert!(first.step(&dur("1 s"), false).is_ok());
    let last = moment((9999, 12, 31), 23, 59, "-14");
    assert!(last.at_offset(840).is_err());
    assert!(last.step(&dur("1 min"), false).is_err());
    assert!(last.step(&dur("1 month"), false).is_err());
    assert!(Moment::new((2026, 2, 30), Rat::zero(), 0).is_err());
    assert!(Moment::new((2026, 2, 1), Rat::from_i64(86_400), 0).is_err());
    assert!(Moment::new((2026, 2, 1), Rat::from_i64(-1), 0).is_err());
    assert!(Moment::new((2026, 2, 1), Rat::zero(), 841).is_err());
    assert!(meeting.at_offset(-841).is_err());
}

#[test]
fn moments_across_offsets_and_midnight() {
    property("moments", 0xda7e_0004, 1000, |rng| {
        let d = random_date(rng);
        let t = Rat::new(int(rng.range_i64(0, 86_399 * 4)), int(4)).unwrap();
        let o = i16::try_from(rng.range_i64(-840, 840)).unwrap();
        let m = Moment::new(d, t, o).map_err(|e| format!("{e:?}"))?;
        let o2 = i16::try_from(rng.range_i64(-840, 840)).unwrap();
        let Ok(shown) = m.at_offset(o2) else {
            // Only at the very ends of the range.
            return if d.0 == 1 || d.0 == 9999 {
                Ok(())
            } else {
                Err(format!("{m} at offset {o2}"))
            };
        };
        if shown != m || shown.offset() != o2 || hash(&shown) != hash(&m) {
            return Err(format!("{m} at {o2} is {shown}"));
        }
        let back = shown.at_offset(o).map_err(|e| format!("{e:?}"))?;
        if back.to_string() != m.to_string() {
            return Err(format!("{m} there and back is {back}"));
        }
        // A step of seconds moves the instant by that much.
        let secs = Rat::new(int(rng.range_i64(-10_000_000, 10_000_000)), int(3)).unwrap();
        let q = match Quantity::measure(secs.clone(), CompoundUnit::builtin("s").unwrap())
            .map_err(|e| format!("{e:?}"))?
        {
            Measure::Quantity(q) => q,
            Measure::Number(_) => return Err("number".into()),
        };
        if let Ok(moved) = m.step(&q, false) {
            let diff = moved.diff(&m).map_err(|e| format!("{e:?}"))?;
            if diff.value() != &secs || moved.offset() != o {
                return Err(format!("{m} + {q} = {moved}"));
            }
            if (&moved.instant() - &m.instant()) != secs {
                return Err(format!("{m} + {q}: instants"));
            }
        }
        Ok(())
    });
}

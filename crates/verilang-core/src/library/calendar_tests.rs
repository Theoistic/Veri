//! Tests of the date and time functions, called the way the interpreter
//! calls them: the form found by `resolve_call` from the argument types,
//! then `library::call`. Literal errors are checked against `precheck`.

use super::*;
use crate::budget::{Budget, Limits};
use crate::library::unit::{CompoundUnit, Dimension, Measure, Quantity, UnitRegistry};
use crate::library::{FUNCTIONS, LibCx, check_literals, dim_div, dim_mul, resolve_call};
use crate::syntax::Span;
use crate::testkit::property;
use crate::types::{Type, Types};

fn num(text: &str) -> Value {
    let n = match text.strip_prefix('-') {
        Some(rest) => Rat::parse_literal(rest, 1000).unwrap().neg(),
        None => Rat::parse_literal(text, 1000).unwrap(),
    };
    Value::Number(n)
}

fn int(n: i64) -> Value {
    Value::Number(Rat::from_i64(n))
}

fn type_of(v: &Value) -> Type {
    match v {
        Value::Number(n) if n.is_whole() => Type::Int,
        Value::Number(_) => Type::Number,
        Value::Date(..) => Type::Date,
        Value::Time(_) => Type::Time,
        Value::Moment(_) => Type::Moment,
        Value::Offset(_) => Type::Offset,
        Value::Quantity(q) => Type::Quantity(q.dimension().clone()),
        other => panic!("no type for {other:?}"),
    }
}

/// The call as the interpreter makes it: resolved from the argument types,
/// then called. For calls whose arguments are all numbers, the literal check
/// must give the same error as the call, or none when the call succeeds.
fn run(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let types = Types::new();
    let units = UnitRegistry::new();
    let arg_types: Vec<Type> = args.iter().map(type_of).collect();
    let chosen = resolve_call(name, &arg_types, &types, false)
        .expect("a library function")
        .expect("a form");
    let limits = Limits::default();
    let mut budget = Budget::new(limits);
    let mut cx = LibCx {
        budget: &mut budget,
        limits,
        types: &types,
        units: &units,
    };
    let result = crate::library::call(chosen.row, chosen.overload, args, &mut cx);
    if args.iter().all(|a| matches!(a, Value::Number(_))) {
        let literals: Vec<Option<Value>> = args.iter().cloned().map(Some).collect();
        let pre = check_literals(chosen.row, &literals, &types);
        match (&result, &pre) {
            (Ok(_), None) => {}
            (Err(LibError::Problem(p)), Some(q)) => assert_eq!(p, q, "{name}{args:?}"),
            _ => panic!("precheck and call disagree on {name}{args:?}: {result:?} / {pre:?}"),
        }
    }
    result
}

fn show(v: &Value) -> String {
    v.full_text(&Types::new())
}

fn ok(name: &str, args: &[Value]) -> String {
    match run(name, args) {
        Ok(v) => show(&v),
        Err(e) => panic!("{name}{args:?} failed: {e:?}"),
    }
}

fn problem_of(name: &str, args: &[Value]) -> LiteralProblem {
    match run(name, args) {
        Err(LibError::Problem(p)) => p,
        other => panic!("{name}{args:?} gave {other:?}"),
    }
}

/// The error rendered as `answer name(…)` would show it: the call starts
/// at column 8.
fn rendered(name: &str, args: &[Value]) -> String {
    let p = problem_of(name, args);
    let source = format!("answer {name}(…)");
    let end = 7 + u32::try_from(name.len()).unwrap();
    p.diagnostic(Span::new(7, end), &[]).render(&source)
}

fn message(name: &str, args: &[Value]) -> String {
    let p = problem_of(name, args);
    p.diagnostic(Span::new(0, 1), &[]).message
}

fn row_of(signature: &str) -> usize {
    FUNCTIONS
        .iter()
        .position(|f| f.signature == signature)
        .unwrap()
}

fn date_v(y: i64, m: i64, d: i64) -> Value {
    run("date", &[int(y), int(m), int(d)]).unwrap()
}

fn time_v(h: i64, m: i64) -> Value {
    run("time", &[int(h), int(m)]).unwrap()
}

fn offset_v(hours: &str) -> Value {
    run("offset", &[num(hours)]).unwrap()
}

fn moment_v(date: Value, time: Value, offset: Value) -> Value {
    run("moment", &[date, time, offset]).unwrap()
}

fn meeting() -> Value {
    moment_v(date_v(2026, 12, 11), time_v(14, 30), offset_v("1"))
}

// ---------------------------------------------------------------------------
// The documents' examples and the corpus cases
// ---------------------------------------------------------------------------

#[test]
fn values_print_as_the_documents_show() {
    assert_eq!(
        ok("date", &[int(2026), int(12), int(11)]),
        "date(2026, 12, 11)"
    );
    assert_eq!(ok("time", &[int(14), int(30)]), "time(14, 30)");
    assert_eq!(ok("time", &[int(14), int(30), int(15)]), "time(14, 30, 15)");
    assert_eq!(
        ok("time", &[int(14), int(30), num("15.5")]),
        "time(14, 30, 15.5)"
    );
    for (hours, shown) in [
        ("1", "offset(1)"),
        ("5.5", "offset(5.5)"),
        ("-3", "offset(-3)"),
    ] {
        assert_eq!(ok("offset", &[num(hours)]), shown);
    }
    assert_eq!(
        show(&meeting()),
        "moment(date(2026, 12, 11), time(14, 30), offset(1))"
    );
}

#[test]
fn weekday_gives_a_named_value_of_the_built_in_type() {
    let friday = run("weekday", &[date_v(2026, 12, 11)]).unwrap();
    assert!(matches!(friday, Value::Named(t, 4) if t == TypeId::WEEKDAY));
    assert_eq!(show(&friday), "friday");
    // language-design.md: 2026-12-11 plus 45 days is a Monday.
    let due = date::add_days((2026, 12, 11), &Int::from_i64(45)).unwrap();
    assert_eq!(due, (2027, 1, 25));
    assert_eq!(ok("weekday", &[date_v(2027, 1, 25)]), "monday");
    // corpus define-weekday-pattern: 2026-12-12 is a Saturday.
    assert_eq!(ok("weekday", &[date_v(2026, 12, 12)]), "saturday");
    // 0001-01-01 is a Monday, 9999-12-31 a Friday.
    assert_eq!(ok("weekday", &[date_v(1, 1, 1)]), "monday");
    assert_eq!(ok("weekday", &[date_v(9999, 12, 31)]), "friday");
}

#[test]
fn parts_of_dates_times_and_moments() {
    let d = date_v(2026, 12, 11);
    for (name, want) in [("year", "2026"), ("month", "12"), ("day", "11")] {
        assert_eq!(ok(name, std::slice::from_ref(&d)), want);
        assert_eq!(ok(name, &[meeting()]), want);
    }
    let t = time_v(9, 5);
    assert_eq!(ok("hour", std::slice::from_ref(&t)), "9");
    assert_eq!(ok("minute", std::slice::from_ref(&t)), "5");
    assert_eq!(ok("hour", &[meeting()]), "14");
    assert_eq!(ok("minute", &[meeting()]), "30");
    assert_eq!(ok("date", &[meeting()]), "date(2026, 12, 11)");
    assert_eq!(ok("time", &[meeting()]), "time(14, 30)");
    // Seconds do not change the hour or minute.
    let t = run("time", &[int(23), int(59), num("59.999")]).unwrap();
    assert_eq!(ok("hour", std::slice::from_ref(&t)), "23");
    assert_eq!(ok("minute", &[t]), "59");
}

#[test]
fn the_forms_given_only_in_notes_are_reached() {
    // `year(m)` resolves to its own row, and the value is read either way.
    let types = Types::new();
    for (name, sig) in [
        ("year", "year(m: Moment)"),
        ("month", "month(m: Moment)"),
        ("day", "day(m: Moment)"),
        ("hour", "hour(m: Moment)"),
        ("minute", "minute(m: Moment)"),
        ("date", "date(m: Moment)"),
        ("time", "time(m: Moment)"),
    ] {
        let chosen = resolve_call(name, &[Type::Moment], &types, false)
            .unwrap()
            .unwrap();
        assert_eq!(chosen.row, row_of(sig), "{name}");
    }
}

#[test]
fn at_offset_shows_the_same_instant() {
    let shown = run("at_offset", &[meeting(), offset_v("2")]).unwrap();
    assert_eq!(
        show(&shown),
        "moment(date(2026, 12, 11), time(15, 30), offset(2))"
    );
    let late = moment_v(date_v(2026, 12, 11), time_v(23, 30), offset_v("0"));
    assert_eq!(
        ok("at_offset", &[late, offset_v("5.5")]),
        "moment(date(2026, 12, 12), time(5, 0), offset(5.5))"
    );
    let early = moment_v(date_v(2026, 1, 1), time_v(0, 15), offset_v("0"));
    assert_eq!(
        ok("at_offset", &[early, offset_v("-14")]),
        "moment(date(2025, 12, 31), time(10, 15), offset(-14))"
    );
}

#[test]
fn at_offset_past_the_years_one_to_9999_is_invalid_date() {
    let last = moment_v(date_v(9999, 12, 31), time_v(23, 0), offset_v("0"));
    let p = match run("at_offset", &[last, offset_v("14")]) {
        Err(LibError::Problem(p)) => p,
        other => panic!("{other:?}"),
    };
    assert_eq!(p.kind, ErrorKind::InvalidDate);
    let first = moment_v(date_v(1, 1, 1), time_v(0, 0), offset_v("0"));
    assert!(run("at_offset", &[first.clone(), offset_v("-1")]).is_err());
    assert!(run("at_offset", &[first, offset_v("1")]).is_ok());
}

#[test]
fn leap_years_and_month_lengths() {
    assert_eq!(ok("is_leap_year", &[int(2024)]), "true");
    assert_eq!(ok("is_leap_year", &[int(1900)]), "false");
    assert_eq!(ok("is_leap_year", &[int(2000)]), "true");
    assert_eq!(ok("days_in_month", &[int(2024), int(2)]), "29");
    assert_eq!(ok("days_in_month", &[int(2026), int(2)]), "28");
    assert_eq!(ok("days_in_month", &[int(2026), int(4)]), "30");
    // Any whole year: the rule extended both ways.
    assert_eq!(ok("is_leap_year", &[int(0)]), "true");
    assert_eq!(ok("is_leap_year", &[int(-4)]), "true");
    assert_eq!(ok("is_leap_year", &[int(-100)]), "false");
    assert_eq!(ok("is_leap_year", &[num("-400")]), "true");
    let huge = "1".to_string() + &"0".repeat(40);
    assert_eq!(ok("is_leap_year", &[num(&huge)]), "true");
    let huge_plus = "1".to_string() + &"0".repeat(39) + "4";
    assert_eq!(ok("is_leap_year", &[num(&huge_plus)]), "true");
    let huge_odd = "1".to_string() + &"0".repeat(39) + "1";
    assert_eq!(ok("is_leap_year", &[num(&huge_odd)]), "false");
    assert_eq!(ok("days_in_month", &[num(&huge), int(2)]), "29");
}

// ---------------------------------------------------------------------------
// Errors, with their exact text, and the literal checks
// ---------------------------------------------------------------------------

#[test]
fn the_corpus_errors_render_exactly() {
    assert_eq!(
        rendered("time", &[int(25), int(0)]),
        "error at line 1, column 8\n  time needs an hour from 0 to 23, found 25"
    );
    assert_eq!(
        rendered("date", &[int(2026), int(2), int(30)]),
        "error at line 1, column 8\n  no such date: date(2026, 2, 30)"
    );
}

#[test]
fn every_range_edge() {
    let date = |y: &str, m: &str, d: &str| message("date", &[num(y), num(m), num(d)]);
    assert_eq!(
        date("0", "1", "1"),
        "date needs a year from 1 to 9999, found 0"
    );
    assert_eq!(
        date("10000", "1", "1"),
        "date needs a year from 1 to 9999, found 10000"
    );
    assert_eq!(
        date("-1", "1", "1"),
        "date needs a year from 1 to 9999, found -1"
    );
    assert_eq!(
        date("2026", "0", "1"),
        "date needs a month from 1 to 12, found 0"
    );
    assert_eq!(
        date("2026", "13", "1"),
        "date needs a month from 1 to 12, found 13"
    );
    assert_eq!(
        date("2026", "1", "0"),
        "date needs a day from 1 to 31, found 0"
    );
    assert_eq!(
        date("2026", "1", "32"),
        "date needs a day from 1 to 31, found 32"
    );
    assert_eq!(date("2023", "2", "29"), "no such date: date(2023, 2, 29)");
    assert_eq!(date("2026", "4", "31"), "no such date: date(2026, 4, 31)");
    // The year is checked first, then the month, then the day.
    assert_eq!(
        date("0", "13", "32"),
        "date needs a year from 1 to 9999, found 0"
    );
    let huge = "1".to_string() + &"0".repeat(40);
    assert_eq!(
        date(&huge, "1", "1"),
        format!("date needs a year from 1 to 9999, found {huge}")
    );
    for (y, m, d) in [(1, 1, 1), (9999, 12, 31), (2024, 2, 29), (2026, 1, 31)] {
        assert!(run("date", &[int(y), int(m), int(d)]).is_ok());
    }

    let time = |args: &[&str]| {
        let args: Vec<Value> = args.iter().map(|a| num(a)).collect();
        message("time", &args)
    };
    assert_eq!(
        time(&["-1", "0"]),
        "time needs an hour from 0 to 23, found -1"
    );
    assert_eq!(
        time(&["24", "0"]),
        "time needs an hour from 0 to 23, found 24"
    );
    assert_eq!(
        time(&["0", "60"]),
        "time needs a minute from 0 to 59, found 60"
    );
    assert_eq!(
        time(&["0", "-1"]),
        "time needs a minute from 0 to 59, found -1"
    );
    assert_eq!(
        time(&["0", "0", "60"]),
        "time needs a second from 0 up to but not including 60, found 60"
    );
    assert_eq!(
        time(&["0", "0", "-0.5"]),
        "time needs a second from 0 up to but not including 60, found -0.5"
    );
    assert_eq!(
        time(&["25", "61", "61"]),
        "time needs an hour from 0 to 23, found 25"
    );
    assert!(run("time", &[int(23), int(59), num("59.999")]).is_ok());
    assert!(run("time", &[int(0), int(0), int(0)]).is_ok());
    assert_eq!(
        ok("time", &[int(0), int(0), num("0.25")]),
        "time(0, 0, 0.25)"
    );

    let offset = |h: &str| message("offset", &[num(h)]);
    assert_eq!(
        offset("15"),
        "offset needs a number of hours from -14 to 14, found 15"
    );
    assert_eq!(
        offset("-14.5"),
        "offset needs a number of hours from -14 to 14, found -14.5"
    );
    assert_eq!(
        offset("5.001"),
        "offset needs a whole number of minutes, found 5.001"
    );
    assert_eq!(ok("offset", &[num("14")]), "offset(14)");
    assert_eq!(ok("offset", &[num("-14")]), "offset(-14)");
    assert_eq!(ok("offset", &[num("5.25")]), "offset(5.25)");
    assert_eq!(ok("offset", &[num("0")]), "offset(0)");

    assert_eq!(
        message("days_in_month", &[int(2026), int(13)]),
        "days_in_month needs a month from 1 to 12, found 13"
    );
    assert_eq!(
        message("days_in_month", &[int(2026), int(0)]),
        "days_in_month needs a month from 1 to 12, found 0"
    );
}

#[test]
fn errors_point_at_the_function_name() {
    let p = problem_of("time", &[int(25), int(0)]);
    assert_eq!(p.arg, None);
    assert_eq!(p.kind, ErrorKind::InvalidArgument);
    assert_eq!(
        problem_of("date", &[int(2026), int(2), int(30)]).kind,
        ErrorKind::InvalidDate
    );
}

#[test]
fn literal_checks_with_some_arguments_unknown() {
    let types = Types::new();
    let date_row = row_of("date(year: Whole, month: Whole, day: Whole)");
    let check = |row: usize, args: &[Option<Value>]| {
        check_literals(row, args, &types).map(|p| p.diagnostic(Span::new(0, 1), &[]).message)
    };
    // The month is decided once the year is a literal, whatever the day.
    assert_eq!(
        check(date_row, &[Some(int(2026)), Some(int(13)), None]).as_deref(),
        Some("date needs a month from 1 to 12, found 13")
    );
    // An unknown year might fail first: nothing is decided.
    assert_eq!(check(date_row, &[None, Some(int(13)), Some(int(1))]), None);
    assert_eq!(check(date_row, &[None, Some(int(2)), Some(int(30))]), None);
    // The end of the month needs all three.
    assert_eq!(
        check(date_row, &[Some(int(2026)), Some(int(2)), None]),
        None
    );
    assert_eq!(check(date_row, &[None, None, None]), None);

    let time2 = row_of("time(hour: Whole, minute: Whole)");
    let time3 = row_of("time(hour: Whole, minute: Whole, second: Number)");
    assert_eq!(
        check(time2, &[Some(int(25)), None]).as_deref(),
        Some("time needs an hour from 0 to 23, found 25")
    );
    assert_eq!(check(time2, &[None, Some(int(60))]), None);
    assert_eq!(check(time3, &[Some(int(1)), None, Some(int(60))]), None);
    assert_eq!(
        check(time3, &[Some(int(1)), Some(int(0)), Some(int(60))]).as_deref(),
        Some("time needs a second from 0 up to but not including 60, found 60")
    );
    assert_eq!(
        check(time3, &[Some(int(1)), Some(int(60)), None]).as_deref(),
        Some("time needs a minute from 0 to 59, found 60")
    );

    let dim = row_of("days_in_month(year: Whole, month: Whole)");
    assert_eq!(
        check(dim, &[None, Some(int(13))]).as_deref(),
        Some("days_in_month needs a month from 1 to 12, found 13")
    );
    assert_eq!(check(dim, &[Some(int(2026)), None]), None);
    // Wholeness is checked before the range.
    let p = check_literals(
        date_row,
        &[Some(int(2026)), Some(num("2.5")), Some(int(1))],
        &types,
    )
    .unwrap();
    assert_eq!(p.kind, ErrorKind::NotAWholeNumber);
}

#[test]
fn no_literal_rule_for_the_other_functions() {
    for name in [
        "moment",
        "at_offset",
        "weekday",
        "year",
        "hour",
        "is_leap_year",
    ] {
        for f in forms_of(name) {
            assert!(precheck(name, f, &[None, None, None]).is_none());
        }
    }
    assert!(precheck("is_leap_year", 0, &[Some(int(-7))]).is_none());
    assert!(precheck("sum", 0, &[Some(int(1))]).is_none());
}

fn forms_of(name: &str) -> Vec<usize> {
    crate::library::forms(name).map(|s| s.row).collect()
}

#[test]
fn functions_of_other_files_are_not_held() {
    let types = Types::new();
    let units = UnitRegistry::new();
    let limits = Limits::default();
    let mut budget = Budget::new(limits);
    let mut cx = LibCx {
        budget: &mut budget,
        limits,
        types: &types,
        units: &units,
    };
    assert!(call("sum", 0, 0, &[], &mut cx).is_none());
    assert!(call("expand", 0, 0, &[], &mut cx).is_none());
    // Values of the wrong shape are an internal error, never a panic.
    let r = call("year", 0, 0, &[Value::Bool(true)], &mut cx);
    assert!(matches!(r, Some(Err(LibError::Problem(p))) if p.kind == ErrorKind::Internal));
    assert!(matches!(call("date", 0, 0, &[], &mut cx), Some(Err(_))));
}

// ---------------------------------------------------------------------------
// Properties against slow versions
// ---------------------------------------------------------------------------

fn slow_leap(y: i128) -> bool {
    if y % 400 == 0 {
        true
    } else if y % 100 == 0 {
        false
    } else {
        y % 4 == 0
    }
}

fn slow_days(y: i128, m: i64) -> i64 {
    match m {
        2 if slow_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[test]
fn leap_years_and_month_lengths_match_the_rule_written_slowly() {
    property("calendar leap years", 0x1ea9, 400, |rng| {
        let y = match rng.below(4) {
            0 => i128::from(rng.range_i64(-1000, 3000)),
            1 => i128::from(rng.range_i64(i64::MIN, i64::MAX)),
            2 => i128::from(rng.range_i64(-1000, 1000)) * 400 + i128::from(rng.range_i64(-4, 4)),
            _ => i128::from(rng.range_i64(i64::MIN, i64::MAX)) * 1_000_000_007,
        };
        let year = Value::Number(Rat::from_i128(y));
        let got =
            show(&run("is_leap_year", std::slice::from_ref(&year)).map_err(|e| format!("{e:?}"))?);
        if got != slow_leap(y).to_string() {
            return Err(format!("is_leap_year({y}) gave {got}"));
        }
        let m = rng.range_i64(1, 12);
        let got = show(&run("days_in_month", &[year, int(m)]).map_err(|e| format!("{e:?}"))?);
        if got != slow_days(y, m).to_string() {
            return Err(format!("days_in_month({y}, {m}) gave {got}"));
        }
        Ok(())
    });
}

/// The weekday by counting days from 0001-01-01, a Monday, a year at a time.
fn slow_weekday(y: i64, m: i64, d: i64) -> i64 {
    let mut days: i64 = 0;
    for year in 1..y {
        days += if slow_leap(i128::from(year)) {
            366
        } else {
            365
        };
    }
    for month in 1..m {
        days += slow_days(i128::from(y), month);
    }
    (days + d - 1) % 7
}

#[test]
fn dates_round_trip_and_weekdays_match_a_day_count() {
    property("calendar dates", 0xda7e, 300, |rng| {
        let y = match rng.below(3) {
            0 => rng.range_i64(1, 9999),
            1 => *rng.pick(&[1, 2, 99, 100, 400, 1600, 1900, 2000, 9998, 9999]),
            _ => rng.range_i64(1890, 2110),
        };
        let m = rng.range_i64(1, 12);
        let d = rng.range_i64(1, 31);
        let r = run("date", &[int(y), int(m), int(d)]);
        if d > slow_days(i128::from(y), m) {
            return match r {
                Err(LibError::Problem(p)) if p.kind == ErrorKind::InvalidDate => Ok(()),
                other => Err(format!("date({y}, {m}, {d}) gave {other:?}")),
            };
        }
        let v = r.map_err(|e| format!("{e:?}"))?;
        for (name, want) in [("year", y), ("month", m), ("day", d)] {
            let got = show(&run(name, std::slice::from_ref(&v)).map_err(|e| format!("{e:?}"))?);
            if got != want.to_string() {
                return Err(format!("{name} of date({y}, {m}, {d}) gave {got}"));
            }
        }
        let got = show(&run("weekday", &[v]).map_err(|e| format!("{e:?}"))?);
        let want = crate::types::WEEKDAYS
            .get(usize::try_from(slow_weekday(y, m, d)).unwrap())
            .unwrap();
        if got != *want {
            return Err(format!(
                "weekday of date({y}, {m}, {d}) gave {got}, not {want}"
            ));
        }
        Ok(())
    });
}

#[test]
fn at_offset_keeps_the_instant_and_round_trips() {
    property("calendar at_offset", 0x0ff5, 300, |rng| {
        let quarters = |rng: &mut crate::testkit::Rng| rng.range_i64(-56, 56);
        let hours = |q: i64| Value::Number(Rat::new(Int::from_i64(q), Int::from_i64(4)).unwrap());
        let (q0, q1) = (quarters(rng), quarters(rng));
        let (o0, o1) = (
            run("offset", &[hours(q0)]).map_err(|e| format!("{e:?}"))?,
            run("offset", &[hours(q1)]).map_err(|e| format!("{e:?}"))?,
        );
        let y = rng.range_i64(2, 9998);
        let m = rng.range_i64(1, 12);
        let d = rng.range_i64(1, 28);
        let s = Value::Number(
            Rat::new(Int::from_i64(rng.range_i64(0, 599)), Int::from_i64(10)).unwrap(),
        );
        let t = run(
            "time",
            &[int(rng.range_i64(0, 23)), int(rng.range_i64(0, 59)), s],
        )
        .map_err(|e| format!("{e:?}"))?;
        let m0 = run("moment", &[date_v(y, m, d), t, o0.clone()]).map_err(|e| format!("{e:?}"))?;
        let m1 = run("at_offset", &[m0.clone(), o1.clone()]).map_err(|e| format!("{e:?}"))?;
        let (Value::Moment(a), Value::Moment(b)) = (&m0, &m1) else {
            return Err("not moments".to_string());
        };
        if a.instant() != b.instant() {
            return Err(format!("{} and {} differ", show(&m0), show(&m1)));
        }
        if Value::Offset(b.offset()) != o1 {
            return Err(format!("{} is not in {}", show(&m1), show(&o1)));
        }
        // The local time moves by exactly the change of offset.
        let local =
            |m: &Moment| &Rat::from_i64(date::day_number(m.date()) * date::DAY_SECONDS) + m.time();
        let moved = &local(b) - &local(a);
        if moved != Rat::from_i64((q1 - q0) * 15 * 60) {
            return Err(format!("{} to {} moved {moved}", show(&m0), show(&m1)));
        }
        let back = run("at_offset", &[m1.clone(), o0]).map_err(|e| format!("{e:?}"))?;
        if show(&back) != show(&m0) {
            return Err(format!("{} came back as {}", show(&m0), show(&back)));
        }
        Ok(())
    });
}

#[test]
fn times_round_trip() {
    property("calendar times", 0x7173, 300, |rng| {
        let (h, m) = (rng.range_i64(0, 23), rng.range_i64(0, 59));
        let s = Rat::new(Int::from_i64(rng.range_i64(0, 5999)), Int::from_i64(100)).unwrap();
        let t = run("time", &[int(h), int(m), Value::Number(s.clone())])
            .map_err(|e| format!("{e:?}"))?;
        let Value::Time(secs) = &t else {
            return Err("not a time".to_string());
        };
        if *secs != &Rat::from_i64(h * 3600 + m * 60) + &s {
            return Err(format!("time({h}, {m}, {s}) is {secs} seconds"));
        }
        let got_h = show(&run("hour", std::slice::from_ref(&t)).map_err(|e| format!("{e:?}"))?);
        let got_m = show(&run("minute", &[t]).map_err(|e| format!("{e:?}"))?);
        if got_h != h.to_string() || got_m != m.to_string() {
            return Err(format!("time({h}, {m}, {s}) read back {got_h}, {got_m}"));
        }
        Ok(())
    });
}

// ---------------------------------------------------------------------------
// The two corrections in `unit.rs`
// ---------------------------------------------------------------------------

fn quantity(n: &str, unit: &str) -> Quantity {
    let Value::Number(n) = num(n) else {
        unreachable!()
    };
    match Quantity::measure(n, CompoundUnit::builtin(unit).unwrap()).unwrap() {
        Measure::Quantity(q) => q,
        Measure::Number(_) => unreachable!(),
    }
}

#[test]
fn a_kelvin_temperature_times_a_number_in_either_order() {
    let temp = quantity("300", "K").dimension().clone();
    let none = Dimension::none();
    // At type level: both orders, and a temperature divided by a number.
    assert_eq!(dim_mul(&temp, &none).unwrap(), temp);
    assert_eq!(dim_mul(&none, &temp).unwrap(), temp);
    assert_eq!(dim_div(&temp, &none).unwrap(), temp);
    assert!(dim_div(&none, &temp).is_err());
    assert!(dim_mul(&quantity("1", "m").dimension().clone(), &temp).is_err());
    assert!(dim_mul(&temp, &quantity("1", "s").dimension().clone()).is_err());
    // When the program runs: `2 * 300 K` is `600 K`, as `300 K * 2` is.
    let two = Rat::from_i64(2);
    let k = quantity("300", "K");
    assert_eq!(Quantity::number_mul(&two, &k).unwrap().to_string(), "600 K");
    assert_eq!(k.mul_number(&two).unwrap().to_string(), "600 K");
    // A scale with an offset is refused in both orders, naming the operands
    // as written.
    let c = quantity("20", "degC");
    let left = Quantity::number_mul(&two, &c).unwrap_err();
    let right = c.mul_number(&two).unwrap_err();
    assert!(
        left.diagnostic(Span::at(0))
            .to_string()
            .starts_with("cannot combine Number and Temperature")
    );
    assert!(
        right
            .diagnostic(Span::at(0))
            .to_string()
            .starts_with("cannot combine Temperature and Number")
    );
}

#[test]
fn a_unit_counts_its_atoms() {
    assert_eq!(CompoundUnit::builtin("km").unwrap().atom_count(), 1);
    let speed = match quantity("1", "km").div(&quantity("1", "h")).unwrap() {
        Measure::Quantity(q) => q,
        Measure::Number(_) => unreachable!(),
    };
    assert_eq!(speed.unit().to_string(), "km/h");
    assert_eq!(speed.unit().atom_count(), 2);
    let area = match quantity("2", "m").mul(&quantity("3", "m")).unwrap() {
        Measure::Quantity(q) => q,
        Measure::Number(_) => unreachable!(),
    };
    assert_eq!(area.unit().to_string(), "m^2");
    assert_eq!(area.unit().atom_count(), 1);
}

// ---------------------------------------------------------------------------
// years_between, months_between, hours_minutes

fn between(name: &str, a: (i64, i64, i64), b: (i64, i64, i64)) -> String {
    ok(name, &[date_v(a.0, a.1, a.2), date_v(b.0, b.1, b.2)])
}

#[test]
fn whole_calendar_steps_between_two_dates() {
    let y = |a, b| between("years_between", a, b);
    let m = |a, b| between("months_between", a, b);
    assert_eq!(y((1990, 6, 15), (2026, 6, 14)), "35");
    assert_eq!(y((1990, 6, 15), (2026, 6, 15)), "36");
    assert_eq!(y((2026, 6, 15), (2026, 6, 15)), "0");
    // A birthday on 29 February comes on 28 February, as `+ 1 year` clamps.
    assert_eq!(y((2000, 2, 29), (2001, 2, 27)), "0");
    assert_eq!(y((2000, 2, 29), (2001, 2, 28)), "1");
    assert_eq!(y((2000, 2, 29), (2004, 2, 28)), "3");
    assert_eq!(y((2000, 2, 29), (2004, 2, 29)), "4");
    assert_eq!(m((2026, 1, 31), (2026, 2, 28)), "1");
    assert_eq!(m((2026, 1, 31), (2026, 3, 30)), "1");
    assert_eq!(m((2026, 1, 31), (2026, 3, 31)), "2");
    assert_eq!(m((2026, 1, 15), (2026, 1, 31)), "0");
    // Backwards: counted down from the first date.
    assert_eq!(y((2026, 6, 15), (1990, 6, 15)), "-36");
    assert_eq!(y((2026, 6, 14), (1990, 6, 15)), "-35");
    assert_eq!(m((2026, 3, 31), (2026, 2, 28)), "-1");
    assert_eq!(m((2001, 2, 28), (2001, 1, 30)), "0");
    assert_eq!(y((1, 1, 1), (9999, 12, 31)), "9998");
    assert_eq!(m((9999, 12, 31), (1, 1, 1)), "-119987");
}

#[test]
fn steps_between_agree_with_counting_one_step_at_a_time() {
    use super::date::add_months;
    let brute = |a: (i32, u8, u8), b: (i32, u8, u8), step: i64| -> i64 {
        let dir = if b >= a { 1 } else { -1 };
        let mut k = 0i64;
        loop {
            let next = add_months(a, &Int::from_i64(dir * (k + 1) * step));
            match next {
                Ok(d) if (dir == 1 && d <= b) || (dir == -1 && d >= b) => k += 1,
                _ => return dir * k,
            }
        }
    };
    property("steps_between", 0xDA7E, 400, |rng| {
        let pick = |rng: &mut crate::testkit::Rng| {
            let y = rng.range_i64(1995, 2010);
            let m = rng.range_i64(1, 12);
            let last = i64::from(super::date::days_in_month(y, u8::try_from(m).unwrap()));
            let d = if rng.chance(1, 3) {
                last
            } else {
                rng.range_i64(1, last)
            };
            (
                i32::try_from(y).unwrap(),
                u8::try_from(m).unwrap(),
                u8::try_from(d).unwrap(),
            )
        };
        let (a, b) = (pick(rng), pick(rng));
        for step in [1, 12] {
            let got = steps_between(a, b, step).map_err(|e| format!("{e:?}"))?;
            let want = brute(a, b, step);
            if got != want {
                return Err(format!("{a:?} {b:?} step {step}: {got}, not {want}"));
            }
        }
        Ok(())
    });
}

fn duration(n: &str, unit: &str) -> Value {
    let u = CompoundUnit::builtin(unit).unwrap();
    let Value::Number(v) = num(n) else {
        unreachable!()
    };
    Value::Quantity(Rc::new(Quantity::of(v, u).unwrap()))
}

#[test]
fn hours_minutes_splits_a_duration() {
    let sum = match (duration("7", "h"), duration("25", "min")) {
        (Value::Quantity(a), Value::Quantity(b)) => Value::Quantity(Rc::new(a.add(&b).unwrap())),
        _ => unreachable!(),
    };
    assert_eq!(ok("hours_minutes", &[sum]), "(hours: 7, minutes: 25)");
    assert_eq!(
        ok("hours_minutes", &[duration("0", "s")]),
        "(hours: 0, minutes: 0)"
    );
    assert_eq!(
        ok("hours_minutes", &[duration("90.5", "min")]),
        "(hours: 1, minutes: 30.5)"
    );
    assert_eq!(
        ok("hours_minutes", &[duration("2", "d")]),
        "(hours: 48, minutes: 0)"
    );
    assert_eq!(
        ok("hours_minutes", &[duration("59", "s")]),
        "(hours: 0, minutes: 59/60)"
    );
    assert_eq!(
        rendered("hours_minutes", &[duration("-5", "min")]),
        "error at line 1, column 8\n  hours_minutes needs a duration of at least 0, such as abs(d), found -5 min"
    );
}

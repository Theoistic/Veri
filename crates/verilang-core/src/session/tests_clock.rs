//! `Session`: the host's clock, which `today()` and `now()` read.

use std::cell::Cell;
use std::rc::Rc;

use super::*;

/// 2026-12-13 14:30 at offset 1, in seconds since 1970.
const BASE: i64 = 1_797_168_600;

/// A session whose clock counts its calls and gives a later moment, one
/// hour on, at each call.
fn counting() -> (Session, Rc<Cell<u32>>) {
    let calls = Rc::new(Cell::new(0u32));
    let seen = calls.clone();
    let mut s = Session::new(Limits::DEFAULT);
    s.set_clock(move || {
        let n = seen.get();
        seen.set(n + 1);
        ClockReading::new(BASE + 3600 * i64::from(n), 60).expect("a valid reading")
    });
    (s, calls)
}

fn text(s: &mut Session, program: &str) -> String {
    s.run(program).to_text(program)
}

#[test]
fn the_clock_is_read_once_per_run_wherever_it_is_called() {
    let (mut s, calls) = counting();
    let program = "\
define stamp(k: Number) gives Moment = now()
define day_of(k: Number) gives Date = date(stamp(k))
let a = stamp(1)
let b = stamp(2)
let c = day_of(1) = day_of(1)
let found = find n in 1..3 where date(now()) = today() and n = 2
let path = search d from today() until d = date(now()) + 2 days: [d + 1 day]
prove all n in Nat: n * 0 + hour(now()) = hour(stamp(n))
prove all n in 1..3: today() = date(now())
check a = b
check a = now()
check c
check length(found) = 1
check length(path) = 3
answer [a, b, now()]
";
    let r = s.run(program);
    assert_eq!(calls.get(), 1, "the clock was read more than once");
    assert!(r.is_ok(), "{}", r.to_text(program));
    assert_eq!(
        r.to_text(program),
        "check 1: true    moment(date(2026, 12, 13), time(14, 30), offset(1)) = moment(date(2026, 12, 13), time(14, 30), offset(1))
check 2: true    moment(date(2026, 12, 13), time(14, 30), offset(1)) = moment(date(2026, 12, 13), time(14, 30), offset(1))
check 3: true
check 4: true    1 = 1
check 5: true    3 = 3
prove 1: unknown  no method applies
prove 2: proved   by checking 3 cases
answer: [moment(date(2026, 12, 13), time(14, 30), offset(1)), moment(date(2026, 12, 13), time(14, 30), offset(1)), moment(date(2026, 12, 13), time(14, 30), offset(1))]
evidence: observed, from the clock"
    );
    let reading = r.clock.expect("the run read the clock");
    assert_eq!(
        (reading.unix_seconds(), reading.offset_minutes()),
        (BASE, 60)
    );
    // Nothing is kept for the next run: it reads the clock afresh.
    assert_eq!(
        text(&mut s, "answer now()"),
        "answer: moment(date(2026, 12, 13), time(15, 30), offset(1))\nevidence: observed, from the clock"
    );
    assert_eq!(calls.get(), 2);
}

#[test]
fn today_is_the_date_of_now_at_every_offset() {
    for (unix, offset) in [
        (BASE, 60),
        (BASE + 10 * 3600, 60),       // 00:30 the next day at +1, 23:30 in UTC
        (BASE, 840),                  // the next day at +14
        (BASE, -840),                 // the day before at -14
        (BASE + 9 * 3600 + 900, 330), // 05:15 the next day at +5:30
        (1_835_438_400, 0),           // 29 February 2028
        (1_798_761_599, 0),           // 23:59:59 on 31 December
    ] {
        let mut s = Session::new(Limits::DEFAULT);
        let reading = ClockReading::new(unix, offset).expect("valid");
        let expected = reading.moment().date();
        s.set_clock(move || reading.clone());
        let program = "answer [today() = date(now()), today() = date(at_offset(now(), offset(0)))]";
        let r = s.run(program);
        let utc = ClockReading::new(unix, 0).expect("valid").moment().date();
        assert_eq!(
            r.to_text(program),
            format!(
                "answer: [true, {}]\nevidence: observed, from the clock",
                expected == utc
            ),
            "at {unix} {offset}"
        );
    }
}

#[test]
fn a_run_that_reads_no_clock_never_calls_it() {
    let (mut s, calls) = counting();
    let program = "define stamp(k: Number) gives Moment = now()\nanswer date(2026, 12, 13) + 1 day";
    let r = s.run(program);
    assert_eq!(
        r.to_text(program),
        "answer: date(2026, 12, 14)\nevidence: computed"
    );
    assert!(r.clock.is_none());
    assert_eq!(s.check("answer today()"), Ok(()));
    assert_eq!(calls.get(), 0);
    assert!(s.has_clock());
}

#[test]
fn without_a_clock_today_and_now_are_no_clock() {
    let mut s = Session::new(Limits::DEFAULT);
    assert!(!s.has_clock());
    for (program, at) in [("answer today()", 8), ("let m = now()\nanswer m", 9)] {
        let d = s.check(program).expect_err("no clock");
        assert_eq!(d.kind, ErrorKind::NoClock);
        let r = s.run(program);
        let d = r.error.as_ref().expect("an error");
        assert_eq!(d.kind, ErrorKind::NoClock);
        assert_eq!(d.kind.info().phase, crate::syntax::Phase::Checking);
        assert_eq!(r.steps_used, 0);
        let name = if at == 8 { "today" } else { "now" };
        assert_eq!(
            r.to_text(program),
            format!(
                "error at line 1, column {at}\n  {name} needs a clock, and the host gives none\n  write the date or time from the question into the program"
            )
        );
    }
    // A value may still be named `today`, and the names stay the library's.
    assert_eq!(
        text(&mut s, "let today = date(2026, 1, 1)\nanswer today"),
        "answer: date(2026, 1, 1)\nevidence: computed"
    );
    let d = s
        .check("define today() gives Date = date(2026, 1, 1)\nanswer today()")
        .expect_err("taken");
    assert_eq!(d.kind, ErrorKind::NameTaken);
    assert_eq!(d.message, "today is a library function");
    let d = s
        .check("tool now() gives Moment\nanswer now()")
        .expect_err("taken");
    assert_eq!(d.kind, ErrorKind::NameTaken);
    assert_eq!(d.message, "now is a library function");
    let d = s
        .declare_tool("now() gives Moment", "", |_| Ok(Value::int(1)))
        .expect_err("taken");
    assert_eq!(d.message, "now is a library function");
}

#[test]
fn the_clock_is_not_a_tool_call() {
    let mut s = Session::new(Limits {
        tool_calls: 1,
        ..Limits::DEFAULT
    });
    let reading = ClockReading::new(BASE, 60).expect("valid");
    s.set_clock(move || reading.clone());
    s.declare_tool("price(item: Text) gives Number", "", |_| Ok(Value::int(2)))
        .expect("declared");
    let program = "answer [year(today()), year(today()), price(\"bolt\") + hour(now())]";
    let r = s.run(program);
    assert_eq!(
        r.to_text(program),
        "answer: [2026, 2026, 16]\nevidence: observed, from the clock and price (1 call)"
    );
    assert_eq!(r.tool_log.len(), 1);
    let json = r.to_json(program);
    assert!(
        json.contains(
            r#""evidence": {"kind": "observed", "text": "observed, from the clock and price (1 call)", "tools": [{"name": "price", "calls": 1}]}"#
        ),
        "{json}"
    );
    assert!(
        json.contains(
            r#""clock": {"type": "moment", "date": {"type": "date", "year": 2026, "month": 12, "day": 13}, "time": {"type": "time", "hour": 14, "minute": 30, "second": {"type": "number", "num": "0", "den": "1"}}, "offset": {"type": "offset", "minutes": 60}}, "steps_used""#
        ),
        "{json}"
    );
    let program = "answer 1";
    assert!(s.run(program).to_json(program).contains(r#""clock": null"#));
}

#[test]
fn a_clock_call_costs_as_a_library_call() {
    let mut s = Session::new(Limits::DEFAULT);
    let reading = ClockReading::new(BASE, 60).expect("valid");
    s.set_clock(move || reading.clone());
    // The statement, the call node and the library cost of 1, as for any
    // library call given and giving no list, set, map or text.
    assert_eq!(s.run("answer today()").steps_used, 3);
    assert_eq!(s.run("answer now()").steps_used, 3);
    assert_eq!(s.run("answer [today(), today()]").steps_used, 6);
}

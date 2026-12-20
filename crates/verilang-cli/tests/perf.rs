//! The performance cases (implementation-guide.md sections 8 and 9.1; the
//! design document's "Performance targets"). Ignored by default; run with
//! `cargo test --release -p verilang-cli --test perf -- --ignored --nocapture`.
//!
//! Each case runs with `steps` set to 100 000 000, prints its time, and fails
//! only when it takes more than ten times its target: the targets do not gate
//! a release, but a wild miss is worth a failure. Timing code lives here and
//! nowhere else.

use std::time::{Duration, Instant};

use verilang_core::{Limits, Session};

const LIMITS: Limits = Limits {
    steps: 100_000_000,
    ..Limits::DEFAULT
};

/// Creates a session, runs `program` once, and gives the text report.
fn run_once(program: &str) -> String {
    let mut s = Session::new(LIMITS);
    s.install_math(verilang_core::math::engine());
    s.run(program).to_text(program)
}

/// Runs `program` `times` times and gives the report and the mean time of
/// one run, a fresh session each time.
fn timed(program: &str, times: u32) -> (String, Duration) {
    let start = Instant::now();
    let mut out = String::new();
    for _ in 0..times {
        out = run_once(program);
    }
    (out, start.elapsed() / times.max(1))
}

fn report(name: &str, program: &str, times: u32, target: Duration, expected_start: &str) {
    let (out, took) = timed(program, times);
    println!("{name}: {took:?} per run (target {target:?})");
    assert!(
        out.starts_with(expected_start),
        "{name}: unexpected result:\n{out}"
    );
    assert!(
        took <= target * 10,
        "{name}: {took:?} is more than ten times the target of {target:?}"
    );
}

/// "Create a session and run a ten-line program: under 1 millisecond."
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn start_up_ten_line_program() {
    let program = "\
let price = 2.5
let quantity = 12
let subtotal = price * quantity
let discount = subtotal / 10
let total = subtotal - discount
let items = [3, 1, 4, 1, 5, 9, 2, 6]
let largest = max(items)
let distance = 120 km
let speed = distance / 1.5 h
answer (total: total, largest: largest, speed: speed)
";
    report(
        "start-up",
        program,
        1000,
        Duration::from_millis(1),
        "answer: (total: 27, largest: 9, speed: 80 km/h)",
    );
}

/// A trivial program: the floor under every other case.
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn start_up_trivial_program() {
    report(
        "trivial program",
        "answer 1",
        1000,
        Duration::from_millis(1),
        "answer: 1",
    );
}

/// "A `count` over one million cases", measured against the `find` target
/// of one second. The condition does not narrow, so every case is tried.
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn count_over_one_million_cases() {
    report(
        "count, 1 000 000 cases",
        "answer count n in 1..1000000 where n mod 7 = 3",
        1,
        Duration::from_secs(1),
        "answer: 142857",
    );
}

/// "A `find` over one million cases with simple conditions: under 1
/// second." `a * b` is not a narrowing part, so all 1 000 000 cases of the
/// two binders are tried.
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn find_over_one_million_cases() {
    report(
        "find, 1 000 000 cases",
        "answer find a in 1..1000, b in 1..1000 where a * b = 391",
        1,
        Duration::from_secs(1),
        "answer: 4 solutions",
    );
}

/// Runs a large program once, on the interpreter's thread as `veri run` does,
/// and reports it like the others: the target is generous, since these cases
/// guard against quadratic time, not a target of the documents.
fn report_large(name: &str, program: String, target: Duration, expected_start: &str) {
    let start = Instant::now();
    let out = verilang_cli::run_program(&program, None, &Default::default(), false);
    let took = start.elapsed();
    println!("{name}: {took:?} (bound {:?})", target * 10);
    assert!(
        out.stdout.starts_with(expected_start),
        "{name}: unexpected result:\n{}",
        out.stdout.get(..out.stdout.len().min(500)).unwrap_or("")
    );
    assert!(
        took <= target * 10,
        "{name}: {took:?} is more than ten times the target of {target:?}"
    );
}

/// A map written out with 100 000 number keys: the checker's test of a
/// literal key written twice is a set lookup, not a scan.
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn map_literal_with_100_000_number_keys() {
    let entries: Vec<String> = (0..100_000).map(|i| format!("{i}: {i}")).collect();
    let program = format!("let m = {{{}}}\nanswer get(m, 99999)\n", entries.join(", "));
    report_large(
        "map, 100 000 number keys",
        program,
        Duration::from_millis(300),
        "answer: 99999",
    );
}

/// The same with text keys.
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn map_literal_with_100_000_text_keys() {
    let entries: Vec<String> = (0..100_000).map(|i| format!("\"k{i}\": {i}")).collect();
    let program = format!(
        "let m = {{{}}}\nanswer get(m, \"k99999\")\n",
        entries.join(", ")
    );
    report_large(
        "map, 100 000 text keys",
        program,
        Duration::from_millis(300),
        "answer: 99999",
    );
}

/// 100 000 `let` statements: a name is found by an index, not a scan of
/// every name in scope.
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn one_hundred_thousand_lets() {
    let mut program = String::new();
    for i in 0..100_000 {
        program.push_str(&format!("let v{i} = {i}\n"));
    }
    program.push_str("answer v99999 + v0\n");
    report_large(
        "100 000 lets",
        program,
        Duration::from_millis(300),
        "answer: 99999",
    );
}

/// A record written out with 50 000 fields: the test of a field name written
/// twice is a set lookup.
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn record_literal_with_50_000_fields() {
    let fields: Vec<String> = (0..50_000).map(|i| format!("f{i}: {i}")).collect();
    let program = format!("let r = ({})\nanswer r.f49999\n", fields.join(", "));
    report_large(
        "record, 50 000 fields",
        program,
        Duration::from_millis(300),
        "answer: 49999",
    );
}

/// `veri format` on a list of 500 000 items (about 1 MB of text).
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn format_a_list_of_500_000_items() {
    let items: Vec<String> = (0..500_000).map(|i| i.to_string()).collect();
    let text = format!("answer [{}]\n", items.join(", "));
    let start = Instant::now();
    let out = verilang_cli::format_text(&text).expect("formats");
    let took = start.elapsed();
    let target = Duration::from_millis(500);
    println!("format, 500 000 items: {took:?} (bound {:?})", target * 10);
    assert!(
        out.starts_with("answer [\n  0,\n  1,\n"),
        "{}",
        out.get(..100).unwrap_or("")
    );
    assert!(took <= target * 10, "format: {took:?}");
}

/// A type with 50 000 named values: the test of a value written twice is a
/// set lookup.
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn type_with_50_000_values() {
    let values: Vec<String> = (0..50_000).map(|i| format!("v{i}")).collect();
    let program = format!("type Big is {}\nanswer v49999\n", values.join(" or "));
    report_large(
        "type, 50 000 values",
        program,
        Duration::from_millis(300),
        "answer: v49999",
    );
}

/// 20 000 `unit` statements: declaring one does not count the lines before
/// it (the line of an earlier spelling is counted only for an error).
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn twenty_thousand_units() {
    let mut program = String::new();
    for i in 0..20_000 {
        program.push_str(&format!("unit thing{i} or things{i}\n"));
    }
    program.push_str("answer 3 things19999\n");
    report_large(
        "20 000 units",
        program,
        Duration::from_millis(300),
        "answer: 3 things19999",
    );
}

/// 100 000 `check` lines in the JSON form, each with its line number.
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn json_with_100_000_checks() {
    let mut program = String::new();
    for i in 0..100_000 {
        program.push_str(&format!("check {i} = {i}\n"));
    }
    let start = Instant::now();
    let out = verilang_cli::run_program(&program, None, &Default::default(), true);
    let took = start.elapsed();
    let target = Duration::from_millis(500);
    println!("JSON, 100 000 checks: {took:?} (bound {:?})", target * 10);
    assert!(
        out.stdout.contains("\"line\": 100000}"),
        "{}",
        out.stdout.get(..200).unwrap_or("")
    );
    assert!(took <= target * 10, "JSON: {took:?}");
}

/// A library call that only looks at a long list (`length`) costs no walk of
/// the list: 100 000 such calls on 100 000 items are not 10^10 item visits.
#[test]
#[ignore = "performance case; run with cargo test --release -- --ignored"]
fn library_calls_on_a_long_list() {
    report_large(
        "100 000 calls of length on 100 000 items",
        "let xs = [i mod 7 for i in 1..100000]\nanswer sum([length(xs) for i in 1..100000])\n"
            .to_string(),
        Duration::from_millis(300),
        "answer: 10000000000",
    );
}

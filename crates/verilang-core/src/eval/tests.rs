//! Tests of the evaluator: the pipeline from text to result, step counts,
//! remembered results, depth, tools, and random programs.

use super::*;
use crate::budget::Limits;
use crate::check::{Scope, check};
use crate::host::{Host, ToolDecl, ToolError};
use crate::library::UnitRegistry;
use crate::syntax::{parse, parse_tool_signature};
use crate::value::{find_layout, search_layout};

// -- The pipeline -------------------------------------------------------------

/// A tool for a test: its signature and a function of the arguments' full
/// printed forms, joined by `, `, giving a value or a failure.
pub(super) struct TestTool {
    pub(super) signature: &'static str,
    pub(super) answer: fn(&str) -> Result<Value, String>,
}

/// Parses, checks and runs `src` with the limits, the tools and options.
pub(super) fn run_full(
    src: &str,
    limits: Limits,
    tools: &[TestTool],
    options: RunOptions,
) -> Result<(RunResult, RunStats), Diagnostic> {
    let units = UnitRegistry::new();
    let mut host = Host::new();
    for t in tools {
        let sig = parse_tool_signature(t.signature, &units.unit_names())?;
        let decl = ToolDecl::new(sig, "a test tool", &units)?;
        let answer = t.answer;
        let types = crate::types::Types::new();
        host.add_tool(
            decl,
            Box::new(move |args: &[Value]| {
                let key: Vec<String> = args.iter().map(|a| a.full_text(&types)).collect();
                answer(&key.join(", ")).map_err(ToolError::new)
            }),
        );
    }
    let program = parse(src, &units.unit_names())?;
    let mut scope = Scope::new(limits);
    scope.tools = host.decls();
    let checked = check(&program, src, &scope)?;
    Ok(run_with(&checked, &mut host, limits, options))
}

/// The result as the text form prints it: check lines, the answer, the
/// evidence; or the error alone. Prove lines are left to `report`.
pub(super) fn render(src: &str, r: &RunResult) -> String {
    if let Some(d) = &r.error {
        return d.render(src);
    }
    let mut lines = Vec::new();
    for c in &r.checks {
        let line = match &c.detail {
            Some(d) => format!("check {}: {:<8}{d}", c.n, c.result.as_str()),
            None => format!("check {}: {}", c.n, c.result.as_str()),
        };
        lines.push(line);
    }
    let types = &r.types;
    match (r.layout, &r.answer) {
        (Layout::Unknown, _) => lines.push("answer: unknown".to_string()),
        (Layout::Find, Some(Value::List(items))) => {
            lines.push(format!("answer: {}", find_layout(items, types, true)));
        }
        (Layout::Search, Some(Value::List(items))) => {
            lines.push(format!("answer: {}", search_layout(items, types, true)));
        }
        (_, Some(v)) => lines.push(format!("answer: {}", v.answer_text(types))),
        (_, None) => {}
    }
    lines.push(format!("evidence: {}", r.evidence.line()));
    lines.join("\n")
}

/// Runs `src` with the default limits and no tools, rendered.
pub(super) fn out(src: &str) -> String {
    out_with(src, Limits::DEFAULT, &[])
}

/// Runs `src` with these limits and tools, rendered; a reading or checking
/// error is rendered too.
pub(super) fn out_with(src: &str, limits: Limits, tools: &[TestTool]) -> String {
    match run_full(src, limits, tools, RunOptions::default()) {
        Ok((r, _)) => render(src, &r),
        Err(d) => d.render(src),
    }
}

/// The result of `src` with the default limits.
pub(super) fn result(src: &str) -> RunResult {
    match run_full(src, Limits::DEFAULT, &[], RunOptions::default()) {
        Ok((r, _)) => r,
        Err(d) => panic!("{src}: {}", d.render(src)),
    }
}

fn steps(src: &str) -> u64 {
    let r = result(src);
    assert!(r.error.is_none(), "{}", render(src, &r));
    r.steps_used
}

fn limits_steps(n: u64) -> Limits {
    Limits {
        steps: n,
        ..Limits::DEFAULT
    }
}

#[track_caller]
fn same(src: &str, expected: &str) {
    let got = out(src);
    assert_eq!(got, expected, "\nprogram:\n{src}");
}

// -- Forms ----------------------------------------------------------------------

#[test]
fn literals_and_arithmetic() {
    same("answer 2 + 3 * 4 - 6 / 2", "answer: 11\nevidence: computed");
    same("answer 7 / 3", "answer: 7/3\nevidence: computed");
    same("answer -7 div 2", "answer: -4\nevidence: computed");
    same("answer 7.5 mod 2", "answer: 1.5\nevidence: computed");
    same("answer 2^-3", "answer: 0.125\nevidence: computed");
    same("answer (-8)^(1 / 3)", "answer: -2\nevidence: computed");
    same("answer -2^2", "answer: -4\nevidence: computed");
    same("answer 0^0", "answer: 1\nevidence: computed");
    same("answer 15%", "answer: 0.15\nevidence: computed");
}

#[test]
fn text_bool_and_named_values() {
    same("answer \"a\\tb\"", "answer: \"a\\tb\"\nevidence: computed");
    same(
        "answer true and not false",
        "answer: true\nevidence: computed",
    );
    same(
        "type Pet is cat or dog\nanswer [dog, cat]",
        "answer: [dog, cat]\nevidence: computed",
    );
    same("answer monday", "answer: monday\nevidence: computed");
}

#[test]
fn logic_stops_as_soon_as_the_result_is_known() {
    // The right side would divide by zero.
    same(
        "answer false and 1 / 0 = 1",
        "answer: false\nevidence: computed",
    );
    same(
        "answer true or 1 / 0 = 1",
        "answer: true\nevidence: computed",
    );
    same(
        "answer false implies 1 / 0 = 1",
        "answer: true\nevidence: computed",
    );
    same("answer 3 < 2 < 1 / 0", "answer: false\nevidence: computed");
    same(
        "answer if 1 < 2 then 5 else 1 / 0",
        "answer: 5\nevidence: computed",
    );
    same(
        "answer false implies false implies false",
        "answer: true\nevidence: computed",
    );
}

#[test]
fn collections() {
    same(
        "answer {2: \"b\", 1: \"a\"}",
        "answer: {1: \"a\", 2: \"b\"}\nevidence: computed",
    );
    same(
        "answer (b: 1, a: 2)",
        "answer: (b: 1, a: 2)\nevidence: computed",
    );
    same(
        "let s = (a: 3, b: (c: 4))\nanswer s.a * s.b.c",
        "answer: 12\nevidence: computed",
    );
    same("answer 1..10", "answer: 1..10\nevidence: computed");
    same("answer 10..1", "answer: 10..1\nevidence: computed");
    same(
        "let a = 3\nanswer a..(a + 2)",
        "answer: 3..5\nevidence: computed",
    );
}

#[test]
fn a_map_with_the_same_key_twice_at_run_time() {
    let src = "let k = \"a\"\nanswer {k: 1, \"a\": 2}";
    assert_eq!(
        out(src),
        "error at line 2, column 15\n  a map needs different keys, found \"a\" twice"
    );
}

#[test]
fn a_range_end_that_is_not_whole() {
    let src = "let x = 3 / 2\nanswer 1..x";
    assert_eq!(
        out(src),
        "error at line 2, column 9\n  a range needs a whole number, found 1.5"
    );
}

#[test]
fn contains_on_every_collection() {
    same(
        "check [2, 3, 5, 7] contains 5\ncheck set([1, 2]) contains 3\ncheck {\"bolt\": 4} contains \"bolt\"\ncheck 1..10 contains 2.5\ncheck \"strawberry\" contains \"raw\"",
        "check 1: true    [2, 3, 5, 7] contains 5\ncheck 2: false   set([1, 2]) contains 3\ncheck 3: true    {\"bolt\": 4} contains \"bolt\"\ncheck 4: false   1..10 contains 2.5\ncheck 5: true    \"strawberry\" contains \"raw\"\nevidence: computed",
    );
}

#[test]
fn text_contains_matches_whole_characters() {
    // The operator goes through `library::contains_piece`: "e" followed by
    // a combining acute accent is one character, which "e" is not part of.
    same(
        "check \"caf\u{65}\u{301}\" contains \"e\"\ncheck \"caf\u{65}\u{301}\" contains \"\u{65}\u{301}\"\ncheck \"caf\u{65}\u{301}x\" contains \"caf\"\ncheck \"abc\" contains \"\"",
        "check 1: false   \"caf\u{65}\u{301}\" contains \"e\"\ncheck 2: true    \"caf\u{65}\u{301}\" contains \"\u{65}\u{301}\"\ncheck 3: true    \"caf\u{65}\u{301}x\" contains \"caf\"\ncheck 4: true    \"abc\" contains \"\"\nevidence: computed",
    );
}

#[test]
fn list_building_and_repeat() {
    same(
        "answer [n * n for n in 1..10 where n mod 2 = 0]",
        "answer: [4, 16, 36, 64, 100]\nevidence: computed",
    );
    same(
        "answer [[x, y] for x in 1..2, y in x..2]",
        "answer: [[1, 1], [1, 2], [2, 2]]\nevidence: computed",
    );
    same(
        "answer [c for c in \"ab\"]",
        "answer: [\"a\", \"b\"]\nevidence: computed",
    );
    same(
        "answer [[a, b] for a, b in [1, 2]]",
        "answer: [[1, 1], [1, 2], [2, 1], [2, 2]]\nevidence: computed",
    );
    same(
        "answer repeat s from 5 for round in 1..10: 2 * s - 3",
        "answer: 2051\nevidence: computed",
    );
    same(
        "answer repeat s from 7 for i in 1..0: s + 1",
        "answer: 7\nevidence: computed",
    );
    same(
        "answer repeat s from 10 until s > 5: s + 1",
        "answer: 10\nevidence: computed",
    );
    same(
        "answer repeat s from 1 until s > 100: 2 * s",
        "answer: 128\nevidence: computed",
    );
    same(
        "answer repeat s from (a: 0, b: 1) for i in 1..10: (a: s.b, b: s.a + s.b)",
        "answer: (a: 55, b: 89)\nevidence: computed",
    );
}

#[test]
fn quantities_and_dates() {
    same(
        "let distance = 120 km\nlet time = 1.5 h\nanswer distance / time",
        "answer: 80 km/h\nevidence: computed",
    );
    same("answer 3 km + 200 m", "answer: 3.2 km\nevidence: computed");
    same("answer 10 km / 500 m", "answer: 20\nevidence: computed");
    same(
        "answer 26.2 miles in km",
        "answer: 42.1648128 km\nevidence: computed",
    );
    same(
        "answer 20 degC in degF",
        "answer: 68 degF\nevidence: computed",
    );
    same(
        "answer 20 degC + 5 delta_degC",
        "answer: 25 degC\nevidence: computed",
    );
    same(
        "unit apple or apples\nunit dozen = 12 apples\nanswer 3 dozen + 5 apples in apples",
        "answer: 41 apples\nevidence: computed",
    );
    same(
        "check 1 km = 1000 m",
        "check 1: true    1 km = 1000 m\nevidence: computed",
    );
    same("answer 2 * 3 m", "answer: 6 m\nevidence: computed");
    same("answer 6 / 3 s", "answer: 2 s^-1\nevidence: computed");
    same("answer (2 m)^2", "answer: 4 m^2\nevidence: computed");
    same("answer 7 m div 2 m", "answer: 3\nevidence: computed");
    same("answer 7 m mod 2 m", "answer: 1 m\nevidence: computed");
    same("answer -(3 km)", "answer: -3 km\nevidence: computed");
    // A temperature times a number: only in `K`, in either order, and the
    // error names the operands as written.
    same("answer 2 * 300 K", "answer: 600 K\nevidence: computed");
    same("answer 300 K * 2", "answer: 600 K\nevidence: computed");
    same(
        "answer 2 * 20 degC",
        "error at line 1, column 10\n  cannot combine Number and Temperature\n  use delta_degC for a change in temperature",
    );
    same(
        "answer 20 degC * 2",
        "error at line 1, column 16\n  cannot combine Temperature and Number\n  use delta_degC for a change in temperature",
    );
}

#[test]
fn a_quantity_power_with_an_exponent_known_only_when_run() {
    let src = "let n = 2\nanswer (3 m)^n";
    assert_eq!(out(src), "answer: 9 m^2\nevidence: computed");
}

#[test]
fn records_of_steps() {
    // The evaluator stops at the first error and keeps the checks before it.
    let src = "check 1 < 2\nanswer 1 / 0";
    let r = result(src);
    assert_eq!(r.checks.len(), 1);
    assert!(r.answer.is_none());
    assert_eq!(
        r.error.as_ref().map(|d| d.kind),
        Some(ErrorKind::DivisionByZero)
    );
}

#[test]
fn check_records_hold_the_detail() {
    let r = result("check 1 < 5 < 3 < 10\ncheck not 1 > 2\nanswer 0");
    assert_eq!(r.checks[0].detail.as_deref(), Some("1 < 5 < 3"));
    assert_eq!(r.checks[0].result, Truth::False);
    assert_eq!(r.checks[1].detail, None);
    assert_eq!(r.checks[1].n, 2);
    assert_eq!(r.checks[1].span.start, 21);
}

#[test]
fn cut_sides_that_print_the_same_show_where_they_differ() {
    let src = "let xs = [i for i in 1..300]\n\
               let ys = [if i = 250 then 8 else i for i in 1..300]\n\
               check xs = ys\ncheck xs = xs\ncheck [xs] = [ys]\n\
               check {1: xs} = {2: ys}\ncheck {1: xs} = {1: ys}\n\
               check [1, 2] = [1, 3]\ncheck xs contains 400\nanswer 0";
    let r = result(src);
    let detail = |i: usize| r.checks[i].detail.as_deref().unwrap_or("");
    let note = "; first difference at position 250: 250 and 8";
    assert!(
        detail(0).ends_with(&format!("... 200 more]{note}")),
        "{}",
        detail(0)
    );
    assert!(detail(1).ends_with("... 200 more]"), "{}", detail(1));
    assert!(detail(2).ends_with("; first difference at position 1, 250: 250 and 8"));
    assert!(!detail(3).contains("first difference"), "{}", detail(3));
    assert!(detail(4).ends_with("; first difference at position 1, 250: 250 and 8"));
    assert_eq!(detail(5), "[1, 2] = [1, 3]");
    assert_eq!(r.checks[5].full_detail, None);
    // The JSON form carries every item and no note.
    let full = r.checks[0].full_detail.as_deref().unwrap_or("");
    assert!(!full.contains("more") && !full.contains("first difference"));
    assert!(full.contains(", 249, 250, 251,") && full.contains(", 249, 8, 251,"));
    let json = r.to_json(src);
    assert!(json.contains(full) && !json.contains("first difference"));
    let contains = r.checks[6].full_detail.as_deref().unwrap_or("");
    assert!(contains.ends_with(", 299, 300] contains 400"), "{contains}");
}

// -- Definitions ------------------------------------------------------------------

#[test]
fn definitions_both_body_forms() {
    same(
        "define sq(x: Number) gives Number = x * x\nanswer sq(3) + sq(4)",
        "answer: 25\nevidence: computed",
    );
    same(
        "define f(n: Int) gives Text\n  when n is -1: \"minus one\"\n  when n is 0: \"zero\"\n  otherwise: \"other\"\nanswer [f(-1), f(0), f(5)]",
        "answer: [\"minus one\", \"zero\", \"other\"]\nevidence: computed",
    );
    same(
        "type Pet is cat or dog\ndefine says(p: Pet) gives Text\n  when p is cat: \"meow\"\n  when p is dog: \"woof\"\nanswer says(dog)",
        "answer: \"woof\"\nevidence: computed",
    );
    same(
        "define even(n: Nat) gives Bool\n  when n is 0: true\n  otherwise: odd(n - 1)\ndefine odd(n: Nat) gives Bool\n  when n is 0: false\n  otherwise: even(n - 1)\nanswer even(10)",
        "answer: true\nevidence: computed",
    );
}

#[test]
fn no_when_clause_matches() {
    let src = "define f(n: Int) gives Int\n  when n is 0: 1\nanswer f(3)";
    assert_eq!(
        out(src),
        "error at line 3, column 8\n  no when clause matches f(3)\n  add an otherwise clause"
    );
}

#[test]
fn argument_and_result_checks() {
    assert_eq!(
        out("define f(n: Nat) gives Nat = n\nlet x = 3 / 2\nanswer f(x)"),
        "error at line 3, column 8\n  f needs a whole number, found 1.5"
    );
    assert_eq!(
        out("define f(n: Nat) gives Nat = n\nlet x = 0 - 1\nanswer f(x)"),
        "error at line 3, column 8\n  f needs a whole number of at least 0, found -1"
    );
    assert_eq!(
        out("define f(n: Number) gives Int = n / 2\nanswer f(3)"),
        "error at line 1, column 33\n  f needs a whole number, found 1.5"
    );
    assert_eq!(
        out("define f(n: Number) gives Nat = n - 5\nanswer f(3)"),
        "error at line 1, column 33\n  f needs a whole number of at least 0, found -2"
    );
}

#[test]
fn ways_runs_51_bodies() {
    let src = "define ways(n: Nat) gives Nat\n  when n is 0: 1\n  when n is 1: 1\n  otherwise: ways(n - 1) + ways(n - 2)\n\nanswer ways(50)";
    let (r, stats) = run_full(src, Limits::DEFAULT, &[], RunOptions::default()).expect("runs");
    assert_eq!(render(src, &r), "answer: 20365011074\nevidence: computed");
    assert_eq!(stats.bodies, 51);
}

#[test]
fn remembered_results_count_one_step_and_keep_form_ids() {
    // Without remembering, fib(20) runs 21891 bodies; with it, 21.
    let src = "define fib(n: Nat) gives Nat\n  when n is 0: 0\n  when n is 1: 1\n  otherwise: fib(n - 1) + fib(n - 2)\nanswer fib(20)";
    let (on, s_on) = run_full(src, Limits::DEFAULT, &[], RunOptions::default()).expect("runs");
    let (off, s_off) = run_full(
        src,
        Limits::DEFAULT,
        &[],
        RunOptions {
            remember: false,
            ..RunOptions::default()
        },
    )
    .expect("runs");
    assert_eq!(render(src, &on), render(src, &off));
    assert_eq!(s_on.bodies, 21);
    assert_eq!(s_off.bodies, 21891);
}

#[test]
fn remembering_is_by_printed_form() {
    // `1 km` and `1000 m` print differently: two entries, two bodies.
    let src = "define label(d: Length) gives Text = \"x\"\nanswer [label(1 km), label(1000 m), label(1 km)]";
    let (_, stats) = run_full(src, Limits::DEFAULT, &[], RunOptions::default()).expect("runs");
    assert_eq!(stats.bodies, 2);
}

// -- Depth ------------------------------------------------------------------------

#[test]
fn depth_500_fits_a_1_mb_stack() {
    let handle = std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(|| {
            let down = "define down(n: Int) gives Int = if n = 0 then 0 else 1 + down(n - 1)\n\nanswer down(499)";
            let count = "define upto(n: Nat) gives Nat\n  when n is 0: 0\n  otherwise: upto(n - 1) + 1\n\nanswer upto(499)";
            let ways = "define ways(n: Nat) gives Nat\n  when n is 0: 1\n  when n is 1: 1\n  otherwise: ways(n - 1) + ways(n - 2)\n\nanswer ways(499) > 0";
            [out(down), out(count), out(ways)]
        })
        .expect("a thread");
    let got = handle.join().expect("no overflow");
    assert_eq!(got[0], "answer: 499\nevidence: computed");
    assert_eq!(got[1], "answer: 499\nevidence: computed");
    assert_eq!(got[2], "answer: true\nevidence: computed");
}

/// Guide 3.2: the evaluator fits a 1 MB stack (the Windows main thread)
/// with the default limits, also through the code paths of algebra:
/// expressions nested to the parser's limit of 200 levels and formulas
/// built that deep (calls 500 deep are `depth_500_fits_a_1_mb_stack`).
/// Each template is run at the deepest nesting the parser accepts, found on
/// the same thread.
#[test]
fn nesting_at_the_limits_fits_a_1_mb_stack() {
    type Template = fn(usize) -> String;
    let templates: Vec<(&str, Template)> = vec![
        ("sums", |n| {
            format!("answer {}1{}", "(1 + ".repeat(n), ")".repeat(n))
        }),
        ("lists", |n| {
            format!("answer {}1{}", "[".repeat(n), "]".repeat(n))
        }),
        ("ifs", |n| {
            format!(
                "answer {}1{}",
                "if true then ".repeat(n),
                " else 2".repeat(n)
            )
        }),
        ("negations", |n| {
            format!("answer {}1{}", "-(".repeat(n), ")".repeat(n))
        }),
        ("formula calls", |n| {
            format!("symbol x\nanswer {}x{}", "sin(".repeat(n), ")".repeat(n))
        }),
        ("formula sums", |n| {
            format!("symbol x\nanswer {}x{}", "(x + ".repeat(n), ")".repeat(n))
        }),
        ("formula expanded", |n| {
            format!(
                "symbol x\nanswer expand({}x{})",
                "(1 + ".repeat(n),
                ")".repeat(n)
            )
        }),
        ("formula given a value", |n| {
            format!(
                "symbol x\nanswer ({}x{}) with x = 2",
                "(x * ".repeat(n),
                ")".repeat(n)
            )
        }),
    ];
    let handle = std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            let mut report = Vec::new();
            for (name, template) in &templates {
                let mut n = 200;
                let out = loop {
                    let src = template(n);
                    let o = out(&src);
                    if !o.contains("nested deeper than 200") || n == 0 {
                        break o;
                    }
                    n -= 1;
                };
                report.push((name.to_string(), n, out));
            }
            report
        })
        .expect("a thread");
    let report = handle.join().expect("no stack overflow");
    for (name, n, out) in report {
        assert!(n > 50, "{name}: only {n} levels parse");
        assert!(
            out.starts_with("answer: ")
                || out.contains("step budget")
                || out.contains("calls nested"),
            "{name} at {n} levels:\n{out}"
        );
    }
}

// -- Running errors -----------------------------------------------------------------

#[test]
fn running_errors() {
    let cases: &[(&str, &str)] = &[
        (
            "answer 1 / 0",
            "error at line 1, column 10\n  division by zero",
        ),
        (
            "answer 7 mod 0",
            "error at line 1, column 10\n  division by zero",
        ),
        (
            "answer 0^-1",
            "error at line 1, column 9\n  division by zero",
        ),
        (
            "answer 2^(1 / 5)",
            "error at line 1, column 9\n  2^(1 / 5) has no exact value\n  use: estimate 2^(1 / 5)",
        ),
        (
            "answer 2^2^40",
            "error at line 1, column 9\n  result would have more than 100000 digits",
        ),
        (
            "let x = 0\nanswer 3 km / x",
            "error at line 2, column 13\n  division by zero",
        ),
        (
            "let d = date(2026, 1, 31)\nanswer d + 1.5 days",
            "error at line 2, column 10\n  date arithmetic needs a whole number of days, found 1.5 days",
        ),
    ];
    for (src, expected) in cases {
        let got = out(src);
        if src.contains("date(") && got.contains("not built") {
            continue; // `date` is another agent's; the operator is tested when it exists.
        }
        assert_eq!(&got, expected, "\nprogram:\n{src}");
    }
}

#[test]
fn number_too_large_after_the_result() {
    let limits = Limits {
        number_digits: 10,
        ..Limits::DEFAULT
    };
    assert_eq!(
        out_with("answer 10^10", limits, &[]),
        "error at line 1, column 10\n  result would have more than 10 digits"
    );
    assert_eq!(
        out_with("let a = 99999\nanswer a * a * a", limits, &[]),
        "error at line 2, column 14\n  result would have more than 10 digits"
    );
}

#[test]
fn out_of_steps_names_the_innermost_form() {
    assert_eq!(
        out_with(
            "define up(n: Int) gives Int = up(n + 1)\n\nanswer up(0)",
            limits_steps(100),
            &[]
        ),
        "error\n  step budget used up after 100 steps"
    );
    assert_eq!(
        out_with(
            "answer repeat s from 0 until s < 0: s + 1",
            limits_steps(95),
            &[]
        ),
        "error\n  step budget used up after 95 steps in repeat, round 13"
    );
    assert_eq!(
        out_with(
            "answer repeat s from 0 for i in 1..100: s + i",
            limits_steps(20),
            &[]
        ),
        // 5 before the rounds; each round 1 + `s + i` 3: rounds 1 to 3
        // end at 17, round 4 runs out at 21.
        "error\n  step budget used up after 20 steps in repeat, round 4"
    );
}

#[test]
fn out_of_memory() {
    let limits = Limits {
        memory_bytes: 1024 * 1024,
        ..Limits::DEFAULT
    };
    assert_eq!(
        out_with("let xs = [n for n in 1..100000]\nanswer xs", limits, &[]),
        "error\n  memory budget of 1048576 bytes used up"
    );
}

// -- Step counts ------------------------------------------------------------------

#[test]
fn step_counts_by_hand() {
    // answer 1, literal 1.
    assert_eq!(steps("answer 5"), 2);
    // answer 1, `+` 1, two literals 2.
    assert_eq!(steps("answer 2 + 3"), 4);
    // let 1 + literal 1; answer 1 + `*` 1 + name 1 + literal 1.
    assert_eq!(steps("let a = 2\nanswer a * 3"), 6);
    // check 1, chain 1, three operands 3.
    assert_eq!(steps("check 1 < 2 < 3"), 5);
    // A chain stops: check 1, chain 1, operands 3 and 2 only.
    assert_eq!(steps("check 3 < 2 < 1"), 4);
    // `and` stops: answer 1, and 1, false 1.
    assert_eq!(steps("answer false and true"), 3);
    // if: answer 1, if 1, condition true 1, branch 1.
    assert_eq!(steps("answer if true then 1 else 2"), 4);
    // A list: answer 1, list 1, three items 3.
    assert_eq!(steps("answer [1, 2, 3]"), 5);
    // A range: answer 1, range 1, ends 2.
    assert_eq!(steps("answer 1..10"), 4);
    // contains on a range: check 1, contains 1, range 3, item 1, cost 1.
    assert_eq!(steps("check 1..10 contains 3"), 7);
    // contains on a list of 3: check 1, contains 1, list 4, item 1, cost
    // 1 + 3 items.
    assert_eq!(steps("check [1, 2, 3] contains 3"), 11);
    // A define statement is 1; the call: answer 1, call 1, argument 1, body
    // `x * x`: 3. Total 7.
    assert_eq!(
        steps("define sq(x: Number) gives Number = x * x\nanswer sq(3)"),
        7
    );
    // List building over 1..3: answer 1, build 1, range 3, 3 cases each 1 +
    // item `n` 1. Total 11.
    assert_eq!(steps("answer [n for n in 1..3]"), 11);
    // repeat for over 1..2: answer 1, repeat 1, start 1, range 3, 2 rounds
    // each 1 + `s + i` 3. Total 14.
    assert_eq!(steps("answer repeat s from 0 for i in 1..2: s + i"), 14);
    // repeat until: answer 1, repeat 1, start 1; round 0: 1 + `s > 1` 3;
    // step `s + 1` 3; round 1: 1 + 3. Total 14.
    assert_eq!(steps("answer repeat s from 0 until s > 0: s + 1"), 14);
    // A remembered call costs its call node and arguments only: define 1;
    // answer 1, `+` 1; first call 1 + argument 1 + body `x` 1; second call
    // 1 + argument 1. Total 8.
    assert_eq!(
        steps("define f(x: Number) gives Number = x\nanswer f(1) + f(1)"),
        8
    );
    // A field: answer 1, field 1, record 1, its field 1.
    assert_eq!(steps("answer (a: 1).a"), 4);
}

#[test]
fn step_counts_of_large_numbers() {
    // 2^200 has 4 limbs, 2^64 two. `2^200 + 2^64`: the power 2^200 costs
    // ceil(4 * 4 / 64) = 1 beyond its node, 2^64 costs ceil(2 * 2 / 64) = 1,
    // the addition 4 (whole, 4 limbs). Nodes: answer, +, two powers, four
    // literals: 8. Total 8 + 1 + 1 + 4 = 14.
    assert_eq!(steps("answer 2^200 + 2^64"), 14);
    // A fraction: 1 / 3 fits one limb, no cost beyond its nodes.
    assert_eq!(steps("answer 1 / 3"), 4);
}

// -- Tools ----------------------------------------------------------------------------

fn price(key: &str) -> Result<Value, String> {
    match key {
        "\"bolt\"" => Ok(Value::Number(
            Rat::new(Int::from_i64(5), Int::from_i64(2)).expect("2.5"),
        )),
        "\"nut\"" => Ok(Value::Number(
            Rat::new(Int::from_i64(1), Int::from_i64(4)).expect("0.25"),
        )),
        "\"washer\"" => Ok(Value::Number(
            Rat::new(Int::from_i64(1), Int::from_i64(2)).expect("0.5"),
        )),
        other => Err(format!("no result given for {other}")),
    }
}

fn stock(key: &str) -> Result<Value, String> {
    match key {
        "\"bolt\"" => Ok(Value::int(100)),
        "\"nut\"" => Ok(Value::int(450)),
        "\"washer\"" => Ok(Value::int(100)),
        other => Err(format!("no result given for {other}")),
    }
}

const PRICE: TestTool = TestTool {
    signature: "price(item: Text) gives Number",
    answer: price,
};
const STOCK: TestTool = TestTool {
    signature: "stock(item: Text) gives Number",
    answer: stock,
};

#[test]
fn a_chain_of_tool_calls() {
    let src = "let items = [\"bolt\", \"nut\", \"washer\"]\nlet value = [price(i) * stock(i) for i in items]\nanswer value";
    let got = out_with(src, Limits::DEFAULT, &[PRICE, STOCK]);
    assert_eq!(
        got,
        "answer: [250, 112.5, 50]\nevidence: observed, from price (3 calls) and stock (3 calls)"
    );
    let r = run_full(src, Limits::DEFAULT, &[PRICE, STOCK], RunOptions::default())
        .expect("runs")
        .0;
    assert_eq!(r.tool_log.len(), 6);
    assert_eq!(r.tool_log[1].tool, "stock");
    assert_eq!(r.tool_log[1].n, 2);
    assert_eq!(r.tool_log[1].arguments, vec![Value::text("bolt")]);
}

#[test]
fn tools_in_checks_are_listed_but_do_not_change_the_answer() {
    let src = "check price(\"bolt\") = 2.5\nanswer 2";
    assert_eq!(
        out_with(src, Limits::DEFAULT, &[PRICE]),
        "check 1: true    2.5 = 2.5\nanswer: 2\nevidence: computed, from price (1 call)"
    );
    let src = "check price(\"bolt\") = 2.5";
    assert_eq!(
        out_with(src, Limits::DEFAULT, &[PRICE]),
        "check 1: true    2.5 = 2.5\nevidence: observed, from price (1 call)"
    );
}

#[test]
fn a_definition_that_reaches_a_tool_is_called_every_time() {
    let src = "define cost(item: Text) gives Number = 2 * price(item)\ndefine twice(item: Text) gives Number = cost(item)\n\nanswer twice(\"bolt\") + twice(\"bolt\")";
    let (r, stats) = run_full(src, Limits::DEFAULT, &[PRICE], RunOptions::default()).expect("runs");
    assert_eq!(
        render(src, &r),
        "answer: 10\nevidence: observed, from price (2 calls)"
    );
    assert_eq!(stats.bodies, 4);
}

#[test]
fn tool_errors() {
    assert_eq!(
        out_with("answer price(\"screw\")", Limits::DEFAULT, &[PRICE]),
        "error at line 1, column 8\n  tool price failed: no result given for \"screw\""
    );
    let wrong = TestTool {
        signature: "price(item: Text) gives Number",
        answer: |_| Ok(Value::text("cheap")),
    };
    assert_eq!(
        out_with("answer price(\"bolt\")", Limits::DEFAULT, &[wrong]),
        "error at line 1, column 8\n  tool price returned \"cheap\", expected Number"
    );
    let control = TestTool {
        signature: "name(item: Text) gives Text",
        answer: |_| Ok(Value::text("a\u{7}b")),
    };
    assert_eq!(
        out_with("answer name(\"bolt\")", Limits::DEFAULT, &[control]),
        "error at line 1, column 8\n  tool name returned text with a control character"
    );
    let fine = TestTool {
        signature: "name(item: Text) gives Text",
        answer: |_| Ok(Value::text("a\nb\tc")),
    };
    assert_eq!(
        out_with("answer name(\"bolt\")", Limits::DEFAULT, &[fine]),
        "answer: \"a\\nb\\tc\"\nevidence: observed, from name (1 call)"
    );
    let half = TestTool {
        signature: "n(item: Text) gives Nat",
        answer: |_| {
            Ok(Value::Number(
                Rat::new(Int::from_i64(1), Int::from_i64(2)).expect("half"),
            ))
        },
    };
    assert_eq!(
        out_with("answer n(\"x\")", Limits::DEFAULT, &[half]),
        "error at line 1, column 8\n  tool n returned 0.5, expected Nat"
    );
    let limits = Limits {
        tool_calls: 2,
        ..Limits::DEFAULT
    };
    assert_eq!(
        out_with(
            "answer [price(i) for i in [\"bolt\", \"nut\", \"washer\"]]",
            limits,
            &[PRICE]
        ),
        "error\n  tool call budget of 2 used up"
    );
}

#[test]
fn a_tool_argument_is_checked_before_the_call() {
    let half = TestTool {
        signature: "pick(n: Nat) gives Number",
        answer: |_| Ok(Value::int(1)),
    };
    assert_eq!(
        out_with("let x = 0 - 2\nanswer pick(x)", Limits::DEFAULT, &[half]),
        "error at line 2, column 8\n  pick needs a whole number of at least 0, found -2"
    );
    let r = run_full(
        "let x = 0 - 2\nanswer pick(x)",
        Limits::DEFAULT,
        &[TestTool {
            signature: "pick(n: Nat) gives Number",
            answer: |_| Ok(Value::int(1)),
        }],
        RunOptions::default(),
    )
    .expect("runs")
    .0;
    assert!(r.tool_log.is_empty());
}

// -- Remembering on and off on generated programs (guide section 9.2) ---------------

#[test]
fn remembering_never_changes_an_answer() {
    crate::testkit::property("remember on and off", 0x5EED_0001, 120, |rng| {
        let a = rng.range_i64(-3, 3);
        let b = rng.range_i64(-3, 3);
        let c = rng.range_i64(0, 3);
        let n = rng.range_i64(0, 12);
        let ops = ["+", "-", "*"];
        let op1 = rng.pick(&ops);
        let op2 = rng.pick(&ops);
        let src = format!(
            "define g(n: Int) gives Int\n  when n is 0: {c}\n  when n is 1: {a}\n  otherwise: g(n - 1) {op1} {b} {op2} g(n - 2)\n\nanswer [g(k) for k in 0..{n}]"
        );
        let on = run_full(&src, Limits::DEFAULT, &[], RunOptions::default())
            .map_err(|d| d.render(&src))?
            .0;
        let off = run_full(
            &src,
            Limits::DEFAULT,
            &[],
            RunOptions {
                remember: false,
                ..RunOptions::default()
            },
        )
        .map_err(|d| d.render(&src))?
        .0;
        let (x, y) = (render(&src, &on), render(&src, &off));
        if x == y {
            Ok(())
        } else {
            Err(format!("{src}\n{x}\n{y}"))
        }
    });
}

// -- Random programs never panic -----------------------------------------------------

const SEEDS: &[&str] = &[
    "let paid = 3 * (10 - 1)\nlet hotel = 30 - 5\ncheck paid = hotel + 2\nanswer paid - hotel - 2",
    "answer [n * n for n in 1..10 where n mod 2 = 0]",
    "answer repeat s from 5 for round in 1..10: 2 * s - 3",
    "define ways(n: Nat) gives Nat\n  when n is 0: 1\n  when n is 1: 1\n  otherwise: ways(n - 1) + ways(n - 2)\nanswer ways(30)",
    "let s = (a: 3, b: 4)\ncheck 0 <= s.a <= 5\nanswer s.a * s.b",
    "answer 3 km + 200 m in m",
    "answer {\"nut\": 10, \"bolt\": 4}",
    "answer if 3 > 2 then \"yes\" else \"no\"",
    "answer repeat s from 1 until s > 100: 2 * s",
    "check [2, 3, 5] contains 3\ncheck \"abc\" contains \"b\"\nanswer 2^10 / 3",
];

#[test]
fn mutated_programs_never_panic() {
    let pieces = [
        " ", "0", "1", "-", "+", "*", "/", "^", "(", ")", "[", "]", "..", "x", "s", "n", " mod ",
        " div ", " and ", " not ", " < ", " = ", "\"", ",", "1 / 0", "2^99999", " km", " in m",
    ];
    crate::testkit::property("mutated programs", 0x5EED_0002, 400, |rng| {
        let seed = *rng.pick(SEEDS);
        let mut chars: Vec<char> = seed.chars().collect();
        for _ in 0..rng.range_i64(1, 4) {
            let at = rng.index(chars.len() + 1);
            match rng.below(3) {
                0 if !chars.is_empty() && at < chars.len() => {
                    chars.remove(at);
                }
                _ => {
                    let piece = rng.pick(&pieces);
                    for (i, c) in piece.chars().enumerate() {
                        chars.insert(at + i, c);
                    }
                }
            }
        }
        let src: String = chars.into_iter().collect();
        let limits = Limits {
            steps: 20_000,
            ..Limits::DEFAULT
        };
        let _ = out_with(&src, limits, &[]);
        Ok(())
    });
}

#[test]
fn finite_observations_are_not_replayed() {
    let src = r#"prove all i in ["bolt", "nut", "washer"]: price(i) > 0"#;
    let limits = Limits {
        tool_calls: 3,
        ..Limits::DEFAULT
    };
    let (r, _) = run_full(src, limits, &[PRICE], RunOptions::default()).unwrap();
    assert!(r.is_ok(), "{:?}", r.error);
    assert_eq!(r.tool_log.len(), 3);
    assert_eq!(r.evidence.line(), "observed, from price (3 calls)");
    assert!(r.proves[0].observed);
}

#[test]
fn errors_are_not_counterexamples() {
    for (src, steps) in [("answer 1 / 0", 100), ("answer 1", 1)] {
        let (r, _) = run_full(
            src,
            Limits {
                steps,
                ..Limits::DEFAULT
            },
            &[],
            RunOptions::default(),
        )
        .unwrap();
        assert!(!r.is_ok());
        assert_eq!(r.evidence.line(), "unknown");
        assert!(r.to_json(src).contains(r#""kind": "unknown""#));
    }
}

#[test]
fn a_text_domain_is_walked_character_by_character() {
    same(
        "let t = \"ae\u{301}\u{1F44D}\u{1F3FD}b\"\nanswer [count c in t where c = \"b\", length([c for c in t])]",
        "answer: [1, 4]\nevidence: computed",
    );
    same(
        "answer some c in \"xyz\": c = \"y\"",
        "answer: true\nevidence: exhaustive, 3 cases",
    );
}

// -- `+` on texts and lists ------------------------------------------------------

#[test]
fn plus_joins_texts_and_lists() {
    same(
        "answer \"a\" + \"b\" + \"\"",
        "answer: \"ab\"\nevidence: computed",
    );
    same(
        "answer [1, 2] + [3]",
        "answer: [1, 2, 3]\nevidence: computed",
    );
    same(
        "answer (1..2) + [2.5] + (3..2)",
        "answer: [1, 2, 2.5]\nevidence: computed",
    );
    same("answer [] + []", "answer: []\nevidence: computed");
}

/// `1 + right + ceil(left / 64)` beyond the node: the `+` node and the read
/// of `y` cost one step each, the join the rest.
#[test]
fn plus_on_lists_and_texts_is_charged_by_the_right_operand() {
    let base = |rest: &str| format!("let x = {rest}\nlet y = [7, 8]\n");
    let list = steps(&format!("{}answer x + y", base("1..130")));
    let alone = steps(&format!("{}answer x", base("1..130")));
    assert_eq!(list - alone, 2 + 1 + 2 + 3);
    let text = |l: &str, r: &str| format!("let x = \"{l}\"\nlet y = \"{r}\"\n");
    let joined = steps(&format!("{}answer x + y", text("abc", "de\u{301}f")));
    let alone = steps(&format!("{}answer x", text("abc", "de\u{301}f")));
    assert_eq!(joined - alone, 2 + 1 + 3 + 1);
    // Appending one item a round is cheap: 4000 rounds fit the default
    // budget, the copies and the walks of the kept state (one step per 64
    // items each) included.
    let built = result("answer length(repeat acc from [] for i in 1..4000: acc + [i])");
    assert!(built.error.is_none());
    assert!(built.steps_used < 300_000, "{}", built.steps_used);
}

#[test]
fn plus_on_a_huge_range_runs_out_of_steps_before_it_is_built() {
    let r = run_full(
        "answer length((1..10^15) + [1])",
        limits_steps(10_000),
        &[],
        RunOptions::default(),
    );
    let Ok((r, _)) = r else {
        panic!("checked");
    };
    assert!(r.error.is_some());
}

/// `-t` and `abs(t)` of a temperature in `degC` or `degF` are refused as
/// `t * 2` is; in `K`, for changes and for a written reading they stay.
#[test]
fn minus_and_abs_of_a_temperature_scale() {
    same(
        "let t = 5 degC\nanswer -t",
        "error at line 2, column 8\n  cannot combine Number and Temperature\n  use delta_degC for a change in temperature",
    );
    same(
        "let t = 5 degF\nanswer abs(t)",
        "error at line 2, column 8\n  cannot combine Temperature and Number\n  use delta_degC for a change in temperature",
    );
    same("answer -5 degC", "answer: -5 degC\nevidence: computed");
    same("let t = 5 K\nanswer -t", "answer: -5 K\nevidence: computed");
    same(
        "let d = 5 delta_degF\nanswer abs(-d)",
        "answer: 5 delta_degF\nevidence: computed",
    );
}

#[test]
fn sqrt_of_a_quantity() {
    same("answer sqrt(9 m^2)", "answer: 3 m\nevidence: computed");
    same(
        "let a = 3 m\nlet b = 4 m\nanswer sqrt(a^2 + b^2)",
        "answer: 5 m\nevidence: computed",
    );
    same(
        "let a = 1 m\nanswer sqrt(a^2 + a^2)",
        "answer: sqrt(2) * 1 m\nevidence: computed",
    );
    same(
        "answer sqrt(-4 m^2)",
        "error at line 1, column 8\n  sqrt(-4 m^2) has no exact value\n  a negative number has no real square root",
    );
    // A kind with an odd power, known only when the program runs.
    same(
        "let n = 3\nanswer sqrt((2 m)^n)",
        "error at line 2, column 8\n  expected Number, found Volume",
    );
    // A unit with an odd power of an even kind: shown in the base unit.
    same(
        "answer sqrt(0.9 L / cm)",
        "answer: 0.3 m\nevidence: computed",
    );
}

/// Lists, records and truth values compare item by item.
#[test]
fn order_of_lists_records_and_truth_values() {
    same(
        "answer sort([(age: 3, name: \"b\"), (age: 1, name: \"z\"), (age: 3, name: \"a\")])",
        "answer: [(age: 1, name: \"z\"), (age: 3, name: \"a\"), (age: 3, name: \"b\")]\nevidence: computed",
    );
    same(
        "answer [max([[1, 2], [1, 2, 0], [0, 9]]), min([[1, 2], [1]])]",
        "answer: [[1, 2, 0], [1]]\nevidence: computed",
    );
    same(
        "answer find x in 1..3 where x > 0 highest [x mod 2, x]",
        "answer: 1 solution\n  x = 3\nevidence: exhaustive, 3 cases",
    );
}

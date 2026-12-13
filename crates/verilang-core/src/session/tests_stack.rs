//! The native stack (implementation guide section 3.2): no program
//! overflows the stack of a 1 MB thread with the default stack allowance,
//! whatever its limits; and no value nests deeper than `NESTING_CAP`.

use super::*;
use crate::host::ToolError;
use crate::syntax::ErrorKind;
use crate::value::NESTING_CAP;

/// Runs `f` on a thread with a 1 MB stack, the smallest common one (a
/// Windows main thread).
fn on_1_mb<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(f)
        .expect("a thread")
        .join()
        .expect("no stack overflow")
}

fn run_text(limits: Limits, program: &str) -> String {
    Session::new(limits).run(program).to_text(program)
}

fn big(depth: u32) -> Limits {
    Limits {
        depth,
        steps: 100_000_000,
        memory_bytes: 4_000 * 1024 * 1024,
        ..Limits::DEFAULT
    }
}

/// Calls without end and a depth limit far beyond what the stack holds:
/// the guard stops the run with `too_deep_calls` at the expression being
/// entered (here the argument `n + 1`).
#[test]
fn a_huge_depth_limit_stops_at_the_stack_allowance() {
    let program = "define f(n: Int) gives Int = 1 + f(n + 1)\nanswer f(0)";
    let limits = Limits {
        depth: 1_000_000,
        steps: 10_000_000,
        ..Limits::DEFAULT
    };
    let (text, kind) = on_1_mb(move || {
        let r = Session::new(limits).run(program);
        (r.to_text(program), r.error.map(|d| d.kind))
    });
    assert_eq!(kind, Some(ErrorKind::TooDeepCalls), "{text}");
    assert_eq!(
        text,
        "error at line 1, column 36\n  calls nested deeper than 1000000"
    );
}

/// Bodies nested many levels deep at the default depth of 500: each run
/// either finishes or ends in `too_deep_calls`, never in an overflow.
#[test]
fn nested_bodies_at_the_default_depth_fit_or_stop() {
    let texts = on_1_mb(|| {
        let mut out = Vec::new();
        for k in [1usize, 2, 5, 10, 20, 50, 90] {
            let body = format!("{}down(n - 1){}", "(1 + ".repeat(k), ")".repeat(k));
            let program = format!(
                "define down(n: Nat) gives Number = if n = 0 then 0 else {body}\nanswer down(499)"
            );
            out.push((k, run_text(Limits::DEFAULT, &program)));
        }
        out
    });
    for (k, text) in texts {
        let finished = format!("answer: {}\nevidence: computed", 499 * k);
        assert!(
            text == finished || text.ends_with("calls nested deeper than 500"),
            "{k} levels: {text}"
        );
    }
}

/// The program of the report that found the overflow: two levels per body
/// at the default depth overflowed a 1 MB stack in a debug build.
#[test]
fn two_levels_per_body_fit_or_stop() {
    let program = "define down(n: Nat) gives Number = if n = 0 then 0 else (1 + (1 + down(n - 1)))\nanswer down(499)";
    let text = on_1_mb(move || run_text(Limits::DEFAULT, program));
    assert!(
        text == "answer: 998\nevidence: computed" || text.ends_with("calls nested deeper than 500"),
        "{text}"
    );
}

/// A loop nesting a value through `Any` ends in `too_deep` at the list that
/// would nest 201 levels, with any limits: `[]` is one level, so round K
/// builds K + 1 levels and round 200 is the first too deep.
#[test]
fn a_value_nests_at_most_200_levels() {
    let deep =
        |n: u32| format!("let deep = repeat x from [] for i in 1..{n}: [x]\nanswer deep = deep");
    let expected = move |n: u32| {
        let at = deep(n).find("[x]").expect("the list") + 1;
        format!("error at line 1, column {at}\n  nested deeper than 200 levels")
    };
    let (ok, too_deep, huge, default) = on_1_mb(move || {
        (
            run_text(big(500), &deep(199)),
            run_text(big(500), &deep(200)),
            run_text(big(500), &deep(300_000)),
            run_text(Limits::DEFAULT, &deep(300_000)),
        )
    });
    assert_eq!(ok, "answer: true\nevidence: computed");
    assert_eq!(too_deep, expected(200));
    assert_eq!(huge, expected(300_000));
    assert_eq!(default, expected(300_000));
}

/// The same through a map, a record and `find` over an `Any` domain.
#[test]
fn other_builds_nest_at_most_200_levels() {
    let programs = [
        "let deep = repeat x from {} for i in 1..300: {1: x}\nanswer 0",
        "let deep = repeat x from [] for i in 1..300: [(a: x)]\nanswer 0",
        "let deep = repeat x from [] for i in 1..300: [y for y in [x]]\nanswer 0",
    ];
    let texts = on_1_mb(move || {
        programs
            .iter()
            .map(|p| run_text(big(500), p))
            .collect::<Vec<_>>()
    });
    for t in texts {
        assert!(t.ends_with("nested deeper than 200 levels"), "{t}");
    }
}

/// Without `Any`, the checker bounds a value's nesting by its type: a chain
/// of lets that nests 201 levels is `too_deep` before the program runs.
#[test]
fn a_type_nests_at_most_200_levels() {
    let chain = |n: usize| {
        let mut p = String::from("let a1 = [1]\n");
        for i in 2..=n {
            p.push_str(&format!("let a{i} = [a{}]\n", i - 1));
        }
        p.push_str("answer 0\n");
        p
    };
    let ok = chain(200);
    let deep = chain(201);
    let (ok_text, deep_check, deep_run) = on_1_mb(move || {
        let s = Session::new(Limits::DEFAULT);
        (
            run_text(Limits::DEFAULT, &ok),
            s.check(&deep).map_err(|d| d.render(&deep)),
            run_text(Limits::DEFAULT, &deep),
        )
    });
    assert_eq!(ok_text, "answer: 0\nevidence: computed");
    let expected = "error at line 201, column 12\n  nested deeper than 200 levels";
    assert_eq!(deep_check, Err(expected.to_string()));
    assert_eq!(deep_run, expected);
}

/// A tool result nested deeper than the cap is `too_deep` at the call.
#[test]
fn a_tool_result_nests_at_most_200_levels() {
    fn nested(levels: u32) -> Value {
        let mut v = Value::list(vec![]);
        for _ in 1..levels {
            v = Value::list(vec![v]);
        }
        v
    }
    let texts = on_1_mb(|| {
        let mut out = Vec::new();
        for (levels, program) in [
            (NESTING_CAP, "answer deep() = deep()"),
            (NESTING_CAP + 1, "answer deep() = deep()"),
            (100_000, "answer deep() = deep()"),
        ] {
            let mut s = Session::new(Limits::DEFAULT);
            s.declare_tool(
                "deep() gives List of Number",
                "",
                move |_| -> Result<Value, ToolError> { Ok(nested(levels)) },
            )
            .expect("declared");
            out.push(s.run(program).to_text(program));
        }
        out
    });
    // At the cap the value is read, and then fails its declared type.
    assert!(texts[0].contains("tool deep returned"), "{}", texts[0]);
    assert!(texts[1].starts_with("error at line"), "{}", texts[1]);
    assert!(
        texts[1].contains("nested deeper than 200 levels"),
        "{}",
        texts[1]
    );
    assert!(
        texts[2].contains("nested deeper than 200 levels"),
        "{}",
        texts[2]
    );
}

/// A value nested exactly to the cap is compared, put in a set and
/// a map, printed, turned into text, remembered and dropped by a run on a
/// 1 MB thread, also at the bottom of 400 calls; and written as JSON.
#[test]
fn a_value_at_the_cap_is_handled_on_1_mb() {
    let d = "(repeat x from [] for i in 1..199: [x])";
    let program = format!(
        "define same(n: Nat) gives Bool = if n = 0 then {d} = {d} and text({d}) != \"\" and all v in {d}: set([v, v]) contains v and {{v: v}} = {{v: v}} else same(n - 1)\n\
        check same(400)\n\
        let d = repeat x from [] for i in 1..199: [x]\n\
        answer d"
    );
    let (text, json) = on_1_mb(move || {
        let r = Session::new(Limits::DEFAULT).run(&program);
        (r.to_text(&program), r.to_json(&program))
    });
    assert!(json.starts_with("{\"ok\": true"), "{json}");
    let printed = format!("answer: {}{}", "[".repeat(200), "]".repeat(200));
    assert!(text.starts_with("check 1: true\n"), "{text}");
    assert!(text.contains(&printed), "{text}");
}

/// The margin above the allowance: every level of an endless recursion
/// compares, prints, puts in sets and maps, and drops a value nested to the
/// cap before it calls the next, so the last of them runs just below the
/// allowance; the run still ends in `too_deep_calls`, not an overflow.
#[test]
fn value_walks_at_the_edge_of_the_allowance_fit_on_1_mb() {
    let d = "(repeat x from [] for i in 1..199: [x])";
    let program = format!(
        "define g(n: Nat) gives Bool = ({d} = {d} and text({d}) != \"\" and all v in {d}: set([v, v]) contains v and {{v: v}} = {{v: v}}) and g(n + 1)\n\
        answer g(0)"
    );
    let limits = Limits {
        depth: 1_000_000,
        steps: 100_000_000,
        ..Limits::DEFAULT
    };
    let text = on_1_mb(move || run_text(limits, &program));
    assert!(text.ends_with("calls nested deeper than 1000000"), "{text}");
}

/// Prints the native stack one call uses in this build: the deepest
/// recursion that finishes within an 8 MiB allowance, for bodies nested 1 and
/// 10 levels. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn measure_stack_per_call() {
    let allowance = 8usize << 20;
    let report = std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(move || {
            let mut out = Vec::new();
            for k in [1usize, 10] {
                let body = format!("{}down(n - 1){}", "(1 + ".repeat(k), ")".repeat(k));
                let finishes = |n: u32| {
                    let program = format!(
                        "define down(n: Nat) gives Number = if n = 0 then 0 else {body}\nanswer down({n})"
                    );
                    let mut s = Session::new(big(10_000_000));
                    s.set_stack_allowance(allowance);
                    s.run(&program).error.is_none()
                };
                let (mut lo, mut hi) = (1u32, 1_000_000u32);
                while lo + 1 < hi {
                    let mid = lo + (hi - lo) / 2;
                    if finishes(mid) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                out.push(format!(
                    "{k} level(s) per body: {lo} calls in {allowance} bytes, {} bytes a call",
                    allowance / lo as usize
                ));
            }
            out
        })
        .expect("a thread")
        .join()
        .expect("no overflow");
    for line in report {
        println!("{line}");
    }
}

/// A list building with very many names walks one level per name, which
/// only the program's length bounds: the guard stops it too.
#[test]
fn many_binder_names_fit_or_stop_on_1_mb() {
    let names: Vec<String> = (0..20_000).map(|i| format!("x{i} in 1..1")).collect();
    let program = format!("answer [1 for {}]", names.join(", "));
    let text = on_1_mb(move || run_text(Limits::DEFAULT, &program));
    assert!(
        text == "answer: [1]\nevidence: computed" || text.ends_with("calls nested deeper than 500"),
        "{}",
        text.get(..200).unwrap_or(&text)
    );
}

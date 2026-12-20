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
        "error at line 1, column 36\n  calls nested deeper than the stack allows"
    );
}

/// Bodies nested many levels deep, recursing to the default depth of
/// 10 000: on a 1 MB thread the stack guard, not the count, stops them,
/// with `too_deep_calls`, never with an overflow.
#[test]
fn nested_bodies_at_the_default_depth_fit_or_stop() {
    let texts = on_1_mb(|| {
        let mut out = Vec::new();
        for k in [1usize, 2, 5, 10, 20, 50, 90] {
            let body = format!("{}down(n - 1){}", "(1 + ".repeat(k), ")".repeat(k));
            let program = format!(
                "define down(n: Nat) gives Number = if n = 0 then 0 else {body}\nanswer down(9999)"
            );
            out.push((k, run_text(Limits::DEFAULT, &program)));
        }
        out
    });
    for (k, text) in texts {
        let finished = format!("answer: {}\nevidence: computed", 9999 * k);
        assert!(
            text == finished || text.ends_with("calls nested deeper than the stack allows"),
            "{k} levels: {text}"
        );
    }
}

/// The program of the report that found the overflow: two levels per body
/// at the default depth overflowed a 1 MB stack in a debug build.
#[test]
fn two_levels_per_body_fit_or_stop() {
    let program = "define down(n: Nat) gives Number = if n = 0 then 0 else (1 + (1 + down(n - 1)))\nanswer down(9999)";
    let text = on_1_mb(move || run_text(Limits::DEFAULT, program));
    assert!(
        text == "answer: 19998\nevidence: computed"
            || text.ends_with("calls nested deeper than the stack allows"),
        "{text}"
    );
}

/// A loop that nests its state one level deeper each round is refused by
/// the checker, whatever its round count and limits: its state type never
/// settles (the state of `repeat`, `check/mod.rs`).
#[test]
fn a_value_nests_at_most_200_levels() {
    let deep =
        |n: u32| format!("let deep = repeat x from [] for i in 1..{n}: [x]\nanswer deep = deep");
    let expected = move |n: u32| {
        let at = deep(n).find("[x]").expect("the list") + 1;
        format!(
            "error at line 1, column {at}\n  expected List of List of Any, found List of List of List of Any"
        )
    };
    let (ok, too_deep, huge, default) = on_1_mb(move || {
        (
            run_text(big(500), &deep(199)),
            run_text(big(500), &deep(200)),
            run_text(big(500), &deep(300_000)),
            run_text(Limits::DEFAULT, &deep(300_000)),
        )
    });
    assert_eq!(ok, expected(199));
    assert_eq!(too_deep, expected(200));
    assert_eq!(huge, expected(300_000));
    assert_eq!(default, expected(300_000));
}

/// The same through a map, a record and list building.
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
        assert!(
            t.starts_with("error at line 1, column 46\n  expected "),
            "{t}"
        );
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

/// `let a1 = [1]` to `let aN = [aN-1]`: a value nested N levels, and the
/// type of a parameter that holds one nested N - 1 levels, the deepest
/// a type can be written.
fn chain_to(n: usize) -> (String, String) {
    let mut lets = String::from("let a1 = [1]\n");
    for i in 2..=n {
        lets.push_str(&format!("let a{i} = [a{}]\n", i - 1));
    }
    let ty = format!("{}Nat", "List of ".repeat(n - 1));
    (lets, ty)
}

/// A value nested exactly to the cap is compared, put in a set and
/// a map, printed, turned into text and dropped by a run on a 1 MB thread;
/// one a level less deep also at the bottom of 400 calls; and written as
/// JSON.
#[test]
fn a_value_at_the_cap_is_handled_on_1_mb() {
    let (lets, ty) = chain_to(NESTING_CAP as usize);
    let walks = |d: &str| {
        format!(
            "{d} = {d} and text({d}) != \"\" and all v in {d}: set([v, v]) contains v and {{v: v}} = {{v: v}}"
        )
    };
    let program = format!(
        "{lets}define same(n: Nat, d: {ty}) gives Bool = if n = 0 then {} else same(n - 1, d)\n\
        check same(400, a199)\n\
        check {}\n\
        answer a200",
        walks("d"),
        walks("a200")
    );
    let (text, json) = on_1_mb(move || {
        let r = Session::new(Limits::DEFAULT).run(&program);
        (r.to_text(&program), r.to_json(&program))
    });
    assert!(json.starts_with("{\"ok\": true"), "{json}");
    let printed = format!("answer: {}1{}", "[".repeat(200), "]".repeat(200));
    assert!(text.starts_with("check 1: true\ncheck 2: true\n"), "{text}");
    assert!(text.contains(&printed), "{text}");
}

/// The margin above the allowance: every level of an endless recursion
/// compares, prints, puts in sets and maps, and drops a value nested a level
/// below the cap before it calls the next, so the last of them runs just
/// below the allowance; the run still ends in `too_deep_calls`, not an
/// overflow.
#[test]
fn value_walks_at_the_edge_of_the_allowance_fit_on_1_mb() {
    let (lets, ty) = chain_to(NESTING_CAP as usize);
    let program = format!(
        "{lets}define g(n: Nat, d: {ty}) gives Bool = (d = d and text(d) != \"\" and all v in d: set([v, v]) contains v and {{v: v}} = {{v: v}}) and g(n + 1, d)\n\
        answer g(0, a199)"
    );
    let limits = Limits {
        depth: 1_000_000,
        steps: 100_000_000,
        ..Limits::DEFAULT
    };
    let text = on_1_mb(move || run_text(limits, &program));
    assert!(
        text.ends_with("calls nested deeper than the stack allows"),
        "{text}"
    );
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
        text == "answer: [1]\nevidence: computed"
            || text.ends_with("calls nested deeper than the stack allows"),
        "{}",
        text.get(..200).unwrap_or(&text)
    );
}

/// A definition 10 000 calls deep, the default depth, reached on every path
/// that evaluates expressions inside a form: a call, a `prove` claim
/// evaluated case by case, a `repeat` step, the conditions of `find`,
/// `count`, `all` and `search`, list building, and `estimate`. On a 1 MB
/// thread the stack guard must stop each with `too_deep_calls`: a path that
/// skipped it would overflow the stack and abort the test.
#[test]
fn every_path_that_recurses_stops_at_the_guard_on_1_mb() {
    let down = "define down(n: Nat) gives Nat\n  when n is 0: 0\n  otherwise: down(n - 1) + 1\n";
    let bodies = [
        "answer down(9999)",
        "prove all n in 9999..9999: down(n) = n",
        "answer repeat s from 0 for i in 1..2: s + down(9999)",
        "answer repeat s from 0 until s > 0: down(9999) + 1",
        "answer find n in 9999..9999 where down(n) = n",
        "answer count n in 9999..9999 where down(n) = n",
        "answer all n in 9999..9999: down(n) = n",
        "answer search s from 0 until down(9999) = s: [s + 1]",
        "answer [down(n) for n in 9999..9999]",
        "answer estimate down(9999) + sqrt(2)",
    ];
    let programs: Vec<String> = bodies.iter().map(|b| format!("{down}{b}")).collect();
    let texts = on_1_mb(move || {
        programs
            .iter()
            .map(|p| {
                let mut s = Session::new(Limits::DEFAULT);
                s.install_math(crate::math::engine());
                s.run(p).to_text(p)
            })
            .collect::<Vec<_>>()
    });
    for (body, text) in bodies.iter().zip(texts) {
        assert!(
            text.ends_with("calls nested deeper than the stack allows"),
            "{body}: {text}"
        );
    }
}

/// A flat chain of 100 000 terms is read, checked, run, printed, formatted
/// and dropped on a 1 MB thread in a debug build: every walk over it loops.
#[test]
fn a_chain_of_100_000_terms_fits_on_1_mb() {
    let n = 100_000;
    let sum = format!("1{}", " + 1".repeat(n - 1));
    let programs = vec![
        format!("answer {sum}"),
        format!("check {sum} = {n}\nanswer 0"),
        format!(
            "define f(x: Int) gives Int = x{}\nanswer f(1)",
            " + x".repeat(n - 1)
        ),
        format!("answer true{}", " and true".repeat(n - 1)),
        format!("answer false{} or true", " or false".repeat(n - 2)),
        format!("answer 2{}", " * 1".repeat(n - 1)),
        format!("answer \"a\"{}", " + \"a\"".repeat(n - 1)),
        format!("answer 1 km{}", " + 1 m".repeat(n - 1)),
        format!("answer count k in 1..3 where k{} > 0", " + k".repeat(n - 1)),
        format!("prove all k in Nat: k{} >= 0", " + k".repeat(n - 1)),
        format!("symbol x\nanswer x{}", " + x".repeat(n - 1)),
        format!("answer estimate {sum}"),
        format!(
            "answer 1{} + 1 / 0{}",
            " + 1".repeat(n / 2),
            " + 1".repeat(n / 2)
        ),
        format!(
            "answer 1{} + \"a\"{}",
            " + 1".repeat(n / 2),
            " + 1".repeat(n / 2)
        ),
    ];
    let expected_sum = format!("answer: {n}\nevidence: computed");
    let results = on_1_mb(move || {
        let units = crate::library::UnitRegistry::new().unit_names();
        programs
            .iter()
            .map(|p| {
                let tree = crate::syntax::parse(p, &units).expect("reads");
                let printed = crate::syntax::print(&tree);
                let again = crate::syntax::parse(&printed, &units).expect("reads again");
                assert!(again == tree, "format does not read back");
                let mut s = Session::new(Limits::DEFAULT);
                s.install_math(crate::math::engine());
                let r = s.run(p);
                let _ = r.to_json(p);
                r.to_text(p)
            })
            .collect::<Vec<_>>()
    });
    assert_eq!(results[0], expected_sum);
    assert!(results[1].starts_with("check 1: true"), "{}", results[1]);
    assert_eq!(results[2], expected_sum);
    assert_eq!(results[3], "answer: true\nevidence: computed");
    assert_eq!(results[4], "answer: true\nevidence: computed");
    assert_eq!(results[5], "answer: 2\nevidence: computed");
    let column = 8 + 4 * (n / 2) + 1 + 5;
    assert_eq!(
        results[12],
        format!("error at line 1, column {column}\n  division by zero")
    );
    assert!(
        results[13].contains("expected Number, found Text"),
        "{}",
        results[13]
    );
    for r in &results {
        assert!(!r.contains("nested deeper than 200"), "{r}");
    }
}

/// Endless recursion at the default limits: on a large thread the count
/// stops it at the depth limit and says so; on a 1 MB thread the stack guard
/// stops it first and names the stack, not a count it never reached. Both
/// are `too_deep_calls`.
#[test]
fn the_count_and_the_guard_each_give_their_own_message() {
    let program = "define f(n: Int) gives Int = 1 + f(n + 1)\nanswer f(0)";
    let counted = std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(move || {
            let mut session = Session::new(Limits::DEFAULT);
            session.set_stack_allowance(1 << 29);
            let r = session.run(program);
            (r.to_text(program), r.error.map(|d| d.kind))
        })
        .expect("a thread")
        .join()
        .expect("no overflow");
    let guarded = on_1_mb(move || {
        let r = Session::new(Limits::DEFAULT).run(program);
        (r.to_text(program), r.error.map(|d| d.kind))
    });
    assert_eq!(counted.1, Some(ErrorKind::TooDeepCalls), "{}", counted.0);
    assert_eq!(guarded.1, Some(ErrorKind::TooDeepCalls), "{}", guarded.0);
    assert_eq!(
        counted.0,
        "error at line 1, column 34\n  calls nested deeper than 10000"
    );
    assert!(
        guarded.0.starts_with("error at line 1, column ")
            && guarded
                .0
                .ends_with("\n  calls nested deeper than the stack allows"),
        "{}",
        guarded.0
    );
}

/// The default depth, 10 000 calls, is reached where the stack allows it
/// (here a large thread, as the command line gives every run); one call
/// more is `too_deep_calls`, counted. With a small depth the count stops
/// the run even on a small stack.
#[test]
fn depth_10_001_is_too_deep_calls() {
    let down = |n: u32| {
        format!(
            "define down(n: Int) gives Int = if n = 0 then 0 else 1 + down(n - 1)\n\nanswer down({n})"
        )
    };
    let (fits, deeper) = std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(move || {
            let run = |src: &str| {
                let mut session = Session::new(Limits::DEFAULT);
                session.set_stack_allowance(1 << 29);
                session.run(src).to_text(src)
            };
            (run(&down(9_999)), run(&down(10_000)))
        })
        .expect("a thread")
        .join()
        .expect("no overflow");
    assert_eq!(fits, "answer: 9999\nevidence: computed");
    assert_eq!(
        deeper,
        "error at line 1, column 58\n  calls nested deeper than 10000"
    );
    let small = Limits {
        depth: 500,
        ..Limits::DEFAULT
    };
    assert_eq!(
        run_text(small, &down(500)),
        "error at line 1, column 58\n  calls nested deeper than 500"
    );
}

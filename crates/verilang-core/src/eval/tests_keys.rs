//! The keys of remembered results and of the seen-set (`value::key`) against
//! the full printed forms they replace: on generated programs, every run in
//! both modes must print the same and charge the same, which it does exactly
//! when the two tell apart the same arguments and states; and remembering on
//! and off must print the same answers, checks and kinds of evidence.

use super::tests::{render, run_full};
use super::{RunOptions, RunResult, RunStats};
use crate::budget::Limits;
use crate::syntax::ErrorKind;

/// One run in a mode: rendered, steps, memory and bodies; `None` when the
/// program does not read or check.
fn one(src: &str, limits: Limits, options: RunOptions) -> Option<(String, RunResult, RunStats)> {
    let (r, s) = run_full(src, limits, &[], options).ok()?;
    Some((render(src, &r), r, s))
}

/// Whether a run ended on a budget.
fn on_budget(r: &RunResult) -> bool {
    r.error.as_ref().is_some_and(|d| {
        matches!(
            d.kind,
            ErrorKind::OutOfSteps
                | ErrorKind::OutOfMemory
                | ErrorKind::TooDeepCalls
                | ErrorKind::TooManyCases
        )
    })
}

/// The rendered run with the counts of the evidence line left out: a
/// remembered result counts the forms its body evaluated once (guide section
/// 6.4), so with remembering off the counts can be larger.
fn without_counts(rendered: &str) -> String {
    rendered
        .lines()
        .map(|l| match l.strip_prefix("evidence: ") {
            Some(e) => e.split(',').next().unwrap_or(e).to_string(),
            None => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Compares the structural keys with the printed-form keys, and remembering
/// on with off. `Ok(false)` when the program does not check.
fn compare(src: &str, limits: Limits) -> Result<bool, String> {
    let Some((a, ra, sa)) = one(src, limits, RunOptions::default()) else {
        return Ok(false);
    };
    let printed = RunOptions {
        printed_keys: true,
        ..RunOptions::default()
    };
    let Some((b, rb, sb)) = one(src, limits, printed) else {
        return Err(format!("{src}\nchecks in one mode only"));
    };
    if a != b || ra.steps_used != rb.steps_used || sa.bodies != sb.bodies || sa.memory != sb.memory
    {
        return Err(format!(
            "{src}\nkeys:    {a}\n  steps {} bodies {} memory {}\nprinted: {b}\n  steps {} bodies {} memory {}",
            ra.steps_used, sa.bodies, sa.memory, rb.steps_used, sb.bodies, sb.memory
        ));
    }
    let off = RunOptions {
        remember: false,
        ..RunOptions::default()
    };
    if let Some((c, rc, _)) = one(src, limits, off)
        && !on_budget(&ra)
        && !on_budget(&rc)
        && without_counts(&a) != without_counts(&c)
    {
        return Err(format!("{src}\nremembered: {a}\nnot:        {c}"));
    }
    Ok(true)
}

/// Values of one type written in different ways: (type, values).
const POOLS: &[(&str, &[&str])] = &[
    (
        "List of Int",
        &[
            "1..3",
            "[1, 2, 3]",
            "[]",
            "5..1",
            "3..1",
            "[1, 2]",
            "1..2",
            "[3, 2, 1]",
            "2..1",
        ],
    ),
    (
        "Length",
        &[
            "1 km", "1000 m", "0.5 km", "500 m", "1 km / 2", "1 m", "100 cm", "1 km / 3",
        ],
    ),
    (
        "Number",
        &[
            "0.5", "1/2", "2/4", "1/3", "1", "2/2", "0.25", "1/4", "-0.5",
        ],
    ),
    (
        "Text",
        &[
            r#""a""#,
            r#""a\"b""#,
            r#""a\\b""#,
            r#""a\nb""#,
            r#""a\\nb""#,
            r#""""#,
            r#""1""#,
            r#""a\tb""#,
        ],
    ),
    (
        "Set of Int",
        &[
            "set([1, 2])",
            "set([2, 1])",
            "set([])",
            "set([1])",
            "set(1..2)",
        ],
    ),
    (
        "Set of Length",
        &[
            "set([1 km, 1000 m])",
            "set([1000 m, 1 km])",
            "set([1 km])",
            "set([1000 m])",
            "set([2 m, 1 km])",
        ],
    ),
    (
        "Map of Text to Length",
        &[
            r#"{"a": 1 km}"#,
            r#"{"a": 1000 m}"#,
            r#"{"a": 1 km, "b": 2 m}"#,
            r#"{"b": 2 m, "a": 1 km}"#,
        ],
    ),
    (
        "Date",
        &[
            "date(2024, 1, 2)",
            "date(2024, 2, 1)",
            "date(2024, 1, 1) + 1 days",
        ],
    ),
    (
        "Time",
        &[
            "time(10, 30)",
            "time(10, 30, 7.5)",
            "time(10, 30, 0)",
            "time(9, 59, 59.5)",
        ],
    ),
    (
        "Moment",
        &[
            "moment(date(2024, 1, 1), time(10, 0), offset(1))",
            "moment(date(2024, 1, 1), time(9, 0), offset(0))",
            "moment(date(2024, 1, 1), time(10, 0), offset(0))",
            "at_offset(moment(date(2024, 1, 1), time(10, 0), offset(1)), offset(0))",
        ],
    ),
    (
        "(a: Number, b: List of Int)",
        &[
            "(a: 1, b: [1, 2])",
            "(a: 1, b: 1..2)",
            "(a: 0.5, b: [])",
            "(a: 1/2, b: 3..1)",
            "(a: 1, b: [1, 2])",
        ],
    ),
    (
        "List of (a: Length, b: Text)",
        &[
            r#"[(a: 1 km, b: "x")]"#,
            r#"[(a: 1000 m, b: "x")]"#,
            r#"[]"#,
            r#"[(a: 1 km, b: "x\"")]"#,
        ],
    ),
    ("Pet", &["cat", "dog", "fish"]),
    (
        "List of Pet",
        &["[cat, dog]", "[dog, cat]", "[cat]", "[]", "[cat, dog]"],
    ),
];

/// A program over one pool: a definition called with several of its values,
/// or a search whose states hold them.
fn program(rng: &mut crate::testkit::Rng) -> String {
    let (ty, values) = *rng.pick(POOLS);
    let pick = |rng: &mut crate::testkit::Rng| *rng.pick(values);
    let n = 2 + rng.index(5);
    let args: Vec<&str> = (0..n).map(|_| pick(rng)).collect();
    let pet = "type Pet is cat or dog or fish\n";
    match rng.below(4) {
        0 => format!(
            "{pet}define f(x: {ty}) gives Text = text(x)\nanswer [{}]",
            args.iter()
                .map(|a| format!("f({a})"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        1 => format!(
            "{pet}define f(x: {ty}, k: Nat) gives Nat\n  when k is 0: 0\n  otherwise: f(x, k - 1) + 1\nanswer [{}]",
            args.iter()
                .enumerate()
                .map(|(i, a)| format!("f({a}, {})", i % 3))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        2 => format!(
            "{pet}let pool = [{}]\nanswer search s from (n: 0, v: {}) until s.n = 9: [(n: (s.n + 1) mod 3, v: w) for w in pool]",
            args.join(", "),
            args.first().copied().unwrap_or("0")
        ),
        _ => format!(
            "{pet}let pool = [{}]\nanswer search s from (n: 0, v: {}) until s.n = {} lowest s.n: [(n: s.n + 1, v: w) for w in pool]",
            args.join(", "),
            args.first().copied().unwrap_or("0"),
            rng.index(3) + 2
        ),
    }
}

#[test]
fn keys_match_printed_forms_on_generated_programs() {
    let cases = 500;
    let mut checked = 0u32;
    crate::testkit::property("keys and printed forms", 0x5EED_00C7, cases, |rng| {
        let src = program(rng);
        if compare(&src, Limits::DEFAULT)? {
            checked += 1;
        }
        Ok(())
    });
    // Most generated programs read and check.
    assert!(
        u64::from(checked) * 20 >= u64::from(cases) * 19,
        "{checked} of {cases}"
    );
}

#[test]
fn remembering_keeps_spellings_apart() {
    let cases = [
        (
            "define f(x: List of Int) gives Text = text(x)\nanswer [f(1..2), f([1, 2]), f(1..2), f(2..1), f(3..1)]",
            4,
        ),
        (
            "define f(x: Number) gives Text = text(x)\nanswer [f(0.5), f(1/2), f(2/4)]",
            1,
        ),
        (
            "define f(x: Set of Length) gives Text = text(x)\nanswer [f(set([1 km, 1000 m])), f(set([1000 m, 1 km]))]",
            2,
        ),
        (
            "define f(x: Moment) gives Text = text(x)\nanswer [f(moment(date(2024, 1, 1), time(10, 0), offset(1))), f(moment(date(2024, 1, 1), time(9, 0), offset(0)))]",
            2,
        ),
        (
            "define f(x: Text) gives Nat = length(x)\nanswer [f(\"a\\\"b\"), f(\"a\\\\b\"), f(\"a\\\"b\")]",
            2,
        ),
        (
            "define f(x: Map of Text to Int) gives Nat = 1\nanswer [f({\"a\": 1, \"b\": 2}), f({\"b\": 2, \"a\": 1})]",
            1,
        ),
    ];
    for (src, bodies) in cases {
        let (_, s) = run_full(src, Limits::DEFAULT, &[], RunOptions::default()).expect("runs");
        assert_eq!(s.bodies, bodies, "{src}");
        assert!(compare(src, Limits::DEFAULT).expect("same"), "{src}");
    }
}

#[test]
fn a_shared_argument_costs_its_walk_once() {
    // The table passed down a recursion is keyed once: 5,000 entries with a
    // 2,000-item list fit, and each call costs a few steps.
    let src = "define f(xs: List of Int, k: Int) gives Int\n  when k is 0: 0\n  otherwise: f(xs, k - 1) + 1\nlet t = [i for i in 1..2000]\nanswer sum([f(t, k) for k in 1..5000])";
    let (r, s) = run_full(src, Limits::DEFAULT, &[], RunOptions::default()).expect("runs");
    assert_eq!(render(src, &r), "answer: 12502500\nevidence: computed");
    assert_eq!(s.bodies, 5001);
    assert!(r.steps_used < 100_000, "{}", r.steps_used);
}

#[test]
fn a_search_state_sharing_a_big_list_is_keyed_cheaply() {
    let src = "let rest = [i for i in 1..4000]\nanswer length(search s from (k: 0, r: rest) until s.k = 5000: [(k: s.k + 1, r: s.r)])";
    let (r, _) = run_full(src, Limits::DEFAULT, &[], RunOptions::default()).expect("runs");
    assert_eq!(
        render(src, &r),
        "answer: 5001\nevidence: exhaustive, no shorter sequence exists"
    );
}

#[test]
fn a_big_number_argument_is_keyed_once() {
    // The key of the 97,000-digit number costs its limbs once; met again
    // while alive, it costs the visit alone (`value::seen`).
    let src = "define g(n: Nat) gives Nat = 1\nlet big = 7^115000\nanswer count i in 1..2000 where g(big) + i > 1";
    let (r, _) = run_full(src, Limits::DEFAULT, &[], RunOptions::default()).expect("runs");
    assert_eq!(render(src, &r), "answer: 2000\nevidence: computed");
    assert!(r.steps_used < 450_000, "{}", r.steps_used);
    // Without the table of values met again, each key walks the limbs.
    let off = RunOptions {
        identity: false,
        ..RunOptions::default()
    };
    let (r, _) = run_full(src, Limits::DEFAULT, &[], off).expect("runs");
    let out = render(src, &r);
    assert!(
        out.contains("step budget used up after 1000000 steps"),
        "{out}"
    );
    assert_eq!(r.steps_used, 1_000_000);
}

#[test]
fn a_checked_list_is_not_walked_again() {
    // `List of Nat` checks every item of the 100,000-item list once; the
    // same list passed again costs one value of the walk allowance.
    let src = "define g(xs: List of Nat) gives Nat = 1\nlet xs = [i for i in 1..100000]\nanswer count i in 1..2000 where g(xs) + i > 1";
    let (r, _) = run_full(src, Limits::DEFAULT, &[], RunOptions::default()).expect("runs");
    assert_eq!(render(src, &r), "answer: 2000\nevidence: computed");
    let wide = src.replace("List of Nat", "List of Int");
    let (w, _) = run_full(&wide, Limits::DEFAULT, &[], RunOptions::default()).expect("runs");
    assert_eq!(r.steps_used, w.steps_used);
    // A result checked against its type: the same list returned again is
    // not walked again (remembering off, so every call runs its body).
    let result = "define g(xs: List of Number, k: Int) gives List of Nat = xs\nlet xs = [i for i in 1..100000]\nanswer count i in 1..2000 where length(g(xs, i)) > 1";
    let fresh = RunOptions {
        remember: false,
        ..RunOptions::default()
    };
    let (r, _) = run_full(result, Limits::DEFAULT, &[], fresh).expect("runs");
    assert_eq!(render(result, &r), "answer: 2000\nevidence: computed");
    // A list that fails is walked, and reported, every time.
    let bad = "define g(xs: List of Nat) gives Nat = 1\nlet xs = [i - 50 for i in 1..100]\nlet ys = [i for i in 1..100]\nanswer count i in 1..20 where g(ys) + g(if i = 20 then xs else ys) > 1";
    let (r, _) = run_full(bad, Limits::DEFAULT, &[], RunOptions::default()).expect("runs");
    let out = render(bad, &r);
    assert!(
        out.contains("g needs a whole number of at least 0, found -49"),
        "{out}"
    );
}

/// Runs a program with values met again remembered and not, and compares:
/// the same printed output and memory whenever the run without them does
/// not end on a budget, and never more steps with them.
fn compare_seen(src: &str, limits: Limits) -> Result<bool, String> {
    let Some((a, ra, sa)) = one(src, limits, RunOptions::default()) else {
        return Ok(false);
    };
    let off = RunOptions {
        identity: false,
        ..RunOptions::default()
    };
    let Some((b, rb, sb)) = one(src, limits, off) else {
        return Err(format!("{src}\nchecks in one mode only"));
    };
    if on_budget(&rb) {
        return Ok(true);
    }
    if a != b || sa.memory != sb.memory || sa.bodies != sb.bodies || ra.steps_used > rb.steps_used {
        return Err(format!(
            "{src}\non:  {a}\n  steps {} memory {}\noff: {b}\n  steps {} memory {}",
            ra.steps_used, sa.memory, rb.steps_used, sb.memory
        ));
    }
    Ok(true)
}

#[test]
fn values_met_again_change_no_result_on_generated_programs() {
    let mut rng = crate::testkit::Rng::new(0x5EE7);
    let limits = Limits {
        steps: 200_000,
        ..Limits::DEFAULT
    };
    let mut checked = 0;
    for _ in 0..150 {
        let src = seen_program(&mut rng);
        if compare_seen(&src, limits).unwrap_or_else(|e| panic!("{e}")) {
            checked += 1;
        }
    }
    assert!(checked > 100, "{checked}");
}

/// A program that passes large values, fresh, shared and rebuilt, to
/// definitions that check them against several types.
fn seen_program(rng: &mut crate::testkit::Rng) -> String {
    let n = *rng.pick(&[3, 16, 17, 60, 400]);
    let shift = *rng.pick(&[0, 1, n / 2]);
    let lists = [
        format!("[i for i in 1..{n}]"),
        format!("[i - {shift} for i in 1..{n}]"),
        format!("[i / 2 for i in 1..{n}]"),
        format!("[7^60 + i for i in 1..{n}]"),
    ];
    let ty = *rng.pick(&["Nat", "Int", "Number"]);
    let ty2 = *rng.pick(&["Nat", "Int", "Number"]);
    let arg = *rng.pick(&[
        "xs",
        "[x for x in xs]",
        "xs + [k]",
        "if k > 2 then xs else ys",
    ]);
    let big = *rng.pick(&["7^3000", "-(7^3000)", "7^3000 / 11^40", "5"]);
    let barg = *rng.pick(&["big", "big + k", "big - big + k"]);
    let form = rng.index(3);
    let body = format!("f(({arg}), k) + h([({arg}), ys], k) + g({barg}, k) + r((a: {arg}, b: k))");
    let tail = match form {
        0 => format!("answer count k in 1..40 where {body} > 0"),
        1 => format!("answer sum([{body} for k in 1..40])"),
        _ => format!("answer repeat t from 0 for k in 1..40: t + {body}"),
    };
    format!(
        "let xs = {}\nlet ys = {}\nlet big = {big}\ndefine f(xs: List of {ty}, k: Int) gives Int = k\ndefine h(xs: List of List of {ty2}, k: Int) gives Int = k\ndefine g(n: {ty}, k: Int) gives Int = k\ndefine r(x: (a: List of {ty2}, b: Int)) gives Int = x.b\n{tail}\n",
        rng.pick(&lists),
        rng.pick(&lists),
    )
}

#[test]
fn a_spent_walk_meter_uses_the_whole_step_budget() {
    // Comparing two 100,000-item lists by `=` walks them; 2,000 comparisons
    // pass the walk allowance, and the message and the steps used agree.
    let src = "let xs = [i for i in 1..100000]\nlet ys = [i for i in 1..100000]\nanswer count i in 1..2000 where if i > 0 then xs = ys else false";
    let (r, _) = run_full(src, Limits::DEFAULT, &[], RunOptions::default()).expect("runs");
    let out = render(src, &r);
    assert!(
        out.contains("step budget used up after 1000000 steps"),
        "{out}"
    );
    assert_eq!(r.steps_used, 1_000_000);
}

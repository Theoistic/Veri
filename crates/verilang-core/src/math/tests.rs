//! The engine end to end: programs run through a session with the engine installed, their
//! digits compared with references computed independently (Python's `decimal` at 90
//! digits, truncated towards zero).

use crate::budget::Limits;
use crate::session::Session;

fn run_with(program: &str, limits: Limits) -> String {
    let mut s = Session::new(limits);
    s.install_math(crate::math::engine());
    s.run(program).to_text(program)
}

fn run(program: &str) -> String {
    run_with(program, Limits::DEFAULT)
}

/// The answer line of a program that succeeds.
fn answer(program: &str) -> String {
    let out = run(program);
    let line = out.lines().next().unwrap_or_default().to_string();
    assert!(line.starts_with("answer: "), "{program}:\n{out}");
    line["answer: ".len()..].to_string()
}

fn roots(xs: &[&str]) -> String {
    xs.iter()
        .map(|x| format!("x ≈ {x}"))
        .collect::<Vec<_>>()
        .join(" or ")
}

#[test]
fn the_design_document_examples() {
    assert_eq!(
        run("answer estimate x^5 - x - 1 = 0 for x in -10..10"),
        "answer: x ≈ 1.167303\nevidence: estimated, 6 digits; exactly 1 real root exists, found"
    );
    assert_eq!(
        run("answer estimate sin(x) = 1 / 2 for x in 0..6"),
        "answer: x ≈ 0.523598 or x ≈ 2.617993\nevidence: estimated, 6 digits; other roots in range not excluded"
    );
    assert_eq!(
        run("answer estimate sqrt(2)"),
        "answer: ≈ 1.414213\nevidence: estimated, 6 digits"
    );
    assert_eq!(answer("answer estimate sqrt(9 / 4)"), "≈ 1.500000");
    assert_eq!(
        answer("answer estimate sin(x) = -1 / 2 for x in -1..0"),
        "x ≈ -0.523598"
    );
}

#[test]
fn values_against_references() {
    let cases = [
        (
            "exp(1) to 50 digits",
            "2.71828182845904523536028747135266249775724709369995",
        ),
        (
            "log(3) to 40 digits",
            "1.0986122886681096913952452369225257046474",
        ),
        (
            "sin(1 / 3) * cos(2) to 30 digits",
            "-0.136161038006720180805028905504",
        ),
        (
            "sqrt(2) + sqrt(3) to 30 digits",
            "3.146264369941972342329135065715",
        ),
        ("2^(1 / 5) to 20 digits", "1.14869835499703500679"),
        ("exp(-1 / 3) to 20 digits", "0.71653131057378925042"),
        ("sin(100) to 15 digits", "-0.506365641109758"),
    ];
    for (e, want) in cases {
        assert_eq!(
            answer(&format!("answer estimate {e}")),
            format!("≈ {want}"),
            "{e}"
        );
    }
}

#[test]
fn roots_against_references() {
    let cases: [(&str, &[&str]); 9] = [
        (
            "x^3 = 2 for x in 0..2 to 30 digits",
            &["1.259921049894873164767210607278"],
        ),
        (
            "x^2 - x - 1 = 0 for x in -1..2 to 20 digits",
            &["-0.61803398874989484820", "1.61803398874989484820"],
        ),
        (
            "x^5 - x - 1 = 0 for x in -10..10 to 40 digits",
            &["1.1673039782614186842560458998548421807205"],
        ),
        (
            "exp(x) = 2 for x in -1..1 to 25 digits",
            &["0.6931471805599453094172321"],
        ),
        ("x^x = 2 for x in 1..2 to 10 digits", &["1.5596104694"]),
        (
            "cos(x) = x for x in 0..1 to 30 digits",
            &["0.739085133215160641655312087673"],
        ),
        (
            "sqrt(x) + x = 3 for x in 0..3 to 15 digits",
            &["1.697224362268005"],
        ),
        ("log(x) = 1 for x in 1..3 to 12 digits", &["2.718281828459"]),
        (
            "x^3 - 12 * x = 8 for x in -4..4 to 9 digits",
            &["-3.064177772", "-0.694592710", "3.758770483"],
        ),
    ];
    for (e, want) in cases {
        assert_eq!(answer(&format!("answer estimate {e}")), roots(want), "{e}");
    }
}

#[test]
fn sine_on_several_ranges() {
    assert_eq!(
        answer("answer estimate sin(x) = 1 / 2 for x in -7..0 to 12 digits"),
        roots(&["-5.759586531581", "-3.665191429188"])
    );
    assert_eq!(
        answer("answer estimate sin(x) = 1 / 2 for x in 2..3"),
        roots(&["2.617993"])
    );
    assert_eq!(
        answer("answer estimate sin(x) = 1 / 2 for x in 0..20 to 8 digits"),
        roots(&[
            "0.52359877",
            "2.61799387",
            "6.80678408",
            "8.90117918",
            "13.08996938",
            "15.18436449",
            "19.37315469"
        ])
    );
}

#[test]
fn poles_double_roots_ends_and_no_root() {
    assert_eq!(
        answer("answer estimate 1 / x = 0 for x in -1..1"),
        "no root found in range"
    );
    assert_eq!(
        answer("answer estimate 1 / (x - 1 / 3) = 0 for x in 0..1"),
        "no root found in range"
    );
    assert_eq!(
        answer("answer estimate sin(x) / cos(x) = 1 for x in 0..4"),
        roots(&["0.785398", "3.926990"])
    );
    // A double root is found only when it is a scan point.
    assert_eq!(
        answer("answer estimate (x - 1)^2 = 0 for x in 0..2"),
        roots(&["1.000000"])
    );
    assert_eq!(
        answer("answer estimate (x - 1 / 3)^2 = 0 for x in 0..1"),
        "no root found in range"
    );
    assert_eq!(
        answer("answer estimate x^2 = 4 for x in 0..2"),
        roots(&["2.000000"])
    );
    assert_eq!(
        answer("answer estimate x = 0 for x in 0..1"),
        roots(&["0.000000"])
    );
    assert_eq!(
        answer("answer estimate (x - 1 / 2) * (x + 3 / 4) * (x - 2) = 0 for x in -1..3"),
        roots(&["-0.750000", "0.500000", "2.000000"])
    );
    assert_eq!(
        answer("answer estimate x^2 + 1 = 0 for x in -5..5"),
        "no root found in range"
    );
    assert_eq!(
        answer("answer estimate x = 1 for x in 5..1"),
        "no root found in range"
    );
    assert_eq!(
        answer("answer estimate abs(x) = 1 for x in -2..2"),
        roots(&["-1.000000", "1.000000"])
    );
}

#[test]
fn names_functions_and_quantities_through_the_callback() {
    assert_eq!(
        answer("let a = 2\nanswer estimate 3 * sqrt(a)"),
        "≈ 4.242640"
    );
    assert_eq!(
        answer("define f(n: Number) gives Number = n * 2\nanswer estimate sqrt(f(3))"),
        "≈ 2.449489"
    );
    assert_eq!(answer("answer estimate 10 km / 3 km"), "≈ 3.333333");
    assert_eq!(
        answer("let c = 2\nanswer estimate x^2 = c for x in 0..c"),
        roots(&["1.414213"])
    );
    assert_eq!(answer("answer estimate max(2, 3) * sqrt(4)"), "≈ 6.000000");
}

#[test]
fn errors() {
    assert_eq!(
        run("answer estimate sin(1)^2 + cos(1)^2"),
        "error at line 1, column 8\n  cannot fix 6 digits of sin(1)^2 + cos(1)^2, which is too close to 1\n  write it in exact form, or use round(sin(1)^2 + cos(1)^2, 6)"
    );
    // A boundary with two decimals is avoided by fewer digits.
    assert_eq!(
        run("answer estimate sin(1)^2 + cos(1)^2 + 1 / 4"),
        "error at line 1, column 8\n  cannot fix 6 digits of sin(1)^2 + cos(1)^2 + 1 / 4, which is too close to 1.25\n  ask for fewer digits"
    );
    assert_eq!(
        run("answer estimate sqrt(-1)"),
        "error at line 1, column 17\n  sqrt(-1) has no exact value\n  a negative number has no real square root"
    );
    assert_eq!(
        run("answer estimate log(0)"),
        "error at line 1, column 17\n  log needs a number above 0, found 0"
    );
    assert_eq!(
        run("answer estimate 1 / 0"),
        "error at line 1, column 19\n  division by zero"
    );
    assert_eq!(
        run("answer estimate x = 1 / 0 for x in 0..1"),
        "error at line 1, column 23\n  division by zero"
    );
    // A user function applied to the unknown cannot be evaluated over an interval.
    assert_eq!(
        run("define f(n: Number) gives Number = n * 2\nanswer estimate f(x) = 1 for x in 0..1"),
        "error at line 2, column 8\n  cannot fix 6 digits of f(x) = 1\n  ask for fewer digits"
    );
    assert_eq!(
        run("answer estimate (-2)^(1 / 3)"),
        "error at line 1, column 8\n  cannot fix 6 digits of (-2)^(1 / 3)\n  ask for fewer digits"
    );
    assert_eq!(answer("answer estimate (-8)^(1 / 3)"), "≈ -2.000000");
}

#[test]
fn a_hopeless_estimate_ends_in_a_budget_error() {
    let small = Limits {
        steps: 20_000,
        ..Limits::DEFAULT
    };
    for p in [
        "answer estimate sin(x) = 1 / 2 for x in 0..6",
        "answer estimate exp(100000)",
        "answer estimate cos(x) = x for x in 0..1 to 1000 digits",
    ] {
        assert_eq!(
            run_with(p, small),
            "error\n  step budget used up after 20000 steps",
            "{p}"
        );
    }
    assert_eq!(
        run("answer estimate 2^1000000"),
        "error at line 1, column 8\n  result would have more than 100000 digits"
    );
}

#[test]
fn the_same_steps_every_time() {
    let p = "answer estimate sin(x) = 1 / 2 for x in 0..6";
    let mut s = Session::new(Limits::DEFAULT);
    s.install_math(crate::math::engine());
    let a = s.run(p).steps_used;
    let b = s.run(p).steps_used;
    assert_eq!(a, b);
    assert!(a > 1000);
}

/// Guide section 7: a named formula, or a formula from
/// `differentiate`, is walked with the unknown bound to the interval; any
/// other symbol left is `symbols_left`. References from Python's `decimal`.
#[test]
fn formula_values_inside_estimate() {
    assert_eq!(
        answer("symbol x\nlet f = x^3 - x - 1\nanswer estimate f = 0 for x in 1..2 to 10 digits"),
        roots(&["1.3247179572"])
    );
    assert_eq!(
        answer(
            "symbol x\nlet f = x^3 - 2 * x\nlet slope = differentiate f for x\nanswer estimate slope = 0 for x in 0..2 to 10 digits"
        ),
        roots(&["0.8164965809"])
    );
    assert_eq!(
        answer(
            "symbol x\nlet f = sin(x) - x / 2\nanswer estimate f = 0 for x in 1..3 to 12 digits"
        ),
        roots(&["1.895494267033"])
    );
    assert_eq!(
        answer("symbol x\nlet g = exp(x)\nanswer estimate g = 2 for x in 0..1 to 15 digits"),
        roots(&["0.693147180559945"])
    );
    // The formula on the right, and a formula beside written parts.
    assert_eq!(
        answer("symbol x\nlet g = x^2\nanswer estimate 2 = g + 0 * x for x in 0..2"),
        roots(&["1.414213"])
    );
    // An exact root is a value like any number.
    assert_eq!(
        answer("let r = sqrt(2)\nanswer estimate r + 1"),
        "≈ 2.414213"
    );
    assert_eq!(
        run("symbol x, a\nlet f = x^2 - a\nanswer estimate f = 0 for x in 0..2"),
        "error at line 3, column 17\n  f still contains the symbol a\n  give it a value with: with a = …"
    );
    // The first symbol in alphabetical order is named.
    assert_eq!(
        run("symbol x, b, a\nlet f = x * b + a\nanswer estimate f = 0 for x in 0..2"),
        "error at line 3, column 17\n  f still contains the symbol a\n  give it a value with: with a = …"
    );
    // In a value estimate there is no unknown: every symbol is left.
    assert_eq!(
        run("symbol x\nlet f = sin(x)\nanswer estimate f"),
        "error at line 3, column 17\n  f still contains the symbol x\n  give it a value with: with x = …"
    );
    // Deeper than the walk goes: `cannot_estimate`.
    assert_eq!(
        run(
            "symbol x\nlet f = repeat s from x for i in 1..300: sin(s)\nanswer estimate f = 1 for x in 0..2"
        ),
        "error at line 3, column 8\n  cannot fix 6 digits of f = 1\n  ask for fewer digits"
    );
}

/// Guide 3.2: the engine's walks fit a 1 MB stack, the Windows main thread:
/// a formula value as deep as the engine walks it, a written expression at
/// the parser's limit, and `differentiate` of a deep formula.
#[test]
fn deep_formulas_fit_a_1_mb_stack() {
    let programs = [
        "symbol x\nlet f = repeat s from x for i in 1..199: sin(s)\nanswer estimate f = 1 / 2 for x in 0..1 to 2 digits".to_string(),
        format!("answer estimate {}2{} to 3 digits", "sqrt(".repeat(195), ")".repeat(195)),
        "symbol x\nlet f = repeat s from x for i in 1..150: sin(s)\nanswer differentiate f for x".to_string(),
    ];
    let handle = std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            programs
                .iter()
                .map(|p| {
                    run_with(
                        p,
                        Limits {
                            steps: 2_000_000,
                            ..Limits::DEFAULT
                        },
                    )
                })
                .collect::<Vec<_>>()
        })
        .expect("a thread");
    let outs = handle.join().expect("no stack overflow");
    for out in outs {
        assert!(
            out.starts_with("answer: ") || out.contains("step budget") || out.contains("nested"),
            "{out}"
        );
    }
}

/// The written expression and a stored formula can each approach the
/// nesting limit. Their combined interval walk must fit the same stack.
#[test]
fn estimate_wrapping_a_deep_formula_fits_a_1_mb_stack() {
    let answer = std::thread::Builder::new()
        .name("nested estimate".into())
        .stack_size(1 << 20)
        .spawn(|| {
            let source = format!(
                "let f = repeat s from pi for i in 1..180: cos(s)\nanswer estimate {}f{} to 3 digits",
                "cos(".repeat(180),
                ")".repeat(180),
            );
            answer(&source)
        })
        .expect("a thread")
        .join()
        .expect("no stack overflow");
    assert_eq!(answer, "≈ 0.739");
}

/// Guide section 7: the exact path tries exact arithmetic on exact roots
/// `a + b * sqrt(d)` first; an exact value is printed with its N digits.
#[test]
fn exact_roots_are_evaluated_exactly() {
    for (e, want) in [
        ("sqrt(2) * sqrt(2)", "≈ 2.000000"),
        ("sqrt(2) * sqrt(2) to 6 digits", "≈ 2.000000"),
        ("sqrt(10)^2", "≈ 10.000000"),
        ("sqrt(2) * sqrt(8)", "≈ 4.000000"),
        ("(1 + sqrt(2)) * (1 - sqrt(2))", "≈ -1.000000"),
        ("sqrt(6)^4 to 1 digits", "≈ 36.0"),
        ("sqrt(2) / sqrt(8)", "≈ 0.500000"),
        ("(sqrt(3) + 1)^2 - 2 * sqrt(3)", "≈ 4.000000"),
        ("1 / (sqrt(2) - 1) - sqrt(2)", "≈ 1.000000"),
        // Not fractions: digits from the closed form, as before.
        ("(1 + sqrt(5)) / 2", "≈ 1.618033"),
        ("sqrt(2) * sqrt(3)", "≈ 2.449489"),
        ("-sqrt(2) * 3", "≈ -4.242640"),
        // Roots of different numbers added: the interval walk, as before.
        ("sqrt(2) + sqrt(3)", "≈ 3.146264"),
        ("sin(1) * sqrt(2) * sqrt(2)", "≈ 1.682941"),
    ] {
        assert_eq!(answer(&format!("answer estimate {e}")), want, "{e}");
    }
    assert_eq!(
        run("answer estimate sqrt(2) * sqrt(2)"),
        "answer: ≈ 2.000000\nevidence: estimated, 6 digits"
    );
}

/// An equation whose sides agree along a stretch has no list of roots to
/// print (the documents do not cover it): `cannot_estimate`, instead of one
/// "root" per scan point. Roots that merely fall on neighbouring scan points
/// are still found.
#[test]
fn an_identity_is_cannot_estimate() {
    for e in [
        "x = x for x in 0..3",
        "abs(x) = x for x in -1..1",
        "0 * x = 0 for x in 0..1",
    ] {
        let side = e.split(" for ").next().unwrap_or(e);
        assert_eq!(
            run(&format!("answer estimate {e}")),
            format!(
                "error at line 1, column 8\n  cannot fix 6 digits of {side}\n  ask for fewer digits"
            ),
            "{e}"
        );
    }
    assert_eq!(
        answer("answer estimate (x - 1) * (x - 1.003) = 0 for x in 0..3"),
        roots(&["1.000000", "1.003000"])
    );
}

/// A divisor whose exact value is zero divides by zero at the `/`, as the
/// same expression does outside `estimate`; bounds that only touch zero
/// would otherwise give `cannot_estimate`.
#[test]
fn an_exactly_zero_divisor_is_division_by_zero() {
    assert_eq!(
        run("answer estimate 1 / (sqrt(2) - sqrt(2))"),
        "error at line 1, column 19\n  division by zero"
    );
    assert_eq!(
        run("answer 1 / (sqrt(2) - sqrt(2))"),
        "error at line 1, column 10\n  division by zero"
    );
    assert_eq!(
        run("answer estimate sin(1) / (2 * sqrt(3) - sqrt(12))"),
        "error at line 1, column 24\n  division by zero"
    );
    // A divisor near zero but not zero is estimated.
    assert_eq!(
        answer("answer estimate 1 / (sqrt(2) - 1.414)"),
        "≈ 4682.472785"
    );
}

/// Values on a digit boundary that bounds alone can never fix: settled exactly first.
#[test]
fn closed_forms_fix_values_on_a_boundary() {
    for (e, want) in [
        ("log(8) / log(2) to 3 digits", "≈ 3.000"),
        ("log(1024) / log(2)", "≈ 10.000000"),
        ("log(12) / log(144)", "≈ 0.500000"),
        ("cos(pi)", "≈ -1.000000"),
        ("sin(pi / 6) to 2 digits", "≈ 0.50"),
        ("cos(5 * pi / 3)", "≈ 0.500000"),
        ("sin(-pi / 4)^2", "≈ 0.500000"),
        ("sin(3 * pi / 4) to 10 digits", "≈ 0.7071067811"),
        ("exp(log(3))", "≈ 3.000000"),
        ("exp(log(2) + log(3))", "≈ 6.000000"),
        ("log(exp(2 / 3)) to 3 digits", "≈ 0.666"),
        ("log(sqrt(exp(-3))) to 1 digits", "≈ -1.5"),
        ("exp(1) * exp(-1)", "≈ 1.000000"),
        // A part with a closed value inside bounds.
        ("sqrt(pi) * log(exp(-207)) to 3 digits", "≈ -366.897"),
        // A large prime factor that is proven: still a closed form.
        (
            "log(2 * (10^24 + 7)) / log(4 * (10^24 + 7)^2)",
            "≈ 0.500000",
        ),
    ] {
        assert_eq!(answer(&format!("answer estimate {e}")), want, "{e}");
    }
    // Rounding and order use the same exact paths before bounds.
    assert_eq!(
        answer("answer [round(cos(pi)), floor(sin(pi / 6) * 2), ceiling(-cos(2 * pi))]"),
        "[-1, 1, -1]"
    );
    assert_eq!(answer("answer sin(pi / 6) < 1 / 2"), "false");
    // A boundary no number of digits avoids is named, with the way out.
    assert_eq!(
        run("answer estimate log(10) / log(5) - log(2) / log(5) to 2 digits"),
        "error at line 1, column 8\n  cannot fix 2 digits of log(10) / log(5) - log(2) / log(5), which is too close to 1\n  write it in exact form, or use round(log(10) / log(5) - log(2) / log(5), 2)"
    );
}

/// Whether the points of `=`'s fourth step separate `a` and `b`, run
/// directly whatever `compare_eq` says first.
fn points_separate(a: &str, b: &str) -> bool {
    let src = format!("symbol x, y\nanswer [{a}, {b}]");
    let mut s = Session::new(Limits::DEFAULT);
    s.install_math(crate::math::engine());
    let r = s.run(&src);
    let Some(crate::value::Value::List(v)) = r.answer else {
        panic!("{src}: {}", r.to_text(&src));
    };
    let (Some(fa), Some(fb)) = (
        v.first().and_then(crate::value::as_formula),
        v.get(1).and_then(crate::value::as_formula),
    ) else {
        panic!("{src}: not two formulas");
    };
    crate::eval::points_separate(&crate::math::engine(), &fa, &fb)
}

/// The self-check of the points: no pair that is one formula, on all of the
/// reals or on the part where both sides are defined, is ever separated.
/// The pairs are those of the adversarial generator, each under five
/// substitutions for `x`.
#[test]
fn points_never_separate_one_formula() {
    let pairs = [
        ("sin(x)^2 + cos(x)^2", "1"),
        ("cos(x)^2", "1 - sin(x)^2"),
        ("exp(x) * exp(y)", "exp(x + y)"),
        ("exp(2 * x)", "exp(x)^2"),
        ("exp(x) / exp(y)", "exp(x - y)"),
        ("(sin(x) + 1)^2", "sin(x)^2 + 2 * sin(x) + 1"),
        ("2 * sin(x)", "sin(x) + sin(x)"),
        ("sin(x) * cos(x)", "cos(x) * sin(x)"),
        ("sin(x) + cos(y)", "cos(y) + sin(x)"),
        ("log(exp(x))", "x"),
        ("sin(x)^2", "1 - cos(x)^2"),
        ("2 * sin(x) * cos(x)", "sin(2 * x)"),
        ("sqrt(x^2)", "abs(x)"),
        // One formula only where both sides are defined.
        ("sqrt(x)^2", "x"),
        ("log(x^2)", "2 * log(x)"),
        ("x / x", "1"),
        ("sqrt(x) * sqrt(x)", "x"),
        ("log(x * y)", "log(x) + log(y)"),
    ];
    let subs = ["X", "(X + y)", "(2 * y)", "(X^2 + 1)", "(3 * X - y)"];
    let mut wrong = Vec::new();
    for sub in subs {
        for (a, b) in pairs {
            // `x` only where it is the symbol: `exp` holds one too.
            let put = |t: &str| {
                t.replace("exp", "E")
                    .replace('x', sub)
                    .replace('X', "x")
                    .replace('E', "exp")
            };
            let (a, b) = (put(a), put(b));
            if points_separate(&a, &b) {
                wrong.push(format!("{a} against {b}"));
            }
        }
    }
    assert!(wrong.is_empty(), "separated: {wrong:?}");
    // Different formulas are separated.
    for (a, b) in [
        ("sin(x)", "cos(x)"),
        ("sin(x)", "sin(y)"),
        ("sqrt(x^2)", "x"),
        ("x", "sin(x)"),
    ] {
        assert!(points_separate(a, b), "{a} against {b}");
    }
}

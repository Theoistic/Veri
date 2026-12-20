//! Tests of `prove`: the pipeline helpers, the documents' examples, each row
//! of the methods table and the budget rules.

use crate::budget::Limits;
use crate::check::{Scope, check};
use crate::eval::{RunOptions, RunResult, run_with};
use crate::host::Host;
use crate::library::UnitRegistry;
use crate::num::Nat;
use crate::report::to_text;
use crate::syntax::ast::Ident;
use crate::syntax::{Span, parse};
use crate::value::Value;

use super::{Method, Verdict};

/// Parses, checks and runs `src` with `limits`.
pub(super) fn run_limits(src: &str, limits: Limits) -> Result<RunResult, String> {
    let units = UnitRegistry::new();
    let mut host = Host::new();
    let program = parse(src, &units.unit_names()).map_err(|d| d.render(src))?;
    let scope = Scope::new(limits);
    let checked = check(&program, src, &scope).map_err(|d| d.render(src))?;
    Ok(run_with(&checked, &mut host, limits, RunOptions::default()).0)
}

/// The text output of `src` with `limits`, or the error before it runs.
pub(super) fn out_limits(src: &str, limits: Limits) -> String {
    match run_limits(src, limits) {
        Ok(r) => to_text(&r, src),
        Err(e) => e,
    }
}

/// The text output of `src` with the default limits.
pub(super) fn out(src: &str) -> String {
    out_limits(src, Limits::DEFAULT)
}

/// The verdict of the only prove of `src`.
fn verdict(src: &str) -> Verdict {
    let r = run_limits(src, Limits::DEFAULT).unwrap_or_else(|e| panic!("{src}: {e}"));
    assert!(r.error.is_none(), "{src}: {:?}", r.error);
    r.proves
        .first()
        .map(|p| p.verdict.clone())
        .unwrap_or_else(|| panic!("{src}: no prove"))
}

fn id(name: &str) -> Ident {
    Ident::new(name, Span::new(0, 0))
}

/// Each `(program, output)` pair: the output must be exact.
fn outputs(cases: &[(&str, &str)]) {
    for (src, expected) in cases {
        let got = out(src);
        assert_eq!(got, *expected, "\n{src}");
    }
}

// -- The documents' examples ----------------------------------------------------

/// Every example of the design document's section "Proving", the "Every
/// case, or every number" example, and output.md section 3.
#[test]
fn the_design_documents_examples() {
    outputs(&[
        (
            "prove all n in Nat: sum([i for i in 1..n]) = n * (n + 1) / 2\n",
            "prove 1: proved   by induction on n\nevidence: proved",
        ),
        (
            "prove all a, b in Number: (a + b)^2 = a^2 + 2 * a * b + b^2\n",
            "prove 1: proved   by polynomial identity\nevidence: proved",
        ),
        (
            "prove all n in Nat: 2^n > n^2\n",
            "prove 1: refuted  fails at n = 2\nevidence: refuted",
        ),
        (
            "prove all n in Nat: is_prime(n * n + n + 41)\n",
            "prove 1: refuted  fails at n = 40\nevidence: refuted",
        ),
        (
            "prove all n in Nat: n * n != 1225\n",
            "prove 1: unknown  no method applies\nevidence: unknown",
        ),
        (
            "prove all n in Int: n mod 2 = 1 implies n * n mod 2 = 1\n",
            "prove 1: proved   by cases of n mod 2\nevidence: proved",
        ),
        (
            "prove all a, b in Int: a mod 2 = 1 and b mod 2 = 1 implies (a + b) mod 2 = 0\n",
            "prove 1: proved   by cases of a mod 2 and b mod 2\nevidence: proved",
        ),
        (
            "prove all n in Nat: n^2 >= n\n",
            "prove 1: proved   by sign of terms from n = 1\nevidence: proved",
        ),
        (
            "prove all n in Nat: (n * n + n) mod 2 = 0\n",
            "prove 1: proved   by cases of n mod 2\nevidence: proved",
        ),
        (
            "check all n in 1..1000: (n * n + n) mod 2 = 0\n",
            "check 1: true\nevidence: exhaustive, 1000 cases",
        ),
        (
            "prove all n in Int: n mod 2 = 1 implies n * n mod 4 = 1\n",
            "prove 1: proved   by cases of n mod 4\nevidence: proved",
        ),
    ]);
}

/// The JSON form carries the verdict, the method name and the detail
/// (output.md section 6).
#[test]
fn json_records() {
    let cases = [
        (
            "prove all n in 1..3: n > 0\n",
            "\"result\": \"proved\", \"method\": \"cases\", \"detail\": \"by checking 3 cases\"",
        ),
        (
            "prove all x in Number: x + x = 2 * x\n",
            "\"method\": \"identity\", \"detail\": \"by polynomial identity\"",
        ),
        (
            "prove all n in Nat: n * n mod 2 = n mod 2\n",
            "\"method\": \"remainder\", \"detail\": \"by cases of n mod 2\"",
        ),
        (
            "prove all n in Nat: n^2 >= n\n",
            "\"method\": \"signs\", \"detail\": \"by sign of terms from n = 1\"",
        ),
        (
            "prove all n in Nat: sum([i for i in 1..n]) = n * (n + 1) / 2\n",
            "\"method\": \"induction\", \"detail\": \"by induction on n\"",
        ),
        (
            "prove all n in Nat: n < 5\n",
            "\"result\": \"refuted\", \"method\": null, \"detail\": \"fails at n = 5\"",
        ),
        (
            "prove all n in Nat: n * n != 1225\n",
            "\"result\": \"unknown\", \"method\": null, \"detail\": \"no method applies\"",
        ),
        (
            "prove all a, b in Number: a^2 + b^2 >= 2 * a * b\n",
            "\"method\": \"squares\", \"detail\": \"by a sum of squares\"",
        ),
        (
            "prove all a, b, c in Int: (a + b + c) mod 41 = (c + b + a) mod 41\n",
            "\"method\": \"remainder\", \"detail\": \"by coefficients divisible by 41\"",
        ),
        (
            "prove all x in Number: x > 0 implies 2 * x > 0\n",
            "\"method\": \"linear\", \"detail\": \"by linear constraints\"",
        ),
    ];
    for (src, part) in cases {
        let r = run_limits(src, Limits::DEFAULT).unwrap();
        let json = crate::report::to_json(&r, src);
        assert!(json.contains(part), "{src}\n{json}");
    }
}

// -- One row of the methods table each -------------------------------------------

#[test]
fn each_method_of_the_table() {
    // 1. Counterexample search, in each domain's order.
    assert_eq!(
        verdict("prove all n in Nat: n < 20\n"),
        Verdict::Refuted(vec![(id("n"), Value::int(20))])
    );
    assert_eq!(
        verdict("prove all n in Int: n > -10\n"),
        Verdict::Refuted(vec![(id("n"), Value::int(-10))])
    );
    assert_eq!(
        verdict("prove all a in Nat, b in Int: a + b >= 0\n"),
        Verdict::Refuted(vec![(id("a"), Value::int(0)), (id("b"), Value::int(-1))])
    );
    // 2. Every case, with the case count of section 6.7.
    assert_eq!(
        verdict("prove all a in 1..4, b in a..4: a <= b\n"),
        Verdict::Proved(Method::EveryCase {
            cases: Nat::from_u64(4)
        })
    );
    // 3. Polynomial identity.
    assert_eq!(
        verdict("prove all x in Number: x / 3 + x / 6 = x / 2\n"),
        Verdict::Proved(Method::PolynomialIdentity)
    );
    // 4. Cases of a remainder, every variable with its L.
    assert_eq!(
        verdict("prove all a, b in Int: a mod 3 = 1 and b mod 6 = 2 implies (a + b) mod 3 = 0\n"),
        Verdict::Proved(Method::Remainder {
            cases: vec![(id("a"), 3), (id("b"), 6)]
        })
    );
    // 5. Sign of terms, with both starts.
    assert_eq!(
        verdict("prove all n in Int: n^4 + n + 2 >= 2 * n^2\n"),
        Verdict::Proved(Method::Signs {
            from: vec![(id("n"), 1), (id("n"), -2)]
        })
    );
    // 6. Induction.
    assert_eq!(
        verdict("prove all n in Nat: sum([2 * i + 1 for i in 0..n]) = (n + 1)^2\n"),
        Verdict::Proved(Method::Induction { variable: id("n") })
    );
    // None applies.
    assert_eq!(
        verdict("prove all x in Number: x < 10.5\n"),
        Verdict::Unknown
    );
}

/// The counterexample search's orders, as the table lists them.
#[test]
fn the_search_orders() {
    let show = |v: Vec<Value>| -> String {
        let types = crate::types::Types::new();
        v.iter()
            .map(|x| x.answer_text(&types))
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(
        show(super::counter::nat_values()),
        "0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20"
    );
    assert_eq!(
        show(super::counter::int_values()),
        "0 1 -1 2 -2 3 -3 4 -4 5 -5 6 -6 7 -7 8 -8 9 -9 10 -10"
    );
    assert_eq!(
        show(super::counter::number_values()),
        "0 0.5 -0.5 1 -1 1.5 -1.5 2 -2 2.5 -2.5 3 -3 3.5 -3.5 4 -4 4.5 -4.5 5 -5 5.5 -5.5 \
         6 -6 6.5 -6.5 7 -7 7.5 -7.5 8 -8 8.5 -8.5 9 -9 9.5 -9.5 10 -10"
    );
}

// -- The budget -------------------------------------------------------------------

/// The counterexample search stops at a tenth of the step budget, and the
/// next method is tried: the search needs `S - 1` steps after the
/// statement's own step to reach `n = 15`, so a limit of `10 * (S - 1)`
/// finds it and one step less does not (sign of terms then finds no start).
#[test]
fn the_search_uses_a_tenth_of_the_steps() {
    let src = "prove all n in Nat: n < 15\n";
    let big = run_limits(src, Limits::DEFAULT).unwrap();
    assert_eq!(
        to_text(&big, src),
        "prove 1: refuted  fails at n = 15\nevidence: refuted"
    );
    let s = big.steps_used;
    let limit = |steps| Limits {
        steps,
        ..Limits::DEFAULT
    };
    assert_eq!(
        out_limits(src, limit(10 * (s - 1))),
        "prove 1: refuted  fails at n = 15\nevidence: refuted"
    );
    assert_eq!(
        out_limits(src, limit(10 * (s - 1) - 1)),
        "prove 1: unknown  no method applies\nevidence: unknown"
    );
    // A counterexample beyond the share is found by every case, which runs
    // within the rest of the budget.
    assert_eq!(
        out("prove all n in 1..100000: n < 90000\n"),
        "prove 1: refuted  fails at n = 90000\nevidence: refuted"
    );
}

/// After the search's share is used, every other method runs until a
/// hundredth of the step limit is left: every case that passes its size
/// check but reaches that point gives no verdict, and the program goes on.
#[test]
fn out_of_steps_in_prove() {
    let src = "prove all n in 1..5000: n * n >= 0\nanswer 1\n";
    let got = out_limits(
        src,
        Limits {
            steps: 30_000,
            ..Limits::DEFAULT
        },
    );
    assert_eq!(
        got,
        "prove 1: unknown  no method applies\nanswer: 1\nevidence: computed"
    );
    let src = "prove all n in 1..5000: n * n >= 0\n";
    // The size check makes every case not apply, which is no error.
    assert_eq!(
        out_limits(
            src,
            Limits {
                steps: 4_000,
                ..Limits::DEFAULT
            }
        ),
        "prove 1: unknown  no method applies\nevidence: unknown"
    );
}

/// An error raised while the claim is evaluated at a value of its domain
/// stops the program, from any method that evaluates it.
#[test]
fn errors_stop_the_program() {
    for src in [
        "prove all n in Int: 1 / n > -2\n",
        "prove all n in 1..3: 6 / (n - 2) <= 6\n",
        "prove all n in Nat: 6 / (n - 2) <= 6\n",
    ] {
        let got = out(src);
        assert!(
            got.starts_with("error at") && got.contains("division by zero"),
            "{src}\n{got}"
        );
    }
    // Refuted before the value that would raise the error.
    assert_eq!(
        out("prove all n in Nat: n / (n - 3) >= 0\n"),
        "prove 1: refuted  fails at n = 1\nevidence: refuted"
    );
}

// -- Evidence -----------------------------------------------------------------------

#[test]
fn proves_do_not_change_the_evidence_of_an_answer() {
    outputs(&[
        (
            "prove all n in Nat: 2^n > n^2\nanswer 2^10\n",
            "prove 1: refuted  fails at n = 2\nanswer: 1024\nevidence: computed",
        ),
        (
            "prove all n in Nat: n + 0 = n\nanswer find x in 1..3 where x > 2\n",
            "prove 1: proved   by polynomial identity\nanswer: 1 solution\n  x = 3\nevidence: exhaustive, 3 cases",
        ),
        (
            "prove all n in Nat: 2^n > n^2\nprove all n in Nat: n < 3\n",
            "prove 1: refuted  fails at n = 2\nprove 2: refuted  fails at n = 3\nevidence: refuted",
        ),
        (
            "prove all n in Nat: 2^n > n^2\nprove all n in Nat: n * n != 1225\n",
            "prove 1: refuted  fails at n = 2\nprove 2: unknown  no method applies\nevidence: unknown",
        ),
    ]);
}

// -- Decisions where the guide leaves a case open ------------------------------------

/// Each of these is outside the shapes by a decision listed in the module
/// documentation; the claims are true, and the verdict is `unknown`.
#[test]
fn open_cases_do_not_apply() {
    for src in [
        // A percent literal is neither a whole-number nor a decimal literal.
        "prove all x in Number: x * 50% = x / 2\n",
        // An exponent literal likewise.
        "prove all x in Number: x * 1e1 = 10 * x\n",
        // A variable that cancels in D, with a value to check below a start.
        "prove all n, k in Nat: n^2 + k >= n + k\n",
        // A let bound to a fraction in a whole polynomial, with a cube so
        // that no sum of squares applies.
        "let h = 1 / 2\nprove all n in Nat: n^3 + h >= n\n",
        // A dependent finite domain beside Nat.
        "prove all n in Nat, k in 0..n: k <= n\n",
        // A sum under a minus before a bracket holding more than the term.
        "prove all n in Nat: -(sum([i for i in 1..n]) + n) = -(n * (n + 1) / 2) - n\n",
        // A when pattern not written as a plain whole-number literal.
        "define t(n: Nat) gives Number\n  when n is 0.0: 0\n  otherwise: t(n - 1) + n\n\nprove all n in Nat: t(n) = n * (n + 1) / 2\n",
    ] {
        assert_eq!(verdict(src), Verdict::Unknown, "{src}");
    }
}

/// Cases of a remainder gives every variable its cases, whether it occurs in
/// the comparison or not, and a condition may be on any of them.
#[test]
fn remainder_cases_cover_every_variable() {
    assert_eq!(
        verdict("prove all a, b in Int: a * a mod 2 = a mod 2\n"),
        Verdict::Proved(Method::Remainder {
            cases: vec![(id("a"), 2), (id("b"), 2)]
        })
    );
    assert_eq!(
        verdict("prove all a, b in Int: b mod 3 = 2 implies a * a mod 2 = a mod 2\n"),
        Verdict::Proved(Method::Remainder {
            cases: vec![(id("a"), 2), (id("b"), 6)]
        })
    );
}

/// A variable that does not occur takes the first value of its domain when
/// the claim is evaluated at a value; an empty domain has none, and nothing
/// is false there.
#[test]
fn variables_that_do_not_occur() {
    assert_eq!(
        verdict("prove all n in Nat, x in 5..9: n^2 >= n\n"),
        Verdict::Proved(Method::Signs {
            from: vec![(id("n"), 1)]
        })
    );
    assert_eq!(
        verdict("prove all n in Nat, x in 1..0: n^2 >= n\n"),
        Verdict::Proved(Method::Signs {
            from: vec![(id("n"), 1)]
        })
    );
    // A condition on a variable that does not occur in C: outside the
    // symbolic methods, here with nothing else that applies.
    assert_eq!(
        verdict("prove all a, b in Nat: b mod 2 = 0 implies a^2 >= a\n"),
        Verdict::Unknown
    );
}

/// Sign of terms checks the values below its starts in the stated order, and
/// the first false one refutes; induction checks its base cases ascending.
#[test]
fn values_checked_by_computation() {
    // True from -10 to 10 and false only at -11, which lies above the start
    // -12 of the half n < 0: the values -1 down to -11 are checked.
    assert_eq!(
        verdict("prove all n in Int: (n + 11)^2 > 0\n"),
        Verdict::Refuted(vec![(id("n"), Value::int(-11))])
    );
    // Two base cases above the search's values, both false: the lower first.
    let src = "define g(n: Nat) gives Number\n  when n is 0: 0\n  when n is 30: 1\n  when n is 25: 2\n  otherwise: g(n - 1) + 1\n\nprove all n in Nat: g(n) = n\n";
    assert_eq!(
        verdict(src),
        Verdict::Refuted(vec![(id("n"), Value::int(25))])
    );
    // A false step: the counterexample search finds the first false value.
    let src = "define g(n: Nat) gives Number\n  when n is 0: 0\n  when n is 25: 0\n  otherwise: g(n - 1) + 2\n\nprove all n in Nat: g(n) = n\n";
    assert_eq!(
        verdict(src),
        Verdict::Refuted(vec![(id("n"), Value::int(1))])
    );
}

// -- Shapes as written --------------------------------------------------------------

/// Shapes are judged on the claim as written: a piece that would simplify
/// away still puts the claim outside.
#[test]
fn shapes_are_judged_as_written() {
    for src in [
        "prove all x in Number: x + 0 * abs(x) = x\n",
        "prove all n in Nat: n mod 1 + n = n\n",
        "prove all x in Number: x^2 * x^(1 - 1) = x^2\n",
        "prove all n in Nat: (n * n + n) div 1 mod 2 = 0\n",
        "let d = 2 km\nprove all x in Number: x * d = d * x\n",
    ] {
        assert_eq!(verdict(src), Verdict::Unknown, "{src}");
    }
    // Brackets are not a form of their own.
    assert_eq!(
        verdict("prove all x in Number: ((x)) * (2) = x + ((x))\n"),
        Verdict::Proved(Method::PolynomialIdentity)
    );
}

#[test]
fn literal_spellings() {
    use super::shape::{Spelling, spelling};
    assert_eq!(spelling("42"), Spelling::Whole);
    assert_eq!(spelling("1_000"), Spelling::Whole);
    assert_eq!(spelling("0.5"), Spelling::Decimal);
    assert_eq!(spelling("1_0.2_5"), Spelling::Decimal);
    assert_eq!(spelling("6.02e23"), Spelling::Other);
    assert_eq!(spelling("1e3"), Spelling::Other);
    assert_eq!(spelling("15%"), Spelling::Other);
    assert_eq!(spelling(""), Spelling::Other);
    assert_eq!(spelling("_"), Spelling::Other);
}

/// The memory a program charges, with a large step budget, on the meter of
/// version one, which never releases: what the forms charge as they go.
fn memory_of(src: &str) -> u64 {
    memory_with(src, false)
}

/// [`memory_of`], on the meter that releases at the end of each round when
/// `releases`.
fn memory_with(src: &str, releases: bool) -> u64 {
    let limits = Limits {
        steps: 100_000_000,
        ..Limits::DEFAULT
    };
    let units = UnitRegistry::new();
    let mut host = Host::new();
    let program = parse(src, &units.unit_names()).unwrap();
    let checked = check(&program, src, &Scope::new(limits)).unwrap();
    let options = RunOptions {
        releases,
        ..RunOptions::default()
    };
    let (r, stats) = run_with(&checked, &mut host, limits, options);
    assert!(r.error.is_none(), "{}", to_text(&r, src));
    stats.memory
}

/// Guide 6.8, "Budget": the counterexample search and every case charge as
/// `all` does, memory included. Over a finite domain both methods walk every
/// case (the search first, finding nothing, then every case), so `prove`
/// charges exactly twice what `all` charges for the walk; over `Int` the
/// search walks its values like an `all` over them.
#[test]
fn prove_charges_memory_as_all_does() {
    for body in [
        "n >= -20",
        "(a + b + c)^2 mod 2 = (a + b + c) mod 2",
        "a * b + c != 1000",
    ] {
        // What a larger domain adds, which leaves out what the statement
        // itself charges once.
        let vars = if body.contains('a') { "a, b, c" } else { "n" };
        let grows = |form: &str| {
            memory_of(&format!("{form} all {vars} in -20..20: {body}"))
                - memory_of(&format!("{form} all {vars} in -10..10: {body}"))
        };
        let all = grows("check");
        assert!(all > 0, "{body}");
        assert_eq!(grows("prove"), 2 * all, "{body}");
    }
    // Over `Int` the search gives the values -10..10 in another order; the
    // memory of each case is the same.
    let all = memory_of("check all a, b in -10..10: (a + b)^2 >= 0");
    let prove = memory_of("prove all a, b in Int: (a + b)^2 >= 0 or a = 9");
    // They differ only by the domain the `check` builds once (64 bytes).
    assert_eq!(all - prove, 64, "{prove} {all}");
    // With releases, each case is released when the next begins: a larger
    // domain adds nothing to either.
    for form in ["check", "prove"] {
        let at = |r: &str| {
            memory_with(
                &format!("{form} all a, b, c in {r}: a * b + c != 1000"),
                true,
            )
        };
        assert_eq!(at("-20..20"), at("-10..10"), "{form}");
    }
}

#[test]
fn eliminating_integer_constraints() {
    for claim in [
        "all x, y in Int: x < y implies x + 1 <= y",
        "all x, y in Int: 2 * x + y <= 7 and y >= 2 implies x <= 2",
        "all x, y in Nat: x + y <= 4 implies y <= 4",
        "all x, y in Int: x <= y and y <= x implies x = y",
    ] {
        assert_eq!(
            verdict(&format!("prove {claim}\n")),
            Verdict::Proved(Method::Linear)
        );
    }
    for claim in [
        "all x, y in Number: x < y implies x + 1 <= y",
        "all x, y in Int: x < y implies x + 2 <= y",
        "all x, y in Int: x + y <= 4 implies y <= 4",
        "all x in Int: x > 5000 implies x >= 5002",
    ] {
        assert!(!matches!(
            verdict(&format!("prove {claim}\n")),
            Verdict::Proved(_)
        ));
    }
}

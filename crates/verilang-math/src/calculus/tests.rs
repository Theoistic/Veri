//! Derivatives against a reference set and against exact difference quotients.

use verilang_core::budget::{Budget, Limits};
use verilang_core::formula::{
    ExactValue, Formula, FormulaError, Symbol, compare_eq, exact_value, formula_text, with_symbol,
};
use verilang_core::num::{Int, Rat};
use verilang_core::testkit::{Rng, property};
use verilang_core::truth::Truth;

use super::derivative;
use crate::algebra::tests::f;

fn budget() -> Budget {
    Budget::new(Limits::DEFAULT)
}

fn x() -> Symbol {
    Symbol::new("x")
}

fn d(text: &str) -> Formula {
    derivative(&f(text), &x(), &mut budget()).unwrap()
}

fn printed(text: &str) -> String {
    formula_text(&d(text), &mut budget()).unwrap()
}

#[test]
fn the_documents_and_the_corpus() {
    let cases = [
        ("x * (10 - x)", "-2 * x + 10"),
        ("(2 * x + 1)^3", "24 * x^2 + 24 * x + 6"),
        ("7", "0"),
        ("log(x)", "1 / x"),
        ("x^-2", "-2 / x^3"),
        ("a^2 + x", "1"),
        ("x^3", "3 * x^2"),
        ("(x + 1) * (x - 1)", "2 * x"),
        ("x / (x + 1)", "1 / (x^2 + 2 * x + 1)"),
        ("1 / x", "-1 / x^2"),
        ("sin(x)", "cos(x)"),
        ("x^2 + 3 * x + 5", "2 * x + 3"),
        ("a * x^2", "2 * a * x"),
        ("x^2", "2 * x"),
    ];
    for (input, want) in cases {
        assert_eq!(printed(input), want, "{input}");
    }
}

/// The derivative equals the reference as a function (`compare_eq` is `True`).
#[test]
fn the_reference_set() {
    let cases = [
        ("cos(x)", "-sin(x)"),
        ("exp(x)", "exp(x)"),
        ("exp(x^2)", "2 * x * exp(x^2)"),
        ("sin(3 * x)", "3 * cos(3 * x)"),
        ("log(x^2 + 1)", "2 * x / (x^2 + 1)"),
        ("sqrt(x)", "1 / (2 * sqrt(x))"),
        ("sqrt(x^2 + 1)", "x / sqrt(x^2 + 1)"),
        ("x^(1 / 2)", "1 / 2 * x^(-1 / 2)"),
        ("x^0 + x", "1"),
        ("2^x", "2^x * log(2)"),
        ("x^x", "x^x * (log(x) + 1)"),
        ("x^a", "a * x^(a - 1)"),
        ("abs(x)", "x / abs(x)"),
        ("sin(x) * cos(x)", "cos(x)^2 - sin(x)^2"),
        ("sin(x) / x", "(x * cos(x) - sin(x)) / x^2"),
        ("exp(sin(x))", "cos(x) * exp(sin(x))"),
        ("a * b + c", "0"),
        ("-x", "-1"),
        ("x - a * x", "1 - a"),
    ];
    for (input, want) in cases {
        let got = d(input);
        let truth = compare_eq(&got, &f(want), &mut budget()).unwrap();
        assert_eq!(truth, Truth::True, "{input}: got {got}");
    }
}

fn rat(rng: &mut Rng, lim: i64, den: i64) -> Rat {
    Rat::new(
        Int::from_i64(rng.range_i64(-lim, lim)),
        Int::from_i64(rng.range_i64(1, den)),
    )
    .unwrap()
}

/// A random formula in `x` built from numbers, `x`, `+`, `-`, `*`, `/` and whole powers.
fn random_formula(rng: &mut Rng, depth: u32, rational: bool) -> Formula {
    if depth == 0 || rng.chance(1, 4) {
        return if rng.chance(1, 2) {
            Formula::symbol(x())
        } else {
            Formula::num(rat(rng, 5, 3))
        };
    }
    let a = random_formula(rng, depth - 1, rational);
    match rng.below(if rational { 6 } else { 5 }) {
        0 => Formula::plus(a, random_formula(rng, depth - 1, rational)),
        1 => Formula::minus(a, random_formula(rng, depth - 1, rational)),
        2 => Formula::times(a, random_formula(rng, depth - 1, rational)),
        3 => Formula::negate(a),
        4 => Formula::pow(
            a,
            Formula::int(if rational {
                rng.range_i64(-2, 3)
            } else {
                rng.range_i64(0, 2)
            }),
        ),
        _ => Formula::over(a, random_formula(rng, depth - 1, rational)),
    }
}

fn at(g: &Formula, p: &Rat) -> Result<Rat, FormulaError> {
    let v = with_symbol(g, &x(), &Formula::num(p.clone()), &mut budget())?;
    match exact_value(&v, &mut budget())? {
        ExactValue::Rat(r) => Ok(r),
        ExactValue::Real(_) => Err(FormulaError::Internal),
    }
}

/// The central difference quotient `(g(p + h) - g(p - h)) / 2h`.
fn quotient(g: &Formula, p: &Rat, h: &Rat) -> Result<Rat, FormulaError> {
    let up = at(g, &(p + h))?;
    let down = at(g, &(p - h))?;
    Ok((&up - &down).checked_div(&(h * &Rat::from_i64(2)))?)
}

/// For a polynomial of degree 4 or less the central quotient is `g'(p) + c h^2` exactly, so
/// `(4 Q(h / 2) - Q(h)) / 3` is `g'(p)` exactly.
#[test]
fn polynomials_against_exact_difference_quotients() {
    property("polynomial derivative", 0xD1_0001, 300, |rng| {
        let g = random_formula(rng, 3, false);
        let Ok(Some(rf)) = verilang_core::formula::RatFun::from_formula(&g, &mut budget()) else {
            return Ok(());
        };
        let Some(poly) = rf.as_poly(&mut budget()).unwrap() else {
            return Ok(());
        };
        if poly.degree_in(&x()) > 4 {
            return Ok(());
        }
        let dg = derivative(&g, &x(), &mut budget()).map_err(|e| format!("{e:?}"))?;
        for _ in 0..3 {
            let p = rat(rng, 10, 4);
            let h = Rat::new(Int::from_i64(1), Int::from_i64(rng.range_i64(1, 50))).unwrap();
            let half = h.checked_div(&Rat::from_i64(2)).unwrap();
            let q1 = quotient(&g, &p, &h).unwrap();
            let q2 = quotient(&g, &p, &half).unwrap();
            let extrapolated = (&(&q2 * &Rat::from_i64(4)) - &q1)
                .checked_div(&Rat::from_i64(3))
                .unwrap();
            let exact = at(&dg, &p).unwrap();
            if exact != extrapolated {
                return Err(format!("{g}: d = {dg}, at {p}: {exact} vs {extrapolated}"));
            }
        }
        Ok(())
    });
}

/// For fractions of polynomials: `|Q(h) - g'(p)| <= 1/1000` at `h = 10^-6`, at points where
/// the formula and its derivative are defined and the quotient is too.
#[test]
fn fractions_against_difference_quotients() {
    let bound = Rat::new(Int::from_i64(1), Int::from_i64(1000)).unwrap();
    let h = Rat::new(Int::from_i64(1), Int::from_i64(1_000_000)).unwrap();
    property("fraction derivative", 0xD1_0002, 300, |rng| {
        let g = random_formula(rng, 3, true);
        let dg = derivative(&g, &x(), &mut budget()).map_err(|e| format!("{e:?}"))?;
        for _ in 0..3 {
            let p = rat(rng, 10, 4);
            // Keep away from poles: the value must exist at p and nearby, and be moderate.
            let (Ok(exact), Ok(q)) = (at(&dg, &p), quotient(&g, &p, &h)) else {
                continue;
            };
            let near = [
                &p + &Rat::new(Int::from_i64(1), Int::from_i64(100)).unwrap(),
                &p - &Rat::new(Int::from_i64(1), Int::from_i64(100)).unwrap(),
            ];
            if near.iter().any(|n| at(&g, n).is_err()) {
                continue;
            }
            if exact.abs() > Rat::from_i64(1000) {
                continue;
            }
            if (&q - &exact).abs() > bound {
                return Err(format!("{g}: d = {dg}, at {p}: {exact} vs {q}"));
            }
        }
        Ok(())
    });
}

#[test]
fn a_deep_formula_does_not_overflow() {
    let mut g = Formula::symbol(x());
    for i in 0..100_000 {
        g = if i % 2 == 0 {
            Formula::plus(g, Formula::symbol(x()))
        } else {
            Formula::negate(g)
        };
    }
    let out = derivative(&g, &x(), &mut budget()).unwrap();
    drop(out);
}

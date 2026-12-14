//! Unknown under a square root: square, solve the resulting polynomial, and let the
//! substitution check remove false roots.
//!
//! Table row "Unknown under a square root | … | As for the resulting polynomial | Algebra". This method
//! takes one square root: every `sqrt(S)` (or power `S^(k / 2)` with `k` odd) whose argument
//! holds the unknown has the same argument `S`, a polynomial in the unknown alone with numeric
//! coefficients and no root inside. Two different roots, or a root inside a root, are nested and
//! mixed roots. `isolate` handles chains and sums or differences of two roots.
//!
//! The method writes `t` for `sqrt(S)`, so `lhs - rhs` is a fraction `N(x, t) / D(x, t)`. Where
//! the equation is defined, `t^2 = S`, so `N = P + Q t` with `P` and `Q` polynomials in `x`
//! (even powers of `t` become powers of `S`). A solution has `P = -Q t`, hence
//! `P^2 - Q^2 S = 0`; when `Q` is zero the equation is `P = 0` itself. The roots of that
//! polynomial are the candidates, less those that make a written denominator zero. The roots
//! squaring added are not removed here: the interpreter's substitution check rejects them and lists them,
//! as the design document's `sqrt(x + 3) = x - 3` example shows (`(x = 1 rejected)`).
//!
//! Completeness is that of the resulting polynomial: `Complete` for degree 2 or less. A higher
//! degree, or a resulting polynomial that is zero (as for `sqrt(x^2) = x`, solved by an interval),
//! is `unknown`.

use crate::budget::Budget;
use crate::engine::{Relation, SolveOutcome};
use crate::formula::{ExactValue, Formula, Func, Kind, RatFun, Symbol};
use crate::num::Int;

use super::{
    Fail, R, Roots, complete_values, difference, fold, mentions, poly_roots, rational_value,
    remake, round, split_root, undefined_at,
};

/// The name of the symbol that stands for the square root; no program symbol has a `(`.
const ROOT: &str = "sqrt(·)";

/// Solves `lhs = rhs` (constants folded) for `x`; `rel` is the relation as written.
pub(super) fn solve(
    lhs: &Formula,
    rhs: &Formula,
    rel: &Relation,
    x: &Symbol,
    budget: &mut Budget,
) -> R<SolveOutcome> {
    let t = Symbol::new(ROOT);
    let mut radicand: Option<RatFun> = None;
    let l = replace_roots(lhs, x, &t, &mut radicand, budget)?;
    let r = replace_roots(rhs, x, &t, &mut radicand, budget)?;
    let Some(s) = radicand else {
        return Err(Fail::NoMethod);
    };
    let Some(s) = s.as_poly(budget)? else {
        return Err(Fail::NoMethod);
    };
    if s.symbols().iter().any(|v| v != x) {
        return Err(Fail::NoMethod);
    }
    let Some(f) = difference(&l, &r, budget)? else {
        return Err(Fail::NoMethod);
    };
    let (p, q) = split_root(f.numerator(), &t, &s, budget)?;
    let resulting = if q.is_zero() {
        p
    } else {
        let p2 = p.mul(&p, budget)?;
        let q2s = q.mul(&q, budget)?.mul(&s, budget)?;
        p2.sub(&q2s, budget)?
    };
    match poly_roots(&resulting, x, budget)? {
        Roots::Every => Err(Fail::NoMethod),
        Roots::Values(values) => {
            let mut kept: Vec<ExactValue> = Vec::new();
            for v in values {
                round(budget)?;
                if !undefined_at(rel, x, &v, budget)? {
                    kept.push(v);
                }
            }
            Ok(complete_values(x, &kept))
        }
    }
}

/// `f` with each square root of a formula in `x` replaced by `t` (and `S^(k / 2)` by `t^k`),
/// checking that every such root has the one argument `S`, recorded in `radicand`, and that no
/// root lies inside another.
fn replace_roots(
    f: &Formula,
    x: &Symbol,
    t: &Symbol,
    radicand: &mut Option<RatFun>,
    budget: &mut Budget,
) -> R<Formula> {
    fold(f, budget, |node, kids: Vec<Formula>, budget| {
        let (arg, power) = match node.kind() {
            Kind::Call(Func::Sqrt, a) => (Some(a), Some(Int::one())),
            Kind::Pow(a, e) => match rational_value(e, budget)? {
                Some(r) if !r.is_whole() && r.denom() == &Int::from_i64(2) => {
                    (Some(a), Some(r.numer().clone()))
                }
                _ => (None, None),
            },
            _ => (None, None),
        };
        if let (Some(a), Some(k)) = (arg, power)
            && mentions(a, x, budget)?
        {
            if mentions(a, t, budget)? || has_root(a, budget)? {
                return Err(Fail::NoMethod);
            }
            let Some(s) = RatFun::from_formula(a, budget)? else {
                return Err(Fail::NoMethod);
            };
            match radicand {
                Some(old) => {
                    if !old.equals(&s, budget)? {
                        return Err(Fail::NoMethod);
                    }
                }
                None => *radicand = Some(s),
            }
            let ts = Formula::symbol(t.clone());
            return Ok(if k.is_one() {
                ts
            } else {
                Formula::pow(ts, Formula::num(crate::num::Rat::from_int(k)))
            });
        }
        remake(node, kids)
    })
}

/// Whether a formula holds a square root or a fractional power anywhere.
fn has_root(f: &Formula, budget: &mut Budget) -> R<bool> {
    fold(f, budget, |node, kids: Vec<bool>, budget| {
        let own = match node.kind() {
            Kind::Call(Func::Sqrt, _) => true,
            Kind::Pow(_, e) => !matches!(rational_value(e, budget)?, Some(r) if r.is_whole()),
            _ => false,
        };
        Ok(own || kids.into_iter().any(|k| k))
    })
}

// Invert a chain of isolated real radicals, or square twice to clear
// sqrt(U) +/- sqrt(V) = k. Clearing produces a superset, so the evaluator
// must still check every candidate against the original equation.
pub(super) fn isolate(lhs: &Formula, rhs: &Formula, x: &Symbol, b: &mut Budget) -> R<SolveOutcome> {
    use crate::num::Rat;
    let (mut term, mut target) = if let Some(k) = rational_value(rhs, b)? {
        (lhs, k)
    } else if let Some(k) = rational_value(lhs, b)? {
        (rhs, k)
    } else {
        return Err(Fail::NoMethod);
    };
    let mut isolated = false;
    loop {
        round(b)?;
        let (inner, index) = match term.kind() {
            Kind::Call(Func::Sqrt, a) => {
                if target.is_negative() {
                    return Ok(super::complete_none());
                }
                (a, 2)
            }
            Kind::Pow(a, e)
                if rational_value(e, b)?
                    .is_some_and(|r| r.numer().is_one() && r.denom().to_u64() == Some(3)) =>
            {
                (a, 3)
            }
            _ => break,
        };
        let power = target
            .pow(&Rat::from_i64(index), b.limits().number_digits)
            .map_err(|_| Fail::NoMethod)?;
        b.charge_other_op(&[&target, &power])?;
        target = power;
        term = inner;
        isolated = true;
    }
    let k = Formula::num(target);
    let reduced = if let Kind::Add(a, c) | Kind::Sub(a, c) = term.kind()
        && let (Kind::Call(Func::Sqrt, u), Kind::Call(Func::Sqrt, v)) = (a.kind(), c.kind())
    {
        let uv = Formula::times(Formula::int(4), Formula::times(u.clone(), v.clone()));
        let delta = Formula::minus(
            Formula::pow(k, Formula::int(2)),
            Formula::plus(u.clone(), v.clone()),
        );
        difference(&Formula::pow(delta, Formula::int(2)), &uv, b)?
    } else if isolated {
        difference(term, &k, b)?
    } else {
        return Err(Fail::NoMethod);
    };
    let p = reduced
        .ok_or(Fail::NoMethod)?
        .as_poly(b)?
        .ok_or(Fail::NoMethod)?;
    if p.is_zero() || p.symbols().iter().any(|s| s != x) {
        return Err(Fail::NoMethod);
    }
    super::classify::polynomial(&p, &crate::formula::Poly::constant(Rat::one()), x, b)
}

//! Absolute values: split into cases at each point where an absolute value changes sign.
//!
//! Table row "Absolute values | … | Always | Algebra". Each `abs(A)` whose argument holds the
//! unknown has an argument `A` that is a fraction of polynomials in the unknown alone, with no
//! absolute value or root inside; at most [`MAX_ABS`] different arguments. For every choice of
//! signs `s_i` (the cases), each `abs(A_i)` is replaced by `s_i A_i`, and the case equation,
//! which then has no absolute value, is solved by clearing denominators
//! ([`super::cleared_roots`]); above degree 2 a case whose Sturm count shows roots not found
//! exactly makes the outcome `Partial` (`unknown` when nothing is found). A root is kept for the
//! case only when every `s_i A_i` is at least zero there, that is when it lies in the region
//! of the case; a root outside its case is not a solution of the equation, and the method
//! discards it itself, as it discards a value that makes a denominator zero. The cases cover
//! every value of the unknown, so the outcome is `Complete`.
//!
//! When a case equation holds for every value (as in `abs(x) = x`, solved by `x >= 0`), the
//! answer would be an interval of an equation, which `Candidate` cannot carry: `unknown`. So
//! is a case with symbols around the unknown.

use crate::budget::Budget;
use crate::engine::{Relation, SolveOutcome};
use crate::formula::{ExactValue, Formula, Func, Kind, RatFun, Symbol};

use super::{
    Fail, R, cleared_roots, complete_values, fold, mentions, remake, round, sort_distinct, value_at,
};

/// The most different absolute values in one equation: `2^3` cases.
pub(super) const MAX_ABS: usize = 3;

/// Solves `lhs = rhs` (constants folded) for `x`; `rel` is the relation as written.
pub(super) fn solve(
    lhs: &Formula,
    rhs: &Formula,
    rel: &Relation,
    x: &Symbol,
    budget: &mut Budget,
) -> R<SolveOutcome> {
    let mut args: Vec<(RatFun, Formula)> = Vec::new();
    collect(lhs, x, &mut args, budget)?;
    collect(rhs, x, &mut args, budget)?;
    if args.is_empty() || args.len() > MAX_ABS {
        return Err(Fail::NoMethod);
    }
    let cases: u32 = 1 << args.len();
    let mut found: Vec<ExactValue> = Vec::new();
    let mut every = true;
    for case in 0..cases {
        round(budget)?;
        let signs: Vec<bool> = (0..args.len()).map(|i| case & (1 << i) == 0).collect();
        let l = replace(lhs, x, &args, &signs, budget)?;
        let r = replace(rhs, x, &args, &signs, budget)?;
        let Some((values, all)) = cleared_roots(&l, &r, rel, x, budget)? else {
            return Err(Fail::NoMethod);
        };
        every &= all;
        for v in values {
            round(budget)?;
            if in_case(&v, x, &args, &signs, budget)? {
                found.push(v);
            }
        }
    }
    sort_distinct(&mut found, budget)?;
    let mut out = complete_values(x, &found);
    if !every {
        if found.is_empty() {
            return Err(Fail::NoMethod);
        }
        out.completeness = crate::engine::Completeness::Partial;
    }
    Ok(out)
}

/// Records the argument of each `abs` that holds `x`, once per distinct fraction.
pub(super) fn collect(
    f: &Formula,
    x: &Symbol,
    args: &mut Vec<(RatFun, Formula)>,
    budget: &mut Budget,
) -> R<()> {
    let mut stack = vec![f];
    while let Some(node) = stack.pop() {
        round(budget)?;
        if let Kind::Call(Func::Abs, a) = node.kind()
            && mentions(a, x, budget)?
        {
            if has_abs_or_root(a, budget)? {
                return Err(Fail::NoMethod);
            }
            let Some(q) = RatFun::from_formula(a, budget)? else {
                return Err(Fail::NoMethod);
            };
            if q.numerator().symbols().iter().any(|s| s != x)
                || q.denominator().symbols().iter().any(|s| s != x)
            {
                return Err(Fail::NoMethod);
            }
            let mut known = false;
            for (old, _) in args.iter() {
                if old.equals(&q, budget)? {
                    known = true;
                    break;
                }
            }
            if !known {
                args.push((q, a.clone()));
            }
            continue;
        }
        let (a, b) = super::children(node);
        stack.extend(a);
        stack.extend(b);
    }
    Ok(())
}

/// Whether a formula holds an absolute value, a square root or a fractional power.
fn has_abs_or_root(f: &Formula, budget: &mut Budget) -> R<bool> {
    fold(f, budget, |node, kids: Vec<bool>, budget| {
        let own = match node.kind() {
            Kind::Call(Func::Abs | Func::Sqrt, _) => true,
            Kind::Pow(_, e) => {
                !matches!(super::rational_value(e, budget)?, Some(r) if r.is_whole())
            }
            _ => false,
        };
        Ok(own || kids.into_iter().any(|k| k))
    })
}

/// `f` with each `abs(A_i)` that holds `x` replaced by `A_i` (sign `true`) or `-A_i`.
pub(super) fn replace(
    f: &Formula,
    x: &Symbol,
    args: &[(RatFun, Formula)],
    signs: &[bool],
    budget: &mut Budget,
) -> R<Formula> {
    fold(f, budget, |node, kids: Vec<Formula>, budget| {
        if let Kind::Call(Func::Abs, a) = node.kind()
            && mentions(a, x, budget)?
        {
            let Some(q) = RatFun::from_formula(a, budget)? else {
                return Err(Fail::NoMethod);
            };
            for ((old, _), plus) in args.iter().zip(signs) {
                if old.equals(&q, budget)? {
                    return Ok(if *plus {
                        a.clone()
                    } else {
                        Formula::negate(a.clone())
                    });
                }
            }
            return Err(Fail::NoMethod);
        }
        remake(node, kids)
    })
}

/// Whether every `s_i A_i` is at least zero at `v`. A value where some `A_i` cannot be
/// computed exactly is kept, so that the interpreter decides.
fn in_case(
    v: &ExactValue,
    x: &Symbol,
    args: &[(RatFun, Formula)],
    signs: &[bool],
    budget: &mut Budget,
) -> R<bool> {
    for ((_, a), plus) in args.iter().zip(signs) {
        round(budget)?;
        let Some(value) = value_at(a, x, v, budget)? else {
            continue;
        };
        let sign = value.signum();
        if (*plus && sign < 0) || (!*plus && sign > 0) {
            return Ok(false);
        }
    }
    Ok(true)
}

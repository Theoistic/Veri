//! Linear or quadratic inequality: solve the matching equation, then test each interval between
//! its roots.
//!
//! Table row "Linear or quadratic inequality | … | Always; the answer is a set of intervals |
//! A1". `lhs - rhs` must be a polynomial in the unknown alone, numeric coefficients, degree 2 or
//! less (no unknown in a denominator: a rational inequality is not in the table). Its distinct
//! real roots `r1 < … < rk` (k <= 2) split the line into the gaps before, between and after
//! them. The polynomial has one sign on each gap, read at one rational point inside it (below
//! `r1`: `floor(r1) - 1`; above `rk`: `floor(rk) + 1`; between: a fraction strictly between,
//! [`rational_between`]); at a root it is zero, so the root belongs to the answer exactly when
//! the relation is `<=` or `>=`. Consecutive parts that belong are merged into intervals, each
//! end closed when its root belongs. A degree-0 polynomial gives every value or none.
//!
//! The answer is `Complete`: the roots are all the points where the sign can change, so no
//! endpoint is missing. Symbols around the unknown, or a higher degree, are `unknown`.

use std::cmp::Ordering;

use verilang_core::budget::Budget;
use verilang_core::engine::{Candidate, Completeness, SolveOutcome};
use verilang_core::formula::{Bound, ExactValue, Interval, Poly, Rel, Symbol, rational_between};
use verilang_core::num::{Int, Rat};

use super::{Fail, R, Roots, eval_at, poly_roots, round};

/// Solves `p rel 0` for `x`, `p` a polynomial.
pub(super) fn solve(p: &Poly, rel: Rel, x: &Symbol, budget: &mut Budget) -> R<SolveOutcome> {
    if rel == Rel::Eq {
        return Err(Fail::NoMethod);
    }
    let roots = match poly_roots(p, x, budget)? {
        // The zero polynomial: `0 rel 0`.
        Roots::Every => {
            return Ok(answer(if rel.holds(Ordering::Equal) {
                vec![every()]
            } else {
                Vec::new()
            }));
        }
        Roots::Values(v) => v,
    };
    // Parts in order: gap 0, root 0, gap 1, root 1, …, gap k.
    let mut belongs: Vec<bool> = Vec::new();
    let k = roots.len();
    for gap in 0..=k {
        round(budget)?;
        let sample = sample(&roots, gap, budget)?;
        let value = eval_at(p, x, &sample, budget)?;
        belongs.push(rel.holds(value.signum().cmp(&0)));
        if gap < k {
            belongs.push(rel.holds(Ordering::Equal));
        }
    }
    let mut intervals: Vec<Candidate> = Vec::new();
    let mut start: Option<usize> = None;
    let last = belongs.len().saturating_sub(1);
    for (i, b) in belongs.iter().enumerate() {
        round(budget)?;
        if *b && start.is_none() {
            start = Some(i);
        }
        let ends_here = *b && (i == last || !belongs.get(i + 1).copied().unwrap_or(false));
        if ends_here && let Some(s) = start.take() {
            intervals.push(Candidate::Interval(Interval {
                low: low_end(&roots, s)?,
                high: high_end(&roots, i, last)?,
            }));
        }
    }
    Ok(answer(intervals))
}

/// The complete outcome with these intervals.
fn answer(candidates: Vec<Candidate>) -> SolveOutcome {
    SolveOutcome {
        candidates,
        completeness: Completeness::Complete,
    }
}

/// Every value: an interval with no ends.
fn every() -> Candidate {
    Candidate::Interval(Interval {
        low: None,
        high: None,
    })
}

/// A rational point inside gap `gap` (before root `gap`, after root `gap - 1`).
fn sample(roots: &[ExactValue], gap: usize, budget: &mut Budget) -> R<Rat> {
    let before = gap.checked_sub(1).and_then(|i| roots.get(i));
    let after = roots.get(gap);
    Ok(match (before, after) {
        (None, None) => Rat::zero(),
        (None, Some(a)) => Rat::from_int(&a.floor()? - &Int::one()),
        (Some(b), None) => Rat::from_int(&b.floor()? + &Int::one()),
        (Some(b), Some(a)) => rational_between(b, a, budget)?,
    })
}

/// The lower end of an interval whose first part is part `i`: none for gap 0; the root itself,
/// closed, for a root; the root before, open, for a later gap.
fn low_end(roots: &[ExactValue], i: usize) -> R<Option<Bound>> {
    if i == 0 {
        return Ok(None);
    }
    let root = roots.get((i - 1) / 2).ok_or(Fail::NoMethod)?;
    Ok(Some(Bound {
        value: root.clone(),
        closed: i % 2 == 1,
    }))
}

/// The upper end of an interval whose last part is part `i` of `0..=last`.
fn high_end(roots: &[ExactValue], i: usize, last: usize) -> R<Option<Bound>> {
    if i == last {
        return Ok(None);
    }
    let root = roots.get(i / 2).ok_or(Fail::NoMethod)?;
    Ok(Some(Bound {
        value: root.clone(),
        closed: i % 2 == 1,
    }))
}

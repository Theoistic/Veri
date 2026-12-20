//! Inequality in one unknown: solve the matching equation, then test each interval between the
//! break points.
//!
//! Table row "Inequality in one unknown | … | When every break point is found exactly …".
//! [`solve`] takes a polynomial in the unknown alone, numeric coefficients, degree 2 or less;
//! [`cases`] takes the rest (denominators, absolute values, higher degrees). Its distinct
//! real roots `r1 < … < rk` (k <= 2) split the line into the gaps before, between and after
//! them. The polynomial has one sign on each gap, read at one rational point inside it (below
//! `r1`: `floor(r1) - 1`; above `rk`: `floor(rk) + 1`; between: a fraction strictly between,
//! [`rational_between`]); at a root it is zero, so the root belongs to the answer exactly when
//! the relation is `<=` or `>=`. Consecutive parts that belong are merged into intervals, each
//! end closed when its root belongs. A degree-0 polynomial gives every value or none.
//!
//! The answer is `Complete`: the roots are all the points where the sign can change, so no
//! endpoint is missing. Symbols around the unknown are `unknown`.

use std::cmp::Ordering;

use crate::budget::Budget;
use crate::engine::{Candidate, Completeness, SolveOutcome};
use crate::formula::{
    Bound, ExactValue, Formula, Interval, Kind, Poly, RatFun, Rel, Symbol, rational_between,
};
use crate::num::{Int, Rat};

use super::{
    Fail, R, Roots, absolute, children, difference, eval_at, mentions, poly_roots, rational_value,
    real_roots, round, sort_distinct, value_at, zero_denominator_at,
};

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
    Ok(answer(merge(&roots, &belongs, budget)?))
}

/// Consecutive parts (gap 0, point 0, gap 1, …) that belong, merged into intervals.
fn merge(roots: &[ExactValue], belongs: &[bool], budget: &mut Budget) -> R<Vec<Candidate>> {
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
                low: low_end(roots, s)?,
                high: high_end(roots, i, last)?,
            }));
        }
    }
    Ok(intervals)
}

/// Solves `lhs rel rhs` (constants folded) for `x` when the unknown is in a denominator or an
/// absolute value, or `lhs - rhs` is a polynomial above degree 2: the same method with more
/// break points. They are the zeros and poles of every absolute value's argument (where it
/// changes sign), the zeros of every written divisor, and the real roots of the matching
/// equation, all found in every case of signs of the absolute values ([`absolute`]); every
/// polynomial whose roots these are must be in `x` alone and have all its real roots found
/// exactly (the Sturm count), or the method does not apply. Between two consecutive break
/// points every absolute value keeps its sign and every divisor is defined and non-zero, so
/// `lhs - rhs` is one fraction of polynomials there, continuous and without zeros: the
/// relation holds on all of the gap or nowhere in it. It is tested at one point of each gap
/// and at each break point itself, exactly, a point where a denominator is zero not
/// belonging; consecutive parts that belong are merged as above.
pub(super) fn cases(
    lhs: &Formula,
    rhs: &Formula,
    rel: Rel,
    x: &Symbol,
    budget: &mut Budget,
) -> R<SolveOutcome> {
    if rel == Rel::Eq {
        return Err(Fail::NoMethod);
    }
    let mut args = Vec::new();
    absolute::collect(lhs, x, &mut args, budget)?;
    absolute::collect(rhs, x, &mut args, budget)?;
    if args.len() > absolute::MAX_ABS {
        return Err(Fail::NoMethod);
    }
    let mut points: Vec<ExactValue> = Vec::new();
    for (a, _) in &args {
        let a = a.canonical(budget)?;
        all_roots(a.numerator(), x, &mut points, budget)?;
        all_roots(a.denominator(), x, &mut points, budget)?;
    }
    for case in 0..(1u32 << args.len()) {
        round(budget)?;
        let signs: Vec<bool> = (0..args.len()).map(|i| case & (1 << i) == 0).collect();
        let l = absolute::replace(lhs, x, &args, &signs, budget)?;
        let r = absolute::replace(rhs, x, &args, &signs, budget)?;
        for side in [&l, &r] {
            divisor_zeros(side, x, &mut points, budget)?;
        }
        let f = difference(&l, &r, budget)?
            .ok_or(Fail::NoMethod)?
            .canonical(budget)?;
        all_roots(f.numerator(), x, &mut points, budget)?;
        all_roots(f.denominator(), x, &mut points, budget)?;
    }
    sort_distinct(&mut points, budget)?;
    let mut belongs: Vec<bool> = Vec::new();
    for gap in 0..=points.len() {
        round(budget)?;
        let inside = ExactValue::Rat(sample(&points, gap, budget)?);
        belongs.push(holds_at(lhs, rhs, rel, x, &inside, budget)?);
        if let Some(p) = points.get(gap) {
            belongs.push(holds_at(lhs, rhs, rel, x, p, budget)?);
        }
    }
    Ok(answer(merge(&points, &belongs, budget)?))
}

/// Adds the real roots of `p` to `points`; [`Fail::NoMethod`] unless they are all found
/// exactly. The zero polynomial adds none.
fn all_roots(p: &Poly, x: &Symbol, points: &mut Vec<ExactValue>, budget: &mut Budget) -> R<()> {
    match real_roots(p, x, budget)? {
        (Roots::Every, _) => Ok(()),
        (Roots::Values(v), true) => {
            points.extend(v);
            Ok(())
        }
        (Roots::Values(_), false) => Err(Fail::NoMethod),
    }
}

/// Adds the zeros, and the poles, of every divisor written in `f` that holds `x`.
fn divisor_zeros(
    f: &Formula,
    x: &Symbol,
    points: &mut Vec<ExactValue>,
    budget: &mut Budget,
) -> R<()> {
    let mut stack = vec![f];
    while let Some(node) = stack.pop() {
        round(budget)?;
        let divisor = match node.kind() {
            Kind::Div(_, d) => Some(d),
            Kind::Pow(base, e) => match rational_value(e, budget)? {
                Some(r) if r.is_negative() => Some(base),
                _ => None,
            },
            _ => None,
        };
        if let Some(d) = divisor
            && mentions(d, x, budget)?
        {
            let q = RatFun::from_formula(d, budget)?
                .ok_or(Fail::NoMethod)?
                .canonical(budget)?;
            all_roots(q.numerator(), x, points, budget)?;
            all_roots(q.denominator(), x, points, budget)?;
        }
        let (a, b) = children(node);
        stack.extend(a);
        stack.extend(b);
    }
    Ok(())
}

/// Whether `lhs rel rhs` holds with `x` at `v`, exactly: false where a written denominator is
/// zero; [`Fail::NoMethod`] when a side has no value there that can be computed exactly.
fn holds_at(
    lhs: &Formula,
    rhs: &Formula,
    rel: Rel,
    x: &Symbol,
    v: &ExactValue,
    budget: &mut Budget,
) -> R<bool> {
    if zero_denominator_at(lhs, x, v, budget)? || zero_denominator_at(rhs, x, v, budget)? {
        return Ok(false);
    }
    let (Some(a), Some(c)) = (value_at(lhs, x, v, budget)?, value_at(rhs, x, v, budget)?) else {
        return Err(Fail::NoMethod);
    };
    let order = a.try_cmp_exact(&c).map_err(|_| Fail::NoMethod)?;
    Ok(rel.holds(order))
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

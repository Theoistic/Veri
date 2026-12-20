//! The methods behind `solve` (algebra).
//!
//! One module per kind of the design document's "Exact solving" table; [`classify`] decides
//! the kind of each equation from its positive shape and routes it, and everything it does not
//! recognise is `unknown` (`unknown; no exact method applies, try estimate`).
//!
//! | Kind (table row) | Module | Completeness returned |
//! | --- | --- | --- |
//! | Linear, one unknown; linear with symbols around the unknown | `linear` | `Complete` (conditions `d != 0` on the symbols for each divisor) |
//! | Linear system | `linear` (elimination) | `Complete`: one solution, none, or a family |
//! | Inequality in one unknown | `inequality` | `Complete`, intervals, when every break point is found |
//! | Absolute values | `absolute` (case split) | `Complete` |
//! | Polynomial of degree 2 | `quadratic` or `higher` | `Complete` under the printed conditions |
//! | Higher-degree polynomial | `factor` (rational roots, Kronecker) and `sturm` | By distinct real-root count |
//! | Equations, one linear in an unknown | `higher` | As for the reduced equation |
//! | Unknown in a denominator | `rational` | as the resulting polynomial |
//! | Unknown under a square root | `radical` | as the resulting polynomial: `Complete` for degree 2 or less |
//! | Exponential with an exact answer | `exponential` | `Complete` when the method applies |
//!
//! No method here verifies its own output: candidates go back to the interpreter, which substitutes each
//! into the equation as written (guide section 6.9). The one thing a method decides about its
//! own candidates is what the table names as part of the method: `rational` (and every method
//! that clears denominators) discards values that make a written denominator zero, and
//! `absolute` discards values that fall outside the case they were found in. Those values are
//! not solutions, and the interpreter does not list them (guide section 6.7; corpus case
//! `solve-denominator-discarded`).
//!
//! Every loop charges [`steps::ENGINE_ROUND`] per round, plus the number costs; every walk over
//! a formula is iterative ([`fold`]), so no method recurses over the depth of its input.

mod absolute;
mod classify;
mod exponential;
pub(crate) mod factor;
mod higher;
mod inequality;
mod linear;
mod quadratic;
mod radical;
mod rational;
pub(crate) mod sturm;

#[cfg(test)]
pub(crate) mod tests;

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::budget::{Budget, BudgetError, Limits, steps, walk};
use crate::engine::{
    Assignment, Candidate, Completeness, Condition, Cx, Relation, SolveOutcome, Unknown,
};
use crate::formula::{
    ExactValue, Formula, FormulaError, Kind, Poly, RatFun, Symbol, exact_value, with_symbol,
};
use crate::num::Rat;

/// `solve eq for x` or `solve [eq1, eq2] for [x, y]`: the candidates of the method the
/// equation's kind calls for, and whether they are all the solutions. No method applies:
/// [`SolveOutcome::unknown`]. `Err` only when a budget runs out (a number past the digit limit
/// included).
pub fn solve(
    eqs: &[Relation],
    unknowns: &[Symbol],
    cx: &mut Cx<'_>,
) -> Result<SolveOutcome, Unknown> {
    solve_with(eqs, unknowns, cx.budget())
}

/// [`solve`] on a bare budget.
pub(crate) fn solve_with(
    eqs: &[Relation],
    unknowns: &[Symbol],
    budget: &mut Budget,
) -> Result<SolveOutcome, Unknown> {
    // The methods work on half the steps left: when that runs out, the answer is `unknown`
    // and the program goes on.
    match within_share(budget, 2, |budget| {
        let mut out = classify::route(eqs, unknowns, budget)?;
        linear::preserve_domain(eqs, &mut out, budget)?;
        Ok(out)
    }) {
        Ok(Some(outcome)) => Ok(outcome),
        Ok(None) | Err(Fail::NoMethod) => Ok(SolveOutcome::unknown()),
        Err(Fail::Budget(e)) => Err(Unknown::Budget(e)),
    }
}

/// Why a method gives no outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fail {
    /// The equation is not of the method's kind, or the method cannot finish exactly: the
    /// outcome is `unknown`.
    NoMethod,
    /// A budget ran out, or a number passed the digit limit.
    Budget(BudgetError),
}

impl From<BudgetError> for Fail {
    fn from(e: BudgetError) -> Fail {
        Fail::Budget(e)
    }
}

impl From<FormulaError> for Fail {
    fn from(e: FormulaError) -> Fail {
        match e {
            FormulaError::Budget(b) => Fail::Budget(b),
            FormulaError::TooLarge => Fail::Budget(BudgetError::Digits),
            // A value error (a written division by zero, a root outside the quadratic surd form) or a
            // bug: no exact method applies, which is never a wrong answer.
            _ => Fail::NoMethod,
        }
    }
}

/// The result type of the methods.
pub(crate) type R<T> = Result<T, Fail>;

/// One round of a loop of the engine (guide section 6.5).
pub(crate) fn round(budget: &mut Budget) -> R<()> {
    budget.charge(steps::ENGINE_ROUND)?;
    Ok(())
}

/// Runs a method on `1 / divisor` of the steps left: its result, or `None` when that share of
/// the steps, or the digit limit, runs out inside it. The steps it used are charged to
/// `budget` either way, so the caller goes on with the rest and gives up only on what the
/// method would have found.
pub(crate) fn within_share<T>(
    budget: &mut Budget,
    divisor: u64,
    method: impl FnOnce(&mut Budget) -> R<T>,
) -> R<Option<T>> {
    let share = budget.steps_remaining() / divisor.max(1);
    let limits = Limits {
        steps: budget.steps_used().saturating_add(share),
        ..*budget.limits()
    };
    let mut inner = Budget::new(limits);
    inner.charge(budget.steps_used())?;
    inner.charge_memory(budget.memory_used())?;
    let result = method(&mut inner);
    budget.charge(
        inner
            .steps_used()
            .saturating_sub(budget.steps_used())
            .min(share),
    )?;
    budget.charge_memory(inner.memory_used().saturating_sub(budget.memory_used()))?;
    match result {
        Ok(v) => Ok(Some(v)),
        Err(Fail::Budget(BudgetError::Steps | BudgetError::Digits)) if !walk::spent() => Ok(None),
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------------------------------
// Walking formulas without recursion.

/// The children of a node, left first.
pub(crate) fn children(f: &Formula) -> (Option<&Formula>, Option<&Formula>) {
    match f.kind() {
        Kind::Num(_) | Kind::Sym(_) => (None, None),
        Kind::Neg(a) | Kind::Call(_, a) => (Some(a), None),
        Kind::Add(a, b) | Kind::Sub(a, b) | Kind::Mul(a, b) | Kind::Div(a, b) | Kind::Pow(a, b) => {
            (Some(a), Some(b))
        }
    }
}

/// Folds a formula from its leaves up with an explicit stack: `combine` receives each node
/// with the results of its children, left first. One step per node.
pub(crate) fn fold<T, F>(root: &Formula, budget: &mut Budget, mut combine: F) -> R<T>
where
    F: FnMut(&Formula, Vec<T>, &mut Budget) -> R<T>,
{
    let mut stack: Vec<(&Formula, bool)> = vec![(root, false)];
    let mut results: Vec<T> = Vec::new();
    while let Some((node, expanded)) = stack.pop() {
        if expanded {
            let (a, b) = children(node);
            let arity = usize::from(a.is_some()) + usize::from(b.is_some());
            let start = results.len().checked_sub(arity).ok_or(Fail::NoMethod)?;
            let args = results.split_off(start);
            round(budget)?;
            let r = combine(node, args, budget)?;
            results.push(r);
        } else {
            stack.push((node, true));
            let (a, b) = children(node);
            if let Some(b) = b {
                stack.push((b, false));
            }
            if let Some(a) = a {
                stack.push((a, false));
            }
        }
    }
    match (results.pop(), results.is_empty()) {
        (Some(r), true) => Ok(r),
        _ => Err(Fail::NoMethod),
    }
}

/// The node `node` with new children, in the order of [`children`].
pub(crate) fn remake(node: &Formula, kids: Vec<Formula>) -> R<Formula> {
    let mut it = kids.into_iter();
    let mut next = || it.next().ok_or(Fail::NoMethod);
    Ok(match node.kind() {
        Kind::Num(_) | Kind::Sym(_) => node.clone(),
        Kind::Neg(_) => Formula::negate(next()?),
        Kind::Call(func, _) => Formula::call(*func, next()?),
        Kind::Add(..) => {
            let a = next()?;
            Formula::plus(a, next()?)
        }
        Kind::Sub(..) => {
            let a = next()?;
            Formula::minus(a, next()?)
        }
        Kind::Mul(..) => {
            let a = next()?;
            Formula::times(a, next()?)
        }
        Kind::Div(..) => {
            let a = next()?;
            Formula::over(a, next()?)
        }
        Kind::Pow(..) => {
            let a = next()?;
            Formula::pow(a, next()?)
        }
    })
}

/// Whether `x` occurs in `f`. One step per node.
pub(crate) fn mentions(f: &Formula, x: &Symbol, budget: &mut Budget) -> R<bool> {
    if !f.has_symbols() {
        return Ok(false);
    }
    fold(f, budget, |node, kids: Vec<bool>, _| {
        Ok(kids.into_iter().any(|k| k) || matches!(node.kind(), Kind::Sym(s) if s == x))
    })
}

/// The exact value of a formula without symbols, as a fraction; `None` when it has another
/// value or none (`sqrt(2)`, `sin(1)`, `1 / 0`).
pub(crate) fn rational_value(f: &Formula, budget: &mut Budget) -> R<Option<Rat>> {
    if f.has_symbols() {
        return Ok(None);
    }
    match exact_value(f, budget) {
        Ok(ExactValue::Rat(r)) => Ok(Some(r)),
        Ok(ExactValue::Real(_)) => Ok(None),
        Err(e) if e.is_value_error() => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// The formula with each part that has no symbols, is a call or a power, and has a rational
/// value replaced by that value: `sqrt(4)` by `2`, `4^(1 / 2)` by `2`, `abs(-3)` by `3`, so
/// that the canonical form of fractions applies. Other parts are kept as written.
pub(crate) fn fold_constants(f: &Formula, budget: &mut Budget) -> R<Formula> {
    fold(f, budget, |node, kids: Vec<Formula>, budget| {
        let rebuilt = remake(node, kids)?;
        if !rebuilt.has_symbols()
            && matches!(rebuilt.kind(), Kind::Call(..) | Kind::Pow(..))
            && let Some(r) = rational_value(&rebuilt, budget)?
        {
            return Ok(Formula::num(r));
        }
        Ok(rebuilt)
    })
}

/// `lhs - rhs` as a fraction of polynomials, unreduced, so its denominator is built from the
/// written denominators; `None` when a side is not such a fraction.
pub(crate) fn difference(lhs: &Formula, rhs: &Formula, budget: &mut Budget) -> R<Option<RatFun>> {
    let d = Formula::minus(lhs.clone(), rhs.clone());
    Ok(RatFun::from_formula(&d, budget)?)
}

// ---------------------------------------------------------------------------------------
// Polynomials in one unknown with numeric coefficients.

/// The coefficients of `p` in `x`, constant term first, when `p` has no other symbol (`None`
/// otherwise). A degree above 2 is handled separately: [`Fail::NoMethod`].
pub(crate) fn numeric_coefficients(
    p: &Poly,
    x: &Symbol,
    budget: &mut Budget,
) -> R<Option<Vec<Rat>>> {
    if p.symbols().iter().any(|s| s != x) {
        return Ok(None);
    }
    let parts = p.coefficients_in(x, budget)?;
    let degree = parts.keys().next_back().copied().unwrap_or(0);
    let len = usize::try_from(degree).map_err(|_| Fail::NoMethod)?;
    if len > 2 {
        return Err(Fail::NoMethod);
    }
    let mut out = vec![Rat::zero(); len + 1];
    for (e, c) in parts {
        round(budget)?;
        let i = usize::try_from(e).map_err(|_| Fail::NoMethod)?;
        let value = c.as_constant().ok_or(Fail::NoMethod)?;
        if let Some(slot) = out.get_mut(i) {
            *slot = value;
        }
    }
    Ok(Some(out))
}

/// The real roots of a polynomial in one unknown.
#[derive(Clone, Debug)]
pub(crate) enum Roots {
    /// The zero polynomial: every value is a root.
    Every,
    /// The distinct real roots, in rising order; none for a non-zero constant.
    Values(Vec<ExactValue>),
}

/// The real roots of `p`, a polynomial in `x` alone of degree 2 or less: the linear rule or the
/// quadratic formula. Another symbol, or a higher degree, is [`Fail::NoMethod`].
pub(crate) fn poly_roots(p: &Poly, x: &Symbol, budget: &mut Budget) -> R<Roots> {
    let Some(c) = numeric_coefficients(p, x, budget)? else {
        return Err(Fail::NoMethod);
    };
    match c.as_slice() {
        [c0] => Ok(if c0.is_zero() {
            Roots::Every
        } else {
            Roots::Values(Vec::new())
        }),
        [c0, c1] => Ok(Roots::Values(vec![linear::root(c1, c0, budget)?])),
        [c0, c1, c2] => Ok(Roots::Values(quadratic::roots(c2, c1, c0, budget)?)),
        _ => Err(Fail::NoMethod),
    }
}

/// The real roots of `p`, a polynomial in `x` alone of any degree, and whether they are all of
/// them: [`poly_roots`] for degree 2 or less (always all), the factors and a Sturm count above
/// ([`factor::real_roots`]). Another symbol is [`Fail::NoMethod`].
pub(crate) fn real_roots(p: &Poly, x: &Symbol, budget: &mut Budget) -> R<(Roots, bool)> {
    if p.degree_in(x) > 2 && p.symbols().iter().all(|s| s == x) {
        let (values, count) = factor::real_roots(p, x, budget)?;
        let all = values.len() == count;
        return Ok((Roots::Values(values), all));
    }
    Ok((poly_roots(p, x, budget)?, true))
}

/// Sorts exact values into rising order and drops repeats.
pub(crate) fn sort_distinct(values: &mut Vec<ExactValue>, budget: &mut Budget) -> R<()> {
    let n = u64::try_from(values.len()).unwrap_or(u64::MAX);
    budget.charge(n.saturating_mul(n).max(1))?;
    values.sort_by(|a, b| a.cmp_exact(b));
    values.dedup_by(|a, b| a.cmp_exact(b) == Ordering::Equal);
    Ok(())
}

/// The value of `f` with `x` at `v`, exactly; `None` when it has no value there that can be
/// computed exactly (a zero divisor, the root of a negative number, mixed roots).
pub(crate) fn value_at(
    f: &Formula,
    x: &Symbol,
    v: &ExactValue,
    budget: &mut Budget,
) -> R<Option<ExactValue>> {
    let g = with_symbol(f, x, &Formula::from_exact(v), budget)?;
    match exact_value(&g, budget) {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.is_value_error() => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Whether some denominator written in `f` is zero with `x` at `v`: a divisor, or the base of a
/// negative power, whose value there is zero or itself divides by zero. Parts whose value
/// cannot be computed exactly are not taken to be zero.
pub(crate) fn zero_denominator_at(
    f: &Formula,
    x: &Symbol,
    v: &ExactValue,
    budget: &mut Budget,
) -> R<bool> {
    let point = Formula::from_exact(v);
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
        if let Some(d) = divisor {
            let g = with_symbol(d, x, &point, budget)?;
            match exact_value(&g, budget) {
                Ok(value) if value.is_zero() => return Ok(true),
                Ok(_) => {}
                Err(FormulaError::DivisionByZero) => return Ok(true),
                Err(e) if e.is_value_error() => {}
                Err(e) => return Err(e.into()),
            }
        }
        let (a, b) = children(node);
        stack.extend(a);
        stack.extend(b);
    }
    Ok(false)
}

/// Whether some denominator of the relation as written is zero with `x` at `v`.
pub(crate) fn undefined_at(
    rel: &Relation,
    x: &Symbol,
    v: &ExactValue,
    budget: &mut Budget,
) -> R<bool> {
    Ok(
        zero_denominator_at(&rel.lhs, x, v, budget)?
            || zero_denominator_at(&rel.rhs, x, v, budget)?,
    )
}

// ---------------------------------------------------------------------------------------
// Building outcomes.

/// The candidate `x = v`.
pub(crate) fn value_candidate(x: &Symbol, v: Formula, conditions: Vec<Condition>) -> Candidate {
    Candidate::Values(Assignment {
        values: vec![(x.clone(), v)],
        free: Vec::new(),
        conditions,
    })
}

/// A complete outcome: `x = v` for each value, in the order given.
pub(crate) fn complete_values(x: &Symbol, values: &[ExactValue]) -> SolveOutcome {
    SolveOutcome {
        candidates: values
            .iter()
            .map(|v| value_candidate(x, Formula::from_exact(v), Vec::new()))
            .collect(),
        completeness: Completeness::Complete,
    }
}

/// A complete outcome: every value of `x`, under the conditions.
pub(crate) fn complete_every(x: &Symbol, conditions: Vec<Condition>) -> SolveOutcome {
    SolveOutcome {
        candidates: vec![Candidate::Values(Assignment {
            values: Vec::new(),
            free: vec![x.clone()],
            conditions,
        })],
        completeness: Completeness::Complete,
    }
}

/// A complete outcome with no solution.
pub(crate) fn complete_none() -> SolveOutcome {
    SolveOutcome {
        candidates: Vec::new(),
        completeness: Completeness::Complete,
    }
}

/// The candidates of a polynomial equation in `x` alone found by clearing the denominators of
/// `rel`: the roots of the numerator of the reduced fraction `lhs - rhs`, less the values that
/// make a denominator written in `rel` zero, and whether the roots are all of them
/// ([`real_roots`]). `None` when every value is a root of the numerator. Another symbol or a
/// side that is not a fraction of polynomials is [`Fail::NoMethod`].
///
/// Where every written denominator is non-zero, the unreduced denominator of `lhs - rhs` is
/// non-zero too (it is a product of written denominators and of numerators of written
/// divisors), so the equation holds there exactly when the numerator is zero; reducing the
/// fraction removes only factors of the denominator, so the reduced numerator has the same
/// roots there.
pub(crate) fn cleared_roots(
    lhs: &Formula,
    rhs: &Formula,
    rel: &Relation,
    x: &Symbol,
    budget: &mut Budget,
) -> R<Option<(Vec<ExactValue>, bool)>> {
    let Some(f) = difference(lhs, rhs, budget)? else {
        return Err(Fail::NoMethod);
    };
    let f = f.canonical(budget)?;
    if f.denominator().symbols().iter().any(|s| s != x) {
        return Err(Fail::NoMethod);
    }
    match real_roots(f.numerator(), x, budget)? {
        (Roots::Every, _) => Ok(None),
        (Roots::Values(values), all) => {
            let mut kept = Vec::new();
            for v in values {
                round(budget)?;
                if !undefined_at(rel, x, &v, budget)? {
                    kept.push(v);
                }
            }
            Ok(Some((kept, all)))
        }
    }
}

/// The value of a polynomial in `x` alone at a rational point.
pub(crate) fn eval_at(p: &Poly, x: &Symbol, r: &Rat, budget: &mut Budget) -> R<Rat> {
    let mut point = BTreeMap::new();
    point.insert(x.clone(), r.clone());
    Ok(p.eval(&point, budget)?)
}

/// `n`, a polynomial in `t` and other symbols, as `P + Q t` where `t^2 = s`: even powers of `t`
/// become powers of `s`. One round per power of `t`.
pub(crate) fn split_root(n: &Poly, t: &Symbol, s: &Poly, budget: &mut Budget) -> R<(Poly, Poly)> {
    let parts = n.coefficients_in(t, budget)?;
    let mut p = Poly::zero();
    let mut q = Poly::zero();
    for (k, c) in parts {
        round(budget)?;
        let term = c.mul(&s.pow(k / 2, budget)?, budget)?;
        if k % 2 == 0 {
            p = p.add(&term, budget)?;
        } else {
            q = q.add(&term, budget)?;
        }
    }
    Ok((p, q))
}

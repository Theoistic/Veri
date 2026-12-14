//! Linear equations: one unknown, with or without symbols around it, and systems by
//! elimination.
//!
//! - **One unknown, numeric** (table row "Linear, one unknown | Rearrangement over exact
//!   numbers | Always established"): `c1 x + c0 = 0` gives `x = -c0 / c1`. A zero `c1` is the
//!   degenerate case: `every x` when `c0 = 0`, `no solution` otherwise. Always `Complete`.
//! - **One unknown, exact roots among the numbers** (the same row: "exact numbers" include the
//!   roots `a + b * sqrt(d)` of algebra): when the sides hold parts without symbols whose
//!   exact values are roots, all with one radicand `d`, each is written `a + b t` with
//!   `t = sqrt(d)`, and `lhs - rhs = N / D` is taken modulo `t^2 = d`, so `N = A x + B` with `A`
//!   and `B` of the form `a + b sqrt(d)`; such a value is zero only when `a` and `b` are, `d`
//!   being free of square factors. Then `x = -B / A` in exact arithmetic, or the degenerate
//!   cases as above. `Complete`. Roots with two radicands, or a higher degree, are `unknown`.
//! - **With symbols around the unknown** (row "Collect the unknown and divide by what
//!   multiplies it | Always; the answer states the condition that the divisor is not zero"):
//!   `lhs - rhs` is the fraction `(A x + B) / D` with `A`, `B`, `D` free of `x`. The answer is
//!   `x = -B / A` in canonical form, with the condition `f != 0` for each factor `f` of `A` that
//!   can be named without `factor`: each symbol of the monomial common to every term
//!   of `A`, in alphabetical order, then what is left of `A` if it is not a number. The same is
//!   added for the written denominators `D`, since the equation means nothing where one is zero
//!   (design document, "Formulas": "The answer carries every condition it depends on, such as a
//!   divisor not being zero"). `Complete`. When `A` is the zero polynomial: `every x` (with the
//!   conditions of `D`) when `B` is zero, `no solution` when `B` is a non-zero number, and
//!   `unknown` when `B` still has symbols, because the answer would be "every x if `B = 0`,
//!   otherwise none", which needs a condition that is an equation (the documents show no such
//!   answer).
//! - **Systems** (row "Linear system | Elimination | Always: one solution, none, or a family with
//!   its free unknowns named"): every relation is an equation whose two sides differ by a
//!   polynomial of total degree 1 in the unknowns with numeric coefficients on the unknowns (the
//!   terms without an unknown may hold other symbols), over a numeric denominator. Gauss–Jordan
//!   elimination over exact fractions, columns in the order the unknowns were given: the pivot
//!   columns are bound, the others free, so `[x + y = 3, 2x + 2y = 6] for [x, y]` gives
//!   `x = -y + 3, for every y`. A row `0 = r` with `r` a non-zero number is `no solution`; with
//!   `r` holding symbols, `unknown` (again an equation as a condition). Always `Complete`
//!   otherwise.

use crate::budget::Budget;
use crate::engine::{
    Assignment, Candidate, Completeness, Condition, ConditionOp, Relation, SolveOutcome,
};
use crate::formula::{
    ExactReal, ExactValue, Formula, Kind, Monomial, Poly, RatFun, Rel, Symbol, exact_value,
};
use crate::num::{Int, Rat};

use super::{
    Fail, R, complete_every, complete_none, complete_values, difference, fold, fold_constants,
    remake, round, split_root, value_candidate,
};

/// The root `-c0 / c1` of `c1 x + c0`, `c1` not zero.
pub(super) fn root(c1: &Rat, c0: &Rat, budget: &mut Budget) -> R<ExactValue> {
    let v = c0.neg().checked_div(c1).map_err(|_| Fail::NoMethod)?;
    budget.charge_other_op(&[c0, c1, &v])?;
    budget.check_digits(&v)?;
    Ok(ExactValue::Rat(v))
}

/// `(A x + B) / D = 0` for `x`, where `n = A x + B` and `d = D` are free of `x` apart from
/// `n`'s first power (the module documentation gives the answer and its conditions).
pub(super) fn solve_symbolic(
    n: &Poly,
    d: &Poly,
    x: &Symbol,
    budget: &mut Budget,
) -> R<SolveOutcome> {
    let mut parts = n.coefficients_in(x, budget)?;
    if parts.keys().any(|e| *e > 1) || d.degree_in(x) > 0 {
        return Err(Fail::NoMethod);
    }
    let a = parts.remove(&1).unwrap_or_default();
    let b = parts.remove(&0).unwrap_or_default();
    let mut conditions = Vec::new();
    if a.is_zero() {
        if b.is_zero() {
            add_conditions(d, &mut conditions, budget)?;
            return Ok(complete_every(x, conditions_only(conditions)));
        }
        if b.as_constant().is_some() {
            return Ok(complete_none());
        }
        return Err(Fail::NoMethod);
    }
    add_conditions(&a, &mut conditions, budget)?;
    add_conditions(d, &mut conditions, budget)?;
    let value = RatFun::new(b.neg(budget)?, a)?
        .canonical(budget)?
        .to_formula();
    Ok(SolveOutcome {
        candidates: vec![value_candidate(x, value, conditions_only(conditions))],
        completeness: Completeness::Complete,
    })
}

/// Adds `f != 0` for each factor of `p` that can be named without factoring, skipping one
/// already there: each symbol of the monomial common to all terms, then the rest of `p` when
/// it is not a number, as whole coefficients with no common factor and a positive leading one.
pub(super) fn add_conditions(
    p: &Poly,
    out: &mut Vec<(Poly, Condition)>,
    budget: &mut Budget,
) -> R<()> {
    if p.as_constant().is_some() {
        return Ok(());
    }
    let mut common: Option<Vec<(Symbol, u64)>> = None;
    for (m, _) in p.terms() {
        round(budget)?;
        common = Some(match common {
            None => m.vars().to_vec(),
            Some(c) => c
                .into_iter()
                .filter_map(|(s, e)| {
                    let f = m.exponent(&s);
                    (f > 0).then_some((s, e.min(f)))
                })
                .collect(),
        });
    }
    let common = common.unwrap_or_default();
    let mut factors: Vec<Poly> = common
        .iter()
        .map(|(s, _)| Poly::symbol(s.clone()))
        .collect();
    let mut monomial = Monomial::one();
    for (s, e) in &common {
        monomial = monomial.mul(&Monomial::power(s.clone(), *e))?;
    }
    let rest = p
        .div_exact(&Poly::term(monomial, Rat::one()), budget)?
        .ok_or(Fail::NoMethod)?;
    if rest.as_constant().is_none() {
        factors.push(primitive(&rest, budget)?);
    }
    for f in factors {
        round(budget)?;
        if !out.iter().any(|(g, _)| *g == f) {
            let c = Condition {
                lhs: f.to_formula(),
                op: ConditionOp::Ne,
                rhs: Formula::int(0),
            };
            out.push((f, c));
        }
    }
    Ok(())
}

/// `p` scaled to whole coefficients with no common factor and a positive leading coefficient.
pub(super) fn primitive(p: &Poly, budget: &mut Budget) -> R<Poly> {
    let mut l = Int::one();
    for (_, c) in p.terms() {
        round(budget)?;
        l = l.lcm(c.denom());
    }
    let mut g = Int::zero();
    for (_, c) in p.terms() {
        round(budget)?;
        let whole = (c.numer() * &l)
            .div_rem_trunc(c.denom())
            .map_err(|_| Fail::NoMethod)?
            .0;
        g = g.gcd(&whole);
    }
    let g = if g.is_zero() { Int::one() } else { g };
    let mut factor = Rat::new(l, g).map_err(|_| Fail::NoMethod)?;
    if p.leading().is_some_and(|(_, c)| c.is_negative()) {
        factor = factor.neg();
    }
    Ok(p.scale(&factor, budget)?)
}

/// The conditions without their keys.
fn conditions_only(c: Vec<(Poly, Condition)>) -> Vec<Condition> {
    c.into_iter().map(|(_, c)| c).collect()
}

/// `solve [eq1, …] for [x1, …]` by Gauss–Jordan elimination (module documentation).
pub(super) fn solve_system(
    eqs: &[Relation],
    unknowns: &[Symbol],
    budget: &mut Budget,
) -> R<SolveOutcome> {
    let width = unknowns.len();
    // Each row: the coefficients of the unknowns, and the right side (free of unknowns).
    let mut rows: Vec<(Vec<Rat>, Poly)> = Vec::new();
    for eq in eqs {
        round(budget)?;
        if eq.rel != Rel::Eq {
            return Err(Fail::NoMethod);
        }
        let lhs = fold_constants(&eq.lhs, budget)?;
        let rhs = fold_constants(&eq.rhs, budget)?;
        let Some(f) = difference(&lhs, &rhs, budget)? else {
            return Err(Fail::NoMethod);
        };
        let Some(p) = f.as_poly(budget)? else {
            return Err(Fail::NoMethod);
        };
        let mut coefficients = vec![Rat::zero(); width];
        let mut constant: Vec<(Monomial, Rat)> = Vec::new();
        for (m, c) in p.terms() {
            round(budget)?;
            let hits: Vec<usize> = unknowns
                .iter()
                .enumerate()
                .filter(|(_, u)| m.exponent(u) > 0)
                .map(|(i, _)| i)
                .collect();
            match hits.as_slice() {
                [] => constant.push((m.clone(), c.neg())),
                [i] if m.degree() == 1 => {
                    if let Some(slot) = coefficients.get_mut(*i) {
                        *slot = c.clone();
                    }
                }
                _ => return Err(Fail::NoMethod),
            }
        }
        rows.push((coefficients, Poly::from_terms(constant, budget)?));
    }

    // Gauss–Jordan elimination.
    let mut pivots: Vec<usize> = Vec::new(); // pivot column of row i, for i < pivots.len()
    for col in 0..width {
        round(budget)?;
        let r = pivots.len();
        let found = rows
            .iter()
            .enumerate()
            .skip(r)
            .find(|(_, (c, _))| c.get(col).is_some_and(|v| !v.is_zero()))
            .map(|(i, _)| i);
        let Some(p) = found else {
            continue;
        };
        rows.swap(r, p);
        let Some((pivot_row, pivot_rhs)) = rows.get(r).cloned() else {
            return Err(Fail::NoMethod);
        };
        let pivot = pivot_row.get(col).cloned().ok_or(Fail::NoMethod)?;
        let inv = Rat::one().checked_div(&pivot).map_err(|_| Fail::NoMethod)?;
        let norm_row: Vec<Rat> = scale_row(&pivot_row, &inv, budget)?;
        let norm_rhs = pivot_rhs.scale(&inv, budget)?;
        for (i, (row, rhs)) in rows.iter_mut().enumerate() {
            round(budget)?;
            if i == r {
                continue;
            }
            let factor = row.get(col).cloned().unwrap_or_default();
            if factor.is_zero() {
                continue;
            }
            for (v, w) in row.iter_mut().zip(norm_row.iter()) {
                let t = &factor * w;
                let next = &*v - &t;
                budget.charge_other_op(&[&factor, w, &t, &next])?;
                budget.check_digits(&next)?;
                *v = next;
            }
            *rhs = rhs.sub(&norm_rhs.scale(&factor, budget)?, budget)?;
        }
        if let Some(slot) = rows.get_mut(r) {
            *slot = (norm_row, norm_rhs);
        }
        pivots.push(col);
    }

    // Rows past the pivots have no unknown left: `0 = rhs`.
    let mut symbolic = false;
    for (_, rhs) in rows.iter().skip(pivots.len()) {
        round(budget)?;
        if rhs.is_zero() {
            continue;
        }
        if rhs.as_constant().is_some() {
            return Ok(complete_none());
        }
        symbolic = true;
    }
    if symbolic {
        return Err(Fail::NoMethod);
    }

    let free: Vec<Symbol> = unknowns
        .iter()
        .enumerate()
        .filter(|(i, _)| !pivots.contains(i))
        .map(|(_, u)| u.clone())
        .collect();
    let mut values: Vec<(Symbol, Formula)> = Vec::new();
    for (i, u) in unknowns.iter().enumerate() {
        round(budget)?;
        let Some(r) = pivots.iter().position(|c| *c == i) else {
            continue;
        };
        let Some((row, rhs)) = rows.get(r) else {
            return Err(Fail::NoMethod);
        };
        let mut terms: Vec<(Monomial, Rat)> =
            rhs.terms().map(|(m, c)| (m.clone(), c.clone())).collect();
        for (k, v) in unknowns.iter().enumerate() {
            if k == i || pivots.contains(&k) {
                continue;
            }
            let c = row.get(k).cloned().unwrap_or_default();
            if !c.is_zero() {
                terms.push((Monomial::var(v.clone()), c.neg()));
            }
        }
        let value = Poly::from_terms(terms, budget)?;
        values.push((u.clone(), value.to_formula()));
    }
    Ok(SolveOutcome {
        candidates: vec![Candidate::Values(Assignment {
            values,
            free,
            conditions: Vec::new(),
        })],
        completeness: Completeness::Complete,
    })
}

/// Every entry of a row times `k`.
fn scale_row(row: &[Rat], k: &Rat, budget: &mut Budget) -> R<Vec<Rat>> {
    let mut out = Vec::with_capacity(row.len());
    for v in row {
        let p = v * k;
        budget.charge_other_op(&[v, k, &p])?;
        budget.check_digits(&p)?;
        out.push(p);
    }
    Ok(out)
}

/// The name of the symbol that stands for the one square root among the numbers.
const ROOT: &str = "sqrt(d)";

/// A linear equation in `x` alone whose numbers include exact roots of one radicand
/// (module documentation).
pub(super) fn solve_exact(
    lhs: &Formula,
    rhs: &Formula,
    x: &Symbol,
    budget: &mut Budget,
) -> R<SolveOutcome> {
    let t = Symbol::new(ROOT);
    let mut radicand: Option<Int> = None;
    let l = replace_roots(lhs, &t, &mut radicand, budget)?;
    let r = replace_roots(rhs, &t, &mut radicand, budget)?;
    let Some(d) = radicand else {
        return Err(Fail::NoMethod);
    };
    let Some(f) = difference(&l, &r, budget)? else {
        return Err(Fail::NoMethod);
    };
    let s = Poly::constant(Rat::from_int(d.clone()));
    // The denominator is free of x; where the equation is defined it is not zero.
    if f.denominator().degree_in(x) > 0 {
        return Err(Fail::NoMethod);
    }
    let (n0, n1) = split_root(f.numerator(), &t, &s, budget)?;
    let c0 = numeric_linear(&n0, x, budget)?;
    let c1 = numeric_linear(&n1, x, budget)?;
    let a = ExactReal::from_parts(c0.1.clone(), c1.1.clone(), &d, budget)?;
    let b = ExactReal::from_parts(c0.0.clone(), c1.0.clone(), &d, budget)?;
    if a.is_zero() {
        return Ok(if b.is_zero() {
            complete_every(x, Vec::new())
        } else {
            complete_none()
        });
    }
    let v = b.neg().div(&a)?;
    Ok(complete_values(x, &[v]))
}

/// The constant term and the coefficient of `x` of a polynomial in `x` alone of degree 1 or
/// less.
fn numeric_linear(p: &Poly, x: &Symbol, budget: &mut Budget) -> R<(Rat, Rat)> {
    if p.symbols().iter().any(|s| s != x) {
        return Err(Fail::NoMethod);
    }
    let mut parts = p.coefficients_in(x, budget)?;
    if parts.keys().any(|e| *e > 1) {
        return Err(Fail::NoMethod);
    }
    let constant = |q: Option<Poly>| q.and_then(|q| q.as_constant()).unwrap_or_default();
    Ok((constant(parts.remove(&0)), constant(parts.remove(&1))))
}

/// `f` with each part without symbols whose value is an exact root `a + b sqrt(d)` replaced
/// by `a + b t`; every such part must have the same `d`, recorded in `radicand`.
fn replace_roots(
    f: &Formula,
    t: &Symbol,
    radicand: &mut Option<Int>,
    budget: &mut Budget,
) -> R<Formula> {
    fold(f, budget, |node, kids: Vec<Formula>, budget| {
        if !node.has_symbols() && matches!(node.kind(), Kind::Call(..) | Kind::Pow(..)) {
            match exact_value(node, budget) {
                Ok(ExactValue::Rat(r)) => return Ok(Formula::num(r)),
                Ok(ExactValue::Real(v)) => {
                    match radicand {
                        Some(d) if d != v.radicand() => return Err(Fail::NoMethod),
                        Some(_) => {}
                        None => *radicand = Some(v.radicand().clone()),
                    }
                    return Ok(Formula::plus(
                        Formula::num(v.rational_part().clone()),
                        Formula::times(
                            Formula::num(v.root_coefficient().clone()),
                            Formula::symbol(t.clone()),
                        ),
                    ));
                }
                Err(e) => return Err(e.into()),
            }
        }
        remake(node, kids)
    })
}

/// A reciprocal of a fraction moves the inner denominator upstairs.
/// Recover every written restriction before reporting a parametric family.
pub(super) fn preserve_domain(
    eqs: &[Relation],
    out: &mut SolveOutcome,
    budget: &mut Budget,
) -> R<()> {
    for candidate in &mut out.candidates {
        let Candidate::Values(a) = candidate else {
            continue;
        };
        // Numeric candidates are checked directly in the unreduced equation.
        if a.free.is_empty() && !a.values.iter().any(|(_, v)| v.has_symbols()) {
            let mut external = false;
            for eq in eqs {
                for f in [&eq.lhs, &eq.rhs] {
                    external |= crate::formula::symbols(f, budget)?
                        .iter()
                        .any(|s| !a.values.iter().any(|(u, _)| u == s));
                }
            }
            if !external {
                continue;
            }
        }
        let map = a.values.iter().cloned().collect();
        let mut guards = Vec::new();
        for eq in eqs {
            for side in [&eq.lhs, &eq.rhs] {
                fold(side, budget, |node, _: Vec<()>, budget| {
                    let d = match node.kind() {
                        Kind::Div(_, d) => d,
                        Kind::Pow(d, e)
                            if super::rational_value(e, budget)?
                                .is_some_and(|r| r.is_negative()) =>
                        {
                            d
                        }
                        _ => return Ok(()),
                    };
                    let sub = crate::formula::substitute_all(d, &map, budget)?;
                    if sub.has_symbols() {
                        let r = RatFun::from_formula(&sub, budget)?.ok_or(Fail::NoMethod)?;
                        if !r.is_zero() {
                            add_conditions(r.numerator(), &mut guards, budget)?;
                        }
                    }
                    Ok(())
                })?;
            }
        }
        for (p, condition) in guards {
            let mut seen = false;
            for c in &a.conditions {
                if c.op == ConditionOp::Ne
                    && matches!(c.rhs.kind(), Kind::Num(n) if n.is_zero())
                    && let Some(r) = RatFun::from_formula(&c.lhs, budget)?
                    && r.as_poly(budget)?.as_ref() == Some(&p)
                {
                    seen = true;
                    break;
                }
            }
            if !seen {
                a.conditions.push(condition);
            }
        }
    }
    Ok(())
}

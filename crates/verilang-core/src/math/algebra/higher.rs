//! Conditional quadratics and elimination of one linear equation.
use super::{Fail, R, classify, difference, linear, round, value_candidate};
use crate::budget::Budget;
use crate::engine::{Candidate, Completeness, Condition, ConditionOp, Relation, SolveOutcome};
use crate::formula::{Formula, Func, Poly, Rel, Symbol, with_symbol};
use crate::num::Rat;

pub(super) fn quadratic(n: &Poly, d: &Poly, x: &Symbol, b: &mut Budget) -> R<SolveOutcome> {
    let mut terms = n.coefficients_in(x, b)?;
    let a = terms.remove(&2).ok_or(Fail::NoMethod)?;
    let mid = terms.remove(&1).unwrap_or_default();
    let c = terms.remove(&0).unwrap_or_default();
    let disc = mid
        .mul(&mid, b)?
        .sub(&a.mul(&c, b)?.scale(&Rat::from_i64(4), b)?, b)?;
    let mut guards = Vec::new();
    linear::add_conditions(&a, &mut guards, b)?;
    linear::add_conditions(d, &mut guards, b)?;
    let mut conditions: Vec<_> = guards.into_iter().map(|(_, g)| g).collect();
    if let Some(delta) = disc.as_constant() {
        if delta.is_negative() {
            return if conditions.is_empty() {
                Ok(super::complete_none())
            } else {
                Err(Fail::NoMethod)
            };
        }
    } else {
        conditions.push(Condition {
            lhs: disc.to_formula(),
            op: ConditionOp::Ge,
            rhs: Formula::int(0),
        });
    }
    let root = Formula::call(Func::Sqrt, disc.to_formula());
    let minus = mid.neg(b)?.to_formula();
    let den = a.scale(&Rat::from_i64(2), b)?.to_formula();
    let mut candidates = Vec::new();
    for plus in [false, true] {
        if plus && disc.is_zero() {
            break;
        }
        let num = if plus {
            Formula::plus(minus.clone(), root.clone())
        } else {
            Formula::minus(minus.clone(), root.clone())
        };
        let v = crate::formula::simplify(&Formula::over(num, den.clone()), b)?;
        candidates.push(value_candidate(x, v, conditions.clone()));
    }
    Ok(SolveOutcome {
        candidates,
        completeness: Completeness::Complete,
    })
}

/// The most unknowns [`substitute`] takes.
const MAX_SUBSTITUTED: usize = 4;

/// A system of as many equations as unknowns, in the unknowns alone, where some equation is
/// `k u + R = 0` with `k` a non-zero number and `R` a polynomial free of `u`: `u = -R / k`
/// replaces `u` in the other equations, and what remains is solved by [`classify::route`] (by
/// [`classify::single`] when one equation is left), which applies this again while it can.
/// The equation is equivalent to `u = -R / k` everywhere, so the reduced system holds exactly
/// where the original does, and its completeness is the original's. Each solution gives `u`
/// its value back; the interpreter substitutes every solution into every equation as written.
pub(super) fn substitute(eqs: &[Relation], vars: &[Symbol], b: &mut Budget) -> R<SolveOutcome> {
    if eqs.len() != vars.len() || eqs.len() < 2 || vars.len() > MAX_SUBSTITUTED {
        return Err(Fail::NoMethod);
    }
    for eq in eqs {
        round(b)?;
        let mut names = crate::formula::symbols(&eq.lhs, b)?;
        names.extend(crate::formula::symbols(&eq.rhs, b)?);
        if eq.rel != Rel::Eq || names.iter().any(|s| !vars.contains(s)) {
            return Err(Fail::NoMethod);
        }
    }
    for (i, line) in eqs.iter().enumerate() {
        let Some(f) = difference(&line.lhs, &line.rhs, b)? else {
            continue;
        };
        let Some(p) = f.as_poly(b)? else { continue };
        for u in vars {
            round(b)?;
            let mut parts = p.coefficients_in(u, b)?;
            if parts.keys().any(|e| *e > 1) {
                continue;
            }
            let Some(k) = parts.remove(&1).and_then(|t| t.as_constant()) else {
                continue;
            };
            if k.is_zero() {
                continue;
            }
            let sub = parts
                .remove(&0)
                .unwrap_or_default()
                .div_rat(&k.neg(), b)?
                .to_formula();
            let rest: Vec<Symbol> = vars.iter().filter(|v| *v != u).cloned().collect();
            let mut reduced = Vec::new();
            for (j, other) in eqs.iter().enumerate() {
                if j != i {
                    reduced.push(Relation {
                        lhs: with_symbol(&other.lhs, u, &sub, b)?,
                        rhs: with_symbol(&other.rhs, u, &sub, b)?,
                        rel: Rel::Eq,
                    });
                }
            }
            let solved = match (reduced.as_slice(), rest.as_slice()) {
                ([one], [y]) => classify::single(one, y, b),
                _ => classify::route(&reduced, &rest, b),
            };
            let mut out = match solved {
                Err(Fail::NoMethod) => continue,
                other => other?,
            };
            for candidate in &mut out.candidates {
                let Candidate::Values(a) = candidate else {
                    return Err(Fail::NoMethod);
                };
                let mut value = sub.clone();
                for (s, v) in &a.values {
                    value = with_symbol(&value, s, v, b)?;
                }
                a.values.push((u.clone(), value));
                a.values
                    .sort_by_key(|(s, _)| vars.iter().position(|v| v == s));
            }
            return Ok(out);
        }
    }
    Err(Fail::NoMethod)
}

pub(super) fn pair(eqs: &[Relation], vars: &[Symbol], b: &mut Budget) -> R<SolveOutcome> {
    let [u, v] = vars else {
        return Err(Fail::NoMethod);
    };
    let [first, second] = eqs else {
        return Err(Fail::NoMethod);
    };
    if first.rel != Rel::Eq || second.rel != Rel::Eq {
        return Err(Fail::NoMethod);
    }
    for (line, other) in [(first, second), (second, first)] {
        let Some(f) = difference(&line.lhs, &line.rhs, b)? else {
            continue;
        };
        let Some(p) = f.as_poly(b)? else { continue };
        if p.total_degree() != Some(1) || p.symbols().iter().any(|s| s != u && s != v) {
            continue;
        }
        for (x, y) in [(u, v), (v, u)] {
            round(b)?;
            let mut parts = p.coefficients_in(x, b)?;
            let Some(k) = parts.remove(&1).and_then(|t| t.as_constant()) else {
                continue;
            };
            let sub = parts
                .remove(&0)
                .unwrap_or_default()
                .div_rat(&k.neg(), b)?
                .to_formula();
            let reduced = Relation {
                lhs: with_symbol(&other.lhs, x, &sub, b)?,
                rhs: with_symbol(&other.rhs, x, &sub, b)?,
                rel: Rel::Eq,
            };
            let mut out = classify::single(&reduced, y, b)?;
            for candidate in &mut out.candidates {
                let Candidate::Values(a) = candidate else {
                    return Err(Fail::NoMethod);
                };
                let value = if let Some((_, r)) = a.values.first() {
                    with_symbol(&sub, y, r, b)?
                } else {
                    sub.clone()
                };
                a.values
                    .insert(usize::from(x == v).min(a.values.len()), (x.clone(), value));
            }
            return Ok(out);
        }
    }
    Err(Fail::NoMethod)
}

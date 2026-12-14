//! Kronecker factorization. For a primitive integer polynomial, an integer
//! factor's value divides the polynomial's value at every sample point.
//! Interpolate candidates and accept only exact polynomial divisors.
use super::{
    Fail, R, Roots, complete_values, eval_at, linear, poly_roots, round, sort_distinct, sturm,
};
use crate::budget::Budget;
use crate::engine::{Completeness, SolveOutcome};
use crate::formula::{Formula, Poly, RatFun, Symbol};
use crate::num::Rat;

fn divisors(n: u64, b: &mut Budget) -> R<Vec<Rat>> {
    let mut out = Vec::new();
    let mut i = 1;
    while i <= n / i {
        round(b)?;
        if n.is_multiple_of(i) {
            for d in [i, n / i] {
                let r = Rat::from_u64(d);
                out.extend([r.clone(), r.neg()]);
                if i == n / i {
                    break;
                }
            }
        }
        i += 1;
    }
    Ok(out)
}

fn split(p: &Poly, x: &Symbol, b: &mut Budget) -> R<Option<Poly>> {
    let var = Poly::symbol(x.clone());
    if p.constant_term().is_zero() {
        return Ok(Some(var));
    }
    let primitive = linear::primitive(p, b)?;
    let mut samples = Vec::new();
    let mut combinations = 1usize;
    for k in 0..=p.degree_in(x) / 2 {
        round(b)?;
        let mut at = Rat::from_u64(k.div_ceil(2));
        if k % 2 == 0 {
            at = at.neg()
        }
        let value = eval_at(&primitive, x, &at, b)?;
        if value.is_zero() {
            return Ok(Some(var.sub(&Poly::constant(at), b)?));
        }
        let Some(n) = value.numer().abs().to_u64() else {
            return Ok(None);
        };
        let mut choices = divisors(n, b)?;
        if k == 0 {
            choices.retain(|v| !v.is_negative())
        }
        combinations = combinations.saturating_mul(choices.len());
        samples.push((at, choices));
        if k == 0 {
            continue;
        }
        // Leave a possible unsplit cofactor. Completeness of solve comes
        // from Sturm counts, never from failure to find a factor.
        if combinations > 4096 {
            break;
        }
        let mut basis = Vec::new();
        for (i, (a, _)) in samples.iter().enumerate() {
            let mut term = Poly::constant(Rat::one());
            for (j, (z, _)) in samples.iter().enumerate() {
                if i != j {
                    term = term
                        .mul(&var.sub(&Poly::constant(z.clone()), b)?, b)?
                        .div_rat(&(a - z), b)?;
                }
            }
            basis.push(term);
        }
        for mut index in 0..combinations {
            round(b)?;
            let mut q = Poly::zero();
            for (term, (_, ds)) in basis.iter().zip(&samples) {
                q = q.add(&term.scale(&ds[index % ds.len()], b)?, b)?;
                index /= ds.len();
            }
            if q.degree_in(x) != k || q.terms().any(|(_, c)| !c.is_whole()) {
                continue;
            }
            if p.div_exact(&q, b)?.is_some() {
                return Ok(Some(linear::primitive(&q, b)?));
            }
        }
    }
    Ok(None)
}

fn parts(p: &Poly, x: &Symbol, b: &mut Budget) -> R<Vec<Poly>> {
    let mut todo = vec![p.clone()];
    let mut out = Vec::new();
    while let Some(q) = todo.pop() {
        round(b)?;
        if q.degree_in(x) > 1
            && let Some(f) = split(&q, x, b)?
        {
            let rest = q.div_exact(&f, b)?.ok_or(Fail::NoMethod)?;
            todo.extend([rest, f]);
        } else if q.degree_in(x) > 0 {
            let primitive = linear::primitive(&q, b)?;
            out.push(primitive);
        }
    }
    Ok(out)
}

pub(super) fn solve(p: &Poly, x: &Symbol, b: &mut Budget) -> R<SolveOutcome> {
    let count = sturm::count(p, x, None, b)?;
    if count == 0 {
        return Ok(super::complete_none());
    }
    let mut roots = Vec::new();
    for q in parts(p, x, b)? {
        if q.degree_in(x) <= 2
            && let Roots::Values(v) = poly_roots(&q, x, b)?
        {
            roots.extend(v)
        }
    }
    sort_distinct(&mut roots, b)?;
    if roots.is_empty() {
        // A binomial may have exact radicals even without a rational
        // factor. Keep these as trees for the independent equality check.
        let degree = p.degree_in(x);
        if p.len() != 2 || !matches!(degree, 3 | 4) || p.constant_term().is_zero() {
            return Err(Fail::NoMethod);
        }
        let (_, lead) = p.leading().ok_or(Fail::NoMethod)?;
        let radicand = p
            .constant_term()
            .neg()
            .checked_div(lead)
            .map_err(|_| Fail::NoMethod)?;
        let root = if degree == 3 {
            let third = Rat::one()
                .checked_div(&Rat::from_i64(3))
                .map_err(|_| Fail::NoMethod)?;
            let positive = Formula::pow(Formula::num(radicand.abs()), Formula::num(third));
            if radicand.is_negative() {
                Formula::negate(positive)
            } else {
                positive
            }
        } else {
            let inner = Formula::call(crate::formula::Func::Sqrt, Formula::num(radicand));
            Formula::call(crate::formula::Func::Sqrt, inner)
        };
        let mut candidates = Vec::new();
        if degree == 4 {
            candidates.push(super::value_candidate(
                x,
                Formula::negate(root.clone()),
                Vec::new(),
            ));
        }
        candidates.push(super::value_candidate(x, root, Vec::new()));
        if candidates.len() != count {
            return Err(Fail::NoMethod);
        }
        return Ok(SolveOutcome {
            candidates,
            completeness: Completeness::Complete,
        });
    }
    let mut out = complete_values(x, &roots);
    if roots.len() != count {
        out.completeness = Completeness::Partial
    }
    Ok(out)
}

fn variable(f: &RatFun) -> R<Symbol> {
    let mut vars = f.numerator().symbols();
    vars.extend(f.denominator().symbols());
    if vars.len() > 1 {
        return Err(Fail::NoMethod);
    }
    Ok(vars.into_iter().next().unwrap_or_else(|| Symbol::new("x")))
}

pub(crate) fn factors(f: &Formula, b: &mut Budget) -> R<Vec<Formula>> {
    let r = RatFun::from_formula(f, b)?.ok_or(Fail::NoMethod)?;
    let x = variable(&r)?;
    let p = r.as_poly(b)?.ok_or(Fail::NoMethod)?;
    let mut scalar = p.clone();
    let factors = parts(&p, &x, b)?;
    let mut result = Vec::new();
    for part in factors {
        scalar = scalar.div_exact(&part, b)?.ok_or(Fail::NoMethod)?;
        result.push(part.to_formula());
    }
    if result.is_empty() || !scalar.constant_term().is_one() {
        result.insert(0, scalar.to_formula())
    }
    Ok(result)
}

// For each distinct factor q^m, invert D/q^m modulo q^m by extended
// Euclid. Base-q digits of that residue are the numerators at each power.
pub(crate) fn partial(f: &Formula, b: &mut Budget) -> R<Formula> {
    let r = RatFun::from_formula(f, b)?.ok_or(Fail::NoMethod)?;
    let x = variable(&r)?;
    let d = r.denominator();
    let (whole, rem) = sturm::div_rem(r.numerator(), d, &x, b)?;
    let mut sum = (!whole.is_zero()).then(|| whole.to_formula());
    let mut groups: Vec<(Poly, u64)> = Vec::new();
    for part in parts(d, &x, b)? {
        if let Some((_, m)) = groups.iter_mut().find(|(q, _)| q == &part) {
            *m += 1
        } else {
            groups.push((part, 1))
        }
    }
    for (q, m) in groups {
        let power = q.pow(m, b)?;
        let mut a = d.div_exact(&power, b)?.ok_or(Fail::NoMethod)?;
        let mut z = power.clone();
        let mut s = Poly::constant(Rat::one());
        let mut t = Poly::zero();
        while !z.is_zero() {
            let (div, next) = sturm::div_rem(&a, &z, &x, b)?;
            (a, z) = (z, next);
            let new = s.sub(&div.mul(&t, b)?, b)?;
            (s, t) = (t, new);
        }
        let inverse = s.div_rat(&a.as_constant().ok_or(Fail::NoMethod)?, b)?;
        let mut residue = sturm::div_rem(&rem.mul(&inverse, b)?, &power, &x, b)?.1;
        for k in (1..=m).rev() {
            let (rest, num) = sturm::div_rem(&residue, &q, &x, b)?;
            residue = rest;
            if num.is_zero() {
                continue;
            }
            let den = if k == 1 {
                q.to_formula()
            } else {
                Formula::pow(q.to_formula(), Formula::num(Rat::from_u64(k)))
            };
            let negative = num.leading().is_some_and(|(_, c)| c.is_negative());
            let term = Formula::over(if negative { num.neg(b)? } else { num }.to_formula(), den);
            sum = Some(match (sum, negative) {
                (Some(a), true) => Formula::minus(a, term),
                (Some(a), false) => Formula::plus(a, term),
                (None, true) => Formula::negate(term),
                (None, false) => term,
            });
        }
    }
    Ok(sum.unwrap_or_else(|| Formula::int(0)))
}

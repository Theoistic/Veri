//! Kronecker factorization. For a primitive integer polynomial, an integer
//! factor's value divides the polynomial's value at every sample point.
//! Interpolate candidates and accept only exact polynomial divisors.
use super::{
    Fail, R, Roots, complete_values, eval_at, linear, poly_roots, round, sort_distinct, sturm,
    within_share,
};
use crate::budget::Budget;
use crate::engine::{Completeness, SolveOutcome};
use crate::formula::{ExactValue, Formula, Poly, RatFun, Symbol};
use crate::num::{Int, Rat};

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

/// A factor of `p` found by Kronecker's method at the sample points 0, 1, -1, 2, -2, …
fn split(p: &Poly, x: &Symbol, b: &mut Budget) -> R<Option<Poly>> {
    let points: Vec<Rat> = (0..=p.degree_in(x) / 2)
        .map(|k| {
            let at = Rat::from_u64(k.div_ceil(2));
            if k % 2 == 0 { at.neg() } else { at }
        })
        .collect();
    split_at(p, x, &points, b)
}

/// A factor of `p` found by Kronecker's method at the given sample points, one more than the
/// degree of the factor tried at each stage. `None` when none is found within the limits.
fn split_at(p: &Poly, x: &Symbol, points: &[Rat], b: &mut Budget) -> R<Option<Poly>> {
    let var = Poly::symbol(x.clone());
    if p.constant_term().is_zero() {
        return Ok(Some(var));
    }
    let primitive = linear::primitive(p, b)?;
    let mut samples = Vec::new();
    let mut combinations = 1usize;
    for (k, at) in (0..=p.degree_in(x) / 2).zip(points) {
        round(b)?;
        let at = at.clone();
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

/// The whole points `-n..=n`, `n` one more than the degree of `p`, ordered by the size of `p`
/// there, smallest first (ties: the point nearer 0, then the lower), so that the values
/// Kronecker's method splits into divisors are small.
fn smallest_points(p: &Poly, x: &Symbol, b: &mut Budget) -> R<Vec<Rat>> {
    let n = i64::try_from(p.degree_in(x))
        .map_err(|_| Fail::NoMethod)?
        .saturating_add(1);
    let mut scored = Vec::new();
    for a in -n..=n {
        round(b)?;
        let at = Rat::from_i64(a);
        let size = eval_at(p, x, &at, b)?.abs();
        scored.push((size, a.unsigned_abs(), a, at));
    }
    scored.sort_by(|l, r| (&l.0, l.1, l.2).cmp(&(&r.0, r.1, r.2)));
    Ok(scored.into_iter().map(|s| s.3).collect())
}

/// The rational roots of `p`, in `x` alone with numeric coefficients, in rising order. With
/// `p` scaled to whole coefficients and leading coefficient `L`, a root `s / t` in lowest
/// terms has `t` dividing `L`, so `L s / t` is a whole number `m`. Sturm counts of the
/// square-free part on `(a / L, c / L]` for whole `a < c` find every such `m` by halving: an
/// interval without a root is dropped, and one of width 1 has the one candidate `c`, kept
/// when `p` is zero there exactly.
pub(super) fn rational_roots(p: &Poly, x: &Symbol, b: &mut Budget) -> R<Vec<Rat>> {
    if p.degree_in(x) == 0 {
        return Ok(Vec::new());
    }
    let whole = linear::primitive(p, b)?;
    let lead = whole
        .leading()
        .map(|(_, c)| c.clone())
        .ok_or(Fail::NoMethod)?;
    let free = sturm::square_free(&whole, x, b)?;
    let seq = sturm::sequence(&free, x, b)?;
    let total = sturm::variations(&seq, x, None, true, b)?
        .checked_sub(sturm::variations(&seq, x, None, false, b)?)
        .ok_or(Fail::NoMethod)?;
    let at = |m: &Int| Rat::from_int(m.clone()).checked_div(&lead);
    let mut roots = Vec::new();
    if total == 0 {
        return Ok(roots);
    }
    // Double an end until every root lies in (-high / L, high / L].
    let mut high = Int::one();
    let (v_low, v_high) = loop {
        round(b)?;
        let low = at(&high.neg()).map_err(|_| Fail::NoMethod)?;
        let top = at(&high).map_err(|_| Fail::NoMethod)?;
        let v_low = sturm::variations(&seq, x, Some(&low), true, b)?;
        let v_high = sturm::variations(&seq, x, Some(&top), false, b)?;
        if v_low.checked_sub(v_high) == Some(total) {
            break (v_low, v_high);
        }
        high = &high + &high;
    };
    let two = Int::from_i64(2);
    let mut stack = vec![(high.neg(), v_low, high, v_high)];
    while let Some((lo, vl, hi, vh)) = stack.pop() {
        round(b)?;
        if vl <= vh {
            continue;
        }
        if (&hi - &lo).is_one() {
            let r = at(&hi).map_err(|_| Fail::NoMethod)?;
            if eval_at(&whole, x, &r, b)?.is_zero() {
                roots.push(r);
            }
            continue;
        }
        let mid = (&lo + &hi).div_floor(&two).map_err(|_| Fail::NoMethod)?;
        let point = at(&mid).map_err(|_| Fail::NoMethod)?;
        let vm = sturm::variations(&seq, x, Some(&point), false, b)?;
        stack.push((mid.clone(), vm, hi, vh));
        stack.push((lo, vl, mid, vm));
    }
    Ok(roots)
}

/// A factor of `q` for `solve`: Kronecker's method at the points where `q` is smallest, then
/// at the points of [`split`]; each on a share of the steps left, `None` when spent.
fn split_near(q: &Poly, x: &Symbol, b: &mut Budget) -> R<Option<Poly>> {
    let near = within_share(b, 2, |b| {
        let points = smallest_points(q, x, b)?;
        split_at(q, x, &points, b)
    })?;
    if let Some(Some(f)) = near {
        return Ok(Some(f));
    }
    Ok(within_share(b, 2, |b| split(q, x, b))?.flatten())
}

/// The factors `solve` uses: the linear factor of each rational root, found directly, then
/// Kronecker's method ([`split_near`]) on what remains. Not every factor need be irreducible.
fn solve_parts(p: &Poly, x: &Symbol, b: &mut Budget) -> R<Vec<Poly>> {
    let mut rest = linear::primitive(p, b)?;
    let mut out = Vec::new();
    let var = Poly::symbol(x.clone());
    let found = within_share(b, 2, |b| rational_roots(&rest, x, b))?;
    for r in found.unwrap_or_default() {
        let line = linear::primitive(&var.sub(&Poly::constant(r), b)?, b)?;
        while let Some(q) = rest.div_exact(&line, b)? {
            round(b)?;
            out.push(line.clone());
            rest = q;
        }
    }
    let mut todo = vec![rest];
    while let Some(q) = todo.pop() {
        round(b)?;
        if q.degree_in(x) > 1
            && let Some(f) = split_near(&q, x, b)?
        {
            let rest = q.div_exact(&f, b)?.ok_or(Fail::NoMethod)?;
            todo.extend([rest, f]);
        } else if q.degree_in(x) > 0 {
            out.push(linear::primitive(&q, b)?);
        }
    }
    Ok(out)
}

fn parts(p: &Poly, x: &Symbol, b: &mut Budget) -> R<Vec<Poly>> {
    let mut todo = vec![p.clone()];
    let mut out = Vec::new();
    while let Some(q) = todo.pop() {
        round(b)?;
        if q.degree_in(x) > 1
            && let Some(f) = within_share(b, 2, |b| split(&q, x, b))?.flatten()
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

/// The factors `factor` and `partial_fractions` use: those of [`parts`], with each of degree
/// two or more that has rational roots replaced by the linear factor of each root, rising,
/// repeated by its multiplicity, then the [`parts`] of what remains. The roots are sought on a
/// share of the steps left; a factor stays whole when that share runs out.
fn factor_parts(p: &Poly, x: &Symbol, b: &mut Budget) -> R<Vec<Poly>> {
    let var = Poly::symbol(x.clone());
    let mut out = Vec::new();
    for q in parts(p, x, b)? {
        round(b)?;
        if q.degree_in(x) < 2 {
            out.push(q);
            continue;
        }
        let roots = within_share(b, 2, |b| rational_roots(&q, x, b))?.unwrap_or_default();
        if roots.is_empty() {
            out.push(q);
            continue;
        }
        let mut rest = q;
        for r in roots {
            let line = linear::primitive(&var.sub(&Poly::constant(r), b)?, b)?;
            while let Some(d) = rest.div_exact(&line, b)? {
                round(b)?;
                out.push(line.clone());
                rest = d;
            }
        }
        out.extend(parts(&rest, x, b)?);
    }
    Ok(out)
}

/// The real roots of `p`, in `x` alone with numeric coefficients and not zero, that the
/// factors give exactly, in rising order, and the number of its distinct real roots (Sturm).
pub(super) fn real_roots(p: &Poly, x: &Symbol, b: &mut Budget) -> R<(Vec<ExactValue>, usize)> {
    let count = sturm::count(p, x, None, b)?;
    let mut roots = Vec::new();
    if count == 0 {
        return Ok((roots, 0));
    }
    for q in solve_parts(p, x, b)? {
        if q.degree_in(x) <= 2
            && let Roots::Values(v) = poly_roots(&q, x, b)?
        {
            roots.extend(v)
        }
    }
    sort_distinct(&mut roots, b)?;
    Ok((roots, count))
}

pub(super) fn solve(p: &Poly, x: &Symbol, b: &mut Budget) -> R<SolveOutcome> {
    let (roots, count) = real_roots(p, x, b)?;
    if count == 0 {
        return Ok(super::complete_none());
    }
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
    let factors = factor_parts(&p, &x, b)?;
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
    for part in factor_parts(d, &x, b)? {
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

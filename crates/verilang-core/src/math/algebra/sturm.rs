//! Distinct real roots over the rationals. The signs just outside the
//! endpoints include roots on both ends, even with repeated factors.
use super::{Fail, R, eval_at, round};
use crate::budget::Budget;
use crate::formula::{Monomial, Poly, Symbol};
use crate::num::Rat;

pub(super) fn div_rem(p: &Poly, d: &Poly, x: &Symbol, b: &mut Budget) -> R<(Poly, Poly)> {
    let mut r = p.clone();
    let mut q = Poly::zero();
    let (_, lead) = d.leading().ok_or(Fail::NoMethod)?;
    let degree = d.degree_in(x);
    while let Some((m, c)) = r.leading() {
        round(b)?;
        let Some(e) = m.exponent(x).checked_sub(degree) else {
            break;
        };
        let k = c.checked_div(lead).map_err(|_| Fail::NoMethod)?;
        b.charge_other_op(&[c, lead, &k])?;
        let t = Poly::term(Monomial::power(x.clone(), e), k);
        r = r.sub(&d.mul(&t, b)?, b)?;
        q = q.add(&t, b)?;
    }
    Ok((q, r))
}

fn derivative(p: &Poly, x: &Symbol, b: &mut Budget) -> R<Poly> {
    let mut terms = Vec::new();
    for (m, c) in p.terms() {
        round(b)?;
        let e = m.exponent(x);
        if e != 0 {
            terms.push((Monomial::power(x.clone(), e - 1), c * &Rat::from_u64(e)))
        }
    }
    Ok(Poly::from_terms(terms, b)?)
}

fn sign(p: &Poly, x: &Symbol, end: Option<&Rat>, left: bool, b: &mut Budget) -> R<i8> {
    if let Some(point) = end {
        let mut t = p.clone();
        let mut flip = false;
        loop {
            let s = eval_at(&t, x, point, b)?.signum();
            if s != 0 {
                return Ok(if flip { -s } else { s });
            }
            t = derivative(&t, x, b)?;
            if t.is_zero() {
                return Err(Fail::NoMethod);
            }
            flip ^= left;
        }
    }
    let (m, c) = p.leading().ok_or(Fail::NoMethod)?;
    Ok(if left && m.exponent(x) % 2 == 1 {
        -c.signum()
    } else {
        c.signum()
    })
}

/// The square-free part of `p` (in `x` alone, not constant): `p / gcd(p, p')`, with the same
/// distinct roots, each once.
pub(super) fn square_free(p: &Poly, x: &Symbol, b: &mut Budget) -> R<Poly> {
    let mut a = p.clone();
    let mut c = derivative(p, x, b)?;
    while !c.is_zero() {
        round(b)?;
        let (_, r) = div_rem(&a, &c, x, b)?;
        (a, c) = (c, r);
    }
    if a.degree_in(x) == 0 {
        return Ok(p.clone());
    }
    let (q, r) = div_rem(p, &a, x, b)?;
    if !r.is_zero() {
        return Err(Fail::NoMethod);
    }
    Ok(q)
}

/// The Sturm sequence of a square-free `p`: `p`, `p'`, then each negated remainder until one
/// is zero.
pub(super) fn sequence(p: &Poly, x: &Symbol, b: &mut Budget) -> R<Vec<Poly>> {
    let mut seq = vec![p.clone()];
    let mut next = derivative(p, x, b)?;
    while !next.is_zero() {
        round(b)?;
        let last = seq.last().ok_or(Fail::NoMethod)?;
        let (_, r) = div_rem(last, &next, x, b)?;
        seq.push(next);
        next = r.neg(b)?;
    }
    Ok(seq)
}

/// The sign changes of a Sturm sequence at a point, zeros left out; `None` is minus infinity
/// with `left`, plus infinity otherwise. For a square-free `p`, the changes at `a` less those
/// at `b` are the roots in `a < x <= b`.
pub(super) fn variations(
    seq: &[Poly],
    x: &Symbol,
    at: Option<&Rat>,
    left: bool,
    b: &mut Budget,
) -> R<usize> {
    let mut prev = 0;
    let mut changes = 0;
    for p in seq {
        round(b)?;
        let s = match at {
            Some(point) => eval_at(p, x, point, b)?.signum(),
            None => sign(p, x, None, left, b)?,
        };
        if s != 0 {
            if prev != 0 && prev != s {
                changes += 1;
            }
            prev = s;
        }
    }
    Ok(changes)
}

/// Sturm variations on a closed interval or the entire real line.
pub(crate) fn count(p: &Poly, x: &Symbol, range: Option<(&Rat, &Rat)>, b: &mut Budget) -> R<usize> {
    if range.is_some_and(|(a, z)| a > z) {
        return Ok(0);
    }
    if p.is_zero() || p.symbols().iter().any(|s| s != x) {
        return Err(Fail::NoMethod);
    }
    let mut first = p.clone();
    let mut second = derivative(p, x, b)?;
    let mut prev = [0, 0];
    let mut changes = [0usize, 0];
    loop {
        round(b)?;
        for i in 0..2 {
            let s = sign(
                &first,
                x,
                range.map(|(l, r)| if i == 0 { l } else { r }),
                i == 0,
                b,
            )?;
            if prev[i] != 0 && prev[i] != s {
                changes[i] += 1
            }
            prev[i] = s;
        }
        if second.is_zero() {
            break;
        }
        let (_, r) = div_rem(&first, &second, x, b)?;
        first = second;
        second = r.neg(b)?;
    }
    changes[0].checked_sub(changes[1]).ok_or(Fail::NoMethod)
}

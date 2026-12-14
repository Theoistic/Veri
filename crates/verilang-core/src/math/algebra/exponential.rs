//! Exponential with an exact answer, such as `2^x = 32`: compare powers of the same base.
//!
//! Table row "Exponential with an exact answer | Compare powers of the same base | Always, when
//! the method applies | Algebra". The method applies to exactly these shapes, after constants are
//! folded:
//!
//! - `b^E = c`, either way round: `b` a positive fraction other than 1, `E` a polynomial that
//!   holds the unknown, `c` a number. Write `b = g^m` with `g` not itself a whole power of a
//!   fraction and `m` as large as possible. If `c <= 0` there is no solution (`b^E > 0`). If
//!   `c = g^n` for a whole `n`, then, `g^y` being one-to-one, the equation is `m E = n`.
//!   Otherwise `c` is no rational power of `b` and the answer has no exact form: `unknown`.
//! - `b1^E1 = b2^E2` with both bases positive fractions other than 1 and the same `g`
//!   (`b1 = g^m1`, `b2 = g^m2`): the equation is `m1 E1 = m2 E2`.
//!
//! The resulting polynomial equation goes to `linear` or `quadratic` as any polynomial does, so
//! symbols in the exponent get their conditions (`2^(a * x) = 8` gives `x = 3 / a, if a != 0`)
//! and the completeness is theirs: `Complete`. Any other shape (`2^x - 32 = 0`, `3 * 2^x = 24`,
//! a negative base, bases with different roots such as `2^x = 3^x`) is `unknown`.

use crate::budget::Budget;
use crate::engine::SolveOutcome;
use crate::formula::{Formula, Kind, Poly, Symbol};
use crate::num::{Int, Rat};

use super::classify::polynomial;
use super::{Fail, R, complete_none, mentions, rational_value, round};

/// Bases whose numerator or denominator is longer than this many bits are not searched for a
/// root: `unknown`.
const MAX_BASE_BITS: u64 = 4096;

/// One side: `b^E` with `b = g^m`, or a number.
enum Side {
    Power { g: Rat, m: Int, exponent: Formula },
    Number(Rat),
}

/// Solves `lhs = rhs` (constants folded) for `x`.
pub(super) fn solve(
    lhs: &Formula,
    rhs: &Formula,
    x: &Symbol,
    budget: &mut Budget,
) -> R<SolveOutcome> {
    let (lhs, rhs) = if let Some(target) = rational_value(rhs, budget)? {
        isolate(lhs, target, budget)?
    } else if let Some(target) = rational_value(lhs, budget)? {
        isolate(rhs, target, budget)?
    } else {
        (lhs.clone(), rhs.clone())
    };
    let l = side(&lhs, x, budget)?;
    let r = side(&rhs, x, budget)?;
    let (g1, m1, e1, other) = match (l, r) {
        (Side::Power { g, m, exponent }, other) | (other, Side::Power { g, m, exponent }) => {
            (g, m, exponent, other)
        }
        (Side::Number(_), Side::Number(_)) => return Err(Fail::NoMethod),
    };
    // m1 E1 - (m2 E2 or n) = 0.
    let left = scaled(&e1, &m1, budget)?;
    let right = match other {
        Side::Power { g, m, exponent } => {
            if g != g1 {
                return Err(Fail::NoMethod);
            }
            scaled(&exponent, &m, budget)?
        }
        Side::Number(c) => {
            if c.signum() <= 0 {
                return Ok(complete_none());
            }
            let n = log_whole(&g1, &c, budget)?;
            Poly::constant(Rat::from_int(n))
        }
    };
    let p = left.sub(&right, budget)?;
    polynomial(&p, &Poly::constant(Rat::one()), x, budget)
}

/// `m E` as a polynomial; an exponent that is not a polynomial is [`Fail::NoMethod`].
fn scaled(e: &Formula, m: &Int, budget: &mut Budget) -> R<Poly> {
    let Some(f) = crate::formula::RatFun::from_formula(e, budget)? else {
        return Err(Fail::NoMethod);
    };
    let Some(p) = f.as_poly(budget)? else {
        return Err(Fail::NoMethod);
    };
    Ok(p.scale(&Rat::from_int(m.clone()), budget)?)
}

/// Reads one side.
fn side(f: &Formula, x: &Symbol, budget: &mut Budget) -> R<Side> {
    if !f.has_symbols() {
        return match rational_value(f, budget)? {
            Some(c) => Ok(Side::Number(c)),
            None => Err(Fail::NoMethod),
        };
    }
    let Kind::Pow(base, exponent) = f.kind() else {
        return Err(Fail::NoMethod);
    };
    if !mentions(exponent, x, budget)? {
        return Err(Fail::NoMethod);
    }
    let Some(b) = rational_value(base, budget)? else {
        return Err(Fail::NoMethod);
    };
    if b.signum() <= 0 || b.is_one() {
        return Err(Fail::NoMethod);
    }
    let (g, m) = primitive_root(&b, budget)?;
    Ok(Side::Power {
        g,
        m,
        exponent: exponent.clone(),
    })
}

/// `b = g^m` with `g > 1` not itself a whole power of a fraction, for a positive `b` other
/// than 1 (`m` is negative when `b < 1`). Tries every root from the bit length down to 2, one
/// round each.
fn primitive_root(b: &Rat, budget: &mut Budget) -> R<(Rat, Int)> {
    let bits = b.bit_len();
    if bits > MAX_BASE_BITS {
        return Err(Fail::NoMethod);
    }
    let mut found = (b.clone(), Int::one());
    let mut m = bits;
    while m >= 2 {
        round(budget)?;
        budget.charge_other_op(&[b])?;
        if let Some(g) = b.root_exact(m) {
            found = (g, Int::from_u64(m));
            break;
        }
        m -= 1;
    }
    let (g, m) = found;
    if g < Rat::one() {
        Ok((g.recip().map_err(|_| Fail::NoMethod)?, m.neg()))
    } else {
        Ok((g, m))
    }
}

/// The whole `n` with `g^n = c`, for `g > 0` other than 1 and `c > 0`; [`Fail::NoMethod`] when
/// there is none. Multiplies up from 1 towards `c`, one round per power, never past `c`.
fn log_whole(g: &Rat, c: &Rat, budget: &mut Budget) -> R<Int> {
    let one = Rat::one();
    if c.is_one() {
        return Ok(Int::zero());
    }
    // Walk with a base above 1 towards a target above 1, then fix the sign.
    let (base, flip_g) = if *g > one {
        (g.clone(), false)
    } else {
        (g.recip().map_err(|_| Fail::NoMethod)?, true)
    };
    let (target, flip_c) = if *c > one {
        (c.clone(), false)
    } else {
        (c.recip().map_err(|_| Fail::NoMethod)?, true)
    };
    let mut power = base.clone();
    let mut n: u64 = 1;
    loop {
        round(budget)?;
        if power == target {
            break;
        }
        if power > target {
            return Err(Fail::NoMethod);
        }
        let next = &power * &base;
        budget.charge_other_op(&[&power, &base, &next])?;
        budget.check_digits(&next)?;
        power = next;
        n = n.checked_add(1).ok_or(Fail::NoMethod)?;
    }
    let n = Int::from_u64(n);
    Ok(if flip_g != flip_c { n.neg() } else { n })
}

// Undo invertible scalar operations around the power. Substitution
// still tests the original relation, including the scale and offset.
fn isolate(mut term: &Formula, mut target: Rat, b: &mut Budget) -> R<(Formula, Formula)> {
    loop {
        round(b)?;
        let (next, t) = match term.kind() {
            Kind::Neg(a) => (a, target.neg()),
            Kind::Add(a, c) | Kind::Mul(a, c) | Kind::Sub(a, c) | Kind::Div(a, c) => {
                let (inner, k, right) = if let Some(k) = rational_value(c, b)? {
                    (a, k, true)
                } else if let Some(k) = rational_value(a, b)? {
                    (c, k, false)
                } else {
                    break;
                };
                let t = match term.kind() {
                    Kind::Add(..) => &target - &k,
                    Kind::Sub(..) if right => &target + &k,
                    Kind::Sub(..) => &k - &target,
                    Kind::Mul(..) => target.checked_div(&k).map_err(|_| Fail::NoMethod)?,
                    Kind::Div(..) if right && !k.is_zero() => &target * &k,
                    _ => break,
                };
                (inner, t)
            }
            _ => break,
        };
        b.charge_other_op(&[&t, &target])?;
        b.check_digits(&t)?;
        target = t;
        term = next;
    }
    Ok((term.clone(), Formula::num(target)))
}

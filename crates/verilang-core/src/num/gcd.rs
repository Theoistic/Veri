//! Greatest common divisor: Lehmer's algorithm on 64-bit leading parts, finished by Euclid on
//! `u128`.
//!
//! Every step replaces `(u, v)` by a unimodular combination of them, which keeps the gcd. A
//! step whose combination would come out negative, which Lehmer's conditions rule out, falls
//! back to one plain Euclid step instead, so the result never depends on those conditions.

use super::nat::Nat;

/// `gcd(a, b)`; `gcd(0, 0) = 0`.
pub(super) fn gcd(a: &Nat, b: &Nat) -> Nat {
    // One limb against any size: one pass of remainders, then Euclid on u128.
    for (big, small) in [(a, b), (b, a)] {
        if let Some(s) = small.to_u64().filter(|&s| s != 0) {
            let r = big.rem_u64(s).unwrap_or(0);
            return Nat::from_u128(gcd_u128(u128::from(s), u128::from(r)));
        }
    }
    let (mut u, mut v) = if a >= b {
        (a.clone(), b.clone())
    } else {
        (b.clone(), a.clone())
    };
    // Invariant: u >= v.
    while !v.is_zero() {
        if let (Some(x), Some(y)) = (u.to_u128(), v.to_u128()) {
            return Nat::from_u128(gcd_u128(x, y));
        }
        match lehmer_step(&u, &v) {
            Some((nu, nv)) => {
                u = nu;
                v = nv;
            }
            None => {
                let r = match u.div_rem(&v) {
                    Ok((_, r)) => r,
                    Err(_) => return u,
                };
                u = v;
                v = r;
            }
        }
        if u < v {
            std::mem::swap(&mut u, &mut v);
        }
    }
    u
}

/// Euclid's algorithm on `u128`.
pub(super) fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// One Lehmer step (Knuth, TAOCP vol. 2, 4.5.2, algorithm L) for `u >= v`, `u` above two
/// limbs. `None` when the leading parts give no combination, or a check fails; the caller then
/// takes one Euclid step.
fn lehmer_step(u: &Nat, v: &Nat) -> Option<(Nat, Nat)> {
    let shift = u.bit_len().checked_sub(64)?;
    let mut uh = i128::from(u.shr(shift).to_u64()?);
    let mut vh = i128::from(v.shr(shift).to_u64()?);
    let (mut a, mut b, mut c, mut d) = (1i128, 0i128, 0i128, 1i128);
    loop {
        if vh + c == 0 || vh + d == 0 {
            break;
        }
        let q = (uh + a) / (vh + c);
        if q != (uh + b) / (vh + d) {
            break;
        }
        let t = a - q * c;
        a = c;
        c = t;
        let t = b - q * d;
        b = d;
        d = t;
        let t = uh - q * vh;
        uh = vh;
        vh = t;
    }
    if b == 0 {
        return None;
    }
    let nu = combine(u, a, v, b)?;
    let nv = combine(u, c, v, d)?;
    // Progress check: a valid step always lands below u.
    if nu >= *u || nv >= *u {
        return None;
    }
    Some((nu, nv))
}

/// `x·u + y·v` for cofactors of opposite signs (or one zero), when the result is not
/// negative.
fn combine(u: &Nat, x: i128, v: &Nat, y: i128) -> Option<Nat> {
    let xu = u.mul_u64(u64::try_from(x.unsigned_abs()).ok()?);
    let yv = v.mul_u64(u64::try_from(y.unsigned_abs()).ok()?);
    match (x >= 0, y >= 0) {
        (true, true) => Some(&xu + &yv),
        (true, false) => xu.checked_sub(&yv),
        (false, true) => yv.checked_sub(&xu),
        (false, false) => None,
    }
}

/// Plain Euclid with full divisions; the tests' reference for [`gcd`].
#[cfg(test)]
pub(super) fn gcd_euclid(a: &Nat, b: &Nat) -> Nat {
    let mut u = a.clone();
    let mut v = b.clone();
    while !v.is_zero() {
        let r = u.div_rem(&v).map(|(_, r)| r).unwrap_or_default();
        u = v;
        v = r;
    }
    u
}

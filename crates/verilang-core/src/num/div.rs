//! Division by Knuth's algorithm D; `div` and `mod` with floor semantics.
//!
//! This file divides limb slices with truncation. Floor semantics for signed values are built
//! on it in `int.rs` (`Int::div_rem_floor`) and `rat.rs` (`Rat::div_floor`, `Rat::mod_floor`).

use super::nat::{cmp_limbs, strip, trim};
use std::cmp::Ordering;

/// `(q, r)` with `u = q * v + r` and `r < v`, both trimmed; `None` when `v` is zero.
pub(super) fn div_rem(u: &[u64], v: &[u64]) -> Option<(Vec<u64>, Vec<u64>)> {
    let u = strip(u);
    let v = strip(v);
    match v.len() {
        0 => None,
        1 => {
            let d = v.first().copied().unwrap_or(1);
            let (q, r) = div_rem_small(u, d);
            let mut r = vec![r];
            trim(&mut r);
            Some((q, r))
        }
        _ => {
            if cmp_limbs(u, v) == Ordering::Less {
                return Some((Vec::new(), u.to_vec()));
            }
            Some(knuth_d(u, v, &mut None))
        }
    }
}

/// Division by one limb `d > 0`: the quotient, trimmed, and the remainder.
pub(super) fn div_rem_small(u: &[u64], d: u64) -> (Vec<u64>, u64) {
    let d = u128::from(d.max(1));
    let mut q = vec![0u64; u.len()];
    let mut rem = 0u128;
    for (i, &l) in u.iter().enumerate().rev() {
        let cur = (rem << 64) | u128::from(l);
        if let Some(cell) = q.get_mut(i) {
            *cell = (cur / d) as u64;
        }
        rem = cur % d;
    }
    trim(&mut q);
    (q, rem as u64)
}

/// Algorithm D (Knuth, TAOCP vol. 2, 4.3.1) for `v.len() >= 2`, `u >= v`, both stripped.
///
/// `add_backs`, when given, counts how many times step D6 (add back) ran; the tests use it to
/// confirm that the committed add-back vectors reach that step.
pub(super) fn knuth_d(u: &[u64], v: &[u64], add_backs: &mut Option<usize>) -> (Vec<u64>, Vec<u64>) {
    let n = v.len();
    if n < 2 || u.len() < n {
        // Outside the contract; `div_rem` never calls it so.
        return (Vec::new(), u.to_vec());
    }
    let m = u.len() - n;
    let top = v.last().copied().unwrap_or(1);
    let s = top.leading_zeros();
    // D1: normalise so the divisor's top bit is set.
    let vn = shift_left(v, s, n);
    let mut un = shift_left(u, s, u.len() + 1);
    let mut q = vec![0u64; m + 1];
    let b: u128 = 1 << 64;
    let d1 = u128::from(vn[n - 1]);
    let d2 = u128::from(vn[n - 2]);
    for j in (0..=m).rev() {
        // D3: estimate qhat from the top two limbs, then correct it with the third.
        let num = (u128::from(un[j + n]) << 64) | u128::from(un[j + n - 1]);
        let mut qhat = num / d1;
        let mut rhat = num % d1;
        while qhat >= b || qhat * d2 > ((rhat << 64) | u128::from(un[j + n - 2])) {
            qhat -= 1;
            rhat += d1;
            if rhat >= b {
                break;
            }
        }
        // D4: multiply and subtract.
        let mut borrow: i128 = 0;
        for i in 0..n {
            let p = qhat * u128::from(vn[i]);
            let t = i128::from(un[i + j]) - borrow - i128::from(p as u64);
            un[i + j] = t as u64;
            borrow = (p >> 64) as i128 - (t >> 64);
        }
        let t = i128::from(un[j + n]) - borrow;
        un[j + n] = t as u64;
        q[j] = qhat as u64;
        // D5, D6: if the result went negative, qhat was one too large; add v back.
        if t < 0 {
            if let Some(count) = add_backs.as_mut() {
                *count += 1;
            }
            q[j] = q[j].wrapping_sub(1);
            let mut carry = 0u128;
            for i in 0..n {
                let t = u128::from(un[i + j]) + u128::from(vn[i]) + carry;
                un[i + j] = t as u64;
                carry = t >> 64;
            }
            un[j + n] = un[j + n].wrapping_add(carry as u64);
        }
    }
    // D8: unnormalise the remainder.
    let mut r = vec![0u64; n];
    for i in 0..n {
        r[i] = if s == 0 {
            un[i]
        } else {
            (un[i] >> s) | (un[i + 1] << (64 - s))
        };
    }
    trim(&mut q);
    trim(&mut r);
    (q, r)
}

/// `a << s` (`s < 64`) written into `len` limbs; `len` is at least `a.len()`, plus one when a
/// carry out of the top limb must be kept.
fn shift_left(a: &[u64], s: u32, len: usize) -> Vec<u64> {
    let mut out = vec![0u64; len.max(a.len())];
    let mut carry = 0u64;
    for (i, &x) in a.iter().enumerate() {
        if s == 0 {
            out[i] = x;
        } else {
            out[i] = (x << s) | carry;
            carry = x >> (64 - s);
        }
    }
    if let Some(cell) = out.get_mut(a.len()) {
        *cell = carry;
    }
    out
}

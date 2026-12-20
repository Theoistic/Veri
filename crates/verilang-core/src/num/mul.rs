//! Multiplication: schoolbook, then Karatsuba from a fixed threshold of 32 limbs.
//!
//! The threshold changes speed only, never a result or a cost.

use super::nat::{add_into, add_limbs, sub_limbs, trim};

/// Both operands need at least this many limbs before Karatsuba is used.
pub(super) const KARATSUBA_THRESHOLD: usize = 32;

/// `a * b`, trimmed. Either operand may carry leading zero limbs.
pub(super) fn mul(a: &[u64], b: &[u64]) -> Vec<u64> {
    let a = super::nat::strip(a);
    let b = super::nat::strip(b);
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    if short.is_empty() {
        return Vec::new();
    }
    if short.len() < KARATSUBA_THRESHOLD {
        // The short operand outside, so the inner loop runs over the long one.
        return schoolbook(short, long);
    }
    if long.len() >= 2 * short.len() {
        // Unbalanced: multiply `short` by pieces of `long` of its own length.
        let mut out = vec![0u64; long.len() + short.len() + 1];
        for (i, piece) in long.chunks(short.len()).enumerate() {
            let p = mul(piece, short);
            if let Some(dst) = out.get_mut(i * short.len()..) {
                add_into(dst, &p);
            }
        }
        trim(&mut out);
        return out;
    }
    karatsuba(long, short)
}

/// Schoolbook multiplication, trimmed. Used below the threshold and by the tests as the
/// reference for Karatsuba.
pub(super) fn schoolbook(a: &[u64], b: &[u64]) -> Vec<u64> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u64; a.len() + b.len()];
    for (i, &x) in a.iter().enumerate() {
        if x == 0 {
            continue;
        }
        let mut carry = 0u128;
        let Some(row) = out.get_mut(i..) else {
            continue;
        };
        let mut cells = row.iter_mut();
        for &y in b {
            if let Some(cell) = cells.next() {
                // x*y + cell + carry <= (2^64-1)^2 + 2(2^64-1) = 2^128 - 1.
                let t = u128::from(x) * u128::from(y) + u128::from(*cell) + carry;
                *cell = t as u64;
                carry = t >> 64;
            }
        }
        if let Some(cell) = cells.next() {
            *cell = carry as u64;
        }
    }
    trim(&mut out);
    out
}

/// Karatsuba for `long.len() >= short.len() >= KARATSUBA_THRESHOLD` and
/// `long.len() < 2 * short.len()`.
fn karatsuba(long: &[u64], short: &[u64]) -> Vec<u64> {
    let m = long.len() / 2;
    let (a0, a1) = long.split_at(m);
    let (b0, b1) = short.split_at(m.min(short.len()));
    if b1.is_empty() {
        return schoolbook(long, short);
    }
    let z0 = mul(a0, b0);
    let z2 = mul(a1, b1);
    let sa = add_limbs(a0, a1);
    let sb = add_limbs(b0, b1);
    let z1 = sub_limbs(&sub_limbs(&mul(&sa, &sb), &z0), &z2);
    let mut out = vec![0u64; long.len() + short.len() + 1];
    add_into(&mut out, &z0);
    if let Some(dst) = out.get_mut(m..) {
        add_into(dst, &z1);
    }
    if let Some(dst) = out.get_mut(2 * m..) {
        add_into(dst, &z2);
    }
    trim(&mut out);
    out
}

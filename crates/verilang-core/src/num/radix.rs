//! Decimal parse and print, and exact comparison with powers of ten.
//!
//! Printing splits the number by powers `10^(19·2^i)` (divide and conquer); with the quadratic
//! algorithm D below it this costs about `limbs² / 2` multiply-adds, a few milliseconds for
//! 100 000 digits. Parsing is Horner's rule over 19-digit chunks, about as fast.

use std::cmp::Ordering;

use super::NumError;
use super::nat::{Nat, mul_add_small};
use super::pow::pow_nat;

/// `10^19`, the largest power of ten in a `u64`.
const TEN19: u64 = 10_000_000_000_000_000_000;
/// Numbers with at most this many limbs are printed by repeated short division.
const BASE_LIMBS: usize = 30;

/// Decimal digits of `n`, `"0"` for zero.
pub(super) fn to_decimal(n: &Nat) -> String {
    if let Some(v) = n.to_u128() {
        return v.to_string();
    }
    // powers[i] = 10^(19·2^i), up to the first whose size passes half of n.
    let mut powers = vec![Nat::from_u64(TEN19)];
    while let Some(last) = powers.last() {
        if last.as_limbs().len() * 2 > n.as_limbs().len() + 1 {
            break;
        }
        let next = last * last;
        powers.push(next);
    }
    let mut out = String::with_capacity(n.as_limbs().len() * 20);
    write_rec(n, 0, &powers, &mut out);
    out
}

/// Writes `n` padded with leading zeros to `width` digits (`width` 0: no padding, and `n` is
/// not zero). The recursion depth is the number of powers, logarithmic in the size of `n`.
fn write_rec(n: &Nat, width: usize, powers: &[Nat], out: &mut String) {
    if n.as_limbs().len() <= BASE_LIMBS {
        write_base(n, width, out);
        return;
    }
    // The largest power at most about half the size of n; it is smaller than n.
    let mut i = 0usize;
    while let Some(p) = powers.get(i + 1) {
        if p.as_limbs().len() * 2 > n.as_limbs().len() + 1 {
            break;
        }
        i += 1;
    }
    let Some(p) = powers.get(i) else {
        write_base(n, width, out);
        return;
    };
    let Ok((hi, lo)) = n.div_rem(p) else {
        return;
    };
    let lo_width = 19usize << i;
    let hi_width = if width == 0 {
        0
    } else {
        width.saturating_sub(lo_width)
    };
    if width == 0 || !hi.is_zero() || hi_width > 0 {
        write_rec(&hi, hi_width, powers, out);
    }
    write_rec(&lo, lo_width, powers, out);
}

/// Short division by `10^19` for a small number, padded to `width`.
fn write_base(n: &Nat, width: usize, out: &mut String) {
    let mut chunks = Vec::new();
    let mut limbs = n.as_limbs().to_vec();
    while !limbs.is_empty() {
        let (q, r) = super::div::div_rem_small(&limbs, TEN19);
        chunks.push(r);
        limbs = q;
    }
    let mut digits = String::new();
    for (k, c) in chunks.iter().rev().enumerate() {
        if k == 0 {
            digits.push_str(&c.to_string());
        } else {
            digits.push_str(&format!("{c:019}"));
        }
    }
    if digits.is_empty() && width == 0 {
        digits.push('0');
    }
    for _ in digits.len()..width {
        out.push('0');
    }
    out.push_str(&digits);
}

/// Reads ASCII digits; empty text or any other character is [`NumError::InvalidText`].
pub(super) fn parse_decimal(text: &str) -> Result<Nat, NumError> {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return Err(NumError::InvalidText);
    }
    let first = bytes.len() % 19;
    let mut limbs: Vec<u64> = Vec::with_capacity(bytes.len() / 19 + 1);
    let mut start = 0usize;
    let mut end = if first == 0 { 19 } else { first };
    while let Some(chunk) = bytes.get(start..end) {
        let mut value = 0u64;
        for &b in chunk {
            value = value * 10 + u64::from(b - b'0');
        }
        let scale = if start == 0 {
            1
        } else {
            10u64.pow(chunk.len() as u32)
        };
        mul_add_small(&mut limbs, scale, value);
        start = end;
        end += 19;
    }
    Ok(Nat::from_limbs(limbs))
}

/// `10^k` exactly. The caller bounds `k`.
pub(super) fn pow10(k: u64) -> Nat {
    pow_nat(&Nat::from_u64(5), k).shl(k)
}

/// A bound on a positive real as `m · 2^e` with `2^63 <= m < 2^64`.
#[derive(Clone, Copy)]
struct Approx {
    m: u64,
    e: i64,
}

/// The product of two bounds, rounded down (`up == false`) or up.
fn approx_mul(a: Approx, b: Approx, up: bool) -> Approx {
    let p = u128::from(a.m) * u128::from(b.m);
    let shift = if p >> 127 == 1 { 64 } else { 63 };
    let mut m = p >> shift;
    if up && (p & ((1u128 << shift) - 1)) != 0 {
        m += 1;
    }
    let mut e = a.e.saturating_add(b.e).saturating_add(shift);
    if m >> 64 == 1 {
        m >>= 1;
        e = e.saturating_add(1);
    }
    Approx { m: m as u64, e }
}

/// Lower and upper bounds on `10^k`, by square-and-multiply with directed rounding. The
/// relative gap is below `2^-55` for every `k`.
fn pow10_bounds(k: u64) -> (Approx, Approx) {
    let ten = Approx {
        m: 0xA000_0000_0000_0000,
        e: -60,
    };
    let one = Approx { m: 1 << 63, e: -63 };
    let (mut lo, mut hi) = (one, one);
    for bit in (0..64 - k.leading_zeros()).rev() {
        lo = approx_mul(lo, lo, false);
        hi = approx_mul(hi, hi, true);
        if (k >> bit) & 1 == 1 {
            lo = approx_mul(lo, ten, false);
            hi = approx_mul(hi, ten, true);
        }
    }
    (lo, hi)
}

/// Compares `n` with `10^k` exactly. Uses 64-bit bounds on `10^k` and computes `10^k` only when
/// the top bits of `n` fall between them.
pub(super) fn cmp_pow10(n: &Nat, k: u64) -> Ordering {
    if k <= 38 {
        let p = 10u128.pow(k as u32);
        return match n.to_u128() {
            Some(v) => v.cmp(&p),
            None => Ordering::Greater,
        };
    }
    let (lo, hi) = pow10_bounds(k);
    // For k > 38 both exponents are positive: 10^k > 2^126.
    if let (Ok(le), Ok(he)) = (u64::try_from(lo.e), u64::try_from(hi.e)) {
        // n < lo.m·2^le  <=>  floor(n / 2^le) < lo.m.
        if let Some(top) = n.shifted_u128(le)
            && top < u128::from(lo.m)
        {
            return Ordering::Less;
        }
        // floor(n / 2^he) > hi.m  =>  n >= (hi.m + 1)·2^he > 10^k.
        match n.shifted_u128(he) {
            None => return Ordering::Greater,
            Some(top) if top > u128::from(hi.m) => return Ordering::Greater,
            Some(_) => {}
        }
    }
    n.cmp(&pow10(k))
}

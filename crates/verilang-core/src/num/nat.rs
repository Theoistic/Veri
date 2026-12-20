//! `Nat`: unsigned, shared `u64` limbs, little-endian, no leading zero limb.

use std::cmp::Ordering;
use std::fmt;
use std::rc::Rc;

use super::NumError;
use super::{div, mul, radix};

/// An unsigned whole number of any size.
///
/// The limbs are little-endian and the last limb is never zero, so zero has no limbs and every
/// value has exactly one representation; the derived `Eq` and `Hash` are therefore by value.
/// The limbs are shared, so a copy of a number copies none of them.
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct Nat {
    pub(super) limbs: Rc<[u64]>,
}

/// Removes leading (most significant) zero limbs.
pub(super) fn trim(v: &mut Vec<u64>) {
    while v.last() == Some(&0) {
        v.pop();
    }
}

/// Compares two limb slices by value; either may carry leading zero limbs.
pub(super) fn cmp_limbs(a: &[u64], b: &[u64]) -> Ordering {
    let a = strip(a);
    let b = strip(b);
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

/// The slice without its leading zero limbs.
pub(super) fn strip(a: &[u64]) -> &[u64] {
    let mut n = a.len();
    while n > 0 && a.get(n - 1) == Some(&0) {
        n -= 1;
    }
    a.get(..n).unwrap_or(&[])
}

/// `a + b`, trimmed.
pub(super) fn add_limbs(a: &[u64], b: &[u64]) -> Vec<u64> {
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut out = Vec::with_capacity(long.len() + 1);
    let mut carry = 0u64;
    for (i, &x) in long.iter().enumerate() {
        let y = short.get(i).copied().unwrap_or(0);
        let (s1, c1) = x.overflowing_add(y);
        let (s2, c2) = s1.overflowing_add(carry);
        out.push(s2);
        carry = u64::from(c1) + u64::from(c2);
    }
    if carry != 0 {
        out.push(carry);
    }
    trim(&mut out);
    out
}

/// `a - b` for `a >= b`, trimmed. If `a < b` the result is `a - b` modulo a power of two; no
/// caller does that.
pub(super) fn sub_limbs(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0u64;
    for (i, &x) in a.iter().enumerate() {
        let y = b.get(i).copied().unwrap_or(0);
        let (d1, b1) = x.overflowing_sub(y);
        let (d2, b2) = d1.overflowing_sub(borrow);
        out.push(d2);
        borrow = u64::from(b1) + u64::from(b2);
    }
    trim(&mut out);
    out
}

/// Adds `src` into `dst` in place, propagating the carry inside `dst`. A carry out of the top
/// of `dst`, or limbs of `src` beyond `dst`, are dropped; callers size `dst` so neither occurs.
pub(super) fn add_into(dst: &mut [u64], src: &[u64]) {
    let mut carry = 0u64;
    for (i, d) in dst.iter_mut().enumerate() {
        let s = src.get(i).copied();
        if s.is_none() && carry == 0 {
            break;
        }
        let (s1, c1) = d.overflowing_add(s.unwrap_or(0));
        let (s2, c2) = s1.overflowing_add(carry);
        *d = s2;
        carry = u64::from(c1) + u64::from(c2);
    }
}

/// `limbs * m + a` in place.
pub(super) fn mul_add_small(limbs: &mut Vec<u64>, m: u64, a: u64) {
    let mut carry = u128::from(a);
    for l in limbs.iter_mut() {
        let t = u128::from(*l) * u128::from(m) + carry;
        *l = t as u64;
        carry = t >> 64;
    }
    if carry != 0 {
        limbs.push(carry as u64);
    }
    trim(limbs);
}

/// Bounds on `log10(2)`: `LOG10_2_LO / 10^18 < log10(2) < LOG10_2_HI / 10^18`.
const LOG10_2_LO: u128 = 301_029_995_663_981_195;
/// See [`LOG10_2_LO`].
const LOG10_2_HI: u128 = 301_029_995_663_981_196;
/// `10^18`.
const E18: u128 = 1_000_000_000_000_000_000;

impl Nat {
    /// Zero.
    pub fn zero() -> Nat {
        Nat {
            limbs: Rc::from([]),
        }
    }

    /// One.
    pub fn one() -> Nat {
        Nat {
            limbs: Rc::from([1]),
        }
    }

    /// The value of a `u64`.
    pub fn from_u64(v: u64) -> Nat {
        if v == 0 {
            Nat::zero()
        } else {
            Nat {
                limbs: Rc::from([v]),
            }
        }
    }

    /// The value of a `u128`.
    pub fn from_u128(v: u128) -> Nat {
        Nat::from_limbs(vec![v as u64, (v >> 64) as u64])
    }

    /// The value of a `usize`.
    pub fn from_usize(v: usize) -> Nat {
        Nat::from_u128(v as u128)
    }

    /// The number whose little-endian limbs are `limbs`; leading zero limbs are removed.
    pub fn from_limbs(mut limbs: Vec<u64>) -> Nat {
        trim(&mut limbs);
        Nat {
            limbs: limbs.into(),
        }
    }

    /// The little-endian limbs, with no leading zero limb (empty for zero).
    pub fn as_limbs(&self) -> &[u64] {
        &self.limbs
    }

    /// The value as a `u64`, if it fits.
    pub fn to_u64(&self) -> Option<u64> {
        match &self.limbs[..] {
            [] => Some(0),
            [a] => Some(*a),
            _ => None,
        }
    }

    /// The value as a `u128`, if it fits.
    pub fn to_u128(&self) -> Option<u128> {
        match &self.limbs[..] {
            [] => Some(0),
            [a] => Some(u128::from(*a)),
            [a, b] => Some(u128::from(*a) | (u128::from(*b) << 64)),
            _ => None,
        }
    }

    /// The value as a `usize`, if it fits.
    pub fn to_usize(&self) -> Option<usize> {
        self.to_u128().and_then(|v| usize::try_from(v).ok())
    }

    /// Whether the value is zero.
    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    /// Whether the value is one.
    pub fn is_one(&self) -> bool {
        self.limbs[..] == [1]
    }

    /// Whether the value is even (zero is even).
    pub fn is_even(&self) -> bool {
        self.limbs.first().is_none_or(|l| l & 1 == 0)
    }

    /// The size in 64-bit limbs for budget charging; zero counts as one limb.
    pub fn limbs(&self) -> usize {
        self.limbs.len().max(1)
    }

    /// The number of bits needed to write the value; 0 for zero.
    pub fn bit_len(&self) -> u64 {
        match self.limbs.last() {
            None => 0,
            Some(top) => (self.limbs.len() as u64 - 1)
                .saturating_mul(64)
                .saturating_add(u64::from(64 - top.leading_zeros())),
        }
    }

    /// The number of zero bits below the lowest one bit; 0 for zero.
    pub fn trailing_zeros(&self) -> u64 {
        let mut count = 0u64;
        for &l in self.limbs.iter() {
            if l == 0 {
                count = count.saturating_add(64);
            } else {
                return count.saturating_add(u64::from(l.trailing_zeros()));
            }
        }
        0
    }

    /// Bit `i`, counting from the least significant bit 0.
    pub fn bit(&self, i: u64) -> bool {
        let limb = usize::try_from(i / 64).ok().and_then(|k| self.limbs.get(k));
        limb.is_some_and(|l| (l >> (i % 64)) & 1 == 1)
    }

    /// `self - other`, or `None` when `other` is larger.
    pub fn checked_sub(&self, other: &Nat) -> Option<Nat> {
        if cmp_limbs(&self.limbs, &other.limbs) == Ordering::Less {
            None
        } else {
            Some(Nat {
                limbs: sub_limbs(&self.limbs, &other.limbs).into(),
            })
        }
    }

    /// `|self - other|`.
    pub fn abs_diff(&self, other: &Nat) -> Nat {
        if self >= other {
            Nat {
                limbs: sub_limbs(&self.limbs, &other.limbs).into(),
            }
        } else {
            Nat {
                limbs: sub_limbs(&other.limbs, &self.limbs).into(),
            }
        }
    }

    /// `self * m`.
    pub fn mul_u64(&self, m: u64) -> Nat {
        let mut limbs = self.limbs.to_vec();
        mul_add_small(&mut limbs, m, 0);
        Nat::from_limbs(limbs)
    }

    /// `self + a`.
    pub fn add_u64(&self, a: u64) -> Nat {
        let mut limbs = self.limbs.to_vec();
        mul_add_small(&mut limbs, 1, a);
        Nat::from_limbs(limbs)
    }

    /// Truncating division with remainder: `(q, r)` with `self = q * d + r` and `r < d`.
    pub fn div_rem(&self, d: &Nat) -> Result<(Nat, Nat), NumError> {
        div::div_rem(&self.limbs, &d.limbs)
            .map(|(q, r)| (Nat::from_limbs(q), Nat::from_limbs(r)))
            .ok_or(NumError::DivisionByZero)
    }

    /// Division by a `u64` with remainder.
    pub fn div_rem_u64(&self, d: u64) -> Result<(Nat, u64), NumError> {
        if d == 0 {
            return Err(NumError::DivisionByZero);
        }
        let (q, r) = div::div_rem_small(&self.limbs, d);
        Ok((Nat::from_limbs(q), r))
    }

    /// `self mod d` for a `u64` divisor, without building the quotient.
    pub fn rem_u64(&self, d: u64) -> Result<u64, NumError> {
        if d == 0 {
            return Err(NumError::DivisionByZero);
        }
        Ok(div::rem_small(&self.limbs, d))
    }

    /// `self * 2^bits`. The caller bounds `bits`.
    pub(super) fn shl(&self, bits: u64) -> Nat {
        if self.is_zero() {
            return Nat::zero();
        }
        let Ok(words) = usize::try_from(bits / 64) else {
            return Nat::zero();
        };
        let shift = (bits % 64) as u32;
        let mut out = vec![0u64; words];
        out.reserve(self.limbs.len() + 1);
        if shift == 0 {
            out.extend_from_slice(&self.limbs);
        } else {
            let mut carry = 0u64;
            for &l in self.limbs.iter() {
                out.push((l << shift) | carry);
                carry = l >> (64 - shift);
            }
            out.push(carry);
        }
        Nat::from_limbs(out)
    }

    /// `floor(self / 2^bits)`.
    pub(super) fn shr(&self, bits: u64) -> Nat {
        let words = usize::try_from(bits / 64).unwrap_or(usize::MAX);
        let Some(rest) = self.limbs.get(words..) else {
            return Nat::zero();
        };
        let shift = (bits % 64) as u32;
        if shift == 0 {
            return Nat::from_limbs(rest.to_vec());
        }
        let mut out = Vec::with_capacity(rest.len());
        for (i, &l) in rest.iter().enumerate() {
            let hi = rest.get(i + 1).copied().unwrap_or(0);
            out.push((l >> shift) | (hi << (64 - shift)));
        }
        Nat::from_limbs(out)
    }

    /// Bits `[at, at + 128)` of the value as a `u128`, or `None` when the value has bits at or
    /// above `at + 128`.
    fn bits_from(&self, at: u64) -> Option<u128> {
        if self.bit_len() > at.saturating_add(128) {
            return None;
        }
        self.shr(at).to_u128()
    }

    /// The number of decimal digits of the value (1 for zero). Exact; costs O(limbs) except
    /// when the value is very close to a power of ten.
    pub fn decimal_digits(&self) -> u64 {
        if let Some(v) = self.to_u128() {
            let mut digits = 1u64;
            let mut p = 10u128;
            while digits < 39 && v >= p {
                digits += 1;
                p = p.saturating_mul(10);
            }
            return digits;
        }
        let (lo, hi) = self.digit_bounds();
        // The digit count is the smallest d with self < 10^d; it lies in lo..=hi.
        let mut d = lo;
        while d < hi {
            if radix::cmp_pow10(self, d) == Ordering::Less {
                return d;
            }
            d += 1;
        }
        hi
    }

    /// Lower and upper bounds on the digit count, from the bit length alone.
    fn digit_bounds(&self) -> (u64, u64) {
        let b = u128::from(self.bit_len());
        if b == 0 {
            return (1, 1);
        }
        // 2^(b-1) <= self < 2^b, so floor((b-1)·log10 2) + 1 <= digits <= floor(b·log10 2) + 1.
        let lo = (b - 1) * LOG10_2_LO / E18 + 1;
        let hi = b * LOG10_2_HI / E18 + 1;
        (
            u64::try_from(lo).unwrap_or(u64::MAX),
            u64::try_from(hi).unwrap_or(u64::MAX),
        )
    }

    /// Whether the value has at most `limit` decimal digits. Decided from the bit length when
    /// it can be, so usually O(1).
    pub fn fits_digits(&self, limit: u64) -> bool {
        let (lo, hi) = self.digit_bounds();
        if hi <= limit {
            true
        } else if lo > limit {
            false
        } else {
            self.decimal_digits() <= limit
        }
    }

    /// Decimal digits, no sign, no separators: `"0"` for zero.
    pub fn to_decimal(&self) -> String {
        radix::to_decimal(self)
    }

    /// Reads a non-empty string of ASCII digits `0`–`9` (leading zeros allowed); anything else
    /// is [`NumError::InvalidText`].
    pub fn parse_decimal(text: &str) -> Result<Nat, NumError> {
        radix::parse_decimal(text)
    }

    /// Compares with `10^k` exactly.
    pub fn cmp_pow10(&self, k: u64) -> Ordering {
        radix::cmp_pow10(self, k)
    }

    /// The top bits used by [`radix::cmp_pow10`]: `floor(self / 2^at)` if it fits a `u128`.
    pub(super) fn shifted_u128(&self, at: u64) -> Option<u128> {
        self.bits_from(at)
    }
}

fn add_nat(a: &Nat, b: &Nat) -> Nat {
    Nat {
        limbs: add_limbs(&a.limbs, &b.limbs).into(),
    }
}

fn mul_nat(a: &Nat, b: &Nat) -> Nat {
    Nat {
        limbs: mul::mul(&a.limbs, &b.limbs).into(),
    }
}

forward_binop!(Nat, Add, add, add_nat);
forward_binop!(Nat, Mul, mul, mul_nat);

impl Ord for Nat {
    fn cmp(&self, other: &Nat) -> Ordering {
        cmp_limbs(&self.limbs, &other.limbs)
    }
}

impl PartialOrd for Nat {
    fn partial_cmp(&self, other: &Nat) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl From<u64> for Nat {
    fn from(v: u64) -> Nat {
        Nat::from_u64(v)
    }
}

impl fmt::Display for Nat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_decimal())
    }
}

impl fmt::Debug for Nat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Nat({})", self.to_decimal())
    }
}

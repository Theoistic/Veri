//! `Int`: sign and magnitude, with an inline form for values that fit in an `i64`.

use std::cmp::Ordering;
use std::fmt;

use super::NumError;
use super::gcd::{gcd, gcd_u128};
use super::nat::Nat;

/// A signed whole number of any size.
///
/// A value that fits in an `i64` is always held inline, without allocating; only larger values
/// hold a [`Nat`]. Each value has one representation, so the derived `Eq` and `Hash` are by
/// value.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Int {
    repr: Repr,
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Repr {
    /// Every value in the `i64` range.
    Small(i64),
    /// Only values outside the `i64` range: the sign (true for negative) and the magnitude.
    Big(bool, Nat),
}

impl Default for Int {
    fn default() -> Int {
        Int::zero()
    }
}

impl Int {
    /// Zero.
    pub const fn zero() -> Int {
        Int {
            repr: Repr::Small(0),
        }
    }

    /// One.
    pub const fn one() -> Int {
        Int {
            repr: Repr::Small(1),
        }
    }

    /// The value of an `i64`.
    pub const fn from_i64(v: i64) -> Int {
        Int {
            repr: Repr::Small(v),
        }
    }

    /// The value of a `u64`.
    pub fn from_u64(v: u64) -> Int {
        match i64::try_from(v) {
            Ok(s) => Int::from_i64(s),
            Err(_) => Int {
                repr: Repr::Big(false, Nat::from_u64(v)),
            },
        }
    }

    /// The value of an `i128`.
    pub fn from_i128(v: i128) -> Int {
        match i64::try_from(v) {
            Ok(s) => Int::from_i64(s),
            Err(_) => Int {
                repr: Repr::Big(v < 0, Nat::from_u128(v.unsigned_abs())),
            },
        }
    }

    /// The value of a `u128`.
    pub fn from_u128(v: u128) -> Int {
        Int::from_parts(false, Nat::from_u128(v))
    }

    /// The value of a `usize`.
    pub fn from_usize(v: usize) -> Int {
        Int::from_u128(v as u128)
    }

    /// The value with the given sign (`true` for negative) and magnitude. A negative zero is
    /// zero.
    pub fn from_parts(negative: bool, magnitude: Nat) -> Int {
        if let Some(m) = magnitude.to_u64() {
            if !negative {
                if let Ok(s) = i64::try_from(m) {
                    return Int::from_i64(s);
                }
            } else if m <= 1u64 << 63 {
                return Int::from_i64(m.wrapping_neg() as i64);
            }
        }
        Int {
            repr: Repr::Big(negative, magnitude),
        }
    }

    /// The sign and the magnitude, borrowed when it is held in the general form, so the
    /// general paths do not copy their operands.
    fn parts(&self) -> (bool, std::borrow::Cow<'_, Nat>) {
        match &self.repr {
            Repr::Small(v) => (
                *v < 0,
                std::borrow::Cow::Owned(Nat::from_u64(v.unsigned_abs())),
            ),
            Repr::Big(neg, mag) => (*neg, std::borrow::Cow::Borrowed(mag)),
        }
    }

    /// The sign (`true` for negative) and the magnitude, always as a [`Nat`]. Allocates for a
    /// small value; the tests use it to force the general path.
    pub(super) fn to_parts(&self) -> (bool, Nat) {
        match &self.repr {
            Repr::Small(v) => (*v < 0, Nat::from_u64(v.unsigned_abs())),
            Repr::Big(neg, mag) => (*neg, mag.clone()),
        }
    }

    /// A value held in the general form even when it fits an `i64`. Only for tests, which
    /// run the general path on small values; never compare it with `==`.
    #[cfg(test)]
    pub(super) fn force_big(&self) -> Int {
        let (neg, mag) = self.to_parts();
        Int {
            repr: Repr::Big(neg, mag),
        }
    }

    /// Whether the value is held inline.
    #[cfg(test)]
    pub(super) fn is_small(&self) -> bool {
        matches!(self.repr, Repr::Small(_))
    }

    /// The value as an `i64`, if it fits.
    pub fn to_i64(&self) -> Option<i64> {
        match &self.repr {
            Repr::Small(v) => Some(*v),
            Repr::Big(neg, mag) => {
                let m = mag.to_u64()?;
                if *neg {
                    if m <= 1u64 << 63 {
                        Some(m.wrapping_neg() as i64)
                    } else {
                        None
                    }
                } else {
                    i64::try_from(m).ok()
                }
            }
        }
    }

    /// The value as a `u64`, if it fits.
    pub fn to_u64(&self) -> Option<u64> {
        match &self.repr {
            Repr::Small(v) => u64::try_from(*v).ok(),
            Repr::Big(true, _) => None,
            Repr::Big(false, mag) => mag.to_u64(),
        }
    }

    /// The value as an `i128`, if it fits.
    pub fn to_i128(&self) -> Option<i128> {
        match &self.repr {
            Repr::Small(v) => Some(i128::from(*v)),
            Repr::Big(neg, mag) => {
                let m = mag.to_u128()?;
                if *neg {
                    if m <= 1u128 << 127 {
                        Some(m.wrapping_neg() as i128)
                    } else {
                        None
                    }
                } else {
                    i128::try_from(m).ok()
                }
            }
        }
    }

    /// The value as a `usize`, if it fits.
    pub fn to_usize(&self) -> Option<usize> {
        match &self.repr {
            Repr::Small(v) => usize::try_from(*v).ok(),
            Repr::Big(true, _) => None,
            Repr::Big(false, mag) => mag.to_usize(),
        }
    }

    /// The absolute value as a [`Nat`].
    pub fn magnitude(&self) -> Nat {
        self.to_parts().1
    }

    /// The value as a [`Nat`], if it is not negative.
    pub fn to_nat(&self) -> Option<Nat> {
        if self.is_negative() {
            None
        } else {
            Some(self.magnitude())
        }
    }

    /// Whether the value is zero.
    pub fn is_zero(&self) -> bool {
        matches!(self.repr, Repr::Small(0))
    }

    /// Whether the value is one.
    pub fn is_one(&self) -> bool {
        matches!(self.repr, Repr::Small(1))
    }

    /// Whether the value is below zero.
    pub fn is_negative(&self) -> bool {
        match &self.repr {
            Repr::Small(v) => *v < 0,
            Repr::Big(neg, _) => *neg,
        }
    }

    /// Whether the value is above zero.
    pub fn is_positive(&self) -> bool {
        !self.is_negative() && !self.is_zero()
    }

    /// -1, 0 or 1.
    pub fn signum(&self) -> i8 {
        match &self.repr {
            Repr::Small(v) => v.signum() as i8,
            Repr::Big(true, _) => -1,
            Repr::Big(false, _) => 1,
        }
    }

    /// Whether the value is even.
    pub fn is_even(&self) -> bool {
        match &self.repr {
            Repr::Small(v) => v % 2 == 0,
            Repr::Big(_, mag) => mag.is_even(),
        }
    }

    /// `|self|`.
    pub fn abs(&self) -> Int {
        if self.is_negative() {
            self.neg()
        } else {
            self.clone()
        }
    }

    /// `-self`.
    pub fn neg(&self) -> Int {
        match &self.repr {
            Repr::Small(v) => match v.checked_neg() {
                Some(n) => Int::from_i64(n),
                None => Int::from_i128(-i128::from(*v)),
            },
            Repr::Big(neg, mag) => Int::from_parts(!neg, mag.clone()),
        }
    }

    /// The size in 64-bit limbs for budget charging; every value that fits in one limb counts
    /// one.
    pub fn limbs(&self) -> usize {
        match &self.repr {
            Repr::Small(_) => 1,
            Repr::Big(_, mag) => mag.limbs(),
        }
    }

    /// The sign and the shared limbs of a value outside the `i64` range; `None` for a value
    /// held inline. Two numbers holding the same limbs and sign are the same number.
    pub fn shared_limbs(&self) -> Option<(bool, &std::rc::Rc<[u64]>)> {
        match &self.repr {
            Repr::Small(_) => None,
            Repr::Big(neg, mag) => Some((*neg, &mag.limbs)),
        }
    }

    /// The bit length of the magnitude; 0 for zero.
    pub fn bit_len(&self) -> u64 {
        match &self.repr {
            Repr::Small(v) => u64::from(64 - v.unsigned_abs().leading_zeros()),
            Repr::Big(_, mag) => mag.bit_len(),
        }
    }

    /// The number of decimal digits of the magnitude (1 for zero), without the sign.
    pub fn decimal_digits(&self) -> u64 {
        match &self.repr {
            Repr::Small(v) => {
                let mut m = v.unsigned_abs();
                let mut d = 1;
                while m >= 10 {
                    m /= 10;
                    d += 1;
                }
                d
            }
            Repr::Big(_, mag) => mag.decimal_digits(),
        }
    }

    /// Whether the magnitude has at most `limit` decimal digits; usually O(1).
    pub fn fits_digits(&self, limit: u64) -> bool {
        match &self.repr {
            Repr::Small(_) => self.decimal_digits() <= limit,
            Repr::Big(_, mag) => mag.fits_digits(limit),
        }
    }

    /// Truncating division: `(q, r)` with `self = q·d + r`, `q` rounded towards zero and `r`
    /// taking the sign of `self`.
    pub fn div_rem_trunc(&self, d: &Int) -> Result<(Int, Int), NumError> {
        if d.is_zero() {
            return Err(NumError::DivisionByZero);
        }
        if let (Repr::Small(a), Repr::Small(b)) = (&self.repr, &d.repr) {
            let (a, b) = (i128::from(*a), i128::from(*b));
            return Ok((Int::from_i128(a / b), Int::from_i128(a % b)));
        }
        Int::div_rem_trunc_big(self, d)
    }

    /// The general path of [`Int::div_rem_trunc`].
    pub(super) fn div_rem_trunc_big(&self, d: &Int) -> Result<(Int, Int), NumError> {
        let (an, am) = self.parts();
        let (bn, bm) = d.parts();
        let (q, r) = am.div_rem(&bm)?;
        Ok((Int::from_parts(an != bn, q), Int::from_parts(an, r)))
    }

    /// Floor division: `(q, r)` with `self = q·d + r`, `q = floor(self / d)` and `r` zero or of
    /// the sign of `d`: `-7` and `2` give `(-4, 1)`.
    pub fn div_rem_floor(&self, d: &Int) -> Result<(Int, Int), NumError> {
        let (q, r) = self.div_rem_trunc(d)?;
        if !r.is_zero() && r.is_negative() != d.is_negative() {
            Ok((&q - &Int::one(), &r + d))
        } else {
            Ok((q, r))
        }
    }

    /// `floor(self / d)`, the `div` operator.
    pub fn div_floor(&self, d: &Int) -> Result<Int, NumError> {
        Ok(self.div_rem_floor(d)?.0)
    }

    /// The remainder of floor division, the `mod` operator: zero or of the sign of `d`.
    pub fn mod_floor(&self, d: &Int) -> Result<Int, NumError> {
        Ok(self.div_rem_floor(d)?.1)
    }

    /// `self^e`. The caller bounds the size of the result (see [`super::power_too_large`]).
    pub fn pow(&self, e: u64) -> Int {
        let (neg, mag) = self.to_parts();
        Int::from_parts(neg && e % 2 == 1, mag.pow(e))
    }

    /// The greatest common divisor, never negative; `gcd(0, 0) = 0`.
    pub fn gcd(&self, other: &Int) -> Int {
        if let (Repr::Small(a), Repr::Small(b)) = (&self.repr, &other.repr) {
            return Int::from_u128(gcd_u128(
                u128::from(a.unsigned_abs()),
                u128::from(b.unsigned_abs()),
            ));
        }
        Int::from_parts(false, gcd(&self.parts().1, &other.parts().1))
    }

    /// The least common multiple, never negative; `lcm(0, n) = 0`.
    pub fn lcm(&self, other: &Int) -> Int {
        if self.is_zero() || other.is_zero() {
            return Int::zero();
        }
        let g = self.gcd(other);
        match self.abs().div_rem_trunc(&g) {
            Ok((q, _)) => &q * &other.abs(),
            Err(_) => Int::zero(),
        }
    }

    /// Decimal text: an optional `-` and then digits (leading zeros allowed); anything else is
    /// [`NumError::InvalidText`].
    pub fn parse_decimal(text: &str) -> Result<Int, NumError> {
        let (neg, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        if digits.len() <= 18 && !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
            let v: i64 = digits.parse().map_err(|_| NumError::InvalidText)?;
            return Ok(Int::from_i64(if neg { -v } else { v }));
        }
        Ok(Int::from_parts(neg, Nat::parse_decimal(digits)?))
    }

    /// The general path of `+`, on sign and magnitude.
    pub(super) fn add_big(a: &Int, b: &Int) -> Int {
        let (an, am) = a.parts();
        let (bn, bm) = b.parts();
        if an == bn {
            return Int::from_parts(an, &*am + &*bm);
        }
        match am.cmp(&bm) {
            Ordering::Less => Int::from_parts(bn, bm.abs_diff(&am)),
            _ => Int::from_parts(an, am.abs_diff(&bm)),
        }
    }

    /// The general path of `*`.
    pub(super) fn mul_big(a: &Int, b: &Int) -> Int {
        let (an, am) = a.parts();
        let (bn, bm) = b.parts();
        Int::from_parts(an != bn, &*am * &*bm)
    }

    /// The general path of comparison.
    pub(super) fn cmp_big(a: &Int, b: &Int) -> Ordering {
        let (an, am) = a.parts();
        let (bn, bm) = b.parts();
        let a_zero = am.is_zero();
        let b_zero = bm.is_zero();
        let sa = if a_zero {
            0
        } else if an {
            -1
        } else {
            1
        };
        let sb = if b_zero {
            0
        } else if bn {
            -1
        } else {
            1
        };
        match sa.cmp(&sb) {
            Ordering::Equal if sa < 0 => bm.cmp(&am),
            Ordering::Equal => am.cmp(&bm),
            other => other,
        }
    }
}

fn add_int(a: &Int, b: &Int) -> Int {
    if let (Repr::Small(x), Repr::Small(y)) = (&a.repr, &b.repr) {
        return match x.checked_add(*y) {
            Some(s) => Int::from_i64(s),
            None => Int::from_i128(i128::from(*x) + i128::from(*y)),
        };
    }
    Int::add_big(a, b)
}

fn sub_int(a: &Int, b: &Int) -> Int {
    if let (Repr::Small(x), Repr::Small(y)) = (&a.repr, &b.repr) {
        return match x.checked_sub(*y) {
            Some(s) => Int::from_i64(s),
            None => Int::from_i128(i128::from(*x) - i128::from(*y)),
        };
    }
    Int::add_big(a, &b.neg())
}

fn mul_int(a: &Int, b: &Int) -> Int {
    if let (Repr::Small(x), Repr::Small(y)) = (&a.repr, &b.repr) {
        return match x.checked_mul(*y) {
            Some(s) => Int::from_i64(s),
            None => Int::from_i128(i128::from(*x) * i128::from(*y)),
        };
    }
    Int::mul_big(a, b)
}

forward_binop!(Int, Add, add, add_int);
forward_binop!(Int, Sub, sub, sub_int);
forward_binop!(Int, Mul, mul, mul_int);

impl std::ops::Neg for Int {
    type Output = Int;
    fn neg(self) -> Int {
        Int::neg(&self)
    }
}

impl std::ops::Neg for &Int {
    type Output = Int;
    fn neg(self) -> Int {
        Int::neg(self)
    }
}

impl Ord for Int {
    fn cmp(&self, other: &Int) -> Ordering {
        if let (Repr::Small(x), Repr::Small(y)) = (&self.repr, &other.repr) {
            return x.cmp(y);
        }
        Int::cmp_big(self, other)
    }
}

impl PartialOrd for Int {
    fn partial_cmp(&self, other: &Int) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl From<i64> for Int {
    fn from(v: i64) -> Int {
        Int::from_i64(v)
    }
}

impl From<Nat> for Int {
    fn from(v: Nat) -> Int {
        Int::from_parts(false, v)
    }
}

impl fmt::Display for Int {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.repr {
            Repr::Small(v) => write!(f, "{v}"),
            Repr::Big(neg, mag) => {
                if *neg {
                    f.write_str("-")?;
                }
                f.write_str(&mag.to_decimal())
            }
        }
    }
}

impl fmt::Debug for Int {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Int({self})")
    }
}

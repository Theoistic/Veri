//! `Rat`: `Int` numerator, positive denominator, always reduced.

use std::cmp::Ordering;
use std::fmt;

use super::NumError;
use super::int::Int;
use super::nat::Nat;
use super::pow::power_too_large;
use super::radix::pow10;

/// An exact fraction: a numerator over a positive denominator with no common factor. Zero is
/// `0/1`. A whole number has denominator 1. Each value has one representation, so the derived
/// `Eq` and `Hash` are by value.
///
/// The denominator is held as a positive [`Int`], so a fraction whose parts fit in an `i64`
/// clones without allocating.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Rat {
    num: Int,
    den: Int,
}

impl Default for Rat {
    fn default() -> Rat {
        Rat::zero()
    }
}

impl Rat {
    /// Zero.
    pub const fn zero() -> Rat {
        Rat {
            num: Int::zero(),
            den: Int::one(),
        }
    }

    /// One.
    pub const fn one() -> Rat {
        Rat {
            num: Int::one(),
            den: Int::one(),
        }
    }

    /// The whole number `n`.
    pub fn from_int(n: Int) -> Rat {
        Rat {
            num: n,
            den: Int::one(),
        }
    }

    /// The whole number `v`.
    pub const fn from_i64(v: i64) -> Rat {
        Rat {
            num: Int::from_i64(v),
            den: Int::one(),
        }
    }

    /// The whole number `v`.
    pub fn from_u64(v: u64) -> Rat {
        Rat::from_int(Int::from_u64(v))
    }

    /// The whole number `v`.
    pub fn from_i128(v: i128) -> Rat {
        Rat::from_int(Int::from_i128(v))
    }

    /// The whole number `v`.
    pub fn from_usize(v: usize) -> Rat {
        Rat::from_int(Int::from_usize(v))
    }

    /// `num / den`, reduced; a zero denominator is [`NumError::DivisionByZero`].
    pub fn new(num: Int, den: Int) -> Result<Rat, NumError> {
        if den.is_zero() {
            return Err(NumError::DivisionByZero);
        }
        Ok(Rat::reduce(num, den))
    }

    /// `num / den` reduced, for a non-zero `den`.
    fn reduce(num: Int, den: Int) -> Rat {
        let (num, den) = if den.is_negative() {
            (-num, -den)
        } else {
            (num, den)
        };
        if den.is_one() {
            return Rat { num, den };
        }
        if num.is_zero() {
            return Rat::zero();
        }
        let g = num.gcd(&den);
        if g.is_one() {
            return Rat { num, den };
        }
        match (num.div_rem_trunc(&g), den.div_rem_trunc(&g)) {
            (Ok((n, _)), Ok((d, _))) => Rat { num: n, den: d },
            _ => Rat { num, den },
        }
    }

    /// The numerator; it carries the sign.
    pub fn numer(&self) -> &Int {
        &self.num
    }

    /// The denominator, always positive.
    pub fn denom(&self) -> &Int {
        &self.den
    }

    /// Whether the value is a whole number (denominator 1).
    pub fn is_whole(&self) -> bool {
        self.den.is_one()
    }

    /// The value as an [`Int`] when it is whole.
    pub fn to_int(&self) -> Option<Int> {
        if self.is_whole() {
            Some(self.num.clone())
        } else {
            None
        }
    }

    /// The value as an `i64` when it is whole and fits.
    pub fn to_i64(&self) -> Option<i64> {
        if self.is_whole() {
            self.num.to_i64()
        } else {
            None
        }
    }

    /// -1, 0 or 1.
    pub fn signum(&self) -> i8 {
        self.num.signum()
    }

    /// Whether the value is zero.
    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    /// Whether the value is one.
    pub fn is_one(&self) -> bool {
        self.num.is_one() && self.den.is_one()
    }

    /// Whether the value is below zero.
    pub fn is_negative(&self) -> bool {
        self.num.is_negative()
    }

    /// `|self|`.
    pub fn abs(&self) -> Rat {
        Rat {
            num: self.num.abs(),
            den: self.den.clone(),
        }
    }

    /// `-self`.
    pub fn neg(&self) -> Rat {
        Rat {
            num: -&self.num,
            den: self.den.clone(),
        }
    }

    /// `1 / self`; zero is [`NumError::DivisionByZero`].
    pub fn recip(&self) -> Result<Rat, NumError> {
        if self.is_zero() {
            return Err(NumError::DivisionByZero);
        }
        Ok(if self.num.is_negative() {
            Rat {
                num: -&self.den,
                den: -&self.num,
            }
        } else {
            Rat {
                num: self.den.clone(),
                den: self.num.clone(),
            }
        })
    }

    /// `self / other`; zero is [`NumError::DivisionByZero`].
    pub fn checked_div(&self, other: &Rat) -> Result<Rat, NumError> {
        Ok(self * &other.recip()?)
    }

    /// `floor(self / other)`, the `div` operator on any two numbers: `7.5 div 2` is `3`.
    pub fn div_floor(&self, other: &Rat) -> Result<Int, NumError> {
        if other.is_zero() {
            return Err(NumError::DivisionByZero);
        }
        if self.is_whole() && other.is_whole() {
            return self.num.div_floor(&other.num);
        }
        // self / other = (a·d) / (b·c) for self = a/b and other = c/d.
        let top = &self.num * &other.den;
        let bottom = &self.den * &other.num;
        top.div_floor(&bottom)
    }

    /// `self - other · floor(self / other)`, the `mod` operator: zero or of the sign of
    /// `other`; `7.5 mod 2` is `1.5` and `-7 mod 2` is `1`.
    pub fn mod_floor(&self, other: &Rat) -> Result<Rat, NumError> {
        Ok(self.div_mod_floor(other)?.1)
    }

    /// Both [`Rat::div_floor`] and [`Rat::mod_floor`].
    pub fn div_mod_floor(&self, other: &Rat) -> Result<(Int, Rat), NumError> {
        if self.is_whole() && other.is_whole() {
            let (q, r) = self.num.div_rem_floor(&other.num)?;
            return Ok((q, Rat::from_int(r)));
        }
        let q = self.div_floor(other)?;
        let r = self - &(other * &Rat::from_int(q.clone()));
        Ok((q, r))
    }

    /// The largest whole number not above the value.
    pub fn floor(&self) -> Int {
        self.num.div_floor(&self.den).unwrap_or_default()
    }

    /// The smallest whole number not below the value.
    pub fn ceil(&self) -> Int {
        -&self.neg().floor()
    }

    /// The whole part, rounded towards zero.
    pub fn trunc(&self) -> Int {
        self.num
            .div_rem_trunc(&self.den)
            .map(|(q, _)| q)
            .unwrap_or_default()
    }

    /// To the nearest whole number; a half rounds away from zero: `2.5` gives `3`, `-2.5`
    /// gives `-3`.
    pub fn round(&self) -> Int {
        if self.is_whole() {
            return self.num.clone();
        }
        // floor((2|a| + b) / (2b)), with the sign put back.
        let two = Int::from_i64(2);
        let top = &(&self.num.abs() * &two) + &self.den;
        let bottom = &self.den * &two;
        let r = top.div_floor(&bottom).unwrap_or_default();
        if self.is_negative() { -r } else { r }
    }

    /// To `places` decimal places, a half rounding away from zero: `3.14159` to 2 places is
    /// `3.14`. The value itself when it already has at most that many places.
    /// [`NumError::TooLarge`] when `places` exceeds the digits of the value plus `digit_limit`
    /// plus 1, because the result must then be too long (or the value already was); the
    /// caller checks the result against the limit as for every number.
    pub fn round_places(&self, places: u64, digit_limit: u64) -> Result<Rat, NumError> {
        if places == 0 {
            return Ok(Rat::from_int(self.round()));
        }
        let (twos, fives, rest) = split_2_5(&self.den.magnitude());
        if rest.is_one() && twos.max(fives) <= places {
            return Ok(self.clone());
        }
        if u128::from(places) > u128::from(self.digits()) + u128::from(digit_limit) + 1 {
            return Err(NumError::TooLarge);
        }
        let scale = Rat::from_int(Int::from(pow10(places)));
        let rounded = Rat::from_int((self * &scale).round());
        rounded.checked_div(&scale)
    }

    /// `self^exp` (guide section 4). A whole exponent is exact and a negative one gives the
    /// reciprocal; `0^0 = 1`; zero to a negative power is [`NumError::DivisionByZero`]. A
    /// fractional exponent `p/q` needs an exact `q`-th root (`4^(1/2) = 2`,
    /// `(-8)^(1/3) = -2`), otherwise [`NumError::NoExactRoot`]. A power that
    /// [`power_too_large`] refuses is [`NumError::TooLarge`], decided before anything is
    /// computed. The caller still checks the result against the digit limit.
    pub fn pow(&self, exp: &Rat, digit_limit: u64) -> Result<Rat, NumError> {
        if self.is_zero() {
            return match exp.signum() {
                0 => Ok(Rat::one()),
                s if s < 0 => Err(NumError::DivisionByZero),
                _ => Ok(Rat::zero()),
            };
        }
        if power_too_large(self, exp, digit_limit) {
            return Err(NumError::TooLarge);
        }
        let unit = self.den.is_one() && self.num.abs().is_one();
        let base = if exp.is_whole() {
            self.clone()
        } else if unit {
            // 1 and -1 are their own roots of every order; -1 has none of even order.
            if self.is_negative() && exp.den.is_even() {
                return Err(NumError::NoExactRoot);
            }
            self.clone()
        } else {
            let q = exp.den.to_u64().ok_or(NumError::NoExactRoot)?;
            self.root_exact(q).ok_or(NumError::NoExactRoot)?
        };
        base.pow_int(&exp.num)
    }

    /// `self^n` for a whole `n` after the size check: `self` is not zero, and either `|self|`
    /// is 1 or `|n|` fits a `u64`.
    fn pow_int(&self, n: &Int) -> Result<Rat, NumError> {
        let mag = n.magnitude();
        let r = if self.num.abs().is_one() && self.den.is_one() {
            if self.num.is_negative() && !mag.is_even() {
                Rat::from_i64(-1)
            } else {
                Rat::one()
            }
        } else {
            let e = mag.to_u64().ok_or(NumError::TooLarge)?;
            // gcd(a, b) = 1 implies gcd(a^e, b^e) = 1: already reduced.
            Rat {
                num: self.num.pow(e),
                den: self.den.pow(e),
            }
        };
        if n.is_negative() { r.recip() } else { Ok(r) }
    }

    /// The exact `k`-th root when it is a fraction: a negative value has one only for odd `k`.
    /// `None` otherwise, or for `k = 0`.
    pub fn root_exact(&self, k: u64) -> Option<Rat> {
        if k == 0 || (self.is_negative() && k.is_multiple_of(2)) {
            return None;
        }
        let a = self.num.magnitude().exact_root(k)?;
        let b = self.den.magnitude().exact_root(k)?;
        Some(Rat {
            num: Int::from_parts(self.is_negative(), a),
            den: Int::from(b),
        })
    }

    /// The exact square root when the value is the square of a fraction: `sqrt(9/4) = 3/2`.
    /// `None` for a negative value or one that is not a square.
    pub fn sqrt_exact(&self) -> Option<Rat> {
        self.root_exact(2)
    }

    /// Whether the value is the square of a fraction.
    pub fn is_perfect_square(&self) -> bool {
        !self.is_negative()
            && self.num.magnitude().is_perfect_square()
            && self.den.magnitude().is_perfect_square()
    }

    /// The size in limbs for budget charging: the larger of the numerator's and the
    /// denominator's, each at least one.
    pub fn limbs(&self) -> usize {
        self.num.limbs().max(self.den.limbs())
    }

    /// The bit length of the larger of numerator and denominator.
    pub fn bit_len(&self) -> u64 {
        self.num.bit_len().max(self.den.bit_len())
    }

    /// The digits of a number (guide section 4): the decimal digits of the numerator, plus
    /// those of the denominator when it is not 1.
    pub fn digits(&self) -> u64 {
        let d = self.num.decimal_digits();
        if self.den.is_one() {
            d
        } else {
            d.saturating_add(self.den.decimal_digits())
        }
    }

    /// Whether [`Rat::digits`] is at most `limit`. Usually O(1).
    pub fn fits_digits(&self, limit: u64) -> bool {
        if self.den.is_one() {
            return self.num.fits_digits(limit);
        }
        // Quick bounds from bit lengths before the exact count.
        // digits(x) <= bits(x)·log10(2) + 1 and log10(2) < 1/3.
        let quick = self.num.bit_len().saturating_add(self.den.bit_len()) / 3 + 3;
        if quick <= limit {
            return true;
        }
        self.digits() <= limit
    }

    /// Reads the text of a NUMBER token exactly as grammar.md section 2.5 writes it: digits
    /// with single underscores between them, an optional `.` and digits, an optional `e` or
    /// `e-` and digits, an optional `%`. `0.1` is `1/10`, `1.5e-3` is `3/2000`, `15%` is
    /// `3/20`. Any other text is [`NumError::InvalidText`]. [`NumError::TooLarge`] when the
    /// value has more than `digit_limit` digits; a huge exponent such as `1e999999999` is
    /// refused before anything large is built.
    pub fn parse_literal(text: &str, digit_limit: u64) -> Result<Rat, NumError> {
        let mut p = Parser {
            bytes: text.as_bytes(),
            pos: 0,
        };
        let whole = p.digits()?;
        let frac = if p.eat(b'.') { p.digits()? } else { Vec::new() };
        let exp = if p.eat(b'e') {
            let negative = p.eat(b'-');
            Some((negative, p.digits()?))
        } else {
            None
        };
        let percent = p.eat(b'%');
        if p.pos != p.bytes.len() {
            return Err(NumError::InvalidText);
        }
        // The value is M · 10^shift, M the digits without the point.
        let mut mantissa = whole;
        mantissa.extend_from_slice(&frac);
        let first = mantissa
            .iter()
            .position(|&b| b != b'0')
            .unwrap_or(mantissa.len());
        let Some(significant) = mantissa.get(first..) else {
            return Err(NumError::InvalidText);
        };
        if significant.is_empty() {
            return Ok(Rat::zero());
        }
        let exp_value: i128 = match exp {
            None => 0,
            Some((negative, digits)) => {
                let start = digits
                    .iter()
                    .position(|&b| b != b'0')
                    .unwrap_or(digits.len());
                let digits = digits.get(start..).unwrap_or(&[]);
                if digits.len() > 30 {
                    // At least 10^30: far beyond any digit limit for a non-zero mantissa.
                    return Err(NumError::TooLarge);
                }
                let mut v: i128 = 0;
                for &b in digits {
                    v = v * 10 + i128::from(b - b'0');
                }
                if negative { -v } else { v }
            }
        };
        let shift = exp_value - frac.len() as i128 - if percent { 2 } else { 0 };
        let m_digits = significant.len() as i128;
        let limit = i128::from(digit_limit);
        let text_digits = std::str::from_utf8(significant).map_err(|_| NumError::InvalidText)?;
        let value = if shift >= 0 {
            // A whole number with m_digits + shift digits.
            if m_digits + shift > limit {
                return Err(NumError::TooLarge);
            }
            let m = Nat::parse_decimal(text_digits)?;
            let k = u64::try_from(shift).map_err(|_| NumError::TooLarge)?;
            Rat::from_int(Int::from(&m * &pow10(k)))
        } else {
            // The reduced denominator is above 10^(-shift) / M > 10^(-shift - m_digits).
            if -shift > limit + m_digits {
                return Err(NumError::TooLarge);
            }
            let m = Nat::parse_decimal(text_digits)?;
            let k = u64::try_from(-shift).map_err(|_| NumError::TooLarge)?;
            Rat::reduce(Int::from(m), Int::from(pow10(k)))
        };
        if value.fits_digits(digit_limit) {
            Ok(value)
        } else {
            Err(NumError::TooLarge)
        }
    }

    /// Reads the text the library function `number` takes: an optional leading `-`, then
    /// either a number literal as [`Rat::parse_literal`] reads it, or a fraction `a/b` of
    /// plain digits as numbers print (`7/3`, `-1/3`). No spaces. Other text is
    /// [`NumError::InvalidText`]; `a/0` is [`NumError::DivisionByZero`].
    pub fn parse_number_text(text: &str, digit_limit: u64) -> Result<Rat, NumError> {
        let (negative, rest) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let value = match rest.split_once('/') {
            Some((a, b)) => {
                let a = Nat::parse_decimal(a)?;
                let b = Nat::parse_decimal(b)?;
                let r = Rat::new(Int::from(a), Int::from(b))?;
                if !r.fits_digits(digit_limit) {
                    return Err(NumError::TooLarge);
                }
                r
            }
            None => Rat::parse_literal(rest, digit_limit)?,
        };
        Ok(if negative { value.neg() } else { value })
    }

    /// The value as output.md section 2 writes a number: a whole number as digits; a fraction
    /// as a decimal when it terminates (`0.125`, `-412.5`, every digit, no trailing zero, a
    /// digit before the point), otherwise as `numerator/denominator` (`7/3`, `-1/3`).
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        // Writing to a String cannot fail.
        let _ = fmt::Write::write_fmt(&mut out, format_args!("{self}"));
        out
    }

    /// The general path of `+`, without the whole-number shortcut.
    pub(super) fn add_general(a: &Rat, b: &Rat) -> Rat {
        if a.den == b.den {
            return Rat::reduce(&a.num + &b.num, a.den.clone());
        }
        // The two-gcd method (Knuth, TAOCP vol. 2, 4.5.1): with g = gcd(b, d),
        // a/b + c/d = (a·(d/g) + c·(b/g)) / (b·d/g), and only g can still share a
        // factor with that numerator. So adding a small fraction to a large one
        // is linear in the large one's size.
        let g = a.den.gcd(&b.den);
        if g.is_one() {
            // gcd(a·d + c·b, b·d) = 1 when b and d are coprime: already reduced.
            let num = &(&a.num * &b.den) + &(&b.num * &a.den);
            if num.is_zero() {
                return Rat::zero();
            }
            return Rat {
                num,
                den: &a.den * &b.den,
            };
        }
        let exact = |x: &Int, y: &Int| -> Int {
            if y.is_one() {
                x.clone()
            } else {
                x.div_rem_trunc(y).map(|(q, _)| q).unwrap_or_default()
            }
        };
        let (b1, d1) = (exact(&a.den, &g), exact(&b.den, &g));
        let t = &(&a.num * &d1) + &(&b.num * &b1);
        if t.is_zero() {
            return Rat::zero();
        }
        let g2 = t.gcd(&g);
        Rat {
            num: exact(&t, &g2),
            den: &b1 * &exact(&b.den, &g2),
        }
    }

    /// The general path of `+` as it was before the two-gcd method: multiply,
    /// then reduce. The tests' reference for [`Rat::add_general`].
    #[cfg(test)]
    pub(super) fn add_reference(a: &Rat, b: &Rat) -> Rat {
        let num = &(&a.num * &b.den) + &(&b.num * &a.den);
        Rat::reduce(num, &a.den * &b.den)
    }
}

/// Splits `n > 0` as `2^twos · 5^fives · rest` with `rest` free of 2 and 5.
fn split_2_5(n: &Nat) -> (u64, u64, Nat) {
    let twos = n.trailing_zeros();
    let mut rest = n.shr(twos);
    let mut fives = 0u64;
    // 5^27 is the largest power of five in a u64.
    const FIVE27: u64 = 7_450_580_596_923_828_125;
    for (step, count) in [(FIVE27, 27u64), (5, 1)] {
        loop {
            match rest.div_rem_u64(step) {
                Ok((q, 0)) if !rest.is_zero() => {
                    rest = q;
                    fives += count;
                }
                _ => break,
            }
        }
    }
    (twos, fives, rest)
}

fn add_rat(a: &Rat, b: &Rat) -> Rat {
    if a.is_whole() && b.is_whole() {
        return Rat::from_int(&a.num + &b.num);
    }
    Rat::add_general(a, b)
}

fn sub_rat(a: &Rat, b: &Rat) -> Rat {
    add_rat(a, &b.neg())
}

fn mul_rat(a: &Rat, b: &Rat) -> Rat {
    if a.is_whole() && b.is_whole() {
        return Rat::from_int(&a.num * &b.num);
    }
    // Cross-reduce first: with g1 = gcd(a, d) and g2 = gcd(c, b) the product
    // (a/g1 · c/g2) / (b/g2 · d/g1) is already reduced.
    let g1 = a.num.gcd(&b.den);
    let g2 = b.num.gcd(&a.den);
    let div = |x: &Int, g: &Int| -> Int {
        if g.is_one() || g.is_zero() {
            x.clone()
        } else {
            x.div_rem_trunc(g).map(|(q, _)| q).unwrap_or_default()
        }
    };
    let num = &div(&a.num, &g1) * &div(&b.num, &g2);
    let den = &div(&a.den, &g2) * &div(&b.den, &g1);
    if num.is_zero() {
        return Rat::zero();
    }
    Rat { num, den }
}

forward_binop!(Rat, Add, add, add_rat);
forward_binop!(Rat, Sub, sub, sub_rat);
forward_binop!(Rat, Mul, mul, mul_rat);

impl std::ops::Neg for Rat {
    type Output = Rat;
    fn neg(self) -> Rat {
        Rat::neg(&self)
    }
}

impl std::ops::Neg for &Rat {
    type Output = Rat;
    fn neg(self) -> Rat {
        Rat::neg(self)
    }
}

impl Ord for Rat {
    fn cmp(&self, other: &Rat) -> Ordering {
        if self.den == other.den {
            return self.num.cmp(&other.num);
        }
        match self.signum().cmp(&other.signum()) {
            Ordering::Equal => (&self.num * &other.den).cmp(&(&other.num * &self.den)),
            unequal => unequal,
        }
    }
}

impl PartialOrd for Rat {
    fn partial_cmp(&self, other: &Rat) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl From<Int> for Rat {
    fn from(n: Int) -> Rat {
        Rat::from_int(n)
    }
}

impl From<i64> for Rat {
    fn from(v: i64) -> Rat {
        Rat::from_i64(v)
    }
}

impl fmt::Display for Rat {
    /// Writes the number as output.md section 2 says; see [`Rat::to_text`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den.is_one() {
            return write!(f, "{}", self.num);
        }
        let den = self.den.magnitude();
        let (twos, fives, rest) = split_2_5(&den);
        if !rest.is_one() {
            return write!(f, "{}/{}", self.num, self.den);
        }
        // num / (2^twos · 5^fives) = N / 10^k with k = max(twos, fives).
        let k = twos.max(fives);
        let mut n = self.num.magnitude();
        if k > twos {
            n = n.shl(k - twos);
        }
        if k > fives {
            n = &n * &super::pow::pow_nat(&Nat::from_u64(5), k - fives);
        }
        let digits = n.to_decimal();
        let Ok(k) = usize::try_from(k) else {
            return Err(fmt::Error);
        };
        if self.num.is_negative() {
            f.write_str("-")?;
        }
        if digits.len() <= k {
            f.write_str("0.")?;
            for _ in digits.len()..k {
                f.write_str("0")?;
            }
            f.write_str(&digits)
        } else {
            let (int_part, frac_part) = digits.split_at(digits.len() - k);
            write!(f, "{int_part}.{frac_part}")
        }
    }
}

impl fmt::Debug for Rat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den.is_one() {
            write!(f, "Rat({})", self.num)
        } else {
            write!(f, "Rat({}/{})", self.num, self.den)
        }
    }
}

/// A cursor over the bytes of a literal.
struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    /// Consumes `b` if it is next.
    fn eat(&mut self, b: u8) -> bool {
        if self.bytes.get(self.pos) == Some(&b) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    /// `DIGITS ::= [0-9] ( "_"? [0-9] )*`, returning the digits without underscores.
    fn digits(&mut self) -> Result<Vec<u8>, NumError> {
        let mut out = Vec::new();
        match self.bytes.get(self.pos) {
            Some(b) if b.is_ascii_digit() => {
                out.push(*b);
                self.pos += 1;
            }
            _ => return Err(NumError::InvalidText),
        }
        loop {
            match self.bytes.get(self.pos) {
                Some(b) if b.is_ascii_digit() => {
                    out.push(*b);
                    self.pos += 1;
                }
                Some(b'_') => match self.bytes.get(self.pos + 1) {
                    Some(b) if b.is_ascii_digit() => {
                        out.push(*b);
                        self.pos += 2;
                    }
                    _ => return Err(NumError::InvalidText),
                },
                _ => return Ok(out),
            }
        }
    }
}

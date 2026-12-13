//! `ExactReal`: exact arithmetic on `a + b * sqrt(d)` (A1); `pi`, `exp(1)` and cube roots (A2).
//!
//! `a` and `b` are fractions, `b` is not zero and `d` is a whole number above 1 with no square
//! factor, so each value has exactly one representation and the derived equality is equality of
//! values. A rational value is an [`ExactValue::Rat`]; [`ExactValue`] is what every operation
//! takes and gives. Nothing here uses floating point: signs and comparisons are decided by
//! squaring whole quantities.
//!
//! Stage A1 has no mixed roots: adding values with different `d` is [`FormulaError::MixedRoots`],
//! which the evaluator reports as `no_exact_root` (output.md section 2, "Formulas and exact
//! roots"). Products and quotients of two pure roots stay in the form (`sqrt(2) * sqrt(3)` is
//! `sqrt(6)`), and comparison works between any two values.

use std::cmp::Ordering;
use std::fmt;

use super::FormulaError;
use crate::budget::Budget;
use crate::num::{Int, Rat};

/// An irrational number `a + b * sqrt(d)`: `b` is not zero and `d > 1` has no square factor.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ExactReal {
    a: Rat,
    b: Rat,
    d: Int,
}

/// An exact number: a fraction, or an [`ExactReal`].
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum ExactValue {
    /// A fraction.
    Rat(Rat),
    /// An irrational `a + b * sqrt(d)`.
    Real(ExactReal),
}

impl ExactReal {
    /// The rational part `a`.
    pub fn rational_part(&self) -> &Rat {
        &self.a
    }

    /// The coefficient `b` of the root; never zero.
    pub fn root_coefficient(&self) -> &Rat {
        &self.b
    }

    /// The radicand `d`: a whole number above 1 with no square factor.
    pub fn radicand(&self) -> &Int {
        &self.d
    }

    /// The parts of `(a + b * sqrt(d)) / c` as output.md prints and the JSON form carries them:
    /// whole numbers `a`, `b`, `d`, `c`, with `c` positive and no factor common to `a`, `b` and
    /// `c`. Returned in the order `(a, b, d, c)`.
    pub fn print_parts(&self) -> (Int, Int, Int, Int) {
        let da = self.a.denom();
        let db = self.b.denom();
        let c = da.lcm(db);
        let scale = |r: &Rat| -> Int {
            // r · c is whole because c is a multiple of r's denominator.
            let n = r.numer() * &c;
            n.div_rem_trunc(r.denom())
                .map(|(q, _)| q)
                .unwrap_or_default()
        };
        let mut a = scale(&self.a);
        let mut b = scale(&self.b);
        let mut c = c;
        let g = a.gcd(&b).gcd(&c);
        if !g.is_one() && !g.is_zero() {
            let div = |x: &Int| x.div_rem_trunc(&g).map(|(q, _)| q).unwrap_or_default();
            a = div(&a);
            b = div(&b);
            c = div(&c);
        }
        (a, b, self.d.clone(), c)
    }

    /// `a + b * sqrt(d)` for a radicand known to be free of square factors and above 1; a
    /// zero `b` gives the fraction `a`.
    fn make(a: Rat, b: Rat, d: Int) -> ExactValue {
        if b.is_zero() {
            ExactValue::Rat(a)
        } else {
            ExactValue::Real(ExactReal { a, b, d })
        }
    }

    /// `a + b * sqrt(d)` for any whole `d >= 0`: square factors of `d` are pulled out, so
    /// `sqrt(8)` is `2 * sqrt(2)` and `sqrt(4)` is `2`. Finding them is trial division, one step
    /// per divisor tried; a negative `d` is [`FormulaError::NegativeRoot`].
    pub fn from_parts(
        a: Rat,
        b: Rat,
        d: &Int,
        budget: &mut Budget,
    ) -> Result<ExactValue, FormulaError> {
        if d.is_negative() {
            return Err(FormulaError::NegativeRoot);
        }
        if d.is_zero() || b.is_zero() {
            return Ok(ExactValue::Rat(a));
        }
        let (s, f) = square_free(d, budget)?;
        let b = &b * &Rat::from_int(s);
        if f.is_one() {
            return Ok(ExactValue::Rat(&a + &b));
        }
        Ok(ExactReal::make(a, b, f))
    }

    /// The conjugate `a - b * sqrt(d)`.
    fn conjugate(&self) -> ExactReal {
        ExactReal {
            a: self.a.clone(),
            b: self.b.neg(),
            d: self.d.clone(),
        }
    }

    /// `a^2 - b^2 d`, the product with the conjugate; never zero.
    fn norm(&self) -> Rat {
        &(&self.a * &self.a) - &(&(&self.b * &self.b) * &Rat::from_int(self.d.clone()))
    }

    /// -1 or 1: the exact sign, by comparing `a^2` with `b^2 d` when the signs of `a` and `b`
    /// differ.
    fn signum(&self) -> i8 {
        let sa = self.a.signum();
        let sb = self.b.signum();
        if sa == 0 || sa == sb {
            return sb;
        }
        // a and b have opposite signs: the larger square wins. They are never equal, since d
        // is not a square.
        let a2 = &self.a * &self.a;
        let b2d = &(&self.b * &self.b) * &Rat::from_int(self.d.clone());
        if a2 > b2d { sa } else { sb }
    }

    /// The exact square root, when it is again in the form: `sqrt(3 + 2 * sqrt(2))` is
    /// `1 + sqrt(2)`. The candidate is squared back and compared before it is returned.
    fn sqrt(&self) -> Result<ExactValue, FormulaError> {
        if self.signum() < 0 {
            return Err(FormulaError::NegativeRoot);
        }
        // (p + q√d)² = p² + d q² + 2pq√d, so p² is a root of t² - a t + d b²/4 = 0.
        let disc = self.norm();
        let Some(s) = disc.sqrt_exact() else {
            return Err(FormulaError::MixedRoots);
        };
        let two = Rat::from_i64(2);
        let target = ExactValue::Real(self.clone());
        for t in [&(&self.a + &s), &(&self.a - &s)] {
            let t = t.checked_div(&two)?;
            if t.signum() <= 0 {
                continue;
            }
            let Some(p) = t.sqrt_exact() else { continue };
            for p in [p.clone(), p.neg()] {
                let q = self.b.checked_div(&(&two * &p))?;
                let candidate = ExactReal::make(p, q, self.d.clone());
                if candidate.signum() > 0 && candidate.mul(&candidate)? == target {
                    return Ok(candidate);
                }
            }
        }
        Err(FormulaError::MixedRoots)
    }
}

impl ExactValue {
    /// The fraction `r`.
    pub fn rat(r: Rat) -> ExactValue {
        ExactValue::Rat(r)
    }

    /// The value as a fraction, when it is one.
    pub fn as_rat(&self) -> Option<&Rat> {
        match self {
            ExactValue::Rat(r) => Some(r),
            ExactValue::Real(_) => None,
        }
    }

    /// Whether the value is zero.
    pub fn is_zero(&self) -> bool {
        matches!(self, ExactValue::Rat(r) if r.is_zero())
    }

    /// Whether the value is one.
    pub fn is_one(&self) -> bool {
        matches!(self, ExactValue::Rat(r) if r.is_one())
    }

    /// The radicand, for a value with a root.
    fn radicand(&self) -> Option<&Int> {
        match self {
            ExactValue::Rat(_) => None,
            ExactValue::Real(x) => Some(&x.d),
        }
    }

    /// The rational part and the root part `(a, b)`, `b` zero for a fraction.
    fn parts(&self) -> (Rat, Rat) {
        match self {
            ExactValue::Rat(r) => (r.clone(), Rat::zero()),
            ExactValue::Real(x) => (x.a.clone(), x.b.clone()),
        }
    }

    /// The radicand both values share, if they can be combined by `+` in stage A1.
    fn common_radicand(&self, other: &ExactValue) -> Result<Option<Int>, FormulaError> {
        match (self.radicand(), other.radicand()) {
            (None, None) => Ok(None),
            (Some(d), None) | (None, Some(d)) => Ok(Some(d.clone())),
            (Some(d), Some(e)) if d == e => Ok(Some(d.clone())),
            _ => Err(FormulaError::MixedRoots),
        }
    }

    /// `self + other`. Values with different roots are [`FormulaError::MixedRoots`].
    pub fn add(&self, other: &ExactValue) -> Result<ExactValue, FormulaError> {
        match self.common_radicand(other)? {
            None => {
                let (a, _) = self.parts();
                let (c, _) = other.parts();
                Ok(ExactValue::Rat(&a + &c))
            }
            Some(d) => {
                let (a, b) = self.parts();
                let (c, e) = other.parts();
                Ok(ExactReal::make(&a + &c, &b + &e, d))
            }
        }
    }

    /// `-self`.
    pub fn neg(&self) -> ExactValue {
        match self {
            ExactValue::Rat(r) => ExactValue::Rat(r.neg()),
            ExactValue::Real(x) => ExactValue::Real(ExactReal {
                a: x.a.neg(),
                b: x.b.neg(),
                d: x.d.clone(),
            }),
        }
    }

    /// `self - other`.
    pub fn sub(&self, other: &ExactValue) -> Result<ExactValue, FormulaError> {
        self.add(&other.neg())
    }

    /// `self * other`. Two pure roots with different radicands multiply into one root; any
    /// other mix of radicands is [`FormulaError::MixedRoots`].
    pub fn mul(&self, other: &ExactValue) -> Result<ExactValue, FormulaError> {
        match (self, other) {
            (ExactValue::Rat(r), ExactValue::Rat(s)) => Ok(ExactValue::Rat(r * s)),
            (ExactValue::Rat(r), ExactValue::Real(x))
            | (ExactValue::Real(x), ExactValue::Rat(r)) => {
                Ok(ExactReal::make(r * &x.a, r * &x.b, x.d.clone()))
            }
            (ExactValue::Real(x), ExactValue::Real(y)) => {
                if x.d == y.d {
                    let d = Rat::from_int(x.d.clone());
                    let a = &(&x.a * &y.a) + &(&(&x.b * &y.b) * &d);
                    let b = &(&x.a * &y.b) + &(&x.b * &y.a);
                    Ok(ExactReal::make(a, b, x.d.clone()))
                } else if x.a.is_zero() && y.a.is_zero() {
                    // b√d · e√f = b e g √((d/g)(f/g)), g = gcd(d, f); (d/g)(f/g) is square-free.
                    let g = x.d.gcd(&y.d);
                    let dg = x.d.div_rem_trunc(&g)?.0;
                    let fg = y.d.div_rem_trunc(&g)?.0;
                    let coefficient = &(&x.b * &y.b) * &Rat::from_int(g);
                    let radicand = &dg * &fg;
                    if radicand.is_one() {
                        Ok(ExactValue::Rat(coefficient))
                    } else {
                        Ok(ExactReal::make(Rat::zero(), coefficient, radicand))
                    }
                } else {
                    Err(FormulaError::MixedRoots)
                }
            }
        }
    }

    /// `1 / self`, rationalising: `1 / (a + b√d) = (a - b√d) / (a² - b² d)`.
    pub fn recip(&self) -> Result<ExactValue, FormulaError> {
        match self {
            ExactValue::Rat(r) => Ok(ExactValue::Rat(r.recip()?)),
            ExactValue::Real(x) => {
                let n = x.norm();
                let c = x.conjugate();
                Ok(ExactReal::make(
                    c.a.checked_div(&n)?,
                    c.b.checked_div(&n)?,
                    c.d,
                ))
            }
        }
    }

    /// `self / other`; a zero divisor is [`FormulaError::DivisionByZero`].
    pub fn div(&self, other: &ExactValue) -> Result<ExactValue, FormulaError> {
        self.mul(&other.recip()?)
    }

    /// -1, 0 or 1, exactly.
    pub fn signum(&self) -> i8 {
        match self {
            ExactValue::Rat(r) => r.signum(),
            ExactValue::Real(x) => x.signum(),
        }
    }

    /// `|self|`.
    pub fn abs(&self) -> ExactValue {
        if self.signum() < 0 {
            self.neg()
        } else {
            self.clone()
        }
    }

    /// The exact order of two values, whatever their radicands; no floating point.
    ///
    /// The comparison of two values with different radicands goes through steps that cannot
    /// fail for values in the form; should one fail all the same (a bug), this falls back to a
    /// fixed order of the parts, never `Equal` for two different values. Code whose result
    /// rests on the order, such as the check of a candidate, uses [`ExactValue::try_cmp_exact`],
    /// which reports that case as [`FormulaError::Internal`].
    pub fn cmp_exact(&self, other: &ExactValue) -> Ordering {
        match self.try_cmp_exact(other) {
            Ok(o) => o,
            Err(_) => self.structural_cmp(other),
        }
    }

    /// The exact order of two values, whatever their radicands; an unexpected failure of the
    /// steps for different radicands is [`FormulaError::Internal`], never a guess.
    pub fn try_cmp_exact(&self, other: &ExactValue) -> Result<Ordering, FormulaError> {
        let s = match self.sub(other) {
            Ok(diff) => diff.signum(),
            Err(_) => self.sign_of_mixed_difference(other)?,
        };
        Ok(s.cmp(&0))
    }

    /// A fixed total order of the parts `(d, a, b)`, equal only for equal values.
    fn structural_cmp(&self, other: &ExactValue) -> Ordering {
        let key = |v: &ExactValue| {
            let (a, b) = v.parts();
            (v.radicand().cloned().unwrap_or_else(Int::zero), a, b)
        };
        key(self).cmp(&key(other))
    }

    /// The sign of `self - other` for two values with different radicands, `r + u + v` with
    /// `r = a - c`, `u = b√d` and `v = -e√f`. `u + v` takes the sign of the term with the larger
    /// square. When `r` and `u + v` differ in sign, `r²` is compared with
    /// `(u + v)² = b² d + e² f + 2 u v`, which has a single root and so an exact sign. A step
    /// that leaves the form, which does not happen for values in it, is
    /// [`FormulaError::Internal`].
    fn sign_of_mixed_difference(&self, other: &ExactValue) -> Result<i8, FormulaError> {
        let (a, b) = self.parts();
        let (c, e) = other.parts();
        let d = self.radicand().cloned().unwrap_or_else(Int::one);
        let f = other.radicand().cloned().unwrap_or_else(Int::one);
        let r = &a - &c;
        let u = ExactReal::make(Rat::zero(), b.clone(), d.clone());
        let v = ExactReal::make(Rat::zero(), e.neg(), f.clone());
        let u2 = &(&b * &b) * &Rat::from_int(d);
        let v2 = &(&e * &e) * &Rat::from_int(f);
        let s_sign = match u2.cmp(&v2) {
            Ordering::Greater => u.signum(),
            Ordering::Less => v.signum(),
            Ordering::Equal => 0,
        };
        let r_sign = r.signum();
        if r_sign == 0 {
            return Ok(s_sign);
        }
        if s_sign == 0 || s_sign == r_sign {
            return Ok(r_sign);
        }
        let internal = |_| FormulaError::Internal;
        let uv = u.mul(&v).map_err(internal)?;
        let two_uv = uv
            .mul(&ExactValue::Rat(Rat::from_i64(2)))
            .map_err(internal)?;
        let s2 = two_uv.add(&ExactValue::Rat(&u2 + &v2)).map_err(internal)?;
        let r2 = ExactValue::Rat(&r * &r);
        let diff = r2.sub(&s2).map_err(internal)?;
        match diff.signum() {
            1 => Ok(r_sign),
            -1 => Ok(s_sign),
            // r² = (u + v)² with r and u + v of opposite signs would make them equal in size,
            // which a root of a non-square never is.
            _ => Err(FormulaError::Internal),
        }
    }

    /// `self^n` for a whole `n`; a negative `n` gives the reciprocal and `0^0` is `1`. Repeated
    /// squaring, one step per multiplication plus the number costs, and every part is checked
    /// against the digit limit as it is built.
    pub fn pow_int(&self, n: &Int, budget: &mut Budget) -> Result<ExactValue, FormulaError> {
        if let ExactValue::Rat(r) = self {
            let v = r.pow(&Rat::from_int(n.clone()), budget.limits().number_digits)?;
            check_digits(&ExactValue::Rat(v.clone()), budget)?;
            return Ok(ExactValue::Rat(v));
        }
        if n.is_zero() {
            return Ok(ExactValue::Rat(Rat::one()));
        }
        let base = if n.is_negative() {
            self.recip()?
        } else {
            self.clone()
        };
        let mut e = n.magnitude().to_u64().ok_or(FormulaError::TooLarge)?;
        let mut result = ExactValue::Rat(Rat::one());
        let mut square = base;
        loop {
            if e & 1 == 1 {
                result = charged_mul(&result, &square, budget)?;
            }
            e >>= 1;
            if e == 0 {
                break;
            }
            square = charged_mul(&square, &square, budget)?;
        }
        Ok(result)
    }

    /// The exact square root: of a fraction, `sqrt(8)` is `2 * sqrt(2)` and `sqrt(9 / 4)` is
    /// `1.5`; of a value with a root, only when the result is again in the form. A negative
    /// value is [`FormulaError::NegativeRoot`]; a root outside the form of stage A1 is
    /// [`FormulaError::MixedRoots`].
    pub fn sqrt(&self, budget: &mut Budget) -> Result<ExactValue, FormulaError> {
        match self {
            ExactValue::Rat(r) => sqrt_rat(r, budget),
            ExactValue::Real(x) => x.sqrt(),
        }
    }

    /// The largest whole number not above the value, exactly.
    pub fn floor(&self) -> Result<Int, FormulaError> {
        match self {
            ExactValue::Rat(r) => Ok(r.floor()),
            ExactValue::Real(x) => {
                // b√d lies in [F, F + 1) for b > 0 and in (-F - 1, -F] for b < 0, where
                // F = floor(sqrt(b² d)) = isqrt(floor(b² d)).
                let b2d = &(&x.b * &x.b) * &Rat::from_int(x.d.clone());
                let f = Int::from(b2d.floor().magnitude().isqrt());
                let low = if x.b.is_negative() {
                    -(&f + &Int::one())
                } else {
                    f
                };
                let n = (&x.a + &Rat::from_int(low)).floor();
                let next = &n + &Int::one();
                if self.cmp_exact(&ExactValue::Rat(Rat::from_int(next.clone()))) == Ordering::Less {
                    Ok(n)
                } else {
                    Ok(next)
                }
            }
        }
    }
}

impl fmt::Display for ExactReal {
    /// `(a + b * sqrt(d)) / c` as output.md section 2 writes it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (a, b, d, c) = self.print_parts();
        let root = format!("sqrt({d})");
        let magnitude = b.abs();
        let b_term = if magnitude.is_one() {
            root
        } else {
            format!("{magnitude} * {root}")
        };
        let top = if a.is_zero() {
            if b.is_negative() {
                format!("-{b_term}")
            } else {
                b_term
            }
        } else {
            let sign = if b.is_negative() { '-' } else { '+' };
            format!("{a} {sign} {b_term}")
        };
        if c.is_one() {
            f.write_str(&top)
        } else if a.is_zero() {
            write!(f, "{top} / {c}")
        } else {
            write!(f, "({top}) / {c}")
        }
    }
}

impl fmt::Display for ExactValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExactValue::Rat(r) => write!(f, "{r}"),
            ExactValue::Real(x) => write!(f, "{x}"),
        }
    }
}

/// `x * y` charged one step plus the number costs, with its parts checked against the digit
/// limit.
pub(super) fn charged_mul(
    x: &ExactValue,
    y: &ExactValue,
    budget: &mut Budget,
) -> Result<ExactValue, FormulaError> {
    budget.charge(1)?;
    let r = x.mul(y)?;
    charge_number_op(&[x, y, &r], budget)?;
    check_digits(&r, budget)?;
    Ok(r)
}

/// Charges the number cost of one operation on these values (guide section 6.5).
pub(super) fn charge_number_op(
    values: &[&ExactValue],
    budget: &mut Budget,
) -> Result<(), FormulaError> {
    let mut parts: Vec<Rat> = Vec::new();
    for v in values {
        let (a, b) = v.parts();
        parts.push(a);
        parts.push(b);
    }
    let refs: Vec<&Rat> = parts.iter().collect();
    budget.charge_other_op(&refs)?;
    Ok(())
}

/// Checks each part of a value against the digit limit.
pub(super) fn check_digits(v: &ExactValue, budget: &Budget) -> Result<(), FormulaError> {
    let (a, b) = v.parts();
    budget.check_digits(&a)?;
    budget.check_digits(&b)?;
    Ok(())
}

/// The exact square root of a fraction: `sqrt(p / q) = sp √(fp fq) / (sq fq)` with
/// `p = sp² fp` and `q = sq² fq`; `fp fq` is square-free because `p` and `q` are coprime.
fn sqrt_rat(r: &Rat, budget: &mut Budget) -> Result<ExactValue, FormulaError> {
    if r.is_negative() {
        return Err(FormulaError::NegativeRoot);
    }
    if let Some(s) = r.sqrt_exact() {
        return Ok(ExactValue::Rat(s));
    }
    let (sp, fp) = square_free(r.numer(), budget)?;
    let (sq, fq) = square_free(r.denom(), budget)?;
    let d = &fp * &fq;
    let b = Rat::new(sp, &sq * &fq)?;
    if d.is_one() {
        return Ok(ExactValue::Rat(b));
    }
    Ok(ExactReal::make(Rat::zero(), b, d))
}

/// `n = s² f` with `f` free of square factors, for `n > 0`, by trial division: every prime
/// below the cube root of what remains is divided out, after which what remains has at most two
/// prime factors and is a square exactly when it is `p²`. One step per divisor tried.
pub(super) fn square_free(n: &Int, budget: &mut Budget) -> Result<(Int, Int), FormulaError> {
    let mut m = n.magnitude();
    let mut s = Int::one();
    let mut f = Int::one();
    if m.is_zero() {
        return Ok((Int::zero(), Int::one()));
    }
    let mut p: u64 = 2;
    loop {
        // Stop once p³ > m.
        let cube = u128::from(p)
            .checked_mul(u128::from(p))
            .and_then(|q| q.checked_mul(u128::from(p)));
        match (cube, m.to_u128()) {
            (Some(c), Some(mv)) if c > mv => break,
            (None, _) => return Err(FormulaError::TooLarge),
            _ => {}
        }
        budget.charge(1)?;
        let mut e = 0u64;
        while let Ok((q, 0)) = m.div_rem_u64(p) {
            m = q;
            e = e.saturating_add(1);
        }
        if e > 0 {
            let pi = Int::from_u64(p);
            s = &s * &pi.pow(e / 2);
            if e % 2 == 1 {
                f = &f * &pi;
            }
        }
        p = if p == 2 {
            3
        } else {
            p.checked_add(2).ok_or(FormulaError::TooLarge)?
        };
    }
    if !m.is_one() {
        let m_int = Int::from(m.clone());
        if m.is_perfect_square() {
            s = &s * &Int::from(m.isqrt());
        } else {
            f = &f * &m_int;
        }
    }
    Ok((s, f))
}

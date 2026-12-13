//! Interval arithmetic over exact rationals.
//!
//! A [`Ball`] is a closed interval `[lo, hi]` of exact [`Rat`] bounds with `lo <= hi`. Every
//! operation returns an interval that contains every value the operation can take when its
//! operands range over their intervals; there is no point value and no rounding to nearest.
//! After each operation the bounds are rounded outward to multiples of `10^-p`, `p` being the
//! working [`Precision`] (digits after the decimal point), so numbers stay small.
//!
//! Every number operation is charged to the [`Budget`] by the fixed table of guide section
//! 6.5, and every loop charges one step per round.

use std::cmp::Ordering;

use verilang_core::budget::{Budget, BudgetError, steps};
use verilang_core::num::{Int, NumError, Rat, power_too_large};

use super::elementary::Constants;

/// The highest working precision, in digits after the decimal point. A request above it is
/// refused with [`BudgetError::Digits`]: no number of the language can need more (the default
/// digit limit is 100 000).
pub const MAX_PRECISION: u64 = 250_000;

/// What makes an operation undefined somewhere on its input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UndefinedKind {
    /// A divisor interval that contains zero.
    DivisionByZero,
    /// `sqrt` of an interval that reaches below zero.
    SqrtOfNegative,
    /// `log` of an interval that reaches to zero or below.
    LogOfNonPositive,
}

/// An operation is undefined over part or all of its input interval. No bound is given: a
/// side that is undefined anywhere on an interval must not produce a root there (guide
/// section 7, `numeric/roots.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Undefined {
    /// Which operation and why.
    pub kind: UndefinedKind,
    /// True when the operation is undefined on the whole input: for a point argument this is
    /// the error itself (`sqrt(-1)`, `log(0)`, `1 / 0`). False when only part of the interval
    /// is outside the domain, which a narrower interval may avoid.
    pub everywhere: bool,
}

/// Why a numeric operation has no bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NumericError {
    /// A budget ran out: steps, or a number too large for the digit limit.
    Budget(BudgetError),
    /// The operation is undefined over part or all of the input.
    Undefined(Undefined),
}

impl From<BudgetError> for NumericError {
    fn from(e: BudgetError) -> Self {
        NumericError::Budget(e)
    }
}

/// The result of a numeric operation.
pub type NumResult<T> = Result<T, NumericError>;

/// Maps a number error that the callers rule out (a zero denominator) to an outcome rather
/// than a panic.
fn from_num(_: NumError) -> NumericError {
    NumericError::Undefined(Undefined {
        kind: UndefinedKind::DivisionByZero,
        everywhere: true,
    })
}

/// A working precision: bounds are rounded outward to multiples of `10^-digits`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Precision {
    digits: u64,
    scale: Int,
    ulp: Rat,
}

impl Precision {
    /// The precision of `digits` digits after the decimal point. Refused above
    /// [`MAX_PRECISION`]. Charges the cost of computing `10^digits`.
    pub fn new(digits: u64, meter: &mut Meter<'_>) -> NumResult<Precision> {
        if digits > MAX_PRECISION {
            return Err(BudgetError::Digits.into());
        }
        let scale = Int::from_i64(10).pow(digits);
        meter.charge_limbs(scale.limbs())?;
        let ulp = Rat::new(Int::one(), scale.clone()).map_err(from_num)?;
        Ok(Precision { digits, scale, ulp })
    }

    /// Digits after the decimal point.
    pub fn digits(&self) -> u64 {
        self.digits
    }

    /// One unit in the last place: `10^-digits`.
    pub fn ulp(&self) -> &Rat {
        &self.ulp
    }

    /// `10^digits`.
    pub(super) fn scale(&self) -> &Int {
        &self.scale
    }
}

/// The step meter of the numeric code: the run's [`Budget`] and a cache of the constants
/// `pi` and `log(2)`. Keep one meter (or carry its [`Constants`] over with
/// [`Meter::into_constants`] and [`Meter::with_constants`]) across the evaluations of one
/// estimate so the constants are computed once per precision.
#[derive(Debug)]
pub struct Meter<'a> {
    budget: &'a mut Budget,
    pub(super) constants: Constants,
}

impl<'a> Meter<'a> {
    /// A meter charging `budget`, with no constants computed yet.
    pub fn new(budget: &'a mut Budget) -> Meter<'a> {
        Meter {
            budget,
            constants: Constants::default(),
        }
    }

    /// A meter charging `budget` that reuses constants an earlier meter computed.
    pub fn with_constants(budget: &'a mut Budget, constants: Constants) -> Meter<'a> {
        Meter { budget, constants }
    }

    /// The cached constants, to hand to a later meter.
    pub fn into_constants(self) -> Constants {
        self.constants
    }

    /// The budget being charged.
    pub fn budget(&mut self) -> &mut Budget {
        self.budget
    }

    /// One round of a loop: [`steps::ENGINE_ROUND`].
    pub(super) fn round_step(&mut self) -> NumResult<()> {
        Ok(self.budget.charge(steps::ENGINE_ROUND)?)
    }

    /// A number operation on numbers of at most `limbs` limbs.
    pub(super) fn charge_limbs(&mut self, limbs: usize) -> NumResult<()> {
        let limbs = u64::try_from(limbs).unwrap_or(u64::MAX);
        Ok(self.budget.charge_number_op(limbs)?)
    }

    /// The digit limit of the run.
    pub(super) fn number_digits(&self) -> u64 {
        self.budget.limits().number_digits
    }
}

// Exact operations on rationals, each charged by the table.

/// `a + b`.
pub(super) fn add(m: &mut Meter<'_>, a: &Rat, b: &Rat) -> NumResult<Rat> {
    let r = a + b;
    m.budget.charge_add_like(&[a, b, &r])?;
    Ok(r)
}

/// `a - b`.
pub(super) fn sub(m: &mut Meter<'_>, a: &Rat, b: &Rat) -> NumResult<Rat> {
    let r = a - b;
    m.budget.charge_add_like(&[a, b, &r])?;
    Ok(r)
}

/// `a * b`.
pub(super) fn mul(m: &mut Meter<'_>, a: &Rat, b: &Rat) -> NumResult<Rat> {
    let r = a * b;
    m.budget.charge_other_op(&[a, b, &r])?;
    Ok(r)
}

/// `a / b`; `b` is never zero where this is called.
pub(super) fn div(m: &mut Meter<'_>, a: &Rat, b: &Rat) -> NumResult<Rat> {
    let r = a.checked_div(b).map_err(from_num)?;
    m.budget.charge_other_op(&[a, b, &r])?;
    Ok(r)
}

// Exact operations on whole numbers, for the fixed-point series, each charged by the table.

/// `a + b`.
pub(super) fn iadd(m: &mut Meter<'_>, a: &Int, b: &Int) -> NumResult<Int> {
    let r = a + b;
    let limbs = a.limbs().max(b.limbs()).max(r.limbs());
    m.budget
        .charge_whole_add(u64::try_from(limbs).unwrap_or(u64::MAX))?;
    Ok(r)
}

/// `a - b`.
pub(super) fn isub(m: &mut Meter<'_>, a: &Int, b: &Int) -> NumResult<Int> {
    iadd(m, a, &b.neg())
}

/// `a * b`.
pub(super) fn imul(m: &mut Meter<'_>, a: &Int, b: &Int) -> NumResult<Int> {
    let r = a * b;
    m.charge_limbs(a.limbs().max(b.limbs()).max(r.limbs()))?;
    Ok(r)
}

/// `a / b` rounded towards zero; `b` is never zero where this is called.
pub(super) fn idiv(m: &mut Meter<'_>, a: &Int, b: &Int) -> NumResult<Int> {
    let (q, _) = a.div_rem_trunc(b).map_err(from_num)?;
    m.charge_limbs(a.limbs().max(b.limbs()))?;
    Ok(q)
}

/// The largest multiple of `10^-p` not above `x`.
pub(super) fn floor_to(m: &mut Meter<'_>, x: &Rat, prec: &Precision) -> NumResult<Rat> {
    if x.is_whole() {
        return Ok(x.clone());
    }
    let top = x.numer() * prec.scale();
    let q = top.div_floor(x.denom()).map_err(from_num)?;
    let limbs = top.limbs().max(x.denom().limbs());
    let r = Rat::new(q, prec.scale().clone()).map_err(from_num)?;
    m.charge_limbs(limbs.max(r.limbs()))?;
    Ok(r)
}

/// The smallest multiple of `10^-p` not below `x`.
pub(super) fn ceil_to(m: &mut Meter<'_>, x: &Rat, prec: &Precision) -> NumResult<Rat> {
    Ok(floor_to(m, &x.neg(), prec)?.neg())
}

/// The smaller of two rationals.
fn min_rat(a: Rat, b: Rat) -> Rat {
    if b < a { b } else { a }
}

/// The larger of two rationals.
fn max_rat(a: Rat, b: Rat) -> Rat {
    if b > a { b } else { a }
}

/// A closed interval of exact rationals, `lo <= hi`, guaranteed to contain a true value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ball {
    lo: Rat,
    hi: Rat,
}

impl Ball {
    /// The exact value `r`, as an interval of width zero. Not rounded.
    pub fn point(r: Rat) -> Ball {
        Ball {
            lo: r.clone(),
            hi: r,
        }
    }

    /// The interval `[lo, hi]`; `None` when `lo > hi`. Not rounded.
    pub fn new(lo: Rat, hi: Rat) -> Option<Ball> {
        if lo <= hi {
            Some(Ball { lo, hi })
        } else {
            None
        }
    }

    /// The smallest interval holding both `a` and `b`, in either order.
    pub fn spanning(a: Rat, b: Rat) -> Ball {
        if a <= b {
            Ball { lo: a, hi: b }
        } else {
            Ball { lo: b, hi: a }
        }
    }

    /// The lower bound.
    pub fn lo(&self) -> &Rat {
        &self.lo
    }

    /// The upper bound.
    pub fn hi(&self) -> &Rat {
        &self.hi
    }

    /// Whether the interval is a single exact value.
    pub fn is_point(&self) -> bool {
        self.lo == self.hi
    }

    /// `hi - lo`, exact.
    pub fn width(&self) -> Rat {
        &self.hi - &self.lo
    }

    /// The larger of `|lo|` and `|hi|`: a bound on the magnitude of every value inside.
    pub fn max_abs(&self) -> Rat {
        max_rat(self.lo.abs(), self.hi.abs())
    }

    /// Whether `r` lies in the interval.
    pub fn contains(&self, r: &Rat) -> bool {
        &self.lo <= r && r <= &self.hi
    }

    /// Whether `other` lies wholly inside this interval.
    pub fn contains_ball(&self, other: &Ball) -> bool {
        self.lo <= other.lo && other.hi <= self.hi
    }

    /// Whether zero lies in the interval.
    pub fn contains_zero(&self) -> bool {
        self.lo.signum() <= 0 && self.hi.signum() >= 0
    }

    /// Every value here is below every value of `other`: `hi < other.lo`.
    pub fn definitely_lt(&self, other: &Ball) -> bool {
        self.hi < other.lo
    }

    /// Every value here is above every value of `other`: `lo > other.hi`.
    pub fn definitely_gt(&self, other: &Ball) -> bool {
        self.lo > other.hi
    }

    /// The two intervals share at least one value.
    pub fn overlaps(&self, other: &Ball) -> bool {
        self.lo <= other.hi && other.lo <= self.hi
    }

    /// The sign every value has: `Some(Less)` when all are below zero, `Some(Greater)` when
    /// all are above, `Some(Equal)` for the point zero, `None` when the interval holds zero
    /// and something else.
    pub fn sign(&self) -> Option<Ordering> {
        if self.lo.signum() > 0 {
            Some(Ordering::Greater)
        } else if self.hi.signum() < 0 {
            Some(Ordering::Less)
        } else if self.lo.is_zero() && self.hi.is_zero() {
            Some(Ordering::Equal)
        } else {
            None
        }
    }

    /// The smallest interval holding both.
    pub fn hull(&self, other: &Ball) -> Ball {
        Ball {
            lo: min_rat(self.lo.clone(), other.lo.clone()),
            hi: max_rat(self.hi.clone(), other.hi.clone()),
        }
    }

    /// `-x`, exact.
    pub fn neg(&self) -> Ball {
        Ball {
            lo: self.hi.neg(),
            hi: self.lo.neg(),
        }
    }

    /// `|x|`, exact: `[0, max]` when the interval holds zero.
    pub fn abs(&self) -> Ball {
        if !self.lo.is_negative() {
            self.clone()
        } else if self.hi.signum() <= 0 {
            self.neg()
        } else {
            Ball {
                lo: Rat::zero(),
                hi: self.max_abs(),
            }
        }
    }

    /// The interval with its bounds rounded outward to multiples of `10^-p`.
    pub fn round(&self, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
        let lo = floor_to(m, &self.lo, prec)?;
        let hi = ceil_to(m, &self.hi, prec)?;
        Ok(Ball { lo, hi })
    }

    /// Rounds outward and checks the whole part of both bounds against the digit limit.
    fn finish(lo: Rat, hi: Rat, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
        let lo = floor_to(m, &lo, prec)?;
        let hi = ceil_to(m, &hi, prec)?;
        let limit = m.number_digits();
        // Decision: only the whole part is checked against the digit limit, so a working
        // precision above the limit does not by itself refuse a computation.
        if !lo.floor().fits_digits(limit) || !hi.ceil().fits_digits(limit) {
            return Err(BudgetError::Digits.into());
        }
        Ok(Ball { lo, hi })
    }

    /// `x + y`.
    pub fn add(&self, other: &Ball, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
        let lo = add(m, &self.lo, &other.lo)?;
        let hi = add(m, &self.hi, &other.hi)?;
        Ball::finish(lo, hi, prec, m)
    }

    /// `x - y`.
    pub fn sub(&self, other: &Ball, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
        let lo = sub(m, &self.lo, &other.hi)?;
        let hi = sub(m, &self.hi, &other.lo)?;
        Ball::finish(lo, hi, prec, m)
    }

    /// `x * y`: the least and greatest of the products of the bounds.
    pub fn mul(&self, other: &Ball, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
        let (lo, hi) = extremes(m, self, other, mul)?;
        Ball::finish(lo, hi, prec, m)
    }

    /// `x / y`. A divisor interval that contains zero is [`UndefinedKind::DivisionByZero`],
    /// everywhere when the divisor is the point zero.
    pub fn div(&self, other: &Ball, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
        if other.contains_zero() {
            return Err(NumericError::Undefined(Undefined {
                kind: UndefinedKind::DivisionByZero,
                everywhere: other.lo.is_zero() && other.hi.is_zero(),
            }));
        }
        // With the divisor of one sign, x / y is monotone in each argument on the box, so
        // its extremes are among the quotients of the bounds.
        let (lo, hi) = extremes(m, self, other, div)?;
        Ball::finish(lo, hi, prec, m)
    }

    /// `x^n` for a whole `n`. Tight: an even power of an interval that holds zero is
    /// `[0, max^n]`. `x^0` is 1, as `0^0` is in the language. A negative `n` takes the
    /// reciprocal first, so an interval holding zero is [`UndefinedKind::DivisionByZero`].
    /// Refused with [`BudgetError::Digits`] before computing when the result must have more
    /// digits than the limit allows.
    pub fn pow(&self, n: i64, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
        if n == 0 {
            return Ok(Ball::point(Rat::one()));
        }
        let base = if n < 0 {
            Ball::point(Rat::one()).div(self, prec, m)?
        } else {
            self.clone()
        };
        let e = n.unsigned_abs();
        let mx = base.max_abs();
        let limit = m.number_digits();
        // A base of at least 2 whose power must be too long is refused before anything is
        // computed; otherwise `pow_dir` checks each partial power as it grows.
        let whole = Rat::from_int(mx.floor());
        if whole >= Rat::from_i64(2) && power_too_large(&whole, &Rat::from_u64(e), limit) {
            return Err(BudgetError::Digits.into());
        }
        let even = e.is_multiple_of(2);
        let (lo, hi) = if !base.lo.is_negative() {
            (
                pow_dir(m, &base.lo, e, false, prec)?,
                pow_dir(m, &base.hi, e, true, prec)?,
            )
        } else if base.hi.signum() <= 0 {
            let a = base.hi.neg();
            let b = base.lo.neg();
            if even {
                (
                    pow_dir(m, &a, e, false, prec)?,
                    pow_dir(m, &b, e, true, prec)?,
                )
            } else {
                (
                    pow_dir(m, &b, e, true, prec)?.neg(),
                    pow_dir(m, &a, e, false, prec)?.neg(),
                )
            }
        } else if even {
            (Rat::zero(), pow_dir(m, &mx, e, true, prec)?)
        } else {
            (
                pow_dir(m, &base.lo.neg(), e, true, prec)?.neg(),
                pow_dir(m, &base.hi, e, true, prec)?,
            )
        };
        Ball::finish(lo, hi, prec, m)
    }

    /// The interval moved into `[floor, ceil]` where it reaches outside: sound when every
    /// true value is known to lie in `[floor, ceil]`.
    pub(super) fn clamp(self, floor: &Rat, ceil: &Rat) -> Ball {
        let lo = if &self.lo < floor {
            floor.clone()
        } else {
            self.lo
        };
        let hi = if &self.hi > ceil {
            ceil.clone()
        } else {
            self.hi
        };
        if lo <= hi {
            Ball { lo, hi }
        } else {
            // Cannot happen when the precondition holds; keep a valid interval anyway.
            Ball {
                lo: floor.clone(),
                hi: ceil.clone(),
            }
        }
    }

    /// Widens by `r >= 0` on each side.
    pub(super) fn widen(&self, r: &Rat, m: &mut Meter<'_>) -> NumResult<Ball> {
        let lo = sub(m, &self.lo, r)?;
        let hi = add(m, &self.hi, r)?;
        Ok(Ball { lo, hi })
    }
}

/// The least and greatest of `op` over the bounds of `a` and `b` (two products when one is a
/// point, four otherwise).
fn extremes(
    m: &mut Meter<'_>,
    a: &Ball,
    b: &Ball,
    op: fn(&mut Meter<'_>, &Rat, &Rat) -> NumResult<Rat>,
) -> NumResult<(Rat, Rat)> {
    let mut lo: Option<Rat> = None;
    let mut hi: Option<Rat> = None;
    let xs: &[&Rat] = if a.is_point() {
        &[&a.lo]
    } else {
        &[&a.lo, &a.hi]
    };
    let ys: &[&Rat] = if b.is_point() {
        &[&b.lo]
    } else {
        &[&b.lo, &b.hi]
    };
    for x in xs {
        for y in ys {
            let v = op(m, x, y)?;
            lo = Some(match lo {
                Some(l) => min_rat(l, v.clone()),
                None => v.clone(),
            });
            hi = Some(match hi {
                Some(h) => max_rat(h, v),
                None => v,
            });
        }
    }
    match (lo, hi) {
        (Some(l), Some(h)) => Ok((l, h)),
        _ => Ok((Rat::zero(), Rat::zero())),
    }
}

/// `x^e` for `x >= 0`, by squaring and multiplying, each product rounded down (`up` false)
/// or up. All values are at least zero and multiplication is monotone there, so every
/// partial product stays below (above) the true power: the result is a bound. Every partial
/// power computed is at most `x^e` when `x >= 1` (the base is squared only while a higher
/// bit remains), so one whose whole part passes the digit limit refuses the power.
fn pow_dir(m: &mut Meter<'_>, x: &Rat, e: u64, up: bool, prec: &Precision) -> NumResult<Rat> {
    let limit = m.number_digits();
    let round = |m: &mut Meter<'_>, v: &Rat| {
        let r = if up {
            ceil_to(m, v, prec)?
        } else {
            floor_to(m, v, prec)?
        };
        if r.floor().fits_digits(limit) {
            Ok(r)
        } else {
            Err(NumericError::Budget(BudgetError::Digits))
        }
    };
    let mut result = Rat::one();
    let mut base = x.clone();
    let mut e = e;
    while e > 0 {
        m.round_step()?;
        if e & 1 == 1 {
            let p = mul(m, &result, &base)?;
            result = round(m, &p)?;
        }
        e >>= 1;
        if e > 0 {
            let sq = mul(m, &base, &base)?;
            base = round(m, &sq)?;
        }
    }
    Ok(result)
}

//! `sqrt`, `exp`, `log`, `sin` and `cos` with guaranteed bounds.
//!
//! Each function takes an interval and returns an interval that contains the image of the
//! whole input interval, rounded outward to the working precision `p`. The work happens at
//! an internal precision `w` a few digits above `p` (more for `exp` of a large argument,
//! whose value has many digits before the point).
//!
//! - Argument reduction is done in [`Ball`] arithmetic, so its rounding errors are inside the
//!   bounds.
//! - Series are summed in fixed point: whole numbers `T` standing for `T / 10^w`, each
//!   division rounded towards zero. Beside each series is a count of the units of `10^-w`
//!   the rounding and the cut-off can be off by, and the sum is widened by that count.
//! - A series is summed at the exact grid point `c` nearest the middle of its reduced
//!   argument interval, and widened by `L·rad`, where `rad` is the distance from `c` to the
//!   far end of the interval and `L` bounds the derivative on it (mean value theorem).
//! - `exp` and `log` are increasing and `sqrt` is increasing on its domain: the image of
//!   `[a, b]` is bounded by the lower bound at `a` and the upper bound at `b`.
//! - `sin` and `cos`: the image of `[a, b]` is the hull of the values at `a` and `b` and of
//!   each extreme (1 or -1) whose point `(j + 1/2)·pi` (for `sin`) or `j·pi` (for `cos`) may
//!   lie inside `[a, b]`; an interval wider than 7 > 2·pi gives `[-1, 1]`.
//!
//! Every series term and every reduction round is one step, plus the number costs.

use verilang_core::budget::BudgetError;
use verilang_core::num::{Int, Rat};

use super::ball::{
    self, Ball, Meter, NumResult, NumericError, Precision, Undefined, UndefinedKind,
};

/// The constants `pi` and `log(2)`, cached at the highest precision computed so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Constants {
    pi: Option<(u64, Ball)>,
    ln2: Option<(u64, Ball)>,
}

/// One of the elementary functions usable inside `estimate`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Function {
    /// The square root, defined from 0.
    Sqrt,
    /// The exponential function.
    Exp,
    /// The natural logarithm, defined above 0.
    Log,
    /// The sine, argument in radians.
    Sin,
    /// The cosine, argument in radians.
    Cos,
}

impl Function {
    /// Every function, in a fixed order.
    pub const ALL: [Function; 5] = [
        Function::Sqrt,
        Function::Exp,
        Function::Log,
        Function::Sin,
        Function::Cos,
    ];

    /// The library name: `sqrt`, `exp`, `log`, `sin`, `cos`.
    pub fn name(self) -> &'static str {
        match self {
            Function::Sqrt => "sqrt",
            Function::Exp => "exp",
            Function::Log => "log",
            Function::Sin => "sin",
            Function::Cos => "cos",
        }
    }

    /// The function with this library name.
    pub fn from_name(name: &str) -> Option<Function> {
        Function::ALL.into_iter().find(|f| f.name() == name)
    }

    /// Bounds on the image of `x` at working precision `prec`.
    pub fn apply(self, x: &Ball, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
        match self {
            Function::Sqrt => sqrt(x, prec, m),
            Function::Exp => exp(x, prec, m),
            Function::Log => log(x, prec, m),
            Function::Sin => sin(x, prec, m),
            Function::Cos => cos(x, prec, m),
        }
    }

    /// The exact value at `x` where the estimate rule evaluates exactly: `exp(0)`, `log(1)`,
    /// `sin(0)`, `cos(0)` and square roots of squares of fractions (guide section 7).
    /// `None` elsewhere, including outside the domain.
    pub fn exact(self, x: &Rat) -> Option<Rat> {
        match self {
            Function::Sqrt if x.is_negative() => None,
            Function::Sqrt => x.sqrt_exact(),
            Function::Exp => x.is_zero().then(Rat::one),
            Function::Log => x.is_one().then(Rat::zero),
            Function::Sin => x.is_zero().then(Rat::zero),
            Function::Cos => x.is_zero().then(Rat::one),
        }
    }
}

/// `a / b` as a fraction; `b` is never zero where this is called.
fn frac(a: i64, b: i64) -> Rat {
    Rat::new(Int::from_i64(a), Int::from_i64(b)).unwrap_or_default()
}

/// The exact point `v`.
fn pt(v: Rat) -> Ball {
    Ball::point(v)
}

/// The exact point `v`.
fn pt_i(v: i64) -> Ball {
    Ball::point(Rat::from_i64(v))
}

/// Decimal digits of `n`.
fn dec_len(n: u64) -> u64 {
    let mut d = 1;
    let mut v = n;
    while v >= 10 {
        v /= 10;
        d += 1;
    }
    d
}

/// Guard digits for a computation at `digits` digits: they absorb the rounding errors of the
/// series (a few units of the last place per term, at most a few times `digits` terms), so
/// they decide how tight the result is, never whether it holds.
fn guard(digits: u64) -> u64 {
    10 + 2 * dec_len(digits)
}

/// The internal precision for an output precision `p` that needs `extra` more digits.
fn working(p: u64, extra: u64) -> u64 {
    let base = p.saturating_add(extra);
    base.saturating_add(guard(base))
}

/// An impossible outcome (a broken precondition), refused rather than answered wrongly.
fn impossible() -> NumericError {
    NumericError::Budget(BudgetError::Steps)
}

/// The interval with a negative lower bound raised to zero: sound for a function whose
/// values are never negative.
fn at_least_zero(b: Ball) -> Ball {
    if b.lo().is_negative() {
        let hi = if b.hi().is_negative() {
            Rat::zero()
        } else {
            b.hi().clone()
        };
        Ball::spanning(Rat::zero(), hi)
    } else {
        b
    }
}

// ---------------------------------------------------------------------------------------
// Fixed point.

/// `[s - err, s + err] / 10^w`.
fn fixed_ball(s: &Int, err: u64, w: &Precision) -> NumResult<Ball> {
    let e = Int::from_u64(err);
    let lo = Rat::new(s - &e, w.scale().clone()).map_err(|_| impossible())?;
    let hi = Rat::new(s + &e, w.scale().clone()).map_err(|_| impossible())?;
    Ok(Ball::spanning(lo, hi))
}

/// The grid point `c = C / 10^w` nearest below the middle of `r`, and `rad`, the largest
/// distance from `c` to a point of `r`.
fn mid_rad(r: &Ball, w: &Precision, m: &mut Meter<'_>) -> NumResult<(Int, Rat)> {
    let sum = ball::add(m, r.lo(), r.hi())?;
    let mid = ball::div(m, &sum, &Rat::from_i64(2))?;
    let c = ball::floor_to(m, &mid, w)?;
    let big = ball::mul(m, &c, &Rat::from_int(w.scale().clone()))?.floor();
    let above = ball::sub(m, r.hi(), &c)?;
    let below = ball::sub(m, &c, r.lo())?;
    Ok((big, if above > below { above } else { below }))
}

/// The error count of a series of `terms` terms: `per_term` units each, plus `fixed`.
fn err_count(terms: u64, per_term: u64, fixed: u64) -> u64 {
    terms.saturating_mul(per_term).saturating_add(fixed)
}

// ---------------------------------------------------------------------------------------
// Constants.

/// `pi` at precision `q`, from the cache when it holds enough digits.
///
/// Machin's formula: `pi = 16·atan(1/5) - 4·atan(1/239)`.
fn pi(q: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    if let Some((d, b)) = m.constants.pi.clone()
        && d >= q.digits()
    {
        return b.round(q, m);
    }
    let w = Precision::new(working(q.digits(), 2), m)?;
    let a5 = arc_inv(5, true, &w, m)?.mul(&pt_i(16), &w, m)?;
    let a239 = arc_inv(239, true, &w, m)?.mul(&pt_i(4), &w, m)?;
    let value = a5.sub(&a239, &w, m)?;
    m.constants.pi = Some((w.digits(), value.clone()));
    value.round(q, m)
}

/// `log(2)` at precision `q`, from the cache when it holds enough digits.
///
/// `log(2) = 18·atanh(1/26) - 2·atanh(1/4801) + 8·atanh(1/8749)`.
fn ln2(q: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    if let Some((d, b)) = m.constants.ln2.clone()
        && d >= q.digits()
    {
        return b.round(q, m);
    }
    let w = Precision::new(working(q.digits(), 2), m)?;
    let a = arc_inv(26, false, &w, m)?.mul(&pt_i(18), &w, m)?;
    let b = arc_inv(4801, false, &w, m)?.mul(&pt_i(2), &w, m)?;
    let c = arc_inv(8749, false, &w, m)?.mul(&pt_i(8), &w, m)?;
    let value = a.sub(&b, &w, m)?.add(&c, &w, m)?;
    m.constants.ln2 = Some((w.digits(), value.clone()));
    value.round(q, m)
}

/// `atan(1/n)` (`alternate` true) or `atanh(1/n)` for a whole `n >= 2`, at precision `w`.
///
/// Series: the sum over `k >= 0` of `s^k / ((2k+1)·n^(2k+1))`, `s = -1` for `atan` and `+1`
/// for `atanh`. In fixed point, `P_0 = trunc(10^w / n)`, `P_k = trunc(P_(k-1) / n²)`, term
/// `trunc(P_k / (2k+1))`, until `P_K = 0`.
///
/// Errors, in units of `10^-w`: `P_k` is below the true `p_k = 10^w / n^(2k+1)` by less than
/// `e_k`, with `e_0 < 1` and `e_k < e_(k-1) / n² + 1 < 4/3`; a term is off by less than
/// `4/3 + 1 < 3`. The remainder from `K`: `p_K < 4/3` as `P_K = 0`; for `atan` the terms
/// alternate and fall, so the remainder is at most the first omitted term `< 4/3`; for
/// `atanh` it is at most `p_K / (1 - 1/n²) < 16/9`. So the sum is off by less than
/// `3·K + 2` units.
fn arc_inv(n: u64, alternate: bool, w: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    let n2 = n.checked_mul(n).map(Int::from_u64).ok_or_else(impossible)?;
    let mut power = ball::idiv(m, w.scale(), &Int::from_u64(n))?;
    let mut sum = Int::zero();
    let mut k: u64 = 0;
    while !power.is_zero() {
        m.round_step()?;
        let d = Int::from_u64(k.saturating_mul(2).saturating_add(1));
        let term = ball::idiv(m, &power, &d)?;
        sum = if alternate && k % 2 == 1 {
            ball::isub(m, &sum, &term)?
        } else {
            ball::iadd(m, &sum, &term)?
        };
        power = ball::idiv(m, &power, &n2)?;
        k += 1;
    }
    fixed_ball(&sum, err_count(k, 3, 2), w)
}

// ---------------------------------------------------------------------------------------
// The series at a grid point.

/// `exp(r)` for every `r` of an interval with `|r| <= 1/2`.
///
/// Series at the grid point `c = C / 10^w`: `exp(c) = sum over j >= 0 of c^j / j!`, with
/// `T_0 = 10^w`, `T_j = trunc(T_(j-1)·C / (j·10^w))`, until `T_K = 0`.
///
/// Errors, in units (`|c| <= 0.51`): `e_j <= e_(j-1)·|c| / j + 1`, so `e_j < 2.1`. The
/// remainder from `K`, by Taylor's theorem with the Lagrange remainder, is at most
/// `e^|c|·|c|^K / K! < 2·2.1` units. So the sum is off by less than `3·K + 5` units. Then
/// `|exp(r) - exp(c)| <= e^0.51·|r - c| <= 2·rad`.
fn exp_series(r: &Ball, w: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    if r.max_abs() > frac(1, 2) {
        return Err(impossible());
    }
    let (c, rad) = mid_rad(r, w, m)?;
    let mut term = w.scale().clone();
    let mut sum = Int::zero();
    let mut j: u64 = 0;
    while !term.is_zero() {
        m.round_step()?;
        sum = ball::iadd(m, &sum, &term)?;
        j += 1;
        let top = ball::imul(m, &term, &c)?;
        let bottom = w.scale() * &Int::from_u64(j);
        term = ball::idiv(m, &top, &bottom)?;
    }
    let value = fixed_ball(&sum, err_count(j, 3, 5), w)?;
    let spread = ball::mul(m, &rad, &Rat::from_i64(2))?;
    value.widen(&spread, m)
}

/// `atanh(t)` for every `t` of an interval with `|t| <= 1/5`.
///
/// Series at the grid point `c = C / 10^w`: `atanh(c) = sum over k >= 0 of c^(2k+1) / (2k+1)`,
/// with `U = trunc(C² / 10^w)`, `P_0 = C`, `P_k = trunc(P_(k-1)·U / 10^w)`, term
/// `trunc(P_k / (2k+1))`, until `P_K = 0`.
///
/// Errors, in units (`|c| <= 0.21`): `U` is off by less than 1 and `|p_(k-1)| <= 0.21·10^w`,
/// so `e_k <= e_(k-1)·0.05 + 0.21 + 1`, `e_k < 1.3`; a term is off by less than 2.3. The
/// remainder from `K` is at most `|p_K| / (1 - c²) < 1.4`. So the sum is off by less than
/// `3·K + 2` units. Then `|atanh(t) - atanh(c)| <= |t - c| / (1 - 0.21²) <= 2·rad`.
fn atanh_series(t: &Ball, w: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    if t.max_abs() > frac(1, 5) {
        return Err(impossible());
    }
    let (c, rad) = mid_rad(t, w, m)?;
    let c2 = ball::imul(m, &c, &c)?;
    let u = ball::idiv(m, &c2, w.scale())?;
    let mut power = c;
    let mut sum = Int::zero();
    let mut k: u64 = 0;
    while !power.is_zero() {
        m.round_step()?;
        let d = Int::from_u64(k.saturating_mul(2).saturating_add(1));
        let term = ball::idiv(m, &power, &d)?;
        sum = ball::iadd(m, &sum, &term)?;
        let top = ball::imul(m, &power, &u)?;
        power = ball::idiv(m, &top, w.scale())?;
        k += 1;
    }
    let value = fixed_ball(&sum, err_count(k, 3, 2), w)?;
    let spread = ball::mul(m, &rad, &Rat::from_i64(2))?;
    value.widen(&spread, m)
}

/// `sin(r)` (`cos` false) or `cos(r)` for every `r` of an interval with `|r| <= 0.8`.
///
/// Series at the grid point `c = C / 10^w`: `sin c = sum over n >= 0 of (-1)^n·c^(2n+1) /
/// (2n+1)!` and `cos c = sum over n >= 0 of (-1)^n·c^(2n) / (2n)!`, with `U = trunc(C² /
/// 10^w)`, `T_0 = C` (sin) or `10^w` (cos), `T_n = trunc(T_(n-1)·U / (q_n·10^w))` where `q_n =
/// (2n)(2n+1)` (sin) or `(2n-1)(2n)` (cos), until `T_K = 0`.
///
/// Errors, in units (`|c| <= 0.81`, `c² < 0.66`, `|t_(n-1)| <= 10^w`, `U` off by less than
/// 1): `e_n <= (e_(n-1)·0.66 + 1) / q_n + 1`, with `q_n >= 6` (sin) or `>= 2` (cos), so
/// `e_n < 1.4` (sin) or `< 2.5` (cos). Every derivative of sin and cos is at most 1, so by
/// Taylor's theorem with the Lagrange remainder the remainder from `K` is at most `|t_K|`,
/// which is below `e_K` as `T_K = 0`. So the sum is off by less than `3·K + 3` units. Then
/// the value at `r` is within `|r - c| <= rad` of the value at `c`.
fn sin_cos_series(r: &Ball, cos: bool, w: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    if r.max_abs() > frac(4, 5) {
        return Err(impossible());
    }
    let (c, rad) = mid_rad(r, w, m)?;
    let c2 = ball::imul(m, &c, &c)?;
    let u = ball::idiv(m, &c2, w.scale())?;
    let mut term = if cos { w.scale().clone() } else { c };
    let mut sum = Int::zero();
    let mut n: u64 = 0;
    while !term.is_zero() {
        m.round_step()?;
        sum = if n.is_multiple_of(2) {
            ball::iadd(m, &sum, &term)?
        } else {
            ball::isub(m, &sum, &term)?
        };
        n += 1;
        let two_n = n.saturating_mul(2);
        let q = if cos {
            two_n.saturating_sub(1).saturating_mul(two_n)
        } else {
            two_n.saturating_mul(two_n.saturating_add(1))
        };
        let top = ball::imul(m, &term, &u)?;
        let bottom = w.scale() * &Int::from_u64(q);
        term = ball::idiv(m, &top, &bottom)?;
    }
    let value = fixed_ball(&sum, err_count(n, 3, 3), w)?;
    value.widen(&rad, m)
}

// ---------------------------------------------------------------------------------------
// sqrt.

/// Bounds on `sqrt(x)` over the interval `x`. An interval reaching below zero is
/// [`UndefinedKind::SqrtOfNegative`], everywhere when it lies wholly below zero.
pub fn sqrt(x: &Ball, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    if x.lo().is_negative() {
        return Err(NumericError::Undefined(Undefined {
            kind: UndefinedKind::SqrtOfNegative,
            everywhere: x.hi().is_negative(),
        }));
    }
    if x.is_point() {
        return sqrt_point(x.lo(), prec, m);
    }
    let lo = sqrt_point(x.lo(), prec, m)?;
    let hi = sqrt_point(x.hi(), prec, m)?;
    Ball::spanning(lo.lo().clone(), hi.hi().clone()).round(prec, m)
}

/// `sqrt(x)` for an exact `x >= 0`: the exact root when there is one, otherwise
/// `[s, s + 1] / 10^p` with `s = isqrt(floor(x·10^(2p)))`. Then `s² <= x·10^(2p)` and
/// `(s + 1)² > floor(x·10^(2p))`, so `(s + 1)² >= floor(..) + 1 > x·10^(2p)`: the root lies
/// in the interval.
fn sqrt_point(x: &Rat, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    m.round_step()?;
    m.charge_limbs(x.limbs())?;
    if let Some(r) = x.sqrt_exact() {
        return Ok(pt(r));
    }
    let scale2 = prec.scale() * prec.scale();
    let top = x.numer() * &scale2;
    let n = top
        .div_floor(x.denom())
        .ok()
        .and_then(|v| v.to_nat())
        .ok_or(NumericError::Undefined(Undefined {
            kind: UndefinedKind::SqrtOfNegative,
            everywhere: true,
        }))?;
    m.charge_limbs(top.limbs())?;
    let s = n.isqrt();
    let s1 = s.add_u64(1);
    let lo = Rat::new(Int::from(s), prec.scale().clone()).map_err(|_| impossible())?;
    let hi = Rat::new(Int::from(s1), prec.scale().clone()).map_err(|_| impossible())?;
    Ok(Ball::spanning(lo, hi))
}

// ---------------------------------------------------------------------------------------
// exp.

/// `1 / log(2)` from below to 16 places; any whole `k` keeps the reduction correct, this one
/// only keeps the reduced argument small.
const INV_LN2: (i64, i64) = (14_426_950_408_889_634, 10_000_000_000_000_000);

/// Bounds on `exp(x)` over the interval `x`. Refused with [`BudgetError::Digits`] when the
/// value must have more digits before the point than the digit limit allows.
pub fn exp(x: &Ball, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    if x.is_point() {
        return exp_point(x.lo(), prec, m);
    }
    let lo = exp_point(x.lo(), prec, m)?;
    let hi = exp_point(x.hi(), prec, m)?;
    Ok(Ball::spanning(lo.lo().clone(), hi.hi().clone()))
}

/// `exp(x)` for an exact `x`.
///
/// Reduction: `x = k·log(2) + r` with a whole `k`, then `r = 2^J·s` with `|s| <= 1/2`, so
/// `exp(x) = 2^k·exp(s)^(2^J)`. `J` grows with the precision, trading series terms for
/// squarings; each squaring doubles the relative width, which the extra digits of `w`
/// absorb.
fn exp_point(x: &Rat, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    if x.is_zero() {
        return Ok(pt(Rat::one()));
    }
    let limit = m.number_digits();
    // exp(x) >= 10^limit once x >= limit·log(10); log(10) < 2.3026.
    let over = &frac(23_026, 10_000) * &Rat::from_u64(limit);
    if x > &over {
        return Err(BudgetError::Digits.into());
    }
    // exp(x) < 10^-(p+1) once x <= -(p+1)·2.31, as 2.31 > log(10): [0, 10^-p] holds it.
    let p = prec.digits();
    let under = (&frac(231, 100) * &Rat::from_u64(p.saturating_add(1))).neg();
    if x <= &under {
        return Ok(Ball::spanning(Rat::zero(), prec.ulp().clone()));
    }
    // Digits before the point: at most x·0.4343 + 1, as 1/log(10) < 0.4343.
    let mag = if x.is_negative() {
        0
    } else {
        let d = ball::mul(m, x, &frac(4_343, 10_000))?.ceil();
        d.to_u64().unwrap_or(u64::MAX).saturating_add(1)
    };
    let halvings = 8 + p.saturating_add(mag) / 50;
    // 2^J loses J·log10(2) < 0.31·J digits.
    let extra = mag.saturating_add(halvings.saturating_mul(31) / 100 + 2);
    let w = Precision::new(working(p, extra), m)?;
    let k = ball::mul(m, x, &frac(INV_LN2.0, INV_LN2.1))?.round();
    let k_abs = k.abs().to_u64().ok_or(BudgetError::Digits)?;
    let wk = Precision::new(
        w.digits().saturating_add(dec_len(k_abs)).saturating_add(1),
        m,
    )?;
    let mut r = pt(x.clone());
    if k_abs != 0 {
        let kl2 = ln2(&wk, m)?.mul(&pt(Rat::from_int(k.clone())), &wk, m)?;
        r = r.sub(&kl2, &w, m)?;
    }
    let two_j = Int::from_i64(2).pow(halvings);
    r = r.div(&pt(Rat::from_int(two_j)), &w, m)?;
    let mut squarings = halvings;
    let half = frac(1, 2);
    while r.max_abs() > half {
        m.round_step()?;
        r = r.div(&pt_i(2), &w, m)?;
        squarings = squarings.saturating_add(1);
    }
    let mut e = exp_series(&r, &w, m)?;
    for _ in 0..squarings {
        m.round_step()?;
        e = e.pow(2, &w, m)?;
    }
    if k_abs != 0 {
        let two_k = Int::from_i64(2).pow(k_abs);
        m.charge_limbs(two_k.limbs())?;
        let two_k = pt(Rat::from_int(two_k));
        e = if k.is_negative() {
            e.div(&two_k, &w, m)?
        } else {
            e.mul(&two_k, &w, m)?
        };
    }
    Ok(at_least_zero(e.round(prec, m)?))
}

// ---------------------------------------------------------------------------------------
// log.

/// Bounds on `log(x)` over the interval `x`. An interval reaching to zero or below is
/// [`UndefinedKind::LogOfNonPositive`], everywhere when it lies wholly at or below zero.
pub fn log(x: &Ball, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    if x.lo().signum() <= 0 {
        return Err(NumericError::Undefined(Undefined {
            kind: UndefinedKind::LogOfNonPositive,
            everywhere: x.hi().signum() <= 0,
        }));
    }
    if x.is_point() {
        return log_point(x.lo(), prec, m);
    }
    let lo = log_point(x.lo(), prec, m)?;
    let hi = log_point(x.hi(), prec, m)?;
    Ok(Ball::spanning(lo.lo().clone(), hi.hi().clone()))
}

/// `log(x)` for an exact `x > 0`.
///
/// Reduction: `x = 2^e·y` with `2/3 <= y <= 4/3`, so `log(x) = e·log(2) + log(y)`; then `S`
/// square roots, `log(y) = 2^S·log(z)` with `z = y^(1/2^S)`, and `log(z) = 2·atanh(t)` with
/// `t = (z - 1) / (z + 1)`, `|t| <= 1/5`. `S` grows with the precision, trading series
/// terms for square roots; the factor `2^S` widens the bounds, which the extra digits of
/// `w` absorb.
fn log_point(x: &Rat, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    if x.is_one() {
        return Ok(pt(Rat::zero()));
    }
    // x / 2^(bits(num) - bits(den)) lies in (1/2, 2); one halving or doubling then brings
    // it into [2/3, 4/3].
    let bits_n = i128::from(x.numer().bit_len());
    let bits_d = i128::from(x.denom().bit_len());
    let mut e: i128 = bits_n - bits_d;
    let shift = u64::try_from(e.unsigned_abs()).map_err(|_| BudgetError::Digits)?;
    let p2 = Rat::from_int(Int::from_i64(2).pow(shift));
    let mut y = if e >= 0 {
        ball::div(m, x, &p2)?
    } else {
        ball::mul(m, x, &p2)?
    };
    let (two_thirds, four_thirds) = (frac(2, 3), frac(4, 3));
    let mut rounds = 0;
    loop {
        m.round_step()?;
        if y > four_thirds {
            y = ball::div(m, &y, &Rat::from_i64(2))?;
            e += 1;
        } else if y < two_thirds {
            y = ball::mul(m, &y, &Rat::from_i64(2))?;
            e -= 1;
        } else {
            break;
        }
        rounds += 1;
        if rounds > 4 {
            // Cannot happen (see above); refuse rather than loop.
            return Err(impossible());
        }
    }
    let p = prec.digits();
    let roots = 4 + p / 60;
    let w = Precision::new(working(p, roots.saturating_mul(31) / 100 + 3), m)?;
    let mut z = pt(y);
    for _ in 0..roots {
        m.round_step()?;
        z = sqrt(&z, &w, m)?;
    }
    let one = pt(Rat::one());
    let t = z.sub(&one, &w, m)?.div(&z.add(&one, &w, m)?, &w, m)?;
    let factor = Int::from_i64(2).pow(roots.saturating_add(1));
    let mut value = atanh_series(&t, &w, m)?.mul(&pt(Rat::from_int(factor)), &w, m)?;
    if e != 0 {
        let e_abs = u64::try_from(e.unsigned_abs()).map_err(|_| BudgetError::Digits)?;
        let we = Precision::new(
            w.digits().saturating_add(dec_len(e_abs)).saturating_add(1),
            m,
        )?;
        let el2 = ln2(&we, m)?.mul(&pt(Rat::from_i128(e)), &we, m)?;
        value = value.add(&el2, &w, m)?;
    }
    value.round(prec, m)
}

// ---------------------------------------------------------------------------------------
// sin and cos.

/// Bounds on `sin(x)` over the interval `x`.
pub fn sin(x: &Ball, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    sin_cos(x, false, prec, m)
}

/// Bounds on `cos(x)` over the interval `x`.
pub fn cos(x: &Ball, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    sin_cos(x, true, prec, m)
}

/// `sin` (`cos` false) or `cos` over an interval.
fn sin_cos(x: &Ball, cos: bool, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    let a = sin_cos_point(x.lo(), cos, prec, m)?;
    if x.is_point() {
        return Ok(a);
    }
    let (minus_one, one) = (Rat::from_i64(-1), Rat::one());
    if x.width() > Rat::from_i64(7) {
        // Wider than 2·pi: every value is taken.
        return Ok(Ball::spanning(minus_one, one));
    }
    let b = sin_cos_point(x.hi(), cos, prec, m)?;
    let mut out = a.hull(&b);
    // Extremes at c_j = (j + 1/2)·pi for sin and j·pi for cos: 1 for even j, -1 for odd j.
    // With j0 = floor(lo / pi) and a width at most 7 < 3·pi, every c_j in [lo, hi] has
    // j0 - 2 <= j <= j0 + 4. A c_j whose enclosure only may lie inside counts as inside,
    // which can only widen the result.
    let xd = x.max_abs().ceil().decimal_digits();
    let wp = Precision::new(working(prec.digits(), xd.saturating_add(2)), m)?;
    let pi_b = pi(&wp, m)?;
    let j0 = ball::div(m, x.lo(), pi_b.lo())?.floor();
    for i in -2..=4 {
        m.round_step()?;
        let j = &j0 + &Int::from_i64(i);
        let factor = if cos {
            Rat::from_int(j.clone())
        } else {
            &Rat::from_int(j.clone()) + &frac(1, 2)
        };
        let c = pi_b.mul(&pt(factor), &wp, m)?;
        if c.overlaps(x) {
            let v = if j.is_even() { 1 } else { -1 };
            out = out.hull(&pt_i(v));
        }
    }
    Ok(out.clamp(&minus_one, &one))
}

/// `sin(x)` or `cos(x)` for an exact `x`.
///
/// Reduction: `x = k·pi/2 + r` with a whole `k` and `|r| <= pi/4` (about), then by `k mod 4`
/// one of `sin r`, `cos r`, `-sin r`, `-cos r`. `pi` is taken with as many more digits as
/// `x` has before the point, so `k·pi/2` keeps the working precision.
fn sin_cos_point(x: &Rat, cos: bool, prec: &Precision, m: &mut Meter<'_>) -> NumResult<Ball> {
    if x.is_zero() {
        return Ok(pt(if cos { Rat::one() } else { Rat::zero() }));
    }
    let w = Precision::new(working(prec.digits(), 1), m)?;
    let (r, quadrant) = if x.abs() <= frac(3, 4) {
        (pt(x.clone()), 0u8)
    } else {
        let xd = x.trunc().decimal_digits();
        let wp = Precision::new(w.digits().saturating_add(xd).saturating_add(2), m)?;
        let half_pi = pi(&wp, m)?.div(&pt_i(2), &wp, m)?;
        let k = ball::div(m, x, half_pi.lo())?.round();
        let quadrant = k
            .mod_floor(&Int::from_i64(4))
            .ok()
            .and_then(|q| q.to_i64())
            .and_then(|q| u8::try_from(q).ok())
            .ok_or_else(impossible)?;
        let kh = half_pi.mul(&pt(Rat::from_int(k)), &wp, m)?;
        (pt(x.clone()).sub(&kh, &w, m)?, quadrant)
    };
    let odd = quadrant % 2 == 1;
    let use_cos_series = cos != odd;
    let negate = if cos {
        quadrant == 1 || quadrant == 2
    } else {
        quadrant >= 2
    };
    let v = sin_cos_series(&r, use_cos_series, &w, m)?;
    let v = if negate { v.neg() } else { v };
    Ok(v.round(prec, m)?.clamp(&Rat::from_i64(-1), &Rat::one()))
}

//! Numerical estimation with guaranteed bounds: the arithmetic behind `estimate`.
//!
//! Trusted for: every digit an `estimated, N digits` answer prints. Nothing here returns a
//! point value. Every operation of [`Ball`] and every elementary function returns bounds
//! that contain the true value, and printed digits are truncated towards zero, never
//! rounded, so every printed digit is a digit of the true value (implementation guide,
//! section 7).
//!
//! - [`Ball`]: interval arithmetic over exact rationals, rounded outward to a working
//!   [`Precision`] after each operation, charged to the [`Meter`].
//! - [`sqrt`], [`exp`], [`log`], [`sin`], [`cos`] (also through [`Function`]): bounds on the
//!   image of an interval.
//! - The digits rule: [`exact_estimate`] for an exact value, [`agree`] for two bounds, and
//!   [`estimate_value`], which tries the working precisions `N + 10`, `N + 20` and `N + 40`
//!   in that order.

mod ball;
pub(in crate::math) mod closed;
pub(crate) mod elementary;
pub mod roots;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod vector_tests;

pub use ball::{
    Ball, MAX_PRECISION, Meter, NumResult, NumericError, Precision, Undefined, UndefinedKind,
};
pub use elementary::{Constants, Function, cos, exp, log, sin, sqrt};

use crate::budget::{Budget, BudgetError};
use crate::num::{Int, Rat};

/// The digits added to N for the working precisions, tried in this order (guide section 7).
pub const WORKING_EXTRA: [u64; 3] = [10, 20, 40];

/// The working precisions for an estimate of `n` digits: `n + 10`, `n + 20`, `n + 40`.
pub fn working_precisions(n: u64) -> [u64; 3] {
    WORKING_EXTRA.map(|extra| n.saturating_add(extra))
}

/// An estimated value fixed to N digits after the point: `scaled / 10^N`, the true value
/// truncated towards zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Estimate {
    digits: u64,
    scaled: Int,
}

impl Estimate {
    /// N, the digits after the point.
    pub fn digits(&self) -> u64 {
        self.digits
    }

    /// The truncated value times `10^N`.
    pub fn scaled(&self) -> &Int {
        &self.scaled
    }

    /// The truncated value, exact.
    pub fn value(&self) -> Rat {
        Rat::new(self.scaled.clone(), Int::from_i64(10).pow(self.digits)).unwrap_or_default()
    }

    /// The digits as output.md section 2, "Estimates", writes them after `≈ `: a `-` for a
    /// negative value, at least one digit before the point, exactly N digits after it. A
    /// value that truncates to zero has no sign: `0.000000`.
    pub fn printed(&self) -> String {
        let magnitude = self.scaled.magnitude().to_decimal();
        let n = usize::try_from(self.digits).unwrap_or(usize::MAX);
        let mut digits = String::new();
        if magnitude.len() <= n {
            digits.push_str(&"0".repeat(n - magnitude.len() + 1));
        }
        digits.push_str(&magnitude);
        let split = digits.len().saturating_sub(n);
        let mut out = String::new();
        if self.scaled.is_negative() {
            out.push('-');
        }
        out.push_str(digits.get(..split).unwrap_or("0"));
        if n > 0 {
            out.push('.');
            out.push_str(digits.get(split..).unwrap_or(""));
        }
        out
    }

    /// The bounds of the JSON form (output.md section 6): the printed value and the printed
    /// value plus one unit in the last digit, or for a negative value minus one unit, lower
    /// first; for a printed zero, minus and plus one unit.
    pub fn json_bounds(&self) -> (Rat, Rat) {
        let unit = Rat::new(Int::one(), Int::from_i64(10).pow(self.digits)).unwrap_or_default();
        let v = self.value();
        match self.scaled.signum() {
            0 => (unit.neg(), unit),
            s if s > 0 => {
                let up = &v + &unit;
                (v, up)
            }
            _ => {
                let down = &v - &unit;
                (down, v)
            }
        }
    }
}

/// `trunc(x · 10^n)`, charged as a conversion to decimal text.
fn truncate_scaled(x: &Rat, scale: &Int, budget: &mut Budget) -> Result<Int, BudgetError> {
    let top = x.numer() * scale;
    let q = top
        .div_rem_trunc(x.denom())
        .map(|(q, _)| q)
        .unwrap_or_default();
    let limbs = top.limbs().max(x.denom().limbs());
    budget.charge_number_op(u64::try_from(limbs).unwrap_or(u64::MAX))?;
    Ok(q)
}

/// `10^n`, charged; refused above [`MAX_PRECISION`].
fn pow10(n: u64, budget: &mut Budget) -> Result<Int, BudgetError> {
    if n > MAX_PRECISION {
        return Err(BudgetError::Digits);
    }
    let s = Int::from_i64(10).pow(n);
    budget.charge_number_op(u64::try_from(s.limbs()).unwrap_or(u64::MAX))?;
    Ok(s)
}

/// An exact value printed with its N digits, truncated: `1.5` at 6 digits is `1.500000`,
/// `-1/3` is `-0.333333`.
pub fn exact_estimate(x: &Rat, n: u64, budget: &mut Budget) -> Result<Estimate, BudgetError> {
    let scale = pow10(n, budget)?;
    Ok(Estimate {
        digits: n,
        scaled: truncate_scaled(x, &scale, budget)?,
    })
}

/// The digits rule of guide section 7: two bounds agree on N digits when they truncate to
/// the same N-digit value, and that value is the estimate. Truncation is monotone, so every
/// value between the bounds truncates to it as well. Bounds that both truncate to zero
/// agree, whatever their signs. `None` when they do not agree.
pub fn agree(
    lo: &Rat,
    hi: &Rat,
    n: u64,
    budget: &mut Budget,
) -> Result<Option<Estimate>, BudgetError> {
    let scale = pow10(n, budget)?;
    let a = truncate_scaled(lo, &scale, budget)?;
    let b = truncate_scaled(hi, &scale, budget)?;
    Ok((a == b).then_some(Estimate {
        digits: n,
        scaled: a,
    }))
}

/// [`agree`] on the bounds of a ball.
pub fn agree_ball(
    ball: &Ball,
    n: u64,
    budget: &mut Budget,
) -> Result<Option<Estimate>, BudgetError> {
    agree(ball.lo(), ball.hi(), n, budget)
}

/// Why an estimate has no digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EstimateError {
    /// A budget ran out, or the value is undefined everywhere on its input (such as `log(0)`).
    Numeric(NumericError),
    /// The bounds at the last working precision do not agree on N digits: the error
    /// `cannot_estimate`.
    CannotEstimate,
}

impl From<NumericError> for EstimateError {
    fn from(e: NumericError) -> Self {
        EstimateError::Numeric(e)
    }
}

impl From<BudgetError> for EstimateError {
    fn from(e: BudgetError) -> Self {
        EstimateError::Numeric(NumericError::Budget(e))
    }
}

/// The estimate of a value that has no exact form, to `n` digits: `eval` computes bounds
/// at each working precision of [`working_precisions`] in turn, and the first whose bounds
/// [`agree`] gives the digits. If none agree, [`EstimateError::CannotEstimate`].
///
/// Decision (the guide is silent): a result undefined over only part of its input (a
/// divisor or a `sqrt` argument whose bounds reach across zero) is tried again at the next
/// precision, and counts as not agreeing at the last; one undefined everywhere ends the
/// estimate with that error. The caller tries the exact path (guide section 7) first.
pub fn estimate_value<F>(
    n: u64,
    meter: &mut Meter<'_>,
    mut eval: F,
) -> Result<Estimate, EstimateError>
where
    F: FnMut(&Precision, &mut Meter<'_>) -> NumResult<Ball>,
{
    for p in working_precisions(n) {
        let prec = Precision::new(p, meter)?;
        match eval(&prec, meter) {
            Ok(ball) => {
                if let Some(e) = agree_ball(&ball, n, meter.budget())? {
                    return Ok(e);
                }
            }
            Err(NumericError::Undefined(u)) if !u.everywhere => {}
            Err(e) => return Err(e.into()),
        }
    }
    Err(EstimateError::CannotEstimate)
}

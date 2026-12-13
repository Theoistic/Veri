//! Polynomial in one unknown, degree 2: the quadratic formula, square roots kept exact.
//!
//! Table row "Polynomial in one unknown, degree 2 | Quadratic formula, with square roots kept
//! exact | Always | A1": the outcome is `Complete`. Numeric coefficients only; a quadratic with
//! symbols around the unknown is stage A2 and stays `unknown` (`classify` never sends one here).
//!
//! For `a x^2 + b x + c` with `a != 0` and `D = b^2 - 4ac`: no real root when `D < 0`; the
//! double root `-b / 2a`, reported once, when `D = 0`; otherwise `-b / 2a ± sqrt(D) / 2a`, built
//! with [`ExactReal::from_parts`](verilang_core::formula::ExactReal::from_parts), which pulls the
//! square factors out of `D` (so a square `D` gives two fractions). The two roots come back in
//! rising order.

use std::cmp::Ordering;

use verilang_core::budget::Budget;
use verilang_core::formula::{ExactReal, ExactValue};
use verilang_core::num::{Int, Rat};

use super::{Fail, R, round};

/// The distinct real roots of `a x^2 + b x + c`, `a` not zero, in rising order.
pub(super) fn roots(a: &Rat, b: &Rat, c: &Rat, budget: &mut Budget) -> R<Vec<ExactValue>> {
    if a.is_zero() {
        return Err(Fail::NoMethod);
    }
    round(budget)?;
    let b2 = b * b;
    let ac4 = &(a * c) * &Rat::from_i64(4);
    let disc = &b2 - &ac4;
    budget.charge_other_op(&[a, b, c, &b2, &ac4, &disc])?;
    budget.check_digits(&disc)?;
    let two_a = a * &Rat::from_i64(2);
    let centre = b.neg().checked_div(&two_a).map_err(|_| Fail::NoMethod)?;
    budget.charge_other_op(&[b, &two_a, &centre])?;
    match disc.signum() {
        s if s < 0 => Ok(Vec::new()),
        0 => Ok(vec![ExactValue::Rat(centre)]),
        _ => {
            // sqrt(D) / 2a = sqrt(p / q) / 2a = sqrt(p q) / (2a q), p q whole.
            let p = disc.numer().clone();
            let q = disc.denom().clone();
            let pq: Int = &p * &q;
            let below = &two_a * &Rat::from_int(q);
            let half = Rat::one().checked_div(&below).map_err(|_| Fail::NoMethod)?;
            budget.charge_other_op(&[&disc, &half])?;
            let plus = ExactReal::from_parts(centre.clone(), half.clone(), &pq, budget)?;
            let minus = ExactReal::from_parts(centre, half.neg(), &pq, budget)?;
            Ok(match plus.cmp_exact(&minus) {
                Ordering::Greater => vec![minus, plus],
                _ => vec![plus, minus],
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use verilang_core::budget::Limits;

    fn r(n: i64) -> Rat {
        Rat::from_i64(n)
    }

    fn text(v: &[ExactValue]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn the_shapes_of_roots() {
        let mut b = Budget::new(Limits::DEFAULT);
        assert_eq!(
            text(&roots(&r(1), &r(-5), &r(6), &mut b).unwrap()),
            ["2", "3"]
        );
        assert_eq!(text(&roots(&r(1), &r(-2), &r(1), &mut b).unwrap()), ["1"]);
        assert!(roots(&r(1), &r(0), &r(1), &mut b).unwrap().is_empty());
        assert_eq!(
            text(&roots(&r(1), &r(-1), &r(-1), &mut b).unwrap()),
            ["(1 - sqrt(5)) / 2", "(1 + sqrt(5)) / 2"]
        );
        assert_eq!(
            text(&roots(&r(-1), &r(0), &r(2), &mut b).unwrap()),
            ["-sqrt(2)", "sqrt(2)"]
        );
        assert_eq!(
            text(&roots(&r(2), &r(-3), &r(1), &mut b).unwrap()),
            ["0.5", "1"]
        );
        assert!(roots(&r(0), &r(1), &r(1), &mut b).is_err());
    }
}

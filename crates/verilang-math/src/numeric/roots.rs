//! Sign-change scan and refinement: the roots of `estimate lhs = rhs for x in a..b`.
//!
//! Trusted for: every root reported lies inside its enclosure, and the enclosure fixes N
//! digits. A root is reported only where the difference of the two sides changes sign
//! between two points and both sides have defined bounds over the whole final interval
//! between them (guide section 7): the sides are then continuous there (sums, products,
//! quotients with a divisor that is never zero, powers, and the five functions on their
//! domains), so by the intermediate value theorem a root lies inside. A point where the
//! difference is exactly zero is a root, its own enclosure.
//!
//! The method, fixed so that it is the same on every machine (the design document leaves
//! the resolution open):
//!
//! 1. **Scan.** The interval `[a, b]` is cut into [`GRID`] equal parts, and the difference
//!    `lhs - rhs` is evaluated at the `GRID + 1` points `a + i·(b - a)/GRID`, in rising
//!    order. Each point gets a sign: positive, negative, exactly zero, undefined (a side is
//!    undefined there, such as `1 / x` at 0), or undecided (its bounds hold zero at every
//!    working precision tried). A point's sign is decided at [`SCAN_PRECISION`] digits (or
//!    `N + 10` when that is fewer), and only if the bounds hold zero at the next of the
//!    precisions `N + 10`, `N + 20`, `N + 40`; a sign once decided is the true sign, so the
//!    result does not depend on the scan precision.
//! 2. **Brackets.** An exactly-zero point is a root; but when two neighbouring points and
//!    the point halfway between them are all exact zeros, the sides agree along that stretch
//!    and the digits of the roots cannot be listed (`cannot_estimate`), as for
//!    `estimate x = x for x in 0..3` (the documents do not cover it). Two points with opposite signs, with
//!    only undecided points between them, are a bracket. An exact zero or an undefined
//!    point ends the run of signs, so no bracket reaches across it: a change of order
//!    across a point where a side is undefined is not a root.
//! 3. **Refinement.** A bracket `[l, r]` is split until both ends truncate to the same
//!    N-digit value. The split point is the multiple of `10^-N` nearest the middle when one
//!    lies strictly inside, otherwise the middle; so a root that is itself such a multiple
//!    and evaluates exactly is found exactly. Signs are decided at `N + 10`, `N + 20`,
//!    `N + 40` digits. An undecided split point gives way to the middle of either half; if
//!    those are undecided too, or the rounds pass a fixed bound, the digits cannot be fixed
//!    (`cannot_estimate`). A split point where a side is undefined, or a final interval
//!    over which a side is not defined, means the sign change is a pole, which is skipped.
//!
//! Roots come out in rising order. A root where the sides touch without crossing is found
//! only if it is one of the scan points, and two roots closer than a part of the scan can
//! be missed; the evidence line says that other roots are not excluded.
//!
//! Cost: one step per scan point and per refinement round, plus what each evaluation and
//! number operation costs.

use std::cmp::Ordering;

use verilang_core::budget::BudgetError;
use verilang_core::num::{Int, Rat};

use super::ball::{self, Ball, Meter, NumericError, Precision};

/// The number of equal parts the interval is cut into for the scan.
pub const GRID: u64 = 1000;

/// The working precision of the scan, in digits after the point (`N + 10` when that is
/// fewer).
pub const SCAN_PRECISION: u64 = 20;

/// What the difference of the two sides is over an interval.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Diff {
    /// Bounds on `lhs - rhs` over the whole interval.
    Value(Ball),
    /// A side is undefined somewhere on the interval; `everywhere` when on all of it (for a
    /// point: undefined there).
    Undefined {
        /// Undefined on the whole interval.
        everywhere: bool,
    },
}

/// Why the roots have no result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RootsError<E> {
    /// The evaluation failed: a budget, or an error of the program.
    Eval(E),
    /// A root's digits cannot be fixed.
    CannotEstimate,
}

impl<E> From<E> for RootsError<E> {
    fn from(e: E) -> Self {
        RootsError::Eval(e)
    }
}

/// The sign of the difference at a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    Pos,
    Neg,
    Zero,
    Undefined,
    Undecided,
}

/// The working precisions, built once: the scan's and the refinement's.
struct Ladder {
    scan: Vec<Precision>,
    refine: Vec<Precision>,
}

impl Ladder {
    fn new<E: From<NumericError>>(n: u64, m: &mut Meter<'_>) -> Result<Ladder, E> {
        let refine_digits = super::working_precisions(n);
        let first = SCAN_PRECISION.min(n.saturating_add(10));
        let mut scan_digits = vec![first];
        scan_digits.extend(refine_digits.iter().copied().filter(|&d| d > first));
        let mut scan = Vec::new();
        for d in scan_digits {
            scan.push(Precision::new(d, m)?);
        }
        let mut refine = Vec::new();
        for d in refine_digits {
            refine.push(Precision::new(d, m)?);
        }
        Ok(Ladder { scan, refine })
    }
}

/// The sign of the difference at the point `x`, trying the precisions in order.
fn sign_at<E, F>(x: &Rat, precs: &[Precision], m: &mut Meter<'_>, f: &mut F) -> Result<Sign, E>
where
    F: FnMut(&Ball, &Precision, &mut Meter<'_>) -> Result<Diff, E>,
{
    let point = Ball::point(x.clone());
    for p in precs {
        match f(&point, p, m)? {
            Diff::Value(d) => match d.sign() {
                Some(Ordering::Greater) => return Ok(Sign::Pos),
                Some(Ordering::Less) => return Ok(Sign::Neg),
                Some(Ordering::Equal) => return Ok(Sign::Zero),
                None => {}
            },
            Diff::Undefined { everywhere: true } => return Ok(Sign::Undefined),
            Diff::Undefined { everywhere: false } => {}
        }
    }
    Ok(Sign::Undecided)
}

/// `x · 10^n` truncated towards zero, charged.
fn trunc_scaled<E: From<NumericError>>(x: &Rat, scale: &Int, m: &mut Meter<'_>) -> Result<Int, E> {
    let top = x.numer() * scale;
    let q = top
        .div_rem_trunc(x.denom())
        .map(|(q, _)| q)
        .unwrap_or_default();
    m.charge_limbs(top.limbs().max(x.denom().limbs()))?;
    Ok(q)
}

/// The roots of `f` (the difference of the two sides) in `[a, b]`, each as an enclosure
/// `(lower, upper)` whose bounds truncate to the same `n`-digit value, in rising order.
pub fn find_roots<E, F>(
    a: &Rat,
    b: &Rat,
    n: u64,
    m: &mut Meter<'_>,
    mut f: F,
) -> Result<Vec<(Rat, Rat)>, RootsError<E>>
where
    E: From<NumericError> + From<BudgetError>,
    F: FnMut(&Ball, &Precision, &mut Meter<'_>) -> Result<Diff, E>,
{
    if a > b {
        return Ok(Vec::new());
    }
    let ladder = Ladder::new::<E>(n, m)?;
    let parts = if a == b { 0 } else { GRID };
    let step = if parts == 0 {
        Rat::zero()
    } else {
        let width = ball::sub(m, b, a).map_err(E::from)?;
        ball::div(m, &width, &Rat::from_u64(parts)).map_err(E::from)?
    };
    let mut roots = Vec::new();
    // The last point with a decided sign other than zero since the last exact zero or
    // undefined point.
    let mut last: Option<(Rat, Sign)> = None;
    // The previous scan point, when the difference was exactly zero there.
    let mut zero_before: Option<Rat> = None;
    for i in 0..=parts {
        m.round_step().map_err(E::from)?;
        let x = if i == parts {
            b.clone()
        } else {
            let offset = ball::mul(m, &step, &Rat::from_u64(i)).map_err(E::from)?;
            ball::add(m, a, &offset).map_err(E::from)?
        };
        let s = sign_at(&x, &ladder.scan, m, &mut f)?;
        if s == Sign::Zero
            && let Some(before) = &zero_before
        {
            // Two neighbouring scan points and the point halfway between them all exact
            // zeros: the sides agree along that stretch (an identity there), and no list of
            // roots can be given.
            let mid = ball::add(m, before, &x).map_err(E::from)?;
            let mid = ball::div(m, &mid, &Rat::from_i64(2)).map_err(E::from)?;
            if sign_at(&mid, &ladder.scan, m, &mut f)? == Sign::Zero {
                return Err(RootsError::CannotEstimate);
            }
        }
        zero_before = (s == Sign::Zero).then(|| x.clone());
        match s {
            Sign::Zero => {
                roots.push((x.clone(), x));
                last = None;
            }
            Sign::Undefined => last = None,
            Sign::Undecided => {}
            Sign::Pos | Sign::Neg => {
                if let Some((l, sl)) = &last
                    && *sl != s
                    && let Some(root) = refine(l, *sl, &x, n, &ladder.refine, m, &mut f)?
                {
                    roots.push(root);
                }
                last = Some((x, s));
            }
        }
    }
    Ok(roots)
}

/// The rounds a refinement may take before its digits count as unfixable: far more than
/// halving the bracket to `10^-n` needs.
fn round_bound(l: &Rat, r: &Rat, n: u64) -> u64 {
    let whole_digits = (r - l).ceil().magnitude().to_decimal().len();
    let whole_digits = u64::try_from(whole_digits).unwrap_or(u64::MAX);
    n.saturating_add(40)
        .saturating_add(whole_digits)
        .saturating_mul(8)
        .saturating_add(64)
}

/// Refines the bracket `[l, r]`, the difference having the sign `sl` at `l` and the other
/// sign at `r`. `None` when the sign change is not a root (a side is undefined inside).
fn refine<E, F>(
    l: &Rat,
    sl: Sign,
    r: &Rat,
    n: u64,
    precs: &[Precision],
    m: &mut Meter<'_>,
    f: &mut F,
) -> Result<Option<(Rat, Rat)>, RootsError<E>>
where
    E: From<NumericError> + From<BudgetError>,
    F: FnMut(&Ball, &Precision, &mut Meter<'_>) -> Result<Diff, E>,
{
    let scale = Int::from_i64(10).pow(n);
    m.charge_limbs(scale.limbs()).map_err(E::from)?;
    let bound = round_bound(l, r, n);
    let mut l = l.clone();
    let mut r = r.clone();
    let two = Rat::from_i64(2);
    let scale_rat = Rat::from_int(scale.clone());
    let mut rounds = 0u64;
    loop {
        m.round_step().map_err(E::from)?;
        if trunc_scaled::<E>(&l, &scale, m)? == trunc_scaled::<E>(&r, &scale, m)? {
            break;
        }
        rounds = rounds.saturating_add(1);
        if rounds > bound {
            return Err(RootsError::CannotEstimate);
        }
        let sum = ball::add(m, &l, &r).map_err(E::from)?;
        let mid = ball::div(m, &sum, &two).map_err(E::from)?;
        let scaled_mid = ball::mul(m, &mid, &scale_rat).map_err(E::from)?;
        let nearest = Rat::new(scaled_mid.round(), scale.clone()).unwrap_or_else(|_| mid.clone());
        let s = if l < nearest && nearest < r {
            nearest
        } else {
            mid
        };
        let mut sign = sign_at(&s, precs, m, f)?;
        let mut at = s.clone();
        if sign == Sign::Undecided {
            // Give way to the middle of either half.
            let ls = ball::add(m, &l, &s).map_err(E::from)?;
            let left = ball::div(m, &ls, &two).map_err(E::from)?;
            let sr = ball::add(m, &s, &r).map_err(E::from)?;
            let right = ball::div(m, &sr, &two).map_err(E::from)?;
            for candidate in [left, right] {
                let cs = sign_at(&candidate, precs, m, f)?;
                if cs != Sign::Undecided {
                    sign = cs;
                    at = candidate;
                    break;
                }
            }
        }
        match sign {
            Sign::Zero => return Ok(Some((at.clone(), at))),
            Sign::Undefined => return Ok(None),
            Sign::Undecided => return Err(RootsError::CannotEstimate),
            Sign::Pos | Sign::Neg => {
                if sign == sl {
                    l = at;
                } else {
                    r = at;
                }
            }
        }
    }
    // Both sides must have defined bounds over the whole final interval.
    let Some(interval) = Ball::new(l.clone(), r.clone()) else {
        return Ok(None);
    };
    for p in precs {
        match f(&interval, p, m)? {
            Diff::Value(_) => return Ok(Some((l, r))),
            Diff::Undefined { everywhere: true } => return Ok(None),
            Diff::Undefined { everywhere: false } => {}
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    //! The scan and refinement on functions given directly as ball closures.

    use super::*;
    use verilang_core::budget::{Budget, Limits};
    use verilang_core::testkit::property;

    fn frac(a: i64, b: i64) -> Rat {
        Rat::new(Int::from_i64(a), Int::from_i64(b)).unwrap()
    }

    fn budget(steps: u64) -> Budget {
        Budget::new(Limits {
            steps,
            ..Limits::DEFAULT
        })
    }

    /// The printed truncation of `x` to `n` digits, as core prints it.
    fn printed(x: &Rat, n: u64) -> String {
        let scale = Int::from_i64(10).pow(n);
        let q = (x.numer() * &scale).div_rem_trunc(x.denom()).unwrap().0;
        let mag = q.magnitude().to_decimal();
        let n = n as usize;
        let padded = if mag.len() <= n {
            format!("{}{mag}", "0".repeat(n - mag.len() + 1))
        } else {
            mag
        };
        let (int, dec) = padded.split_at(padded.len() - n);
        let sign = if q.is_negative() { "-" } else { "" };
        format!("{sign}{int}.{dec}")
    }

    type F = fn(&Ball, &Precision, &mut Meter<'_>) -> NumResult<Diff>;
    type NumResult<T> = Result<T, NumericError>;

    /// Runs the root finder on `f` and prints each root's enclosure as its truncation,
    /// checking that both ends agree.
    fn roots_of(f: F, a: Rat, b: Rat, n: u64) -> Result<Vec<String>, RootsError<NumericError>> {
        let mut bud = budget(50_000_000);
        let mut m = Meter::new(&mut bud);
        let found = find_roots::<NumericError, _>(&a, &b, n, &mut m, f)?;
        Ok(found
            .iter()
            .map(|(lo, hi)| {
                assert!(lo <= hi);
                let p = printed(lo, n);
                assert_eq!(p, printed(hi, n), "enclosure too wide: {lo} {hi}");
                p
            })
            .collect())
    }

    fn value(b: NumResult<Ball>) -> NumResult<Diff> {
        match b {
            Ok(b) => Ok(Diff::Value(b)),
            Err(NumericError::Undefined(u)) => Ok(Diff::Undefined {
                everywhere: u.everywhere,
            }),
            Err(e) => Err(e),
        }
    }

    fn c(x: Rat) -> Ball {
        Ball::point(x)
    }

    #[test]
    fn polynomial_with_irrational_roots() {
        // x^2 - 2
        let f: F = |x, p, m| value(x.pow(2, p, m)?.sub(&c(Rat::from_i64(2)), p, m));
        assert_eq!(
            roots_of(f, Rat::from_i64(-2), Rat::from_i64(2), 6).unwrap(),
            ["-1.414213", "1.414213"]
        );
        assert_eq!(
            roots_of(f, Rat::from_i64(0), Rat::from_i64(2), 30).unwrap(),
            ["1.414213562373095048801688724209"]
        );
    }

    #[test]
    fn polynomial_with_rational_roots_off_the_grid() {
        // (x - 1/2)(x + 3/4)(x - 2) on -1..3: -3/4 is not a scan point and is found
        // exactly by splitting at the multiples of 10^-6.
        let f: F = |x, p, m| {
            let a = x.sub(&c(frac(1, 2)), p, m)?;
            let b = x.add(&c(frac(3, 4)), p, m)?;
            let d = x.sub(&c(Rat::from_i64(2)), p, m)?;
            value(a.mul(&b, p, m)?.mul(&d, p, m))
        };
        assert_eq!(
            roots_of(f, Rat::from_i64(-1), Rat::from_i64(3), 6).unwrap(),
            ["-0.750000", "0.500000", "2.000000"]
        );
    }

    #[test]
    fn sine_on_several_ranges() {
        let f: F = |x, p, m| value(super::super::sin(x, p, m)?.sub(&c(frac(1, 2)), p, m));
        assert_eq!(
            roots_of(f, Rat::zero(), Rat::from_i64(6), 6).unwrap(),
            ["0.523598", "2.617993"]
        );
        assert_eq!(
            roots_of(f, Rat::from_i64(-7), Rat::zero(), 12).unwrap(),
            ["-5.759586531581", "-3.665191429188"]
        );
        assert_eq!(
            roots_of(f, Rat::from_i64(2), Rat::from_i64(3), 6).unwrap(),
            ["2.617993"]
        );
        assert_eq!(
            roots_of(f, Rat::zero(), Rat::from_i64(20), 8).unwrap(),
            [
                "0.52359877",
                "2.61799387",
                "6.80678408",
                "8.90117918",
                "13.08996938",
                "15.18436449",
                "19.37315469"
            ]
        );
    }

    #[test]
    fn exponential() {
        let f: F = |x, p, m| value(super::super::exp(x, p, m)?.sub(&c(Rat::from_i64(2)), p, m));
        assert_eq!(
            roots_of(f, Rat::from_i64(-1), Rat::one(), 25).unwrap(),
            ["0.6931471805599453094172321"]
        );
    }

    #[test]
    fn a_pole_is_not_a_root() {
        // 1 / x = 0 across zero, with zero a scan point.
        let f: F = |x, p, m| value(c(Rat::one()).div(x, p, m));
        assert!(
            roots_of(f, Rat::from_i64(-1), Rat::one(), 6)
                .unwrap()
                .is_empty()
        );
        // 1 / (x - 1/3) = 0: the pole is between scan points; the sign change is refined
        // down to it and then skipped.
        let g: F = |x, p, m| {
            let d = x.sub(&c(frac(1, 3)), p, m)?;
            value(c(Rat::one()).div(&d, p, m))
        };
        assert!(roots_of(g, Rat::zero(), Rat::one(), 6).unwrap().is_empty());
    }

    #[test]
    fn tangent_like_quotient() {
        // sin(x) / cos(x) = 1 on 0..4: roots pi/4 and 5pi/4, the pole pi/2 skipped.
        let f: F = |x, p, m| {
            let s = super::super::sin(x, p, m)?;
            let co = super::super::cos(x, p, m)?;
            match s.div(&co, p, m) {
                Ok(q) => value(q.sub(&c(Rat::one()), p, m)),
                Err(e) => value(Err(e)),
            }
        };
        assert_eq!(
            roots_of(f, Rat::zero(), Rat::from_i64(4), 6).unwrap(),
            ["0.785398", "3.926990"]
        );
    }

    #[test]
    fn double_root_found_only_at_a_scan_point() {
        let at_one: F = |x, p, m| value(x.sub(&c(Rat::one()), p, m)?.pow(2, p, m));
        assert_eq!(
            roots_of(at_one, Rat::zero(), Rat::from_i64(2), 6).unwrap(),
            ["1.000000"]
        );
        let at_third: F = |x, p, m| value(x.sub(&c(frac(1, 3)), p, m)?.pow(2, p, m));
        assert!(
            roots_of(at_third, Rat::zero(), Rat::one(), 6)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn roots_at_the_ends() {
        let f: F = |x, p, m| value(x.pow(2, p, m)?.sub(&c(Rat::from_i64(4)), p, m));
        assert_eq!(
            roots_of(f, Rat::zero(), Rat::from_i64(2), 6).unwrap(),
            ["2.000000"]
        );
        assert_eq!(
            roots_of(f, Rat::from_i64(-2), Rat::zero(), 6).unwrap(),
            ["-2.000000"]
        );
        // A one-point interval.
        assert_eq!(
            roots_of(f, Rat::from_i64(2), Rat::from_i64(2), 6).unwrap(),
            ["2.000000"]
        );
    }

    #[test]
    fn no_root_and_empty_interval() {
        let f: F = |x, p, m| value(x.pow(2, p, m)?.add(&c(Rat::one()), p, m));
        assert!(
            roots_of(f, Rat::from_i64(-5), Rat::from_i64(5), 6)
                .unwrap()
                .is_empty()
        );
        let g: F = |x, _, _| value(Ok(x.clone()));
        assert!(
            roots_of(g, Rat::from_i64(5), Rat::one(), 6)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn an_undecidable_root_is_cannot_estimate() {
        // The difference's bounds always hold zero near 1/3 (a stand-in for a root whose
        // value no precision can separate from a multiple of 10^-6): the sign is decided
        // away from 1/3, but every split point near it is undecided.
        let f: F = |x, p, m| {
            let d = x.sub(&c(frac(1, 3)), p, m)?;
            if d.max_abs() < frac(1, 1_000_000_000) {
                return Ok(Diff::Value(Ball::spanning(Rat::from_i64(-1), Rat::one())));
            }
            value(Ok(d))
        };
        assert_eq!(
            roots_of(f, Rat::zero(), Rat::one(), 12),
            Err(RootsError::CannotEstimate)
        );
    }

    #[test]
    fn every_loop_charges() {
        let f: F = |x, p, m| value(super::super::sin(x, p, m)?.sub(&c(frac(1, 2)), p, m));
        let mut bud = budget(1_000);
        let mut m = Meter::new(&mut bud);
        let r = find_roots::<NumericError, _>(&Rat::zero(), &Rat::from_i64(6), 6, &mut m, f);
        assert_eq!(
            r,
            Err(RootsError::Eval(NumericError::Budget(BudgetError::Steps)))
        );
    }

    /// Products of `x - r` over random distinct rational roots, at least three scan parts
    /// apart: every root is found, in order, with the digits of its exact truncation.
    #[test]
    fn random_rational_roots() {
        property("random rational roots", 0x5eed_0007, 40, |rng| {
            let lo = rng.range_i64(-20, 0);
            let hi = lo + rng.range_i64(1, 30);
            let (a, b) = (Rat::from_i64(lo), Rat::from_i64(hi));
            let width = &b - &a;
            let gap = &(&width * &frac(3, 1000)) + &Rat::zero();
            let mut roots: Vec<Rat> = Vec::new();
            for _ in 0..rng.range_i64(1, 4) {
                let den = rng.range_i64(1, 97);
                let num = rng.range_i64(lo * den + 1, hi * den - 1);
                let r = frac(num, den);
                if roots.iter().all(|s| (&r - s).abs() > gap) {
                    roots.push(r);
                }
            }
            roots.sort();
            let n = rng.range_i64(1, 12) as u64;
            let mut bud = budget(100_000_000);
            let mut m = Meter::new(&mut bud);
            let rs = roots.clone();
            let found = find_roots::<NumericError, _>(&a, &b, n, &mut m, |x, p, m| {
                let mut acc = Ball::point(Rat::one());
                for r in &rs {
                    let f = x.sub(&Ball::point(r.clone()), p, m)?;
                    acc = acc.mul(&f, p, m)?;
                }
                Ok(Diff::Value(acc))
            })
            .map_err(|e| format!("{e:?}"))?;
            let got: Vec<String> = found.iter().map(|(l, _)| printed(l, n)).collect();
            let want: Vec<String> = roots.iter().map(|r| printed(r, n)).collect();
            for (l, h) in &found {
                if printed(l, n) != printed(h, n) {
                    return Err(format!("too wide: {l} {h}"));
                }
            }
            if got == want {
                Ok(())
            } else {
                Err(format!(
                    "roots {roots:?} on {lo}..{hi} to {n}: got {got:?}, want {want:?}"
                ))
            }
        });
    }
}

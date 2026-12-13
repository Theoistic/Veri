//! Tests of the ball arithmetic, the elementary functions and the digits rule.

use super::*;
use std::cmp::Ordering;
use verilang_core::budget::{Budget, BudgetError, Limits};
use verilang_core::num::{Int, Rat};
use verilang_core::testkit::{Rng, property};

fn frac(a: i64, b: i64) -> Rat {
    Rat::new(Int::from_i64(a), Int::from_i64(b)).unwrap()
}

fn r(text: &str) -> Rat {
    Rat::parse_number_text(text, 1_000_000).unwrap()
}

fn pow10(p: u64) -> Rat {
    Rat::from_int(Int::from_i64(10).pow(p))
}

fn ulps(p: u64, k: i64) -> Rat {
    &Rat::from_i64(k) * &Rat::one().checked_div(&pow10(p)).unwrap()
}

fn budget() -> Budget {
    Budget::new(Limits {
        steps: 200_000_000,
        ..Limits::DEFAULT
    })
}

fn ball(lo: Rat, hi: Rat) -> Ball {
    Ball::new(lo, hi).unwrap()
}

fn point(x: Rat) -> Ball {
    Ball::point(x)
}

/// Runs `f` with a fresh meter and precision `p`.
fn at<T>(p: u64, f: impl FnOnce(&Precision, &mut Meter<'_>) -> T) -> T {
    let mut b = budget();
    let mut m = Meter::new(&mut b);
    let prec = Precision::new(p, &mut m).unwrap();
    f(&prec, &mut m)
}

/// A rational chosen to be hostile: zero, one, small fractions, decimals, values near a limb
/// boundary, large values.
fn rand_rat(rng: &mut Rng) -> Rat {
    let sign = if rng.chance(1, 2) { 1 } else { -1 };
    match rng.below(7) {
        0 => Rat::zero(),
        1 => Rat::from_i64(rng.range_i64(-2, 2)),
        2 => frac(rng.range_i64(-1000, 1000), rng.range_i64(1, 1000)),
        3 => Rat::from_i128(sign * i128::from(rng.spread_u64())),
        4 => {
            let digits = rng.below(14);
            &Rat::from_i64(rng.range_i64(-1_000_000_000, 1_000_000_000))
                * &Rat::one().checked_div(&pow10(digits)).unwrap()
        }
        5 => frac(rng.range_i64(-10, 10), rng.range_i64(1, 7)),
        _ => Rat::new(
            Int::from_i128(sign * i128::from(rng.spread_u64())),
            Int::from_u64(rng.spread_u64().max(1)),
        )
        .unwrap(),
    }
}

fn rand_ball(rng: &mut Rng) -> Ball {
    let a = rand_rat(rng);
    if rng.chance(1, 4) {
        return point(a);
    }
    let b = rand_rat(rng);
    Ball::spanning(a, b)
}

/// A point of the ball: an end, or lo + t·(hi - lo) for a random t in [0, 1].
fn inside(rng: &mut Rng, b: &Ball) -> Rat {
    match rng.below(4) {
        0 => b.lo().clone(),
        1 => b.hi().clone(),
        _ => {
            let t = frac(rng.range_i64(0, 1000), 1000);
            b.lo() + &(&t * &b.width())
        }
    }
}

// ---------------------------------------------------------------------------------------
// Ball arithmetic.

#[test]
fn arithmetic_contains_every_exact_result() {
    property(
        "ball arithmetic contains exact results",
        0x0b11,
        600,
        |rng| {
            let a = rand_ball(rng);
            let b = rand_ball(rng);
            let p = rng.below(13);
            let mut bud = budget();
            let mut m = Meter::new(&mut bud);
            let prec = Precision::new(p, &mut m).unwrap();
            let sum = a.add(&b, &prec, &mut m).unwrap();
            let diff = a.sub(&b, &prec, &mut m).unwrap();
            let prod = a.mul(&b, &prec, &mut m).unwrap();
            let quot = a.div(&b, &prec, &mut m);
            let n = rng.range_i64(-3, 7);
            let power = a.pow(n, &prec, &mut m);
            for _ in 0..6 {
                let x = inside(rng, &a);
                let y = inside(rng, &b);
                let check = |name: &str, ball: &Ball, v: &Rat| {
                    if ball.contains(v) {
                        Ok(())
                    } else {
                        Err(format!(
                            "{name}: {v} not in {ball:?} (a {a:?}, b {b:?}, p {p})"
                        ))
                    }
                };
                check("add", &sum, &(&x + &y))?;
                check("sub", &diff, &(&x - &y))?;
                check("mul", &prod, &(&x * &y))?;
                check("neg", &a.neg(), &x.neg())?;
                check("abs", &a.abs(), &x.abs())?;
                match &quot {
                    Ok(q) => check("div", q, &x.checked_div(&y).unwrap())?,
                    Err(NumericError::Undefined(u)) => {
                        if !b.contains_zero() || u.kind != UndefinedKind::DivisionByZero {
                            return Err(format!("div refused wrongly: {u:?}"));
                        }
                        if u.everywhere != b.sign().is_some_and(|s| s == Ordering::Equal) {
                            return Err(format!("div: everywhere wrong for {b:?}"));
                        }
                    }
                    Err(e) => return Err(format!("div: {e:?}")),
                }
                match &power {
                    Ok(pw) => {
                        let exact = x.pow(&Rat::from_i64(n), 1_000_000).unwrap();
                        check("pow", pw, &exact)?;
                    }
                    Err(NumericError::Undefined(_)) if n < 0 && a.contains_zero() => {}
                    Err(NumericError::Budget(BudgetError::Digits)) => {}
                    Err(e) => return Err(format!("pow {n}: {e:?}")),
                }
            }
            // Bounds are multiples of 10^-p after an operation.
            for bound in [sum.lo(), sum.hi(), prod.lo(), prod.hi()] {
                if !(bound * &pow10(p)).is_whole() {
                    return Err(format!("{bound} is not a multiple of 10^-{p}"));
                }
            }
            Ok(())
        },
    );
}

#[test]
fn arithmetic_is_tight_to_the_rounding() {
    property("ball arithmetic is tight", 0x7157, 300, |rng| {
        let a = rand_ball(rng);
        let b = rand_ball(rng);
        let p = rng.below(10);
        at(p, |prec, m| {
            // The exact hull of the bound products, widened by one unit each side.
            let prods = [
                a.lo() * b.lo(),
                a.lo() * b.hi(),
                a.hi() * b.lo(),
                a.hi() * b.hi(),
            ];
            let lo = prods.iter().min().unwrap();
            let hi = prods.iter().max().unwrap();
            let got = a.mul(&b, prec, m).unwrap();
            let u = ulps(p, 1);
            if got.lo() < &(lo - &u) || got.hi() > &(hi + &u) {
                return Err(format!("mul too wide: {got:?} for [{lo}, {hi}]"));
            }
            Ok(())
        })
    });
}

#[test]
fn even_powers_of_intervals_across_zero_start_at_zero() {
    at(6, |prec, m| {
        let b = ball(Rat::from_i64(-2), Rat::from_i64(3));
        let sq = b.pow(2, prec, m).unwrap();
        assert_eq!(sq, ball(Rat::zero(), Rat::from_i64(9)));
        let cube = b.pow(3, prec, m).unwrap();
        assert_eq!(cube, ball(Rat::from_i64(-8), Rat::from_i64(27)));
        let four = ball(Rat::from_i64(-3), Rat::from_i64(-2))
            .pow(4, prec, m)
            .unwrap();
        assert_eq!(four, ball(Rat::from_i64(16), Rat::from_i64(81)));
        // x * x would give [-6, 9]; the power is tight.
        assert_eq!(
            b.mul(&b, prec, m).unwrap(),
            ball(Rat::from_i64(-6), Rat::from_i64(9))
        );
        assert_eq!(b.pow(0, prec, m).unwrap(), point(Rat::one()));
        assert_eq!(
            b.pow(-1, prec, m),
            Err(NumericError::Undefined(Undefined {
                kind: UndefinedKind::DivisionByZero,
                everywhere: false
            }))
        );
        // Too many digits: refused before anything is computed.
        assert_eq!(
            point(Rat::from_i64(10)).pow(200_000, prec, m),
            Err(NumericError::Budget(BudgetError::Digits))
        );
        // A huge exponent of a base below 1 rounds towards zero, quickly.
        let tiny = point(frac(1, 2)).pow(i64::MAX, prec, m).unwrap();
        assert_eq!(tiny, ball(Rat::zero(), ulps(6, 1)));
    });
}

#[test]
fn division_by_an_interval_holding_zero_is_undefined() {
    at(6, |prec, m| {
        let one = point(Rat::one());
        let undefined = |everywhere| {
            Err(NumericError::Undefined(Undefined {
                kind: UndefinedKind::DivisionByZero,
                everywhere,
            }))
        };
        assert_eq!(one.div(&point(Rat::zero()), prec, m), undefined(true));
        assert_eq!(
            one.div(&ball(Rat::from_i64(-1), Rat::one()), prec, m),
            undefined(false)
        );
        assert_eq!(
            one.div(&ball(Rat::zero(), Rat::one()), prec, m),
            undefined(false)
        );
        assert_eq!(
            one.div(&ball(Rat::from_i64(-1), Rat::zero()), prec, m),
            undefined(false)
        );
        let third = one.div(&point(Rat::from_i64(3)), prec, m).unwrap();
        assert_eq!(third, ball(r("0.333333"), r("0.333334")));
        let neg = one
            .div(&ball(Rat::from_i64(-4), Rat::from_i64(-2)), prec, m)
            .unwrap();
        assert_eq!(neg, ball(r("-0.5"), r("-0.25")));
    });
}

#[test]
fn comparison_helpers() {
    let a = ball(Rat::zero(), Rat::one());
    let b = ball(Rat::from_i64(2), Rat::from_i64(3));
    let c = ball(Rat::one(), Rat::from_i64(2));
    assert!(a.definitely_lt(&b) && b.definitely_gt(&a));
    assert!(!a.definitely_lt(&c) && a.overlaps(&c) && c.overlaps(&b));
    assert!(!a.overlaps(&b));
    assert_eq!(a.sign(), None);
    assert_eq!(b.sign(), Some(Ordering::Greater));
    assert_eq!(b.neg().sign(), Some(Ordering::Less));
    assert_eq!(point(Rat::zero()).sign(), Some(Ordering::Equal));
    assert!(a.contains_zero() && !b.contains_zero() && b.neg().abs() == b);
    assert!(ball(Rat::from_i64(-1), Rat::from_i64(4)).contains_ball(&a));
    assert_eq!(
        ball(Rat::from_i64(-5), Rat::from_i64(4)).abs(),
        ball(Rat::zero(), Rat::from_i64(5))
    );
    assert_eq!(a.hull(&b), ball(Rat::zero(), Rat::from_i64(3)));
    assert_eq!(b.width(), Rat::one());
    assert!(Ball::new(Rat::one(), Rat::zero()).is_none());
}

// ---------------------------------------------------------------------------------------
// Elementary functions.

fn apply(f: Function, x: &Ball, p: u64) -> NumResult<Ball> {
    at(p, |prec, m| f.apply(x, prec, m))
}

#[test]
fn exact_cases_give_points() {
    for p in [0u64, 6, 30] {
        assert_eq!(
            apply(Function::Exp, &point(Rat::zero()), p),
            Ok(point(Rat::one()))
        );
        assert_eq!(
            apply(Function::Log, &point(Rat::one()), p),
            Ok(point(Rat::zero()))
        );
        assert_eq!(
            apply(Function::Sin, &point(Rat::zero()), p),
            Ok(point(Rat::zero()))
        );
        assert_eq!(
            apply(Function::Cos, &point(Rat::zero()), p),
            Ok(point(Rat::one()))
        );
        assert_eq!(
            apply(Function::Sqrt, &point(Rat::from_i64(4)), p),
            Ok(point(Rat::from_i64(2)))
        );
        assert_eq!(
            apply(Function::Sqrt, &point(frac(9, 4)), p),
            Ok(point(frac(3, 2)))
        );
        assert_eq!(
            apply(Function::Sqrt, &point(Rat::zero()), p),
            Ok(point(Rat::zero()))
        );
    }
    assert_eq!(Function::Exp.exact(&Rat::zero()), Some(Rat::one()));
    assert_eq!(Function::Log.exact(&Rat::one()), Some(Rat::zero()));
    assert_eq!(Function::Sin.exact(&Rat::zero()), Some(Rat::zero()));
    assert_eq!(Function::Cos.exact(&Rat::zero()), Some(Rat::one()));
    assert_eq!(Function::Sqrt.exact(&frac(9, 4)), Some(frac(3, 2)));
    assert_eq!(Function::Sqrt.exact(&Rat::from_i64(2)), None);
    assert_eq!(Function::Sqrt.exact(&Rat::from_i64(-4)), None);
    assert_eq!(Function::Exp.exact(&Rat::one()), None);
    for f in Function::ALL {
        assert_eq!(Function::from_name(f.name()), Some(f));
    }
    assert_eq!(Function::from_name("tan"), None);
}

#[test]
fn outside_the_domain_is_undefined() {
    let und = |kind, everywhere| Err(NumericError::Undefined(Undefined { kind, everywhere }));
    let sq = UndefinedKind::SqrtOfNegative;
    let lg = UndefinedKind::LogOfNonPositive;
    assert_eq!(
        apply(Function::Sqrt, &point(Rat::from_i64(-1)), 6),
        und(sq, true)
    );
    assert_eq!(
        apply(Function::Sqrt, &point(frac(-1, 1000)), 6),
        und(sq, true)
    );
    assert_eq!(
        apply(Function::Sqrt, &ball(Rat::from_i64(-2), frac(-1, 2)), 6),
        und(sq, true)
    );
    assert_eq!(
        apply(Function::Sqrt, &ball(Rat::from_i64(-1), Rat::one()), 6),
        und(sq, false)
    );
    assert_eq!(
        apply(Function::Sqrt, &ball(frac(-1, 10), Rat::zero()), 6),
        und(sq, false)
    );
    assert_eq!(apply(Function::Log, &point(Rat::zero()), 6), und(lg, true));
    assert_eq!(
        apply(Function::Log, &point(Rat::from_i64(-3)), 6),
        und(lg, true)
    );
    assert_eq!(
        apply(Function::Log, &ball(Rat::from_i64(-3), Rat::zero()), 6),
        und(lg, true)
    );
    assert_eq!(
        apply(Function::Log, &ball(Rat::zero(), Rat::one()), 6),
        und(lg, false)
    );
    assert_eq!(
        apply(Function::Log, &ball(Rat::from_i64(-1), Rat::from_i64(2)), 6),
        und(lg, false)
    );
    // At the edge of the domain the lower bound is exact.
    let s = apply(Function::Sqrt, &ball(Rat::zero(), Rat::from_i64(2)), 6).unwrap();
    assert_eq!(s.lo(), &Rat::zero());
    assert!(s.contains(&r("1.414214")) && s.hi() <= &r("1.414214"));
}

/// Bounds on f(x) at a high precision, for comparison.
fn fine(f: Function, x: &Rat) -> Ball {
    apply(f, &point(x.clone()), 40).unwrap()
}

fn domain_ball(f: Function, rng: &mut Rng) -> Ball {
    let spread = |rng: &mut Rng| frac(rng.range_i64(-30_000, 30_000), rng.range_i64(1, 3000));
    let b = Ball::spanning(spread(rng), spread(rng));
    match f {
        Function::Sqrt => b.abs(),
        Function::Log => {
            let a = b.abs();
            Ball::spanning(a.lo() + &frac(1, 1000), a.hi() + &frac(1, 1000))
        }
        Function::Exp => Ball::spanning(
            b.lo().checked_div(&Rat::from_i64(10)).unwrap(),
            b.hi().checked_div(&Rat::from_i64(10)).unwrap(),
        ),
        _ => {
            if rng.chance(1, 2) {
                // Narrow, so that the endpoint and extreme logic matters.
                let w = frac(rng.range_i64(0, 3000), 1000);
                Ball::spanning(b.lo().clone(), b.lo() + &w)
            } else {
                b
            }
        }
    }
}

#[test]
fn images_of_intervals_contain_the_value_at_every_inside_point() {
    property(
        "elementary images contain inside values",
        0xe1e7,
        120,
        |rng| {
            let f = *rng.pick(&Function::ALL);
            let x = domain_ball(f, rng);
            let p = rng.below(25);
            let image = apply(f, &x, p).map_err(|e| format!("{}({x:?}): {e:?}", f.name()))?;
            for _ in 0..4 {
                let v = inside(rng, &x);
                let fv = fine(f, &v);
                if !image.overlaps(&fv) {
                    return Err(format!(
                        "{}({v}) = {fv:?} outside {image:?} for {x:?}",
                        f.name()
                    ));
                }
            }
            Ok(())
        },
    );
}

#[test]
fn sin_and_cos_reach_their_extremes_inside_an_interval() {
    let one = Rat::one();
    let minus_one = Rat::from_i64(-1);
    let s = apply(Function::Sin, &ball(r("1.5"), r("1.6")), 20).unwrap();
    assert_eq!(s.hi(), &one);
    assert!(s.lo() > &r("0.99"));
    let s = apply(Function::Sin, &ball(r("4.7"), r("4.75")), 20).unwrap();
    assert_eq!(s.lo(), &minus_one);
    let c = apply(Function::Cos, &ball(r("-0.1"), r("0.1")), 20).unwrap();
    assert_eq!(c.hi(), &one);
    assert!(c.lo() > &r("0.99"));
    let c = apply(Function::Cos, &ball(r("3.1"), r("3.2")), 20).unwrap();
    assert_eq!(c.lo(), &minus_one);
    // No extreme inside: the image is the hull of the endpoint values.
    let s = apply(Function::Sin, &ball(r("0.1"), r("1.5")), 20).unwrap();
    assert!(s.hi() < &one && s.lo() > &r("0.0998"));
    // Wider than a period.
    let s = apply(Function::Sin, &ball(r("-5"), r("3")), 20).unwrap();
    assert_eq!(s, ball(minus_one.clone(), one.clone()));
    // A narrow interval far out: sin near 10^30 (about -0.0901).
    let big = r("1e30");
    let s = apply(Function::Sin, &ball(big.clone(), &big + &r("1e-10")), 20).unwrap();
    // sin(10^30) = -0.0901169019121380580...; the interval holds it and is about
    // |cos(10^30)|·10^-10 wide.
    assert!(s.contains(&r("-0.0901169019121380581")), "{s:?}");
    assert!(s.width() < r("1e-9") && s.width() > r("9e-11"), "{s:?}");
}

#[test]
fn identities_hold_on_the_bounds() {
    property("exp(log x), sin^2 + cos^2, sqrt(x)^2", 0x1de7, 150, |rng| {
        let x = frac(rng.range_i64(1, 2_000_000), rng.range_i64(1, 20_000));
        let y = frac(rng.range_i64(-200_000, 200_000), rng.range_i64(1, 2_000));
        let p = rng.range_i64(0, 40) as u64;
        at(p, |prec, m| {
            let l = log(&point(x.clone()), prec, m).unwrap();
            let el = exp(&l, prec, m).unwrap();
            if !el.contains(&x) {
                return Err(format!("exp(log({x})) = {el:?}"));
            }
            let s = sin(&point(y.clone()), prec, m).unwrap();
            let c = cos(&point(y.clone()), prec, m).unwrap();
            let one = s
                .pow(2, prec, m)
                .unwrap()
                .add(&c.pow(2, prec, m).unwrap(), prec, m)
                .unwrap();
            if !one.contains(&Rat::one()) {
                return Err(format!("sin^2 + cos^2 of {y} = {one:?}"));
            }
            let q = sqrt(&point(x.clone()), prec, m).unwrap();
            let sq = q.pow(2, prec, m).unwrap();
            if !sq.contains(&x) {
                return Err(format!("sqrt({x})^2 = {sq:?}"));
            }
            Ok(())
        })
    });
}

#[test]
fn monotone_functions_keep_order() {
    property("monotone functions keep order", 0x0de4, 150, |rng| {
        let f = *rng.pick(&[Function::Sqrt, Function::Exp, Function::Log]);
        let a = frac(rng.range_i64(1, 100_000), rng.range_i64(1, 1000));
        let b = &a + &frac(rng.range_i64(0, 100), rng.range_i64(1, 100_000));
        let p = rng.below(30);
        let fa = apply(f, &point(a.clone()), p).unwrap();
        let fb = apply(f, &point(b.clone()), p).unwrap();
        if fa.definitely_gt(&fb) || fa.lo() > fb.lo() || fa.hi() > fb.hi() {
            return Err(format!("{}: {a} -> {fa:?}, {b} -> {fb:?}", f.name()));
        }
        Ok(())
    });
}

#[test]
fn large_arguments_work_or_fail_with_a_budget_error() {
    // exp of a huge argument: refused before anything large is built.
    assert_eq!(
        apply(Function::Exp, &point(r("1e6")), 6),
        Err(NumericError::Budget(BudgetError::Digits))
    );
    // exp of a hugely negative argument is below every printed digit.
    assert_eq!(
        apply(Function::Exp, &point(r("-1e40")), 6),
        Ok(ball(Rat::zero(), ulps(6, 1)))
    );
    // log of tiny and huge values.
    let l = apply(Function::Log, &point(r("1e-3000")), 6).unwrap();
    // 3000·log(10) = 6907.75527898213705...
    assert!(l.contains(&r("-6907.755278982137")));
    assert!(l.width() <= ulps(6, 3));
    // sin of a number with 2000 digits: pi to about 2050 digits, within the default budget.
    let mut b = Budget::new(Limits::DEFAULT);
    let mut m = Meter::new(&mut b);
    let prec = Precision::new(6, &mut m).unwrap();
    let s = sin(&point(r("1e2000")), &prec, &mut m).unwrap();
    assert!(s.width() <= ulps(6, 3));
    // A small budget stops every function with a step error, never a wrong answer.
    let prec = {
        let mut b = budget();
        let mut m = Meter::new(&mut b);
        Precision::new(60, &mut m).unwrap()
    };
    for f in Function::ALL {
        let mut b = Budget::new(Limits {
            steps: if f == Function::Sqrt { 0 } else { 40 },
            ..Limits::DEFAULT
        });
        let mut m = Meter::new(&mut b);
        let got = f.apply(&point(frac(7, 3)), &prec, &mut m);
        assert_eq!(
            got,
            Err(NumericError::Budget(BudgetError::Steps)),
            "{}",
            f.name()
        );
    }
    // Precision beyond the cap is refused.
    let mut b = budget();
    let mut m = Meter::new(&mut b);
    assert!(Precision::new(MAX_PRECISION + 1, &mut m).is_err());
}

#[test]
fn the_step_count_is_deterministic() {
    let run = || {
        let mut b = budget();
        let mut m = Meter::new(&mut b);
        let prec = Precision::new(50, &mut m).unwrap();
        for f in Function::ALL {
            f.apply(&point(frac(17, 5)), &prec, &mut m).unwrap();
        }
        b.steps_used()
    };
    let first = run();
    assert!(first > 0);
    assert_eq!(first, run());
}

#[test]
fn cached_constants_give_the_same_bounds() {
    let mut b = budget();
    let mut m = Meter::new(&mut b);
    let p60 = Precision::new(60, &mut m).unwrap();
    let p20 = Precision::new(20, &mut m).unwrap();
    let x = point(r("123.456"));
    let fresh20 = sin(&x, &p20, &mut m).unwrap();
    let _ = sin(&x, &p60, &mut m).unwrap();
    let cached20 = sin(&x, &p20, &mut m).unwrap();
    // The cache holds pi at a higher precision now; the result still holds the value and is
    // as tight.
    assert!(cached20.overlaps(&fresh20));
    assert!(cached20.width() <= ulps(20, 3));
}

// ---------------------------------------------------------------------------------------
// The digits rule.

fn agree_text(lo: &str, hi: &str, n: u64) -> Option<String> {
    let mut b = budget();
    agree(&r(lo), &r(hi), n, &mut b)
        .unwrap()
        .map(|e| e.printed())
}

fn exact_text(x: &Rat, n: u64) -> String {
    let mut b = budget();
    exact_estimate(x, n, &mut b).unwrap().printed()
}

#[test]
fn digits_are_truncated_never_rounded() {
    assert_eq!(
        agree_text("0.9999999", "0.99999999", 6).as_deref(),
        Some("0.999999")
    );
    assert_eq!(exact_text(&r("0.9999999999"), 6), "0.999999");
    assert_eq!(exact_text(&frac(2, 3), 6), "0.666666");
    assert_eq!(exact_text(&frac(-2, 3), 6), "-0.666666");
    assert_eq!(exact_text(&r("1.5"), 6), "1.500000");
    assert_eq!(exact_text(&Rat::from_i64(-12), 3), "-12.000");
    assert_eq!(exact_text(&r("123.456789"), 1), "123.4");
    // Bounds straddling a digit boundary do not agree.
    assert_eq!(agree_text("1.4142129", "1.4142131", 6), None);
    assert_eq!(agree_text("0.9999999", "1.0000001", 6), None);
    assert_eq!(agree_text("-1.0000001", "-0.9999999", 6), None);
    // Both bounds truncating to zero agree whatever their signs, and print without a sign.
    assert_eq!(
        agree_text("-0.0000009", "0.0000004", 6).as_deref(),
        Some("0.000000")
    );
    assert_eq!(
        agree_text("-0.0000009", "-0.0000001", 6).as_deref(),
        Some("0.000000")
    );
    assert_eq!(exact_text(&r("-0.0000001"), 6), "0.000000");
    assert_eq!(exact_text(&Rat::zero(), 6), "0.000000");
    // Negative values.
    assert_eq!(
        agree_text("-0.52359878", "-0.52359877", 6).as_deref(),
        Some("-0.523598")
    );
    assert_eq!(
        agree_text("-0.5235987", "-0.5235980", 6).as_deref(),
        Some("-0.523598")
    );
}

/// The slow reference: long division, one digit at a time, each digit found by counting
/// subtractions.
fn slow_truncate(x: &Rat, n: u64) -> String {
    let negative = x.is_negative();
    let num = x.numer().abs();
    let den = x.denom().clone();
    let mut whole = Int::zero();
    let mut rem = num;
    // The whole part by repeated subtraction of den·10^k.
    let mut k = 0u32;
    while &den * &Int::from_i64(10).pow(u64::from(k) + 1) <= rem {
        k += 1;
    }
    loop {
        let unit = &den * &Int::from_i64(10).pow(u64::from(k));
        let place = Int::from_i64(10).pow(u64::from(k));
        while rem >= unit {
            rem = &rem - &unit;
            whole = &whole + &place;
        }
        if k == 0 {
            break;
        }
        k -= 1;
    }
    let mut frac_digits = String::new();
    for _ in 0..n {
        rem = &rem * &Int::from_i64(10);
        let mut d = 0u8;
        while rem >= den {
            rem = &rem - &den;
            d += 1;
        }
        frac_digits.push(char::from(b'0' + d));
    }
    let zero = whole.is_zero() && frac_digits.bytes().all(|b| b == b'0');
    let mut out = String::new();
    if negative && !zero {
        out.push('-');
    }
    out.push_str(&whole.to_string());
    if n > 0 {
        out.push('.');
        out.push_str(&frac_digits);
    }
    out
}

#[test]
fn printing_matches_long_division_for_n_from_1_to_1000() {
    property("estimate printing = long division", 0xd161, 300, |rng| {
        let x = rand_rat(rng);
        let n = match rng.below(4) {
            0 => rng.range_i64(1, 10) as u64,
            1 => rng.range_i64(990, 1000) as u64,
            _ => rng.range_i64(1, 1000) as u64,
        };
        let got = exact_text(&x, n);
        let want = slow_truncate(&x, n);
        if got != want {
            return Err(format!("{x} at {n}: {got} != {want}"));
        }
        // Two bounds agree exactly when their slow truncations are equal, and on that text.
        let mut b = budget();
        let e = exact_estimate(&x, n, &mut b).unwrap();
        let v = e.value();
        let gap = frac(1, *rng.pick(&[1_000_000, 1_000, 1, 1_000_000_000_000_000]));
        let other = if rng.chance(1, 2) {
            &x - &gap
        } else {
            &x + &gap
        };
        let (lo, hi) = if other < x {
            (other, x.clone())
        } else {
            (x.clone(), other)
        };
        let agreed = agree(&lo, &hi, n, &mut b).unwrap().map(|a| a.printed());
        let (slo, shi) = (slow_truncate(&lo, n), slow_truncate(&hi, n));
        let want = (slo == shi).then_some(slo);
        if agreed != want {
            return Err(format!("agree [{lo}, {hi}] at {n}: {agreed:?} != {want:?}"));
        }
        // The truncated value never lies further from zero than x.
        if v.abs() > x.abs() {
            return Err(format!("truncation of {x} moved away from zero: {v}"));
        }
        Ok(())
    });
    assert_eq!(slow_truncate(&frac(-1, 3), 3), "-0.333");
}

#[test]
fn json_bounds_follow_output_md() {
    let mut b = budget();
    let e = exact_estimate(&r("1.4142135"), 6, &mut b).unwrap();
    assert_eq!(e.json_bounds(), (r("1.414213"), r("1.414214")));
    let e = exact_estimate(&r("-0.5235987"), 6, &mut b).unwrap();
    assert_eq!(e.json_bounds(), (r("-0.523599"), r("-0.523598")));
    let e = exact_estimate(&r("-0.0000003"), 6, &mut b).unwrap();
    assert_eq!(e.json_bounds(), (r("-0.000001"), r("0.000001")));
    assert_eq!(e.digits(), 6);
    assert!(e.scaled().is_zero());
}

#[test]
fn working_precisions_are_n_plus_10_20_40() {
    assert_eq!(working_precisions(6), [16, 26, 46]);
    assert_eq!(working_precisions(1000), [1010, 1020, 1040]);
}

// ---------------------------------------------------------------------------------------
// The examples of the documents.

fn estimate_fn(f: Function, x: Rat, n: u64) -> Result<String, EstimateError> {
    if let Some(v) = f.exact(&x) {
        let mut b = budget();
        return Ok(exact_estimate(&v, n, &mut b).unwrap().printed());
    }
    let mut b = budget();
    let mut m = Meter::new(&mut b);
    estimate_value(n, &mut m, |prec, m| f.apply(&point(x.clone()), prec, m)).map(|e| e.printed())
}

#[test]
fn estimate_examples_of_the_documents() {
    // answer estimate sqrt(2) prints ≈ 1.414213.
    assert_eq!(
        estimate_fn(Function::Sqrt, Rat::from_i64(2), 6).unwrap(),
        "1.414213"
    );
    // estimate sqrt(2) to 10 digits.
    assert_eq!(
        estimate_fn(Function::Sqrt, Rat::from_i64(2), 10).unwrap(),
        "1.4142135623"
    );
    // estimate sqrt(9 / 4) prints ≈ 1.500000, by the exact path.
    assert_eq!(
        estimate_fn(Function::Sqrt, frac(9, 4), 6).unwrap(),
        "1.500000"
    );
    assert_eq!(
        estimate_fn(Function::Exp, Rat::zero(), 6).unwrap(),
        "1.000000"
    );
    assert_eq!(estimate_fn(Function::Cos, Rat::zero(), 3).unwrap(), "1.000");
    assert_eq!(
        estimate_fn(Function::Exp, Rat::one(), 6).unwrap(),
        "2.718281"
    );
    assert_eq!(
        estimate_fn(Function::Log, Rat::from_i64(2), 6).unwrap(),
        "0.693147"
    );
    assert_eq!(
        estimate_fn(Function::Sin, Rat::one(), 6).unwrap(),
        "0.841470"
    );
    assert_eq!(
        estimate_fn(Function::Cos, Rat::from_i64(2), 6).unwrap(),
        "-0.416146"
    );
    // exp(-1000) truncates to zero and prints without a sign.
    assert_eq!(
        estimate_fn(Function::Exp, Rat::from_i64(-1000), 6).unwrap(),
        "0.000000"
    );
    // log(1e-300) = -690.775527898...
    assert_eq!(
        estimate_fn(Function::Log, r("1e-300"), 6).unwrap(),
        "-690.775527"
    );
}

#[test]
fn sqrt_2_to_1000_digits_squares_around_2() {
    let mut b = Budget::new(Limits::DEFAULT);
    let mut m = Meter::new(&mut b);
    let e = estimate_value(1000, &mut m, |prec, m| {
        sqrt(&point(Rat::from_i64(2)), prec, m)
    })
    .unwrap();
    let v = e.value();
    let next = &v + &Rat::one().checked_div(&pow10(1000)).unwrap();
    assert!(&v * &v <= Rat::from_i64(2) && Rat::from_i64(2) < &next * &next);
    assert_eq!(e.printed().len(), 1002);
}

/// A root of `f` in `[a, b]`, where `f(a)` and `f(b)` have definite opposite signs, narrowed
/// by bisection while the sign at the midpoint is definite. By the intermediate value
/// theorem the returned interval holds a root.
fn bisect(f: &dyn Fn(&Rat, &Precision, &mut Meter<'_>) -> Ball, a: Rat, b: Rat, p: u64) -> Ball {
    let mut bud = budget();
    let mut m = Meter::new(&mut bud);
    let prec = Precision::new(p, &mut m).unwrap();
    let sign = |x: &Rat, m: &mut Meter<'_>| f(x, &prec, m).sign();
    let (mut a, mut b) = (a, b);
    let sa = sign(&a, &mut m).unwrap();
    let sb = sign(&b, &mut m).unwrap();
    assert_ne!(sa, sb);
    let target = Rat::one().checked_div(&pow10(p - 4)).unwrap();
    while b.clone() - a.clone() > target {
        let c = (&a + &b).checked_div(&Rat::from_i64(2)).unwrap();
        match sign(&c, &mut m) {
            Some(s) if s == sa => a = c,
            Some(s) if s == sb => b = c,
            _ => break,
        }
    }
    Ball::spanning(a, b)
}

#[test]
fn root_examples_of_the_documents_reproduce_digit_for_digit() {
    // answer estimate x^5 - x - 1 = 0 for x in -10..10 prints x ≈ 1.167303.
    let quintic = |x: &Rat, prec: &Precision, m: &mut Meter<'_>| {
        let xb = point(x.clone());
        xb.pow(5, prec, m)
            .unwrap()
            .sub(&xb, prec, m)
            .unwrap()
            .sub(&point(Rat::one()), prec, m)
            .unwrap()
    };
    let root = bisect(&quintic, Rat::one(), Rat::from_i64(2), 20);
    let mut b = budget();
    assert_eq!(
        agree_ball(&root, 6, &mut b).unwrap().unwrap().printed(),
        "1.167303"
    );
    // answer estimate sin(x) = 1 / 2 for x in 0..6 prints x ≈ 0.523598 or x ≈ 2.617993.
    let sin_eq = |x: &Rat, prec: &Precision, m: &mut Meter<'_>| {
        sin(&point(x.clone()), prec, m)
            .unwrap()
            .sub(&point(frac(1, 2)), prec, m)
            .unwrap()
    };
    let r1 = bisect(&sin_eq, Rat::zero(), Rat::one(), 20);
    let r2 = bisect(&sin_eq, Rat::from_i64(2), Rat::from_i64(3), 20);
    assert_eq!(
        agree_ball(&r1, 6, &mut b).unwrap().unwrap().printed(),
        "0.523598"
    );
    assert_eq!(
        agree_ball(&r2, 6, &mut b).unwrap().unwrap().printed(),
        "2.617993"
    );
    // -0.5235987… prints -0.523598.
    assert_eq!(
        agree_ball(&r1.neg(), 6, &mut b).unwrap().unwrap().printed(),
        "-0.523598"
    );
}

#[test]
fn estimate_driver_outcomes() {
    // sin(1)^2 + cos(1)^2 is exactly 1, but its bounds always straddle 1: cannot_estimate.
    let mut b = budget();
    let mut m = Meter::new(&mut b);
    let got = estimate_value(6, &mut m, |prec, m| {
        let x = point(Rat::one());
        let s = sin(&x, prec, m)?.pow(2, prec, m)?;
        let c = cos(&x, prec, m)?.pow(2, prec, m)?;
        s.add(&c, prec, m)
    });
    assert_eq!(got, Err(EstimateError::CannotEstimate));
    // Undefined over part of the input at every precision: cannot_estimate.
    let got = estimate_value(6, &mut m, |prec, m| {
        sqrt(&ball(prec.ulp().neg(), Rat::one()), prec, m)
    });
    assert_eq!(got, Err(EstimateError::CannotEstimate));
    // Undefined everywhere: that error.
    let got = estimate_value(6, &mut m, |prec, m| log(&point(Rat::zero()), prec, m));
    assert_eq!(
        got,
        Err(EstimateError::Numeric(NumericError::Undefined(Undefined {
            kind: UndefinedKind::LogOfNonPositive,
            everywhere: true
        })))
    );
    // The first precision whose bounds agree is used: one call for sqrt(2).
    let mut calls = Vec::new();
    let got = estimate_value(6, &mut m, |prec, m| {
        calls.push(prec.digits());
        sqrt(&point(Rat::from_i64(2)), prec, m)
    });
    assert_eq!(got.unwrap().printed(), "1.414213");
    assert_eq!(calls, vec![16]);
    // A budget error ends the estimate.
    let mut small = Budget::new(Limits {
        steps: 30,
        ..Limits::DEFAULT
    });
    let mut m = Meter::new(&mut small);
    let got = estimate_value(6, &mut m, |prec, m| exp(&point(Rat::one()), prec, m));
    assert_eq!(
        got,
        Err(EstimateError::Numeric(NumericError::Budget(
            BudgetError::Steps
        )))
    );
}

#[test]
fn every_function_at_1000_digits_fits_the_default_budget_with_room() {
    // An estimate to 1000 digits works at 1010 digits first; the first call also computes
    // the constants. Well under a fifth of the default budget each.
    for f in Function::ALL {
        let mut b = Budget::new(Limits::DEFAULT);
        let mut m = Meter::new(&mut b);
        let prec = Precision::new(1010, &mut m).unwrap();
        let got = f.apply(&point(frac(7, 3)), &prec, &mut m).unwrap();
        assert!(got.width() <= ulps(1010, 3), "{}", f.name());
        let used = b.steps_used();
        assert!(
            used < Limits::DEFAULT.steps / 5,
            "{}: {used} steps",
            f.name()
        );
    }
}

#[test]
fn sin_and_cos_images_are_tight_against_sampling() {
    // The image of [a, b] lies within the hull of 200 sampled values widened by the sample
    // spacing (|f'| <= 1) and contains every sample: a spurious extreme would fail.
    property("sin/cos images are tight", 0x5a3e, 60, |rng| {
        let cos_fn = rng.chance(1, 2);
        let f = if cos_fn { Function::Cos } else { Function::Sin };
        let a = frac(rng.range_i64(-20_000, 20_000), 1000);
        let width = frac(rng.range_i64(1, 4000), 1000);
        let b = &a + &width;
        let x = ball(a.clone(), b.clone());
        let p = 12;
        let image = apply(f, &x, p).unwrap();
        let samples = 200;
        let h = width.checked_div(&Rat::from_i64(samples)).unwrap();
        let mut lo: Option<Rat> = None;
        let mut hi: Option<Rat> = None;
        for i in 0..=samples {
            let v = &a + &(&h * &Rat::from_i64(i));
            let fv = apply(f, &point(v), 20).unwrap();
            if !image.overlaps(&fv) {
                return Err(format!("{}: sample {fv:?} outside {image:?}", f.name()));
            }
            lo = Some(lo.map_or(fv.lo().clone(), |l| l.min(fv.lo().clone())));
            hi = Some(hi.map_or(fv.hi().clone(), |m| m.max(fv.hi().clone())));
        }
        let slack = &h + &ulps(p, 4);
        let (lo, hi) = (lo.unwrap(), hi.unwrap());
        if image.lo() < &(&lo - &slack) || image.hi() > &(&hi + &slack) {
            return Err(format!(
                "{}([{a}, {b}]) = {image:?} wider than samples [{lo}, {hi}]",
                f.name()
            ));
        }
        Ok(())
    });
}

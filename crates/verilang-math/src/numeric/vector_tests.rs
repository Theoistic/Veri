//! The reference values of `vectors.txt` (written by `tools/vectors/gen_numeric_vectors.py`
//! from Python's `decimal` and its own series): at working precisions 10, 30 and 60 the ball
//! of every function contains the reference value and is at most a few units of `10^-p`
//! wide.

use super::*;
use verilang_core::budget::{Budget, Limits};
use verilang_core::num::{Int, Rat};

const VECTORS: &str = include_str!("vectors.txt");

struct Vector {
    function: Function,
    arg_text: String,
    arg: Rat,
    lo: Rat,
    hi: Rat,
}

fn vectors() -> Vec<Vector> {
    let mut out = Vec::new();
    for line in VECTORS.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split(' ').collect();
        assert_eq!(fields.len(), 4, "bad line {line}");
        let parse = |t: &str| Rat::parse_number_text(t, 1_000_000).unwrap();
        out.push(Vector {
            function: Function::from_name(fields[0]).unwrap(),
            arg_text: fields[1].to_string(),
            arg: parse(fields[1]),
            lo: parse(fields[2]),
            hi: parse(fields[3]),
        });
    }
    out
}

fn big_budget() -> Budget {
    Budget::new(Limits {
        steps: 200_000_000,
        ..Limits::DEFAULT
    })
}

fn ulps(p: u64, k: i64) -> Rat {
    Rat::new(Int::from_i64(k), Int::from_i64(10).pow(p)).unwrap()
}

#[test]
fn every_function_contains_the_reference_value_at_10_30_and_60_digits() {
    let all = vectors();
    assert!(all.len() > 90, "only {} vectors", all.len());
    for f in Function::ALL {
        assert!(
            all.iter().filter(|v| v.function == f).count() >= 15,
            "too few vectors for {}",
            f.name()
        );
    }
    let mut budget = big_budget();
    let mut constants = Constants::default();
    for v in &all {
        for p in [10u64, 30, 60] {
            let mut m = Meter::with_constants(&mut budget, constants);
            let prec = Precision::new(p, &mut m).unwrap();
            let ball = v
                .function
                .apply(&Ball::point(v.arg.clone()), &prec, &mut m)
                .unwrap_or_else(|e| panic!("{}({}) at {p}: {e:?}", v.function.name(), v.arg_text));
            constants = m.into_constants();
            // The reference interval [lo, hi] holds the true value and is 10^-90 wide, so a
            // ball that holds the true value meets it.
            assert!(
                ball.lo() <= &v.hi && &v.lo <= ball.hi(),
                "{}({}) at {p}: ball {:?} misses the reference {}",
                v.function.name(),
                v.arg_text,
                ball,
                v.lo
            );
            assert!(
                ball.width() <= ulps(p, 3),
                "{}({}) at {p}: width {} is more than 3 units",
                v.function.name(),
                v.arg_text,
                ball.width()
            );
        }
    }
}

#[test]
fn widths_shrink_as_the_precision_grows() {
    let mut budget = big_budget();
    for v in vectors() {
        let mut last: Option<Rat> = None;
        for p in [5u64, 15, 25, 45] {
            let mut m = Meter::new(&mut budget);
            let prec = Precision::new(p, &mut m).unwrap();
            let ball = v
                .function
                .apply(&Ball::point(v.arg.clone()), &prec, &mut m)
                .unwrap();
            let w = ball.width();
            if let Some(prev) = &last {
                assert!(
                    &w <= prev,
                    "{}({}): width grew from {prev} to {w} at {p}",
                    v.function.name(),
                    v.arg_text
                );
            }
            last = Some(w);
        }
    }
}

#[test]
fn exp_of_1_to_1000_digits_fits_the_default_budget_and_matches_the_reference() {
    let reference = vectors()
        .into_iter()
        .find(|v| v.function == Function::Exp && v.arg_text == "1")
        .unwrap();
    let mut budget = Budget::new(Limits::DEFAULT);
    let mut m = Meter::new(&mut budget);
    let e = estimate_value(1000, &mut m, |prec, m| {
        exp(&Ball::point(Rat::one()), prec, m)
    })
    .unwrap();
    let printed = e.printed();
    assert_eq!(printed.len(), 1002);
    // The first 90 digits after the point are those of the reference.
    let mut b = big_budget();
    let ref_text = exact_estimate(&reference.lo, 90, &mut b).unwrap().printed();
    assert_eq!(&printed[..92], ref_text);
    assert!(budget.steps_used() < Limits::DEFAULT.steps);
}

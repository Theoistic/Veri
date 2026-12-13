//! `differentiate`: the standard rules, applied bottom-up without recursion.
//!
//! For every node, with `a'` the derivative of a child (zero when the child does not hold the
//! unknown, and then not built at all):
//!
//! | Node | Derivative |
//! | --- | --- |
//! | a number, another symbol | `0` |
//! | the unknown | `1` |
//! | `-a`, `a + b`, `a - b` | `-a'`, `a' + b'`, `a' - b'` |
//! | `a * b` | `a' * b + a * b'` |
//! | `a / b` | `a' / b` when `b` is constant, else `(a' * b - a * b') / b^2` |
//! | `a^n`, `n` free of the unknown | `n * a^(n - 1) * a'`, with `n - 1` computed when `n` is a number; `0` when `n` is 0 |
//! | `c^b`, `c` free of the unknown | `c^b * log(c) * b'` |
//! | `a^b`, both holding the unknown | `a^b * (b' * log(a) + b * a' / a)` |
//! | `sqrt(a)` | `a' / (2 * sqrt(a))` |
//! | `abs(a)` | `a * a' / abs(a)` |
//! | `sin(a)`, `cos(a)`, `exp(a)`, `log(a)` | `cos(a) * a'`, `-(sin(a) * a')`, `exp(a) * a'`, `a' / a` |
//!
//! Each rule is exact wherever the formula and its derivative are defined. A factor `1` from
//! `a' = 1` is left out, so `sin(x)` gives `cos(x)` before tidying; the interpreter tidies the rest. One
//! step per node of the input.

use crate::budget::Budget;
use crate::formula::{Formula, Func, Kind, Symbol};
use crate::num::Rat;

use crate::math::algebra::{R, fold, rational_value};

/// A node's result: the node as written, and its derivative (`None` for zero).
struct Part {
    f: Formula,
    d: Option<Formula>,
}

/// The derivative of `f` in `x` by the rules of the module documentation.
pub(crate) fn derivative(f: &Formula, x: &Symbol, budget: &mut Budget) -> R<Formula> {
    let top = fold(f, budget, |node, kids: Vec<Part>, budget| {
        let mut kids = kids.into_iter();
        let mut next = || kids.next();
        let d = match node.kind() {
            Kind::Num(_) => None,
            Kind::Sym(s) => (s == x).then(|| Formula::int(1)),
            Kind::Neg(_) => next().and_then(|a| a.d).map(Formula::negate),
            Kind::Add(..) | Kind::Sub(..) => {
                let a = next().and_then(|p| p.d);
                let b = next().and_then(|p| p.d);
                let minus = matches!(node.kind(), Kind::Sub(..));
                match (a, b) {
                    (None, None) => None,
                    (Some(a), None) => Some(a),
                    (None, Some(b)) => Some(if minus { Formula::negate(b) } else { b }),
                    (Some(a), Some(b)) => Some(if minus {
                        Formula::minus(a, b)
                    } else {
                        Formula::plus(a, b)
                    }),
                }
            }
            Kind::Mul(..) => {
                let (a, b) = two(next(), next())?;
                let left = a.d.map(|ad| times(ad, b.f.clone()));
                let right = b.d.map(|bd| times(a.f.clone(), bd));
                sum(left, right)
            }
            Kind::Div(..) => {
                let (a, b) = two(next(), next())?;
                match (a.d, b.d) {
                    (None, None) => None,
                    (Some(ad), None) => Some(Formula::over(ad, b.f.clone())),
                    (ad, Some(bd)) => {
                        let top = match ad {
                            Some(ad) => {
                                Formula::minus(times(ad, b.f.clone()), times(a.f.clone(), bd))
                            }
                            None => Formula::negate(times(a.f.clone(), bd)),
                        };
                        Some(Formula::over(
                            top,
                            Formula::pow(b.f.clone(), Formula::int(2)),
                        ))
                    }
                }
            }
            Kind::Pow(..) => {
                let (a, b) = two(next(), next())?;
                match (a.d, b.d) {
                    (None, None) => None,
                    (Some(ad), None) => {
                        let (coefficient, lowered) = match rational_value(&b.f, budget)? {
                            // `a^0` is the constant 1.
                            Some(n) if n.is_zero() => {
                                return Ok(Part {
                                    f: node.clone(),
                                    d: None,
                                });
                            }
                            Some(n) => {
                                let m = &n - &Rat::one();
                                budget.charge_add_like(&[&n, &m])?;
                                (Formula::num(n), Formula::num(m))
                            }
                            None => (b.f.clone(), Formula::minus(b.f.clone(), Formula::int(1))),
                        };
                        let power = match lowered.as_num() {
                            Some(m) if m.is_one() => a.f.clone(),
                            Some(m) if m.is_zero() => Formula::int(1),
                            _ => Formula::pow(a.f.clone(), lowered),
                        };
                        Some(times(times(coefficient, power), ad))
                    }
                    (None, Some(bd)) => {
                        let log = Formula::call(Func::Log, a.f.clone());
                        Some(times(times(node.clone(), log), bd))
                    }
                    (Some(ad), Some(bd)) => {
                        let log = Formula::call(Func::Log, a.f.clone());
                        let inner = Formula::plus(
                            times(bd, log),
                            Formula::over(times(b.f.clone(), ad), a.f.clone()),
                        );
                        Some(times(node.clone(), inner))
                    }
                }
            }
            Kind::Call(func, _) => {
                let a = next().ok_or(crate::math::algebra::Fail::NoMethod)?;
                match a.d {
                    None => None,
                    Some(ad) => Some(match func {
                        Func::Sqrt => Formula::over(
                            ad,
                            Formula::times(Formula::int(2), Formula::call(Func::Sqrt, a.f.clone())),
                        ),
                        Func::Abs => Formula::over(
                            times(a.f.clone(), ad),
                            Formula::call(Func::Abs, a.f.clone()),
                        ),
                        Func::Sin => times(Formula::call(Func::Cos, a.f.clone()), ad),
                        Func::Cos => {
                            Formula::negate(times(Formula::call(Func::Sin, a.f.clone()), ad))
                        }
                        Func::Exp => times(Formula::call(Func::Exp, a.f.clone()), ad),
                        Func::Log => Formula::over(ad, a.f.clone()),
                    }),
                }
            }
        };
        Ok(Part { f: node.clone(), d })
    })?;
    Ok(top.d.unwrap_or_else(|| Formula::int(0)))
}

/// Both children of a binary node.
fn two(a: Option<Part>, b: Option<Part>) -> R<(Part, Part)> {
    match (a, b) {
        (Some(a), Some(b)) => Ok((a, b)),
        _ => Err(crate::math::algebra::Fail::NoMethod),
    }
}

/// `a * b`, leaving out a factor that is the number 1.
fn times(a: Formula, b: Formula) -> Formula {
    if a.as_num().is_some_and(Rat::is_one) {
        b
    } else if b.as_num().is_some_and(Rat::is_one) {
        a
    } else {
        Formula::times(a, b)
    }
}

/// `a + b` with zeros left out.
fn sum(a: Option<Formula>, b: Option<Formula>) -> Option<Formula> {
    match (a, b) {
        (None, None) => None,
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (Some(a), Some(b)) => Some(Formula::plus(a, b)),
    }
}

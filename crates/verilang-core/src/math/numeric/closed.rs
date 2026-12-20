//! Exact values that bounds alone cannot print: `log(8) / log(2)` is 3, `cos(pi)` is -1.
//!
//! Truncation cannot fix the digits of a value that lies exactly on a digit boundary, however
//! narrow its bounds, so `estimate` settles these common cases exactly before it computes
//! bounds (guide section 7). The parts are kept in closed form:
//!
//! - `log` of a positive fraction whose numerator and denominator factor by trial division
//!   below 1000, what is left being 1, a proven prime or its square, is a sum of logs of primes with
//!   fraction coefficients; two such sums divide to a fraction when they are proportional;
//! - a multiple of `pi`; `sin` and `cos` at a whole multiple of `pi / 6` or `pi / 4`;
//! - `exp(r)` for a fraction `r`, whose `log` is `r`; products, quotients, square roots and
//!   powers of such values stay in that form; `exp` of a sum of logs with whole coefficients is
//!   a fraction.
//!
//! Anything else has no closed value here, and the bounds take over.

use std::collections::BTreeMap;

use super::Function;
use crate::budget::{Budget, BudgetError, steps};
use crate::formula::{ExactValue, FormulaError};
use crate::math::{Node, Op, closed_form};
use crate::num::{Int, Rat};

/// The largest trial divisor when `log` factors a number.
const LOG_TRIAL: u64 = 1000;

/// Below this bound `Nat::is_prime` is a proof.
const PROVEN_PRIME_BELOW: u128 = 3_317_044_064_679_887_385_961_981;

/// The largest whole power `exp` of a sum of logs builds.
const MAX_EXP_POWER: u64 = 4096;

/// A part in closed form.
#[derive(Clone, Debug)]
enum Closed {
    /// An exact number `a + b * sqrt(d)`.
    Exact(ExactValue),
    /// `sum of c * log(p)`, primes `p`, coefficients not zero, not all zero.
    Logs(BTreeMap<Int, Rat>),
    /// `r * pi`, `r` not zero.
    Pi(Rat),
    /// `exp(r)`, `r` not zero.
    Exp(Rat),
}

/// The tree with every part that has an exact value through the closed forms of the module
/// documentation replaced by that value: a fraction by a number, `a + b * sqrt(d)` by its closed
/// form. The tree as a whole is a number when it has a fractional value. Parts without one are
/// kept, so the bounds report them as before. One step per node, one per trial division.
pub(in crate::math) fn reduce(node: &Node, b: &mut Budget) -> Result<Node, BudgetError> {
    let mut values: Vec<Option<Closed>> = Vec::new();
    let mut built: Vec<Node> = Vec::new();
    let missing = || BudgetError::Steps;
    for n in node.postorder() {
        b.charge(1)?;
        let (value, rebuilt) = match n {
            Node::Const(r) => (Some(Closed::Exact(ExactValue::Rat(r.clone()))), n.clone()),
            Node::Pi => (Some(Closed::Pi(Rat::one())), Node::Pi),
            Node::Var => (None, Node::Var),
            Node::Neg(_) => (
                values.pop().flatten().and_then(neg),
                Node::Neg(Box::new(built.pop().ok_or_else(missing)?)),
            ),
            Node::Abs(_) => (
                match values.pop().flatten() {
                    Some(Closed::Exact(x)) => Some(Closed::Exact(x.abs())),
                    Some(Closed::Pi(r)) => Some(Closed::Pi(r.abs())),
                    _ => None,
                },
                Node::Abs(Box::new(built.pop().ok_or_else(missing)?)),
            ),
            Node::Fun {
                f,
                at,
                written,
                arg_written,
                depends,
                ..
            } => (
                match values.pop().flatten() {
                    Some(a) => fun(*f, a, b)?,
                    None => None,
                },
                Node::Fun {
                    f: *f,
                    arg: Box::new(built.pop().ok_or_else(missing)?),
                    at: *at,
                    written: written.clone(),
                    arg_written: arg_written.clone(),
                    depends: *depends,
                },
            ),
            Node::Bin {
                op, at, depends, ..
            } => {
                let r = values.pop().flatten();
                let l = values.pop().flatten();
                let rhs = Box::new(built.pop().ok_or_else(missing)?);
                let lhs = Box::new(built.pop().ok_or_else(missing)?);
                let value = match (l, r) {
                    (Some(l), Some(r)) => bin(*op, l, r, b)?,
                    _ => None,
                };
                (
                    value,
                    Node::Bin {
                        op: *op,
                        lhs,
                        rhs,
                        at: *at,
                        depends: *depends,
                    },
                )
            }
        };
        let rebuilt = match (&value, &rebuilt) {
            (_, Node::Const(_)) => rebuilt,
            (Some(Closed::Exact(ExactValue::Rat(r))), _) => Node::Const(r.clone()),
            (
                Some(Closed::Exact(ExactValue::Real(x))),
                Node::Bin { at, .. } | Node::Fun { at, .. },
            ) => closed_form(x, *at),
            _ => rebuilt,
        };
        values.push(value);
        built.push(rebuilt);
    }
    built.pop().ok_or_else(missing)
}

/// A formula result of the exact arithmetic: a budget passes on, anything else is no value.
fn exact(r: Result<ExactValue, FormulaError>) -> Result<Option<Closed>, BudgetError> {
    match r {
        Ok(v) => Ok(Some(Closed::Exact(v))),
        Err(FormulaError::Budget(e)) => Err(e),
        Err(FormulaError::TooLarge) => Err(BudgetError::Digits),
        Err(_) => Ok(None),
    }
}

fn rat(c: &Closed) -> Option<&Rat> {
    match c {
        Closed::Exact(x) => x.as_rat(),
        _ => None,
    }
}

fn zero() -> Closed {
    Closed::Exact(ExactValue::Rat(Rat::zero()))
}

fn neg(c: Closed) -> Option<Closed> {
    Some(match c {
        Closed::Exact(x) => Closed::Exact(x.neg()),
        Closed::Logs(m) => Closed::Logs(m.into_iter().map(|(p, c)| (p, c.neg())).collect()),
        Closed::Pi(r) => Closed::Pi(r.neg()),
        Closed::Exp(_) => return None,
    })
}

/// `c * s` for a fraction `c`.
fn scale(s: Closed, c: &Rat) -> Option<Closed> {
    if c.is_zero() {
        return Some(zero());
    }
    Some(match s {
        Closed::Exact(x) => Closed::Exact(x.mul(&ExactValue::Rat(c.clone())).ok()?),
        Closed::Logs(m) => Closed::Logs(m.into_iter().map(|(p, k)| (p, &k * c)).collect()),
        Closed::Pi(r) => Closed::Pi(&r * c),
        Closed::Exp(_) => return None,
    })
}

/// The sum of two sums of logs, `None` for zero.
fn add_logs(mut a: BTreeMap<Int, Rat>, b: BTreeMap<Int, Rat>) -> Closed {
    for (p, c) in b {
        let sum = a.get(&p).map_or_else(|| c.clone(), |k| k + &c);
        if sum.is_zero() {
            a.remove(&p);
        } else {
            a.insert(p, sum);
        }
    }
    if a.is_empty() {
        zero()
    } else {
        Closed::Logs(a)
    }
}

fn bin(op: Op, l: Closed, r: Closed, b: &mut Budget) -> Result<Option<Closed>, BudgetError> {
    let is_zero = |c: &Closed| rat(c).is_some_and(Rat::is_zero);
    Ok(match op {
        Op::Add | Op::Sub => {
            let r = if op == Op::Sub {
                match neg(r) {
                    Some(r) => r,
                    None => return Ok(None),
                }
            } else {
                r
            };
            match (l, r) {
                (Closed::Exact(x), Closed::Exact(y)) => return exact(x.add(&y)),
                (l, r) if is_zero(&l) => Some(r),
                (l, r) if is_zero(&r) => Some(l),
                (Closed::Logs(x), Closed::Logs(y)) => Some(add_logs(x, y)),
                (Closed::Pi(x), Closed::Pi(y)) => {
                    let s = &x + &y;
                    Some(if s.is_zero() { zero() } else { Closed::Pi(s) })
                }
                _ => None,
            }
        }
        Op::Mul => match (l, r) {
            (Closed::Exact(x), Closed::Exact(y)) => return exact(x.mul(&y)),
            (Closed::Exact(ExactValue::Rat(c)), s) | (s, Closed::Exact(ExactValue::Rat(c))) => {
                scale(s, &c)
            }
            (Closed::Exp(x), Closed::Exp(y)) => Some(exp_of(&x + &y)),
            _ => None,
        },
        Op::Div => match (l, r) {
            (Closed::Exact(x), Closed::Exact(y)) => return exact(x.div(&y)),
            (s, Closed::Exact(ExactValue::Rat(c))) if !c.is_zero() => match c.recip() {
                Ok(inv) => scale(s, &inv),
                Err(_) => None,
            },
            (Closed::Pi(x), Closed::Pi(y)) => x
                .checked_div(&y)
                .ok()
                .map(ExactValue::Rat)
                .map(Closed::Exact),
            (Closed::Logs(x), Closed::Logs(y)) => ratio(&x, &y),
            (Closed::Exp(x), Closed::Exp(y)) => Some(exp_of(&x - &y)),
            _ => None,
        },
        Op::Pow => match (l, r) {
            (Closed::Exact(x), Closed::Exact(y)) => {
                let Some(e) = y.as_rat() else { return Ok(None) };
                match e.to_int() {
                    Some(n) => return exact(x.pow_int(&n, b)),
                    None => match x.as_rat() {
                        Some(q) => match q.pow(e, b.limits().number_digits) {
                            Ok(v) => {
                                b.charge_other_op(&[q, e, &v])?;
                                b.check_digits(&v)?;
                                Some(Closed::Exact(ExactValue::Rat(v)))
                            }
                            Err(_) => None,
                        },
                        None => None,
                    },
                }
            }
            // exp(x)^e = exp(x e), exp(x) being above 0.
            (Closed::Exp(x), Closed::Exact(ExactValue::Rat(e))) => Some(exp_of(&x * &e)),
            _ => None,
        },
    })
}

/// `exp(r)`: 1 for `r = 0`.
fn exp_of(r: Rat) -> Closed {
    if r.is_zero() {
        Closed::Exact(ExactValue::Rat(Rat::one()))
    } else {
        Closed::Exp(r)
    }
}

/// `x / y` when the two sums are proportional.
fn ratio(x: &BTreeMap<Int, Rat>, y: &BTreeMap<Int, Rat>) -> Option<Closed> {
    if x.len() != y.len() {
        return None;
    }
    let mut k: Option<Rat> = None;
    for ((p, a), (q, c)) in x.iter().zip(y) {
        if p != q {
            return None;
        }
        let r = a.checked_div(c).ok()?;
        match &k {
            Some(k) if *k != r => return None,
            _ => k = Some(r),
        }
    }
    k.map(|k| Closed::Exact(ExactValue::Rat(k)))
}

fn fun(f: Function, a: Closed, b: &mut Budget) -> Result<Option<Closed>, BudgetError> {
    Ok(match (f, a) {
        (Function::Sqrt, Closed::Exact(x)) => return exact(x.sqrt(b)),
        (Function::Sqrt, Closed::Exp(r)) => Some(exp_of(
            &r * &Rat::new(Int::one(), Int::from_i64(2)).unwrap_or_default(),
        )),
        (Function::Log, Closed::Exact(ExactValue::Rat(q))) if q.signum() > 0 => logs_of(&q, b)?,
        (Function::Log, Closed::Exp(r)) => Some(Closed::Exact(ExactValue::Rat(r))),
        (Function::Exp, Closed::Exact(ExactValue::Rat(r))) => Some(if r.is_zero() {
            Closed::Exact(ExactValue::Rat(Rat::one()))
        } else {
            Closed::Exp(r)
        }),
        (Function::Exp, Closed::Logs(m)) => exp_of_logs(&m, b)?,
        (Function::Sin | Function::Cos, Closed::Exact(ExactValue::Rat(r))) if r.is_zero() => {
            Some(Closed::Exact(ExactValue::Rat(if f == Function::Sin {
                Rat::zero()
            } else {
                Rat::one()
            })))
        }
        (Function::Sin | Function::Cos, Closed::Pi(r)) => {
            // cos(x) = sin(x + pi / 2).
            let r = if f == Function::Cos {
                &r + &Rat::new(Int::one(), Int::from_i64(2)).unwrap_or_default()
            } else {
                r
            };
            return sin_pi(&r, b);
        }
        _ => None,
    })
}

/// `sin(r * pi)` when `r` is a whole multiple of 1/6 or of 1/4.
fn sin_pi(r: &Rat, b: &mut Budget) -> Result<Option<Closed>, BudgetError> {
    let half = |n: i64| Rat::new(Int::from_i64(n), Int::from_i64(2)).unwrap_or_default();
    // sqrt(d) / 2 with the sign s.
    let root = |d: i64, s: i64, b: &mut Budget| -> Result<Option<Closed>, BudgetError> {
        let v = ExactValue::Rat(Rat::from_i64(d)).sqrt(b);
        exact(v.and_then(|v| v.mul(&ExactValue::Rat(half(s)))))
    };
    let at = |k: i64| Rat::from_i64(k);
    let sixths = r * &at(6);
    if let Some(k) = sixths.to_int() {
        let k = k
            .mod_floor(&Int::from_i64(12))
            .ok()
            .and_then(|k| k.to_i64());
        return match k {
            Some(0 | 6) => Ok(Some(zero())),
            Some(3) => Ok(Some(Closed::Exact(ExactValue::Rat(at(1))))),
            Some(9) => Ok(Some(Closed::Exact(ExactValue::Rat(at(-1))))),
            Some(1 | 5) => Ok(Some(Closed::Exact(ExactValue::Rat(half(1))))),
            Some(7 | 11) => Ok(Some(Closed::Exact(ExactValue::Rat(half(-1))))),
            Some(2 | 4) => root(3, 1, b),
            Some(8 | 10) => root(3, -1, b),
            _ => Ok(None),
        };
    }
    let quarters = r * &at(4);
    if let Some(k) = quarters.to_int() {
        // The even quarters are sixths, done above.
        let k = k.mod_floor(&Int::from_i64(8)).ok().and_then(|k| k.to_i64());
        return match k {
            Some(1 | 3) => root(2, 1, b),
            Some(5 | 7) => root(2, -1, b),
            _ => Ok(None),
        };
    }
    Ok(None)
}

/// `exp` of a sum of logs whose coefficients are whole: a fraction.
fn exp_of_logs(m: &BTreeMap<Int, Rat>, b: &mut Budget) -> Result<Option<Closed>, BudgetError> {
    let mut v = Rat::one();
    for (p, c) in m {
        let Some(n) = c.to_int() else {
            return Ok(None);
        };
        if n.magnitude().to_u64().is_none_or(|e| e > MAX_EXP_POWER) {
            return Ok(None);
        }
        let Ok(power) = Rat::from_int(p.clone()).pow(c, b.limits().number_digits) else {
            return Ok(None);
        };
        let next = &v * &power;
        b.charge_other_op(&[&v, &power, &next])?;
        b.check_digits(&next)?;
        v = next;
    }
    Ok(Some(Closed::Exact(ExactValue::Rat(v))))
}

/// `log(q)` as a sum of logs of primes, when `q`'s parts factor (module documentation).
fn logs_of(q: &Rat, b: &mut Budget) -> Result<Option<Closed>, BudgetError> {
    if q.is_one() {
        return Ok(Some(zero()));
    }
    let mut m = BTreeMap::new();
    for (part, sign) in [(q.numer(), 1i64), (q.denom(), -1i64)] {
        let Some(primes) = factor(part, b)? else {
            return Ok(None);
        };
        for (p, e) in primes {
            m.insert(p, Rat::from_i64(sign.saturating_mul(e)));
        }
    }
    Ok(Some(if m.is_empty() {
        zero()
    } else {
        Closed::Logs(m)
    }))
}

/// The prime factors of `n > 0` with their exponents, when trial division below
/// [`LOG_TRIAL`] leaves 1 or a proven prime.
fn factor(n: &Int, b: &mut Budget) -> Result<Option<Vec<(Int, i64)>>, BudgetError> {
    let mut m = n.magnitude();
    let mut out = Vec::new();
    let mut p: u64 = 2;
    while p < LOG_TRIAL && !m.is_one() {
        b.charge(1)?;
        let mut e = 0i64;
        while let Ok((q, 0)) = m.div_rem_u64(p) {
            m = q;
            e = e.saturating_add(1);
        }
        if e > 0 {
            out.push((Int::from_u64(p), e));
        }
        p = if p == 2 { 3 } else { p + 2 };
    }
    if m.is_one() {
        return Ok(Some(out));
    }
    // What is left: a prime, or the square of one.
    let (m, e) = if m.is_perfect_square() {
        (m.isqrt(), 2)
    } else {
        (m, 1)
    };
    let small = m
        .to_u128()
        .is_some_and(|v| v < u128::from(LOG_TRIAL * LOG_TRIAL));
    if !small {
        if !m.to_u128().is_some_and(|v| v < PROVEN_PRIME_BELOW) {
            return Ok(None);
        }
        b.charge(steps::is_prime(m.decimal_digits()))?;
        if !m.is_prime() {
            return Ok(None);
        }
    }
    out.push((Int::from(m), e));
    Ok(Some(out))
}

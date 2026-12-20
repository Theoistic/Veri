//! 8. Linear constraints (implementation guide section 6.8).
//!
//! The closed shape: the claim is `all …: C` or `all …: H implies C`, at
//! most 12 variables, each over `Nat`, `Int`, `Number` or a range `a..b`
//! whose ends are whole-number literals (`-` allowed); `H` and `C` are built
//! from affine comparisons joined by `and`, `or` and `not`. An affine
//! comparison is a comparison or a chain of them (`=`, `!=`, `<`, `<=`,
//! `>`, `>=`) whose sides are polynomial expressions in the claim's
//! variables, the difference of each link's sides being of degree at most 1
//! in canonical form.
//!
//! The claim holds when `H and not C` has no solution. `not` is pushed onto
//! the comparisons, flipping them; a chain is the `and` of its links; the
//! formula is then a set of systems (an `or` of `and`s, `!=` giving the two
//! cases `<` and `>`), each a list of rows `a·x + c >= 0` or `> 0` with whole
//! coefficients, fractions cleared by the least common multiple of their
//! denominators. `Nat` adds `x >= 0`, a range `x >= a` and `b >= x`. Each
//! system is refuted by Fourier–Motzkin elimination in the claim's order,
//! adding only positive multiples of rows. A row whose variables are all
//! whole (not over `Number`) is tightened: `> 0` becomes `>= 1`, and its
//! coefficients are divided by their greatest common divisor, the constant
//! rounded down. Every system ending in a row `c >= 0` with `c < 0`, or
//! `c > 0` with `c <= 0`, gives `proved`. More than 64 systems, more than
//! 128 rows, or an overflow of 128-bit arithmetic gives no verdict.

use super::{
    Claim, Kind, Method, Verdict,
    shape::{self, Ctx},
};
use crate::budget::Budget;
use crate::check::{CheckedExpr, CheckedKind, Domain};
use crate::eval::{Interp, Stop};
use crate::syntax::ast::{BinaryOp, CompareOp, UnaryOp};

/// `a·x + c >= 0`, or `> 0` when strict.
#[derive(Clone, Debug)]
struct Row {
    a: Vec<i128>,
    c: i128,
    strict: bool,
}

const MAX_ROWS: usize = 128;
const MAX_SYSTEMS: usize = 64;
const MAX_VARS: usize = 12;

fn gcd(mut a: i128, mut b: i128) -> Option<i128> {
    a = a.checked_abs()?;
    b = b.checked_abs()?;
    while b != 0 {
        (a, b) = (b, a % b);
    }
    Some(a)
}

/// Normalises a row: a strict row over whole variables becomes `>= 1`, and
/// its coefficients are divided by their gcd, the constant rounded down. A
/// row with a variable over `Number` is divided by the gcd of all its
/// numbers, exactly. `None` on overflow.
fn normalise(row: &mut Row, whole: &[bool]) -> Option<()> {
    let integral = row.a.iter().zip(whole).all(|(x, w)| *x == 0 || *w);
    if integral && row.strict {
        row.c = row.c.checked_sub(1)?;
        row.strict = false;
    }
    let mut g = 0;
    for x in &row.a {
        g = gcd(g, *x)?;
    }
    if !integral {
        g = gcd(g, row.c)?;
    }
    if g > 1 {
        for x in &mut row.a {
            *x /= g;
        }
        row.c = if integral {
            row.c.div_euclid(g)
        } else {
            row.c / g
        };
    }
    Some(())
}

/// A comparison `l op r` in the shape: the coefficients and constant of
/// `l - r` (fractions cleared), and `op`.
fn comparison(
    interp: &mut Interp<'_>,
    ctx: &Ctx<'_>,
    l: &CheckedExpr,
    r: &CheckedExpr,
) -> Result<Option<(Vec<i128>, i128)>, Stop> {
    let (Some(a), Some(b)) = (
        shape::compile(l, ctx, interp),
        shape::compile(r, ctx, interp),
    ) else {
        return Ok(None);
    };
    let (Some(p), Some(q)) = (
        shape::build(&a, interp.budget())?,
        shape::build(&b, interp.budget())?,
    ) else {
        return Ok(None);
    };
    let Some(diff) = shape::formula_outcome(p.sub(&q, interp.budget()))? else {
        return Ok(None);
    };
    let n = ctx.vars.len();
    let mut num = vec![0i128; n + 1];
    let mut den = vec![1i128; n + 1];
    for (m, c) in diff.terms() {
        let i = match m.vars() {
            [] => n,
            [(s, 1)] => {
                let Some(i) = ctx.vars.iter().position(|(_, v)| v == s) else {
                    return Ok(None);
                };
                i
            }
            _ => return Ok(None),
        };
        let (Some(x), Some(d)) = (c.numer().to_i64(), c.denom().to_i64()) else {
            return Ok(None);
        };
        if let (Some(nx), Some(dx)) = (num.get_mut(i), den.get_mut(i)) {
            *nx = i128::from(x);
            *dx = i128::from(d);
        }
    }
    let mut l = 1i128;
    for d in &den {
        let Some(g) = gcd(l, *d) else {
            return Ok(None);
        };
        let Some(next) = (l / g).checked_mul(*d) else {
            return Ok(None);
        };
        l = next;
    }
    let mut out = Vec::with_capacity(n + 1);
    for (x, d) in num.iter().zip(&den) {
        let Some(v) = x.checked_mul(l / d) else {
            return Ok(None);
        };
        out.push(v);
    }
    let c = out.pop().unwrap_or(0);
    Ok(Some((out, c)))
}

/// An `or` of systems, each an `and` of rows.
type Systems = Vec<Vec<Row>>;

/// The systems of `D op 0`.
fn atom(a: &[i128], c: i128, op: CompareOp) -> Option<Systems> {
    let neg = || -> Option<(Vec<i128>, i128)> {
        let v = a
            .iter()
            .map(|x| x.checked_neg())
            .collect::<Option<Vec<_>>>()?;
        Some((v, c.checked_neg()?))
    };
    let row = |a: Vec<i128>, c: i128, strict: bool| Row { a, c, strict };
    Some(match op {
        CompareOp::Ge => vec![vec![row(a.to_vec(), c, false)]],
        CompareOp::Gt => vec![vec![row(a.to_vec(), c, true)]],
        CompareOp::Le => {
            let (v, k) = neg()?;
            vec![vec![row(v, k, false)]]
        }
        CompareOp::Lt => {
            let (v, k) = neg()?;
            vec![vec![row(v, k, true)]]
        }
        CompareOp::Eq => {
            let (v, k) = neg()?;
            vec![vec![row(a.to_vec(), c, false), row(v, k, false)]]
        }
        CompareOp::Ne => {
            let (v, k) = neg()?;
            vec![vec![row(a.to_vec(), c, true)], vec![row(v, k, true)]]
        }
    })
}

fn flip(op: CompareOp) -> CompareOp {
    match op {
        CompareOp::Lt => CompareOp::Ge,
        CompareOp::Le => CompareOp::Gt,
        CompareOp::Gt => CompareOp::Le,
        CompareOp::Ge => CompareOp::Lt,
        CompareOp::Eq => CompareOp::Ne,
        CompareOp::Ne => CompareOp::Eq,
    }
}

/// `x and y`: every system of `x` with every system of `y`.
fn and(x: Systems, y: &Systems) -> Option<Systems> {
    if x.len().saturating_mul(y.len()) > MAX_SYSTEMS {
        return None;
    }
    let mut out = Vec::new();
    for s in &x {
        for t in y {
            if s.len() + t.len() > MAX_ROWS {
                return None;
            }
            let mut u = s.clone();
            u.extend(t.iter().cloned());
            out.push(u);
        }
    }
    Some(out)
}

fn or(mut x: Systems, y: Systems) -> Option<Systems> {
    x.extend(y);
    (x.len() <= MAX_SYSTEMS).then_some(x)
}

/// The systems of `e`, or of `not e` when `negated`; `None` outside the
/// shape or past a limit.
fn systems(
    interp: &mut Interp<'_>,
    ctx: &Ctx<'_>,
    e: &CheckedExpr,
    negated: bool,
) -> Result<Option<Systems>, Stop> {
    match &e.kind {
        CheckedKind::Binary {
            op: op @ (BinaryOp::And | BinaryOp::Or),
            lhs,
            rhs,
            ..
        } => {
            let Some(x) = systems(interp, ctx, lhs, negated)? else {
                return Ok(None);
            };
            let Some(y) = systems(interp, ctx, rhs, negated)? else {
                return Ok(None);
            };
            // `not (a and b)` is `not a or not b`.
            Ok(if (*op == BinaryOp::And) != negated {
                and(x, &y)
            } else {
                or(x, y)
            })
        }
        CheckedKind::Unary {
            op: UnaryOp::Not,
            arg,
            ..
        } => systems(interp, ctx, arg, !negated),
        CheckedKind::Chain { first, links } => {
            let mut out: Option<Systems> = None;
            let mut left: &CheckedExpr = first;
            for link in links {
                let Some((a, c)) = comparison(interp, ctx, left, &link.rhs)? else {
                    return Ok(None);
                };
                let op = if negated { flip(link.op) } else { link.op };
                let Some(s) = atom(&a, c, op) else {
                    return Ok(None);
                };
                out = match out {
                    None => Some(s),
                    Some(prev) if negated => or(prev, s),
                    Some(prev) => and(prev, &s),
                };
                if out.is_none() {
                    return Ok(None);
                }
                left = &link.rhs;
            }
            Ok(out)
        }
        _ => Ok(None),
    }
}

// Only positive multiples of rows are added. This preserves every
// solution, even when elimination loses a divisibility fact.
fn contradiction(
    mut rows: Vec<Row>,
    n: usize,
    whole: &[bool],
    budget: &mut Budget,
) -> Result<bool, Stop> {
    for i in 0..n {
        let mut next = Vec::new();
        for r in &mut rows {
            if normalise(r, whole).is_none() {
                return Ok(false);
            }
            if r.a.get(i).copied().unwrap_or(0) == 0 {
                next.push(r.clone());
            }
        }
        let at = |r: &Row| r.a.get(i).copied().unwrap_or(0);
        for a in rows.iter().filter(|r| at(r) > 0) {
            for b in rows.iter().filter(|r| at(r) < 0) {
                if next.len() >= MAX_ROWS {
                    return Ok(false);
                }
                budget
                    .charge(n as u64 + 1)
                    .map_err(|err| Stop::Budget(err, None))?;
                let (ai, bi) = (at(a), at(b));
                let comb = |x: i128, y: i128| y.checked_mul(ai)?.checked_sub(x.checked_mul(bi)?);
                let Some(coeffs) =
                    a.a.iter()
                        .zip(&b.a)
                        .map(|(x, y)| comb(*x, *y))
                        .collect::<Option<Vec<i128>>>()
                else {
                    return Ok(false);
                };
                let Some(c) = comb(a.c, b.c) else {
                    return Ok(false);
                };
                next.push(Row {
                    a: coeffs,
                    c,
                    strict: a.strict || b.strict,
                });
            }
        }
        rows = next;
    }
    for r in &mut rows {
        if normalise(r, whole).is_none() {
            return Ok(false);
        }
    }
    Ok(rows.iter().any(|r| r.c < 0 || (r.strict && r.c <= 0)))
}

/// The ends of a range `a..b` written with whole-number literals.
fn literal_range(d: &Domain) -> Option<(i128, i128)> {
    let Domain::Expr(e) = d else {
        return None;
    };
    let CheckedKind::Range { lo, hi, .. } = &e.kind else {
        return None;
    };
    let lo = shape::signed_whole_literal(lo)?.to_int()?.to_i64()?;
    let hi = shape::signed_whole_literal(hi)?.to_int()?.to_i64()?;
    Some((i128::from(lo), i128::from(hi)))
}

pub(super) fn prove(interp: &mut Interp<'_>, claim: &Claim<'_>) -> Result<Option<Verdict>, Stop> {
    let n = claim.vars.len();
    if n > MAX_VARS {
        return Ok(None);
    }
    let mut bounds = Vec::new();
    let mut whole = Vec::with_capacity(n);
    let mut numbers = false;
    for (i, var) in claim.vars.iter().enumerate() {
        let unit = |sign: i128, c: i128| {
            let mut a = vec![0; n];
            if let Some(x) = a.get_mut(i) {
                *x = sign;
            }
            Row {
                a,
                c,
                strict: false,
            }
        };
        match var.kind {
            Kind::Nat => bounds.push(unit(1, 0)),
            Kind::Int => {}
            Kind::Number => numbers = true,
            Kind::Finite => {
                let Some((lo, hi)) = claim
                    .binders
                    .get(var.group)
                    .and_then(|b| literal_range(&b.domain))
                else {
                    return Ok(None);
                };
                bounds.push(unit(1, -lo));
                bounds.push(unit(-1, hi));
            }
            Kind::Other => return Ok(None),
        }
        whole.push(var.kind != Kind::Number);
    }
    let slots = claim.slots();
    let vars: Vec<_> = slots.iter().map(|&s| (s, shape::symbol_of(s))).collect();
    let ctx = Ctx {
        vars: &vars,
        forbidden: &slots,
        lets: true,
        whole: false,
    };
    let found = match &claim.body.kind {
        CheckedKind::Binary {
            op: BinaryOp::Implies,
            lhs,
            rhs,
            ..
        } => {
            let Some(h) = systems(interp, &ctx, lhs, false)? else {
                return Ok(None);
            };
            let Some(c) = systems(interp, &ctx, rhs, true)? else {
                return Ok(None);
            };
            and(h, &c)
        }
        _ => systems(interp, &ctx, claim.body, true)?,
    };
    let Some(found) = found else {
        return Ok(None);
    };
    for system in found {
        let mut test = bounds.clone();
        test.extend(system);
        if test.len() > MAX_ROWS {
            return Ok(None);
        }
        if !contradiction(test, n, &whole, interp.budget())? {
            return Ok(None);
        }
    }
    Ok(Some(Verdict::Proved(if numbers {
        Method::LinearNumbers
    } else {
        Method::Linear
    })))
}

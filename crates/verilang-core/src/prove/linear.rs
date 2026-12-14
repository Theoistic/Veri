//! Prove affine implications by refuting each possible failure with
//! Fourier–Motzkin elimination. A row is a dot product plus a constant >= 0.
//! Integer rounding strengthens bounds. Overflow or growth means no verdict.
use super::{
    Claim, Kind, Method, Verdict,
    shape::{self, Ctx},
};
use crate::budget::Budget;
use crate::check::{CheckedExpr, CheckedKind};
use crate::eval::{Interp, Stop};
use crate::syntax::ast::{BinaryOp, CompareOp};

type Row = Vec<i128>;
const MAX_ROWS: usize = 128;

fn tighten(row: &mut Row) -> Option<()> {
    let (c, coeffs) = row.split_last_mut()?;
    let mut g = 0;
    for a in coeffs.iter() {
        let mut b = a.checked_abs()?;
        while b != 0 {
            (g, b) = (b, g % b);
        }
    }
    if g > 1 {
        for a in coeffs {
            *a /= g;
        }
        *c = c.div_euclid(g);
    }
    Some(())
}

fn comparison(
    interp: &mut Interp<'_>,
    ctx: &Ctx<'_>,
    e: &CheckedExpr,
) -> Result<Option<Vec<Row>>, Stop> {
    use CompareOp::*;
    let Some((l, op, r)) = shape::single_comparison(e) else {
        return Ok(None);
    };
    if op == Ne {
        return Ok(None);
    }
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
    let mut row = vec![0; n + 1];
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
        let Some(v) = c.numer().to_i64().filter(|_| c.is_whole()) else {
            return Ok(None);
        };
        row[i] = i128::from(v);
    }
    if matches!(op, Lt | Le) {
        for x in &mut row {
            *x = -*x;
        }
    }
    if matches!(op, Lt | Gt) {
        row[n] -= 1;
    }
    Ok(Some(if op == Eq {
        vec![row.iter().map(|x| -x).collect(), row]
    } else {
        vec![row]
    }))
}

// Only positive multiples of inequalities are added. This preserves
// every integer solution, even when elimination loses a divisibility fact.
fn contradiction(mut rows: Vec<Row>, n: usize, budget: &mut Budget) -> Result<bool, Stop> {
    for i in 0..n {
        let mut next = Vec::new();
        for r in &mut rows {
            if tighten(r).is_none() {
                return Ok(false);
            }
            if r[i] == 0 {
                next.push(r.clone());
            }
        }
        for a in rows.iter().filter(|r| r[i] > 0) {
            for b in rows.iter().filter(|r| r[i] < 0) {
                if next.len() >= MAX_ROWS {
                    return Ok(false);
                }
                budget
                    .charge(n as u64 + 1)
                    .map_err(|err| Stop::Budget(err, None))?;
                let Some(row) = a
                    .iter()
                    .zip(b)
                    .map(|(x, y)| y.checked_mul(a[i])?.checked_sub(x.checked_mul(b[i])?))
                    .collect::<Option<Row>>()
                else {
                    return Ok(false);
                };
                next.push(row);
            }
        }
        rows = next;
    }
    Ok(rows.iter().any(|r| r[n] < 0))
}

pub(super) fn prove(interp: &mut Interp<'_>, claim: &Claim<'_>) -> Result<Option<Verdict>, Stop> {
    let CheckedKind::Binary {
        op: BinaryOp::Implies,
        lhs,
        rhs,
        ..
    } = &claim.body.kind
    else {
        return Ok(None);
    };
    let n = claim.vars.len();
    if n > 12
        || claim
            .vars
            .iter()
            .any(|v| !matches!(v.kind, Kind::Int | Kind::Nat))
    {
        return Ok(None);
    }
    let slots = claim.slots();
    let vars: Vec<_> = slots.iter().map(|&s| (s, shape::symbol_of(s))).collect();
    let ctx = Ctx {
        vars: &vars,
        forbidden: &slots,
        lets: true,
        whole: true,
    };
    let Some(targets) = comparison(interp, &ctx, rhs)? else {
        return Ok(None);
    };
    let mut rows = Vec::new();
    for (i, var) in claim.vars.iter().enumerate() {
        if var.kind == Kind::Nat {
            let mut row = vec![0; n + 1];
            row[i] = 1;
            rows.push(row);
        }
    }
    let mut todo = vec![&**lhs];
    while let Some(e) = todo.pop() {
        if let CheckedKind::Binary {
            op: BinaryOp::And,
            lhs,
            rhs,
            ..
        } = &e.kind
        {
            todo.push(rhs);
            todo.push(lhs);
        } else {
            let Some(part) = comparison(interp, &ctx, e)? else {
                return Ok(None);
            };
            rows.extend(part);
            if rows.len() >= MAX_ROWS {
                return Ok(None);
            }
        }
    }
    for mut target in targets {
        for a in &mut target {
            *a = -*a;
        }
        target[n] -= 1;
        let mut test = rows.clone();
        test.push(target);
        if !contradiction(test, n, interp.budget())? {
            return Ok(None);
        }
    }
    Ok(Some(Verdict::Proved(Method::Linear)))
}

//! 6. Sum of squares (implementation guide section 6.8).
//!
//! The closed shape: the claim is `all …: C` with no conditions, `C` is
//! `P >= Q`, `P > Q`, `P <= Q` or `P < Q`, where `P` and `Q` are polynomial
//! expressions in the claim's variables, each variable that occurs in `C`
//! over `Nat`, `Int` or `Number`, and `D`, the side that must be at least
//! zero (`P - Q` or `Q - P`) in canonical form, has total degree at most 2
//! in at most 12 variables.
//!
//! `D` is written as `zᵀ M z` with `z` the variables of `D` followed by 1
//! and `M` symmetric over exact fractions: the coefficient of `v²` on the
//! diagonal, half that of `v w` or of `v` off it, the constant last. The
//! method decomposes `M = L Dg Lᵀ` by elimination in that order. `M` is
//! positive semidefinite when no pivot is negative and every zero pivot has
//! a zero row after it; then `D >= 0` for every real value, so for every
//! value of any domain. For a strict comparison every pivot must be
//! positive (`M` positive definite): then `D > 0` wherever `z` is not zero,
//! and its last entry is 1. Otherwise the method gives no verdict; it never
//! gives `refuted`.

use crate::eval::{Interp, Stop};
use crate::num::Rat;
use crate::syntax::ast::CompareOp;

use super::identity::occurring;
use super::premise::Premise;
use super::shape::{Ctx, build, compile, formula_outcome, single_comparison};
use super::{Claim, Kind, Method, Verdict};

/// The most variables the difference may have.
const MAX_VARS: usize = 12;

/// Sum of squares: `proved`, or no verdict.
pub(super) fn squares(interp: &mut Interp<'_>, claim: &Claim<'_>) -> Result<Option<Verdict>, Stop> {
    let c = claim.body;
    let Some((lhs, op, rhs)) = single_comparison(c) else {
        return Ok(None);
    };
    let (pos_side, strict) = match op {
        CompareOp::Ge => (true, false),
        CompareOp::Gt => (true, true),
        CompareOp::Le => (false, false),
        CompareOp::Lt => (false, true),
        CompareOp::Eq | CompareOp::Ne => return Ok(None),
    };
    let premise = Premise::Shaped {
        conds: Vec::new(),
        c,
    };
    let Some(vars) = occurring(claim, &premise, c) else {
        return Ok(None);
    };
    for (slot, _) in &vars {
        let kind = claim
            .var_of(*slot)
            .and_then(|i| claim.vars.get(i))
            .map(|v| v.kind);
        if !matches!(kind, Some(Kind::Nat | Kind::Int | Kind::Number)) {
            return Ok(None);
        }
    }
    let all = claim.slots();
    let ctx = Ctx {
        vars: &vars,
        forbidden: &all,
        lets: true,
        whole: false,
    };
    let (Some(cp), Some(cq)) = (compile(lhs, &ctx, interp), compile(rhs, &ctx, interp)) else {
        return Ok(None);
    };
    let Some(p) = build(&cp, interp.budget())? else {
        return Ok(None);
    };
    let Some(q) = build(&cq, interp.budget())? else {
        return Ok(None);
    };
    let d = if pos_side {
        formula_outcome(p.sub(&q, interp.budget()))?
    } else {
        formula_outcome(q.sub(&p, interp.budget()))?
    };
    let Some(d) = d else {
        return Ok(None);
    };
    let syms: Vec<_> = d.symbols().into_iter().collect();
    let n = syms.len();
    if n > MAX_VARS {
        return Ok(None);
    }
    let half = Rat::one()
        .checked_div(&Rat::from_i64(2))
        .map_err(|_| super::internal("one half"))?;
    let mut m = vec![vec![Rat::zero(); n + 1]; n + 1];
    let pos = |s| syms.iter().position(|x| x == s);
    for (mono, coef) in d.terms() {
        let (i, j, value) = match mono.vars() {
            [] => (n, n, coef.clone()),
            [(s, 1)] => match pos(s) {
                Some(i) => (i, n, coef * &half),
                None => return Ok(None),
            },
            [(s, 2)] => match pos(s) {
                Some(i) => (i, i, coef.clone()),
                None => return Ok(None),
            },
            [(s, 1), (t, 1)] => match (pos(s), pos(t)) {
                (Some(i), Some(j)) => (i, j, coef * &half),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        if let Some(x) = m.get_mut(i).and_then(|r| r.get_mut(j)) {
            *x = value.clone();
        }
        if let Some(x) = m.get_mut(j).and_then(|r| r.get_mut(i)) {
            *x = value;
        }
    }
    Ok(semidefinite(&mut m, strict, interp)?.then_some(Verdict::Proved(Method::Squares)))
}

/// Whether the symmetric matrix `m` is positive semidefinite (definite when
/// `strict`), by elimination over exact fractions, one step per entry
/// updated. `m` is overwritten.
fn semidefinite(m: &mut [Vec<Rat>], strict: bool, interp: &mut Interp<'_>) -> Result<bool, Stop> {
    let size = m.len();
    for k in 0..size {
        let pivot = m.get(k).and_then(|r| r.get(k)).cloned().unwrap_or_default();
        if pivot.is_negative() {
            return Ok(false);
        }
        if pivot.is_zero() {
            if strict {
                return Ok(false);
            }
            let row_zero = m
                .get(k)
                .is_some_and(|r| r.iter().skip(k + 1).all(Rat::is_zero));
            if !row_zero {
                return Ok(false);
            }
            continue;
        }
        let row: Vec<Rat> = m.get(k).cloned().unwrap_or_default();
        for i in (k + 1)..size {
            let factor = match row.get(i).map(|x| x.checked_div(&pivot)) {
                Some(Ok(f)) => f,
                _ => return Ok(false),
            };
            if factor.is_zero() {
                continue;
            }
            if let Some(r) = m.get_mut(i) {
                for j in (k + 1)..size {
                    interp
                        .budget()
                        .charge(crate::budget::steps::PROVE_TERM)
                        .map_err(|e| Stop::Budget(e, None))?;
                    if let (Some(x), Some(y)) = (r.get_mut(j), row.get(j)) {
                        *x = &*x - &(&factor * y);
                    }
                }
            }
        }
    }
    Ok(true)
}

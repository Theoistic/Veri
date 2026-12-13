//! 3. Polynomial identity (implementation guide section 6.8).
//!
//! The closed shape: the claim is `all …: C` or `all …: H implies C` with
//! conditions on remainders (`premise.rs`), each on a variable that occurs in
//! `C`, and `C` is `A = B` with `A` and `B` polynomial expressions in the
//! claim's variables. The canonical forms of `A` and `B` are compared; equal
//! forms give `proved`. The method never gives `refuted`. It proves `C`
//! alone, which is enough: a claim that holds for every value holds for the
//! values that meet `H`. Variables that do not occur in `C` are ignored.
//!
//! Decision where the guide leaves a case open: a variable that occurs in
//! `C` must take numbers (its values are `Nat`, `Int` or `Number`); a
//! variable over a list of quantities, say, puts the claim outside the shape.

use crate::check::Slot;
use crate::eval::{Interp, Stop};
use crate::formula::Symbol;
use crate::syntax::ast::CompareOp;
use crate::types::Type;

use super::premise::Premise;
use super::shape::{Ctx, build, compile, reads, single_comparison, symbol_of};
use super::{Claim, Method, Verdict};

/// The variables of the claim that occur in `c`, each with its symbol;
/// `None` when the conditions name a variable that does not occur in `c`,
/// or when a variable that occurs does not take numbers.
pub(super) fn occurring(
    claim: &Claim<'_>,
    premise: &Premise<'_>,
    c: &crate::check::CheckedExpr,
) -> Option<Vec<(Slot, Symbol)>> {
    if let Premise::Shaped { conds, .. } = premise {
        for cond in conds {
            let var = claim.vars.get(cond.var)?;
            if !reads(c, var.slot) {
                return None;
            }
        }
    }
    let mut out = Vec::new();
    for v in &claim.vars {
        if reads(c, v.slot) {
            if !matches!(v.item, Type::Nat | Type::Int | Type::Number) {
                return None;
            }
            out.push((v.slot, symbol_of(v.slot)));
        }
    }
    Some(out)
}

/// Polynomial identity: `proved`, or no verdict.
pub(super) fn identity(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
    premise: &Premise<'_>,
) -> Result<Option<Verdict>, Stop> {
    let Premise::Shaped { c, .. } = premise else {
        return Ok(None);
    };
    let Some((a, CompareOp::Eq, b)) = single_comparison(c) else {
        return Ok(None);
    };
    let Some(vars) = occurring(claim, premise, c) else {
        return Ok(None);
    };
    let all = claim.slots();
    let ctx = Ctx {
        vars: &vars,
        forbidden: &all,
        lets: true,
        whole: false,
    };
    let (Some(ca), Some(cb)) = (compile(a, &ctx, interp), compile(b, &ctx, interp)) else {
        return Ok(None);
    };
    let Some(pa) = build(&ca, interp.budget())? else {
        return Ok(None);
    };
    let Some(pb) = build(&cb, interp.budget())? else {
        return Ok(None);
    };
    Ok((pa == pb).then_some(Verdict::Proved(Method::PolynomialIdentity)))
}

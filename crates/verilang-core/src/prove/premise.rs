//! Conditions on remainders (implementation guide section 6.8).
//!
//! A claim is `all …: C`, or `all …: H implies C` where `H` is one condition
//! `v mod h = r`, or several joined by `and`, each on a different variable
//! over `Nat` or `Int`, with `h` a whole-number literal from 2 to 1000 and
//! `r` a whole-number literal from 0 to `h - 1`. This reads `H` and records,
//! for each such variable, the remainder `r` it leaves on division by `h`.
//! Any other use of `implies` before `C`, and any other condition, is
//! outside the closed shapes ([`Premise::Outside`]).
//!
//! The form is matched exactly as written: `v mod h = r`, the variable on
//! the left of `mod` and the remainder on the right of `=`. `r` may be
//! written `-0` (a whole-number literal, implementation guide section 5.3,
//! whose value is in range).

use crate::check::{CheckedExpr, CheckedKind};
use crate::syntax::ast::{BinaryOp, CompareOp};

use super::shape::{signed_whole_literal, whole_literal};
use super::{Claim, Kind};

/// One condition `v mod h = r`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Cond {
    /// The variable, by its position in the claim.
    pub(super) var: usize,
    /// The modulus, from 2 to 1000.
    pub(super) h: u32,
    /// The remainder, from 0 to `h - 1`.
    pub(super) r: u32,
}

/// What stands before the comparison `C`.
#[derive(Clone, Debug)]
pub(super) enum Premise<'e> {
    /// The claim is `all …: C`, with these conditions before it (none when
    /// the claim has no `implies`).
    Shaped {
        /// The conditions, in written order.
        conds: Vec<Cond>,
        /// The comparison `C`.
        c: &'e CheckedExpr,
    },
    /// Some other use of `implies`, or another condition before it.
    Outside,
}

impl Premise<'_> {
    /// The condition on variable `i`, if there is one.
    pub(super) fn cond_on(&self, i: usize) -> Option<Cond> {
        match self {
            Premise::Shaped { conds, .. } => conds.iter().find(|c| c.var == i).copied(),
            Premise::Outside => None,
        }
    }
}

/// Reads the claim's body into its conditions and its comparison.
pub(super) fn read<'e>(claim: &Claim<'e>) -> Premise<'e> {
    let body = claim.body;
    let CheckedKind::Binary {
        op: BinaryOp::Implies,
        lhs,
        rhs,
        ..
    } = &body.kind
    else {
        return Premise::Shaped {
            conds: Vec::new(),
            c: body,
        };
    };
    let mut parts = Vec::new();
    let mut stack = vec![&**lhs];
    while let Some(e) = stack.pop() {
        match &e.kind {
            CheckedKind::Binary {
                op: BinaryOp::And,
                lhs,
                rhs,
                ..
            } => {
                stack.push(rhs);
                stack.push(lhs);
            }
            _ => parts.push(e),
        }
    }
    let mut conds: Vec<Cond> = Vec::with_capacity(parts.len());
    for p in parts {
        let Some(cond) = condition(claim, p) else {
            return Premise::Outside;
        };
        if conds.iter().any(|c| c.var == cond.var) {
            return Premise::Outside;
        }
        conds.push(cond);
    }
    Premise::Shaped { conds, c: rhs }
}

/// One part of `H`: `v mod h = r`, exactly.
fn condition(claim: &Claim<'_>, e: &CheckedExpr) -> Option<Cond> {
    let CheckedKind::Chain { first, links } = &e.kind else {
        return None;
    };
    let [link] = links.as_slice() else {
        return None;
    };
    if link.op != CompareOp::Eq {
        return None;
    }
    let CheckedKind::Binary {
        op: BinaryOp::Mod,
        lhs,
        rhs,
        ..
    } = &first.kind
    else {
        return None;
    };
    let CheckedKind::Local(slot) = &lhs.kind else {
        return None;
    };
    let var = claim.var_of(*slot)?;
    let kind = claim.vars.get(var)?.kind;
    if !matches!(kind, Kind::Nat | Kind::Int) {
        return None;
    }
    let h = whole_literal(rhs)?.to_int()?.to_u64()?;
    if !(2..=1000).contains(&h) {
        return None;
    }
    let r = signed_whole_literal(&link.rhs)?.to_int()?;
    if r.is_negative() {
        return None;
    }
    let r = r.to_u64()?;
    if r >= h {
        return None;
    }
    Some(Cond {
        var,
        h: u32::try_from(h).ok()?,
        r: u32::try_from(r).ok()?,
    })
}

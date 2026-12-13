//! 4. Cases of a remainder (implementation guide section 6.8).
//!
//! The closed shape: the claim is `all …: C` or `all …: H implies C` with
//! conditions on remainders (`premise.rs`); every variable of the claim is
//! over `Nat` or `Int`; `C` is `P mod k = r` or `P mod k = Q mod k`, where
//! `P` and `Q` are whole polynomial expressions in the claim's variables,
//! `k` is a whole-number literal from 2 to 1000 (the same in both remainders)
//! and `r` a whole-number literal.
//!
//! For each variable the method takes the cases `j` from 0 to `L - 1`, where
//! `L` is the least common multiple of `k` and that variable's condition
//! modulus `h`, or `L = k` with no condition, and keeps the cases with
//! `j mod h = r`. `L` must be at most 1000 and the number of combinations
//! must pass the size check of section 6.5, or the method does not apply.
//! It evaluates the whole claim at every combination of kept cases, the
//! first variable outermost; the first false combination gives `refuted`
//! with its values `j`, and all holding gives `proved` with each variable's
//! `L`. This is not one of the symbolic methods: every variable takes cases,
//! whether it occurs in `C` or not, and a condition may be on any of them.
//!
//! Why it is enough: a polynomial with whole coefficients leaves the same
//! remainder modulo `k` when a variable is replaced by a value that differs
//! from it by a multiple of `k`; every whole value differs by a multiple of
//! `L` from exactly one case `j`, which leaves the same remainder on
//! division by `h`; `mod` rounds towards negative infinity, so the same
//! cases cover `Int`.

use std::rc::Rc;

use crate::check::{CheckedExpr, CheckedKind};
use crate::eval::{Interp, Stop};
use crate::num::{Int, Nat};
use crate::syntax::ast::{BinaryOp, CompareOp};
use crate::value::Value;

use super::premise::Premise;
use super::shape::{
    Ctx, compile, signed_whole_literal, single_comparison, symbol_of, whole_literal,
};
use super::{Claim, Kind, Method, Source, Verdict, walk};

/// `x mod k`, with `k` a whole-number literal from 2 to 1000.
fn modulo(e: &CheckedExpr) -> Option<(&CheckedExpr, u64)> {
    let CheckedKind::Binary {
        op: BinaryOp::Mod,
        lhs,
        rhs,
        ..
    } = &e.kind
    else {
        return None;
    };
    let k = whole_literal(rhs)?.to_int()?.to_u64()?;
    (2..=1000).contains(&k).then_some((&**lhs, k))
}

/// The least common multiple of two numbers from 1 to 1000.
fn lcm(a: u64, b: u64) -> u64 {
    let (mut x, mut y) = (a, b);
    while y != 0 {
        let t = x % y;
        x = y;
        y = t;
    }
    match x {
        0 => 0,
        g => (a / g).saturating_mul(b),
    }
}

/// Cases of a remainder: `proved` or `refuted`, or no verdict.
pub(super) fn remainder(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
    premise: &Premise<'_>,
) -> Result<Option<Verdict>, Stop> {
    let Premise::Shaped { c, .. } = premise else {
        return Ok(None);
    };
    let Some((lhs, CompareOp::Eq, rhs)) = single_comparison(c) else {
        return Ok(None);
    };
    let Some((p, k)) = modulo(lhs) else {
        return Ok(None);
    };
    let q = match modulo(rhs) {
        Some((q, k2)) if k2 == k => Some(q),
        Some(_) => return Ok(None),
        None => {
            if signed_whole_literal(rhs).is_none() {
                return Ok(None);
            }
            None
        }
    };
    if claim
        .vars
        .iter()
        .any(|v| !matches!(v.kind, Kind::Nat | Kind::Int))
    {
        return Ok(None);
    }
    let vars: Vec<_> = claim
        .vars
        .iter()
        .map(|v| (v.slot, symbol_of(v.slot)))
        .collect();
    let ctx = Ctx {
        vars: &vars,
        forbidden: &[],
        lets: true,
        whole: true,
    };
    if compile(p, &ctx, interp).is_none() {
        return Ok(None);
    }
    if let Some(q) = q
        && compile(q, &ctx, interp).is_none()
    {
        return Ok(None);
    }
    let mut moduli = Vec::with_capacity(claim.vars.len());
    let mut sources = Vec::with_capacity(claim.vars.len());
    let mut combinations = Nat::one();
    for (i, v) in claim.vars.iter().enumerate() {
        let (l, kept): (u64, Vec<Value>) = match premise.cond_on(i) {
            Some(cond) => {
                let h = u64::from(cond.h);
                let l = lcm(k, h);
                let kept = (0..l.min(1001))
                    .filter(|j| j % h == u64::from(cond.r))
                    .map(|j| Value::Number(Int::from_u64(j).into()))
                    .collect();
                (l, kept)
            }
            None => (
                k,
                (0..k)
                    .map(|j| Value::Number(Int::from_u64(j).into()))
                    .collect(),
            ),
        };
        if l > 1000 {
            return Ok(None);
        }
        let Ok(l32) = u32::try_from(l) else {
            return Ok(None);
        };
        combinations = &combinations * &Nat::from_usize(kept.len());
        moduli.push((v.name.clone(), l32));
        sources.push(Source::Values(Rc::from(kept)));
    }
    let remaining = interp.budget().steps_remaining();
    if combinations > Nat::from_u64(remaining) {
        return Ok(None);
    }
    Ok(Some(match walk(interp, claim, &sources)? {
        Some(case) => Verdict::Refuted(case),
        None => Verdict::Proved(Method::Remainder { cases: moduli }),
    }))
}

#[cfg(test)]
mod tests {
    use super::lcm;

    #[test]
    fn least_common_multiples() {
        assert_eq!(lcm(2, 2), 2);
        assert_eq!(lcm(4, 2), 4);
        assert_eq!(lcm(147, 21), 147);
        assert_eq!(lcm(1000, 3), 3000);
        for a in 1..=60u64 {
            for b in 1..=60u64 {
                let l = (1..=a * b).find(|m| m % a == 0 && m % b == 0).unwrap();
                assert_eq!(lcm(a, b), l, "lcm({a}, {b})");
            }
        }
    }
}

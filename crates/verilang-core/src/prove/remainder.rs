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
//!
//! The route without cases ([`divisible`]) is tried when the cases fail the
//! size check, or could only end at a false case. The second shape
//! ([`widened`]) takes a claim not in the first: atoms on remainders joined
//! by `and`, `or`, `not` and `implies`, every variable over the cases 0 to
//! `L - 1`, `L` the least common multiple of every modulus. Each atom depends
//! only on the values modulo `L`, so the cases cover every value.

use std::rc::Rc;

use crate::check::{CheckedExpr, CheckedKind};
use crate::eval::{Interp, Stop};
use crate::formula::Poly;
use crate::num::{Int, Nat, Rat};
use crate::syntax::ast::{BinaryOp, CompareOp, Ident, UnaryOp};
use crate::value::Value;

use super::premise::Premise;
use super::shape::{
    Ctx, build, compile, formula_outcome, signed_whole_literal, single_comparison, symbol_of,
    whole_literal,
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

/// The comparison `C` of the first shape: `P mod k = r` (`q` none) or
/// `P mod k = Q mod k`.
struct First<'e> {
    p: &'e CheckedExpr,
    q: Option<&'e CheckedExpr>,
    r: Option<Rat>,
    k: u64,
}

/// `C` read in the first shape, when it is.
fn first_shape<'e>(c: &'e CheckedExpr) -> Option<First<'e>> {
    let (lhs, CompareOp::Eq, rhs) = single_comparison(c)? else {
        return None;
    };
    let (p, k) = modulo(lhs)?;
    match modulo(rhs) {
        Some((q, k2)) if k2 == k => Some(First {
            p,
            q: Some(q),
            r: None,
            k,
        }),
        Some(_) => None,
        None => Some(First {
            p,
            q: None,
            r: Some(signed_whole_literal(rhs)?),
            k,
        }),
    }
}

/// The steps that evaluating `e` as a condition always takes, at least:
/// one per node evaluated whatever the values (`and`, `or` and `implies`
/// may stop after their left side; a chain after its first link).
fn least_steps(e: &CheckedExpr) -> u64 {
    match &e.kind {
        CheckedKind::Binary {
            op: BinaryOp::And | BinaryOp::Or | BinaryOp::Implies,
            lhs,
            ..
        } => least_steps(lhs).saturating_add(1),
        CheckedKind::Chain { first, links } => {
            let mut n = nodes(first).saturating_add(1);
            if let Some(l) = links.first() {
                n = n.saturating_add(nodes(&l.rhs));
            }
            n
        }
        _ => 1,
    }
}

/// The nodes of `e` that evaluating it always evaluates: below names,
/// numbers, `-` and arithmetic operators, whose operands are always
/// evaluated; any other node counts once.
fn nodes(e: &CheckedExpr) -> u64 {
    let mut n = 0u64;
    let mut stack = vec![e];
    while let Some(x) = stack.pop() {
        n = n.saturating_add(1);
        match &x.kind {
            CheckedKind::Unary {
                op: UnaryOp::Neg,
                arg,
                ..
            } => stack.push(arg),
            CheckedKind::Binary {
                op: BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div,
                lhs,
                rhs,
                ..
            }
            | CheckedKind::Binary {
                op: BinaryOp::Pow | BinaryOp::IntDiv | BinaryOp::Mod,
                lhs,
                rhs,
                ..
            } => {
                stack.push(lhs);
                stack.push(rhs);
            }
            _ => {}
        }
    }
    n
}

/// Cases of a remainder: `proved` or `refuted`, or no verdict.
pub(super) fn remainder(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
    premise: &Premise<'_>,
) -> Result<Option<Verdict>, Stop> {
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
    let first = match premise {
        Premise::Shaped { c, .. } => first_shape(c),
        Premise::Outside => None,
    };
    let Some(first) = first else {
        return widened(interp, claim, &ctx);
    };
    if compile(first.p, &ctx, interp).is_none() {
        return Ok(None);
    }
    if let Some(q) = first.q
        && compile(q, &ctx, interp).is_none()
    {
        return Ok(None);
    }
    let Some((moduli, sources, combinations)) = first_cases(claim, premise, first.k) else {
        return Ok(None);
    };
    let remaining = interp.budget().steps_remaining();
    if combinations > Nat::from_u64(remaining) {
        return divisible(interp, &first, &ctx);
    }
    // When every case holding would need more steps than remain (one for the
    // last value given, and what evaluating the claim always takes), the
    // cases could only end by a false one: the route without cases comes
    // first, and proves only a claim with none.
    let least = Nat::from_u64(least_steps(claim.body).saturating_add(1));
    if &combinations * &least > Nat::from_u64(remaining)
        && let Some(v) = divisible(interp, &first, &ctx)?
    {
        return Ok(Some(v));
    }
    Ok(Some(match walk(interp, claim, &sources)? {
        Some(case) => Verdict::Refuted(case),
        None => Verdict::Proved(Method::Remainder { cases: moduli }),
    }))
}

/// The cases of the first shape: each variable with its `L`, its kept
/// cases, and the number of combinations; `None` when an `L` passes 1000.
#[allow(clippy::type_complexity)]
fn first_cases(
    claim: &Claim<'_>,
    premise: &Premise<'_>,
    k: u64,
) -> Option<(Vec<(Ident, u32)>, Vec<Source>, Nat)> {
    let mut moduli = Vec::with_capacity(claim.vars.len());
    let mut sources = Vec::with_capacity(claim.vars.len());
    let mut combinations = Nat::one();
    for v in claim
        .vars
        .iter()
        .enumerate()
        .map(|(i, v)| (premise.cond_on(i), v))
    {
        let (cond, v) = v;
        let (l, kept): (u64, Vec<Value>) = match cond {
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
            return None;
        }
        let l32 = u32::try_from(l).ok()?;
        combinations = &combinations * &Nat::from_usize(kept.len());
        moduli.push((v.name.clone(), l32));
        sources.push(Source::Values(Rc::from(kept)));
    }
    Some((moduli, sources, combinations))
}

/// The route without cases, for the first shape: `C` holds for every whole
/// value when every coefficient of `P - Q` in canonical form, or of `P - r`
/// with `r` from 0 to `k - 1`, is a multiple of `k` (`P` and `Q` then leave
/// the same remainder). `proved by coefficients divisible by k`, or no
/// verdict.
fn divisible(
    interp: &mut Interp<'_>,
    first: &First<'_>,
    ctx: &Ctx<'_>,
) -> Result<Option<Verdict>, Stop> {
    let k = Rat::from_u64(first.k);
    let Some(cp) = compile(first.p, ctx, interp) else {
        return Ok(None);
    };
    let Some(p) = build(&cp, interp.budget())? else {
        return Ok(None);
    };
    let q = match (first.q, &first.r) {
        (Some(q), _) => {
            let Some(cq) = compile(q, ctx, interp) else {
                return Ok(None);
            };
            let Some(q) = build(&cq, interp.budget())? else {
                return Ok(None);
            };
            q
        }
        (None, Some(r)) => {
            if r.is_negative() || *r >= k {
                return Ok(None);
            }
            Poly::constant(r.clone())
        }
        (None, None) => return Ok(None),
    };
    let Some(d) = formula_outcome(p.sub(&q, interp.budget()))? else {
        return Ok(None);
    };
    let all = d
        .terms()
        .all(|(_, c)| c.is_whole() && c.mod_floor(&k).is_ok_and(|m| m.is_zero()));
    Ok(all.then(|| {
        Verdict::Proved(Method::Divisible {
            modulus: u32::try_from(first.k).unwrap_or(u32::MAX),
        })
    }))
}

/// One atom of the second shape: `P mod k = r`, `P mod k != r`,
/// `P mod k = Q mod k` or `P mod k != Q mod k`, or `r = P mod k` or
/// `r != P mod k`; its modulus.
fn atom(e: &CheckedExpr, ctx: &Ctx<'_>, interp: &Interp<'_>) -> Option<u64> {
    let (lhs, op, rhs) = single_comparison(e)?;
    if !matches!(op, CompareOp::Eq | CompareOp::Ne) {
        return None;
    }
    // `r = P mod k` is read as `P mod k = r`.
    let (lhs, rhs) = if modulo(lhs).is_none() {
        (rhs, lhs)
    } else {
        (lhs, rhs)
    };
    let (p, k) = modulo(lhs)?;
    compile(p, ctx, interp)?;
    match modulo(rhs) {
        Some((q, k2)) if k2 == k => {
            compile(q, ctx, interp)?;
        }
        Some(_) => return None,
        None => {
            signed_whole_literal(rhs)?;
        }
    }
    Some(k)
}

/// The second shape: the whole condition is built from atoms joined by
/// `and`, `or`, `not` and `implies`; `L` is the least common multiple of
/// every modulus, at most 1000, and every variable takes the cases 0 to
/// `L - 1`.
fn widened(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
    ctx: &Ctx<'_>,
) -> Result<Option<Verdict>, Stop> {
    let mut l = 1u64;
    let mut stack = vec![claim.body];
    while let Some(e) = stack.pop() {
        match &e.kind {
            CheckedKind::Binary {
                op: BinaryOp::And | BinaryOp::Or | BinaryOp::Implies,
                lhs,
                rhs,
                ..
            } => {
                stack.push(rhs);
                stack.push(lhs);
            }
            CheckedKind::Unary {
                op: UnaryOp::Not,
                arg,
                ..
            } => stack.push(arg),
            _ => {
                let Some(k) = atom(e, ctx, interp) else {
                    return Ok(None);
                };
                l = lcm(l, k);
                if l > 1000 {
                    return Ok(None);
                }
            }
        }
    }
    let Ok(l32) = u32::try_from(l) else {
        return Ok(None);
    };
    let cases: Rc<[Value]> = (0..l)
        .map(|j| Value::Number(Int::from_u64(j).into()))
        .collect();
    let mut combinations = Nat::one();
    for _ in &claim.vars {
        combinations = &combinations * &Nat::from_u64(l);
    }
    if combinations > Nat::from_u64(interp.budget().steps_remaining()) {
        return Ok(None);
    }
    let sources = vec![Source::Values(cases); claim.vars.len()];
    let moduli = claim.vars.iter().map(|v| (v.name.clone(), l32)).collect();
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

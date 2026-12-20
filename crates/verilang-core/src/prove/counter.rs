//! 1. Counterexample search (implementation guide section 6.8).
//!
//! Always applies. Tries small values in this order: `Nat` 0, 1, 2, … 20;
//! `Int` 0, 1, -1, 2, -2, … 10, -10; `Number` 0, 0.5, -0.5, 1, -1, 1.5,
//! -1.5, … 10, -10; finite domains in their own order. With several
//! variables it tries all combinations, the first variable changing slowest.
//! The first combination at which the whole claim is false gives `refuted`.
//!
//! The search uses at most a tenth of the step budget, `Limits::steps / 10`,
//! counted from where it starts, and stops earlier when only a hundredth of
//! the step limit is left: when that share is used, it stops and the next
//! method is tried. It runs against a meter whose step limit is the share's
//! end; every other budget is the run's own.
//!
//! [`search_literals`], the second part, runs after every other method (so
//! that no claim another method settles changes its verdict) within what
//! the first part left of the tenth.

use std::rc::Rc;

use crate::budget::BudgetError;
use crate::check::{CheckedExpr, CheckedKind};
use crate::eval::{Interp, Stop};
use crate::num::{Int, Rat};
use crate::syntax::ast::UnaryOp;
use crate::value::Value;

use super::shape::whole_literal;
use super::{Case, Claim, Kind, Source, Verdict, check_at, walk, within};

/// The values tried for `Nat`: 0 to 20.
pub(super) fn nat_values() -> Vec<Value> {
    (0..=20).map(Value::int).collect()
}

/// The values tried for `Int`: 0, 1, -1, … 10, -10.
pub(super) fn int_values() -> Vec<Value> {
    let mut out = vec![Value::int(0)];
    for k in 1..=10 {
        out.push(Value::int(k));
        out.push(Value::int(-k));
    }
    out
}

/// The values tried for `Number`: 0, 0.5, -0.5, 1, -1, … 10, -10.
pub(super) fn number_values() -> Vec<Value> {
    let mut out = vec![Value::int(0)];
    for k in 1..=20i64 {
        if let Ok(half) = Rat::new(Int::from_i64(k), Int::from_i64(2)) {
            out.push(Value::Number(half.clone()));
            out.push(Value::Number(half.neg()));
        }
    }
    out
}

/// The counterexample search: `refuted` with the first false combination,
/// or no verdict; with the steps it used, for [`search_literals`].
pub(super) fn search(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
) -> Result<(Option<Verdict>, u64), Stop> {
    let nat: Rc<[Value]> = nat_values().into();
    let int: Rc<[Value]> = int_values().into();
    let number: Rc<[Value]> = number_values().into();
    let mut sources = Vec::with_capacity(claim.vars.len());
    for v in &claim.vars {
        sources.push(match v.kind {
            Kind::Nat => Source::Values(nat.clone()),
            Kind::Int => Source::Values(int.clone()),
            Kind::Number => Source::Values(number.clone()),
            Kind::Finite => Source::Domain,
            Kind::Other => return Ok((None, 0)),
        });
    }
    let before = interp.budget().steps_used();
    let end = before
        .saturating_add(interp.budget().limits().steps / 10)
        .min(super::method_end(interp));
    let found = within(interp, end, |interp| walk(interp, claim, &sources))?;
    let spent = interp.budget().steps_used().saturating_sub(before);
    Ok((found.flatten().map(Verdict::Refuted), spent))
}

/// The whole-number literals of `e` in ascending order, each once: a
/// `NUMBER` spelled with digits only, or `-` before one, read with its sign.
fn literals(e: &CheckedExpr) -> Vec<Rat> {
    let mut out: Vec<Rat> = Vec::new();
    let mut stack = vec![e];
    while let Some(x) = stack.pop() {
        let found = match &x.kind {
            CheckedKind::Unary {
                op: UnaryOp::Neg,
                arg,
                ..
            } => whole_literal(arg).map(Rat::neg),
            _ => whole_literal(x).cloned(),
        };
        if let Some(v) = found {
            if !out.contains(&v) {
                out.push(v);
            }
            continue;
        }
        let mut children = Vec::new();
        x.for_each_child(&mut |c| children.push(c));
        stack.extend(children.into_iter().rev());
    }
    out.sort();
    out
}

/// The second part of the counterexample search, tried after every other
/// method: when every variable is over `Nat`, `Int` or `Number`, each also
/// takes the values `L - 1`, `L` and `L + 1` for each whole-number literal
/// `L` of the condition, in ascending order, that lie in its domain and are
/// not among its small values. The combinations of small and added values,
/// the first variable changing slowest, are tried, skipping those of small
/// values only (tried before). The first at which the whole claim is false
/// gives `refuted`. Within what is left of the search's tenth of the step
/// budget, `spent` being what the first part used. Calls nested too deep or
/// a number too large at an added value end the search without a verdict
/// (decision: these limits, like the steps, bound the search).
pub(super) fn search_literals(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
    spent: u64,
) -> Result<Option<Verdict>, Stop> {
    let lits = literals(claim.body);
    let mut lists: Vec<(Vec<Value>, usize)> = Vec::with_capacity(claim.vars.len());
    let mut added = false;
    for v in &claim.vars {
        let small = match v.kind {
            Kind::Nat => nat_values(),
            Kind::Int => int_values(),
            Kind::Number => number_values(),
            Kind::Finite | Kind::Other => return Ok(None),
        };
        let n = small.len();
        let mut all = small;
        for l in &lits {
            for d in [-1i64, 0, 1] {
                let x = l + &Rat::from_i64(d);
                if v.kind == Kind::Nat && x.is_negative() {
                    continue;
                }
                let x = Value::Number(x);
                if !all.contains(&x) {
                    all.push(x);
                    added = true;
                }
            }
        }
        lists.push((all, n));
    }
    if !added {
        return Ok(None);
    }
    let limit = interp.budget().limits().steps;
    let Some(left) = (limit / 10).checked_sub(spent) else {
        return Ok(None);
    };
    let end = interp
        .budget()
        .steps_used()
        .saturating_add(left)
        .min(super::method_end(interp));
    let found = within(interp, end, |interp| -> Result<Option<Case>, Stop> {
        let depth = interp.progress_depth();
        match combinations(interp, claim, &lists) {
            Err(Stop::Budget(BudgetError::Depth | BudgetError::Stack | BudgetError::Digits, _)) => {
                interp.truncate_progress(depth);
                Ok(None)
            }
            other => other,
        }
    })?;
    Ok(found.flatten().map(Verdict::Refuted))
}

/// Every combination of `lists` with an added value, in order; the first
/// at which the whole claim is false.
fn combinations(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
    lists: &[(Vec<Value>, usize)],
) -> Result<Option<Case>, Stop> {
    let mut idx = vec![0usize; lists.len()];
    loop {
        if idx.iter().zip(lists).any(|(i, (_, n))| i >= n) {
            let given: Vec<Option<Value>> = idx
                .iter()
                .zip(lists)
                .map(|(i, (l, _))| l.get(*i).cloned())
                .collect();
            if let Some(case) = check_at(interp, claim, &given)? {
                return Ok(Some(case));
            }
        }
        // The next combination, the last variable changing fastest.
        let mut k = idx.len();
        loop {
            let Some(j) = k.checked_sub(1) else {
                return Ok(None);
            };
            k = j;
            let len = lists.get(j).map_or(0, |(l, _)| l.len());
            if let Some(i) = idx.get_mut(j) {
                *i = i.saturating_add(1);
                if *i < len {
                    break;
                }
                *i = 0;
            }
        }
    }
}

//! 1. Counterexample search (implementation guide section 6.8).
//!
//! Always applies. Tries small values in this order: `Nat` 0, 1, 2, … 20;
//! `Int` 0, 1, -1, 2, -2, … 10, -10; `Number` 0, 0.5, -0.5, 1, -1, 1.5,
//! -1.5, … 10, -10; finite domains in their own order. With several
//! variables it tries all combinations, the first variable changing slowest.
//! The first combination at which the whole claim is false gives `refuted`.
//!
//! The search uses at most a tenth of the step budget, `Limits::steps / 10`,
//! counted from where it starts: when that share is used, it stops and the
//! next method is tried. It runs against a meter whose step limit is the
//! share's end; every other budget is the run's own. When the share would
//! reach past the run's limit, the run's limit binds and running out is
//! `out_of_steps`, as for any statement.

use std::rc::Rc;

use crate::budget::{Budget, BudgetError, Limits};
use crate::eval::{Interp, Stop};
use crate::num::{Int, Rat};
use crate::value::Value;

use super::{Claim, Kind, Source, Verdict, walk};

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
/// or no verdict.
pub(super) fn search(interp: &mut Interp<'_>, claim: &Claim<'_>) -> Result<Option<Verdict>, Stop> {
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
            Kind::Other => return Ok(None),
        });
    }
    let depth = interp.progress_depth();
    match within_share(interp, |interp| walk(interp, claim, &sources))? {
        Some(Some(case)) => Ok(Some(Verdict::Refuted(case))),
        Some(None) => Ok(None),
        None => {
            // The share is used: the forms the claim opened are closed.
            interp.truncate_progress(depth);
            Ok(None)
        }
    }
}

/// A meter with `limits` that has used what is given.
fn replay(limits: Limits, steps: u64, memory: u64, tool_calls: u32, depth: u32) -> Budget {
    let mut b = Budget::new(limits);
    // Each count is within its limit, so none of these is refused.
    let _ = b.charge(steps);
    let _ = b.charge_memory(memory);
    for _ in 0..tool_calls {
        let _ = b.count_tool_call();
    }
    for _ in 0..depth {
        let _ = b.enter();
    }
    b
}

/// Runs `f` within a tenth of the step budget: `Some` with its result, or
/// `None` when the share was used up first. Any other stop is passed on.
fn within_share<'p, T>(
    interp: &mut Interp<'p>,
    f: impl FnOnce(&mut Interp<'p>) -> Result<T, Stop>,
) -> Result<Option<T>, Stop> {
    let b = interp.budget();
    let limits = *b.limits();
    let used = b.steps_used();
    let end = used.saturating_add(limits.steps / 10);
    if end >= limits.steps {
        // The run's own limit comes first.
        return f(interp).map(Some);
    }
    let share = Limits {
        steps: end,
        ..limits
    };
    let sub = replay(share, used, b.memory_used(), b.tool_calls_used(), b.depth());
    *interp.budget() = sub;
    let result = f(interp);
    let after = interp.budget().clone();
    *interp.budget() = replay(
        limits,
        after.steps_used().min(end),
        after.memory_used(),
        after.tool_calls_used(),
        after.depth(),
    );
    match result {
        Ok(v) => Ok(Some(v)),
        Err(Stop::Budget(BudgetError::Steps, _)) => Ok(None),
        Err(e) => Err(e),
    }
}

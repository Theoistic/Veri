//! `search … lowest`: the ordered search.
//!
//! Implementation guide section 6.7, "`search … lowest`". The queue is a
//! `BTreeSet` of (value, index in the seen-set): values in the language's
//! order (`Value`'s `Ord`, which agrees with it wherever it is defined, so
//! `1 km` and `1000 m` tie), ties by the order the states were found, which
//! is their index in the seen-set. The seen-set and parent map are those of
//! the plain search ([`super::bfs::Seen`]).
//!
//! Costs (section 6.5): each state taken from the queue costs one step, plus
//! its goal test, its moves and the expression after `lowest` for each next
//! state; each state put in the seen-set costs 16 bytes for its parent link.
//! Each state taken is a round, as in the plain search (`bfs.rs`), which
//! keeps the new states and their values in the queue.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use super::bfs::{Seen, keep, moves_of};
use crate::check::{CheckedExpr, Search};
use crate::eval::{Interp, Progress, Stop};
use crate::evidence::{Evidence, SearchOutcome};
use crate::formula::FormulaError;
use crate::library::scaled;
use crate::num::Nat;
use crate::syntax::{Diagnostic, ErrorKind};
use crate::types::Type;
use crate::value::{Value, compare};

/// The parts of the `invalid_argument` message of output.md section 5:
/// `lowest needs a value that never goes down along a move, found … after …`.
const LOWEST_WHAT: &str = "lowest";
const LOWEST_NEEDS: &str = "a value that never goes down along a move";

/// The `search … lowest` `s`, the form of `expr`, with `lowest` the
/// expression after `lowest`: the states on the path to the first state
/// taken from the queue that meets the goal, or `[]` when no sequence
/// exists; with the evidence of everything evaluated and the form's own
/// `exhaustive` identity.
pub(super) fn cheapest(
    interp: &mut Interp<'_>,
    expr: &CheckedExpr,
    s: &Search,
    lowest: &CheckedExpr,
) -> Result<(Value, Evidence), Stop> {
    let form = interp.next_form_id();
    // Decision: as in the plain search, the progress starts before the
    // start state is evaluated.
    interp.push_progress(Progress::Search { states: 0 });
    let (start, mut ev) = interp.eval_expr(&s.start)?;
    interp.set_slot(s.state.slot, start.clone())?;
    let (start_value, lev) = interp.eval_expr(lowest)?;
    ev.combine(&lev);
    let mut seen = Seen::new();
    let mut queue: BTreeSet<(Value, usize)> = BTreeSet::new();
    if let Some(i) = seen.insert(interp, &start, None)? {
        queue.insert((start_value, i));
    }
    while let Some((value, at)) = queue.pop_first() {
        let m = interp.mark();
        let weight = ev.weight();
        let state = seen.state(at)?.clone();
        interp.bump_progress();
        interp.charge_case()?;
        interp.set_slot(s.state.slot, state)?;
        let (hit, gev) = interp.truth_of(&s.goal)?;
        ev.combine(&gev);
        if hit {
            let path = seen.path(at)?;
            interp.clear_slot(s.state.slot);
            interp.pop_progress();
            let ev = ev.combined(&Evidence::exhaustive_search(form, SearchOutcome::Lowest));
            return Ok((path, ev));
        }
        let (moves, mev) = interp.eval_expr(&s.moves)?;
        ev.combine(&mev);
        let mut kept = 0u64;
        let key_bytes = seen.key_bytes();
        for item in moves_of(moves)?.iter() {
            // Every next state's value is computed and compared, a state
            // seen before included: the rule is on every move.
            interp.set_slot(s.state.slot, item.clone())?;
            let (next_value, nev) = interp.eval_expr(lowest)?;
            ev.combine(&nev);
            if order(interp, lowest, &next_value, &value)? == Ordering::Less {
                let types = interp.types();
                let found = format!(
                    "{} after {}",
                    next_value.answer_text(types),
                    value.answer_text(types)
                );
                let d = Diagnostic::at(
                    ErrorKind::InvalidArgument,
                    expr.span,
                    &[LOWEST_WHAT, LOWEST_NEEDS, &found],
                );
                return Err(interp.fail(d));
            }
            let held = seen.held();
            let new = seen.insert(interp, item, Some(at))?;
            if new.is_some() || seen.held() != held {
                kept = kept.saturating_add(keep(interp, m, kept, item));
            }
            if let Some(i) = new {
                // The queue keeps the state's value too.
                kept = kept.saturating_add(keep(interp, m, kept, &next_value));
                queue.insert((next_value, i));
            }
        }
        // The last next state is dead with the moves.
        interp.clear_slot(s.state.slot);
        let keys = seen.key_bytes().saturating_sub(key_bytes);
        let gained = ev.weight().saturating_sub(weight);
        interp.release(m, kept.saturating_add(keys).saturating_add(gained))?;
    }
    interp.clear_slot(s.state.slot);
    interp.pop_progress();
    let outcome = SearchOutcome::NoSequence(Nat::from_usize(seen.len()));
    Ok((
        Value::list(Vec::new()),
        ev.combined(&Evidence::exhaustive_search(form, outcome)),
    ))
}

/// The language's order between two values of the expression after
/// `lowest`, charged as a comparison of numbers is (section 6.5; quantities
/// by their sizes in base units, as the evaluator charges `<`). Values with
/// no exact order are refused at `lowest` as `sort` refuses them: a
/// quantity whose constant is a formula is `no_exact_root` (`pi * 1 m has no
/// exact value`), any other value, such as a formula, `not_comparable`
/// (`values of type Formula cannot be compared`), as `sort([pi, 3])` is.
fn order(
    interp: &mut Interp<'_>,
    lowest: &CheckedExpr,
    a: &Value,
    b: &Value,
) -> Result<Ordering, Stop> {
    let charged = match (a, b) {
        (Value::Number(x), Value::Number(y)) | (Value::Time(x), Value::Time(y)) => {
            interp.budget().charge_add_like(&[x, y])
        }
        (Value::Quantity(x), Value::Quantity(y)) => interp
            .budget()
            .charge_add_like(&[x.base_value(), y.base_value()]),
        _ => Ok(()),
    };
    charged.map_err(|e| Stop::Budget(e, None))?;
    if let Some(o) = compare(a, b) {
        return Ok(o);
    }
    let inexact = [a, b].into_iter().find_map(|v| match v {
        Value::Scaled(s) if !scaled::orders_exactly(s) => Some(s.to_string()),
        _ => None,
    });
    Err(match inexact {
        Some(shown) => interp.formula_stop(FormulaError::NoExactRoot, lowest.span, &shown),
        None => {
            // A formula's type as the checker writes it, whatever the type
            // of the expression (a `Number` may hold `pi`).
            let formula = [a, b].iter().any(|v| matches!(v, Value::Formula(_)));
            let ty = if formula { &Type::Formula } else { &lowest.ty };
            let w = ty.written(interp.types());
            interp.fail(Diagnostic::at(ErrorKind::NotComparable, lowest.span, &[&w]))
        }
    })
}

#[cfg(test)]
#[path = "cheapest_tests.rs"]
mod tests;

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

use std::cmp::Ordering;
use std::collections::BTreeSet;

use super::bfs::{Seen, internal, moves_of};
use crate::check::{CheckedExpr, Search};
use crate::eval::{Interp, Progress, Stop};
use crate::evidence::{Evidence, SearchOutcome};
use crate::num::Nat;
use crate::syntax::{Diagnostic, ErrorKind};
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
        let state = seen.state(at)?.clone();
        interp.bump_progress();
        interp.charge_case()?;
        interp.set_slot(s.state.slot, state)?;
        let (hit, gev) = interp.truth_of(&s.goal)?;
        ev.combine(&gev);
        if hit {
            let path = seen.path(at)?;
            interp.pop_progress();
            let ev = ev.combined(&Evidence::exhaustive_search(form, SearchOutcome::Lowest));
            return Ok((path, ev));
        }
        let (moves, mev) = interp.eval_expr(&s.moves)?;
        ev.combine(&mev);
        for item in moves_of(moves)?.iter() {
            // Every next state's value is computed and compared, a state
            // seen before included: the rule is on every move.
            interp.set_slot(s.state.slot, item.clone())?;
            let (next_value, nev) = interp.eval_expr(lowest)?;
            ev.combine(&nev);
            if order(interp, &next_value, &value)? == Ordering::Less {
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
            if let Some(i) = seen.insert(interp, item, Some(at))? {
                queue.insert((next_value, i));
            }
        }
    }
    interp.pop_progress();
    let outcome = SearchOutcome::NoSequence(Nat::from_usize(seen.len()));
    Ok((
        Value::list(Vec::new()),
        ev.combined(&Evidence::exhaustive_search(form, outcome)),
    ))
}

/// The language's order between two values of the expression after
/// `lowest`, charged as a comparison of numbers is (section 6.5; quantities
/// by their sizes in base units, as the evaluator charges `<`).
fn order(interp: &mut Interp<'_>, a: &Value, b: &Value) -> Result<Ordering, Stop> {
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
    compare(a, b).ok_or_else(|| internal("an order between two types after lowest"))
}

#[cfg(test)]
#[path = "cheapest_tests.rs"]
mod tests;

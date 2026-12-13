//! `search`: fewest moves.
//!
//! Breadth-first (implementation guide section 6.7, "`search`"). The states
//! seen are kept in the order they were found, each with the index of the
//! state it came from; in a breadth-first search that order is also the
//! frontier's, so the frontier is the part of that list not yet taken. The
//! seen-set is keyed by the state's full printed form (section 6.3), so
//! `(d: 1 km)` and `(d: 1000 m)` are two states.
//!
//! Costs (section 6.5): each state taken from the frontier costs one step,
//! plus whatever its goal test and its moves cost to evaluate; each state put
//! in the seen-set costs 16 bytes for its parent link (the state itself was
//! charged when the start or the moves expression built it).

use crate::budget::memory;
use crate::check::Search;
use crate::eval::{Interp, Progress, Stop};
use crate::evidence::{Evidence, SearchOutcome};
use crate::fixed_hash::FixedHashMap;
use crate::num::Nat;
use crate::syntax::{Diagnostic, ErrorKind};
use crate::value::Value;

/// An internal error: a bug in the interpreter, with what went wrong.
pub(super) fn internal(what: &str) -> Stop {
    let mut d = Diagnostic::nowhere(ErrorKind::Internal, &[]).hint(0, &[]);
    d.message = format!("{}: {what}", d.message);
    Stop::Error(Box::new(d))
}

/// The seen-set and parent map that the plain and the ordered search share.
pub(super) struct Seen {
    /// Full printed form to index in `states`.
    index: FixedHashMap<String, usize>,
    /// Each state seen, in the order found, with the index of its parent.
    states: Vec<(Value, Option<usize>)>,
}

impl Seen {
    pub(super) fn new() -> Seen {
        Seen {
            index: FixedHashMap::default(),
            states: Vec::new(),
        }
    }

    /// How many states have been seen.
    pub(super) fn len(&self) -> usize {
        self.states.len()
    }

    /// The state at `i`.
    pub(super) fn state(&self, i: usize) -> Result<&Value, Stop> {
        self.states
            .get(i)
            .map(|(v, _)| v)
            .ok_or_else(|| internal("a search state outside the seen-set"))
    }

    /// Adds `state`, found from the state at `parent`, unless a state with
    /// the same printed form was seen before. Gives its index when it is new,
    /// after charging its parent link.
    pub(super) fn insert(
        &mut self,
        interp: &mut Interp<'_>,
        state: &Value,
        parent: Option<usize>,
    ) -> Result<Option<usize>, Stop> {
        let key = state.full_text(interp.types());
        if self.index.contains_key(&key) {
            return Ok(None);
        }
        interp.charge_bytes(memory::SEEN_PARENT_LINK)?;
        let i = self.states.len();
        self.index.insert(key, i);
        self.states.push((state.clone(), parent));
        Ok(Some(i))
    }

    /// The path from the start state to the state at `last`, as a list,
    /// following parent links without recursion.
    pub(super) fn path(&self, last: usize) -> Result<Value, Stop> {
        let mut path = Vec::new();
        let mut at = Some(last);
        while let Some(i) = at {
            let (state, parent) = self
                .states
                .get(i)
                .ok_or_else(|| internal("a parent link outside the seen-set"))?;
            path.push(state.clone());
            // A parent was always found before its child, so the walk ends.
            at = match parent {
                Some(p) if *p < i => Some(*p),
                Some(_) => return Err(internal("a parent link that does not go back")),
                None => None,
            };
        }
        path.reverse();
        Ok(Value::list(path))
    }
}

/// The items of an evaluated moves expression.
pub(super) fn moves_of(v: Value) -> Result<std::rc::Rc<[Value]>, Stop> {
    match v {
        Value::List(items) => Ok(items),
        _ => Err(internal("the moves of a search that are not a list")),
    }
}

/// The plain `search` `s`: the states on a shortest path from the start to a
/// state that meets the goal, the first such in move order, or `[]` when no
/// sequence exists; with the evidence of everything evaluated and the
/// form's own `exhaustive` identity.
pub(super) fn shortest(interp: &mut Interp<'_>, s: &Search) -> Result<(Value, Evidence), Stop> {
    let form = interp.next_form_id();
    // Decision: the search's progress starts before its start state is
    // evaluated, so a budget that runs out there reads `0 states seen`.
    interp.push_progress(Progress::Search { states: 0 });
    let (start, mut ev) = interp.eval_expr(&s.start)?;
    let mut seen = Seen::new();
    seen.insert(interp, &start, None)?;
    let mut next = 0usize;
    while next < seen.len() {
        let state = seen.state(next)?.clone();
        interp.bump_progress();
        interp.charge_case()?;
        interp.set_slot(s.state.slot, state)?;
        let (hit, gev) = interp.truth_of(&s.goal)?;
        ev.combine(&gev);
        if hit {
            let path = seen.path(next)?;
            interp.pop_progress();
            let ev = ev.combined(&Evidence::exhaustive_search(form, SearchOutcome::Shortest));
            return Ok((path, ev));
        }
        let (moves, mev) = interp.eval_expr(&s.moves)?;
        ev.combine(&mev);
        for item in moves_of(moves)?.iter() {
            seen.insert(interp, item, Some(next))?;
        }
        next = next.saturating_add(1);
    }
    interp.pop_progress();
    let outcome = SearchOutcome::NoSequence(Nat::from_usize(seen.len()));
    Ok((
        Value::list(Vec::new()),
        ev.combined(&Evidence::exhaustive_search(form, outcome)),
    ))
}

#[cfg(test)]
#[path = "bfs_tests.rs"]
pub(super) mod tests;

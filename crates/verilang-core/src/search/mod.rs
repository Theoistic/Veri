//! `find`, `count`, `all`, `some` and `search`.
//!
//! Trusted for: `exhaustive` evidence. Every case of a finite domain was
//! covered by `find`, `all` or `some` (tried, ruled out by narrowing, or
//! passed over because an earlier case decided the result), and every shorter
//! sequence of moves, or every sequence with a lower value, was ruled out by
//! `search` (the design document's evidence table).
//!
//! The evaluator calls [`quantified`] for each evaluation of a `find`,
//! `count`, `all` or `some`, and [`search`] for each evaluation of a
//! `search`. Both work through the public methods of [`Interp`]; see the
//! module documentation of `eval` for that interface.

mod bfs;
mod cheapest;
mod enumerate;
mod narrow;

use crate::check::{CheckedExpr, Search};
use crate::eval::{Interp, Stop};
use crate::evidence::Evidence;
use crate::syntax::ast::Ident;
use crate::value::Value;

/// What one evaluation of a `find`, `count`, `all` or `some` gives.
#[derive(Clone, Debug)]
pub struct Quantified {
    /// The value: the list of solution records of `find` (after `lowest` or
    /// `highest`), the whole number of `count`, the truth value of `all` and
    /// `some`.
    pub value: Value,
    /// Its evidence: `exhaustive` with this evaluation's `FormId` and case
    /// count for `find`, `all` and `some`; `computed` for `count`; combined
    /// with the evidence of the domains, the condition parts evaluated and
    /// the expression after `lowest` or `highest`.
    pub evidence: Evidence,
    /// For an `all` that is false, the first complete case at which the
    /// condition is false; for a `some` that is true, the first complete case
    /// at which it holds: every binder with its value, in written order. A
    /// check line shows it (`fails at n = 7`, `holds at a = 1, b = 2`).
    /// `None` otherwise.
    pub witness: Option<Vec<(Ident, Value)>>,
}

/// Evaluates `expr`, a `CheckedKind::Quantified`, in the current frame of
/// `interp`. The evaluator has charged the node's own step; this charges
/// the domains, the cases, the narrowing and the parts evaluated, and names
/// the form in `out_of_steps` through [`Interp::push_progress`]. The walk is
/// in `enumerate.rs`, the narrowing rules in `narrow.rs`.
pub fn quantified(interp: &mut Interp<'_>, expr: &CheckedExpr) -> Result<Quantified, Stop> {
    enumerate::quantified(interp, expr)
}

/// Evaluates the `search` `s`, the form of `expr`, in the current frame of
/// `interp`, and gives the list of states on the path (`[]` when no sequence
/// exists) with its evidence. The evaluator has charged the node's own step;
/// this charges the states taken and everything evaluated, and names the
/// form in `out_of_steps`. Without `lowest` the search is breadth-first
/// (`bfs.rs`), with it ordered by the value (`cheapest.rs`).
pub fn search(
    interp: &mut Interp<'_>,
    expr: &CheckedExpr,
    s: &Search,
) -> Result<(Value, Evidence), Stop> {
    match &s.lowest {
        None => bfs::shortest(interp, s),
        Some(lowest) => cheapest::cheapest(interp, expr, s, lowest),
    }
}

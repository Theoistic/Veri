//! The methods behind `prove`.
//!
//! Trusted for: a `proved` verdict rests on the interpreter's implementation
//! of the named method and on `formula/poly.rs`; `refuted` on the evaluation
//! of the whole claim at the value shown (implementation guide section 6.8).
//!
//! The evaluator calls [`run`] for each `prove` statement and appends the
//! record. The methods are tried in the order of the guide's table, and the
//! first that settles the claim gives the verdict:
//!
//! 1. `counter.rs`: counterexample search, within a tenth of the step budget
//!    (its second part, the values next to the claim's literals, runs last);
//! 2. `cases.rs`: every case, when every domain is finite;
//! 3. `identity.rs`: polynomial identity;
//! 4. `remainder.rs`: cases of a remainder;
//! 5. `signs.rs`: sign of terms;
//! 6. `squares.rs`: sum of squares;
//! 7. `induction.rs`: induction;
//! 8. `linear.rs`: linear constraints.
//!
//! Every method stops when a hundredth of the step limit is left
//! (`method_end`); one that reaches its end gives no verdict.
//!
//! `premise.rs` reads the conditions on remainders before `implies`, and
//! `shape.rs` recognises polynomial expressions and builds their canonical
//! polynomials. Each of methods 3 to 8 accepts a claim only when it is built
//! from the forms the method lists, by an explicit match on the checked tree;
//! anything else is outside its shape (governing rule 1). Every `refuted`
//! comes from evaluating the whole claim, conditions included, at a value of
//! its domain (governing rule 2), through `walk` or `check_at` here.
//!
//! Decisions where the guide is silent (each also noted at its code):
//!
//! - `in prove, N cases tried` counts every value given to a variable by any
//!   method of this prove statement, from its start.
//! - The prove's progress starts once the domains that do not depend on an
//!   earlier variable have been computed, as `all` does.
//! - Values of `Nat`, `Int` and `Number` given to a variable are charged to
//!   memory as the numbers of a range are.

mod cases;
mod counter;
mod identity;
mod induction;
mod linear;
mod premise;
mod remainder;
mod shape;
mod signs;
mod squares;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_corpus;
#[cfg(test)]
mod tests_gen;
#[cfg(test)]
mod tests_ref;

use std::rc::Rc;

use crate::budget::{Budget, BudgetError, Limits};
use crate::check::{Binder, CheckedExpr, CheckedKind, Domain, Slot};
use crate::eval::{CaseForm, Interp, Items, Progress, Rounds, Stop};
use crate::num::{Int, Nat};
use crate::syntax::Span;
use crate::syntax::ast::{Ident, Quantifier};
use crate::syntax::{Diagnostic, ErrorKind};
use crate::types::{Type, domain_values};
use crate::value::Value;

/// The result of one `prove` statement (implementation guide section 6.8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProveRecord {
    /// The prove statement's number, from 1.
    pub n: u32,
    /// Where the statement starts, at `prove`.
    pub span: Span,
    /// The verdict.
    pub verdict: Verdict,
    /// Whether the claim depends on a host observation.
    pub observed: bool,
}

/// A prove verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// A named method established the claim for every value.
    Proved(Method),
    /// The counterexample: one value per variable, in the claim's order.
    Refuted(Vec<(Ident, Value)>),
    /// No method applies.
    Unknown,
}

/// The method that proved a claim, with what its detail fills in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Method {
    /// `by checking N cases`.
    EveryCase {
        /// The case count of section 6.7.
        cases: Nat,
    },
    /// `by polynomial identity`.
    PolynomialIdentity,
    /// Contradiction by eliminating variables over the integers.
    Linear,
    /// `by linear constraints`: the same, with a variable over `Number`.
    LinearNumbers,
    /// `by coefficients divisible by k`: every coefficient of the difference
    /// of the two sides of a remainder claim is a multiple of `k`.
    Divisible {
        /// The modulus `k`.
        modulus: u32,
    },
    /// `by a sum of squares`: a difference of degree at most 2 whose matrix
    /// is positive semidefinite (definite for a strict comparison).
    Squares,
    /// `by cases of a mod 2 and b mod 2`: each variable with its `L`.
    Remainder {
        /// The variables with their moduli, in the claim's order.
        cases: Vec<(Ident, u32)>,
    },
    /// `by sign of terms`, then the starts that are not the default
    /// (0, and -1 for the half `n < 0` over `Int`): `from n = 1 and n = -2`.
    Signs {
        /// The starts that are not the default, in the order printed.
        from: Vec<(Ident, i32)>,
    },
    /// `by induction on n`.
    Induction {
        /// The variable.
        variable: Ident,
    },
}

/// Runs the methods on the claim of `prove` statement `n` (at `span`), a
/// `CheckedKind::Quantified` whose kind is `all`, in the current frame of
/// `interp`, and gives its record. A budget that runs out, or an error raised
/// while evaluating the claim at a value of its domain, stops the program.
pub fn run(
    interp: &mut Interp<'_>,
    n: u32,
    span: Span,
    claim: &CheckedExpr,
) -> Result<ProveRecord, Stop> {
    // Do not replay calls to a potentially stateful host when looking for
    // counterexamples. Treat captured observations like live ones.
    use crate::check::Callee;
    let mut observed = false;
    let mut live = false;
    claim.visit(&mut |e| {
        observed |= match &e.kind {
            CheckedKind::Local(slot) => {
                interp.slot_evidence(*slot).kind == crate::evidence::EvidenceKind::Observed
            }
            CheckedKind::Call(call) => {
                let reads = match call.callee {
                    Callee::Tool(_) => true,
                    Callee::Define(id) => {
                        interp.program().define(id).is_some_and(|d| d.reaches_tool)
                    }
                    Callee::Library { .. } => matches!(call.name.as_str(), "today" | "now"),
                };
                live |= reads;
                reads
            }
            _ => false,
        }
    });
    let verdict = verdict(interp, claim, live)?;
    Ok(ProveRecord {
        n,
        span,
        verdict,
        observed,
    })
}

/// The verdict: the first method that settles the claim, or `unknown`.
fn verdict(interp: &mut Interp<'_>, expr: &CheckedExpr, observed: bool) -> Result<Verdict, Stop> {
    let Some(mut claim) = Claim::read(expr) else {
        return Err(internal("a prove claim that is not an all form"));
    };
    if claim.vars.iter().any(|v| v.kind == Kind::Other) {
        // A claim over a type such as `Text`: no method applies.
        return Ok(Verdict::Unknown);
    }
    claim.compute_fixed(interp)?;
    interp.push_progress(Progress::Cases {
        form: CaseForm::Prove,
        tried: 0,
    });
    let found = if observed {
        share(interp, |i| cases::every_case(i, &claim))?
    } else {
        settle(interp, &claim)?
    };
    interp.pop_progress();
    Ok(found.unwrap_or(Verdict::Unknown))
}

/// The methods in order; the first verdict wins. Each method after the
/// counterexample search runs within [`method_end`]; one that reaches it
/// gives no verdict, and the next is tried.
fn settle(interp: &mut Interp<'_>, claim: &Claim<'_>) -> Result<Option<Verdict>, Stop> {
    let (found, spent) = counter::search(interp, claim)?;
    if found.is_some() {
        return Ok(found);
    }
    if let Some(v) = share(interp, |i| cases::every_case(i, claim))? {
        return Ok(Some(v));
    }
    let premise = premise::read(claim);
    if let Some(v) = share(interp, |i| identity::identity(i, claim, &premise))? {
        return Ok(Some(v));
    }
    if let Some(v) = share(interp, |i| remainder::remainder(i, claim, &premise))? {
        return Ok(Some(v));
    }
    if let Some(v) = share(interp, |i| signs::signs(i, claim, &premise))? {
        return Ok(Some(v));
    }
    if let Some(v) = share(interp, |i| squares::squares(i, claim))? {
        return Ok(Some(v));
    }
    if let Some(v) = share(interp, |i| induction::induction(i, claim, &premise))? {
        return Ok(Some(v));
    }
    if let Some(v) = share(interp, |i| linear::prove(i, claim))? {
        return Ok(Some(v));
    }
    counter::search_literals(interp, claim, spent)
}

/// Where every method must stop: every step but a hundredth of the step
/// limit, which is kept for the rest of the program (decision,
/// implementation guide section 6.8, "Budget").
pub(super) fn method_end(interp: &mut Interp<'_>) -> u64 {
    let steps = interp.budget().limits().steps;
    steps.saturating_sub(steps / 100)
}

/// Runs one method within [`method_end`]: its verdict, or none when it
/// reached that end first.
fn share<'p>(
    interp: &mut Interp<'p>,
    f: impl FnOnce(&mut Interp<'p>) -> Result<Option<Verdict>, Stop>,
) -> Result<Option<Verdict>, Stop> {
    let end = method_end(interp);
    Ok(within(interp, end, f)?.flatten())
}

/// A meter with `limits` that has used what is given, its memory counts
/// those of `memory`.
fn replay(limits: Limits, steps: u64, memory: &Budget, tool_calls: u32, depth: u32) -> Budget {
    let mut b = Budget::new(limits);
    // Each count is within its limit, so none of these is refused.
    let _ = b.charge(steps);
    b.take_memory_of(memory);
    for _ in 0..tool_calls {
        let _ = b.count_tool_call();
    }
    for _ in 0..depth {
        let _ = b.enter();
    }
    b
}

/// Runs `f` against a meter whose step limit is `end` (counted as the run's
/// steps are): `Some` with its result, or `None` when it reached `end`
/// first, the forms it opened closed. Every other budget is the run's own.
/// When `end` is not before the run's limit, the run's limit binds and
/// running out stops the program. Any other stop is passed on.
pub(crate) fn within<'p, T>(
    interp: &mut Interp<'p>,
    end: u64,
    f: impl FnOnce(&mut Interp<'p>) -> Result<T, Stop>,
) -> Result<Option<T>, Stop> {
    let b = interp.budget();
    let limits = *b.limits();
    let used = b.steps_used();
    if end >= limits.steps {
        // The run's own limit comes first.
        return f(interp).map(Some);
    }
    let depth = interp.progress_depth();
    let b = interp.budget();
    let sub = replay(
        Limits {
            steps: end,
            ..limits
        },
        used.min(end),
        &*b,
        b.tool_calls_used(),
        b.depth(),
    );
    let reached = used >= end;
    *interp.budget() = sub;
    let result = if reached {
        Err(Stop::Budget(BudgetError::Steps, None))
    } else {
        f(interp)
    };
    let after = interp.budget().clone();
    *interp.budget() = replay(
        limits,
        after.steps_used().min(end).max(used),
        &after,
        after.tool_calls_used(),
        after.depth(),
    );
    match result {
        Ok(v) => Ok(Some(v)),
        Err(Stop::Budget(BudgetError::Steps, _)) => {
            interp.truncate_progress(depth);
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

/// An internal error: a bug in this module.
fn internal(what: &str) -> Stop {
    let mut d = Diagnostic::nowhere(ErrorKind::Internal, &[]).hint(0, &[]);
    d.message = format!("{}: {what}", d.message);
    Stop::Error(Box::new(d))
}

/// What a variable of a claim ranges over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// `Nat`.
    Nat,
    /// `Int`.
    Int,
    /// `Number`.
    Number,
    /// A finite domain: a range, list, set, text, or a type with finitely
    /// many values.
    Finite,
    /// Any other type, such as `Text`.
    Other,
}

/// One variable of a claim.
#[derive(Clone, Debug)]
pub(super) struct Var {
    /// The name as written.
    pub(super) name: Ident,
    /// Its slot in the program frame.
    pub(super) slot: Slot,
    /// The position of its binder group.
    pub(super) group: usize,
    /// What it ranges over.
    pub(super) kind: Kind,
    /// The type of its values.
    pub(super) item: Type,
}

/// A claim `all …: body`, read.
pub(super) struct Claim<'e> {
    /// The binder groups, in written order.
    pub(super) binders: &'e [Binder],
    /// The condition after the colon: `C` or `H implies C`.
    pub(super) body: &'e CheckedExpr,
    /// The variables in written order.
    pub(super) vars: Vec<Var>,
    /// For each group, whether its domain reads an earlier variable.
    pub(super) dependent: Vec<bool>,
    /// For each group, its items when the domain is finite and does not
    /// depend on an earlier variable, computed before any method runs.
    pub(super) fixed: Vec<Option<Rc<Items>>>,
}

impl<'e> Claim<'e> {
    /// Reads a `CheckedKind::Quantified` whose kind is `all`.
    fn read(expr: &'e CheckedExpr) -> Option<Claim<'e>> {
        let CheckedKind::Quantified {
            kind: Quantifier::All,
            binders,
            body: Some(body),
            best: None,
        } = &expr.kind
        else {
            return None;
        };
        let mut vars = Vec::new();
        let mut dependent = Vec::with_capacity(binders.len());
        let mut earlier: Vec<Slot> = Vec::new();
        for (g, b) in binders.iter().enumerate() {
            let kind = match &b.domain {
                Domain::Expr(_) => Kind::Finite,
                Domain::Type { ty, .. } => match ty {
                    Type::Nat => Kind::Nat,
                    Type::Int => Kind::Int,
                    Type::Number => Kind::Number,
                    // Whether a named type has values needs the types table;
                    // `domain_values` decides it for every type the same way.
                    Type::Bool | Type::Named(_) => Kind::Finite,
                    _ => Kind::Other,
                },
            };
            dependent.push(
                b.domain
                    .expr()
                    .is_some_and(|e| earlier.iter().any(|s| shape::reads(e, *s))),
            );
            for n in &b.names {
                vars.push(Var {
                    name: n.name.clone(),
                    slot: n.slot,
                    group: g,
                    kind,
                    item: b.item.clone(),
                });
                earlier.push(n.slot);
            }
        }
        Some(Claim {
            binders,
            body,
            vars,
            dependent,
            fixed: vec![None; binders.len()],
        })
    }

    /// Computes, in written order, every finite domain that does not depend
    /// on an earlier variable. An error raised here stops the program.
    fn compute_fixed(&mut self, interp: &mut Interp<'_>) -> Result<(), Stop> {
        for (g, b) in self.binders.iter().enumerate() {
            let finite = self
                .vars
                .iter()
                .any(|v| v.group == g && v.kind == Kind::Finite);
            if !finite || self.dependent.get(g).copied().unwrap_or(true) {
                continue;
            }
            if let Domain::Type { ty, .. } = &b.domain
                && domain_values(ty, interp.types()).is_none()
            {
                return Err(internal("a type domain with infinitely many values"));
            }
            let (items, _) = interp.domain(&b.domain)?;
            if let Some(slot) = self.fixed.get_mut(g) {
                *slot = Some(Rc::new(items));
            }
        }
        Ok(())
    }

    /// The items of group `g`: computed before the methods ran, or now when
    /// the domain depends on an earlier variable (whose value is bound).
    fn items(&self, interp: &mut Interp<'_>, g: usize) -> Result<Rc<Items>, Stop> {
        if let Some(Some(items)) = self.fixed.get(g) {
            return Ok(items.clone());
        }
        let b = self
            .binders
            .get(g)
            .ok_or_else(|| internal("a binder group outside the claim"))?;
        let (items, _) = interp.domain(&b.domain)?;
        Ok(Rc::new(items))
    }

    /// Whether variable `i` is the first of its group.
    fn starts_group(&self, i: usize) -> bool {
        match (
            i.checked_sub(1).and_then(|j| self.vars.get(j)),
            self.vars.get(i),
        ) {
            (Some(prev), Some(v)) => prev.group != v.group,
            _ => true,
        }
    }

    /// The slots of every variable.
    pub(super) fn slots(&self) -> Vec<Slot> {
        self.vars.iter().map(|v| v.slot).collect()
    }

    /// The variable with this slot, by position.
    pub(super) fn var_of(&self, slot: Slot) -> Option<usize> {
        self.vars.iter().position(|v| v.slot == slot)
    }
}

/// A counterexample: every variable with its value, in written order.
pub(super) type Case = Vec<(Ident, Value)>;

/// Where the walk takes a variable's values from.
#[derive(Clone)]
pub(super) enum Source {
    /// These values, in order.
    Values(Rc<[Value]>),
    /// The variable's finite domain, in its own order.
    Domain,
}

/// The values of a domain still to be given, in order.
enum Cursor {
    Range { next: Int, hi: Int },
    List { items: Rc<[Value]>, at: usize },
}

impl Cursor {
    fn of(items: &Items) -> Cursor {
        match items {
            Items::Range(lo, hi) => Cursor::Range {
                next: lo.clone(),
                hi: hi.clone(),
            },
            Items::List(xs) => Cursor::List {
                items: xs.clone(),
                at: 0,
            },
            other => Cursor::List {
                items: other.values().collect(),
                at: 0,
            },
        }
    }

    fn next(&mut self) -> Option<Value> {
        match self {
            Cursor::Range { next, hi } => {
                if *next > *hi {
                    return None;
                }
                let v = next.clone();
                *next = &v + &Int::one();
                Some(Value::Number(crate::num::Rat::from_int(v)))
            }
            Cursor::List { items, at } => {
                let v = items.get(*at)?.clone();
                *at = at.saturating_add(1);
                Some(v)
            }
        }
    }
}

/// One variable being walked.
struct Frame {
    var: usize,
    cursor: Cursor,
    /// The domain's items, when the values come from the domain: for
    /// charging each item taken, and for the next name of the same group.
    items: Option<Rc<Items>>,
}

/// Gives `v` to variable `slot`: one case step, the value's memory, the
/// progress counted. In a walk, the round of `rounds`' innermost level
/// ends once the value before is unbound, and the next begins.
fn give(
    interp: &mut Interp<'_>,
    items: Option<&Items>,
    slot: Slot,
    v: Value,
    rounds: &mut Rounds,
) -> Result<(), Stop> {
    let cost = match items {
        Some(items) => Interp::item_cost(items, &v),
        None => crate::value::memory_cost(&v),
    };
    interp.set_slot(slot, v)?;
    rounds.next(interp, 0)?;
    interp.bump_progress();
    interp.charge_bytes(cost)?;
    interp.charge_case()
}

/// Evaluates the whole claim at every combination of the variables' values,
/// the first variable changing slowest, as `all` does: one case step per
/// value given to one variable, plus the cost of evaluating the claim at
/// each complete case. Gives the first case at which the claim is false.
pub(super) fn walk(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
    sources: &[Source],
) -> Result<Option<Case>, Stop> {
    let n = claim.vars.len();
    if n == 0 {
        let (holds, _) = interp.truth_of(claim.body)?;
        return Ok(if holds { None } else { Some(Vec::new()) });
    }
    let mut current: Vec<Option<Value>> = vec![None; n];
    // Each value given to a variable is a round, which keeps nothing
    // (`eval/rounds.rs`); the claim's evidence is not kept.
    let mut rounds = Rounds::new(interp, 0);
    let first = frame(interp, claim, sources, 0, None)?;
    let mut stack = vec![first];
    rounds.enter(interp);
    while let Some(top) = stack.last_mut() {
        let i = top.var;
        let var = claim
            .vars
            .get(i)
            .ok_or_else(|| internal("a variable outside the claim"))?;
        let Some(v) = top.cursor.next() else {
            interp.clear_slot(var.slot);
            if let Some(c) = current.get_mut(i) {
                *c = None;
            }
            stack.pop();
            rounds.leave(interp, 0)?;
            continue;
        };
        if let Some(c) = current.get_mut(i) {
            *c = None;
        }
        give(
            interp,
            top.items.as_deref(),
            var.slot,
            v.clone(),
            &mut rounds,
        )?;
        if let Some(c) = current.get_mut(i) {
            *c = Some(v);
        }
        if i.saturating_add(1) == n {
            let (holds, _) = interp.truth_of(claim.body)?;
            if !holds {
                return Ok(Some(case_of(claim, &current)));
            }
            continue;
        }
        let prev = top.items.clone();
        let next = frame(interp, claim, sources, i + 1, prev)?;
        stack.push(next);
        rounds.enter(interp);
    }
    Ok(None)
}

/// The frame of variable `i`; `prev` is the items of variable `i - 1`, which
/// the next name of the same group shares.
fn frame(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
    sources: &[Source],
    i: usize,
    prev: Option<Rc<Items>>,
) -> Result<Frame, Stop> {
    let var = claim
        .vars
        .get(i)
        .ok_or_else(|| internal("a variable outside the claim"))?;
    match sources.get(i) {
        Some(Source::Values(values)) => Ok(Frame {
            var: i,
            cursor: Cursor::List {
                items: values.clone(),
                at: 0,
            },
            items: None,
        }),
        Some(Source::Domain) => {
            let items = match prev {
                Some(items) if !claim.starts_group(i) => items,
                _ => claim.items(interp, var.group)?,
            };
            Ok(Frame {
                var: i,
                cursor: Cursor::of(&items),
                items: Some(items),
            })
        }
        None => Err(internal("a variable without values")),
    }
}

fn case_of(claim: &Claim<'_>, current: &[Option<Value>]) -> Case {
    claim
        .vars
        .iter()
        .zip(current)
        .filter_map(|(v, c)| c.as_ref().map(|c| (v.name.clone(), c.clone())))
        .collect()
}

/// Evaluates the whole claim at one value: each variable takes its value in
/// `given`, or, when that is `None` (a variable that does not occur in the
/// comparison), the first value of its domain, 0 for `Nat`, `Int` and
/// `Number` (decision: the first value of the counterexample search's order).
/// Charged as `all` charges one complete case. Gives the case when the claim
/// is false there, and `None` when it holds, or when a domain has no first
/// value (an empty domain: no value of the claim's domain exists there, so
/// nothing can be false).
pub(super) fn check_at(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
    given: &[Option<Value>],
) -> Result<Option<Case>, Stop> {
    let mut current: Vec<Option<Value>> = vec![None; claim.vars.len()];
    let mut prev: Option<Rc<Items>> = None;
    // One case, not a walk: no level, so nothing is released.
    let mut rounds = Rounds::new(interp, 0);
    for (i, var) in claim.vars.iter().enumerate() {
        let (v, items) = match (given.get(i).cloned().flatten(), var.kind) {
            (Some(v), _) => (v, None),
            (None, Kind::Nat | Kind::Int | Kind::Number) => (Value::int(0), None),
            (None, Kind::Finite) => {
                let items = match prev.take() {
                    Some(items) if !claim.starts_group(i) => items,
                    _ => claim.items(interp, var.group)?,
                };
                let Some(first) = items.values().next() else {
                    return Ok(None);
                };
                (first, Some(items))
            }
            (None, Kind::Other) => return Ok(None),
        };
        give(interp, items.as_deref(), var.slot, v.clone(), &mut rounds)?;
        prev = items;
        if let Some(c) = current.get_mut(i) {
            *c = Some(v);
        }
    }
    let (holds, _) = interp.truth_of(claim.body)?;
    Ok(if holds {
        None
    } else {
        Some(case_of(claim, &current))
    })
}

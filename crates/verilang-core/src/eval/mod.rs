//! The tree-walking evaluator.
//!
//! Trusted for: `computed` evidence. Every value it reports was calculated
//! exactly from the checked program, in statement order, strictly, with the
//! budgets of implementation guide section 6.5 counted, never timed (the
//! design document's evidence table).
//!
//! [`run`] takes a checked program, the host's tools and the limits, and
//! always gives a [`RunResult`]; it never panics. A fresh [`Interp`] is built
//! for every run.
//!
//! # The interface for `search`, `prove` and the math engine
//!
//! The forms this module does not evaluate itself are reached through one
//! entry point each, which gets the interpreter and works through its public
//! methods:
//!
//! - `find`, `count`, `all`, `some`: [`crate::search::quantified`];
//! - `search`: [`crate::search::search`];
//! - `prove`: [`crate::prove::run`];
//! - `estimate`: [`Interp::estimate`] here, which needs the math engine;
//! - `solve` and `differentiate`: `eval/solve.rs` and `eval/formula.rs`,
//!   through the math engine; formulas and exact roots: `eval/formula.rs`.
//!
//! What those callers use:
//!
//! - [`Interp::eval_expr`]: evaluates a sub-expression in the current frame,
//!   giving its value and evidence. Every step and byte it costs is charged.
//! - [`Interp::condition`] gives a condition's [`Truth`]; [`Interp::truth_of`]
//!   decides it, an unknown being the error `cannot_decide`.
//! - [`Interp::slot`], [`Interp::set_slot`], [`Interp::set_slot_with`]: read
//!   and bind a name of the current frame (a binder, the state of a search),
//!   by the checker's frame layout (`check/tree.rs`).
//! - [`Interp::domain`]: computes a binder's domain, giving its [`Items`];
//!   [`Interp::charge_item`] charges the memory of each item taken from it.
//! - [`Interp::charge`], [`Interp::charge_case`], [`Interp::charge_value`],
//!   [`Interp::budget`]: the meter. A charge that fails gives a [`Stop`].
//! - [`Interp::push_progress`], [`Interp::bump_progress`],
//!   [`Interp::pop_progress`]: how far a `repeat`, `search` or enumeration
//!   got, which `out_of_steps` names for the innermost one. Push when the
//!   form starts, bump before charging each case (or state), pop when it
//!   ends normally. On a `Stop`, do not pop: the run ends, and the wording
//!   reads the progress as it was when the budget ran out. A caller that
//!   recovers from a `Stop` restores [`Interp::progress_depth`] with
//!   [`Interp::truncate_progress`].
//! - [`Interp::mark`], [`Interp::release`], [`Rounds`]: the end of a round
//!   of a looping form releases what the round built and did not keep
//!   (`eval/rounds.rs`); [`Interp::clear_slot`] unbinds a binder whose walk
//!   has ended; [`Interp::charge_pinned`] charges what outlives every round.
//! - [`Interp::next_form_id`]: a fresh [`FormId`] for each evaluation of an
//!   enumeration or a search, in evaluation order.
//! - [`Interp::types`], [`Interp::program`], [`Interp::limits`].
//! - [`Stop`]: why evaluation stopped: an error to report, or a budget that
//!   ran out, worded when the run ends. [`Interp::fail`] makes one from a
//!   diagnostic.
//!
//! # Charging decisions the guide leaves open
//!
//! Each is noted at its code too.
//!
//! - Literals, names and named values cost their node step and no memory:
//!   their values were built by the checker and are shared. Every other node
//!   is charged the memory of the value it builds (`value::memory_cost`, the
//!   value itself, its items having been charged when they were built); a
//!   library or tool result is charged in full (`memory_cost_deep`), since it
//!   is built outside the evaluator. Items taken from a range, from a text
//!   and from a type are new values and are charged as they are taken; items
//!   of a list or set are shared.
//! - A remembered call costs its call node's step, which is the one step of
//!   the table, and its arguments; nothing else. It is stored with its key,
//!   charged 16 bytes plus 4 per character of each argument's printed form,
//!   plus the full memory of the result.
//! - `contains` is charged as a library call: 1, plus the items of the
//!   collection and of the item (1 in all for a range).
//! - Number operations on quantities and times are charged from the numbers
//!   shown (`Quantity::value`), operands and result, as the same operation on
//!   numbers; comparisons of quantities by their sizes in base units. Date
//!   arithmetic costs nothing beyond its node.
//! - A library function's cost is charged before the call for the fixed part
//!   and the items given, and after it for the items returned.

mod builtin;
mod call;
mod estimate;
mod flat;
mod formula;
mod iterate;
mod ops;
mod result;
mod rounds;
mod run;
mod same;
mod scaled;
mod solve;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_algebra;
#[cfg(test)]
mod tests_corpus;
#[cfg(test)]
mod tests_costs;
#[cfg(test)]
mod tests_keys;
#[cfg(test)]
mod tests_release;
#[cfg(test)]
mod tests_same;
#[cfg(test)]
mod tests_walk;

pub use result::{CheckRecord, Layout, RunResult, ToolCall};
pub use rounds::{Mark, Rounds};
#[cfg(any(test, feature = "testkit"))]
pub(crate) use run::{RunOptions, run_inner};
#[cfg(test)]
pub(crate) use run::{RunStats, run_with};
pub use run::{run, run_with_engine, run_with_stack};
#[cfg(test)]
pub(crate) use same::points_separate;

/// The native stack a run may use by default, in bytes: 768 KiB, so that a
/// run on a 1 MB thread whose caller has used little of it cannot overflow
/// (see [`Interp`]'s stack guard and `Session::set_stack_allowance`).
pub const DEFAULT_STACK_ALLOWANCE: usize = 768 * 1024;

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::budget::{Budget, BudgetError, Limits, memory, steps};
use crate::check::{CheckedExpr, CheckedKind, CheckedProgram, Domain, Estimate, Slot};
use crate::engine::MathEngine;
use crate::evidence::{Evidence, EvidenceKind, FormId};
use crate::host::{ClockReading, Host, ToolLog};
use crate::num::{Int, Nat, Rat};
use crate::syntax::{Diagnostic, ErrorKind, Span};
use crate::truth::Truth;
use crate::types::{Type, Types, domain_values};
use crate::value::{
    DeepCost, NESTING_CAP, Nesting, RangeIter, Value, deep_cost, deep_cost_capped, memory_cost,
    probe_nesting, range_len,
};

/// An internal error: a bug in the interpreter, with what went wrong for
/// whoever reads the report.
fn internal(what: &str) -> Stop {
    let mut d = Diagnostic::nowhere(ErrorKind::Internal, &[]).hint(0, &[]);
    d.message = format!("{}: {what}", d.message);
    Stop::Error(Box::new(d))
}

/// Why evaluation stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// An error of the program, worded and placed.
    Error(Box<Diagnostic>),
    /// A budget ran out. The place is where the error points for
    /// `too_deep_calls` (the call) and `number_too_large` (the operation);
    /// the other budgets have no place. It is worded when the run ends: an
    /// `out_of_steps` names the innermost progress pushed then.
    Budget(BudgetError, Option<Span>),
}

impl From<Diagnostic> for Stop {
    fn from(d: Diagnostic) -> Stop {
        Stop::Error(Box::new(d))
    }
}

/// Which enumeration an `out_of_steps` names: `in find, N cases tried`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CaseForm {
    /// `find`.
    Find,
    /// `count`.
    Count,
    /// `all`.
    All,
    /// `some`.
    Some,
    /// `prove`.
    Prove,
}

/// How far a `repeat`, `search` or enumeration has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Progress {
    /// `in repeat, round K`: round 0 is the test of the start value of
    /// `repeat … until`; for `repeat … for`, round K takes the K-th item.
    Repeat {
        /// The round.
        round: u64,
    },
    /// `in search, N states seen`.
    Search {
        /// The states taken from the frontier or queue.
        states: u64,
    },
    /// `in find, N cases tried`, and likewise for the other forms.
    Cases {
        /// The form.
        form: CaseForm,
        /// The cases tried.
        tried: u64,
    },
}

/// Evidence tracked beside a value, kept small: `None` is `computed` with
/// nothing else, which is what almost every value rests on. Other evidence
/// is shared, so that reading a name copies none of it, and combining
/// evidence with itself costs nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ev(Option<Rc<Evidence>>);

impl Ev {
    /// `computed`, nothing else.
    pub(crate) fn computed() -> Ev {
        Ev(None)
    }

    pub(crate) fn from_evidence(e: Evidence) -> Ev {
        if e == Evidence::computed() {
            Ev(None)
        } else {
            Ev(Some(Rc::new(e)))
        }
    }

    pub(crate) fn to_evidence(&self) -> Evidence {
        match &self.0 {
            Some(e) if matches!(e.kind, EvidenceKind::Proved | EvidenceKind::Refuted) => {
                Evidence::computed().combined(e)
            }
            // `computed` combined with evidence of any other kind is that
            // evidence.
            Some(e) => Evidence::clone(e),
            None => Evidence::computed(),
        }
    }

    /// [`Evidence::combine`], `computed` being where every value starts.
    pub(crate) fn combine(&mut self, other: &Ev) {
        match (&mut self.0, &other.0) {
            (_, None) => {}
            // Combining evidence with itself gives it unchanged.
            (Some(mine), Some(theirs)) if Rc::ptr_eq(mine, theirs) => {}
            (Some(mine), Some(theirs)) => Rc::make_mut(mine).combine(theirs),
            // `computed` combined with evidence of any kind but `proved`
            // and `refuted` is that evidence.
            (None, Some(theirs))
                if !matches!(theirs.kind, EvidenceKind::Proved | EvidenceKind::Refuted) =>
            {
                self.0 = Some(theirs.clone());
            }
            (None, Some(theirs)) => {
                self.0 = Some(Rc::new(Evidence::computed().combined(theirs)));
            }
        }
    }

    pub(crate) fn combined(mut self, other: &Ev) -> Ev {
        self.combine(other);
        self
    }

    /// [`Evidence::weight`]; 0 for `computed` with nothing else.
    pub(crate) fn weight(&self) -> u64 {
        self.0.as_ref().map_or(0, |e| e.weight())
    }
}

/// The items of a domain, in the order they are taken.
#[derive(Clone, Debug)]
pub enum Items {
    /// The whole numbers of a range, in rising order; never built.
    Range(Int, Int),
    /// The items of a list.
    List(Rc<[Value]>),
    /// The items of a set, in printing order.
    Set(Rc<BTreeSet<Value>>),
    /// The characters of a text, as a reader sees them, and how many there
    /// are; each is cut from the text when it is taken.
    Text(Rc<str>, usize),
    /// The values of a type with finitely many values, in declaration order.
    Values(Vec<Value>),
}

impl Items {
    /// How many items there are: a domain's size in the size check and the
    /// case count.
    pub fn len(&self) -> Nat {
        match self {
            Items::Range(lo, hi) => range_len(lo, hi).magnitude(),
            Items::List(items) => Nat::from_usize(items.len()),
            Items::Set(items) => Nat::from_usize(items.len()),
            Items::Text(_, n) => Nat::from_usize(*n),
            Items::Values(values) => Nat::from_usize(values.len()),
        }
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len().is_zero()
    }

    /// Whether each item is a new value, charged to memory when it is taken
    /// ([`Interp::charge_item`]): the numbers of a range, the characters of a
    /// text, the values of a type. The items of a list or set are shared.
    pub fn items_are_new(&self) -> bool {
        matches!(self, Items::Range(..) | Items::Text(..) | Items::Values(_))
    }

    /// The items, in order.
    pub fn values(&self) -> ItemsIter<'_> {
        match self {
            Items::Range(lo, hi) => ItemsIter::Range(RangeIter::new(lo, hi)),
            Items::List(items) => ItemsIter::Slice(items.iter()),
            Items::Set(items) => ItemsIter::Set(items.iter()),
            Items::Text(t, _) => ItemsIter::Text(crate::unicode::graphemes(t)),
            Items::Values(values) => ItemsIter::Slice(values.iter()),
        }
    }
}

/// The iterator of [`Items::values`].
#[derive(Clone, Debug)]
pub enum ItemsIter<'a> {
    /// A range.
    Range(RangeIter),
    /// A list or the values of a type.
    Slice(std::slice::Iter<'a, Value>),
    /// A set.
    Set(std::collections::btree_set::Iter<'a, Value>),
    /// A text.
    Text(crate::unicode::Graphemes<'a>),
}

impl Iterator for ItemsIter<'_> {
    type Item = Value;

    fn next(&mut self) -> Option<Value> {
        match self {
            ItemsIter::Range(r) => r.next().map(|n| Value::Number(Rat::from_int(n))),
            ItemsIter::Slice(s) => s.next().cloned(),
            ItemsIter::Set(s) => s.next().cloned(),
            ItemsIter::Text(t) => t.next().map(|c| Value::Text(Rc::from(c))),
        }
    }
}

/// A value of the current frame with its evidence.
type Bound = Option<(Value, Ev)>;

/// The key of a remembered result: the definition and the key of each
/// argument (`value::key`).
type MemoKey = (u32, Box<[u64]>);

/// What the run knows of large values by their allocation (`call::Checked`).
type Known = crate::value::seen::Seen<call::Checked>;

/// A value and its evidence, or why evaluation stopped.
pub(crate) type Out = Result<(Value, Ev), Stop>;

/// The interpreter of one run.
pub struct Interp<'p> {
    program: &'p CheckedProgram,
    host: &'p mut Host,
    types: Rc<Types>,
    budget: Budget,
    /// The program frame first, then one frame per open call.
    frames: Vec<Vec<Bound>>,
    next_form: u32,
    memo: BTreeMap<MemoKey, (Value, Ev)>,
    /// The keys of the arguments of remembered calls.
    memo_keys: crate::value::key::Keys,
    /// False only in tests that compare runs without remembered results.
    remember: bool,
    /// True only in tests that compare the keys with the printed-form keys.
    printed_keys: bool,
    /// What the run knows of large values by their allocation: the checks
    /// they passed, whether they hold no formula (`call::Checked`).
    known: Known,
    /// The arguments being read are those of a library function that only
    /// compares them: a formula with no exact value is kept, not refused
    /// (`eval/same.rs`).
    keep_constants: bool,
    /// False only in tests that compare runs without remembering values by
    /// their allocation (`value::seen`).
    identity: bool,
    log: ToolLog,
    /// The host's clock as this run read it: read on the first `today()` or
    /// `now()`, and never again in the run.
    clock: Option<ClockReading>,
    progress: Vec<Progress>,
    /// The calls of definitions whose bodies are being evaluated.
    pending: Vec<call::Pending<'p>>,
    /// Bodies of definitions run, for tests.
    bodies: u64,
    /// The mathematics library the host installed, which `estimate` needs.
    math: Option<&'p dyn MathEngine>,
    /// Where the native stack stood when the run started (see
    /// [`Interp::stack_spent`]).
    stack_base: usize,
    /// How much native stack the run may use, in bytes.
    stack_allowance: usize,
    /// Values that may outlive every round so far (`Interp::escape`): a round
    /// in which this changes releases nothing.
    escapes: u64,
    /// Values read by walks of kept values since the last release.
    kept_reads: u64,
}

/// Where the native stack stands now: the address of a local, as a number.
/// Used only to measure how much stack a run has used, never in a result,
/// an order or a hash.
#[inline(always)]
fn stack_here() -> usize {
    let marker = 0u8;
    std::hint::black_box(&marker as *const u8 as usize)
}

/// How many values a nesting probe reads for one step (see
/// [`Interp::probe_items`]): the probe is free for the few values a small
/// build reads, and charged beyond, so that it cannot become a large loop
/// nobody pays for.
const PROBE_READS_PER_STEP: u64 = 16;

/// The error `too_deep` at `at`: a value nested deeper than
/// [`NESTING_CAP`] levels.
fn too_deep(at: Span) -> Stop {
    Diagnostic::at(ErrorKind::TooDeep, at, &[]).into()
}

impl<'p> Interp<'p> {
    fn new(program: &'p CheckedProgram, host: &'p mut Host, limits: Limits) -> Interp<'p> {
        let size = program.frame_size as usize;
        Interp {
            program,
            host,
            types: Rc::new(program.types.clone()),
            budget: Budget::new(limits),
            frames: vec![vec![None; size]],
            next_form: 0,
            memo: BTreeMap::new(),
            memo_keys: crate::value::key::Keys::new(),
            remember: true,
            printed_keys: false,
            known: Known::new(call::KNOWN_CAP),
            keep_constants: false,
            identity: true,
            log: ToolLog::new(),
            clock: None,
            progress: Vec::new(),
            pending: Vec::new(),
            bodies: 0,
            math: None,
            stack_base: stack_here(),
            stack_allowance: DEFAULT_STACK_ALLOWANCE,
            escapes: 0,
            kept_reads: 0,
        }
    }

    // -- The interface for search, prove and the engine -----------------------

    /// Evaluates `e` in the current frame: its value and evidence.
    pub fn eval_expr(&mut self, e: &CheckedExpr) -> Result<(Value, Evidence), Stop> {
        let (v, ev) = self.eval(e)?;
        Ok((v, ev.to_evidence()))
    }

    /// Evaluates a condition in the current frame: its truth, which may be
    /// unknown, and evidence.
    pub fn condition(&mut self, e: &CheckedExpr) -> Result<(Truth, Evidence), Stop> {
        let (t, ev) = self.cond(e)?;
        Ok((t, ev.to_evidence()))
    }

    /// Decides a condition in the current frame: an unknown is the error
    /// `cannot_decide`, pointing at the condition.
    pub fn truth_of(&mut self, e: &CheckedExpr) -> Result<(bool, Evidence), Stop> {
        let (b, ev) = self.decide(e)?;
        Ok((b, ev.to_evidence()))
    }

    /// The value bound to `slot` in the current frame, if it is bound.
    pub fn slot(&self, slot: Slot) -> Option<&Value> {
        self.frames
            .last()
            .and_then(|f| f.get(slot.index()))
            .and_then(|b| b.as_ref())
            .map(|(v, _)| v)
    }

    /// The evidence of the value bound to `slot` in the current frame, read
    /// without charging a step; `computed` when the slot is not bound.
    pub fn slot_evidence(&self, slot: Slot) -> Evidence {
        self.frames
            .last()
            .and_then(|f| f.get(slot.index()))
            .and_then(|b| b.as_ref())
            .map_or_else(Evidence::computed, |(_, ev)| ev.to_evidence())
    }

    /// Binds `slot` of the current frame to `value`, which rests on nothing
    /// beyond `computed` (a binder's value; the form adds its domain's
    /// evidence itself).
    pub fn set_slot(&mut self, slot: Slot, value: Value) -> Result<(), Stop> {
        self.bind(slot, value, Ev::computed())
    }

    /// Binds `slot` of the current frame to `value` with its evidence, which
    /// every read of the name then carries.
    pub fn set_slot_with(
        &mut self,
        slot: Slot,
        value: Value,
        evidence: Evidence,
    ) -> Result<(), Stop> {
        self.bind(slot, value, Ev::from_evidence(evidence))
    }

    /// Computes a binder's domain in the current frame: its items and
    /// evidence. The domain's own nodes are charged; its items are not
    /// (see [`Interp::charge_item`]).
    pub fn domain(&mut self, d: &Domain) -> Result<(Items, Evidence), Stop> {
        let (items, ev) = self.domain_ev(d)?;
        Ok((items, ev.to_evidence()))
    }

    /// Charges the memory of an item taken from `items`, when it is a new
    /// value ([`Items::items_are_new`]).
    pub fn charge_item(&mut self, items: &Items, item: &Value) -> Result<(), Stop> {
        self.charge_bytes(Self::item_cost(items, item))
    }

    /// What [`Interp::charge_item`] charges for `item`: its memory when it is
    /// a new value, otherwise nothing.
    pub fn item_cost(items: &Items, item: &Value) -> u64 {
        if items.items_are_new() {
            memory_cost(item)
        } else {
            0
        }
    }

    /// The run's meter.
    pub fn budget(&mut self) -> &mut Budget {
        &mut self.budget
    }

    /// An empty table of keys for a seen-set (`value::key`).
    pub fn new_keys(&self) -> crate::value::key::Keys {
        let keys = if self.printed_keys {
            crate::value::key::Keys::printed()
        } else {
            crate::value::key::Keys::new()
        };
        if self.identity {
            keys
        } else {
            keys.without_recent()
        }
    }

    /// Drops what the run knows of values that have died, so that the
    /// tables keep no block of theirs (`value::seen`): at the end of a round.
    pub(crate) fn forget_dead(&mut self) {
        self.known.sweep();
        self.memo_keys.sweep();
    }

    /// The limits of the run.
    pub fn limits(&self) -> &Limits {
        self.budget.limits()
    }

    /// Charges `n` steps.
    pub fn charge(&mut self, n: u64) -> Result<(), Stop> {
        self.budget.charge(n).map_err(|e| Stop::Budget(e, None))
    }

    /// Charges one case (implementation guide section 6.5): a value given to
    /// a binder, a case of list building or `repeat … for`, a round of
    /// `repeat … until`, a state taken by `search`.
    pub fn charge_case(&mut self) -> Result<(), Stop> {
        self.charge(steps::CASE)
    }

    /// Charges the memory of a value built now (`value::memory_cost`: the
    /// value itself, not the items inside it).
    pub fn charge_value(&mut self, v: &Value) -> Result<(), Stop> {
        self.charge_bytes(memory_cost(v))
    }

    /// Charges `bytes` of memory.
    pub fn charge_bytes(&mut self, bytes: u64) -> Result<(), Stop> {
        self.budget
            .charge_memory(bytes)
            .map_err(|e| Stop::Budget(e, None))
    }

    /// Charges `bytes` of memory that outlives every round, pinned
    /// (`Budget::charge_pinned`): the table of remembered results and the
    /// keys behind it, the parent links of a seen-set.
    pub fn charge_pinned(&mut self, bytes: u64) -> Result<(), Stop> {
        self.budget
            .charge_pinned(bytes)
            .map_err(|e| Stop::Budget(e, None))
    }

    /// The error `number_too_large` at `at` when `n` has more digits than
    /// the limit allows.
    pub fn check_digits(&self, n: &Rat, at: Span) -> Result<(), Stop> {
        self.budget
            .check_digits(n)
            .map_err(|e| Stop::Budget(e, Some(at)))
    }

    /// Starts a `repeat`, `search` or enumeration for the wording of
    /// `out_of_steps`.
    pub fn push_progress(&mut self, p: Progress) {
        self.progress.push(p);
    }

    /// Counts one more round, state or case of the innermost form.
    pub fn bump_progress(&mut self) {
        if let Some(p) = self.progress.last_mut() {
            match p {
                Progress::Repeat { round } => *round = round.saturating_add(1),
                Progress::Search { states } => *states = states.saturating_add(1),
                Progress::Cases { tried, .. } => *tried = tried.saturating_add(1),
            }
        }
    }

    /// Ends the innermost form, which ended normally.
    pub fn pop_progress(&mut self) {
        self.progress.pop();
    }

    /// How many forms are open.
    pub fn progress_depth(&self) -> usize {
        self.progress.len()
    }

    /// Closes the forms opened after `depth`.
    pub fn truncate_progress(&mut self, depth: usize) {
        self.progress.truncate(depth);
    }

    /// A fresh identity for one evaluation of an enumeration or a search.
    pub fn next_form_id(&mut self) -> FormId {
        let id = FormId(self.next_form);
        self.next_form = self.next_form.saturating_add(1);
        id
    }

    /// The named types of the program.
    pub fn types(&self) -> &Types {
        &self.types
    }

    /// The program being run.
    pub fn program(&self) -> &'p CheckedProgram {
        self.program
    }

    /// The stop for an error of the program.
    pub fn fail(&self, d: Diagnostic) -> Stop {
        Stop::Error(Box::new(d))
    }

    /// `estimate`, through the installed math engine (`eval/estimate.rs`):
    /// a [`Value::Estimated`] with `estimated` evidence. Without an engine
    /// the error is `math_not_installed`. Errors about the form as a whole
    /// point at its first operand here; the evaluator itself evaluates the
    /// form with the place of the word `estimate`.
    pub fn estimate(&mut self, est: &Estimate) -> Result<(Value, Evidence), Stop> {
        self.estimate_at(est.value.span, est)
    }

    // -- Inside the evaluator -------------------------------------------------

    /// The native stack guard (implementation guide section 3.2: a panic is
    /// a bug, and recursion over user-controlled depth must be bounded).
    ///
    /// Everywhere else the interpreter counts; here it measures, because a
    /// native stack overflow cannot be caught: calls are bounded by
    /// `Limits::depth`, expressions by the parser's nesting limit, but their
    /// product (10 000 calls by default, each body 200 levels deep) can need
    /// more stack than the thread has. Every recursion of
    /// the evaluator passes through [`Interp::eval_to`] or [`Interp::cond`]
    /// (or, for the names of a list building, `build_names`), which compare the stack used since the run started with the
    /// session's allowance; past it the run stops with `too_deep_calls`. The
    /// guard can fire only where the native stack would otherwise be used
    /// beyond the allowance, so a run that fits is never affected, and its
    /// steps are the same. The stack left above the allowance must hold the
    /// deepest recursion that follows a check without passing another: one
    /// expression level, a library call, and a walk of a value nested
    /// [`NESTING_CAP`] levels (comparing, printing, hashing, dropping).
    #[inline(always)]
    pub(super) fn stack_spent(&self) -> bool {
        stack_here().abs_diff(self.stack_base) > self.stack_allowance
    }

    /// The stop when the stack allowance is used up: `too_deep_calls` with
    /// the message that names the stack, at the call's name or the
    /// expression.
    #[cold]
    #[inline(never)]
    fn out_of_stack(e: &CheckedExpr) -> Stop {
        let at = match &e.kind {
            CheckedKind::Call(call) => call.name.span,
            _ => e.span,
        };
        Stop::Budget(BudgetError::Stack, Some(at))
    }

    /// Checks the nesting of a value built by the evaluator from `items`
    /// (each with the type its expression has): the value is one level more
    /// than its deepest item, and may nest at most [`NESTING_CAP`] levels;
    /// deeper is `too_deep` at `at`, the expression that built it. Only an
    /// item whose type involves `Any` is read (the checker bounds every
    /// other by its type); the values read are charged one step per
    /// [`PROBE_READS_PER_STEP`], rounded down.
    pub(crate) fn probe_items<'v>(
        &mut self,
        at: Span,
        items: impl Iterator<Item = (&'v Type, &'v Value)>,
    ) -> Result<(), Stop> {
        let mut reads = 0u64;
        for (ty, v) in items {
            if !ty.involves_any() {
                continue;
            }
            let left = self.limits().steps.saturating_sub(self.budget.steps_used());
            let allowed = left
                .saturating_add(1)
                .saturating_mul(PROBE_READS_PER_STEP)
                .saturating_sub(reads);
            let (found, read) = probe_nesting(v, NESTING_CAP.saturating_sub(1), allowed);
            reads = reads.saturating_add(read);
            match found {
                Nesting::Within => {}
                Nesting::Deeper => return Err(too_deep(at)),
                Nesting::Unfinished => break,
            }
        }
        self.charge(reads / PROBE_READS_PER_STEP)
    }

    /// Charges a value built outside the evaluator in full (a library or
    /// tool result: `value::memory_cost_deep`), and checks its nesting:
    /// deeper than [`NESTING_CAP`] is `too_deep` at `at`. The walk stops
    /// once the memory left is passed.
    pub(crate) fn charge_deep(&mut self, v: &Value, at: Span) -> Result<(), Stop> {
        let left = self
            .limits()
            .memory_bytes
            .saturating_sub(self.budget.memory_used());
        match deep_cost_capped(v, left) {
            DeepCost::Bytes(b) => self.charge_bytes(b),
            DeepCost::OverLimit => self.charge_bytes(left.saturating_add(1)),
            DeepCost::TooDeep => Err(too_deep(at)),
        }
    }

    /// One node step.
    fn node_step(&mut self) -> Result<(), Stop> {
        self.charge(steps::NODE)
    }

    fn bind(&mut self, slot: Slot, value: Value, ev: Ev) -> Result<(), Stop> {
        let place = self.frames.last_mut().and_then(|f| f.get_mut(slot.index()));
        match place {
            Some(b) => {
                *b = Some((value, ev));
                Ok(())
            }
            None => Err(internal("a slot outside its frame")),
        }
    }

    /// Evaluates an expression: its node step, then its form.
    pub(crate) fn eval(&mut self, e: &CheckedExpr) -> Out {
        let mut v = Value::Bool(false);
        let ev = self.eval_to(e, &mut v)?;
        Ok((v, ev))
    }

    /// Evaluates an expression into `dst`, giving its evidence.
    ///
    /// The forms a recursive definition passes through on every level
    /// (names, calls, arithmetic, `if`) write their value into the caller's
    /// place and are never inlined; every other form goes through
    /// [`Interp::other_to`]. This keeps the frames that are on the stack once
    /// per level of calls small, so that recursion goes deep before the
    /// stack guard stops it (implementation guide section 3.2).
    #[inline(never)]
    pub(crate) fn eval_to(&mut self, e: &CheckedExpr, dst: &mut Value) -> Result<Ev, Stop> {
        if self.stack_spent() {
            return Err(Self::out_of_stack(e));
        }
        if self.budget.charge(steps::NODE).is_err() {
            return Err(Stop::Budget(BudgetError::Steps, None));
        }
        Self::form_of(e)(self, e, dst)
    }

    /// The form of an expression whose node step is charged, into `dst`.
    #[inline(never)]
    fn kind_to(&mut self, e: &CheckedExpr, dst: &mut Value) -> Result<Ev, Stop> {
        Self::form_of(e)(self, e, dst)
    }

    /// The function that evaluates `e`'s form into a place. Choosing a
    /// function and calling it once keeps one result on the caller's frame.
    #[allow(clippy::type_complexity)]
    fn form_of(e: &CheckedExpr) -> fn(&mut Self, &CheckedExpr, &mut Value) -> Result<Ev, Stop> {
        match &e.kind {
            CheckedKind::Local(_) => Self::read_to,
            CheckedKind::Call(_) => Self::call_to,
            CheckedKind::Binary { op, .. } if !ops::is_logic(*op) => Self::binary_to,
            CheckedKind::Flat { links, .. } if !flat::is_logic(links) => Self::flat_to,
            CheckedKind::If { .. } => Self::if_to,
            CheckedKind::List(_) | CheckedKind::Record(_) | CheckedKind::Map(_) => {
                Self::collection_to
            }
            _ => Self::other_to,
        }
    }

    /// A list, record or map written out, into `dst`: its own small frame,
    /// so nesting them to the parser's limit fits a 1 MB stack (guide 3.2).
    #[inline(never)]
    fn collection_to(&mut self, e: &CheckedExpr, dst: &mut Value) -> Result<Ev, Stop> {
        let (v, ev) = match &e.kind {
            CheckedKind::List(items) => self.list(e.span, items)?,
            CheckedKind::Record(fields) => self.record(e.span, fields)?,
            CheckedKind::Map(entries) => self.map(e.span, entries)?,
            _ => return Err(internal("a list, record or map expected")),
        };
        *dst = v;
        Ok(ev)
    }

    #[inline(never)]
    fn read_to(&mut self, e: &CheckedExpr, dst: &mut Value) -> Result<Ev, Stop> {
        let CheckedKind::Local(slot) = &e.kind else {
            return Err(internal("a name expected"));
        };
        match self
            .frames
            .last()
            .and_then(|f| f.get(slot.index()))
            .and_then(|b| b.as_ref())
        {
            Some((v, ev)) => {
                *dst = v.clone();
                Ok(ev.clone())
            }
            None => Err(internal("a name read before it is bound")),
        }
    }

    /// Every other form, into `dst`.
    #[inline(never)]
    fn other_to(&mut self, e: &CheckedExpr, dst: &mut Value) -> Result<Ev, Stop> {
        let (v, ev) = self.other_form(e)?;
        *dst = v;
        Ok(ev)
    }

    /// The forms other than those [`Interp::eval_to`] dispatches itself.
    #[inline(never)]
    fn other_form(&mut self, e: &CheckedExpr) -> Out {
        match &e.kind {
            CheckedKind::Number { value, .. } => Ok((Value::Number(value.clone()), Ev::computed())),
            CheckedKind::Text(t) => Ok((Value::Text(t.clone()), Ev::computed())),
            CheckedKind::Bool(b) => Ok((Value::Bool(*b), Ev::computed())),
            CheckedKind::Quantity { value, .. } => Ok((value.clone(), Ev::computed())),
            CheckedKind::NamedValue { ty, pos } => Ok((Value::Named(*ty, *pos), Ev::computed())),
            CheckedKind::Local(_) | CheckedKind::Call(_) | CheckedKind::If { .. } => {
                let mut v = Value::Bool(false);
                let ev = self.kind_to(e, &mut v)?;
                Ok((v, ev))
            }
            CheckedKind::Field { base, field, index } => self.field(base, field.as_str(), *index),
            CheckedKind::Unary {
                op: crate::syntax::ast::UnaryOp::Neg,
                ..
            } => self.unary_value(e),
            CheckedKind::Unary { .. }
            | CheckedKind::Chain { .. }
            | CheckedKind::Contains { .. } => self.decided_value(e),
            CheckedKind::Binary { op, .. } if ops::is_logic(*op) => self.decided_value(e),
            CheckedKind::Binary { .. } => {
                let mut v = Value::Bool(false);
                let ev = self.binary_to(e, &mut v)?;
                Ok((v, ev))
            }
            CheckedKind::Flat { links, .. } if flat::is_logic(links) => self.decided_value(e),
            CheckedKind::Flat { .. } => {
                let mut v = Value::Bool(false);
                let ev = self.flat_to(e, &mut v)?;
                Ok((v, ev))
            }
            CheckedKind::List(items) => self.list(e.span, items),
            CheckedKind::Record(fields) => self.record(e.span, fields),
            CheckedKind::Map(entries) => self.map(e.span, entries),
            CheckedKind::Range {
                op_span,
                lo,
                hi,
                lo_check,
                hi_check,
            } => self.range(*op_span, lo, hi, [*lo_check, *hi_check]),
            CheckedKind::Build {
                item,
                binders,
                filter,
            } => self.build(e.span, item, binders, filter.as_deref()),
            CheckedKind::Quantified { .. } => self.quantified(e),
            CheckedKind::Repeat(r) => self.repeat(r),
            CheckedKind::Search(s) => self.search_form(e, s),
            CheckedKind::Estimate(est) => {
                let (v, ev) = self.estimate_at(e.span, est)?;
                Ok((v, Ev::from_evidence(ev)))
            }
            CheckedKind::Convert {
                op_span,
                value,
                unit,
            } => self.convert(*op_span, value, unit),
            CheckedKind::Algebra(a) => self.algebra(e, a),
            CheckedKind::Invalid => Err(internal("an expression that did not check")),
        }
    }

    /// A condition: its node step, then its truth.
    pub(crate) fn cond(&mut self, e: &CheckedExpr) -> Result<(Truth, Ev), Stop> {
        if self.stack_spent() {
            return Err(Self::out_of_stack(e));
        }
        self.node_step()?;
        self.cond_kind(e)
    }

    /// A condition decided: an unknown is `cannot_decide`.
    pub(crate) fn decide(&mut self, e: &CheckedExpr) -> Result<(bool, Ev), Stop> {
        let (t, ev) = self.cond(e)?;
        match t.to_bool() {
            Some(b) => Ok((b, ev)),
            None => Err(self.cannot_decide(e)),
        }
    }

    /// `cannot_decide` for the condition `e`.
    fn cannot_decide(&self, e: &CheckedExpr) -> Stop {
        let printed = e.print();
        // output.md section 5: an error points at the start of the smallest
        // expression that raised it, for an operator the operator (for a
        // chain, its first operator).
        let at = match &e.kind {
            CheckedKind::Binary { op_span, .. }
            | CheckedKind::Unary { op_span, .. }
            | CheckedKind::Contains { op_span, .. } => *op_span,
            CheckedKind::Chain { links, .. } => links.first().map_or(e.span, |l| l.op_span),
            // The operator of the top node of the tree it stands for.
            CheckedKind::Flat { links, .. } => links.last().map_or(e.span, |l| l.op_span),
            _ => e.span,
        };
        Diagnostic::at(ErrorKind::CannotDecide, at, &[&printed])
            .hint(0, &[])
            .into()
    }

    /// A logic form as a value: its truth, decided.
    fn decided_value(&mut self, e: &CheckedExpr) -> Out {
        let (t, ev) = self.cond_kind(e)?;
        match t.to_bool() {
            Some(b) => Ok((Value::Bool(b), ev)),
            None => Err(self.cannot_decide(e)),
        }
    }

    /// The truth of a condition whose node step is charged. `and`, `or`,
    /// `implies` and chains stop as soon as the result is known.
    fn cond_kind(&mut self, e: &CheckedExpr) -> Result<(Truth, Ev), Stop> {
        match &e.kind {
            CheckedKind::Binary { op, lhs, rhs, .. } if ops::is_logic(*op) => {
                self.logic(*op, lhs, rhs)
            }
            CheckedKind::Flat { first, links } if flat::is_logic(links) => {
                self.flat_logic(first, links)
            }
            CheckedKind::Unary {
                op: crate::syntax::ast::UnaryOp::Not,
                arg,
                ..
            } => {
                let (t, ev) = self.cond(arg)?;
                Ok((t.not(), ev))
            }
            CheckedKind::Unary { .. } => {
                let (v, ev) = self.unary_value(e)?;
                ops::truth_of_value(&v).map(|t| (t, ev))
            }
            CheckedKind::Chain { first, links } => self.chain(first, links, None),
            CheckedKind::Contains {
                op_span,
                collection,
                item,
            } => {
                let (t, ev, _) = self.contains(*op_span, collection, item)?;
                Ok((t, ev))
            }
            CheckedKind::Call(call) if same::is_truth_call(e) => self.library_truth(e, call),
            _ => {
                let mut v = Value::Bool(false);
                let ev = self.kind_to(e, &mut v)?;
                ops::truth_of_value(&v).map(|t| (t, ev))
            }
        }
    }

    fn domain_ev(&mut self, d: &Domain) -> Result<(Items, Ev), Stop> {
        match d {
            Domain::Expr(e) => {
                let (v, ev) = self.eval(e)?;
                let items = match v {
                    Value::Range(lo, hi) => Items::Range(lo, hi),
                    Value::List(items) => Items::List(items),
                    Value::Set(items) => Items::Set(items),
                    Value::Text(t) => {
                        let n = crate::unicode::grapheme_count(&t);
                        Items::Text(t, n)
                    }
                    _ => return Err(internal("a domain that is not a collection")),
                };
                Ok((items, ev))
            }
            Domain::Type { ty, .. } => match domain_values(ty, &self.types) {
                Some(values) => Ok((Items::Values(values), Ev::computed())),
                None => Err(internal("a type domain with infinitely many values")),
            },
        }
    }

    /// The memory of a remembered result with its key.
    /// The walk of the value stops once `left` bytes are passed.
    /// The key's own nodes were charged when they were made (`value::key`):
    /// the entry holds a number per argument, as a list does.
    fn memo_bytes(key: &MemoKey, value: &Value, left: u64) -> u64 {
        let args = u64::try_from(key.1.len()).unwrap_or(u64::MAX);
        let key_bytes = memory::VALUE.saturating_add(args.saturating_mul(memory::LIST_ITEM));
        let value_bytes = match deep_cost(value, left) {
            DeepCost::Bytes(b) => b,
            DeepCost::OverLimit | DeepCost::TooDeep => u64::MAX,
        };
        key_bytes.saturating_add(value_bytes)
    }

    /// The diagnostic of a stop, worded with the progress as it stands.
    fn word(&self, stop: Stop) -> Diagnostic {
        let limits = *self.budget.limits();
        match stop {
            Stop::Error(d) => *d,
            Stop::Budget(BudgetError::Steps, _) => {
                let d = Diagnostic::nowhere(ErrorKind::OutOfSteps, &[&limits.steps.to_string()]);
                match self.progress.last() {
                    None => d,
                    Some(Progress::Repeat { round }) => d.append(1, &[&round.to_string()]),
                    Some(Progress::Search { states }) => d.append(2, &[&states.to_string()]),
                    Some(Progress::Cases { form, tried }) => {
                        let n = match form {
                            CaseForm::Find => 3,
                            CaseForm::Count => 4,
                            CaseForm::All => 5,
                            CaseForm::Some => 6,
                            CaseForm::Prove => 7,
                        };
                        d.append(n, &[&tried.to_string()])
                    }
                }
            }
            Stop::Budget(BudgetError::Memory, _) => {
                Diagnostic::nowhere(ErrorKind::OutOfMemory, &[&limits.memory_bytes.to_string()])
            }
            Stop::Budget(BudgetError::ToolCalls, _) => {
                Diagnostic::nowhere(ErrorKind::OutOfToolCalls, &[&limits.tool_calls.to_string()])
            }
            Stop::Budget(BudgetError::Depth, at) => {
                Diagnostic::new(ErrorKind::TooDeepCalls, at, &[&limits.depth.to_string()])
            }
            Stop::Budget(BudgetError::Stack, at) => {
                Diagnostic::new(ErrorKind::TooDeepCalls, at, &[]).message(1, &[])
            }
            Stop::Budget(BudgetError::Digits, at) => Diagnostic::new(
                ErrorKind::NumberTooLarge,
                at,
                &[&limits.number_digits.to_string()],
            ),
        }
    }
}

//! Whether two values are one value, where their stored forms cannot tell
//! (implementation guide section 6.3, "Truth").
//!
//! Most values have one stored form per value, so two values are the same
//! exactly when `Value`'s `Eq` says so. So do formulas printed in the
//! canonical form of a polynomial or a fraction of polynomials with a symbol
//! (`FormulaValue::canonical`, from the `simplify` that prints them). Any other
//! formula is open: one with a function or a root in it (`sin(x)^2 +
//! cos(x)^2`, `sqrt(x^2)`, `pi`'s `sqrt(pi^2)`, `exp(1)`, a mixed radical), and
//! so is a quantity whose number carries such a constant (`pi * 2 m`). Two
//! stored forms of which one at least holds an open formula can be one value:
//! wherever a result depends on whether two values are the same, they are
//! decided here, as `=` decides them: by `formula::compare_eq`, and for two
//! constants also by bounds that do not meet, the fixed ones
//! (`formula::const_bounds`) or the engine's refined to [`ENCLOSE_DIGITS`];
//! what none decides is unknown. Collections are decided item by item.
//!
//! Every decision is charged as the comparison it is: one step per pair of
//! values handed to it ([`DECISION`]), the bounds one step per formula node,
//! once per value of an operation, and `compare_eq` what it charges. Two
//! values that hold no open formula are compared by their stored forms, for
//! free, as before, and so is a plain number outside the bounds of a
//! constant, found by a search on the order where there are many.
//!
//! An operation that holds no open formula takes none of these paths: the
//! look for one is a walk counted by the walk meter, as for formulas where a
//! number is needed, and only the functions in [`need`] look.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::budget::walk::{spent, tick};
use crate::fixed_hash::{FixedHashMap, FixedHashSet};
use crate::formula::{self, Formula, FormulaError};
use crate::library::scaled;
use crate::num::Rat;
use crate::syntax::{Diagnostic, ErrorKind, Span};
use crate::truth::Truth;
use crate::value::{RangeIter, Value, as_formula};

use super::{Interp, Known, Stop};

/// Whether `v` is itself open: a formula not printed in a canonical form,
/// or a quantity whose constant is a formula.
pub(super) fn is_open(v: &Value) -> bool {
    match v {
        Value::Formula(f) => !f.canonical(),
        Value::Scaled(s) => !scaled::orders_exactly(s),
        _ => false,
    }
}

/// Whether an open formula is anywhere in `v`. The items of each collection
/// count against the walk meter (`budget::walk`), as for
/// [`super::formula::has_formula`]; a collection shared at several places is
/// walked once, and a large collection found to hold none is remembered by
/// its allocation, and met again counts one value.
pub(super) fn has_open(v: &Value, known: &mut Known) -> bool {
    has_open_in(v, known, &mut FixedHashSet::default(), true)
}

/// The address of the allocation of a list, set, map or record.
fn collection_address(v: &Value) -> Option<usize> {
    match v {
        Value::List(x) => Some(Rc::as_ptr(x).cast::<()>() as usize),
        Value::Set(x) => Some(Rc::as_ptr(x).cast::<()>() as usize),
        Value::Map(x) => Some(Rc::as_ptr(x).cast::<()>() as usize),
        Value::Record(x) => Some(Rc::as_ptr(x).cast::<()>() as usize),
        _ => None,
    }
}

fn has_open_in(v: &Value, known: &mut Known, seen: &mut FixedHashSet<usize>, root: bool) -> bool {
    let n = |len: usize| u64::try_from(len).unwrap_or(u64::MAX);
    if !root && let Some(at) = collection_address(v) {
        // Met before in this walk, which goes on: it held none.
        if !seen.insert(at) {
            return false;
        }
    }
    let large = super::call::is_large(v);
    if large && known.get(v).is_some_and(|c| c.no_open) {
        tick(1);
        return false;
    }
    let mut inner = |x: &Value| has_open_in(x, known, seen, false);
    let found = match v {
        Value::Formula(_) | Value::Scaled(_) => is_open(v),
        Value::List(items) => tick(n(items.len())) && items.iter().any(&mut inner),
        Value::Set(items) => tick(n(items.len())) && items.iter().any(&mut inner),
        Value::Record(r) => tick(n(r.fields().len())) && r.fields().iter().any(|(_, x)| inner(x)),
        Value::Map(entries) => {
            tick(n(entries.len()).saturating_mul(2))
                && entries.iter().any(|(k, x)| inner(k) || inner(x))
        }
        _ => false,
    };
    if large && !found && !spent() {
        super::call::note_no_open(known, v);
    }
    found
}

/// Whether a formula with a symbol other than `pi` is anywhere in `v`. Only
/// for the wording of an error, after a decision: the walk is that of the
/// decision.
fn has_symbol(v: &Value) -> bool {
    match v {
        Value::Formula(f) => !formula::only_pi(f.formula()),
        Value::List(items) => items.iter().any(has_symbol),
        Value::Set(items) => items.iter().any(has_symbol),
        Value::Record(r) => r.fields().iter().any(|(_, x)| has_symbol(x)),
        Value::Map(m) => m.iter().any(|(k, x)| has_symbol(k) || has_symbol(x)),
        _ => false,
    }
}

/// What one operation found for its numbers, so that each is bounded once:
/// the bounds by stored form, the fixed bounds of shared parts, and, for
/// formulas with a symbol, the operation's assignment of values to its
/// symbols at the points of [`point`] and the bounds of each formula there.
#[derive(Default)]
pub(super) struct Bounds {
    forms: FixedHashMap<Value, Option<(Rat, Rat)>>,
    shared: formula::SharedBounds,
    /// The symbols of the operation in name order; `None` before they are
    /// gathered.
    names: Option<Vec<formula::Symbol>>,
    at_points: FixedHashMap<(Value, usize), Option<(Rat, Rat)>>,
    /// The steps spent on bounding each value, out of its one [`SHARE`].
    spent: FixedHashMap<Value, u64>,
}

fn is_number(v: &Value) -> bool {
    matches!(v, Value::Number(_) | Value::Exact(_) | Value::Formula(_))
}

fn is_sized(v: &Value) -> bool {
    matches!(v, Value::Quantity(_) | Value::Scaled(_))
}

fn dimension(v: &Value) -> Option<&crate::library::Dimension> {
    match v {
        Value::Quantity(q) => Some(q.dimension()),
        Value::Scaled(s) => Some(s.dimension()),
        _ => None,
    }
}

/// Whether the number `r` lies outside the bounds `b`.
fn outside(r: &Rat, b: &Option<(Rat, Rat)>) -> bool {
    match b {
        Some((lo, hi)) => r < lo || r > hi,
        None => false,
    }
}

/// Whether two bounds leave no value in common.
pub(super) fn apart(a: &Option<(Rat, Rat)>, b: &Option<(Rat, Rat)>) -> bool {
    match (a, b) {
        (Some((alo, ahi)), Some((blo, bhi))) => alo > bhi || blo > ahi,
        _ => false,
    }
}

/// The most whole numbers of a range that `contains` decides against a
/// constant inside its bounds.
const RANGE_CANDIDATES: u64 = 64;

/// The precisions, in digits, to which a decision refines the engine's
/// bounds on the difference of two constants before it gives up: a fixed cap,
/// so that a pair that is one value costs a bounded number of steps.
pub(super) const ENCLOSE_DIGITS: [u64; 2] = [20, 40];

/// The steps the decision of one pair may use after `compare_eq`, and the
/// engine's bounds on one value: past them there is no verdict. Counted
/// steps only, so the result is the same on every machine.
pub(super) const SHARE: u64 = 4_000;

/// The digits to which the engine bounds a formula with a symbol at a point,
/// for telling the items of a collection apart.
const POINT_DIGITS: u64 = 12;

/// How many points [`Interp::differ_at_points`] tries.
const POINTS: usize = 3;

/// The value the `i`-th symbol, in name order, takes at point `k`: small
/// positive fractions `1/3 + i/7`, negative ones `-2/5 - i/3`, larger values
/// `7/2 + 3i/2`; never 0 or 1, and different for each symbol. The choice
/// affects only how often two formulas are told apart, never soundness.
pub(super) fn point(k: usize, i: usize) -> Rat {
    let i = Rat::from_u64(u64::try_from(i).unwrap_or(u64::MAX));
    let frac = |n: i64, d: i64| {
        Rat::new(crate::num::Int::from_i64(n), crate::num::Int::from_i64(d))
            .unwrap_or_else(|_| Rat::one())
    };
    match k {
        0 => &frac(1, 3) + &(&i * &frac(1, 7)),
        1 => &frac(-2, 5) - &(&i * &frac(1, 3)),
        _ => &frac(7, 2) + &(&i * &frac(3, 2)),
    }
}

/// The steps a pair of values handed to a decision costs, besides what the
/// bounds and `compare_eq` charge.
const DECISION: u64 = 1;

/// Two values whose sameness a result depends on and no method decides.
pub(super) type Pair = (Value, Value);

/// Classes of values by value: for each value, the position of the first
/// value that is the same, and the first pair that could not be decided.
pub(super) struct Classes {
    pub(super) of: Vec<usize>,
    pub(super) undecided: Option<(usize, usize)>,
}

impl Interp<'_> {
    /// Whether an open formula is anywhere in `v`, as [`has_open`] finds it.
    pub(crate) fn holds_open(&mut self, v: &Value) -> bool {
        has_open(v, &mut self.known)
    }

    /// `cannot_decide` for two values whose sameness a result depends on:
    /// `cannot decide whether pi = sqrt(pi^2)`. The hint of `cannot_decide`
    /// speaks of symbols; it is left out here.
    pub(super) fn undecided_stop(&self, at: Span, a: &Value, b: &Value) -> Stop {
        let printed = format!(
            "{} = {}",
            a.answer_text(self.types()),
            b.answer_text(self.types())
        );
        let d = Diagnostic::at(ErrorKind::CannotDecide, at, &[&printed]);
        if has_symbol(a) || has_symbol(b) {
            // With values for the symbols the pair can be decided.
            d.hint(0, &[]).into()
        } else {
            d.into()
        }
    }

    /// The stop for an error of the formula code while deciding.
    fn same_stop(&self, err: FormulaError, at: Span) -> Stop {
        self.formula_stop(err, at, "")
    }

    /// The bounds of a number or the size in base units of a quantity: a
    /// plain number for free, a constant one step per node, once.
    fn same_bounds(
        &mut self,
        v: &Value,
        cache: &mut Bounds,
        at: Span,
    ) -> Result<Option<(Rat, Rat)>, Stop> {
        let key = match v {
            Value::Number(r) => return Ok(Some((r.clone(), r.clone()))),
            Value::Quantity(q) => {
                let r = q.base_value();
                return Ok(Some((r.clone(), r.clone())));
            }
            Value::Formula(_) | Value::Exact(_) | Value::Scaled(_) => v,
            _ => return Ok(None),
        };
        if let Some(b) = cache.forms.get(key) {
            return Ok(b.clone());
        }
        let f = match v {
            Value::Scaled(s) => Some(s.base_formula()),
            _ => as_formula(v),
        };
        let b = match f {
            Some(f) => self
                .item_share(v, cache, |i, cache| {
                    match i.shared_bounds(&f, cache, at)? {
                        Some(b) => Ok(Some(b)),
                        // A constant the fixed bounds do not reach (`2^(1/3)`,
                        // `exp(1)^4`): the engine's bounds on it, once.
                        None if formula::only_pi(&f) => i.engine_bounds(&f, at),
                        None => Ok(None),
                    }
                })?
                .flatten(),
            None => None,
        };
        cache.forms.insert(key.clone(), b.clone());
        Ok(b)
    }

    /// Runs `f`, work of bounding the value `v`, within what is left of
    /// the one [`SHARE`] of steps that bounding `v` may use in this
    /// operation, at every point together: `None` once it is spent.
    fn item_share<T>(
        &mut self,
        v: &Value,
        cache: &mut Bounds,
        f: impl FnOnce(&mut Self, &mut Bounds) -> Result<T, Stop>,
    ) -> Result<Option<T>, Stop> {
        let spent = cache.spent.get(v).copied().unwrap_or(0);
        let left = SHARE.saturating_sub(spent);
        if left == 0 {
            return Ok(None);
        }
        let before = self.budget.steps_used();
        let end = before.saturating_add(left);
        let found = crate::prove::within(self, end, |i| f(i, cache))?;
        let used = self.budget.steps_used().saturating_sub(before);
        cache.spent.insert(v.clone(), spent.saturating_add(used));
        Ok(found)
    }

    /// The fixed bounds of a value, within [`SHARE`] steps: none past them.
    fn shared_bounds(
        &mut self,
        f: &Formula,
        cache: &mut Bounds,
        at: Span,
    ) -> Result<Option<(Rat, Rat)>, Stop> {
        let end = self.budget.steps_used().saturating_add(SHARE);
        let shared = &mut cache.shared;
        let found = crate::prove::within(self, end, |i| {
            formula::const_bounds_shared(f, &mut i.budget, shared).map_err(|e| i.same_stop(e, at))
        })?;
        Ok(found.flatten())
    }

    /// The engine's bounds on a constant at the first precision of
    /// [`ENCLOSE_DIGITS`], within [`SHARE`] steps: none past them, or for a
    /// value the engine cannot bound, such as one not defined.
    fn engine_bounds(&mut self, f: &Formula, at: Span) -> Result<Option<(Rat, Rat)>, Stop> {
        let first = ENCLOSE_DIGITS.first().copied().unwrap_or(20);
        self.engine_bounds_at(f, first, at)
    }

    /// [`Interp::engine_bounds`] at `digits` digits.
    fn engine_bounds_at(
        &mut self,
        f: &Formula,
        digits: u64,
        at: Span,
    ) -> Result<Option<(Rat, Rat)>, Stop> {
        let end = self.budget.steps_used().saturating_add(SHARE);
        let found = crate::prove::within(self, end, |i| {
            i.refine_at(f, &[digits], 0, at, |e| {
                Some((e.lower.clone(), e.upper.clone()))
            })
        })?;
        Ok(found.flatten())
    }

    /// The symbols of the formulas in `values`, in name order: one
    /// assignment of values for a whole operation. Charged as the formula
    /// code charges a walk.
    pub(super) fn assign(
        &mut self,
        values: &[&Value],
        cache: &mut Bounds,
        at: Span,
    ) -> Result<(), Stop> {
        let mut names = std::collections::BTreeSet::new();
        let mut stack: Vec<&Value> = values.to_vec();
        // Within one share for the whole operation: past it the names found
        // so far are the assignment, and a formula with a symbol left out
        // has no bounds at a point.
        let end = self.budget.steps_used().saturating_add(SHARE);
        while let Some(v) = stack.pop() {
            match v {
                Value::Formula(f) if !formula::only_pi(f.formula()) => {
                    let found = crate::prove::within(self, end, |i| {
                        formula::symbols(f.formula(), &mut i.budget).map_err(|e| i.same_stop(e, at))
                    })?;
                    let Some(found) = found else {
                        break;
                    };
                    names.extend(found.into_iter().filter(|s| s.name() != "pi"));
                }
                Value::List(items) => stack.extend(items.iter()),
                Value::Set(items) => stack.extend(items.iter()),
                Value::Record(r) => stack.extend(r.fields().iter().map(|(_, x)| x)),
                Value::Map(m) => {
                    for (k, x) in m.iter() {
                        stack.push(k);
                        stack.push(x);
                    }
                }
                _ => {}
            }
        }
        cache.names = Some(names.into_iter().collect());
        Ok(())
    }

    /// The bounds of a number at point `k` of the operation's assignment: a
    /// number or a constant has its own bounds at every point; a formula
    /// with a symbol is given the values of the point and bounded, by the
    /// fixed bounds when they are narrow, else by the engine. `None` when
    /// it is not defined there, or with no assignment.
    fn point_bounds(
        &mut self,
        v: &Value,
        k: usize,
        cache: &mut Bounds,
        at: Span,
    ) -> Result<Option<(Rat, Rat)>, Stop> {
        let f = match v {
            Value::Formula(f) if !formula::only_pi(f.formula()) => f.formula().clone(),
            _ => return self.same_bounds(v, cache, at),
        };
        let Some(names) = cache.names.clone() else {
            return Ok(None);
        };
        let key = (v.clone(), k);
        if let Some(b) = cache.at_points.get(&key) {
            return Ok(b.clone());
        }
        let map: std::collections::BTreeMap<_, _> = names
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), Formula::num(point(k, i))))
            .collect();
        let b = self
            .item_share(v, cache, |i, cache| {
                match formula::substitute_all(&f, &map, &mut i.budget) {
                    // The engine first, at a few digits: enough to tell
                    // apart formulas that differ at the point.
                    Ok(g) if formula::only_pi(&g) => {
                        match i.engine_bounds_at(&g, POINT_DIGITS, at)? {
                            Some(b) => Ok(Some(b)),
                            None => i.shared_bounds(&g, cache, at),
                        }
                    }
                    Err(e @ FormulaError::Budget(_)) => Err(i.same_stop(e, at)),
                    _ => Ok(None),
                }
            })?
            .flatten();
        cache.at_points.insert(key, b.clone());
        Ok(b)
    }

    /// `compare_eq` on two numbers given as formulas, then for two constants
    /// the engine's bounds on their difference ([`Interp::enclose_eq`]): an
    /// error other than the budget's leaves the question unknown.
    fn same_numbers(&mut self, a: &Formula, b: &Formula, at: Span) -> Result<Truth, Stop> {
        // `compare_eq`, exactly as `=` runs it.
        let t = match formula::compare_eq(a, b, &mut self.budget) {
            Ok(t) => t,
            Err(err @ FormulaError::Budget(_)) => return Err(self.same_stop(err, at)),
            Err(_) => Truth::Unknown,
        };
        if t != Truth::Unknown {
            return Ok(t);
        }
        self.beyond_compare_eq(a, b, at)
    }

    /// The steps after `compare_eq` on a pair `=` left unknown, within
    /// [`SHARE`] steps: for two constants, fixed bounds that do not meet,
    /// then the engine's bounds on the difference ([`Interp::enclose_eq`]);
    /// for formulas with a symbol, a point that tells them apart
    /// ([`Interp::differ_at_points`]). Past the share there is no verdict,
    /// and the pair is unknown.
    pub(super) fn beyond_compare_eq(
        &mut self,
        a: &Formula,
        b: &Formula,
        at: Span,
    ) -> Result<Truth, Stop> {
        let end = self.budget.steps_used().saturating_add(SHARE);
        let found = crate::prove::within(self, end, |i| {
            if formula::only_pi(a) && formula::only_pi(b) {
                let ba = formula::const_bounds(a, &mut i.budget).map_err(|e| i.same_stop(e, at))?;
                if ba.is_some() {
                    let bb =
                        formula::const_bounds(b, &mut i.budget).map_err(|e| i.same_stop(e, at))?;
                    if apart(&ba, &bb) {
                        return Ok(Truth::False);
                    }
                }
                // The generalised difference, within half of the share, as
                // it can be costly; then the engine's bounds.
                let half = i.budget.steps_used().saturating_add(SHARE / 2);
                let by_number = crate::prove::within(i, half, |k| {
                    formula::differ_by_a_number(a, b, &mut k.budget).map_err(|e| k.same_stop(e, at))
                })?;
                if by_number == Some(true) {
                    return Ok(Truth::False);
                }
                return i.enclose_eq(a, b, at);
            }
            Ok(if i.differ_at_points(a, b, at)? {
                Truth::False
            } else {
                Truth::Unknown
            })
        })?;
        Ok(found.unwrap_or(Truth::Unknown))
    }

    /// Whether two formulas with a symbol other than `pi` are shown to be
    /// different formulas at one of the points of [`point`]: every symbol
    /// given its value there by the substitution of `with`, the two
    /// constants that result are different by `compare_eq`, by bounds that
    /// do not meet, or by the engine's bounds on their difference at the
    /// first precision of [`ENCLOSE_DIGITS`], and both are defined. A point where the
    /// substitution fails, or a side is not defined, is skipped. Never shows
    /// two formulas the same.
    pub(super) fn differ_at_points(
        &mut self,
        a: &Formula,
        b: &Formula,
        at: Span,
    ) -> Result<bool, Stop> {
        if formula::only_pi(a) && formula::only_pi(b) {
            return Ok(false);
        }
        let stop = |s: &Self, err: FormulaError| s.same_stop(err, at);
        let mut names = formula::symbols(a, &mut self.budget).map_err(|e| stop(self, e))?;
        names.extend(formula::symbols(b, &mut self.budget).map_err(|e| stop(self, e))?);
        names.retain(|s| s.name() != "pi");
        for k in 0..POINTS {
            let map: std::collections::BTreeMap<_, _> = names
                .iter()
                .enumerate()
                .map(|(i, s)| (s.clone(), Formula::num(point(k, i))))
                .collect();
            let (sa, sb) = match (
                formula::substitute_all(a, &map, &mut self.budget),
                formula::substitute_all(b, &map, &mut self.budget),
            ) {
                (Ok(x), Ok(y)) => (x, y),
                (Err(e @ FormulaError::Budget(_)), _) | (_, Err(e @ FormulaError::Budget(_))) => {
                    return Err(stop(self, e));
                }
                _ => continue,
            };
            // `compare_eq` may say different from parts left as atoms:
            // then both sides must be shown defined.
            match formula::compare_eq(&sa, &sb, &mut self.budget) {
                Ok(Truth::True) => continue,
                Ok(Truth::False) => {
                    if self.defined(&sa, at)? && self.defined(&sb, at)? {
                        return Ok(true);
                    }
                    continue;
                }
                Ok(Truth::Unknown) => {}
                Err(e @ FormulaError::Budget(_)) => return Err(stop(self, e)),
                Err(_) => continue,
            }
            // Bounds, fixed or the engine's, exist only for a defined value.
            let ba = formula::const_bounds(&sa, &mut self.budget).map_err(|e| stop(self, e))?;
            let bb = formula::const_bounds(&sb, &mut self.budget).map_err(|e| stop(self, e))?;
            if apart(&ba, &bb) {
                return Ok(true);
            }
            // At a point, the first precision only.
            let first = ENCLOSE_DIGITS.get(..1).unwrap_or(&[]);
            if self.enclose_eq_at(&sa, &sb, first, at)? == Truth::False {
                return Ok(true);
            }
            // The generalised difference, from parts left as atoms: both
            // sides must be shown defined.
            if formula::differ_by_a_number(&sa, &sb, &mut self.budget).map_err(|e| stop(self, e))?
                && self.defined(&sa, at)?
                && self.defined(&sb, at)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether a constant is defined on the reals: it has fixed bounds, or
    /// the engine bounds it.
    fn defined(&mut self, f: &Formula, at: Span) -> Result<bool, Stop> {
        if formula::const_bounds(f, &mut self.budget)
            .map_err(|e| self.same_stop(e, at))?
            .is_some()
        {
            return Ok(true);
        }
        let first = ENCLOSE_DIGITS.get(..1).unwrap_or(&[]);
        Ok(self.refine_at(f, first, 0, at, |_| Some(()))?.is_some())
    }

    /// Whether two constants (no symbol but `pi`) are one value, from the
    /// engine's bounds on their difference, refined only to
    /// [`ENCLOSE_DIGITS`]: different once the bounds leave zero, the same
    /// when they are the point zero; otherwise unknown. Other formulas are
    /// unknown. The engine's work is charged as for `estimate`.
    pub(super) fn enclose_eq(&mut self, a: &Formula, b: &Formula, at: Span) -> Result<Truth, Stop> {
        self.enclose_eq_at(a, b, &ENCLOSE_DIGITS, at)
    }

    /// [`Interp::enclose_eq`] at the precisions `levels`.
    fn enclose_eq_at(
        &mut self,
        a: &Formula,
        b: &Formula,
        levels: &[u64],
        at: Span,
    ) -> Result<Truth, Stop> {
        if !formula::only_pi(a) || !formula::only_pi(b) {
            return Ok(Truth::Unknown);
        }
        let diff = Formula::minus(a.clone(), b.clone());
        let found = self.refine_at(&diff, levels, 0, at, |e| {
            if e.lower.signum() > 0 || e.upper.signum() < 0 {
                Some(Truth::False)
            } else if e.lower.is_zero() && e.upper.is_zero() {
                Some(Truth::True)
            } else {
                None
            }
        })?;
        Ok(found.unwrap_or(Truth::Unknown))
    }

    /// Two numbers or two quantities of different stored forms.
    fn same_leaves(
        &mut self,
        a: &Value,
        b: &Value,
        cache: &mut Bounds,
        at: Span,
    ) -> Result<Truth, Stop> {
        if !is_open(a) && !is_open(b) {
            return Ok(Truth::False);
        }
        if is_sized(a) && is_sized(b) && dimension(a) != dimension(b) {
            return Ok(Truth::False);
        }
        let ba = self.same_bounds(a, cache, at)?;
        let bb = self.same_bounds(b, cache, at)?;
        if apart(&ba, &bb) {
            return Ok(Truth::False);
        }
        if is_number(a) && is_number(b) {
            let (Some(fa), Some(fb)) = (as_formula(a), as_formula(b)) else {
                return Ok(Truth::Unknown);
            };
            return self.same_numbers(&fa, &fb, at);
        }
        // Two quantities, as `=` compares them (`eval/scaled.rs`): by their
        // sizes in base units, the difference in its canonical form first.
        // The sizes in base units, and the canonical form of their
        // difference, as `=` computes them (`eval/scaled.rs`).
        let x = scaled::base_number(a, &mut self.budget).map_err(|e| self.same_stop(e, at))?;
        let y = scaled::base_number(b, &mut self.budget).map_err(|e| self.same_stop(e, at))?;
        let (Some(fx), Some(fy)) = (as_formula(&x), as_formula(&y)) else {
            return Ok(Truth::Unknown);
        };
        match scaled::number_value(&Formula::minus(fx.clone(), fy.clone()), &mut self.budget) {
            Ok(Value::Number(d)) => return Ok(Truth::from_bool(d.is_zero())),
            Ok(Value::Exact(_)) => return Ok(Truth::False),
            Err(err @ FormulaError::Budget(_)) => return Err(self.same_stop(err, at)),
            _ => {}
        }
        self.same_numbers(&fx, &fy, at)
    }

    /// Whether `a` and `b`, two values of one type, are the same value:
    /// true when their stored forms are equal; otherwise decided item by
    /// item, an open number or quantity as `=` decides it. False
    /// as soon as one part is decided different.
    pub(super) fn same_value(
        &mut self,
        a: &Value,
        b: &Value,
        cache: &mut Bounds,
        at: Span,
    ) -> Result<Truth, Stop> {
        if a == b {
            return Ok(Truth::True);
        }
        match (a, b) {
            _ if (is_number(a) && is_number(b)) || (is_sized(a) && is_sized(b)) => {
                self.same_leaves(a, b, cache, at)
            }
            (Value::List(x), Value::List(y)) => {
                if x.len() != y.len() {
                    return Ok(Truth::False);
                }
                self.same_all(x.iter().zip(y.iter()), cache, at)
            }
            (Value::Range(lo, hi), Value::List(list))
            | (Value::List(list), Value::Range(lo, hi)) => {
                let numbers: Vec<Value> = RangeIter::new(lo, hi)
                    .take(list.len().saturating_add(1))
                    .map(|n| Value::Number(Rat::from_int(n)))
                    .collect();
                if numbers.len() != list.len() {
                    return Ok(Truth::False);
                }
                self.same_all(numbers.iter().zip(list.iter()), cache, at)
            }
            (Value::Record(x), Value::Record(y)) => self.same_all(
                x.fields()
                    .iter()
                    .map(|(_, v)| v)
                    .zip(y.fields().iter().map(|(_, v)| v)),
                cache,
                at,
            ),
            (Value::Set(x), Value::Set(y)) => {
                if x.len() != y.len() {
                    return Ok(Truth::False);
                }
                let mut out = Truth::True;
                for item in x.iter() {
                    if y.contains(item) {
                        continue;
                    }
                    match self.match_in(item, y.iter(), cache, at)? {
                        (Some(_), _) => {}
                        (None, Some(_)) => out = Truth::Unknown,
                        (None, None) => return Ok(Truth::False),
                    }
                }
                Ok(out)
            }
            (Value::Map(x), Value::Map(y)) => {
                if x.len() != y.len() {
                    return Ok(Truth::False);
                }
                let mut out = Truth::True;
                for (k, v) in x.iter() {
                    let other = match y.get(k) {
                        Some(w) => Some(w),
                        None => match self.match_in(k, y.keys(), cache, at)? {
                            (Some(key), _) => y.get(key),
                            (None, Some(_)) => {
                                out = Truth::Unknown;
                                continue;
                            }
                            (None, None) => return Ok(Truth::False),
                        },
                    };
                    let Some(w) = other else {
                        return Ok(Truth::False);
                    };
                    match self.same_value(v, w, cache, at)? {
                        Truth::True => {}
                        Truth::Unknown => out = Truth::Unknown,
                        Truth::False => return Ok(Truth::False),
                    }
                }
                Ok(out)
            }
            _ => Ok(Truth::False),
        }
    }

    /// Pairs of items: false at the first pair decided different, unknown
    /// when some pair is undecided, otherwise true.
    fn same_all<'v>(
        &mut self,
        pairs: impl Iterator<Item = (&'v Value, &'v Value)>,
        cache: &mut Bounds,
        at: Span,
    ) -> Result<Truth, Stop> {
        let mut out = Truth::True;
        for (x, y) in pairs {
            match self.same_value(x, y, cache, at)? {
                Truth::True => {}
                Truth::Unknown => out = Truth::Unknown,
                Truth::False => return Ok(Truth::False),
            }
        }
        Ok(out)
    }

    /// The first of `candidates` that is the same value as `x`, and the
    /// first before it, or of all when none is, that could not be decided.
    /// Of the members of a set or the keys of a map, which are different
    /// values, at most one is the same as `x`.
    pub(super) fn match_in<'v>(
        &mut self,
        x: &Value,
        candidates: impl Iterator<Item = &'v Value>,
        cache: &mut Bounds,
        at: Span,
    ) -> Result<(Option<&'v Value>, Option<&'v Value>), Stop> {
        let mut unknown = None;
        let candidates: Vec<&'v Value> = candidates.collect();
        if cache.names.is_none() {
            // One assignment for the whole operation: the symbols of `x`
            // and of every candidate.
            let mut all: Vec<&Value> = Vec::with_capacity(candidates.len().saturating_add(1));
            all.push(x);
            all.extend(candidates.iter().copied());
            self.assign(&all, cache, at)?;
        }
        let x_open = has_open(x, &mut self.known);
        for c in candidates {
            if c == x {
                return Ok((Some(c), unknown));
            }
            // Left out for free: two plain values of different stored forms,
            // and a pair the cheap test shows different.
            if !x_open && !has_open(c, &mut self.known) {
                continue;
            }
            if !self.could_match(c, x, cache, at)? {
                continue;
            }
            match self.pair_decision(c, x, cache, at)? {
                Truth::True => return Ok((Some(c), unknown)),
                Truth::Unknown => {
                    unknown.get_or_insert(c);
                }
                Truth::False => {}
            }
        }
        Ok((None, unknown))
    }

    /// One pair decision of an operation: [`DECISION`] and
    /// [`Interp::same_value`], which decides the pair as `=` does.
    fn pair_decision(
        &mut self,
        a: &Value,
        b: &Value,
        cache: &mut Bounds,
        at: Span,
    ) -> Result<Truth, Stop> {
        self.charge(DECISION)?;
        self.same_value(a, b, cache, at)
    }

    /// `lo..hi contains x` for a number `x` with a constant: true when a
    /// whole number of the range inside the bounds of `x` is decided the same
    /// as it, false when none is or there are none, otherwise unknown. With
    /// no bounds, or more than [`RANGE_CANDIDATES`] whole numbers inside
    /// them, it is unknown unless the range is empty.
    pub(super) fn range_contains_constant(
        &mut self,
        lo: &crate::num::Int,
        hi: &crate::num::Int,
        x: &Value,
        at: Span,
    ) -> Result<Truth, Stop> {
        if lo > hi || !is_number(x) {
            return Ok(Truth::False);
        }
        let mut cache = Bounds::default();
        let Some((blo, bhi)) = self.same_bounds(x, &mut cache, at)? else {
            return Ok(Truth::Unknown);
        };
        let first = blo.ceil().max(lo.clone());
        let last = bhi.floor().min(hi.clone());
        if first > last {
            return Ok(Truth::False);
        }
        let count = &(&last - &first) + &crate::num::Int::one();
        if count > crate::num::Int::from_u64(RANGE_CANDIDATES) {
            return Ok(Truth::Unknown);
        }
        let numbers: Vec<Value> = RangeIter::new(&first, &last)
            .map(|n| Value::Number(Rat::from_int(n)))
            .collect();
        Ok(match self.match_in(x, numbers.iter(), &mut cache, at)? {
            (Some(_), _) => Truth::True,
            (None, Some(_)) => Truth::Unknown,
            (None, None) => Truth::False,
        })
    }
}

/// With at most this many open values in an operation, each is looked at
/// against every earlier value, by a cheap test that charges nothing but the
/// bounds; with more, the values are indexed first ([`Groups`]).
const LINEAR_OPEN: usize = 16;

/// The numbers and quantities of a value at its places (its leaves), in
/// order, and a key of the rest: two values with different keys are never
/// the same. `None` when the value holds a range below its top, which may
/// equal a list of another shape.
fn shape<'v>(v: &'v Value, leaves: &mut Vec<&'v Value>, key: &mut String) -> Option<()> {
    match v {
        _ if is_number(v) => {
            key.push('N');
            leaves.push(v);
        }
        Value::Quantity(_) | Value::Scaled(_) => {
            key.push_str(&format!("Q{:?}", dimension(v)));
            leaves.push(v);
        }
        Value::List(items) => {
            key.push('[');
            for x in items.iter() {
                shape(x, leaves, key)?;
                key.push(',');
            }
            key.push(']');
        }
        Value::Record(r) => {
            key.push('(');
            for (name, x) in r.fields() {
                key.push_str(name.as_str());
                key.push(':');
                shape(x, leaves, key)?;
                key.push(',');
            }
            key.push(')');
        }
        // Not looked into: their order is by stored form.
        Value::Set(items) => key.push_str(&format!("S{}", items.len())),
        Value::Map(entries) => key.push_str(&format!("M{}", entries.len())),
        Value::Range(..) => return None,
        other => key.push_str(&format!("{other:?}")),
    }
    Some(())
}

/// The values met at one place of the values of one key, so that the values
/// that may be the same as a new one are found without looking at the
/// others.
#[derive(Default)]
struct Slot<'v> {
    /// Plain values, by stored form.
    plain: BTreeMap<&'v Value, Vec<usize>>,
    /// Plain formulas, which an open formula may equal.
    formulas: Vec<usize>,
    /// Open values with bounds, by their lower bound, with the upper; and
    /// the widest bounds among them.
    bounded: BTreeMap<Rat, Vec<(Rat, usize)>>,
    width: Rat,
    /// Open values with no bounds.
    unbounded: Vec<usize>,
}

impl<'v> Slot<'v> {
    fn add(&mut self, i: usize, leaf: &'v Value, bounds: Option<Option<(Rat, Rat)>>) {
        match bounds {
            Some(Some((lo, hi))) => {
                let w = &hi - &lo;
                if w > self.width {
                    self.width = w;
                }
                self.bounded.entry(lo).or_default().push((hi, i));
            }
            Some(None) => self.unbounded.push(i),
            None => {
                if matches!(leaf, Value::Formula(_)) {
                    self.formulas.push(i);
                }
                self.plain.entry(leaf).or_default().push(i);
            }
        }
    }

    /// The open values whose bounds meet `[lo, hi]`.
    fn meeting(&self, lo: &Rat, hi: &Rat, out: &mut Vec<usize>) {
        let from = lo - &self.width;
        if from > *hi {
            return;
        }
        for (_, entries) in self.bounded.range(from..=hi.clone()) {
            out.extend(entries.iter().filter(|(top, _)| top >= lo).map(|(_, k)| *k));
        }
    }

    fn all_open(&self, out: &mut Vec<usize>) {
        out.extend(self.bounded.values().flatten().map(|(_, k)| *k));
        out.extend(self.unbounded.iter().copied());
    }

    /// The values at this place that may be the same as `leaf`: `bounds`
    /// is `None` for a plain leaf, else its bounds as an open one.
    fn candidates(&self, leaf: &Value, bounds: &Option<Option<(Rat, Rat)>>, out: &mut Vec<usize>) {
        match (leaf, bounds) {
            // A plain number: the same stored form, and the open values
            // whose bounds hold it.
            (Value::Number(r), None) => {
                out.extend(self.plain.get(leaf).into_iter().flatten().copied());
                self.meeting(r, r, out);
                out.extend(self.unbounded.iter().copied());
            }
            (_, None) => {
                out.extend(self.plain.get(leaf).into_iter().flatten().copied());
                self.all_open(out);
            }
            // An open number with bounds: the plain numbers inside them,
            // the plain formulas, and the open values whose bounds meet them.
            (_, Some(Some((lo, hi)))) if is_number(leaf) => {
                let (l, h) = (Value::Number(lo.clone()), Value::Number(hi.clone()));
                if l <= h {
                    out.extend(
                        self.plain
                            .range::<Value, _>(&l..=&h)
                            .flat_map(|(_, v)| v.iter().copied()),
                    );
                }
                out.extend(self.formulas.iter().copied());
                self.meeting(lo, hi, out);
                out.extend(self.unbounded.iter().copied());
            }
            _ => {
                out.extend(self.plain.values().flatten().copied());
                self.all_open(out);
            }
        }
    }
}

/// The values met so far that may meet a later one: plain values and the
/// first value of each class that holds an open formula, by key and place.
#[derive(Default)]
struct Groups<'v> {
    by_key: FixedHashMap<String, (Vec<Slot<'v>>, Vec<usize>)>,
}

impl Interp<'_> {
    /// The bounds of a leaf for [`Slot`]: `None` when it is plain.
    fn leaf_bounds(
        &mut self,
        leaf: &Value,
        cache: &mut Bounds,
        at: Span,
    ) -> Result<Option<Option<(Rat, Rat)>>, Stop> {
        if !is_open(leaf) {
            Ok(None)
        } else if has_symbol(leaf) {
            // A formula with a symbol: its bounds at the first point.
            Ok(Some(self.point_bounds(leaf, 0, cache, at)?))
        } else {
            Ok(Some(self.same_bounds(leaf, cache, at)?))
        }
    }

    /// Whether `a` and `b` may be the same value, by what is cheap to know:
    /// their shapes, their plain parts, and the bounds of their open numbers
    /// (each computed once). False only for two values that are different.
    fn could_match(
        &mut self,
        a: &Value,
        b: &Value,
        cache: &mut Bounds,
        at: Span,
    ) -> Result<bool, Stop> {
        if a == b {
            return Ok(true);
        }
        let numbers = is_number(a) && is_number(b);
        let sized = is_sized(a) && is_sized(b);
        if numbers || sized {
            if !is_open(a) && !is_open(b) {
                return Ok(false);
            }
            if sized && dimension(a) != dimension(b) {
                return Ok(false);
            }
            // A plain number against the bounds of the other, with no copy.
            if let (Value::Number(r), o) | (o, Value::Number(r)) = (a, b)
                && !has_symbol(o)
            {
                self.same_bounds(o, cache, at)?;
                return Ok(!cache.forms.get(o).is_some_and(|b| outside(r, b)));
            }
            let ba = self.same_bounds(a, cache, at)?;
            let bb = self.same_bounds(b, cache, at)?;
            if apart(&ba, &bb) {
                return Ok(false);
            }
            // A formula with a symbol: the operation's points, one after
            // another as long as the bounds there meet.
            if has_symbol(a) || has_symbol(b) {
                for k in 0..POINTS {
                    let pa = self.point_bounds(a, k, cache, at)?;
                    let pb = self.point_bounds(b, k, cache, at)?;
                    if apart(&pa, &pb) {
                        return Ok(false);
                    }
                }
            }
            return Ok(true);
        }
        match (a, b) {
            (Value::List(x), Value::List(y)) => {
                if x.len() != y.len() {
                    return Ok(false);
                }
                for (p, q) in x.iter().zip(y.iter()) {
                    if !self.could_match(p, q, cache, at)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            (Value::Record(x), Value::Record(y)) => {
                for ((_, p), (_, q)) in x.fields().iter().zip(y.fields()) {
                    if !self.could_match(p, q, cache, at)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            (Value::Set(x), Value::Set(y)) => Ok(x.len() == y.len()),
            (Value::Map(x), Value::Map(y)) => Ok(x.len() == y.len()),
            (Value::Range(..), Value::List(_)) | (Value::List(_), Value::Range(..)) => Ok(true),
            _ => Ok(false),
        }
    }

    /// The classes of `items` by value, in order: an item is in the class of
    /// the first earlier item that is the same value. Only pairs with an open
    /// item are looked at, since two plain stored forms that differ are two
    /// values. A pair that a cheap test ([`Interp::could_match`]: shapes,
    /// plain parts, bounds) shows different costs nothing but the bounds;
    /// every other pair is a decision and costs [`DECISION`] besides what it
    /// charges. With many open items they are indexed by key and place
    /// ([`Groups`]), so that a pair that differs in a plain part is never
    /// looked at. An item that is the same as none and could not be decided
    /// against some is put in a class of its own, and the first such pair is
    /// noted.
    pub(super) fn classes(&mut self, items: &[&Value], at: Span) -> Result<Classes, Stop> {
        let mut cache = Bounds::default();
        let open: Vec<bool> = items.iter().map(|x| has_open(x, &mut self.known)).collect();
        let count = open.iter().filter(|o| **o).count();
        // One assignment of values to the symbols for the whole operation.
        if items.iter().any(|x| has_symbol(x)) {
            self.assign(items, &mut cache, at)?;
        }
        let mut of: Vec<usize> = (0..items.len()).collect();
        let mut undecided = None;
        let mut open_forms: BTreeMap<&Value, usize> = BTreeMap::new();
        // The first item of each class with an open formula, and the plain
        // items, in order: what the linear way looks at.
        let mut reps: Vec<usize> = Vec::new();
        let mut plain: Vec<usize> = Vec::new();
        let indexed = count > LINEAR_OPEN
            && items.iter().all(|x| {
                let (mut l, mut k) = (Vec::new(), String::new());
                shape(x, &mut l, &mut k).is_some()
            });
        let mut groups = Groups::default();
        for (j, &x) in items.iter().enumerate() {
            let x_open = open.get(j).copied().unwrap_or(false);
            if x_open && let Some(&c) = open_forms.get(x) {
                if let Some(o) = of.get_mut(j) {
                    *o = c;
                }
                continue;
            }
            let mut candidates: Vec<usize> = Vec::new();
            let mut leaves = Vec::new();
            let mut key = String::new();
            if indexed {
                shape(x, &mut leaves, &mut key);
                if let Some((slots, members)) = groups.by_key.get(&key) {
                    // A place where `x` is plain, else the first.
                    let p = leaves.iter().position(|l| !is_open(l)).unwrap_or(0);
                    match (slots.get(p), leaves.get(p)) {
                        (Some(slot), Some(leaf)) => {
                            let b = self.leaf_bounds(leaf, &mut cache, at)?;
                            slot.candidates(leaf, &b, &mut candidates);
                        }
                        _ => candidates.extend(members.iter().copied()),
                    }
                }
                if !x_open {
                    candidates.retain(|k| open.get(*k).copied().unwrap_or(false));
                }
            } else if x_open {
                // The plain items and the classes so far, in order: two
                // sorted lists merged.
                let (mut p, mut r) = (plain.iter().peekable(), reps.iter().peekable());
                loop {
                    let next = match (p.peek(), r.peek()) {
                        (Some(a), Some(b)) if a <= b => p.next(),
                        (Some(_), Some(_)) => r.next(),
                        (Some(_), None) => p.next(),
                        (None, Some(_)) => r.next(),
                        (None, None) => break,
                    };
                    candidates.extend(next.copied());
                }
            } else {
                candidates.extend(reps.iter().copied());
            }
            if indexed {
                candidates.sort_unstable();
                candidates.dedup();
            }
            let mut class = None;
            let mut doubt = None;
            // An open number's bounds, once: a plain number outside them is
            // left out with no look up.
            let x_bounds = if x_open && is_number(x) && !has_symbol(x) {
                self.same_bounds(x, &mut cache, at)?
            } else {
                None
            };
            let fence = x_bounds.as_ref().map(|(lo, hi)| (lo.ceil(), hi.floor()));
            for k in candidates {
                let Some(&y) = items.get(k) else {
                    continue;
                };
                if let Value::Number(r) = y {
                    // A whole number against whole fences, with no product.
                    let out = match &fence {
                        Some((lo, hi)) if r.is_whole() => r.numer() < lo || r.numer() > hi,
                        _ => outside(r, &x_bounds),
                    };
                    if out {
                        continue;
                    }
                }
                if !self.could_match(y, x, &mut cache, at)? {
                    continue;
                }
                match self.pair_decision(y, x, &mut cache, at)? {
                    Truth::True => {
                        class = Some(of.get(k).copied().unwrap_or(k));
                        break;
                    }
                    Truth::Unknown => {
                        doubt.get_or_insert(k);
                    }
                    Truth::False => {}
                }
            }
            let c = match class {
                Some(c) => c,
                None => {
                    if let Some(k) = doubt {
                        undecided.get_or_insert((k, j));
                    }
                    j
                }
            };
            if let Some(o) = of.get_mut(j) {
                *o = c;
            }
            // Met later: every plain item, and an open one that began a class.
            let keep = !x_open || c == j;
            if keep {
                if x_open {
                    reps.push(j);
                } else {
                    plain.push(j);
                }
                if indexed {
                    let entry = groups.by_key.entry(key).or_insert_with(|| {
                        (
                            std::iter::repeat_with(Slot::default)
                                .take(leaves.len())
                                .collect(),
                            Vec::new(),
                        )
                    });
                    entry.1.push(j);
                    for (p, leaf) in leaves.iter().enumerate() {
                        let b = self.leaf_bounds(leaf, &mut cache, at)?;
                        if let Some(slot) = entry.0.get_mut(p) {
                            slot.add(j, leaf, b);
                        }
                    }
                }
            }
            if x_open {
                open_forms.insert(x, c);
            }
        }
        Ok(Classes { of, undecided })
    }
}

/// Where the values a library function compares lie in one argument.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// Not compared: a cost, a size, a group of positions.
    Skip,
    /// The argument itself.
    One,
    /// The items of a list.
    Items,
    /// The items of the lists of a list: the endpoints of edges, the values
    /// of domains.
    Rows,
    /// The keys of a map.
    Keys,
}

/// What a library function needs decided, by name and form.
enum Need {
    /// The classes of the values in these places, every value replaced by
    /// the first of its class before the call.
    Classes(Vec<Shape>),
    /// `position(xs, x)`: the first item that is the same as `x`.
    Position,
    /// `get(m, key)`: the key that is the same as `key`.
    Key,
    /// `union`, `intersection`, `difference`: each item of the second set
    /// that is the same as one of the first replaced by it.
    Sets,
}

/// The library functions whose result depends on whether two values are the
/// same, and what each needs; every other function is called without a
/// look at its arguments.
fn need(name: &str, overload: usize, arity: usize) -> Option<Need> {
    use Shape::{Items, Keys, One, Rows, Skip};
    let shapes = |s: &[Shape]| Some(Need::Classes(s.to_vec()));
    match (name, overload) {
        ("unique" | "tally" | "set", _) | ("distinct", 1) => shapes(&[Items]),
        ("distinct", _) => shapes(&vec![One; arity]),
        ("position", 0) => Some(Need::Position),
        ("get", 2) => Some(Need::Key),
        ("union" | "intersection" | "difference", _) => Some(Need::Sets),
        ("reachable" | "shortest_path" | "bidirectional_path", _) => shapes(&[Rows, One, One]),
        ("dependencies", _) => shapes(&[Rows, One]),
        ("has_cycle" | "connected" | "topological_sort" | "dependency_layers", _) => {
            shapes(&[Rows, Items])
        }
        ("cheapest_path", _) => shapes(&[Rows, Skip, One, One]),
        ("astar_path", _) => shapes(&[Rows, Skip, One, One, Keys]),
        ("path_cost", _) => shapes(&[Rows, Skip, Items]),
        ("assignments", _) => shapes(&[Rows, Skip, Skip]),
        _ => None,
    }
}

/// Whether the library function `name`, form `overload`, only compares its
/// arguments for sameness (and orders nothing), so that a formula with no
/// exact value among them is kept as it is rather than refused.
pub(super) fn compares(call: &crate::check::Call) -> bool {
    match call.callee {
        crate::check::Callee::Library { overload, .. } => call
            .callee
            .function()
            .is_some_and(|f| need(f.name, overload, call.args.len()).is_some()),
        _ => false,
    }
}

/// The library functions that give a truth value: an undecided pair makes
/// their result unknown rather than an error.
pub(super) fn gives_truth(name: &str) -> bool {
    matches!(name, "distinct" | "reachable" | "connected" | "has_cycle")
}

/// Whether `e` is a call of a library function that gives a truth value
/// which may be unknown ([`gives_truth`]): it is evaluated as a condition.
pub(super) fn is_truth_call(e: &crate::check::CheckedExpr) -> bool {
    match &e.kind {
        crate::check::CheckedKind::Call(call) => {
            matches!(call.callee, crate::check::Callee::Library { .. })
                && call.callee.function().is_some_and(|f| gives_truth(f.name))
        }
        _ => false,
    }
}

/// The values in the places `shapes` names, in order.
fn gather<'v>(args: &'v [Value], shapes: &[Shape], out: &mut Vec<&'v Value>) {
    for (a, s) in args.iter().zip(shapes) {
        match (s, a) {
            (Shape::One, v) => out.push(v),
            (Shape::Items, Value::List(xs)) => out.extend(xs.iter()),
            (Shape::Rows, Value::List(rows)) => {
                for row in rows.iter() {
                    if let Value::List(xs) = row {
                        out.extend(xs.iter());
                    }
                }
            }
            (Shape::Keys, Value::Map(m)) => out.extend(m.keys()),
            _ => {}
        }
    }
}

/// `args` with the value at each place `shapes` names replaced by the next
/// of `with`, in the order of [`gather`].
fn replaced(
    args: &[Value],
    shapes: &[Shape],
    with: &mut impl Iterator<Item = Value>,
) -> Vec<Value> {
    let mut next = |v: &Value| with.next().unwrap_or_else(|| v.clone());
    args.iter()
        .enumerate()
        .map(
            |(i, a)| match (shapes.get(i).copied().unwrap_or(Shape::Skip), a) {
                (Shape::One, v) => next(v),
                (Shape::Items, Value::List(xs)) => Value::list(xs.iter().map(&mut next).collect()),
                (Shape::Rows, Value::List(rows)) => Value::list(
                    rows.iter()
                        .map(|row| match row {
                            Value::List(xs) => Value::list(xs.iter().map(&mut next).collect()),
                            other => other.clone(),
                        })
                        .collect(),
                ),
                (Shape::Keys, Value::Map(m)) => Value::Map(Rc::new(
                    m.iter().map(|(k, v)| (next(k), v.clone())).collect(),
                )),
                (_, other) => other.clone(),
            },
        )
        .collect()
}

impl Interp<'_> {
    /// The arguments of a library call whose result depends on whether two
    /// values are the same, when one of the values compared holds an open
    /// formula: each value decided the same as an earlier one
    /// replaced by that one, so that the library, which compares stored
    /// forms, sees one value as one. Also the first pair it could not
    /// decide. For every other call the arguments come back as they are,
    /// after no look at them.
    pub(super) fn same_args(
        &mut self,
        name: &str,
        overload: usize,
        args: Vec<Value>,
        at: Span,
    ) -> Result<(Vec<Value>, Option<Pair>), Stop> {
        let Some(need) = need(name, overload, args.len()) else {
            return Ok((args, None));
        };
        let involved = match &need {
            Need::Classes(shapes) => args
                .iter()
                .zip(shapes)
                .any(|(a, s)| *s != Shape::Skip && has_open(a, &mut self.known)),
            _ => args.iter().any(|a| has_open(a, &mut self.known)),
        };
        if !involved {
            return Ok((args, None));
        }
        let mut cache = Bounds::default();
        match need {
            Need::Classes(shapes) => {
                let mut values = Vec::new();
                gather(&args, &shapes, &mut values);
                let classes = self.classes(&values, at)?;
                let undecided = classes.undecided.and_then(|(i, j)| {
                    Some(((*values.get(i)?).clone(), (*values.get(j)?).clone()))
                });
                let merged = classes.of.iter().enumerate().any(|(i, c)| i != *c);
                if !merged {
                    return Ok((args, undecided));
                }
                let firsts: Vec<Value> = classes
                    .of
                    .iter()
                    .map(|&c| values.get(c).map(|v| (*v).clone()))
                    .collect::<Option<_>>()
                    .unwrap_or_default();
                let out = replaced(&args, &shapes, &mut firsts.into_iter());
                Ok((out, undecided))
            }
            Need::Position => {
                let [Value::List(xs), x] = args.as_slice() else {
                    return Ok((args, None));
                };
                match self.match_in(x, xs.iter(), &mut cache, at)? {
                    (_, Some(u)) => {
                        let pair = (u.clone(), x.clone());
                        Ok((args, Some(pair)))
                    }
                    (Some(found), None) => {
                        let found = found.clone();
                        let xs = Value::List(xs.clone());
                        Ok((vec![xs, found], None))
                    }
                    (None, None) => Ok((args, None)),
                }
            }
            Need::Key => {
                let [Value::Map(m), key] = args.as_slice() else {
                    return Ok((args, None));
                };
                if m.contains_key(key) {
                    return Ok((args, None));
                }
                match self.match_in(key, m.keys(), &mut cache, at)? {
                    (Some(found), _) => {
                        let found = found.clone();
                        let m = Value::Map(m.clone());
                        Ok((vec![m, found], None))
                    }
                    (None, Some(u)) => {
                        let pair = (u.clone(), key.clone());
                        Ok((args, Some(pair)))
                    }
                    (None, None) => Ok((args, None)),
                }
            }
            Need::Sets => {
                let [Value::Set(a), Value::Set(b)] = args.as_slice() else {
                    return Ok((args, None));
                };
                let a_constant = has_open(&args[0], &mut self.known);
                let mut out = Vec::with_capacity(b.len());
                let mut merged = false;
                for y in b.iter() {
                    if a.contains(y) || !(a_constant || has_open(y, &mut self.known)) {
                        out.push(y.clone());
                        continue;
                    }
                    match self.match_in(y, a.iter(), &mut cache, at)? {
                        (Some(x), _) => {
                            merged = true;
                            out.push(x.clone());
                        }
                        (None, Some(u)) => {
                            let pair = (u.clone(), y.clone());
                            return Ok((args, Some(pair)));
                        }
                        (None, None) => out.push(y.clone()),
                    }
                }
                if !merged {
                    return Ok((args, None));
                }
                let first = Value::Set(a.clone());
                Ok((vec![first, Value::set_from(out)], None))
            }
        }
    }
}

/// Whether the points of [`point`] separate the formulas `a` and `b`: the
/// fourth step of `=` run directly, for the tests of the engine, which may
/// name the engine where `eval` may not.
#[cfg(test)]
pub(crate) fn points_separate(
    engine: &dyn crate::engine::MathEngine,
    a: &Formula,
    b: &Formula,
) -> bool {
    use crate::check::{Scope, check};
    let units = crate::library::UnitRegistry::new();
    let Ok(program) = crate::syntax::parse("answer 1", &units.unit_names()) else {
        return false;
    };
    let Ok(checked) = check(
        &program,
        "answer 1",
        &Scope::new(crate::budget::Limits::DEFAULT),
    ) else {
        return false;
    };
    let mut host = crate::host::Host::new();
    let mut interp = Interp::new(&checked, &mut host, crate::budget::Limits::DEFAULT);
    interp.math = Some(engine);
    interp
        .differ_at_points(a, b, Span::new(0, 0))
        .unwrap_or(false)
}

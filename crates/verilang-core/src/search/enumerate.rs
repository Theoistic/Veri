//! `find`, `count`, `all`, `some`: the walk in written order; `lowest` and `highest`.
//!
//! The walk is implementation guide section 6.7, "Enumeration", taken as
//! the definition of the form:
//!
//! 1. Every domain that does not depend on an earlier binder is computed, in
//!    written order. Then the size check of section 6.5, when the condition
//!    gives nothing to cut with (always for `all`).
//! 2. Narrowing runs to its fixed point, then the parts that use no binder
//!    are tested.
//! 3. Binders are assigned in written order, each over its domain in the
//!    domain's own order, a value no longer possible being skipped at no
//!    cost. Each value given costs one case step; after it narrowing runs to
//!    its fixed point (one step per application of a narrowing part), and
//!    then the tested parts that have just become ready are tested in
//!    written order. A domain that depends on an earlier binder is computed
//!    when the walk reaches its first name.
//! 4. A complete case decides: `find` keeps it, `count` counts it, `some`
//!    stops there. `all` neither narrows nor tests early: it evaluates its
//!    whole condition at every complete case and stops at the first where
//!    it is false.
//!
//! The walk keeps an explicit stack of binders, not the call stack, so a
//! form with many binders cannot overflow it.
//!
//! Decisions where the guide is silent (each also noted at its code):
//!
//! - The form's progress (`in find, N cases tried`) starts after the domains
//!   are computed and the size check has passed, as `repeat … for` does.
//! - Computing a domain that depends on an earlier binder is not an
//!   assignment, so narrowing does not run again until that binder's first
//!   value is given (the guide: "before the first binder is assigned and
//!   after every assignment"); until the domain is computed no part naming
//!   the binder is applied.
//! - A fixed-point run stops at the application that leaves a binder with no
//!   possible value: the branch ends there.

use std::rc::Rc;

use crate::check::{Binder, CheckedExpr, CheckedKind, Slot};
use crate::eval::{CaseForm, Interp, Items, Progress, Stop};
use crate::evidence::Evidence;
use crate::num::{Int, Nat, Rat};
use crate::syntax::ast::{Best, BinaryOp, Ident, Quantifier};
use crate::syntax::{Diagnostic, ErrorKind};
use crate::types::Type;
use crate::value::{Value, compare};

use super::Quantified;
use super::bfs::internal;
use super::narrow::{BinderInfo, Binders, Narrowing, Poss, Sets, classify, may_be_formula};

/// One name of a binder group.
pub(super) struct Var {
    pub(super) name: Ident,
    pub(super) slot: Slot,
    /// The position of its group.
    pub(super) group: usize,
}

/// The condition of a `find`, `count` or `some`, classified.
pub(super) struct Parts<'e> {
    /// The narrowing parts, in written order (a split chain's links in
    /// order at the chain's place).
    pub(super) narrowing: Vec<Narrowing>,
    /// The tested parts by the level at which they become ready: level 0
    /// before any binder is bound, level `k + 1` once binder `k` is; each
    /// level's parts in written order.
    pub(super) tests: Vec<Vec<&'e CheckedExpr>>,
}

/// The parts of a condition: its top-level `and` operands, in written order.
pub(super) fn split_and<'e>(e: &'e CheckedExpr, out: &mut Vec<&'e CheckedExpr>) {
    // An explicit stack: the condition's nesting is the program's.
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        match &e.kind {
            CheckedKind::Binary {
                op: BinaryOp::And,
                lhs,
                rhs,
                ..
            } => {
                stack.push(rhs);
                stack.push(lhs);
            }
            _ => out.push(e),
        }
    }
}

/// The names of the binder groups, in written order.
pub(super) fn vars_of(binders: &[Binder]) -> Vec<Var> {
    let mut vars = Vec::new();
    for (g, b) in binders.iter().enumerate() {
        for n in &b.names {
            vars.push(Var {
                name: n.name.clone(),
                slot: n.slot,
                group: g,
            });
        }
    }
    vars
}

/// For each group, whether its domain reads a name of an earlier group.
pub(super) fn dependent_groups(binders: &[Binder]) -> Vec<bool> {
    let mut earlier: Vec<Slot> = Vec::new();
    let mut out = Vec::with_capacity(binders.len());
    for b in binders {
        let dep = b
            .domain
            .expr()
            .is_some_and(|e| earlier.iter().any(|s| e.reads(*s)));
        out.push(dep);
        earlier.extend(b.names.iter().map(|n| n.slot));
    }
    out
}

/// What classification needs of each name.
pub(super) fn binder_infos(binders: &[Binder], vars: &[Var]) -> Binders {
    Binders::new(
        vars.iter()
            .map(|v| {
                let item = binders.get(v.group).map(|b| &b.item);
                BinderInfo {
                    slot: v.slot,
                    whole: matches!(item, Some(Type::Nat | Type::Int)),
                    formula: item.is_none_or(may_be_formula),
                }
            })
            .collect(),
    )
}

/// Classifies the condition of a `find`, `count` or `some`.
pub(super) fn classify_parts<'e>(body: &'e CheckedExpr, binders: &Binders, n: usize) -> Parts<'e> {
    let mut parts = Vec::new();
    split_and(body, &mut parts);
    let mut narrowing = Vec::new();
    let mut tests: Vec<Vec<&CheckedExpr>> = vec![Vec::new(); n.saturating_add(1)];
    for p in parts {
        match classify(p, binders) {
            Some(ns) => narrowing.extend(ns),
            None => {
                let level = binders
                    .read_by(p)
                    .iter()
                    .next_back()
                    .map_or(0, |i| i.saturating_add(1));
                if let Some(at) = tests.get_mut(level) {
                    at.push(p);
                }
            }
        }
    }
    Parts { narrowing, tests }
}

/// The product of the sizes of the domains that do not depend on an earlier
/// binder, one factor per name: the size check's number and the case count.
pub(super) fn case_count(binders: &[Binder], fixed: &[Option<Rc<Items>>]) -> Nat {
    let mut product = Nat::one();
    for (b, items) in binders.iter().zip(fixed) {
        if let Some(items) = items {
            let size = items.len();
            for _ in &b.names {
                product = &product * &size;
            }
        }
    }
    product
}

/// The error `too_many_cases` for the form `expr`.
pub(super) fn too_many_cases(expr: &CheckedExpr, cases: &Nat, remaining: u64) -> Stop {
    Diagnostic::at(
        ErrorKind::TooManyCases,
        expr.span,
        &[&cases.to_string(), &remaining.to_string()],
    )
    .hint(0, &[])
    .into()
}

/// The form named in `out_of_steps`.
pub(super) fn case_form(kind: Quantifier) -> CaseForm {
    match kind {
        Quantifier::Find => CaseForm::Find,
        Quantifier::Count => CaseForm::Count,
        Quantifier::All => CaseForm::All,
        Quantifier::Some => CaseForm::Some,
    }
}

/// Narrowing to its fixed point: the narrowing parts applied in written
/// order, pass after pass, until a whole pass removes no value. A part that
/// names a binder without a set yet is not applied. Gives false when a
/// binder is left with no possible value, which ends the branch: at once
/// when an application empties one, and after the fixed point when any
/// binder with a set has none (an empty domain), so a prefix that can have
/// no complete case tests nothing more (decision: "if a binder is left with
/// no possible value the branch ends" read as any binder, not only those a
/// part names). `all` does not narrow and passes `narrows` false.
fn fixed_point(
    interp: &mut Interp<'_>,
    parts: &[Narrowing],
    sets: &mut Sets,
    narrows: bool,
    ev: &mut Evidence,
) -> Result<bool, Stop> {
    if !narrows {
        return Ok(true);
    }
    let mut passes = 0u32;
    loop {
        passes = passes.saturating_add(1);
        // An inconsistent chain can otherwise move bounds one unit at
        // a time across an arbitrarily large interval.
        if passes == 16 && super::narrow::inconsistent_cycle(parts, sets, interp)? {
            return Ok(false);
        }
        let mut changed = false;
        for p in parts {
            let named = p.named();
            if named.iter().any(|i| !matches!(sets.get(*i), Some(Some(_)))) {
                continue;
            }
            interp.charge(crate::budget::steps::NARROWING)?;
            changed |= p.apply(sets, interp)?;
            // A name bound outside the form that a part of kind 3 uses
            // brings its own evidence (guide section 6.6).
            if let Some(slot) = p.outer() {
                ev.combine(&interp.slot_evidence(slot));
            }
            let emptied = named
                .iter()
                .any(|i| matches!(sets.get(*i), Some(Some(s)) if s.is_empty()));
            if emptied {
                return Ok(false);
            }
        }
        if !changed {
            return Ok(!sets.iter().any(|s| matches!(s, Some(s) if s.is_empty())));
        }
    }
}

/// The values a binder takes, in the domain's order.
#[derive(Clone)]
enum Cands {
    /// A range: its possible values in rising order.
    Range,
    /// Any other domain: its items in order, possible or not.
    Items(Rc<[Value]>),
}

fn cands_of(items: &Items) -> Cands {
    match items {
        Items::Range(..) => Cands::Range,
        Items::List(xs) => Cands::Items(xs.clone()),
        other => Cands::Items(other.values().collect()),
    }
}

/// One binder being walked.
struct Frame {
    var: usize,
    /// The sets as they stand before this binder takes a value.
    sets: Sets,
    items: Rc<Items>,
    cands: Cands,
    /// The next item (an index) or the least next number to look at.
    cursor: Cursor,
}

enum Cursor {
    Index(usize),
    Number(Option<Int>),
}

impl Frame {
    /// The next value of this binder that is still possible.
    fn next(&mut self) -> Option<Value> {
        let set = self.sets.get(self.var).and_then(|s| s.as_deref())?;
        match (&self.cands, &mut self.cursor) {
            (Cands::Items(xs), Cursor::Index(i)) => {
                while let Some(v) = xs.get(*i) {
                    *i = i.saturating_add(1);
                    if set.contains(v) {
                        return Some(v.clone());
                    }
                }
                None
            }
            (Cands::Range, Cursor::Number(next)) => {
                let found = set.next_at_least(next.as_ref())?;
                let n = match &found {
                    Value::Number(r) => r.to_int()?,
                    _ => return None,
                };
                *next = Some(&n + &Int::one());
                Some(found)
            }
            _ => None,
        }
    }
}

/// The walk of one evaluation.
struct Walk<'e> {
    kind: Quantifier,
    binders: &'e [Binder],
    body: &'e CheckedExpr,
    vars: Vec<Var>,
    dependent: Vec<bool>,
    fixed: Vec<Option<Rc<Items>>>,
    parts: Parts<'e>,
    ev: Evidence,
    /// The values of the binders in the current branch.
    current: Vec<Option<Value>>,
    /// `find`: the solutions' values; `count`: how many.
    solutions: Vec<Vec<Value>>,
    count: u64,
    /// `all` or `some`: the deciding case.
    witness: Option<Vec<(Ident, Value)>>,
}

/// `find`, `count`, `all` or `some` (see [`super::quantified`]).
pub(super) fn quantified(interp: &mut Interp<'_>, expr: &CheckedExpr) -> Result<Quantified, Stop> {
    #[cfg(test)]
    if let Some(other) = tests::other_walk(interp, expr) {
        return other;
    }
    let CheckedKind::Quantified {
        kind,
        binders,
        body,
        best,
    } = &expr.kind
    else {
        return Err(internal("a quantified form expected"));
    };
    let form = interp.next_form_id();
    let mut ev = Evidence::computed();
    let dependent = dependent_groups(binders);
    let mut fixed = Vec::with_capacity(binders.len());
    for (b, dep) in binders.iter().zip(&dependent) {
        if *dep {
            fixed.push(None);
        } else {
            let (items, dev) = interp.domain(&b.domain)?;
            ev.combine(&dev);
            fixed.push(Some(Rc::new(items)));
        }
    }
    let vars = vars_of(binders);
    let n = vars.len();
    let parts = if *kind == Quantifier::All {
        // `all` neither narrows nor tests early.
        Parts {
            narrowing: Vec::new(),
            tests: vec![Vec::new(); n.saturating_add(1)],
        }
    } else {
        classify_parts(body, &binder_infos(binders, &vars), n)
    };
    let cases = case_count(binders, &fixed);
    let nothing_to_cut = *kind == Quantifier::All
        || (parts.narrowing.is_empty() && parts.tests.iter().take(n).all(|level| level.is_empty()));
    if nothing_to_cut {
        let remaining = interp.budget().steps_remaining();
        if cases > Nat::from_u64(remaining) {
            return Err(too_many_cases(expr, &cases, remaining));
        }
    }
    if matches!(kind, Quantifier::Find | Quantifier::All | Quantifier::Some) {
        ev.combine(&Evidence::exhaustive_cases(form, cases));
    }
    interp.push_progress(Progress::Cases {
        form: case_form(*kind),
        tried: 0,
    });
    let mut walk = Walk {
        kind: *kind,
        binders,
        body,
        current: vec![None; n],
        vars,
        dependent,
        fixed,
        parts,
        ev,
        solutions: Vec::new(),
        count: 0,
        witness: None,
    };
    walk.run(interp)?;
    let value = match kind {
        Quantifier::Find => walk.find_value(interp, best.as_ref().map(|(w, e)| (*w, &**e)))?,
        Quantifier::Count => Value::Number(Rat::from_u64(walk.count)),
        Quantifier::All => Value::Bool(walk.witness.is_none()),
        Quantifier::Some => Value::Bool(walk.witness.is_some()),
    };
    interp.pop_progress();
    Ok(Quantified {
        value,
        evidence: walk.ev,
        witness: walk.witness,
    })
}

impl Walk<'_> {
    /// Tests the parts ready at `level`, in written order; false at the
    /// first that fails.
    fn tests_pass(&mut self, interp: &mut Interp<'_>, level: usize) -> Result<bool, Stop> {
        let parts = self.parts.tests.get(level).cloned().unwrap_or_default();
        for p in parts {
            let (holds, pev) = interp.truth_of(p)?;
            self.ev.combine(&pev);
            if !holds {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The items of group `g` for a branch: computed before the walk, or
    /// now when the domain depends on an earlier binder.
    fn group_items(&mut self, interp: &mut Interp<'_>, g: usize) -> Result<Rc<Items>, Stop> {
        if let Some(Some(items)) = self.fixed.get(g) {
            return Ok(items.clone());
        }
        let b = self
            .binders
            .get(g)
            .ok_or_else(|| internal("a binder group outside the form"))?;
        let (items, dev) = interp.domain(&b.domain)?;
        self.ev.combine(&dev);
        Ok(Rc::new(items))
    }

    /// The frame of binder `i`, whose group starts at it or continues the
    /// group of binder `i - 1` (whose frame is `prev`).
    fn frame(
        &mut self,
        interp: &mut Interp<'_>,
        i: usize,
        mut sets: Sets,
        prev: Option<(&Rc<Items>, &Cands)>,
    ) -> Result<Frame, Stop> {
        let g = self.vars.get(i).map_or(0, |v| v.group);
        let same_group = i > 0 && self.vars.get(i - 1).is_some_and(|v| v.group == g);
        let (items, cands) = match (same_group, prev) {
            (true, Some((items, cands))) => (items.clone(), cands.clone()),
            _ => {
                let items = self.group_items(interp, g)?;
                if self.dependent.get(g).copied().unwrap_or(false) {
                    // The group's names get their sets now.
                    for (j, v) in self.vars.iter().enumerate() {
                        if v.group == g
                            && let Some(s) = sets.get_mut(j)
                        {
                            *s = Some(Rc::new(Poss::from_items(&items)));
                        }
                    }
                }
                let cands = cands_of(&items);
                (items, cands)
            }
        };
        let cursor = match cands {
            Cands::Range => Cursor::Number(None),
            Cands::Items(_) => Cursor::Index(0),
        };
        Ok(Frame {
            var: i,
            sets,
            items,
            cands,
            cursor,
        })
    }

    /// The walk. Ends early when `all` or `some` is decided.
    fn run(&mut self, interp: &mut Interp<'_>) -> Result<(), Stop> {
        let n = self.vars.len();
        let mut sets: Sets = self
            .vars
            .iter()
            .map(|v| match self.fixed.get(v.group) {
                Some(Some(items)) => Some(Rc::new(Poss::from_items(items))),
                _ => None,
            })
            .collect();
        if !fixed_point(
            interp,
            &self.parts.narrowing,
            &mut sets,
            self.kind != Quantifier::All,
            &mut self.ev,
        )? {
            return Ok(());
        }
        if !self.tests_pass(interp, 0)? {
            return Ok(());
        }
        if n == 0 {
            self.complete(interp)?;
            return Ok(());
        }
        let first = self.frame(interp, 0, sets, None)?;
        let mut stack = vec![first];
        while let Some(top) = stack.last_mut() {
            let i = top.var;
            let Some(v) = top.next() else {
                stack.pop();
                continue;
            };
            let slot = self
                .vars
                .get(i)
                .map(|x| x.slot)
                .ok_or_else(|| internal("a binder"))?;
            interp.bump_progress();
            interp.charge_item(&top.items, &v)?;
            interp.charge_case()?;
            interp.set_slot(slot, v.clone())?;
            if let Some(c) = self.current.get_mut(i) {
                *c = Some(v.clone());
            }
            let mut child = top.sets.clone();
            if let Some(s) = child.get_mut(i) {
                *s = Some(Rc::new(Poss::single_of(v)));
            }
            let items = top.items.clone();
            let cands = top.cands.clone();
            if !fixed_point(
                interp,
                &self.parts.narrowing,
                &mut child,
                self.kind != Quantifier::All,
                &mut self.ev,
            )? {
                continue;
            }
            if !self.tests_pass(interp, i.saturating_add(1))? {
                continue;
            }
            if i.saturating_add(1) == n {
                if self.complete(interp)? {
                    return Ok(());
                }
                continue;
            }
            let next = self.frame(interp, i + 1, child, Some((&items, &cands)))?;
            stack.push(next);
        }
        Ok(())
    }

    /// A complete case. Gives true when it decides an `all` or a `some`.
    fn complete(&mut self, interp: &mut Interp<'_>) -> Result<bool, Stop> {
        match self.kind {
            Quantifier::Find => {
                let values: Vec<Value> = self.current.iter().flatten().cloned().collect();
                let record = self.record(&values);
                interp.charge_value(&record)?;
                self.solutions.push(values);
                Ok(false)
            }
            Quantifier::Count => {
                self.count = self.count.saturating_add(1);
                Ok(false)
            }
            Quantifier::Some => {
                self.witness = Some(self.case());
                Ok(true)
            }
            Quantifier::All => {
                let (holds, bev) = interp.truth_of(self.body)?;
                self.ev.combine(&bev);
                if holds {
                    Ok(false)
                } else {
                    self.witness = Some(self.case());
                    Ok(true)
                }
            }
        }
    }

    /// The current case: every binder with its value, in written order.
    fn case(&self) -> Vec<(Ident, Value)> {
        self.vars
            .iter()
            .zip(&self.current)
            .filter_map(|(v, c)| c.as_ref().map(|c| (v.name.clone(), c.clone())))
            .collect()
    }

    /// A solution's record: one field per binder, in written order.
    fn record(&self, values: &[Value]) -> Value {
        Value::record(
            self.vars
                .iter()
                .zip(values)
                .map(|(v, x)| (v.name.clone(), x.clone()))
                .collect(),
        )
    }

    /// The list of solution records, after `lowest` or `highest`: the
    /// expression is evaluated for each solution in order, and those with
    /// the best value are kept, ties in order.
    fn find_value(
        &mut self,
        interp: &mut Interp<'_>,
        best: Option<(Best, &CheckedExpr)>,
    ) -> Result<Value, Stop> {
        let Some((which, e)) = best else {
            let records = self.solutions.iter().map(|s| self.record(s)).collect();
            return Ok(Value::list(records));
        };
        let mut kept: Vec<usize> = Vec::new();
        let mut best_value: Option<Value> = None;
        for (k, s) in self.solutions.iter().enumerate() {
            for (var, value) in self.vars.iter().zip(s) {
                interp.set_slot(var.slot, value.clone())?;
            }
            let (v, bev) = interp.eval_expr(e)?;
            self.ev.combine(&bev);
            let order = match &best_value {
                None => std::cmp::Ordering::Less,
                Some(b) => {
                    let o = compare(&v, b).ok_or_else(|| {
                        let w = e.ty.written(interp.types());
                        Stop::from(Diagnostic::at(ErrorKind::NotComparable, e.span, &[&w]))
                    })?;
                    if which == Best::Highest {
                        o.reverse()
                    } else {
                        o
                    }
                }
            };
            match order {
                std::cmp::Ordering::Less => {
                    kept.clear();
                    kept.push(k);
                    best_value = Some(v);
                }
                std::cmp::Ordering::Equal => kept.push(k),
                std::cmp::Ordering::Greater => {}
            }
        }
        let records = kept
            .iter()
            .filter_map(|k| self.solutions.get(*k))
            .map(|s| self.record(s))
            .collect();
        Ok(Value::list(records))
    }
}

#[cfg(test)]
#[path = "enumerate_tests.rs"]
pub(super) mod tests;

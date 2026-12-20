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
//!    when the walk reaches its first name. Parts of kind 4 and the bound
//!    of `lowest` and `highest` follow two more rules ([`Memo`],
//!    [`second_stage`]): one whose binders' sets are as at its last
//!    application, which removed nothing, is skipped; and where parts are
//!    tested, those still naming a binder with several values wait until
//!    the tests have passed.
//! 4. A complete case decides: `find` keeps it, `count` counts it, `some`
//!    stops there. `all` neither narrows nor tests early: it evaluates its
//!    whole condition at every complete case and stops at the first where
//!    it is false.
//!
//! A pure constraint puzzle is walked fewest values first instead, with the
//! same result (`enumerate/fewest.rs`).
//!
//! The written-order walk releases memory at the end of each round
//! (`eval/rounds.rs`): a round is one value given to one binder, with the
//! cases below it; `find` keeps each solution, the others keep nothing but
//! what their evidence gains. The fewest-first walk releases the same way,
//! a round there being one value given to the binder it picks.
//!
//! `find … lowest` and `find … highest` whose expression is a sum of
//! products of binders, and whose tested parts can do nothing but give a
//! value ([`plain`]), bound the walk with the best value found so far
//! ([`Bound`]).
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

use crate::check::{Binder, Callee, CheckedExpr, CheckedKind, Slot};
use crate::eval::{CaseForm, Interp, Items, Progress, Rounds, Stop};
use crate::evidence::Evidence;
use crate::num::{Int, Nat, Rat};
use crate::syntax::ast::{Best, BinaryOp, Ident, Quantifier};
use crate::syntax::{Diagnostic, ErrorKind};
use crate::types::Type;
use crate::value::{Value, compare};

mod fewest;

use super::Quantified;
use super::bfs::internal;
use super::narrow::product::{Poly, polynomial};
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
    /// The parts of kind 4 by the level at which every binder they name is
    /// bound: each with the number of tested parts written before it at
    /// that level, and its index among the narrowing parts.
    pub(super) checks: Vec<Vec<(usize, usize)>>,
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

/// Marks what may hold a constant with no canonical form (guide section 6.7,
/// "Classifying parts"), whose `=` by stored form could be wrong: a binder
/// whose domain, computed before the walk, holds one, or whose domain is
/// computed later and may hold one by its type; and a name bound outside
/// the form, read by the condition, whose value holds one. A part of kind 1
/// or 3 that names either is tested instead.
pub(super) fn mark_constants(
    infos: &mut Binders,
    interp: &mut Interp<'_>,
    binders: &[Binder],
    vars: &[Var],
    fixed: &[Option<Rc<Items>>],
    body: Option<&CheckedExpr>,
) {
    for (i, v) in vars.iter().enumerate() {
        let Some(b) = binders.get(v.group) else {
            continue;
        };
        if !super::narrow::may_hold_constant(&b.item) || may_be_formula(&b.item) {
            continue;
        }
        let holds = match fixed.get(v.group) {
            Some(Some(items)) => match &**items {
                Items::List(xs) => interp.holds_open(&Value::List(xs.clone())),
                Items::Set(xs) => interp.holds_open(&Value::Set(xs.clone())),
                _ => false,
            },
            _ => true,
        };
        if holds {
            infos.mark_formula(i);
        }
    }
    let mut parts = Vec::new();
    if let Some(body) = body {
        split_and(body, &mut parts);
    }
    // The names that a comparison of the condition's top level sets against
    // a binder: only there does kind 3 read a value from outside.
    let mut outer = Vec::new();
    for p in parts {
        let CheckedKind::Chain { first, links } = &p.kind else {
            continue;
        };
        let mut lhs: &CheckedExpr = first;
        for link in links {
            if let (CheckedKind::Local(a), CheckedKind::Local(b)) = (&lhs.kind, &link.rhs.kind)
                && infos.is_binder(*a)
                && !infos.is_binder(*b)
            {
                outer.push(*b);
            }
            lhs = &link.rhs;
        }
    }
    {
        for s in outer {
            let holds = match interp.slot(s) {
                Some(v) => {
                    let v = v.clone();
                    interp.holds_open(&v)
                }
                None => false,
            };
            if holds {
                infos.mark_outer(s);
            }
        }
    }
}

/// Classifies the condition of a `find`, `count` or `some`; with none, there
/// is nothing to cut with.
pub(super) fn classify_parts<'e>(
    body: Option<&'e CheckedExpr>,
    binders: &Binders,
    n: usize,
) -> Parts<'e> {
    let mut parts = Vec::new();
    if let Some(body) = body {
        split_and(body, &mut parts);
    }
    let mut narrowing = Vec::new();
    let mut tests: Vec<Vec<&CheckedExpr>> = vec![Vec::new(); n.saturating_add(1)];
    let mut checks: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n.saturating_add(1)];
    for p in parts {
        match classify(p, binders) {
            Some(ns) => {
                for part in ns {
                    if matches!(part, Narrowing::Product(_)) {
                        let level = part.named().iter().max().map_or(0, |i| i.saturating_add(1));
                        let before = tests.get(level).map_or(0, Vec::len);
                        if let Some(at) = checks.get_mut(level) {
                            at.push((before, narrowing.len()));
                        }
                    }
                    narrowing.push(part);
                }
            }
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
    Parts {
        narrowing,
        tests,
        checks,
    }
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
/// part names). Run only when the condition has a narrowing part; `all`
/// has none.
fn fixed_point(
    interp: &mut Interp<'_>,
    parts: &[Narrowing],
    sets: &mut Sets,
    ev: &mut Evidence,
    memo: &mut Memo,
    stage: Stage,
) -> Result<bool, Stop> {
    let mut passes = 0u32;
    loop {
        passes = passes.saturating_add(1);
        // An inconsistent chain can otherwise move bounds one unit at
        // a time across an arbitrarily large interval.
        if passes == 16 && super::narrow::inconsistent_cycle(parts, sets, interp)? {
            return Ok(false);
        }
        let mut changed = false;
        // Kinds 1 to 3 first, then kind 4 and the bound, each in written
        // order; with neither of the latter this is written order.
        let tracked: Vec<bool> = parts
            .iter()
            .enumerate()
            .map(|(k, p)| memo.tracks(k, p))
            .collect();
        let order = parts
            .iter()
            .enumerate()
            .filter(|(k, _)| !tracked.get(*k).copied().unwrap_or(false))
            .chain(
                parts
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| tracked.get(*k).copied().unwrap_or(false)),
            );
        for (k, p) in order {
            let named = p.named();
            if named.iter().any(|i| !matches!(sets.get(*i), Some(Some(_)))) {
                continue;
            }
            if stage == Stage::First && memo.second(k, p, sets) {
                continue;
            }
            if memo.at_last && memo.bound_at == Some(k) {
                continue;
            }
            if memo.quiet(k, p, sets) {
                continue;
            }
            interp.charge(crate::budget::steps::NARROWING)?;
            let before = memo.inputs(k, p, sets);
            let removed = p.apply(sets, interp)?;
            memo.record(k, before, removed);
            changed |= removed;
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

/// Which parts a narrowing run applies (guide section 6.7, "Repetition").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Before the tests at a binder: every part but those of the second
    /// stage.
    First,
    /// Every part.
    All,
}

/// What the walk in written order remembers of the parts of kind 4 and of
/// the bound: the sets each was last applied to, and whether that
/// application removed a value. Applied again to equal sets after removing
/// nothing, such a part would remove nothing again, so it is skipped at no
/// cost.
/// The sets a part was applied to, and whether it removed a value.
type Applied = (Vec<Option<Rc<Poss>>>, bool);

#[derive(Default)]
struct Memo {
    last: std::collections::BTreeMap<usize, Applied>,
    /// Where the bound stands among the parts, once it applies.
    bound_at: Option<usize>,
    /// The run follows a value of the last binder: the bound is not
    /// applied there, since every case it could rule out is complete.
    at_last: bool,
}

fn same_sets(a: &[Option<Rc<Poss>>], b: &[Option<Rc<Poss>>]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| match (x, y) {
            // Equal as sets of values: an assigned binder over a range
            // holds its value as a list of one.
            (Some(x), Some(y)) => {
                Rc::ptr_eq(x, y)
                    || x == y
                    || matches!((x.single(), y.single()), (Some(a), Some(b)) if a == b)
            }
            (None, None) => true,
            _ => false,
        })
}

impl Memo {
    /// Whether the memo keeps track of part `k`: kind 4 or the bound.
    fn tracks(&self, k: usize, p: &Narrowing) -> bool {
        matches!(p, Narrowing::Product(_)) || self.bound_at == Some(k)
    }

    /// The sets of the binders `p` names, for a part the memo tracks.
    fn inputs(&self, k: usize, p: &Narrowing, sets: &Sets) -> Option<Vec<Option<Rc<Poss>>>> {
        if !self.tracks(k, p) {
            return None;
        }
        Some(
            p.named()
                .iter()
                .map(|i| sets.get(*i).cloned().flatten())
                .collect(),
        )
    }

    /// Part `k` was applied to `before` and removed a value or not.
    fn record(&mut self, k: usize, before: Option<Vec<Option<Rc<Poss>>>>, removed: bool) {
        if let Some(before) = before {
            self.last.insert(k, (before, removed));
        }
    }

    /// Whether part `k`, which the memo tracks, was last applied to sets
    /// equal to these and removed nothing.
    fn quiet(&self, k: usize, p: &Narrowing, sets: &Sets) -> bool {
        if !self.tracks(k, p) {
            return false;
        }
        let Some((before, removed)) = self.last.get(&k) else {
            return false;
        };
        if *removed {
            return false;
        }
        let now: Vec<Option<Rc<Poss>>> = p
            .named()
            .iter()
            .map(|i| sets.get(*i).cloned().flatten())
            .collect();
        same_sets(before, &now)
    }

    /// Whether part `k` belongs to the second stage: the bound, or a part
    /// of kind 4.
    fn second(&self, k: usize, p: &Narrowing, sets: &Sets) -> bool {
        let _ = sets;
        self.bound_at == Some(k) || matches!(p, Narrowing::Product(_))
    }

    /// The bound changed: what was remembered of it no longer holds.
    fn bound_changed(&mut self, at: usize) {
        self.bound_at = Some(at);
        self.last.remove(&at);
    }
}

/// The second stage of narrowing at a binder that is not the last, after
/// the tests (guide section 6.7, "Repetition"): each part of the second
/// stage once, in written order; if one removed a value, narrowing to its
/// fixed point over every part. Gives false when the branch ends.
fn second_stage(
    interp: &mut Interp<'_>,
    parts: &[Narrowing],
    sets: &mut Sets,
    ev: &mut Evidence,
    memo: &mut Memo,
) -> Result<bool, Stop> {
    let mut removed = false;
    for (k, p) in parts.iter().enumerate() {
        let named = p.named();
        if named.iter().any(|i| !matches!(sets.get(*i), Some(Some(_)))) {
            continue;
        }
        if !memo.second(k, p, sets) || memo.quiet(k, p, sets) {
            continue;
        }
        interp.charge(crate::budget::steps::NARROWING)?;
        let before = memo.inputs(k, p, sets);
        let r = p.apply(sets, interp)?;
        memo.record(k, before, r);
        if named
            .iter()
            .any(|i| matches!(sets.get(*i), Some(Some(s)) if s.is_empty()))
        {
            return Ok(false);
        }
        removed |= r;
    }
    if removed {
        return fixed_point(interp, parts, sets, ev, memo, Stage::All);
    }
    Ok(true)
}

/// A part of kind 4 whose binders are all bound, applied in its written
/// place among the tested parts at a binder where parts are tested: false
/// when it removes the value, which ends the branch. Skipped as
/// [`Memo::quiet`] says.
fn check_part(
    interp: &mut Interp<'_>,
    parts: &[Narrowing],
    k: usize,
    sets: &mut Sets,
    memo: &mut Memo,
) -> Result<bool, Stop> {
    let Some(p) = parts.get(k) else {
        return Ok(true);
    };
    if memo.quiet(k, p, sets) {
        return Ok(true);
    }
    interp.charge(crate::budget::steps::NARROWING)?;
    let before = memo.inputs(k, p, sets);
    let removed = p.apply(sets, interp)?;
    memo.record(k, before, removed);
    Ok(!p
        .named()
        .iter()
        .any(|i| matches!(sets.get(*i), Some(Some(s)) if s.is_empty())))
}

/// A list or set whose possible-value set was built lately, with it.
enum Built {
    List(Rc<[Value]>, Rc<Poss>),
    Set(Rc<std::collections::BTreeSet<Value>>, Rc<Poss>),
}

thread_local! {
    /// The sets of the last few long lists and sets that a narrowing part
    /// ranged over. A form evaluated again and again over the same list (an
    /// inner `some x in xs: x = v`) then does not sort the whole list at
    /// every evaluation, work that no step pays for. Keyed by the shared
    /// items themselves, which the entry keeps alive, so a hit is the same
    /// items and gives the same set.
    static BUILT: std::cell::RefCell<Vec<Built>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Lists and sets shorter than this are built every time.
const BUILT_FROM: usize = 64;
/// How many sets [`BUILT`] keeps.
const BUILT_KEPT: usize = 8;

/// The possible values of a binder whose domain has these items: all of
/// them ([`Poss::from_items`]), remembered for a long list or set. A list or
/// set newly remembered outlives every round ([`Interp::escape`]).
pub(super) fn initial_set(interp: &mut Interp<'_>, items: &Items) -> Rc<Poss> {
    let long = match items {
        Items::List(xs) => xs.len() >= BUILT_FROM,
        Items::Set(xs) => xs.len() >= BUILT_FROM,
        _ => false,
    };
    if !long {
        return Rc::new(Poss::from_items(items));
    }
    BUILT.with(|built| {
        let mut built = built.borrow_mut();
        let hit = built.iter().position(|b| match (b, items) {
            (Built::List(k, _), Items::List(xs)) => Rc::ptr_eq(k, xs),
            (Built::Set(k, _), Items::Set(xs)) => Rc::ptr_eq(k, xs),
            _ => false,
        });
        if let Some(at) = hit {
            let b = built.remove(at);
            let set = match &b {
                Built::List(_, p) | Built::Set(_, p) => p.clone(),
            };
            built.push(b);
            return set;
        }
        let set = Rc::new(Poss::from_items(items));
        let entry = match items {
            Items::List(xs) => Built::List(xs.clone(), set.clone()),
            Items::Set(xs) => Built::Set(xs.clone(), set.clone()),
            _ => return set,
        };
        if built.len() >= BUILT_KEPT {
            built.remove(0);
        }
        built.push(entry);
        interp.escape();
        set
    })
}

/// Where a binder's walk over its domain stands.
enum Cursor {
    /// The next item of a list or the values of a type.
    Index(usize),
    /// Where the next character of a text starts, in bytes.
    Byte(usize),
    /// The least next number of a range to look at.
    Number(Option<Int>),
    /// The item of a set last given.
    After(Option<Value>),
}

impl Cursor {
    fn start(items: &Items) -> Cursor {
        match items {
            Items::Range(..) => Cursor::Number(None),
            Items::Set(_) => Cursor::After(None),
            Items::Text(..) => Cursor::Byte(0),
            _ => Cursor::Index(0),
        }
    }
}

/// Item `i` of a list or the values of a type. A text is walked by its
/// [`Cursor::Byte`] instead.
fn item_at(items: &Items, i: usize) -> Option<Value> {
    match items {
        Items::List(xs) => xs.get(i).cloned(),
        Items::Values(xs) => xs.get(i).cloned(),
        Items::Text(..) | Items::Range(..) | Items::Set(_) => None,
    }
}

fn whole_of(v: &Value) -> Option<Int> {
    match v {
        Value::Number(r) => r.to_int(),
        _ => None,
    }
}

/// One binder being walked.
struct Frame {
    var: usize,
    /// The sets as they stand before this binder takes a value. A binder
    /// that no narrowing part names has no set: every item is possible.
    /// Empty when the condition has no narrowing part.
    sets: Sets,
    items: Rc<Items>,
    cursor: Cursor,
}

impl Frame {
    /// The next value of this binder that is still possible, in the
    /// domain's order.
    fn next(&mut self) -> Option<Value> {
        let set = self.sets.get(self.var).and_then(|s| s.as_deref());
        match (&*self.items, &mut self.cursor) {
            (Items::Range(lo, hi), Cursor::Number(next)) => {
                let n = match set {
                    Some(set) => whole_of(&set.next_at_least(next.as_ref())?)?,
                    None => {
                        let n = match next.take() {
                            Some(n) if n > *lo => n,
                            _ => lo.clone(),
                        };
                        if n > *hi {
                            return None;
                        }
                        n
                    }
                };
                *next = Some(&n + &Int::one());
                Some(Value::Number(Rat::from_int(n)))
            }
            (Items::Set(xs), Cursor::After(last)) => loop {
                let v = match last.as_ref() {
                    None => xs.iter().next(),
                    Some(l) => xs
                        .range((std::ops::Bound::Excluded(l), std::ops::Bound::Unbounded))
                        .next(),
                }?
                .clone();
                *last = Some(v.clone());
                if set.is_none_or(|s| s.contains(&v)) {
                    return Some(v);
                }
            },
            (Items::Text(t, _), Cursor::Byte(at)) => loop {
                let c = crate::unicode::graphemes(t.get(*at..)?).next()?;
                *at += c.len();
                let v = Value::Text(Rc::from(c));
                if set.is_none_or(|s| s.contains(&v)) {
                    return Some(v);
                }
            },
            (items, Cursor::Index(i)) => loop {
                let v = item_at(items, *i)?;
                *i = i.saturating_add(1);
                if set.is_none_or(|s| s.contains(&v)) {
                    return Some(v);
                }
            },
            _ => None,
        }
    }
}

/// The bound of `find … lowest` and `find … highest` (guide section 6.7):
/// once a solution is found, `E <= best` (`E >= best` for `highest`) is one
/// more narrowing part, last.
struct Bound {
    /// `E`.
    poly: Poly,
    /// `lowest` rather than `highest`.
    lowest: bool,
    /// The best value of `E` among the solutions found so far.
    best: Option<Int>,
    /// Where the bound stands among the narrowing parts once it applies.
    at: Option<usize>,
    /// The walk fewest values first: the bound changed and has not been
    /// applied since.
    pending: bool,
}

/// Whether evaluating `e` can only give its value: it calls no tool, no
/// definition and nothing that reads the clock, evaluates no form of its
/// own, and reads only `binders` and names whose evidence is `computed`. Its
/// evidence is then `computed`, so skipping an evaluation of it changes
/// neither the evidence nor the tool log. New kinds of expression are not
/// plain until listed here.
fn plain(e: &CheckedExpr, binders: &[Slot], interp: &Interp<'_>) -> bool {
    let mut ok = true;
    e.visit(&mut |x| {
        ok &= match &x.kind {
            CheckedKind::Number { .. }
            | CheckedKind::Text(_)
            | CheckedKind::Bool(_)
            | CheckedKind::Quantity { .. }
            | CheckedKind::NamedValue { .. }
            | CheckedKind::Field { .. }
            | CheckedKind::Unary { .. }
            | CheckedKind::Binary { .. }
            | CheckedKind::Chain { .. }
            | CheckedKind::Contains { .. }
            | CheckedKind::List(_)
            | CheckedKind::Record(_)
            | CheckedKind::Map(_)
            | CheckedKind::Range { .. }
            | CheckedKind::If { .. } => true,
            CheckedKind::Local(s) => {
                binders.contains(s) || interp.slot_evidence(*s) == Evidence::computed()
            }
            CheckedKind::Call(call) => {
                matches!(call.callee, Callee::Library { .. })
                    && call.callee.function().is_some_and(|f| !f.clock)
            }
            _ => false,
        };
    });
    ok
}

/// The bound of a `find … lowest` or `find … highest`, when it applies: `E`
/// is a sum or difference of terms over whole-number binders and literals
/// (kind 2 or kind 4), every tested part and every domain that depends on an
/// earlier binder is [`plain`], and every binder `E` names that no
/// narrowing part names has a domain computed before the walk.
#[allow(clippy::too_many_arguments)]
fn bound_of(
    interp: &Interp<'_>,
    best: Option<(Best, &CheckedExpr)>,
    binders: &[Binder],
    vars: &[Var],
    infos: &Binders,
    parts: &Parts<'_>,
    dependent: &[bool],
    named: &[bool],
) -> Option<Bound> {
    let (which, e) = best?;
    let poly = polynomial(e, infos)?;
    let slots: Vec<Slot> = vars.iter().map(|v| v.slot).collect();
    let tests_plain = parts
        .tests
        .iter()
        .flatten()
        .all(|p| plain(p, &slots, interp));
    let domains_plain = binders
        .iter()
        .zip(dependent)
        .all(|(b, dep)| !*dep || b.domain.expr().is_some_and(|d| plain(d, &slots, interp)));
    let sets_ready = poly.named.iter().all(|&i| {
        named.get(i).copied().unwrap_or(false)
            || vars
                .get(i)
                .is_some_and(|v| !dependent.get(v.group).copied().unwrap_or(true))
    });
    (tests_plain && domains_plain && sets_ready).then_some(Bound {
        poly,
        lowest: which == Best::Lowest,
        best: None,
        at: None,
        pending: false,
    })
}

impl Bound {
    /// Takes the value of `E` at a solution: when it is better than the
    /// best so far, it becomes the best and the bound part in `narrowing`
    /// is put or replaced.
    fn update(&mut self, value: Int, narrowing: &mut Vec<Narrowing>) -> bool {
        let better = self
            .best
            .as_ref()
            .is_none_or(|b| if self.lowest { value < *b } else { value > *b });
        if !better {
            return false;
        }
        let part = Narrowing::bound(&self.poly, self.lowest, &value);
        self.best = Some(value);
        self.pending = true;
        match self.at.and_then(|k| narrowing.get_mut(k)) {
            Some(slot) => *slot = part,
            None => {
                self.at = Some(narrowing.len());
                narrowing.push(part);
            }
        }
        true
    }
}

/// The walk of one evaluation.
struct Walk<'e> {
    kind: Quantifier,
    binders: &'e [Binder],
    body: Option<&'e CheckedExpr>,
    vars: Vec<Var>,
    dependent: Vec<bool>,
    fixed: Vec<Option<Rc<Items>>>,
    parts: Parts<'e>,
    /// For each binder, whether a narrowing part names it.
    named: Vec<bool>,
    /// Whether a binder that no narrowing part names has an empty domain
    /// computed before the walk (`find`, `count`, `some`): then no prefix
    /// has a complete case and nothing is tested.
    empty_unnamed: bool,
    /// Whether the walk gives values fewest first ([`fewest::applies`]).
    fewest: bool,
    /// The bound of `find … lowest` or `find … highest`, when it applies.
    bound: Option<Bound>,
    /// The walk in written order: what it remembers of kind 4 and the bound.
    memo: Memo,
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
    let mut infos = binder_infos(binders, &vars);
    if *kind != Quantifier::All {
        mark_constants(&mut infos, interp, binders, &vars, &fixed, body.as_deref());
    }
    let parts = if *kind == Quantifier::All {
        // `all` neither narrows nor tests early.
        Parts {
            narrowing: Vec::new(),
            tests: vec![Vec::new(); n.saturating_add(1)],
            checks: vec![Vec::new(); n.saturating_add(1)],
        }
    } else {
        classify_parts(body.as_deref(), &infos, n)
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
    let mut named = vec![false; n];
    for p in &parts.narrowing {
        for i in p.named() {
            if let Some(x) = named.get_mut(i) {
                *x = true;
            }
        }
    }
    let bound = bound_of(
        interp,
        best.as_ref().map(|(w, e)| (*w, &**e)),
        binders,
        &vars,
        &infos,
        &parts,
        &dependent,
        &named,
    );
    if let Some(b) = &bound {
        for &i in &b.poly.named {
            if let Some(x) = named.get_mut(i) {
                *x = true;
            }
        }
    }
    let empty_unnamed = *kind != Quantifier::All
        && vars.iter().zip(&named).any(|(v, named)| {
            !named && matches!(fixed.get(v.group), Some(Some(items)) if items.is_empty())
        });
    let fewest = fewest::applies(*kind, binders, &fixed, &parts, n);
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
        body: body.as_deref(),
        current: vec![None; n],
        vars,
        dependent,
        fixed,
        parts,
        named,
        empty_unnamed,
        fewest,
        bound,
        memo: Memo::default(),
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
    fn tests_pass(
        &mut self,
        interp: &mut Interp<'_>,
        level: usize,
        sets: &mut Sets,
    ) -> Result<bool, Stop> {
        let Some(parts) = self.parts.tests.get(level) else {
            return Ok(true);
        };
        let checks = self.parts.checks.get(level).map_or(&[][..], Vec::as_slice);
        for (j, p) in parts.iter().enumerate() {
            for &(_, k) in checks.iter().filter(|(at, _)| *at == j) {
                if !check_part(interp, &self.parts.narrowing, k, sets, &mut self.memo)? {
                    return Ok(false);
                }
            }
            let (holds, pev) = interp.truth_of(p)?;
            self.ev.combine(&pev);
            if !holds {
                return Ok(false);
            }
        }
        for &(_, k) in checks.iter().filter(|(at, _)| *at == parts.len()) {
            if !check_part(interp, &self.parts.narrowing, k, sets, &mut self.memo)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The first narrowing run at `level` leaves out the second stage only
    /// when parts are tested there.
    fn stage_at(&self, level: usize) -> Stage {
        if self.parts.tests.get(level).is_some_and(|t| !t.is_empty()) {
            Stage::First
        } else {
            Stage::All
        }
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
    /// group of binder `i - 1` (whose items are `prev`).
    fn frame(
        &mut self,
        interp: &mut Interp<'_>,
        i: usize,
        mut sets: Sets,
        prev: Option<Rc<Items>>,
    ) -> Result<Frame, Stop> {
        let g = self.vars.get(i).map_or(0, |v| v.group);
        let same_group = i > 0 && self.vars.get(i - 1).is_some_and(|v| v.group == g);
        let items = match (same_group, prev) {
            (true, Some(items)) => items,
            _ => {
                let items = self.group_items(interp, g)?;
                if self.dependent.get(g).copied().unwrap_or(false) {
                    // The group's names that a part names get their sets now.
                    let mut set: Option<Rc<Poss>> = None;
                    for (j, v) in self.vars.iter().enumerate() {
                        if v.group == g
                            && self.named.get(j).copied().unwrap_or(false)
                            && let Some(s) = sets.get_mut(j)
                        {
                            let p = match &set {
                                Some(p) => p.clone(),
                                None => {
                                    let p = initial_set(interp, &items);
                                    set = Some(p.clone());
                                    p
                                }
                            };
                            *s = Some(p.clone());
                        }
                    }
                }
                items
            }
        };
        let cursor = Cursor::start(&items);
        Ok(Frame {
            var: i,
            sets,
            items,
            cursor,
        })
    }

    /// The walk. Ends early when `all` or `some` is decided.
    ///
    /// Only the binders that a narrowing part names get a set of possible
    /// values (built when the walk starts, or when a dependent domain is
    /// computed); every value of any other binder stays possible, so a set
    /// for it would only be read by the check for an empty domain, which
    /// `empty_unnamed` answers once.
    fn run(&mut self, interp: &mut Interp<'_>) -> Result<(), Stop> {
        if self.fewest {
            return self.run_fewest(interp);
        }
        let n = self.vars.len();
        let narrows = !self.parts.narrowing.is_empty() || self.bound.is_some();
        let mut sets: Sets = if narrows {
            self.vars
                .iter()
                .zip(&self.named)
                .map(|(v, named)| match self.fixed.get(v.group) {
                    Some(Some(items)) if *named => Some(initial_set(interp, items)),
                    _ => None,
                })
                .collect()
        } else {
            Vec::new()
        };
        let stage0 = self.stage_at(0);
        if narrows
            && !fixed_point(
                interp,
                &self.parts.narrowing,
                &mut sets,
                &mut self.ev,
                &mut self.memo,
                stage0,
            )?
        {
            return Ok(());
        }
        if self.empty_unnamed {
            return Ok(());
        }
        if !self.tests_pass(interp, 0, &mut sets)? {
            return Ok(());
        }
        if narrows
            && n > 0
            && self.stage_at(0) == Stage::First
            && !second_stage(
                interp,
                &self.parts.narrowing,
                &mut sets,
                &mut self.ev,
                &mut self.memo,
            )?
        {
            return Ok(());
        }
        let mut rounds = Rounds::new(interp, self.ev.weight());
        if n == 0 {
            self.complete(interp, &mut rounds)?;
            return Ok(());
        }
        let first = self.frame(interp, 0, sets, None)?;
        let mut stack = vec![first];
        rounds.enter(interp);
        while let Some(top) = stack.last_mut() {
            let i = top.var;
            let slot = self
                .vars
                .get(i)
                .map(|x| x.slot)
                .ok_or_else(|| internal("a binder"))?;
            let Some(v) = top.next() else {
                // The binder's last value is dead with its walk.
                interp.clear_slot(slot);
                if let Some(c) = self.current.get_mut(i) {
                    *c = None;
                }
                stack.pop();
                rounds.leave(interp, self.ev.weight())?;
                continue;
            };
            // The value before is dead once this one is bound.
            interp.set_slot(slot, v.clone())?;
            if let Some(c) = self.current.get_mut(i) {
                *c = None;
            }
            rounds.next(interp, self.ev.weight())?;
            interp.bump_progress();
            interp.charge_item(&top.items, &v)?;
            interp.charge_case()?;
            let last = i.saturating_add(1) == n;
            let child = if narrows {
                let mut child = top.sets.clone();
                if let Some(s @ Some(_)) = child.get_mut(i) {
                    *s = Some(Rc::new(Poss::single_of(v.clone())));
                }
                Some(child)
            } else {
                None
            };
            let items = if last { None } else { Some(top.items.clone()) };
            if let Some(c) = self.current.get_mut(i) {
                *c = Some(v);
            }
            self.memo.at_last = last;
            let stage = self.stage_at(i + 1);
            let child = match child {
                Some(mut child) => {
                    if !fixed_point(
                        interp,
                        &self.parts.narrowing,
                        &mut child,
                        &mut self.ev,
                        &mut self.memo,
                        stage,
                    )? {
                        continue;
                    }
                    child
                }
                None => Vec::new(),
            };
            let mut child = child;
            if !self.tests_pass(interp, i.saturating_add(1), &mut child)? {
                continue;
            }
            if narrows
                && !last
                && self.stage_at(i + 1) == Stage::First
                && !second_stage(
                    interp,
                    &self.parts.narrowing,
                    &mut child,
                    &mut self.ev,
                    &mut self.memo,
                )?
            {
                continue;
            }
            if last {
                if self.complete(interp, &mut rounds)? {
                    return Ok(());
                }
                continue;
            }
            let next = self.frame(interp, i + 1, child, items)?;
            stack.push(next);
            rounds.enter(interp);
        }
        Ok(())
    }

    /// A complete case. Gives true when it decides an `all` or a `some`.
    /// `find` keeps the solution: its record, and each value in it that is
    /// not an item of a domain computed before the walk.
    fn complete(&mut self, interp: &mut Interp<'_>, rounds: &mut Rounds) -> Result<bool, Stop> {
        match self.kind {
            Quantifier::Find => {
                let values: Vec<Value> = self.current.iter().flatten().cloned().collect();
                self.take_bound(interp, &values)?;
                let record = self.record(&values);
                interp.charge_value(&record)?;
                rounds.keep_bytes(interp, crate::value::memory_cost(&record));
                for (var, v) in self.vars.iter().zip(&values) {
                    let shared = matches!(
                        self.fixed.get(var.group),
                        Some(Some(items)) if !items.items_are_new()
                    );
                    if !shared {
                        rounds.keep(interp, v);
                    }
                }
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
                let Some(body) = self.body else {
                    return Err(internal("an all with no condition"));
                };
                let (holds, bev) = interp.truth_of(body)?;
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

    /// A solution's values given to the bound, if the form has one: the
    /// value of `E` costs only the number costs of computing it.
    fn take_bound(&mut self, interp: &mut Interp<'_>, values: &[Value]) -> Result<(), Stop> {
        let Some(bound) = self.bound.as_mut() else {
            return Ok(());
        };
        let at = |i: usize| values.get(i).and_then(whole_of);
        if let Some(v) = bound.poly.value_at(&at, interp)?
            && bound.update(v, &mut self.parts.narrowing)
            && let Some(k) = bound.at
        {
            self.memo.bound_changed(k);
        }
        Ok(())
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
            // Each solution's values are freed once its record is made.
            let solutions = std::mem::take(&mut self.solutions);
            let records = solutions.into_iter().map(|s| self.record(&s)).collect();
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

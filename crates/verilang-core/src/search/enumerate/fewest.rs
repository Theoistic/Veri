//! Fewest values first: the walk of a pure constraint puzzle (implementation
//! guide section 6.7, "Fewest values first").
//!
//! It applies only when the form is a `find`, `count` or `some` whose every
//! domain is computed before the walk and is a range, or a list, set or type
//! of whole numbers or named values, and whose every condition part narrows
//! and reads nothing but its binders and literals ([`applies`]). Then no part
//! can raise an error, call a tool or depend on the order of the walk, and a
//! complete case is a solution exactly when narrowing leaves every binder its
//! value. The walk gives a value next to the binder that is not yet assigned
//! and has the fewest possible values (the first in written order among
//! equals), each binder's possible values in rising order, one value of each
//! group of equal values. Each value given is one case and is followed by
//! narrowing to its fixed point, as in the walk in written order.
//!
//! The result is the written-order walk's: solutions are put back in its
//! order (by the positions of their values in their domains, the first
//! binder most significant), a value that a list holds twice gives each of
//! its positions, `count` counts every position, and `some` keeps the first
//! solution in that order. To find it, once a solution is known a branch is
//! left, at no cost, as soon as its possible values cannot give an earlier
//! one.
//!
//! The walk releases memory per round as the walk in written order does
//! (`eval/rounds.rs`): a round is one value given to the binder being
//! picked, with the cases below it; `find` keeps each solution, `some` each
//! earliest solution it holds, and `count` nothing. Nothing here is written
//! to a slot, calls a tool or adds evidence, so nothing escapes a round.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;
use std::rc::Rc;

use super::{Walk, initial_set, item_at, whole_of};
use crate::check::Binder;
use crate::eval::{Interp, Items, Rounds, Stop};
use crate::num::Int;
use crate::syntax::ast::Quantifier;
use crate::types::Type;
use crate::value::Value;

use super::super::bfs::internal;
use super::super::narrow::{Narrowing, Poss, Sets, inconsistent_cycle};
use super::Parts;

/// Whether the form's walk gives values fewest first (see the module
/// documentation).
pub(super) fn applies(
    kind: Quantifier,
    binders: &[Binder],
    fixed: &[Option<Rc<Items>>],
    parts: &Parts<'_>,
    n: usize,
) -> bool {
    kind != Quantifier::All
        && n >= 2
        && !parts.narrowing.is_empty()
        && parts.tests.iter().all(|level| level.is_empty())
        && parts.narrowing.iter().all(|p| p.outer().is_none())
        // A part of kind 4 keeps the walk in written order: before kind 4
        // such a part was tested, and the walk in written order is the one
        // those forms had (a `some` can need far more cases in another
        // order).
        && !parts
            .narrowing
            .iter()
            .any(|p| matches!(p, Narrowing::Product(_)))
        && binders.len() == fixed.len()
        && binders.iter().zip(fixed).all(|(b, items)| {
            let whole = matches!(b.item, Type::Nat | Type::Int);
            let named = matches!(b.item, Type::Named(_));
            match items.as_deref() {
                Some(Items::Range(..)) => true,
                Some(Items::List(_) | Items::Set(_)) => whole || named,
                Some(Items::Values(_)) => named,
                _ => false,
            }
        })
}

/// For each binder, the narrowing parts that name it, in written order.
fn watchers(parts: &[Narrowing], n: usize) -> Vec<Vec<usize>> {
    let mut watch = vec![Vec::new(); n];
    for (k, p) in parts.iter().enumerate() {
        for i in p.named() {
            if let Some(w) = watch.get_mut(i)
                && !w.contains(&k)
            {
                w.push(k);
            }
        }
    }
    watch
}

/// Narrowing to its fixed point, as passes of the narrowing parts in
/// written order that leave out every part none of whose binders has lost a
/// value since the part was last applied: applied again to the same sets, it
/// would remove nothing. The first pass applies the parts in `pass`. A
/// part made pending by an earlier part of the same pass is applied in that
/// pass, one made pending by itself or a later part in the next. It ends, as
/// the walk in written order does, where no part removes a value, with fewer
/// applications, each costing one step as there. Gives false when a binder
/// is left with no possible value. At the sixteenth pass the check for an
/// inconsistent cycle runs, as there.
fn propagate(
    interp: &mut Interp<'_>,
    parts: &[Narrowing],
    watch: &[Vec<usize>],
    sets: &mut Sets,
    mut pass: BTreeSet<usize>,
) -> Result<bool, Stop> {
    let mut passes = 0u32;
    while !pass.is_empty() {
        passes = passes.saturating_add(1);
        if passes == 16 && inconsistent_cycle(parts, sets, interp)? {
            return Ok(false);
        }
        let mut next = BTreeSet::new();
        while let Some(k) = pass.pop_first() {
            let Some(p) = parts.get(k) else {
                continue;
            };
            let named = p.named();
            let before: Vec<Option<Rc<Poss>>> = named
                .iter()
                .map(|i| sets.get(*i).cloned().flatten())
                .collect();
            interp.charge(crate::budget::steps::NARROWING)?;
            p.apply(sets, interp)?;
            for (i, was) in named.iter().zip(before) {
                let now = sets.get(*i).and_then(|s| s.as_ref());
                if matches!((&was, now), (Some(a), Some(b)) if Rc::ptr_eq(a, b)) {
                    continue;
                }
                if now.is_some_and(|s| s.is_empty()) {
                    return Ok(false);
                }
                for &w in watch.get(*i).map_or(&[][..], |w| w.as_slice()) {
                    if w > k {
                        pass.insert(w);
                    } else {
                        next.insert(w);
                    }
                }
            }
        }
        pass = next;
    }
    Ok(!sets.iter().any(|s| matches!(s, Some(s) if s.is_empty())))
}

/// Where a value stands in its binder's domain.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    /// In a range or a set, whose order is that of the values: the value.
    Value(Value),
    /// In a list or the values of a type: its position.
    At(usize),
}

/// The binder being given values, with the sets before it takes one.
struct Pick {
    var: usize,
    sets: Sets,
    /// The value last given.
    last: Option<Value>,
    /// No later value can give an earlier solution (see the walk).
    done: bool,
}

impl Pick {
    /// The least possible value above the last one given.
    fn next(&mut self) -> Option<Value> {
        if self.done {
            return None;
        }
        let set = self.sets.get(self.var)?.as_deref()?;
        let v = match (set, self.last.as_ref()) {
            (_, None) => set.next_at_least(None),
            (Poss::Interval { .. }, Some(l)) => {
                set.next_at_least(Some(&(&whole_of(l)? + &Int::one())))
            }
            (Poss::Explicit(s), Some(l)) => s
                .range((Bound::Excluded(l), Bound::Unbounded))
                .next()
                .cloned(),
        }?;
        self.last = Some(v.clone());
        Some(v)
    }
}

/// The binder not yet assigned with the fewest possible values, the first
/// in written order among equals.
fn fewest(sets: &Sets, assigned: &[bool]) -> Option<usize> {
    let mut best: Option<(usize, crate::num::Nat)> = None;
    for (i, s) in sets.iter().enumerate() {
        if assigned.get(i).copied().unwrap_or(true) {
            continue;
        }
        let size = s.as_deref().map(Poss::size)?;
        if best.as_ref().is_none_or(|(_, b)| size < *b) {
            best = Some((i, size));
        }
    }
    best.map(|(i, _)| i)
}

/// The positions of the values of a binder's domain.
enum Places {
    /// A range or a set: a value stands for its position.
    Ordered,
    /// A list or the values of a type: each value's positions, rising.
    At(BTreeMap<Value, Vec<usize>>),
}

impl Places {
    fn of(items: &Items) -> Places {
        match items {
            Items::Range(..) | Items::Set(_) => Places::Ordered,
            other => {
                let mut at: BTreeMap<Value, Vec<usize>> = BTreeMap::new();
                for (i, v) in other.values().enumerate() {
                    at.entry(v).or_default().push(i);
                }
                Places::At(at)
            }
        }
    }

    /// The keys of the positions holding a value equal to `v`, rising.
    fn keys(&self, v: &Value) -> Vec<Key> {
        match self {
            Places::Ordered => vec![Key::Value(v.clone())],
            Places::At(at) => at
                .get(v)
                .map(|ps| ps.iter().map(|p| Key::At(*p)).collect())
                .unwrap_or_default(),
        }
    }

    /// The least key among the possible values `p`.
    fn least(&self, p: &Poss) -> Option<Key> {
        match (self, p) {
            (Places::Ordered, _) => p.next_at_least(None).map(Key::Value),
            (Places::At(at), Poss::Explicit(s)) => s
                .iter()
                .filter_map(|v| at.get(v).and_then(|ps| ps.first()))
                .min()
                .map(|p| Key::At(*p)),
            (Places::At(_), Poss::Interval { .. }) => None,
        }
    }

    /// The domain's own item at `key`.
    fn item(&self, items: &Items, key: &Key) -> Option<Value> {
        match key {
            Key::Value(v) => Some(v.clone()),
            Key::At(p) => item_at(items, *p),
        }
    }
}

/// Whether the sets still allow a case earlier, in the written-order walk,
/// than the one with keys `best`.
fn could_beat(sets: &Sets, places: &[&Places], best: &[Key]) -> bool {
    for ((s, places), b) in sets.iter().zip(places).zip(best) {
        let Some(least) = s.as_deref().and_then(|p| places.least(p)) else {
            return false;
        };
        match least.cmp(b) {
            std::cmp::Ordering::Less => return true,
            std::cmp::Ordering::Greater => return false,
            std::cmp::Ordering::Equal => {}
        }
    }
    false
}

impl Walk<'_> {
    /// The walk fewest values first (see the module documentation).
    pub(super) fn run_fewest(&mut self, interp: &mut Interp<'_>) -> Result<(), Stop> {
        let n = self.vars.len();
        let mut domains: Vec<Rc<Items>> = Vec::with_capacity(n);
        for v in &self.vars {
            let items = self
                .fixed
                .get(v.group)
                .and_then(|x| x.clone())
                .ok_or_else(|| internal("a domain computed before the walk"))?;
            domains.push(items);
        }
        let mut sets: Sets = domains
            .iter()
            .map(|d| Some(initial_set(interp, d)))
            .collect();
        // The condition's parts, and the bound of `lowest` or `highest` once
        // a solution is found.
        let mut parts: Vec<Narrowing> = self.parts.narrowing.clone();
        let mut watch = watchers(&parts, n);
        if !propagate(
            interp,
            &parts,
            &watch,
            &mut sets,
            (0..parts.len()).collect(),
        )? {
            return Ok(());
        }
        let group_places: Vec<Places> = self
            .fixed
            .iter()
            .map(|d| d.as_deref().map_or(Places::Ordered, Places::of))
            .collect();
        let places: Vec<&Places> = self
            .vars
            .iter()
            .map(|v| group_places.get(v.group).unwrap_or(&Places::Ordered))
            .collect();
        let mut assigned = vec![false; n];
        let first = fewest(&sets, &assigned).ok_or_else(|| internal("a binder"))?;
        if let Some(a) = assigned.get_mut(first) {
            *a = true;
        }
        let mut stack = vec![Pick {
            var: first,
            sets,
            last: None,
            done: false,
        }];
        let mut rounds = Rounds::new(interp, self.ev.weight());
        rounds.enter(interp);
        // `find`: the solutions with their keys; `some`: the earliest.
        let mut found: Vec<(Vec<Key>, Vec<Value>)> = Vec::new();
        let mut best: Option<(Vec<Key>, Vec<Value>)> = None;
        while let Some(top) = stack.last_mut() {
            let i = top.var;
            let Some(v) = top.next() else {
                if let Some(a) = assigned.get_mut(i) {
                    *a = false;
                }
                stack.pop();
                rounds.leave(interp, self.ev.weight())?;
                continue;
            };
            rounds.next(interp, self.ev.weight())?;
            let mut child = top.sets.clone();
            // A binder with one possible value keeps its set: narrowing is
            // at its fixed point with it, so nothing is applied after it.
            let lost = match child.get_mut(i) {
                Some(s) if s.as_deref().is_none_or(|p| p.single().is_none()) => {
                    *s = Some(Rc::new(Poss::single_of(v.clone())));
                    true
                }
                _ => false,
            };
            if let Some((b, _)) = &best
                && !could_beat(&child, &places, b)
            {
                // Over a range or a set the values come in the order of
                // their positions, and only this binder's set differs from
                // value to value: no later value can give an earlier
                // solution either. Skipped values cost nothing, so leaving
                // now changes no count; it ends a walk over a huge range.
                if matches!(places.get(i), Some(Places::Ordered)) {
                    top.done = true;
                }
                continue;
            }
            let items = domains.get(i).ok_or_else(|| internal("a binder"))?;
            interp.bump_progress();
            interp.charge_item(items, &v)?;
            interp.charge_case()?;
            let mut pending: BTreeSet<usize> = match watch.get(i) {
                Some(w) if lost => w.iter().copied().collect(),
                _ => BTreeSet::new(),
            };
            // A bound that changed is applied in the first pass of the next
            // narrowing run.
            if let Some(b) = self.bound.as_mut()
                && b.pending
            {
                b.pending = false;
                pending.extend(b.at);
            }
            if !propagate(interp, &parts, &watch, &mut child, pending)? {
                continue;
            }
            if let Some((b, _)) = &best
                && !could_beat(&child, &places, b)
            {
                continue;
            }
            let Some(next) = fewest(&child, &assigned) else {
                // A complete case: every binder has its one value.
                let mut keys: Vec<Vec<Key>> = Vec::with_capacity(n);
                for (s, p) in child.iter().zip(&places) {
                    let value = s
                        .as_deref()
                        .and_then(Poss::single)
                        .ok_or_else(|| internal("a binder without its value"))?;
                    keys.push(p.keys(&value));
                }
                match self.kind {
                    Quantifier::Count => {
                        let ways = keys
                            .iter()
                            .fold(1u64, |acc, k| acc.saturating_mul(k.len() as u64));
                        self.count = self.count.saturating_add(ways);
                    }
                    Quantifier::Some => {
                        let first: Vec<Key> =
                            keys.iter().filter_map(|k| k.first().cloned()).collect();
                        let own = own_items(&domains, &places, &first)?;
                        keep_values(interp, &mut rounds, &domains, &own);
                        best = Some((first, own));
                    }
                    _ => {
                        if let Some(b) = self.bound.as_mut() {
                            let at = |j: usize| {
                                child
                                    .get(j)
                                    .and_then(|s| s.as_deref())
                                    .and_then(Poss::single)
                                    .as_ref()
                                    .and_then(whole_of)
                            };
                            if let Some(value) = b.poly.value_at(&at, interp)? {
                                b.update(value, &mut parts);
                                watch = watchers(&parts, n);
                            }
                        }
                        for k in product(&keys) {
                            let own = own_items(&domains, &places, &k)?;
                            let record = self.record(&own);
                            interp.charge_value(&record)?;
                            rounds.keep_bytes(interp, crate::value::memory_cost(&record));
                            keep_values(interp, &mut rounds, &domains, &own);
                            found.push((k, own));
                        }
                    }
                }
                continue;
            };
            if let Some(a) = assigned.get_mut(next) {
                *a = true;
            }
            stack.push(Pick {
                var: next,
                sets: child,
                last: None,
                done: false,
            });
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        self.solutions = found.into_iter().map(|(_, own)| own).collect();
        if let Some((_, own)) = best {
            self.witness = Some(
                self.vars
                    .iter()
                    .zip(own)
                    .map(|(v, x)| (v.name.clone(), x))
                    .collect(),
            );
        }
        Ok(())
    }
}

/// Keeps a solution's values in the round: each that is a new value, not an
/// item shared with its domain, as the walk in written order keeps them.
fn keep_values(interp: &mut Interp<'_>, rounds: &mut Rounds, domains: &[Rc<Items>], own: &[Value]) {
    for (d, v) in domains.iter().zip(own) {
        if d.items_are_new() {
            rounds.keep(interp, v);
        }
    }
}

/// The domains' own items at these keys.
fn own_items(domains: &[Rc<Items>], places: &[&Places], keys: &[Key]) -> Result<Vec<Value>, Stop> {
    domains
        .iter()
        .zip(places)
        .zip(keys)
        .map(|((d, p), k)| {
            p.item(d, k)
                .ok_or_else(|| internal("a position outside its domain"))
        })
        .collect()
}

/// Every choice of one key per binder, in rising order, the first binder
/// most significant.
fn product(keys: &[Vec<Key>]) -> Vec<Vec<Key>> {
    let mut out: Vec<Vec<Key>> = vec![Vec::new()];
    for ks in keys {
        let mut next = Vec::with_capacity(out.len().saturating_mul(ks.len()));
        for prefix in &out {
            for k in ks {
                let mut p = prefix.clone();
                p.push(k.clone());
                next.push(p);
            }
        }
        out = next;
    }
    out
}

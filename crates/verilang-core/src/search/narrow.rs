//! The narrowing rules (implementation guide section 6.7,
//! "Enumeration"): the sets of values still possible for each binder, the
//! classification of the condition's parts, and one application of a
//! narrowing part.
//!
//! A part is classified once, before the walk, from its shape alone:
//!
//! 1. `distinct(…)` whose arguments are binders, each named once;
//! 2. a single comparison `=`, `<`, `<=`, `>` or `>=` whose two sides are sums
//!    or differences of terms (a whole-number literal, a binder, or a
//!    whole-number literal times a binder, each with at most one leading
//!    minus), every binder in it ranging over whole numbers, and some binder
//!    keeping a coefficient other than zero once like terms are combined;
//! 3. `x = v`, `x != v`, `x = y` or `x != y`, with `x` and `y` two different
//!    binders and `v` a literal or a name bound outside the form;
//! 4. a single comparison like kind 2 whose terms are products of
//!    whole-number literals, binders and powers of a binder, some term written
//!    with two or more binder factors (`narrow/product.rs`).
//!
//! A part that fits both kind 2 and kind 3 is kind 3; kind 4 is tried last. A chain is split into
//! its links when every link is a narrowing part (see [`classify`]). Every
//! other part is tested.
//!
//! The possible values of a binder over a range are kept as an interval with
//! holes, never as the list of its numbers, so a huge range costs nothing
//! until the walk tries its values. Kind 2 is exact whole-number and fraction
//! arithmetic (`num::Int`, `num::Rat`): no overflow and no floating point.

mod matching;
pub(super) mod product;

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::check::{Callee, CheckedExpr, CheckedKind, Slot};
use crate::eval::{Interp, Items, Stop};
use crate::num::{Int, Nat, Rat};
use crate::syntax::ast::{BinaryOp, CompareOp, UnaryOp};
use crate::types::Type;
use crate::value::Value;

use super::bfs::internal;

// ---------------------------------------------------------------------------
// Possible values.

/// The values still possible for one binder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Poss {
    /// The whole numbers `lo..hi` except the holes; empty when `lo > hi`.
    /// Kept normal: `lo` and `hi` are not holes, every hole is strictly
    /// between them, and an empty interval has no holes.
    Interval {
        /// The least possible value.
        lo: Int,
        /// The greatest possible value.
        hi: Int,
        /// Values between them that are no longer possible.
        holes: BTreeSet<Int>,
    },
    /// The possible values, one of each group of equal values (the
    /// language's equality, which `Value`'s order agrees with).
    Explicit(BTreeSet<Value>),
}

/// A bound on `t = a * v` in kind 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rel {
    /// `t <= bound`.
    Le,
    /// `t < bound`.
    Lt,
    /// `t >= bound`.
    Ge,
    /// `t > bound`.
    Gt,
}

fn rel_holds(t: &Rat, rel: Rel, bound: &Rat) -> bool {
    match rel {
        Rel::Le => t <= bound,
        Rel::Lt => t < bound,
        Rel::Ge => t >= bound,
        Rel::Gt => t > bound,
    }
}

/// `ceil(x)` as an `Int`.
fn ceil(x: &Rat) -> Int {
    x.ceil()
}

/// `floor(x)` as an `Int`.
fn floor(x: &Rat) -> Int {
    x.floor()
}

fn whole(v: &Value) -> Option<Int> {
    match v {
        Value::Number(r) => r.to_int(),
        _ => None,
    }
}

impl Poss {
    /// The possible values of a binder whose domain has these items: all of
    /// them.
    pub(super) fn from_items(items: &Items) -> Poss {
        match items {
            Items::Range(lo, hi) => Poss::Interval {
                lo: lo.clone(),
                hi: hi.clone(),
                holes: BTreeSet::new(),
            }
            .normal(),
            other => Poss::Explicit(other.values().collect()),
        }
    }

    /// The one value of an assigned binder.
    pub(super) fn single_of(v: Value) -> Poss {
        let mut s = BTreeSet::new();
        s.insert(v);
        Poss::Explicit(s)
    }

    /// The interval made normal (see [`Poss::Interval`]).
    fn normal(self) -> Poss {
        match self {
            Poss::Interval {
                mut lo,
                mut hi,
                mut holes,
            } => {
                if lo > hi {
                    return Poss::Interval {
                        lo,
                        hi,
                        holes: BTreeSet::new(),
                    };
                }
                holes.retain(|h| *h >= lo && *h <= hi);
                // Each round removes a hole, so this ends.
                while holes.remove(&lo) {
                    lo = &lo + &Int::one();
                }
                while lo <= hi && holes.remove(&hi) {
                    hi = &hi - &Int::one();
                }
                if lo > hi {
                    holes.clear();
                }
                Poss::Interval { lo, hi, holes }
            }
            e @ Poss::Explicit(_) => e,
        }
    }

    /// Whether no value is possible.
    pub(super) fn is_empty(&self) -> bool {
        match self {
            Poss::Interval { lo, hi, .. } => lo > hi,
            Poss::Explicit(s) => s.is_empty(),
        }
    }

    /// How many values are possible.
    pub(super) fn size(&self) -> Nat {
        match self {
            Poss::Interval { lo, hi, holes } => {
                if lo > hi {
                    Nat::zero()
                } else {
                    let n = &(hi - lo) + &Int::one();
                    (&n - &Int::from_usize(holes.len())).magnitude()
                }
            }
            Poss::Explicit(s) => Nat::from_usize(s.len()),
        }
    }

    /// The one possible value, when exactly one is possible.
    pub(super) fn single(&self) -> Option<Value> {
        match self {
            Poss::Interval { lo, hi, .. } if lo == hi => {
                Some(Value::Number(Rat::from_int(lo.clone())))
            }
            Poss::Interval { .. } => None,
            Poss::Explicit(s) if s.len() == 1 => s.iter().next().cloned(),
            Poss::Explicit(_) => None,
        }
    }

    /// Whether a value equal to `v` is possible.
    pub(super) fn contains(&self, v: &Value) -> bool {
        match self {
            Poss::Interval { lo, hi, holes } => match whole(v) {
                Some(n) => n >= *lo && n <= *hi && !holes.contains(&n),
                None => false,
            },
            Poss::Explicit(s) => s.contains(v),
        }
    }

    /// The set without the values equal to `v`, if that removes one.
    fn without(&self, v: &Value) -> Option<Poss> {
        if !self.contains(v) {
            return None;
        }
        match self {
            Poss::Interval { lo, hi, holes } => {
                let n = whole(v)?;
                let mut holes = holes.clone();
                holes.insert(n);
                Some(
                    Poss::Interval {
                        lo: lo.clone(),
                        hi: hi.clone(),
                        holes,
                    }
                    .normal(),
                )
            }
            Poss::Explicit(s) => {
                let mut s = s.clone();
                s.remove(v);
                Some(Poss::Explicit(s))
            }
        }
    }

    /// The set cut to the values equal to `v`, if that removes one. The
    /// binder keeps its own value, never `v` in its place.
    fn only(&self, v: &Value) -> Option<Poss> {
        let keep = self.contains(v);
        let new = match self {
            Poss::Interval { .. } => match (keep, whole(v)) {
                (true, Some(n)) => Poss::Interval {
                    lo: n.clone(),
                    hi: n,
                    holes: BTreeSet::new(),
                },
                _ => Poss::Interval {
                    lo: Int::one(),
                    hi: Int::zero(),
                    holes: BTreeSet::new(),
                },
            },
            // The set holds at most one value equal to `v`: its own.
            Poss::Explicit(s) => Poss::Explicit(s.get(v).into_iter().cloned().collect()),
        };
        if new.size() < self.size() {
            Some(new)
        } else {
            None
        }
    }

    /// The set cut to the values equal to one that `other` holds, if that
    /// removes one. Each value kept is this binder's own.
    fn within(&self, other: &Poss) -> Option<Poss> {
        let new = match (self, other) {
            (
                Poss::Interval { lo, hi, holes },
                Poss::Interval {
                    lo: lo2,
                    hi: hi2,
                    holes: holes2,
                },
            ) => {
                let lo = if lo2 > lo { lo2.clone() } else { lo.clone() };
                let hi = if hi2 < hi { hi2.clone() } else { hi.clone() };
                let mut all = holes.clone();
                all.extend(holes2.iter().cloned());
                Poss::Interval { lo, hi, holes: all }.normal()
            }
            (Poss::Interval { .. }, Poss::Explicit(s)) => {
                // The equal values of a range are its own numbers.
                let kept: BTreeSet<Value> = s
                    .iter()
                    .filter_map(whole)
                    .map(|n| Value::Number(Rat::from_int(n)))
                    .filter(|v| self.contains(v))
                    .collect();
                Poss::Explicit(kept)
            }
            (Poss::Explicit(s), _) => {
                Poss::Explicit(s.iter().filter(|v| other.contains(v)).cloned().collect())
            }
        };
        if new.size() < self.size() {
            Some(new)
        } else {
            None
        }
    }

    /// The least and greatest possible values, for a binder over whole
    /// numbers; `None` when the set is empty or holds a value that is not a
    /// number.
    pub(super) fn min_max(&self) -> Option<(Rat, Rat)> {
        match self {
            Poss::Interval { lo, hi, .. } if lo <= hi => {
                Some((Rat::from_int(lo.clone()), Rat::from_int(hi.clone())))
            }
            Poss::Interval { .. } => None,
            Poss::Explicit(s) => {
                let mut min: Option<&Rat> = None;
                let mut max: Option<&Rat> = None;
                for v in s {
                    let Value::Number(r) = v else {
                        return None;
                    };
                    if min.is_none_or(|m| r < m) {
                        min = Some(r);
                    }
                    if max.is_none_or(|m| r > m) {
                        max = Some(r);
                    }
                }
                Some((min?.clone(), max?.clone()))
            }
        }
    }

    /// The set cut to the values `v` for which `t = a * v` meets every
    /// bound, if that removes one. `a` is not zero.
    fn cut(&self, a: &Int, bounds: &[(Rel, Rat)]) -> Option<Poss> {
        let ar = Rat::from_int(a.clone());
        let new = match self {
            Poss::Interval { lo, hi, holes } => {
                let mut lo = lo.clone();
                let mut hi = hi.clone();
                for (rel, b) in bounds {
                    // v compared with b / a; dividing by a negative a turns
                    // the comparison round.
                    let q = b.checked_div(&ar).ok()?;
                    let positive = a.is_positive();
                    let (is_upper, value) = match (rel, positive) {
                        (Rel::Le, true) => (true, floor(&q)),
                        (Rel::Lt, true) => (true, &ceil(&q) - &Int::one()),
                        (Rel::Ge, true) => (false, ceil(&q)),
                        (Rel::Gt, true) => (false, &floor(&q) + &Int::one()),
                        (Rel::Le, false) => (false, ceil(&q)),
                        (Rel::Lt, false) => (false, &floor(&q) + &Int::one()),
                        (Rel::Ge, false) => (true, floor(&q)),
                        (Rel::Gt, false) => (true, &ceil(&q) - &Int::one()),
                    };
                    if is_upper {
                        if value < hi {
                            hi = value;
                        }
                    } else if value > lo {
                        lo = value;
                    }
                }
                Poss::Interval {
                    lo,
                    hi,
                    holes: holes.clone(),
                }
                .normal()
            }
            Poss::Explicit(s) => Poss::Explicit(
                s.iter()
                    .filter(|v| match v {
                        Value::Number(r) => {
                            let t = &ar * r;
                            bounds.iter().all(|(rel, b)| rel_holds(&t, *rel, b))
                        }
                        // Not a number: kind 2 never applies to such a binder.
                        _ => true,
                    })
                    .cloned()
                    .collect(),
            ),
        };
        if new.size() < self.size() {
            Some(new)
        } else {
            None
        }
    }

    /// The least possible value that is at least `from` (from the start
    /// when `from` is `None`), for a binder over a range, whose values are
    /// tried in rising order.
    pub(super) fn next_at_least(&self, from: Option<&Int>) -> Option<Value> {
        match self {
            Poss::Interval { lo, hi, holes } => {
                let mut n = match from {
                    Some(f) if f > lo => f.clone(),
                    _ => lo.clone(),
                };
                // Bounded by the holes, each of which cost a narrowing step.
                while n <= *hi {
                    if !holes.contains(&n) {
                        return Some(Value::Number(Rat::from_int(n)));
                    }
                    n = &n + &Int::one();
                }
                None
            }
            Poss::Explicit(s) => match from {
                None => s.iter().next().cloned(),
                Some(f) => s
                    .range(Value::Number(Rat::from_int(f.clone()))..)
                    .next()
                    .cloned(),
            },
        }
    }
}

/// The possible values of every binder of a branch: `None` for a binder
/// whose domain depends on an earlier binder and is not computed yet. Shared
/// between branches and copied only where a branch changes a set.
pub(super) type Sets = Vec<Option<Rc<Poss>>>;

/// Replaces the set of binder `i` by `f`'s result when `f` gives one (the
/// set lost a value). Gives whether it did.
fn modify(sets: &mut Sets, i: usize, f: impl FnOnce(&Poss) -> Option<Poss>) -> bool {
    let Some(Some(cur)) = sets.get(i) else {
        return false;
    };
    match f(cur) {
        Some(new) => {
            if let Some(slot) = sets.get_mut(i) {
                *slot = Some(Rc::new(new));
            }
            true
        }
        None => false,
    }
}

fn set_of(sets: &Sets, i: usize) -> Option<&Poss> {
    sets.get(i).and_then(|s| s.as_deref())
}

// ---------------------------------------------------------------------------
// Narrowing parts.

/// Where the value `v` of a kind-3 part comes from.
#[derive(Clone, Debug)]
pub(super) enum Source {
    /// A literal: its value.
    Literal(Value),
    /// A name bound outside the form: its slot.
    Outer(Slot),
}

/// A narrowing part. Binders are named by their position in written order.
#[derive(Clone, Debug)]
pub(super) enum Narrowing {
    /// Kind 1: `distinct(…)` over these binders.
    Distinct(Vec<usize>),
    /// Kind 2: `c + a1 * x1 + … + ak * xk  op  0`.
    Linear {
        /// The comparison.
        op: CompareOp,
        /// `c`.
        constant: Int,
        /// Each binder with a coefficient other than zero, with it, in
        /// written order of the binders.
        terms: Vec<(usize, Int)>,
        /// Every binder the part names, coefficient zero included.
        named: Vec<usize>,
    },
    /// Kind 3: `x = v`.
    EqValue(usize, Source),
    /// Kind 3: `x != v`.
    NeValue(usize, Source),
    /// Kind 3: `x = y`.
    EqVar(usize, usize),
    /// Kind 3: `x != y`.
    NeVar(usize, usize),
    /// Kind 4: a comparison of sums of products.
    Product(Box<product::Product>),
}

impl Narrowing {
    /// The binders the part names.
    pub(super) fn named(&self) -> Vec<usize> {
        match self {
            Narrowing::Distinct(xs) => xs.clone(),
            Narrowing::Linear { named, .. } => named.clone(),
            Narrowing::EqValue(x, _) | Narrowing::NeValue(x, _) => vec![*x],
            Narrowing::EqVar(x, y) | Narrowing::NeVar(x, y) => vec![*x, *y],
            Narrowing::Product(p) => p.named(),
        }
    }

    /// The name bound outside the form that the part reads, if any.
    pub(super) fn outer(&self) -> Option<Slot> {
        match self {
            Narrowing::EqValue(_, Source::Outer(slot))
            | Narrowing::NeValue(_, Source::Outer(slot)) => Some(*slot),
            _ => None,
        }
    }

    /// The bound of `find … lowest`, `poly <= best`, or of `find … highest`,
    /// `poly >= best` (guide section 6.7): kind 2 when every term holds one
    /// binder to the first power, otherwise kind 4.
    pub(super) fn bound(poly: &product::Poly, lowest: bool, best: &Int) -> Narrowing {
        let op = if lowest { CompareOp::Le } else { CompareOp::Ge };
        let poly = poly.minus(best);
        if poly.is_linear() {
            let terms = poly
                .terms
                .iter()
                .filter_map(|t| match t.factors.as_slice() {
                    [(i, 1)] => Some((*i, t.coef.clone())),
                    _ => None,
                })
                .collect();
            return Narrowing::Linear {
                op,
                constant: poly.constant,
                terms,
                named: poly.named,
            };
        }
        Narrowing::Product(Box::new(product::Product { op, poly }))
    }

    /// One application of the part to `sets`, every binder it names having
    /// a set. Gives whether a value was removed.
    pub(super) fn apply(&self, sets: &mut Sets, interp: &mut Interp<'_>) -> Result<bool, Stop> {
        match self {
            Narrowing::Distinct(xs) => {
                // Each argument in written order, looked at as it stands
                // when its turn comes.
                let mut changed = false;
                for &i in xs {
                    let Some(v) = set_of(sets, i).and_then(Poss::single) else {
                        continue;
                    };
                    for &j in xs {
                        if j != i {
                            changed |= modify(sets, j, |p| p.without(&v));
                        }
                    }
                }
                // When singleton elimination stalls, check whether every
                // remaining choice can participate in a full matching.
                if !changed && (4..=32).contains(&xs.len()) {
                    changed = matching::prune(xs, sets, interp)?;
                }
                Ok(changed)
            }
            Narrowing::EqValue(x, src) => {
                let v = source_value(src, interp)?;
                Ok(modify(sets, *x, |p| p.only(&v)))
            }
            Narrowing::NeValue(x, src) => {
                let v = source_value(src, interp)?;
                Ok(modify(sets, *x, |p| p.without(&v)))
            }
            Narrowing::EqVar(x, y) => {
                let mut changed = false;
                if let Some(other) = set_of(sets, *y).cloned() {
                    changed |= modify(sets, *x, |p| p.within(&other));
                }
                if let Some(other) = set_of(sets, *x).cloned() {
                    changed |= modify(sets, *y, |p| p.within(&other));
                }
                Ok(changed)
            }
            Narrowing::NeVar(x, y) => {
                let mut changed = false;
                if let Some(v) = set_of(sets, *y).and_then(Poss::single) {
                    changed |= modify(sets, *x, |p| p.without(&v));
                }
                if let Some(v) = set_of(sets, *x).and_then(Poss::single) {
                    changed |= modify(sets, *y, |p| p.without(&v));
                }
                Ok(changed)
            }
            Narrowing::Linear {
                op,
                constant,
                terms,
                ..
            } => Ok(apply_linear(sets, *op, constant, terms)),
            Narrowing::Product(p) => p.apply(sets, interp),
        }
    }
}

fn source_value(src: &Source, interp: &Interp<'_>) -> Result<Value, Stop> {
    match src {
        Source::Literal(v) => Ok(v.clone()),
        Source::Outer(slot) => interp
            .slot(*slot)
            .cloned()
            .ok_or_else(|| internal("a name read before it is bound")),
    }
}

/// Kind 2 (guide section 6.7, "What kind 2 removes"): `lo` and `hi` once,
/// then every binder cut in written order.
fn apply_linear(sets: &mut Sets, op: CompareOp, c: &Int, terms: &[(usize, Int)]) -> bool {
    let mut least = Vec::with_capacity(terms.len());
    let mut greatest = Vec::with_capacity(terms.len());
    let mut lo = Rat::from_int(c.clone());
    let mut hi = lo.clone();
    for (i, a) in terms {
        let Some((min, max)) = set_of(sets, *i).and_then(Poss::min_max) else {
            // An empty set: the walk stops before this; nothing to cut.
            return false;
        };
        let ar = Rat::from_int(a.clone());
        let (l, g) = if a.is_positive() {
            (&ar * &min, &ar * &max)
        } else {
            (&ar * &max, &ar * &min)
        };
        lo = &lo + &l;
        hi = &hi + &g;
        least.push(l);
        greatest.push(g);
    }
    let mut changed = false;
    for (k, (i, a)) in terms.iter().enumerate() {
        let (Some(l), Some(g)) = (least.get(k), greatest.get(k)) else {
            continue;
        };
        // The least and greatest the rest can take.
        let lo_rest = &lo - l;
        let hi_rest = &hi - g;
        let bounds: Vec<(Rel, Rat)> = match op {
            CompareOp::Eq => vec![(Rel::Ge, hi_rest.neg()), (Rel::Le, lo_rest.neg())],
            CompareOp::Lt => vec![(Rel::Lt, lo_rest.neg())],
            CompareOp::Le => vec![(Rel::Le, lo_rest.neg())],
            CompareOp::Gt => vec![(Rel::Gt, hi_rest.neg())],
            CompareOp::Ge => vec![(Rel::Ge, hi_rest.neg())],
            CompareOp::Ne => return changed,
        };
        changed |= modify(sets, *i, |p| p.cut(a, &bounds));
    }
    changed
}

// ---------------------------------------------------------------------------
// Classification.

/// What the classification needs to know of a binder.
#[derive(Clone, Debug)]
pub(super) struct BinderInfo {
    /// Its slot.
    pub(super) slot: Slot,
    /// Whether it ranges over whole numbers: a range, or a list or set of
    /// `Nat` or `Int` (its item type is `Nat` or `Int`).
    pub(super) whole: bool,
    /// Whether its items may be formulas.
    pub(super) formula: bool,
}

/// Whether a value of this type may be, or hold, a formula, so that `=` on
/// it may be unknown (guide section 6.7, "Classifying parts": a part narrows
/// only when nothing in it is a formula). `Any` and the result of `solve`
/// are counted as formulas, to be safe; a container counts when its items
/// may.
pub(super) fn may_be_formula(ty: &Type) -> bool {
    match ty {
        Type::Formula | Type::Any | Type::Solutions => true,
        Type::List(t) | Type::Set(t) => may_be_formula(t),
        Type::Map(k, v) => may_be_formula(k) || may_be_formula(v),
        Type::Record(fields) => fields.iter().any(|(_, t)| may_be_formula(t)),
        _ => false,
    }
}

/// Whether a value of this type may hold, besides a formula, a constant with
/// no canonical form that the checker types as a number or a quantity: a
/// mixed radical such as `sqrt(2) + sqrt(3)`, or `pi * 2 m`.
pub(super) fn may_hold_constant(ty: &Type) -> bool {
    match ty {
        Type::Number | Type::Quantity(_) => true,
        Type::List(t) | Type::Set(t) => may_hold_constant(t),
        Type::Map(k, v) => may_hold_constant(k) || may_hold_constant(v),
        Type::Record(fields) => fields.iter().any(|(_, t)| may_hold_constant(t)),
        _ => may_be_formula(ty),
    }
}

/// The binders of a form, by slot.
pub(super) struct Binders {
    infos: Vec<BinderInfo>,
    by_slot: BTreeMap<Slot, usize>,
    /// The names bound outside the form whose values hold a constant with
    /// no canonical form: `x = v` with such a `v` is tested.
    constant_outer: BTreeSet<Slot>,
}

impl Binders {
    pub(super) fn new(infos: Vec<BinderInfo>) -> Binders {
        let by_slot = infos.iter().enumerate().map(|(i, b)| (b.slot, i)).collect();
        Binders {
            infos,
            by_slot,
            constant_outer: BTreeSet::new(),
        }
    }

    /// Marks binder `i` as one whose items may be formulas.
    pub(super) fn mark_formula(&mut self, i: usize) {
        if let Some(b) = self.infos.get_mut(i) {
            b.formula = true;
        }
    }

    /// Notes that the name `slot`, bound outside the form, holds a constant.
    pub(super) fn mark_outer(&mut self, slot: Slot) {
        self.constant_outer.insert(slot);
    }

    /// Whether `slot` names a binder of the form.
    pub(super) fn is_binder(&self, slot: Slot) -> bool {
        self.by_slot.contains_key(&slot)
    }

    /// The position of the binder that `e` names, if `e` is a binder.
    fn binder(&self, e: &CheckedExpr) -> Option<usize> {
        match &e.kind {
            CheckedKind::Local(s) => self.by_slot.get(s).copied(),
            _ => None,
        }
    }

    fn info(&self, i: usize) -> Option<&BinderInfo> {
        self.infos.get(i)
    }

    /// The positions of the binders `e` reads, at any depth.
    pub(super) fn read_by(&self, e: &CheckedExpr) -> BTreeSet<usize> {
        let mut slots = BTreeSet::new();
        e.slots_read(&mut slots);
        slots
            .iter()
            .filter_map(|s| self.by_slot.get(s).copied())
            .collect()
    }
}

/// The narrowing parts that the part `e` (a top-level `and` operand of a
/// `find`, `count` or `some`) makes, in written order, or `None` when it
/// does not narrow and is tested.
///
/// A chain of several links becomes one narrowing part per link when every
/// link, taken alone as a single comparison, is a narrowing part of kind 2
/// or 3; otherwise the whole chain is one tested part. (Guide section 6.7
/// says "a chain such as `0 <= y - x <= 3` is split into its links, and each
/// link is a part" under kind 2; a chain with a link that does not narrow is
/// left whole, as written. See the report on this reading.)
pub(super) fn classify(e: &CheckedExpr, binders: &Binders) -> Option<Vec<Narrowing>> {
    match &e.kind {
        CheckedKind::Call(call) => distinct(call, binders).map(|n| vec![n]),
        CheckedKind::Chain { first, links } => {
            let mut out = Vec::with_capacity(links.len());
            let mut lhs: &CheckedExpr = first;
            for link in links {
                out.push(comparison(lhs, link.op, &link.rhs, binders)?);
                lhs = &link.rhs;
            }
            Some(out)
        }
        _ => None,
    }
}

/// Kind 1.
fn distinct(call: &crate::check::Call, binders: &Binders) -> Option<Narrowing> {
    let Callee::Library { overload, .. } = call.callee else {
        return None;
    };
    let f = call.callee.function()?;
    // The first row of `distinct` is `distinct(a, b, …)`; the second takes
    // one list.
    if f.name != "distinct" || overload != 0 || call.args.is_empty() {
        return None;
    }
    let mut xs = Vec::with_capacity(call.args.len());
    for a in &call.args {
        let i = binders.binder(&a.expr)?;
        if xs.contains(&i) || binders.info(i)?.formula {
            // A binder named twice: tested.
            return None;
        }
        xs.push(i);
    }
    Some(Narrowing::Distinct(xs))
}

/// One comparison `lhs op rhs`: kind 3 first, then kind 2, then kind 4.
fn comparison(
    lhs: &CheckedExpr,
    op: CompareOp,
    rhs: &CheckedExpr,
    binders: &Binders,
) -> Option<Narrowing> {
    kind3(lhs, op, rhs, binders)
        .or_else(|| kind2(lhs, op, rhs, binders))
        .or_else(|| product::kind4(lhs, op, rhs, binders).map(|p| Narrowing::Product(Box::new(p))))
}

/// The value of a literal: a number (with at most a leading minus), a text,
/// a truth value, a quantity literal, or a named value.
fn literal_value(e: &CheckedExpr) -> Option<Value> {
    if let Some(v) = e.literal() {
        return Some(v);
    }
    match &e.kind {
        CheckedKind::Bool(b) => Some(Value::Bool(*b)),
        CheckedKind::Quantity { value, .. } => Some(value.clone()),
        CheckedKind::NamedValue { ty, pos } => Some(Value::Named(*ty, *pos)),
        _ => None,
    }
}

/// Kind 3: `x = v`, `x != v`, `x = y`, `x != y`, the binder `x` written
/// first, as the guide writes them.
fn kind3(
    lhs: &CheckedExpr,
    op: CompareOp,
    rhs: &CheckedExpr,
    binders: &Binders,
) -> Option<Narrowing> {
    if !matches!(op, CompareOp::Eq | CompareOp::Ne) {
        return None;
    }
    let x = binders.binder(lhs)?;
    if binders.info(x)?.formula {
        return None;
    }
    if let Some(y) = binders.binder(rhs) {
        if y == x || binders.info(y)?.formula {
            // `x != x`: one binder named twice, tested.
            return None;
        }
        return Some(if op == CompareOp::Eq {
            Narrowing::EqVar(x, y)
        } else {
            Narrowing::NeVar(x, y)
        });
    }
    let src = match (&rhs.kind, literal_value(rhs)) {
        (_, Some(v)) => Source::Literal(v),
        // A name that is not a binder of this form is bound outside it.
        (CheckedKind::Local(s), None) => Source::Outer(*s),
        _ => return None,
    };
    if may_be_formula(&rhs.ty) {
        return None;
    }
    if let Source::Outer(s) = &src
        && binders.constant_outer.contains(s)
    {
        return None;
    }
    Some(if op == CompareOp::Eq {
        Narrowing::EqValue(x, src)
    } else {
        Narrowing::NeValue(x, src)
    })
}

/// A sum of terms with its binders' coefficients, before like terms are
/// combined.
#[derive(Default)]
struct Linear {
    constant: Int,
    terms: Vec<(usize, Int)>,
}

/// Kind 2.
fn kind2(
    lhs: &CheckedExpr,
    op: CompareOp,
    rhs: &CheckedExpr,
    binders: &Binders,
) -> Option<Narrowing> {
    if op == CompareOp::Ne {
        return None;
    }
    let mut lin = Linear::default();
    sum(lhs, &Int::one(), binders, &mut lin)?;
    sum(rhs, &Int::one().neg(), binders, &mut lin)?;
    let mut named: Vec<usize> = lin.terms.iter().map(|(i, _)| *i).collect();
    named.sort_unstable();
    named.dedup();
    for &i in &named {
        if !binders.info(i)?.whole {
            return None;
        }
    }
    let mut combined: BTreeMap<usize, Int> = BTreeMap::new();
    for (i, a) in lin.terms {
        let e = combined.entry(i).or_insert_with(Int::zero);
        *e = &*e + &a;
    }
    let terms: Vec<(usize, Int)> = combined.into_iter().filter(|(_, a)| !a.is_zero()).collect();
    if terms.is_empty() {
        return None;
    }
    Some(Narrowing::Linear {
        op,
        constant: lin.constant,
        terms,
        named,
    })
}

/// Adds `sign * e` to `out` when `e` is a sum or difference of terms.
fn sum(e: &CheckedExpr, sign: &Int, binders: &Binders, out: &mut Linear) -> Option<()> {
    match &e.kind {
        CheckedKind::Binary {
            op: BinaryOp::Add,
            lhs,
            rhs,
            ..
        } => {
            sum(lhs, sign, binders, out)?;
            sum(rhs, sign, binders, out)
        }
        CheckedKind::Binary {
            op: BinaryOp::Sub,
            lhs,
            rhs,
            ..
        } => {
            sum(lhs, sign, binders, out)?;
            sum(rhs, &sign.neg(), binders, out)
        }
        _ => term(e, sign, binders, out, true),
    }
}

/// A whole-number literal, as an `Int`, without a minus.
fn whole_number(e: &CheckedExpr) -> Option<Int> {
    match &e.kind {
        CheckedKind::Number { value, .. } => value.to_int(),
        _ => None,
    }
}

/// Adds `sign * e` to `out` when `e` is a term: a whole-number literal, a
/// binder, or a whole-number literal times a binder, with at most one
/// leading minus (`minus_allowed`).
fn term(
    e: &CheckedExpr,
    sign: &Int,
    binders: &Binders,
    out: &mut Linear,
    minus_allowed: bool,
) -> Option<()> {
    match &e.kind {
        CheckedKind::Unary {
            op: UnaryOp::Neg,
            arg,
            ..
        } if minus_allowed => term(arg, &sign.neg(), binders, out, false),
        CheckedKind::Number { .. } => {
            let n = whole_number(e)?;
            out.constant = &out.constant + &(sign * &n);
            Some(())
        }
        CheckedKind::Local(_) => {
            let i = binders.binder(e)?;
            out.terms.push((i, sign.clone()));
            Some(())
        }
        CheckedKind::Binary {
            op: BinaryOp::Mul,
            lhs,
            rhs,
            ..
        } => {
            // The literal may carry the term's one minus: `-3 * x`.
            let (n, s) = match &lhs.kind {
                CheckedKind::Unary {
                    op: UnaryOp::Neg,
                    arg,
                    ..
                } if minus_allowed => (whole_number(arg)?, sign.neg()),
                _ => (whole_number(lhs)?, sign.clone()),
            };
            let i = binders.binder(rhs)?;
            out.terms.push((i, &s * &n));
            Some(())
        }
        _ => None,
    }
}

// A difference constraint x <= y + k is an edge from y to x of
// weight k. A negative cycle contradicts the sum of its inequalities.
// Bellman-Ford with every vertex initially reachable from a zero source.
// Use only active parts, so a future dependent domain stays unevaluated.
pub(super) fn inconsistent_cycle(
    parts: &[Narrowing],
    sets: &Sets,
    interp: &mut Interp<'_>,
) -> Result<bool, Stop> {
    let mut edges = Vec::new();
    for part in parts {
        interp.charge(1)?;
        match part {
            Narrowing::Linear {
                op,
                constant,
                terms,
                named,
            } => {
                let [(x, a), (y, b)] = terms.as_slice() else {
                    continue;
                };
                if named.iter().any(|&i| set_of(sets, i).is_none()) {
                    continue;
                }
                let (x, y) = match (a.to_i64(), b.to_i64()) {
                    (Some(1), Some(-1)) => (*x, *y),
                    (Some(-1), Some(1)) => (*y, *x),
                    _ => continue,
                };
                let Some(c) = constant.to_i64().map(i128::from) else {
                    continue;
                };
                match op {
                    CompareOp::Lt => edges.push((y, x, -c - 1)),
                    CompareOp::Le => edges.push((y, x, -c)),
                    CompareOp::Gt => edges.push((x, y, c - 1)),
                    CompareOp::Ge => edges.push((x, y, c)),
                    CompareOp::Eq => edges.extend([(y, x, -c), (x, y, c)]),
                    CompareOp::Ne => {}
                }
            }
            Narrowing::EqVar(x, y) if set_of(sets, *x).is_some() && set_of(sets, *y).is_some() => {
                edges.extend([(*x, *y, 0), (*y, *x, 0)]);
            }
            _ => {}
        }
    }
    if edges.is_empty() {
        return Ok(false);
    }
    let mut distance = vec![0i128; sets.len()];
    for _ in 0..sets.len() {
        interp.charge(edges.len() as u64)?;
        let mut changed = false;
        for &(u, v, k) in &edges {
            let Some(candidate) = distance[u].checked_add(k) else {
                return Ok(false);
            };
            if candidate < distance[v] {
                distance[v] = candidate;
                changed = true;
            }
        }
        if !changed {
            return Ok(false);
        }
    }
    Ok(true)
}

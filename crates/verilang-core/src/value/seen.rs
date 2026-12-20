//! Values already walked, remembered by the allocation that holds them (implementation guide
//! sections 6.3 to 6.5): a key built, a run-time check passed.
//!
//! Values never change once built and are shared by reference counting, so what a walk found
//! about one allocation stays true while that allocation lives. A [`Seen`] keeps, for each value
//! it remembers, a weak handle on its allocation: the handle keeps nothing inside the value
//! alive, but keeps the block reserved, so no other value can be placed at that address while
//! the entry lasts. A hit is therefore always the same allocation, never an equal value nor a
//! new value at a freed address. An entry whose value has died can never hit again; dead entries
//! are dropped at the next insertion and at the end of every round (`eval/rounds.rs`), so the
//! table keeps no block past the round that freed its value.
//!
//! The table is bounded: at most its capacity of entries, the oldest dropped first. Which entry
//! is dropped depends only on the order of insertions, never on an address, so a program uses
//! the same steps on every run.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::{Rc, Weak};

use crate::fixed_hash::FixedHashMap;
use crate::formula::ExactReal;
use crate::library::{Moment, Quantity, Scaled};
use crate::num::{Int, Rat};

use super::{Estimated, FormulaValue, Record, Solutions, Value};

/// Where a value is held: its kind and up to two addresses. Only compared, never ordered,
/// hashed into an order that is read, or printed.
type Place = (u8, usize, usize);

/// A weak handle on one allocation.
#[derive(Debug)]
enum Handle {
    Items(Weak<[Value]>),
    Set(Weak<BTreeSet<Value>>),
    Map(Weak<BTreeMap<Value, Value>>),
    Record(Weak<Record>),
    Text(Weak<str>),
    Limbs(Weak<[u64]>),
    Quantity(Weak<Quantity>),
    Scaled(Weak<Scaled>),
    Exact(Weak<ExactReal>),
    Moment(Weak<Moment>),
    Formula(Weak<FormulaValue>),
    Solutions(Weak<Solutions>),
    Estimated(Weak<Estimated>),
}

impl Handle {
    /// Whether the value it was taken from is still alive.
    fn alive(&self) -> bool {
        match self {
            Handle::Items(w) => w.strong_count() > 0,
            Handle::Set(w) => w.strong_count() > 0,
            Handle::Map(w) => w.strong_count() > 0,
            Handle::Record(w) => w.strong_count() > 0,
            Handle::Text(w) => w.strong_count() > 0,
            Handle::Limbs(w) => w.strong_count() > 0,
            Handle::Quantity(w) => w.strong_count() > 0,
            Handle::Scaled(w) => w.strong_count() > 0,
            Handle::Exact(w) => w.strong_count() > 0,
            Handle::Moment(w) => w.strong_count() > 0,
            Handle::Formula(w) => w.strong_count() > 0,
            Handle::Solutions(w) => w.strong_count() > 0,
            Handle::Estimated(w) => w.strong_count() > 0,
        }
    }
}

/// The handles of one value: one, or two for a fraction whose parts are both large.
type Handles = [Option<Handle>; 2];

/// The address of an allocation, as a number: only compared.
fn addr<T: ?Sized>(rc: &Rc<T>) -> usize {
    Rc::as_ptr(rc).cast::<u8>() as usize
}

/// Where a large whole number's limbs are held.
fn limbs_of(n: &Int) -> Option<(bool, &Rc<[u64]>)> {
    n.shared_limbs()
}

/// The place and handles of a number held in shared limbs: a whole number, or a fraction
/// whose numerator and denominator are both large. A number whose other part is held inline
/// is not remembered, since its value is not told by the limbs alone. `base` tells numbers
/// from times.
fn rat_place(base: u8, n: &Rat) -> Option<(Place, Handles)> {
    let (neg, num) = limbs_of(n.numer())?;
    let sign = u8::from(neg);
    if n.denom().is_one() {
        let at = (base + sign, addr(num), 0);
        return Some((at, [Some(Handle::Limbs(Rc::downgrade(num))), None]));
    }
    let (_, den) = limbs_of(n.denom())?;
    let at = (base + 2 + sign, addr(num), addr(den));
    let handles = [
        Some(Handle::Limbs(Rc::downgrade(num))),
        Some(Handle::Limbs(Rc::downgrade(den))),
    ];
    Some((at, handles))
}

/// The place and handles of a value held in a shared allocation, or `None` for one held
/// inline (a small number, a truth value, a date, a range, a named value).
fn identify(v: &Value) -> Option<(Place, Handles)> {
    let one = |at: (u8, usize), h: Handle| Some(((at.0, at.1, 0), [Some(h), None]));
    match v {
        Value::List(x) => one((0, addr(x)), Handle::Items(Rc::downgrade(x))),
        Value::Set(x) => one((1, addr(x)), Handle::Set(Rc::downgrade(x))),
        Value::Map(x) => one((2, addr(x)), Handle::Map(Rc::downgrade(x))),
        Value::Record(x) => one((3, addr(x)), Handle::Record(Rc::downgrade(x))),
        Value::Text(x) => one((4, addr(x)), Handle::Text(Rc::downgrade(x))),
        Value::Quantity(x) => one((5, addr(x)), Handle::Quantity(Rc::downgrade(x))),
        Value::Exact(x) => one((6, addr(x)), Handle::Exact(Rc::downgrade(x))),
        Value::Moment(x) => one((7, addr(x)), Handle::Moment(Rc::downgrade(x))),
        Value::Formula(x) => one((8, addr(x)), Handle::Formula(Rc::downgrade(x))),
        Value::Solutions(x) => one((9, addr(x)), Handle::Solutions(Rc::downgrade(x))),
        Value::Estimated(x) => one((10, addr(x)), Handle::Estimated(Rc::downgrade(x))),
        Value::Scaled(x) => one((11, addr(x)), Handle::Scaled(Rc::downgrade(x))),
        Value::Number(n) => rat_place(16, n),
        Value::Time(t) => rat_place(20, t),
        // Held inline: a truth value, a date, an offset, a range, a named value.
        _ => None,
    }
}

/// Whether every allocation of an entry is still alive.
fn alive(handles: &Handles) -> bool {
    handles.iter().flatten().all(Handle::alive)
}

/// What is known of values by the allocation that holds them: a bounded table of weak
/// entries (see the module documentation).
#[derive(Debug)]
pub struct Seen<F> {
    entries: FixedHashMap<Place, (Handles, F)>,
    /// The places in the order they were inserted: the oldest is dropped first.
    order: VecDeque<Place>,
    /// The most entries held; 0 remembers nothing.
    cap: usize,
}

impl<F> Seen<F> {
    /// An empty table of at most `cap` entries; 0 remembers nothing (the test-only switch).
    pub fn new(cap: usize) -> Seen<F> {
        Seen {
            entries: FixedHashMap::default(),
            order: VecDeque::new(),
            cap,
        }
    }

    /// How many entries the table holds, dead ones not yet dropped included.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the table holds no entry.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// What is known of the allocation that holds `v`, while it lives.
    pub fn get(&self, v: &Value) -> Option<&F> {
        let (at, _) = identify(v)?;
        let (handles, f) = self.entries.get(&at)?;
        alive(handles).then_some(f)
    }

    /// [`Seen::get`], to change.
    pub fn get_mut(&mut self, v: &Value) -> Option<&mut F> {
        let (at, _) = identify(v)?;
        let (handles, f) = self.entries.get_mut(&at)?;
        if alive(handles) { Some(f) } else { None }
    }

    /// Remembers `f` of the allocation that holds `v`, replacing what was known of it. Dead
    /// entries are dropped first, then the oldest while the table is full. Nothing happens for
    /// a value held inline, or when the capacity is 0.
    pub fn insert(&mut self, v: &Value, f: F) {
        if self.cap == 0 {
            return;
        }
        let Some((at, handles)) = identify(v) else {
            return;
        };
        self.sweep();
        if self.entries.insert(at, (handles, f)).is_some() {
            return;
        }
        self.order.push_back(at);
        while self.order.len() > self.cap {
            if let Some(old) = self.order.pop_front() {
                self.entries.remove(&old);
            }
        }
    }

    /// Drops the entries whose value has died, so that their blocks are given back.
    pub fn sweep(&mut self) {
        let entries = &mut self.entries;
        self.order.retain(|at| {
            let live = entries.get(at).is_some_and(|(h, _)| alive(h));
            if !live {
                entries.remove(at);
            }
            live
        });
    }
}

#[cfg(test)]
#[path = "seen_tests.rs"]
mod tests;

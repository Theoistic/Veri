//! Keys: the table of remembered results and the seen-set of `search` (implementation guide
//! sections 6.3 to 6.5).
//!
//! A key tells apart exactly what the full printed form ([`Value::full_text`]) tells apart, and
//! no more, without printing: a range and a list with the same items are two keys; two
//! quantities are two keys when their shown numbers or their unit spellings differ, so `1 km`
//! and `1000 m` are two, and a quantity with a constant (`pi * 9 m^2`) is keyed by its printed
//! form; `0.5` and `1/2` are one number and one key; sets and maps by their
//! items in printing order; records by their field names and values; named values by type and
//! position; text by content; dates, times, moments and offsets by their parts; exact roots,
//! formulas and the results of `solve` by their printed text.
//!
//! Each distinct node is given a small number once (hash-consing), so a key is a number per
//! value however large the value. A list, set, map or record of at least [`SHARE_AT`] items and
//! a text of at least [`SHARE_TEXT`] bytes are also remembered by where they are held: the same
//! shared value met again costs one unit, not a walk. The table keeps a clone of each such
//! value, so the place stays the value's for as long as the table lives; values never change
//! in place once shared, so the number given stays right. A leaf whose key costs at least
//! `RECENT_UNITS` units beyond its visit (a large number, a long printed form) is remembered
//! too, but by a weak entry of [`super::seen::Seen`], which keeps nothing alive: met again
//! while its allocation lives, it costs one unit.
//!
//! The work of a key is counted in units: one per value visited, plus one per limb of a number
//! beyond the first of its numerator and of its denominator, plus one per 16 bytes of a text or
//! of a printed form. The caller charges `units / 16` steps ([`Keyed::steps`]), and gives the
//! units it can still pay for, so that the walk stops there.

use std::rc::Rc;

use crate::budget::walk::NODES_PER_STEP;
use crate::fixed_hash::FixedHashMap;
use crate::num::{Int, Rat};
use crate::syntax::ast::Ident;
use crate::types::{TypeId, Types};

use super::seen::Seen;
use super::{Value, exact_text, memory_cost};

/// A list, set, map or record with at least this many items is remembered by where it is held.
pub const SHARE_AT: usize = 16;

/// A text of at least this many bytes is remembered by where it is held.
pub const SHARE_TEXT: usize = 256;

/// Bytes of text or of a printed form per unit of work.
const BYTES_PER_UNIT: usize = 16;

/// A leaf whose key costs at least this many units beyond its visit is remembered by the
/// allocation that holds it, while that lives: met again, it costs the visit alone.
const RECENT_UNITS: u64 = NODES_PER_STEP;

/// The most leaves remembered by allocation in one table.
const RECENT_CAP: usize = 64;

/// One node of a key: a value with its parts replaced by their numbers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Node {
    Bool(bool),
    Number(Rat),
    /// Exact roots, formulas, the results of `solve` and of `estimate`: their printed text.
    Printed(Rc<str>),
    Text(Rc<str>),
    /// The number as shown and the spelling of the unit.
    Quantity(Rat, Box<str>),
    Date(i32, u8, u8),
    Time(Rat),
    Moment((i32, u8, u8), Rat, i16),
    Offset(i16),
    Range(Int, Int),
    Named(TypeId, u32),
    List(Box<[u64]>),
    Set(Box<[u64]>),
    /// Keys and values in turn, in printing order.
    Map(Box<[u64]>),
    Record(Box<[(Ident, u64)]>),
    /// The test-only key: the full printed form.
    Full(Box<str>),
}

/// A number and whether a formula lies anywhere inside the value.
#[derive(Clone, Copy, Debug)]
struct Given {
    id: u64,
    formula: bool,
}

/// What building one key found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keyed {
    /// The key: equal for two values exactly when their full printed forms are equal.
    pub id: u64,
    /// Whether a formula lies anywhere inside the value.
    pub formula: bool,
    /// The units of work spent (see the module documentation).
    pub units: u64,
    /// The memory of the nodes this key added to the table: each is charged as the value it
    /// stands for is ([`memory_cost`], the value itself, not the items inside it).
    pub bytes: u64,
}

impl Keyed {
    /// The steps of the work: one per 16 units, so a small key costs nothing.
    pub fn steps(&self) -> u64 {
        self.units / NODES_PER_STEP
    }
}

/// Where a shared value is held: its kind and address. Only compared, never ordered or
/// printed, so no result depends on an address.
type Place = (u8, usize);

/// The numbers given to nodes, and the shared values met so far.
#[derive(Debug)]
pub struct Keys {
    ids: FixedHashMap<Node, Given>,
    shared: FixedHashMap<Place, (Value, Given)>,
    /// Leaves whose key cost at least [`RECENT_UNITS`] units beyond the visit (large numbers,
    /// long printed forms), by the allocation that holds them, while it lives (`value::seen`).
    recent: Seen<Given>,
    /// Test only: key by the full printed form instead (the work and the memory are counted
    /// as for the structural key, so that runs in both modes charge alike).
    printed: bool,
}

/// Where a list, set, map or record is held, whatever its size.
fn collection_place(v: &Value) -> Option<Place> {
    match v {
        Value::List(x) => Some((0, Rc::as_ptr(x).cast::<Value>() as usize)),
        Value::Set(x) => Some((1, Rc::as_ptr(x) as usize)),
        Value::Map(x) => Some((2, Rc::as_ptr(x) as usize)),
        Value::Record(r) => Some((3, Rc::as_ptr(r) as usize)),
        _ => None,
    }
}

/// The place of a value remembered by where it is held across keys.
fn place(v: &Value) -> Option<Place> {
    match v {
        Value::List(x) if x.len() >= SHARE_AT => collection_place(v),
        Value::Set(x) if x.len() >= SHARE_AT => collection_place(v),
        Value::Map(x) if x.len() >= SHARE_AT => collection_place(v),
        Value::Record(r) if r.fields().len() >= SHARE_AT => collection_place(v),
        Value::Text(t) if t.len() >= SHARE_TEXT => Some((4, t.as_ptr() as usize)),
        _ => None,
    }
}

fn usize_to_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// Units for limbs beyond the first of a whole number.
fn int_units(n: &Int) -> u64 {
    usize_to_u64(n.limbs()).saturating_sub(1)
}

/// Units for limbs beyond the first of a number's numerator and denominator.
fn rat_units(n: &Rat) -> u64 {
    int_units(n.numer()).saturating_add(int_units(n.denom()))
}

/// Units for `bytes` bytes of text.
fn text_units(bytes: usize) -> u64 {
    usize_to_u64(bytes / BYTES_PER_UNIT)
}

/// What is left to do, in order.
enum Work<'a> {
    Enter(&'a Value),
    /// The parts of this value are the numbers from this index on.
    Exit(&'a Value, usize),
}

impl Default for Keys {
    fn default() -> Keys {
        Keys {
            ids: FixedHashMap::default(),
            shared: FixedHashMap::default(),
            recent: Seen::new(RECENT_CAP),
            printed: false,
        }
    }
}

impl Keys {
    /// An empty table.
    pub fn new() -> Keys {
        Keys::default()
    }

    /// An empty table that keys by the full printed form: for tests that compare the two.
    pub fn printed() -> Keys {
        Keys {
            printed: true,
            ..Keys::default()
        }
    }

    /// The same table remembering no leaf by allocation: for tests that compare the two.
    pub fn without_recent(self) -> Keys {
        Keys {
            recent: Seen::new(0),
            ..self
        }
    }

    /// Drops the leaves remembered by allocation whose value has died (`value::seen`).
    pub fn sweep(&mut self) {
        self.recent.sweep();
    }

    /// How many values the table holds a clone of, by where they are held:
    /// a key that adds one keeps that value alive as long as the table.
    pub fn held(&self) -> usize {
        self.shared.len()
    }

    /// The key of `v`, or `None` once its work passes `max_units`.
    /// Iterative: the parts still to visit are kept on a stack. A list, set,
    /// map or record met again within the one value (`[a, a]`) is not
    /// entered again, so a value that shares its parts costs what it holds,
    /// not the size of its tree.
    pub fn key(&mut self, v: &Value, types: &Types, max_units: u64) -> Option<Keyed> {
        let mut keyed = Keyed::default();
        let mut work = vec![Work::Enter(v)];
        let mut done: Vec<Given> = Vec::new();
        let mut within: FixedHashMap<Place, Given> = FixedHashMap::default();
        while let Some(w) = work.pop() {
            if keyed.units > max_units {
                return None;
            }
            match w {
                Work::Enter(x) => {
                    keyed.units = keyed.units.saturating_add(1);
                    let at = place(x);
                    if let Some(g) = at.and_then(|p| self.shared.get(&p)).map(|(_, g)| *g) {
                        done.push(g);
                        continue;
                    }
                    if let Some(g) = collection_place(x).and_then(|p| within.get(&p)) {
                        done.push(*g);
                        continue;
                    }
                    match x {
                        Value::List(items) => {
                            work.push(Work::Exit(x, done.len()));
                            work.extend(items.iter().rev().map(Work::Enter));
                        }
                        Value::Set(items) => {
                            work.push(Work::Exit(x, done.len()));
                            work.extend(items.iter().rev().map(Work::Enter));
                        }
                        Value::Map(entries) => {
                            work.push(Work::Exit(x, done.len()));
                            for (k, item) in entries.iter().rev() {
                                work.push(Work::Enter(item));
                                work.push(Work::Enter(k));
                            }
                        }
                        Value::Record(r) => {
                            work.push(Work::Exit(x, done.len()));
                            work.extend(r.fields().iter().rev().map(|(_, f)| Work::Enter(f)));
                        }
                        _ => {
                            if let Some(g) = self.recent.get(x) {
                                // Keyed before while alive: the visit alone.
                                done.push(*g);
                                continue;
                            }
                            let (node, units, formula) = leaf(x, types);
                            keyed.units = keyed.units.saturating_add(units);
                            let g = self.intern(node, formula, x, &mut keyed.bytes);
                            if let Some(p) = at {
                                self.shared.insert(p, (x.clone(), g));
                            } else if units >= RECENT_UNITS {
                                self.recent.insert(x, g);
                            }
                            done.push(g);
                        }
                    }
                }
                Work::Exit(x, start) => {
                    let parts: Vec<Given> = done.drain(start.min(done.len())..).collect();
                    let formula = parts.iter().any(|g| g.formula);
                    let ids = || parts.iter().map(|g| g.id).collect::<Box<[u64]>>();
                    let node = match x {
                        Value::List(_) => Node::List(ids()),
                        Value::Set(_) => Node::Set(ids()),
                        Value::Map(_) => Node::Map(ids()),
                        Value::Record(r) => Node::Record(
                            r.fields()
                                .iter()
                                .zip(&parts)
                                .map(|((name, _), g)| (name.clone(), g.id))
                                .collect(),
                        ),
                        _ => Node::Bool(false),
                    };
                    let g = self.intern(node, formula, x, &mut keyed.bytes);
                    if let Some(p) = place(x) {
                        self.shared.insert(p, (x.clone(), g));
                    }
                    if let Some(p) = collection_place(x) {
                        within.insert(p, g);
                    }
                    done.push(g);
                }
            }
        }
        if keyed.units > max_units {
            return None;
        }
        let top = done.pop().unwrap_or(Given {
            id: 0,
            formula: false,
        });
        keyed.formula = top.formula;
        keyed.id = top.id;
        if self.printed {
            // Printed with the walk meter disarmed, so both modes count alike.
            let full = {
                let _free = crate::budget::walk::arm_nodes(u64::MAX);
                Node::Full(v.full_text(types).into())
            };
            let mut ignored = 0;
            keyed.id = self.intern(full, top.formula, v, &mut ignored).id;
        }
        Some(keyed)
    }

    /// The number of `node`, given now if it is new, its memory added to `bytes`.
    fn intern(&mut self, node: Node, formula: bool, v: &Value, bytes: &mut u64) -> Given {
        if let Some(g) = self.ids.get(&node) {
            return *g;
        }
        let g = Given {
            id: usize_to_u64(self.ids.len()).saturating_add(1),
            formula,
        };
        *bytes = bytes.saturating_add(memory_cost(v));
        self.ids.insert(node, g);
        g
    }
}

/// The node of a value that holds no other, its units beyond the one of the visit, and whether
/// it is a formula.
fn leaf(v: &Value, types: &Types) -> (Node, u64, bool) {
    let printed = |t: Rc<str>| {
        let units = text_units(t.len());
        (Node::Printed(t), units)
    };
    let (node, units) = match v {
        Value::Bool(b) => (Node::Bool(*b), 0),
        Value::Number(n) => (Node::Number(n.clone()), rat_units(n)),
        Value::Exact(x) => printed(exact_text(x).into()),
        Value::Formula(f) => printed(Rc::from(f.text())),
        Value::Solutions(s) => printed(s.printed().into()),
        Value::Estimated(e) => printed(e.printed().into()),
        Value::Text(t) => (Node::Text(t.clone()), text_units(t.len())),
        Value::Quantity(q) => {
            let unit = q.unit().to_string();
            let units = rat_units(q.value()).saturating_add(text_units(unit.len()));
            (Node::Quantity(q.value().clone(), unit.into()), units)
        }
        // A quantity with a constant: its printed form, which tells apart
        // what the shown numbers and the unit spelling do.
        Value::Scaled(q) => printed(q.to_string().into()),
        Value::Date(y, m, d) => (Node::Date(*y, *m, *d), 0),
        Value::Time(t) => (Node::Time(t.clone()), rat_units(t)),
        Value::Moment(m) => (
            Node::Moment(m.date(), m.time().clone(), m.offset()),
            rat_units(m.time()),
        ),
        Value::Offset(o) => (Node::Offset(*o), 0),
        Value::Range(lo, hi) => (
            Node::Range(lo.clone(), hi.clone()),
            int_units(lo).saturating_add(int_units(hi)),
        ),
        Value::Named(t, p) => (Node::Named(*t, *p), 0),
        // Collections are not leaves; never reached.
        Value::List(_) | Value::Set(_) | Value::Map(_) | Value::Record(_) => {
            (Node::Full(v.full_text(types).into()), 0)
        }
    };
    (node, units, matches!(v, Value::Formula(_)))
}

#[cfg(test)]
#[path = "key_tests.rs"]
mod tests;

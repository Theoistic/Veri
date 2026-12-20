//! `Type`: the checker's view of values.
//!
//! Trusted for: which values a program may pass where, and which run-time
//! checks that leaves (implementation guide, section 6.2). A type mistake
//! found here is an error before the program runs; a `Number` passed where a
//! `Nat` or `Int` is expected is checked when the value is passed, by
//! [`conform`].
//!
//! [`Types`] is the registry of named types, the built-in `Weekday` first and
//! then each `type` statement, with its named values in declaration order.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::library::Dimension;
use crate::num::Rat;
use crate::syntax::ast::Ident;
use crate::value::Value;

/// The type of a value, as the checker sees it.
///
/// Matches on `Type` list every variant, so a new one forces a decision
/// wherever types are handled.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    /// Any exact number.
    Number,
    /// The whole numbers from 0; a subset of `Number`.
    Nat,
    /// The whole numbers; a subset of `Number`. A whole-number literal has
    /// this type.
    Int,
    /// Text.
    Text,
    /// `true` or `false`.
    Bool,
    /// A formula: an expression with symbols (algebra). A `Number`
    /// is accepted where a `Formula` is expected, and a `Formula` where a
    /// `Number` is needed, turned into a number when the program runs
    /// (`symbols_left` if a symbol is left).
    Formula,
    /// The result of `solve`.
    Solutions,
    /// A quantity of one kind: `Length`, `Quantity in km/h`, `Money in USD`.
    Quantity(Dimension),
    /// A calendar date.
    Date,
    /// A time of day.
    Time,
    /// A date and time with a fixed offset from UTC.
    Moment,
    /// An offset from UTC.
    Offset,
    /// `List of T`.
    List(Rc<Type>),
    /// `Set of T`.
    Set(Rc<Type>),
    /// `Map of K to V`.
    Map(Rc<Type>, Rc<Type>),
    /// A record: field names with their types, in declaration order.
    Record(Rc<[(Ident, Type)]>),
    /// A type declared with `type`, or a built-in type with named values
    /// such as `Weekday`.
    Named(TypeId),
    /// A range of whole numbers. It has no type name; it is written only as
    /// a value, and is accepted wherever a list of whole numbers is.
    Range,
    /// The item type of an empty list, set or map written in the program,
    /// such as `[]`, which nothing fixes: accepted wherever any type is
    /// expected. Not in the guide's sketch; the checker needs a type for
    /// `sum([])` and `let xs = []`.
    Any,
}

/// The identity of a named type in [`Types`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TypeId(u32);

impl TypeId {
    /// The built-in `Weekday`, registered first.
    pub const WEEKDAY: TypeId = TypeId(0);

    /// The position of the type in its registry.
    pub const fn index(self) -> u32 {
        self.0
    }
}

/// One named type: its name and its named values in declaration order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedType {
    /// The type's name: `Weekday`, `Pet`.
    pub name: Rc<str>,
    /// The named values, in declaration order.
    pub values: Vec<Rc<str>>,
    /// Whether the language provides it.
    pub builtin: bool,
}

/// Why a `type` statement cannot be registered. The checker turns it into
/// `name_taken`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclareError {
    /// The type name is taken by another named type.
    TypeTaken(Rc<str>),
    /// A value name is taken, by another type or earlier in the same list.
    ValueTaken(Rc<str>),
    /// More types or values than a `u32` counts.
    TooMany,
}

/// The seven weekdays, in the order `Weekday` declares them.
pub const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// The registry of named types: the built-in ones first, then each `type`
/// statement in program order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Types {
    types: Vec<NamedType>,
    by_name: BTreeMap<Rc<str>, TypeId>,
    values: BTreeMap<Rc<str>, (TypeId, u32)>,
}

impl Default for Types {
    fn default() -> Types {
        Types::new()
    }
}

impl Types {
    /// A registry holding the built-in types with named values: `Weekday`.
    pub fn new() -> Types {
        let mut types = Types {
            types: Vec::new(),
            by_name: BTreeMap::new(),
            values: BTreeMap::new(),
        };
        let weekdays = WEEKDAYS.iter().map(|d| Rc::from(*d)).collect();
        // Registering into an empty registry cannot collide.
        let _ = types.register(Rc::from("Weekday"), weekdays, true);
        types
    }

    /// Registers a `type` statement's name and named values. The checker
    /// reports a name taken by a built-in or library name before calling
    /// this; here only the names in this registry are compared.
    pub fn declare(&mut self, name: &str, values: &[&str]) -> Result<TypeId, DeclareError> {
        let values = values.iter().map(|v| Rc::from(*v)).collect();
        self.register(Rc::from(name), values, false)
    }

    fn register(
        &mut self,
        name: Rc<str>,
        values: Vec<Rc<str>>,
        builtin: bool,
    ) -> Result<TypeId, DeclareError> {
        if self.by_name.contains_key(&name) {
            return Err(DeclareError::TypeTaken(name));
        }
        let id = TypeId(u32::try_from(self.types.len()).map_err(|_| DeclareError::TooMany)?);
        if u32::try_from(values.len()).is_err() {
            return Err(DeclareError::TooMany);
        }
        let mut seen: std::collections::BTreeSet<&Rc<str>> = std::collections::BTreeSet::new();
        for value in &values {
            if self.values.contains_key(value) || !seen.insert(value) {
                return Err(DeclareError::ValueTaken(value.clone()));
            }
        }
        for (i, value) in values.iter().enumerate() {
            let pos = u32::try_from(i).map_err(|_| DeclareError::TooMany)?;
            self.values.insert(value.clone(), (id, pos));
        }
        self.by_name.insert(name.clone(), id);
        self.types.push(NamedType {
            name,
            values,
            builtin,
        });
        Ok(id)
    }

    /// The named type with this identity.
    pub fn get(&self, id: TypeId) -> Option<&NamedType> {
        self.types.get(usize::try_from(id.0).ok()?)
    }

    /// Every named type, in registration order.
    pub fn all(&self) -> &[NamedType] {
        &self.types
    }

    /// The named type called `name`.
    pub fn by_name(&self, name: &str) -> Option<TypeId> {
        self.by_name.get(name).copied()
    }

    /// The named value called `name`: its type and its position.
    pub fn value_by_name(&self, name: &str) -> Option<(TypeId, u32)> {
        self.values.get(name).copied()
    }

    /// The name of a type, or `?` for an identity this registry did not give.
    pub fn type_name(&self, id: TypeId) -> &str {
        self.get(id).map_or("?", |t| &t.name)
    }

    /// The name of the named value at `pos` of type `id`.
    pub fn value_name(&self, id: TypeId, pos: u32) -> Option<&str> {
        let t = self.get(id)?;
        t.values.get(usize::try_from(pos).ok()?).map(|v| &**v)
    }

    /// How many named values type `id` has.
    pub fn value_count(&self, id: TypeId) -> u32 {
        self.get(id)
            .map_or(0, |t| u32::try_from(t.values.len()).unwrap_or(u32::MAX))
    }
}

impl Type {
    /// A `List of item`.
    pub fn list(item: Type) -> Type {
        Type::List(Rc::new(item))
    }

    /// A `Set of item`.
    pub fn set(item: Type) -> Type {
        Type::Set(Rc::new(item))
    }

    /// A `Map of key to value`.
    pub fn map(key: Type, value: Type) -> Type {
        Type::Map(Rc::new(key), Rc::new(value))
    }

    /// The types directly inside this one: the item type of a list or set,
    /// the key and value types of a map, the field types of a record.
    fn inner(&self) -> Vec<&Type> {
        match self {
            Type::List(t) | Type::Set(t) => vec![&**t],
            Type::Map(k, v) => vec![&**k, &**v],
            Type::Record(fields) => fields.iter().map(|(_, t)| t).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether `Any` is part of the type. A value of such a type may nest
    /// deeper than the type says (`value::NESTING_CAP`). Iterative.
    pub fn involves_any(&self) -> bool {
        let mut stack = vec![self];
        while let Some(t) = stack.pop() {
            if matches!(t, Type::Any) {
                return true;
            }
            stack.extend(t.inner());
        }
        false
    }

    /// How many levels a value of this type nests at most, `Any` counting
    /// none, as `value::NESTING_CAP` counts levels: a list, set, map or
    /// record is one more than its deepest part, a range one. The walk is
    /// iterative and stops past `limit`, giving `limit + 1`.
    pub fn nesting(&self, limit: u32) -> u32 {
        let mut deepest = 0u32;
        let mut stack = vec![(self, 0u32)];
        while let Some((t, above)) = stack.pop() {
            let level = match t {
                Type::List(_) | Type::Set(_) | Type::Map(..) | Type::Record(_) | Type::Range => {
                    above.saturating_add(1)
                }
                _ => above,
            };
            deepest = deepest.max(level);
            if deepest > limit {
                return limit.saturating_add(1);
            }
            stack.extend(t.inner().into_iter().map(|i| (i, level)));
        }
        deepest
    }

    /// Whether it is `Number`, `Int` or `Nat`.
    pub fn is_numeric(&self) -> bool {
        matches!(self, Type::Number | Type::Int | Type::Nat)
    }

    /// The type as messages write it (grammar.md section 4.5): `List of
    /// Int`, `Map of Text to Number`, `(a: Number, b: Number)`, a quantity by
    /// its kind name. A range, which has no type name, is written `Range`;
    /// the type of an empty literal's items is written `Any`.
    pub fn written(&self, types: &Types) -> String {
        let mut out = String::new();
        self.write_into(types, &mut out);
        out
    }

    fn write_into(&self, types: &Types, out: &mut String) {
        match self {
            Type::Number => out.push_str("Number"),
            Type::Nat => out.push_str("Nat"),
            Type::Int => out.push_str("Int"),
            Type::Text => out.push_str("Text"),
            Type::Bool => out.push_str("Bool"),
            Type::Formula => out.push_str("Formula"),
            Type::Solutions => out.push_str("Solutions"),
            Type::Quantity(d) => out.push_str(&d.kind_name()),
            Type::Date => out.push_str("Date"),
            Type::Time => out.push_str("Time"),
            Type::Moment => out.push_str("Moment"),
            Type::Offset => out.push_str("Offset"),
            Type::List(t) => {
                out.push_str("List of ");
                t.write_into(types, out);
            }
            Type::Set(t) => {
                out.push_str("Set of ");
                t.write_into(types, out);
            }
            Type::Map(k, v) => {
                out.push_str("Map of ");
                k.write_into(types, out);
                out.push_str(" to ");
                v.write_into(types, out);
            }
            Type::Record(fields) => {
                out.push('(');
                for (i, (name, t)) in fields.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(name.as_str());
                    out.push_str(": ");
                    t.write_into(types, out);
                }
                out.push(')');
            }
            Type::Named(id) => out.push_str(types.type_name(*id)),
            Type::Range => out.push_str("Range"),
            Type::Any => out.push_str("Any"),
        }
    }
}

/// Whether a value of one type is accepted where another is expected, and
/// what must then be checked at run time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Accept {
    /// Accepted as it is.
    Yes,
    /// Accepted, but some number in it must be whole where an `Int` is
    /// expected: call [`conform`] when the value is passed or returned.
    CheckWhole,
    /// Accepted, but some number in it must be whole and not negative where
    /// a `Nat` is expected (and perhaps others whole where an `Int` is):
    /// call [`conform`] when the value is passed or returned.
    CheckNat,
    /// Accepted, but a formula in it where a number is expected must be
    /// turned into a number when the value is passed or returned
    /// (`symbols_left` when a symbol is left), and then checked as
    /// [`Accept::CheckNat`] is.
    CheckNumber,
    /// Not accepted: the error `wrong_type`.
    No,
}

impl Accept {
    /// Whether the value is accepted, with or without a run-time check.
    pub fn is_accepted(self) -> bool {
        !matches!(self, Accept::No)
    }

    /// Both results together: `No` if either is, otherwise the stronger check.
    fn and(self, other: Accept) -> Accept {
        match (self, other) {
            (Accept::No, _) | (_, Accept::No) => Accept::No,
            (Accept::CheckNumber, _) | (_, Accept::CheckNumber) => Accept::CheckNumber,
            (Accept::CheckNat, _) | (_, Accept::CheckNat) => Accept::CheckNat,
            (Accept::CheckWhole, _) | (_, Accept::CheckWhole) => Accept::CheckWhole,
            (Accept::Yes, Accept::Yes) => Accept::Yes,
        }
    }
}

/// Whether a value of type `found` is accepted where `expected` is
/// (implementation guide, section 6.2).
///
/// - A `Nat` or `Int` is accepted wherever a `Number` is, and a `Nat`
///   wherever an `Int` is.
/// - A `Number` is accepted where an `Int` is expected with a check that it
///   is whole, and where a `Nat` is with a check that it is whole and not
///   negative; so is an `Int` where a `Nat` is.
/// - A range is accepted wherever a list of whole numbers is: a `List of
///   Number` or `List of Int`, and a `List of Nat` with a check.
/// - **Inside containers** (the documents are silent; this is the simplest
///   rule consistent with 6.2): the same rules apply to the item types,
///   field by field and to keys and values alike. So a `List of Int` is
///   accepted where a `List of Number` is expected, and a `List of Number`
///   where a `List of Int` is, with every item checked when the value is
///   passed. A record must have the same field names in the same order.
/// - [`Type::Any`], the items of an empty literal, is accepted everywhere.
pub fn accepts(expected: &Type, found: &Type) -> Accept {
    match (expected, found) {
        (_, Type::Any) | (Type::Any, _) => Accept::Yes,
        (Type::Number, Type::Number | Type::Int | Type::Nat) => Accept::Yes,
        (Type::Int, Type::Int | Type::Nat) => Accept::Yes,
        (Type::Int, Type::Number) => Accept::CheckWhole,
        (Type::Nat, Type::Nat) => Accept::Yes,
        (Type::Nat, Type::Number | Type::Int) => Accept::CheckNat,
        // Implementation guide section 6.2: a `Number` is accepted where a
        // `Formula` is expected, and a `Formula` where a number is needed.
        (Type::Formula, Type::Formula | Type::Number | Type::Int | Type::Nat) => Accept::Yes,
        (Type::Number | Type::Int | Type::Nat, Type::Formula) => Accept::CheckNumber,
        (Type::List(item), Type::Range) => accepts(item, &Type::Int),
        (Type::List(e), Type::List(f)) | (Type::Set(e), Type::Set(f)) => accepts(e, f),
        (Type::Map(ek, ev), Type::Map(fk, fv)) => accepts(ek, fk).and(accepts(ev, fv)),
        (Type::Record(e), Type::Record(f)) => {
            if e.len() != f.len() {
                return Accept::No;
            }
            e.iter()
                .zip(f.iter())
                .fold(Accept::Yes, |acc, ((en, et), (fname, ft))| {
                    if en != fname {
                        Accept::No
                    } else {
                        acc.and(accepts(et, ft))
                    }
                })
        }
        (Type::Quantity(a), Type::Quantity(b)) => {
            if a == b {
                Accept::Yes
            } else {
                Accept::No
            }
        }
        (Type::Named(a), Type::Named(b)) => {
            if a == b {
                Accept::Yes
            } else {
                Accept::No
            }
        }
        (Type::Text, Type::Text)
        | (Type::Bool, Type::Bool)
        | (Type::Date, Type::Date)
        | (Type::Time, Type::Time)
        | (Type::Moment, Type::Moment)
        | (Type::Offset, Type::Offset)
        | (Type::Solutions, Type::Solutions)
        | (Type::Range, Type::Range) => Accept::Yes,
        (
            Type::Number
            | Type::Int
            | Type::Nat
            | Type::Text
            | Type::Bool
            | Type::Formula
            | Type::Solutions
            | Type::Quantity(_)
            | Type::Date
            | Type::Time
            | Type::Moment
            | Type::Offset
            | Type::List(_)
            | Type::Set(_)
            | Type::Map(..)
            | Type::Record(_)
            | Type::Named(_)
            | Type::Range,
            _,
        ) => Accept::No,
    }
}

/// Why a value failed the run-time check of [`conform`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConformError {
    /// A number that is not whole where a `Nat` or `Int` is expected: the
    /// error `not_a_whole_number`.
    NotWhole(Rat),
    /// A negative whole number where a `Nat` is expected: the error
    /// `invalid_argument`.
    Negative(Rat),
    /// An exact root, which is never whole, where a `Nat` or `Int` is
    /// expected: the error `not_a_whole_number`.
    NotWholeValue(Value),
}

/// Counts `n` values visited against the walk meter (`budget::walk`).
fn walk_tick(n: usize) -> bool {
    crate::budget::walk::tick(u64::try_from(n).unwrap_or(u64::MAX))
}

/// The run-time check [`accepts`] asks for: every number of `value` at a
/// place where `expected` has `Int` must be whole, and at a place where it
/// has `Nat` must be whole and then not negative. Wholeness is checked
/// first, so `-1.5` for a `Nat` is [`ConformError::NotWhole`]. The first
/// failing number in printing order is reported.
///
/// The walk follows `expected`, whose depth the parser bounds; a part of the
/// value whose kind does not fit `expected` is left to the checker and passes.
pub fn conform(value: &Value, expected: &Type) -> Result<(), ConformError> {
    conform_with(value, expected, &mut Unremembered)
}

/// What a run knows of values that passed [`conform`] (the cache is `value::seen`, kept by
/// the evaluator).
pub trait Passed {
    /// Whether `value`, a list, set, map or record, passed against `expected` before.
    fn passed(&mut self, value: &Value, expected: &Type) -> bool;
    /// Notes that `value`, a list, set, map or record, passed against `expected`, its whole
    /// walk done.
    fn pass(&mut self, value: &Value, expected: &Type);
}

/// Remembers nothing.
struct Unremembered;

impl Passed for Unremembered {
    fn passed(&mut self, _: &Value, _: &Type) -> bool {
        false
    }
    fn pass(&mut self, _: &Value, _: &Type) {}
}

/// The walk of one collection of `n` values in [`conform_with`]: a collection that passed
/// before counts one value against the walk meter, not its walk; a walk that passes, the meter
/// not spent, is noted. Only passes are remembered, so a failure is found, and reported, as
/// without the memory.
fn conform_items(
    value: &Value,
    expected: &Type,
    memo: &mut dyn Passed,
    n: usize,
    walk: impl FnOnce(&mut dyn Passed) -> Result<(), ConformError>,
) -> Result<(), ConformError> {
    if memo.passed(value, expected) {
        walk_tick(1);
        return Ok(());
    }
    if !walk_tick(n) {
        return Ok(());
    }
    walk(memo)?;
    if !crate::budget::walk::spent() {
        memo.pass(value, expected);
    }
    Ok(())
}

/// [`conform`], with what is known of values that passed before.
pub fn conform_with(
    value: &Value,
    expected: &Type,
    memo: &mut dyn Passed,
) -> Result<(), ConformError> {
    match (expected, value) {
        (Type::Int, Value::Number(n)) => {
            if n.is_whole() {
                Ok(())
            } else {
                Err(ConformError::NotWhole(n.clone()))
            }
        }
        (Type::Nat, Value::Number(n)) => {
            if !n.is_whole() {
                Err(ConformError::NotWhole(n.clone()))
            } else if n.is_negative() {
                Err(ConformError::Negative(n.clone()))
            } else {
                Ok(())
            }
        }
        (Type::Int | Type::Nat, Value::Exact(_)) => Err(ConformError::NotWholeValue(value.clone())),
        (Type::List(item), Value::Range(lo, hi)) => {
            // Every item is whole; only a Nat can fail, at the lowest item.
            if matches!(**item, Type::Nat) && lo <= hi && lo.is_negative() {
                Err(ConformError::Negative(Rat::from_int(lo.clone())))
            } else {
                Ok(())
            }
        }
        // The items of a collection count against the walk meter
        // (`budget::walk`); once it is spent the check passes, and the run
        // ends in `out_of_steps`.
        (Type::List(item), Value::List(items)) => {
            conform_items(value, expected, memo, items.len(), |m| {
                items.iter().try_for_each(|v| conform_with(v, item, m))
            })
        }
        (Type::Set(item), Value::Set(items)) => {
            conform_items(value, expected, memo, items.len(), |m| {
                items.iter().try_for_each(|v| conform_with(v, item, m))
            })
        }
        (Type::Map(k, v), Value::Map(entries)) => {
            let n = entries.len().saturating_mul(2);
            conform_items(value, expected, memo, n, |m| {
                entries.iter().try_for_each(|(key, val)| {
                    conform_with(key, k, m)?;
                    conform_with(val, v, m)
                })
            })
        }
        (Type::Record(fields), Value::Record(record)) => {
            conform_items(value, expected, memo, record.fields().len(), |m| {
                fields
                    .iter()
                    .zip(record.fields().iter())
                    .try_for_each(|((_, t), (_, v))| conform_with(v, t, m))
            })
        }
        (
            Type::Number
            | Type::Int
            | Type::Nat
            | Type::Text
            | Type::Bool
            | Type::Formula
            | Type::Solutions
            | Type::Quantity(_)
            | Type::Date
            | Type::Time
            | Type::Moment
            | Type::Offset
            | Type::List(_)
            | Type::Set(_)
            | Type::Map(..)
            | Type::Record(_)
            | Type::Named(_)
            | Type::Range
            | Type::Any,
            _,
        ) => Ok(()),
    }
}

/// The type both operands of `=`, `!=` or an order comparison are taken at,
/// or `None` when they are not one type (`wrong_type`). `Nat`, `Int` and
/// `Number` are one type there, and so are their lists, sets and maps; a
/// range compares with a list of whole numbers as that list.
pub fn common(a: &Type, b: &Type) -> Option<Type> {
    match (a, b) {
        (Type::Any, t) | (t, Type::Any) => Some(t.clone()),
        // A number compares with a formula as a formula (guide section 6.2).
        (Type::Formula, t) | (t, Type::Formula) if t.is_numeric() || *t == Type::Formula => {
            Some(Type::Formula)
        }
        (x, y) if x.is_numeric() && y.is_numeric() => {
            Some(if x == y { x.clone() } else { Type::Number })
        }
        (Type::Range, Type::Range) => Some(Type::Range),
        (Type::Range, Type::List(item)) | (Type::List(item), Type::Range) => {
            common(item, &Type::Int).map(Type::list)
        }
        (Type::List(x), Type::List(y)) => common(x, y).map(Type::list),
        (Type::Set(x), Type::Set(y)) => common(x, y).map(Type::set),
        (Type::Map(xk, xv), Type::Map(yk, yv)) => Some(Type::map(common(xk, yk)?, common(xv, yv)?)),
        (Type::Record(x), Type::Record(y)) => {
            if x.len() != y.len() {
                return None;
            }
            let mut fields = Vec::with_capacity(x.len());
            for ((xn, xt), (yn, yt)) in x.iter().zip(y.iter()) {
                if xn != yn {
                    return None;
                }
                fields.push((xn.clone(), common(xt, yt)?));
            }
            Some(Type::Record(fields.into()))
        }
        (x, y) => {
            if x == y {
                Some(x.clone())
            } else {
                None
            }
        }
    }
}

/// Whether `<`, `sort`, `min`, `max`, `lowest` and `highest` are defined on
/// the type (implementation guide, section 6.3, "Order"): numbers,
/// quantities of one kind (calendar steps included), text, dates, times,
/// moments, the named values of one type and truth values (`false` first);
/// a list (a range included) or a record whose items or fields are of such
/// types, item by item. Any other type is
/// `not_comparable`. [`Type::Any`] has an order, because an empty list has
/// nothing to compare. A formula has none here: `<` on formulas is allowed
/// by the checker on its own (a formula with symbols left is then
/// `symbols_left` when the program runs), but `sort`, `min`, `max`,
/// `lowest` and `highest` refuse it.
pub fn has_order(t: &Type) -> bool {
    match t {
        Type::Number
        | Type::Nat
        | Type::Int
        | Type::Text
        | Type::Bool
        | Type::Quantity(_)
        | Type::Date
        | Type::Time
        | Type::Moment
        | Type::Named(_)
        | Type::Range
        | Type::Any => true,
        Type::List(item) => has_order(item),
        Type::Record(fields) => fields.iter().all(|(_, t)| has_order(t)),
        Type::Formula | Type::Solutions | Type::Offset | Type::Set(_) | Type::Map(..) => false,
    }
}

/// How many values a type has, when it is finitely many and so a domain of
/// `find`, `count`, `all`, `some`, list building and `repeat … for`: a named
/// type has its named values, and `Bool` two. `None` for every other type;
/// `Nat`, `Int`, `Number` and `Text` there are `infinite_domain`.
pub fn domain_size(t: &Type, types: &Types) -> Option<u32> {
    match t {
        Type::Bool => Some(2),
        Type::Named(id) => Some(types.value_count(*id)),
        Type::Number
        | Type::Nat
        | Type::Int
        | Type::Text
        | Type::Formula
        | Type::Solutions
        | Type::Quantity(_)
        | Type::Date
        | Type::Time
        | Type::Moment
        | Type::Offset
        | Type::List(_)
        | Type::Set(_)
        | Type::Map(..)
        | Type::Record(_)
        | Type::Range
        | Type::Any => None,
    }
}

/// Whether the type is a finite domain ([`domain_size`]).
pub fn is_finite_domain(t: &Type, types: &Types) -> bool {
    domain_size(t, types).is_some()
}

/// The values of a finite domain in the order it is enumerated: a named
/// type in declaration order; `Bool`, which has no declaration, as `false`
/// then `true`, its printing order.
pub fn domain_values(t: &Type, types: &Types) -> Option<Vec<Value>> {
    match t {
        Type::Bool => Some(vec![Value::Bool(false), Value::Bool(true)]),
        Type::Named(id) => Some(
            (0..types.value_count(*id))
                .map(|pos| Value::Named(*id, pos))
                .collect(),
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests;

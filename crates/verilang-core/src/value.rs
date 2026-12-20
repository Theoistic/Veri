//! `Value`: equality and the printing order.
//!
//! Trusted for: how every value is compared, ordered and written. Sets and
//! maps are ordered by the printing order, `=` and `<` agree with it where
//! the language defines them, and output can be pasted back into a program
//! (implementation guide, section 6.3; output.md section 2).
//!
//! - [`Value`] implements `Ord`, `Eq` and `Hash` as the **printing order**,
//!   total over every value. Between different kinds of value the order is
//!   that of [`Value::kind_rank`]: truth values, numbers, formulas, quantities, text,
//!   dates, times, moments, offsets, named values, lists and ranges, sets,
//!   records, maps, solutions. Within a kind it is the language's order where one is
//!   defined; otherwise `false` before `true`, lists and records item by
//!   item, sets and maps as their sorted items, offsets by minutes, and named
//!   values of different types by the order the types were registered.
//! - A range is compared, equated and hashed as the list of its items, since
//!   a range is accepted wherever a list of whole numbers is, without ever
//!   building that list: `1..3` equals `[1, 2, 3]`, and every empty range
//!   equals `[]`.
//! - [`equal`] and [`compare`] are the language's `=` and `<`, defined only
//!   where section 6.3 defines them.
//! - Exact roots ([`Value::Exact`]) are numbers: they share the numbers' place
//!   in the order and compare with them by exact value. Formulas
//!   ([`Value::Formula`]) and the results of `solve` ([`Value::Solutions`])
//!   are ordered, equated and hashed by their printed text (the formula code
//!   gives formulas no order of their own); the language's `=` and `<` on
//!   formulas are the evaluator's, through `formula::compare_eq` and
//!   `compare_order`.
//! - Printing needs the registry of named types for the names of named
//!   values: [`Value::full_text`], [`Value::answer_text`], [`text_of`].
//!   Numbers print by `Rat`'s `Display`; quantities, dates, times, offsets
//!   and moments by the printers of `library` (`Quantity`'s and `Moment`'s
//!   `Display`, `fmt_date`, `fmt_time`, `fmt_offset`).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::budget::{Budget, memory, walk};
use crate::formula::{ExactReal, ExactValue, Formula, FormulaError, Symbol, formula_text_form};
use crate::library::scaled::{self, Sized};
use crate::library::{Moment, Quantity, Scaled, fmt_date, fmt_offset, fmt_time};
use crate::num::{Int, Rat};
use crate::syntax::ast::Ident;
use crate::types::{TypeId, Types};

/// A value. Cheap to clone: everything larger than a small number is shared.
///
/// Matches on `Value` list every variant, so a new one forces a decision
/// wherever values are handled.
#[derive(Clone, Debug)]
pub enum Value {
    /// An exact number.
    Number(Rat),
    /// An exact root `a + b * sqrt(d)` that is not a fraction. Its type is `Number`.
    Exact(Rc<ExactReal>),
    /// A formula, with its printed form.
    Formula(Rc<FormulaValue>),
    /// The result of `solve`.
    Solutions(Rc<Solutions>),
    /// Text: never holds a control character other than a line feed or tab.
    Text(Rc<str>),
    /// `true` or `false`.
    Bool(bool),
    /// An exact magnitude and the unit it is shown in.
    Quantity(Rc<Quantity>),
    /// A quantity whose number is an exact constant: `pi * 9 m^2`. Its type
    /// is that of the quantity.
    Scaled(Rc<Scaled>),
    /// A date: year, month, day.
    Date(i32, u8, u8),
    /// A time of day, in seconds since midnight.
    Time(Rat),
    /// A date, time and offset from UTC.
    Moment(Rc<Moment>),
    /// An offset from UTC, in minutes.
    Offset(i16),
    /// A list; also the results of `find` and `search`.
    List(Rc<[Value]>),
    /// A set.
    Set(Rc<BTreeSet<Value>>),
    /// A record.
    Record(Rc<Record>),
    /// A map.
    Map(Rc<BTreeMap<Value, Value>>),
    /// A range: whole ends, both included; `10..1` is empty.
    Range(Int, Int),
    /// A named value: its type and its position in declaration order.
    Named(TypeId, u32),
    /// The answer of an `estimate`: only ever the value of an `answer`
    /// whose expression is the `estimate` form, never an item of another
    /// value or an operand.
    Estimated(Rc<Estimated>),
}

/// A number fixed to N digits after the point by `estimate`: the true value
/// truncated towards zero, as `scaled / 10^N` (output.md section 2,
/// "Estimates").
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Digits {
    scaled: Int,
    digits: u32,
}

impl Digits {
    /// The value `scaled / 10^digits`, `scaled` being the true value times
    /// `10^digits` truncated towards zero.
    pub fn new(scaled: Int, digits: u32) -> Digits {
        Digits { scaled, digits }
    }

    /// N, the digits after the point.
    pub fn digits(&self) -> u32 {
        self.digits
    }

    /// The truncated value times `10^N`.
    pub fn scaled(&self) -> &Int {
        &self.scaled
    }

    /// `10^-N`, one unit in the last digit.
    fn unit(&self) -> Rat {
        Rat::new(Int::one(), Int::from_i64(10).pow(u64::from(self.digits))).unwrap_or_default()
    }

    /// The truncated value, exact.
    pub fn value(&self) -> Rat {
        Rat::new(
            self.scaled.clone(),
            Int::from_i64(10).pow(u64::from(self.digits)),
        )
        .unwrap_or_default()
    }

    /// The digits as written after `≈ `: a `-` for a negative value, at
    /// least one digit before the point, exactly N after it. A value that
    /// truncates to zero has no sign: `0.000000`.
    pub fn printed(&self) -> String {
        let magnitude = self.scaled.magnitude().to_decimal();
        let n = self.digits as usize;
        let mut digits = String::new();
        if magnitude.len() <= n {
            digits.push_str(&"0".repeat(n - magnitude.len() + 1));
        }
        digits.push_str(&magnitude);
        let split = digits.len().saturating_sub(n);
        let mut out = String::new();
        if self.scaled.is_negative() {
            out.push('-');
        }
        out.push_str(digits.get(..split).unwrap_or("0"));
        if n > 0 {
            out.push('.');
            out.push_str(digits.get(split..).unwrap_or(""));
        }
        out
    }

    /// The bounds of the JSON form (output.md section 6): the printed value
    /// and the printed value plus one unit in the last digit, or minus one
    /// unit for a negative value, the lower first; for a printed zero, minus
    /// and plus one unit.
    pub fn bounds(&self) -> (Rat, Rat) {
        let unit = self.unit();
        let v = self.value();
        match self.scaled.signum() {
            0 => (unit.neg(), unit),
            s if s > 0 => {
                let up = &v + &unit;
                (v, up)
            }
            _ => {
                let down = &v - &unit;
                (down, v)
            }
        }
    }
}

/// What an `estimate` answers.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Estimated {
    /// `estimate expr`: `≈ 1.414213`.
    Value(Digits),
    /// `estimate expr` of a quantity: the number it shows, then its unit as
    /// printed, `≈ 28.27 m^2`.
    Quantity(Digits, Rc<str>),
    /// `estimate lhs = rhs for x in a..b`: each root found, in rising
    /// order, `x ≈ 0.523598 or x ≈ 2.617993`; none is
    /// `no root found in range`.
    Roots {
        /// The unknown.
        unknown: Ident,
        /// The digits asked for.
        digits: u32,
        /// The roots, in rising order.
        roots: Vec<Digits>,
    },
}

/// What an estimate on an equation that found no root prints.
pub const NO_ROOT: &str = "no root found in range";

impl Estimated {
    /// The answer as printed after `answer: ` (output.md section 2).
    pub fn printed(&self) -> String {
        match self {
            Estimated::Value(d) => format!("≈ {}", d.printed()),
            Estimated::Quantity(d, unit) => format!("≈ {} {unit}", d.printed()),
            Estimated::Roots { unknown, roots, .. } => {
                if roots.is_empty() {
                    NO_ROOT.to_string()
                } else {
                    let parts: Vec<String> = roots
                        .iter()
                        .map(|r| Estimated::root_printed(unknown, r))
                        .collect();
                    parts.join(" or ")
                }
            }
        }
    }

    /// One root as printed: `x ≈ 0.523598`.
    pub fn root_printed(unknown: &Ident, root: &Digits) -> String {
        format!("{} ≈ {}", unknown.as_str(), root.printed())
    }
}

/// A record: field names with values, in declaration order.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Record {
    fields: Vec<(Ident, Value)>,
}

impl Record {
    /// A record of these fields, in declaration order. The checker has
    /// refused a field name written twice.
    pub fn new(fields: Vec<(Ident, Value)>) -> Record {
        Record { fields }
    }

    /// The fields, in declaration order.
    pub fn fields(&self) -> &[(Ident, Value)] {
        &self.fields
    }

    /// The value of the field called `name`.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.fields
            .iter()
            .find(|(n, _)| n.as_str() == name)
            .map(|(_, v)| v)
    }
}

/// A formula as a value: the tree as it was built, which `solve` substitutes
/// into as the program wrote it, and its printed form (output.md section 2),
/// computed with the run's budget when the value is built, since printing a
/// formula costs steps.
#[derive(Clone, Debug)]
pub struct FormulaValue {
    formula: Formula,
    text: Rc<str>,
    /// The text is the canonical form of a polynomial or a fraction of
    /// polynomials with a symbol (`formula::formula_text_form`).
    canonical: bool,
}

impl FormulaValue {
    /// A formula with its printed form, `formula::formula_text` of it, not
    /// known to be a canonical form.
    pub fn new(formula: Formula, text: &str) -> FormulaValue {
        FormulaValue {
            formula,
            text: Rc::from(text),
            canonical: false,
        }
    }

    /// A formula printed as `other` is, with what is known of that form.
    pub fn with_text_of(formula: Formula, other: &FormulaValue) -> FormulaValue {
        FormulaValue {
            formula,
            text: other.text.clone(),
            canonical: other.canonical,
        }
    }

    /// Whether the printed form is the canonical form of a polynomial or a
    /// fraction of polynomials with a symbol: then two formulas that print
    /// differently are different values, and neither is a number.
    pub fn canonical(&self) -> bool {
        self.canonical
    }

    /// The tree as it was built.
    pub fn formula(&self) -> &Formula {
        &self.formula
    }

    /// The printed form.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// One solution of a `solve`, as it prints and as the JSON form carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolutionItem {
    /// As printed: `x = (c - b) / a, if a != 0`, `x < 2`, `every x`.
    pub printed: Rc<str>,
    /// The bound unknowns with their values, in the order given; empty for an
    /// interval of an inequality.
    pub values: Vec<(Symbol, Value)>,
    /// The free unknowns of a family, in the order given.
    pub free: Vec<Symbol>,
    /// The conditions, printed: `a != 0`.
    pub conditions: Vec<Rc<str>>,
}

impl SolutionItem {
    /// The one exact, unconditional value of one unknown, if this item is one
    /// (`solution(s)`).
    pub fn sole_value(&self) -> Option<&Value> {
        match (
            self.values.as_slice(),
            self.free.is_empty(),
            self.conditions.is_empty(),
        ) {
            ([(_, v @ (Value::Number(_) | Value::Exact(_)))], true, true) => Some(v),
            _ => None,
        }
    }
}

/// The result of `solve` (output.md section 2, "Results with their own
/// layout").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Solutions {
    /// The unknowns, in the order given.
    pub unknowns: Vec<Symbol>,
    /// True for `solve [ … ] for [ … ]`: several solutions print with a count
    /// line, one indented line each.
    pub system: bool,
    /// No exact method applies: prints `unknown`.
    pub unknown: bool,
    /// The solutions, in printed order. None is `no solution`.
    pub items: Vec<SolutionItem>,
}

/// What a `solve` with no solution prints.
pub const NO_SOLUTION: &str = "no solution";

impl Solutions {
    /// The text after `answer: `: `x = 2 or x = 3`, `no solution`, `unknown`,
    /// or for a system with several solutions the count line and one line
    /// each, indented by two spaces, joined by line feeds.
    pub fn printed(&self) -> String {
        if self.unknown {
            return "unknown".to_string();
        }
        match self.items.as_slice() {
            [] => NO_SOLUTION.to_string(),
            [one] => one.printed.to_string(),
            many if self.system => {
                let mut out = format!("{} solutions", many.len());
                for item in many {
                    out.push_str("\n  ");
                    out.push_str(&item.printed);
                }
                out
            }
            many => many
                .iter()
                .map(|i| &*i.printed)
                .collect::<Vec<&str>>()
                .join(" or "),
        }
    }
}

/// An exact root as output.md section 2 prints it:
/// `(a + b * sqrt(d)) / c`, the parts equal to 0 or 1 and the brackets left
/// out where they can be, a negative `b` written with `-`.
pub fn exact_text(x: &ExactReal) -> String {
    let (a, b, d, c) = x.print_parts();
    let root = format!("sqrt({d})");
    let b_abs = b.abs();
    let b_term = if b_abs.is_one() {
        root
    } else {
        format!("{b_abs} * {root}")
    };
    let top = if a.is_zero() {
        if b.is_negative() {
            format!("-{b_term}")
        } else {
            b_term
        }
    } else {
        let sign = if b.is_negative() { '-' } else { '+' };
        format!("{a} {sign} {b_term}")
    };
    if c.is_one() {
        top
    } else if a.is_zero() {
        format!("{top} / {c}")
    } else {
        format!("({top}) / {c}")
    }
}

/// An exact value as a value: a fraction is a number.
pub fn exact_to_value(v: ExactValue) -> Value {
    match v {
        ExactValue::Rat(r) => Value::Number(r),
        ExactValue::Real(x) => Value::Exact(Rc::new(x)),
    }
}

/// A formula as a value, its printed form computed with `budget`
/// (`formula::formula_text`, one step per node visited).
pub fn formula_value(f: Formula, budget: &mut Budget) -> Result<Value, FormulaError> {
    let (text, canonical) = formula_text_form(&f, budget)?;
    Ok(Value::Formula(Rc::new(FormulaValue {
        formula: f,
        text: Rc::from(text.as_str()),
        canonical,
    })))
}

/// A value as a formula: a formula as it is, a number or an exact root as a
/// formula with no symbols. `None` for any other value.
pub fn as_formula(v: &Value) -> Option<Formula> {
    match v {
        Value::Formula(f) => Some(f.formula().clone()),
        Value::Number(r) => Some(Formula::num(r.clone())),
        Value::Exact(x) => Some(Formula::from_exact(&ExactValue::Real((**x).clone()))),
        _ => None,
    }
}

/// A number as an exact value: a number or an exact root.
pub fn value_to_exact(v: &Value) -> Option<ExactValue> {
    match v {
        Value::Number(r) => Some(ExactValue::Rat(r.clone())),
        Value::Exact(x) => Some(ExactValue::Real((**x).clone())),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// What this module needs of quantities.

/// A quantity, with a constant or without, as the order sees it.
fn sized(v: &Value) -> Option<Sized<'_>> {
    match v {
        Value::Quantity(q) => Some(Sized::Plain(q)),
        Value::Scaled(s) => Some(Sized::Scaled(s)),
        _ => None,
    }
}

/// The dimension of a quantity, with a constant or without.
fn sized_dimension(v: &Value) -> Option<&crate::library::Dimension> {
    match v {
        Value::Quantity(q) => Some(q.dimension()),
        Value::Scaled(s) => Some(s.dimension()),
        _ => None,
    }
}

fn quantity_amount(q: &Quantity) -> &Rat {
    q.value()
}

/// The number of unit atoms (implementation guide section 6.5).
fn quantity_atoms(q: &Quantity) -> usize {
    q.unit().atom_count()
}

// ---------------------------------------------------------------------------
// Constructors.

impl Value {
    /// A whole number.
    pub fn int(n: i64) -> Value {
        Value::Number(Rat::from_i64(n))
    }

    /// A text value.
    pub fn text(t: &str) -> Value {
        Value::Text(Rc::from(t))
    }

    /// A list of these items.
    pub fn list(items: Vec<Value>) -> Value {
        Value::List(items.into())
    }

    /// A set of these items. Of two equal items the first is kept, with the
    /// spelling it had: `set([1 km, 1000 m])` has one item, `1 km`.
    pub fn set_from<I: IntoIterator<Item = Value>>(items: I) -> Value {
        let mut set = BTreeSet::new();
        for item in items {
            // `insert` keeps the item already there.
            set.insert(item);
        }
        Value::Set(Rc::new(set))
    }

    /// A record of these fields.
    pub fn record(fields: Vec<(Ident, Value)>) -> Value {
        Value::Record(Rc::new(Record::new(fields)))
    }
}

// ---------------------------------------------------------------------------
// The printing order.

/// The position of a value's kind in the printing order between kinds.
fn rank(v: &Value) -> u8 {
    match v {
        Value::Bool(_) => 0,
        Value::Number(_) | Value::Exact(_) => 1,
        Value::Formula(_) => 2,
        Value::Quantity(_) | Value::Scaled(_) => 3,
        Value::Text(_) => 4,
        Value::Date(..) => 5,
        Value::Time(_) => 6,
        Value::Moment(_) => 7,
        Value::Offset(_) => 8,
        Value::Named(..) => 9,
        Value::List(_) | Value::Range(..) => 10,
        Value::Set(_) => 11,
        Value::Record(_) => 12,
        Value::Map(_) => 13,
        Value::Solutions(_) => 14,
        Value::Estimated(_) => 15,
    }
}

impl Value {
    /// The position of the value's kind in the printing order between
    /// different kinds (see the module documentation). Lists and ranges
    /// share one position.
    pub fn kind_rank(&self) -> u8 {
        rank(self)
    }
}

/// The dictionary order for text (library.md section 4): by the lower-case
/// forms, made with the full case mapping that `lower` uses, code point by
/// code point; if those are equal, by the texts themselves, code point by
/// code point. Equal only for identical texts.
pub fn text_order(a: &str, b: &str) -> Ordering {
    let lower = if a.is_ascii() && b.is_ascii() {
        // The full lower-case mapping of ASCII is ASCII lower-casing.
        a.bytes()
            .map(|c| c.to_ascii_lowercase())
            .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
    } else {
        // UTF-8 byte order is code point order.
        crate::unicode::to_lower(a).cmp(&crate::unicode::to_lower(b))
    };
    lower.then_with(|| a.cmp(b))
}

/// The number of items of the range `lo..hi`: `hi - lo + 1`, or 0.
pub fn range_len(lo: &Int, hi: &Int) -> Int {
    if lo > hi {
        Int::zero()
    } else {
        &(hi - lo) + &Int::one()
    }
}

/// Whether `lo..hi` contains `x`: `x` is whole and between the ends.
/// `1..10 contains 2.5` is false.
pub fn range_contains(lo: &Int, hi: &Int, x: &Rat) -> bool {
    match x.to_int() {
        Some(n) => *lo <= n && n <= *hi,
        None => false,
    }
}

/// The item of `lo..hi` at `position`, counting from 1.
pub fn range_get(lo: &Int, hi: &Int, position: &Int) -> Option<Int> {
    if position.is_negative() || position.is_zero() {
        return None;
    }
    let item = &(lo + position) - &Int::one();
    if item <= *hi { Some(item) } else { None }
}

/// The items of a range in rising order, one at a time; the range is never
/// built.
#[derive(Clone, Debug)]
pub struct RangeIter {
    next: Int,
    hi: Int,
}

impl RangeIter {
    /// The items of `lo..hi`.
    pub fn new(lo: &Int, hi: &Int) -> RangeIter {
        RangeIter {
            next: lo.clone(),
            hi: hi.clone(),
        }
    }
}

impl Iterator for RangeIter {
    type Item = Int;

    fn next(&mut self) -> Option<Int> {
        if self.next > self.hi {
            return None;
        }
        let item = self.next.clone();
        self.next = &self.next + &Int::one();
        Some(item)
    }
}

/// Compares a range with a list item by item, as two lists. Stops at the
/// end of the list, so a huge range costs no more than the list.
fn cmp_range_list(lo: &Int, hi: &Int, list: &[Value]) -> Ordering {
    let mut range = RangeIter::new(lo, hi);
    for item in list {
        if !walk::tick(1) {
            return Ordering::Equal;
        }
        match range.next() {
            None => return Ordering::Less,
            Some(n) => match Value::Number(Rat::from_int(n)).cmp(item) {
                Ordering::Equal => {}
                unequal => return unequal,
            },
        }
    }
    if range.next().is_some() {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// Compares two ranges as lists of consecutive whole numbers.
fn cmp_ranges(alo: &Int, ahi: &Int, blo: &Int, bhi: &Int) -> Ordering {
    match (alo > ahi, blo > bhi) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        // Two runs of consecutive numbers differ first at their first items;
        // with the same first item, the shorter one is a prefix of the other.
        (false, false) => alo.cmp(blo).then_with(|| ahi.cmp(bhi)),
    }
}

/// One item of a list, set, map or record in the order the printing order
/// compares them: a list's or set's items; a map's keys and values in turn;
/// a record's values, each followed by its field name.
enum Elem<'a> {
    Value(&'a Value),
    Name(&'a Ident),
}

/// The items of a list, set, map or record, one [`Elem`] at a time.
enum Stream<'a> {
    List(std::slice::Iter<'a, Value>),
    Set(std::collections::btree_set::Iter<'a, Value>),
    Map(
        std::collections::btree_map::Iter<'a, Value, Value>,
        Option<&'a Value>,
    ),
    Record(std::slice::Iter<'a, (Ident, Value)>, Option<&'a Ident>),
}

impl<'a> Stream<'a> {
    fn next(&mut self) -> Option<Elem<'a>> {
        match self {
            Stream::List(it) => it.next().map(Elem::Value),
            Stream::Set(it) => it.next().map(Elem::Value),
            Stream::Map(it, pending) => match pending.take() {
                Some(v) => Some(Elem::Value(v)),
                None => it.next().map(|(k, v)| {
                    *pending = Some(v);
                    Elem::Value(k)
                }),
            },
            Stream::Record(it, pending) => match pending.take() {
                Some(n) => Some(Elem::Name(n)),
                None => it.next().map(|(n, v)| {
                    *pending = Some(n);
                    Elem::Value(v)
                }),
            },
        }
    }
}

/// How two values compare at their top: decided, or item by item.
enum Shallow<'a> {
    Done(Ordering),
    Items(Stream<'a>, Stream<'a>),
}

/// The printing order of two values without looking inside two lists, two
/// sets, two maps or two records, which are compared item by item.
fn cmp_shallow<'a>(a: &'a Value, b: &'a Value) -> Shallow<'a> {
    let done = Shallow::Done;
    match (a, b) {
        (Value::Bool(a), Value::Bool(b)) => done(a.cmp(b)),
        (Value::Number(a), Value::Number(b)) => done(a.cmp(b)),
        (Value::Number(_) | Value::Exact(_), Value::Number(_) | Value::Exact(_)) => {
            done(match (value_to_exact(a), value_to_exact(b)) {
                (Some(x), Some(y)) => x.cmp_exact(&y),
                _ => Ordering::Equal,
            })
        }
        (Value::Formula(a), Value::Formula(b)) => done(a.text.cmp(&b.text)),
        (Value::Solutions(a), Value::Solutions(b)) => done(a.printed().cmp(&b.printed())),
        (Value::Quantity(a), Value::Quantity(b)) => done(a.cmp(b)),
        (Value::Quantity(_) | Value::Scaled(_), Value::Quantity(_) | Value::Scaled(_)) => {
            match (sized(a), sized(b)) {
                (Some(x), Some(y)) => done(scaled::order(x, y)),
                _ => done(Ordering::Equal),
            }
        }
        (Value::Text(a), Value::Text(b)) => done(text_order(a, b)),
        (Value::Date(ay, am, ad), Value::Date(by, bm, bd)) => done((ay, am, ad).cmp(&(by, bm, bd))),
        (Value::Time(a), Value::Time(b)) => done(a.cmp(b)),
        (Value::Moment(a), Value::Moment(b)) => done(a.cmp(b)),
        (Value::Offset(a), Value::Offset(b)) => done(a.cmp(b)),
        (Value::Named(at, ap), Value::Named(bt, bp)) => done((at, ap).cmp(&(bt, bp))),
        (Value::List(a), Value::List(b)) => {
            Shallow::Items(Stream::List(a.iter()), Stream::List(b.iter()))
        }
        (Value::Range(alo, ahi), Value::Range(blo, bhi)) => done(cmp_ranges(alo, ahi, blo, bhi)),
        // The items of a range are numbers, so this goes one level down.
        (Value::Range(lo, hi), Value::List(list)) => done(cmp_range_list(lo, hi, list)),
        (Value::List(list), Value::Range(lo, hi)) => done(cmp_range_list(lo, hi, list).reverse()),
        (Value::Set(a), Value::Set(b)) => {
            Shallow::Items(Stream::Set(a.iter()), Stream::Set(b.iter()))
        }
        // Item by item: each field's value, then its name, which is the same
        // for two records of one type.
        (Value::Record(a), Value::Record(b)) => Shallow::Items(
            Stream::Record(a.fields().iter(), None),
            Stream::Record(b.fields().iter(), None),
        ),
        (Value::Map(a), Value::Map(b)) => {
            Shallow::Items(Stream::Map(a.iter(), None), Stream::Map(b.iter(), None))
        }
        (Value::Estimated(a), Value::Estimated(b)) => done(a.cmp(b)),
        (
            Value::Bool(_)
            | Value::Number(_)
            | Value::Exact(_)
            | Value::Formula(_)
            | Value::Solutions(_)
            | Value::Quantity(_)
            | Value::Scaled(_)
            | Value::Text(_)
            | Value::Date(..)
            | Value::Time(_)
            | Value::Moment(_)
            | Value::Offset(_)
            | Value::Named(..)
            | Value::List(_)
            | Value::Range(..)
            | Value::Set(_)
            | Value::Record(_)
            | Value::Map(_)
            | Value::Estimated(_),
            _,
        ) => done(rank(a).cmp(&rank(b))),
    }
}

/// Whether two values are one shared list, set, map or record: then they are
/// equal without a walk. Only a shortcut: the result is the same without it,
/// and no order or output depends on an address.
fn same_allocation(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::List(x), Value::List(y)) => Rc::ptr_eq(x, y),
        (Value::Set(x), Value::Set(y)) => Rc::ptr_eq(x, y),
        (Value::Map(x), Value::Map(y)) => Rc::ptr_eq(x, y),
        (Value::Record(x), Value::Record(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

/// How many values lie directly inside `v`, as the metered walks count
/// them: the items of a list or set, the keys and values of a map, the
/// fields of a record, the values of the solutions of `solve`.
pub fn child_count(v: &Value) -> u64 {
    match v {
        Value::List(items) => usize_to_u64(items.len()),
        Value::Set(items) => usize_to_u64(items.len()),
        Value::Map(entries) => usize_to_u64(entries.len()).saturating_mul(2),
        Value::Record(r) => usize_to_u64(r.fields().len()),
        Value::Solutions(s) => s
            .items
            .iter()
            .fold(0u64, |n, i| n.saturating_add(usize_to_u64(i.values.len()))),
        _ => 0,
    }
}

impl Ord for Value {
    /// Lexicographic item by item, as `Iterator::cmp`, without recursion:
    /// the pairs of collections being compared are kept on a stack. Each
    /// pair of items compared counts one value against the walk meter
    /// (`budget::walk`); once it is spent the comparison stops, `Equal`.
    fn cmp(&self, other: &Value) -> Ordering {
        if same_allocation(self, other) {
            return Ordering::Equal;
        }
        let mut stack = match cmp_shallow(self, other) {
            Shallow::Done(o) => return o,
            Shallow::Items(a, b) => vec![(a, b)],
        };
        while let Some((a, b)) = stack.last_mut() {
            match (a.next(), b.next()) {
                (None, None) => {
                    stack.pop();
                }
                (None, Some(_)) => return Ordering::Less,
                (Some(_), None) => return Ordering::Greater,
                (Some(Elem::Name(x)), Some(Elem::Name(y))) => match x.cmp(y) {
                    Ordering::Equal => {}
                    unequal => return unequal,
                },
                (Some(Elem::Value(x)), Some(Elem::Value(y))) => {
                    if !walk::tick(1) {
                        return Ordering::Equal;
                    }
                    if same_allocation(x, y) {
                        continue;
                    }
                    match cmp_shallow(x, y) {
                        Shallow::Done(Ordering::Equal) => {}
                        Shallow::Done(unequal) => return unequal,
                        Shallow::Items(xa, ya) => stack.push((xa, ya)),
                    }
                }
                // Two collections of one kind give items of the same kinds.
                (Some(Elem::Value(_)), Some(Elem::Name(_))) => return Ordering::Less,
                (Some(Elem::Name(_)), Some(Elem::Value(_))) => return Ordering::Greater,
            }
        }
        Ordering::Equal
    }
}

impl PartialOrd for Value {
    fn partial_cmp(&self, other: &Value) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Value {}

/// How many leading items of a long list, set or map the hash covers. The
/// length is hashed too, so equal values still hash alike, and a huge range
/// hashes in bounded time.
const HASHED_ITEMS: usize = 8;

/// What is left to hash, in order.
enum HashWork<'a> {
    Value(&'a Value),
    Name(&'a Ident),
}

impl Hash for Value {
    /// By the same equality as `Eq`: a quantity by its size in the base
    /// unit, a moment by its instant, a range as the list of its items.
    /// Without recursion: what is left is kept on a stack, so the order of
    /// what is written is that of a walk that hashes each item in place.
    fn hash<H: Hasher>(&self, state: &mut H) {
        let mut stack = vec![HashWork::Value(self)];
        while let Some(work) = stack.pop() {
            let v = match work {
                HashWork::Name(n) => {
                    n.hash(state);
                    continue;
                }
                HashWork::Value(v) => v,
            };
            rank(v).hash(state);
            // The items pushed below count against the walk meter; once it
            // is spent the hash stops, partial.
            let pushed = match v {
                Value::List(items) => items.len().min(HASHED_ITEMS),
                Value::Set(items) => items.len().min(HASHED_ITEMS),
                Value::Map(entries) => entries.len().min(HASHED_ITEMS).saturating_mul(2),
                Value::Record(r) => r.fields().len(),
                _ => 0,
            };
            if pushed > 0 && !walk::tick(usize_to_u64(pushed)) {
                return;
            }
            let mark = stack.len();
            match v {
                Value::Bool(b) => b.hash(state),
                Value::Number(n) => n.hash(state),
                // Never equal to a fraction, so its own hash is consistent.
                Value::Exact(x) => x.hash(state),
                Value::Formula(f) => f.text.hash(state),
                Value::Solutions(s) => s.printed().hash(state),
                Value::Quantity(q) => q.hash(state),
                Value::Scaled(q) => q.hash(state),
                Value::Text(t) => t.hash(state),
                Value::Date(y, m, d) => (y, m, d).hash(state),
                Value::Time(t) => t.hash(state),
                Value::Moment(m) => m.hash(state),
                Value::Offset(o) => o.hash(state),
                Value::Named(t, p) => (t, p).hash(state),
                Value::Estimated(e) => e.hash(state),
                Value::List(items) => {
                    Int::from_usize(items.len()).hash(state);
                    stack.extend(items.iter().take(HASHED_ITEMS).map(HashWork::Value));
                }
                Value::Range(lo, hi) => {
                    range_len(lo, hi).hash(state);
                    // Numbers: each is hashed as a value is, here.
                    for n in RangeIter::new(lo, hi).take(HASHED_ITEMS) {
                        let item = Value::Number(Rat::from_int(n));
                        rank(&item).hash(state);
                        if let Value::Number(n) = &item {
                            n.hash(state);
                        }
                    }
                }
                Value::Set(items) => {
                    Int::from_usize(items.len()).hash(state);
                    stack.extend(items.iter().take(HASHED_ITEMS).map(HashWork::Value));
                }
                Value::Record(r) => {
                    for (name, value) in r.fields() {
                        stack.push(HashWork::Name(name));
                        stack.push(HashWork::Value(value));
                    }
                }
                Value::Map(entries) => {
                    Int::from_usize(entries.len()).hash(state);
                    for (k, v) in entries.iter().take(HASHED_ITEMS) {
                        stack.push(HashWork::Value(k));
                        stack.push(HashWork::Value(v));
                    }
                }
            }
            // Pushed in order; taken from the end, so turn them round.
            if let Some(pushed) = stack.get_mut(mark..) {
                pushed.reverse();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// The language's equality and order.

/// Whether two values are of one type as far as `=` and `<` can tell at run
/// time: the same kind, quantities of one kind, named values of one type; a
/// range counts as a list. The items of collections are left to the checker.
fn same_type(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Quantity(_) | Value::Scaled(_), Value::Quantity(_) | Value::Scaled(_)) => {
            sized_dimension(a) == sized_dimension(b)
        }
        (Value::Named(x, _), Value::Named(y, _)) => x == y,
        (
            Value::Bool(_)
            | Value::Number(_)
            | Value::Exact(_)
            | Value::Formula(_)
            | Value::Solutions(_)
            | Value::Quantity(_)
            | Value::Scaled(_)
            | Value::Text(_)
            | Value::Date(..)
            | Value::Time(_)
            | Value::Moment(_)
            | Value::Offset(_)
            | Value::Named(..)
            | Value::List(_)
            | Value::Range(..)
            | Value::Set(_)
            | Value::Record(_)
            | Value::Map(_)
            | Value::Estimated(_),
            _,
        ) => rank(a) == rank(b),
    }
}

/// The language's `=`: defined between two values of one type, `None`
/// otherwise (`wrong_type`). Quantities are equal when their sizes are,
/// whatever the units (`1 km = 1000 m`); moments when they are the same
/// instant; a range equals the list of its items.
pub fn equal(a: &Value, b: &Value) -> Option<bool> {
    if same_type(a, b) { Some(a == b) } else { None }
}

/// The language's order: defined for numbers, quantities of one kind
/// (calendar steps included), text in dictionary order, dates, times,
/// moments, the named values of one type in declaration order, and truth
/// values, `false` first; lists (a range as the list of its numbers) and
/// records of one type item by item, which is the printing order there (the
/// checker allows it only when the items are of ordered types). `None` for
/// any other pair (`not_comparable`, or `wrong_type` for two kinds).
pub fn compare(a: &Value, b: &Value) -> Option<Ordering> {
    if !same_type(a, b) {
        return None;
    }
    match a {
        Value::Number(_)
        | Value::Exact(_)
        | Value::Quantity(_)
        | Value::Text(_)
        | Value::Date(..)
        | Value::Time(_)
        | Value::Moment(_)
        | Value::Named(..)
        | Value::Bool(_)
        | Value::List(_)
        | Value::Range(..)
        | Value::Record(_) => Some(a.cmp(b)),
        // A constant that is a formula needs the engine: the evaluator's.
        Value::Scaled(_) => {
            let exact = |v: &Value| match v {
                Value::Scaled(s) => scaled::orders_exactly(s),
                _ => true,
            };
            (exact(a) && exact(b)).then(|| a.cmp(b))
        }
        // The order of formulas needs the budget: the evaluator's.
        Value::Formula(_)
        | Value::Solutions(_)
        | Value::Offset(_)
        | Value::Set(_)
        | Value::Map(_)
        | Value::Estimated(_) => None,
    }
}

// ---------------------------------------------------------------------------
// Printing.

/// How many items of a list, set or map an answer prints before
/// `, ... N more`.
pub const CUT_ITEMS: usize = 100;

/// How many solutions the layout of `find` prints before `  ... N more`.
pub const CUT_SOLUTIONS: usize = 10;

struct Printer<'a> {
    types: &'a Types,
    cut: bool,
    out: String,
    /// The walk meter ran out: the text is cut short where it stood.
    stopped: bool,
    /// Some list, set or map was cut.
    was_cut: bool,
}

/// What is left to print, in order.
enum PrintWork<'a> {
    Value(&'a Value),
    Text(&'a str),
    /// `, ... N more`.
    More(usize),
}

impl<'a> Printer<'a> {
    /// Prints `v` without recursion: what is left is kept on a stack. The
    /// items of each list, set, map and record printed count against the
    /// walk meter; once it is spent the text stops where it stands.
    fn value(&mut self, v: &'a Value) {
        let mut stack = vec![PrintWork::Value(v)];
        while let Some(work) = stack.pop() {
            if self.stopped {
                return;
            }
            match work {
                PrintWork::Text(t) => self.out.push_str(t),
                PrintWork::More(n) => {
                    let _ = write!(self.out, ", ... {n} more");
                }
                PrintWork::Value(v) => {
                    let mark = stack.len();
                    self.one(v, &mut stack);
                    // Pushed in order; taken from the end, so turn them round.
                    if let Some(pushed) = stack.get_mut(mark..) {
                        pushed.reverse();
                    }
                }
            }
        }
    }

    /// Prints a value that holds no other, or pushes the parts of one that
    /// does, in order.
    fn one(&mut self, v: &'a Value, stack: &mut Vec<PrintWork<'a>>) {
        match v {
            Value::Number(n) => {
                let _ = write!(self.out, "{n}");
            }
            Value::Exact(x) => self.out.push_str(&exact_text(x)),
            Value::Formula(f) => self.out.push_str(&f.text),
            Value::Solutions(s) => self.out.push_str(&s.printed()),
            Value::Text(t) => write_quoted(&mut self.out, t),
            Value::Bool(b) => self.out.push_str(if *b { "true" } else { "false" }),
            Value::Quantity(q) => {
                let _ = write!(self.out, "{q}");
            }
            Value::Scaled(q) => {
                let _ = write!(self.out, "{q}");
            }
            Value::Date(y, m, d) => self.out.push_str(&fmt_date((*y, *m, *d))),
            Value::Time(t) => self.out.push_str(&fmt_time(t)),
            Value::Moment(m) => {
                let _ = write!(self.out, "{m}");
            }
            Value::Offset(o) => self.out.push_str(&fmt_offset(*o)),
            Value::List(items) => {
                self.out.push('[');
                self.items(stack, items.len(), items.iter(), 1, |st, item| {
                    st.push(PrintWork::Value(item));
                });
                stack.push(PrintWork::Text("]"));
            }
            Value::Set(items) => {
                self.out.push_str("set([");
                self.items(stack, items.len(), items.iter(), 1, |st, item| {
                    st.push(PrintWork::Value(item));
                });
                stack.push(PrintWork::Text("])"));
            }
            Value::Map(entries) => {
                self.out.push('{');
                self.items(stack, entries.len(), entries.iter(), 2, |st, (k, v)| {
                    st.push(PrintWork::Value(k));
                    st.push(PrintWork::Text(": "));
                    st.push(PrintWork::Value(v));
                });
                stack.push(PrintWork::Text("}"));
            }
            Value::Record(r) => {
                if !walk::tick(usize_to_u64(r.fields().len())) {
                    self.stopped = true;
                    return;
                }
                self.out.push('(');
                for (i, (name, value)) in r.fields().iter().enumerate() {
                    if i > 0 {
                        stack.push(PrintWork::Text(", "));
                    }
                    stack.push(PrintWork::Text(name.as_str()));
                    stack.push(PrintWork::Text(": "));
                    stack.push(PrintWork::Value(value));
                }
                stack.push(PrintWork::Text(")"));
            }
            Value::Range(lo, hi) => {
                let _ = write!(self.out, "{lo}..{hi}");
            }
            Value::Named(t, p) => match self.types.value_name(*t, *p) {
                Some(name) => self.out.push_str(name),
                None => self.out.push('?'),
            },
            Value::Estimated(e) => self.out.push_str(&e.printed()),
        }
    }

    /// Pushes the items joined by `, `, with the cut of long values when
    /// this printer cuts.
    fn items<T, I: Iterator<Item = T>>(
        &mut self,
        stack: &mut Vec<PrintWork<'a>>,
        len: usize,
        items: I,
        per_item: u64,
        mut each: impl FnMut(&mut Vec<PrintWork<'a>>, T),
    ) {
        let shown = if self.cut && len > CUT_ITEMS {
            CUT_ITEMS
        } else {
            len
        };
        if !walk::tick(usize_to_u64(shown).saturating_mul(per_item)) {
            self.stopped = true;
            return;
        }
        for (i, item) in items.take(shown).enumerate() {
            if i > 0 {
                stack.push(PrintWork::Text(", "));
            }
            each(stack, item);
        }
        if shown < len {
            self.was_cut = true;
            stack.push(PrintWork::More(len - shown));
        }
    }
}

/// Writes text in double quotes with the four escapes `\"`, `\\`, `\n` and
/// `\t`.
pub fn write_quoted(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
}

impl Value {
    fn print(&self, types: &Types, cut: bool) -> String {
        self.print_cut(types, cut).0
    }

    fn print_cut(&self, types: &Types, cut: bool) -> (String, bool) {
        let mut p = Printer {
            types,
            cut,
            out: String::new(),
            stopped: false,
            was_cut: false,
        };
        p.value(self);
        (p.out, p.was_cut)
    }

    /// The full form: the value as an answer prints it, on one line and
    /// never cut, text quoted. This is what `text(x)` gives for every value
    /// but a bare text. The keys of the table of remembered results and of
    /// the seen-set of `search` ([`key`]) tell apart exactly what it does.
    pub fn full_text(&self, types: &Types) -> String {
        self.print(types, false)
    }

    /// The form an answer line and a check line's detail use: as
    /// [`Value::full_text`], but a list, set or map with more than
    /// [`CUT_ITEMS`] items prints its first 100 and then `, ... N more`, at
    /// every depth.
    pub fn answer_text(&self, types: &Types) -> String {
        self.print(types, true)
    }

    /// [`Value::answer_text`], and whether anything in it was cut.
    pub fn answer_text_cut(&self, types: &Types) -> (String, bool) {
        self.print_cut(types, true)
    }

    /// The value as the JSON form's typed structure needs a part of it
    /// printed, never cut: the same as [`Value::full_text`].
    pub fn json_text(&self, types: &Types) -> String {
        self.full_text(types)
    }
}

/// Where two values that differ first differ, for a check line whose two
/// sides print the same once cut (output.md section 3): `first difference at
/// position 250: 7 and 8`. The positions count from 1 and go down through the
/// lists, sets, maps and records of the same length on both sides while the
/// differing parts still print the same; the parts are then printed cut.
/// `None` when the values are equal or differ at the top.
pub fn first_difference(a: &Value, b: &Value, types: &Types) -> Option<String> {
    let mut path: Vec<String> = Vec::new();
    let (mut a, mut b) = (a, b);
    let (mut left, mut right) = (a.answer_text(types), b.answer_text(types));
    while left == right {
        let found = match (a, b) {
            (Value::List(x), Value::List(y)) if x.len() == y.len() => {
                first_unequal(x.iter().zip(y.iter()))
            }
            (Value::Set(x), Value::Set(y)) if x.len() == y.len() => {
                first_unequal(x.iter().zip(y.iter()))
            }
            (Value::Record(x), Value::Record(y)) if x.fields().len() == y.fields().len() => {
                first_unequal(
                    x.fields()
                        .iter()
                        .zip(y.fields().iter())
                        .map(|((_, p), (_, q))| (p, q)),
                )
            }
            (Value::Map(x), Value::Map(y)) if x.len() == y.len() => {
                let (i, ((k, p), (l, q))) = x
                    .iter()
                    .zip(y.iter())
                    .enumerate()
                    .find(|(_, ((k, p), (l, q)))| k != l || p != q)?;
                path.push((i + 1).to_string());
                if k != l {
                    left = format!("{}: {}", k.answer_text(types), p.answer_text(types));
                    right = format!("{}: {}", l.answer_text(types), q.answer_text(types));
                    break;
                }
                Some((i, (p, q)))
            }
            _ => None,
        };
        let Some((i, (p, q))) = found else {
            break;
        };
        if !matches!(a, Value::Map(_)) {
            path.push((i + 1).to_string());
        }
        (a, b) = (p, q);
        (left, right) = (a.answer_text(types), b.answer_text(types));
    }
    if path.is_empty() || left == right {
        return None;
    }
    Some(format!(
        "first difference at position {}: {left} and {right}",
        path.join(", ")
    ))
}

/// The first pair whose two values differ, with its index.
fn first_unequal<'v>(
    pairs: impl Iterator<Item = (&'v Value, &'v Value)>,
) -> Option<(usize, (&'v Value, &'v Value))> {
    pairs.enumerate().find(|(_, (x, y))| x != y)
}

/// What `text(x)` gives: a `Text` unchanged and without quotes; any other
/// value in its full form, with text inside it quoted.
pub fn text_of(value: &Value, types: &Types) -> String {
    match value {
        Value::Text(t) => t.to_string(),
        _ => value.full_text(types),
    }
}

/// The layout of a `find` answered directly (output.md section 2): the
/// count line (`no solutions`, `1 solution`, `N solutions`), then one line
/// per solution, indented by two spaces, each field as `name = value`. With
/// `cut`, only the first [`CUT_SOLUTIONS`] are listed, then `  ... N more`.
/// The lines are joined by line feeds. Each solution is a record; anything
/// else is printed as a value.
pub fn find_layout(solutions: &[Value], types: &Types, cut: bool) -> String {
    let mut out = match solutions.len() {
        0 => "no solutions".to_string(),
        1 => "1 solution".to_string(),
        n => format!("{n} solutions"),
    };
    let shown = if cut {
        solutions.len().min(CUT_SOLUTIONS)
    } else {
        solutions.len()
    };
    for solution in solutions.iter().take(shown) {
        out.push_str("\n  ");
        match solution {
            Value::Record(r) => {
                for (i, (name, value)) in r.fields().iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(name.as_str());
                    out.push_str(" = ");
                    out.push_str(&value.print(types, cut));
                }
            }
            other => out.push_str(&other.print(types, cut)),
        }
    }
    if shown < solutions.len() {
        let _ = write!(out, "\n  ... {} more", solutions.len() - shown);
    }
    out
}

/// The layout of a `search` answered directly: `no sequence exists` for an
/// empty path; otherwise the count line (`0 moves`, `1 move`, `N moves`)
/// and the path on one line indented by two spaces, the states joined by
/// ` -> `. The path is never cut; with `cut`, each state is printed as an
/// answer prints a value.
pub fn search_layout(path: &[Value], types: &Types, cut: bool) -> String {
    let Some(moves) = path.len().checked_sub(1) else {
        return "no sequence exists".to_string();
    };
    let mut out = match moves {
        1 => "1 move".to_string(),
        n => format!("{n} moves"),
    };
    out.push_str("\n  ");
    for (i, state) in path.iter().enumerate() {
        if i > 0 {
            out.push_str(" -> ");
        }
        out.push_str(&state.print(types, cut));
    }
    out
}

// ---------------------------------------------------------------------------
// Sizes.

fn usize_to_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// The bytes of a number's limbs: 8 per limb of numerator and denominator,
/// a number that fits in one limb counting one limb each.
pub fn number_bytes(n: &Rat) -> u64 {
    let limbs = usize_to_u64(n.numer().limbs()).saturating_add(usize_to_u64(n.denom().limbs()));
    limbs.saturating_mul(memory::NUMBER_LIMB)
}

/// The bytes of a whole number's limbs, as a number's numerator: 8 per
/// limb, and one limb for the denominator 1.
fn int_bytes(n: &Int) -> u64 {
    usize_to_u64(n.limbs())
        .saturating_add(1)
        .saturating_mul(memory::NUMBER_LIMB)
}

/// The memory a value is charged when it is built, from the table of
/// implementation guide section 6.5, for the value itself and not the items
/// inside it, which were charged when they were built and are shared: 16,
/// plus for a number 8 per limb of numerator and denominator; for text 4
/// per character; for a list or set 8 per item; for a map 16 per entry; for
/// a record 8 per field; for a quantity its number's limbs and 8 per unit
/// atom.
///
/// The table does not list times, moments and ranges. A time is charged as
/// a number of seconds, a moment as its time, a range as its two ends'
/// limbs; dates, offsets, truth values and named values only the fixed 16.
pub fn memory_cost(value: &Value) -> u64 {
    let own = match value {
        Value::Number(n) | Value::Time(n) => number_bytes(n),
        Value::Exact(x) => number_bytes(x.rational_part())
            .saturating_add(number_bytes(x.root_coefficient()))
            .saturating_add(int_bytes(x.radicand())),
        // Charging decision: one new node, plus 4 per character of the
        // printed form the value keeps; a form that builds many new nodes
        // (`expand`, `simplify`, `with`, `differentiate`) charges them itself.
        Value::Formula(f) => memory::FORMULA_NODE.saturating_add(
            usize_to_u64(f.text.chars().count()).saturating_mul(memory::TEXT_CHARACTER),
        ),
        // Charging decision: as the text it prints.
        Value::Solutions(s) => {
            usize_to_u64(s.printed().chars().count()).saturating_mul(memory::TEXT_CHARACTER)
        }
        Value::Text(t) => {
            usize_to_u64(crate::unicode::grapheme_count(t)).saturating_mul(memory::TEXT_CHARACTER)
        }
        Value::Quantity(q) => number_bytes(quantity_amount(q))
            .saturating_add(usize_to_u64(quantity_atoms(q)).saturating_mul(memory::UNIT_ATOM)),
        // Charging decision: its rational part as a quantity, and its factor
        // as the value it is.
        Value::Scaled(s) => number_bytes(quantity_amount(s.amount()))
            .saturating_add(
                usize_to_u64(quantity_atoms(s.amount())).saturating_mul(memory::UNIT_ATOM),
            )
            .saturating_add(memory_cost(s.factor())),
        Value::Moment(m) => number_bytes(m.time()),
        Value::List(items) => usize_to_u64(items.len()).saturating_mul(memory::LIST_ITEM),
        Value::Set(items) => usize_to_u64(items.len()).saturating_mul(memory::LIST_ITEM),
        Value::Map(entries) => usize_to_u64(entries.len()).saturating_mul(memory::MAP_ENTRY),
        Value::Record(r) => usize_to_u64(r.fields().len()).saturating_mul(memory::RECORD_FIELD),
        Value::Range(lo, hi) => usize_to_u64(lo.limbs())
            .saturating_add(usize_to_u64(hi.limbs()))
            .saturating_mul(memory::NUMBER_LIMB),
        Value::Estimated(e) => match &**e {
            Estimated::Value(d) => int_bytes(d.scaled()),
            Estimated::Quantity(d, unit) => int_bytes(d.scaled()).saturating_add(
                usize_to_u64(unit.chars().count()).saturating_mul(memory::TEXT_CHARACTER),
            ),
            Estimated::Roots { roots, .. } => roots
                .iter()
                .fold(0u64, |s, d| s.saturating_add(int_bytes(d.scaled()))),
        },
        Value::Bool(_) | Value::Date(..) | Value::Offset(_) | Value::Named(..) => 0,
    };
    memory::VALUE.saturating_add(own)
}

/// [`memory_cost`] of the value and of every value inside it, as when a
/// value that shares nothing is built at once: a library result made of new
/// items, or a remembered result stored with its key. The walk is iterative;
/// a value shared at several places is counted at each.
pub fn memory_cost_deep(value: &Value) -> u64 {
    match deep_cost(value, u64::MAX) {
        DeepCost::Bytes(b) => b,
        DeepCost::OverLimit | DeepCost::TooDeep => u64::MAX,
    }
}

// ---------------------------------------------------------------------------
// Nesting.

/// The most levels a value may nest: the parser's nesting limit
/// (grammar.md section 4.1), so that every recursive walk of a value
/// (comparing, hashing, printing, dropping) has a bounded depth. A list, set,
/// map or record is one level more than its deepest item (an empty one is
/// one level); any other value is none: `[[]]` nests two levels.
pub const NESTING_CAP: u32 = crate::syntax::NESTING_LIMIT;

/// Whether a value is a list, set, map or record: a level of nesting.
fn is_level(v: &Value) -> bool {
    matches!(
        v,
        Value::List(_) | Value::Set(_) | Value::Map(_) | Value::Record(_) | Value::Range(..)
    )
}

/// Calls `f` on each value directly inside `v`: the items of a list or set,
/// the keys and values of a map, the fields of a record.
fn each_inner<'a>(v: &'a Value, mut f: impl FnMut(&'a Value) -> bool) -> bool {
    match v {
        Value::List(items) => items.iter().all(f),
        Value::Set(items) => items.iter().all(f),
        Value::Map(entries) => entries.iter().all(|(k, x)| f(k) && f(x)),
        Value::Record(r) => r.fields().iter().all(|(_, x)| f(x)),
        _ => true,
    }
}

/// What [`probe_nesting`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nesting {
    /// The value nests at most the levels asked.
    Within,
    /// The value nests deeper.
    Deeper,
    /// The reads allowed ran out first.
    Unfinished,
}

/// Whether `v` nests more than `levels` levels (see [`NESTING_CAP`]),
/// reading at most `max_reads` values inside it; gives the outcome and the
/// values read. Iterative, and it never goes below level `levels + 1`, so its
/// work is bounded by what it reads.
pub fn probe_nesting(v: &Value, levels: u32, max_reads: u64) -> (Nesting, u64) {
    let mut reads = 0u64;
    if !is_level(v) {
        return (Nesting::Within, 0);
    }
    let mut stack: Vec<(&Value, u32)> = vec![(v, 1)];
    while let Some((node, level)) = stack.pop() {
        if level > levels {
            return (Nesting::Deeper, reads);
        }
        // The walk meter: once it is spent the probe is unfinished.
        if !walk::tick(child_count(node)) {
            return (Nesting::Unfinished, reads);
        }
        let mut unfinished = false;
        each_inner(node, |inner| {
            reads = reads.saturating_add(1);
            if reads > max_reads {
                unfinished = true;
                return false;
            }
            if is_level(inner) {
                stack.push((inner, level.saturating_add(1)));
            }
            true
        });
        if unfinished {
            return (Nesting::Unfinished, reads);
        }
    }
    (Nesting::Within, reads)
}

/// Drops a value of any nesting without recursion: the parts it alone
/// holds are taken out one by one (a value built outside, before its nesting
/// is known to be within [`NESTING_CAP`]). A part shared with another value
/// is only released.
pub fn drop_deep(v: Value) {
    let mut stack = vec![v];
    while let Some(v) = stack.pop() {
        match v {
            Value::List(mut items) => {
                if let Some(owned) = Rc::get_mut(&mut items) {
                    for item in owned.iter_mut() {
                        stack.push(std::mem::replace(item, Value::Bool(false)));
                    }
                }
            }
            Value::Set(items) => {
                if let Ok(owned) = Rc::try_unwrap(items) {
                    stack.extend(owned);
                }
            }
            Value::Map(entries) => {
                if let Ok(owned) = Rc::try_unwrap(entries) {
                    for (k, x) in owned {
                        stack.push(k);
                        stack.push(x);
                    }
                }
            }
            Value::Record(r) => {
                if let Ok(owned) = Rc::try_unwrap(r) {
                    stack.extend(owned.fields.into_iter().map(|(_, x)| x));
                }
            }
            _ => {}
        }
    }
}

/// What [`deep_cost`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeepCost {
    /// [`memory_cost_deep`] of the value.
    Bytes(u64),
    /// The cost passed the limit given; the walk stopped there.
    OverLimit,
    /// The value nests deeper than [`NESTING_CAP`] (only when asked).
    TooDeep,
}

/// [`memory_cost_deep`], stopping as soon as the sum passes `max_bytes`
/// (every value read adds at least 16 bytes, so the walk reads at most
/// `max_bytes / 16` values even where a value shares its parts many times).
/// Iterative.
pub fn deep_cost(value: &Value, max_bytes: u64) -> DeepCost {
    deep_walk(value, max_bytes, false)
}

/// [`deep_cost`], also giving [`DeepCost::TooDeep`] for a value that nests
/// deeper than [`NESTING_CAP`]: the check of a value built outside the
/// evaluator (a library result, a tool result).
pub fn deep_cost_capped(value: &Value, max_bytes: u64) -> DeepCost {
    deep_walk(value, max_bytes, true)
}

fn deep_walk(value: &Value, max_bytes: u64, capped: bool) -> DeepCost {
    let mut total = 0u64;
    let mut stack: Vec<(&Value, u32)> = vec![(value, 1)];
    while let Some((v, level)) = stack.pop() {
        total = total.saturating_add(memory_cost(v));
        if total > max_bytes {
            return DeepCost::OverLimit;
        }
        if is_level(v) {
            if capped && level > NESTING_CAP {
                return DeepCost::TooDeep;
            }
            // The walk meter: once it is spent the sum so far is given,
            // and the run ends in `out_of_steps`.
            if !walk::tick(child_count(v)) {
                return DeepCost::Bytes(total);
            }
            each_inner(v, |inner| {
                stack.push((inner, level.saturating_add(1)));
                true
            });
        }
    }
    DeepCost::Bytes(total)
}

/// The cost of a value a round keeps (implementation guide section 6.5,
/// "Budgets"): [`memory_cost_deep`], but at most `cap`, with the values the
/// walk read. Each value read adds at least 16 bytes, and a value's items are
/// read only while the sum is within `cap`, so the walk reads at most about
/// `cap / 8` values. The walk meter is not used: the caller charges these
/// reads as steps. A text, a formula or the result of `solve` counts one
/// read per byte of its text besides, since its cost is measured on it.
/// Iterative.
pub fn kept_cost(value: &Value, cap: u64) -> (u64, u64) {
    let mut total = 0u64;
    let mut read = 1u64;
    let mut stack: Vec<&Value> = vec![value];
    while let Some(v) = stack.pop() {
        let measured = match v {
            Value::Text(t) => t.len(),
            Value::Formula(f) => f.text.len(),
            Value::Scaled(s) => match s.factor() {
                Value::Formula(f) => f.text.len(),
                _ => 0,
            },
            Value::Solutions(s) => s.printed().len(),
            _ => 0,
        };
        read = read.saturating_add(usize_to_u64(measured));
        total = total.saturating_add(memory_cost(v));
        if total >= cap {
            return (cap, read);
        }
        each_inner(v, |inner| {
            read = read.saturating_add(1);
            stack.push(inner);
            true
        });
    }
    (total, read)
}

/// How many values lie inside `v` at any depth, counted as a tree: a value
/// shared at several places counts at each. This is the most any one
/// printing of the value visits (the text form, the full form, the JSON
/// form's typed value). Each value counted counts against the walk meter;
/// once it is spent the count stops, short. Iterative.
pub fn tree_nodes(v: &Value) -> u64 {
    let mut count = 0u64;
    let mut stack = vec![v];
    while let Some(v) = stack.pop() {
        let n = child_count(v);
        if n == 0 {
            continue;
        }
        if !walk::tick(n) {
            return count;
        }
        count = count.saturating_add(n);
        match v {
            Value::Solutions(s) => {
                for item in &s.items {
                    stack.extend(item.values.iter().map(|(_, x)| x));
                }
            }
            _ => {
                each_inner(v, |inner| {
                    stack.push(inner);
                    true
                });
            }
        }
    }
    count
}

/// The items of a value for the library cost rule ("1 per item of every
/// list, set, map or text"): the items of a list or set, the entries of a
/// map, the characters of a text as a reader sees them, the items of a range
/// (held at `u64::MAX`). Zero for any other value.
pub fn item_count(value: &Value) -> u64 {
    match value {
        Value::List(items) => usize_to_u64(items.len()),
        Value::Set(items) => usize_to_u64(items.len()),
        Value::Map(entries) => usize_to_u64(entries.len()),
        Value::Text(t) => usize_to_u64(crate::unicode::grapheme_count(t)),
        Value::Range(lo, hi) => range_len(lo, hi).to_u64().unwrap_or(u64::MAX),
        Value::Number(_)
        | Value::Exact(_)
        | Value::Formula(_)
        | Value::Solutions(_)
        | Value::Bool(_)
        | Value::Quantity(_)
        | Value::Scaled(_)
        | Value::Date(..)
        | Value::Time(_)
        | Value::Moment(_)
        | Value::Offset(_)
        | Value::Record(_)
        | Value::Named(..)
        | Value::Estimated(_) => 0,
    }
}

pub mod key;
pub mod seen;

#[cfg(test)]
mod tests;

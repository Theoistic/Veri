//! `Dimension`, unit expressions and their algebra, conversion, user units.
//!
//! The rules are those of units.md and implementation guide section 6.3a:
//!
//! - A [`Dimension`] is a sorted list of base kinds with whole exponents.
//!   The base kinds are length, mass, duration, temperature, temperature
//!   change and calendar step, one per currency, and one per unit family a
//!   host or program declares without a factor.
//! - A [`CompoundUnit`] is a list of atoms in order of first appearance, each
//!   a named unit with an exponent. Atoms of one kind merge into the one seen
//!   first; an atom whose exponent reaches zero disappears.
//! - A [`Quantity`] is an exact magnitude and the unit it is shown in.
//!   Equality, order and hash are by size in the base units, so `1 km` and
//!   `1000 m` are equal; the order is total: by size in base units, then by
//!   dimension (the derived order of [`Dimension`]).
//!
//! **Errors.** Every fallible function returns a [`QuantityError`]: what is
//! wrong, and for errors found in program text (a unit expression or a `unit`
//! statement) the place. The caller turns it into a [`Diagnostic`] with
//! [`QuantityError::diagnostic`], giving the span of the expression that
//! raised it; an error that carries its own place uses that one instead.
//! The message and hint texts come from the diagnostics table.
//!
//! **Choices where the documents are silent** (each also noted at its code):
//! every exponent, of a unit atom or of a base kind, is at most
//! [`MAX_EXPONENT`] in size; a unit expression with two atoms of one kind,
//! such as `m*cm`, merges them like `*` does and gives the literal a scale
//! factor; a temperature may be negated and given to `abs`; a change plus a
//! temperature is a temperature in the temperature's scale; a unit declared
//! without a factor whose first spelling is three capital letters, such as
//! `BTC`, is a currency (`Money in BTC`), so a program that declares a
//! currency runs the same whether or not the runtime knows it.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

use crate::num::{Int, NumError, Rat};
use crate::syntax::ast::{UnitDecl, UnitExpr, UnitOp, UnitTerm};
use crate::syntax::{Diagnostic, ErrorKind, Span, UnitNames, line_column, word_class};

use super::unit_table::{CURRENCIES, KINDS, Kind, REJECTED, Ratio, UNITS};

/// The largest size of an exponent, of a unit atom or of a base kind. The
/// documents set no bound; this one keeps every factor to a few thousand
/// digits.
pub const MAX_EXPONENT: i32 = 1000;

/// Fill-ins of `invalid_argument` and `not_a_whole_number` for the unit
/// rules. output.md section 5 writes the first two out.
const UNIT_EXPONENT: &str = "a unit exponent";
const NOT_ZERO: &str = "a number other than 0";
const UNIT_FACTOR: &str = "a unit factor";
const POSITIVE: &str = "a positive number";
const EXPONENT_RANGE: &str = "a whole number from -1000 to 1000";
const QUANTITY_POWER: &str = "a power of a quantity";
/// How an error names a plain number among kinds.
pub(crate) const NUMBER_NAME: &str = "Number";

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// What is wrong, without the place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// `kind_mismatch`: `cannot combine … and …`, with the temperature hint
    /// when `temperature` is true.
    KindMismatch {
        /// The left operand's kind name.
        left: String,
        /// The right operand's kind name.
        right: String,
        /// True when a temperature or temperature change is involved.
        temperature: bool,
    },
    /// `cannot_convert`: `cannot convert … to …`, with the calendar-step hint
    /// when `calendar` is true.
    CannotConvert {
        /// The kind converted from.
        from: String,
        /// The kind converted to.
        to: String,
        /// True when a calendar step is involved.
        calendar: bool,
    },
    /// `invalid_argument`: `… needs …, found …`.
    InvalidArgument {
        /// What needs it.
        what: String,
        /// What it needs.
        needs: String,
        /// What was found.
        found: String,
    },
    /// `not_a_whole_number`: `… needs a whole number, found …`.
    NotWhole {
        /// What needs it.
        what: String,
        /// What was found.
        found: String,
    },
    /// `invalid_date`: `no such date: …`.
    InvalidDate {
        /// The date, as Veri writes it.
        found: String,
    },
    /// `division_by_zero`.
    DivisionByZero,
    /// `number_too_large`, with the digit limit.
    TooLarge {
        /// `Limits::number_digits`.
        limit: u64,
    },
    /// `unknown_unit`, with no hint: the parser gives the hinted form.
    UnknownUnit {
        /// The spelling.
        spelling: String,
    },
    /// `name_taken`: `… is already defined at line L`, or `… is built in`
    /// when `line` is `None`.
    NameTaken {
        /// The spelling.
        spelling: String,
        /// The line of the earlier declaration in the program.
        line: Option<u32>,
    },
    /// `reserved_name`.
    ReservedName {
        /// The word.
        spelling: String,
    },
}

/// An error of this module: what is wrong, and where when it was found in
/// program text. See the module documentation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuantityError {
    /// What is wrong.
    pub problem: Problem,
    /// Where, when the error knows its own place.
    pub at: Option<Span>,
}

impl From<Problem> for QuantityError {
    fn from(problem: Problem) -> QuantityError {
        QuantityError { problem, at: None }
    }
}

impl QuantityError {
    /// The error at a place.
    pub fn at(problem: Problem, span: Span) -> QuantityError {
        QuantityError {
            problem,
            at: Some(span),
        }
    }

    /// The diagnostic, at the error's own place if it has one and otherwise
    /// at `span`, the start of the expression that raised it.
    pub fn diagnostic(&self, span: Span) -> Diagnostic {
        let span = self.at.unwrap_or(span);
        match &self.problem {
            Problem::KindMismatch {
                left,
                right,
                temperature,
            } => {
                let d = Diagnostic::at(ErrorKind::KindMismatch, span, &[left, right]);
                if *temperature { d.hint(0, &[]) } else { d }
            }
            Problem::CannotConvert { from, to, calendar } => {
                let d = Diagnostic::at(ErrorKind::CannotConvert, span, &[from, to]);
                if *calendar { d.hint(0, &[]) } else { d }
            }
            Problem::InvalidArgument { what, needs, found } => {
                Diagnostic::at(ErrorKind::InvalidArgument, span, &[what, needs, found])
            }
            Problem::NotWhole { what, found } => {
                Diagnostic::at(ErrorKind::NotAWholeNumber, span, &[what, found])
            }
            Problem::InvalidDate { found } => {
                Diagnostic::at(ErrorKind::InvalidDate, span, &[found])
            }
            Problem::DivisionByZero => Diagnostic::at(ErrorKind::DivisionByZero, span, &[]),
            Problem::TooLarge { limit } => {
                Diagnostic::at(ErrorKind::NumberTooLarge, span, &[&limit.to_string()])
            }
            Problem::UnknownUnit { spelling } => {
                Diagnostic::at(ErrorKind::UnknownUnit, span, &[spelling])
            }
            Problem::NameTaken { spelling, line } => {
                let d = Diagnostic::at(ErrorKind::NameTaken, span, &[]);
                let d = match line {
                    Some(line) => d.message(0, &[spelling, &line.to_string()]),
                    None => d.message(2, &[spelling]),
                };
                d.hint(0, &[])
            }
            Problem::ReservedName { spelling } => {
                Diagnostic::at(ErrorKind::ReservedName, span, &[spelling]).hint(0, &[])
            }
        }
    }
}

/// A [`NumError`] as an error of this module.
pub(crate) fn num_error(e: NumError, digit_limit: u64) -> QuantityError {
    match e {
        NumError::DivisionByZero => Problem::DivisionByZero.into(),
        // A whole power fails only by size; the other kinds cannot arise.
        _ => Problem::TooLarge { limit: digit_limit }.into(),
    }
}

fn exponent_too_large(found: i64) -> QuantityError {
    Problem::InvalidArgument {
        what: UNIT_EXPONENT.to_string(),
        needs: EXPONENT_RANGE.to_string(),
        found: found.to_string(),
    }
    .into()
}

/// An exponent sum, checked against [`MAX_EXPONENT`].
fn checked_exponent(e: i64) -> Result<i32, QuantityError> {
    if e.unsigned_abs() > MAX_EXPONENT.unsigned_abs().into() {
        return Err(exponent_too_large(e));
    }
    i32::try_from(e).map_err(|_| exponent_too_large(e))
}

// ---------------------------------------------------------------------------
// Dimension
// ---------------------------------------------------------------------------

/// A base kind of quantity (implementation guide section 6.3a). The derived
/// order (the variants in this order, then the code or spelling) is the
/// order of the parts of a [`Dimension`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BaseKind {
    /// Length, base unit `m`.
    Length,
    /// Mass, base unit `kg`.
    Mass,
    /// Duration, base unit `s`.
    Duration,
    /// Temperature, base unit `K`.
    Temperature,
    /// Temperature change, base unit `delta_K`.
    TemperatureChange,
    /// Calendar step, base unit `months`.
    CalendarStep,
    /// Data, base unit `bit`.
    Data,
    /// One currency, by its code: built in, or declared as three capitals.
    Currency(Rc<str>),
    /// One family of units declared without a factor, by the last spelling
    /// of its declaration (`apples` for `unit apple or apples`), which is
    /// also its base unit.
    Declared(Rc<str>),
}

impl BaseKind {
    /// The spelling of the base unit: `m`, `kg`, `s`, `K`, `delta_K`,
    /// `months`, the currency code, the declared spelling.
    pub fn base_spelling(&self) -> &str {
        match self {
            BaseKind::Length => "m",
            BaseKind::Mass => "kg",
            BaseKind::Duration => "s",
            BaseKind::Temperature => "K",
            BaseKind::TemperatureChange => "delta_K",
            BaseKind::CalendarStep => "months",
            BaseKind::Data => "bit",
            BaseKind::Currency(c) => c,
            BaseKind::Declared(n) => n,
        }
    }
}

/// A sorted list of base kinds with whole, non-zero exponents. The empty
/// dimension is that of a plain number. The derived order compares the parts
/// in turn; it only breaks ties in the order of [`Quantity`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Dimension {
    parts: Vec<(BaseKind, i32)>,
}

impl Dimension {
    /// The dimension of a plain number.
    pub fn none() -> Dimension {
        Dimension { parts: Vec::new() }
    }

    /// One base kind to the power 1.
    pub fn base(kind: BaseKind) -> Dimension {
        Dimension {
            parts: vec![(kind, 1)],
        }
    }

    /// The dimension of a built-in kind of units.md section 2.
    pub fn of_kind(kind: Kind) -> Dimension {
        let base = |k: Kind| match k {
            Kind::Length => Some(BaseKind::Length),
            Kind::Mass => Some(BaseKind::Mass),
            Kind::Duration => Some(BaseKind::Duration),
            Kind::Temperature => Some(BaseKind::Temperature),
            Kind::TemperatureChange => Some(BaseKind::TemperatureChange),
            Kind::CalendarStep => Some(BaseKind::CalendarStep),
            Kind::Data => Some(BaseKind::Data),
            Kind::Area
            | Kind::Volume
            | Kind::Speed
            | Kind::Energy
            | Kind::Power
            | Kind::Pressure
            | Kind::DataRate => None,
        };
        if let Some(b) = base(kind) {
            return Dimension::base(b);
        }
        let parts = KINDS
            .iter()
            .find(|row| row.kind == kind)
            .map(|row| row.built_from)
            .unwrap_or(&[])
            .iter()
            .filter_map(|&(k, e)| base(k).map(|b| (b, i32::from(e))))
            .collect();
        Dimension::normalized(parts)
    }

    /// The dimension a type name of units.md section 2 names: `Length`,
    /// `Speed`, `TemperatureChange`. `None` for any other name.
    pub fn named(type_name: &str) -> Option<Dimension> {
        KINDS
            .iter()
            .find(|row| row.type_name == type_name && !row.type_name.contains(' '))
            .map(|row| Dimension::of_kind(row.kind))
    }

    /// Sorts, merges equal kinds and drops zero exponents.
    fn normalized(mut parts: Vec<(BaseKind, i32)>) -> Dimension {
        parts.sort_by(|a, b| a.0.cmp(&b.0));
        let mut out: Vec<(BaseKind, i32)> = Vec::with_capacity(parts.len());
        for (k, e) in parts {
            match out.last_mut() {
                Some(last) if last.0 == k => last.1 = last.1.saturating_add(e),
                _ => out.push((k, e)),
            }
        }
        out.retain(|p| p.1 != 0);
        Dimension { parts: out }
    }

    /// The parts, sorted by kind.
    pub fn parts(&self) -> &[(BaseKind, i32)] {
        &self.parts
    }

    /// True for the dimension of a plain number.
    pub fn is_none(&self) -> bool {
        self.parts.is_empty()
    }

    /// True for exactly one base kind to the power 1.
    pub fn is_base(&self, kind: &BaseKind) -> bool {
        matches!(self.parts.as_slice(), [(k, 1)] if k == kind)
    }

    /// True for a temperature.
    pub fn is_temperature(&self) -> bool {
        self.is_base(&BaseKind::Temperature)
    }

    /// True for a temperature change.
    pub fn is_temperature_change(&self) -> bool {
        self.is_base(&BaseKind::TemperatureChange)
    }

    /// True when a temperature or a temperature change is part of it.
    pub fn involves_temperature(&self) -> bool {
        self.parts
            .iter()
            .any(|(k, _)| matches!(k, BaseKind::Temperature | BaseKind::TemperatureChange))
    }

    /// True when a calendar step is part of it.
    pub fn involves_calendar(&self) -> bool {
        self.parts
            .iter()
            .any(|(k, _)| matches!(k, BaseKind::CalendarStep))
    }

    /// The square root of the kind, every exponent halved: `Length` for
    /// `Area`. `None` when an exponent is odd.
    pub fn half(&self) -> Option<Dimension> {
        let mut out = Vec::with_capacity(self.parts.len());
        for (k, e) in &self.parts {
            if e % 2 != 0 {
                return None;
            }
            out.push((k.clone(), e / 2));
        }
        Some(Dimension::normalized(out))
    }

    /// The product, with every exponent checked against [`MAX_EXPONENT`].
    pub fn mul(&self, other: &Dimension) -> Result<Dimension, QuantityError> {
        self.combine(other, 1)
    }

    /// The quotient, checked as [`Dimension::mul`].
    pub fn div(&self, other: &Dimension) -> Result<Dimension, QuantityError> {
        self.combine(other, -1)
    }

    fn combine(&self, other: &Dimension, sign: i64) -> Result<Dimension, QuantityError> {
        let mut parts: Vec<(BaseKind, i64)> = self
            .parts
            .iter()
            .map(|(k, e)| (k.clone(), i64::from(*e)))
            .collect();
        for (k, e) in &other.parts {
            let e = i64::from(*e) * sign;
            match parts.iter_mut().find(|p| &p.0 == k) {
                Some(p) => p.1 += e,
                None => parts.push((k.clone(), e)),
            }
        }
        let mut out = Vec::with_capacity(parts.len());
        for (k, e) in parts {
            out.push((k, checked_exponent(e)?));
        }
        Ok(Dimension::normalized(out))
    }

    /// The dimension to the power `n`, checked as [`Dimension::mul`].
    pub fn pow(&self, n: i32) -> Result<Dimension, QuantityError> {
        let mut out = Vec::with_capacity(self.parts.len());
        for (k, e) in &self.parts {
            out.push((k.clone(), checked_exponent(i64::from(*e) * i64::from(n))?));
        }
        Ok(Dimension::normalized(out))
    }

    /// The name of a kind that has one: `Length`, `Speed`, `Money in USD`,
    /// `Quantity in apples`, `Quantity in months`, `Number` for no
    /// dimension.
    fn proper_name(&self) -> Option<String> {
        if self.is_none() {
            return Some(NUMBER_NAME.to_string());
        }
        if let [(kind, 1)] = self.parts.as_slice() {
            match kind {
                BaseKind::Currency(c) => return Some(format!("Money in {c}")),
                BaseKind::Declared(n) => return Some(format!("Quantity in {n}")),
                _ => {}
            }
        }
        KINDS
            .iter()
            .find(|row| Dimension::of_kind(row.kind) == *self)
            .map(|row| row.type_name.to_string())
    }

    /// How a message or a type writes this kind (output.md section 5): the
    /// name of a kind that has one (`Length`, `Speed`, `Money in USD`,
    /// `Quantity in apples`, `Quantity in months`), and otherwise
    /// `Quantity in` with the base unit: `Quantity in kg/m^3`.
    pub fn kind_name(&self) -> String {
        self.kind_name_shown(None)
    }

    /// As [`Dimension::kind_name`], but a kind with no name is written with
    /// `shown`, the unit of the value at hand, when there is one:
    /// `Quantity in USD/h`.
    pub fn kind_name_shown(&self, shown: Option<&CompoundUnit>) -> String {
        if let Some(name) = self.proper_name() {
            return name;
        }
        match shown {
            Some(unit) => format!("Quantity in {unit}"),
            None => format!("Quantity in {}", self.base_unit()),
        }
    }

    /// The base unit of the kind: each base kind with its base spelling, in
    /// the order of the parts. `sum` of an empty list of quantities gives 0
    /// in it (output.md section 2): `0 m`, `0 m/s`, `0 USD`.
    pub fn base_unit(&self) -> CompoundUnit {
        // A built kind whose base unit is one named unit: `J`, `W`, `Pa`.
        if let Some(unit) = KINDS
            .iter()
            .filter(|row| !row.built_from.is_empty())
            .find(|row| Dimension::of_kind(row.kind) == *self)
            .and_then(|row| CompoundUnit::builtin(row.base_unit))
        {
            return unit;
        }
        let atoms = self
            .parts
            .iter()
            .map(|(k, e)| Atom {
                spelling: Rc::from(k.base_spelling()),
                def: Rc::new(UnitDef {
                    kind: Dimension::base(k.clone()),
                    factor: Rat::one(),
                    offset: Rat::zero(),
                }),
                exp: *e,
            })
            .collect();
        CompoundUnit { atoms }
    }
}

fn kinds_error(
    left: (&Dimension, Option<&CompoundUnit>),
    right: (&Dimension, Option<&CompoundUnit>),
) -> QuantityError {
    Problem::KindMismatch {
        left: left.0.kind_name_shown(left.1),
        right: right.0.kind_name_shown(right.1),
        temperature: left.0.involves_temperature() || right.0.involves_temperature(),
    }
    .into()
}

type Side<'a> = (&'a Dimension, Option<&'a CompoundUnit>);

fn add_dims(l: Side<'_>, r: Side<'_>) -> Result<Dimension, QuantityError> {
    if l.0.is_temperature() && r.0.is_temperature_change() {
        return Ok(l.0.clone());
    }
    if l.0.is_temperature_change() && r.0.is_temperature() {
        return Ok(r.0.clone());
    }
    if l.0 != r.0 || l.0.is_temperature() {
        return Err(kinds_error(l, r));
    }
    Ok(l.0.clone())
}

fn sub_dims(l: Side<'_>, r: Side<'_>) -> Result<Dimension, QuantityError> {
    if l.0.is_temperature() && r.0.is_temperature() {
        return Ok(Dimension::base(BaseKind::TemperatureChange));
    }
    if l.0.is_temperature() && r.0.is_temperature_change() {
        return Ok(l.0.clone());
    }
    if l.0 != r.0 {
        return Err(kinds_error(l, r));
    }
    Ok(l.0.clone())
}

fn compare_dims(l: Side<'_>, r: Side<'_>) -> Result<(), QuantityError> {
    if l.0 != r.0 {
        return Err(kinds_error(l, r));
    }
    Ok(())
}

/// A temperature may not be multiplied or divided, except by a number: a
/// temperature times a number and a number times a temperature are both
/// accepted (units.md, implementation guide section 6.3a), a temperature
/// divided by a number too, but not a number divided by a temperature.
fn product_dims(l: Side<'_>, r: Side<'_>, divide: bool) -> Result<Dimension, QuantityError> {
    let lt = l.0.parts.iter().any(|p| p.0 == BaseKind::Temperature);
    let rt = r.0.parts.iter().any(|p| p.0 == BaseKind::Temperature);
    if (lt && !r.0.is_none()) || (rt && (divide || !l.0.is_none())) {
        return Err(kinds_error(l, r));
    }
    if divide { l.0.div(r.0) } else { l.0.mul(r.0) }
}

/// The dimension of `l + r` for the checker: temperature plus change is a
/// temperature, change plus change a change, any other mix of kinds, or a
/// temperature plus a temperature, `kind_mismatch`.
pub fn dim_add(l: &Dimension, r: &Dimension) -> Result<Dimension, QuantityError> {
    add_dims((l, None), (r, None))
}

/// The dimension of `l - r` for the checker: temperature minus temperature
/// is a change, temperature minus change a temperature.
pub fn dim_sub(l: &Dimension, r: &Dimension) -> Result<Dimension, QuantityError> {
    sub_dims((l, None), (r, None))
}

/// Whether `l` and `r` can be compared, or are equal kinds for `=`.
pub fn dim_compare(l: &Dimension, r: &Dimension) -> Result<(), QuantityError> {
    compare_dims((l, None), (r, None))
}

/// The dimension of `l * r`; give [`Dimension::none`] for a plain number.
/// An empty result is a plain number. A temperature times anything but a
/// number is `kind_mismatch`; whether a temperature times a number is in
/// `K` is known only when the program runs.
pub fn dim_mul(l: &Dimension, r: &Dimension) -> Result<Dimension, QuantityError> {
    product_dims((l, None), (r, None), false)
}

/// The dimension of `l / r`, as [`dim_mul`]. A number divided by a
/// temperature is `kind_mismatch`.
pub fn dim_div(l: &Dimension, r: &Dimension) -> Result<Dimension, QuantityError> {
    product_dims((l, None), (r, None), true)
}

/// The dimension of `q^n` for a literal whole `n`. A temperature takes only
/// the power 1, and the power 0 gives a plain number.
pub fn dim_pow(d: &Dimension, n: i64) -> Result<Dimension, QuantityError> {
    let n32 = checked_exponent(n)?;
    if d.is_temperature() && n != 1 {
        return Err(kinds_error((d, None), (d, None)));
    }
    d.pow(n32)
}

/// Whether a quantity of `from` can be converted with `in` to `to`.
pub fn dim_convert(from: &Dimension, to: &Dimension) -> Result<(), QuantityError> {
    convert_dims((from, None), (to, None))
}

fn convert_dims(from: Side<'_>, to: Side<'_>) -> Result<(), QuantityError> {
    if from.0 == to.0 && !from.0.is_none() {
        return Ok(());
    }
    Err(Problem::CannotConvert {
        from: from.0.kind_name_shown(from.1),
        to: to.0.kind_name_shown(to.1),
        calendar: from.0.involves_calendar() || to.0.involves_calendar(),
    }
    .into())
}

/// The dimension of `l div r` and `l mod r` on quantities: one kind, and
/// not a temperature. `div` gives a whole number, `mod` a quantity of `l`.
pub fn dim_div_mod(l: &Dimension, r: &Dimension) -> Result<Dimension, QuantityError> {
    div_mod_dims((l, None), (r, None))
}

fn div_mod_dims(l: Side<'_>, r: Side<'_>) -> Result<Dimension, QuantityError> {
    if l.0 != r.0 || l.0.is_temperature() {
        return Err(kinds_error(l, r));
    }
    Ok(l.0.clone())
}

// ---------------------------------------------------------------------------
// Units
// ---------------------------------------------------------------------------

/// What one named unit is: its kind, the factor to the base unit of the
/// kind, and for a temperature scale the offset (a reading `x` is
/// `x * factor + offset` in the base unit).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct UnitDef {
    kind: Dimension,
    factor: Rat,
    offset: Rat,
}

impl UnitDef {
    fn is_temperature(&self) -> bool {
        self.kind.is_temperature()
    }
}

/// One named unit with an exponent, as a quantity shows it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Atom {
    spelling: Rc<str>,
    def: Rc<UnitDef>,
    exp: i32,
}

/// The unit a quantity is shown in: atoms in order of first appearance, no
/// two of one kind, no exponent zero, and a temperature scale only alone
/// with exponent 1. Two compound units are equal when they are written the
/// same.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CompoundUnit {
    atoms: Vec<Atom>,
}

fn ratio(r: Ratio) -> Rat {
    Rat::new(Int::from_u64(r.num), Int::from_u64(r.den)).unwrap_or_else(|_| Rat::zero())
}

/// `r^e` for a positive `r` and `|e| <= MAX_EXPONENT`, by repeated squaring.
fn pow_i32(r: &Rat, e: i32) -> Rat {
    let mut result = Rat::one();
    let mut base = r.clone();
    let mut n = e.unsigned_abs();
    while n > 0 {
        if n & 1 == 1 {
            result = &result * &base;
        }
        n >>= 1;
        if n > 0 {
            base = &base * &base;
        }
    }
    if e < 0 {
        result.recip().unwrap_or_else(|_| Rat::zero())
    } else {
        result
    }
}

fn builtin_def(spelling: &str) -> Option<UnitDef> {
    if let Some(row) = super::unit_table::unit(spelling) {
        return Some(UnitDef {
            kind: Dimension::of_kind(row.kind),
            factor: ratio(row.factor),
            offset: ratio(row.offset),
        });
    }
    CURRENCIES.contains(&spelling).then(|| UnitDef {
        kind: Dimension::base(BaseKind::Currency(Rc::from(spelling))),
        factor: Rat::one(),
        offset: Rat::zero(),
    })
}

/// Merges `right` (exponents times `sign`) into `left`: an atom of a kind
/// already present merges into it, converted, and the returned factor is
/// what the magnitude is multiplied by; other atoms are appended. Atoms
/// that reach exponent zero are dropped at the end, so a later atom of the
/// same kind still merges into the one seen first.
fn merge_atoms(
    left: &[Atom],
    right: &[Atom],
    sign: i64,
) -> Result<(Vec<Atom>, Rat), QuantityError> {
    let mut atoms: Vec<Atom> = left.to_vec();
    let mut scale = Rat::one();
    for a in right {
        let e = i64::from(a.exp) * sign;
        match atoms.iter_mut().find(|t| t.def.kind == a.def.kind) {
            Some(t) => {
                if t.def.factor != a.def.factor {
                    let ratio = a.def.factor.checked_div(&t.def.factor).unwrap_or_default();
                    scale = &scale * &pow_i32(&ratio, checked_exponent(e)?);
                }
                t.exp = checked_exponent(i64::from(t.exp) + e)?;
            }
            None => atoms.push(Atom {
                exp: checked_exponent(e)?,
                ..a.clone()
            }),
        }
    }
    atoms.retain(|t| t.exp != 0);
    Ok((atoms, scale))
}

impl CompoundUnit {
    /// The built-in unit with this spelling alone, a currency included:
    /// `days`, `s`, `USD`.
    pub fn builtin(spelling: &str) -> Option<CompoundUnit> {
        let def = builtin_def(spelling)?;
        Some(CompoundUnit {
            atoms: vec![Atom {
                spelling: Rc::from(spelling),
                def: Rc::new(def),
                exp: 1,
            }],
        })
    }

    /// The dimension.
    pub fn dimension(&self) -> Result<Dimension, QuantityError> {
        let mut d = Dimension::none();
        for a in &self.atoms {
            d = d.mul(&a.def.kind.pow(a.exp)?)?;
        }
        Ok(d)
    }

    /// One of this unit is this many base units (offset aside).
    pub fn factor(&self) -> Rat {
        self.atoms
            .iter()
            .fold(Rat::one(), |acc, a| &acc * &pow_i32(&a.def.factor, a.exp))
    }

    /// The offset of a temperature scale, zero for every other unit.
    fn offset(&self) -> Rat {
        match self.atoms.as_slice() {
            [a] => a.def.offset.clone(),
            _ => Rat::zero(),
        }
    }

    /// True for a scale with an offset, `degC` or `degF`: a quantity in it
    /// takes no exact constant (units.md section 7).
    pub fn has_offset(&self) -> bool {
        !self.offset().is_zero()
    }

    /// True for a temperature scale.
    pub fn is_temperature(&self) -> bool {
        matches!(self.atoms.as_slice(), [a] if a.def.is_temperature())
    }

    /// True for a temperature scale without offset: `K`.
    fn is_absolute_temperature(&self) -> bool {
        matches!(self.atoms.as_slice(), [a] if a.def.is_temperature() && a.def.offset.is_zero())
    }

    /// The unit with every exponent halved: `m` for `m^2`. `None` when an
    /// exponent is odd.
    pub fn half(&self) -> Option<CompoundUnit> {
        let mut atoms = Vec::with_capacity(self.atoms.len());
        for a in &self.atoms {
            if a.exp % 2 != 0 {
                return None;
            }
            atoms.push(Atom {
                exp: a.exp / 2,
                ..a.clone()
            });
        }
        Some(CompoundUnit { atoms })
    }

    /// True when there are no atoms.
    pub fn is_empty(&self) -> bool {
        self.atoms.is_empty()
    }

    /// The number of atoms: `km/h` has two. The memory of a quantity is
    /// charged per atom (implementation guide section 6.5).
    pub fn atom_count(&self) -> usize {
        self.atoms.len()
    }

    /// The temperature change unit of a temperature scale: `delta_degC` for
    /// `degC` or `celsius`.
    fn change_unit(&self) -> Option<CompoundUnit> {
        let [a] = self.atoms.as_slice() else {
            return None;
        };
        let row = UNITS.iter().find(|row| {
            row.kind == Kind::Temperature
                && ratio(row.factor) == a.def.factor
                && ratio(row.offset) == a.def.offset
        })?;
        let symbol = row.symbol?;
        CompoundUnit::builtin(&format!("delta_{symbol}"))
    }
}

impl fmt::Display for CompoundUnit {
    /// output.md section 2: positive exponents first, joined by `*`, then
    /// each negative one after a `/`; if every exponent is negative, the
    /// first is written with its sign.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let positives: Vec<&Atom> = self.atoms.iter().filter(|a| a.exp > 0).collect();
        let negatives: Vec<&Atom> = self.atoms.iter().filter(|a| a.exp < 0).collect();
        let mut rest = negatives.as_slice();
        if positives.is_empty()
            && let Some((first, others)) = negatives.split_first()
        {
            write!(f, "{}^{}", first.spelling, first.exp)?;
            rest = others;
        }
        for (i, a) in positives.iter().enumerate() {
            if i > 0 {
                f.write_str("*")?;
            }
            f.write_str(&a.spelling)?;
            if a.exp != 1 {
                write!(f, "^{}", a.exp)?;
            }
        }
        for a in rest {
            write!(f, "/{}", a.spelling)?;
            if a.exp != -1 {
                write!(f, "^{}", a.exp.unsigned_abs())?;
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

/// Where a unit spelling comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Builtin,
    Host,
    /// Declared by the program, at this byte of its text; the line is
    /// counted only for an error, so that declaring is not a scan of the text.
    Program {
        at: u32,
    },
}

#[derive(Clone, Debug)]
struct Entry {
    def: Rc<UnitDef>,
    origin: Origin,
}

/// Who declares a unit with [`UnitRegistry::declare`].
#[derive(Clone, Copy, Debug)]
pub enum DeclaredBy<'a> {
    /// The host, with `Session::declare_unit`.
    Host,
    /// The program, with a `unit` statement in `source`.
    Program {
        /// The program text, for the line of an earlier declaration.
        source: &'a str,
    },
}

/// Every known unit spelling: the built-in table, then the host's units,
/// then the program's own `unit` statements.
#[derive(Clone, Debug)]
pub struct UnitRegistry {
    defs: BTreeMap<Rc<str>, Entry>,
    /// The spellings declared by the host and the program, in order.
    declared: Vec<Rc<str>>,
}

impl Default for UnitRegistry {
    fn default() -> UnitRegistry {
        UnitRegistry::new()
    }
}

/// True for three capital ASCII letters, the form of a currency code.
fn looks_like_currency(s: &str) -> bool {
    s.len() == 3 && s.bytes().all(|b| b.is_ascii_uppercase())
}

impl UnitRegistry {
    /// The built-in units and currencies.
    pub fn new() -> UnitRegistry {
        let mut defs = BTreeMap::new();
        let spellings = UNITS
            .iter()
            .flat_map(|u| u.symbol.into_iter().chain(u.words.iter().copied()))
            .chain(CURRENCIES.iter().copied());
        for s in spellings {
            if let Some(def) = builtin_def(s) {
                defs.insert(
                    Rc::from(s),
                    Entry {
                        def: Rc::new(def),
                        origin: Origin::Builtin,
                    },
                );
            }
        }
        UnitRegistry {
            defs,
            declared: Vec::new(),
        }
    }

    /// The spellings the parser needs: the built-in units and currencies in
    /// table order, then those the host and the program declared, and the
    /// rejected names of units.md section 8 with their hints.
    pub fn unit_names(&self) -> UnitNames {
        let mut names = UnitNames::new();
        for u in UNITS {
            for s in u.symbol.into_iter().chain(u.words.iter().copied()) {
                names.add(s);
            }
        }
        for s in CURRENCIES {
            names.add(s);
        }
        for s in &self.declared {
            names.add(s);
        }
        for r in REJECTED {
            for s in r.spellings {
                names.reject(s, r.hint);
            }
        }
        names
    }

    /// Whether `spelling` is a known unit.
    pub fn is_known(&self, spelling: &str) -> bool {
        self.defs.contains_key(spelling)
    }

    /// The spellings the host and the program declared, in order.
    pub fn declared(&self) -> impl Iterator<Item = &str> {
        self.declared.iter().map(|s| &**s)
    }

    /// The kind of money `Money in code` names, when `code` is a unit whose
    /// kind is a currency.
    pub fn money(&self, code: &str) -> Option<Dimension> {
        let entry = self.defs.get(code)?;
        match entry.def.kind.parts() {
            [(BaseKind::Currency(_), 1)] => Some(entry.def.kind.clone()),
            _ => None,
        }
    }

    /// Adds the spellings of a `unit` statement (grammar.md section 3,
    /// units.md section 7). Without a definition the spellings start a kind
    /// of their own; with one, `dozen = 12 apples`, they are that many of
    /// the unit on the right, which must be known already. Re-declaring a
    /// currency the runtime already knows, alone and without a definition,
    /// changes nothing. Errors: `reserved_name`, `name_taken` (`… is built
    /// in` for a built-in or host spelling), `invalid_argument` for a factor
    /// that is not positive, `number_too_large`, and the errors of
    /// [`UnitRegistry::resolve`]. A definition in a temperature scale is
    /// `kind_mismatch`: a scale with an offset cannot be defined by a
    /// factor.
    pub fn declare(
        &mut self,
        decl: &UnitDecl,
        by: DeclaredBy<'_>,
        digit_limit: u64,
    ) -> Result<(), QuantityError> {
        for s in &decl.spellings {
            if word_class(&s.name).is_some() {
                return Err(QuantityError::at(
                    Problem::ReservedName {
                        spelling: s.name.to_string(),
                    },
                    s.span,
                ));
            }
        }
        // A currency the runtime knows, declared again alone: nothing changes.
        if let [only] = decl.spellings.as_slice()
            && decl.definition.is_none()
            && let Some(entry) = self.defs.get(&only.name)
            && matches!(entry.def.kind.parts(), [(BaseKind::Currency(c), 1)] if *c == only.name)
            && !matches!(entry.origin, Origin::Program { .. })
        {
            return Ok(());
        }
        for (i, s) in decl.spellings.iter().enumerate() {
            let earlier = self.defs.get(&s.name).map(|e| e.origin).or_else(|| {
                decl.spellings
                    .get(..i)
                    .and_then(|before| before.iter().find(|b| b.name == s.name))
                    .map(|b| program_origin(by, b.span))
            });
            if let Some(origin) = earlier {
                let line = match (origin, by) {
                    (Origin::Program { at }, DeclaredBy::Program { source }) => {
                        Some(line_column(source, at).0)
                    }
                    _ => None,
                };
                return Err(QuantityError::at(
                    Problem::NameTaken {
                        spelling: s.name.to_string(),
                        line,
                    },
                    s.span,
                ));
            }
        }
        let def = match &decl.definition {
            None => {
                let first = decl.spellings.first().map(|s| s.name.clone());
                let last = decl.spellings.last().map(|s| s.name.clone());
                let (Some(first), Some(last)) = (first, last) else {
                    return Ok(());
                };
                let kind = if looks_like_currency(&first) {
                    BaseKind::Currency(first)
                } else {
                    BaseKind::Declared(last)
                };
                UnitDef {
                    kind: Dimension::base(kind),
                    factor: Rat::one(),
                    offset: Rat::zero(),
                }
            }
            Some((number, unit)) => {
                let bad_factor = || {
                    QuantityError::at(
                        Problem::InvalidArgument {
                            what: UNIT_FACTOR.to_string(),
                            needs: POSITIVE.to_string(),
                            found: number.kind.to_string(),
                        },
                        number.span,
                    )
                };
                let n = match Rat::parse_literal(&number.kind, digit_limit) {
                    Ok(n) => n,
                    Err(NumError::TooLarge) => {
                        return Err(QuantityError::at(
                            Problem::TooLarge { limit: digit_limit },
                            number.span,
                        ));
                    }
                    Err(_) => return Err(bad_factor()),
                };
                if n.signum() <= 0 {
                    return Err(bad_factor());
                }
                let (shown, scale) = self.resolve(unit)?;
                if shown.is_temperature() {
                    let kind = Dimension::base(BaseKind::Temperature);
                    return Err(QuantityError::at(
                        Problem::KindMismatch {
                            left: kind.kind_name(),
                            right: NUMBER_NAME.to_string(),
                            temperature: true,
                        },
                        unit.span,
                    ));
                }
                UnitDef {
                    kind: shown.dimension()?,
                    factor: &(&n * &scale) * &shown.factor(),
                    offset: Rat::zero(),
                }
            }
        };
        let def = Rc::new(def);
        for s in &decl.spellings {
            let origin = program_origin(by, s.span);
            self.defs.insert(
                s.name.clone(),
                Entry {
                    def: def.clone(),
                    origin,
                },
            );
            self.declared.push(s.name.clone());
        }
        Ok(())
    }

    /// The unit a unit expression names, and the factor a number written
    /// before it is multiplied by: 1 unless two atoms of one kind merged,
    /// as in `m*cm`. Errors: `unknown_unit`; `invalid_argument` for an
    /// exponent of zero or one larger than [`MAX_EXPONENT`]; `kind_mismatch`
    /// with the temperature hint for a temperature scale in a compound unit
    /// or with an exponent.
    pub fn resolve(&self, expr: &UnitExpr) -> Result<(CompoundUnit, Rat), QuantityError> {
        let terms = &expr.kind;
        let all: Vec<(UnitOp, &UnitTerm)> = std::iter::once((UnitOp::Mul, &terms.first))
            .chain(terms.rest.iter().map(|(op, t)| (*op, t)))
            .collect();
        let mut atoms: Vec<Atom> = Vec::with_capacity(all.len());
        for &(op, term) in &all {
            let entry = self.defs.get(&term.name.name).ok_or_else(|| {
                QuantityError::at(
                    Problem::UnknownUnit {
                        spelling: term.name.name.to_string(),
                    },
                    term.name.span,
                )
            })?;
            let mut exp: i64 = 1;
            if let Some(e) = &term.exponent {
                let written = format!(
                    "{}{}",
                    if e.kind.negative { "-" } else { "" },
                    e.kind.digits
                );
                let digits = e.kind.digits.trim_start_matches('0');
                let value: i64 = if digits.len() > 6 || !digits.bytes().all(|b| b.is_ascii_digit())
                {
                    i64::MAX
                } else {
                    digits
                        .bytes()
                        .fold(0, |acc, b| acc * 10 + i64::from(b - b'0'))
                };
                if value == 0 {
                    return Err(QuantityError::at(
                        Problem::InvalidArgument {
                            what: UNIT_EXPONENT.to_string(),
                            needs: NOT_ZERO.to_string(),
                            found: written,
                        },
                        e.span,
                    ));
                }
                if value > i64::from(MAX_EXPONENT) {
                    return Err(QuantityError::at(
                        Problem::InvalidArgument {
                            what: UNIT_EXPONENT.to_string(),
                            needs: EXPONENT_RANGE.to_string(),
                            found: written,
                        },
                        e.span,
                    ));
                }
                exp = if e.kind.negative { -value } else { value };
            }
            if op == UnitOp::Div {
                exp = -exp;
            }
            atoms.push(Atom {
                spelling: term.name.name.clone(),
                def: entry.def.clone(),
                exp: checked_exponent(exp)?,
            });
        }
        // A temperature scale stands alone with exponent 1.
        if let Some(pos) = atoms.iter().position(|a| a.def.is_temperature())
            && (atoms.len() > 1 || atoms.first().is_some_and(|a| a.exp != 1))
        {
            let temp = atoms
                .get(pos)
                .map(|a| a.def.kind.clone())
                .unwrap_or_default();
            let other = atoms
                .iter()
                .enumerate()
                .find(|(i, _)| *i != pos)
                .map_or_else(|| temp.clone(), |(_, a)| a.def.kind.clone());
            let span = all.get(pos).map_or(expr.span, |(_, t)| t.name.span);
            let (left, right) = if pos == 0 {
                (temp, other)
            } else {
                (other, temp)
            };
            return Err(QuantityError::at(
                Problem::KindMismatch {
                    left: left.kind_name(),
                    right: right.kind_name(),
                    temperature: true,
                },
                span,
            ));
        }
        let (atoms, scale) = merge_atoms(&[], &atoms, 1)?;
        let unit = CompoundUnit { atoms };
        unit.dimension().map_err(|mut e| {
            e.at = e.at.or(Some(expr.span));
            e
        })?;
        Ok((unit, scale))
    }
}

fn program_origin(by: DeclaredBy<'_>, span: Span) -> Origin {
    match by {
        DeclaredBy::Host => Origin::Host,
        DeclaredBy::Program { .. } => Origin::Program { at: span.start },
    }
}

// ---------------------------------------------------------------------------
// Quantities
// ---------------------------------------------------------------------------

/// An exact magnitude and the unit it is shown in. Its size in base units
/// and its dimension are kept beside it. Equality, order and hash are by
/// size in base units, then by dimension: `1 km = 1000 m`.
#[derive(Clone, Debug)]
pub struct Quantity {
    value: Rat,
    unit: CompoundUnit,
    dim: Dimension,
    base: Rat,
}

/// The result of an operation that may cancel every unit: a quantity, or a
/// plain number when no dimension is left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Measure {
    /// A quantity.
    Quantity(Quantity),
    /// A plain number: `10 km / 2 km` is `5`.
    Number(Rat),
}

impl PartialEq for Quantity {
    fn eq(&self, other: &Quantity) -> bool {
        self.base == other.base && self.dim == other.dim
    }
}

impl Eq for Quantity {}

impl PartialOrd for Quantity {
    fn partial_cmp(&self, other: &Quantity) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Quantity {
    /// By size in base units, then by dimension, so the order is total.
    fn cmp(&self, other: &Quantity) -> Ordering {
        self.base
            .cmp(&other.base)
            .then_with(|| self.dim.cmp(&other.dim))
    }
}

impl std::hash::Hash for Quantity {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.base.hash(state);
        self.dim.hash(state);
    }
}

impl fmt::Display for Quantity {
    /// output.md section 2: `3.2 km`, `80 km/h`, `(1 km) / 3`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = self.value.to_text();
        match n.split_once('/') {
            Some((num, den)) => write!(f, "({num} {}) / {den}", self.unit),
            None => write!(f, "{n} {}", self.unit),
        }
    }
}

impl Quantity {
    /// A quantity of `value` in `unit`; a plain number when the unit has no
    /// dimension, as `L/m^3`.
    pub fn measure(value: Rat, unit: CompoundUnit) -> Result<Measure, QuantityError> {
        let dim = unit.dimension()?;
        if dim.is_none() {
            return Ok(Measure::Number(&value * &unit.factor()));
        }
        let base = &(&value * &unit.factor()) + &unit.offset();
        Ok(Measure::Quantity(Quantity {
            value,
            unit,
            dim,
            base,
        }))
    }

    /// A literal: the number written before a unit expression, with the
    /// unit and scale [`UnitRegistry::resolve`] gave.
    pub fn literal(number: &Rat, unit: (CompoundUnit, Rat)) -> Result<Measure, QuantityError> {
        Quantity::measure(number * &unit.1, unit.0)
    }

    /// A quantity of `value` in `unit`, which has a dimension: `45 days`.
    /// A unit with no dimension is `kind_mismatch`.
    pub fn of(value: Rat, unit: CompoundUnit) -> Result<Quantity, QuantityError> {
        match Quantity::measure(value, unit)? {
            Measure::Quantity(q) => Ok(q),
            Measure::Number(n) => Err(Problem::KindMismatch {
                left: NUMBER_NAME.to_string(),
                right: n.to_text(),
                temperature: false,
            }
            .into()),
        }
    }

    /// The number as shown, in [`Quantity::unit`].
    pub fn value(&self) -> &Rat {
        &self.value
    }

    /// The unit it is shown in.
    pub fn unit(&self) -> &CompoundUnit {
        &self.unit
    }

    /// The dimension.
    pub fn dimension(&self) -> &Dimension {
        &self.dim
    }

    /// The size in the base units of the kind; for a temperature, in `K`.
    pub fn base_value(&self) -> &Rat {
        &self.base
    }

    /// How a message names its kind: `Length`, `Quantity in USD/h`.
    pub fn kind_name(&self) -> String {
        self.dim.kind_name_shown(Some(&self.unit))
    }

    fn side(&self) -> Side<'_> {
        (&self.dim, Some(&self.unit))
    }

    /// The number this quantity is in `unit`, of the same dimension.
    fn value_in(&self, unit: &CompoundUnit) -> Rat {
        (&self.base - &unit.offset())
            .checked_div(&unit.factor())
            .unwrap_or_default()
    }

    /// `self + rhs`, in the unit of `self`. A temperature plus a change is a
    /// temperature, and so is a change plus a temperature (in the
    /// temperature's scale).
    pub fn add(&self, rhs: &Quantity) -> Result<Quantity, QuantityError> {
        add_dims(self.side(), rhs.side())?;
        if self.dim.is_temperature() && rhs.dim.is_temperature_change() {
            let step = rhs
                .base
                .checked_div(&self.unit.factor())
                .unwrap_or_default();
            return Quantity::of(&self.value + &step, self.unit.clone());
        }
        if self.dim.is_temperature_change() && rhs.dim.is_temperature() {
            return rhs.add(self);
        }
        Quantity::of(&self.value + &rhs.value_in(&self.unit), self.unit.clone())
    }

    /// `self - rhs`, in the unit of `self`. A temperature minus a
    /// temperature is a change in the first operand's scale.
    pub fn sub(&self, rhs: &Quantity) -> Result<Quantity, QuantityError> {
        sub_dims(self.side(), rhs.side())?;
        if self.dim.is_temperature() && rhs.dim.is_temperature() {
            let unit = self
                .unit
                .change_unit()
                .ok_or_else(|| kinds_error(self.side(), rhs.side()))?;
            return Quantity::of(&self.value - &rhs.value_in(&self.unit), unit);
        }
        if self.dim.is_temperature() && rhs.dim.is_temperature_change() {
            let step = rhs
                .base
                .checked_div(&self.unit.factor())
                .unwrap_or_default();
            return Quantity::of(&self.value - &step, self.unit.clone());
        }
        Quantity::of(&self.value - &rhs.value_in(&self.unit), self.unit.clone())
    }

    /// The order of `self` and `rhs`, quantities of one kind.
    pub fn compare(&self, rhs: &Quantity) -> Result<Ordering, QuantityError> {
        compare_dims(self.side(), rhs.side())?;
        Ok(self.base.cmp(&rhs.base))
    }

    /// `self * rhs` with the unit algebra of units.md section 2.
    pub fn mul(&self, rhs: &Quantity) -> Result<Measure, QuantityError> {
        product_dims(self.side(), rhs.side(), false)?;
        let (atoms, scale) = merge_atoms(&self.unit.atoms, &rhs.unit.atoms, 1)?;
        let value = &(&self.value * &rhs.value) * &scale;
        Quantity::measure(value, CompoundUnit { atoms })
    }

    /// `self / rhs` with the unit algebra of units.md section 2.
    pub fn div(&self, rhs: &Quantity) -> Result<Measure, QuantityError> {
        product_dims(self.side(), rhs.side(), true)?;
        if rhs.value.is_zero() {
            return Err(Problem::DivisionByZero.into());
        }
        let (atoms, scale) = merge_atoms(&self.unit.atoms, &rhs.unit.atoms, -1)?;
        let value = &self.value.checked_div(&rhs.value).unwrap_or_default() * &scale;
        Quantity::measure(value, CompoundUnit { atoms })
    }

    fn scale_check(&self, number_first: bool) -> Result<(), QuantityError> {
        if self.dim.is_temperature() && !self.unit.is_absolute_temperature() {
            let number = Dimension::none();
            let (l, r) = if number_first {
                ((&number, None), self.side())
            } else {
                (self.side(), (&number, None))
            };
            return Err(kinds_error(l, r));
        }
        Ok(())
    }

    /// `self * n`. A temperature only in `K`.
    pub fn mul_number(&self, n: &Rat) -> Result<Quantity, QuantityError> {
        self.scale_check(false)?;
        Quantity::of(&self.value * n, self.unit.clone())
    }

    /// `n * q`: the same result as `q * n` ([`Quantity::mul_number`]), so a
    /// temperature in `K` is accepted in either order; an error names the
    /// number first, as it is written.
    pub fn number_mul(n: &Rat, q: &Quantity) -> Result<Quantity, QuantityError> {
        q.scale_check(true)?;
        Quantity::of(n * &q.value, q.unit.clone())
    }

    /// `self / n`. A temperature only in `K`.
    pub fn div_number(&self, n: &Rat) -> Result<Quantity, QuantityError> {
        self.scale_check(false)?;
        let value = self
            .value
            .checked_div(n)
            .map_err(|_| QuantityError::from(Problem::DivisionByZero))?;
        Quantity::of(value, self.unit.clone())
    }

    /// `n / self`: every exponent changes sign, `6 / 3 s` is `2 s^-1`. Never
    /// a temperature.
    pub fn number_div(n: &Rat, q: &Quantity) -> Result<Quantity, QuantityError> {
        product_dims((&Dimension::none(), None), q.side(), true)?;
        let value = n
            .checked_div(&q.value)
            .map_err(|_| QuantityError::from(Problem::DivisionByZero))?;
        let (atoms, _) = merge_atoms(&[], &q.unit.atoms, -1)?;
        Quantity::of(value, CompoundUnit { atoms })
    }

    /// `self^n` for a whole `n`: `(2 m)^2` is `4 m^2`, and the power 0 is
    /// the number 1. A temperature takes only the power 1.
    pub fn pow(&self, n: &Rat, digit_limit: u64) -> Result<Measure, QuantityError> {
        let Some(whole) = n.to_int() else {
            return Err(Problem::NotWhole {
                what: QUANTITY_POWER.to_string(),
                found: n.to_text(),
            }
            .into());
        };
        let e = whole
            .to_i64()
            .map_or_else(|| Err(exponent_too_large(i64::MAX)), checked_exponent)?;
        if self.dim.is_temperature() && e != 1 {
            return Err(kinds_error(self.side(), self.side()));
        }
        let value = self
            .value
            .pow(n, digit_limit)
            .map_err(|err| num_error(err, digit_limit))?;
        let mut atoms = Vec::with_capacity(self.unit.atoms.len());
        for a in &self.unit.atoms {
            atoms.push(Atom {
                exp: checked_exponent(i64::from(a.exp) * i64::from(e))?,
                ..a.clone()
            });
        }
        atoms.retain(|a| a.exp != 0);
        Quantity::measure(value, CompoundUnit { atoms })
    }

    /// `-self`, in the same unit; a temperature reading too.
    pub fn neg(&self) -> Quantity {
        self.with_value(self.value.neg())
    }

    /// `abs(self)`, in the same unit; a temperature reading too.
    pub fn abs(&self) -> Quantity {
        self.with_value(self.value.abs())
    }

    /// `-self` as a program writes it: a temperature only in `K`, since a
    /// reading in `degC` or `degF` reflected around its scale's zero means
    /// nothing (units.md section 7). The error names the number first, as
    /// `-1 * t` would.
    pub fn checked_neg(&self) -> Result<Quantity, QuantityError> {
        self.scale_check(true)?;
        Ok(self.neg())
    }

    /// `abs(self)` as a program writes it: a temperature only in `K`, as
    /// [`Quantity::checked_neg`].
    pub fn checked_abs(&self) -> Result<Quantity, QuantityError> {
        self.scale_check(false)?;
        Ok(self.abs())
    }

    fn with_value(&self, value: Rat) -> Quantity {
        let base = &(&value * &self.unit.factor()) + &self.unit.offset();
        Quantity {
            value,
            unit: self.unit.clone(),
            dim: self.dim.clone(),
            base,
        }
    }

    /// `self div rhs`, quantities of one kind: `7 m div 2 m` is `3`.
    pub fn div_floor(&self, rhs: &Quantity) -> Result<Int, QuantityError> {
        div_mod_dims(self.side(), rhs.side())?;
        self.base
            .div_floor(&rhs.base)
            .map_err(|_| Problem::DivisionByZero.into())
    }

    /// `self mod rhs`, in the unit of `self`: `7 m mod 2 m` is `1 m`.
    pub fn mod_floor(&self, rhs: &Quantity) -> Result<Quantity, QuantityError> {
        div_mod_dims(self.side(), rhs.side())?;
        let value = self
            .value
            .mod_floor(&rhs.value_in(&self.unit))
            .map_err(|_| QuantityError::from(Problem::DivisionByZero))?;
        Quantity::of(value, self.unit.clone())
    }

    /// `self in unit`: the same size shown in `unit`, temperatures with
    /// their offsets. Another kind is `cannot_convert`, with the
    /// calendar-step hint when a calendar step is involved.
    pub fn convert(&self, unit: &CompoundUnit) -> Result<Quantity, QuantityError> {
        let to = unit.dimension()?;
        convert_dims(self.side(), (&to, Some(unit)))?;
        Quantity::of(self.value_in(unit), unit.clone())
    }
}

#[cfg(test)]
#[path = "unit_tests.rs"]
mod tests;

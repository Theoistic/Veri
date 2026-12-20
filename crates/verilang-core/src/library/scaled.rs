//! Quantities whose number is an exact constant: `pi * 9 m^2`,
//! `sqrt(2) * 3 m` (units.md section 1; output.md section 2, "Quantities and
//! units").
//!
//! A [`Scaled`] is a constant factor times an ordinary [`Quantity`], split
//! canonically: the number is split into a positive rational content, which
//! goes into the quantity, and a factor with no rational content left, which
//! carries the sign. So equal values built in different ways have one form,
//! and a value whose constant cancels is an ordinary quantity again.
//!
//! The factor is an exact root (`Value::Exact`) or a formula with no symbol
//! but `pi` (`Value::Formula`), kept in its simplified form. A quantity in a
//! scale with an offset (`degC`, `degF`) takes no constant.
//!
//! Every operation here goes through the formula code, which charges the
//! budget per node visited; the caller charges the value built.

use std::cmp::Ordering;
use std::fmt;
use std::rc::Rc;

use crate::budget::Budget;
use crate::formula::{self, ExactValue, Formula, FormulaError, Kind};
use crate::num::Rat;
use crate::value::{FormulaValue, Value, as_formula, exact_text};

use super::unit::{CompoundUnit, Dimension, Measure, Quantity, QuantityError};

/// A constant factor times an ordinary quantity (see the module
/// documentation).
#[derive(Clone, Debug)]
pub struct Scaled {
    /// An exact root or a formula with no symbol but `pi`, with no rational
    /// content left; it carries the sign.
    factor: Value,
    /// The rational part, above zero, never in a scale with an offset.
    amount: Quantity,
    /// The size in base units, when the factor is an exact root: then the
    /// value compares exactly with ordinary quantities.
    exact: Option<ExactValue>,
}

/// Why an operation on quantities with constants has no result.
#[derive(Clone, Debug)]
pub enum ScaledError {
    /// An error of the exact arithmetic.
    Formula(FormulaError),
    /// An error of the unit rules.
    Quantity(QuantityError),
    /// A constant in a scale with an offset, or where only a fraction can
    /// be used: `no_exact_root`, `the number of a quantity must be an exact
    /// fraction`.
    Fraction,
}

impl From<FormulaError> for ScaledError {
    fn from(e: FormulaError) -> ScaledError {
        ScaledError::Formula(e)
    }
}

impl From<QuantityError> for ScaledError {
    fn from(e: QuantityError) -> ScaledError {
        ScaledError::Quantity(e)
    }
}

impl Scaled {
    /// The constant factor: an exact root or a formula.
    pub fn factor(&self) -> &Value {
        &self.factor
    }

    /// The rational part: a quantity above zero.
    pub fn amount(&self) -> &Quantity {
        &self.amount
    }

    /// The unit it is shown in.
    pub fn unit(&self) -> &CompoundUnit {
        self.amount.unit()
    }

    /// The dimension.
    pub fn dimension(&self) -> &Dimension {
        self.amount.dimension()
    }

    /// How a message names its kind, as for an ordinary quantity.
    pub fn kind_name(&self) -> String {
        self.amount.kind_name()
    }

    /// The size in base units when the factor is an exact root.
    pub fn exact_base(&self) -> Option<&ExactValue> {
        self.exact.as_ref()
    }

    /// The factor as printed: an exact root or a formula as it prints, in
    /// brackets when it is a sum.
    pub fn factor_text(&self) -> String {
        let (text, sum) = match &self.factor {
            Value::Exact(x) => (exact_text(x), !x.rational_part().is_zero()),
            Value::Formula(f) => (
                f.text().to_string(),
                matches!(f.formula().kind(), Kind::Add(..) | Kind::Sub(..)),
            ),
            other => (format!("{other:?}"), false),
        };
        if sum { format!("({text})") } else { text }
    }

    /// The factor as a formula.
    pub fn factor_formula(&self) -> Formula {
        as_formula(&self.factor).unwrap_or_else(|| Formula::int(1))
    }

    /// The number shown, factor times the rational part, as a formula: the
    /// value in [`Scaled::unit`].
    pub fn shown_formula(&self) -> Formula {
        Formula::times(
            self.factor_formula(),
            Formula::num(self.amount.value().clone()),
        )
    }

    /// The size in base units as a formula.
    pub fn base_formula(&self) -> Formula {
        Formula::times(
            self.factor_formula(),
            Formula::num(self.amount.base_value().clone()),
        )
    }

    /// The printed text of a formula factor, for the order of values that
    /// do not compare exactly.
    fn order_text(&self) -> &str {
        match &self.factor {
            Value::Formula(f) => f.text(),
            _ => "",
        }
    }
}

impl fmt::Display for Scaled {
    /// output.md section 2: the factor, ` * `, then the rational part as a
    /// quantity prints: `pi * 9 m^2`, `(1 + sqrt(2)) * 3 m`,
    /// `pi * (1 m) / 3`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} * {}", self.factor_text(), self.amount)
    }
}

/// An ordinary quantity or one with a constant, as the printing order and
/// the language's order see them.
#[derive(Clone, Copy, Debug)]
pub enum Sized<'a> {
    /// An ordinary quantity.
    Plain(&'a Quantity),
    /// A quantity with a constant.
    Scaled(&'a Scaled),
}

impl Sized<'_> {
    fn dimension(&self) -> &Dimension {
        match self {
            Sized::Plain(q) => q.dimension(),
            Sized::Scaled(s) => s.dimension(),
        }
    }

    /// The exact size in base units, for an ordinary quantity and for one
    /// whose factor is an exact root.
    fn exact(&self) -> Option<ExactValue> {
        match self {
            Sized::Plain(q) => Some(ExactValue::Rat(q.base_value().clone())),
            Sized::Scaled(s) => s.exact.clone(),
        }
    }
}

/// The printing order of two quantities, one at least with a constant. The
/// quantities that compare exactly (ordinary ones, and those whose factor is
/// an exact root) come first, by size in base units and then by dimension,
/// as ordinary quantities are ordered; the others after them, by dimension,
/// then by the printed factor, then by the size of the rational part in
/// base units, as formulas are ordered by their printed text. Equal only for
/// equal values.
pub fn order(a: Sized<'_>, b: Sized<'_>) -> Ordering {
    match (a.exact(), b.exact()) {
        (Some(x), Some(y)) => x
            .cmp_exact(&y)
            .then_with(|| a.dimension().cmp(b.dimension())),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => match (a, b) {
            (Sized::Scaled(x), Sized::Scaled(y)) => x
                .dimension()
                .cmp(y.dimension())
                .then_with(|| x.order_text().cmp(y.order_text()))
                .then_with(|| x.amount.base_value().cmp(y.amount.base_value())),
            _ => Ordering::Equal,
        },
    }
}

/// Whether the language's order (`<`, `sort`, `min`, `max`) is decided
/// without the engine: true unless a factor is a formula.
pub fn orders_exactly(s: &Scaled) -> bool {
    s.exact.is_some()
}

impl std::hash::Hash for Scaled {
    /// By the same equality as [`order`].
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match &self.exact {
            Some(x) => x.hash(state),
            None => {
                self.order_text().hash(state);
                self.amount.base_value().hash(state);
            }
        }
        self.dimension().hash(state);
    }
}

// ---------------------------------------------------------------------------
// The split of a number into a rational content and a factor.

/// A number split canonically.
enum Split {
    /// A fraction.
    Rat(Rat),
    /// A positive rational content times a factor with none left.
    Const(Rat, Value),
}

/// Whether an error of exact evaluation leaves a constant: one with no exact
/// value, or with `pi` left.
fn constant_left(err: &FormulaError) -> bool {
    match err {
        FormulaError::NoExactRoot
        | FormulaError::Unfactored
        | FormulaError::MixedRoots
        | FormulaError::NoExactValue(_) => true,
        FormulaError::SymbolsLeft(s) => s.name() == PI,
        _ => false,
    }
}

/// The one symbol a constant may hold.
const PI: &str = "pi";

/// The greatest common divisor of two fractions: of the numerators over the
/// least common multiple of the denominators, positive; zero is neutral.
fn rat_gcd(a: &Rat, b: &Rat) -> Rat {
    if a.is_zero() {
        return b.abs();
    }
    if b.is_zero() {
        return a.abs();
    }
    let n = a.numer().gcd(b.numer());
    let d = a.denom().lcm(b.denom());
    Rat::new(n, d).unwrap_or_else(|_| Rat::one())
}

/// The rational content of a formula in canonical form: of a number its size; of a
/// minus, a product or a quotient that of its parts combined; of a sum the
/// greatest common divisor of its terms'; of anything else 1. Iterative, one
/// step per node visited. Any positive content gives a correct split; this
/// one makes the factor's printed form free of a common number.
fn content(f: &Formula, budget: &mut Budget) -> Result<Rat, FormulaError> {
    enum Work<'a> {
        Visit(&'a Formula),
        Combine(&'a Kind),
    }
    let mut work = vec![Work::Visit(f)];
    let mut done: Vec<Rat> = Vec::new();
    while let Some(w) = work.pop() {
        match w {
            Work::Visit(g) => {
                budget.charge(1)?;
                match g.kind() {
                    Kind::Num(r) => done.push(r.abs()),
                    Kind::Neg(a) => work.push(Work::Visit(a)),
                    k @ (Kind::Add(a, b) | Kind::Sub(a, b) | Kind::Mul(a, b) | Kind::Div(a, b)) => {
                        work.push(Work::Combine(k));
                        work.push(Work::Visit(b));
                        work.push(Work::Visit(a));
                    }
                    Kind::Sym(_) | Kind::Pow(..) | Kind::Call(..) => done.push(Rat::one()),
                }
            }
            Work::Combine(k) => {
                let (Some(y), Some(x)) = (done.pop(), done.pop()) else {
                    return Err(FormulaError::Internal);
                };
                done.push(match k {
                    Kind::Add(..) | Kind::Sub(..) => rat_gcd(&x, &y),
                    Kind::Mul(..) => &x * &y,
                    _ => x.checked_div(&y).unwrap_or_else(|_| Rat::one()),
                });
            }
        }
    }
    match done.pop() {
        Some(c) if !c.is_zero() => Ok(c),
        _ => Ok(Rat::one()),
    }
}

/// `division_by_zero` when the formula divides by a part that is zero, or
/// raises one to a negative power: `expand` keeps such a formula only tidied
/// (`pi / (pi - pi)`), which no quantity may hold. Iterative, one step per
/// node visited, besides the canonical form of each divisor.
fn no_zero_divisor(f: &Formula, budget: &mut Budget) -> Result<(), FormulaError> {
    let mut stack = vec![f];
    while let Some(g) = stack.pop() {
        budget.charge(1)?;
        let divisor = match g.kind() {
            Kind::Div(_, b) => Some(b),
            Kind::Pow(a, e) if e.as_num().is_some_and(|r| r.is_negative()) => Some(a),
            _ => None,
        };
        if let Some(b) = divisor {
            let zero = match b.as_num() {
                Some(r) => r.is_zero(),
                None => formula::expand(b, budget)?
                    .as_num()
                    .is_some_and(|r| r.is_zero()),
            };
            if zero {
                return Err(FormulaError::DivisionByZero);
            }
        }
        match g.kind() {
            Kind::Num(_) | Kind::Sym(_) => {}
            Kind::Neg(a) | Kind::Call(_, a) => stack.push(a),
            Kind::Add(a, b)
            | Kind::Sub(a, b)
            | Kind::Mul(a, b)
            | Kind::Div(a, b)
            | Kind::Pow(a, b) => {
                stack.push(a);
                stack.push(b);
            }
        }
    }
    Ok(())
}

/// The split of an exact root `(a + b sqrt(d)) / c`: the content is the
/// greatest common divisor of `a` and `b` over `c`.
fn split_exact(x: ExactValue) -> Result<Split, FormulaError> {
    let ExactValue::Real(r) = &x else {
        return match x {
            ExactValue::Rat(q) => Ok(Split::Rat(q)),
            ExactValue::Real(_) => Err(FormulaError::Internal),
        };
    };
    let c = rat_gcd(r.rational_part(), r.root_coefficient());
    let factor = x.div(&ExactValue::Rat(c.clone()))?;
    Ok(match factor {
        ExactValue::Real(f) => Split::Const(c, Value::Exact(Rc::new(f))),
        ExactValue::Rat(q) => Split::Rat(&q * &c),
    })
}

/// The split of a number given as a formula. A symbol other than `pi` is
/// `symbols_left`; an error of the exact arithmetic other than a constant
/// without an exact value is that error.
fn split(n: &Formula, budget: &mut Budget) -> Result<Split, FormulaError> {
    if let Some(r) = n.as_num() {
        return Ok(Split::Rat(r.clone()));
    }
    match formula::exact_value(n, budget) {
        Ok(x) => return split_exact(x),
        Err(e) if constant_left(&e) => {}
        Err(e) => return Err(e),
    }
    if n.has_symbols() {
        let other = formula::symbols(n, budget)?
            .into_iter()
            .find(|s| s.name() != PI);
        if let Some(s) = other {
            return Err(FormulaError::SymbolsLeft(s));
        }
    }
    // The canonical form with every call and root as one factor, so that
    // equal constants built in different ways have one form.
    let s = formula::expand(n, budget)?;
    no_zero_divisor(&s, budget)?;
    if let Some(r) = s.as_num() {
        return Ok(Split::Rat(r.clone()));
    }
    match formula::exact_value(&s, budget) {
        Ok(x) => return split_exact(x),
        Err(e) if constant_left(&e) => {}
        Err(e) => return Err(e),
    }
    let c = content(&s, budget)?;
    let f = if c.is_one() {
        s
    } else {
        formula::expand(&Formula::over(s, Formula::num(c.clone())), budget)?
    };
    if let Some(r) = f.as_num() {
        return Ok(Split::Rat(&c * r));
    }
    let text = formula::print_raw(&f, budget)?;
    Ok(Split::Const(
        c,
        Value::Formula(Rc::new(FormulaValue::new(f, &text))),
    ))
}

// ---------------------------------------------------------------------------
// Building values.

/// A number given as a formula with no symbol but `pi`, as a value: a
/// fraction is a number, an exact root an exact root, any other constant a
/// formula in the canonical form of `expand`, content first: `9 * pi`.
pub fn number_value(n: &Formula, budget: &mut Budget) -> Result<Value, FormulaError> {
    Ok(match split(n, budget)? {
        Split::Rat(r) => Value::Number(r),
        Split::Const(c, Value::Exact(x)) => {
            let v = ExactValue::Real((*x).clone()).mul(&ExactValue::Rat(c))?;
            crate::value::exact_to_value(v)
        }
        Split::Const(c, f) => {
            let g = as_formula(&f).ok_or(FormulaError::Internal)?;
            let g = if c.is_one() {
                g
            } else {
                formula::expand(&Formula::times(Formula::num(c), g), budget)?
            };
            crate::value::formula_value(g, budget)?
        }
    })
}

/// The quantity `n` in `unit`, `n` a number given as a formula with no
/// symbol but `pi`: an ordinary quantity when `n` is a fraction, a plain
/// number when `unit` has no dimension, otherwise a [`Scaled`]. A constant
/// in a scale with an offset is [`ScaledError::Fraction`].
pub fn quantity_value(
    n: &Formula,
    unit: CompoundUnit,
    budget: &mut Budget,
) -> Result<Value, ScaledError> {
    let (content, factor) = match split(n, budget)? {
        Split::Rat(r) => {
            return Ok(match Quantity::measure(r, unit)? {
                Measure::Quantity(q) => Value::Quantity(Rc::new(q)),
                Measure::Number(r) => Value::Number(r),
            });
        }
        Split::Const(c, f) => (c, f),
    };
    if unit.has_offset() {
        return Err(ScaledError::Fraction);
    }
    match Quantity::measure(content, unit)? {
        Measure::Number(r) => {
            let g = as_formula(&factor).ok_or(FormulaError::Internal)?;
            Ok(number_value(&Formula::times(Formula::num(r), g), budget)?)
        }
        Measure::Quantity(amount) => {
            let exact = match &factor {
                Value::Exact(x) => Some(
                    ExactValue::Real((**x).clone())
                        .mul(&ExactValue::Rat(amount.base_value().clone()))?,
                ),
                _ => None,
            };
            Ok(Value::Scaled(Rc::new(Scaled {
                factor,
                amount,
                exact,
            })))
        }
    }
}

/// A value as a number times a quantity: an ordinary quantity is 1 times
/// itself, a quantity with a constant its factor times its rational part, a
/// number (a fraction, an exact root, a formula) itself with no quantity.
/// `None` for any other value.
pub fn parts(v: &Value) -> Option<(Formula, Option<&Quantity>)> {
    match v {
        Value::Quantity(q) => Some((Formula::int(1), Some(q))),
        Value::Scaled(s) => Some((s.factor_formula(), Some(&s.amount))),
        Value::Number(_) | Value::Exact(_) | Value::Formula(_) => Some((as_formula(v)?, None)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Arithmetic. Each operand is a number or a quantity, one at least a
// quantity, and one at least has a constant or is a constant next to a
// quantity; the unit rules are those of ordinary quantities, applied to the
// rational parts.

fn operand(v: &Value) -> Result<(Formula, Option<&Quantity>), ScaledError> {
    parts(v).ok_or(ScaledError::Formula(FormulaError::Internal))
}

/// The result of a product or quotient: the constant `n` times `m`.
fn with_measure(n: Formula, m: Measure, budget: &mut Budget) -> Result<Value, ScaledError> {
    match m {
        Measure::Number(r) => Ok(number_value(&Formula::times(n, Formula::num(r)), budget)?),
        Measure::Quantity(q) => {
            let unit = q.unit().clone();
            quantity_value(
                &Formula::times(n, Formula::num(q.value().clone())),
                unit,
                budget,
            )
        }
    }
}

/// `a * b`.
pub fn mul(a: &Value, b: &Value, budget: &mut Budget) -> Result<Value, ScaledError> {
    let (na, qa) = operand(a)?;
    let (nb, qb) = operand(b)?;
    let one = Rat::one();
    let m = match (qa, qb) {
        (Some(x), Some(y)) => x.mul(y)?,
        (Some(x), None) => Measure::Quantity(x.mul_number(&one)?),
        (None, Some(y)) => Measure::Quantity(Quantity::number_mul(&one, y)?),
        (None, None) => Measure::Number(one),
    };
    with_measure(Formula::times(na, nb), m, budget)
}

/// `a / b`. Dividing by zero is `division_by_zero`.
pub fn div(a: &Value, b: &Value, budget: &mut Budget) -> Result<Value, ScaledError> {
    let (na, qa) = operand(a)?;
    let (nb, qb) = operand(b)?;
    if matches!(b, Value::Number(r) if r.is_zero()) {
        return Err(FormulaError::DivisionByZero.into());
    }
    let one = Rat::one();
    let m = match (qa, qb) {
        (Some(x), Some(y)) => x.div(y)?,
        (Some(x), None) => Measure::Quantity(x.div_number(&one)?),
        (None, Some(y)) => Measure::Quantity(Quantity::number_div(&one, y)?),
        (None, None) => Measure::Number(one),
    };
    with_measure(Formula::over(na, nb), m, budget)
}

/// `a^k` for a whole `k`, as for an ordinary quantity.
pub fn pow(a: &Value, k: &Rat, budget: &mut Budget) -> Result<Value, ScaledError> {
    let (na, qa) = operand(a)?;
    let qa = qa.ok_or(ScaledError::Formula(FormulaError::Internal))?;
    let limit = budget.limits().number_digits;
    let m = qa.pow(k, limit)?;
    with_measure(Formula::pow(na, Formula::num(k.clone())), m, budget)
}

/// The number `n` times the rational part `q`, in the unit `unit`: `q`'s
/// size converted by the factors alone, so neither unit may have an offset.
fn in_unit(n: Formula, q: &Quantity, unit: &CompoundUnit) -> Result<Formula, ScaledError> {
    if q.unit().has_offset() || unit.has_offset() {
        return Err(ScaledError::Fraction);
    }
    let r = (q.value() * &q.unit().factor())
        .checked_div(&unit.factor())
        .map_err(|_| ScaledError::Formula(FormulaError::DivisionByZero))?;
    Ok(Formula::times(n, Formula::num(r)))
}

/// `a + b` (`minus` false) or `a - b`, both quantities: the kinds and the
/// unit of the result as for ordinary quantities, so a temperature in `K`
/// plus a change is a temperature; no scale with an offset.
pub fn add(a: &Value, b: &Value, minus: bool, budget: &mut Budget) -> Result<Value, ScaledError> {
    let (na, qa) = operand(a)?;
    let (nb, qb) = operand(b)?;
    let (Some(qa), Some(qb)) = (qa, qb) else {
        return Err(ScaledError::Formula(FormulaError::Internal));
    };
    // The kinds and the result's unit, from the rational parts.
    let shape = if minus { qa.sub(qb)? } else { qa.add(qb)? };
    let unit = shape.unit().clone();
    let x = in_unit(na, qa, &unit)?;
    let y = in_unit(nb, qb, &unit)?;
    let n = if minus {
        Formula::minus(x, y)
    } else {
        Formula::plus(x, y)
    };
    quantity_value(&n, unit, budget)
}

/// `-a`.
pub fn neg(a: &Value, budget: &mut Budget) -> Result<Value, ScaledError> {
    let (na, qa) = operand(a)?;
    let qa = qa.ok_or(ScaledError::Formula(FormulaError::Internal))?;
    let unit = qa.unit().clone();
    let n = in_unit(na, qa, &unit)?;
    quantity_value(&Formula::negate(n), unit, budget)
}

/// `a in unit`, as for an ordinary quantity.
pub fn convert(a: &Value, unit: &CompoundUnit, budget: &mut Budget) -> Result<Value, ScaledError> {
    let (na, qa) = operand(a)?;
    let qa = qa.ok_or(ScaledError::Formula(FormulaError::Internal))?;
    // The kinds, from the rational part.
    qa.convert(unit)?;
    let n = in_unit(na, qa, unit)?;
    quantity_value(&n, unit.clone(), budget)
}

/// The size of a quantity in base units, as a number value: the language's
/// `=` and `<` compare these. An ordinary quantity's size is a fraction.
pub fn base_number(v: &Value, budget: &mut Budget) -> Result<Value, FormulaError> {
    match v {
        Value::Quantity(q) => Ok(Value::Number(q.base_value().clone())),
        Value::Scaled(s) => number_value(&s.base_formula(), budget),
        _ => Err(FormulaError::Internal),
    }
}

/// The number a quantity shows, in its unit, as a number value.
pub fn shown_number(v: &Value, budget: &mut Budget) -> Result<Value, FormulaError> {
    match v {
        Value::Quantity(q) => Ok(Value::Number(q.value().clone())),
        Value::Scaled(s) => number_value(&s.shown_formula(), budget),
        _ => Err(FormulaError::Internal),
    }
}

/// Whether two quantities are of one kind as `=` and `<` need: the error of
/// ordinary quantities otherwise.
pub fn same_kind(a: &Value, b: &Value) -> Result<(), ScaledError> {
    let (_, qa) = operand(a)?;
    let (_, qb) = operand(b)?;
    match (qa, qb) {
        (Some(x), Some(y)) => {
            x.compare(y)?;
            Ok(())
        }
        _ => Err(ScaledError::Formula(FormulaError::Internal)),
    }
}

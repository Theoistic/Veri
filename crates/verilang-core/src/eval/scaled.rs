//! Quantities whose number is an exact constant in the evaluator: the
//! operators, `in`, the comparisons, the library functions that take a
//! quantity, and `estimate` of a quantity (`library::scaled` holds the value
//! and its arithmetic).
//!
//! Decisions the documents leave open:
//!
//! - Where only a fraction can be used (a scale with an offset, date and
//!   time arithmetic, `hours_minutes`, a tool argument), the error is
//!   `no_exact_root`, `the number of a quantity must be an exact fraction,
//!   found …`, filled with the operand as written, with the hint to round it
//!   first.
//! - `div` and `mod` of two quantities with a constant take the floor of
//!   their quotient as `floor` does.

use crate::check::{CheckedExpr, CheckedKind};
use crate::formula::{FormulaError, Kind};
use crate::library::scaled::{self, ScaledError};
use crate::syntax::ast::{BinaryOp, CompareOp};
use crate::syntax::{Diagnostic, ErrorKind, Span};
use crate::truth::Truth;
use crate::value::Value;

use super::{Interp, Stop, internal};

/// The message of `no_exact_root` for a constant where a fraction is
/// needed, and its hint.
const MESSAGE_FRACTION: usize = 1;
const HINT_ROUND: usize = 2;

/// Whether a value is a quantity with a constant.
pub(super) fn is_scaled(v: &Value) -> bool {
    matches!(v, Value::Scaled(_))
}

/// Whether an operation on `l` and `r` belongs here: a quantity with a
/// constant on either side, or a constant (an exact root, a formula) next to
/// a quantity.
pub(super) fn takes(l: &Value, r: &Value) -> bool {
    let constant = |v: &Value| matches!(v, Value::Exact(_) | Value::Formula(_));
    let quantity = |v: &Value| matches!(v, Value::Quantity(_));
    is_scaled(l) || is_scaled(r) || (constant(l) && quantity(r)) || (quantity(l) && constant(r))
}

impl Interp<'_> {
    /// The stop for an error of the arithmetic on constants at `at`.
    /// `written` fills a formula error; `side` is the operand that carries
    /// the constant, as written, for an error of a fraction.
    pub(super) fn scaled_stop(
        &self,
        err: ScaledError,
        at: Span,
        written: &str,
        side: &str,
    ) -> Stop {
        match err {
            ScaledError::Formula(FormulaError::SymbolsLeft(s)) => {
                self.formula_stop(FormulaError::SymbolsLeft(s), at, side)
            }
            ScaledError::Formula(e) => self.formula_stop(e, at, written),
            ScaledError::Quantity(e) => e.diagnostic(at).into(),
            ScaledError::Fraction => fraction_stop(at, side),
        }
    }

    /// `l op r` where [`takes`] holds.
    pub(super) fn scaled_arith(
        &mut self,
        e: &CheckedExpr,
        op: BinaryOp,
        at: Span,
        l: &Value,
        r: &Value,
    ) -> Result<Value, Stop> {
        let (written, side) = sides(e, l, r);
        let fail = |s: &Self, err: ScaledError| s.scaled_stop(err, at, &written, &side);
        let out = match op {
            BinaryOp::Mul => scaled::mul(l, r, &mut self.budget),
            BinaryOp::Div => scaled::div(l, r, &mut self.budget),
            BinaryOp::Add | BinaryOp::Sub
                if matches!(l, Value::Quantity(_) | Value::Scaled(_))
                    && matches!(r, Value::Quantity(_) | Value::Scaled(_)) =>
            {
                scaled::add(l, r, op == BinaryOp::Sub, &mut self.budget)
            }
            BinaryOp::Pow => match r {
                Value::Number(k) => scaled::pow(l, k, &mut self.budget),
                // A constant exponent of a quantity: not a whole number.
                _ => {
                    let found = r.answer_text(self.types());
                    return Err(Diagnostic::at(ErrorKind::NotAWholeNumber, at, &[])
                        .message(0, &["a power of a quantity", &found])
                        .into());
                }
            },
            BinaryOp::IntDiv | BinaryOp::Mod => {
                return self.scaled_div_mod(e, op, at, l, r);
            }
            // A date, a time or a moment and a duration with a constant; a
            // number and a quantity where the kind was known only now.
            _ => match (l, r) {
                (Value::Date(..) | Value::Time(_) | Value::Moment(_), Value::Scaled(_)) => {
                    return Err(fraction_stop(at, &side));
                }
                // A number and a quantity where the kind was known only now.
                (_, Value::Quantity(_) | Value::Scaled(_))
                | (Value::Quantity(_) | Value::Scaled(_), _)
                    if matches!(op, BinaryOp::Add | BinaryOp::Sub) =>
                {
                    let name = |v: &Value| match v {
                        Value::Quantity(q) => q.kind_name(),
                        Value::Scaled(q) => q.kind_name(),
                        _ => crate::types::Type::Number.written(self.types()),
                    };
                    let temperature = [l, r].iter().any(|v| match v {
                        Value::Quantity(q) => q.dimension().involves_temperature(),
                        Value::Scaled(q) => q.dimension().involves_temperature(),
                        _ => false,
                    });
                    let err = crate::library::QuantityError::from(
                        crate::library::Problem::KindMismatch {
                            left: name(l),
                            right: name(r),
                            temperature,
                        },
                    );
                    return Err(err.diagnostic(at).into());
                }
                _ => return Err(internal("an operator on values the checker refuses")),
            },
        };
        out.map_err(|err| fail(self, err))
    }

    /// `a div b` and `a mod b` of two quantities, one at least with a
    /// constant: the floor of the quotient, as `floor` gives it, and `a`
    /// less that many `b`.
    fn scaled_div_mod(
        &mut self,
        e: &CheckedExpr,
        op: BinaryOp,
        at: Span,
        l: &Value,
        r: &Value,
    ) -> Result<Value, Stop> {
        let (written, side) = sides(e, l, r);
        scaled::same_kind(l, r).map_err(|err| self.scaled_stop(err, at, &written, &side))?;
        let q = scaled::div(l, r, &mut self.budget)
            .map_err(|err| self.scaled_stop(err, at, &written, &side))?;
        let k = self.floor_number(&q, at, &written)?;
        if op == BinaryOp::IntDiv {
            return Ok(k);
        }
        let times = scaled::mul(r, &k, &mut self.budget)
            .map_err(|err| self.scaled_stop(err, at, &written, &side))?;
        scaled::add(l, &times, true, &mut self.budget)
            .map_err(|err| self.scaled_stop(err, at, &written, &side))
    }

    /// The floor of a number value, a constant decided by the engine's
    /// bounds as `floor` decides it.
    fn floor_number(&mut self, v: &Value, at: Span, written: &str) -> Result<Value, Stop> {
        let f = crate::value::as_formula(v).ok_or_else(|| internal("a number expected"))?;
        if let Some(r) = f.as_num() {
            return Ok(Value::Number(crate::num::Rat::from_int(r.floor())));
        }
        if let Value::Exact(x) = v {
            let fl = crate::formula::ExactValue::Real((**x).clone())
                .floor()
                .map_err(|err| self.formula_stop(err, at, written))?;
            return Ok(Value::Number(crate::num::Rat::from_int(fl)));
        }
        let found = self.refine(&f, 0, at, |enc| {
            let lo = enc.lower.floor();
            let hi = enc.upper.floor();
            (lo == hi).then_some(lo)
        })?;
        match found {
            Some(k) => Ok(Value::Number(crate::num::Rat::from_int(k))),
            None => Err(self.formula_stop(FormulaError::NoExactRoot, at, written)),
        }
    }

    /// `-v` for a quantity with a constant.
    pub(super) fn scaled_neg(
        &mut self,
        e: &CheckedExpr,
        at: Span,
        v: &Value,
    ) -> Result<Value, Stop> {
        let written = e.print();
        scaled::neg(v, &mut self.budget)
            .map_err(|err| self.scaled_stop(err, at, &written, &written))
    }

    /// `v in unit` for a quantity with a constant.
    pub(super) fn scaled_convert(
        &mut self,
        at: Span,
        value: &CheckedExpr,
        v: &Value,
        unit: &crate::library::CompoundUnit,
    ) -> Result<Value, Stop> {
        let written = value.print();
        let out = scaled::convert(v, unit, &mut self.budget)
            .map_err(|err| self.scaled_stop(err, at, &written, &written))?;
        if let Value::Scaled(s) = &out {
            self.check_digits(s.amount().value(), at)?;
        }
        Ok(out)
    }

    /// `a op b` for two quantities, one at least with a constant: by their
    /// sizes in base units, compared as exact numbers are (a formula with
    /// the engine's bounds, as `pi < 22 / 7`).
    pub(super) fn compare_scaled(
        &mut self,
        op: CompareOp,
        at: Span,
        a: &Value,
        b: &Value,
        sides: Option<(&CheckedExpr, &CheckedExpr)>,
    ) -> Result<Truth, Stop> {
        let written = sides.map_or(String::new(), |(l, r)| {
            format!("{} = {}", l.print(), r.print())
        });
        scaled::same_kind(a, b).map_err(|err| self.scaled_stop(err, at, &written, &written))?;
        let x = scaled::base_number(a, &mut self.budget)
            .map_err(|err| self.formula_stop(err, at, &written))?;
        let y = scaled::base_number(b, &mut self.budget)
            .map_err(|err| self.formula_stop(err, at, &written))?;
        if matches!(x, Value::Formula(_)) || matches!(y, Value::Formula(_)) {
            // The difference in its canonical form first: when it is a
            // fraction or an exact root, its sign decides exactly.
            let (Some(fx), Some(fy)) = (crate::value::as_formula(&x), crate::value::as_formula(&y))
            else {
                return Err(internal("a size that is no number"));
            };
            let d = crate::library::scaled::number_value(
                &crate::formula::Formula::minus(fx, fy),
                &mut self.budget,
            );
            match d {
                Ok(d @ (Value::Number(_) | Value::Exact(_))) => {
                    return self.compare_values(op, &d, &Value::Number(crate::num::Rat::zero()));
                }
                Err(err) if !err.is_value_error() => {
                    return Err(self.formula_stop(err, at, &written));
                }
                _ => {}
            }
            return self.compare_formulas(op, at, &x, &y, sides);
        }
        self.compare_values(op, &x, &y)
    }
}

/// `no_exact_root` for a constant where only a fraction can be used, filled
/// with the operand as written: `the number of a quantity must be an exact
/// fraction, found pi * 1 day`, hint `round it first: round(pi * 1 day)`.
pub(super) fn fraction_stop(at: Span, side: &str) -> Stop {
    Diagnostic::at(ErrorKind::NoExactRoot, at, &[])
        .message(MESSAGE_FRACTION, &[side])
        .hint(HINT_ROUND, &[side])
        .into()
}

/// The operation as written, and the operand that carries the constant as
/// written (the whole operation when both or neither do).
fn sides(e: &CheckedExpr, l: &Value, r: &Value) -> (String, String) {
    let written = e.print();
    let CheckedKind::Binary { lhs, rhs, .. } = &e.kind else {
        return (written.clone(), written);
    };
    let constant = |v: &Value| {
        matches!(v, Value::Scaled(_) | Value::Exact(_))
            || matches!(v, Value::Formula(f) if !matches!(f.formula().kind(), Kind::Num(_)))
    };
    let side = match (constant(l), constant(r)) {
        (true, false) => lhs.print(),
        (false, true) => rhs.print(),
        _ => written.clone(),
    };
    (written, side)
}

/// Whether a quantity with a constant is among the arguments or the items
/// of a list given.
fn has_scaled(args: &[Value]) -> bool {
    args.iter().any(|a| match a {
        Value::Scaled(_) => true,
        Value::List(items) => items.iter().any(is_scaled),
        _ => false,
    })
}

/// The values a function of one list or of several arguments reads.
fn items_of(args: &[Value]) -> Vec<Value> {
    match args {
        [Value::List(items)] => items.to_vec(),
        _ => args.to_vec(),
    }
}

/// The names of the functions that order their items.
const ORDERING: &[&str] = &["min", "max", "sort", "median"];

/// The names of the functions [`Interp::scaled_call`] answers for. Every
/// other library call is left alone without a look at its arguments: a look
/// reads every item of a list given, and `length(xs)` or `first(xs)` must
/// not cost a walk of `xs` at each call.
const TAKEN: &[&str] = &[
    "abs",
    "sqrt",
    "floor",
    "ceiling",
    "round",
    "text",
    "sum",
    "mean",
    "median",
    "min",
    "max",
    "sort",
    "hours_minutes",
];

impl Interp<'_> {
    /// A library call with a quantity with a constant among its arguments,
    /// where the library cannot take it as it is: `abs`, `sqrt`, `floor`,
    /// `ceiling`, `round`, `text` with places, `sum`, `mean`, `median`, and
    /// the order of `min`, `max` and `sort` when a constant has no exact
    /// order. `None` leaves the call to the library.
    pub(super) fn scaled_call(
        &mut self,
        e: &CheckedExpr,
        call: &crate::check::Call,
        row: usize,
        overload: usize,
        args: &[Value],
        ev: &super::Ev,
    ) -> Result<Option<Value>, Stop> {
        let name = crate::library::FUNCTIONS.get(row).map_or("", |f| f.name);
        if !TAKEN.contains(&name) || !has_scaled(args) {
            return Ok(None);
        }
        let at = call.name.span;
        let written = e.print();
        let first_written = call
            .args
            .first()
            .map_or_else(|| written.clone(), |a| a.expr.print());
        let fail = |s: &Self, err: ScaledError| s.scaled_stop(err, at, &written, &first_written);
        if ORDERING.contains(&name) {
            let items = items_of(args);
            if let Some(Value::Scaled(s)) = items
                .iter()
                .find(|v| matches!(v, Value::Scaled(s) if !scaled::orders_exactly(s)))
            {
                // A constant with no exact order, as `sort([pi, 3])` has none.
                let shown = s.to_string();
                return Err(self.formula_stop(FormulaError::NoExactRoot, at, &shown));
            }
            if name != "median" {
                return Ok(None);
            }
        }
        let out = match (name, args) {
            ("abs", [v @ Value::Scaled(s)]) => {
                if self.sign_of(s, at, &first_written)? < 0 {
                    scaled::neg(v, &mut self.budget).map_err(|err| fail(self, err))?
                } else {
                    v.clone()
                }
            }
            ("sqrt", [v @ Value::Scaled(s)]) => {
                if s.dimension().half().is_none() {
                    // The library's error for a kind with an odd power.
                    let plain = vec![Value::Quantity(std::rc::Rc::new(s.amount().clone()))];
                    return self
                        .call_library(e, call, row, overload, plain, ev.clone())
                        .map(|(v, _)| Some(v));
                }
                if self.sign_of(s, at, &first_written)? < 0 {
                    return Err(self.formula_stop(
                        FormulaError::NegativeRoot,
                        at,
                        &format!("sqrt({first_written})"),
                    ));
                }
                let shown = match s.unit().half() {
                    Some(_) => v.clone(),
                    None => scaled::convert(v, &s.dimension().base_unit(), &mut self.budget)
                        .map_err(|err| fail(self, err))?,
                };
                let Value::Scaled(t) = &shown else {
                    return Ok(None);
                };
                let unit = t
                    .unit()
                    .half()
                    .ok_or_else(|| internal("a unit with odd powers"))?;
                // The root of the factor times that of the rational part,
                // so that a square comes out: `sqrt(pi * 4 m^2)` is
                // `sqrt(pi) * 2 m`.
                let part = crate::formula::ExactValue::Rat(t.amount().value().clone())
                    .sqrt(&mut self.budget)
                    .map_err(|err| self.formula_stop(err, at, &written))?;
                let root = crate::formula::Formula::times(
                    crate::formula::Formula::call(crate::formula::Func::Sqrt, t.factor_formula()),
                    crate::formula::Formula::from_exact(&part),
                );
                scaled::quantity_value(&root, unit, &mut self.budget)
                    .map_err(|err| fail(self, err))?
            }
            ("floor" | "ceiling" | "round", [Value::Scaled(s), rest @ ..]) => {
                let n = scaled::shown_number(&args[0], &mut self.budget)
                    .map_err(|err| self.formula_stop(err, at, &written))?;
                let mut given = vec![n];
                given.extend(rest.iter().cloned());
                let (r, _) = self.call_library(e, call, row, overload, given, ev.clone())?;
                let Value::Number(r) = r else {
                    return Err(internal("a rounding that gives no number"));
                };
                let q = crate::library::Quantity::of(r, s.unit().clone())
                    .map_err(|err| -> Stop { err.diagnostic(at).into() })?;
                Value::Quantity(std::rc::Rc::new(q))
            }
            ("text", [Value::Scaled(s), places]) => {
                // Rounded to the places first, as `round` rounds: then the
                // text of an ordinary quantity. Places the library refuses
                // are refused with the rational part in its place.
                let p = match places {
                    Value::Number(p) => p
                        .to_int()
                        .and_then(|n| n.to_u64())
                        .filter(|n| *n <= self.limits().number_digits),
                    _ => None,
                };
                let r = match p {
                    Some(p) => {
                        let n = scaled::shown_number(&args[0], &mut self.budget)
                            .map_err(|err| self.formula_stop(err, at, &written))?;
                        self.round_constant(&n, p, at, &first_written)?
                    }
                    None => s.amount().value().clone(),
                };
                let q = crate::library::Quantity::of(r, s.unit().clone())
                    .map_err(|err| -> Stop { err.diagnostic(at).into() })?;
                let plain = vec![Value::Quantity(std::rc::Rc::new(q)), places.clone()];
                return self
                    .call_library(e, call, row, overload, plain, ev.clone())
                    .map(|(v, _)| Some(v));
            }
            ("sum" | "mean" | "median", [list]) => {
                let items = items_of(std::slice::from_ref(list));
                let picked = if name == "median" {
                    let mut sorted = items;
                    sorted.sort();
                    let n = sorted.len();
                    let upper = sorted
                        .get(n / 2)
                        .cloned()
                        .ok_or_else(|| internal("a median of nothing"))?;
                    if n % 2 == 1 {
                        upper
                    } else {
                        let lower = sorted
                            .get(n / 2 - 1)
                            .cloned()
                            .ok_or_else(|| internal("a median of nothing"))?;
                        self.mean_of(&[lower, upper], at, &written, &first_written)?
                    }
                } else if name == "mean" {
                    self.mean_of(&items, at, &written, &first_written)?
                } else {
                    self.sum_of(&items, at, &written, &first_written)?
                };
                // Of quantities, in the unit of the first item of the list.
                match (name, items_of(std::slice::from_ref(list)).first()) {
                    ("median", Some(Value::Quantity(q)))
                        if picked_unit(&picked) != Some(q.unit()) =>
                    {
                        scaled::convert(&picked, q.unit(), &mut self.budget)
                            .map_err(|err| fail(self, err))?
                    }
                    ("median", Some(Value::Scaled(q)))
                        if picked_unit(&picked) != Some(q.unit()) =>
                    {
                        scaled::convert(&picked, q.unit(), &mut self.budget)
                            .map_err(|err| fail(self, err))?
                    }
                    _ => picked,
                }
            }
            ("hours_minutes", [Value::Scaled(_)]) => return Err(fraction_stop(at, &first_written)),
            _ => return Ok(None),
        };
        self.charge_value(&out)?;
        if let Value::Scaled(s) = &out {
            self.check_digits(s.amount().value(), at)?;
        }
        Ok(Some(out))
    }

    /// The sign of a quantity's constant: exact for an exact root, from the
    /// engine's bounds for a formula; a constant whose bounds never leave
    /// zero is `no_exact_root`, as for an order it cannot decide.
    fn sign_of(&mut self, s: &scaled::Scaled, at: Span, written: &str) -> Result<i8, Stop> {
        match s.factor() {
            Value::Exact(x) => Ok(crate::formula::ExactValue::Real((**x).clone()).signum()),
            _ => {
                let f = s.factor_formula();
                let found = self.refine(&f, 0, at, |enc| match () {
                    _ if enc.lower.signum() > 0 => Some(1),
                    _ if enc.upper.signum() < 0 => Some(-1),
                    _ => None,
                })?;
                found.ok_or_else(|| self.formula_stop(FormulaError::NoExactRoot, at, written))
            }
        }
    }

    /// The sum of quantities, left to right, in the unit of the first.
    fn sum_of(
        &mut self,
        items: &[Value],
        at: Span,
        written: &str,
        side: &str,
    ) -> Result<Value, Stop> {
        let mut it = items.iter();
        let Some(first) = it.next() else {
            return Err(internal("a sum of no quantity with a constant"));
        };
        let mut acc = first.clone();
        for x in it {
            acc = scaled::add(&acc, x, false, &mut self.budget)
                .map_err(|err| self.scaled_stop(err, at, written, side))?;
            self.charge_value(&acc)?;
        }
        Ok(acc)
    }

    /// The mean of quantities, in the unit of the first: the first less the
    /// mean of its differences from each item, which is the mean for every
    /// kind and is also defined for temperatures.
    fn mean_of(
        &mut self,
        items: &[Value],
        at: Span,
        written: &str,
        side: &str,
    ) -> Result<Value, Stop> {
        let Some(first) = items.first() else {
            return Err(Diagnostic::at(ErrorKind::EmptyCollection, at, &["mean"]).into());
        };
        let fail = |s: &Self, err: ScaledError| s.scaled_stop(err, at, written, side);
        let mut diffs: Option<Value> = None;
        for x in items.iter().skip(1) {
            let d = scaled::add(first, x, true, &mut self.budget).map_err(|err| fail(self, err))?;
            diffs = Some(match diffs {
                None => d,
                Some(a) => {
                    scaled::add(&a, &d, false, &mut self.budget).map_err(|err| fail(self, err))?
                }
            });
        }
        let Some(total) = diffs else {
            return Ok(first.clone());
        };
        let count = Value::Number(crate::num::Rat::from_usize(items.len()));
        let share = scaled::div(&total, &count, &mut self.budget).map_err(|err| fail(self, err))?;
        scaled::add(first, &share, true, &mut self.budget).map_err(|err| fail(self, err))
    }

    /// A number rounded to `places` decimal places, a half away from zero
    /// as `round` rounds; a constant with no exact value from the engine's
    /// bounds, once they agree.
    fn round_constant(
        &mut self,
        n: &Value,
        places: u64,
        at: Span,
        written: &str,
    ) -> Result<crate::num::Rat, Stop> {
        use crate::num::{Int, Rat};
        let scale = Int::from_i64(10).pow(places);
        let s = Rat::from_int(scale.clone());
        let back = |k: Int| Rat::new(k, scale.clone()).map_err(|_| internal("a scale of zero"));
        let k = match n {
            Value::Number(r) => (r * &s).round(),
            Value::Exact(x) => {
                let v = crate::formula::ExactValue::Real((**x).clone())
                    .mul(&crate::formula::ExactValue::Rat(s.clone()))
                    .map_err(|err| self.formula_stop(err, at, written))?;
                // Never a half: away from zero is the floor of v + 1/2, or
                // minus that of -v + 1/2.
                let half = crate::formula::ExactValue::Rat(
                    Rat::new(Int::one(), Int::from_i64(2)).unwrap_or_default(),
                );
                let floor_plus_half =
                    |v: &crate::formula::ExactValue| v.add(&half).and_then(|w| w.floor());
                let k = if v.signum() >= 0 {
                    floor_plus_half(&v)
                } else {
                    floor_plus_half(&v.neg()).map(|k| -k)
                };
                k.map_err(|err| self.formula_stop(err, at, written))?
            }
            _ => {
                let f = crate::value::as_formula(n).ok_or_else(|| internal("a number expected"))?;
                let found = self.refine(&f, places, at, |enc| {
                    let lo = (&enc.lower * &s).round();
                    let hi = (&enc.upper * &s).round();
                    (lo == hi).then_some(lo)
                })?;
                found.ok_or_else(|| self.formula_stop(FormulaError::NoExactRoot, at, written))?
            }
        };
        back(k)
    }
}

/// The unit of a quantity, with a constant or without.
fn picked_unit(v: &Value) -> Option<&crate::library::CompoundUnit> {
    match v {
        Value::Quantity(q) => Some(q.unit()),
        Value::Scaled(s) => Some(s.unit()),
        _ => None,
    }
}

impl Interp<'_> {
    /// `estimate` of a quantity: the number it shows in its unit, truncated
    /// to `digits` digits as every estimate is, then the unit. A fraction is
    /// fixed exactly; a constant from the engine's bounds, refined until
    /// both truncate alike, or `cannot_estimate`.
    pub(super) fn estimate_quantity(
        &mut self,
        v: &Value,
        digits: u32,
        at: Span,
        written: &str,
    ) -> Result<crate::value::Estimated, Stop> {
        use crate::engine::Enclosure;
        use crate::value::{Digits, Estimated};
        let (n, unit) = match v {
            Value::Quantity(q) => (
                crate::formula::Formula::num(q.value().clone()),
                Some(q.unit()),
            ),
            Value::Scaled(s) => (s.shown_formula(), Some(s.unit())),
            Value::Number(r) => (crate::formula::Formula::num(r.clone()), None),
            _ => {
                let f = crate::value::as_formula(v)
                    .ok_or_else(|| internal("an estimate of no number"))?;
                (f, None)
            }
        };
        let scale = crate::num::Rat::from_int(crate::num::Int::from_i64(10).pow(u64::from(digits)));
        let fixed = match n.as_num() {
            Some(r) => Some((r * &scale).trunc()),
            None => self.refine(&n, u64::from(digits), at, |e| {
                let lo = (&e.lower * &scale).trunc();
                let hi = (&e.upper * &scale).trunc();
                (e.lower <= e.upper && lo == hi).then_some(lo)
            })?,
        };
        let Some(k) = fixed else {
            return Err(super::estimate::cannot_estimate(at, digits, written));
        };
        let d = Digits::new(k, digits);
        // The truncation charged as core's check of an enclosure is.
        let point = d.value();
        super::estimate::fix_digits(
            &Enclosure {
                lower: point.clone(),
                upper: point,
            },
            digits,
            &mut self.budget,
        )
        .map_err(|e| Stop::Budget(e, Some(at)))?;
        Ok(match unit {
            Some(u) => Estimated::Quantity(d, std::rc::Rc::from(u.to_string())),
            None => Estimated::Value(d),
        })
    }
}

/// A tool takes no quantity with a constant, at any depth of an argument:
/// a host sees only the values it can write (`no_exact_root`, as where a
/// fraction is needed, filled with the argument as written). The values
/// inside each collection count against the walk meter (`budget::walk`);
/// once it is spent the walk stops, and the call ends in `out_of_steps`.
pub(super) fn tool_arguments(call: &crate::check::Call, args: &[Value]) -> Result<(), Stop> {
    for (i, a) in args.iter().enumerate() {
        let mut stack = vec![a];
        while let Some(v) = stack.pop() {
            if !crate::budget::walk::tick(crate::value::child_count(v)) {
                return Ok(());
            }
            match v {
                Value::Scaled(_) => {
                    let written = call
                        .args
                        .get(i)
                        .map_or_else(String::new, |x| x.expr.print());
                    return Err(fraction_stop(call.name.span, &written));
                }
                Value::List(items) => stack.extend(items.iter()),
                Value::Set(items) => stack.extend(items.iter()),
                Value::Map(entries) => entries.iter().for_each(|(k, x)| {
                    stack.push(k);
                    stack.push(x);
                }),
                Value::Record(r) => stack.extend(r.fields().iter().map(|(_, x)| x)),
                _ => {}
            }
        }
    }
    Ok(())
}

/// Whether a quantity is part of an expression: a node of a quantity type.
/// Iterative; the parser bounds the depth.
pub(super) fn has_quantity(e: &CheckedExpr) -> bool {
    let mut stack = vec![e];
    while let Some(x) = stack.pop() {
        if matches!(x.ty, crate::types::Type::Quantity(_)) {
            return true;
        }
        x.for_each_child(&mut |c| stack.push(c));
    }
    false
}

#[cfg(test)]
mod tests {
    //! The JSON form, the keys and the equality of quantities with a
    //! constant; their printing and arithmetic are corpus cases.

    use super::super::tests::result;

    #[test]
    fn the_json_form_adds_the_factor() {
        let src = "answer [pi * 9 m^2, sqrt(2) * 3 m^2, 2 m^2]";
        let json = result(src).to_json(src);
        assert!(
            json.contains(r#"{"type": "quantity", "amount": {"type": "number", "num": "9", "den": "1"}, "unit": "m^2", "factor": {"type": "formula", "printed": "pi"}}"#),
            "{json}"
        );
        assert!(
            json.contains(r#"{"type": "quantity", "amount": {"type": "number", "num": "3", "den": "1"}, "unit": "m^2", "factor": {"type": "exact", "a": "0", "b": "1", "d": "2", "c": "1"}}"#),
            "{json}"
        );
        assert!(
            json.contains(r#"{"type": "quantity", "amount": {"type": "number", "num": "2", "den": "1"}, "unit": "m^2"}]"#),
            "{json}"
        );
    }

    #[test]
    fn equal_values_are_one_item_and_one_key() {
        // A root compares exactly with ordinary quantities: in a set, by
        // size; a formula by its printed constant and size.
        let src = "answer [set([sqrt(2) * 1 m, sqrt(2) * 100 cm, 2 m, 1 m]), set([pi * 1 m, pi * 100 cm, 3 m])]";
        assert_eq!(
            super::super::tests::out(src),
            "answer: [set([1 m, sqrt(2) * 1 m, 2 m]), set([3 m, pi * 1 m])]\nevidence: computed"
        );
        // A constant that cancels leaves the ordinary quantity itself.
        let src = "answer set([(pi * 9 m^2) / pi, 9 m^2])";
        assert_eq!(
            super::super::tests::out(src),
            "answer: set([9 m^2])\nevidence: computed"
        );
    }
}

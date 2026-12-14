//! Formulas and exact roots in the evaluator (algebra): symbols,
//! arithmetic, `with`, `differentiate`, comparisons, and the turning of a
//! formula into a number where one is needed.
//!
//! **When a formula is reduced.** A formula keeps the tree the program built,
//! so `solve` can substitute into the equation as the program wrote it
//! (implementation guide section 6.7). It always prints in the form output.md
//! section 2 gives (`formula::formula_text`: the canonical form of a
//! polynomial or a fraction of polynomials, otherwise the tidied formula),
//! computed with the run's budget when the value is built. `expand` and
//! `simplify` give reduced trees; the result of `differentiate` is tidied
//! (`formula::tidy`). Numbers stay numbers until a symbol is involved: an
//! operation on numbers and exact roots gives a number or an exact root, an
//! operation with a formula gives a formula, even one that prints as a
//! number (`(x + 1)^2 - x^2 - 2 * x` prints `1`).
//!
//! **Formula to number.** Where a number is needed (an argument or result of
//! type `Number`, `Int` or `Nat`, an operand next to a quantity), a formula
//! is evaluated exactly (`formula::exact_value`) and becomes a number or an
//! exact root; a symbol left is `symbols_left`, filled with the expression as
//! written and the first symbol in alphabetical order.
//!
//! **Charging.** Every formula operation charges the run's budget one step
//! per node it visits. A new value is charged its own node and its printed
//! form (`value::memory_cost`); `with`, `differentiate`, `expand` and
//! `simplify`, which build many nodes, charge all of them
//! (`Formula::memory_bytes`).
//!
//! Choices where the documents are silent: `differentiate` of a formula the
//! engine's rules do not cover is `invalid_argument` (`differentiate needs a
//! formula the standard rules cover, found abs(x)`); an exact root next to a
//! quantity, whose amount is a fraction, is `no_exact_root` filled with the
//! operation as written.

use std::cmp::Ordering;

use crate::budget::BudgetError;
use crate::check::{Algebra, CheckedExpr};
use crate::engine::{Cx, Unknown};
use crate::evidence::Evidence;
use crate::formula::{self, ExactValue, Formula, FormulaError, Symbol};
use crate::syntax::ast::{BinaryOp, CompareOp};
use crate::syntax::{Diagnostic, ErrorKind, Span};
use crate::truth::Truth;
use crate::types::Type;
use crate::value::{Value, as_formula, exact_to_value, formula_value, value_to_exact};

use super::estimate::Callback;
use super::{Ev, Interp, Out, Stop, internal};

/// The hints of `no_exact_root` by position: `use: estimate …`, and the hint
/// for the square root of a negative number.
const HINT_ESTIMATE: usize = 0;
const HINT_NEGATIVE_ROOT: usize = 1;

/// The fill-ins of `math_not_installed` and of `differentiate`'s
/// `invalid_argument`.
const DIFFERENTIATE_WORD: &str = "differentiate";
const DIFFERENTIATE_NEEDS: &str = "a formula the standard rules cover";

impl Interp<'_> {
    /// The stop for a formula error at `at`, `written` being the expression
    /// as written.
    pub(super) fn formula_stop(&self, e: FormulaError, at: Span, written: &str) -> Stop {
        match e {
            FormulaError::Budget(BudgetError::Digits) | FormulaError::TooLarge => {
                Stop::Budget(BudgetError::Digits, Some(at))
            }
            FormulaError::Budget(BudgetError::Depth) => Stop::Budget(BudgetError::Depth, Some(at)),
            FormulaError::Budget(b) => Stop::Budget(b, None),
            FormulaError::DivisionByZero => {
                Diagnostic::at(ErrorKind::DivisionByZero, at, &[]).into()
            }
            FormulaError::NegativeRoot => Diagnostic::at(ErrorKind::NoExactRoot, at, &[written])
                .hint(HINT_NEGATIVE_ROOT, &[])
                .into(),
            FormulaError::NoExactRoot
            | FormulaError::MixedRoots
            | FormulaError::NoExactValue(_) => {
                Diagnostic::at(ErrorKind::NoExactRoot, at, &[written])
                    .hint(HINT_ESTIMATE, &[written])
                    .into()
            }
            FormulaError::SymbolsLeft(s) => {
                Diagnostic::at(ErrorKind::SymbolsLeft, at, &[written, s.name()])
                    .hint(0, &[s.name()])
                    .into()
            }
            FormulaError::Internal => internal("a formula operation"),
        }
    }

    /// A formula as a value, printed with the run's budget; an error is placed
    /// at `at`, filled with `e` as written.
    ///
    /// A formula with no symbols left that divides by zero is
    /// `division_by_zero` (`1 / x with x = 0`), as the same calculation on
    /// numbers is; any other value it lacks, such as `sin(1)`, leaves it a
    /// formula.
    pub(super) fn new_formula(
        &mut self,
        f: Formula,
        e: &CheckedExpr,
        at: Span,
    ) -> Result<Value, Stop> {
        if !f.has_symbols() {
            match formula::exact_value(&f, &mut self.budget) {
                Err(FormulaError::DivisionByZero) => {
                    return Err(Diagnostic::at(ErrorKind::DivisionByZero, at, &[]).into());
                }
                Err(err) if !err.is_value_error() => {
                    return Err(self.formula_stop(err, at, &e.print()));
                }
                _ => {}
            }
        }
        formula_value(f, &mut self.budget).map_err(|err| self.formula_stop(err, at, &e.print()))
    }

    /// `v` as a number where one is needed: a formula with no symbols left
    /// becomes a number or an exact root; anything else is kept.
    pub(super) fn number_from(
        &mut self,
        v: Value,
        e: &CheckedExpr,
        at: Span,
    ) -> Result<Value, Stop> {
        match &v {
            Value::Formula(f) => {
                let x = formula::exact_value(f.formula(), &mut self.budget)
                    .map_err(|err| self.formula_stop(err, at, &e.print()))?;
                let out = exact_to_value(x);
                self.charge_value(&out)?;
                Ok(out)
            }
            _ => Ok(v),
        }
    }

    /// Every formula in `v` at a place where `expected` has a number turned
    /// into a number (implementation guide section 6.2). The walk follows
    /// `expected`, whose depth the parser bounds.
    pub(super) fn numbers_in(
        &mut self,
        v: Value,
        expected: &Type,
        e: &CheckedExpr,
        at: Span,
    ) -> Result<Value, Stop> {
        match (expected, &v) {
            (Type::Number | Type::Int | Type::Nat, Value::Formula(_)) => self.number_from(v, e, at),
            (Type::List(item), Value::List(items)) if has_formula(&v) => {
                let mut out = Vec::with_capacity(items.len());
                for x in items.iter() {
                    out.push(self.numbers_in(x.clone(), item, e, at)?);
                }
                let list = Value::list(out);
                self.charge_value(&list)?;
                Ok(list)
            }
            (Type::Set(item), Value::Set(items)) if has_formula(&v) => {
                let mut out = Vec::with_capacity(items.len());
                for x in items.iter() {
                    out.push(self.numbers_in(x.clone(), item, e, at)?);
                }
                let set = Value::set_from(out);
                self.charge_value(&set)?;
                Ok(set)
            }
            (Type::Record(fields), Value::Record(r)) if has_formula(&v) => {
                let mut out = Vec::with_capacity(r.fields().len());
                for ((_, t), (name, x)) in fields.iter().zip(r.fields()) {
                    out.push((name.clone(), self.numbers_in(x.clone(), t, e, at)?));
                }
                let rec = Value::record(out);
                self.charge_value(&rec)?;
                Ok(rec)
            }
            _ => Ok(v),
        }
    }

    /// `l op r` where one operand is an exact root and the other a number or
    /// an exact root: an exact value, through the formula code's exact
    /// arithmetic. Mixed roots and exact cube roots can remain symbolic.
    pub(super) fn exact_arith(
        &mut self,
        e: &CheckedExpr,
        op: BinaryOp,
        at: Span,
        l: &Value,
        r: &Value,
    ) -> Result<Value, Stop> {
        let (Some(x), Some(y)) = (value_to_exact(l), value_to_exact(r)) else {
            return Err(internal("exact arithmetic on a value that is no number"));
        };
        let fail = |s: &Self, err: FormulaError| s.formula_stop(err, at, &e.print());
        let v = match op {
            BinaryOp::IntDiv | BinaryOp::Mod => {
                let q = x.div(&y).map_err(|err| fail(self, err))?;
                let fl = ExactValue::Rat(crate::num::Rat::from_int(
                    q.floor().map_err(|err| fail(self, err))?,
                ));
                if op == BinaryOp::IntDiv {
                    fl
                } else {
                    let p = y.mul(&fl).map_err(|err| fail(self, err))?;
                    x.sub(&p).map_err(|err| fail(self, err))?
                }
            }
            _ => {
                let (a, b) = (Formula::from_exact(&x), Formula::from_exact(&y));
                let f = match op {
                    BinaryOp::Add => Formula::plus(a, b),
                    BinaryOp::Sub => Formula::minus(a, b),
                    BinaryOp::Mul => Formula::times(a, b),
                    BinaryOp::Div => Formula::over(a, b),
                    BinaryOp::Pow => Formula::pow(a, b),
                    _ => return Err(internal("a logic operator on numbers")),
                };
                match formula::exact_value(&f, &mut self.budget) {
                    Ok(v) => v,
                    Err(FormulaError::MixedRoots) => return self.new_formula(f, e, at),
                    Err(FormulaError::NoExactRoot)
                        if op == BinaryOp::Pow
                            && y.as_rat().is_some_and(|r| r.denom().to_u64() == Some(3)) =>
                    {
                        return self.new_formula(f, e, at);
                    }
                    Err(err) => return Err(fail(self, err)),
                }
            }
        };
        Ok(exact_to_value(v))
    }

    /// `l op r` where an operand is a formula and the other a formula or a
    /// number: a formula.
    pub(super) fn formula_arith(
        &mut self,
        e: &CheckedExpr,
        op: BinaryOp,
        at: Span,
        l: &Value,
        r: &Value,
    ) -> Result<Value, Stop> {
        let (Some(a), Some(b)) = (as_formula(l), as_formula(r)) else {
            return Err(internal("formula arithmetic on a value that is no formula"));
        };
        // Dividing by the number zero is an error, whatever is divided.
        if op == BinaryOp::Div && matches!(r, Value::Number(n) if n.is_zero()) {
            return Err(Diagnostic::at(ErrorKind::DivisionByZero, at, &[]).into());
        }
        let f = match op {
            BinaryOp::Add => Formula::plus(a, b),
            BinaryOp::Sub => Formula::minus(a, b),
            BinaryOp::Mul => Formula::times(a, b),
            BinaryOp::Div => Formula::over(a, b),
            BinaryOp::Pow => Formula::pow(a, b),
            _ => return Err(internal("an operator the checker refuses on formulas")),
        };
        if !f.has_symbols() && op == BinaryOp::Pow {
            let expanded = formula::expand(&f, &mut self.budget)
                .map_err(|err| self.formula_stop(err, at, &e.print()))?;
            match formula::exact_value(&expanded, &mut self.budget) {
                Ok(value) => return Ok(exact_to_value(value)),
                Err(err) if err.is_value_error() => {}
                Err(err) => return Err(self.formula_stop(err, at, &e.print())),
            }
        }
        self.new_formula(f, e, at)
    }

    /// `-v` for a formula or an exact root.
    pub(super) fn negate_algebra(
        &mut self,
        e: &CheckedExpr,
        at: Span,
        v: &Value,
    ) -> Result<Value, Stop> {
        match v {
            Value::Formula(f) => self.new_formula(Formula::negate(f.formula().clone()), e, at),
            Value::Exact(_) => match value_to_exact(v) {
                Some(x) => Ok(exact_to_value(x.neg())),
                None => Err(internal("minus before a value that is no number")),
            },
            _ => Err(internal("minus before a value that is no number")),
        }
    }

    /// `a op b` where a side is a formula (output.md section 3; guide section
    /// 6.3, "Truth"): `=` and `!=` by `formula::compare_eq`, which may be
    /// unknown; an order by the exact values, a symbol left being
    /// `symbols_left` at the operator, filled with the side as written.
    pub(super) fn compare_formulas(
        &mut self,
        op: CompareOp,
        at: Span,
        a: &Value,
        b: &Value,
        sides: Option<(&CheckedExpr, &CheckedExpr)>,
    ) -> Result<Truth, Stop> {
        let (Some(fa), Some(fb)) = (as_formula(a), as_formula(b)) else {
            return Err(internal(
                "a comparison of a formula with a value that is no formula",
            ));
        };
        let written = |which_left: bool| -> String {
            match sides {
                Some((l, r)) => {
                    if which_left {
                        l.print()
                    } else {
                        r.print()
                    }
                }
                None => String::new(),
            }
        };
        match op {
            CompareOp::Eq | CompareOp::Ne => {
                let t = formula::compare_eq(&fa, &fb, &mut self.budget).map_err(|err| {
                    let w = sides.map_or(String::new(), |(l, r)| {
                        format!("{} = {}", l.print(), r.print())
                    });
                    self.formula_stop(err, at, &w)
                })?;
                Ok(if op == CompareOp::Eq { t } else { t.not() })
            }
            _ => {
                let order = formula::compare_order(&fa, &fb, &mut self.budget).map_err(|err| {
                    let w = written(fa.has_symbols() || !fb.has_symbols());
                    self.formula_stop(err, at, &w)
                })?;
                let holds = match op {
                    CompareOp::Lt => order == Ordering::Less,
                    CompareOp::Le => order != Ordering::Greater,
                    CompareOp::Gt => order == Ordering::Greater,
                    _ => order != Ordering::Less,
                };
                Ok(Truth::from_bool(holds))
            }
        }
    }

    /// A form of algebra.
    pub(super) fn algebra(&mut self, e: &CheckedExpr, a: &Algebra) -> Out {
        match a {
            Algebra::Transform { formula, partial } => self.transform(e, formula, *partial),
            Algebra::Symbol(s) => {
                let v = self.new_formula(Formula::symbol(s.clone()), e, e.span)?;
                self.charge_value(&v)?;
                Ok((v, Ev::computed()))
            }
            Algebra::With {
                formula,
                symbol,
                value,
                ..
            } => self.with_form(e, formula, symbol, value),
            Algebra::Solve {
                relations,
                unknowns,
                system,
            } => self.solve_form(e, relations, unknowns, *system),
            Algebra::Differentiate { formula, unknown } => {
                self.differentiate_form(e, formula, unknown)
            }
        }
    }

    /// `formula with symbol = value`: a formula.
    fn with_form(
        &mut self,
        e: &CheckedExpr,
        formula: &CheckedExpr,
        symbol: &Symbol,
        value: &CheckedExpr,
    ) -> Out {
        let (f, mut ev) = self.eval(formula)?;
        let (v, vev) = self.eval(value)?;
        ev.combine(&vev);
        let (Some(f), Some(v)) = (as_formula(&f), as_formula(&v)) else {
            return Err(internal("with on a value that is no formula"));
        };
        let r = formula::with_symbol(&f, symbol, &v, &mut self.budget)
            .map_err(|err| self.formula_stop(err, e.span, &e.print()))?;
        self.charge_bytes(r.memory_bytes())?;
        let out = self.new_formula(r, e, e.span)?;
        Ok((out, ev))
    }

    /// `differentiate formula for x`: the engine's derivative, tidied; its
    /// evidence is `computed` (language-design.md, "Formulas").
    fn transform(&mut self, e: &CheckedExpr, arg: &CheckedExpr, partial: bool) -> Out {
        let name = if partial {
            "partial_fractions"
        } else {
            "factor"
        };
        let Some(engine) = self.math else {
            return Err(Diagnostic::at(ErrorKind::MathNotInstalled, e.span, &[name]).into());
        };
        let (v, ev) = self.eval(arg)?;
        let f = as_formula(&v).ok_or_else(|| internal("expected a formula"))?;
        let mut cb = Callback {
            interp: self,
            evidence: Evidence::computed(),
        };
        let mut cx = Cx::new(&mut cb);
        let result = if partial {
            engine.partial_fractions(&f, &mut cx)
        } else {
            engine.factor(&f, &mut cx).and_then(|factors| {
                factors
                    .into_iter()
                    .reduce(Formula::times)
                    .ok_or(Unknown::Unsupported)
            })
        };
        let extra = Ev::from_evidence(cb.evidence);
        let g = match result {
            Ok(g) => g,
            Err(Unknown::Budget(b)) => return Err(self.formula_stop(b.into(), e.span, &e.print())),
            Err(Unknown::Stopped(h)) => return Err(h.0),
            Err(_) => {
                return Err(Diagnostic::at(ErrorKind::InvalidArgument, e.span, &[])
                    .message(
                        0,
                        &[
                            name,
                            if partial {
                                "a rational function of one variable"
                            } else {
                                "a polynomial in one variable"
                            },
                            &arg.print(),
                        ],
                    )
                    .into());
            }
        };
        self.charge_bytes(g.memory_bytes())?;
        let verified = formula::compare_eq(&f, &g, &mut self.budget)
            .map_err(|err| self.formula_stop(err, e.span, &e.print()))?;
        if verified != Truth::True {
            return Err(internal("algebra transformation failed verification"));
        }
        let text = formula::print_raw(&g, &mut self.budget)
            .map_err(|err| self.formula_stop(err, e.span, &e.print()))?;
        // A transformation may cancel a denominator. Keep the written
        // domain for later substitution even when the display is shorter.
        let value = Value::Formula(std::rc::Rc::new(crate::value::FormulaValue::new(f, &text)));
        self.charge_value(&value)?;
        Ok((value, ev.combined(&extra)))
    }

    fn differentiate_form(
        &mut self,
        e: &CheckedExpr,
        formula: &CheckedExpr,
        unknown: &Symbol,
    ) -> Out {
        let Some(engine) = self.math else {
            return Err(
                Diagnostic::at(ErrorKind::MathNotInstalled, e.span, &[DIFFERENTIATE_WORD]).into(),
            );
        };
        let (f, ev) = self.eval(formula)?;
        let Some(f) = as_formula(&f) else {
            return Err(internal("differentiate of a value that is no formula"));
        };
        let mut cb = Callback {
            interp: self,
            evidence: Evidence::computed(),
        };
        let outcome = engine.differentiate(&f, unknown.clone(), &mut Cx::new(&mut cb));
        let extra = Ev::from_evidence(cb.evidence);
        let d = match outcome {
            Ok(d) => d,
            Err(Unknown::Stopped(h)) => return Err(h.0),
            Err(Unknown::Budget(b)) => {
                return Err(self.formula_stop(FormulaError::from(b), e.span, &e.print()));
            }
            Err(_) => {
                let written = formula.print();
                return Err(Diagnostic::at(ErrorKind::InvalidArgument, e.span, &[])
                    .message(0, &[DIFFERENTIATE_WORD, DIFFERENTIATE_NEEDS, &written])
                    .into());
            }
        };
        let d = formula::tidy(&d, &mut self.budget)
            .map_err(|err| self.formula_stop(err, e.span, &e.print()))?;
        self.charge_bytes(d.memory_bytes())?;
        let out = self.new_formula(d, e, e.span)?;
        Ok((out, ev.combined(&extra)))
    }
}

/// Whether a formula is anywhere in the value. The items of each collection
/// count against the walk meter (`budget::walk`); once it is spent the
/// answer is no, and the run ends in `out_of_steps`.
pub(super) fn has_formula(v: &Value) -> bool {
    use crate::budget::walk::tick;
    let n = |len: usize| u64::try_from(len).unwrap_or(u64::MAX);
    match v {
        Value::Formula(_) => true,
        Value::List(items) => tick(n(items.len())) && items.iter().any(has_formula),
        Value::Set(items) => tick(n(items.len())) && items.iter().any(has_formula),
        Value::Record(r) => {
            tick(n(r.fields().len())) && r.fields().iter().any(|(_, x)| has_formula(x))
        }
        Value::Map(entries) => {
            tick(n(entries.len()).saturating_mul(2))
                && entries
                    .iter()
                    .any(|(k, x)| has_formula(k) || has_formula(x))
        }
        _ => false,
    }
}

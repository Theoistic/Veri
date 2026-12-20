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
//! formula the standard rules cover, found abs(x)`). A constant next to a
//! quantity gives a quantity with a constant (`eval/scaled.rs`).

use std::cmp::Ordering;

use crate::budget::BudgetError;
use crate::check::{Algebra, Call, Callee, CheckedExpr, CheckedKind};
use crate::engine::{Cx, Unknown};
use crate::evidence::Evidence;
use crate::formula::{self, ExactValue, Formula, FormulaError, Symbol};
use crate::formula::{Func, Kind};
use crate::library::FUNCTIONS;
use crate::num::{Int, Rat};
use crate::syntax::ast::{BinaryOp, CompareOp};
use crate::syntax::{Diagnostic, ErrorKind, Span};
use crate::truth::Truth;
use crate::types::Type;
use crate::value::FormulaValue;
use crate::value::{Value, as_formula, exact_to_value, formula_value, value_to_exact};

use super::estimate::Callback;
use super::{Ev, Interp, Out, Stop, internal};

/// The hints of `no_exact_root` by position: `use: estimate …`, and the hint
/// for the square root of a negative number.
const HINT_ESTIMATE: usize = 0;
const HINT_NEGATIVE_ROOT: usize = 1;
/// The message of `no_exact_root` for a radicand too large to factor.
const MESSAGE_UNFACTORED: usize = 2;

/// The fill-ins of `math_not_installed` and of `differentiate`'s
/// `invalid_argument`.
const DIFFERENTIATE_WORD: &str = "differentiate";
const DIFFERENTIATE_NEEDS: &str = "a formula the standard rules cover";

impl Interp<'_> {
    /// The stop for a formula error at `at`, `written` being the expression
    /// as written.
    pub(crate) fn formula_stop(&self, e: FormulaError, at: Span, written: &str) -> Stop {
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
            FormulaError::Unfactored => Diagnostic::at(ErrorKind::NoExactRoot, at, &[])
                .message(MESSAGE_UNFACTORED, &[written])
                .hint(HINT_ESTIMATE, &[written])
                .into(),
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
                let x = match formula::exact_value(f.formula(), &mut self.budget) {
                    Ok(x) => x,
                    // A function that only compares its arguments keeps a
                    // constant with no exact value as it is (`eval/same.rs`).
                    Err(err) if self.keep_constants && err.is_value_error() => return Ok(v),
                    Err(err) => return Err(self.formula_stop(err, at, &e.print())),
                };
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
            (Type::List(item), Value::List(items)) if has_formula(&v, &mut self.known) => {
                let mut out = Vec::with_capacity(items.len());
                for x in items.iter() {
                    out.push(self.numbers_in(x.clone(), item, e, at)?);
                }
                let list = Value::list(out);
                self.charge_value(&list)?;
                Ok(list)
            }
            (Type::Set(item), Value::Set(items)) if has_formula(&v, &mut self.known) => {
                let mut out = Vec::with_capacity(items.len());
                for x in items.iter() {
                    out.push(self.numbers_in(x.clone(), item, e, at)?);
                }
                let set = Value::set_from(out);
                self.charge_value(&set)?;
                Ok(set)
            }
            (Type::Record(fields), Value::Record(r)) if has_formula(&v, &mut self.known) => {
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
                let w = |s: &Self, err: FormulaError| {
                    let w = sides.map_or(String::new(), |(l, r)| {
                        format!("{} = {}", l.print(), r.print())
                    });
                    s.formula_stop(err, at, &w)
                };
                let mut t =
                    formula::compare_eq(&fa, &fb, &mut self.budget).map_err(|err| w(self, err))?;
                // The further steps of `=`, within their share (`eval/same.rs`).
                if t == Truth::Unknown {
                    t = self.beyond_compare_eq(&fa, &fb, at)?;
                }
                Ok(if op == CompareOp::Eq { t } else { t.not() })
            }
            _ => {
                let order = match formula::compare_order(&fa, &fb, &mut self.budget) {
                    Ok(o) => o,
                    Err(err) => {
                        // A constant without an exact value is ordered by
                        // the engine's bounds on the difference, once they
                        // leave zero, or once the engine's exact paths give
                        // the point zero; bounds around zero never decide.
                        let diff = Formula::minus(fa.clone(), fb.clone());
                        let sign = |e: &crate::engine::Enclosure| match () {
                            _ if e.lower.signum() > 0 => Some(Ordering::Greater),
                            _ if e.upper.signum() < 0 => Some(Ordering::Less),
                            _ if e.lower.is_zero() && e.upper.is_zero() => Some(Ordering::Equal),
                            _ => None,
                        };
                        let found = if refinable(&err) {
                            self.refine(&diff, 0, at, sign)?
                        } else {
                            None
                        };
                        match found {
                            Some(o) => o,
                            None => {
                                let w = written(fa.has_symbols() || !fb.has_symbols());
                                // `pi` is no symbol a program can give a
                                // value: a constant that cannot be ordered
                                // has no exact value.
                                let err = match err {
                                    FormulaError::SymbolsLeft(_)
                                        if formula::only_pi(&fa) && formula::only_pi(&fb) =>
                                    {
                                        FormulaError::NoExactRoot
                                    }
                                    other => other,
                                };
                                return Err(self.formula_stop(err, at, &w));
                            }
                        }
                    }
                };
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

/// Whether an error of exact evaluation leaves a constant that the engine's
/// bounds may decide: one with no exact value, or with `pi` left.
fn refinable(err: &FormulaError) -> bool {
    match err {
        FormulaError::NoExactRoot
        | FormulaError::Unfactored
        | FormulaError::MixedRoots
        | FormulaError::NoExactValue(_) => true,
        FormulaError::SymbolsLeft(s) => s.name() == "pi",
        _ => false,
    }
}

/// Which of `floor`, `ceiling` and `round` a library function is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rounding {
    Floor,
    Ceiling,
    Round,
}

impl Rounding {
    fn of(name: &str) -> Option<Rounding> {
        match name {
            "floor" => Some(Rounding::Floor),
            "ceiling" => Some(Rounding::Ceiling),
            "round" => Some(Rounding::Round),
            _ => None,
        }
    }

    /// The whole number this gives for a fraction; `round` takes a half
    /// away from zero.
    fn of_rat(self, x: &Rat) -> Int {
        match self {
            Rounding::Floor => x.floor(),
            Rounding::Ceiling => x.ceil(),
            Rounding::Round => x.round(),
        }
    }

    /// The whole number this gives for `sqrt(t)`, `t >= 0`, from the whole
    /// square root alone: with `t = p / q`, `floor(sqrt(t))` is
    /// `isqrt(p * q) div q`.
    fn of_sqrt(self, t: &Rat) -> Option<Int> {
        let pq = (t.numer() * t.denom()).to_nat()?;
        let f = Int::from(pq.isqrt()).div_floor(t.denom()).ok()?;
        let f_rat = Rat::from_int(f.clone());
        let next = &f + &Int::one();
        Some(match self {
            Rounding::Floor => f,
            Rounding::Ceiling if &(&f_rat * &f_rat) == t => f,
            Rounding::Ceiling => next,
            Rounding::Round => {
                // Up when t >= (f + 1/2)^2, that is 4t >= (2f + 1)^2.
                let two_f1 = Rat::from_int(&(&f + &f) + &Int::one());
                if (t * &Rat::from_i64(4)) >= (&two_f1 * &two_f1) {
                    next
                } else {
                    f
                }
            }
        })
    }
}

/// Whether a call is of `floor`, `ceiling` or `round` from the library.
pub(super) fn is_rounding(call: &Call) -> bool {
    match call.callee {
        Callee::Library { row, .. } => FUNCTIONS
            .get(row)
            .is_some_and(|f| Rounding::of(f.name).is_some()),
        _ => false,
    }
}

impl Interp<'_> {
    /// The first argument of `floor`, `ceiling` or `round`. A call of the
    /// library's `sqrt` on a fraction not below zero is kept as the formula
    /// `sqrt(t)`, so that the rounding needs only the whole square root, not
    /// the square-free form (`floor(sqrt(10^24 + 1))`); anything else is
    /// evaluated as usual.
    pub(super) fn rounded_arg(&mut self, expr: &CheckedExpr) -> Out {
        let CheckedKind::Call(inner) = &expr.kind else {
            return self.eval(expr);
        };
        let Callee::Library { row, overload } = inner.callee else {
            return self.eval(expr);
        };
        if FUNCTIONS.get(row).is_none_or(|f| f.name != "sqrt") {
            return self.eval(expr);
        }
        // The node step `eval` charges.
        self.charge(crate::budget::steps::NODE)?;
        let (args, ev) = self.arguments(inner)?;
        if let [Value::Number(t)] = args.as_slice()
            && !t.is_negative()
        {
            let f = Formula::call(Func::Sqrt, Formula::num(t.clone()));
            let v = Value::Formula(std::rc::Rc::new(FormulaValue::new(f, "")));
            return Ok((v, ev));
        }
        self.call_library(expr, inner, row, overload, args, ev)
    }

    /// `floor`, `ceiling` or `round` of a formula (output.md section 2): of
    /// `sqrt(t)` from the whole square root; of a formula with an exact
    /// value, through the library as for any number (the argument is
    /// replaced); otherwise, for a constant whose only symbol is `pi`, by the
    /// engine's bounds once they agree on the result. `None` leaves the call
    /// to the library, whose error is then today's.
    pub(super) fn round_formula(
        &mut self,
        name: &str,
        call: &Call,
        args: &mut [Value],
    ) -> Result<Option<Value>, Stop> {
        let (Some(mode), Some(Value::Formula(fv))) = (Rounding::of(name), args.first()) else {
            return Ok(None);
        };
        let f = fv.formula().clone();
        let at = call.name.span;
        let places = match args.get(1) {
            None => 0,
            Some(Value::Number(p)) => match p.to_int().and_then(|n| n.to_u64()) {
                Some(n) if n <= self.limits().number_digits => n,
                _ => return Ok(None),
            },
            Some(_) => return Ok(None),
        };
        let scale = Int::from_i64(10).pow(places);
        let s = Rat::from_int(scale.clone());
        let back = |k: Int| Rat::new(k, scale.clone()).map(Value::Number).ok();
        if let Kind::Call(Func::Sqrt, a) = f.kind()
            && let Some(t) = a.as_num().filter(|t| !t.is_negative())
        {
            let scaled = &(t * &s) * &s;
            self.check_digits(&scaled, at)?;
            let k = mode
                .of_sqrt(&scaled)
                .ok_or_else(|| internal("a negative square"))?;
            let kr = Rat::from_int(k.clone());
            self.budget
                .charge_other_op(&[t, &scaled, &kr])
                .map_err(|e| Stop::Budget(e, Some(at)))?;
            return Ok(back(k));
        }
        let written = call
            .args
            .first()
            .map(|a| a.expr.print())
            .unwrap_or_default();
        let err = match formula::exact_value(&f, &mut self.budget) {
            Ok(x) => {
                let out = exact_to_value(x);
                self.charge_value(&out)?;
                if let Some(first) = args.first_mut() {
                    *first = out;
                }
                return Ok(None);
            }
            Err(err) if !err.is_value_error() => return Err(self.formula_stop(err, at, &written)),
            Err(err) => err,
        };
        if !refinable(&err) {
            return Ok(None);
        }
        let found = self.refine(&f, places, at, |e| {
            let lo = mode.of_rat(&(&e.lower * &s));
            let hi = mode.of_rat(&(&e.upper * &s));
            (lo == hi).then_some(lo)
        })?;
        Ok(found.and_then(back))
    }
}

/// Whether a formula is anywhere in the value. The items of each collection
/// count against the walk meter (`budget::walk`); once it is spent the
/// answer is no, and the run ends in `out_of_steps`. A large collection
/// found to hold no formula is remembered by its allocation (`Checked`), and
/// met again counts one value instead of its walk.
pub(super) fn has_formula(v: &Value, known: &mut super::Known) -> bool {
    use crate::budget::walk::{spent, tick};
    let n = |len: usize| u64::try_from(len).unwrap_or(u64::MAX);
    let large = super::call::is_large(v);
    if large && known.get(v).is_some_and(|c| c.no_formula) {
        tick(1);
        return false;
    }
    let found = match v {
        Value::Formula(_) => true,
        Value::List(items) => tick(n(items.len())) && items.iter().any(|x| has_formula(x, known)),
        Value::Set(items) => tick(n(items.len())) && items.iter().any(|x| has_formula(x, known)),
        Value::Record(r) => {
            tick(n(r.fields().len())) && r.fields().iter().any(|(_, x)| has_formula(x, known))
        }
        Value::Map(entries) => {
            tick(n(entries.len()).saturating_mul(2))
                && entries
                    .iter()
                    .any(|(k, x)| has_formula(k, known) || has_formula(x, known))
        }
        _ => false,
    };
    if large && !found && !spent() {
        super::call::note_no_formula(known, v);
    }
    found
}

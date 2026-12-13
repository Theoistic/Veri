//! Operators, comparisons, `contains`, conversion, and the forms that build
//! collections and choose between values.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::check::{CheckedExpr, Link, RANGE_WHAT, Search};
use crate::library::{
    CompoundUnit, Measure, Problem, Quantity, QuantityError, date_diff, date_step, time_diff,
    time_step,
};
use crate::num::{NumError, Rat, power_too_large};
use crate::syntax::ast::{BinaryOp, CompareOp, Ident, UnaryOp};
use crate::syntax::{Diagnostic, ErrorKind, Grouping, OPERATORS, Span};
use crate::truth::Truth;
use crate::types::{Accept, Type};
use crate::value::{Value, compare, equal, item_count, range_contains};

use super::{Ev, Interp, Out, Stop, internal};
use crate::budget::steps;

/// The fill-ins of `invalid_argument` for the same key twice in a map
/// written with `{…}`: `a map needs different keys, found "a" twice`. The
/// checker words the same error for literal keys.
const MAP_WHAT: &str = "a map";
const MAP_NEEDS: &str = "different keys";

/// Whether the operator is `and`, `or` or `implies`.
pub(super) fn is_logic(op: BinaryOp) -> bool {
    matches!(op, BinaryOp::And | BinaryOp::Or | BinaryOp::Implies)
}

/// The truth of a value the checker typed `Bool`.
pub(super) fn truth_of_value(v: &Value) -> Result<Truth, Stop> {
    match v {
        Value::Bool(b) => Ok(Truth::from_bool(*b)),
        _ => Err(internal("a condition that is not a truth value")),
    }
}

/// How a comparison is written, read from the operator table: the rows of
/// level 5 are `=`, `!=`, `<`, `<=`, `>`, `>=` and `contains`, in that
/// order.
pub(super) fn compare_spelling(op: CompareOp) -> &'static str {
    let n = match op {
        CompareOp::Eq => 0,
        CompareOp::Ne => 1,
        CompareOp::Lt => 2,
        CompareOp::Le => 3,
        CompareOp::Gt => 4,
        CompareOp::Ge => 5,
    };
    level_five(n)
}

/// How `contains` is written, from the operator table.
pub(super) fn contains_spelling() -> &'static str {
    level_five(6)
}

fn level_five(n: usize) -> &'static str {
    OPERATORS
        .iter()
        .filter(|o| o.level == 5 && matches!(o.grouping, Grouping::Chain | Grouping::Once))
        .nth(n)
        .map_or("?", |o| o.spelling)
}

/// A quantity's result as a value: a plain number when no dimension is left.
fn measure_value(m: Measure) -> Value {
    match m {
        Measure::Quantity(q) => Value::Quantity(Rc::new(q)),
        Measure::Number(n) => Value::Number(n),
    }
}

/// The number a value shows, for the number costs and the digit check.
fn shown_number(v: &Value) -> Option<&Rat> {
    match v {
        Value::Number(n) | Value::Time(n) => Some(n),
        Value::Quantity(q) => Some(q.value()),
        _ => None,
    }
}

impl Interp<'_> {
    // -- Logic and comparisons ------------------------------------------------

    /// `and`, `or`, `implies`, left to right, stopping as soon as the result
    /// is known.
    pub(super) fn logic(
        &mut self,
        op: BinaryOp,
        lhs: &CheckedExpr,
        rhs: &CheckedExpr,
    ) -> Result<(Truth, Ev), Stop> {
        let (l, mut ev) = self.cond(lhs)?;
        let known = match op {
            BinaryOp::And | BinaryOp::Implies => l == Truth::False,
            BinaryOp::Or => l == Truth::True,
            _ => false,
        };
        if known {
            let t = if op == BinaryOp::Implies {
                Truth::True
            } else {
                l
            };
            return Ok((t, ev));
        }
        let (r, rev) = self.cond(rhs)?;
        ev.combine(&rev);
        let t = match op {
            BinaryOp::And => l.and(r),
            BinaryOp::Or => l.or(r),
            _ => l.implies(r),
        };
        Ok((t, ev))
    }

    /// A comparison chain, stopping like `and` at its first false link.
    /// With `shown`, the operands evaluated are pushed onto it, for a check
    /// line's detail.
    pub(super) fn chain(
        &mut self,
        first: &CheckedExpr,
        links: &[Link],
        mut shown: Option<&mut Vec<Value>>,
    ) -> Result<(Truth, Ev), Stop> {
        let (mut prev, mut ev) = self.eval(first)?;
        let mut prev_expr = first;
        if let Some(s) = shown.as_deref_mut() {
            s.push(prev.clone());
        }
        let mut truth = Truth::True;
        for link in links {
            let (v, vev) = self.eval(&link.rhs)?;
            ev.combine(&vev);
            if let Some(s) = shown.as_deref_mut() {
                s.push(v.clone());
            }
            let t = self.compare_at(
                link.op,
                link.op_span,
                &prev,
                &v,
                Some((prev_expr, &link.rhs)),
            )?;
            truth = truth.and(t);
            if t == Truth::False {
                break;
            }
            prev = v;
            prev_expr = &link.rhs;
        }
        Ok((truth, ev))
    }

    /// `a op b` for one comparison at the operator `at`, the two sides as
    /// written in `sides` for the messages. A formula on either side is
    /// compared as a formula (`eval/formula.rs`), which may be unknown.
    pub(super) fn compare_at(
        &mut self,
        op: CompareOp,
        at: Span,
        a: &Value,
        b: &Value,
        sides: Option<(&CheckedExpr, &CheckedExpr)>,
    ) -> Result<Truth, Stop> {
        if matches!(a, Value::Formula(_)) || matches!(b, Value::Formula(_)) {
            return self.compare_formulas(op, at, a, b, sides);
        }
        self.compare_values(op, a, b)
    }

    /// `a op b` for one comparison. Numbers are charged as an addition is.
    pub(super) fn compare_values(
        &mut self,
        op: CompareOp,
        a: &Value,
        b: &Value,
    ) -> Result<Truth, Stop> {
        let charged = match (a, b) {
            (Value::Number(x), Value::Number(y)) | (Value::Time(x), Value::Time(y)) => {
                self.budget.charge_add_like(&[x, y])
            }
            // Charging decision: quantities by their sizes in base units.
            (Value::Quantity(x), Value::Quantity(y)) => self
                .budget
                .charge_add_like(&[x.base_value(), y.base_value()]),
            _ => Ok(()),
        };
        charged.map_err(|e| Stop::Budget(e, None))?;
        let holds = match op {
            CompareOp::Eq | CompareOp::Ne => {
                let eq = equal(a, b).ok_or_else(|| internal("= between two types"))?;
                eq == (op == CompareOp::Eq)
            }
            _ => {
                let ord = compare(a, b).ok_or_else(|| internal("an order between two types"))?;
                match op {
                    CompareOp::Lt => ord.is_lt(),
                    CompareOp::Le => ord.is_le(),
                    CompareOp::Gt => ord.is_gt(),
                    _ => ord.is_ge(),
                }
            }
        };
        Ok(Truth::from_bool(holds))
    }

    /// `collection contains item`: the truth, its evidence, and the two
    /// operands for a check line's detail. Charged as a library call
    /// (charging decision): 1, plus the items of both operands; 1 for a
    /// range.
    pub(super) fn contains(
        &mut self,
        collection: &CheckedExpr,
        item: &CheckedExpr,
    ) -> Result<(Truth, Ev, [Value; 2]), Stop> {
        let (c, mut ev) = self.eval(collection)?;
        let (i, iev) = self.eval(item)?;
        ev.combine(&iev);
        let cost = match &c {
            Value::Range(..) => steps::CONTAINS_ON_RANGE,
            _ => steps::library(item_count(&c).saturating_add(item_count(&i)), 0),
        };
        self.charge(cost)?;
        let found = match (&c, &i) {
            (Value::List(items), x) => items.iter().any(|y| y == x),
            (Value::Range(lo, hi), Value::Number(n)) => range_contains(lo, hi, n),
            (Value::Range(..), _) => false,
            (Value::Set(items), x) => items.contains(x),
            (Value::Map(entries), x) => entries.contains_key(x),
            (Value::Text(hay), Value::Text(needle)) => crate::library::contains_piece(hay, needle),
            _ => return Err(internal("contains on a value that holds nothing")),
        };
        Ok((Truth::from_bool(found), ev, [c, i]))
    }

    // -- Arithmetic -----------------------------------------------------------

    /// `-x`.
    #[inline(never)]
    pub(super) fn unary_value(&mut self, e: &CheckedExpr) -> Out {
        let crate::check::CheckedKind::Unary { op, arg, .. } = &e.kind else {
            return Err(internal("a unary form expected"));
        };
        if *op == UnaryOp::Not {
            let (t, ev) = self.cond(arg)?;
            return match t.to_bool() {
                Some(b) => Ok((Value::Bool(!b), ev)),
                None => Err(self.cannot_decide(e)),
            };
        }
        let (v, ev) = self.eval(arg)?;
        let out = match v {
            Value::Number(n) => Value::Number(n.neg()),
            Value::Quantity(q) => Value::Quantity(Rc::new(q.neg())),
            Value::Formula(_) | Value::Exact(_) => {
                let at = match &e.kind {
                    crate::check::CheckedKind::Unary { op_span, .. } => *op_span,
                    _ => e.span,
                };
                self.negate_algebra(e, at, &v)?
            }
            _ => return Err(internal("minus before a value that is no number")),
        };
        self.charge_value(&out)?;
        Ok((out, ev))
    }

    /// An arithmetic operator into `dst`: both operands, then the
    /// operation. The right operand is evaluated into `dst` itself, to keep
    /// this frame small (see `Interp::eval_to`).
    // `?` leaves more temporaries on a debug frame than a `match`.
    #[allow(clippy::question_mark)]
    #[inline(never)]
    pub(super) fn binary_to(&mut self, e: &CheckedExpr, dst: &mut Value) -> Result<Ev, Stop> {
        let crate::check::CheckedKind::Binary { lhs, rhs, .. } = &e.kind else {
            return Err(internal("an operator expected"));
        };
        let mut l = Value::Bool(false);
        let mut ev = match self.eval_to(lhs, &mut l) {
            Ok(ev) => ev,
            Err(s) => return Err(s),
        };
        match self.eval_to(rhs, dst) {
            Ok(rev) => ev.combine(&rev),
            Err(s) => return Err(s),
        }
        match self.arith_to(e, &l, dst) {
            Ok(()) => Ok(ev),
            Err(s) => Err(s),
        }
    }

    /// `l op r`, `r` being in `dst`, into `dst`; the result's memory charged.
    #[inline(never)]
    fn arith_to(&mut self, e: &CheckedExpr, l: &Value, dst: &mut Value) -> Result<(), Stop> {
        let crate::check::CheckedKind::Binary { op, op_span, .. } = &e.kind else {
            return Err(internal("an operator expected"));
        };
        let v = self.arith(e, *op, *op_span, l, dst)?;
        self.charge_value(&v)?;
        *dst = v;
        Ok(())
    }

    /// `l op r` over every pair of types the checker accepts.
    #[inline(never)]
    fn arith(
        &mut self,
        e: &CheckedExpr,
        op: BinaryOp,
        at: Span,
        l: &Value,
        r: &Value,
    ) -> Result<Value, Stop> {
        use BinaryOp as B;
        let q_err = |err: QuantityError| -> Stop { err.diagnostic(at).into() };
        let out = match (op, l, r) {
            (_, Value::Number(a), Value::Number(b)) => {
                return self.numbers(e, op, at, a, b);
            }
            // Formulas and exact roots (algebra stage A1).
            (_, Value::Formula(_), Value::Number(_) | Value::Exact(_) | Value::Formula(_))
            | (_, Value::Number(_) | Value::Exact(_), Value::Formula(_)) => {
                return self.formula_arith(e, op, at, l, r);
            }
            (_, Value::Exact(_), Value::Number(_) | Value::Exact(_))
            | (_, Value::Number(_), Value::Exact(_)) => {
                return self.exact_arith(e, op, at, l, r);
            }
            // A formula next to a quantity is a number there.
            (_, Value::Formula(_), Value::Quantity(_)) => {
                let crate::check::CheckedKind::Binary { lhs, .. } = &e.kind else {
                    return Err(internal("an operator expected"));
                };
                let n = self.number_from(l.clone(), lhs, at)?;
                return self.arith(e, op, at, &n, r);
            }
            (_, Value::Quantity(_), Value::Formula(_)) => {
                let crate::check::CheckedKind::Binary { rhs, .. } = &e.kind else {
                    return Err(internal("an operator expected"));
                };
                let n = self.number_from(r.clone(), rhs, at)?;
                return self.arith(e, op, at, l, &n);
            }
            // The amount of a quantity is a fraction: an exact root there has
            // no exact value (a choice; the documents are silent).
            (_, Value::Exact(_), Value::Quantity(_)) | (_, Value::Quantity(_), Value::Exact(_)) => {
                let printed = e.print();
                return Err(Diagnostic::at(ErrorKind::NoExactRoot, at, &[&printed])
                    .hint(0, &[&printed])
                    .into());
            }
            // Dates, times and moments.
            (B::Sub, Value::Date(ay, am, ad), Value::Date(by, bm, bd)) => Value::Quantity(Rc::new(
                date_diff((*ay, *am, *ad), (*by, *bm, *bd)).map_err(q_err)?,
            )),
            (B::Add | B::Sub, Value::Date(y, m, d), Value::Quantity(q)) => {
                let (y, m, d) = date_step((*y, *m, *d), q, op == B::Sub).map_err(q_err)?;
                Value::Date(y, m, d)
            }
            (B::Sub, Value::Moment(a), Value::Moment(b)) => {
                Value::Quantity(Rc::new(a.diff(b).map_err(q_err)?))
            }
            (B::Add | B::Sub, Value::Moment(m), Value::Quantity(q)) => {
                Value::Moment(Rc::new(m.step(q, op == B::Sub).map_err(q_err)?))
            }
            (B::Sub, Value::Time(a), Value::Time(b)) => {
                let d = time_diff(a, b).map_err(q_err)?;
                self.charge_add_like(&[a, b, d.value()])?;
                Value::Quantity(Rc::new(d))
            }
            (B::Add | B::Sub, Value::Time(t), Value::Quantity(q)) => {
                let s = time_step(t, q, op == B::Sub).map_err(q_err)?;
                self.charge_add_like(&[t, q.base_value(), &s])?;
                Value::Time(s)
            }
            // Quantities.
            (B::Add, Value::Quantity(a), Value::Quantity(b)) => {
                let s = a.add(b).map_err(q_err)?;
                self.charge_add_like(&[a.value(), b.value(), s.value()])?;
                Value::Quantity(Rc::new(s))
            }
            (B::Sub, Value::Quantity(a), Value::Quantity(b)) => {
                let s = a.sub(b).map_err(q_err)?;
                self.charge_add_like(&[a.value(), b.value(), s.value()])?;
                Value::Quantity(Rc::new(s))
            }
            (B::Mul, Value::Quantity(a), Value::Quantity(b)) => {
                measure_value(a.mul(b).map_err(q_err)?)
            }
            (B::Div, Value::Quantity(a), Value::Quantity(b)) => {
                measure_value(a.div(b).map_err(q_err)?)
            }
            (B::IntDiv, Value::Quantity(a), Value::Quantity(b)) => {
                Value::Number(Rat::from_int(a.div_floor(b).map_err(q_err)?))
            }
            (B::Mod, Value::Quantity(a), Value::Quantity(b)) => {
                Value::Quantity(Rc::new(a.mod_floor(b).map_err(q_err)?))
            }
            (B::Mul, Value::Quantity(q), Value::Number(n)) => {
                Value::Quantity(Rc::new(q.mul_number(n).map_err(q_err)?))
            }
            // `n * q`: an error names the operands in written order.
            (B::Mul, Value::Number(n), Value::Quantity(q)) => {
                Value::Quantity(Rc::new(Quantity::number_mul(n, q).map_err(q_err)?))
            }
            (B::Div, Value::Quantity(q), Value::Number(n)) => {
                Value::Quantity(Rc::new(q.div_number(n).map_err(q_err)?))
            }
            (B::Div, Value::Number(n), Value::Quantity(q)) => {
                Value::Quantity(Rc::new(Quantity::number_div(n, q).map_err(q_err)?))
            }
            (B::Pow, Value::Quantity(q), Value::Number(n)) => {
                let limit = self.limits().number_digits;
                measure_value(q.pow(n, limit).map_err(q_err)?)
            }
            // A quantity and a number where the kind was known only now (a
            // unit exponent that is not a literal): `kind_mismatch`.
            (B::Add | B::Sub, Value::Quantity(q), Value::Number(_)) => {
                let number = Type::Number.written(self.types());
                return Err(q_err(kind_mismatch(q.kind_name(), number, q)));
            }
            (B::Add | B::Sub, Value::Number(_), Value::Quantity(q)) => {
                let number = Type::Number.written(self.types());
                return Err(q_err(kind_mismatch(number, q.kind_name(), q)));
            }
            _ => return Err(internal("an operator on values the checker refuses")),
        };
        // The number costs of the operations on quantities that the arms
        // above did not charge, and the digit check of every result.
        let charge_other = matches!(
            (op, l, r),
            (
                B::Mul | B::Div | B::IntDiv | B::Mod | B::Pow,
                Value::Quantity(_),
                _
            ) | (B::Mul | B::Div, Value::Number(_), Value::Quantity(_))
        );
        if charge_other {
            let numbers: Vec<&Rat> = [l, r, &out].into_iter().filter_map(shown_number).collect();
            self.budget
                .charge_other_op(&numbers)
                .map_err(|e| Stop::Budget(e, None))?;
        }
        if let Some(n) = shown_number(&out) {
            self.check_digits(n, at)?;
        }
        Ok(out)
    }

    fn charge_add_like(&mut self, numbers: &[&Rat]) -> Result<(), Stop> {
        self.budget
            .charge_add_like(numbers)
            .map_err(|e| Stop::Budget(e, None))
    }

    /// An operation on two numbers, charged from the sizes of the operands
    /// and the result, which is checked against the digit limit. A power is
    /// refused before it is computed when its result must be too long.
    fn numbers(
        &mut self,
        e: &CheckedExpr,
        op: BinaryOp,
        at: Span,
        a: &Rat,
        b: &Rat,
    ) -> Result<Value, Stop> {
        let div0 = |_| -> Stop { Diagnostic::at(ErrorKind::DivisionByZero, at, &[]).into() };
        let limit = self.limits().number_digits;
        let r = match op {
            BinaryOp::Add => a + b,
            BinaryOp::Sub => a - b,
            BinaryOp::Mul => a * b,
            BinaryOp::Div => a.checked_div(b).map_err(div0)?,
            BinaryOp::IntDiv => Rat::from_int(a.div_floor(b).map_err(div0)?),
            BinaryOp::Mod => a.mod_floor(b).map_err(div0)?,
            BinaryOp::Pow => {
                if !a.is_zero() && power_too_large(a, b, limit) {
                    return Err(Stop::Budget(crate::budget::BudgetError::Digits, Some(at)));
                }
                match a.pow(b, limit) {
                    Ok(r) => r,
                    Err(NumError::DivisionByZero) => return Err(div0(NumError::DivisionByZero)),
                    // From stage A1 a power of one half is the exact root:
                    // `2^(1 / 2)` is `sqrt(2)` (library.md section 2). The
                    // exact arithmetic decides, and words any other power
                    // with no exact value as before.
                    Err(NumError::NoExactRoot) => {
                        return self.exact_arith(
                            e,
                            op,
                            at,
                            &Value::Number(a.clone()),
                            &Value::Number(b.clone()),
                        );
                    }
                    Err(_) => {
                        return Err(Stop::Budget(crate::budget::BudgetError::Digits, Some(at)));
                    }
                }
            }
            BinaryOp::And | BinaryOp::Or | BinaryOp::Implies => {
                return Err(internal("a logic operator on numbers"));
            }
        };
        let charged = match op {
            BinaryOp::Add | BinaryOp::Sub => self.budget.charge_add_like(&[a, b, &r]),
            _ => self.budget.charge_other_op(&[a, b, &r]),
        };
        charged.map_err(|e| Stop::Budget(e, None))?;
        self.check_digits(&r, at)?;
        Ok(Value::Number(r))
    }

    /// `value in unit`.
    pub(super) fn convert(&mut self, at: Span, value: &CheckedExpr, unit: &CompoundUnit) -> Out {
        let (v, ev) = self.eval(value)?;
        let out = match &v {
            Value::Quantity(q) => {
                let c = q
                    .convert(unit)
                    .map_err(|err| -> Stop { err.diagnostic(at).into() })?;
                self.budget
                    .charge_other_op(&[q.value(), c.value()])
                    .map_err(|e| Stop::Budget(e, None))?;
                self.check_digits(c.value(), at)?;
                Value::Quantity(Rc::new(c))
            }
            // A plain number in a unit with no dimension stays the number:
            // the result has the type `Number`.
            Value::Number(_) | Value::Exact(_) => v.clone(),
            _ => return Err(internal("in after a value that is no quantity")),
        };
        self.charge_value(&out)?;
        Ok((out, ev))
    }

    // -- Collections and choices ----------------------------------------------

    pub(super) fn field(&mut self, base: &CheckedExpr, name: &str, index: Option<usize>) -> Out {
        let (v, ev) = self.eval(base)?;
        let Value::Record(r) = &v else {
            return Err(internal("a field of a value that is no record"));
        };
        let found = match index {
            Some(i) => r.fields().get(i).map(|(_, v)| v),
            None => r.get(name),
        };
        match found {
            Some(f) => Ok((f.clone(), ev)),
            None => Err(internal("a field the record does not have")),
        }
    }

    pub(super) fn list(&mut self, at: Span, items: &[CheckedExpr]) -> Out {
        let mut out = Vec::with_capacity(items.len());
        let mut ev = Ev::computed();
        for item in items {
            let (v, iev) = self.eval(item)?;
            ev.combine(&iev);
            out.push(v);
        }
        self.probe_items(at, items.iter().map(|i| &i.ty).zip(out.iter()))?;
        let v = Value::list(out);
        self.charge_value(&v)?;
        Ok((v, ev))
    }

    pub(super) fn record(&mut self, at: Span, fields: &[(Ident, CheckedExpr)]) -> Out {
        let mut out = Vec::with_capacity(fields.len());
        let mut ev = Ev::computed();
        for (name, e) in fields {
            let (v, fev) = self.eval(e)?;
            ev.combine(&fev);
            out.push((name.clone(), v));
        }
        self.probe_items(
            at,
            fields
                .iter()
                .map(|(_, e)| &e.ty)
                .zip(out.iter().map(|(_, v)| v)),
        )?;
        let v = Value::record(out);
        self.charge_value(&v)?;
        Ok((v, ev))
    }

    /// `{k: v, …}`. The same key twice is `invalid_argument` at the second.
    pub(super) fn map(&mut self, at: Span, entries: &[(CheckedExpr, CheckedExpr)]) -> Out {
        let mut out = BTreeMap::new();
        let mut ev = Ev::computed();
        for (ke, ve) in entries {
            let (k, kev) = self.eval(ke)?;
            ev.combine(&kev);
            let (v, vev) = self.eval(ve)?;
            ev.combine(&vev);
            if out.contains_key(&k) {
                let found = format!("{} twice", k.answer_text(self.types()));
                return Err(Diagnostic::at(ErrorKind::InvalidArgument, ke.span, &[])
                    .message(0, &[MAP_WHAT, MAP_NEEDS, &found])
                    .into());
            }
            self.probe_items(at, [(&ke.ty, &k), (&ve.ty, &v)].into_iter())?;
            out.insert(k, v);
        }
        let v = Value::Map(Rc::new(out));
        self.charge_value(&v)?;
        Ok((v, ev))
    }

    /// `lo..hi`: each end must be whole (`not_a_whole_number`, at `..`).
    pub(super) fn range(
        &mut self,
        at: Span,
        lo: &CheckedExpr,
        hi: &CheckedExpr,
        checks: [Accept; 2],
    ) -> Out {
        let (l, mut ev) = self.eval(lo)?;
        let (h, hev) = self.eval(hi)?;
        ev.combine(&hev);
        let _ = checks;
        let mut ends = Vec::with_capacity(2);
        for v in [&l, &h] {
            let Value::Number(n) = v else {
                if matches!(v, Value::Exact(_)) {
                    let found = v.answer_text(self.types());
                    return Err(Diagnostic::at(
                        ErrorKind::NotAWholeNumber,
                        at,
                        &[RANGE_WHAT, &found],
                    )
                    .into());
                }
                return Err(internal("a range end that is no number"));
            };
            match n.to_int() {
                Some(i) => ends.push(i),
                None => {
                    let found = v.answer_text(self.types());
                    return Err(Diagnostic::at(
                        ErrorKind::NotAWholeNumber,
                        at,
                        &[RANGE_WHAT, &found],
                    )
                    .into());
                }
            }
        }
        let (Some(hi), Some(lo)) = (ends.pop(), ends.pop()) else {
            return Err(internal("a range without two ends"));
        };
        let v = Value::Range(lo, hi);
        self.charge_value(&v)?;
        Ok((v, ev))
    }

    /// `if cond then a else b`: the condition's evidence is part of the
    /// value's, since it selected it.
    // `?` leaves more temporaries on a debug frame than a `match`.
    #[allow(clippy::question_mark)]
    #[inline(never)]
    pub(super) fn if_to(&mut self, e: &CheckedExpr, dst: &mut Value) -> Result<Ev, Stop> {
        let crate::check::CheckedKind::If {
            cond,
            then,
            otherwise,
        } = &e.kind
        else {
            return Err(internal("an if expected"));
        };
        let (b, ev) = match self.decide(cond) {
            Ok(d) => d,
            Err(s) => return Err(s),
        };
        match self.eval_to(if b { then } else { otherwise }, dst) {
            Ok(vev) => Ok(ev.combined(&vev)),
            Err(s) => Err(s),
        }
    }

    /// The nesting of the list that `find` or `search` gives, as
    /// [`Interp::probe_items`] checks a list written out.
    fn probe_result(&mut self, e: &CheckedExpr, v: &Value) -> Result<(), Stop> {
        match (v, &e.ty) {
            (Value::List(items), crate::types::Type::List(t)) => {
                self.probe_items(e.span, items.iter().map(|x| (&**t, x)))
            }
            _ => Ok(()),
        }
    }

    /// `find`, `count`, `all`, `some`: through `search`. The node's value
    /// itself is charged here; the records of `find` by the walk.
    pub(super) fn quantified(&mut self, e: &CheckedExpr) -> Out {
        let q = crate::search::quantified(self, e)?;
        self.probe_result(e, &q.value)?;
        self.charge_value(&q.value)?;
        Ok((q.value, Ev::from_evidence(q.evidence)))
    }

    /// `search`: through `search`. The path list itself is charged here.
    pub(super) fn search_form(&mut self, e: &CheckedExpr, s: &Search) -> Out {
        let (v, ev) = crate::search::search(self, e, s)?;
        self.probe_result(e, &v)?;
        self.charge_value(&v)?;
        Ok((v, Ev::from_evidence(ev)))
    }
}

/// `kind_mismatch` between a quantity and a plain number.
fn kind_mismatch(left: String, right: String, q: &Quantity) -> QuantityError {
    Problem::KindMismatch {
        left,
        right,
        temperature: q.dimension().involves_temperature(),
    }
    .into()
}

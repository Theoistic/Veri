//! Types of let-bindings and expressions.
//!
//! [`Checker::expr`] checks one expression and gives its checked node. The
//! children are always checked first, so an error inside an operand is found
//! even when the operator fails too; the earliest one is reported.
//!
//! The arithmetic rules are in one place, [`Checker::arith_type`]: a new
//! operand type (the `Formula` of algebra) is a new arm there.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::library::{
    BaseKind, CompoundUnit, Dimension, Measure, Quantity, QuantityError, dim_add, dim_compare,
    dim_convert, dim_date_step, dim_div, dim_div_mod, dim_mul, dim_pow, dim_sub, dim_time_step,
};
use crate::num::{NumError, Rat};
use crate::syntax::ast::{
    self, BinaryOp, CompareOp, Expr, ExprKind, Ident, Quantifier, UnaryOp, UnitExpr, UnitOp,
};
use crate::syntax::{Diagnostic, ErrorKind, NESTING_LIMIT, Span, print_unit};
use crate::types::{Accept, Type, accepts, common, has_order, is_finite_domain};
use crate::value::Value;

use super::Checker;
use super::tree::Callee;
use super::tree::{
    Binder, Bound, CheckedExpr, CheckedKind, Domain, Estimate, EstimateEquation, FlatStep, Link,
    Origin, RANGE_WHAT, Repeat, RepeatControl, Search,
};

/// The digits of an `estimate` that says none (language-design.md).
const DEFAULT_DIGITS: u32 = 6;
/// The most digits an `estimate` may ask for.
const MAX_DIGITS: u32 = 1000;
/// Fill-ins of `invalid_argument` for `to N digits` (output.md section 5).
const DIGITS_WHAT: &str = "digits";
const DIGITS_NEEDS: &str = "a whole number from 1 to 1000";
/// The fill-in of `math_not_installed` for `estimate`.
const ESTIMATE_WORD: &str = "estimate";

/// A `Duration` kind.
fn duration() -> Type {
    Type::Quantity(Dimension::base(BaseKind::Duration))
}

/// The type a quantity or number has as a kind, for the unit rules: a
/// number has no dimension.
fn dimension_of(t: &Type) -> Option<Dimension> {
    match t {
        Type::Quantity(d) => Some(d.clone()),
        t if t.is_numeric() => Some(Dimension::none()),
        _ => None,
    }
}

/// A quantity of `d`, or a plain number when `d` has no dimension.
fn quantity_type(d: Dimension) -> Type {
    if d.is_none() {
        Type::Number
    } else {
        Type::Quantity(d)
    }
}

/// The type of the state of `repeat` and `search`: the start's type with
/// every `Int` and `Nat` in it widened to `Number`.
fn widen(t: &Type) -> Type {
    match t {
        Type::Int | Type::Nat => Type::Number,
        Type::List(x) => Type::list(widen(x)),
        Type::Set(x) => Type::set(widen(x)),
        Type::Map(k, v) => Type::map(widen(k), widen(v)),
        Type::Record(fields) => Type::Record(
            fields
                .iter()
                .map(|(n, t)| (n.clone(), widen(t)))
                .collect::<Vec<_>>()
                .into(),
        ),
        Type::Range => Type::list(Type::Number),
        other => other.clone(),
    }
}

/// The state type `state` with each unknown item type ([`Type::Any`], from an
/// empty start such as `[]` or `{}`) filled in from the step's type `step`,
/// which `state` accepts; every other part of `state` is kept.
fn fill_state(state: &Type, step: &Type) -> Type {
    match (state, step) {
        (Type::Any, t) => widen(t),
        (Type::List(a), Type::List(b)) => Type::list(fill_state(a, b)),
        (Type::List(a), Type::Range) => Type::list(fill_state(a, &Type::Number)),
        (Type::Set(a), Type::Set(b)) => Type::set(fill_state(a, b)),
        (Type::Map(ak, av), Type::Map(bk, bv)) => Type::map(fill_state(ak, bk), fill_state(av, bv)),
        (Type::Record(a), Type::Record(b)) if a.len() == b.len() => Type::Record(
            a.iter()
                .zip(b.iter())
                .map(|((n, at), (_, bt))| (n.clone(), fill_state(at, bt)))
                .collect::<Vec<_>>()
                .into(),
        ),
        (other, _) => other.clone(),
    }
}

/// How many unknown item types ([`Type::Any`]) a type has.
fn unknowns(t: &Type) -> usize {
    match t {
        Type::Any => 1,
        Type::List(x) | Type::Set(x) => unknowns(x),
        Type::Map(k, v) => unknowns(k).saturating_add(unknowns(v)),
        Type::Record(fields) => fields
            .iter()
            .fold(0, |n, (_, t)| n.saturating_add(unknowns(t))),
        _ => 0,
    }
}

/// How many times the step of a `repeat` or `search` may be checked again
/// with a filled-in state type, in one program, so that nested forms cannot
/// make the check take exponential time; past it a form whose
/// state type is not settled is refused.
const ALL_STATE_RECHECKS: u32 = 1024;

/// Why an arithmetic operator does not apply.
enum ArithError {
    /// `wrong_type`: expected, found.
    Wrong(Type, Type),
    /// `wrong_type` with an expected type that is a kind name.
    WrongKind(String, Type),
    /// An error of the unit rules.
    Unit(crate::library::QuantityError),
    /// `text + x` with `x` of this type, no text: `wrong_type` with the hint
    /// `write text(x)`.
    NotText(Type),
}

/// The error of a temperature multiplied or divided by a number, when the
/// temperature is a quantity literal, whose unit the checker knows (units.md
/// section 7: only a temperature in `K` may be): the error the evaluator
/// gives, from the same library function. With any other operand only the
/// evaluator knows the unit, since the type holds the kind alone.
fn temperature_scaled(op: BinaryOp, lhs: &CheckedExpr, rhs: &CheckedExpr) -> Option<QuantityError> {
    let literal = |e: &CheckedExpr| match &e.kind {
        CheckedKind::Quantity {
            value: Value::Quantity(q),
            ..
        } if q.dimension().is_temperature() => Some(q.clone()),
        _ => None,
    };
    let one = Rat::from_i64(1);
    match op {
        BinaryOp::Mul if rhs.ty.is_numeric() => literal(lhs)?.mul_number(&one).err(),
        BinaryOp::Mul if lhs.ty.is_numeric() => Quantity::number_mul(&one, &*literal(rhs)?).err(),
        BinaryOp::Div if rhs.ty.is_numeric() => literal(lhs)?.div_number(&one).err(),
        _ => None,
    }
}

/// Whether a node builds a value out of others, so that its type may nest
/// one level more than theirs: a list, record or map written out, a list
/// building, `find`, `search`, or a library call.
fn builds_levels(kind: &CheckedKind) -> bool {
    match kind {
        CheckedKind::List(_)
        | CheckedKind::Record(_)
        | CheckedKind::Map(_)
        | CheckedKind::Build { .. }
        | CheckedKind::Quantified { .. }
        | CheckedKind::Search(_) => true,
        CheckedKind::Call(call) => matches!(call.callee, Callee::Library { .. }),
        _ => false,
    }
}

impl Checker<'_> {
    /// The node for `e` with this kind and type.
    fn node(&self, e: &Expr, kind: CheckedKind, ty: Type) -> CheckedExpr {
        CheckedExpr {
            kind,
            ty,
            span: e.span,
            origin: Origin::new(self.tree.clone(), e.span),
        }
    }

    /// Checks an expression.
    pub(super) fn expr(&mut self, e: &Expr) -> CheckedExpr {
        // Only the whole expression of an `answer` may be an `estimate`.
        let estimate_ok = std::mem::replace(&mut self.estimate_ok, false);
        let (kind, ty) = self.kind_of(e, estimate_ok);
        if builds_levels(&kind) && ty.nesting(NESTING_LIMIT) > NESTING_LIMIT {
            // A value of this type would nest deeper than a value may
            // (`value::NESTING_CAP`): the evaluator's error, found now.
            self.report(Diagnostic::at(ErrorKind::TooDeep, e.span, &[]));
            return self.node(e, CheckedKind::Invalid, Type::Any);
        }
        self.node(e, kind, ty)
    }

    /// The kind and type of an expression. Every arm is one call, so that the
    /// frame of this function, which is on the stack once per level of
    /// nesting, stays small.
    fn kind_of(&mut self, e: &Expr, estimate_ok: bool) -> (CheckedKind, Type) {
        match &e.kind {
            ExprKind::Number(text) => self.number_node(text, e.span),
            ExprKind::Text(t) => (CheckedKind::Text(Rc::from(&**t)), Type::Text),
            ExprKind::Bool(b) => (CheckedKind::Bool(*b), Type::Bool),
            ExprKind::Name(id) if id.as_str() == "pi" => self.symbol_value("pi"),
            ExprKind::Name(id) => self.value_name(id),
            ExprKind::Call { callee, args } => self.call(e, callee, args),
            ExprKind::Field { base, field } => self.field(base, field),
            ExprKind::Unary { op, arg } => self.unary(e, *op, arg),
            ExprKind::Binary { op, lhs, rhs } => self.binary(op.kind, op.span, lhs, rhs),
            ExprKind::Flat { first, rest } => self.flat(first, rest),
            ExprKind::Chain { first, rest } => self.chain(first, rest),
            ExprKind::Contains {
                op,
                collection,
                item,
            } => self.contains(op.span, collection, item),
            ExprKind::List(items) => self.list(items),
            ExprKind::Record(fields) => self.record(fields),
            ExprKind::Map(entries) => self.map(entries),
            ExprKind::Range { lo, hi } => self.range(lo, hi, false),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => self.if_expr(cond, then, otherwise),
            ExprKind::Build {
                item,
                binders,
                filter,
            } => self.build(item, binders, filter.as_deref()),
            ExprKind::Quantified { .. } => self.quantified_kind(e, false),
            ExprKind::Repeat(r) => self.repeat(r),
            ExprKind::Search(s) => self.search(s),
            ExprKind::Estimate(est) => self.estimate(e, est, estimate_ok),
            ExprKind::Quantity { number, unit } => self.quantity(e, number, unit),
            ExprKind::Convert { value, unit } => self.convert(value, unit),
            ExprKind::Solve {
                equations,
                unknowns,
                system,
            } => self.solve_kind(e, equations, unknowns, *system),
            ExprKind::Differentiate { formula, unknown } => {
                self.differentiate_kind(e, formula, unknown)
            }
            ExprKind::With {
                formula,
                symbol,
                value,
            } => self.with_kind(formula, symbol, value),
        }
    }

    fn number_node(&mut self, text: &str, span: Span) -> (CheckedKind, Type) {
        match self.number(text, span) {
            Some(value) => {
                let ty = if value.is_whole() {
                    Type::Int
                } else {
                    Type::Number
                };
                let written = Rc::from(text);
                (CheckedKind::Number { value, written }, ty)
            }
            None => (CheckedKind::Invalid, Type::Any),
        }
    }

    fn if_expr(&mut self, cond: &Expr, then: &Expr, otherwise: &Expr) -> (CheckedKind, Type) {
        let cond = self.expr(cond);
        self.expect_bool(&cond);
        let then = self.expr(then);
        let otherwise = self.expr(otherwise);
        let ty = self.join(&then.ty, &otherwise.ty, otherwise.span);
        (
            CheckedKind::If {
                cond: Box::new(cond),
                then: Box::new(then),
                otherwise: Box::new(otherwise),
            },
            ty,
        )
    }

    fn build(
        &mut self,
        item: &Expr,
        binders: &[ast::Binder],
        filter: Option<&Expr>,
    ) -> (CheckedKind, Type) {
        let mark = self.begin_scope();
        let binders = self.binders(binders, false);
        let filter = filter.map(|f| {
            let f = self.expr(f);
            self.expect_bool(&f);
            Box::new(f)
        });
        let item = self.expr(item);
        self.end_scope(mark);
        let ty = Type::list(item.ty.clone());
        (
            CheckedKind::Build {
                item: Box::new(item),
                binders,
                filter,
            },
            ty,
        )
    }

    /// A number literal, converted with the digit limit.
    pub(super) fn number(&mut self, text: &str, span: Span) -> Option<Rat> {
        let limit = self.scope.limits.number_digits;
        match Rat::parse_literal(text, limit) {
            Ok(r) => Some(r),
            Err(NumError::TooLarge) => {
                self.report(Diagnostic::at(
                    ErrorKind::NumberTooLarge,
                    span,
                    &[&limit.to_string()],
                ));
                None
            }
            Err(_) => {
                self.report(Diagnostic::at(ErrorKind::BadNumber, span, &[text]));
                None
            }
        }
    }

    /// `wrong_type` unless the condition is a truth value.
    pub(super) fn expect_bool(&mut self, e: &CheckedExpr) {
        if !matches!(e.ty, Type::Bool | Type::Any) {
            self.wrong_type(&Type::Bool, &e.ty, e.span);
        }
    }

    /// `wrong_type`: `expected …, found …`.
    pub(super) fn wrong_type(&mut self, expected: &Type, found: &Type, at: Span) {
        let (e, f) = (expected.written(&self.types), found.written(&self.types));
        self.report(Diagnostic::at(ErrorKind::WrongType, at, &[&e, &f]));
    }

    /// The error for two types that should be one: `kind_mismatch` when both
    /// are quantities or numbers and one is a quantity, otherwise
    /// `wrong_type`.
    pub(super) fn mismatch(&mut self, expected: &Type, found: &Type, at: Span) {
        let quantity = matches!(expected, Type::Quantity(_)) || matches!(found, Type::Quantity(_));
        if quantity
            && let (Some(a), Some(b)) = (dimension_of(expected), dimension_of(found))
            && let Err(e) = dim_compare(&a, &b)
        {
            self.report(e.diagnostic(at));
            return;
        }
        self.wrong_type(expected, found, at);
    }

    /// The common type of two branches or items, or the first with an error.
    fn join(&mut self, a: &Type, b: &Type, at: Span) -> Type {
        match common(a, b) {
            Some(t) => t,
            None => {
                self.mismatch(a, b, at);
                a.clone()
            }
        }
    }

    // -- Names and fields -----------------------------------------------------

    fn field(&mut self, base: &Expr, field: &Ident) -> (CheckedKind, Type) {
        let base = self.expr(base);
        let found = match &base.ty {
            Type::Record(fields) => fields
                .iter()
                .position(|(n, _)| n == field)
                .and_then(|i| fields.get(i).map(|(_, t)| (i, t.clone()))),
            _ => None,
        };
        match found {
            Some((index, ty)) => (
                CheckedKind::Field {
                    base: Box::new(base),
                    field: field.clone(),
                    index: Some(index),
                },
                ty,
            ),
            None if matches!(base.ty, Type::Any) => (
                CheckedKind::Field {
                    base: Box::new(base),
                    field: field.clone(),
                    index: None,
                },
                Type::Any,
            ),
            None => {
                let printed = base.print();
                let mut d = Diagnostic::at(
                    ErrorKind::UnknownField,
                    field.span,
                    &[&printed, field.as_str()],
                );
                if let Type::Record(fields) = &base.ty
                    && let Some(near) = crate::syntax::nearest(
                        field.as_str(),
                        fields.iter().map(|(n, _)| n.as_str()),
                    )
                {
                    d = d.hint(0, &[near]);
                } else if matches!(base.ty, Type::Solutions) {
                    d = d.hint(1, &[&printed, field.as_str()]);
                }
                self.report(d);
                (CheckedKind::Invalid, Type::Any)
            }
        }
    }

    // -- Operators ------------------------------------------------------------

    fn unary(&mut self, e: &Expr, op: UnaryOp, arg: &Expr) -> (CheckedKind, Type) {
        let arg = self.expr(arg);
        let op_span = Span::new(e.span.start, e.span.start.saturating_add(1));
        let ty = match (op, &arg.ty) {
            (_, Type::Any) => Type::Any,
            (UnaryOp::Not, Type::Bool) => Type::Bool,
            // `-` before a whole-number literal is a literal of type `Int`.
            (UnaryOp::Neg, Type::Int) if matches!(arg.kind, CheckedKind::Number { .. }) => {
                Type::Int
            }
            (UnaryOp::Neg, t) if t.is_numeric() => Type::Number,
            (UnaryOp::Neg, Type::Formula) => Type::Formula,
            (UnaryOp::Neg, Type::Quantity(d)) => Type::Quantity(d.clone()),
            (UnaryOp::Not, found) => {
                let found = found.clone();
                self.wrong_type(&Type::Bool, &found, e.span);
                Type::Any
            }
            (UnaryOp::Neg, found) => {
                let found = found.clone();
                self.wrong_type(&Type::Number, &found, e.span);
                Type::Any
            }
        };
        (
            CheckedKind::Unary {
                op,
                op_span,
                arg: Box::new(arg),
            },
            ty,
        )
    }

    fn binary(
        &mut self,
        op: BinaryOp,
        op_span: Span,
        lhs: &Expr,
        rhs: &Expr,
    ) -> (CheckedKind, Type) {
        let lhs = self.expr(lhs);
        let rhs = self.expr(rhs);
        let ty = self.binary_type(op, op_span, &lhs, &rhs);
        (
            CheckedKind::Binary {
                op,
                op_span,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            ty,
        )
    }

    /// A flat chain, checked as the left-grouped tree it stands for: the
    /// operands in written order, each node's type after its right operand,
    /// with the errors that tree gives. Iterative, however long the chain.
    fn flat(&mut self, first: &Expr, rest: &[ast::FlatLink]) -> (CheckedKind, Type) {
        let first = self.expr(first);
        let mut links: Vec<FlatStep> = Vec::with_capacity(rest.len());
        for link in rest {
            let rhs = self.expr(&link.rhs);
            let prefix = links
                .last()
                .map(|before| first.prefix_stand_in(before.rhs.span, before.ty.clone()));
            let lhs = prefix.as_ref().unwrap_or(&first);
            let ty = self.binary_type(link.op.kind, link.op.span, lhs, &rhs);
            links.push(FlatStep {
                op: link.op.kind,
                op_span: link.op.span,
                rhs,
                ty,
            });
        }
        let ty = links.last().map_or(Type::Any, |l| l.ty.clone());
        (
            CheckedKind::Flat {
                first: Box::new(first),
                links,
            },
            ty,
        )
    }

    /// The type of `lhs op rhs`, with the error when the operator does not
    /// apply.
    fn binary_type(
        &mut self,
        op: BinaryOp,
        op_span: Span,
        lhs: &CheckedExpr,
        rhs: &CheckedExpr,
    ) -> Type {
        match op {
            BinaryOp::And | BinaryOp::Or | BinaryOp::Implies => {
                let bad = [&lhs.ty, &rhs.ty]
                    .into_iter()
                    .find(|t| !matches!(t, Type::Bool | Type::Any))
                    .cloned();
                match bad {
                    Some(found) => {
                        self.wrong_type(&Type::Bool, &found, op_span);
                        Type::Any
                    }
                    None => Type::Bool,
                }
            }
            BinaryOp::Pow => self.power_type(lhs, rhs, op_span),
            _ => match self.arith_type(op, &lhs.ty, &rhs.ty) {
                Ok(t) => match temperature_scaled(op, lhs, rhs) {
                    Some(err) => {
                        self.report(err.diagnostic(op_span));
                        Type::Any
                    }
                    None => t,
                },
                Err(ArithError::NotText(found)) => {
                    let (e, f) = (Type::Text.written(&self.types), found.written(&self.types));
                    let printed = rhs.print();
                    self.report(
                        Diagnostic::at(ErrorKind::WrongType, op_span, &[&e, &f])
                            .hint(0, &[&printed]),
                    );
                    Type::Any
                }
                Err(err) => {
                    self.arith_error(err, op_span);
                    Type::Any
                }
            },
        }
    }

    fn arith_error(&mut self, err: ArithError, at: Span) {
        match err {
            ArithError::Wrong(e, f) => self.wrong_type(&e, &f, at),
            ArithError::NotText(f) => self.wrong_type(&Type::Text, &f, at),
            ArithError::WrongKind(e, f) => {
                let f = f.written(&self.types);
                self.report(Diagnostic::at(ErrorKind::WrongType, at, &[&e, &f]));
            }
            ArithError::Unit(e) => self.report(e.diagnostic(at)),
        }
    }

    /// The type of `l op r` for `+`, `-`, `*`, `/`, `div` and `mod`
    /// (implementation guide sections 6.2 and 6.3a; library.md section 5).
    /// The one place the arithmetic rules are written.
    fn arith_type(&self, op: BinaryOp, l: &Type, r: &Type) -> Result<Type, ArithError> {
        use BinaryOp as B;
        if matches!(l, Type::Any) || matches!(r, Type::Any) {
            return Ok(Type::Any);
        }
        let unit = ArithError::Unit;
        let formula_or_number = |t: &Type| t.is_numeric() || *t == Type::Formula;
        // `+` joins two texts, and two lists with a range as a list of whole
        // numbers (language-design.md, "Syntax rules").
        let as_list = |t: &Type| match t {
            Type::Range => Some(Type::list(Type::Int)),
            Type::List(_) => Some(t.clone()),
            _ => None,
        };
        if op == B::Add {
            match (l, as_list(l)) {
                (Type::Text, _) if *r == Type::Text => return Ok(Type::Text),
                (Type::Text, _) => return Err(ArithError::NotText(r.clone())),
                (_, Some(a)) => {
                    let Some(b) = as_list(r) else {
                        return Err(ArithError::Wrong(a, r.clone()));
                    };
                    return common(&a, &b).ok_or(ArithError::Wrong(a, b));
                }
                _ => {}
            }
        }
        match (l, r) {
            // Formulas, with a number as a formula (guide section 6.2).
            (Type::Formula, b) | (b, Type::Formula) if formula_or_number(b) => match op {
                B::Add | B::Sub | B::Mul | B::Div => Ok(Type::Formula),
                _ => Err(ArithError::Wrong(Type::Number, Type::Formula)),
            },
            // A formula with a quantity is taken as a number, turned into one
            // when the program runs.
            (Type::Formula, Type::Quantity(_)) => self.arith_type(op, &Type::Number, r),
            (Type::Quantity(_), Type::Formula) => self.arith_type(op, l, &Type::Number),
            // Numbers.
            (a, b) if a.is_numeric() && b.is_numeric() => Ok(match op {
                B::IntDiv => Type::Int,
                _ => Type::Number,
            }),
            // Dates, moments and times.
            (Type::Date, Type::Date) | (Type::Moment, Type::Moment) | (Type::Time, Type::Time)
                if op == B::Sub =>
            {
                Ok(duration())
            }
            (Type::Date | Type::Moment, Type::Quantity(d)) if matches!(op, B::Add | B::Sub) => {
                dim_date_step(d).map_err(unit)?;
                Ok(l.clone())
            }
            (Type::Time, Type::Quantity(d)) if matches!(op, B::Add | B::Sub) => {
                dim_time_step(d).map_err(unit)?;
                Ok(Type::Time)
            }
            (Type::Date | Type::Moment | Type::Time, found) if matches!(op, B::Add | B::Sub) => {
                Err(ArithError::WrongKind(
                    duration().written(&self.types),
                    found.clone(),
                ))
            }
            // Quantities, with a plain number as a quantity of no dimension.
            (Type::Quantity(_), _) | (_, Type::Quantity(_)) => {
                let (Some(dl), Some(dr)) = (dimension_of(l), dimension_of(r)) else {
                    return Err(self.arith_wrong(op, l, r));
                };
                match op {
                    B::Add => Ok(quantity_type(dim_add(&dl, &dr).map_err(unit)?)),
                    B::Sub => Ok(quantity_type(dim_sub(&dl, &dr).map_err(unit)?)),
                    B::Mul => Ok(quantity_type(dim_mul(&dl, &dr).map_err(unit)?)),
                    B::Div => Ok(quantity_type(dim_div(&dl, &dr).map_err(unit)?)),
                    B::IntDiv | B::Mod => {
                        // Two quantities of one kind; any other pair is
                        // `wrong_type` (library.md section 2).
                        if dl.is_none() || dr.is_none() {
                            return Err(self.arith_wrong(op, l, r));
                        }
                        let d = dim_div_mod(&dl, &dr).map_err(unit)?;
                        Ok(if op == B::IntDiv {
                            Type::Int
                        } else {
                            Type::Quantity(d)
                        })
                    }
                    B::Pow | B::And | B::Or | B::Implies => Err(self.arith_wrong(op, l, r)),
                }
            }
            _ => Err(self.arith_wrong(op, l, r)),
        }
    }

    /// `wrong_type` for an arithmetic operator: the left operand names what
    /// is expected when it can take part, otherwise a number is expected of
    /// it.
    fn arith_wrong(&self, op: BinaryOp, l: &Type, r: &Type) -> ArithError {
        match l {
            Type::Quantity(d)
                if matches!(
                    op,
                    BinaryOp::Add | BinaryOp::Sub | BinaryOp::IntDiv | BinaryOp::Mod
                ) =>
            {
                ArithError::WrongKind(d.kind_name(), r.clone())
            }
            Type::Quantity(_) => ArithError::Wrong(Type::Number, r.clone()),
            t if t.is_numeric() => ArithError::Wrong(Type::Number, r.clone()),
            Type::Formula => ArithError::Wrong(Type::Formula, r.clone()),
            _ => ArithError::Wrong(Type::Number, l.clone()),
        }
    }

    /// The type of `l ^ r`. A quantity takes a whole-number exponent; its
    /// kind is known before the program runs only when the exponent is a
    /// literal (implementation guide section 6.3a), and is otherwise left to
    /// the evaluator.
    fn power_type(&mut self, lhs: &CheckedExpr, rhs: &CheckedExpr, at: Span) -> Type {
        match (&lhs.ty, &rhs.ty) {
            (Type::Any, _) | (_, Type::Any) => Type::Any,
            (a, b) if a.is_numeric() && b.is_numeric() => Type::Number,
            (Type::Formula, b) | (b, Type::Formula) if b.is_numeric() || *b == Type::Formula => {
                Type::Formula
            }
            (Type::Quantity(d), b) if b.is_numeric() => {
                let Some(Value::Number(n)) = rhs.literal() else {
                    return Type::Any;
                };
                if n.is_whole() {
                    let e = n.to_int().and_then(|i| i.to_i64()).unwrap_or(i64::MAX);
                    match dim_pow(d, e) {
                        Ok(d) => quantity_type(d),
                        Err(err) => {
                            self.report(err.diagnostic(at));
                            Type::Any
                        }
                    }
                } else {
                    // The evaluator's own error for this power, raised now.
                    let limit = self.scope.limits.number_digits;
                    if let Err(err) =
                        Quantity::of(Rat::one(), d.base_unit()).and_then(|q| q.pow(&n, limit))
                    {
                        self.report(err.diagnostic(at));
                    }
                    Type::Any
                }
            }
            (a, b) => {
                let found = if a.is_numeric() || matches!(a, Type::Quantity(_)) {
                    b.clone()
                } else {
                    a.clone()
                };
                self.wrong_type(&Type::Number, &found, at);
                Type::Any
            }
        }
    }

    /// Whether `l op r` compares: one type on each side (quantities of one
    /// kind), and an order for `<` and the others.
    fn compare(&mut self, op: CompareOp, l: &Type, r: &Type, at: Span) {
        if matches!(l, Type::Any) || matches!(r, Type::Any) {
            return;
        }
        match common(l, r) {
            None => self.mismatch(l, r, at),
            Some(t) => {
                let ordered = !matches!(op, CompareOp::Eq | CompareOp::Ne);
                // A formula is ordered by its value; one with symbols left is
                // `symbols_left` when the program runs (output.md section 5).
                if ordered && !has_order(&t) && t != Type::Formula {
                    let w = t.written(&self.types);
                    self.report(Diagnostic::at(ErrorKind::NotComparable, at, &[&w]));
                }
            }
        }
    }

    fn chain(&mut self, first: &Expr, rest: &[ast::ChainLink]) -> (CheckedKind, Type) {
        let first = self.expr(first);
        let mut links = Vec::with_capacity(rest.len());
        let mut prev = first.ty.clone();
        for link in rest {
            let rhs = self.expr(&link.rhs);
            self.compare(link.op.kind, &prev, &rhs.ty, link.op.span);
            prev = rhs.ty.clone();
            links.push(Link {
                op: link.op.kind,
                op_span: link.op.span,
                rhs,
            });
        }
        (
            CheckedKind::Chain {
                first: Box::new(first),
                links,
            },
            Type::Bool,
        )
    }

    fn contains(&mut self, op_span: Span, collection: &Expr, item: &Expr) -> (CheckedKind, Type) {
        let collection = self.expr(collection);
        let item = self.expr(item);
        let (c, i) = (collection.ty.clone(), item.ty.clone());
        match &c {
            Type::Any => {}
            _ if matches!(i, Type::Any) => {}
            Type::List(t) | Type::Set(t) | Type::Map(t, _) => {
                if common(t, &i).is_none() {
                    self.mismatch(t, &i, op_span);
                }
            }
            Type::Range => {
                if !i.is_numeric() {
                    self.wrong_type(&Type::Int, &i, op_span);
                }
            }
            Type::Text => {
                if i != Type::Text {
                    self.wrong_type(&Type::Text, &i, op_span);
                }
            }
            other => {
                let expected = Type::list(i.clone());
                let other = other.clone();
                self.wrong_type(&expected, &other, op_span);
            }
        }
        (
            CheckedKind::Contains {
                op_span,
                collection: Box::new(collection),
                item: Box::new(item),
            },
            Type::Bool,
        )
    }

    // -- Collections ----------------------------------------------------------

    fn list(&mut self, items: &[ast::Item<Expr>]) -> (CheckedKind, Type) {
        let mut out = Vec::with_capacity(items.len());
        let mut ty: Option<Type> = None;
        for item in items {
            let c = self.expr(&item.item);
            ty = Some(match ty {
                None => c.ty.clone(),
                Some(acc) => self.join(&acc, &c.ty, c.span),
            });
            out.push(c);
        }
        (CheckedKind::List(out), Type::list(ty.unwrap_or(Type::Any)))
    }

    fn record(&mut self, fields: &[ast::Item<(Ident, Expr)>]) -> (CheckedKind, Type) {
        let mut out: Vec<(Ident, CheckedExpr)> = Vec::with_capacity(fields.len());
        // The first place each name was written, for `name_taken`.
        let mut first: BTreeMap<&str, Span> = BTreeMap::new();
        for f in fields {
            let (name, value) = &f.item;
            match first.get(name.as_str()) {
                Some(earlier) => {
                    let earlier = *earlier;
                    self.taken_at_line(name, earlier);
                }
                None => {
                    first.insert(name.as_str(), name.span);
                }
            }
            let value = self.expr(value);
            out.push((name.clone(), value));
        }
        let ty = Type::Record(
            out.iter()
                .map(|(n, e)| (n.clone(), e.ty.clone()))
                .collect::<Vec<_>>()
                .into(),
        );
        (CheckedKind::Record(out), ty)
    }

    fn map(&mut self, entries: &[ast::Item<(Expr, Expr)>]) -> (CheckedKind, Type) {
        let mut out: Vec<(CheckedExpr, CheckedExpr)> = Vec::with_capacity(entries.len());
        let mut key_ty: Option<Type> = None;
        let mut value_ty: Option<Type> = None;
        let mut literal_keys: BTreeSet<Value> = BTreeSet::new();
        for entry in entries {
            let (k, v) = &entry.item;
            let k = self.expr(k);
            let v = self.expr(v);
            key_ty = Some(match key_ty {
                None => k.ty.clone(),
                Some(acc) => self.join(&acc, &k.ty, k.span),
            });
            value_ty = Some(match value_ty {
                None => v.ty.clone(),
                Some(acc) => self.join(&acc, &v.ty, v.span),
            });
            // The same literal key twice (implementation guide section 6.1).
            if let Some(lit) = k.literal() {
                if literal_keys.contains(&lit) {
                    let printed = lit.full_text(&self.types);
                    self.report(
                        Diagnostic::at(ErrorKind::InvalidArgument, k.span, &[])
                            .message(0, &["a map", "different keys", &format!("{printed} twice")]),
                    );
                } else {
                    literal_keys.insert(lit);
                }
            }
            out.push((k, v));
        }
        let ty = Type::map(key_ty.unwrap_or(Type::Any), value_ty.unwrap_or(Type::Any));
        (CheckedKind::Map(out), ty)
    }

    /// `lo..hi`. In an `estimate` the range is an interval whose ends may be
    /// any exact numbers (`interval` true); otherwise the ends are whole.
    fn range(&mut self, lo: &Expr, hi: &Expr, interval: bool) -> (CheckedKind, Type) {
        let lo = self.expr(lo);
        let hi = self.expr(hi);
        let op_span = self.find_word(lo.span.end, hi.span.start, "..");
        let mut checks = [Accept::Yes, Accept::Yes];
        for (i, end) in [&lo, &hi].into_iter().enumerate() {
            if !(end.ty.is_numeric() || matches!(end.ty, Type::Any)) {
                let found = end.ty.clone();
                self.wrong_type(&Type::Int, &found, op_span);
                continue;
            }
            if interval {
                continue;
            }
            if let Some(Value::Number(n)) = end.literal() {
                if !n.is_whole() {
                    let found = Value::Number(n).full_text(&self.types);
                    self.report(Diagnostic::at(
                        ErrorKind::NotAWholeNumber,
                        op_span,
                        &[RANGE_WHAT, &found],
                    ));
                }
                continue;
            }
            if let Some(c) = checks.get_mut(i) {
                *c = match end.ty {
                    Type::Int | Type::Nat => Accept::Yes,
                    _ => Accept::CheckWhole,
                };
            }
        }
        let [lo_check, hi_check] = checks;
        (
            CheckedKind::Range {
                op_span,
                lo: Box::new(lo),
                hi: Box::new(hi),
                lo_check,
                hi_check,
            },
            Type::Range,
        )
    }

    // -- Binders and keyword forms --------------------------------------------

    /// Binder groups, each domain checked with the earlier groups' names in
    /// scope; the names stay in scope for the caller to end.
    pub(super) fn binders(&mut self, groups: &[ast::Binder], prove: bool) -> Vec<Binder> {
        let mut out = Vec::with_capacity(groups.len());
        for g in groups {
            let (domain, item) = self.domain(&g.domain, prove);
            let names = g
                .names
                .iter()
                .map(|n| Bound {
                    name: n.clone(),
                    slot: self.declare_value(n, item.clone()),
                })
                .collect();
            out.push(Binder {
                names,
                domain,
                item,
            });
        }
        out
    }

    /// A domain and the type of its values. Outside a `prove` claim it must
    /// be finite (grammar.md section 4.4).
    fn domain(&mut self, d: &ast::Domain, prove: bool) -> (Domain, Type) {
        match d {
            ast::Domain::Expr(e) => {
                let c = self.expr(e);
                let item = match &c.ty {
                    Type::Range => Type::Int,
                    Type::List(t) | Type::Set(t) => (**t).clone(),
                    Type::Text => Type::Text,
                    Type::Any => Type::Any,
                    other => {
                        let other = other.clone();
                        self.wrong_type(&Type::Range, &other, c.span);
                        Type::Any
                    }
                };
                (Domain::Expr(c), item)
            }
            ast::Domain::TypeName(name) => {
                let n = name.as_str();
                let infinite = !prove
                    && super::resolve::builtin_type_names().contains(&n)
                    && !matches!(n, "Bool" | "Weekday");
                let ty = if infinite {
                    self.report(
                        Diagnostic::at(ErrorKind::InfiniteDomain, name.span, &[n]).hint(0, &[]),
                    );
                    Type::Any
                } else {
                    self.domain_type(name)
                };
                if !prove && !matches!(ty, Type::Any) && !is_finite_domain(&ty, &self.types) {
                    self.report(
                        Diagnostic::at(ErrorKind::InfiniteDomain, name.span, &[n]).hint(0, &[]),
                    );
                }
                (
                    Domain::Type {
                        name: name.clone(),
                        ty: ty.clone(),
                    },
                    ty,
                )
            }
        }
    }

    /// `find`, `count`, `all` or `some`; with `prove`, the claim of a `prove`
    /// statement, whose domains may be `Nat`, `Int`, `Number` or any type.
    pub(super) fn quantified(&mut self, e: &Expr, prove: bool) -> CheckedExpr {
        let (kind, ty) = self.quantified_kind(e, prove);
        self.node(e, kind, ty)
    }

    fn quantified_kind(&mut self, e: &Expr, prove: bool) -> (CheckedKind, Type) {
        let ExprKind::Quantified {
            kind,
            binders,
            body,
            best,
        } = &e.kind
        else {
            let c = self.expr(e);
            return (c.kind, c.ty);
        };
        let mark = self.begin_scope();
        let binders = self.binders(binders, prove);
        let body = body.as_ref().map(|body| {
            let body = self.expr(body);
            self.expect_bool(&body);
            Box::new(body)
        });
        let best = best.as_ref().map(|(which, x)| {
            let x = self.expr(x);
            self.expect_order(&x);
            (*which, Box::new(x))
        });
        self.end_scope(mark);
        let ty = match kind {
            Quantifier::Find => Type::list(Type::Record(
                binders
                    .iter()
                    .flat_map(|b| b.names.iter().map(|n| (n.name.clone(), b.item.clone())))
                    .collect::<Vec<_>>()
                    .into(),
            )),
            Quantifier::Count => Type::Int,
            Quantifier::All | Quantifier::Some => Type::Bool,
        };
        (
            CheckedKind::Quantified {
                kind: *kind,
                binders,
                body,
                best,
            },
            ty,
        )
    }

    /// The claim of a `prove` statement.
    pub(super) fn claim(&mut self, e: &Expr) -> CheckedExpr {
        self.quantified(e, true)
    }

    /// `not_comparable` unless the expression's type has an order.
    fn expect_order(&mut self, e: &CheckedExpr) {
        if !has_order(&e.ty) {
            let w = e.ty.written(&self.types);
            self.report(Diagnostic::at(ErrorKind::NotComparable, e.span, &[&w]));
        }
    }

    /// The state type to check the step of a `repeat` or `search` again
    /// with, after a pass gave a step (or move) of type `step` that `state`
    /// accepts; `None` when the state type is settled, or refused
    /// (`wrong_type` at `at`) because it does not settle. After the first
    /// re-check (`pass` 0 is the first pass) a re-check must leave fewer
    /// unknown item types than before, so the passes end; a state that only
    /// grows, as with a step `[s]` from `[]`, is refused.
    fn next_state(&mut self, state: &Type, step: &Type, at: Span, pass: u32) -> Option<Type> {
        let next = fill_state(state, step);
        if next == *state {
            if state.involves_any() && !step.involves_any() {
                self.mismatch(state, step, at);
            }
            return None;
        }
        let shrinks = pass == 0 || unknowns(&next) < unknowns(state);
        if !shrinks || self.state_rechecks >= ALL_STATE_RECHECKS {
            self.mismatch(state, step, at);
            return None;
        }
        self.state_rechecks = self.state_rechecks.saturating_add(1);
        Some(next)
    }

    /// Forgets what a pass over a `repeat` or `search` reported and the
    /// slots it took, before the pass is made again.
    fn undo_pass(&mut self, errors: usize, slot: u32) {
        self.errors.truncate(errors);
        self.next_slot = slot;
    }

    fn repeat(&mut self, r: &ast::Repeat) -> (CheckedKind, Type) {
        let start = self.expr(&r.start);
        let mut state_ty = widen(&start.ty);
        let (errors, slot) = (self.errors.len(), self.next_slot);
        let mut pass = 0;
        loop {
            let (state, control, step) = self.repeat_pass(r, &state_ty);
            let next = if accepts(&state_ty, &step.ty).is_accepted() {
                self.next_state(&state_ty, &step.ty, step.span, pass)
            } else {
                self.mismatch(&state_ty, &step.ty, step.span);
                None
            };
            match next {
                Some(t) => {
                    self.undo_pass(errors, slot);
                    state_ty = t;
                    pass += 1;
                }
                None => {
                    return (
                        CheckedKind::Repeat(Box::new(Repeat {
                            state,
                            start,
                            control,
                            step,
                        })),
                        state_ty,
                    );
                }
            }
        }
    }

    /// One pass over the parts of a `repeat` after its start, with the state
    /// of type `state_ty`.
    fn repeat_pass(
        &mut self,
        r: &ast::Repeat,
        state_ty: &Type,
    ) -> (Bound, RepeatControl, CheckedExpr) {
        let mark = self.begin_scope();
        let (state, control) = match &r.control {
            ast::RepeatControl::For { name, domain } => {
                let (domain, item) = self.domain(domain, false);
                let state = Bound {
                    name: r.state.clone(),
                    slot: self.declare_value(&r.state, state_ty.clone()),
                };
                let name = Bound {
                    name: name.clone(),
                    slot: self.declare_value(name, item.clone()),
                };
                (state, RepeatControl::For { name, domain, item })
            }
            ast::RepeatControl::Until(cond) => {
                let state = Bound {
                    name: r.state.clone(),
                    slot: self.declare_value(&r.state, state_ty.clone()),
                };
                let cond = self.expr(cond);
                self.expect_bool(&cond);
                (state, RepeatControl::Until(cond))
            }
        };
        let step = self.expr(&r.step);
        self.end_scope(mark);
        (state, control, step)
    }

    fn search(&mut self, s: &ast::Search) -> (CheckedKind, Type) {
        let start = self.expr(&s.start);
        let mut state_ty = widen(&start.ty);
        let (errors, slot) = (self.errors.len(), self.next_slot);
        let mut pass = 0;
        loop {
            let (state, goal, lowest, moves, settled) = self.search_pass(s, &state_ty, pass);
            match settled {
                Some(t) => {
                    self.undo_pass(errors, slot);
                    state_ty = t;
                    pass += 1;
                }
                None => {
                    return (
                        CheckedKind::Search(Box::new(Search {
                            state,
                            start,
                            goal,
                            lowest,
                            moves,
                        })),
                        Type::list(state_ty),
                    );
                }
            }
        }
    }

    /// One pass over the parts of a `search` after its start, with the state
    /// of type `state_ty`; last, the state type to make pass `pass + 1` with.
    #[allow(clippy::type_complexity)]
    fn search_pass(
        &mut self,
        s: &ast::Search,
        state_ty: &Type,
        pass: u32,
    ) -> (
        Bound,
        CheckedExpr,
        Option<CheckedExpr>,
        CheckedExpr,
        Option<Type>,
    ) {
        let mut next = None;
        let mark = self.begin_scope();
        let state = Bound {
            name: s.state.clone(),
            slot: self.declare_value(&s.state, state_ty.clone()),
        };
        let goal = self.expr(&s.goal);
        self.expect_bool(&goal);
        let lowest = s.lowest.as_ref().map(|x| {
            let x = self.expr(x);
            self.expect_order(&x);
            x
        });
        let moves = self.expr(&s.moves);
        match &moves.ty {
            Type::Any => {}
            Type::List(t) => {
                let t = (**t).clone();
                if accepts(state_ty, &t).is_accepted() {
                    next = self.next_state(state_ty, &t, moves.span, pass);
                } else {
                    self.mismatch(state_ty, &t, moves.span);
                }
            }
            other => {
                let other = other.clone();
                self.wrong_type(&Type::list(state_ty.clone()), &other, moves.span);
            }
        }
        self.end_scope(mark);
        (state, goal, lowest, moves, next)
    }

    fn estimate(&mut self, e: &Expr, est: &ast::Estimate, allowed: bool) -> (CheckedKind, Type) {
        if !allowed {
            let printed = crate::syntax::print_expr(e);
            let rest = printed
                .strip_prefix(ESTIMATE_WORD)
                .map_or(printed.as_str(), str::trim_start);
            self.report(Diagnostic::at(ErrorKind::EstimateNotAValue, e.span, &[]).hint(0, &[rest]));
        }
        if !self.scope.math {
            self.report(Diagnostic::at(
                ErrorKind::MathNotInstalled,
                e.span,
                &[ESTIMATE_WORD],
            ));
        }
        let digits = match &est.digits {
            None => DEFAULT_DIGITS,
            Some(n) => {
                let text = &*n.kind;
                let value = text
                    .parse::<u32>()
                    .ok()
                    .filter(|d| (1..=MAX_DIGITS).contains(d));
                match value {
                    Some(d) => d,
                    None => {
                        self.report(
                            Diagnostic::at(ErrorKind::InvalidArgument, n.span, &[])
                                .message(0, &[DIGITS_WHAT, DIGITS_NEEDS, text]),
                        );
                        DEFAULT_DIGITS
                    }
                }
            }
        };
        let was_inside = std::mem::replace(&mut self.in_estimate, true);
        let mark = self.begin_scope();
        let (value, equation) = match &est.equation {
            None => (self.estimate_value(&est.value), None),
            Some(eq) => {
                let range = match &eq.range.kind {
                    ExprKind::Range { lo, hi } => {
                        let (kind, ty) = self.range(lo, hi, true);
                        self.node(&eq.range, kind, ty)
                    }
                    _ => {
                        let r = self.expr(&eq.range);
                        if !matches!(r.ty, Type::Range | Type::Any) {
                            let found = r.ty.clone();
                            self.wrong_type(&Type::Range, &found, r.span);
                        }
                        r
                    }
                };
                let unknown = Bound {
                    name: eq.unknown.clone(),
                    slot: self.declare_unknown(&eq.unknown, Type::Number),
                };
                let value = self.expr(&est.value);
                let rhs = self.expr(&eq.rhs);
                self.expect_number(&rhs);
                (
                    value,
                    Some(EstimateEquation {
                        rhs,
                        unknown,
                        range,
                    }),
                )
            }
        };
        // A number, or for a value a quantity: `≈ 28.27 m^2`.
        if equation.is_some() || !matches!(value.ty, Type::Quantity(_)) {
            self.expect_number(&value);
        }
        self.end_scope(mark);
        self.in_estimate = was_inside;
        // The unknown is a symbol from the start of the statement to the end
        // of the program (`Checker::register_unknowns`).
        (
            CheckedKind::Estimate(Box::new(Estimate {
                value,
                equation,
                digits,
            })),
            Type::Number,
        )
    }

    /// The value of `estimate expr`, checked as inside `estimate`, where
    /// `sin`, `cos`, `exp`, `log` and `sqrt` take numbers approximately.
    /// When that gives a quantity or an error, the value is checked again as
    /// outside `estimate`; if that gives no error, and a quantity unless the
    /// first check failed, it is the value: the evaluator computes it exactly
    /// before its number is fixed (`pi * 9 m^2`, `exp(1) * 1 kg`,
    /// `sqrt(2 m^2) / 1 m`).
    fn estimate_value(&mut self, value: &Expr) -> CheckedExpr {
        let mark = self.errors.len();
        let first = self.expr(value);
        let after = self.errors.len();
        if !matches!(first.ty, Type::Quantity(_)) && after == mark {
            return first;
        }
        let inside = std::mem::replace(&mut self.in_estimate, false);
        let plain = self.expr(value);
        self.in_estimate = inside;
        let quantity = matches!(plain.ty, Type::Quantity(_)) || after > mark;
        if quantity && self.errors.len() == after {
            self.errors.truncate(mark);
            return plain;
        }
        self.errors.truncate(after);
        first
    }

    /// `wrong_type` unless a number is given. A formula is accepted where a
    /// number is needed (implementation guide section 6.2).
    fn expect_number(&mut self, e: &CheckedExpr) {
        if !(e.ty.is_numeric() || matches!(e.ty, Type::Any | Type::Formula)) {
            self.wrong_type(&Type::Number, &e.ty, e.span);
        }
    }

    // -- Quantities -----------------------------------------------------------

    /// `unit_or_name` for a spelling after `*` or `/` in a unit expression
    /// that is also a value name here (grammar.md section 4.3). `before` is
    /// what stands before the unit, for the hint: the number, or the value
    /// and `in`.
    fn unit_or_name(&mut self, before: &str, unit: &UnitExpr) {
        let terms = &unit.kind;
        for (i, (op, term)) in terms.rest.iter().enumerate() {
            if !self.is_value_name(term.name.as_str()) {
                continue;
            }
            let head = ast::Node::new(
                ast::UnitTerms {
                    first: terms.first.clone(),
                    rest: terms.rest.get(..i).map(<[_]>::to_vec).unwrap_or_default(),
                },
                unit.span,
            );
            let inside = format!("{before} {}", print_unit(&head));
            // `add brackets: (…) / …`, or with `*`.
            let n = if *op == UnitOp::Div { 0 } else { 1 };
            let d = Diagnostic::at(ErrorKind::UnitOrName, term.name.span, &[term.name.as_str()])
                .hint(n, &[&inside, &print_unit_rest(terms, i)]);
            self.report(d);
            return;
        }
    }

    fn quantity(&mut self, e: &Expr, number: &str, unit: &UnitExpr) -> (CheckedKind, Type) {
        let n = self.number(number, e.span);
        let first = &unit.kind.first;
        if self.is_value_name(first.name.as_str()) {
            // A number directly followed by a spelling that is also a value
            // name here (grammar.md section 4.3): never a silent choice.
            let term = ast::Node::new(
                ast::UnitTerms {
                    first: first.clone(),
                    rest: Vec::new(),
                },
                first.name.span,
            );
            let name = first.name.as_str();
            let d = Diagnostic::at(ErrorKind::UnitOrName, first.name.span, &[name])
                .hint(2, &[number, &print_unit(&term)]);
            self.report(d);
            return (CheckedKind::Invalid, Type::Any);
        }
        self.unit_or_name(number, unit);
        let resolved = match self.units.resolve(unit) {
            Ok(r) => r,
            Err(err) => {
                self.report(err.diagnostic(unit.span));
                return (CheckedKind::Invalid, Type::Any);
            }
        };
        let Some(n) = n else {
            return (CheckedKind::Invalid, Type::Any);
        };
        let shown: CompoundUnit = resolved.0.clone();
        match Quantity::literal(&n, resolved) {
            Ok(Measure::Quantity(q)) => {
                let ty = Type::Quantity(q.dimension().clone());
                (
                    CheckedKind::Quantity {
                        value: Value::Quantity(Rc::new(q)),
                        number: Rc::from(number),
                        unit: shown,
                    },
                    ty,
                )
            }
            Ok(Measure::Number(r)) => (
                CheckedKind::Quantity {
                    value: Value::Number(r),
                    number: Rc::from(number),
                    unit: shown,
                },
                Type::Number,
            ),
            Err(err) => {
                self.report(err.diagnostic(e.span));
                (CheckedKind::Invalid, Type::Any)
            }
        }
    }

    fn convert(&mut self, value: &Expr, unit: &UnitExpr) -> (CheckedKind, Type) {
        let value = self.expr(value);
        let op_span = self.find_word(value.span.end, unit.span.start, "in");
        self.unit_or_name(&format!("{} in", value.print()), unit);
        let target = match self.units.resolve(unit) {
            Ok((u, _)) => u,
            Err(err) => {
                self.report(err.diagnostic(unit.span));
                return (CheckedKind::Invalid, Type::Any);
            }
        };
        let to = match target.dimension() {
            Ok(d) => d,
            Err(err) => {
                self.report(err.diagnostic(unit.span));
                return (CheckedKind::Invalid, Type::Any);
            }
        };
        match dimension_of(&value.ty) {
            _ if matches!(value.ty, Type::Any) => {}
            Some(from) => {
                if let Err(err) = dim_convert(&from, &to) {
                    self.report(err.diagnostic(op_span));
                }
            }
            None => {
                let found = value.ty.written(&self.types);
                self.report(Diagnostic::at(
                    ErrorKind::WrongType,
                    op_span,
                    &[&to.kind_name(), &found],
                ));
            }
        }
        let ty = quantity_type(to);
        (
            CheckedKind::Convert {
                op_span,
                value: Box::new(value),
                unit: target,
            },
            ty,
        )
    }
}

/// The unit terms from term `i` of `rest` on, as written: the second fill of
/// `unit_or_name`'s hint.
fn print_unit_rest(terms: &ast::UnitTerms, i: usize) -> String {
    let Some(((_, first), later)) = terms.rest.get(i..).and_then(<[_]>::split_first) else {
        return String::new();
    };
    let node = ast::Node::new(
        ast::UnitTerms {
            first: first.clone(),
            rest: later.to_vec(),
        },
        first.name.span,
    );
    print_unit(&node)
}

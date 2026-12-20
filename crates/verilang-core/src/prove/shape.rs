//! Polynomial expressions (implementation guide section 6.8): the recogniser
//! that accepts exactly the listed forms, and the builder of their canonical
//! [`Poly`].
//!
//! A *polynomial expression* is built only from whole-number and decimal
//! literals, the allowed variables, names bound by `let` to a whole number or
//! an exact fraction, `+`, `-` (between two terms or before one), `*`, `^`
//! with a whole-number literal exponent that is not negative, `/` whose
//! divisor is a literal number other than zero, and brackets (which the
//! checked tree does not keep). A *whole* polynomial expression has no `/`, no
//! decimal literal, and every `let` name in it is bound to a whole number.
//!
//! [`compile`] matches every node kind of the checked tree explicitly: each
//! listed form is accepted, every other kind is outside the shape. It is
//! pure: it reads the values of `let` names but charges nothing. [`build`]
//! then computes the polynomial, charging one step per term built through
//! the `Poly` operations. Both walk with an explicit stack, so a long sum
//! cannot overflow the call stack.
//!
//! Decisions where the guide leaves a case open (the method then does not
//! apply):
//!
//! - Literal spellings (grammar.md section 2.5): a *whole-number literal* is
//!   written with digits and underscores only; a *decimal literal* with
//!   digits, underscores and one point. A literal with an exponent (`6.02e23`)
//!   or a percent sign (`15%`) is neither, and is outside the shape.
//! - A *literal* is a `NUMBER` or `-` before one (implementation guide
//!   section 5.3), so a whole-number literal may be negative, as the guide's
//!   "a whole-number literal exponent that is not negative" implies: the
//!   exponent, `r`, the start `a` of a sum and the `when` value `c` are read
//!   with their sign and then held to their ranges. A *literal number*, as
//!   divisor (and as the multiplier of a term in induction), is a
//!   whole-number or decimal literal, or `-` before one.
//! - An exponent that does not fit in 64 bits cannot be computed: outside.

use crate::budget::Budget;
use crate::check::{CheckedExpr, CheckedKind, Slot};
use crate::eval::{Interp, Stop};
use crate::formula::{FormulaError, Poly, Symbol};
use crate::num::Rat;
use crate::syntax::ast::{BinaryOp, CompareOp, UnaryOp};
use crate::value::Value;

/// How a number literal is spelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spelling {
    /// Digits and underscores only: `42`, `1_000`.
    Whole,
    /// Digits and underscores with one point: `0.5`.
    Decimal,
    /// Anything else: an exponent or a percent sign.
    Other,
}

/// The spelling of a literal as written.
pub(super) fn spelling(written: &str) -> Spelling {
    let mut points = 0usize;
    let mut digits = 0usize;
    for c in written.chars() {
        match c {
            '0'..='9' => digits = digits.saturating_add(1),
            '_' => {}
            '.' => points = points.saturating_add(1),
            _ => return Spelling::Other,
        }
    }
    match (digits, points) {
        (0, _) => Spelling::Other,
        (_, 0) => Spelling::Whole,
        (_, 1) => Spelling::Decimal,
        _ => Spelling::Other,
    }
}

/// The value of a whole-number literal written as a plain `NUMBER`.
pub(super) fn whole_literal(e: &CheckedExpr) -> Option<&Rat> {
    match &e.kind {
        CheckedKind::Number { value, written } if spelling(written) == Spelling::Whole => {
            Some(value)
        }
        _ => None,
    }
}

/// The value of a whole-number literal, `NUMBER` or `-` `NUMBER`.
pub(super) fn signed_whole_literal(e: &CheckedExpr) -> Option<Rat> {
    match &e.kind {
        CheckedKind::Unary {
            op: UnaryOp::Neg,
            arg,
            ..
        } => whole_literal(arg).map(Rat::neg),
        _ => whole_literal(e).cloned(),
    }
}

/// The value of a literal number: a whole-number or decimal literal, or `-`
/// before one.
pub(super) fn literal_number(e: &CheckedExpr) -> Option<Rat> {
    let plain = |x: &CheckedExpr| match &x.kind {
        CheckedKind::Number { value, written } if spelling(written) != Spelling::Other => {
            Some(value.clone())
        }
        _ => None,
    };
    match &e.kind {
        CheckedKind::Unary {
            op: UnaryOp::Neg,
            arg,
            ..
        } => plain(arg).map(|v| v.neg()),
        _ => plain(e),
    }
}

/// What a polynomial expression may contain.
pub(super) struct Ctx<'a> {
    /// The variables it is in, each slot with its symbol.
    pub(super) vars: &'a [(Slot, Symbol)],
    /// Slots that are names of the claim but not allowed here (the claim's
    /// variable inside the item of a sum, for instance). Every other slot is a
    /// top-level `let`, when `lets` is true.
    pub(super) forbidden: &'a [Slot],
    /// Whether a name that is not a variable is a top-level `let` whose value
    /// is read from the interpreter. False inside a definition's body, which
    /// does not see top-level names.
    pub(super) lets: bool,
    /// Whether the expression must be a whole polynomial expression.
    pub(super) whole: bool,
}

/// One instruction of a compiled polynomial expression, in postfix order.
#[derive(Clone, Debug)]
pub(super) enum Instr {
    /// A number: a literal or the value of a `let` name.
    Const(Rat),
    /// A variable.
    Var(Symbol),
    /// `-a`.
    Neg,
    /// `a + b`.
    Add,
    /// `a - b`.
    Sub,
    /// `a * b`.
    Mul,
    /// `a ^ n`.
    Pow(u64),
    /// `a / c`, `c` not zero.
    Div(Rat),
}

enum Task<'e> {
    Visit(&'e CheckedExpr),
    Emit(Instr),
}

/// The postfix code of `e` when it is a polynomial expression under `ctx`;
/// `None` when it is outside the shape. Reads `let` values from `interp`
/// and charges nothing.
pub(super) fn compile(e: &CheckedExpr, ctx: &Ctx<'_>, interp: &Interp<'_>) -> Option<Vec<Instr>> {
    let mut code = Vec::new();
    let mut tasks = vec![Task::Visit(e)];
    while let Some(task) = tasks.pop() {
        let e = match task {
            Task::Emit(i) => {
                code.push(i);
                continue;
            }
            Task::Visit(e) => e,
        };
        match &e.kind {
            CheckedKind::Number { value, written } => match spelling(written) {
                Spelling::Whole => code.push(Instr::Const(value.clone())),
                Spelling::Decimal if !ctx.whole => code.push(Instr::Const(value.clone())),
                Spelling::Decimal | Spelling::Other => return None,
            },
            CheckedKind::Local(slot) => {
                if let Some((_, sym)) = ctx.vars.iter().find(|(s, _)| s == slot) {
                    code.push(Instr::Var(sym.clone()));
                } else if ctx.forbidden.contains(slot) || !ctx.lets {
                    return None;
                } else {
                    match interp.slot(*slot) {
                        Some(Value::Number(r)) if !ctx.whole || r.is_whole() => {
                            code.push(Instr::Const(r.clone()));
                        }
                        _ => return None,
                    }
                }
            }
            CheckedKind::Unary { op, arg, .. } => match op {
                UnaryOp::Neg => {
                    tasks.push(Task::Emit(Instr::Neg));
                    tasks.push(Task::Visit(arg));
                }
                UnaryOp::Not => return None,
            },
            CheckedKind::Binary { op, lhs, rhs, .. } => match op {
                BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul => {
                    let instr = match op {
                        BinaryOp::Add => Instr::Add,
                        BinaryOp::Sub => Instr::Sub,
                        _ => Instr::Mul,
                    };
                    tasks.push(Task::Emit(instr));
                    tasks.push(Task::Visit(rhs));
                    tasks.push(Task::Visit(lhs));
                }
                BinaryOp::Pow => {
                    // `to_u64` refuses a negative exponent.
                    let n = signed_whole_literal(rhs)?.to_int()?.to_u64()?;
                    tasks.push(Task::Emit(Instr::Pow(n)));
                    tasks.push(Task::Visit(lhs));
                }
                BinaryOp::Div => {
                    if ctx.whole {
                        return None;
                    }
                    let c = literal_number(rhs)?;
                    if c.is_zero() {
                        return None;
                    }
                    tasks.push(Task::Emit(Instr::Div(c)));
                    tasks.push(Task::Visit(lhs));
                }
                BinaryOp::IntDiv
                | BinaryOp::Mod
                | BinaryOp::And
                | BinaryOp::Or
                | BinaryOp::Implies => return None,
            },
            CheckedKind::Text(_)
            | CheckedKind::Bool(_)
            | CheckedKind::Quantity { .. }
            | CheckedKind::NamedValue { .. }
            | CheckedKind::Call(_)
            | CheckedKind::Field { .. }
            | CheckedKind::Flat { .. }
            | CheckedKind::Chain { .. }
            | CheckedKind::Contains { .. }
            | CheckedKind::List(_)
            | CheckedKind::Record(_)
            | CheckedKind::Map(_)
            | CheckedKind::Range { .. }
            | CheckedKind::If { .. }
            | CheckedKind::Build { .. }
            | CheckedKind::Quantified { .. }
            | CheckedKind::Repeat(_)
            | CheckedKind::Search(_)
            | CheckedKind::Estimate(_)
            | CheckedKind::Convert { .. }
            | CheckedKind::Algebra(_)
            | CheckedKind::Invalid => return None,
        }
    }
    Some(code)
}

/// What building a polynomial gives: the polynomial, or nothing when a
/// coefficient or exponent is too large to compute (the method then cannot
/// establish the claim and gives no verdict).
pub(super) type Built = Option<Poly>;

/// Turns a formula error into the method's outcome: a budget that runs out
/// stops the program; anything else means the method gives no verdict.
pub(super) fn formula_outcome<T>(r: Result<T, FormulaError>) -> Result<Option<T>, Stop> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(FormulaError::Budget(b)) => Err(Stop::Budget(b, None)),
        Err(_) => Ok(None),
    }
}

/// Computes the polynomial of compiled code, one step per term built.
pub(super) fn build(code: &[Instr], budget: &mut Budget) -> Result<Built, Stop> {
    formula_outcome(build_inner(code, budget)).map(Option::flatten)
}

fn build_inner(code: &[Instr], budget: &mut Budget) -> Result<Option<Poly>, FormulaError> {
    let mut stack: Vec<Poly> = Vec::new();
    for instr in code {
        let p = match instr {
            Instr::Const(c) => {
                budget.charge(crate::budget::steps::PROVE_TERM)?;
                Poly::constant(c.clone())
            }
            Instr::Var(s) => {
                budget.charge(crate::budget::steps::PROVE_TERM)?;
                Poly::symbol(s.clone())
            }
            Instr::Neg => {
                let Some(a) = stack.pop() else {
                    return Err(FormulaError::Internal);
                };
                a.neg(budget)?
            }
            Instr::Pow(n) => {
                let Some(a) = stack.pop() else {
                    return Err(FormulaError::Internal);
                };
                a.pow(*n, budget)?
            }
            Instr::Div(c) => {
                let Some(a) = stack.pop() else {
                    return Err(FormulaError::Internal);
                };
                a.div_rat(c, budget)?
            }
            Instr::Add | Instr::Sub | Instr::Mul => {
                let (Some(b), Some(a)) = (stack.pop(), stack.pop()) else {
                    return Err(FormulaError::Internal);
                };
                match instr {
                    Instr::Add => a.add(&b, budget)?,
                    Instr::Sub => a.sub(&b, budget)?,
                    _ => a.mul(&b, budget)?,
                }
            }
        };
        stack.push(p);
    }
    match (stack.pop(), stack.is_empty()) {
        (Some(p), true) => Ok(Some(p)),
        _ => Err(FormulaError::Internal),
    }
}

/// A single comparison `a op b` as written, with exactly one operator (not a
/// longer chain).
pub(super) fn single_comparison(
    e: &CheckedExpr,
) -> Option<(&CheckedExpr, CompareOp, &CheckedExpr)> {
    let CheckedKind::Chain { first, links } = &e.kind else {
        return None;
    };
    let [link] = links.as_slice() else {
        return None;
    };
    Some((first, link.op, &link.rhs))
}

/// The symbol that stands for a slot in the symbolic methods. `#` cannot
/// start a name, so it never meets a symbol of the program.
pub(super) fn symbol_of(slot: Slot) -> Symbol {
    Symbol::new(&format!("#{}", slot.0))
}

/// Whether `e` reads `slot` anywhere. The checked tree's own walk recurses;
/// this one keeps an explicit stack.
pub(super) fn reads(e: &CheckedExpr, slot: Slot) -> bool {
    let mut stack = vec![e];
    while let Some(x) = stack.pop() {
        if matches!(x.kind, CheckedKind::Local(s) if s == slot) {
            return true;
        }
        x.for_each_child(&mut |c| stack.push(c));
    }
    false
}

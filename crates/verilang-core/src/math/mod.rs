//! Everything mathematical beyond exact arithmetic and formula checking.
//!
//! Algebra, calculus and numerical estimation, behind the [`MathEngine`]
//! trait. The interpreter reaches this module only through that trait. A
//! host installs it with `Session::install_math(verilang_core::math::engine())`.
//!
//! # `estimate`
//!
//! The engine evaluates the checked expression itself; the interpreter is trusted for
//! nothing here but the check that each enclosure fixes the digits.
//!
//! - **The expression tree.** Before any number is computed, the expression
//!   (or each side of the equation) is turned into a small tree of its own
//!   (`Node`): number literals, the unknown, `-`, `+`, `-`, `*`, `/`, `^`,
//!   the five functions `sqrt`, `exp`, `log`, `sin`, `cos`, and `abs`. Every
//!   other part that neither reads the unknown nor contains one of the five
//!   functions (a name bound by `let`, a call of a user function, of another
//!   library function or of a tool, a quantity divided by a quantity, …) is
//!   evaluated once, exactly, by the interpreter through the [`Cx`] callback,
//!   in written order, and becomes a constant. Any other part (the unknown
//!   or one of the five functions inside a user function's argument, a
//!   comparison, `mod`, an `if`, …) cannot be evaluated over an interval:
//!   the documents name no error for it, so the outcome is
//!   [`Unknown::Unsupported`], which the interpreter reports as `cannot_estimate`.
//! - **Formula values.** A constant part whose value is a formula (a named
//!   formula `f`, or the result of `differentiate`) or an exact root is
//!   walked into the tree: numbers, symbols, sums, differences, products,
//!   quotients, powers and the six functions, the symbol named like the
//!   unknown becoming the unknown. The constant `pi` has its own node.
//!   Any other symbol
//!   left is `symbols_left`, naming the first in alphabetical order, as
//!   everywhere else. A formula deeper than `FORMULA_DEPTH` levels is
//!   `cannot_estimate`. Written expressions and formula values have separate
//!   depth limits. The combined tree is evaluated iteratively.
//! - **`estimate expr`.** First the exact path: exact arithmetic, the exact
//!   cases of the functions (`exp(0)`, `log(1)`, `sin(0)`, `cos(0)`, square
//!   roots of squares) and exact powers; an exact value is its own
//!   enclosure. Otherwise the tree is evaluated in [`Ball`] arithmetic at the
//!   working precisions `N + 10`, `N + 20` and `N + 40`, and the first whose
//!   bounds agree on N digits is the enclosure; none is `cannot_estimate`.
//!   A value undefined at a precision only because its bounds are too wide
//!   (a divisor whose bounds reach across zero) is tried at the next.
//! - **`estimate lhs = rhs for x in a..b`.** [`numeric::roots`] scans and
//!   refines `lhs - rhs`; its module documentation gives the method.
//! - **Powers.** `x^n` with a whole exponent is the interval power. Any
//!   other exponent `y` is `exp(y * log(x))`, which needs `x` above zero;
//!   otherwise the power is undefined there, and a power of that kind that
//!   does not depend on the unknown is `cannot_estimate` (the documents name
//!   no error; the exact path still gives `(-8)^(1 / 3) = -2`).
//! - **Undefined parts that do not depend on the unknown.** A division by
//!   zero is `division_by_zero` at the operator, the square root of a
//!   negative number `no_exact_root` (as at every stage), and `log` of a
//!   number not above zero `invalid_argument`
//!   (`log needs a number above 0, found 0`; the documents give no wording).

pub(crate) mod algebra;
pub(crate) mod calculus;
pub mod numeric;

use crate::budget::{Budget, BudgetError, steps};
use crate::check::{Callee, CheckedExpr, CheckedKind, Slot};
use crate::engine::{
    Cx, Enclosure, Equation, EstimateOutcome, MathEngine, Relation, SolveOutcome, Symbol, Unknown,
};
use crate::formula::{ExactValue, Formula, Func, Kind, print_raw};
use crate::num::{NumError, Rat};
use crate::syntax::Span;
use crate::syntax::ast::{BinaryOp, UnaryOp};
use crate::types::Type;
use crate::value::Value;

use numeric::roots::{Diff, RootsError, find_roots};
use numeric::{Ball, Function, Meter, NumericError, Precision, UndefinedKind, agree};

/// The mathematics library as a `MathEngine`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Engine;

/// The engine a host installs: `session.install_math(verilang_core::math::engine())`.
pub fn engine() -> Engine {
    Engine
}

/// The deepest formula value the engine walks: the parser's nesting limit.
const FORMULA_DEPTH: usize = 200;

/// The size, in limbs, past which an exact evaluation at a scan point gives way to bounds,
/// so that the scan's cost stays bounded for high powers of fractions.
const SCAN_EXACT_LIMBS: usize = 64;

/// An arithmetic operator of the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

/// What makes a part undefined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Undef {
    Division,
    Sqrt,
    Log,
    Power,
}

impl Undef {
    fn of(kind: UndefinedKind) -> Undef {
        match kind {
            UndefinedKind::DivisionByZero => Undef::Division,
            UndefinedKind::SqrtOfNegative => Undef::Sqrt,
            UndefinedKind::LogOfNonPositive => Undef::Log,
        }
    }
}

/// The expression as the engine evaluates it (see the module documentation).
#[derive(Clone, Debug)]
enum Node {
    /// An exact number: a literal, or a part the interpreter evaluated.
    Const(Rat),
    Pi,
    /// The unknown.
    Var,
    /// `-a`.
    Neg(Box<Node>),
    /// `a op b`; `at` is the operator.
    Bin {
        op: Op,
        lhs: Box<Node>,
        rhs: Box<Node>,
        at: Span,
        depends: bool,
    },
    /// One of the five functions; `at` is its name.
    Fun {
        f: Function,
        arg: Box<Node>,
        at: Span,
        written: String,
        arg_written: String,
        depends: bool,
    },
    /// `abs(a)`.
    Abs(Box<Node>),
}

impl Node {
    /// Produce operands before their parent, visiting the left operand first.
    /// A failed operand can stop the walk before its sibling consumes budget.
    fn postorder(&self) -> impl Iterator<Item = &Node> {
        let mut pending = vec![(self, false)];
        std::iter::from_fn(move || {
            loop {
                let (node, visited) = pending.pop()?;
                if visited {
                    return Some(node);
                }
                match node {
                    Node::Const(_) | Node::Var | Node::Pi => return Some(node),
                    Node::Neg(arg) | Node::Abs(arg) | Node::Fun { arg, .. } => {
                        pending.push((node, true));
                        pending.push((arg, false));
                    }
                    Node::Bin { lhs, rhs, .. } => {
                        pending.push((node, true));
                        pending.push((rhs, false));
                        pending.push((lhs, false));
                    }
                }
            }
        })
    }
}

/// Why the tree has no bounds.
#[derive(Clone, Debug)]
enum EvalErr {
    /// A budget ran out.
    Budget(BudgetError),
    /// A part is undefined over some or all of its input.
    Undefined {
        what: Undef,
        everywhere: bool,
        /// The part reads the unknown.
        depends: bool,
        at: Span,
        written: String,
        found: String,
    },
}

impl From<BudgetError> for EvalErr {
    fn from(e: BudgetError) -> Self {
        EvalErr::Budget(e)
    }
}

impl EvalErr {
    /// The error of the program, for a part that does not depend on the unknown and is
    /// undefined everywhere; `None` otherwise.
    fn program_error(&self) -> Option<Unknown> {
        match self {
            EvalErr::Undefined {
                what,
                everywhere: true,
                depends: false,
                at,
                written,
                found,
            } => Some(match what {
                Undef::Division => Unknown::DivisionByZero { at: *at },
                Undef::Sqrt => Unknown::NegativeRoot {
                    at: *at,
                    written: written.clone(),
                },
                Undef::Log => Unknown::LogOfNonPositive {
                    at: *at,
                    found: found.clone(),
                },
                Undef::Power => Unknown::CannotEstimate,
            }),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------------------
// From the checked expression to the tree.

/// Whether `e` contains a call of one of the functions usable inside `estimate`.
fn has_estimate_function(e: &CheckedExpr) -> bool {
    let mut found = false;
    e.visit(&mut |x| {
        if let CheckedKind::Call(call) = &x.kind
            && call.callee.function().is_some_and(|f| f.inside_estimate)
        {
            found = true;
        }
    });
    found
}

/// Whether a part of this type is a number in the tree: a number, or a
/// formula, whose value the tree walks.
fn numeric(ty: &Type) -> bool {
    ty.is_numeric() || *ty == Type::Formula
}

fn arith(op: BinaryOp) -> Option<Op> {
    match op {
        BinaryOp::Add => Some(Op::Add),
        BinaryOp::Sub => Some(Op::Sub),
        BinaryOp::Mul => Some(Op::Mul),
        BinaryOp::Div => Some(Op::Div),
        BinaryOp::Pow => Some(Op::Pow),
        _ => None,
    }
}

/// The node of the tree of `Binary` nodes that link `k` of a flat chain
/// stands for, as an expression the interpreter evaluates: the operator
/// node itself for the first link, the chain up to the link for a later one.
fn flat_part(
    first: &CheckedExpr,
    links: &[crate::check::FlatStep],
    k: usize,
) -> Option<CheckedExpr> {
    let mut node = CheckedExpr::flat_node(first, links, k)?;
    let link = links.get(k)?;
    node.kind = if k == 0 {
        CheckedKind::Binary {
            op: link.op,
            op_span: link.op_span,
            lhs: Box::new(first.clone()),
            rhs: Box::new(link.rhs.clone()),
        }
    } else {
        CheckedKind::Flat {
            first: Box::new(first.clone()),
            links: links.get(..=k)?.to_vec(),
        }
    };
    Some(node)
}

/// How a call is compiled.
enum Plan {
    /// One of the five functions.
    Fun(Function),
    /// `abs` of a part that reads the unknown or holds one of the five.
    Abs,
    /// A constant part.
    Constant,
}

/// Builds the tree, evaluating the constant parts through the callback.
struct Compiler<'c, 'a> {
    cx: &'c mut Cx<'a>,
    unknown: Option<Slot>,
    /// The unknown's name: the symbol that stands for it in a formula.
    unknown_name: Option<&'c str>,
}

impl Compiler<'_, '_> {
    fn reads_unknown(&self, e: &CheckedExpr) -> bool {
        self.unknown.is_some_and(|s| e.reads(s))
    }

    /// Compile left to right. A leaf can itself be a deep formula or invoke
    /// the interpreter, so keep the surrounding expression off the native stack.
    fn compile(&mut self, root: &CheckedExpr) -> Result<Node, Unknown> {
        enum Work<'a> {
            Visit(&'a CheckedExpr),
            Neg,
            Abs,
            Fun(&'a CheckedExpr, &'a crate::check::Call, Function),
            Bin(Op, Span, bool),
            Part(Box<CheckedExpr>),
        }
        let mut work = vec![Work::Visit(root)];
        let mut values = Vec::new();
        while let Some(task) = work.pop() {
            let node = match task {
                Work::Visit(e) => match &e.kind {
                    CheckedKind::Number { value, .. } => Node::Const(value.clone()),
                    CheckedKind::Local(s) if Some(*s) == self.unknown => Node::Var,
                    CheckedKind::Unary {
                        op: UnaryOp::Neg,
                        arg,
                        ..
                    } if numeric(&arg.ty) => {
                        work.push(Work::Neg);
                        work.push(Work::Visit(arg));
                        continue;
                    }
                    CheckedKind::Binary {
                        op,
                        op_span,
                        lhs,
                        rhs,
                    } if numeric(&lhs.ty) && numeric(&rhs.ty) && arith(*op).is_some() => {
                        work.push(Work::Bin(
                            arith(*op).ok_or(Unknown::Unsupported)?,
                            *op_span,
                            self.reads_unknown(e),
                        ));
                        work.push(Work::Visit(rhs));
                        work.push(Work::Visit(lhs));
                        continue;
                    }
                    // The tree of `Binary` nodes it stands for, compiled as
                    // above: the topmost node that is no arithmetic on
                    // numbers is a part of its own, below the nodes above it.
                    // A longer chain than a written tree could be is a part.
                    CheckedKind::Flat { first, links }
                        if links.len() <= crate::syntax::NESTING_LIMIT as usize =>
                    {
                        let mut lty = &first.ty;
                        let mut part = None;
                        for (k, l) in links.iter().enumerate() {
                            if !(numeric(lty) && numeric(&l.rhs.ty) && arith(l.op).is_some()) {
                                part = Some(k);
                            }
                            lty = &l.ty;
                        }
                        if part.is_some_and(|k| k.saturating_add(1) == links.len()) {
                            self.constant(e)?
                        } else {
                            let mut reads = Vec::with_capacity(links.len());
                            let mut r = self.reads_unknown(first);
                            for l in links {
                                r = r || self.reads_unknown(&l.rhs);
                                reads.push(r);
                            }
                            let start = part.map_or(0, |k| k.saturating_add(1));
                            for (j, l) in links.iter().enumerate().skip(start).rev() {
                                let depends = reads.get(j).copied().unwrap_or(true);
                                let op = arith(l.op).ok_or(Unknown::Unsupported)?;
                                work.push(Work::Bin(op, l.op_span, depends));
                                work.push(Work::Visit(&l.rhs));
                            }
                            match part {
                                None => work.push(Work::Visit(first)),
                                Some(k) => {
                                    let node =
                                        flat_part(first, links, k).ok_or(Unknown::Unsupported)?;
                                    work.push(Work::Part(Box::new(node)));
                                }
                            }
                            continue;
                        }
                    }
                    CheckedKind::Call(call) => {
                        match (self.call_plan(e, call), call.args.as_slice()) {
                            (Plan::Fun(f), [arg]) => {
                                work.push(Work::Fun(e, call, f));
                                work.push(Work::Visit(&arg.expr));
                                continue;
                            }
                            (Plan::Abs, [arg]) => {
                                work.push(Work::Abs);
                                work.push(Work::Visit(&arg.expr));
                                continue;
                            }
                            _ => self.constant(e)?,
                        }
                    }
                    _ => self.constant(e)?,
                },
                Work::Part(e) => self.constant(&e)?,
                Work::Neg => Node::Neg(Box::new(values.pop().ok_or(Unknown::Unsupported)?)),
                Work::Abs => Node::Abs(Box::new(values.pop().ok_or(Unknown::Unsupported)?)),
                Work::Fun(e, call, f) => {
                    self.fun_node(e, call, f, values.pop().ok_or(Unknown::Unsupported)?)
                }
                Work::Bin(op, at, depends) => {
                    let rhs = Box::new(values.pop().ok_or(Unknown::Unsupported)?);
                    let lhs = Box::new(values.pop().ok_or(Unknown::Unsupported)?);
                    Node::Bin {
                        op,
                        lhs,
                        rhs,
                        at,
                        depends,
                    }
                }
            };
            values.push(node);
        }
        values.pop().ok_or(Unknown::Unsupported)
    }

    /// How a call is compiled.
    #[inline(never)]
    fn call_plan(&self, e: &CheckedExpr, call: &crate::check::Call) -> Plan {
        let row = match call.callee {
            Callee::Library { .. } => call.callee.function(),
            Callee::Define(_) | Callee::Tool(_) => None,
        };
        let estimate_fn = row
            .filter(|f| f.inside_estimate)
            .and_then(|_| Function::from_name(call.name.as_str()));
        match (estimate_fn, call.args.as_slice()) {
            (Some(f), [_]) => Plan::Fun(f),
            (None, [arg])
                if row.is_some()
                    && call.name.as_str() == "abs"
                    && numeric(&arg.expr.ty)
                    && (self.reads_unknown(e) || has_estimate_function(e)) =>
            {
                Plan::Abs
            }
            _ => Plan::Constant,
        }
    }

    /// The node of a call of one of the five functions, its argument
    /// compiled.
    #[inline(never)]
    fn fun_node(&self, e: &CheckedExpr, call: &crate::check::Call, f: Function, a: Node) -> Node {
        Node::Fun {
            f,
            arg: Box::new(a),
            at: call.name.span,
            written: e.print(),
            arg_written: call
                .args
                .first()
                .map(|arg| arg.expr.print())
                .unwrap_or_default(),
            depends: self.reads_unknown(e),
        }
    }

    /// A part the interpreter evaluates, exactly, once.
    fn constant(&mut self, e: &CheckedExpr) -> Result<Node, Unknown> {
        if self.reads_unknown(e) || has_estimate_function(e) {
            return Err(Unknown::Unsupported);
        }
        match self.cx.evaluate(e)? {
            Value::Number(n) => Ok(Node::Const(n)),
            Value::Formula(f) => self.formula(f.formula(), e),
            Value::Exact(x) => {
                self.formula(&Formula::from_exact(&ExactValue::Real((*x).clone())), e)
            }
            _ => Err(Unknown::Unsupported),
        }
    }

    /// The tree of a formula value, the value of the part `e`. One pass,
    /// charged one round per node, finds its depth and its symbols; a symbol
    /// other than the unknown is `symbols_left`.
    fn formula(&mut self, f: &Formula, e: &CheckedExpr) -> Result<Node, Unknown> {
        let mut deepest = 0usize;
        let mut others: Option<String> = None;
        let mut stack: Vec<(Formula, usize)> = vec![(f.clone(), 1)];
        while let Some((g, depth)) = stack.pop() {
            self.cx.budget().charge(steps::ENGINE_ROUND)?;
            deepest = deepest.max(depth);
            if deepest > FORMULA_DEPTH {
                return Err(Unknown::Unsupported);
            }
            let next = depth.saturating_add(1);
            match g.kind() {
                Kind::Num(_) => {}
                Kind::Sym(s) => {
                    if s.name() != "pi"
                        && Some(s.name()) != self.unknown_name
                        && others.as_deref().is_none_or(|o| s.name() < o)
                    {
                        others = Some(s.name().to_string());
                    }
                }
                Kind::Neg(a) | Kind::Call(_, a) => stack.push((a.clone(), next)),
                Kind::Add(a, b)
                | Kind::Sub(a, b)
                | Kind::Mul(a, b)
                | Kind::Div(a, b)
                | Kind::Pow(a, b) => {
                    stack.push((b.clone(), next));
                    stack.push((a.clone(), next));
                }
            }
        }
        if let Some(symbol) = others {
            return Err(Unknown::SymbolsLeft {
                at: e.span,
                written: e.print(),
                symbol,
            });
        }
        Ok(self.formula_node(f, e.span)?.0)
    }

    /// The tree of `f`, whose depth [`Compiler::formula`] has bounded and
    /// whose only symbol is the unknown, with whether it reads the unknown.
    /// Every part is placed at `at`, the part of the program whose value
    /// `f` is.
    fn formula_node(&mut self, f: &Formula, at: Span) -> Result<(Node, bool), Unknown> {
        // The children are built in this small frame and combined in
        // frames of their own (guide section 3.2).
        match f.kind() {
            Kind::Num(r) => Ok((Node::Const(r.clone()), false)),
            Kind::Sym(s) if s.name() == "pi" => Ok((Node::Pi, false)),
            Kind::Sym(_) => Ok((Node::Var, true)),
            Kind::Neg(a) | Kind::Call(_, a) => {
                let child = self.formula_node(a, at)?;
                self.formula_unary(f, child, at)
            }
            Kind::Add(a, b)
            | Kind::Sub(a, b)
            | Kind::Mul(a, b)
            | Kind::Div(a, b)
            | Kind::Pow(a, b) => {
                let l = self.formula_node(a, at)?;
                let r = self.formula_node(b, at)?;
                Ok(formula_bin(f, l, r, at))
            }
        }
    }

    /// The node of a minus sign or a function, its argument built.
    #[inline(never)]
    fn formula_unary(
        &mut self,
        f: &Formula,
        (n, depends): (Node, bool),
        at: Span,
    ) -> Result<(Node, bool), Unknown> {
        let (func, a) = match f.kind() {
            Kind::Neg(_) => return Ok((Node::Neg(Box::new(n)), depends)),
            Kind::Call(Func::Abs, _) => return Ok((Node::Abs(Box::new(n)), depends)),
            Kind::Call(func, a) => (*func, a),
            _ => return Err(Unknown::Unsupported),
        };
        let fun = Function::from_name(func.name()).ok_or(Unknown::Unsupported)?;
        let budget = self.cx.budget();
        let written = print_raw(f, budget).map_err(formula_unknown)?;
        let arg_written = print_raw(a, budget).map_err(formula_unknown)?;
        Ok((
            Node::Fun {
                f: fun,
                arg: Box::new(n),
                at,
                written,
                arg_written,
                depends,
            },
            depends,
        ))
    }
}

/// The node of an operator of a formula, its operands built.
#[inline(never)]
fn formula_bin(
    f: &Formula,
    (l, dl): (Node, bool),
    (r, dr): (Node, bool),
    at: Span,
) -> (Node, bool) {
    let op = match f.kind() {
        Kind::Sub(..) => Op::Sub,
        Kind::Mul(..) => Op::Mul,
        Kind::Div(..) => Op::Div,
        Kind::Pow(..) => Op::Pow,
        _ => Op::Add,
    };
    let depends = dl || dr;
    (
        Node::Bin {
            op,
            lhs: Box::new(l),
            rhs: Box::new(r),
            at,
            depends,
        },
        depends,
    )
}

/// A formula error while printing a part for a message: a budget, or
/// nothing the engine can report.
fn formula_unknown(e: crate::formula::FormulaError) -> Unknown {
    match e {
        crate::formula::FormulaError::Budget(b) => Unknown::Budget(b),
        crate::formula::FormulaError::TooLarge => Unknown::Budget(BudgetError::Digits),
        _ => Unknown::Unsupported,
    }
}

// ---------------------------------------------------------------------------------------
// Exact evaluation.

/// A result kept only while it fits `cap` limbs (no cap: any size).
fn capped(r: Rat, cap: Option<usize>) -> Option<Rat> {
    match cap {
        Some(c) if r.limbs() > c => None,
        _ => Some(r),
    }
}

/// The exact value of the tree with the unknown at `x`, charged; `None` when it has none
/// that this path can compute (a function away from its exact cases, a power with no exact
/// root, a division by zero, which the bounds then report) or when it outgrows `cap`.
fn exact(
    node: &Node,
    x: Option<&Rat>,
    b: &mut Budget,
    cap: Option<usize>,
) -> Result<Option<Rat>, BudgetError> {
    let mut values: Vec<Rat> = Vec::new();
    for part in node.postorder() {
        let value = match part {
            Node::Const(r) => capped(r.clone(), cap),
            Node::Pi => None,
            Node::Var => x.cloned(),
            Node::Neg(_) => values.pop().map(|v| v.neg()),
            Node::Abs(_) => values.pop().map(|v| v.abs()),
            Node::Fun { f, .. } => {
                let arg = values.pop().ok_or(BudgetError::Steps)?;
                exact_fun(*f, &arg, b, cap)?
            }
            Node::Bin { op, .. } => {
                let r = values.pop().ok_or(BudgetError::Steps)?;
                let l = values.pop().ok_or(BudgetError::Steps)?;
                exact_bin(*op, &l, &r, b, cap)?
            }
        };
        let Some(value) = value else { return Ok(None) };
        values.push(value);
    }
    Ok(values.pop())
}

#[inline(never)]
fn exact_fun(
    f: Function,
    a: &Rat,
    b: &mut Budget,
    cap: Option<usize>,
) -> Result<Option<Rat>, BudgetError> {
    b.charge_other_op(&[a])?;
    Ok(f.exact(a).and_then(|v| capped(v, cap)))
}

#[inline(never)]
fn exact_bin(
    op: Op,
    l: &Rat,
    r: &Rat,
    b: &mut Budget,
    cap: Option<usize>,
) -> Result<Option<Rat>, BudgetError> {
    let v = match op {
        Op::Add => {
            let v = l + r;
            b.charge_add_like(&[l, r, &v])?;
            v
        }
        Op::Sub => {
            let v = l - r;
            b.charge_add_like(&[l, r, &v])?;
            v
        }
        Op::Mul => {
            let v = l * r;
            b.charge_other_op(&[l, r, &v])?;
            v
        }
        Op::Div => match l.checked_div(r) {
            Ok(v) => {
                b.charge_other_op(&[l, r, &v])?;
                v
            }
            Err(_) => return Ok(None),
        },
        Op::Pow => match l.pow(r, b.limits().number_digits) {
            Ok(v) => {
                b.charge_other_op(&[l, r, &v])?;
                v
            }
            Err(NumError::TooLarge) if cap.is_none() => {
                return Err(BudgetError::Digits);
            }
            Err(_) => return Ok(None),
        },
    };
    if cap.is_none() {
        b.check_digits(&v)?;
    }
    Ok(capped(v, cap))
}

/// The exact value of a tree without the unknown in the form `a + b * sqrt(d)`,
/// computed with `formula::ExactValue`. Returns `None` when
/// it has none there (a function away from its exact cases, roots of different numbers
/// added, a power with a fractional exponent of a root, a division by zero or the root of
/// a negative number, which the bounds then report).
fn exact_root(node: &Node, b: &mut Budget) -> Result<Option<ExactValue>, BudgetError> {
    let mut values: Vec<Option<ExactValue>> = Vec::new();
    for n in node.postorder() {
        let value = match n {
            Node::Const(r) => Some(ExactValue::Rat(r.clone())),
            Node::Pi | Node::Var => None,
            Node::Bin { op, .. } => {
                let r = values.pop().flatten();
                let l = values.pop().flatten();
                match (l, r) {
                    (Some(l), Some(r)) => exact_root_bin(*op, &l, &r, b)?,
                    _ => None,
                }
            }
            _ => match (n, values.pop().flatten()) {
                (Node::Neg(_), Some(a)) => Some(a.neg()),
                (Node::Abs(_), Some(a)) => Some(a.abs()),
                (Node::Fun { f, .. }, Some(a)) => exact_root_fun(*f, &a, b)?,
                _ => None,
            },
        };
        values.push(value);
    }
    Ok(values.pop().flatten())
}

/// A formula error of the exact path: a budget is passed on, any other means no exact
/// value here.
fn exact_root_result(
    r: Result<ExactValue, crate::formula::FormulaError>,
    b: &mut Budget,
) -> Result<Option<ExactValue>, BudgetError> {
    use crate::formula::FormulaError as F;
    match r {
        Ok(v) => {
            let parts: Vec<&Rat> = match &v {
                ExactValue::Rat(q) => vec![q],
                ExactValue::Real(x) => vec![x.rational_part(), x.root_coefficient()],
            };
            b.charge_other_op(&parts)?;
            Ok(Some(v))
        }
        Err(F::Budget(e)) => Err(e),
        Err(F::TooLarge) => Err(BudgetError::Digits),
        Err(_) => Ok(None),
    }
}

#[inline(never)]
fn exact_root_fun(
    f: Function,
    a: &ExactValue,
    b: &mut Budget,
) -> Result<Option<ExactValue>, BudgetError> {
    match (f, a) {
        (Function::Sqrt, _) => {
            let r = a.sqrt(b);
            exact_root_result(r, b)
        }
        (_, ExactValue::Rat(q)) => Ok(exact_fun(f, q, b, None)?.map(ExactValue::Rat)),
        _ => Ok(None),
    }
}

#[inline(never)]
fn exact_root_bin(
    op: Op,
    l: &ExactValue,
    r: &ExactValue,
    b: &mut Budget,
) -> Result<Option<ExactValue>, BudgetError> {
    let v = match op {
        Op::Add => l.add(r),
        Op::Sub => l.sub(r),
        Op::Mul => l.mul(r),
        Op::Div => l.div(r),
        Op::Pow => match r.as_rat().and_then(Rat::to_int) {
            Some(n) => l.pow_int(&n, b),
            None => match (l.as_rat(), r.as_rat()) {
                (Some(x), Some(y)) => {
                    return Ok(exact_bin(Op::Pow, x, y, b, None)?.map(ExactValue::Rat));
                }
                _ => return Ok(None),
            },
        },
    };
    exact_root_result(v, b)
}

/// The tree of `a + b * sqrt(d)`, its parts placed at `at`.
fn closed_form(x: &crate::formula::ExactReal, at: Span) -> Node {
    let root = Node::Fun {
        f: Function::Sqrt,
        arg: Box::new(Node::Const(Rat::from_int(x.radicand().clone()))),
        at,
        written: String::new(),
        arg_written: String::new(),
        depends: false,
    };
    let bin = |op, lhs, rhs| Node::Bin {
        op,
        lhs: Box::new(lhs),
        rhs: Box::new(rhs),
        at,
        depends: false,
    };
    let scaled = if x.root_coefficient().is_one() {
        root
    } else {
        bin(Op::Mul, Node::Const(x.root_coefficient().clone()), root)
    };
    if x.rational_part().is_zero() {
        scaled
    } else {
        bin(Op::Add, Node::Const(x.rational_part().clone()), scaled)
    }
}

// ---------------------------------------------------------------------------------------
// Bounds.

fn undefined(
    what: Undef,
    everywhere: bool,
    depends: bool,
    at: Span,
    written: &str,
    found: String,
) -> EvalErr {
    EvalErr::Undefined {
        what,
        everywhere,
        depends,
        at,
        written: written.to_string(),
        found,
    }
}

/// Maps a numeric error of the part at `at`.
fn numeric_err(e: NumericError, depends: bool, at: Span, written: &str, found: String) -> EvalErr {
    match e {
        NumericError::Budget(b) => EvalErr::Budget(b),
        NumericError::Undefined(u) => {
            undefined(Undef::of(u.kind), u.everywhere, depends, at, written, found)
        }
    }
}

/// Bounds on the tree with the unknown in `x`. A compiled expression may
/// wrap a formula value, each up to 200 levels deep. On ARM64 a recursive
/// debug build used nearly 5 KiB per level before doing interval arithmetic.
fn bounds(
    node: &Node,
    x: Option<&Ball>,
    p: &Precision,
    m: &mut Meter<'_>,
) -> Result<Ball, EvalErr> {
    let mut values: Vec<Ball> = Vec::new();
    let missing = || EvalErr::Budget(BudgetError::Steps);
    for part in node.postorder() {
        let value = match part {
            Node::Const(r) => Ball::point(r.clone()),
            Node::Pi => numeric::elementary::pi(p, m)
                .map_err(|err| numeric_err(err, false, Span::new(0, 0), "pi", String::new()))?,
            Node::Var => x.cloned().ok_or_else(missing)?,
            Node::Neg(_) => values.pop().ok_or_else(missing)?.neg(),
            Node::Abs(_) => values.pop().ok_or_else(missing)?.abs(),
            Node::Fun { .. } => fun_bounds(part, values.pop().ok_or_else(missing)?, p, m)?,
            Node::Bin { .. } => {
                let r = values.pop().ok_or_else(missing)?;
                let l = values.pop().ok_or_else(missing)?;
                bin_bounds(part, l, r, p, m)?
            }
        };
        values.push(value);
    }
    values.pop().ok_or_else(missing)
}

/// The bounds of a function node, its argument bounded.
#[inline(never)]
fn fun_bounds(node: &Node, a: Ball, p: &Precision, m: &mut Meter<'_>) -> Result<Ball, EvalErr> {
    let Node::Fun {
        f,
        at,
        written,
        arg_written,
        depends,
        ..
    } = node
    else {
        return Err(EvalErr::Budget(BudgetError::Steps));
    };
    if a.is_point()
        && let Some(v) = f.exact(a.lo())
    {
        return Ok(Ball::point(v));
    }
    let found = if a.is_point() {
        a.lo().to_text()
    } else {
        arg_written.clone()
    };
    f.apply(&a, p, m)
        .map_err(|e| numeric_err(e, *depends, *at, written, found))
}

/// The bounds of an operator node, its operands bounded.
#[inline(never)]
fn bin_bounds(
    node: &Node,
    l: Ball,
    r: Ball,
    p: &Precision,
    m: &mut Meter<'_>,
) -> Result<Ball, EvalErr> {
    let Node::Bin {
        op, at, depends, ..
    } = node
    else {
        return Err(EvalErr::Budget(BudgetError::Steps));
    };
    let err = |e| numeric_err(e, *depends, *at, "", String::new());
    match op {
        Op::Add => l.add(&r, p, m).map_err(err),
        Op::Sub => l.sub(&r, p, m).map_err(err),
        Op::Mul => l.mul(&r, p, m).map_err(err),
        Op::Div => match l.div(&r, p, m) {
            Ok(v) => Ok(v),
            Err(NumericError::Undefined(u)) if !u.everywhere => {
                // Bounds that only touch zero do not tell; a divisor whose
                // exact value is zero, `sqrt(2) - sqrt(2)`, divides by zero
                // everywhere, as the same division outside `estimate` does.
                // A divisor that reads the unknown has no exact value here.
                if let Node::Bin { rhs, .. } = node
                    && exact_root(rhs, m.budget())?.is_some_and(|v| v.is_zero())
                {
                    return Err(undefined(
                        Undef::Division,
                        true,
                        *depends,
                        *at,
                        "",
                        String::new(),
                    ));
                }
                Err(err(NumericError::Undefined(u)))
            }
            Err(e) => Err(err(e)),
        },
        Op::Pow => {
            let whole = if r.is_point() && r.lo().is_whole() {
                r.lo().to_i64()
            } else {
                None
            };
            if let Some(n) = whole {
                return l.pow(n, p, m).map_err(err);
            }
            if l.lo().signum() > 0 {
                let log = numeric::log(&l, p, m).map_err(err)?;
                let y = r.mul(&log, p, m).map_err(err)?;
                numeric::exp(&y, p, m).map_err(err)
            } else {
                Err(undefined(
                    Undef::Power,
                    l.hi().signum() <= 0,
                    *depends,
                    *at,
                    "",
                    String::new(),
                ))
            }
        }
    }
}

/// One round of a loop of the engine.
fn round(m: &mut Meter<'_>) -> Result<(), BudgetError> {
    m.budget().charge(steps::ENGINE_ROUND)
}

// ---------------------------------------------------------------------------------------
// The engine.

/// Why a roots evaluation failed.
#[derive(Clone, Debug)]
enum Fail {
    Budget(BudgetError),
    Program(Unknown),
}

impl From<BudgetError> for Fail {
    fn from(e: BudgetError) -> Self {
        Fail::Budget(e)
    }
}

impl From<NumericError> for Fail {
    fn from(e: NumericError) -> Self {
        match e {
            NumericError::Budget(b) => Fail::Budget(b),
            // Only the bounds report a part undefined, and they never come here.
            NumericError::Undefined(_) => Fail::Program(Unknown::CannotEstimate),
        }
    }
}

/// The difference of the two sides over `x`.
fn difference(
    lhs: &Node,
    rhs: &Node,
    x: &Ball,
    p: &Precision,
    m: &mut Meter<'_>,
) -> Result<Diff, Fail> {
    if x.is_point() {
        let l = exact(lhs, Some(x.lo()), m.budget(), Some(SCAN_EXACT_LIMBS))?;
        let r = exact(rhs, Some(x.lo()), m.budget(), Some(SCAN_EXACT_LIMBS))?;
        if let (Some(l), Some(r)) = (l, r) {
            let d = &l - &r;
            m.budget().charge_add_like(&[&l, &r, &d])?;
            return Ok(Diff::Value(Ball::point(d)));
        }
    }
    // A side's bounds, or whether it is undefined on all of `x`.
    let side = |node: &Node, m: &mut Meter<'_>| -> Result<Result<Ball, bool>, Fail> {
        match bounds(node, Some(x), p, m) {
            Ok(b) => Ok(Ok(b)),
            Err(EvalErr::Budget(e)) => Err(Fail::Budget(e)),
            Err(e) => match e.program_error() {
                Some(u) => Err(Fail::Program(u)),
                None => Ok(Err(matches!(
                    e,
                    EvalErr::Undefined {
                        everywhere: true,
                        ..
                    }
                ))),
            },
        }
    };
    let l = match side(lhs, m)? {
        Ok(b) => b,
        Err(everywhere) => return Ok(Diff::Undefined { everywhere }),
    };
    let r = match side(rhs, m)? {
        Ok(b) => b,
        Err(everywhere) => return Ok(Diff::Undefined { everywhere }),
    };
    Ok(Diff::Value(l.sub(&r, p, m)?))
}

impl MathEngine for Engine {
    fn estimate_value(
        &self,
        e: &CheckedExpr,
        digits: u32,
        cx: &mut Cx<'_>,
    ) -> Result<Enclosure, Unknown> {
        let node = Compiler {
            cx,
            unknown: None,
            unknown_name: None,
        }
        .compile(e)?;
        let n = u64::from(digits);
        let budget = cx.budget();
        if let Some(v) = exact(&node, None, budget, None)? {
            return Ok(Enclosure::point(v));
        }
        // Exact roots (guide section 7: "exact square roots"): a value
        // `a + b * sqrt(d)` with `b = 0` is exact; with `b != 0` it is not a
        // fraction, so its bounds, computed from that closed form, cannot
        // straddle an N-digit value for ever, as those of `sqrt(2) * sqrt(2)`
        // computed part by part do.
        let node = match exact_root(&node, budget)? {
            Some(ExactValue::Rat(v)) => return Ok(Enclosure::point(v)),
            Some(ExactValue::Real(x)) => closed_form(&x, e.span),
            None => match numeric::closed::reduce(&node, budget)? {
                Node::Const(v) => return Ok(Enclosure::point(v)),
                reduced => reduced,
            },
        };
        let mut m = Meter::new(budget);
        // The bounds at the last precision, when they do not agree: core
        // then says which value they straddle.
        let mut last = None;
        for wp in numeric::working_precisions(n) {
            round(&mut m)?;
            let p = Precision::new(wp, &mut m).map_err(|e| match e {
                NumericError::Budget(b) => Unknown::Budget(b),
                NumericError::Undefined(_) => Unknown::CannotEstimate,
            })?;
            match bounds(&node, None, &p, &mut m) {
                Ok(b) => {
                    let enclosure = Enclosure {
                        lower: b.lo().clone(),
                        upper: b.hi().clone(),
                    };
                    if agree(b.lo(), b.hi(), n, m.budget())?.is_some() {
                        return Ok(enclosure);
                    }
                    last = Some(enclosure);
                }
                Err(EvalErr::Budget(e)) => return Err(e.into()),
                Err(u) => {
                    if let Some(err) = u.program_error() {
                        return Err(err);
                    }
                    last = None;
                }
            }
        }
        last.ok_or(Unknown::CannotEstimate)
    }

    fn enclose(&self, f: &Formula, digits: u64, cx: &mut Cx<'_>) -> Result<Enclosure, Unknown> {
        enclose_constant(f, digits, cx)
    }

    fn estimate_roots(
        &self,
        eq: &Equation<'_>,
        digits: u32,
        cx: &mut Cx<'_>,
    ) -> Result<EstimateOutcome, Unknown> {
        let mut c = Compiler {
            cx,
            unknown: Some(eq.unknown),
            unknown_name: Some(eq.unknown_name),
        };
        let lhs = c.compile(eq.lhs)?;
        let rhs = c.compile(eq.rhs)?;
        let n = u64::from(digits);
        let count = match polynomial_count(&lhs, &rhs, eq.range, cx.budget()) {
            Ok(n) => Some(crate::num::Nat::from_usize(n)),
            Err(algebra::Fail::NoMethod) => None,
            Err(algebra::Fail::Budget(e)) => return Err(Unknown::Budget(e)),
        };
        let mut m = Meter::new(cx.budget());
        let (a, b) = eq.range;
        let found = find_roots(
            a,
            b,
            n,
            &mut m,
            |x: &Ball, p: &Precision, m: &mut Meter<'_>| difference(&lhs, &rhs, x, p, m),
        );
        match found {
            Ok(roots) => Ok(EstimateOutcome {
                roots: roots
                    .into_iter()
                    .map(|(lower, upper)| Enclosure { lower, upper })
                    .collect(),
                count,
            }),
            Err(RootsError::CannotEstimate) => Err(Unknown::CannotEstimate),
            Err(RootsError::Eval(Fail::Budget(e))) => Err(Unknown::Budget(e)),
            Err(RootsError::Eval(Fail::Program(u))) => Err(u),
        }
    }

    fn solve(
        &self,
        eqs: &[Relation],
        unknowns: &[Symbol],
        cx: &mut Cx<'_>,
    ) -> Result<SolveOutcome, Unknown> {
        algebra::solve(eqs, unknowns, cx)
    }

    fn factor(&self, f: &Formula, cx: &mut Cx<'_>) -> Result<Vec<Formula>, Unknown> {
        algebra::factor::factors(f, cx.budget()).map_err(algebra_error)
    }
    fn partial_fractions(&self, f: &Formula, cx: &mut Cx<'_>) -> Result<Formula, Unknown> {
        algebra::factor::partial(f, cx.budget()).map_err(algebra_error)
    }

    fn differentiate(
        &self,
        f: &Formula,
        unknown: Symbol,
        cx: &mut Cx<'_>,
    ) -> Result<Formula, Unknown> {
        calculus::differentiate(f, &unknown, cx)
    }
}

#[cfg(test)]
mod tests;

/// [`MathEngine::enclose`]: bounds on a constant formula whose only symbol is `pi`, at `digits`
/// digits after the point, after the exact paths of `estimate`, which give a point.
fn enclose_constant(f: &Formula, digits: u64, cx: &mut Cx<'_>) -> Result<Enclosure, Unknown> {
    let mut stack: Vec<(&Formula, usize)> = vec![(f, 1)];
    while let Some((g, depth)) = stack.pop() {
        cx.budget().charge(steps::ENGINE_ROUND)?;
        if depth > FORMULA_DEPTH {
            return Err(Unknown::Unsupported);
        }
        match g.kind() {
            Kind::Sym(s) if s.name() != "pi" => return Err(Unknown::Unsupported),
            Kind::Num(_) | Kind::Sym(_) => {}
            Kind::Neg(a) | Kind::Call(_, a) => stack.push((a, depth + 1)),
            Kind::Add(a, b)
            | Kind::Sub(a, b)
            | Kind::Mul(a, b)
            | Kind::Div(a, b)
            | Kind::Pow(a, b) => {
                stack.push((b, depth + 1));
                stack.push((a, depth + 1));
            }
        }
    }
    let at = Span::new(0, 0);
    let mut c = Compiler {
        cx,
        unknown: None,
        unknown_name: None,
    };
    let node = c.formula_node(f, at)?.0;
    let budget = cx.budget();
    if let Some(v) = exact(&node, None, budget, None)? {
        return Ok(Enclosure::point(v));
    }
    let node = match exact_root(&node, budget)? {
        Some(ExactValue::Rat(v)) => return Ok(Enclosure::point(v)),
        Some(ExactValue::Real(x)) => closed_form(&x, at),
        None => match numeric::closed::reduce(&node, budget)? {
            Node::Const(v) => return Ok(Enclosure::point(v)),
            reduced => reduced,
        },
    };
    let mut m = Meter::new(budget);
    round(&mut m)?;
    let p = Precision::new(digits, &mut m).map_err(|e| match e {
        NumericError::Budget(b) => Unknown::Budget(b),
        NumericError::Undefined(_) => Unknown::CannotEstimate,
    })?;
    match bounds(&node, None, &p, &mut m) {
        Ok(b) => Ok(Enclosure {
            lower: b.lo().clone(),
            upper: b.hi().clone(),
        }),
        Err(EvalErr::Budget(e)) => Err(e.into()),
        Err(_) => Err(Unknown::CannotEstimate),
    }
}

// Reuse the compiled constants: a second evaluator pass could call tools twice.
fn polynomial_count(
    lhs: &Node,
    rhs: &Node,
    range: (&Rat, &Rat),
    b: &mut Budget,
) -> algebra::R<usize> {
    use crate::formula::Poly;
    use algebra::Fail;
    let x = Symbol::new("x");
    let mut todo = vec![(rhs, false), (lhs, false)];
    let mut done: Vec<Poly> = Vec::new();
    while let Some((node, visited)) = todo.pop() {
        algebra::round(b)?;
        match node {
            Node::Const(n) => done.push(Poly::constant(n.clone())),
            Node::Var => done.push(Poly::symbol(x.clone())),
            Node::Neg(child) if !visited => {
                todo.push((node, true));
                todo.push((child, false));
            }
            Node::Neg(_) => {
                let p = done.pop().ok_or(Fail::NoMethod)?;
                done.push(p.neg(b)?);
            }
            Node::Bin { lhs, rhs, .. } if !visited => {
                todo.push((node, true));
                todo.push((rhs, false));
                todo.push((lhs, false));
            }
            Node::Bin { op, .. } => {
                let r = done.pop().ok_or(Fail::NoMethod)?;
                let l = done.pop().ok_or(Fail::NoMethod)?;
                done.push(match op {
                    Op::Add => l.add(&r, b)?,
                    Op::Sub => l.sub(&r, b)?,
                    Op::Mul => l.mul(&r, b)?,
                    Op::Div => l.div_rat(&r.as_constant().ok_or(Fail::NoMethod)?, b)?,
                    Op::Pow => l.pow(
                        r.as_constant()
                            .and_then(|a| a.to_int())
                            .and_then(|i| i.to_u64())
                            .ok_or(Fail::NoMethod)?,
                        b,
                    )?,
                });
            }
            _ => return Err(Fail::NoMethod),
        }
    }
    let [l, r] = done.as_slice() else {
        return Err(Fail::NoMethod);
    };
    algebra::sturm::count(&l.sub(r, b)?, &x, Some(range), b)
}

fn algebra_error(e: algebra::Fail) -> Unknown {
    match e {
        algebra::Fail::NoMethod => Unknown::Unsupported,
        algebra::Fail::Budget(b) => Unknown::Budget(b),
    }
}

//! The checked tree: the program with every name resolved to a slot and
//! every expression typed. The evaluator, `search/`, `prove/`, the formula
//! code and `math/` walk it; none of them looks a name up by
//! string or derives a type again.
//!
//! # Frames and slots
//!
//! A value name is a [`Slot`]: an index into the *current frame*. There are
//! two kinds of frame, and an expression only ever refers to its own:
//!
//! - **The program frame.** Top-level statements run in it. It holds every
//!   top-level `let`, and every name bound inside a top-level expression: the
//!   binders of `find`, `count`, `all`, `some` and list building, the state
//!   name and the `for` name of `repeat`, the state name of `search`, the
//!   unknown of `estimate … for x in a..b`, and the variables of a `prove`
//!   claim. Its size is [`CheckedProgram::frame_size`].
//! - **A definition's frame.** A call to a `define` makes a fresh frame of
//!   [`CheckedDefine::frame_size`] slots. Slots `0..params.len()` hold the
//!   arguments, in parameter order; the names bound inside the body follow.
//!   A body never sees the program frame (grammar.md section 3: a body does
//!   not see top-level `let` names), so no slot in a body refers to it.
//!
//! Every name gets its own slot, numbered in the order the checker meets the
//! declarations (which is program order); a slot is never shared by two
//! names, so the evaluator needs no scoping of its own. A slot is written
//! when its name is bound (the `let` statement runs, a binder takes a value,
//! a round of `repeat` starts) and read only where the name is in scope.
//! Named values (`cat`, `monday`) are not slots: they are
//! [`CheckedKind::NamedValue`].
//!
//! # What a node carries
//!
//! Every [`CheckedExpr`] has its type, its span (an error about the node
//! points at its start), and an [`Origin`] from which the expression's
//! canonical print is made on demand, for the messages that fill in an
//! expression. Operator nodes also carry the operator's span, where their
//! errors point (output.md section 5). Conditions keep their structure:
//! `and`, chains, `distinct(…)` and comparisons are the nodes the program
//! wrote, so enumeration and `prove` can classify them by shape.
//!
//! A value that must be checked when it is passed or returned (implementation
//! guide section 6.2) carries a [`RunCheck`]: on a call argument, on the value
//! of a definition's body or clause, and on the ends of a range.

use std::collections::BTreeSet;
use std::rc::Rc;

use crate::formula::Symbol;
use crate::host::ToolDecl;
use crate::library::{CompoundUnit, FUNCTIONS, Function, UnitRegistry};
use crate::num::Rat;
use crate::syntax::ast::{self, Best, BinaryOp, CompareOp, Ident, Quantifier, UnaryOp};
use crate::syntax::{Span, print_expr};
use crate::types::{Accept, Type, TypeId, Types};
use crate::value::Value;

/// A value name: an index into the current frame (see the module
/// documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot(pub u32);

impl Slot {
    /// The index as a `usize`.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A definition: its position in [`CheckedProgram::defines`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DefineId(pub u32);

/// A host tool: its position in [`CheckedProgram::tools`], which is the
/// order of the host's declarations (`Scope::tools`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ToolId(pub u32);

/// Where an expression came from: the program's syntax tree and the span of
/// the expression in it, from which its canonical print is made.
#[derive(Clone, Debug)]
pub struct Origin {
    tree: Rc<ast::Program>,
    span: Span,
}

impl Origin {
    pub(super) fn new(tree: Rc<ast::Program>, span: Span) -> Origin {
        Origin { tree, span }
    }

    /// The syntax node of the expression, if the tree has one with this
    /// span (it always has, for an origin the checker made).
    pub fn expr(&self) -> Option<&ast::Expr> {
        find_expr(&self.tree, self.span)
    }

    /// The expression in its canonical print, as messages fill it in:
    /// `2^(1 / 5)`, `sin(1)`. Empty if the node cannot be found.
    pub fn print(&self) -> String {
        match self.expr() {
            Some(e) => print_expr(e),
            None => flat_prefix(&self.tree, self.span).unwrap_or_default(),
        }
    }
}

/// An expression with its type.
#[derive(Clone, Debug)]
pub struct CheckedExpr {
    /// What the expression is.
    pub kind: CheckedKind,
    /// Its type.
    pub ty: Type,
    /// Where it was written. An error about the node points at the start.
    pub span: Span,
    /// The syntax it came from, for its canonical print.
    pub origin: Origin,
}

impl CheckedExpr {
    /// The expression in its canonical print.
    pub fn print(&self) -> String {
        self.origin.print()
    }

    /// Calls `f` on each direct sub-expression, in written order, including
    /// binder domains and the expressions inside keyword forms.
    pub fn for_each_child<'a>(&'a self, f: &mut dyn FnMut(&'a CheckedExpr)) {
        match &self.kind {
            CheckedKind::Number { .. }
            | CheckedKind::Text(_)
            | CheckedKind::Bool(_)
            | CheckedKind::Quantity { .. }
            | CheckedKind::Local(_)
            | CheckedKind::NamedValue { .. }
            | CheckedKind::Invalid => {}
            CheckedKind::Call(call) => call.args.iter().for_each(|a| f(&a.expr)),
            CheckedKind::Field { base, .. } => f(base),
            CheckedKind::Unary { arg, .. } => f(arg),
            CheckedKind::Binary { lhs, rhs, .. } => {
                f(lhs);
                f(rhs);
            }
            CheckedKind::Flat { first, links } => {
                f(first);
                links.iter().for_each(|l| f(&l.rhs));
            }
            CheckedKind::Chain { first, links } => {
                f(first);
                links.iter().for_each(|l| f(&l.rhs));
            }
            CheckedKind::Contains {
                collection, item, ..
            } => {
                f(collection);
                f(item);
            }
            CheckedKind::List(items) => items.iter().for_each(f),
            CheckedKind::Record(fields) => fields.iter().for_each(|(_, e)| f(e)),
            CheckedKind::Map(entries) => entries.iter().for_each(|(k, v)| {
                f(k);
                f(v);
            }),
            CheckedKind::Range { lo, hi, .. } => {
                f(lo);
                f(hi);
            }
            CheckedKind::If {
                cond,
                then,
                otherwise,
            } => {
                f(cond);
                f(then);
                f(otherwise);
            }
            CheckedKind::Build {
                item,
                binders,
                filter,
            } => {
                f(item);
                binders.iter().for_each(|b| b.domain.for_each_expr(f));
                if let Some(e) = filter {
                    f(e);
                }
            }
            CheckedKind::Quantified {
                binders,
                body,
                best,
                ..
            } => {
                binders.iter().for_each(|b| b.domain.for_each_expr(f));
                if let Some(body) = body {
                    f(body);
                }
                if let Some((_, e)) = best {
                    f(e);
                }
            }
            CheckedKind::Repeat(r) => {
                f(&r.start);
                match &r.control {
                    RepeatControl::For { domain, .. } => domain.for_each_expr(f),
                    RepeatControl::Until(c) => f(c),
                }
                f(&r.step);
            }
            CheckedKind::Search(s) => {
                f(&s.start);
                f(&s.goal);
                if let Some(e) = &s.lowest {
                    f(e);
                }
                f(&s.moves);
            }
            CheckedKind::Estimate(e) => {
                f(&e.value);
                if let Some(eq) = &e.equation {
                    f(&eq.rhs);
                    f(&eq.range);
                }
            }
            CheckedKind::Convert { value, .. } => f(value),
            CheckedKind::Algebra(a) => match &**a {
                Algebra::Symbol(_) => {}
                Algebra::With { formula, value, .. } => {
                    f(formula);
                    f(value);
                }
                Algebra::Solve { relations, .. } => relations.iter().for_each(f),
                Algebra::Transform { formula, .. } | Algebra::Differentiate { formula, .. } => {
                    f(formula)
                }
            },
        }
    }

    /// Adds to `out` every slot the expression reads, at any depth. The
    /// slots its own binders bind are read too where they are used, so a
    /// caller that wants the free names removes those.
    pub fn slots_read(&self, out: &mut BTreeSet<Slot>) {
        if let CheckedKind::Local(s) = &self.kind {
            out.insert(*s);
        }
        self.for_each_child(&mut |c| c.slots_read(out));
    }

    /// Whether the expression reads `slot`, at any depth.
    pub fn reads(&self, slot: Slot) -> bool {
        let mut found = false;
        self.visit(&mut |e| {
            if matches!(e.kind, CheckedKind::Local(s) if s == slot) {
                found = true;
            }
        });
        found
    }

    /// Calls `f` on this expression and every expression inside it, parents
    /// before children, in written order.
    pub fn visit<'a>(&'a self, f: &mut dyn FnMut(&'a CheckedExpr)) {
        f(self);
        self.for_each_child(&mut |c| c.visit(f));
    }

    /// The literal value of a `NUMBER`, a `TEXT`, or `-` followed by a
    /// `NUMBER` (implementation guide section 5.3), if the expression is one.
    pub fn literal(&self) -> Option<Value> {
        match &self.kind {
            CheckedKind::Number { value, .. } => Some(Value::Number(value.clone())),
            CheckedKind::Text(t) => Some(Value::Text(t.clone())),
            CheckedKind::Unary {
                op: UnaryOp::Neg,
                arg,
                ..
            } => match &arg.kind {
                CheckedKind::Number { value, .. } => Some(Value::Number(value.neg())),
                _ => None,
            },
            _ => None,
        }
    }
}

/// The forms of a checked expression.
#[derive(Clone, Debug)]
pub enum CheckedKind {
    /// A number literal, converted, with its text as written (`0.5`, `15%`,
    /// `1_000`).
    Number {
        /// The exact value.
        value: Rat,
        /// The digits as written.
        written: Rc<str>,
    },
    /// A text literal, decoded.
    Text(Rc<str>),
    /// `true` or `false`.
    Bool(bool),
    /// A number literal followed by a unit: `3 km`, `90 km/h`. The value is
    /// built already; it is a plain number when the unit has no dimension.
    Quantity {
        /// The value of the literal.
        value: Value,
        /// The number as written.
        number: Rc<str>,
        /// The unit, resolved.
        unit: CompoundUnit,
    },
    /// A value name: a slot of the current frame.
    Local(Slot),
    /// A named value: `cat`, `monday`.
    NamedValue {
        /// Its type.
        ty: TypeId,
        /// Its position in declaration order.
        pos: u32,
    },
    /// A call of a library function, a definition or a tool.
    Call(Box<Call>),
    /// `base.field`.
    Field {
        /// The record.
        base: Box<CheckedExpr>,
        /// The field's name as written.
        field: Ident,
        /// The position of the field in the record type; `None` when the
        /// record's type is known only when the program runs (it is
        /// [`Type::Any`], as for `first([]).a`), and the field is then found
        /// by its name.
        index: Option<usize>,
    },
    /// `-x` or `not x`.
    Unary {
        /// The operator.
        op: UnaryOp,
        /// Where the operator is.
        op_span: Span,
        /// The operand.
        arg: Box<CheckedExpr>,
    },
    /// An arithmetic or logic operator.
    Binary {
        /// The operator.
        op: BinaryOp,
        /// Where the operator is.
        op_span: Span,
        /// The left operand.
        lhs: Box<CheckedExpr>,
        /// The right operand.
        rhs: Box<CheckedExpr>,
    },
    /// A flat chain of one left-grouped level (`ast::ExprKind::Flat`),
    /// which means the left-grouped tree of [`CheckedKind::Binary`] nodes
    /// `((first op b) op c) …`. Every walker treats it as that tree, with a
    /// loop; `prove` and narrowing, which read only the shapes they know,
    /// leave it to the plain path.
    Flat {
        /// The first operand.
        first: Box<CheckedExpr>,
        /// Each later operand with its operator; at least one.
        links: Vec<FlatStep>,
    },
    /// A comparison or a chain of them, as written: `a = b`, `1 < x < 10`.
    Chain {
        /// The first operand.
        first: Box<CheckedExpr>,
        /// Each later operand with the operator before it.
        links: Vec<Link>,
    },
    /// `collection contains item`.
    Contains {
        /// Where `contains` is.
        op_span: Span,
        /// The list, set, range, map or text.
        collection: Box<CheckedExpr>,
        /// The value looked for.
        item: Box<CheckedExpr>,
    },
    /// `[a, b, c]`.
    List(Vec<CheckedExpr>),
    /// `(a: 1, b: 2)`, fields in written order.
    Record(Vec<(Ident, CheckedExpr)>),
    /// `{k: v, …}`, entries in written order.
    Map(Vec<(CheckedExpr, CheckedExpr)>),
    /// `lo..hi`. Each end that may not be whole carries a check
    /// (`not_a_whole_number`, filled with [`RANGE_WHAT`]).
    Range {
        /// Where `..` is.
        op_span: Span,
        /// The first value.
        lo: Box<CheckedExpr>,
        /// The last value.
        hi: Box<CheckedExpr>,
        /// Whether `lo` must be checked to be whole.
        lo_check: Accept,
        /// Whether `hi` must be checked to be whole.
        hi_check: Accept,
    },
    /// `if cond then a else b`.
    If {
        /// The condition.
        cond: Box<CheckedExpr>,
        /// The value when it holds.
        then: Box<CheckedExpr>,
        /// The value when it does not.
        otherwise: Box<CheckedExpr>,
    },
    /// `[item for binders where filter]`.
    Build {
        /// The expression that gives each item.
        item: Box<CheckedExpr>,
        /// The binder groups, in written order.
        binders: Vec<Binder>,
        /// The condition after `where`.
        filter: Option<Box<CheckedExpr>>,
    },
    /// `find`, `count`, `all` or `some`.
    Quantified {
        /// Which of the four.
        kind: Quantifier,
        /// The binder groups, in written order.
        binders: Vec<Binder>,
        /// The condition; `None` for a `find` or `count` written with no
        /// `where`, which takes every case.
        body: Option<Box<CheckedExpr>>,
        /// `find` only: `lowest` or `highest` and its expression, which has
        /// an order.
        best: Option<(Best, Box<CheckedExpr>)>,
    },
    /// `repeat …`.
    Repeat(Box<Repeat>),
    /// `search …`.
    Search(Box<Search>),
    /// `estimate …`, only ever the whole expression of an `answer`.
    Estimate(Box<Estimate>),
    /// `value in unit`.
    Convert {
        /// Where `in` is.
        op_span: Span,
        /// The quantity.
        value: Box<CheckedExpr>,
        /// The unit to show it in, resolved.
        unit: CompoundUnit,
    },
    /// A form of algebra: a symbol, `with`, `solve` or
    /// `differentiate`.
    Algebra(Box<Algebra>),
    /// Stands for an expression that did not check. Never part of a
    /// [`CheckedProgram`] that the checker returns.
    Invalid,
}

/// The forms of algebra (language-design.md, "Formulas").
#[derive(Clone, Debug)]
pub enum Algebra {
    /// A symbol used as a value: a formula of type `Formula`. A symbol is
    /// declared with `symbol`, or is the unknown after `for` in `solve`,
    /// `differentiate` or `estimate`, from the start of that statement to the
    /// end of the program (grammar.md section 3).
    Symbol(Symbol),
    /// A verified univariate polynomial or rational transformation.
    Transform {
        /// Input to the transformation.
        formula: CheckedExpr,
        /// True for partial fractions, false for factoring.
        partial: bool,
    },
    /// `formula with NAME = value`: every `NAME` in the formula replaced by
    /// the value. The result has the type `Formula`.
    With {
        /// The formula (a `Formula` or a `Number`).
        formula: CheckedExpr,
        /// The symbol replaced.
        symbol: Symbol,
        /// Where the symbol's name is written.
        symbol_span: Span,
        /// What replaces it (a `Formula` or a `Number`).
        value: CheckedExpr,
    },
    /// `solve rel for x` or `solve [rel, …] for [x, …]`. The result has the
    /// type `Solutions`.
    Solve {
        /// The relations as written: each a [`CheckedKind::Chain`] of one link
        /// whose operator is `=`, `<`, `<=`, `>` or `>=`, both sides a
        /// `Formula` or a `Number`.
        relations: Vec<CheckedExpr>,
        /// The unknowns, in the order given.
        unknowns: Vec<Symbol>,
        /// True when written as a system, `solve [ … ] for [ … ]`.
        system: bool,
    },
    /// `differentiate formula for x`. The result has the type `Formula`.
    Differentiate {
        /// The formula (a `Formula` or a `Number`).
        formula: CheckedExpr,
        /// The unknown.
        unknown: Symbol,
    },
}

/// One link of a flat chain: it stands for the node `prefix op rhs` of the
/// left-grouped tree, whose span runs from the start of the chain's first
/// operand to the end of `rhs`.
#[derive(Clone, Debug)]
pub struct FlatStep {
    /// The operator.
    pub op: BinaryOp,
    /// Where the operator is.
    pub op_span: Span,
    /// The operand after the operator.
    pub rhs: CheckedExpr,
    /// The type of the node the link stands for.
    pub ty: Type,
}

impl CheckedExpr {
    /// The node of the left-grouped tree that link `k` of the flat chain
    /// `first`, `links` stands for, `prefix op rhs`, made for the code that
    /// works on one operator node: an operand that is a leaf (a literal, a
    /// minus sign before a number, or a name) is itself, any other a stand-in ([`CheckedKind::Invalid`]) with
    /// its type, span and print, never evaluated. `None` past the end.
    pub fn flat_node(first: &CheckedExpr, links: &[FlatStep], k: usize) -> Option<CheckedExpr> {
        let link = links.get(k)?;
        let prefix = match k.checked_sub(1) {
            None => first.leaf_or_stand_in(),
            Some(j) => {
                let before = links.get(j)?;
                first.prefix_stand_in(before.rhs.span, before.ty.clone())
            }
        };
        let rhs = link.rhs.leaf_or_stand_in();
        let mut node = first.prefix_stand_in(link.rhs.span, link.ty.clone());
        node.kind = CheckedKind::Binary {
            op: link.op,
            op_span: link.op_span,
            lhs: Box::new(prefix),
            rhs: Box::new(rhs),
        };
        Some(node)
    }

    /// `self` when it is a leaf, otherwise its stand-in.
    fn leaf_or_stand_in(&self) -> CheckedExpr {
        match &self.kind {
            CheckedKind::Number { .. }
            | CheckedKind::Text(_)
            | CheckedKind::Bool(_)
            | CheckedKind::Quantity { .. }
            | CheckedKind::Local(_)
            | CheckedKind::NamedValue { .. } => self.clone(),
            CheckedKind::Unary { arg, .. } if matches!(arg.kind, CheckedKind::Number { .. }) => {
                self.clone()
            }
            _ => self.stand_in(self.span, self.ty.clone()),
        }
    }

    /// A stand-in from the start of `self` to the end of `end`.
    pub(crate) fn prefix_stand_in(&self, end: Span, ty: Type) -> CheckedExpr {
        self.stand_in(self.span.to(end), ty)
    }

    /// A stand-in for an expression at `span` of type `ty`: it prints as the
    /// expression written there and is never evaluated.
    fn stand_in(&self, span: Span, ty: Type) -> CheckedExpr {
        CheckedExpr {
            kind: CheckedKind::Invalid,
            ty,
            span,
            origin: Origin::new(self.origin.tree.clone(), span),
        }
    }
}

/// One link of a comparison chain.
#[derive(Clone, Debug)]
pub struct Link {
    /// The comparison.
    pub op: CompareOp,
    /// Where the operator is.
    pub op_span: Span,
    /// The operand after the operator.
    pub rhs: CheckedExpr,
}

/// A call.
#[derive(Clone, Debug)]
pub struct Call {
    /// What is called.
    pub callee: Callee,
    /// The function's name as written; errors about the call point here.
    pub name: Ident,
    /// The arguments, in order.
    pub args: Vec<Arg>,
}

/// What a call calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Callee {
    /// A library function: its row in [`FUNCTIONS`] and the overload, the
    /// position of that row among the rows of its name.
    Library {
        /// The row in [`FUNCTIONS`].
        row: usize,
        /// The position of the row among the rows of its name, from 0.
        overload: usize,
    },
    /// A `define` of the program.
    Define(DefineId),
    /// A tool the host declared.
    Tool(ToolId),
}

impl Callee {
    /// The library row, for a library function.
    pub fn function(&self) -> Option<&'static Function> {
        match self {
            Callee::Library { row, .. } => FUNCTIONS.get(*row),
            Callee::Define(_) | Callee::Tool(_) => None,
        }
    }
}

/// One argument of a call.
#[derive(Clone, Debug)]
pub struct Arg {
    /// The argument.
    pub expr: CheckedExpr,
    /// The check the value needs when the call is made.
    pub check: RunCheck,
}

/// A check on a value that is passed or returned (implementation guide
/// section 6.2): with [`Accept::CheckWhole`] every number of the value at a
/// place where `expected` has `Int` must be whole, and with
/// [`Accept::CheckNat`] also not negative where it has `Nat`; the function
/// [`crate::types::conform`] does the walk. [`Accept::Yes`] needs nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunCheck {
    /// What must be checked; never [`Accept::No`] in a checked program.
    pub accept: Accept,
    /// The type the value is checked against.
    pub expected: Type,
}

impl RunCheck {
    /// No check.
    pub fn none(expected: Type) -> RunCheck {
        RunCheck {
            accept: Accept::Yes,
            expected,
        }
    }

    /// Whether the value must be checked at run time.
    pub fn is_needed(&self) -> bool {
        matches!(
            self.accept,
            Accept::CheckWhole | Accept::CheckNat | Accept::CheckNumber
        )
    }
}

/// The fill-in of `not_a_whole_number` for the end of a range that is not
/// whole: `a range needs a whole number, found 1.5`. The documents fix no
/// wording; this is the checker's choice, and the evaluator uses the same.
pub const RANGE_WHAT: &str = "a range";

/// One binder group: `ana, ben, cy in Pet`, as written.
#[derive(Clone, Debug)]
pub struct Binder {
    /// The names, which share the domain, each with its slot.
    pub names: Vec<Bound>,
    /// The domain.
    pub domain: Domain,
    /// The type of each value the names take.
    pub item: Type,
}

/// A name bound by a binder, `repeat`, `search` or `estimate`, with its slot.
#[derive(Clone, Debug)]
pub struct Bound {
    /// The name as written.
    pub name: Ident,
    /// Its slot in the current frame.
    pub slot: Slot,
}

/// The domain of a binder.
#[derive(Clone, Debug)]
pub enum Domain {
    /// A range, list, set or text, given by an expression. It depends on an
    /// earlier binder when it reads that binder's slot.
    Expr(CheckedExpr),
    /// A type name: a type with finitely many values (a named type, `Bool`),
    /// or in a `prove` claim also `Nat`, `Int`, `Number` or any other type.
    Type {
        /// The name as written.
        name: Ident,
        /// The type.
        ty: Type,
    },
}

impl Domain {
    fn for_each_expr<'a>(&'a self, f: &mut dyn FnMut(&'a CheckedExpr)) {
        if let Domain::Expr(e) = self {
            f(e);
        }
    }

    /// The expression of an expression domain.
    pub fn expr(&self) -> Option<&CheckedExpr> {
        match self {
            Domain::Expr(e) => Some(e),
            Domain::Type { .. } => None,
        }
    }
}

/// `repeat NAME from start (for NAME in domain | until cond): step`.
#[derive(Clone, Debug)]
pub struct Repeat {
    /// The value carried from round to round.
    pub state: Bound,
    /// The start value.
    pub start: CheckedExpr,
    /// What ends the rounds.
    pub control: RepeatControl,
    /// The next value; its type is accepted as the state's type.
    pub step: CheckedExpr,
}

/// What ends a `repeat`.
#[derive(Clone, Debug)]
pub enum RepeatControl {
    /// `for NAME in domain`.
    For {
        /// The name bound in each round.
        name: Bound,
        /// Its domain.
        domain: Domain,
        /// The type of each value it takes.
        item: Type,
    },
    /// `until cond`.
    Until(CheckedExpr),
}

/// `search NAME from start until goal (lowest value)?: moves`.
#[derive(Clone, Debug)]
pub struct Search {
    /// The state.
    pub state: Bound,
    /// The start state.
    pub start: CheckedExpr,
    /// The goal condition.
    pub goal: CheckedExpr,
    /// The expression after `lowest`, which has an order.
    pub lowest: Option<CheckedExpr>,
    /// The list of next states.
    pub moves: CheckedExpr,
}

/// `estimate value (= rhs for NAME in range)? (to N digits)?`.
#[derive(Clone, Debug)]
pub struct Estimate {
    /// The expression, or the left side of the equation.
    pub value: CheckedExpr,
    /// The rest of an equation.
    pub equation: Option<EstimateEquation>,
    /// The digits asked for: 6 unless written, from 1 to 1000.
    pub digits: u32,
}

/// `= rhs for NAME in range` of an `estimate`.
#[derive(Clone, Debug)]
pub struct EstimateEquation {
    /// The right side.
    pub rhs: CheckedExpr,
    /// The unknown: a number inside the estimate, with a slot.
    pub unknown: Bound,
    /// The range: a [`CheckedKind::Range`] whose ends may be any exact
    /// numbers (it is an interval, not a range value, so its ends carry no
    /// check).
    pub range: CheckedExpr,
}

/// A statement.
#[derive(Clone, Debug)]
pub struct CheckedStmt {
    /// What it is.
    pub kind: CheckedStmtKind,
    /// Where it starts: at its keyword.
    pub span: Span,
}

/// The statements, as the evaluator runs them.
#[derive(Clone, Debug)]
pub enum CheckedStmtKind {
    /// `let NAME = value`.
    Let {
        /// The name.
        name: Ident,
        /// Its slot in the program frame.
        slot: Slot,
        /// The value.
        value: CheckedExpr,
    },
    /// A `define`; the definition is [`CheckedProgram::defines`] at the id.
    Define(DefineId),
    /// A `type` statement; its named values are in [`CheckedProgram::types`].
    Type(TypeId),
    /// A `unit` statement; its units are in [`CheckedProgram::units`].
    Unit,
    /// A `symbol` statement: the names it makes symbols.
    Symbol(Vec<Symbol>),
    /// A `tool` statement, which matched the host's tool at the id.
    Tool(ToolId),
    /// `check cond`.
    Check {
        /// The check's number, from 1.
        n: u32,
        /// The condition.
        cond: CheckedExpr,
    },
    /// `answer value`.
    Answer(CheckedExpr),
    /// `prove claim`.
    Prove {
        /// The prove statement's number, from 1.
        n: u32,
        /// The claim: always a [`CheckedKind::Quantified`] whose kind is
        /// [`Quantifier::All`].
        claim: CheckedExpr,
    },
}

/// A parameter of a definition.
#[derive(Clone, Debug)]
pub struct Param {
    /// The name.
    pub name: Ident,
    /// Its type.
    pub ty: Type,
    /// Its slot in the definition's frame: the parameter's position.
    pub slot: Slot,
}

/// A `define`.
#[derive(Clone, Debug)]
pub struct CheckedDefine {
    /// The name.
    pub name: Ident,
    /// Where the statement starts.
    pub span: Span,
    /// The parameters, in order.
    pub params: Vec<Param>,
    /// The result type.
    pub result: Type,
    /// The body.
    pub body: DefineBody,
    /// The size of a frame for one call: the parameters, then the names
    /// bound in the body.
    pub frame_size: u32,
    /// True when the body calls a tool, or calls a definition so marked
    /// (implementation guide section 6.1). Such a definition is never
    /// remembered.
    pub reaches_tool: bool,
}

/// The body of a `define`.
#[derive(Clone, Debug)]
pub enum DefineBody {
    /// `= expr`.
    Expr(Returned),
    /// `when` clauses and an optional `otherwise`.
    Clauses {
        /// The `when` clauses, in order.
        whens: Vec<When>,
        /// The `otherwise` clause.
        otherwise: Option<Returned>,
    },
}

/// A value a definition returns, with the check it needs against the result
/// type.
#[derive(Clone, Debug)]
pub struct Returned {
    /// The expression.
    pub expr: CheckedExpr,
    /// The check against the result type.
    pub check: RunCheck,
}

/// `when NAME is pattern: value`.
#[derive(Clone, Debug)]
pub struct When {
    /// The parameter's position, which is also its slot.
    pub param: usize,
    /// The pattern: a number, text, truth value or named value. The clause
    /// applies when the argument equals it (`=`).
    pub pattern: Value,
    /// Where the pattern is written.
    pub pattern_span: Span,
    /// The value of the clause.
    pub value: Returned,
}

/// A program after checking.
#[derive(Clone, Debug)]
pub struct CheckedProgram {
    /// The statements, in order.
    pub statements: Vec<CheckedStmt>,
    /// The definitions, in program order; [`DefineId`] indexes this.
    pub defines: Vec<CheckedDefine>,
    /// The host's tools, in the host's order; [`ToolId`] indexes this.
    pub tools: Vec<ToolDecl>,
    /// The named types: the built-in ones, then the program's `type`
    /// statements.
    pub types: Types,
    /// The units: built in, the host's, then the program's `unit` statements.
    pub units: UnitRegistry,
    /// The size of the program frame.
    pub frame_size: u32,
    /// The syntax tree the program was checked from.
    pub tree: Rc<ast::Program>,
}

impl CheckedProgram {
    /// The definition with this id.
    pub fn define(&self, id: DefineId) -> Option<&CheckedDefine> {
        self.defines.get(id.0 as usize)
    }

    /// The tool with this id.
    pub fn tool(&self, id: ToolId) -> Option<&ToolDecl> {
        self.tools.get(id.0 as usize)
    }

    /// The `answer` expression, if the program has one.
    pub fn answer(&self) -> Option<&CheckedExpr> {
        self.statements.iter().find_map(|s| match &s.kind {
            CheckedStmtKind::Answer(e) => Some(e),
            _ => None,
        })
    }
}

/// The expression of `program` with exactly this span: the outermost one,
/// in written order.
fn find_expr(program: &ast::Program, span: Span) -> Option<&ast::Expr> {
    let mut found = None;
    for s in &program.statements {
        if !(s.stmt.span.start <= span.start && span.end <= s.stmt.span.end) {
            continue;
        }
        each_stmt_expr(&s.stmt.kind, &mut |e| {
            if found.is_none() {
                found = find_in(e, span);
            }
        });
        if found.is_some() {
            break;
        }
    }
    found
}

/// The print of the node of a left-grouped tree that a flat chain of
/// `program` stands for with exactly this span (`CheckedExpr::flat_node`),
/// a part of the chain from its first operand: `a + b` of `a + b + c + …`.
fn flat_prefix(program: &ast::Program, span: Span) -> Option<String> {
    let mut found = None;
    for s in &program.statements {
        if !(s.stmt.span.start <= span.start && span.end <= s.stmt.span.end) {
            continue;
        }
        each_stmt_expr(&s.stmt.kind, &mut |e| {
            if found.is_none() {
                found = flat_prefix_in(e, span);
            }
        });
        if found.is_some() {
            break;
        }
    }
    found
}

/// [`flat_prefix`] inside `e`. The search follows only nodes whose span
/// holds the span, so its depth is that of the tree.
fn flat_prefix_in(e: &ast::Expr, span: Span) -> Option<String> {
    if !(e.span.start <= span.start && span.end <= e.span.end) {
        return None;
    }
    if let ast::ExprKind::Flat { first, rest } = &e.kind
        && first.span.start == span.start
        && let Some(k) = rest.iter().position(|l| l.rhs.span.end == span.end)
    {
        return rest
            .get(..=k)
            .map(|part| crate::syntax::print_flat_prefix(first, part));
    }
    let mut found = None;
    each_child(e, &mut |c| {
        if found.is_none() {
            found = flat_prefix_in(c, span);
        }
    });
    found
}

fn each_stmt_expr<'a>(stmt: &'a ast::Stmt, f: &mut dyn FnMut(&'a ast::Expr)) {
    match stmt {
        ast::Stmt::Let { value, .. } => f(value),
        ast::Stmt::Define(d) => match &d.body {
            ast::DefineBody::Expr(e) => f(e),
            ast::DefineBody::Clauses { whens, otherwise } => {
                whens.iter().for_each(|w| f(&w.value));
                if let Some(e) = otherwise {
                    f(e);
                }
            }
        },
        ast::Stmt::Check(e) | ast::Stmt::Answer(e) | ast::Stmt::Prove(e) => f(e),
        ast::Stmt::Type(_) | ast::Stmt::Symbol(_) | ast::Stmt::Unit(_) | ast::Stmt::Tool(_) => {}
    }
}

/// The outermost expression in `e` with this span. The search follows only
/// nodes whose span holds it, so its depth is that of the tree.
fn find_in(e: &ast::Expr, span: Span) -> Option<&ast::Expr> {
    if e.span == span {
        return Some(e);
    }
    if !(e.span.start <= span.start && span.end <= e.span.end) {
        return None;
    }
    let mut found = None;
    each_child(e, &mut |c| {
        if found.is_none() {
            found = find_in(c, span);
        }
    });
    found
}

/// Calls `f` on each direct sub-expression of a syntax node.
pub(super) fn each_child<'a>(e: &'a ast::Expr, f: &mut dyn FnMut(&'a ast::Expr)) {
    use ast::ExprKind as K;
    let domain = |d: &'a ast::Domain, f: &mut dyn FnMut(&'a ast::Expr)| {
        if let ast::Domain::Expr(x) = d {
            f(x);
        }
    };
    match &e.kind {
        K::Number(_) | K::Text(_) | K::Bool(_) | K::Name(_) | K::Quantity { .. } => {}
        K::Call { args, .. } => args.iter().for_each(|a| f(&a.item)),
        K::Field { base, .. } => f(base),
        K::Unary { arg, .. } => f(arg),
        K::Binary { lhs, rhs, .. } => {
            f(lhs);
            f(rhs);
        }
        K::Flat { first, rest } => {
            f(first);
            rest.iter().for_each(|l| f(&l.rhs));
        }
        K::Chain { first, rest } => {
            f(first);
            rest.iter().for_each(|l| f(&l.rhs));
        }
        K::Contains {
            collection, item, ..
        } => {
            f(collection);
            f(item);
        }
        K::List(items) => items.iter().for_each(|i| f(&i.item)),
        K::Record(fields) => fields.iter().for_each(|i| f(&i.item.1)),
        K::Map(entries) => entries.iter().for_each(|i| {
            f(&i.item.0);
            f(&i.item.1);
        }),
        K::Range { lo, hi } => {
            f(lo);
            f(hi);
        }
        K::If {
            cond,
            then,
            otherwise,
        } => {
            f(cond);
            f(then);
            f(otherwise);
        }
        K::Build {
            item,
            binders,
            filter,
        } => {
            f(item);
            binders.iter().for_each(|b| domain(&b.domain, f));
            if let Some(x) = filter {
                f(x);
            }
        }
        K::Quantified {
            binders,
            body,
            best,
            ..
        } => {
            binders.iter().for_each(|b| domain(&b.domain, f));
            if let Some(x) = body {
                f(x);
            }
            if let Some((_, x)) = best {
                f(x);
            }
        }
        K::Repeat(r) => {
            f(&r.start);
            match &r.control {
                ast::RepeatControl::For { domain: d, .. } => domain(d, f),
                ast::RepeatControl::Until(c) => f(c),
            }
            f(&r.step);
        }
        K::Search(s) => {
            f(&s.start);
            f(&s.goal);
            if let Some(x) = &s.lowest {
                f(x);
            }
            f(&s.moves);
        }
        K::Solve { equations, .. } => equations.iter().for_each(f),
        K::Differentiate { formula, .. } => f(formula),
        K::With { formula, value, .. } => {
            f(formula);
            f(value);
        }
        K::Estimate(est) => {
            f(&est.value);
            if let Some(eq) = &est.equation {
                f(&eq.rhs);
                f(&eq.range);
            }
        }
        K::Convert { value, .. } => f(value),
    }
}

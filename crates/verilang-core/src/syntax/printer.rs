//! The canonical layout of grammar.md section 7: the inverse of the parser.
//!
//! [`print`] prints a whole program, comments and blank lines included, and
//! breaks long statements by the steps of section 7.4. [`print_expr`],
//! [`print_type`] and [`print_unit`] print one piece on one line, as error
//! messages quote it; [`print_tool_signature`] and [`print_unit_decl`] print
//! what a host passes to `declare_tool` and `declare_unit`.
//!
//! The tree has no brackets. The printer puts back exactly those the grammar
//! needs. Every position states the least level of section 4.1 that may stand
//! there bare, read from the level and grouping of the operator table in
//! `keyword.rs`; an expression of a looser level is bracketed. On top of that
//! come the two "always" rules of section 7.3 (a keyword form used as an
//! operand, and a `with` or `in` expression used as an operand) and the few
//! places where tokens would run together (`--`, a unit continued by `*`, a
//! field after a number).

use std::ptr;

use super::ast::{
    Best, BinaryOp, Binder, ChainLink, Comment, CompareOp, Define, DefineBody, Domain, Estimate,
    Expr, ExprKind, FlatLink, Ident, Item, Param, Pattern, Program, Quantifier, Repeat,
    RepeatControl, Search, Statement, Stmt, ToolSignature, Trivia, TypeExpr, TypeKind, UnaryOp,
    UnitDecl, UnitExpr, UnitOp, UnitTerm,
};
use super::keyword::{Grouping, OPERATORS, Operator};
use crate::unicode::grapheme_count;

/// A statement longer than this many characters is broken (section 7.4).
const MAX_WIDTH: usize = 100;
/// One step of indentation.
const STEP: usize = 2;
/// Nesting beyond this is printed as [`TOO_DEEP`]. The parser stops at 200
/// levels (grammar.md section 4.1), so a tree it built never gets here; the
/// bound keeps a hand-built tree from exhausting the stack.
const MAX_DEPTH: usize = 256;
/// Lines broken inside lines broken this many times are left as they are.
const MAX_LAYOUT_DEPTH: usize = 64;
/// What stands for a subtree nested deeper than [`MAX_DEPTH`].
const TOO_DEEP: &str = "(...)";

// ---------------------------------------------------------------------------
// Public entry points
// ---------------------------------------------------------------------------

/// Prints a whole program in the canonical layout of grammar.md section 7.
///
/// The text ends with one line feed when the program has at least one
/// statement or comment, and is empty otherwise.
pub fn print(program: &Program) -> String {
    let mut out = String::new();
    for (i, st) in program.statements.iter().enumerate() {
        statement(st, i == 0, &mut out);
    }
    if !program.end_comments.is_empty() {
        if program.end_blank_before && !program.statements.is_empty() {
            out.push('\n');
        }
        for c in &program.end_comments {
            comment_line(&mut out, 0, c);
        }
    }
    out
}

/// Prints an expression in its canonical print, on one line, as an error
/// message quotes it. Comments inside it are left out.
pub fn print_expr(expr: &Expr) -> String {
    let mut flat = Flat::new();
    flat.expr(expr, Ctx::FULL);
    flat.out
}

/// Prints the part of a flat chain (`ExprKind::Flat`) from its first operand
/// to the end of the last of `rest`, as [`print_expr`] prints the node of the
/// left-grouped tree that the part stands for: `a + b` of `a + b + c`.
pub fn print_flat_prefix(first: &Expr, rest: &[FlatLink]) -> String {
    let mut flat = Flat::new();
    flat.flat_chain(first, rest);
    flat.out
}

/// Prints a type as written (grammar.md section 4.5): `List of Text`,
/// `Map of Text to Number`, `Quantity in km/h`.
pub fn print_type(ty: &TypeExpr) -> String {
    let mut out = String::new();
    type_into(&mut out, ty, 0);
    out
}

/// Prints a unit expression with no spaces inside it: `km/h`, `kg*m/s^2`.
pub fn print_unit(unit: &UnitExpr) -> String {
    let mut out = String::new();
    unit_term_into(&mut out, &unit.kind.first);
    for (op, term) in &unit.kind.rest {
        out.push_str(match op {
            UnitOp::Mul => "*",
            UnitOp::Div => "/",
        });
        unit_term_into(&mut out, term);
    }
    out
}

/// Prints a tool signature without the word `tool`, as a host passes it to
/// `Session::declare_tool`: `price(item: Text) gives Number`.
pub fn print_tool_signature(sig: &ToolSignature) -> String {
    let mut out = String::new();
    out.push_str(sig.name.as_str());
    out.push('(');
    params_into(&mut out, &sig.params);
    out.push_str(") gives ");
    type_into(&mut out, &sig.result, 0);
    out
}

/// Prints the body of a `unit` statement, as a host passes it to
/// `Session::declare_unit`: `apple or apples`, `dozen = 12 apples`.
pub fn print_unit_decl(decl: &UnitDecl) -> String {
    let mut out = join(decl.spellings.iter().map(|s| s.as_str()), " or ");
    if let Some((number, unit)) = &decl.definition {
        out.push_str(" = ");
        out.push_str(&number.kind);
        out.push(' ');
        out.push_str(&print_unit(unit));
    }
    out
}

// ---------------------------------------------------------------------------
// Levels, read from the operator table
// ---------------------------------------------------------------------------

/// The row of the operator table for a spelling. The minus sign has two rows;
/// `prefix` picks the one for the minus sign before an operand.
fn op_row(spelling: &str, prefix: bool) -> Option<&'static Operator> {
    OPERATORS
        .iter()
        .find(|o| o.spelling == spelling && (o.grouping == Grouping::Prefix) == prefix)
}

/// The level of an operator: 1 is the loosest.
fn level(spelling: &str, prefix: bool) -> u8 {
    op_row(spelling, prefix).map_or(0, |o| o.level)
}

/// The level of a primary expression: one tighter than the tightest operator.
fn primary_level() -> u8 {
    OPERATORS
        .iter()
        .map(|o| o.level)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

/// The least level that may stand bare as the left and as the right operand
/// of an operator, from its level and grouping (grammar.md section 4.1):
///
/// - grouping to the left, `l_expr ::= next (op next)*`: the left operand may
///   be of the same level, the right one must be tighter;
/// - grouping to the right: the other way round;
/// - a chain or an operator that does not repeat: both operands tighter;
/// - a prefix or postfix operator: its one operand of the same level.
fn operand_levels(spelling: &str, prefix: bool) -> (u8, u8) {
    let Some(o) = op_row(spelling, prefix) else {
        // Not in the table: bracket everything, which always parses back.
        return (u8::MAX, u8::MAX);
    };
    let next = o.level.saturating_add(1);
    match o.grouping {
        Grouping::Left => (o.level, next),
        Grouping::Right => (next, o.level),
        Grouping::Chain | Grouping::Once => (next, next),
        Grouping::Prefix | Grouping::Postfix => (o.level, o.level),
    }
}

/// The minus sign before an operand.
const NEG: &str = "-";
/// `not`.
const NOT: &str = "not";
/// Field access.
const FIELD: &str = ".";
/// The range operator.
const RANGE: &str = "..";
/// `with`.
const WITH: &str = "with";
/// `in` before a unit.
const CONVERT: &str = "in";
/// `contains`.
const CONTAINS: &str = "contains";
/// `^`.
const POW: &str = "^";
/// An operator of the `additive` level: the value after `with NAME =`.
const ADDITIVE: &str = "+";

/// How a binary operator is written.
fn binary_spelling(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "+",
        BinaryOp::Sub => "-",
        BinaryOp::Mul => "*",
        BinaryOp::Div => "/",
        BinaryOp::IntDiv => "div",
        BinaryOp::Mod => "mod",
        BinaryOp::Pow => POW,
        BinaryOp::And => "and",
        BinaryOp::Or => "or",
        BinaryOp::Implies => "implies",
    }
}

/// How a comparison is written.
fn compare_spelling(op: CompareOp) -> &'static str {
    match op {
        CompareOp::Eq => "=",
        CompareOp::Ne => "!=",
        CompareOp::Lt => "<",
        CompareOp::Le => "<=",
        CompareOp::Gt => ">",
        CompareOp::Ge => ">=",
    }
}

/// The level of section 4.1 an expression has when printed bare.
fn expr_level(kind: &ExprKind) -> u8 {
    match kind {
        ExprKind::Binary { op, .. } => level(binary_spelling(op.kind), false),
        ExprKind::Flat { rest, .. } => level(flat_spelling(rest), false),
        ExprKind::Unary {
            op: UnaryOp::Neg, ..
        } => level(NEG, true),
        ExprKind::Unary {
            op: UnaryOp::Not, ..
        } => level(NOT, true),
        ExprKind::Chain { rest, .. } => level(chain_spelling(rest), false),
        ExprKind::Contains { .. } => level(CONTAINS, false),
        ExprKind::With { .. } => level(WITH, false),
        ExprKind::Convert { .. } => level(CONVERT, false),
        ExprKind::Range { .. } => level(RANGE, false),
        ExprKind::Field { .. } => level(FIELD, false),
        _ => primary_level(),
    }
}

/// The spelling that gives a chain its level: its first operator.
fn chain_spelling(rest: &[ChainLink]) -> &'static str {
    rest.first()
        .map_or("=", |link| compare_spelling(link.op.kind))
}

/// The spelling that gives a flat chain its level: its first operator. All
/// its operators have one level.
fn flat_spelling(rest: &[FlatLink]) -> &'static str {
    rest.first()
        .map_or(ADDITIVE, |link| binary_spelling(link.op.kind))
}

/// A form that begins with an expression keyword (grammar.md section 4.4).
fn is_keyword_form(kind: &ExprKind) -> bool {
    matches!(
        kind,
        ExprKind::If { .. }
            | ExprKind::Quantified { .. }
            | ExprKind::Repeat(_)
            | ExprKind::Search(_)
            | ExprKind::Solve { .. }
            | ExprKind::Differentiate { .. }
            | ExprKind::Estimate(_)
    )
}

/// An operator node: its operands are not inside brackets or a keyword form.
fn is_operator(kind: &ExprKind) -> bool {
    matches!(
        kind,
        ExprKind::Unary { .. }
            | ExprKind::Binary { .. }
            | ExprKind::Flat { .. }
            | ExprKind::Chain { .. }
            | ExprKind::Contains { .. }
            | ExprKind::With { .. }
            | ExprKind::Convert { .. }
            | ExprKind::Range { .. }
            | ExprKind::Field { .. }
    )
}

// ---------------------------------------------------------------------------
// Positions
// ---------------------------------------------------------------------------

/// What else, beside the level, a position rules out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Base {
    /// Nothing else.
    Any,
    /// A quantity: the base of `^`, where `3 km^2` would read as a unit.
    NoQuantity,
    /// A number or a quantity: the base of a field, where `2.a` would read as
    /// a decimal point and `3 m^2.a` likewise.
    NoNumber,
}

/// A position an expression is printed in.
#[derive(Clone, Copy, Debug)]
struct Ctx {
    /// The least level that may stand here bare. 0 is a whole `expr`.
    min: u8,
    /// An operand of an operator: keyword forms, and `with` and `in`
    /// expressions, are always bracketed here (section 7.3).
    operand: bool,
    /// The left operand of `with` or `in`, where another `with` or `in`
    /// groups to the left without brackets.
    word_left: bool,
    /// A whole `expr` directly followed by `lowest` or `highest`, which a
    /// `find` with no `lowest` or `highest` at its end would take.
    before_best: bool,
    /// An item of a list, record, map or call, where a `find` or `count`
    /// with no `where` at its end could take a `, x in …` that follows.
    item: bool,
    /// Anything else ruled out.
    base: Base,
}

impl Ctx {
    /// A whole `expr` with nothing after it that could continue it.
    const FULL: Ctx = Ctx {
        min: 0,
        operand: false,
        word_left: false,
        before_best: false,
        item: false,
        base: Base::Any,
    };

    /// An item of a list, record, map or call.
    const ITEM: Ctx = Ctx {
        item: true,
        ..Ctx::FULL
    };

    /// A whole `expr`, perhaps directly followed by `lowest` or `highest`.
    fn full(before_best: bool) -> Ctx {
        Ctx {
            before_best,
            ..Ctx::FULL
        }
    }

    /// A narrower position that is not an operand: a binder domain, the
    /// operand of `differentiate`. Keyword forms are bracketed here too.
    fn slot(min: u8) -> Ctx {
        Ctx { min, ..Ctx::FULL }
    }

    /// An operand of an operator.
    fn operand(min: u8) -> Ctx {
        Ctx {
            min,
            operand: true,
            ..Ctx::FULL
        }
    }
}

/// The base of `.field`: a `postfix`, and no number.
fn field_base_ctx() -> Ctx {
    Ctx {
        base: Base::NoNumber,
        ..Ctx::operand(operand_levels(FIELD, false).0)
    }
}

/// The base of `^`: a `postfix`, and no quantity.
fn pow_base_ctx() -> Ctx {
    Ctx {
        base: Base::NoQuantity,
        ..Ctx::operand(operand_levels(POW, false).0)
    }
}

/// A binder domain, and the range of an `estimate`: a `range_expr`.
fn range_slot_ctx() -> Ctx {
    Ctx::slot(level(RANGE, false))
}

/// The operand of `differentiate`, and of an `estimate` with no equation: a
/// `word_expr`.
fn word_slot_ctx() -> Ctx {
    Ctx::slot(level(WITH, false))
}

/// A side of a `solve` relation or an `estimate` equation: a `word_expr`
/// that is an operand of `=`.
fn relation_side_ctx() -> Ctx {
    Ctx::operand(operand_levels("=", false).0)
}

/// The left operand of `with` and `in`.
fn word_left_ctx() -> Ctx {
    Ctx {
        word_left: true,
        ..Ctx::operand(operand_levels(WITH, false).0)
    }
}

/// The value after `with NAME =`: an `additive`.
fn with_value_ctx() -> Ctx {
    Ctx::operand(level(ADDITIVE, false))
}

/// Whether an expression needs brackets in a position.
fn needs_brackets(kind: &ExprKind, ctx: Ctx) -> bool {
    if is_keyword_form(kind) {
        // Section 7.3: always around a keyword form used as an operand. In a
        // narrower position the form could take what follows, so it is
        // bracketed there too; in a whole `expr` it stands bare unless a
        // `find` at its end would take the `lowest` that follows.
        return ctx.operand
            || ctx.min > 0
            || (ctx.before_best && ends_with_open_find(kind))
            || (ctx.item && ends_with_whereless(kind));
    }
    match kind {
        ExprKind::With { .. } | ExprKind::Convert { .. } if ctx.operand && !ctx.word_left => {
            return true;
        }
        ExprKind::Quantity { .. } if ctx.base != Base::Any => return true,
        ExprKind::Number(_) if ctx.base == Base::NoNumber => return true,
        _ => {}
    }
    expr_level(kind) < ctx.min
}

/// Whether a keyword form, printed bare, ends with a `find` that has no
/// `lowest` or `highest`, and so would take one that followed it.
fn ends_with_open_find(mut kind: &ExprKind) -> bool {
    loop {
        kind = match kind {
            ExprKind::Quantified {
                kind: q,
                best,
                body,
                ..
            } => match best {
                Some((_, b)) => &b.kind,
                None if *q == Quantifier::Find => return true,
                None => match body {
                    Some(body) => &body.kind,
                    None => return false,
                },
            },
            ExprKind::If { otherwise, .. } => &otherwise.kind,
            ExprKind::Repeat(r) => &r.step.kind,
            ExprKind::Search(s) => &s.moves.kind,
            _ => return false,
        };
    }
}

/// Whether a keyword form, printed bare, ends with a `find` or `count` with
/// no `where`, `lowest` or `highest`, and so would take a binder group after
/// a comma that followed it.
fn ends_with_whereless(mut kind: &ExprKind) -> bool {
    loop {
        kind = match kind {
            ExprKind::Quantified { best, body, .. } => match (best, body) {
                (Some((_, b)), _) => &b.kind,
                (None, Some(body)) => &body.kind,
                (None, None) => return true,
            },
            ExprKind::If { otherwise, .. } => &otherwise.kind,
            ExprKind::Repeat(r) => &r.step.kind,
            ExprKind::Search(s) => &s.moves.kind,
            _ => return false,
        };
    }
}

/// Whether an expression, printed in a position, begins with a name that is
/// not a call. After a quantity and `*` or `/`, such a name could continue
/// the unit (grammar.md section 4.3), so the quantity is bracketed.
fn starts_with_name(mut e: &Expr, mut ctx: Ctx) -> bool {
    loop {
        if needs_brackets(&e.kind, ctx) {
            return false;
        }
        (e, ctx) = match &e.kind {
            ExprKind::Name(_) => return true,
            ExprKind::Field { base, .. } => (&**base, field_base_ctx()),
            ExprKind::Binary { op, lhs, .. } if op.kind == BinaryOp::Pow => {
                (&**lhs, pow_base_ctx())
            }
            ExprKind::Binary { op, lhs, .. } => (
                &**lhs,
                Ctx::operand(operand_levels(binary_spelling(op.kind), false).0),
            ),
            // The left spine of the tree it stands for ends at `first`.
            ExprKind::Flat { first, rest } => (
                &**first,
                Ctx::operand(operand_levels(flat_spelling(rest), false).0),
            ),
            ExprKind::Chain { first, rest } => (
                &**first,
                Ctx::operand(operand_levels(chain_spelling(rest), false).0),
            ),
            ExprKind::Contains { collection, .. } => (
                &**collection,
                Ctx::operand(operand_levels(CONTAINS, false).0),
            ),
            ExprKind::Range { lo, .. } => (&**lo, Ctx::operand(operand_levels(RANGE, false).0)),
            ExprKind::With { formula, .. } => (&**formula, word_left_ctx()),
            ExprKind::Convert { value, .. } => (&**value, word_left_ctx()),
            _ => return false,
        };
    }
}

// ---------------------------------------------------------------------------
// Printing on one line
// ---------------------------------------------------------------------------

/// A node the line breaker may break at, with where its text lies in the
/// flat print.
struct Mark<'a> {
    /// The byte offset where the node's own text starts (inside its brackets).
    start: usize,
    /// The byte offset where it ends.
    end: usize,
    /// The node.
    expr: &'a Expr,
    /// A list, record, map or call with at least one item; otherwise a
    /// keyword form.
    items: bool,
    /// How many brackets, lists, calls and keyword forms enclose it.
    depth: u32,
    /// Whether the node is directly followed by `lowest` or `highest`.
    tail_best: bool,
}

/// Prints on one line, and records where the breakable nodes are.
struct Flat<'a> {
    /// The text so far.
    out: String,
    /// Where the quantity starts whose unit is the last thing written.
    unit_start: Option<usize>,
    /// The breakable nodes, each recorded when its text is complete.
    marks: Vec<Mark<'a>>,
    /// How many containers enclose what is being printed.
    container: u32,
    /// How deep the expression being printed is nested.
    depth: usize,
}

impl<'a> Flat<'a> {
    fn new() -> Flat<'a> {
        Flat {
            out: String::new(),
            unit_start: None,
            marks: Vec::new(),
            container: 0,
            depth: 0,
        }
    }

    /// Writes text.
    fn w(&mut self, s: &str) {
        self.out.push_str(s);
        self.unit_start = None;
    }

    /// Prints an expression in a position, in brackets if it needs them.
    fn expr(&mut self, e: &'a Expr, ctx: Ctx) {
        if self.depth >= MAX_DEPTH {
            self.w(TOO_DEEP);
            return;
        }
        self.depth += 1;
        let bracket = needs_brackets(&e.kind, ctx);
        if bracket {
            self.w("(");
        }
        self.inner(e, ctx.before_best && !bracket);
        if bracket {
            self.w(")");
        }
        self.depth -= 1;
    }

    /// Prints an expression's own text, without brackets around it.
    fn inner(&mut self, e: &'a Expr, before_best: bool) {
        let start = self.out.len();
        let depth_here = self.container;
        let operator = is_operator(&e.kind);
        if !operator {
            self.container = self.container.saturating_add(1);
        }
        let items = self.form(e, before_best, start);
        if !operator {
            self.container = depth_here;
        }
        if items || is_keyword_form(&e.kind) {
            self.marks.push(Mark {
                start,
                end: self.out.len(),
                expr: e,
                items,
                depth: depth_here,
                tail_best: before_best,
            });
        }
    }

    /// Prints the text of each form; true for a list, record, map or call
    /// with at least one item. Each form has its own method, so that one
    /// level of nesting costs little stack.
    fn form(&mut self, e: &'a Expr, before_best: bool, start: usize) -> bool {
        match &e.kind {
            ExprKind::Number(text) => self.w(text),
            ExprKind::Text(text) => self.text(text),
            ExprKind::Bool(b) => self.w(if *b { "true" } else { "false" }),
            ExprKind::Name(name) => self.w(name.as_str()),
            ExprKind::Call { callee, args } => {
                self.w(callee.as_str());
                self.w("(");
                self.items(args, |f, item| f.expr(item, Ctx::ITEM));
                self.w(")");
                return !args.is_empty();
            }
            ExprKind::Field { base, field } => self.field(base, field),
            ExprKind::Unary { op, arg } => self.unary(*op, arg),
            ExprKind::Binary { op, lhs, rhs } => self.binary(op.kind, lhs, rhs),
            ExprKind::Flat { first, rest } => self.flat_chain(first, rest),
            ExprKind::Chain { first, rest } => self.chain(first, rest),
            ExprKind::Contains {
                collection, item, ..
            } => self.contains(collection, item),
            ExprKind::List(list) => {
                self.w("[");
                self.items(list, |f, item| f.expr(item, Ctx::ITEM));
                self.w("]");
                return !list.is_empty();
            }
            ExprKind::Record(fields) => {
                self.w("(");
                self.items(fields, |f, (name, value)| {
                    f.w(name.as_str());
                    f.w(": ");
                    f.expr(value, Ctx::ITEM);
                });
                self.w(")");
                return !fields.is_empty();
            }
            ExprKind::Map(entries) => {
                self.w("{");
                self.items(entries, |f, (key, value)| {
                    f.expr(key, Ctx::ITEM);
                    f.w(": ");
                    f.expr(value, Ctx::ITEM);
                });
                self.w("}");
                return !entries.is_empty();
            }
            ExprKind::Range { lo, hi } => self.range(lo, hi),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => self.if_form(cond, then, otherwise, before_best),
            ExprKind::Build {
                item,
                binders,
                filter,
            } => self.build(item, binders, filter.as_deref()),
            ExprKind::Quantified {
                kind,
                binders,
                body,
                best,
            } => self.quantified(*kind, binders, body.as_deref(), best.as_ref(), before_best),
            ExprKind::Repeat(r) => self.repeat(r, before_best),
            ExprKind::Search(s) => self.search(s, before_best),
            ExprKind::Solve {
                equations,
                unknowns,
                system,
            } => {
                let system = solve_as_system(equations, unknowns, *system);
                self.solve_relations(equations, system);
                self.w(" ");
                self.solve_unknowns(unknowns, system);
            }
            ExprKind::Differentiate { formula, unknown } => {
                self.w("differentiate ");
                self.expr(formula, word_slot_ctx());
                self.w(" for ");
                self.w(unknown.as_str());
            }
            ExprKind::With {
                formula,
                symbol,
                value,
            } => self.with(formula, symbol, value),
            ExprKind::Estimate(est) => {
                self.estimate_head(est);
                if est.equation.is_some() || est.digits.is_some() {
                    self.w(" ");
                    self.estimate_tail(est);
                }
            }
            ExprKind::Quantity { number, unit } => {
                self.w(number);
                self.w(" ");
                self.unit(unit);
                self.unit_start = Some(start);
            }
            ExprKind::Convert { value, unit } => {
                self.expr(value, word_left_ctx());
                self.w(" ");
                self.w(CONVERT);
                self.w(" ");
                self.unit(unit);
            }
        }
        false
    }

    /// A text in quotes.
    fn text(&mut self, text: &str) {
        let quoted = quote(text);
        self.w(&quoted);
    }

    /// A unit expression.
    fn unit(&mut self, unit: &UnitExpr) {
        let text = print_unit(unit);
        self.w(&text);
    }

    /// `base.field`
    fn field(&mut self, base: &'a Expr, field: &Ident) {
        self.expr(base, field_base_ctx());
        self.w(FIELD);
        self.w(field.as_str());
    }

    /// A comparison or a chain of them.
    fn chain(&mut self, first: &'a Expr, rest: &'a [ChainLink]) {
        let (left, _) = operand_levels(chain_spelling(rest), false);
        self.expr(first, Ctx::operand(left));
        for link in rest {
            let spelling = compare_spelling(link.op.kind);
            self.w(" ");
            self.w(spelling);
            self.w(" ");
            self.expr(&link.rhs, Ctx::operand(operand_levels(spelling, false).1));
        }
    }

    /// `collection contains item`
    fn contains(&mut self, collection: &'a Expr, item: &'a Expr) {
        let (left, right) = operand_levels(CONTAINS, false);
        self.expr(collection, Ctx::operand(left));
        self.w(" ");
        self.w(CONTAINS);
        self.w(" ");
        self.expr(item, Ctx::operand(right));
    }

    /// `lo..hi`
    fn range(&mut self, lo: &'a Expr, hi: &'a Expr) {
        let (left, right) = operand_levels(RANGE, false);
        self.expr(lo, Ctx::operand(left));
        self.w(RANGE);
        self.expr(hi, Ctx::operand(right));
    }

    /// `if cond then a else b`
    fn if_form(&mut self, cond: &'a Expr, then: &'a Expr, otherwise: &'a Expr, before_best: bool) {
        self.w("if ");
        self.expr(cond, Ctx::FULL);
        self.w(" then ");
        self.expr(then, Ctx::FULL);
        self.w(" else ");
        self.expr(otherwise, Ctx::full(before_best));
    }

    /// `[item for binders where filter]`
    fn build(&mut self, item: &'a Expr, binders: &'a [Binder], filter: Option<&'a Expr>) {
        self.w("[");
        self.expr(item, Ctx::FULL);
        self.w(" for ");
        self.binders(binders);
        if let Some(filter) = filter {
            self.w(" where ");
            self.expr(filter, Ctx::FULL);
        }
        self.w("]");
    }

    /// `find`, `count`, `all` and `some`.
    fn quantified(
        &mut self,
        kind: Quantifier,
        binders: &'a [Binder],
        body: Option<&'a Expr>,
        best: Option<&'a (Best, Box<Expr>)>,
        before_best: bool,
    ) {
        self.w(quantifier_word(kind));
        self.w(" ");
        self.binders(binders);
        if let Some(body) = body {
            self.w(match kind {
                Quantifier::Find | Quantifier::Count => " where ",
                Quantifier::All | Quantifier::Some => ": ",
            });
            self.expr(body, Ctx::full(best.is_some() || before_best));
        }
        if let Some((which, value)) = best {
            self.w(" ");
            self.w(best_word(*which));
            self.w(" ");
            self.expr(value, Ctx::full(before_best));
        }
    }

    /// `repeat …`
    fn repeat(&mut self, r: &'a Repeat, before_best: bool) {
        self.w("repeat ");
        self.w(r.state.as_str());
        self.w(" from ");
        self.expr(&r.start, Ctx::FULL);
        match &r.control {
            RepeatControl::For { name, domain } => {
                self.w(" for ");
                self.w(name.as_str());
                self.w(" in ");
                self.domain(domain);
            }
            RepeatControl::Until(cond) => {
                self.w(" until ");
                self.expr(cond, Ctx::FULL);
            }
        }
        self.w(": ");
        self.expr(&r.step, Ctx::full(before_best));
    }

    /// `search …`
    fn search(&mut self, s: &'a Search, before_best: bool) {
        self.w("search ");
        self.w(s.state.as_str());
        self.w(" from ");
        self.expr(&s.start, Ctx::FULL);
        self.w(" until ");
        self.expr(&s.goal, Ctx::full(s.lowest.is_some()));
        if let Some(lowest) = &s.lowest {
            self.w(" lowest ");
            self.expr(lowest, Ctx::FULL);
        }
        self.w(": ");
        self.expr(&s.moves, Ctx::full(before_best));
    }

    /// `formula with NAME = value`
    fn with(&mut self, formula: &'a Expr, symbol: &Ident, value: &'a Expr) {
        self.expr(formula, word_left_ctx());
        self.w(" ");
        self.w(WITH);
        self.w(" ");
        self.w(symbol.as_str());
        self.w(" = ");
        self.expr(value, with_value_ctx());
    }

    /// The items of a bracketed list, separated by `, `.
    fn items<T>(&mut self, items: &'a [Item<T>], mut each: impl FnMut(&mut Flat<'a>, &'a T)) {
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.w(", ");
            }
            each(self, &item.item);
        }
    }

    /// `-x` or `not x`.
    fn unary(&mut self, op: UnaryOp, arg: &'a Expr) {
        match op {
            UnaryOp::Neg => {
                self.w(NEG);
                if is_neg(arg) {
                    // `--` would start a comment (grammar.md section 2.2).
                    self.w(" ");
                }
                self.expr(arg, Ctx::operand(operand_levels(NEG, true).0));
            }
            UnaryOp::Not => {
                self.w(NOT);
                self.w(" ");
                self.expr(arg, Ctx::operand(operand_levels(NOT, true).0));
            }
        }
    }

    /// A binary operator other than the comparisons.
    fn binary(&mut self, op: BinaryOp, lhs: &'a Expr, rhs: &'a Expr) {
        let spelling = binary_spelling(op);
        if op == BinaryOp::Pow {
            self.expr(lhs, pow_base_ctx());
            self.w(POW);
            self.exponent(rhs);
            return;
        }
        let (left, right) = operand_levels(spelling, false);
        self.expr(lhs, Ctx::operand(left));
        self.binary_rhs(op, rhs, Ctx::operand(right));
    }

    /// A flat chain, printed as the left-grouped tree it stands for: the
    /// operands on the tree's left spine are of the chain's own level and
    /// never bracketed, so each operator and operand follow the text before
    /// them as in [`Flat::binary`].
    fn flat_chain(&mut self, first: &'a Expr, rest: &'a [FlatLink]) {
        let (left, right) = operand_levels(flat_spelling(rest), false);
        self.expr(first, Ctx::operand(left));
        for link in rest {
            self.binary_rhs(link.op.kind, &link.rhs, Ctx::operand(right));
        }
    }

    /// The operator `op` and its right operand `rhs` in the position `rctx`,
    /// after the left operand.
    fn binary_rhs(&mut self, op: BinaryOp, rhs: &'a Expr, rctx: Ctx) {
        let spelling = binary_spelling(op);
        if let Some(q) = self.unit_start
            && matches!(op, BinaryOp::Mul | BinaryOp::Div)
            && starts_with_name(rhs, rctx)
            && self.out.is_char_boundary(q)
        {
            // `10 km / h` would continue the unit: write `(10 km) / h`. The
            // quantity was the last thing written, so nothing recorded lies
            // after `q`.
            self.out.insert(q, '(');
            self.w(")");
        }
        self.w(" ");
        self.w(spelling);
        self.w(" ");
        self.expr(rhs, rctx);
    }

    /// The right operand of `^`: `exponent ::= "-" exponent | power`.
    fn exponent(&mut self, mut e: &'a Expr) {
        loop {
            match &e.kind {
                ExprKind::Unary {
                    op: UnaryOp::Neg,
                    arg,
                } => {
                    self.w(NEG);
                    if is_neg(arg) {
                        self.w(" ");
                    }
                    e = arg;
                }
                _ => {
                    self.expr(e, Ctx::operand(operand_levels(POW, false).1));
                    return;
                }
            }
        }
    }

    /// Binder groups: `ana, ben, cy in Pet, n in 1..9`.
    fn binders(&mut self, binders: &'a [Binder]) {
        for (i, binder) in binders.iter().enumerate() {
            if i > 0 {
                self.w(", ");
            }
            self.w(&join(binder.names.iter().map(|n| n.as_str()), ", "));
            self.w(" in ");
            self.domain(&binder.domain);
        }
    }

    /// A binder domain: a `range_expr` or a `TYPE_NAME`.
    fn domain(&mut self, domain: &'a Domain) {
        match domain {
            Domain::TypeName(name) => self.w(name.as_str()),
            Domain::Expr(e) => self.expr(e, range_slot_ctx()),
        }
    }

    /// `solve relation` or `solve [relation, …]`.
    fn solve_relations(&mut self, equations: &'a [Expr], system: bool) {
        self.w("solve ");
        if system {
            self.w("[");
        }
        let relations_start = self.out.len();
        for (i, relation) in equations.iter().enumerate() {
            if i > 0 {
                self.w(", ");
            }
            if let ExprKind::Chain { .. } = relation.kind {
                // A relation is a comparison written bare.
                if self.depth >= MAX_DEPTH {
                    self.w(TOO_DEEP);
                } else {
                    self.depth += 1;
                    self.inner(relation, false);
                    self.depth -= 1;
                }
            } else {
                self.expr(relation, relation_side_ctx());
            }
        }
        if system {
            self.w("]");
        } else {
            // A `[` directly after `solve` opens a system (grammar.md 4.4), so
            // a single relation that starts with a list gets brackets around
            // that list: `solve ([1]..2) = 3 for x`.
            bracket_leading_list(&mut self.out, relations_start);
        }
    }

    /// `for NAME` or `for [NAME, …]`.
    fn solve_unknowns(&mut self, unknowns: &'a [Ident], system: bool) {
        self.w("for ");
        let names = join(unknowns.iter().map(|n| n.as_str()), ", ");
        if system {
            self.w("[");
            self.w(&names);
            self.w("]");
        } else {
            self.w(&names);
        }
    }

    /// `estimate value` and, with an equation, ` = rhs`.
    fn estimate_head(&mut self, est: &'a Estimate) {
        self.w("estimate ");
        match &est.equation {
            Some(eq) => {
                self.expr(&est.value, relation_side_ctx());
                self.w(" = ");
                self.expr(&eq.rhs, relation_side_ctx());
            }
            None => self.expr(&est.value, word_slot_ctx()),
        }
    }

    /// `for NAME in range` and `to N digits`, separated by a space.
    fn estimate_tail(&mut self, est: &'a Estimate) {
        if let Some(eq) = &est.equation {
            self.w("for ");
            self.w(eq.unknown.as_str());
            self.w(" in ");
            self.expr(&eq.range, range_slot_ctx());
            if est.digits.is_some() {
                self.w(" ");
            }
        }
        if let Some(digits) = &est.digits {
            self.w("to ");
            self.w(&digits.kind);
            self.w(" digits");
        }
    }
}

/// Whether an expression is a minus sign before an operand.
fn is_neg(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Unary {
            op: UnaryOp::Neg,
            ..
        }
    )
}

/// Whether a `solve` is printed as a system. A tree with other than one
/// relation and one unknown has no other form that keeps all of them.
fn solve_as_system(equations: &[Expr], unknowns: &[Ident], system: bool) -> bool {
    system || equations.len() != 1 || unknowns.len() != 1
}

/// The keyword of a quantifier.
fn quantifier_word(q: Quantifier) -> &'static str {
    match q {
        Quantifier::Find => "find",
        Quantifier::All => "all",
        Quantifier::Some => "some",
        Quantifier::Count => "count",
    }
}

/// `lowest` or `highest`.
fn best_word(b: Best) -> &'static str {
    match b {
        Best::Lowest => "lowest",
        Best::Highest => "highest",
    }
}

/// A text in double quotes with exactly the four escapes of grammar.md
/// section 2.6. Another control character cannot be written in a text; it
/// is copied as it is.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len().saturating_add(2));
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The items joined by a separator.
fn join<'s>(items: impl Iterator<Item = &'s str>, sep: &str) -> String {
    let mut out = String::new();
    for (i, item) in items.enumerate() {
        if i > 0 {
            out.push_str(sep);
        }
        out.push_str(item);
    }
    out
}

/// A unit with its exponent: `s^2`, `m^-1`.
fn unit_term_into(out: &mut String, term: &UnitTerm) {
    out.push_str(term.name.as_str());
    if let Some(exp) = &term.exponent {
        out.push('^');
        if exp.kind.negative {
            out.push('-');
        }
        out.push_str(&exp.kind.digits);
    }
}

/// A type as written.
fn type_into(out: &mut String, ty: &TypeExpr, depth: usize) {
    if depth >= MAX_DEPTH {
        out.push_str(TOO_DEEP);
        return;
    }
    let depth = depth + 1;
    match &ty.kind {
        TypeKind::Named { name, of } => {
            out.push_str(name.as_str());
            if let Some(of) = of {
                out.push_str(" of ");
                type_into(out, of, depth);
            }
        }
        TypeKind::Map { key, value } => {
            out.push_str("Map of ");
            type_into(out, key, depth);
            out.push_str(" to ");
            type_into(out, value, depth);
        }
        TypeKind::Quantity(unit) => {
            out.push_str("Quantity in ");
            out.push_str(&print_unit(unit));
        }
        TypeKind::Money(code) => {
            out.push_str("Money in ");
            out.push_str(code.as_str());
        }
        TypeKind::Record(fields) => {
            out.push('(');
            for (i, (name, field)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(name.as_str());
                out.push_str(": ");
                type_into(out, field, depth);
            }
            out.push(')');
        }
    }
}

/// Parameters: `a: Number, b: Text`.
fn params_into(out: &mut String, params: &[Param]) {
    for (i, p) in params.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(p.name.as_str());
        out.push_str(": ");
        type_into(out, &p.ty, 0);
    }
}

/// A pattern of a `when` clause.
fn pattern_text(pattern: &Pattern) -> String {
    match pattern {
        Pattern::Number { negative, text } => {
            if *negative {
                format!("{NEG}{text}")
            } else {
                text.to_string()
            }
        }
        Pattern::Text(text) => quote(text),
        Pattern::Bool(b) => (if *b { "true" } else { "false" }).to_string(),
        Pattern::Name(name) => name.as_str().to_string(),
    }
}

// ---------------------------------------------------------------------------
// Statements and line breaking
// ---------------------------------------------------------------------------

/// Prints one statement with its comments and blank line.
fn statement(st: &Statement, first: bool, out: &mut String) {
    let mut lay = Layout::default();
    let comment = st.trivia.trailing.as_ref();
    let mut roots: Vec<&Expr> = Vec::new();
    match &st.stmt.kind {
        Stmt::Let { name, value } => {
            lay.line(Line::new(
                0,
                format!("let {} = ", name.as_str()),
                Some(value),
                comment,
            ));
            roots.push(value);
        }
        Stmt::Check(e) => {
            lay.line(Line::new(0, "check ".to_string(), Some(e), comment));
            roots.push(e);
        }
        Stmt::Answer(e) => {
            lay.line(Line::new(0, "answer ".to_string(), Some(e), comment));
            roots.push(e);
        }
        Stmt::Prove(e) => {
            lay.line(Line::new(0, "prove ".to_string(), Some(e), comment));
            roots.push(e);
        }
        Stmt::Define(d) => define(&mut lay, d, comment, &mut roots),
        Stmt::Type(t) => {
            let mut text = format!("type {} is", t.name.as_str());
            for (i, v) in t.values.iter().enumerate() {
                text.push_str(if i == 0 { " " } else { " or " });
                text.push_str(v.as_str());
            }
            lay.line(Line::new(0, text, None, comment));
        }
        Stmt::Symbol(names) => {
            let text = format!("symbol {}", join(names.iter().map(|n| n.as_str()), ", "));
            lay.line(Line::new(0, text, None, comment));
        }
        Stmt::Unit(u) => {
            lay.line(Line::new(
                0,
                format!("unit {}", print_unit_decl(u)),
                None,
                comment,
            ));
        }
        Stmt::Tool(sig) => {
            let text = format!("tool {}", print_tool_signature(sig));
            lay.line(Line::new(0, text, None, comment));
        }
    }
    let mut hoisted = Vec::new();
    // Which trivia were put on their own lines, by identity: the addresses
    // are only tested for membership, never ordered into the output.
    let emitted: std::collections::BTreeSet<*const Trivia> = lay
        .emitted
        .iter()
        .map(|t| ptr::from_ref::<Trivia>(t))
        .collect();
    for root in roots {
        collect_hoisted(root, &emitted, &mut hoisted, 0);
    }
    if st.trivia.blank_before && !first {
        out.push('\n');
    }
    for c in st.trivia.leading.iter().chain(hoisted) {
        comment_line(out, 0, c);
    }
    for line in lay.lines {
        out.push_str(&line);
        out.push('\n');
    }
}

/// A `define` statement: one line with `= expr`, or a header and one line
/// per clause, indented one step.
fn define<'a>(
    lay: &mut Layout<'a>,
    d: &'a Define,
    comment: Option<&'a Comment>,
    roots: &mut Vec<&'a Expr>,
) {
    let mut header = format!("define {}(", d.name.as_str());
    params_into(&mut header, &d.params);
    header.push_str(") gives ");
    type_into(&mut header, &d.result, 0);
    match &d.body {
        DefineBody::Expr(e) => {
            header.push_str(" = ");
            lay.line(Line::new(0, header, Some(e), comment));
            roots.push(e);
        }
        DefineBody::Clauses { whens, otherwise } => {
            let count = whens.len().saturating_add(usize::from(otherwise.is_some()));
            lay.line(Line::new(
                0,
                header,
                None,
                if count == 0 { comment } else { None },
            ));
            for (i, w) in whens.iter().enumerate() {
                let head = format!(
                    "when {} is {}: ",
                    w.param.as_str(),
                    pattern_text(&w.pattern.kind)
                );
                let last = i.saturating_add(1) == count;
                lay.line(Line::new(
                    STEP,
                    head,
                    Some(&w.value),
                    last.then_some(comment).flatten(),
                ));
                roots.push(&w.value);
            }
            if let Some(e) = otherwise {
                lay.line(Line::new(STEP, "otherwise: ".to_string(), Some(e), comment));
                roots.push(e);
            }
        }
    }
}

/// A comment on its own line.
fn comment_line(out: &mut String, indent: usize, c: &Comment) {
    out.push_str(&" ".repeat(indent));
    out.push_str("--");
    out.push_str(&c.text);
    out.push('\n');
}

/// One line to lay out: flat text, perhaps an expression that may be broken,
/// and what follows it.
struct Line<'a> {
    /// The indentation.
    indent: usize,
    /// The text before the expression.
    head: String,
    /// The expression and its position.
    expr: Option<(&'a Expr, Ctx)>,
    /// Code after the expression. When it is not empty, the line does not end
    /// with the expression and step 1 does not apply.
    after: String,
    /// The comma after an item, or nothing.
    sep: &'static str,
    /// The trailing comment of the line's last line.
    comment: Option<&'a Comment>,
}

impl<'a> Line<'a> {
    /// A line whose expression is a whole `expr`.
    fn new(
        indent: usize,
        head: String,
        expr: Option<&'a Expr>,
        comment: Option<&'a Comment>,
    ) -> Line<'a> {
        Line {
            indent,
            head,
            expr: expr.map(|e| (e, Ctx::FULL)),
            after: String::new(),
            sep: "",
            comment,
        }
    }
}

/// One line that step 2 makes from a keyword form.
struct Seg<'a> {
    /// The text before the expression, starting with the structure word.
    head: String,
    /// The expression.
    expr: Option<(&'a Expr, Ctx)>,
    /// A second expression on the same line, after flat text: `: moves`.
    /// The first expression is then printed flat.
    rest: Option<(&'static str, &'a Expr, Ctx)>,
    /// Code after everything.
    after: String,
    /// The expression is a condition (after `where` or `until`), which
    /// step 3 breaks when it is a chain of `and` or of `or`.
    cond: bool,
}

impl<'a> Seg<'a> {
    fn text(head: String) -> Seg<'a> {
        Seg {
            head,
            expr: None,
            rest: None,
            after: String::new(),
            cond: false,
        }
    }

    fn expr(head: String, e: &'a Expr, ctx: Ctx) -> Seg<'a> {
        Seg {
            expr: Some((e, ctx)),
            ..Seg::text(head)
        }
    }

    fn cond(head: String, e: &'a Expr, ctx: Ctx) -> Seg<'a> {
        Seg {
            cond: true,
            ..Seg::expr(head, e, ctx)
        }
    }

    fn with_rest(mut self, sep: &'static str, e: &'a Expr, ctx: Ctx) -> Seg<'a> {
        self.rest = Some((sep, e, ctx));
        self
    }
}

/// The lines of a statement, and the items whose comments were printed on
/// their own lines.
#[derive(Default)]
struct Layout<'a> {
    /// The lines, without line feeds; an empty string is a blank line.
    lines: Vec<String>,
    /// The trivia of every item that step 1 put on its own line.
    emitted: Vec<&'a Trivia>,
    /// How deep the line breaking has recursed.
    depth: usize,
}

/// The width of a line as a reader sees it.
fn width(code: &str) -> usize {
    grapheme_count(code)
}

/// Flat text of an expression in a position.
fn flat_text(e: &Expr, ctx: Ctx) -> String {
    let mut flat = Flat::new();
    flat.expr(e, ctx);
    flat.out
}

impl<'a> Layout<'a> {
    /// Adds a line of code with its trailing comment, two spaces after it.
    fn push(&mut self, mut code: String, comment: Option<&Comment>) {
        if let Some(c) = comment {
            code.push_str("  --");
            code.push_str(&c.text);
        }
        self.lines.push(code);
    }

    /// Lays out one line by the steps of grammar.md section 7.4.
    fn line(&mut self, line: Line<'a>) {
        let mut flat = Flat::new();
        if let Some((e, ctx)) = line.expr {
            flat.expr(e, ctx);
        }
        let Flat {
            out: text, marks, ..
        } = flat;
        let pad = " ".repeat(line.indent);
        let code = format!("{pad}{}{text}{}{}", line.head, line.after, line.sep);
        if self.depth >= MAX_LAYOUT_DEPTH {
            self.push(code, line.comment);
            return;
        }
        // The list, record, map or call the line ends with: the outermost
        // one whose text reaches the end.
        let trailing = if line.after.is_empty() {
            marks
                .iter()
                .filter(|m| m.items && m.end == text.len())
                .min_by_key(|m| m.start)
        } else {
            None
        };
        // A comment between the items of a list the line ends with always
        // breaks the line by step 1, and each line after it that still ends
        // with that list.
        let forced = trailing.is_some_and(|m| forces_step1(m.expr, 0));
        if !forced && width(&code) <= MAX_WIDTH {
            self.push(code, line.comment);
            return;
        }
        self.depth += 1;
        if let Some(m) = trailing {
            let pre = text.get(..m.start).unwrap_or("");
            let first = format!("{pad}{}{pre}{}", line.head, opening(m.expr));
            // Step 4: a first line still too long is broken by step 2, whose
            // last line then ends with the list and is broken by step 1.
            let segs = if width(&first) > MAX_WIDTH {
                step2_segments(&line, &text, &marks)
            } else {
                None
            };
            match segs {
                Some(segs) => self.segments(segs, &line),
                None => self.step1(first, m.expr, &line),
            }
        } else {
            match step2_segments(&line, &text, &marks) {
                Some(segs) => self.segments(segs, &line),
                // No step applies: the line stays long.
                None => self.push(code, line.comment),
            }
        }
        self.depth -= 1;
    }

    /// Step 1: the opening bracket ends the first line, each item goes on its
    /// own line one step further in, and the closing bracket on a line of
    /// its own.
    fn step1(&mut self, first: String, node: &'a Expr, line: &Line<'a>) {
        self.lines.push(first);
        let rows = item_rows(node);
        let count = rows.len();
        let inner = line.indent.saturating_add(STEP);
        for (i, (trivia, head, e)) in rows.into_iter().enumerate() {
            if !trivia.leading.is_empty() || trivia.trailing.is_some() {
                self.emitted.push(trivia);
            }
            if trivia.blank_before {
                self.lines.push(String::new());
            }
            for c in &trivia.leading {
                self.lines
                    .push(format!("{}--{}", " ".repeat(inner), c.text));
            }
            self.line(Line {
                indent: inner,
                head,
                expr: Some((e, Ctx::ITEM)),
                after: String::new(),
                sep: if i.saturating_add(1) < count { "," } else { "" },
                comment: trivia.trailing.as_ref(),
            });
        }
        let close = format!("{}{}{}", " ".repeat(line.indent), closing(node), line.sep);
        self.push(close, line.comment);
    }

    /// Steps 2 and 3: one line per segment, the later ones one step further
    /// in; a condition that is a chain of `and` or `or` one operand per line.
    fn segments(&mut self, segs: Vec<Seg<'a>>, line: &Line<'a>) {
        let count = segs.len();
        for (i, seg) in segs.into_iter().enumerate() {
            let indent = if i == 0 {
                line.indent
            } else {
                line.indent.saturating_add(STEP)
            };
            let last = i.saturating_add(1) == count;
            let sep = if last { line.sep } else { "" };
            let comment = if last { line.comment } else { None };
            self.segment(seg, indent, sep, comment);
        }
    }

    /// One segment of step 2.
    fn segment(
        &mut self,
        seg: Seg<'a>,
        indent: usize,
        sep: &'static str,
        comment: Option<&'a Comment>,
    ) {
        if seg.cond
            && let Some((e, _)) = seg.expr
            && let Some((word, operands)) = and_or_chain(e)
        {
            // Step 3, even if the line would fit.
            let count = operands.len();
            for (i, (operand, ctx)) in operands.into_iter().enumerate() {
                let last = i.saturating_add(1) == count;
                let (indent, mut head) = if i == 0 {
                    (indent, seg.head.clone())
                } else {
                    (indent.saturating_add(STEP), format!("{word} "))
                };
                let mut expr = Some((operand, ctx));
                if last && let Some((text, e2, c2)) = seg.rest {
                    head.push_str(&flat_text(operand, ctx));
                    head.push_str(text);
                    expr = Some((e2, c2));
                }
                self.line(Line {
                    indent,
                    head,
                    expr,
                    after: if last {
                        seg.after.clone()
                    } else {
                        String::new()
                    },
                    sep: if last { sep } else { "" },
                    comment: if last { comment } else { None },
                });
            }
            return;
        }
        let (head, expr) = match (seg.rest, seg.expr) {
            (Some((text, e2, c2)), Some((e, ctx))) => (
                format!("{}{}{text}", seg.head, flat_text(e, ctx)),
                Some((e2, c2)),
            ),
            (Some((text, e2, c2)), None) => (format!("{}{text}", seg.head), Some((e2, c2))),
            (None, expr) => (seg.head, expr),
        };
        self.line(Line {
            indent,
            head,
            expr,
            after: seg.after,
            sep,
            comment,
        });
    }
}

/// The opening bracket of a list, record, map or call, with the callee.
fn opening(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Call { callee, .. } => format!("{}(", callee.as_str()),
        ExprKind::List(_) => "[".to_string(),
        ExprKind::Map(_) => "{".to_string(),
        _ => "(".to_string(),
    }
}

/// The closing bracket of a list, record, map or call.
fn closing(e: &Expr) -> &'static str {
    match &e.kind {
        ExprKind::List(_) => "]",
        ExprKind::Map(_) => "}",
        _ => ")",
    }
}

/// The items of a list, record, map or call: each with its trivia, the flat
/// text before its expression, and the expression.
fn item_rows(e: &Expr) -> Vec<(&Trivia, String, &Expr)> {
    match &e.kind {
        ExprKind::Call { args: items, .. } | ExprKind::List(items) => items
            .iter()
            .map(|i| (&i.trivia, String::new(), &i.item))
            .collect(),
        ExprKind::Record(fields) => fields
            .iter()
            .map(|i| (&i.trivia, format!("{}: ", i.item.0.as_str()), &i.item.1))
            .collect(),
        ExprKind::Map(entries) => entries
            .iter()
            .map(|i| {
                let key = flat_text(&i.item.0, Ctx::ITEM);
                (&i.trivia, format!("{key}: "), &i.item.1)
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether a list, record, map or call is always broken by step 1: a comment
/// stands between its items, or an item's own line would end with a list
/// that is (grammar.md section 7.4: "a statement that contains a comment
/// between its items is always broken by step 1").
fn forces_step1(node: &Expr, depth: usize) -> bool {
    if has_commented_items(node) {
        return true;
    }
    if depth >= MAX_LAYOUT_DEPTH {
        return false;
    }
    item_rows(node).into_iter().any(|(_, _, e)| {
        let mut flat = Flat::new();
        flat.expr(e, Ctx::ITEM);
        let end = flat.out.len();
        flat.marks
            .iter()
            .filter(|m| m.items && m.end == end)
            .min_by_key(|m| m.start)
            .is_some_and(|m| forces_step1(m.expr, depth + 1))
    })
}

/// Whether a comment stands between the items of a list, record, map or
/// call.
fn has_commented_items(e: &Expr) -> bool {
    fn commented<T>(items: &[Item<T>]) -> bool {
        items
            .iter()
            .any(|i| !i.trivia.leading.is_empty() || i.trivia.trailing.is_some())
    }
    match &e.kind {
        ExprKind::Call { args, .. } => commented(args),
        ExprKind::List(items) => commented(items),
        ExprKind::Record(fields) => commented(fields),
        ExprKind::Map(entries) => commented(entries),
        _ => false,
    }
}

/// A chain of `and` or of `or`: the word and the operands, each with its
/// position, left to right.
fn and_or_chain(e: &Expr) -> Option<(&'static str, Vec<(&Expr, Ctx)>)> {
    if let ExprKind::Flat { first, rest } = &e.kind {
        // The tree it stands for, whose operators are all one word.
        let which = rest.first()?.op.kind;
        if !matches!(which, BinaryOp::And | BinaryOp::Or) {
            return None;
        }
        let word = binary_spelling(which);
        let (left, right) = operand_levels(word, false);
        let mut operands = vec![(&**first, Ctx::operand(left))];
        operands.extend(rest.iter().map(|l| (&l.rhs, Ctx::operand(right))));
        return Some((word, operands));
    }
    let ExprKind::Binary { op, .. } = &e.kind else {
        return None;
    };
    let which = op.kind;
    if !matches!(which, BinaryOp::And | BinaryOp::Or) {
        return None;
    }
    let word = binary_spelling(which);
    let (left, right) = operand_levels(word, false);
    let mut operands = Vec::new();
    let mut node = e;
    loop {
        match &node.kind {
            ExprKind::Binary { op, lhs, rhs } if op.kind == which => {
                operands.push((&**rhs, Ctx::operand(right)));
                node = lhs;
            }
            _ => {
                operands.push((node, Ctx::operand(left)));
                break;
            }
        }
    }
    operands.reverse();
    Some((word, operands))
}

/// Step 2: the outermost keyword form of the line, as one segment per
/// structure word it is broken before. `None` when the line has no keyword
/// form outside brackets, lists and calls, or when the form has no such
/// word.
fn step2_segments<'a>(line: &Line<'a>, text: &str, marks: &[Mark<'a>]) -> Option<Vec<Seg<'a>>> {
    let form = marks
        .iter()
        .filter(|m| !m.items && m.depth == 0)
        .min_by_key(|m| m.start)?;
    let mut segs = keyword_segments(form.expr, form.tail_best)?;
    let before = text.get(..form.start)?;
    let after = text.get(form.end..)?;
    if let Some(first) = segs.first_mut() {
        first.head = format!("{}{before}{}", line.head, first.head);
    }
    if let Some(last) = segs.last_mut() {
        last.after = format!("{}{after}{}", last.after, line.after);
    }
    Some(segs)
}

/// The segments of a keyword form: one before each of `where`, `until`,
/// `lowest`, `highest`, `for`, `then` and `else`. The positions are the
/// same as in [`Flat::inner`], so the brackets do not change.
fn keyword_segments(e: &Expr, tail_best: bool) -> Option<Vec<Seg<'_>>> {
    let segs = match &e.kind {
        ExprKind::If {
            cond,
            then,
            otherwise,
        } => vec![
            Seg::expr("if ".to_string(), cond, Ctx::FULL),
            Seg::expr("then ".to_string(), then, Ctx::FULL),
            Seg::expr("else ".to_string(), otherwise, Ctx::full(tail_best)),
        ],
        ExprKind::Quantified {
            kind: kind @ (Quantifier::Find | Quantifier::Count),
            binders,
            body,
            best,
        } => {
            let mut flat = Flat::new();
            flat.w(quantifier_word(*kind));
            flat.w(" ");
            flat.binders(binders);
            let mut segs = vec![Seg::text(flat.out)];
            if let Some(body) = body {
                let ctx = Ctx::full(best.is_some() || tail_best);
                segs.push(Seg::cond("where ".to_string(), body, ctx));
            } else if best.is_none() {
                return None;
            }
            if let Some((which, value)) = best {
                let head = format!("{} ", best_word(*which));
                segs.push(Seg::expr(head, value, Ctx::full(tail_best)));
            }
            segs
        }
        ExprKind::Repeat(r) => {
            let head = format!("repeat {} from ", r.state.as_str());
            let first = Seg::expr(head, &r.start, Ctx::FULL);
            let second = match &r.control {
                RepeatControl::For { name, domain } => {
                    let mut flat = Flat::new();
                    flat.w("for ");
                    flat.w(name.as_str());
                    flat.w(" in ");
                    flat.domain(domain);
                    flat.w(": ");
                    Seg::expr(flat.out, &r.step, Ctx::full(tail_best))
                }
                RepeatControl::Until(cond) => Seg::cond("until ".to_string(), cond, Ctx::FULL)
                    .with_rest(": ", &r.step, Ctx::full(tail_best)),
            };
            vec![first, second]
        }
        ExprKind::Search(s) => {
            let head = format!("search {} from ", s.state.as_str());
            let mut segs = vec![Seg::expr(head, &s.start, Ctx::FULL)];
            let goal = Seg::cond("until ".to_string(), &s.goal, Ctx::full(s.lowest.is_some()));
            match &s.lowest {
                Some(lowest) => {
                    segs.push(goal);
                    segs.push(
                        Seg::expr("lowest ".to_string(), lowest, Ctx::FULL).with_rest(
                            ": ",
                            &s.moves,
                            Ctx::full(tail_best),
                        ),
                    );
                }
                None => segs.push(goal.with_rest(": ", &s.moves, Ctx::full(tail_best))),
            }
            segs
        }
        ExprKind::Solve {
            equations,
            unknowns,
            system,
        } => {
            let system = solve_as_system(equations, unknowns, *system);
            let mut head = Flat::new();
            head.solve_relations(equations, system);
            let mut tail = Flat::new();
            tail.solve_unknowns(unknowns, system);
            vec![Seg::text(head.out), Seg::text(tail.out)]
        }
        ExprKind::Differentiate { formula, unknown } => vec![
            Seg::expr("differentiate ".to_string(), formula, word_slot_ctx()),
            Seg::text(format!("for {}", unknown.as_str())),
        ],
        ExprKind::Estimate(est) => {
            let eq = est.equation.as_ref()?;
            let mut tail = Flat::new();
            tail.estimate_tail(est);
            vec![
                Seg::expr("estimate ".to_string(), &est.value, relation_side_ctx()).with_rest(
                    " = ",
                    &eq.rhs,
                    relation_side_ctx(),
                ),
                Seg::text(tail.out),
            ]
        }
        _ => return None,
    };
    Some(segs)
}

/// The child expressions of an expression, items included.
fn children(e: &Expr) -> Vec<&Expr> {
    fn domains(binders: &[Binder]) -> impl Iterator<Item = &Expr> {
        binders.iter().filter_map(|b| match &b.domain {
            Domain::Expr(e) => Some(e),
            Domain::TypeName(_) => None,
        })
    }
    match &e.kind {
        ExprKind::Number(_) | ExprKind::Text(_) | ExprKind::Bool(_) | ExprKind::Name(_) => {
            Vec::new()
        }
        ExprKind::Quantity { .. } => Vec::new(),
        ExprKind::Call { args: items, .. } | ExprKind::List(items) => {
            items.iter().map(|i| &i.item).collect()
        }
        ExprKind::Record(fields) => fields.iter().map(|i| &i.item.1).collect(),
        ExprKind::Map(entries) => entries
            .iter()
            .flat_map(|i| [&i.item.0, &i.item.1])
            .collect(),
        ExprKind::Field { base, .. } => vec![base],
        ExprKind::Unary { arg, .. } => vec![arg],
        ExprKind::Binary { lhs, rhs, .. } => vec![lhs, rhs],
        ExprKind::Flat { first, rest } => std::iter::once(&**first)
            .chain(rest.iter().map(|l| &l.rhs))
            .collect(),
        ExprKind::Chain { first, rest } => std::iter::once(&**first)
            .chain(rest.iter().map(|l| &l.rhs))
            .collect(),
        ExprKind::Contains {
            collection, item, ..
        } => vec![collection, item],
        ExprKind::Range { lo, hi } => vec![lo, hi],
        ExprKind::If {
            cond,
            then,
            otherwise,
        } => vec![cond, then, otherwise],
        ExprKind::Build {
            item,
            binders,
            filter,
        } => std::iter::once(&**item)
            .chain(domains(binders))
            .chain(filter.as_deref())
            .collect(),
        ExprKind::Quantified {
            binders,
            body,
            best,
            ..
        } => domains(binders)
            .chain(body.as_deref())
            .chain(best.as_ref().map(|(_, b)| &**b))
            .collect(),
        ExprKind::Repeat(r) => {
            let mut v = vec![&r.start];
            match &r.control {
                RepeatControl::For {
                    domain: Domain::Expr(d),
                    ..
                } => v.push(d),
                RepeatControl::For { .. } => {}
                RepeatControl::Until(c) => v.push(c),
            }
            v.push(&r.step);
            v
        }
        ExprKind::Search(s) => {
            let mut v = vec![&s.start, &s.goal];
            v.extend(s.lowest.as_ref());
            v.push(&s.moves);
            v
        }
        ExprKind::Solve { equations, .. } => equations.iter().collect(),
        ExprKind::Differentiate { formula, .. } => vec![formula],
        ExprKind::With { formula, value, .. } => vec![formula, value],
        ExprKind::Estimate(est) => {
            let mut v = vec![&est.value];
            if let Some(eq) = &est.equation {
                v.push(&eq.rhs);
                v.push(&eq.range);
            }
            v
        }
        ExprKind::Convert { value, .. } => vec![value],
    }
}

/// The comments of every item that was not put on its own line: section 7.1
/// makes them leading comments of the statement. In the order of the tree.
fn collect_hoisted<'a>(
    e: &'a Expr,
    emitted: &std::collections::BTreeSet<*const Trivia>,
    out: &mut Vec<&'a Comment>,
    depth: usize,
) {
    if depth >= MAX_DEPTH {
        return;
    }
    let depth = depth + 1;
    let take = |trivia: &'a Trivia, out: &mut Vec<&'a Comment>| {
        if (!trivia.leading.is_empty() || trivia.trailing.is_some())
            && !emitted.contains(&ptr::from_ref::<Trivia>(trivia))
        {
            out.extend(trivia.leading.iter());
            out.extend(trivia.trailing.iter());
        }
    };
    match &e.kind {
        ExprKind::Call { args: items, .. } | ExprKind::List(items) => {
            for item in items {
                take(&item.trivia, out);
                collect_hoisted(&item.item, emitted, out, depth);
            }
        }
        ExprKind::Record(fields) => {
            for item in fields {
                take(&item.trivia, out);
                collect_hoisted(&item.item.1, emitted, out, depth);
            }
        }
        ExprKind::Map(entries) => {
            for item in entries {
                take(&item.trivia, out);
                collect_hoisted(&item.item.0, emitted, out, depth);
                collect_hoisted(&item.item.1, emitted, out, depth);
            }
        }
        _ => {
            for child in children(e) {
                collect_hoisted(child, emitted, out, depth);
            }
        }
    }
}

/// Puts brackets around the list that starts at `start` in `out`, if one
/// does. The list ends at the `]` that closes its `[`; brackets inside a text
/// do not count.
fn bracket_leading_list(out: &mut String, start: usize) {
    let Some(rest) = out.get(start..) else {
        return;
    };
    if !rest.starts_with('[') {
        return;
    }
    let mut depth = 0usize;
    let mut in_text = false;
    let mut escaped = false;
    let mut close = None;
    for (at, c) in rest.char_indices() {
        if in_text {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_text = false;
            }
            continue;
        }
        match c {
            '"' => in_text = true,
            '[' => depth += 1,
            ']' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close = Some(start + at + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    if let Some(close) = close {
        out.insert(close, ')');
        out.insert(start, '(');
    }
}

#[cfg(test)]
mod tests {
    //! Every example program of language-design.md and grammar.md, one test
    //! per rule of grammar.md 7.2 and 7.3, each line-breaking step of 7.4,
    //! and a round trip through a small parser written straight from the
    //! productions of grammar.md 4.1 (module `mini`), on generated trees.

    use super::*;
    use crate::syntax::ast::{
        ChainLink, ContainsOp, EstimateEquation, Node, Repeat, Search, TypeDecl, UnitExponent,
        UnitTerms, WhenClause,
    };
    use crate::syntax::keyword::{KEYWORDS, POSITION_WORDS};
    use crate::syntax::span::Span;
    use crate::testkit::{Rng, compare_text, property};

    // ----- constructors -------------------------------------------------

    fn sp() -> Span {
        Span::default()
    }
    fn ex(kind: ExprKind) -> Expr {
        Expr::new(kind, sp())
    }
    fn id(s: &str) -> Ident {
        Ident::new(s, sp())
    }
    fn num(s: &str) -> Expr {
        ex(ExprKind::Number(s.into()))
    }
    fn n(s: &str) -> Expr {
        ex(ExprKind::Name(id(s)))
    }
    fn text(s: &str) -> Expr {
        ex(ExprKind::Text(s.into()))
    }
    fn call(f: &str, args: Vec<Expr>) -> Expr {
        ex(ExprKind::Call {
            callee: id(f),
            args: args.into_iter().map(Item::plain).collect(),
        })
    }
    fn bin(op: BinaryOp, a: Expr, b: Expr) -> Expr {
        ex(ExprKind::Binary {
            op: Node::new(op, sp()),
            lhs: Box::new(a),
            rhs: Box::new(b),
        })
    }
    fn add(a: Expr, b: Expr) -> Expr {
        bin(BinaryOp::Add, a, b)
    }
    fn sub(a: Expr, b: Expr) -> Expr {
        bin(BinaryOp::Sub, a, b)
    }
    fn mul(a: Expr, b: Expr) -> Expr {
        bin(BinaryOp::Mul, a, b)
    }
    fn div(a: Expr, b: Expr) -> Expr {
        bin(BinaryOp::Div, a, b)
    }
    fn modulo(a: Expr, b: Expr) -> Expr {
        bin(BinaryOp::Mod, a, b)
    }
    fn pow(a: Expr, b: Expr) -> Expr {
        bin(BinaryOp::Pow, a, b)
    }
    fn and(a: Expr, b: Expr) -> Expr {
        bin(BinaryOp::And, a, b)
    }
    fn or(a: Expr, b: Expr) -> Expr {
        bin(BinaryOp::Or, a, b)
    }
    fn implies(a: Expr, b: Expr) -> Expr {
        bin(BinaryOp::Implies, a, b)
    }
    fn chain(first: Expr, links: Vec<(CompareOp, Expr)>) -> Expr {
        ex(ExprKind::Chain {
            first: Box::new(first),
            rest: links
                .into_iter()
                .map(|(op, rhs)| ChainLink {
                    op: Node::new(op, sp()),
                    rhs,
                })
                .collect(),
        })
    }
    fn cmp(a: Expr, op: CompareOp, b: Expr) -> Expr {
        chain(a, vec![(op, b)])
    }
    fn eq(a: Expr, b: Expr) -> Expr {
        cmp(a, CompareOp::Eq, b)
    }
    fn ne(a: Expr, b: Expr) -> Expr {
        cmp(a, CompareOp::Ne, b)
    }
    fn contains(c: Expr, i: Expr) -> Expr {
        ex(ExprKind::Contains {
            op: Node::new(ContainsOp, sp()),
            collection: Box::new(c),
            item: Box::new(i),
        })
    }
    fn neg(a: Expr) -> Expr {
        ex(ExprKind::Unary {
            op: UnaryOp::Neg,
            arg: Box::new(a),
        })
    }
    fn not(a: Expr) -> Expr {
        ex(ExprKind::Unary {
            op: UnaryOp::Not,
            arg: Box::new(a),
        })
    }
    fn field(b: Expr, f: &str) -> Expr {
        ex(ExprKind::Field {
            base: Box::new(b),
            field: id(f),
        })
    }
    fn rec(fields: Vec<(&str, Expr)>) -> Expr {
        ex(ExprKind::Record(
            fields
                .into_iter()
                .map(|(k, v)| Item::plain((id(k), v)))
                .collect(),
        ))
    }
    fn list(items: Vec<Expr>) -> Expr {
        ex(ExprKind::List(items.into_iter().map(Item::plain).collect()))
    }
    fn range(lo: Expr, hi: Expr) -> Expr {
        ex(ExprKind::Range {
            lo: Box::new(lo),
            hi: Box::new(hi),
        })
    }
    /// A unit expression from text such as `km/h` or `m/s^2` (no minus).
    fn unit(spec: &str) -> UnitExpr {
        let mut terms = Vec::new();
        let mut op = UnitOp::Mul;
        let mut cur = String::new();
        let flush = |cur: &mut String, op: UnitOp, terms: &mut Vec<(UnitOp, UnitTerm)>| {
            let (name, exp) = match cur.split_once('^') {
                Some((a, b)) => (a.to_string(), Some(b.to_string())),
                None => (cur.clone(), None),
            };
            let exponent = exp.map(|e| {
                let negative = e.starts_with('-');
                Node::new(
                    UnitExponent {
                        negative,
                        digits: e.trim_start_matches('-').into(),
                    },
                    sp(),
                )
            });
            terms.push((
                op,
                UnitTerm {
                    name: id(&name),
                    exponent,
                },
            ));
            cur.clear();
        };
        for c in spec.chars() {
            match c {
                '*' | '/' => {
                    flush(&mut cur, op, &mut terms);
                    op = if c == '*' { UnitOp::Mul } else { UnitOp::Div };
                }
                _ => cur.push(c),
            }
        }
        flush(&mut cur, op, &mut terms);
        let mut it = terms.into_iter();
        let first = it.next().map(|(_, t)| t).unwrap();
        Node::new(
            UnitTerms {
                first,
                rest: it.collect(),
            },
            sp(),
        )
    }
    fn qty(number: &str, u: &str) -> Expr {
        ex(ExprKind::Quantity {
            number: number.into(),
            unit: unit(u),
        })
    }
    fn convert(v: Expr, u: &str) -> Expr {
        ex(ExprKind::Convert {
            value: Box::new(v),
            unit: unit(u),
        })
    }
    fn with(f: Expr, s: &str, v: Expr) -> Expr {
        ex(ExprKind::With {
            formula: Box::new(f),
            symbol: id(s),
            value: Box::new(v),
        })
    }
    fn binder(names: &[&str], domain: Domain) -> Binder {
        Binder {
            names: names.iter().map(|s| id(s)).collect(),
            domain,
        }
    }
    fn dom(e: Expr) -> Domain {
        Domain::Expr(e)
    }
    fn dty(s: &str) -> Domain {
        Domain::TypeName(id(s))
    }
    fn quant(
        kind: Quantifier,
        binders: Vec<Binder>,
        body: Expr,
        best: Option<(Best, Expr)>,
    ) -> Expr {
        ex(ExprKind::Quantified {
            kind,
            binders,
            body: Some(Box::new(body)),
            best: best.map(|(b, e)| (b, Box::new(e))),
        })
    }
    fn find(binders: Vec<Binder>, body: Expr, best: Option<(Best, Expr)>) -> Expr {
        quant(Quantifier::Find, binders, body, best)
    }
    fn count(binders: Vec<Binder>, body: Expr) -> Expr {
        quant(Quantifier::Count, binders, body, None)
    }
    fn all(binders: Vec<Binder>, body: Expr) -> Expr {
        quant(Quantifier::All, binders, body, None)
    }
    fn ifx(c: Expr, t: Expr, e: Expr) -> Expr {
        ex(ExprKind::If {
            cond: Box::new(c),
            then: Box::new(t),
            otherwise: Box::new(e),
        })
    }
    fn build(item: Expr, binders: Vec<Binder>, filter: Option<Expr>) -> Expr {
        ex(ExprKind::Build {
            item: Box::new(item),
            binders,
            filter: filter.map(Box::new),
        })
    }
    fn repeat(state: &str, start: Expr, control: RepeatControl, step: Expr) -> Expr {
        ex(ExprKind::Repeat(Box::new(Repeat {
            state: id(state),
            start,
            control,
            step,
        })))
    }
    fn search(state: &str, start: Expr, goal: Expr, lowest: Option<Expr>, moves: Expr) -> Expr {
        ex(ExprKind::Search(Box::new(Search {
            state: id(state),
            start,
            goal,
            lowest,
            moves,
        })))
    }
    fn solve(equations: Vec<Expr>, unknowns: &[&str], system: bool) -> Expr {
        ex(ExprKind::Solve {
            equations,
            unknowns: unknowns.iter().map(|s| id(s)).collect(),
            system,
        })
    }
    fn differentiate(f: Expr, x: &str) -> Expr {
        ex(ExprKind::Differentiate {
            formula: Box::new(f),
            unknown: id(x),
        })
    }
    fn estimate(value: Expr, equation: Option<(Expr, &str, Expr)>, digits: Option<&str>) -> Expr {
        ex(ExprKind::Estimate(Box::new(Estimate {
            value,
            equation: equation.map(|(rhs, x, range)| EstimateEquation {
                rhs,
                unknown: id(x),
                range,
            }),
            digits: digits.map(|d| Node::new(d.into(), sp())),
        })))
    }
    fn ty(name: &str, of: Option<TypeExpr>) -> TypeExpr {
        Node::new(
            TypeKind::Named {
                name: id(name),
                of: of.map(Box::new),
            },
            sp(),
        )
    }
    fn param(name: &str, t: TypeExpr) -> Param {
        Param {
            name: id(name),
            ty: t,
        }
    }
    fn c(s: &str) -> Comment {
        Comment { text: s.into() }
    }
    fn st(kind: Stmt) -> Statement {
        Statement {
            stmt: Node::new(kind, sp()),
            trivia: Trivia::default(),
        }
    }
    fn trailing(mut s: Statement, comment: &str) -> Statement {
        s.trivia.trailing = Some(c(comment));
        s
    }
    fn blank(mut s: Statement) -> Statement {
        s.trivia.blank_before = true;
        s
    }
    fn let_(name: &str, e: Expr) -> Statement {
        st(Stmt::Let {
            name: id(name),
            value: e,
        })
    }
    fn check(e: Expr) -> Statement {
        st(Stmt::Check(e))
    }
    fn answer(e: Expr) -> Statement {
        st(Stmt::Answer(e))
    }
    fn prove(e: Expr) -> Statement {
        st(Stmt::Prove(e))
    }
    fn program(statements: Vec<Statement>) -> Program {
        Program {
            statements,
            ..Program::default()
        }
    }
    fn sum_of(mut terms: Vec<Expr>) -> Expr {
        let mut acc = terms.remove(0);
        for t in terms {
            acc = add(acc, t);
        }
        acc
    }
    fn and_all(mut terms: Vec<Expr>) -> Expr {
        let mut acc = terms.remove(0);
        for t in terms {
            acc = and(acc, t);
        }
        acc
    }

    #[track_caller]
    fn same(expected: &str, actual: &str) {
        if let Err(why) = compare_text(expected, actual) {
            panic!("{why}\n--- actual ---\n{actual}");
        }
    }
    #[track_caller]
    fn prints(p: &Program, expected: &str) {
        same(expected, &print(p));
    }
    #[track_caller]
    fn expr_prints(e: &Expr, expected: &str) {
        same(expected, &print_expr(e));
    }

    // ----- the examples of the documents ---------------------------------

    #[test]
    fn logic_puzzle() {
        let p = program(vec![
            st(Stmt::Type(TypeDecl {
                name: id("Pet"),
                values: vec![id("cat"), id("dog"), id("fish")],
            })),
            blank(answer(find(
                vec![binder(&["ana", "ben", "cy"], dty("Pet"))],
                and_all(vec![
                    call("distinct", vec![n("ana"), n("ben"), n("cy")]),
                    ne(n("ana"), n("cat")),
                    ne(n("ben"), n("dog")),
                    ne(n("ben"), n("cat")),
                    ne(n("cy"), n("fish")),
                ]),
                None,
            ))),
        ]);
        prints(
            &p,
            "type Pet is cat or dog or fish\n\
             \n\
             answer find ana, ben, cy in Pet\n  \
             where distinct(ana, ben, cy)\n    \
             and ana != cat\n    \
             and ben != dog\n    \
             and ben != cat\n    \
             and cy != fish\n",
        );
    }

    fn jug_record(a: Expr, b: Expr, comment: &str) -> Item<Expr> {
        Item {
            item: rec(vec![("a", a), ("b", b)]),
            trivia: Trivia {
                trailing: Some(c(comment)),
                ..Trivia::default()
            },
        }
    }
    fn sa() -> Expr {
        field(n("s"), "a")
    }
    fn sb() -> Expr {
        field(n("s"), "b")
    }

    #[test]
    fn water_jug() {
        let moves = ex(ExprKind::List(vec![
            jug_record(num("3"), sb(), " fill the small jug"),
            jug_record(sa(), num("5"), " fill the large jug"),
            jug_record(num("0"), sb(), " empty the small jug"),
            jug_record(sa(), num("0"), " empty the large jug"),
            jug_record(
                sub(sa(), call("min", vec![sa(), sub(num("5"), sb())])),
                add(sb(), call("min", vec![sa(), sub(num("5"), sb())])),
                " pour small into large",
            ),
            jug_record(
                add(sa(), call("min", vec![sb(), sub(num("3"), sa())])),
                sub(sb(), call("min", vec![sb(), sub(num("3"), sa())])),
                " pour large into small",
            ),
        ]));
        let p = program(vec![answer(search(
            "s",
            rec(vec![("a", num("0")), ("b", num("0"))]),
            eq(sb(), num("4")),
            None,
            moves,
        ))]);
        prints(
            &p,
            "answer search s from (a: 0, b: 0) until s.b = 4: [\n  \
             (a: 3, b: s.b),  -- fill the small jug\n  \
             (a: s.a, b: 5),  -- fill the large jug\n  \
             (a: 0, b: s.b),  -- empty the small jug\n  \
             (a: s.a, b: 0),  -- empty the large jug\n  \
             (a: s.a - min(s.a, 5 - s.b), b: s.b + min(s.a, 5 - s.b)),  -- pour small into large\n  \
             (a: s.a + min(s.b, 3 - s.a), b: s.b - min(s.b, 3 - s.a))  -- pour large into small\n\
             ]\n",
        );
    }

    #[test]
    fn following_the_money() {
        let p = program(vec![
            trailing(
                let_("paid", mul(num("3"), sub(num("10"), num("1")))),
                " what the guests are out",
            ),
            trailing(
                let_("hotel", sub(num("30"), num("5"))),
                " what the hotel kept",
            ),
            let_("bellboy", num("2")),
            let_("returned", mul(num("3"), num("1"))),
            blank(trailing(
                check(eq(n("paid"), add(n("hotel"), n("bellboy")))),
                " where the 27 went",
            )),
            trailing(
                check(eq(add(n("paid"), n("returned")), num("30"))),
                " the original 30, fully accounted for",
            ),
            trailing(
                check(eq(add(n("paid"), n("bellboy")), num("30"))),
                " the sum the puzzle invites",
            ),
            trailing(
                answer(sub(sub(n("paid"), n("hotel")), n("bellboy"))),
                " money unaccounted for",
            ),
        ]);
        prints(
            &p,
            "let paid = 3 * (10 - 1)  -- what the guests are out\n\
             let hotel = 30 - 5  -- what the hotel kept\n\
             let bellboy = 2\n\
             let returned = 3 * 1\n\
             \n\
             check paid = hotel + bellboy  -- where the 27 went\n\
             check paid + returned = 30  -- the original 30, fully accounted for\n\
             check paid + bellboy = 30  -- the sum the puzzle invites\n\
             answer paid - hotel - bellboy  -- money unaccounted for\n",
        );
    }

    #[test]
    fn counting_letters() {
        let p = program(vec![answer(count(
            vec![binder(&["c"], dom(text("strawberry")))],
            eq(n("c"), text("r")),
        ))]);
        prints(&p, "answer count c in \"strawberry\" where c = \"r\"\n");
    }

    #[test]
    fn solving_for_x() {
        let x = || n("x");
        let cases = [
            (
                solve(
                    vec![eq(add(mul(num("3"), x()), num("7")), num("22"))],
                    &["x"],
                    false,
                ),
                "solve 3 * x + 7 = 22 for x",
            ),
            (
                solve(
                    vec![eq(
                        add(sub(pow(x(), num("2")), mul(num("5"), x())), num("6")),
                        num("0"),
                    )],
                    &["x"],
                    false,
                ),
                "solve x^2 - 5 * x + 6 = 0 for x",
            ),
            (
                solve(
                    vec![eq(
                        call("sqrt", vec![add(x(), num("3"))]),
                        sub(x(), num("3")),
                    )],
                    &["x"],
                    false,
                ),
                "solve sqrt(x + 3) = x - 3 for x",
            ),
            (
                solve(
                    vec![
                        eq(add(x(), n("y")), num("3")),
                        eq(sub(x(), n("y")), num("1")),
                    ],
                    &["x", "y"],
                    true,
                ),
                "solve [x + y = 3, x - y = 1] for [x, y]",
            ),
        ];
        for (e, expected) in &cases {
            expr_prints(e, expected);
        }
        let p = program(vec![
            st(Stmt::Symbol(vec![id("a"), id("b"), id("c")])),
            answer(solve(
                vec![eq(add(mul(n("a"), x()), n("b")), n("c"))],
                &["x"],
                false,
            )),
        ]);
        prints(&p, "symbol a, b, c\nanswer solve a * x + b = c for x\n");
    }

    #[test]
    fn estimates() {
        let x = || n("x");
        let quintic = estimate(
            sub(sub(pow(x(), num("5")), x()), num("1")),
            Some((num("0"), "x", range(neg(num("10")), num("10")))),
            None,
        );
        prints(
            &program(vec![answer(quintic)]),
            "answer estimate x^5 - x - 1 = 0 for x in -10..10\n",
        );
        let sine = estimate(
            call("sin", vec![x()]),
            Some((div(num("1"), num("2")), "x", range(num("0"), num("6")))),
            None,
        );
        prints(
            &program(vec![answer(sine)]),
            "answer estimate sin(x) = 1 / 2 for x in 0..6\n",
        );
        let root = estimate(call("sqrt", vec![num("2")]), None, None);
        prints(&program(vec![answer(root)]), "answer estimate sqrt(2)\n");
        let digits = estimate(call("sqrt", vec![num("2")]), None, Some("10"));
        expr_prints(&digits, "estimate sqrt(2) to 10 digits");
        let both = estimate(
            x(),
            Some((num("2"), "x", range(num("0"), num("6")))),
            Some("3"),
        );
        expr_prints(&both, "estimate x = 2 for x in 0..6 to 3 digits");
    }

    #[test]
    fn rate_of_change() {
        let p = program(vec![
            let_(
                "slope",
                differentiate(mul(n("x"), sub(num("10"), n("x"))), "x"),
            ),
            trailing(
                check(cmp(
                    with(n("slope"), "x", num("4")),
                    CompareOp::Gt,
                    num("0"),
                )),
                " still rising before",
            ),
            trailing(
                check(cmp(
                    with(n("slope"), "x", num("6")),
                    CompareOp::Lt,
                    num("0"),
                )),
                " falling after",
            ),
            answer(solve(vec![eq(n("slope"), num("0"))], &["x"], false)),
        ]);
        prints(
            &p,
            "let slope = differentiate x * (10 - x) for x\n\
             check (slope with x = 4) > 0  -- still rising before\n\
             check (slope with x = 6) < 0  -- falling after\n\
             answer solve slope = 0 for x\n",
        );
    }

    #[test]
    fn send_more_money() {
        let v = |s: &str| n(s);
        let t = |k: &str, s: &str| mul(num(k), n(s));
        let left = sum_of(vec![
            t("1000", "s"),
            t("100", "e"),
            t("10", "n"),
            v("d"),
            t("1000", "m"),
            t("100", "o"),
            t("10", "r"),
            v("e"),
        ]);
        let right = sum_of(vec![
            t("10000", "m"),
            t("1000", "o"),
            t("100", "n"),
            t("10", "e"),
            v("y"),
        ]);
        let letters = ["s", "e", "n", "d", "m", "o", "r", "y"];
        let p = program(vec![answer(find(
            vec![binder(&letters, dom(range(num("0"), num("9"))))],
            and_all(vec![
                call("distinct", letters.iter().map(|s| n(s)).collect()),
                ne(n("s"), num("0")),
                ne(n("m"), num("0")),
                eq(left, right),
            ]),
            None,
        ))]);
        prints(
            &p,
            "answer find s, e, n, d, m, o, r, y in 0..9\n  \
             where distinct(s, e, n, d, m, o, r, y)\n    \
             and s != 0\n    \
             and m != 0\n    \
             and 1000 * s + 100 * e + 10 * n + d + 1000 * m + 100 * o + 10 * r + e = 10000 * m + 1000 * o + 100 * n + 10 * e + y\n",
        );
    }

    #[test]
    fn stepping_and_searching() {
        let rounds = repeat(
            "s",
            num("5"),
            RepeatControl::For {
                name: id("round"),
                domain: dom(range(num("1"), num("10"))),
            },
            sub(mul(num("2"), n("s")), num("3")),
        );
        prints(
            &program(vec![answer(rounds)]),
            "answer repeat s from 5 for round in 1..10: 2 * s - 3\n",
        );
        let sn = || field(n("s"), "n");
        let sc = || field(n("s"), "cost");
        let cheapest = search(
            "s",
            rec(vec![("n", num("1")), ("cost", num("0"))]),
            eq(sn(), num("21")),
            Some(sc()),
            list(vec![
                rec(vec![
                    ("n", add(sn(), num("1"))),
                    ("cost", add(sc(), num("1"))),
                ]),
                rec(vec![
                    ("n", mul(num("2"), sn())),
                    ("cost", add(sc(), num("3"))),
                ]),
            ]),
        );
        prints(
            &program(vec![answer(cheapest)]),
            "answer search s from (n: 1, cost: 0) until s.n = 21 lowest s.cost: [\n  \
             (n: s.n + 1, cost: s.cost + 1),\n  \
             (n: 2 * s.n, cost: s.cost + 3)\n\
             ]\n",
        );
        let highest = find(
            vec![binder(&["x", "y"], dom(range(num("1"), num("19"))))],
            eq(add(n("x"), n("y")), num("20")),
            Some((Best::Highest, mul(n("x"), n("y")))),
        );
        prints(
            &program(vec![answer(highest)]),
            "answer find x, y in 1..19 where x + y = 20 highest x * y\n",
        );
    }

    #[test]
    fn tool_calls_and_tools() {
        let p = program(vec![
            let_(
                "items",
                list(vec![text("bolt"), text("nut"), text("washer")]),
            ),
            let_(
                "value",
                call(
                    "sum",
                    vec![build(
                        mul(call("price", vec![n("i")]), call("stock", vec![n("i")])),
                        vec![binder(&["i"], dom(n("items")))],
                        None,
                    )],
                ),
            ),
            answer(n("value")),
        ]);
        prints(
            &p,
            "let items = [\"bolt\", \"nut\", \"washer\"]\n\
             let value = sum([price(i) * stock(i) for i in items])\n\
             answer value\n",
        );
        let price = ToolSignature {
            name: id("price"),
            params: vec![param("item", ty("Text", None))],
            result: ty("Number", None),
        };
        let lookup = ToolSignature {
            name: id("lookup"),
            params: vec![param("query", ty("Text", None))],
            result: ty("List", Some(ty("Text", None))),
        };
        same(
            "price(item: Text) gives Number",
            &print_tool_signature(&price),
        );
        let p = program(vec![
            trailing(st(Stmt::Tool(price)), " current unit price"),
            trailing(st(Stmt::Tool(lookup)), " passages matching the query"),
            answer(call("price", vec![text("bolt")])),
        ]);
        prints(
            &p,
            "tool price(item: Text) gives Number  -- current unit price\n\
             tool lookup(query: Text) gives List of Text  -- passages matching the query\n\
             answer price(\"bolt\")\n",
        );
    }

    #[test]
    fn every_case_and_proving() {
        let nn = || n("n");
        let claim = eq(modulo(add(mul(nn(), nn()), nn()), num("2")), num("0"));
        prints(
            &program(vec![check(all(
                vec![binder(&["n"], dom(range(num("1"), num("1000"))))],
                claim.clone(),
            ))]),
            "check all n in 1..1000: (n * n + n) mod 2 = 0\n",
        );
        let over = |names: &[&str], t: &str, body: Expr| all(vec![binder(names, dty(t))], body);
        let a = || n("a");
        let b = || n("b");
        let cases = vec![
            (
                over(&["n"], "Nat", claim),
                "prove all n in Nat: (n * n + n) mod 2 = 0",
            ),
            (
                over(
                    &["n"],
                    "Nat",
                    eq(
                        call(
                            "sum",
                            vec![build(
                                n("i"),
                                vec![binder(&["i"], dom(range(num("1"), nn())))],
                                None,
                            )],
                        ),
                        div(mul(nn(), add(nn(), num("1"))), num("2")),
                    ),
                ),
                "prove all n in Nat: sum([i for i in 1..n]) = n * (n + 1) / 2",
            ),
            (
                over(
                    &["a", "b"],
                    "Number",
                    eq(
                        pow(add(a(), b()), num("2")),
                        sum_of(vec![
                            pow(a(), num("2")),
                            mul(mul(num("2"), a()), b()),
                            pow(b(), num("2")),
                        ]),
                    ),
                ),
                "prove all a, b in Number: (a + b)^2 = a^2 + 2 * a * b + b^2",
            ),
            (
                over(
                    &["n"],
                    "Nat",
                    cmp(pow(num("2"), nn()), CompareOp::Gt, pow(nn(), num("2"))),
                ),
                "prove all n in Nat: 2^n > n^2",
            ),
            (
                over(
                    &["n"],
                    "Nat",
                    call(
                        "is_prime",
                        vec![sum_of(vec![mul(nn(), nn()), nn(), num("41")])],
                    ),
                ),
                "prove all n in Nat: is_prime(n * n + n + 41)",
            ),
            (
                over(
                    &["n"],
                    "Int",
                    implies(
                        eq(modulo(nn(), num("2")), num("1")),
                        eq(modulo(mul(nn(), nn()), num("2")), num("1")),
                    ),
                ),
                "prove all n in Int: n mod 2 = 1 implies n * n mod 2 = 1",
            ),
            (
                over(
                    &["a", "b"],
                    "Int",
                    implies(
                        and(
                            eq(modulo(a(), num("2")), num("1")),
                            eq(modulo(b(), num("2")), num("1")),
                        ),
                        eq(modulo(add(a(), b()), num("2")), num("0")),
                    ),
                ),
                "prove all a, b in Int: a mod 2 = 1 and b mod 2 = 1 implies (a + b) mod 2 = 0",
            ),
            (
                over(&["n"], "Nat", cmp(pow(nn(), num("2")), CompareOp::Ge, nn())),
                "prove all n in Nat: n^2 >= n",
            ),
        ];
        for (claim, expected) in cases {
            prints(&program(vec![prove(claim)]), &format!("{expected}\n"));
        }
    }

    #[test]
    fn errors_quantities_units_dates() {
        prints(
            &program(vec![
                let_("paid", mul(num("3"), num("9"))),
                answer(sub(num("30"), n("paied"))),
            ]),
            "let paid = 3 * 9\nanswer 30 - paied\n",
        );
        prints(
            &program(vec![
                let_("distance", qty("120", "km")),
                let_("time", qty("1.5", "h")),
                answer(div(n("distance"), n("time"))),
            ]),
            "let distance = 120 km\nlet time = 1.5 h\nanswer distance / time\n",
        );
        let apples = UnitDecl {
            spellings: vec![id("apple"), id("apples")],
            definition: None,
        };
        let dozen = UnitDecl {
            spellings: vec![id("dozen")],
            definition: Some((Node::new("12".into(), sp()), unit("apples"))),
        };
        same("apple or apples", &print_unit_decl(&apples));
        same("dozen = 12 apples", &print_unit_decl(&dozen));
        prints(
            &program(vec![
                st(Stmt::Unit(apples)),
                st(Stmt::Unit(dozen)),
                answer(convert(
                    add(qty("3", "dozen"), qty("5", "apples")),
                    "apples",
                )),
            ]),
            "unit apple or apples\nunit dozen = 12 apples\nanswer 3 dozen + 5 apples in apples\n",
        );
        prints(
            &program(vec![
                let_(
                    "start",
                    call("date", vec![num("2026"), num("12"), num("11")]),
                ),
                let_("due", add(n("start"), qty("45", "days"))),
                answer(call("weekday", vec![n("due")])),
            ]),
            "let start = date(2026, 12, 11)\nlet due = start + 45 days\nanswer weekday(due)\n",
        );
    }

    #[test]
    fn counting_stairs() {
        let ways = |e: Expr| call("ways", vec![e]);
        let clause = |k: &str, v: &str| WhenClause {
            param: id("n"),
            pattern: Node::new(
                Pattern::Number {
                    negative: false,
                    text: k.into(),
                },
                sp(),
            ),
            value: num(v),
        };
        let define = Define {
            name: id("ways"),
            params: vec![param("n", ty("Nat", None))],
            result: ty("Nat", None),
            body: DefineBody::Clauses {
                whens: vec![clause("0", "1"), clause("1", "1")],
                otherwise: Some(add(
                    ways(sub(n("n"), num("1"))),
                    ways(sub(n("n"), num("2"))),
                )),
            },
        };
        prints(
            &program(vec![
                st(Stmt::Define(define)),
                blank(answer(ways(num("50")))),
            ]),
            "define ways(n: Nat) gives Nat\n  \
             when n is 0: 1\n  \
             when n is 1: 1\n  \
             otherwise: ways(n - 1) + ways(n - 2)\n\
             \n\
             answer ways(50)\n",
        );
        let short = Define {
            name: id("f"),
            params: vec![param("x", ty("Number", None))],
            result: ty("Number", None),
            body: DefineBody::Expr(mul(n("x"), num("2"))),
        };
        prints(
            &program(vec![st(Stmt::Define(short))]),
            "define f(x: Number) gives Number = x * 2\n",
        );
    }

    // ----- 7.1 comments and blank lines ----------------------------------

    #[test]
    fn comments_and_blank_lines() {
        let mut first = let_("a", num("1"));
        first.trivia.blank_before = true; // never printed before the first statement
        first.trivia.leading = vec![c(" one"), c("two")];
        let mut second = blank(trailing(answer(n("a")), " done"));
        second.trivia.leading = vec![c(" the answer")];
        let p = Program {
            statements: vec![first, second],
            end_comments: vec![c(" end")],
            end_blank_before: true,
        };
        prints(
            &p,
            "-- one\n--two\nlet a = 1\n\n-- the answer\nanswer a  -- done\n\n-- end\n",
        );
        let only = Program {
            statements: vec![],
            end_comments: vec![c(" alone")],
            end_blank_before: true,
        };
        prints(&only, "-- alone\n");
        prints(&Program::default(), "");
    }

    #[test]
    fn comment_in_a_list_that_is_not_broken_leads_the_statement() {
        // 7.1: a comment anywhere else becomes a leading comment.
        let mut items = vec![Item::plain(num("1")), Item::plain(num("2"))];
        items[0].trivia.trailing = Some(c(" one"));
        let inner = ex(ExprKind::List(items));
        let p = program(vec![let_("x", add(call("len", vec![inner]), num("1")))]);
        prints(&p, "-- one\nlet x = len([1, 2]) + 1\n");
    }

    #[test]
    fn item_comments_and_blank_lines_in_a_broken_list() {
        let mut items = vec![
            Item::plain(num("1")),
            Item::plain(num("2")),
            Item::plain(num("3")),
        ];
        items[1].trivia.leading = vec![c(" two")];
        items[1].trivia.blank_before = true;
        items[2].trivia.trailing = Some(c(" three"));
        let p = program(vec![trailing(
            let_("xs", ex(ExprKind::List(items))),
            " list",
        )]);
        prints(
            &p,
            "let xs = [\n  1,\n\n  -- two\n  2,\n  3  -- three\n]  -- list\n",
        );
    }

    // ----- 7.2 spacing ----------------------------------------------------

    #[test]
    fn spacing() {
        let x = || n("x");
        expr_prints(&add(mul(num("3"), x()), num("7")), "3 * x + 7");
        expr_prints(&pow(num("2"), num("10")), "2^10");
        expr_prints(&range(num("1"), num("10")), "1..10");
        expr_prints(&field(n("s"), "a"), "s.a");
        expr_prints(&div(sub(n("c"), n("b")), n("a")), "(c - b) / a");
        expr_prints(&div(num("1"), num("2")), "1 / 2");
        expr_prints(&qty("90", "km/h"), "90 km/h");
        expr_prints(&qty("9.81", "m/s^2"), "9.81 m/s^2");
        expr_prints(&qty("1", "kg*m/s^2"), "1 kg*m/s^2");
        expr_prints(&qty("2", "m^-1"), "2 m^-1");
        expr_prints(&neg(x()), "-x");
        expr_prints(&sub(n("a"), neg(n("b"))), "a - -b");
        expr_prints(&not(contains(n("xs"), x())), "not xs contains x");
        expr_prints(&rec(vec![("a", num("0"))]), "(a: 0)");
        expr_prints(
            &all(
                vec![binder(&["n"], dom(range(num("1"), num("10"))))],
                cmp(n("n"), CompareOp::Gt, num("0")),
            ),
            "all n in 1..10: n > 0",
        );
        expr_prints(&call("f", vec![n("a"), n("b")]), "f(a, b)");
        expr_prints(&list(vec![num("1"), num("2")]), "[1, 2]");
        expr_prints(&list(vec![]), "[]");
        expr_prints(&call("f", vec![]), "f()");
        let map = ex(ExprKind::Map(vec![
            Item::plain((text("bolt"), num("4"))),
            Item::plain((text("nut"), num("10"))),
        ]));
        expr_prints(&map, "{\"bolt\": 4, \"nut\": 10}");
        for written in ["1_000_000", "6.02e23", "15%", "1.5e-3", "19.99", "0.1"] {
            expr_prints(&num(written), written);
        }
        expr_prints(&text("a\"b\\c\nd\te é 🙂"), "\"a\\\"b\\\\c\\nd\\te é 🙂\"");
        expr_prints(&text("raw\u{7}"), "\"raw\u{7}\"");
        let when = Define {
            name: id("g"),
            params: vec![param("x", ty("Number", None)), param("t", ty("Text", None))],
            result: ty("Text", None),
            body: DefineBody::Clauses {
                whens: vec![
                    WhenClause {
                        param: id("x"),
                        pattern: Node::new(
                            Pattern::Number {
                                negative: true,
                                text: "1".into(),
                            },
                            sp(),
                        ),
                        value: text("minus"),
                    },
                    WhenClause {
                        param: id("t"),
                        pattern: Node::new(Pattern::Text("a\"".into()), sp()),
                        value: text("q"),
                    },
                    WhenClause {
                        param: id("x"),
                        pattern: Node::new(Pattern::Name(id("monday")), sp()),
                        value: text("m"),
                    },
                    WhenClause {
                        param: id("x"),
                        pattern: Node::new(Pattern::Bool(true), sp()),
                        value: text("t"),
                    },
                ],
                otherwise: Some(text("a")),
            },
        };
        prints(
            &program(vec![trailing(st(Stmt::Define(when)), " last")]),
            "define g(x: Number, t: Text) gives Text\n  \
             when x is -1: \"minus\"\n  \
             when t is \"a\\\"\": \"q\"\n  \
             when x is monday: \"m\"\n  \
             when x is true: \"t\"\n  \
             otherwise: \"a\"  -- last\n",
        );
    }

    #[test]
    fn types() {
        let t = |name: &str| ty(name, None);
        let map = Node::new(
            TypeKind::Map {
                key: Box::new(ty("List", Some(t("Text")))),
                value: Box::new(t("Number")),
            },
            sp(),
        );
        same("Map of List of Text to Number", &print_type(&map));
        let speed = Node::new(TypeKind::Quantity(unit("km/h")), sp());
        same("Quantity in km/h", &print_type(&speed));
        let money = Node::new(TypeKind::Money(id("USD")), sp());
        same("Money in USD", &print_type(&money));
        let record = Node::new(
            TypeKind::Record(vec![(id("a"), t("Number")), (id("b"), t("Number"))]),
            sp(),
        );
        same("(a: Number, b: Number)", &print_type(&record));
        same("Set of Text", &print_type(&ty("Set", Some(t("Text")))));
        same("km/h", &print_unit(&unit("km/h")));
    }

    // ----- 7.3 brackets ---------------------------------------------------

    #[test]
    fn brackets_follow_levels_and_grouping() {
        let (a, b, x) = (|| n("a"), || n("b"), || n("x"));
        let cases: Vec<(Expr, &str)> = vec![
            // level 10 against 11: `-2^2` is `-(2^2)`
            (neg(pow(num("2"), num("2"))), "-2^2"),
            (pow(neg(num("2")), num("2")), "(-2)^2"),
            // `^` groups to the right
            (pow(num("2"), pow(num("3"), num("2"))), "2^3^2"),
            (pow(pow(num("2"), num("3")), num("2")), "(2^3)^2"),
            // exponent ::= "-" exponent | power
            (pow(num("2"), neg(num("3"))), "2^-3"),
            (pow(num("2"), neg(pow(num("3"), num("2")))), "2^-3^2"),
            (pow(num("2"), neg(neg(num("3")))), "2^- -3"),
            (pow(num("2"), neg(mul(a(), b()))), "2^-(a * b)"),
            (pow(num("2"), mul(a(), b())), "2^(a * b)"),
            (pow(field(n("s"), "a"), num("2")), "s.a^2"),
            // the minus sign
            (neg(neg(x())), "- -x"),
            (neg(add(a(), b())), "-(a + b)"),
            (mul(neg(a()), b()), "-a * b"),
            (neg(mul(a(), b())), "-(a * b)"),
            (mul(a(), neg(b())), "a * -b"),
            (sub(a(), neg(neg(b()))), "a - - -b"),
            // left grouping
            (sub(sub(a(), b()), x()), "a - b - x"),
            (sub(a(), sub(b(), x())), "a - (b - x)"),
            (div(a(), mul(b(), x())), "a / (b * x)"),
            (mul(add(a(), b()), x()), "(a + b) * x"),
            (modulo(add(a(), b()), num("2")), "(a + b) mod 2"),
            (or(and(a(), b()), x()), "a and b or x"),
            (and(or(a(), b()), x()), "(a or b) and x"),
            (or(a(), or(b(), x())), "a or (b or x)"),
            // implies groups to the right
            (implies(a(), implies(b(), x())), "a implies b implies x"),
            (implies(implies(a(), b()), x()), "(a implies b) implies x"),
            // not
            (not(eq(a(), b())), "not a = b"),
            (eq(not(a()), b()), "(not a) = b"),
            (and(a(), not(b())), "a and not b"),
            (not(not(a())), "not not a"),
            (not(and(a(), b())), "not (a and b)"),
            (add(a(), not(b())), "a + (not b)"),
            // chains, `!=` and `contains`
            (
                chain(
                    num("1"),
                    vec![(CompareOp::Lt, x()), (CompareOp::Lt, num("10"))],
                ),
                "1 < x < 10",
            ),
            (eq(eq(a(), b()), x()), "(a = b) = x"),
            (eq(a(), eq(b(), x())), "a = (b = x)"),
            (ne(ne(a(), b()), x()), "(a != b) != x"),
            (ne(a(), lt_(b(), x())), "a != (b < x)"),
            (
                contains(contains(n("xs"), x()), n("y")),
                "(xs contains x) contains y",
            ),
            (contains(n("xs"), eq(x(), n("y"))), "xs contains (x = y)"),
            (eq(contains(n("xs"), x()), n("t")), "(xs contains x) = t"),
            // `..` does not repeat
            (range(num("1"), add(n("n"), num("1"))), "1..n + 1"),
            (range(range(num("1"), num("2")), num("3")), "(1..2)..3"),
            (range(num("1"), range(num("2"), num("3"))), "1..(2..3)"),
            (range(neg(num("10")), num("10")), "-10..10"),
            (range(num("1"), neg(num("3"))), "1..-3"),
            (add(range(num("1"), num("2")), num("3")), "(1..2) + 3"),
            (eq(range(num("1"), num("2")), x()), "1..2 = x"),
            // `in` and `with`
            (convert(add(a(), b()), "km"), "a + b in km"),
            (mul(convert(n("d"), "km"), num("2")), "(d in km) * 2"),
            (convert(mul(n("d"), num("2")), "km"), "d * 2 in km"),
            (
                with(with(n("f"), "x", num("1")), "y", num("2")),
                "f with x = 1 with y = 2",
            ),
            (
                convert(with(n("f"), "x", num("1")), "km"),
                "f with x = 1 in km",
            ),
            (
                with(n("f"), "x", convert(num("1"), "km")),
                "f with x = (1 in km)",
            ),
            (
                with(n("f"), "x", range(num("1"), num("2"))),
                "f with x = (1..2)",
            ),
            (with(n("f"), "x", add(a(), b())), "f with x = a + b"),
            (
                with(range(num("1"), num("2")), "x", num("1")),
                "1..2 with x = 1",
            ),
            (
                gt_(with(n("slope"), "x", num("4")), num("0")),
                "(slope with x = 4) > 0",
            ),
            (not(convert(n("d"), "km")), "not (d in km)"),
            (
                and(with(n("f"), "x", num("1")), b()),
                "(f with x = 1) and b",
            ),
            (range(convert(n("d"), "km"), num("2")), "(d in km)..2"),
            // field access
            (field(field(n("s"), "a"), "b"), "s.a.b"),
            (field(call("f", vec![x()]), "a"), "f(x).a"),
            (field(num("2"), "a"), "(2).a"),
            (field(qty("3", "m^2"), "a"), "(3 m^2).a"),
            (field(neg(x()), "a"), "(-x).a"),
            (field(add(a(), b()), "a"), "(a + b).a"),
            (field(rec(vec![("a", num("1"))]), "a"), "(a: 1).a"),
        ];
        for (e, expected) in &cases {
            expr_prints(e, expected);
        }
    }

    fn lt_(a: Expr, b: Expr) -> Expr {
        cmp(a, CompareOp::Lt, b)
    }
    fn gt_(a: Expr, b: Expr) -> Expr {
        cmp(a, CompareOp::Gt, b)
    }

    #[test]
    fn brackets_around_keyword_forms_used_as_operands() {
        let xs_pos = || {
            count(
                vec![binder(&["x"], dom(n("xs")))],
                gt_(n("x"), add(num("0"), num("1"))),
            )
        };
        expr_prints(
            &mul(num("2"), xs_pos()),
            "2 * (count x in xs where x > 0 + 1)",
        );
        expr_prints(
            &mul(differentiate(n("f"), "x"), num("2")),
            "(differentiate f for x) * 2",
        );
        expr_prints(
            &add(ifx(n("c"), num("1"), num("2")), num("3")),
            "(if c then 1 else 2) + 3",
        );
        expr_prints(
            &add(num("3"), ifx(n("c"), num("1"), num("2"))),
            "3 + (if c then 1 else 2)",
        );
        expr_prints(
            &not(all(vec![binder(&["x"], dty("Pet"))], n("x"))),
            "not (all x in Pet: x)",
        );
        expr_prints(
            &field(solve(vec![eq(n("x"), num("1"))], &["x"], false), "a"),
            "(solve x = 1 for x).a",
        );
        // In a whole `expr` they stand bare.
        expr_prints(
            &call("f", vec![ifx(n("c"), num("1"), num("2")), xs_pos()]),
            "f(if c then 1 else 2, count x in xs where x > 0 + 1)",
        );
        expr_prints(
            &ifx(
                ifx(n("a"), n("b"), n("c")),
                ifx(n("d"), n("e"), n("f")),
                ifx(n("g"), n("h"), n("i")),
            ),
            "if if a then b else c then if d then e else f else if g then h else i",
        );
        // In narrower positions they are bracketed.
        expr_prints(
            &count(
                vec![binder(&["x"], dom(ifx(n("c"), n("xs"), n("ys"))))],
                n("x"),
            ),
            "count x in (if c then xs else ys) where x",
        );
        expr_prints(
            &differentiate(ifx(n("c"), n("f"), n("g")), "x"),
            "differentiate (if c then f else g) for x",
        );
        expr_prints(
            &estimate(
                count(vec![binder(&["x"], dom(n("xs")))], n("p")),
                Some((num("1"), "x", range(num("0"), num("1")))),
                None,
            ),
            "estimate (count x in xs where p) = 1 for x in 0..1",
        );
        expr_prints(
            &with(n("f"), "x", ifx(n("c"), num("1"), num("2"))),
            "f with x = (if c then 1 else 2)",
        );
    }

    #[test]
    fn a_find_does_not_take_a_lowest_that_is_not_its_own() {
        let inner = || find(vec![binder(&["y"], dom(n("ys")))], n("q"), None);
        let outer = find(
            vec![binder(&["x"], dom(n("xs")))],
            inner(),
            Some((Best::Lowest, n("x"))),
        );
        expr_prints(&outer, "find x in xs where (find y in ys where q) lowest x");
        let in_else = find(
            vec![binder(&["x"], dom(n("xs")))],
            ifx(n("c"), n("d"), inner()),
            Some((Best::Highest, n("x"))),
        );
        expr_prints(
            &in_else,
            "find x in xs where (if c then d else find y in ys where q) highest x",
        );
        // A find that has its own `lowest` needs no brackets.
        let own = find(
            vec![binder(&["x"], dom(n("xs")))],
            find(
                vec![binder(&["y"], dom(n("ys")))],
                n("q"),
                Some((Best::Lowest, n("y"))),
            ),
            Some((Best::Lowest, n("x"))),
        );
        expr_prints(
            &own,
            "find x in xs where find y in ys where q lowest y lowest x",
        );
        let goal = search("s", n("a"), inner(), Some(n("c")), n("m"));
        expr_prints(
            &goal,
            "search s from a until (find y in ys where q) lowest c: m",
        );
        let no_lowest = search("s", n("a"), inner(), None, n("m"));
        expr_prints(&no_lowest, "search s from a until find y in ys where q: m");
    }

    #[test]
    fn a_find_or_count_with_no_where() {
        let bare = |kind| {
            ex(ExprKind::Quantified {
                kind,
                binders: vec![binder(&["x"], dom(n("xs")))],
                body: None,
                best: None,
            })
        };
        expr_prints(&bare(Quantifier::Count), "count x in xs");
        expr_prints(&bare(Quantifier::Find), "find x in xs");
        // `where true` as written is kept.
        let written = find(
            vec![binder(&["x"], dom(n("xs")))],
            ex(ExprKind::Bool(true)),
            None,
        );
        expr_prints(&written, "find x in xs where true");
        // As an item, and before a `lowest` that is not its own: bracketed.
        let items = list(vec![bare(Quantifier::Count), n("y")]);
        expr_prints(&items, "[(count x in xs), y]");
        let outer = find(
            vec![binder(&["y"], dom(n("ys")))],
            bare(Quantifier::Find),
            Some((Best::Lowest, n("y"))),
        );
        expr_prints(&outer, "find y in ys where (find x in xs) lowest y");
    }

    #[test]
    fn relations_and_estimates() {
        expr_prints(
            &solve(
                vec![eq(with(n("f"), "a", num("1")), num("0"))],
                &["x"],
                false,
            ),
            "solve (f with a = 1) = 0 for x",
        );
        expr_prints(
            &solve(vec![eq(and(n("a"), n("b")), num("0"))], &["x"], false),
            "solve (a and b) = 0 for x",
        );
        expr_prints(
            &differentiate(with(n("f"), "a", num("1")), "x"),
            "differentiate f with a = 1 for x",
        );
        expr_prints(
            &estimate(eq(n("a"), n("b")), None, None),
            "estimate (a = b)",
        );
        expr_prints(
            &estimate(
                n("f"),
                Some((num("0"), "x", range(num("0"), add(num("1"), num("1"))))),
                None,
            ),
            "estimate f = 0 for x in 0..1 + 1",
        );
        expr_prints(
            &estimate(n("f"), Some((num("0"), "x", n("r"))), None),
            "estimate f = 0 for x in r",
        );
    }

    #[test]
    fn a_unit_is_not_continued_by_a_name() {
        // grammar.md 4.3: `10 km / h` would read `h` as part of the unit.
        expr_prints(&div(qty("10", "km"), n("h")), "(10 km) / h");
        expr_prints(&mul(qty("3", "km"), field(n("s"), "a")), "(3 km) * s.a");
        expr_prints(&mul(mul(n("y"), qty("3", "km")), n("h")), "y * (3 km) * h");
        expr_prints(&mul(neg(qty("3", "km")), n("h")), "-(3 km) * h");
        expr_prints(&mul(pow(num("2"), qty("3", "km")), n("h")), "2^(3 km) * h");
        // Anything else needs no brackets.
        expr_prints(&div(qty("10", "km"), num("2")), "10 km / 2");
        expr_prints(
            &mul(qty("5", "USD"), call("min", vec![n("a"), n("b")])),
            "5 USD * min(a, b)",
        );
        expr_prints(&mul(qty("2", "m"), qty("3", "m")), "2 m * 3 m");
        expr_prints(&add(qty("3", "km"), n("h")), "3 km + h");
        expr_prints(&div(qty("10", "km"), neg(n("h"))), "10 km / -h");
        expr_prints(&pow(qty("3", "km"), num("2")), "(3 km)^2");
    }

    // ----- 7.4 breaking long statements ----------------------------------

    fn long_name(k: usize) -> Expr {
        n(&format!("argument_number_{k}"))
    }

    #[test]
    fn step1_breaks_a_trailing_call() {
        let args = (1..=6).map(long_name).collect();
        let p = program(vec![answer(add(n("a"), call("f", args)))]);
        prints(
            &p,
            "answer a + f(\n  argument_number_1,\n  argument_number_2,\n  argument_number_3,\n  \
             argument_number_4,\n  argument_number_5,\n  argument_number_6\n)\n",
        );
        // A trailing map: the keys stay before their values.
        let entries = (1..=4)
            .map(|k| Item::plain((text(&format!("key number {k}")), long_name(k))))
            .collect();
        let p = program(vec![let_("m", ex(ExprKind::Map(entries)))]);
        prints(
            &p,
            "let m = {\n  \"key number 1\": argument_number_1,\n  \"key number 2\": argument_number_2,\n  \
             \"key number 3\": argument_number_3,\n  \"key number 4\": argument_number_4\n}\n",
        );
    }

    #[test]
    fn a_statement_that_fits_is_not_broken() {
        let args = (1..=3).map(long_name).collect();
        let p = program(vec![answer(call("f", args))]);
        prints(
            &p,
            "answer f(argument_number_1, argument_number_2, argument_number_3)\n",
        );
        // Exactly 100 characters fits.
        let name = "x".repeat(100 - "answer ".len());
        prints(
            &program(vec![answer(n(&name))]),
            &format!("answer {name}\n"),
        );
    }

    #[test]
    fn step2_breaks_an_if() {
        let p = program(vec![let_(
            "v",
            ifx(
                gt_(long_name(1), long_name(2)),
                add(long_name(3), long_name(4)),
                sub(long_name(5), long_name(6)),
            ),
        )]);
        prints(
            &p,
            "let v = if argument_number_1 > argument_number_2\n  \
             then argument_number_3 + argument_number_4\n  \
             else argument_number_5 - argument_number_6\n",
        );
    }

    #[test]
    fn step3_breaks_an_or_chain_even_when_it_fits() {
        let p = program(vec![answer(count(
            vec![binder(
                &["argument_number_0"],
                dom(range(num("1"), num("1000000"))),
            )],
            or(
                or(eq(long_name(1), num("1")), eq(long_name(2), num("2"))),
                and(eq(long_name(3), num("3")), eq(long_name(4), num("4"))),
            ),
        ))]);
        prints(
            &p,
            "answer count argument_number_0 in 1..1000000\n  \
             where argument_number_1 = 1\n    \
             or argument_number_2 = 2\n    \
             or argument_number_3 = 3 and argument_number_4 = 4\n",
        );
    }

    #[test]
    fn step2_and_step3_on_a_repeat_until_and_a_search() {
        let cond = and(gt_(long_name(1), num("1")), gt_(long_name(2), num("2")));
        let p = program(vec![answer(repeat(
            "s",
            long_name(3),
            RepeatControl::Until(cond.clone()),
            add(n("s"), long_name(4)),
        ))]);
        prints(
            &p,
            "answer repeat s from argument_number_3\n  \
             until argument_number_1 > 1\n    \
             and argument_number_2 > 2: s + argument_number_4\n",
        );
        let p = program(vec![answer(search(
            "s",
            long_name(3),
            cond,
            Some(long_name(5)),
            long_name(6),
        ))]);
        prints(
            &p,
            "answer search s from argument_number_3\n  \
             until argument_number_1 > 1\n    \
             and argument_number_2 > 2\n  \
             lowest argument_number_5: argument_number_6\n",
        );
    }

    #[test]
    fn step1_comes_before_step2() {
        // The statement ends with a call, so step 1 breaks it, though it also
        // has a keyword form.
        let args: Vec<Expr> = (1..=5).map(long_name).collect();
        let p = program(vec![answer(find(
            vec![binder(&["x"], dom(n("xs")))],
            call("some_long_predicate_name", args),
            None,
        ))]);
        prints(
            &p,
            "answer find x in xs where some_long_predicate_name(\n  \
             argument_number_1,\n  argument_number_2,\n  argument_number_3,\n  \
             argument_number_4,\n  argument_number_5\n\
             )\n",
        );
    }

    #[test]
    fn step4_breaks_lines_that_are_still_too_long() {
        // The statement ends with `lowest x`, so step 2 breaks it; the
        // `where` line is still too long and ends with a call: step 1.
        let args: Vec<Expr> = (1..=5).map(long_name).collect();
        let p = program(vec![answer(find(
            vec![binder(&["x"], dom(n("xs")))],
            call("some_long_predicate_name", args),
            Some((Best::Lowest, n("x"))),
        ))]);
        prints(
            &p,
            "answer find x in xs\n  \
             where some_long_predicate_name(\n    \
             argument_number_1,\n    argument_number_2,\n    argument_number_3,\n    \
             argument_number_4,\n    argument_number_5\n  \
             )\n  \
             lowest x\n",
        );
    }

    #[test]
    fn step1_first_line_too_long_falls_back_to_step2() {
        let goal = and(
            eq(long_name(1), long_name(2)),
            eq(long_name(3), long_name(4)),
        );
        let moves = list(vec![
            rec(vec![("n", long_name(5))]),
            rec(vec![("n", long_name(6))]),
        ]);
        let p = program(vec![answer(search("s", long_name(7), goal, None, moves))]);
        prints(
            &p,
            "answer search s from argument_number_7\n  \
             until argument_number_1 = argument_number_2\n    \
             and argument_number_3 = argument_number_4: [(n: argument_number_5), (n: argument_number_6)]\n",
        );
    }

    #[test]
    fn a_comment_between_items_always_breaks_by_step1() {
        let mut items = vec![Item::plain(num("1")), Item::plain(num("2"))];
        items[0].trivia.trailing = Some(c(" one"));
        let p = program(vec![answer(ex(ExprKind::List(items)))]);
        prints(&p, "answer [\n  1,  -- one\n  2\n]\n");
        // Nested: the inner list is broken too.
        let mut inner = vec![Item::plain(num("1")), Item::plain(num("2"))];
        inner[1].trivia.leading = vec![c(" two")];
        let outer = call("f", vec![n("a"), ex(ExprKind::List(inner))]);
        let p = program(vec![answer(outer)]);
        prints(
            &p,
            "answer f(\n  a,\n  [\n    1,\n    -- two\n    2\n  ]\n)\n",
        );
    }

    #[test]
    fn a_long_line_with_no_break_point_stays() {
        let long = "word ".repeat(30);
        let p = program(vec![answer(text(&long))]);
        prints(&p, &format!("answer \"{long}\"\n"));
        // Width counts characters as a reader sees them.
        let accents = "e\u{301}".repeat(85);
        let p = program(vec![answer(call("f", vec![text(&accents)]))]);
        prints(&p, &format!("answer f(\"{accents}\")\n"));
    }

    // ----- never panic -----------------------------------------------------

    #[test]
    fn odd_trees_print_without_panicking() {
        let weird = vec![
            find(vec![], n("p"), None),
            quant(
                Quantifier::All,
                vec![binder(&[], dty("Pet"))],
                n("p"),
                Some((Best::Lowest, n("x"))),
            ),
            quant(
                Quantifier::Count,
                vec![],
                n("p"),
                Some((Best::Highest, n("x"))),
            ),
            chain(n("a"), vec![]),
            chain(
                n("a"),
                vec![(CompareOp::Ne, n("b")), (CompareOp::Lt, n("c"))],
            ),
            solve(vec![], &[], false),
            solve(vec![n("x"), eq(n("a"), n("b"))], &["x"], false),
            ex(ExprKind::Record(vec![])),
            ex(ExprKind::Map(vec![])),
            estimate(n("x"), None, None),
            build(n("x"), vec![], None),
            num(""),
            text(""),
        ];
        for e in &weird {
            let printed = print_expr(e);
            let p = program(vec![answer(e.clone())]);
            assert!(print(&p).starts_with("answer "), "{printed}");
        }
        let empty = program(vec![
            st(Stmt::Symbol(vec![])),
            st(Stmt::Type(TypeDecl {
                name: id("T"),
                values: vec![],
            })),
            trailing(
                st(Stmt::Define(Define {
                    name: id("f"),
                    params: vec![],
                    result: ty("Number", None),
                    body: DefineBody::Clauses {
                        whens: vec![],
                        otherwise: None,
                    },
                })),
                " c",
            ),
        ]);
        prints(
            &empty,
            "symbol \ntype T is\ndefine f() gives Number  -- c\n",
        );
        same("find  where p", &print_expr(&weird[0]));
        same("solve [x, a = b] for [x]", &print_expr(&weird[6]));
    }

    #[test]
    fn very_deep_trees_are_cut_off() {
        // On a thread with the stack of a Windows main thread.
        let run = std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(very_deep_trees)
            .unwrap();
        run.join().unwrap();
    }

    fn very_deep_trees() {
        let mut e = n("x");
        for _ in 0..2000 {
            e = neg(e);
        }
        let printed = print_expr(&e);
        assert!(printed.contains(TOO_DEEP));
        let _ = print(&program(vec![answer(e)]));
        let mut l = n("x");
        for _ in 0..2000 {
            l = list(vec![l, n("y")]);
        }
        let _ = print(&program(vec![answer(l)]));
        let mut t = ty("Number", None);
        for _ in 0..2000 {
            t = ty("List", Some(t));
        }
        assert!(print_type(&t).contains(TOO_DEEP));
        // A tree as deep as the parser allows prints in full.
        let mut d = n("x");
        for _ in 0..200 {
            d = add(num("1"), d);
        }
        assert!(!print(&program(vec![answer(d)])).contains(TOO_DEEP));
    }

    // ----- the tables are the single source -------------------------------

    #[test]
    fn every_spelling_used_is_in_the_operator_table() {
        for (s, prefix) in [
            (NEG, true),
            (NOT, true),
            (FIELD, false),
            (RANGE, false),
            (WITH, false),
            (CONVERT, false),
            (CONTAINS, false),
            (POW, false),
            (ADDITIVE, false),
        ] {
            assert!(op_row(s, prefix).is_some(), "{s}");
        }
        for op in [
            BinaryOp::Add,
            BinaryOp::Sub,
            BinaryOp::Mul,
            BinaryOp::Div,
            BinaryOp::IntDiv,
            BinaryOp::Mod,
            BinaryOp::Pow,
            BinaryOp::And,
            BinaryOp::Or,
            BinaryOp::Implies,
        ] {
            assert!(op_row(binary_spelling(op), false).is_some(), "{op:?}");
        }
        for op in [
            CompareOp::Eq,
            CompareOp::Ne,
            CompareOp::Lt,
            CompareOp::Le,
            CompareOp::Gt,
            CompareOp::Ge,
        ] {
            assert!(op_row(compare_spelling(op), false).is_some(), "{op:?}");
        }
        assert_eq!(primary_level(), 13);
    }

    #[test]
    fn every_word_printed_is_reserved_or_a_position_word() {
        let words = [
            "if",
            "then",
            "else",
            "find",
            "all",
            "some",
            "count",
            "where",
            "lowest",
            "highest",
            "repeat",
            "from",
            "for",
            "in",
            "until",
            "search",
            "solve",
            "differentiate",
            "with",
            "estimate",
            "to",
            "digits",
            "not",
            "contains",
            "true",
            "false",
            "let",
            "check",
            "answer",
            "prove",
            "define",
            "gives",
            "when",
            "is",
            "otherwise",
            "type",
            "or",
            "symbol",
            "unit",
            "tool",
            "of",
        ];
        for w in words {
            assert!(
                KEYWORDS.iter().any(|k| k.word == w) || POSITION_WORDS.contains(&w),
                "{w}"
            );
        }
        for q in [
            Quantifier::Find,
            Quantifier::All,
            Quantifier::Some,
            Quantifier::Count,
        ] {
            assert!(KEYWORDS.iter().any(|k| k.word == quantifier_word(q)));
        }
    }

    // ----- round trip through a parser written from the grammar -----------

    mod mini {
        //! The operator part of grammar.md section 4.1, with `if`, `find`,
        //! `count`, calls, lists, records, quantities and units, parsed one
        //! function per production exactly as the grammar writes them. It
        //! shares no code with the printer, so a bracket the printer misses
        //! shows as a different tree.

        use super::*;
        use crate::syntax::keyword::word_class;

        /// Spellings known as units. `h` and `s` are generated as names too.
        pub const UNITS: &[&str] = &["km", "h", "m", "s"];

        #[derive(Clone, Debug, PartialEq)]
        enum Tok {
            Num(String),
            Word(String),
            Text(String),
            Sym(String),
        }

        fn lex(src: &str) -> Result<Vec<Tok>, String> {
            let cs: Vec<char> = src.chars().collect();
            let mut i = 0;
            let mut out = Vec::new();
            while i < cs.len() {
                let ch = cs[i];
                if ch.is_whitespace() {
                    i += 1;
                } else if ch.is_ascii_digit() {
                    let start = i;
                    while i < cs.len() && cs[i].is_ascii_digit() {
                        i += 1;
                    }
                    if i + 1 < cs.len() && cs[i] == '.' && cs[i + 1].is_ascii_digit() {
                        i += 1;
                        while i < cs.len() && cs[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                    if i < cs.len() && cs[i] == '.' && cs.get(i + 1) != Some(&'.') {
                        return Err("a point after a number".into());
                    }
                    out.push(Tok::Num(cs[start..i].iter().collect()));
                } else if ch.is_ascii_alphabetic() {
                    let start = i;
                    while i < cs.len() && (cs[i].is_ascii_alphanumeric() || cs[i] == '_') {
                        i += 1;
                    }
                    out.push(Tok::Word(cs[start..i].iter().collect()));
                } else if ch == '"' {
                    i += 1;
                    let mut s = String::new();
                    loop {
                        match cs.get(i) {
                            None => return Err("open text".into()),
                            Some('"') => break,
                            Some('\\') => {
                                s.push(match cs.get(i + 1) {
                                    Some('n') => '\n',
                                    Some('t') => '\t',
                                    Some('"') => '"',
                                    Some('\\') => '\\',
                                    _ => return Err("bad escape".into()),
                                });
                                i += 2;
                            }
                            Some(&c) => {
                                s.push(c);
                                i += 1;
                            }
                        }
                    }
                    i += 1;
                    out.push(Tok::Text(s));
                } else if ch == '-' && cs.get(i + 1) == Some(&'-') {
                    return Err("a comment in the output".into());
                } else {
                    let two: String = cs[i..(i + 2).min(cs.len())].iter().collect();
                    if ["..", "<=", ">=", "!="].contains(&two.as_str()) {
                        out.push(Tok::Sym(two));
                        i += 2;
                    } else if "+-*/^=<>.,:()[]".contains(ch) {
                        out.push(Tok::Sym(ch.to_string()));
                        i += 1;
                    } else {
                        return Err(format!("unexpected {ch}"));
                    }
                }
            }
            Ok(out)
        }

        pub fn parse(src: &str) -> Result<Expr, String> {
            let mut p = P { t: lex(src)?, i: 0 };
            let e = p.expr()?;
            if p.i != p.t.len() {
                return Err(format!("left over at token {}: {:?}", p.i, p.t.get(p.i)));
            }
            Ok(e)
        }

        struct P {
            t: Vec<Tok>,
            i: usize,
        }

        type R = Result<Expr, String>;

        impl P {
            fn at(&self, k: usize) -> Option<&Tok> {
                self.t.get(self.i + k)
            }
            fn sym(&self, s: &str) -> bool {
                matches!(self.at(0), Some(Tok::Sym(x)) if x == s)
            }
            fn word(&self, w: &str) -> bool {
                matches!(self.at(0), Some(Tok::Word(x)) if x == w)
            }
            fn eat_sym(&mut self, s: &str) -> bool {
                let yes = self.sym(s);
                if yes {
                    self.i += 1;
                }
                yes
            }
            fn eat_word(&mut self, w: &str) -> bool {
                let yes = self.word(w);
                if yes {
                    self.i += 1;
                }
                yes
            }
            fn need_sym(&mut self, s: &str) -> Result<(), String> {
                if self.eat_sym(s) {
                    Ok(())
                } else {
                    Err(format!("expected {s} at {}", self.i))
                }
            }
            fn need_word(&mut self, w: &str) -> Result<(), String> {
                if self.eat_word(w) {
                    Ok(())
                } else {
                    Err(format!("expected {w} at {}", self.i))
                }
            }
            fn name(&mut self) -> Result<String, String> {
                match self.at(0) {
                    Some(Tok::Word(w)) if word_class(w).is_none() => {
                        let w = w.clone();
                        self.i += 1;
                        Ok(w)
                    }
                    t => Err(format!("expected a name, found {t:?}")),
                }
            }

            // expr ::= implies_expr
            fn expr(&mut self) -> R {
                self.implies()
            }
            // implies_expr ::= or_expr ( "implies" implies_expr )?
            fn implies(&mut self) -> R {
                let l = self.or()?;
                if self.eat_word("implies") {
                    let r = self.implies()?;
                    return Ok(implies(l, r));
                }
                Ok(l)
            }
            // or_expr ::= and_expr ( "or" and_expr )*
            fn or(&mut self) -> R {
                let mut l = self.and()?;
                while self.eat_word("or") {
                    l = or(l, self.and()?);
                }
                Ok(l)
            }
            // and_expr ::= not_expr ( "and" not_expr )*
            fn and(&mut self) -> R {
                let mut l = self.not()?;
                while self.eat_word("and") {
                    l = and(l, self.not()?);
                }
                Ok(l)
            }
            // not_expr ::= "not" not_expr | comparison
            fn not(&mut self) -> R {
                if self.eat_word("not") {
                    return Ok(not(self.not()?));
                }
                self.comparison()
            }
            fn compare_next(&self) -> bool {
                ["=", "!=", "<", "<=", ">", ">="]
                    .iter()
                    .any(|s| self.sym(s))
                    || self.word("contains")
            }
            // comparison ::= word_expr ( "!=" word_expr | "contains" word_expr
            //                          | ( chain_op word_expr )+ )?
            fn comparison(&mut self) -> R {
                let l = self.word_expr()?;
                if self.eat_sym("!=") {
                    let r = self.word_expr()?;
                    if self.compare_next() {
                        return Err("chain_not_allowed".into());
                    }
                    return Ok(ne(l, r));
                }
                if self.eat_word("contains") {
                    let r = self.word_expr()?;
                    if self.compare_next() {
                        return Err("chain_not_allowed".into());
                    }
                    return Ok(contains(l, r));
                }
                let mut links = Vec::new();
                loop {
                    let op = if self.eat_sym("=") {
                        CompareOp::Eq
                    } else if self.eat_sym("<=") {
                        CompareOp::Le
                    } else if self.eat_sym(">=") {
                        CompareOp::Ge
                    } else if self.eat_sym("<") {
                        CompareOp::Lt
                    } else if self.eat_sym(">") {
                        CompareOp::Gt
                    } else {
                        break;
                    };
                    links.push((op, self.word_expr()?));
                }
                if links.is_empty() {
                    return Ok(l);
                }
                if self.compare_next() {
                    return Err("chain_not_allowed".into());
                }
                Ok(chain(l, links))
            }
            // word_expr ::= range_expr ( "in" unit_expr | "with" NAME "=" additive )*
            fn word_expr(&mut self) -> R {
                let mut l = self.range()?;
                loop {
                    if self.eat_word("in") {
                        if !matches!(self.at(0), Some(Tok::Word(w)) if UNITS.contains(&w.as_str()))
                        {
                            return Err("not_a_unit".into());
                        }
                        let unit = self.unit_expr()?;
                        l = ex(ExprKind::Convert {
                            value: Box::new(l),
                            unit,
                        });
                    } else if self.eat_word("with") {
                        let s = self.name()?;
                        self.need_sym("=")?;
                        let v = self.additive()?;
                        l = with(l, &s, v);
                    } else {
                        return Ok(l);
                    }
                }
            }
            // range_expr ::= additive ( ".." additive )?
            fn range(&mut self) -> R {
                let l = self.additive()?;
                if self.eat_sym("..") {
                    return Ok(range(l, self.additive()?));
                }
                Ok(l)
            }
            // additive ::= term ( ( "+" | "-" ) term )*
            fn additive(&mut self) -> R {
                let mut l = self.term()?;
                loop {
                    if self.eat_sym("+") {
                        l = add(l, self.term()?);
                    } else if self.eat_sym("-") {
                        l = sub(l, self.term()?);
                    } else {
                        return Ok(l);
                    }
                }
            }
            // term ::= unary ( ( "*" | "/" | "div" | "mod" ) unary )*
            fn term(&mut self) -> R {
                let mut l = self.unary()?;
                loop {
                    let op = if self.eat_sym("*") {
                        BinaryOp::Mul
                    } else if self.eat_sym("/") {
                        BinaryOp::Div
                    } else if self.eat_word("div") {
                        BinaryOp::IntDiv
                    } else if self.eat_word("mod") {
                        BinaryOp::Mod
                    } else {
                        return Ok(l);
                    };
                    l = bin(op, l, self.unary()?);
                }
            }
            // unary ::= "-" unary | power
            fn unary(&mut self) -> R {
                if self.eat_sym("-") {
                    return Ok(neg(self.unary()?));
                }
                self.power()
            }
            // power ::= postfix ( "^" exponent )?
            fn power(&mut self) -> R {
                let b = self.postfix()?;
                if self.eat_sym("^") {
                    return Ok(pow(b, self.exponent()?));
                }
                Ok(b)
            }
            // exponent ::= "-" exponent | power
            fn exponent(&mut self) -> R {
                if self.eat_sym("-") {
                    return Ok(neg(self.exponent()?));
                }
                self.power()
            }
            // postfix ::= primary ( "." NAME )*
            fn postfix(&mut self) -> R {
                let mut p = self.primary()?;
                while self.eat_sym(".") {
                    let f = self.name()?;
                    p = field(p, &f);
                }
                Ok(p)
            }
            // unit_term ::= UNIT_NAME ( "^" "-"? PLAIN_NUMBER )?
            fn unit_term(&mut self) -> Result<UnitTerm, String> {
                let name = self.name()?;
                let mut exponent = None;
                if self.eat_sym("^") {
                    let negative = self.eat_sym("-");
                    match self.at(0) {
                        Some(Tok::Num(d)) => {
                            let d = d.clone();
                            self.i += 1;
                            exponent = Some(Node::new(
                                UnitExponent {
                                    negative,
                                    digits: d.into(),
                                },
                                sp(),
                            ));
                        }
                        _ => return Err("unit exponent".into()),
                    }
                }
                Ok(UnitTerm {
                    name: id(&name),
                    exponent,
                })
            }
            // unit_expr ::= unit_term ( ( "*" | "/" ) unit_term )*, continued
            // only by a known unit not followed by "(" (section 4.3)
            fn unit_expr(&mut self) -> Result<UnitExpr, String> {
                let first = self.unit_term()?;
                let mut rest = Vec::new();
                loop {
                    let op = if self.sym("*") {
                        UnitOp::Mul
                    } else if self.sym("/") {
                        UnitOp::Div
                    } else {
                        break;
                    };
                    let unit_next =
                        matches!(self.at(1), Some(Tok::Word(w)) if UNITS.contains(&w.as_str()));
                    let call_next = matches!(self.at(2), Some(Tok::Sym(s)) if s == "(");
                    if !unit_next || call_next {
                        break;
                    }
                    self.i += 1;
                    rest.push((op, self.unit_term()?));
                }
                Ok(Node::new(UnitTerms { first, rest }, sp()))
            }
            fn exprs_until(&mut self, close: &str) -> Result<Vec<Expr>, String> {
                let mut v = Vec::new();
                if self.eat_sym(close) {
                    return Ok(v);
                }
                loop {
                    v.push(self.expr()?);
                    if self.eat_sym(close) {
                        return Ok(v);
                    }
                    self.need_sym(",")?;
                }
            }
            fn primary(&mut self) -> R {
                match self.at(0).cloned() {
                    Some(Tok::Num(d)) => {
                        self.i += 1;
                        if matches!(self.at(0), Some(Tok::Word(w)) if word_class(w).is_none()) {
                            let unit = self.unit_expr()?;
                            return Ok(ex(ExprKind::Quantity {
                                number: d.into(),
                                unit,
                            }));
                        }
                        Ok(num(&d))
                    }
                    Some(Tok::Text(s)) => {
                        self.i += 1;
                        Ok(text(&s))
                    }
                    Some(Tok::Word(w)) if w == "true" || w == "false" => {
                        self.i += 1;
                        Ok(ex(ExprKind::Bool(w == "true")))
                    }
                    Some(Tok::Word(w)) if w == "if" => {
                        self.i += 1;
                        let c = self.expr()?;
                        self.need_word("then")?;
                        let t = self.expr()?;
                        self.need_word("else")?;
                        let e = self.expr()?;
                        Ok(ifx(c, t, e))
                    }
                    Some(Tok::Word(w)) if w == "find" || w == "count" => {
                        self.i += 1;
                        let mut names = vec![self.name()?];
                        while self.eat_sym(",") {
                            names.push(self.name()?);
                        }
                        self.need_word("in")?;
                        let domain = self.range()?;
                        self.need_word("where")?;
                        let body = self.expr()?;
                        let names: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
                        let binders = vec![binder(&names, dom(domain))];
                        if w == "count" {
                            return Ok(count(binders, body));
                        }
                        let best = if self.eat_word("lowest") {
                            Some((Best::Lowest, self.expr()?))
                        } else if self.eat_word("highest") {
                            Some((Best::Highest, self.expr()?))
                        } else {
                            None
                        };
                        Ok(find(binders, body, best))
                    }
                    Some(Tok::Word(_)) => {
                        let f = self.name()?;
                        if self.eat_sym("(") {
                            let args = self.exprs_until(")")?;
                            return Ok(call(&f, args));
                        }
                        Ok(n(&f))
                    }
                    Some(Tok::Sym(s)) if s == "(" => {
                        let record = matches!(self.at(1), Some(Tok::Word(w)) if word_class(w).is_none())
                            && matches!(self.at(2), Some(Tok::Sym(c)) if c == ":");
                        self.i += 1;
                        if record {
                            let mut fields = Vec::new();
                            loop {
                                let k = self.name()?;
                                self.need_sym(":")?;
                                fields.push((k, self.expr()?));
                                if self.eat_sym(")") {
                                    break;
                                }
                                self.need_sym(",")?;
                            }
                            return Ok(rec(fields
                                .iter()
                                .map(|(k, v)| (k.as_str(), v.clone()))
                                .collect()));
                        }
                        let e = self.expr()?;
                        self.need_sym(")")?;
                        Ok(e)
                    }
                    Some(Tok::Sym(s)) if s == "[" => {
                        self.i += 1;
                        Ok(list(self.exprs_until("]")?))
                    }
                    t => Err(format!("unexpected {t:?}")),
                }
            }
        }
    }

    /// A random tree of the parts `mini` reads.
    fn gen_tree(rng: &mut Rng, depth: u32) -> Expr {
        let leaf = |rng: &mut Rng| match rng.below(5) {
            0 => num(rng.pick(&["1", "2", "10", "1.5"])),
            1 | 2 => n(rng.pick(&["x", "y", "h", "s"])),
            3 => qty(
                rng.pick(&["3", "2.5"]),
                rng.pick(&["km", "km/h", "m^2", "s^-1"]),
            ),
            _ => text(rng.pick(&["a", "q\"t", "b\\s", "l\nm"])),
        };
        if depth == 0 || rng.chance(1, 5) {
            return leaf(rng);
        }
        let d = depth - 1;
        let ops = [
            BinaryOp::Add,
            BinaryOp::Sub,
            BinaryOp::Mul,
            BinaryOp::Div,
            BinaryOp::IntDiv,
            BinaryOp::Mod,
            BinaryOp::Pow,
            BinaryOp::And,
            BinaryOp::Or,
            BinaryOp::Implies,
        ];
        let compare = [
            CompareOp::Eq,
            CompareOp::Lt,
            CompareOp::Le,
            CompareOp::Gt,
            CompareOp::Ge,
        ];
        match rng.below(16) {
            0..=3 => {
                let op = *rng.pick(&ops);
                bin(op, gen_tree(rng, d), gen_tree(rng, d))
            }
            4 => neg(gen_tree(rng, d)),
            5 => not(gen_tree(rng, d)),
            6 => {
                if rng.chance(1, 3) {
                    ne(gen_tree(rng, d), gen_tree(rng, d))
                } else {
                    let links = (0..1 + rng.below(3))
                        .map(|_| (*rng.pick(&compare), gen_tree(rng, d)))
                        .collect();
                    chain(gen_tree(rng, d), links)
                }
            }
            7 => contains(gen_tree(rng, d), gen_tree(rng, d)),
            8 => range(gen_tree(rng, d), gen_tree(rng, d)),
            9 => with(gen_tree(rng, d), "x", gen_tree(rng, d)),
            10 => convert(gen_tree(rng, d), rng.pick(&["km", "km/h", "h"])),
            11 => field(gen_tree(rng, d), "a"),
            12 => match rng.below(3) {
                0 => call("f", (0..rng.below(3)).map(|_| gen_tree(rng, d)).collect()),
                1 => list((0..rng.below(3)).map(|_| gen_tree(rng, d)).collect()),
                _ => rec(vec![("a", gen_tree(rng, d)), ("b", gen_tree(rng, d))]),
            },
            13 => ifx(gen_tree(rng, d), gen_tree(rng, d), gen_tree(rng, d)),
            14 => {
                let best = match rng.below(3) {
                    0 => Some((Best::Lowest, gen_tree(rng, d))),
                    1 => Some((Best::Highest, gen_tree(rng, d))),
                    _ => None,
                };
                find(
                    vec![binder(&["k"], dom(gen_tree(rng, d)))],
                    gen_tree(rng, d),
                    best,
                )
            }
            _ => count(
                vec![binder(&["k", "j"], dom(gen_tree(rng, d)))],
                gen_tree(rng, d),
            ),
        }
    }

    #[test]
    fn mini_parser_reads_the_grammar_examples() {
        let cases: Vec<(&str, Expr)> = vec![
            ("-2^2", neg(pow(num("2"), num("2")))),
            ("2^3^2", pow(num("2"), pow(num("3"), num("2")))),
            ("2^-3", pow(num("2"), neg(num("3")))),
            ("not a = b", not(eq(n("a"), n("b")))),
            (
                "1 < x < 10",
                chain(
                    num("1"),
                    vec![(CompareOp::Lt, n("x")), (CompareOp::Lt, num("10"))],
                ),
            ),
            ("a + b in km", convert(add(n("a"), n("b")), "km")),
            ("1..n + 1", range(num("1"), add(n("n"), num("1")))),
            (
                "a implies b implies c",
                implies(n("a"), implies(n("b"), n("c"))),
            ),
            ("10 km/h", qty("10", "km/h")),
            (
                "5 km * min(a, b)",
                mul(qty("5", "km"), call("min", vec![n("a"), n("b")])),
            ),
            ("2 m * 3 m", mul(qty("2", "m"), qty("3", "m"))),
        ];
        for (src, tree) in cases {
            assert_eq!(mini::parse(src), Ok(tree), "{src}");
        }
        assert!(mini::parse("a != b != c").is_err());
        assert!(mini::parse("d in km * 2").is_err());
        assert!(mini::parse("a--b").is_err());
    }

    #[test]
    fn printed_expressions_parse_back_to_the_same_tree() {
        property("printer round trip", 0x7072_696e_7465_7201, 4000, |rng| {
            let tree = gen_tree(rng, 5);
            let printed = print_expr(&tree);
            match mini::parse(&printed) {
                Ok(back) if back == tree => Ok(()),
                Ok(back) => Err(format!("{printed}\nparsed as {}", print_expr(&back))),
                Err(why) => Err(format!("{printed}\n{why}")),
            }
        });
    }

    #[test]
    fn broken_statements_parse_back_to_the_same_tree() {
        property(
            "printer layout round trip",
            0x7072_696e_7465_7202,
            1500,
            |rng| {
                let tree = gen_tree(rng, 7);
                let printed = print(&program(vec![answer(tree.clone())]));
                let body = printed
                    .strip_prefix("answer ")
                    .ok_or_else(|| format!("no answer: {printed}"))?;
                match mini::parse(body) {
                    Ok(back) if back == tree => Ok(()),
                    Ok(back) => Err(format!("{printed}\nparsed as {}", print_expr(&back))),
                    Err(why) => Err(format!("{printed}\n{why}")),
                }
            },
        );
    }
}

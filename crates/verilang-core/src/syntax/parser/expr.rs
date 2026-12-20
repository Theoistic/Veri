//! Expressions, over the fixed operator table.
//!
//! One Pratt loop reads grammar.md section 4.1. The level and grouping of
//! every operator come from `OPERATORS` in `keyword.rs`. Beside the usual
//! least level a position accepts, the loop keeps a ceiling: the tightest
//! level that may continue what has been read. After `d in km` the ceiling is
//! the level of `in`, so `d in km * 2` stops before `*` (section 4.1: "after
//! `in` or `with`, nothing tighter can continue the expression"); after a
//! range it is below `..`, which does not repeat.

use super::super::ast::{
    BinaryOp, ChainLink, CompareOp, ContainsOp, Expr, ExprKind, FlatLink, Item, Node, Trivia,
    UnaryOp,
};
use super::super::diag::{Diagnostic, ErrorKind, Expectation};
use super::super::keyword::{Grouping, OPERATORS, Operator, WordClass, word_class};
use super::super::span::Span;
use super::super::token::{Token, TokenKind};
use super::{PResult, Parser, fail};

/// An expression with its height: the levels it nests (see the module
/// comment of `parser`).
pub(super) struct P {
    /// The expression.
    pub(super) e: Box<Expr>,
    /// Its height.
    pub(super) h: u32,
}

impl P {
    /// A leaf, which adds no level.
    pub(super) fn leaf(kind: ExprKind, span: Span) -> P {
        P {
            e: Box::new(Node::new(kind, span)),
            h: 0,
        }
    }
}

#[cfg(any(test, feature = "testkit"))]
thread_local! {
    /// Test only (`testkit::force_flat`): when set, every chain of three or
    /// more terms of one left-grouped level is read as a `Flat` node,
    /// whatever its length, so that a test shows the flat chain means what
    /// the tree means. Off unless a test sets it, on its own thread.
    pub(crate) static FORCE_FLAT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a chain of `links` operators is read as a `Flat` node however
/// short it is: only under the test switch [`FORCE_FLAT`].
fn forced_flat(links: usize) -> bool {
    #[cfg(any(test, feature = "testkit"))]
    {
        links >= 2 && FORCE_FLAT.with(std::cell::Cell::get)
    }
    #[cfg(not(any(test, feature = "testkit")))]
    {
        let _ = links;
        false
    }
}

/// The level of a binary operator in the table.
fn binary_level(op: BinaryOp) -> u8 {
    let spelling = match op {
        BinaryOp::Add | BinaryOp::Sub => "+",
        BinaryOp::Mul | BinaryOp::Div | BinaryOp::IntDiv | BinaryOp::Mod => "*",
        BinaryOp::Pow => "^",
        BinaryOp::And => "and",
        BinaryOp::Or => "or",
        BinaryOp::Implies => "implies",
    };
    level(spelling, false)
}

/// The first operand of a flat chain of `level` that starts with `e`: the
/// operand at the bottom of `e`'s left spine of operators of that level (a
/// bracketed chain, `(a - b) - c`, whose brackets are not in the tree). The
/// operators and operands of the spine are added to `out`, in written order,
/// so the chain is the one that its print reads back as.
fn unspine(mut e: Box<Expr>, level: u8, out: &mut Vec<FlatLink>) -> Box<Expr> {
    let mut spine: Vec<FlatLink> = Vec::new();
    loop {
        match std::mem::replace(&mut e.kind, ExprKind::Bool(false)) {
            ExprKind::Binary { op, lhs, rhs } if binary_level(op.kind) == level => {
                spine.push(FlatLink { op, rhs: *rhs });
                e = lhs;
            }
            ExprKind::Flat { first, rest }
                if rest
                    .first()
                    .is_some_and(|l| binary_level(l.op.kind) == level) =>
            {
                spine.extend(rest.into_iter().rev());
                e = first;
            }
            kind => {
                e.kind = kind;
                break;
            }
        }
    }
    out.extend(spine.into_iter().rev());
    e
}

/// The spelling of a reserved word or a symbol.
fn spelling(t: &Token) -> Option<&'static str> {
    match t.kind {
        TokenKind::Keyword(w) | TokenKind::Symbol(w) => Some(w),
        _ => None,
    }
}

/// The row of the operator that `t` is when it follows a value.
fn infix_row(t: &Token) -> Option<&'static Operator> {
    let s = spelling(t)?;
    OPERATORS
        .iter()
        .find(|o| o.spelling == s && o.grouping != Grouping::Prefix)
}

/// The row of the operator that `t` is when it comes before a value.
fn prefix_row(t: &Token) -> Option<&'static Operator> {
    let s = spelling(t)?;
    OPERATORS
        .iter()
        .find(|o| o.spelling == s && o.grouping == Grouping::Prefix)
}

/// The level of an operator in the table.
pub(super) fn level(spelling: &str, prefix: bool) -> u8 {
    OPERATORS
        .iter()
        .find(|o| o.spelling == spelling && (o.grouping == Grouping::Prefix) == prefix)
        .map_or(0, |o| o.level)
}

/// The tightest level: primaries, calls, brackets and `.field`.
pub(super) fn primary_level() -> u8 {
    OPERATORS.iter().map(|o| o.level).max().unwrap_or(0)
}

/// The least level of a `word_expr`: the operands of a comparison and of a
/// relation.
pub(super) fn word_level() -> u8 {
    level("in", false)
}

/// The least level of a `range_expr`: a binder domain.
pub(super) fn range_level() -> u8 {
    level("..", false)
}

/// The level of the comparisons.
fn compare_level() -> u8 {
    level("=", false)
}

/// The binary operator spelled `s`.
fn binary_op(s: &str) -> Option<BinaryOp> {
    Some(match s {
        "+" => BinaryOp::Add,
        "-" => BinaryOp::Sub,
        "*" => BinaryOp::Mul,
        "/" => BinaryOp::Div,
        "div" => BinaryOp::IntDiv,
        "mod" => BinaryOp::Mod,
        "^" => BinaryOp::Pow,
        "and" => BinaryOp::And,
        "or" => BinaryOp::Or,
        "implies" => BinaryOp::Implies,
        _ => return None,
    })
}

/// The comparison spelled `s`, other than `contains`.
pub(super) fn compare_op(s: &str) -> Option<CompareOp> {
    Some(match s {
        "=" => CompareOp::Eq,
        "!=" => CompareOp::Ne,
        "<" => CompareOp::Lt,
        "<=" => CompareOp::Le,
        ">" => CompareOp::Gt,
        ">=" => CompareOp::Ge,
        _ => return None,
    })
}

/// True when `t` is a comparison that chains: the operators of a relation.
pub(super) fn is_chain_op(t: &Token) -> bool {
    infix_row(t).is_some_and(|r| r.grouping == Grouping::Chain)
}

/// The items of a list, record, map or call, the greatest height of an item,
/// and the span of the closing bracket.
pub(super) type Items<T> = (Vec<Item<T>>, u32, Span);

impl<'a> Parser<'a> {
    /// An expression of level `min` or tighter (grammar.md section 4.1).
    pub(super) fn expr_bp(&mut self, min: u8) -> PResult<P> {
        let start = self.pos;
        let (mut lhs, mut ceiling) = self.prefix(min)?;
        loop {
            let i = self.pos;
            let t = self.tok(i);
            if t.is_keyword("is") && self.tok(i + 1).is_keyword("in") {
                return fail(self.is_in_slip(i));
            }
            let Some(row) = infix_row(t) else {
                break;
            };
            if row.level < min || row.level > ceiling {
                break;
            }
            let at = t.span;
            // One result for every arm, and one `?`, keeps the frame small.
            let next = match row.grouping {
                Grouping::Postfix => {
                    self.last_value = start;
                    self.field(lhs, at)
                }
                Grouping::Chain => self.comparison(lhs),
                Grouping::Once if row.level == compare_level() => self.comparison(lhs),
                Grouping::Once => self.range(lhs, row, at),
                Grouping::Left => match row.spelling {
                    "in" => self.convert(lhs, at),
                    "with" => self.with(lhs, at),
                    _ => self.left_run(lhs, row.level),
                },
                Grouping::Right => self.binary(lhs, row, at, row.level),
                Grouping::Prefix => break,
            };
            lhs = next?;
            ceiling = match row.grouping {
                Grouping::Left | Grouping::Postfix => row.level,
                _ => row.level.saturating_sub(1),
            };
        }
        Ok(lhs)
    }

    /// A prefix operator and its operand, or a primary; with the ceiling of
    /// what was read.
    fn prefix(&mut self, min: u8) -> PResult<(P, u8)> {
        let t = self.peek();
        let Some(row) = prefix_row(t) else {
            return Ok((self.primary()?, primary_level()));
        };
        if row.level < min {
            // `not` below its level, as in `a = not b`.
            return fail(self.expected(Expectation::Expression.phrase()));
        }
        let op = if row.spelling == "not" {
            UnaryOp::Not
        } else {
            UnaryOp::Neg
        };
        let at = self.bump_span();
        self.enter(at)?;
        let arg = self.expr_bp(row.level)?;
        self.leave();
        Ok((self.unary(op, arg, at)?, row.level))
    }

    /// The node `op arg` with its operator at `at`.
    fn unary(&self, op: UnaryOp, arg: P, at: Span) -> PResult<P> {
        let h = self.height(arg.h.saturating_add(1), at)?;
        let span = at.to(arg.e.span);
        Ok(P {
            e: Box::new(Node::new(ExprKind::Unary { op, arg: arg.e }, span)),
            h,
        })
    }

    /// `exponent ::= "-" exponent | power`
    fn exponent(&mut self) -> PResult<P> {
        if self.at("-") {
            let at = self.bump_span();
            self.enter(at)?;
            let arg = self.exponent()?;
            self.leave();
            return self.unary(UnaryOp::Neg, arg, at);
        }
        self.expr_bp(level("^", false))
    }

    /// A binary operator at `at` and its right operand.
    fn binary(&mut self, lhs: P, row: &Operator, at: Span, rhs_min: u8) -> PResult<P> {
        let Some(op) = binary_op(row.spelling) else {
            return fail(self.expected(Expectation::Expression.phrase()));
        };
        self.bump();
        self.enter(at)?;
        let rhs = if op == BinaryOp::Pow {
            self.exponent()?
        } else {
            self.expr_bp(rhs_min)?
        };
        self.leave();
        let h = self.height(lhs.h.max(rhs.h).saturating_add(1), at)?;
        let span = lhs.e.span.to(rhs.e.span);
        Ok(P {
            e: Box::new(Node::new(
                ExprKind::Binary {
                    op: Node::new(op, at),
                    lhs: lhs.e,
                    rhs: rhs.e,
                },
                span,
            )),
            h,
        })
    }

    /// The operators of one left-grouped level after `first`, `a + b - c`,
    /// read in one loop: the left-grouped tree of `Binary` nodes when it fits
    /// the nesting limit, built and checked as one operator at a time would
    /// be; otherwise one `Flat` node, of one level plus its deepest operand
    /// (see the module comment of `parser`). The error of a tree that does
    /// not fit is kept when the flat chain would not fit either.
    #[inline(never)]
    fn left_run(&mut self, first: P, level: u8) -> PResult<P> {
        let mut links: Vec<(BinaryOp, Span, P)> = Vec::new();
        let mut tree_h = first.h;
        let mut widest = first.h;
        let mut flat = false;
        loop {
            let t = self.peek();
            let Some(row) = infix_row(t).filter(|r| r.level == level) else {
                break;
            };
            let Some(op) = binary_op(row.spelling) else {
                break;
            };
            let at = t.span;
            self.bump();
            self.enter(at)?;
            let rhs = self.expr_bp(level.saturating_add(1))?;
            self.leave();
            tree_h = tree_h.max(rhs.h).saturating_add(1);
            widest = widest.max(rhs.h);
            links.push((op, at, rhs));
            flat = flat || self.height(tree_h, at).is_err();
            if flat {
                self.height(widest.saturating_add(1), at)?;
            }
        }
        let merge = match &first.e.kind {
            ExprKind::Flat { rest, .. } => rest
                .first()
                .is_some_and(|l| binary_level(l.op.kind) == level),
            // In the second reading a bracketed chain of the level continues
            // the chain, so the chain its print reads back as is the same.
            ExprKind::Binary { op, .. } => self.flat_all && binary_level(op.kind) == level,
            _ => false,
        };
        let all = self.flat_all && links.len() >= 2;
        if flat || merge || all || forced_flat(links.len()) {
            let mut end = first.e.span;
            let start = first.e.span;
            let mut rest = Vec::with_capacity(links.len());
            let head = unspine(first.e, level, &mut rest);
            rest.extend(links.into_iter().map(|(op, at, rhs)| {
                end = rhs.e.span;
                FlatLink {
                    op: Node::new(op, at),
                    rhs: *rhs.e,
                }
            }));
            return Ok(P {
                e: Box::new(Node::new(
                    ExprKind::Flat { first: head, rest },
                    start.to(end),
                )),
                h: widest.saturating_add(1),
            });
        }
        let mut acc = first;
        for (op, at, rhs) in links {
            let span = acc.e.span.to(rhs.e.span);
            let h = acc.h.max(rhs.h).saturating_add(1);
            acc = P {
                e: Box::new(Node::new(
                    ExprKind::Binary {
                        op: Node::new(op, at),
                        lhs: acc.e,
                        rhs: rhs.e,
                    },
                    span,
                )),
                h,
            };
        }
        Ok(acc)
    }

    /// `comparison`: a chain of comparisons, or one `!=`, or one `contains`.
    fn comparison(&mut self, first: P) -> PResult<P> {
        let cmp = compare_level();
        let operand = cmp.saturating_add(1);
        let mut h = first.h;
        let mut end = first.e.span;
        let mut links: Vec<ChainLink> = Vec::new();
        let mut contains: Option<(Span, Expr)> = None;
        let mut once: Option<&'static str> = None;
        let mut first_at: Option<Span> = None;
        loop {
            let i = self.pos;
            let Some(row) = infix_row(self.tok(i)).filter(|r| r.level == cmp) else {
                break;
            };
            let at = self.span(i);
            let is_once = row.grouping == Grouping::Once;
            if (!links.is_empty() || contains.is_some())
                && let Some(op) = once.or(is_once.then_some(row.spelling))
            {
                return fail(Diagnostic::at(ErrorKind::ChainNotAllowed, at, &[op]).hint(0, &[]));
            }
            first_at.get_or_insert(at);
            self.bump();
            self.enter(at)?;
            let rhs = self.expr_bp(operand)?;
            self.leave();
            h = h.max(rhs.h);
            end = rhs.e.span;
            if is_once {
                once = Some(row.spelling);
            }
            match compare_op(row.spelling) {
                Some(op) => links.push(ChainLink {
                    op: Node::new(op, at),
                    rhs: *rhs.e,
                }),
                None => contains = Some((at, *rhs.e)),
            }
        }
        let at = first_at.unwrap_or(end);
        let h = self.height(h.saturating_add(1), at)?;
        let span = first.e.span.to(end);
        let kind = match contains {
            Some((op_at, item)) => ExprKind::Contains {
                op: Node::new(ContainsOp, op_at),
                collection: first.e,
                item: Box::new(item),
            },
            None => ExprKind::Chain {
                first: first.e,
                rest: links,
            },
        };
        Ok(P {
            e: Box::new(Node::new(kind, span)),
            h,
        })
    }

    /// `range_expr`: `lo..hi`.
    fn range(&mut self, lo: P, row: &Operator, at: Span) -> PResult<P> {
        self.bump();
        self.enter(at)?;
        let hi = self.expr_bp(row.level.saturating_add(1))?;
        self.leave();
        let h = self.height(lo.h.max(hi.h).saturating_add(1), at)?;
        let span = lo.e.span.to(hi.e.span);
        Ok(P {
            e: Box::new(Node::new(ExprKind::Range { lo: lo.e, hi: hi.e }, span)),
            h,
        })
    }

    /// `value in unit_expr`
    fn convert(&mut self, value: P, at: Span) -> PResult<P> {
        self.bump();
        let unit = self.unit_after_in(Some(&value.e))?;
        let h = self.height(value.h.saturating_add(1), at)?;
        let span = value.e.span.to(unit.span);
        Ok(P {
            e: Box::new(Node::new(
                ExprKind::Convert {
                    value: value.e,
                    unit,
                },
                span,
            )),
            h,
        })
    }

    /// `formula with NAME = additive`
    fn with(&mut self, formula: P, at: Span) -> PResult<P> {
        self.bump();
        let symbol = self.reference_name()?;
        self.expect("=")?;
        self.enter(at)?;
        let value = self.expr_bp(level("+", false))?;
        self.leave();
        let h = self.height(formula.h.max(value.h).saturating_add(1), at)?;
        let span = formula.e.span.to(value.e.span);
        Ok(P {
            e: Box::new(Node::new(
                ExprKind::With {
                    formula: formula.e,
                    symbol,
                    value: value.e,
                },
                span,
            )),
            h,
        })
    }

    /// `base.NAME`
    fn field(&mut self, base: P, at: Span) -> PResult<P> {
        self.bump();
        let field = self.reference_name()?;
        let h = self.height(base.h.saturating_add(1), at)?;
        let span = base.e.span.to(field.span);
        Ok(P {
            e: Box::new(Node::new(
                ExprKind::Field {
                    base: base.e,
                    field,
                },
                span,
            )),
            h,
        })
    }

    /// The slip `x is in xs` at the `is` at token `i`.
    fn is_in_slip(&self, i: usize) -> Diagnostic {
        let span = self.span(i).to(self.span(i + 1));
        let written = format!("{} {}", self.found(i), self.found(i + 1));
        // The row of `SLIPS` is named by its `written` entry.
        Diagnostic::slip(span, "x is in xs", &written)
    }

    // -- Primaries ----------------------------------------------------------

    /// `primary` (grammar.md section 4.2).
    fn primary(&mut self) -> PResult<P> {
        let i = self.pos;
        let t = self.tok(i);
        let span = t.span;
        // One result for every arm, and one `?`, keeps the frame small.
        let p = match t.kind.clone() {
            TokenKind::Number(_) => self.number(),
            TokenKind::Text(s) => {
                self.bump();
                Ok(P::leaf(ExprKind::Text(s), span))
            }
            TokenKind::Name(n) => {
                if self.tok(i + 1).is_symbol("(") {
                    self.call()
                } else {
                    self.bump();
                    let name = super::super::ast::Ident::new(&n, span);
                    Ok(P::leaf(ExprKind::Name(name), span))
                }
            }
            TokenKind::Keyword("true") => {
                self.bump();
                Ok(P::leaf(ExprKind::Bool(true), span))
            }
            TokenKind::Keyword("false") => {
                self.bump();
                Ok(P::leaf(ExprKind::Bool(false), span))
            }
            TokenKind::Symbol("(") => {
                // `(`, `NAME`, `:` opens a record: two tokens of look-ahead.
                if matches!(self.tok(i + 1).kind, TokenKind::Name(_))
                    && self.tok(i + 2).is_symbol(":")
                {
                    self.record()
                } else {
                    self.paren()
                }
            }
            TokenKind::Symbol("[") => self.list(),
            TokenKind::Symbol("{") => self.map(),
            TokenKind::Keyword(w) if word_class(w) == Some(WordClass::Expression) => {
                self.keyword_form()
            }
            TokenKind::Keyword("pi") => {
                self.bump();
                Ok(P::leaf(
                    ExprKind::Name(super::super::ast::Ident::new("pi", span)),
                    span,
                ))
            }
            TokenKind::Keyword("factor" | "partial_fractions")
                if self.tok(i + 1).is_symbol("(") =>
            {
                self.call()
            }
            _ => fail(self.expected(Expectation::Expression.phrase())),
        };
        let p = p?;
        self.last_value = i;
        Ok(p)
    }

    /// `NUMBER unit_expr?`
    fn number(&mut self) -> PResult<P> {
        let i = self.bump();
        let span = self.span(i);
        let TokenKind::Number(text) = self.tok(i).kind.clone() else {
            return fail(self.expected(Expectation::Number.phrase()));
        };
        if !Parser::is_spelling(self.peek()) {
            return Ok(P::leaf(ExprKind::Number(text), span));
        }
        // A number ending in `%` takes no unit, and a name followed by `(`
        // is a call: either way two values stand side by side.
        if text.ends_with('%') || self.ahead(1).is_symbol("(") {
            self.last_value = i;
            return fail(self.side_by_side());
        }
        let unit = self.unit_after_number(&text)?;
        let span = span.to(unit.span);
        Ok(P::leaf(ExprKind::Quantity { number: text, unit }, span))
    }

    /// `call ::= NAME "(" (expr ("," expr)*)? ")"`
    fn call(&mut self) -> PResult<P> {
        let callee = match self.peek().kind {
            TokenKind::Keyword(w @ ("factor" | "partial_fractions")) => {
                let i = self.bump();
                super::super::ast::Ident::new(w, self.span(i))
            }
            _ => self.reference_name()?,
        };
        self.open_bracket();
        self.enter(callee.span)?;
        let (args, h, close) = *self.items(")", None, |p| {
            let v = p.expr_bp(0)?;
            Ok((v.e, v.h))
        })?;
        self.leave();
        let h = self.height(h.saturating_add(1), callee.span)?;
        let span = callee.span.to(close);
        Ok(P {
            e: Box::new(Node::new(ExprKind::Call { callee, args }, span)),
            h,
        })
    }

    /// `"(" expr ")"`
    fn paren(&mut self) -> PResult<P> {
        let at = self.open_span();
        self.enter(at)?;
        let inner = self.expr_bp(0)?;
        self.leave();
        let close = self.close_bracket(")")?;
        let h = self.height(inner.h.saturating_add(1), at)?;
        let mut e = inner.e;
        e.span = at.to(self.span(close));
        Ok(P { e, h })
    }

    /// `record ::= "(" NAME ":" expr ("," NAME ":" expr)* ")"`
    fn record(&mut self) -> PResult<P> {
        let at = self.open_span();
        self.enter(at)?;
        let (fields, h, close) = *self.items(")", None, |p| {
            let name = p.reference_name()?;
            p.expect(":")?;
            let v = p.expr_bp(0)?;
            Ok((Box::new((name, *v.e)), v.h))
        })?;
        self.leave();
        let h = self.height(h.saturating_add(1), at)?;
        Ok(P {
            e: Box::new(Node::new(ExprKind::Record(fields), at.to(close))),
            h,
        })
    }

    /// `list` or `list_build`.
    fn list(&mut self) -> PResult<P> {
        let at = self.open_span();
        self.enter(at)?;
        if self.at("]") {
            let close = self.close_bracket("]")?;
            self.leave();
            return Ok(P::leaf(ExprKind::List(Vec::new()), at.to(self.span(close))));
        }
        let first_tok = self.pos;
        let first = self.expr_bp(0)?;
        if self.eat("for") {
            let (binders, bh) = self.binders()?;
            let mut h = first.h.max(bh);
            let filter = if self.eat("where") {
                let f = self.expr_bp(0)?;
                h = h.max(f.h);
                Some(f.e)
            } else {
                None
            };
            let close = self.close_bracket("]")?;
            self.leave();
            let h = self.height(h.saturating_add(1), at)?;
            let kind = ExprKind::Build {
                item: first.e,
                binders,
                filter,
            };
            return Ok(P {
                e: Box::new(Node::new(kind, at.to(self.span(close)))),
                h,
            });
        }
        let (items, h, close) = *self.items("]", Some((first.e, first.h, first_tok)), |p| {
            let v = p.expr_bp(0)?;
            Ok((v.e, v.h))
        })?;
        self.leave();
        let h = self.height(h.saturating_add(1), at)?;
        Ok(P {
            e: Box::new(Node::new(ExprKind::List(items), at.to(close))),
            h,
        })
    }

    /// `map ::= "{" (expr ":" expr ("," expr ":" expr)*)? "}"`
    fn map(&mut self) -> PResult<P> {
        let at = self.open_span();
        self.enter(at)?;
        let (entries, h, close) = *self.items("}", None, |p| {
            let key = p.expr_bp(0)?;
            p.expect_after_value(":")?;
            let value = p.expr_bp(0)?;
            Ok((Box::new((*key.e, *value.e)), key.h.max(value.h)))
        })?;
        self.leave();
        let h = self.height(h.saturating_add(1), at)?;
        Ok(P {
            e: Box::new(Node::new(ExprKind::Map(entries), at.to(close))),
            h,
        })
    }

    /// The items of a list, record, map or call after its opening bracket,
    /// up to and including `close`, with their comments; the greatest height
    /// of an item, and the span of `close`. `first` is an item already read,
    /// with its height and the index of its first token.
    pub(super) fn items<T>(
        &mut self,
        close: &'static str,
        first: Option<(Box<T>, u32, usize)>,
        mut one: impl FnMut(&mut Parser<'a>) -> PResult<(Box<T>, u32)>,
    ) -> PResult<Box<Items<T>>> {
        // Items stay boxed until `item_trivia`, off the path of the
        // recursion, so that this frame stays small.
        let mut raw: Vec<(Box<T>, usize, Option<usize>)> = Vec::new();
        let mut h;
        match first {
            Some((item, ih, f)) => {
                h = ih;
                raw.push((item, f, None));
            }
            None => {
                if self.at(close) {
                    let c = self.close_bracket(close)?;
                    return Ok(Box::new((Vec::new(), 0, self.span(c))));
                }
                let f = self.pos;
                let (item, ih) = one(self)?;
                h = ih;
                raw.push((item, f, None));
            }
        }
        let close_at = loop {
            if self.at(",") {
                let c = self.bump();
                if let Some(last) = raw.last_mut() {
                    last.2 = Some(c);
                }
                let f = self.pos;
                let (item, ih) = one(self)?;
                h = h.max(ih);
                raw.push((item, f, None));
            } else if self.at(close) {
                break self.close_bracket(close)?;
            } else {
                let what = Expectation::Either.filled(&[",", close]);
                return fail(self.expected_after_value(&what));
            }
        };
        let items = self.item_trivia(raw, close_at);
        Ok(Box::new((items, h, self.span(close_at))))
    }

    /// The items with their comments and blank lines (see the module comment
    /// of `parser`): `raw` holds each item, the index of its first token and
    /// of the comma after it. Kept out of [`Parser::items`], which is on the
    /// path of the recursion, so that its frame stays small.
    #[inline(never)]
    fn item_trivia<T>(
        &mut self,
        raw: Vec<(Box<T>, usize, Option<usize>)>,
        close_at: usize,
    ) -> Vec<Item<T>> {
        let firsts: Vec<usize> = raw.iter().map(|r| r.1).collect();
        let blanks: Vec<bool> = firsts
            .iter()
            .map(|&f| self.tok(f).blank_line_before())
            .collect();
        let mut leadings = Vec::with_capacity(firsts.len());
        for (k, &f) in firsts.iter().enumerate() {
            leadings.push(self.take_leading(f, k == 0));
        }
        let n = raw.len();
        let mut items = Vec::with_capacity(n);
        for (k, ((item, _, comma), (leading, blank_before))) in raw
            .into_iter()
            .zip(leadings.into_iter().zip(blanks))
            .enumerate()
        {
            let trailing = if k + 1 < n {
                let after_comma = firsts.get(k + 1).copied();
                comma
                    .and_then(|c| self.take_trailing(c))
                    .or_else(|| after_comma.and_then(|f| self.take_trailing(f)))
            } else {
                self.take_trailing(close_at)
            };
            items.push(Item {
                item: *item,
                trivia: Trivia {
                    leading,
                    trailing,
                    blank_before,
                },
            });
        }
        items
    }
}

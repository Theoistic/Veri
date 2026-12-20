//! The three unit positions of grammar.md section 4.3: directly after a
//! number, directly after the `in` operator, and directly after `in` in a
//! type.
//!
//! `unit_expr ::= unit_term (("*" | "/") unit_term)*` and
//! `unit_term ::= UNIT_NAME ("^" "-"? PLAIN_NUMBER)?`. After the first term, a
//! `*` or `/` continues the unit only when the next token is a known spelling
//! not directly followed by `(`: three tokens of look-ahead. Whether the
//! spelling is also a name in scope is the checker's (`unit_or_name`).

use super::super::ast::{
    Expr, ExprKind, Ident, Node, UnitExponent, UnitExpr, UnitOp, UnitTerm, UnitTerms,
};
use super::super::diag::{Diagnostic, ErrorKind};
use super::super::token::{Token, TokenKind};
use super::{PResult, Parser, fail};

/// The hint of `not_a_unit` before `offset(`.
const HINT_OFFSET: usize = 1;
/// The hint of `not_a_unit` before what can start a value.
const HINT_MEMBERSHIP: usize = 2;
/// The hint of `not_a_unit` after a bare number, before nothing that can
/// start a value.
const HINT_INCHES: usize = 3;
/// The hint `did you mean: …` of `unknown_unit`.
const HINT_DID_YOU_MEAN: usize = 0;
/// The hint `to multiply write: … * …` of `unknown_unit`.
const HINT_MULTIPLY: usize = 1;
/// The library function the first hint of `not_a_unit` names
/// (grammar.md section 4.3).
const OFFSET_FUNCTION: &str = "offset";

impl<'a> Parser<'a> {
    /// The spelling of a `NAME` or `TYPE_NAME` token, which may be a unit.
    pub(super) fn spelling_of(t: &Token) -> Option<&str> {
        match &t.kind {
            TokenKind::Name(s) | TokenKind::TypeName(s) => Some(s),
            _ => None,
        }
    }

    /// True for a `NAME` or `TYPE_NAME` token.
    pub(super) fn is_spelling(t: &Token) -> bool {
        Parser::spelling_of(t).is_some()
    }

    /// True when the next token is a known unit spelling that is not
    /// directly followed by `(`.
    fn unit_follows(&self, offset: usize) -> bool {
        Parser::spelling_of(self.ahead(offset)).is_some_and(|s| self.units.is_known(s))
            && !self.ahead(offset + 1).is_symbol("(")
    }

    /// The unit after the number `number`: the next token is a `NAME` or
    /// `TYPE_NAME`, which is always read as a unit.
    pub(super) fn unit_after_number(&mut self, number: &str) -> PResult<UnitExpr> {
        let t = self.peek();
        let spelling = Parser::spelling_of(t).unwrap_or("");
        if !self.units.is_known(spelling) {
            let d = Diagnostic::at(ErrorKind::UnknownUnit, t.span, &[spelling]);
            let d = if let Some(hint) = self.units.rejected_hint(spelling) {
                d.hint_text(hint)
            } else if let Some(known) = self.units.suggestion(spelling) {
                d.hint(HINT_DID_YOU_MEAN, &[known])
            } else {
                d.hint(HINT_MULTIPLY, &[number, spelling])
            };
            return fail(d);
        }
        self.unit_terms()
    }

    /// The unit after `in`. `value` is what stands before `in` in an
    /// expression, and `None` in a type, where `not_a_unit` has no hint.
    pub(super) fn unit_after_in(&mut self, value: Option<&Expr>) -> PResult<UnitExpr> {
        if self.unit_follows(0) {
            return self.unit_terms();
        }
        let i = self.pos;
        let t = self.tok(i);
        let span = t.span;
        let call = self.tok(i + 1).is_symbol("(");
        // Only two misspellings after `in` are `unknown_unit`: a rejected
        // spelling and one that differs from a unit only in case.
        if let Some(spelling) = Parser::spelling_of(t).filter(|_| !call) {
            let d = Diagnostic::at(ErrorKind::UnknownUnit, span, &[spelling]);
            if let Some(hint) = self.units.rejected_hint(spelling) {
                return fail(d.hint_text(hint));
            }
            if let Some(known) = self.units.case_match(spelling) {
                return fail(d.hint(HINT_DID_YOU_MEAN, &[known]));
            }
        }
        let found = self.found(i);
        let d = Diagnostic::at(ErrorKind::NotAUnit, span, &[&found]);
        let Some(value) = value else {
            return fail(d);
        };
        let shown = super::super::printer::print_expr(value);
        let is_offset = call && t.name() == Some(OFFSET_FUNCTION);
        if is_offset {
            let level = super::expr::primary_level();
            let args = match self.speculate(i, |p| p.expr_bp(level)).map(|e| e.kind) {
                Some(ExprKind::Call { args, .. }) => Some(
                    args.iter()
                        .map(|a| super::super::printer::print_expr(&a.item))
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
                _ => None,
            };
            return fail(match args {
                Some(args) => d.hint(HINT_OFFSET, &[&shown, &args]),
                None => d.hint(HINT_OFFSET, &[&shown]),
            });
        }
        if !self.starts_value(i) {
            // Nothing after `in` to name as the collection.
            return fail(match &value.kind {
                ExprKind::Number(n) => d.hint(HINT_INCHES, &[n]),
                _ => d,
            });
        }
        let level = super::expr::range_level();
        let collection = match self.speculate(i, |p| p.expr_bp(level)) {
            Some(e) => super::super::printer::print_expr(&e),
            None => found,
        };
        fail(d.hint(HINT_MEMBERSHIP, &[&collection, &shown]))
    }

    /// The single unit of `Money in UNIT_NAME`.
    pub(super) fn money_unit(&mut self) -> PResult<Ident> {
        if self.unit_follows(0) {
            let i = self.bump();
            return Ok(self.ident(i));
        }
        // The same errors as after `in` in a type.
        self.unit_after_in(None).map(|u| u.kind.first.name)
    }

    /// `unit_expr`, whose first spelling the caller has checked.
    fn unit_terms(&mut self) -> PResult<UnitExpr> {
        let start = self.span(self.pos);
        let first = self.unit_term()?;
        let mut rest = Vec::new();
        loop {
            let op = if self.at("*") {
                UnitOp::Mul
            } else if self.at("/") {
                UnitOp::Div
            } else {
                break;
            };
            if !self.unit_follows(1) {
                break;
            }
            self.bump();
            rest.push((op, self.unit_term()?));
        }
        Ok(Node::new(
            UnitTerms { first, rest },
            start.to(self.prev_span()),
        ))
    }

    /// `unit_term ::= UNIT_NAME ("^" "-"? PLAIN_NUMBER)?`
    fn unit_term(&mut self) -> PResult<UnitTerm> {
        let i = self.bump();
        let name = self.ident(i);
        let exponent = if self.eat("^") {
            let start = self.span(self.pos);
            let negative = self.eat("-");
            Some(Node::new(
                UnitExponent {
                    negative,
                    digits: self.plain_number()?,
                },
                start.to(self.prev_span()),
            ))
        } else {
            None
        };
        Ok(UnitTerm { name, exponent })
    }

    /// A `PLAIN_NUMBER`: a `NUMBER` written with plain digits. Anything else
    /// is `expected a whole number, found …`.
    pub(super) fn plain_number(&mut self) -> PResult<Box<str>> {
        let t = self.peek();
        if let TokenKind::Number(n) = &t.kind
            && !n.is_empty()
            && n.bytes().all(|b| b.is_ascii_digit())
        {
            let n = n.clone();
            self.bump();
            return Ok(n);
        }
        let found = self.found(self.pos);
        fail(Diagnostic::at(ErrorKind::Expected, t.span, &[]).message(1, &[&found]))
    }

    /// The token at `i` as a name: a `NAME`, `TYPE_NAME` or unit spelling.
    pub(super) fn ident(&self, i: usize) -> Ident {
        let t = self.tok(i);
        Ident::new(Parser::spelling_of(t).unwrap_or(""), t.span)
    }
}

//! Hints for reading errors that come from the forms of other languages.
//!
//! The parser stops at the first error with its plain message. Before the
//! error is reported, [`Parser::refine`] looks at the tokens around it once
//! more and, when they show a form of another language, gives the hint that
//! names the Veri form, or reports the slip or reserved word instead. Every
//! rule is here, in one place, and each looks only at the error's kind and
//! the tokens next to its place. The texts are those of `ERRORS` and `SLIPS`.

use super::super::diag::{Diagnostic, ErrorKind, function_alias};
use super::super::keyword::{WordClass, word_class};
use super::super::printer::print_expr;
use super::super::token::TokenKind;
use super::Parser;
use super::expr::{level, primary_level};

/// The hints of `expected` given here.
const EXPECTED_LIST_IN_BRACKETS: usize = 1;
const EXPECTED_WRITE: usize = 2;
const EXPECTED_USE: usize = 3;
const EXPECTED_TIMES: usize = 5;
const EXPECTED_BRACKETS: usize = 6;
/// The hint of `missing_statement_keyword` for a capitalised keyword.
const MISSING_DID_YOU_MEAN: usize = 4;
/// The hints of `side_by_side` given here.
const SIDE_GET: usize = 1;
const SIDE_WHERE: usize = 2;
const SIDE_UNIT: usize = 3;
/// The hint of `not_a_unit` after `solve … for x`.
const NOT_A_UNIT_SOLVE: usize = 0;

impl Parser<'_> {
    /// The error `d` with the hint of the first rule below that applies, or
    /// as it is.
    pub(super) fn refine(&mut self, d: Diagnostic) -> Diagnostic {
        let Some(span) = d.span else {
            return d;
        };
        let Some(i) = self.toks.iter().position(|t| t.span.start == span.start) else {
            return d;
        };
        let t = self.tok(i).clone();
        let kind = d.kind;
        let reading = matches!(
            kind,
            ErrorKind::Expected
                | ErrorKind::SideBySide
                | ErrorKind::UnknownUnit
                | ErrorKind::MissingStatementKeyword
        );
        // `elif`, wherever it stops the parser.
        if reading && t.name() == Some("elif") {
            return Diagnostic::slip(t.span, "elif", "elif");
        }
        match (&t.kind, kind) {
            (TokenKind::TypeName(w), ErrorKind::Expected | ErrorKind::MissingStatementKeyword) => {
                self.capitalised(d, i, w)
            }
            (TokenKind::Symbol("["), ErrorKind::SideBySide) => self.indexing(d, i),
            (TokenKind::Keyword("if"), ErrorKind::SideBySide) if self.in_binder(i) => {
                d.hint(SIDE_WHERE, &[])
            }
            (TokenKind::Name(s) | TokenKind::TypeName(s), ErrorKind::SideBySide)
                if self.units.is_known(s) =>
            {
                self.unit_after_value(d, i, s)
            }
            (TokenKind::Keyword(w), ErrorKind::Expected) => self.at_keyword(d, i, w),
            (TokenKind::Symbol(":"), ErrorKind::Expected) => self.reserved_field(d, i),
            (_, ErrorKind::NotAUnit) if self.after_solve(i) => d.hint(NOT_A_UNIT_SOLVE, &[]),
            _ => d,
        }
    }

    /// A reserved word written with capitals: `True`, `AND`, `Answer`.
    fn capitalised(&self, d: Diagnostic, i: usize, written: &str) -> Diagnostic {
        let lower = written.to_ascii_lowercase();
        let Some(class) = word_class(&lower) else {
            return d;
        };
        match d.kind {
            ErrorKind::MissingStatementKeyword if class == WordClass::Statement => {
                let line = self.line_text(i);
                let rest = line.get(written.len()..).unwrap_or("");
                d.hint(MISSING_DID_YOU_MEAN, &[&format!("{lower}{rest}")])
            }
            ErrorKind::Expected if class == WordClass::Value || lower == "pi" => {
                d.hint(EXPECTED_WRITE, &[&lower])
            }
            ErrorKind::Expected => d.hint(EXPECTED_USE, &[&lower]),
            _ => d,
        }
    }

    /// `xs[1]`: a value directly followed by `[`.
    fn indexing(&mut self, d: Diagnostic, i: usize) -> Diagnostic {
        let value = self.value_text(self.last_value);
        let position = match self.speculate(i, |p| p.expr_bp(primary_level())) {
            Some(e) => match &e.kind {
                super::super::ast::ExprKind::List(items) => {
                    items.first().map(|item| print_expr(&item.item))
                }
                _ => None,
            },
            None => None,
        };
        match position {
            Some(position) => d.hint(SIDE_GET, &[&value, &position]),
            None => d,
        }
    }

    /// True when the token at `i` follows the domain of a binder of a form
    /// that filters with `where`: a list built with `for`, `count` or `find`.
    fn in_binder(&self, i: usize) -> bool {
        let mut depth = 0usize;
        for j in (0..i).rev() {
            let t = self.tok(j);
            match &t.kind {
                TokenKind::Symbol(")" | "]" | "}") => depth += 1,
                TokenKind::Symbol("(" | "[" | "{") => match depth.checked_sub(1) {
                    Some(d) => depth = d,
                    None => return false,
                },
                TokenKind::Keyword(w) if depth == 0 => match *w {
                    "for" | "count" | "find" => return true,
                    "all" | "some" | "where" => return false,
                    w if word_class(w) == Some(WordClass::Statement) => return false,
                    _ => {}
                },
                _ => {}
            }
        }
        false
    }

    /// `i days`: a unit spelling after a name or a bracketed value.
    fn unit_after_value(&mut self, d: Diagnostic, i: usize, spelling: &str) -> Diagnostic {
        let before = i.checked_sub(1).map(|j| (j, &self.tok(j).kind));
        let single = match before {
            Some((j, TokenKind::Name(_))) => j == self.last_value,
            Some((_, TokenKind::Symbol(")"))) => true,
            _ => false,
        };
        if !single || self.tok(i + 1).is_symbol("(") {
            return d;
        }
        let value = self.value_text(self.last_value);
        let unit = match spelling.strip_suffix('s') {
            Some(one) if self.units.is_known(one) => one,
            _ => spelling,
        };
        d.hint(SIDE_UNIT, &[&value, unit])
    }

    /// `expected an expression` at a reserved word: `mod(`, `div(`, `not`,
    /// `for` inside a call, and `of` after a percentage.
    fn at_keyword(&mut self, d: Diagnostic, i: usize, word: &str) -> Diagnostic {
        let next_is_call = self.tok(i + 1).is_symbol("(");
        match word {
            "mod" | "div" if next_is_call => match function_alias(word) {
                Some(alias) => d.hint_text(alias.hint),
                None => d,
            },
            "not" => {
                let at = level("not", true);
                match self.speculate(i, |p| p.expr_bp(at)) {
                    Some(e) => d.hint(EXPECTED_BRACKETS, &[&print_expr(&e)]),
                    None => d,
                }
            }
            "for" => self.generator(d),
            "of" => {
                let before = i.checked_sub(1).map(|j| &self.tok(j).kind);
                match before {
                    Some(TokenKind::Number(n)) if n.ends_with('%') && !self.tok(i + 1).is_end() => {
                        let n = n.to_string();
                        d.hint(EXPECTED_TIMES, &[&n, &self.found(i + 1)])
                    }
                    _ => d,
                }
            }
            _ => d,
        }
    }

    /// `sum(i for i in 1..3)`: `for` inside the brackets of a call.
    fn generator(&self, d: Diagnostic) -> Diagnostic {
        let Some(&open) = self.open.last() else {
            return d;
        };
        let callee = match open.checked_sub(1).map(|j| &self.tok(j).kind) {
            Some(TokenKind::Name(n)) if self.tok(open).is_symbol("(") => n.to_string(),
            _ => return d,
        };
        let mut depth = 0usize;
        let mut close = None;
        for j in open + 1..self.toks.len() {
            let t = self.tok(j);
            if matches!(t.kind, TokenKind::Symbol("(" | "[" | "{")) {
                depth += 1;
            } else if matches!(t.kind, TokenKind::Symbol(")" | "]" | "}")) {
                if depth == 0 {
                    close = Some(j);
                    break;
                }
                depth -= 1;
            }
        }
        let Some(close) = close.filter(|&c| c > open + 1) else {
            return d;
        };
        let inner = self.text(self.span(open + 1).to(self.span(close - 1)));
        d.hint(
            EXPECTED_LIST_IN_BRACKETS,
            &[&format!("{callee}([{inner}])")],
        )
    }

    /// `(count: 3)`: a reserved word as the first field of a record.
    fn reserved_field(&self, d: Diagnostic, i: usize) -> Diagnostic {
        let (Some(word_at), Some(open_at)) = (i.checked_sub(1), i.checked_sub(2)) else {
            return d;
        };
        match self.tok(word_at).kind {
            TokenKind::Keyword(word) if self.tok(open_at).is_symbol("(") => {
                Diagnostic::at(ErrorKind::ReservedName, self.span(word_at), &[word]).hint(0, &[])
            }
            _ => d,
        }
    }

    /// True when the token at `i` follows `solve … for x in`, or `for x, y
    /// in`.
    fn after_solve(&self, i: usize) -> bool {
        let Some(mut j) = i.checked_sub(1) else {
            return false;
        };
        if !self.tok(j).is_keyword("in") {
            return false;
        }
        while j > 0 {
            j -= 1;
            match &self.tok(j).kind {
                TokenKind::Name(_) | TokenKind::Symbol(",") => {}
                TokenKind::Keyword("for") => break,
                _ => return false,
            }
        }
        while j > 0 {
            j -= 1;
            if let TokenKind::Keyword(w) = self.tok(j).kind {
                match word_class(w) {
                    Some(WordClass::Statement) => return false,
                    Some(WordClass::Expression) => return w == "solve",
                    _ => {}
                }
            }
        }
        false
    }
}

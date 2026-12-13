//! One function per statement keyword (grammar.md section 3), with the
//! pieces they share: parameters, types, patterns, the unit body and the
//! tool signature, and the two kinds of name.

use super::super::ast::{
    Define, DefineBody, Ident, Node, Param, Pattern, Stmt, ToolSignature, TypeDecl, TypeExpr,
    TypeKind, UnitDecl, WhenClause,
};
use super::super::diag::{Diagnostic, ErrorKind, Expectation, snake_case};
use super::super::span::Span;
use super::super::token::TokenKind;
use super::{PResult, Parser, fail};

/// The type names that take only their own form (grammar.md section 4.5).
const MAP: &str = "Map";
/// See [`MAP`].
const QUANTITY: &str = "Quantity";
/// See [`MAP`].
const MONEY: &str = "Money";

/// The hint of `expected` after `prove`.
const HINT_PROVE: usize = 0;
/// The message of `expected` after `prove`: `expected all, found …`.
const MESSAGE_PROVE: usize = 2;

/// True for a name a program may declare: `[a-z][a-z0-9_]*`.
fn is_declarable(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

impl<'a> Parser<'a> {
    /// One statement, at its keyword. Its span runs from the keyword to its
    /// last token.
    pub(super) fn statement(&mut self) -> PResult<Node<Stmt>> {
        let i = self.pos;
        let start = self.span(i);
        let TokenKind::Keyword(word) = self.tok(i).kind else {
            return fail(self.missing_keyword());
        };
        self.bump();
        let stmt = match word {
            "let" => self.let_stmt()?,
            "define" => self.define_stmt()?,
            "type" => self.type_stmt()?,
            "symbol" => self.symbol_stmt()?,
            "unit" => self.unit_stmt()?,
            "tool" => self.tool_stmt()?,
            "check" => self.check_stmt()?,
            "answer" => self.answer_stmt()?,
            "prove" => self.prove_stmt()?,
            _ => return fail(self.missing_keyword()),
        };
        Ok(Node::new(stmt, start.to(self.prev_span())))
    }

    /// `let NAME = expr`
    fn let_stmt(&mut self) -> PResult<Stmt> {
        let name = self.declared_name()?;
        self.expect("=")?;
        let value = *self.expr_bp(0)?.e;
        Ok(Stmt::Let { name, value })
    }

    /// `check expr`
    fn check_stmt(&mut self) -> PResult<Stmt> {
        Ok(Stmt::Check(*self.expr_bp(0)?.e))
    }

    /// `answer expr`
    fn answer_stmt(&mut self) -> PResult<Stmt> {
        let e = *self.expr_bp(0)?.e;
        self.answer_seen = true;
        Ok(Stmt::Answer(e))
    }

    /// `prove all_expr`. Anything but `all` is `expected all, found …`.
    fn prove_stmt(&mut self) -> PResult<Stmt> {
        if !self.at("all") {
            let found = self.found(self.pos);
            return fail(
                Diagnostic::at(ErrorKind::Expected, self.peek().span, &[])
                    .message(MESSAGE_PROVE, &[&found])
                    .hint(HINT_PROVE, &[]),
            );
        }
        Ok(Stmt::Prove(*self.keyword_form()?.e))
    }

    /// `symbol NAME ("," NAME)*`
    fn symbol_stmt(&mut self) -> PResult<Stmt> {
        let mut names = vec![self.declared_name()?];
        while self.eat(",") {
            names.push(self.declared_name()?);
        }
        Ok(Stmt::Symbol(names))
    }

    /// `type TYPE_NAME is NAME ("or" NAME)*`
    fn type_stmt(&mut self) -> PResult<Stmt> {
        if !matches!(self.peek().kind, TokenKind::TypeName(_)) {
            return fail(self.expected(Expectation::TypeName.phrase()));
        }
        let name = self.bump_ident();
        self.expect("is")?;
        let mut values = vec![self.declared_name()?];
        while self.eat("or") {
            values.push(self.declared_name()?);
        }
        Ok(Stmt::Type(TypeDecl { name, values }))
    }

    /// `unit unit_body`. Its spellings are known from the next statement on.
    fn unit_stmt(&mut self) -> PResult<Stmt> {
        let body = self.unit_body()?;
        for s in &body.spellings {
            self.units.add(s.as_str());
        }
        Ok(Stmt::Unit(body))
    }

    /// `unit_body ::= UNIT_NAME ("or" UNIT_NAME)* ("=" NUMBER unit_expr)?`
    pub(super) fn unit_body(&mut self) -> PResult<UnitDecl> {
        let mut spellings = vec![self.unit_spelling()?];
        while self.eat("or") {
            spellings.push(self.unit_spelling()?);
        }
        let definition = if self.eat("=") {
            let i = self.pos;
            let TokenKind::Number(number) = self.tok(i).kind.clone() else {
                return fail(self.expected(Expectation::Number.phrase()));
            };
            self.bump();
            let number = Node::new(number, self.span(i));
            if !Parser::is_spelling(self.peek()) {
                return fail(self.expected_after_value(Expectation::Unit.phrase()));
            }
            if number.kind.ends_with('%') || self.ahead(1).is_symbol("(") {
                self.last_value = i;
                return fail(self.side_by_side());
            }
            let unit = self.unit_after_number(&number.kind)?;
            Some((number, unit))
        } else {
            None
        };
        Ok(UnitDecl {
            spellings,
            definition,
        })
    }

    /// A spelling declared by `unit`: a `NAME` or `TYPE_NAME`, not bound by
    /// the rule for names.
    fn unit_spelling(&mut self) -> PResult<Ident> {
        let t = self.peek();
        if Parser::is_spelling(t) {
            return Ok(self.bump_ident());
        }
        if let TokenKind::Keyword(w) = t.kind {
            return fail(Parser::reserved(w, t.span));
        }
        fail(self.expected(Expectation::Unit.phrase()))
    }

    /// `tool tool_signature`
    fn tool_stmt(&mut self) -> PResult<Stmt> {
        Ok(Stmt::Tool(self.tool_signature()?))
    }

    /// `tool_signature ::= NAME "(" params? ")" "gives" type`
    pub(super) fn tool_signature(&mut self) -> PResult<ToolSignature> {
        let name = self.declared_name()?;
        let params = self.params()?;
        self.expect("gives")?;
        let result = self.type_expr()?;
        Ok(ToolSignature {
            name,
            params,
            result,
        })
    }

    /// `define NAME "(" params? ")" "gives" type define_body`
    fn define_stmt(&mut self) -> PResult<Stmt> {
        let name = self.declared_name()?;
        let params = self.params()?;
        self.expect("gives")?;
        let result = self.type_expr()?;
        let body = if self.eat("=") {
            DefineBody::Expr(*self.expr_bp(0)?.e)
        } else if self.at("when") {
            let mut whens = Vec::new();
            while self.eat("when") {
                let param = self.reference_name()?;
                self.expect("is")?;
                let pattern = self.pattern()?;
                self.expect(":")?;
                let value = *self.expr_bp(0)?.e;
                whens.push(WhenClause {
                    param,
                    pattern,
                    value,
                });
            }
            let otherwise = if self.eat("otherwise") {
                self.expect(":")?;
                Some(*self.expr_bp(0)?.e)
            } else {
                None
            };
            DefineBody::Clauses { whens, otherwise }
        } else {
            let what = Expectation::Either.filled(&["=", "when"]);
            return fail(self.expected(&what));
        };
        Ok(Stmt::Define(Define {
            name,
            params,
            result,
            body,
        }))
    }

    /// `"(" params? ")"` with `params ::= param ("," param)*` and
    /// `param ::= NAME ":" type`.
    fn params(&mut self) -> PResult<Vec<Param>> {
        if !self.at("(") {
            return fail(self.expected("("));
        }
        self.open_bracket();
        let mut params = Vec::new();
        if !self.at(")") {
            loop {
                let name = self.declared_name()?;
                self.expect(":")?;
                let ty = self.type_expr()?;
                params.push(Param { name, ty });
                if !self.eat(",") {
                    break;
                }
            }
        }
        if !self.at(")") {
            let what = Expectation::Either.filled(&[",", ")"]);
            return fail(self.expected(&what));
        }
        self.close_bracket(")")?;
        Ok(params)
    }

    /// `pattern ::= "-"? NUMBER | TEXT | "true" | "false" | NAME`
    fn pattern(&mut self) -> PResult<Node<Pattern>> {
        let i = self.pos;
        let start = self.span(i);
        let negative = self.at("-");
        let at = if negative { i + 1 } else { i };
        let kind = match self.tok(at).kind.clone() {
            TokenKind::Number(text) => Pattern::Number { negative, text },
            _ if negative => {
                self.bump();
                return fail(self.expected(Expectation::Number.phrase()));
            }
            TokenKind::Text(s) => Pattern::Text(s),
            TokenKind::Keyword("true") => Pattern::Bool(true),
            TokenKind::Keyword("false") => Pattern::Bool(false),
            TokenKind::Name(n) => Pattern::Name(Ident::new(&n, start)),
            _ => return fail(self.expected(Expectation::Pattern.phrase())),
        };
        self.pos = at;
        self.bump();
        Ok(Node::new(kind, start.to(self.prev_span())))
    }

    // -- Types --------------------------------------------------------------

    /// A type (grammar.md section 4.5). Each type inside another is one
    /// level deeper, under the same limit as expressions.
    pub(super) fn type_expr(&mut self) -> PResult<TypeExpr> {
        let at = self.span(self.pos);
        self.enter(at)?;
        let ty = self.type_inner()?;
        self.leave();
        Ok(ty)
    }

    /// The forms of a type.
    fn type_inner(&mut self) -> PResult<TypeExpr> {
        let i = self.pos;
        let start = self.span(i);
        let kind = match self.tok(i).kind.clone() {
            TokenKind::TypeName(n) if &*n == MAP => {
                self.bump();
                self.expect("of")?;
                let key = self.type_expr()?;
                self.expect("to")?;
                let value = self.type_expr()?;
                TypeKind::Map {
                    key: Box::new(key),
                    value: Box::new(value),
                }
            }
            TokenKind::TypeName(n) if &*n == QUANTITY => {
                self.bump();
                self.expect("in")?;
                TypeKind::Quantity(self.unit_after_in(None)?)
            }
            TokenKind::TypeName(n) if &*n == MONEY => {
                self.bump();
                self.expect("in")?;
                TypeKind::Money(self.money_unit()?)
            }
            TokenKind::TypeName(_) => {
                let name = self.bump_ident();
                let of = if self.eat("of") {
                    Some(Box::new(self.type_expr()?))
                } else {
                    None
                };
                TypeKind::Named { name, of }
            }
            TokenKind::Symbol("(") => {
                self.open_bracket();
                let mut fields = Vec::new();
                loop {
                    let name = self.reference_name()?;
                    self.expect(":")?;
                    let ty = self.type_expr()?;
                    fields.push((name, ty));
                    if !self.eat(",") {
                        break;
                    }
                }
                if !self.at(")") {
                    let what = Expectation::Either.filled(&[",", ")"]);
                    return fail(self.expected(&what));
                }
                self.close_bracket(")")?;
                TypeKind::Record(fields)
            }
            _ => return fail(self.expected(Expectation::Type.phrase())),
        };
        Ok(Node::new(kind, start.to(self.prev_span())))
    }

    // -- Names --------------------------------------------------------------

    /// A name the program declares: `[a-z][a-z0-9_]*`. A reserved word is
    /// `reserved_name`; any other spelling is `bad_name`.
    pub(super) fn declared_name(&mut self) -> PResult<Ident> {
        let t = self.peek();
        let span = t.span;
        match &t.kind {
            TokenKind::Name(n) if is_declarable(n) => Ok(self.bump_ident()),
            TokenKind::Name(n) | TokenKind::TypeName(n) => fail(Parser::bad_name(n, span)),
            TokenKind::Keyword(w) => fail(Parser::reserved(w, span)),
            _ => fail(self.expected(Expectation::Name.phrase())),
        }
    }

    /// A name the program refers to: a parameter, a symbol, a field.
    pub(super) fn reference_name(&mut self) -> PResult<Ident> {
        let t = self.peek();
        match &t.kind {
            TokenKind::Name(_) => Ok(self.bump_ident()),
            TokenKind::Keyword(w) => fail(Parser::reserved(w, t.span)),
            _ => fail(self.expected(Expectation::Name.phrase())),
        }
    }

    /// `reserved_name` for the word `word` at `span`.
    pub(super) fn reserved(word: &str, span: Span) -> Diagnostic {
        Diagnostic::at(ErrorKind::ReservedName, span, &[word]).hint(0, &[])
    }

    /// `bad_name` for `name` at `span`.
    fn bad_name(name: &str, span: Span) -> Diagnostic {
        Diagnostic::at(ErrorKind::BadName, span, &[name]).hint(0, &[&snake_case(name)])
    }
}

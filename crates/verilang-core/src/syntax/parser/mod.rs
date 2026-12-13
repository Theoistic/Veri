//! The parser. It stops at the first error.
//!
//! A hand-written recursive-descent parser over the tokens of `lex`, with a
//! Pratt loop over the operator table of `keyword.rs` for grammar.md section
//! 4.1 (`expr.rs`), one function per statement keyword (`stmt.rs`), and the
//! three unit positions of section 4.3 (`unit.rs`).
//!
//! Decisions where the documents leave room, each stated once here:
//!
//! - **Nesting.** grammar.md section 4.1 limits an expression to 200 levels,
//!   "counting every level of the expression tree". A level is a node of the
//!   tree that holds other expressions, plus a pair of brackets: `x` is 0
//!   levels, `(x)` and `-x` are 1, `f(g(x))` is 2. A leaf adds nothing. The
//!   tree nests a left-grouped chain (`a + b + c` is `(a + b) + c`), so a chain
//!   of 201 `+` is too deep; every later pass recurses over the tree, and a
//!   deeper tree could exhaust the stack there, or when it is dropped. A
//!   comparison chain, a list and a call are one level whatever their length.
//!   Types count the same way (`List of List of …`), so no input can make the
//!   parser recurse more than 200 levels. The error points at the operator,
//!   bracket or keyword that opens level 201.
//! - **Comments.** grammar.md section 7.1. A statement's leading comments are
//!   those on lines of their own above its keyword, followed by every comment
//!   inside it that no item takes, in order. Its trailing comment is the one
//!   on its last line. The items of a list, record, map or call take theirs:
//!   leading comments on lines of their own above the item; the comment at the
//!   end of the item's last line, after its comma or before it, as trailing; a
//!   comment after the opening bracket on its line as a leading comment of the
//!   first item. A comment on a line of its own after the last item, before
//!   the closing bracket, has no item after it and becomes a leading comment
//!   of the statement. Items keep trivia whenever they have any; a comment or
//!   blank line inside brackets always means the list is written over several
//!   lines. Comments after the last statement go to `Program::end_comments`.
//! - **Blank lines.** No blank line is recorded before the first statement,
//!   nor before `end_comments` when there is no statement, since neither is
//!   printed. A blank line before the first item of a list is kept.
//! - **Where errors point.** `expected` and `not_a_unit` at the token found;
//!   `side_by_side` at the second value; `chain_not_allowed` at the operator
//!   that may not follow; `unclosed_bracket` at the bracket.
//! - **What follows a statement.** After a complete statement the next token
//!   must be a statement keyword or the end. A token at the start of a line
//!   that could start a value, or a type name, is `missing_statement_keyword`;
//!   a token on the same line that could start a value, after a statement
//!   that ends in a value, is `side_by_side`; anything else is `expected the
//!   end of the statement, found …`. Line breaks still have no meaning inside
//!   a statement: in `let x = 1` then `y = 2` on the next line, `y` directly
//!   follows a number and is read as a unit (`unknown_unit`).
//! - **`not_a_unit` hints.** In a type there is no value before `in`, so no
//!   hint is given. When nothing that could start a value follows `in` (the
//!   end, a keyword, `)`), the membership hint has nothing to name and is left
//!   out; the inches hint after a bare number still applies.

mod expr;
mod form;
mod names;
mod stmt;
mod unit;

#[cfg(test)]
mod tests;

pub use names::UnitNames;

use super::ast::{Comment, Program, Statement, Stmt, ToolSignature, Trivia, UnitDecl};
use super::diag::{Diagnostic, ErrorKind, Expectation};
use super::keyword::{WordClass, word_class};
use super::lexer::lex;
use super::span::Span;
use super::token::{Token, TokenKind};

/// The deepest an expression or a type may nest (grammar.md section 4.1).
pub const NESTING_LIMIT: u32 = 200;

/// How many speculative reads may be under way at once. They only fill in
/// the text of an error; beyond this the token as written is used.
const SPECULATION_LIMIT: u32 = 2;

/// The result of every parsing function. The error is boxed, and so is the
/// expression of [`expr::P`], so that each frame of the recursion stays small
/// even without optimisation: a level of nesting costs a few frames.
type PResult<T> = Result<T, Box<Diagnostic>>;

/// The error `d` as a result.
fn fail<T>(d: Diagnostic) -> PResult<T> {
    Err(Box::new(d))
}

/// Reads a whole program. `units` are the known unit spellings; the
/// program's own `unit` statements are added to a copy as they are met.
///
/// Never panics, on any text.
pub fn parse(source: &str, units: &UnitNames) -> Result<Program, Diagnostic> {
    let tokens = lex(source)?;
    let mut parser = Parser::new(source, tokens, units.clone());
    parser.program().map_err(|d| *d)
}

/// Reads what a host passes to `Session::declare_tool`: the `tool_signature`
/// production, `price(item: Text) gives Number`. Nothing may follow it.
/// Comments are ignored.
pub fn parse_tool_signature(text: &str, units: &UnitNames) -> Result<ToolSignature, Diagnostic> {
    let tokens = lex(text)?;
    let mut parser = Parser::new(text, tokens, units.clone());
    let signature = parser.tool_signature().map_err(|d| *d)?;
    parser.expect_end().map_err(|d| *d)?;
    Ok(signature)
}

/// Reads what a host passes to `Session::declare_unit`: the `unit_body`
/// production, `apple or apples` or `dozen = 12 apples`. Nothing may follow
/// it. Comments are ignored. The spellings are not added to `units`; the
/// caller does that.
pub fn parse_unit_body(text: &str, units: &UnitNames) -> Result<UnitDecl, Diagnostic> {
    let tokens = lex(text)?;
    let mut parser = Parser::new(text, tokens, units.clone());
    let body = parser.unit_body().map_err(|d| *d)?;
    parser.expect_end().map_err(|d| *d)?;
    Ok(body)
}

/// Stands in for a token past the end, which `lex` never gives.
static END: Token = Token {
    kind: TokenKind::End,
    span: Span { start: 0, end: 0 },
    comments: Vec::new(),
    blank_before: false,
};

/// The state of one parse.
pub(super) struct Parser<'a> {
    /// The text.
    src: &'a str,
    /// The tokens, ending with `End`. Comments are taken out of them as they
    /// are attached to the tree.
    toks: Vec<Token>,
    /// The index of the next token.
    pos: usize,
    /// The known unit spellings.
    units: UnitNames,
    /// How many levels enclose what is being read (see the module comment).
    depth: u32,
    /// The token indices of the brackets opened and not yet closed.
    open: Vec<usize>,
    /// The token index where the last complete value began, for
    /// `side_by_side`.
    last_value: usize,
    /// True once an `answer` statement has been read.
    answer_seen: bool,
    /// How many speculative reads are under way.
    speculating: u32,
}

impl<'a> Parser<'a> {
    /// A parser at the first token.
    fn new(src: &'a str, toks: Vec<Token>, units: UnitNames) -> Parser<'a> {
        Parser {
            src,
            toks,
            pos: 0,
            units,
            depth: 0,
            open: Vec::new(),
            last_value: 0,
            answer_seen: false,
            speculating: 0,
        }
    }

    // -- Tokens -------------------------------------------------------------

    /// The token at `i`, or the end.
    fn tok(&self, i: usize) -> &Token {
        self.toks.get(i).or(self.toks.last()).unwrap_or(&END)
    }

    /// The next token.
    fn peek(&self) -> &Token {
        self.tok(self.pos)
    }

    /// The token `n` after the next one.
    fn ahead(&self, n: usize) -> &Token {
        self.tok(self.pos.saturating_add(n))
    }

    /// The span of the token at `i`.
    fn span(&self, i: usize) -> Span {
        self.tok(i).span
    }

    /// The span of the token before the next one: the end of what was read.
    fn prev_span(&self) -> Span {
        self.span(self.pos.saturating_sub(1))
    }

    /// Moves past the next token, never past the end; gives its index.
    fn bump(&mut self) -> usize {
        let at = self.pos;
        if !self.tok(at).is_end() && at < self.toks.len() {
            self.pos += 1;
        }
        at
    }

    /// Moves past the next token; gives its span.
    fn bump_span(&mut self) -> Span {
        let i = self.bump();
        self.span(i)
    }

    /// Moves past the next token, a name or unit spelling; gives it.
    fn bump_ident(&mut self) -> super::ast::Ident {
        let i = self.bump();
        self.ident(i)
    }

    /// True when the next token is the reserved word or symbol `what`.
    fn at(&self, what: &str) -> bool {
        let t = self.peek();
        t.is_keyword(what) || t.is_symbol(what)
    }

    /// Moves past the next token if it is `what`.
    fn eat(&mut self, what: &str) -> bool {
        if self.at(what) {
            self.bump();
            true
        } else {
            false
        }
    }

    /// The text of the token at `i` as an error shows it: as written, or the
    /// phrase for the end.
    fn found(&self, i: usize) -> String {
        let t = self.tok(i);
        if t.is_end() {
            Expectation::EndOfProgram.phrase().to_string()
        } else {
            t.written(self.src).to_string()
        }
    }

    /// The text between two byte offsets.
    fn text(&self, span: Span) -> &'a str {
        span.text(self.src)
    }

    /// True when the token at `i` is the first on its line.
    fn starts_line(&self, i: usize) -> bool {
        if i == 0 {
            return true;
        }
        let gap = Span::new(self.span(i - 1).end, self.span(i).start);
        self.text(gap).contains('\n')
    }

    // -- Errors -------------------------------------------------------------

    /// `expected what, found …` at the next token; `unclosed_bracket` instead
    /// when the next token is the end or a statement keyword while a bracket
    /// is open.
    fn expected(&self, what: &str) -> Diagnostic {
        let t = self.peek();
        if (t.is_end() || is_statement_keyword(t))
            && let Some(&open) = self.open.last()
        {
            return self.unclosed(open);
        }
        Diagnostic::at(ErrorKind::Expected, t.span, &[what, &self.found(self.pos)])
    }

    /// As [`Parser::expected`], where a value has just ended: a token that
    /// could start another value is `side_by_side`.
    fn expected_after_value(&mut self, what: &str) -> Diagnostic {
        if self.starts_value(self.pos) {
            self.side_by_side()
        } else {
            self.expected(what)
        }
    }

    /// `( opened here is never closed`, or `[` or `{`.
    fn unclosed(&self, open: usize) -> Diagnostic {
        let t = self.tok(open);
        let n = if t.is_symbol("[") {
            1
        } else if t.is_symbol("{") {
            2
        } else {
            0
        };
        Diagnostic::at(ErrorKind::UnclosedBracket, t.span, &[]).message(n, &[])
    }

    /// `two values side by side: … …` at the next token.
    fn side_by_side(&mut self) -> Diagnostic {
        let second_at = self.pos;
        let first = self.value_text(self.last_value);
        let second = self.value_text(second_at);
        Diagnostic::at(
            ErrorKind::SideBySide,
            self.span(second_at),
            &[&first, &second],
        )
        .hint(0, &[])
    }

    /// The canonical print of the value that starts at token `at`, read again
    /// speculatively; the token as written when that fails.
    fn value_text(&mut self, at: usize) -> String {
        let level = expr::primary_level();
        match self.speculate(at, |p| p.expr_bp(level)) {
            Some(e) => super::printer::print_expr(&e),
            None => self.found(at),
        }
    }

    /// Runs `read` from token `at` and puts the position back. Only used to
    /// fill in an error, so what it changes otherwise does not matter.
    fn speculate(
        &mut self,
        at: usize,
        read: impl FnOnce(&mut Parser<'a>) -> PResult<expr::P>,
    ) -> Option<super::ast::Expr> {
        if self.speculating >= SPECULATION_LIMIT {
            return None;
        }
        let saved = (self.pos, self.depth, self.open.len(), self.last_value);
        self.speculating += 1;
        self.pos = at;
        let result = read(self);
        self.speculating -= 1;
        self.pos = saved.0;
        self.depth = saved.1;
        self.open.truncate(saved.2);
        self.last_value = saved.3;
        result.ok().map(|p| *p.e)
    }

    /// True when the token at `i` could start a value. Operators that can
    /// also stand between two values (`-`) do not count.
    fn starts_value(&self, i: usize) -> bool {
        match &self.tok(i).kind {
            TokenKind::Number(_) | TokenKind::Text(_) | TokenKind::Name(_) => true,
            TokenKind::Symbol(s) => matches!(*s, "(" | "[" | "{"),
            TokenKind::Keyword(w) => {
                *w == "not"
                    || matches!(
                        word_class(w),
                        Some(WordClass::Expression | WordClass::Value | WordClass::ReservedForA2)
                    )
            }
            TokenKind::TypeName(_) | TokenKind::End => false,
        }
    }

    /// `too_deep` at `at`.
    fn too_deep(at: Span) -> Diagnostic {
        Diagnostic::at(ErrorKind::TooDeep, at, &[])
    }

    /// Goes one level deeper; `too_deep` at `at` past the limit.
    fn enter(&mut self, at: Span) -> PResult<()> {
        if self.depth >= NESTING_LIMIT {
            return fail(Parser::too_deep(at));
        }
        self.depth += 1;
        Ok(())
    }

    /// Comes back one level.
    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// Checks a node of height `h` built at the present depth; `too_deep` at
    /// `at` past the limit.
    fn height(&self, h: u32, at: Span) -> PResult<u32> {
        if self.depth.saturating_add(h) > NESTING_LIMIT {
            fail(Parser::too_deep(at))
        } else {
            Ok(h)
        }
    }

    /// Opens a bracket at the next token, which the caller has checked.
    fn open_bracket(&mut self) -> usize {
        let at = self.bump();
        self.open.push(at);
        at
    }

    /// Opens a bracket at the next token; gives its span.
    fn open_span(&mut self) -> Span {
        let i = self.open_bracket();
        self.span(i)
    }

    /// Closes the innermost bracket with `close`, after a value.
    fn close_bracket(&mut self, close: &str) -> PResult<usize> {
        if !self.at(close) {
            return fail(self.expected_after_value(close));
        }
        self.open.pop();
        Ok(self.bump())
    }

    /// Moves past `what`, or `expected`.
    fn expect(&mut self, what: &str) -> PResult<usize> {
        if self.at(what) {
            Ok(self.bump())
        } else {
            fail(self.expected(what))
        }
    }

    /// Moves past `what` after a value, or `expected` / `side_by_side`.
    fn expect_after_value(&mut self, what: &str) -> PResult<usize> {
        if self.at(what) {
            Ok(self.bump())
        } else {
            fail(self.expected_after_value(what))
        }
    }

    /// The end of the text must follow (host signatures and unit bodies).
    fn expect_end(&mut self) -> PResult<()> {
        if self.peek().is_end() {
            Ok(())
        } else {
            fail(self.expected(Expectation::EndOfStatement.phrase()))
        }
    }

    // -- Comments -----------------------------------------------------------

    /// Takes the comments of token `i`: all of them, or only those on lines
    /// of their own.
    fn take_leading(&mut self, i: usize, with_same_line: bool) -> Vec<Comment> {
        let Some(t) = self.toks.get_mut(i) else {
            return Vec::new();
        };
        let mut taken = Vec::new();
        t.comments.retain(|c| {
            if with_same_line || !c.same_line {
                taken.push(Comment {
                    text: c.text.clone(),
                });
                false
            } else {
                true
            }
        });
        taken
    }

    /// Takes the comment of token `i` that is on the line of the token
    /// before it.
    fn take_trailing(&mut self, i: usize) -> Option<Comment> {
        let t = self.toks.get_mut(i)?;
        let at = t.comments.iter().position(|c| c.same_line)?;
        let c = t.comments.remove(at);
        Some(Comment { text: c.text })
    }

    // -- Program ------------------------------------------------------------

    /// `program ::= statement*`
    fn program(&mut self) -> PResult<Program> {
        let mut statements: Vec<Statement> = Vec::new();
        loop {
            let t = self.peek();
            if t.is_end() {
                break;
            }
            if !is_statement_keyword(t) {
                return fail(self.missing_keyword());
            }
            let first = self.pos;
            let blank_before = !statements.is_empty() && t.blank_line_before();
            let mut leading = self.take_leading(first, true);
            let stmt = self.statement()?;
            let last = self.pos.saturating_sub(1);
            let ends_in_value = matches!(
                stmt.kind,
                Stmt::Let { .. }
                    | Stmt::Check(_)
                    | Stmt::Answer(_)
                    | Stmt::Prove(_)
                    | Stmt::Define(_)
            );
            self.end_statement(ends_in_value)?;
            for i in first.saturating_add(1)..=last {
                let inner = self.take_leading(i, true);
                leading.extend(inner);
            }
            let trailing = self.take_trailing(self.pos);
            statements.push(Statement {
                stmt,
                trivia: Trivia {
                    leading,
                    trailing,
                    blank_before,
                },
            });
        }
        let end = self.pos;
        let end_blank_before = !statements.is_empty()
            && self
                .tok(end)
                .comments
                .iter()
                .any(|c| !c.same_line && c.blank_before);
        let end_comments = self.take_leading(end, true);
        Ok(Program {
            end_blank_before: end_blank_before && !end_comments.is_empty(),
            statements,
            end_comments,
        })
    }

    /// After a statement: the next token must be a statement keyword or the
    /// end (see the module comment). `side_by_side` only after a statement
    /// that ends in a value.
    fn end_statement(&mut self, ends_in_value: bool) -> PResult<()> {
        let t = self.peek();
        if t.is_end() || is_statement_keyword(t) {
            return Ok(());
        }
        let i = self.pos;
        if self.starts_line(i) {
            if self.starts_value(i) || matches!(t.kind, TokenKind::TypeName(_)) {
                return fail(self.missing_keyword());
            }
            return fail(self.expected(Expectation::EndOfStatement.phrase()));
        }
        let what = Expectation::EndOfStatement.phrase();
        if ends_in_value {
            fail(self.expected_after_value(what))
        } else {
            fail(self.expected(what))
        }
    }

    /// `missing_statement_keyword` at the next token, with `did you mean:
    /// let …` for `NAME = …`, or `did you mean: answer …` for what could
    /// start a value when the program has no answer yet.
    fn missing_keyword(&self) -> Diagnostic {
        let i = self.pos;
        let t = self.tok(i);
        let d = Diagnostic::at(ErrorKind::MissingStatementKeyword, t.span, &[]);
        let line = self.line_text(i);
        if matches!(t.kind, TokenKind::Name(_)) && self.tok(i + 1).is_symbol("=") {
            d.hint(0, &[line])
        } else if self.starts_value(i) && !self.answer_seen {
            d.hint(1, &[line])
        } else {
            d
        }
    }

    /// The text of the tokens from `i` to the last one on its line.
    fn line_text(&self, i: usize) -> &'a str {
        let start = self.span(i);
        let mut end = start;
        let mut j = i;
        while !self.tok(j).is_end() && (j == i || !self.starts_line(j)) {
            end = self.span(j);
            j += 1;
        }
        self.text(start.to(end))
    }
}

/// True for a statement keyword.
fn is_statement_keyword(t: &Token) -> bool {
    matches!(t.kind, TokenKind::Keyword(w) if word_class(w) == Some(WordClass::Statement))
}

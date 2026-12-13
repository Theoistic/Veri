//! Tokens: what the lexer gives the parser.
//!
//! Reserved words and symbols are held as the `&'static str` of their row in
//! `keyword.rs` (`KEYWORDS`, `SYMBOLS`), so there is no second list of them:
//! the parser asks `token.is_keyword("let")` or `token.is_symbol("(")`.
//!
//! Comments and blank lines are not tokens. Each token carries the comments
//! that stand between it and the token before it, and a flag for a blank line
//! directly before it; the `End` token carries those after the last token. That
//! is enough to build the `Trivia` of a statement or of an item of a bracketed
//! list (grammar.md section 7.1):
//!
//! - a comment with `same_line` set follows the previous token on its line, and
//!   is the trailing comment of whatever that token ends;
//! - every other comment is a leading comment of what follows;
//! - a blank line before a statement or item is set when the first token has
//!   `blank_before`, or any of its comments without `same_line` has
//!   `blank_before` ([`Token::blank_line_before`]).
//!
//! No token records whether it touches the one before. The places where the
//! grammar says "directly" in the sense of no space between (`%` ending a
//! number, the exponent letter `e`, `--`) are decided inside the lexer; the
//! other uses of "directly" in grammar.md mean "as the next token".

use super::span::Span;

/// What a token is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenKind {
    /// A `NAME`: `[a-z][A-Za-z0-9_]*` and not a reserved word.
    Name(Box<str>),
    /// A `TYPE_NAME`: `[A-Z][A-Za-z0-9]*`.
    TypeName(Box<str>),
    /// A `NUMBER`, as written: underscores, the exponent and a final `%` kept.
    Number(Box<str>),
    /// A `TEXT`, decoded: the escapes replaced by what they stand for.
    Text(Box<str>),
    /// A reserved word: the `word` of its row in `KEYWORDS`.
    Keyword(&'static str),
    /// A symbol: its row in `SYMBOLS`. Never `%`, which is only ever the last
    /// character of a number.
    Symbol(&'static str),
    /// The end of the program.
    End,
}

/// A comment, with where it stands relative to the tokens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenComment {
    /// The text after `--`, with trailing spaces, tabs and carriage returns
    /// removed. Leading spaces are kept.
    pub text: Box<str>,
    /// From `--` to the end of the text before trimming.
    pub span: Span,
    /// True when the comment is on the same line as the previous token. False
    /// for a comment on a line of its own, and for every comment before the
    /// first token.
    pub same_line: bool,
    /// True when at least one blank line stands between the comment and the
    /// token or comment before it.
    pub blank_before: bool,
}

/// One token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// What it is.
    pub kind: TokenKind,
    /// Where it is. Empty, at the end of the text, for `End`.
    pub span: Span,
    /// The comments between the previous token and this one, in order.
    pub comments: Vec<TokenComment>,
    /// True when at least one blank line stands between this token and the
    /// token or comment just before it. A blank line is a line holding only
    /// spaces and tabs: two line feeds with nothing else between.
    pub blank_before: bool,
}

impl Token {
    /// True when the token is the reserved word `word`.
    pub fn is_keyword(&self, word: &str) -> bool {
        matches!(self.kind, TokenKind::Keyword(w) if w == word)
    }

    /// True when the token is the symbol `symbol`.
    pub fn is_symbol(&self, symbol: &str) -> bool {
        matches!(self.kind, TokenKind::Symbol(s) if s == symbol)
    }

    /// True for the end of the program.
    pub fn is_end(&self) -> bool {
        self.kind == TokenKind::End
    }

    /// The name, for a `NAME` token.
    pub fn name(&self) -> Option<&str> {
        match &self.kind {
            TokenKind::Name(name) => Some(name),
            _ => None,
        }
    }

    /// True when a blank line comes before this token or before one of its
    /// comments on a line of their own: the `blank_before` of the statement or
    /// item this token starts.
    pub fn blank_line_before(&self) -> bool {
        self.blank_before || self.comments.iter().any(|c| !c.same_line && c.blank_before)
    }

    /// The token as written in `source`: for a text, with its quotes and
    /// escapes. This is the "found …" of an error message.
    pub fn written<'a>(&self, source: &'a str) -> &'a str {
        self.span.text(source)
    }
}

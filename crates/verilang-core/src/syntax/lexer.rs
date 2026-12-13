//! The hand-written lexer: grammar.md section 2, "Lexical grammar".
//!
//! [`lex`] turns the whole program into a `Vec<Token>` ending with one `End`
//! token, or stops at the first error. A vector makes the parser's look-ahead
//! (at most three tokens) plain indexing.

use super::diag::{Diagnostic, ErrorKind};
use super::keyword::{KEYWORDS, SYMBOLS};
use super::span::{BYTE_ORDER_MARK, Span};
use super::token::{Token, TokenComment, TokenKind};

/// The hint of `unexpected_character` for a non-ASCII character outside
/// text and comments.
const HINT_ASCII: usize = 0;
/// The hint of `unexpected_character` for a control character inside text.
const HINT_CONTROL_IN_TEXT: usize = 1;

/// Reads the program text into tokens. The last token is always `End`; it
/// carries the comments after the last token. Stops at the first error.
///
/// Never panics on any text.
pub fn lex(source: &str) -> Result<Vec<Token>, Diagnostic> {
    let mut lexer = Lexer {
        src: source,
        pos: 0,
        tokens: Vec::new(),
        comments: Vec::new(),
        line_feeds: 0,
    };
    if source.starts_with(BYTE_ORDER_MARK) {
        lexer.pos = BYTE_ORDER_MARK.len_utf8();
    }
    lexer.run()?;
    Ok(lexer.tokens)
}

/// The state of one run.
struct Lexer<'a> {
    /// The program text.
    src: &'a str,
    /// The byte offset of the next character.
    pos: usize,
    /// The tokens so far.
    tokens: Vec<Token>,
    /// The comments since the last token.
    comments: Vec<TokenComment>,
    /// The line feeds since the last token or comment.
    line_feeds: usize,
}

/// A byte offset as a span offset. Offsets beyond `u32::MAX` saturate; such a
/// program is far beyond every memory budget.
fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

/// The span from byte `start` to byte `end`.
fn span(start: usize, end: usize) -> Span {
    Span::new(offset(start), offset(end))
}

/// A control character: U+0000 to U+001F and U+007F to U+009F.
fn is_control(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{1F}' | '\u{7F}'..='\u{9F}')
}

/// A character as an error message shows it: a control character as
/// `U+000A`, which a line of output can hold; any other as written.
fn shown(c: char) -> String {
    if is_control(c) {
        format!("U+{:04X}", u32::from(c))
    } else {
        c.to_string()
    }
}

impl<'a> Lexer<'a> {
    /// The byte at `at`, if any.
    fn byte(&self, at: usize) -> Option<u8> {
        self.src.as_bytes().get(at).copied()
    }

    /// The character starting at byte `at`, if any.
    fn char_at(&self, at: usize) -> Option<char> {
        self.src.get(at..).and_then(|rest| rest.chars().next())
    }

    /// The text from `start` to `end`, or `""` when that is not a slice.
    fn text(&self, start: usize, end: usize) -> &'a str {
        self.src.get(start..end).unwrap_or("")
    }

    /// Reads every token, then `End`.
    fn run(&mut self) -> Result<(), Diagnostic> {
        loop {
            self.skip_space();
            let start = self.pos;
            let Some(byte) = self.byte(start) else {
                self.push(TokenKind::End, start, start);
                return Ok(());
            };
            if byte == b'-' && self.byte(start + 1) == Some(b'-') {
                self.comment();
                continue;
            }
            let kind = self.token(byte)?;
            self.push(kind, start, self.pos);
        }
    }

    /// Skips spaces, tabs and line breaks, counting the line feeds. A carriage
    /// return counts as space only directly before a line feed.
    fn skip_space(&mut self) {
        while let Some(byte) = self.byte(self.pos) {
            match byte {
                b' ' | b'\t' => {}
                b'\n' => self.line_feeds = self.line_feeds.saturating_add(1),
                b'\r' if self.byte(self.pos + 1) == Some(b'\n') => {}
                _ => return,
            }
            self.pos += 1;
        }
    }

    /// Adds a token with the comments and blank line before it.
    fn push(&mut self, kind: TokenKind, start: usize, end: usize) {
        self.tokens.push(Token {
            kind,
            span: span(start, end),
            comments: std::mem::take(&mut self.comments),
            blank_before: self.line_feeds >= 2,
        });
        self.line_feeds = 0;
    }

    /// Reads a comment, from `--` to the end of the line.
    fn comment(&mut self) {
        let start = self.pos;
        let rest = self.src.get(start..).unwrap_or("");
        let end = start + rest.find('\n').unwrap_or(rest.len());
        let body = self.text(start + 2, end);
        self.comments.push(TokenComment {
            text: body.trim_end_matches([' ', '\t', '\r']).into(),
            span: span(start, end),
            same_line: self.line_feeds == 0 && !self.tokens.is_empty(),
            blank_before: self.line_feeds >= 2,
        });
        self.line_feeds = 0;
        self.pos = end;
    }

    /// Reads one token starting with `byte`, which is not space.
    fn token(&mut self, byte: u8) -> Result<TokenKind, Diagnostic> {
        let start = self.pos;
        match byte {
            b'a'..=b'z' => Ok(self.name()),
            b'A'..=b'Z' => {
                let end = self.scan(start, |b| b.is_ascii_alphanumeric());
                self.pos = end;
                Ok(TokenKind::TypeName(self.text(start, end).into()))
            }
            b'0'..=b'9' => self.number(),
            b'"' => self.text_literal(),
            b'\'' => Err(self.single_quote()),
            b'.' if self.byte(start + 1).is_some_and(|b| b.is_ascii_digit()) => {
                // `.5`: a digit is required before the point.
                Err(self.bad_number(start, start + 1))
            }
            0x80.. => Err(self.non_ascii()),
            _ => self.symbol_or_slip(byte),
        }
    }

    /// The end of the run of bytes from `from` that satisfy `keep`.
    fn scan(&self, from: usize, keep: impl Fn(u8) -> bool) -> usize {
        let mut end = from;
        while self.byte(end).is_some_and(&keep) {
            end += 1;
        }
        end
    }

    /// A name or a reserved word.
    fn name(&mut self) -> TokenKind {
        let start = self.pos;
        let end = self.scan(start, |b| b.is_ascii_alphanumeric() || b == b'_');
        self.pos = end;
        let word = self.text(start, end);
        match KEYWORDS.iter().find(|k| k.word == word) {
            Some(keyword) => TokenKind::Keyword(keyword.word),
            None => TokenKind::Name(word.into()),
        }
    }

    /// `DIGITS` from `at`: digits with single underscores between them. Gives
    /// the end, or the error at a misplaced underscore.
    fn digits(&self, number_start: usize, at: usize) -> Result<usize, Diagnostic> {
        let mut end = at;
        loop {
            match self.byte(end) {
                Some(b'0'..=b'9') => end += 1,
                Some(b'_') if end > at => {
                    if self.byte(end + 1).is_some_and(|b| b.is_ascii_digit()) {
                        end += 2;
                    } else {
                        return Err(self.bad_number(number_start, end + 1));
                    }
                }
                _ => return Ok(end),
            }
        }
    }

    /// A `NUMBER`: grammar.md section 2.5.
    fn number(&mut self) -> Result<TokenKind, Diagnostic> {
        let start = self.pos;
        let mut end = self.digits(start, start)?;
        // The fraction: a point followed by a digit. A point followed by a
        // point is the range operator.
        if self.byte(end) == Some(b'.') && self.byte(end + 1) != Some(b'.') {
            if self.byte(end + 1).is_some_and(|b| b.is_ascii_digit()) {
                end = self.digits(start, end + 1)?;
            } else {
                return Err(self.bad_number(start, end + 1));
            }
        }
        // The exponent: `e` directly followed by a digit, or by `-` and a digit.
        if self.byte(end) == Some(b'e') {
            match self.byte(end + 1) {
                Some(b'0'..=b'9') => end = self.digits(start, end + 1)?,
                Some(b'-') => {
                    if self.byte(end + 2).is_some_and(|b| b.is_ascii_digit()) {
                        end = self.digits(start, end + 2)?;
                    } else {
                        return Err(self.bad_number(start, end + 2));
                    }
                }
                // `2 e` or `2em`: the number ends and a name follows.
                _ => {}
            }
        }
        // A second point after a complete number, as in `1.2.3` or `1e5.5`.
        if self.byte(end) == Some(b'.') && self.byte(end + 1) != Some(b'.') {
            return Err(self.bad_number(start, end + 1));
        }
        // `%` directly after the digits, not directly followed by a digit, a
        // letter or `(`. Any other `%` is left for the slip.
        if self.byte(end) == Some(b'%')
            && !self
                .byte(end + 1)
                .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'(')
        {
            end += 1;
        }
        self.pos = end;
        Ok(TokenKind::Number(self.text(start, end).into()))
    }

    /// `bad_number` for the number from `start` whose fault ends at
    /// `fault_end`. The text shown runs on over the letters, digits,
    /// underscores and inner points that directly follow.
    fn bad_number(&self, start: usize, fault_end: usize) -> Diagnostic {
        let mut end = fault_end.min(self.src.len());
        loop {
            match self.byte(end) {
                Some(b) if b.is_ascii_alphanumeric() || b == b'_' => end += 1,
                Some(b'.')
                    if self
                        .byte(end + 1)
                        .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_') =>
                {
                    end += 1;
                }
                _ => break,
            }
        }
        Diagnostic::at(
            ErrorKind::BadNumber,
            span(start, end),
            &[self.text(start, end)],
        )
    }

    /// A `TEXT`, decoded.
    fn text_literal(&mut self) -> Result<TokenKind, Diagnostic> {
        let start = self.pos;
        let mut at = start + 1;
        let mut value = String::new();
        loop {
            let Some(c) = self.char_at(at) else {
                return Err(
                    Diagnostic::at(ErrorKind::UnclosedText, span(start, start + 1), &[])
                        .hint(0, &[]),
                );
            };
            match c {
                '"' => {
                    self.pos = at + 1;
                    return Ok(TokenKind::Text(value.into()));
                }
                '\\' => {
                    let Some(next) = self.char_at(at + 1) else {
                        return Err(Diagnostic::at(
                            ErrorKind::UnclosedText,
                            span(start, start + 1),
                            &[],
                        )
                        .hint(0, &[]));
                    };
                    let decoded = match next {
                        '"' => '"',
                        '\\' => '\\',
                        'n' => '\n',
                        't' => '\t',
                        _ => {
                            let end = at + 1 + next.len_utf8();
                            return Err(Diagnostic::at(
                                ErrorKind::BadEscape,
                                span(at, end),
                                &[&shown(next)],
                            )
                            .hint(0, &[]));
                        }
                    };
                    value.push(decoded);
                    at += 2;
                }
                _ if is_control(c) => {
                    // A carriage return directly before a line feed is
                    // ignored, so the character is the line feed.
                    let (c, end) = if c == '\r' && self.byte(at + 1) == Some(b'\n') {
                        ('\n', at + 2)
                    } else {
                        (c, at + c.len_utf8())
                    };
                    return Err(Diagnostic::at(
                        ErrorKind::UnexpectedCharacter,
                        span(at, end),
                        &[&shown(c)],
                    )
                    .hint(HINT_CONTROL_IN_TEXT, &[]));
                }
                _ => {
                    value.push(c);
                    at += c.len_utf8();
                }
            }
        }
    }

    /// The slip `'text'`. The message shows the quoted text when it closes on
    /// the same line with no control character inside, and `'` alone otherwise.
    fn single_quote(&self) -> Diagnostic {
        let start = self.pos;
        let rest = self.src.get(start + 1..).unwrap_or("");
        let mut end = start + 1;
        for (i, c) in rest.char_indices() {
            if c == '\'' {
                end = start + 1 + i + 1;
                break;
            }
            if is_control(c) {
                break;
            }
        }
        Diagnostic::slip(span(start, end), "'text'", self.text(start, end))
    }

    /// A character beyond ASCII outside text and comments: one of the slips
    /// `€ £ °`, or `unexpected_character` with the ASCII hint.
    fn non_ascii(&self) -> Diagnostic {
        let start = self.pos;
        let c = self.char_at(start).unwrap_or(char::REPLACEMENT_CHARACTER);
        let end = start + c.len_utf8();
        match c {
            '€' | '£' | '°' => Diagnostic::slip(
                span(start, end),
                self.text(start, end),
                self.text(start, end),
            ),
            _ => {
                // Shown as the character a reader sees: the whole cluster.
                let shown_text = if is_control(c) {
                    shown(c)
                } else {
                    let rest = self.src.get(start..).unwrap_or("");
                    crate::unicode::graphemes(rest)
                        .next()
                        .unwrap_or("")
                        .to_string()
                };
                Diagnostic::at(
                    ErrorKind::UnexpectedCharacter,
                    span(start, end),
                    &[&shown_text],
                )
                .hint(HINT_ASCII, &[])
            }
        }
    }

    /// A symbol, or one of the ASCII slips, or `unexpected_character`.
    fn symbol_or_slip(&mut self, byte: u8) -> Result<TokenKind, Diagnostic> {
        let start = self.pos;
        let next = self.byte(start + 1);
        let rest = self.src.as_bytes().get(start..).unwrap_or(&[]);
        // The slips first: `==` would otherwise be two `=`.
        let slip = match (byte, next) {
            (b'=', Some(b'=')) | (b'&', Some(b'&')) | (b'|', Some(b'|')) | (b'*', Some(b'*')) => {
                Some(2)
            }
            (b'!', n) if n != Some(b'=') => Some(1),
            (b'%' | b';' | b'$', _) => Some(1),
            _ => None,
        };
        if let Some(len) = slip {
            let written = self.text(start, start + len);
            return Err(Diagnostic::slip(span(start, start + len), written, written));
        }
        // The longest symbol that matches. `%` is never a token alone.
        let found = SYMBOLS
            .iter()
            .filter(|s| **s != "%")
            .filter(|s| rest.starts_with(s.as_bytes()))
            .max_by_key(|s| s.len());
        if let Some(symbol) = found {
            self.pos = start + symbol.len();
            return Ok(TokenKind::Symbol(symbol));
        }
        // Printable ASCII that is no token, or an ASCII control character:
        // no hint, which is for characters beyond ASCII only.
        let c = char::from(byte);
        Err(Diagnostic::at(
            ErrorKind::UnexpectedCharacter,
            span(start, start + 1),
            &[&shown(c)],
        ))
    }
}

#[cfg(test)]
mod tests;

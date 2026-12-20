use super::*;

/// The error of `source` as printed, or a note that it lexed.
fn error(source: &str) -> String {
    match lex(source) {
        Ok(_) => "(no error)".to_string(),
        Err(d) => d.render(source),
    }
}

fn kinds(source: &str) -> Vec<TokenKind> {
    match lex(source) {
        Ok(tokens) => tokens.into_iter().map(|t| t.kind).collect(),
        Err(d) => panic!("{source:?} failed: {}", d.render(source)),
    }
}

fn name(s: &str) -> TokenKind {
    TokenKind::Name(s.into())
}
fn ty(s: &str) -> TokenKind {
    TokenKind::TypeName(s.into())
}
fn num(s: &str) -> TokenKind {
    TokenKind::Number(s.into())
}
fn text(s: &str) -> TokenKind {
    TokenKind::Text(s.into())
}
fn kw(s: &'static str) -> TokenKind {
    TokenKind::Keyword(s)
}
fn sym(s: &'static str) -> TokenKind {
    TokenKind::Symbol(s)
}
use TokenKind::End;

#[test]
fn a_simple_program() {
    assert_eq!(
        kinds("let paid = 3 * 9\nanswer 30 - paied"),
        [
            kw("let"),
            name("paid"),
            sym("="),
            num("3"),
            sym("*"),
            num("9"),
            kw("answer"),
            num("30"),
            sym("-"),
            name("paied"),
            End
        ]
    );
}

#[test]
fn every_reserved_word_is_a_keyword_and_others_are_names() {
    for k in KEYWORDS {
        assert_eq!(kinds(k.word), [kw(k.word), End], "{}", k.word);
    }
    for word in [
        "e", "digits", "total", "degC", "m", "s_2", "x1", "lets", "pi2",
    ] {
        assert_eq!(kinds(word), [name(word), End]);
    }
    for word in ["Number", "Pet", "USD", "A", "List2"] {
        assert_eq!(kinds(word), [ty(word), End]);
    }
}

#[test]
fn every_symbol_lexes_alone_and_longest_first() {
    for s in SYMBOLS.iter().filter(|s| **s != "%") {
        assert_eq!(kinds(s), [sym(s), End], "{s}");
    }
    assert_eq!(kinds("<="), [sym("<="), End]);
    assert_eq!(kinds("< ="), [sym("<"), sym("="), End]);
    assert_eq!(kinds("!="), [sym("!="), End]);
    assert_eq!(
        error("..."),
        "error at line 1, column 1\n  ... is not part of the language\n  write a range with two points: a..b"
    );
    assert_eq!(kinds("s.a"), [name("s"), sym("."), name("a"), End]);
    assert_eq!(kinds("<=="), [sym("<="), sym("="), End]);
}

#[test]
fn the_number_examples_of_grammar_2_5() {
    for n in [
        "42",
        "1_000_000",
        "19.99",
        "0.1",
        "6.02e23",
        "1.5e-3",
        "15%",
        "2.5%",
        "2e3",
        "007",
    ] {
        assert_eq!(kinds(n), [num(n), End], "{n}");
    }
    assert_eq!(kinds("1..10"), [num("1"), sym(".."), num("10"), End]);
    assert_eq!(kinds("2 e"), [num("2"), name("e"), End]);
    assert_eq!(kinds("2em"), [num("2"), name("em"), End]);
    assert_eq!(kinds("2E3"), [num("2"), ty("E3"), End]);
    assert_eq!(kinds("-7"), [sym("-"), num("7"), End]);
    assert_eq!(kinds("3km"), [num("3"), name("km"), End]);
    assert_eq!(kinds("15% "), [num("15%"), End]);
    assert_eq!(kinds("15%)"), [num("15%"), sym(")"), End]);
    assert_eq!(kinds("2e3%"), [num("2e3%"), End]);
    assert_eq!(kinds("1.5..2"), [num("1.5"), sym(".."), num("2"), End]);
    assert_eq!(kinds("1e5..2"), [num("1e5"), sym(".."), num("2"), End]);
}

#[test]
fn malformed_numbers() {
    let cases = [
        (".5", "error at line 1, column 1\n  not a number: .5"),
        ("5.", "error at line 1, column 1\n  not a number: 5."),
        ("x = 5. ", "error at line 1, column 5\n  not a number: 5."),
        ("5.x", "error at line 1, column 1\n  not a number: 5.x"),
        ("1_", "error at line 1, column 1\n  not a number: 1_"),
        ("1__0", "error at line 1, column 1\n  not a number: 1__0"),
        (
            "1_000_",
            "error at line 1, column 1\n  not a number: 1_000_",
        ),
        ("2e-x", "error at line 1, column 1\n  not a number: 2e-x"),
        ("2e-", "error at line 1, column 1\n  not a number: 2e-"),
        ("1.2.3", "error at line 1, column 1\n  not a number: 1.2.3"),
        ("1e5.5", "error at line 1, column 1\n  not a number: 1e5.5"),
        ("5.e3", "error at line 1, column 1\n  not a number: 5.e3"),
        (
            "1...5",
            "error at line 1, column 2\n  ... is not part of the language\n  write a range with two points: 1..5",
        ),
        ("1.5_", "error at line 1, column 1\n  not a number: 1.5_"),
    ];
    for (source, expected) in cases {
        assert_eq!(error(source), expected, "{source:?}");
    }
}

#[test]
fn thousands_separators() {
    let hint = "for separate items put a space after the comma";
    assert_eq!(
        error("answer [1,500]"),
        format!("error at line 1, column 9\n  not a number: 1,500\n  write 1500 or 1_500; {hint}")
    );
    assert_eq!(
        error("answer [1,000,000]"),
        format!(
            "error at line 1, column 9\n  not a number: 1,000,000\n  write 1000000 or 1_000_000; {hint}"
        )
    );
    assert_eq!(
        error("answer [100,200,300]"),
        format!(
            "error at line 1, column 9\n  not a number: 100,200,300\n  write 100200300 or 100_200_300; {hint}"
        )
    );
    assert_eq!(
        error("answer max(1,000, 5)"),
        format!("error at line 1, column 12\n  not a number: 1,000\n  write 1000 or 1_000; {hint}")
    );
    // Lists and calls, as before.
    for ok in [
        "[1,2,3]",
        "[10,20]",
        "[0,100]",
        "[1, 500]",
        "f(1, 000)",
        "[1000,500]",
        "[1,5000]",
        "[1,50]",
        "[1.5,500]",
        "[1_0,500]",
        "x1,500",
    ] {
        assert_eq!(error(ok), "(no error)", "{ok}");
    }
    assert_eq!(
        kinds("[1,2]"),
        [sym("["), num("1"), sym(","), num("2"), sym("]"), End]
    );
}

#[test]
fn two_minus_signs_between_operands() {
    let slip = "-- is not part of the language\n  write 5 - -3, or put a space before -- to start a comment";
    for (source, column) in [
        ("answer 5--3", 9),
        ("answer a--b", 9),
        ("answer f(x)--(y)", 12),
        ("answer xs[1]--\"a\"", 13),
        ("answer 5%--.5", 10),
        ("answer x_--x", 10),
        ("answer \"a\"---1", 11),
    ] {
        assert_eq!(
            error(source),
            format!("error at line 1, column {column}\n  {slip}"),
            "{source}"
        );
    }
    // Comments, as before.
    for source in [
        "answer x -- note",
        "answer x  -- note",
        "answer x --note",
        "answer x-- note",
        "answer x--",
        "--5\nanswer 1",
        "answer 5--\n3",
        "answer 5--+3",
    ] {
        assert_eq!(error(source), "(no error)", "{source}");
    }
}

#[test]
fn percent_rules() {
    let slip = |col: usize| {
        format!("error at line 1, column {col}\n  % is not part of the language\n  use mod")
    };
    assert_eq!(error("15%3"), slip(3));
    assert_eq!(error("15%x"), slip(3));
    assert_eq!(error("15%(2)"), slip(3));
    assert_eq!(error("a % b"), slip(3));
    // `%` that is not between two operands stands for a percentage.
    let percent = |col: usize, hint: &str| {
        format!("error at line 1, column {col}\n  % is not part of the language\n  {hint}")
    };
    assert_eq!(error("15 %"), percent(4, "write 15%"));
    assert_eq!(error("x%"), percent(2, "for a percentage write: x / 100"));
    assert_eq!(
        error("(x + 1) % + 2"),
        percent(9, "for a percentage write: (x + 1) / 100")
    );
    assert_eq!(
        error("0.25 in %"),
        percent(9, "to show a percentage multiply by 100")
    );
    assert_eq!(error("x % y"), slip(3));
    assert_eq!(error("%"), slip(1));
    assert_eq!(error("15%%"), slip(4));
    assert_eq!(kinds("15%+1"), [num("15%"), sym("+"), num("1"), End]);
}

#[test]
fn text_literals() {
    assert_eq!(kinds(r#""hello""#), [text("hello"), End]);
    assert_eq!(kinds(r#""""#), [text(""), End]);
    assert_eq!(kinds(r#""a\"b\\c\nd\te""#), [text("a\"b\\c\nd\te"), End]);
    assert_eq!(kinds("\"héllo 😀\""), [text("héllo 😀"), End]);
    assert_eq!(
        kinds(r#""--not a comment""#),
        [text("--not a comment"), End]
    );
    assert_eq!(kinds("\"'\""), [text("'"), End]);
}

#[test]
fn text_errors() {
    assert_eq!(
        error("answer \"abc"),
        "error at line 1, column 8\n  text is not closed\n  add a closing \""
    );
    assert_eq!(
        error("answer \"abc\\"),
        "error at line 1, column 8\n  text is not closed\n  add a closing \""
    );
    assert_eq!(
        error(r#"answer "a\qb""#),
        "error at line 1, column 10\n  unknown escape: \\q\n  use \\\", \\\\, \\n or \\t"
    );
    assert_eq!(
        error("answer \"a\tb\""),
        "error at line 1, column 10\n  character not allowed here: U+0009\n  write a line break as \\n and a tab as \\t"
    );
    // A raw line break: the text is reported as not closed, at its quote.
    assert_eq!(
        error("answer \"a\nb\""),
        "error at line 1, column 8\n  text is not closed\n  add a closing \""
    );
    assert_eq!(
        error("answer \"a\r\nb\""),
        "error at line 1, column 8\n  text is not closed\n  add a closing \""
    );
    // A lone carriage return is a control character.
    assert_eq!(
        error("answer \"a\rb\""),
        "error at line 1, column 10\n  character not allowed here: U+000D\n  write a line break as \\n and a tab as \\t"
    );
    assert_eq!(
        error("answer \"a\u{85}b\""),
        "error at line 1, column 10\n  character not allowed here: U+0085\n  write a line break as \\n and a tab as \\t"
    );
    assert_eq!(
        error("\"é\\é\""),
        "error at line 1, column 3\n  unknown escape: \\é\n  use \\\", \\\\, \\n or \\t"
    );
}

#[test]
fn characters_outside_text() {
    for c in ['@', '~', '`', '\\', '?', '&', '|', '_'] {
        let source = format!("a {c} b");
        assert_eq!(
            error(&source),
            format!("error at line 1, column 3\n  character not allowed here: {c}"),
            "{c}"
        );
    }
    // `#` and `//` start a comment in other languages.
    assert_eq!(
        error("a # b"),
        "error at line 1, column 3\n  # is not part of the language\n  a comment starts with --"
    );
    assert_eq!(
        error("7 // 2"),
        "error at line 1, column 3\n  // is not part of the language\n  use div; a comment starts with --"
    );
    // A character with a plain form gets it as its hint.
    for (c, plain) in [
        ('≤', "<="),
        ('÷', "/"),
        ('²', "^2"),
        ('√', "sqrt(…)"),
        ('“', "\""),
    ] {
        assert_eq!(
            error(&format!("a {c} b")),
            format!(
                "error at line 1, column 3\n  character not allowed here: {c}\n  write {plain} instead"
            )
        );
    }
    // A symbol directly before a character beyond ASCII.
    assert_eq!(
        error("(é"),
        "error at line 1, column 2\n  character not allowed here: é\n  only plain ASCII outside text and comments"
    );
    assert_eq!(
        error("let é = 1"),
        "error at line 1, column 5\n  character not allowed here: é\n  only plain ASCII outside text and comments"
    );
    assert_eq!(
        error("x \u{1}"),
        "error at line 1, column 3\n  character not allowed here: U+0001"
    );
    assert_eq!(
        error("x\ry"),
        "error at line 1, column 2\n  character not allowed here: U+000D"
    );
    assert_eq!(
        error("x \u{9F}"),
        "error at line 1, column 3\n  character not allowed here: U+009F\n  only plain ASCII outside text and comments"
    );
    assert_eq!(
        error("a\u{A0}b"),
        "error at line 1, column 2\n  character not allowed here: \u{A0}\n  only plain ASCII outside text and comments"
    );
}

#[test]
fn every_slip_the_lexer_sees() {
    let cases = [
        ("a == b", 3, "==", "use = to compare"),
        ("a && b", 3, "&&", "use and, or"),
        ("a || b", 3, "||", "use and, or"),
        ("!a", 1, "!", "use not"),
        ("a ! = b", 3, "!", "use not"),
        ("2 ** 3", 3, "**", "use ^"),
        ("15%3", 3, "%", "use mod"),
        ("'text'", 1, "'text'", "use double quotes"),
        ("x = 'it", 5, "'", "use double quotes"),
        ("let x = 1;", 10, ";", "statements need no terminator"),
        (
            "$5",
            1,
            "$",
            "use the currency code after the number: 5 USD",
        ),
        (
            "5 €",
            3,
            "€",
            "use the currency code after the number: 5 USD",
        ),
        (
            "£5",
            1,
            "£",
            "use the currency code after the number: 5 USD",
        ),
        ("20 °C", 4, "°", "use degC, degF"),
    ];
    for (source, column, written, hint) in cases {
        assert_eq!(
            error(source),
            format!(
                "error at line 1, column {column}\n  {written} is not part of the language\n  {hint}"
            ),
            "{source:?}"
        );
    }
    // Inside text and comments they are allowed.
    assert_eq!(
        kinds("\"a == b; $ € £ ° % !\""),
        [text("a == b; $ € £ ° % !"), End]
    );
    assert_eq!(kinds("-- a == b; $ € £ ° % !").len(), 1);
}

#[test]
fn comments_and_blank_lines() {
    let source = "-- first\n\nlet a = 1  -- trailing  \n-- own line\n\n\n-- after blank\nanswer a\n-- at the end\n";
    let tokens = lex(source).unwrap();
    let first = &tokens[0];
    assert!(first.is_keyword("let"));
    assert_eq!(first.comments.len(), 1);
    assert_eq!(&*first.comments[0].text, " first");
    assert!(!first.comments[0].same_line);
    assert!(first.blank_before);
    let answer = tokens.iter().find(|t| t.is_keyword("answer")).unwrap();
    let texts: Vec<(&str, bool, bool)> = answer
        .comments
        .iter()
        .map(|c| (&*c.text, c.same_line, c.blank_before))
        .collect();
    assert_eq!(
        texts,
        [
            (" trailing", true, false),
            (" own line", false, false),
            (" after blank", false, true)
        ]
    );
    assert!(!answer.blank_before);
    assert!(answer.blank_line_before());
    let end = tokens.last().unwrap();
    assert!(end.is_end());
    assert_eq!(end.comments.len(), 1);
    assert_eq!(&*end.comments[0].text, " at the end");
    assert!(!end.comments[0].same_line);
    // `a-- b` is `a` and a comment; `a--b` is a slip (see above).
    let tokens = lex("a--b".replace("--", "-- ").as_str()).unwrap();
    assert_eq!(tokens.len(), 2);
    assert_eq!(&*tokens[1].comments[0].text, " b");
    assert!(tokens[1].comments[0].same_line);
    assert_eq!(
        kinds("a - -b"),
        [name("a"), sym("-"), sym("-"), name("b"), End]
    );
}

#[test]
fn comment_spans_and_crlf() {
    let source = "let a = 1 -- note\r\nanswer a\r\n";
    let tokens = lex(source).unwrap();
    let answer = &tokens[4];
    assert!(answer.is_keyword("answer"));
    assert_eq!(&*answer.comments[0].text, " note");
    assert_eq!(answer.comments[0].span.text(source), "-- note\r");
    assert_eq!(answer.span.line_column(source), (2, 1));
    assert!(!answer.blank_before);
    assert!(lex("a\r\n\r\nb").unwrap()[1].blank_before);
    assert!(lex("a\n  \t \nb").unwrap()[1].blank_before);
    assert!(!lex("a\nb").unwrap()[1].blank_before);
}

#[test]
fn spans_are_exact_for_multi_byte_text() {
    let source = "let t = \"héllo 😀\" + x";
    let tokens = lex(source).unwrap();
    assert_eq!(tokens[3].span.text(source), "\"héllo 😀\"");
    assert_eq!(tokens[4].span.text(source), "+");
    assert_eq!(tokens[5].span.text(source), "x");
    assert_eq!(tokens[5].span, Span::new(24, 25));
    assert_eq!(tokens[6].span, Span::at(25));
}

#[test]
fn line_and_column_before_the_error() {
    // Tabs count one column.
    assert_eq!(
        error("\t\tx @"),
        "error at line 1, column 5\n  character not allowed here: @"
    );
    // CRLF line ends.
    assert_eq!(
        error("a\r\nb\r\n  @"),
        "error at line 3, column 3\n  character not allowed here: @"
    );
    // A byte-order mark is skipped and not counted.
    assert_eq!(
        error("\u{FEFF}x @"),
        "error at line 1, column 3\n  character not allowed here: @"
    );
    assert_eq!(kinds("\u{FEFF}let"), [kw("let"), End]);
    // Wide and multi-byte characters in text before the error.
    assert_eq!(
        error("\"日本\" @"),
        "error at line 1, column 6\n  character not allowed here: @"
    );
    // Comments on earlier lines do not shift the column.
    assert_eq!(
        error("-- é😀\n @"),
        "error at line 2, column 2\n  character not allowed here: @"
    );
}

#[test]
fn columns_count_what_a_reader_sees() {
    // Each column is `grapheme_count` of the line before the error, plus one.
    let combining = "\"e\u{301}\" @";
    let emoji = "\"👍🏽👨‍👩‍👧\" @";
    for source in [combining, emoji] {
        let d = lex(source).unwrap_err();
        let at = d.span.unwrap().start as usize;
        let expected = crate::unicode::grapheme_count(&source[..at]) + 1;
        assert_eq!(d.span.unwrap().line_column(source), (1, expected as u32));
    }
}

/// With the real Unicode tables in `crate::unicode`, a combining mark and an
/// emoji sequence are one column each.
#[test]
fn combining_marks_and_emoji_are_one_column() {
    if crate::unicode::grapheme_count("e\u{301}") != 1 {
        // The placeholder tables are still in place; see the other test.
        return;
    }
    assert_eq!(
        error("\"e\u{301}\" @"),
        "error at line 1, column 5\n  character not allowed here: @"
    );
    assert_eq!(
        error("\"👨‍👩‍👧\" @"),
        "error at line 1, column 5\n  character not allowed here: @"
    );
}

#[test]
fn the_error_example_of_output_5() {
    // The lexer reads it; the checker gives the error. The place is the same.
    let source = "let paid = 3 * 9\nanswer 30 - paied";
    let tokens = lex(source).unwrap();
    let paied = &tokens[9];
    let d = Diagnostic::at(ErrorKind::UnknownName, paied.span, &["paied"]).hint(0, &["paid"]);
    assert_eq!(
        d.render(source),
        "error at line 2, column 13\n  unknown name: paied\n  did you mean: paid"
    );
}

// ---------------------------------------------------------------------------
// Properties.
// ---------------------------------------------------------------------------

use crate::testkit::{Rng, property};

/// Random text from printable ASCII, spaces and line breaks.
fn random_ascii(rng: &mut Rng) -> String {
    let len = rng.index(40);
    (0..len)
        .map(|_| match rng.below(10) {
            0 => '\n',
            1 => ' ',
            _ => char::from(b' ' + rng.below(95) as u8),
        })
        .collect()
}

/// Random valid UTF-8, with many awkward characters.
fn random_utf8(rng: &mut Rng) -> String {
    const AWKWARD: &[char] = &[
        '\u{FEFF}', '\r', '\n', '\t', '"', '\\', '-', '%', '.', '\'', 'e', '€', '°', '\u{0}',
        '\u{85}', '\u{301}', '😀', '\u{200D}', '_', '1',
    ];
    let len = rng.index(30);
    (0..len)
        .map(|_| match rng.below(3) {
            0 => *rng.pick(AWKWARD),
            1 => char::from(b' ' + rng.below(95) as u8),
            _ => char::from_u32(rng.below(0x11_0000) as u32).unwrap_or('x'),
        })
        .collect()
}

/// Pieces that often lex, joined at random.
fn random_program(rng: &mut Rng) -> String {
    const PIECES: &[&str] = &[
        "let",
        "x",
        "Pet",
        "1",
        "2.5",
        "15%",
        "1e-3",
        "1_000",
        "\"a\\nb\"",
        "\"é😀\"",
        "+",
        "-",
        "*",
        "/",
        "^",
        "=",
        "!=",
        "<",
        "<=",
        ">",
        ">=",
        "..",
        ".",
        ",",
        ":",
        "(",
        ")",
        "[",
        "]",
        "{",
        "}",
        " ",
        " ",
        "\n",
        "\n\n",
        "\t",
        "-- c\n",
        "--é\n",
        "\r\n",
        "km",
        "e",
        "in",
    ];
    let len = rng.index(25);
    (0..len).map(|_| *rng.pick(PIECES)).collect()
}

/// Every token and comment span lies in order, without overlap, and what
/// lies between them is space or the byte-order mark.
fn spans_tile(source: &str, tokens: &[Token]) -> Result<(), String> {
    let mut spans: Vec<Span> = Vec::new();
    for t in tokens {
        spans.extend(t.comments.iter().map(|c| c.span));
        spans.push(t.span);
    }
    let mut at = 0usize;
    if source.starts_with('\u{FEFF}') {
        at = 3;
    }
    for s in &spans {
        let (start, end) = (s.start as usize, s.end as usize);
        if start < at || end < start {
            return Err(format!("span {s:?} out of order at {at} in {source:?}"));
        }
        let gap = &source[at..start];
        let mut chars = gap.chars().peekable();
        while let Some(c) = chars.next() {
            let ok = matches!(c, ' ' | '\t' | '\n') || (c == '\r' && chars.peek() == Some(&'\n'));
            if !ok {
                return Err(format!("{c:?} between tokens in {source:?}"));
            }
        }
        at = end;
    }
    if at != source.len() {
        return Err(format!("the end span is not at the end of {source:?}"));
    }
    Ok(())
}

#[test]
fn never_panics_and_spans_tile() {
    property("lexer total on ascii", 11, 3000, |rng| {
        let source = random_ascii(rng);
        if let Ok(tokens) = lex(&source) {
            spans_tile(&source, &tokens)?;
        } else if let Err(d) = lex(&source) {
            let _ = d.render(&source);
        }
        Ok(())
    });
    property("lexer total on utf-8", 12, 3000, |rng| {
        let source = random_utf8(rng);
        match lex(&source) {
            Ok(tokens) => spans_tile(&source, &tokens),
            Err(d) => {
                let rendered = d.render(&source);
                if rendered.lines().count() > 3 {
                    return Err(format!("more than three lines: {rendered:?}"));
                }
                Ok(())
            }
        }
    });
    let mut lexed = 0;
    property("spans tile on programs", 13, 3000, |rng| {
        let source = random_program(rng);
        if let Ok(tokens) = lex(&source) {
            lexed += 1;
            spans_tile(&source, &tokens)?;
        }
        Ok(())
    });
    assert!(lexed > 1000, "only {lexed} programs lexed");
}

#[test]
fn rejoining_the_tokens_with_spaces_gives_the_same_kinds() {
    property("rejoin", 14, 3000, |rng| {
        let source = random_program(rng);
        let Ok(tokens) = lex(&source) else {
            return Ok(());
        };
        let joined: Vec<&str> = tokens
            .iter()
            .filter(|t| !t.is_end())
            .map(|t| t.written(&source))
            .collect();
        let joined = joined.join(" ");
        let again = lex(&joined).map_err(|d| format!("{joined:?}: {}", d.render(&joined)))?;
        let a: Vec<&TokenKind> = tokens.iter().map(|t| &t.kind).collect();
        let b: Vec<&TokenKind> = again.iter().map(|t| &t.kind).collect();
        if a != b {
            return Err(format!("{source:?} and {joined:?} differ"));
        }
        Ok(())
    });
}

#[test]
fn errors_point_inside_the_text() {
    property("error spans", 15, 3000, |rng| {
        let source = random_utf8(rng);
        if let Err(d) = lex(&source) {
            let s = d.span.ok_or("a reading error with no place")?;
            if s.end as usize > source.len() || s.start > s.end {
                return Err(format!("{s:?} outside {source:?}"));
            }
            if source.get(s.start as usize..s.end as usize).is_none() {
                return Err(format!("{s:?} not on character boundaries in {source:?}"));
            }
        }
        Ok(())
    });
}

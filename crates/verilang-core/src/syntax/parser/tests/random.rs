//! Random input never panics, and every error points inside the text.

use super::super::super::keyword::{KEYWORDS, SYMBOLS};
use super::super::super::lexer::lex;
use super::super::parse;
use super::examples::EXAMPLES;
use super::units;
use crate::testkit::{Rng, property};

/// `Ok` when `source` parses or fails with a place inside it.
fn check(source: &str) -> Result<(), String> {
    match parse(source, &units()) {
        Ok(_) => Ok(()),
        Err(d) => match d.span {
            Some(s) if s.start <= s.end && s.end as usize <= source.len() => Ok(()),
            other => Err(format!("{source:?}: {} at {other:?}", d.message)),
        },
    }
}

#[test]
fn random_bytes() {
    const BYTES: &[u8] = b" \n\t()[]{},.:;=<>!+-*/^%\"'\\azAZ09_e$@#\xc3\xa9\xe2\x82\xac\xff";
    property("random bytes", 101, 3000, |rng| {
        let len = rng.index(80);
        let bytes: Vec<u8> = (0..len).map(|_| *rng.pick(BYTES)).collect();
        check(&String::from_utf8_lossy(&bytes))
    });
}

/// One random piece of a program.
fn piece(rng: &mut Rng) -> String {
    const OTHER: &[&str] = &[
        "x", "y", "f", "km", "h", "min", "offset", "digits", "Pet", "Nat", "Number", "Map",
        "Quantity", "Money", "List", "1", "2.5", "15%", "0", "\"t\"", "\n", "\n\n", "-- c\n", "Km",
        "gallon", "e",
    ];
    match rng.below(3) {
        0 => rng.pick(KEYWORDS).word.to_string(),
        1 => rng.pick(SYMBOLS).to_string(),
        _ => rng.pick(OTHER).to_string(),
    }
}

#[test]
fn token_soup() {
    property("token soup", 102, 3000, |rng| {
        let mut s = String::new();
        if rng.chance(2, 3) {
            s.push_str(rng.pick(&[
                "let x = ",
                "answer ",
                "check ",
                "prove ",
                "define f(x: Number) gives ",
            ]));
        }
        for _ in 0..rng.index(30) {
            s.push_str(&piece(rng));
            s.push(' ');
        }
        check(&s)
    });
}

/// The tokens of `source` as written.
fn token_texts(source: &str) -> Vec<String> {
    match lex(source) {
        Ok(tokens) => tokens
            .iter()
            .filter(|t| !t.is_end())
            .map(|t| t.written(source).to_string())
            .collect(),
        Err(_) => Vec::new(),
    }
}

#[test]
fn mutated_examples() {
    property("mutated examples", 103, 3000, |rng| {
        let (_, source) = rng.pick(EXAMPLES);
        let mut tokens = token_texts(source);
        for _ in 0..1 + rng.index(3) {
            if tokens.is_empty() {
                break;
            }
            let i = rng.index(tokens.len());
            match rng.below(4) {
                0 => {
                    tokens.remove(i);
                }
                1 => {
                    let t = tokens[i].clone();
                    tokens.insert(i, t);
                }
                2 => {
                    let j = rng.index(tokens.len());
                    tokens.swap(i, j);
                }
                _ => {
                    let p = piece(rng);
                    tokens.insert(i, p);
                }
            }
        }
        let sep = if rng.chance(1, 2) { " " } else { "\n" };
        check(&tokens.join(sep))
    });
}

#[test]
fn deep_random_nesting() {
    property("deep nesting", 104, 40, |rng| {
        const OPEN: &[&str] = &[
            "(",
            "[",
            "{",
            "f(",
            "not ",
            "-",
            "2^",
            "if a then ",
            "all x in xs: ",
            "(a: ",
        ];
        let mut s = String::from("answer ");
        for _ in 0..150 + rng.index(200) {
            s.push_str(rng.pick(OPEN));
        }
        s.push('x');
        check(&s)
    });
}

/// For text that parses: the printed program reads back, and prints the
/// same again (`printer(parser(text))` is canonical).
fn check_canonical(source: &str) -> Result<(), String> {
    let Ok(p) = parse(source, &units()) else {
        return Ok(());
    };
    let text = super::super::super::printer::print(&p);
    let back = parse(&text, &units()).map_err(|d| {
        format!(
            "{source:?} printed as\n{text}does not read back: {}",
            d.render(&text)
        )
    })?;
    let again = super::super::super::printer::print(&back);
    crate::testkit::compare_text(&text, &again).map_err(|why| format!("{source:?}\n{text}\n{why}"))
}

#[test]
fn mutated_examples_print_canonically() {
    property("canonical print", 105, 3000, |rng| {
        let (_, source) = rng.pick(EXAMPLES);
        let mut tokens = token_texts(source);
        for _ in 0..1 + rng.index(3) {
            if tokens.is_empty() {
                break;
            }
            let i = rng.index(tokens.len());
            let j = rng.index(tokens.len());
            match rng.below(3) {
                0 => {
                    tokens.remove(i);
                }
                1 => {
                    let t = tokens[i].clone();
                    tokens.insert(j, t);
                }
                _ => tokens.swap(i, j),
            }
        }
        let sep = if rng.chance(1, 2) { " " } else { "\n" };
        check_canonical(&tokens.join(sep))
    });
    for (_, source) in EXAMPLES {
        if let Err(why) = check_canonical(source) {
            panic!("{why}");
        }
    }
}

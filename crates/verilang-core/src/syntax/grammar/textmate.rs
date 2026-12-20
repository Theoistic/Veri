//! The TextMate emitter: a JSON grammar for the VS Code extension, built
//! from the keyword table, the operator and symbol tables, the slips and the
//! unit spellings of the grammar's `UNIT_NAME` rule.

use super::super::diag::SLIPS;
use super::super::keyword::{KEYWORDS, OPERATORS, POSITION_WORDS, SYMBOLS, WordClass};
use super::super::{FILE_EXTENSION, LANGUAGE_NAME};
use super::Grammar;
use super::gbnf::literals;
use super::rules::names;

/// A JSON value, written with its keys in the order given.
enum Json {
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(&'static str, Json)>),
}

/// A scope name: `base` and the language suffix.
fn sc(base: &str) -> Json {
    Json::Str(format!("{base}.{FILE_EXTENSION}"))
}

fn s(text: &str) -> Json {
    Json::Str(text.to_string())
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn write(json: &Json, indent: usize, out: &mut String) {
    let pad = "  ".repeat(indent + 1);
    let close = "  ".repeat(indent);
    match json {
        Json::Str(t) => out.push_str(&escape(t)),
        Json::Arr(items) => {
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                out.push_str(&pad);
                write(item, indent + 1, out);
                if i + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&close);
            out.push(']');
        }
        Json::Obj(fields) => {
            out.push_str("{\n");
            for (i, (key, value)) in fields.iter().enumerate() {
                out.push_str(&pad);
                out.push_str(&escape(key));
                out.push_str(": ");
                write(value, indent + 1, out);
                if i + 1 < fields.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&close);
            out.push('}');
        }
    }
}

/// `text` with the characters an Oniguruma pattern gives a meaning escaped.
fn regex_escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if "\\^$.|?*+()[]{}-/#".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A pattern that matches the words given, as whole words.
fn word_list<'a>(words: impl Iterator<Item = &'a str>) -> String {
    let list: Vec<String> = words.map(regex_escape).collect();
    format!("\\b(?:{})\\b", list.join("|"))
}

fn rule(name: &str, pattern: String) -> Json {
    Json::Obj(vec![("name", sc(name)), ("match", Json::Str(pattern))])
}

/// What may stand directly before and after a `--` that is the slip of
/// grammar.md section 2.2 rather than a comment: an operand on each side.
const DASHES_BEFORE: &str = "[A-Za-z0-9_)\\]\"%]";
const DASHES_AFTER: &str = "[A-Za-z0-9(\\[\"\\-.]";

/// A pattern for a slip as grammar.md section 2.8 writes it.
fn slip_pattern(written: &str) -> String {
    match written {
        "!" => "!(?!=)".to_string(),
        "--" => format!("(?<={DASHES_BEFORE})--(?={DASHES_AFTER})"),
        "'text'" => "'[^'\\n]*'?".to_string(),
        "x is in xs" => "\\bis\\s+in\\b".to_string(),
        // The other slips at `%` are the `%` of the row `use mod`.
        "x%" | "15 %" | "in %" => regex_escape("%"),
        "elif" => "\\belif\\b".to_string(),
        other => regex_escape(other),
    }
}

/// The scope of each class of reserved word.
fn class_scope(class: WordClass) -> &'static str {
    match class {
        WordClass::Statement => "keyword.control.statement",
        WordClass::Expression => "keyword.control.expression",
        WordClass::Structure => "keyword.other.structure",
        WordClass::Operator => "keyword.operator.word",
        WordClass::Value => "constant.language.boolean",
        WordClass::Algebra => "keyword.other.reserved",
    }
}

const CLASSES: [WordClass; 6] = [
    WordClass::Statement,
    WordClass::Expression,
    WordClass::Structure,
    WordClass::Operator,
    WordClass::Value,
    WordClass::Algebra,
];

pub(super) fn emit(g: &Grammar) -> String {
    let mut units = Vec::new();
    if let Some(r) = g.rule(names::UNIT_NAME) {
        literals(g, &r.body, &mut units, 0);
    }
    // Longest first, so that no spelling stops at a shorter one.
    units.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    let unit = format!(
        "(?:(?:{})(?![A-Za-z0-9_]))",
        units
            .iter()
            .map(|u| regex_escape(u))
            .collect::<Vec<_>>()
            .join("|")
    );
    let unit_term = format!("{unit}(?:\\^-?\\d+)?");
    let number = "\\d(?:_?\\d)*(?:\\.\\d(?:_?\\d)*)?(?:e-?\\d(?:_?\\d)*)?(?:%(?![A-Za-z0-9(]))?";
    let number_with_unit = if units.is_empty() {
        format!("(?<![A-Za-z0-9_.])({number})")
    } else {
        format!("(?<![A-Za-z0-9_.])({number})(?:\\s*({unit_term}(?:[*/]{unit_term})*))?")
    };

    let comment = format!("(?<!{DASHES_BEFORE})--.*$|--(?!{DASHES_AFTER}).*$");
    let mut patterns = vec![rule("comment.line.double-dash", comment)];
    patterns.push(Json::Obj(vec![
        ("name", sc("string.quoted.double")),
        ("begin", s("\"")),
        ("end", s("\"|$")),
        (
            "patterns",
            Json::Arr(vec![
                rule("constant.character.escape", "\\\\[\"\\\\nt]".to_string()),
                rule("invalid.illegal.escape", "\\\\.".to_string()),
            ]),
        ),
    ]));
    let mut slips: Vec<String> = Vec::new();
    for pattern in SLIPS
        .iter()
        .flat_map(|slip| slip.written.iter().map(|w| slip_pattern(w)))
    {
        if !slips.contains(&pattern) {
            slips.push(pattern);
        }
    }
    patterns.push(rule("invalid.illegal.slip", slips.join("|")));
    let mut number_rule = vec![("match", Json::Str(number_with_unit))];
    let mut captures = vec![("1", Json::Obj(vec![("name", sc("constant.numeric"))]))];
    if !units.is_empty() {
        captures.push(("2", Json::Obj(vec![("name", sc("keyword.other.unit"))])));
    }
    number_rule.push(("captures", Json::Obj(captures)));
    patterns.push(Json::Obj(number_rule));
    if let Some(digits) = POSITION_WORDS.first() {
        patterns.push(Json::Obj(vec![
            (
                "match",
                Json::Str(format!("\\b(to)\\s+(\\d+)\\s+({digits})\\b")),
            ),
            (
                "captures",
                Json::Obj(vec![
                    (
                        "1",
                        Json::Obj(vec![("name", sc(class_scope(WordClass::Structure)))]),
                    ),
                    ("2", Json::Obj(vec![("name", sc("constant.numeric"))])),
                    (
                        "3",
                        Json::Obj(vec![("name", sc(class_scope(WordClass::Structure)))]),
                    ),
                ]),
            ),
        ]));
    }
    for class in CLASSES {
        let words = KEYWORDS.iter().filter(|k| k.class == class).map(|k| k.word);
        patterns.push(rule(class_scope(class), word_list(words)));
    }
    patterns.push(Json::Obj(vec![
        ("match", s("\\b([a-z][A-Za-z0-9_]*)(?=\\s*\\()")),
        (
            "captures",
            Json::Obj(vec![(
                "1",
                Json::Obj(vec![("name", sc("entity.name.function"))]),
            )]),
        ),
    ]));
    patterns.push(rule(
        "entity.name.type",
        "\\b[A-Z][A-Za-z0-9]*\\b".to_string(),
    ));
    // Symbols that are operators, longest first; the rest are punctuation.
    let mut operators: Vec<&str> = SYMBOLS
        .iter()
        .copied()
        .filter(|sym| OPERATORS.iter().any(|o| o.spelling == *sym))
        .collect();
    operators.sort_by_key(|o| std::cmp::Reverse(o.len()));
    let punctuation: Vec<&str> = SYMBOLS
        .iter()
        .copied()
        .filter(|sym| *sym != "%" && !operators.contains(sym))
        .collect();
    patterns.push(rule(
        "keyword.operator",
        operators
            .iter()
            .map(|o| regex_escape(o))
            .collect::<Vec<_>>()
            .join("|"),
    ));
    patterns.push(rule(
        "punctuation",
        punctuation
            .iter()
            .map(|p| regex_escape(p))
            .collect::<Vec<_>>()
            .join("|"),
    ));

    let json = Json::Obj(vec![
        ("name", s(LANGUAGE_NAME)),
        ("scopeName", sc("source")),
        ("fileTypes", Json::Arr(vec![s(FILE_EXTENSION)])),
        ("patterns", Json::Arr(patterns)),
    ]);
    let mut out = String::new();
    write(&json, 0, &mut out);
    out.push('\n');
    out
}

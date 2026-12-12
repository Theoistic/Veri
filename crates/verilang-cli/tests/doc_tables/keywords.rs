//! The keyword, operator and symbol tables of `verilang_core::syntax`
//! compared with grammar.md sections 2.4, 2.7 and 4.1, and with
//! implementation-guide.md section 5.1.

use super::markdown::{code_spans, document, fenced_blocks, section, table};
use verilang_core::syntax::{
    Grouping, KEYWORDS, OPERATORS, POSITION_WORDS, SYMBOLS, WordClass, word_class,
};

fn grammar() -> String {
    document("grammar.md")
}

/// The class of a row of the table in grammar.md section 2.4.
fn class_named(name: &str) -> WordClass {
    match name {
        "Statement keywords" => WordClass::Statement,
        "Expression keywords" => WordClass::Expression,
        "Structure words" => WordClass::Structure,
        "Operators" => WordClass::Operator,
        "Values" => WordClass::Value,
        "Reserved for stage A2" => WordClass::ReservedForA2,
        other => panic!("grammar.md 2.4: unknown class row {other:?}"),
    }
}

/// The text of `cell` with its code spans taken out.
fn without_spans(cell: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in cell.chars() {
        if c == '`' {
            inside = !inside;
        } else if !inside {
            out.push(c);
        }
    }
    out
}

/// The reserved words of grammar.md section 2.4, row by row.
fn document_keywords(grammar: &str) -> Vec<(String, WordClass)> {
    let words = table(&section(grammar, "2.4 Reserved words"), &["Class", "Words"]);
    let mut out = Vec::new();
    for row in &words.rows {
        let class = class_named(&row[0]);
        let rest = without_spans(&row[1]);
        assert!(
            rest.trim().is_empty(),
            "grammar.md 2.4, row {:?}: text outside code spans: {rest:?}",
            row[0]
        );
        let spans = code_spans(&row[1]);
        assert!(
            !spans.is_empty(),
            "grammar.md 2.4, row {:?}: no words",
            row[0]
        );
        for word in spans {
            assert!(
                !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase()),
                "grammar.md 2.4, row {:?}: {word:?} is not a lower-case word",
                row[0]
            );
            out.push((word, class));
        }
    }
    out
}

fn table_keywords() -> Vec<(String, WordClass)> {
    KEYWORDS
        .iter()
        .map(|k| (k.word.to_string(), k.class))
        .collect()
}

/// Compares two ordered lists and names the first row that differs.
fn assert_same_list<T: PartialEq + std::fmt::Debug>(what: &str, document: &[T], table: &[T]) {
    for (i, (d, t)) in document.iter().zip(table).enumerate() {
        assert_eq!(
            d, t,
            "{what}, entry {i}: the document has {d:?}, the table has {t:?}"
        );
    }
    assert_eq!(
        document.len(),
        table.len(),
        "{what}: the document has {} entries, the table has {}; first unmatched: document {:?}, table {:?}",
        document.len(),
        table.len(),
        document.get(table.len()),
        table.get(document.len())
    );
}

#[test]
fn keywords_match_section_2_4() {
    assert_same_list(
        "KEYWORDS against grammar.md 2.4",
        &document_keywords(&grammar()),
        &table_keywords(),
    );
}

/// The number written as the first word of a sentence.
fn number_word(word: &str) -> usize {
    match word {
        "One" => 1,
        "Two" => 2,
        "Three" => 3,
        other => panic!("grammar.md 2.4: cannot read the number {other:?}"),
    }
}

#[test]
fn position_words_match_section_2_4() {
    let body = section(&grammar(), "2.4 Reserved words");
    let lead = "is not reserved and is recognised only in its own position:";
    let found: Vec<&str> = body.lines().filter(|l| l.contains(lead)).collect();
    assert_eq!(
        found.len(),
        1,
        "grammar.md 2.4: expected one sentence naming the position words, found {found:?}"
    );
    let line = found[0];
    let first = line.split_whitespace().next().unwrap_or_default();
    let n = number_word(first);
    let (_, after) = line
        .split_once(lead)
        .unwrap_or_else(|| panic!("grammar.md 2.4: cannot read {line:?}"));
    let words: Vec<String> = code_spans(after).into_iter().take(n).collect();
    assert_eq!(
        words.len(),
        n,
        "grammar.md 2.4: {line:?} names fewer than {n} words"
    );
    let table: Vec<String> = POSITION_WORDS.iter().map(|w| w.to_string()).collect();
    assert_same_list("POSITION_WORDS against grammar.md 2.4", &words, &table);
}

#[test]
fn words_said_not_to_be_reserved_are_not() {
    let body = section(&grammar(), "2.4 Reserved words");
    let mut seen = 0;
    for line in body.lines() {
        for (i, _) in line.match_indices("` is not reserved") {
            let before = &line[..i];
            let start = before
                .rfind('`')
                .unwrap_or_else(|| panic!("grammar.md 2.4: cannot read {line:?}"));
            let word = &before[start + 1..];
            assert_eq!(
                word_class(word),
                None,
                "grammar.md 2.4 says {word:?} is not reserved"
            );
            seen += 1;
        }
    }
    assert!(
        seen >= 1,
        "grammar.md 2.4: no sentence says a word is not reserved"
    );
}

/// Reads the "Groups" cell of one level of grammar.md section 4.1 and gives
/// the grouping of each operator of the level.
fn groupings(level: u8, cell: &str, operators: &[String]) -> Vec<Grouping> {
    let simple = match cell {
        "To the right" => Some(Grouping::Right),
        "To the left" => Some(Grouping::Left),
        "Prefix" => Some(Grouping::Prefix),
        "Does not repeat" => Some(Grouping::Once),
        "Chains" => Some(Grouping::Chain),
        // Exception: level 12 (`.field`, calls, brackets) has an empty
        // "Groups" cell. A field access is written after its operand.
        "" if level == 12 => Some(Grouping::Postfix),
        _ => None,
    };
    if let Some(g) = simple {
        return vec![g; operators.len()];
    }
    let Some(rest) = cell.strip_prefix("Chains, except ") else {
        panic!("grammar.md 4.1, level {level}: cannot read the Groups cell {cell:?}");
    };
    let except = code_spans(rest);
    let written: Vec<String> = except.iter().map(|s| format!("`{s}`")).collect();
    assert_eq!(
        rest,
        written.join(" and "),
        "grammar.md 4.1, level {level}: cannot read the Groups cell {cell:?}"
    );
    for e in &except {
        assert!(
            operators.contains(e),
            "grammar.md 4.1, level {level}: {e:?} is excepted but not at this level"
        );
    }
    operators
        .iter()
        .map(|o| {
            if except.contains(o) {
                Grouping::Once
            } else {
                Grouping::Chain
            }
        })
        .collect()
}

/// Words in an "Operators" cell of grammar.md section 4.1 that are not
/// operators, and code spans that stand for another spelling.
const OPERATOR_CELL_TEXT: &[(u8, &str)] = &[
    // The minus sign of level 10 is named by its use.
    (10, "(minus sign)"),
    // Calls and brackets are primary forms, not operators.
    (12, "calls, brackets"),
];
const OPERATOR_SPAN_SPELLING: &[(&str, &str)] = &[
    // `.field` is the operator `.` followed by a field name.
    (".field", "."),
];

/// The operators of grammar.md section 4.1: spelling, level, grouping.
fn document_operators(grammar: &str) -> Vec<(String, u8, Grouping)> {
    let levels = table(
        &section(grammar, "4.1 Operators"),
        &["Level", "Operators", "Groups", "Example"],
    );
    let mut out = Vec::new();
    for row in &levels.rows {
        let (number, note) = row[0].split_once(' ').unwrap_or((&row[0], ""));
        let level: u8 = number
            .parse()
            .unwrap_or_else(|_| panic!("grammar.md 4.1: cannot read the level {:?}", row[0]));
        assert!(
            ["", "(loosest)", "(tightest)"].contains(&note),
            "grammar.md 4.1: cannot read the level {:?}",
            row[0]
        );
        let rest = without_spans(&row[1]);
        let rest = rest.trim().trim_start_matches(',').trim();
        let allowed = OPERATOR_CELL_TEXT
            .iter()
            .find(|(l, _)| *l == level)
            .map_or("", |(_, t)| *t);
        let separators_only = rest.chars().all(|c| c == ',' || c == ' ');
        assert!(
            rest == allowed || (allowed.is_empty() && separators_only),
            "grammar.md 4.1, level {level}: text outside code spans: {rest:?}"
        );
        let spellings: Vec<String> = code_spans(&row[1])
            .into_iter()
            .map(|s| {
                OPERATOR_SPAN_SPELLING
                    .iter()
                    .find(|(span, _)| *span == s)
                    .map_or(s.clone(), |(_, spelling)| spelling.to_string())
            })
            .collect();
        assert!(
            !spellings.is_empty(),
            "grammar.md 4.1, level {level}: no operators"
        );
        let groups = groupings(level, &row[2], &spellings);
        for (s, g) in spellings.into_iter().zip(groups) {
            out.push((s, level, g));
        }
    }
    out
}

#[test]
fn operators_match_section_4_1() {
    let table: Vec<(String, u8, Grouping)> = OPERATORS
        .iter()
        .map(|o| (o.spelling.to_string(), o.level, o.grouping))
        .collect();
    assert_same_list(
        "OPERATORS against grammar.md 4.1",
        &document_operators(&grammar()),
        &table,
    );
}

/// The symbols of the fenced block in grammar.md section 2.7. Each line is
/// a run of symbols separated by spaces, then an optional description that
/// begins with the first token containing a letter.
fn document_symbols(grammar: &str) -> Vec<String> {
    let blocks = fenced_blocks(&section(grammar, "2.7 Symbols"));
    assert_eq!(blocks.len(), 1, "grammar.md 2.7: expected one fenced block");
    let mut out = Vec::new();
    for line in blocks[0].lines() {
        let mut symbols = Vec::new();
        for token in line.split_whitespace() {
            if token.chars().any(|c| c.is_ascii_alphanumeric()) {
                break;
            }
            assert!(
                token.chars().all(|c| c.is_ascii_punctuation()),
                "grammar.md 2.7: cannot read {token:?} in {line:?}"
            );
            symbols.push(token.to_string());
        }
        assert!(
            !symbols.is_empty(),
            "grammar.md 2.7: no symbol in the line {line:?}"
        );
        out.extend(symbols);
    }
    out
}

#[test]
fn symbols_match_section_2_7() {
    let table: Vec<String> = SYMBOLS.iter().map(|s| s.to_string()).collect();
    assert_same_list(
        "SYMBOLS against grammar.md 2.7",
        &document_symbols(&grammar()),
        &table,
    );
}

#[test]
fn every_operator_is_a_keyword_or_a_symbol() {
    for o in OPERATORS {
        if o.spelling.chars().all(|c| c.is_ascii_lowercase()) {
            assert!(
                word_class(o.spelling).is_some(),
                "operator {:?} at level {} is not in KEYWORDS",
                o.spelling,
                o.level
            );
        } else {
            assert!(
                SYMBOLS.contains(&o.spelling),
                "operator {:?} at level {} is not in SYMBOLS",
                o.spelling,
                o.level
            );
        }
    }
    for k in KEYWORDS.iter().filter(|k| k.class == WordClass::Operator) {
        assert!(
            OPERATORS.iter().any(|o| o.spelling == k.word),
            "{:?} is an operator word but not in OPERATORS",
            k.word
        );
    }
}

/// Every text in double quotes in the fenced blocks of grammar.md sections
/// 3 and 4, in order.
fn quoted_in_productions(grammar: &str) -> Vec<String> {
    let mut out = Vec::new();
    for heading in ["3. Statements", "4. Expressions"] {
        for block in fenced_blocks(&section(grammar, heading)) {
            for line in block.lines() {
                let parts: Vec<&str> = line.split('"').collect();
                assert!(
                    parts.len() % 2 == 1,
                    "grammar.md {heading}: unbalanced quotes in {line:?}"
                );
                out.extend(parts.iter().skip(1).step_by(2).map(|s| s.to_string()));
            }
        }
    }
    out
}

/// Words in quotes in the productions that begin with a capital letter: the
/// type names with a form of their own (grammar.md section 4.5).
const QUOTED_TYPE_NAMES: &[&str] = &["Map", "Quantity", "Money"];

#[test]
fn quoted_words_of_the_productions_are_keywords() {
    let quoted = quoted_in_productions(&grammar());
    assert!(
        !quoted.is_empty(),
        "grammar.md 3 and 4: no quoted text found"
    );
    for q in &quoted {
        if !q.is_empty() && q.chars().all(|c| c.is_ascii_lowercase()) {
            assert!(
                word_class(q).is_some() || POSITION_WORDS.contains(&q.as_str()),
                "grammar.md 3 or 4 uses {q:?}, which is neither in KEYWORDS nor in POSITION_WORDS"
            );
        } else if QUOTED_TYPE_NAMES.contains(&q.as_str()) {
        } else {
            assert!(
                SYMBOLS.contains(&q.as_str()),
                "grammar.md 3 or 4 uses {q:?}, which is not a word, a listed type name or a symbol"
            );
        }
    }
    for k in KEYWORDS
        .iter()
        .filter(|k| k.class != WordClass::ReservedForA2)
    {
        assert!(
            quoted.iter().any(|q| q == k.word),
            "{:?} is in KEYWORDS but no production of grammar.md 3 or 4 uses it",
            k.word
        );
    }
    for w in POSITION_WORDS {
        assert!(
            quoted.iter().any(|q| q == w),
            "{w:?} is in POSITION_WORDS but no production of grammar.md 3 or 4 uses it"
        );
    }
}

/// The code spans of the bullet in implementation-guide.md section 5.1
/// that begins with `lead`.
fn guide_bullet(body: &str, lead: &str) -> Vec<String> {
    let found: Vec<&str> = body.lines().filter(|l| l.starts_with(lead)).collect();
    assert_eq!(
        found.len(),
        1,
        "implementation-guide.md 5.1: expected one bullet starting {lead:?}"
    );
    let (_, list) = found[0]
        .split_once(": ")
        .unwrap_or_else(|| panic!("implementation-guide.md 5.1: cannot read {:?}", found[0]));
    code_spans(list)
}

fn sorted(mut words: Vec<String>) -> Vec<String> {
    words.sort();
    words
}

fn words_of(class: WordClass) -> Vec<String> {
    KEYWORDS
        .iter()
        .filter(|k| k.class == class)
        .map(|k| k.word.to_string())
        .collect()
}

#[test]
fn implementation_guide_lists_the_same_words() {
    let body = section(&document("implementation-guide.md"), "5.1 Keywords");
    // The guide lists the words in its own order, so the lists are compared
    // as sets; each must hold every word once.
    for (lead, class) in [
        ("- **Statement keywords**", WordClass::Statement),
        ("- **Expression keywords**", WordClass::Expression),
    ] {
        let guide = guide_bullet(&body, lead);
        let mut unique = sorted(guide.clone());
        unique.dedup();
        assert_eq!(
            unique.len(),
            guide.len(),
            "implementation-guide.md 5.1 {lead}: a word is listed twice"
        );
        assert_same_list(
            &format!("implementation-guide.md 5.1 {lead} against KEYWORDS (sorted)"),
            &unique,
            &sorted(words_of(class)),
        );
    }
}

#[test]
#[should_panic(expected = "cannot read the Groups cell")]
fn an_unknown_groups_cell_is_a_failure() {
    groupings(3, "Sideways", &["and".to_string()]);
}

#[test]
#[should_panic(expected = "no symbol in the line")]
fn an_unreadable_symbol_line_is_a_failure() {
    document_symbols("### 2.7 Symbols\n\n```\n+  -   arithmetic\nsymbols follow\n```\n");
}

#[test]
#[should_panic(expected = "text outside code spans")]
fn a_word_outside_a_code_span_is_a_failure() {
    document_keywords(
        "### 2.4 Reserved words\n\n| Class | Words |\n| --- | --- |\n| Values | `true` false |\n",
    );
}

#[test]
#[should_panic(expected = "unknown class row")]
fn an_unknown_class_is_a_failure() {
    document_keywords(
        "### 2.4 Reserved words\n\n| Class | Words |\n| --- | --- |\n| Colours | `red` |\n",
    );
}

//! The error table and the slips compared with output.md section 5,
//! "Errors", grammar.md section 2.8, "Slips", and units.md section 8.
//!
//! Every expected value is read from the documents when the test runs. A
//! code span in a Message or Hint cell is a fixed text, unless one of the
//! short lists below names it with its reason.

use std::cell::RefCell;

use super::markdown::{Table, code_spans, document, section, table};
use verilang_core::syntax::{ERRORS, ErrorInfo, ErrorKind, FUNCTION_ALIASES, Phase, SLIPS};

/// The three tables of output.md section 5, by heading, with their phase.
const PHASE_TABLES: &[(&str, Phase)] = &[
    ("Reading the program", Phase::Reading),
    ("Checking the program", Phase::Checking),
    ("Running the program", Phase::Running),
];

/// Code spans in a Message or Hint cell that are not a text of their own:
/// kind, column, span, and why.
const NOT_TEXTS: &[(&str, &str, &str, &str)] = &[
    (
        "unexpected_character",
        "Hint",
        "@",
        "an example of a character that has no hint",
    ),
    (
        "unexpected_character",
        "Hint",
        "~",
        "an example of a character that has no hint",
    ),
    (
        "expected",
        "Message",
        "N",
        "names the number meant in `to N digits`",
    ),
    (
        "expected",
        "Message",
        "to N digits",
        "the form whose number is meant",
    ),
    (
        "expected",
        "Message",
        "prove",
        "the statement after which the third message is used",
    ),
    (
        "expected",
        "Message",
        "all",
        "the form a claim after `prove` must take",
    ),
    (
        "expected",
        "Hint",
        "prove",
        "the statement after which the hint is given",
    ),
    (
        "expected",
        "Hint",
        "for",
        "the word at which the second hint is given",
    ),
    (
        "expected",
        "Hint",
        "of",
        "the word at which the sixth hint is given",
    ),
    (
        "expected",
        "Hint",
        "not",
        "the word at which the seventh hint is given",
    ),
    (
        "expected",
        "Hint",
        "mod",
        "a word whose call takes the hint of the function names",
    ),
    (
        "expected",
        "Hint",
        "div",
        "a word whose call takes the hint of the function names",
    ),
    (
        "unclosed_bracket",
        "Message",
        "[",
        "a bracket the `likewise for` clause puts in place of `(`",
    ),
    (
        "unclosed_bracket",
        "Message",
        "{",
        "a bracket the `likewise for` clause puts in place of `(`",
    ),
    (
        "chain_not_allowed",
        "Message",
        "!=",
        "a token that is filled in for `…`",
    ),
    (
        "chain_not_allowed",
        "Message",
        "contains",
        "a token that is filled in for `…`",
    ),
    (
        "side_by_side",
        "Hint",
        "[",
        "the token before which the second hint is given",
    ),
    (
        "side_by_side",
        "Hint",
        "if",
        "the word before which the third hint is given",
    ),
    (
        "side_by_side",
        "Hint",
        "count",
        "a form whose binder the third hint is for",
    ),
    (
        "side_by_side",
        "Hint",
        "find",
        "a form whose binder the third hint is for",
    ),
    (
        "not_a_unit",
        "Hint",
        "solve … for x",
        "the condition for the first hint",
    ),
    (
        "not_a_unit",
        "Hint",
        "offset(",
        "the condition for the first hint",
    ),
    (
        "unit_or_name",
        "Hint",
        "add brackets: (10 km) / h",
        "the hint filled in from a program, as an example",
    ),
    (
        "wrong_type",
        "Hint",
        "write text(5)",
        "the hint filled in from a program, as an example",
    ),
    (
        "unknown_field",
        "Hint",
        "solve",
        "the form whose result the second hint is for",
    ),
    (
        "wrong_type",
        "Hint",
        "solve",
        "the form whose result the third hint is for",
    ),
    (
        "wrong_type",
        "Hint",
        "get",
        "the function the third hint is for",
    ),
    (
        "wrong_argument_count",
        "Message",
        "1 argument",
        "a note that a count of one is singular",
    ),
    (
        "out_of_steps",
        "Message",
        "count",
        "a form the `likewise for` clause puts in place of `find`",
    ),
    (
        "out_of_steps",
        "Message",
        "all",
        "a form the `likewise for` clause puts in place of `find`",
    ),
    (
        "out_of_steps",
        "Message",
        "some",
        "a form the `likewise for` clause puts in place of `find`",
    ),
    (
        "out_of_steps",
        "Message",
        "prove",
        "a form the `likewise for` clause puts in place of `find`",
    ),
];

/// Code spans that continue the previous text after `or`: kind, column, span,
/// and the start of the previous text that the span leaves out.
/// `did you mean: let …` or `answer …` is read as two hints.
const CONTINUED: &[(&str, &str, &str, &str)] = &[
    (
        "missing_statement_keyword",
        "Hint",
        "answer …",
        "did you mean: ",
    ),
    (
        "missing_statement_keyword",
        "Hint",
        "check …",
        "did you mean: ",
    ),
];

/// Cells that end with `likewise for` and a list: kind, column, and the word
/// of the last text before the clause that each listed span replaces. The
/// texts made this way follow the last one, in the order of the list. A span
/// after the clause that equals a text already made is the document writing
/// it out in full, and is not counted twice.
const LIKEWISE: &[(&str, &str, &str)] = &[
    ("unclosed_bracket", "Message", "("),
    ("out_of_steps", "Message", "find"),
];

/// Hint cells that refer to another document instead of giving texts: kind,
/// and the reference the cell must contain. These kinds hold no hints of
/// their own for those cases: the slips are in `SLIPS`, and the names of
/// units.md section 8 are in the unit table.
const HINTS_ELSEWHERE: &[(&str, &str)] = &[
    ("slip", "(grammar.md) section 2.8, Slips"),
    (
        "unknown_unit",
        "(units.md) section 8, Names that are rejected with a hint",
    ),
    ("unknown_function", "the table of function names below"),
];

/// Code spans in a Written cell of a slip table that are not a spelling:
/// the hint of the row, the span, and why.
const SLIP_NOT_WRITTEN: &[(&str, &str, &str)] = &[
    ("use not", "=", "the character that must not follow"),
    (
        "write 5 - -3, or put a space before -- to start a comment",
        "5--3",
        "an example of the slip in a program",
    ),
    ("use mod", "15%3", "an example of the slip in a program"),
    ("use mod", "a % b", "an example of the slip in a program"),
    (
        "write: xs contains x",
        "is",
        "a word of the slip, named to explain it",
    ),
    (
        "write: xs contains x",
        "in",
        "a word of the slip, named to explain it",
    ),
    (
        "use degC, degF",
        "°C",
        "an example of the slip in a program",
    ),
    (
        "use degC, degF",
        "°F",
        "an example of the slip in a program",
    ),
];

/// Code spans in output.md section 5, outside its fenced blocks, that have
/// the form of a kind name (lower-case letters and underscores, with at
/// least one underscore) and are not a kind.
const NOT_KINDS: &[(&str, &str)] = &[
    ("index_of", "a function name of another language"),
    ("find_index", "a function name of another language"),
];

fn errors_section() -> String {
    section(&document("output.md"), "5. Errors")
}

/// The table of one phase, and its section text.
fn phase_table(errors: &str, heading: &str) -> (String, Table) {
    let text = section(errors, heading);
    let found = table(&text, &["Kind", "Message", "Hint"]);
    (text, found)
}

/// The kind named by a Kind cell, which must be one code span and nothing else.
fn kind_cell(cell: &str, heading: &str) -> String {
    let spans = code_spans(cell);
    assert!(
        spans.len() == 1 && cell == format!("`{}`", spans[0]),
        "in {heading:?}, the Kind cell {cell:?} is not a single code span"
    );
    spans[0].clone()
}

fn row_of(name: &str) -> &'static ErrorInfo {
    let kind = ErrorKind::from_name(name)
        .unwrap_or_else(|| panic!("the document's kind {name:?} is not in ERRORS"));
    kind.info()
}

/// Marks the use of an entry of an exception list, once at most.
fn mark(used: &RefCell<Vec<usize>>, at: usize, what: &str) {
    let mut used = used.borrow_mut();
    assert!(!used.contains(&at), "{what} is matched more than once");
    used.push(at);
}

/// The fixed texts of a Message or Hint cell, in order.
fn texts_of_cell(
    kind: &str,
    column: &str,
    cell: &str,
    not_texts: &RefCell<Vec<usize>>,
    continued: &RefCell<Vec<usize>>,
    likewise: &RefCell<Vec<usize>>,
) -> Vec<String> {
    let not_text = |span: &str| {
        NOT_TEXTS
            .iter()
            .position(|(k, c, s, _)| *k == kind && *c == column && *s == span)
    };
    let (before, after) = match cell.split_once("likewise for") {
        Some((before, after)) => (before, Some(after)),
        None => (cell, None),
    };
    let mut texts: Vec<String> = Vec::new();
    for span in code_spans(before) {
        if let Some(at) = not_text(&span) {
            mark(
                not_texts,
                at,
                &format!("the exception {kind}/{column}/{span:?}"),
            );
        } else if let Some(at) = CONTINUED
            .iter()
            .position(|(k, c, s, _)| *k == kind && *c == column && *s == span)
        {
            mark(
                continued,
                at,
                &format!("the continuation {kind}/{column}/{span:?}"),
            );
            let start = CONTINUED[at].3;
            let previous = texts.last().unwrap_or_else(|| {
                panic!("{kind}/{column}: {span:?} continues a text, but none comes before")
            });
            assert!(
                previous.starts_with(start),
                "{kind}/{column}: {span:?} continues {start:?}, but the text before is {previous:?}"
            );
            texts.push(format!("{start}{span}"));
        } else {
            texts.push(span);
        }
    }
    let rule = LIKEWISE
        .iter()
        .position(|(k, c, _)| *k == kind && *c == column);
    match (after, rule) {
        (None, None) => {}
        (Some(_), None) => panic!(
            "{kind}/{column}: the cell has a `likewise for` clause that LIKEWISE does not name: {cell:?}"
        ),
        (None, Some(_)) => {
            panic!("{kind}/{column}: LIKEWISE names this cell, but it has no `likewise for` clause")
        }
        (Some(after), Some(at)) => {
            mark(
                likewise,
                at,
                &format!("the likewise rule for {kind}/{column}"),
            );
            let word = LIKEWISE[at].2;
            let base = texts
                .last()
                .unwrap_or_else(|| panic!("{kind}/{column}: no text before `likewise for`"))
                .clone();
            assert_eq!(
                base.matches(word).count(),
                1,
                "{kind}/{column}: the text before `likewise for`, {base:?}, must hold {word:?} once"
            );
            let mut made: Vec<String> = Vec::new();
            for span in code_spans(after) {
                if made.contains(&span) {
                    continue;
                }
                let at = not_text(&span).unwrap_or_else(|| {
                    panic!(
                        "{kind}/{column}: after `likewise for`, {span:?} is neither a listed \
                         replacement for {word:?} nor a text made from one"
                    )
                });
                mark(
                    not_texts,
                    at,
                    &format!("the exception {kind}/{column}/{span:?}"),
                );
                made.push(base.replacen(word, &span, 1));
            }
            assert!(
                !made.is_empty(),
                "{kind}/{column}: `likewise for` lists nothing"
            );
            texts.extend(made);
        }
    }
    texts
}

/// Whether `text` is `pattern` with each `…` filled in by something not empty.
fn fits(pattern: &str, text: &str) -> bool {
    match pattern.split_once('…') {
        None => pattern == text,
        Some((head, tail)) => {
            let Some(rest) = text.strip_prefix(head) else {
                return false;
            };
            rest.char_indices()
                .skip(1)
                .map(|(at, _)| at)
                .chain(std::iter::once(rest.len()))
                .any(|at| !rest.is_empty() && fits(tail, &rest[at..]))
        }
    }
}

/// The spellings of a Written cell of a slip table, whose row has `hint`.
fn slip_written(cell: &str, hint: &str, used: &mut Vec<usize>) -> Vec<String> {
    let mut out = Vec::new();
    for span in code_spans(cell) {
        match SLIP_NOT_WRITTEN
            .iter()
            .position(|(h, s, _)| *h == hint && *s == span)
        {
            Some(at) => {
                assert!(
                    !used.contains(&at),
                    "the slip exception {hint:?}/{span:?} is matched more than once"
                );
                used.push(at);
            }
            None => out.push(span),
        }
    }
    assert!(
        !out.is_empty(),
        "the slip row with hint {hint:?} names no spelling"
    );
    out
}

/// The one code span that is the whole of a cell.
fn whole_span(cell: &str, what: &str) -> String {
    let spans = code_spans(cell);
    assert!(
        spans.len() == 1 && cell == format!("`{}`", spans[0]),
        "{what}: the cell {cell:?} is not a single code span"
    );
    spans[0].clone()
}

#[test]
fn the_kinds_are_those_of_the_three_tables_in_order() {
    let errors = errors_section();
    let mut all: Vec<String> = Vec::new();
    for (heading, phase) in PHASE_TABLES {
        let (_, found) = phase_table(&errors, heading);
        let documented: Vec<String> = found
            .column("Kind")
            .iter()
            .map(|cell| kind_cell(cell, heading))
            .collect();
        let held: Vec<String> = ERRORS
            .iter()
            .filter(|row| row.phase == *phase)
            .map(|row| row.name.to_string())
            .collect();
        assert_eq!(
            held, documented,
            "the kinds of phase {phase:?} differ from the table {heading:?}"
        );
        all.extend(documented);
    }
    let held: Vec<String> = ERRORS.iter().map(|row| row.name.to_string()).collect();
    assert_eq!(held, all, "ERRORS differs from the three tables together");
}

#[test]
fn messages_and_hints_are_those_of_the_tables() {
    let errors = errors_section();
    let not_texts = RefCell::new(Vec::new());
    let continued = RefCell::new(Vec::new());
    let likewise = RefCell::new(Vec::new());
    let mut elsewhere = Vec::new();
    for (heading, _) in PHASE_TABLES {
        let (_, found) = phase_table(&errors, heading);
        for cells in &found.rows {
            let name = kind_cell(&cells[0], heading);
            let row = row_of(&name);
            for (column, cell, held) in [
                ("Message", &cells[1], row.messages),
                ("Hint", &cells[2], row.hints),
            ] {
                let documented =
                    texts_of_cell(&name, column, cell, &not_texts, &continued, &likewise);
                let held: Vec<String> = held.iter().map(|t| t.to_string()).collect();
                assert_eq!(
                    held, documented,
                    "the {column} texts of {name:?} differ from its row in {heading:?}"
                );
            }
            if let Some(at) = HINTS_ELSEWHERE.iter().position(|(k, _)| *k == name) {
                let reference = HINTS_ELSEWHERE[at].1;
                assert!(
                    cells[2].contains(reference),
                    "the Hint cell of {name:?} no longer refers to {reference:?}: {:?}",
                    cells[2]
                );
                elsewhere.push(at);
            }
            assert!(!row.messages.is_empty(), "{name:?} has no message");
        }
    }
    let unused = |used: &RefCell<Vec<usize>>, len: usize| -> Vec<usize> {
        (0..len).filter(|at| !used.borrow().contains(at)).collect()
    };
    let stale: Vec<_> = unused(&not_texts, NOT_TEXTS.len())
        .into_iter()
        .map(|at| NOT_TEXTS[at])
        .collect();
    assert!(
        stale.is_empty(),
        "NOT_TEXTS entries match no span: {stale:?}"
    );
    let stale: Vec<_> = unused(&continued, CONTINUED.len())
        .into_iter()
        .map(|at| CONTINUED[at])
        .collect();
    assert!(
        stale.is_empty(),
        "CONTINUED entries match no span: {stale:?}"
    );
    let stale: Vec<_> = unused(&likewise, LIKEWISE.len())
        .into_iter()
        .map(|at| LIKEWISE[at])
        .collect();
    assert!(
        stale.is_empty(),
        "LIKEWISE entries match no cell: {stale:?}"
    );
    assert_eq!(
        elsewhere.len(),
        HINTS_ELSEWHERE.len(),
        "a HINTS_ELSEWHERE entry matches no row"
    );
    // The slips' hints live in SLIPS, so the row of `slip` holds none.
    assert!(
        row_of("slip").hints.is_empty(),
        "the hints of slip belong in SLIPS"
    );
}

#[test]
fn the_errors_with_no_place_are_those_of_line_1() {
    let errors = errors_section();
    let lines = table(&errors, &["Line", "Content"]);
    let cell = lines
        .rows
        .iter()
        .find(|row| row[0] == "1")
        .unwrap_or_else(|| panic!("the table of error lines has no row 1"))[1]
        .as_str();
    let (_, rest) = cell
        .split_once("An error with no place reads `error` alone:")
        .unwrap_or_else(|| panic!("line 1 no longer says which errors have no place: {cell:?}"));
    let (none, every_other) = rest
        .split_once("Every other error")
        .unwrap_or_else(|| panic!("line 1 no longer has `Every other error`: {cell:?}"));
    // The sentence lists them in its own order, not that of the tables, so
    // both sides are sorted; a name written twice still fails.
    let mut documented = code_spans(none);
    documented.sort();
    let mut held: Vec<String> = ERRORS
        .iter()
        .filter(|row| !row.has_place)
        .map(|row| row.name.to_string())
        .collect();
    held.sort();
    assert_eq!(
        held, documented,
        "the errors with no place differ from line 1"
    );
    for name in code_spans(every_other) {
        assert!(
            row_of(&name).has_place,
            "line 1 says {name:?} has a place, but has_place is false"
        );
    }
}

#[test]
fn the_slips_are_those_of_grammar_2_8() {
    let text = section(&document("grammar.md"), "2.8 Slips");
    let found = table(&text, &["Written", "Hint"]);
    let mut used = Vec::new();
    let documented: Vec<(Vec<String>, String)> = found
        .rows
        .iter()
        .enumerate()
        .map(|(at, cells)| {
            let hint = whole_span(&cells[1], &format!("grammar.md 2.8, row {}", at + 1));
            (slip_written(&cells[0], &hint, &mut used), hint)
        })
        .collect();
    let held: Vec<(Vec<String>, String)> = SLIPS
        .iter()
        .map(|slip| {
            (
                slip.written.iter().map(|w| w.to_string()).collect(),
                slip.hint.to_string(),
            )
        })
        .collect();
    for (at, (h, d)) in held.iter().zip(&documented).enumerate() {
        assert_eq!(
            h,
            d,
            "SLIPS entry {} differs from grammar.md 2.8 row {}",
            at + 1,
            at + 1
        );
    }
    assert_eq!(
        held.len(),
        documented.len(),
        "SLIPS has a different number of rows"
    );
    let stale: Vec<_> = (0..SLIP_NOT_WRITTEN.len())
        .filter(|at| !used.contains(at))
        .map(|at| SLIP_NOT_WRITTEN[at])
        .collect();
    assert!(
        stale.is_empty(),
        "SLIP_NOT_WRITTEN entries match no span: {stale:?}"
    );
}

#[test]
fn units_md_section_8_agrees() {
    let text = section(
        &document("units.md"),
        "8. Names that are rejected with a hint",
    );
    // The slip rows of its table carry the hints of SLIPS.
    let found = table(&text, &["Written", "Error", "Hint"]);
    let mut used = Vec::new();
    let mut slips = 0;
    for (at, cells) in found.rows.iter().enumerate() {
        let what = format!("units.md 8, row {}", at + 1);
        let error = whole_span(&cells[1], &what);
        row_of(&error);
        if error != "slip" {
            continue;
        }
        slips += 1;
        let hint = whole_span(&cells[2], &what);
        let written = slip_written(&cells[0], &hint, &mut used);
        let slip = SLIPS
            .iter()
            .find(|slip| slip.written == written.as_slice())
            .unwrap_or_else(|| panic!("{what}: no slip in SLIPS is written {written:?}"));
        assert_eq!(slip.hint, hint, "{what}: the hint differs from SLIPS");
    }
    assert!(slips > 0, "units.md 8 has no slip rows");

    // The first sentence gives the message of unknown_unit.
    let message = row_of("unknown_unit").messages[0];
    assert!(
        text.contains(&format!("`unknown_unit` (`{message}`)")),
        "units.md 8 does not give the message of unknown_unit as {message:?}"
    );

    // The two numbered lists: the hints of unknown_unit after the table's,
    // then the hints of not_a_unit.
    let mut lists: Vec<Vec<&str>> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        let numbered = line
            .split_once(". ")
            .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if numbered {
            if !open {
                lists.push(Vec::new());
            }
            if let Some(list) = lists.last_mut() {
                list.push(line);
            }
        }
        open = numbered;
    }
    assert_eq!(lists.len(), 2, "units.md 8 must have two numbered lists");
    let unknown = row_of("unknown_unit").hints;
    let not_a_unit = row_of("not_a_unit").hints;
    assert_eq!(
        lists[0].len(),
        unknown.len() + 1,
        "the first list of units.md 8 must be the table's hint and then those of unknown_unit"
    );
    assert!(
        lists[0][0].contains("table"),
        "the first item of units.md 8 must be the hint in the table: {:?}",
        lists[0][0]
    );
    assert_eq!(
        lists[1].len(),
        not_a_unit.len(),
        "the second list of units.md 8 must be the hints of not_a_unit"
    );
    let items = lists[0][1..]
        .iter()
        .zip(unknown)
        .chain(lists[1].iter().zip(not_a_unit));
    for (item, hint) in items {
        assert!(
            code_spans(item).iter().any(|span| fits(hint, span)),
            "the units.md 8 item {item:?} gives no hint of the form {hint:?}"
        );
    }
}

#[test]
fn the_bullets_of_reading_agree_with_the_hints() {
    let errors = errors_section();
    let (text, _) = phase_table(&errors, "Reading the program");
    let bullets: Vec<&str> = text.lines().filter(|l| l.starts_with("- ")).collect();
    assert!(!bullets.is_empty(), "the reading section has no bullets");
    // A span of a bullet that starts as a hint of unknown_unit or not_a_unit
    // starts, up to its first `…`, must be that hint filled in.
    for name in ["unknown_unit", "not_a_unit"] {
        let mut matched = 0;
        for hint in row_of(name).hints {
            // A hint that fills nothing in is a fixed text, matched elsewhere.
            let Some((start, _)) = hint.split_once('…') else {
                continue;
            };
            for bullet in &bullets {
                for span in code_spans(bullet) {
                    if span.starts_with(start) {
                        assert!(
                            fits(hint, &span),
                            "the bullet span {span:?} does not fit the hint {hint:?} of {name}"
                        );
                        matched += 1;
                    }
                }
            }
        }
        assert!(matched > 0, "no bullet gives a hint of {name}");
    }
    // In the bullet on slips, a span in brackets is the hint of a slip.
    let slip_bullets: Vec<&&str> = bullets
        .iter()
        .filter(|b| b.contains("slips of [grammar.md]"))
        .collect();
    assert_eq!(slip_bullets.len(), 1, "expected one bullet on the slips");
    let mut hints = 0;
    for piece in slip_bullets[0].split(" (`").skip(1) {
        let (hint, _) = piece
            .split_once("`)")
            .unwrap_or_else(|| panic!("a bracketed span in the slips bullet is not closed"));
        assert!(
            SLIPS.iter().any(|slip| slip.hint == hint),
            "the slips bullet gives {hint:?}, which is no hint in SLIPS"
        );
        hints += 1;
    }
    assert!(hints > 0, "the slips bullet gives no hint");
}

#[test]
fn kind_names_are_well_formed_and_every_named_kind_exists() {
    for row in ERRORS {
        assert!(
            !row.name.is_empty()
                && row.name.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                && !row.name.starts_with('_')
                && !row.name.ends_with('_'),
            "the kind name {:?} is not lower case with underscores",
            row.name
        );
    }
    let errors = errors_section();
    let mut fenced = false;
    let mut used = Vec::new();
    for line in errors.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        for span in code_spans(line) {
            let looks_like_a_kind =
                span.contains('_') && span.chars().all(|c| c.is_ascii_lowercase() || c == '_');
            if !looks_like_a_kind || ErrorKind::from_name(&span).is_some() {
                continue;
            }
            let at = NOT_KINDS
                .iter()
                .position(|(s, _)| *s == span)
                .unwrap_or_else(|| {
                    panic!("output.md section 5 names {span:?}, which is no kind: {line:?}")
                });
            used.push(at);
        }
    }
    let stale: Vec<_> = (0..NOT_KINDS.len())
        .filter(|at| !used.contains(at))
        .map(|at| NOT_KINDS[at])
        .collect();
    assert!(
        stale.is_empty(),
        "NOT_KINDS entries match no span: {stale:?}"
    );
}

#[test]
fn fits_fills_in_each_mark() {
    assert!(fits("did you mean: …", "did you mean: km"));
    assert!(fits("to multiply write: … * …", "to multiply write: 3 * x"));
    assert!(!fits("did you mean: …", "did you mean: "));
    assert!(!fits(
        "for inches write: … inch",
        "for inches write: 5 inches"
    ));
    assert!(fits("plain", "plain"));
}

#[test]
fn the_function_aliases_are_those_of_the_table() {
    let text = section(&errors_section(), "Checking the program");
    let found = table(&text, &["Written", "Hint"]);
    let documented: Vec<(Vec<String>, String)> = found
        .rows
        .iter()
        .enumerate()
        .map(|(at, cells)| {
            let what = format!("the function names, row {}", at + 1);
            (code_spans(&cells[0]), whole_span(&cells[1], &what))
        })
        .collect();
    let held: Vec<(Vec<String>, String)> = FUNCTION_ALIASES
        .iter()
        .map(|row| {
            (
                row.written.iter().map(|w| w.to_string()).collect(),
                row.hint.to_string(),
            )
        })
        .collect();
    assert_eq!(held, documented, "FUNCTION_ALIASES differs from output.md");
}

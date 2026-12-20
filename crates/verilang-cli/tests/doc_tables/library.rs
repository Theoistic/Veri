//! The library table compared with library.md, and its costs with the step
//! table of the implementation guide, section 6.5.

use std::collections::{BTreeMap, BTreeSet};

use super::markdown::{code_spans, document, section, table, tables};
use verilang_core::library::{Cost, FUNCTIONS, Stated};
use verilang_core::syntax::Delivery;

/// The header of every function table in library.md.
const HEADER: [&str; 4] = ["Function", "Gives", "Notes", "Source"];

/// Rows of the Delivery table (section 9) that do not say which sections
/// arrive when, matched by their whole Functions cell.
const DELIVERY_EXCEPTIONS: &[(&str, &str)] = &[
    (
        "`sin`, `cos`, `exp`, `log` and `sqrt` inside `estimate`",
        "the use inside estimate, checked against the paragraph in section 6",
    ),
    (
        "The exact values of `pi` and `exp(1)`",
        "values that algebra makes exact, not functions",
    ),
];

/// Code spans of the first sentence of "Inside `estimate`" that are not
/// functions.
const ESTIMATE_EXCEPTIONS: &[(&str, &str)] = &[("estimate", "the keyword itself")];

/// Rows of the step table that begin "The library cost of" and name
/// something other than library functions, matched by their whole What cell.
const COST_EXCEPTIONS: &[(&str, &str)] = &[
    (
        "The library cost of `get`, `first`, `last` and `length` on a list, range, set or map (`get` on a map below), and of `sum`, `min` and `max` of a range, which are computed in closed form",
        "a cost chosen by the kind of the argument, not by the row: text and lists share rows",
    ),
    (
        "The library cost of `contains` on a range",
        "contains is an operator, not a function",
    ),
    (
        "The library cost of `contains` on a set or map of `n` items, and of `get` on a map",
        "contains is an operator, and get on a map shares the ordinary cost class",
    ),
];

/// Code spans in a step row that are not function names: the row, the span
/// and why.
const COST_SPAN_EXCEPTIONS: &[(&str, &str, &str)] = &[(
    "The library cost of `sort` on `n` items",
    "n",
    "the number of items, not a function",
)];

/// Names written as calls in code spans of library.md that are not library
/// functions.
const NAME_EXCEPTIONS: &[(&str, &str)] = &[(
    "label",
    "a program's own define, in the example of remembered results in section 7",
)];

/// One row of a function table in library.md.
struct DocRow {
    /// The number of the section that holds it.
    section: u32,
    /// The row as written, for messages.
    line: String,
    /// Its forms: name, signature and result.
    forms: Vec<(String, String, String)>,
    /// Its Notes cell.
    notes: String,
}

/// The number and full heading text of every level-2 section.
fn numbered_sections(doc: &str) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    let mut fenced = false;
    for line in doc.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        let Some(title) = line.strip_prefix("## ").filter(|_| !fenced) else {
            continue;
        };
        let (number, _) = title
            .split_once(". ")
            .unwrap_or_else(|| panic!("the heading {title:?} has no number"));
        let number = number
            .parse()
            .unwrap_or_else(|_| panic!("the heading {title:?} has no number"));
        out.push((number, title.trim().to_string()));
    }
    out
}

/// The heading text of the one level-2 section with this name after its
/// number.
fn heading_named(doc: &str, name: &str) -> String {
    let found: Vec<String> = numbered_sections(doc)
        .into_iter()
        .filter(|(n, t)| *t == format!("{n}. {name}"))
        .map(|(_, t)| t)
        .collect();
    assert_eq!(found.len(), 1, "expected one section called {name:?}");
    found[0].clone()
}

/// The code spans of a cell that holds code spans separated by commas and
/// nothing else. Any other form fails.
fn spans_only(cell: &str, line: &str) -> Vec<String> {
    let spans = code_spans(cell);
    let rebuilt = spans
        .iter()
        .map(|s| format!("`{s}`"))
        .collect::<Vec<_>>()
        .join(", ");
    assert!(
        !spans.is_empty() && rebuilt == cell,
        "the cell {cell:?} is not a list of code spans separated by commas, in the row {line}"
    );
    spans
}

/// The name of a signature: the text before its bracket.
fn name_of(signature: &str, line: &str) -> String {
    let (name, _) = signature
        .split_once('(')
        .unwrap_or_else(|| panic!("{signature:?} has no bracket, in the row {line}"));
    assert!(
        signature.ends_with(')')
            && !name.is_empty()
            && name.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
        "{signature:?} is not a name followed by bracketed arguments, in the row {line}"
    );
    name.to_string()
}

/// Every row of every function table, in the order of the document. A
/// function table outside a numbered section is impossible, because every
/// level-2 heading is numbered.
fn doc_rows(doc: &str) -> Vec<DocRow> {
    let mut out = Vec::new();
    for (number, title) in numbered_sections(doc) {
        for t in tables(&section(doc, &title)) {
            if t.header != HEADER {
                continue;
            }
            for cells in &t.rows {
                let line = format!("| {} |", cells.join(" | "));
                let signatures = spans_only(&cells[0], &line);
                let gives = spans_only(&cells[1], &line);
                let gives: Vec<String> = if gives.len() == signatures.len() {
                    gives
                } else if gives.len() == 1 {
                    vec![gives[0].clone(); signatures.len()]
                } else {
                    panic!(
                        "{} forms and {} results cannot be paired, in section {number} row {line}",
                        signatures.len(),
                        gives.len()
                    )
                };
                let forms = signatures
                    .into_iter()
                    .zip(gives)
                    .map(|(s, g)| (name_of(&s, &line), s, g))
                    .collect();
                out.push(DocRow {
                    section: number,
                    line,
                    forms,
                    notes: cells[2].clone(),
                });
            }
        }
    }
    out
}

/// The delivery that a cell of the Arrive in column names before any
/// comma.
fn delivery(cell: &str) -> Delivery {
    let (head, tail) = cell.split_once(", ").unwrap_or((cell, "with "));
    assert!(
        tail.starts_with("with "),
        "the delivery {cell:?} is not understood"
    );
    match head {
        "Milestone 1" => Delivery::Milestone1,
        "Milestone 2" => Delivery::Milestone2,
        "Milestone 3" => Delivery::Milestone3,
        "Milestone 4" => Delivery::Milestone4,
        "Algebra" => Delivery::Algebra,
        _ => panic!("the delivery {cell:?} is not understood"),
    }
}

/// The delivery of each section, read from the Delivery table.
fn section_deliveries(doc: &str, rows: &[DocRow]) -> BTreeMap<u32, Delivery> {
    let body = section(doc, &heading_named(doc, "Delivery"));
    let t = table(&body, &["Functions", "Arrive in"]);
    let mut out = BTreeMap::new();
    let mut excepted = Vec::new();
    for (what, when) in t.column("Functions").into_iter().zip(t.column("Arrive in")) {
        if DELIVERY_EXCEPTIONS.iter().any(|(e, _)| *e == what) {
            excepted.push(what.to_string());
            continue;
        }
        let rest = what
            .strip_prefix("Sections ")
            .or_else(|| what.strip_prefix("Section "))
            .unwrap_or_else(|| panic!("the delivery row {what:?} is not understood"));
        let (numbers, tail) = match rest.split_once(", with ") {
            Some((numbers, tail)) => (numbers, Some(tail)),
            None => (rest, None),
        };
        let numbers: Vec<u32> = numbers
            .split(", ")
            .map(|n| {
                n.parse()
                    .unwrap_or_else(|_| panic!("the delivery row {what:?} is not understood"))
            })
            .collect();
        let at = delivery(when);
        for n in &numbers {
            assert!(
                out.insert(*n, at).is_none(),
                "section {n} is named twice in the delivery table"
            );
        }
        // The functions a row names after "with" belong to its sections.
        for span in tail.map(code_spans).unwrap_or_default() {
            assert!(
                rows.iter()
                    .filter(|r| numbers.contains(&r.section))
                    .any(|r| r.forms.iter().any(|(name, _, _)| *name == span)),
                "the delivery row {what:?} names {span:?}, which is not a function of its sections"
            );
        }
    }
    let expected: Vec<String> = DELIVERY_EXCEPTIONS
        .iter()
        .map(|(e, _)| e.to_string())
        .collect();
    assert_eq!(
        excepted, expected,
        "every delivery exception must match one row"
    );
    out
}

#[test]
fn the_library_table_matches_library_md() {
    let doc = document("library.md");
    let rows = doc_rows(&doc);
    let deliveries = section_deliveries(&doc, &rows);

    let with_tables: BTreeSet<u32> = rows.iter().map(|r| r.section).collect();
    let delivered: BTreeSet<u32> = deliveries.keys().copied().collect();
    assert_eq!(
        with_tables, delivered,
        "the sections with function tables differ from those the delivery table names"
    );

    // The forms of the Function columns, in order, with their document row.
    let expected: Vec<(usize, &(String, String, String))> = rows
        .iter()
        .enumerate()
        .flat_map(|(i, r)| r.forms.iter().map(move |f| (i, f)))
        .collect();
    let mut next = expected.iter();
    // The document row of each table row, in the order of FUNCTIONS.
    let mut owners: Vec<usize> = Vec::new();
    for (at, f) in FUNCTIONS.iter().enumerate() {
        let owner = match f.stated {
            Stated::Column => {
                let Some((row, (name, signature, gives))) = next.next() else {
                    panic!(
                        "table row {at} ({}) is a Column row past the end of library.md's forms",
                        f.signature
                    )
                };
                assert!(
                    (f.name, f.signature, f.gives)
                        == (name.as_str(), signature.as_str(), gives.as_str()),
                    "table row {at} is ({}, {}, {}) but library.md section {} row {} gives ({name}, {signature}, {gives})",
                    f.name,
                    f.signature,
                    f.gives,
                    rows[*row].section,
                    rows[*row].line
                );
                *row
            }
            Stated::Notes => {
                let owner = *owners.last().unwrap_or_else(|| {
                    panic!("table row {at} ({}) is a Notes row first", f.signature)
                });
                let r = &rows[owner];
                assert!(
                    r.forms.iter().any(|(name, _, _)| name == f.name),
                    "table row {at} ({}) is a Notes row after the forms of the row {}, which does not hold {}",
                    f.signature,
                    r.line,
                    f.name
                );
                assert!(
                    r.notes
                        .split(|c: char| !c.is_alphabetic())
                        .any(|w| w == "Also" || w == "also"),
                    "table row {at} ({}) is a Notes row, but the Notes of the row {} do not say \"also\"",
                    f.signature,
                    r.line
                );
                owner
            }
        };
        if f.stated == Stated::Column
            && let (Some(&last), Some(prev)) = (owners.last(), at.checked_sub(1))
        {
            assert!(
                FUNCTIONS[prev].stated == Stated::Column || last != owner,
                "table row {at} ({}) is a Column row after a Notes row of the same document row {}",
                f.signature,
                rows[owner].line
            );
        }
        let r = &rows[owner];
        assert_eq!(
            f.delivery, deliveries[&r.section],
            "table row {at} ({}) is delivered in {:?}, but section {} arrives in {:?}",
            f.signature, f.delivery, r.section, deliveries[&r.section]
        );
        owners.push(owner);
    }
    if let Some((row, (_, signature, _))) = next.next() {
        panic!(
            "library.md section {} row {} states {signature}, which the table lacks at its end",
            rows[*row].section, rows[*row].line
        );
    }
}

#[test]
fn inside_estimate_matches_library_md() {
    let doc = document("library.md");
    let marker = "**Inside `estimate`.**";
    let found: Vec<&str> = doc.lines().filter(|l| l.starts_with(marker)).collect();
    assert_eq!(found.len(), 1, "expected one paragraph starting {marker}");
    let rest = &found[0][marker.len()..];
    let (sentence, _) = rest
        .split_once(". ")
        .unwrap_or_else(|| panic!("the paragraph {marker} has no first sentence"));
    let spans = code_spans(sentence);
    for (e, _) in ESTIMATE_EXCEPTIONS {
        assert!(
            spans.iter().any(|s| s == e),
            "the exception {e:?} is not in the first sentence of {marker}"
        );
    }
    let expected: BTreeSet<String> = spans
        .into_iter()
        .filter(|s| !ESTIMATE_EXCEPTIONS.iter().any(|(e, _)| e == s))
        .collect();
    for name in &expected {
        assert!(
            FUNCTIONS.iter().any(|f| f.name == name),
            "{name} is named inside estimate but is not in the table"
        );
    }
    for (at, f) in FUNCTIONS.iter().enumerate() {
        assert_eq!(
            f.inside_estimate,
            expected.contains(f.name),
            "table row {at} ({}) has inside_estimate {}, but library.md names {expected:?}",
            f.signature,
            f.inside_estimate
        );
    }
}

#[test]
fn costs_match_the_step_table() {
    let guide = document("implementation-guide.md");
    let t = table(&section(&guide, "6.5 Budgets"), &["What", "Steps"]);
    let mut general = 0;
    let mut excepted = Vec::new();
    let mut span_excepted: Vec<(String, String)> = Vec::new();
    // The names each row of the step table gives its own cost.
    let mut groups: Vec<(String, BTreeSet<String>)> = Vec::new();
    for what in t.column("What") {
        if !what.starts_with("The library cost of") {
            continue;
        }
        if COST_EXCEPTIONS.iter().any(|(e, _)| *e == what) {
            excepted.push(what.to_string());
            continue;
        }
        let spans = code_spans(what);
        if spans.is_empty() {
            general += 1;
            continue;
        }
        let names = spans
            .iter()
            .filter(|s| {
                let skip = COST_SPAN_EXCEPTIONS
                    .iter()
                    .any(|(row, span, _)| *row == what && *span == s.as_str());
                if skip {
                    span_excepted.push((what.to_string(), s.to_string()));
                }
                !skip
            })
            .map(|s| match s.split_once('(') {
                Some(_) => name_of(s, what),
                None => {
                    assert!(
                        s.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                        "the step row {what:?} has the span {s:?}, which is not a function"
                    );
                    s.clone()
                }
            })
            .collect();
        groups.push((what.to_string(), names));
    }
    assert_eq!(general, 1, "expected one general library cost row");
    let expected_spans: Vec<(String, String)> = COST_SPAN_EXCEPTIONS
        .iter()
        .map(|(row, span, _)| (row.to_string(), span.to_string()))
        .collect();
    assert_eq!(
        span_excepted, expected_spans,
        "every cost span exception must match one span"
    );
    let expected: Vec<String> = COST_EXCEPTIONS.iter().map(|(e, _)| e.to_string()).collect();
    assert_eq!(
        excepted, expected,
        "every cost exception must match one row"
    );

    let named: BTreeSet<&str> = groups
        .iter()
        .flat_map(|(_, names)| names.iter().map(String::as_str))
        .collect();
    let special: BTreeSet<&str> = FUNCTIONS
        .iter()
        .filter(|f| f.cost != Cost::Standard)
        .map(|f| f.name)
        .collect();
    assert_eq!(
        special, named,
        "the functions with their own cost differ from those the step table names"
    );
    let mut seen: Vec<Cost> = Vec::new();
    for (what, names) in &groups {
        let costs: BTreeSet<String> = FUNCTIONS
            .iter()
            .filter(|f| names.contains(f.name))
            .map(|f| format!("{:?}", f.cost))
            .collect();
        assert_eq!(
            costs.len(),
            1,
            "the functions of the step row {what:?} have the costs {costs:?}"
        );
        let cost = FUNCTIONS
            .iter()
            .find(|f| names.contains(f.name))
            .map(|f| f.cost)
            .unwrap_or_else(|| panic!("no function of the step row {what:?} is in the table"));
        assert!(
            !seen.contains(&cost),
            "the step row {what:?} shares the cost {cost:?} with another row"
        );
        seen.push(cost);
    }
}

/// The names written as `name(` in a code span.
fn called_names(span: &str) -> Vec<String> {
    let chars: Vec<char> = span.chars().collect();
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if ident(chars[i]) && (i == 0 || !ident(chars[i - 1])) {
            let start = i;
            while i < chars.len() && ident(chars[i]) {
                i += 1;
            }
            if chars.get(i) == Some(&'(') {
                out.push(chars[start..i].iter().collect());
            }
        } else {
            i += 1;
        }
    }
    out
}

#[test]
fn every_call_in_library_md_names_a_library_function() {
    let doc = document("library.md");
    let mut used: BTreeSet<&str> = BTreeSet::new();
    for span in code_spans(&doc) {
        for name in called_names(&span) {
            if let Some((e, _)) = NAME_EXCEPTIONS.iter().find(|(e, _)| *e == name) {
                used.insert(e);
                continue;
            }
            assert!(
                FUNCTIONS.iter().any(|f| f.name == name),
                "library.md calls {name} in `{span}`, which is not in the table"
            );
        }
    }
    for (e, _) in NAME_EXCEPTIONS {
        assert!(used.contains(e), "the name exception {e} is not used");
        assert!(
            !FUNCTIONS.iter().any(|f| f.name == *e),
            "the name exception {e} is a library function"
        );
    }
}

#[test]
fn called_names_are_read() {
    assert_eq!(
        called_names("at_offset(m, offset(1)) + x2(3) - 2^(1 / 2)"),
        ["at_offset", "offset", "x2"]
    );
}

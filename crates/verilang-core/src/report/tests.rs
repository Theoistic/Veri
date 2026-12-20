//! The reports against the examples of output.md and language-design.md,
//! character for character.

use std::rc::Rc;

use super::{to_json, to_text, value_json};
use crate::eval::{CheckRecord, Layout, RunResult, ToolCall};
use crate::evidence::{Evidence, EvidenceKind, FormId, SearchOutcome};
use crate::library::{CompoundUnit, Measure, Quantity};
use crate::num::{Int, Nat, Rat};
use crate::prove::{Method, ProveRecord, Verdict};
use crate::syntax::ast::Ident;
use crate::syntax::{Diagnostic, ErrorKind, Span};
use crate::testkit::{Rng, compare_text, property};
use crate::truth::Truth;
use crate::types::Types;
use crate::value::Value;

/// The program of output.md section 1, "following-the-money".
const MONEY: &str = "let paid = 3 * (10 - 1)  -- what the guests are out
let hotel = 30 - 5  -- what the hotel kept
let bellboy = 2
let returned = 3 * 1

check paid = hotel + bellboy  -- where the 27 went
check paid + returned = 30  -- the original 30, fully accounted for
check paid + bellboy = 30  -- the sum the puzzle invites
answer paid - hotel - bellboy  -- money unaccounted for
";

fn id(name: &str) -> Ident {
    Ident::new(name, Span::new(0, 0))
}

fn rat(n: i64, d: i64) -> Rat {
    Rat::new(Int::from_i64(n), Int::from_i64(d)).expect("a fraction")
}

/// The span of the start of line `line` (from 1) of `source`.
fn line_start(source: &str, line: usize) -> Span {
    let mut at = 0usize;
    for (i, l) in source.split('\n').enumerate() {
        if i + 1 == line {
            break;
        }
        at += l.len() + 1;
    }
    let at = u32::try_from(at).expect("small");
    Span::new(at, at)
}

fn result() -> RunResult {
    RunResult {
        answer: None,
        layout: Layout::Value,
        checks: Vec::new(),
        proves: Vec::new(),
        evidence: Evidence::computed(),
        tool_log: Vec::new(),
        clock: None,
        error: None,
        steps_used: 0,
        types: Rc::new(Types::new()),
    }
}

fn check(n: u32, span: Span, result: Truth, detail: Option<&str>) -> CheckRecord {
    CheckRecord {
        n,
        span,
        result,
        detail: detail.map(str::to_string),
        full_detail: None,
        evidence: Evidence::computed(),
    }
}

fn prove(n: u32, verdict: Verdict) -> ProveRecord {
    ProveRecord {
        observed: false,
        n,
        span: Span::new(0, 0),
        verdict,
    }
}

/// A multi-line JSON example of output.md as the one-line form writes it:
/// lines joined, and no space just inside brackets.
fn compact(doc: &str) -> String {
    let joined: Vec<&str> = doc.lines().map(str::trim).collect();
    let mut s = joined.join(" ");
    for (from, to) in [("{ ", "{"), (" }", "}"), ("[ ", "["), (" ]", "]")] {
        s = s.replace(from, to);
    }
    s
}

fn same(expected: &str, actual: &str) {
    if let Err(why) = compare_text(expected, actual) {
        panic!("{why}\nexpected:\n{expected}\nactual:\n{actual}");
    }
}

fn money() -> RunResult {
    let mut r = result();
    r.checks = vec![
        check(1, line_start(MONEY, 6), Truth::True, Some("27 = 27")),
        check(2, line_start(MONEY, 7), Truth::True, Some("30 = 30")),
        check(3, line_start(MONEY, 8), Truth::False, Some("29 = 30")),
    ];
    r.answer = Some(Value::int(0));
    r.steps_used = 14;
    r
}

#[test]
fn following_the_money_text() {
    same(
        "check 1: true    27 = 27
check 2: true    30 = 30
check 3: false   29 = 30
answer: 0
evidence: computed",
        &to_text(&money(), MONEY),
    );
    assert_eq!(money().to_text(MONEY), to_text(&money(), MONEY));
}

#[test]
fn following_the_money_json() {
    let doc = r#"{
  "ok": true,
  "answer": { "text": "0", "value": { "type": "number", "num": "0", "den": "1" } },
  "checks": [
    { "n": 1, "result": "true", "detail": "27 = 27", "line": 6 },
    { "n": 2, "result": "true", "detail": "30 = 30", "line": 7 },
    { "n": 3, "result": "false", "detail": "29 = 30", "line": 8 }
  ],
  "proves": [],
  "evidence": { "kind": "computed", "text": "computed", "tools": [] },
  "tool_log": [],
  "clock": null,
  "steps_used": 14,
  "error": null
}"#;
    same(&compact(doc), &to_json(&money(), MONEY));
    assert_eq!(money().to_json(MONEY), to_json(&money(), MONEY));
}

#[test]
fn a_check_with_no_detail_ends_with_its_truth_value() {
    let mut r = result();
    r.checks = vec![check(1, Span::new(0, 0), Truth::True, None)];
    r.evidence = Evidence::exhaustive_cases(FormId(0), Nat::from_u64(1000));
    same(
        "check 1: true\nevidence: exhaustive, 1000 cases",
        &to_text(&r, ""),
    );
    let json = to_json(&r, "");
    assert!(json.contains(r#""checks": [{"n": 1, "result": "true", "detail": null, "line": 1}]"#));
    assert!(json.contains(r#""answer": null"#));
}

#[test]
fn truth_values_are_padded_to_eight() {
    let mut r = result();
    r.checks = vec![
        check(1, Span::new(0, 0), Truth::True, Some("2 > 0")),
        check(2, Span::new(0, 0), Truth::True, Some("-2 < 0")),
        check(3, Span::new(0, 0), Truth::False, Some("3 < 2")),
        check(
            4,
            Span::new(0, 0),
            Truth::Unknown,
            Some("cannot decide whether sin(x)^2 + cos(x)^2 = 1"),
        ),
        check(5, Span::new(0, 0), Truth::False, Some("fails at n = 7")),
        check(6, Span::new(0, 0), Truth::Unknown, None),
    ];
    r.answer = Some(Value::int(5));
    same(
        "check 1: true    2 > 0
check 2: true    -2 < 0
check 3: false   3 < 2
check 4: unknown cannot decide whether sin(x)^2 + cos(x)^2 = 1
check 5: false   fails at n = 7
check 6: unknown
answer: 5
evidence: computed",
        &to_text(&r, ""),
    );
}

/// Every prove example of language-design.md section "Proving" and output.md
/// section 3.
#[test]
fn prove_lines() {
    let cases: Vec<(Verdict, EvidenceKind, &str)> = vec![
        (
            Verdict::Proved(Method::Remainder {
                cases: vec![(id("n"), 2)],
            }),
            EvidenceKind::Proved,
            "prove 1: proved   by cases of n mod 2\nevidence: proved",
        ),
        (
            Verdict::Proved(Method::Induction { variable: id("n") }),
            EvidenceKind::Proved,
            "prove 1: proved   by induction on n\nevidence: proved",
        ),
        (
            Verdict::Proved(Method::PolynomialIdentity),
            EvidenceKind::Proved,
            "prove 1: proved   by polynomial identity\nevidence: proved",
        ),
        (
            Verdict::Refuted(vec![(id("n"), Value::int(2))]),
            EvidenceKind::Refuted,
            "prove 1: refuted  fails at n = 2\nevidence: refuted",
        ),
        (
            Verdict::Unknown,
            EvidenceKind::Unknown,
            "prove 1: unknown  no method applies\nevidence: unknown",
        ),
        (
            Verdict::Proved(Method::Remainder {
                cases: vec![(id("a"), 2), (id("b"), 2)],
            }),
            EvidenceKind::Proved,
            "prove 1: proved   by cases of a mod 2 and b mod 2\nevidence: proved",
        ),
        (
            Verdict::Proved(Method::Remainder {
                cases: vec![(id("a"), 2), (id("b"), 4), (id("c"), 3)],
            }),
            EvidenceKind::Proved,
            "prove 1: proved   by cases of a mod 2, b mod 4 and c mod 3\nevidence: proved",
        ),
        (
            Verdict::Proved(Method::Signs {
                from: vec![(id("n"), 1)],
            }),
            EvidenceKind::Proved,
            "prove 1: proved   by sign of terms from n = 1\nevidence: proved",
        ),
        (
            Verdict::Proved(Method::Signs {
                from: vec![(id("n"), 1), (id("n"), -2)],
            }),
            EvidenceKind::Proved,
            "prove 1: proved   by sign of terms from n = 1 and n = -2\nevidence: proved",
        ),
        (
            Verdict::Proved(Method::Signs { from: vec![] }),
            EvidenceKind::Proved,
            "prove 1: proved   by sign of terms\nevidence: proved",
        ),
        (
            Verdict::Proved(Method::EveryCase {
                cases: Nat::from_u64(1),
            }),
            EvidenceKind::Proved,
            "prove 1: proved   by checking 1 case\nevidence: proved",
        ),
        (
            Verdict::Proved(Method::EveryCase {
                cases: Nat::from_u64(400),
            }),
            EvidenceKind::Proved,
            "prove 1: proved   by checking 400 cases\nevidence: proved",
        ),
        (
            Verdict::Refuted(vec![(id("a"), Value::int(1)), (id("b"), Value::int(2))]),
            EvidenceKind::Refuted,
            "prove 1: refuted  fails at a = 1, b = 2\nevidence: refuted",
        ),
    ];
    for (verdict, kind, expected) in cases {
        let mut r = result();
        r.proves = vec![prove(1, verdict)];
        r.evidence = Evidence::of_kind(kind);
        same(expected, &to_text(&r, ""));
    }
}

#[test]
fn checks_come_before_proves_before_the_answer() {
    let mut r = result();
    r.proves = vec![prove(1, Verdict::Proved(Method::PolynomialIdentity))];
    r.checks = vec![check(1, Span::new(0, 0), Truth::True, Some("1 = 1"))];
    r.answer = Some(Value::int(3));
    same(
        "check 1: true    1 = 1\nprove 1: proved   by polynomial identity\nanswer: 3\nevidence: computed",
        &to_text(&r, ""),
    );
}

#[test]
fn prove_records_in_json() {
    let source = "let a = 1\n\nprove all n in Nat: n + 0 = n\n";
    let mut r = result();
    r.proves = vec![ProveRecord {
        observed: false,
        n: 1,
        span: line_start(source, 3),
        verdict: Verdict::Proved(Method::Induction { variable: id("n") }),
    }];
    r.evidence = Evidence::proved();
    let json = to_json(&r, source);
    assert!(
        json.contains(&compact(
            r#"{ "n": 1, "result": "proved", "method": "induction", "detail": "by induction on n", "line": 3 }"#
        )),
        "{json}"
    );
    let mut r = result();
    r.proves = vec![prove(1, Verdict::Refuted(vec![(id("n"), Value::int(2))]))];
    assert!(to_json(&r, "").contains(
        r#"{"n": 1, "result": "refuted", "method": null, "detail": "fails at n = 2", "line": 1}"#
    ));
    let methods = [
        (
            Method::EveryCase {
                cases: Nat::from_u64(3),
            },
            "cases",
        ),
        (Method::PolynomialIdentity, "identity"),
        (Method::Remainder { cases: vec![] }, "remainder"),
        (Method::Signs { from: vec![] }, "signs"),
    ];
    for (m, name) in methods {
        let mut r = result();
        r.proves = vec![prove(1, Verdict::Proved(m))];
        assert!(to_json(&r, "").contains(&format!(r#""method": "{name}""#)));
    }
}

#[test]
fn errors_replace_the_result() {
    let source = "let paid = 3 * 9\nanswer 30 - paied\n";
    let mut r = money();
    r.error = Some(Diagnostic {
        span: Some(Span::new(29, 34)),
        kind: ErrorKind::UnknownName,
        message: "unknown name: paied".to_string(),
        suggestion: Some("did you mean: paid".to_string()),
    });
    same(
        "error at line 2, column 13\n  unknown name: paied\n  did you mean: paid",
        &to_text(&r, source),
    );
    let json = to_json(&r, source);
    assert!(json.starts_with(r#"{"ok": false, "answer": null, "checks": [{"n": 1"#));
    assert!(json.ends_with(
        r#""error": {"kind": "unknown_name", "line": 2, "column": 13, "message": "unknown name: paied", "hint": "did you mean: paid"}}"#
    ), "{json}");
}

#[test]
fn an_error_with_no_place() {
    let mut r = result();
    r.error = Some(Diagnostic::nowhere(ErrorKind::OutOfSteps, &["100"]));
    same(
        "error\n  step budget used up after 100 steps",
        &to_text(&r, ""),
    );
    assert!(to_json(&r, "").ends_with(
        r#""error": {"kind": "out_of_steps", "line": null, "column": null, "message": "step budget used up after 100 steps", "hint": null}}"#
    ));
}

#[test]
fn find_layout_and_its_cut() {
    let mut types = Types::new();
    let pet = types
        .declare("Pet", &["dog", "fish", "cat"])
        .expect("declared");
    let named = |p: u32| Value::Named(pet, p);
    let mut r = result();
    r.types = Rc::new(types);
    r.layout = Layout::Find;
    r.answer = Some(Value::list(vec![Value::record(vec![
        (id("ana"), named(0)),
        (id("ben"), named(1)),
        (id("cy"), named(2)),
    ])]));
    r.evidence = Evidence::exhaustive_cases(FormId(0), Nat::from_u64(27));
    same(
        "answer: 1 solution\n  ana = dog, ben = fish, cy = cat\nevidence: exhaustive, 27 cases",
        &to_text(&r, ""),
    );
    let json = to_json(&r, "");
    assert!(json.contains(r#""text": "1 solution\n  ana = dog, ben = fish, cy = cat""#));
    assert!(json.contains(r#"{"type": "named", "of": "Pet", "name": "fish"}"#));

    // Twelve solutions: the text lists ten, the JSON all.
    let mut r = result();
    r.layout = Layout::Find;
    r.answer = Some(Value::list(
        (1..=12)
            .map(|i| Value::record(vec![(id("x"), Value::int(i))]))
            .collect(),
    ));
    let text = to_text(&r, "");
    assert!(text.starts_with("answer: 12 solutions\n  x = 1\n"));
    assert!(text.contains("\n  x = 10\n  ... 2 more\nevidence: computed"));
    assert!(to_json(&r, "").contains(r#"x = 11\n  x = 12""#));
}

#[test]
fn search_layout() {
    let state =
        |a: i64, b: i64| Value::record(vec![(id("a"), Value::int(a)), (id("b"), Value::int(b))]);
    let mut r = result();
    r.layout = Layout::Search;
    r.answer = Some(Value::list(vec![
        state(0, 0),
        state(0, 5),
        state(3, 2),
        state(0, 2),
        state(2, 0),
        state(2, 5),
        state(3, 4),
    ]));
    r.evidence = Evidence::exhaustive_search(FormId(0), SearchOutcome::Shortest);
    same(
        "answer: 6 moves
  (a: 0, b: 0) -> (a: 0, b: 5) -> (a: 3, b: 2) -> (a: 0, b: 2) -> (a: 2, b: 0) -> (a: 2, b: 5) -> (a: 3, b: 4)
evidence: exhaustive, no shorter sequence exists",
        &to_text(&r, ""),
    );
    r.answer = Some(Value::list(vec![]));
    r.evidence =
        Evidence::exhaustive_search(FormId(0), SearchOutcome::NoSequence(Nat::from_u64(7)));
    same(
        "answer: no sequence exists\nevidence: exhaustive, 7 states",
        &to_text(&r, ""),
    );
}

#[test]
fn an_undecided_answer() {
    let mut r = result();
    r.layout = Layout::Unknown;
    r.evidence = Evidence::of_kind(EvidenceKind::Unknown);
    same("answer: unknown\nevidence: unknown", &to_text(&r, ""));
    assert!(
        to_json(&r, "")
            .contains(r#""answer": {"text": "unknown", "value": {"type": "unknown"}}, "checks""#)
    );
}

#[test]
fn design_document_answers() {
    let cases: Vec<(Value, &str)> = vec![
        (Value::int(3), "answer: 3\nevidence: computed"),
        (Value::int(2051), "answer: 2051\nevidence: computed"),
        (
            Value::Number(Rat::from_int(Int::from_i64(20_365_011_074))),
            "answer: 20365011074\nevidence: computed",
        ),
    ];
    for (v, expected) in cases {
        let mut r = result();
        r.answer = Some(v);
        same(expected, &to_text(&r, ""));
    }
    // The tools example: observed, from price (1 call).
    let mut r = result();
    r.answer = Some(Value::Number(rat(5, 2)));
    r.evidence = Evidence::observed(id("price"));
    same(
        "answer: 2.5\nevidence: observed, from price (1 call)",
        &to_text(&r, ""),
    );
}

#[test]
fn evidence_and_tool_log_records() {
    let mut r = result();
    r.answer = Some(Value::Number(rat(825, 2)));
    let mut e = Evidence::of_kind(EvidenceKind::Observed);
    e.set_tools(vec![
        (crate::evidence::Source::Tool(id("price")), 3),
        (crate::evidence::Source::Tool(id("stock")), 3),
    ]);
    r.evidence = e;
    r.tool_log = vec![ToolCall {
        n: 1,
        tool: "price".to_string(),
        arguments: vec![Value::text("bolt")],
        result: Some(Value::Number(rat(5, 2))),
    }];
    same(
        "answer: 412.5\nevidence: observed, from price (3 calls) and stock (3 calls)",
        &to_text(&r, ""),
    );
    let json = to_json(&r, "");
    let evidence = compact(
        r#"{ "kind": "observed", "text": "observed, from price (3 calls) and stock (3 calls)", "tools": [ { "name": "price", "calls": 3 }, { "name": "stock", "calls": 3 } ] }"#,
    );
    assert!(json.contains(&evidence), "{json}");
    let entry = compact(
        r#"{ "n": 1, "tool": "price", "arguments": [ { "type": "text", "value": "bolt" } ], "result": { "type": "number", "num": "5", "den": "2" } }"#,
    );
    assert!(json.contains(&entry), "{json}");
    r.tool_log[0].result = None;
    assert!(to_json(&r, "").contains(r#""result": null}]"#));
}

#[test]
fn typed_values() {
    let mut types = Types::new();
    let pet = types.declare("Pet", &["cat", "dog"]).expect("declared");
    let km = CompoundUnit::builtin("km").expect("km");
    let h = CompoundUnit::builtin("h").expect("h");
    let speed = match Quantity::of(rat(80, 1), km.clone())
        .expect("q")
        .div(&Quantity::of(rat(1, 1), h).expect("q"))
        .expect("divides")
    {
        Measure::Quantity(q) => Value::Quantity(Rc::new(q)),
        Measure::Number(_) => panic!("km/h has a dimension"),
    };
    let cases: Vec<(Value, &str)> = vec![
        (
            Value::Number(rat(-7, 3)),
            r#"{ "type": "number", "num": "-7", "den": "3" }"#,
        ),
        (
            Value::text("a\tb"),
            r#"{ "type": "text", "value": "a\tb" }"#,
        ),
        (Value::Bool(true), r#"{ "type": "bool", "value": true }"#),
        (
            Value::Named(pet, 1),
            r#"{ "type": "named", "of": "Pet", "name": "dog" }"#,
        ),
        (
            Value::Range(Int::from_i64(1), Int::from_i64(10)),
            r#"{ "type": "range", "from": "1", "to": "10" }"#,
        ),
        (
            Value::Date(2027, 1, 25),
            r#"{ "type": "date", "year": 2027, "month": 1, "day": 25 }"#,
        ),
        (
            Value::Time(rat(14 * 3600 + 30 * 60 + 15, 1)),
            r#"{ "type": "time", "hour": 14, "minute": 30, "second": { "type": "number", "num": "15", "den": "1" } }"#,
        ),
        (Value::Offset(60), r#"{ "type": "offset", "minutes": 60 }"#),
        (
            speed,
            r#"{ "type": "quantity", "amount": { "type": "number", "num": "80", "den": "1" }, "unit": "km/h" }"#,
        ),
        (
            Value::list(vec![Value::int(1), Value::int(2)]),
            r#"{ "type": "list", "items": [ { "type": "number", "num": "1", "den": "1" }, { "type": "number", "num": "2", "den": "1" } ] }"#,
        ),
        (Value::list(vec![]), r#"{ "type": "list", "items": [] }"#),
        (
            Value::set_from([Value::int(2), Value::int(1)]),
            r#"{ "type": "set", "items": [ { "type": "number", "num": "1", "den": "1" }, { "type": "number", "num": "2", "den": "1" } ] }"#,
        ),
        (
            Value::record(vec![(id("a"), Value::int(0))]),
            r#"{ "type": "record", "fields": [ { "name": "a", "value": { "type": "number", "num": "0", "den": "1" } } ] }"#,
        ),
    ];
    for (v, doc) in cases {
        same(&compact(doc), &value_json(&v, &types));
    }
    let mut map = std::collections::BTreeMap::new();
    map.insert(Value::text("nut"), Value::int(10));
    map.insert(Value::text("bolt"), Value::int(4));
    same(
        r#"{"type": "map", "entries": [{"key": {"type": "text", "value": "bolt"}, "value": {"type": "number", "num": "4", "den": "1"}}, {"key": {"type": "text", "value": "nut"}, "value": {"type": "number", "num": "10", "den": "1"}}]}"#,
        &value_json(&Value::Map(Rc::new(map)), &types),
    );
}

#[test]
fn json_strings_escape_only_what_they_must() {
    assert_eq!(super::json_string("a\"b\\c\nd\te"), r#""a\"b\\c\nd\te""#);
    assert_eq!(
        super::json_string("\u{1}\u{1f}\u{7f}"),
        r#""\u0001\u001f\u007f""#
    );
    assert_eq!(super::json_string("≈ é 😀"), "\"≈ é 😀\"");
    assert_eq!(super::json_string(""), "\"\"");
}

#[test]
fn long_values_are_cut_in_text_and_whole_in_json() {
    let mut r = result();
    r.answer = Some(Value::list((1..=101).map(Value::int).collect()));
    let text = to_text(&r, "");
    assert!(text.contains(", 100, ... 1 more]\nevidence"), "{text}");
    let json = to_json(&r, "");
    assert!(json.contains("99, 100, 101]\", \"value\""), "{json}");
}

#[test]
fn a_program_with_no_answer() {
    let mut r = result();
    r.checks = vec![check(1, Span::new(0, 0), Truth::False, Some("1 = 2"))];
    same(
        "check 1: false   1 = 2\nevidence: computed",
        &to_text(&r, ""),
    );
}

/// No line ends in a space, there is no line feed at the end, and the JSON
/// form is one line, on generated results.
#[test]
fn no_trailing_spaces_and_one_json_line() {
    property("report shape", 0x5eed_0001, 300, |rng: &mut Rng| {
        let mut r = result();
        let truths = [Truth::True, Truth::False, Truth::Unknown];
        for n in 1..=rng.below(4) {
            let detail = rng.chance(1, 2).then(|| "x = 1".to_string());
            r.checks.push(CheckRecord {
                detail,
                ..check(
                    u32::try_from(n).map_err(|e| e.to_string())?,
                    Span::new(0, 0),
                    *rng.pick(&truths),
                    None,
                )
            });
        }
        for n in 1..=rng.below(3) {
            let verdict = match rng.below(3) {
                0 => Verdict::Unknown,
                1 => Verdict::Refuted(vec![(id("n"), Value::text("a\nb"))]),
                _ => Verdict::Proved(Method::PolynomialIdentity),
            };
            r.proves
                .push(prove(u32::try_from(n).map_err(|e| e.to_string())?, verdict));
        }
        if rng.chance(1, 2) {
            r.answer = Some(Value::text("line\nfeed\ttab"));
        }
        if rng.chance(1, 5) {
            r.error = Some(Diagnostic::nowhere(ErrorKind::Internal, &[]).hint(0, &[]));
        }
        let text = to_text(&r, "");
        if text.ends_with('\n') {
            return Err(format!("ends with a line feed: {text:?}"));
        }
        if let Some(line) = text.split('\n').find(|l| l.ends_with(' ') || l.is_empty()) {
            return Err(format!("line {line:?} in {text:?}"));
        }
        let json = to_json(&r, "");
        if json.contains('\n') {
            return Err(format!("JSON on more than one line: {json}"));
        }
        Ok(())
    });
}

#[test]
fn an_estimate_of_a_quantity_adds_its_unit() {
    use crate::value::{Digits, Estimated};
    let v = Value::Estimated(Rc::new(Estimated::Quantity(
        Digits::new(Int::from_i64(2827), 2),
        Rc::from("m^2"),
    )));
    let types = crate::types::Types::new();
    assert_eq!(v.answer_text(&types), "≈ 28.27 m^2");
    same(
        r#"{"type": "estimate", "digits": 2, "printed": "28.27", "lower": {"type": "number", "num": "2827", "den": "100"}, "upper": {"type": "number", "num": "707", "den": "25"}, "unit": "m^2"}"#,
        &value_json(&v, &types),
    );
}

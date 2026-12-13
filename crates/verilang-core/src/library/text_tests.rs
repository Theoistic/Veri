//! Tests of the text functions, called the way the interpreter calls them:
//! the form is chosen by `resolve_call` from the argument types, then
//! `library::call` runs it.

use super::*;
use crate::budget::{Budget, Limits};
use crate::library::{
    LibCx, LibError, LiteralProblem, UnitRegistry, call as lib_call, check_literals, resolve_call,
};
use crate::syntax::Span;
use crate::testkit::{Rng, property};
use crate::types::{Type, Types};
use crate::value::Value;

// ---------------------------------------------------------------------------
// Helpers.

fn type_of(v: &Value) -> Type {
    match v {
        Value::Text(_) => Type::Text,
        Value::Bool(_) => Type::Bool,
        Value::Number(n) if n.is_whole() => Type::Int,
        Value::Number(_) => Type::Number,
        Value::Range(..) => Type::Range,
        Value::List(items) => Type::list(items.first().map_or(Type::Any, type_of)),
        Value::Set(items) => Type::set(items.iter().next().map_or(Type::Any, type_of)),
        Value::Map(entries) => match entries.iter().next() {
            Some((k, v)) => Type::map(type_of(k), type_of(v)),
            None => Type::map(Type::Any, Type::Any),
        },
        Value::Date(..) => Type::Date,
        Value::Time(_) => Type::Time,
        Value::Offset(_) => Type::Offset,
        _ => Type::Any,
    }
}

fn is_literal(v: &Value) -> bool {
    matches!(v, Value::Text(_) | Value::Number(_))
}

/// Calls `name` with `args` under `limits`, and when every argument is a
/// literal asserts that `precheck` gives the same error as the call, or none.
fn run_limits(name: &str, args: &[Value], limits: Limits) -> Result<Value, LibError> {
    let types = Types::new();
    let units = UnitRegistry::new();
    let tys: Vec<Type> = args.iter().map(type_of).collect();
    let chosen = resolve_call(name, &tys, &types, false)
        .expect("a library function")
        .expect("the call checks");
    let mut budget = Budget::new(limits);
    let mut cx = LibCx {
        budget: &mut budget,
        limits,
        types: &types,
        units: &units,
    };
    let result = lib_call(chosen.row, chosen.overload, args, &mut cx);
    if args.iter().all(is_literal) {
        let literals: Vec<Option<Value>> = args.iter().cloned().map(Some).collect();
        let pre = check_literals(chosen.row, &literals, &types);
        match &result {
            Err(LibError::Problem(p)) => assert_eq!(pre.as_ref(), Some(p), "{name}: precheck"),
            _ => assert!(pre.is_none(), "{name}: precheck found {pre:?}"),
        }
    }
    result
}

fn run(name: &str, args: &[Value]) -> Result<Value, LibError> {
    run_limits(name, args, Limits::default())
}

fn show(v: &Value) -> String {
    v.full_text(&Types::new())
}

/// The result of a call, printed as an answer prints it.
fn ok(name: &str, args: &[Value]) -> String {
    match run(name, args) {
        Ok(v) => show(&v),
        Err(e) => panic!("{name} failed: {e:?}"),
    }
}

fn problem(name: &str, args: &[Value]) -> LiteralProblem {
    match run(name, args) {
        Err(LibError::Problem(p)) => p,
        other => panic!("{name}: expected an error, got {other:?}"),
    }
}

fn t(s: &str) -> Value {
    Value::text(s)
}

fn texts(items: &[&str]) -> Value {
    Value::list(items.iter().map(|s| Value::text(s)).collect())
}

fn int(n: i64) -> Value {
    Value::int(n)
}

fn range(lo: i64, hi: i64) -> Value {
    Value::Range(
        crate::num::Int::from_i128(lo.into()),
        crate::num::Int::from_i128(hi.into()),
    )
}

/// Renders a problem on a one-line source: `call` is the span of the name,
/// `arg_spans` those of the arguments.
fn render(p: &LiteralProblem, source: &str, call: Span, arg_spans: &[Span]) -> String {
    p.diagnostic(call, arg_spans).render(source)
}

// ---------------------------------------------------------------------------
// The examples of library.md and the corpus.

#[test]
fn examples_of_the_documents() {
    assert_eq!(ok("upper", &[t("ß")]), "\"SS\"");
    assert_eq!(ok("upper", &[t("a")]), "\"A\"");
    assert_eq!(ok("split", &[t("a,,b"), t(",")]), "[\"a\", \"\", \"b\"]");
    assert_eq!(ok("join", &[texts(&["a", "b"]), t("-")]), "\"a-b\"");
    assert_eq!(ok("occurrences", &[t("aaaa"), t("aa")]), "2");
    assert_eq!(ok("length", &[t("strawberry")]), "10");
    assert_eq!(ok("length", &[t("café")]), "4");
    assert_eq!(ok("length", &[t("cafe\u{301}")]), "4");
    assert_eq!(ok("length", &[t("a👍🏽b")]), "3");
    assert_eq!(ok("lower", &[t("HeLLo")]), "\"hello\"");
    assert_eq!(
        ok("replace", &[t("banana"), t("an"), t("AN")]),
        "\"bANANa\""
    );
    assert_eq!(ok("reverse", &[t("noël")]), "\"lëon\"");
    assert_eq!(ok("reverse", &[t("noe\u{308}l")]), "\"le\u{308}on\"");
    assert_eq!(ok("starts_with", &[t("strawberry"), t("straw")]), "true");
    assert_eq!(ok("ends_with", &[t("strawberry"), t("straw")]), "false");
    assert_eq!(ok("trim", &[t("  hi there  ")]), "\"hi there\"");
    assert_eq!(
        ok("words", &[t("  the quick\tfox\n")]),
        "[\"the\", \"quick\", \"fox\"]"
    );
    assert_eq!(ok("text", &[t("abc")]), "\"abc\"");
    assert_eq!(
        ok("text", &[texts(&["a", "b"])]),
        "\"[\\\"a\\\", \\\"b\\\"]\""
    );
    let seven_thirds = Value::Number(
        Rat::new(crate::num::Int::from_i128(7), crate::num::Int::from_i128(3)).expect("7/3"),
    );
    assert_eq!(ok("text", &[seven_thirds]), "\"7/3\"");
}

#[test]
fn text_is_never_cut() {
    let items: Vec<Value> = (1..=105).map(int).collect();
    let printed = run("text", &[Value::list(items)]).expect("text");
    let Value::Text(s) = &printed else {
        panic!("not text")
    };
    assert!(!s.contains("more"));
    assert_eq!(ok("length", std::slice::from_ref(&printed)), "417");
}

#[test]
fn length_of_collections_and_ranges() {
    assert_eq!(
        ok("length", &[Value::list(vec![int(1), int(2), int(3)])]),
        "3"
    );
    assert_eq!(
        ok("length", &[Value::set_from([int(1), int(1), int(2)])]),
        "2"
    );
    let map = Value::Map(Rc::new([(t("a"), int(1))].into_iter().collect()));
    assert_eq!(ok("length", &[map]), "1");
    assert_eq!(ok("length", &[range(1, 10)]), "10");
    assert_eq!(ok("length", &[range(10, 1)]), "0");
    assert_eq!(ok("length", &[range(-5, -5)]), "1");
    assert_eq!(ok("length", &[Value::list(vec![])]), "0");
    assert_eq!(ok("length", &[t("")]), "0");
    // A range far past one limb: no list is built.
    let lo = crate::num::Int::from_i128(-(1i128 << 100));
    let hi = crate::num::Int::from_i128(1i128 << 100);
    let n = run("length", &[Value::Range(lo, hi)]).expect("length");
    assert_eq!(show(&n), ((1u128 << 101) + 1).to_string());
}

#[test]
fn reverse_of_lists_and_ranges() {
    assert_eq!(
        ok("reverse", &[Value::list(vec![int(1), int(2), int(3)])]),
        "[3, 2, 1]"
    );
    assert_eq!(ok("reverse", &[Value::list(vec![])]), "[]");
    assert_eq!(ok("reverse", &[range(1, 4)]), "[4, 3, 2, 1]");
    assert_eq!(ok("reverse", &[range(4, 1)]), "[]");
    assert_eq!(ok("reverse", &[t("")]), "\"\"");
    // A range too large to build is refused, not built.
    let huge = Value::Range(
        crate::num::Int::from_i128(1),
        crate::num::Int::from_i128(1 << 40),
    );
    assert!(matches!(
        run("reverse", &[huge]),
        Err(LibError::Budget(BudgetError::Memory))
    ));
}

#[test]
fn case_mapping_is_full_and_independent_of_language() {
    assert_eq!(ok("upper", &[t("straße")]), "\"STRASSE\"");
    assert_eq!(ok("lower", &[t("ΟΔΟΣ")]), "\"οδος\"");
    assert_eq!(ok("upper", &[t("ﬁ")]), "\"FI\"");
    // No Turkish rule: dotted capital I lowers to i with a combining dot.
    assert_eq!(ok("lower", &[t("İ")]), "\"i\u{307}\"");
    assert_eq!(ok("upper", &[t("i")]), "\"I\"");
    assert_eq!(ok("lower", &[t("")]), "\"\"");
}

// ---------------------------------------------------------------------------
// Matching only at character boundaries.

#[test]
fn a_code_point_match_inside_a_character_is_no_match() {
    let accent = "e\u{301}"; // e with a combining acute: one character
    let thumb = "👍🏽"; // thumbs up with a skin tone: one character
    let family = "👨\u{200D}👩\u{200D}👧"; // a ZWJ sequence: one character
    let flags = "🇺🇸🇫🇷"; // two flags; U+1F1F8 U+1F1EB in the middle is not a flag here

    assert!(!contains_piece(accent, "e"));
    assert!(contains_piece(accent, accent));
    assert!(!contains_piece(thumb, "👍"));
    assert!(!contains_piece(family, "👩"));
    assert!(!contains_piece(flags, "🇸🇫"));
    assert!(contains_piece(flags, "🇫🇷"));
    assert!(contains_piece("abc", ""));

    assert_eq!(ok("occurrences", &[t("e\u{301}e"), t("e")]), "1");
    assert_eq!(ok("occurrences", &[t(flags), t("🇸🇫")]), "0");
    assert_eq!(ok("occurrences", &[t(family), t("👩")]), "0");
    assert_eq!(
        ok("split", &[t("e\u{301},e"), t("e")]),
        "[\"e\u{301},\", \"\"]"
    );
    assert_eq!(ok("split", &[t(thumb), t("👍")]), format!("[\"{thumb}\"]"));
    assert_eq!(
        ok("replace", &[t(family), t("👩"), t("x")]),
        format!("\"{family}\"")
    );
    assert_eq!(
        ok("replace", &[t("ae\u{301}e"), t("e"), t("o")]),
        "\"ae\u{301}o\""
    );
    assert_eq!(ok("starts_with", &[t(thumb), t("👍")]), "false");
    assert_eq!(ok("starts_with", &[t("ae\u{301}"), t("ae")]), "false");
    assert_eq!(ok("ends_with", &[t("a👍🏽"), t("🏽")]), "false");
    assert_eq!(ok("ends_with", &[t("a👍🏽"), t(thumb)]), "true");
    assert_eq!(ok("ends_with", &[t(flags), t("🇸🇫🇷")]), "false");
    assert_eq!(ok("starts_with", &[t("abc"), t("")]), "true");
    assert_eq!(ok("ends_with", &[t("abc"), t("")]), "true");
    assert_eq!(ok("ends_with", &[t("a"), t("ab")]), "false");
    assert_eq!(ok("starts_with", &[t(""), t("a")]), "false");
}

#[test]
fn a_failed_candidate_does_not_hide_a_later_match() {
    // The first code-point match of "e" is inside "e\u{301}", the second is
    // a whole character.
    assert_eq!(ok("occurrences", &[t("e\u{301}e\u{301}xe"), t("e")]), "1");
    assert_eq!(
        ok("split", &[t("e\u{301}|e|"), t("e|")]),
        "[\"e\u{301}|\", \"\"]"
    );
}

#[test]
fn blanks_are_whole_characters() {
    // A space with a combining mark is not a space.
    assert_eq!(ok("trim", &[t(" \u{301}a ")]), "\" \u{301}a\"");
    assert_eq!(ok("words", &[t("a \u{301}b c")]), "[\"a \u{301}b\", \"c\"]");
    assert_eq!(ok("trim", &[t(" \t\n")]), "\"\"");
    assert_eq!(ok("trim", &[t("")]), "\"\"");
    assert_eq!(ok("words", &[t("")]), "[]");
    assert_eq!(ok("words", &[t(" \n\t ")]), "[]");
    assert_eq!(ok("words", &[t("one")]), "[\"one\"]");
    // A no-break space is not one of the three.
    assert_eq!(ok("trim", &[t("\u{a0}x\u{a0}")]), "\"\u{a0}x\u{a0}\"");
}

#[test]
fn split_and_join_edges() {
    assert_eq!(ok("split", &[t(""), t(",")]), "[\"\"]");
    assert_eq!(ok("split", &[t(","), t(",")]), "[\"\", \"\"]");
    assert_eq!(ok("split", &[t("abc"), t("abc")]), "[\"\", \"\"]");
    assert_eq!(ok("split", &[t("ab"), t("abc")]), "[\"ab\"]");
    assert_eq!(ok("join", &[Value::list(vec![]), t("-")]), "\"\"");
    assert_eq!(ok("join", &[texts(&["a"]), t("-")]), "\"a\"");
    assert_eq!(ok("join", &[texts(&["", ""]), t("")]), "\"\"");
    assert_eq!(ok("occurrences", &[t(""), t("a")]), "0");
    assert_eq!(ok("occurrences", &[t("aaa"), t("aa")]), "1");
    assert_eq!(ok("replace", &[t("aaa"), t("aa"), t("b")]), "\"ba\"");
    assert_eq!(ok("replace", &[t("abc"), t("x"), t("y")]), "\"abc\"");
    assert_eq!(ok("replace", &[t("abc"), t("b"), t("")]), "\"ac\"");
    assert_eq!(ok("text", &[t("")]), "\"\"");
    assert_eq!(ok("text", &[t("a\"b")]), "\"a\\\"b\"");
}

// ---------------------------------------------------------------------------
// Errors, with their rendered text, and agreement with precheck.

#[test]
fn empty_pieces_are_errors() {
    let source = "answer split(\"a,b\", \"\")";
    let p = problem("split", &[t("a,b"), t("")]);
    assert_eq!(
        render(
            &p,
            source,
            Span::new(7, 12),
            &[Span::new(13, 18), Span::new(20, 22)]
        ),
        "error at line 1, column 21\n  split needs a separator that is not empty, found \"\""
    );

    let source = "answer occurrences(\"a\", \"\")";
    let p = problem("occurrences", &[t("a"), t("")]);
    assert_eq!(
        render(
            &p,
            source,
            Span::new(7, 18),
            &[Span::new(19, 22), Span::new(24, 26)]
        ),
        "error at line 1, column 25\n  occurrences needs a piece that is not empty, found \"\""
    );

    let source = "answer replace(\"a\", \"\", \"b\")";
    let p = problem("replace", &[t("a"), t(""), t("b")]);
    assert_eq!(
        render(
            &p,
            source,
            Span::new(7, 14),
            &[Span::new(15, 18), Span::new(20, 22), Span::new(24, 27)]
        ),
        "error at line 1, column 21\n  replace needs a text to replace that is not empty, found \"\""
    );

    // An empty text, but not the argument that must not be empty.
    assert_eq!(ok("split", &[t(""), t("x")]), "[\"\"]");
    assert_eq!(ok("replace", &[t(""), t("x"), t("")]), "\"\"");
}

#[test]
fn precheck_needs_a_literal() {
    let row = |name: &str| {
        resolve_call(name, &[Type::Text, Type::Text], &Types::new(), false)
            .expect("fn")
            .expect("ok")
            .row
    };
    assert!(precheck("split", row("split"), &[None, None]).is_none());
    assert!(precheck("split", row("split"), &[None, Some(t(""))]).is_some());
    assert!(precheck("split", row("split"), &[Some(t("")), None]).is_none());
    assert!(precheck("join", 0, &[None, Some(t(""))]).is_none());
    assert!(precheck("sum", 0, &[None, Some(t(""))]).is_none());
}

#[test]
fn names_of_other_files_are_not_held() {
    let types = Types::new();
    let units = UnitRegistry::new();
    let mut budget = Budget::new(Limits::default());
    let mut cx = LibCx {
        budget: &mut budget,
        limits: Limits::default(),
        types: &types,
        units: &units,
    };
    assert!(call("sum", 0, 0, &[], &mut cx).is_none());
    assert!(call("get", 0, 1, &[t("a"), int(1)], &mut cx).is_none());
}

// ---------------------------------------------------------------------------
// Huge results are refused before they are built.

#[test]
fn huge_results_are_refused_first() {
    let big = Value::text(&"x".repeat(1000));
    let many: Vec<Value> = (0..100_000).map(|_| big.clone()).collect();
    let many = Value::list(many);
    assert!(matches!(
        run("join", &[many.clone(), t("")]),
        Err(LibError::Budget(BudgetError::Memory))
    ));

    let source = Value::text(&"a".repeat(100_000));
    assert!(matches!(
        run("replace", &[source, t("a"), big.clone()]),
        Err(LibError::Budget(BudgetError::Memory))
    ));

    // A shared value printed many times over.
    let row: Vec<Value> = (0..1000).map(|_| big.clone()).collect();
    let row = Value::list(row);
    let grid: Vec<Value> = (0..1000).map(|_| row.clone()).collect();
    assert!(matches!(
        run("text", &[Value::list(grid)]),
        Err(LibError::Budget(BudgetError::Memory))
    ));

    // A value whose walk is long runs out of steps.
    let mut nest = Value::list(vec![int(1)]);
    for _ in 0..40 {
        nest = Value::list(vec![nest.clone(), nest]);
    }
    assert!(matches!(
        run("text", &[nest]),
        Err(LibError::Budget(BudgetError::Steps))
    ));
}

#[test]
fn text_charges_number_conversions() {
    let types = Types::new();
    let units = UnitRegistry::new();
    let mut budget = Budget::new(Limits::default());
    let mut cx = LibCx {
        budget: &mut budget,
        limits: Limits::default(),
        types: &types,
        units: &units,
    };
    let small = Value::list(vec![int(1), int(2)]);
    assert!(call("text", 0, 0, &[small], &mut cx).is_some());
    assert_eq!(cx.budget.steps_used(), 0);
    // 2^4000 has 63 limbs: ceil(63^2 / 64) = 63 steps, written twice.
    let big = Value::Number(Rat::from_int(crate::num::Int::from_i128(2).pow(4000)));
    let both = Value::list(vec![Value::list(vec![big.clone()]), big]);
    assert!(call("text", 0, 0, &[both], &mut cx).is_some());
    // One step for the item below the top level, and two conversions.
    assert_eq!(cx.budget.steps_used(), 1 + 2 * 63);
}

// ---------------------------------------------------------------------------
// Properties against slow versions.

/// Pieces that make code-point matches that are not character matches
/// likely: combining marks, skin tones, ZWJ, regional indicators, blanks.
const ALPHABET: &[&str] = &[
    "a",
    "e",
    "\u{301}",
    "👍",
    "\u{1F3FD}",
    "\u{200D}",
    "👩",
    "🇺",
    "🇸",
    ",",
    " ",
    "\t",
    "\n",
    "\"",
];

fn gen_text(rng: &mut Rng, max: usize) -> String {
    let n = rng.index(max + 1);
    (0..n).map(|_| *rng.pick(ALPHABET)).collect()
}

/// The characters of `s`, from the trusted segmentation.
fn chars_of(s: &str) -> Vec<&str> {
    crate::unicode::graphemes(s).collect()
}

/// The slow matches: runs of whole characters whose concatenation is the
/// piece, leftmost first, without overlap, as character index ranges.
fn slow_matches(t: &str, piece: &str) -> Vec<(usize, usize)> {
    let g = chars_of(t);
    let mut out = Vec::new();
    let mut i = 0;
    while i < g.len() {
        let mut found = None;
        let mut acc = String::new();
        for (j, c) in g.iter().enumerate().skip(i) {
            acc.push_str(c);
            if acc == piece {
                found = Some(j + 1);
                break;
            }
            if acc.len() >= piece.len() {
                break;
            }
        }
        match found {
            Some(j) => {
                out.push((i, j));
                i = j;
            }
            None => i += 1,
        }
    }
    out
}

fn slow_split(t: &str, sep: &str) -> Vec<String> {
    let g = chars_of(t);
    let mut out = Vec::new();
    let mut from = 0;
    for (i, j) in slow_matches(t, sep) {
        out.push(g[from..i].concat());
        from = j;
    }
    out.push(g[from..].concat());
    out
}

fn slow_replace(t: &str, old: &str, new: &str) -> String {
    let g = chars_of(t);
    let mut out = String::new();
    let mut from = 0;
    for (i, j) in slow_matches(t, old) {
        out.push_str(&g[from..i].concat());
        out.push_str(new);
        from = j;
    }
    out.push_str(&g[from..].concat());
    out
}

fn slow_starts(t: &str, piece: &str) -> bool {
    let g = chars_of(t);
    (0..=g.len()).any(|j| g[..j].concat() == piece)
}

fn slow_ends(t: &str, piece: &str) -> bool {
    let g = chars_of(t);
    (0..=g.len()).any(|i| g[i..].concat() == piece)
}

fn slow_words(t: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in chars_of(t) {
        if c == " " || c == "\t" || c == "\n" {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push_str(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn slow_trim(t: &str) -> String {
    let g = chars_of(t);
    let blank = |c: &&str| *c == " " || *c == "\t" || *c == "\n";
    let start = g.iter().position(|c| !blank(c)).unwrap_or(g.len());
    let end = g.iter().rposition(|c| !blank(c)).map_or(start, |e| e + 1);
    g[start..end.max(start)].concat()
}

fn list_of(v: &Value) -> Vec<String> {
    match v {
        Value::List(items) => items
            .iter()
            .map(|i| match i {
                Value::Text(s) => s.to_string(),
                other => panic!("not text: {other:?}"),
            })
            .collect(),
        other => panic!("not a list: {other:?}"),
    }
}

fn text_res(v: &Value) -> String {
    match v {
        Value::Text(s) => s.to_string(),
        other => panic!("not text: {other:?}"),
    }
}

#[test]
fn matching_agrees_with_the_slow_version() {
    property("text matching", 0x7e47, 3000, |rng| {
        let text = gen_text(rng, 12);
        let piece = loop {
            let p = gen_text(rng, 3);
            if !p.is_empty() {
                break p;
            }
        };
        let new = gen_text(rng, 2);
        let fast_split =
            list_of(&run("split", &[t(&text), t(&piece)]).map_err(|e| format!("{e:?}"))?);
        if fast_split != slow_split(&text, &piece) {
            return Err(format!("split {text:?} {piece:?}: {fast_split:?}"));
        }
        let n = run("occurrences", &[t(&text), t(&piece)]).map_err(|e| format!("{e:?}"))?;
        if show(&n) != slow_matches(&text, &piece).len().to_string() {
            return Err(format!("occurrences {text:?} {piece:?}"));
        }
        let r = text_res(
            &run("replace", &[t(&text), t(&piece), t(&new)]).map_err(|e| format!("{e:?}"))?,
        );
        if r != slow_replace(&text, &piece, &new) {
            return Err(format!("replace {text:?} {piece:?} {new:?}: {r:?}"));
        }
        let s = run("starts_with", &[t(&text), t(&piece)]).map_err(|e| format!("{e:?}"))?;
        if show(&s) != slow_starts(&text, &piece).to_string() {
            return Err(format!("starts_with {text:?} {piece:?}"));
        }
        let e = run("ends_with", &[t(&text), t(&piece)]).map_err(|e| format!("{e:?}"))?;
        if show(&e) != slow_ends(&text, &piece).to_string() {
            return Err(format!("ends_with {text:?} {piece:?}"));
        }
        if contains_piece(&text, &piece) != !slow_matches(&text, &piece).is_empty() {
            return Err(format!("contains {text:?} {piece:?}"));
        }
        // Joining the pieces with the separator gives the text back.
        let parts: Vec<&str> = fast_split.iter().map(String::as_str).collect();
        let joined = run("join", &[texts(&parts), t(&piece)]).map_err(|e| format!("{e:?}"))?;
        if text_res(&joined) != text {
            return Err(format!("join of split {text:?} {piece:?}"));
        }
        Ok(())
    });
}

#[test]
fn words_trim_and_length_agree_with_the_slow_version() {
    property("words and trim", 0x3a11, 3000, |rng| {
        let text = gen_text(rng, 14);
        let w = list_of(&run("words", &[t(&text)]).map_err(|e| format!("{e:?}"))?);
        if w != slow_words(&text) {
            return Err(format!("words {text:?}: {w:?}"));
        }
        let tr = text_res(&run("trim", &[t(&text)]).map_err(|e| format!("{e:?}"))?);
        if tr != slow_trim(&text) {
            return Err(format!("trim {text:?}: {tr:?}"));
        }
        let n = run("length", &[t(&text)]).map_err(|e| format!("{e:?}"))?;
        if show(&n) != chars_of(&text).len().to_string() {
            return Err(format!("length {text:?}"));
        }
        let r = text_res(&run("reverse", &[t(&text)]).map_err(|e| format!("{e:?}"))?);
        let slow: String = chars_of(&text).into_iter().rev().collect();
        if r != slow {
            return Err(format!("reverse {text:?}"));
        }
        Ok(())
    });
}

fn gen_value(rng: &mut Rng, depth: u32) -> Value {
    let leaf = depth == 0 || rng.chance(1, 2);
    if leaf {
        return match rng.below(5) {
            0 => Value::text(&gen_text(rng, 4)),
            1 => Value::Bool(rng.chance(1, 2)),
            2 => Value::Number(Rat::from_i128(i128::from(rng.range_i64(-1000, 1000)))),
            3 => range(rng.range_i64(-5, 5), rng.range_i64(-5, 5)),
            _ => Value::Number(
                Rat::new(
                    crate::num::Int::from_i128(i128::from(rng.range_i64(-50, 50))),
                    crate::num::Int::from_i128(i128::from(rng.range_i64(1, 50))),
                )
                .expect("a fraction"),
            ),
        };
    }
    let n = rng.index(4);
    let items: Vec<Value> = (0..n).map(|_| gen_value(rng, depth - 1)).collect();
    match rng.below(4) {
        0 => Value::set_from(items),
        1 => {
            let map = items
                .into_iter()
                .map(|v| (v.clone(), Value::Bool(rng.chance(1, 2))))
                .collect();
            Value::Map(Rc::new(map))
        }
        2 => Value::record(
            items
                .into_iter()
                .enumerate()
                .map(|(i, v)| {
                    (
                        crate::syntax::ast::Ident::new(&format!("f{i}"), Span::new(0, 0)),
                        v,
                    )
                })
                .collect(),
        ),
        _ => Value::list(items),
    }
}

#[test]
fn the_printed_length_is_exact() {
    property("printed length", 0x9017, 2000, |rng| {
        let v = gen_value(rng, 3);
        let types = Types::new();
        let units = UnitRegistry::new();
        let mut budget = Budget::new(Limits::default());
        let mut cx = LibCx {
            budget: &mut budget,
            limits: Limits::default(),
            types: &types,
            units: &units,
        };
        let n = printed_len(&v, &types, u64::MAX, &mut cx).map_err(|e| format!("{e:?}"))?;
        let full = v.full_text(&types);
        if n != full.len() as u64 {
            return Err(format!("{full}: {n} != {}", full.len()));
        }
        if !matches!(v, Value::Text(_)) {
            let printed =
                text_res(&run("text", std::slice::from_ref(&v)).map_err(|e| format!("{e:?}"))?);
            if printed != full {
                return Err(format!("text of {full}"));
            }
        }
        Ok(())
    });
}

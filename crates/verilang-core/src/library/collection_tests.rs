//! Tests of library.md section 4, "Lists, sets and maps": every example of
//! the document and of the corpus, every stated error with its rendered
//! text, every form, ranges that must not be built, the refusals of the
//! enumerations at their edges, and slow, obviously correct versions of each
//! function compared on generated inputs.

use super::*;
use crate::budget::{Budget, Limits};
use crate::library::{CompoundUnit, LibCx, Quantity, UnitRegistry, resolve_call};
use crate::syntax::Span;
use crate::testkit::{Rng, property};
use crate::types::{Type, Types};
use crate::value::equal;

// ---------------------------------------------------------------------------
// Helpers

fn int(v: i64) -> Value {
    Value::int(v)
}

fn ints(vs: &[i64]) -> Value {
    Value::list(vs.iter().map(|&v| int(v)).collect())
}

fn text(t: &str) -> Value {
    Value::text(t)
}

fn texts(ts: &[&str]) -> Value {
    Value::list(ts.iter().map(|t| text(t)).collect())
}

fn big(digits: &str) -> Int {
    Int::parse_decimal(digits).unwrap()
}

fn range(lo: i64, hi: i64) -> Value {
    Value::Range(Int::from_i64(lo), Int::from_i64(hi))
}

fn big_range(lo: &str, hi: &str) -> Value {
    Value::Range(big(lo), big(hi))
}

/// `1 km`, `1000 m`, `2.5 h`: a number and one built-in unit.
fn qty(n: &str, unit: &str) -> Value {
    let value = Rat::parse_literal(n, 1000).unwrap();
    let q = Quantity::of(value, CompoundUnit::builtin(unit).unwrap()).unwrap();
    Value::Quantity(Rc::new(q))
}

fn map(entries: Vec<(Value, Value)>) -> Value {
    Value::Map(Rc::new(entries.into_iter().collect()))
}

/// The type the checker would give a value, enough for these tests.
fn type_of(v: &Value) -> Type {
    match v {
        Value::Number(n) if n.is_whole() => Type::Int,
        Value::Number(_) => Type::Number,
        Value::Text(_) => Type::Text,
        Value::Bool(_) => Type::Bool,
        Value::Quantity(q) => Type::Quantity(q.dimension().clone()),
        Value::Scaled(q) => Type::Quantity(q.dimension().clone()),
        Value::Date(..) => Type::Date,
        Value::Time(_) => Type::Time,
        Value::Moment(_) => Type::Moment,
        Value::Offset(_) => Type::Offset,
        Value::List(items) => Type::list(items.first().map_or(Type::Any, type_of)),
        Value::Set(items) => Type::set(items.iter().next().map_or(Type::Any, type_of)),
        Value::Map(entries) => match entries.iter().next() {
            Some((k, v)) => Type::map(type_of(k), type_of(v)),
            None => Type::map(Type::Any, Type::Any),
        },
        Value::Range(..) => Type::Range,
        Value::Named(id, _) => Type::Named(*id),
        Value::Exact(_) => Type::Number,
        Value::Formula(_) => Type::Formula,
        Value::Solutions(_) => Type::Solutions,
        Value::Record(_) | Value::Estimated(_) => Type::Any,
    }
}

/// The call as the interpreter makes it: the form chosen by
/// `resolve_call`, then `library::call`. Also asserts that `precheck`, given
/// the literal arguments, agrees with the call.
fn call_with(limits: Limits, name: &str, args: Vec<Value>) -> Result<Value, LibError> {
    let types = Types::new();
    let units = UnitRegistry::new();
    let mut budget = Budget::new(limits);
    let arg_types: Vec<Type> = args.iter().map(type_of).collect();
    let chosen = resolve_call(name, &arg_types, &types, false)
        .expect("a library function")
        .expect("the call checks");
    let mut cx = LibCx {
        budget: &mut budget,
        limits,
        types: &types,
        units: &units,
    };
    let result = crate::library::call(chosen.row, chosen.overload, &args, &mut cx);
    let literals: Vec<Option<Value>> = args
        .iter()
        .map(|v| matches!(v, Value::Number(_) | Value::Text(_)).then(|| v.clone()))
        .collect();
    let pre = crate::library::precheck(chosen.row, &literals);
    if let Some(p) = &pre {
        match &result {
            Err(LibError::Problem(q)) => assert_eq!(p, q, "precheck and call of {name}"),
            other => panic!("precheck of {name} says {p:?}, the call gives {other:?}"),
        }
    }
    // Where every argument the rule reads is a literal, the call's error
    // must have been found before the program runs.
    let decidable = match name {
        "get" => literals.iter().all(Option::is_some),
        "combinations" => matches!(
            &result,
            Err(LibError::Problem(q)) if q.kind == ErrorKind::InvalidArgument
        ),
        _ => false,
    };
    if decidable && let Err(LibError::Problem(q)) = &result {
        assert_eq!(pre.as_ref(), Some(q), "precheck of {name} missed it");
    }
    result
}

fn call(name: &str, args: Vec<Value>) -> Result<Value, LibError> {
    call_with(Limits::DEFAULT, name, args)
}

fn show(v: &Value) -> String {
    v.full_text(&Types::new())
}

/// The value of a call, printed.
fn ok(name: &str, args: Vec<Value>) -> String {
    match call(name, args) {
        Ok(v) => show(&v),
        Err(e) => panic!("{name} failed: {e:?}"),
    }
}

fn problem(result: Result<Value, LibError>) -> LiteralProblem {
    match result {
        Err(LibError::Problem(p)) => p,
        other => panic!("expected a program error, got {other:?}"),
    }
}

/// The error rendered on a one-line source, pointing at the function name
/// at column 8, as `answer f(…)` would.
fn rendered(result: Result<Value, LibError>, source: &str) -> String {
    let start = u32::try_from("answer ".len()).unwrap();
    problem(result)
        .diagnostic(Span::new(start, start + 3), &[])
        .render(source)
}

fn budget_error(result: Result<Value, LibError>) -> BudgetError {
    match result {
        Err(LibError::Budget(b)) => b,
        other => panic!("expected a budget error, got {other:?}"),
    }
}

fn limits_with_steps(steps: u64) -> Limits {
    Limits {
        steps,
        ..Limits::DEFAULT
    }
}

// ---------------------------------------------------------------------------
// The examples of library.md and of the corpus

#[test]
fn get_counts_from_one() {
    assert_eq!(ok("get", vec![ints(&[10, 20, 30]), int(2)]), "20");
    assert_eq!(ok("get", vec![ints(&[10, 20, 30]), int(1)]), "10");
    assert_eq!(ok("get", vec![ints(&[10, 20, 30]), int(3)]), "30");
    assert_eq!(ok("get", vec![text("abc"), int(1)]), "\"a\"");
    let m = map(vec![(text("bolt"), int(4)), (text("nut"), int(10))]);
    assert_eq!(ok("get", vec![m, text("bolt")]), "4");
}

#[test]
fn get_of_text_gives_one_character_as_a_reader_sees_it() {
    // An `e` with a combining accent, then a flag: two characters.
    let t = text("e\u{301}\u{1F1EB}\u{1F1F7}x");
    assert_eq!(ok("get", vec![t.clone(), int(1)]), "\"e\u{301}\"");
    assert_eq!(ok("get", vec![t.clone(), int(2)]), "\"\u{1F1EB}\u{1F1F7}\"");
    assert_eq!(ok("get", vec![t.clone(), int(3)]), "\"x\"");
    assert_eq!(
        rendered(call("get", vec![t, int(4)]), "answer get(t, 4)"),
        "error at line 1, column 8\n  position 4 is outside 1..3"
    );
}

#[test]
fn get_errors_are_worded_as_output_md_says() {
    // corpus/errors/out-of-range.veri
    assert_eq!(
        rendered(
            call("get", vec![ints(&[1, 2, 3]), int(5)]),
            "answer get([1, 2, 3], 5)"
        ),
        "error at line 1, column 8\n  position 5 is outside 1..3"
    );
    // corpus/errors/out-of-range-text.veri: decided before the program runs.
    assert_eq!(
        rendered(
            call("get", vec![text("abc"), int(0)]),
            "answer get(\"abc\", 0)"
        ),
        "error at line 1, column 8\n  position 0 is outside 1..3"
    );
    assert_eq!(
        problem(call("get", vec![ints(&[1]), int(-1)])),
        LiteralProblem::new(ErrorKind::OutOfRange, vec!["-1".into(), "1".into()])
    );
    assert_eq!(
        problem(call("get", vec![ints(&[]), int(1)])).fills,
        vec!["1".to_string(), "0".to_string()]
    );
    assert_eq!(
        problem(call("get", vec![text(""), int(1)])).fills,
        vec!["1".to_string(), "0".to_string()]
    );
    let huge = Value::Number(Rat::from_int(big("100000000000000000000000000000")));
    assert_eq!(
        problem(call("get", vec![text("ab"), huge])).fills,
        vec![
            "100000000000000000000000000000".to_string(),
            "2".to_string()
        ]
    );
    // corpus/errors/missing-key.veri: the message names the key; the hint's
    // fill-ins are the arguments as written, which the evaluator adds.
    let p = problem(call("get", vec![map(vec![(text("a"), int(1))]), text("b")]));
    assert_eq!(p.kind, ErrorKind::MissingKey);
    assert_eq!(
        p.diagnostic(Span::new(7, 10), &[]).message,
        "key not found: \"b\""
    );
    assert_eq!(p.hint, Some((0, Vec::new())));
    assert_eq!(p.arg, None);
}

#[test]
fn a_map_key_is_found_by_the_language_equality() {
    let m = map(vec![(qty("1", "km"), text("one"))]);
    assert_eq!(ok("get", vec![m, qty("1000", "m")]), "\"one\"");
}

#[test]
fn first_and_last() {
    assert_eq!(ok("first", vec![ints(&[5, 6, 7])]), "5");
    assert_eq!(ok("last", vec![ints(&[5, 6, 7])]), "7");
    assert_eq!(ok("first", vec![ints(&[9])]), "9");
    assert_eq!(ok("last", vec![ints(&[9])]), "9");
    // corpus/errors/empty-collection-first.veri
    assert_eq!(
        rendered(call("first", vec![ints(&[])]), "answer first([])"),
        "error at line 1, column 8\n  first of an empty list"
    );
    assert_eq!(
        problem(call("last", vec![ints(&[])]))
            .diagnostic(Span::new(0, 1), &[])
            .message,
        "last of an empty list"
    );
}

#[test]
fn sort_examples() {
    assert_eq!(ok("sort", vec![ints(&[3, 1, 2])]), "[1, 2, 3]");
    assert_eq!(
        ok("sort", vec![texts(&["banana", "Apple", "cherry"])]),
        "[\"Apple\", \"banana\", \"cherry\"]"
    );
    // corpus/quantities/sort-quantities-stable.veri
    let qs = Value::list(vec![qty("1", "km"), qty("500", "m"), qty("1000", "m")]);
    assert_eq!(ok("sort", vec![qs]), "[500 m, 1 km, 1000 m]");
    // corpus/quantities/sort-dates.veri
    let ds = Value::list(vec![Value::Date(2027, 1, 1), Value::Date(2026, 12, 11)]);
    assert_eq!(
        ok("sort", vec![ds]),
        "[date(2026, 12, 11), date(2027, 1, 1)]"
    );
    assert_eq!(ok("sort", vec![ints(&[])]), "[]");
    // The dictionary order: by lower case, then as written.
    assert_eq!(
        ok("sort", vec![texts(&["b", "B", "a", "A", "\u{e9}", "E"])]),
        "[\"A\", \"a\", \"B\", \"b\", \"E\", \"\u{e9}\"]"
    );
    // Fractions and negatives.
    let ns = Value::list(vec![
        int(2),
        Value::Number(Rat::new(Int::from_i64(-1), Int::from_i64(3)).unwrap()),
        int(-5),
    ]);
    assert_eq!(ok("sort", vec![ns]), "[-5, -1/3, 2]");
}

#[test]
fn unique_distinct_and_tally() {
    assert_eq!(ok("unique", vec![ints(&[3, 1, 3, 2, 1])]), "[3, 1, 2]");
    assert_eq!(ok("unique", vec![ints(&[])]), "[]");
    assert_eq!(
        ok(
            "unique",
            vec![Value::list(vec![qty("1", "km"), qty("1000", "m")])]
        ),
        "[1 km]"
    );
    assert_eq!(ok("distinct", vec![int(1), int(2), int(3)]), "true");
    assert_eq!(ok("distinct", vec![int(1), int(2), int(1)]), "false");
    assert_eq!(ok("distinct", vec![ints(&[1, 2, 1])]), "false");
    assert_eq!(ok("distinct", vec![ints(&[])]), "true");
    assert_eq!(
        ok("distinct", vec![qty("1", "km"), qty("1000", "m")]),
        "false"
    );
    assert_eq!(ok("distinct", vec![ints(&[1, 2]), ints(&[1, 2])]), "false");
    assert_eq!(
        ok("tally", vec![texts(&["a", "b", "a"])]),
        "{\"a\": 2, \"b\": 1}"
    );
    assert_eq!(ok("tally", vec![ints(&[])]), "{}");
    assert_eq!(
        ok(
            "tally",
            vec![Value::list(vec![qty("1000", "m"), qty("1", "km")])]
        ),
        "{1000 m: 2}"
    );
}

#[test]
fn sets_and_maps() {
    assert_eq!(
        ok(
            "set",
            vec![Value::list(vec![qty("1", "km"), qty("1000", "m")])]
        ),
        "set([1 km])"
    );
    assert_eq!(ok("set", vec![ints(&[3, 1, 2, 1])]), "set([1, 2, 3])");
    assert_eq!(
        ok("set", vec![texts(&["banana", "Apple", "cherry"])]),
        "set([\"Apple\", \"banana\", \"cherry\"])"
    );
    assert_eq!(
        ok(
            "set",
            vec![Value::list(vec![Value::Bool(true), Value::Bool(false)])]
        ),
        "set([false, true])"
    );
    assert_eq!(
        ok(
            "set",
            vec![Value::list(vec![
                ints(&[2, 1]),
                ints(&[1, 5]),
                ints(&[1, 2])
            ])]
        ),
        "set([[1, 2], [1, 5], [2, 1]])"
    );
    assert_eq!(ok("set", vec![ints(&[])]), "set([])");
    let s = Value::set_from([int(3), int(1), int(2)]);
    assert_eq!(ok("list", vec![s]), "[1, 2, 3]");
    let m = map(vec![(text("nut"), int(10)), (text("bolt"), int(4))]);
    assert_eq!(ok("keys", vec![m.clone()]), "[\"bolt\", \"nut\"]");
    assert_eq!(ok("values", vec![m]), "[4, 10]");
    let empty = map(Vec::new());
    assert_eq!(ok("keys", vec![empty.clone()]), "[]");
    assert_eq!(ok("values", vec![empty]), "[]");
}

#[test]
fn set_operations() {
    let a = Value::set_from([int(1), int(2), int(3)]);
    let b = Value::set_from([int(2), int(3), int(4)]);
    assert_eq!(ok("union", vec![a.clone(), b.clone()]), "set([1, 2, 3, 4])");
    assert_eq!(
        ok("intersection", vec![a.clone(), b.clone()]),
        "set([2, 3])"
    );
    assert_eq!(ok("difference", vec![a.clone(), b.clone()]), "set([1])");
    assert_eq!(ok("difference", vec![b, a]), "set([4])");
    // Of two equal items the first set's is kept.
    let km = Value::set_from([qty("1", "km")]);
    let m = Value::set_from([qty("1000", "m"), qty("2", "m")]);
    assert_eq!(ok("union", vec![km.clone(), m.clone()]), "set([2 m, 1 km])");
    assert_eq!(
        ok("union", vec![m.clone(), km.clone()]),
        "set([2 m, 1000 m])"
    );
    assert_eq!(
        ok("intersection", vec![km.clone(), m.clone()]),
        "set([1 km])"
    );
    assert_eq!(
        ok("intersection", vec![m.clone(), km.clone()]),
        "set([1000 m])"
    );
    assert_eq!(ok("difference", vec![m, km]), "set([2 m])");
}

#[test]
fn enumeration_examples() {
    assert_eq!(
        ok("permutations", vec![ints(&[1, 2, 3])]),
        "[[1, 2, 3], [1, 3, 2], [2, 1, 3], [2, 3, 1], [3, 1, 2], [3, 2, 1]]"
    );
    assert_eq!(
        ok("combinations", vec![ints(&[1, 2, 3]), int(2)]),
        "[[1, 2], [1, 3], [2, 3]]"
    );
    assert_eq!(ok("subsets", vec![ints(&[1, 2])]), "[[], [1], [2], [1, 2]]");
    // Edges.
    assert_eq!(ok("permutations", vec![ints(&[])]), "[[]]");
    assert_eq!(ok("permutations", vec![ints(&[7, 7])]), "[[7, 7], [7, 7]]");
    assert_eq!(ok("combinations", vec![ints(&[1, 2]), int(0)]), "[[]]");
    assert_eq!(ok("combinations", vec![ints(&[]), int(0)]), "[[]]");
    assert_eq!(ok("combinations", vec![ints(&[1, 2]), int(2)]), "[[1, 2]]");
    assert_eq!(ok("combinations", vec![ints(&[1, 2]), int(3)]), "[]");
    assert_eq!(ok("subsets", vec![ints(&[])]), "[[]]");
    assert_eq!(
        ok("subsets", vec![ints(&[3, 1, 2])]),
        "[[], [3], [1], [2], [3, 1], [3, 2], [1, 2], [3, 1, 2]]"
    );
    let huge = Value::Number(Rat::from_int(big("1000000000000000000000000")));
    assert_eq!(ok("combinations", vec![ints(&[1, 2]), huge]), "[]");
}

#[test]
fn a_negative_size_is_refused_before_the_program_runs() {
    assert_eq!(
        rendered(
            call("combinations", vec![ints(&[1, 2]), int(-1)]),
            "answer combinations([1, 2], -1)"
        ),
        "error at line 1, column 8\n  combinations needs a whole number of at least 0, found -1"
    );
    let row = FUNCTIONS
        .iter()
        .position(|f| f.name == "combinations")
        .unwrap();
    let p = crate::library::precheck(row, &[None, Some(int(-3))]).expect("decided");
    assert_eq!(p.fills, vec!["combinations", NAT_NEEDS, "-3"]);
    assert!(crate::library::precheck(row, &[None, Some(int(0))]).is_none());
    assert!(crate::library::precheck(row, &[None, None]).is_none());
}

#[test]
fn precheck_decides_only_what_literals_decide() {
    let get_text = FUNCTIONS
        .iter()
        .position(|f| f.signature == "get(t: Text, position: Whole)")
        .unwrap();
    assert!(crate::library::precheck(get_text, &[Some(text("abc")), Some(int(3))]).is_none());
    assert!(crate::library::precheck(get_text, &[Some(text("abc")), None]).is_none());
    assert!(crate::library::precheck(get_text, &[None, Some(int(0))]).is_none());
    let half = Value::Number(Rat::new(Int::one(), Int::from_i64(2)).unwrap());
    // Not whole: `check_literals` reports that first.
    assert!(crate::library::precheck(get_text, &[Some(text("abc")), Some(half)]).is_none());
    // Every row of this file with no literal arguments decides nothing.
    for (row, f) in FUNCTIONS.iter().enumerate() {
        assert!(
            precheck(f.name, row, &[None, None]).is_none(),
            "{}",
            f.signature
        );
    }
}

#[test]
fn other_sections_are_not_held_here() {
    let types = Types::new();
    let units = UnitRegistry::new();
    let mut budget = Budget::new(Limits::DEFAULT);
    let mut cx = LibCx {
        budget: &mut budget,
        limits: Limits::DEFAULT,
        types: &types,
        units: &units,
    };
    for (row, f) in FUNCTIONS.iter().enumerate() {
        let mine = matches!(
            f.name,
            "get"
                | "first"
                | "last"
                | "sort"
                | "unique"
                | "position"
                | "distinct"
                | "tally"
                | "set"
                | "list"
                | "keys"
                | "values"
                | "union"
                | "intersection"
                | "difference"
                | "permutations"
                | "combinations"
                | "subsets"
                | "probability"
                | "reachable"
                | "shortest_path"
                | "connected"
                | "has_cycle"
                | "dependencies"
                | "topological_sort"
                | "dependency_layers"
                | "flatten"
                | "reshape"
                | "transpose"
                | "blocks"
                | "matmul"
                | "assignments"
                | "bidirectional_path"
                | "cheapest_path"
                | "astar_path"
                | "path_cost"
        );
        let overload = signatures().iter().find(|s| s.row == row).unwrap().overload;
        let held = super::call(f.name, row, overload, &[], &mut cx).is_some();
        assert_eq!(held, mine, "{}", f.signature);
    }
}

#[test]
fn wrong_kinds_are_internal_errors_not_panics() {
    let types = Types::new();
    let units = UnitRegistry::new();
    let mut budget = Budget::new(Limits::DEFAULT);
    let mut cx = LibCx {
        budget: &mut budget,
        limits: Limits::DEFAULT,
        types: &types,
        units: &units,
    };
    let odd = [
        vec![],
        vec![int(1)],
        vec![text("x"), text("y")],
        vec![Value::Bool(true), int(1), int(2)],
    ];
    for (row, f) in FUNCTIONS.iter().enumerate() {
        let overload = signatures().iter().find(|s| s.row == row).unwrap().overload;
        for args in &odd {
            if let Some(Err(LibError::Problem(p))) =
                super::call(f.name, row, overload, args, &mut cx)
            {
                assert!(
                    matches!(
                        p.kind,
                        ErrorKind::Internal | ErrorKind::OutOfRange | ErrorKind::MissingKey
                    ),
                    "{} {args:?}: {p:?}",
                    f.signature
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Ranges

#[test]
fn ranges_are_read_without_being_built() {
    let huge = || range(1, 1_000_000_000);
    let giant = || big_range("1", "1000000000000000000000000000000");
    assert_eq!(ok("get", vec![huge(), int(999_999_999)]), "999999999");
    assert_eq!(ok("get", vec![giant(), int(5)]), "5");
    assert_eq!(ok("first", vec![giant()]), "1");
    assert_eq!(ok("last", vec![giant()]), "1000000000000000000000000000000");
    assert_eq!(ok("distinct", vec![giant()]), "true");
    assert_eq!(
        rendered(
            call("get", vec![range(1, 10), int(11)]),
            "answer get(1..10, 11)"
        ),
        "error at line 1, column 8\n  position 11 is outside 1..10"
    );
    assert_eq!(
        problem(call("get", vec![range(10, 1), int(1)])).fills,
        vec!["1", "0"]
    );
    assert_eq!(
        problem(call("first", vec![range(10, 1)])).kind,
        ErrorKind::EmptyCollection
    );
    assert_eq!(ok("get", vec![range(-3, 3), int(1)]), "-3");
}

#[test]
fn ranges_become_lists_where_the_result_is_one() {
    assert_eq!(ok("sort", vec![range(1, 3)]), "[1, 2, 3]");
    assert_eq!(ok("sort", vec![range(3, 1)]), "[]");
    assert_eq!(ok("unique", vec![range(1, 3)]), "[1, 2, 3]");
    assert_eq!(ok("set", vec![range(-1, 1)]), "set([-1, 0, 1])");
    assert_eq!(ok("tally", vec![range(1, 2)]), "{1: 1, 2: 1}");
    assert_eq!(ok("tally", vec![range(2, 1)]), "{}");
    assert_eq!(
        ok("permutations", vec![range(1, 3)]),
        "[[1, 2, 3], [1, 3, 2], [2, 1, 3], [2, 3, 1], [3, 1, 2], [3, 2, 1]]"
    );
    assert_eq!(
        ok("combinations", vec![range(1, 3), int(2)]),
        "[[1, 2], [1, 3], [2, 3]]"
    );
    assert_eq!(ok("subsets", vec![range(1, 2)]), "[[], [1], [2], [1, 2]]");
    assert_eq!(ok("combinations", vec![giant_range(), int(0)]), "[[]]");
}

fn giant_range() -> Value {
    big_range("1", "1000000000000000000000000000000")
}

#[test]
fn a_range_too_large_to_hold_is_out_of_memory_before_it_is_built() {
    for name in ["sort", "unique", "set", "tally"] {
        assert_eq!(
            budget_error(call(name, vec![range(1, 1_000_000_000_000)])),
            BudgetError::Memory,
            "{name}"
        );
        assert_eq!(
            budget_error(call(name, vec![giant_range()])),
            BudgetError::Memory,
            "{name}"
        );
    }
    // One choice of every item: one list, too long to hold.
    assert_eq!(
        budget_error(call(
            "combinations",
            vec![range(1, 1_000_000_000_000), int(1_000_000_000_000)]
        )),
        BudgetError::Memory
    );
    // The memory budget counts what is already used.
    let tight = Limits {
        memory_bytes: 16 + 8 * 3 - 1,
        ..Limits::DEFAULT
    };
    assert_eq!(
        budget_error(call_with(tight, "sort", vec![range(1, 3)])),
        BudgetError::Memory
    );
    let enough = Limits {
        memory_bytes: 16 + 8 * 3,
        ..Limits::DEFAULT
    };
    assert!(call_with(enough, "sort", vec![range(1, 3)]).is_ok());
}

// ---------------------------------------------------------------------------
// The refusal of large enumerations

#[test]
fn enumerations_are_refused_when_the_count_passes_the_steps_that_remain() {
    // 3! = 6 lists: allowed with exactly 6 steps left, refused with 5.
    assert!(call_with(limits_with_steps(6), "permutations", vec![ints(&[1, 2, 3])]).is_ok());
    let p = problem(call_with(
        limits_with_steps(5),
        "permutations",
        vec![ints(&[1, 2, 3])],
    ));
    assert_eq!(
        p.diagnostic(Span::new(7, 19), &[])
            .render("answer permutations([1, 2, 3])"),
        "error at line 1, column 8\n  6 cases is more than the budget of 5 steps\n  narrow the ranges or add a condition"
    );
    // One case is singular.
    let p = problem(call_with(
        limits_with_steps(0),
        "combinations",
        vec![ints(&[1]), int(1)],
    ));
    assert_eq!(
        p.diagnostic(Span::new(0, 1), &[]).message,
        "1 case is more than the budget of 0 steps"
    );
    // With the default budget.
    let ten: Vec<i64> = (1..=10).collect();
    assert_eq!(
        problem(call("permutations", vec![ints(&ten)])).fills,
        vec!["3628800", "1000000"]
    );
    let twenty: Vec<i64> = (1..=20).collect();
    assert_eq!(
        problem(call("subsets", vec![ints(&twenty)])).fills,
        vec!["1048576", "1000000"]
    );
    assert_eq!(
        problem(call("combinations", vec![range(1, 1_000_001), int(1)])).fills,
        vec!["1000001", "1000000"]
    );
    assert_eq!(
        problem(call(
            "combinations",
            vec![big_range("1", "1000000000000000000"), int(2)]
        ))
        .fills,
        vec!["499999999999999999500000000000000000", "1000000"]
    );
    assert_eq!(
        problem(call("permutations", vec![range(1, 25)])).fills,
        vec!["15511210043330985984000000", "1000000"]
    );
    // Steps already used count.
    let types = Types::new();
    let units = UnitRegistry::new();
    let mut budget = Budget::new(limits_with_steps(10));
    budget.charge(5).unwrap();
    let mut cx = LibCx {
        budget: &mut budget,
        limits: limits_with_steps(10),
        types: &types,
        units: &units,
    };
    let row = FUNCTIONS
        .iter()
        .position(|f| f.name == "permutations")
        .unwrap();
    let p = problem(crate::library::call(row, 0, &[ints(&[1, 2, 3])], &mut cx));
    assert_eq!(p.fills, vec!["6", "5"]);
}

#[test]
fn a_count_too_long_to_write_is_number_too_large() {
    assert_eq!(
        budget_error(call("permutations", vec![giant_range()])),
        BudgetError::Digits
    );
    assert_eq!(
        budget_error(call(
            "combinations",
            vec![
                giant_range(),
                Value::Number(Rat::from_int(big("500000000000000000000000000000")))
            ]
        )),
        BudgetError::Digits
    );
    assert_eq!(
        budget_error(call("subsets", vec![giant_range()])),
        BudgetError::Digits
    );
    assert_eq!(
        budget_error(call("subsets", vec![range(1, 1_000_000)])),
        BudgetError::Digits
    );
    // A small digit limit never refuses a count that fits in a `u64`.
    let small = Limits {
        number_digits: 1,
        steps: 10,
        ..Limits::DEFAULT
    };
    assert_eq!(
        problem(call_with(small, "permutations", vec![range(1, 5)])).fills,
        vec!["120", "10"]
    );
}

// ---------------------------------------------------------------------------
// The counts against slow versions

/// `C(n, k)` for every `n` up to `rows`, by Pascal's triangle with `Int`
/// additions.
fn pascal(rows: usize) -> Vec<Vec<Int>> {
    let mut out: Vec<Vec<Int>> = vec![vec![Int::one()]];
    for n in 1..=rows {
        let prev = &out[n - 1];
        let mut row = vec![Int::one(); n + 1];
        for k in 1..n {
            row[k] = &prev[k - 1] + &prev[k];
        }
        out.push(row);
    }
    out
}

#[test]
fn counts_agree_with_slow_versions() {
    let triangle = pascal(120);
    for (n, row) in triangle.iter().enumerate() {
        let ni = Int::from_usize(n);
        for (k, expected) in row.iter().enumerate() {
            let got = combination_count(&ni, &Int::from_usize(k), 1000).unwrap();
            assert_eq!(&got, expected, "C({n}, {k})");
        }
        assert!(
            combination_count(&ni, &Int::from_usize(n + 1), 1000)
                .unwrap()
                .is_zero()
        );
        assert!(
            combination_count(&ni, &Int::from_i64(-1), 1000)
                .unwrap()
                .is_zero()
        );
        let mut fact = Int::one();
        for i in 2..=n {
            fact = &fact * &Int::from_usize(i);
        }
        assert_eq!(permutation_count(&ni, 1000).unwrap(), fact, "{n}!");
        let two = Int::from_i64(2).pow(u64::try_from(n).unwrap());
        assert_eq!(subset_count(&ni, 1000).unwrap(), two, "2^{n}");
    }
}

#[test]
fn counts_are_refused_exactly_when_too_long() {
    // For every small digit limit, a count is given exactly when it has at
    // most that many digits, and refused otherwise: the lower bound never
    // refuses a count that fits.
    let triangle = pascal(150);
    for digits in 1..=40u64 {
        for (n, row) in triangle.iter().enumerate() {
            let ni = Int::from_usize(n);
            for (k, exact) in row.iter().enumerate() {
                let got = combination_count(&ni, &Int::from_usize(k), digits);
                if exact.fits_digits(digits) {
                    assert_eq!(got.ok().as_ref(), Some(exact), "C({n}, {k}) at {digits}");
                } else {
                    assert!(
                        matches!(got, Err(LibError::Budget(BudgetError::Digits))),
                        "C({n}, {k}) at {digits}"
                    );
                }
            }
            let fact = (2..=n).fold(Int::one(), |f, i| &f * &Int::from_usize(i));
            let got = permutation_count(&ni, digits);
            assert_eq!(got.is_ok(), fact.fits_digits(digits), "{n}! at {digits}");
            let two = Int::from_i64(2).pow(u64::try_from(n).unwrap());
            let got = subset_count(&ni, digits);
            assert_eq!(got.is_ok(), two.fits_digits(digits), "2^{n} at {digits}");
        }
    }
}

#[test]
fn the_lower_bound_refuses_large_counts_at_once() {
    property("combination lower bound", 0xC0FFEE, 200, |rng| {
        let n = Int::from_u64(rng.next_u64()) * Int::from_u64(rng.next_u64() | 1);
        let k = n.div_rem_trunc(&Int::from_i64(3)).unwrap().0;
        match combination_count(&n, &k, 100_000) {
            Err(LibError::Budget(BudgetError::Digits)) => Ok(()),
            other => Err(format!("C({n}, {k}) gave {other:?}")),
        }
    });
}

// ---------------------------------------------------------------------------
// The functions against slow versions

/// A random list of small numbers, text or quantities, so that equal items
/// with different spellings occur.
fn random_list(rng: &mut Rng, max_len: u64) -> Value {
    let len = rng.below(max_len + 1);
    let kind = rng.below(3);
    let items = (0..len)
        .map(|_| match kind {
            0 => int(rng.range_i64(-3, 3)),
            1 => text(rng.pick(&["a", "A", "b", "B", "\u{e9}", "", "ab"])),
            _ => {
                let metres = rng.range_i64(0, 3) * 500;
                if metres % 1000 == 0 && rng.chance(1, 2) {
                    qty(&(metres / 1000).to_string(), "km")
                } else {
                    qty(&metres.to_string(), "m")
                }
            }
        })
        .collect();
    Value::list(items)
}

fn items_of(v: &Value) -> Vec<Value> {
    match v {
        Value::List(items) => items.to_vec(),
        other => panic!("not a list: {other:?}"),
    }
}

fn eq(a: &Value, b: &Value) -> bool {
    equal(a, b).unwrap_or(false)
}

#[test]
fn sort_is_a_stable_sort_by_the_language_order() {
    property("sort", 0x5047, 300, |rng| {
        let xs = random_list(rng, 12);
        // Insertion sort: each item goes after every item not greater.
        let mut expected: Vec<Value> = Vec::new();
        for item in items_of(&xs) {
            let at = expected
                .iter()
                .rposition(|e| compare(e, &item) != Some(Ordering::Greater))
                .map_or(0, |i| i + 1);
            expected.insert(at, item);
        }
        let got = call("sort", vec![xs.clone()]).map_err(|e| format!("{e:?}"))?;
        crate::testkit::compare_text(&show(&Value::list(expected)), &show(&got))
            .map_err(|d| format!("sort {}: {d}", show(&xs)))
    });
}

#[test]
fn merge_sort_is_stable_on_long_lists() {
    property("merge sort", 0x10_57, 20, |rng| {
        let len = rng.below(3000);
        // Pairs (key, position): sorted by key alone, positions must rise
        // within one key.
        let items: Vec<Value> = (0..len)
            .map(|i| {
                let km = rng.range_i64(0, 5);
                if i % 2 == 0 {
                    qty(&km.to_string(), "km")
                } else {
                    qty(&(km * 1000).to_string(), "m")
                }
            })
            .collect();
        let sorted = merge_sort(items.clone());
        let mut expected = items.clone();
        expected.sort_by(order); // the standard library's sort is stable
        if show(&Value::list(sorted)) == show(&Value::list(expected)) {
            Ok(())
        } else {
            Err("differs from the standard stable sort".into())
        }
    });
}

#[test]
fn unique_distinct_tally_and_set_agree_with_slow_versions() {
    property("unique and friends", 0xD157, 300, |rng| {
        let xs = random_list(rng, 10);
        let items = items_of(&xs);
        let mut firsts: Vec<Value> = Vec::new();
        let mut counts: Vec<(Value, u64)> = Vec::new();
        for item in &items {
            if !firsts.iter().any(|f| eq(f, item)) {
                firsts.push(item.clone());
            }
            match counts.iter_mut().find(|(k, _)| eq(k, item)) {
                Some((_, n)) => *n += 1,
                None => counts.push((item.clone(), 1)),
            }
        }
        let distinct = firsts.len() == items.len();
        let unique = call("unique", vec![xs.clone()]).map_err(|e| format!("{e:?}"))?;
        if show(&unique) != show(&Value::list(firsts.clone())) {
            return Err(format!("unique {}", show(&xs)));
        }
        let d = call("distinct", vec![xs.clone()]).map_err(|e| format!("{e:?}"))?;
        if show(&d) != distinct.to_string() {
            return Err(format!("distinct {}", show(&xs)));
        }
        if items.len() >= 2 {
            let d = call("distinct", items.clone()).map_err(|e| format!("{e:?}"))?;
            if show(&d) != distinct.to_string() {
                return Err(format!("distinct(…) {}", show(&xs)));
            }
        }
        // The set: the first appearances, in printing order.
        let mut sorted_firsts = firsts.clone();
        sorted_firsts.sort();
        let set = call("set", vec![xs.clone()]).map_err(|e| format!("{e:?}"))?;
        let as_list = call("list", vec![set.clone()]).map_err(|e| format!("{e:?}"))?;
        if show(&as_list) != show(&Value::list(sorted_firsts)) {
            return Err(format!("set {}", show(&xs)));
        }
        let tally = call("tally", vec![xs.clone()]).map_err(|e| format!("{e:?}"))?;
        counts.sort_by(|a, b| a.0.cmp(&b.0));
        let expected = map(counts
            .into_iter()
            .map(|(k, n)| (k, Value::Number(Rat::from_u64(n))))
            .collect());
        if show(&tally) != show(&expected) {
            return Err(format!("tally {}", show(&xs)));
        }
        let keys = call("keys", vec![tally.clone()]).map_err(|e| format!("{e:?}"))?;
        if show(&keys) != show(&as_list) {
            return Err(format!("keys of tally {}", show(&xs)));
        }
        Ok(())
    });
}

#[test]
fn set_operations_agree_with_slow_versions() {
    property("set operations", 0x5E7, 300, |rng| {
        let a = call("set", vec![random_list(rng, 6)]).map_err(|e| format!("{e:?}"))?;
        // Both sets need one item type for the call to check.
        let b_list = match &a {
            Value::Set(items) => match items.iter().next() {
                Some(Value::Text(_)) => Value::list(
                    (0..rng.below(6))
                        .map(|_| text(rng.pick(&["a", "A", "b", "c"])))
                        .collect(),
                ),
                Some(Value::Quantity(_)) => Value::list(
                    (0..rng.below(6))
                        .map(|_| qty(&(rng.range_i64(0, 3) * 500).to_string(), "m"))
                        .collect(),
                ),
                _ => Value::list(
                    (0..rng.below(6))
                        .map(|_| int(rng.range_i64(-3, 3)))
                        .collect(),
                ),
            },
            _ => return Err("not a set".into()),
        };
        let b = call("set", vec![b_list]).map_err(|e| format!("{e:?}"))?;
        let (Value::Set(sa), Value::Set(sb)) = (&a, &b) else {
            return Err("not sets".into());
        };
        let in_b = |x: &Value| sb.iter().any(|y| eq(x, y));
        let in_a = |x: &Value| sa.iter().any(|y| eq(x, y));
        let mut union: Vec<Value> = sa.iter().cloned().collect();
        union.extend(sb.iter().filter(|x| !in_a(x)).cloned());
        union.sort();
        let inter: Vec<Value> = sa.iter().filter(|x| in_b(x)).cloned().collect();
        let diff: Vec<Value> = sa.iter().filter(|x| !in_b(x)).cloned().collect();
        for (name, expected) in [
            ("union", union),
            ("intersection", inter),
            ("difference", diff),
        ] {
            let got = call(name, vec![a.clone(), b.clone()]).map_err(|e| format!("{e:?}"))?;
            let got = call("list", vec![got]).map_err(|e| format!("{e:?}"))?;
            if show(&got) != show(&Value::list(expected)) {
                return Err(format!("{name} {} {}", show(&a), show(&b)));
            }
        }
        Ok(())
    });
}

/// Every list of positions `0..n` of length `k`, in rising order of
/// position, by counting through all `n^k` tuples.
fn tuples(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let total = n.pow(u32::try_from(k).unwrap());
    for mut code in 0..total {
        let mut digits = vec![0; k];
        for slot in digits.iter_mut().rev() {
            *slot = code % n;
            code /= n;
        }
        out.push(digits);
    }
    if k == 0 {
        out = vec![Vec::new()];
    }
    out
}

fn pick(items: &[Value], positions: &[usize]) -> Value {
    Value::list(positions.iter().map(|&i| items[i].clone()).collect())
}

#[test]
fn enumerations_agree_with_slow_versions() {
    property("enumerations", 0xE1, 120, |rng| {
        let n = usize::try_from(rng.below(7)).unwrap();
        let items: Vec<Value> = (0..n).map(|_| int(rng.range_i64(0, 4))).collect();
        let xs = Value::list(items.clone());
        // Permutations: the tuples of n positions with no repeat, in the
        // order of counting.
        let perms: Vec<Value> = tuples(n, n)
            .into_iter()
            .filter(|t| {
                let mut seen = vec![false; n];
                t.iter().all(|&i| !std::mem::replace(&mut seen[i], true))
            })
            .map(|t| pick(&items, &t))
            .collect();
        let got = call("permutations", vec![xs.clone()]).map_err(|e| format!("{e:?}"))?;
        if show(&got) != show(&Value::list(perms)) {
            return Err(format!("permutations {}", show(&xs)));
        }
        // Combinations: rising tuples, in the order of counting.
        let k = usize::try_from(rng.below(u64::try_from(n).unwrap() + 2)).unwrap();
        let combos: Vec<Value> = if k > n {
            Vec::new()
        } else {
            tuples(n, k)
                .into_iter()
                .filter(|t| t.windows(2).all(|w| w[0] < w[1]))
                .map(|t| pick(&items, &t))
                .collect()
        };
        let got = call(
            "combinations",
            vec![xs.clone(), int(i64::try_from(k).unwrap())],
        )
        .map_err(|e| format!("{e:?}"))?;
        if show(&got) != show(&Value::list(combos)) {
            return Err(format!("combinations {} {k}", show(&xs)));
        }
        // Subsets: the bit masks, by size, then by the positions in order.
        let mut masks: Vec<Vec<usize>> = (0..1usize << n)
            .map(|m| (0..n).filter(|i| m >> i & 1 == 1).collect())
            .collect();
        masks.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
        let subs: Vec<Value> = masks.iter().map(|t| pick(&items, t)).collect();
        let got = call("subsets", vec![xs.clone()]).map_err(|e| format!("{e:?}"))?;
        if show(&got) != show(&Value::list(subs)) {
            return Err(format!("subsets {}", show(&xs)));
        }
        Ok(())
    });
}

#[test]
fn get_agrees_with_a_slow_version() {
    property("get", 0x6E7, 300, |rng| {
        let xs = random_list(rng, 6);
        let items = items_of(&xs);
        let p = rng.range_i64(-2, 8);
        let got = call("get", vec![xs.clone(), int(p)]);
        let expected = usize::try_from(p)
            .ok()
            .and_then(|p| p.checked_sub(1))
            .and_then(|i| items.get(i));
        match (expected, got) {
            (Some(e), Ok(v)) if show(e) == show(&v) => Ok(()),
            (None, Err(LibError::Problem(q)))
                if q.fills == vec![p.to_string(), items.len().to_string()] =>
            {
                Ok(())
            }
            (e, g) => Err(format!("get {} {p}: expected {e:?}, got {g:?}", show(&xs))),
        }
    });
    property("get on a range", 0x6E8, 300, |rng| {
        let lo = rng.range_i64(-5, 5);
        let hi = rng.range_i64(-5, 5);
        let p = rng.range_i64(-2, 12);
        let items: Vec<i64> = (lo..=hi).collect();
        let got = call("get", vec![range(lo, hi), int(p)]);
        let listed = call("get", vec![ints(&items), int(p)]);
        match (got, listed) {
            (Ok(a), Ok(b)) if show(&a) == show(&b) => Ok(()),
            (Err(LibError::Problem(a)), Err(LibError::Problem(b))) if a == b => Ok(()),
            (a, b) => Err(format!("{lo}..{hi} at {p}: {a:?} and {b:?}")),
        }
    });
}

#[test]
fn discrete_probability_counts_positions_and_rejects_empty_spaces() {
    let outcomes = Value::list(vec![
        Value::Bool(true),
        Value::Bool(false),
        Value::Bool(true),
    ]);
    assert_eq!(ok("probability", vec![outcomes]), "2/3");
    assert_eq!(
        problem(call("probability", vec![Value::list(vec![])])).kind,
        ErrorKind::EmptyCollection
    );
}

#[test]
fn dependency_planning_preserves_ties_isolates_and_duplicate_edges() {
    let graph = Value::list(vec![
        ints(&[1, 3]),
        ints(&[2, 3]),
        ints(&[1, 3]),
        ints(&[3, 4]),
        ints(&[2, 5]),
    ]);
    assert_eq!(
        ok("dependency_layers", vec![graph.clone(), ints(&[6])]),
        "[[6, 1, 2], [3, 5], [4]]"
    );
    assert_eq!(ok("dependencies", vec![graph.clone(), int(4)]), "[3, 1, 2]");
    assert_eq!(
        ok("topological_sort", vec![graph.clone()]),
        "[1, 2, 3, 5, 4]"
    );
    assert_eq!(ok("connected", vec![graph.clone()]), "true");
    assert_eq!(ok("connected", vec![graph.clone(), ints(&[7])]), "false");
    assert_eq!(
        ok("shortest_path", vec![graph.clone(), int(4), int(1)]),
        "[]"
    );
    assert_eq!(ok("reachable", vec![graph.clone(), int(1), int(4)]), "true");
    assert_eq!(ok("shortest_path", vec![graph, int(8), int(8)]), "[8]");
    let cycle = Value::list(vec![ints(&[1, 2]), ints(&[2, 1])]);
    assert_eq!(ok("has_cycle", vec![cycle.clone()]), "true");
    assert_eq!(
        problem(call("topological_sort", vec![cycle])).kind,
        ErrorKind::InvalidArgument
    );
    let invalid = Value::list(vec![ints(&[1, 2, 3])]);
    assert_eq!(
        problem(call("has_cycle", vec![invalid])).kind,
        ErrorKind::InvalidArgument
    );
}

#[test]
fn all_three_node_digraphs_match_transitive_closure() {
    // All 512 edge sets, including loops, cycles and disconnected pairs.
    for mask in 0..512 {
        let edge = |i: usize, j: usize| mask & (1 << (3 * i + j)) != 0;
        let mut edges = Vec::new();
        let mut dist = [[10; 3]; 3];
        for (i, row) in dist.iter_mut().enumerate() {
            for (j, d) in row.iter_mut().enumerate() {
                if edge(i, j) {
                    edges.push(ints(&[i as i64, j as i64]));
                    *d = 1;
                }
            }
        }
        let graph = Value::list(edges);
        for k in 0..3 {
            for i in 0..3 {
                for j in 0..3 {
                    dist[i][j] = dist[i][j].min(dist[i][k] + dist[k][j]);
                }
            }
        }
        let cycle = (0..3).any(|i| dist[i][i] < 10);
        assert_eq!(ok("has_cycle", vec![graph.clone()]), cycle.to_string());
        for (i, row) in dist.iter().enumerate() {
            for (j, &d) in row.iter().enumerate() {
                let args = vec![graph.clone(), int(i as i64), int(j as i64)];
                assert_eq!(
                    ok("reachable", args.clone()),
                    (i == j || d < 10).to_string()
                );
                for operation in ["shortest_path", "bidirectional_path"] {
                    let Value::List(path) = call(operation, args.clone()).unwrap() else {
                        panic!("path")
                    };
                    assert_eq!(
                        path.len(),
                        if i == j {
                            1
                        } else if d == 10 {
                            0
                        } else {
                            d + 1
                        }
                    );
                }
            }
        }
    }
}

#[test]
fn weighted_routes_match_independent_min_plus_closure() {
    for mask in 0usize..512 {
        let mut d = [[1000i64; 3]; 3];
        let mut edges = Vec::new();
        let mut costs = Vec::new();
        for (i, row) in d.iter_mut().enumerate() {
            for (j, x) in row.iter_mut().enumerate() {
                if mask & (1 << (i * 3 + j)) != 0 {
                    let w = ((mask + 5 * i + 3 * j) % 9) as i64;
                    edges.push(ints(&[i as i64, j as i64]));
                    costs.push(int(w));
                    *x = w;
                }
            }
            row[i] = 0;
        }
        for k in 0..3 {
            for i in 0..3 {
                for j in 0..3 {
                    d[i][j] = d[i][j].min(d[i][k] + d[k][j]);
                }
            }
        }
        let graph = Value::list(edges);
        let weights = Value::list(costs);
        let heuristics = map((0..3).map(|i| (int(i as i64), int(d[i][2]))).collect());
        let mut args = vec![graph.clone(), weights.clone(), int(0), int(2)];
        for method in ["cheapest_path", "astar_path"] {
            if method == "astar_path" {
                args.push(heuristics.clone());
            }
            let path = call(method, args.clone()).unwrap();
            if d[0][2] == 1000 {
                assert_eq!(show(&path), "[]");
                continue;
            }
            let Value::List(xs) = &path else {
                panic!("expected path")
            };
            assert_eq!(xs.first(), Some(&int(0)));
            assert_eq!(xs.last(), Some(&int(2)));
            assert_eq!(
                ok("path_cost", vec![graph.clone(), weights.clone(), path]),
                d[0][2].to_string()
            );
        }
    }
}

#[test]
fn grouping_and_matrix_boundaries() {
    let a = Value::list(vec![ints(&[1, 2, 3]), ints(&[4, 5, 6])]);
    let b = call("transpose", vec![a.clone()]).unwrap();
    assert_eq!(ok("matmul", vec![a.clone(), b]), "[[14, 32], [32, 77]]");
    assert_eq!(ok("flatten", vec![a.clone()]), "[1, 2, 3, 4, 5, 6]");
    assert_eq!(ok("reshape", vec![range(1, 6), int(3)]), show(&a));
    assert_eq!(
        ok("blocks", vec![a.clone(), int(2), int(1)]),
        "[[1, 4], [2, 5], [3, 6]]"
    );
    let edges = Value::list(vec![ints(&[1, 2])]);
    for (name, args) in [
        ("reshape", vec![range(1, 5), int(2)]),
        ("reshape", vec![range(1, 5), int(0)]),
        (
            "transpose",
            vec![Value::list(vec![ints(&[1]), ints(&[2, 3])])],
        ),
        ("blocks", vec![a.clone(), int(2), int(2)]),
        ("matmul", vec![a.clone(), a]),
        (
            "cheapest_path",
            vec![edges.clone(), ints(&[-1]), int(1), int(2)],
        ),
        (
            "cheapest_path",
            vec![edges.clone(), ints(&[1, 2]), int(1), int(2)],
        ),
        (
            "astar_path",
            vec![
                edges.clone(),
                ints(&[1]),
                int(1),
                int(2),
                map(vec![(int(1), int(2))]),
            ],
        ),
        ("path_cost", vec![edges.clone(), ints(&[1]), ints(&[2, 1])]),
        ("path_cost", vec![edges.clone(), ints(&[1]), ints(&[])]),
        ("assignments", vec![edges.clone(), edges.clone(), int(2)]),
        ("assignments", vec![edges.clone(), edges.clone(), int(0)]),
        (
            "assignments",
            vec![Value::list(vec![range(1, 65)]), edges.clone(), int(1)],
        ),
    ] {
        assert_eq!(
            problem(call(name, args)).kind,
            ErrorKind::InvalidArgument,
            "{name}"
        );
    }
    let parallel = Value::list(vec![ints(&[1, 2]), ints(&[1, 2])]);
    assert_eq!(
        ok("path_cost", vec![parallel, ints(&[9, 2]), ints(&[1, 2])]),
        "2"
    );
    assert!(matches!(
        call_with(
            Limits {
                steps: 1,
                ..Limits::DEFAULT
            },
            "assignments",
            vec![edges.clone(), edges, int(1)]
        ),
        Err(LibError::Budget(_))
    ));
}

#[test]
fn overlapping_groups_match_exhaustive_reference() {
    property("all different groups", 0xB07D, 400, |rng| {
        let masks: Vec<_> = (0..4).map(|_| rng.below(16)).collect();
        let domains = Value::list(
            masks
                .iter()
                .map(|&m| ints(&(0..4).filter(|i| m & (1 << i) != 0).collect::<Vec<_>>()))
                .collect(),
        );
        let groups = Value::list(vec![ints(&[1, 2, 3]), ints(&[2, 3, 4])]);
        let mut expected = BTreeSet::new();
        for k in 0..256 {
            let xs: Vec<i64> = (0..4).map(|i| (k >> (i * 2)) & 3).collect();
            let [a, b, c, d] = xs[..] else { unreachable!() };
            if a != b
                && a != c
                && b != c
                && b != d
                && c != d
                && xs.iter().zip(&masks).all(|(v, m)| *m & (1 << v) != 0)
            {
                expected.insert(ints(&xs));
            }
        }
        for limit in [1, 2, 256] {
            let Value::List(found) = call(
                "assignments",
                vec![domains.clone(), groups.clone(), int(limit)],
            )
            .unwrap() else {
                panic!("expected list")
            };
            let actual: BTreeSet<_> = found.iter().cloned().collect();
            assert_eq!(actual.len(), found.len());
            assert_eq!(actual.len(), expected.len().min(limit as usize));
            assert!(actual.is_subset(&expected));
        }
        Ok(())
    });
}

// ---------------------------------------------------------------------------
// position

#[test]
fn position_finds_the_first_item_or_piece() {
    assert_eq!(ok("position", vec![ints(&[10, 20, 30, 20]), int(20)]), "2");
    assert_eq!(ok("position", vec![texts(&["a", "b"]), text("a")]), "1");
    assert_eq!(
        ok(
            "position",
            vec![text("abcdefghijklmnopqrstuvwxyz"), text("e")]
        ),
        "5"
    );
    assert_eq!(ok("position", vec![text("banana"), text("an")]), "2");
    assert_eq!(ok("position", vec![text("abc"), text("")]), "1");
    // Quantities are equal whatever their units.
    let ls = Value::list(vec![qty("5", "m"), qty("1", "km")]);
    assert_eq!(ok("position", vec![ls, qty("1000", "m")]), "2");
    // A range is read without building it.
    assert_eq!(ok("position", vec![range(10, 20), int(12)]), "3");
    let huge = big_range("1", "1000000000000000000000000");
    assert_eq!(ok("position", vec![huge, int(999)]), "999");
    // Characters are what a reader sees: an accent is part of its letter.
    let t = text("e\u{301}xe");
    assert_eq!(ok("position", vec![t.clone(), text("e")]), "3");
    assert_eq!(ok("position", vec![t, text("x")]), "2");
}

#[test]
fn position_of_what_is_not_there_is_missing_key() {
    assert_eq!(
        rendered(
            call("position", vec![ints(&[3, 5]), int(9)]),
            "answer position(xs, 9)"
        ),
        "error at line 1, column 8\n  key not found: 9\n  test with: … contains …"
    );
    let p = problem(call("position", vec![text("abc"), text("z")]));
    assert_eq!(p.kind, ErrorKind::MissingKey);
    assert_eq!(p.fills, vec!["\"z\"".to_string()]);
    assert_eq!(p.hint, Some((0, vec![])));
    // Part of a character is not a match.
    let p = problem(call("position", vec![text("e\u{301}"), text("e")]));
    assert_eq!(p.kind, ErrorKind::MissingKey);
    for (lo, hi, x) in [(1, 5, 0), (1, 5, 6), (5, 1, 3)] {
        let p = problem(call("position", vec![range(lo, hi), int(x)]));
        assert_eq!(p.kind, ErrorKind::MissingKey);
    }
    let p = problem(call(
        "position",
        vec![
            range(1, 5),
            Value::Number(Rat::from_i64(1).checked_div(&Rat::from_i64(2)).unwrap()),
        ],
    ));
    assert_eq!(p.kind, ErrorKind::MissingKey);
}

#[test]
fn position_agrees_with_a_slow_search() {
    property("position", 0x905, 300, |rng| {
        let len = rng.index(8);
        let items: Vec<i64> = (0..len).map(|_| rng.range_i64(0, 5)).collect();
        let x = rng.range_i64(0, 5);
        let want = items
            .iter()
            .position(|&i| i == x)
            .map(|i| (i + 1).to_string());
        let got = call("position", vec![ints(&items), int(x)])
            .ok()
            .map(|v| show(&v));
        let (lo, hi) = (rng.range_i64(-5, 5), rng.range_i64(-5, 5));
        let listed: Vec<i64> = (lo..=hi).collect();
        let r = call("position", vec![range(lo, hi), int(x)])
            .ok()
            .map(|v| show(&v));
        let l = call("position", vec![ints(&listed), int(x)])
            .ok()
            .map(|v| show(&v));
        if got == want && r == l {
            Ok(())
        } else {
            Err(format!(
                "{items:?} {x}: {got:?} {want:?}; {lo}..{hi}: {r:?} {l:?}"
            ))
        }
    });
}

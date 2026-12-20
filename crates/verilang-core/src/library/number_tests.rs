//! Tests of the numbers section of the library, called the way the
//! interpreter calls it: the form is found with `resolve_call` from the
//! argument types, then `library::call` runs it.

use std::rc::Rc;

use crate::budget::{Budget, BudgetError, Limits};
use crate::library::{
    CompoundUnit, LibCx, LibError, LiteralProblem, Quantity, UnitRegistry, call, check_literals,
    resolve_call,
};
use crate::num::{Int, Rat};
use crate::syntax::{ErrorKind, Span};
use crate::testkit::{Rng, property};
use crate::types::{Type, Types};
use crate::value::Value;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// A number from its literal text, with an optional leading minus.
fn n(text: &str) -> Value {
    Value::Number(rat(text))
}

fn rat(text: &str) -> Rat {
    match text.strip_prefix('-') {
        Some(rest) => Rat::parse_literal(rest, 100_000).expect("a number").neg(),
        None => Rat::parse_literal(text, 100_000).expect("a number"),
    }
}

fn frac(a: i64, b: i64) -> Value {
    Value::Number(Rat::new(Int::from_i64(a), Int::from_i64(b)).expect("a fraction"))
}

fn int(v: i64) -> Value {
    Value::int(v)
}

fn ints(vs: &[i64]) -> Value {
    Value::list(vs.iter().map(|&v| int(v)).collect())
}

fn range(lo: i64, hi: i64) -> Value {
    Value::Range(Int::from_i64(lo), Int::from_i64(hi))
}

fn qty(text: &str, unit: &str) -> Value {
    let u = CompoundUnit::builtin(unit).expect("a unit");
    Value::Quantity(Rc::new(Quantity::of(rat(text), u).expect("a quantity")))
}

/// The type the checker would give a value.
fn type_of(v: &Value) -> Type {
    match v {
        Value::Number(r) if r.is_whole() => Type::Int,
        Value::Number(_) => Type::Number,
        Value::Text(_) => Type::Text,
        Value::Bool(_) => Type::Bool,
        Value::Quantity(q) => Type::Quantity(q.dimension().clone()),
        Value::Date(..) => Type::Date,
        Value::Time(_) => Type::Time,
        Value::Range(..) => Type::Range,
        Value::List(items) => {
            let mut t = Type::Any;
            for item in items.iter() {
                let it = type_of(item);
                t = match (&t, &it) {
                    (Type::Any, _) => it,
                    (Type::Int, Type::Number) | (Type::Number, Type::Int) => Type::Number,
                    _ => t,
                };
            }
            Type::list(t)
        }
        _ => Type::Any,
    }
}

struct Run {
    result: Result<Value, LibError>,
    steps: u64,
    row: usize,
}

fn run_with(name: &str, args: &[Value], limits: Limits) -> Run {
    let types = Types::new();
    let arg_types: Vec<Type> = args.iter().map(type_of).collect();
    let chosen = resolve_call(name, &arg_types, &types, false)
        .expect("a library function")
        .expect("the call checks");
    let units = UnitRegistry::new();
    let mut budget = Budget::new(limits);
    let mut cx = LibCx {
        budget: &mut budget,
        limits,
        types: &types,
        units: &units,
    };
    let result = call(chosen.row, chosen.overload, args, &mut cx);
    Run {
        result,
        steps: budget.steps_used(),
        row: chosen.row,
    }
}

/// Runs the call and, when every argument is a literal number or text,
/// asserts that the literal check agrees with it.
fn run(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let r = run_with(name, args, Limits::DEFAULT);
    let all_literal = args
        .iter()
        .all(|a| matches!(a, Value::Number(_) | Value::Text(_)));
    if all_literal {
        let literals: Vec<Option<Value>> = args.iter().cloned().map(Some).collect();
        let pre = check_literals(r.row, &literals, &Types::new());
        match (&pre, &r.result) {
            (None, Ok(_)) => {}
            (Some(p), Err(LibError::Problem(q))) => assert_eq!(p, q, "{name}: precheck and call"),
            (None, Err(LibError::Budget(_))) => {}
            _ => panic!("{name}: precheck {pre:?} but call {:?}", r.result),
        }
    }
    r.result
}

fn ok(name: &str, args: &[Value]) -> Value {
    match run(name, args) {
        Ok(v) => v,
        Err(e) => panic!("{name}({args:?}) failed: {e:?}"),
    }
}

fn shown(v: &Value) -> String {
    v.full_text(&Types::new())
}

fn says(name: &str, args: &[Value]) -> String {
    shown(&ok(name, args))
}

fn problem(name: &str, args: &[Value]) -> LiteralProblem {
    match run(name, args) {
        Err(LibError::Problem(p)) => p,
        other => panic!("{name}: expected an error, got {other:?}"),
    }
}

/// The error as `veri run` prints it, for `answer <call>` on one line.
fn rendered(name: &str, call_text: &str, args: &[Value]) -> String {
    let p = problem(name, args);
    let source = format!("answer {call_text}");
    let start = 7u32; // after `answer `
    let len = u32::try_from(name.len()).expect("a short name");
    let span = Span::new(start, start + len);
    p.diagnostic(span, &[]).render(&source)
}

// ---------------------------------------------------------------------------
// Examples from the documents
// ---------------------------------------------------------------------------

#[test]
fn examples_of_library_md() {
    assert_eq!(says("sum", &[range(1, 100)]), "5050");
    assert_eq!(says("factors", &[int(12)]), "[1, 2, 3, 4, 6, 12]");
    assert_eq!(says("prime_factors", &[int(12)]), "[2, 2, 3]");
    assert_eq!(says("digits", &[int(305)]), "[3, 0, 5]");
    assert_eq!(says("sqrt", &[frac(9, 4)]), "1.5");
    assert_eq!(says("round", &[n("2.5")]), "3");
    assert_eq!(says("round", &[n("-2.5")]), "-3");
    assert_eq!(says("round", &[n("3.14159"), int(2)]), "3.14");
    assert_eq!(says("gcd", &[int(0), int(0)]), "0");
    assert_eq!(says("lcm", &[int(0), int(7)]), "0");
    assert_eq!(says("sum", &[Value::list(vec![])]), "0");
    assert_eq!(says("product", &[Value::list(vec![])]), "1");
    assert_eq!(says("is_prime", &[int(1)]), "false");
    assert_eq!(says("is_prime", &[int(0)]), "false");
    assert_eq!(says("is_prime", &[int(-7)]), "false");
}

#[test]
fn corpus_cases() {
    // corpus/core/lib-*.veri and corpus/quantities/lib-*.veri.
    assert_eq!(says("abs", &[n("-2.5")]), "2.5");
    assert_eq!(says("abs", &[int(-5)]), "5");
    assert_eq!(says("floor", &[n("-2.5")]), "-3");
    assert_eq!(says("ceiling", &[n("-2.5")]), "-2");
    assert_eq!(says("floor", &[frac(7, 2)]), "3");
    assert_eq!(says("ceiling", &[n("2.1")]), "3");
    assert_eq!(says("gcd", &[int(12), int(18)]), "6");
    assert_eq!(says("gcd", &[int(-4), int(6)]), "2");
    assert_eq!(says("lcm", &[int(4), int(6)]), "12");
    assert_eq!(says("lcm", &[int(0), int(5)]), "0");
    assert_eq!(says("is_prime", &[int(97)]), "true");
    assert_eq!(says("is_prime", &[int(7)]), "true");
    let m61 = Value::Number(Rat::from_int(Int::from_i128((1i128 << 61) - 1)));
    assert_eq!(says("is_prime", &[m61]), "true");
    assert_eq!(
        says(
            "max",
            &[Value::list(vec![Value::text("b"), Value::text("B")])]
        ),
        "\"b\""
    );
    assert_eq!(says("min", &[int(3), int(1), int(2)]), "1");
    assert_eq!(says("max", &[ints(&[4, 9, 2])]), "9");
    assert_eq!(says("min", &[Value::list(vec![frac(7, 2), int(3)])]), "3");
    assert_eq!(
        says("min", &[Value::text("banana"), Value::text("Apple")]),
        "\"Apple\""
    );
    let a = ok("number", &[Value::text("-3.5")]);
    let b = ok("number", &[Value::text("12")]);
    let (Value::Number(a), Value::Number(b)) = (a, b) else {
        panic!("numbers")
    };
    assert_eq!((&a + &b).to_text(), "8.5");
    assert_eq!(says("product", &[range(1, 0)]), "1");
    assert_eq!(says("product", &[ints(&[2, 3, 4])]), "24");
    assert_eq!(says("round", &[n("2.675"), int(2)]), "2.68");
    assert_eq!(says("sqrt", &[int(16)]), "4");
    assert_eq!(
        says("sum", &[Value::list(vec![int(1), int(2), n("3.5")])]),
        "6.5"
    );
    assert_eq!(says("min", &[int(2), int(3)]), "2");
    // Quantities.
    assert_eq!(says("abs", &[qty("-3", "km")]), "3 km");
    assert_eq!(says("max", &[qty("1", "km"), qty("900", "m")]), "1 km");
    let times = Value::list(vec![qty("2", "h"), qty("90", "min")]);
    assert_eq!(says("min", &[times]), "90 min");
    let lengths = Value::list(vec![qty("1", "km"), qty("500", "m")]);
    assert_eq!(says("sum", &[lengths]), "1.5 km");
    // Rounding keeps the unit and rounds the number shown.
    assert_eq!(says("round", &[qty("3.17514", "kg"), int(2)]), "3.18 kg");
    assert_eq!(says("round", &[qty("-2.5", "m")]), "-3 m");
    assert_eq!(says("floor", &[qty("7.9", "m")]), "7 m");
    assert_eq!(says("ceiling", &[qty("-7.9", "m")]), "-7 m");
    assert_eq!(says("round", &[qty("12", "km"), int(3)]), "12 km");
}

#[test]
fn errors_as_printed() {
    assert_eq!(
        rendered("factors", "factors(0)", &[int(0)]),
        "error at line 1, column 8\n  factors needs a whole number of at least 1, found 0"
    );
    assert_eq!(
        rendered("sqrt", "sqrt(-4)", &[int(-4)]),
        "error at line 1, column 8\n  sqrt(-4) has no exact value\n  a negative number has no real square root"
    );
    // The root of a non-square is exact.
    assert_eq!(says("sqrt", &[int(2)]), "sqrt(2)");
    assert_eq!(says("sqrt", &[int(8)]), "2 * sqrt(2)");
    assert_eq!(
        rendered("gcd", "gcd(2.5, 5)", &[n("2.5"), int(5)]),
        "error at line 1, column 8\n  gcd needs a whole number, found 2.5"
    );
    assert_eq!(
        rendered("number", "number(\"abc\")", &[Value::text("abc")]),
        "error at line 1, column 8\n  number needs text written as a number, found \"abc\""
    );
    assert_eq!(
        rendered("prime_factors", "prime_factors(1)", &[int(1)]),
        "error at line 1, column 8\n  prime_factors needs a whole number of at least 2, found 1"
    );
    assert_eq!(
        rendered("digits", "digits(-5)", &[int(-5)]),
        "error at line 1, column 8\n  digits needs a whole number of at least 0, found -5"
    );
    assert_eq!(
        rendered("round", "round(1.25, -1)", &[n("1.25"), int(-1)]),
        "error at line 1, column 8\n  round needs a whole number of at least 0, found -1"
    );
    let empty = Value::list(vec![]);
    assert_eq!(
        rendered("max", "max([])", std::slice::from_ref(&empty)),
        "error at line 1, column 8\n  max of an empty list"
    );
    assert_eq!(
        rendered("min", "min(1..0)", &[range(1, 0)]),
        "error at line 1, column 8\n  min of an empty list"
    );
    // The literal check says the same before the program runs, at the name.
    let row = run_with("factors", &[int(0)], Limits::DEFAULT).row;
    let p = check_literals(row, &[Some(int(0))], &Types::new()).expect("a problem");
    assert_eq!(p.arg, None);
    assert_eq!(p.kind, ErrorKind::InvalidArgument);
}

#[test]
fn edges_of_each_range() {
    assert_eq!(says("factors", &[int(1)]), "[1]");
    assert!(matches!(
        problem("factors", &[int(-3)]).kind,
        ErrorKind::InvalidArgument
    ));
    assert_eq!(says("prime_factors", &[int(2)]), "[2]");
    assert!(matches!(
        problem("prime_factors", &[int(0)]).kind,
        ErrorKind::InvalidArgument
    ));
    assert_eq!(says("digits", &[int(0)]), "[0]");
    assert_eq!(says("sqrt", &[int(0)]), "0");
    assert_eq!(says("sqrt", &[int(1)]), "1");
    assert_eq!(says("sqrt", &[frac(1, 4)]), "0.5");
    assert_eq!(says("sqrt", &[frac(2, 3)]), "sqrt(6) / 3");
    assert_eq!(problem("sqrt", &[frac(-1, 4)]).hint, Some((1, vec![])));
    assert_eq!(says("round", &[n("0.5"), int(0)]), "1");
    assert_eq!(says("round", &[n("-0.5")]), "-1");
    assert_eq!(says("round", &[n("0.4999")]), "0");
    assert_eq!(says("round", &[n("12.5"), int(5)]), "12.5");
    assert_eq!(says("round", &[int(7), int(3)]), "7");
    assert_eq!(says("round", &[frac(1, 3), int(3)]), "0.333");
    assert_eq!(says("round", &[frac(-2, 3), int(1)]), "-0.7");
    assert_eq!(says("floor", &[int(-4)]), "-4");
    assert_eq!(says("ceiling", &[frac(-1, 3)]), "0");
    assert_eq!(says("abs", &[int(0)]), "0");
    assert_eq!(says("min", &[range(-3, 5)]), "-3");
    assert_eq!(says("max", &[range(-3, 5)]), "5");
    assert_eq!(says("sum", &[range(10, 1)]), "0");
    assert_eq!(says("sum", &[range(-5, 5)]), "0");
    assert_eq!(says("product", &[range(1, 10)]), "3628800");
    assert_eq!(says("product", &[ints(&[3, 0, 5])]), "0");
    assert_eq!(
        says("sum", &[Value::list(vec![frac(1, 3), frac(2, 3)])]),
        "1"
    );
    assert_eq!(says("gcd", &[int(-6), int(-4)]), "2");
    assert_eq!(says("lcm", &[int(-6), int(4)]), "12");
    assert_eq!(says("gcd", &[int(0), int(-9)]), "9");
}

#[test]
fn round_to_many_places_is_refused_or_exact() {
    // A value that terminates is itself, however many places.
    let huge = Value::Number(Rat::from_int(Int::from_i128(i128::MAX)));
    assert_eq!(says("round", &[n("0.5"), huge.clone()]), "0.5");
    // One that does not terminate would be too long.
    let r = run("round", &[frac(1, 3), huge]);
    assert!(
        matches!(r, Err(LibError::Budget(BudgetError::Digits))),
        "{r:?}"
    );
    let r = run("round", &[frac(1, 3), int(200_000)]);
    assert!(
        matches!(r, Err(LibError::Budget(BudgetError::Digits))),
        "{r:?}"
    );
}

#[test]
fn equal_items_keep_the_first() {
    assert_eq!(says("max", &[qty("1", "km"), qty("1000", "m")]), "1 km");
    assert_eq!(says("min", &[qty("1000", "m"), qty("1", "km")]), "1000 m");
}

#[test]
fn quantities_of_other_kinds_and_temperatures() {
    let temps = Value::list(vec![qty("20", "degC"), qty("30", "degC")]);
    let p = problem("sum", &[temps]);
    assert_eq!(p.kind, ErrorKind::KindMismatch);
    assert_eq!(p.hint, Some((0, vec![])));
    let one = Value::list(vec![qty("20", "degC")]);
    assert_eq!(says("sum", &[one]), "20 degC");
    // A reading in degC reflected around the scale's zero means nothing.
    let p = problem("abs", &[qty("-5", "degC")]);
    assert_eq!(p.kind, ErrorKind::KindMismatch);
    assert_eq!(p.fills, vec!["Temperature", "Number"]);
    assert_eq!(p.hint, Some((0, vec![])));
    assert_eq!(says("abs", &[qty("-5", "K")]), "5 K");
    assert_eq!(says("abs", &[qty("-5", "delta_degF")]), "5 delta_degF");
}

/// `text unit^n`, built as `text unit` times `1 unit`, `n - 1` times.
fn qty_pow(text: &str, unit: &str, n: u32) -> Value {
    let one = CompoundUnit::builtin(unit).expect("a unit");
    let mut q = Quantity::of(rat(text), one.clone()).expect("a quantity");
    for _ in 1..n {
        match q.mul(&Quantity::of(rat("1"), one.clone()).expect("a quantity")) {
            Ok(crate::library::Measure::Quantity(p)) => q = p,
            other => panic!("{other:?}"),
        }
    }
    Value::Quantity(Rc::new(q))
}

#[test]
fn sqrt_of_quantities() {
    assert_eq!(says("sqrt", &[qty_pow("9", "m", 2)]), "3 m");
    assert_eq!(says("sqrt", &[qty_pow("6.25", "km", 2)]), "2.5 km");
    assert_eq!(says("sqrt", &[qty_pow("0", "m", 2)]), "0 m");
    // No rational root: a quantity with a constant.
    assert_eq!(says("sqrt", &[qty_pow("2", "m", 2)]), "sqrt(2) * 1 m");
    assert_eq!(says("sqrt", &[qty_pow("8", "m", 2)]), "sqrt(2) * 2 m");
    let p = problem("sqrt", &[qty_pow("-4", "m", 2)]);
    assert_eq!(p.hint, Some((super::HINT_NEGATIVE_ROOT, vec![])));
}

#[test]
fn an_empty_list_of_quantities_needs_its_kind() {
    // The value `[]` carries no kind; the evaluator must supply it.
    let lengths = Type::list(Type::Quantity(match &qty("1", "m") {
        Value::Quantity(q) => q.dimension().clone(),
        _ => unreachable!(),
    }));
    let types = Types::new();
    let chosen = resolve_call("sum", &[lengths], &types, false)
        .expect("sum")
        .expect("checks");
    assert_eq!(chosen.overload, 1);
    let units = UnitRegistry::new();
    let mut budget = Budget::new(Limits::DEFAULT);
    let mut cx = LibCx {
        budget: &mut budget,
        limits: Limits::DEFAULT,
        types: &types,
        units: &units,
    };
    let r = call(chosen.row, chosen.overload, &[Value::list(vec![])], &mut cx);
    assert!(matches!(r, Err(LibError::Problem(ref p)) if p.kind == ErrorKind::Internal));
    let dim = match &qty("1", "km") {
        Value::Quantity(q) => q.dimension().clone(),
        _ => unreachable!(),
    };
    let zero = super::empty_quantity_sum(&dim).expect("a zero");
    assert_eq!(shown(&zero), "0 m");
}

#[test]
fn number_reads_literals_only() {
    for (text, value) in [
        ("0", "0"),
        ("-0", "0"),
        ("12", "12"),
        ("-3.5", "-3.5"),
        ("1_000", "1000"),
        ("1.5e-3", "0.0015"),
        ("2e3", "2000"),
        ("15%", "0.15"),
        ("-15%", "-0.15"),
        ("007", "7"),
    ] {
        assert_eq!(says("number", &[Value::text(text)]), value, "{text}");
    }
    for text in [
        "", "-", "--1", "+1", " 1", "1 ", "1/2", "7/3", "abc", "1e", "1.", ".5", "1__0", "_1",
        "1_", "\u{663}", "1E3", "1e+3", "%", "1..2", "-1-",
    ] {
        let p = problem("number", &[Value::text(text)]);
        assert_eq!(p.kind, ErrorKind::InvalidArgument, "{text:?}");
    }
    // Too many digits is number_too_large, never invalid_argument.
    let r = run("number", &[Value::text("1e200000")]);
    assert!(
        matches!(r, Err(LibError::Budget(BudgetError::Digits))),
        "{r:?}"
    );
    let r = run("number", &[Value::text("1e99999999999999999999999999999")]);
    assert!(
        matches!(r, Err(LibError::Budget(BudgetError::Digits))),
        "{r:?}"
    );
}

#[test]
fn factors_beyond_the_cost_class_are_refused() {
    let big = Value::Number(Rat::from_int(&Int::from_u128(u128::MAX) + &Int::one()));
    let r = run("factors", std::slice::from_ref(&big));
    assert!(
        matches!(r, Err(LibError::Budget(BudgetError::Steps))),
        "{r:?}"
    );
    let r = run("prime_factors", &[big]);
    assert!(
        matches!(r, Err(LibError::Budget(BudgetError::Steps))),
        "{r:?}"
    );
}

#[test]
fn number_costs_are_charged() {
    // One-limb operations cost nothing beyond the node.
    assert_eq!(
        run_with("sum", &[ints(&[1, 2, 3])], Limits::DEFAULT).steps,
        0
    );
    // Two-limb additions cost 2 steps each.
    let big = Value::Number(Rat::from_int(Int::from_i128(1i128 << 70)));
    let r = run_with(
        "sum",
        &[Value::list(vec![big.clone(), big.clone(), big])],
        Limits::DEFAULT,
    );
    assert_eq!(r.steps, 4);
    // A step budget that runs out inside sum.
    let tight = Limits {
        steps: 3,
        ..Limits::DEFAULT
    };
    let big = Value::Number(Rat::from_int(Int::from_i128(1i128 << 70)));
    let r = run_with(
        "sum",
        &[Value::list(vec![big.clone(), big.clone(), big])],
        tight,
    );
    assert!(matches!(
        r.result,
        Err(LibError::Budget(BudgetError::Steps))
    ));
    // The digits of a product built on the way are checked.
    let small = Limits {
        number_digits: 5,
        ..Limits::DEFAULT
    };
    let r = run_with("product", &[ints(&[100, 100, 100, 1])], small);
    assert!(matches!(
        r.result,
        Err(LibError::Budget(BudgetError::Digits))
    ));
    // The factor functions charge their trial divisions as they make them,
    // and `factors` each divisor: 10^6 = 2^6 · 5^6 takes 7 trials by 2, 1 by
    // 3 and 7 by 5, and has 49 divisors.
    assert_eq!(
        run_with("factors", &[int(1_000_000)], Limits::DEFAULT).steps,
        15 + 49
    );
    assert_eq!(
        run_with("prime_factors", &[int(1_000_000)], Limits::DEFAULT).steps,
        15
    );
}

#[test]
fn factoring_is_charged_per_trial_division() {
    // 2^40: 41 trials by 2, then nothing is left to try.
    let r = run_with("prime_factors", &[int(1 << 40)], Limits::DEFAULT);
    assert_eq!(r.steps, 41);
    assert_eq!(shown(&r.result.expect("factors")), format!("{:?}", [2; 40]));
    // 10^12 + 1 = 73 · 137 · 99990001: trials by 2 and the odd numbers up
    // to 137, then to the root of 99990001.
    let r = run_with("prime_factors", &[int(1_000_000_000_001)], Limits::DEFAULT);
    assert!(r.steps < 6000, "{}", r.steps);
    assert_eq!(shown(&r.result.expect("factors")), "[73, 137, 99990001]");
    let r = run_with("factors", &[int(1_000_000_000_000)], Limits::DEFAULT);
    assert_eq!(as_ints(&r.result.expect("factors")).len(), 169);
    // A prime near 10^18 needs 5 · 10^8 trials: it stops on the budget.
    let r = run_with(
        "prime_factors",
        &[int(1_000_000_000_000_000_003)],
        Limits::DEFAULT,
    );
    assert!(matches!(
        r.result,
        Err(LibError::Budget(BudgetError::Steps))
    ));
    assert!(r.steps > Limits::DEFAULT.steps);
    let r = run_with(
        "factors",
        &[int(1_000_000_000_000_000_003)],
        Limits::DEFAULT,
    );
    assert!(matches!(
        r.result,
        Err(LibError::Budget(BudgetError::Steps))
    ));
    // Exactly enough steps for the trials passes; one fewer does not.
    let exact = |steps| Limits {
        steps,
        ..Limits::DEFAULT
    };
    assert!(
        run_with("prime_factors", &[int(1 << 40)], exact(41))
            .result
            .is_ok()
    );
    assert!(
        run_with("prime_factors", &[int(1 << 40)], exact(40))
            .result
            .is_err()
    );
}

#[test]
fn is_prime_never_guesses_above_the_proven_bound() {
    // Proven: below the bound, and composite above it.
    assert_eq!(says("is_prime", &[n("1000000000000000000000007")]), "true");
    assert_eq!(
        says("is_prime", &[n("1000000000000000000000000000001")]),
        "false"
    );
    // 10^30 + 57 is prime, but above the bound that is not proven.
    match run("is_prime", &[n("1000000000000000000000000000057")]) {
        Err(LibError::Problem(p)) => {
            assert_eq!(p.kind, ErrorKind::InvalidArgument);
            assert_eq!(
                p.fills,
                [
                    "is_prime",
                    "a whole number below 3317044064679887385961981 to prove it prime",
                    "1000000000000000000000000000057"
                ]
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn ranges_in_closed_form() {
    for (lo, hi) in [(1, 10), (-5, 5), (3, 3), (5, 4), (-10, -3), (0, 1000)] {
        let slow: i64 = (lo..=hi).sum();
        assert_eq!(
            says("sum", &[range(lo, hi)]),
            slow.to_string(),
            "{lo}..{hi}"
        );
        if lo <= hi {
            assert_eq!(says("min", &[range(lo, hi)]), lo.to_string());
            assert_eq!(says("max", &[range(lo, hi)]), hi.to_string());
        } else {
            assert_eq!(
                problem("min", &[range(lo, hi)]).kind,
                ErrorKind::EmptyCollection
            );
        }
    }
    // 1..10^15 at once: a few number operations, not 10^15 additions.
    let huge = Value::Range(Int::one(), Int::from_i64(1_000_000_000_000_000));
    let r = run_with("sum", std::slice::from_ref(&huge), Limits::DEFAULT);
    assert_eq!(
        shown(&r.result.expect("sum")),
        "500000000000000500000000000000"
    );
    assert!(r.steps < 10, "{}", r.steps);
    assert_eq!(says("max", &[huge]), "1000000000000000");
}

// ---------------------------------------------------------------------------
// Against slow, obviously correct versions
// ---------------------------------------------------------------------------

fn slow_is_prime(n: i64) -> bool {
    n >= 2 && (2..n).take_while(|d| d * d <= n).all(|d| n % d != 0)
}

fn as_ints(v: &Value) -> Vec<i64> {
    let Value::List(items) = v else {
        panic!("a list")
    };
    items
        .iter()
        .map(|i| match i {
            Value::Number(r) => r.to_i64().expect("small"),
            _ => panic!("a number"),
        })
        .collect()
}

#[test]
fn is_prime_matches_trial_division() {
    for k in -50..5000 {
        assert_eq!(
            says("is_prime", &[int(k)]),
            slow_is_prime(k).to_string(),
            "is_prime({k})"
        );
    }
    // Carmichael numbers and strong pseudoprimes to small bases.
    for k in [561, 1105, 1729, 2047, 3_215_031_751, 341_550_071_728_321] {
        assert_eq!(says("is_prime", &[int(k)]), "false", "{k}");
    }
    property("is_prime of products", 0x1501, 200, |rng: &mut Rng| {
        let a = rng.range_i64(2, 100_000);
        let b = rng.range_i64(2, 100_000);
        match run("is_prime", &[int(a * b)]) {
            Ok(Value::Bool(false)) => Ok(()),
            other => Err(format!("{a} * {b}: {other:?}")),
        }
    });
}

#[test]
fn factors_match_every_divisor() {
    for k in 1..=3000i64 {
        let slow: Vec<i64> = (1..=k).filter(|d| k % d == 0).collect();
        assert_eq!(as_ints(&ok("factors", &[int(k)])), slow, "factors({k})");
    }
    property("factors of larger numbers", 0xFAC7, 40, |rng: &mut Rng| {
        let k = rng.range_i64(1, 10_000_000_000);
        let fs = as_ints(&ok("factors", &[int(k)]));
        // Rising, each divides k, and closed under d -> k / d.
        if fs.windows(2).any(|w| w[0] >= w[1]) {
            return Err(format!("{k}: not rising"));
        }
        for d in &fs {
            if k % d != 0 || !fs.contains(&(k / d)) {
                return Err(format!("{k}: {d}"));
            }
        }
        // No divisor up to the root is missing.
        let mut d = 1;
        while d * d <= k {
            if k % d == 0 && !fs.contains(&d) {
                return Err(format!("{k}: missing {d}"));
            }
            d += 1;
        }
        Ok(())
    });
}

#[test]
fn prime_factors_multiply_back() {
    for k in 2..=3000i64 {
        let mut slow = Vec::new();
        let mut m = k;
        for d in 2..=k {
            while m % d == 0 {
                slow.push(d);
                m /= d;
            }
        }
        assert_eq!(as_ints(&ok("prime_factors", &[int(k)])), slow, "{k}");
    }
    property(
        "prime factors of larger numbers",
        0xF00D,
        40,
        |rng: &mut Rng| {
            let k = rng.range_i64(2, 10_000_000_000);
            let fs = as_ints(&ok("prime_factors", &[int(k)]));
            let product: i64 = fs.iter().product();
            let sorted = fs.windows(2).all(|w| w[0] <= w[1]);
            let primes = fs.iter().all(|&p| slow_is_prime(p));
            if product == k && sorted && primes {
                Ok(())
            } else {
                Err(format!("{k}: {fs:?}"))
            }
        },
    );
}

fn slow_gcd(a: i64, b: i64) -> i64 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

#[test]
fn gcd_and_lcm_match_euclid() {
    property("gcd and lcm", 0x6CD, 500, |rng: &mut Rng| {
        let pick = |rng: &mut Rng| {
            if rng.chance(1, 8) {
                0
            } else {
                rng.range_i64(-1_000_000, 1_000_000)
            }
        };
        let (a, b) = (pick(rng), pick(rng));
        let g = slow_gcd(a, b);
        let l = if a == 0 || b == 0 {
            0
        } else {
            (a / g * b).abs()
        };
        let got_g = says("gcd", &[int(a), int(b)]);
        let got_l = says("lcm", &[int(a), int(b)]);
        if got_g == g.to_string() && got_l == l.to_string() {
            Ok(())
        } else {
            Err(format!("{a}, {b}: {got_g} {got_l}"))
        }
    });
}

#[test]
fn sum_product_min_max_match_folds() {
    property("folds", 0x5A11, 300, |rng: &mut Rng| {
        let len = rng.index(8);
        let xs: Vec<i64> = (0..len).map(|_| rng.range_i64(-1000, 1000)).collect();
        let list = ints(&xs);
        let sum: i64 = xs.iter().sum();
        let product: i128 = xs.iter().map(|&x| i128::from(x)).product();
        if says("sum", std::slice::from_ref(&list)) != sum.to_string() {
            return Err(format!("sum {xs:?}"));
        }
        if says("product", std::slice::from_ref(&list)) != product.to_string() {
            return Err(format!("product {xs:?}"));
        }
        match (xs.iter().min(), run("min", std::slice::from_ref(&list))) {
            (Some(m), Ok(v)) if shown(&v) == m.to_string() => {}
            (None, Err(LibError::Problem(p))) if p.kind == ErrorKind::EmptyCollection => {}
            (m, got) => return Err(format!("min {xs:?}: {m:?} {got:?}")),
        }
        match (xs.iter().max(), run("max", std::slice::from_ref(&list))) {
            (Some(m), Ok(v)) if shown(&v) == m.to_string() => {}
            (None, Err(LibError::Problem(p))) if p.kind == ErrorKind::EmptyCollection => {}
            (m, got) => return Err(format!("max {xs:?}: {m:?} {got:?}")),
        }
        if xs.len() >= 2 {
            let args: Vec<Value> = xs.iter().map(|&x| int(x)).collect();
            let m = xs.iter().min().copied().unwrap_or_default();
            if says("min", &args) != m.to_string() {
                return Err(format!("min of arguments {xs:?}"));
            }
        }
        let lo = rng.range_i64(-50, 50);
        let hi = rng.range_i64(-50, 50);
        let rsum: i64 = (lo..=hi).sum();
        if says("sum", &[range(lo, hi)]) != rsum.to_string() {
            return Err(format!("sum {lo}..{hi}"));
        }
        Ok(())
    });
}

/// floor, ceiling and round of a / b, b > 0, the slow way: the two whole
/// numbers around a / b, compared by cross-multiplication.
fn slow_round(a: i128, b: i128) -> (i128, i128, i128) {
    // Start near a / b (truncated), then step until f <= a / b < f + 1.
    let mut f = a / b;
    while f * b > a {
        f -= 1;
    }
    while (f + 1) * b <= a {
        f += 1;
    }
    let c = if f * b == a { f } else { f + 1 };
    // Distances from a / b to f and to c, times b.
    let (df, dc) = (a - f * b, c * b - a);
    let r = if df < dc {
        f
    } else if dc < df {
        c
    } else if a < 0 {
        f
    } else {
        c
    };
    (f, c, r)
}

#[test]
fn floor_ceiling_round_match_the_slow_way() {
    property("floor ceiling round", 0x7007, 600, |rng: &mut Rng| {
        let a = rng.range_i64(-2000, 2000);
        let b = rng.range_i64(1, 40);
        let x = frac(a, b);
        let (f, c, r) = slow_round(i128::from(a), i128::from(b));
        let got = (
            says("floor", std::slice::from_ref(&x)),
            says("ceiling", std::slice::from_ref(&x)),
            says("round", std::slice::from_ref(&x)),
        );
        if got == (f.to_string(), c.to_string(), r.to_string()) {
            Ok(())
        } else {
            Err(format!("{a}/{b}: {got:?} vs {f} {c} {r}"))
        }
    });
}

#[test]
fn round_places_matches_the_slow_way() {
    property("round places", 0x9A1, 600, |rng: &mut Rng| {
        let a = rng.range_i64(-100_000, 100_000);
        let b = rng.range_i64(1, 2000);
        let p = rng.range_i64(0, 6);
        let scale = 10i128.pow(u32::try_from(p).unwrap_or(0));
        // round(a / b * 10^p) / 10^p.
        let (_, _, r) = slow_round(i128::from(a) * scale, i128::from(b));
        let want = Rat::new(Int::from_i128(r), Int::from_i128(scale)).expect("a fraction");
        let got = ok("round", &[frac(a, b), int(p)]);
        if got == Value::Number(want.clone()) {
            Ok(())
        } else {
            Err(format!(
                "round({a}/{b}, {p}): {} vs {}",
                shown(&got),
                want.to_text()
            ))
        }
    });
}

#[test]
fn sqrt_matches_squares() {
    let squares: Vec<i64> = (0..=100).map(|k| k * k).collect();
    for k in -20..=10_000i64 {
        let r = run("sqrt", &[int(k)]);
        match (squares.contains(&k), r) {
            (true, Ok(v)) => {
                let root = squares.iter().position(|&s| s == k).unwrap_or(0);
                assert_eq!(shown(&v), root.to_string());
            }
            (false, Err(LibError::Problem(p))) if k < 0 => {
                assert_eq!(p.kind, ErrorKind::NoExactRoot);
                assert_eq!(p.hint.map(|h| h.0), Some(1), "{k}");
            }
            (false, Ok(Value::Exact(x))) if k > 0 => {
                // The exact root squares back to k.
                let v = crate::formula::ExactValue::Real((*x).clone());
                let sq = v.mul(&v).expect("one radicand");
                assert_eq!(sq, crate::formula::ExactValue::Rat(Rat::from_i64(k)), "{k}");
            }
            (sq, other) => panic!("sqrt({k}): square {sq}, {other:?}"),
        }
    }
    property("sqrt of a square fraction", 0x5097, 300, |rng: &mut Rng| {
        let a = rng.range_i64(-10_000, 10_000);
        let b = rng.range_i64(1, 10_000);
        let Value::Number(r) = frac(a, b) else {
            return Err("a number".into());
        };
        let square = Value::Number(&r * &r);
        let got = ok("sqrt", &[square]);
        if got == Value::Number(r.abs()) {
            Ok(())
        } else {
            Err(format!("{a}/{b}"))
        }
    });
}

#[test]
fn digits_match_the_decimal_text() {
    property("digits", 0xD161, 300, |rng: &mut Rng| {
        let k = rng.spread_u64();
        let v = Value::Number(Rat::from_u64(k));
        let got = as_ints(&ok("digits", &[v]));
        let want: Vec<i64> = k.to_string().bytes().map(|b| i64::from(b - b'0')).collect();
        if got == want {
            Ok(())
        } else {
            Err(format!("{k}"))
        }
    });
}

#[test]
fn number_reads_back_what_numbers_print() {
    property("number of text", 0x7E47, 300, |rng: &mut Rng| {
        let a = rng.range_i64(-1_000_000, 1_000_000);
        let e = rng.range_i64(0, 6);
        let b = 10i64.pow(u32::try_from(e).unwrap_or(0));
        let x = frac(a, b);
        let text = shown(&x);
        let got = ok("number", &[Value::text(&text)]);
        if got == x { Ok(()) } else { Err(text) }
    });
}

#[test]
fn later_forms_and_other_sections_are_not_held_here() {
    let types = Types::new();
    let units = UnitRegistry::new();
    let mut budget = Budget::new(Limits::DEFAULT);
    let mut cx = LibCx {
        budget: &mut budget,
        limits: Limits::DEFAULT,
        types: &types,
        units: &units,
    };
    let text_start = crate::library::FUNCTIONS
        .iter()
        .position(|f| f.name == "length")
        .unwrap();
    for (row, f) in crate::library::FUNCTIONS.iter().enumerate() {
        let mine = super::call(f.name, row, 0, &[], &mut cx).is_some();
        let expected = row < text_start && f.delivery == crate::syntax::Delivery::Milestone1;
        assert_eq!(mine, expected, "{}", f.signature);
    }
}

#[test]
fn counting_without_enumerating() {
    assert_eq!(says("factorial", &[int(0)]), "1");
    assert_eq!(says("factorial", &[int(21)]), "51090942171709440000");
    assert_eq!(says("binomial", &[int(3), int(4)]), "0");
    assert_eq!(
        says("binomial", &[int(100), int(50)]),
        "100891344545564193334812497256"
    );
}

// ---------------------------------------------------------------------------
// mean, median, text with places
// ---------------------------------------------------------------------------

#[test]
fn mean_and_median_of_numbers() {
    assert_eq!(says("mean", &[ints(&[1, 2, 4])]), "7/3");
    assert_eq!(says("mean", &[ints(&[5])]), "5");
    assert_eq!(says("mean", &[Value::list(vec![n("0.5"), int(1)])]), "0.75");
    assert_eq!(says("median", &[ints(&[5, 1, 4, 2])]), "3");
    assert_eq!(says("median", &[ints(&[5, 1, 4])]), "4");
    assert_eq!(says("median", &[ints(&[2, 1])]), "1.5");
    assert_eq!(says("mean", &[range(1, 10)]), "5.5");
    assert_eq!(says("median", &[range(-3, 4)]), "0.5");
    assert_eq!(says("median", &[range(7, 7)]), "7");
    for name in ["mean", "median"] {
        let p = problem(name, &[Value::list(vec![])]);
        assert_eq!(p.kind, ErrorKind::EmptyCollection);
        assert_eq!(p.fills, vec![name.to_string()]);
        assert_eq!(
            problem(name, &[range(2, 1)]).kind,
            ErrorKind::EmptyCollection
        );
    }
}

#[test]
fn mean_and_median_of_quantities_take_the_first_unit() {
    let lengths = Value::list(vec![qty("1", "km"), qty("500", "m")]);
    assert_eq!(says("mean", std::slice::from_ref(&lengths)), "0.75 km");
    assert_eq!(says("median", &[lengths]), "0.75 km");
    let odd = Value::list(vec![qty("3", "m"), qty("1", "km"), qty("20", "cm")]);
    assert_eq!(says("median", &[odd]), "3 m");
    let odd = Value::list(vec![qty("1", "km"), qty("3", "m"), qty("20", "cm")]);
    assert_eq!(says("median", &[odd]), "0.003 km");
    // Temperatures are not added: the mean is a temperature from the
    // differences, in the first item's scale.
    let temps = Value::list(vec![
        qty("20", "degC"),
        qty("68", "degF"),
        qty("26", "degC"),
    ]);
    assert_eq!(says("mean", std::slice::from_ref(&temps)), "22 degC");
    assert_eq!(says("median", &[temps]), "20 degC");
    let two = Value::list(vec![qty("10", "degC"), qty("15", "degC")]);
    assert_eq!(says("median", &[two]), "12.5 degC");
    let one = Value::list(vec![qty("300", "K")]);
    assert_eq!(says("mean", &[one]), "300 K");
    let changes = Value::list(vec![qty("2", "delta_degC"), qty("4", "delta_degC")]);
    assert_eq!(says("mean", &[changes]), "3 delta_degC");
}

#[test]
fn mean_and_median_agree_with_slow_versions() {
    property("mean", 0x3EA, 300, |rng| {
        let len = rng.index(6) + 1;
        let xs: Vec<i64> = (0..len).map(|_| rng.range_i64(-50, 50)).collect();
        let total: i64 = xs.iter().sum();
        let want = shown(&frac(total, i64::try_from(len).unwrap_or(1)));
        let got = says("mean", &[ints(&xs)]);
        if got != want {
            return Err(format!("mean({xs:?}) = {got}, not {want}"));
        }
        let mut sorted = xs.clone();
        sorted.sort_unstable();
        let mid = sorted.len() / 2;
        let want = if sorted.len() % 2 == 1 {
            shown(&int(sorted[mid]))
        } else {
            shown(&frac(sorted[mid - 1] + sorted[mid], 2))
        };
        let got = says("median", &[ints(&xs)]);
        if got == want {
            Ok(())
        } else {
            Err(format!("median({xs:?}) = {got}, not {want}"))
        }
    });
}

#[test]
fn text_with_places_pads_and_rounds() {
    let t = |x: Value, p: i64| says("text", &[x, int(p)]);
    assert_eq!(t(n("3.5"), 2), "\"3.50\"");
    assert_eq!(t(frac(2, 3), 3), "\"0.667\"");
    assert_eq!(t(int(7), 0), "\"7\"");
    assert_eq!(t(n("2.5"), 0), "\"3\"");
    assert_eq!(t(n("-2.5"), 0), "\"-3\"");
    assert_eq!(t(n("-0.004"), 2), "\"0.00\"");
    assert_eq!(t(n("-0.005"), 2), "\"-0.01\"");
    assert_eq!(t(n("0.05"), 3), "\"0.050\"");
    assert_eq!(t(frac(-1, 3), 4), "\"-0.3333\"");
    assert_eq!(t(int(12), 1), "\"12.0\"");
    assert_eq!(t(qty("12.5", "USD"), 2), "\"12.50 USD\"");
    assert_eq!(t(qty("-1", "degC"), 1), "\"-1.0 degC\"");
    let long = t(frac(1, 7), 1000);
    assert_eq!(long.len(), 1004);
    assert!(long.starts_with("\"0.142857"));
}

#[test]
fn text_with_places_refuses_places_outside_0_to_1000() {
    assert_eq!(
        rendered("text", "text(1, 1001)", &[int(1), int(1001)]),
        "error at line 1, column 8\n  text needs a whole number from 0 to 1000, found 1001"
    );
    let p = problem("text", &[int(1), int(-1)]);
    assert_eq!(p.kind, ErrorKind::InvalidArgument);
    let p = problem("text", &[int(1), n("1.5")]);
    assert_eq!(p.kind, ErrorKind::NotAWholeNumber);
    // A text argument still takes the one-argument form.
    assert_eq!(says("text", &[Value::text("a")]), "\"a\"");
}

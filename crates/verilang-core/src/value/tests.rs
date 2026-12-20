use std::hash::BuildHasher;

use super::*;
use crate::fixed_hash::FixedState;
use crate::syntax::Span;
use crate::testkit::{Rng, property};

fn types_with_pet() -> (Types, TypeId) {
    let mut types = Types::new();
    let pet = types.declare("Pet", &["cat", "dog", "fish"]).unwrap();
    (types, pet)
}

fn num(text: &str) -> Value {
    Value::Number(Rat::parse_literal(text, 1000).unwrap())
}

fn frac(n: i64, d: i64) -> Value {
    Value::Number(Rat::new(Int::from_i64(n), Int::from_i64(d)).unwrap())
}

fn ints(items: &[i64]) -> Value {
    Value::list(items.iter().map(|n| Value::int(*n)).collect())
}

fn texts(items: &[&str]) -> Value {
    Value::list(items.iter().map(|t| Value::text(t)).collect())
}

fn field(name: &str) -> Ident {
    Ident::new(name, Span::default())
}

fn rec(fields: &[(&str, Value)]) -> Value {
    Value::record(fields.iter().map(|(n, v)| (field(n), v.clone())).collect())
}

fn map(entries: &[(Value, Value)]) -> Value {
    Value::Map(Rc::new(entries.iter().cloned().collect()))
}

fn range(lo: i64, hi: i64) -> Value {
    Value::Range(Int::from_i64(lo), Int::from_i64(hi))
}

fn time(h: i64, m: i64, s: Value) -> Value {
    let Value::Number(s) = s else { panic!() };
    Value::Time(&Rat::from_i64(h * 3600 + m * 60) + &s)
}

fn full(v: &Value) -> String {
    v.full_text(&Types::new())
}

fn hash(v: &Value) -> u64 {
    FixedState.hash_one(v)
}

#[test]
fn written_values_of_output_md_section_2() {
    let (types, pet) = types_with_pet();
    let cases: Vec<(Value, &str)> = vec![
        (Value::int(2051), "2051"),
        (Value::int(-7), "-7"),
        (num("0.125"), "0.125"),
        (num("412.5"), "412.5"),
        (frac(7, 3), "7/3"),
        (frac(-1, 3), "-1/3"),
        (num("15%"), "0.15"),
        (num("0.5"), "0.5"),
        (Value::text("strawberry"), "\"strawberry\""),
        (Value::text("a\tb"), "\"a\\tb\""),
        (Value::text("say \"hi\"\\\n"), "\"say \\\"hi\\\"\\\\\\n\""),
        (Value::Bool(true), "true"),
        (Value::Bool(false), "false"),
        (Value::Named(pet, 1), "dog"),
        (Value::Named(TypeId::WEEKDAY, 0), "monday"),
        (ints(&[1, 2, 3]), "[1, 2, 3]"),
        (ints(&[]), "[]"),
        (
            Value::set_from([Value::int(2), Value::int(1)]),
            "set([1, 2])",
        ),
        (
            map(&[
                (Value::text("nut"), Value::int(10)),
                (Value::text("bolt"), Value::int(4)),
            ]),
            "{\"bolt\": 4, \"nut\": 10}",
        ),
        (map(&[]), "{}"),
        (
            rec(&[("a", Value::int(0)), ("b", Value::int(5))]),
            "(a: 0, b: 5)",
        ),
        (range(1, 10), "1..10"),
        (range(10, 1), "10..1"),
        (Value::Date(2027, 1, 25), "date(2027, 1, 25)"),
        (time(14, 30, Value::int(0)), "time(14, 30)"),
        (time(14, 30, Value::int(15)), "time(14, 30, 15)"),
        (time(0, 0, num("7.5")), "time(0, 0, 7.5)"),
        (time(23, 59, frac(1, 3)), "time(23, 59, 1/3)"),
        (Value::Offset(60), "offset(1)"),
        (Value::Offset(330), "offset(5.5)"),
        (Value::Offset(-180), "offset(-3)"),
        (Value::Offset(0), "offset(0)"),
        // Results of output.md and library.md.
        (
            Value::list(vec![rec(&[
                ("ana", Value::Named(pet, 1)),
                ("ben", Value::Named(pet, 2)),
                ("cy", Value::Named(pet, 0)),
            ])]),
            "[(ana: dog, ben: fish, cy: cat)]",
        ),
        (texts(&["a", "", "b"]), "[\"a\", \"\", \"b\"]"),
        (ints(&[3, 0, 5]), "[3, 0, 5]"),
        (
            Value::list(vec![ints(&[1, 2]), ints(&[1, 3]), ints(&[2, 3])]),
            "[[1, 2], [1, 3], [2, 3]]",
        ),
        (
            Value::list(vec![ints(&[]), ints(&[1]), ints(&[2]), ints(&[1, 2])]),
            "[[], [1], [2], [1, 2]]",
        ),
        (
            map(&[
                (Value::text("a"), Value::int(2)),
                (Value::text("b"), Value::int(1)),
            ]),
            "{\"a\": 2, \"b\": 1}",
        ),
        (
            Value::set_from(["banana", "Apple", "cherry"].map(Value::text)),
            "set([\"Apple\", \"banana\", \"cherry\"])",
        ),
        (ints(&[1, 2, 3, 4, 6, 12]), "[1, 2, 3, 4, 6, 12]"),
    ];
    for (value, expected) in cases {
        assert_eq!(value.full_text(&types), expected);
        assert_eq!(value.answer_text(&types), expected);
    }
}

#[test]
fn text_of_is_bare_only_at_the_top() {
    let types = Types::new();
    assert_eq!(text_of(&Value::text("a\tb"), &types), "a\tb");
    assert_eq!(text_of(&texts(&["a"]), &types), "[\"a\"]");
    assert_eq!(text_of(&Value::int(42), &types), "42");
    assert_eq!(text_of(&frac(1, 3), &types), "1/3");
}

#[test]
fn long_values_are_cut_at_exactly_one_hundred_items() {
    let types = Types::new();
    let upto = |n: i64| ints(&(1..=n).collect::<Vec<_>>());
    let hundred = upto(100);
    assert_eq!(hundred.answer_text(&types), hundred.full_text(&types));
    assert!(hundred.answer_text(&types).ends_with(", 99, 100]"));
    let more = upto(101);
    let printed = more.answer_text(&types);
    assert!(printed.ends_with(", 99, 100, ... 1 more]"), "{printed}");
    assert!(!more.full_text(&types).contains("more"));
    assert!(more.full_text(&types).ends_with(", 100, 101]"));
    assert_eq!(upto(250).answer_text(&types).matches(", ").count(), 100);
    assert!(
        upto(250)
            .answer_text(&types)
            .ends_with("100, ... 150 more]")
    );

    let set = Value::set_from((1..=103).map(Value::int));
    assert!(set.answer_text(&types).starts_with("set([1, 2, "));
    assert!(set.answer_text(&types).ends_with(", 100, ... 3 more])"));
    let m = Value::Map(Rc::new(
        (1..=101)
            .map(|n| (Value::int(n), Value::Bool(true)))
            .collect(),
    ));
    assert!(m.answer_text(&types).ends_with(", 100: true, ... 1 more}"));
    // At every depth, and a range is never cut.
    let nested = Value::list(vec![upto(101)]);
    assert!(nested.answer_text(&types).ends_with("100, ... 1 more]]"));
    assert_eq!(range(1, 1_000_000).answer_text(&types), "1..1000000");
}

#[test]
fn find_and_search_layouts() {
    let (types, pet) = types_with_pet();
    let solution = rec(&[
        ("ana", Value::Named(pet, 1)),
        ("ben", Value::Named(pet, 2)),
        ("cy", Value::Named(pet, 0)),
    ]);
    assert_eq!(
        find_layout(std::slice::from_ref(&solution), &types, true),
        "1 solution\n  ana = dog, ben = fish, cy = cat"
    );
    assert_eq!(find_layout(&[], &types, true), "no solutions");
    let n = |k: i64| rec(&[("n", Value::int(k))]);
    let ten: Vec<Value> = (1..=10).map(n).collect();
    let printed = find_layout(&ten, &types, true);
    assert!(printed.starts_with("10 solutions\n  n = 1\n"));
    assert!(printed.ends_with("\n  n = 10"));
    let eleven: Vec<Value> = (1..=11).map(n).collect();
    let printed = find_layout(&eleven, &types, true);
    assert!(printed.starts_with("11 solutions\n"));
    assert!(printed.ends_with("\n  n = 10\n  ... 1 more"), "{printed}");
    assert_eq!(find_layout(&eleven, &types, false).lines().count(), 12);

    let s = |a: i64, b: i64| rec(&[("a", Value::int(a)), ("b", Value::int(b))]);
    let path = [
        s(0, 0),
        s(0, 5),
        s(3, 2),
        s(0, 2),
        s(2, 0),
        s(2, 5),
        s(3, 4),
    ];
    assert_eq!(
        search_layout(&path, &types, true),
        "6 moves\n  (a: 0, b: 0) -> (a: 0, b: 5) -> (a: 3, b: 2) -> (a: 0, b: 2) -> (a: 2, b: 0) -> (a: 2, b: 5) -> (a: 3, b: 4)"
    );
    assert_eq!(search_layout(&[], &types, true), "no sequence exists");
    assert_eq!(
        search_layout(&path[..1], &types, true),
        "0 moves\n  (a: 0, b: 0)"
    );
    assert_eq!(
        search_layout(&path[..2], &types, true),
        "1 move\n  (a: 0, b: 0) -> (a: 0, b: 5)"
    );
}

#[test]
fn ranges_compare_as_their_lists() {
    assert_eq!(range(1, 3), ints(&[1, 2, 3]));
    assert_eq!(hash(&range(1, 3)), hash(&ints(&[1, 2, 3])));
    assert_eq!(range(10, 1), ints(&[]));
    assert_eq!(range(10, 1), range(5, -5));
    assert_eq!(hash(&range(10, 1)), hash(&ints(&[])));
    assert!(range(1, 3) < ints(&[1, 2, 4]));
    assert!(range(1, 3) > ints(&[1, 2]));
    assert!(range(1, 3) < range(1, 4));
    assert!(range(1, 30) < range(2, 3));
    assert_eq!(equal(&range(1, 3), &ints(&[1, 2, 3])), Some(true));
    // A set keeps the first of two equal items, with the spelling it had.
    let s = Value::set_from([range(1, 3), ints(&[1, 2, 3])]);
    assert_eq!(full(&s), "set([1..3])");
    let s = Value::set_from([ints(&[1, 2, 3]), range(1, 3)]);
    assert_eq!(full(&s), "set([[1, 2, 3]])");
    // A huge range compares and hashes without being built.
    let huge = Value::Range(Int::zero(), Int::from_i128(1i128 << 100));
    assert!(huge > ints(&[0, 1, 2]));
    assert!(huge < ints(&[0, 2]));
    let _ = hash(&huge);
}

#[test]
fn range_helpers() {
    let i = Int::from_i64;
    assert_eq!(range_len(&i(1), &i(10)), i(10));
    assert_eq!(range_len(&i(10), &i(1)), i(0));
    assert_eq!(range_len(&i(5), &i(5)), i(1));
    assert!(range_contains(&i(1), &i(10), &Rat::from_i64(2)));
    assert!(!range_contains(
        &i(1),
        &i(10),
        &Rat::new(i(5), i(2)).unwrap()
    ));
    assert!(!range_contains(&i(1), &i(10), &Rat::from_i64(11)));
    assert!(range_contains(&i(-5), &i(5), &Rat::from_i64(-5)));
    assert_eq!(range_get(&i(3), &i(5), &i(1)), Some(i(3)));
    assert_eq!(range_get(&i(3), &i(5), &i(3)), Some(i(5)));
    assert_eq!(range_get(&i(3), &i(5), &i(4)), None);
    assert_eq!(range_get(&i(3), &i(5), &i(0)), None);
    assert_eq!(
        RangeIter::new(&i(-1), &i(2)).collect::<Vec<_>>(),
        vec![i(-1), i(0), i(1), i(2)]
    );
    assert_eq!(RangeIter::new(&i(2), &i(1)).count(), 0);
    let top = Int::from_i64(i64::MAX);
    let past: Vec<Int> = RangeIter::new(&top, &(&top + &i(1))).collect();
    assert_eq!(past.len(), 2);
    let big = Int::from_i128(1i128 << 90);
    assert_eq!(RangeIter::new(&Int::zero(), &big).take(3).count(), 3);
    assert_eq!(item_count(&Value::Range(Int::zero(), big)), u64::MAX);
}

#[test]
fn language_equality_and_order() {
    let (_, pet) = types_with_pet();
    let sum = &Rat::parse_literal("0.1", 9).unwrap() + &Rat::parse_literal("0.2", 9).unwrap();
    assert_eq!(equal(&num("0.3"), &Value::Number(sum)), Some(true));
    assert_eq!(equal(&Value::int(1), &Value::text("1")), None);
    assert_eq!(
        equal(&Value::Named(pet, 0), &Value::Named(TypeId::WEEKDAY, 0)),
        None
    );
    assert_eq!(equal(&Value::Bool(true), &Value::Bool(true)), Some(true));
    assert_eq!(
        compare(&Value::Bool(false), &Value::Bool(true)),
        Some(Ordering::Less)
    );
    assert_eq!(compare(&ints(&[1]), &ints(&[2])), Some(Ordering::Less));
    // Item by item; a prefix first.
    assert_eq!(
        compare(&ints(&[1, 2]), &ints(&[1])),
        Some(Ordering::Greater)
    );
    assert_eq!(compare(&ints(&[1, 5]), &ints(&[2])), Some(Ordering::Less));
    assert_eq!(compare(&ints(&[]), &ints(&[0])), Some(Ordering::Less));
    // A range as the list of its numbers.
    assert_eq!(
        compare(&range(1, 3), &ints(&[1, 2, 3])),
        Some(Ordering::Equal)
    );
    assert_eq!(compare(&range(1, 3), &ints(&[1, 3])), Some(Ordering::Less));
    // Records of one type field by field, in their written order.
    let person = |a: i64, b: &str| rec(&[("age", Value::int(a)), ("name", Value::text(b))]);
    assert_eq!(
        compare(&person(30, "a"), &person(20, "z")),
        Some(Ordering::Greater)
    );
    assert_eq!(
        compare(&person(30, "a"), &person(30, "b")),
        Some(Ordering::Less)
    );
    let set_of = |n: i64| Value::Set(Rc::new([Value::int(n)].into_iter().collect()));
    assert_eq!(compare(&set_of(1), &set_of(2)), None);
    assert_eq!(compare(&map(&[]), &map(&[])), None);
    assert_eq!(compare(&Value::Offset(0), &Value::Offset(60)), None);
    assert_eq!(compare(&Value::int(1), &frac(3, 2)), Some(Ordering::Less));
    assert_eq!(
        compare(&Value::text("banana"), &Value::text("Apple")),
        Some(Ordering::Greater)
    );
    assert_eq!(
        compare(&Value::Named(pet, 2), &Value::Named(pet, 0)),
        Some(Ordering::Greater)
    );
    assert_eq!(
        compare(&Value::Date(2026, 12, 11), &Value::Date(2027, 1, 1)),
        Some(Ordering::Less)
    );
    assert_eq!(
        compare(&Value::Named(pet, 0), &Value::Named(TypeId::WEEKDAY, 0)),
        None
    );
}

#[test]
fn dictionary_order_for_text() {
    let mut words = vec![
        "banana", "Apple", "cherry", "apple", "Äpfel", "zebra", "ß", "SS", "ss", "",
    ];
    words.sort_by(|a, b| text_order(a, b));
    assert_eq!(
        words,
        vec![
            "", "Apple", "apple", "banana", "cherry", "SS", "ss", "zebra", "ß", "Äpfel"
        ]
    );
}

/// The dictionary order written out the slow way: the full lower-case
/// mapping, code point by code point, then the text itself.
fn slow_text_order(a: &str, b: &str) -> Ordering {
    let la: Vec<char> = crate::unicode::to_lower(a).chars().collect();
    let lb: Vec<char> = crate::unicode::to_lower(b).chars().collect();
    la.cmp(&lb).then_with(|| {
        a.chars()
            .collect::<Vec<_>>()
            .cmp(&b.chars().collect::<Vec<_>>())
    })
}

const PIECES: [&str; 12] = [
    "a", "A", "b", "B", "é", "É", "e\u{301}", "ß", "S", "s", "\n", "z",
];

fn random_text(rng: &mut Rng) -> String {
    (0..rng.below(4)).map(|_| *rng.pick(&PIECES)).collect()
}

fn random_value(rng: &mut Rng, depth: u32) -> Value {
    let pick = if depth == 0 {
        rng.below(8)
    } else {
        rng.below(14)
    };
    match pick {
        0 => Value::Bool(rng.chance(1, 2)),
        1 => Value::int(rng.range_i64(-3, 3)),
        2 => frac(rng.range_i64(-4, 4), rng.range_i64(1, 4)),
        3 => {
            let big = Int::from_i128(i128::from(rng.range_i64(-2, 2)) << 64);
            Value::Number(Rat::from_int(&big + &Int::from_i64(rng.range_i64(-1, 1))))
        }
        4 => Value::Text(random_text(rng).into()),
        5 => Value::Date(
            rng.range_i64(2025, 2026) as i32,
            rng.range_i64(1, 2) as u8,
            1,
        ),
        6 => {
            if rng.chance(1, 2) {
                Value::Offset(rng.range_i64(-60, 60) as i16)
            } else {
                Value::Time(Rat::from_i64(rng.range_i64(0, 3)))
            }
        }
        7 => Value::Named(TypeId::WEEKDAY, rng.below(3) as u32),
        8 | 9 => Value::list(
            (0..rng.below(4))
                .map(|_| random_value(rng, depth - 1))
                .collect(),
        ),
        10 => range(rng.range_i64(-2, 2), rng.range_i64(-2, 3)),
        11 => Value::set_from((0..rng.below(4)).map(|_| random_value(rng, depth - 1))),
        12 => rec(&[
            ("a", random_value(rng, depth - 1)),
            ("b", random_value(rng, depth - 1)),
        ]),
        _ => Value::Map(Rc::new(
            (0..rng.below(3))
                .map(|_| (random_value(rng, depth - 1), random_value(rng, depth - 1)))
                .collect(),
        )),
    }
}

/// A range written out as the list of its items.
fn expand_ranges(v: &Value) -> Value {
    match v {
        Value::Range(lo, hi) => Value::list(
            RangeIter::new(lo, hi)
                .map(|n| Value::Number(Rat::from_int(n)))
                .collect(),
        ),
        Value::List(items) => Value::list(items.iter().map(expand_ranges).collect()),
        Value::Set(items) => Value::set_from(items.iter().map(expand_ranges)),
        Value::Record(r) => Value::record(
            r.fields()
                .iter()
                .map(|(n, v)| (n.clone(), expand_ranges(v)))
                .collect(),
        ),
        Value::Map(m) => Value::Map(Rc::new(
            m.iter()
                .map(|(k, v)| (expand_ranges(k), expand_ranges(v)))
                .collect(),
        )),
        other => other.clone(),
    }
}

#[test]
fn printing_order_is_a_total_order_consistent_with_eq_and_hash() {
    property("value_order_total", 0x0bde_7a1e, 4000, |rng| {
        let a = random_value(rng, 2);
        let b = if rng.chance(1, 4) {
            a.clone()
        } else {
            random_value(rng, 2)
        };
        let c = random_value(rng, 2);
        let ab = a.cmp(&b);
        if ab != b.cmp(&a).reverse() {
            return Err(format!("not antisymmetric: {a:?} {b:?}"));
        }
        if a.cmp(&a) != Ordering::Equal {
            return Err(format!("not reflexive: {a:?}"));
        }
        let bc = b.cmp(&c);
        if ab == bc && ab != Ordering::Equal && a.cmp(&c) != ab {
            return Err(format!("not transitive: {a:?} {b:?} {c:?}"));
        }
        if (ab == Ordering::Equal) != (a == b) {
            return Err(format!("Ord and Eq disagree: {a:?} {b:?}"));
        }
        if a == b && hash(&a) != hash(&b) {
            return Err(format!("equal values hash apart: {a:?} {b:?}"));
        }
        // Ranges behave as the lists they stand for.
        let (ea, eb) = (expand_ranges(&a), expand_ranges(&b));
        if ea.cmp(&eb) != ab {
            return Err(format!("range order differs from list order: {a:?} {b:?}"));
        }
        if hash(&ea) != hash(&a) {
            return Err(format!("range hash differs from list hash: {a:?}"));
        }
        // The language's order agrees where it is defined.
        if let Some(lang) = compare(&a, &b) {
            if lang != ab {
                return Err(format!("compare disagrees: {a:?} {b:?}"));
            }
            let expected = match (&a, &b) {
                (Value::Number(x), Value::Number(y)) => x.cmp(y),
                (Value::Text(x), Value::Text(y)) => slow_text_order(x, y),
                (Value::Date(..), Value::Date(..))
                | (Value::Named(..), Value::Named(..))
                | (Value::Time(_), Value::Time(_)) => lang,
                (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
                // Item by item, the printing order (checked above); the
                // checker allows it only for items of ordered types.
                (Value::List(_) | Value::Range(..), Value::List(_) | Value::Range(..))
                | (Value::Record(_), Value::Record(_)) => lang,
                _ => return Err(format!("compare defined on {a:?} {b:?}")),
            };
            if expected != lang {
                return Err(format!("order differs from the slow order: {a:?} {b:?}"));
            }
        }
        if let Some(eq) = equal(&a, &b)
            && eq != (a == b)
        {
            return Err(format!("equal disagrees: {a:?} {b:?}"));
        }
        // The full form of two values that differ in printing order differs.
        let types = Types::new();
        if ab != Ordering::Equal && a.full_text(&types) == b.full_text(&types) {
            return Err(format!("unequal values print alike: {a:?} {b:?}"));
        }
        Ok(())
    });
}

#[test]
fn sorted_sets_agree_with_a_sorted_vector() {
    property("set_order", 0x5e7_0bde, 500, |rng| {
        let items: Vec<Value> = (0..rng.below(12)).map(|_| random_value(rng, 1)).collect();
        let set = Value::set_from(items.clone());
        let mut expected: Vec<Value> = Vec::new();
        for item in &items {
            if !expected.iter().any(|e| e == item) {
                expected.push(item.clone());
            }
        }
        expected.sort();
        let Value::Set(s) = &set else { unreachable!() };
        let got: Vec<Value> = s.iter().cloned().collect();
        // The kept items are the first of each class, with their spelling.
        let types = Types::new();
        let show = |v: &[Value]| v.iter().map(|x| x.full_text(&types)).collect::<Vec<_>>();
        if show(&got) != show(&expected) {
            return Err(format!("{:?} vs {:?}", show(&got), show(&expected)));
        }
        Ok(())
    });
}

#[test]
fn memory_costs_by_the_table() {
    let big = Value::Number(Rat::from_int(Int::from_i128(1i128 << 70)));
    // 16 + 8 per limb of numerator and denominator, one limb each at least.
    assert_eq!(memory_cost(&Value::int(0)), 16 + 16);
    assert_eq!(memory_cost(&frac(1, 3)), 32);
    assert_eq!(memory_cost(&big), 16 + 8 * 3);
    // Text: 4 per character as a reader sees it.
    assert_eq!(memory_cost(&Value::text("")), 16);
    assert_eq!(memory_cost(&Value::text("abc")), 16 + 12);
    assert_eq!(memory_cost(&Value::text("e\u{301}x")), 16 + 8);
    // Containers count their own items; the items are shared.
    assert_eq!(memory_cost(&ints(&[1, 2, 3])), 16 + 24);
    assert_eq!(memory_cost_deep(&ints(&[1, 2, 3])), 40 + 3 * 32);
    assert_eq!(memory_cost(&Value::set_from([Value::int(1)])), 24);
    let m = map(&[(Value::text("a"), Value::int(2))]);
    assert_eq!(memory_cost(&m), 32);
    assert_eq!(memory_cost_deep(&m), 32 + 20 + 32);
    let r = rec(&[("a", Value::int(0)), ("b", Value::Bool(true))]);
    assert_eq!(memory_cost(&r), 32);
    assert_eq!(memory_cost_deep(&r), 32 + 32 + 16);
    assert_eq!(memory_cost(&Value::Bool(true)), 16);
    assert_eq!(memory_cost(&Value::Date(2026, 1, 1)), 16);
    assert_eq!(memory_cost(&range(1, 1_000_000)), 32);
    assert_eq!(memory_cost(&time(1, 0, Value::int(0))), 32);
}

#[test]
fn item_counts() {
    assert_eq!(item_count(&ints(&[1, 2, 3])), 3);
    assert_eq!(item_count(&Value::text("e\u{301}tude")), 5);
    assert_eq!(item_count(&map(&[(Value::int(1), Value::int(2))])), 1);
    assert_eq!(
        item_count(&Value::set_from([Value::int(1), Value::int(1)])),
        1
    );
    assert_eq!(item_count(&range(1, 100)), 100);
    assert_eq!(item_count(&range(100, 1)), 0);
    assert_eq!(item_count(&Value::int(5)), 0);
}

mod quantities {
    use super::*;
    use crate::library::{CompoundUnit, Dimension, Measure, Moment, Quantity};

    fn q(n: Value, unit: &str) -> Quantity {
        let Value::Number(n) = n else { panic!() };
        Quantity::of(n, CompoundUnit::builtin(unit).unwrap()).unwrap()
    }

    fn qv(n: Value, unit: &str) -> Value {
        Value::Quantity(Rc::new(q(n, unit)))
    }

    fn per(a: Quantity, b: Quantity) -> Value {
        match a.div(&b).unwrap() {
            Measure::Quantity(x) => Value::Quantity(Rc::new(x)),
            Measure::Number(n) => Value::Number(n),
        }
    }

    #[test]
    fn written_quantities() {
        assert_eq!(full(&qv(num("3.2"), "km")), "3.2 km");
        assert_eq!(full(&qv(Value::int(41), "km")), "41 km");
        assert_eq!(full(&qv(frac(1, 3), "km")), "(1 km) / 3");
        assert_eq!(full(&qv(frac(-2, 3), "km")), "(-2 km) / 3");
        assert_eq!(
            full(&per(q(Value::int(80), "km"), q(Value::int(1), "h"))),
            "80 km/h"
        );
        assert_eq!(full(&qv(Value::int(45), "days")), "45 days");
        assert_eq!(full(&ints(&[])), "[]");
        let list = Value::list(vec![qv(Value::int(1), "km"), qv(Value::int(5), "USD")]);
        assert_eq!(full(&list), "[1 km, 5 USD]");
    }

    #[test]
    fn one_km_and_1000_m() {
        let km = qv(Value::int(1), "km");
        let m = qv(Value::int(1000), "m");
        assert_eq!(km, m);
        assert_eq!(equal(&km, &m), Some(true));
        assert_eq!(hash(&km), hash(&m));
        assert_ne!(full(&km), full(&m));
        // The remembered-results key tells them apart.
        assert_eq!(full(&km), "1 km");
        assert_eq!(full(&m), "1000 m");
        // A set keeps the first of two equal items, with its spelling.
        assert_eq!(
            full(&Value::set_from([km.clone(), m.clone()])),
            "set([1 km])"
        );
        assert_eq!(
            full(&Value::set_from([m.clone(), km.clone()])),
            "set([1000 m])"
        );
        assert_eq!(
            compare(&qv(Value::int(999), "m"), &km),
            Some(Ordering::Less)
        );
        // Different kinds are not one type.
        assert_eq!(equal(&km, &qv(Value::int(1), "kg")), None);
        assert_eq!(compare(&km, &qv(Value::int(1), "kg")), None);
        assert_eq!(
            compare(&qv(Value::int(1), "months"), &qv(Value::int(1), "years")),
            Some(Ordering::Less)
        );
    }

    #[test]
    fn quantity_memory_and_type_names() {
        // 16 + 16 for the number's limbs + 8 per atom.
        assert_eq!(memory_cost(&qv(Value::int(3), "km")), 16 + 16 + 8);
        let speed = per(q(Value::int(80), "km"), q(Value::int(1), "h"));
        assert_eq!(memory_cost(&speed), 16 + 16 + 16);
        let Value::Quantity(s) = &speed else { panic!() };
        // `km/h/h` merges into `km/h^2`: still two atoms.
        let accel = per((**s).clone(), q(Value::int(1), "h"));
        assert_eq!(memory_cost(&accel), 16 + 16 + 16);
        let types = Types::new();
        assert_eq!(
            crate::types::Type::Quantity(s.dimension().clone()).written(&types),
            "Speed"
        );
        let length = crate::types::Type::Quantity(q(Value::int(1), "km").dimension().clone());
        assert_eq!(length.written(&types), "Length");
        let usd = crate::types::Type::Quantity(q(Value::int(1), "USD").dimension().clone());
        assert_eq!(usd.written(&types), "Money in USD");
        let none = Dimension::none();
        let _ = crate::types::Type::Quantity(none).written(&types);
    }

    #[test]
    fn written_moments() {
        let m = Moment::new((2026, 12, 11), Rat::from_i64(14 * 3600 + 30 * 60), 60).unwrap();
        let v = Value::Moment(Rc::new(m));
        assert_eq!(
            full(&v),
            "moment(date(2026, 12, 11), time(14, 30), offset(1))"
        );
        // The same instant in another offset: equal, printed differently.
        let other = Moment::new((2026, 12, 11), Rat::from_i64(15 * 3600 + 30 * 60), 120).unwrap();
        let w = Value::Moment(Rc::new(other));
        assert_eq!(v, w);
        assert_eq!(hash(&v), hash(&w));
        assert_ne!(full(&v), full(&w));
        assert_eq!(memory_cost(&v), 32);
    }
}

/// A value nested `levels` levels, mixing lists, sets, maps and records.
fn nested_mix(levels: u32) -> Value {
    let mut v = Value::list(vec![]);
    for i in 1..levels {
        v = match i % 4 {
            0 => Value::list(vec![Value::int(1), v]),
            1 => Value::set_from([v]),
            2 => {
                let mut m = BTreeMap::new();
                m.insert(Value::int(i64::from(i)), v);
                Value::Map(Rc::new(m))
            }
            _ => Value::record(vec![(Ident::new("a", Span::new(0, 1)), v)]),
        };
    }
    v
}

/// guide 3.2: every walk of a value nested to the cap fits a 1 MB stack in a
/// debug build: comparing, hashing, printing, sorting, measuring, dropping
/// (the walks are iterative but for dropping, which costs well under 1 KB a
/// level).
#[test]
fn values_at_the_cap_fit_a_1_mb_stack() {
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(|| {
            let types = Types::new();
            let a = nested_mix(NESTING_CAP);
            let b = nested_mix(NESTING_CAP);
            assert_eq!(probe_nesting(&a, NESTING_CAP, u64::MAX).0, Nesting::Within);
            assert_eq!(
                probe_nesting(&a, NESTING_CAP - 1, u64::MAX).0,
                Nesting::Deeper
            );
            assert_eq!(a.cmp(&b), Ordering::Equal);
            assert!(a == b && equal(&a, &b) == Some(true));
            assert_eq!(FixedState.hash_one(&a), FixedState.hash_one(&b));
            let printed = a.full_text(&types);
            assert_eq!(printed, b.answer_text(&types));
            assert!(printed.starts_with("(a: {198: set([[1, "), "{printed}");
            let mut sorted = vec![b.clone(), a.clone(), nested_mix(NESTING_CAP - 1)];
            sorted.sort();
            assert_eq!(sorted.len(), 3);
            let set: BTreeSet<Value> = sorted.iter().cloned().collect();
            assert_eq!(set.len(), 2);
            assert!(matches!(deep_cost_capped(&a, u64::MAX), DeepCost::Bytes(_)));
            assert_eq!(
                deep_cost_capped(&nested_mix(NESTING_CAP + 1), u64::MAX),
                DeepCost::TooDeep
            );
            assert!(memory_cost_deep(&a) > 0);
            drop(sorted);
            drop(set);
            drop(a);
            drop(b);
            // Deeper than the cap: only probed and taken apart, never walked.
            let huge = nested_mix(200_000);
            assert_eq!(
                probe_nesting(&huge, NESTING_CAP, u64::MAX).0,
                Nesting::Deeper
            );
            drop_deep(huge);
        })
        .expect("a thread")
        .join()
        .expect("no stack overflow");
}

/// The iterative order, hash and printer agree with simple recursive ones
/// on generated values.
#[test]
fn iterative_walks_match_recursive_ones() {
    fn rec_cmp(a: &Value, b: &Value) -> Ordering {
        match (a, b) {
            (Value::List(x), Value::List(y)) => cmp_seq(x.iter(), y.iter()),
            (Value::Set(x), Value::Set(y)) => cmp_seq(x.iter(), y.iter()),
            (Value::Map(x), Value::Map(y)) => {
                let mut xi = x.iter();
                let mut yi = y.iter();
                loop {
                    match (xi.next(), yi.next()) {
                        (None, None) => return Ordering::Equal,
                        (None, Some(_)) => return Ordering::Less,
                        (Some(_), None) => return Ordering::Greater,
                        (Some((k1, v1)), Some((k2, v2))) => {
                            let o = rec_cmp(k1, k2).then_with(|| rec_cmp(v1, v2));
                            if o != Ordering::Equal {
                                return o;
                            }
                        }
                    }
                }
            }
            (Value::Record(x), Value::Record(y)) => {
                let mut xi = x.fields().iter();
                let mut yi = y.fields().iter();
                loop {
                    match (xi.next(), yi.next()) {
                        (None, None) => return Ordering::Equal,
                        (None, Some(_)) => return Ordering::Less,
                        (Some(_), None) => return Ordering::Greater,
                        (Some((n1, v1)), Some((n2, v2))) => {
                            let o = rec_cmp(v1, v2).then_with(|| n1.cmp(n2));
                            if o != Ordering::Equal {
                                return o;
                            }
                        }
                    }
                }
            }
            _ => a.cmp(b),
        }
    }
    fn cmp_seq<'a>(
        mut x: impl Iterator<Item = &'a Value>,
        mut y: impl Iterator<Item = &'a Value>,
    ) -> Ordering {
        loop {
            match (x.next(), y.next()) {
                (None, None) => return Ordering::Equal,
                (None, Some(_)) => return Ordering::Less,
                (Some(_), None) => return Ordering::Greater,
                (Some(a), Some(b)) => match rec_cmp(a, b) {
                    Ordering::Equal => {}
                    o => return o,
                },
            }
        }
    }
    fn make(rng: &mut Rng, depth: u32) -> Value {
        let pick = if depth == 0 { 0 } else { rng.below(6) };
        let n = rng.below(3) as usize;
        match pick {
            0 => Value::int(rng.below(3) as i64),
            1 => Value::text(["a", "B", "b"][rng.below(3) as usize]),
            2 => Value::list((0..n).map(|_| make(rng, depth - 1)).collect()),
            3 => Value::set_from((0..n).map(|_| make(rng, depth - 1))),
            4 => {
                let mut m = BTreeMap::new();
                for _ in 0..n {
                    m.insert(make(rng, depth - 1), make(rng, depth - 1));
                }
                Value::Map(Rc::new(m))
            }
            _ => Value::record(
                ["a", "b"][..n.min(2)]
                    .iter()
                    .map(|f| (Ident::new(f, Span::new(0, 1)), make(rng, depth - 1)))
                    .collect(),
            ),
        }
    }
    property("iterative walks", 9071, 3000, |rng| {
        let a = make(rng, 4);
        let b = if rng.below(4) == 0 {
            a.clone()
        } else {
            make(rng, 4)
        };
        if a.cmp(&b) != rec_cmp(&a, &b) {
            return Err(format!("order of {a:?} and {b:?}"));
        }
        if a == b && FixedState.hash_one(&a) != FixedState.hash_one(&b) {
            return Err(format!("hash of {a:?}"));
        }
        Ok(())
    });
}

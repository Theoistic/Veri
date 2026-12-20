use super::*;
use crate::num::Int;
use crate::syntax::ast::Ident;
use crate::types::Types;

fn ident(name: &str) -> Ident {
    Ident {
        name: Rc::from(name),
        span: crate::syntax::Span::default(),
    }
}

fn frac(a: i64, b: i64) -> Value {
    Value::Number(Rat::new(Int::from_i64(a), Int::from_i64(b)).unwrap_or_default())
}

fn range(a: i64, b: i64) -> Value {
    Value::Range(Int::from_i64(a), Int::from_i64(b))
}

fn rec(fields: &[(&str, Value)]) -> Value {
    Value::record(fields.iter().map(|(n, v)| (ident(n), v.clone())).collect())
}

fn samples() -> Vec<Value> {
    let ints = |xs: &[i64]| Value::list(xs.iter().map(|&x| Value::int(x)).collect());
    vec![
        Value::int(1),
        Value::int(2),
        frac(1, 2),
        frac(2, 4),
        frac(1, 3),
        Value::Bool(true),
        Value::Bool(false),
        Value::text("a"),
        Value::text("a\"b"),
        Value::text("a\\\"b"),
        Value::text("a\nb"),
        Value::text("a\\nb"),
        Value::text("1"),
        Value::text(""),
        ints(&[]),
        ints(&[1, 2, 3]),
        ints(&[1, 2]),
        range(1, 3),
        range(1, 2),
        range(3, 1),
        range(5, 1),
        Value::list(vec![range(1, 2)]),
        Value::list(vec![ints(&[1, 2])]),
        Value::set_from(vec![Value::int(2), Value::int(1)]),
        Value::set_from(vec![Value::int(1), Value::int(2)]),
        Value::set_from(vec![]),
        Value::set_from(vec![ints(&[1, 2])]),
        rec(&[("a", Value::int(1))]),
        rec(&[("b", Value::int(1))]),
        rec(&[("a", Value::int(1)), ("b", Value::int(2))]),
        rec(&[("b", Value::int(2)), ("a", Value::int(1))]),
        rec(&[("a", rec(&[("a", Value::int(1))]))]),
        rec(&[("a", ints(&[1]))]),
        Value::Date(2024, 1, 2),
        Value::Date(2024, 2, 1),
        Value::Time(Rat::from_i64(3600)),
        Value::Time(Rat::from_i64(60)),
        Value::Offset(60),
        Value::Offset(-60),
        Value::Map(Rc::new(
            [(Value::text("x"), Value::int(1))].into_iter().collect(),
        )),
        Value::Map(Rc::new(
            [(Value::text("x"), Value::int(2))].into_iter().collect(),
        )),
        Value::Map(Rc::new(Default::default())),
    ]
}

#[test]
fn keys_tell_apart_exactly_what_printing_does() {
    let types = Types::new();
    let values = samples();
    let mut keys = Keys::new();
    let ids: Vec<u64> = values
        .iter()
        .map(|v| keys.key(v, &types, u64::MAX).unwrap().id)
        .collect();
    for (i, a) in values.iter().enumerate() {
        for (j, b) in values.iter().enumerate() {
            let same_text = a.full_text(&types) == b.full_text(&types);
            assert_eq!(
                ids[i] == ids[j],
                same_text,
                "{} and {}",
                a.full_text(&types),
                b.full_text(&types)
            );
        }
    }
}

#[test]
fn a_new_table_gives_the_same_partition() {
    // Keys of one table are compared only with each other; a second table
    // built in another order still tells apart the same values.
    let types = Types::new();
    let values = samples();
    let mut one = Keys::new();
    let mut two = Keys::new();
    let a: Vec<u64> = values
        .iter()
        .map(|v| one.key(v, &types, u64::MAX).unwrap().id)
        .collect();
    let b: Vec<u64> = values
        .iter()
        .rev()
        .map(|v| two.key(v, &types, u64::MAX).unwrap().id)
        .collect();
    let b: Vec<u64> = b.into_iter().rev().collect();
    for i in 0..values.len() {
        for j in 0..values.len() {
            assert_eq!(a[i] == a[j], b[i] == b[j]);
        }
    }
}

#[test]
fn a_shared_value_is_walked_once() {
    let types = Types::new();
    let big = Value::list((0..2000).map(Value::int).collect());
    let mut keys = Keys::new();
    let first = keys.key(&big, &types, u64::MAX).unwrap();
    assert_eq!(first.units, 2001);
    assert_eq!(first.steps(), 125);
    assert!(first.bytes > 0);
    let again = keys.key(&big, &types, u64::MAX).unwrap();
    assert_eq!((again.id, again.units, again.bytes), (first.id, 1, 0));
    // A copy held elsewhere is walked, and is the same key with no new node.
    let copy = Value::list((0..2000).map(Value::int).collect());
    let other = keys.key(&copy, &types, u64::MAX).unwrap();
    assert_eq!((other.id, other.units, other.bytes), (first.id, 2001, 0));
    // Inside a new record, the shared list costs one unit.
    let state = rec(&[("k", Value::int(0)), ("r", big.clone())]);
    let inside = keys.key(&state, &types, u64::MAX).unwrap();
    assert_eq!(inside.units, 3);
    assert_eq!(inside.steps(), 0);
}

#[test]
fn big_numbers_and_long_texts_count_their_size() {
    let types = Types::new();
    let mut keys = Keys::new();
    let big = Value::Number(Rat::from_int(Int::from_i64(7).pow(10_000)));
    let k = keys.key(&big, &types, u64::MAX).unwrap();
    let limbs = match &big {
        Value::Number(n) => n.numer().limbs(),
        _ => 0,
    };
    assert_eq!(k.units, 1 + (limbs as u64 - 1));
    let long = Value::text(&"ab".repeat(1000));
    let first = keys.key(&long, &types, u64::MAX).unwrap();
    assert_eq!(first.units, 1 + 2000 / 16);
    let again = keys.key(&long, &types, u64::MAX).unwrap();
    assert_eq!((again.id, again.units), (first.id, 1));
}

#[test]
fn the_printed_mode_gives_the_same_partition_and_charges() {
    let types = Types::new();
    let values = samples();
    let mut structural = Keys::new();
    let mut printed = Keys::printed();
    let a: Vec<Keyed> = values
        .iter()
        .map(|v| structural.key(v, &types, u64::MAX).unwrap())
        .collect();
    let b: Vec<Keyed> = values
        .iter()
        .map(|v| printed.key(v, &types, u64::MAX).unwrap())
        .collect();
    for i in 0..values.len() {
        assert_eq!((a[i].units, a[i].bytes), (b[i].units, b[i].bytes));
        for j in 0..values.len() {
            assert_eq!(a[i].id == a[j].id, b[i].id == b[j].id);
        }
    }
}

#[test]
fn a_value_that_shares_its_parts_costs_what_it_holds() {
    // `[a, a]` nested forty times is a tree of 2^41 values held in 41 lists.
    let types = Types::new();
    let mut v = Value::list(vec![Value::int(1)]);
    for _ in 0..40 {
        v = Value::list(vec![v.clone(), v]);
    }
    let mut keys = Keys::new();
    let k = keys.key(&v, &types, u64::MAX).unwrap();
    assert!(k.units < 200, "{}", k.units);
    // A walk past the units allowed stops.
    let big = Value::list((0..2000).map(Value::int).collect());
    assert!(Keys::new().key(&big, &types, 100).is_none());
    assert!(Keys::new().key(&big, &types, 2001).is_some());
}

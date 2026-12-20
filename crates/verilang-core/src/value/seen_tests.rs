use super::Seen;
use crate::num::{Int, Rat};
use crate::value::Value;

fn list(n: i64) -> Value {
    Value::list((0..n).map(|i| Value::Number(Rat::from(i))).collect())
}

#[test]
fn a_hit_is_the_same_allocation_only() {
    let mut seen: Seen<u32> = Seen::new(4);
    let a = list(20);
    let b = list(20);
    seen.insert(&a, 1);
    assert_eq!(seen.get(&a), Some(&1));
    assert_eq!(seen.get(&a.clone()), Some(&1));
    // Equal, but another allocation.
    assert_eq!(seen.get(&b), None);
}

#[test]
fn a_dead_entry_never_hits_and_is_swept() {
    let mut seen: Seen<u32> = Seen::new(4);
    for _ in 0..100 {
        let a = list(20);
        assert_eq!(seen.get(&a), None);
        seen.insert(&a, 1);
        assert_eq!(seen.get(&a), Some(&1));
    }
    // Every value but none is dead: an insertion keeps one entry at most.
    assert!(seen.len() <= 1);
    seen.sweep();
    assert!(seen.is_empty());
}

#[test]
fn the_oldest_entry_goes_first() {
    let mut seen: Seen<usize> = Seen::new(2);
    let values: Vec<Value> = (0..3).map(|_| list(20)).collect();
    for (i, v) in values.iter().enumerate() {
        seen.insert(v, i);
    }
    assert_eq!(seen.get(&values[0]), None);
    assert_eq!(seen.get(&values[1]), Some(&1));
    assert_eq!(seen.get(&values[2]), Some(&2));
}

#[test]
fn numbers_by_their_limbs_and_sign() {
    let mut seen: Seen<u32> = Seen::new(4);
    let big = Int::from(7).pow(200);
    let n = Value::Number(Rat::from_int(big.clone()));
    let minus = Value::Number(Rat::from_int(big.neg()));
    seen.insert(&n, 1);
    assert_eq!(seen.get(&n.clone()), Some(&1));
    assert_eq!(seen.get(&minus), None);
    // A small number is held inline and never remembered.
    let small = Value::Number(Rat::from(5));
    seen.insert(&small, 2);
    assert_eq!(seen.get(&small), None);
    // Capacity 0 remembers nothing.
    let mut off: Seen<u32> = Seen::new(0);
    off.insert(&n, 1);
    assert_eq!(off.get(&n), None);
}

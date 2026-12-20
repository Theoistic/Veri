//! Step charges that follow the real work (implementation guide section
//! 6.5): reading one item of a collection, lookups in sets and maps, ranges
//! in closed form, products of a big and a small number, and `(a ^ b) mod m`.

use super::tests::{out, result};

fn steps(src: &str) -> u64 {
    let r = result(src);
    assert!(r.error.is_none(), "{src}: {:?}", r.error);
    r.steps_used
}

#[track_caller]
fn same(src: &str, expected: &str) {
    assert_eq!(out(src), expected, "\nprogram:\n{src}");
}

#[test]
fn one_item_costs_the_same_whatever_the_size() {
    // answer 1, call 1, range 3, position 1, library cost 1.
    assert_eq!(steps("answer get(1..100000, 5)"), 7);
    assert_eq!(steps("answer get(1..10, 5)"), 7);
    let small = steps("let xs = [1, 2, 3]\nanswer get(xs, 2) + first(xs) + last(xs) + length(xs)");
    let large = steps(
        "let xs = [1, 2, 3]\nlet ys = xs\nanswer get(xs, 2) + first(xs) + last(xs) + length(xs)",
    );
    // The second program only adds a `let` (2 steps).
    assert_eq!(large, small + 2);
    // The sums of differences fit easily in the default budget.
    same(
        "let xs = [i * i for i in 1..1000]\nanswer sum([get(xs, i) - get(xs, i - 1) for i in 2..1000])",
        "answer: 999999\nevidence: computed",
    );
    // length of a range is not its length in steps.
    same(
        "answer length(1..10^30)",
        "answer: 1000000000000000000000000000000\nevidence: computed",
    );
    // Text is walked: a longer text costs more.
    assert!(steps("answer length(\"abcdefghij\")") > steps("answer length(\"ab\")"));
}

#[test]
fn lookups_in_sets_and_maps_are_tree_searches() {
    // contains on a set of 50 000: 1 + 16 bits, not 50 001.
    let set = "let s = set(1..50000)\n";
    let base = steps(&format!("{set}answer 1"));
    // answer 1, contains 1 ... charged 1 + ceil(log2(50001)) = 17.
    let one = steps(&format!("{set}answer s contains 7"));
    assert_eq!(one - base, 1 + 1 + 17);
    same(
        "let s = set(1..50000)\nanswer count i in 1..2000 where s contains i",
        "answer: 2000\nevidence: computed",
    );
    let m = "let m = {1: \"a\", 2: \"b\", 3: \"c\"}\n";
    // get on a map of 3: 1 + 2 bits, and the key's node.
    let g = steps(&format!("{m}answer get(m, 2)"));
    let b = steps(&format!("{m}answer 1"));
    assert_eq!(g - b, 1 + 1 + 3);
    // A list is still walked item by item.
    assert_eq!(steps("check [1, 2, 3] contains 3"), 11);
}

#[test]
fn ranges_in_closed_form() {
    same(
        "answer sum(1..10^15)",
        "answer: 500000000000000500000000000000\nevidence: computed",
    );
    same(
        "answer max(1..10^12)",
        "answer: 1000000000000\nevidence: computed",
    );
    same("answer min(-5..10^12)", "answer: -5\nevidence: computed");
    same("answer sum(5..4)", "answer: 0\nevidence: computed");
    same(
        "answer [first(3..9), last(3..9), get(3..9, 2)]",
        "answer: [3, 9, 4]\nevidence: computed",
    );
    assert!(steps("answer sum(1..10^15)") < 20);
    // The same values as adding them one by one.
    assert_eq!(
        out("answer sum(-7..20)"),
        out("answer sum([i for i in -7..20])")
    );
    assert_eq!(
        out("answer max(-7..-3)"),
        out("answer max([i for i in -7..-3])")
    );
}

#[test]
fn a_big_number_times_a_small_one_is_linear() {
    // 3000! has 9131 digits; its 3000 products by a small number are each
    // charged by the size of the big one.
    let s = steps("answer factorial(3000) mod 1000000007");
    assert!(s < 30_000, "{s}");
    same(
        "answer factorial(3000) mod 1000000007",
        "answer: 341406877\nevidence: computed",
    );
    assert!(steps("answer factorial(20000) mod 1000000007") < 1_000_000);
    assert!(steps("answer binomial(50000, 25000) mod 1000000007") < 1_000_000);
    assert!(steps("answer product(1..2000) mod 1000000007") < 20_000);
    same(
        "answer binomial(60, 30)",
        "answer: 118264581564861424\nevidence: computed",
    );
    // A 50 000 digit product of two equal sizes is still quadratic.
    let big = steps("let a = 10^49999 + 7\nlet b = 10^49999 + 3\nanswer (a * b) mod 1000000007");
    assert!(big > 100_000, "{big}");
}

#[test]
fn a_power_mod_m_by_modular_exponentiation() {
    same("answer (3^1000000) mod 7", "answer: 4\nevidence: computed");
    assert!(steps("answer (3^1000000) mod 7") < 100);
    // The same value as the power computed first, then mod: floored, so a
    // negative base gives a remainder of the sign of m.
    for (a, b, m) in [
        ("7", "222", "10"),
        ("2", "100", "13"),
        ("-3", "5", "7"),
        ("-2", "7", "5"),
        ("-2", "8", "5"),
        ("0", "0", "5"),
        ("0", "3", "5"),
        ("5", "0", "1"),
        ("123456789", "37", "1000000000000000000000007"),
        ("-99", "13", "18446744073709551629"),
    ] {
        let direct = out(&format!("let p = {a}^{b}\nanswer p mod {m}"));
        let fast = out(&format!("answer ({a}^{b}) mod {m}"));
        assert_eq!(fast, direct, "({a}^{b}) mod {m}");
    }
    same("answer 7^222 mod 10", "answer: 9\nevidence: computed");
    // Anything else is the power, then mod, as before.
    same("answer (2^(-1)) mod 1", "answer: 0.5\nevidence: computed");
    same("answer (2^3) mod 2.5", "answer: 0.5\nevidence: computed");
    same("answer (2^3) mod (-3)", "answer: -1\nevidence: computed");
    assert!(out("answer (2^3) mod 0").contains("division by zero"));
}

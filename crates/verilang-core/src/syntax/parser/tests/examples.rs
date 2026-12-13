//! Every example program of language-design.md and grammar.md, which must
//! parse. The round-trip tests print them too.

use super::{sx, tree};

/// The example programs, by the corpus case names of grammar.md section 6.
pub(super) const EXAMPLES: &[(&str, &str)] = &[
    (
        "counting-letters",
        "answer count c in \"strawberry\" where c = \"r\"\n",
    ),
    (
        "following-the-money",
        "let paid = 3 * (10 - 1)  -- what the guests are out
let hotel = 30 - 5  -- what the hotel kept
let bellboy = 2
let returned = 3 * 1

check paid = hotel + bellboy  -- where the 27 went
check paid + returned = 30  -- the original 30, fully accounted for
check paid + bellboy = 30  -- the sum the puzzle invites
answer paid - hotel - bellboy  -- money unaccounted for
",
    ),
    ("solving-for-x-linear", "answer solve 3 * x + 7 = 22 for x\n"),
    (
        "solving-for-x-quadratic",
        "answer solve x^2 - 5 * x + 6 = 0 for x\n",
    ),
    (
        "solving-for-x-square-root",
        "answer solve sqrt(x + 3) = x - 3 for x\n",
    ),
    (
        "solving-for-x-symbols",
        "symbol a, b, c\nanswer solve a * x + b = c for x\n",
    ),
    (
        "estimate-quintic",
        "answer estimate x^5 - x - 1 = 0 for x in -10..10\n",
    ),
    (
        "estimate-sine",
        "answer estimate sin(x) = 1 / 2 for x in 0..6\n",
    ),
    ("estimate-square-root", "answer estimate sqrt(2)\n"),
    (
        "rate-of-change",
        "let slope = differentiate x * (10 - x) for x
check (slope with x = 4) > 0  -- still rising before
check (slope with x = 6) < 0  -- falling after
answer solve slope = 0 for x
",
    ),
    (
        "logic-puzzle",
        "type Pet is cat or dog or fish

answer find ana, ben, cy in Pet
  where distinct(ana, ben, cy)
    and ana != cat
    and ben != dog
    and ben != cat
    and cy != fish
",
    ),
    (
        "send-more-money",
        "answer find s, e, n, d, m, o, r, y in 0..9
  where distinct(s, e, n, d, m, o, r, y)
    and s != 0
    and m != 0
    and 1000 * s + 100 * e + 10 * n + d + 1000 * m + 100 * o + 10 * r + e = 10000 * m + 1000 * o + 100 * n + 10 * e + y
",
    ),
    (
        "stepping-through-rounds",
        "answer repeat s from 5 for round in 1..10: 2 * s - 3\n",
    ),
    (
        "sequence-of-moves",
        "answer search s from (a: 0, b: 0) until s.b = 4: [
  (a: 3, b: s.b),  -- fill the small jug
  (a: s.a, b: 5),  -- fill the large jug
  (a: 0, b: s.b),  -- empty the small jug
  (a: s.a, b: 0),  -- empty the large jug
  (a: s.a - min(s.a, 5 - s.b), b: s.b + min(s.a, 5 - s.b)),  -- pour small into large
  (a: s.a + min(s.b, 3 - s.a), b: s.b - min(s.b, 3 - s.a))  -- pour large into small
]
",
    ),
    (
        "cheapest-sequence",
        "answer search s from (n: 1, cost: 0) until s.n = 21 lowest s.cost: [
  (n: s.n + 1, cost: s.cost + 1),
  (n: 2 * s.n, cost: s.cost + 3)
]
",
    ),
    (
        "highest-product",
        "answer find x, y in 1..19 where x + y = 20 highest x * y\n",
    ),
    (
        "chain-of-tool-calls",
        "let items = [\"bolt\", \"nut\", \"washer\"]
let value = sum([price(i) * stock(i) for i in items])
answer value
",
    ),
    (
        "every-case",
        "check all n in 1..1000: (n * n + n) mod 2 = 0\n",
    ),
    (
        "every-number",
        "prove all n in Nat: (n * n + n) mod 2 = 0\n",
    ),
    (
        "prove-induction",
        "prove all n in Nat: sum([i for i in 1..n]) = n * (n + 1) / 2\n",
    ),
    (
        "prove-polynomial-identity",
        "prove all a, b in Number: (a + b)^2 = a^2 + 2 * a * b + b^2\n",
    ),
    ("prove-refuted", "prove all n in Nat: 2^n > n^2\n"),
    (
        "prove-unknown",
        "prove all n in Nat: is_prime(n * n + n + 41)\n",
    ),
    (
        "prove-odd-square",
        "prove all n in Int: n mod 2 = 1 implies n * n mod 2 = 1\n",
    ),
    (
        "prove-odd-sum",
        "prove all a, b in Int: a mod 2 = 1 and b mod 2 = 1 implies (a + b) mod 2 = 0\n",
    ),
    ("prove-square-at-least", "prove all n in Nat: n^2 >= n\n"),
    ("unknown-name", "let paid = 3 * 9\nanswer 30 - paied\n"),
    (
        "tool-declarations",
        "tool price(item: Text) gives Number  -- current unit price
tool lookup(query: Text) gives List of Text  -- passages matching the query
answer price(\"bolt\")
",
    ),
    (
        "quantities",
        "let distance = 120 km\nlet time = 1.5 h\nanswer distance / time\n",
    ),
    (
        "own-units",
        "unit apple or apples\nunit dozen = 12 apples\nanswer 3 dozen + 5 apples in apples\n",
    ),
    (
        "dates-and-times",
        "let start = date(2026, 12, 11)\nlet due = start + 45 days\nanswer weekday(due)\n",
    ),
    (
        "counting-stairs",
        "define ways(n: Nat) gives Nat
  when n is 0: 1
  when n is 1: 1
  otherwise: ways(n - 1) + ways(n - 2)

answer ways(50)
",
    ),
];

#[test]
fn every_example_parses() {
    for (name, source) in EXAMPLES {
        let p = tree(source);
        assert!(!p.statements.is_empty(), "{name}");
    }
}

#[test]
fn some_examples_in_full() {
    assert_eq!(
        sx(EXAMPLES[10].1),
        "(type Pet cat dog fish)\n(answer (find (ana ben cy in Pet) (and (and (and (and (call distinct ana ben cy) (chain ana != cat)) (chain ben != dog)) (chain ben != cat)) (chain cy != fish))))"
    );
    assert_eq!(
        sx(EXAMPLES[15].1),
        "(answer (find (x y in (.. 1 19)) (chain (+ x y) = 20) highest (* x y)))"
    );
    assert_eq!(
        sx(EXAMPLES[16].1),
        "(let items [\"bolt\" \"nut\" \"washer\"])\n(let value (call sum (build (* (call price i) (call stock i)) (i in items))))\n(answer value)"
    );
    assert_eq!(
        sx(EXAMPLES[24].1),
        "(prove (all (a b in Int) (implies (and (chain (mod a 2) = 1) (chain (mod b 2) = 1)) (chain (mod (+ a b) 2) = 0))))"
    );
    assert_eq!(
        sx(EXAMPLES[9].1),
        "(let slope (differentiate (* x (- 10 x)) x))\n(check (chain (with slope x 4) > 0))\n(check (chain (with slope x 6) < 0))\n(answer (solve [(chain slope = 0)] [x]))"
    );
}

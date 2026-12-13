//! Corpus cases of milestone 1, copied as text from `corpus/core`,
//! `corpus/quantities` and `corpus/errors` (this crate's tests read no
//! files). Each is the program, its expected output, and the step limit of
//! its setup file when it has one.

use super::tests::{TestTool, out_with};
use crate::budget::Limits;
use crate::value::Value;

/// (name, program, expected, step limit from the setup, if any).
const CASES: &[(&str, &str, &str, Option<u64>)] = &[
    (
        "following-the-money",
        "let paid = 3 * (10 - 1)  -- what the guests are out\nlet hotel = 30 - 5  -- what the hotel kept\nlet bellboy = 2\nlet returned = 3 * 1\n\ncheck paid = hotel + bellboy  -- where the 27 went\ncheck paid + returned = 30  -- the original 30, fully accounted for\ncheck paid + bellboy = 30  -- the sum the puzzle invites\nanswer paid - hotel - bellboy  -- money unaccounted for\n",
        "check 1: true    27 = 27\ncheck 2: true    30 = 30\ncheck 3: false   29 = 30\nanswer: 0\nevidence: computed",
        None,
    ),
    (
        "counting-stairs",
        "define ways(n: Nat) gives Nat\n  when n is 0: 1\n  when n is 1: 1\n  otherwise: ways(n - 1) + ways(n - 2)\n\nanswer ways(50)\n",
        "answer: 20365011074\nevidence: computed",
        None,
    ),
    (
        "define-remembered-results",
        "define fib(n: Nat) gives Nat\n  when n is 0: 0\n  when n is 1: 1\n  otherwise: fib(n - 1) + fib(n - 2)\n\nanswer fib(100)\n",
        "answer: 354224848179261915075\nevidence: computed",
        None,
    ),
    (
        "stepping-through-rounds",
        "answer repeat s from 5 for round in 1..10: 2 * s - 3\n",
        "answer: 2051\nevidence: computed",
        None,
    ),
    (
        "check-chain-stops-in-middle",
        "check 1 < 5 < 3 < 10\n",
        "check 1: false   1 < 5 < 3\nevidence: computed",
        None,
    ),
    (
        "check-chain-stops-at-first",
        "let n = 7\ncheck 3 < 2 < n\n",
        "check 1: false   3 < 2\nevidence: computed",
        None,
    ),
    (
        "check-chain-equal",
        "check 2 + 2 = 4 = 2 * 2\n",
        "check 1: true    4 = 4 = 4\nevidence: computed",
        None,
    ),
    (
        "check-contains-cut",
        "check [n for n in 1..105] contains 3\n",
        "check 1: true    [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, ... 5 more] contains 3\nevidence: computed",
        None,
    ),
    (
        "check-contains-map-key",
        "check {\"bolt\": 4} contains \"nut\"\n",
        "check 1: false   {\"bolt\": 4} contains \"nut\"\nevidence: computed",
        None,
    ),
    (
        "check-detail-fraction",
        "check 1 / 3 < 0.5\n",
        "check 1: true    1/3 < 0.5\nevidence: computed",
        None,
    ),
    (
        "check-name-no-detail",
        "let ok = 1 < 2\ncheck ok\n",
        "check 1: true\nevidence: computed",
        None,
    ),
    (
        "check-not-contains-no-detail",
        "check not [1] contains 2\n",
        "check 1: true\nevidence: computed",
        None,
    ),
    (
        "check-numbering",
        "let x = 4\ncheck x > 3\ncheck x < 3\ncheck x * x = 16\nanswer x\n",
        "check 1: true    4 > 3\ncheck 2: false   4 < 3\ncheck 3: true    16 = 16\nanswer: 4\nevidence: computed",
        None,
    ),
    (
        "decimal-exact-sum",
        "check 0.1 + 0.2 = 0.3\nanswer 0.1 + 0.2\n",
        "check 1: true    0.3 = 0.3\nanswer: 0.3\nevidence: computed",
        None,
    ),
    (
        "div-mod-floor",
        "check -7 div 2 = -4\ncheck -7 mod 2 = 1\ncheck 7 div -2 = -4\ncheck 7 mod -2 = -1\n",
        "check 1: true    -4 = -4\ncheck 2: true    1 = 1\ncheck 3: true    -4 = -4\ncheck 4: true    -1 = -1\nevidence: computed",
        None,
    ),
    (
        "fraction-large",
        "answer 2^70 / 3\n",
        "answer: 1180591620717411303424/3\nevidence: computed",
        None,
    ),
    (
        "if-nested",
        "let n = 15\nanswer if n mod 15 = 0 then \"fizzbuzz\" else if n mod 3 = 0 then \"fizz\" else \"other\"\n",
        "answer: \"fizzbuzz\"\nevidence: computed",
        None,
    ),
    (
        "list-long-is-cut",
        "answer [n for n in 1..105]\n",
        "answer: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, ... 5 more]\nevidence: computed",
        None,
    ),
    (
        "map-printing-order",
        "answer {\"nut\": 10, \"bolt\": 4}\n",
        "answer: {\"bolt\": 4, \"nut\": 10}\nevidence: computed",
        None,
    ),
    (
        "power-right-associative",
        "answer 2^3^2\n",
        "answer: 512\nevidence: computed",
        None,
    ),
    (
        "range-contains",
        "check 1..10 contains 3\ncheck 1..10 contains 2.5\n",
        "check 1: true    1..10 contains 3\ncheck 2: false   1..10 contains 2.5\nevidence: computed",
        None,
    ),
    (
        "record-nested",
        "answer (p: (x: 1, y: 2), ok: true)\n",
        "answer: (p: (x: 1, y: 2), ok: true)\nevidence: computed",
        None,
    ),
    (
        "named-value",
        "type Pet is cat or dog or fish\n\nanswer dog\n",
        "answer: dog\nevidence: computed",
        None,
    ),
    (
        "quantities-speed",
        "let distance = 120 km\nlet time = 1.5 h\nanswer distance / time\n",
        "answer: 80 km/h\nevidence: computed",
        None,
    ),
    (
        "quantities-dozen",
        "unit apple or apples\nunit dozen = 12 apples\nanswer 3 dozen + 5 apples in apples\n",
        "answer: 41 apples\nevidence: computed",
        None,
    ),
    (
        "division-by-zero",
        "answer 1 / 0\n",
        "error at line 1, column 10\n  division by zero",
        None,
    ),
    (
        "division-by-zero-power",
        "answer 0^-1\n",
        "error at line 1, column 9\n  division by zero",
        None,
    ),
    (
        "no-exact-root",
        "answer 2^(1 / 5)\n",
        "error at line 1, column 9\n  2^(1 / 5) has no exact value\n  use: estimate 2^(1 / 5)",
        None,
    ),
    (
        "number-too-large-power",
        "answer 2^2^40\n",
        "error at line 1, column 9\n  result would have more than 100000 digits",
        None,
    ),
    (
        "kind-mismatch",
        "answer 3 km + 2 kg\n",
        "error at line 1, column 13\n  cannot combine Length and Mass",
        None,
    ),
    (
        "out-of-steps",
        "define up(n: Int) gives Int = up(n + 1)\n\nanswer up(0)\n",
        "error\n  step budget used up after 100 steps",
        Some(100),
    ),
    (
        "out-of-steps-repeat",
        "answer repeat s from 0 until s < 0: s + 1\n",
        "error\n  step budget used up after 95 steps in repeat, round 13",
        Some(95),
    ),
    (
        "not-a-whole-number-parameter",
        "define f(n: Nat) gives Nat = n\n\nanswer f(1.5)\n",
        "error at line 3, column 8\n  f needs a whole number, found 1.5",
        None,
    ),
];

#[test]
fn corpus_cases() {
    let mut failures = Vec::new();
    for (name, src, expected, steps) in CASES {
        let limits = Limits {
            steps: steps.unwrap_or(Limits::DEFAULT.steps),
            ..Limits::DEFAULT
        };
        let got = out_with(src, limits, &[]);
        if got != *expected {
            failures.push(format!("{name}:\n{got}\n-- expected\n{expected}"));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n\n"));
}

fn price(key: &str) -> Result<Value, String> {
    let n = match key {
        "\"bolt\"" => "2.5",
        "\"nut\"" => "0.25",
        "\"washer\"" => "0.5",
        other => return Err(format!("no result given for {other}")),
    };
    crate::num::Rat::parse_literal(n, 100)
        .map(Value::Number)
        .map_err(|e| e.to_string())
}

#[test]
fn corpus_tool_cases() {
    let tool = TestTool {
        signature: "price(item: Text) gives Number",
        answer: price,
    };
    let cases: &[(&str, &str)] = &[
        (
            "check price(\"bolt\") = 2.5\n",
            "check 1: true    2.5 = 2.5\nevidence: observed, from price (1 call)",
        ),
        (
            "define cost(item: Text) gives Number = 2 * price(item)\n\nanswer cost(\"bolt\") + cost(\"bolt\")\n",
            "answer: 10\nevidence: observed, from price (2 calls)",
        ),
        (
            "answer price(\"screw\")\n",
            "error at line 1, column 8\n  tool price failed: no result given for \"screw\"",
        ),
    ];
    for (src, expected) in cases {
        let got = out_with(src, Limits::DEFAULT, std::slice::from_ref(&tool));
        assert_eq!(&got, expected, "\nprogram:\n{src}");
    }
}

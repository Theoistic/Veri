//! Whether two values are one value where their stored forms differ and a
//! constant with no canonical form is involved (`eval/same.rs`): each
//! operation whose result depends on it, decided different (output as
//! before), decided the same, and undecided.

use super::tests::{out, result};

/// `pi` and `2 * pi` are decided different, `pi` and `sqrt(pi)^2` the same,
/// `pi` and `sqrt(pi^2)` not at all.
fn cases() -> Vec<(&'static str, &'static str)> {
    vec![
        // unique
        ("answer unique([pi, 2 * pi, 3])", "answer: [pi, 2 * pi, 3]"),
        (
            "answer unique([sqrt(pi)^2, pi, 3])",
            "answer: [sqrt(pi)^2, 3]",
        ),
        (
            "answer unique([pi, sqrt(pi^2)])",
            "error at line 1, column 8\n  cannot decide whether pi = sqrt(pi^2)",
        ),
        (
            "answer unique([0, sqrt(pi^2) - pi])",
            "error at line 1, column 8\n  cannot decide whether 0 = sqrt(pi^2) - pi",
        ),
        // tally
        (
            "answer tally([pi, 2 * pi, pi])",
            "answer: {2 * pi: 1, pi: 2}",
        ),
        (
            "answer tally([sqrt(pi)^2, pi, 3])",
            "answer: {3: 1, sqrt(pi)^2: 2}",
        ),
        (
            "answer tally([pi, sqrt(pi^2)])",
            "error at line 1, column 8\n  cannot decide whether pi = sqrt(pi^2)",
        ),
        // set, and the size of a set
        (
            "answer set([2 * pi, pi, 3])",
            "answer: set([3, 2 * pi, pi])",
        ),
        ("answer length(set([pi, sqrt(pi)^2]))", "answer: 1"),
        (
            "answer set([pi, sqrt(pi^2)])",
            "error at line 1, column 8\n  cannot decide whether pi = sqrt(pi^2)",
        ),
        // distinct, both forms
        ("answer distinct(pi, 2 * pi)", "answer: true"),
        ("answer distinct([pi, sqrt(pi)^2])", "answer: false"),
        ("answer distinct(pi, sqrt(pi^2))", "answer: unknown"),
        (
            "answer distinct(pi, sqrt(pi)^2, sqrt(pi^2))",
            "answer: false",
        ),
        (
            "check distinct([pi, sqrt(pi^2)])",
            "check 1: unknown cannot decide whether distinct([pi, sqrt(pi^2)])",
        ),
        (
            "let d = distinct(pi, sqrt(pi^2))\nanswer d",
            "error at line 1, column 9\n  cannot decide whether pi = sqrt(pi^2)",
        ),
        // = and != on lists, records, sets, maps
        ("answer [pi, 2] = [2 * pi, 2]", "answer: false"),
        ("answer [pi, 1] = [sqrt(pi)^2, 1]", "answer: true"),
        ("answer [pi] = [sqrt(pi^2)]", "answer: unknown"),
        ("answer [pi] != [sqrt(pi^2)]", "answer: unknown"),
        ("answer [pi, 1] = [sqrt(pi^2), 2]", "answer: false"),
        ("answer (a: pi) = (a: sqrt(pi)^2)", "answer: true"),
        ("answer (a: pi) = (a: sqrt(pi^2))", "answer: unknown"),
        ("answer set([pi]) = set([2 * pi])", "answer: false"),
        ("answer set([pi]) = set([sqrt(pi)^2])", "answer: true"),
        ("answer set([pi]) = set([sqrt(pi^2)])", "answer: unknown"),
        ("answer {pi: 1} = {sqrt(pi)^2: 2}", "answer: false"),
        ("answer {pi: 1} = {sqrt(pi)^2: 1}", "answer: true"),
        ("answer {pi: 1} = {sqrt(pi^2): 1}", "answer: unknown"),
        // a map written out
        ("answer {pi: 1, 2 * pi: 2}", "answer: {2 * pi: 2, pi: 1}"),
        (
            "answer {pi: 1, sqrt(pi)^2: 2}",
            "error at line 1, column 16\n  a map needs different keys, found sqrt(pi)^2 twice",
        ),
        (
            "answer {pi: 1, sqrt(pi^2): 2}",
            "error at line 1, column 16\n  cannot decide whether pi = sqrt(pi^2)",
        ),
        // contains
        ("answer set([pi, 1]) contains 2 * pi", "answer: false"),
        ("answer [exp(1) * exp(1)] contains exp(1)^2", "answer: true"),
        ("answer {pi: 1} contains sqrt(pi^2)", "answer: unknown"),
        ("answer 1..3 contains sqrt(2) + sqrt(3)", "answer: false"),
        (
            "answer 1..3 contains sqrt(5 + 2 * sqrt(6)) - sqrt(2) - sqrt(3) + 1",
            "answer: unknown",
        ),
        // position and get
        ("answer position([pi, 2 * pi], 2 * pi)", "answer: 2"),
        ("answer position([3, sqrt(pi)^2, pi], pi)", "answer: 2"),
        (
            "answer position([pi, 2], sqrt(pi^2))",
            "error at line 1, column 8\n  cannot decide whether pi = sqrt(pi^2)",
        ),
        ("answer get({pi: 1, 2 * pi: 2}, 2 * pi)", "answer: 2"),
        ("answer get({pi: 7}, sqrt(pi)^2)", "answer: 7"),
        (
            "answer get({pi: 1}, sqrt(pi^2))",
            "error at line 1, column 8\n  cannot decide whether pi = sqrt(pi^2)",
        ),
        // union, intersection, difference
        (
            "answer union(set([pi]), set([2 * pi]))",
            "answer: set([2 * pi, pi])",
        ),
        (
            "answer union(set([pi]), set([sqrt(pi)^2]))",
            "answer: set([pi])",
        ),
        (
            "answer union(set([pi]), set([sqrt(pi^2)]))",
            "error at line 1, column 8\n  cannot decide whether pi = sqrt(pi^2)",
        ),
        (
            "answer intersection(set([pi, 1]), set([2 * pi, 1]))",
            "answer: set([1])",
        ),
        (
            "answer intersection(set([pi, 1]), set([sqrt(pi)^2, 2]))",
            "answer: set([pi])",
        ),
        (
            "answer intersection(set([pi, 1]), set([sqrt(pi^2), 1]))",
            "error at line 1, column 8\n  cannot decide whether pi = sqrt(pi^2)",
        ),
        (
            "answer difference(set([pi, 1]), set([2 * pi]))",
            "answer: set([1, pi])",
        ),
        (
            "answer difference(set([pi, 1]), set([sqrt(pi)^2]))",
            "answer: set([1])",
        ),
        (
            "answer difference(set([pi, 1]), set([sqrt(pi^2)]))",
            "error at line 1, column 8\n  cannot decide whether pi = sqrt(pi^2)",
        ),
        // graphs: nodes, and a truth value
        ("answer reachable([[pi, 2]], 2 * pi, 2)", "answer: false"),
        ("answer reachable([[pi, 2]], sqrt(pi)^2, 2)", "answer: true"),
        (
            "answer reachable([[pi, 2]], sqrt(pi^2), 2)",
            "answer: unknown",
        ),
        (
            "answer shortest_path([[pi, 2], [2, sqrt(pi)^2]], 2, pi)",
            "answer: [2, pi]",
        ),
        (
            "answer shortest_path([[pi, 2]], sqrt(pi^2), 2)",
            "error at line 1, column 8\n  cannot decide whether pi = sqrt(pi^2)",
        ),
        // quantities with a constant
        (
            "answer unique([pi * 2 m, pi * 200 cm, 3 m])",
            "answer: [pi * 2 m, 3 m]",
        ),
        ("answer [pi * 2 m] = [sqrt(pi)^2 * 200 cm]", "answer: true"),
        (
            "answer unique([pi * 2 m, sqrt(pi^2) * 2 m])",
            "error at line 1, column 8\n  cannot decide whether pi * 2 m = sqrt(pi^2) * 2 m",
        ),
        // constants apart by their bounds
        ("answer exp(1) = 3", "answer: false"),
        ("answer set([exp(1), 3])", "answer: set([3, exp(1)])"),
        ("answer pi = sqrt(pi^2)", "answer: unknown"),
        // when patterns
        (
            "define f(n: Formula) gives Number\n  when n is 0: 1\n  otherwise: 2\n\nanswer f(sqrt(pi)^2 - pi)",
            "answer: 1",
        ),
        (
            "define f(n: Formula) gives Number\n  when n is 0: 1\n  otherwise: 2\n\nanswer f(sqrt(pi^2) - pi)",
            "error at line 5, column 8\n  cannot decide whether sqrt(pi^2) - pi = 0",
        ),
        // conditions that must be decided
        (
            "answer find a, b in [pi, sqrt(pi^2)] where distinct(a, b)",
            "error at line 1, column 44\n  cannot decide whether distinct(a, b)\n  give the symbols values with: with",
        ),
        (
            "answer find a, b in [pi, sqrt(pi)^2] where distinct(a, b)",
            "answer: no solutions",
        ),
        (
            "answer find a, b in [pi * 2 m, sqrt(pi^2) * 2 m] where distinct(a, b)",
            "error at line 1, column 56\n  cannot decide whether distinct(a, b)\n  give the symbols values with: with",
        ),
        (
            "answer find a, b in [sqrt(2) + sqrt(3), sqrt(5 + 2 * sqrt(6))] where a != b",
            "error at line 1, column 72\n  cannot decide whether a != b\n  give the symbols values with: with",
        ),
        (
            "let v = sqrt(2) + sqrt(3)\nanswer find a in [sqrt(3) + sqrt(2), 1] where a = v",
            "answer: 1 solution\n  a = sqrt(3) + sqrt(2)",
        ),
        // formulas with a symbol: a canonical form stays on its stored form;
        // `sin(x) * cos(x)` and `cos(x) * sin(x)` are decided the same,
        // `sin(x)` and `x` different at a point, `sin(x)^2 + cos(x)^2` and
        // `1` not at all
        (
            "symbol x, y\nanswer unique([x, y, x^2, 2 * x])",
            "answer: [x, y, x^2, 2 * x]",
        ),
        ("symbol x\nanswer [x] = [2 * x]", "answer: false"),
        (
            "symbol x\nanswer [1] = [(x + 1)^2 - x^2 - 2 * x]",
            "answer: true",
        ),
        (
            "symbol x\nanswer [sin(x) * cos(x)] = [cos(x) * sin(x)]",
            "answer: true",
        ),
        ("symbol x\nanswer [x] = [sin(x)]", "answer: false"),
        (
            "symbol x\nanswer [sin(x)^2 + cos(x)^2] = [1]",
            "answer: unknown",
        ),
        (
            "symbol x\nanswer distinct(sin(x), sin(x) + 0)",
            "answer: false",
        ),
        (
            "symbol x\nanswer distinct(sin(x)^2 + cos(x)^2, 1)",
            "answer: unknown",
        ),
        ("symbol x\nanswer distinct(x, 2 * x)", "answer: true"),
        (
            "symbol x\nanswer unique([sin(x) * cos(x), cos(x) * sin(x)])",
            "answer: [sin(x) * cos(x)]",
        ),
        (
            "symbol x\nanswer unique([1, (x + 1)^2 - x^2 - 2 * x])",
            "answer: [1]",
        ),
        (
            "symbol x\nanswer unique([sin(x)^2 + cos(x)^2, 1])",
            "error at line 2, column 8\n  cannot decide whether sin(x)^2 + cos(x)^2 = 1\n  give the symbols values with: with",
        ),
        (
            "symbol x\nanswer length(set([exp(x) * exp(x), exp(x)^2]))",
            "answer: 1",
        ),
        (
            "symbol x\nanswer set([x, sin(x)])",
            "answer: set([sin(x), x])",
        ),
        (
            "symbol x\nanswer set([sin(x)^2 + cos(x)^2, 1])",
            "error at line 2, column 8\n  cannot decide whether sin(x)^2 + cos(x)^2 = 1\n  give the symbols values with: with",
        ),
        (
            "symbol x\nanswer {x: 1, 2 * x: 2}",
            "answer: {2 * x: 2, x: 1}",
        ),
        (
            "symbol x\nanswer {sin(x) * 2: 1, 2 * sin(x): 2}",
            "error at line 2, column 24\n  a map needs different keys, found 2 * sin(x) twice",
        ),
        (
            "symbol x\nanswer {sin(x): 1, cos(x): 2}",
            "error at line 2, column 20\n  cannot decide whether sin(x) = cos(x)\n  give the symbols values with: with",
        ),
        ("symbol x\nanswer position([x, 2 * x], 2 * x)", "answer: 2"),
        (
            "symbol x\nanswer position([sin(x) * 2, x], 2 * sin(x))",
            "answer: 1",
        ),
        (
            "symbol x\nanswer position([x, sin(x)], sin(x) + 0)",
            "answer: 2",
        ),
        (
            "symbol x\nanswer position([sin(x)^2 + cos(x)^2, 2], 1)",
            "error at line 2, column 8\n  cannot decide whether sin(x)^2 + cos(x)^2 = 1\n  give the symbols values with: with",
        ),
        ("symbol x\nanswer [x, 2 * x] contains x^2", "answer: false"),
        (
            "symbol x\nanswer [exp(x) * exp(x)] contains exp(x)^2",
            "answer: true",
        ),
        ("symbol x\nanswer [x] contains sin(x)", "answer: false"),
        (
            "symbol x\nanswer [sin(x)^2 + cos(x)^2] contains 1",
            "answer: unknown",
        ),
        (
            "symbol x\nanswer union(set([x]), set([2 * x]))",
            "answer: set([2 * x, x])",
        ),
        (
            "symbol x\nanswer union(set([sin(x) * 2]), set([2 * sin(x)]))",
            "answer: set([sin(x) * 2])",
        ),
        (
            "symbol x\nanswer union(set([x]), set([sin(x)]))",
            "answer: set([sin(x), x])",
        ),
        (
            "symbol x\nanswer union(set([sin(x)^2 + cos(x)^2]), set([1]))",
            "error at line 2, column 8\n  cannot decide whether sin(x)^2 + cos(x)^2 = 1\n  give the symbols values with: with",
        ),
        (
            "symbol x\nanswer find a, b in [x, 2 * x] where distinct(a, b)",
            "answer: 2 solutions",
        ),
        (
            "symbol x\nanswer find a, b in [sin(x) * 2, 2 * sin(x)] where distinct(a, b)",
            "answer: no solutions",
        ),
        (
            "symbol x\nanswer find a, b in [x, sin(x)] where distinct(a, b)",
            "answer: 2 solutions",
        ),
        (
            "symbol x\nanswer find a, b in [sin(x)^2 + cos(x)^2, 1] where distinct(a, b)",
            "error at line 2, column 52\n  cannot decide whether distinct(a, b)\n  give the symbols values with: with",
        ),
        // a tested `distinct` keeps a mixed radical as it is
        (
            "answer count a, b in [sqrt(2) + sqrt(5), 3] where distinct(a, b)",
            "answer: 2",
        ),
        // a constant that cannot be ordered has no exact value; `pi` is no
        // symbol to give a value
        (
            "answer sqrt(pi^2) < pi",
            "error at line 1, column 19\n  sqrt(pi^2) has no exact value\n  use: estimate sqrt(pi^2)",
        ),
        // an order of a list of numbers with a mixed radical
        (
            "answer sort([4, sqrt(2) + sqrt(3)])",
            "error at line 1, column 8\n  [4, sqrt(2) + sqrt(3)] has no exact value\n  use: estimate [4, sqrt(2) + sqrt(3)]",
        ),
    ]
}

#[test]
fn each_operation_in_three_situations() {
    let mut wrong = Vec::new();
    for (src, want) in cases() {
        let got = out(src);
        if !(got == want || got.starts_with(&format!("{want}\n"))) {
            wrong.push(format!("{src}\n--- got ---\n{got}\n--- want ---\n{want}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// Values that hold no such constant cost what they cost before: the
/// numbers here are those of the build before this change.
#[test]
fn plain_values_cost_what_they_did() {
    for (src, steps) in [
        ("answer unique([1, 2, 2, 3])", 15),
        ("answer [1, 2] = [1, 3]", 8),
        ("answer set([1, 2]) contains 3", 15),
        ("answer distinct(1, 2, 1)", 6),
    ] {
        assert_eq!(result(src).steps_used, steps, "{src}");
    }
}

/// Items that differ in a plain part are never compared: the cost grows
/// with the items, not with their pairs.
#[test]
fn items_with_a_constant_cost_in_proportion() {
    let steps = |n: u32| {
        result(&format!(
            "answer length(unique([[i, sqrt(2) + sqrt(3)] for i in 1..{n}]))"
        ))
        .steps_used
    };
    let (small, large) = (steps(100), steps(1000));
    assert!(large < small * 12, "{small} then {large}");
}

/// Formulas with a symbol are bounded once each at the operation's points:
/// the cost grows with the items, not with their pairs.
#[test]
fn formulas_with_a_symbol_cost_in_proportion() {
    let steps = |n: u32| {
        result(&format!(
            "symbol x\nanswer length(unique([sqrt(x + i) for i in 1..{n}]))"
        ))
        .steps_used
    };
    let (small, large) = (steps(100), steps(1000));
    assert!(large < small * 12, "{small} then {large}");
}

/// Undecided pairs of growing size and nesting cost at most what the build
/// before the sameness work charged for the same program, plus their shares
/// (`same::SHARE`, 4,000 steps): for `=`, one share after `compare_eq`; for a
/// map of two such keys, what `=` costs on the pair (the old `compare_eq` and
/// one share), one share for bounding each key and one for the symbols. None
/// runs out of steps. The steps of that build were measured with `veri run`
/// on each program.
#[test]
fn undecided_pairs_stay_within_their_share() {
    let grow = |b: &str, depth: usize| {
        let mut a = format!("({b})");
        for n in 0..depth {
            a = format!("(({a})^{} / ({a})^{})", n + 3, n + 2);
        }
        a
    };
    // (base, depths, form, steps of the old build for the program, and for
    // `=` on the same pair).
    let before: &[(&str, usize, usize, &str, u64, u64)] = &[
        ("sqrt(pi) + 1", 1, 2, "eq", 1952, 1952),
        ("sqrt(pi) + 1", 1, 2, "map", 629, 1952),
        ("sqrt(pi) + 1", 2, 3, "eq", 123986, 123986),
        ("sqrt(pi) + 1", 2, 3, "map", 1867, 123986),
        ("sqrt(2) + sqrt(3)", 1, 2, "eq", 1657, 1657),
        ("sqrt(2) + sqrt(3)", 2, 3, "map", 6116, 8413),
        ("exp(1) + 1", 1, 2, "eq", 2930, 2930),
        ("exp(1) + 1", 2, 3, "map", 48476, 143273),
        ("2^(1/3) + 1", 1, 3, "eq", 99226, 99226),
        ("2^(1/3) + 1", 1, 3, "map", 24862, 99226),
        ("sin(x) + 1", 2, 3, "eq", 96572, 96572),
        ("sin(x) + 1", 1, 3, "map", 1457, 75389),
    ];
    let share = 4_000;
    for &(b, d1, d2, kind, old, old_eq) in before {
        let (x, y) = (grow(b, d1), grow(b, d2));
        let (src, bound) = if kind == "eq" {
            (format!("symbol x\nanswer {x} = {y}"), old + share + 60)
        } else {
            (
                format!("symbol x\nanswer length({{{x}: 1, {y}: 2}})"),
                old + old_eq + 4 * share + 60,
            )
        };
        let r = result(&src);
        let out_of_steps = r
            .error
            .as_ref()
            .is_some_and(|e| e.kind == crate::syntax::ErrorKind::OutOfSteps);
        assert!(
            !out_of_steps && r.steps_used <= bound,
            "{src}: {} steps, bound {bound}",
            r.steps_used
        );
    }
}

/// Every pair that `=` decides is decided alike by `distinct`, `=` on lists,
/// `unique` and the keys of a map, never left unknown. With no engine here,
/// `=` decides some of these pairs and not others; each operation must agree
/// with it on those it decides.
#[test]
fn collections_decide_as_equals_does() {
    let pairs = [
        ("sqrt(pi)^2 + 1 / 10^60", "sqrt(pi)^2 + 1 / 10^61"),
        ("2^(1/3)", "7"),
        ("pi", "sqrt(pi)^2"),
        ("exp(1) * exp(1)", "exp(1)^2"),
        ("sin(x)", "x + 5"),
        ("sin(x) * cos(x)", "cos(x) * sin(x)"),
        ("pi * 2 m", "3 * pi * 1 m"),
    ];
    let first = |src: &str| out(src).lines().next().unwrap_or_default().to_string();
    let mut decided = 0;
    for (a, b) in pairs {
        let head = "symbol x\n";
        let same = match first(&format!("{head}answer {a} = {b}")).as_str() {
            "answer: true" => true,
            "answer: false" => false,
            _ => continue,
        };
        decided += 1;
        let want = |t: bool| format!("answer: {t}");
        assert_eq!(
            first(&format!("{head}answer distinct({a}, {b})")),
            want(!same),
            "{a}, {b}"
        );
        assert_eq!(
            first(&format!("{head}answer [{a}] = [{b}]")),
            want(same),
            "[{a}] = [{b}]"
        );
        let n = if same { 1 } else { 2 };
        assert_eq!(
            first(&format!("{head}answer length(unique([{a}, {b}]))")),
            format!("answer: {n}"),
            "unique {a}, {b}"
        );
        let map = first(&format!("{head}answer length({{{a}: 1, {b}: 2}})"));
        if same {
            assert!(map.starts_with("error"), "{a}, {b}: {map}");
        } else {
            assert_eq!(map, "answer: 2", "map {a}, {b}");
        }
    }
    assert!(decided >= 5, "{decided} pairs decided");
    assert_eq!(
        first("answer length(unique([sqrt(pi)^2 + 1 / 10^i for i in 1..100]))"),
        "answer: 100"
    );
}

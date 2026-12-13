//! Tests of `search … lowest`: generated graphs against a simulation that
//! scans a plain list for the least (value, order found), and against the
//! independent fact that the best goal value is the least value among the
//! reachable goal states; step counts; the corpus cases.

use crate::search::bfs::tests::{Graph, out, out_steps, result_with, same, steps_of};
use crate::syntax::ErrorKind;
use crate::testkit::property;

/// What the reference ordered search gives.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// The path, by node.
    Path(Vec<usize>),
    /// No sequence, after this many states.
    None(usize),
    /// A move that lowers the value: (the next state's value, the value of
    /// the state it came from).
    Lowered(i64, i64),
}

/// The ordered search as the guide describes it, with a list scanned for its
/// least (value, order found) in place of an ordered map.
fn simulate(g: &Graph) -> Outcome {
    let n = g.next.len();
    let mut found: Vec<Option<usize>> = vec![None; n];
    let mut parent: Vec<Option<usize>> = vec![None; n];
    let mut order = 0usize;
    found[g.start] = Some(order);
    let mut queue: Vec<usize> = vec![g.start];
    while !queue.is_empty() {
        let mut best = 0;
        for i in 1..queue.len() {
            let (a, b) = (queue[i], queue[best]);
            if (g.value[a], found[a]) < (g.value[b], found[b]) {
                best = i;
            }
        }
        let u = queue.remove(best);
        if g.goal[u] {
            let mut path = vec![u];
            let mut at = u;
            while let Some(p) = parent[at] {
                path.push(p);
                at = p;
            }
            path.reverse();
            return Outcome::Path(path);
        }
        for &v in &g.next[u] {
            if g.value[v] < g.value[u] {
                return Outcome::Lowered(g.value[v], g.value[u]);
            }
            if found[v].is_none() {
                order += 1;
                found[v] = Some(order);
                parent[v] = Some(u);
                queue.push(v);
            }
        }
    }
    Outcome::None(found.iter().filter(|f| f.is_some()).count())
}

/// Checks one generated ordered search against the simulation, and when no
/// reachable move lowers the value, against the least reachable goal value.
fn check_lowest(src: &str, g: &Graph) -> Result<(), String> {
    let r = result_with(src, crate::budget::Limits::DEFAULT);
    let sim = simulate(g);
    let reach = g.reachable();
    let lowering = (0..g.next.len())
        .filter(|&u| reach[u])
        .any(|u| g.next[u].iter().any(|&v| g.value[v] < g.value[u]));
    if !lowering {
        // The independent fact: a value computed from the state alone is
        // least, over all sequences, at the least-valued reachable goal.
        let best = (0..g.next.len())
            .filter(|&v| reach[v] && g.goal[v])
            .map(|v| g.value[v])
            .min();
        match (&sim, best) {
            (Outcome::Path(p), Some(b)) => {
                if !g.valid_path(p) || g.value[*p.last().unwrap_or(&0)] != b {
                    return Err(format!("simulation not best for\n{src}"));
                }
            }
            (Outcome::None(k), None) => {
                if *k != reach.iter().filter(|&&x| x).count() {
                    return Err(format!("state count for\n{src}"));
                }
            }
            _ => return Err(format!("simulation disagrees with reachability\n{src}")),
        }
    }
    let got = crate::search::bfs::tests::render(src, &r);
    match sim {
        Outcome::Lowered(a, b) => {
            let ok = r.error.as_ref().is_some_and(|d| {
                d.kind == ErrorKind::InvalidArgument
                    && d.message
                        == format!(
                            "lowest needs a value that never goes down along a move, found {a} after {b}"
                        )
            });
            if ok {
                Ok(())
            } else {
                Err(format!(
                    "program:\n{src}\ngot:\n{got}\nexpected the error found {a} after {b}"
                ))
            }
        }
        Outcome::Path(p) => {
            let want = g.expected(Some(&p), 0, true);
            if got == want {
                Ok(())
            } else {
                Err(format!("program:\n{src}\ngot:\n{got}\nexpected:\n{want}"))
            }
        }
        Outcome::None(k) => {
            let want = g.expected(None, k, true);
            if got == want {
                Ok(())
            } else {
                Err(format!("program:\n{src}\ngot:\n{got}\nexpected:\n{want}"))
            }
        }
    }
}

/// States `(n: k, c: v)` with `k` below `n` and `v` from 0 to `cap`; each
/// move sets `n` to `(a * s.n + b) mod n` and adds `w` to `c`, kept within
/// 0 and `cap`. A negative `w` lowers the value.
#[test]
fn cheapest_matches_the_reference_on_record_graphs() {
    property("search lowest records", 0xC4EA9, 400, |rng| {
        let n = 1 + rng.below(6) as i64;
        let cap = rng.below(6) as i64;
        let k = rng.below(4) as usize;
        let lowering_allowed = rng.chance(1, 4);
        let mut moves: Vec<(i64, i64, i64)> = (0..k)
            .map(|_| {
                let w = if lowering_allowed {
                    rng.range_i64(-1, 3)
                } else {
                    rng.range_i64(0, 3)
                };
                (rng.below(n as u64) as i64, rng.below(n as u64) as i64, w)
            })
            .collect();
        if k > 0 && rng.chance(1, 3) {
            moves.push((1, 0, 0)); // a self-loop
        }
        if k > 0 && rng.chance(1, 3) {
            let m = moves[rng.index(moves.len())];
            moves.push(m); // a duplicate next state
        }
        // The value: `s.c`, or `s.c + s.n`, which moves often lower.
        let with_n = rng.chance(1, 4);
        let value_text = if with_n { "s.c + s.n" } else { "s.c" };
        let (goal_text, goal): (String, Box<dyn Fn(i64, i64) -> bool>) = match rng.below(3) {
            0 => {
                let g = rng.below(n as u64 + 1) as i64;
                (format!("s.n = {g}"), Box::new(move |x, _| x == g))
            }
            1 => {
                let m = 1 + rng.below(3) as i64;
                let r = rng.below(m as u64) as i64;
                (
                    format!("s.n mod {m} = {r}"),
                    Box::new(move |x, _| x % m == r),
                )
            }
            _ => {
                let t = rng.below(cap as u64 + 2) as i64;
                (format!("s.c >= {t}"), Box::new(move |_, c| c >= t))
            }
        };
        let items: Vec<String> = moves
            .iter()
            .map(|(a, b, w)| {
                let c = if *w < 0 {
                    format!("s.c - {}", -w)
                } else {
                    format!("s.c + {w}")
                };
                format!("(n: ({a} * s.n + {b}) mod {n}, c: max(min({c}, {cap}), 0))")
            })
            .collect();
        let moves_src = if items.is_empty() {
            "[t for t in [s] where false]".to_string()
        } else {
            format!("[{}]", items.join(", "))
        };
        let (sn, sc) = (rng.below(n as u64) as i64, rng.below(cap as u64 + 1) as i64);
        let src = format!(
            "answer search s from (n: {sn}, c: {sc}) until {goal_text} lowest {value_text}: {moves_src}"
        );
        let width = cap + 1;
        let node = |x: i64, c: i64| (x * width + c) as usize;
        let mut next = Vec::new();
        let mut goals = Vec::new();
        let mut print = Vec::new();
        let mut value = Vec::new();
        for x in 0..n {
            for c in 0..=cap {
                next.push(
                    moves
                        .iter()
                        .map(|(a, b, w)| node((a * x + b) % n, (c + w).clamp(0, cap)))
                        .collect(),
                );
                goals.push(goal(x, c));
                print.push(format!("(n: {x}, c: {c})"));
                value.push(if with_n { c + x } else { c });
            }
        }
        let graph = Graph {
            start: node(sn, sc),
            next,
            goal: goals,
            print,
            value,
        };
        check_lowest(&src, &graph)
    });
}

/// Equal values that print differently: states `k km` and `k000 m`, the
/// value `s` itself; `s in m` keeps the value, so the two prints tie and are
/// taken in the order found.
#[test]
fn cheapest_with_states_equal_by_value_printing_differently() {
    property("search lowest km and m", 0x1E55, 200, |rng| {
        let cap = rng.below(6) as i64;
        let k = rng.below(3) as usize;
        let steps: Vec<i64> = (0..k).map(|_| rng.range_i64(0, 2)).collect();
        let to_m_at = rng.below(k as u64 + 1) as usize;
        let g = rng.below(cap as u64 + 2) as i64;
        let above = rng.chance(1, 2);
        let goal_text = if above {
            format!("s >= {g} km")
        } else {
            format!("s = {g} km")
        };
        let mut items: Vec<String> = steps
            .iter()
            .map(|a| format!("min(s / 1 km + {a}, {cap}) * 1 km"))
            .collect();
        items.insert(to_m_at, "s in m".to_string());
        let start_k = rng.below(cap as u64 + 1) as i64;
        let start_m = rng.chance(1, 2);
        let start = if start_m {
            format!("{} m", start_k * 1000)
        } else {
            format!("{start_k} km")
        };
        let src = format!(
            "answer search s from {start} until {goal_text} lowest s: [{}]",
            items.join(", ")
        );
        let node = |kk: i64, m: bool| (kk * 2 + i64::from(m)) as usize;
        let mut next = Vec::new();
        let mut goals = Vec::new();
        let mut print = Vec::new();
        let mut value = Vec::new();
        for kk in 0..=cap {
            for m in [false, true] {
                let mut nx: Vec<usize> = steps
                    .iter()
                    .map(|a| node((kk + a).min(cap), false))
                    .collect();
                nx.insert(to_m_at, node(kk, true));
                next.push(nx);
                goals.push(if above { kk >= g } else { kk == g });
                print.push(if m {
                    format!("{} m", kk * 1000)
                } else {
                    format!("{kk} km")
                });
                value.push(kk);
            }
        }
        let graph = Graph {
            start: node(start_k, start_m),
            next,
            goal: goals,
            print,
            value,
        };
        check_lowest(&src, &graph)
    });
}

// -- Fixed cases ----------------------------------------------------------------

/// The cheapest sequence of the design document.
const CHEAPEST: &str = "answer search s from (n: 1, cost: 0) until s.n = 21 lowest s.cost: [
  (n: s.n + 1, cost: s.cost + 1),
  (n: 2 * s.n, cost: s.cost + 3)
]
";

#[test]
fn the_cheapest_sequence() {
    same(
        CHEAPEST,
        "answer: 7 moves\n  (n: 1, cost: 0) -> (n: 2, cost: 1) -> (n: 3, cost: 2) -> (n: 4, cost: 3) -> (n: 5, cost: 4) -> (n: 10, cost: 7) -> (n: 20, cost: 10) -> (n: 21, cost: 11)\nevidence: exhaustive, no sequence with a lower value exists",
    );
}

#[test]
fn the_cheapest_sequence_step_count() {
    // Which states are taken. Let S(c) be the numbers n with a state
    // (n: n, cost: c) reachable: S(c) = {m + 1 : m in S(c - 1)} together with
    // {2m : m in S(c - 3)}.
    //   S(0) {1}  S(1) {2}  S(2) {3}  S(3) {2, 4}  S(4) {3, 4, 5}
    //   S(5) {4, 5, 6}  S(6) {4..8}  S(7) {5..10}  S(8) {6..12}
    //   S(9) {7..14, 16}  S(10) {8..18, 20}
    // sizes 1+1+1+2+3+3+5+6+7+9+12 = 50. No state with n = 21 costs less
    // than 11, so all 50 are taken before any state of cost 11.
    //
    // The states of cost 11 are taken in the order found. Found first are
    // the doubles of S(8), while S(8) is expanded: 12, 14, …, 24 (7 states).
    // Then the `+ 1` of each S(10) state in its taken order. S(10) is found
    // first by the doubles of S(7) in S(7)'s order; S(7) starts with the
    // doubles of S(4), whose order is 4 (2 * 2), 3, 5; so S(7) starts 8, 6,
    // 10 and S(10) starts 16, 12, 20. Their `+ 1` gives 17 and 13 (new), then
    // 21. So (n: 21, cost: 11) is the 10th state of cost 11 taken, and 60
    // states are taken in all, 59 of them expanded.
    //
    // Before the first state: the statement 1, the search node 1, the start
    // record 1 + 1 + 1 = 3, its value `s.cost` 2 (field and name): 7.
    // Per state taken: 1 + the goal `s.n = 21` 4 = 5.
    // Per state expanded: the moves list 1 + two records of 1 + 4 + 4 (each
    // field such as `s.n + 1` or `2 * s.n` is 1 + 2 + 1) = 19, then the value
    // `s.cost` of each of the two next states, 2 each: 23.
    // Total 7 + 60 * 5 + 59 * 23 = 7 + 300 + 1357 = 1664.
    assert_eq!(steps_of(CHEAPEST), 1664);
}

#[test]
fn lowering_the_value_is_an_error() {
    same(
        "answer search s from 5 until s = 0 lowest s: [s - 1]\n",
        "error at line 1, column 8\n  lowest needs a value that never goes down along a move, found 4 after 5",
    );
}

#[test]
fn out_of_steps_in_the_ordered_search() {
    // `search n from 0 until n < 0 lowest n: [n + 1]`: 3 steps before the
    // first state's (statement, search, start), then the start's value `n`
    // (1). Each state then costs 1 (taken) + 3 (goal) + 4 (moves) + 1 (the
    // value of its one next state) = 9. With 25 steps: 4 + 9 * 2 = 22, the
    // third state's step (23), its goal runs out at 26.
    let src = "answer search n from 0 until n < 0 lowest n: [n + 1]";
    assert_eq!(
        out_steps(src, 25),
        "error\n  step budget used up after 25 steps in search, 3 states seen"
    );
}

/// (name, program, expected).
const CORPUS: &[(&str, &str, &str)] = &[
    (
        "search-lowest-no-sequence",
        "answer search s from 0 until s = 7 lowest s: [min(s + 2, 6)]\n",
        "answer: no sequence exists\nevidence: exhaustive, 4 states",
    ),
    (
        "search-lowest-not-fewest",
        "answer search s from (n: 1, c: 0) until s.n = 4 lowest s.c: [\n  (n: s.n + 1, c: s.c + 1),\n  (n: 2 * s.n, c: s.c + 5)\n]\n",
        "answer: 3 moves\n  (n: 1, c: 0) -> (n: 2, c: 1) -> (n: 3, c: 2) -> (n: 4, c: 3)\nevidence: exhaustive, no sequence with a lower value exists",
    ),
    (
        "search-lowest-start-is-goal",
        "answer search s from 3 until s > 2 lowest s: [s + 1]\n",
        "answer: 0 moves\n  3\nevidence: exhaustive, no sequence with a lower value exists",
    ),
    (
        "search-lowest-tie-first-found",
        "answer search s from (n: 0, c: 0) until s.n = 2 lowest s.c: [\n  (n: s.n + 1, c: s.c + 1),\n  (n: s.n + 2, c: s.c + 2)\n]\n",
        "answer: 1 move\n  (n: 0, c: 0) -> (n: 2, c: 2)\nevidence: exhaustive, no sequence with a lower value exists",
    ),
    (
        "search-lowest-value-goes-down",
        "answer search s from 5 until s = 0 lowest s: [s - 1]\n",
        "error at line 1, column 8\n  lowest needs a value that never goes down along a move, found 4 after 5",
    ),
];

#[test]
fn corpus_cases() {
    let mut failures = Vec::new();
    for (name, src, expected) in CORPUS {
        let got = out(src);
        if got != *expected {
            failures.push(format!("{name}:\ngot:\n{got}\nexpected:\n{expected}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

//! Tests of the plain `search`: the pipeline from text to result, a
//! textbook breadth-first search over the explicit graph as the reference on
//! generated graphs, step counts and the corpus cases.
//!
//! The helpers here are shared with the tests of `search … lowest`.

use crate::budget::Limits;
use crate::check::{Scope, check};
use crate::eval::{Layout, RunResult, run};
use crate::host::Host;
use crate::library::UnitRegistry;
use crate::syntax::parse;
use crate::testkit::{Rng, property};
use crate::value::{Value, search_layout};

// -- The pipeline -------------------------------------------------------------

/// The default limits with this step budget.
pub(in crate::search) fn limits_steps(n: u64) -> Limits {
    Limits {
        steps: n,
        ..Limits::DEFAULT
    }
}

/// Parses, checks and runs `src`; a reading or checking error panics.
pub(in crate::search) fn result_with(src: &str, limits: Limits) -> RunResult {
    let units = UnitRegistry::new();
    let program = match parse(src, &units.unit_names()) {
        Ok(p) => p,
        Err(d) => panic!("{src}\n{}", d.render(src)),
    };
    let scope = Scope::new(limits);
    let checked = match check(&program, src, &scope) {
        Ok(c) => c,
        Err(d) => panic!("{src}\n{}", d.render(src)),
    };
    let mut host = Host::new();
    run(&checked, &mut host, limits)
}

/// The result as the text form prints it (answer and evidence, or the error).
pub(in crate::search) fn render(src: &str, r: &RunResult) -> String {
    if let Some(d) = &r.error {
        return d.render(src);
    }
    let mut lines = Vec::new();
    for c in &r.checks {
        let line = match &c.detail {
            Some(d) => format!("check {}: {:<8}{d}", c.n, c.result.as_str()),
            None => format!("check {}: {}", c.n, c.result.as_str()),
        };
        lines.push(line);
    }
    let types = &r.types;
    match (r.layout, &r.answer) {
        (Layout::Unknown, _) => lines.push("answer: unknown".to_string()),
        (Layout::Search, Some(Value::List(items))) => {
            lines.push(format!("answer: {}", search_layout(items, types, true)));
        }
        (_, Some(v)) => lines.push(format!("answer: {}", v.answer_text(types))),
        (_, None) => {}
    }
    lines.push(format!("evidence: {}", r.evidence.line()));
    lines.join("\n")
}

/// `src` run with this step budget, rendered.
pub(in crate::search) fn out_steps(src: &str, steps: u64) -> String {
    render(src, &result_with(src, limits_steps(steps)))
}

/// `src` run with the default limits, rendered.
pub(in crate::search) fn out(src: &str) -> String {
    render(src, &result_with(src, Limits::DEFAULT))
}

/// The steps a run used; it must not fail.
pub(in crate::search) fn steps_of(src: &str) -> u64 {
    let r = result_with(src, Limits::DEFAULT);
    assert!(r.error.is_none(), "{}", render(src, &r));
    r.steps_used
}

#[track_caller]
pub(in crate::search) fn same(src: &str, expected: &str) {
    assert_eq!(out(src), expected, "\nprogram:\n{src}");
}

// -- The reference: an explicit graph ----------------------------------------

/// A finite graph written out: node `i` prints as `print[i]`, its next
/// states in move order are `next[i]`, `goal[i]` says whether it meets the
/// goal, and `value[i]` is the value after `lowest` (unused by the plain
/// search). Distinct nodes print differently.
pub(in crate::search) struct Graph {
    pub(in crate::search) start: usize,
    pub(in crate::search) next: Vec<Vec<usize>>,
    pub(in crate::search) goal: Vec<bool>,
    pub(in crate::search) print: Vec<String>,
    pub(in crate::search) value: Vec<i64>,
}

impl Graph {
    /// The nodes reachable from the start, by a plain depth-first walk.
    pub(in crate::search) fn reachable(&self) -> Vec<bool> {
        let mut seen = vec![false; self.next.len()];
        let mut stack = vec![self.start];
        seen[self.start] = true;
        while let Some(u) = stack.pop() {
            for &v in &self.next[u] {
                if !seen[v] {
                    seen[v] = true;
                    stack.push(v);
                }
            }
        }
        seen
    }

    /// The expected text of a search that found `path` (`lowest` chooses
    /// the evidence wording), or of no sequence after `states` states.
    pub(in crate::search) fn expected(
        &self,
        path: Option<&[usize]>,
        states: usize,
        lowest: bool,
    ) -> String {
        match path {
            Some(p) => {
                let moves = p.len() - 1;
                let count = if moves == 1 {
                    "1 move".to_string()
                } else {
                    format!("{moves} moves")
                };
                let shown: Vec<&str> = p.iter().map(|&i| self.print[i].as_str()).collect();
                let ev = if lowest {
                    "no sequence with a lower value exists"
                } else {
                    "no shorter sequence exists"
                };
                format!(
                    "answer: {count}\n  {}\nevidence: exhaustive, {ev}",
                    shown.join(" -> ")
                )
            }
            None => {
                let word = if states == 1 { "state" } else { "states" };
                format!("answer: no sequence exists\nevidence: exhaustive, {states} {word}")
            }
        }
    }

    /// Whether `path` starts at the start, follows moves and ends at a goal.
    pub(in crate::search) fn valid_path(&self, path: &[usize]) -> bool {
        path.first() == Some(&self.start)
            && path.last().is_some_and(|&g| self.goal[g])
            && path.windows(2).all(|w| self.next[w[0]].contains(&w[1]))
    }
}

/// The textbook answer of the plain search, computed without a frontier
/// queue: the distances by levels, then for each node the
/// lexicographically least sequence of move positions among its shortest
/// paths (built level by level from the parents' sequences), and among the
/// goals at the least distance the one with the least sequence. Breadth-first
/// search that takes next states in move order, keeps the first parent and
/// tests the goal when a state is taken finds exactly this path.
fn textbook_shortest(g: &Graph) -> Option<Vec<usize>> {
    let n = g.next.len();
    let mut dist: Vec<Option<usize>> = vec![None; n];
    dist[g.start] = Some(0);
    let mut level = vec![g.start];
    let mut levels = vec![level.clone()];
    while !level.is_empty() {
        let d = levels.len();
        let mut new = Vec::new();
        for &u in &level {
            for &v in &g.next[u] {
                if dist[v].is_none() {
                    dist[v] = Some(d);
                    new.push(v);
                }
            }
        }
        if !new.is_empty() {
            levels.push(new.clone());
        }
        level = new;
    }
    let mut best: Vec<Option<Vec<usize>>> = vec![None; n];
    best[g.start] = Some(Vec::new());
    for d in 1..levels.len() {
        for &u in &levels[d - 1] {
            let Some(bu) = best[u].clone() else { continue };
            for (j, &v) in g.next[u].iter().enumerate() {
                if dist[v] != Some(d) {
                    continue;
                }
                let mut cand = bu.clone();
                cand.push(j);
                if best[v].as_ref().is_none_or(|b| cand < *b) {
                    best[v] = Some(cand);
                }
            }
        }
    }
    let target = (0..n)
        .filter(|&v| g.goal[v] && dist[v].is_some())
        .min_by(|&a, &b| (dist[a], &best[a]).cmp(&(dist[b], &best[b])))?;
    let seq = best[target].clone()?;
    let mut path = vec![g.start];
    let mut at = g.start;
    for j in seq {
        at = g.next[at][j];
        path.push(at);
    }
    Some(path)
}

/// Checks one generated plain search against the reference.
fn check_plain(src: &str, g: &Graph) -> Result<(), String> {
    let got = out(src);
    let want = textbook_shortest(g);
    if let Some(p) = &want
        && !g.valid_path(p)
    {
        return Err(format!("reference path invalid for\n{src}"));
    }
    let states = g.reachable().iter().filter(|&&r| r).count();
    let expected = g.expected(want.as_deref(), states, false);
    if got == expected {
        Ok(())
    } else {
        Err(format!(
            "program:\n{src}\ngot:\n{got}\nexpected:\n{expected}"
        ))
    }
}

// -- Generated graphs ---------------------------------------------------------

/// A move on a number state below `n`: `(a * s + b) mod n`.
fn affine(rng: &mut Rng, n: u64) -> (u64, u64) {
    (rng.below(n), rng.below(n))
}

/// The moves list over `items` (each a written expression), with the next
/// states equal to `drop` removed when it is given, or the empty list.
fn moves_text(items: &[String], drop: Option<String>) -> String {
    if items.is_empty() {
        return "[t for t in [s] where false]".to_string();
    }
    let list = format!("[{}]", items.join(", "));
    match drop {
        Some(d) => format!("[t for t in {list} where t != {d}]"),
        None => list,
    }
}

#[test]
fn shortest_paths_match_the_textbook_on_number_graphs() {
    property("search number graphs", 0x5EA2C4, 400, |rng| {
        let n = 1 + rng.below(12);
        let k = rng.below(5) as usize;
        let mut moves: Vec<(u64, u64)> = (0..k).map(|_| affine(rng, n)).collect();
        // Self-loops and duplicate next states, often.
        if k > 0 && rng.chance(1, 3) {
            moves.push((1, 0));
        }
        if k > 0 && rng.chance(1, 3) {
            let m = moves[rng.index(moves.len())];
            moves.push(m);
        }
        let drop = (rng.chance(1, 3)).then(|| rng.below(n));
        let start = rng.below(n);
        let (goal_text, goal): (String, Box<dyn Fn(u64) -> bool>) = match rng.below(3) {
            0 => {
                let g = rng.below(n + 2);
                (format!("s = {g}"), Box::new(move |x| x == g))
            }
            1 => {
                let m = 1 + rng.below(4);
                let r = rng.below(m);
                (format!("s mod {m} = {r}"), Box::new(move |x| x % m == r))
            }
            _ => {
                let g = rng.below(n + 1);
                (format!("s > {g}"), Box::new(move |x| x > g))
            }
        };
        let items: Vec<String> = moves
            .iter()
            .map(|(a, b)| format!("({a} * s + {b}) mod {n}"))
            .collect();
        let src = format!(
            "answer search s from {start} until {goal_text}: {}",
            moves_text(&items, drop.map(|d| d.to_string()))
        );
        let nodes = n as usize;
        let graph = Graph {
            start: start as usize,
            next: (0..n)
                .map(|x| {
                    moves
                        .iter()
                        .map(|(a, b)| (a * x + b) % n)
                        .filter(|y| Some(*y) != drop)
                        .map(|y| y as usize)
                        .collect()
                })
                .collect(),
            goal: (0..n).map(&goal).collect(),
            print: (0..n).map(|x| x.to_string()).collect(),
            value: vec![0; nodes],
        };
        check_plain(&src, &graph)
    });
}

/// States that are equal by value but print differently are two states:
/// `k km` and `k000 m`. Node `2k` is `k km`, node `2k + 1` is `k000 m`.
#[test]
fn equal_states_that_print_differently_are_two_states() {
    property("search km and m", 0x4B4D, 200, |rng| {
        let n = 1 + rng.below(8);
        let k = rng.below(3) as usize;
        let moves: Vec<(u64, u64)> = (0..k).map(|_| affine(rng, n)).collect();
        let to_m_at = rng.below(k as u64 + 1) as usize;
        let start_k = rng.below(n);
        let start_m = rng.chance(1, 2);
        let (goal_text, gk, above) = if rng.chance(1, 2) {
            let g = rng.below(n + 1);
            (format!("s = {g} km"), g, false)
        } else {
            let g = rng.below(n + 1);
            (format!("s > {g} km"), g, true)
        };
        let mut items: Vec<String> = moves
            .iter()
            .map(|(a, b)| format!("(({a} * (s / 1 km) + {b}) mod {n}) * 1 km"))
            .collect();
        items.insert(to_m_at, "s in m".to_string());
        let start = if start_m {
            format!("{} m", start_k * 1000)
        } else {
            format!("{start_k} km")
        };
        let src = format!(
            "answer search s from {start} until {goal_text}: {}",
            moves_text(&items, None)
        );
        let node = |kk: u64, m: bool| (kk * 2 + u64::from(m)) as usize;
        let mut next = Vec::new();
        let mut goal = Vec::new();
        let mut print = Vec::new();
        for kk in 0..n {
            for m in [false, true] {
                let mut nx: Vec<usize> = moves
                    .iter()
                    .map(|(a, b)| node((a * kk + b) % n, false))
                    .collect();
                nx.insert(to_m_at, node(kk, true));
                next.push(nx);
                goal.push(if above { kk > gk } else { kk == gk });
                print.push(if m {
                    format!("{} m", kk * 1000)
                } else {
                    format!("{kk} km")
                });
            }
        }
        let graph = Graph {
            start: node(start_k, start_m),
            value: vec![0; next.len()],
            next,
            goal,
            print,
        };
        check_plain(&src, &graph)
    });
}

// -- Fixed cases ----------------------------------------------------------------

/// The water jugs of the design document, "A sequence of moves".
const JUGS: &str = "answer search s from (a: 0, b: 0) until s.b = 4: [
  (a: 3, b: s.b),  -- fill the small jug
  (a: s.a, b: 5),  -- fill the large jug
  (a: 0, b: s.b),  -- empty the small jug
  (a: s.a, b: 0),  -- empty the large jug
  (a: s.a - min(s.a, 5 - s.b), b: s.b + min(s.a, 5 - s.b)),  -- pour small into large
  (a: s.a + min(s.b, 3 - s.a), b: s.b - min(s.b, 3 - s.a))  -- pour large into small
]
";

#[test]
fn the_water_jugs() {
    same(
        JUGS,
        "answer: 6 moves\n  (a: 0, b: 0) -> (a: 0, b: 5) -> (a: 3, b: 2) -> (a: 0, b: 2) -> (a: 2, b: 0) -> (a: 2, b: 5) -> (a: 3, b: 4)\nevidence: exhaustive, no shorter sequence exists",
    );
}

#[test]
fn the_water_jugs_step_count() {
    // States taken, in breadth-first order (each state's next states in
    // move order, the first found kept), by level:
    //   0: (0,0)
    //   1: (3,0) (0,5)
    //   2: (3,5) (0,3) (3,2)
    //   3: (3,3) (0,2)
    //   4: (1,5) (2,0)
    //   5: (1,0) (2,5)
    //   6: (0,1) (3,4) -- the last meets the goal
    // So 14 states are taken; 13 of them are expanded.
    //
    // Per state taken: 1 (the state) + the goal `s.b = 4`: the comparison
    // 1, `s.b` 2 (field and name), the literal 1. So 5.
    //
    // Per state expanded, the moves list: 1 (the list) + six records, each
    // 1 + its two fields:
    //   (a: 3, b: s.b) 1 + 1 + 2 = 4      (a: s.a, b: 5) 4
    //   (a: 0, b: s.b) 4                  (a: s.a, b: 0) 4
    //   pour small into large: `5 - s.b` is 1 + 1 + 2 = 4;
    //     `min(s.a, 5 - s.b)` is 1 (call) + 1 (library cost: no lists)
    //     + 2 + 4 = 8; field a `s.a - min(…)` is 1 + 2 + 8 = 11, field b
    //     likewise 11; the record 1 + 11 + 11 = 23
    //   pour large into small: 23
    // so 1 + 4 * 4 + 23 + 23 = 63.
    //
    // Before the first state: the statement 1, the search node 1, the start
    // record 1 + 1 + 1 = 3, so 5. Total 5 + 14 * 5 + 13 * 63 = 5 + 70 + 819
    // = 894.
    assert_eq!(steps_of(JUGS), 894);
}

#[test]
fn out_of_steps_names_the_states_seen() {
    // `search n from 0 until n < 0: [n + 1]`: 3 steps before the first
    // state (statement, search, start). Each state then costs 1 (taken)
    // + 3 (goal: comparison, name, literal) + 4 (moves: list, +, name,
    // literal) = 8. With 30 steps: 3 + 8 * 3 = 27, then the fourth state's
    // step (28), goal (31) runs out while it is being tested.
    let src = "answer search n from 0 until n < 0: [n + 1]";
    assert_eq!(
        out_steps(src, 30),
        "error\n  step budget used up after 30 steps in search, 4 states seen"
    );
    // With exactly enough for the first state's step only: 1 state seen.
    assert_eq!(
        out_steps(src, 4),
        "error\n  step budget used up after 4 steps in search, 1 state seen"
    );
}

// -- The corpus cases of `search`, copied as text ------------------------------

/// (name, program, expected, step limit of the setup file).
const CORPUS: &[(&str, &str, &str, Option<u64>)] = &[
    (
        "search-fewest-moves",
        "answer search n from 1 until n = 10: [n + 1, n * 2]\n",
        "answer: 4 moves\n  1 -> 2 -> 4 -> 5 -> 10\nevidence: exhaustive, no shorter sequence exists",
        None,
    ),
    (
        "search-negative-states",
        "answer search n from 0 until n = 7: [n + 3, n - 2]\n",
        "answer: 4 moves\n  0 -> 3 -> 6 -> 9 -> 7\nevidence: exhaustive, no shorter sequence exists",
        None,
    ),
    (
        "search-no-sequence-as-list",
        "let p = search s from 0 until s = 7: [(s + 2) mod 6]\nanswer p\n",
        "answer: []\nevidence: exhaustive, 3 states",
        None,
    ),
    (
        "search-no-sequence-one-state",
        "answer search s from 0 until s = 1: [s]\n",
        "answer: no sequence exists\nevidence: exhaustive, 1 state",
        None,
    ),
    (
        "search-no-sequence",
        "answer search s from 0 until s = 7: [(s + 2) mod 6]\n",
        "answer: no sequence exists\nevidence: exhaustive, 3 states",
        None,
    ),
    (
        "search-one-move",
        "answer search n from 1 until n = 2: [n + 1, n * 2]\n",
        "answer: 1 move\n  1 -> 2\nevidence: exhaustive, no shorter sequence exists",
        None,
    ),
    (
        "search-path-length",
        "answer length(search n from 1 until n = 10: [n + 1, n * 2]) - 1\n",
        "answer: 4\nevidence: exhaustive, no shorter sequence exists",
        None,
    ),
    (
        "search-result-as-list",
        "let p = search n from 1 until n = 10: [n + 1, n * 2]\nanswer p\n",
        "answer: [1, 2, 4, 5, 10]\nevidence: exhaustive, no shorter sequence exists",
        None,
    ),
    (
        "search-start-is-goal",
        "answer search s from 4 until s = 4: [s + 1]\n",
        "answer: 0 moves\n  4\nevidence: exhaustive, no shorter sequence exists",
        None,
    ),
    (
        "search-states-by-printed-form",
        "answer search s from 0 km until s > 2 km: [s, s in m]\n",
        "answer: no sequence exists\nevidence: exhaustive, 2 states",
        None,
    ),
    (
        "evidence-search-in-check",
        "check length(search n from 1 until n = 3: [n + 1]) = 3\n",
        "check 1: true    3 = 3\nevidence: exhaustive, no shorter sequence exists",
        None,
    ),
    (
        "out-of-steps-search",
        "let xs = [i for i in 1..1000]\nanswer search s from 0 until s < 0: [s + sum(xs)]\n",
        "error\n  step budget used up after 6500 steps in search, 5 states seen",
        Some(6500),
    ),
];

#[test]
fn corpus_cases() {
    let mut failures = Vec::new();
    for (name, src, expected, steps) in CORPUS {
        let got = out_steps(src, steps.unwrap_or(Limits::DEFAULT.steps));
        if got != *expected {
            failures.push(format!("{name}:\ngot:\n{got}\nexpected:\n{expected}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

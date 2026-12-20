//! Releasing memory at the end of a round (implementation guide section 6.5,
//! `eval/rounds.rs`): each form keeps what it should and no more, and the
//! count is never above the meter of version one, which never releases.

use super::tests::{TestTool, render, run_full};
use super::*;

fn limits(steps: u64, memory_bytes: u64) -> Limits {
    Limits {
        steps,
        memory_bytes,
        ..Limits::DEFAULT
    }
}

/// The rendered result, the memory counted at the end and the steps, on the
/// meter that releases or on that of version one.
fn run_on(src: &str, limits: Limits, releases: bool) -> (String, u64, u64) {
    let options = RunOptions {
        releases,
        ..RunOptions::default()
    };
    match run_full(src, limits, &[], options) {
        Ok((r, stats)) => (render(src, &r), stats.memory, r.steps_used),
        Err(d) => panic!("{src}: {}", d.render(src)),
    }
}

/// Both meters: (with releases, without).
fn both(src: &str, limits: Limits) -> ((String, u64, u64), (String, u64, u64)) {
    (run_on(src, limits, true), run_on(src, limits, false))
}

fn out_of_memory(text: &str) -> bool {
    text.contains("memory budget of")
}

#[test]
fn a_count_over_a_million_cases_holds_almost_nothing() {
    let src = "answer count a in 1..1000, b in 1..1000 where (a * b) mod 7 = 3";
    let ((new, memory, _), (old, _, _)) =
        both(src, limits(100_000_000, Limits::DEFAULT.memory_bytes));
    assert_eq!(new, "answer: 122694\nevidence: computed");
    assert!(out_of_memory(&old), "{old}");
    assert!(memory < 1000, "{memory}");
}

#[test]
fn a_repeat_appending_one_item_a_round_reaches_5000() {
    let src = "answer length(repeat acc from [] for i in 1..5000: acc + [i])";
    let ((new, memory, steps), (old, _, _)) = both(src, Limits::DEFAULT);
    assert_eq!(new, "answer: 5000\nevidence: computed");
    assert!(out_of_memory(&old), "{old}");
    // The state alone: 16 + 8 per item, and 24 per number.
    assert!(memory < 5000 * 40 + 1000, "{memory}");
    assert!(steps < Limits::DEFAULT.steps, "{steps}");
}

#[test]
fn small_kept_values_add_no_step() {
    for src in [
        "answer count a in 1..30, b in 1..30 where a < b",
        "answer [a * b for a in 1..20, b in 1..20 where a < b]",
        "answer find a in 1..20, b in 1..20 where a * b = 36",
        "answer repeat s from 0 for i in 1..100: s + i",
        "answer repeat s from (n: 0, t: \"\") for i in 1..30: (n: s.n + i, t: \"x\")",
        "answer search n from 1 until n = 40: [n + 1, n + 2]",
        "answer search n from 1 until n = 40 lowest n: [n + 1, n + 2]",
    ] {
        let ((new, m_new, s_new), (old, m_old, s_old)) = both(src, Limits::DEFAULT);
        assert_eq!(new, old, "{src}");
        assert_eq!(s_new, s_old, "{src}");
        assert!(m_new <= m_old, "{src}: {m_new} > {m_old}");
    }
}

#[test]
fn nested_forms_release_inside_one_another() {
    // A count inside list building inside repeat.
    let src = "answer repeat acc from [] for i in 1..400: acc + [sum([count a in 1..50 where a mod (i + j) = 0 for j in 1..10])]";
    let ((new, m_new, _), (old, m_old, _)) = both(src, limits(100_000_000, 1 << 20));
    assert!(out_of_memory(&old), "{old}");
    assert!(new.starts_with("answer: ["), "{new}");
    // About the state alone: 400 items of 24 bytes and the list.
    assert!(m_new < 400 * 40 + 2000, "{m_new}");
    assert!(m_new <= m_old);
}

#[test]
fn a_find_keeps_its_solutions() {
    // 11 094 solutions of three fields: kept, they pass 1 MiB.
    let src = "answer length(find a in 1..300, b in 1..300, c in 1..1 where (a * b) mod 7 = 3)";
    let (new, _, _) = run_on(src, limits(10_000_000, 1 << 20), true);
    assert!(out_of_memory(&new), "{new}");
    let ((new, memory, _), (_, m_old, _)) = both(src, limits(10_000_000, 64 << 20));
    assert_eq!(new, "answer: 11094\nevidence: exhaustive, 90000 cases");
    // Each solution: its record of three fields and the number of the
    // innermost binder at least.
    assert!(memory >= 11_094 * (16 + 3 * 8 + 32), "{memory}");
    assert!(memory <= m_old);
    // Few solutions among many cases hold little.
    let src = "answer length(find a in 1..1000, b in 1..1000 where a * b = 720720)";
    let (new, memory, _) = run_on(src, limits(100_000_000, 1 << 20), true);
    assert!(new.starts_with("answer: "), "{new}");
    assert!(memory < 20_000, "{memory}");
}

#[test]
fn list_building_keeps_its_items() {
    let src = "answer length([[a, b] for a in 1..300, b in 1..300])";
    let (new, _, _) = run_on(src, limits(10_000_000, 4 << 20), true);
    assert!(out_of_memory(&new), "{new}");
    let ((new, m_new, _), (_, m_old, _)) = both(src, limits(10_000_000, 64 << 20));
    assert_eq!(new, "answer: 90000\nevidence: computed");
    // Each item: a list of two and the number of the inner binder (the
    // outer one was charged once for 300 items); the list of them.
    assert!(m_new >= 90_000 * (32 + 32 + 8), "{m_new}");
    assert!(m_new <= m_old);
    // An item that is filtered out is not kept.
    let src = "answer [a for a in 1..100000 where a mod 1000 = 0]";
    let (_, memory, _) = run_on(src, limits(10_000_000, 1 << 20), true);
    assert!(memory < 10_000, "{memory}");
}

#[test]
fn a_search_keeps_the_states_it_has_seen() {
    let src = "answer length(search n from 0 until n < 0: if n < 30000 then [n + 1] else [])";
    let (new, _, _) = run_on(src, limits(10_000_000, 1 << 20), true);
    assert!(out_of_memory(&new), "{new}");
    let ((new, m_new, _), (_, m_old, _)) = both(src, limits(10_000_000, 64 << 20));
    assert_eq!(new, "answer: 0\nevidence: exhaustive, 30001 states");
    // Each state: its number and its parent link.
    assert!(m_new >= 30_000 * (24 + 16), "{m_new}");
    assert!(m_new <= m_old);
    let src =
        "answer length(search n from 0 until n < 0 lowest n: if n < 30000 then [n + 1] else [])";
    let (new, _, _) = run_on(src, limits(10_000_000, 1 << 20), true);
    assert!(out_of_memory(&new), "{new}");
}

#[test]
fn remembered_results_are_pinned() {
    // A fresh big argument each round: the keys and results stay charged.
    let src = "define f(xs: List of Nat) gives Nat = length(xs)\nanswer repeat s from 0 for i in 1..2000: s + f([i + j for j in 1..40])";
    let (new, _, _) = run_on(src, limits(100_000_000, 1 << 20), true);
    assert!(out_of_memory(&new), "{new}");
    let ((new, m_new, _), (_, m_old, _)) = both(src, limits(100_000_000, 64 << 20));
    assert_eq!(new, "answer: 80000\nevidence: computed");
    assert!(m_new >= 2000 * 40 * 24, "{m_new}");
    assert!(m_new <= m_old);
    // A small argument each round: only the table grows, by its entries.
    let src =
        "define f(n: Nat) gives Nat = n * n\nanswer repeat s from 0 for i in 1..20000: s + f(i)";
    let (new, _, _) = run_on(src, limits(100_000_000, 1 << 20), true);
    assert!(out_of_memory(&new), "{new}");
    let (new, memory, _) = run_on(src, limits(100_000_000, 64 << 20), true);
    assert!(new.starts_with("answer: "), "{new}");
    assert!(memory >= 20_000 * (24 + 24), "{memory}");
}

#[test]
fn a_repeat_state_that_is_a_record_holding_a_growing_list() {
    let src = "answer length((repeat r from (n: 0, xs: []) for i in 1..3000: (n: r.n + 1, xs: r.xs + [i])).xs)";
    let ((new, m_new, _), (old, _, _)) = both(src, limits(10_000_000, 4 << 20));
    assert!(out_of_memory(&old), "{old}");
    assert_eq!(new, "answer: 3000\nevidence: computed");
    assert!(m_new < 3000 * 40 + 1000, "{m_new}");
    // The state is still a bound: one that cannot fit runs out.
    let src = "answer length((repeat r from (n: 0, xs: []) for i in 1..3000: (n: r.n + 1, xs: r.xs + [[i, i, i, i, i, i, i, i]])).xs)";
    let (new, _, _) = run_on(src, limits(10_000_000, 1 << 20), true);
    assert!(out_of_memory(&new), "{new}");
    let src = "answer length(repeat t from \"ab\" for i in 1..20: t + t)";
    let (new, _, _) = run_on(src, limits(10_000_000, 1 << 20), true);
    assert!(out_of_memory(&new), "{new}");
}

#[test]
fn a_tool_call_in_a_round_releases_nothing() {
    const ECHO: TestTool = TestTool {
        signature: "echo(xs: List of Nat) gives Nat",
        answer: |_| Ok(Value::int(1)),
    };
    let src = "answer repeat s from 0 for i in 1..20: s + echo([i + j for j in 1..1000])";
    let l = Limits {
        tool_calls: 100,
        ..Limits::DEFAULT
    };
    let run = |releases| {
        let options = RunOptions {
            releases,
            ..RunOptions::default()
        };
        let (r, stats) = run_full(src, l, &[ECHO], options).expect("runs");
        (render(src, &r), stats.memory)
    };
    let (new, m_new) = run(true);
    let (old, m_old) = run(false);
    assert_eq!(new, old);
    // The log holds every argument: the rounds of the repeat release
    // nothing, and each list, of 1000 items and their numbers, stays.
    assert!(m_new >= 20 * (16 + 1000 * (8 + 32)), "{m_new}");
    assert!(m_new <= m_old);
}

#[test]
fn binder_slots_are_cleared_when_their_walk_ends() {
    // A binder read after its form is a checking error, so the cleared slot
    // is never read; the forms still give the same results.
    for src in [
        "answer [count b in 1..a where b mod 2 = 0 for a in 1..10]",
        "answer [length(find b in [a, a + 1] where b > 1) for a in 1..5]",
        "answer repeat s from 0 for i in 1..5: s + (repeat t from 0 for j in 1..i: t + j)",
        "answer some a in 1..5, b in 1..a: a * b = 12",
        "prove all a in 1..20, b in 1..a: a * b >= b",
    ] {
        let ((new, m_new, _), (old, m_old, _)) = both(src, Limits::DEFAULT);
        assert_eq!(new, old, "{src}");
        assert!(m_new <= m_old, "{src}");
    }
}

#[test]
fn the_walk_fewest_values_first_releases_per_round() {
    // Every part narrows, so the walk takes the fewest values first.
    let src =
        "answer count a in 1..2000, b in 1..2000, c in 1..2000 where a + b + c = 2000 and a <= b";
    let ((new, m_new, s_new), (old, m_old, s_old)) = both(src, limits(100_000_000, 64 << 20));
    assert_eq!(new, old);
    assert_eq!(s_new, s_old);
    assert!(m_new <= m_old, "{m_new} > {m_old}");
    assert!(m_new < 10_000, "{m_new}");
    // The meter of version one runs out where the release does not.
    let (old, _, _) = run_on(src, limits(100_000_000, 1 << 20), false);
    assert!(out_of_memory(&old), "{old}");
    let (new, _, _) = run_on(src, limits(100_000_000, 1 << 20), true);
    assert_eq!(new, "answer: 999000\nevidence: computed");
    // A find keeps its solutions, and `some` and `lowest` give what they gave.
    for src in [
        "answer length(find a in 1..300, b in 1..300 where a + b = 301 and a * b >= 2)",
        "answer find a, b, c in 1..9 where a * b = c + 10 and a + b + c = 15",
        "answer some a in 1..500, b in 1..500: a * b = 391 and a < b",
        "answer find a, b in 1..60 where a * b >= 100 and a + b <= 30 lowest a + b",
        "answer find a, b in -20..20 where a * a + b * b = 125 highest a - b",
    ] {
        let ((new, m_new, s_new), (old, m_old, s_old)) = both(src, Limits::DEFAULT);
        assert_eq!(new, old, "{src}");
        assert_eq!(s_new, s_old, "{src}");
        assert!(m_new <= m_old, "{src}: {m_new} > {m_old}");
    }
}

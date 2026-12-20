//! The walk meter (`budget::walk`): a value that shares its parts can be a
//! tree exponentially larger than the memory it was charged, and every walk
//! over such a tree counts against the run's allowance of
//! `walk::NODES_PER_STEP` values per step, ending the run in `out_of_steps`
//! when it is used up.
//!
//! The tower `a0 = [1]`, `a(k) = [a(k-1), a(k-1)]` is the test value: its
//! tree holds `3 * 2^k - 2` values below its top, so at the default limits
//! (an allowance of 16 000 000) level 20 (3 145 726) fits three printings
//! and level 21 (6 291 454) does not, while level 40 (about 3.3 * 10^12)
//! would never end without the meter.

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use super::RunResult;
use super::run::{ANSWER_PRINTINGS, report_nodes};
use super::tests::{TestTool, render, run_full};
use crate::budget::{Limits, walk};
use crate::fixed_hash::FixedHasher;
use crate::syntax::ast::Ident;
use crate::syntax::{ErrorKind, Span};
use crate::testkit::{Rng, property};
use crate::types::Types;
use crate::value::{
    DeepCost, Nesting, Value, compare, deep_cost, equal, probe_nesting, tree_nodes,
};

use super::RunOptions;

/// `let a0 = [1]` … `let aN = [a(N-1), a(N-1)]` for each name.
fn towers(names: &[&str], n: u32) -> String {
    let mut out = String::new();
    for name in names {
        out.push_str(&format!("let {name}0 = [1]\n"));
        for i in 1..=n {
            out.push_str(&format!(
                "let {name}{i} = [{name}{}, {name}{}]\n",
                i - 1,
                i - 1
            ));
        }
    }
    out
}

/// The type of a tower of level `n`.
fn tower_type(n: u32) -> String {
    format!("{}Number", "List of ".repeat(n as usize + 1))
}

/// The tower of level `n`, built here.
fn tower(n: u32) -> Value {
    let mut v = Value::list(vec![Value::int(1)]);
    for _ in 0..n {
        v = Value::list(vec![v.clone(), v]);
    }
    v
}

/// The values below the top of the tower of level `n`, as a tree.
fn tower_nodes(n: u32) -> u64 {
    3 * (1u64 << n) - 2
}

/// A test tool that answers the length of its argument's printed form.
fn size_tool(n: u32) -> TestTool {
    let signature: &'static str =
        Box::leak(format!("size(x: {}) gives Number", tower_type(n)).into_boxed_str());
    TestTool {
        signature,
        answer: |key| Ok(Value::int(key.len() as i64)),
    }
}

fn run_tools(src: &str, limits: Limits, tools: &[TestTool]) -> RunResult {
    match run_full(src, limits, tools, RunOptions::default()) {
        Ok((r, _)) => r,
        Err(d) => panic!("{src}: {}", d.render(src)),
    }
}

fn run(src: &str) -> RunResult {
    run_tools(src, Limits::DEFAULT, &[])
}

fn kind(r: &RunResult) -> Option<ErrorKind> {
    r.error.as_ref().map(|d| d.kind)
}

/// One variant of the defect: the program, the tools it needs, and the
/// answer it gives when the allowance covers it.
struct Variant {
    src: String,
    tools: Vec<TestTool>,
    want: Value,
}

/// The variants of the defect: two towers of level `n` (`m` for those whose
/// library result is charged its full memory, which a tower of level 20
/// passes) compared, printed, put in a set or a map, used as an argument of
/// a remembered definition, a search state, a `find` domain item, a tool
/// argument.
fn variants(n: u32, m: u32) -> Vec<Variant> {
    let two = |n| towers(&["a", "b"], n);
    let types = Types::new();
    // Built here only for a tower that fits (the answers of level 40 are
    // never looked at).
    let printed = |n: u32| {
        if n <= 20 {
            tower(n).full_text(&types).len() as i64
        } else {
            0
        }
    };
    let v = |src: String, want: Value| Variant {
        src,
        tools: vec![],
        want,
    };
    vec![
        v(
            format!("{}check a{n} = b{n}\nanswer 1\n", two(n)),
            Value::int(1),
        ),
        v(format!("{}answer a{n}\n", two(n)), tower(n)),
        v(format!("{}answer a{n} = b{n}\n", two(n)), Value::Bool(true)),
        v(
            format!("{}answer [a{n}, b{n}] contains b{n}\n", two(n)),
            Value::Bool(true),
        ),
        v(
            format!("{}answer get({{a{n}: 1}}, b{n})\n", two(n)),
            Value::int(1),
        ),
        // `text` and `length` charge steps for the values and characters:
        // at level 16 they pass the step limit.
        {
            let t = if m > 20 { m } else { 14 };
            v(
                format!("{}answer length(text(a{t}))\n", two(t)),
                Value::int(printed(t)),
            )
        },
        v(
            format!("{}answer length(set([a{m}, b{m}]))\n", two(m)),
            Value::int(1),
        ),
        v(
            format!(
                "define f(x: {}) gives Number = 1\n{}answer f(a{n}) + f(b{n})\n",
                tower_type(n),
                two(n)
            ),
            Value::int(2),
        ),
        v(
            format!(
                "{}answer length(search s from a{n} until s = b{n}: [s])\n",
                two(n)
            ),
            Value::int(1),
        ),
        v(
            format!(
                "{}answer length(find x in [a{n}, b{n}] where x = b{n})\n",
                two(n)
            ),
            Value::int(2),
        ),
        Variant {
            src: format!("{}answer size(a{n})\n", two(n)),
            tools: vec![size_tool(n)],
            want: Value::int(printed(n)),
        },
    ]
}

#[test]
fn the_tower_has_the_counted_nodes() {
    for n in [0, 1, 2, 5, 12] {
        assert_eq!(tree_nodes(&tower(n)), tower_nodes(n), "level {n}");
    }
    assert_eq!(tower_nodes(20), 3_145_726);
    let allowance = Limits::DEFAULT.steps * walk::NODES_PER_STEP;
    assert!(ANSWER_PRINTINGS * tower_nodes(20) <= allowance);
    assert!(ANSWER_PRINTINGS * tower_nodes(21) > allowance);
}

/// At level 40 each variant ends in `out_of_steps` (the reproduction hung).
#[test]
fn forty_levels_end_in_out_of_steps() {
    for Variant { src, tools, .. } in variants(40, 40) {
        let r = run_tools(&src, Limits::DEFAULT, &tools);
        let last = src.lines().last().unwrap_or("");
        if last.starts_with("answer f(") {
            // The keys of remembered results enter each shared list once
            // (`value::key`): the two towers are one key, found quickly.
            assert_eq!(r.answer, Some(Value::int(2)), "{last}");
            continue;
        }
        assert_eq!(kind(&r), Some(ErrorKind::OutOfSteps), "{last}");
        assert!(r.answer.is_none() && r.checks.is_empty(), "{last}");
        // Both reports of the failed run are short.
        assert!(r.to_text(&src).len() < 200, "{last}");
        assert!(r.to_json(&src).len() < 2_000, "{last}");
    }
    // One tower against itself: equal without a walk, but the check's
    // detail prints both sides, which the allowance does not cover.
    let one = towers(&["a"], 40);
    let r = run(&format!("{one}check a40 = a40\nanswer 1\n"));
    assert_eq!(kind(&r), Some(ErrorKind::OutOfSteps));
    // Equality alone is the pointer shortcut: no walk at all.
    let r = run(&format!("{one}answer a40 = a40\n"));
    assert!(r.error.is_none(), "{}", render("", &r));
    assert_eq!(r.answer, Some(Value::Bool(true)));
    // A library result is charged its full memory, shared parts at each
    // place (guide section 6.5): that budget is passed first.
    let r = run(&format!("{one}answer length(set([a40, a40]))\n"));
    assert_eq!(kind(&r), Some(ErrorKind::OutOfMemory));
}

/// At level 18 to 20, where the allowance covers the work, each variant
/// gives the right result. Library results are charged their full memory,
/// so those variants use level 18.
#[test]
fn twenty_levels_give_the_right_result() {
    let n = 20;
    for Variant { src, tools, want } in variants(n, 18) {
        let r = run_tools(&src, Limits::DEFAULT, &tools);
        let last = src.lines().last().unwrap_or("");
        assert!(r.error.is_none(), "{last}: {}", render(&src, &r));
        assert_eq!(r.answer.as_ref(), Some(&want), "{last}");
    }
    // The check line shows both sides in full.
    let printed = tower(n).full_text(&Types::new());
    let src = format!("{}check a20 = b20\n", towers(&["a", "b"], n));
    let r = run(&src);
    assert_eq!(r.checks.len(), 1);
    assert_eq!(
        r.checks[0].detail.as_deref(),
        Some(format!("{printed} = {printed}").as_str())
    );
}

/// The boundary of the allowance: an answer of level 20 is printed, one of
/// level 21 is `out_of_steps`; a check of level 21 compares and prints more
/// than the allowance.
#[test]
fn the_allowance_is_the_boundary() {
    let r = run(&format!("{}answer a20\n", towers(&["a"], 20)));
    assert!(r.error.is_none());
    let r = run(&format!("{}answer a21\n", towers(&["a"], 21)));
    assert_eq!(kind(&r), Some(ErrorKind::OutOfSteps));
    let r = run(&format!("{}check a21 = b21\n", towers(&["a", "b"], 21)));
    assert_eq!(kind(&r), Some(ErrorKind::OutOfSteps));
    // A smaller step limit is a smaller allowance: three printings of level
    // 10 (3 070 values each) need 9 210, more than 16 * 500 and less than
    // 16 * 700.
    let src = format!("{}answer a10\n", towers(&["a"], 10));
    let at = |steps| {
        run_tools(
            &src,
            Limits {
                steps,
                ..Limits::DEFAULT
            },
            &[],
        )
    };
    assert_eq!(kind(&at(500)), Some(ErrorKind::OutOfSteps));
    assert!(at(700).error.is_none());
}

/// The JSON form of an answer the allowance covers is written whole; that
/// of one it does not cover is the error.
#[test]
fn json_output() {
    let src = format!("{}answer a12\n", towers(&["a"], 12));
    let r = run(&src);
    let json = r.to_json(&src);
    assert!(json.starts_with("{\"ok\": true, \"answer\": {\"text\": \"[[[[[[[[[[[[[1], [1]]"));
    assert_eq!(
        json.matches("{\"type\": \"list\"").count() as u64,
        (1 << 13) - 1
    );
    let src = format!("{}answer a40\n", towers(&["a"], 40));
    let json = run(&src).to_json(&src);
    assert!(
        json.starts_with("{\"ok\": false, \"answer\": null"),
        "{json}"
    );
    assert!(json.contains("step budget used up after 1000000 steps"));
}

// ---------------------------------------------------------------------------
// Random values with random sharing.

/// A value built from a pool of earlier values, so that parts are shared:
/// each new value takes its items from the pool.
fn random_value(rng: &mut Rng, pool: &mut Vec<Value>) -> Value {
    let pick = |rng: &mut Rng, pool: &Vec<Value>| -> Value {
        if pool.is_empty() || rng.chance(1, 4) {
            match rng.below(3) {
                0 => Value::int(rng.range_i64(-3, 3)),
                1 => Value::text(["", "a", "b"][rng.index(3)]),
                _ => Value::Bool(rng.chance(1, 2)),
            }
        } else {
            pool[rng.index(pool.len())].clone()
        }
    };
    let n = rng.below(4) as usize;
    let items: Vec<Value> = (0..n).map(|_| pick(rng, pool)).collect();
    let v = match rng.below(5) {
        0 | 1 => Value::list(items),
        2 => Value::set_from(items),
        3 => {
            let mut map = std::collections::BTreeMap::new();
            for item in items {
                let x = pick(rng, pool);
                map.insert(item, x);
            }
            Value::Map(Rc::new(map))
        }
        _ => Value::record(
            items
                .into_iter()
                .enumerate()
                .map(|(i, x)| (Ident::new(["p", "q", "r", "s"][i], Span::at(0)), x))
                .collect(),
        ),
    };
    pool.push(v.clone());
    v
}

/// The same value with nothing shared: every part built anew, so that no
/// two parts are one allocation.
fn unshared(v: &Value) -> Value {
    match v {
        Value::List(items) => Value::list(items.iter().map(unshared).collect()),
        Value::Set(items) => Value::Set(Rc::new(items.iter().map(unshared).collect())),
        Value::Map(entries) => Value::Map(Rc::new(
            entries
                .iter()
                .map(|(k, x)| (unshared(k), unshared(x)))
                .collect(),
        )),
        Value::Record(r) => Value::record(
            r.fields()
                .iter()
                .map(|(n, x)| (n.clone(), unshared(x)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn hash_of(v: &Value) -> u64 {
    let mut h = FixedHasher::default();
    v.hash(&mut h);
    h.finish()
}

/// Two values from one pool, the second often the first or a part of it.
fn pair(rng: &mut Rng) -> (Value, Value) {
    let mut pool = Vec::new();
    let rounds = 2 + rng.below(14);
    for _ in 0..rounds {
        random_value(rng, &mut pool);
    }
    let a = pool[rng.index(pool.len())].clone();
    let b = if rng.chance(1, 4) {
        a.clone()
    } else {
        pool[rng.index(pool.len())].clone()
    };
    (a, b)
}

/// The pointer shortcut changes no result: comparing, equating, ordering
/// and hashing shared values gives what the same values with nothing shared
/// give.
#[test]
fn the_pointer_shortcut_changes_nothing() {
    property("pointer shortcut", 0x5ead_0001, 3000, |rng| {
        let (a, b) = pair(rng);
        let (ua, ub) = (unshared(&a), unshared(&b));
        let same = a.cmp(&b) == ua.cmp(&ub)
            && b.cmp(&a) == ub.cmp(&ua)
            && a.cmp(&a) == std::cmp::Ordering::Equal
            && equal(&a, &b) == equal(&ua, &ub)
            && compare(&a, &b) == compare(&ua, &ub)
            && hash_of(&a) == hash_of(&ua)
            && hash_of(&b) == hash_of(&ub);
        if same {
            Ok(())
        } else {
            Err(format!("{a:?} and {b:?}"))
        }
    });
}

/// Everything the metered walks compute about a pair of values.
#[derive(Debug, PartialEq)]
struct Walks {
    cmp: std::cmp::Ordering,
    hash: u64,
    full: String,
    cut: String,
    json: String,
    nodes: u64,
    cost: DeepCost,
    nesting: Nesting,
    conform: bool,
}

fn walks(a: &Value, b: &Value) -> Walks {
    let types = Types::new();
    let ty = crate::types::Type::List(Rc::new(crate::types::Type::Int));
    Walks {
        cmp: a.cmp(b),
        hash: hash_of(a),
        full: a.full_text(&types),
        cut: b.answer_text(&types),
        json: crate::report::value_json(a, &types),
        nodes: tree_nodes(a),
        cost: deep_cost(b, u64::MAX),
        nesting: probe_nesting(a, 3, u64::MAX).0,
        conform: crate::types::conform(a, &ty).is_ok(),
    }
}

/// With an allowance that covers them the metered walks give exactly what
/// unmetered ones give; with a small one, a walk that does not spend the
/// meter is right, and one that gives a different result has spent it.
#[test]
fn metered_walks_agree_with_unmetered_ones() {
    property("metered walks", 0x5ead_0002, 2000, |rng| {
        let (a, b) = pair(rng);
        assert!(!walk::armed());
        let free = walks(&a, &b);
        let large = {
            let _g = walk::arm_nodes(1 << 40);
            let w = walks(&a, &b);
            if walk::spent() {
                return Err("a large allowance was spent".into());
            }
            w
        };
        if large != free {
            return Err(format!("{large:?} != {free:?}"));
        }
        let small = rng.below(40);
        let _g = walk::arm_nodes(small);
        let w = walks(&a, &b);
        if w != free && !walk::spent() {
            return Err(format!("allowance {small}: {w:?} != {free:?} unspent"));
        }
        Ok(())
    });
}

/// Random programs that share lists, at a small step limit, give the result
/// of the default limits or end in `out_of_steps`: never another result.
#[test]
fn a_small_allowance_never_gives_a_wrong_result() {
    property("small allowance", 0x5ead_0003, 300, |rng| {
        // Levels of names; each name a list of names of the level below,
        // picked at random, so that parts are shared and the names of one
        // level have one type.
        let mut src = String::new();
        let levels = 1 + rng.below(7);
        let width = |rng: &mut Rng| 1 + rng.below(3);
        let mut below = width(rng);
        for j in 0..below {
            let items: Vec<String> = (0..1 + rng.below(3))
                .map(|_| rng.range_i64(0, 2).to_string())
                .collect();
            src.push_str(&format!("let v0x{j} = [{}]\n", items.join(", ")));
        }
        for k in 1..levels {
            let here = width(rng);
            for j in 0..here {
                let items: Vec<String> = (0..1 + rng.below(3))
                    .map(|_| format!("v{}x{}", k - 1, rng.below(below)))
                    .collect();
                src.push_str(&format!("let v{k}x{j} = [{}]\n", items.join(", ")));
            }
            below = here;
        }
        let k = levels - 1;
        let x = format!("v{k}x{}", rng.below(below));
        let y = format!("v{k}x{}", rng.below(below));
        src.push_str(&match rng.below(5) {
            0 => format!("check {x} = {y}\n"),
            1 => format!("answer {x}\n"),
            2 => format!("answer {x} = {y}\n"),
            3 => format!("answer [{x}, {y}] contains {y}\n"),
            _ => format!("answer length(text({x}))\n"),
        });
        let full = match run_full(&src, Limits::DEFAULT, &[], RunOptions::default()) {
            Ok((r, _)) => r,
            Err(d) => return Err(format!("{src}{}", d.render(&src))),
        };
        let steps = 10 + rng.below(400);
        let limits = Limits {
            steps,
            ..Limits::DEFAULT
        };
        let Ok((small, _)) = run_full(&src, limits, &[], RunOptions::default()) else {
            return Err("checked once, refused once".into());
        };
        if render(&src, &small) == render(&src, &full)
            || kind(&small) == Some(ErrorKind::OutOfSteps)
        {
            Ok(())
        } else {
            Err(format!(
                "{src}at {steps} steps:\n{}\n-- default:\n{}",
                render(&src, &small),
                render(&src, &full)
            ))
        }
    });
}

/// Every result a run returns can be printed, as text and as JSON, within
/// the values its run counted against the meter for the reports.
#[test]
fn every_result_prints_within_what_was_counted() {
    let tool_src = format!("{}answer size(a7) + size(a7)\n", towers(&["a"], 7));
    let mut cases: Vec<(String, Vec<TestTool>)> = vec![
        (format!("{}answer a19\n", towers(&["a"], 19)), vec![]),
        (format!("{}answer a40\n", towers(&["a"], 40)), vec![]),
        (
            format!("{}check a12 = b12\n", towers(&["a", "b"], 12)),
            vec![],
        ),
        ("answer find x in 1..20 where x mod 3 = 0\n".into(), vec![]),
        (
            "answer search n from 1 until n = 4: [n + 1]\n".into(),
            vec![],
        ),
        (
            "prove all x in [[1, 2], [3]]: length(x) > 1\n".into(),
            vec![],
        ),
        ("answer {\"a\": [1, 2], \"b\": [3]}\n".into(), vec![]),
        ("answer (n: 1, m: [2, 3])\n".into(), vec![]),
        (tool_src, vec![size_tool(7)]),
        ("answer 1 / 0\n".into(), vec![]),
    ];
    // A list of 300 items: the text form cuts it, the JSON form does not.
    cases.push(("answer [n for n in 1..300]\n".into(), vec![]));
    for (src, tools) in cases {
        let r = run_tools(&src, Limits::DEFAULT, &tools);
        assert!(!walk::armed());
        let bound = report_nodes(&r);
        assert!(bound <= Limits::DEFAULT.steps * walk::NODES_PER_STEP);
        let _g = walk::arm_nodes(bound);
        let text = r.to_text(&src);
        let json = r.to_json(&src);
        let last = src.lines().last().unwrap_or("");
        assert!(!walk::spent(), "{last}: {} > {bound}", walk::used());
        assert!(walk::used() <= bound, "{last}");
        assert!(!text.is_empty() && json.starts_with("{\"ok\": "), "{last}");
    }
}

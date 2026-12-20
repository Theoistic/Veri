//! Chains inside other forms (grammar.md section 4.1): a program that is
//! too deep only because of chains of the four left-grouped binary levels
//! is read with each chain of three or more terms as one level; one that is
//! still too deep keeps the error of the first reading.
//!
//! The sweep builds `answer W(W(…(chain)…))` for each level, chain length
//! and number of enclosing wrappers of each kind, and knows how many levels
//! each wrapper adds and what it does to the value. A program must answer
//! the right value exactly when its depth, with the chain as one level, is
//! within 200, and must otherwise give the first reading's error. Whenever
//! its tree as written fits, it must read as that tree (no flat node).

use super::*;
use crate::syntax::{NESTING_LIMIT, SECOND_READING, UnitNames, parse, print};

/// The four levels, by the chain they make of `n` terms.
#[derive(Clone, Copy, Debug)]
enum Level {
    Add,
    Mul,
    And,
    Or,
}

/// A value as the program computes it.
#[derive(Clone, Debug)]
enum Val {
    Num(i64),
    Bool(bool),
    List(Box<Val>),
}

impl Val {
    fn text(&self) -> String {
        match self {
            Val::Num(n) => n.to_string(),
            Val::Bool(b) => b.to_string(),
            Val::List(v) => format!("[{}]", v.text()),
        }
    }
}

/// The wrappers, each with the levels it adds.
#[derive(Clone, Copy, Debug)]
enum Wrap {
    /// `(x)`: 1.
    Paren,
    /// `abs(x)` or `idb(x)`: 1.
    Call,
    /// `if true then x else z`: 1.
    If,
    /// `(x) = v`: 2.
    Compare,
    /// `(a: x).a`: 2.
    Field,
    /// `[x]`: 1.
    List,
    /// `-(x)` or `not (x)`: 2.
    Negate,
}

impl Wrap {
    const ALL: [Wrap; 7] = [
        Wrap::Paren,
        Wrap::Call,
        Wrap::If,
        Wrap::Compare,
        Wrap::Field,
        Wrap::List,
        Wrap::Negate,
    ];

    fn levels(self) -> usize {
        match self {
            Wrap::Paren | Wrap::Call | Wrap::If | Wrap::List => 1,
            Wrap::Compare | Wrap::Field | Wrap::Negate => 2,
        }
    }

    /// `x` wrapped, with its new value; `None` where the wrapper does not
    /// apply to the value.
    fn apply(self, x: &str, v: &Val) -> Option<(String, Val)> {
        Some(match (self, v) {
            (Wrap::Paren, _) => (format!("({x})"), v.clone()),
            (Wrap::Call, Val::Num(n)) => (format!("abs({x})"), Val::Num(n.abs())),
            (Wrap::Call, Val::Bool(_)) => (format!("idb({x})"), v.clone()),
            (Wrap::If, Val::Num(_)) => (format!("if true then {x} else 0"), v.clone()),
            (Wrap::If, Val::Bool(_)) => (format!("if true then {x} else false"), v.clone()),
            (Wrap::Compare, Val::Num(_) | Val::Bool(_)) => {
                (format!("({x}) = {}", v.text()), Val::Bool(true))
            }
            (Wrap::Field, _) => (format!("(a: {x}).a"), v.clone()),
            (Wrap::List, _) => (format!("[{x}]"), Val::List(Box::new(v.clone()))),
            (Wrap::Negate, Val::Num(n)) => (format!("-({x})"), Val::Num(-n)),
            (Wrap::Negate, Val::Bool(b)) => (format!("not ({x})"), Val::Bool(!b)),
            _ => return None,
        })
    }
}

/// A chain of `n` terms of the level, and its value.
fn chain(level: Level, n: usize) -> (String, Val) {
    let rest = n.saturating_sub(1);
    match level {
        Level::Add => (format!("1{}", " + 1".repeat(rest)), Val::Num(n as i64)),
        Level::Mul => (format!("2{}", " * 1".repeat(rest)), Val::Num(2)),
        Level::And => (format!("true{}", " and true".repeat(rest)), Val::Bool(true)),
        Level::Or => (format!("{}true", "false or ".repeat(rest)), Val::Bool(true)),
    }
}

/// What the sweep found.
#[derive(Default, Debug)]
struct Counts {
    programs: usize,
    tree: usize,
    flat: usize,
    too_deep: usize,
    format_same_tree: usize,
    format_unbracketed: usize,
    failures: Vec<String>,
}

/// One program: `depth` wrappers taken in turn from `kinds` around a chain.
fn one(level: Level, n: usize, kinds: &[Wrap], depth: usize, units: &UnitNames, c: &mut Counts) {
    let (mut x, mut v) = chain(level, n);
    let mut levels = 0usize;
    for i in 0..depth {
        let w = kinds[i % kinds.len()];
        let Some((y, w_v)) = w.apply(&x, &v) else {
            return;
        };
        x = y;
        v = w_v;
        levels += w.levels();
    }
    let program = format!("define idb(b: Bool) gives Bool = b\nanswer {x}");
    let limit = NESTING_LIMIT as usize;
    let tree_fits = levels + n.saturating_sub(1) <= limit;
    let flat_fits = levels < limit;
    c.programs += 1;
    let read = parse(&program, units);
    let fail = |c: &mut Counts, why: &str| {
        c.failures
            .push(format!("{level:?} n={n} {kinds:?} depth={depth}: {why}"));
    };
    match (&read, flat_fits) {
        (Ok(tree), true) => {
            let has_flat = format!("{tree:?}").contains("Flat {");
            if tree_fits && has_flat {
                fail(c, "a tree that fits was read with a flat node");
            }
            if tree_fits {
                c.tree += 1;
            } else {
                c.flat += 1;
            }
            let text = Session::new(Limits::DEFAULT)
                .run(&program)
                .to_text(&program);
            let expected = format!("answer: {}\nevidence: computed", v.text());
            if text != expected {
                fail(c, &format!("answered {text}, expected {expected}"));
            }
            let printed = print(tree);
            match parse(&printed, units) {
                Ok(again) if &again == tree => c.format_same_tree += 1,
                Ok(again) => {
                    // Formatting dropped brackets the layout does not need,
                    // so the text fits as a tree: same print, same meaning.
                    if print(&again) == printed && !format!("{again:?}").contains("Flat {") {
                        c.format_unbracketed += 1;
                    } else {
                        fail(c, "format reads back differently");
                    }
                }
                Err(d) => fail(
                    c,
                    &format!("format does not read back: {}", d.render(&printed)),
                ),
            }
        }
        (Ok(_), false) => fail(c, "read, but too deep with the chain as one level"),
        (Err(d), true) => fail(c, &format!("not read: {}", d.render(&program))),
        (Err(d), false) => {
            c.too_deep += 1;
            SECOND_READING.with(|s| s.set(false));
            let first = parse(&program, units);
            SECOND_READING.with(|s| s.set(true));
            match first {
                Err(f) if f == *d => {}
                _ => fail(c, "not the first reading's error"),
            }
        }
    }
}

fn sweep(lengths: &[usize], depths: &[usize]) -> Counts {
    let units = crate::library::UnitRegistry::new().unit_names();
    let mut c = Counts::default();
    let mixed = [Wrap::Paren, Wrap::Call, Wrap::If, Wrap::Field, Wrap::Negate];
    for level in [Level::Add, Level::Mul, Level::And, Level::Or] {
        for &n in lengths {
            for &depth in depths {
                for w in Wrap::ALL {
                    one(level, n, &[w], depth, &units, &mut c);
                }
                one(level, n, &mixed, depth, &units, &mut c);
            }
        }
    }
    c
}

fn check(c: &Counts) {
    println!(
        "{} programs: {} read as the tree, {} with flat chains, {} too deep; format: {} same tree, {} read back unbracketed",
        c.programs, c.tree, c.flat, c.too_deep, c.format_same_tree, c.format_unbracketed
    );
    assert!(c.failures.is_empty(), "{}", c.failures.join("\n"));
    assert!(c.tree > 0 && c.flat > 0 && c.too_deep > 0, "{c:?}");
}

/// Lengths and depths around every boundary: the tree just fitting, the
/// flat chain just fitting, and neither.
#[test]
fn chains_inside_other_forms_read_exactly_when_they_fit() {
    let lengths = [150, 200, 201];
    let depths = [0, 1, 50, 51, 99, 100, 199, 200];
    let c = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || sweep(&lengths, &depths))
        .map(|h| h.join());
    match c {
        Ok(Ok(c)) => check(&c),
        _ => panic!("the sweep did not finish"),
    }
}

/// Every length from 150 to 260 and every depth from 0 to 60, plus the
/// depths where the flat chain stops fitting. Slow in a debug build: run
/// with `--release --ignored --nocapture`.
#[test]
#[ignore]
fn chains_inside_other_forms_full_sweep() {
    let lengths: Vec<usize> = (150..=260).collect();
    let mut depths: Vec<usize> = (0..=60).collect();
    depths.extend([98, 99, 100, 101, 198, 199, 200]);
    let c = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || sweep(&lengths, &depths))
        .map(|h| h.join());
    match c {
        Ok(Ok(c)) => check(&c),
        _ => panic!("the sweep did not finish"),
    }
}

/// The repro of the report: exactly the length whose tree is 201 levels
/// inside a comparison.
#[test]
fn a_chain_whose_tree_ends_at_the_limit_reads_inside_a_comparison() {
    let units = crate::library::UnitRegistry::new().unit_names();
    for n in [199, 200, 201] {
        let program = format!("answer (1{}) = {n}", " + 1".repeat(n - 1));
        let tree = parse(&program, &units).map_err(|d| d.render(&program));
        assert!(tree.is_ok(), "{n}: {tree:?}");
        let text = Session::new(Limits::DEFAULT)
            .run(&program)
            .to_text(&program);
        assert_eq!(text, "answer: true\nevidence: computed", "{n}");
    }
}

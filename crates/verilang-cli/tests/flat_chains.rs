//! Flat chains (grammar.md section 4.1): the parser reads a chain of one
//! left-grouped level too long for the nesting limit as one flat node,
//! which must mean exactly the left-grouped tree it stands for.
//!
//! The check: every program of the corpus and of `examples/` is run with
//! the parser's test switch `testkit::force_flat`, which reads every chain
//! of three or more terms as a flat node, and without it. The text report,
//! the JSON report (with its step count) and `veri format` must be the
//! same. The one allowed difference: `prove` and the narrowing of `find`,
//! `count` and `some` read only the shapes they know and leave a flat node
//! to the plain path, so there the steps, and for `prove` the method or
//! verdict, may differ, and narrowing may give up or meet an error in
//! another order; such a case must never give two different answers, and no
//! claim may be `proved` one way and `refuted` the other.

use std::fs;
use std::path::{Path, PathBuf};

use verilang_cli::{
    ClockOptions, LimitSettings, Setup, configure_with_clock, format_with_units, parse_setup,
    stack_allowance,
};
use verilang_core::library::UnitRegistry;
use verilang_core::syntax::{UnitNames, parse_unit_body};
use verilang_core::testkit::force_flat;

/// What one run prints: the text report, the JSON report, and `veri format`.
#[derive(Debug, PartialEq, Eq)]
struct Printed {
    text: String,
    json: String,
    format: String,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// Every `.veri` file under `dir`, in path order.
fn veri_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        panic!("cannot read {}", dir.display());
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            veri_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "veri") {
            out.push(p);
        }
    }
}

/// The unit spellings `veri format` knows for a program with this setup.
fn units_for(setup: &Setup) -> UnitNames {
    let mut names = UnitRegistry::new().unit_names();
    for line in &setup.units {
        if let Ok(decl) = parse_unit_body(&line.text, &names) {
            for s in &decl.spellings {
                names.add(s.as_str());
            }
        }
    }
    names
}

/// Whether the switch makes the parser read `program` differently: a chain
/// of three or more terms becomes a flat node. A program it does not change
/// prints the same both ways by construction.
fn reads_flat(program: &str, setup: &Setup) -> bool {
    let units = units_for(setup);
    let plain = verilang_core::syntax::parse(program, &units).ok();
    force_flat(true);
    let flat = verilang_core::syntax::parse(program, &units).ok();
    force_flat(false);
    plain != flat
}

/// Runs `program` as `veri run` and `veri format` do, on a thread of its
/// own with a large stack, the switch set to `forced`.
fn printed(program: &str, setup: &Setup, forced: bool) -> Printed {
    let program = program.to_string();
    let setup = setup.clone();
    let work = move || {
        let units = units_for(&setup);
        force_flat(forced);
        let format = match format_with_units(&program, &units) {
            Ok(t) => t,
            Err(d) => d.render(&program),
        };
        let (text, json) =
            match configure_with_clock(&setup, &LimitSettings::default(), &ClockOptions::default())
            {
                Ok(mut session) => {
                    session.set_stack_allowance(stack_allowance(&session.limits()));
                    let r = session.run(&program);
                    (r.to_text(&program), r.to_json(&program))
                }
                Err(e) => (e.clone(), e),
            };
        force_flat(false);
        Printed { text, json, format }
    };
    let handle = match std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(work)
    {
        Ok(h) => h,
        Err(e) => panic!("cannot start a thread: {e}"),
    };
    match handle.join() {
        Ok(p) => p,
        Err(_) => panic!("a run panicked"),
    }
}

/// Whether a program uses a form that reads shapes: `prove`, or `find`,
/// `count`, `some` or `all` (whose narrowing splits an `and`).
fn reads_shapes(program: &str) -> bool {
    ["prove", "find", "count", "some", "all"].iter().any(|w| {
        program
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|t| t == *w)
    })
}

/// The verdict words of a report's `prove` lines.
fn verdicts(text: &str) -> Vec<&'static str> {
    text.lines()
        .filter(|l| l.starts_with("prove "))
        .map(|l| {
            if l.contains(": proved") {
                "proved"
            } else if l.contains(": refuted") {
                "refuted"
            } else {
                "other"
            }
        })
        .collect()
}

/// The text report without its `prove` lines and its evidence, for the
/// cases where only the method or verdict of `prove` may differ.
fn without_proves(text: &str) -> String {
    text.lines()
        .filter(|l| !l.starts_with("prove ") && !l.starts_with("  ") && !l.starts_with("evidence:"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_flat_chain_means_the_tree_it_stands_for() {
    let root = root();
    let mut files = Vec::new();
    veri_files(&root.join("corpus"), &mut files);
    veri_files(&root.join("examples"), &mut files);
    let (mut same, mut with_flat, mut shapes) = (0usize, 0usize, 0usize);
    let mut failures = Vec::new();
    for path in &files {
        let Ok(program) = fs::read_to_string(path) else {
            panic!("cannot read {}", path.display());
        };
        let setup = match fs::read_to_string(path.with_extension("setup")) {
            Ok(text) => parse_setup(&text).unwrap_or_default(),
            Err(_) => Setup::default(),
        };
        if !reads_flat(&program, &setup) {
            same += 1;
            continue;
        }
        with_flat += 1;
        let plain = printed(&program, &setup, false);
        let flat = printed(&program, &setup, true);
        if plain == flat {
            same += 1;
            continue;
        }
        let name = path
            .strip_prefix(&root)
            .unwrap_or(path)
            .display()
            .to_string();
        let contradiction = verdicts(&plain.text)
            .iter()
            .zip(verdicts(&flat.text))
            .any(|(a, b)| (*a == "proved" && b == "refuted") || (*a == "refuted" && b == "proved"));
        // Where the shapes are hidden, narrowing may give up
        // (`too_many_cases`) or meet a part's error in another order: one
        // side is then an error, never a different answer.
        let one_errs = plain.text.starts_with("error") || flat.text.starts_with("error");
        let allowed = reads_shapes(&program)
            && plain.format == flat.format
            && !contradiction
            && (one_errs || without_proves(&plain.text) == without_proves(&flat.text));
        if allowed {
            shapes += 1;
            println!("differs where shapes are read: {name}");
        } else {
            failures.push(format!(
                "{name}\n--- plain\n{}\n{}\n--- flat\n{}\n{}",
                plain.text, plain.json, flat.text, flat.json
            ));
        }
    }
    println!(
        "{} programs: {same} print the same, {with_flat} read with a flat chain, \
         {shapes} differ only where prove or narrowing reads shapes",
        files.len()
    );
    assert!(
        with_flat > 50,
        "only {with_flat} programs had a chain of three terms"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

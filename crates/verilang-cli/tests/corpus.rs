//! The corpus runner (implementation-guide.md section 9.1).
//!
//! Each case `name.veri` is run as `veri run --setup name.setup name.veri`
//! runs it, through the same code ([`verilang_cli::run_program`]), and its
//! standard output is compared with `name.expected` (the text report and a
//! final line feed). One test per folder collects every failure and fails
//! with a summary.
//!
//! `VERI_BLESS=1` rewrites the `.expected` files of the folders that are not
//! ignored instead of comparing.

use std::fs;
use std::path::{Path, PathBuf};

use verilang_cli::{Exit, LimitSettings, run_program};
use verilang_core::syntax::{Delivery, ERRORS, ErrorKind};
use verilang_core::testkit::compare_text;

/// One corpus case.
struct Case {
    name: String,
    program: String,
    expected: Option<String>,
    setup: Option<String>,
    expected_path: PathBuf,
}

fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("corpus")
}

fn read(path: &Path) -> String {
    match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => panic!("cannot read {}: {e}", path.display()),
    }
}

/// The cases of one folder, in name order.
fn cases(folder: &str) -> Vec<Case> {
    let dir = corpus_root().join(folder);
    let Ok(entries) = fs::read_dir(&dir) else {
        panic!("cannot read the corpus folder {}", dir.display());
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".veri").map(str::to_string)
        })
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let at = |ext: &str| dir.join(format!("{name}.{ext}"));
            let optional = |ext: &str| {
                let p = at(ext);
                p.exists().then(|| read(&p))
            };
            Case {
                program: read(&at("veri")),
                expected: optional("expected"),
                setup: optional("setup"),
                expected_path: at("expected"),
                name,
            }
        })
        .collect()
}

/// The error kind a case of `errors/` is named after: the longest kind name,
/// with `_` written `-`, that the file name starts with, followed by the end
/// or a `-`.
fn kind_of_case(name: &str) -> Option<ErrorKind> {
    ERRORS
        .iter()
        .filter(|row| {
            let hyphenated = row.name.replace('_', "-");
            name == hyphenated
                || name
                    .strip_prefix(hyphenated.as_str())
                    .is_some_and(|rest| rest.starts_with('-'))
        })
        .max_by_key(|row| row.name.len())
        .map(|row| row.kind)
}

/// The deliveries already made: milestones 1 to 4 and algebra stage A1.
fn delivered(d: Delivery) -> bool {
    !matches!(d, Delivery::StageA2)
}

fn bless() -> bool {
    std::env::var("VERI_BLESS").is_ok_and(|v| v == "1")
}

/// The first line where two texts differ, for the summary.
fn first_difference(expected: &str, actual: &str) -> String {
    match compare_text(expected, actual) {
        Ok(()) => String::new(),
        Err(why) => why,
    }
}

fn block(label: &str, text: &str) -> String {
    let mut out = format!("  {label}:\n");
    for line in text.trim_end_matches('\n').split('\n') {
        out.push_str("    |");
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Runs the cases of `folder` for which `keep` holds; compares or blesses.
/// Panics with a summary when a case fails.
fn run_folder(folder: &str, keep: impl Fn(&Case) -> bool) {
    let all = cases(folder);
    assert!(!all.is_empty(), "the corpus folder {folder} is empty");
    let total = all.len();
    let mut skipped = 0usize;
    let mut passed = 0usize;
    let mut failures = Vec::new();
    for case in &all {
        if !keep(case) {
            skipped += 1;
            continue;
        }
        let setup_name = format!("{}.setup", case.name);
        let out = run_program(
            &case.program,
            case.setup.as_deref().map(|s| (setup_name.as_str(), s)),
            &LimitSettings::default(),
            false,
        );
        if out.exit == Exit::UsedWrongly {
            failures.push(format!(
                "{folder}/{}: the case cannot be run: {}",
                case.name,
                out.stderr.trim_end()
            ));
            continue;
        }
        if bless() {
            if case.expected.as_deref() != Some(out.stdout.as_str())
                && let Err(e) = fs::write(&case.expected_path, &out.stdout)
            {
                panic!("cannot write {}: {e}", case.expected_path.display());
            }
            passed += 1;
            continue;
        }
        let Some(expected) = &case.expected else {
            failures.push(format!("{folder}/{}: no .expected file", case.name));
            continue;
        };
        if *expected == out.stdout {
            passed += 1;
        } else {
            failures.push(format!(
                "{folder}/{}: {}\n{}{}",
                case.name,
                first_difference(expected, &out.stdout),
                block("expected", expected),
                block("actual", &out.stdout)
            ));
        }
    }
    let summary = format!(
        "{folder}: {total} cases, {passed} passed, {} failed, {skipped} skipped",
        failures.len()
    );
    eprintln!("{summary}");
    assert!(
        failures.is_empty(),
        "{summary}\n\n{}\n\n{summary}",
        failures.join("\n\n")
    );
}

#[test]
fn corpus_core() {
    run_folder("core", |_| true);
}

#[test]
fn corpus_quantities() {
    run_folder("quantities", |_| true);
}

/// The cases of `errors/` whose kind is delivered; the rest are skipped and
/// counted in the summary.
#[test]
fn corpus_errors() {
    run_folder("errors", |case| match kind_of_case(&case.name) {
        Some(kind) => delivered(kind.info().delivery),
        None => true,
    });
}

#[test]
fn corpus_search() {
    run_folder("search", |_| true);
}

#[test]
fn corpus_estimate() {
    run_folder("estimate", |_| true);
}

#[test]
fn corpus_tools() {
    run_folder("tools", |_| true);
}

#[test]
fn corpus_prove() {
    run_folder("prove", |_| true);
}

#[test]
fn corpus_algebra_a1() {
    run_folder("algebra-a1", |_| true);
}

/// Every case of `errors/` is named after a kind.
#[test]
fn every_error_case_names_a_kind() {
    let unnamed: Vec<String> = cases("errors")
        .into_iter()
        .filter(|c| kind_of_case(&c.name).is_none())
        .map(|c| c.name)
        .collect();
    assert!(
        unnamed.is_empty(),
        "cases of errors/ that name no error kind: {}",
        unnamed.join(", ")
    );
}

/// `corpus/errors/` holds a case for every kind of a delivered milestone,
/// `internal` aside (implementation-guide.md section 9.1).
#[test]
fn every_delivered_error_kind_has_a_case() {
    let names: Vec<String> = cases("errors").into_iter().map(|c| c.name).collect();
    let missing: Vec<&str> = ERRORS
        .iter()
        .filter(|row| row.kind != ErrorKind::Internal && delivered(row.delivery))
        .filter(|row| {
            !names
                .iter()
                .any(|n| kind_of_case(n).is_some_and(|k| k == row.kind))
        })
        .map(|row| row.name)
        .collect();
    assert!(
        missing.is_empty(),
        "error kinds of delivered milestones with no case in corpus/errors/: {}",
        missing.join(", ")
    );
}

#[test]
fn case_names_map_to_kinds() {
    assert_eq!(
        kind_of_case("division-by-zero-mod"),
        Some(ErrorKind::DivisionByZero)
    );
    assert_eq!(kind_of_case("expected-all"), Some(ErrorKind::Expected));
    assert_eq!(kind_of_case("slip-degree"), Some(ErrorKind::Slip));
    assert_eq!(
        kind_of_case("unknown-name-no-hint"),
        Some(ErrorKind::UnknownName)
    );
    assert_eq!(kind_of_case("unknown-unit"), Some(ErrorKind::UnknownUnit));
    assert_eq!(kind_of_case("nonsense"), None);
}

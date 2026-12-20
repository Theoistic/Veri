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
use verilang_core::syntax::{ERRORS, ErrorKind};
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

#[test]
fn corpus_errors() {
    run_folder("errors", |_| true);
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
fn corpus_algebra() {
    run_folder("algebra", |_| true);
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
        .filter(|row| row.kind != ErrorKind::Internal)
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

/// The `.veri` files under `dir`, in name order, each with its setup file's
/// text when it has one.
fn programs_under(dir: &Path, out: &mut Vec<(PathBuf, Option<String>)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        panic!("cannot read the folder {}", dir.display());
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            programs_under(&p, out);
        } else if p.extension().is_some_and(|e| e == "veri") {
            let setup = p.with_extension("setup");
            let setup = setup.exists().then(|| read(&setup));
            out.push((p, setup));
        }
    }
}

/// The JSON form without its step count, which the walks of kept values
/// can raise.
fn without_steps(json: &str) -> String {
    match json.find("\"steps_used\": ") {
        Some(at) => {
            let rest = &json[at..];
            let end = rest.find(',').unwrap_or(rest.len());
            format!("{}{}", &json[..at], &rest[end..])
        }
        None => json.to_string(),
    }
}

/// Runs `program` with its setup on both memory meters (implementation
/// guide section 6.5): the JSON form without steps and the memory counted at
/// the end, releasing first, then never releasing. `None` when the setup or
/// the program does not check.
fn on_both_meters(program: &str, setup: Option<&str>) -> Option<[(String, u64); 2]> {
    let parsed = match setup {
        Some(text) => verilang_cli::parse_setup(text).ok()?,
        None => verilang_cli::Setup::default(),
    };
    let program = program.to_string();
    let work = move || {
        let mut out = Vec::new();
        for releases in [true, false] {
            let mut session =
                verilang_cli::run::configure(&parsed, &LimitSettings::default()).ok()?;
            session.set_stack_allowance(verilang_cli::run::stack_allowance(&session.limits()));
            let (result, memory) = session.run_metered(&program, releases);
            out.push((without_steps(&result.to_json(&program)), memory?));
        }
        let [a, b]: [(String, u64); 2] = out.try_into().ok()?;
        Some([a, b])
    };
    let thread = std::thread::Builder::new()
        .stack_size(verilang_cli::run::STACK_BYTES)
        .spawn(work);
    match thread.map(std::thread::JoinHandle::join) {
        Ok(Ok(both)) => both,
        _ => panic!("a run on its own thread failed"),
    }
}

/// The meter that releases at the end of each round never counts more than
/// that of version one, which never releases, and changes no output but
/// where version one ran out of memory: every program of the corpus and the
/// examples, and of the folders in `VERI_RELEASE_DIRS` (separated by `;`).
#[test]
fn releasing_memory_never_counts_more_than_version_one() {
    let root = corpus_root().join("..");
    let mut dirs = vec![root.join("corpus"), root.join("examples")];
    if let Ok(extra) = std::env::var("VERI_RELEASE_DIRS") {
        dirs.extend(
            extra
                .split(';')
                .filter(|d| !d.is_empty())
                .map(PathBuf::from),
        );
    }
    let mut programs = Vec::new();
    for d in &dirs {
        programs_under(d, &mut programs);
    }
    let (mut ran, mut skipped, mut lower, mut freed) = (0u32, 0u32, 0u32, 0u32);
    let (mut total_new, mut total_old) = (0u64, 0u64);
    let mut bad = Vec::new();
    for (path, setup) in &programs {
        let Some([new, old]) = on_both_meters(&read(path), setup.as_deref()) else {
            skipped += 1;
            continue;
        };
        ran += 1;
        total_new = total_new.saturating_add(new.1);
        total_old = total_old.saturating_add(old.1);
        if new.1 > old.1 {
            bad.push(format!("{}: memory {} > {}", path.display(), new.1, old.1));
        } else if new.1 < old.1 {
            lower += 1;
        }
        if new.0 != old.0 {
            if old.0.contains("\"kind\": \"out_of_memory\"") {
                freed += 1;
            } else {
                bad.push(format!("{}:\n{}\n---\n{}", path.display(), new.0, old.0));
            }
        }
    }
    eprintln!(
        "{ran} run ({skipped} do not check), {lower} counted lower, {freed} finished that ran out of memory before; memory at the end {total_new} against {total_old}"
    );
    assert!(bad.is_empty(), "{}", bad.join("\n\n"));
}

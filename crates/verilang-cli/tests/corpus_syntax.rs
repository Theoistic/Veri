//! The corpus, as far as reading goes: setup files, parsing, print-then-parse,
//! canonical layout, and the reading errors of `corpus/errors/`
//! (implementation-guide.md section 9.1).
//!
//! Each test collects every failure and reports them together, with the case
//! name, the expected text and the actual text.

use std::fs;
use std::path::{Path, PathBuf};

use verilang_cli::parse_setup;
use verilang_core::library::UnitRegistry;
use verilang_core::syntax::{ERRORS, Phase, UnitNames, parse, parse_unit_body, print};

/// The folders of the corpus; `errors` is handled apart.
const FOLDERS: &[&str] = &[
    "core",
    "quantities",
    "search",
    "estimate",
    "tools",
    "prove",
    "algebra",
    "errors",
];

/// One corpus case.
struct Case {
    /// `folder/name`.
    id: String,
    folder: &'static str,
    /// The file name without its extension.
    name: String,
    program: String,
    expected: Option<String>,
    setup: Option<String>,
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

/// Every case, folder by folder, in name order.
fn cases() -> Vec<Case> {
    let root = corpus_root();
    let mut out = Vec::new();
    for &folder in FOLDERS {
        let dir = root.join(folder);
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
        for name in names {
            let at = |ext: &str| dir.join(format!("{name}.{ext}"));
            let optional = |ext: &str| {
                let p = at(ext);
                p.exists().then(|| read(&p))
            };
            out.push(Case {
                id: format!("{folder}/{name}"),
                folder,
                program: read(&at("veri")),
                expected: optional("expected"),
                setup: optional("setup"),
                name,
            });
        }
    }
    assert!(
        out.len() > 100,
        "the corpus looks empty: {} cases",
        out.len()
    );
    out
}

/// The unit spellings a case's program is read with: the built-in ones and
/// those of the `unit` lines of its setup file.
fn units_for(case: &Case) -> Result<UnitNames, String> {
    let mut names = UnitRegistry::new().unit_names();
    if let Some(text) = &case.setup {
        let setup = parse_setup(text).map_err(|e| format!("setup: {e}"))?;
        for line in &setup.units {
            let decl = parse_unit_body(&line.text, &names)
                .map_err(|d| format!("setup line {}: {d}", line.line))?;
            for s in &decl.spellings {
                names.add(s.as_str());
            }
        }
    }
    Ok(names)
}

fn report(what: &str, failures: &[String]) {
    assert!(
        failures.is_empty(),
        "{} {what}:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

fn block(label: &str, text: &str) -> String {
    let mut out = format!("  {label}:\n");
    for line in text.split('\n') {
        out.push_str("    |");
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[test]
fn every_setup_file_parses() {
    let mut failures = Vec::new();
    let mut seen = 0;
    for case in cases() {
        if let Some(text) = &case.setup {
            seen += 1;
            if let Err(e) = parse_setup(text) {
                failures.push(format!("{}.setup: {e}\n{}", case.id, block("text", text)));
            }
        }
    }
    assert!(seen > 0, "no setup files found");
    report("setup files do not parse", &failures);
}

#[test]
fn every_program_parses_and_survives_print_then_parse() {
    let mut failures = Vec::new();
    for case in cases().iter().filter(|c| c.folder != "errors") {
        let units = match units_for(case) {
            Ok(u) => u,
            Err(e) => {
                failures.push(format!("{}: {e}", case.id));
                continue;
            }
        };
        let tree = match parse(&case.program, &units) {
            Ok(t) => t,
            Err(d) => {
                failures.push(format!(
                    "{}: does not parse\n{}{}",
                    case.id,
                    block("program", &case.program),
                    block("error", &d.render(&case.program))
                ));
                continue;
            }
        };
        let printed = print(&tree);
        match parse(&printed, &units) {
            Err(d) => failures.push(format!(
                "{}: the printed program does not parse\n{}{}",
                case.id,
                block("printed", &printed),
                block("error", &d.render(&printed))
            )),
            Ok(again) => {
                if again != tree {
                    failures.push(format!(
                        "{}: parse(print(tree)) is another tree\n{}",
                        case.id,
                        block("printed", &printed)
                    ));
                }
                let reprinted = print(&again);
                if reprinted != printed {
                    failures.push(format!(
                        "{}: print(parse(print(tree))) differs from print(tree)\n{}{}",
                        case.id,
                        block("expected", &printed),
                        block("actual", &reprinted)
                    ));
                }
            }
        }
    }
    report("cases fail print-then-parse", &failures);
}

#[test]
fn every_program_is_stored_in_canonical_layout() {
    let mut failures = Vec::new();
    for case in cases().iter().filter(|c| c.folder != "errors") {
        let Ok(units) = units_for(case) else { continue };
        // A case that does not parse is reported by the test above.
        let Ok(tree) = parse(&case.program, &units) else {
            continue;
        };
        let printed = print(&tree);
        if printed != case.program {
            failures.push(format!(
                "{}: not in canonical layout\n{}{}",
                case.id,
                block("expected (as stored)", &case.program),
                block("actual (printed)", &printed)
            ));
        }
    }
    report("cases are not canonical", &failures);
}

/// The reading-phase error kind a case of `errors/` is named after: the
/// longest kind name whose hyphenated form is the file name or starts it
/// followed by `-`. `None` when that kind is not a reading error.
fn reading_kind_named(name: &str) -> Option<&'static str> {
    let named = ERRORS
        .iter()
        .filter(|row| {
            let hyphenated = row.name.replace('_', "-");
            name == hyphenated
                || name
                    .strip_prefix(hyphenated.as_str())
                    .is_some_and(|rest| rest.starts_with('-'))
        })
        .max_by_key(|row| row.name.len())?;
    (named.phase == Phase::Reading).then_some(named.name)
}

#[test]
fn reading_errors_print_as_expected() {
    let mut failures = Vec::new();
    let mut parse_failures = 0;
    for case in cases().iter().filter(|c| c.folder == "errors") {
        let Some(expected) = &case.expected else {
            failures.push(format!("{}: has no .expected file", case.id));
            continue;
        };
        let units = match units_for(case) {
            Ok(u) => u,
            Err(e) => {
                failures.push(format!("{}: {e}", case.id));
                continue;
            }
        };
        let kind = reading_kind_named(&case.name);
        match parse(&case.program, &units) {
            Ok(_) => {
                if let Some(kind) = kind {
                    failures.push(format!(
                        "{}: named after the reading error {kind}, but parses\n{}{}",
                        case.id,
                        block("program", &case.program),
                        block("expected", expected)
                    ));
                }
            }
            Err(d) => {
                parse_failures += 1;
                // The hint a session adds from the library, as it runs.
                let d = verilang_core::check::reading_hint(d, &case.program);
                let actual = format!("{}\n", d.render(&case.program));
                if &actual != expected {
                    failures.push(format!(
                        "{}: kind {}\n{}{}{}",
                        case.id,
                        d.kind.name(),
                        block("program", &case.program),
                        block("expected", expected),
                        block("actual", &actual)
                    ));
                }
            }
        }
    }
    assert!(parse_failures > 0, "no reading errors in corpus/errors");
    report("reading-error cases differ", &failures);
}

#[test]
fn reading_kind_names_are_found() {
    assert_eq!(reading_kind_named("slip-dollar"), Some("slip"));
    assert_eq!(reading_kind_named("unknown-unit"), Some("unknown_unit"));
    assert_eq!(reading_kind_named("expected-all"), Some("expected"));
    // `too_deep_calls` is a running error, longer than `too_deep`.
    assert_eq!(reading_kind_named("too-deep-calls"), None);
    assert_eq!(reading_kind_named("too-deep"), Some("too_deep"));
    assert_eq!(reading_kind_named("unknown-name"), None);
    assert_eq!(reading_kind_named("slipper"), None);
}

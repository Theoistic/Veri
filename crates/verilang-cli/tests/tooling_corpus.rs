//! `veri format` and `veri check` over the corpus (implementation-guide.md
//! section 9.1).
//!
//! - Every program outside `errors/` is stored in the canonical layout, so
//!   `format` gives it back unchanged and `format --check` accepts it.
//! - `format` gives the same text after the spacing is changed where the
//!   lexer allows: spaces doubled, spaces removed, lines joined, line feeds
//!   written as carriage return and line feed.
//! - `check` agrees with the corpus: for a case of `errors/` whose error is
//!   a reading or checking error it prints the expected text, which is what
//!   `run` prints; for any other case it prints `ok`, or the expected error
//!   when that error is reported before the program runs.
//!
//! Each test collects every failure and reports them together.

use std::fs;
use std::path::{Path, PathBuf};

use verilang_cli::{Exit, check_program, format_text, format_with_units, parse_setup};
use verilang_core::library::UnitRegistry;
use verilang_core::syntax::{Delivery, ERRORS, ErrorKind, Phase, UnitNames, lex, parse_unit_body};

/// One corpus case.
struct Case {
    id: String,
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
    assert!(!names.is_empty(), "the corpus folder {folder} is empty");
    names
        .into_iter()
        .map(|name| {
            let at = |ext: &str| dir.join(format!("{name}.{ext}"));
            let optional = |ext: &str| {
                let p = at(ext);
                p.exists().then(|| read(&p))
            };
            Case {
                id: format!("{folder}/{name}"),
                program: read(&at("veri")),
                expected: optional("expected"),
                setup: optional("setup"),
                name,
            }
        })
        .collect()
}

/// The folders outside `errors/`.
const PROGRAM_FOLDERS: &[&str] = &[
    "core",
    "quantities",
    "search",
    "estimate",
    "tools",
    "prove",
    "algebra-a1",
];

/// The unit spellings a case is read with: the built-in ones and those of
/// the `unit` lines of its setup file. The second value is true when the
/// setup declares units, which `veri format` cannot know.
fn units_for(case: &Case) -> (UnitNames, bool) {
    let mut names = UnitRegistry::new().unit_names();
    let mut host = false;
    if let Some(text) = &case.setup
        && let Ok(setup) = parse_setup(text)
    {
        for line in &setup.units {
            if let Ok(decl) = parse_unit_body(&line.text, &names) {
                for s in &decl.spellings {
                    names.add(s.as_str());
                    host = true;
                }
            }
        }
    }
    (names, host)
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
fn format_gives_every_program_back() {
    let mut failures = Vec::new();
    for folder in PROGRAM_FOLDERS {
        for case in cases(folder) {
            let (units, host) = units_for(&case);
            match format_with_units(&case.program, &units) {
                Ok(text) if text == case.program => {}
                Ok(text) => failures.push(format!(
                    "{}: formatted differently\n{}",
                    case.id,
                    block("formatted", &text)
                )),
                Err(d) => failures.push(format!(
                    "{}: does not parse\n{}",
                    case.id,
                    d.render(&case.program)
                )),
            }
            // What `veri format` and `veri format --check` use, with the
            // built-in units only.
            if !host && format_text(&case.program) != Ok(case.program.clone()) {
                failures.push(format!("{}: format --check does not accept it", case.id));
            }
        }
    }
    report("programs are not given back by format", &failures);
}

// -- Spacing mutations ---------------------------------------------------------------

/// The byte ranges of the tokens and comments of `text`, in order.
fn pieces(text: &str) -> Vec<(usize, usize)> {
    let Ok(tokens) = lex(text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for t in &tokens {
        for c in &t.comments {
            out.push((c.span.start as usize, c.span.end as usize));
        }
        if t.span.end > t.span.start {
            out.push((t.span.start as usize, t.span.end as usize));
        }
    }
    out.sort_unstable();
    out
}

/// The texts of the tokens of `text`, or `None` when it does not lex.
fn token_texts(text: &str) -> Option<Vec<String>> {
    let tokens = lex(text).ok()?;
    Some(
        tokens
            .iter()
            .map(|t| t.span.text(text).to_string())
            .collect(),
    )
}

/// The text with each gap between pieces replaced by `change(gap)`.
fn map_gaps(text: &str, mut change: impl FnMut(&str, usize) -> String) -> String {
    let mut out = String::new();
    let mut at = 0;
    for (i, (start, end)) in pieces(text).into_iter().enumerate() {
        out.push_str(&change(&text[at..start], i));
        out.push_str(&text[start..end]);
        at = end;
    }
    out.push_str(&change(&text[at..], usize::MAX));
    out
}

/// Every space between tokens doubled.
fn double_spaces(text: &str) -> String {
    map_gaps(text, |gap, _| gap.replace(' ', "  "))
}

/// Every line feed between tokens written as carriage return and line feed.
fn crlf(text: &str) -> String {
    map_gaps(text, |gap, _| gap.replace('\n', "\r\n"))
}

/// Gaps of spaces between tokens on one line removed where the tokens stay
/// the same.
fn strip_spaces(text: &str) -> String {
    let want = token_texts(text);
    let mut current = text.to_string();
    let mut i = 0;
    loop {
        let ranges = pieces(&current);
        let Some(&(start, _)) = ranges.get(i + 1) else {
            return current;
        };
        let end = ranges[i].1;
        let gap = &current[end..start];
        if !gap.is_empty() && gap.chars().all(|c| c == ' ' || c == '\t') {
            let candidate = format!("{}{}", &current[..end], &current[start..]);
            if token_texts(&candidate) == want && pieces(&candidate).len() == ranges.len() {
                current = candidate;
            }
        }
        i += 1;
    }
}

/// Line breaks between two tokens joined into one space, where the gap holds
/// no comment and no blank line.
fn join_lines(text: &str) -> String {
    let ranges = pieces(text);
    let comment_starts: Vec<usize> = ranges
        .iter()
        .filter(|(s, _)| text[*s..].starts_with("--"))
        .map(|(s, _)| *s)
        .collect();
    let _ = comment_starts;
    map_gaps(text, |gap, i| {
        let next_is_comment = ranges
            .get(i)
            .is_some_and(|(s, _)| text[*s..].starts_with("--"));
        let prev_is_comment = i
            .checked_sub(1)
            .and_then(|p| ranges.get(p))
            .is_some_and(|(s, _)| text[*s..].starts_with("--"));
        let newlines = gap.matches('\n').count();
        if i == 0 || i == usize::MAX || next_is_comment || prev_is_comment || newlines != 1 {
            gap.to_string()
        } else {
            " ".to_string()
        }
    })
}

/// A change of spacing, with its name.
type Mutation = (&'static str, fn(&str) -> String);

#[test]
fn format_undoes_changed_spacing() {
    let mutations: [Mutation; 5] = [
        ("spaces doubled", double_spaces),
        ("spaces removed", strip_spaces),
        ("lines joined", join_lines),
        ("lines joined, spaces removed", |t| {
            strip_spaces(&join_lines(t))
        }),
        ("carriage returns", crlf),
    ];
    let mut failures = Vec::new();
    let mut changed = 0;
    for folder in PROGRAM_FOLDERS {
        for case in cases(folder) {
            let (units, _) = units_for(&case);
            if format_with_units(&case.program, &units).as_deref() != Ok(case.program.as_str()) {
                // Reported by the test above.
                continue;
            }
            for (what, mutate) in mutations {
                let mutated = mutate(&case.program);
                if mutated != case.program {
                    changed += 1;
                }
                match format_with_units(&mutated, &units) {
                    Ok(text) if text == case.program => {}
                    Ok(text) => failures.push(format!(
                        "{} ({what}): formatted differently\n{}{}",
                        case.id,
                        block("changed", &mutated),
                        block("formatted", &text)
                    )),
                    Err(d) => failures.push(format!(
                        "{} ({what}): does not parse\n{}{}",
                        case.id,
                        block("changed", &mutated),
                        d.render(&mutated)
                    )),
                }
            }
        }
    }
    assert!(changed > 500, "the mutations changed only {changed} texts");
    report("changed spacing is not undone", &failures);
}

#[test]
fn mutations_do_what_they_say() {
    assert_eq!(
        double_spaces("let x = 1 -- a b\n"),
        "let  x  =  1  -- a b\n"
    );
    assert_eq!(strip_spaces("let x = 1 + f(a, b)\n"), "let x=1+f(a,b)\n");
    assert_eq!(strip_spaces("answer a - -b\n"), "answer a- -b\n");
    assert_eq!(strip_spaces("answer \"a b\"\n"), "answer\"a b\"\n");
    assert_eq!(
        join_lines("let x = 1\nanswer x  -- c\n-- d\ncheck x\n"),
        "let x = 1 answer x  -- c\n-- d\ncheck x\n"
    );
    assert_eq!(crlf("answer 1\n"), "answer 1\r\n");
}

// -- veri check ---------------------------------------------------------------------

/// The error kind a case of `errors/` is named after (as in `corpus.rs`).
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

/// `veri check` on a case, with its setup file.
fn check_case(case: &Case) -> (String, Exit) {
    let setup_name = format!("{}.setup", case.name);
    let out = check_program(
        &case.program,
        case.setup.as_deref().map(|s| (setup_name.as_str(), s)),
    );
    (out.stdout, out.exit)
}

/// `check` on every case of `folder`: `ok`, or the expected error.
fn check_folder(folder: &str) {
    let mut failures = Vec::new();
    for case in cases(folder) {
        let Some(expected) = &case.expected else {
            continue;
        };
        let (out, exit) = check_case(&case);
        let expected_error = expected.starts_with("error");
        let fine = (out == "ok\n" && exit == Exit::Success)
            || (expected_error && out == *expected && exit == Exit::Failure);
        if !fine {
            failures.push(format!(
                "{}\n{}{}",
                case.id,
                block("expected ok or", expected),
                block("check printed", &out)
            ));
        }
    }
    report(
        &format!("cases of {folder}/ are not accepted by check"),
        &failures,
    );
}

#[test]
fn check_core() {
    check_folder("core");
}

#[test]
fn check_quantities() {
    check_folder("quantities");
}

#[test]
fn check_search() {
    check_folder("search");
}

#[test]
fn check_estimate() {
    check_folder("estimate");
}

#[test]
fn check_tools() {
    check_folder("tools");
}

#[test]
fn check_prove() {
    check_folder("prove");
}

#[test]
fn check_algebra_a1() {
    check_folder("algebra-a1");
}

/// The deliveries whose error cases the checker must already give.
fn delivered(d: Delivery) -> bool {
    !matches!(d, Delivery::StageA2)
}

#[test]
fn check_errors() {
    let mut failures = Vec::new();
    let mut compared = 0;
    for case in cases("errors") {
        let (Some(expected), Some(kind)) = (&case.expected, kind_of_case(&case.name)) else {
            continue;
        };
        let info = kind.info();
        if !delivered(info.delivery) {
            continue;
        }
        let (out, exit) = check_case(&case);
        let ok = match info.phase {
            Phase::Reading | Phase::Checking => {
                compared += 1;
                out == *expected && exit == Exit::Failure
            }
            // Found when the program runs, or before it runs when its
            // arguments are literals.
            Phase::Running => {
                (out == "ok\n" && exit == Exit::Success)
                    || (out == *expected && exit == Exit::Failure)
            }
        };
        if !ok {
            failures.push(format!(
                "{} ({:?} error {})\n{}{}",
                case.id,
                info.phase,
                info.name,
                block("expected", expected),
                block("check printed", &out)
            ));
        }
    }
    assert!(compared > 20, "only {compared} reading and checking cases");
    report("cases of errors/ disagree with check", &failures);
}

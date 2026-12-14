//! The repository rules, as tests (implementation guide, sections 3 and 10).
//!
//! | Test | Fails when |
//! | --- | --- |
//! | `no_third_party` | `Cargo.lock` lists anything but the two workspace crates, or a build script exists |
//! | `module_layering` | A top-level module of `verilang-core` names a path outside its row in the table of section 2.2 |
//! | `forbidden_api` | `verilang-core` names one of the `std` modules listed in section 3 |
//! | `grammar_is_current` | A committed grammar file (`grammar/veri.gbnf`, `grammar/veri.ebnf`, `veri-vscode/syntaxes/veri.tmLanguage.json`) differs from what `veri grammar` prints; `VERI_BLESS=1` rewrites them |
//!
//! Each rule is a function from text to a list of violations, so that the
//! tests at the end of this file can show it catching what it must catch.

use std::fs;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- the rules

/// The two crates of the workspace. `Cargo.lock` may list nothing else.
const WORKSPACE_CRATES: &[&str] = &["verilang-cli", "verilang-core"];

/// The leaf modules of `verilang-core`: they import nothing, and every
/// module may import them.
const LEAVES: &[&str] = &["unicode", "fixed_hash"];

/// The modules that import `num`, `syntax`, the leaves and each other.
const RUN: &[&str] = &[
    "types", "value", "truth", "engine", "check", "eval", "library", "search", "prove", "formula",
    "host", "report", "budget", "evidence",
];

/// The mathematics: algebra, calculus and numerical estimation. It imports
/// what the run modules import, the run modules themselves and `session`
/// (its tests run programs). Only the free modules import it, so the rest of
/// the interpreter reaches it through the `MathEngine` trait alone.
const MATH: &str = "math";

/// The modules that may import anything.
const FREE: &[&str] = &["session", "testkit"];

/// What a top-level module of `verilang-core` may import from, itself aside.
/// `None` means the module is not in the table of section 2.2.
///
/// Every module may also name `testkit`. It is compiled only for tests and
/// behind the feature `testkit`, so code outside tests that names it does not
/// build; what is left is a test using the seeded generator.
fn may_import(module: &str) -> Option<Vec<&'static str>> {
    let mut allowed = may_import_outside_tests(module)?;
    if !allowed.contains(&"testkit") {
        allowed.push("testkit");
    }
    Some(allowed)
}

/// The table of section 2.2 itself.
fn may_import_outside_tests(module: &str) -> Option<Vec<&'static str>> {
    let all = || {
        let mut all = vec!["num", "syntax"];
        all.extend(LEAVES);
        all.extend(RUN);
        all.push(MATH);
        all.extend(FREE);
        all
    };
    if LEAVES.contains(&module) {
        Some(Vec::new())
    } else if module == "num" || module == "syntax" {
        Some(LEAVES.to_vec())
    } else if RUN.contains(&module) {
        let mut allowed = vec!["num", "syntax"];
        allowed.extend(LEAVES);
        allowed.extend(RUN);
        Some(allowed)
    } else if module == MATH {
        let mut allowed = vec!["num", "syntax", "session"];
        allowed.extend(LEAVES);
        allowed.extend(RUN);
        Some(allowed)
    } else if FREE.contains(&module) {
        Some(all())
    } else {
        None
    }
}

/// Paths under `std` that `verilang-core` may not name.
/// `std::os` is here because it reaches the same things by another road.
const FORBIDDEN: &[&[&str]] = &[
    &["std", "fs"],
    &["std", "net"],
    &["std", "process"],
    &["std", "time"],
    &["std", "env"],
    &["std", "os"],
    &["std", "thread", "sleep"],
];

// ------------------------------------------------------------ reading Rust

/// Source text with every comment and the inside of every text and character
/// literal blanked out. Line breaks are kept, so line numbers still hold.
fn strip(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let blank = |out: &mut String, c: char| out.push(if c == '\n' { '\n' } else { ' ' });
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                out.push(' ');
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("  ");
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    blank(&mut out, chars[i]);
                    i += 1;
                }
            }
        } else if c == 'r'
            && (i == 0 || !is_ident(chars[i - 1]) || chars[i - 1] == 'b')
            && raw_text_start(&chars, i).is_some()
        {
            let hashes = raw_text_start(&chars, i).unwrap_or(0);
            // r, the hashes and the opening quote
            for _ in 0..hashes + 2 {
                out.push(' ');
            }
            i += hashes + 2;
            while i < chars.len() {
                if chars[i] == '"' && (1..=hashes).all(|k| chars.get(i + k) == Some(&'#')) {
                    for _ in 0..hashes + 1 {
                        out.push(' ');
                    }
                    i += hashes + 1;
                    break;
                }
                blank(&mut out, chars[i]);
                i += 1;
            }
        } else if c == '"' {
            out.push(' ');
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    blank(&mut out, chars[i]);
                    i += 1;
                }
                blank(&mut out, chars[i]);
                i += 1;
            }
            out.push(' ');
            i += 1;
        } else if c == '\'' && next == Some('\\') {
            // An escaped character literal: blank up to the closing quote.
            out.push(' ');
            i += 1;
            while i < chars.len() && chars[i] != '\'' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    out.push(' ');
                    i += 1;
                }
                blank(&mut out, chars[i]);
                i += 1;
            }
            out.push(' ');
            i += 1;
        } else if c == '\'' && chars.get(i + 2) == Some(&'\'') {
            // A one-character literal. Anything else after a quote is a lifetime.
            out.push_str("   ");
            i += 3;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// If a raw text literal starts at `chars[i]`, which is an `r`, the number
/// of `#` marks it uses.
fn raw_text_start(chars: &[char], i: usize) -> Option<usize> {
    let mut hashes = 0;
    while chars.get(i + 1 + hashes) == Some(&'#') {
        hashes += 1;
    }
    (chars.get(i + 1 + hashes) == Some(&'"')).then_some(hashes)
}

#[derive(Debug)]
struct Token {
    text: String,
    line: usize,
    ident: bool,
}

/// The names and marks of stripped source. `::` is one token; every other
/// mark is a token of one character.
fn tokens(stripped: &str) -> Vec<Token> {
    let chars: Vec<char> = stripped.chars().collect();
    let mut out = Vec::new();
    let mut line = 1;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            // A raw name such as r#type names the same thing as type.
            let text: String = chars[start..i].iter().collect();
            if text == "r" && chars.get(i) == Some(&'#') {
                i += 1;
                continue;
            }
            out.push(Token {
                text,
                line,
                ident: true,
            });
        } else if c == ':' && chars.get(i + 1) == Some(&':') {
            out.push(Token {
                text: "::".into(),
                line,
                ident: false,
            });
            i += 2;
        } else {
            out.push(Token {
                text: c.to_string(),
                line,
                ident: false,
            });
            i += 1;
        }
    }
    out
}

/// One path a file names, with a `use` group written out: `use a::{b, c::d}`
/// names `a::b` and `a::c::d`.
#[derive(Debug, PartialEq)]
struct Named {
    segments: Vec<String>,
    line: usize,
    /// The path ends in `*`.
    glob: bool,
    /// The path is followed by `as`.
    renamed: bool,
}

/// Reads the path tree that starts at `toks[*i]` and adds each path it names.
fn path_tree(
    toks: &[Token],
    i: &mut usize,
    mut prefix: Vec<String>,
    line: usize,
    out: &mut Vec<Named>,
) {
    loop {
        let Some(tok) = toks.get(*i) else {
            out.push(Named {
                segments: prefix,
                line,
                glob: false,
                renamed: false,
            });
            return;
        };
        if tok.ident {
            // `self` in a group names the path so far.
            if !(tok.text == "self" && !prefix.is_empty()) {
                prefix.push(tok.text.clone());
            }
            *i += 1;
            if toks.get(*i).is_some_and(|t| t.text == "::") {
                *i += 1;
                continue;
            }
            let renamed = toks.get(*i).is_some_and(|t| t.text == "as");
            if renamed {
                *i += 2;
            }
            out.push(Named {
                segments: prefix,
                line,
                glob: false,
                renamed,
            });
            return;
        } else if tok.text == "{" {
            *i += 1;
            loop {
                match toks.get(*i).map(|t| t.text.as_str()) {
                    None => return,
                    Some("}") => {
                        *i += 1;
                        return;
                    }
                    Some(",") => *i += 1,
                    Some(_) => {
                        let before = *i;
                        path_tree(toks, i, prefix.clone(), line, out);
                        if *i == before {
                            *i += 1;
                        }
                    }
                }
            }
        } else if tok.text == "*" {
            *i += 1;
            out.push(Named {
                segments: prefix,
                line,
                glob: true,
                renamed: false,
            });
            return;
        } else {
            out.push(Named {
                segments: prefix,
                line,
                glob: false,
                renamed: false,
            });
            return;
        }
    }
}

/// The words of Rust that are never a part of a path, so that a `::` after
/// one of them begins a path.
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern", "false",
    "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
    "return", "static", "struct", "trait", "true", "type", "unsafe", "use", "where", "while",
    "yield",
];

/// Every path in `toks` that starts at one of `roots`, with the position of
/// its first token. A name directly after `::` continues another path and
/// starts none, except after a leading `::`, as in `::std::fs`.
fn named_paths(toks: &[Token], roots: &[&str]) -> Vec<(usize, Named)> {
    let mut out = Vec::new();
    for (at, tok) in toks.iter().enumerate() {
        if !tok.ident || !roots.contains(&tok.text.as_str()) {
            continue;
        }
        // `a::std` continues a path; `use ::std` and `return ::std` start one.
        let continues = at >= 2
            && toks[at - 1].text == "::"
            && (toks[at - 2].text == ">"
                || (toks[at - 2].ident && !KEYWORDS.contains(&toks[at - 2].text.as_str())));
        // `pub(crate)` and `pub(super)` are visibility, not a path.
        let visibility = at >= 2
            && toks[at - 1].text == "("
            && toks[at - 2].text == "pub"
            && toks.get(at + 1).is_some_and(|next| next.text == ")");
        if continues || visibility {
            continue;
        }
        let mut i = at;
        let mut found = Vec::new();
        path_tree(toks, &mut i, Vec::new(), tok.line, &mut found);
        out.extend(found.into_iter().map(|named| (at, named)));
    }
    out
}

/// For each token, how many inline `mod name { … }` blocks it is inside.
fn inline_module_depth(toks: &[Token]) -> Vec<usize> {
    let mut depths = Vec::with_capacity(toks.len());
    let mut braces = 0usize;
    let mut opened_at: Vec<usize> = Vec::new();
    for (i, tok) in toks.iter().enumerate() {
        if tok.text == "{" {
            let is_module = i >= 2 && toks[i - 1].ident && toks[i - 2].text == "mod";
            if is_module {
                opened_at.push(braces);
            }
            braces += 1;
            depths.push(opened_at.len());
        } else if tok.text == "}" {
            braces = braces.saturating_sub(1);
            depths.push(opened_at.len());
            if opened_at.last() == Some(&braces) {
                opened_at.pop();
            }
        } else {
            depths.push(opened_at.len());
        }
    }
    depths
}

// ------------------------------------------------------------- the checkers

/// The violations of the import rules in one file of `verilang-core/src`.
/// `relative` is its path under `src`, with `/` between the parts.
fn layering_violations(relative: &str, source: &str) -> Vec<String> {
    let parts: Vec<&str> = relative.split('/').collect();
    if parts == ["lib.rs"] {
        // The crate root declares and re-exports; it is in no row.
        return Vec::new();
    }
    let module = parts[0].trim_end_matches(".rs");
    let Some(allowed) = may_import(module) else {
        return vec![format!(
            "{relative}: the module `{module}` is not in the table of implementation-guide.md section 2.2"
        )];
    };
    // How many `super::` steps stay inside the top-level module.
    let file_depth = match parts.last() {
        Some(&"mod.rs") => parts.len() - 2,
        _ => parts.len() - 1,
    };

    let toks = tokens(&strip(source));
    let inline = inline_module_depth(&toks);
    let mut out = Vec::new();
    for (at, named) in named_paths(&toks, &["crate", "super", "verilang_core"]) {
        let line = named.line;
        let root = named.segments[0].as_str();
        if root == "verilang_core" {
            out.push(format!(
                "{relative}:{line}: names the crate from inside it; write a crate:: path"
            ));
            continue;
        }
        if root == "super" {
            let steps = named.segments.iter().take_while(|s| *s == "super").count();
            if steps > file_depth + inline[at] {
                out.push(format!(
                    "{relative}:{line}: `super` leaves the module `{module}`; write a crate:: path"
                ));
            }
            continue;
        }
        match named.segments.get(1) {
            None => out.push(format!(
                "{relative}:{line}: names the whole crate; name the module it imports from"
            )),
            Some(target) if target == module => {}
            Some(target) if allowed.contains(&target.as_str()) => {}
            Some(target) => out.push(format!(
                "{relative}:{line}: `{module}` may not import `crate::{target}`"
            )),
        }
    }
    out
}

/// The uses of a forbidden `std` path in one file.
fn forbidden_violations(relative: &str, source: &str) -> Vec<String> {
    let toks = tokens(&strip(source));
    let mut out = Vec::new();
    for (_, named) in named_paths(&toks, &["std"]) {
        let line = named.line;
        let path = named.segments.join("::");
        let segments: Vec<&str> = named.segments.iter().map(String::as_str).collect();
        for forbidden in FORBIDDEN {
            let reaches = segments.starts_with(forbidden);
            // `std::*` and `std::thread::*` bring a forbidden name in unseen.
            let brings_in = named.glob && forbidden.starts_with(&segments);
            // `std as s` and `std::thread as t` would hide a later use.
            let hides = named.renamed
                && forbidden.len() > segments.len()
                && forbidden.starts_with(&segments);
            if reaches || brings_in || hides {
                let how = if reaches { "names" } else { "opens the way to" };
                out.push(format!(
                    "{relative}:{line}: `{path}` {how} `{}`",
                    forbidden.join("::")
                ));
                break;
            }
        }
    }
    // `use std::thread;` and then `thread::sleep`.
    for window in toks.windows(3) {
        if window[0].text == "thread" && window[1].text == "::" && window[2].text == "sleep" {
            let line = window[0].line;
            let message = format!("{relative}:{line}: names `std::thread::sleep`");
            if !out
                .iter()
                .any(|m| m.starts_with(&format!("{relative}:{line}:")))
            {
                out.push(message);
            }
        }
    }
    out
}

/// What is wrong with the text of a `Cargo.lock`.
fn lock_violations(lock: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut names = Vec::new();
    let mut in_package = false;
    for line in lock.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[[package]]";
        } else if in_package {
            if let Some(name) = line.strip_prefix("name = ") {
                names.push(name.trim_matches('"').to_string());
            } else if line.starts_with("source = ") {
                out.push(format!(
                    "Cargo.lock: a package comes from outside the workspace: {line}"
                ));
            }
        }
    }
    names.sort();
    if names != WORKSPACE_CRATES {
        out.push(format!(
            "Cargo.lock lists {names:?}; it must list exactly {WORKSPACE_CRATES:?}"
        ));
    }
    out
}

/// What in a `Cargo.toml` would run a build script.
fn manifest_violations(relative: &str, manifest: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (number, line) in manifest.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if let Some((key, value)) = line.split_once('=')
            && key.trim() == "build"
            && value.trim() != "false"
        {
            out.push(format!("{relative}:{}: names a build script", number + 1));
        }
    }
    out
}

// ---------------------------------------------------------------- the files

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// Every file under `dir` with this file name or this extension, in a fixed
/// order. `target` folders are skipped.
fn files(dir: &Path, wanted: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        let entries =
            fs::read_dir(&next).unwrap_or_else(|e| panic!("cannot list {}: {e}", next.display()));
        for entry in entries {
            let path = entry
                .unwrap_or_else(|e| panic!("cannot list {}: {e}", next.display()))
                .path();
            if path.is_dir() {
                if path
                    .file_name()
                    .is_some_and(|n| n != "target" && n != ".git")
                {
                    pending.push(path);
                }
            } else if wanted(&path) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

fn relative(path: &Path, base: &Path) -> String {
    let rest = path.strip_prefix(base).unwrap_or(path);
    rest.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn is_rust(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "rs")
}

fn report(rule: &str, violations: Vec<String>) {
    assert!(
        violations.is_empty(),
        "{rule}: {} violation(s)\n  {}",
        violations.len(),
        violations.join("\n  ")
    );
}

// ---------------------------------------------------------------- the tests

#[test]
fn no_third_party() {
    let root = repo_root();
    let mut violations = lock_violations(&read(&root.join("Cargo.lock")));
    for script in files(&root, &|p| p.file_name().is_some_and(|n| n == "build.rs")) {
        violations.push(format!(
            "{}: a build script exists",
            relative(&script, &root)
        ));
    }
    for manifest in files(&root, &|p| p.file_name().is_some_and(|n| n == "Cargo.toml")) {
        violations.extend(manifest_violations(
            &relative(&manifest, &root),
            &read(&manifest),
        ));
    }
    report("no_third_party", violations);
}

#[test]
fn module_layering() {
    let src = repo_root().join("crates").join("verilang-core").join("src");
    let sources = files(&src, &is_rust);
    assert!(
        sources.len() > 20,
        "found only {} files under {}",
        sources.len(),
        src.display()
    );
    let mut violations = Vec::new();
    for path in sources {
        violations.extend(layering_violations(&relative(&path, &src), &read(&path)));
    }
    report("module_layering", violations);
}

#[test]
fn forbidden_api() {
    let root = repo_root();
    let mut violations = Vec::new();
    let dir = root.join("crates").join("verilang-core");
    let sources = files(&dir, &is_rust);
    assert!(
        !sources.is_empty(),
        "found no files under {}",
        dir.display()
    );
    for path in sources {
        violations.extend(forbidden_violations(&relative(&path, &root), &read(&path)));
    }
    report("forbidden_api", violations);
}

// ------------------------------------------- the rules catch what they must

/// The committed grammar files are what the tables generate
/// (implementation-guide.md section 10). `VERI_BLESS=1` rewrites them.
#[test]
fn grammar_is_current() {
    let root = repo_root();
    let bless = std::env::var("VERI_BLESS").is_ok_and(|v| v == "1");
    let mut stale = Vec::new();
    for (form, path) in verilang_cli::committed() {
        let want = verilang_cli::grammar_text(form);
        if path.ends_with(".gbnf") {
            assert!(
                want.lines().all(|line| !line.trim_end().ends_with("::=")),
                "llama.cpp needs a quoted empty string for empty productions"
            );
        }
        let file = root.join(&path);
        if fs::read_to_string(&file).ok().as_deref() == Some(want.as_str()) {
            continue;
        }
        if bless {
            if let Some(dir) = file.parent() {
                fs::create_dir_all(dir)
                    .unwrap_or_else(|e| panic!("cannot create {}: {e}", dir.display()));
            }
            fs::write(&file, want).unwrap_or_else(|e| panic!("cannot write {path}: {e}"));
        } else {
            stale.push(format!(
                "{path} differs from `veri grammar`; run with VERI_BLESS=1 to rewrite it"
            ));
        }
    }
    report("grammar_is_current", stale);
}

fn layering(relative: &str, source: &str) -> usize {
    layering_violations(relative, source).len()
}

fn forbidden(source: &str) -> usize {
    forbidden_violations("x.rs", source).len()
}

#[test]
fn layering_allows_what_the_table_allows() {
    assert_eq!(
        layering(
            "eval/call.rs",
            "use crate::num::Rat;\nuse crate::syntax::Span;"
        ),
        0
    );
    assert_eq!(
        layering(
            "eval/call.rs",
            "use crate::{library::table, value::Value, unicode};"
        ),
        0
    );
    assert_eq!(
        layering(
            "num/nat.rs",
            "use crate::fixed_hash::Hasher;\nuse super::int::Int;"
        ),
        0
    );
    assert_eq!(
        layering(
            "syntax/lexer.rs",
            "use crate::unicode;\nuse crate::syntax::span::Span;"
        ),
        0
    );
    assert_eq!(
        layering("syntax/parser/expr.rs", "use super::super::token::Token;"),
        0
    );
    assert_eq!(
        layering(
            "session.rs",
            "use crate::{eval, check, num, syntax, testkit};"
        ),
        0
    );
    assert_eq!(layering("lib.rs", "pub use crate::session::Session;"), 0);
    // The mathematics imports the run modules, the leaves, `session` and itself.
    assert_eq!(
        layering(
            "math/mod.rs",
            "use crate::engine::MathEngine;\nuse crate::{formula::Formula, num::Rat, unicode};"
        ),
        0
    );
    assert_eq!(layering("math/tests.rs", "use crate::session::Session;"), 0);
    assert_eq!(
        layering("math/algebra/linear.rs", "use crate::math::algebra::R;"),
        0
    );
    assert_eq!(
        layering("session.rs", "fn f() { crate::math::engine(); }"),
        0
    );
    // A name inside a comment or a text is not a path.
    assert_eq!(
        layering(
            "num/nat.rs",
            "// see crate::syntax\nconst S: &str = \"crate::eval\";"
        ),
        0
    );
    assert_eq!(
        layering(
            "num/nat.rs",
            "/* crate::eval /* crate::check */ */ fn f() {}"
        ),
        0
    );
    // `super` inside an inline module reaches the file's own module.
    assert_eq!(layering("budget.rs", "mod tests { use super::*; }"), 0);
    assert_eq!(
        layering(
            "num/nat.rs",
            "mod tests { mod deep { use super::super::Nat; } }"
        ),
        0
    );
}

#[test]
fn layering_catches_each_way_out() {
    // A plain path, in a `use` and in an expression.
    assert_eq!(layering("num/nat.rs", "use crate::syntax::Span;"), 1);
    assert_eq!(
        layering("num/nat.rs", "fn f() { let x = crate::eval::run(); }"),
        1
    );
    assert_eq!(layering("syntax/lexer.rs", "use crate::num::Nat;"), 1);
    assert_eq!(
        layering(
            "syntax/parser/expr.rs",
            "use crate::library::unit_table::UNITS;"
        ),
        1
    );
    assert_eq!(
        layering("unicode/mod.rs", "use crate::fixed_hash::Hasher;"),
        1
    );
    assert_eq!(layering("fixed_hash.rs", "use crate::unicode::VERSION;"), 1);
    assert_eq!(layering("eval/mod.rs", "use crate::session::Session;"), 1);
    // Only the free modules reach the mathematics by a path.
    assert_eq!(layering("eval/estimate.rs", "use crate::math::Engine;"), 1);
    assert_eq!(
        layering("engine.rs", "fn f() { crate::math::engine(); }"),
        1
    );
    assert_eq!(layering("num/nat.rs", "use crate::math;"), 1);
    assert_eq!(layering("syntax/lexer.rs", "use crate::math::Engine;"), 1);
    assert_eq!(layering("math/mod.rs", "use crate::testkit::Rng;"), 0);
    // Any module's tests may use the test kit.
    assert_eq!(layering("value.rs", "use crate::testkit::Rng;"), 0);
    assert_eq!(
        layering("num/tests.rs", "use crate::testkit::{Rng, property};"),
        0
    );
    // Visibility is not a path.
    assert_eq!(
        layering(
            "syntax/span.rs",
            "pub(crate) const A: u8 = 1; pub(super) fn f() {}"
        ),
        0
    );
    assert_eq!(
        layering("syntax/span.rs", "pub(crate) use crate::num::Nat;"),
        1
    );
    // Groups, nested groups, renames and spaces.
    assert_eq!(
        layering("num/nat.rs", "use crate::{unicode, syntax::Span};"),
        1
    );
    assert_eq!(
        layering(
            "num/nat.rs",
            "use crate::{unicode, {eval, check::{self, infer}}};"
        ),
        3
    );
    assert_eq!(layering("num/nat.rs", "use crate :: syntax as s;"), 1);
    assert_eq!(layering("num/nat.rs", "use crate\n    ::syntax;"), 1);
    assert_eq!(layering("num/nat.rs", "pub(in crate::syntax) fn f() {}"), 1);
    // The whole crate, by glob or by name.
    assert_eq!(layering("num/nat.rs", "use crate::*;"), 1);
    assert_eq!(layering("num/nat.rs", "use crate as root;"), 1);
    assert_eq!(
        layering("num/nat.rs", "use verilang_core::syntax::Span;"),
        1
    );
    assert_eq!(
        layering("num/nat.rs", "fn f() { ::verilang_core::eval::run() }"),
        1
    );
    // A name the crate root re-exports is not a module of the table.
    assert_eq!(layering("num/nat.rs", "use crate::Session;"), 1);
    // `super` that climbs out of the top-level module.
    assert_eq!(layering("types.rs", "use super::num::Nat;"), 1);
    assert_eq!(layering("num/mod.rs", "use super::syntax::Span;"), 1);
    assert_eq!(layering("num/nat.rs", "use super::super::syntax::Span;"), 1);
    assert_eq!(
        layering("num/nat.rs", "mod tests { use super::super::super::eval; }"),
        1
    );
    assert_eq!(
        layering("num/nat.rs", "mod a { } use super::super::eval;"),
        1
    );
    // A macro body and a raw name.
    assert_eq!(
        layering(
            "num/nat.rs",
            "macro_rules! m { () => { $crate::eval::run() } }"
        ),
        1
    );
    assert_eq!(layering("num/nat.rs", "use crate::r#syntax::Span;"), 1);
    // A text or a character literal before the path does not hide it.
    assert_eq!(
        layering(
            "num/nat.rs",
            "const Q: char = '\"'; use crate::syntax::Span;"
        ),
        1
    );
    assert_eq!(
        layering(
            "num/nat.rs",
            "const Q: &str = r#\"a \" b\"#; use crate::syntax::Span;"
        ),
        1
    );
    assert_eq!(
        layering(
            "num/nat.rs",
            "fn f<'a>(x: &'a str) {} use crate::syntax::Span;"
        ),
        1
    );
    assert_eq!(
        layering(
            "num/nat.rs",
            "const Q: &str = \"\\\\\"; use crate::syntax::Span;"
        ),
        1
    );
    // A module the table does not have.
    assert_eq!(layering("extra/mod.rs", ""), 1);
    assert_eq!(layering("extra.rs", ""), 1);
}

#[test]
fn forbidden_allows_the_rest_of_std() {
    assert_eq!(
        forbidden(
            "use std::collections::BTreeMap;\nuse std::rc::Rc;\nuse std::fmt::{self, Write};"
        ),
        0
    );
    assert_eq!(
        forbidden("use std::thread::spawn;\nuse std::panic::catch_unwind;"),
        0
    );
    assert_eq!(
        forbidden("// std::fs is not for this crate\nconst S: &str = \"std::env\";"),
        0
    );
    assert_eq!(forbidden("fn fs() {} fn time() {} mod env {}"), 0);
}

#[test]
fn forbidden_catches_each_way_in() {
    for module in ["fs", "net", "process", "time", "env", "os"] {
        assert_eq!(forbidden(&format!("use std::{module};")), 1, "{module}");
        assert_eq!(
            forbidden(&format!("use std::{module}::Thing;")),
            1,
            "{module}"
        );
        assert_eq!(
            forbidden(&format!("fn f() {{ std::{module}::thing(); }}")),
            1,
            "{module}"
        );
        assert_eq!(
            forbidden(&format!("use std::{{rc::Rc, {module}}};")),
            1,
            "{module}"
        );
        assert_eq!(
            forbidden(&format!("use std::{{rc::Rc, {module}::{{self, Thing}}}};")),
            2,
            "{module}"
        );
        assert_eq!(
            forbidden(&format!("use ::std::{module} as other;")),
            1,
            "{module}"
        );
        assert_eq!(forbidden(&format!("use std :: {module};")), 1, "{module}");
        assert_eq!(forbidden(&format!("use std\n::{module};")), 1, "{module}");
        assert_eq!(
            forbidden(&format!("type T = Vec<std::{module}::Thing>;")),
            1,
            "{module}"
        );
    }
    assert_eq!(forbidden("use std::thread::sleep;"), 1);
    assert_eq!(forbidden("use std::thread::{spawn, sleep};"), 1);
    assert_eq!(forbidden("fn f() { std::thread::sleep(d); }"), 1);
    assert_eq!(
        forbidden("use std::thread;\nfn f() { thread::sleep(d); }"),
        1
    );
    // Globs and renames that would hide a later use.
    assert_eq!(forbidden("use std::*;"), 1);
    assert_eq!(forbidden("use std::thread::*;"), 1);
    assert_eq!(forbidden("use std as s;"), 1);
    assert_eq!(forbidden("extern crate std as s;"), 1);
    assert_eq!(forbidden("use std::thread as t;"), 1);
    assert_eq!(forbidden("use std::{thread as t};"), 1);
    assert_eq!(forbidden("use std::{self as s};"), 1);
    // The windows-only and unix-only roads to the file system.
    assert_eq!(forbidden("use std::os::windows::fs::OpenOptionsExt;"), 1);
}

#[test]
fn lock_and_manifest_rules() {
    let ours = "version = 4\n\n[[package]]\nname = \"verilang-cli\"\nversion = \"0.0.0\"\ndependencies = [\n \"verilang-core\",\n]\n\n[[package]]\nname = \"verilang-core\"\nversion = \"0.0.0\"\n";
    assert_eq!(lock_violations(ours), Vec::<String>::new());
    let with_serde = format!(
        "{ours}\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n"
    );
    assert_eq!(lock_violations(&with_serde).len(), 2);
    let with_path_crate = format!("{ours}\n[[package]]\nname = \"helper\"\nversion = \"0.1.0\"\n");
    assert_eq!(lock_violations(&with_path_crate).len(), 1);
    assert_eq!(lock_violations("version = 4\n").len(), 1);

    assert_eq!(
        manifest_violations("Cargo.toml", "[package]\nname = \"x\"\nbuild = \"gen.rs\"").len(),
        1
    );
    assert_eq!(
        manifest_violations("Cargo.toml", "[package]\nbuild=\"build.rs\" # why").len(),
        1
    );
    assert_eq!(
        manifest_violations("Cargo.toml", "[package]\nbuild = false\n# build = \"x\"").len(),
        0
    );
}

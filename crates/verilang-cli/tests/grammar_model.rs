//! The generation profile of the grammar (`veri grammar --model`) on the
//! corpus and the examples: every program that reads, formatted, without
//! comments and with each statement on one line, is accepted, and a
//! llama.cpp-style sampler holds few stacks while reading it
//! (implementation-guide.md section 5.4).
//!
//! The GBNF is read and run here by a small stack simulator in the manner
//! of llama.cpp: a set of stacks of rule positions, each advanced by one
//! character at a time.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use verilang_core::library::UnitRegistry;
use verilang_core::syntax::{Grammar, parse, print};

// -- Reading the GBNF ------------------------------------------------------------------

/// One element of a production: a character class, or a rule.
#[derive(Clone, Debug)]
enum Elem {
    Chars(bool, Vec<(char, char)>),
    Rule(usize),
}

/// The rules: each a list of productions.
struct Gbnf {
    rules: Vec<Vec<Vec<Elem>>>,
    index: BTreeMap<String, usize>,
}

/// A reader over one rule body.
struct Body<'a> {
    chars: Vec<char>,
    at: usize,
    g: &'a mut Gbnf,
}

impl Gbnf {
    fn read(text: &str) -> Result<Gbnf, String> {
        let mut g = Gbnf {
            rules: Vec::new(),
            index: BTreeMap::new(),
        };
        let lines: Vec<(&str, &str)> = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .map(|l| {
                l.split_once(" ::= ")
                    .ok_or_else(|| format!("no ::= in {l}"))
            })
            .collect::<Result<_, _>>()?;
        let mut defined = BTreeSet::new();
        for (name, _) in &lines {
            if !defined.insert(*name) {
                return Err(format!("{name} defined twice"));
            }
            g.rule(name);
        }
        for (name, body) in lines {
            let i = g.rule(name);
            let mut b = Body {
                chars: body.chars().collect(),
                at: 0,
                g: &mut g,
            };
            let alts = b.alts()?;
            if b.at != b.chars.len() {
                return Err(format!("{name}: unbalanced )"));
            }
            g.rules[i] = alts;
        }
        if let Some(n) = g.index.keys().find(|n| !defined.contains(n.as_str())) {
            return Err(format!("{n} is not defined"));
        }
        Ok(g)
    }

    /// The index of a rule, made if new.
    fn rule(&mut self, name: &str) -> usize {
        if let Some(&i) = self.index.get(name) {
            return i;
        }
        self.rules.push(Vec::new());
        self.index.insert(name.to_string(), self.rules.len() - 1);
        self.rules.len() - 1
    }

    fn fresh(&mut self, prods: Vec<Vec<Elem>>) -> usize {
        self.rules.push(prods);
        self.rules.len() - 1
    }
}

impl Body<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn next(&mut self) -> Result<char, String> {
        let c = self.peek().ok_or("unexpected end")?;
        self.at += 1;
        Ok(c)
    }

    fn hex(&mut self, n: usize) -> Result<char, String> {
        let s: String = self
            .chars
            .get(self.at..self.at + n)
            .ok_or("short escape")?
            .iter()
            .collect();
        self.at += n;
        let v = u32::from_str_radix(&s, 16).map_err(|e| e.to_string())?;
        char::from_u32(v).ok_or_else(|| format!("bad escape {s}"))
    }

    /// One character of a literal or class, escapes read.
    fn char(&mut self) -> Result<char, String> {
        let c = self.next()?;
        if c != '\\' {
            return Ok(c);
        }
        Ok(match self.next()? {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'x' => self.hex(2)?,
            'u' => self.hex(4)?,
            'U' => self.hex(8)?,
            c @ ('\\' | '"' | '[' | ']' | '^' | '-') => c,
            c => return Err(format!("unknown escape \\{c}")),
        })
    }

    fn alts(&mut self) -> Result<Vec<Vec<Elem>>, String> {
        let mut alts = vec![self.seq()?];
        while self.peek() == Some('|') {
            self.at += 1;
            alts.push(self.seq()?);
        }
        Ok(alts)
    }

    fn seq(&mut self) -> Result<Vec<Elem>, String> {
        let mut out = Vec::new();
        loop {
            while self.peek() == Some(' ') {
                self.at += 1;
            }
            let item = match self.peek() {
                None | Some('|') | Some(')') => return Ok(out),
                Some('"') => {
                    self.at += 1;
                    let mut elems = Vec::new();
                    while self.peek() != Some('"') {
                        let c = self.char()?;
                        elems.push(Elem::Chars(false, vec![(c, c)]));
                    }
                    self.at += 1;
                    elems
                }
                Some('[') => {
                    self.at += 1;
                    let negated = self.peek() == Some('^');
                    if negated {
                        self.at += 1;
                    }
                    let mut ranges = Vec::new();
                    while self.peek() != Some(']') {
                        let lo = self.char()?;
                        let hi = if self.peek() == Some('-')
                            && self.chars.get(self.at + 1) != Some(&']')
                        {
                            self.at += 1;
                            self.char()?
                        } else {
                            lo
                        };
                        ranges.push((lo, hi));
                    }
                    self.at += 1;
                    vec![Elem::Chars(negated, ranges)]
                }
                Some('(') => {
                    self.at += 1;
                    let inner = self.alts()?;
                    if self.next()? != ')' {
                        return Err("group not closed".to_string());
                    }
                    vec![Elem::Rule(self.g.fresh(inner))]
                }
                Some(c) if c.is_ascii_alphanumeric() || c == '-' => {
                    let start = self.at;
                    while self
                        .peek()
                        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '-')
                    {
                        self.at += 1;
                    }
                    let name: String = self.chars[start..self.at].iter().collect();
                    vec![Elem::Rule(self.g.rule(&name))]
                }
                Some(c) => return Err(format!("unexpected {c:?}")),
            };
            let item = match self.peek() {
                Some('?') => vec![Elem::Rule(self.g.fresh(vec![Vec::new(), item]))],
                Some('*') => vec![Elem::Rule(self.repeat(item))],
                Some('+') => {
                    let rest = self.repeat(item.clone());
                    let mut once = item;
                    once.push(Elem::Rule(rest));
                    vec![Elem::Rule(self.g.fresh(vec![once]))]
                }
                _ => {
                    out.extend(item);
                    continue;
                }
            };
            self.at += 1;
            out.extend(item);
        }
    }

    /// `item*`: a rule that is empty or `item` then itself.
    fn repeat(&mut self, item: Vec<Elem>) -> usize {
        let h = self.g.fresh(Vec::new());
        let mut again = item;
        again.push(Elem::Rule(h));
        self.g.rules[h] = vec![Vec::new(), again];
        h
    }
}

// -- Running it as a sampler does --------------------------------------------------------

/// A stack: the rule positions from the outermost in; the last one points
/// at a character class.
type Stack = Vec<(usize, usize, usize)>;

/// How many expansion steps one character may take before the run is
/// given up as exploding.
const STEP_LIMIT: usize = 2_000_000;

impl Gbnf {
    /// The stacks reached from `stack` by expanding rules and finishing
    /// productions until each points at a character; an empty stack means
    /// the text may end here.
    fn expand(
        &self,
        start: Stack,
        out: &mut BTreeSet<Stack>,
        steps: &mut usize,
    ) -> Result<(), String> {
        let mut work = vec![start];
        while let Some(mut st) = work.pop() {
            *steps += 1;
            if *steps > STEP_LIMIT {
                return Err("too many stacks".to_string());
            }
            let Some(&(r, a, p)) = st.last() else {
                out.insert(st);
                continue;
            };
            match self.rules[r][a].get(p) {
                None => {
                    st.pop();
                    if let Some(top) = st.last_mut() {
                        top.2 += 1;
                    }
                    work.push(st);
                }
                Some(Elem::Chars(..)) => {
                    out.insert(st);
                }
                Some(Elem::Rule(b)) => {
                    for alt in 0..self.rules[*b].len() {
                        let mut next = st.clone();
                        next.push((*b, alt, 0));
                        work.push(next);
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether `text` is accepted from `root`, and the most stacks held at
    /// any point.
    fn run(&self, text: &str) -> Result<(bool, usize), String> {
        let root = *self.index.get("root").ok_or("no root")?;
        let mut stacks = BTreeSet::new();
        let mut steps = 0;
        for alt in 0..self.rules[root].len() {
            self.expand(vec![(root, alt, 0)], &mut stacks, &mut steps)?;
        }
        let mut most = stacks.len();
        for c in text.chars() {
            let mut next = BTreeSet::new();
            let mut steps = 0;
            for mut st in stacks {
                let Some(top) = st.last_mut() else { continue };
                let Some(Elem::Chars(neg, ranges)) = self.rules[top.0][top.1].get(top.2) else {
                    continue;
                };
                if ranges.iter().any(|&(lo, hi)| lo <= c && c <= hi) != *neg {
                    top.2 += 1;
                    self.expand(st, &mut next, &mut steps)?;
                }
            }
            if next.is_empty() {
                return Ok((false, most));
            }
            most = most.max(next.len());
            stacks = next;
        }
        Ok((stacks.iter().any(Vec::is_empty), most))
    }
}

// -- The programs ---------------------------------------------

/// The `.veri` files under `dir`, in order.
fn veri_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            veri_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "veri") {
            out.push(p);
        }
    }
}

/// A formatted program without its comments: a comment runs from `--`
/// outside a text to the end of the line, and a line that held only a
/// comment goes.
fn strip_comments(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let blanked = blank_texts(line);
        let code = match blanked.find("--") {
            Some(at) => line[..at].trim_end(),
            None => line,
        };
        if code.trim().is_empty() && !line.trim().is_empty() {
            continue;
        }
        out.push_str(code);
        out.push('\n');
    }
    out
}

/// A formatted program with each statement on one line: the lines that
/// continue a broken statement (indented, or a closing bracket) are joined
/// to it. A `when` or `otherwise` clause keeps its own line.
fn unbreak(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut blank = false;
    for line in text.lines() {
        if line.is_empty() {
            blank = true;
            continue;
        }
        let clause = line.starts_with("  when ") || line.starts_with("  otherwise: ");
        let continues = !clause && (line.starts_with(' ') || line.starts_with([')', ']', '}']));
        match lines.last_mut() {
            Some(last) if continues => {
                let rest = line.trim_start();
                if !(last.ends_with(['(', '[', '{']) || rest.starts_with([')', ']', '}'])) {
                    last.push(' ');
                }
                last.push_str(rest);
            }
            _ => {
                if blank && !lines.is_empty() {
                    lines.push(String::new());
                }
                lines.push(line.to_string());
            }
        }
        blank = false;
    }
    let mut out = lines.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// The statements of a one-line program, each with its clauses and line
/// break.
fn statements(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines().filter(|l| !l.is_empty()) {
        match out.last_mut() {
            Some(last) if line.starts_with(' ') => {
                last.push_str(line);
                last.push('\n');
            }
            _ => out.push(format!("{line}\n")),
        }
    }
    out
}

/// `text` with the inside of each text literal written as `x`s.
fn blank_texts(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    let mut escaped = false;
    for c in text.chars() {
        if inside && !escaped && c == '"' {
            inside = false;
            out.push(c);
        } else if inside {
            escaped = !escaped && c == '\\';
            out.push('x');
        } else {
            inside = c == '"';
            out.push(c);
        }
    }
    out
}

/// Programs that read but that the grammar, like the full grammar, leaves
/// out: an estimate used as a value (`estimate_not_a_value`).
const NARROWER: &[&str] = &["estimate-not-a-value.veri"];

/// The most stacks the sampler may hold on any character of the corpus.
const MOST_STACKS: usize = 1_000;

#[test]
fn corpus_and_examples_are_accepted() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let mut files = Vec::new();
    veri_files(&root.join("corpus"), &mut files);
    veri_files(&root.join("examples"), &mut files);
    assert!(files.len() > 100, "found {} programs", files.len());
    let units = UnitRegistry::new().unit_names();
    let g = Gbnf::read(&Grammar::core(&units).gbnf_model()).unwrap();
    let mut checked = 0;
    let mut most = 0;
    let mut failures = Vec::new();
    for file in &files {
        let Ok(source) = fs::read_to_string(file) else {
            continue;
        };
        let Ok(program) = parse(&source, &units) else {
            continue;
        };
        if NARROWER.iter().any(|n| file.ends_with(n)) {
            continue;
        }
        let bare = strip_comments(&print(&program));
        let canonical = print(&parse(&bare, &units).unwrap());
        let one_line = unbreak(&canonical);
        // The joined text is the same program, printed the same.
        let again = parse(&one_line, &units)
            .map(|p| print(&p))
            .map_err(|d| d.render(&one_line));
        assert_eq!(again, Ok(canonical.clone()), "{}", file.display());
        match g.run(&one_line) {
            Ok((true, n)) => most = most.max(n),
            Ok((false, _)) => {
                let bad: Vec<String> = statements(&one_line)
                    .into_iter()
                    .filter(|st| !matches!(g.run(st), Ok((true, _))))
                    .collect();
                failures.push(format!("{}: {bad:?}", file.display()));
            }
            Err(e) => failures.push(format!("{}: {e}", file.display())),
        }
        checked += 1;
    }
    eprintln!(
        "{checked} of {} programs checked, at most {most} stacks",
        files.len()
    );
    assert!(checked > 100, "only {checked} programs read");
    assert!(
        failures.is_empty(),
        "{} rejected:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert!(most < MOST_STACKS, "{most} stacks");
}

#[test]
fn the_simulator_rejects_what_the_profile_leaves_out() {
    let g = Gbnf::read(&Grammar::core(&UnitRegistry::new().unit_names()).gbnf_model()).unwrap();
    for text in [
        "answer 1\n",
        "answer (10 km) / h\n",
        "let x = 2\nanswer x\n",
    ] {
        assert_eq!(g.run(text).map(|r| r.0), Ok(true), "{text:?}");
    }
    for text in [
        "answer 10 km / h\n",
        "answer --1\n",
        "answer 1",
        "answer x  + 1\n",
    ] {
        assert_eq!(g.run(text).map(|r| r.0), Ok(false), "{text:?}");
    }
}

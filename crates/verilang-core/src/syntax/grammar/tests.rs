//! Tests of the grammar export.
//!
//! - The structure: every reference is defined, every literal comes from
//!   the tables, every reserved word and operator is used.
//! - Sampling (implementation-guide.md section 5.4): random derivations of
//!   the fitted grammar, with random gaps, depth-bounded below the parser's
//!   nesting limit, must lex into exactly the sampled tokens and parse.
//! - The GBNF text itself: read by a small GBNF reader (every rule defined
//!   once, every reference defined, `root` present), then matched by an
//!   Earley recognizer against samples, which it must accept, and against
//!   programs that do not read, which it must reject.

use std::collections::{BTreeMap, BTreeSet};

use super::super::keyword::{KEYWORDS, OPERATORS, POSITION_WORDS, SYMBOLS};
use super::super::lexer::lex;
use super::super::parser::parse;
use super::super::token::TokenKind;
use super::fit::{FSym, Fitted, Gap, Shape, fit};
use super::gbnf::{literals, word_pattern};
use super::rules::{OWN_FORM_TYPES, names};
use super::*;
use crate::testkit::{Rng, property};

/// Unit spellings for the tests, chosen to be awkward: short ones that are
/// also common names, one that is a library function, mixed case, upper
/// case, one with an underscore.
const UNITS: &[&str] = &[
    "m", "km", "s", "h", "min", "kg", "g", "degC", "kWh", "USD", "EUR", "L", "mi", "day", "days",
    "inch", "delta_K",
];

fn units() -> UnitNames {
    let mut u = UnitNames::new();
    for s in UNITS {
        u.add(s);
    }
    u
}

fn grammar() -> Grammar {
    Grammar::core(&units())
}

// -- Structure -------------------------------------------------------------------

fn each_term<'a>(t: &'a Term, f: &mut dyn FnMut(&'a Term)) {
    f(t);
    match t {
        Term::Seq(xs) | Term::Alt(xs) => xs.iter().for_each(|x| each_term(x, f)),
        Term::Opt(x) | Term::Star(x) | Term::Plus(x) => each_term(x, f),
        Term::Except(a, b) => {
            each_term(a, f);
            each_term(b, f);
        }
        Term::Lit(_) | Term::Chars(_) | Term::Ref(_) => {}
    }
}

#[test]
fn every_reference_is_defined_once() {
    let g = grammar();
    let mut seen = BTreeSet::new();
    for rule in &g.rules {
        assert!(seen.insert(rule.name.clone()), "{} twice", rule.name);
    }
    assert_eq!(g.rules[0].name, "program");
    for rule in &g.rules {
        each_term(&rule.body, &mut |t| {
            if let Term::Ref(name) = t {
                assert!(g.rule(name).is_some(), "{} refers to {name}", rule.name);
            }
        });
    }
}

#[test]
fn syntax_literals_come_from_the_tables() {
    let g = grammar();
    let mut used = BTreeSet::new();
    for rule in g.rules.iter().filter(|r| r.level == Level::Syntax) {
        each_term(&rule.body, &mut |t| match t {
            Term::Lit(s) => {
                let known = KEYWORDS.iter().any(|k| k.word == s)
                    || SYMBOLS.contains(&s.as_str())
                    || POSITION_WORDS.contains(&s.as_str())
                    || OWN_FORM_TYPES.contains(&s.as_str());
                assert!(known, "{}: {s} is in no table", rule.name);
                used.insert(s.clone());
            }
            Term::Chars(_) | Term::Except(..) => panic!("{} has characters", rule.name),
            _ => {}
        });
    }
    for k in KEYWORDS {
        // `factor` and `pi` are reserved but have no form yet.
        if k.class != WordClassForTest::ReservedForA2 {
            assert!(used.contains(k.word), "{} is never used", k.word);
        }
    }
    for o in OPERATORS {
        assert!(used.contains(o.spelling), "{} is never used", o.spelling);
    }
    for s in SYMBOLS.iter().filter(|s| **s != "%") {
        assert!(used.contains(*s), "{s} is never used");
    }
}

use super::super::keyword::WordClass as WordClassForTest;

#[test]
fn units_are_listed_and_split() {
    let g = grammar();
    let mut unit = Vec::new();
    literals(&g, &g.rule(names::UNIT_NAME).unwrap().body, &mut unit, 0);
    assert_eq!(unit, UNITS);
    let mut like = Vec::new();
    literals(
        &g,
        &g.rule(names::UNIT_LIKE_NAME).unwrap().body,
        &mut like,
        0,
    );
    let lower: Vec<&str> = UNITS
        .iter()
        .copied()
        .filter(|s| s.starts_with(|c: char| c.is_ascii_lowercase()))
        .collect();
    assert_eq!(like, lower);
    // A spelling that cannot be one token is left out; a reserved word too.
    let mut odd = UnitNames::new();
    for s in ["km", "in", "m/s", "°C", "2x", "Ab_c"] {
        odd.add(s);
    }
    let g = Grammar::core(&odd);
    let mut unit = Vec::new();
    literals(&g, &g.rule(names::UNIT_NAME).unwrap().body, &mut unit, 0);
    assert_eq!(unit, ["km"]);
}

#[test]
fn word_patterns_are_what_except_needs() {
    let g = grammar();
    for rule in &g.rules {
        each_term(&rule.body, &mut |t| {
            if let Term::Except(base, words) = t {
                assert!(word_pattern(base).is_some(), "{}", rule.name);
                let mut list = Vec::new();
                literals(&g, words, &mut list, 0);
                assert!(!list.is_empty(), "{}", rule.name);
            }
        });
    }
}

// -- Sampling ----------------------------------------------------------------------

/// A sampled program: its text and its tokens as written.
struct Sample {
    text: String,
    tokens: Vec<String>,
}

struct Sampler<'a> {
    g: &'a Grammar,
    f: &'a Fitted,
    rng: Rng,
    heights: Vec<u32>,
    limit: u32,
    /// How many tokens before only the shortest ways out are taken.
    budget: usize,
    tokens: Vec<String>,
    text: String,
    /// Spellings declared by `unit` statements so far.
    declared: Vec<String>,
    in_unit_spelling: u32,
    /// The derivation, with each grammar rule's part in braces, when asked.
    trace: Option<String>,
}

/// The least depth of a derivation of each fitted rule.
fn heights(f: &Fitted) -> Vec<u32> {
    let mut h = vec![u32::MAX; f.rules.len()];
    loop {
        let mut changed = false;
        for (i, rule) in f.rules.iter().enumerate() {
            let best = rule
                .alts
                .iter()
                .map(|alt| alt_height(alt, &h))
                .min()
                .unwrap_or(u32::MAX);
            if best < h[i] {
                h[i] = best;
                changed = true;
            }
        }
        if !changed {
            return h;
        }
    }
}

fn alt_height(alt: &[FSym], h: &[u32]) -> u32 {
    let mut m = 0u32;
    for sym in alt {
        if let FSym::Rule(j) = sym {
            m = m.max(h[*j]);
        }
    }
    m.saturating_add(1)
}

const ANY_GAPS: &[&str] = &[
    "",
    "",
    "",
    " ",
    " ",
    "\n",
    "  ",
    "\t",
    " -- note\n",
    "\r\n",
    "\n\n",
    "--\n",
    " --é €\n",
];
const SOME_GAPS: &[&str] = &[" ", " ", "\n", "\t", " -- c é\n", "\r\n", "\n\n  "];
const ANY_GAPS_AFTER_MINUS: &[&str] = &["", "", " ", "\n", " -- c\n"];
const SOME_GAPS_AFTER_MINUS: &[&str] = &[" ", "\n", " -- c\n", "\t"];
const TAILS: &[&str] = &["", "\n", " -- end", "\n-- last\n", "\n\n"];

/// Characters to draw from a negated set.
const POOL: &str = " !#$&'()*+,-./0123456789:;<=>?@AZaz[]^_`{|}~é€日😀\u{A0}";

impl<'a> Sampler<'a> {
    fn new(g: &'a Grammar, f: &'a Fitted, seed: u64) -> Sampler<'a> {
        let mut rng = Rng::new(seed);
        let budget = 10 + rng.index(150);
        Sampler {
            g,
            f,
            rng,
            heights: heights(f),
            limit: 140,
            budget,
            tokens: Vec::new(),
            text: String::new(),
            declared: Vec::new(),
            in_unit_spelling: 0,
            trace: None,
        }
    }

    fn sample(mut self) -> Sample {
        assert!(self.heights[0] <= self.limit);
        self.rule(0, 0);
        Sample {
            text: self.text,
            tokens: self.tokens,
        }
    }

    fn rule(&mut self, r: usize, depth: u32) {
        let f = self.f;
        let rule = &f.rules[r];
        let unit_spelling = rule.base == names::UNIT_SPELLING;
        if unit_spelling {
            self.in_unit_spelling += 1;
        }
        let traced = r == 0 || f.rules[r].base != f.rules[0].base;
        if let Some(tr) = &mut self.trace {
            tr.push_str(&format!("{{{} ", rule.name));
        }
        let _ = traced;
        let feasible: Vec<&Vec<FSym>> = rule
            .alts
            .iter()
            .filter(|alt| alt_height(alt, &self.heights).saturating_add(depth) <= self.limit)
            .collect();
        assert!(!feasible.is_empty(), "{} has no way out", rule.name);
        let shortest = self.tokens.len() > self.budget || depth > self.limit / 2;
        let alt = if shortest {
            let best = feasible
                .iter()
                .map(|a| alt_height(a, &self.heights))
                .min()
                .unwrap();
            let short: Vec<&Vec<FSym>> = feasible
                .into_iter()
                .filter(|a| alt_height(a, &self.heights) == best)
                .collect();
            short[self.rng.index(short.len())]
        } else {
            feasible[self.rng.index(feasible.len())]
        };
        for sym in alt {
            match sym {
                FSym::Gap(gap) => {
                    let choices = match gap {
                        Gap::Any => ANY_GAPS,
                        Gap::Some => SOME_GAPS,
                        Gap::AnyAfterMinus => ANY_GAPS_AFTER_MINUS,
                        Gap::SomeAfterMinus => SOME_GAPS_AFTER_MINUS,
                    };
                    let g = *self.rng.pick(choices);
                    self.text.push_str(g);
                }
                FSym::Tok(t) => {
                    let text = self.token(*t);
                    if let Some(tr) = &mut self.trace {
                        tr.push_str(&text);
                        tr.push(' ');
                    }
                    self.text.push_str(&text);
                    self.tokens.push(text);
                }
                FSym::Rule(j) => self.rule(*j, depth + 1),
                FSym::Bom => {
                    if self.rng.chance(1, 20) {
                        self.text.push('\u{FEFF}');
                    }
                }
                FSym::Tail(false) => {
                    let t = *self.rng.pick(TAILS);
                    self.text.push_str(t);
                }
                FSym::Tail(true) => {
                    if self.rng.chance(1, 2) {
                        self.text.push(' ');
                    }
                }
            }
        }
        if unit_spelling {
            self.in_unit_spelling -= 1;
        }
        if let Some(tr) = &mut self.trace {
            tr.push_str("} ");
        }
    }

    fn token(&mut self, t: usize) -> String {
        match &self.f.toks[t].shape {
            Shape::Lit(s) => s.clone(),
            Shape::Rule(i) => {
                let rule = &self.g.rules[*i];
                let mut out = String::new();
                self.chars(&rule.body.clone(), &mut out, 0);
                out
            }
        }
    }

    fn pick_char(&mut self, set: &CharSet) -> char {
        if set.negated {
            let pool: Vec<char> = POOL.chars().filter(|c| set.contains(*c)).collect();
            return pool[self.rng.index(pool.len())];
        }
        let (lo, hi) = set.ranges[self.rng.index(set.ranges.len())];
        let span = u64::from(u32::from(hi) - u32::from(lo)) + 1;
        let c = u32::from(lo) + u32::try_from(self.rng.below(span)).unwrap();
        char::from_u32(c).unwrap()
    }

    fn chars(&mut self, t: &Term, out: &mut String, depth: u32) {
        assert!(depth < 64);
        match t {
            Term::Lit(s) => out.push_str(s),
            Term::Chars(set) => {
                let c = self.pick_char(set);
                out.push(c);
            }
            Term::Seq(xs) => xs.iter().for_each(|x| self.chars(x, out, depth + 1)),
            Term::Alt(xs) => {
                let x = &xs[self.rng.index(xs.len())];
                self.chars(x, out, depth + 1);
            }
            Term::Opt(x) => {
                if self.rng.chance(1, 2) {
                    self.chars(x, out, depth + 1);
                }
            }
            Term::Star(x) | Term::Plus(x) => {
                let mut n = usize::from(matches!(t, Term::Plus(_)));
                while n < 6 && self.rng.chance(1, 2) {
                    n += 1;
                }
                for _ in 0..n {
                    self.chars(x, out, depth + 1);
                }
            }
            Term::Ref(name) => {
                let body = self.g.rule(name).unwrap().body.clone();
                self.chars(&body, out, depth + 1);
            }
            Term::Except(base, words) => {
                let mut list = Vec::new();
                literals(self.g, words, &mut list, 0);
                for _ in 0..1000 {
                    let mut w = String::new();
                    self.chars(base, &mut w, depth + 1);
                    if list.contains(&w) {
                        continue;
                    }
                    // A spelling a `unit` statement declared is a unit from
                    // then on; a value name spelled like it may join a unit,
                    // which the grammar cannot know (see the GBNF header).
                    if self.in_unit_spelling > 0 {
                        self.declared.push(w.clone());
                    } else if self.declared.contains(&w) {
                        continue;
                    }
                    out.push_str(&w);
                    return;
                }
                panic!("no word found for {base:?}");
            }
        }
    }
}

fn check_sample(sample: &Sample, units: &UnitNames) -> Result<(), String> {
    let show = || format!("{:?}", sample.text);
    let tokens =
        lex(&sample.text).map_err(|d| format!("{}\n{}", show(), d.render(&sample.text)))?;
    let written: Vec<&str> = tokens
        .iter()
        .filter(|t| t.kind != TokenKind::End)
        .map(|t| t.span.text(&sample.text))
        .collect();
    if written != sample.tokens {
        return Err(format!(
            "{}\nsampled tokens {:?}\nlexed tokens   {:?}",
            show(),
            sample.tokens,
            written
        ));
    }
    parse(&sample.text, units)
        .map(|_| ())
        .map_err(|d| format!("{}\n{}", show(), d.render(&sample.text)))
}

#[test]
fn sampled_programs_parse() {
    let g = grammar();
    let f = fit(&g).unwrap();
    let u = units();
    for seed in [1, 2, 3, 4] {
        property("sampled program parses", seed, 1000, |rng| {
            let sample = Sampler::new(&g, &f, rng.next_u64()).sample();
            check_sample(&sample, &u)
        });
    }
}

#[test]
fn sampled_programs_are_varied() {
    // The sampler reaches every fitted rule and every token in a few
    // thousand samples; a rule never reached would go untested.
    let g = grammar();
    let f = fit(&g).unwrap();
    let mut seen = BTreeSet::new();
    let mut rng = Rng::new(7);
    for _ in 0..3000 {
        let sample = Sampler::new(&g, &f, rng.next_u64()).sample();
        for t in sample.tokens {
            seen.insert(t);
        }
    }
    for k in KEYWORDS
        .iter()
        .filter(|k| k.class != WordClassForTest::ReservedForA2)
    {
        assert!(seen.contains(k.word), "{} never sampled", k.word);
    }
    for s in SYMBOLS.iter().filter(|s| **s != "%") {
        assert!(seen.contains(*s), "{s} never sampled");
    }
    assert!(seen.iter().any(|t| t.ends_with('%')));
    assert!(seen.iter().any(|t| t.starts_with('"')));
}

#[test]
fn sampling_with_no_units() {
    let g = Grammar::core(&UnitNames::new());
    let f = fit(&g).unwrap();
    let u = UnitNames::new();
    property("sampled program without units parses", 9, 300, |rng| {
        let sample = Sampler::new(&g, &f, rng.next_u64()).sample();
        check_sample(&sample, &u)
    });
}

// -- GBNF -----------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum GTok {
    Name(String),
    Lit(Vec<char>),
    Class(bool, Vec<(char, char)>),
    Op(char),
}

fn escape_at(chars: &[char], i: &mut usize) -> Result<char, String> {
    let c = *chars.get(*i).ok_or("escape at the end")?;
    *i += 1;
    let hex = |i: &mut usize, n: usize| -> Result<char, String> {
        let s: String = chars
            .get(*i..*i + n)
            .ok_or("short escape")?
            .iter()
            .collect();
        *i += n;
        let v = u32::from_str_radix(&s, 16).map_err(|e| e.to_string())?;
        char::from_u32(v).ok_or_else(|| "bad escape".to_string())
    };
    Ok(match c {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        'x' => hex(i, 2)?,
        'u' => hex(i, 4)?,
        'U' => hex(i, 8)?,
        '\\' | '"' | ']' | '[' | '^' | '-' => c,
        _ => return Err(format!("unknown escape \\{c}")),
    })
}

fn gbnf_tokens(body: &str) -> Result<Vec<GTok>, String> {
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while let Some(&c) = chars.get(i) {
        match c {
            ' ' | '\t' => i += 1,
            '"' => {
                i += 1;
                let mut s = Vec::new();
                loop {
                    match chars.get(i) {
                        None => return Err("literal not closed".into()),
                        Some('"') => {
                            i += 1;
                            break;
                        }
                        Some('\\') => {
                            i += 1;
                            s.push(escape_at(&chars, &mut i)?);
                        }
                        Some(&c) => {
                            s.push(c);
                            i += 1;
                        }
                    }
                }
                out.push(GTok::Lit(s));
            }
            '[' => {
                i += 1;
                let negated = chars.get(i) == Some(&'^');
                if negated {
                    i += 1;
                }
                let mut ranges = Vec::new();
                loop {
                    let lo = match chars.get(i) {
                        None => return Err("class not closed".into()),
                        Some(']') => {
                            i += 1;
                            break;
                        }
                        Some('\\') => {
                            i += 1;
                            escape_at(&chars, &mut i)?
                        }
                        Some(&c) => {
                            i += 1;
                            c
                        }
                    };
                    let hi = if chars.get(i) == Some(&'-') && chars.get(i + 1) != Some(&']') {
                        i += 1;
                        match chars.get(i) {
                            Some('\\') => {
                                i += 1;
                                escape_at(&chars, &mut i)?
                            }
                            Some(&c) => {
                                i += 1;
                                c
                            }
                            None => return Err("class not closed".into()),
                        }
                    } else {
                        lo
                    };
                    if hi < lo {
                        return Err(format!("range {lo:?}-{hi:?} is backwards"));
                    }
                    ranges.push((lo, hi));
                }
                out.push(GTok::Class(negated, ranges));
            }
            '|' | '(' | ')' | '?' | '*' | '+' => {
                out.push(GTok::Op(c));
                i += 1;
            }
            c if c.is_ascii_alphanumeric() || c == '-' => {
                let start = i;
                while chars
                    .get(i)
                    .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '-')
                {
                    i += 1;
                }
                out.push(GTok::Name(chars[start..i].iter().collect()));
            }
            _ => return Err(format!("unexpected {c:?}")),
        }
    }
    Ok(out)
}

/// A rule body: alternatives of sequences of items.
#[derive(Clone, Debug)]
enum GItem {
    Name(String),
    Lit(Vec<char>),
    Class(bool, Vec<(char, char)>),
    Group(Vec<Vec<GItem>>),
    Rep(Box<GItem>, char),
}

fn gbnf_alts(toks: &[GTok], i: &mut usize) -> Result<Vec<Vec<GItem>>, String> {
    let mut alts = vec![Vec::new()];
    while let Some(t) = toks.get(*i) {
        match t {
            GTok::Op('|') => {
                *i += 1;
                alts.push(Vec::new());
            }
            GTok::Op(')') => break,
            _ => {
                let mut item = match t {
                    GTok::Name(n) => GItem::Name(n.clone()),
                    GTok::Lit(s) => GItem::Lit(s.clone()),
                    GTok::Class(n, r) => GItem::Class(*n, r.clone()),
                    GTok::Op('(') => {
                        *i += 1;
                        let inner = gbnf_alts(toks, i)?;
                        if toks.get(*i) != Some(&GTok::Op(')')) {
                            return Err("group not closed".into());
                        }
                        GItem::Group(inner)
                    }
                    GTok::Op(c) => return Err(format!("unexpected {c}")),
                };
                *i += 1;
                while let Some(GTok::Op(c @ ('?' | '*' | '+'))) = toks.get(*i) {
                    item = GItem::Rep(Box::new(item), *c);
                    *i += 1;
                }
                alts.last_mut().unwrap().push(item);
            }
        }
    }
    Ok(alts)
}

/// A GBNF text read into rules, in order.
/// GBNF rules: each name with its alternatives.
type GRules = Vec<(String, Vec<Vec<GItem>>)>;

fn read_gbnf(text: &str) -> Result<GRules, String> {
    let mut rules: GRules = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, body) = line
            .split_once(" ::= ")
            .ok_or_else(|| format!("line {}: no ::=", n + 1))?;
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(format!("line {}: bad name {name:?}", n + 1));
        }
        if rules.iter().any(|(r, _)| r == name) {
            return Err(format!("line {}: {name} defined twice", n + 1));
        }
        let toks = gbnf_tokens(body).map_err(|e| format!("line {}: {e}", n + 1))?;
        let mut i = 0;
        let alts = gbnf_alts(&toks, &mut i).map_err(|e| format!("line {}: {e}", n + 1))?;
        if i != toks.len() {
            return Err(format!("line {}: unbalanced )", n + 1));
        }
        rules.push((name.to_string(), alts));
    }
    let defined: BTreeSet<&str> = rules.iter().map(|(n, _)| n.as_str()).collect();
    if !defined.contains("root") {
        return Err("no root".into());
    }
    fn names_in<'a>(item: &'a GItem, out: &mut Vec<&'a str>) {
        match item {
            GItem::Name(n) => out.push(n),
            GItem::Group(alts) => alts.iter().flatten().for_each(|i| names_in(i, out)),
            GItem::Rep(i, _) => names_in(i, out),
            GItem::Lit(_) | GItem::Class(..) => {}
        }
    }
    for (name, alts) in &rules {
        let mut used = Vec::new();
        alts.iter().flatten().for_each(|i| names_in(i, &mut used));
        for u in used {
            if !defined.contains(u) {
                return Err(format!("{name} refers to {u}, which is not defined"));
            }
        }
    }
    Ok(rules)
}

/// A context-free grammar over characters, for the Earley recognizer.
struct Cfg {
    prods: Vec<Vec<Vec<CSym>>>,
    nullable: Vec<bool>,
    root: usize,
}

#[derive(Clone, Debug)]
enum CSym {
    N(usize),
    C(bool, Vec<(char, char)>),
}

impl CSym {
    fn matches(&self, c: char) -> bool {
        match self {
            CSym::C(neg, ranges) => ranges.iter().any(|&(lo, hi)| lo <= c && c <= hi) != *neg,
            CSym::N(_) => false,
        }
    }
}

impl Cfg {
    fn new(rules: &[(String, Vec<Vec<GItem>>)]) -> Cfg {
        let index: BTreeMap<&str, usize> = rules
            .iter()
            .enumerate()
            .map(|(i, (n, _))| (n.as_str(), i))
            .collect();
        let mut cfg = Cfg {
            prods: vec![Vec::new(); rules.len()],
            nullable: Vec::new(),
            root: index["root"],
        };
        for (i, (_, alts)) in rules.iter().enumerate() {
            let p = cfg.alts(alts, &index);
            cfg.prods[i] = p;
        }
        let n = cfg.prods.len();
        let mut nullable = vec![false; n];
        loop {
            let mut changed = false;
            for r in 0..n {
                if !nullable[r]
                    && cfg.prods[r]
                        .iter()
                        .any(|p| p.iter().all(|s| matches!(s, CSym::N(m) if nullable[*m])))
                {
                    nullable[r] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        cfg.nullable = nullable;
        cfg
    }

    fn fresh(&mut self, prods: Vec<Vec<CSym>>) -> usize {
        self.prods.push(prods);
        self.prods.len() - 1
    }

    fn alts(&mut self, alts: &[Vec<GItem>], index: &BTreeMap<&str, usize>) -> Vec<Vec<CSym>> {
        alts.iter()
            .map(|seq| seq.iter().flat_map(|i| self.item(i, index)).collect())
            .collect()
    }

    fn item(&mut self, item: &GItem, index: &BTreeMap<&str, usize>) -> Vec<CSym> {
        match item {
            GItem::Name(n) => vec![CSym::N(index[n.as_str()])],
            GItem::Lit(s) => s.iter().map(|&c| CSym::C(false, vec![(c, c)])).collect(),
            GItem::Class(neg, r) => vec![CSym::C(*neg, r.clone())],
            GItem::Group(alts) => {
                let p = self.alts(alts, index);
                vec![CSym::N(self.fresh(p))]
            }
            GItem::Rep(inner, op) => {
                let body = self.item(inner, index);
                let h = self.fresh(Vec::new());
                let p = match op {
                    '?' => vec![Vec::new(), body],
                    '*' => {
                        let mut again = body;
                        again.push(CSym::N(h));
                        vec![Vec::new(), again]
                    }
                    _ => {
                        let mut again = body.clone();
                        again.push(CSym::N(h));
                        vec![body, again]
                    }
                };
                self.prods[h] = p;
                vec![CSym::N(h)]
            }
        }
    }

    /// The Earley recognizer, with nullable rules completed at prediction.
    fn accepts(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        type Item = (usize, usize, usize, usize); // rule, production, dot, origin
        let mut sets: Vec<BTreeSet<Item>> = vec![BTreeSet::new(); chars.len() + 1];
        for p in 0..self.prods[self.root].len() {
            sets[0].insert((self.root, p, 0, 0));
        }
        for i in 0..=chars.len() {
            let mut queue: Vec<Item> = sets[i].iter().copied().collect();
            let mut waiting: BTreeMap<usize, Vec<Item>> = BTreeMap::new();
            let mut done: BTreeSet<Item> = BTreeSet::new();
            while let Some(item) = queue.pop() {
                if !done.insert(item) {
                    continue;
                }
                let (r, p, d, o) = item;
                let prod = &self.prods[r][p];
                match prod.get(d) {
                    Some(CSym::N(b)) => {
                        waiting.entry(*b).or_default().push(item);
                        for q in 0..self.prods[*b].len() {
                            let new = (*b, q, 0, i);
                            if sets[i].insert(new) {
                                queue.push(new);
                            }
                        }
                        if self.nullable[*b] {
                            let new = (r, p, d + 1, o);
                            if sets[i].insert(new) {
                                queue.push(new);
                            }
                        }
                        // Already completed at this position.
                        if done.iter().any(|&(r2, p2, d2, o2)| {
                            r2 == *b && o2 == i && d2 == self.prods[r2][p2].len()
                        }) {
                            let new = (r, p, d + 1, o);
                            if sets[i].insert(new) {
                                queue.push(new);
                            }
                        }
                    }
                    Some(c @ CSym::C(..)) => {
                        if chars.get(i).is_some_and(|ch| c.matches(*ch)) {
                            sets[i + 1].insert((r, p, d + 1, o));
                        }
                    }
                    None => {
                        let parents: Vec<Item> = if o == i {
                            waiting.get(&r).cloned().unwrap_or_default()
                        } else {
                            sets[o]
                                .iter()
                                .copied()
                                .filter(|&(r2, p2, d2, _)| {
                                    matches!(self.prods[r2][p2].get(d2), Some(CSym::N(b)) if *b == r)
                                })
                                .collect()
                        };
                        for (r2, p2, d2, o2) in parents {
                            let new = (r2, p2, d2 + 1, o2);
                            if sets[i].insert(new) {
                                queue.push(new);
                            }
                        }
                    }
                }
            }
            if i < chars.len() && sets[i + 1].is_empty() {
                return false;
            }
        }
        sets[chars.len()]
            .iter()
            .any(|&(r, p, d, o)| r == self.root && o == 0 && d == self.prods[r][p].len())
    }
}

#[test]
fn gbnf_is_well_formed() {
    for u in [units(), UnitNames::new()] {
        let text = Grammar::core(&u).gbnf();
        let rules = read_gbnf(&text).unwrap();
        assert_eq!(rules[0].0, "root");
        assert!(text.starts_with('#'));
    }
}

#[test]
fn gbnf_accepts_samples() {
    let g = grammar();
    let f = fit(&g).unwrap();
    let cfg = Cfg::new(&read_gbnf(&g.gbnf()).unwrap());
    property("the GBNF accepts a sample", 11, 150, |rng| {
        let sample = Sampler::new(&g, &f, rng.next_u64()).sample();
        if cfg.accepts(&sample.text) {
            Ok(())
        } else {
            Err(format!("rejected: {:?}", sample.text))
        }
    });
}

/// Programs that read, and that the GBNF must accept.
const GOOD: &[&str] = &[
    "",
    "let paid = 3 * 9\nanswer 30 - paied\n",
    "answer a - -b",
    "answer 3km",
    "answer 2 m * s",
    "answer 2 m*s^2",
    "answer 2 m ^ 2 ^ 3",
    "answer 2 m * min(1, 2)",
    "answer 2 m ^ -2",
    "answer x ^ y",
    "answer s ^ x",
    "answer 15% + 1",
    "answer (15%)",
    "answer 1..10",
    "answer \"a\\tb\" -- note",
    "\u{FEFF}answer 1",
    "-- only a comment\nanswer 1 --end",
    "check 1 < x < 10 and not xs contains x",
    "type Pet is cat or dog\nanswer find a, b in Pet where a != b",
    "define f(n: Nat) gives Nat\n  when n is 0: 1\n  otherwise: n * f(n - 1)\nanswer f(5)",
    "answer estimate x^5 - x - 1 = 0 for x in 1..2 to 6 digits",
    "unit apple or apples\nunit dozen = 12 km\nanswer 1",
    "answer solve [x ^ (if a then b else c) = d] for [x]",
    "answer estimate (find x in 1..3 where x > 1) = 2 for y in 1..2",
    "answer solve differentiate f for x = 0 for x",
    "check (some m in 1..3: m = 1) != 2",
    "check 1 = some m in 1..3: m = 1 = 2",
    "tool price(item: Text) gives Map of List of Text to Quantity in km/h",
    "answer [x for x in 1..3 where x > 1]",
    "answer {\"a\": 1, \"b\": 2}",
    "answer (a: 1, b: 2).a",
    "answer d in km with x = 1",
    "prove all n in Nat: n >= 0",
    "answer solve [x + y = 3, x - y = 1] for [x, y]",
    "answer differentiate x^2 for x * 2",
];

/// Programs that do not read, and that the GBNF must reject. The ones the
/// parser accepts but the checker rejects are marked.
const BAD: &[(&str, bool)] = &[
    ("letx = 1\nanswer x", false),
    ("let in = 1\nanswer in", false),
    ("answer a - --b", false),
    ("answer 2 m * s ^ x", false),
    ("answer 2 m ^ x", false),
    ("answer 2 m ^ 2.5", false),
    ("answer 2 m ^ 2 km", false),
    ("answer 15%then", false),
    ("answer 15% km", false),
    ("answer 2.x", false),
    ("check 1 == 1", false),
    ("answer 'a'", false),
    ("answer 1;", false),
    ("answer 1 2", false),
    ("let myVar = 1\nanswer myVar", false),
    ("answer 3 furlongs", false),
    ("answer x is in xs", false),
    ("answer \"a\nb\"", false),
    ("answer \"\\q\"", false),
    ("answer 1\r", false),
    ("answer .5", false),
    // Read, but not valid programs.
    ("answer (estimate x)", true),
    ("answer 1 + estimate x", true),
    ("answer 2.x2", false),
    ("answer solve [x ^ if a then b else c = d] for [x]", false),
    ("check some m in 1..3: m = 1 != 2", false),
    ("check (some m in 1..3: m = 1) != 2 = 3", false),
    (
        "answer estimate find x in 1..3 where x > 1 = 2 for y in 1..2",
        false,
    ),
    // Narrower than the language: a unit the program declares (see the
    // GBNF header).
    ("unit apple\nanswer 3 apple", true),
];

#[test]
fn gbnf_accepts_good_and_rejects_bad_programs() {
    let mut u = units();
    let cfg = Cfg::new(&read_gbnf(&Grammar::core(&u).gbnf()).unwrap());
    for text in GOOD {
        // `apple` is declared by the program.
        let mut with_apple = u.clone();
        with_apple.add("apple");
        assert!(
            parse(text, &u).is_ok() || parse(text, &with_apple).is_ok(),
            "{text:?} does not parse"
        );
        assert!(cfg.accepts(text), "the GBNF rejects {text:?}");
    }
    u.add("furlong");
    for (text, parses) in BAD {
        assert_eq!(parse(text, &units()).is_ok(), *parses, "{text:?}");
        assert!(!cfg.accepts(text), "the GBNF accepts {text:?}");
    }
}

// -- EBNF and TextMate -----------------------------------------------------------------

#[test]
fn ebnf_lists_every_rule_once() {
    let g = grammar();
    let text = g.ebnf();
    for rule in &g.rules {
        let head = format!("\n{} ::= ", rule.name);
        assert_eq!(text.matches(&head).count(), 1, "{}", rule.name);
    }
    assert!(text.contains("NAME ::= [a-z] [A-Za-z0-9_]* - RESERVED"));
}

/// A small JSON reader: true when `text` is one JSON value.
fn json_ok(text: &str) -> bool {
    fn ws(b: &[u8], i: &mut usize) {
        while b.get(*i).is_some_and(|c| c.is_ascii_whitespace()) {
            *i += 1;
        }
    }
    fn value(b: &[u8], i: &mut usize) -> bool {
        ws(b, i);
        match b.get(*i) {
            Some(b'"') => {
                *i += 1;
                while let Some(&c) = b.get(*i) {
                    *i += 1;
                    match c {
                        b'"' => return true,
                        b'\\' => match b.get(*i) {
                            Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => *i += 1,
                            Some(b'u') => *i += 5,
                            _ => return false,
                        },
                        c if c < 0x20 => return false,
                        _ => {}
                    }
                }
                false
            }
            Some(b'[') => {
                *i += 1;
                ws(b, i);
                if b.get(*i) == Some(&b']') {
                    *i += 1;
                    return true;
                }
                loop {
                    if !value(b, i) {
                        return false;
                    }
                    ws(b, i);
                    match b.get(*i) {
                        Some(b',') => *i += 1,
                        Some(b']') => {
                            *i += 1;
                            return true;
                        }
                        _ => return false,
                    }
                }
            }
            Some(b'{') => {
                *i += 1;
                ws(b, i);
                if b.get(*i) == Some(&b'}') {
                    *i += 1;
                    return true;
                }
                loop {
                    ws(b, i);
                    if b.get(*i) != Some(&b'"') || !value(b, i) {
                        return false;
                    }
                    ws(b, i);
                    if b.get(*i) != Some(&b':') {
                        return false;
                    }
                    *i += 1;
                    if !value(b, i) {
                        return false;
                    }
                    ws(b, i);
                    match b.get(*i) {
                        Some(b',') => *i += 1,
                        Some(b'}') => {
                            *i += 1;
                            return true;
                        }
                        _ => return false,
                    }
                }
            }
            _ => false,
        }
    }
    let b = text.as_bytes();
    let mut i = 0;
    let ok = value(b, &mut i);
    ws(b, &mut i);
    ok && i == b.len()
}

#[test]
fn textmate_is_json_with_every_keyword() {
    let g = grammar();
    let text = g.textmate();
    assert!(json_ok(&text), "{text}");
    assert!(!json_ok("{\"a\": }"));
    for k in KEYWORDS {
        assert!(text.contains(k.word), "{}", k.word);
    }
    for scope in [
        "comment.line.double-dash.veri",
        "string.quoted.double.veri",
        "constant.character.escape.veri",
        "invalid.illegal.slip.veri",
        "constant.numeric.veri",
        "keyword.other.unit.veri",
        "keyword.control.statement.veri",
        "keyword.operator.word.veri",
        "entity.name.type.veri",
        "entity.name.function.veri",
    ] {
        assert!(text.contains(scope), "{scope}");
    }
    assert!(text.contains("kWh"));
}

#[test]
fn exports_are_deterministic() {
    let a = grammar();
    let b = grammar();
    assert_eq!(a.gbnf(), b.gbnf());
    assert_eq!(a.ebnf(), b.ebnf());
    assert_eq!(a.textmate(), b.textmate());
}

/// Prints the derivation of one sample; for finding a failing case.
#[test]
#[ignore = "a debugging aid: set the seed"]
fn trace_one_sample() {
    let g = grammar();
    let f = fit(&g).unwrap();
    let seed = Rng::new(0xe865_2cd8_d99f_06c4).next_u64();
    let mut s = Sampler::new(&g, &f, seed);
    s.trace = Some(String::new());
    let mut s2 = s;
    s2.rule(0, 0);
    eprintln!("{}", s2.trace.unwrap_or_default());
    eprintln!("{:?}", s2.text);
}

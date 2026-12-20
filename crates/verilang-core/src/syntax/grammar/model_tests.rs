//! Tests of the generation profile (`model.rs`).
//!
//! - The text reads as GBNF (the reader of `tests.rs`), with every rule
//!   defined once.
//! - Sampling: random derivations of the GBNF text itself must parse, with
//!   the built-in units only; with any word as a unit, the only error left
//!   is `unknown_unit`. A sample is spaced canonically: when the formatter
//!   prints it with the same tokens, it prints the same text.
//! - Fixed programs in canonical layout are accepted, and texts that are
//!   not, or that would read otherwise, are rejected, by the Earley
//!   recognizer of `tests.rs`. The corpus and the examples are covered by
//!   `verilang-cli/tests/grammar_model.rs`, which may read files.
//! - The stacks a llama.cpp-style sampler holds at the start of an
//!   expression stay few.

use std::collections::BTreeMap;

use super::model;
use super::tests::{CSym, Cfg, GItem, GRules, read_gbnf};
use super::*;
use crate::syntax::{ErrorKind, TokenKind, lex, parse, print};
use crate::testkit::{Rng, property};

/// Unit spellings for the tests, as in `tests.rs`: short ones that are also
/// common names, mixed case, upper case, one with an underscore. The
/// command-line tests run the profile with the built-in units on the corpus.
const UNITS: &[&str] = &[
    "m", "km", "s", "h", "min", "kg", "g", "degC", "kWh", "USD", "EUR", "L", "mi", "day", "days",
    "inch", "delta_K",
];

fn builtin() -> UnitNames {
    let mut u = UnitNames::new();
    for s in UNITS {
        u.add(s);
    }
    u
}

/// The profile with the built-in units, and with any word as a unit.
fn profiles() -> (String, String) {
    let g = Grammar::core(&builtin());
    let exact = model::emit(&g, false).unwrap();
    let wide = model::emit(&g, true).unwrap();
    assert_eq!(wide, g.gbnf_model());
    (exact, wide)
}

#[test]
fn the_profile_reads_as_gbnf() {
    let (exact, wide) = profiles();
    for text in [&exact, &wide] {
        let rules = read_gbnf(text).unwrap();
        assert_eq!(rules[0].0, "root");
        assert!(text.starts_with('#'));
        assert!(rules.len() < 200, "{} rules", rules.len());
    }
}

#[test]
fn the_profile_without_units_is_exported() {
    for wide in [false, true] {
        let text = model::emit(&Grammar::core(&UnitNames::new()), wide).unwrap();
        read_gbnf(&text).unwrap();
        assert!(!text.lines().any(|l| l.ends_with("::= ")), "{text}");
    }
}

// -- Sampling the GBNF text ----------------------------------------------------------

/// Characters for a negated class, such as the inside of a text.
const POOL: &str = "aZ09 .,:;!?-_()[]{}'#%&*/<=>@^`|~\u{e9}\u{20ac}\u{65e5}\u{1f600}\u{a0}";

/// How deep a derivation goes before every choice takes its shortest way
/// out; well below the parser's nesting limit.
const DEPTH: u32 = 24;

/// The least depth of a derivation of each rule.
fn heights(rules: &GRules, index: &BTreeMap<&str, usize>) -> Vec<u32> {
    fn item(i: &GItem, h: &[u32], index: &BTreeMap<&str, usize>) -> u32 {
        match i {
            GItem::Name(n) => h[index[n.as_str()]].saturating_add(1),
            GItem::Lit(_) | GItem::Class(..) => 0,
            GItem::Group(alts) => alts.iter().map(|a| alt(a, h, index)).min().unwrap_or(0),
            GItem::Rep(x, '+') => item(x, h, index),
            GItem::Rep(..) => 0,
        }
    }
    fn alt(a: &[GItem], h: &[u32], index: &BTreeMap<&str, usize>) -> u32 {
        a.iter().map(|i| item(i, h, index)).max().unwrap_or(0)
    }
    let mut h = vec![u32::MAX / 2; rules.len()];
    loop {
        let mut changed = false;
        for (r, (_, alts)) in rules.iter().enumerate() {
            let best = alts.iter().map(|a| alt(a, &h, index)).min().unwrap_or(0);
            if best < h[r] {
                h[r] = best;
                changed = true;
            }
        }
        if !changed {
            return h;
        }
    }
}

struct GSampler<'a> {
    rules: &'a GRules,
    index: BTreeMap<&'a str, usize>,
    height: Vec<u32>,
    rng: Rng,
    out: String,
}

impl<'a> GSampler<'a> {
    fn new(rules: &'a GRules) -> GSampler<'a> {
        let index = rules
            .iter()
            .enumerate()
            .map(|(i, (n, _))| (n.as_str(), i))
            .collect();
        let height = heights(rules, &index);
        GSampler {
            rules,
            index,
            height,
            rng: Rng::new(0),
            out: String::new(),
        }
    }

    fn sample(&mut self, seed: u64) -> String {
        self.rng = Rng::new(seed);
        self.out.clear();
        self.rule(0, 0);
        self.out.clone()
    }

    fn alt_height(&self, a: &[GItem]) -> u32 {
        fn item(s: &GSampler<'_>, i: &GItem) -> u32 {
            match i {
                GItem::Name(n) => s.height[s.index[n.as_str()]].saturating_add(1),
                GItem::Lit(_) | GItem::Class(..) => 0,
                GItem::Group(alts) => alts.iter().map(|a| s.alt_height(a)).min().unwrap_or(0),
                GItem::Rep(x, '+') => item(s, x),
                GItem::Rep(..) => 0,
            }
        }
        a.iter().map(|i| item(self, i)).max().unwrap_or(0)
    }

    fn choose(&mut self, alts: &'a [Vec<GItem>], depth: u32) -> &'a [GItem] {
        if depth > DEPTH {
            let best = alts
                .iter()
                .min_by_key(|a| self.alt_height(a))
                .map_or(&[][..], |a| a.as_slice());
            return best;
        }
        let i = self.rng.index(alts.len());
        &alts[i]
    }

    fn rule(&mut self, r: usize, depth: u32) {
        let rules = self.rules;
        let alts = &rules[r].1;
        let items = self.choose(alts, depth);
        for i in items {
            self.item(i, depth + 1);
        }
    }

    fn item(&mut self, i: &'a GItem, depth: u32) {
        match i {
            GItem::Name(n) => {
                let r = self.index[n.as_str()];
                self.rule(r, depth);
            }
            GItem::Lit(s) => self.out.extend(s.iter()),
            GItem::Class(neg, ranges) => {
                let c = if *neg {
                    let pool: Vec<char> = POOL
                        .chars()
                        .filter(|c| !ranges.iter().any(|&(lo, hi)| lo <= *c && *c <= hi))
                        .collect();
                    *self.rng.pick(&pool)
                } else {
                    let (lo, hi) = *self.rng.pick(ranges);
                    let span = u64::from(hi) - u64::from(lo) + 1;
                    char::from_u32(u32::from(lo) + self.rng.below(span) as u32).unwrap_or(lo)
                };
                self.out.push(c);
            }
            GItem::Group(alts) => {
                for x in self.choose(alts, depth) {
                    self.item(x, depth + 1);
                }
            }
            GItem::Rep(x, op) => {
                let deep = depth > DEPTH;
                let n = match op {
                    '?' => u64::from(!deep && self.rng.chance(1, 2)),
                    '*' if deep => 0,
                    '*' => self.rng.below(3),
                    _ if deep => 1,
                    _ => 1 + self.rng.below(2),
                };
                for _ in 0..n {
                    self.item(x, depth + 1);
                }
            }
        }
    }
}

/// The tokens of a text, as written.
fn tokens(text: &str) -> Option<Vec<String>> {
    let toks = lex(text).ok()?;
    Some(
        toks.iter()
            .filter(|t| t.kind != TokenKind::End)
            .map(|t| t.span.text(text).to_string())
            .collect(),
    )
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

/// The spacing of canonical layout: no double space except to indent a
/// clause, nothing at the end of a line, a line break at the end.
fn spaced_canonically(text: &str) -> Result<(), String> {
    let text = &blank_texts(text);
    for line in text.lines() {
        let body = line.strip_prefix("  ").unwrap_or(line);
        if body.contains("  ") || body.starts_with(' ') || line.ends_with(' ') {
            return Err(format!("spacing of {line:?}"));
        }
    }
    if !text.is_empty() && !text.ends_with('\n') {
        return Err("no line break at the end".to_string());
    }
    Ok(())
}

/// Checks one sample; true when the formatter's print was compared.
fn check_sample(text: &str, units: &UnitNames, wide: bool) -> Result<bool, String> {
    let show = || format!("{text:?}");
    spaced_canonically(text).map_err(|e| format!("{}: {e}", show()))?;
    let written = tokens(text).ok_or_else(|| format!("{} does not lex", show()))?;
    let program = match parse(text, units) {
        Ok(p) => p,
        // A word that is no unit: after a number, or after `in`.
        Err(d) if wide && matches!(d.kind, ErrorKind::UnknownUnit | ErrorKind::NotAUnit) => {
            return Ok(false);
        }
        Err(d) => return Err(format!("{}\n{}", show(), d.render(text))),
    };
    let printed = print(&program);
    // A statement longer than 100 characters is broken by the formatter.
    let fits = text.lines().all(|l| l.chars().count() <= 100);
    if fits && tokens(&printed).as_ref() == Some(&written) {
        if printed != text {
            return Err(format!("{} is printed {printed:?}", show()));
        }
        return Ok(true);
    }
    Ok(false)
}

#[test]
fn sampled_programs_parse_and_are_canonical() {
    let (exact, wide) = profiles();
    let units = builtin();
    for (text, is_wide) in [(&exact, false), (&wide, true)] {
        let rules = read_gbnf(text).unwrap();
        let mut sampler = GSampler::new(&rules);
        let mut compared = 0;
        let mut total = 0;
        for seed in [1, 2, 3] {
            property("sampled program of the profile", seed, 700, |rng| {
                let sample = sampler.sample(rng.next_u64());
                total += 1;
                if check_sample(&sample, &units, is_wide)? {
                    compared += 1;
                }
                Ok(())
            });
        }
        assert!(compared * 5 > total, "only {compared} of {total} compared");
    }
}

// -- Fixed programs -----------------------------------------------------------------------

/// Programs in canonical layout that the profile accepts.
const GOOD: &[&str] = &[
    "",
    "answer 1\n",
    "let paid = 3 * 9\nanswer 30 - paied\n",
    "answer a - -b\n",
    "answer - -3\n",
    "answer 2^- -3\n",
    "answer 3 km\n",
    "answer (2 m) * h\n",
    "answer 2 m * 3\n",
    "answer 5 USD * min(1, 2)\n",
    "answer 9.81 m/s^2\n",
    "answer (2 m)^2\n",
    "answer 15% + 1\n",
    "unit apple or apples\nunit dozen = 12 apples\nanswer 3 dozen in apples\n",
    "check 1 < x < 10 and not xs contains x\n",
    "type Pet is cat or dog\n\nanswer find a, b in Pet where a != b\n",
    "define f(n: Nat) gives Nat\n  when n is 0: 1\n  otherwise: n * f(n - 1)\nanswer f(5)\n",
    "answer estimate x^5 - x - 1 = 0 for x in 1..2 to 6 digits\n",
    "answer solve [x + y = 3, x - y = 1] for [x, y]\n",
    "answer 2 * (differentiate x^2 for x)\n",
    "answer [x for x in 1..3 where x > 1]\n",
    "answer count c in \"strawberry\"\n",
    "answer [1, (count x in xs)]\n",
    "answer [first(find q in xs lowest q), 2]\n",
    "answer {\"a\": 1, \"b\": 2}\n",
    "answer (a: 1, b: 2).a\n",
    "check (slope with x = 4) > 0\n",
    "prove all n in Nat: n >= 0\n",
    "tool price(item: Text) gives Map of List of Text to Quantity in km/h\n",
    "answer search s from (a: 0, b: 0) until s.b = 4: [(a: 3, b: s.b), (a: 0, b: s.b)]\n",
];

/// Texts that read, or nearly, but are not in canonical layout or would
/// read otherwise than they are derived; the profile rejects them.
const BAD: &[&str] = &[
    "answer 2 m * h\n",
    "answer 2 m * x\n",
    "answer 2 m^x\n",
    "answer --3\n",
    "answer a  + b\n",
    "answer a+b\n",
    "answer 3km\n",
    "answer [1,2]\n",
    "answer f (x)\n",
    "answer 1 + if a then b else c\n",
    "answer 2 * differentiate x^2 for x\n",
    "letx = 1\n",
    "let in = 1\n",
    "answer 1 -- note\n",
    "answer 1",
    "\nanswer 1\n",
    "answer 1\n\n\nanswer 2\n",
    "define f(n: Nat) gives Nat\nwhen n is 0: 1\n",
    "answer 12 apples/box\n",
    "answer [count x in xs, y in ys]\n",
];

#[test]
fn fixed_programs_are_accepted_or_rejected() {
    let units = builtin();
    let cfg = Cfg::new(&read_gbnf(&Grammar::core(&units).gbnf_model()).unwrap());
    for text in GOOD {
        assert!(cfg.accepts(text), "the profile rejects {text:?}");
        let mut with_apples = units.clone();
        with_apples.add("apple");
        with_apples.add("apples");
        with_apples.add("dozen");
        let p = parse(text, &with_apples).unwrap_or_else(|d| panic!("{}", d.render(text)));
        assert_eq!(print(&p), *text);
    }
    for text in BAD {
        assert!(!cfg.accepts(text), "the profile accepts {text:?}");
    }
}

// -- Stacks ---------------------------------------------------------------------------------

/// The stacks a llama.cpp-style sampler holds before the first character
/// of rule `r`: the paths from `r` down to a first character, where a rule
/// that derives nothing passes on to what follows it.
fn first_stacks(cfg: &Cfg, r: usize) -> u128 {
    struct Count<'a> {
        cfg: &'a Cfg,
        paths: BTreeMap<usize, u128>,
        empties: BTreeMap<usize, u128>,
    }
    impl Count<'_> {
        fn paths(&mut self, r: usize) -> u128 {
            if let Some(&n) = self.paths.get(&r) {
                return n;
            }
            // A rule met again on its own path adds no stack.
            self.paths.insert(r, 0);
            let cfg = self.cfg;
            let n = (0..cfg.prods[r].len()).fold(0u128, |n, p| {
                n.saturating_add(self.from(&cfg.prods[r][p], 0))
            });
            self.paths.insert(r, n);
            n
        }
        fn from(&mut self, prod: &[CSym], i: usize) -> u128 {
            match prod.get(i) {
                None => 1,
                Some(CSym::C(..)) => 1,
                Some(CSym::N(b)) => {
                    let b = *b;
                    let n = self.paths(b);
                    if self.cfg.nullable[b] {
                        let e = self.empties(b);
                        n.saturating_sub(e)
                            .saturating_add(e.saturating_mul(self.from(prod, i + 1)))
                    } else {
                        n
                    }
                }
            }
        }
        fn empties(&mut self, r: usize) -> u128 {
            if let Some(&n) = self.empties.get(&r) {
                return n;
            }
            self.empties.insert(r, 0);
            let cfg = self.cfg;
            let mut n = 0u128;
            for prod in &cfg.prods[r] {
                let mut ways = 1u128;
                for s in prod {
                    ways = match s {
                        CSym::C(..) => 0,
                        CSym::N(b) => ways.saturating_mul(self.empties(*b)),
                    };
                }
                n = n.saturating_add(ways);
            }
            self.empties.insert(r, n);
            n
        }
    }
    Count {
        cfg,
        paths: BTreeMap::new(),
        empties: BTreeMap::new(),
    }
    .paths(r)
}

#[test]
fn few_stacks_at_the_start_of_an_expression() {
    let text = Grammar::core(&builtin()).gbnf_model();
    let rules = read_gbnf(&text).unwrap();
    let cfg = Cfg::new(&rules);
    let at = |name: &str| rules.iter().position(|(n, _)| n == name).unwrap();
    let expr = first_stacks(&cfg, at("expr"));
    let root = first_stacks(&cfg, at("root"));
    eprintln!("stacks at the start of an expression: {expr}, of a program: {root}");
    assert!(expr < 200, "{expr} stacks at the start of an expression");
    assert!(root < 200, "{root} stacks at the start of a program");
}

//! The GBNF emitter: the fitted grammar of `fit.rs`, then the gap rules,
//! then the token rules as characters.
//!
//! GBNF is the grammar form of llama.cpp: `name ::= body`, one rule per line,
//! rule names of letters, digits and `-`, literals in double quotes,
//! character classes in brackets, `|`, `?`, `*`, `+` and brackets, `#`
//! comments. A rule's alternatives stay on its one line.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::fit::{FSym, Fitted, Gap, Shape, gbnf_name};
use super::rules::names;
use super::{CharSet, Grammar, Level, Term};

/// The header: what the grammar is and where it differs from the language.
const HEADER: &str = "\
# The core grammar of the language, generated from its keyword, operator and
# unit tables by `veri grammar`. Do not edit.
#
# Every gap between two tokens is explicit: `ws` may be empty; `sp` must hold
# at least one space, tab, line break or comment, and stands where the two
# tokens would otherwise run together; `wsm` and `spm` follow a `-` and cannot
# start with a comment. A comment runs from `--` to the end of the line.
#
# The grammar accepts exactly the programs that read without error, except:
# - It accepts programs that the checker rejects (an unknown name or type,
#   two answers, wrong types), and expressions nested deeper than 200 levels.
# - UNIT-NAME lists the built-in units only. A unit declared by a `unit`
#   statement or by the host is not a unit here: `unit apple` then `3 apple`
#   is rejected (narrower). After a unit and `*` or `/`, a value name spelled
#   like such a declared unit continues the unit when the program is read,
#   which the grammar does not know: `unit apple` then `2 m * apple ^ x` is
#   accepted here and rejected when read (wider).
# - A comment may follow a token directly. Where `--` stands directly between
#   two operands, as in `5--3`, it is accepted here as a comment and rejected
#   when read (wider).
";

/// A literal in double quotes.
pub(super) fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (' '..='~').contains(&c) => out.push(c),
            c => out.push_str(&hex(c)),
        }
    }
    out.push('"');
    out
}

fn hex(c: char) -> String {
    let n = u32::from(c);
    if n <= 0xFF {
        format!("\\x{n:02X}")
    } else if n <= 0xFFFF {
        format!("\\u{n:04X}")
    } else {
        format!("\\U{n:08X}")
    }
}

/// A character inside a class.
fn class_char(c: char) -> String {
    match c {
        '\\' | ']' | '[' | '^' | '-' => format!("\\{c}"),
        '\n' => "\\n".to_string(),
        '\t' => "\\t".to_string(),
        '\r' => "\\r".to_string(),
        c if (' '..='~').contains(&c) => c.to_string(),
        c => hex(c),
    }
}

pub(super) fn class(set: &CharSet) -> String {
    let mut out = String::from("[");
    if set.negated {
        out.push('^');
    }
    for &(lo, hi) in &set.ranges {
        out.push_str(&class_char(lo));
        if hi != lo {
            out.push('-');
            out.push_str(&class_char(hi));
        }
    }
    out.push(']');
    out
}

/// The set `set` without the characters `out`. `set` is not negated.
fn minus(set: &CharSet, out: &[char]) -> CharSet {
    let mut ranges = Vec::new();
    for &(lo, hi) in &set.ranges {
        let mut from = u32::from(lo);
        let to = u32::from(hi);
        let mut cuts: Vec<u32> = out
            .iter()
            .map(|&c| u32::from(c))
            .filter(|&c| from <= c && c <= to)
            .collect();
        cuts.sort_unstable();
        cuts.dedup();
        for cut in cuts {
            if cut > from
                && let (Some(a), Some(b)) = (char::from_u32(from), char::from_u32(cut - 1))
            {
                ranges.push((a, b));
            }
            from = cut + 1;
        }
        if from <= to
            && let (Some(a), Some(b)) = (char::from_u32(from), char::from_u32(to))
        {
            ranges.push((a, b));
        }
    }
    CharSet {
        negated: false,
        ranges,
    }
}

/// The first and following characters of a word pattern
/// `[first] [rest]*`, as `Except` requires.
pub(super) fn word_pattern(t: &Term) -> Option<(&CharSet, &CharSet)> {
    let Term::Seq(xs) = t else { return None };
    match xs.as_slice() {
        [Term::Chars(first), Term::Star(rest)] => match rest.as_ref() {
            Term::Chars(rest) => Some((first, rest)),
            _ => None,
        },
        _ => None,
    }
}

/// The literals a finite term derives: literals, alternatives of them, and
/// references to rules made of them.
pub(super) fn literals(g: &Grammar, t: &Term, out: &mut Vec<String>, depth: u32) {
    if depth > 16 {
        return;
    }
    match t {
        Term::Lit(s) => out.push(s.clone()),
        Term::Alt(xs) => xs.iter().for_each(|x| literals(g, x, out, depth + 1)),
        Term::Ref(name) => {
            if let Some(rule) = g.rule(name) {
                literals(g, &rule.body, out, depth + 1);
            }
        }
        _ => {}
    }
}

/// A trie of the excluded words.
#[derive(Default)]
struct Trie {
    word: bool,
    next: BTreeMap<char, Trie>,
}

impl Trie {
    fn insert(&mut self, w: &str) {
        let mut node = self;
        for c in w.chars() {
            node = node.next.entry(c).or_default();
        }
        node.word = true;
    }
}

/// The words of `[first] [rest]*` that are not in the trie: the part after
/// the characters that led to `node`, as one GBNF group.
fn trie_rest(node: &Trie, rest: &CharSet) -> String {
    let mut alts = Vec::new();
    for (c, child) in &node.next {
        alts.push(format!(
            "{} {}",
            quote(&c.to_string()),
            trie_rest(child, rest)
        ));
    }
    let taken: Vec<char> = node.next.keys().copied().collect();
    let free = minus(rest, &taken);
    if !free.ranges.is_empty() {
        alts.push(format!("{} {}*", class(&free), class(rest)));
    }
    let group = format!("( {} )", alts.join(" | "));
    // A prefix that is an excluded word cannot end here.
    if node.word {
        group
    } else {
        format!("{group}?")
    }
}

/// `Except` as GBNF: a word of the pattern that is none of the words.
fn except(g: &Grammar, base: &Term, words: &Term) -> String {
    let Some((first, rest)) = word_pattern(base) else {
        return term(g, base, true);
    };
    let mut list = Vec::new();
    literals(g, words, &mut list, 0);
    let mut trie = Trie::default();
    for w in &list {
        let mut cs = w.chars();
        let fits = cs.next().is_some_and(|c| first.contains(c)) && cs.all(|c| rest.contains(c));
        if fits {
            trie.insert(w);
        }
    }
    let mut alts = Vec::new();
    for (c, child) in &trie.next {
        alts.push(format!(
            "{} {}",
            quote(&c.to_string()),
            trie_rest(child, rest)
        ));
    }
    let taken: Vec<char> = trie.next.keys().copied().collect();
    let free = minus(first, &taken);
    if !free.ranges.is_empty() {
        alts.push(format!("{} {}*", class(&free), class(rest)));
    }
    format!("( {} )", alts.join(" | "))
}

/// A character-level term. `nested` asks for brackets around alternatives.
pub(super) fn term(g: &Grammar, t: &Term, nested: bool) -> String {
    match t {
        Term::Seq(xs) => {
            let parts: Vec<String> = xs.iter().map(|x| term(g, x, true)).collect();
            if nested && parts.len() > 1 {
                format!("( {} )", parts.join(" "))
            } else {
                parts.join(" ")
            }
        }
        Term::Alt(xs) => {
            let parts: Vec<String> = xs.iter().map(|x| term(g, x, false)).collect();
            if nested {
                format!("( {} )", parts.join(" | "))
            } else {
                parts.join(" | ")
            }
        }
        Term::Opt(x) => format!("{}?", term(g, x, true)),
        Term::Star(x) => format!("{}*", term(g, x, true)),
        Term::Plus(x) => format!("{}+", term(g, x, true)),
        Term::Lit(s) => quote(s),
        Term::Chars(set) => class(set),
        Term::Ref(name) => gbnf_name(g, name),
        Term::Except(base, words) => except(g, base, words),
    }
}

/// The GBNF of a gap.
fn gap(gap: Gap) -> &'static str {
    match gap {
        Gap::Any => "ws",
        Gap::Some => "sp",
        Gap::AnyAfterMinus => "wsm",
        Gap::SomeAfterMinus => "spm",
    }
}

/// The token and fragment rules `t` refers to, in grammar order, added to
/// `used`.
pub(super) fn refs(g: &Grammar, t: &Term, used: &mut Vec<String>, depth: u32) {
    if depth > 32 {
        return;
    }
    match t {
        Term::Seq(xs) | Term::Alt(xs) => xs.iter().for_each(|x| refs(g, x, used, depth + 1)),
        Term::Opt(x) | Term::Star(x) | Term::Plus(x) => refs(g, x, used, depth + 1),
        Term::Ref(name) => {
            if !used.contains(name) {
                used.push(name.clone());
                if let Some(rule) = g.rule(name) {
                    refs(g, &rule.body, used, depth + 1);
                }
            }
        }
        // The excluded words are spelled out in the trie.
        Term::Except(base, _) => refs(g, base, used, depth + 1),
        Term::Lit(_) | Term::Chars(_) => {}
    }
}

pub(super) fn emit(g: &Grammar, fitted: &Fitted) -> String {
    let mut out = String::from(HEADER);
    out.push('\n');
    for rule in &fitted.rules {
        let alts: Vec<String> = rule
            .alts
            .iter()
            .map(|alt| {
                // A bare empty RHS makes llama.cpp consume the next rule.
                if alt.is_empty() {
                    return quote("");
                }
                alt.iter()
                    .map(|sym| match sym {
                        FSym::Gap(k) => gap(*k).to_string(),
                        FSym::Tok(t) => match fitted.toks.get(*t).map(|t| &t.shape) {
                            Some(Shape::Lit(s)) => quote(s),
                            Some(Shape::Rule(i)) => g
                                .rules
                                .get(*i)
                                .map_or_else(String::new, |r| gbnf_name(g, &r.name)),
                            None => String::new(),
                        },
                        FSym::Rule(i) => fitted
                            .rules
                            .get(*i)
                            .map_or_else(String::new, |r| r.name.clone()),
                        FSym::Bom => format!("{}?", quote("\u{FEFF}")),
                        FSym::Tail(false) => "tail".to_string(),
                        FSym::Tail(true) => "wsm".to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        let _ = writeln!(out, "{} ::= {}", rule.name, alts.join(" | "));
    }
    let comment = gbnf_name(g, names::COMMENT);
    out.push('\n');
    let _ = writeln!(
        out,
        "ws ::= ( [ \\t\\n] | \"\\r\\n\" | {comment} \"\\n\" )*"
    );
    let _ = writeln!(
        out,
        "sp ::= ( [ \\t\\n] | \"\\r\\n\" | {comment} \"\\n\" ) ws"
    );
    let _ = writeln!(out, "wsm ::= ( ( [ \\t\\n] | \"\\r\\n\" ) ws )?");
    let _ = writeln!(out, "spm ::= ( [ \\t\\n] | \"\\r\\n\" ) ws");
    let _ = writeln!(out, "tail ::= ws {comment}?");
    out.push('\n');
    // The token rules the fitted grammar uses, then what they use.
    let mut used: Vec<String> = Vec::new();
    for t in &fitted.toks {
        if t.dead {
            continue;
        }
        if let Shape::Rule(i) = t.shape
            && let Some(rule) = g.rules.get(i)
            && !used.contains(&rule.name)
        {
            used.push(rule.name.clone());
            refs(g, &rule.body, &mut used, 0);
        }
    }
    if !used.iter().any(|n| n == names::COMMENT) {
        used.push(names::COMMENT.to_string());
    }
    for rule in &g.rules {
        if rule.level == Level::Syntax || !used.contains(&rule.name) {
            continue;
        }
        let _ = writeln!(
            out,
            "{} ::= {}",
            gbnf_name(g, &rule.name),
            term(g, &rule.body, false)
        );
    }
    out
}

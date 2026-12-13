//! The W3C EBNF emitter (the notation of the XML specification): one rule
//! per line, `name ::= body`, `/* */` comments.

use std::fmt::Write as _;

use super::super::LANGUAGE_NAME;
use super::{CharSet, Grammar, Level, Term};

/// What the rules alone do not say.
fn header() -> String {
    format!(
        "\
/* The core grammar of {LANGUAGE_NAME} in W3C EBNF, generated from the keyword,
   operator and unit tables by `veri grammar --ebnf`. Do not edit.

   Rules in lower case are over tokens; rules in upper case are tokens and
   their pieces, written as characters with nothing between them. Between two
   tokens any number of spaces, tabs, line breaks and COMMENTs may stand. One
   must stand where the two would otherwise read as one token: a word, or a
   number ending in `%`, before a word or a number; and `-` before `-`, which
   would start a COMMENT. A line break is a line feed, optionally after a
   carriage return; a byte-order mark may open the program.

   After a unit, `*` or `/` followed by a unit spelling that is not directly
   followed by `(` continues the unit, whatever the rules allow there; and a
   unit takes `^` only with a whole exponent. So `2 m * s ^ x` does not read,
   though the rules derive it. A unit declared by a `unit` statement is a
   unit from the next statement on; UNIT_NAME lists only the built-in units.

   The `_closed` and `_head` levels leave out the keyword forms that end in
   an expr, which would take a following comparison into their last part. */
"
    )
}

/// A character in a class or alone, as W3C EBNF writes it.
fn ch(c: char, in_class: bool) -> String {
    let special = in_class && matches!(c, ']' | '[' | '^' | '-' | '\\');
    if special || !(' '..='~').contains(&c) || c == ' ' {
        format!("#x{:X}", u32::from(c))
    } else {
        c.to_string()
    }
}

fn class(set: &CharSet) -> String {
    let mut out = String::from("[");
    if set.negated {
        out.push('^');
    }
    for &(lo, hi) in &set.ranges {
        out.push_str(&ch(lo, true));
        if hi != lo {
            out.push('-');
            out.push_str(&ch(hi, true));
        }
    }
    out.push(']');
    out
}

fn quote(s: &str) -> String {
    if s.contains('"') {
        format!("'{s}'")
    } else {
        format!("\"{s}\"")
    }
}

fn term(t: &Term, nested: bool) -> String {
    match t {
        Term::Seq(xs) => {
            let parts: Vec<String> = xs.iter().map(|x| term(x, true)).collect();
            if nested && parts.len() > 1 {
                format!("( {} )", parts.join(" "))
            } else {
                parts.join(" ")
            }
        }
        Term::Alt(xs) => {
            let parts: Vec<String> = xs.iter().map(|x| term(x, false)).collect();
            if nested && parts.len() > 1 {
                format!("( {} )", parts.join(" | "))
            } else {
                parts.join(" | ")
            }
        }
        Term::Opt(x) => format!("{}?", term(x, true)),
        Term::Star(x) => format!("{}*", term(x, true)),
        Term::Plus(x) => format!("{}+", term(x, true)),
        Term::Lit(s) => quote(s),
        Term::Chars(set) => class(set),
        Term::Ref(name) => name.clone(),
        Term::Except(base, words) => {
            let inner = format!("{} - {}", term(base, false), term(words, true));
            if nested {
                format!("( {inner} )")
            } else {
                inner
            }
        }
    }
}

pub(super) fn emit(g: &Grammar) -> String {
    let mut out = header();
    let mut level = Level::Syntax;
    for rule in &g.rules {
        if rule.level != level {
            out.push('\n');
            level = rule.level;
        }
        let _ = write!(out, "{} ::= {}", rule.name, term(&rule.body, false));
        if !rule.note.is_empty() {
            let _ = write!(out, "  /* {} */", rule.note);
        }
        out.push('\n');
    }
    out
}

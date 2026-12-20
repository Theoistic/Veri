//! The generation profile of the GBNF export (`veri grammar --model`).
//!
//! The full export (`gbnf.rs`) accepts any spacing and comments, which takes
//! the whitespace automaton of `fit.rs`: every rule is split by the state it
//! is entered and left in, and a sampler holding the grammar forks at every
//! level of an expression. This profile accepts the canonical layout of
//! grammar.md section 7 instead, on one line per statement and without
//! comments, so the spacing between two tokens is fixed and is written into
//! the literals: `" * "`, `", "`, `"let "`. It is built from the same rules
//! as the full export (`rules.rs`), with these changes:
//!
//! - **Spacing.** Each literal carries the spaces canonical layout puts
//!   around it, read from its class in the keyword and operator tables. A
//!   number and its unit have one space between them; `when` and
//!   `otherwise` start a line indented two spaces; each statement ends with
//!   a line break, and a blank line may stand before a statement.
//! - **Keyword forms only as a whole expression.** Canonical layout puts
//!   brackets around a keyword form used as an operand (section 7.3), so
//!   `expr` is a keyword form or an expression without one; the operator
//!   levels lose their keyword-form alternatives.
//! - **Unit continuation.** After a unit, `*` or `/` before a bare name
//!   would continue the unit, and `^` would take a unit exponent. The
//!   operands of `*`, `/` and `^` are split by whether they end in a unit,
//!   and after one that does, `^` does not follow and the operand after `*`
//!   or `/` does not start with a bare name; the formatter writes
//!   `(10 km) / h` there.
//! - **Two minus signs** are written `- -`, never `--`.
//! - **A `find` or `count` without `where`** stands only as the whole
//!   expression of a statement or inside brackets, where no comma can
//!   follow it; elsewhere a comma after it would start a binder group. A
//!   `find` that ends in `lowest` or `highest` stands anywhere.
//! - **Units.** The first unit of a unit expression is any `NAME` or
//!   `TYPE_NAME`, so that units a program declares can be written; a
//!   spelling that is no unit is the reading error `unknown_unit` (or
//!   `not_a_unit` after `in`). After `*` or `/` only the built-in spellings.
//! - **Sharing.** Rules that derive the same are merged, and alternatives
//!   that start alike share their start, so that a sampler holds few stacks.
//!
//! The profile accepts a subset of the full grammar's programs, spaced
//! canonically, plus quantities with undeclared units.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::super::keyword::{Grouping, KEYWORDS, OPERATORS, POSITION_WORDS, WordClass};
use super::fit::gbnf_name;
use super::gbnf::{quote, refs, term};
use super::rules::names;
use super::{Grammar, Level, Term};

/// The header of the profile.
const HEADER: &str = "\
# The generation profile of the core grammar, generated from its keyword,
# operator and unit tables by `veri grammar --model`. Do not edit.
#
# It accepts programs in the canonical layout of `veri format`, with no
# comments and each statement on one line (a statement the formatter breaks
# over several lines is written unbroken; `veri format` breaks it again).
# Spacing is fixed, so no rule has a whitespace variant. Besides what the
# full grammar leaves to the checker, it accepts as the first unit of a unit
# expression a spelling that is neither built in nor declared (the reading
# error unknown_unit or not_a_unit); after * or / in a unit it lists the
# built-in spellings only.
";

/// The rule every expression position refers to.
const EXPR: &str = "expr";
/// The rule whose alternatives are the keyword forms.
const KEYWORD_FORM: &str = "keyword_form";
/// The rule of a unit expression: what a quantity ends in.
const UNIT_EXPR: &str = "unit_expr";
/// A unit with its exponent.
const UNIT_TERM: &str = "unit_term";
/// The rules inside which symbols have no spaces: `km/h`, `m/s^2`.
const UNIT_RULES: [&str; 2] = [UNIT_EXPR, UNIT_TERM];
/// The token of the wide form of a unit: any word.
const UNIT_WORD: &str = "UNIT_WORD";
/// The words that start a line of their own, indented two spaces.
const CLAUSE_WORDS: [&str; 2] = ["when", "otherwise"];
/// The tokens that are a bare value name.
const VALUE_NAMES: [&str; 2] = [names::UNIT_LIKE_NAME, "OTHER_NAME"];
/// The two together: a bare value name. The full grammar splits them for
/// unit continuation; here a bare name never follows a unit, so they are
/// one NAME (one trie for a sampler to hold, not two).
const VALUE_NAME: &str = "VALUE_NAME";
/// The token a value name is spelled as.
const NAME: &str = "NAME";
/// The operators after which a unit continues.
const UNIT_OPERATORS: [&str; 2] = ["*", "/"];
/// The operator that takes a unit exponent after a unit.
const CARET: &str = "^";
/// The line indentation of a clause.
const CLAUSE_INDENT: &str = "\n  ";

// -- The output form -----------------------------------------------------------

/// A GBNF expression of the profile.
#[derive(Clone, Debug, PartialEq, Eq)]
enum G {
    /// The characters, as they stand.
    Lit(String),
    /// A rule of the profile, by its GBNF name.
    Ref(String),
    Seq(Vec<G>),
    Alt(Vec<G>),
    Opt(Box<G>),
    Star(Box<G>),
    Plus(Box<G>),
}

impl G {
    /// The empty text.
    fn empty() -> G {
        G::Seq(Vec::new())
    }

    /// One after the other, with adjacent literals joined.
    fn seq(items: Vec<G>) -> G {
        let mut out: Vec<G> = Vec::new();
        for item in items {
            match item {
                G::Seq(inner) => {
                    for i in inner {
                        push_joined(&mut out, i);
                    }
                }
                other => push_joined(&mut out, other),
            }
        }
        if out.len() == 1 {
            out.pop().unwrap_or_else(G::empty)
        } else {
            G::Seq(out)
        }
    }

    /// One of them; a single one stands alone.
    fn alt(mut items: Vec<G>) -> G {
        if items.len() == 1 {
            items.pop().unwrap_or_else(G::empty)
        } else {
            G::Alt(items)
        }
    }

    fn print(&self, nested: bool, out: &mut String) {
        match self {
            G::Lit(s) => out.push_str(&quote(s)),
            G::Ref(n) => out.push_str(n),
            G::Seq(xs) if xs.is_empty() => out.push_str("\"\""),
            G::Seq(xs) => {
                let group = nested && xs.len() > 1;
                if group {
                    out.push_str("( ");
                }
                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        out.push(' ');
                    }
                    x.print(true, out);
                }
                if group {
                    out.push_str(" )");
                }
            }
            G::Alt(xs) => {
                if nested {
                    out.push_str("( ");
                }
                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        out.push_str(" | ");
                    }
                    x.print(false, out);
                }
                if nested {
                    out.push_str(" )");
                }
            }
            G::Opt(x) => postfix(x, '?', out),
            G::Star(x) => postfix(x, '*', out),
            G::Plus(x) => postfix(x, '+', out),
        }
    }

    /// Renames the references by `map`.
    fn rename(&mut self, map: &BTreeMap<String, String>) {
        match self {
            G::Ref(n) => {
                if let Some(m) = map.get(n) {
                    *n = m.clone();
                }
            }
            G::Seq(xs) | G::Alt(xs) => xs.iter_mut().for_each(|x| x.rename(map)),
            G::Opt(x) | G::Star(x) | G::Plus(x) => x.rename(map),
            G::Lit(_) => {}
        }
    }

    /// The references, added to `out`.
    fn names<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            G::Ref(n) => out.push(n),
            G::Seq(xs) | G::Alt(xs) => xs.iter().for_each(|x| x.names(out)),
            G::Opt(x) | G::Star(x) | G::Plus(x) => x.names(out),
            G::Lit(_) => {}
        }
    }
}

fn push_joined(out: &mut Vec<G>, item: G) {
    if let (Some(G::Lit(a)), G::Lit(b)) = (out.last_mut(), &item) {
        // One space between two literals that both ask for one, and none
        // before a closing bracket or a separator: `otherwise: `.
        if a.ends_with(' ') && (b.starts_with(' ') || b.starts_with([':', ',', ')', ']', '}'])) {
            a.pop();
        }
        a.push_str(b);
        return;
    }
    if item != G::empty() {
        out.push(item);
    }
}

fn postfix(x: &G, op: char, out: &mut String) {
    let atom = matches!(x, G::Lit(_) | G::Ref(_)) || matches!(x, G::Seq(v) if v.is_empty());
    if atom {
        x.print(true, out);
    } else {
        out.push_str("( ");
        x.print(false, out);
        out.push_str(" )");
    }
    out.push(op);
}

// -- Keyword forms only as a whole expression -----------------------------------

/// The syntax rules of `g`, with the keyword forms taken out of the operator
/// levels and put at the head of `expr`.
fn whole_forms(g: &Grammar) -> Result<BTreeMap<String, Term>, String> {
    let forms: Vec<String> = match g.rule(KEYWORD_FORM).map(|r| &r.body) {
        Some(Term::Alt(xs)) => xs
            .iter()
            .filter_map(|x| match x {
                Term::Ref(n) => Some(n.clone()),
                _ => None,
            })
            .collect(),
        _ => return Err(format!("{KEYWORD_FORM} is not a choice of rules")),
    };
    let is_form = |n: &str| n == KEYWORD_FORM || forms.iter().any(|f| f == n);
    let syntax = |n: &str| g.rule(n).is_some_and(|r| r.level == Level::Syntax);
    let expr = g.rule(EXPR).ok_or_else(|| format!("no rule {EXPR}"))?;
    // The rules an expression is made of, other than `expr` and the forms.
    let mut tower: BTreeSet<String> = BTreeSet::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut work: Vec<&Term> = vec![&expr.body];
    while let Some(t) = work.pop() {
        let mut found = Vec::new();
        refs_in(t, &mut found);
        for n in found {
            if syntax(n)
                && seen.insert(n)
                && let Some(r) = g.rule(n)
            {
                work.push(&r.body);
                if !is_form(n) && n != EXPR {
                    tower.insert(n.to_string());
                }
            }
        }
    }
    // Those that reach a keyword form without passing through `expr`.
    let mut reach: BTreeSet<String> = BTreeSet::new();
    loop {
        let before = reach.len();
        for n in &tower {
            if let Some(r) = g.rule(n) {
                let mut found = Vec::new();
                refs_in(&r.body, &mut found);
                if found.iter().any(|m| is_form(m) || reach.contains(*m)) {
                    reach.insert(n.clone());
                }
            }
        }
        if reach.len() == before {
            break;
        }
    }
    let mut out = BTreeMap::new();
    for r in g.rules.iter().filter(|r| r.level == Level::Syntax) {
        let body = if r.name == EXPR {
            Term::Alt(vec![Term::Ref(KEYWORD_FORM.to_string()), r.body.clone()])
        } else if reach.contains(&r.name) {
            drop_forms(&r.body, &is_form)?
                .ok_or_else(|| format!("{} is only keyword forms", r.name))?
        } else {
            r.body.clone()
        };
        out.insert(r.name.clone(), body);
    }
    where_needed(&mut out)?;
    Ok(out)
}

/// The forms whose `where` may be left out.
const OPEN_FORMS: [&str; 2] = ["find_expr", "count_expr"];
/// An expression that no comma can follow.
const WHOLE_EXPR: &str = "whole_expr";
/// The keyword forms of [`WHOLE_EXPR`].
const WHOLE_FORM: &str = "whole_keyword_form";
/// The rules whose expressions end their statement.
const WHOLE_EXPR_AT: [&str; 6] = [
    "let_stmt",
    "check_stmt",
    "answer_stmt",
    "define_body",
    "when_clause",
    "otherwise_clause",
];

/// A `find` or `count` with no `where` takes the binder groups that follow
/// it after a comma (grammar.md section 4.4), and canonical layout brackets
/// such a form at the end of a list, record, map or call item. So the form
/// stands without `where` only where no comma can follow it: as the whole
/// expression of a statement or inside brackets. Everywhere else its
/// `where` is required, unless a `lowest` or `highest` clause ends it: the
/// binder groups are over by then, so a comma after that clause is safe.
fn where_needed(rules: &mut BTreeMap<String, Term>) -> Result<(), String> {
    let mut whole_forms = rules
        .get(KEYWORD_FORM)
        .cloned()
        .ok_or_else(|| format!("no rule {KEYWORD_FORM}"))?;
    for f in OPEN_FORMS {
        let open = rules
            .get(f)
            .cloned()
            .ok_or_else(|| format!("no rule {f}"))?;
        let Term::Seq(xs) = &open else {
            return Err(format!("{f} is not a sequence"));
        };
        let mut found = false;
        let mut closed: Vec<Term> = Vec::with_capacity(xs.len());
        let mut rest = xs.iter().peekable();
        while let Some(x) = rest.next() {
            match x {
                Term::Opt(y)
                    if !found
                        && matches!(&**y, Term::Seq(s)
                            if matches!(s.first(), Some(Term::Lit(w)) if w == "where")) =>
                {
                    found = true;
                    // A clause after the `where` (`lowest` or `highest` with
                    // its expression) ends the form in an expression too, so
                    // with that clause the `where` may still be left out.
                    if let Some(Term::Opt(tail)) = rest.peek() {
                        closed.push(Term::Alt(vec![
                            Term::Seq(vec![(**y).clone(), Term::Opt(tail.clone())]),
                            (**tail).clone(),
                        ]));
                        rest.next();
                    } else {
                        closed.push((**y).clone());
                    }
                }
                _ => closed.push(x.clone()),
            }
        }
        if !found {
            return Err(format!("{f} has no optional where"));
        }
        let open_name = format!("{f}_open");
        rename_ref(&mut whole_forms, f, &open_name);
        rules.insert(f.to_string(), Term::Seq(closed));
        rules.insert(open_name, open);
    }
    let tower = match rules.get(EXPR) {
        Some(Term::Alt(xs)) if xs.len() == 2 => xs[1].clone(),
        _ => return Err(format!("{EXPR} is not a keyword form or an expression")),
    };
    rules.insert(WHOLE_FORM.to_string(), whole_forms);
    rules.insert(
        WHOLE_EXPR.to_string(),
        Term::Alt(vec![Term::Ref(WHOLE_FORM.to_string()), tower]),
    );
    for (name, body) in rules.iter_mut() {
        if WHOLE_EXPR_AT.contains(&name.as_str()) {
            rename_ref(body, EXPR, WHOLE_EXPR);
        } else {
            bracketed_whole(body);
        }
    }
    Ok(())
}

/// `t` with each reference to `from` made to `to`.
fn rename_ref(t: &mut Term, from: &str, to: &str) {
    match t {
        Term::Ref(n) if n == from => *n = to.to_string(),
        Term::Seq(xs) | Term::Alt(xs) => xs.iter_mut().for_each(|x| rename_ref(x, from, to)),
        Term::Opt(x) | Term::Star(x) | Term::Plus(x) => rename_ref(x, from, to),
        _ => {}
    }
}

/// `t` with each `( expr )` made `( whole_expr )`.
fn bracketed_whole(t: &mut Term) {
    match t {
        Term::Seq(xs)
            if matches!(xs.as_slice(), [Term::Lit(a), Term::Ref(e), Term::Lit(b)]
                if a == "(" && e == EXPR && b == ")") =>
        {
            xs[1] = Term::Ref(WHOLE_EXPR.to_string());
        }
        Term::Seq(xs) | Term::Alt(xs) => xs.iter_mut().for_each(bracketed_whole),
        Term::Opt(x) | Term::Star(x) | Term::Plus(x) => bracketed_whole(x),
        _ => {}
    }
}

/// The names `t` refers to.
fn refs_in<'a>(t: &'a Term, out: &mut Vec<&'a str>) {
    match t {
        Term::Ref(n) => out.push(n),
        Term::Seq(xs) | Term::Alt(xs) => xs.iter().for_each(|x| refs_in(x, out)),
        Term::Opt(x) | Term::Star(x) | Term::Plus(x) => refs_in(x, out),
        Term::Except(a, b) => {
            refs_in(a, out);
            refs_in(b, out);
        }
        Term::Lit(_) | Term::Chars(_) => {}
    }
}

/// `t` without its alternatives that are keyword forms.
fn drop_forms(t: &Term, is_form: &dyn Fn(&str) -> bool) -> Result<Option<Term>, String> {
    Ok(match t {
        Term::Ref(n) if is_form(n) => None,
        Term::Alt(xs) => {
            let mut kept = Vec::new();
            for x in xs {
                if let Some(y) = drop_forms(x, is_form)? {
                    kept.push(y);
                }
            }
            match kept.len() {
                0 => None,
                1 => kept.pop(),
                _ => Some(Term::Alt(kept)),
            }
        }
        _ => {
            let mut found = Vec::new();
            refs_in(t, &mut found);
            if found.iter().any(|n| is_form(n)) {
                return Err(format!("a keyword form outside a choice: {t:?}"));
            }
            Some(t.clone())
        }
    })
}

/// The first unit of a unit expression in the wide form: any `NAME` or
/// `TYPE_NAME`, so that units a program declares can be written. Only the
/// first: after `*` or `/` a spelling the reader does not know as a unit
/// ends the unit, and the text would no longer read.
fn wide_first_unit(rules: &mut BTreeMap<String, Term>) -> Result<(), String> {
    let term = rules
        .get(UNIT_TERM)
        .cloned()
        .ok_or_else(|| format!("no rule {UNIT_TERM}"))?;
    let wide = format!("{UNIT_TERM}~w");
    let Some(Term::Seq(xs)) = rules.get_mut(UNIT_EXPR) else {
        return Err(format!("{UNIT_EXPR} is not a sequence"));
    };
    match xs.first_mut() {
        Some(Term::Ref(n)) if n == UNIT_TERM => *n = wide.clone(),
        _ => return Err(format!("{UNIT_EXPR} does not start with {UNIT_TERM}")),
    }
    let Term::Seq(mut parts) = term else {
        return Err(format!("{UNIT_TERM} is not a sequence"));
    };
    match parts.first_mut() {
        Some(Term::Ref(n)) if n == names::UNIT_NAME => *n = UNIT_WORD.to_string(),
        _ => return Err(format!("{UNIT_TERM} does not start with a unit")),
    }
    rules.insert(wide, Term::Seq(parts));
    Ok(())
}

/// Replaces the two kinds of value name, where both are alternatives, by
/// one.
fn one_value_name(t: &mut Term) {
    match t {
        Term::Alt(xs) => {
            let is_value =
                |x: &Term| matches!(x, Term::Ref(n) if VALUE_NAMES.contains(&n.as_str()));
            if VALUE_NAMES
                .iter()
                .all(|v| xs.iter().any(|x| matches!(x, Term::Ref(n) if n == v)))
                && let Some(at) = xs.iter().position(is_value)
            {
                xs.retain(|x| !is_value(x));
                xs.insert(at.min(xs.len()), Term::Ref(VALUE_NAME.to_string()));
            }
            xs.iter_mut().for_each(one_value_name);
        }
        Term::Seq(xs) => xs.iter_mut().for_each(one_value_name),
        Term::Opt(x) | Term::Star(x) | Term::Plus(x) => one_value_name(x),
        _ => {}
    }
}

// -- Classes ---------------------------------------------------------------------

/// A derivation starts with a bare value name.
const START_NAME: u8 = 1;
/// … with `-`.
const START_MINUS: u8 = 2;
/// … with another literal.
const START_LIT: u8 = 4;
/// … with another token.
const START_TOK: u8 = 8;
/// Any start.
const START_ANY: u8 = 15;
/// A derivation ends in a unit.
const END_UNIT: u8 = 1;
/// … in anything else.
const END_OTHER: u8 = 2;
/// Any end.
const END_ANY: u8 = 3;

/// How the derivations of a term start and end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Class {
    starts: u8,
    ends: u8,
    /// The last token: `LAST_LIT`, `LAST_TOK` or both.
    last: u8,
    nullable: bool,
}

/// A derivation ends with a literal, which carries its own spaces.
const LAST_LIT: u8 = 1;
/// … with a token: a name, number or text.
const LAST_TOK: u8 = 2;

impl Class {
    fn union(self, o: Class) -> Class {
        Class {
            starts: self.starts | o.starts,
            ends: self.ends | o.ends,
            last: self.last | o.last,
            nullable: self.nullable || o.nullable,
        }
    }
}

/// Which derivations a variant of a rule keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Var {
    starts: u8,
    ends: u8,
}

impl Var {
    fn ends(ends: u8) -> Var {
        Var {
            starts: START_ANY,
            ends,
        }
    }

    fn starts(starts: u8) -> Var {
        Var {
            starts,
            ends: END_ANY,
        }
    }

    /// A short code for rule names.
    fn code(self) -> String {
        let mut out = String::new();
        match self.ends {
            END_UNIT => out.push('u'),
            END_OTHER => out.push('o'),
            _ => {}
        }
        match self.starts {
            START_ANY => {}
            s if s == START_ANY & !START_NAME => out.push('s'),
            s if s == START_ANY & !START_MINUS => out.push('p'),
            START_MINUS => out.push('m'),
            s => {
                let _ = write!(out, "x{s}");
            }
        }
        out
    }
}

// -- The profile under construction --------------------------------------------------

/// What a rule of the profile is.
#[derive(Clone, Debug)]
enum Def {
    /// A rule of the grammar.
    Base,
    /// The derivations of a rule that a variant keeps.
    Variant(String, Var),
    /// A rule the rewrite of `*` and `/` makes; it continues an expression.
    Helper(Term),
    /// A rule followed by what comes after it: the first helper after a
    /// derivation that does not end in a unit, the second after one that
    /// does. The choice is made where the derivation ends, so a sampler
    /// holds one stack, not two, while the operand is open.
    Continued(String, Cont),
}

/// The two helpers that may follow an operand of `*` and `/`.
type Cont = (String, String);

struct Model<'g> {
    g: &'g Grammar,
    /// The syntax rules, keyword forms only as a whole expression.
    rules: BTreeMap<String, Term>,
    /// Every rule of the profile.
    defs: BTreeMap<String, Def>,
    /// The classes of the rules.
    class: BTreeMap<String, Class>,
    /// The bodies after the rewrite of unit continuation.
    bodies: BTreeMap<String, Term>,
    /// The variants made so far.
    variants: BTreeMap<(String, Var), String>,
    /// The token rules referred to.
    tokens: Vec<String>,
}

impl<'g> Model<'g> {
    fn new(g: &'g Grammar, wide_units: bool) -> Result<Model<'g>, String> {
        let mut rules = whole_forms(g)?;
        if wide_units {
            wide_first_unit(&mut rules)?;
        }
        for body in rules.values_mut() {
            one_value_name(body);
        }
        let defs = rules.keys().map(|n| (n.clone(), Def::Base)).collect();
        let mut m = Model {
            g,
            rules,
            defs,
            class: BTreeMap::new(),
            bodies: BTreeMap::new(),
            variants: BTreeMap::new(),
            tokens: Vec::new(),
        };
        loop {
            let mut changed = false;
            let names: Vec<String> = m.rules.keys().cloned().collect();
            for n in names {
                let body = m
                    .rules
                    .get(&n)
                    .cloned()
                    .unwrap_or_else(|| Term::Seq(Vec::new()));
                let c = m.class_of(&body);
                let old = m.class.get(&n).copied().unwrap_or_default();
                let new = old.union(c);
                if new != old {
                    m.class.insert(n, new);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        Ok(m)
    }

    fn is_token(&self, n: &str) -> bool {
        n == UNIT_WORD
            || n == VALUE_NAME
            || self.g.rule(n).is_some_and(|r| r.level != Level::Syntax)
    }

    /// The class of a term, from the classes of the rules found so far.
    fn class_of(&self, t: &Term) -> Class {
        let leaf = |starts| Class {
            starts,
            ends: END_OTHER,
            last: if starts & (START_LIT | START_MINUS) != 0 {
                LAST_LIT
            } else {
                LAST_TOK
            },
            nullable: false,
        };
        match t {
            Term::Lit(s) if s.is_empty() => Class {
                nullable: true,
                ..Class::default()
            },
            Term::Lit(s) if s == "-" => leaf(START_MINUS),
            Term::Lit(_) => leaf(START_LIT),
            Term::Chars(_) | Term::Except(..) => leaf(START_TOK),
            Term::Ref(n) if n == UNIT_EXPR => Class {
                ends: END_UNIT,
                ..leaf(START_TOK)
            },
            Term::Ref(n) if n == VALUE_NAME || VALUE_NAMES.contains(&n.as_str()) => {
                leaf(START_NAME)
            }
            Term::Ref(n) if self.is_token(n) => leaf(START_TOK),
            Term::Ref(n) => self.class.get(n).copied().unwrap_or_default(),
            Term::Seq(xs) => {
                let cs: Vec<Class> = xs.iter().map(|x| self.class_of(x)).collect();
                let mut c = Class {
                    nullable: cs.iter().all(|c| c.nullable),
                    ..Class::default()
                };
                for x in &cs {
                    c.starts |= x.starts;
                    if !x.nullable {
                        break;
                    }
                }
                for x in cs.iter().rev() {
                    c.ends |= x.ends;
                    c.last |= x.last;
                    if !x.nullable {
                        break;
                    }
                }
                c
            }
            Term::Alt(xs) => xs
                .iter()
                .map(|x| self.class_of(x))
                .fold(Class::default(), Class::union),
            Term::Opt(x) | Term::Star(x) => Class {
                nullable: true,
                ..self.class_of(x)
            },
            Term::Plus(x) => self.class_of(x),
        }
    }

    /// The name of the variant of rule `n` that keeps `v`.
    fn variant(&mut self, n: &str, v: Var) -> String {
        let key = (n.to_string(), v);
        if let Some(name) = self.variants.get(&key) {
            return name.clone();
        }
        let name = format!("{n}~{}", v.code());
        let base = self.class.get(n).copied().unwrap_or_default();
        self.class.insert(
            name.clone(),
            Class {
                starts: base.starts & v.starts,
                ends: base.ends & v.ends,
                ..base
            },
        );
        self.defs
            .insert(name.clone(), Def::Variant(n.to_string(), v));
        self.variants.insert(key, name.clone());
        name
    }

    /// The derivations of `t` that `v` keeps, or `None` when there are none.
    fn restrict(&mut self, t: &Term, v: Var) -> Result<Option<Term>, String> {
        let c = self.class_of(t);
        if c.starts & !v.starts == 0 && c.ends & !v.ends == 0 {
            return Ok(Some(t.clone()));
        }
        if !c.nullable && (c.starts & v.starts == 0 || c.ends & v.ends == 0) {
            return Ok(None);
        }
        match t {
            Term::Ref(n) if !self.is_token(n) => Ok(Some(Term::Ref(self.variant(n, v)))),
            Term::Alt(xs) => {
                let mut kept = Vec::new();
                for x in xs {
                    if let Some(y) = self.restrict(x, v)? {
                        kept.push(y);
                    }
                }
                Ok(match kept.len() {
                    0 => None,
                    1 => kept.pop(),
                    _ => Some(Term::Alt(kept)),
                })
            }
            Term::Seq(xs) if xs.len() == 1 => match xs.first() {
                Some(x) => self.restrict(x, v),
                None => Ok(None),
            },
            Term::Seq(xs) => {
                let mut xs = xs.clone();
                if v.starts != START_ANY {
                    let Some(first) = xs.first().cloned() else {
                        return Ok(None);
                    };
                    if self.class_of(&first).nullable {
                        return Err(format!("cannot restrict the start of {t:?}"));
                    }
                    match self.restrict(&first, Var::starts(v.starts))? {
                        Some(h) => xs[0] = h,
                        None => return Ok(None),
                    }
                }
                if v.ends == END_ANY {
                    Ok(Some(Term::Seq(xs)))
                } else {
                    self.restrict_tail(xs, v.ends)
                }
            }
            Term::Opt(x) => Ok(Some(match self.restrict(x, v)? {
                Some(y) => Term::Opt(Box::new(y)),
                None => Term::Seq(Vec::new()),
            })),
            _ => Err(format!("cannot restrict {t:?}")),
        }
    }

    /// The sequence `xs`, keeping the derivations whose end `ends` allows.
    fn restrict_tail(&mut self, mut xs: Vec<Term>, ends: u8) -> Result<Option<Term>, String> {
        let v = Var::ends(ends);
        let Some(last) = xs.pop() else {
            return Err("cannot restrict the end of nothing".to_string());
        };
        if !self.class_of(&last).nullable {
            return Ok(self.restrict(&last, v)?.map(|l| {
                xs.push(l);
                Term::Seq(xs)
            }));
        }
        let Term::Opt(y) = &last else {
            return Err(format!("cannot restrict the end of {last:?}"));
        };
        let with_y = self.restrict(y, v)?;
        let pre = self.class_of(&Term::Seq(xs.clone()));
        let with = |y: Term| {
            let mut s = xs.clone();
            s.push(y);
            Term::Seq(s)
        };
        if pre.ends & !ends == 0 {
            // Without `y` the sequence ends as it may.
            return Ok(Some(match with_y {
                Some(y) => with(Term::Opt(Box::new(y))),
                None => Term::Seq(xs),
            }));
        }
        if pre.ends & ends == 0 && !pre.nullable {
            return Ok(with_y.map(with));
        }
        let without = self.restrict_tail(xs.clone(), ends)?;
        let both: Vec<Term> = without.into_iter().chain(with_y.map(with)).collect();
        Ok(match both.len() {
            0 => None,
            1 => both.into_iter().next(),
            _ => Some(Term::Alt(both)),
        })
    }
}

// -- Unit continuation -------------------------------------------------------------

/// The literals of an operator choice: `"*"` or `( "*" | "/" )`.
fn literal_list(t: &Term) -> Option<Vec<String>> {
    match t {
        Term::Lit(s) => Some(vec![s.clone()]),
        Term::Alt(xs) => xs
            .iter()
            .map(|x| match x {
                Term::Lit(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

fn lit_choice(ops: &[String]) -> Term {
    let mut alts: Vec<Term> = ops.iter().map(|o| Term::Lit(o.clone())).collect();
    if alts.len() == 1 {
        alts.pop().unwrap_or_else(|| Term::Seq(Vec::new()))
    } else {
        Term::Alt(alts)
    }
}

/// Whether `t` starts with `^`: `Some(true)` when it must, `Some(false)` when
/// it may be empty instead.
fn caret_first(t: &Term) -> Option<bool> {
    match t {
        Term::Lit(s) if s == CARET => Some(true),
        Term::Seq(xs) => xs.first().and_then(caret_first),
        Term::Opt(x) => caret_first(x).map(|_| false),
        _ => None,
    }
}

impl Model<'_> {
    /// The body of a rule of the profile, rewritten for unit continuation.
    fn body(&mut self, n: &str) -> Result<Term, String> {
        if let Some(b) = self.bodies.get(n) {
            return Ok(b.clone());
        }
        let body = match self.defs.get(n).cloned() {
            Some(Def::Base) => {
                let t = self
                    .rules
                    .get(n)
                    .cloned()
                    .ok_or_else(|| format!("no rule {n}"))?;
                self.rewrite(n, &t)?
            }
            Some(Def::Variant(base, v)) => {
                let t = self.body(&base)?;
                self.restrict(&t, v)?
                    .ok_or_else(|| format!("the variant {n} is empty"))?
            }
            Some(Def::Helper(t)) => t,
            Some(Def::Continued(base, k)) => {
                let t = self.body(&base)?;
                self.cps(&t, &k)?
            }
            None => return Err(format!("no rule {n}")),
        };
        self.bodies.insert(n.to_string(), body.clone());
        Ok(body)
    }

    /// `t` with the operands of `*`, `/` and `^` split by whether they end in
    /// a unit.
    fn rewrite(&mut self, rule: &str, t: &Term) -> Result<Term, String> {
        Ok(match t {
            Term::Seq(xs) => {
                let mut ys = Vec::new();
                for x in xs {
                    ys.push(self.rewrite(rule, x)?);
                }
                self.rewrite_seq(rule, ys)?
            }
            Term::Alt(xs) => {
                let mut ys = Vec::new();
                for x in xs {
                    ys.push(self.rewrite(rule, x)?);
                }
                Term::Alt(ys)
            }
            Term::Opt(x) => Term::Opt(Box::new(self.rewrite(rule, x)?)),
            Term::Star(x) => Term::Star(Box::new(self.rewrite(rule, x)?)),
            Term::Plus(x) => Term::Plus(Box::new(self.rewrite(rule, x)?)),
            _ => t.clone(),
        })
    }

    fn ends_in_unit(&self, t: &Term) -> bool {
        self.class_of(t).ends & END_UNIT != 0
    }

    fn rewrite_seq(&mut self, rule: &str, xs: Vec<Term>) -> Result<Term, String> {
        // `x ( op y )*` with `*` or `/` among the operators.
        if let [x, Term::Star(inner)] = xs.as_slice()
            && let Term::Seq(parts) = inner.as_ref()
            && let [ops, y] = parts.as_slice()
            && let Some(ops) = literal_list(ops)
            && ops.iter().any(|o| UNIT_OPERATORS.contains(&o.as_str()))
            && (self.ends_in_unit(x) || self.ends_in_unit(y))
        {
            return self.operator_chain(rule, x, &ops, y);
        }
        // An operand before `^`.
        let at = xs
            .windows(2)
            .position(|w| self.ends_in_unit(&w[0]) && w.get(1).and_then(caret_first).is_some());
        let Some(i) = at else {
            return Ok(Term::Seq(xs));
        };
        let must = xs.get(i + 1).and_then(caret_first) == Some(true);
        let other = self
            .restrict(&xs[i], Var::ends(END_OTHER))?
            .ok_or_else(|| format!("no operand of ^ in {rule}"))?;
        let mut without_unit = xs.clone();
        without_unit[i] = other;
        if must {
            return Ok(Term::Seq(without_unit));
        }
        let mut alts = Vec::new();
        if let Some(unit) = self.restrict(&xs[i], Var::ends(END_UNIT))? {
            let mut with_unit = xs.clone();
            with_unit[i] = unit;
            with_unit.remove(i + 1);
            alts.push(Term::Seq(with_unit));
        }
        alts.push(Term::Seq(without_unit));
        Ok(Term::Alt(alts))
    }

    /// `x ( op y )*`, where after an operand that ends in a unit, `*` and
    /// `/` are not followed by a bare name: two helper rules, one for after
    /// an operand that ends in a unit and one for after any other, and each
    /// operand followed by the one its end calls for.
    fn operator_chain(
        &mut self,
        rule: &str,
        x: &Term,
        ops: &[String],
        y: &Term,
    ) -> Result<Term, String> {
        let k: Cont = (format!("{rule}~to"), format!("{rule}~tu"));
        if self.defs.contains_key(&k.0) {
            return Err(format!("two operator chains in {rule}"));
        }
        let (unit_ops, plain_ops): (Vec<String>, Vec<String>) = ops
            .iter()
            .cloned()
            .partition(|o| UNIT_OPERATORS.contains(&o.as_str()));
        let op_class = self.class_of(&lit_choice(ops));
        let y_class = self.class_of(y);
        for name in [&k.0, &k.1] {
            self.class.insert(
                name.clone(),
                Class {
                    starts: op_class.starts,
                    ends: y_class.ends,
                    last: y_class.last,
                    nullable: true,
                },
            );
        }
        let any = Term::Seq(vec![lit_choice(ops), self.cps(y, &k)?]);
        let mut after_unit = Vec::new();
        if !plain_ops.is_empty() {
            after_unit.push(Term::Seq(vec![lit_choice(&plain_ops), self.cps(y, &k)?]));
        }
        if let Some(no_name) = self.restrict(y, Var::starts(START_ANY & !START_NAME))? {
            after_unit.push(Term::Seq(vec![
                lit_choice(&unit_ops),
                self.cps(&no_name, &k)?,
            ]));
        }
        let after_unit = match after_unit.len() {
            1 => after_unit.pop().unwrap_or_else(|| Term::Seq(Vec::new())),
            _ => Term::Alt(after_unit),
        };
        self.defs
            .insert(k.0.clone(), Def::Helper(Term::Opt(Box::new(any))));
        self.defs
            .insert(k.1.clone(), Def::Helper(Term::Opt(Box::new(after_unit))));
        self.cps(x, &k)
    }

    /// `t` followed by `k.0` where it does not end in a unit and by `k.1`
    /// where it does.
    fn cps(&mut self, t: &Term, k: &Cont) -> Result<Term, String> {
        let c = self.class_of(t);
        let then = |ends: u8| match ends {
            END_OTHER => Ok(Term::Ref(k.0.clone())),
            END_UNIT => Ok(Term::Ref(k.1.clone())),
            _ => Err(format!("cannot continue {t:?}")),
        };
        if c.nullable {
            return Err(format!("cannot continue {t:?}, which may be empty"));
        }
        if c.ends != END_ANY {
            return Ok(Term::Seq(vec![t.clone(), then(c.ends)?]));
        }
        match t {
            Term::Ref(n) if !self.is_token(n) => Ok(Term::Ref(self.continued(n, k))),
            Term::Alt(xs) => {
                let mut ys = Vec::new();
                for x in xs {
                    ys.push(self.cps(x, k)?);
                }
                Ok(Term::Alt(ys))
            }
            Term::Seq(xs) => {
                let mut xs = xs.clone();
                let Some(last) = xs.pop() else {
                    return Err("cannot continue nothing".to_string());
                };
                if !self.class_of(&last).nullable {
                    xs.push(self.cps(&last, k)?);
                    return Ok(Term::Seq(xs));
                }
                let Term::Opt(y) = &last else {
                    return Err(format!("cannot continue {last:?}"));
                };
                let without = then(self.class_of(&Term::Seq(xs.clone())).ends)?;
                xs.push(Term::Alt(vec![without, self.cps(y, k)?]));
                Ok(Term::Seq(xs))
            }
            _ => Err(format!("cannot continue {t:?}")),
        }
    }

    /// The name of rule `n` followed by the helpers `k`.
    fn continued(&mut self, n: &str, k: &Cont) -> String {
        let chain = k.0.strip_suffix("~to").unwrap_or(&k.0);
        let name = format!("{n}~k{chain}");
        if !self.defs.contains_key(&name) {
            let base = self.class.get(n).copied().unwrap_or_default();
            let after = |h: &String| self.class.get(h).copied().unwrap_or_default();
            let (o, u) = (after(&k.0), after(&k.1));
            self.class.insert(
                name.clone(),
                Class {
                    starts: base.starts,
                    ends: o.ends | u.ends,
                    last: o.last | u.last,
                    nullable: false,
                },
            );
            self.defs
                .insert(name.clone(), Def::Continued(n.to_string(), k.clone()));
        }
        name
    }
}

// -- Spacing ---------------------------------------------------------------------------

/// Where a literal stands.
#[derive(Clone, Copy)]
struct Ctx {
    /// Something of the same rule stands before it: a `-` is the binary minus.
    preceded: bool,
    /// Inside a unit expression.
    unit: bool,
}

/// The binary operators written without spaces.
const TIGHT: [&str; 3] = ["^", "..", "."];

fn is_word(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
}

/// A word operator that is only ever written before its operand: `not`.
fn prefix_word(s: &str) -> bool {
    let mut rows = OPERATORS.iter().filter(|o| o.spelling == s).peekable();
    rows.peek().is_some() && rows.all(|o| o.grouping == Grouping::Prefix)
}

/// The spaces canonical layout puts before and after a literal.
fn pad(s: &str, ctx: Ctx) -> (&'static str, &'static str) {
    if is_word(s) {
        if CLAUSE_WORDS.contains(&s) {
            return (CLAUSE_INDENT, " ");
        }
        return match KEYWORDS.iter().find(|k| k.word == s).map(|k| k.class) {
            Some(WordClass::Statement | WordClass::Expression) => ("", " "),
            Some(WordClass::Operator) if prefix_word(s) => ("", " "),
            Some(WordClass::Structure | WordClass::Operator) => (" ", " "),
            Some(WordClass::Value | WordClass::Algebra) => ("", ""),
            None if POSITION_WORDS.contains(&s) => (" ", ""),
            None => ("", ""),
        };
    }
    if ctx.unit || TIGHT.contains(&s) {
        return ("", "");
    }
    match s {
        "," | ":" => ("", " "),
        "-" if !ctx.preceded => ("", ""),
        _ if s == "=" || OPERATORS.iter().any(|o| o.spelling == s) => (" ", " "),
        _ => ("", ""),
    }
}

impl Model<'_> {
    /// The GBNF name of a rule of the profile.
    fn out_name(&self, n: &str) -> String {
        if n == names::PROGRAM {
            "root".to_string()
        } else if n == UNIT_WORD {
            "UNIT-WORD".to_string()
        } else if n == VALUE_NAME {
            gbnf_name(self.g, NAME)
        } else if self.is_token(n) {
            gbnf_name(self.g, n)
        } else {
            n.replace(['_', '~'], "-").to_ascii_lowercase()
        }
    }

    fn emit(&mut self, t: &Term, ctx: Ctx) -> Result<G, String> {
        Ok(match t {
            Term::Lit(s) => {
                let (before, after) = pad(s, ctx);
                G::Lit(format!("{before}{s}{after}"))
            }
            Term::Ref(n) => {
                if self.is_token(n) {
                    let spelled = if n == VALUE_NAME { NAME } else { n.as_str() };
                    if !self.tokens.iter().any(|t| t == spelled) {
                        self.tokens.push(spelled.to_string());
                    }
                } else if !self.defs.contains_key(n) {
                    return Err(format!("no rule {n}"));
                }
                G::Ref(self.out_name(n))
            }
            Term::Alt(xs) => {
                let mut ys = Vec::new();
                for x in xs {
                    ys.push(self.emit(x, ctx)?);
                }
                G::alt(ys)
            }
            Term::Opt(x) => G::Opt(Box::new(self.emit(x, ctx)?)),
            Term::Star(x) => G::Star(Box::new(self.emit(x, ctx)?)),
            Term::Plus(x) => G::Plus(Box::new(self.emit(x, ctx)?)),
            Term::Seq(xs) => self.emit_seq(xs, ctx)?,
            Term::Chars(_) | Term::Except(..) => {
                return Err("a character class in a syntax rule".to_string());
            }
        })
    }

    fn emit_seq(&mut self, xs: &[Term], ctx: Ctx) -> Result<G, String> {
        let mut out = Vec::new();
        let mut after_minus = false;
        for (i, x) in xs.iter().enumerate() {
            let cx = Ctx {
                preceded: ctx.preceded || i > 0,
                ..ctx
            };
            let c = self.class_of(x);
            let mut gx = if after_minus && c.starts & START_MINUS != 0 {
                // `- -x`: a minus after a minus is spaced, or it opens a comment.
                let mut alts = Vec::new();
                if let Some(y) = self.restrict(x, Var::starts(START_ANY & !START_MINUS))? {
                    alts.push(self.emit(&y, cx)?);
                }
                if let Some(y) = self.restrict(x, Var::starts(START_MINUS))? {
                    alts.push(G::seq(vec![G::Lit(" ".to_string()), self.emit(&y, cx)?]));
                }
                G::alt(alts)
            } else {
                self.emit(x, cx)?
            };
            if let Some(prev) = i.checked_sub(1).and_then(|p| xs.get(p))
                && self.class_of(prev).last & LAST_TOK != 0
                && c.starts & (START_NAME | START_TOK) != 0
            {
                // A token after a token: a number and its unit.
                let p = self.class_of(prev);
                if c.starts & (START_MINUS | START_LIT) != 0 || p.last != LAST_TOK || p.nullable {
                    return Err(format!("no fixed space between {prev:?} and {x:?}"));
                }
                gx = match gx {
                    G::Opt(inner) => {
                        G::Opt(Box::new(G::seq(vec![G::Lit(" ".to_string()), *inner])))
                    }
                    other => G::seq(vec![G::Lit(" ".to_string()), other]),
                };
            }
            after_minus = matches!(x, Term::Lit(s) if s == "-") && pad("-", cx).1.is_empty();
            out.push(gx);
        }
        Ok(G::seq(out))
    }

    /// The program rule: statements, each ending in a line break, with a
    /// blank line allowed before each but the first.
    fn emit_program(&mut self, t: &Term) -> Result<G, String> {
        let Term::Star(stmt) = t else {
            return Err(format!("{} is not a repetition", names::PROGRAM));
        };
        let ctx = Ctx {
            preceded: false,
            unit: false,
        };
        let s = self.emit(stmt, ctx)?;
        let nl = || G::Lit("\n".to_string());
        Ok(G::Opt(Box::new(G::seq(vec![
            s.clone(),
            nl(),
            G::Star(Box::new(G::seq(vec![G::Opt(Box::new(nl())), s, nl()]))),
        ]))))
    }
}

// -- The whole profile -------------------------------------------------------------------

/// The first item of an alternative, and what follows it.
fn split_first(g: &G) -> (G, G) {
    match g {
        G::Seq(xs) if !xs.is_empty() => (xs[0].clone(), G::seq(xs[1..].to_vec())),
        other => (other.clone(), G::empty()),
    }
}

/// Alternatives that start with the same item share it: `a | a b` is
/// `a b?`, so that a sampler holds one stack for `a`.
fn factor(g: G) -> G {
    let G::Alt(alts) = g else { return g };
    let mut groups: Vec<(G, Vec<G>)> = Vec::new();
    for a in alts {
        let (first, rest) = split_first(&a);
        match groups.iter_mut().find(|(f, _)| *f == first) {
            Some((_, rests)) => rests.push(rest),
            None => groups.push((first, vec![rest])),
        }
    }
    let mut out = Vec::new();
    for (first, rests) in groups {
        if rests.len() == 1 {
            let rest = rests.into_iter().next().unwrap_or_else(G::empty);
            out.push(G::seq(vec![first, rest]));
            continue;
        }
        let optional = rests.contains(&G::empty());
        let kept: Vec<G> = rests.into_iter().filter(|r| *r != G::empty()).collect();
        let rest = factor(G::alt(kept));
        let rest = if optional {
            G::Opt(Box::new(rest))
        } else {
            rest
        };
        out.push(G::seq(vec![first, rest]));
    }
    G::alt(out)
}

/// How many times the rules are merged and factored at most.
const SIMPLIFY_ROUNDS: u32 = 16;

/// How many times a choice is opened up for shared first items.
const EXPAND_ROUNDS: u32 = 6;

/// The ways an alternative may be opened up so that its first item shows:
/// a rule by its body, a leading optional part by both cases, a leading
/// choice by each of its alternatives.
fn opened(a: &G, bodies: &BTreeMap<String, G>) -> Option<Vec<G>> {
    let (first, rest) = split_first(a);
    let with_rest = |x: G| G::seq(vec![x, rest.clone()]);
    match first {
        G::Ref(n) => match bodies.get(&n) {
            Some(G::Alt(xs)) => Some(xs.iter().cloned().map(with_rest).collect()),
            Some(body) if n != "root" => Some(vec![with_rest(body.clone())]),
            _ => None,
        },
        G::Opt(inner) => Some(vec![rest.clone(), with_rest(*inner)]),
        G::Alt(xs) => Some(xs.into_iter().map(with_rest).collect()),
        _ => None,
    }
}

/// The first item of each alternative, looked into rules and optional
/// parts as `opened` does, `depth` levels deep.
fn firsts(a: &G, bodies: &BTreeMap<String, G>, depth: u32) -> Vec<G> {
    let mut out = vec![split_first(a).0];
    if depth > 0
        && let Some(ways) = opened(a, bodies)
    {
        for w in ways {
            out.extend(firsts(&w, bodies, depth - 1));
        }
    }
    out
}

/// Opens up the alternatives of every choice in `g` whose first items
/// another alternative shares, so that `factor` can share them.
fn expand_firsts(g: G, bodies: &BTreeMap<String, G>, round: u32) -> G {
    match g {
        G::Alt(alts) => {
            let alts: Vec<G> = alts
                .into_iter()
                .map(|a| expand_firsts(a, bodies, round))
                .collect();
            if round >= EXPAND_ROUNDS {
                return G::Alt(alts);
            }
            let mut out = Vec::new();
            let mut changed = false;
            for (i, a) in alts.iter().enumerate() {
                let others: Vec<G> = alts
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .flat_map(|(_, b)| firsts(b, bodies, 2))
                    .collect();
                let mine = firsts(a, bodies, 2);
                let shared = mine.iter().skip(1).any(|f| others.contains(f));
                match opened(a, bodies) {
                    Some(ways) if shared => {
                        out.extend(ways);
                        changed = true;
                    }
                    _ => out.push(a.clone()),
                }
            }
            if changed {
                expand_firsts(G::Alt(out), bodies, round + 1)
            } else {
                G::Alt(out)
            }
        }
        G::Seq(xs) => G::Seq(
            xs.into_iter()
                .map(|x| expand_firsts(x, bodies, round))
                .collect(),
        ),
        G::Opt(x) => G::Opt(Box::new(expand_firsts(*x, bodies, round))),
        G::Star(x) => G::Star(Box::new(expand_firsts(*x, bodies, round))),
        G::Plus(x) => G::Plus(Box::new(expand_firsts(*x, bodies, round))),
        other => other,
    }
}

fn printed(g: &G) -> String {
    let mut s = String::new();
    g.print(false, &mut s);
    s
}

impl Model<'_> {
    /// Every rule reached from the program, as GBNF expressions.
    fn build(&mut self) -> Result<Vec<(String, G)>, String> {
        let mut done: BTreeMap<String, G> = BTreeMap::new();
        let mut order: Vec<String> = Vec::new();
        let mut work = vec![names::PROGRAM.to_string()];
        let mut by_out: BTreeMap<String, String> = BTreeMap::new();
        while let Some(n) = work.pop() {
            let out = self.out_name(&n);
            if done.contains_key(&out) {
                continue;
            }
            if let Some(other) = by_out.insert(out.clone(), n.clone())
                && other != n
            {
                return Err(format!("{other} and {n} have one GBNF name"));
            }
            let body = self.body(&n)?;
            let base = n.split('~').next().unwrap_or(&n).to_string();
            let ctx = Ctx {
                preceded: matches!(self.defs.get(&n), Some(Def::Helper(_))),
                unit: UNIT_RULES.contains(&base.as_str()),
            };
            let g = if n == names::PROGRAM {
                self.emit_program(&body)?
            } else {
                self.emit(&body, ctx)?
            };
            let mut found = Vec::new();
            refs_in(&body, &mut found);
            let mut used = Vec::new();
            g.names(&mut used);
            // Rules the emitter made (the variants of `- -`) are found by name.
            let known: BTreeMap<String, String> = self
                .defs
                .keys()
                .map(|k| (self.out_name(k), k.clone()))
                .collect();
            for u in used {
                if let Some(k) = known.get(u)
                    && !done.contains_key(u)
                {
                    work.push(k.clone());
                }
            }
            order.push(out.clone());
            done.insert(out, g);
        }
        Ok(order
            .into_iter()
            .filter_map(|n| done.remove(&n).map(|g| (n, g)))
            .collect())
    }
}

/// The rules that derive the same as an earlier rule, by its name: the
/// rules are split into blocks by the shape of their bodies, and the blocks
/// split again by the blocks of the rules they refer to, until no block
/// splits. The open and closed copies of the operator levels end up equal.
fn same_rules(rules: &[(String, G)]) -> BTreeMap<String, String> {
    let index: BTreeMap<&str, usize> = rules
        .iter()
        .enumerate()
        .map(|(i, (n, _))| (n.as_str(), i))
        .collect();
    let shapes: Vec<(String, Vec<Option<usize>>)> = rules
        .iter()
        .map(|(_, g)| {
            let mut used = Vec::new();
            g.names(&mut used);
            let refs: Vec<Option<usize>> = used.iter().map(|u| index.get(u).copied()).collect();
            let mut blank = g.clone();
            let map: BTreeMap<String, String> = used
                .iter()
                .filter(|u| index.contains_key(*u))
                .map(|u| (u.to_string(), "#".to_string()))
                .collect();
            blank.rename(&map);
            (printed(&blank), refs)
        })
        .collect();
    let mut block: Vec<usize> = Vec::new();
    let mut ids: BTreeMap<String, usize> = BTreeMap::new();
    for (i, (shape, _)) in shapes.iter().enumerate() {
        // The root keeps its own block.
        let key = if i == 0 { String::new() } else { shape.clone() };
        let next = ids.len();
        block.push(*ids.entry(key).or_insert(next));
    }
    loop {
        let mut ids: BTreeMap<(usize, Vec<Option<usize>>), usize> = BTreeMap::new();
        let mut next_block = Vec::new();
        for (i, (_, refs)) in shapes.iter().enumerate() {
            let sig: Vec<Option<usize>> = refs
                .iter()
                .map(|r| r.and_then(|r| block.get(r).copied()))
                .collect();
            let next = ids.len();
            next_block.push(*ids.entry((block[i], sig)).or_insert(next));
        }
        let before: BTreeSet<usize> = block.iter().copied().collect();
        let after: BTreeSet<usize> = next_block.iter().copied().collect();
        block = next_block;
        if before.len() == after.len() {
            break;
        }
    }
    let mut first: BTreeMap<usize, &str> = BTreeMap::new();
    let mut map = BTreeMap::new();
    for (i, (n, _)) in rules.iter().enumerate() {
        match first.get(&block[i]) {
            Some(m) => {
                map.insert(n.clone(), m.to_string());
            }
            None => {
                first.insert(block[i], n);
            }
        }
    }
    map
}

/// Merges rules that derive the same and shares the first items of
/// alternatives, until nothing changes, then drops the rules the root no
/// longer reaches.
fn simplify(mut rules: Vec<(String, G)>) -> Vec<(String, G)> {
    for _ in 0..SIMPLIFY_ROUNDS {
        let bodies: BTreeMap<String, G> = rules.iter().cloned().collect();
        for (_, g) in &mut rules {
            *g = factor(expand_firsts(g.clone(), &bodies, 0));
        }
        let map = same_rules(&rules);
        if map.is_empty() {
            break;
        }
        rules.retain(|(n, _)| !map.contains_key(n));
        for (_, g) in &mut rules {
            g.rename(&map);
        }
    }
    let mut reached: BTreeSet<String> = BTreeSet::new();
    let mut work = vec!["root".to_string()];
    while let Some(n) = work.pop() {
        if !reached.insert(n.clone()) {
            continue;
        }
        if let Some((_, g)) = rules.iter().find(|(m, _)| *m == n) {
            let mut used = Vec::new();
            g.names(&mut used);
            work.extend(used.into_iter().map(str::to_string));
        }
    }
    rules.retain(|(n, _)| reached.contains(n));
    rules
}

/// A choice of this many literals or more is written as a trie.
const TRIE_FROM: usize = 8;

/// The literals of a choice made only of literals.
fn all_literals(t: &Term) -> Option<Vec<String>> {
    match t {
        Term::Alt(xs) if !xs.is_empty() => xs
            .iter()
            .map(|x| match x {
                Term::Lit(s) if !s.is_empty() => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// A trie of words, for the spellings of the units: one alternative per
/// first character, so that a sampler holds one stack per letter and not
/// one per spelling.
#[derive(Default)]
struct Trie {
    word: bool,
    next: BTreeMap<char, Trie>,
}

fn trie(words: &[String]) -> String {
    let mut root = Trie::default();
    for w in words {
        let mut node = &mut root;
        for c in w.chars() {
            node = node.next.entry(c).or_default();
        }
        node.word = true;
    }
    trie_alts(&root)
}

fn trie_alts(node: &Trie) -> String {
    let mut alts = Vec::new();
    for (c, child) in &node.next {
        // A run of letters with no choice is one literal.
        let mut lit = c.to_string();
        let mut at = child;
        while !at.word && at.next.len() == 1 {
            let Some((c, next)) = at.next.iter().next() else {
                break;
            };
            lit.push(*c);
            at = next;
        }
        if at.next.is_empty() {
            alts.push(quote(&lit));
        } else {
            let opt = if at.word { "?" } else { "" };
            alts.push(format!("{} ( {} ){opt}", quote(&lit), trie_alts(at)));
        }
    }
    alts.join(" | ")
}

/// The generation profile of `g` in GBNF.
pub(super) fn emit(g: &Grammar, wide_units: bool) -> Result<String, String> {
    let mut m = Model::new(g, wide_units)?;
    let rules = simplify(m.build()?);
    let mut out = String::from(HEADER);
    out.push('\n');
    for (n, body) in &rules {
        let _ = writeln!(out, "{n} ::= {}", printed(body));
    }
    out.push('\n');
    // The token rules, then what they use.
    let mut used: Vec<String> = Vec::new();
    let add = |name: &str, used: &mut Vec<String>| {
        if !used.iter().any(|u| u == name) {
            used.push(name.to_string());
            if let Some(rule) = g.rule(name) {
                refs(g, &rule.body, used, 0);
            }
        }
    };
    if m.tokens.iter().any(|t| t == UNIT_WORD) {
        // Spelled as a `unit` statement spells a unit.
        let spelling = m
            .rules
            .get(names::UNIT_SPELLING)
            .cloned()
            .ok_or_else(|| format!("no rule {}", names::UNIT_SPELLING))?;
        let ctx = Ctx {
            preceded: false,
            unit: true,
        };
        let body = m.emit(&spelling, ctx)?;
        let _ = writeln!(out, "{} ::= {}", m.out_name(UNIT_WORD), printed(&body));
    }
    for t in &m.tokens {
        add(t, &mut used);
    }
    for rule in &g.rules {
        if rule.level == Level::Syntax || !used.contains(&rule.name) {
            continue;
        }
        let mut body = match all_literals(&rule.body) {
            Some(words) if words.len() >= TRIE_FROM => trie(&words),
            _ => term(g, &rule.body, false),
        };
        if body.is_empty() {
            // No spelling at all (no units): a class that matches nothing.
            body = "[^\\x00-\\U0010FFFF]".to_string();
        }
        let _ = writeln!(out, "{} ::= {body}", gbnf_name(g, &rule.name));
    }
    Ok(out)
}

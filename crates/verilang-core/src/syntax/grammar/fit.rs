//! Makes the lexical rules between tokens explicit, for the GBNF.
//!
//! GBNF has no tokens: it matches characters. So the exported grammar must
//! say where spaces, line breaks and comments may stand, and where one must
//! stand. Two facts of the lexer (grammar.md section 2) depend on the tokens
//! on both sides of a gap, which no context-free rule over single tokens can
//! state:
//!
//! - **Separators.** A gap may be empty unless the two tokens would run
//!   together: a word (name, reserved word, unit) before a word or a number
//!   (`letx`); a number ending in `%` before a word or a number (the `%`
//!   becomes the slip; nothing puts `(` after a value, so `%` ends a token as
//!   a word does); `-` before `-` (a comment). After `-`, a gap may
//!   not start with a comment, which would swallow the minus. (A number
//!   before a field point, `1.x`, would be a bad number; the grammar gives
//!   no number a field, so that gap never arises.)
//! - **Unit continuation.** After a unit, `*` or `/` followed by a unit
//!   spelling that is not directly followed by `(` continues the unit
//!   (section 4.3), and a unit takes `^` only with a whole exponent. So
//!   `2 m * s ^ x` and `2 m ^ x` do not parse, though the productions derive
//!   them.
//!
//! Both are regular properties of the token sequence. A small automaton over
//! tokens tracks them, and the grammar is intersected with it (the
//! Bar-Hillel construction): each rule gets one version per pair of states
//! it is entered and left in, keeping only versions that derive something
//! and are reachable from `program`. Each token is then preceded by the gap
//! its state allows. The result, [`Fitted`], is what `gbnf.rs` prints and
//! what the sampling test draws from.

use std::collections::BTreeMap;

use super::rules::names;
use super::{CharSet, Grammar, Level, Term};

/// How a token begins, as far as gaps are concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Start {
    /// A letter.
    Word,
    /// A digit.
    Digit,
    /// The field point `.`.
    Dot,
    /// `(`.
    Paren,
    /// `-`.
    Minus,
    /// Anything else.
    Other,
}

/// How a token ends, as far as gaps are concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// Anything else; also the start of the program.
    Other = 0,
    /// A letter, digit or `_` of a word, or the `%` of a number.
    Word = 1,
    /// `-`.
    Minus = 2,
}

const ENDS: [End; 3] = [End::Other, End::Word, End::Minus];

/// What a token does to unit continuation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// `UNIT_NAME`: a unit in a unit position.
    UnitName,
    /// `UNIT_LIKE_NAME`: a value name spelled like a unit.
    UnitLikeName,
    /// `PLAIN_NUMBER`.
    PlainNumber,
    /// `*` or `/`.
    MulDiv,
    /// `^`.
    Caret,
    /// `-`.
    Minus,
    /// `(`.
    Paren,
    /// Any other token.
    Other,
}

/// The states of unit continuation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    /// Not after a unit.
    None = 0,
    /// Directly after a unit spelling.
    After = 1,
    /// After a unit's exponent.
    AfterExponent = 2,
    /// After a unit and `*` or `/`. A value name spelled like a unit that
    /// follows continues the unit, unless `(` follows it; but no `(` ever
    /// follows a bare name, so it is a unit spelling like any other.
    Operator = 3,
    /// After a unit and `^`: a whole exponent must follow.
    Caret = 4,
    /// After a unit, `^` and `-`.
    CaretMinus = 5,
}

const UNITS: [Unit; 6] = [
    Unit::None,
    Unit::After,
    Unit::AfterExponent,
    Unit::Operator,
    Unit::Caret,
    Unit::CaretMinus,
];

/// The number of unit states.
const UNIT_STATES: u8 = 6;

/// A state of the automaton: how the last token ended, and unit
/// continuation. Numbered `end * UNIT_STATES + unit`.
pub(super) type State = u8;

/// The number of states.
const STATES: u8 = 3 * UNIT_STATES;

/// The state at the start of the program.
pub(super) const INITIAL: State = 0;

fn state(end: End, unit: Unit) -> State {
    (end as u8) * UNIT_STATES + unit as u8
}

/// How the last token of state `s` ended.
pub(super) fn end_of(s: State) -> End {
    ENDS.get(usize::from(s / UNIT_STATES))
        .copied()
        .unwrap_or(End::Other)
}

fn unit_of(s: State) -> Unit {
    UNITS
        .get(usize::from(s % UNIT_STATES))
        .copied()
        .unwrap_or(Unit::None)
}

/// A short name for a state in rule names: the end and the unit state.
pub(super) fn code(s: State) -> String {
    let end = match end_of(s) {
        End::Other => 'o',
        End::Word => 'w',
        End::Minus => 'm',
    };
    format!("{end}{}", s % UNIT_STATES)
}

/// The unit state after a token with `role` in state `u`, or `None` when
/// the token cannot come here.
fn unit_step(u: Unit, role: Role) -> Option<Unit> {
    Some(match (u, role) {
        (Unit::None, Role::UnitName) => Unit::After,
        (Unit::None, _) => Unit::None,
        (Unit::After, Role::MulDiv) | (Unit::AfterExponent, Role::MulDiv) => Unit::Operator,
        (Unit::After, Role::Caret) => Unit::Caret,
        // A unit never stands directly after a unit; the productions derive
        // that only as a quantity in an exponent: `2 m ^ 2 km`.
        (Unit::After, Role::UnitName) | (Unit::AfterExponent, Role::UnitName) => return None,
        (Unit::After, _) | (Unit::AfterExponent, _) => Unit::None,
        (Unit::Operator, Role::UnitName) => Unit::After,
        (Unit::Operator, Role::UnitLikeName) => Unit::After,
        (Unit::Operator, _) => Unit::None,
        (Unit::Caret, Role::PlainNumber) | (Unit::CaretMinus, Role::PlainNumber) => {
            Unit::AfterExponent
        }
        (Unit::Caret, Role::Minus) => Unit::CaretMinus,
        (Unit::Caret, _) | (Unit::CaretMinus, _) => return None,
    })
}

/// True when a gap between a token ending `end` and one starting `start`
/// must hold at least one space, line break or comment.
pub(super) fn needs_gap(end: End, start: Start) -> bool {
    matches!(
        (end, start),
        (End::Word, Start::Word | Start::Digit) | (End::Minus, Start::Minus)
    )
}

/// What may stand in a gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Gap {
    /// Spaces, line breaks and comments, or nothing.
    Any,
    /// At least one space, line break or comment.
    Some,
    /// After `-`: nothing, or a space or line break first.
    AnyAfterMinus,
    /// After `-`: a space or line break first.
    SomeAfterMinus,
}

/// The gap before a token starting `start` in state `s`.
pub(super) fn gap(s: State, start: Start) -> Gap {
    let after_minus = end_of(s) == End::Minus;
    match (needs_gap(end_of(s), start), after_minus) {
        (false, false) => Gap::Any,
        (true, false) => Gap::Some,
        (false, true) => Gap::AnyAfterMinus,
        (true, true) => Gap::SomeAfterMinus,
    }
}

/// How a token is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    /// A literal: a reserved word, a symbol, `Map`, `digits`.
    Lit(String),
    /// A token rule: its index in the grammar.
    Rule(usize),
}

/// One token of the grammar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tok {
    pub(super) shape: Shape,
    pub(super) start: Start,
    pub(super) end: End,
    pub(super) role: Role,
    /// True when the token derives nothing (`UNIT_NAME` with no units).
    pub(super) dead: bool,
}

/// One symbol of a fitted rule.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum FSym {
    /// The gap before a token.
    Gap(Gap),
    /// A token: its index in [`Fitted::toks`].
    Tok(usize),
    /// A fitted rule: its index in [`Fitted::rules`].
    Rule(usize),
    /// An optional byte-order mark, at the very start.
    Bom,
    /// What may follow the last token: spaces, line breaks and comments,
    /// the last comment without a line break. `true` after `-`.
    Tail(bool),
}

/// One fitted rule: alternatives of sequences.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FRule {
    /// Its GBNF name.
    pub(super) name: String,
    /// The alternatives.
    pub(super) alts: Vec<Vec<FSym>>,
    /// The grammar rule it is a version or a piece of.
    pub(super) base: String,
}

/// The grammar with its gaps made explicit. `rules[0]` is `root`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Fitted {
    pub(super) toks: Vec<Tok>,
    pub(super) rules: Vec<FRule>,
}

// -- Tokens ----------------------------------------------------------------

const LETTER: u16 = 1;
const DIGIT: u16 = 2;
const UNDERSCORE: u16 = 4;
const DOT: u16 = 8;
const PAREN: u16 = 16;
const MINUS: u16 = 32;
const PERCENT: u16 = 64;
const OTHER: u16 = 128;
const ALL: u16 = 255;

fn kinds_of_char(c: char) -> u16 {
    match c {
        'a'..='z' | 'A'..='Z' => LETTER,
        '0'..='9' => DIGIT,
        '_' => UNDERSCORE,
        '.' => DOT,
        '(' => PAREN,
        '-' => MINUS,
        '%' => PERCENT,
        _ => OTHER,
    }
}

fn kinds_of_set(set: &CharSet) -> u16 {
    if set.negated {
        return ALL;
    }
    let mut k = 0;
    for &(lo, hi) in &set.ranges {
        let (lo, hi) = (u32::from(lo), u32::from(hi));
        // Beyond ASCII every character is `OTHER`; the ASCII part is looked at
        // one by one.
        if hi > 0x7F {
            k |= OTHER;
        }
        for c in lo..=hi.min(0x7F) {
            if let Some(c) = char::from_u32(c) {
                k |= kinds_of_char(c);
            }
        }
    }
    k
}

/// The kinds of the first (`last == false`) or last character a term can
/// derive, and whether it can derive the empty text.
fn edge(g: &Grammar, t: &Term, last: bool, depth: u32) -> (u16, bool) {
    if depth > 64 {
        return (ALL, true);
    }
    let d = depth + 1;
    match t {
        Term::Lit(s) => {
            let c = if last {
                s.chars().next_back()
            } else {
                s.chars().next()
            };
            match c {
                Some(c) => (kinds_of_char(c), false),
                None => (0, true),
            }
        }
        Term::Chars(set) => (kinds_of_set(set), false),
        Term::Ref(name) => match g.rule(name) {
            Some(rule) => edge(g, &rule.body, last, d),
            None => (ALL, true),
        },
        Term::Except(base, _) => edge(g, base, last, d),
        Term::Opt(x) | Term::Star(x) => (edge(g, x, last, d).0, true),
        Term::Plus(x) => edge(g, x, last, d),
        Term::Alt(xs) => xs.iter().fold((0, false), |(k, n), x| {
            let (k2, n2) = edge(g, x, last, d);
            (k | k2, n || n2)
        }),
        Term::Seq(xs) => {
            let mut k = 0;
            let ordered: Vec<&Term> = if last {
                xs.iter().rev().collect()
            } else {
                xs.iter().collect()
            };
            for x in ordered {
                let (k2, n2) = edge(g, x, last, d);
                k |= k2;
                if !n2 {
                    return (k, false);
                }
            }
            (k, true)
        }
    }
}

/// True when a term derives nothing at all.
fn derives_nothing(g: &Grammar, t: &Term, depth: u32) -> bool {
    if depth > 64 {
        return false;
    }
    let d = depth + 1;
    match t {
        Term::Lit(_) | Term::Opt(_) | Term::Star(_) => false,
        Term::Chars(set) => !set.negated && set.ranges.is_empty(),
        Term::Ref(name) => g
            .rule(name)
            .is_some_and(|rule| derives_nothing(g, &rule.body, d)),
        Term::Except(base, _) => derives_nothing(g, base, d),
        Term::Plus(x) => derives_nothing(g, x, d),
        Term::Alt(xs) => xs.iter().all(|x| derives_nothing(g, x, d)),
        Term::Seq(xs) => xs.iter().any(|x| derives_nothing(g, x, d)),
    }
}

/// The token a literal or token rule is, classified.
fn classify(g: &Grammar, shape: Shape, name: &str, body: &Term) -> Result<Tok, String> {
    let (first, _) = edge(g, body, false, 0);
    let (last, _) = edge(g, body, true, 0);
    let start = match (&shape, first) {
        (Shape::Lit(s), _) if s == "." => Start::Dot,
        (_, LETTER) => Start::Word,
        (_, DIGIT) => Start::Digit,
        (_, PAREN) => Start::Paren,
        (_, MINUS) => Start::Minus,
        (_, k) if k & (LETTER | DIGIT | UNDERSCORE | MINUS | PAREN) == 0 => Start::Other,
        _ => return Err(format!("{name} starts with characters of several kinds")),
    };
    let word = LETTER | DIGIT | UNDERSCORE;
    let end = match last {
        MINUS => End::Minus,
        // After `%` a word, a digit or `(` would make the `%` a slip. No
        // `(` follows a value, so `%` ends a token as a word does.
        PERCENT => End::Word,
        k if k != 0 && k & !word == 0 => {
            // A number never stands before a digit or a field point: no two
            // numbers are adjacent, and the grammar gives no number a field.
            // So after a number a gap may always be empty.
            if start == Start::Digit {
                End::Other
            } else {
                End::Word
            }
        }
        k if k & (word | MINUS | PERCENT) == 0 => End::Other,
        _ => return Err(format!("{name} ends with characters of several kinds")),
    };
    let role = match (&shape, name) {
        (Shape::Lit(s), _) => match s.as_str() {
            "*" | "/" => Role::MulDiv,
            "^" => Role::Caret,
            "-" => Role::Minus,
            "(" => Role::Paren,
            _ => Role::Other,
        },
        (Shape::Rule(_), names::UNIT_NAME) => Role::UnitName,
        (Shape::Rule(_), names::UNIT_LIKE_NAME) => Role::UnitLikeName,
        (Shape::Rule(_), names::PLAIN_NUMBER) => Role::PlainNumber,
        _ => Role::Other,
    };
    Ok(Tok {
        shape,
        start,
        end,
        role,
        dead: derives_nothing(g, body, 0),
    })
}

/// The state after token `t` in state `s`, if it may come there.
fn step(s: State, t: &Tok) -> Option<State> {
    if t.dead {
        return None;
    }
    let u = unit_step(unit_of(s), t.role)?;
    Some(state(t.end, u))
}

// -- The grammar as plain BNF -------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sym {
    T(usize),
    N(usize),
}

struct Nt {
    /// The name of the grammar rule it is, or a piece of.
    base: String,
    /// Its own name: the rule's, or the rule's with a number for a piece.
    name: String,
    prods: Vec<Vec<Sym>>,
}

struct Bnf<'g> {
    g: &'g Grammar,
    toks: Vec<Tok>,
    nts: Vec<Nt>,
    /// Pieces made so far, per grammar rule.
    pieces: BTreeMap<String, usize>,
}

/// The GBNF name of a grammar rule: lower case for syntax rules, upper case
/// for tokens and fragments, with `-` for `_`.
pub(super) fn gbnf_name(g: &Grammar, name: &str) -> String {
    let syntax = g.rule(name).is_none_or(|r| r.level == Level::Syntax);
    let n = name.replace('_', "-");
    if syntax {
        n.to_ascii_lowercase()
    } else {
        n.to_ascii_uppercase()
    }
}

impl<'g> Bnf<'g> {
    fn new(g: &'g Grammar) -> Result<Bnf<'g>, String> {
        let mut b = Bnf {
            g,
            toks: Vec::new(),
            nts: Vec::new(),
            pieces: BTreeMap::new(),
        };
        // One nonterminal per syntax rule, in order, so that `program` is 0.
        for rule in g.rules.iter().filter(|r| r.level == Level::Syntax) {
            b.nts.push(Nt {
                base: rule.name.clone(),
                name: gbnf_name(g, &rule.name),
                prods: Vec::new(),
            });
        }
        let syntax: Vec<(usize, &Term, String)> = g
            .rules
            .iter()
            .filter(|r| r.level == Level::Syntax)
            .enumerate()
            .map(|(i, r)| (i, &r.body, r.name.clone()))
            .collect();
        for (i, body, name) in syntax {
            let prods = b.alts(body, &name)?;
            if let Some(nt) = b.nts.get_mut(i) {
                nt.prods = prods;
            }
        }
        Ok(b)
    }

    fn nt_of(&self, name: &str) -> Option<usize> {
        self.g
            .rules
            .iter()
            .filter(|r| r.level == Level::Syntax)
            .position(|r| r.name == name)
    }

    fn piece(&mut self, base: &str, prods: Vec<Vec<Sym>>) -> usize {
        let n = self.pieces.entry(base.to_string()).or_insert(0);
        *n += 1;
        let name = format!("{}-{n}", gbnf_name(self.g, base));
        self.nts.push(Nt {
            base: base.to_string(),
            name,
            prods,
        });
        self.nts.len() - 1
    }

    fn tok(&mut self, shape: Shape, name: &str, body: &Term) -> Result<usize, String> {
        if let Some(i) = self.toks.iter().position(|t| t.shape == shape) {
            return Ok(i);
        }
        let t = classify(self.g, shape, name, body)?;
        self.toks.push(t);
        Ok(self.toks.len() - 1)
    }

    fn alts(&mut self, t: &Term, base: &str) -> Result<Vec<Vec<Sym>>, String> {
        match t {
            Term::Alt(xs) => {
                let mut out = Vec::new();
                for x in xs {
                    out.push(self.seq(x, base)?);
                }
                Ok(out)
            }
            _ => Ok(vec![self.seq(t, base)?]),
        }
    }

    fn seq(&mut self, t: &Term, base: &str) -> Result<Vec<Sym>, String> {
        match t {
            Term::Seq(xs) => {
                let mut out = Vec::new();
                for x in xs {
                    out.extend(self.item(x, base)?);
                }
                Ok(out)
            }
            _ => self.item(t, base),
        }
    }

    fn item(&mut self, t: &Term, base: &str) -> Result<Vec<Sym>, String> {
        Ok(match t {
            Term::Lit(s) => vec![Sym::T(self.tok(Shape::Lit(s.clone()), s, t)?)],
            Term::Ref(name) => {
                let g = self.g;
                let Some(index) = g.rules.iter().position(|r| &r.name == name) else {
                    return Err(format!("{base} refers to {name}, which is not defined"));
                };
                let rule = g.rules.get(index).ok_or("no rule")?;
                match rule.level {
                    Level::Syntax => vec![Sym::N(self.nt_of(name).ok_or("no rule")?)],
                    Level::Token => vec![Sym::T(self.tok(Shape::Rule(index), name, &rule.body)?)],
                    Level::Fragment => {
                        return Err(format!("{base} refers to the fragment {name}"));
                    }
                }
            }
            Term::Seq(_) => self.seq(t, base)?,
            Term::Alt(_) => {
                let prods = self.alts(t, base)?;
                vec![Sym::N(self.piece(base, prods))]
            }
            Term::Opt(x) => {
                let s = self.seq(x, base)?;
                vec![Sym::N(self.piece(base, vec![Vec::new(), s]))]
            }
            Term::Star(x) => {
                let s = self.seq(x, base)?;
                let h = self.piece(base, Vec::new());
                let mut again = s;
                again.push(Sym::N(h));
                if let Some(nt) = self.nts.get_mut(h) {
                    nt.prods = vec![Vec::new(), again];
                }
                vec![Sym::N(h)]
            }
            Term::Plus(x) => {
                let s = self.seq(x, base)?;
                let h = self.piece(base, Vec::new());
                let mut again = s.clone();
                again.push(Sym::N(h));
                if let Some(nt) = self.nts.get_mut(h) {
                    nt.prods = vec![s, again];
                }
                vec![Sym::N(h)]
            }
            Term::Chars(_) | Term::Except(..) => {
                return Err(format!("{base} is a syntax rule with characters in it"));
            }
        })
    }
}

// -- Intersection ----------------------------------------------------------------

type Bits = u64;

fn bit(s: State) -> Bits {
    1u64 << s
}

fn states(b: Bits) -> impl Iterator<Item = State> {
    (0..STATES).filter(move |s| b & bit(*s) != 0)
}

/// The exit states of every nonterminal entered in every state asked for.
struct Reach {
    /// `exits[nt][p]`: `None` when not asked for.
    exits: Vec<Vec<Option<Bits>>>,
}

impl Reach {
    fn get(&self, nt: usize, p: State) -> Bits {
        self.exits
            .get(nt)
            .and_then(|v| v.get(usize::from(p)))
            .copied()
            .flatten()
            .unwrap_or(0)
    }
}

fn reach(b: &Bnf) -> Reach {
    let mut exits: Vec<Vec<Option<Bits>>> = vec![vec![None; usize::from(STATES)]; b.nts.len()];
    let mut asked: Vec<(usize, State)> = vec![(0, INITIAL)];
    if let Some(slot) = exits
        .get_mut(0)
        .and_then(|v| v.get_mut(usize::from(INITIAL)))
    {
        *slot = Some(0);
    }
    loop {
        let mut changed = false;
        let mut i = 0;
        while let Some(&(nt, p)) = asked.get(i) {
            i += 1;
            let Some(n) = b.nts.get(nt) else { continue };
            let mut out: Bits = 0;
            for prod in &n.prods {
                let mut cur = bit(p);
                for sym in prod {
                    let mut next: Bits = 0;
                    for s in states(cur) {
                        match *sym {
                            Sym::T(t) => {
                                if let Some(s2) = b.toks.get(t).and_then(|t| step(s, t)) {
                                    next |= bit(s2);
                                }
                            }
                            Sym::N(m) => {
                                let slot = exits.get_mut(m).and_then(|v| v.get_mut(usize::from(s)));
                                match slot {
                                    Some(Some(e)) => next |= *e,
                                    Some(slot @ None) => {
                                        *slot = Some(0);
                                        asked.push((m, s));
                                        changed = true;
                                    }
                                    None => {}
                                }
                            }
                        }
                    }
                    cur = next;
                    if cur == 0 {
                        break;
                    }
                }
                out |= cur;
            }
            if let Some(slot) = exits.get_mut(nt).and_then(|v| v.get_mut(usize::from(p)))
                && *slot != Some(out)
            {
                *slot = Some(out);
                changed = true;
            }
        }
        if !changed {
            return Reach { exits };
        }
    }
}

/// Where a fitted rule comes from, for naming.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Origin {
    /// Nonterminal `nt` entered in `p` and left in `q`.
    Version { nt: usize, p: State, q: State },
    /// The rest of production `prod` of `nt` from symbol `i`, entered in
    /// `s` and left in `q`.
    Rest {
        nt: usize,
        prod: usize,
        i: usize,
        s: State,
        q: State,
    },
}

struct Builder<'a, 'g> {
    b: &'a Bnf<'g>,
    reach: Reach,
    rules: Vec<(Origin, Vec<Vec<FSym>>)>,
    index: BTreeMap<Origin, usize>,
    queue: Vec<Origin>,
}

impl Builder<'_, '_> {
    /// The fitted rule for `origin`, made if new; its body is filled in
    /// later from the queue.
    fn rule(&mut self, origin: Origin) -> usize {
        if let Some(&i) = self.index.get(&origin) {
            return i;
        }
        let i = self.rules.len();
        self.rules.push((origin, Vec::new()));
        self.index.insert(origin, i);
        self.queue.push(origin);
        i
    }

    fn prod(&self, nt: usize, k: usize) -> &[Sym] {
        self.b
            .nts
            .get(nt)
            .and_then(|n| n.prods.get(k))
            .map_or(&[], Vec::as_slice)
    }

    /// The exit states of `prod` run from symbol `i` in state `s`.
    fn run(&self, prod: &[Sym], i: usize, s: State) -> Bits {
        let mut cur = bit(s);
        for sym in prod.iter().skip(i) {
            let mut next = 0;
            for s in states(cur) {
                next |= self.next(*sym, s);
            }
            cur = next;
            if cur == 0 {
                break;
            }
        }
        cur
    }

    /// The states a symbol may leave in, entered in `s`.
    fn next(&self, sym: Sym, s: State) -> Bits {
        match sym {
            Sym::T(t) => self.b.toks.get(t).and_then(|t| step(s, t)).map_or(0, bit),
            Sym::N(m) => self.reach.get(m, s),
        }
    }

    /// The symbol `sym` entered in `s` and left in `s2`.
    fn item(&mut self, sym: Sym, s: State, s2: State) -> Vec<FSym> {
        match sym {
            Sym::T(t) => {
                let start = self.b.toks.get(t).map_or(Start::Other, |t| t.start);
                vec![FSym::Gap(gap(s, start)), FSym::Tok(t)]
            }
            Sym::N(m) => vec![FSym::Rule(self.rule(Origin::Version {
                nt: m,
                p: s,
                q: s2,
            }))],
        }
    }

    /// The alternatives for the rest of production `k` of `nt` from symbol
    /// `i`, entered in `s` and left in `q`.
    fn rest(&mut self, nt: usize, k: usize, i: usize, s: State, q: State) -> Vec<Vec<FSym>> {
        let prod = self.prod(nt, k).to_vec();
        let Some(&sym) = prod.get(i) else {
            return if s == q { vec![Vec::new()] } else { Vec::new() };
        };
        let mut alts = Vec::new();
        for s2 in states(self.next(sym, s)) {
            if self.run(&prod, i + 1, s2) & bit(q) == 0 {
                continue;
            }
            let mut alt = self.item(sym, s, s2);
            alt.extend(self.tail(nt, k, i + 1, s2, q));
            alts.push(alt);
        }
        alts
    }

    /// The rest of a production from symbol `i` as one sequence: inline when
    /// it has one alternative, a rule of its own otherwise.
    fn tail(&mut self, nt: usize, k: usize, i: usize, s: State, q: State) -> Vec<FSym> {
        if i >= self.prod(nt, k).len() {
            return Vec::new();
        }
        let mut alts = self.rest(nt, k, i, s, q);
        if alts.len() == 1 {
            return alts.pop().unwrap_or_default();
        }
        vec![FSym::Rule(self.rule(Origin::Rest {
            nt,
            prod: k,
            i,
            s,
            q,
        }))]
    }

    fn body(&mut self, origin: Origin) -> Vec<Vec<FSym>> {
        match origin {
            Origin::Version { nt, p, q } => {
                let count = self.b.nts.get(nt).map_or(0, |n| n.prods.len());
                let mut alts = Vec::new();
                for k in 0..count {
                    alts.extend(self.rest(nt, k, 0, p, q));
                }
                alts
            }
            Origin::Rest { nt, prod, i, s, q } => self.rest(nt, prod, i, s, q),
        }
    }
}

/// The grammar with its gaps made explicit.
pub(super) fn fit(g: &Grammar) -> Result<Fitted, String> {
    let bnf = Bnf::new(g)?;
    if bnf.nts.first().map(|n| n.base.as_str()) != Some(names::PROGRAM) {
        return Err(format!("the first rule is not {}", names::PROGRAM));
    }
    let reach = reach(&bnf);
    let mut builder = Builder {
        b: &bnf,
        reach,
        rules: Vec::new(),
        index: BTreeMap::new(),
        queue: Vec::new(),
    };
    let mut root = Vec::new();
    for q in states(builder.reach.get(0, INITIAL)) {
        let program = builder.rule(Origin::Version {
            nt: 0,
            p: INITIAL,
            q,
        });
        root.push(vec![
            FSym::Bom,
            FSym::Rule(program),
            FSym::Tail(end_of(q) == End::Minus),
        ]);
    }
    while let Some(origin) = builder.queue.pop() {
        let body = builder.body(origin);
        if let Some(&i) = builder.index.get(&origin)
            && let Some(slot) = builder.rules.get_mut(i)
        {
            slot.1 = body;
        }
    }
    let (origins, bodies) = merge(&builder.rules, root);
    let (origins, bodies) = inline_aliases(origins, bodies);
    // Names: a nonterminal with one version keeps its own name.
    let mut versions: BTreeMap<usize, usize> = BTreeMap::new();
    for origin in &origins {
        if let Origin::Version { nt, .. } = origin {
            *versions.entry(*nt).or_insert(0) += 1;
        }
    }
    let nt_name = |nt: usize| bnf.nts.get(nt).map_or("?", |n| n.name.as_str());
    let nt_base = |nt: usize| bnf.nts.get(nt).map_or("?", |n| n.base.as_str());
    let mut rules = Vec::with_capacity(bodies.len());
    for (k, alts) in bodies.into_iter().enumerate() {
        let (name, base) = match k.checked_sub(1).and_then(|i| origins.get(i)) {
            None => ("root".to_string(), names::PROGRAM),
            Some(&Origin::Version { nt, p, q }) => {
                let name = if versions.get(&nt).copied().unwrap_or(0) > 1 {
                    format!("{}-{}{}", nt_name(nt), code(p), code(q))
                } else {
                    nt_name(nt).to_string()
                };
                (name, nt_base(nt))
            }
            Some(&Origin::Rest { nt, prod, i, s, q }) => (
                format!("{}-r{prod}-{i}-{}{}", nt_name(nt), code(s), code(q)),
                nt_base(nt),
            ),
        };
        rules.push(FRule {
            name,
            alts,
            base: base.to_string(),
        });
    }
    Ok(Fitted {
        toks: bnf.toks,
        rules,
    })
}

/// A rule body with each reference replaced by the class of its target.
type Signature = Vec<Vec<FSym>>;

/// Merges rules that derive the same: the coarsest partition in which two
/// rules of a class have the same alternatives, symbol by symbol, with each
/// rule they refer to replaced by its class. Versions of a rule entered in
/// different states often differ in no gap and no state after their first
/// token, and so collapse into one.
///
/// `rules` refer to each other by index; `root` refers to them too. The
/// result: the origin of each class but the first, and the bodies, `root`
/// first, referring to classes.
fn merge(
    rules: &[(Origin, Vec<Vec<FSym>>)],
    root: Vec<Vec<FSym>>,
) -> (Vec<Origin>, Vec<Vec<Vec<FSym>>>) {
    // Global index: 0 is `root`, k is `rules[k - 1]`; references inside the
    // bodies are to `rules`, so to global index `j + 1`.
    let n = rules.len() + 1;
    let body = |k: usize| -> &[Vec<FSym>] {
        match k.checked_sub(1) {
            None => &root,
            Some(i) => rules.get(i).map_or(&[], |r| r.1.as_slice()),
        }
    };
    let relabel = |alts: &[Vec<FSym>], class: &[usize]| -> Signature {
        alts.iter()
            .map(|alt| {
                alt.iter()
                    .map(|sym| match sym {
                        FSym::Rule(j) => FSym::Rule(class.get(j + 1).copied().unwrap_or(0)),
                        other => other.clone(),
                    })
                    .collect()
            })
            .collect()
    };
    // `root` is a class of its own from the start.
    let mut class: Vec<usize> = (0..n).map(|k| usize::from(k != 0)).collect();
    let mut count = 2;
    loop {
        let mut ids: BTreeMap<(usize, Signature), usize> = BTreeMap::new();
        let mut next = Vec::with_capacity(n);
        for k in 0..n {
            let key = (class.get(k).copied().unwrap_or(0), relabel(body(k), &class));
            let fresh = ids.len();
            next.push(*ids.entry(key).or_insert(fresh));
        }
        let new_count = ids.len();
        class = next;
        if new_count == count {
            break;
        }
        count = new_count;
    }
    // Number the classes in order of first member; `root` is first.
    let mut order: BTreeMap<usize, usize> = BTreeMap::new();
    let mut members: Vec<usize> = Vec::new();
    for k in 0..n {
        let c = class.get(k).copied().unwrap_or(0);
        if let std::collections::btree_map::Entry::Vacant(slot) = order.entry(c) {
            slot.insert(members.len());
            members.push(k);
        }
    }
    let renumbered: Vec<usize> = class
        .iter()
        .map(|c| order.get(c).copied().unwrap_or(0))
        .collect();
    let mut origins = Vec::new();
    let mut bodies = Vec::new();
    for &k in &members {
        if let Some(i) = k.checked_sub(1)
            && let Some((origin, _)) = rules.get(i)
        {
            origins.push(*origin);
        }
        bodies.push(relabel(body(k), &renumbered));
    }
    (origins, bodies)
}

/// Removes the rules whose body is one reference to another rule, and
/// refers to that rule instead. Indices as [`merge`] gives them: body 0 is
/// `root`, body `k` has origin `k - 1`.
fn inline_aliases(
    origins: Vec<Origin>,
    bodies: Vec<Vec<Vec<FSym>>>,
) -> (Vec<Origin>, Vec<Vec<Vec<FSym>>>) {
    let n = bodies.len();
    let alias_of = |k: usize| -> Option<usize> {
        match bodies.get(k).map(Vec::as_slice) {
            Some([alt]) if k != 0 => match alt.as_slice() {
                [FSym::Rule(j)] if *j != k => Some(*j),
                _ => None,
            },
            _ => None,
        }
    };
    // Where each rule leads, following aliases; a cycle of aliases derives
    // nothing and cannot arise, but is cut after `n` steps.
    let target: Vec<usize> = (0..n)
        .map(|k| {
            let mut at = k;
            for _ in 0..n {
                match alias_of(at) {
                    Some(j) => at = j,
                    None => break,
                }
            }
            at
        })
        .collect();
    let kept: Vec<usize> = (0..n).filter(|&k| target.get(k) == Some(&k)).collect();
    let mut index = vec![0usize; n];
    for (new, &k) in kept.iter().enumerate() {
        if let Some(slot) = index.get_mut(k) {
            *slot = new;
        }
    }
    let renumber = |j: usize| -> usize {
        let t = target.get(j).copied().unwrap_or(0);
        index.get(t).copied().unwrap_or(0)
    };
    let mut new_origins = Vec::new();
    let mut new_bodies = Vec::new();
    for &k in &kept {
        if let Some(i) = k.checked_sub(1)
            && let Some(origin) = origins.get(i)
        {
            new_origins.push(*origin);
        }
        let body = bodies.get(k).cloned().unwrap_or_default();
        new_bodies.push(
            body.into_iter()
                .map(|alt| {
                    alt.into_iter()
                        .map(|sym| match sym {
                            FSym::Rule(j) => FSym::Rule(renumber(j)),
                            other => other,
                        })
                        .collect()
                })
                .collect(),
        );
    }
    (new_origins, new_bodies)
}

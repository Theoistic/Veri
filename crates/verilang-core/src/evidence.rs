//! The evidence line: what a result rests on.
//!
//! Trusted for: naming the weakest kind of evidence among everything
//! evaluated to produce an answer, with its case counts and the tools the
//! program called, the host's clock among them. Each kind rests on what the
//! design document's evidence table says: `computed` and `exhaustive` on the
//! interpreter, `observed` on the tool or the clock, and so on.
//!
//! Evidence is tracked beside values by the evaluator, not inside
//! `Value`. Every value-producing step returns its
//! evidence and [`Evidence::combine`] merges two (implementation guide,
//! section 6.6). [`Evidence::line`] writes the text after `evidence: `
//! exactly as output.md section 4 gives it.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::rc::Rc;

use crate::num::Nat;
use crate::syntax::ast::Ident;

/// The kind of evidence. The derived order is strongest first, as the design
/// document lists them, with [`EvidenceKind::Refuted`] last: it is a verdict
/// on a claim, not a strength, and never combines (see
/// [`Evidence::combine`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EvidenceKind {
    /// A named method of `prove` established the claim.
    Proved,
    /// Calculated exactly. `count`, list building and `repeat` report it.
    Computed,
    /// Every case of a finite range was covered: `find`, `all`, `some`,
    /// `search`.
    Exhaustive,
    /// Exact solutions, each checked by substitution, and no others.
    SolvedComplete,
    /// Exact solutions, each checked by substitution; others may exist.
    SolvedPartial,
    /// The result depends on what a tool returned.
    Observed,
    /// Numerical, with truncated digits.
    Estimated,
    /// Nothing could be established.
    Unknown,
    /// A counterexample was found.
    Refuted,
}

impl EvidenceKind {
    /// The `kind` of the JSON evidence record: `computed`, `exhaustive`,
    /// `solved`, `estimated`, `observed`, `proved`, `refuted` or `unknown`.
    pub const fn json_name(self) -> &'static str {
        match self {
            EvidenceKind::Proved => "proved",
            EvidenceKind::Computed => "computed",
            EvidenceKind::Exhaustive => "exhaustive",
            EvidenceKind::SolvedComplete | EvidenceKind::SolvedPartial => "solved",
            EvidenceKind::Observed => "observed",
            EvidenceKind::Estimated => "estimated",
            EvidenceKind::Unknown => "unknown",
            EvidenceKind::Refuted => "refuted",
        }
    }

    /// The weaker of two kinds, by the order strongest first. `Refuted`
    /// gives way to any other kind, so it is the result only when both are
    /// `Refuted`.
    pub fn weaker(self, other: EvidenceKind) -> EvidenceKind {
        match (self, other) {
            (EvidenceKind::Refuted, k) | (k, EvidenceKind::Refuted) => k,
            (a, b) => a.max(b),
        }
    }
}

/// The identity of one evaluation of an enumeration or a search, assigned by
/// the evaluator in evaluation order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormId(pub u32);

/// What one evaluation of a `search` established.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SearchOutcome {
    /// A plain `search` found a path: no shorter sequence exists.
    Shortest,
    /// `search … lowest` found a path: no sequence with a lower value exists.
    Lowest,
    /// No sequence exists; the search saw this many states.
    NoSequence(Nat),
}

/// Where an `observed` value came from: a tool, or the host's clock, which
/// `today()` and `now()` read (implementation guide section 6.6).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// A tool the host declared, by name.
    Tool(Ident),
    /// The host's clock.
    Clock,
}

impl Source {
    /// How the evidence line names it: the tool's name, or `the clock`.
    pub fn as_str(&self) -> &str {
        match self {
            Source::Tool(name) => name.as_str(),
            Source::Clock => "the clock",
        }
    }
}

/// What a value rests on (implementation guide, section 6.6).
///
/// The guide's sketch keeps `states` and `cheapest` as two fields beside a
/// set of searches; here each search keeps its own [`SearchOutcome`], so that
/// combining by identity also keeps each search's state count once. The
/// case counts and searches are shared, so that copying evidence copies
/// neither, and combining evidence with what it already holds costs little.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    /// The kind.
    pub kind: EvidenceKind,
    /// Exhaustive: each evaluation of a `find`, `all` or `some` the value
    /// rests on, with its case count. `N cases` is the sum of the counts.
    pub cases: Rc<BTreeMap<FormId, Nat>>,
    /// Exhaustive: each evaluation of a `search` the value rests on.
    pub searches: Rc<BTreeMap<FormId, SearchOutcome>>,
    /// Estimated: the digits asked for.
    pub digits: Option<u32>,
    /// Estimated, on a polynomial equation: `K` in "exactly K real
    /// roots exist".
    pub roots: Option<Nat>,
    /// Estimated, on an equation: `None` for an estimate of a value;
    /// `Some(true)` when every root in the range was found (with
    /// [`Evidence::roots`] known); `Some(false)` when other roots in the
    /// range are not excluded.
    pub all_roots_found: Option<bool>,
    /// Unknown: a `solve` with no exact method, which adds `; no exact method
    /// applies, try estimate`.
    pub no_exact_method: bool,
    /// Solved: candidates core rejected by the substitution check, as the
    /// evidence line writes each (`x = 1`), in the order they were rejected.
    /// The guide's sketch has `Vec<Value>`; a candidate of a system binds
    /// several unknowns, so its printed form is kept instead.
    pub rejected: Vec<String>,
    /// Calls per tool, in order of first use; the clock, when it was read,
    /// is among them, in the place of its first read.
    pub tools: Vec<(Source, u32)>,
}

impl Evidence {
    /// Evidence of the given kind with no details.
    pub fn of_kind(kind: EvidenceKind) -> Evidence {
        Evidence {
            kind,
            cases: Rc::new(BTreeMap::new()),
            searches: Rc::new(BTreeMap::new()),
            digits: None,
            roots: None,
            all_roots_found: None,
            no_exact_method: false,
            rejected: Vec::new(),
            tools: Vec::new(),
        }
    }

    /// `computed`: what a literal and every exact calculation rest on.
    pub fn computed() -> Evidence {
        Evidence::of_kind(EvidenceKind::Computed)
    }

    /// `proved`, the strongest kind. Combining it with any evidence gives
    /// that evidence's kind, so it is where a combination over many results
    /// starts.
    pub fn proved() -> Evidence {
        Evidence::of_kind(EvidenceKind::Proved)
    }

    /// `exhaustive` from one evaluation of a `find`, `all` or `some` with
    /// its case count.
    pub fn exhaustive_cases(form: FormId, cases: Nat) -> Evidence {
        let mut e = Evidence::of_kind(EvidenceKind::Exhaustive);
        Rc::make_mut(&mut e.cases).insert(form, cases);
        e
    }

    /// `exhaustive` from one evaluation of a `search`.
    pub fn exhaustive_search(form: FormId, outcome: SearchOutcome) -> Evidence {
        let mut e = Evidence::of_kind(EvidenceKind::Exhaustive);
        Rc::make_mut(&mut e.searches).insert(form, outcome);
        e
    }

    /// `observed`: the result of one call of `tool`.
    pub fn observed(tool: Ident) -> Evidence {
        let mut e = Evidence::of_kind(EvidenceKind::Observed);
        e.tools.push((Source::Tool(tool), 1));
        e
    }

    /// `observed`: the result of a call of `today()` or `now()`, which
    /// read the host's clock.
    pub fn observed_clock() -> Evidence {
        let mut e = Evidence::of_kind(EvidenceKind::Observed);
        e.tools.push((Source::Clock, 1));
        e
    }

    /// Merges the evidence of two results that one value rests on: the
    /// weaker kind ([`EvidenceKind::weaker`]); the union of case counts and
    /// searches by identity, so each evaluation counts once however often its
    /// value is used; the tools in order of first use, `self`'s first.
    ///
    /// Two results can rest on the same tool call, so a tool in both keeps
    /// the larger count rather than the sum; the evidence line of a program
    /// lists every call it made, which the evaluator takes from the call log
    /// with [`Evidence::set_tools`].
    pub fn combine(&mut self, other: &Evidence) {
        self.kind = self.kind.weaker(other.kind);
        combine_cases(&mut self.cases, &other.cases);
        combine_searches(&mut self.searches, &other.searches);
        self.digits = match (self.digits, other.digits) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if self.roots.is_none() {
            self.roots.clone_from(&other.roots);
        }
        if self.all_roots_found.is_none() {
            self.all_roots_found = other.all_roots_found;
        }
        self.no_exact_method |= other.no_exact_method;
        for value in &other.rejected {
            if !self.rejected.contains(value) {
                self.rejected.push(value.clone());
            }
        }
        for (tool, calls) in &other.tools {
            match self.tools.iter_mut().find(|(t, _)| t == tool) {
                Some((_, mine)) => *mine = (*mine).max(*calls),
                None => self.tools.push((tool.clone(), *calls)),
            }
        }
    }

    /// What this evidence holds besides its kind, in bytes by the table of
    /// [`crate::budget::memory`]: a map entry and a number per evaluation and
    /// per tool it names, and a text per rejected candidate. A looping form keeps what
    /// its evidence gains in a round (`eval/rounds.rs`), since the evidence
    /// outlives the round.
    pub fn weight(&self) -> u64 {
        use crate::budget::memory;
        let len = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
        let entries = len(self.cases.len())
            .saturating_add(len(self.searches.len()))
            .saturating_add(len(self.tools.len()));
        let rejected = self.rejected.iter().fold(0u64, |sum, r| {
            sum.saturating_add(memory::VALUE)
                .saturating_add(len(r.len()).saturating_mul(memory::TEXT_CHARACTER))
        });
        let entry = memory::MAP_ENTRY
            .saturating_add(memory::VALUE)
            .saturating_add(2 * memory::NUMBER_LIMB);
        entries.saturating_mul(entry).saturating_add(rejected)
    }

    /// [`Evidence::combine`], by value.
    #[must_use]
    pub fn combined(mut self, other: &Evidence) -> Evidence {
        self.combine(other);
        self
    }

    /// Replaces the tools with `tools`, calls per tool in order of first use,
    /// such as the program's whole call log.
    pub fn set_tools(&mut self, tools: Vec<(Source, u32)>) {
        self.tools = tools;
    }

    /// `N` of `N cases`: the sum of the case counts.
    pub fn case_count(&self) -> Nat {
        self.cases
            .values()
            .fold(Nat::zero(), |sum, count| &sum + count)
    }

    /// The evidence line after `evidence: `, as output.md section 4 writes
    /// it: the kind with its details, then `, from ` and the tools, the
    /// clock written `the clock` with no count.
    pub fn line(&self) -> String {
        let mut out = String::new();
        match self.kind {
            EvidenceKind::Proved => out.push_str("proved"),
            EvidenceKind::Computed => out.push_str("computed"),
            EvidenceKind::Exhaustive => self.write_exhaustive(&mut out),
            EvidenceKind::SolvedComplete => {
                out.push_str("solved, complete, checked by substitution");
                self.write_rejected(&mut out);
            }
            EvidenceKind::SolvedPartial => {
                out.push_str("solved, partial, checked by substitution");
                self.write_rejected(&mut out);
            }
            EvidenceKind::Observed => out.push_str("observed"),
            EvidenceKind::Estimated => self.write_estimated(&mut out),
            EvidenceKind::Unknown => {
                out.push_str("unknown");
                if self.no_exact_method {
                    out.push_str("; no exact method applies, try estimate");
                }
            }
            EvidenceKind::Refuted => out.push_str("refuted"),
        }
        if !self.tools.is_empty() {
            out.push_str(", from ");
            let parts: Vec<String> = self
                .tools
                .iter()
                .map(|(source, calls)| match source {
                    Source::Clock => source.as_str().to_string(),
                    Source::Tool(tool) => {
                        let word = if *calls == 1 { "call" } else { "calls" };
                        format!("{} ({calls} {word})", tool.as_str())
                    }
                })
                .collect();
            out.push_str(&join_and(&parts));
        }
        out
    }

    /// `exhaustive, N cases`, the search wordings, and the two together.
    ///
    /// The documents give the wording for enumerations, for one search, and
    /// for enumerations with a search that found a path. For combinations
    /// they leave open, this chooses: a search with `lowest` that found a
    /// path takes the `lowest` wording; otherwise a search that found a path
    /// takes `no shorter sequence exists`; otherwise the states of every
    /// search that found no sequence are summed into `N states`, after the
    /// cases and a `; ` when there are cases.
    fn write_exhaustive(&self, out: &mut String) {
        out.push_str("exhaustive");
        let search_part = self.search_wording();
        if !self.cases.is_empty() {
            let n = self.case_count();
            let word = if n.is_one() { "case" } else { "cases" };
            let _ = write!(out, ", {n} {word}");
            if let Some(part) = search_part {
                out.push_str("; ");
                out.push_str(&part);
            }
        } else if let Some(part) = search_part {
            out.push_str(", ");
            out.push_str(&part);
        } else {
            // Exhaustive with nothing recorded: no enumeration had a case.
            out.push_str(", 0 cases");
        }
    }

    fn search_wording(&self) -> Option<String> {
        if self.searches.is_empty() {
            return None;
        }
        let outcomes = || self.searches.values();
        if outcomes().any(|o| *o == SearchOutcome::Lowest) {
            return Some("no sequence with a lower value exists".to_string());
        }
        if outcomes().any(|o| *o == SearchOutcome::Shortest) {
            return Some("no shorter sequence exists".to_string());
        }
        let states = outcomes().fold(Nat::zero(), |sum, o| match o {
            SearchOutcome::NoSequence(n) => &sum + n,
            SearchOutcome::Shortest | SearchOutcome::Lowest => sum,
        });
        let word = if states.is_one() { "state" } else { "states" };
        Some(format!("{states} {word}"))
    }

    /// ` (x = 1 rejected)`, or ` (x = 1 and x = 4 rejected)`, the values
    /// joined as tools are (output.md section 4); nothing when none was.
    fn write_rejected(&self, out: &mut String) {
        if !self.rejected.is_empty() {
            let _ = write!(out, " ({} rejected)", join_and(&self.rejected));
        }
    }

    fn write_estimated(&self, out: &mut String) {
        out.push_str("estimated");
        if let Some(digits) = self.digits {
            let word = if digits == 1 { "digit" } else { "digits" };
            let _ = write!(out, ", {digits} {word}");
        }
        match (self.all_roots_found, &self.roots) {
            (None, _) => {}
            (Some(true), Some(k)) if k.is_zero() => out.push_str("; no real root exists in range"),
            (Some(true), Some(k)) if k.is_one() => {
                out.push_str("; exactly 1 real root exists, found");
            }
            (Some(true), Some(k)) => {
                let _ = write!(out, "; exactly {k} real roots exist, found");
            }
            (Some(false), Some(k)) if k.is_one() => {
                out.push_str("; exactly 1 real root exists, not located")
            }
            (Some(false), Some(k)) => {
                let _ = write!(out, "; exactly {k} real roots exist, some not located");
            }
            (Some(_), _) => out.push_str("; other roots in range not excluded"),
        }
    }
}

/// The case counts of [`Evidence::combine`]: the larger count of each form.
/// Shared counts, or counts already held, are left as they are.
fn combine_cases(mine: &mut Rc<BTreeMap<FormId, Nat>>, theirs: &Rc<BTreeMap<FormId, Nat>>) {
    if Rc::ptr_eq(mine, theirs) || theirs.is_empty() {
        return;
    }
    if mine.is_empty() {
        *mine = theirs.clone();
        return;
    }
    let held = theirs
        .iter()
        .all(|(form, count)| mine.get(form).is_some_and(|m| m >= count));
    if held {
        return;
    }
    let mine = Rc::make_mut(mine);
    for (form, count) in theirs.iter() {
        match mine.get_mut(form) {
            Some(m) => {
                if *count > *m {
                    *m = count.clone();
                }
            }
            None => {
                mine.insert(*form, count.clone());
            }
        }
    }
}

/// The searches of [`Evidence::combine`]: each form's first outcome.
fn combine_searches(
    mine: &mut Rc<BTreeMap<FormId, SearchOutcome>>,
    theirs: &Rc<BTreeMap<FormId, SearchOutcome>>,
) {
    if Rc::ptr_eq(mine, theirs) || theirs.is_empty() {
        return;
    }
    if mine.is_empty() {
        *mine = theirs.clone();
        return;
    }
    if theirs.keys().all(|form| mine.contains_key(form)) {
        return;
    }
    let mine = Rc::make_mut(mine);
    for (form, outcome) in theirs.iter() {
        mine.entry(*form).or_insert_with(|| outcome.clone());
    }
}

/// Joins parts as the evidence line joins tool names: two with ` and `,
/// three or more with `, ` and a final ` and `.
pub fn join_and(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

#[cfg(test)]
mod tests;

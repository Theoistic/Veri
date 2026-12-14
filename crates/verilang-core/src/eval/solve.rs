//! `solve`: the way into the math engine, and core's verification of what it
//! finds (implementation guide sections 6.7 and 6.9).
//!
//! Trusted for: every solution reported holds in the equation as the program
//! wrote it. The relations are evaluated to formulas without reducing them;
//! the engine returns candidates; core substitutes each candidate into every
//! relation as written (`formula::check_candidate`), and only a candidate for
//! which each holds is reported. A zero denominator or a relation that is
//! false rejects the candidate, and the rejected values are listed in the
//! evidence. An answer in intervals is checked as a whole
//! (`formula::verify_intervals`): every endpoint in the matching equation,
//! and one point inside every interval and every gap. Only the completeness
//! of the answer, and for intervals that no endpoint is missing, rest on the
//! engine.
//!
//! **Outcomes.** `solved, complete` only when the engine says
//! [`Completeness::Complete`]; `solved, partial` when it says
//! [`Completeness::Partial`] or a candidate could not be decided either way
//! (it is then left out, not listed as rejected, since it was not shown to
//! fail). `unknown; no exact method applies, try estimate` when no method
//! applies, when a partial answer has no solution left, and when an answer
//! in intervals fails its check or the engine's answer does not fit the
//! question (an interval for an equation, values for an inequality, a
//! candidate that does not name every unknown once): the documents give no
//! other wording for a `solve` that ends without an answer, and theirs names
//! `estimate` as the next step.
//!
//! **Order.** Solutions of one unknown in rising order of value, a value
//! with symbols after those without, in the order of their printed form; a
//! system's in rising order of the first unknown, then of the next; intervals
//! by their lower end. Two candidates that print the same are one.

use std::cmp::Ordering;
use std::rc::Rc;

use crate::check::{CheckedExpr, CheckedKind};
use crate::engine::{
    Assignment, Candidate, Completeness, Condition, Cx, Relation, SolveOutcome, Unknown,
};
use crate::evidence::{Evidence, EvidenceKind};
use crate::formula::{
    self, Bound, CandidateCheck, ExactValue, Formula, FormulaError, Interval, Rel, Symbol,
};
use crate::syntax::ast::CompareOp;
use crate::syntax::{Diagnostic, ErrorKind, Span};
use crate::value::{SolutionItem, Solutions, Value, as_formula, exact_text, exact_to_value};

use super::estimate::Callback;
use super::{Ev, Interp, Out, Stop, internal};

/// The fill-in of `math_not_installed`.
const SOLVE_WORD: &str = "solve";

/// One part of the key a solution is sorted by.
#[derive(Clone, Debug)]
enum Key {
    /// A value with no symbols.
    Exact(ExactValue),
    /// A value with symbols, by its printed form.
    Text(String),
}

fn cmp_key(a: &Key, b: &Key) -> Ordering {
    match (a, b) {
        (Key::Exact(x), Key::Exact(y)) => x.cmp_exact(y),
        (Key::Exact(_), Key::Text(_)) => Ordering::Less,
        (Key::Text(_), Key::Exact(_)) => Ordering::Greater,
        (Key::Text(x), Key::Text(y)) => x.cmp(y),
    }
}

fn cmp_keys(a: &[Key], b: &[Key]) -> Ordering {
    for (x, y) in a.iter().zip(b) {
        match cmp_key(x, y) {
            Ordering::Equal => {}
            other => return other,
        }
    }
    a.len().cmp(&b.len())
}

/// The relation of a comparison operator; `!=` is no relation of `solve`.
fn relation_of(op: CompareOp) -> Option<Rel> {
    match op {
        CompareOp::Eq => Some(Rel::Eq),
        CompareOp::Lt => Some(Rel::Lt),
        CompareOp::Le => Some(Rel::Le),
        CompareOp::Gt => Some(Rel::Gt),
        CompareOp::Ge => Some(Rel::Ge),
        CompareOp::Ne => None,
    }
}

/// `x`, `x and y`: names joined as the layouts join free unknowns.
fn joined_names(names: &[Symbol]) -> String {
    names
        .iter()
        .map(Symbol::name)
        .collect::<Vec<&str>>()
        .join(" and ")
}

/// What verification made of the engine's outcome.
struct Verified {
    items: Vec<(Vec<Key>, SolutionItem)>,
    rejected: Vec<String>,
    complete: bool,
    unknown: bool,
}

impl Verified {
    fn unknown() -> Verified {
        Verified {
            items: Vec::new(),
            rejected: Vec::new(),
            complete: false,
            unknown: true,
        }
    }
}

impl Interp<'_> {
    /// `solve rel for x` or `solve [rel, …] for [x, …]`: a [`Value::Solutions`]
    /// with `solved` or `unknown` evidence.
    pub(super) fn solve_form(
        &mut self,
        e: &CheckedExpr,
        relations: &[CheckedExpr],
        unknowns: &[Symbol],
        system: bool,
    ) -> Out {
        let Some(engine) = self.math else {
            return Err(Diagnostic::at(ErrorKind::MathNotInstalled, e.span, &[SOLVE_WORD]).into());
        };
        let mut ev = Ev::computed();
        let mut rels = Vec::with_capacity(relations.len());
        for r in relations {
            let CheckedKind::Chain { first, links } = &r.kind else {
                return Err(internal("a relation that is no comparison"));
            };
            let [link] = links.as_slice() else {
                return Err(internal("a relation with more than one comparison"));
            };
            let Some(rel) = relation_of(link.op) else {
                return Err(internal("!= in a relation of solve"));
            };
            let (l, lev) = self.eval(first)?;
            ev.combine(&lev);
            let (rv, rev) = self.eval(&link.rhs)?;
            ev.combine(&rev);
            let (Some(lhs), Some(rhs)) = (as_formula(&l), as_formula(&rv)) else {
                return Err(internal("a side of a relation that is no formula"));
            };
            rels.push(Relation { lhs, rel, rhs });
        }
        let mut cb = Callback {
            interp: self,
            evidence: Evidence::computed(),
        };
        let outcome = engine.solve(&rels, unknowns, &mut Cx::new(&mut cb));
        ev.combine(&Ev::from_evidence(cb.evidence));
        let outcome = match outcome {
            Ok(o) => o,
            Err(Unknown::Stopped(h)) => return Err(h.0),
            Err(Unknown::Budget(b)) => {
                return Err(self.formula_stop(FormulaError::from(b), e.span, &e.print()));
            }
            Err(_) => SolveOutcome::unknown(),
        };
        let verified = self.verify(&rels, unknowns, outcome, e.span)?;
        let evidence = if verified.unknown {
            let mut u = Evidence::of_kind(EvidenceKind::Unknown);
            u.no_exact_method = true;
            u
        } else {
            let mut s = Evidence::of_kind(if verified.complete {
                EvidenceKind::SolvedComplete
            } else {
                EvidenceKind::SolvedPartial
            });
            s.rejected = verified.rejected;
            s
        };
        let mut items = verified.items;
        items.sort_by(|a, b| cmp_keys(&a.0, &b.0));
        let mut kept: Vec<SolutionItem> = Vec::with_capacity(items.len());
        for (_, item) in items {
            if !kept.iter().any(|k| k.printed == item.printed) {
                kept.push(item);
            }
        }
        let value = Value::Solutions(Rc::new(Solutions {
            unknowns: unknowns.to_vec(),
            system,
            unknown: verified.unknown,
            items: kept,
        }));
        self.charge_value(&value)?;
        Ok((value, ev.combined(&Ev::from_evidence(evidence))))
    }

    /// Core's check of the engine's outcome (see the module documentation).
    fn verify(
        &mut self,
        rels: &[Relation],
        unknowns: &[Symbol],
        outcome: SolveOutcome,
        at: Span,
    ) -> Result<Verified, Stop> {
        if outcome.completeness == Completeness::Unknown {
            return Ok(Verified::unknown());
        }
        let mut v = Verified {
            items: Vec::new(),
            rejected: Vec::new(),
            complete: outcome.completeness == Completeness::Complete,
            unknown: false,
        };
        let equations = rels.iter().all(|r| r.rel == Rel::Eq);
        if equations {
            for c in outcome.candidates {
                let Candidate::Values(a) = c else {
                    return Ok(Verified::unknown());
                };
                if !names_every_unknown_once(&a, unknowns) {
                    return Ok(Verified::unknown());
                }
                match self.check_assignment(rels, &a, at)? {
                    CandidateCheck::Holds => {
                        let item = self.solution_item(&a, at)?;
                        v.items.push(item);
                    }
                    CandidateCheck::Fails | CandidateCheck::ZeroDenominator => {
                        let printed = self.values_text(&a, at)?;
                        if !v.rejected.contains(&printed) {
                            v.rejected.push(printed);
                        }
                    }
                    CandidateCheck::Undecided => v.complete = false,
                }
            }
        } else {
            let ([rel], [x]) = (rels, unknowns) else {
                return Ok(Verified::unknown());
            };
            let mut intervals = Vec::with_capacity(outcome.candidates.len());
            for c in outcome.candidates {
                match c {
                    Candidate::Interval(i) => intervals.push(i),
                    Candidate::Values(_) => return Ok(Verified::unknown()),
                }
            }
            let ok = match formula::verify_intervals(
                &rel.lhs,
                rel.rel,
                &rel.rhs,
                x,
                &intervals,
                &mut self.budget,
            ) {
                Ok(ok) => ok,
                Err(e) if e.is_value_error() => false,
                Err(e) => return Err(self.formula_stop(e, at, "")),
            };
            if !ok {
                return Ok(Verified::unknown());
            }
            for i in &intervals {
                // An interval with no lower end has the empty key, which
                // sorts first.
                let key: Vec<Key> = i.low.iter().map(|b| Key::Exact(b.value.clone())).collect();
                let printed = interval_text(x, i);
                v.items.push((
                    key,
                    SolutionItem {
                        printed: Rc::from(printed.as_str()),
                        values: Vec::new(),
                        free: Vec::new(),
                        conditions: Vec::new(),
                    },
                ));
            }
        }
        if v.items.is_empty() && outcome.completeness == Completeness::Partial {
            return Ok(Verified::unknown());
        }
        if v.items.is_empty() && !v.complete {
            // Every candidate undecided: nothing is established.
            return Ok(Verified::unknown());
        }
        Ok(v)
    }

    /// Substitutes a candidate into every relation as written: `Holds` only
    /// when each holds; the first relation that does not decides.
    fn check_assignment(
        &mut self,
        rels: &[Relation],
        a: &Assignment,
        at: Span,
    ) -> Result<CandidateCheck, Stop> {
        let mut undecided = false;
        for r in rels {
            let c = formula::check_candidate(&r.lhs, r.rel, &r.rhs, &a.values, &mut self.budget)
                .map_err(|e| self.formula_stop(e, at, ""))?;
            match c {
                CandidateCheck::Holds => {}
                CandidateCheck::Undecided => undecided = true,
                other => return Ok(other),
            }
        }
        Ok(if undecided {
            CandidateCheck::Undecided
        } else {
            CandidateCheck::Holds
        })
    }

    /// A value of a solution: a number or an exact root when it has no
    /// symbols, otherwise a formula.
    fn solution_value(&mut self, f: &Formula, at: Span) -> Result<Value, Stop> {
        if !f.has_symbols() {
            match formula::exact_value(f, &mut self.budget) {
                Ok(x) => return Ok(exact_to_value(x)),
                Err(FormulaError::MixedRoots | FormulaError::NoExactRoot) => {}
                Err(e) => return Err(self.formula_stop(e, at, "")),
            }
        }
        let text =
            formula::formula_text(f, &mut self.budget).map_err(|e| self.formula_stop(e, at, ""))?;
        Ok(Value::Formula(Rc::new(crate::value::FormulaValue::new(
            f.clone(),
            &text,
        ))))
    }

    /// `x = 2, y = 1` for the bound unknowns of a candidate.
    fn values_text(&mut self, a: &Assignment, at: Span) -> Result<String, Stop> {
        let types = self.types.clone();
        let mut parts = Vec::with_capacity(a.values.len());
        for (s, f) in &a.values {
            let v = self.solution_value(f, at)?;
            parts.push(format!("{} = {}", s.name(), v.full_text(&types)));
        }
        Ok(parts.join(", "))
    }

    /// The item of an accepted candidate, with its sort key.
    fn solution_item(
        &mut self,
        a: &Assignment,
        at: Span,
    ) -> Result<(Vec<Key>, SolutionItem), Stop> {
        let types = self.types.clone();
        let mut values = Vec::with_capacity(a.values.len());
        let mut key = Vec::with_capacity(a.values.len());
        for (s, f) in &a.values {
            let v = self.solution_value(f, at)?;
            key.push(match crate::value::value_to_exact(&v) {
                Some(x) => Key::Exact(x),
                None => Key::Text(v.full_text(&types)),
            });
            values.push((s.clone(), v));
        }
        let mut conditions = Vec::with_capacity(a.conditions.len());
        for c in &a.conditions {
            conditions.push(Rc::from(self.condition_text(c, at)?.as_str()));
        }
        let mut printed = values
            .iter()
            .map(|(s, v)| format!("{} = {}", s.name(), v.full_text(&types)))
            .collect::<Vec<String>>()
            .join(", ");
        if !a.free.is_empty() {
            if values.is_empty() {
                printed = format!("every {}", joined_names(&a.free));
            } else {
                printed.push_str(&format!(", for every {}", joined_names(&a.free)));
            }
        }
        if !conditions.is_empty() {
            let cs: Vec<&str> = conditions.iter().map(|c: &Rc<str>| &**c).collect();
            printed.push_str(&format!(", if {}", cs.join(" and ")));
        }
        Ok((
            key,
            SolutionItem {
                printed: Rc::from(printed.as_str()),
                values,
                free: a.free.clone(),
                conditions,
            },
        ))
    }

    /// `a != 0`: each side printed as a formula prints.
    fn condition_text(&mut self, c: &Condition, at: Span) -> Result<String, Stop> {
        let l = formula::formula_text(&c.lhs, &mut self.budget)
            .map_err(|e| self.formula_stop(e, at, ""))?;
        let r = formula::formula_text(&c.rhs, &mut self.budget)
            .map_err(|e| self.formula_stop(e, at, ""))?;
        Ok(format!("{l} {} {r}", c.op.text()))
    }
}

/// Whether each unknown is bound or free exactly once, and nothing else is.
fn names_every_unknown_once(a: &Assignment, unknowns: &[Symbol]) -> bool {
    let named: Vec<&Symbol> = a
        .values
        .iter()
        .map(|(s, _)| s)
        .chain(a.free.iter())
        .collect();
    named.len() == unknowns.len()
        && unknowns
            .iter()
            .all(|u| named.iter().filter(|n| **n == u).count() == 1)
}

/// An exact value as it prints.
fn exact_value_text(v: &ExactValue) -> String {
    match v {
        ExactValue::Rat(r) => r.to_text(),
        ExactValue::Real(x) => exact_text(x),
    }
}

/// An interval of an inequality's answer (output.md section 2): `x < 2`,
/// `x >= 3`, `1 <= x <= 4`, or `every x` with no end.
fn interval_text(x: &Symbol, i: &Interval) -> String {
    let lt = |b: &Bound| if b.closed { "<=" } else { "<" };
    let gt = |b: &Bound| if b.closed { ">=" } else { ">" };
    let n = x.name();
    match (&i.low, &i.high) {
        (None, None) => format!("every {n}"),
        (None, Some(h)) => format!("{n} {} {}", lt(h), exact_value_text(&h.value)),
        (Some(l), None) => format!("{n} {} {}", gt(l), exact_value_text(&l.value)),
        (Some(l), Some(h)) => format!(
            "{} {} {n} {} {}",
            exact_value_text(&l.value),
            lt(l),
            lt(h),
            exact_value_text(&h.value)
        ),
    }
}

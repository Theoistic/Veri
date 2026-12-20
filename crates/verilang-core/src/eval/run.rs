//! Running a program: the statements in order, the check records, the
//! answer and the evidence line.

use crate::budget::{BudgetError, Limits, walk};
use crate::check::{CheckedExpr, CheckedKind, CheckedProgram, CheckedStmt, CheckedStmtKind, Link};
use crate::engine::MathEngine;
use crate::evidence::{Evidence, EvidenceKind};
use crate::host::Host;
use crate::prove::{ProveRecord, Verdict};
use crate::syntax::ast::{Quantifier, UnaryOp};
use crate::syntax::{Diagnostic, ErrorKind, Span};
use crate::truth::Truth;
use crate::types::Types;
use crate::value::{Value, first_difference, tree_nodes};

use super::ops::{compare_spelling, contains_spelling, is_logic};
use super::{CheckRecord, Ev, Interp, Layout, RunResult, Stop};

/// The detail of a failing `all` and of a holding `some` (output.md
/// section 3): `fails at n = 7`, `holds at n = 3`.
const FAILS_AT: &str = "fails at";
const HOLDS_AT: &str = "holds at";

/// How a run is made; tests change it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RunOptions {
    /// Whether results of definitions are remembered (implementation guide
    /// section 6.4). Off only in tests that compare the two.
    pub(crate) remember: bool,
    /// Whether keys are the full printed forms (`value::key::Keys::printed`).
    /// On only in tests that compare the two.
    pub(crate) printed_keys: bool,
    /// The native stack the run may use, in bytes (see `Interp::stack_spent`).
    pub(crate) stack_allowance: usize,
    /// Whether the memory meter releases at the end of a round
    /// (`eval/rounds.rs`). Off only in tests that compare with the meter of
    /// version one, which never releases.
    #[cfg_attr(not(any(test, feature = "testkit")), allow(dead_code))]
    pub(crate) releases: bool,
    /// Whether values already walked are remembered by their allocation
    /// (`value::seen`). Off only in tests that compare the two.
    pub(crate) identity: bool,
}

impl Default for RunOptions {
    fn default() -> RunOptions {
        RunOptions {
            remember: true,
            printed_keys: false,
            stack_allowance: super::DEFAULT_STACK_ALLOWANCE,
            releases: true,
            identity: true,
        }
    }
}

/// What a test may read of a run besides its result.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)] // Read only by tests; outside them nothing reads the fields.
pub(crate) struct RunStats {
    /// Bodies of definitions run.
    pub(crate) bodies: u64,
    /// The memory charged by the table of guide section 6.5.
    pub(crate) memory: u64,
}

/// What the statements have produced so far.
struct Partial {
    checks: Vec<CheckRecord>,
    proves: Vec<ProveRecord>,
    answer: Option<(Option<Value>, Layout, Ev)>,
}

/// Runs a checked program with the host's tools and the limits. Always gives
/// a [`RunResult`]; never panics. `host` must be the host whose
/// declarations the program was checked against (`Host::decls`).
pub fn run(program: &CheckedProgram, host: &mut Host, limits: Limits) -> RunResult {
    run_with(program, host, limits, RunOptions::default()).0
}

/// [`run`] with the mathematics library the host installed, which
/// `estimate` needs; `None` runs without it, as [`run`] does (an `estimate`
/// is then `math_not_installed`).
pub fn run_with_engine(
    program: &CheckedProgram,
    host: &mut Host,
    limits: Limits,
    engine: Option<&dyn MathEngine>,
) -> RunResult {
    run_inner(program, host, limits, RunOptions::default(), engine).0
}

/// [`run_with_engine`] with the native stack the run may use, in bytes,
/// measured from where this function is called: past it the run stops with
/// `too_deep_calls` instead of overflowing the thread's stack. The caller's
/// thread must have that much stack left, and a margin above it
/// (`Session::set_stack_allowance` says how much).
pub fn run_with_stack(
    program: &CheckedProgram,
    host: &mut Host,
    limits: Limits,
    engine: Option<&dyn MathEngine>,
    stack_allowance: usize,
) -> RunResult {
    let options = RunOptions {
        stack_allowance,
        ..RunOptions::default()
    };
    run_inner(program, host, limits, options, engine).0
}

/// [`run`] with options, and what a test reads besides.
pub(crate) fn run_with(
    program: &CheckedProgram,
    host: &mut Host,
    limits: Limits,
    options: RunOptions,
) -> (RunResult, RunStats) {
    run_inner(program, host, limits, options, None)
}

/// [`run_with`] with an engine.
pub(crate) fn run_inner<'p>(
    program: &'p CheckedProgram,
    host: &'p mut Host,
    limits: Limits,
    options: RunOptions,
    engine: Option<&'p dyn MathEngine>,
) -> (RunResult, RunStats) {
    // The walk meter (`budget::walk`), armed for this run only: the guard
    // disarms it however the run ends, an unwinding panic included.
    let _meter = walk::arm(limits.steps);
    let mut interp = Interp::new(program, host, limits);
    interp.remember = options.remember;
    interp.printed_keys = options.printed_keys;
    interp.identity = options.identity;
    if !options.identity {
        interp.known = super::Known::new(0);
    }
    interp.memo_keys = interp.new_keys();
    interp.stack_allowance = options.stack_allowance;
    #[cfg(any(test, feature = "testkit"))]
    if !options.releases {
        interp.budget.never_release();
    }
    interp.math = engine;
    let mut partial = Partial {
        checks: Vec::new(),
        proves: Vec::new(),
        answer: None,
    };
    let mut error = None;
    for st in &program.statements {
        let outcome = interp.statement(st, &mut partial);
        // Once the walk meter is spent, whatever the statement gave was
        // computed from cut-short walks: the run ends in `out_of_steps`.
        let outcome = if walk::spent() {
            Err(Stop::Budget(BudgetError::Steps, None))
        } else {
            outcome
        };
        if let Err(stop) = outcome {
            error = Some(interp.word(stop));
            break;
        }
    }
    let types = interp.types.clone();
    let mut evidence = match &partial.answer {
        Some((_, Layout::Unknown, _)) => Evidence::of_kind(EvidenceKind::Unknown),
        Some((_, _, ev)) => ev.to_evidence(),
        None => no_answer_evidence(&partial.checks, &partial.proves),
    };
    evidence.set_tools(interp.log.counts().to_vec());
    let steps_used = interp.budget.steps_used().min(limits.steps);
    let stats = RunStats {
        bodies: interp.bodies,
        memory: interp.budget.memory_used(),
    };
    let tool_log = std::mem::take(&mut interp.log).into_calls();
    let (answer, layout) = match (&error, partial.answer) {
        (None, Some((v, layout, _))) => (v, layout),
        _ => (None, Layout::Value),
    };
    let result = RunResult {
        answer,
        layout,
        checks: partial.checks,
        proves: partial.proves,
        evidence,
        tool_log,
        clock: interp.clock.take(),
        error,
        steps_used,
        types,
    };
    (result, stats)
}

/// The evidence of a program with no answer: the weakest among its checks
/// and proves; `refuted` only when refuted proves are all there is.
fn no_answer_evidence(checks: &[CheckRecord], proves: &[ProveRecord]) -> Evidence {
    if checks.is_empty() && proves.is_empty() {
        return Evidence::of_kind(EvidenceKind::Unknown);
    }
    let mut e = Evidence::of_kind(EvidenceKind::Refuted);
    for c in checks {
        e.combine(&c.evidence);
    }
    for p in proves {
        let kind = match p.verdict {
            Verdict::Proved(_) if p.observed => EvidenceKind::Observed,
            Verdict::Proved(_) => EvidenceKind::Proved,
            Verdict::Refuted(_) => EvidenceKind::Refuted,
            Verdict::Unknown => EvidenceKind::Unknown,
        };
        e.combine(&Evidence::of_kind(kind));
    }
    e
}

impl Interp<'_> {
    /// One statement: its node step, then what it does.
    fn statement(&mut self, st: &CheckedStmt, out: &mut Partial) -> Result<(), Stop> {
        self.node_step()?;
        match &st.kind {
            CheckedStmtKind::Let { slot, value, .. } => {
                let (v, ev) = self.eval(value)?;
                self.bind(*slot, v, ev)
            }
            CheckedStmtKind::Define(_)
            | CheckedStmtKind::Type(_)
            | CheckedStmtKind::Unit
            | CheckedStmtKind::Symbol(_)
            | CheckedStmtKind::Tool(_) => Ok(()),
            // A record is kept only while the walk meter is not spent: the
            // reports print the records even of a run that fails.
            CheckedStmtKind::Check { n, cond } => {
                let record = self.check(*n, st.span, cond)?;
                walk_unspent()?;
                out.checks.push(record);
                Ok(())
            }
            CheckedStmtKind::Answer(e) => {
                let answer = self.answer(e)?;
                if let Some(v) = &answer.0 {
                    prepay_report(v, ANSWER_PRINTINGS)?;
                }
                walk_unspent()?;
                out.answer = Some(answer);
                Ok(())
            }
            CheckedStmtKind::Prove { n, claim } => {
                let record = crate::prove::run(self, *n, st.span, claim)?;
                if let Verdict::Refuted(values) = &record.verdict {
                    for (_, v) in values {
                        prepay_report(v, REFUTED_PRINTINGS)?;
                    }
                }
                walk_unspent()?;
                out.proves.push(record);
                Ok(())
            }
        }
    }

    /// `answer e`: the value and its layout; a comparison that cannot be
    /// decided prints `unknown`.
    fn answer(&mut self, e: &CheckedExpr) -> Result<(Option<Value>, Layout, Ev), Stop> {
        let layout = match &e.kind {
            CheckedKind::Quantified {
                kind: Quantifier::Find,
                ..
            } => Layout::Find,
            CheckedKind::Search(_) => Layout::Search,
            _ => Layout::Value,
        };
        if is_condition(e) {
            let (t, ev) = self.cond(e)?;
            return Ok(match t.to_bool() {
                Some(b) => (Some(Value::Bool(b)), Layout::Value, ev),
                None => (None, Layout::Unknown, ev),
            });
        }
        let (v, ev) = self.eval(e)?;
        Ok((Some(v), layout, ev))
    }

    /// `check cond`: its truth, with the detail output.md section 3 gives.
    fn check(&mut self, n: u32, span: Span, cond: &CheckedExpr) -> Result<CheckRecord, Stop> {
        let (result, ev, parts) = match &cond.kind {
            CheckedKind::Chain { first, links } => {
                self.node_step()?;
                let mut shown = Vec::new();
                let (t, ev) = self.chain(first, links, Some(&mut shown))?;
                (t, ev, Some(Detail::Chain(shown)))
            }
            CheckedKind::Contains {
                op_span,
                collection,
                item,
            } => {
                self.node_step()?;
                let (t, ev, [c, i]) = self.contains(*op_span, collection, item)?;
                (t, ev, Some(Detail::Contains(c, i)))
            }
            CheckedKind::Quantified { kind, .. } => {
                self.node_step()?;
                let q = crate::search::quantified(self, cond)?;
                let t = super::ops::truth_of_value(&q.value)?;
                let word = match (kind, t) {
                    (Quantifier::All, Truth::False) => Some(FAILS_AT),
                    (Quantifier::Some, Truth::True) => Some(HOLDS_AT),
                    _ => None,
                };
                let parts = match (word, q.witness) {
                    (Some(word), Some(case)) => Some(Detail::Case(word, case)),
                    _ => None,
                };
                (t, Ev::from_evidence(q.evidence), parts)
            }
            _ => {
                let (t, ev) = self.cond(cond)?;
                (t, ev, None)
            }
        };
        let (detail, full_detail) = if result == Truth::Unknown {
            // The reason, from the wording of `cannot_decide`.
            let reason = Diagnostic::nowhere(ErrorKind::CannotDecide, &[&cond.print()]).message;
            (Some(reason), None)
        } else {
            match parts {
                Some(parts) => {
                    let (cut, full) = parts.texts(links_of(cond), self.types());
                    (Some(cut), full)
                }
                None => (None, None),
            }
        };
        Ok(CheckRecord {
            n,
            span,
            result,
            detail,
            full_detail,
            evidence: ev.to_evidence(),
        })
    }
}

/// The links of a comparison chain; none for any other condition.
fn links_of(cond: &CheckedExpr) -> &[Link] {
    match &cond.kind {
        CheckedKind::Chain { links, .. } => links,
        _ => &[],
    }
}

/// The values a check line's detail shows (output.md section 3).
enum Detail {
    /// The operands of a chain evaluated, in order.
    Chain(Vec<Value>),
    /// The collection and the item of `contains`.
    Contains(Value, Value),
    /// `fails at` or `holds at`, and the case.
    Case(&'static str, Vec<(crate::syntax::ast::Ident, Value)>),
}

impl Detail {
    /// The detail with `print` writing each value.
    fn write(&self, links: &[Link], print: &mut dyn FnMut(&Value) -> String) -> String {
        match self {
            Detail::Chain(shown) => {
                let mut text = String::new();
                for (i, v) in shown.iter().enumerate() {
                    if let Some(op) = i.checked_sub(1).and_then(|j| links.get(j)) {
                        text.push(' ');
                        text.push_str(compare_spelling(op.op));
                        text.push(' ');
                    }
                    text.push_str(&print(v));
                }
                text
            }
            Detail::Contains(c, i) => {
                format!("{} {} {}", print(c), contains_spelling(), print(i))
            }
            Detail::Case(word, case) => {
                let parts: Vec<String> = case
                    .iter()
                    .map(|(name, v)| format!("{} = {}", name.as_str(), print(v)))
                    .collect();
                format!("{word} {}", parts.join(", "))
            }
        }
    }

    /// The detail as the text form shows it, values cut, and when a value
    /// was cut the detail with nothing cut, for the JSON form. When two
    /// neighbouring operands of a chain print the same cut but differ, the
    /// text form adds where they first differ.
    fn texts(&self, links: &[Link], types: &Types) -> (String, Option<String>) {
        let mut was_cut = false;
        let mut cut_texts = Vec::new();
        let cut = self.write(links, &mut |v| {
            let (text, cut) = v.answer_text_cut(types);
            was_cut |= cut;
            cut_texts.push(text.clone());
            text
        });
        if !was_cut {
            return (cut, None);
        }
        let full = self.write(links, &mut |v| v.full_text(types));
        let mut cut = cut;
        if let Detail::Chain(shown) = self {
            let note = shown
                .windows(2)
                .zip(cut_texts.windows(2))
                .filter(|(_, t)| t.first() == t.get(1))
                .find_map(|(v, _)| match v {
                    [a, b] => first_difference(a, b, types),
                    _ => None,
                });
            if let Some(note) = note {
                cut.push_str("; ");
                cut.push_str(&note);
            }
        }
        (cut, Some(full))
    }
}

/// How many times the reports walk the answer's tree after the run: the
/// text form (cut), and in the JSON form the full text and the typed value.
pub(crate) const ANSWER_PRINTINGS: u64 = 3;

/// How many times the reports walk a counterexample of `prove`: the text
/// form's prove line and the JSON form's detail.
pub(crate) const REFUTED_PRINTINGS: u64 = 2;

/// Pays for the walks the reports will make of `v` after the run, when the
/// meter is disarmed: `printings` times its tree, counted against the walk
/// meter now ([`tree_nodes`] counts it once, the rest is ticked at once).
/// Past the allowance the run ends in `out_of_steps`, so a result is only
/// ever returned when printing it is bounded by the allowance.
fn prepay_report(v: &Value, printings: u64) -> Result<(), Stop> {
    let nodes = tree_nodes(v);
    walk::tick(nodes.saturating_mul(printings.saturating_sub(1)));
    walk_unspent()
}

/// `out_of_steps` once the walk meter is spent.
fn walk_unspent() -> Result<(), Stop> {
    if walk::spent() {
        Err(Stop::Budget(BudgetError::Steps, None))
    } else {
        Ok(())
    }
}

/// What the reports walk of a run's result after the run, in values visited
/// at most: [`ANSWER_PRINTINGS`] times the answer's tree,
/// [`REFUTED_PRINTINGS`] times each counterexample's, and each value of the
/// tool log once. Each was counted against the walk meter when it was
/// recorded.
#[cfg(test)]
pub(crate) fn report_nodes(r: &RunResult) -> u64 {
    let mut n = r
        .answer
        .as_ref()
        .map_or(0, |v| tree_nodes(v).saturating_mul(ANSWER_PRINTINGS));
    for p in &r.proves {
        if let Verdict::Refuted(values) = &p.verdict {
            for (_, v) in values {
                n = n.saturating_add(tree_nodes(v).saturating_mul(REFUTED_PRINTINGS));
            }
        }
    }
    for c in &r.tool_log {
        for v in c.arguments.iter().chain(c.result.as_ref()) {
            n = n.saturating_add(tree_nodes(v));
        }
    }
    n
}

/// Whether an expression is a condition whose truth may be unknown: a
/// comparison, `contains`, a form of `and`, `or`, `implies`, `not`, or a call
/// of `distinct`, `reachable`, `connected` or `has_cycle` (`eval/same.rs`).
fn is_condition(e: &CheckedExpr) -> bool {
    match &e.kind {
        CheckedKind::Chain { .. } | CheckedKind::Contains { .. } => true,
        CheckedKind::Binary { op, .. } => is_logic(*op),
        CheckedKind::Flat { links, .. } => links.first().is_some_and(|l| is_logic(l.op)),
        CheckedKind::Unary { op, .. } => *op == UnaryOp::Not,
        CheckedKind::Call(_) => super::same::is_truth_call(e),
        _ => false,
    }
}

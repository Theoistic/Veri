//! The compact text form (output.md sections 1 to 5).
//!
//! All check lines in program order, then all prove lines, then the answer,
//! then the evidence; or, for a program that fails, the error alone. No line
//! ends in a space, lines are joined by a single line feed, and there is no
//! line feed after the last line (the command-line tool adds one).

use crate::eval::{CheckRecord, Layout, RunResult};
use crate::evidence::join_and;
use crate::prove::{Method, ProveRecord, Verdict};
use crate::truth::Truth;
use crate::types::Types;
use crate::value::{Value, find_layout, search_layout};

/// The word of a check's truth value.
pub(super) fn truth_word(t: Truth) -> &'static str {
    match t {
        Truth::True => "true",
        Truth::False => "false",
        Truth::Unknown => "unknown",
    }
}

/// The word of a prove verdict.
pub(super) fn verdict_word(v: &Verdict) -> &'static str {
    match v {
        Verdict::Proved(_) => "proved",
        Verdict::Refuted(_) => "refuted",
        Verdict::Unknown => "unknown",
    }
}

/// `word` followed by `detail`, the word padded with spaces to `width`
/// characters; the word alone when there is no detail.
fn padded(word: &str, width: usize, detail: Option<&str>) -> String {
    match detail {
        Some(d) => format!("{word:<width$}{d}"),
        None => word.to_string(),
    }
}

/// A check line: `check 1: true    27 = 27`, or `check 1: true`.
pub fn check_line(c: &CheckRecord) -> String {
    format!(
        "check {}: {}",
        c.n,
        padded(truth_word(c.result), 8, c.detail.as_deref())
    )
}

/// `name = value` pairs joined by `, `, values printed as an answer prints
/// them: `n = 7`, `a = 1, b = 2`.
fn bindings(values: &[(crate::syntax::ast::Ident, Value)], types: &Types) -> String {
    values
        .iter()
        .map(|(name, v)| format!("{} = {}", name.as_str(), v.answer_text(types)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The detail of a prove line (output.md section 3).
pub fn prove_detail(v: &Verdict, types: &Types) -> String {
    match v {
        Verdict::Proved(method) => method_detail(method),
        Verdict::Refuted(values) => format!("fails at {}", bindings(values, types)),
        Verdict::Unknown => "no method applies".to_string(),
    }
}

/// `by …`: the method that settled a claim.
fn method_detail(m: &Method) -> String {
    match m {
        Method::EveryCase { cases } => {
            let word = if cases.is_one() { "case" } else { "cases" };
            format!("by checking {cases} {word}")
        }
        Method::PolynomialIdentity => "by polynomial identity".to_string(),
        Method::Remainder { cases } => {
            let parts: Vec<String> = cases
                .iter()
                .map(|(var, l)| format!("{} mod {l}", var.as_str()))
                .collect();
            format!("by cases of {}", join_and(&parts))
        }
        Method::Signs { from } => {
            if from.is_empty() {
                "by sign of terms".to_string()
            } else {
                let parts: Vec<String> = from
                    .iter()
                    .map(|(var, start)| format!("{} = {start}", var.as_str()))
                    .collect();
                format!("by sign of terms from {}", parts.join(" and "))
            }
        }
        Method::Linear => "by linear integer constraints".to_owned(),
        Method::LinearNumbers => "by linear constraints".to_owned(),
        Method::Divisible { modulus } => format!("by coefficients divisible by {modulus}"),
        Method::Squares => "by a sum of squares".to_owned(),
        Method::Induction { variable } => format!("by induction on {}", variable.as_str()),
    }
}

/// A prove line: `prove 1: proved   by cases of n mod 2`.
pub fn prove_line(p: &ProveRecord, types: &Types) -> String {
    let detail = prove_detail(&p.verdict, types);
    format!(
        "prove {}: {}",
        p.n,
        padded(verdict_word(&p.verdict), 9, Some(&detail))
    )
}

/// The answer as printed after `answer: `, with its further lines for the
/// layouts of `find` and `search`; `cut` cuts long values as the text form
/// does. `None` when the program has no answer.
pub(super) fn answer_text(r: &RunResult, cut: bool) -> Option<String> {
    let types = &r.types;
    let print = |v: &Value| {
        if cut {
            v.answer_text(types)
        } else {
            v.full_text(types)
        }
    };
    match (r.layout, &r.answer) {
        (Layout::Unknown, _) => Some("unknown".to_string()),
        (Layout::Find, Some(Value::List(items))) => Some(find_layout(items, types, cut)),
        (Layout::Search, Some(Value::List(items))) => Some(search_layout(items, types, cut)),
        (Layout::Value | Layout::Find | Layout::Search, Some(v)) => Some(print(v)),
        (Layout::Value | Layout::Find | Layout::Search, None) => None,
    }
}

/// The text form of a result. `source` is the program text, which the
/// place of an error is counted in.
pub fn to_text(r: &RunResult, source: &str) -> String {
    if let Some(error) = &r.error {
        return error.render(source);
    }
    let mut lines: Vec<String> = Vec::new();
    lines.extend(r.checks.iter().map(check_line));
    lines.extend(r.proves.iter().map(|p| prove_line(p, &r.types)));
    if let Some(answer) = answer_text(r, true) {
        lines.push(format!("answer: {answer}"));
    }
    lines.push(format!("evidence: {}", r.evidence.line()));
    lines.join("\n")
}

impl RunResult {
    /// The compact text form (output.md sections 1 to 5), without a final
    /// line feed. `source` is the program text the result came from: an
    /// error's line and column are counted in it.
    pub fn to_text(&self, source: &str) -> String {
        to_text(self, source)
    }
}

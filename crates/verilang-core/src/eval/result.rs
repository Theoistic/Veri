//! What one run gives: [`RunResult`], with its check records and tool log.
//!
//! The shape is that of implementation guide section 6.10, with what a report
//! needs besides: the registry of named types, to print values, and the
//! [`Layout`] of the answer (output.md section 2, "Results with their own
//! layout"), so that the report never looks at the program again.

use std::rc::Rc;

use crate::evidence::Evidence;
use crate::host::ClockReading;
use crate::prove::ProveRecord;
use crate::syntax::{Diagnostic, Span};
use crate::truth::Truth;
use crate::types::Types;
use crate::value::Value;

/// How the answer is printed after `answer: ` (output.md section 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layout {
    /// The value as section 2 writes it, on one line. Also what a program
    /// with no answer has.
    Value,
    /// The answer expression is a `find`: the count line and one indented
    /// line per solution (`value::find_layout`). The value is the list of
    /// solution records.
    Find,
    /// The answer expression is a `search`: the count line and the path
    /// (`value::search_layout`). The value is the list of states.
    Search,
    /// The answer is a comparison that cannot be decided: it prints
    /// `unknown`, and [`RunResult::answer`] is `None`. The evidence is
    /// `unknown`.
    Unknown,
}

/// One `check` statement's line (output.md section 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckRecord {
    /// The check's number, from 1.
    pub n: u32,
    /// Where the statement starts, at `check`; the JSON form's `line` is
    /// the line of its start.
    pub span: Span,
    /// `true`, `false` or `unknown`.
    pub result: Truth,
    /// The detail, already written as the line shows it and the JSON form
    /// carries it, values cut as an answer cuts them: `27 = 27`,
    /// `1 < 5 < 3`, `[2, 3] contains 5`, `fails at n = 7`,
    /// `holds at a = 1, b = 2`, `cannot decide whether …`. `None` when the
    /// line shows none. When the two cut sides of a comparison print the
    /// same, the line adds where they first differ
    /// (`value::first_difference`).
    pub detail: Option<String>,
    /// The detail with nothing cut, as the JSON form carries it, when the
    /// line's detail cut a value; `None` when the two are the same.
    pub full_detail: Option<String>,
    /// The evidence of the condition. It does not change the evidence of an
    /// answer; a program with no answer reports the weakest among its checks
    /// and proves, which the evaluator has already put in
    /// [`RunResult::evidence`].
    pub evidence: Evidence,
}

/// One call of a host tool, as the JSON form's tool log lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolCall {
    /// The call's number, from 1, in call order.
    pub n: u32,
    /// The tool's name.
    pub tool: String,
    /// The arguments, after their checks.
    pub arguments: Vec<Value>,
    /// What the tool returned; `None` for a call that failed.
    pub result: Option<Value>,
}

/// The result of one run (implementation guide section 6.10).
#[derive(Clone, Debug)]
pub struct RunResult {
    /// The answer, if the program has one and it ran to the end. `None`
    /// also when [`RunResult::layout`] is [`Layout::Unknown`].
    pub answer: Option<Value>,
    /// How the answer is printed.
    pub layout: Layout,
    /// Every `check` that ran, in program order. On an error, those that ran
    /// before it.
    pub checks: Vec<CheckRecord>,
    /// Every `prove` that ran, in program order.
    pub proves: Vec<ProveRecord>,
    /// The evidence line: the answer's, or with no answer the weakest among
    /// the checks and proves; every tool the program called is listed.
    pub evidence: Evidence,
    /// Every tool call, in call order.
    pub tool_log: Vec<ToolCall>,
    /// The host's clock as the run read it, on its first `today()` or
    /// `now()`; `None` when the run read no clock.
    pub clock: Option<ClockReading>,
    /// The one error, if the program failed. Then the text form prints it
    /// alone.
    pub error: Option<Diagnostic>,
    /// The steps charged by the table of implementation guide section 6.5,
    /// at most the step budget.
    pub steps_used: u64,
    /// The named types of the program, to print named values.
    pub types: Rc<Types>,
}

impl RunResult {
    /// Whether the program ran without an error.
    pub fn is_ok(&self) -> bool {
        self.error.is_none()
    }
}

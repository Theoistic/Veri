//! `Session`: the embedding interface (implementation guide section 6.10).
//!
//! A host creates a session with its limits, installs the mathematics
//! library if it wants it, declares its units and tools, and runs program
//! text:
//!
//! ```
//! use verilang_core::{Limits, Session};
//! let mut session = Session::new(Limits::DEFAULT);
//! session.declare_unit("apple or apples").unwrap();
//! let program = "answer 40 apples + 1 apple";
//! let result = session.run(program);
//! // Until the evaluator is complete, a run may end in an internal error.
//! let _ = result.to_text(program);
//! ```
//!
//! Between runs a session keeps only what the host set: limits, units,
//! tools, the clock and the mathematics library. The interpreter never
//! reads a system clock: `today()` and `now()` read the clock the host sets
//! with [`Session::set_clock`], at most once per run. [`Session::run`] never panics: a bug
//! that unwinds is caught at this boundary and reported as an `internal`
//! error.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use crate::budget::Limits;
use crate::check::{CheckedProgram, Scope, check};
use crate::engine::MathEngine;
use crate::eval::{DEFAULT_STACK_ALLOWANCE, Layout, RunResult, run_with_stack};
use crate::evidence::{Evidence, EvidenceKind};
use crate::host::{ClockReading, Host, ToolDecl, ToolError};
use crate::library::{DeclaredBy, UnitRegistry};
use crate::syntax::{Diagnostic, ErrorKind, Span, parse, parse_tool_signature, parse_unit_body};
use crate::types::Types;
use crate::value::Value;

/// A host's session: its limits, units, tools and, if installed, the
/// mathematics library. Not `Send`: a host that wants parallelism creates
/// one session per thread.
pub struct Session {
    limits: Limits,
    units: UnitRegistry,
    host: Host,
    math: Option<Box<dyn MathEngine>>,
    stack_allowance: usize,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("limits", &self.limits)
            .field("tools", &self.host)
            .field("math", &self.math.is_some())
            .field("clock", &self.host.has_clock())
            .finish()
    }
}

/// The span of a whole text, for an error that knows no place of its own.
fn whole(text: &str) -> Span {
    Span::new(0, u32::try_from(text.len()).unwrap_or(u32::MAX))
}

impl Session {
    /// A session with these limits, the built-in units, no tools and no
    /// mathematics library.
    pub fn new(limits: Limits) -> Session {
        Session {
            limits,
            units: UnitRegistry::new(),
            host: Host::new(),
            math: None,
            stack_allowance: DEFAULT_STACK_ALLOWANCE,
        }
    }

    /// Sets how much native stack a run may use, in bytes; the default is
    /// [`DEFAULT_STACK_ALLOWANCE`], 768 KiB. A run that would use more stops
    /// with `too_deep_calls` instead of overflowing its thread's stack (see
    /// [`Session::run`]). A host that runs the session on a thread with a
    /// larger stack may raise it to that stack's size less a margin of at
    /// least 256 KiB (the command-line interpreter uses a 1 GiB stack and
    /// allows the run's memory limit of it, from 64 MiB up to 16 MiB less
    /// than the stack).
    pub fn set_stack_allowance(&mut self, bytes: usize) {
        self.stack_allowance = bytes;
    }

    /// How much native stack a run may use, in bytes.
    pub fn stack_allowance(&self) -> usize {
        self.stack_allowance
    }

    /// The limits every run of this session has.
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Installs the mathematics library: `solve`, `differentiate` and
    /// `estimate` need it. Installing again replaces the engine.
    pub fn install_math<E: MathEngine + 'static>(&mut self, engine: E) {
        self.math = Some(Box::new(engine));
    }

    /// Whether the mathematics library is installed.
    pub fn has_math(&self) -> bool {
        self.math.is_some()
    }

    /// Sets the clock that `today()` and `now()` read, replacing any set
    /// before. A run calls `clock` on its first `today()` or `now()` and
    /// never again: every call in the run sees that one reading, and a run
    /// that calls neither never calls `clock`. Nothing of a reading is kept
    /// for the next run. Without a clock, a program that calls either is
    /// the error `no_clock`, reported before it runs.
    pub fn set_clock<F>(&mut self, clock: F)
    where
        F: FnMut() -> ClockReading + 'static,
    {
        self.host.set_clock(Box::new(clock));
    }

    /// Whether a clock is set.
    pub fn has_clock(&self) -> bool {
        self.host.has_clock()
    }

    /// Declares a unit: the text of a `unit` statement without its keyword,
    /// `apple or apples` or `dozen = 12 apples`. Its spellings can then be
    /// used in programs and in later tool signatures. The error's place is
    /// counted in `text`.
    pub fn declare_unit(&mut self, text: &str) -> Result<(), Diagnostic> {
        let decl = parse_unit_body(text, &self.units.unit_names())?;
        self.units
            .declare(&decl, DeclaredBy::Host, self.limits.number_digits)
            .map_err(|e| e.diagnostic(whole(text)))
    }

    /// Declares a tool: `signature` is the text of a `tool` statement
    /// without the word `tool`, `price(item: Text) gives Number`; the
    /// description is the one line shown to whoever writes the program. The
    /// error's place is counted in `signature`.
    ///
    /// A name the library has is `name_taken` (`… is a library function`).
    /// Decision: a name another host tool has is `name_taken` with
    /// `… is built in`, the wording the unit registry gives a spelling the
    /// host already declared; a host declaration has no line to name.
    pub fn declare_tool<F>(
        &mut self,
        signature: &str,
        description: &str,
        function: F,
    ) -> Result<(), Diagnostic>
    where
        F: FnMut(&[Value]) -> Result<Value, ToolError> + 'static,
    {
        let parsed = parse_tool_signature(signature, &self.units.unit_names())?;
        let decl = ToolDecl::new(parsed, description, &self.units)?;
        if self.host.decls().iter().any(|d| d.name() == decl.name()) {
            return Err(
                Diagnostic::at(ErrorKind::NameTaken, decl.signature.name.span, &[])
                    .message(2, &[decl.name()])
                    .hint(0, &[]),
            );
        }
        self.host.add_tool(decl, Box::new(function));
        Ok(())
    }

    /// The tools declared so far, in the order declared.
    pub fn tools(&self) -> Vec<ToolDecl> {
        self.host.decls()
    }

    /// What the checker is given: the session's units, tools, mathematics
    /// library, whether it has a clock, and limits.
    fn scope(&self) -> Scope {
        Scope {
            units: self.units.clone(),
            tools: self.host.decls(),
            math: self.math.is_some(),
            clock: self.host.has_clock(),
            limits: self.limits,
        }
    }

    /// Parses and checks a program.
    fn checked(&self, program_text: &str) -> Result<CheckedProgram, Diagnostic> {
        let program = parse(program_text, &self.units.unit_names())
            .map_err(|d| crate::check::reading_hint(d, program_text))?;
        check(&program, program_text, &self.scope())
    }

    /// Parses and checks a program without running it: what `veri check`
    /// does. Never panics; a bug that unwinds is an `internal` error.
    pub fn check(&self, program_text: &str) -> Result<(), Diagnostic> {
        match catch_unwind(AssertUnwindSafe(|| self.checked(program_text))) {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(d)) => Err(d),
            Err(_) => Err(internal()),
        }
    }

    /// Runs a program: parse, check, evaluate. Always gives a result; a
    /// parse or check error is the result's `error`. Never panics; a bug
    /// that unwinds is an `internal` error.
    ///
    /// The program sees only what the host set; nothing of one run is kept
    /// for the next.
    ///
    /// **Stack.** The run measures the native stack it uses from where it
    /// starts, and stops with `too_deep_calls` past the session's stack
    /// allowance ([`Session::set_stack_allowance`]). The default allowance,
    /// 768 KiB, assumes that the calling thread has a stack of at least 1 MB
    /// (the smallest common one, a Windows main thread) of which the caller
    /// has used little: the rest is the margin for the parts of a run that
    /// follow a check without passing another. A host with a bigger stack may
    /// raise the allowance; one with a smaller stack must lower it.
    pub fn run(&mut self, program_text: &str) -> RunResult {
        let limits = self.limits;
        let allowance = self.stack_allowance;
        let outcome = catch_unwind(AssertUnwindSafe(|| match self.checked(program_text) {
            Ok(checked) => run_with_stack(
                &checked,
                &mut self.host,
                limits,
                self.math.as_deref(),
                allowance,
            ),
            Err(d) => failed(d),
        }));
        outcome.unwrap_or_else(|_| failed(internal()))
    }

    /// Feature `testkit`: [`Session::run`], on the memory meter that releases
    /// at the end of each round when `releases`, or on that of version one,
    /// which never releases; with the memory counted when the run ended, or
    /// `None` when the program did not check.
    #[cfg(any(test, feature = "testkit"))]
    pub fn run_metered(&mut self, program_text: &str, releases: bool) -> (RunResult, Option<u64>) {
        let options = crate::eval::RunOptions {
            stack_allowance: self.stack_allowance,
            releases,
            ..crate::eval::RunOptions::default()
        };
        let limits = self.limits;
        match self.checked(program_text) {
            Ok(checked) => {
                let (r, stats) = crate::eval::run_inner(
                    &checked,
                    &mut self.host,
                    limits,
                    options,
                    self.math.as_deref(),
                );
                (r, Some(stats.memory))
            }
            Err(d) => (failed(d), None),
        }
    }
}

/// The `internal` error.
fn internal() -> Diagnostic {
    Diagnostic::nowhere(ErrorKind::Internal, &[]).hint(0, &[])
}

/// The result of a program that failed before it ran, or whose run
/// unwound.
///
/// Decision: its evidence is `unknown`, since nothing was established; the
/// text form does not print it, and the JSON form carries it.
pub fn failed(error: Diagnostic) -> RunResult {
    RunResult {
        answer: None,
        layout: Layout::Value,
        checks: Vec::new(),
        proves: Vec::new(),
        evidence: Evidence::of_kind(EvidenceKind::Unknown),
        tool_log: Vec::new(),
        clock: None,
        error: Some(error),
        steps_used: 0,
        types: Rc::new(Types::new()),
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_chains;
#[cfg(test)]
mod tests_clock;
#[cfg(test)]
mod tests_stack;

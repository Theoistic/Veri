//! The `MathEngine` trait and the types it exchanges.
//!
//! Trusted for: nothing core verifies. What the engine alone is trusted for
//! is listed in implementation guide section 6.9: the completeness of
//! `solve`, a derivative, and the enclosure of an `estimate`. For `estimate`
//! core checks only that each enclosure is narrow enough for the digits asked
//! for (both bounds truncate to the same N-digit value) before printing it.
//!
//! # The methods
//!
//! `MathEngine` provides estimation, solving and differentiation. Polynomial
//! transformations have default implementations that report unsupported.
//!
//! # The callback
//!
//! [`Cx`] carries the run's budget and a callback into the evaluator
//! ([`Evaluator`]), so the engine can evaluate the parts of an expression it
//! does not handle itself (names bound by `let`, user functions, ordinary
//! library functions, tools) without knowing the interpreter. A part
//! evaluated through the callback is charged as any evaluation is, and its
//! evidence and tool calls count as usual. If the evaluator stops, the
//! engine gets a [`Halt`] and passes it back unopened in
//! [`Unknown::Stopped`]; core then reports the stop as it would anywhere.
//!
//! # Deviation from the sketch of guide section 6.9
//!
//! `estimate_roots` takes one [`Equation`] containing the written sides,
//! the unknown and its interval. It returns enclosures and an optional
//! count of distinct real roots.
//!
//! `solve` returns `Result<SolveOutcome, Unknown>` instead of a bare
//! `SolveOutcome`: a budget can run out inside the engine, and that stop must
//! reach the program like any other. "No method applies" is an `Ok` outcome
//! with [`Completeness::Unknown`].

use crate::budget::{Budget, BudgetError};
use crate::check::{CheckedExpr, Slot};
use crate::eval::Stop;
pub use crate::formula::Symbol;
use crate::formula::{Formula, Interval, Rel};
use crate::num::{Nat, Rat};
use crate::syntax::Span;
use crate::value::Value;

/// Implemented by `math::Engine` and installed by the host
/// (`Session::install_math`).
pub trait MathEngine {
    /// `estimate e to N digits`: bounds on the value of `e`, which reads no
    /// unknown. An exact value is the point enclosure. The bounds must agree
    /// on `digits` digits (guide section 7); core checks that they do, and
    /// bounds that never agree are those of the last working precision.
    fn estimate_value(
        &self,
        e: &CheckedExpr,
        digits: u32,
        cx: &mut Cx<'_>,
    ) -> Result<Enclosure, Unknown>;

    /// `estimate lhs = rhs for x in a..b to N digits`: an enclosure of each
    /// root found in the interval, in rising order, each narrow enough for
    /// `digits` digits. No roots is the answer `no root found in range`.
    fn estimate_roots(
        &self,
        eq: &Equation<'_>,
        digits: u32,
        cx: &mut Cx<'_>,
    ) -> Result<EstimateOutcome, Unknown>;

    /// `solve eq for x` (one relation, one unknown) or `solve [eq1, eq2] for [x, y]` (a
    /// system): the candidates the engine's methods find, and whether they are all the
    /// solutions. The relations are the equations as the program wrote them, unreduced.
    /// No method applies: `Ok` with no candidates and [`Completeness::Unknown`]. `Err` only
    /// for a budget that ran out ([`Unknown::Budget`]) or a stop inside the callback
    /// ([`Unknown::Stopped`]); core reports those as it would anywhere.
    ///
    /// Core verifies every candidate by substitution (guide section 6.9) and trusts only
    /// [`SolveOutcome::completeness`].
    fn solve(
        &self,
        eqs: &[Relation],
        unknowns: &[Symbol],
        cx: &mut Cx<'_>,
    ) -> Result<SolveOutcome, Unknown>;

    /// Bounds on a constant formula whose only symbol is `pi` (`pi * 3`, `sqrt(2) + sqrt(3)`),
    /// at `digits` digits after the point; an exact value is the point enclosure. Core refines
    /// them to decide `round`, `floor`, `ceiling` and the order comparisons (guide section 6.9).
    fn enclose(&self, _f: &Formula, _digits: u64, _cx: &mut Cx<'_>) -> Result<Enclosure, Unknown> {
        Err(Unknown::Unsupported)
    }

    /// Polynomial factors over the rationals, including any scalar.
    fn factor(&self, _f: &Formula, _cx: &mut Cx<'_>) -> Result<Vec<Formula>, Unknown> {
        Err(Unknown::Unsupported)
    }

    /// Partial fractions of a univariate rational function.
    fn partial_fractions(&self, _f: &Formula, _cx: &mut Cx<'_>) -> Result<Formula, Unknown> {
        Err(Unknown::Unsupported)
    }

    /// `differentiate f for x`: the derivative of `f` in `unknown`, by the standard rules.
    /// Core does not verify it, and tidies it before it is used. A formula the rules do not
    /// cover is [`Unknown::Unsupported`].
    fn differentiate(
        &self,
        f: &Formula,
        unknown: Symbol,
        cx: &mut Cx<'_>,
    ) -> Result<Formula, Unknown>;
}

/// One relation of a `solve`: `lhs rel rhs`, both sides as the program wrote them, turned
/// into formulas without reducing them.
#[derive(Clone, Debug)]
pub struct Relation {
    /// The left side.
    pub lhs: Formula,
    /// `=`, `<`, `<=`, `>` or `>=`.
    pub rel: Rel,
    /// The right side.
    pub rhs: Formula,
}

/// The comparison of a [`Condition`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConditionOp {
    /// `!=`, the usual one: a divisor is not zero.
    Ne,
    /// `=`.
    Eq,
    /// `<`.
    Lt,
    /// `<=`.
    Le,
    /// `>`.
    Gt,
    /// `>=`.
    Ge,
}

impl ConditionOp {
    /// The operator as the program writes it.
    pub fn text(self) -> &'static str {
        match self {
            ConditionOp::Ne => "!=",
            ConditionOp::Eq => "=",
            ConditionOp::Lt => "<",
            ConditionOp::Le => "<=",
            ConditionOp::Gt => ">",
            ConditionOp::Ge => ">=",
        }
    }
}

/// A condition on the symbols that a solution depends on, printed after `, if`:
/// `a != 0` is `Condition { lhs: a, op: Ne, rhs: 0 }`. Core prints each side in canonical
/// form; it does not check conditions.
#[derive(Clone, Debug)]
pub struct Condition {
    /// The left side.
    pub lhs: Formula,
    /// The comparison.
    pub op: ConditionOp,
    /// The right side.
    pub rhs: Formula,
}

/// A solution given as values of the unknowns: one solution of one equation (`x = 5`), of a
/// system (`x = 2, y = 1`), a family (`x = -y + 3, for every y`), or every value
/// (`every x`: no values, `free = [x]`).
#[derive(Clone, Debug)]
pub struct Assignment {
    /// The bound unknowns with their values, in the order the program gave the unknowns.
    /// A value is a formula: a number, an exact root (`Formula::from_exact`), or a formula in
    /// the program's other symbols and in the free unknowns.
    pub values: Vec<(Symbol, Formula)>,
    /// The unknowns left free (a family, or every value), in the order given. Every unknown
    /// is either bound or free.
    pub free: Vec<Symbol>,
    /// The conditions the solution depends on (`a != 0`), in the order to print them.
    pub conditions: Vec<Condition>,
}

/// One candidate answer found by the engine.
// The two variants are both common and short-lived; boxing one would only
// make the engine's code longer.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
pub enum Candidate {
    /// Values of the unknowns. Core substitutes them into every relation as written; the
    /// candidate is reported only when every relation holds.
    Values(Assignment),
    /// One interval of the answer to an inequality in one unknown (`x < 2`, `1 <= x <= 4`;
    /// both ends missing is every value). The intervals of one outcome are verified together
    /// with `formula::verify_intervals`, so an outcome that holds any interval holds only
    /// intervals, and they do not overlap. An inequality with no solution is an outcome with
    /// no candidates.
    Interval(Interval),
}

/// Whether the candidates are all the solutions. This is the one part of a `solve` result
/// that core takes on trust (guide section 6.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Completeness {
    /// Every solution is among the candidates (`solved, complete`). With no candidates: there
    /// is no solution.
    Complete,
    /// Other solutions may exist (`solved, partial`).
    Partial,
    /// No method applies (`unknown; no exact method applies, try estimate`). The candidates
    /// are then ignored.
    Unknown,
}

/// What `solve` found: the candidates, in any order (core sorts what it reports), and
/// whether they are complete.
#[derive(Clone, Debug)]
pub struct SolveOutcome {
    /// The candidates; values the method discarded itself are simply left out.
    pub candidates: Vec<Candidate>,
    /// Whether the candidates are all the solutions.
    pub completeness: Completeness,
}

impl SolveOutcome {
    /// The outcome when no method applies.
    pub fn unknown() -> SolveOutcome {
        SolveOutcome {
            candidates: Vec::new(),
            completeness: Completeness::Unknown,
        }
    }
}

/// Bounds on a true value: `lower <= value <= upper`, both exact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Enclosure {
    /// The lower bound.
    pub lower: Rat,
    /// The upper bound.
    pub upper: Rat,
}

impl Enclosure {
    /// The enclosure of an exact value.
    pub fn point(value: Rat) -> Enclosure {
        Enclosure {
            lower: value.clone(),
            upper: value,
        }
    }

    /// `[lower, upper]`; `None` when `lower > upper`.
    pub fn new(lower: Rat, upper: Rat) -> Option<Enclosure> {
        (lower <= upper).then_some(Enclosure { lower, upper })
    }
}

/// The equation of `estimate lhs = rhs for x in a..b`, as the program wrote
/// it.
#[derive(Clone, Copy, Debug)]
pub struct Equation<'a> {
    /// The left side.
    pub lhs: &'a CheckedExpr,
    /// The right side.
    pub rhs: &'a CheckedExpr,
    /// The slot of the unknown `x`, which the sides read
    /// (`CheckedExpr::reads`). The evaluator never binds it.
    pub unknown: Slot,
    /// The unknown's name as written: the symbol that stands for it in a
    /// formula value, such as a named formula `f` in `estimate f = 0 for x
    /// in a..b` (guide section 6.7).
    pub unknown_name: &'a str,
    /// The interval `a..b`, both ends included; its ends are any exact
    /// numbers (guide section 6.3). `a > b` is an empty interval.
    pub range: (&'a Rat, &'a Rat),
}

/// The roots an equation's estimate found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstimateOutcome {
    /// One enclosure per root found, in rising order.
    pub roots: Vec<Enclosure>,
    /// The exact number of real roots in the interval, when the engine can
    /// count them. With `None` the evidence
    /// line ends `; other roots in range not excluded`.
    pub count: Option<Nat>,
}

/// Why the engine gives no result. Core turns each into the error the
/// documents name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unknown {
    /// The evaluator stopped inside the callback: core reports the stop.
    Stopped(Halt),
    /// A budget ran out inside the engine: steps, or a number longer than
    /// the digit limit (`number_too_large`, placed at the `estimate`).
    Budget(BudgetError),
    /// The bounds never agreed on the digits asked for: `cannot_estimate`.
    CannotEstimate,
    /// The expression has a part the engine cannot evaluate over an
    /// interval (a comparison, a user function or a tool applied to the
    /// unknown, …). The documents name no error for it; core reports
    /// `cannot_estimate`.
    Unsupported,
    /// A division by zero in a part that does not depend on the unknown:
    /// `division_by_zero` at the operator.
    DivisionByZero {
        /// The operator `/`.
        at: Span,
    },
    /// The square root of a negative number, in a part that does not depend
    /// on the unknown: `no_exact_root` with the hint for negative numbers.
    NegativeRoot {
        /// The name `sqrt` of the call.
        at: Span,
        /// The call as written: `sqrt(-1)`.
        written: String,
    },
    /// `log` of a number that is not above zero, in a part that does not
    /// depend on the unknown: `invalid_argument`.
    LogOfNonPositive {
        /// The name `log` of the call.
        at: Span,
        /// The argument: its exact value when it has one, else as written.
        found: String,
    },
    /// A formula value inside the estimate still has a symbol other than
    /// the unknown: `symbols_left`.
    SymbolsLeft {
        /// The part whose value is the formula.
        at: Span,
        /// That part as written: `f`.
        written: String,
        /// The symbol, the first in alphabetical order.
        symbol: String,
    },
}

impl From<BudgetError> for Unknown {
    fn from(e: BudgetError) -> Unknown {
        Unknown::Budget(e)
    }
}

impl From<Halt> for Unknown {
    fn from(h: Halt) -> Unknown {
        Unknown::Stopped(h)
    }
}

/// Why the evaluator stopped inside a callback. The engine cannot look
/// inside; it passes the halt back in [`Unknown::Stopped`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Halt(pub(crate) Stop);

/// The evaluator as the engine sees it: implemented by the interpreter
/// (`eval/estimate.rs`), and by test doubles.
pub trait Evaluator {
    /// The run's meter. Every step the engine takes is charged here.
    fn budget(&mut self) -> &mut Budget;

    /// Evaluates `e` exactly in the current frame, as the interpreter would
    /// evaluate it anywhere: a name bound by `let`, a call of a user or
    /// library function or a tool. `e` must not read the unknown.
    fn evaluate(&mut self, e: &CheckedExpr) -> Result<Value, Halt>;
}

/// What a method of the engine is given besides its arguments: the budget
/// and the callback into the evaluator.
pub struct Cx<'a> {
    evaluator: &'a mut dyn Evaluator,
}

impl std::fmt::Debug for Cx<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cx")
    }
}

impl<'a> Cx<'a> {
    /// A context over `evaluator`.
    pub fn new(evaluator: &'a mut dyn Evaluator) -> Cx<'a> {
        Cx { evaluator }
    }

    /// The run's meter.
    pub fn budget(&mut self) -> &mut Budget {
        self.evaluator.budget()
    }

    /// Evaluates `e` through the interpreter (see [`Evaluator::evaluate`]).
    pub fn evaluate(&mut self, e: &CheckedExpr) -> Result<Value, Halt> {
        self.evaluator.evaluate(e)
    }
}

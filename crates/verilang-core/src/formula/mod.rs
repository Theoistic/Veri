//! Formulas: their form, canonical polynomials, tidying, substitution and exact roots.
//!
//! Trusted for: the canonical form of polynomials and their fractions, which `check`, the
//! verification of `solve` and the symbolic `prove` methods rest on; the check of every `solve`
//! candidate by substitution into the equation as written; and exact arithmetic on values of the
//! form `a + b * sqrt(d)` (design document, "The algebra engine" and "Formulas"; implementation
//! guide, sections 6.7 to 6.9). A change to `poly.rs` needs two reviewers (guide section 6.8).
//!
//! - [`Formula`] (`repr.rs`) is an immutable tree of what a program can write in a formula, kept
//!   as it was built. Every traversal is iterative, so a deep formula never overflows the stack,
//!   and every traversal charges the [`Budget`] one step per node it visits.
//! - [`Poly`] and [`RatFun`] (`poly.rs`) are the canonical forms of polynomials in several
//!   symbols with `Rat` coefficients and of their fractions.
//! - [`tidy`], [`simplify`] and [`expand`] (`tidy.rs`) give the forms output.md prints.
//! - [`with_symbol`], [`exact_value`], [`compare_eq`] and [`check_candidate`] (`subst.rs`)
//!   substitute, evaluate, compare and check candidates.
//! - [`ExactReal`] and [`ExactValue`] (`exact.rs`) are exact numbers `a + b * sqrt(d)`.
//!
//! A formula prints with [`formula_text`]: the canonical form when it is a polynomial or a
//! fraction of polynomials, otherwise the tidied form (output.md section 2).

mod bounds;
mod exact;
mod poly;
mod repr;
mod subst;
mod tidy;

#[cfg(test)]
mod tests;

pub use bounds::{SharedBounds, const_bounds, const_bounds_shared, only_pi};
pub use exact::{ExactReal, ExactValue};
pub use poly::{Monomial, Poly, RatFun};
pub use repr::{Formula, Func, Kind, Symbol, print_raw};
pub use subst::{
    Bound, CandidateCheck, Interval, Rel, check_candidate, compare_eq, compare_order,
    differ_by_a_number, exact_value, rational_between, substitute_all, symbols, verify_intervals,
    with_symbol,
};
pub use tidy::{expand, restricts_domain, simplify, simplify_form, tidy};

use crate::budget::{Budget, BudgetError};
use crate::num::NumError;

/// Why a formula operation has no result. The evaluator turns each into its diagnostic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormulaError {
    /// A budget ran out: steps, memory, depth or tool calls.
    Budget(BudgetError),
    /// A division by zero, or zero to a negative power: `division_by_zero`.
    DivisionByZero,
    /// The square root of a negative number: `no_exact_root` with the hint
    /// `a negative number has no real square root`.
    NegativeRoot,
    /// A root or a power with no exact value, such as `2^(1 / 3)`: `no_exact_root`.
    NoExactRoot,
    /// A square root whose radicand is too large to factor within the budget, so its exact form
    /// `k * sqrt(m)` is not found: `no_exact_root` with the message `cannot find the exact form
    /// of …: the number is too large to factor`. Otherwise treated as [`FormulaError::NoExactRoot`].
    Unfactored,
    /// A value outside the form `a + b * sqrt(d)` of algebra, such as `sqrt(2) + sqrt(3)` or a
    /// nested root: `no_exact_root` (output.md section 2, "Formulas and exact roots").
    MixedRoots,
    /// `sin`, `cos`, `exp` or `log` at a value where it has no exact value. Only `sin(0)`,
    /// `cos(0)`, `exp(0)` and `log(1)` have one.
    NoExactValue(Func),
    /// A formula used where a number is needed still has a symbol: `symbols_left`. The symbol
    /// named is the first in alphabetical order.
    SymbolsLeft(Symbol),
    /// A number would have more digits than `Limits::number_digits`, or an exponent is too large
    /// to compute: `number_too_large`.
    TooLarge,
    /// A bug: a state the code never reaches. `internal`.
    Internal,
}

impl From<BudgetError> for FormulaError {
    fn from(e: BudgetError) -> FormulaError {
        match e {
            BudgetError::Digits => FormulaError::TooLarge,
            other => FormulaError::Budget(other),
        }
    }
}

impl From<NumError> for FormulaError {
    fn from(e: NumError) -> FormulaError {
        match e {
            NumError::DivisionByZero => FormulaError::DivisionByZero,
            NumError::NoExactRoot => FormulaError::NoExactRoot,
            NumError::TooLarge => FormulaError::TooLarge,
            NumError::InvalidText => FormulaError::Internal,
        }
    }
}

impl FormulaError {
    /// Whether the error is about the value (a zero divisor, a missing exact root, a symbol left)
    /// rather than a limit or a bug. Tidying keeps a constant part unfolded on such an error.
    pub fn is_value_error(&self) -> bool {
        !matches!(
            self,
            FormulaError::Budget(_) | FormulaError::TooLarge | FormulaError::Internal
        )
    }
}

/// The text of a formula as output.md section 2 prints it: the canonical form when the formula,
/// once tidied, is a polynomial or a fraction of polynomials (`-2 * x + 10`, `(c - b) / a`),
/// otherwise the tidied formula (`sin(x) + 1`). Charges one step per node visited.
pub fn formula_text(f: &Formula, budget: &mut Budget) -> Result<String, FormulaError> {
    formula_text_form(f, budget).map(|(t, _)| t)
}

/// [`formula_text`], and whether that text is the canonical form of a polynomial or a fraction
/// of polynomials that still has a symbol: then two formulas that print differently are
/// different values, and neither is a number.
pub fn formula_text_form(f: &Formula, budget: &mut Budget) -> Result<(String, bool), FormulaError> {
    let (s, canonical) = simplify_form(f, budget)?;
    let canonical = canonical && s.has_symbols();
    Ok((print_raw(&s, budget)?, canonical))
}

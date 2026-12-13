//! Unknown in a denominator: multiply through, solve the resulting polynomial, discard the
//! values that make a denominator zero.
//!
//! Table row "Unknown in a denominator | … | As for the resulting polynomial | A1". The sides
//! are fractions of polynomials and some written denominator holds the unknown. `lhs - rhs` is
//! reduced to `N / D`; the candidates are the real roots of `N` ([`super::cleared_roots`]),
//! less those that make a denominator written in the equation zero. The method discards those
//! itself, as the table says, so they are not listed as rejected; the corpus case
//! `solve-denominator-discarded` (`x^2 / (x - 1) = 1 / (x - 1)`, whose comment reads "the method
//! itself discards x = 1 … so it is not listed") needs this reading rather than leaving them
//! to core's check (guide section 6.7).
//!
//! Completeness is that of the resulting polynomial: `Complete` when `N` has degree 2 or less
//! with numeric coefficients. A higher degree (stage A2), symbols around the unknown (an answer
//! would need conditions this module does not derive), or an `N` that is zero, so that every
//! value where the equation is defined solves it (an answer "every x except …" that the
//! documents do not show), is `unknown`.

use verilang_core::budget::Budget;
use verilang_core::engine::{Relation, SolveOutcome};
use verilang_core::formula::{Formula, Symbol};

use super::{Fail, R, cleared_roots, complete_values};

/// Solves `lhs = rhs` (already with constants folded) for `x`; `rel` is the relation as
/// written, whose denominators decide what is discarded.
pub(super) fn solve(
    lhs: &Formula,
    rhs: &Formula,
    rel: &Relation,
    x: &Symbol,
    budget: &mut Budget,
) -> R<SolveOutcome> {
    match cleared_roots(lhs, rhs, rel, x, budget)? {
        Some(values) => Ok(complete_values(x, &values)),
        None => Err(Fail::NoMethod),
    }
}

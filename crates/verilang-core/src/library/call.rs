//! How the interpreter calls a library function.
//!
//! The checker resolves a call to a row of [`FUNCTIONS`] and an overload
//! (`library::resolve_call`). The evaluator then calls [`call`] with the
//! argument values. Each section of library.md has one file, and each file
//! offers the same two functions:
//!
//! ```text
//! pub(super) fn call(name: &str, row: usize, overload: usize, args: &[Value],
//!                    cx: &mut LibCx<'_>) -> Option<Result<Value, LibError>>
//! pub(super) fn precheck(name: &str, row: usize, args: &[Option<Value>])
//!                    -> Option<LiteralProblem>
//! ```
//!
//! `call` returns `None` for a function the file does not hold. `precheck`
//! returns the error the call would raise, when that can be decided from the
//! literal arguments alone (`Some` entries); it must agree with `call`.
//!
//! What each side charges:
//!
//! - The evaluator charges the call node, the library cost of the function
//!   (implementation-guide.md section 6.5: one step, one per item given and
//!   returned, or the function's own cost from the table), and the memory of
//!   the result. It also checks the arguments against the declared types and
//!   the result's digits.
//! - The function charges the number costs of each operation its definition
//!   in library.md performs, through `cx.budget`, and checks the digits of
//!   every number it builds on the way.

use super::precheck::LiteralProblem;
use super::table::FUNCTIONS;
use super::unit::UnitRegistry;
use super::{algebra, calendar, collection, number, text};
use crate::budget::{Budget, BudgetError, Limits};
use crate::syntax::ErrorKind;
use crate::types::Types;
use crate::value::Value;

/// What a library function may use besides its arguments.
pub struct LibCx<'a> {
    /// The run's meter, for number costs and digit checks.
    pub budget: &'a mut Budget,
    /// The limits of the run.
    pub limits: Limits,
    /// The named types, for printing values and enumerating a type.
    pub types: &'a Types,
    /// The units, for functions that build or read quantities.
    pub units: &'a UnitRegistry,
}

/// Why a library call did not give a value.
#[derive(Clone, Debug)]
pub enum LibError {
    /// A budget ran out.
    Budget(BudgetError),
    /// The call is an error of the program: the kind, the message with its
    /// fill-ins, the hint, and the argument it points at, if any. The
    /// evaluator adds the place.
    Problem(LiteralProblem),
}

impl From<BudgetError> for LibError {
    fn from(error: BudgetError) -> LibError {
        LibError::Budget(error)
    }
}

impl From<LiteralProblem> for LibError {
    fn from(problem: LiteralProblem) -> LibError {
        LibError::Problem(problem)
    }
}

/// The result of a library call.
pub type LibResult = Result<Value, LibError>;

/// Calls the library function at `row` of [`FUNCTIONS`], in the form
/// `overload`, with these argument values.
pub fn call(row: usize, overload: usize, args: &[Value], cx: &mut LibCx<'_>) -> LibResult {
    let Some(function) = FUNCTIONS.get(row) else {
        return Err(no_file("a library function"));
    };
    let name = function.name;
    if let Some(result) = number::call(name, row, overload, args, cx) {
        return result;
    }
    if let Some(result) = text::call(name, row, overload, args, cx) {
        return result;
    }
    if let Some(result) = collection::call(name, row, overload, args, cx) {
        return result;
    }
    if let Some(result) = calendar::call(name, row, overload, args, cx) {
        return result;
    }
    if let Some(result) = algebra::call(name, row, overload, args, cx) {
        return result;
    }
    Err(no_file(name))
}

/// The literal rules of the function at `row`: see the module comment.
pub(super) fn precheck_by_file(row: usize, args: &[Option<Value>]) -> Option<LiteralProblem> {
    let name = FUNCTIONS.get(row)?.name;
    number::precheck(name, row, args)
        .or_else(|| text::precheck(name, row, args))
        .or_else(|| collection::precheck(name, row, args))
        .or_else(|| calendar::precheck(name, row, args))
        .or_else(|| algebra::precheck(name, row, args))
}

/// The error for a row no file holds: `internal`, a bug in the interpreter
/// (`every_row_has_a_file` checks that no row of the table reaches it).
fn no_file(name: &str) -> LibError {
    LibError::Problem(LiteralProblem::new(
        ErrorKind::Internal,
        vec![format!("{name} has no implementation")],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::{Budget, Limits};
    use crate::library::UnitRegistry;
    use crate::types::Types;

    /// Every row of the table is handled by one of the files: called with
    /// no arguments, none gives the error of a row no file holds.
    #[test]
    fn every_row_has_a_file() {
        let types = Types::new();
        let units = UnitRegistry::new();
        for (row, f) in FUNCTIONS.iter().enumerate() {
            let mut budget = Budget::new(Limits::default());
            let mut cx = LibCx {
                budget: &mut budget,
                limits: Limits::default(),
                types: &types,
                units: &units,
            };
            if let Err(LibError::Problem(p)) = call(row, 0, &[], &mut cx) {
                assert!(
                    !p.fills.iter().any(|s| s.contains("has no implementation")),
                    "{} (row {row}) has no file",
                    f.name
                );
            }
        }
    }
}

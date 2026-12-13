//! The method behind `differentiate` (algebra stage A1): the standard rules
//! ([`diff`](self::diff)). Core does not verify a derivative (guide section 6.9), so the
//! result rests on these rules; the tests check them against a reference set and against
//! exact difference quotients.

mod diff;

#[cfg(test)]
mod tests;

use crate::engine::{Cx, Unknown};
use crate::formula::{Formula, Symbol};

use crate::math::algebra::Fail;

pub(crate) use diff::derivative;

/// `differentiate f for x`: the derivative of `f` in `unknown`, untidied (the interpreter tidies it). A
/// budget that runs out is [`Unknown::Budget`]; a formula the rules do not cover is
/// [`Unknown::Unsupported`].
pub fn differentiate(f: &Formula, unknown: &Symbol, cx: &mut Cx<'_>) -> Result<Formula, Unknown> {
    match derivative(f, unknown, cx.budget()) {
        Ok(d) => Ok(d),
        Err(Fail::Budget(e)) => Err(Unknown::Budget(e)),
        Err(Fail::NoMethod) => Err(Unknown::Unsupported),
    }
}

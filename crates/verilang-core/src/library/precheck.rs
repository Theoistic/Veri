//! Library errors decided from literal arguments, reported before the program
//! runs (implementation guide section 6.1; output.md section 5).
//!
//! A literal, for this rule, is a `NUMBER`, a `TEXT`, or `-` followed by a
//! `NUMBER` (implementation guide section 5.3). The checker passes one
//! `Option<Value>` per argument: `Some` for a literal, `None` otherwise.
//!
//! Two parts:
//!
//! - [`check_literals`] does what follows from the signature alone: a literal
//!   that is not whole where `Whole` is expected is `not_a_whole_number`, and
//!   a negative literal where `Nat` is expected is `invalid_argument`;
//!   wholeness is checked first. It then calls [`precheck`].
//! - [`precheck`] is the hook for each function's own rules (`factors(0)`,
//!   `date(2026, 2, 30)`, …). It returns `None` for now; the library agents
//!   fill it in beside each function, so that the error a literal argument
//!   would raise when the program runs is raised by the checker instead, with
//!   the same wording.
//!
//! The same wholeness rule applies to literals passed to a `define` or a tool
//! with a `Nat` or `Int` parameter, and to a literal returned where a
//! definition's result is `Nat` or `Int`: [`whole_literal_problem`].

use crate::syntax::{Diagnostic, ErrorKind, Span};
use crate::types::{Type, Types};
use crate::value::Value;

use super::signature::{SigType, signatures};

/// What `invalid_argument` says a `Nat` needs (output.md section 5).
pub const NAT_NEEDS: &str = "a whole number of at least 0";

/// An error found from literal arguments: the kind, the message and its
/// fill-ins, the hint if any, and the argument it points at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiteralProblem {
    /// The kind of error.
    pub kind: ErrorKind,
    /// Which of the kind's messages, from 0.
    pub message: usize,
    /// The fill-ins of the message, in order.
    pub fills: Vec<String>,
    /// Which of the kind's hints, with its fill-ins, if one is given.
    pub hint: Option<(usize, Vec<String>)>,
    /// The argument the error points at, from 0; `None` for the function
    /// name, where an error about a call points (output.md section 5).
    pub arg: Option<usize>,
}

impl LiteralProblem {
    /// The error with the kind's first message.
    pub fn new(kind: ErrorKind, fills: Vec<String>) -> LiteralProblem {
        LiteralProblem {
            kind,
            message: 0,
            fills,
            hint: None,
            arg: None,
        }
    }

    /// Fills `no_exact_root` with the call as written, `written` being its
    /// canonical print (output.md section 5: "`no_exact_root` fills in the
    /// expression as written"); the library builds it from the values, which
    /// is right only for literal arguments. Any other kind is unchanged.
    pub fn written_as(mut self, written: &str) -> LiteralProblem {
        if self.kind == ErrorKind::NoExactRoot {
            for f in &mut self.fills {
                *f = written.to_string();
            }
            if let Some((_, hint_fills)) = &mut self.hint {
                for f in hint_fills {
                    *f = written.to_string();
                }
            }
        }
        self
    }

    /// The diagnostic: at the argument it names, from `arg_spans`, or at
    /// `call`, the function name.
    pub fn diagnostic(&self, call: Span, arg_spans: &[Span]) -> Diagnostic {
        let span = self
            .arg
            .and_then(|i| arg_spans.get(i).copied())
            .unwrap_or(call);
        let fills: Vec<&str> = self.fills.iter().map(String::as_str).collect();
        let mut d = Diagnostic::at(self.kind, span, &[]).message(self.message, &fills);
        if let Some((n, hint_fills)) = &self.hint {
            let hint_fills: Vec<&str> = hint_fills.iter().map(String::as_str).collect();
            d = d.hint(*n, &hint_fills);
        }
        d
    }
}

/// The literal checks of one library call: the part that follows from the
/// signature of the form chosen (row `row` of the table), then [`precheck`].
pub fn check_literals(row: usize, args: &[Option<Value>], types: &Types) -> Option<LiteralProblem> {
    let sig = signatures().iter().find(|s| s.row == row)?;
    for (i, arg) in args.iter().enumerate() {
        let param = if sig.variadic {
            sig.params.get(i).or_else(|| sig.params.last())
        } else {
            sig.params.get(i)
        };
        let (Some((_, param)), Some(value)) = (param, arg) else {
            continue;
        };
        let expected = match param {
            SigType::Whole => Type::Int,
            _ => continue,
        };
        if let Some(problem) = whole_literal_problem(sig.name, &expected, value, types) {
            return Some(problem);
        }
    }
    precheck(row, args)
}

/// The check of a literal `value` passed or returned where `expected` is
/// `Int` or `Nat`: not whole is `not_a_whole_number` (`f needs a whole
/// number, found 1.5`), and negative for a `Nat` is `invalid_argument` (`f
/// needs a whole number of at least 0, found -1`). `what` names the function.
pub fn whole_literal_problem(
    what: &str,
    expected: &Type,
    value: &Value,
    types: &Types,
) -> Option<LiteralProblem> {
    let Value::Number(n) = value else {
        return None;
    };
    if !matches!(expected, Type::Int | Type::Nat) {
        return None;
    }
    let found = value.full_text(types);
    if !n.is_whole() {
        return Some(LiteralProblem::new(
            ErrorKind::NotAWholeNumber,
            vec![what.to_string(), found],
        ));
    }
    if matches!(expected, Type::Nat) && n.is_negative() {
        return Some(LiteralProblem::new(
            ErrorKind::InvalidArgument,
            vec![what.to_string(), NAT_NEEDS.to_string(), found],
        ));
    }
    None
}

/// The hook for each function's own literal rules: `row` is the form's row
/// in the table, `args` one entry per argument, `Some` for a literal. Returns
/// the error the call would raise when the program runs, if it can be decided
/// from the literals alone.
/// Each file of the library holds the rules of its own functions.
pub fn precheck(row: usize, args: &[Option<Value>]) -> Option<LiteralProblem> {
    super::call::precheck_by_file(row, args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::FUNCTIONS;
    use crate::num::Rat;

    fn row_of(signature: &str) -> usize {
        FUNCTIONS
            .iter()
            .position(|f| f.signature == signature)
            .expect("a row")
    }

    fn num(text: &str) -> Option<Value> {
        Some(Value::Number(
            Rat::parse_literal(text, 100).expect("a number"),
        ))
    }

    #[test]
    fn a_literal_that_is_not_whole_is_refused_where_whole_is_expected() {
        let row = row_of("gcd(a: Whole, b: Whole)");
        let p = check_literals(row, &[num("2.5"), num("5")], &Types::new()).expect("a problem");
        let d = p.diagnostic(Span::new(7, 10), &[]);
        assert_eq!(d.message, "gcd needs a whole number, found 2.5");
        assert_eq!(d.span, Some(Span::new(7, 10)));
        assert!(check_literals(row, &[num("2"), None], &Types::new()).is_none());
    }

    #[test]
    fn wholeness_comes_before_the_sign() {
        let types = Types::new();
        let minus = Value::Number(Rat::parse_literal("1.5", 10).expect("n").neg());
        let p = whole_literal_problem("f", &Type::Nat, &minus, &types).expect("a problem");
        assert_eq!(p.kind, ErrorKind::NotAWholeNumber);
        let minus_one = Value::Number(Rat::from_i64(-1));
        let p = whole_literal_problem("f", &Type::Nat, &minus_one, &types).expect("a problem");
        assert_eq!(
            p.diagnostic(Span::new(0, 1), &[]).message,
            "f needs a whole number of at least 0, found -1"
        );
        assert!(whole_literal_problem("f", &Type::Int, &minus_one, &types).is_none());
        assert!(whole_literal_problem("f", &Type::Number, &minus, &types).is_none());
    }

    #[test]
    fn the_hook_says_nothing_yet() {
        for row in 0..FUNCTIONS.len() {
            assert!(precheck(row, &[None, None]).is_none());
        }
    }
}

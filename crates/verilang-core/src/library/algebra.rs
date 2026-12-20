//! The library's formula functions: library.md section 6, "Formulas".
//!
//! `expand` and `simplify` are core functions and need no mathematics library
//! (implementation guide section 6.7). `sqrt`, `abs`, `sin`, `cos`, `exp` and
//! `log` given a formula stay as written inside it (the tree keeps the call);
//! the formula prints as `simplify` tidies it. `solution(s)` gives the one
//! exact, unconditional solution of a `solve`, and `solution(s, x)` the value of the
//! unknown `x` in it.
//!
//! Each function charges the steps of the formula code it calls (one per node
//! visited) through `cx.budget`, and the memory of the nodes it builds
//! (implementation guide section 6.5: 16 per node plus the numbers); the
//! evaluator charges the value itself.
//!
//! **Choices where the documents are silent:** `solution` fills its
//! `invalid_argument` with the number of solutions when there are not exactly
//! one (`found 2`, `found 0`), with `unknown` for a `solve` with no exact
//! method, and otherwise with the one solution as printed
//! (`found x = b / a, if a != 0`).

use super::call::{LibCx, LibError};
use super::precheck::LiteralProblem;
use super::table::FUNCTIONS;
use crate::budget::BudgetError;
use crate::formula::{Formula, FormulaError, Func, Kind, expand, restricts_domain, simplify};
use crate::syntax::{Delivery, ErrorKind};
use crate::value::{Value, as_formula, formula_value};

/// What `solution` needs (output.md section 5 writes the message out).
const SOLUTION_NEEDS: &str = "one exact, unconditional solution";

/// What the second argument of `solution(s, x)` must be.
const SOLUTION_UNKNOWN: &str = "one of the unknowns of the solve";

/// Calls the function `name` if this file holds it: the rows of section 6.
pub(super) fn call(
    name: &str,
    row: usize,
    _overload: usize,
    args: &[Value],
    cx: &mut LibCx<'_>,
) -> Option<Result<Value, LibError>> {
    if !FUNCTIONS
        .get(row)
        .is_some_and(|f| f.name == name && f.delivery == Delivery::Algebra)
    {
        return None;
    }
    let result = match name {
        "expand" => reduce(args, cx, expand),
        "simplify" => reduce(args, cx, simplify),
        "solution" => solution(name, args, cx),
        other => apply(Func::from_name(other)?, args, cx),
    };
    Some(result)
}

/// The literal rules of section 6: none can be broken by literals alone
/// (`sin(1)` is refused by the signature check as `not_a_number_here`).
pub(super) fn precheck(
    _name: &str,
    _row: usize,
    _args: &[Option<Value>],
) -> Option<LiteralProblem> {
    None
}

/// A bug: an argument of a type the checker does not let through.
fn internal() -> LibError {
    LibError::Problem(LiteralProblem::new(ErrorKind::Internal, Vec::new()))
}

/// A formula error of a section 6 function as a library error.
pub(super) fn formula_error(e: FormulaError) -> LibError {
    match e {
        FormulaError::Budget(b) => LibError::Budget(b),
        FormulaError::TooLarge => LibError::Budget(BudgetError::Digits),
        FormulaError::DivisionByZero => {
            LibError::Problem(LiteralProblem::new(ErrorKind::DivisionByZero, Vec::new()))
        }
        _ => internal(),
    }
}

/// The argument as a formula.
fn formula_arg(args: &[Value]) -> Result<Formula, LibError> {
    args.first().and_then(as_formula).ok_or_else(internal)
}

/// The value of a new formula, its nodes charged to memory.
fn new_formula(f: Formula, cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    cx.budget.charge_memory(f.memory_bytes())?;
    formula_value(f, cx.budget).map_err(formula_error)
}

/// `expand(f)` or `simplify(f)`.
fn reduce(
    args: &[Value],
    cx: &mut LibCx<'_>,
    how: fn(&Formula, &mut crate::budget::Budget) -> Result<Formula, FormulaError>,
) -> Result<Value, LibError> {
    let f = formula_arg(args)?;
    let r = how(&f, cx.budget).map_err(formula_error)?;
    let keep = restricts_domain(&f, cx.budget).map_err(formula_error)?;
    let v = new_formula(r, cx)?;
    // A cancelled divisor still excludes its zeros: keep the formula as
    // written for later substitution, as `partial_fractions` does.
    match &v {
        Value::Formula(g) if keep => Ok(Value::Formula(std::rc::Rc::new(
            crate::value::FormulaValue::with_text_of(f, g),
        ))),
        _ => Ok(v),
    }
}

/// `sqrt(f)`, `abs(f)`, `sin(f)`, `cos(f)`, `exp(f)`, `log(f)`: the call kept
/// in the formula. One new node.
fn apply(func: Func, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let f = formula_arg(args)?;
    let r = Formula::call(func, f);
    formula_value(r, cx.budget).map_err(formula_error)
}

/// `solution(s)`: the one exact, unconditional solution; `solution(s, x)`: the value of the
/// unknown `x` in it.
fn solution(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let Some(Value::Solutions(s)) = args.first() else {
        return Err(internal());
    };
    let unknown = match args.get(1) {
        None => None,
        Some(v) => match as_formula(v).ok_or_else(internal)?.kind() {
            Kind::Sym(x) if s.unknowns.contains(x) => Some(x.clone()),
            _ => {
                return Err(LibError::Problem(LiteralProblem::new(
                    ErrorKind::InvalidArgument,
                    vec![
                        name.to_string(),
                        SOLUTION_UNKNOWN.to_string(),
                        v.full_text(cx.types),
                    ],
                )));
            }
        },
    };
    let found = if s.unknown {
        "unknown".to_string()
    } else {
        match s.items.as_slice() {
            [one] => match &unknown {
                None => match one.sole_value() {
                    Some(v) if s.unknowns.len() == 1 => return Ok(v.clone()),
                    _ => one.printed.to_string(),
                },
                Some(x) => match one.values.iter().find(|(u, _)| u == x) {
                    Some((_, v @ (Value::Number(_) | Value::Exact(_))))
                        if one.free.is_empty() && one.conditions.is_empty() =>
                    {
                        return Ok(v.clone());
                    }
                    _ => one.printed.to_string(),
                },
            },
            many => many.len().to_string(),
        }
    };
    Err(LibError::Problem(LiteralProblem::new(
        ErrorKind::InvalidArgument,
        vec![name.to_string(), SOLUTION_NEEDS.to_string(), found],
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::{Budget, Limits};
    use crate::formula::Symbol;
    use crate::library::UnitRegistry;
    use crate::types::Types;
    use crate::value::{SolutionItem, Solutions};
    use std::rc::Rc;

    fn row(sig: &str) -> usize {
        FUNCTIONS
            .iter()
            .position(|f| f.signature == sig)
            .expect("a row")
    }

    fn run(sig: &str, args: &[Value]) -> Result<Value, LibError> {
        let mut budget = Budget::new(Limits::DEFAULT);
        let types = Types::new();
        let units = UnitRegistry::new();
        let mut cx = LibCx {
            budget: &mut budget,
            limits: Limits::DEFAULT,
            types: &types,
            units: &units,
        };
        let r = row(sig);
        let name = FUNCTIONS.get(r).map(|f| f.name).unwrap_or("");
        call(name, r, 0, args, &mut cx).expect("held here")
    }

    fn formula(f: Formula) -> Value {
        let mut b = Budget::new(Limits::DEFAULT);
        formula_value(f, &mut b).expect("prints")
    }

    fn x() -> Formula {
        Formula::symbol(Symbol::new("x"))
    }

    fn text(v: &Value) -> String {
        v.full_text(&Types::new())
    }

    #[test]
    fn expand_and_simplify_print_as_output_md_shows() {
        let sq = Formula::pow(Formula::plus(x(), Formula::int(1)), Formula::int(2));
        let v = run("expand(f: Formula)", &[formula(sq)]).expect("ok");
        assert_eq!(text(&v), "x^2 + 2 * x + 1");
        let frac = Formula::over(
            Formula::minus(Formula::pow(x(), Formula::int(2)), Formula::int(1)),
            Formula::minus(x(), Formula::int(1)),
        );
        let v = run("simplify(f: Formula)", &[formula(frac)]).expect("ok");
        assert_eq!(text(&v), "x + 1");
        // A number is a formula.
        let v = run("expand(f: Formula)", &[Value::int(3)]).expect("ok");
        assert_eq!(text(&v), "3");
    }

    #[test]
    fn functions_stay_in_the_formula() {
        let v = run("sin(f: Formula)", &[formula(x())]).expect("ok");
        assert_eq!(text(&v), "sin(x)");
        let v = run("sqrt(f: Formula)", &[formula(x())]).expect("ok");
        assert_eq!(text(&v), "sqrt(x)");
        let v = run("log(f: Formula)", &[formula(x())]).expect("ok");
        assert_eq!(text(&v), "log(x)");
    }

    fn solutions(items: Vec<SolutionItem>, unknown: bool) -> Value {
        Value::Solutions(Rc::new(Solutions {
            unknowns: vec![Symbol::new("x")],
            system: false,
            unknown,
            items,
        }))
    }

    fn item(printed: &str, v: Value, conditions: Vec<&str>) -> SolutionItem {
        SolutionItem {
            printed: Rc::from(printed),
            values: vec![(Symbol::new("x"), v)],
            free: Vec::new(),
            conditions: conditions.into_iter().map(Rc::from).collect(),
        }
    }

    fn message(r: Result<Value, LibError>) -> String {
        match r {
            Err(LibError::Problem(p)) => p.diagnostic(crate::syntax::Span::new(0, 1), &[]).message,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn solution_gives_the_one_exact_solution() {
        let one = solutions(vec![item("x = 5", Value::int(5), vec![])], false);
        assert_eq!(
            run("solution(s: Solutions)", &[one]).ok(),
            Some(Value::int(5))
        );
        let two = solutions(
            vec![
                item("x = -2", Value::int(-2), vec![]),
                item("x = 2", Value::int(2), vec![]),
            ],
            false,
        );
        assert_eq!(
            message(run("solution(s: Solutions)", &[two])),
            "solution needs one exact, unconditional solution, found 2"
        );
        let none = solutions(vec![], false);
        assert_eq!(
            message(run("solution(s: Solutions)", &[none])),
            "solution needs one exact, unconditional solution, found 0"
        );
        let unknown = solutions(vec![], true);
        assert_eq!(
            message(run("solution(s: Solutions)", &[unknown])),
            "solution needs one exact, unconditional solution, found unknown"
        );
        let cond = solutions(
            vec![item("x = b / a, if a != 0", formula(x()), vec!["a != 0"])],
            false,
        );
        assert_eq!(
            message(run("solution(s: Solutions)", &[cond])),
            "solution needs one exact, unconditional solution, found x = b / a, if a != 0"
        );
    }

    #[test]
    fn solution_of_one_unknown_reads_a_system() {
        let sym = |n: &str| formula(Formula::symbol(Symbol::new(n)));
        let pair = |items: Vec<SolutionItem>| {
            Value::Solutions(Rc::new(Solutions {
                unknowns: vec![Symbol::new("a"), Symbol::new("b")],
                system: true,
                unknown: false,
                items,
            }))
        };
        let one = SolutionItem {
            printed: Rc::from("a = 2, b = 1"),
            values: vec![
                (Symbol::new("a"), Value::int(2)),
                (Symbol::new("b"), Value::int(1)),
            ],
            free: Vec::new(),
            conditions: Vec::new(),
        };
        let sig = "solution(s: Solutions, x: Formula)";
        let fit = pair(vec![one.clone()]);
        assert_eq!(run(sig, &[fit.clone(), sym("a")]).ok(), Some(Value::int(2)));
        assert_eq!(run(sig, &[fit.clone(), sym("b")]).ok(), Some(Value::int(1)));
        assert_eq!(
            message(run(sig, &[fit.clone(), sym("c")])),
            "solution needs one of the unknowns of the solve, found c"
        );
        assert_eq!(
            message(run(sig, &[fit, Value::int(3)])),
            "solution needs one of the unknowns of the solve, found 3"
        );
        assert_eq!(
            message(run(sig, &[pair(vec![one.clone(), one]), sym("a")])),
            "solution needs one exact, unconditional solution, found 2"
        );
        assert_eq!(
            message(run(sig, &[pair(Vec::new()), sym("a")])),
            "solution needs one exact, unconditional solution, found 0"
        );
    }
}

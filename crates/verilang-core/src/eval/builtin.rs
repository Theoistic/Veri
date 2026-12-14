//! Dispatch into `library`.
//!
//! Who charges what is stated in `library/call.rs`: the evaluator charges the
//! call node, the library cost of the function (implementation guide section
//! 6.5) and the memory of the result, checks the arguments against their
//! declared types (done with every call's arguments, in `call.rs`) and the
//! digits of a number result; the function charges the number costs of the
//! operations it performs.

use crate::budget::steps;

use crate::check::{Call, CheckedExpr};
use crate::evidence::Evidence;
use crate::library::{Cost, FUNCTIONS, LibCx, LibError, LiteralProblem, call as library_call};
use crate::syntax::Span;
use crate::syntax::{Diagnostic, ErrorKind};
use crate::types::Type;
use crate::value::{Value, item_count};

use super::{Ev, Interp, Out, Stop, internal};

/// The library cost of a call, charged before it: the fixed part and the
/// items given for the ordinary cost, or the function's own cost.
fn cost_before(cost: Cost, args: &[Value]) -> u64 {
    let first = args.first();
    match cost {
        Cost::Standard => {
            let given = args
                .iter()
                .fold(0u64, |sum, a| sum.saturating_add(item_count(a)));
            steps::library(given, 0)
        }
        Cost::Sort => steps::sort(first.map_or(0, item_count)),
        Cost::IsPrime => {
            let digits = match first {
                Some(Value::Number(n)) => n.numer().decimal_digits(),
                _ => 0,
            };
            steps::is_prime(digits)
        }
        Cost::Factors => {
            let root = match first {
                Some(Value::Number(n)) => {
                    n.numer().magnitude().isqrt().to_u64().unwrap_or(u64::MAX)
                }
                _ => 0,
            };
            steps::factors(root)
        }
    }
}

/// The function whose empty quantity form the evaluator answers.
const SUM: &str = "sum";

/// A library error at the call: at the argument it names or the function
/// name. The hint of `missing_key`, `test with: m contains "b"`, shows the
/// two arguments as written, which only the evaluator has.
fn self_problem(e: &CheckedExpr, call: &Call, p: LiteralProblem) -> Stop {
    let mut p = p.written_as(&e.print());
    let spans: Vec<Span> = call.args.iter().map(|a| a.expr.span).collect();
    if p.kind == ErrorKind::MissingKey
        && let Some((_, fills)) = &mut p.hint
        && fills.is_empty()
    {
        *fills = call.args.iter().map(|a| a.expr.print()).collect();
    }
    p.diagnostic(call.name.span, &spans).into()
}

impl Interp<'_> {
    /// `today()` or `now()`, its library cost charged: the date or the
    /// moment of the host's clock, read on the first such call of the run
    /// and kept for the rest of it, so that every call sees one reading.
    /// The value is `observed`, from the clock, like a tool's result; the
    /// read is logged for the evidence line but is not a tool call, and the
    /// tool-call budget does not count it.
    fn call_clock(&mut self, name: &str, at: Span, ev: Ev) -> Out {
        let reading = match &self.clock {
            Some(r) => r.clone(),
            None => {
                let Some(r) = self.host.read_clock() else {
                    // The checker refuses the call when the host has no
                    // clock; this is the same error.
                    return Err(Diagnostic::at(ErrorKind::NoClock, at, &[name])
                        .hint(0, &[])
                        .into());
                };
                self.clock = Some(r.clone());
                r
            }
        };
        self.log.record_clock();
        let m = reading.moment();
        let v = if name == "today" {
            let (y, mo, d) = m.date();
            Value::Date(y, mo, d)
        } else {
            Value::Moment(std::rc::Rc::new(m.clone()))
        };
        self.charge_deep(&v, at)?;
        Ok((
            v,
            ev.combined(&Ev::from_evidence(Evidence::observed_clock())),
        ))
    }

    /// A call of the library function at `row`, form `overload`, with
    /// checked arguments.
    pub(super) fn call_library(
        &mut self,
        e: &CheckedExpr,
        call: &Call,
        row: usize,
        overload: usize,
        args: Vec<Value>,
        ev: Ev,
    ) -> Out {
        let Some(function) = FUNCTIONS.get(row) else {
            return Err(internal("a library row that does not exist"));
        };
        self.charge(cost_before(function.cost, &args))?;
        if function.clock {
            return self.call_clock(function.name, call.name.span, ev);
        }
        // A mixed radical may still be a formula at a numeric call site.
        // Preserve supported symbolic operations. Other numeric routines
        // must fail with a user diagnostic before dispatch.
        if let [Value::Formula(f)] = args.as_slice()
            && matches!(function.name, "sqrt" | "abs")
            && let Some(func) = crate::formula::Func::from_name(function.name)
        {
            let value = self.new_formula(
                crate::formula::Formula::call(func, f.formula().clone()),
                e,
                call.name.span,
            )?;
            return Ok((value, ev));
        }
        let mut args = args;
        for (arg, checked) in args.iter_mut().zip(&call.args) {
            if (checked.check.expected.is_numeric()
                || matches!(function.name, "sum" | "product" | "min" | "max"))
                && super::formula::has_formula(arg)
            {
                *arg = self.numbers_in(
                    arg.clone(),
                    &checked.check.expected,
                    &checked.expr,
                    call.name.span,
                )?;
            }
        }
        let program = self.program;
        let types = self.types.clone();
        let limits = *self.budget.limits();
        let mut cx = LibCx {
            budget: &mut self.budget,
            limits,
            types: &types,
            units: &program.units,
        };
        let empty_sum = (function.name == SUM && args.first().is_some_and(|a| item_count(a) == 0))
            .then_some(&e.ty)
            .and_then(|t| match t {
                Type::Quantity(d) => Some(d.clone()),
                _ => None,
            });
        let result = match empty_sum {
            // `sum` of an empty list of quantities is 0 in the base unit of
            // the kind (library.md section 2). The kind is in the call's
            // type, which only the evaluator has.
            Some(d) => crate::library::empty_quantity_sum(&d),
            None => library_call(row, overload, &args, &mut cx),
        }
        .map_err(|err| match err {
            LibError::Budget(e) => Stop::Budget(e, Some(call.name.span)),
            LibError::Problem(p) => self_problem(e, call, p),
        });
        if crate::budget::walk::spent() {
            // A walk over a value used up the walk meter: no result.
            return Err(Stop::Budget(crate::budget::BudgetError::Steps, None));
        }
        let v = result?;
        if function.cost == Cost::Standard {
            self.charge(item_count(&v).saturating_mul(steps::LIBRARY_ITEM))?;
        }
        self.charge_deep(&v, call.name.span)?;
        match &v {
            Value::Number(n) => self.check_digits(n, call.name.span)?,
            Value::Quantity(q) => self.check_digits(q.value(), call.name.span)?,
            _ => {}
        }
        Ok((v, ev))
    }
}

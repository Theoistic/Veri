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
use crate::truth::Truth;
use crate::types::Type;
use crate::value::{Value, item_count};

use super::{Ev, Interp, Out, Stop, internal};

/// Whether `name` reads a list, range, set or map given first at a fixed
/// cost rather than per item: `get`, `first`, `last` and `length` on any of
/// them, and `sum`, `min` and `max` on a range, which are computed in
/// closed form. Text is walked, and keeps the ordinary cost.
fn fixed_cost(name: &str, args: &[Value]) -> bool {
    match (name, args.first()) {
        ("get" | "first" | "last" | "length", Some(v)) => {
            matches!(
                v,
                Value::List(_) | Value::Range(..) | Value::Set(_) | Value::Map(_)
            )
        }
        ("sum" | "min" | "max", Some(Value::Range(..))) => args.len() == 1,
        _ => false,
    }
}

/// The library cost of a call, charged before it: the fixed part and the
/// items given for the ordinary cost, or the function's own cost.
fn cost_before(name: &str, cost: Cost, args: &[Value]) -> u64 {
    let first = args.first();
    match cost {
        Cost::Standard if fixed_cost(name, args) => {
            // The collection read at a fixed cost (a map by a tree search),
            // and the items of any other argument, such as a key.
            let rest = args
                .iter()
                .skip(1)
                .fold(0u64, |sum, a| sum.saturating_add(item_count(a)));
            let read = match first {
                Some(Value::Map(m)) if name == "get" => {
                    steps::lookup(u64::try_from(m.len()).unwrap_or(u64::MAX))
                }
                _ => steps::LIBRARY_CALL,
            };
            read.saturating_add(rest)
        }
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
        // The trial divisions and divisors are charged by the function as
        // it makes them.
        Cost::Factors => steps::factors(0, 0),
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
    /// checked arguments. A truth value that depends on two values no
    /// method decides is `cannot_decide` (`eval/same.rs`).
    pub(super) fn call_library(
        &mut self,
        e: &CheckedExpr,
        call: &Call,
        row: usize,
        overload: usize,
        args: Vec<Value>,
        ev: Ev,
    ) -> Out {
        let (v, ev, undecided) = self.call_library_with(e, call, row, overload, args, ev)?;
        match undecided {
            Some((a, b)) => Err(self.undecided_stop(call.name.span, &a, &b)),
            None => Ok((v, ev)),
        }
    }

    /// A call of a library function that gives a truth value, as a
    /// condition: unknown when it depends on two values no method decides.
    pub(super) fn library_truth(
        &mut self,
        e: &CheckedExpr,
        call: &Call,
    ) -> Result<(Truth, Ev), Stop> {
        let crate::check::Callee::Library { row, overload } = call.callee else {
            return Err(internal("a library call expected"));
        };
        let (args, ev) = self.arguments(call)?;
        let (v, ev, undecided) = self.call_library_with(e, call, row, overload, args, ev)?;
        if undecided.is_some() {
            return Ok((Truth::Unknown, ev));
        }
        super::ops::truth_of_value(&v).map(|t| (t, ev))
    }

    /// [`Interp::call_library`], with the pair of values that a truth value
    /// depends on and no method decides, if any. Any other result that
    /// depends on such a pair is `cannot_decide` here.
    fn call_library_with(
        &mut self,
        e: &CheckedExpr,
        call: &Call,
        row: usize,
        overload: usize,
        args: Vec<Value>,
        ev: Ev,
    ) -> Result<(Value, Ev, Option<super::same::Pair>), Stop> {
        let Some(function) = FUNCTIONS.get(row) else {
            return Err(internal("a library row that does not exist"));
        };
        let fixed = fixed_cost(function.name, &args);
        self.charge(cost_before(function.name, function.cost, &args))?;
        if function.clock {
            let (v, ev) = self.call_clock(function.name, call.name.span, ev)?;
            return Ok((v, ev, None));
        }
        // Values compared that hold a constant with no canonical form
        // (`eval/same.rs`).
        let (args, undecided) = self.same_args(function.name, overload, args, call.name.span)?;
        if let Some((a, b)) = &undecided
            && !super::same::gives_truth(function.name)
        {
            return Err(self.undecided_stop(call.name.span, a, b));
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
            return Ok((value, ev, None));
        }
        // A quantity with a constant (`eval/scaled.rs`).
        if let Some(v) = self.scaled_call(e, call, row, overload, &args, &ev)? {
            return Ok((v, ev, None));
        }
        let mut args = args;
        if let Some(v) = self.round_formula(function.name, call, &mut args)? {
            return Ok((v, ev, None));
        }
        for (arg, checked) in args.iter_mut().zip(&call.args) {
            if (checked.check.expected.is_numeric()
                || matches!(
                    function.name,
                    "sum" | "product" | "min" | "max" | "sort" | "median"
                ))
                && super::formula::has_formula(arg, &mut self.known)
            {
                let keep = super::same::compares(call);
                let before = std::mem::replace(&mut self.keep_constants, keep);
                let r = self.numbers_in(
                    arg.clone(),
                    &checked.check.expected,
                    &checked.expr,
                    call.name.span,
                );
                self.keep_constants = before;
                *arg = r?;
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
        // A fixed-cost read returns an item that is shared, not built.
        if function.cost == Cost::Standard && !fixed {
            self.charge(item_count(&v).saturating_mul(steps::LIBRARY_ITEM))?;
        }
        self.charge_deep(&v, call.name.span)?;
        match &v {
            Value::Number(n) => self.check_digits(n, call.name.span)?,
            Value::Quantity(q) => self.check_digits(q.value(), call.name.span)?,
            Value::Scaled(q) => self.check_digits(q.amount().value(), call.name.span)?,
            _ => {}
        }
        // Two values decided the same make `distinct` false, whatever
        // else is undecided.
        let undecided = match v {
            Value::Bool(false) if function.name == "distinct" => None,
            _ => undecided,
        };
        Ok((v, ev, undecided))
    }
}

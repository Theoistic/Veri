//! The starting library: numbers.
//!
//! The functions of library.md section 2, "Numbers". `library/call.rs` states the
//! calling convention: the evaluator has checked the argument types (wholeness
//! and the sign of a `Nat` included) and charged the library cost; each function
//! here charges the number costs of the operations its definition performs and
//! checks the digits of the numbers it builds on the way.
//!
//! - `is_prime`, `factors` and `prime_factors` have their own library cost, and
//!   pay no number costs (implementation guide section 6.5). The work of each
//!   is bounded by that cost: see the function comments.
//! - Every error points at the function name (output.md section 5: "for a
//!   call, the function name"), so each [`LiteralProblem`] here has `arg: None`.
//! - Each rule that a literal argument can break is one function, used by both
//!   [`call`] and [`precheck`], so the two cannot disagree.
//!
//! **Choices where the documents are silent** (each also noted at its code):
//! `round(x, places)` with a negative `places` is `invalid_argument` (`round
//! needs a whole number of at least 0, found -1`); `number` given bad text says
//! `number needs text written as a number, found "abc"`; `min` and `max` keep
//! the first of two equal items (`max(1 km, 1000 m)` is `1 km`); the fill of
//! `no_exact_root` is the call written from the argument's value, `sqrt(-2)`,
//! since the program text is not available here.
//!
//! **Exact roots (algebra).** `sqrt` returns the exact root
//! `a + b * sqrt(d)` ([`Value::Exact`]); a negative argument is still
//! `no_exact_root`, and a root outside the quadratic surd form (a nested or mixed
//! root) can be stored symbolically. `abs`, `floor`,
//! `ceiling`, `round`, `min`, `max`, `sum` and `product` take exact roots.
//! Any other function that needs a fraction and is given an exact root, such
//! as the places of `round` or `digits`, refuses it: `not_a_whole_number`
//! where a whole number is expected; a choice, the documents being silent.

use std::cmp::Ordering;

use super::call::{LibCx, LibError};
use super::precheck::{LiteralProblem, NAT_NEEDS};
use super::table::FUNCTIONS;
use super::unit::{Problem, Quantity, QuantityError};
use crate::budget::BudgetError;
use crate::formula::{ExactReal, ExactValue, FormulaError};
use crate::num::{Int, Nat, NumError, Rat};
use crate::syntax::{Delivery, ErrorKind};
use crate::value::{
    RangeIter, Value, compare, exact_text, exact_to_value, value_to_exact, write_quoted,
};

/// What `factors` needs (library.md: "`n` must be at least 1"; output.md
/// section 5 writes the message out).
const FACTORS_NEEDS: &str = "a whole number of at least 1";
/// What `prime_factors` needs (library.md: "`n` must be at least 2").
const PRIME_FACTORS_NEEDS: &str = "a whole number of at least 2";
/// What `number` needs. library.md fixes the kind, `invalid_argument`, but not
/// the phrase: a choice.
const NUMBER_NEEDS: &str = "text written as a number";

/// The hints of `no_exact_root`, by their position in the kind's row of
/// `syntax::ERRORS`: `use: estimate …`, and the hint for a negative number.
const HINT_ESTIMATE: usize = 0;
const HINT_NEGATIVE_ROOT: usize = 1;

/// Calls the function `name` if this file holds it. `None` for a function of
/// another section, and for a form a later stage delivers (formula forms).
pub(super) fn call(
    name: &str,
    row: usize,
    overload: usize,
    args: &[Value],
    cx: &mut LibCx<'_>,
) -> Option<Result<Value, LibError>> {
    if !FUNCTIONS
        .get(row)
        .is_some_and(|f| f.name == name && f.delivery == Delivery::Milestone1)
    {
        return None;
    }
    let result = match name {
        "abs" => abs(args, cx),
        "min" => extreme(name, Ordering::Less, args, cx),
        "max" => extreme(name, Ordering::Greater, args, cx),
        // Overload 1 is `sum(xs: List of Quantity)`.
        "sum" => sum(args, overload == 1, cx),
        "product" => product(args, cx),
        "gcd" => gcd_lcm(name, args, cx, false),
        "lcm" => gcd_lcm(name, args, cx, true),
        "binomial" | "factorial" => counting(name, args, cx),
        "is_prime" => is_prime(name, args),
        "factors" => factors(name, args),
        "prime_factors" => prime_factors(name, args),
        "digits" => digits(name, args, cx),
        "sqrt" => sqrt(args, cx),
        "floor" => to_whole(args, cx, Whole::Floor),
        "ceiling" => to_whole(args, cx, Whole::Ceiling),
        "round" if args.len() == 2 => round_places(name, args, cx),
        "round" => to_whole(args, cx, Whole::Round),
        "number" => number(name, args, cx),
        _ => return None,
    };
    Some(result)
}

/// The literal rules of the function `name`, if this file holds it: the error
/// the call would raise when the program runs, when the literal arguments
/// decide it. `None` when the arguments break no rule or are not literals.
///
/// A literal that is not whole where a whole number is expected is left to the
/// signature check (`check_literals`), which runs first.
pub(super) fn precheck(name: &str, row: usize, args: &[Option<Value>]) -> Option<LiteralProblem> {
    if !FUNCTIONS
        .get(row)
        .is_some_and(|f| f.name == name && f.delivery == Delivery::Milestone1)
    {
        return None;
    }
    let literal_number = |i: usize| match args.get(i) {
        Some(Some(Value::Number(n))) => Some(n),
        _ => None,
    };
    match name {
        "factors" => at_least(name, literal_number(0)?, 1, FACTORS_NEEDS),
        "prime_factors" => at_least(name, literal_number(0)?, 2, PRIME_FACTORS_NEEDS),
        "binomial" => (0..2).find_map(|i| at_least(name, literal_number(i)?, 0, NAT_NEEDS)),
        "factorial" | "digits" => at_least(name, literal_number(0)?, 0, NAT_NEEDS),
        "round" if args.len() == 2 => at_least(name, literal_number(1)?, 0, NAT_NEEDS),
        // Only a negative literal has no root.
        "sqrt" => negative_root(literal_number(0)?),
        "number" => match args.first() {
            Some(Some(Value::Text(t))) => number_syntax(name, t).err(),
            _ => None,
        },
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Errors and arguments
// ---------------------------------------------------------------------------

/// An error the evaluator should have made impossible: an argument of a type
/// the checker does not let through.
fn internal() -> LibError {
    LibError::Problem(LiteralProblem::new(ErrorKind::Internal, Vec::new()))
}

/// `invalid_argument`: `name needs …, found …`, at the function name.
fn invalid(name: &str, needs: &str, found: String) -> LiteralProblem {
    LiteralProblem::new(
        ErrorKind::InvalidArgument,
        vec![name.to_string(), needs.to_string(), found],
    )
}

/// `not_a_whole_number`: `name needs a whole number, found …`.
fn not_whole(name: &str, found: &Rat) -> LibError {
    LibError::Problem(LiteralProblem::new(
        ErrorKind::NotAWholeNumber,
        vec![name.to_string(), found.to_text()],
    ))
}

/// The rule "`n` must be at least `least`" of `factors`, `prime_factors`,
/// `digits` and the places of `round`. A value that is not whole is left to
/// the wholeness check.
fn at_least(name: &str, n: &Rat, least: i64, needs: &str) -> Option<LiteralProblem> {
    if n.is_whole() && *n < Rat::from_i64(least) {
        Some(invalid(name, needs, n.to_text()))
    } else {
        None
    }
}

/// A quantity error as a library error. `number_too_large` is the digits
/// budget, which the evaluator words with the limit.
fn quantity_error(e: QuantityError) -> LibError {
    let (kind, fills, hint) = match e.problem {
        Problem::KindMismatch {
            left,
            right,
            temperature,
        } => (
            ErrorKind::KindMismatch,
            vec![left, right],
            temperature.then_some(0),
        ),
        Problem::CannotConvert { from, to, calendar } => (
            ErrorKind::CannotConvert,
            vec![from, to],
            calendar.then_some(0),
        ),
        Problem::InvalidArgument { what, needs, found } => {
            (ErrorKind::InvalidArgument, vec![what, needs, found], None)
        }
        Problem::NotWhole { what, found } => (ErrorKind::NotAWholeNumber, vec![what, found], None),
        Problem::InvalidDate { found } => (ErrorKind::InvalidDate, vec![found], None),
        Problem::DivisionByZero => (ErrorKind::DivisionByZero, Vec::new(), None),
        Problem::TooLarge { .. } => return LibError::Budget(BudgetError::Digits),
        Problem::UnknownUnit { .. } | Problem::NameTaken { .. } | Problem::ReservedName { .. } => {
            return internal();
        }
    };
    let mut p = LiteralProblem::new(kind, fills);
    p.hint = hint.map(|n| (n, Vec::new()));
    LibError::Problem(p)
}

/// The argument at `i` as a number.
fn number_arg(args: &[Value], i: usize) -> Result<&Rat, LibError> {
    match args.get(i) {
        Some(Value::Number(n)) => Ok(n),
        _ => Err(internal()),
    }
}

/// `not_a_whole_number` for an exact root where `name` needs a whole number:
/// every place of this file that takes only fractions takes only whole
/// numbers.
fn exact_not_whole(name: &str, args: &[Value], i: usize) -> Result<(), LibError> {
    match args.get(i) {
        Some(Value::Exact(x)) => Err(LibError::Problem(LiteralProblem::new(
            ErrorKind::NotAWholeNumber,
            vec![name.to_string(), exact_text(x)],
        ))),
        _ => Ok(()),
    }
}

/// The argument at `i` as an exact value: a number or an exact root.
fn exact_arg(args: &[Value], i: usize) -> Result<ExactValue, LibError> {
    args.get(i).and_then(value_to_exact).ok_or_else(internal)
}

/// Charges an operation on exact values from the sizes of their parts.
fn charge_exact(values: &[&ExactValue], cx: &mut LibCx<'_>) -> Result<(), LibError> {
    let mut parts: Vec<Rat> = Vec::new();
    for v in values {
        match v {
            ExactValue::Rat(r) => parts.push(r.clone()),
            ExactValue::Real(x) => {
                parts.push(x.rational_part().clone());
                parts.push(x.root_coefficient().clone());
            }
        }
    }
    let refs: Vec<&Rat> = parts.iter().collect();
    cx.budget.charge_other_op(&refs)?;
    for p in &parts {
        cx.budget.check_digits(p)?;
    }
    Ok(())
}

/// A formula error of an operation on exact values: a sum of different roots
/// is `no_exact_root`, filled with `written` (a choice: the call as written
/// from the values).
fn exact_error(e: FormulaError, written: &str) -> LibError {
    match e {
        FormulaError::Budget(b) => LibError::Budget(b),
        FormulaError::TooLarge => LibError::Budget(BudgetError::Digits),
        FormulaError::DivisionByZero => {
            LibError::Problem(LiteralProblem::new(ErrorKind::DivisionByZero, Vec::new()))
        }
        FormulaError::NegativeRoot => {
            let mut p = LiteralProblem::new(ErrorKind::NoExactRoot, vec![written.to_string()]);
            p.hint = Some((HINT_NEGATIVE_ROOT, Vec::new()));
            LibError::Problem(p)
        }
        FormulaError::NoExactRoot | FormulaError::MixedRoots | FormulaError::NoExactValue(_) => {
            let mut p = LiteralProblem::new(ErrorKind::NoExactRoot, vec![written.to_string()]);
            p.hint = Some((HINT_ESTIMATE, vec![written.to_string()]));
            LibError::Problem(p)
        }
        FormulaError::SymbolsLeft(_) | FormulaError::Internal => internal(),
    }
}

/// The argument at `i` as a whole number. The evaluator has checked it; a value
/// that is not whole is still refused with `not_a_whole_number`.
fn whole_arg(name: &str, args: &[Value], i: usize) -> Result<Int, LibError> {
    exact_not_whole(name, args, i)?;
    let n = number_arg(args, i)?;
    n.to_int().ok_or_else(|| not_whole(name, n))
}

/// The items of a list, or of a range without building it.
fn items(value: &Value) -> Result<Box<dyn Iterator<Item = Value> + '_>, LibError> {
    match value {
        Value::List(items) => Ok(Box::new(items.iter().cloned())),
        Value::Range(lo, hi) => Ok(Box::new(
            RangeIter::new(lo, hi).map(|n| Value::Number(Rat::from_int(n))),
        )),
        _ => Err(internal()),
    }
}

/// A whole number as a value.
fn int_value(n: Int) -> Value {
    Value::Number(Rat::from_int(n))
}

/// A list of whole numbers as a value.
fn int_list<I: IntoIterator<Item = Int>>(items: I) -> Value {
    Value::list(items.into_iter().map(int_value).collect())
}

// ---------------------------------------------------------------------------
// abs, min, max, sum, product
// ---------------------------------------------------------------------------

/// `abs(x)` and `abs(q)`: the quantity keeps its unit. A change of sign is
/// charged as a subtraction from zero.
fn abs(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    match args.first() {
        Some(Value::Number(x)) => {
            let r = x.abs();
            cx.budget.charge_add_like(&[x, &r])?;
            Ok(Value::Number(r))
        }
        Some(Value::Quantity(q)) => {
            let r = q.abs();
            cx.budget.charge_add_like(&[q.value(), r.value()])?;
            Ok(Value::Quantity(r.into()))
        }
        Some(Value::Exact(x)) => {
            let v = ExactValue::Real((**x).clone());
            let r = v.abs();
            charge_exact(&[&v, &r], cx)?;
            Ok(exact_to_value(r))
        }
        _ => Err(internal()),
    }
}

/// Charges one comparison of `min` or `max`: numbers and times compare as
/// numbers, quantities by their sizes in the base unit. Other values compare
/// without a number operation.
fn charge_compare(a: &Value, b: &Value, cx: &mut LibCx<'_>) -> Result<(), LibError> {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) | (Value::Time(x), Value::Time(y)) => {
            cx.budget.charge_add_like(&[x, y])?;
        }
        (Value::Quantity(x), Value::Quantity(y)) => {
            cx.budget
                .charge_add_like(&[x.base_value(), y.base_value()])?;
        }
        _ => {}
    }
    Ok(())
}

/// `min` and `max`, of two or more arguments or of one list or range. `want`
/// is the order an item must have against the best so far to replace it, so
/// of two equal items the first is kept (a choice: library.md does not say
/// which of `1 km` and `1000 m` is the larger).
fn extreme(
    name: &str,
    want: Ordering,
    args: &[Value],
    cx: &mut LibCx<'_>,
) -> Result<Value, LibError> {
    let all: Box<dyn Iterator<Item = Value> + '_> = match args {
        [one] => items(one)?,
        _ => Box::new(args.iter().cloned()),
    };
    let mut best: Option<Value> = None;
    for item in all {
        best = Some(match best {
            None => item,
            Some(b) => {
                charge_compare(&b, &item, cx)?;
                match compare(&item, &b) {
                    Some(o) if o == want => item,
                    Some(_) => b,
                    None => return Err(internal()),
                }
            }
        });
    }
    best.ok_or_else(|| {
        LibError::Problem(LiteralProblem::new(
            ErrorKind::EmptyCollection,
            vec![name.to_string()],
        ))
    })
}

/// `sum(xs)`: the items added left to right, each addition charged. An empty
/// list gives `0`.
///
/// An empty list of quantities should give `0` in the base unit of its kind
/// (library.md section 2), but the kind is in the argument's type, which the
/// calling convention does not pass: the value `[]` carries no kind. That case
/// is an internal error here until the evaluator supplies the kind (reported
/// to the orchestrator).
fn sum(args: &[Value], quantity_form: bool, cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let list = args.first().ok_or_else(internal)?;
    let mut all = items(list)?;
    let Some(first) = all.next() else {
        return if quantity_form {
            Err(internal())
        } else {
            Ok(Value::Number(Rat::zero()))
        };
    };
    if matches!(first, Value::Exact(_)) || list_has_exact(list) {
        return exact_fold(first, all, false, cx);
    }
    match first {
        Value::Number(mut acc) => {
            for item in all {
                let Value::Number(x) = item else {
                    return Err(internal());
                };
                let next = &acc + &x;
                cx.budget.charge_add_like(&[&acc, &x, &next])?;
                cx.budget.check_digits(&next)?;
                acc = next;
            }
            Ok(Value::Number(acc))
        }
        Value::Quantity(q) => {
            let mut acc: Quantity = (*q).clone();
            for item in all {
                let Value::Quantity(x) = item else {
                    return Err(internal());
                };
                let next = acc.add(&x).map_err(quantity_error)?;
                if x.unit() != acc.unit() {
                    // The right operand is converted to the left one's unit.
                    cx.budget.charge_other_op(&[x.value(), next.value()])?;
                }
                cx.budget
                    .charge_add_like(&[acc.value(), x.value(), next.value()])?;
                cx.budget.check_digits(next.value())?;
                acc = next;
            }
            Ok(Value::Quantity(acc.into()))
        }
        _ => Err(internal()),
    }
}

/// Whether a list holds an exact root.
fn list_has_exact(list: &Value) -> bool {
    matches!(list, Value::List(items) if items.iter().any(|v| matches!(v, Value::Exact(_))))
}

/// `sum` (`times` false) or `product` (`times` true) of numbers some of which
/// are exact roots, left to right, each operation charged. A sum of different
/// roots is `no_exact_root`.
fn exact_fold(
    first: Value,
    rest: Box<dyn Iterator<Item = Value> + '_>,
    times: bool,
    cx: &mut LibCx<'_>,
) -> Result<Value, LibError> {
    let mut acc = value_to_exact(&first).ok_or_else(internal)?;
    for item in rest {
        let x = value_to_exact(&item).ok_or_else(internal)?;
        let next = if times { acc.mul(&x) } else { acc.add(&x) };
        let written = format!(
            "{} {} {}",
            exact_to_value(acc.clone()).full_text(&crate::types::Types::new()),
            if times { "*" } else { "+" },
            item.full_text(&crate::types::Types::new())
        );
        let next = next.map_err(|e| exact_error(e, &written))?;
        charge_exact(&[&acc, &x, &next], cx)?;
        acc = next;
    }
    Ok(exact_to_value(acc))
}

/// `sum` of an empty list of quantities of the kind `dim`: `0` in the base
/// unit of the kind, such as `0 m`. For the evaluator, which knows the kind
/// from the argument's type; see `sum`.
pub fn empty_quantity_sum(dim: &super::unit::Dimension) -> Result<Value, LibError> {
    let q = Quantity::of(Rat::zero(), dim.base_unit()).map_err(quantity_error)?;
    Ok(Value::Quantity(q.into()))
}

/// `product(xs)`: the items multiplied left to right, each multiplication
/// charged. An empty list gives `1`.
fn product(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let list = args.first().ok_or_else(internal)?;
    if list_has_exact(list) {
        let mut all = items(list)?;
        let Some(first) = all.next() else {
            return Ok(Value::Number(Rat::one()));
        };
        return exact_fold(first, all, true, cx);
    }
    let mut acc = Rat::one();
    for (i, item) in items(list)?.enumerate() {
        let Value::Number(x) = item else {
            return Err(internal());
        };
        if i == 0 {
            acc = x;
            continue;
        }
        let next = &acc * &x;
        cx.budget.charge_other_op(&[&acc, &x, &next])?;
        cx.budget.check_digits(&next)?;
        acc = next;
    }
    Ok(Value::Number(acc))
}

// ---------------------------------------------------------------------------
// Whole numbers
// ---------------------------------------------------------------------------

/// `gcd(a, b)` and `lcm(a, b)`: never negative; `gcd(0, 0)` and `lcm(0, n)`
/// are `0`. One number operation each.
fn gcd_lcm(name: &str, args: &[Value], cx: &mut LibCx<'_>, lcm: bool) -> Result<Value, LibError> {
    let a = whole_arg(name, args, 0)?;
    let b = whole_arg(name, args, 1)?;
    let r = if lcm { a.lcm(&b) } else { a.gcd(&b) };
    let (ra, rb, rr) = (Rat::from_int(a), Rat::from_int(b), Rat::from_int(r.clone()));
    cx.budget.charge_other_op(&[&ra, &rb, &rr])?;
    cx.budget.check_digits(&rr)?;
    Ok(int_value(r))
}

// Successive exact divisions keep intermediate results small.
// No conversion of n to a machine integer is needed.
fn counting(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    for i in 0..args.len() {
        whole_arg(name, args, i)?;
        if let Some(problem) = at_least(name, number_arg(args, i)?, 0, NAT_NEEDS) {
            return Err(LibError::Problem(problem));
        }
    }
    let n = number_arg(args, 0)?;
    let combinations = name == "binomial";
    let end = if combinations {
        let k = number_arg(args, 1)?;
        if k > n {
            return Ok(Value::Number(Rat::zero()));
        }
        k.clone().min(n - k)
    } else {
        n.clone()
    };
    let mut acc = Rat::one();
    let mut i = Rat::zero();
    while i < end {
        cx.budget.charge(1)?;
        let factor = n - &i;
        let product = &acc * &factor;
        cx.budget.charge_other_op(&[n, &i, &acc, &product])?;
        i = &i + &Rat::one();
        acc = if combinations {
            cx.budget.charge_other_op(&[&product, &i])?;
            product.checked_div(&i).map_err(|_| internal())?
        } else {
            product
        };
        cx.budget.check_digits(&acc)?;
    }
    Ok(Value::Number(acc))
}

/// `is_prime(n)`: false below 2. Decided by `Nat::is_prime`: proven exact
/// below 3 317 044 064 679 887 385 961 981 (deterministic Miller–Rabin to the
/// bases 2 to 41); above it, Baillie–PSW plus Miller–Rabin to the bases 3 to
/// 41, for which no counterexample is known but which is not a proof.
///
/// Cost: the library cost `1 + d³` for `d` decimal digits is charged by the
/// evaluator. The work is trial division by the 168 primes below 1000, then
/// 13 modular powers (and above the bound a Lucas sequence), each about
/// `3.3·d` squarings of numbers of `d / 19` limbs: a constant times `d³` limb
/// operations, so the charge bounds it.
fn is_prime(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let n = whole_arg(name, args, 0)?;
    let prime = n.to_nat().is_some_and(|m| m.is_prime());
    Ok(Value::Bool(prime))
}

/// `n` for `factors` and `prime_factors` as a `u128`, after the rule on its
/// least value. Above `2^128` the whole part of the square root does not fit
/// a `u64`, so the library cost (held at `u64::MAX`) no longer bounds a trial
/// division up to the root: the call is refused as out of steps, which it is
/// for every step limit below `u64::MAX`.
fn factor_arg(name: &str, args: &[Value], least: i64, needs: &str) -> Result<u128, LibError> {
    exact_not_whole(name, args, 0)?;
    let n = number_arg(args, 0)?;
    if let Some(p) = at_least(name, n, least, needs) {
        return Err(LibError::Problem(p));
    }
    let n = whole_arg(name, args, 0)?;
    n.to_nat()
        .and_then(|m| m.to_u128())
        .ok_or(LibError::Budget(BudgetError::Steps))
}

/// `floor(sqrt(n))` for a `u128`.
fn isqrt_u128(n: u128) -> u128 {
    Nat::from_u128(n)
        .isqrt()
        .to_u128()
        .unwrap_or(u128::from(u64::MAX))
}

/// `factors(n)`: every positive divisor in rising order; `n` at least 1.
///
/// Cost: the evaluator charges `1 + floor(sqrt(n))`. The loop tries each `d`
/// from 1 to `floor(sqrt(n))` once, so its rounds are exactly the charge less
/// one; each round is one remainder of numbers below `2^128`.
fn factors(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let n = factor_arg(name, args, 1, FACTORS_NEEDS)?;
    let root = isqrt_u128(n);
    let mut low: Vec<u128> = Vec::new();
    let mut high: Vec<u128> = Vec::new();
    let mut d: u128 = 1;
    while d <= root {
        if n % d == 0 {
            low.push(d);
            let other = n / d;
            if other != d {
                high.push(other);
            }
        }
        d = d.saturating_add(1);
    }
    let all = low
        .into_iter()
        .chain(high.into_iter().rev())
        .map(Int::from_u128);
    Ok(int_list(all))
}

/// `prime_factors(n)`: the prime factors with repeats, in rising order; `n` at
/// least 2.
///
/// Cost: the evaluator charges `1 + floor(sqrt(n))`. Trial division tries each
/// `d` from 2 while `d² <= m`, where `m <= n` is what is left, and divides `m`
/// by each factor found; the tried values are distinct and at most
/// `floor(sqrt(n))`, so the rounds (tries plus divisions, at most `log2 n`
/// divisions) stay within the charge plus 128.
fn prime_factors(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let mut m = factor_arg(name, args, 2, PRIME_FACTORS_NEEDS)?;
    let mut out: Vec<u128> = Vec::new();
    let mut d: u128 = 2;
    while d.checked_mul(d).is_some_and(|sq| sq <= m) {
        while m % d == 0 {
            out.push(d);
            m /= d;
        }
        d = d.saturating_add(1);
    }
    if m > 1 {
        out.push(m);
    }
    Ok(int_list(out.into_iter().map(Int::from_u128)))
}

/// `digits(n)`: the decimal digits, most significant first; `digits(0)` is
/// `[0]`. One conversion to decimal text.
fn digits(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    exact_not_whole(name, args, 0)?;
    let x = number_arg(args, 0)?;
    if let Some(p) = at_least(name, x, 0, NAT_NEEDS) {
        return Err(LibError::Problem(p));
    }
    let n = whole_arg(name, args, 0)?;
    cx.budget.charge_other_op(&[x])?;
    let text = n.magnitude().to_decimal();
    let ds = text
        .bytes()
        .map(|b| Int::from_i64(i64::from(b.wrapping_sub(b'0'))));
    Ok(int_list(ds))
}

// ---------------------------------------------------------------------------
// Roots and rounding
// ---------------------------------------------------------------------------

/// The error `no_exact_root` of `sqrt` of a negative number, with the hint
/// `a negative number has no real square root`; `None` for any other number,
/// which has an exact root from algebra.
fn negative_root(x: &Rat) -> Option<LiteralProblem> {
    if !x.is_negative() {
        return None;
    }
    let written = format!("sqrt({})", x.to_text());
    let mut p = LiteralProblem::new(ErrorKind::NoExactRoot, vec![written]);
    p.hint = Some((HINT_NEGATIVE_ROOT, Vec::new()));
    Some(p)
}

/// `sqrt(x)`: the exact root (algebra): `sqrt(8)` is `2 * sqrt(2)`,
/// `sqrt(9 / 4)` is `1.5`. Of an exact root, only when the result is again in
/// the form. Charged as one root operation on the parts, plus one step per
/// divisor tried when square factors are pulled out.
fn sqrt(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let x = exact_arg(args, 0)?;
    let written = format!(
        "sqrt({})",
        args.first()
            .map(|v| v.full_text(&crate::types::Types::new()))
            .unwrap_or_default()
    );
    if let Some(r) = x.as_rat()
        && let Some(p) = negative_root(r)
    {
        return Err(LibError::Problem(p));
    }
    let r = match x.sqrt(cx.budget) {
        Err(FormulaError::MixedRoots) => {
            use crate::formula::{Formula, Func};
            let root = Formula::call(Func::Sqrt, Formula::from_exact(&x));
            return crate::value::formula_value(root, cx.budget)
                .map_err(super::algebra::formula_error);
        }
        other => other.map_err(|e| exact_error(e, &written))?,
    };
    charge_exact(&[&x, &r], cx)?;
    Ok(exact_to_value(r))
}

/// Which of `floor`, `ceiling` and `round` is meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Whole {
    Floor,
    Ceiling,
    Round,
}

/// The whole number `mode` gives for an exact value: `floor` exactly, the
/// others from it (an irrational is never a whole number or a half).
fn exact_whole_of(v: &ExactValue, mode: Whole) -> Result<Int, LibError> {
    let floor = |v: &ExactValue| v.floor().map_err(|e| exact_error(e, ""));
    Ok(match mode {
        Whole::Floor => floor(v)?,
        Whole::Ceiling => -floor(&v.neg())?,
        Whole::Round => {
            // Half away from zero: floor(x + 1/2) at or above zero,
            // -floor(-x + 1/2) below.
            let half = ExactValue::Rat(Rat::new(Int::one(), Int::from_i64(2)).unwrap_or_default());
            if v.signum() >= 0 {
                floor(&v.add(&half).map_err(|e| exact_error(e, ""))?)?
            } else {
                -floor(&v.neg().add(&half).map_err(|e| exact_error(e, ""))?)?
            }
        }
    })
}

/// `floor`, `ceiling` or `round` of an exact root.
fn exact_whole(x: &ExactReal, mode: Whole, cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let v = ExactValue::Real(x.clone());
    let r = exact_whole_of(&v, mode)?;
    let rr = ExactValue::Rat(Rat::from_int(r.clone()));
    charge_exact(&[&v, &rr], cx)?;
    Ok(Value::Number(Rat::from_int(r)))
}

/// `floor`, `ceiling` and `round` with one argument. A whole number is given
/// back as it is; a fraction costs one division.
fn to_whole(args: &[Value], cx: &mut LibCx<'_>, mode: Whole) -> Result<Value, LibError> {
    if let Some(Value::Exact(x)) = args.first() {
        return exact_whole(x, mode, cx);
    }
    let x = number_arg(args, 0)?;
    if x.is_whole() {
        return Ok(Value::Number(x.clone()));
    }
    let f = match mode {
        Whole::Floor => Rat::floor,
        Whole::Ceiling => Rat::ceil,
        Whole::Round => Rat::round,
    };
    let r = Rat::from_int(f(x));
    cx.budget.charge_other_op(&[x, &r])?;
    Ok(Value::Number(r))
}

/// `round(x, places)`: to that many decimal places, a half away from zero. A
/// negative `places` is `invalid_argument` (a choice: library.md speaks only of
/// "that many decimal places"). A value that already has at most that many
/// places is given back as it is; otherwise the multiplication by `10^places`,
/// the rounding and the division back are charged as three operations on
/// numbers the size of `x` times `10^places`.
fn round_places(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    exact_not_whole(name, args, 1)?;
    let p = number_arg(args, 1)?;
    if let Some(problem) = at_least(name, p, 0, NAT_NEEDS) {
        return Err(LibError::Problem(problem));
    }
    let places = whole_arg(name, args, 1)?.to_u64().unwrap_or(u64::MAX);
    if let Some(Value::Exact(x)) = args.first() {
        // x · 10^places rounded half away from zero, then divided back.
        let v = ExactValue::Real((**x).clone());
        let digits = u32::try_from(places)
            .ok()
            .filter(|d| u64::from(*d) <= cx.limits.number_digits)
            .ok_or(LibError::Budget(BudgetError::Digits))?;
        let scale = Rat::from_int(Int::from_i64(10).pow(u64::from(digits)));
        let scaled = v
            .mul(&ExactValue::Rat(scale.clone()))
            .map_err(|e| exact_error(e, ""))?;
        let r = exact_whole_of(&scaled, Whole::Round)?;
        let result = Rat::from_int(r)
            .checked_div(&scale)
            .map_err(|_| internal())?;
        let rv = ExactValue::Rat(result.clone());
        charge_exact(&[&v, &scaled, &rv], cx)?;
        return Ok(Value::Number(result));
    }
    let x = number_arg(args, 0)?;
    let limit = cx.limits.number_digits;
    let result = match x.round_places(places, limit) {
        Ok(r) => r,
        Err(NumError::TooLarge) => return Err(BudgetError::Digits.into()),
        Err(_) => return Err(internal()),
    };
    if result != *x {
        // x · 10^places has at most bits(x) + places · log2(10) bits, and
        // log2(10) < 3.3220.
        let bits = x
            .bit_len()
            .saturating_add(places.saturating_mul(3322).div_ceil(1000));
        let limbs = bits
            .div_ceil(64)
            .max(u64::try_from(result.limbs()).unwrap_or(u64::MAX));
        for _ in 0..3 {
            cx.budget.charge_number_op(limbs)?;
        }
    }
    Ok(Value::Number(result))
}

// ---------------------------------------------------------------------------
// number
// ---------------------------------------------------------------------------

/// The rule of `number`: a number literal (grammar.md section 2.5) with an
/// optional leading minus and nothing else. Gives the text after the minus,
/// and whether there was one. Decided without building the value: a literal
/// read against a limit of 0 digits fails with `InvalidText` exactly when its
/// text is not a literal, and builds nothing larger than the text.
fn number_syntax<'t>(name: &str, text: &'t str) -> Result<(bool, &'t str), LiteralProblem> {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    match Rat::parse_literal(rest, 0) {
        Err(NumError::InvalidText) => {
            let mut found = String::new();
            write_quoted(&mut found, text);
            Err(invalid(name, NUMBER_NEEDS, found))
        }
        _ => Ok((negative, rest)),
    }
}

/// `number(t)`: the value of text written as a number literal, with an
/// optional leading minus: `number("-3.5")` is `-3.5`. One conversion from
/// decimal text.
fn number(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let Some(Value::Text(t)) = args.first() else {
        return Err(internal());
    };
    let (negative, rest) = number_syntax(name, t)?;
    let value = match Rat::parse_literal(rest, cx.limits.number_digits) {
        Ok(v) => v,
        Err(NumError::TooLarge) => return Err(BudgetError::Digits.into()),
        Err(_) => {
            let mut found = String::new();
            write_quoted(&mut found, t);
            return Err(invalid(name, NUMBER_NEEDS, found).into());
        }
    };
    cx.budget.charge_other_op(&[&value])?;
    let value = if negative { value.neg() } else { value };
    Ok(Value::Number(value))
}

#[cfg(test)]
#[path = "number_tests.rs"]
mod tests;

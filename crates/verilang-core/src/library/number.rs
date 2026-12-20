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
//!   is bounded by that cost: see the function comments. `factors` and
//!   `prime_factors` charge it as they go, per trial division.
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
//! `floor`, `ceiling` and `round` of a quantity round its shown number and
//! keep its unit.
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
use crate::num::{Int, NumError, Rat};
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
/// The message of `no_exact_root` for a radicand too large to factor.
const MESSAGE_UNFACTORED: usize = 2;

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
        "mean" => mean(name, args, cx),
        "median" => median(name, args, cx),
        // `text(x, places)`; the one-argument `text` is in `text.rs`.
        "text" if args.len() == 2 => text_places(name, args, cx),
        "gcd" => gcd_lcm(name, args, cx, false),
        "lcm" => gcd_lcm(name, args, cx, true),
        "binomial" | "factorial" => counting(name, args, cx),
        "is_prime" => is_prime(name, args),
        "factors" => factors(name, args, cx),
        "prime_factors" => prime_factors(name, args, cx),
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
        "is_prime" => {
            let n = literal_number(0)?.to_int()?;
            if n.decimal_digits() > PRECHECK_PRIME_DIGITS {
                return None;
            }
            proven_prime(name, &n).err()
        }
        "factors" => at_least(name, literal_number(0)?, 1, FACTORS_NEEDS),
        "prime_factors" => at_least(name, literal_number(0)?, 2, PRIME_FACTORS_NEEDS),
        "binomial" => (0..2).find_map(|i| at_least(name, literal_number(i)?, 0, NAT_NEEDS)),
        "factorial" | "digits" => at_least(name, literal_number(0)?, 0, NAT_NEEDS),
        "round" if args.len() == 2 => at_least(name, literal_number(1)?, 0, NAT_NEEDS),
        "text" if args.len() == 2 => places_problem(name, literal_number(1)?),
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
        FormulaError::Unfactored => {
            let mut p = LiteralProblem::new(ErrorKind::NoExactRoot, vec![written.to_string()]);
            p.message = MESSAGE_UNFACTORED;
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
            let r = q.checked_abs().map_err(quantity_error)?;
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
        // A range in closed form: its least or greatest item, if any.
        [Value::Range(lo, hi)] => {
            let end = if want == Ordering::Less { lo } else { hi };
            let found = (lo <= hi).then(|| int_value(end.clone()));
            Box::new(found.into_iter())
        }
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
    if let Value::Range(lo, hi) = list {
        return range_sum(lo, hi, cx);
    }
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
                cx.budget.charge_add_op(&acc, &x, &next)?;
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

/// `sum` of the range `lo..hi` in closed form, `(lo + hi) · n / 2` with
/// `n = hi - lo + 1` items, the value of adding them one by one; 0 when it
/// is empty. Each of the four operations is charged.
fn range_sum(lo: &Int, hi: &Int, cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    if lo > hi {
        return Ok(Value::Number(Rat::zero()));
    }
    let (lo, hi) = (Rat::from_int(lo.clone()), Rat::from_int(hi.clone()));
    let one = Rat::one();
    let gap = &hi - &lo;
    cx.budget.charge_add_op(&hi, &lo, &gap)?;
    let n = &gap + &one;
    cx.budget.charge_add_op(&gap, &one, &n)?;
    let ends = &lo + &hi;
    cx.budget.charge_add_op(&lo, &hi, &ends)?;
    let twice = &ends * &n;
    cx.budget.charge_product_op(&ends, &n, &twice)?;
    let two = Rat::from_i64(2);
    let total = Rat::from_int(twice.div_floor(&two).map_err(|_| internal())?);
    cx.budget.charge_div_mod_op(&twice, &two, &total)?;
    cx.budget.check_digits(&total)?;
    Ok(Value::Number(total))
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
        cx.budget.charge_product_op(&acc, &x, &next)?;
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
    cx.budget.charge_product_op(&ra, &rb, &rr)?;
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
        cx.budget.charge_product_op(&acc, &factor, &product)?;
        i = &i + &Rat::one();
        acc = if combinations {
            // The product is binomial(n, i - 1) · (n - i + 1), which `i`
            // divides exactly: one whole division, no reduction.
            let quotient = Rat::from_int(product.div_floor(&i).map_err(|_| internal())?);
            cx.budget.charge_div_mod_op(&product, &i, &quotient)?;
            quotient
        } else {
            product
        };
        cx.budget.check_digits(&acc)?;
    }
    Ok(Value::Number(acc))
}

/// `is_prime(n)`: false below 2. Decided by `Nat::proven_prime`: proven exact
/// below 3 317 044 064 679 887 385 961 981 (deterministic Miller–Rabin to the
/// bases 2 to 41). Above it `false` is still a proof (a factor or a witness),
/// but a number that passes every test (Baillie–PSW plus Miller–Rabin to the
/// bases 3 to 41) is not proven prime: never a guess, so the call is
/// `invalid_argument`, `is_prime needs a whole number below
/// 3317044064679887385961981 to prove it prime, found …`.
///
/// Cost: the library cost `1 + d³` for `d` decimal digits is charged by the
/// evaluator. The work is trial division by the 168 primes below 1000, then
/// 13 modular powers (and above the bound a Lucas sequence), each about
/// `3.3·d` squarings of numbers of `d / 19` limbs: a constant times `d³` limb
/// operations, so the charge bounds it.
fn is_prime(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let n = whole_arg(name, args, 0)?;
    Ok(Value::Bool(proven_prime(name, &n)?))
}

/// Whether `n` is prime, when that is proven; otherwise the error of
/// `is_prime`. Used by [`is_prime`] and [`precheck`].
fn proven_prime(name: &str, n: &Int) -> Result<bool, LiteralProblem> {
    match n.to_nat().map_or(Some(false), |m| m.proven_prime()) {
        Some(prime) => Ok(prime),
        None => {
            let needs = format!(
                "a whole number below {} to prove it prime",
                crate::num::PROVEN_PRIME_BOUND
            );
            Err(invalid(name, &needs, n.to_string()))
        }
    }
}

/// The most digits of a literal whose primality [`precheck`] decides: the
/// test is then quick, and a longer one costs more than the default budget
/// (`1 + d³` steps), so running it ends in `out_of_steps`.
const PRECHECK_PRIME_DIGITS: u64 = 100;

/// `n` for `factors` and `prime_factors` as a `u128`, after the rule on its
/// least value. Above `2^128` the call is refused as out of steps: trial
/// division is done on numbers below `2^128` only.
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

/// `m mod d`, in `u64` arithmetic when both fit, which is faster.
fn rem_u128(m: u128, d: u128) -> u128 {
    match (u64::try_from(m), u64::try_from(d)) {
        (Ok(a), Ok(b)) if b != 0 => u128::from(a % b),
        _ => m.checked_rem(d).unwrap_or(0),
    }
}

/// The prime factorisation of `n >= 1` by trial division, primes rising,
/// each with its multiplicity.
///
/// Cost: 1 step per trial division made, charged here. The divisors tried
/// are 2 and then the odd numbers while `d² <= m`, `m` being what is left,
/// and each factor found divides `m` once more; so the work stops at the
/// square root of what remains. Before each trial the count is held against
/// the steps that remain, so a number with a large prime factor stops on
/// the budget (`out_of_steps`) instead of running on.
fn factorise(mut m: u128, cx: &mut LibCx<'_>) -> Result<Vec<(u128, u32)>, LibError> {
    let allowed = cx.budget.steps_remaining();
    let mut trials: u64 = 0;
    let mut out: Vec<(u128, u32)> = Vec::new();
    let mut d: u128 = 2;
    while d.checked_mul(d).is_some_and(|sq| sq <= m) {
        let mut times = 0u32;
        loop {
            trials = trials.saturating_add(1);
            if trials > allowed {
                cx.budget.charge(trials)?;
                return Err(LibError::Budget(BudgetError::Steps));
            }
            if rem_u128(m, d) != 0 {
                break;
            }
            m /= d;
            times += 1;
        }
        if times > 0 {
            out.push((d, times));
        }
        d = if d == 2 { 3 } else { d.saturating_add(2) };
    }
    cx.budget.charge(trials)?;
    if m > 1 {
        out.push((m, 1));
    }
    Ok(out)
}

/// `factors(n)`: every positive divisor in rising order; `n` at least 1.
///
/// Cost: the evaluator charges 1; [`factorise`] charges its trial
/// divisions, and the divisors are counted from the factorisation and
/// charged, 1 each, before any is built.
fn factors(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let n = factor_arg(name, args, 1, FACTORS_NEEDS)?;
    let primes = factorise(n, cx)?;
    let count = primes.iter().fold(1u64, |c, &(_, e)| {
        c.saturating_mul(u64::from(e).saturating_add(1))
    });
    cx.budget.charge(count)?;
    super::collection::ensure_memory(
        cx,
        crate::budget::memory::VALUE
            .saturating_add(count.saturating_mul(crate::budget::memory::LIST_ITEM)),
    )?;
    let mut all: Vec<u128> = vec![1];
    for &(p, e) in &primes {
        let before = all.len();
        let mut power: u128 = 1;
        for _ in 0..e {
            power = power.saturating_mul(p);
            for i in 0..before {
                if let Some(&x) = all.get(i) {
                    all.push(x.saturating_mul(power));
                }
            }
        }
    }
    all.sort_unstable();
    Ok(int_list(all.into_iter().map(Int::from_u128)))
}

/// `prime_factors(n)`: the prime factors with repeats, in rising order; `n` at
/// least 2.
///
/// Cost: the evaluator charges 1; [`factorise`] charges its trial divisions.
fn prime_factors(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let m = factor_arg(name, args, 2, PRIME_FACTORS_NEEDS)?;
    let primes = factorise(m, cx)?;
    let out = primes
        .into_iter()
        .flat_map(|(p, e)| std::iter::repeat_n(p, e as usize));
    Ok(int_list(out.map(Int::from_u128)))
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
    if let Some(Value::Quantity(q)) = args.first() {
        return sqrt_quantity(q, cx);
    }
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

/// `sqrt(q)` of a quantity whose kind has only even powers (library.md
/// section 2): `sqrt(9 m^2)` is `3 m`. A unit with an odd power, such as
/// `km*m`, is first shown in the base unit of the kind. A shown number with
/// no rational root gives a quantity with a constant: `sqrt(2 m^2)` is
/// `sqrt(2) * 1 m`. A kind with an odd power is `wrong_type`, as the checker
/// words it when it knows the kind.
fn sqrt_quantity(q: &Quantity, cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    if q.dimension().half().is_none() {
        let number = crate::types::Type::Number.written(&crate::types::Types::new());
        return Err(LiteralProblem::new(ErrorKind::WrongType, vec![number, q.kind_name()]).into());
    }
    let q = match q.unit().half() {
        Some(_) => q.clone(),
        None => q
            .convert(&q.dimension().base_unit())
            .map_err(quantity_error)?,
    };
    let unit = q.unit().half().ok_or_else(internal)?;
    let shown = Value::Quantity(q.clone().into()).full_text(&crate::types::Types::new());
    let written = format!("sqrt({shown})");
    if q.value().is_negative() {
        let mut p = LiteralProblem::new(ErrorKind::NoExactRoot, vec![written]);
        p.hint = Some((HINT_NEGATIVE_ROOT, Vec::new()));
        return Err(p.into());
    }
    let Some(root) = q.value().sqrt_exact() else {
        // No rational root: the exact root times the unit, a quantity with
        // a constant: `sqrt(2 m^2)` is `sqrt(2) * 1 m`.
        cx.budget.charge_other_op(&[q.value()])?;
        let root = ExactValue::Rat(q.value().clone())
            .sqrt(cx.budget)
            .map_err(|e| exact_error(e, &written))?;
        let n = crate::formula::Formula::from_exact(&root);
        return super::scaled::quantity_value(&n, unit, cx.budget).map_err(|e| match e {
            super::scaled::ScaledError::Formula(e) => exact_error(e, &written),
            super::scaled::ScaledError::Quantity(e) => quantity_error(e),
            super::scaled::ScaledError::Fraction => internal(),
        });
    };
    cx.budget.charge_other_op(&[q.value(), &root])?;
    Ok(Value::Quantity(
        Quantity::of(root, unit).map_err(quantity_error)?.into(),
    ))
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
    if let Some(Value::Quantity(q)) = args.first() {
        let n = to_whole(&[Value::Number(q.value().clone())], cx, mode)?;
        return keep_unit(n, q);
    }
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

/// A rounded number as a quantity in the unit of `q`: `floor(7.9 m)` is
/// `7 m`.
fn keep_unit(n: Value, q: &Quantity) -> Result<Value, LibError> {
    let Value::Number(n) = n else {
        return Err(internal());
    };
    let r = Quantity::of(n, q.unit().clone()).map_err(quantity_error)?;
    Ok(Value::Quantity(r.into()))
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
    if let (Some(Value::Quantity(q)), Some(p)) = (args.first(), args.get(1)) {
        let n = round_places(name, &[Value::Number(q.value().clone()), p.clone()], cx)?;
        return keep_unit(n, q);
    }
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

// ---------------------------------------------------------------------------
// mean, median
// ---------------------------------------------------------------------------

/// `empty_collection`: `mean of an empty list`.
fn empty_of(name: &str) -> LibError {
    LibError::Problem(LiteralProblem::new(
        ErrorKind::EmptyCollection,
        vec![name.to_string()],
    ))
}

/// The mean, and the median, of the range `lo..hi`: `(lo + hi) / 2`,
/// without building it. An empty range is `empty_collection`.
fn range_middle(name: &str, lo: &Int, hi: &Int, cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    if lo > hi {
        return Err(empty_of(name));
    }
    let (a, b) = (Rat::from_int(lo.clone()), Rat::from_int(hi.clone()));
    let total = &a + &b;
    let half = total
        .checked_div(&Rat::from_i64(2))
        .map_err(|_| internal())?;
    cx.budget.charge_add_like(&[&a, &b, &total])?;
    cx.budget.charge_other_op(&[&total, &half])?;
    Ok(Value::Number(half))
}

/// `mean(xs)`: the items added left to right, each addition charged as in
/// `sum`, then one division by their count. Of quantities, the result is in
/// the unit of the first item. A temperature cannot be added to another, so
/// the mean of temperatures is the first less the mean of its differences
/// from each item, which is again a temperature in the first item's unit.
fn mean(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let list = args.first().ok_or_else(internal)?;
    if let Value::Range(lo, hi) = list {
        return range_middle(name, lo, hi, cx);
    }
    let all: Vec<Value> = items(list)?.collect();
    mean_of(name, all, cx)
}

/// The mean of `all`, which is not a range; see [`mean`].
fn mean_of(name: &str, all: Vec<Value>, cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let count = Rat::from_usize(all.len());
    let mut rest = all.into_iter();
    let Some(first) = rest.next() else {
        return Err(empty_of(name));
    };
    let divide = |total: &Rat, cx: &mut LibCx<'_>| -> Result<Rat, LibError> {
        let r = total.checked_div(&count).map_err(|_| internal())?;
        cx.budget.charge_other_op(&[total, &count, &r])?;
        cx.budget.check_digits(&r)?;
        Ok(r)
    };
    let others: Vec<Value> = rest.collect();
    if matches!(first, Value::Exact(_)) || others.iter().any(|v| matches!(v, Value::Exact(_))) {
        let total = exact_fold(first, Box::new(others.into_iter()), false, cx)?;
        let total = value_to_exact(&total).ok_or_else(internal)?;
        let share = ExactValue::Rat(Rat::one().checked_div(&count).map_err(|_| internal())?);
        let r = total.mul(&share).map_err(|e| exact_error(e, ""))?;
        charge_exact(&[&total, &share, &r], cx)?;
        return Ok(exact_to_value(r));
    }
    match first {
        Value::Number(mut acc) => {
            for item in others {
                let Value::Number(x) = item else {
                    return Err(internal());
                };
                let next = &acc + &x;
                cx.budget.charge_add_like(&[&acc, &x, &next])?;
                cx.budget.check_digits(&next)?;
                acc = next;
            }
            Ok(Value::Number(divide(&acc, cx)?))
        }
        Value::Quantity(q) => {
            let first: Quantity = (*q).clone();
            let temperature = first.dimension().is_temperature();
            // The total, or for temperatures the total of `first - x`.
            let mut acc: Option<Quantity> = (!temperature).then(|| first.clone());
            for item in &others {
                let Value::Quantity(x) = item else {
                    return Err(internal());
                };
                let term = if temperature {
                    let d = first.sub(x).map_err(quantity_error)?;
                    cx.budget
                        .charge_add_like(&[first.value(), x.value(), d.value()])?;
                    d
                } else {
                    (**x).clone()
                };
                let next = match &acc {
                    None => term,
                    Some(a) => {
                        let next = a.add(&term).map_err(quantity_error)?;
                        if term.unit() != a.unit() {
                            cx.budget.charge_other_op(&[term.value(), next.value()])?;
                        }
                        cx.budget
                            .charge_add_like(&[a.value(), term.value(), next.value()])?;
                        next
                    }
                };
                cx.budget.check_digits(next.value())?;
                acc = Some(next);
            }
            let Some(total) = acc else {
                // One temperature: its own mean.
                return Ok(Value::Quantity(first.into()));
            };
            let share = total.div_number(&count).map_err(quantity_error)?;
            cx.budget
                .charge_other_op(&[total.value(), &count, share.value()])?;
            cx.budget.check_digits(share.value())?;
            if temperature {
                let r = first.sub(&share).map_err(quantity_error)?;
                cx.budget
                    .charge_add_like(&[first.value(), share.value(), r.value()])?;
                cx.budget.check_digits(r.value())?;
                return Ok(Value::Quantity(r.into()));
            }
            Ok(Value::Quantity(share.into()))
        }
        _ => Err(internal()),
    }
}

/// `median(xs)`: the middle item in the order of `sort`, or for an even
/// count the mean of the two middle items, charged as `mean` of two. The
/// comparisons of the sort are not charged, as in `sort` itself.
fn median(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let list = args.first().ok_or_else(internal)?;
    if let Value::Range(lo, hi) = list {
        return range_middle(name, lo, hi, cx);
    }
    let all: Vec<Value> = items(list)?.collect();
    let unit = match all.first() {
        Some(Value::Quantity(q)) => Some(q.unit().clone()),
        _ => None,
    };
    let sorted = super::collection::merge_sort(all);
    let n = sorted.len();
    if n == 0 {
        return Err(empty_of(name));
    }
    let upper = sorted.get(n / 2).cloned().ok_or_else(internal)?;
    let middle = if n % 2 == 1 {
        upper
    } else {
        let lower = sorted.get(n / 2 - 1).cloned().ok_or_else(internal)?;
        mean_of(name, vec![lower, upper], cx)?
    };
    // Of quantities, in the unit of the first item of the list.
    match (&middle, unit) {
        (Value::Quantity(q), Some(unit)) if *q.unit() != unit => {
            let r = q.convert(&unit).map_err(quantity_error)?;
            cx.budget.charge_other_op(&[q.value(), r.value()])?;
            cx.budget.check_digits(r.value())?;
            Ok(Value::Quantity(r.into()))
        }
        _ => Ok(middle),
    }
}

// ---------------------------------------------------------------------------
// text with places
// ---------------------------------------------------------------------------

/// The most places `text(x, places)` writes.
const MAX_PLACES: i64 = 1000;
/// What `text(x, places)` needs of `places`.
const PLACES_NEEDS: &str = "a whole number from 0 to 1000";

/// The rule on the places of `text(x, places)`: 0 to 1000. A value that is
/// not whole is left to the wholeness check.
fn places_problem(name: &str, n: &Rat) -> Option<LiteralProblem> {
    let outside = *n < Rat::zero() || *n > Rat::from_i64(MAX_PLACES);
    (n.is_whole() && outside).then(|| invalid(name, PLACES_NEEDS, n.to_text()))
}

/// `x` written with exactly `places` digits after the point, rounded as
/// `round(x, places)` rounds: a half away from zero. Charged as `round`:
/// three operations on numbers the size of `x` times `10^places`, then one
/// conversion to decimal text.
fn fixed_places(x: &Rat, places: u32, cx: &mut LibCx<'_>) -> Result<String, LibError> {
    let r = match x.round_places(u64::from(places), cx.limits.number_digits) {
        Ok(r) => r,
        Err(NumError::TooLarge) => return Err(BudgetError::Digits.into()),
        Err(_) => return Err(internal()),
    };
    let scale = Rat::from_int(Int::from_i64(10).pow(u64::from(places)));
    let scaled = &r * &scale;
    cx.budget.check_digits(&scaled)?;
    for _ in 0..3 {
        cx.budget.charge_other_op(&[x, &scaled])?;
    }
    let n = scaled.to_int().ok_or_else(internal)?;
    let digits = n.magnitude().to_decimal();
    let width = usize::try_from(places).unwrap_or(usize::MAX);
    let mut out = String::new();
    if n.is_negative() {
        out.push('-');
    }
    let padded = format!("{digits:0>w$}", w = width.saturating_add(1));
    let point = padded.len().saturating_sub(width);
    out.push_str(padded.get(..point).unwrap_or(""));
    if width > 0 {
        out.push('.');
        out.push_str(padded.get(point..).unwrap_or(""));
    }
    Ok(out)
}

/// `text(x, places)` and `text(q, places)`: see [`fixed_places`]; a quantity
/// is written with its unit after a space, as an answer writes it.
fn text_places(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    exact_not_whole(name, args, 1)?;
    let p = number_arg(args, 1)?;
    if let Some(problem) = places_problem(name, p) {
        return Err(LibError::Problem(problem));
    }
    let places = whole_arg(name, args, 1)?
        .to_u64()
        .and_then(|p| u32::try_from(p).ok())
        .ok_or_else(internal)?;
    let written = match args.first() {
        Some(Value::Number(x)) => fixed_places(x, places, cx)?,
        Some(Value::Quantity(q)) => {
            format!("{} {}", fixed_places(q.value(), places, cx)?, q.unit())
        }
        Some(Value::Exact(x)) => {
            // x · 10^places rounded half away from zero, then divided back.
            let v = ExactValue::Real((**x).clone());
            let scale = Rat::from_int(Int::from_i64(10).pow(u64::from(places)));
            let scaled = v
                .mul(&ExactValue::Rat(scale.clone()))
                .map_err(|e| exact_error(e, ""))?;
            let r = exact_whole_of(&scaled, Whole::Round)?;
            let rounded = Rat::from_int(r)
                .checked_div(&scale)
                .map_err(|_| internal())?;
            let rv = ExactValue::Rat(rounded.clone());
            charge_exact(&[&v, &scaled, &rv], cx)?;
            fixed_places(&rounded, places, cx)?
        }
        _ => return Err(internal()),
    };
    Ok(Value::text(&written))
}

#[cfg(test)]
#[path = "number_tests.rs"]
mod tests;

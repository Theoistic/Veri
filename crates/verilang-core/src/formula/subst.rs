//! `with`; exact evaluation; comparing two formulas; the substitution check used to verify
//! `solve`.
//!
//! **Comparing formulas** ([`compare_eq`]) gives a [`Truth`]:
//!
//! - `True` when the two are the same function: equal canonical forms for polynomials and
//!   their fractions (equal as rational functions, compared by cross-multiplication), equal
//!   exact values for formulas without symbols, or equal generalised fractions, in which each
//!   call and each power that is not a whole power is an opaque factor.
//! - `False` only when a point is certain to separate them: both have exact values that differ,
//!   or both are polynomials or fractions of polynomials with different canonical forms. A
//!   non-zero rational function is non-zero at some rational point where its denominators are
//!   not zero, so such a point always exists.
//! - `Unknown` otherwise, for example `sin(x)^2 + cos(x)^2` against `1`, or `x * sqrt(2)`
//!   against `x`. This is the only way an unknown truth value arises (guide section 6.3).
//!
//! **Checking a candidate** ([`check_candidate`]) substitutes the values into the equation as
//! the program wrote it, without reducing it first, and evaluates it (guide sections 6.7 and
//! 6.9). A zero denominator anywhere rejects the candidate.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::FormulaError;
use super::exact::{ExactValue, charge_number_op, check_digits};
use super::poly::RatFun;
use super::repr::{Formula, Func, Kind, Symbol, fold};
use super::tidy::{Atoms, generalize};
use crate::budget::Budget;
use crate::num::{Int, Rat, power_too_large};
use crate::truth::Truth;

/// The value of one node from the values of its children, left first.
pub(super) fn apply(
    node: &Formula,
    args: &[ExactValue],
    budget: &mut Budget,
) -> Result<ExactValue, FormulaError> {
    let arg = |i: usize| args.get(i).ok_or(FormulaError::Internal);
    let v = match node.kind() {
        Kind::Num(r) => return Ok(ExactValue::Rat(r.clone())),
        Kind::Sym(s) => return Err(FormulaError::SymbolsLeft(s.clone())),
        Kind::Neg(_) => arg(0)?.neg(),
        Kind::Add(..) => arg(0)?.add(arg(1)?)?,
        Kind::Sub(..) => arg(0)?.sub(arg(1)?)?,
        Kind::Mul(..) => arg(0)?.mul(arg(1)?)?,
        Kind::Div(..) => arg(0)?.div(arg(1)?)?,
        Kind::Pow(..) => return apply_pow(arg(0)?, arg(1)?, budget),
        Kind::Call(func, _) => return apply_call(*func, arg(0)?, budget),
    };
    let mut all: Vec<&ExactValue> = args.iter().collect();
    all.push(&v);
    charge_number_op(&all, budget)?;
    check_digits(&v, budget)?;
    Ok(v)
}

/// `base^exp` exactly: a whole exponent always; a half-integer exponent through the square
/// root, so `2^(1 / 2)` is `sqrt(2)` (library.md section 2); another fraction only when the
/// root of a fraction is exact, as `Rat::pow` decides. Anything else is
/// [`FormulaError::NoExactRoot`].
pub(super) fn apply_pow(
    base: &ExactValue,
    exp: &ExactValue,
    budget: &mut Budget,
) -> Result<ExactValue, FormulaError> {
    let Some(e) = exp.as_rat() else {
        return Err(FormulaError::NoExactRoot);
    };
    let limit = budget.limits().number_digits;
    let v = if e.is_whole() {
        base.pow_int(e.numer(), budget)?
    } else if e.denom() == &Int::from_i64(2) {
        if let ExactValue::Rat(b) = base
            && power_too_large(b, e, limit)
        {
            return Err(FormulaError::TooLarge);
        }
        base.sqrt(budget)?.pow_int(e.numer(), budget)?
    } else {
        match base {
            ExactValue::Rat(b) => ExactValue::Rat(b.pow(e, limit)?),
            ExactValue::Real(_) => return Err(FormulaError::NoExactRoot),
        }
    };
    charge_number_op(&[base, exp, &v], budget)?;
    check_digits(&v, budget)?;
    Ok(v)
}

/// A library function at an exact value: `sqrt` and `abs` exactly; `sin(0) = 0`,
/// `cos(0) = 1`, `exp(0) = 1` and `log(1) = 0`; any other value of `sin`, `cos`, `exp` or `log`
/// is [`FormulaError::NoExactValue`].
pub(super) fn apply_call(
    func: Func,
    v: &ExactValue,
    budget: &mut Budget,
) -> Result<ExactValue, FormulaError> {
    let r = match func {
        Func::Sqrt => v.sqrt(budget)?,
        Func::Abs => v.abs(),
        Func::Sin if v.is_zero() => ExactValue::Rat(Rat::zero()),
        Func::Cos | Func::Exp if v.is_zero() => ExactValue::Rat(Rat::one()),
        Func::Log if v.is_one() => ExactValue::Rat(Rat::zero()),
        Func::Sin | Func::Cos | Func::Exp | Func::Log => {
            return Err(FormulaError::NoExactValue(func));
        }
    };
    charge_number_op(&[v, &r], budget)?;
    check_digits(&r, budget)?;
    Ok(r)
}

/// The symbols of a formula, in alphabetical order. One step per node.
pub fn symbols(f: &Formula, budget: &mut Budget) -> Result<BTreeSet<Symbol>, FormulaError> {
    let mut out = BTreeSet::new();
    let mut stack = vec![f];
    while let Some(node) = stack.pop() {
        budget.charge(1)?;
        if !node.has_symbols() {
            continue;
        }
        if let Kind::Sym(s) = node.kind() {
            out.insert(s.clone());
        }
        let (a, b) = node.children();
        stack.extend(a);
        stack.extend(b);
    }
    Ok(out)
}

/// The value of a formula with no symbols left, evaluated as it stands: a fraction, or an
/// [`ExactReal`](super::ExactReal) when square roots are involved. A symbol left is
/// [`FormulaError::SymbolsLeft`] naming the first in alphabetical order; a zero divisor is
/// [`FormulaError::DivisionByZero`]; a value with no exact form is
/// [`FormulaError::NoExactRoot`], [`FormulaError::NegativeRoot`],
/// [`FormulaError::MixedRoots`] or [`FormulaError::NoExactValue`].
pub fn exact_value(f: &Formula, budget: &mut Budget) -> Result<ExactValue, FormulaError> {
    if f.has_symbols() {
        let first = symbols(f, budget)?.into_iter().next();
        return Err(first.map_or(FormulaError::Internal, FormulaError::SymbolsLeft));
    }
    fold(f, budget, |node, args, budget| apply(node, &args, budget))
}

/// `f with s = value`: every `s` replaced by `value`, the rest of the tree kept as it was
/// built and shared. One step per node.
pub fn with_symbol(
    f: &Formula,
    s: &Symbol,
    value: &Formula,
    budget: &mut Budget,
) -> Result<Formula, FormulaError> {
    let mut map = BTreeMap::new();
    map.insert(s.clone(), value.clone());
    substitute_all(f, &map, budget)
}

/// Every symbol of `map` replaced by its formula at once, so a value may mention another
/// symbol of the map without being substituted again. One step per node.
pub fn substitute_all(
    f: &Formula,
    map: &BTreeMap<Symbol, Formula>,
    budget: &mut Budget,
) -> Result<Formula, FormulaError> {
    fold(f, budget, |node, args, _| match node.kind() {
        Kind::Sym(s) => Ok(map.get(s).cloned().unwrap_or_else(|| node.clone())),
        _ => node.with_children(&args),
    })
}

/// Whether two formulas are equal, as the module documentation defines it. A formula without
/// symbols that divides by zero is [`FormulaError::DivisionByZero`], as it would be anywhere a
/// number is needed; so is a fraction whose denominator is the zero polynomial.
pub fn compare_eq(a: &Formula, b: &Formula, budget: &mut Budget) -> Result<Truth, FormulaError> {
    if !a.has_symbols() && !b.has_symbols() {
        let x = exact_value(a, budget);
        let y = exact_value(b, budget);
        match (x, y) {
            (Ok(x), Ok(y)) => return Ok(Truth::from_bool(x == y)),
            (Err(e), _) | (_, Err(e))
                if !e.is_value_error() || e == FormulaError::DivisionByZero =>
            {
                return Err(e);
            }
            _ => {}
        }
    }
    let x = RatFun::from_formula(a, budget)?;
    let y = RatFun::from_formula(b, budget)?;
    if let (Some(x), Some(y)) = (x, y) {
        return Ok(Truth::from_bool(x.equals(&y, budget)?));
    }
    let mut atoms = Atoms::default();
    let x = generalize(a, &mut atoms, budget)?;
    let y = generalize(b, &mut atoms, budget)?;
    if x.equals(&y, budget)? {
        Ok(Truth::True)
    } else {
        Ok(Truth::Unknown)
    }
}

/// Whether two constants (no symbol but `pi`; values, so defined) differ by a nonzero
/// number once their parts with no exact value are left as atoms, as [`compare_eq`]
/// generalises them: `sqrt(pi)^2 + 1 / 10^60` and `sqrt(pi)^2 + 1 / 10^61`. They then differ
/// by that number whatever the atoms are. The difference is reduced to its canonical form,
/// which can be costly: the caller bounds it.
pub fn differ_by_a_number(
    a: &Formula,
    b: &Formula,
    budget: &mut Budget,
) -> Result<bool, FormulaError> {
    if !super::only_pi(a) || !super::only_pi(b) {
        return Ok(false);
    }
    let mut atoms = Atoms::default();
    let x = generalize(a, &mut atoms, budget)?;
    let y = generalize(b, &mut atoms, budget)?;
    let d = x.sub(&y, budget)?.canonical(budget)?;
    Ok(d.as_constant().is_some_and(|c| !c.is_zero()))
}

/// The order of two formulas with no symbols left, by their exact values. A symbol left is
/// [`FormulaError::SymbolsLeft`], as for `<` on such a formula (output.md section 5).
pub fn compare_order(
    a: &Formula,
    b: &Formula,
    budget: &mut Budget,
) -> Result<Ordering, FormulaError> {
    let x = exact_value(a, budget)?;
    let y = exact_value(b, budget)?;
    x.try_cmp_exact(&y)
}

/// The relation of an equation or inequality.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rel {
    /// `=`.
    Eq,
    /// `<`.
    Lt,
    /// `<=`.
    Le,
    /// `>`.
    Gt,
    /// `>=`.
    Ge,
}

impl Rel {
    /// Whether the relation holds between two values in this order.
    pub fn holds(self, order: Ordering) -> bool {
        match self {
            Rel::Eq => order == Ordering::Equal,
            Rel::Lt => order == Ordering::Less,
            Rel::Le => order != Ordering::Greater,
            Rel::Gt => order == Ordering::Greater,
            Rel::Ge => order != Ordering::Less,
        }
    }
}

/// What substituting a candidate into an equation as written showed. Only
/// [`CandidateCheck::Holds`] accepts the candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CandidateCheck {
    /// The relation holds.
    Holds,
    /// The relation is false, or a side is undefined there (the square root of a negative
    /// number).
    Fails,
    /// A denominator is zero, or zero is raised to a negative power: the candidate is rejected
    /// (guide section 6.7, "Checking candidates").
    ZeroDenominator,
    /// The check cannot be decided exactly, for example a value of `sin` or a nested root. The
    /// candidate is not verified and must not be reported.
    Undecided,
}

/// Classifies an error met while evaluating a substituted equation.
fn classify(e: FormulaError) -> Result<CandidateCheck, FormulaError> {
    match e {
        FormulaError::DivisionByZero => Ok(CandidateCheck::ZeroDenominator),
        FormulaError::NegativeRoot => Ok(CandidateCheck::Fails),
        e if e.is_value_error() => Ok(CandidateCheck::Undecided),
        e => Err(e),
    }
}

// The generalised polynomial identity is valid only on the domain of
// its two sides. For a closed candidate whose radicals do not fit a
// quadratic surd, first certify that every subexpression is defined.
fn defined_radical(f: &Formula, budget: &mut Budget) -> Result<bool, FormulaError> {
    let mut stack = vec![f];
    while let Some(node) = stack.pop() {
        budget.charge(1)?;
        match node.kind() {
            Kind::Num(_) | Kind::Neg(_) | Kind::Add(..) | Kind::Sub(..) | Kind::Mul(..) => {}
            Kind::Div(_, den) if den.as_num().is_some_and(|n| !n.is_zero()) => {}
            Kind::Pow(_, e)
                if e.as_num().is_some_and(|n| {
                    !n.is_negative() && (n.is_whole() || n.denom().to_u64() == Some(3))
                }) => {}
            Kind::Call(Func::Sqrt, arg)
                if matches!(arg.kind(), Kind::Call(Func::Sqrt, _))
                    || arg.as_num().is_some_and(|n| !n.is_negative()) => {}
            _ => return Ok(false),
        }
        let (a, b) = node.children();
        stack.extend(a);
        stack.extend(b);
    }
    Ok(true)
}

/// Substitutes the candidate values into `lhs rel rhs` as the program wrote it, without
/// reducing it first, and checks the relation (guide sections 6.7 and 6.9).
///
/// With no symbols left, both sides are evaluated exactly as they stand, so a denominator that
/// is zero at the candidate rejects it even where reducing the equation would cancel it. With
/// symbols left (a solution in terms of other symbols, or a family), every denominator is
/// checked not to be the zero polynomial, and the equation must hold as an identity; an
/// inequality with symbols left is [`CandidateCheck::Undecided`].
pub fn check_candidate(
    lhs: &Formula,
    rel: Rel,
    rhs: &Formula,
    values: &[(Symbol, Formula)],
    budget: &mut Budget,
) -> Result<CandidateCheck, FormulaError> {
    let map: BTreeMap<Symbol, Formula> = values.iter().cloned().collect();
    let l = substitute_all(lhs, &map, budget)?;
    let r = substitute_all(rhs, &map, budget)?;
    if !l.has_symbols() && !r.has_symbols() {
        match (exact_value(&l, budget), exact_value(&r, budget)) {
            (Ok(lv), Ok(rv)) => {
                return Ok(if rel.holds(lv.try_cmp_exact(&rv)?) {
                    CandidateCheck::Holds
                } else {
                    CandidateCheck::Fails
                });
            }
            (a, b) => {
                for e in [a.err(), b.err()].into_iter().flatten() {
                    if !matches!(
                        e,
                        FormulaError::MixedRoots
                            | FormulaError::NoExactRoot
                            | FormulaError::Unfactored
                    ) {
                        return classify(e);
                    }
                }
                if rel != Rel::Eq || !defined_radical(&l, budget)? || !defined_radical(&r, budget)?
                {
                    return Ok(CandidateCheck::Undecided);
                }
            }
        }
    }
    if has_zero_divisor(&l, budget)? || has_zero_divisor(&r, budget)? {
        return Ok(CandidateCheck::ZeroDenominator);
    }
    if rel != Rel::Eq {
        return Ok(CandidateCheck::Undecided);
    }
    match compare_eq(&l, &r, budget) {
        Ok(Truth::True) => Ok(CandidateCheck::Holds),
        Ok(Truth::False) => Ok(CandidateCheck::Fails),
        Ok(Truth::Unknown) => Ok(CandidateCheck::Undecided),
        Err(e) => classify(e),
    }
}

/// Whether some divisor in the formula, as written, is identically zero, or zero is raised to
/// a negative power.
fn has_zero_divisor(f: &Formula, budget: &mut Budget) -> Result<bool, FormulaError> {
    let mut stack = vec![f];
    while let Some(node) = stack.pop() {
        budget.charge(1)?;
        let suspect = match node.kind() {
            Kind::Div(_, d) => is_identically_zero(d, budget)?,
            Kind::Pow(base, e) if !e.has_symbols() => {
                let negative = match exact_value(e, budget) {
                    Ok(v) => v.signum() < 0,
                    Err(e) if !e.is_value_error() => return Err(e),
                    Err(_) => false,
                };
                negative && is_identically_zero(base, budget)?
            }
            _ => false,
        };
        if suspect {
            return Ok(true);
        }
        let (a, b) = node.children();
        stack.extend(a);
        stack.extend(b);
    }
    Ok(false)
}

/// Whether a formula is zero for every value of its symbols, as far as exact means can tell.
fn is_identically_zero(f: &Formula, budget: &mut Budget) -> Result<bool, FormulaError> {
    if !f.has_symbols() {
        return match exact_value(f, budget) {
            Ok(v) => Ok(v.is_zero()),
            Err(e) if !e.is_value_error() => Err(e),
            Err(_) => Ok(false),
        };
    }
    let mut atoms = Atoms::default();
    match generalize(f, &mut atoms, budget) {
        Ok(g) => Ok(g.is_zero() || g.canonical(budget)?.is_zero()),
        Err(FormulaError::DivisionByZero) => Ok(true),
        Err(e) if !e.is_value_error() => Err(e),
        Err(_) => Ok(false),
    }
}

/// One end of an interval of an inequality's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    /// Where the interval ends.
    pub value: ExactValue,
    /// Whether the end belongs to the interval (`<=`, `>=`).
    pub closed: bool,
}

/// An interval of an inequality's answer; a missing end is unbounded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interval {
    /// The lower end, or `None` for no lower bound.
    pub low: Option<Bound>,
    /// The upper end, or `None` for no upper bound.
    pub high: Option<Bound>,
}

impl Interval {
    /// Whether the interval contains `v`.
    pub fn contains(&self, v: &ExactValue) -> bool {
        self.try_contains(v).unwrap_or(false)
    }

    /// Whether the interval contains `v`; an unexpected failure of the exact comparison is
    /// [`FormulaError::Internal`].
    pub fn try_contains(&self, v: &ExactValue) -> Result<bool, FormulaError> {
        let above = match &self.low {
            None => true,
            Some(b) => match v.try_cmp_exact(&b.value)? {
                Ordering::Greater => true,
                Ordering::Equal => b.closed,
                Ordering::Less => false,
            },
        };
        let below = match &self.high {
            None => true,
            Some(b) => match v.try_cmp_exact(&b.value)? {
                Ordering::Less => true,
                Ordering::Equal => b.closed,
                Ordering::Greater => false,
            },
        };
        Ok(above && below)
    }
}

/// Verifies an answer in intervals for `lhs rel rhs` in the unknown `x` (guide section 6.9):
/// every endpoint is substituted into the matching equation `lhs = rhs`, which must hold or
/// have a zero denominator there, and
/// then one point is tested at every endpoint, inside every gap between two endpoints and
/// beyond the outermost ones: the inequality must hold there exactly when the answer contains
/// the point. That no endpoint is missing rests on the method. `false` when any test fails or
/// cannot be decided.
pub fn verify_intervals(
    lhs: &Formula,
    rel: Rel,
    rhs: &Formula,
    x: &Symbol,
    answer: &[Interval],
    budget: &mut Budget,
) -> Result<bool, FormulaError> {
    let mut ends: Vec<ExactValue> = Vec::new();
    for i in answer {
        for b in [&i.low, &i.high].into_iter().flatten() {
            budget.charge(1)?;
            let mut seen = false;
            for e in &ends {
                if e.try_cmp_exact(&b.value)? == Ordering::Equal {
                    seen = true;
                }
            }
            if !seen {
                ends.push(b.value.clone());
            }
        }
    }
    // Insertion sort with the checked comparison: an internal failure is reported, never
    // guessed. One step per comparison.
    let mut sorted: Vec<ExactValue> = Vec::with_capacity(ends.len());
    for e in ends {
        let mut at = sorted.len();
        for (i, s) in sorted.iter().enumerate() {
            budget.charge(1)?;
            if e.try_cmp_exact(s)? == Ordering::Less {
                at = i;
                break;
            }
        }
        sorted.insert(at, e);
    }
    let ends = sorted;
    let test =
        |v: &ExactValue, rel: Rel, budget: &mut Budget| -> Result<CandidateCheck, FormulaError> {
            let value = Formula::from_exact(v);
            check_candidate(lhs, rel, rhs, &[(x.clone(), value)], budget)
        };
    // An endpoint where a denominator is zero is a break point too; it is tested below, and
    // must then lie outside the answer.
    for e in &ends {
        if !matches!(
            test(e, Rel::Eq, budget)?,
            CandidateCheck::Holds | CandidateCheck::ZeroDenominator
        ) {
            return Ok(false);
        }
    }
    let mut samples: Vec<ExactValue> = Vec::new();
    match (ends.first(), ends.last()) {
        (Some(first), Some(last)) => {
            samples.push(ExactValue::Rat(Rat::from_int(
                &first.floor()? - &Int::one(),
            )));
            for (i, e) in ends.iter().enumerate() {
                samples.push(e.clone());
                if let Some(next) = ends.get(i + 1) {
                    samples.push(ExactValue::Rat(rational_between(e, next, budget)?));
                }
            }
            samples.push(ExactValue::Rat(Rat::from_int(&last.floor()? + &Int::one())));
        }
        _ => samples.push(ExactValue::Rat(Rat::zero())),
    }
    for s in &samples {
        let holds = match test(s, rel, budget)? {
            CandidateCheck::Holds => true,
            CandidateCheck::Fails | CandidateCheck::ZeroDenominator => false,
            CandidateCheck::Undecided => return Ok(false),
        };
        let mut covered = false;
        for i in answer {
            if i.try_contains(s)? {
                covered = true;
            }
        }
        if holds != covered {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A fraction strictly between `low` and `high`, for `low < high`: their midpoint when both are
/// fractions, otherwise `(floor(low · 2^k) + 1) / 2^k` for the least `k` that falls below
/// `high`. One step per `k` tried. [`FormulaError::Internal`] when `low >= high`.
pub fn rational_between(
    low: &ExactValue,
    high: &ExactValue,
    budget: &mut Budget,
) -> Result<Rat, FormulaError> {
    if low.try_cmp_exact(high)? != Ordering::Less {
        return Err(FormulaError::Internal);
    }
    if let (Some(a), Some(b)) = (low.as_rat(), high.as_rat()) {
        return Ok(Rat::new(Int::one(), Int::from_i64(2))? * (a + b));
    }
    let mut scale = Rat::one();
    let two = Rat::from_i64(2);
    loop {
        budget.charge(1)?;
        let scaled = low.mul(&ExactValue::Rat(scale.clone()))?;
        let m = &scaled.floor()? + &Int::one();
        let q = Rat::from_int(m).checked_div(&scale)?;
        budget.check_digits(&q)?;
        if ExactValue::Rat(q.clone()).try_cmp_exact(high)? == Ordering::Less {
            return Ok(q);
        }
        scale = &scale * &two;
    }
}

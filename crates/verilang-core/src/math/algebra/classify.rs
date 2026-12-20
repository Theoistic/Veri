//! Decides the kind of each equation from its shape and routes it; anything unrecognised is
//! `unknown`.
//!
//! One relation and one unknown `x`. First every part without symbols that is a call or a power
//! with a rational value is folded to that value (`sqrt(4)` is `2`). Then the written sides are
//! scanned for the places where `x` occurs:
//!
//! | Where `x` occurs | Kind | Module |
//! | --- | --- | --- |
//! | inside `sin`, `cos`, `exp` or `log`, in a power with a symbolic or non-half fractional exponent | none | `unknown` |
//! | the relation is `<`, `<=`, `>` or `>=`, under no root and in no exponent | inequality | `inequality` |
//! | inside `abs` (and under no root, in no exponent) | absolute values | `absolute` |
//! | inside `sqrt` or a power `S^(k / 2)` (and in no exponent) | square root | `radical` |
//! | in an exponent | exponential | `exponential` |
//! | in a written denominator | unknown in a denominator | `rational` |
//! | only in sums, products and whole powers | polynomial | below |
//!
//! A polynomial whose numbers include exact roots (`sqrt(2) * x = 2`) goes to `linear`, which
//! takes it when it is linear in `x` with one radicand.
//!
//! A polynomial `lhs - rhs = N / D` (with `D` free of `x`) goes to `quadratic` when `N` has
//! degree 2 in `x` and numeric coefficients, and to `linear` when it has degree 1 or 0 (the
//! degenerate cases). A symbolic quadratic goes to `higher`, and a higher-degree
//! polynomial goes to `factor` with a separate Sturm count.
//!
//! Linear systems use elimination. When one of two equations is linear, `higher`
//! can also substitute into the other equation and solve for the second variable; failing
//! that, an equation linear in one unknown with a numeric coefficient is substituted into the
//! others, in a system of up to four equations in the unknowns alone.

use crate::budget::Budget;
use crate::engine::{Relation, SolveOutcome};
use crate::formula::{Formula, Func, Kind, Poly, Rel, Symbol};

use super::{
    Fail, R, Roots, absolute, complete_every, complete_none, complete_values, difference,
    exponential, fold, fold_constants, inequality, linear, poly_roots, radical, rational,
    rational_value, round,
};

/// Routes a `solve` to its method.
pub(super) fn route(eqs: &[Relation], unknowns: &[Symbol], budget: &mut Budget) -> R<SolveOutcome> {
    if eqs.is_empty() || unknowns.is_empty() {
        return Err(Fail::NoMethod);
    }
    for (i, u) in unknowns.iter().enumerate() {
        round(budget)?;
        if unknowns.iter().skip(i + 1).any(|v| v == u) {
            return Err(Fail::NoMethod);
        }
    }
    match (eqs, unknowns) {
        ([eq], [x]) => single(eq, x, budget),
        _ => match linear::solve_system(eqs, unknowns, budget) {
            Err(Fail::NoMethod) => match super::higher::pair(eqs, unknowns, budget) {
                Err(Fail::NoMethod) => super::higher::substitute(eqs, unknowns, budget),
                other => other,
            },
            other => other,
        },
    }
}

/// Where the unknown occurs in a formula.
#[derive(Clone, Copy, Debug, Default)]
struct Shape {
    /// Inside `abs`.
    abs: bool,
    /// Inside `sqrt`, or in the base of a power `S^(k / 2)`.
    root: bool,
    /// In an exponent.
    exponent: bool,
    /// In a written denominator, or the base of a negative whole power.
    denominator: bool,
    /// Anywhere no algebra method covers.
    other: bool,
}

impl Shape {
    fn join(self, o: Shape) -> Shape {
        Shape {
            abs: self.abs || o.abs,
            root: self.root || o.root,
            exponent: self.exponent || o.exponent,
            denominator: self.denominator || o.denominator,
            other: self.other || o.other,
        }
    }
}

/// Scans a formula for the places where `x` occurs.
fn scan(f: &Formula, x: &Symbol, budget: &mut Budget) -> R<Shape> {
    let mut shape = Shape::default();
    fold(f, budget, |node, kids: Vec<bool>, budget| {
        let left = kids.first().copied().unwrap_or(false);
        let right = kids.get(1).copied().unwrap_or(false);
        match node.kind() {
            Kind::Sym(s) => return Ok(s == x),
            Kind::Call(func, _) if left => match func {
                Func::Abs => shape.abs = true,
                Func::Sqrt => shape.root = true,
                Func::Sin | Func::Cos | Func::Exp | Func::Log => shape.other = true,
            },
            Kind::Div(..) if right => shape.denominator = true,
            Kind::Pow(_, e) => {
                if right {
                    shape.exponent = true;
                } else if left {
                    match rational_value(e, budget)? {
                        Some(r) if r.is_whole() => {
                            if r.is_negative() {
                                shape.denominator = true;
                            }
                        }
                        Some(r) if r.denom() == &crate::num::Int::from_i64(2) => {
                            shape.root = true;
                        }
                        _ => shape.other = true,
                    }
                }
            }
            _ => {}
        }
        Ok(left || right)
    })?;
    Ok(shape)
}

/// One relation in one unknown.
pub(super) fn single(eq: &Relation, x: &Symbol, budget: &mut Budget) -> R<SolveOutcome> {
    let lhs = fold_constants(&eq.lhs, budget)?;
    let rhs = fold_constants(&eq.rhs, budget)?;
    let shape = scan(&lhs, x, budget)?.join(scan(&rhs, x, budget)?);
    if shape.other {
        return if eq.rel == Rel::Eq {
            radical::isolate(&lhs, &rhs, x, budget)
        } else {
            Err(Fail::NoMethod)
        };
    }
    if eq.rel != Rel::Eq {
        if shape.root || shape.exponent {
            return Err(Fail::NoMethod);
        }
        if !shape.abs && !shape.denominator {
            let p = polynomial_of(&lhs, &rhs, budget)?;
            match inequality::solve(&p, eq.rel, x, budget) {
                Err(Fail::NoMethod) => {}
                other => return other,
            }
        }
        return inequality::cases(&lhs, &rhs, eq.rel, x, budget);
    }
    if shape.abs {
        if shape.root || shape.exponent {
            return Err(Fail::NoMethod);
        }
        return absolute::solve(&lhs, &rhs, eq, x, budget);
    }
    if shape.root {
        if shape.exponent {
            return Err(Fail::NoMethod);
        }
        return match radical::solve(&lhs, &rhs, eq, x, budget) {
            Err(Fail::NoMethod) => radical::isolate(&lhs, &rhs, x, budget),
            result => result,
        };
    }
    if shape.exponent {
        return exponential::solve(&lhs, &rhs, x, budget);
    }
    if shape.denominator {
        return rational::solve(&lhs, &rhs, eq, x, budget);
    }
    match difference(&lhs, &rhs, budget)? {
        Some(f) => polynomial(f.numerator(), f.denominator(), x, budget),
        // A part without symbols that is no fraction, such as `sqrt(2)`.
        None => linear::solve_exact(&lhs, &rhs, x, budget),
    }
}

/// `lhs - rhs` as a polynomial (its denominator a number), for an inequality.
fn polynomial_of(lhs: &Formula, rhs: &Formula, budget: &mut Budget) -> R<Poly> {
    let Some(f) = difference(lhs, rhs, budget)? else {
        return Err(Fail::NoMethod);
    };
    f.as_poly(budget)?.ok_or(Fail::NoMethod)
}

/// `n / d = 0` for `x`, with `d` free of `x`: `quadratic` for degree 2 with numeric
/// coefficients, `linear` for degree 1 or 0, `unknown` otherwise.
pub(super) fn polynomial(n: &Poly, d: &Poly, x: &Symbol, budget: &mut Budget) -> R<SolveOutcome> {
    if d.degree_in(x) > 0 {
        return Err(Fail::NoMethod);
    }
    let numeric = n.symbols().iter().all(|s| s == x) && d.as_constant().is_some();
    match n.degree_in(x) {
        0 | 1 if !numeric => linear::solve_symbolic(n, d, x, budget),
        2 if !numeric => super::higher::quadratic(n, d, x, budget),
        3.. if numeric => super::factor::solve(n, x, budget),
        0..=2 if numeric => match poly_roots(n, x, budget)? {
            Roots::Every => Ok(complete_every(x, Vec::new())),
            Roots::Values(v) if v.is_empty() => Ok(complete_none()),
            Roots::Values(v) => Ok(complete_values(x, &v)),
        },
        _ => Err(Fail::NoMethod),
    }
}

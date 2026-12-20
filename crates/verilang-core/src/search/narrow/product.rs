//! Kind 4: a comparison of sums of products of binders and whole-number
//! literals (implementation guide section 6.7, "What kind 4 removes"), and
//! the polynomials that `find … lowest` and `find … highest` bound with.
//!
//! Every number here is an exact whole number (`num::Int`). The least and
//! greatest value of each term are found by interval multiplication over the
//! least and greatest possible values of its binders, a power of one binder
//! taken as a power, so the bounds are exact when every binder has one
//! possible value. A binder that one term holds is cut by solving the
//! comparison for it, with exact division and exact whole roots; a binder
//! that several terms hold is cut only when it has one possible value, which
//! is then tested.

use std::collections::{BTreeMap, BTreeSet};

use crate::budget::steps;
use crate::check::{CheckedExpr, CheckedKind};
use crate::eval::{Interp, Stop};
use crate::num::Int;
use crate::syntax::ast::{BinaryOp, CompareOp, UnaryOp};
use crate::value::Value;

use super::{Binders, Poss, Sets, modify, set_of};

/// One term: a whole-number coefficient times powers of binders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::search) struct Term {
    /// The coefficient, not zero.
    pub(in crate::search) coef: Int,
    /// Each binder with its exponent, at least 1, by position, each once.
    pub(in crate::search) factors: Vec<(usize, u64)>,
}

/// `constant + Σ terms`, like terms combined, no term with coefficient zero
/// and no term without a binder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::search) struct Poly {
    /// The constant.
    pub(in crate::search) constant: Int,
    /// The terms, in the order of their binders.
    pub(in crate::search) terms: Vec<Term>,
    /// Every binder written, a term that cancels or a power 0 included,
    /// rising.
    pub(in crate::search) named: Vec<usize>,
    /// Whether some term, as written, holds two or more binder factors
    /// (`x * y`, `x * x`, `x^2`).
    pub(in crate::search) nonlinear: bool,
}

impl Poly {
    /// Whether every term holds one binder to the first power.
    pub(in crate::search) fn is_linear(&self) -> bool {
        self.terms
            .iter()
            .all(|t| matches!(t.factors.as_slice(), [(_, 1)]))
    }
}

/// Kind 4: `poly op 0`.
#[derive(Clone, Debug)]
pub(in crate::search) struct Product {
    /// The comparison: `=`, `<`, `<=`, `>` or `>=`.
    pub(in crate::search) op: CompareOp,
    /// The left side less the right.
    pub(in crate::search) poly: Poly,
}

// ---------------------------------------------------------------------------
// Reading the shape.

/// A sum being read: the constant, each product of binder powers with its
/// coefficient, the binders written.
#[derive(Default)]
struct Raw {
    constant: Int,
    monomials: BTreeMap<Vec<(usize, u64)>, Int>,
    named: BTreeSet<usize>,
    nonlinear: bool,
}

/// One term being read: its coefficient, its binder powers, and how many
/// binder factors it was written with (`x^2` counts 2).
struct Mono {
    coef: Int,
    powers: BTreeMap<usize, u64>,
    written: u64,
}

impl Raw {
    /// The polynomial, once every side is read.
    fn finish(self) -> Poly {
        let terms = self
            .monomials
            .into_iter()
            .filter(|(f, c)| !f.is_empty() && !c.is_zero())
            .map(|(factors, coef)| Term { coef, factors })
            .collect();
        let constant = self.constant;
        Poly {
            constant,
            terms,
            named: self.named.into_iter().collect(),
            nonlinear: self.nonlinear,
        }
    }
}

/// Kind 4 (guide section 6.7): `lhs op rhs` whose sides are sums or
/// differences of terms, each term a product of whole-number literals,
/// binders over whole numbers and powers `x^k` of such a binder with a
/// whole-number literal `k`; the term and each factor may carry one minus.
/// Some term must be written with two or more binder factors, and some term
/// with a binder must keep a coefficient other than zero once like terms are
/// combined. Tried after kinds 3 and 2.
pub(in crate::search) fn kind4(
    lhs: &CheckedExpr,
    op: CompareOp,
    rhs: &CheckedExpr,
    binders: &Binders,
) -> Option<Product> {
    if op == CompareOp::Ne {
        return None;
    }
    let mut raw = Raw::default();
    sum(lhs, false, binders, &mut raw)?;
    sum(rhs, true, binders, &mut raw)?;
    let poly = raw.finish();
    if !poly.nonlinear || poly.terms.is_empty() {
        return None;
    }
    Some(Product { op, poly })
}

/// The polynomial of an expression of the same shape as a side of kind 4,
/// for the bound of `find … lowest` and `find … highest`; `None` when it has
/// another shape or no term with a binder survives.
pub(in crate::search) fn polynomial(e: &CheckedExpr, binders: &Binders) -> Option<Poly> {
    let mut raw = Raw::default();
    sum(e, false, binders, &mut raw)?;
    let poly = raw.finish();
    if poly.terms.is_empty() {
        return None;
    }
    Some(poly)
}

/// Adds `±e` to `out` when `e` is a sum or difference of terms. An explicit
/// stack: the nesting is the program's.
fn sum(e: &CheckedExpr, negate: bool, binders: &Binders, out: &mut Raw) -> Option<()> {
    let mut stack = vec![(e, negate)];
    while let Some((e, neg)) = stack.pop() {
        match &e.kind {
            CheckedKind::Binary {
                op: BinaryOp::Add,
                lhs,
                rhs,
                ..
            } => {
                stack.push((rhs, neg));
                stack.push((lhs, neg));
            }
            CheckedKind::Binary {
                op: BinaryOp::Sub,
                lhs,
                rhs,
                ..
            } => {
                stack.push((rhs, !neg));
                stack.push((lhs, neg));
            }
            _ => {
                let mono = term(e, binders)?;
                if mono.written >= 2 {
                    out.nonlinear = true;
                }
                let coef = if neg { mono.coef.neg() } else { mono.coef };
                let key: Vec<(usize, u64)> = mono.powers.into_iter().collect();
                if key.is_empty() {
                    out.constant = &out.constant + &coef;
                } else {
                    let slot = out.monomials.entry(key).or_insert_with(Int::zero);
                    *slot = &*slot + &coef;
                }
            }
        }
    }
    // Every binder a term names, a power 0 included, is a binder of the part.
    let mut named = BTreeSet::new();
    e.visit(&mut |x| {
        if let Some(i) = binders.binder(x) {
            named.insert(i);
        }
    });
    for i in named {
        if !binders.info(i)?.whole {
            return None;
        }
        out.named.insert(i);
    }
    Some(())
}

/// A term: an optional minus, then factors joined by `*`.
fn term(e: &CheckedExpr, binders: &Binders) -> Option<Mono> {
    let (e, minus) = match &e.kind {
        CheckedKind::Unary {
            op: UnaryOp::Neg,
            arg,
            ..
        } => (&**arg, true),
        _ => (e, false),
    };
    let mut mono = Mono {
        coef: if minus { Int::one().neg() } else { Int::one() },
        powers: BTreeMap::new(),
        written: 0,
    };
    let mut stack = vec![e];
    while let Some(f) = stack.pop() {
        match &f.kind {
            CheckedKind::Binary {
                op: BinaryOp::Mul,
                lhs,
                rhs,
                ..
            } => {
                stack.push(rhs);
                stack.push(lhs);
            }
            _ => factor(f, binders, &mut mono)?,
        }
    }
    Some(mono)
}

/// A factor: an optional minus, then a whole-number literal, a binder or a
/// binder to a whole-number literal power.
fn factor(e: &CheckedExpr, binders: &Binders, mono: &mut Mono) -> Option<()> {
    let e = match &e.kind {
        CheckedKind::Unary {
            op: UnaryOp::Neg,
            arg,
            ..
        } => {
            mono.coef = mono.coef.neg();
            &**arg
        }
        _ => e,
    };
    let (i, k) = match &e.kind {
        CheckedKind::Number { value, .. } => {
            mono.coef = &mono.coef * &value.to_int()?;
            return Some(());
        }
        CheckedKind::Local(_) => (binders.binder(e)?, 1),
        CheckedKind::Binary {
            op: BinaryOp::Pow,
            lhs,
            rhs,
            ..
        } => {
            let i = binders.binder(lhs)?;
            let CheckedKind::Number { value, .. } = &rhs.kind else {
                return None;
            };
            (i, value.to_int()?.to_u64()?)
        }
        _ => return None,
    };
    mono.written = mono.written.saturating_add(k);
    if k > 0 {
        let p = mono.powers.entry(i).or_insert(0);
        *p = p.checked_add(k)?;
    }
    Some(())
}

// ---------------------------------------------------------------------------
// Exact arithmetic, charged as guide section 6.7 says: a multiplication,
// division or root of a number over one limb, and an addition of such a
// number, cost what section 6.5 charges for them, charged before the work.

fn limbs(n: &Int) -> u64 {
    u64::try_from(n.limbs()).unwrap_or(u64::MAX)
}

fn mul(a: &Int, b: &Int, interp: &mut Interp<'_>) -> Result<Int, Stop> {
    let (n, m) = (limbs(a), limbs(b));
    if n > 1 || m > 1 {
        interp.charge(steps::number_product(n, m))?;
    }
    Ok(a * b)
}

fn add(a: &Int, b: &Int, interp: &mut Interp<'_>) -> Result<Int, Stop> {
    interp.charge(steps::whole_add(limbs(a).max(limbs(b))))?;
    Ok(a + b)
}

fn sub(a: &Int, b: &Int, interp: &mut Interp<'_>) -> Result<Int, Stop> {
    interp.charge(steps::whole_add(limbs(a).max(limbs(b))))?;
    Ok(a - b)
}

/// `floor(a / b)`, `b` not zero.
fn div_floor(a: &Int, b: &Int, interp: &mut Interp<'_>) -> Result<Int, Stop> {
    let (n, m) = (limbs(a), limbs(b));
    if n > 1 || m > 1 {
        interp.charge(steps::number_product(n, m))?;
    }
    a.div_floor(b)
        .map_err(|_| super::internal("a division by zero in narrowing"))
}

/// `ceil(a / b)`, `b` not zero.
fn div_ceil(a: &Int, b: &Int, interp: &mut Interp<'_>) -> Result<Int, Stop> {
    Ok(div_floor(&a.neg(), b, interp)?.neg())
}

/// `v^k` by squaring, each multiplication charged.
fn pow(v: &Int, k: u64, interp: &mut Interp<'_>) -> Result<Int, Stop> {
    if k == 0 {
        return Ok(Int::one());
    }
    if v.is_zero() || v.is_one() {
        return Ok(v.clone());
    }
    if v.abs().is_one() {
        return Ok(if k.is_multiple_of(2) {
            Int::one()
        } else {
            v.clone()
        });
    }
    let mut result = Int::one();
    let mut base = v.clone();
    let mut e = k;
    loop {
        if e & 1 == 1 {
            result = mul(&result, &base, interp)?;
        }
        e >>= 1;
        if e == 0 {
            return Ok(result);
        }
        base = mul(&base, &base, interp)?;
    }
}

/// `floor(n^(1/k))` and whether it is exact, for `n >= 0`, `k >= 1`.
fn root(n: &Int, k: u64, interp: &mut Interp<'_>) -> Result<(Int, bool), Stop> {
    if k == 1 {
        return Ok((n.clone(), true));
    }
    interp.charge(steps::number_other(limbs(n)))?;
    let r = n
        .magnitude()
        .root_floor(k)
        .ok_or_else(|| super::internal("a root of order 0 in narrowing"))?;
    let r = Int::from(r);
    let exact = pow(&r, k, interp)? == *n;
    Ok((r, exact))
}

/// The least `m >= 0` with `m^k >= n`, for `n >= 0`.
fn root_ceil(n: &Int, k: u64, interp: &mut Interp<'_>) -> Result<Int, Stop> {
    let (r, exact) = root(n, k, interp)?;
    if exact {
        Ok(r)
    } else {
        add(&r, &Int::one(), interp)
    }
}

/// A closed interval of whole numbers, `lo <= hi`.
#[derive(Clone, Debug)]
struct Span {
    lo: Int,
    hi: Int,
}

impl Span {
    fn point(v: Int) -> Span {
        Span {
            lo: v.clone(),
            hi: v,
        }
    }

    /// The product of two intervals: the least and greatest of the four
    /// products of their ends.
    fn times(&self, o: &Span, interp: &mut Interp<'_>) -> Result<Span, Stop> {
        if !self.lo.is_negative() && !o.lo.is_negative() {
            return Ok(Span {
                lo: mul(&self.lo, &o.lo, interp)?,
                hi: mul(&self.hi, &o.hi, interp)?,
            });
        }
        let a = mul(&self.lo, &o.lo, interp)?;
        let b = mul(&self.lo, &o.hi, interp)?;
        let c = mul(&self.hi, &o.lo, interp)?;
        let d = mul(&self.hi, &o.hi, interp)?;
        let lo = [&b, &c, &d]
            .into_iter()
            .fold(a.clone(), |m, x| if *x < m { x.clone() } else { m });
        let hi = [&b, &c, &d]
            .into_iter()
            .fold(a, |m, x| if *x > m { x.clone() } else { m });
        Ok(Span { lo, hi })
    }

    /// The values `x^k` takes for `x` in the interval, `k >= 1`.
    fn power(&self, k: u64, interp: &mut Interp<'_>) -> Result<Span, Stop> {
        if k == 1 {
            return Ok(self.clone());
        }
        if !k.is_multiple_of(2) || !self.lo.is_negative() {
            return Ok(Span {
                lo: pow(&self.lo, k, interp)?,
                hi: pow(&self.hi, k, interp)?,
            });
        }
        if !self.hi.is_positive() {
            return Ok(Span {
                lo: pow(&self.hi, k, interp)?,
                hi: pow(&self.lo, k, interp)?,
            });
        }
        let far = if self.lo.abs() > self.hi {
            self.lo.abs()
        } else {
            self.hi.clone()
        };
        Ok(Span {
            lo: Int::zero(),
            hi: pow(&far, k, interp)?,
        })
    }
}

/// A set of whole numbers: a union of intervals, `None` an open end.
#[derive(Clone, Debug)]
struct Set(Vec<(Option<Int>, Option<Int>)>);

impl Set {
    fn all() -> Set {
        Set(vec![(None, None)])
    }

    fn none() -> Set {
        Set(Vec::new())
    }

    fn at_most(k: Int) -> Set {
        Set(vec![(None, Some(k))])
    }

    fn at_least(k: Int) -> Set {
        Set(vec![(Some(k), None)])
    }

    fn union(mut self, o: Set) -> Set {
        self.0.extend(o.0);
        self
    }

    fn intersect(&self, o: &Set) -> Set {
        let mut out = Vec::new();
        for (a, b) in &self.0 {
            for (c, d) in &o.0 {
                let lo = match (a, c) {
                    (Some(a), Some(c)) => Some(if a > c { a.clone() } else { c.clone() }),
                    (x, None) | (None, x) => x.clone(),
                };
                let hi = match (b, d) {
                    (Some(b), Some(d)) => Some(if b < d { b.clone() } else { d.clone() }),
                    (x, None) | (None, x) => x.clone(),
                };
                if let (Some(l), Some(h)) = (&lo, &hi)
                    && l > h
                {
                    continue;
                }
                out.push((lo, hi));
            }
        }
        Set(out)
    }

    fn contains(&self, v: &Int) -> bool {
        self.0.iter().any(|(lo, hi)| {
            lo.as_ref().is_none_or(|l| v >= l) && hi.as_ref().is_none_or(|h| v <= h)
        })
    }

    /// The least member that is at least `from`.
    fn least_from(&self, from: &Int) -> Option<Int> {
        self.0
            .iter()
            .filter(|(_, hi)| hi.as_ref().is_none_or(|h| h >= from))
            .map(|(lo, _)| match lo {
                Some(l) if l > from => l.clone(),
                _ => from.clone(),
            })
            .min()
    }

    /// The greatest member that is at most `from`.
    fn greatest_from(&self, from: &Int) -> Option<Int> {
        self.0
            .iter()
            .filter(|(lo, _)| lo.as_ref().is_none_or(|l| l <= from))
            .map(|(_, hi)| match hi {
                Some(h) if h < from => h.clone(),
                _ => from.clone(),
            })
            .max()
    }
}

/// The whole numbers `w` with `p * w rel a`, as a set of `w`.
fn atom(p: &Int, rel: CompareOp, a: &Int, interp: &mut Interp<'_>) -> Result<Set, Stop> {
    // `<` and `>` between whole numbers are `<=` and `>=` one further.
    let (rel, a) = match rel {
        CompareOp::Lt => (CompareOp::Le, sub(a, &Int::one(), interp)?),
        CompareOp::Gt => (CompareOp::Ge, add(a, &Int::one(), interp)?),
        other => (other, a.clone()),
    };
    if p.is_zero() {
        let holds = match rel {
            CompareOp::Le => !a.is_negative(),
            _ => !a.is_positive(),
        };
        return Ok(if holds { Set::all() } else { Set::none() });
    }
    Ok(match (rel, p.is_positive()) {
        (CompareOp::Le, true) => Set::at_most(div_floor(&a, p, interp)?),
        (CompareOp::Le, false) => Set::at_least(div_ceil(&a, p, interp)?),
        (_, true) => Set::at_least(div_ceil(&a, p, interp)?),
        (_, false) => Set::at_most(div_floor(&a, p, interp)?),
    })
}

/// The whole numbers `v` whose `v^k` lies in `w`, `k >= 1`.
fn roots_of(w: &Set, k: u64, interp: &mut Interp<'_>) -> Result<Set, Stop> {
    if k == 1 {
        return Ok(w.clone());
    }
    let mut out = Set::none();
    for (lo, hi) in &w.0 {
        // `v^k >= lo` and `v^k <= hi`, intersected.
        let above = match lo {
            None => Set::all(),
            Some(l) => at_least_power(l, k, interp)?,
        };
        let below = match hi {
            None => Set::all(),
            Some(h) => at_most_power(h, k, interp)?,
        };
        out = out.union(above.intersect(&below));
    }
    Ok(out)
}

/// The `v` with `v^k >= l`, `k >= 2`.
fn at_least_power(l: &Int, k: u64, interp: &mut Interp<'_>) -> Result<Set, Stop> {
    if !k.is_multiple_of(2) {
        return Ok(Set::at_least(if l.is_negative() {
            root(&l.neg(), k, interp)?.0.neg()
        } else {
            root_ceil(l, k, interp)?
        }));
    }
    if !l.is_positive() {
        return Ok(Set::all());
    }
    let r = root_ceil(l, k, interp)?;
    Ok(Set::at_most(r.neg()).union(Set::at_least(r)))
}

/// The `v` with `v^k <= h`, `k >= 2`.
fn at_most_power(h: &Int, k: u64, interp: &mut Interp<'_>) -> Result<Set, Stop> {
    if !k.is_multiple_of(2) {
        return Ok(Set::at_most(if h.is_negative() {
            root_ceil(&h.neg(), k, interp)?.neg()
        } else {
            root(h, k, interp)?.0
        }));
    }
    if h.is_negative() {
        return Ok(Set::none());
    }
    let r = root(h, k, interp)?.0;
    Ok(Set(vec![(Some(r.neg()), Some(r))]))
}

// ---------------------------------------------------------------------------
// One application.

/// The least and greatest possible value of binder `i`, when it has a set of
/// whole numbers that is not empty.
fn ends(sets: &Sets, i: usize) -> Option<Span> {
    let (lo, hi) = set_of(sets, i)?.min_max()?;
    Some(Span {
        lo: lo.to_int()?,
        hi: hi.to_int()?,
    })
}

/// Whether an enclosure `[lo, hi]` of the polynomial meets `op 0`.
fn meets(op: CompareOp, lo: &Int, hi: &Int) -> bool {
    match op {
        CompareOp::Le => !lo.is_positive(),
        CompareOp::Lt => lo.is_negative(),
        CompareOp::Ge => !hi.is_negative(),
        CompareOp::Gt => hi.is_positive(),
        CompareOp::Eq => !lo.is_positive() && !hi.is_negative(),
        CompareOp::Ne => true,
    }
}

impl Product {
    /// The binders the part names.
    pub(in crate::search) fn named(&self) -> Vec<usize> {
        self.poly.named.clone()
    }

    /// One application (guide section 6.7, "What kind 4 removes"): the
    /// bounds of every term once, then every binder a term holds cut in
    /// written order. Gives whether a value was removed.
    pub(in crate::search) fn apply(
        &self,
        sets: &mut Sets,
        interp: &mut Interp<'_>,
    ) -> Result<bool, Stop> {
        let poly = &self.poly;
        // Each term's factors as intervals, and the term's bounds.
        let mut powers: Vec<Vec<Span>> = Vec::with_capacity(poly.terms.len());
        let mut bounds: Vec<Span> = Vec::with_capacity(poly.terms.len());
        let mut lo = poly.constant.clone();
        let mut hi = poly.constant.clone();
        for t in &poly.terms {
            let mut fs = Vec::with_capacity(t.factors.len());
            let mut b = Span::point(t.coef.clone());
            for (i, k) in &t.factors {
                let Some(r) = ends(sets, *i) else {
                    // An empty set: the walk stops before this.
                    return Ok(false);
                };
                let p = r.power(*k, interp)?;
                b = b.times(&p, interp)?;
                fs.push(p);
            }
            lo = add(&lo, &b.lo, interp)?;
            hi = add(&hi, &b.hi, interp)?;
            powers.push(fs);
            bounds.push(b);
        }
        let mut held: BTreeSet<usize> = BTreeSet::new();
        for t in &poly.terms {
            held.extend(t.factors.iter().map(|(i, _)| *i));
        }
        let mut changed = false;
        for j in held {
            // The terms that hold `j`, each with `j`'s exponent and the
            // product of its coefficient and other factors.
            let mut rest_lo = lo.clone();
            let mut rest_hi = hi.clone();
            let mut holding: Vec<(u64, Span)> = Vec::new();
            for ((t, fs), b) in poly.terms.iter().zip(&powers).zip(&bounds) {
                let Some(at) = t.factors.iter().position(|(i, _)| *i == j) else {
                    continue;
                };
                rest_lo = sub(&rest_lo, &b.lo, interp)?;
                rest_hi = sub(&rest_hi, &b.hi, interp)?;
                let mut p = Span::point(t.coef.clone());
                for (n, f) in fs.iter().enumerate() {
                    if n != at {
                        p = p.times(f, interp)?;
                    }
                }
                let k = t.factors.get(at).map_or(1, |(_, k)| *k);
                holding.push((k, p));
            }
            let rest = Span {
                lo: rest_lo,
                hi: rest_hi,
            };
            changed |= match holding.as_slice() {
                [(k, p)] => {
                    let allowed = self.solve(*k, p, &rest, interp)?;
                    modify(sets, j, |s| cut_to(s, &allowed))
                }
                _ => self.test_each(sets, j, &holding, &rest, interp)?,
            };
        }
        Ok(changed)
    }

    /// The values `v` of a binder that one term holds, as `v^k` times `p`,
    /// for which the enclosure meets the comparison, the other terms
    /// taking `rest`.
    fn solve(&self, k: u64, p: &Span, rest: &Span, interp: &mut Interp<'_>) -> Result<Set, Stop> {
        let low = rest.lo.neg();
        let high = rest.hi.neg();
        let w = match self.op {
            CompareOp::Le | CompareOp::Lt => {
                atom(&p.lo, self.op, &low, interp)?.union(atom(&p.hi, self.op, &low, interp)?)
            }
            CompareOp::Ge | CompareOp::Gt => {
                atom(&p.lo, self.op, &high, interp)?.union(atom(&p.hi, self.op, &high, interp)?)
            }
            CompareOp::Eq => {
                let below = atom(&p.lo, CompareOp::Le, &low, interp)?.union(atom(
                    &p.hi,
                    CompareOp::Le,
                    &low,
                    interp,
                )?);
                let above = atom(&p.lo, CompareOp::Ge, &high, interp)?.union(atom(
                    &p.hi,
                    CompareOp::Ge,
                    &high,
                    interp,
                )?);
                below.intersect(&above)
            }
            CompareOp::Ne => Set::all(),
        };
        roots_of(&w, k, interp)
    }

    /// A binder that several terms hold: when it has one possible value,
    /// that value is tested; otherwise nothing is removed. Gives whether a
    /// value was removed.
    fn test_each(
        &self,
        sets: &mut Sets,
        j: usize,
        holding: &[(u64, Span)],
        rest: &Span,
        interp: &mut Interp<'_>,
    ) -> Result<bool, Stop> {
        let Some(cur) = set_of(sets, j) else {
            return Ok(false);
        };
        if cur.size() != crate::num::Nat::one() {
            return Ok(false);
        }
        let values: Vec<Int> = match cur {
            Poss::Interval { lo, hi, holes } => {
                let mut out = Vec::new();
                let mut v = lo.clone();
                while v <= *hi {
                    if !holes.contains(&v) {
                        out.push(v.clone());
                    }
                    v = &v + &Int::one();
                }
                out
            }
            Poss::Explicit(s) => s.iter().filter_map(super::whole).collect(),
        };
        let mut removed: Vec<Int> = Vec::new();
        for v in values {
            let mut lo = rest.lo.clone();
            let mut hi = rest.hi.clone();
            for (k, p) in holding {
                let w = Span::point(pow(&v, *k, interp)?).times(p, interp)?;
                lo = add(&lo, &w.lo, interp)?;
                hi = add(&hi, &w.hi, interp)?;
            }
            if !meets(self.op, &lo, &hi) {
                removed.push(v);
            }
        }
        if removed.is_empty() {
            return Ok(false);
        }
        Ok(modify(sets, j, |s| {
            let mut s = s.clone();
            for v in &removed {
                s = s
                    .without(&Value::Number(crate::num::Rat::from_int(v.clone())))
                    .unwrap_or(s);
            }
            Some(s)
        }))
    }
}

/// The set cut to `allowed`: a binder over a range keeps its values from the
/// least to the greatest possible value that `allowed` holds, a binder over a
/// list or set the values `allowed` holds. `None` when nothing is removed.
fn cut_to(p: &Poss, allowed: &Set) -> Option<Poss> {
    let new = match p {
        Poss::Interval { lo, hi, holes } => {
            if lo > hi {
                return None;
            }
            let empty = Poss::Interval {
                lo: Int::one(),
                hi: Int::zero(),
                holes: BTreeSet::new(),
            };
            // Each round passes a hole, so this ends.
            let mut from = lo.clone();
            let new_lo = loop {
                match allowed.least_from(&from) {
                    Some(l) if l <= *hi => {
                        if holes.contains(&l) {
                            from = &l + &Int::one();
                        } else {
                            break Some(l);
                        }
                    }
                    _ => break None,
                }
            };
            let Some(new_lo) = new_lo else {
                return Some(empty);
            };
            let mut from = hi.clone();
            let new_hi = loop {
                match allowed.greatest_from(&from) {
                    Some(h) if h >= new_lo => {
                        if holes.contains(&h) {
                            from = &h - &Int::one();
                        } else {
                            break h;
                        }
                    }
                    // `new_lo` itself is allowed: unreachable.
                    _ => break new_lo.clone(),
                }
            };
            Poss::Interval {
                lo: new_lo,
                hi: new_hi,
                holes: holes.clone(),
            }
            .normal()
        }
        Poss::Explicit(s) => Poss::Explicit(
            s.iter()
                .filter(|v| super::whole(v).is_none_or(|n| allowed.contains(&n)))
                .cloned()
                .collect(),
        ),
    };
    if new.size() < p.size() {
        Some(new)
    } else {
        None
    }
}

impl Poly {
    /// The value of the polynomial with binder `i` at `value(i)`; `None`
    /// when a binder has no whole value.
    pub(in crate::search) fn value_at(
        &self,
        value: &dyn Fn(usize) -> Option<Int>,
        interp: &mut Interp<'_>,
    ) -> Result<Option<Int>, Stop> {
        let mut total = self.constant.clone();
        for t in &self.terms {
            let mut x = t.coef.clone();
            for (i, k) in &t.factors {
                let Some(v) = value(*i) else {
                    return Ok(None);
                };
                x = mul(&x, &pow(&v, *k, interp)?, interp)?;
            }
            total = add(&total, &x, interp)?;
        }
        Ok(Some(total))
    }

    /// The polynomial less `n`.
    pub(in crate::search) fn minus(&self, n: &Int) -> Poly {
        Poly {
            constant: &self.constant - n,
            ..self.clone()
        }
    }
}

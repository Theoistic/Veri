//! Canonical form for polynomials and their fractions.
//!
//! A [`Poly`] is a map from [`Monomial`]s to non-zero `Rat` coefficients. Monomials are kept in
//! one fixed order, falling total degree and then the alphabetical rule of output.md section 2,
//! so two polynomials are equal exactly when their maps are equal. A [`RatFun`] is a fraction of
//! two polynomials; [`RatFun::canonical`] reduces it and [`RatFun::equals`] compares two by
//! cross-multiplication, which is exact whether or not they were reduced.
//!
//! Every operation charges the [`Budget`]: one step per term it builds (for a product, one per
//! pair of terms multiplied), plus the number costs of coefficients above one limb, and checks
//! every coefficient against the digit limit. Sizes are bounded by the budget, never by recursion
//! depth. The polynomial gcd used for reduction recurses once per symbol and is used only when at
//! most [`MAX_GCD_SYMBOLS`] symbols occur; its result is verified by exact division.
//!
//! This file, with `prove/`, is what a `proved` verdict rests on.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::FormulaError;
use super::repr::{Formula, Kind, Symbol, fold};
use crate::budget::Budget;
use crate::num::{Int, Rat};

/// Fractions whose polynomials together have more symbols than this are reduced only by their
/// common monomial and number factors, not by a full polynomial gcd. Equality is exact either
/// way.
pub const MAX_GCD_SYMBOLS: usize = 64;

/// A product of symbols with positive whole exponents, sorted by symbol.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Monomial {
    vars: Vec<(Symbol, u64)>,
    degree: u64,
}

impl Monomial {
    /// The empty product, 1.
    pub fn one() -> Monomial {
        Monomial::default()
    }

    /// One symbol to the first power.
    pub fn var(s: Symbol) -> Monomial {
        Monomial {
            vars: vec![(s, 1)],
            degree: 1,
        }
    }

    /// One symbol to the power `e`; `e = 0` gives 1.
    pub fn power(s: Symbol, e: u64) -> Monomial {
        if e == 0 {
            return Monomial::one();
        }
        Monomial {
            vars: vec![(s, e)],
            degree: e,
        }
    }

    /// The symbols with their exponents, in alphabetical order.
    pub fn vars(&self) -> &[(Symbol, u64)] {
        &self.vars
    }

    /// The total degree.
    pub fn degree(&self) -> u64 {
        self.degree
    }

    /// The exponent of `s`, 0 when it does not occur.
    pub fn exponent(&self, s: &Symbol) -> u64 {
        self.vars
            .iter()
            .find(|(v, _)| v == s)
            .map_or(0, |(_, e)| *e)
    }

    /// Whether this is the empty product.
    pub fn is_one(&self) -> bool {
        self.vars.is_empty()
    }

    /// The product; an exponent that does not fit a `u64` is [`FormulaError::TooLarge`].
    pub fn mul(&self, other: &Monomial) -> Result<Monomial, FormulaError> {
        let mut vars = Vec::with_capacity(self.vars.len() + other.vars.len());
        let mut i = self.vars.iter().peekable();
        let mut j = other.vars.iter().peekable();
        loop {
            match (i.peek(), j.peek()) {
                (Some((s, e)), Some((t, f))) => match s.cmp(t) {
                    Ordering::Less => {
                        vars.push((s.clone(), *e));
                        i.next();
                    }
                    Ordering::Greater => {
                        vars.push((t.clone(), *f));
                        j.next();
                    }
                    Ordering::Equal => {
                        vars.push((s.clone(), e.checked_add(*f).ok_or(FormulaError::TooLarge)?));
                        i.next();
                        j.next();
                    }
                },
                (Some((s, e)), None) => {
                    vars.push((s.clone(), *e));
                    i.next();
                }
                (None, Some((t, f))) => {
                    vars.push((t.clone(), *f));
                    j.next();
                }
                (None, None) => break,
            }
        }
        let degree = self
            .degree
            .checked_add(other.degree)
            .ok_or(FormulaError::TooLarge)?;
        Ok(Monomial { vars, degree })
    }

    /// `self^n`.
    fn pow(&self, n: u64) -> Result<Monomial, FormulaError> {
        let mut vars = Vec::with_capacity(self.vars.len());
        for (s, e) in &self.vars {
            vars.push((s.clone(), e.checked_mul(n).ok_or(FormulaError::TooLarge)?));
        }
        let degree = self.degree.checked_mul(n).ok_or(FormulaError::TooLarge)?;
        if n == 0 {
            return Ok(Monomial::one());
        }
        Ok(Monomial { vars, degree })
    }

    /// `self / other` when `other` divides it.
    fn div(&self, other: &Monomial) -> Option<Monomial> {
        let mut vars = Vec::with_capacity(self.vars.len());
        let mut j = other.vars.iter().peekable();
        for (s, e) in &self.vars {
            let mut e = *e;
            if let Some((t, f)) = j.peek() {
                match t.cmp(s) {
                    Ordering::Less => return None,
                    Ordering::Equal => {
                        e = e.checked_sub(*f)?;
                        j.next();
                    }
                    Ordering::Greater => {}
                }
            }
            if e > 0 {
                vars.push((s.clone(), e));
            }
        }
        if j.next().is_some() {
            return None;
        }
        let degree = self.degree.checked_sub(other.degree)?;
        Some(Monomial { vars, degree })
    }

    /// The exponent of `s` and the monomial without it.
    fn split(&self, s: &Symbol) -> (u64, Monomial) {
        let mut e = 0;
        let mut vars = Vec::with_capacity(self.vars.len());
        for (v, k) in &self.vars {
            if v == s {
                e = *k;
            } else {
                vars.push((v.clone(), *k));
            }
        }
        let degree = self.degree.saturating_sub(e);
        (e, Monomial { vars, degree })
    }

    /// The largest monomial dividing both.
    fn gcd(&self, other: &Monomial) -> Monomial {
        let mut vars = Vec::new();
        let mut degree = 0u64;
        for (s, e) in &self.vars {
            let f = other.exponent(s);
            let k = (*e).min(f);
            if k > 0 {
                vars.push((s.clone(), k));
                degree = degree.saturating_add(k);
            }
        }
        Monomial { vars, degree }
    }
}

/// The term order: falling total degree; within one degree, the monomial whose symbols, each
/// written out as often as its exponent, come first alphabetically. So `x^2` comes before
/// `x * y`, and `a * c` before `b^2`. This is the graded lexicographic order, a monomial order,
/// which the exact division of [`Poly::div_exact`] needs.
impl Ord for Monomial {
    fn cmp(&self, other: &Monomial) -> Ordering {
        match other.degree.cmp(&self.degree) {
            Ordering::Equal => {}
            unequal => return unequal,
        }
        for ((s, e), (t, f)) in self.vars.iter().zip(other.vars.iter()) {
            match s.cmp(t) {
                Ordering::Equal => {}
                unequal => return unequal,
            }
            match f.cmp(e) {
                Ordering::Equal => {}
                unequal => return unequal,
            }
        }
        self.vars.len().cmp(&other.vars.len())
    }
}

impl PartialOrd for Monomial {
    fn partial_cmp(&self, other: &Monomial) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A polynomial in several symbols with `Rat` coefficients, in canonical form: no zero
/// coefficient, terms in the order of [`Monomial`]. Equal polynomials are equal values.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Poly {
    terms: BTreeMap<Monomial, Rat>,
}

/// Checks a coefficient against the digit limit.
fn check_coefficient(c: &Rat, budget: &Budget) -> Result<(), FormulaError> {
    budget.check_digits(c)?;
    Ok(())
}

/// Adds `c · m` into `terms`, dropping a coefficient that becomes zero.
fn add_term(
    terms: &mut BTreeMap<Monomial, Rat>,
    m: Monomial,
    c: Rat,
    budget: &mut Budget,
) -> Result<(), FormulaError> {
    if c.is_zero() {
        return Ok(());
    }
    match terms.get_mut(&m) {
        Some(old) => {
            let sum = &*old + &c;
            budget.charge_add_like(&[&*old, &c, &sum])?;
            check_coefficient(&sum, budget)?;
            if sum.is_zero() {
                terms.remove(&m);
            } else {
                *old = sum;
            }
        }
        None => {
            terms.insert(m, c);
        }
    }
    Ok(())
}

/// Steps for building `n` terms, at least one.
fn term_steps(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX).max(1)
}

impl Poly {
    /// The zero polynomial.
    pub fn zero() -> Poly {
        Poly::default()
    }

    /// A constant.
    pub fn constant(c: Rat) -> Poly {
        let mut terms = BTreeMap::new();
        if !c.is_zero() {
            terms.insert(Monomial::one(), c);
        }
        Poly { terms }
    }

    /// One symbol.
    pub fn symbol(s: Symbol) -> Poly {
        Poly::term(Monomial::var(s), Rat::one())
    }

    /// One term `c · m`.
    pub fn term(m: Monomial, c: Rat) -> Poly {
        let mut terms = BTreeMap::new();
        if !c.is_zero() {
            terms.insert(m, c);
        }
        Poly { terms }
    }

    /// The sum of the terms `c · m`, like terms combined. One step per term.
    pub fn from_terms(
        terms: Vec<(Monomial, Rat)>,
        budget: &mut Budget,
    ) -> Result<Poly, FormulaError> {
        budget.charge(term_steps(terms.len()))?;
        let mut out = BTreeMap::new();
        for (m, c) in terms {
            check_coefficient(&c, budget)?;
            add_term(&mut out, m, c, budget)?;
        }
        Ok(Poly { terms: out })
    }

    /// Whether this is the zero polynomial.
    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    /// The value, when the polynomial is a constant (zero included).
    pub fn as_constant(&self) -> Option<Rat> {
        match self.terms.len() {
            0 => Some(Rat::zero()),
            1 => self
                .terms
                .iter()
                .next()
                .filter(|(m, _)| m.is_one())
                .map(|(_, c)| c.clone()),
            _ => None,
        }
    }

    /// The number of terms.
    pub fn len(&self) -> usize {
        self.terms.len()
    }

    /// Whether there are no terms (the zero polynomial).
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// The terms in canonical order: falling total degree, then alphabetical (see
    /// [`Monomial`]). Printing puts the positive coefficients of each degree first.
    pub fn terms(&self) -> impl Iterator<Item = (&Monomial, &Rat)> {
        self.terms.iter()
    }

    /// The first term in canonical order.
    pub fn leading(&self) -> Option<(&Monomial, &Rat)> {
        self.terms.iter().next()
    }

    /// The coefficient of `m`, zero when absent.
    pub fn coefficient(&self, m: &Monomial) -> Rat {
        self.terms.get(m).cloned().unwrap_or_default()
    }

    /// The constant term.
    pub fn constant_term(&self) -> Rat {
        self.coefficient(&Monomial::one())
    }

    /// The highest total degree; `None` for the zero polynomial.
    pub fn total_degree(&self) -> Option<u64> {
        self.leading().map(|(m, _)| m.degree())
    }

    /// The highest exponent of `s`; 0 when it does not occur.
    pub fn degree_in(&self, s: &Symbol) -> u64 {
        self.terms.keys().map(|m| m.exponent(s)).max().unwrap_or(0)
    }

    /// The symbols that occur, in alphabetical order.
    pub fn symbols(&self) -> BTreeSet<Symbol> {
        self.terms
            .keys()
            .flat_map(|m| m.vars.iter().map(|(s, _)| s.clone()))
            .collect()
    }

    /// The polynomial as a sum of powers of `s`: each exponent with its coefficient, a
    /// polynomial in the other symbols. One step per term.
    pub fn coefficients_in(
        &self,
        s: &Symbol,
        budget: &mut Budget,
    ) -> Result<BTreeMap<u64, Poly>, FormulaError> {
        budget.charge(term_steps(self.terms.len()))?;
        let mut out: BTreeMap<u64, Poly> = BTreeMap::new();
        for (m, c) in &self.terms {
            let (e, rest) = m.split(s);
            out.entry(e).or_default().terms.insert(rest, c.clone());
        }
        Ok(out)
    }

    /// `self + other`.
    pub fn add(&self, other: &Poly, budget: &mut Budget) -> Result<Poly, FormulaError> {
        budget.charge(term_steps(
            self.terms.len().saturating_add(other.terms.len()),
        ))?;
        let mut terms = self.terms.clone();
        for (m, c) in &other.terms {
            add_term(&mut terms, m.clone(), c.clone(), budget)?;
        }
        Ok(Poly { terms })
    }

    /// `-self`.
    pub fn neg(&self, budget: &mut Budget) -> Result<Poly, FormulaError> {
        budget.charge(term_steps(self.terms.len()))?;
        Ok(Poly {
            terms: self
                .terms
                .iter()
                .map(|(m, c)| (m.clone(), c.neg()))
                .collect(),
        })
    }

    /// `self - other`.
    pub fn sub(&self, other: &Poly, budget: &mut Budget) -> Result<Poly, FormulaError> {
        budget.charge(term_steps(
            self.terms.len().saturating_add(other.terms.len()),
        ))?;
        let mut terms = self.terms.clone();
        for (m, c) in &other.terms {
            add_term(&mut terms, m.clone(), c.neg(), budget)?;
        }
        Ok(Poly { terms })
    }

    /// `self * other`: one step per pair of terms, charged before any is built.
    pub fn mul(&self, other: &Poly, budget: &mut Budget) -> Result<Poly, FormulaError> {
        let pairs = self.terms.len().saturating_mul(other.terms.len());
        budget.charge(term_steps(pairs))?;
        let mut terms = BTreeMap::new();
        for (ma, ca) in &self.terms {
            for (mb, cb) in &other.terms {
                let c = ca * cb;
                budget.charge_other_op(&[ca, cb, &c])?;
                check_coefficient(&c, budget)?;
                add_term(&mut terms, ma.mul(mb)?, c, budget)?;
            }
        }
        Ok(Poly { terms })
    }

    /// `c · self`.
    pub fn scale(&self, c: &Rat, budget: &mut Budget) -> Result<Poly, FormulaError> {
        budget.charge(term_steps(self.terms.len()))?;
        if c.is_zero() {
            return Ok(Poly::zero());
        }
        let mut terms = BTreeMap::new();
        for (m, k) in &self.terms {
            let p = k * c;
            budget.charge_other_op(&[k, c, &p])?;
            check_coefficient(&p, budget)?;
            terms.insert(m.clone(), p);
        }
        Ok(Poly { terms })
    }

    /// `self / c` for a constant `c`; zero is [`FormulaError::DivisionByZero`].
    pub fn div_rat(&self, c: &Rat, budget: &mut Budget) -> Result<Poly, FormulaError> {
        self.scale(&c.recip()?, budget)
    }

    /// `self^n`, by repeated squaring. A single term is raised directly, its coefficient
    /// refused before it is computed when it must be too long (guide section 4).
    pub fn pow(&self, n: u64, budget: &mut Budget) -> Result<Poly, FormulaError> {
        if n == 0 {
            budget.charge(1)?;
            return Ok(Poly::constant(Rat::one()));
        }
        if self.terms.len() <= 1 {
            budget.charge(1)?;
            let Some((m, c)) = self.terms.iter().next() else {
                return Ok(Poly::zero());
            };
            let k = c.pow(&Rat::from_u64(n), budget.limits().number_digits)?;
            budget.charge_other_op(&[c, &k])?;
            check_coefficient(&k, budget)?;
            return Ok(Poly::term(m.pow(n)?, k));
        }
        let mut e = n;
        let mut result = Poly::constant(Rat::one());
        let mut square = self.clone();
        loop {
            if e & 1 == 1 {
                result = result.mul(&square, budget)?;
            }
            e >>= 1;
            if e == 0 {
                break;
            }
            square = square.mul(&square, budget)?;
        }
        Ok(result)
    }

    /// The polynomial with `s` replaced by `q`, by Horner's rule over the powers of `s`.
    pub fn substitute(
        &self,
        s: &Symbol,
        q: &Poly,
        budget: &mut Budget,
    ) -> Result<Poly, FormulaError> {
        let parts = self.coefficients_in(s, budget)?;
        let mut acc: Option<(u64, Poly)> = None;
        for (e, c) in parts.into_iter().rev() {
            acc = Some(match acc {
                None => (e, c),
                Some((prev, p)) => {
                    let gap = prev.saturating_sub(e);
                    let shifted = p.mul(&q.pow(gap, budget)?, budget)?;
                    (e, shifted.add(&c, budget)?)
                }
            });
        }
        match acc {
            None => Ok(Poly::zero()),
            Some((e, p)) => p.mul(&q.pow(e, budget)?, budget),
        }
    }

    /// The value at a point that gives every symbol a number; a symbol without one is
    /// [`FormulaError::SymbolsLeft`]. One step per term.
    pub fn eval(
        &self,
        point: &BTreeMap<Symbol, Rat>,
        budget: &mut Budget,
    ) -> Result<Rat, FormulaError> {
        let mut total = Rat::zero();
        let limit = budget.limits().number_digits;
        for (m, c) in &self.terms {
            budget.charge(1)?;
            let mut t = c.clone();
            for (s, e) in &m.vars {
                let v = point
                    .get(s)
                    .ok_or_else(|| FormulaError::SymbolsLeft(s.clone()))?;
                let p = v.pow(&Rat::from_u64(*e), limit)?;
                let next = &t * &p;
                budget.charge_other_op(&[&t, &p, &next])?;
                check_coefficient(&next, budget)?;
                t = next;
            }
            let sum = &total + &t;
            budget.charge_add_like(&[&total, &t, &sum])?;
            check_coefficient(&sum, budget)?;
            total = sum;
        }
        Ok(total)
    }

    /// `self / d` when `d` divides `self` exactly, `None` otherwise. Division by a single
    /// polynomial in a monomial order: the remainder is zero exactly when `d` divides, because
    /// one polynomial is a Gröbner basis of the ideal it generates. A zero `d` is
    /// [`FormulaError::DivisionByZero`].
    pub fn div_exact(&self, d: &Poly, budget: &mut Budget) -> Result<Option<Poly>, FormulaError> {
        let Some((md, cd)) = d.leading() else {
            return Err(FormulaError::DivisionByZero);
        };
        let (md, cd) = (md.clone(), cd.clone());
        let mut r = self.clone();
        let mut q = BTreeMap::new();
        while let Some((mr, cr)) = r.leading() {
            let Some(m) = mr.div(&md) else {
                return Ok(None);
            };
            let c = cr.checked_div(&cd)?;
            budget.charge_other_op(&[cr, &cd, &c])?;
            check_coefficient(&c, budget)?;
            let t = Poly::term(m.clone(), c.clone());
            r = r.sub(&t.mul(d, budget)?, budget)?;
            q.insert(m, c);
        }
        Ok(Some(Poly { terms: q }))
    }

    /// The canonical formula of the polynomial, as output.md section 2 prints it: terms by
    /// falling total degree, within one degree the positive coefficients first and then the
    /// alphabetical order; the coefficient first in each term, 1 left out, -1 as a leading
    /// minus, a fraction coefficient written by dividing (`2 * x / 3`), a constant term as a
    /// number prints.
    pub fn to_formula(&self) -> Formula {
        self.to_formula_with(&|s| Formula::symbol(s.clone()))
    }

    /// As [`Poly::to_formula`], with each symbol replaced by the formula `leaf` gives for it.
    pub(super) fn to_formula_with(&self, leaf: &dyn Fn(&Symbol) -> Formula) -> Formula {
        let mut ordered: Vec<(&Monomial, &Rat)> = Vec::with_capacity(self.terms.len());
        let mut iter = self.terms.iter().peekable();
        while let Some((m, _)) = iter.peek() {
            let degree = m.degree();
            let mut positive = Vec::new();
            let mut negative = Vec::new();
            while let Some((m, c)) = iter.peek() {
                if m.degree() != degree {
                    break;
                }
                if c.is_negative() {
                    negative.push((*m, *c));
                } else {
                    positive.push((*m, *c));
                }
                iter.next();
            }
            ordered.extend(positive);
            ordered.extend(negative);
        }
        let mut acc: Option<Formula> = None;
        for (m, c) in ordered {
            acc = Some(match acc {
                None => term_formula(m, c, true, leaf),
                Some(left) => {
                    let right = term_formula(m, &c.abs(), false, leaf);
                    if c.is_negative() {
                        Formula::minus(left, right)
                    } else {
                        Formula::plus(left, right)
                    }
                }
            });
        }
        acc.unwrap_or_else(|| Formula::int(0))
    }
}

/// One term as a formula. Only the first term of a sum carries its sign.
fn term_formula(m: &Monomial, c: &Rat, first: bool, leaf: &dyn Fn(&Symbol) -> Formula) -> Formula {
    if m.is_one() {
        return Formula::num(c.clone());
    }
    let negative = first && c.is_negative();
    let p = c.numer().abs();
    let q = c.denom().clone();
    let mut factors: Vec<Formula> = Vec::new();
    for (s, e) in &m.vars {
        let base = leaf(s);
        factors.push(if *e == 1 {
            base
        } else {
            Formula::pow(base, Formula::num(Rat::from_u64(*e)))
        });
    }
    let mut product: Option<Formula> = None;
    if !p.is_one() {
        let k = if negative { -p } else { p };
        product = Some(Formula::num(Rat::from_int(k)));
    }
    for (i, f) in factors.into_iter().enumerate() {
        let f = if i == 0 && negative && product.is_none() {
            Formula::negate(f)
        } else {
            f
        };
        product = Some(match product {
            None => f,
            Some(left) => Formula::times(left, f),
        });
    }
    let product = product.unwrap_or_else(|| Formula::int(1));
    if q.is_one() {
        product
    } else {
        Formula::over(product, Formula::num(Rat::from_int(q)))
    }
}

/// A fraction of two polynomials. The denominator is never the zero polynomial.
#[derive(Clone, Debug)]
pub struct RatFun {
    num: Poly,
    den: Poly,
}

impl RatFun {
    /// A polynomial as a fraction with denominator 1.
    pub fn from_poly(p: Poly) -> RatFun {
        RatFun {
            num: p,
            den: Poly::constant(Rat::one()),
        }
    }

    /// `num / den`; a zero `den` is [`FormulaError::DivisionByZero`].
    pub fn new(num: Poly, den: Poly) -> Result<RatFun, FormulaError> {
        if den.is_zero() {
            return Err(FormulaError::DivisionByZero);
        }
        Ok(RatFun { num, den })
    }

    /// A constant.
    pub fn constant(c: Rat) -> RatFun {
        RatFun::from_poly(Poly::constant(c))
    }

    /// The numerator.
    pub fn numerator(&self) -> &Poly {
        &self.num
    }

    /// The denominator; never zero.
    pub fn denominator(&self) -> &Poly {
        &self.den
    }

    /// Whether the fraction is zero.
    pub fn is_zero(&self) -> bool {
        self.num.is_zero()
    }

    /// The value, when the fraction is a constant as it stands (numerator and denominator
    /// constant). Canonicalise first to recognise every constant.
    pub fn as_constant(&self) -> Option<Rat> {
        let n = self.num.as_constant()?;
        let d = self.den.as_constant()?;
        n.checked_div(&d).ok()
    }

    /// The polynomial, when the denominator is a constant.
    pub fn as_poly(&self, budget: &mut Budget) -> Result<Option<Poly>, FormulaError> {
        match self.den.as_constant() {
            Some(d) => Ok(Some(self.num.div_rat(&d, budget)?)),
            None => Ok(None),
        }
    }

    /// `self + other`. Equal denominators, and constant ones, are combined without
    /// cross-multiplying.
    pub fn add(&self, other: &RatFun, budget: &mut Budget) -> Result<RatFun, FormulaError> {
        if self.den == other.den {
            return Ok(RatFun {
                num: self.num.add(&other.num, budget)?,
                den: self.den.clone(),
            });
        }
        if let (Some(a), Some(b)) = (self.den.as_constant(), other.den.as_constant()) {
            let x = self.num.div_rat(&a, budget)?;
            let y = other.num.div_rat(&b, budget)?;
            return Ok(RatFun::from_poly(x.add(&y, budget)?));
        }
        let num = self
            .num
            .mul(&other.den, budget)?
            .add(&other.num.mul(&self.den, budget)?, budget)?;
        Ok(RatFun {
            num,
            den: self.den.mul(&other.den, budget)?,
        })
    }

    /// `-self`.
    pub fn neg(&self, budget: &mut Budget) -> Result<RatFun, FormulaError> {
        Ok(RatFun {
            num: self.num.neg(budget)?,
            den: self.den.clone(),
        })
    }

    /// `self - other`.
    pub fn sub(&self, other: &RatFun, budget: &mut Budget) -> Result<RatFun, FormulaError> {
        self.add(&other.neg(budget)?, budget)
    }

    /// `self * other`.
    pub fn mul(&self, other: &RatFun, budget: &mut Budget) -> Result<RatFun, FormulaError> {
        Ok(RatFun {
            num: self.num.mul(&other.num, budget)?,
            den: self.den.mul(&other.den, budget)?,
        })
    }

    /// `self / other`; a zero `other` is [`FormulaError::DivisionByZero`].
    pub fn div(&self, other: &RatFun, budget: &mut Budget) -> Result<RatFun, FormulaError> {
        if other.num.is_zero() {
            return Err(FormulaError::DivisionByZero);
        }
        Ok(RatFun {
            num: self.num.mul(&other.den, budget)?,
            den: self.den.mul(&other.num, budget)?,
        })
    }

    /// `self^n` for a whole `n`; a negative `n` gives the reciprocal, `0^0` is 1 and zero to a
    /// negative power is [`FormulaError::DivisionByZero`]. An exponent that does not fit a
    /// `u64` is [`FormulaError::TooLarge`] unless the base is 0, 1 or -1.
    pub fn pow(&self, n: &Int, budget: &mut Budget) -> Result<RatFun, FormulaError> {
        if let Some(c) = self.as_constant() {
            let v = c.pow(&Rat::from_int(n.clone()), budget.limits().number_digits)?;
            budget.charge(1)?;
            check_coefficient(&v, budget)?;
            return Ok(RatFun::constant(v));
        }
        let e = n.magnitude().to_u64().ok_or(FormulaError::TooLarge)?;
        let num = self.num.pow(e, budget)?;
        let den = self.den.pow(e, budget)?;
        if n.is_negative() {
            RatFun::new(den, num)
        } else {
            Ok(RatFun { num, den })
        }
    }

    /// Whether two fractions are the same rational function: `a / b = c / d` exactly when
    /// `a d = c b`. Exact whether or not either was reduced.
    pub fn equals(&self, other: &RatFun, budget: &mut Budget) -> Result<bool, FormulaError> {
        if self.den == other.den {
            return Ok(self.num == other.num);
        }
        let left = self.num.mul(&other.den, budget)?;
        let right = other.num.mul(&self.den, budget)?;
        Ok(left == right)
    }

    /// The canonical form (output.md section 2): the fraction reduced by the gcd of numerator
    /// and denominator; a constant denominator divided into the numerator, giving a polynomial
    /// over 1; otherwise whole-number coefficients with no factor common to all of them and a
    /// positive leading coefficient below. With more than [`MAX_GCD_SYMBOLS`] symbols only the
    /// common monomial factor is removed.
    pub fn canonical(&self, budget: &mut Budget) -> Result<RatFun, FormulaError> {
        if self.num.is_zero() {
            return Ok(RatFun::constant(Rat::zero()));
        }
        if let Some(d) = self.den.as_constant() {
            return Ok(RatFun::from_poly(self.num.div_rat(&d, budget)?));
        }
        let g = match poly_gcd(&self.num, &self.den, budget) {
            Ok(Some(g)) => g,
            Ok(None) | Err(FormulaError::Internal) => monomial_content(&self.num, &self.den),
            Err(e) => return Err(e),
        };
        let (mut num, mut den) = match (
            self.num.div_exact(&g, budget)?,
            self.den.div_exact(&g, budget)?,
        ) {
            (Some(n), Some(d)) => (n, d),
            _ => (self.num.clone(), self.den.clone()),
        };
        if let Some(d) = den.as_constant() {
            return Ok(RatFun::from_poly(num.div_rat(&d, budget)?));
        }
        // Whole-number coefficients, no common factor, positive leading coefficient below.
        let mut l = Int::one();
        let mut all: Vec<&Rat> = num.terms.values().collect();
        all.extend(den.terms.values());
        for c in &all {
            l = l.lcm(c.denom());
        }
        let mut g = Int::zero();
        for c in &all {
            let whole = c.numer() * &l;
            let whole = whole.div_rem_trunc(c.denom())?.0;
            g = g.gcd(&whole);
        }
        let mut factor = Rat::new(l, if g.is_zero() { Int::one() } else { g })?;
        if den.leading().is_some_and(|(_, c)| c.is_negative()) {
            factor = factor.neg();
        }
        if !factor.is_one() {
            num = num.scale(&factor, budget)?;
            den = den.scale(&factor, budget)?;
        }
        Ok(RatFun { num, den })
    }

    /// The canonical formula of a fraction in canonical form: the polynomial when the
    /// denominator is 1, otherwise `above / below`, brackets where output.md needs them
    /// (`(c - b) / a`, `c / (a * b)`).
    pub fn to_formula(&self) -> Formula {
        self.to_formula_with(&|s| Formula::symbol(s.clone()))
    }

    /// As [`RatFun::to_formula`], with each symbol replaced by the formula `leaf` gives.
    pub(super) fn to_formula_with(&self, leaf: &dyn Fn(&Symbol) -> Formula) -> Formula {
        match self.den.as_constant() {
            Some(d) if d.is_one() => self.num.to_formula_with(leaf),
            _ => Formula::over(
                self.num.to_formula_with(leaf),
                self.den.to_formula_with(leaf),
            ),
        }
    }

    /// The fraction a formula stands for, when it is built only from numbers, symbols, `+`,
    /// `-`, `*`, `/` and `^` with a constant whole exponent: `None` for anything else, such as
    /// a call or a fractional power. A division by a fraction that is zero is
    /// [`FormulaError::DivisionByZero`]. The result is not reduced; see [`RatFun::canonical`].
    pub fn from_formula(f: &Formula, budget: &mut Budget) -> Result<Option<RatFun>, FormulaError> {
        fold(f, budget, |node, args: Vec<Option<RatFun>>, budget| {
            let mut args = args.into_iter();
            let mut next = || args.next().flatten();
            Ok(match node.kind() {
                Kind::Num(r) => Some(RatFun::constant(r.clone())),
                Kind::Sym(s) => Some(RatFun::from_poly(Poly::symbol(s.clone()))),
                Kind::Call(..) => None,
                Kind::Neg(_) => match next() {
                    Some(a) => Some(a.neg(budget)?),
                    None => None,
                },
                Kind::Add(..) | Kind::Sub(..) | Kind::Mul(..) | Kind::Div(..) | Kind::Pow(..) => {
                    let (Some(a), Some(b)) = (next(), next()) else {
                        return Ok(None);
                    };
                    match node.kind() {
                        Kind::Add(..) => Some(a.add(&b, budget)?),
                        Kind::Sub(..) => Some(a.sub(&b, budget)?),
                        Kind::Mul(..) => Some(a.mul(&b, budget)?),
                        Kind::Div(..) => Some(a.div(&b, budget)?),
                        _ => match b.as_constant().and_then(|e| e.to_int()) {
                            Some(e) => Some(a.pow(&e, budget)?),
                            None => None,
                        },
                    }
                }
            })
        })
    }
}

/// The product of each symbol's least exponent over every term of both polynomials.
fn monomial_content(a: &Poly, b: &Poly) -> Poly {
    let mut g: Option<Monomial> = None;
    for m in a.terms.keys().chain(b.terms.keys()) {
        g = Some(match g {
            None => m.clone(),
            Some(h) => h.gcd(m),
        });
    }
    Poly::term(g.unwrap_or_default(), Rat::one())
}

/// The gcd of two polynomials over the rationals, normalised to whole coefficients with no
/// common factor and a positive leading coefficient; 1 when they have no common factor. `None`
/// when more than [`MAX_GCD_SYMBOLS`] symbols occur. [`FormulaError::Internal`] means a step
/// that must divide exactly did not; callers fall back to the monomial content.
pub(super) fn poly_gcd(
    a: &Poly,
    b: &Poly,
    budget: &mut Budget,
) -> Result<Option<Poly>, FormulaError> {
    let mut symbols = a.symbols();
    symbols.extend(b.symbols());
    if symbols.len() > MAX_GCD_SYMBOLS {
        return Ok(None);
    }
    gcd_rec(a, b, budget).map(Some)
}

/// The gcd by primitive pseudo-remainder sequences, recursive in the main symbol (the first in
/// alphabetical order): contents are gcds of polynomials in fewer symbols, so the recursion is
/// at most as deep as the number of symbols.
fn gcd_rec(a: &Poly, b: &Poly, budget: &mut Budget) -> Result<Poly, FormulaError> {
    if a.is_zero() {
        return normalise(b, budget);
    }
    if b.is_zero() {
        return normalise(a, budget);
    }
    if a.as_constant().is_some() || b.as_constant().is_some() {
        return Ok(Poly::constant(Rat::one()));
    }
    let mut symbols = a.symbols();
    symbols.extend(b.symbols());
    let Some(v) = symbols.into_iter().next() else {
        return Ok(Poly::constant(Rat::one()));
    };
    let ca = content(a, &v, budget)?;
    let cb = content(b, &v, budget)?;
    let pa = a.div_exact(&ca, budget)?.ok_or(FormulaError::Internal)?;
    let pb = b.div_exact(&cb, budget)?.ok_or(FormulaError::Internal)?;
    let c = gcd_rec(&ca, &cb, budget)?;
    let (mut p, mut q) = if pa.degree_in(&v) >= pb.degree_in(&v) {
        (pa, pb)
    } else {
        (pb, pa)
    };
    let g = loop {
        budget.charge(1)?;
        if q.degree_in(&v) == 0 {
            // q is primitive and free of v: a non-zero constant.
            break Poly::constant(Rat::one());
        }
        let r = prem(&p, &q, &v, budget)?;
        if r.is_zero() {
            break q;
        }
        p = q;
        let cr = content(&r, &v, budget)?;
        q = r.div_exact(&cr, budget)?.ok_or(FormulaError::Internal)?;
    };
    normalise(&c.mul(&g, budget)?, budget)
}

/// The content of `p` in `v`: the gcd of its coefficients, polynomials free of `v`.
fn content(p: &Poly, v: &Symbol, budget: &mut Budget) -> Result<Poly, FormulaError> {
    let parts = p.coefficients_in(v, budget)?;
    let mut g: Option<Poly> = None;
    for c in parts.into_values() {
        let next = match g {
            None => normalise(&c, budget)?,
            Some(h) => gcd_rec(&h, &c, budget)?,
        };
        let done = next.as_constant().is_some();
        g = Some(next);
        if done {
            break;
        }
    }
    Ok(g.unwrap_or_else(|| Poly::constant(Rat::one())))
}

/// The pseudo-remainder of `p` by `q` in `v`: `lc(q)^k p - s q` with degree in `v` below that
/// of `q`. Each round cancels the leading power of `v`.
fn prem(p: &Poly, q: &Poly, v: &Symbol, budget: &mut Budget) -> Result<Poly, FormulaError> {
    let dq = q.degree_in(v);
    let lcq = q
        .coefficients_in(v, budget)?
        .remove(&dq)
        .ok_or(FormulaError::Internal)?;
    let mut r = p.clone();
    while !r.is_zero() && r.degree_in(v) >= dq {
        budget.charge(1)?;
        let dr = r.degree_in(v);
        let lcr = r
            .coefficients_in(v, budget)?
            .remove(&dr)
            .ok_or(FormulaError::Internal)?;
        let shift = Poly::term(
            Monomial::power(v.clone(), dr.saturating_sub(dq)),
            Rat::one(),
        );
        let t = lcr.mul(&shift, budget)?.mul(q, budget)?;
        r = lcq.mul(&r, budget)?.sub(&t, budget)?;
    }
    Ok(r)
}

/// A gcd result normalised: whole coefficients with no common factor and a positive leading
/// coefficient; any non-zero constant becomes 1.
fn normalise(p: &Poly, budget: &mut Budget) -> Result<Poly, FormulaError> {
    if p.is_zero() {
        return Ok(Poly::zero());
    }
    if p.as_constant().is_some() {
        return Ok(Poly::constant(Rat::one()));
    }
    let mut l = Int::one();
    for c in p.terms.values() {
        l = l.lcm(c.denom());
    }
    let mut g = Int::zero();
    for c in p.terms.values() {
        let whole = (c.numer() * &l).div_rem_trunc(c.denom())?.0;
        g = g.gcd(&whole);
    }
    let mut factor = Rat::new(l, if g.is_zero() { Int::one() } else { g })?;
    if p.leading().is_some_and(|(_, c)| c.is_negative()) {
        factor = factor.neg();
    }
    p.scale(&factor, budget)
}

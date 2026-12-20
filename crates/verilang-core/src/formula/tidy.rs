//! Constant folding for everything else: `tidy`, and the library functions `simplify` and
//! `expand`.
//!
//! The documents promise this much and no more (design document, "Formulas"): a formula that is
//! not a polynomial or a fraction of polynomials is only tidied, with constants folded and zeros
//! and ones removed. Tidying here is:
//!
//! - every part without symbols that has an exact value is replaced by that value, printed as
//!   output.md writes numbers and exact roots: `sqrt(8)` becomes `2 * sqrt(2)`, `sin(0)` becomes
//!   `0`. A part without an exact value (`2^(1 / 3)`, `sin(1)`, `1 / 0`) is kept as it is;
//! - `a + 0`, `0 + a`, `a - 0`, `a * 1`, `1 * a`, `a / 1` and `a^1` become `a`; `0 - a`,
//!   `-1 * a`, `a * -1` and `a / -1` become `-a`; `a * 0`, `0 * a` and `0 / a` (with `a` not 0)
//!   become `0`; `a^0` and `1^a` become `1`; `--a` becomes `a`.
//!
//! Nothing is reordered or multiplied out. `simplify` gives the canonical form when the tidied
//! formula is a polynomial or a fraction of polynomials, and the tidied formula otherwise.
//! `expand` multiplies out every product of sums, also inside function arguments, treating each
//! call and each power that is not a whole power as one opaque factor.

use std::collections::BTreeMap;

use super::FormulaError;
use super::bounds::{ConstSign, const_sign};
use super::exact::ExactValue;
use super::poly::{Monomial, Poly, RatFun};
use super::repr::{Formula, Func, Kind, Symbol, fold, print_raw};
use super::subst::{apply, apply_call, apply_pow};
use crate::budget::Budget;
use crate::num::Rat;

/// A tidied part and its exact value, when it has one.
struct Tidied {
    f: Formula,
    val: Option<ExactValue>,
}

impl Tidied {
    fn constant(v: ExactValue) -> Tidied {
        Tidied {
            f: Formula::from_exact(&v),
            val: Some(v),
        }
    }

    fn is_zero(&self) -> bool {
        self.val.as_ref().is_some_and(ExactValue::is_zero)
    }

    fn is_one(&self) -> bool {
        self.val.as_ref().is_some_and(ExactValue::is_one)
    }

    fn is_minus_one(&self) -> bool {
        matches!(&self.val, Some(ExactValue::Rat(r)) if r == &Rat::from_i64(-1))
    }
}

/// `-t`, without a double minus sign.
fn negate(t: Tidied) -> Tidied {
    if let Some(v) = &t.val {
        return Tidied::constant(v.neg());
    }
    match t.f.kind() {
        Kind::Neg(inner) => Tidied {
            f: inner.clone(),
            val: None,
        },
        _ => Tidied {
            f: Formula::negate(t.f),
            val: None,
        },
    }
}

/// Folds constants and removes zeros and ones, as the module documentation lists. One step per
/// node, plus the number costs of the constants folded.
pub fn tidy(f: &Formula, budget: &mut Budget) -> Result<Formula, FormulaError> {
    fold(f, budget, tidy_node).map(|t| t.f)
}

fn tidy_node(
    node: &Formula,
    args: Vec<Tidied>,
    budget: &mut Budget,
) -> Result<Tidied, FormulaError> {
    match node.kind() {
        Kind::Num(r) => {
            return Ok(Tidied {
                f: node.clone(),
                val: Some(ExactValue::Rat(r.clone())),
            });
        }
        Kind::Sym(_) => {
            return Ok(Tidied {
                f: node.clone(),
                val: None,
            });
        }
        _ => {}
    }
    let values: Option<Vec<ExactValue>> = args.iter().map(|t| t.val.clone()).collect();
    if let Some(values) = values {
        match apply(node, &values, budget) {
            Ok(v) => return Ok(Tidied::constant(v)),
            // The square root of a negative number is no formula to keep.
            Err(e) if !e.is_value_error() || e == FormulaError::NegativeRoot => return Err(e),
            Err(_) => {}
        }
    } else if let Some(radicand) = square_root_of(node, &args)
        && const_sign(&radicand.f, budget)? == ConstSign::Sign(-1)
    {
        return Err(FormulaError::NegativeRoot);
    }
    let mut it = args.into_iter();
    let (Some(a), b) = (it.next(), it.next()) else {
        return Err(FormulaError::Internal);
    };
    let zero = || Tidied::constant(ExactValue::Rat(Rat::zero()));
    let one = || Tidied::constant(ExactValue::Rat(Rat::one()));
    let rebuilt = |a: &Tidied, b: Option<&Tidied>| -> Result<Tidied, FormulaError> {
        let kids: Vec<Formula> = match b {
            Some(b) => vec![a.f.clone(), b.f.clone()],
            None => vec![a.f.clone()],
        };
        Ok(Tidied {
            f: node.with_children(&kids)?,
            val: None,
        })
    };
    let Some(b) = b else {
        return match node.kind() {
            Kind::Neg(_) => Ok(negate(a)),
            _ => rebuilt(&a, None),
        };
    };
    Ok(match node.kind() {
        Kind::Add(..) if a.is_zero() => b,
        Kind::Add(..) if b.is_zero() => a,
        Kind::Sub(..) if b.is_zero() => a,
        Kind::Sub(..) if a.is_zero() => negate(b),
        Kind::Mul(..) if a.is_zero() || b.is_zero() => zero(),
        Kind::Mul(..) if a.is_one() => b,
        Kind::Mul(..) if b.is_one() => a,
        Kind::Mul(..) if a.is_minus_one() => negate(b),
        Kind::Mul(..) if b.is_minus_one() => negate(a),
        Kind::Div(..) if b.is_one() => a,
        Kind::Div(..) if b.is_minus_one() => negate(a),
        Kind::Div(..) if a.is_zero() && !b.is_zero() => zero(),
        Kind::Pow(..) if b.is_zero() => one(),
        Kind::Pow(..) if b.is_one() => a,
        Kind::Pow(..) if a.is_one() => one(),
        _ => rebuilt(&a, Some(&b))?,
    })
}

/// The radicand when `node` takes a square root: `sqrt(a)`, or `a^e` with `e` a fraction whose
/// denominator is 2.
fn square_root_of<'t>(node: &Formula, args: &'t [Tidied]) -> Option<&'t Tidied> {
    match node.kind() {
        Kind::Call(Func::Sqrt, _) => args.first(),
        Kind::Pow(..) => match args.get(1)?.val.as_ref()?.as_rat() {
            Some(e) if e.denom().to_u64() == Some(2) => args.first(),
            _ => None,
        },
        _ => None,
    }
}

/// The library function `simplify`: the canonical form where one exists, otherwise the tidied
/// formula (library.md section 6). A formula that divides by a polynomial that is zero, such as
/// `x / (x - x)`, has no canonical form and is only tidied.
pub fn simplify(f: &Formula, budget: &mut Budget) -> Result<Formula, FormulaError> {
    simplify_form(f, budget).map(|(s, _)| s)
}

/// [`simplify`], and whether the result is the canonical form of a polynomial or a fraction of
/// polynomials.
pub fn simplify_form(f: &Formula, budget: &mut Budget) -> Result<(Formula, bool), FormulaError> {
    let t = tidy(f, budget)?;
    match RatFun::from_formula(&t, budget) {
        Ok(Some(r)) => Ok((r.canonical(budget)?.to_formula(), true)),
        Ok(None) => Ok((t, false)),
        Err(e) if e.is_value_error() => Ok((t, false)),
        Err(e) => Err(e),
    }
}

/// The library function `expand`: multiplies out brackets. A polynomial or a fraction of
/// polynomials gets its canonical form, as with `simplify`. Otherwise every call and every power
/// that is not a whole power counts as one factor, its argument expanded too; such factors are
/// ordered among the symbols by their printed text. A formula that divides by zero is only
/// tidied.
pub fn expand(f: &Formula, budget: &mut Budget) -> Result<Formula, FormulaError> {
    let mut atoms = Atoms::default();
    let g = match generalize(f, &mut atoms, budget) {
        Ok(g) => g,
        Err(e) if e.is_value_error() => return tidy(f, budget),
        Err(e) => return Err(e),
    };
    let c = g.canonical(budget)?;
    Ok(c.to_formula_with(&|s| atoms.leaf(s)))
}

/// Whether the formula is undefined for some values of its symbols: it divides by a part with
/// symbols, raises one to a power that is not a whole number of at least 0 (or a number that is
/// not positive to a power with symbols), or takes `sqrt` or `log` of one. `simplify` and `expand` may cancel such a part, so a value they give keeps the
/// formula as written for later substitution (language-reference.md, "Formulas"). One step per
/// node visited.
pub fn restricts_domain(f: &Formula, budget: &mut Budget) -> Result<bool, FormulaError> {
    let mut stack = vec![f];
    while let Some(node) = stack.pop() {
        budget.charge(1)?;
        if !node.has_symbols() {
            continue;
        }
        let restricted = match node.kind() {
            Kind::Div(_, d) => d.has_symbols(),
            Kind::Pow(b, e) if b.has_symbols() => {
                !e.as_num().is_some_and(|n| n.is_whole() && !n.is_negative())
            }
            Kind::Pow(b, _) => !b.as_num().is_some_and(|n| n.signum() > 0),
            Kind::Call(Func::Sqrt | Func::Log, _) => true,
            _ => false,
        };
        if restricted {
            return Ok(true);
        }
        let (a, b) = node.children();
        stack.extend(a);
        stack.extend(b);
    }
    Ok(false)
}

/// The opaque factors of a generalised fraction: each is named by a symbol whose name is the
/// factor's printed text, which always holds `(` or `^`, so no program symbol has it.
#[derive(Default)]
pub(super) struct Atoms {
    map: BTreeMap<Symbol, Formula>,
    // A radical raised to its index is its radicand. Store each
    // relation after its children so reduction terminates.
    radicals: Vec<(Symbol, u64, Poly)>,
}

impl Atoms {
    /// The formula a symbol stands for: the factor it names, or the symbol itself.
    pub(super) fn leaf(&self, s: &Symbol) -> Formula {
        self.map
            .get(s)
            .cloned()
            .unwrap_or_else(|| Formula::symbol(s.clone()))
    }

    /// The fraction that is the opaque factor `f`. Printing its name costs one step per node.
    fn atom(&mut self, f: Formula, budget: &mut Budget) -> Result<RatFun, FormulaError> {
        let name = print_raw(&f, budget)?;
        let s = Symbol::new(&name);
        self.map.entry(s.clone()).or_insert(f);
        Ok(RatFun::from_poly(Poly::symbol(s)))
    }

    fn radical(
        &mut self,
        f: Formula,
        radicand: &RatFun,
        index: u64,
        b: &mut Budget,
    ) -> Result<RatFun, FormulaError> {
        let result = self.atom(f, b)?;
        if let Some(p) = radicand.as_poly(b)?
            && let Some(s) = result.numerator().symbols().into_iter().next()
            && !self.radicals.iter().any(|(key, _, _)| key == &s)
        {
            self.radicals.push((s, index, p));
        }
        Ok(result)
    }

    /// An exact value as a fraction over the opaque factor `sqrt(d)`.
    fn exact(&mut self, v: &ExactValue, budget: &mut Budget) -> Result<RatFun, FormulaError> {
        match v {
            ExactValue::Rat(r) => Ok(RatFun::constant(r.clone())),
            ExactValue::Real(x) => {
                let root = Formula::call(
                    Func::Sqrt,
                    Formula::num(Rat::from_int(x.radicand().clone())),
                );
                let r = self.atom(root, budget)?;
                let b = r.mul(&RatFun::constant(x.root_coefficient().clone()), budget)?;
                b.add(&RatFun::constant(x.rational_part().clone()), budget)
            }
        }
    }

    /// The canonical formula of a generalised fraction, its factors put back.
    fn formula(&mut self, r: &RatFun, budget: &mut Budget) -> Result<Formula, FormulaError> {
        let r = self.reduce_roots(r, budget)?;
        Ok(r.canonical(budget)?.to_formula_with(&|s| self.leaf(s)))
    }

    /// The radicand `d` when `s` names the factor `sqrt(d)` of a whole number.
    fn root_radicand(&self, s: &Symbol) -> Option<Rat> {
        match self.map.get(s)?.kind() {
            Kind::Call(Func::Sqrt, a) => a
                .as_num()
                .filter(|d| d.is_whole() && d.signum() > 0)
                .cloned(),
            _ => None,
        }
    }

    /// The fraction with every `sqrt(d)^e`, `e >= 2`, replaced by `d^(e div 2) · sqrt(d)^(e mod 2)`,
    /// which is exact. A denominator that becomes zero is [`FormulaError::DivisionByZero`].
    pub(super) fn reduce_roots(
        &mut self,
        r: &RatFun,
        budget: &mut Budget,
    ) -> Result<RatFun, FormulaError> {
        let num = self.reduce_poly(r.numerator(), budget)?;
        let den = self.reduce_poly(r.denominator(), budget)?;
        match (num, den) {
            (None, None) => Ok(r.clone()),
            (n, d) => RatFun::new(
                n.unwrap_or_else(|| r.numerator().clone()),
                d.unwrap_or_else(|| r.denominator().clone()),
            ),
        }
    }

    /// [`Atoms::reduce_roots`] on one polynomial; `None` when nothing changes.
    fn reduce_poly(&mut self, p: &Poly, budget: &mut Budget) -> Result<Option<Poly>, FormulaError> {
        let mut reduced = None;
        for (s, index, radicand) in self.radicals.iter().rev() {
            let current = reduced.as_ref().unwrap_or(p);
            budget.charge(1)?;
            if current.degree_in(s) < *index {
                continue;
            }
            let mut sum = Poly::zero();
            for (exp, coeff) in current.coefficients_in(s, budget)? {
                let keep = Poly::term(Monomial::power(s.clone(), exp % index), Rat::one());
                let power = radicand.pow(exp / index, budget)?;
                sum = sum.add(&coeff.mul(&keep, budget)?.mul(&power, budget)?, budget)?;
            }
            reduced = Some(sum);
        }
        let p = reduced.as_ref().unwrap_or(p);
        let needs = p.terms().any(|(m, _)| {
            let mut roots = m
                .vars()
                .iter()
                .filter(|(s, _)| self.root_radicand(s).is_some());
            roots
                .next()
                .is_some_and(|(_, e)| *e >= 2 || roots.next().is_some())
        });
        if !needs {
            return Ok(reduced);
        }
        let limit = budget.limits().number_digits;
        let mut terms = Vec::with_capacity(p.len());
        for (m, c) in p.terms() {
            let mut mono = Monomial::one();
            let mut coefficient = c.clone();
            let mut product = Rat::one();
            for (s, e) in m.vars() {
                if let Some(d) = self.root_radicand(s) {
                    let factor = d.pow(&Rat::from_u64(*e / 2), limit)?;
                    coefficient = &coefficient * &factor;
                    if e % 2 == 1 {
                        product = &product * &d;
                        budget.check_digits(&product)?;
                    }
                } else {
                    mono = mono.mul(&Monomial::power(s.clone(), *e))?;
                }
            }
            // Only positive rational radicands can be combined this way.
            if !product.is_one() {
                match ExactValue::Rat(product).sqrt(budget)? {
                    ExactValue::Rat(r) => coefficient = &coefficient * &r,
                    ExactValue::Real(r) => {
                        coefficient = &coefficient * r.root_coefficient();
                        let root = Formula::call(
                            Func::Sqrt,
                            Formula::num(Rat::from_int(r.radicand().clone())),
                        );
                        let key = Symbol::new(&print_raw(&root, budget)?);
                        self.map.entry(key.clone()).or_insert(root);
                        mono = mono.mul(&Monomial::power(key, 1))?;
                    }
                }
            }
            terms.push((mono, coefficient));
        }
        Poly::from_terms(terms, budget).map(Some)
    }
}

/// The formula as a fraction of polynomials in its symbols and its opaque factors: calls, and
/// powers that are not whole powers, each with its argument in canonical form. Two formulas
/// whose generalised fractions are equal are equal wherever both are defined, because putting
/// any values in place of the factors respects every ring operation. A factor `sqrt(d)` of a
/// whole number squared is replaced by `d`, which is exact. A division by a fraction that is zero
/// is [`FormulaError::DivisionByZero`].
pub(super) fn generalize(
    f: &Formula,
    atoms: &mut Atoms,
    budget: &mut Budget,
) -> Result<RatFun, FormulaError> {
    let r = generalize_fold(f, atoms, budget)?;
    atoms.reduce_roots(&r, budget)
}

fn generalize_fold(
    f: &Formula,
    atoms: &mut Atoms,
    budget: &mut Budget,
) -> Result<RatFun, FormulaError> {
    fold(f, budget, |node, args, budget| {
        let mut it = args.into_iter();
        match node.kind() {
            Kind::Num(r) => Ok(RatFun::constant(r.clone())),
            Kind::Sym(s) => Ok(RatFun::from_poly(Poly::symbol(s.clone()))),
            Kind::Neg(_) => it.next().ok_or(FormulaError::Internal)?.neg(budget),
            Kind::Call(func, _) => {
                let a = it.next().ok_or(FormulaError::Internal)?;
                let a = atoms.reduce_roots(&a, budget)?.canonical(budget)?;
                if let Some(c) = a.as_constant() {
                    match apply_call(*func, &ExactValue::Rat(c.clone()), budget) {
                        Ok(v) => return atoms.exact(&v, budget),
                        Err(e) if !e.is_value_error() || e == FormulaError::NegativeRoot => {
                            return Err(e);
                        }
                        Err(_) => {}
                    }
                }
                let arg = atoms.formula(&a, budget)?;
                let call = Formula::call(*func, arg.clone());
                if *func == Func::Sqrt {
                    // `sqrt(d)^2 = d` only where the root is defined: a constant
                    // radicand must be shown not negative first.
                    match const_sign(&arg, budget)? {
                        ConstSign::Sign(-1) => return Err(FormulaError::NegativeRoot),
                        ConstSign::Unknown => return atoms.atom(call, budget),
                        _ => {}
                    }
                    atoms.radical(call, &a, 2, budget)
                } else {
                    atoms.atom(call, budget)
                }
            }
            _ => {
                let (Some(a), Some(b)) = (it.next(), it.next()) else {
                    return Err(FormulaError::Internal);
                };
                match node.kind() {
                    Kind::Add(..) => a.add(&b, budget),
                    Kind::Sub(..) => a.sub(&b, budget),
                    Kind::Mul(..) => a.mul(&b, budget),
                    Kind::Div(..) => a.div(&b, budget),
                    _ => {
                        let b = atoms.reduce_roots(&b, budget)?.canonical(budget)?;
                        let exponent = b.as_constant();
                        if let Some(e) = exponent.as_ref().and_then(Rat::to_int) {
                            return a.pow(&e, budget);
                        }
                        let a = atoms.reduce_roots(&a, budget)?.canonical(budget)?;
                        if let (Some(base), Some(e)) = (a.as_constant(), &exponent) {
                            let v = apply_pow(
                                &ExactValue::Rat(base),
                                &ExactValue::Rat(e.clone()),
                                budget,
                            );
                            match v {
                                Ok(v) => return atoms.exact(&v, budget),
                                Err(e)
                                    if !e.is_value_error() || e == FormulaError::NegativeRoot =>
                                {
                                    return Err(e);
                                }
                                Err(_) => {}
                            }
                        }
                        let base = atoms.formula(&a, budget)?;
                        let exp = atoms.formula(&b, budget)?;
                        let cube = exponent
                            .is_some_and(|e| e.numer().is_one() && e.denom().to_u64() == Some(3));
                        let power = Formula::pow(base, exp);
                        if cube {
                            atoms.radical(power, &a, 3, budget)
                        } else {
                            atoms.atom(power, budget)
                        }
                    }
                }
            }
        }
    })
}

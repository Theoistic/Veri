//! Tests of the enumeration walk (implementation guide section 6.7,
//! "Enumeration").
//!
//! Three walks run behind the one entry point, chosen per thread by
//! [`Mode`]:
//!
//! - the real walk (`enumerate.rs`);
//! - a slow walk written again from section 6.7 in the plainest style
//!   (possible values as sorted lists, every domain built, a recursive walk)
//!   that charges the same steps; real and slow must give the same output and
//!   the same step count on every generated puzzle, also when the budget
//!   runs out part way;
//! - a reference enumerator: plain nested loops over every case with no
//!   narrowing and no early tests. For `all` it gives the form's result
//!   (which must equal the real one, error included); for `find`, `count`
//!   and `some` it records the truth or error of every part at every case,
//!   and [`judge`] checks the real result against that record.

use std::cell::{Cell, RefCell};

use super::*;
use crate::budget::Limits;
use crate::check::{Scope, check};
use crate::eval::{Layout, RunResult};
use crate::host::Host;
use crate::library::UnitRegistry;
use crate::syntax::parse;
use crate::testkit::{Rng, property};
use crate::value::find_layout;

// -- Modes ------------------------------------------------------------------------

/// Which walk `quantified` uses in this thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The real walk.
    Real,
    /// The slow walk of this file.
    Slow,
    /// The reference enumerator of this file.
    Reference,
}

thread_local! {
    static MODE: Cell<Mode> = const { Cell::new(Mode::Real) };
    static RECORD: RefCell<Vec<RefRecord>> = const { RefCell::new(Vec::new()) };
}

/// The walk of the current mode, when it is not the real one.
pub(super) fn other_walk(
    interp: &mut Interp<'_>,
    expr: &CheckedExpr,
) -> Option<Result<Quantified, Stop>> {
    match MODE.with(Cell::get) {
        Mode::Real => None,
        Mode::Slow => Some(slow::quantified(interp, expr)),
        Mode::Reference => Some(reference::quantified(interp, expr)),
    }
}

fn with_mode<T>(mode: Mode, f: impl FnOnce() -> T) -> T {
    let before = MODE.with(|m| m.replace(mode));
    let out = f();
    MODE.with(|m| m.set(before));
    out
}

// -- The pipeline -------------------------------------------------------------------

fn limits(steps: u64) -> Limits {
    Limits {
        steps,
        ..Limits::DEFAULT
    }
}

/// Parses, checks and runs `src`; a reading or checking error is `Err`,
/// rendered.
fn run(src: &str, lim: Limits) -> Result<RunResult, String> {
    let units = UnitRegistry::new();
    let program = parse(src, &units.unit_names()).map_err(|d| d.render(src))?;
    let scope = Scope::new(lim);
    let checked = check(&program, src, &scope).map_err(|d| d.render(src))?;
    let mut host = Host::new();
    Ok(crate::eval::run(&checked, &mut host, lim))
}

/// The output as the text form prints it: check lines, answer, evidence, or
/// the error alone.
fn render(src: &str, r: &RunResult) -> String {
    if let Some(d) = &r.error {
        return d.render(src);
    }
    let mut lines = Vec::new();
    for c in &r.checks {
        lines.push(match &c.detail {
            Some(d) => format!("check {}: {:<8}{d}", c.n, c.result.as_str()),
            None => format!("check {}: {}", c.n, c.result.as_str()),
        });
    }
    match (r.layout, &r.answer) {
        (Layout::Find, Some(Value::List(items))) => {
            lines.push(format!("answer: {}", find_layout(items, &r.types, true)));
        }
        (_, Some(v)) => lines.push(format!("answer: {}", v.answer_text(&r.types))),
        _ => {}
    }
    lines.push(format!("evidence: {}", r.evidence.line()));
    lines.join("\n")
}

/// The output and the steps used, with the default limits.
fn out(src: &str) -> String {
    out_steps(src, Limits::DEFAULT.steps)
}

fn out_steps(src: &str, steps: u64) -> String {
    match run(src, limits(steps)) {
        Ok(r) => render(src, &r),
        Err(e) => e,
    }
}

fn steps_of(src: &str) -> u64 {
    match run(src, Limits::DEFAULT) {
        Ok(r) => {
            assert!(r.error.is_none(), "{}", render(src, &r));
            r.steps_used
        }
        Err(e) => panic!("{e}"),
    }
}

#[track_caller]
fn same(src: &str, expected: &str) {
    assert_eq!(out(src), expected, "\nprogram:\n{src}");
}

#[track_caller]
fn same_steps(src: &str, steps: u64, expected: &str) {
    assert_eq!(out_steps(src, steps), expected, "\nprogram:\n{src}");
}

// -- The slow walk ------------------------------------------------------------------

mod slow {
    //! Section 6.7 again, as plainly as it can be written: every domain is
    //! built as a list, the possible values of a binder are a sorted list
    //! without repeats, and everything is recomputed when needed.

    use super::*;
    use crate::check::Callee;
    use crate::syntax::ast::{CompareOp, UnaryOp};

    #[derive(Clone, Debug)]
    enum V {
        Lit(Value),
        Name(Slot),
    }

    #[derive(Clone, Debug)]
    enum P {
        Distinct(Vec<usize>),
        /// `c + sum a[i] * x[i]  op  0`, `a` one entry per binder, and the
        /// binders written in the part.
        Lin {
            op: CompareOp,
            c: Rat,
            a: Vec<Rat>,
            names: Vec<usize>,
        },
        EqV(usize, V),
        NeV(usize, V),
        EqB(usize, usize),
        NeB(usize, usize),
        /// Kind 4: `c + sum of terms  op  0`, each term a coefficient and
        /// its binders with their powers, and the binders written.
        Prod {
            op: CompareOp,
            c: Rat,
            terms: Vec<(Rat, Vec<(usize, u64)>)>,
            names: Vec<usize>,
        },
    }

    impl P {
        fn names(&self) -> Vec<usize> {
            match self {
                P::Distinct(xs) => xs.clone(),
                P::Lin { names, .. } | P::Prod { names, .. } => names.clone(),
                P::EqV(x, _) | P::NeV(x, _) => vec![*x],
                P::EqB(x, y) | P::NeB(x, y) => vec![*x, *y],
            }
        }
    }

    struct Cx<'e> {
        all: bool,
        slots: Vec<Slot>,
        whole: Vec<bool>,
        parts: Vec<P>,
        tests: Vec<Vec<&'e CheckedExpr>>,
        /// For each binder, whether its domain is a range, once computed.
        range: Vec<bool>,
        /// Kind 4 and the bound: the sets each was last applied to, and
        /// whether it removed a value then.
        memo: std::cell::RefCell<std::collections::BTreeMap<usize, SlowApplied>>,
        /// The run follows a value of the last binder: no bound there.
        at_last: std::cell::Cell<bool>,
        /// Per level, the tested parts and the parts of kind 4 bound there,
        /// in written order.
        order: Vec<Vec<Item<'e>>>,
        /// `find … lowest` or `highest` with its bound: the expression as
        /// a polynomial, lowest or not, the best so far, where its part is,
        /// and whether it changed since it was last applied.
        bound: Option<SlowBound>,
    }

    type SlowApplied = (Vec<Vec<Value>>, bool);

    #[derive(Clone, Copy)]
    enum Item<'e> {
        Test(&'e CheckedExpr),
        Check(usize),
    }

    struct SlowBound {
        c: Rat,
        terms: Vec<(Rat, Vec<(usize, u64)>)>,
        names: Vec<usize>,
        lowest: bool,
        best: Option<Rat>,
        at: Option<usize>,
        pending: bool,
    }

    impl Cx<'_> {
        fn var(&self, e: &CheckedExpr) -> Option<usize> {
            match &e.kind {
                CheckedKind::Local(s) => self.slots.iter().position(|x| x == s),
                _ => None,
            }
        }
    }

    fn lit(e: &CheckedExpr) -> Option<Value> {
        e.literal().or(match &e.kind {
            CheckedKind::Bool(b) => Some(Value::Bool(*b)),
            CheckedKind::Quantity { value, .. } => Some(value.clone()),
            CheckedKind::NamedValue { ty, pos } => Some(Value::Named(*ty, *pos)),
            _ => None,
        })
    }

    fn whole_lit(e: &CheckedExpr) -> Option<Rat> {
        match &e.kind {
            CheckedKind::Number { value, .. } if value.is_whole() => Some(value.clone()),
            _ => None,
        }
    }

    /// `(constant, coefficients, names)` of a term.
    fn term(cx: &Cx<'_>, e: &CheckedExpr, minus: bool) -> Option<(Rat, Vec<Rat>, Vec<usize>)> {
        let n = cx.slots.len();
        let unit = |i: usize, k: Rat| {
            let mut a = vec![Rat::zero(); n];
            a[i] = k;
            a
        };
        match &e.kind {
            CheckedKind::Unary {
                op: UnaryOp::Neg,
                arg,
                ..
            } if minus => {
                let (c, a, ns) = term(cx, arg, false)?;
                Some((c.neg(), a.iter().map(Rat::neg).collect(), ns))
            }
            CheckedKind::Number { .. } => Some((whole_lit(e)?, vec![Rat::zero(); n], vec![])),
            CheckedKind::Local(_) => {
                let i = cx.var(e)?;
                Some((Rat::zero(), unit(i, Rat::one()), vec![i]))
            }
            CheckedKind::Binary {
                op: BinaryOp::Mul,
                lhs,
                rhs,
                ..
            } => {
                let k = match &lhs.kind {
                    CheckedKind::Unary {
                        op: UnaryOp::Neg,
                        arg,
                        ..
                    } if minus => whole_lit(arg)?.neg(),
                    _ => whole_lit(lhs)?,
                };
                let i = cx.var(rhs)?;
                Some((Rat::zero(), unit(i, k), vec![i]))
            }
            _ => None,
        }
    }

    fn side(cx: &Cx<'_>, e: &CheckedExpr) -> Option<(Rat, Vec<Rat>, Vec<usize>)> {
        match &e.kind {
            CheckedKind::Binary {
                op: op @ (BinaryOp::Add | BinaryOp::Sub),
                lhs,
                rhs,
                ..
            } => {
                let (c1, a1, mut n1) = side(cx, lhs)?;
                let (c2, a2, n2) = side(cx, rhs)?;
                let s = if *op == BinaryOp::Add {
                    Rat::one()
                } else {
                    Rat::one().neg()
                };
                n1.extend(n2);
                Some((
                    &c1 + &(&s * &c2),
                    a1.iter().zip(&a2).map(|(x, y)| x + &(&s * y)).collect(),
                    n1,
                ))
            }
            _ => term(cx, e, true),
        }
    }

    /// Whether a value of type `ty` may hold a formula, read off the type's
    /// debug form (`Any` and `Solutions` counted, to be safe).
    fn formula_type(ty: &Type) -> bool {
        let d = format!("{ty:?}");
        ["Formula", "Any", "Solutions"]
            .iter()
            .any(|w| d.contains(w))
    }

    fn one_comparison(cx: &Cx<'_>, l: &CheckedExpr, op: CompareOp, r: &CheckedExpr) -> Option<P> {
        // A part with a formula in it is tested.
        if formula_type(&l.ty) || formula_type(&r.ty) {
            return None;
        }
        // Kind 3 first.
        if matches!(op, CompareOp::Eq | CompareOp::Ne)
            && let Some(x) = cx.var(l)
        {
            if let Some(y) = cx.var(r) {
                if y != x {
                    return Some(if op == CompareOp::Eq {
                        P::EqB(x, y)
                    } else {
                        P::NeB(x, y)
                    });
                }
            } else if let Some(v) = lit(r) {
                return Some(if op == CompareOp::Eq {
                    P::EqV(x, V::Lit(v))
                } else {
                    P::NeV(x, V::Lit(v))
                });
            } else if let CheckedKind::Local(s) = &r.kind {
                return Some(if op == CompareOp::Eq {
                    P::EqV(x, V::Name(*s))
                } else {
                    P::NeV(x, V::Name(*s))
                });
            }
        }
        if op == CompareOp::Ne {
            return None;
        }
        lin_part(cx, l, op, r).or_else(|| prod_part(cx, l, op, r))
    }

    fn lin_part(cx: &Cx<'_>, l: &CheckedExpr, op: CompareOp, r: &CheckedExpr) -> Option<P> {
        let (c1, a1, mut n1) = side(cx, l)?;
        let (c2, a2, n2) = side(cx, r)?;
        n1.extend(n2);
        n1.sort_unstable();
        n1.dedup();
        if n1.iter().any(|i| !cx.whole[*i]) {
            return None;
        }
        let a: Vec<Rat> = a1.iter().zip(&a2).map(|(x, y)| x - y).collect();
        if a.iter().all(Rat::is_zero) {
            return None;
        }
        Some(P::Lin {
            op,
            c: &c1 - &c2,
            a,
            names: n1,
        })
    }

    /// A polynomial read from a sum of products: the constant, each term
    /// by its powers, the binders written, and whether a term was written
    /// with two or more binder factors.
    type Pl = (
        Rat,
        std::collections::BTreeMap<Vec<(usize, u64)>, Rat>,
        Vec<usize>,
        bool,
    );

    fn pfactor(
        cx: &Cx<'_>,
        e: &CheckedExpr,
        minus_ok: bool,
        out: &mut (Rat, Vec<(usize, u64)>, u64),
    ) -> Option<()> {
        match &e.kind {
            CheckedKind::Unary {
                op: UnaryOp::Neg,
                arg,
                ..
            } if minus_ok => {
                out.0 = out.0.neg();
                pfactor(cx, arg, false, out)
            }
            CheckedKind::Number { .. } => {
                out.0 = &out.0 * &whole_lit(e)?;
                Some(())
            }
            CheckedKind::Local(_) => {
                out.1.push((cx.var(e)?, 1));
                out.2 += 1;
                Some(())
            }
            CheckedKind::Binary {
                op: BinaryOp::Pow,
                lhs,
                rhs,
                ..
            } => {
                let i = cx.var(lhs)?;
                let k = whole_lit(rhs)?.to_int()?.to_u64()?;
                out.2 += k;
                if k > 0 {
                    out.1.push((i, k));
                }
                Some(())
            }
            _ => None,
        }
    }

    fn pproduct(
        cx: &Cx<'_>,
        e: &CheckedExpr,
        out: &mut (Rat, Vec<(usize, u64)>, u64),
    ) -> Option<()> {
        match &e.kind {
            CheckedKind::Binary {
                op: BinaryOp::Mul,
                lhs,
                rhs,
                ..
            } => {
                pproduct(cx, lhs, out)?;
                pproduct(cx, rhs, out)
            }
            _ => pfactor(cx, e, true, out),
        }
    }

    fn psum(cx: &Cx<'_>, e: &CheckedExpr, sign: &Rat, out: &mut Pl) -> Option<()> {
        match &e.kind {
            CheckedKind::Binary {
                op: op @ (BinaryOp::Add | BinaryOp::Sub),
                lhs,
                rhs,
                ..
            } => {
                psum(cx, lhs, sign, out)?;
                let s2 = if *op == BinaryOp::Add {
                    sign.clone()
                } else {
                    sign.neg()
                };
                psum(cx, rhs, &s2, out)
            }
            _ => {
                let (e, minus) = match &e.kind {
                    CheckedKind::Unary {
                        op: UnaryOp::Neg,
                        arg,
                        ..
                    } => (&**arg, true),
                    _ => (e, false),
                };
                let mut t = (Rat::one(), Vec::new(), 0u64);
                pproduct(cx, e, &mut t)?;
                if minus {
                    t.0 = t.0.neg();
                }
                if t.2 >= 2 {
                    out.3 = true;
                }
                // Powers of one binder together.
                let mut powers: Vec<(usize, u64)> = Vec::new();
                for (i, k) in t.1 {
                    match powers.iter_mut().find(|(j, _)| *j == i) {
                        Some((_, m)) => *m += k,
                        None => powers.push((i, k)),
                    }
                }
                powers.sort_unstable();
                let coef = sign * &t.0;
                if powers.is_empty() {
                    out.0 = &out.0 + &coef;
                } else {
                    let entry = out.1.entry(powers).or_insert_with(Rat::zero);
                    *entry = &*entry + &coef;
                }
                Some(())
            }
        }
    }

    /// The polynomial of `e`, `sign` times, added to `out`; its binders
    /// must be whole.
    fn poly_of(cx: &Cx<'_>, e: &CheckedExpr, sign: &Rat, out: &mut Pl) -> Option<()> {
        psum(cx, e, sign, out)?;
        e.visit(&mut |x| {
            if let Some(i) = cx.var(x) {
                out.2.push(i);
            }
        });
        out.2.sort_unstable();
        out.2.dedup();
        if out.2.iter().any(|i| !cx.whole[*i]) {
            return None;
        }
        Some(())
    }

    fn terms_of(pl: &Pl) -> Vec<(Rat, Vec<(usize, u64)>)> {
        pl.1.iter()
            .filter(|(_, c)| !c.is_zero())
            .map(|(f, c)| (c.clone(), f.clone()))
            .collect()
    }

    fn prod_part(cx: &Cx<'_>, l: &CheckedExpr, op: CompareOp, r: &CheckedExpr) -> Option<P> {
        let mut pl: Pl = (Rat::zero(), Default::default(), Vec::new(), false);
        poly_of(cx, l, &Rat::one(), &mut pl)?;
        poly_of(cx, r, &Rat::one().neg(), &mut pl)?;
        let terms = terms_of(&pl);
        if !pl.3 || terms.is_empty() {
            return None;
        }
        Some(P::Prod {
            op,
            c: pl.0,
            terms,
            names: pl.2,
        })
    }

    fn classify(cx: &Cx<'_>, e: &CheckedExpr) -> Option<Vec<P>> {
        match &e.kind {
            CheckedKind::Call(call) => {
                let f = call.callee.function()?;
                let Callee::Library { overload: 0, .. } = call.callee else {
                    return None;
                };
                if f.name != "distinct" || call.args.is_empty() {
                    return None;
                }
                let mut xs = Vec::new();
                for a in &call.args {
                    let i = cx.var(&a.expr)?;
                    if xs.contains(&i) || formula_type(&a.expr.ty) {
                        return None;
                    }
                    xs.push(i);
                }
                Some(vec![P::Distinct(xs)])
            }
            CheckedKind::Chain { first, links } => {
                let mut out = Vec::new();
                let mut l: &CheckedExpr = first;
                for link in links {
                    out.push(one_comparison(cx, l, link.op, &link.rhs)?);
                    l = &link.rhs;
                }
                Some(out)
            }
            _ => None,
        }
    }

    type S = Vec<Option<Vec<Value>>>;

    fn single(s: &S, i: usize) -> Option<Value> {
        match &s[i] {
            Some(v) if v.len() == 1 => Some(v[0].clone()),
            _ => None,
        }
    }

    fn remove(s: &mut S, i: usize, v: &Value) -> bool {
        let set = s[i].as_mut().unwrap();
        let before = set.len();
        set.retain(|x| x != v);
        set.len() != before
    }

    fn num(v: &Value) -> Rat {
        match v {
            Value::Number(r) => r.clone(),
            _ => panic!("not a number"),
        }
    }

    fn apply(p: &P, s: &mut S, interp: &Interp<'_>) -> bool {
        let value = |v: &V| match v {
            V::Lit(x) => x.clone(),
            V::Name(slot) => interp.slot(*slot).unwrap().clone(),
        };
        match p {
            P::Distinct(xs) => {
                let mut ch = false;
                for &i in xs {
                    if let Some(v) = single(s, i) {
                        for &j in xs {
                            if j != i {
                                ch |= remove(s, j, &v);
                            }
                        }
                    }
                }
                ch
            }
            P::EqV(x, v) => {
                let v = value(v);
                let set = s[*x].as_mut().unwrap();
                let before = set.len();
                set.retain(|y| *y == v);
                set.len() != before
            }
            P::NeV(x, v) => remove(s, *x, &value(v)),
            P::EqB(x, y) => {
                let other = s[*y].clone().unwrap();
                let a = s[*x].as_mut().unwrap();
                let b1 = a.len();
                a.retain(|v| other.contains(v));
                let mut ch = a.len() != b1;
                let other = s[*x].clone().unwrap();
                let b = s[*y].as_mut().unwrap();
                let b2 = b.len();
                b.retain(|v| other.contains(v));
                ch |= b.len() != b2;
                ch
            }
            P::NeB(x, y) => {
                let mut ch = false;
                if let Some(v) = single(s, *y) {
                    ch |= remove(s, *x, &v);
                }
                if let Some(v) = single(s, *x) {
                    ch |= remove(s, *y, &v);
                }
                ch
            }
            P::Prod { .. } => unreachable!("kind 4 is applied by apply_prod"),
            P::Lin { op, c, a, .. } => {
                if a.iter()
                    .enumerate()
                    .any(|(i, ai)| !ai.is_zero() && s[i].as_ref().unwrap().is_empty())
                {
                    return false;
                }
                let mut lo = c.clone();
                let mut hi = c.clone();
                let mut least = vec![Rat::zero(); a.len()];
                let mut greatest = vec![Rat::zero(); a.len()];
                for (i, ai) in a.iter().enumerate() {
                    if ai.is_zero() {
                        continue;
                    }
                    let vals = s[i].as_ref().unwrap();
                    let min = vals.iter().map(num).min().unwrap();
                    let max = vals.iter().map(num).max().unwrap();
                    let (l, g) = if ai.is_negative() {
                        (ai * &max, ai * &min)
                    } else {
                        (ai * &min, ai * &max)
                    };
                    lo = &lo + &l;
                    hi = &hi + &g;
                    least[i] = l;
                    greatest[i] = g;
                }
                let mut ch = false;
                for (j, aj) in a.iter().enumerate() {
                    if aj.is_zero() {
                        continue;
                    }
                    let lo_r = &lo - &least[j];
                    let hi_r = &hi - &greatest[j];
                    let set = s[j].as_mut().unwrap();
                    let before = set.len();
                    set.retain(|v| {
                        let t = aj * &num(v);
                        match op {
                            CompareOp::Eq => hi_r.neg() <= t && t <= lo_r.neg(),
                            CompareOp::Lt => t < lo_r.neg(),
                            CompareOp::Le => t <= lo_r.neg(),
                            CompareOp::Gt => t > hi_r.neg(),
                            CompareOp::Ge => t >= hi_r.neg(),
                            CompareOp::Ne => true,
                        }
                    });
                    ch |= set.len() != before;
                }
                ch
            }
        }
    }

    fn rpow(x: &Rat, k: u64) -> Rat {
        (0..k).fold(Rat::one(), |a, _| &a * x)
    }

    fn rmin(xs: &[Rat]) -> Rat {
        xs.iter().min().unwrap().clone()
    }

    fn rmax(xs: &[Rat]) -> Rat {
        xs.iter().max().unwrap().clone()
    }

    /// The interval of `x^k` for `x` from `lo` to `hi`, as the guide says.
    fn power_interval(lo: &Rat, hi: &Rat, k: u64) -> (Rat, Rat) {
        if k % 2 == 1 || !lo.is_negative() {
            (rpow(lo, k), rpow(hi, k))
        } else if !(hi.signum() > 0) {
            (rpow(hi, k), rpow(lo, k))
        } else {
            let m = if lo.neg() > *hi { lo.neg() } else { hi.clone() };
            (Rat::zero(), rpow(&m, k))
        }
    }

    fn times(a: &(Rat, Rat), b: &(Rat, Rat)) -> (Rat, Rat) {
        let ps = [&a.0 * &b.0, &a.0 * &b.1, &a.1 * &b.0, &a.1 * &b.1];
        (rmin(&ps), rmax(&ps))
    }

    fn meets(op: CompareOp, lo: &Rat, hi: &Rat) -> bool {
        match op {
            CompareOp::Le => !(lo.signum() > 0),
            CompareOp::Lt => lo.is_negative(),
            CompareOp::Ge => !hi.is_negative(),
            CompareOp::Gt => hi.signum() > 0,
            CompareOp::Eq => !(lo.signum() > 0) && !hi.is_negative(),
            CompareOp::Ne => true,
        }
    }

    /// Kind 4 ("What kind 4 removes"), value by value.
    fn apply_prod(
        p: &P,
        s: &mut S,
        range: &[bool],
        _interp: &mut Interp<'_>,
    ) -> Result<bool, Stop> {
        let P::Prod { op, c, terms, .. } = p else {
            unreachable!()
        };
        let ends = |s: &S, i: usize| {
            let v = s[i].as_ref().unwrap();
            (
                v.iter().map(num).min().unwrap(),
                v.iter().map(num).max().unwrap(),
            )
        };
        for (_, fs) in terms {
            if fs.iter().any(|(i, _)| s[*i].as_ref().unwrap().is_empty()) {
                return Ok(false);
            }
        }
        let pw: Vec<Vec<(Rat, Rat)>> = terms
            .iter()
            .map(|(_, fs)| {
                fs.iter()
                    .map(|(i, k)| {
                        let (l, h) = ends(s, *i);
                        power_interval(&l, &h, *k)
                    })
                    .collect()
            })
            .collect();
        let iv: Vec<(Rat, Rat)> = terms
            .iter()
            .zip(&pw)
            .map(|((a, _), ps)| {
                let prod = ps
                    .iter()
                    .fold((Rat::one(), Rat::one()), |acc, x| times(&acc, x));
                times(&(a.clone(), a.clone()), &prod)
            })
            .collect();
        let lo = iv.iter().fold(c.clone(), |acc, x| &acc + &x.0);
        let hi = iv.iter().fold(c.clone(), |acc, x| &acc + &x.1);
        let mut held: Vec<usize> = terms
            .iter()
            .flat_map(|(_, fs)| fs.iter().map(|(i, _)| *i))
            .collect();
        held.sort_unstable();
        held.dedup();
        let mut ch = false;
        for j in held {
            let mut r1 = lo.clone();
            let mut r2 = hi.clone();
            let mut holding: Vec<(u64, (Rat, Rat))> = Vec::new();
            for (t, ((a, fs), ps)) in terms.iter().zip(&pw).enumerate() {
                let Some(at) = fs.iter().position(|(i, _)| *i == j) else {
                    continue;
                };
                r1 = &r1 - &iv[t].0;
                r2 = &r2 - &iv[t].1;
                let mut prod = (a.clone(), a.clone());
                for (n, x) in ps.iter().enumerate() {
                    if n != at {
                        prod = times(&prod, x);
                    }
                }
                holding.push((fs[at].1, prod));
            }
            let enclosure = |v: &Rat| {
                let mut l = r1.clone();
                let mut h = r2.clone();
                for (k, (p1, p2)) in &holding {
                    let w = rpow(v, *k);
                    let ps = [&w * p1, &w * p2];
                    l = &l + &rmin(&ps);
                    h = &h + &rmax(&ps);
                }
                meets(*op, &l, &h)
            };
            let set = s[j].as_mut().unwrap();
            let before = set.len();
            if holding.len() == 1 {
                let ok: Vec<bool> = set.iter().map(|v| enclosure(&num(v))).collect();
                if range[j] {
                    match (ok.iter().position(|b| *b), ok.iter().rposition(|b| *b)) {
                        (Some(f), Some(l)) => {
                            *set = set[f..=l].to_vec();
                        }
                        _ => set.clear(),
                    }
                } else {
                    let mut it = ok.iter();
                    set.retain(|_| *it.next().unwrap());
                }
            } else if set.len() == 1 && !enclosure(&num(&set[0])) {
                set.clear();
            }
            ch |= set.len() != before;
        }
        Ok(ch)
    }

    /// A solution's values given to the bound: one step, then the part
    /// `E <= best` (`>=` for highest) put last or replaced when `E` is
    /// better.
    fn take_bound(cx: &mut Cx<'_>, interp: &mut Interp<'_>, values: &[Rat]) -> Result<(), Stop> {
        let Some(b) = cx.bound.as_mut() else {
            return Ok(());
        };
        let _ = &interp;
        let mut e = b.c.clone();
        for (a, fs) in &b.terms {
            let mut t = a.clone();
            for (i, k) in fs {
                t = &t * &rpow(&values[*i], *k);
            }
            e = &e + &t;
        }
        let better = match &b.best {
            None => true,
            Some(x) => {
                if b.lowest {
                    e < *x
                } else {
                    e > *x
                }
            }
        };
        if !better {
            return Ok(());
        }
        let op = if b.lowest {
            CompareOp::Le
        } else {
            CompareOp::Ge
        };
        let c = &b.c - &e;
        let linear = b.terms.iter().all(|(_, fs)| fs.len() == 1 && fs[0].1 == 1);
        let part = if linear {
            let mut a = vec![Rat::zero(); cx.slots.len()];
            for (k, fs) in &b.terms {
                a[fs[0].0] = k.clone();
            }
            P::Lin {
                op,
                c,
                a,
                names: b.names.clone(),
            }
        } else {
            P::Prod {
                op,
                c,
                terms: b.terms.clone(),
                names: b.names.clone(),
            }
        };
        b.best = Some(e);
        b.pending = true;
        let k = match b.at {
            Some(k) => {
                cx.parts[k] = part;
                k
            }
            None => {
                b.at = Some(cx.parts.len());
                cx.parts.push(part);
                cx.parts.len() - 1
            }
        };
        cx.memo.borrow_mut().remove(&k);
        Ok(())
    }

    /// Whether `e` can only give a value: the guide's list for the bound.
    fn plain_expr(e: &CheckedExpr, slots: &[Slot], interp: &Interp<'_>) -> bool {
        let mut ok = true;
        e.visit(&mut |x| {
            let fine = match &x.kind {
                CheckedKind::Local(s) => {
                    slots.contains(s) || interp.slot_evidence(*s) == Evidence::computed()
                }
                CheckedKind::Call(call) => match call.callee {
                    Callee::Library { .. } => {
                        let f = call.callee.function().unwrap();
                        f.name != "today" && f.name != "now"
                    }
                    _ => false,
                },
                CheckedKind::Number { .. }
                | CheckedKind::Text(_)
                | CheckedKind::Bool(_)
                | CheckedKind::Quantity { .. }
                | CheckedKind::NamedValue { .. }
                | CheckedKind::Field { .. }
                | CheckedKind::Unary { .. }
                | CheckedKind::Binary { .. }
                | CheckedKind::Chain { .. }
                | CheckedKind::Contains { .. }
                | CheckedKind::List(_)
                | CheckedKind::Record(_)
                | CheckedKind::Map(_)
                | CheckedKind::Range { .. }
                | CheckedKind::If { .. } => true,
                _ => false,
            };
            ok = ok && fine;
        });
        ok
    }

    /// One application of any part.
    fn apply_any(cx: &Cx<'_>, p: &P, s: &mut S, interp: &mut Interp<'_>) -> Result<bool, Stop> {
        match p {
            P::Prod { .. } => apply_prod(p, s, &cx.range, interp),
            _ => Ok(apply(p, s, interp)),
        }
    }

    /// Whether part `k` is remembered: kind 4 or the bound.
    fn tracked(cx: &Cx<'_>, k: usize) -> bool {
        matches!(cx.parts[k], P::Prod { .. }) || cx.bound.as_ref().and_then(|b| b.at) == Some(k)
    }

    /// The second stage: the bound and kind 4.
    fn second(cx: &Cx<'_>, k: usize, _s: &S) -> bool {
        cx.bound.as_ref().and_then(|b| b.at) == Some(k) || matches!(cx.parts[k], P::Prod { .. })
    }

    fn snapshot(cx: &Cx<'_>, k: usize, s: &S) -> Vec<Vec<Value>> {
        cx.parts[k]
            .names()
            .iter()
            .map(|i| s[*i].clone().unwrap())
            .collect()
    }

    /// Last applied to these very sets, and removed nothing.
    fn quiet(cx: &Cx<'_>, k: usize, s: &S) -> bool {
        tracked(cx, k)
            && cx
                .memo
                .borrow()
                .get(&k)
                .is_some_and(|(snap, removed)| !removed && *snap == snapshot(cx, k, s))
    }

    /// One application of part `k`, remembered when tracked.
    fn apply_k(cx: &Cx<'_>, k: usize, s: &mut S, interp: &mut Interp<'_>) -> Result<bool, Stop> {
        interp.charge(1)?;
        let snap = snapshot(cx, k, s);
        let ch = apply_any(cx, &cx.parts[k], s, interp)?;
        if tracked(cx, k) {
            cx.memo.borrow_mut().insert(k, (snap, ch));
        }
        Ok(ch)
    }

    fn second_stage(cx: &Cx<'_>, interp: &mut Interp<'_>, s: &mut S) -> Result<bool, Stop> {
        if cx.all {
            return Ok(true);
        }
        let mut removed = false;
        for k in 0..cx.parts.len() {
            let names = cx.parts[k].names();
            if names.iter().any(|i| s[*i].is_none()) {
                continue;
            }
            if !second(cx, k, s) || quiet(cx, k, s) {
                continue;
            }
            removed |= apply_k(cx, k, s, interp)?;
            if names.iter().any(|i| s[*i].as_ref().unwrap().is_empty()) {
                return Ok(false);
            }
        }
        if removed {
            return fixed_point_all(cx, interp, s, true);
        }
        Ok(true)
    }

    /// The first run at `level`: everything when nothing is tested there.
    fn fixed_point(
        cx: &Cx<'_>,
        interp: &mut Interp<'_>,
        s: &mut S,
        level: usize,
    ) -> Result<bool, Stop> {
        fixed_point_all(cx, interp, s, cx.tests[level].is_empty())
    }

    fn fixed_point_all(
        cx: &Cx<'_>,
        interp: &mut Interp<'_>,
        s: &mut S,
        all: bool,
    ) -> Result<bool, Stop> {
        if cx.all {
            return Ok(true);
        }
        loop {
            let mut changed = false;
            let order: Vec<usize> = (0..cx.parts.len())
                .filter(|k| !tracked(cx, *k))
                .chain((0..cx.parts.len()).filter(|k| tracked(cx, *k)))
                .collect();
            for k in order {
                let p = &cx.parts[k];
                let names = p.names();
                if names.iter().any(|i| s[*i].is_none()) {
                    continue;
                }
                if (!all && second(cx, k, s)) || quiet(cx, k, s) {
                    continue;
                }
                if cx.at_last.get() && cx.bound.as_ref().and_then(|b| b.at) == Some(k) {
                    continue;
                }
                changed |= apply_k(cx, k, s, interp)?;
                if names.iter().any(|i| s[*i].as_ref().unwrap().is_empty()) {
                    return Ok(false);
                }
            }
            if !changed {
                return Ok(s.iter().flatten().all(|v| !v.is_empty()));
            }
        }
    }

    fn sorted(items: &Items) -> Vec<Value> {
        let mut v: Vec<Value> = items.values().collect();
        v.sort();
        v.dedup();
        v
    }

    struct W<'a, 'e> {
        kind: Quantifier,
        cx: Cx<'e>,
        binders: &'a [Binder],
        body: Option<&'e CheckedExpr>,
        vars: Vec<Var>,
        dependent: Vec<bool>,
        fixed: Vec<Option<Rc<Items>>>,
        ev: Evidence,
        current: Vec<Value>,
        found: Vec<Vec<Value>>,
        count: u64,
        witness: Option<Vec<(Ident, Value)>>,
    }

    impl W<'_, '_> {
        /// The tested parts at `level` in written order, with each part of
        /// kind 4 whose binders are all bound there at its written place.
        fn tests(
            &mut self,
            interp: &mut Interp<'_>,
            level: usize,
            s: &mut S,
        ) -> Result<bool, Stop> {
            for item in self.cx.order[level].clone() {
                match item {
                    Item::Test(p) => {
                        let (b, e) = interp.truth_of(p)?;
                        self.ev.combine(&e);
                        if !b {
                            return Ok(false);
                        }
                    }
                    Item::Check(k) => {
                        if quiet(&self.cx, k, s) {
                            continue;
                        }
                        apply_k(&self.cx, k, s, interp)?;
                        if self.cx.parts[k]
                            .names()
                            .iter()
                            .any(|i| s[*i].as_ref().unwrap().is_empty())
                        {
                            return Ok(false);
                        }
                    }
                }
            }
            Ok(true)
        }

        fn case(&self) -> Vec<(Ident, Value)> {
            self.vars
                .iter()
                .zip(&self.current)
                .map(|(v, x)| (v.name.clone(), x.clone()))
                .collect()
        }

        /// The walk from binder `i`; true when `all` or `some` is decided.
        fn go(
            &mut self,
            interp: &mut Interp<'_>,
            i: usize,
            mut s: S,
            items: Option<Rc<Items>>,
        ) -> Result<bool, Stop> {
            let n = self.vars.len();
            if i == n {
                match self.kind {
                    Quantifier::Find => {
                        let values: Vec<Rat> = self
                            .current
                            .iter()
                            .map(|v| match v {
                                Value::Number(r) => r.clone(),
                                _ => Rat::zero(),
                            })
                            .collect();
                        take_bound(&mut self.cx, interp, &values)?;
                        let rec = Value::record(self.case());
                        interp.charge_value(&rec)?;
                        self.found.push(self.current.clone());
                        return Ok(false);
                    }
                    Quantifier::Count => {
                        self.count += 1;
                        return Ok(false);
                    }
                    Quantifier::Some => {
                        self.witness = Some(self.case());
                        return Ok(true);
                    }
                    Quantifier::All => {
                        let body = self.body.expect("an all has a condition");
                        let (b, e) = interp.truth_of(body)?;
                        self.ev.combine(&e);
                        if !b {
                            self.witness = Some(self.case());
                        }
                        return Ok(!b);
                    }
                }
            }
            let g = self.vars[i].group;
            let first_of_group = i == 0 || self.vars[i - 1].group != g;
            let items = if first_of_group {
                match &self.fixed[g] {
                    Some(it) => it.clone(),
                    None => {
                        let (it, e) = interp.domain(&self.binders[g].domain)?;
                        self.ev.combine(&e);
                        let set = sorted(&it);
                        for (j, v) in self.vars.iter().enumerate() {
                            if v.group == g {
                                s[j] = Some(set.clone());
                                self.cx.range[j] = matches!(it, Items::Range(..));
                            }
                        }
                        Rc::new(it)
                    }
                }
            } else {
                items.unwrap()
            };
            let all: Vec<Value> = items.values().collect();
            for v in all {
                if !s[i].as_ref().unwrap().contains(&v) {
                    continue;
                }
                interp.bump_progress();
                interp.charge_item(&items, &v)?;
                interp.charge_case()?;
                interp.set_slot(self.vars[i].slot, v.clone())?;
                self.current[i] = v.clone();
                let mut child = s.clone();
                child[i] = Some(vec![v]);
                self.cx.at_last.set(i + 1 == n);
                if !fixed_point(&self.cx, interp, &mut child, i + 1)? {
                    continue;
                }
                if !self.tests(interp, i + 1, &mut child)? {
                    continue;
                }
                if i + 1 < n
                    && !self.cx.tests[i + 1].is_empty()
                    && !second_stage(&self.cx, interp, &mut child)?
                {
                    continue;
                }
                if self.go(interp, i + 1, child, Some(items.clone()))? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    }

    // -- Fewest values first, as plainly ------------------------------------------

    /// Whether the walk gives values fewest first (section 6.7).
    fn fewest_applies(cx: &Cx<'_>, binders: &[Binder], fixed: &[Option<Rc<Items>>]) -> bool {
        let n = cx.slots.len();
        !cx.all
            && n >= 2
            && !cx.parts.is_empty()
            && cx.tests.iter().all(|t| t.is_empty())
            && cx.parts.iter().all(|p| {
                !matches!(
                    p,
                    P::EqV(_, V::Name(_)) | P::NeV(_, V::Name(_)) | P::Prod { .. }
                )
            })
            && binders.iter().zip(fixed).all(|(b, f)| {
                let whole = matches!(b.item, Type::Nat | Type::Int);
                let named = matches!(b.item, Type::Named(_));
                match f.as_deref() {
                    Some(Items::Range(..)) => true,
                    Some(Items::List(_) | Items::Set(_)) => whole || named,
                    Some(Items::Values(_)) => named,
                    _ => false,
                }
            })
    }

    /// Narrowing to its fixed point, applying in each pass, in written order,
    /// only the parts marked dirty: at first those in `dirty`, then those
    /// naming a binder that lost a value.
    fn propagate(
        cx: &Cx<'_>,
        interp: &mut Interp<'_>,
        s: &mut S,
        mut dirty: Vec<bool>,
    ) -> Result<bool, Stop> {
        while dirty.iter().any(|d| *d) {
            for k in 0..cx.parts.len() {
                if !dirty[k] {
                    continue;
                }
                dirty[k] = false;
                let p = &cx.parts[k];
                let names = p.names();
                let before: Vec<Vec<Value>> =
                    names.iter().map(|i| s[*i].clone().unwrap()).collect();
                interp.charge(1)?;
                apply_any(cx, p, s, interp)?;
                for (i, b) in names.iter().zip(before) {
                    if s[*i].as_ref().unwrap() == &b {
                        continue;
                    }
                    if s[*i].as_ref().unwrap().is_empty() {
                        return Ok(false);
                    }
                    for (w, q) in cx.parts.iter().enumerate() {
                        if q.names().contains(i) {
                            dirty[w] = true;
                        }
                    }
                }
            }
        }
        Ok(s.iter().flatten().all(|v| !v.is_empty()))
    }

    /// Whether the sets still allow a case earlier, in written order, than
    /// the one at positions `best`.
    fn could_beat(s: &S, doms: &[Vec<Value>], best: &[usize]) -> bool {
        for i in 0..best.len() {
            let least = s[i]
                .as_ref()
                .unwrap()
                .iter()
                .filter_map(|v| doms[i].iter().position(|x| x == v))
                .min();
            match least {
                None => return false,
                Some(l) if l < best[i] => return true,
                Some(l) if l > best[i] => return false,
                _ => {}
            }
        }
        false
    }

    struct Fewest {
        doms: Vec<Vec<Value>>,
        items: Vec<Rc<Items>>,
        found: Vec<(Vec<usize>, Vec<Value>)>,
        best: Option<(Vec<usize>, Vec<Value>)>,
    }

    impl W<'_, '_> {
        fn fewest_go(
            &mut self,
            interp: &mut Interp<'_>,
            f: &mut Fewest,
            s: S,
            assigned: &mut Vec<bool>,
        ) -> Result<(), Stop> {
            let n = self.vars.len();
            let mut pick: Option<usize> = None;
            for i in 0..n {
                if !assigned[i]
                    && pick
                        .is_none_or(|p| s[i].as_ref().unwrap().len() < s[p].as_ref().unwrap().len())
                {
                    pick = Some(i);
                }
            }
            let Some(i) = pick else {
                // A complete case.
                let positions: Vec<Vec<usize>> = (0..n)
                    .map(|j| {
                        let v = &s[j].as_ref().unwrap()[0];
                        (0..f.doms[j].len())
                            .filter(|p| f.doms[j][*p] == *v)
                            .collect()
                    })
                    .collect();
                match self.kind {
                    Quantifier::Count => {
                        self.count += positions.iter().map(|p| p.len() as u64).product::<u64>();
                    }
                    Quantifier::Some => {
                        let first: Vec<usize> = positions.iter().map(|p| p[0]).collect();
                        let own = first
                            .iter()
                            .enumerate()
                            .map(|(j, p)| f.doms[j][*p].clone())
                            .collect();
                        f.best = Some((first, own));
                    }
                    _ => {
                        if self.cx.bound.is_some() {
                            let values: Vec<Rat> = (0..n)
                                .map(|j| match &s[j].as_ref().unwrap()[0] {
                                    Value::Number(r) => r.clone(),
                                    _ => Rat::zero(),
                                })
                                .collect();
                            take_bound(&mut self.cx, interp, &values)?;
                        }
                        let mut all: Vec<Vec<usize>> = vec![vec![]];
                        for ps in &positions {
                            all = all
                                .iter()
                                .flat_map(|pre| {
                                    ps.iter().map(move |p| {
                                        let mut x = pre.clone();
                                        x.push(*p);
                                        x
                                    })
                                })
                                .collect();
                        }
                        for k in all {
                            let own: Vec<Value> = k
                                .iter()
                                .enumerate()
                                .map(|(j, p)| f.doms[j][*p].clone())
                                .collect();
                            let rec = Value::record(
                                self.vars
                                    .iter()
                                    .zip(&own)
                                    .map(|(v, x)| (v.name.clone(), x.clone()))
                                    .collect(),
                            );
                            interp.charge_value(&rec)?;
                            f.found.push((k, own));
                        }
                    }
                }
                return Ok(());
            };
            assigned[i] = true;
            let single = s[i].as_ref().unwrap().len() == 1;
            for v in s[i].clone().unwrap() {
                let mut child = s.clone();
                child[i] = Some(vec![v.clone()]);
                if let Some((b, _)) = &f.best
                    && !could_beat(&child, &f.doms, b)
                {
                    continue;
                }
                interp.bump_progress();
                interp.charge_item(&f.items[i], &v)?;
                interp.charge_case()?;
                let mut dirty: Vec<bool> = self
                    .cx
                    .parts
                    .iter()
                    .map(|p| !single && p.names().contains(&i))
                    .collect();
                if let Some(b) = self.cx.bound.as_mut()
                    && b.pending
                {
                    b.pending = false;
                    if let Some(k) = b.at {
                        dirty[k] = true;
                    }
                }
                if !propagate(&self.cx, interp, &mut child, dirty)? {
                    continue;
                }
                if let Some((b, _)) = &f.best
                    && !could_beat(&child, &f.doms, b)
                {
                    continue;
                }
                self.fewest_go(interp, f, child, assigned)?;
            }
            assigned[i] = false;
            Ok(())
        }

        fn fewest(&mut self, interp: &mut Interp<'_>, mut s: S) -> Result<(), Stop> {
            let n = self.vars.len();
            let items: Vec<Rc<Items>> = self
                .vars
                .iter()
                .map(|v| self.fixed[v.group].clone().unwrap())
                .collect();
            let doms = items.iter().map(|it| it.values().collect()).collect();
            let all = vec![true; self.cx.parts.len()];
            if !propagate(&self.cx, interp, &mut s, all)? {
                return Ok(());
            }
            let mut f = Fewest {
                doms,
                items,
                found: Vec::new(),
                best: None,
            };
            self.fewest_go(interp, &mut f, s, &mut vec![false; n])?;
            f.found.sort_by(|a, b| a.0.cmp(&b.0));
            self.found = f.found.into_iter().map(|(_, own)| own).collect();
            if let Some((_, own)) = f.best {
                self.witness = Some(
                    self.vars
                        .iter()
                        .zip(own)
                        .map(|(v, x)| (v.name.clone(), x))
                        .collect(),
                );
            }
            Ok(())
        }
    }

    pub(super) fn quantified(
        interp: &mut Interp<'_>,
        expr: &CheckedExpr,
    ) -> Result<Quantified, Stop> {
        let CheckedKind::Quantified {
            kind,
            binders,
            body,
            best,
        } = &expr.kind
        else {
            panic!("not a quantified form");
        };
        let form = interp.next_form_id();
        let mut ev = Evidence::computed();
        let dependent = dependent_groups(binders);
        let mut fixed = Vec::new();
        for (b, d) in binders.iter().zip(&dependent) {
            if *d {
                fixed.push(None);
            } else {
                let (it, e) = interp.domain(&b.domain)?;
                ev.combine(&e);
                fixed.push(Some(Rc::new(it)));
            }
        }
        let vars = vars_of(binders);
        let n = vars.len();
        let mut cx = Cx {
            all: *kind == Quantifier::All,
            slots: vars.iter().map(|v| v.slot).collect(),
            whole: vars
                .iter()
                .map(|v| matches!(binders[v.group].item, Type::Nat | Type::Int))
                .collect(),
            parts: Vec::new(),
            tests: vec![Vec::new(); n + 1],
            range: vars
                .iter()
                .map(|v| matches!(fixed[v.group].as_deref(), Some(Items::Range(..))))
                .collect(),
            bound: None,
            memo: Default::default(),
            at_last: Default::default(),
            order: vec![Vec::new(); n + 1],
        };
        if *kind != Quantifier::All {
            let mut parts = Vec::new();
            if let Some(body) = body {
                split_and(body, &mut parts);
            }
            for p in parts {
                match classify(&cx, p) {
                    Some(ps) => {
                        for part in ps {
                            if matches!(part, P::Prod { .. }) {
                                let level = part.names().iter().max().map_or(0, |i| i + 1);
                                cx.order[level].push(Item::Check(cx.parts.len()));
                            }
                            cx.parts.push(part);
                        }
                    }
                    None => {
                        let mut slots = std::collections::BTreeSet::new();
                        p.slots_read(&mut slots);
                        let level = (0..n)
                            .filter(|i| slots.contains(&cx.slots[*i]))
                            .map(|i| i + 1)
                            .max()
                            .unwrap_or(0);
                        cx.tests[level].push(p);
                        cx.order[level].push(Item::Test(p));
                    }
                }
            }
        }
        // The bound of `lowest` and `highest` (section 6.7, "The bound").
        if let Some((which, e)) = best {
            let mut pl: Pl = (Rat::zero(), Default::default(), Vec::new(), false);
            let shaped = poly_of(&cx, e, &Rat::one(), &mut pl).is_some();
            let terms = terms_of(&pl);
            let plain_tests = cx
                .tests
                .iter()
                .flatten()
                .all(|t| plain_expr(t, &cx.slots, interp));
            let plain_domains = binders.iter().zip(&dependent).all(|(b, d)| {
                !*d || b
                    .domain
                    .expr()
                    .is_some_and(|x| plain_expr(x, &cx.slots, interp))
            });
            let ready = pl.2.iter().all(|i| {
                cx.parts.iter().any(|p| p.names().contains(i)) || fixed[vars[*i].group].is_some()
            });
            if shaped && !terms.is_empty() && plain_tests && plain_domains && ready {
                cx.bound = Some(SlowBound {
                    c: pl.0,
                    terms,
                    names: pl.2,
                    lowest: *which == Best::Lowest,
                    best: None,
                    at: None,
                    pending: false,
                });
            }
        }
        let mut cases = Nat::one();
        for (b, f) in binders.iter().zip(&fixed) {
            if let Some(it) = f {
                for _ in &b.names {
                    cases = &cases * &it.len();
                }
            }
        }
        let early = cx.tests[..n].iter().any(|t| !t.is_empty());
        if *kind == Quantifier::All || (cx.parts.is_empty() && !early) {
            let remaining = interp.budget().steps_remaining();
            if cases > Nat::from_u64(remaining) {
                return Err(too_many_cases(expr, &cases, remaining));
            }
        }
        if *kind != Quantifier::Count {
            ev.combine(&Evidence::exhaustive_cases(form, cases));
        }
        interp.push_progress(Progress::Cases {
            form: case_form(*kind),
            tried: 0,
        });
        let mut s: S = vars
            .iter()
            .map(|v| fixed[v.group].as_ref().map(|it| sorted(it)))
            .collect();
        let mut w = W {
            kind: *kind,
            cx,
            binders,
            body: body.as_deref(),
            current: vec![Value::Bool(false); n],
            vars,
            dependent,
            fixed,
            ev,
            found: Vec::new(),
            count: 0,
            witness: None,
        };
        let _ = &w.dependent;
        if fewest_applies(&w.cx, binders, &w.fixed) {
            w.fewest(interp, s)?;
        } else if fixed_point(&w.cx, interp, &mut s, 0)?
            && w.tests(interp, 0, &mut s)?
            && (n == 0 || w.cx.tests[0].is_empty() || second_stage(&w.cx, interp, &mut s)?)
        {
            w.go(interp, 0, s, None)?;
        }
        let value = match kind {
            Quantifier::Count => Value::Number(Rat::from_u64(w.count)),
            Quantifier::All => Value::Bool(w.witness.is_none()),
            Quantifier::Some => Value::Bool(w.witness.is_some()),
            Quantifier::Find => {
                let mut keep: Vec<usize> = (0..w.found.len()).collect();
                if let Some((which, e)) = best {
                    let mut vals = Vec::new();
                    for sol in &w.found {
                        for (v, x) in w.vars.iter().zip(sol) {
                            interp.set_slot(v.slot, x.clone())?;
                        }
                        let (x, xe) = interp.eval_expr(e)?;
                        w.ev.combine(&xe);
                        vals.push(x);
                    }
                    let target = match which {
                        Best::Lowest => vals.iter().min().cloned(),
                        Best::Highest => vals.iter().max().cloned(),
                    };
                    keep.retain(|k| Some(&vals[*k]) == target.as_ref());
                }
                Value::list(
                    keep.iter()
                        .map(|k| {
                            Value::record(
                                w.vars
                                    .iter()
                                    .zip(&w.found[*k])
                                    .map(|(v, x)| (v.name.clone(), x.clone()))
                                    .collect(),
                            )
                        })
                        .collect(),
                )
            }
        };
        interp.pop_progress();
        Ok(Quantified {
            value,
            evidence: w.ev,
            witness: w.witness,
        })
    }
}

// -- The reference enumerator ---------------------------------------------------------

/// What a part gave at one complete case.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Outcome {
    True,
    False,
    Error(String),
}

/// A prefix reached by the reference: the binders bound so far, and each
/// tested part that becomes ready there with its outcome.
type Prefix = (Vec<Value>, Vec<(usize, Outcome)>);

/// The record of one `find`, `count` or `some` under the reference.
#[derive(Clone, Debug)]
struct RefRecord {
    kind: Quantifier,
    /// Per part, in written order: whether it narrows, and its level.
    parts: Vec<(bool, usize)>,
    /// Every complete case in order: the binders' values and each part's
    /// outcome.
    cases: Vec<(Vec<Value>, Vec<Outcome>)>,
    /// Errors raised computing a dependent domain.
    domain_errors: Vec<String>,
    /// Every prefix reached (the binders bound so far), with the outcome of
    /// each tested part that becomes ready there.
    prefixes: Vec<Prefix>,
    /// `find … lowest` or `highest`: the expression's value at each
    /// solution, in order.
    best: Option<(Best, Vec<Value>)>,
}

mod reference {
    use super::*;

    struct R<'a, 'e> {
        binders: &'a [Binder],
        vars: Vec<Var>,
        fixed: Vec<Option<Rc<Items>>>,
        parts: Vec<&'e CheckedExpr>,
        body: Option<&'e CheckedExpr>,
        all: bool,
        current: Vec<Value>,
        record: RefRecord,
        ev: Evidence,
        witness: Option<Vec<(Ident, Value)>>,
    }

    fn message(s: &Stop) -> String {
        match s {
            Stop::Error(d) => format!("{} @ {:?}", d.message, d.span),
            Stop::Budget(b, _) => format!("budget {b:?}"),
        }
    }

    impl R<'_, '_> {
        fn go(
            &mut self,
            interp: &mut Interp<'_>,
            i: usize,
            items: Option<Rc<Items>>,
        ) -> Result<bool, Stop> {
            let n = self.vars.len();
            if !self.all {
                // The tested parts that become ready at this prefix.
                let mut outs = Vec::new();
                for (j, p) in self.parts.clone().into_iter().enumerate() {
                    if self.record.parts[j] != (false, i) {
                        continue;
                    }
                    let depth = interp.progress_depth();
                    outs.push((
                        j,
                        match interp.truth_of(p) {
                            Ok((true, _)) => Outcome::True,
                            Ok((false, _)) => Outcome::False,
                            Err(s) => {
                                interp.truncate_progress(depth);
                                Outcome::Error(message(&s))
                            }
                        },
                    ));
                }
                self.record
                    .prefixes
                    .push((self.current[..i].to_vec(), outs));
            }
            if i == n {
                if self.all {
                    let body = self.body.expect("an all has a condition");
                    let (b, e) = interp.truth_of(body)?;
                    self.ev.combine(&e);
                    if !b {
                        self.witness = Some(
                            self.vars
                                .iter()
                                .zip(&self.current)
                                .map(|(v, x)| (v.name.clone(), x.clone()))
                                .collect(),
                        );
                        return Ok(true);
                    }
                    return Ok(false);
                }
                let mut outcomes = Vec::new();
                for p in self.parts.clone() {
                    let depth = interp.progress_depth();
                    outcomes.push(match interp.truth_of(p) {
                        Ok((true, _)) => Outcome::True,
                        Ok((false, _)) => Outcome::False,
                        Err(s) => {
                            interp.truncate_progress(depth);
                            Outcome::Error(message(&s))
                        }
                    });
                }
                self.record.cases.push((self.current.clone(), outcomes));
                return Ok(false);
            }
            let g = self.vars[i].group;
            let first = i == 0 || self.vars[i - 1].group != g;
            let items = if first {
                match &self.fixed[g] {
                    Some(it) => it.clone(),
                    None => match interp.domain(&self.binders[g].domain) {
                        Ok((it, e)) => {
                            self.ev.combine(&e);
                            Rc::new(it)
                        }
                        Err(s) if self.all => return Err(s),
                        Err(s) => {
                            self.record.domain_errors.push(message(&s));
                            return Ok(false);
                        }
                    },
                }
            } else {
                items.unwrap()
            };
            let values: Vec<Value> = items.values().collect();
            for v in values {
                if self.all {
                    // `all` is compared with the real walk in full, steps
                    // included, so it charges as the walk does.
                    interp.bump_progress();
                    interp.charge_item(&items, &v)?;
                    interp.charge_case()?;
                }
                interp.set_slot(self.vars[i].slot, v.clone())?;
                self.current[i] = v;
                if self.go(interp, i + 1, Some(items.clone()))? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    }

    pub(super) fn quantified(
        interp: &mut Interp<'_>,
        expr: &CheckedExpr,
    ) -> Result<Quantified, Stop> {
        let CheckedKind::Quantified {
            kind,
            binders,
            body,
            best,
        } = &expr.kind
        else {
            panic!("not a quantified form");
        };
        let form = interp.next_form_id();
        let mut ev = Evidence::computed();
        let dependent = dependent_groups(binders);
        let mut fixed = Vec::new();
        for (b, d) in binders.iter().zip(&dependent) {
            if *d {
                fixed.push(None);
            } else {
                let (it, e) = interp.domain(&b.domain)?;
                ev.combine(&e);
                fixed.push(Some(Rc::new(it)));
            }
        }
        let vars = vars_of(binders);
        let n = vars.len();
        let all = *kind == Quantifier::All;
        let cases = case_count(binders, &fixed);
        if all {
            let remaining = interp.budget().steps_remaining();
            if cases > Nat::from_u64(remaining) {
                return Err(too_many_cases(expr, &cases, remaining));
            }
        }
        if *kind != Quantifier::Count {
            ev.combine(&Evidence::exhaustive_cases(form, cases));
        }
        let mut parts = Vec::new();
        if let Some(body) = body {
            split_and(body, &mut parts);
        }
        let infos = binder_infos(binders, &vars);
        let part_info = parts
            .iter()
            .map(|p| {
                let narrows = classify(p, &infos).is_some();
                let level = infos.read_by(p).iter().next_back().map_or(0, |i| i + 1);
                (narrows, level)
            })
            .collect();
        interp.push_progress(Progress::Cases {
            form: case_form(*kind),
            tried: 0,
        });
        let mut r = R {
            binders,
            vars,
            fixed,
            parts,
            body: body.as_deref(),
            all,
            current: vec![Value::Bool(false); n],
            record: RefRecord {
                kind: *kind,
                parts: part_info,
                cases: Vec::new(),
                domain_errors: Vec::new(),
                prefixes: Vec::new(),
                best: None,
            },
            ev,
            witness: None,
        };
        // The reference's progress counts complete cases only; it is never
        // compared.
        r.go(interp, 0, None)?;
        interp.pop_progress();
        if all {
            return Ok(Quantified {
                value: Value::Bool(r.witness.is_none()),
                evidence: r.ev,
                witness: r.witness,
            });
        }
        if let Some((which, e)) = best {
            let mut values = Vec::new();
            for (case, o) in &r.record.cases {
                if o.iter().all(|x| *x == Outcome::True) {
                    for (v, x) in r.vars.iter().zip(case) {
                        interp.set_slot(v.slot, x.clone())?;
                    }
                    values.push(interp.eval_expr(e)?.0);
                }
            }
            r.record.best = Some((*which, values));
        }
        RECORD.with(|rec| rec.borrow_mut().push(r.record.clone()));
        let value = match kind {
            Quantifier::Count => Value::int(0),
            Quantifier::Find => Value::list(Vec::new()),
            _ => Value::Bool(false),
        };
        Ok(Quantified {
            value,
            evidence: r.ev,
            witness: None,
        })
    }
}

/// Checks the real result of a one-form program against the reference's
/// record (guide 9.2: "narrowing gives the same solutions in the same order
/// as plain enumeration of every case"; 6.7: "a condition that would stop
/// with an error in a case that narrowing ruled out does not stop the
/// program").
///
/// - The solutions are the cases where every part holds, in order.
/// - A narrowing part never raises an error, and a case where every
///   narrowing part holds is never ruled out by narrowing. So a case (before
///   the first solution, for `some`) where every part holds or raises an
///   error, and one raises, cannot be passed over: the real walk must stop
///   with an error.
/// - When the real walk stops with an error, that error must be raised by
///   some tested part at some case (before the first solution, for `some`)
///   where every tested part that comes before it in the walk's order (by
///   level, then written order) holds; or by a dependent domain.
fn judge(rec: &RefRecord, real: &RunResult, src: &str) -> Result<(), String> {
    let mut solutions: Vec<&Vec<Value>> = rec
        .cases
        .iter()
        .filter(|(_, o)| o.iter().all(|x| *x == Outcome::True))
        .map(|(v, _)| v)
        .collect();
    if let Some((which, values)) = &rec.best {
        let target = match which {
            Best::Lowest => values.iter().min(),
            Best::Highest => values.iter().max(),
        };
        let mut k = 0;
        solutions.retain(|_| {
            k += 1;
            values.get(k - 1) == target
        });
    }
    let first_solution = rec
        .cases
        .iter()
        .position(|(_, o)| o.iter().all(|x| *x == Outcome::True));
    let considered = match (rec.kind, first_solution) {
        (Quantifier::Some, Some(k)) => &rec.cases[..k],
        _ => &rec.cases[..],
    };
    // Walk order of the tested parts.
    let mut order: Vec<usize> = (0..rec.parts.len()).filter(|i| !rec.parts[*i].0).collect();
    order.sort_by_key(|i| (rec.parts[*i].1, *i));
    match &real.error {
        None => {
            for (values, o) in considered {
                let unavoidable = o.iter().all(|x| *x != Outcome::False)
                    && o.iter().any(|x| matches!(x, Outcome::Error(_)));
                if unavoidable {
                    return Err(format!(
                        "case {values:?} raises an error that nothing rules out, \
                         but the walk ended normally:\n{src}"
                    ));
                }
            }
            let answer = real.answer.clone().ok_or("no answer")?;
            match rec.kind {
                Quantifier::Find => {
                    let Value::List(items) = &answer else {
                        return Err("find gave no list".into());
                    };
                    let got: Vec<Vec<Value>> = items
                        .iter()
                        .map(|r| match r {
                            Value::Record(r) => r.fields().iter().map(|(_, v)| v.clone()).collect(),
                            _ => Vec::new(),
                        })
                        .collect();
                    let want: Vec<Vec<Value>> = solutions.iter().map(|v| (*v).clone()).collect();
                    if got != want {
                        return Err(format!("solutions {got:?}, reference {want:?}:\n{src}"));
                    }
                }
                Quantifier::Count => {
                    let want = Value::int(solutions.len() as i64);
                    if answer != want {
                        return Err(format!("count {answer:?}, reference {want:?}:\n{src}"));
                    }
                }
                Quantifier::Some => {
                    let want = Value::Bool(!solutions.is_empty());
                    if answer != want {
                        return Err(format!("some {answer:?}, reference {want:?}:\n{src}"));
                    }
                }
                Quantifier::All => unreachable!(),
            }
            Ok(())
        }
        Some(d) => {
            let msg = format!("{} @ {:?}", d.message, d.span);
            if rec.domain_errors.contains(&msg) {
                return Ok(());
            }
            // A tested part raised it at a prefix the walk can reach: every
            // tested part before it in the walk's order held there. (A
            // prefix with no complete case is reached too, when the later
            // domain depends on an earlier binder.)
            let outcome_at = |prefix: &[Value], part: usize| -> Option<Outcome> {
                rec.prefixes
                    .iter()
                    .find(|(p, _)| p.as_slice() == prefix)
                    .and_then(|(_, outs)| outs.iter().find(|(j, _)| *j == part))
                    .map(|(_, o)| o.clone())
            };
            for (prefix, outs) in &rec.prefixes {
                for (p, o) in outs {
                    if *o != Outcome::Error(msg.clone()) {
                        continue;
                    }
                    let before = order.iter().take_while(|q| *q != p);
                    let ok = before.clone().all(|q| {
                        let level = rec.parts[*q].1;
                        outcome_at(&prefix[..level], *q) == Some(Outcome::True)
                    });
                    if ok {
                        return Ok(());
                    }
                }
            }
            Err(format!(
                "the walk stopped with {msg}, which no case explains:\n{src}"
            ))
        }
    }
}

// -- Random puzzles -------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sort {
    Num,
    Pet,
    Txt,
}

const PRELUDE: &str = "type Pet is cat or dog or fish\nlet v = 2\nlet p = dog\nlet t = \"b\"\n";

fn num_lit(rng: &mut Rng, lo: i64, hi: i64) -> String {
    rng.range_i64(lo, hi).to_string()
}

fn int_list(rng: &mut Rng) -> String {
    let k = rng.range_i64(1, 5);
    let items: Vec<String> = (0..k).map(|_| num_lit(rng, -2, 4)).collect();
    format!("[{}]", items.join(", "))
}

/// A domain for a group of this sort; `earlier` are the numeric binders
/// before it, which a range may depend on.
fn domain(rng: &mut Rng, sort: Sort, earlier: &[String]) -> String {
    match sort {
        Sort::Num => {
            if !earlier.is_empty() && rng.chance(1, 4) {
                let a = rng.pick(earlier).clone();
                return match rng.below(6) {
                    0 => format!("{a}..3"),
                    1 => format!("0..{a}"),
                    2 => format!("1..{a} - 1"),
                    3 => format!("{a}..{a} + 2"),
                    4 => format!("1..4 / {a}"),
                    _ => format!("-1..6 div ({a} + 1)"),
                };
            }
            match rng.below(5) {
                0 => int_list(rng),
                1 => format!("set({})", int_list(rng)),
                _ => {
                    let lo = rng.range_i64(-2, 2);
                    let hi = lo + rng.range_i64(-1, 4);
                    format!("{lo}..{hi}")
                }
            }
        }
        Sort::Pet => {
            if rng.chance(2, 3) {
                "Pet".to_string()
            } else {
                let pets = ["cat", "dog", "fish"];
                let k = rng.range_i64(1, 4);
                let items: Vec<&str> = (0..k).map(|_| *rng.pick(&pets)).collect();
                format!("[{}]", items.join(", "))
            }
        }
        Sort::Txt => {
            if rng.chance(1, 2) {
                let k = rng.range_i64(1, 4);
                let s: String = (0..k).map(|_| *rng.pick(&['a', 'b', 'c'])).collect();
                format!("\"{s}\"")
            } else {
                "[\"a\", \"b\", \"a\"]".to_string()
            }
        }
    }
}

/// A term of a linear sum over the numeric binders.
fn lin_term(rng: &mut Rng, nums: &[String], first: bool) -> (String, bool) {
    let x = rng.pick(nums).clone();
    // (text, whether it starts with a minus)
    match rng.below(6) {
        0 => (num_lit(rng, 0, 6), false),
        1 if first => (format!("-{x}"), true),
        2 => {
            let k = rng.range_i64(-3, 3);
            if k < 0 {
                (format!("-{} * {x}", -k), true)
            } else {
                (format!("{k} * {x}"), false)
            }
        }
        _ => (x, false),
    }
}

fn lin_sum(rng: &mut Rng, nums: &[String], max_terms: i64) -> String {
    let k = rng.range_i64(1, max_terms);
    let mut s = String::new();
    for i in 0..k {
        let (t, neg) = lin_term(rng, nums, i == 0);
        if i == 0 {
            s.push_str(&t);
        } else if neg {
            // `x + -2 * y` is written `x - 2 * y`.
            s.push_str(" - ");
            s.push_str(t.trim_start_matches('-'));
        } else if rng.chance(1, 2) {
            s.push_str(" + ");
            s.push_str(&t);
        } else {
            s.push_str(" - ");
            s.push_str(&t);
        }
    }
    // Zero-sum pairs now and then.
    if rng.chance(1, 6) {
        let x = rng.pick(nums).clone();
        s.push_str(&format!(" + {x} - {x}"));
    }
    s
}

fn cmp_op(rng: &mut Rng) -> &'static str {
    rng.pick(&["=", "<", "<=", ">", ">="])
}

fn part(rng: &mut Rng, vars: &[(String, Sort)]) -> String {
    let of = |s: Sort| -> Vec<String> {
        vars.iter()
            .filter(|(_, t)| *t == s)
            .map(|(n, _)| n.clone())
            .collect()
    };
    let nums = of(Sort::Num);
    let pets = of(Sort::Pet);
    let txts = of(Sort::Txt);
    let mut choices = vec![9u64];
    if !nums.is_empty() {
        choices.extend([0, 1, 2, 3, 4, 5]);
    }
    if !pets.is_empty() {
        choices.push(6);
    }
    if !txts.is_empty() {
        choices.push(7);
    }
    let pick_two = |rng: &mut Rng, xs: &[String]| (rng.pick(xs).clone(), rng.pick(xs).clone());
    match *rng.pick(&choices) {
        0 | 1 => format!(
            "{} {} {}",
            lin_sum(rng, &nums, 3),
            cmp_op(rng),
            lin_sum(rng, &nums, 2)
        ),
        2 => {
            // A chain.
            let a = num_lit(rng, -2, 3);
            let b = num_lit(rng, 0, 6);
            let mid = if rng.chance(1, 4) {
                let (x, y) = pick_two(rng, &nums);
                format!("{x} * {y}")
            } else {
                lin_sum(rng, &nums, 2)
            };
            let o1 = *rng.pick(&["<", "<=", "="]);
            let o2 = *rng.pick(&["<", "<="]);
            format!("{a} {o1} {mid} {o2} {b}")
        }
        3 => {
            let (x, y) = pick_two(rng, &nums);
            match rng.below(9) {
                0 => format!("{x} = {}", num_lit(rng, -1, 3)),
                1 => format!("{x} != {}", num_lit(rng, -1, 3)),
                2 => format!("{x} = v"),
                3 => format!("{x} != v"),
                4 => format!("{x} = {y}"),
                5 => format!("{x} != {y}"),
                6 => format!("{} = {x}", num_lit(rng, -1, 3)),
                7 => format!("v != {x}"),
                _ => format!("{x} != {x}"),
            }
        }
        4 => {
            let k = rng.range_i64(1, 3);
            let xs: Vec<String> = (0..k).map(|_| rng.pick(&nums).clone()).collect();
            format!("distinct({})", xs.join(", "))
        }
        5 => {
            let (x, y) = pick_two(rng, &nums);
            match rng.below(8) {
                0 => format!("{x} mod 2 = 0"),
                1 => format!("{x} * {y} > 2"),
                2 => format!("10 / {x} > 2"),
                3 => format!("({x} + {y}) mod 3 != 1"),
                4 => format!("abs({x} - {y}) = 1"),
                5 => format!("{y} mod {x} = 0"),
                6 => format!("{x} * {x} = 4"),
                _ => "v > 1".to_string(),
            }
        }
        6 => {
            let (x, y) = pick_two(rng, &pets);
            match rng.below(6) {
                0 => format!("{x} = cat"),
                1 => format!("{x} != p"),
                2 => format!("{x} = {y}"),
                3 => format!("{x} != {y}"),
                4 => format!("distinct({x}, {y})"),
                _ => format!("dog = {x}"),
            }
        }
        7 => {
            let (x, y) = pick_two(rng, &txts);
            match rng.below(5) {
                0 => format!("{x} = \"a\""),
                1 => format!("{x} != t"),
                2 => format!("{x} = {y}"),
                3 => format!("distinct({x}, {y})"),
                _ => format!("length({x}) = 1"),
            }
        }
        _ => "true".to_string(),
    }
}

/// A random program ending in one `find`, `count`, `some` or `all`.
fn puzzle(rng: &mut Rng, kind: Quantifier) -> String {
    let names = ["a", "b", "c", "d"];
    let total = rng.range_i64(1, 4) as usize;
    let mut vars: Vec<(String, Sort)> = Vec::new();
    let mut groups = Vec::new();
    while vars.len() < total {
        let size = if total - vars.len() >= 2 && rng.chance(1, 3) {
            2
        } else {
            1
        };
        let sort = match rng.below(10) {
            0 => Sort::Pet,
            1 => Sort::Txt,
            _ => Sort::Num,
        };
        let earlier: Vec<String> = vars
            .iter()
            .filter(|(_, s)| *s == Sort::Num)
            .map(|(n, _)| n.clone())
            .collect();
        let dom = domain(rng, sort, &earlier);
        let ns: Vec<String> = (0..size)
            .map(|k| names[vars.len() + k].to_string())
            .collect();
        groups.push(format!("{} in {dom}", ns.join(", ")));
        for n in ns {
            vars.push((n, sort));
        }
    }
    let k = rng.range_i64(1, 4);
    let parts: Vec<String> = (0..k).map(|_| part(rng, &vars)).collect();
    let cond = parts.join(" and ");
    let binders = groups.join(", ");
    let nums: Vec<&String> = vars
        .iter()
        .filter(|(_, s)| *s == Sort::Num)
        .map(|(n, _)| n)
        .collect();
    let body = match kind {
        Quantifier::Find => {
            let mut s = format!("find {binders} where {cond}");
            if !nums.is_empty() && rng.chance(1, 3) {
                let x = *rng.pick(&nums);
                let y = *rng.pick(&nums);
                let w = if rng.chance(1, 2) {
                    "lowest"
                } else {
                    "highest"
                };
                let e = match rng.below(3) {
                    0 => x.to_string(),
                    1 => format!("{x} + {y}"),
                    _ => format!("{x} * {y}"),
                };
                s.push_str(&format!(" {w} {e}"));
            }
            s
        }
        Quantifier::Count => format!("count {binders} where {cond}"),
        Quantifier::Some => format!("some {binders}: {cond}"),
        Quantifier::All => format!("all {binders}: {cond}"),
    };
    format!("{PRELUDE}answer {body}\n")
}

fn kind_of(rng: &mut Rng) -> Quantifier {
    *rng.pick(&[
        Quantifier::Find,
        Quantifier::Count,
        Quantifier::Some,
        Quantifier::All,
    ])
}

/// Runs `src` in `mode`; `None` when it does not check (the generator can
/// make an ill-typed program now and then).
fn run_mode(mode: Mode, src: &str, lim: Limits) -> Option<RunResult> {
    with_mode(mode, || run(src, lim).ok())
}

// -- Property tests ---------------------------------------------------------------------------

#[test]
fn generated_puzzles_match_the_reference() {
    let mut checked = 0u32;
    property(
        "enumeration matches plain enumeration",
        0x5eed_0001,
        3000,
        |rng| {
            let kind = kind_of(rng);
            let src = puzzle(rng, kind);
            let Some(real) = run_mode(Mode::Real, &src, Limits::DEFAULT) else {
                return Ok(());
            };
            checked += 1;
            RECORD.with(|r| r.borrow_mut().clear());
            let Some(reference) = run_mode(Mode::Reference, &src, Limits::DEFAULT) else {
                return Err(format!("the reference did not check:\n{src}"));
            };
            if kind == Quantifier::All {
                let (a, b) = (render(&src, &real), render(&src, &reference));
                if a != b || real.steps_used != reference.steps_used {
                    return Err(format!(
                        "all: real\n{a}\n({} steps), reference\n{b}\n({} steps)\n{src}",
                        real.steps_used, reference.steps_used
                    ));
                }
                return Ok(());
            }
            if let Some(d) = &reference.error {
                // Only a domain computed before the walk can stop the
                // reference; the real walk computes the same first.
                let a = real.error.as_ref().map(|e| e.render(&src));
                if a.as_deref() != Some(d.render(&src).as_str()) {
                    return Err(format!("reference stopped with {}:\n{src}", d.render(&src)));
                }
                return Ok(());
            }
            let rec = RECORD.with(|r| r.borrow().last().cloned());
            let Some(rec) = rec else {
                return Err(format!("no record:\n{src}"));
            };
            judge(&rec, &real, &src)
        },
    );
    assert!(checked > 2000, "only {checked} generated programs checked");
}

#[test]
fn generated_puzzles_cost_the_same_as_the_slow_walk() {
    property(
        "enumeration costs what section 6.7 says",
        0x5eed_0002,
        3000,
        |rng| {
            let kind = kind_of(rng);
            let src = puzzle(rng, kind);
            let Some(real) = run_mode(Mode::Real, &src, Limits::DEFAULT) else {
                return Ok(());
            };
            let slow = run_mode(Mode::Slow, &src, Limits::DEFAULT).ok_or("slow did not check")?;
            let (a, b) = (render(&src, &real), render(&src, &slow));
            if a != b || real.steps_used != slow.steps_used {
                return Err(format!(
                    "real\n{a}\n({} steps), slow\n{b}\n({} steps)\n{src}",
                    real.steps_used, slow.steps_used
                ));
            }
            // The same with a budget that runs out part way.
            if real.steps_used > 2 {
                let cut = limits(rng.range_i64(1, real.steps_used as i64 - 1) as u64);
                let r2 = run_mode(Mode::Real, &src, cut).ok_or("real did not check")?;
                let s2 = run_mode(Mode::Slow, &src, cut).ok_or("slow did not check")?;
                let (a, b) = (render(&src, &r2), render(&src, &s2));
                if a != b {
                    return Err(format!(
                        "with {} steps: real\n{a}\nslow\n{b}\n{src}",
                        cut.steps
                    ));
                }
            }
            Ok(())
        },
    );
}

/// The two step counts agree on a few hand-written forms that use every
/// kind of part.
#[test]
fn slow_walk_agrees_on_hand_written_forms() {
    for src in [
        "answer find a, b, c in 1..4 where distinct(a, b, c) and a + b = c + 1",
        "answer count x, y in 1..30 where x = y and x < 3",
        "answer find x, y in 1..20 where 0 <= y - x <= 1 and x <= 2",
        "let target = 7\nanswer find x, y in 1..50 where x = target and y = x + 1",
        "type Pet is cat or dog or fish\nanswer find ana, ben, cy in Pet where distinct(ana, ben, cy) and ana != cat and ben != dog and ben != cat and cy != fish",
        "answer find a in 0..3, b in 1..6 / a where a > 0 and b = a",
        "answer find a in 1..9, b in a..9 where a + b = 10 lowest a * b",
        "answer some x, y in 1..40: x + y = 80",
        "answer find x in [3, 1, 2, 1, 3] where x != 1 and x + x < 7",
        "answer count x in 1..20, y in [1, 2] where x + x - x - x + y = 2 and x mod 3 = 0",
        "answer find x, y in -3..3 where -2 * x + 3 * y >= 4 and x - y = -1",
    ] {
        let real = run_mode(Mode::Real, src, Limits::DEFAULT).unwrap();
        let slow = run_mode(Mode::Slow, src, Limits::DEFAULT).unwrap();
        assert_eq!(render(src, &real), render(src, &slow), "{src}");
        assert_eq!(real.steps_used, slow.steps_used, "{src}");
    }
}

// -- Hand-computed step counts -------------------------------------------------------------------

/// The steps of the program around a form: the `answer` statement and the
/// form's own node.
const AROUND: u64 = 2;

#[test]
fn step_count_one_binder_with_kind_2() {
    // answer, find node: 2. Domain `1..5`: range node and its two ends: 3.
    // Narrowing before the first value: `x > 2` cuts 1..5 to 3..5 (1 step,
    // a change), a second pass changes nothing (1 step): 2.
    // x = 3, 4, 5: each 1 case step and one pass of narrowing (1 step), no
    // tested part: 3 * 2 = 6. Total 2 + 3 + 2 + 6 = 13.
    assert_eq!(
        steps_of("answer find x in 1..5 where x > 2"),
        AROUND + 3 + 2 + 6
    );
}

#[test]
fn step_count_tested_part() {
    // answer, find: 2. Domain 1..4: 3. No narrowing part: no narrowing
    // step; the size check passes (4 cases).
    // Each of the 4 values: 1 case step, then `x mod 2 = 0` tested: the
    // chain node 1, the `mod` node 1, `x` 1, `2` 1, the `0` 1: 5. So 6 per
    // value, 24. Total 2 + 3 + 24 = 29.
    assert_eq!(
        steps_of("answer find x in 1..4 where x mod 2 = 0"),
        AROUND + 3 + 24
    );
}

#[test]
fn step_count_kind_3_and_distinct() {
    // type statement: 1. answer, find: 2. Domain `Pet` (a type): no node.
    // Parts: distinct(a, b) kind 1, `a != cat` kind 3.
    // Every part narrows, so values are given fewest first.
    // Before the first value: pass 1: distinct (1, nothing single), a != cat
    // (1, removes cat from a); pass 2: both again, as a lost a value (2),
    // no change. 4 steps.
    // a has 2 values, b 3: a first. a = dog (1 case): the parts naming a:
    // distinct removes dog from b (1), a != cat (1); pass 2: distinct, as b
    // lost a value (1). b over {cat, fish}: each 1 case and distinct (1):
    // 2 + 2. So a = dog costs 1 + 3 + 4 = 8, and a = fish the same: 16.
    // Total 1 + 2 + 4 + 16 = 23.
    assert_eq!(
        steps_of(
            "type Pet is cat or dog or fish\nanswer find a, b in Pet where distinct(a, b) and a != cat"
        ),
        1 + AROUND + 4 + 16
    );
    // With a part that is tested, here `true` (1 step, before the first
    // value), the walk is in written order, as before the first value
    // above, then: a = dog (1 case): pass 1: distinct removes dog from b (1),
    // a != cat (1); pass 2: 2 steps, no change. b over {cat, fish}: each 1
    // case and a pass of 2: 3 + 3. So a = dog costs 1 + 4 + 6 = 11, and
    // a = fish the same: 22. Total 1 + 2 + 1 + 4 + 22 = 30.
    assert_eq!(
        steps_of(
            "type Pet is cat or dog or fish\nanswer find a, b in Pet where distinct(a, b) and a != cat and true"
        ),
        1 + AROUND + 1 + 4 + 22
    );
}

#[test]
fn step_count_dependent_domain() {
    // answer, count: 2. Domain `1..3`: 3. `b in a..3` is computed when the
    // walk reaches b: range node, `a`, `3`: 3 steps each time.
    // `a + b = 4` names b, whose set does not exist before the walk: not
    // applied, so narrowing costs nothing before the first value.
    // a = 1: case 1; narrowing: still nothing (b has no set). b's domain
    // 1..3: 3. b = 1, 2, 3: each 1 case and one application (1): 6; only
    // b = 3 survives (a + b = 4); the others are emptied by the part.
    //   (b = 1: b's set {1}, a's {1}: lo = hi = -2, cut empties b.)
    // a = 1 costs 1 + 3 + 6 = 10. a = 2: b over 2..3: 1 + 3 + 4 = 8.
    // a = 3: b over 3..3: 1 + 3 + 2 = 6. Total 2 + 3 + 10 + 8 + 6 = 29.
    assert_eq!(
        steps_of("answer count a in 1..3, b in a..3 where a + b = 4"),
        AROUND + 3 + 10 + 8 + 6
    );
    same(
        "answer count a in 1..3, b in a..3 where a + b = 4",
        "answer: 2\nevidence: computed",
    );
}

#[test]
fn step_count_all_and_size_check() {
    // answer, all: 2. Domains 1..2 and 1..3: 6. The size check: 6 cases.
    // Every case: 1 step per value given; the whole condition `x < y + 9`
    // at each complete case: chain 1, x 1, `y + 9` 3: 5.
    // x = 1: 1 + 3 * (1 + 5) = 19; x = 2 the same. Total 2 + 6 + 38 = 46.
    assert_eq!(
        steps_of("answer all x in 1..2, y in 1..3: x < y + 9"),
        AROUND + 6 + 38
    );
}

// -- The design document's puzzles and the tight-budget corpus cases --------------------------

#[test]
fn logic_puzzle() {
    same(
        "type Pet is cat or dog or fish\n\nanswer find ana, ben, cy in Pet\n  where distinct(ana, ben, cy)\n    and ana != cat\n    and ben != dog\n    and ben != cat\n    and cy != fish\n",
        "answer: 1 solution\n  ana = dog, ben = fish, cy = cat\nevidence: exhaustive, 27 cases",
    );
}

const SEND_MORE_MONEY: &str = "answer find s, e, n, d, m, o, r, y in 0..9\n  where distinct(s, e, n, d, m, o, r, y)\n    and s != 0\n    and m != 0\n    and 1000 * s + 100 * e + 10 * n + d + 1000 * m + 100 * o + 10 * r + e = 10000 * m + 1000 * o + 100 * n + 10 * e + y\n";

#[test]
fn send_more_money_within_the_default_budget() {
    let r = run(SEND_MORE_MONEY, Limits::DEFAULT).unwrap();
    assert_eq!(
        render(SEND_MORE_MONEY, &r),
        "answer: 1 solution\n  s = 9, e = 5, n = 6, d = 7, m = 1, o = 0, r = 8, y = 2\nevidence: exhaustive, 100000000 cases"
    );
    // The steps it uses, for the report: well inside the default 1000000.
    assert!(r.steps_used < 1_000_000, "{}", r.steps_used);
    eprintln!("send-more-money: {} steps", r.steps_used);
}

#[test]
fn highest_product_and_every_case() {
    same(
        "answer find x, y in 1..19 where x + y = 20 highest x * y",
        "answer: 1 solution\n  x = 10, y = 10\nevidence: exhaustive, 361 cases",
    );
    same(
        "answer all x in 1..3, y in 1..x - 1: x > 1",
        "answer: true\nevidence: exhaustive, 3 cases",
    );
}

#[test]
fn tight_budget_corpus_cases() {
    same_steps(
        "answer count x, y in 1..1000 where x = y and x < 3",
        300,
        "answer: 2\nevidence: computed",
    );
    same_steps(
        "answer count x in 1..1000 where x - x < 5",
        100,
        "error at line 1, column 8\n  1000 cases is more than the budget of 95 steps\n  narrow the ranges or add a condition",
    );
    same_steps(
        "answer find x, y in 1..1000 where 0 <= y - x <= 1 and x <= 2",
        300,
        "answer: 4 solutions\n  x = 1, y = 1\n  x = 1, y = 2\n  x = 2, y = 2\n  x = 2, y = 3\nevidence: exhaustive, 1000000 cases",
    );
    let distinct = out_steps(
        "answer find a, b, c, d, e in 1..5 where distinct(a, b, c, d, e)",
        2500,
    );
    assert!(
        distinct.starts_with("answer: 120 solutions\n  a = 1, b = 2, c = 3, d = 4, e = 5\n"),
        "{distinct}"
    );
    same_steps(
        "let target = 37\nanswer find x, y in 1..1000 where x = target and y = x + 1",
        300,
        "answer: 1 solution\n  x = 37, y = 38\nevidence: exhaustive, 1000000 cases",
    );
    same_steps(
        "answer count x in 1..2000 where x + x < 5",
        100,
        "answer: 2\nevidence: computed",
    );
    same_steps(
        "answer find x, y in 1..1000 where x + y = 3",
        300,
        "answer: 2 solutions\n  x = 1, y = 2\n  x = 2, y = 1\nevidence: exhaustive, 1000000 cases",
    );
    same_steps(
        "answer count x in 1..1000 where x != x",
        100,
        "error at line 1, column 8\n  1000 cases is more than the budget of 95 steps\n  narrow the ranges or add a condition",
    );
    same_steps(
        "answer find x, y in 1..200 where x * x = 49 and y * y = 81",
        5000,
        "answer: 1 solution\n  x = 7, y = 9\nevidence: exhaustive, 40000 cases",
    );
    same_steps(
        "check all x in 1..100, y in 1..100: x + y > 0",
        1000,
        "error at line 1, column 7\n  10000 cases is more than the budget of 992 steps\n  narrow the ranges or add a condition",
    );
    // A product narrows (kind 4), so the size check no longer applies.
    same_steps(
        "answer find x in 1..100, y in 1..100 where x * y = 7",
        1000,
        "answer: 2 solutions\n  x = 1, y = 7\n  x = 7, y = 1\nevidence: exhaustive, 10000 cases",
    );
    same_steps(
        "answer some x in 1..1000, y in 1..1000: x + y = 2000",
        200,
        "answer: true\nevidence: exhaustive, 1000000 cases",
    );
    for (form, cases) in [
        (
            "find n in 1..100 where n > 0 and sum(xs) > n",
            "find, 5 cases",
        ),
        (
            "count x in 1..3, y in 1..100 where x > 1 and sum(xs) > y",
            "count, 6 cases",
        ),
        (
            "find x in 1..3, y in 1..100 where x > 1 and sum(xs) > y",
            "find, 6 cases",
        ),
        (
            "some x in 1..3, y in 1..100: x > 1 and sum(xs) < y",
            "some, 6 cases",
        ),
        ("all x in 1..3, y in 1..100: sum(xs) > y", "all, 6 cases"),
    ] {
        let src = format!("let xs = [i for i in 1..1000]\nanswer {form}");
        same_steps(
            &src,
            6500,
            &format!("error\n  step budget used up after 6500 steps in {cases} tried"),
        );
    }
}

#[test]
fn narrowing_avoids_errors_and_keeps_own_values() {
    same(
        "answer find x in 0..5 where 10 / x = 5 and x > 0",
        "answer: 1 solution\n  x = 2\nevidence: exhaustive, 6 cases",
    );
    same(
        "answer count x, y in 0..3 where y / x = 1 and x != 0",
        "answer: 3\nevidence: computed",
    );
    same(
        "answer find d in [1 km, 2 km] where d = 1000 m",
        "answer: 1 solution\n  d = 1 km\nevidence: exhaustive, 2 cases",
    );
    same(
        "answer find a in 0..3, b in 1..6 / a where a > 0 and b = a",
        "answer: 2 solutions\n  a = 1, b = 1\n  a = 2, b = 2\nevidence: exhaustive, 4 cases",
    );
    same(
        "answer find a in 0..2, b in 1..6 / a where b > 0",
        "error at line 1, column 34\n  division by zero",
    );
    // `all` tests nothing early and narrows nothing, so the error is met.
    same(
        "answer all x in 0..3: x > 0 and 10 / x > 1",
        "answer: false\nevidence: exhaustive, 4 cases",
    );
    same(
        "answer all x in 0..3: 10 / x > 1 or x > 0",
        "error at line 1, column 26\n  division by zero",
    );
}

/// Guide 6.7, "Classifying parts": a part with a formula in it does not
/// narrow; it is tested, and an undecided comparison is `cannot_decide`.
#[test]
fn formula_parts_are_tested_not_narrowed() {
    let cases = [
        (
            "symbol x\nlet f = sin(x)\nanswer find n in 1..10 where n = f",
            "error at line 3, column 32\n  cannot decide whether n = f\n  give the symbols values with: with",
        ),
        (
            "symbol x\nlet f = sin(x)\nanswer count n in [1, f] where n = 1",
            "error at line 3, column 34\n  cannot decide whether n = 1\n  give the symbols values with: with",
        ),
        (
            "symbol x\nlet f = sin(x)\nanswer some n in 1..3: n != f",
            "error at line 3, column 26\n  cannot decide whether n != f\n  give the symbols values with: with",
        ),
        // A polynomial formula is decided: `n = x` is false at every case.
        (
            "symbol x\nanswer find n in 1..10 where n = x",
            "answer: no solutions\nevidence: exhaustive, 10 cases",
        ),
    ];
    for (src, expected) in cases {
        for mode in [Mode::Real, Mode::Slow] {
            let got = with_mode(mode, || out(src));
            assert_eq!(got, expected, "\n{mode:?} walk, program:\n{src}");
        }
    }
    // Tested, not narrowed: each case costs its test, so the decided form
    // costs more than a narrowing one over the same numbers.
    assert!(
        steps_of("symbol x\nanswer find n in 1..10 where n = x")
            > steps_of("let v = 0\nanswer find n in 1..10 where n = v")
    );
}

#[test]
fn checks_show_the_witness_and_text_keeps_repeats() {
    same(
        "check all a, b in 1..4: a * b < 10",
        "check 1: false   fails at a = 3, b = 4\nevidence: exhaustive, 16 cases",
    );
    same(
        "check some a, b in 1..9: a * b = 24 and a < b",
        "check 1: true    holds at a = 3, b = 8\nevidence: exhaustive, 81 cases",
    );
    same(
        "answer find c in \"banana\" where c != \"a\"",
        "answer: 3 solutions\n  c = \"b\"\n  c = \"n\"\n  c = \"n\"\nevidence: exhaustive, 6 cases",
    );
    same(
        "answer find x in -3..3 where x != 0 highest x * x",
        "answer: 2 solutions\n  x = -3\n  x = 3\nevidence: exhaustive, 7 cases",
    );
    same(
        "answer find x in 1..5 where x > 5 lowest x",
        "answer: no solutions\nevidence: exhaustive, 5 cases",
    );
}

#[test]
fn huge_ranges_are_never_built() {
    // Kind 2 and 3 cut a range of 10^30 numbers without listing it.
    same(
        "answer find x in 1..1000000000000000000000000000000 where x > 3 and x = 5",
        "answer: 1 solution\n  x = 5\nevidence: exhaustive, 1000000000000000000000000000000 cases",
    );
    same(
        "answer count x, y in 1..1000000000000000000000000000000 where x = y and x + y <= 6 and x != 2",
        "answer: 2\nevidence: computed",
    );
}

#[test]
fn overbooked_slots_are_rejected_before_branching() {
    let examples = [
        (
            "answer find a, b, c, d, e, f, g, h, i in 1..8 where distinct(a, b, c, d, e, f, g, h, i)",
            300,
        ),
        (
            "answer find a, b, c, d, e, f, g, h, i, j, k, l in 1..12 where distinct(a,b,c,d,e,f,g,h,i,j,k,l) and a <= 8 and b <= 8 and c <= 8 and d <= 8 and e <= 8 and f <= 8 and g <= 8 and h <= 8 and i <= 8",
            1000,
        ),
    ];
    for (src, budget) in examples {
        let text = out_steps(src, budget);
        assert!(
            text.starts_with("answer: no solutions\nevidence: exhaustive"),
            "{text}"
        );
    }
    assert!(
        out("answer count a, b in 1..2, c, d in 1..4 where distinct(a,b,c,d)")
            .starts_with("answer: 4\n")
    );
}

#[test]
fn precedence_cycles_do_not_scan_a_billion_slots() {
    for cond in [
        "a < b and b <= c and c <= a",
        "a + 2 <= b and b = c and c <= a + 1",
        "c > b and a >= c and b >= a",
    ] {
        let text = out_steps(
            &format!("answer count a,b,c in 1..1000000000 where {cond}"),
            250,
        );
        assert!(text.starts_with("answer: 0\n"), "{cond}: {text}");
    }
    assert!(
        out("answer count a, b, c in 1..20 where a <= b and b <= c and c <= a")
            .starts_with("answer: 20\n")
    );
}

// -- Fewest values first ----------------------------------------------------------------------

/// Forms whose every part narrows, with the output the walk in written
/// order gives (recorded from it): repeats in a list, empty domains, no, one
/// and many solutions, `lowest` and `highest` ties, and the witness of a
/// `some`.
#[test]
fn fewest_first_keeps_the_written_order_output() {
    for (src, expected) in [
        (
            "answer find x in [3, 1, 3, 2], y in 1..3 where x != y and x + y <= 5",
            "answer: 8 solutions\n  x = 3, y = 1\n  x = 3, y = 2\n  x = 1, y = 2\n  x = 1, y = 3\n  x = 3, y = 1\n  x = 3, y = 2\n  x = 2, y = 1\n  x = 2, y = 3\nevidence: exhaustive, 12 cases",
        ),
        (
            "answer count x in [2, 2, 1], y in [1, 2, 2] where x = y",
            "answer: 5\nevidence: computed",
        ),
        (
            "check some y in 1..4, x in [3, 1, 3]: x + y = 5 and y != 1\nanswer 1",
            "check 1: true    holds at y = 2, x = 3\nanswer: 1\nevidence: computed",
        ),
        (
            "answer find a, b in 1..4 where a + b = 5 lowest a * b",
            "answer: 2 solutions\n  a = 1, b = 4\n  a = 4, b = 1\nevidence: exhaustive, 16 cases",
        ),
        (
            "answer find a, b, c in 1..3 where distinct(a, b, c) highest a + b",
            "answer: 2 solutions\n  a = 2, b = 3, c = 1\n  a = 3, b = 2, c = 1\nevidence: exhaustive, 27 cases",
        ),
        (
            "answer find x in 1..5, y in [] where x = 2",
            "answer: no solutions\nevidence: exhaustive, 0 cases",
        ),
        (
            "answer find x in 1..3, y in 4..6 where x + y = 20",
            "answer: no solutions\nevidence: exhaustive, 9 cases",
        ),
        (
            "answer find x in 1..3, y in 4..6 where x + y = 9",
            "answer: 1 solution\n  x = 3, y = 6\nevidence: exhaustive, 9 cases",
        ),
        (
            "type Pet is cat or dog or fish\ncheck some a in [fish, dog, fish], b in Pet: a != b and b != cat\nanswer 1",
            "check 1: true    holds at a = fish, b = dog\nanswer: 1\nevidence: computed",
        ),
    ] {
        same(src, expected);
        let real = run_mode(Mode::Real, src, Limits::DEFAULT).unwrap();
        let slow = run_mode(Mode::Slow, src, Limits::DEFAULT).unwrap();
        assert_eq!(real.steps_used, slow.steps_used, "{src}");
    }
}

/// A hard sudoku written with one binder per cell, which the walk in
/// written order cannot finish within the default budget (4.1 million
/// steps).
#[test]
fn hard_sudoku_with_one_binder_per_cell_within_the_default_budget() {
    let board = "8..........36......7..9.2...5...7.......457.....1...3...1....68..85...1..9....4..";
    let cell = |r: usize, c: usize| format!("c{r}{c}");
    let mut binders = Vec::new();
    for (k, ch) in board.chars().enumerate() {
        let d = match ch {
            '.' => "1..9".to_string(),
            _ => format!("[{ch}]"),
        };
        binders.push(format!("{} in {d}", cell(k / 9, k % 9)));
    }
    let mut parts = Vec::new();
    for i in 0..9 {
        let row: Vec<String> = (0..9).map(|c| cell(i, c)).collect();
        let col: Vec<String> = (0..9).map(|r| cell(r, i)).collect();
        let (r0, c0) = (i / 3 * 3, i % 3 * 3);
        let bx: Vec<String> = (0..9).map(|k| cell(r0 + k / 3, c0 + k % 3)).collect();
        for g in [row, col, bx] {
            parts.push(format!("distinct({})", g.join(", ")));
        }
    }
    let src = format!(
        "answer find {} where {}",
        binders.join(", "),
        parts.join(" and ")
    );
    let r = run(&src, Limits::DEFAULT).unwrap();
    let text = render(&src, &r);
    assert!(
        text.starts_with("answer: 1 solution\n  c00 = 8, c01 = 1, c02 = 2, c03 = 7, c04 = 5, c05 = 3, c06 = 6, c07 = 4, c08 = 9"),
        "{text}"
    );
    assert!(r.steps_used < 400_000, "{}", r.steps_used);
}

/// A part that does not narrow, a name bound outside the form, a dependent
/// domain or a text domain keeps the walk in written order: the steps are
/// the slow walk's in written order.
#[test]
fn fewest_first_falls_back_to_written_order() {
    for src in [
        "answer find a, b in 1..4 where a + b = 5 and a mod 2 = 0",
        "let v = 3\nanswer find a, b in 1..4 where a + b = 5 and a = v",
        "answer find a in 1..4, b in a..4 where a + b = 5",
        "answer find a in \"abc\", b in [\"a\", \"b\"] where a = b",
        "answer all a, b in 1..3: a + b > 1",
    ] {
        let real = run_mode(Mode::Real, src, Limits::DEFAULT).unwrap();
        let slow = run_mode(Mode::Slow, src, Limits::DEFAULT).unwrap();
        assert_eq!(render(src, &real), render(src, &slow), "{src}");
        assert_eq!(real.steps_used, slow.steps_used, "{src}");
    }
}

/// A form evaluated again and again over a long list, whose inner `some`
/// stops at its first case: the result and steps are what they were (the
/// work no longer grows with the list at each evaluation).
#[test]
fn an_inner_form_over_a_long_list_costs_its_cases() {
    let src = "let xs = [i for i in 1..20000]\nanswer count i in 1..300 where (some x in xs: x * 1 = 1) = (i > 0) and (some y in xs: y = 1)";
    let r = run(src, Limits::DEFAULT).unwrap();
    assert!(
        render(src, &r).starts_with("answer: 300\n"),
        "{}",
        render(src, &r)
    );
    let real = run_mode(Mode::Real, src, Limits::DEFAULT).unwrap();
    let slow = run_mode(Mode::Slow, src, Limits::DEFAULT).unwrap();
    assert_eq!(real.steps_used, slow.steps_used);
}

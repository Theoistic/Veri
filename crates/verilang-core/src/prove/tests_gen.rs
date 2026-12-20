//! Generated claims of every form, compared with the reference of
//! `tests_ref.rs` and checked for soundness through the real evaluator.
//!
//! For every generated claim:
//!
//! 1. the program's output equals the reference's verdict, method and detail;
//! 2. soundness: a `proved` claim is checked as an `all` over a large finite
//!    range by the real evaluator (0 to 10 000 for one variable over `Nat`,
//!    -10 000 to 10 000 over `Int`, a grid of halves from -100 to 100 over
//!    `Number`, 0 to 100 or -50 to 50 for each of two variables; 0 to 300 when
//!    the claim sums or calls a definition, whose cost grows with `n`);
//! 3. a `refuted` claim is false at its counterexample (checked again by the
//!    real evaluator), the counterexample lies in the domain, and it is the
//!    first in the order of the method that found it (it equals the
//!    reference's, which walks the order independently);
//! 4. a claim mutated just outside a method's shape is never proved by that
//!    method unless the reference finds that shape still holds.

use std::collections::BTreeMap;

use crate::budget::Limits;
use crate::testkit::{Rng, property};
use crate::value::Value;

use super::Verdict;
use super::tests::{out, run_limits};
use super::tests_ref::{
    Claim, Cond, Def, Dom, E, Op, Other, P, Q, Ref, b, lit, mul, p_add, p_const, p_mul, p_scale,
    p_var, poly_of, reference, shape_holds, sub, value_of,
};

const NAMES: [&str; 3] = ["n", "a", "b"];

// -- Building expressions -----------------------------------------------------

fn leaf(rng: &mut Rng, vars: &[usize], whole: bool, lets: usize) -> E {
    let r = rng.below(100);
    if r < 50 && !vars.is_empty() {
        E::Var(*rng.pick(vars))
    } else if r < 60 && lets > 0 {
        E::Let(rng.index(lets))
    } else if r < 70 && !whole {
        E::Lit(rng.range_i64(1, 30), 1)
    } else {
        E::Lit(rng.range_i64(0, 6), 0)
    }
}

/// A random polynomial expression of the given depth.
fn rand_poly(rng: &mut Rng, vars: &[usize], depth: u32, whole: bool, lets: usize) -> E {
    if depth == 0 || rng.chance(1, 4) {
        return leaf(rng, vars, whole, lets);
    }
    let d = depth - 1;
    match rng.below(if whole { 6 } else { 7 }) {
        0 | 1 => E::Add(
            b(rand_poly(rng, vars, d, whole, lets)),
            b(rand_poly(rng, vars, d, whole, lets)),
        ),
        2 => E::Sub(
            b(rand_poly(rng, vars, d, whole, lets)),
            b(rand_poly(rng, vars, d, whole, lets)),
        ),
        3 => E::Mul(
            b(rand_poly(rng, vars, d, whole, lets)),
            b(rand_poly(rng, vars, d, whole, lets)),
        ),
        4 => E::Neg(b(rand_poly(rng, vars, d, whole, lets))),
        5 => E::Pow(
            b(rand_poly(rng, vars, d.min(1), whole, lets)),
            b(E::Lit(rng.range_i64(0, 3), 0)),
        ),
        _ => E::Div(
            b(rand_poly(rng, vars, d, whole, lets)),
            b(E::Lit(rng.range_i64(1, 6), 0)),
        ),
    }
}

/// A coefficient as an expression: a whole number or `n / d`, negated.
fn coef_e(c: Q) -> E {
    let text_free = if c.is_int() {
        let n = i64::try_from(c.floor()).expect("small");
        E::Lit(n.abs(), 0)
    } else {
        let (n, d) = parts(c);
        E::Div(b(E::Lit(n.abs(), 0)), b(E::Lit(d, 0)))
    };
    if c.is_neg() {
        E::Neg(b(text_free))
    } else {
        text_free
    }
}

fn parts(c: Q) -> (i64, i64) {
    let (n, d) = c.parts();
    (
        i64::try_from(n).expect("a small numerator"),
        i64::try_from(d).expect("a small denominator"),
    )
}

/// The expanded form of a polynomial as an expression, terms in a shuffled
/// order.
fn e_of_poly(p: &P, rng: &mut Rng, item: bool) -> E {
    let mut terms: Vec<E> = Vec::new();
    for (exps, c) in p {
        let mut t: Option<E> = None;
        for (k, e) in exps.iter().enumerate() {
            if *e == 0 {
                continue;
            }
            let v = if item { E::I } else { E::Var(k) };
            let f = if *e == 1 {
                v
            } else {
                E::Pow(b(v), b(E::Lit(i64::from(*e), 0)))
            };
            t = Some(match t {
                None => f,
                Some(t) => mul(t, f),
            });
        }
        terms.push(match t {
            None => coef_e(*c),
            Some(t) if *c == Q::int(1) => t,
            Some(t) => mul(coef_e(*c), t),
        });
    }
    for i in (1..terms.len()).rev() {
        let j = rng.index(i + 1);
        terms.swap(i, j);
    }
    let mut it = terms.into_iter();
    let Some(first) = it.next() else {
        return lit(0);
    };
    it.fold(first, |acc, t| E::Add(b(acc), b(t)))
}

/// A random extra term `c * v^e`, to make a true claim false.
fn perturb(p: &P, rng: &mut Rng, nv: usize) -> P {
    let mut c = Q::int(rng.range_i64(1, 3));
    if rng.chance(1, 2) {
        c = c.neg();
    }
    let mut t = p_const(c, nv);
    if nv > 0 && rng.chance(2, 3) {
        let k = rng.index(nv);
        for _ in 0..rng.range_i64(1, 2) {
            t = p_mul(&t, &p_var(k, nv));
        }
    }
    p_add(p, &t)
}

/// The polynomial in one variable through the points `(x, y)`.
fn interpolate(points: &[(Q, Q)]) -> P {
    let mut out = P::new();
    for (j, (xj, yj)) in points.iter().enumerate() {
        let mut basis = p_const(Q::int(1), 1);
        for (l, (xl, _)) in points.iter().enumerate() {
            if l == j {
                continue;
            }
            let den = xj.sub(*xl);
            let factor = p_add(&p_var(0, 1), &p_const(xl.neg(), 1));
            basis = p_scale(
                &p_mul(&basis, &factor),
                Q::new(1, 1).div(den).expect("distinct"),
            );
        }
        out = p_add(&out, &p_scale(&basis, *yj));
    }
    out
}

fn base_claim(vars: Vec<(&'static str, Dom)>) -> Claim {
    Claim {
        vars,
        lets: Vec::new(),
        defs: Vec::new(),
        conds: Vec::new(),
        op: Op::Eq,
        lhs: lit(0),
        rhs: lit(0),
    }
}

fn rand_lets(rng: &mut Rng, claim: &mut Claim, whole: bool) {
    if rng.chance(1, 4) {
        let v = rng.range_i64(1, 9);
        claim.lets.push(("hh", Q::int(v), v.to_string()));
    }
    if !whole && rng.chance(1, 4) {
        let (n, d) = (rng.range_i64(1, 7), rng.range_i64(2, 5));
        claim.lets.push((
            "ww",
            Q::new(i128::from(n), i128::from(d)),
            format!("{n} / {d}"),
        ));
    }
}

fn var_domains(rng: &mut Rng, number: bool) -> Vec<(&'static str, Dom)> {
    let two = rng.chance(1, 3);
    if two {
        vec![
            (NAMES[1], *rng.pick(&[Dom::Nat, Dom::Int])),
            (NAMES[2], *rng.pick(&[Dom::Nat, Dom::Int])),
        ]
    } else if number {
        vec![(NAMES[0], *rng.pick(&[Dom::Nat, Dom::Int, Dom::Number]))]
    } else {
        vec![(NAMES[0], *rng.pick(&[Dom::Nat, Dom::Int]))]
    }
}

fn mentioned(e: &E, out: &mut Vec<usize>) {
    match e {
        E::Var(k) => {
            if !out.contains(k) {
                out.push(*k);
            }
        }
        E::Lit(..) | E::I | E::Let(_) => {}
        E::Neg(x) | E::Abs(x) => mentioned(x, out),
        E::Add(x, y) | E::Sub(x, y) | E::Mul(x, y) | E::Pow(x, y) | E::Div(x, y) | E::Mod(x, y) => {
            mentioned(x, out);
            mentioned(y, out);
        }
        E::Sum(i, _, e) => {
            mentioned(i, out);
            mentioned(e, out);
        }
        E::F(_, a) => a.iter().for_each(|x| mentioned(x, out)),
    }
}

fn occurring(c: &Claim) -> Vec<usize> {
    let mut v = Vec::new();
    mentioned(&c.lhs, &mut v);
    mentioned(&c.rhs, &mut v);
    v.sort_unstable();
    v
}

/// A condition on a remainder for a variable over `Nat` or `Int` that occurs.
fn rand_condition(rng: &mut Rng, c: &mut Claim, hmax: i64, any_var: bool) {
    let cands: Vec<usize> = if any_var {
        (0..c.vars.len()).collect()
    } else {
        occurring(c)
    };
    let cands: Vec<usize> = cands
        .into_iter()
        .filter(|v| matches!(c.vars[*v].1, Dom::Nat | Dom::Int))
        .collect();
    if cands.is_empty() {
        return;
    }
    let var = *rng.pick(&cands);
    let h = rng.range_i64(2, hmax);
    c.conds.push(Cond::Rem {
        var,
        h,
        r: rng.range_i64(0, h - 1),
    });
    if c.vars.len() == 2 && any_var && rng.chance(1, 3) {
        let other = 1 - var;
        if matches!(c.vars[other].1, Dom::Nat | Dom::Int) {
            let h = rng.range_i64(2, hmax);
            c.conds.push(Cond::Rem {
                var: other,
                h,
                r: rng.range_i64(0, h - 1),
            });
        }
    }
}

// -- The forms ----------------------------------------------------------------

fn gen_identity(rng: &mut Rng) -> Claim {
    let mut c = base_claim(var_domains(rng, true));
    rand_lets(rng, &mut c, false);
    let vars: Vec<usize> = (0..c.vars.len()).collect();
    let a = rand_poly(rng, &vars, 3, false, c.lets.len());
    let p = poly_of(&a, &c).expect("a polynomial");
    let q = if rng.chance(3, 5) {
        p
    } else {
        perturb(&p, rng, c.vars.len())
    };
    let bside = e_of_poly(&q, rng, false);
    if rng.chance(1, 2) {
        c.lhs = a;
        c.rhs = bside;
    } else {
        c.lhs = bside;
        c.rhs = a;
    }
    if rng.chance(1, 5) {
        rand_condition(rng, &mut c, 6, false);
    }
    c
}

fn gen_remainder(rng: &mut Rng) -> Claim {
    let mut c = base_claim(var_domains(rng, false));
    rand_lets(rng, &mut c, true);
    let nv = c.vars.len();
    let vars: Vec<usize> = (0..nv).collect();
    let kmax = if nv == 2 { 8 } else { 12 };
    let k = rng.range_i64(2, kmax);
    let kl = || E::Lit(k, 0);
    let m = |e: E| E::Mod(b(e), b(kl()));
    match rng.below(4) {
        0 => {
            let r = rand_poly(rng, &vars, 2, true, c.lets.len());
            let cc = rng.range_i64(0, 20);
            c.lhs = m(E::Add(b(mul(kl(), r)), b(lit(cc))));
            let rv = if rng.chance(2, 3) {
                cc % k
            } else {
                rng.range_i64(0, k + 1)
            };
            c.rhs = lit(rv);
        }
        1 => {
            let p = rand_poly(rng, &vars, 2, true, c.lets.len());
            let q = if rng.chance(2, 3) {
                E::Add(
                    b(p.clone()),
                    b(mul(kl(), rand_poly(rng, &vars, 1, true, 0))),
                )
            } else {
                rand_poly(rng, &vars, 2, true, c.lets.len())
            };
            c.lhs = m(p);
            c.rhs = m(q);
        }
        2 => {
            let pk = *rng.pick(&[2i64, 3, 5, 7]);
            let x = E::Var(rng.index(nv));
            let km = || E::Lit(pk, 0);
            c.lhs = E::Mod(b(E::Pow(b(x.clone()), b(km()))), b(km()));
            c.rhs = if rng.chance(1, 2) {
                E::Mod(b(x.clone()), b(km()))
            } else {
                lit(0)
            };
            if matches!(c.rhs, E::Lit(..)) {
                // (x^p - x) mod p = 0
                c.lhs = E::Mod(b(sub(E::Pow(b(x.clone()), b(km())), x)), b(km()));
            }
        }
        _ => {
            let p = rand_poly(rng, &vars, 3, true, c.lets.len());
            c.lhs = m(p);
            c.rhs = lit(rng.range_i64(0, k - 1));
        }
    }
    if rng.chance(2, 5) {
        rand_condition(rng, &mut c, kmax, true);
    }
    c
}

fn gen_signs(rng: &mut Rng) -> Claim {
    let mut c = base_claim(var_domains(rng, false));
    rand_lets(rng, &mut c, true);
    let nv = c.vars.len();
    let vars: Vec<usize> = (0..nv).collect();
    c.op = *rng.pick(&[Op::Ge, Op::Gt, Op::Le, Op::Lt]);
    let x = || E::Var(0);
    let (big, small) = match rng.below(5) {
        0 => (
            rand_poly(rng, &vars, 2, true, c.lets.len()),
            rand_poly(rng, &vars, 2, true, c.lets.len()),
        ),
        1 => {
            let cc = rng.range_i64(-25, 25);
            let d = rng.range_i64(-2, 3);
            (
                E::Add(b(E::Pow(b(sub(x(), lit(cc))), b(E::Lit(2, 0)))), b(lit(d))),
                lit(0),
            )
        }
        2 => {
            let t = rng.range_i64(0, 45);
            let s = rng.range_i64(0, 500);
            (
                E::Add(b(E::Pow(b(x()), b(E::Lit(2, 0)))), b(lit(s))),
                mul(lit(t), x()),
            )
        }
        3 => {
            let (c1, c2) = (rng.range_i64(-12, 12), rng.range_i64(-12, 12));
            (
                mul(E::Add(b(x()), b(lit(c1))), E::Add(b(x()), b(lit(c2)))),
                lit(0),
            )
        }
        _ => {
            let e = rng.range_i64(2, 4);
            let a = E::Var(0);
            let bb = E::Var(nv - 1);
            (
                E::Pow(b(E::Add(b(a.clone()), b(bb.clone()))), b(E::Lit(e, 0))),
                E::Add(
                    b(E::Pow(b(a), b(E::Lit(e, 0)))),
                    b(E::Pow(b(bb), b(E::Lit(e, 0)))),
                ),
            )
        }
    };
    if matches!(c.op, Op::Ge | Op::Gt) {
        c.lhs = big;
        c.rhs = small;
    } else {
        c.lhs = small;
        c.rhs = big;
    }
    if rng.chance(1, 5) {
        rand_condition(rng, &mut c, 6, false);
    }
    c
}

/// A definition with `when 0` and an `otherwise` clause with `q` whole in
/// `k`, of degree at most 2.
fn rand_def(rng: &mut Rng) -> Def {
    let q = rand_poly(rng, &[0], 2, true, 0);
    let other = match rng.below(3) {
        0 => Other::Plus(q),
        1 => Other::PlusFirst(q),
        _ => Other::Minus(q),
    };
    Def {
        second: false,
        nat_result: false,
        whens: vec![(0, lit(rng.range_i64(-5, 5)))],
        other,
    }
}

fn values_at(e: &E, c: &Claim, upto: i64) -> Vec<(Q, Q)> {
    (0..=upto)
        .map(|n| {
            let v = value_of(e, c, &[Q::int(n)], None).expect("evaluates");
            (Q::int(n), v)
        })
        .collect()
}

fn gen_induction(rng: &mut Rng) -> Claim {
    let mut c = base_claim(vec![(NAMES[0], Dom::Nat)]);
    if rng.chance(1, 5) {
        c.lets.push(("hh", Q::int(3), "3".to_string()));
    }
    let n = || E::Var(0);
    let sum_term = |rng: &mut Rng, lets: usize| {
        let item = rand_poly(rng, &[], 2, false, lets);
        let item = replace_leaf_with_i(item, rng);
        E::Sum(b(item), rng.range_i64(-2, 1), b(n()))
    };
    let mut terms: Vec<E> = Vec::new();
    match rng.below(10) {
        0..=4 => terms.push(sum_term(rng, c.lets.len())),
        5..=8 => {
            c.defs.push(rand_def(rng));
            terms.push(E::F(0, vec![n()]));
        }
        _ => {
            c.defs.push(rand_def(rng));
            terms.push(E::F(0, vec![n()]));
            terms.push(sum_term(rng, c.lets.len()));
        }
    }
    // Each term negated, scaled or divided by a literal, and some
    // polynomial parts beside them.
    let mut lhs: Option<E> = None;
    for t in terms {
        let t = match rng.below(5) {
            0 => E::Neg(b(t)),
            1 => mul(E::Lit(rng.range_i64(1, 4), 0), t),
            2 => E::Div(b(t), b(E::Lit(rng.range_i64(1, 4), 0))),
            _ => t,
        };
        lhs = Some(match lhs {
            None => t,
            Some(l) if rng.chance(1, 2) => E::Add(b(l), b(t)),
            Some(l) => E::Sub(b(l), b(t)),
        });
    }
    let mut lhs = lhs.expect("a term");
    if rng.chance(1, 3) {
        lhs = E::Add(b(lhs), b(rand_poly(rng, &[0], 2, false, c.lets.len())));
    }
    let pts = values_at(&lhs, &c, 9);
    let closed = interpolate(&pts);
    let closed = if rng.chance(3, 5) {
        closed
    } else {
        perturb(&closed, rng, 1)
    };
    c.lhs = lhs;
    c.rhs = e_of_poly(&closed, rng, false);
    if rng.chance(1, 2) {
        std::mem::swap(&mut c.lhs, &mut c.rhs);
    }
    // When values above 0, consistent with the polynomial or not.
    if !c.defs.is_empty() && rng.chance(1, 2) {
        let def_poly = interpolate(&values_at(&E::F(0, vec![n()]), &c, 9));
        let cval = rng.range_i64(1, 30);
        let mut v = eval_poly(&def_poly, Q::int(cval));
        if rng.chance(1, 3) {
            v = v.add(Q::int(1));
        }
        if v.is_int() {
            let vi = i64::try_from(v.floor()).expect("small");
            c.defs[0].whens.push((cval, lit(vi)));
        }
    }
    c
}

fn eval_poly(p: &P, x: Q) -> Q {
    let mut total = Q::zero();
    for (e, c) in p {
        total = total.add(c.mul(x.powi(i128::from(e[0])).expect("power")));
    }
    total
}

/// The item of a sum: a polynomial expression in `i` alone (its leaves that
/// would be the claim's variable become `i`).
fn replace_leaf_with_i(e: E, rng: &mut Rng) -> E {
    match e {
        E::Lit(..) if rng.chance(1, 2) => E::I,
        E::Var(_) => E::I,
        E::Neg(x) => E::Neg(b(replace_leaf_with_i(*x, rng))),
        E::Add(x, y) => E::Add(
            b(replace_leaf_with_i(*x, rng)),
            b(replace_leaf_with_i(*y, rng)),
        ),
        E::Sub(x, y) => E::Sub(
            b(replace_leaf_with_i(*x, rng)),
            b(replace_leaf_with_i(*y, rng)),
        ),
        E::Mul(x, y) => E::Mul(
            b(replace_leaf_with_i(*x, rng)),
            b(replace_leaf_with_i(*y, rng)),
        ),
        E::Pow(x, y) => E::Pow(b(replace_leaf_with_i(*x, rng)), y),
        E::Div(x, y) => E::Div(b(replace_leaf_with_i(*x, rng)), y),
        other => other,
    }
}

// -- Mutations just outside a shape --------------------------------------------

/// The first sub-expression for which `pick` is true, depth first.
fn find_mut<'a>(e: &'a mut E, pick: &dyn Fn(&E) -> bool) -> Option<&'a mut E> {
    if pick(e) {
        return Some(e);
    }
    match e {
        E::Neg(x) | E::Abs(x) => find_mut(x, pick),
        E::Add(x, y) | E::Sub(x, y) | E::Mul(x, y) | E::Pow(x, y) | E::Div(x, y) | E::Mod(x, y) => {
            if let Some(f) = find_mut(x, pick) {
                return Some(f);
            }
            find_mut(y, pick)
        }
        E::Sum(i, _, end) => {
            if let Some(f) = find_mut(i, pick) {
                return Some(f);
            }
            find_mut(end, pick)
        }
        E::F(_, args) => args.iter_mut().find_map(|a| find_mut(a, pick)),
        E::Lit(..) | E::Var(_) | E::I | E::Let(_) => None,
    }
}

fn one_var_side(c: &mut Claim) -> &mut E {
    if occurring_in(&c.lhs) {
        &mut c.lhs
    } else {
        &mut c.rhs
    }
}

fn occurring_in(e: &E) -> bool {
    let mut v = Vec::new();
    mentioned(e, &mut v);
    !v.is_empty()
}

fn wrap(e: &mut E, f: impl FnOnce(E) -> E) {
    let old = std::mem::replace(e, lit(0));
    *e = f(old);
}

/// A mutation of a claim of `form`, and the method whose shape it leaves.
fn mutate(rng: &mut Rng, form: &str, mut c: Claim) -> Option<(Claim, &'static str, &'static str)> {
    let occ = occurring(&c);
    let v = *occ.first()?;
    let var = || E::Var(v);
    let left = match form {
        "identity" => "identity",
        "remainder" => "remainder",
        "signs" => "signs",
        _ => "induction",
    };
    let what = match (form, rng.below(7)) {
        ("identity" | "signs", 6) => {
            c.op = Op::Ne;
            "a comparison with !="
        }
        ("identity" | "signs", 0) => {
            let m7 = || E::Mod(b(E::Var(v)), b(E::Lit(7, 0)));
            wrap(&mut c.lhs, |s| E::Add(b(s), b(m7())));
            wrap(&mut c.rhs, |s| E::Add(b(s), b(m7())));
            "a mod inside a polynomial side"
        }
        ("remainder", 5) => {
            if let E::Mod(p, _) = &mut c.lhs {
                wrap(p, |s| {
                    E::Add(b(s), b(E::Mod(b(E::Var(v)), b(E::Lit(3, 0)))))
                });
            }
            "a mod inside a polynomial side"
        }
        ("identity" | "signs", 1) => {
            wrap(&mut c.lhs, |s| E::Abs(b(s)));
            "a call"
        }
        ("identity", 2) => {
            let d = || E::Add(b(mul(var(), var())), b(lit(1)));
            wrap(&mut c.lhs, |s| E::Div(b(mul(s, d())), b(d())));
            "a division by a variable"
        }
        ("identity", 3) => {
            let d = || E::Add(b(mul(var(), var())), b(lit(1)));
            wrap(&mut c.lhs, |s| {
                mul(s, mul(E::Pow(b(d()), b(E::Neg(b(E::Lit(1, 0))))), d()))
            });
            "a negative exponent"
        }
        ("identity" | "signs", 4) => {
            if c.vars.len() >= 2 {
                return None;
            }
            c.vars.push((NAMES[1], Dom::Int));
            c.conds.push(Cond::Rem {
                var: c.vars.len() - 1,
                h: 2,
                r: 1,
            });
            "a condition on a variable not in the comparison"
        }
        ("identity", _) | ("signs", 5) => {
            c.conds.push(Cond::Cmp(var(), Op::Ge, lit(0)));
            "a condition that is not on a remainder"
        }
        ("remainder", 0) => {
            if let E::Mod(p, _) = &mut c.lhs {
                wrap(p, |s| mul(s, E::Lit(10, 1)));
            }
            "a decimal in a whole polynomial"
        }
        ("remainder", 1) => {
            let k = if rng.chance(1, 2) { 1 } else { 1001 };
            for side in [&mut c.lhs, &mut c.rhs] {
                if let E::Mod(_, kk) = side {
                    **kk = E::Lit(k, 0);
                }
            }
            "k = 1 or 1001"
        }
        ("remainder", 2) => {
            let h = rng.range_i64(2, 6);
            c.conds.push(Cond::Rem {
                var: v,
                h,
                r: h + rng.range_i64(0, 2),
            });
            "a condition with r >= h"
        }
        ("remainder", 3) => {
            if let E::Mod(p, _) = &mut c.lhs {
                wrap(p, |s| E::Div(b(mul(s, E::Lit(2, 0))), b(E::Lit(2, 0))));
            }
            "a division in a whole polynomial"
        }
        ("remainder", _) => {
            c.vars[v].1 = Dom::Number;
            c.conds
                .retain(|cd| !matches!(cd, Cond::Rem { var, .. } if *var == v));
            "a variable over Number"
        }
        ("signs", 2) => {
            let side = one_var_side(&mut c);
            wrap(side, |s| mul(s, E::Lit(10, 1)));
            "a decimal in a whole polynomial"
        }
        ("signs", _) => {
            c.vars[v].1 = if rng.chance(1, 2) {
                Dom::Number
            } else {
                Dom::Range(0, 30)
            };
            c.conds
                .retain(|cd| !matches!(cd, Cond::Rem { var, .. } if *var == v));
            "a variable over Number or a range"
        }
        (_, k) => return mutate_induction(rng, c, k).map(|(c, w)| (c, left, w)),
    };
    Some((c, left, what))
}

fn mutate_induction(rng: &mut Rng, mut c: Claim, k: u64) -> Option<(Claim, &'static str)> {
    let is_sum = |e: &E| matches!(e, E::Sum(..));
    let is_call = |e: &E| matches!(e, E::F(..));
    let has_sum = find_mut(&mut c.lhs.clone(), &is_sum).is_some()
        || find_mut(&mut c.rhs.clone(), &is_sum).is_some();
    let choice = if has_sum { k % 6 } else { 6 + k % 3 };
    let what = match choice {
        0 => {
            c.conds.push(Cond::Rem {
                var: 0,
                h: 2,
                r: rng.range_i64(0, 1),
            });
            "implies in an induction claim"
        }
        1 => {
            let s = find_mut(&mut c.lhs, &is_sum)?;
            if let E::Sum(_, _, end) = s {
                **end = E::Add(b(E::Var(0)), b(lit(1)));
            }
            "a sum whose range does not end in the variable"
        }
        2 => {
            let s = find_mut(&mut c.lhs, &is_sum)?;
            if let E::Sum(_, start, _) = s {
                *start = 2;
            }
            "a sum that starts at 2"
        }
        3 => {
            let s = find_mut(&mut c.lhs, &is_sum)?;
            wrap(s, |t| mul(E::Var(0), t));
            "a sum inside a product with the variable"
        }
        4 => {
            let s = find_mut(&mut c.lhs, &is_sum)?;
            wrap(s, |t| E::Pow(b(t), b(E::Lit(2, 0))));
            "a sum inside a power"
        }
        5 => {
            let s = find_mut(&mut c.lhs, &is_sum)?;
            wrap(s, |t| mul(E::Sum(b(E::I), 1, b(E::Var(0))), t));
            "a sum inside a product with another sum"
        }
        6 => {
            if c.defs.is_empty() {
                return None;
            }
            c.defs[0].second = true;
            for side in [&mut c.lhs, &mut c.rhs] {
                if let Some(E::F(_, args)) = find_mut(side, &is_call) {
                    args.push(lit(1));
                }
            }
            "a definition with a second parameter"
        }
        7 => {
            if c.defs.is_empty() {
                return None;
            }
            c.defs[0].other = match std::mem::replace(&mut c.defs[0].other, Other::Plus(lit(0))) {
                Other::Plus(q) | Other::PlusFirst(q) | Other::Minus(q) | Other::Two(q) => {
                    Other::Two(q)
                }
            };
            if !c.defs[0].whens.iter().any(|(w, _)| *w == 1) {
                c.defs[0].whens.push((1, lit(0)));
            }
            "a definition that steps by 2"
        }
        _ => {
            if c.defs.is_empty() {
                return None;
            }
            for side in [&mut c.lhs, &mut c.rhs] {
                if let Some(E::F(_, args)) = find_mut(side, &is_call) {
                    args[0] = E::Add(b(E::Var(0)), b(lit(1)));
                }
            }
            "a call whose argument is not the variable"
        }
    };
    Some((c, what))
}

// -- Running and checking ------------------------------------------------------

#[derive(Default)]
struct Stats {
    claims: u64,
    verdicts: BTreeMap<String, u64>,
    oracle_proved: u64,
    oracle_refuted: u64,
    mutations: BTreeMap<&'static str, u64>,
    left_proved_by_other: u64,
}

impl Stats {
    fn summary(&self, name: &str) -> String {
        format!(
            "{name}: {} claims; verdicts {:?}; {} proved verdicts checked over a large range, {} counterexamples checked again; mutations {:?}; {} mutated claims proved by another method",
            self.claims,
            self.verdicts,
            self.oracle_proved,
            self.oracle_refuted,
            self.mutations,
            self.left_proved_by_other
        )
    }
}

const ORACLE: Limits = Limits {
    steps: 400_000_000,
    memory_bytes: 1 << 34,
    tool_calls: 0,
    depth: 500,
    number_digits: 100_000,
};

fn uses_sum_or_call(c: &Claim) -> bool {
    !c.defs.is_empty() || {
        let mut l = c.lhs.clone();
        let mut r = c.rhs.clone();
        let s = |e: &E| matches!(e, E::Sum(..));
        find_mut(&mut l, &s).is_some() || find_mut(&mut r, &s).is_some()
    }
}

/// The binders of the oracle's `all`.
fn oracle_binders(c: &Claim) -> String {
    let small = uses_sum_or_call(c);
    let two = c.vars.len() > 1;
    c.vars
        .iter()
        .map(|(n, d)| match (d, two, small) {
            (_, _, true) => format!("{n} in 0..300"),
            (Dom::Nat, false, _) => format!("{n} in 0..10000"),
            (Dom::Int, false, _) => format!("{n} in -10000..10000"),
            (Dom::Number, false, _) => format!("{n} in [gk / 2 for gk in -200..200]"),
            (Dom::Nat, true, _) => format!("{n} in 0..100"),
            (Dom::Int, true, _) => format!("{n} in -50..50"),
            (Dom::Number, true, _) => format!("{n} in [gk / 2 for gk in -50..50]"),
            (Dom::Range(lo, hi), _, _) => format!("{n} in {lo}..{hi}"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn in_domain(v: &Value, d: Dom) -> bool {
    let Value::Number(r) = v else {
        return false;
    };
    match d {
        Dom::Nat => r.is_whole() && !r.is_negative(),
        Dom::Int => r.is_whole(),
        Dom::Number => true,
        Dom::Range(lo, hi) => r.is_whole() && r.to_i64().is_some_and(|x| (lo..=hi).contains(&x)),
    }
}

fn check_claim(c: &Claim, stats: &mut Stats, left: Option<&'static str>) -> Result<(), String> {
    let src = c.program();
    let expected = reference(c);
    let got = out(&src);
    stats.claims += 1;
    let key = match &expected {
        Ref::Proved(_) => format!("proved {}", expected.method().unwrap_or("?")),
        Ref::Refuted(_) => "refuted".to_string(),
        Ref::Unknown => "unknown".to_string(),
        Ref::Error => "error".to_string(),
        Ref::Unpredictable => "unpredictable".to_string(),
    };
    *stats.verdicts.entry(key).or_default() += 1;
    if expected == Ref::Error {
        if !(got.starts_with("error at") && got.contains("division by zero")) {
            return Err(format!("{src}\nexpected a division by zero, got:\n{got}"));
        }
        return Ok(());
    }
    if expected != Ref::Unpredictable && got != expected.text() {
        return Err(format!(
            "{src}\nexpected (reference):\n{}\ngot:\n{got}",
            expected.text()
        ));
    }
    // (4) the method whose shape the mutation left.
    if let (Some(m), Some(name)) = (left, expected.method())
        && m == name
        && !shape_holds(c, m)
    {
        return Err(format!("{src}\nproved by {m}, whose shape it left"));
    }
    if left.is_some() && expected.method().is_some() {
        stats.left_proved_by_other += 1;
    }
    let r = run_limits(&src, Limits::DEFAULT)?;
    match r.proves.first().map(|p| &p.verdict) {
        Some(Verdict::Proved(method)) => {
            // (2) soundness over a large range.
            let check = format!(
                "{}check all {}: {}\n",
                c.preamble(),
                oracle_binders(c),
                c.body_text()
            );
            let o = run_limits(&check, ORACLE)?;
            let text = crate::report::to_text(&o, &check);
            if !text.starts_with("check 1: true") {
                return Err(format!(
                    "{src}\nproved ({method:?}) but over a range:\n{text}"
                ));
            }
            stats.oracle_proved += 1;
        }
        Some(Verdict::Refuted(vals)) => {
            // (3) false at the counterexample, which lies in the domain.
            let mut binders = Vec::new();
            for ((name, v), (_, d)) in vals.iter().zip(&c.vars) {
                if !in_domain(v, *d) {
                    return Err(format!(
                        "{src}\ncounterexample {} outside its domain",
                        name.as_str()
                    ));
                }
                binders.push(format!(
                    "{} in [{}]",
                    name.as_str(),
                    v.answer_text(&r.types)
                ));
            }
            let check = format!(
                "{}check all {}: {}\n",
                c.preamble(),
                binders.join(", "),
                c.body_text()
            );
            let o = run_limits(&check, ORACLE)?;
            let text = crate::report::to_text(&o, &check);
            if !text.starts_with("check 1: false") {
                return Err(format!(
                    "{src}\nrefuted, but at the counterexample:\n{text}"
                ));
            }
            stats.oracle_refuted += 1;
        }
        Some(Verdict::Unknown) | None => {}
    }
    Ok(())
}

fn run_form(name: &str, seed: u64, cases: u32, gen_fn: fn(&mut Rng) -> Claim) -> Stats {
    let mut stats = Stats::default();
    property(name, seed, cases, |rng| {
        let c = gen_fn(rng);
        check_claim(&c, &mut stats, None)?;
        if let Some((m, left, what)) = mutate(rng, name, c) {
            *stats.mutations.entry(what).or_default() += 1;
            check_claim(&m, &mut stats, Some(left))?;
        }
        Ok(())
    });
    eprintln!("{}", stats.summary(name));
    stats
}

#[test]
fn generated_polynomial_identities() {
    let s = run_form("identity", 0x1d_e471, 600, gen_identity);
    assert!(s.verdicts.get("proved identity").copied().unwrap_or(0) > 100);
}

#[test]
fn generated_remainder_claims() {
    let s = run_form("remainder", 0x2e_3a1d, 600, gen_remainder);
    assert!(s.verdicts.get("proved remainder").copied().unwrap_or(0) > 100);
}

#[test]
fn generated_sign_claims() {
    let s = run_form("signs", 0x5_1645, 600, gen_signs);
    assert!(s.verdicts.get("proved signs").copied().unwrap_or(0) > 100);
}

#[test]
fn generated_induction_claims() {
    let s = run_form("induction", 0x14_d0c7, 600, gen_induction);
    assert!(s.verdicts.get("proved induction").copied().unwrap_or(0) > 100);
}

// -- The shapes added in 0.2.1 --------------------------------------------------

/// `c · x` for a coefficient `c`, written as a product, a quotient or a
/// decimal.
fn coef_term(rng: &mut Rng, c: Q, v: usize) -> E {
    let x = E::Var(v);
    if c == Q::int(1) && rng.chance(1, 2) {
        return x;
    }
    if !c.is_int() && rng.chance(1, 2) {
        let (n, d) = parts(c);
        return E::Div(b(mul(lit(n), x)), b(E::Lit(d, 0)));
    }
    if c == Q::new(1, 2) && rng.chance(1, 2) {
        return mul(E::Lit(5, 1), x);
    }
    mul(coef_e(c), x)
}

/// A random affine side in the claim's variables.
fn affine_side(rng: &mut Rng, nv: usize) -> E {
    let mut e = lit(rng.range_i64(-6, 6));
    for v in 0..nv {
        if rng.chance(2, 3) {
            let c = if rng.chance(1, 4) {
                Q::new(
                    i128::from(rng.range_i64(-5, 5)),
                    i128::from(rng.range_i64(2, 3)),
                )
            } else {
                Q::int(rng.range_i64(-3, 3))
            };
            if c.is_zero() {
                continue;
            }
            let t = coef_term(rng, c, v);
            e = if rng.chance(1, 2) {
                E::Add(b(e), b(t))
            } else {
                E::Add(b(t), b(e))
            };
        }
    }
    e
}

fn rand_op(rng: &mut Rng) -> Op {
    *rng.pick(&[Op::Eq, Op::Ne, Op::Lt, Op::Le, Op::Gt, Op::Ge])
}

/// Affine conditions and comparison over `Nat`, `Int`, `Number` and ranges
/// with literal ends; often true by construction (the comparison a sum of
/// positive multiples of the conditions).
fn gen_linear(rng: &mut Rng) -> Claim {
    let nv = if rng.chance(1, 2) { 1 } else { 2 };
    let mut vars = Vec::new();
    for k in 0..nv {
        let d = match rng.below(5) {
            0 => Dom::Nat,
            1 | 2 => Dom::Int,
            3 => Dom::Number,
            _ => {
                let lo = rng.range_i64(-5, 5);
                // Small enough with two variables for the search's share.
                let len = if nv == 1 {
                    rng.range_i64(30, 400)
                } else {
                    rng.range_i64(5, 40)
                };
                Dom::Range(lo, lo + len)
            }
        };
        vars.push((NAMES[k + 1], d));
    }
    let mut c = base_claim(vars);
    for _ in 0..rng.below(3) {
        let x = affine_side(rng, nv);
        let y = affine_side(rng, nv);
        c.conds.push(Cond::Cmp(x, rand_op(rng), y));
    }
    c.op = rand_op(rng);
    if rng.chance(1, 2) && !c.conds.is_empty() {
        // The comparison: a condition `x op y` scaled, the constant moved.
        let Some(Cond::Cmp(x, op, y)) = c.conds.first().cloned() else {
            unreachable!()
        };
        let k = rng.range_i64(1, 3);
        let shift = rng.range_i64(-2, 2);
        c.lhs = E::Add(b(mul(lit(k), x)), b(lit(shift)));
        c.rhs = mul(lit(k), y);
        c.op = if rng.chance(3, 4) { op } else { rand_op(rng) };
    } else {
        c.lhs = affine_side(rng, nv);
        c.rhs = affine_side(rng, nv);
    }
    c
}

/// Quadratic differences: sums of squares of affine forms, plus a constant,
/// over `Nat`, `Int` and `Number`.
fn gen_squares(rng: &mut Rng) -> Claim {
    let nv = if rng.chance(1, 2) { 1 } else { 2 };
    let doms: Vec<(&'static str, Dom)> = (0..nv)
        .map(|k| (NAMES[k + 1], *rng.pick(&[Dom::Nat, Dom::Int, Dom::Number])))
        .collect();
    let mut c = base_claim(doms);
    let mut d = P::new();
    for _ in 0..rng.range_i64(1, 2) {
        let mut l = p_const(Q::int(rng.range_i64(-3, 3)), nv);
        for v in 0..nv {
            l = p_add(&l, &p_scale(&p_var(v, nv), Q::int(rng.range_i64(-2, 2))));
        }
        d = p_add(&d, &p_mul(&l, &l));
    }
    let shift = *rng.pick(&[
        Q::int(0),
        Q::int(1),
        Q::int(-1),
        Q::new(1, 4),
        Q::new(-1, 4),
    ]);
    d = p_add(&d, &p_const(shift, nv));
    if rng.chance(1, 5) {
        // A linear term, which may leave the form semidefinite or not.
        d = p_add(&d, &p_scale(&p_var(0, nv), Q::int(rng.range_i64(-2, 2))));
    }
    // Split D = L - R between the sides.
    let mut l = P::new();
    let mut r = P::new();
    for (e, k) in &d {
        let t: P = [(e.clone(), *k)].into_iter().collect();
        if rng.chance(1, 2) {
            l = p_add(&l, &t);
        } else {
            r = p_add(&r, &p_scale(&t, Q::int(-1)));
        }
    }
    c.op = *rng.pick(&[Op::Ge, Op::Gt, Op::Le, Op::Lt]);
    let (big, small) = (e_of_poly(&l, rng, false), e_of_poly(&r, rng, false));
    if matches!(c.op, Op::Ge | Op::Gt) {
        c.lhs = big;
        c.rhs = small;
    } else {
        c.lhs = small;
        c.rhs = big;
    }
    c
}

/// Sign of terms with a bound `x >= c` or `x > c` (either way round).
fn gen_bounded(rng: &mut Rng) -> Claim {
    let mut c = gen_signs(rng);
    c.conds.clear();
    let v = 0;
    let bound = lit(rng.range_i64(-8, 25));
    c.conds.push(match rng.below(4) {
        0 => Cond::Cmp(E::Var(v), Op::Ge, bound),
        1 => Cond::Cmp(E::Var(v), Op::Gt, bound),
        2 => Cond::Cmp(bound, Op::Le, E::Var(v)),
        _ => Cond::Cmp(bound, Op::Lt, E::Var(v)),
    });
    c
}

/// Conditions and comparisons on remainders that the first shape does not
/// take: `!=`, a polynomial inside the condition, a remainder out of range.
fn gen_remainder_atoms(rng: &mut Rng) -> Claim {
    let mut c = gen_remainder(rng);
    let nv = c.vars.len();
    let vars: Vec<usize> = (0..nv).collect();
    let k = rng.range_i64(2, 6);
    let atom = |rng: &mut Rng| {
        let p = rand_poly(rng, &vars, 2, true, 0);
        Cond::Cmp(
            E::Mod(b(p), b(E::Lit(k, 0))),
            *rng.pick(&[Op::Eq, Op::Ne]),
            lit(rng.range_i64(-1, k)),
        )
    };
    match rng.below(3) {
        0 => c.op = Op::Ne,
        1 => c.conds.push(atom(rng)),
        _ => {
            c.conds.push(atom(rng));
            c.op = *rng.pick(&[Op::Eq, Op::Ne]);
        }
    }
    c
}

/// Claims false only at a literal or next to one.
fn gen_literal(rng: &mut Rng) -> Claim {
    let nv = if rng.chance(2, 3) { 1 } else { 2 };
    let doms: Vec<(&'static str, Dom)> = (0..nv)
        .map(|k| (NAMES[k + 1], *rng.pick(&[Dom::Nat, Dom::Int, Dom::Number])))
        .collect();
    let mut c = base_claim(doms);
    let l = if rng.chance(1, 2) {
        rng.range_i64(11, 60)
    } else {
        -rng.range_i64(11, 60)
    };
    let x = E::Var(0);
    match rng.below(4) {
        0 => {
            c.conds.push(Cond::Cmp(x.clone(), Op::Ge, lit(l)));
            c.op = Op::Ge;
            c.lhs = x;
            c.rhs = lit(l + rng.range_i64(0, 2));
        }
        1 => {
            c.op = Op::Ne;
            c.lhs = x;
            c.rhs = lit(l + rng.range_i64(-1, 1));
        }
        2 => {
            c.op = Op::Ne;
            c.lhs = E::Pow(b(x), b(E::Lit(2, 0)));
            c.rhs = lit(l * l);
        }
        _ => {
            c.op = *rng.pick(&[Op::Lt, Op::Le, Op::Ne]);
            c.lhs = rand_poly(rng, &[0], 2, true, 0);
            c.rhs = lit(l);
        }
    }
    c
}

/// A mutation of a claim of the newer forms, and the method whose shape it
/// leaves.
fn mutate_new(
    rng: &mut Rng,
    form: &str,
    mut c: Claim,
) -> Option<(Claim, &'static str, &'static str)> {
    let x = E::Var(0);
    Some(match form {
        "linear" => {
            let y = E::Var(c.vars.len() - 1);
            wrap(&mut c.lhs, |s| E::Add(b(s), b(mul(x, y))));
            (c, "linear", "a product of variables")
        }
        "squares" => {
            if rng.chance(1, 2) {
                wrap(&mut c.lhs, |s| {
                    E::Add(b(s), b(E::Pow(b(x), b(E::Lit(3, 0)))))
                });
                (c, "squares", "a cube")
            } else {
                c.conds.push(Cond::Cmp(x, Op::Ge, lit(0)));
                (c, "squares", "a condition")
            }
        }
        "bounded" => {
            if let Some(Cond::Cmp(_, op, _)) = c.conds.first_mut() {
                *op = Op::Le;
            }
            (c, "signs", "a bound from above")
        }
        _ => return None,
    })
}

fn run_new(name: &str, seed: u64, cases: u32, gen_fn: fn(&mut Rng) -> Claim) -> Stats {
    let mut stats = Stats::default();
    property(name, seed, cases, |rng| {
        let c = gen_fn(rng);
        check_claim(&c, &mut stats, None)?;
        if let Some((m, left, what)) = mutate_new(rng, name, c) {
            *stats.mutations.entry(what).or_default() += 1;
            check_claim(&m, &mut stats, Some(left))?;
        }
        Ok(())
    });
    eprintln!("{}", stats.summary(name));
    stats
}

fn count(s: &Stats, key: &str) -> u64 {
    s.verdicts.get(key).copied().unwrap_or(0)
}

#[test]
fn generated_linear_claims() {
    let s = run_new("linear", 0x11_9ea2, 500, gen_linear);
    assert!(count(&s, "proved linear") > 100, "{:?}", s.verdicts);
}

#[test]
fn generated_square_claims() {
    let s = run_new("squares", 0x50_5a7e, 500, gen_squares);
    assert!(count(&s, "proved squares") > 100, "{:?}", s.verdicts);
}

#[test]
fn generated_bounded_sign_claims() {
    let s = run_new("bounded", 0xb0_04d5, 500, gen_bounded);
    assert!(count(&s, "proved signs") > 60, "{:?}", s.verdicts);
}

#[test]
fn generated_remainder_atoms() {
    let s = run_new("atoms", 0xa7_0a5d, 400, gen_remainder_atoms);
    assert!(count(&s, "proved remainder") > 60, "{:?}", s.verdicts);
}

#[test]
fn generated_literal_counterexamples() {
    let s = run_new("literals", 0x11_7e4a, 400, gen_literal);
    assert!(count(&s, "refuted") > 150, "{:?}", s.verdicts);
}

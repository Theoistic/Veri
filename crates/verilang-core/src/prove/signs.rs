//! 5. Sign of terms (implementation guide section 6.8).
//!
//! A claim `v >= c implies C` (one bound on the only variable of `D`, `D` of
//! degree at least 2) is taken by [`bounded`]: the bound sets the start.
//!
//! The closed shape: the claim is `all …: C` or `all …: H implies C` with
//! conditions on remainders (`premise.rs`), each on a variable that occurs in
//! `C`; `C` is `P >= Q`, `P > Q`, `P <= Q` or `P < Q`, where `P` and `Q` are
//! whole polynomial expressions in the claim's variables, each variable that
//! occurs in `C` over `Nat` or `Int`.
//!
//! `D` is the side that must be at least zero, `P - Q` or `Q - P`, in
//! canonical form. A polynomial *passes* when no term has a negative
//! coefficient and, for a strict comparison, its constant term is positive.
//! Each variable over `Nat` that occurs in `D` gives one half, each over `Int`
//! two, `n >= 0` and `n < 0`; in the half `n < 0` the variable is replaced by
//! `-m - 1`. The method examines one polynomial per combination of halves,
//! or `D` itself when no variable occurs in it, and first looks for a start
//! for every half: the default (0, or -1 for `n < 0`) when the polynomial
//! passes; otherwise, when exactly one variable occurs in it, the first `c`
//! from 1 to 20 at which the polynomial with `m + c` for the variable passes,
//! giving the start `c` (or `-1 - c`). A half with no start, or a `D` with no
//! variable that does not pass, and the method does not apply. Otherwise it
//! checks by computation the values below the starts: 0 up to the start of
//! the half `n >= 0` minus 1, ascending, then -1 down to the start of the half
//! `n < 0`, that start excluded, descending. The first value at which the
//! whole claim is false gives `refuted`; else `proved`, with the starts that
//! are not the default.
//!
//! Decisions where the guide leaves a case open (the method then does not
//! apply):
//!
//! - A variable that occurs in `C` but not in `D` (it cancels) gives no half.
//!   When values must be checked by computation, the guide says what value
//!   such a variable takes only for a variable that does not occur in `C`;
//!   so when one exists and a value must be checked, the method does not
//!   apply.
//! - With more than one variable in `D`, a combination whose polynomial does
//!   not pass has no later start (the substitutions keep every variable in
//!   the polynomial, so it never has exactly one).

use crate::check::{CheckedExpr, CheckedKind, Slot};
use crate::eval::{Interp, Stop};
use crate::formula::{Poly, Symbol};
use crate::num::Rat;
use crate::syntax::ast::{BinaryOp, CompareOp};
use crate::value::Value;

use super::identity::occurring;
use super::premise::Premise;
use super::shape::{Ctx, build, compile, formula_outcome, signed_whole_literal, single_comparison};
use super::{Claim, Kind, Method, Verdict, check_at};

/// Whether `p` passes: no negative coefficient, and for a strict comparison a
/// positive constant term.
pub(super) fn passes(p: &Poly, strict: bool) -> bool {
    p.terms().all(|(_, c)| !c.is_negative()) && (!strict || p.constant_term() > Rat::zero())
}

/// `s + c`.
fn shifted(s: &Symbol, c: i64, interp: &mut Interp<'_>) -> Result<Option<Poly>, Stop> {
    formula_outcome(Poly::symbol(s.clone()).add(&Poly::constant(Rat::from_i64(c)), interp.budget()))
}

/// `-s - 1`.
fn negative_half(s: &Symbol, interp: &mut Interp<'_>) -> Result<Option<Poly>, Stop> {
    formula_outcome(
        Poly::constant(Rat::from_i64(-1)).sub(&Poly::symbol(s.clone()), interp.budget()),
    )
}

/// `p` with `s` replaced by `q`.
fn substitute(
    p: &Poly,
    s: &Symbol,
    q: &Poly,
    interp: &mut Interp<'_>,
) -> Result<Option<Poly>, Stop> {
    formula_outcome(p.substitute(s, q, interp.budget()))
}

/// The start found for a half: 0 or a later start `c` (the variable replaced
/// by `m + c`).
enum Start {
    Default,
    Later(i64),
    None,
}

/// The start of the polynomial examined for one combination of halves.
fn start_of(p: &Poly, strict: bool, interp: &mut Interp<'_>) -> Result<Option<Start>, Stop> {
    if passes(p, strict) {
        return Ok(Some(Start::Default));
    }
    let syms = p.symbols();
    let mut it = syms.iter();
    let (Some(s), None) = (it.next(), it.next()) else {
        return Ok(Some(Start::None));
    };
    for c in 1..=20i64 {
        let Some(q) = shifted(s, c, interp)? else {
            return Ok(None);
        };
        let Some(moved) = substitute(p, s, &q, interp)? else {
            return Ok(None);
        };
        if passes(&moved, strict) {
            return Ok(Some(Start::Later(c)));
        }
    }
    Ok(Some(Start::None))
}

/// Sign of terms: `proved` or `refuted`, or no verdict.
pub(super) fn signs(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
    premise: &Premise<'_>,
) -> Result<Option<Verdict>, Stop> {
    let Premise::Shaped { c, .. } = premise else {
        return bounded(interp, claim);
    };
    let Some((lhs, op, rhs)) = single_comparison(c) else {
        return Ok(None);
    };
    let (pos_side, strict) = match op {
        CompareOp::Ge => (true, false),
        CompareOp::Gt => (true, true),
        CompareOp::Le => (false, false),
        CompareOp::Lt => (false, true),
        CompareOp::Eq | CompareOp::Ne => return Ok(None),
    };
    let Some(vars) = occurring(claim, premise, c) else {
        return Ok(None);
    };
    let mut in_c: Vec<usize> = Vec::with_capacity(vars.len());
    for (slot, _) in &vars {
        let Some(i) = claim.var_of(*slot) else {
            return Ok(None);
        };
        if !matches!(
            claim.vars.get(i).map(|v| v.kind),
            Some(Kind::Nat | Kind::Int)
        ) {
            return Ok(None);
        }
        in_c.push(i);
    }
    let all = claim.slots();
    let ctx = Ctx {
        vars: &vars,
        forbidden: &all,
        lets: true,
        whole: true,
    };
    let (Some(cp), Some(cq)) = (compile(lhs, &ctx, interp), compile(rhs, &ctx, interp)) else {
        return Ok(None);
    };
    let Some(p) = build(&cp, interp.budget())? else {
        return Ok(None);
    };
    let Some(q) = build(&cq, interp.budget())? else {
        return Ok(None);
    };
    let d = if pos_side {
        formula_outcome(p.sub(&q, interp.budget()))?
    } else {
        formula_outcome(q.sub(&p, interp.budget()))?
    };
    let Some(d) = d else {
        return Ok(None);
    };
    // The variables that occur in D, in the claim's order, with their halves.
    let syms = d.symbols();
    let in_d: Vec<(usize, Slot, Symbol, bool)> = vars
        .iter()
        .filter(|(_, s)| syms.contains(s))
        .filter_map(|(slot, s)| {
            let i = claim.var_of(*slot)?;
            let int = claim.vars.get(i)?.kind == Kind::Int;
            Some((i, *slot, s.clone(), int))
        })
        .collect();
    if in_d.is_empty() {
        return Ok(
            passes(&d, strict).then_some(Verdict::Proved(Method::Signs { from: Vec::new() }))
        );
    }
    // Every combination of halves; `negative[j]` is the half of in_d[j].
    let mut starts_pos: Option<i64> = None;
    let mut starts_neg: Option<i64> = None;
    let mut negative = vec![false; in_d.len()];
    loop {
        let mut examined = d.clone();
        for ((_, _, s, _), neg) in in_d.iter().zip(&negative) {
            if *neg {
                let Some(q) = negative_half(s, interp)? else {
                    return Ok(None);
                };
                let Some(next) = substitute(&examined, s, &q, interp)? else {
                    return Ok(None);
                };
                examined = next;
            }
        }
        let start = match start_of(&examined, strict, interp)? {
            None | Some(Start::None) => return Ok(None),
            Some(Start::Default) => 0,
            Some(Start::Later(c)) => {
                if in_d.len() != 1 {
                    return Ok(None);
                }
                c
            }
        };
        if in_d.len() == 1 {
            if negative.first().copied().unwrap_or(false) {
                starts_neg = Some(start);
            } else {
                starts_pos = Some(start);
            }
        }
        // The next combination, the last variable changing fastest: the last
        // variable over Int still in its half n >= 0 moves to n < 0, and the
        // variables after it go back to n >= 0.
        let next = (0..in_d.len()).rev().find(|k| {
            in_d.get(*k).is_some_and(|x| x.3) && !negative.get(*k).copied().unwrap_or(true)
        });
        let Some(k) = next else {
            break;
        };
        for (j, n) in negative.iter_mut().enumerate().skip(k) {
            *n = j == k;
        }
    }
    if in_d.len() != 1 {
        // Every half starts at its default: nothing is below a start.
        return Ok(Some(Verdict::Proved(Method::Signs { from: Vec::new() })));
    }
    let Some((ix, _, _, _)) = in_d.first() else {
        return Ok(None);
    };
    let ix = *ix;
    let pos = starts_pos.unwrap_or(0);
    // The half n < 0 with the later start c starts at -1 - c.
    let neg = starts_neg.map(|c| -1 - c);
    let mut values: Vec<i64> = (0..pos).collect();
    if let Some(s) = neg {
        values.extend(((s + 1)..=-1).rev());
    }
    if !values.is_empty() && in_c.iter().any(|i| *i != ix) {
        // A variable occurs in C but not in D: its value is not given.
        return Ok(None);
    }
    for v in values {
        let mut given: Vec<Option<Value>> = vec![None; claim.vars.len()];
        if let Some(g) = given.get_mut(ix) {
            *g = Some(Value::int(v));
        }
        if let Some(case) = check_at(interp, claim, &given)? {
            return Ok(Some(Verdict::Refuted(case)));
        }
    }
    let name = claim
        .vars
        .get(ix)
        .map(|v| v.name.clone())
        .ok_or_else(|| super::internal("a variable outside the claim"))?;
    let mut from = Vec::new();
    if pos != 0 {
        from.push((name.clone(), i32::try_from(pos).unwrap_or(i32::MAX)));
    }
    if let Some(s) = neg
        && s != -1
    {
        from.push((name, i32::try_from(s).unwrap_or(i32::MIN)));
    }
    Ok(Some(Verdict::Proved(Method::Signs { from })))
}

/// `v >= c`, `v > c`, `c <= v` or `c < v` with `v` a variable of the claim
/// over `Nat` or `Int` and `c` a whole-number literal: the variable and the
/// least whole value that meets it.
fn bound(claim: &Claim<'_>, e: &CheckedExpr) -> Option<(usize, i64)> {
    let (l, op, r) = single_comparison(e)?;
    let (v, c, strict) = match (&l.kind, op, &r.kind) {
        (CheckedKind::Local(s), CompareOp::Ge | CompareOp::Gt, _) => (*s, r, op == CompareOp::Gt),
        (_, CompareOp::Le | CompareOp::Lt, CheckedKind::Local(s)) => (*s, l, op == CompareOp::Lt),
        _ => return None,
    };
    let i = claim.var_of(v)?;
    let kind = claim.vars.get(i)?.kind;
    if !matches!(kind, Kind::Nat | Kind::Int) {
        return None;
    }
    let mut start = signed_whole_literal(c)?.to_int()?.to_i64()?;
    if strict {
        start = start.checked_add(1)?;
    }
    if kind == Kind::Nat {
        start = start.max(0);
    }
    // The start is printed as a 32-bit number, and later starts add 20.
    (i32::try_from(start).ok()? < i32::MAX - 20).then_some((i, start))
}

/// Sign of terms with a bound: the claim is `all …: v >= c implies C` (or
/// `v > c`, `c <= v`, `c < v`), `v` over `Nat` or `Int`, `c` a whole-number
/// literal, `C` as in the shape above, and `v` the only variable of `D`.
/// The bound sets the start `s` (`c`, or `c + 1` for a strict bound, and
/// not below 0 over `Nat`); below it the condition is false and the claim
/// holds. The first `t` from 0 to 20 at which `D` with `m + s + t` for `v`
/// passes gives the start `s + t`; the values from `s` to the start minus 1
/// are checked by computation, ascending. The detail names the start when
/// it is not 0. `D` must have degree at least 2.
fn bounded(interp: &mut Interp<'_>, claim: &Claim<'_>) -> Result<Option<Verdict>, Stop> {
    let CheckedKind::Binary {
        op: BinaryOp::Implies,
        lhs: h,
        rhs: c,
        ..
    } = &claim.body.kind
    else {
        return Ok(None);
    };
    let Some((ix, s)) = bound(claim, h) else {
        return Ok(None);
    };
    let Some((lhs, op, rhs)) = single_comparison(c) else {
        return Ok(None);
    };
    let (pos_side, strict) = match op {
        CompareOp::Ge => (true, false),
        CompareOp::Gt => (true, true),
        CompareOp::Le => (false, false),
        CompareOp::Lt => (false, true),
        CompareOp::Eq | CompareOp::Ne => return Ok(None),
    };
    let none = Premise::Shaped {
        conds: Vec::new(),
        c,
    };
    let Some(vars) = occurring(claim, &none, c) else {
        return Ok(None);
    };
    let mut in_c = Vec::with_capacity(vars.len());
    for (slot, _) in &vars {
        let Some(i) = claim.var_of(*slot) else {
            return Ok(None);
        };
        if !matches!(
            claim.vars.get(i).map(|v| v.kind),
            Some(Kind::Nat | Kind::Int)
        ) {
            return Ok(None);
        }
        in_c.push(i);
    }
    let all = claim.slots();
    let ctx = Ctx {
        vars: &vars,
        forbidden: &all,
        lets: true,
        whole: true,
    };
    let (Some(cp), Some(cq)) = (compile(lhs, &ctx, interp), compile(rhs, &ctx, interp)) else {
        return Ok(None);
    };
    let Some(p) = build(&cp, interp.budget())? else {
        return Ok(None);
    };
    let Some(q) = build(&cq, interp.budget())? else {
        return Ok(None);
    };
    let d = if pos_side {
        formula_outcome(p.sub(&q, interp.budget()))?
    } else {
        formula_outcome(q.sub(&p, interp.budget()))?
    };
    let Some(d) = d else {
        return Ok(None);
    };
    let Some(var) = claim.vars.get(ix) else {
        return Ok(None);
    };
    let sym = super::shape::symbol_of(var.slot);
    let syms = d.symbols();
    // An affine `D` is left to linear constraints, which proved such claims
    // before this route existed.
    if syms.len() != 1 || !syms.contains(&sym) || d.terms().all(|(m, _)| m.degree() < 2) {
        return Ok(None);
    }
    let mut start = None;
    for t in 0..=20i64 {
        let Some(q) = shifted(&sym, s + t, interp)? else {
            return Ok(None);
        };
        let Some(moved) = substitute(&d, &sym, &q, interp)? else {
            return Ok(None);
        };
        if passes(&moved, strict) {
            start = Some(s + t);
            break;
        }
    }
    let Some(start) = start else {
        return Ok(None);
    };
    if start > s && in_c.iter().any(|i| *i != ix) {
        // A variable occurs in C but not in D: its value is not given.
        return Ok(None);
    }
    for v in s..start {
        let mut given: Vec<Option<Value>> = vec![None; claim.vars.len()];
        if let Some(g) = given.get_mut(ix) {
            *g = Some(Value::int(v));
        }
        if let Some(case) = check_at(interp, claim, &given)? {
            return Ok(Some(Verdict::Refuted(case)));
        }
    }
    let from = if start == 0 {
        Vec::new()
    } else {
        vec![(var.name.clone(), i32::try_from(start).unwrap_or(i32::MAX))]
    };
    Ok(Some(Verdict::Proved(Method::Signs { from })))
}

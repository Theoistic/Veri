//! 6. Induction (implementation guide section 6.8).
//!
//! The closed shape: the claim has one variable and is `all n in Nat: L = R`,
//! with no conditions. `L` and `R` are built as polynomial expressions in
//! `n`, except that they may also contain, any number of times, two forms:
//!
//! - a sum `sum([p for i in a..n])`, the range ending in exactly the claim's
//!   variable, `a` a whole-number literal no greater than 1, `p` a polynomial
//!   expression in `i` alone (the checker makes `i` a fresh name: a binder
//!   cannot hide an outer name, grammar.md section 3);
//! - a call `f(n)`, the claim's variable itself as the argument, `f` an
//!   eligible definition: one parameter of type `Nat`, the result type
//!   `Number`, `when` clauses `when n is c: v` with `c` a whole-number literal
//!   that is not negative and `v` a literal number, one of them for 0, and an
//!   `otherwise` clause `f(n - 1) + q`, `q + f(n - 1)` or `f(n - 1) - q`, with
//!   `q` a polynomial expression in `n`.
//!
//! Each occurs only as a term that is added or subtracted, which may be
//! negated and multiplied or divided by a literal number. The recogniser:
//! `L` is split at its `+` and `-` (each part keeping its sign); a part that
//! is such a term, after taking off any number of `-`, `* literal`,
//! `literal *` and `/ literal` around it, is a sum or call term with that
//! coefficient; every other part must be a polynomial expression in `n`, and
//! a polynomial expression contains no call at all. So a sum or call inside
//! a product with anything but a literal, inside a power, inside another
//! sum, or under a `-` before a bracket that holds more than the term, is
//! outside the shape.
//!
//! The step is tested first: `L(n + 1) - L(n)` and `R(n + 1) - R(n)`, where
//! the difference of a sum is `p` at `n + 1`, the difference of a call is the
//! difference of `f` (`q` at `n + 1`, or its negative for `f(n - 1) - q`),
//! each times its term's coefficient, and the polynomial parts are shifted in
//! canonical form. Unequal canonical forms: no verdict, no value checked.
//! Otherwise the base cases, `n = 0` and every `when` value of the eligible
//! definitions in the claim, are checked by computation in ascending order;
//! the first false gives `refuted`, else `proved`.
//!
//! Decisions where the guide leaves a case open (the method then does not
//! apply): `-(sum(…) + n)`, a minus before a bracket that holds more than the
//! term, is not one of the listed term forms, although its difference is
//! linear; the spelling of a `when` pattern is read from the syntax tree, and
//! `when n is 2.0` is not a whole-number literal; the `1` of `f(n - 1)` is a
//! plain whole-number literal.

use crate::check::{
    Callee, CheckedDefine, CheckedExpr, CheckedKind, DefineBody, DefineId, Domain, Slot,
};
use crate::eval::{Interp, Stop};
use crate::formula::{Poly, Symbol};
use crate::num::Rat;
use crate::syntax::ast::{self, BinaryOp, CompareOp, UnaryOp};
use crate::types::Type;
use crate::value::Value;

use super::premise::Premise;
use super::shape::{
    Ctx, Instr, Spelling, build, compile, formula_outcome, literal_number, signed_whole_literal,
    single_comparison, spelling, symbol_of, whole_literal,
};
use super::{Claim, Kind, Method, Verdict, check_at};

/// A sum or call term.
enum Special<'e> {
    /// `sum([item for i in a..n])`.
    Sum { item: &'e CheckedExpr, i: Slot },
    /// `f(n)`.
    Call(DefineId),
}

/// One side, split into its polynomial parts and its sum and call terms,
/// each with its coefficient.
#[derive(Default)]
struct Side<'e> {
    polys: Vec<(Rat, &'e CheckedExpr)>,
    specials: Vec<(Rat, Special<'e>)>,
}

/// The sum or call term `e` is, if it is one.
fn special(e: &CheckedExpr, n: Slot) -> Option<Special<'_>> {
    let CheckedKind::Call(call) = &e.kind else {
        return None;
    };
    let [arg] = call.args.as_slice() else {
        return None;
    };
    match call.callee {
        Callee::Define(id) => {
            matches!(arg.expr.kind, CheckedKind::Local(s) if s == n).then_some(Special::Call(id))
        }
        Callee::Library { .. } => {
            if call.callee.function().map(|f| f.name) != Some("sum") {
                return None;
            }
            let CheckedKind::Build {
                item,
                binders,
                filter: None,
            } = &arg.expr.kind
            else {
                return None;
            };
            let [binder] = binders.as_slice() else {
                return None;
            };
            let [bound] = binder.names.as_slice() else {
                return None;
            };
            let Domain::Expr(range) = &binder.domain else {
                return None;
            };
            let CheckedKind::Range { lo, hi, .. } = &range.kind else {
                return None;
            };
            let a = signed_whole_literal(lo)?;
            if a > Rat::one() {
                return None;
            }
            if !matches!(hi.kind, CheckedKind::Local(s) if s == n) {
                return None;
            }
            Some(Special::Sum {
                item,
                i: bound.slot,
            })
        }
        Callee::Tool(_) => None,
    }
}

/// The term `e` with its coefficient, when taking off `-`, `* literal`,
/// `literal *` and `/ literal` leaves a sum or call term.
fn peel(mut e: &CheckedExpr, mut coef: Rat, n: Slot) -> Option<(Rat, Special<'_>)> {
    loop {
        if let Some(sp) = special(e, n) {
            return Some((coef, sp));
        }
        match &e.kind {
            CheckedKind::Unary {
                op: UnaryOp::Neg,
                arg,
                ..
            } => {
                coef = coef.neg();
                e = arg;
            }
            CheckedKind::Binary {
                op: BinaryOp::Mul,
                lhs,
                rhs,
                ..
            } => {
                if let Some(c) = literal_number(lhs) {
                    coef = &coef * &c;
                    e = rhs;
                } else {
                    let c = literal_number(rhs)?;
                    coef = &coef * &c;
                    e = lhs;
                }
            }
            CheckedKind::Binary {
                op: BinaryOp::Div,
                lhs,
                rhs,
                ..
            } => {
                let c = literal_number(rhs)?;
                coef = coef.checked_div(&c).ok()?;
                e = lhs;
            }
            _ => return None,
        }
    }
}

/// Splits a side at its `+` and `-`.
fn split(e: &CheckedExpr, n: Slot) -> Side<'_> {
    let mut side = Side::default();
    let mut stack = vec![(e, Rat::one())];
    while let Some((x, coef)) = stack.pop() {
        match &x.kind {
            CheckedKind::Binary {
                op: BinaryOp::Add,
                lhs,
                rhs,
                ..
            } => {
                stack.push((rhs, coef.clone()));
                stack.push((lhs, coef));
            }
            CheckedKind::Binary {
                op: BinaryOp::Sub,
                lhs,
                rhs,
                ..
            } => {
                stack.push((rhs, coef.neg()));
                stack.push((lhs, coef));
            }
            _ => match peel(x, coef.clone(), n) {
                Some((c, sp)) => side.specials.push((c, sp)),
                None => side.polys.push((coef, x)),
            },
        }
    }
    side
}

/// An eligible definition: its `when` values, the code of `q` (the parameter
/// standing for the claim's variable) and whether the clause subtracts `q`.
struct Eligible {
    whens: Vec<Rat>,
    q: Vec<Instr>,
    minus: bool,
}

/// `f(n - 1)`: a call of definition `id` with its parameter minus the
/// whole-number literal 1.
fn recursive_call(e: &CheckedExpr, id: DefineId, param: Slot) -> bool {
    let CheckedKind::Call(call) = &e.kind else {
        return false;
    };
    if call.callee != Callee::Define(id) {
        return false;
    }
    let [arg] = call.args.as_slice() else {
        return false;
    };
    let CheckedKind::Binary {
        op: BinaryOp::Sub,
        lhs,
        rhs,
        ..
    } = &arg.expr.kind
    else {
        return false;
    };
    matches!(lhs.kind, CheckedKind::Local(s) if s == param)
        && whole_literal(rhs).is_some_and(Rat::is_one)
}

/// The spelling of the pattern of a `when` clause, read from the syntax tree:
/// `(negative, text)`.
fn pattern_text(
    def: &CheckedDefine,
    at: crate::syntax::Span,
    tree: &ast::Program,
) -> Option<(bool, String)> {
    for st in &tree.statements {
        let ast::Stmt::Define(d) = &st.stmt.kind else {
            continue;
        };
        if st.stmt.span.start != def.span.start {
            continue;
        }
        let ast::DefineBody::Clauses { whens, .. } = &d.body else {
            return None;
        };
        for w in whens {
            if w.pattern.span == at {
                return match &w.pattern.kind {
                    ast::Pattern::Number { negative, text } => Some((*negative, text.to_string())),
                    _ => None,
                };
            }
        }
    }
    None
}

/// The definition `id` read as an eligible definition, or `None`.
fn eligible(interp: &Interp<'_>, id: DefineId, n: &Symbol) -> Option<Eligible> {
    let program = interp.program();
    let def = program.define(id)?;
    let [param] = def.params.as_slice() else {
        return None;
    };
    if param.ty != Type::Nat || def.result != Type::Number {
        return None;
    }
    let DefineBody::Clauses {
        whens,
        otherwise: Some(otherwise),
    } = &def.body
    else {
        return None;
    };
    let mut values = Vec::with_capacity(whens.len());
    for w in whens {
        if w.param != 0 {
            return None;
        }
        let Value::Number(c) = &w.pattern else {
            return None;
        };
        if !c.is_whole() || c.is_negative() {
            return None;
        }
        // The value is not negative (above); the digits are a whole number.
        let (_, text) = pattern_text(def, w.pattern_span, &program.tree)?;
        if spelling(&text) != Spelling::Whole {
            return None;
        }
        literal_number(&w.value.expr)?;
        values.push(c.clone());
    }
    if !values.iter().any(Rat::is_zero) {
        return None;
    }
    let (q, minus) = match &otherwise.expr.kind {
        CheckedKind::Binary {
            op: BinaryOp::Add,
            lhs,
            rhs,
            ..
        } => {
            if recursive_call(lhs, id, param.slot) {
                (&**rhs, false)
            } else if recursive_call(rhs, id, param.slot) {
                (&**lhs, false)
            } else {
                return None;
            }
        }
        CheckedKind::Binary {
            op: BinaryOp::Sub,
            lhs,
            rhs,
            ..
        } if recursive_call(lhs, id, param.slot) => (&**rhs, true),
        _ => return None,
    };
    let vars = [(param.slot, n.clone())];
    let ctx = Ctx {
        vars: &vars,
        forbidden: &[],
        lets: false,
        whole: false,
    };
    let q = compile(q, &ctx, interp)?;
    Some(Eligible {
        whens: values,
        q,
        minus,
    })
}

/// One side read: its polynomial parts' code and its terms, each term with
/// the code of its difference before shifting (`p` in `i`, or `q` in `n`).
struct Read {
    polys: Vec<(Rat, Vec<Instr>)>,
    /// (coefficient, code, the symbol to replace by `n + 1`, negate).
    terms: Vec<(Rat, Vec<Instr>, Symbol, bool)>,
    whens: Vec<Rat>,
}

fn read_side(interp: &Interp<'_>, e: &CheckedExpr, n: Slot, n_sym: &Symbol) -> Option<Read> {
    let side = split(e, n);
    let mut out = Read {
        polys: Vec::new(),
        terms: Vec::new(),
        whens: Vec::new(),
    };
    let vars = [(n, n_sym.clone())];
    let ctx = Ctx {
        vars: &vars,
        forbidden: &[],
        lets: true,
        whole: false,
    };
    for (coef, x) in side.polys {
        out.polys.push((coef, compile(x, &ctx, interp)?));
    }
    for (coef, sp) in side.specials {
        match sp {
            Special::Sum { item, i } => {
                let i_sym = symbol_of(i);
                let vars = [(i, i_sym.clone())];
                let forbidden = [n];
                let ctx = Ctx {
                    vars: &vars,
                    forbidden: &forbidden,
                    lets: true,
                    whole: false,
                };
                out.terms
                    .push((coef, compile(item, &ctx, interp)?, i_sym, false));
            }
            Special::Call(id) => {
                let el = eligible(interp, id, n_sym)?;
                out.whens.extend(el.whens);
                out.terms.push((coef, el.q, n_sym.clone(), el.minus));
            }
        }
    }
    Some(out)
}

/// `X(n + 1) - X(n)` of a side, in canonical form; `None` when a polynomial
/// cannot be computed.
fn difference(interp: &mut Interp<'_>, side: &Read, n_sym: &Symbol) -> Result<Option<Poly>, Stop> {
    let Some(next) = formula_outcome(
        Poly::symbol(n_sym.clone()).add(&Poly::constant(Rat::one()), interp.budget()),
    )?
    else {
        return Ok(None);
    };
    let mut polys = Poly::zero();
    for (coef, code) in &side.polys {
        let Some(p) = build(code, interp.budget())? else {
            return Ok(None);
        };
        let Some(sum) = formula_outcome(
            p.scale(coef, interp.budget())
                .and_then(|s| polys.add(&s, interp.budget())),
        )?
        else {
            return Ok(None);
        };
        polys = sum;
    }
    let Some(mut total) = formula_outcome(
        polys
            .substitute(n_sym, &next, interp.budget())
            .and_then(|shifted| shifted.sub(&polys, interp.budget())),
    )?
    else {
        return Ok(None);
    };
    for (coef, code, sym, minus) in &side.terms {
        let Some(p) = build(code, interp.budget())? else {
            return Ok(None);
        };
        let c = if *minus { coef.neg() } else { coef.clone() };
        let Some(next_total) = formula_outcome(
            p.substitute(sym, &next, interp.budget())
                .and_then(|d| d.scale(&c, interp.budget()))
                .and_then(|d| total.add(&d, interp.budget())),
        )?
        else {
            return Ok(None);
        };
        total = next_total;
    }
    Ok(Some(total))
}

/// Induction: `proved` or `refuted`, or no verdict.
pub(super) fn induction(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
    premise: &Premise<'_>,
) -> Result<Option<Verdict>, Stop> {
    let [var] = claim.vars.as_slice() else {
        return Ok(None);
    };
    if var.kind != Kind::Nat {
        return Ok(None);
    }
    // No conditions: a claim that uses `implies` is not induction's.
    let Premise::Shaped { conds, c } = premise else {
        return Ok(None);
    };
    let implies = matches!(
        claim.body.kind,
        CheckedKind::Binary {
            op: BinaryOp::Implies,
            ..
        }
    );
    if !conds.is_empty() || implies {
        return Ok(None);
    }
    let Some((l, CompareOp::Eq, r)) = single_comparison(c) else {
        return Ok(None);
    };
    let n_sym = symbol_of(var.slot);
    let (Some(left), Some(right)) = (
        read_side(interp, l, var.slot, &n_sym),
        read_side(interp, r, var.slot, &n_sym),
    ) else {
        return Ok(None);
    };
    let Some(dl) = difference(interp, &left, &n_sym)? else {
        return Ok(None);
    };
    let Some(dr) = difference(interp, &right, &n_sym)? else {
        return Ok(None);
    };
    if dl != dr {
        return Ok(None);
    }
    let mut bases: Vec<Rat> = vec![Rat::zero()];
    bases.extend(left.whens.iter().cloned());
    bases.extend(right.whens.iter().cloned());
    bases.sort();
    bases.dedup();
    for b in bases {
        if let Some(case) = check_at(interp, claim, &[Some(Value::Number(b))])? {
            return Ok(Some(Verdict::Refuted(case)));
        }
    }
    Ok(Some(Verdict::Proved(Method::Induction {
        variable: var.name.clone(),
    })))
}

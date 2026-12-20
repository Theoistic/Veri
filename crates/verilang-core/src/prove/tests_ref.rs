//! A second, independent `prove`, written from implementation guide section
//! 6.8 over a tiny expression type of its own, for comparison on generated
//! claims.
//!
//! Nothing here uses the module under test or `formula/`: numbers are
//! fractions of `i128` (overflow is a test failure), polynomials are
//! dictionaries from exponent vectors to coefficients, expanded by brute
//! force, and shapes are recognised by recursion over [`E`]. A claim renders
//! to Veri source text; the reference gives the text the program must print.

use std::collections::BTreeMap;
use std::fmt::Write as _;

// -- Fractions ----------------------------------------------------------------

/// An exact fraction, reduced, the denominator positive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Q {
    n: i128,
    d: i128,
}

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

impl Q {
    pub(super) fn new(n: i128, d: i128) -> Q {
        assert!(d != 0, "zero denominator");
        let g = gcd(n, d).max(1);
        let s = if d < 0 { -1 } else { 1 };
        Q {
            n: s * n / g,
            d: s * d / g,
        }
    }
    pub(super) fn int(n: i64) -> Q {
        Q::new(i128::from(n), 1)
    }
    pub(super) fn zero() -> Q {
        Q::int(0)
    }
    /// The numerator and the denominator.
    pub(super) fn parts(self) -> (i128, i128) {
        (self.n, self.d)
    }
    pub(super) fn is_zero(self) -> bool {
        self.n == 0
    }
    pub(super) fn is_int(self) -> bool {
        self.d == 1
    }
    pub(super) fn is_neg(self) -> bool {
        self.n < 0
    }
    pub(super) fn add(self, o: Q) -> Q {
        let n = self
            .n
            .checked_mul(o.d)
            .and_then(|a| o.n.checked_mul(self.d).and_then(|b| a.checked_add(b)))
            .expect("overflow");
        Q::new(n, self.d.checked_mul(o.d).expect("overflow"))
    }
    pub(super) fn neg(self) -> Q {
        Q::new(-self.n, self.d)
    }
    pub(super) fn sub(self, o: Q) -> Q {
        self.add(o.neg())
    }
    pub(super) fn mul(self, o: Q) -> Q {
        let g1 = gcd(self.n, o.d).max(1);
        let g2 = gcd(o.n, self.d).max(1);
        Q::new(
            (self.n / g1).checked_mul(o.n / g2).expect("overflow"),
            (self.d / g2).checked_mul(o.d / g1).expect("overflow"),
        )
    }
    pub(super) fn div(self, o: Q) -> Option<Q> {
        if o.is_zero() {
            return None;
        }
        Some(self.mul(Q::new(o.d, o.n)))
    }
    pub(super) fn floor(self) -> i128 {
        self.n.div_euclid(self.d)
    }
    /// `self mod k`, rounding the quotient towards negative infinity.
    pub(super) fn modulo(self, k: Q) -> Option<Q> {
        let q = self.div(k)?;
        Some(self.sub(k.mul(Q::new(q.floor(), 1))))
    }
    pub(super) fn powi(self, e: i128) -> Option<Q> {
        if e < 0 {
            return Q::new(1, 1).div(self.powi(-e)?);
        }
        let mut r = Q::int(1);
        for _ in 0..e {
            r = r.mul(self);
        }
        Some(r)
    }
    pub(super) fn text(self) -> String {
        if self.d == 1 {
            return self.n.to_string();
        }
        assert_eq!(self.d, 2, "only halves are printed here");
        let sign = if self.n < 0 { "-" } else { "" };
        let m = self.n.abs();
        format!("{sign}{}.5", m / 2)
    }
}

impl PartialOrd for Q {
    fn partial_cmp(&self, o: &Q) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Q {
    fn cmp(&self, o: &Q) -> std::cmp::Ordering {
        (self.n * o.d).cmp(&(o.n * self.d))
    }
}

// -- Claims -------------------------------------------------------------------

/// An expression of a claim.
#[derive(Clone, Debug)]
pub(super) enum E {
    /// A literal: `n / 10^p`, written with `p` decimal places (0: whole).
    Lit(i64, u32),
    /// A variable of the claim, or the parameter inside a definition.
    Var(usize),
    /// The variable of the enclosing sum.
    I,
    /// A top-level `let`.
    Let(usize),
    Neg(Box<E>),
    Add(Box<E>, Box<E>),
    Sub(Box<E>, Box<E>),
    Mul(Box<E>, Box<E>),
    Pow(Box<E>, Box<E>),
    Div(Box<E>, Box<E>),
    Mod(Box<E>, Box<E>),
    Abs(Box<E>),
    /// `sum([item for i in start..end])`.
    Sum(Box<E>, i64, Box<E>),
    /// A call of definition `j`.
    F(usize, Vec<E>),
}

pub(super) fn b(e: E) -> Box<E> {
    Box::new(e)
}
pub(super) fn lit(n: i64) -> E {
    if n < 0 {
        E::Neg(b(E::Lit(-n, 0)))
    } else {
        E::Lit(n, 0)
    }
}
pub(super) fn sub(x: E, y: E) -> E {
    E::Sub(b(x), b(y))
}
pub(super) fn mul(x: E, y: E) -> E {
    E::Mul(b(x), b(y))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Op {
    fn text(self) -> &'static str {
        match self {
            Op::Eq => "=",
            Op::Ne => "!=",
            Op::Lt => "<",
            Op::Le => "<=",
            Op::Gt => ">",
            Op::Ge => ">=",
        }
    }
    fn holds(self, a: Q, b: Q) -> bool {
        match self {
            Op::Eq => a == b,
            Op::Ne => a != b,
            Op::Lt => a < b,
            Op::Le => a <= b,
            Op::Gt => a > b,
            Op::Ge => a >= b,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dom {
    Nat,
    Int,
    Number,
    Range(i64, i64),
}

/// A condition before `implies`.
#[derive(Clone, Debug)]
pub(super) enum Cond {
    /// `v mod h = r`.
    Rem { var: usize, h: i64, r: i64 },
    /// Any other comparison.
    Cmp(E, Op, E),
}

/// The `otherwise` clause of a definition, with `q` in its parameter.
#[derive(Clone, Debug)]
pub(super) enum Other {
    /// `f(k - 1) + q`.
    Plus(E),
    /// `q + f(k - 1)`.
    PlusFirst(E),
    /// `f(k - 1) - q`.
    Minus(E),
    /// `f(k - 2) + q`.
    Two(E),
}

/// A definition `f{j}(k: Nat[, m: Nat]) gives Number|Nat`.
#[derive(Clone, Debug)]
pub(super) struct Def {
    /// A second parameter `m: Nat`, passed on unchanged.
    pub(super) second: bool,
    pub(super) nat_result: bool,
    /// `when k is c: v`, `v` a literal number.
    pub(super) whens: Vec<(i64, E)>,
    pub(super) other: Other,
}

#[derive(Clone, Debug)]
pub(super) struct Claim {
    pub(super) vars: Vec<(&'static str, Dom)>,
    pub(super) lets: Vec<(&'static str, Q, String)>,
    pub(super) defs: Vec<Def>,
    pub(super) conds: Vec<Cond>,
    pub(super) op: Op,
    pub(super) lhs: E,
    pub(super) rhs: E,
}

// -- Rendering ----------------------------------------------------------------

struct Names<'a> {
    vars: Vec<&'a str>,
    lets: Vec<&'a str>,
}

fn render(e: &E, names: &Names<'_>, out: &mut String) {
    let bin = |op: &str, x: &E, y: &E, out: &mut String| {
        out.push('(');
        render(x, names, out);
        let _ = write!(out, " {op} ");
        render(y, names, out);
        out.push(')');
    };
    match e {
        E::Lit(n, p) => {
            if *p == 0 {
                let _ = write!(out, "{n}");
            } else {
                let scale = 10i64.pow(*p);
                let _ = write!(
                    out,
                    "{}.{:0width$}",
                    n / scale,
                    n % scale,
                    width = *p as usize
                );
            }
        }
        E::Var(i) => out.push_str(names.vars[*i]),
        E::I => out.push('i'),
        E::Let(j) => out.push_str(names.lets[*j]),
        E::Neg(x) => {
            out.push_str("(-");
            render(x, names, out);
            out.push(')');
        }
        E::Add(x, y) => bin("+", x, y, out),
        E::Sub(x, y) => bin("-", x, y, out),
        E::Mul(x, y) => bin("*", x, y, out),
        E::Div(x, y) => bin("/", x, y, out),
        E::Mod(x, y) => bin("mod", x, y, out),
        E::Pow(x, y) => {
            out.push('(');
            render(x, names, out);
            out.push_str(")^");
            render(y, names, out);
        }
        E::Abs(x) => {
            out.push_str("abs(");
            render(x, names, out);
            out.push(')');
        }
        E::Sum(item, start, end) => {
            out.push_str("sum([");
            render(item, names, out);
            let _ = write!(out, " for i in {start}..");
            render(end, names, out);
            out.push_str("])");
        }
        E::F(j, args) => {
            let _ = write!(out, "f{j}(");
            for (k, a) in args.iter().enumerate() {
                if k > 0 {
                    out.push_str(", ");
                }
                render(a, names, out);
            }
            out.push(')');
        }
    }
}

impl Claim {
    fn names(&self) -> Names<'_> {
        Names {
            vars: self.vars.iter().map(|(n, _)| *n).collect(),
            lets: self.lets.iter().map(|(n, _, _)| *n).collect(),
        }
    }

    /// The claim's condition after the colon.
    pub(super) fn body_text(&self) -> String {
        let names = self.names();
        let mut out = String::new();
        for (k, c) in self.conds.iter().enumerate() {
            if k > 0 {
                out.push_str(" and ");
            }
            match c {
                Cond::Rem { var, h, r } => {
                    let r = if *r < 0 {
                        format!("-{}", -r)
                    } else {
                        r.to_string()
                    };
                    let _ = write!(out, "{} mod {h} = {r}", names.vars[*var]);
                }
                Cond::Cmp(x, op, y) => {
                    render(x, &names, &mut out);
                    let _ = write!(out, " {} ", op.text());
                    render(y, &names, &mut out);
                }
            }
        }
        if !self.conds.is_empty() {
            out.push_str(" implies ");
        }
        render(&self.lhs, &names, &mut out);
        let _ = write!(out, " {} ", self.op.text());
        render(&self.rhs, &names, &mut out);
        out
    }

    /// The `let` and `define` statements.
    pub(super) fn preamble(&self) -> String {
        let mut out = String::new();
        for (name, _, text) in &self.lets {
            let _ = writeln!(out, "let {name} = {text}");
        }
        for (j, d) in self.defs.iter().enumerate() {
            let params = if d.second { "k: Nat, m: Nat" } else { "k: Nat" };
            let result = if d.nat_result { "Nat" } else { "Number" };
            let _ = writeln!(out, "define f{j}({params}) gives {result}");
            let names = Names {
                vars: vec!["k"],
                lets: Vec::new(),
            };
            for (c, v) in &d.whens {
                let mut vt = String::new();
                render(v, &names, &mut vt);
                let _ = writeln!(out, "  when k is {c}: {vt}");
            }
            let rest = if d.second { ", m" } else { "" };
            let (call, q, first) = match &d.other {
                Other::Plus(q) => (format!("f{j}(k - 1{rest})"), q, false),
                Other::PlusFirst(q) => (format!("f{j}(k - 1{rest})"), q, true),
                Other::Minus(q) => (format!("f{j}(k - 1{rest})"), q, false),
                Other::Two(q) => (format!("f{j}(k - 2{rest})"), q, false),
            };
            let mut qt = String::new();
            render(q, &names, &mut qt);
            let line = match (&d.other, first) {
                (_, true) => format!("{qt} + {call}"),
                (Other::Minus(_), _) => format!("{call} - {qt}"),
                _ => format!("{call} + {qt}"),
            };
            let _ = writeln!(out, "  otherwise: {line}");
            out.push('\n');
        }
        out
    }

    fn binders_text(&self) -> String {
        self.vars
            .iter()
            .map(|(n, d)| match d {
                Dom::Nat => format!("{n} in Nat"),
                Dom::Int => format!("{n} in Int"),
                Dom::Number => format!("{n} in Number"),
                Dom::Range(lo, hi) => format!("{n} in {lo}..{hi}"),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The whole program.
    pub(super) fn program(&self) -> String {
        format!(
            "{}prove all {}: {}\n",
            self.preamble(),
            self.binders_text(),
            self.body_text()
        )
    }
}

// -- Evaluation ---------------------------------------------------------------

/// Evaluation stopped: the program stops with an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stopped;

struct Env<'a> {
    claim: &'a Claim,
    vals: &'a [Q],
    i: Option<Q>,
}

fn ev(e: &E, env: &Env<'_>) -> Result<Q, Stopped> {
    Ok(match e {
        E::Lit(n, p) => Q::new(i128::from(*n), 10i128.pow(*p)),
        E::Var(k) => env.vals[*k],
        E::I => env.i.expect("i outside a sum"),
        E::Let(j) => env.claim.lets[*j].1,
        E::Neg(x) => ev(x, env)?.neg(),
        E::Add(x, y) => ev(x, env)?.add(ev(y, env)?),
        E::Sub(x, y) => ev(x, env)?.sub(ev(y, env)?),
        E::Mul(x, y) => ev(x, env)?.mul(ev(y, env)?),
        E::Div(x, y) => {
            let a = ev(x, env)?;
            a.div(ev(y, env)?).ok_or(Stopped)?
        }
        E::Mod(x, y) => {
            let a = ev(x, env)?;
            a.modulo(ev(y, env)?).ok_or(Stopped)?
        }
        E::Pow(x, y) => {
            let a = ev(x, env)?;
            let k = ev(y, env)?;
            assert!(k.is_int(), "a power with an exponent that is not whole");
            a.powi(k.n).ok_or(Stopped)?
        }
        E::Abs(x) => {
            let a = ev(x, env)?;
            if a.is_neg() { a.neg() } else { a }
        }
        E::Sum(item, start, end) => {
            let hi = ev(end, env)?;
            assert!(hi.is_int());
            let mut total = Q::zero();
            let mut i = i128::from(*start);
            while i <= hi.n {
                let inner = Env {
                    claim: env.claim,
                    vals: env.vals,
                    i: Some(Q::new(i, 1)),
                };
                total = total.add(ev(item, &inner)?);
                i += 1;
            }
            total
        }
        E::F(j, args) => {
            let mut vals = Vec::new();
            for a in args {
                vals.push(ev(a, env)?);
            }
            call(env.claim, *j, &vals)?
        }
    })
}

fn call(claim: &Claim, j: usize, args: &[Q]) -> Result<Q, Stopped> {
    let d = &claim.defs[j];
    let k = args[0];
    assert!(k.is_int() && !k.is_neg(), "a definition called outside Nat");
    for (c, v) in &d.whens {
        if Q::int(*c) == k {
            let env = Env {
                claim,
                vals: args,
                i: None,
            };
            return ev(v, &env);
        }
    }
    let (back, q, minus, first) = match &d.other {
        Other::Plus(q) => (1, q, false, false),
        Other::PlusFirst(q) => (1, q, false, true),
        Other::Minus(q) => (1, q, true, false),
        Other::Two(q) => (2, q, false, false),
    };
    let env = Env {
        claim,
        vals: args,
        i: None,
    };
    let mut rest = args.to_vec();
    rest[0] = k.sub(Q::int(back));
    assert!(!rest[0].is_neg(), "a definition called below 0");
    let (prev, qv) = if first {
        let qv = ev(q, &env)?;
        (call(claim, j, &rest)?, qv)
    } else {
        let prev = call(claim, j, &rest)?;
        (prev, ev(q, &env)?)
    };
    Ok(if minus { prev.sub(qv) } else { prev.add(qv) })
}

/// The whole claim at `vals`, conditions first, stopping as `and` and
/// `implies` do.
pub(super) fn holds(claim: &Claim, vals: &[Q]) -> Result<bool, Stopped> {
    let env = Env {
        claim,
        vals,
        i: None,
    };
    for c in &claim.conds {
        let ok = match c {
            Cond::Rem { var, h, r } => vals[*var].modulo(Q::int(*h)).ok_or(Stopped)? == Q::int(*r),
            Cond::Cmp(x, op, y) => {
                let a = ev(x, &env)?;
                op.holds(a, ev(y, &env)?)
            }
        };
        if !ok {
            return Ok(true);
        }
    }
    let a = ev(&claim.lhs, &env)?;
    Ok(claim.op.holds(a, ev(&claim.rhs, &env)?))
}

// -- Polynomials by dictionaries ----------------------------------------------

/// A polynomial: exponent vector to coefficient, no zero coefficient.
pub(super) type P = BTreeMap<Vec<u32>, Q>;

pub(super) fn p_const(c: Q, nv: usize) -> P {
    let mut p = P::new();
    if !c.is_zero() {
        p.insert(vec![0; nv], c);
    }
    p
}
pub(super) fn p_var(k: usize, nv: usize) -> P {
    let mut e = vec![0; nv];
    e[k] = 1;
    let mut p = P::new();
    p.insert(e, Q::int(1));
    p
}
pub(super) fn p_add(x: &P, y: &P) -> P {
    let mut out = x.clone();
    for (e, c) in y {
        let s = out.get(e).copied().unwrap_or(Q::zero()).add(*c);
        if s.is_zero() {
            out.remove(e);
        } else {
            out.insert(e.clone(), s);
        }
    }
    out
}
pub(super) fn p_scale(x: &P, c: Q) -> P {
    if c.is_zero() {
        return P::new();
    }
    x.iter().map(|(e, k)| (e.clone(), k.mul(c))).collect()
}
pub(super) fn p_mul(x: &P, y: &P) -> P {
    let mut out = P::new();
    for (ea, ca) in x {
        for (eb, cb) in y {
            let e: Vec<u32> = ea.iter().zip(eb).map(|(a, b)| a + b).collect();
            out = p_add(&out, &[(e, ca.mul(*cb))].into_iter().collect());
        }
    }
    out
}
pub(super) fn p_pow(x: &P, k: u32, nv: usize) -> P {
    let mut out = p_const(Q::int(1), nv);
    for _ in 0..k {
        out = p_mul(&out, x);
    }
    out
}
/// `x` with variable `k` replaced by `r`, by expanding every term.
pub(super) fn p_compose(x: &P, k: usize, r: &P, nv: usize) -> P {
    let mut out = P::new();
    for (e, c) in x {
        let mut rest = e.clone();
        rest[k] = 0;
        let mut term = P::new();
        term.insert(rest, *c);
        out = p_add(&out, &p_mul(&term, &p_pow(r, e[k], nv)));
    }
    out
}
pub(super) fn p_vars(x: &P) -> Vec<usize> {
    let mut out = Vec::new();
    for e in x.keys() {
        for (k, a) in e.iter().enumerate() {
            if *a > 0 && !out.contains(&k) {
                out.push(k);
            }
        }
    }
    out.sort_unstable();
    out
}

/// What a polynomial expression may contain.
#[derive(Clone, Copy)]
struct Mode<'a> {
    /// Allowed claim variables (by index) and the size of the vectors.
    allowed: &'a [usize],
    nv: usize,
    /// `E::I` stands for vector position 0.
    item: bool,
    lets: bool,
    whole: bool,
}

/// A literal number as divisor or multiplier: a whole-number or decimal
/// literal, or `-` before one.
fn literal_value(e: &E) -> Option<Q> {
    match e {
        E::Lit(n, p) => Some(Q::new(i128::from(*n), 10i128.pow(*p))),
        E::Neg(x) => match &**x {
            E::Lit(n, p) => Some(Q::new(-i128::from(*n), 10i128.pow(*p))),
            _ => None,
        },
        _ => None,
    }
}

/// The polynomial of `e` when it is a polynomial expression under `m`.
fn poly(e: &E, m: Mode<'_>, claim: &Claim) -> Option<P> {
    Some(match e {
        E::Lit(n, p) => {
            if *p > 0 && m.whole {
                return None;
            }
            p_const(Q::new(i128::from(*n), 10i128.pow(*p)), m.nv)
        }
        E::Var(k) => {
            if m.item || !m.allowed.contains(k) {
                return None;
            }
            p_var(*k, m.nv)
        }
        E::I => {
            if !m.item {
                return None;
            }
            p_var(0, m.nv)
        }
        E::Let(j) => {
            let v = claim.lets[*j].1;
            if !m.lets || (m.whole && !v.is_int()) {
                return None;
            }
            p_const(v, m.nv)
        }
        E::Neg(x) => p_scale(&poly(x, m, claim)?, Q::int(-1)),
        E::Add(x, y) => p_add(&poly(x, m, claim)?, &poly(y, m, claim)?),
        E::Sub(x, y) => p_add(
            &poly(x, m, claim)?,
            &p_scale(&poly(y, m, claim)?, Q::int(-1)),
        ),
        E::Mul(x, y) => p_mul(&poly(x, m, claim)?, &poly(y, m, claim)?),
        E::Pow(x, y) => match &**y {
            E::Lit(k, 0) => p_pow(&poly(x, m, claim)?, u32::try_from(*k).ok()?, m.nv),
            // `-0`: a whole-number literal that is not negative.
            E::Neg(z) if matches!(**z, E::Lit(0, 0)) => p_const(Q::int(1), m.nv),
            _ => return None,
        },
        E::Div(x, y) => {
            if m.whole {
                return None;
            }
            let c = literal_value(y)?;
            p_scale(&poly(x, m, claim)?, Q::new(1, 1).div(c)?)
        }
        E::Mod(..) | E::Abs(_) | E::Sum(..) | E::F(..) => return None,
    })
}

/// The polynomial of `e` in the claim's variables (all allowed), when it is
/// a polynomial expression; for building generated claims.
pub(super) fn poly_of(e: &E, claim: &Claim) -> Option<P> {
    let all: Vec<usize> = (0..claim.vars.len()).collect();
    poly(
        e,
        Mode {
            allowed: &all,
            nv: claim.vars.len(),
            item: false,
            lets: true,
            whole: false,
        },
        claim,
    )
}

/// The value of `e` at `vals` (and `i`), for building generated claims.
pub(super) fn value_of(e: &E, claim: &Claim, vals: &[Q], i: Option<Q>) -> Option<Q> {
    ev(e, &Env { claim, vals, i }).ok()
}

/// The claim variables `e` mentions (not inside a sum's item, where only
/// `i` is meant to be).
fn mentions(e: &E, out: &mut Vec<usize>) {
    match e {
        E::Var(k) => {
            if !out.contains(k) {
                out.push(*k);
            }
        }
        E::Lit(..) | E::I | E::Let(_) => {}
        E::Neg(x) | E::Abs(x) => mentions(x, out),
        E::Add(x, y) | E::Sub(x, y) | E::Mul(x, y) | E::Pow(x, y) | E::Div(x, y) | E::Mod(x, y) => {
            mentions(x, out);
            mentions(y, out);
        }
        E::Sum(item, _, end) => {
            mentions(item, out);
            mentions(end, out);
        }
        E::F(_, args) => args.iter().for_each(|a| mentions(a, out)),
    }
}

// -- The reference prover -----------------------------------------------------

/// A verdict of the reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ref {
    Refuted(Vec<(String, Q)>),
    Proved(String),
    Unknown,
    Error,
    /// The reference does not predict the output: a budget share may run
    /// out first (only soundness is checked).
    Unpredictable,
}

impl Ref {
    /// The text the program prints, for a program with only this prove.
    pub(super) fn text(&self) -> String {
        match self {
            Ref::Refuted(vals) => {
                let parts: Vec<String> = vals
                    .iter()
                    .map(|(n, v)| format!("{n} = {}", v.text()))
                    .collect();
                format!(
                    "prove 1: refuted  fails at {}\nevidence: refuted",
                    parts.join(", ")
                )
            }
            Ref::Proved(d) => format!("prove 1: proved   {d}\nevidence: proved"),
            Ref::Unknown => "prove 1: unknown  no method applies\nevidence: unknown".to_string(),
            Ref::Error => "error".to_string(),
            Ref::Unpredictable => "unpredictable".to_string(),
        }
    }

    /// The method a `proved` names, as the start of its detail.
    pub(super) fn method(&self) -> Option<&'static str> {
        let Ref::Proved(d) = self else {
            return None;
        };
        [
            ("by checking", "cases"),
            ("by polynomial identity", "identity"),
            ("by cases of", "remainder"),
            ("by sign of terms", "signs"),
            ("by induction", "induction"),
            ("by linear integer constraints", "linear"),
            ("by linear constraints", "linear"),
            ("by a sum of squares", "squares"),
            ("by coefficients divisible by", "remainder"),
        ]
        .into_iter()
        .find(|(p, _)| d.starts_with(p))
        .map(|(_, m)| m)
    }
}

/// The values the counterexample search gives a domain.
pub(super) fn search_values(d: Dom) -> Vec<Q> {
    match d {
        Dom::Nat => (0..=20).map(Q::int).collect(),
        Dom::Int => {
            let mut v = vec![Q::int(0)];
            for k in 1..=10 {
                v.push(Q::int(k));
                v.push(Q::int(-k));
            }
            v
        }
        Dom::Number => {
            let mut v = vec![Q::int(0)];
            for k in 1..=20 {
                v.push(Q::new(k, 2));
                v.push(Q::new(-k, 2));
            }
            v
        }
        Dom::Range(lo, hi) => (lo..=hi).map(Q::int).collect(),
    }
}

/// Every combination of `lists`, the first changing slowest; the first at
/// which the claim is false.
fn first_false(claim: &Claim, lists: &[Vec<Q>]) -> Result<Option<Vec<Q>>, Stopped> {
    let n = lists.len();
    let mut idx = vec![0usize; n];
    if lists.iter().any(Vec::is_empty) {
        return Ok(None);
    }
    loop {
        let vals: Vec<Q> = idx.iter().zip(lists).map(|(i, l)| l[*i]).collect();
        if !holds(claim, &vals)? {
            return Ok(Some(vals));
        }
        let mut k = n;
        loop {
            if k == 0 {
                return Ok(None);
            }
            k -= 1;
            idx[k] += 1;
            if idx[k] < lists[k].len() {
                break;
            }
            idx[k] = 0;
        }
    }
}

fn named(claim: &Claim, vals: &[Q]) -> Vec<(String, Q)> {
    claim
        .vars
        .iter()
        .zip(vals)
        .map(|((n, _), v)| (n.to_string(), *v))
        .collect()
}

/// The conditions as remainders, when every one is `v mod h = r` with the
/// variable over `Nat` or `Int`, `h` from 2 to 1000, `r` from 0 to `h - 1`,
/// each on a different variable. `None` otherwise.
fn remainders(claim: &Claim) -> Option<Vec<(usize, i64, i64)>> {
    let mut out: Vec<(usize, i64, i64)> = Vec::new();
    for c in &claim.conds {
        // `v mod h = r` written as a comparison is the same condition.
        let (var, h, r) = match c {
            Cond::Rem { var, h, r } => (*var, *h, *r),
            Cond::Cmp(E::Mod(x, k), Op::Eq, r) => match (&**x, &**k, signed_whole(r)) {
                (E::Var(v), E::Lit(h, 0), Some(r)) => (*v, *h, r),
                _ => return None,
            },
            Cond::Cmp(..) => return None,
        };
        if !matches!(claim.vars[var].1, Dom::Nat | Dom::Int) {
            return None;
        }
        if !(2..=1000).contains(&h) || r < 0 || r >= h {
            return None;
        }
        if out.iter().any(|(v, _, _)| *v == var) {
            return None;
        }
        out.push((var, h, r));
    }
    Some(out)
}

/// The claim variables that occur in the comparison.
fn in_comparison(claim: &Claim) -> Vec<usize> {
    let mut v = Vec::new();
    mentions(&claim.lhs, &mut v);
    mentions(&claim.rhs, &mut v);
    v.sort_unstable();
    v
}

/// The conditions of a symbolic method: remainders, each on a variable that
/// occurs in the comparison.
fn symbolic_conditions(claim: &Claim) -> bool {
    let Some(rems) = remainders(claim) else {
        return false;
    };
    let occ = in_comparison(claim);
    rems.iter().all(|(v, _, _)| occ.contains(v))
}

fn ref_identity(claim: &Claim) -> Option<Ref> {
    if claim.op != Op::Eq || !symbolic_conditions(claim) {
        return None;
    }
    let occ = in_comparison(claim);
    let m = Mode {
        allowed: &occ,
        nv: claim.vars.len(),
        item: false,
        lets: true,
        whole: false,
    };
    let a = poly(&claim.lhs, m, claim)?;
    let b = poly(&claim.rhs, m, claim)?;
    (a == b).then(|| Ref::Proved("by polynomial identity".to_string()))
}

fn join_tools(parts: &[String]) -> String {
    match parts.len() {
        0 => String::new(),
        1 => parts[0].clone(),
        n => format!("{} and {}", parts[..n - 1].join(", "), parts[n - 1]),
    }
}

/// `x mod k` with `k` a whole-number literal from 2 to 1000.
fn modulus(e: &E) -> Option<(E, i64)> {
    match e {
        E::Mod(x, k) => match &**k {
            E::Lit(k, 0) if (2..=1000).contains(k) => Some(((**x).clone(), *k)),
            _ => None,
        },
        _ => None,
    }
}

fn is_signed_whole(e: &E) -> bool {
    match e {
        E::Lit(_, 0) => true,
        E::Neg(x) => matches!(**x, E::Lit(_, 0)),
        _ => false,
    }
}

fn ref_remainder(claim: &Claim) -> Result<Option<Ref>, Stopped> {
    if claim
        .vars
        .iter()
        .any(|(_, d)| !matches!(d, Dom::Nat | Dom::Int))
    {
        return Ok(None);
    }
    type First = (Vec<(usize, i64, i64)>, E, i64, Option<E>);
    let first = || -> Option<First> {
        if claim.op != Op::Eq {
            return None;
        }
        let rems = remainders(claim)?;
        let (p, k) = modulus(&claim.lhs)?;
        let q = match modulus(&claim.rhs) {
            Some((q, k2)) if k2 == k => Some(q),
            Some(_) => return None,
            None if is_signed_whole(&claim.rhs) => None,
            None => return None,
        };
        Some((rems, p, k, q))
    };
    let Some((rems, p, k, q)) = first() else {
        return ref_widened(claim);
    };
    let all: Vec<usize> = (0..claim.vars.len()).collect();
    let m = Mode {
        allowed: &all,
        nv: claim.vars.len(),
        item: false,
        lets: true,
        whole: true,
    };
    if poly(&p, m, claim).is_none() || q.is_some_and(|q| poly(&q, m, claim).is_none()) {
        return Ok(None);
    }
    let mut lists = Vec::new();
    let mut parts = Vec::new();
    for v in 0..claim.vars.len() {
        let (l, kept): (i64, Vec<Q>) = match rems.iter().find(|(x, _, _)| *x == v) {
            Some((_, h, r)) => {
                let l = k / gcd(i128::from(k), i128::from(*h)) as i64 * h;
                (l, (0..l).filter(|j| j % h == *r).map(Q::int).collect())
            }
            None => (k, (0..k).map(Q::int).collect()),
        };
        if l > 1000 {
            return Ok(None);
        }
        parts.push(format!("{} mod {l}", claim.vars[v].0));
        lists.push(kept);
    }
    Ok(Some(match first_false(claim, &lists)? {
        Some(vals) => Ref::Refuted(named(claim, &vals)),
        None => Ref::Proved(format!("by cases of {}", join_tools(&parts))),
    }))
}

/// The second shape of cases of a remainder: every condition and the
/// comparison is an atom on remainders; every variable takes 0 to `L - 1`.
fn ref_widened(claim: &Claim) -> Result<Option<Ref>, Stopped> {
    let all: Vec<usize> = (0..claim.vars.len()).collect();
    let m = Mode {
        allowed: &all,
        nv: claim.vars.len(),
        item: false,
        lets: true,
        whole: true,
    };
    let atom = |x: &E, op: Op, y: &E| -> Option<i64> {
        if !matches!(op, Op::Eq | Op::Ne) {
            return None;
        }
        let (x, y) = if modulus(x).is_none() { (y, x) } else { (x, y) };
        let (p, k) = modulus(x)?;
        poly(&p, m, claim)?;
        match modulus(y) {
            Some((q, k2)) if k2 == k => {
                poly(&q, m, claim)?;
            }
            Some(_) => return None,
            None if is_signed_whole(y) => {}
            None => return None,
        }
        Some(k)
    };
    let mut ks = Vec::new();
    for c in &claim.conds {
        let k = match c {
            Cond::Rem { h, .. } if (2..=1000).contains(h) => Some(*h),
            Cond::Rem { .. } => None,
            Cond::Cmp(x, op, y) => atom(x, *op, y),
        };
        let Some(k) = k else {
            return Ok(None);
        };
        ks.push(k);
    }
    let Some(k) = atom(&claim.lhs, claim.op, &claim.rhs) else {
        return Ok(None);
    };
    ks.push(k);
    let mut l = 1i64;
    for k in ks {
        l = l / gcd(i128::from(l), i128::from(k)) as i64 * k;
        if l > 1000 {
            return Ok(None);
        }
    }
    let combos = (l as f64).powi(claim.vars.len() as i32);
    if combos > 5000.0 {
        return Ok(Some(Ref::Unpredictable));
    }
    let lists: Vec<Vec<Q>> = claim
        .vars
        .iter()
        .map(|_| (0..l).map(Q::int).collect())
        .collect();
    let parts: Vec<String> = claim
        .vars
        .iter()
        .map(|(n, _)| format!("{n} mod {l}"))
        .collect();
    Ok(Some(match first_false(claim, &lists)? {
        Some(vals) => Ref::Refuted(named(claim, &vals)),
        None => Ref::Proved(format!("by cases of {}", join_tools(&parts))),
    }))
}

fn passes(p: &P, strict: bool) -> bool {
    p.values().all(|c| !c.is_neg())
        && (!strict
            || p.get(&vec![0; p.keys().next().map_or(0, Vec::len)])
                .is_some_and(|c| !c.is_neg() && !c.is_zero()))
}

fn ref_signs(claim: &Claim) -> Result<Option<Ref>, Stopped> {
    let (pos, strict) = match claim.op {
        Op::Ge => (true, false),
        Op::Gt => (true, true),
        Op::Le => (false, false),
        Op::Lt => (false, true),
        Op::Eq | Op::Ne => return Ok(None),
    };
    if remainders(claim).is_none() {
        return ref_bounded(claim, strict, pos);
    }
    if !symbolic_conditions(claim) {
        return Ok(None);
    }
    let occ = in_comparison(claim);
    if occ
        .iter()
        .any(|v| !matches!(claim.vars[*v].1, Dom::Nat | Dom::Int))
    {
        return Ok(None);
    }
    let nv = claim.vars.len();
    let m = Mode {
        allowed: &occ,
        nv,
        item: false,
        lets: true,
        whole: true,
    };
    let (Some(p), Some(q)) = (poly(&claim.lhs, m, claim), poly(&claim.rhs, m, claim)) else {
        return Ok(None);
    };
    let neg_one = p_const(Q::int(-1), nv);
    let d = if pos {
        p_add(&p, &p_scale(&q, Q::int(-1)))
    } else {
        p_add(&q, &p_scale(&p, Q::int(-1)))
    };
    let in_d = p_vars(&d);
    if in_d.is_empty() {
        let c = d.get(&vec![0; nv]).copied().unwrap_or(Q::zero());
        let ok = !c.is_neg() && (!strict || !c.is_zero());
        return Ok(ok.then(|| Ref::Proved("by sign of terms".to_string())));
    }
    // Every combination of halves, by a counter over the Int variables.
    let ints: Vec<usize> = in_d
        .iter()
        .copied()
        .filter(|v| claim.vars[*v].1 == Dom::Int)
        .collect();
    let mut start_pos = 0i64;
    let mut start_neg: Option<i64> = None;
    for mask in 0u32..(1 << ints.len()) {
        let mut poly_x = d.clone();
        let mut negative = false;
        for (bit, v) in ints.iter().enumerate() {
            if mask & (1 << bit) != 0 {
                // x -> -x - 1
                let r = p_add(&p_scale(&p_var(*v, nv), Q::int(-1)), &neg_one);
                poly_x = p_compose(&poly_x, *v, &r, nv);
                negative = true;
            }
        }
        let start = if passes(&poly_x, strict) {
            0
        } else {
            let vs = p_vars(&poly_x);
            if vs.len() != 1 || in_d.len() != 1 {
                return Ok(None);
            }
            let x = vs[0];
            let found = (1..=20).find(|c| {
                let r = p_add(&p_var(x, nv), &p_const(Q::int(*c), nv));
                passes(&p_compose(&poly_x, x, &r, nv), strict)
            });
            match found {
                Some(c) => c,
                None => return Ok(None),
            }
        };
        if in_d.len() == 1 {
            if negative {
                start_neg = Some(-1 - start);
            } else {
                start_pos = start;
            }
        }
    }
    if in_d.len() > 1 {
        return Ok(Some(Ref::Proved("by sign of terms".to_string())));
    }
    let x = in_d[0];
    let mut values: Vec<i64> = (0..start_pos).collect();
    if let Some(s) = start_neg {
        let mut v = -1;
        while v > s {
            values.push(v);
            v -= 1;
        }
    }
    if !values.is_empty() && occ.iter().any(|v| *v != x) {
        return Ok(None);
    }
    for v in values {
        let mut vals = Vec::new();
        let mut empty = false;
        for (k, (_, d)) in claim.vars.iter().enumerate() {
            vals.push(if k == x {
                Q::int(v)
            } else {
                match d {
                    Dom::Range(lo, hi) => {
                        if lo > hi {
                            empty = true;
                        }
                        Q::int(*lo)
                    }
                    _ => Q::zero(),
                }
            });
        }
        if empty {
            continue;
        }
        if !holds(claim, &vals)? {
            return Ok(Some(Ref::Refuted(named(claim, &vals))));
        }
    }
    let name = claim.vars[x].0;
    let mut from = Vec::new();
    if start_pos != 0 {
        from.push(format!("{name} = {start_pos}"));
    }
    if let Some(s) = start_neg
        && s != -1
    {
        from.push(format!("{name} = {s}"));
    }
    Ok(Some(Ref::Proved(if from.is_empty() {
        "by sign of terms".to_string()
    } else {
        format!("by sign of terms from {}", from.join(" and "))
    })))
}

/// One side of an induction claim: its polynomial part in `n` and the
/// differences of its terms, or `None` outside the shape. Also collects the
/// `when` values of the definitions it calls.
fn ind_side(claim: &Claim, e: &E, coef: Q, acc: &mut (P, P, Vec<i64>)) -> Option<()> {
    match e {
        E::Add(x, y) => {
            ind_side(claim, x, coef, acc)?;
            ind_side(claim, y, coef, acc)
        }
        E::Sub(x, y) => {
            ind_side(claim, x, coef, acc)?;
            ind_side(claim, y, coef.neg(), acc)
        }
        _ => {
            // Take off -, * literal, literal * and / literal.
            let mut core = e;
            let mut c = coef;
            loop {
                if let Some(d) = term_difference(claim, core, &mut acc.2) {
                    let d = d?;
                    acc.1 = p_add(&acc.1, &p_scale(&d, c));
                    return Some(());
                }
                match core {
                    E::Neg(x) => {
                        c = c.neg();
                        core = x;
                    }
                    E::Mul(x, y) => {
                        if let Some(l) = literal_value(x) {
                            c = c.mul(l);
                            core = y;
                        } else if let Some(l) = literal_value(y) {
                            c = c.mul(l);
                            core = x;
                        } else {
                            break;
                        }
                    }
                    E::Div(x, y) => match literal_value(y) {
                        Some(l) if !l.is_zero() => {
                            c = c.div(l)?;
                            core = x;
                        }
                        _ => break,
                    },
                    _ => break,
                }
            }
            let m = Mode {
                allowed: &[0],
                nv: 1,
                item: false,
                lets: true,
                whole: false,
            };
            let p = poly(e, m, claim)?;
            acc.0 = p_add(&acc.0, &p_scale(&p, coef));
            Some(())
        }
    }
}

/// For a sum or call term: `Some(Some(difference))` in shape, `Some(None)`
/// a sum or call outside the shape, `None` not such a term at all.
fn term_difference(claim: &Claim, e: &E, whens: &mut Vec<i64>) -> Option<Option<P>> {
    let next = p_add(&p_var(0, 1), &p_const(Q::int(1), 1));
    match e {
        E::Sum(item, start, end) => {
            if *start > 1 || !matches!(**end, E::Var(0)) {
                return Some(None);
            }
            let m = Mode {
                allowed: &[],
                nv: 1,
                item: true,
                lets: true,
                whole: false,
            };
            let p = match poly(item, m, claim) {
                Some(p) => p,
                None => return Some(None),
            };
            Some(Some(p_compose(&p, 0, &next, 1)))
        }
        E::F(j, args) => {
            if args.len() != 1 || !matches!(args[0], E::Var(0)) {
                return Some(None);
            }
            let d = &claim.defs[*j];
            if d.second || d.nat_result {
                return Some(None);
            }
            if !d.whens.iter().any(|(c, _)| *c == 0)
                || d.whens
                    .iter()
                    .any(|(c, v)| *c < 0 || literal_value(v).is_none())
            {
                return Some(None);
            }
            let (q, minus) = match &d.other {
                Other::Plus(q) | Other::PlusFirst(q) => (q, false),
                Other::Minus(q) => (q, true),
                Other::Two(_) => return Some(None),
            };
            let m = Mode {
                allowed: &[0],
                nv: 1,
                item: false,
                lets: false,
                whole: false,
            };
            let q = match poly(q, m, claim) {
                Some(q) => q,
                None => return Some(None),
            };
            whens.extend(d.whens.iter().map(|(c, _)| *c));
            let d = p_compose(&q, 0, &next, 1);
            Some(Some(if minus { p_scale(&d, Q::int(-1)) } else { d }))
        }
        _ => None,
    }
}

fn ref_induction(claim: &Claim) -> Result<Option<Ref>, Stopped> {
    if claim.vars.len() != 1 || claim.vars[0].1 != Dom::Nat || !claim.conds.is_empty() {
        return Ok(None);
    }
    if claim.op != Op::Eq {
        return Ok(None);
    }
    let mut l = (P::new(), P::new(), Vec::new());
    let mut r = (P::new(), P::new(), Vec::new());
    if ind_side(claim, &claim.lhs, Q::int(1), &mut l).is_none()
        || ind_side(claim, &claim.rhs, Q::int(1), &mut r).is_none()
    {
        return Ok(None);
    }
    let next = p_add(&p_var(0, 1), &p_const(Q::int(1), 1));
    let shift = |p: &P| p_add(&p_compose(p, 0, &next, 1), &p_scale(p, Q::int(-1)));
    let dl = p_add(&shift(&l.0), &l.1);
    let dr = p_add(&shift(&r.0), &r.1);
    if dl != dr {
        return Ok(None);
    }
    let mut bases = vec![0i64];
    bases.extend(l.2);
    bases.extend(r.2);
    bases.sort_unstable();
    bases.dedup();
    for v in bases {
        if !holds(claim, &[Q::int(v)])? {
            return Ok(Some(Ref::Refuted(named(claim, &[Q::int(v)]))));
        }
    }
    Ok(Some(Ref::Proved(format!(
        "by induction on {}",
        claim.vars[0].0
    ))))
}

/// The reference verdict of a claim whose counterexample search fits in its
/// share of the budget, and whose remainder cases pass the size check.
pub(super) fn reference(claim: &Claim) -> Ref {
    match reference_inner(claim) {
        Ok(r) => r,
        Err(Stopped) => Ref::Error,
    }
}

fn reference_inner(claim: &Claim) -> Result<Ref, Stopped> {
    let lists: Vec<Vec<Q>> = claim.vars.iter().map(|(_, d)| search_values(*d)).collect();
    if let Some(vals) = first_false(claim, &lists)? {
        return Ok(Ref::Refuted(named(claim, &vals)));
    }
    if claim.vars.iter().all(|(_, d)| matches!(d, Dom::Range(..))) {
        let cases: usize = lists.iter().map(Vec::len).product();
        let word = if cases == 1 { "case" } else { "cases" };
        return Ok(Ref::Proved(format!("by checking {cases} {word}")));
    }
    if let Some(r) = ref_identity(claim) {
        return Ok(r);
    }
    if let Some(r) = ref_remainder(claim)? {
        return Ok(r);
    }
    if let Some(r) = ref_signs(claim)? {
        return Ok(r);
    }
    if let Some(r) = ref_squares(claim) {
        return Ok(r);
    }
    if let Some(r) = ref_induction(claim)? {
        return Ok(r);
    }
    if let Some(r) = ref_linear(claim) {
        return Ok(r);
    }
    ref_literals(claim)
}

/// A literal of a bound: `Lit(n, 0)` or `-` before one.
fn signed_whole(e: &E) -> Option<i64> {
    match e {
        E::Lit(n, 0) => Some(*n),
        E::Neg(x) => match &**x {
            E::Lit(n, 0) => Some(-*n),
            _ => None,
        },
        _ => None,
    }
}

/// Sign of terms with a bound premise `v >= c` (`v > c`, `c <= v`, `c < v`)
/// and a difference in `v` alone of degree at least 2.
fn ref_bounded(claim: &Claim, strict: bool, pos: bool) -> Result<Option<Ref>, Stopped> {
    let [Cond::Cmp(x, op, y)] = claim.conds.as_slice() else {
        return Ok(None);
    };
    let (v, c, gt) = match (x, op, y) {
        (E::Var(v), Op::Ge | Op::Gt, c) => (*v, c, *op == Op::Gt),
        (c, Op::Le | Op::Lt, E::Var(v)) => (*v, c, *op == Op::Lt),
        _ => return Ok(None),
    };
    let Some(c) = signed_whole(c) else {
        return Ok(None);
    };
    let dom = claim.vars[v].1;
    if !matches!(dom, Dom::Nat | Dom::Int) {
        return Ok(None);
    }
    let mut s = if gt { c + 1 } else { c };
    if dom == Dom::Nat {
        s = s.max(0);
    }
    let occ = in_comparison(claim);
    if occ
        .iter()
        .any(|w| !matches!(claim.vars[*w].1, Dom::Nat | Dom::Int))
    {
        return Ok(None);
    }
    let nv = claim.vars.len();
    let m = Mode {
        allowed: &occ,
        nv,
        item: false,
        lets: true,
        whole: true,
    };
    let (Some(p), Some(q)) = (poly(&claim.lhs, m, claim), poly(&claim.rhs, m, claim)) else {
        return Ok(None);
    };
    let d = if pos {
        p_add(&p, &p_scale(&q, Q::int(-1)))
    } else {
        p_add(&q, &p_scale(&p, Q::int(-1)))
    };
    if p_vars(&d) != vec![v] || d.keys().all(|e| e.iter().sum::<u32>() < 2) {
        return Ok(None);
    }
    let found = (0..=20).find(|t| {
        let r = p_add(&p_var(v, nv), &p_const(Q::int(s + t), nv));
        passes(&p_compose(&d, v, &r, nv), strict)
    });
    let Some(t) = found else {
        return Ok(None);
    };
    let start = s + t;
    if start > s && occ.iter().any(|w| *w != v) {
        return Ok(None);
    }
    for val in s..start {
        let mut vals = Vec::new();
        let mut empty = false;
        for (k, (_, d)) in claim.vars.iter().enumerate() {
            vals.push(if k == v {
                Q::int(val)
            } else {
                match d {
                    Dom::Range(lo, hi) => {
                        if lo > hi {
                            empty = true;
                        }
                        Q::int(*lo)
                    }
                    _ => Q::zero(),
                }
            });
        }
        if empty {
            continue;
        }
        if !holds(claim, &vals)? {
            return Ok(Some(Ref::Refuted(named(claim, &vals))));
        }
    }
    Ok(Some(Ref::Proved(if start == 0 {
        "by sign of terms".to_string()
    } else {
        format!("by sign of terms from {} = {start}", claim.vars[v].0)
    })))
}

/// The determinant of a square matrix, by expansion along the first row.
fn det(m: &[Vec<Q>]) -> Q {
    match m.len() {
        0 => Q::int(1),
        1 => m[0][0],
        n => {
            let mut total = Q::zero();
            for j in 0..n {
                let minor: Vec<Vec<Q>> = m[1..]
                    .iter()
                    .map(|row| {
                        row.iter()
                            .enumerate()
                            .filter(|(c, _)| *c != j)
                            .map(|(_, x)| *x)
                            .collect()
                    })
                    .collect();
                let t = m[0][j].mul(det(&minor));
                total = if j % 2 == 0 {
                    total.add(t)
                } else {
                    total.sub(t)
                };
            }
            total
        }
    }
}

/// Sum of squares, by Sylvester's criteria: semidefinite when every
/// principal minor is at least 0, definite when every leading one is
/// positive.
fn ref_squares(claim: &Claim) -> Option<Ref> {
    let (pos, strict) = match claim.op {
        Op::Ge => (true, false),
        Op::Gt => (true, true),
        Op::Le => (false, false),
        Op::Lt => (false, true),
        Op::Eq | Op::Ne => return None,
    };
    if !claim.conds.is_empty() {
        return None;
    }
    let occ = in_comparison(claim);
    if occ
        .iter()
        .any(|w| !matches!(claim.vars[*w].1, Dom::Nat | Dom::Int | Dom::Number))
    {
        return None;
    }
    let nv = claim.vars.len();
    let m = Mode {
        allowed: &occ,
        nv,
        item: false,
        lets: true,
        whole: false,
    };
    let p = poly(&claim.lhs, m, claim)?;
    let q = poly(&claim.rhs, m, claim)?;
    let d = if pos {
        p_add(&p, &p_scale(&q, Q::int(-1)))
    } else {
        p_add(&q, &p_scale(&p, Q::int(-1)))
    };
    let vs = p_vars(&d);
    let n = vs.len();
    let mut mat = vec![vec![Q::zero(); n + 1]; n + 1];
    let half = Q::new(1, 2);
    for (e, c) in &d {
        let mut ix: Vec<usize> = Vec::new();
        for (k, a) in e.iter().enumerate() {
            for _ in 0..*a {
                ix.push(vs.iter().position(|w| *w == k)?);
            }
        }
        match ix.as_slice() {
            [] => mat[n][n] = *c,
            [i] => {
                mat[*i][n] = c.mul(half);
                mat[n][*i] = c.mul(half);
            }
            [i, j] if i == j => mat[*i][*i] = *c,
            [i, j] => {
                mat[*i][*j] = c.mul(half);
                mat[*j][*i] = c.mul(half);
            }
            _ => return None,
        }
    }
    let size = n + 1;
    let ok = if strict {
        (1..=size).all(|k| {
            let lead: Vec<Vec<Q>> = mat[..k].iter().map(|r| r[..k].to_vec()).collect();
            let v = det(&lead);
            !v.is_neg() && !v.is_zero()
        })
    } else {
        (1u32..(1 << size)).all(|mask| {
            let idx: Vec<usize> = (0..size).filter(|i| mask & (1 << i) != 0).collect();
            let sub: Vec<Vec<Q>> = idx
                .iter()
                .map(|i| idx.iter().map(|j| mat[*i][*j]).collect())
                .collect();
            !det(&sub).is_neg()
        })
    };
    ok.then(|| Ref::Proved("by a sum of squares".to_string()))
}

/// A row `a·x + c >= 0`, or `> 0` when strict.
#[derive(Clone, Debug)]
struct LRow {
    a: Vec<i128>,
    c: i128,
    strict: bool,
}

/// `x - y` as whole coefficients and a constant, fractions cleared; `None`
/// when it is not of degree at most 1.
fn affine(claim: &Claim, x: &E, y: &E) -> Option<(Vec<i128>, i128)> {
    let all: Vec<usize> = (0..claim.vars.len()).collect();
    let nv = claim.vars.len();
    let m = Mode {
        allowed: &all,
        nv,
        item: false,
        lets: true,
        whole: false,
    };
    let d = p_add(
        &poly(x, m, claim)?,
        &p_scale(&poly(y, m, claim)?, Q::int(-1)),
    );
    let mut l: i128 = 1;
    for c in d.values() {
        let (_, den) = c.parts();
        l = l / gcd(l, den) * den;
    }
    let mut a = vec![0i128; nv];
    let mut k = 0i128;
    for (e, c) in &d {
        let (num, den) = c.parts();
        let v = num * (l / den);
        match e.iter().sum::<u32>() {
            0 => k = v,
            1 => a[e.iter().position(|x| *x == 1)?] = v,
            _ => return None,
        }
    }
    Some((a, k))
}

/// The systems (an `or` of `and`s) of `d op 0`.
fn lsystems(a: &[i128], c: i128, op: Op) -> Vec<Vec<LRow>> {
    let pos = |strict| LRow {
        a: a.to_vec(),
        c,
        strict,
    };
    let neg = |strict| LRow {
        a: a.iter().map(|x| -x).collect(),
        c: -c,
        strict,
    };
    match op {
        Op::Ge => vec![vec![pos(false)]],
        Op::Gt => vec![vec![pos(true)]],
        Op::Le => vec![vec![neg(false)]],
        Op::Lt => vec![vec![neg(true)]],
        Op::Eq => vec![vec![pos(false), neg(false)]],
        Op::Ne => vec![vec![pos(true)], vec![neg(true)]],
    }
}

fn negate(op: Op) -> Op {
    match op {
        Op::Eq => Op::Ne,
        Op::Ne => Op::Eq,
        Op::Lt => Op::Ge,
        Op::Le => Op::Gt,
        Op::Gt => Op::Le,
        Op::Ge => Op::Lt,
    }
}

/// A row over whole variables only: strict becomes `>= 1`, and the
/// coefficients are divided by their gcd, the constant rounded down; any
/// other row is divided by the gcd of all its numbers.
fn tighten_row(r: &mut LRow, whole: &[bool]) {
    let integral = r.a.iter().zip(whole).all(|(x, w)| *x == 0 || *w);
    if integral && r.strict {
        r.c -= 1;
        r.strict = false;
    }
    let mut g = r.a.iter().fold(0, |g, x| gcd(g, *x));
    if !integral {
        g = gcd(g, r.c);
    }
    if g > 1 {
        for x in &mut r.a {
            *x /= g;
        }
        r.c = if integral { r.c.div_euclid(g) } else { r.c / g };
    }
}

/// Whether eliminating the variables in order leaves a false row.
fn refuted_system(mut rows: Vec<LRow>, whole: &[bool]) -> bool {
    for i in 0..whole.len() {
        rows.iter_mut().for_each(|r| tighten_row(r, whole));
        let (zero, rest): (Vec<LRow>, Vec<LRow>) = rows.into_iter().partition(|r| r.a[i] == 0);
        let mut next = zero;
        for p in rest.iter().filter(|r| r.a[i] > 0) {
            for q in rest.iter().filter(|r| r.a[i] < 0) {
                if next.len() >= 128 {
                    return false;
                }
                let (u, w) = (-q.a[i], p.a[i]);
                next.push(LRow {
                    a: p.a.iter().zip(&q.a).map(|(x, y)| x * u + y * w).collect(),
                    c: p.c * u + q.c * w,
                    strict: p.strict || q.strict,
                });
            }
        }
        rows = next;
    }
    rows.iter_mut().for_each(|r| tighten_row(r, whole));
    rows.iter().any(|r| r.c < 0 || (r.strict && r.c <= 0))
}

/// Linear constraints: conditions and comparison affine, refuted system by
/// system after negating the comparison.
fn ref_linear(c: &Claim) -> Option<Ref> {
    let nv = c.vars.len();
    let mut bounds = Vec::new();
    let mut whole = Vec::new();
    for (i, (_, d)) in c.vars.iter().enumerate() {
        let unit = |s: i128, k: i128| {
            let mut a = vec![0; nv];
            a[i] = s;
            LRow {
                a,
                c: k,
                strict: false,
            }
        };
        match d {
            Dom::Nat => bounds.push(unit(1, 0)),
            Dom::Int | Dom::Number => {}
            Dom::Range(lo, hi) => {
                bounds.push(unit(1, -i128::from(*lo)));
                bounds.push(unit(-1, i128::from(*hi)));
            }
        }
        whole.push(*d != Dom::Number);
    }
    let mut systems: Vec<Vec<LRow>> = vec![Vec::new()];
    let mut parts: Vec<(E, Op, E)> = Vec::new();
    for cd in &c.conds {
        let Cond::Cmp(x, op, y) = cd else {
            return None;
        };
        parts.push((x.clone(), *op, y.clone()));
    }
    parts.push((c.lhs.clone(), negate(c.op), c.rhs.clone()));
    for (x, op, y) in &parts {
        let (a, k) = affine(c, x, y)?;
        let alts = lsystems(&a, k, *op);
        let mut next = Vec::new();
        for s in &systems {
            for t in &alts {
                let mut u = s.clone();
                u.extend(t.iter().cloned());
                next.push(u);
            }
        }
        systems = next;
    }
    for s in systems {
        let mut rows = bounds.clone();
        rows.extend(s);
        if !refuted_system(rows, &whole) {
            return None;
        }
    }
    let numbers = c.vars.iter().any(|(_, d)| *d == Dom::Number);
    Some(Ref::Proved(
        if numbers {
            "by linear constraints"
        } else {
            "by linear integer constraints"
        }
        .to_string(),
    ))
}

/// The whole-number literals of `e`, read with a `-` before them.
fn literals_of(e: &E, out: &mut Vec<i64>) {
    match e {
        E::Lit(n, 0) => out.push(*n),
        E::Neg(x) if matches!(**x, E::Lit(_, 0)) => {
            if let E::Lit(n, 0) = **x {
                out.push(-n);
            }
        }
        E::Lit(..) | E::Var(_) | E::I | E::Let(_) => {}
        E::Neg(x) | E::Abs(x) => literals_of(x, out),
        E::Add(x, y) | E::Sub(x, y) | E::Mul(x, y) | E::Pow(x, y) | E::Div(x, y) | E::Mod(x, y) => {
            literals_of(x, out);
            literals_of(y, out);
        }
        E::Sum(item, start, end) => {
            literals_of(item, out);
            out.push(*start);
            literals_of(end, out);
        }
        E::F(_, args) => args.iter().for_each(|a| literals_of(a, out)),
    }
}

fn uses_sums_or_calls(e: &E) -> bool {
    match e {
        E::Sum(..) | E::F(..) => true,
        E::Lit(..) | E::Var(_) | E::I | E::Let(_) => false,
        E::Neg(x) | E::Abs(x) => uses_sums_or_calls(x),
        E::Add(x, y) | E::Sub(x, y) | E::Mul(x, y) | E::Pow(x, y) | E::Div(x, y) | E::Mod(x, y) => {
            uses_sums_or_calls(x) || uses_sums_or_calls(y)
        }
    }
}

/// The second part of the counterexample search: `L - 1`, `L` and `L + 1`
/// for each literal `L` in ascending order, added to each variable's small
/// values; the combinations of small values only are skipped.
fn ref_literals(claim: &Claim) -> Result<Ref, Stopped> {
    if claim.vars.iter().any(|(_, d)| matches!(d, Dom::Range(..))) {
        return Ok(Ref::Unknown);
    }
    let mut lits = Vec::new();
    for c in &claim.conds {
        match c {
            Cond::Rem { h, r, .. } => {
                lits.push(*h);
                lits.push(*r);
            }
            Cond::Cmp(x, _, y) => {
                literals_of(x, &mut lits);
                literals_of(y, &mut lits);
            }
        }
    }
    literals_of(&claim.lhs, &mut lits);
    literals_of(&claim.rhs, &mut lits);
    lits.sort_unstable();
    lits.dedup();
    let mut lists = Vec::new();
    let mut added = false;
    let mut large = false;
    for (_, d) in &claim.vars {
        let mut list = search_values(*d);
        let small = list.len();
        for l in &lits {
            for x in [l - 1, *l, l + 1] {
                if *d == Dom::Nat && x < 0 {
                    continue;
                }
                let q = Q::int(x);
                if !list.contains(&q) {
                    list.push(q);
                    added = true;
                    large |= x.abs() > 300;
                }
            }
        }
        lists.push((list, small));
    }
    if !added {
        return Ok(Ref::Unknown);
    }
    let calls =
        !claim.defs.is_empty() || uses_sums_or_calls(&claim.lhs) || uses_sums_or_calls(&claim.rhs);
    let combos: usize = lists.iter().map(|(l, _)| l.len()).product();
    if (calls && large) || combos > 2500 {
        return Ok(Ref::Unpredictable);
    }
    let mut idx = vec![0usize; lists.len()];
    loop {
        if idx.iter().zip(&lists).any(|(i, (_, n))| i >= n) {
            let vals: Vec<Q> = idx.iter().zip(&lists).map(|(i, (l, _))| l[*i]).collect();
            if !holds(claim, &vals)? {
                return Ok(Ref::Refuted(named(claim, &vals)));
            }
        }
        let mut k = idx.len();
        loop {
            if k == 0 {
                return Ok(Ref::Unknown);
            }
            k -= 1;
            idx[k] += 1;
            if idx[k] < lists[k].0.len() {
                break;
            }
            idx[k] = 0;
        }
    }
}

/// Which methods' shapes hold for the claim, by the reference's recognisers
/// (for the claims just outside a shape).
pub(super) fn shape_holds(claim: &Claim, method: &str) -> bool {
    match method {
        "identity" => {
            let occ = in_comparison(claim);
            claim.op == Op::Eq
                && symbolic_conditions(claim)
                && poly(
                    &claim.lhs,
                    Mode {
                        allowed: &occ,
                        nv: claim.vars.len(),
                        item: false,
                        lets: true,
                        whole: false,
                    },
                    claim,
                )
                .is_some()
                && poly(
                    &claim.rhs,
                    Mode {
                        allowed: &occ,
                        nv: claim.vars.len(),
                        item: false,
                        lets: true,
                        whole: false,
                    },
                    claim,
                )
                .is_some()
        }
        "squares" => ref_squares(claim).is_some(),
        "remainder" | "signs" | "induction" => {
            // A verdict of the reference's method means its shape held.
            let r = match method {
                "remainder" => ref_remainder(claim),
                "signs" => ref_signs(claim),
                _ => ref_induction(claim),
            };
            matches!(r, Ok(Some(_)) | Err(_))
        }
        _ => false,
    }
}

//! Tests of the `solve` methods: the documents' examples, generated equations with known
//! solution sets, every candidate substituted back with `formula::check_candidate`, and
//! equations just outside each kind, which must be `unknown`.

use std::cmp::Ordering;

use crate::budget::{Budget, Limits};
use crate::engine::{Candidate, Completeness, Relation, SolveOutcome};
use crate::formula::{
    CandidateCheck, ExactValue, Formula, Func, Interval, Rel, Symbol, check_candidate, exact_value,
    formula_text, verify_intervals,
};
use crate::num::{Int, Rat};
use crate::testkit::{Rng, property};

use super::solve_with;

// ---------------------------------------------------------------------------------------
// A small reader for formulas in tests: numbers, symbols, + - * / ^, unary minus, brackets
// and the six functions. `^` binds tighter than unary minus and is right-associative.

pub(crate) struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

pub(crate) fn f(text: &str) -> Formula {
    let mut r = Reader {
        s: text.as_bytes(),
        i: 0,
    };
    let e = r.sum();
    r.ws();
    assert_eq!(r.i, r.s.len(), "trailing text in {text:?}");
    e
}

impl Reader<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i) == Some(&b' ') {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn sum(&mut self) -> Formula {
        let mut a = self.product();
        loop {
            if self.eat(b'+') {
                a = Formula::plus(a, self.product());
            } else if self.eat(b'-') {
                a = Formula::minus(a, self.product());
            } else {
                return a;
            }
        }
    }
    fn product(&mut self) -> Formula {
        let mut a = self.unary();
        loop {
            if self.eat(b'*') {
                a = Formula::times(a, self.unary());
            } else if self.eat(b'/') {
                a = Formula::over(a, self.unary());
            } else {
                return a;
            }
        }
    }
    fn unary(&mut self) -> Formula {
        if self.eat(b'-') {
            Formula::negate(self.unary())
        } else {
            self.power()
        }
    }
    fn power(&mut self) -> Formula {
        let base = self.atom();
        if self.eat(b'^') {
            Formula::pow(base, self.unary())
        } else {
            base
        }
    }
    fn atom(&mut self) -> Formula {
        self.ws();
        if self.eat(b'(') {
            let e = self.sum();
            assert!(self.eat(b')'));
            return e;
        }
        let start = self.i;
        let c = self.s[self.i];
        if c.is_ascii_digit() {
            while self.i < self.s.len()
                && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.')
            {
                self.i += 1;
            }
            let t = std::str::from_utf8(&self.s[start..self.i]).unwrap();
            return Formula::num(Rat::parse_literal(t, 1000).unwrap());
        }
        while self.i < self.s.len() && self.s[self.i].is_ascii_alphanumeric() {
            self.i += 1;
        }
        let name = std::str::from_utf8(&self.s[start..self.i]).unwrap();
        if let Some(func) = Func::from_name(name) {
            assert!(self.eat(b'('));
            let a = self.sum();
            assert!(self.eat(b')'));
            return Formula::call(func, a);
        }
        Formula::symbol(Symbol::new(name))
    }
}

pub(crate) fn budget() -> Budget {
    Budget::new(Limits::DEFAULT)
}

fn sym(s: &str) -> Symbol {
    Symbol::new(s)
}

fn rel_of(text: &str) -> Relation {
    for (op, rel) in [
        ("<=", Rel::Le),
        (">=", Rel::Ge),
        ("<", Rel::Lt),
        (">", Rel::Gt),
        ("=", Rel::Eq),
    ] {
        if let Some((l, r)) = text.split_once(op) {
            return Relation {
                lhs: f(l),
                rel,
                rhs: f(r),
            };
        }
    }
    panic!("no relation in {text}")
}

fn solve1(text: &str) -> (Relation, SolveOutcome) {
    let rel = rel_of(text);
    let out = solve_with(std::slice::from_ref(&rel), &[sym("x")], &mut budget()).unwrap();
    (rel, out)
}

fn ftext(g: &Formula) -> String {
    formula_text(g, &mut budget()).unwrap()
}

fn exact_text(v: &ExactValue) -> String {
    v.to_string()
}

fn interval_text(i: &Interval) -> String {
    let end = |b: &crate::formula::Bound, low: bool| {
        let op = if b.closed { "<=" } else { "<" };
        if low {
            format!("{} {op} ", exact_text(&b.value))
        } else {
            format!(" {op} {}", exact_text(&b.value))
        }
    };
    match (&i.low, &i.high) {
        (None, None) => "every x".into(),
        (Some(l), None) => format!("x{}", end(l, false).replace('<', ">")),
        (None, Some(h)) => format!("x{}", end(h, false)),
        (Some(l), Some(h)) => format!("{}x{}", end(l, true), end(h, false)),
    }
}

/// The candidates as text, in the order given.
fn texts(out: &SolveOutcome) -> Vec<String> {
    out.candidates
        .iter()
        .map(|c| match c {
            Candidate::Values(a) => {
                let mut parts: Vec<String> = a
                    .values
                    .iter()
                    .map(|(s, v)| format!("{} = {}", s.name(), ftext(v)))
                    .collect();
                if a.values.is_empty() {
                    parts.push(format!(
                        "every {}",
                        a.free
                            .iter()
                            .map(|s| s.name().to_string())
                            .collect::<Vec<_>>()
                            .join(" and ")
                    ));
                } else if !a.free.is_empty() {
                    parts.push(format!(
                        "for every {}",
                        a.free
                            .iter()
                            .map(|s| s.name().to_string())
                            .collect::<Vec<_>>()
                            .join(" and ")
                    ));
                }
                let mut t = parts.join(", ");
                if !a.conditions.is_empty() {
                    let cs: Vec<String> = a
                        .conditions
                        .iter()
                        .map(|c| format!("{} {} {}", ftext(&c.lhs), c.op.text(), ftext(&c.rhs)))
                        .collect();
                    t.push_str(&format!(", if {}", cs.join(" and ")));
                }
                t
            }
            Candidate::Interval(i) => interval_text(i),
        })
        .collect()
}

fn complete(text: &str, want: &[&str]) {
    let (_, out) = solve1(text);
    assert_eq!(out.completeness, Completeness::Complete, "{text}");
    assert_eq!(texts(&out), want, "{text}");
}

fn unknown(text: &str) {
    let (_, out) = solve1(text);
    assert_eq!(
        out.completeness,
        Completeness::Unknown,
        "{text}: {:?}",
        texts(&out)
    );
}

/// What the interpreter's check says of each candidate of a one-unknown outcome.
fn checks(rel: &Relation, out: &SolveOutcome) -> Vec<CandidateCheck> {
    out.candidates
        .iter()
        .map(|c| match c {
            Candidate::Values(a) => {
                check_candidate(&rel.lhs, rel.rel, &rel.rhs, &a.values, &mut budget()).unwrap()
            }
            Candidate::Interval(_) => panic!("interval"),
        })
        .collect()
}

// ---------------------------------------------------------------------------------------
// The documents' examples and the corpus cases of the methods.

#[test]
fn the_design_document_examples() {
    complete("3 * x + 7 = 22", &["x = 5"]);
    complete("x^2 - 5 * x + 6 = 0", &["x = 2", "x = 3"]);
    let (rel, out) = solve1("sqrt(x + 3) = x - 3");
    assert_eq!(out.completeness, Completeness::Complete);
    assert_eq!(texts(&out), ["x = 1", "x = 6"]);
    assert_eq!(
        checks(&rel, &out),
        [CandidateCheck::Fails, CandidateCheck::Holds]
    );
    complete("a * x + b = c", &["x = (c - b) / a, if a != 0"]);
    // Rate of change: the derivative of x * (10 - x), solved.
    complete("-2 * x + 10 = 0", &["x = 5"]);
}

#[test]
fn the_corpus_cases() {
    complete("abs(2 * x - 1) = x + 2", &["x = -1/3", "x = 3"]);
    complete("abs(x - 1) = 3", &["x = -2", "x = 4"]);
    complete("2 / (x + 1) = 1 / (x - 1)", &["x = 3"]);
    complete("x^2 / (x - 1) = 1 / (x - 1)", &["x = -1"]);
    complete("1 / x = 4", &["x = 0.25"]);
    complete("3^(x + 1) = 81", &["x = 3"]);
    complete("2^x = 32", &["x = 5"]);
    complete("x^2 - 5 * x + 4 <= 0", &["1 <= x <= 4"]);
    complete("x^2 >= 4", &["x <= -2", "x >= 2"]);
    complete("3 * x < 1", &["x < 1/3"]);
    complete("x^2 < 2", &["-sqrt(2) < x < sqrt(2)"]);
    complete("2 * x + 1 > 5", &["x > 2"]);
    complete("-2 * x >= 6", &["x <= -3"]);
    complete("x^2 - 5 * x + 6 > 0", &["x < 2", "x > 3"]);
    complete("x^2 < 4", &["-2 < x < 2"]);
    complete("5 * x - 2 = 3 * x + 6", &["x = 4"]);
    complete("2 * x - 3 = 4", &["x = 3.5"]);
    complete("2 * (x + 1) = 2 * x + 2", &["every x"]);
    complete("3 * x = 1", &["x = 1/3"]);
    complete("x + 1 = x", &[]);
    complete("x^2 = 9", &["x = -3", "x = 3"]);
    unknown("sin(x) = 1 / 2");
    complete("x^2 - 2 * x + 1 = 0", &["x = 1"]);
    complete("2 * x^2 - 3 * x + 1 = 0", &["x = 0.5", "x = 1"]);
    complete(
        "x^2 - x - 1 = 0",
        &["x = (1 - sqrt(5)) / 2", "x = (1 + sqrt(5)) / 2"],
    );
    complete("x^2 + 1 = 0", &[]);
    complete(
        "x^2 - 2 * x - 1 = 0",
        &["x = 1 - sqrt(2)", "x = 1 + sqrt(2)"],
    );
    complete("x^2 = 2", &["x = -sqrt(2)", "x = sqrt(2)"]);
    complete("x^2 = 4", &["x = -2", "x = 2"]);
    complete("sqrt(x) = -2", &["x = 4"]);
    complete("sqrt(2 * x + 1) = x - 1", &["x = 0", "x = 4"]);
    complete("sqrt(x) = 3", &["x = 9"]);
    complete("2 * x + b = c", &["x = c / 2 - b / 2"]);
    complete("a * x = b", &["x = b / a, if a != 0"]);
    complete("a * b * x = c", &["x = c / (a * b), if a != 0 and b != 0"]);
    complete("x - 1 = 0", &["x = 1"]);
}

fn system(eqs: &[&str], unknowns: &[&str]) -> SolveOutcome {
    let rels: Vec<Relation> = eqs.iter().map(|e| rel_of(e)).collect();
    let us: Vec<Symbol> = unknowns.iter().map(|u| sym(u)).collect();
    solve_with(&rels, &us, &mut budget()).unwrap()
}

#[test]
fn the_corpus_systems() {
    let cases: [(&[&str], &[&str], &[&str]); 5] = [
        (
            &["x + y = 3", "2 * x + 2 * y = 6"],
            &["x", "y"],
            &["x = -y + 3, for every y"],
        ),
        (&["x + y = 1", "x + y = 2"], &["x", "y"], &[]),
        (&["x + y = 3", "x - y = 1"], &["y", "x"], &["y = 1, x = 2"]),
        (
            &["x + y + z = 6", "x - y = 0", "z = 2 * x"],
            &["x", "y", "z"],
            &["x = 1.5, y = 1.5, z = 3"],
        ),
        (&["x + y = 3", "x - y = 1"], &["x", "y"], &["x = 2, y = 1"]),
    ];
    for (eqs, us, want) in cases {
        let out = system(eqs, us);
        assert_eq!(out.completeness, Completeness::Complete, "{eqs:?}");
        assert_eq!(texts(&out), want, "{eqs:?}");
    }
}

#[test]
fn degenerate_and_symbolic_cases() {
    complete("x = x", &["every x"]);
    complete("0 * x = 5", &[]);
    complete("1 = 2", &[]);
    complete("x / a = b", &["x = a * b, if a != 0"]);
    complete("(a + b) * x = 1", &["x = 1 / (a + b), if a + b != 0"]);
    complete(
        "(a^2 + a * b) * x = c",
        &["x = c / (a^2 + a * b), if a != 0 and a + b != 0"],
    );
    complete("a * x = a * x", &["every x"]);
    complete("x / a = x / a", &["every x, if a != 0"]);
    // Every x if b = c, otherwise none: needs an equation as a condition.
    unknown("x + b = x + c");
    complete("x + 2 * x = 3 * x + 1", &[]);
    complete("4^(1 / 2) * x = sqrt(9)", &["x = 1.5"]);
    complete("x^2 + 2 * x + 1 > 0", &["x < -1", "x > -1"]);
    complete("x^2 + 2 * x + 1 <= 0", &["-1 <= x <= -1"]);
    complete("x^2 + 1 > 0", &["every x"]);
    complete("x^2 + 1 < 0", &[]);
    complete("x + 1 > x", &["every x"]);
    complete("x < x", &[]);
    complete("2^x = 1", &["x = 0"]);
    complete("2^x = -4", &[]);
    complete("4^x = 2", &["x = 0.5"]);
    complete("(1 / 2)^x = 8", &["x = -3"]);
    complete("2^x = 4^(x - 1)", &["x = 2"]);
    complete("8^x = (1 / 4)^(x + 1)", &["x = -0.4"]);
    complete("2^(x^2) = 16", &["x = -2", "x = 2"]);
    complete("2^(a * x) = 8", &["x = 3 / a, if a != 0"]);
    complete("1 / (x - 1) = 1 / (x - 1) + 1", &[]);
    complete("x / (x * x) = 2", &["x = 0.5"]);
    complete("abs(x) = -1", &[]);
    complete("abs(x - 2) = abs(2 * x + 1)", &["x = -3", "x = 1/3"]);
    complete("abs(x^2 - 4) = 0", &["x = -2", "x = 2"]);
    complete("abs(x) + abs(x - 2) = 4", &["x = -1", "x = 3"]);
    complete("1 / sqrt(x) = 2", &["x = 0.25"]);
    complete("sqrt(x)^2 = 4", &["x = 4"]);
    complete("x^(1 / 2) = 5", &["x = 25"]);
    complete("sqrt(x^2 + 1) = 1", &["x = 0"]);
    complete("sqrt(2) * x = 2", &["x = sqrt(2)"]);
    complete("x + sqrt(2) = 1", &["x = 1 - sqrt(2)"]);
    complete("x / sqrt(8) = 1 + sqrt(2)", &["x = 4 + 2 * sqrt(2)"]);
    complete("(sqrt(2) - sqrt(2)) * x = 1", &[]);
    complete("sqrt(8) * x = sqrt(2) * 2 * x", &["every x"]);
    complete("(1 + sqrt(5)) * x = 2", &["x = (-1 + sqrt(5)) / 2"]);
}

#[test]
fn rejected_and_discarded_values() {
    // A zero denominator is discarded by the method.
    complete("x / (x - 2) = 2 / (x - 2)", &[]);
    // Every value but 1: an answer the documents do not show.
    unknown("1 / (x - 1) = 1 / (x - 1)");
    // A value outside its case is discarded too: |x - 1| = x - 5 has no solution.
    complete("abs(x - 1) = x - 5", &[]);
    // Squaring adds roots; they stay for the interpreter to reject.
    let (rel, out) = solve1("sqrt(x) = x - 2");
    assert_eq!(texts(&out), ["x = 1", "x = 4"]);
    assert_eq!(
        checks(&rel, &out),
        [CandidateCheck::Fails, CandidateCheck::Holds]
    );
}

#[test]
fn outside_the_kinds_is_unknown() {
    for text in [
        "sin(x) = 0",
        "exp(x) = 1",
        "log(x) = 0",
        "sqrt(x) + sqrt(x + 1) = x",
        "x^x = 4",
        "2^x = 3",
        "2^x = 3^x",
        "a * x < 1",
        "abs(x) = x",
        "sqrt(x^2) = x",
        "x / x = 1",
        "x^a = 2",
        "sqrt(2) * x = sqrt(3)",
        "sqrt(2) * x^2 = 1",
        "sqrt(2) * x = y",
        "a / x = b",
    ] {
        unknown(text);
    }
    for (eqs, us) in [
        (&["x + y = a", "x + y = b"][..], &["x", "y"][..]),
        (&["x < 1", "y = 1"][..], &["x", "y"][..]),
        (&["x = 1"][..], &["x", "x"][..]),
    ] {
        assert_eq!(
            system(eqs, us).completeness,
            Completeness::Unknown,
            "{eqs:?}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Generated equations with known solution sets.

fn rat(rng: &mut Rng, lim: i64) -> Rat {
    let n = rng.range_i64(-lim, lim);
    let d = rng.range_i64(1, 6);
    Rat::new(Int::from_i64(n), Int::from_i64(d)).unwrap()
}

fn num(r: &Rat) -> Formula {
    // Written as the program would: a negative number with a minus sign.
    if r.is_negative() {
        Formula::negate(Formula::num(r.neg()))
    } else {
        Formula::num(r.clone())
    }
}

fn x() -> Formula {
    Formula::symbol(sym("x"))
}

fn values_of(out: &SolveOutcome) -> Vec<ExactValue> {
    out.candidates
        .iter()
        .map(|c| match c {
            Candidate::Values(a) => {
                assert!(a.free.is_empty() && a.conditions.is_empty());
                let [(_, v)] = a.values.as_slice() else {
                    panic!("one value")
                };
                exact_value(v, &mut budget()).unwrap()
            }
            Candidate::Interval(_) => panic!("interval"),
        })
        .collect()
}

fn same_set(mut got: Vec<ExactValue>, mut want: Vec<ExactValue>) -> bool {
    got.sort_by(|a, b| a.cmp_exact(b));
    want.sort_by(|a, b| a.cmp_exact(b));
    want.dedup();
    got.len() == want.len()
        && got
            .iter()
            .zip(&want)
            .all(|(a, b)| a.cmp_exact(b) == Ordering::Equal)
}

fn run(rel: &Relation) -> SolveOutcome {
    solve_with(std::slice::from_ref(rel), &[sym("x")], &mut budget()).unwrap()
}

/// `k * (x - r1) * (x - r2)` spread over two sides with a random term added to both.
fn quadratic_relation(rng: &mut Rng, k: &Rat, r1: &Rat, r2: &Rat) -> Relation {
    let product = Formula::times(
        num(k),
        Formula::times(Formula::minus(x(), num(r1)), Formula::minus(x(), num(r2))),
    );
    let extra = Formula::times(num(&rat(rng, 9)), x());
    Relation {
        lhs: Formula::plus(product, extra.clone()),
        rel: Rel::Eq,
        rhs: extra,
    }
}

#[test]
fn generated_linear_equations() {
    property("linear", 0xA1_0001, 300, |rng| {
        let a = loop {
            let a = rat(rng, 20);
            if !a.is_zero() {
                break a;
            }
        };
        let r = rat(rng, 50);
        let shift = rat(rng, 30);
        // a * x + shift = a * r + shift, written unreduced.
        let rel = Relation {
            lhs: Formula::plus(Formula::times(num(&a), x()), num(&shift)),
            rel: Rel::Eq,
            rhs: Formula::plus(Formula::times(num(&a), num(&r)), num(&shift)),
        };
        let out = run(&rel);
        if out.completeness != Completeness::Complete {
            return Err("not complete".into());
        }
        if !same_set(values_of(&out), vec![ExactValue::Rat(r)]) {
            return Err(format!("{:?}", texts(&out)));
        }
        if checks(&rel, &out)
            .iter()
            .any(|c| *c != CandidateCheck::Holds)
        {
            return Err("a candidate fails".into());
        }
        Ok(())
    });
}

#[test]
fn generated_quadratics_with_rational_roots() {
    property("quadratic rational", 0xA1_0002, 300, |rng| {
        let k = loop {
            let k = rat(rng, 5);
            if !k.is_zero() {
                break k;
            }
        };
        let r1 = rat(rng, 12);
        let r2 = if rng.chance(1, 5) {
            r1.clone()
        } else {
            rat(rng, 12)
        };
        let rel = quadratic_relation(rng, &k, &r1, &r2);
        let out = run(&rel);
        if out.completeness != Completeness::Complete {
            return Err("not complete".into());
        }
        if !same_set(
            values_of(&out),
            vec![ExactValue::Rat(r1), ExactValue::Rat(r2)],
        ) {
            return Err(format!("{:?}", texts(&out)));
        }
        if checks(&rel, &out)
            .iter()
            .any(|c| *c != CandidateCheck::Holds)
        {
            return Err("a candidate fails".into());
        }
        Ok(())
    });
}

#[test]
fn generated_quadratics_with_irrational_or_no_roots() {
    property("quadratic irrational", 0xA1_0003, 300, |rng| {
        // (x - p)^2 = q: roots p ± sqrt(q) when q > 0, none when q < 0.
        let p = rat(rng, 10);
        let q = rat(rng, 30);
        let rel = Relation {
            lhs: Formula::pow(Formula::minus(x(), num(&p)), Formula::int(2)),
            rel: Rel::Eq,
            rhs: num(&q),
        };
        let out = run(&rel);
        if out.completeness != Completeness::Complete {
            return Err("not complete".into());
        }
        let got = values_of(&out);
        let want = match q.signum() {
            s if s < 0 => 0,
            0 => 1,
            _ => 2,
        };
        if got.len() != want {
            return Err(format!("{:?}", texts(&out)));
        }
        if got
            .windows(2)
            .any(|w| w[0].cmp_exact(&w[1]) != Ordering::Less)
        {
            return Err("not in rising order".into());
        }
        if checks(&rel, &out)
            .iter()
            .any(|c| *c != CandidateCheck::Holds)
        {
            return Err(format!("a candidate fails: {:?}", texts(&out)));
        }
        Ok(())
    });
}

#[test]
fn generated_rational_equations() {
    property("rational", 0xA1_0004, 300, |rng| {
        // (x - r1) * (x - r2) / (x - z) = 0, z sometimes a root: z is discarded.
        let r1 = rat(rng, 8);
        let r2 = rat(rng, 8);
        let z = match rng.below(3) {
            0 => r1.clone(),
            1 => r2.clone(),
            _ => rat(rng, 8),
        };
        let rel = Relation {
            lhs: Formula::over(
                Formula::times(Formula::minus(x(), num(&r1)), Formula::minus(x(), num(&r2))),
                Formula::minus(x(), num(&z)),
            ),
            rel: Rel::Eq,
            rhs: Formula::int(0),
        };
        let out = run(&rel);
        if out.completeness != Completeness::Complete {
            return Err("not complete".into());
        }
        let want: Vec<ExactValue> = [r1, r2]
            .into_iter()
            .filter(|r| *r != z)
            .map(ExactValue::Rat)
            .collect();
        if !same_set(values_of(&out), want) {
            return Err(format!("{:?}", texts(&out)));
        }
        if checks(&rel, &out)
            .iter()
            .any(|c| *c != CandidateCheck::Holds)
        {
            return Err("a candidate fails".into());
        }
        Ok(())
    });
}

#[test]
fn generated_radical_equations() {
    property("radical", 0xA1_0005, 300, |rng| {
        // sqrt(x + c) = x - d with a solution r: t = sqrt(r + c) >= 0, d = r - t.
        let r = rat(rng, 10);
        let t = rat(rng, 6).abs();
        let c = &(&t * &t) - &r;
        let d = &r - &t;
        let rel = Relation {
            lhs: Formula::call(Func::Sqrt, Formula::plus(x(), num(&c))),
            rel: Rel::Eq,
            rhs: Formula::minus(x(), num(&d)),
        };
        let out = run(&rel);
        if out.completeness != Completeness::Complete {
            return Err("not complete".into());
        }
        let got = values_of(&out);
        if !got
            .iter()
            .any(|v| v.cmp_exact(&ExactValue::Rat(r.clone())) == Ordering::Equal)
        {
            return Err(format!("missing {r}: {:?}", texts(&out)));
        }
        // Those that fail are exactly those with x - d < 0 (squaring's extra roots).
        for (v, check) in got.iter().zip(checks(&rel, &out)) {
            let right = v.sub(&ExactValue::Rat(d.clone())).unwrap();
            let should_hold = right.signum() >= 0;
            if should_hold != (check == CandidateCheck::Holds) {
                return Err(format!("{v}: {check:?}"));
            }
        }
        Ok(())
    });
}

#[test]
fn generated_absolute_equations() {
    property("absolute", 0xA1_0006, 300, |rng| {
        // |a x + b| = c x + e: the true solutions are the roots of the two linear cases that
        // satisfy the equation; every candidate must be one of them.
        let a = rat(rng, 5);
        let b = rat(rng, 5);
        let c = rat(rng, 5);
        let e = rat(rng, 5);
        let inner = Formula::plus(Formula::times(num(&a), x()), num(&b));
        let rel = Relation {
            lhs: Formula::call(Func::Abs, inner),
            rel: Rel::Eq,
            rhs: Formula::plus(Formula::times(num(&c), x()), num(&e)),
        };
        let out = run(&rel);
        // (a - c) x = e - b and (a + c) x = -(b + e): if either is 0 = 0 the answer is an
        // interval, which the method gives up on.
        let degenerate = (a == c && b == e) || (a == c.neg() && b == e.neg());
        if degenerate {
            return if out.completeness == Completeness::Unknown {
                Ok(())
            } else {
                Err(format!("degenerate but {:?}", texts(&out)))
            };
        }
        if out.completeness != Completeness::Complete {
            return Err("not complete".into());
        }
        let mut want = Vec::new();
        for (p, q) in [(&a - &c, &e - &b), (&a + &c, (&b + &e).neg())] {
            if !p.is_zero() {
                let v = Formula::num(q.checked_div(&p).unwrap());
                let ok = check_candidate(
                    &rel.lhs,
                    Rel::Eq,
                    &rel.rhs,
                    &[(sym("x"), v.clone())],
                    &mut budget(),
                )
                .unwrap();
                if ok == CandidateCheck::Holds {
                    want.push(exact_value(&v, &mut budget()).unwrap());
                }
            }
        }
        if !same_set(values_of(&out), want) {
            return Err(format!("{:?}", texts(&out)));
        }
        if checks(&rel, &out)
            .iter()
            .any(|c| *c != CandidateCheck::Holds)
        {
            return Err("a candidate fails".into());
        }
        Ok(())
    });
}

#[test]
fn generated_inequalities() {
    property("inequality", 0xA1_0007, 300, |rng| {
        let rel_kind = *rng.pick(&[Rel::Lt, Rel::Le, Rel::Gt, Rel::Ge]);
        let rel = if rng.chance(1, 3) {
            Relation {
                lhs: Formula::plus(Formula::times(num(&rat(rng, 6)), x()), num(&rat(rng, 6))),
                rel: rel_kind,
                rhs: num(&rat(rng, 6)),
            }
        } else {
            let k = rat(rng, 4);
            let (r1, r2) = (rat(rng, 6), rat(rng, 6));
            let mut q = quadratic_relation(rng, &k, &r1, &r2);
            q.rhs = Formula::plus(q.rhs, num(&rat(rng, 3)));
            q.rel = rel_kind;
            q
        };
        let out = run(&rel);
        if out.completeness != Completeness::Complete {
            return Err("not complete".into());
        }
        let intervals: Vec<Interval> = out
            .candidates
            .iter()
            .map(|c| match c {
                Candidate::Interval(i) => i.clone(),
                Candidate::Values(_) => panic!("values"),
            })
            .collect();
        if !verify_intervals(
            &rel.lhs,
            rel.rel,
            &rel.rhs,
            &sym("x"),
            &intervals,
            &mut budget(),
        )
        .unwrap()
        {
            return Err(format!("verify_intervals fails: {:?}", texts(&out)));
        }
        // And against direct evaluation on a grid of points.
        for i in -40..=40 {
            let p = Rat::new(Int::from_i64(i), Int::from_i64(4)).unwrap();
            let pv = Formula::num(p.clone());
            let holds = check_candidate(
                &rel.lhs,
                rel.rel,
                &rel.rhs,
                &[(sym("x"), pv)],
                &mut budget(),
            )
            .unwrap()
                == CandidateCheck::Holds;
            let covered = intervals
                .iter()
                .any(|iv| iv.contains(&ExactValue::Rat(p.clone())));
            if holds != covered {
                return Err(format!("at {p}: {:?}", texts(&out)));
            }
        }
        Ok(())
    });
}

#[test]
fn generated_exponentials() {
    property("exponential", 0xA1_0008, 200, |rng| {
        // (g^m)^(p x + q) = g^n: x = (n / m - q) / p.
        let g = Rat::from_i64(*rng.pick(&[2, 3, 5, 6, 10]));
        let g = if rng.chance(1, 3) {
            g.recip().unwrap()
        } else {
            g
        };
        let m = rng.range_i64(1, 4);
        let n = rng.range_i64(-6, 6);
        let p = loop {
            let p = rat(rng, 4);
            if !p.is_zero() {
                break p;
            }
        };
        let q = rat(rng, 4);
        let b = g.pow(&Rat::from_i64(m), 1000).unwrap();
        let c = g.pow(&Rat::from_i64(n), 1000).unwrap();
        let rel = Relation {
            lhs: Formula::pow(
                Formula::num(b),
                Formula::plus(Formula::times(num(&p), x()), num(&q)),
            ),
            rel: Rel::Eq,
            rhs: Formula::num(c),
        };
        let out = run(&rel);
        if out.completeness != Completeness::Complete {
            return Err(format!("not complete: {:?}", out.completeness));
        }
        let want = (&Rat::new(Int::from_i64(n), Int::from_i64(m)).unwrap() - &q)
            .checked_div(&p)
            .unwrap();
        if !same_set(values_of(&out), vec![ExactValue::Rat(want)]) {
            return Err(format!("{:?}", texts(&out)));
        }
        if checks(&rel, &out)
            .iter()
            .any(|c| *c != CandidateCheck::Holds)
        {
            return Err("a candidate fails".into());
        }
        Ok(())
    });
}

#[test]
fn generated_linear_systems() {
    property("system", 0xA1_0009, 200, |rng| {
        let n = rng.range_i64(2, 3) as usize;
        let names = ["x", "y", "z"];
        let us: Vec<Symbol> = names.iter().take(n).map(|s| sym(s)).collect();
        let solution: Vec<Rat> = (0..n).map(|_| rat(rng, 6)).collect();
        let mut rels = Vec::new();
        let mut matrix = Vec::new();
        for _ in 0..n {
            let row: Vec<Rat> = (0..n)
                .map(|_| Rat::from_i64(rng.range_i64(-4, 4)))
                .collect();
            let mut lhs = Formula::int(0);
            let mut total = Rat::zero();
            for (j, c) in row.iter().enumerate() {
                lhs = Formula::plus(lhs, Formula::times(num(c), Formula::symbol(us[j].clone())));
                total = &total + &(c * &solution[j]);
            }
            rels.push(Relation {
                lhs,
                rel: Rel::Eq,
                rhs: num(&total),
            });
            matrix.push(row);
        }
        let out = solve_with(&rels, &us, &mut budget()).unwrap();
        if out.completeness != Completeness::Complete {
            return Err("not complete".into());
        }
        let [Candidate::Values(a)] = out.candidates.as_slice() else {
            return Err(format!("{:?}", texts(&out)));
        };
        // Every relation must hold for the candidate, as an identity in the free unknowns.
        for r in &rels {
            let check = check_candidate(&r.lhs, Rel::Eq, &r.rhs, &a.values, &mut budget()).unwrap();
            if check != CandidateCheck::Holds {
                return Err(format!("{:?} fails", texts(&out)));
            }
        }
        // A regular matrix has the one solution.
        let det = determinant(&matrix);
        if !det.is_zero() {
            if !a.free.is_empty() {
                return Err("regular but free".into());
            }
            for (j, (_, v)) in a.values.iter().enumerate() {
                if exact_value(v, &mut budget()).unwrap() != ExactValue::Rat(solution[j].clone()) {
                    return Err(format!("{:?}", texts(&out)));
                }
            }
        } else if a.free.is_empty() {
            return Err("singular but nothing free".into());
        }
        Ok(())
    });
}

fn determinant(m: &[Vec<Rat>]) -> Rat {
    match m.len() {
        2 => &(&m[0][0] * &m[1][1]) - &(&m[0][1] * &m[1][0]),
        3 => {
            let minor = |a: usize, b: usize, c: usize, d: usize| {
                &(&m[1][a] * &m[2][b]) - &(&m[1][c] * &m[2][d])
            };
            let t0 = &m[0][0] * &minor(1, 2, 2, 1);
            let t1 = &m[0][1] * &minor(0, 2, 2, 0);
            let t2 = &m[0][2] * &minor(0, 1, 1, 0);
            &(&t0 - &t1) + &t2
        }
        _ => unreachable!(),
    }
}

#[test]
fn a_tiny_budget_runs_out_without_panicking() {
    let rel = rel_of("x^2 - x - 1 = 0");
    for steps in 0..60 {
        let mut b = Budget::new(Limits {
            steps,
            ..Limits::DEFAULT
        });
        let _ = solve_with(std::slice::from_ref(&rel), &[sym("x")], &mut b);
    }
}

#[test]
fn higher_degree_and_scaled_exponentials() {
    for eq in [
        "x^3 - x = 0",
        "x^3 = 8",
        "x^3 = 2",
        "x^4 = 2",
        "a * x^2 + x = 1",
        "2^x - 32 = 0",
        "3 * 2^x = 24",
    ] {
        let (_, out) = solve1(eq);
        assert_eq!(out.completeness, Completeness::Complete, "{eq}");
        assert!(!out.candidates.is_empty());
    }
    for eqs in [
        ["a * x + y = 1", "x - y = 0"],
        ["x * y = 1", "x + y = 2"],
        ["x^2 = 1", "y = 1"],
    ] {
        assert_eq!(
            system(&eqs, &["x", "y"]).completeness,
            Completeness::Complete
        );
    }
}

#[test]
fn distinct_sturm_counts_match_known_roots_and_multiplicities() {
    use crate::formula::Poly;
    let x = sym("x");
    let mut b = budget();
    let var = Poly::symbol(x.clone());
    let positive = var
        .mul(&var, &mut b)
        .unwrap()
        .add(&Poly::constant(Rat::one()), &mut b)
        .unwrap();
    for mask in 0..32u32 {
        let mut p = positive.clone();
        let mut roots = Vec::new();
        for i in -2..=2 {
            if mask & (1 << (i + 2)) == 0 {
                continue;
            }
            let r = Rat::from_i64(i);
            let term = var.sub(&Poly::constant(r.clone()), &mut b).unwrap();
            p = p
                .mul(
                    &term.pow(if i % 2 == 0 { 2 } else { 3 }, &mut b).unwrap(),
                    &mut b,
                )
                .unwrap();
            roots.push(r);
        }
        assert_eq!(
            super::sturm::count(&p, &x, None, &mut budget()).unwrap(),
            roots.len()
        );
        for (lo, hi) in [(-2, 2), (-1, 1), (0, 0), (1, 3), (-4, -2)] {
            let (lo, hi) = (Rat::from_i64(lo), Rat::from_i64(hi));
            let expected = roots.iter().filter(|r| **r >= lo && **r <= hi).count();
            assert_eq!(
                super::sturm::count(&p, &x, Some((&lo, &hi)), &mut budget()).unwrap(),
                expected,
                "mask {mask}, {lo}..{hi}"
            );
        }
    }
}

#[test]
fn isolated_and_mixed_radicals_are_verified() {
    for (eq, answer) in [
        ("sqrt(x) + sqrt(x + 1) = 3", "x = 16/9"),
        ("sqrt(sqrt(x)) = 2", "x = 16"),
        ("x^(1 / 3) = 2", "x = 8"),
        ("-2 = x^(1 / 3)", "x = -8"),
    ] {
        complete(eq, &[answer]);
        let (rel, out) = solve1(eq);
        assert_eq!(checks(&rel, &out), [CandidateCheck::Holds], "{eq}");
    }
    let (rel, out) = solve1("sqrt(x) - sqrt(x + 1) = 3");
    assert_eq!(checks(&rel, &out), [CandidateCheck::Fails]);
}

// ---------------------------------------------------------------------------------------
// Rational roots found directly, shares of the budget, inequalities beyond the quadratic,
// rational equations above degree 2 and systems solved by substitution.

/// `(x - r1) * (x - r2) * … = 0` as written.
fn product_of_roots(roots: &[&str]) -> String {
    let factors: Vec<String> = roots.iter().map(|r| format!("(x - ({r}))")).collect();
    format!("{} = 0", factors.join(" * "))
}

#[test]
fn rational_roots_are_found_directly() {
    complete(
        "(x - 1001) * (x - 1003) * (x - 1007) = 0",
        &["x = 1001", "x = 1003", "x = 1007"],
    );
    complete(
        &product_of_roots(&["21", "22", "23", "24", "25", "26"]),
        &["x = 21", "x = 22", "x = 23", "x = 24", "x = 25", "x = 26"],
    );
    let wide: Vec<String> = (1..=20)
        .flat_map(|k| [format!("-{k}"), format!("{k}")])
        .collect();
    let wide: Vec<&str> = wide.iter().map(String::as_str).collect();
    let (_, out) = solve1(&product_of_roots(&wide));
    assert_eq!(out.completeness, Completeness::Complete);
    assert_eq!(out.candidates.len(), 40);
    complete(
        "(3 * x - 7) * (1001 * x - 1) * (x^2 - 2) * (x^2 + 1) = 0",
        &["x = -sqrt(2)", "x = 1/1001", "x = sqrt(2)", "x = 7/3"],
    );
    // An irreducible cubic factor with one real root: the rest is found, and it is partial.
    let (_, out) = solve1("(x - 5)^2 * (x^3 - 2) * (2 * x + 1) = 0");
    assert_eq!(out.completeness, Completeness::Partial);
    assert_eq!(texts(&out), ["x = -0.5", "x = 5"]);
}

#[test]
fn a_method_that_runs_out_of_its_share_gives_up() {
    let wide: Vec<String> = (1..=20)
        .flat_map(|k| [format!("-{k}"), format!("{k}")])
        .collect();
    let wide: Vec<&str> = wide.iter().map(String::as_str).collect();
    let rel = rel_of(&product_of_roots(&wide));
    for steps in [2_000, 20_000, 60_000, 200_000] {
        let mut b = Budget::new(Limits {
            steps,
            ..Limits::DEFAULT
        });
        let out = solve_with(std::slice::from_ref(&rel), &[sym("x")], &mut b);
        let out = out.unwrap_or_else(|e| panic!("{steps}: {e:?}"));
        assert_ne!(out.completeness, Completeness::Complete, "{steps}");
        assert!(b.steps_remaining() > 0, "{steps}");
    }
}

#[test]
fn factor_splits_off_every_rational_root() {
    let parts = |g: &str| -> Vec<String> {
        let got = super::factor::factors(&f(g), &mut budget()).unwrap();
        got.iter().map(ftext).collect()
    };
    let large = "(x - 1001) * (x - 1003) * (x - 1007)";
    assert_eq!(parts(large), ["x - 1001", "x - 1003", "x - 1007"]);
    assert_eq!(
        parts("(x - 1001)^2 * (7 * x + 1) * (x^2 + 5)"),
        ["7 * x + 1", "x - 1001", "x - 1001", "x^2 + 5"]
    );
    // What Kronecker's method splits alone keeps its order; no rational root, no split.
    assert_eq!(
        parts("x^3 - 2 * x^2 - 5 * x + 6"),
        ["x - 1", "x - 3", "x + 2"]
    );
    assert_eq!(parts("(x^2 + 1001) * (x^2 + 1003)").len(), 1);
    // A share that runs out leaves a factor whole; whatever is returned multiplies back.
    let input = f(large);
    for steps in [2_000, 20_000, 60_000, 200_000] {
        let mut b = Budget::new(Limits {
            steps,
            ..Limits::DEFAULT
        });
        match super::factor::factors(&input, &mut b) {
            Ok(got) => {
                let product = got.into_iter().reduce(Formula::times).unwrap();
                let same = crate::formula::compare_eq(&input, &product, &mut budget()).unwrap();
                assert_eq!(same, crate::truth::Truth::True, "{steps}");
            }
            Err(super::Fail::Budget(_)) => {}
            Err(e) => panic!("{steps}: {e:?}"),
        }
    }
}

#[test]
fn inequalities_with_denominators_absolute_values_and_higher_degrees() {
    complete("abs(x - 2) < 3", &["-1 < x < 5"]);
    complete("(x - 1) / (x - 2) <= 0", &["1 <= x < 2"]);
    complete("x^3 - x > 0", &["-1 < x < 0", "x > 1"]);
    complete("1 / x < 2", &["x < 0", "x > 0.5"]);
    complete("x^3 > 0", &["x > 0"]);
    complete("abs(x) < 1", &["-1 < x < 1"]);
    complete("1 / x^2 > 0", &["x < 0", "x > 0"]);
    complete("x / x >= 1", &["x < 0", "x > 0"]);
    complete("abs(x) >= x", &["every x"]);
    complete("abs(x) < x", &[]);
    complete(
        "abs(x^2 - 2) <= 1",
        &["-sqrt(3) <= x <= -1", "1 <= x <= sqrt(3)"],
    );
    complete("abs(x - 1) + abs(x + 1) < 4", &["-2 < x < 2"]);
    complete(
        "(x^2 - 2) / (x - 1) >= 0",
        &["-sqrt(2) <= x < 1", "x >= sqrt(2)"],
    );
    complete("x^4 - 5 * x^2 + 4 <= 0", &["-2 <= x <= -1", "1 <= x <= 2"]);
    complete("(x - 1)^2 * (x + 2) >= 0", &["x >= -2"]);
    // A break point not found exactly: no method applies.
    unknown("x^3 - 2 > 0");
    unknown("abs(x^3 - 2) < 1");
    unknown("a / x < 1");
}

#[test]
fn rational_equations_above_degree_two() {
    complete("x^3 / (x + 1) = 0", &["x = 0"]);
    complete(
        "x^2 / (x - 1) = x^3",
        &["x = (1 - sqrt(5)) / 2", "x = 0", "x = (1 + sqrt(5)) / 2"],
    );
    // The roots 1 and 2 make a denominator zero.
    complete(
        "(x - 1) * (x - 2) * (x - 3) * (x + 4) / ((x - 1) * (x - 2)) = 0",
        &["x = -4", "x = 3"],
    );
    let (_, out) = solve1("(x^3 - 2) * (x - 3) / (x + 1) = 0");
    assert_eq!(out.completeness, Completeness::Partial);
    assert_eq!(texts(&out), ["x = 3"]);
    unknown("(x^3 - 2) / (x + 1) = 0");
}

#[test]
fn systems_with_an_equation_linear_in_one_unknown() {
    let out = system(&["x^2 + y^2 = 25", "y = x^2 - 5"], &["x", "y"]);
    assert_eq!(out.completeness, Completeness::Complete);
    let mut got = texts(&out);
    got.sort();
    assert_eq!(got, ["x = -3, y = 4", "x = 0, y = -5", "x = 3, y = 4"]);
    let out = system(
        &["x + y + z = 6", "x - y = 1", "x * z = 4"],
        &["x", "y", "z"],
    );
    assert_eq!(out.completeness, Completeness::Complete);
    assert_eq!(out.candidates.len(), 2);
    let out = system(&["x^2 = y", "y^2 = x"], &["x", "y"]);
    assert_eq!(out.completeness, Completeness::Complete);
    let mut got = texts(&out);
    got.sort();
    assert_eq!(got, ["x = 0, y = 0", "x = 1, y = 1"]);
    // The resulting polynomial has real roots not found exactly.
    let out = system(&["x^2 + y^2 = 1", "y = x^3"], &["x", "y"]);
    assert_eq!(out.completeness, Completeness::Unknown);
    // Another symbol: not this method.
    let out = system(&["x^2 + y^2 = a", "y = x^2"], &["x", "y"]);
    assert_eq!(out.completeness, Completeness::Unknown);
}

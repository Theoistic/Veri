//! Tests of the formula module: every formula and exact root the documents print, property
//! tests against a slow, independent evaluator, and hostile inputs.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::*;
use crate::budget::{Budget, BudgetError, Limits};
use crate::num::{Int, Nat, Rat};
use crate::testkit::{Rng, property};
use crate::truth::Truth;

// ---------------------------------------------------------------------------------------------
// Helpers: a budget, a tiny parser for formula text, and an independent evaluator.

fn budget() -> Budget {
    Budget::new(Limits::DEFAULT)
}

fn big_budget() -> Budget {
    Budget::new(Limits {
        steps: 50_000_000,
        ..Limits::DEFAULT
    })
}

fn sym(name: &str) -> Symbol {
    Symbol::new(name)
}

fn rat(n: i64, d: i64) -> Rat {
    Rat::new(Int::from_i64(n), Int::from_i64(d)).unwrap()
}

/// Reads formula text as grammar.md section 4.1 does, for the operators a formula uses. A test
/// helper; recursion is fine on test input.
struct P<'a> {
    s: &'a [u8],
    i: usize,
}

fn parse(text: &str) -> Formula {
    assert!(
        !text.contains("--"),
        "a printed formula never holds `--`: {text}"
    );
    let mut p = P {
        s: text.as_bytes(),
        i: 0,
    };
    let f = p.additive();
    p.ws();
    assert_eq!(p.i, p.s.len(), "trailing text in {text}");
    f
}

impl P<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i) == Some(&b' ') {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.i).copied()
    }
    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn additive(&mut self) -> Formula {
        let mut f = self.term();
        loop {
            if self.eat(b'+') {
                f = Formula::plus(f, self.term());
            } else if self.eat(b'-') {
                f = Formula::minus(f, self.term());
            } else {
                return f;
            }
        }
    }
    fn term(&mut self) -> Formula {
        let mut f = self.unary();
        loop {
            if self.eat(b'*') {
                f = Formula::times(f, self.unary());
            } else if self.eat(b'/') {
                f = Formula::over(f, self.unary());
            } else {
                return f;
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
        let base = self.primary();
        if self.eat(b'^') {
            Formula::pow(base, self.exponent())
        } else {
            base
        }
    }
    fn exponent(&mut self) -> Formula {
        if self.eat(b'-') {
            Formula::negate(self.exponent())
        } else {
            self.power()
        }
    }
    fn primary(&mut self) -> Formula {
        let c = self.peek().expect("an operand");
        if self.eat(b'(') {
            let f = self.additive();
            assert!(self.eat(b')'));
            return f;
        }
        let start = self.i;
        if c.is_ascii_digit() {
            while self
                .s
                .get(self.i)
                .is_some_and(|b| b.is_ascii_digit() || *b == b'.')
            {
                self.i += 1;
            }
            let t = std::str::from_utf8(&self.s[start..self.i]).unwrap();
            return Formula::num(Rat::parse_literal(t, 100_000).unwrap());
        }
        while self
            .s
            .get(self.i)
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
        {
            self.i += 1;
        }
        let name = std::str::from_utf8(&self.s[start..self.i]).unwrap();
        assert!(!name.is_empty(), "unexpected text at {}", self.i);
        if self.s.get(self.i) == Some(&b'(') {
            self.i += 1;
            let arg = self.additive();
            assert!(self.eat(b')'));
            return Formula::call(Func::from_name(name).expect("a function"), arg);
        }
        Formula::symbol(sym(name))
    }
}

/// The canonical text of a formula.
fn text(f: &Formula) -> String {
    formula_text(f, &mut budget()).unwrap()
}

/// The canonical text of formula text.
fn canon(s: &str) -> String {
    text(&parse(s))
}

fn expand_text(s: &str) -> String {
    let mut b = budget();
    let e = expand(&parse(s), &mut b).unwrap();
    print_raw(&e, &mut b).unwrap()
}

/// A slow, independent evaluator over fractions: `None` where the formula is undefined or not
/// rational (a zero divisor, a function, a fractional power).
fn eval(f: &Formula, point: &BTreeMap<Symbol, Rat>) -> Option<Rat> {
    Some(match f.kind() {
        Kind::Num(r) => r.clone(),
        Kind::Sym(s) => point.get(s)?.clone(),
        Kind::Neg(a) => eval(a, point)?.neg(),
        Kind::Add(a, b) => eval(a, point)? + eval(b, point)?,
        Kind::Sub(a, b) => eval(a, point)? - eval(b, point)?,
        Kind::Mul(a, b) => eval(a, point)? * eval(b, point)?,
        Kind::Div(a, b) => eval(a, point)?.checked_div(&eval(b, point)?).ok()?,
        Kind::Pow(a, b) => {
            let e = eval(b, point)?;
            if !e.is_whole() || e.abs() > Rat::from_i64(40) {
                return None;
            }
            eval(a, point)?.pow(&e, 100_000).ok()?
        }
        Kind::Call(..) => return None,
    })
}

fn small_rat(rng: &mut Rng) -> Rat {
    rat(rng.range_i64(-6, 6), rng.range_i64(1, 4))
}

fn point(rng: &mut Rng, names: &[&str]) -> BTreeMap<Symbol, Rat> {
    names
        .iter()
        .map(|n| (sym(n), rat(rng.range_i64(-30, 30), rng.range_i64(1, 7))))
        .collect()
}

/// A random rational formula over the given symbols.
fn random_formula(rng: &mut Rng, names: &[&str], depth: u32) -> Formula {
    if depth == 0 || rng.chance(1, 4) {
        return if rng.chance(1, 2) {
            Formula::symbol(sym(rng.pick(names)))
        } else {
            Formula::num(small_rat(rng))
        };
    }
    let a = random_formula(rng, names, depth - 1);
    match rng.below(8) {
        0 | 1 => Formula::plus(a, random_formula(rng, names, depth - 1)),
        2 => Formula::minus(a, random_formula(rng, names, depth - 1)),
        3 | 4 => Formula::times(a, random_formula(rng, names, depth - 1)),
        5 => Formula::over(a, random_formula(rng, names, depth - 1)),
        6 => Formula::pow(a, Formula::int(rng.range_i64(-2, 3))),
        _ => Formula::negate(a),
    }
}

/// A random polynomial with small coefficients.
fn random_poly(rng: &mut Rng, names: &[&str], terms: usize, max_exp: u64) -> Poly {
    let mut b = budget();
    let mut p = Poly::zero();
    for _ in 0..terms {
        let mut m = Monomial::one();
        for n in names {
            let e = rng.below(max_exp + 1);
            m = m.mul(&Monomial::power(sym(n), e)).unwrap();
        }
        let t = Poly::term(m, small_rat(rng));
        p = p.add(&t, &mut b).unwrap();
    }
    p
}

fn poly_eval(p: &Poly, at: &BTreeMap<Symbol, Rat>) -> Rat {
    eval(&p.to_formula(), at).unwrap()
}

// ---------------------------------------------------------------------------------------------
// Every formula and exact root the documents print, character for character.

#[test]
fn design_document_formulas() {
    // differentiate x * (10 - x) for x gives -2 * x + 10; the product rule's raw result:
    assert_eq!(canon("1 * (10 - x) + x * (0 - 1)"), "-2 * x + 10");
    assert_eq!(canon("10 - 2 * x"), "-2 * x + 10");
    // (c - b) / a, from solve a * x + b = c for x.
    assert_eq!(canon("(c - b) / a"), "(c - b) / a");
    assert_eq!(canon("(c + -b) / a"), "(c - b) / a");
    // x = c / (a * b), the condition example.
    assert_eq!(canon("c / (a * b)"), "c / (a * b)");
    assert_eq!(canon("c / a / b"), "c / (a * b)");
    // The family x = -y + 3.
    assert_eq!(canon("3 - y"), "-y + 3");
    // 2 * x / 3, from the design document's prose.
    assert_eq!(canon("x * 2 / 3"), "2 * x / 3");
    // (x + 1) / (x - 1), output.md.
    assert_eq!(canon("(1 + x) / (x - 1)"), "(x + 1) / (x - 1)");
}

#[test]
fn output_md_expand_table() {
    assert_eq!(expand_text("(x + 1)^2"), "x^2 + 2 * x + 1");
    assert_eq!(expand_text("c - b"), "c - b");
    assert_eq!(expand_text("x / 3 - 1"), "x / 3 - 1");
}

#[test]
fn output_md_exact_root_table() {
    let mut b = budget();
    let cases: [(i64, i64, i64, i64, &str); 6] = [
        (0, 1, 2, 1, "sqrt(2)"),
        (0, 2, 2, 1, "2 * sqrt(2)"),
        (0, -1, 3, 1, "-sqrt(3)"),
        (0, 1, 2, 2, "sqrt(2) / 2"),
        (1, 1, 5, 2, "(1 + sqrt(5)) / 2"),
        (1, -1, 5, 2, "(1 - sqrt(5)) / 2"),
    ];
    for (a, bb, d, c, want) in cases {
        let v = ExactReal::from_parts(rat(a, c), rat(bb, c), &Int::from_i64(d), &mut b).unwrap();
        assert_eq!(v.to_string(), want);
        // The same text through the formula printer.
        let f = Formula::from_exact(&v);
        assert_eq!(print_raw(&f, &mut b).unwrap(), want);
        assert_eq!(text(&f), want);
        // And it reads back as the same value.
        assert_eq!(exact_value(&parse(want), &mut b).unwrap(), v);
        if let ExactValue::Real(x) = &v {
            let (pa, pb, pd, pc) = x.print_parts();
            assert_eq!(
                (pa, pb, pd, pc),
                (
                    Int::from_i64(a),
                    Int::from_i64(bb),
                    Int::from_i64(d),
                    Int::from_i64(c)
                )
            );
        }
    }
}

#[test]
fn library_sqrt_and_powers() {
    let mut b = budget();
    let v = |s: &str, b: &mut Budget| exact_value(&parse(s), b).map(|v| v.to_string());
    assert_eq!(v("sqrt(8)", &mut b).unwrap(), "2 * sqrt(2)");
    assert_eq!(v("sqrt(9 / 4)", &mut b).unwrap(), "1.5");
    assert_eq!(v("sqrt(4)", &mut b).unwrap(), "2");
    assert_eq!(v("2^(1 / 2)", &mut b).unwrap(), "sqrt(2)");
    assert_eq!(v("4^(1 / 2)", &mut b).unwrap(), "2");
    assert_eq!(v("(-8)^(1 / 3)", &mut b).unwrap(), "-2");
    assert_eq!(v("sqrt(2) * sqrt(3)", &mut b).unwrap(), "sqrt(6)");
    assert_eq!(v("sqrt(2) * sqrt(8)", &mut b).unwrap(), "4");
    assert_eq!(v("sqrt(3 + 2 * sqrt(2))", &mut b).unwrap(), "1 + sqrt(2)");
    assert_eq!(v("1 / (1 + sqrt(2))", &mut b).unwrap(), "-1 + sqrt(2)");
    assert_eq!(v("sqrt(1 / 2)", &mut b).unwrap(), "sqrt(2) / 2");
    assert_eq!(v("sqrt(12 / 18)", &mut b).unwrap(), "sqrt(6) / 3");
    assert_eq!(v("abs(1 - sqrt(5))", &mut b).unwrap(), "-1 + sqrt(5)");
    assert_eq!(v("sin(0) + cos(0) + exp(0) + log(1)", &mut b).unwrap(), "2");
    assert_eq!(
        exact_value(&parse("sqrt(2) + sqrt(3)"), &mut b),
        Err(FormulaError::MixedRoots)
    );
    assert_eq!(
        exact_value(&parse("sqrt(0 - 4)"), &mut b),
        Err(FormulaError::NegativeRoot)
    );
    assert_eq!(
        exact_value(&parse("2^(1 / 3)"), &mut b),
        Err(FormulaError::NoExactRoot)
    );
    assert_eq!(
        exact_value(&parse("sin(1)"), &mut b),
        Err(FormulaError::NoExactValue(Func::Sin))
    );
    assert_eq!(
        exact_value(&parse("1 / (2 - 2)"), &mut b),
        Err(FormulaError::DivisionByZero)
    );
    assert_eq!(
        exact_value(&parse("x + y"), &mut b),
        Err(FormulaError::SymbolsLeft(sym("x")))
    );
}

#[test]
fn rate_of_change_example() {
    // let slope = differentiate x * (10 - x) for x; slope with x = 4 is 2, with x = 6 is -2.
    let mut b = budget();
    let slope = parse("-2 * x + 10");
    let at = |v: i64, b: &mut Budget| {
        let f = with_symbol(&slope, &sym("x"), &Formula::int(v), b).unwrap();
        exact_value(&f, b).unwrap()
    };
    assert_eq!(at(4, &mut b), ExactValue::Rat(Rat::from_i64(2)));
    assert_eq!(at(6, &mut b), ExactValue::Rat(Rat::from_i64(-2)));
    let four = with_symbol(&slope, &sym("x"), &Formula::int(4), &mut b).unwrap();
    assert_eq!(
        compare_order(&four, &Formula::int(0), &mut b).unwrap(),
        Ordering::Greater
    );
    assert_eq!(
        compare_order(&slope, &Formula::int(0), &mut b),
        Err(FormulaError::SymbolsLeft(sym("x")))
    );
}

#[test]
fn printing_rules_of_output_md() {
    // Falling total degree; positive coefficients first within a degree; then alphabetical.
    assert_eq!(canon("b^2 + a * b + a^2"), "a^2 + a * b + b^2");
    assert_eq!(canon("y^2 - x^2"), "y^2 - x^2");
    assert_eq!(canon("1 - y - x"), "-x - y + 1");
    assert_eq!(canon("x - 2 * y + 3 * z"), "x + 3 * z - 2 * y");
    assert_eq!(canon("b * c + a * c + b^2"), "a * c + b^2 + b * c");
    // Coefficients: 1 left out, -1 as a leading minus, fractions by dividing.
    assert_eq!(canon("x * y / 2"), "x * y / 2");
    assert_eq!(canon("0 - 2 * x / 3"), "-2 * x / 3");
    assert_eq!(canon("0 - x / 3 + 1"), "-x / 3 + 1");
    assert_eq!(canon("0 - x * y"), "-x * y");
    assert_eq!(canon("0 - x^2 * y"), "-x^2 * y");
    assert_eq!(canon("2 * a * b^2 / 3"), "2 * a * b^2 / 3");
    // A constant term prints as a number does.
    assert_eq!(canon("x + 7 / 3"), "x + 7/3");
    assert_eq!(canon("x + 1 / 2"), "x + 0.5");
    assert_eq!(canon("x - 7 / 3"), "x - 7/3");
    assert_eq!(canon("7 / 3"), "7/3");
    assert_eq!(canon("0 - 7 / 3"), "-7/3");
    assert_eq!(canon("x - x"), "0");
    assert_eq!(canon("x^0"), "1");
    // Fractions: reduced, whole coefficients, positive leading coefficient below.
    assert_eq!(canon("1 / x^2"), "1 / x^2");
    assert_eq!(canon("(x / 2 + 1) / y"), "(x + 2) / (2 * y)");
    assert_eq!(canon("1 / (1 - x)"), "-1 / (x - 1)");
    assert_eq!(canon("(x^2 - 1) / (x - 1)"), "x + 1");
    assert_eq!(canon("(x^2 - y^2) / (x + y)"), "x - y");
    assert_eq!(canon("(x * y + x) / x^2"), "(y + 1) / x");
    assert_eq!(canon("(2 * x + 2) / (4 * x)"), "(x + 1) / (2 * x)");
    assert_eq!(canon("0 - c / (a * b)"), "-c / (a * b)");
    assert_eq!(canon("x / (2 * x)"), "0.5");
    assert_eq!(canon("(x^2 + 2 * x + 1) / (x^2 - 1)"), "(x + 1) / (x - 1)");
    assert_eq!(canon("x^-2"), "1 / x^2");
    assert_eq!(canon("(a * x + a * y) / (b * x + b * y)"), "a / b");
}

#[test]
fn tidying_formulas_that_are_not_polynomials() {
    assert_eq!(canon("sin(x) * 1 + 0"), "sin(x)");
    assert_eq!(canon("0 + cos(x) * (2 - 1)"), "cos(x)");
    assert_eq!(canon("sin(x)^1 + 2 * 3"), "sin(x) + 6");
    assert_eq!(canon("exp(x)^0 + sqrt(x) * 0"), "1");
    assert_eq!(canon("0 - log(x)"), "-log(x)");
    assert_eq!(canon("-(-sin(x))"), "sin(x)");
    assert_eq!(canon("x + sqrt(8)"), "x + 2 * sqrt(2)");
    assert_eq!(canon("sin(x) / -1"), "-sin(x)");
    assert_eq!(canon("sqrt(4) + x"), "x + 2");
    assert_eq!(canon("sin(0) * x + cos(0)"), "1");
    // Nothing is reordered or multiplied out.
    assert_eq!(canon("1 + sin(x)"), "1 + sin(x)");
    assert_eq!(canon("sin(x) * (x + 1)"), "sin(x) * (x + 1)");
    assert_eq!(canon("2^(1 / 3) * x"), "2^(1/3) * x");
    // A constant without an exact value stays as written.
    assert_eq!(canon("1 / (2 - 2) + sin(x)"), "1 / 0 + sin(x)");
    assert_eq!(canon("x / (x - x)"), "x / (x - x)");
}

#[test]
fn expand_multiplies_out_around_opaque_factors() {
    // Opaque factors sort among the symbols by their printed text: `sin(x)` before `x`.
    assert_eq!(expand_text("sin(x) * (x + 1)"), "sin(x) * x + sin(x)");
    assert_eq!(expand_text("(sin(x) + 1)^2"), "sin(x)^2 + 2 * sin(x) + 1");
    assert_eq!(expand_text("sin((x + 1)^2)"), "sin(x^2 + 2 * x + 1)");
    assert_eq!(expand_text("(x + 1) / (x^2 - 1)"), "1 / (x - 1)");
    assert_eq!(expand_text("(x + sqrt(2))^2"), "2 * sqrt(2) * x + x^2 + 2");
    assert_eq!(
        expand_text("(x - (1 + sqrt(5)) / 2) * (x - (1 - sqrt(5)) / 2)"),
        "x^2 - x - 1"
    );
    let mut b = budget();
    let once = expand(&parse("cos(x) * (sin(x) - x)^2"), &mut b).unwrap();
    let twice = expand(&once, &mut b).unwrap();
    assert_eq!(text(&once), text(&twice));
}

#[test]
fn comparing_formulas() {
    let mut b = budget();
    let cmp = |x: &str, y: &str, b: &mut Budget| compare_eq(&parse(x), &parse(y), b).unwrap();
    assert_eq!(
        cmp("(a + b)^2", "a^2 + 2 * a * b + b^2", &mut b),
        Truth::True
    );
    assert_eq!(cmp("(a + b)^2", "a^2 + b^2", &mut b), Truth::False);
    assert_eq!(cmp("x / x", "1", &mut b), Truth::True);
    assert_eq!(cmp("(x^2 - 1) / (x - 1)", "x + 1", &mut b), Truth::True);
    assert_eq!(cmp("1 / x", "1 / y", &mut b), Truth::False);
    assert_eq!(cmp("sin(x)^2 + cos(x)^2", "1", &mut b), Truth::Unknown);
    assert_eq!(cmp("sin(x + 1)", "sin(1 + x)", &mut b), Truth::True);
    assert_eq!(cmp("sin(x) + 1", "1 + sin(x)", &mut b), Truth::True);
    assert_eq!(cmp("sin(x) + 1", "sin(x)", &mut b), Truth::Unknown);
    assert_eq!(cmp("x * sqrt(2)", "x", &mut b), Truth::Unknown);
    assert_eq!(cmp("x * sqrt(2) * sqrt(2)", "2 * x", &mut b), Truth::True);
    assert_eq!(
        cmp("sin(sqrt(2) * sqrt(2) * y)", "sin(2 * y)", &mut b),
        Truth::True
    );
    assert_eq!(
        cmp("sqrt(2) + sqrt(3)", "sqrt(3) + sqrt(2)", &mut b),
        Truth::True
    );
    assert_eq!(cmp("sqrt(8)", "2 * sqrt(2)", &mut b), Truth::True);
    assert_eq!(cmp("sqrt(8)", "3", &mut b), Truth::False);
    assert_eq!(cmp("sin(1)", "sin(1)", &mut b), Truth::True);
    assert_eq!(cmp("sin(1)", "0", &mut b), Truth::Unknown);
    assert_eq!(
        compare_eq(&parse("1 / (1 - 1)"), &parse("2"), &mut b),
        Err(FormulaError::DivisionByZero)
    );
}

#[test]
fn solve_candidates_from_the_design_document() {
    let mut b = budget();
    let x = sym("x");
    let check = |l: &str, rel: Rel, r: &str, v: Formula, b: &mut Budget| {
        check_candidate(&parse(l), rel, &parse(r), &[(x.clone(), v)], b).unwrap()
    };
    use CandidateCheck::*;
    assert_eq!(
        check("3 * x + 7", Rel::Eq, "22", Formula::int(5), &mut b),
        Holds
    );
    assert_eq!(
        check("3 * x + 7", Rel::Eq, "22", Formula::int(4), &mut b),
        Fails
    );
    for v in [2, 3] {
        assert_eq!(
            check("x^2 - 5 * x + 6", Rel::Eq, "0", Formula::int(v), &mut b),
            Holds
        );
    }
    // Squaring gives 1 and 6; the check removes 1.
    assert_eq!(
        check("sqrt(x + 3)", Rel::Eq, "x - 3", Formula::int(6), &mut b),
        Holds
    );
    assert_eq!(
        check("sqrt(x + 3)", Rel::Eq, "x - 3", Formula::int(1), &mut b),
        Fails
    );
    // A square root of a negative number at the candidate rejects it.
    assert_eq!(
        check("sqrt(x)", Rel::Eq, "x", Formula::int(-1), &mut b),
        Fails
    );
    // The quadratic formula's answers.
    for s in ["(1 + sqrt(5)) / 2", "(1 - sqrt(5)) / 2"] {
        assert_eq!(check("x^2 - x - 1", Rel::Eq, "0", parse(s), &mut b), Holds);
        assert_eq!(check("x^2", Rel::Eq, "x + 1", parse(s), &mut b), Holds);
    }
    assert_eq!(
        check("x^2 - x - 1", Rel::Eq, "0", parse("1 + sqrt(5)"), &mut b),
        Fails
    );
    // With symbols: x = (c - b) / a in a * x + b = c.
    assert_eq!(
        check("a * x + b", Rel::Eq, "c", parse("(c - b) / a"), &mut b),
        Holds
    );
    assert_eq!(
        check("a * x + b", Rel::Eq, "c", parse("(c + b) / a"), &mut b),
        Fails
    );
    // As written, without reducing: x = 1 makes a denominator zero.
    assert_eq!(
        check("(x^2 - 1) / (x - 1)", Rel::Eq, "2", Formula::int(1), &mut b),
        ZeroDenominator
    );
    assert_eq!(
        check("1 / x", Rel::Eq, "1", Formula::int(0), &mut b),
        ZeroDenominator
    );
    assert_eq!(
        check("x^-1", Rel::Eq, "1", Formula::int(0), &mut b),
        ZeroDenominator
    );
    // A symbolic candidate that makes a denominator the zero polynomial.
    assert_eq!(
        check("1 / (x - a)", Rel::Eq, "0", parse("a"), &mut b),
        ZeroDenominator
    );
    assert_eq!(
        check("sin(x)", Rel::Eq, "0", Formula::int(1), &mut b),
        Undecided
    );
    assert_eq!(
        check("sin(x)", Rel::Eq, "0", Formula::int(0), &mut b),
        Holds
    );
    // Inequality checks at a point.
    assert_eq!(check("x^2", Rel::Lt, "4", Formula::int(1), &mut b), Holds);
    assert_eq!(check("x^2", Rel::Le, "4", Formula::int(2), &mut b), Holds);
    assert_eq!(check("x^2", Rel::Gt, "4", Formula::int(2), &mut b), Fails);
}

fn open(v: i64) -> Option<Bound> {
    Some(Bound {
        value: ExactValue::Rat(Rat::from_i64(v)),
        closed: false,
    })
}

fn closed(v: i64) -> Option<Bound> {
    Some(Bound {
        value: ExactValue::Rat(Rat::from_i64(v)),
        closed: true,
    })
}

#[test]
fn verifying_interval_answers() {
    let mut b = budget();
    let x = sym("x");
    let f = parse("x^2 - 5 * x + 6");
    let zero = Formula::int(0);
    // x < 2 or x > 3.
    let good = [
        Interval {
            low: None,
            high: open(2),
        },
        Interval {
            low: open(3),
            high: None,
        },
    ];
    assert!(verify_intervals(&f, Rel::Gt, &zero, &x, &good, &mut b).unwrap());
    // The gaps the wrong way round, a closed end where the inequality is strict, a wrong
    // endpoint. (A missing endpoint is not always caught: that no endpoint is missing rests on
    // the method, guide section 6.9.)
    let inverted = [Interval {
        low: open(2),
        high: open(3),
    }];
    assert!(!verify_intervals(&f, Rel::Gt, &zero, &x, &inverted, &mut b).unwrap());
    let closed_end = [
        Interval {
            low: None,
            high: closed(2),
        },
        Interval {
            low: open(3),
            high: None,
        },
    ];
    assert!(!verify_intervals(&f, Rel::Gt, &zero, &x, &closed_end, &mut b).unwrap());
    let wrong = [
        Interval {
            low: None,
            high: open(1),
        },
        Interval {
            low: open(3),
            high: None,
        },
    ];
    assert!(!verify_intervals(&f, Rel::Gt, &zero, &x, &wrong, &mut b).unwrap());
    // 1 <= x <= 4 for (x - 1) * (x - 4) <= 0.
    let g = parse("(x - 1) * (x - 4)");
    let band = [Interval {
        low: closed(1),
        high: closed(4),
    }];
    assert!(verify_intervals(&g, Rel::Le, &zero, &x, &band, &mut b).unwrap());
    // Every x, and no x.
    let all = [Interval {
        low: None,
        high: None,
    }];
    assert!(verify_intervals(&parse("x^2 + 1"), Rel::Gt, &zero, &x, &all, &mut b).unwrap());
    assert!(verify_intervals(&parse("x^2 + 1"), Rel::Lt, &zero, &x, &[], &mut b).unwrap());
    assert!(!verify_intervals(&parse("x^2 + 1"), Rel::Lt, &zero, &x, &all, &mut b).unwrap());
    // Irrational endpoints: x^2 < 2 gives -sqrt(2) < x < sqrt(2).
    let r2 = exact_value(&parse("sqrt(2)"), &mut b).unwrap();
    let irr = [Interval {
        low: Some(Bound {
            value: r2.neg(),
            closed: false,
        }),
        high: Some(Bound {
            value: r2,
            closed: false,
        }),
    }];
    assert!(verify_intervals(&parse("x^2"), Rel::Lt, &parse("2"), &x, &irr, &mut b).unwrap());
}

// ---------------------------------------------------------------------------------------------
// Properties.

#[test]
fn polynomial_ring_laws() {
    property("ring laws", 11, 150, |rng| {
        let names = ["x", "y", "z"];
        let p = random_poly(rng, &names, 4, 2);
        let q = random_poly(rng, &names, 4, 2);
        let r = random_poly(rng, &names, 3, 2);
        let mut b = budget();
        let b = &mut b;
        let ok = |c: bool, what: &str| if c { Ok(()) } else { Err(what.to_string()) };
        ok(
            p.add(&q, b).unwrap() == q.add(&p, b).unwrap(),
            "add commutes",
        )?;
        ok(
            p.mul(&q, b).unwrap() == q.mul(&p, b).unwrap(),
            "mul commutes",
        )?;
        let l = p.add(&q, b).unwrap().add(&r, b).unwrap();
        let rr = p.add(&q.add(&r, b).unwrap(), b).unwrap();
        ok(l == rr, "add associates")?;
        let l = p.mul(&q, b).unwrap().mul(&r, b).unwrap();
        let rr = p.mul(&q.mul(&r, b).unwrap(), b).unwrap();
        ok(l == rr, "mul associates")?;
        let l = p.mul(&q.add(&r, b).unwrap(), b).unwrap();
        let rr = p
            .mul(&q, b)
            .unwrap()
            .add(&p.mul(&r, b).unwrap(), b)
            .unwrap();
        ok(l == rr, "distributes")?;
        ok(p.sub(&p, b).unwrap().is_zero(), "p - p = 0")?;
        ok(p.mul(&Poly::constant(Rat::one()), b).unwrap() == p, "one")?;
        ok(
            p.pow(3, b).unwrap() == p.mul(&p, b).unwrap().mul(&p, b).unwrap(),
            "pow",
        )?;
        // Evaluation is a ring homomorphism.
        let at = point(rng, &names);
        let pq = p.mul(&q, b).unwrap();
        ok(
            pq.eval(&at, b).unwrap() == p.eval(&at, b).unwrap() * q.eval(&at, b).unwrap(),
            "eval of product",
        )?;
        ok(
            poly_eval(&p, &at) == p.eval(&at, b).unwrap(),
            "to_formula evaluates the same",
        )
    });
}

#[test]
fn expand_and_simplify_keep_the_value() {
    property("expand keeps value", 21, 300, |rng| {
        let names = ["x", "y"];
        let f = random_formula(rng, &names, 4);
        let mut b = big_budget();
        let e = match expand(&f, &mut b) {
            Ok(e) => e,
            Err(FormulaError::TooLarge) => return Ok(()),
            Err(err) => return Err(format!("{f}: {err:?}")),
        };
        let s = simplify(&f, &mut b).unwrap();
        for _ in 0..5 {
            let at = point(rng, &names);
            if let Some(v) = eval(&f, &at) {
                let ve = eval(&e, &at);
                let vs = eval(&s, &at);
                if ve.as_ref() != Some(&v) || vs.as_ref() != Some(&v) {
                    return Err(format!(
                        "{f} = {v:?}, expand {e} = {ve:?}, simplify {s} = {vs:?}"
                    ));
                }
            }
        }
        Ok(())
    });
}

#[test]
fn canonical_text_reads_back_to_itself() {
    property("canonical round trip", 31, 300, |rng| {
        let f = random_formula(rng, &["a", "b", "x"], 4);
        let mut b = big_budget();
        let Ok(t) = formula_text(&f, &mut b) else {
            return Ok(());
        };
        let again = formula_text(&parse(&t), &mut b).unwrap();
        if again == t {
            Ok(())
        } else {
            Err(format!("{f}: {t} reads back as {again}"))
        }
    });
}

#[test]
fn raw_printing_keeps_the_tree_value() {
    // Brackets: every raw print, read back, has the value of the tree, at random points.
    property("raw print", 41, 500, |rng| {
        let names = ["x", "y"];
        let mut f = random_formula(rng, &names, 5);
        if rng.chance(1, 3) {
            f = Formula::pow(Formula::num(small_rat(rng)), f);
        }
        let mut b = budget();
        let t = print_raw(&f, &mut b).unwrap();
        let g = parse(&t);
        for _ in 0..4 {
            let at = point(rng, &names);
            if eval(&f, &at) != eval(&g, &at) {
                return Err(t.to_string());
            }
        }
        Ok(())
    });
}

#[test]
fn canonical_forms_equal_exactly_when_the_values_agree() {
    property("canonical equality", 51, 200, |rng| {
        let names = ["x", "y"];
        let p = random_poly(rng, &names, 4, 3);
        let r = random_poly(rng, &names, 3, 2);
        let mut b = budget();
        // The same polynomial reached another way: (p + r) * (r + 1) - r * (p + r) - r.
        let pf = p.to_formula();
        let rf = r.to_formula();
        let same = Formula::minus(
            Formula::minus(
                Formula::times(
                    Formula::plus(pf.clone(), rf.clone()),
                    Formula::plus(rf.clone(), Formula::int(1)),
                ),
                Formula::times(rf.clone(), Formula::plus(pf.clone(), rf.clone())),
            ),
            rf.clone(),
        );
        let q = RatFun::from_formula(&same, &mut b).unwrap().unwrap();
        let q = q.canonical(&mut b).unwrap();
        let q = q.as_poly(&mut b).unwrap().unwrap();
        if q != p {
            return Err(format!("{same} gave {:?}, want {:?}", q, p));
        }
        // A polynomial that differs: some point separates them, and they are never equal.
        let bump = random_poly(rng, &names, 1, 2);
        if bump.is_zero() {
            return Ok(());
        }
        let other = p.add(&bump, &mut b).unwrap();
        if other == p {
            return Err("different polynomials compared equal".into());
        }
        let separated = (0..20).any(|_| {
            let at = point(rng, &names);
            poly_eval(&p, &at) != poly_eval(&other, &at)
        });
        if separated {
            Ok(())
        } else {
            Err("no point separates them".into())
        }
    });
}

#[test]
fn substitution_commutes_with_evaluation() {
    property("substitution", 61, 200, |rng| {
        let names = ["x", "y", "z"];
        let p = random_poly(rng, &names, 4, 3);
        let q = random_poly(rng, &["y", "z"], 3, 2);
        let mut b = budget();
        let s = p.substitute(&sym("x"), &q, &mut b).unwrap();
        let mut at = point(rng, &names);
        let qv = poly_eval(&q, &at);
        let sv = poly_eval(&s, &at);
        at.insert(sym("x"), qv);
        if sv != poly_eval(&p, &at) {
            return Err("poly substitute".into());
        }
        // Formula substitution, then evaluation, likewise.
        let f = random_formula(rng, &names, 4);
        let g = random_formula(rng, &["y", "z"], 3);
        let fg = with_symbol(&f, &sym("x"), &g, &mut b).unwrap();
        let mut at = point(rng, &names);
        let Some(gv) = eval(&g, &at) else {
            return Ok(());
        };
        let direct = eval(&fg, &at);
        at.insert(sym("x"), gv);
        if direct != eval(&f, &at) {
            return Err(format!("with: {f} with x = {g}"));
        }
        Ok(())
    });
}

#[test]
fn fraction_equality_by_cross_multiplication_agrees_with_values() {
    property("fraction equality", 71, 200, |rng| {
        let names = ["x", "y"];
        let mut b = budget();
        let a = random_poly(rng, &names, 3, 2);
        let d = random_poly(rng, &names, 3, 2);
        let k = random_poly(rng, &names, 2, 1);
        if d.is_zero() || k.is_zero() {
            return Ok(());
        }
        let f = RatFun::new(a.clone(), d.clone()).unwrap();
        let equal = rng.chance(1, 2);
        let g = if equal {
            RatFun::new(a.mul(&k, &mut b).unwrap(), d.mul(&k, &mut b).unwrap()).unwrap()
        } else {
            let bump = random_poly(rng, &names, 1, 1);
            RatFun::new(a.add(&bump, &mut b).unwrap(), d.clone()).unwrap()
        };
        let said = f.equals(&g, &mut b).unwrap();
        let cf = f.canonical(&mut b).unwrap();
        let cg = g.canonical(&mut b).unwrap();
        let same_text = print_raw(&cf.to_formula(), &mut b).unwrap()
            == print_raw(&cg.to_formula(), &mut b).unwrap();
        if said != same_text {
            return Err("canonical forms disagree with cross-multiplication".into());
        }
        let ff = f.to_formula();
        let gf = g.to_formula();
        let mut differ = false;
        for _ in 0..12 {
            let at = point(rng, &names);
            if let (Some(u), Some(v)) = (eval(&ff, &at), eval(&gf, &at)) {
                if u != v {
                    differ = true;
                }
                // The canonical form keeps the value where the fraction is defined.
                if eval(&cf.to_formula(), &at) != Some(u) {
                    return Err("canonical form changed the value".into());
                }
            }
        }
        if said && differ {
            return Err("equal fractions differ at a point".into());
        }
        Ok(())
    });
}

#[test]
fn gcd_reduces_completely() {
    property("gcd", 81, 120, |rng| {
        let names: &[&str] = if rng.chance(1, 2) {
            &["x"]
        } else {
            &["x", "y"]
        };
        let mut b = big_budget();
        let a = random_poly(rng, names, 3, 2);
        let d = random_poly(rng, names, 3, 2);
        let c = random_poly(rng, names, 2, 2);
        if a.is_zero() || d.is_zero() || c.is_zero() {
            return Ok(());
        }
        let ac = a.mul(&c, &mut b).unwrap();
        let dc = d.mul(&c, &mut b).unwrap();
        let g = poly::poly_gcd(&ac, &dc, &mut b).unwrap().unwrap();
        if g.div_exact(&c, &mut b).unwrap().is_none() && c.as_constant().is_none() {
            return Err(format!("{:?} does not divide the gcd {:?}", c, g));
        }
        if ac.div_exact(&g, &mut b).unwrap().is_none()
            || dc.div_exact(&g, &mut b).unwrap().is_none()
        {
            return Err("the gcd does not divide".into());
        }
        // The canonical form does not depend on the common factor.
        let one = RatFun::new(a, d).unwrap().canonical(&mut b).unwrap();
        let two = RatFun::new(ac, dc).unwrap().canonical(&mut b).unwrap();
        let t1 = print_raw(&one.to_formula(), &mut b).unwrap();
        let t2 = print_raw(&two.to_formula(), &mut b).unwrap();
        if t1 == t2 {
            Ok(())
        } else {
            Err(format!("{t1} against {t2}"))
        }
    });
}

/// A random exact value with radicand `d`, or a fraction.
fn random_exact(rng: &mut Rng, d: i64, b: &mut Budget) -> ExactValue {
    let bb = if rng.chance(1, 5) {
        Rat::zero()
    } else {
        small_rat(rng)
    };
    ExactReal::from_parts(small_rat(rng), bb, &Int::from_i64(d), b).unwrap()
}

#[test]
fn exact_field_laws() {
    property("exact field", 91, 400, |rng| {
        let mut b = budget();
        let d = *rng.pick(&[2, 3, 5, 6, 7, 8, 12, 50]);
        let x = random_exact(rng, d, &mut b);
        let y = random_exact(rng, d, &mut b);
        let z = random_exact(rng, d, &mut b);
        let ok = |c: bool, what: &str| {
            if c {
                Ok(())
            } else {
                Err(format!("{what}: {x} {y} {z}"))
            }
        };
        ok(x.add(&y).unwrap() == y.add(&x).unwrap(), "add commutes")?;
        ok(x.mul(&y).unwrap() == y.mul(&x).unwrap(), "mul commutes")?;
        ok(
            x.add(&y).unwrap().add(&z).unwrap() == x.add(&y.add(&z).unwrap()).unwrap(),
            "add associates",
        )?;
        ok(
            x.mul(&y).unwrap().mul(&z).unwrap() == x.mul(&y.mul(&z).unwrap()).unwrap(),
            "mul associates",
        )?;
        ok(
            x.mul(&y.add(&z).unwrap()).unwrap()
                == x.mul(&y).unwrap().add(&x.mul(&z).unwrap()).unwrap(),
            "distributes",
        )?;
        ok(x.sub(&x).unwrap().is_zero(), "x - x")?;
        if !x.is_zero() {
            ok(x.mul(&x.recip().unwrap()).unwrap().is_one(), "x / x")?;
            ok(y.div(&x).unwrap().mul(&x).unwrap() == y, "(y / x) * x")?;
        }
        ok(
            x.pow_int(&Int::from_i64(3), &mut b).unwrap() == x.mul(&x).unwrap().mul(&x).unwrap(),
            "cube",
        )?;
        let sq = x.mul(&x).unwrap();
        ok(sq.sqrt(&mut b).unwrap() == x.abs(), "sqrt of a square")?;
        // Formula form and text read back to the same value.
        let back = exact_value(&parse(&x.to_string()), &mut b).unwrap();
        ok(back == x, "printed text reads back")
    });
}

/// The sign of `p + q·sqrt(d)` by rational bounds on `sqrt(d)`, refined until they decide:
/// slow, and independent of the squaring rule.
fn slow_sign(p: &Rat, q: &Rat, d: i64) -> i8 {
    if q.is_zero() {
        return p.signum();
    }
    let mut k = 1u64;
    loop {
        let scale = Nat::from_u64(10).pow(k);
        let big = &Nat::from_u64(d as u64) * &(&scale * &scale);
        let lo = Rat::new(Int::from(big.isqrt()), Int::from(scale.clone())).unwrap();
        let hi = &lo + &Rat::new(Int::one(), Int::from(scale)).unwrap();
        let (a, c) = (p + &(q * &lo), p + &(q * &hi));
        if a.signum() == c.signum() && a.signum() != 0 {
            return a.signum();
        }
        k += 1;
    }
}

#[test]
fn exact_comparison_against_a_slow_method() {
    property("exact compare", 101, 400, |rng| {
        let mut b = budget();
        let d = *rng.pick(&[2i64, 3, 5, 7, 10, 11]);
        let x = random_exact(rng, d, &mut b);
        let y = random_exact(rng, d, &mut b);
        let diff = x.sub(&y).unwrap();
        let (p, q) = match &diff {
            ExactValue::Rat(r) => (r.clone(), Rat::zero()),
            ExactValue::Real(r) => (r.rational_part().clone(), r.root_coefficient().clone()),
        };
        let want = slow_sign(&p, &q, d).cmp(&0);
        if x.cmp_exact(&y) != want {
            return Err(format!("{x} against {y}"));
        }
        Ok(())
    });
}

#[test]
fn exact_comparison_in_every_sign_case_and_at_the_40th_digit() {
    let mut b = budget();
    let r2 = exact_value(&parse("sqrt(2)"), &mut b).unwrap();
    // sqrt(2) against fractions that agree with it to 40 digits, from below and above.
    let scale = Nat::from_u64(10).pow(40);
    let big = &Nat::from_u64(2) * &(&scale * &scale);
    let lo = Rat::new(Int::from(big.isqrt()), Int::from(scale.clone())).unwrap();
    let hi = &lo + &Rat::new(Int::one(), Int::from(scale)).unwrap();
    assert_eq!(
        r2.cmp_exact(&ExactValue::Rat(lo.clone())),
        Ordering::Greater
    );
    assert_eq!(r2.cmp_exact(&ExactValue::Rat(hi.clone())), Ordering::Less);
    assert_eq!(
        r2.neg().cmp_exact(&ExactValue::Rat(lo.neg())),
        Ordering::Less
    );
    // a + b·sqrt(2) with opposite signs, on both sides of zero.
    for (a, bb, sign) in [
        (1, 1, 1),
        (-1, -1, -1),
        (2, -1, 1),
        (1, -1, -1),
        (-2, 1, -1),
        (-1, 1, 1),
    ] {
        let v = ExactReal::from_parts(
            Rat::from_i64(a),
            Rat::from_i64(bb),
            &Int::from_i64(2),
            &mut b,
        )
        .unwrap();
        assert_eq!(v.signum(), sign, "{a} + {bb} sqrt(2)");
    }
    // Close to zero: 99 - 70 sqrt(2) is about 0.00505, 70 sqrt(2) - 99 its negative.
    let v = exact_value(&parse("99 - 70 * sqrt(2)"), &mut b).unwrap();
    assert_eq!(v.signum(), 1);
    assert_eq!(v.neg().signum(), -1);
    // Mixed radicands compare too: sqrt(2) < sqrt(3), 1 + sqrt(2) > sqrt(5), and close calls.
    let r3 = exact_value(&parse("sqrt(3)"), &mut b).unwrap();
    assert_eq!(r2.cmp_exact(&r3), Ordering::Less);
    let one_r2 = exact_value(&parse("1 + sqrt(2)"), &mut b).unwrap();
    let r5 = exact_value(&parse("sqrt(5)"), &mut b).unwrap();
    assert_eq!(one_r2.cmp_exact(&r5), Ordering::Greater);
    // 1 + sqrt(6) is about 3.4494897, sqrt(12) = 2 * sqrt(3) about 3.4641016.
    let close = exact_value(&parse("1 + sqrt(6)"), &mut b).unwrap();
    let r12 = exact_value(&parse("sqrt(12)"), &mut b).unwrap();
    assert_eq!(close.cmp_exact(&r12), Ordering::Less);
    assert_eq!(r12.cmp_exact(&close), Ordering::Greater);
    assert_eq!(r2.cmp_exact(&r3.neg()), Ordering::Greater);
    // floor and a fraction strictly between two exact values.
    assert_eq!(r2.floor().unwrap(), Int::from_i64(1));
    assert_eq!(r2.neg().floor().unwrap(), Int::from_i64(-2));
    let q = rational_between(&ExactValue::Rat(lo.clone()), &r2, &mut b).unwrap();
    assert!(q > lo && ExactValue::Rat(q).cmp_exact(&r2) == Ordering::Less);
}

#[test]
fn mixed_radicand_comparison_against_a_slow_method() {
    // sqrt(d) against sqrt(e) plus a fraction, decided by bounds on both roots.
    property("mixed compare", 111, 300, |rng| {
        let mut b = budget();
        let d = *rng.pick(&[2i64, 3, 5, 7]);
        let e = *rng.pick(&[6i64, 10, 11, 13]);
        let x = random_exact(rng, d, &mut b);
        let y = random_exact(rng, e, &mut b);
        let want = {
            // Bounds by 10^-k on each root until the difference is decided.
            let mut k = 1u64;
            loop {
                let bound = |v: &ExactValue, r: i64| -> (Rat, Rat) {
                    let (p, q) = match v {
                        ExactValue::Rat(x) => (x.clone(), Rat::zero()),
                        ExactValue::Real(x) => {
                            (x.rational_part().clone(), x.root_coefficient().clone())
                        }
                    };
                    let scale = Nat::from_u64(10).pow(k);
                    let big = &Nat::from_u64(r as u64) * &(&scale * &scale);
                    let lo = Rat::new(Int::from(big.isqrt()), Int::from(scale.clone())).unwrap();
                    let hi = &lo + &Rat::new(Int::one(), Int::from(scale)).unwrap();
                    let (u, w) = (&p + &(&q * &lo), &p + &(&q * &hi));
                    if u < w { (u, w) } else { (w, u) }
                };
                let (xl, xh) = bound(&x, d);
                let (yl, yh) = bound(&y, e);
                if xh < yl {
                    break Ordering::Less;
                }
                if yh < xl {
                    break Ordering::Greater;
                }
                k += 1;
                if k > 60 {
                    break Ordering::Equal;
                }
            }
        };
        if x.cmp_exact(&y) == want {
            Ok(())
        } else {
            Err(format!("{x} against {y}"))
        }
    });
}

#[test]
fn truth_is_true_only_for_identical_functions_and_false_only_with_a_witness() {
    property("truth", 121, 300, |rng| {
        let names = ["x", "y"];
        let f = random_formula(rng, &names, 3);
        let g = if rng.chance(1, 2) {
            // Often the same function written another way.
            let mut b = budget();
            match expand(&f, &mut b) {
                Ok(e) => e,
                Err(_) => return Ok(()),
            }
        } else {
            random_formula(rng, &names, 3)
        };
        let mut b = big_budget();
        let truth = match compare_eq(&f, &g, &mut b) {
            Ok(t) => t,
            Err(FormulaError::DivisionByZero | FormulaError::TooLarge) => return Ok(()),
            Err(e) => return Err(format!("{e:?}")),
        };
        let mut witness = false;
        let mut agree_somewhere = false;
        for _ in 0..40 {
            let at = point(rng, &names);
            if let (Some(u), Some(v)) = (eval(&f, &at), eval(&g, &at)) {
                if u != v {
                    witness = true;
                } else {
                    agree_somewhere = true;
                }
            }
        }
        match truth {
            Truth::True if witness => {
                Err(format!("{f} = {g} said true, but a point separates them"))
            }
            Truth::False if !witness && agree_somewhere => {
                Err(format!("{f} = {g} said false, but no point separates them"))
            }
            _ => Ok(()),
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Hostile inputs.

#[test]
fn zero_and_constant_polynomials() {
    let mut b = budget();
    assert_eq!(Poly::zero().to_formula().to_string(), "0");
    assert_eq!(Poly::zero().total_degree(), None);
    assert_eq!(Poly::constant(rat(-3, 4)).to_formula().to_string(), "-0.75");
    assert_eq!(
        Poly::zero().mul(&Poly::symbol(sym("x")), &mut b).unwrap(),
        Poly::zero()
    );
    assert_eq!(
        Poly::zero().pow(0, &mut b).unwrap(),
        Poly::constant(Rat::one())
    );
    assert_eq!(Poly::zero().pow(5, &mut b).unwrap(), Poly::zero());
    assert_eq!(
        RatFun::new(Poly::symbol(sym("x")), Poly::zero()).err(),
        Some(FormulaError::DivisionByZero)
    );
    assert_eq!(
        Poly::symbol(sym("x")).div_exact(&Poly::zero(), &mut b),
        Err(FormulaError::DivisionByZero)
    );
    assert_eq!(
        Poly::symbol(sym("x")).div_rat(&Rat::zero(), &mut b),
        Err(FormulaError::DivisionByZero)
    );
    assert_eq!(
        RatFun::from_formula(&parse("1 / (x - x)"), &mut b).err(),
        Some(FormulaError::DivisionByZero)
    );
    assert_eq!(canon("0 * x"), "0");
    assert_eq!(canon("(x - x) / x"), "0");
    assert_eq!(canon("0^0"), "1");
}

#[test]
fn huge_exponents_stop_quickly() {
    let mut b = budget();
    // Multiplying out a huge power runs out of steps instead of hanging.
    let f = parse("(x + 1)^1000000000");
    assert_eq!(
        expand(&f, &mut b).err(),
        Some(FormulaError::Budget(BudgetError::Steps))
    );
    // A single term is raised directly; its coefficient is refused when it must be too long.
    let mut b = budget();
    assert_eq!(text(&parse("x^1000000000000")), "x^1000000000000");
    assert_eq!(
        formula_text(&parse("(2 * x)^1000000000"), &mut b).err(),
        Some(FormulaError::TooLarge)
    );
    let mut b = budget();
    assert_eq!(
        formula_text(&parse("x^100000000000000000000000000000"), &mut b).err(),
        Some(FormulaError::TooLarge)
    );
    let mut b = budget();
    assert_eq!(
        exact_value(&parse("2^1000000000"), &mut b),
        Err(FormulaError::TooLarge)
    );
    let mut b = budget();
    let r = exact_value(&parse("(1 + sqrt(2))^1000000000000"), &mut b);
    assert!(
        matches!(
            r,
            Err(FormulaError::TooLarge | FormulaError::Budget(BudgetError::Steps))
        ),
        "{r:?}"
    );
    let mut b = budget();
    let r = exact_value(&parse("2^(1000000000000 / 2)"), &mut b);
    assert_eq!(r, Err(FormulaError::TooLarge));
    // Exponents that overflow a u64 when multiplied are refused, not wrapped.
    let mut b = budget();
    let r = formula_text(&parse("(x^10000000000)^10000000000"), &mut b);
    assert_eq!(r.err(), Some(FormulaError::TooLarge));
}

#[test]
fn deep_formulas_do_not_overflow_the_stack() {
    let n = 200_000;
    let mut f = Formula::symbol(sym("x"));
    for i in 0..n {
        f = match i % 3 {
            0 => Formula::plus(f, Formula::int(1)),
            1 => Formula::negate(f),
            _ => Formula::times(Formula::int(1), f),
        };
    }
    assert_eq!(f.node_count(), 1 + 2 * n as u64 - (n as u64).div_ceil(3));
    let mut b = big_budget();
    let raw = print_raw(&f, &mut b).unwrap();
    assert!(raw.len() > 100_000);
    let t = formula_text(&f, &mut b).unwrap();
    assert!(t.starts_with('x') || t.starts_with("-x"), "{t}");
    let g = with_symbol(&f, &sym("x"), &Formula::int(3), &mut b).unwrap();
    assert!(matches!(exact_value(&g, &mut b), Ok(ExactValue::Rat(_))));
    let _ = expand(&f, &mut b).unwrap();
    assert_eq!(compare_eq(&f, &f, &mut b).unwrap(), Truth::True);
    // A deep chain of calls: the generalised form costs more, but nothing overflows.
    let mut s = Formula::symbol(sym("x"));
    for _ in 0..100_000 {
        s = Formula::call(Func::Sin, s);
    }
    let mut b = budget();
    let r = expand(&s, &mut b);
    assert!(
        matches!(r, Err(FormulaError::Budget(BudgetError::Steps))),
        "{r:?}"
    );
    let mut b = big_budget();
    assert!(print_raw(&s, &mut b).is_ok());
    assert!(formula_text(&s, &mut b).is_ok());
    drop(s);
    drop(f);
    drop(g);
}

#[test]
fn shared_parts_are_charged_per_use() {
    // s * s doubled sixty times: a tiny graph standing for a huge tree.
    let mut f = Formula::symbol(sym("x"));
    for _ in 0..60 {
        f = Formula::times(f.clone(), f);
    }
    assert_eq!(f.node_count(), (1u64 << 61) - 1);
    let mut b = budget();
    assert_eq!(
        print_raw(&f, &mut b).err(),
        Some(FormulaError::Budget(BudgetError::Steps))
    );
    let mut b = budget();
    assert!(formula_text(&f, &mut b).is_err());
    assert_eq!(f.to_string(), "<formula too large to show>");
}

#[test]
fn fifty_symbols() {
    let names: Vec<String> = (0..50).map(|i| format!("s{i:02}")).collect();
    let mut b = big_budget();
    let mut sum = Formula::int(0);
    for n in &names {
        sum = Formula::plus(sum, Formula::symbol(sym(n)));
    }
    let sq = Formula::pow(sum.clone(), Formula::int(2));
    let e = expand(&sq, &mut b).unwrap();
    let p = RatFun::from_formula(&e, &mut b)
        .unwrap()
        .unwrap()
        .as_poly(&mut b)
        .unwrap()
        .unwrap();
    assert_eq!(p.len(), 50 + 50 * 49 / 2);
    assert!(
        print_raw(&e, &mut b)
            .unwrap()
            .starts_with("s00^2 + 2 * s00 * s01")
    );
    // A fraction in 50 symbols reduces.
    let frac = Formula::over(
        Formula::times(sum.clone(), Formula::symbol(sym("s00"))),
        sum.clone(),
    );
    assert_eq!(formula_text(&frac, &mut b).unwrap(), "s00");
    // Seventy symbols: past the gcd limit only the monomial factor is removed, and equality is
    // still exact.
    let names: Vec<String> = (0..70).map(|i| format!("t{i:02}")).collect();
    let mut sum = Formula::int(0);
    for n in &names {
        sum = Formula::plus(sum, Formula::symbol(sym(n)));
    }
    let t0 = Formula::symbol(sym("t00"));
    let frac = Formula::over(
        Formula::times(Formula::times(sum.clone(), t0.clone()), t0.clone()),
        Formula::times(sum.clone(), t0.clone()),
    );
    let printed = formula_text(&frac, &mut b).unwrap();
    assert!(printed.ends_with(')'), "{printed}");
    assert_eq!(compare_eq(&frac, &t0, &mut b).unwrap(), Truth::True);
}

#[test]
fn square_free_parts_of_large_radicands() {
    let mut b = big_budget();
    // 1000003 is prime: sqrt(3 * 1000003^2) = 1000003 * sqrt(3).
    let p = Int::from_i64(1_000_003);
    let d = &(&p * &p) * &Int::from_i64(3);
    let v = ExactReal::from_parts(Rat::zero(), Rat::one(), &d, &mut b).unwrap();
    assert_eq!(v.to_string(), "1000003 * sqrt(3)");
    // A product of two primes above the trial bound stays as it is.
    let q = &Int::from_i64(1_000_003) * &Int::from_i64(1_000_033);
    let v = ExactReal::from_parts(Rat::zero(), Rat::one(), &q, &mut b).unwrap();
    assert_eq!(v.to_string(), "sqrt(1000036000099)");
    // A square of a prime above the cube-root bound is found by the final square test.
    let s = &Int::from_i64(1_000_003) * &Int::from_i64(1_000_003);
    let v = ExactReal::from_parts(Rat::zero(), Rat::one(), &s, &mut b).unwrap();
    assert_eq!(v, ExactValue::Rat(Rat::from_i64(1_000_003)));
    // Too large to settle (2^127 - 1, prime but beyond the proven bound): refused quickly as
    // too large to factor, never left unreduced; a larger budget does not change that.
    for mut b in [budget(), big_budget()] {
        let huge = Int::parse_decimal("170141183460469231731687303715884105727").unwrap();
        let r = ExactReal::from_parts(Rat::zero(), Rat::one(), &huge, &mut b);
        assert_eq!(r, Err(FormulaError::Unfactored));
        assert!(b.steps_used() < 100_000, "{}", b.steps_used());
    }
    // The slow check: s^2 f = n and f free of squares, for many n.
    property("square free", 131, 300, |rng| {
        let n = rng.range_i64(1, 2_000_000);
        let mut b = budget();
        let (s, f) = exact::square_free(&Int::from_i64(n), &mut b).unwrap();
        if &(&s * &s) * &f != Int::from_i64(n) {
            return Err(format!("{n}"));
        }
        let fv = f.to_i64().unwrap();
        let mut k = 2i64;
        while k * k <= fv {
            if fv % (k * k) == 0 {
                return Err(format!("{n}: {fv} has the square {}", k * k));
            }
            k += 1;
        }
        Ok(())
    });
}

#[test]
fn memory_and_node_counts() {
    let f = parse("x + 1 / 3");
    assert_eq!(f.node_count(), 5);
    // 16 for the value, 16 per node, and 8 per limb of each number's two parts.
    assert_eq!(f.memory_bytes(), 16 + 16 * 5 + 8 * 2 * 2);
    assert!(!Formula::int(2).has_symbols());
    assert!(f.has_symbols());
}

#[test]
fn symbols_and_simultaneous_substitution() {
    let mut b = budget();
    let f = parse("x * y + z");
    let names: Vec<String> = symbols(&f, &mut b)
        .unwrap()
        .into_iter()
        .map(|s| s.name().to_string())
        .collect();
    assert_eq!(names, ["x", "y", "z"]);
    let mut map = BTreeMap::new();
    map.insert(sym("x"), parse("y"));
    map.insert(sym("y"), parse("x"));
    let g = substitute_all(&f, &map, &mut b).unwrap();
    assert_eq!(print_raw(&g, &mut b).unwrap(), "y * x + z");
    // with keeps the rest of the tree as written and shared.
    let h = with_symbol(&f, &sym("w"), &Formula::int(1), &mut b).unwrap();
    assert!(Formula::same_node(&f, &h));
}

#[test]
fn poly_coefficient_access() {
    let mut b = budget();
    let f = parse("3 * n^2 * m - n + 7 + m^3");
    let p = RatFun::from_formula(&f, &mut b)
        .unwrap()
        .unwrap()
        .as_poly(&mut b)
        .unwrap()
        .unwrap();
    let n = sym("n");
    assert_eq!(p.degree_in(&n), 2);
    assert_eq!(p.degree_in(&sym("m")), 3);
    assert_eq!(p.constant_term(), Rat::from_i64(7));
    assert_eq!(p.total_degree(), Some(3));
    let parts = p.coefficients_in(&n, &mut b).unwrap();
    assert_eq!(parts.get(&2).unwrap().to_formula().to_string(), "3 * m");
    assert_eq!(parts.get(&1).unwrap().to_formula().to_string(), "-1");
    assert_eq!(parts.get(&0).unwrap().to_formula().to_string(), "m^3 + 7");
    // Shift n to n + 1, and n to -m - 1, as prove does.
    let q = Poly::symbol(n.clone())
        .add(&Poly::constant(Rat::one()), &mut b)
        .unwrap();
    let shifted = Poly::symbol(n.clone())
        .pow(2, &mut b)
        .unwrap()
        .substitute(&n, &q, &mut b)
        .unwrap();
    assert_eq!(shifted.to_formula().to_string(), "n^2 + 2 * n + 1");
    let neg = Poly::symbol(sym("m"))
        .neg(&mut b)
        .unwrap()
        .sub(&Poly::constant(Rat::one()), &mut b)
        .unwrap();
    let flipped = Poly::symbol(n.clone())
        .pow(3, &mut b)
        .unwrap()
        .substitute(&n, &neg, &mut b)
        .unwrap();
    assert_eq!(
        flipped.to_formula().to_string(),
        "-m^3 - 3 * m^2 - 3 * m - 1"
    );
    assert_eq!(
        flipped.coefficient(&Monomial::power(sym("m"), 2)),
        Rat::from_i64(-3)
    );
}

#[test]
fn budget_is_charged_per_term() {
    // (x + 1)^2 by squaring: one product of 2 by 2 terms, plus the start.
    let mut b = budget();
    let p = Poly::symbol(sym("x"))
        .add(&Poly::constant(Rat::one()), &mut b)
        .unwrap();
    let before = b.steps_used();
    let _ = p.mul(&p, &mut b).unwrap();
    assert_eq!(b.steps_used() - before, 4);
    // A tiny budget runs out.
    let mut tiny = Budget::new(Limits {
        steps: 3,
        ..Limits::DEFAULT
    });
    assert_eq!(
        p.mul(&p, &mut tiny),
        Err(FormulaError::Budget(BudgetError::Steps))
    );
}

#[test]
fn square_free_settles_large_cofactors_only_when_certain() {
    let int = |t: &str| Int::parse_decimal(t).unwrap();
    // 10^24 + 7 is a proven prime: its own square-free part.
    let mut b = budget();
    let n = int("1000000000000000000000007");
    assert_eq!(
        exact::square_free(&n, &mut b).unwrap(),
        (Int::one(), n.clone())
    );
    assert!(b.steps_used() < 100_000, "{}", b.steps_used());
    // Two primes near 10^9, times 4: dividing on to the cube root of what is left, 10^6, fits
    // in half the steps, so it is done and the product is known to be square-free, as in 0.2.0.
    let mut b = budget();
    let pq = &int("1000000007") * &int("1000000009");
    assert_eq!(
        exact::square_free(&(&pq * &Int::from_i64(4)), &mut b).unwrap(),
        (Int::from_i64(2), pq.clone())
    );
    assert!(b.steps_used() > 400_000, "{}", b.steps_used());
    // With fewer steps left the same division does not fit, and is not started.
    let mut b = budget();
    b.charge(200_000).unwrap();
    let r = exact::square_free(&pq, &mut b);
    assert!(
        matches!(&r, Ok((s, f)) if s.is_one() && f == &pq) || r == Err(FormulaError::Unfactored),
        "{r:?}"
    );
    assert!(b.steps_used() < 400_000, "{}", b.steps_used());
    // Too large to divide to the cube root (10^9): Pollard's rho finds the square factor
    // 1000003^2, and the prime 10^15 + 37 that is left is proven: 1000003 * sqrt(3 * (10^15 + 37)).
    let mut b = budget();
    let (p, q) = (int("1000003"), int("1000000000000037"));
    let n = &(&(&p * &p) * &q) * &Int::from_i64(3);
    assert_eq!(
        exact::square_free(&n, &mut b).unwrap(),
        (p.clone(), &q * &Int::from_i64(3))
    );
    assert!(b.steps_used() < 100_000, "{}", b.steps_used());
    // Three primes near 10^12: no division fits and rho finds no factor in its rounds: refused
    // as too large to factor, quickly.
    let mut b = budget();
    let n = &(&int("1000000000039") * &int("1000000000061")) * &int("1000000000063");
    assert_eq!(
        exact::square_free(&n, &mut b),
        Err(FormulaError::Unfactored)
    );
    assert!(b.steps_used() < 100_000, "{}", b.steps_used());
    // A square cofactor is settled: 1000000007^2 * 3.
    let mut b = budget();
    let p = int("1000000007");
    let n = &(&p * &p) * &Int::from_i64(3);
    assert_eq!(
        exact::square_free(&n, &mut b).unwrap(),
        (p.clone(), Int::from_i64(3))
    );
    // A prime cofactor above the bound times small primes: 12 * (10^24 + 7).
    let mut b = budget();
    let q = int("1000000000000000000000007");
    let n = &q * &Int::from_i64(12);
    assert_eq!(
        exact::square_free(&n, &mut b).unwrap(),
        (Int::from_i64(2), &q * &Int::from_i64(3))
    );
    // Through sqrt: 10^24 + 1 is split by rho into proven primes, none twice: its own part.
    let mut b = budget();
    let n = int("1000000000000000000000001");
    let v = ExactValue::Rat(Rat::from_int(n.clone()))
        .sqrt(&mut b)
        .unwrap();
    assert_eq!(v.to_string(), format!("sqrt({n})"));
    assert!(b.steps_used() < 100_000, "{}", b.steps_used());
}

#[test]
fn constant_signs_with_pi() {
    use super::bounds::{ConstSign, const_sign};
    let mut b = budget();
    let sign = |t: &str, b: &mut Budget| const_sign(&parse(t), b).unwrap();
    assert_eq!(sign("pi - 4", &mut b), ConstSign::Sign(-1));
    assert_eq!(sign("pi - 3", &mut b), ConstSign::Sign(1));
    assert_eq!(sign("pi^2 - 10", &mut b), ConstSign::Sign(-1));
    assert_eq!(sign("sqrt(pi) - 2", &mut b), ConstSign::Sign(-1));
    assert_eq!(sign("1 / (pi - 3) - 7", &mut b), ConstSign::Sign(1));
    assert_eq!(sign("pi - pi", &mut b), ConstSign::Unknown);
    assert_eq!(sign("0 * pi", &mut b), ConstSign::Sign(0));
    assert_eq!(sign("sin(pi) - 1", &mut b), ConstSign::Unknown);
    assert_eq!(sign("sin(pi) - 2", &mut b), ConstSign::Sign(-1));
    assert_eq!(
        sign("exp(1) - 2718281828 / 1000000000", &mut b),
        ConstSign::Sign(1)
    );
    assert_eq!(
        sign("exp(1) - 2718281829 / 1000000000", &mut b),
        ConstSign::Sign(-1)
    );
    assert_eq!(
        sign("exp(-30) * 10^13 - 9357622968840 / 10^13", &mut b),
        ConstSign::Sign(1)
    );
    assert_eq!(
        sign("exp(-30) * 10^13 - 9357622968841 / 10^13", &mut b),
        ConstSign::Sign(-1)
    );
    assert_eq!(sign("exp(pi) - 23", &mut b), ConstSign::Sign(1));
    assert_eq!(sign("log(3) - 1", &mut b), ConstSign::Unknown);
    assert_eq!(sign("log(1 / 2)", &mut b), ConstSign::Sign(-1));
    assert_eq!(sign("pi - x", &mut b), ConstSign::Symbolic);
    // 355 / 113 is above pi by less than 3e-7, still decided.
    assert_eq!(sign("pi - 355 / 113", &mut b), ConstSign::Sign(-1));
}

#[test]
fn square_roots_of_negative_constants_are_refused() {
    let mut b = budget();
    let x = sym("x");
    // sqrt(x)^2 with x = -1: no formula to keep, no -1 to give.
    let f = parse("sqrt(x)^2");
    let g = with_symbol(&f, &x, &Formula::num(Rat::from_i64(-1)), &mut b).unwrap();
    assert_eq!(simplify(&g, &mut b).err(), Some(FormulaError::NegativeRoot));
    assert_eq!(
        compare_eq(&g, &Formula::num(Rat::from_i64(-1)), &mut b),
        Err(FormulaError::NegativeRoot)
    );
    let g = with_symbol(&parse("sqrt(x - 5)"), &x, &Formula::num(Rat::one()), &mut b).unwrap();
    assert_eq!(formula_text(&g, &mut b), Err(FormulaError::NegativeRoot));
    // A radicand with pi shown negative by its bounds.
    let neg = parse("sqrt(pi - 4)");
    assert_eq!(formula_text(&neg, &mut b), Err(FormulaError::NegativeRoot));
    let sq = Formula::times(neg.clone(), neg);
    assert_eq!(
        compare_eq(&sq, &parse("pi - 4"), &mut b),
        Err(FormulaError::NegativeRoot)
    );
    assert_eq!(
        formula_text(&parse("(pi - 4)^(1 / 2)"), &mut b),
        Err(FormulaError::NegativeRoot)
    );
    // One shown positive still reduces; a symbolic one is an identity on its domain.
    assert_eq!(
        compare_eq(&parse("sqrt(pi)^2"), &parse("pi"), &mut b).unwrap(),
        Truth::True
    );
    assert_eq!(
        compare_eq(&parse("sqrt(x)^2"), &parse("x"), &mut b).unwrap(),
        Truth::True
    );
    // One whose sign the bounds do not decide is not reduced.
    assert_eq!(
        compare_eq(&parse("sqrt(sin(pi))^2"), &parse("sin(pi)"), &mut b).unwrap(),
        Truth::Unknown
    );
    assert_eq!(
        compare_eq(&parse("sqrt(exp(1))^2"), &parse("exp(1)"), &mut b).unwrap(),
        Truth::True
    );
    assert_eq!(
        formula_text(&parse("sqrt(log(1 / 2))"), &mut b),
        Err(FormulaError::NegativeRoot)
    );
}

#[test]
fn which_formulas_restrict_their_domain() {
    let mut b = budget();
    for (t, want) in [
        ("(x^2 - 1) / (x - 1)", true),
        ("x / 2", false),
        ("(x + 1)^2", false),
        ("x^(-1)", true),
        ("sqrt(x)^2", true),
        ("log(x) - log(x)", true),
        ("sin(x) * (x + 1)", false),
        ("2^x", false),
        ("(-2)^x", true),
        ("sqrt(2) * x", false),
    ] {
        assert_eq!(restricts_domain(&parse(t), &mut b).unwrap(), want, "{t}");
    }
}

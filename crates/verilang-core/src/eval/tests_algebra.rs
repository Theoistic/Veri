//! Tests of algebra in the evaluator, with a fake engine (the evaluator
//! does not import `math`): the verification of `solve` candidates,
//! the completeness mapping, the layouts of `Solutions`, `differentiate`,
//! formulas and exact roots, and the run-time errors of the stage.

use std::cell::RefCell;
use std::rc::Rc;

use crate::budget::Limits;
use crate::check::{CheckedExpr, Scope, check};
use crate::engine::{
    Assignment, Candidate, Completeness, Condition, ConditionOp, Cx, Enclosure, Equation,
    EstimateOutcome, MathEngine, Relation, SolveOutcome, Symbol, Unknown,
};
use crate::formula::{Bound, ExactValue, Formula, Interval, print_raw};
use crate::host::Host;
use crate::library::UnitRegistry;
use crate::num::{Int, Rat};
use crate::syntax::parse;
use crate::testkit::{Rng, property};

use super::{RunOptions, run_inner};

/// An engine that answers `solve` and `differentiate` with canned outcomes
/// and records the relations it was given, printed as built.
struct Fake {
    solved: Result<SolveOutcome, Unknown>,
    derivative: Result<Formula, Unknown>,
    seen: RefCell<Vec<String>>,
}

impl Fake {
    fn solving(completeness: Completeness, candidates: Vec<Candidate>) -> Fake {
        Fake {
            solved: Ok(SolveOutcome {
                candidates,
                completeness,
            }),
            derivative: Err(Unknown::Unsupported),
            seen: RefCell::new(Vec::new()),
        }
    }

    fn deriving(d: Result<Formula, Unknown>) -> Fake {
        Fake {
            solved: Ok(SolveOutcome::unknown()),
            derivative: d,
            seen: RefCell::new(Vec::new()),
        }
    }
}

impl MathEngine for Fake {
    fn estimate_value(
        &self,
        _: &CheckedExpr,
        _: u32,
        _: &mut Cx<'_>,
    ) -> Result<Enclosure, Unknown> {
        Err(Unknown::Unsupported)
    }

    fn estimate_roots(
        &self,
        _: &Equation<'_>,
        _: u32,
        _: &mut Cx<'_>,
    ) -> Result<EstimateOutcome, Unknown> {
        Err(Unknown::Unsupported)
    }

    fn solve(
        &self,
        eqs: &[Relation],
        unknowns: &[Symbol],
        cx: &mut Cx<'_>,
    ) -> Result<SolveOutcome, Unknown> {
        for r in eqs {
            let l = print_raw(&r.lhs, cx.budget()).unwrap_or_default();
            let rhs = print_raw(&r.rhs, cx.budget()).unwrap_or_default();
            self.seen
                .borrow_mut()
                .push(format!("{l} {:?} {rhs}", r.rel));
        }
        let names: Vec<&str> = unknowns.iter().map(Symbol::name).collect();
        self.seen
            .borrow_mut()
            .push(format!("for {}", names.join(", ")));
        self.solved.clone()
    }

    fn differentiate(
        &self,
        _: &Formula,
        unknown: Symbol,
        _: &mut Cx<'_>,
    ) -> Result<Formula, Unknown> {
        self.seen
            .borrow_mut()
            .push(format!("d/d{}", unknown.name()));
        self.derivative.clone()
    }
}

/// Runs `src`, checked with the mathematics library, with `engine`.
fn result(src: &str, engine: Option<&dyn MathEngine>) -> super::RunResult {
    let units = UnitRegistry::new();
    let program = parse(src, &units.unit_names()).expect("parses");
    let mut scope = Scope::new(Limits::DEFAULT);
    scope.math = true;
    let checked = match check(&program, src, &scope) {
        Ok(c) => c,
        Err(d) => panic!("{}", d.render(src)),
    };
    let mut host = Host::new();
    run_inner(
        &checked,
        &mut host,
        Limits::DEFAULT,
        RunOptions::default(),
        engine,
    )
    .0
}

fn out(src: &str, engine: Option<&dyn MathEngine>) -> String {
    result(src, engine).to_text(src)
}

/// The text form of a program that needs no engine.
fn core(src: &str) -> String {
    out(src, None)
}

fn x() -> Symbol {
    Symbol::new("x")
}

fn int(n: i64) -> Formula {
    Formula::int(n)
}

fn sym(name: &str) -> Formula {
    Formula::symbol(Symbol::new(name))
}

fn values(pairs: Vec<(&str, Formula)>) -> Candidate {
    Candidate::Values(Assignment {
        values: pairs
            .into_iter()
            .map(|(n, f)| (Symbol::new(n), f))
            .collect(),
        free: Vec::new(),
        conditions: Vec::new(),
    })
}

fn bound(n: i64, closed: bool) -> Option<Bound> {
    Some(Bound {
        value: ExactValue::Rat(Rat::from_i64(n)),
        closed,
    })
}

// -- Verification of candidates -------------------------------------------------

#[test]
fn a_wrong_candidate_is_rejected_and_listed() {
    let f = Fake::solving(
        Completeness::Complete,
        vec![values(vec![("x", int(5))]), values(vec![("x", int(2))])],
    );
    assert_eq!(
        out("answer solve x + 1 = 3 for x", Some(&f)),
        "answer: x = 2\nevidence: solved, complete, checked by substitution (x = 5 rejected)"
    );
    // The engine was given the equation as written.
    assert_eq!(*f.seen.borrow(), ["x + 1 Eq 3", "for x"]);
}

#[test]
fn a_zero_denominator_in_the_equation_as_written_rejects() {
    // Reduced, x^2 = 1 holds at x = 1; as written, x - 1 is zero there.
    let f = Fake::solving(
        Completeness::Complete,
        vec![values(vec![("x", int(1))]), values(vec![("x", int(-1))])],
    );
    assert_eq!(
        out("answer solve x^2 / (x - 1) = 1 / (x - 1) for x", Some(&f)),
        "answer: x = -1\nevidence: solved, complete, checked by substitution (x = 1 rejected)"
    );
    assert_eq!(*f.seen.borrow(), ["x^2 / (x - 1) Eq 1 / (x - 1)", "for x"]);
    // A named formula is substituted into as it was built.
    let f = Fake::solving(Completeness::Complete, vec![values(vec![("x", int(0))])]);
    assert_eq!(
        out(
            "symbol x\nlet g = x / x\nanswer solve g = 1 for x",
            Some(&f)
        ),
        "answer: no solution\nevidence: solved, complete, checked by substitution (x = 0 rejected)"
    );
    // Two rejected values are joined as tools are.
    let f = Fake::solving(
        Completeness::Complete,
        vec![values(vec![("x", int(1))]), values(vec![("x", int(4))])],
    );
    assert_eq!(
        out("answer solve x = 0 for x", Some(&f)),
        "answer: no solution\nevidence: solved, complete, checked by substitution (x = 1 and x = 4 rejected)"
    );
}

#[test]
fn intervals_are_checked_at_every_endpoint_and_between() {
    let right = Fake::solving(
        Completeness::Complete,
        vec![Candidate::Interval(Interval {
            low: bound(-2, false),
            high: bound(2, false),
        })],
    );
    assert_eq!(
        out("answer solve x^2 < 4 for x", Some(&right)),
        "answer: -2 < x < 2\nevidence: solved, complete, checked by substitution"
    );
    // That no endpoint is missing rests on the method (guide section 6.9):
    // `x < 2` passes every test core makes, the endpoint 2 and one point on
    // each side, though -2 is missing. A wrong endpoint, or a missing one that
    // leaves a tested point on the wrong side, is caught.
    let missing = Fake::solving(
        Completeness::Complete,
        vec![Candidate::Interval(Interval {
            low: None,
            high: bound(2, false),
        })],
    );
    assert_eq!(
        out("answer solve x^2 < 4 for x", Some(&missing)),
        "answer: x < 2\nevidence: solved, complete, checked by substitution"
    );
    let missing_inside = Fake::solving(
        Completeness::Complete,
        vec![Candidate::Interval(Interval {
            low: None,
            high: bound(3, false),
        })],
    );
    assert_eq!(
        out(
            "answer solve x^2 - 5 * x + 6 > 0 for x",
            Some(&missing_inside)
        ),
        "answer: unknown\nevidence: unknown; no exact method applies, try estimate"
    );
    // A wrong endpoint, and a closed end where the inequality is strict.
    for (low, high) in [
        (bound(-3, false), bound(2, false)),
        (bound(-2, true), bound(2, false)),
    ] {
        let wrong = Fake::solving(
            Completeness::Complete,
            vec![Candidate::Interval(Interval { low, high })],
        );
        assert_eq!(
            out("answer solve x^2 < 4 for x", Some(&wrong)),
            "answer: unknown\nevidence: unknown; no exact method applies, try estimate"
        );
    }
    // Two intervals print in rising order, joined by ` or `.
    let two = Fake::solving(
        Completeness::Complete,
        vec![
            Candidate::Interval(Interval {
                low: bound(2, true),
                high: None,
            }),
            Candidate::Interval(Interval {
                low: None,
                high: bound(-2, true),
            }),
        ],
    );
    assert_eq!(
        out("answer solve x^2 >= 4 for x", Some(&two)),
        "answer: x <= -2 or x >= 2\nevidence: solved, complete, checked by substitution"
    );
    // No interval: an inequality with no solution, checked at a point.
    let none = Fake::solving(Completeness::Complete, vec![]);
    assert_eq!(
        out("answer solve x^2 < 0 for x", Some(&none)),
        "answer: no solution\nevidence: solved, complete, checked by substitution"
    );
    let wrong_none = Fake::solving(Completeness::Complete, vec![]);
    assert_eq!(
        out("answer solve x^2 >= 0 for x", Some(&wrong_none)),
        "answer: unknown\nevidence: unknown; no exact method applies, try estimate"
    );
    // Values for an inequality do not fit the question.
    let points = Fake::solving(Completeness::Complete, vec![values(vec![("x", int(0))])]);
    assert_eq!(
        out("answer solve x^2 < 4 for x", Some(&points)),
        "answer: unknown\nevidence: unknown; no exact method applies, try estimate"
    );
}

#[test]
fn completeness_maps_to_the_evidence() {
    let partial = Fake::solving(Completeness::Partial, vec![values(vec![("x", int(2))])]);
    assert_eq!(
        out("answer solve x^2 = 4 for x", Some(&partial)),
        "answer: x = 2\nevidence: solved, partial, checked by substitution"
    );
    let unknown = Fake::solving(Completeness::Unknown, vec![values(vec![("x", int(2))])]);
    assert_eq!(
        out("answer solve x^2 = 4 for x", Some(&unknown)),
        "answer: unknown\nevidence: unknown; no exact method applies, try estimate"
    );
    let empty_partial = Fake::solving(Completeness::Partial, vec![]);
    assert_eq!(
        out("answer solve x^2 = 4 for x", Some(&empty_partial)),
        "answer: unknown\nevidence: unknown; no exact method applies, try estimate"
    );
    // A candidate that cannot be decided is left out, and the answer is no
    // longer complete.
    let undecided = Fake::solving(
        Completeness::Complete,
        vec![values(vec![("x", int(0))]), values(vec![("x", int(1))])],
    );
    assert_eq!(
        out("answer solve sin(x) = 0 for x", Some(&undecided)),
        "answer: x = 0\nevidence: solved, partial, checked by substitution"
    );
    // A candidate that does not name every unknown once.
    let short = Fake::solving(Completeness::Complete, vec![values(vec![("x", int(2))])]);
    assert_eq!(
        out(
            "answer solve [x + y = 3, x - y = 1] for [x, y]",
            Some(&short)
        ),
        "answer: unknown\nevidence: unknown; no exact method applies, try estimate"
    );
    // A budget that runs out in the engine stops the program.
    let spent = Fake {
        solved: Err(Unknown::Budget(crate::budget::BudgetError::Steps)),
        derivative: Err(Unknown::Unsupported),
        seen: RefCell::new(Vec::new()),
    };
    assert_eq!(
        out("answer solve x = 1 for x", Some(&spent)),
        "error\n  step budget used up after 1000000 steps"
    );
}

#[test]
fn the_evidence_of_a_solve_rests_on_its_relations_too() {
    let f = Fake::solving(Completeness::Complete, vec![values(vec![("x", int(1))])]);
    // The unknown evidence of an undecided comparison does not leak, and a
    // weaker kind elsewhere in the answer wins.
    assert_eq!(
        out("let s = solve x = 1 for x\nanswer [s, s]", Some(&f)),
        "answer: [x = 1, x = 1]\nevidence: solved, complete, checked by substitution"
    );
}

// -- Layouts of `Solutions` -----------------------------------------------------

#[test]
fn solutions_print_in_their_layouts() {
    // A condition, and two joined by ` and `.
    let a_ne_0 = Condition {
        lhs: sym("a"),
        op: ConditionOp::Ne,
        rhs: int(0),
    };
    let f = Fake::solving(
        Completeness::Complete,
        vec![Candidate::Values(Assignment {
            values: vec![(x(), Formula::over(sym("b"), sym("a")))],
            free: Vec::new(),
            conditions: vec![a_ne_0.clone()],
        })],
    );
    assert_eq!(
        out("symbol a, b\nanswer solve a * x = b for x", Some(&f)),
        "answer: x = b / a, if a != 0\nevidence: solved, complete, checked by substitution"
    );
    let f = Fake::solving(
        Completeness::Complete,
        vec![Candidate::Values(Assignment {
            values: vec![(
                x(),
                Formula::over(sym("c"), Formula::times(sym("a"), sym("b"))),
            )],
            free: Vec::new(),
            conditions: vec![
                a_ne_0,
                Condition {
                    lhs: sym("b"),
                    op: ConditionOp::Ne,
                    rhs: int(0),
                },
            ],
        })],
    );
    assert_eq!(
        out("symbol a, b, c\nanswer solve a * b * x = c for x", Some(&f)),
        "answer: x = c / (a * b), if a != 0 and b != 0\nevidence: solved, complete, checked by substitution"
    );
    // A family, and every value.
    let f = Fake::solving(
        Completeness::Complete,
        vec![Candidate::Values(Assignment {
            values: vec![(x(), Formula::plus(Formula::negate(sym("y")), int(3)))],
            free: vec![Symbol::new("y")],
            conditions: Vec::new(),
        })],
    );
    assert_eq!(
        out(
            "answer solve [x + y = 3, 2 * x + 2 * y = 6] for [x, y]",
            Some(&f)
        ),
        "answer: x = -y + 3, for every y\nevidence: solved, complete, checked by substitution"
    );
    let f = Fake::solving(
        Completeness::Complete,
        vec![Candidate::Values(Assignment {
            values: Vec::new(),
            free: vec![x()],
            conditions: Vec::new(),
        })],
    );
    assert_eq!(
        out("answer solve 2 * (x + 1) = 2 * x + 2 for x", Some(&f)),
        "answer: every x\nevidence: solved, complete, checked by substitution"
    );
    // Several solutions of one unknown in rising order, exact roots among
    // them; the same solution twice is one.
    let half = Formula::over(int(1), int(2));
    let root5 = Formula::times(
        half.clone(),
        Formula::call(crate::formula::Func::Sqrt, int(5)),
    );
    let f = Fake::solving(
        Completeness::Complete,
        vec![
            values(vec![("x", Formula::plus(half.clone(), root5.clone()))]),
            values(vec![("x", Formula::minus(half.clone(), root5.clone()))]),
            values(vec![("x", Formula::plus(half, root5))]),
        ],
    );
    assert_eq!(
        out("answer solve x^2 - x - 1 = 0 for x", Some(&f)),
        "answer: x = (1 - sqrt(5)) / 2 or x = (1 + sqrt(5)) / 2\nevidence: solved, complete, checked by substitution"
    );
    // A system with several solutions: a count line, then one line each.
    let f = Fake::solving(
        Completeness::Complete,
        vec![
            values(vec![("x", int(1)), ("y", int(1))]),
            values(vec![("x", int(-1)), ("y", int(1))]),
        ],
    );
    assert_eq!(
        out("answer solve [x^2 = y, y = 1] for [x, y]", Some(&f)),
        "answer: 2 solutions\n  x = -1, y = 1\n  x = 1, y = 1\nevidence: solved, complete, checked by substitution"
    );
    // The unknowns in the order given.
    let f = Fake::solving(
        Completeness::Complete,
        vec![values(vec![("y", int(1)), ("x", int(2))])],
    );
    assert_eq!(
        out("answer solve [x + y = 3, x - y = 1] for [y, x]", Some(&f)),
        "answer: y = 1, x = 2\nevidence: solved, complete, checked by substitution"
    );
}

#[test]
fn solutions_in_json() {
    let f = Fake::solving(
        Completeness::Complete,
        vec![Candidate::Values(Assignment {
            values: vec![(x(), Formula::over(sym("b"), sym("a")))],
            free: Vec::new(),
            conditions: vec![Condition {
                lhs: sym("a"),
                op: ConditionOp::Ne,
                rhs: int(0),
            }],
        })],
    );
    let src = "symbol a, b\nanswer solve a * x = b for x";
    let json = result(src, Some(&f)).to_json(src);
    assert!(json.contains(
        r#""answer": {"text": "x = b / a, if a != 0", "value": {"type": "solutions", "unknowns": ["x"], "items": [{"printed": "x = b / a, if a != 0", "values": [{"name": "x", "value": {"type": "formula", "printed": "b / a"}}], "free": [], "conditions": ["a != 0"]}]}}"#
    ), "{json}");
    assert!(json.contains(
        r#""evidence": {"kind": "solved", "text": "solved, complete, checked by substitution""#
    ));
    let f = Fake::solving(Completeness::Unknown, vec![]);
    let src = "answer solve sin(x) = 1 for x";
    let json = result(src, Some(&f)).to_json(src);
    assert!(
        json.contains(r#""answer": {"text": "unknown", "value": {"type": "unknown"}}"#),
        "{json}"
    );
    let f = Fake::solving(Completeness::Complete, vec![]);
    let src = "answer solve x + 1 = x for x";
    let json = result(src, Some(&f)).to_json(src);
    assert!(
        json.contains(r#"{"type": "solutions", "unknowns": ["x"], "items": []}"#),
        "{json}"
    );
    let f = Fake::solving(
        Completeness::Complete,
        vec![Candidate::Interval(Interval {
            low: None,
            high: bound(2, false),
        })],
    );
    let src = "answer solve x < 2 for x";
    let json = result(src, Some(&f)).to_json(src);
    assert!(
        json.contains(
            r#""items": [{"printed": "x < 2", "values": [], "free": [], "conditions": []}]"#
        ),
        "{json}"
    );
}

#[test]
fn solution_takes_the_one_exact_solution() {
    let f = Fake::solving(Completeness::Complete, vec![values(vec![("x", int(5))])]);
    assert_eq!(
        out(
            "let s = solve 3 * x + 7 = 22 for x\nanswer solution(s) * 2",
            Some(&f)
        ),
        "answer: 10\nevidence: solved, complete, checked by substitution"
    );
    let f = Fake::solving(
        Completeness::Complete,
        vec![values(vec![("x", int(2))]), values(vec![("x", int(-2))])],
    );
    assert_eq!(
        out("let s = solve x^2 = 4 for x\nanswer solution(s)", Some(&f)),
        "error at line 2, column 8\n  solution needs one exact, unconditional solution, found 2"
    );
}

#[test]
fn solve_without_an_engine_at_run_time() {
    assert_eq!(
        core("answer solve x = 1 for x"),
        "error at line 1, column 8\n  solve needs the mathematics library"
    );
    assert_eq!(
        core("answer differentiate x for x"),
        "error at line 1, column 8\n  differentiate needs the mathematics library"
    );
}

// -- differentiate ----------------------------------------------------------------

#[test]
fn a_derivative_is_tidied_and_computed() {
    // The engine's raw result: 1 * (10 - x) + x * (0 - 1).
    let raw = Formula::plus(
        Formula::times(int(1), Formula::minus(int(10), sym("x"))),
        Formula::times(sym("x"), Formula::minus(int(0), int(1))),
    );
    let f = Fake::deriving(Ok(raw));
    assert_eq!(
        out("answer differentiate x * (10 - x) for x", Some(&f)),
        "answer: -2 * x + 10\nevidence: computed"
    );
    assert_eq!(*f.seen.borrow(), ["d/dx"]);
    let f = Fake::deriving(Err(Unknown::Unsupported));
    assert_eq!(
        out("answer differentiate abs(x) for x", Some(&f)),
        "error at line 1, column 8\n  differentiate needs a formula the standard rules cover, found abs(x)"
    );
}

// -- Formulas, exact roots and their errors --------------------------------------

#[test]
fn exact_roots_print_as_output_md_shows() {
    for (src, want) in [
        ("sqrt(2)", "sqrt(2)"),
        ("2 * sqrt(2)", "2 * sqrt(2)"),
        ("-sqrt(3)", "-sqrt(3)"),
        ("sqrt(2) / 2", "sqrt(2) / 2"),
        ("(1 + sqrt(5)) / 2", "(1 + sqrt(5)) / 2"),
        ("(1 - sqrt(5)) / 2", "(1 - sqrt(5)) / 2"),
        ("sqrt(8)", "2 * sqrt(2)"),
        ("sqrt(8 / 9)", "2 * sqrt(2) / 3"),
        ("2^(1 / 2)", "sqrt(2)"),
        ("sqrt(2) * sqrt(3)", "sqrt(6)"),
        ("sqrt(3 + 2 * sqrt(2))", "1 + sqrt(2)"),
        ("abs(1 - sqrt(5))", "-1 + sqrt(5)"),
        ("floor(sqrt(2))", "1"),
        ("ceiling(sqrt(2))", "2"),
        ("round(-sqrt(2))", "-1"),
        ("round(sqrt(2), 2)", "1.41"),
        ("max(sqrt(2), 1.5)", "1.5"),
        ("sum([sqrt(2), sqrt(8), 1])", "1 + 3 * sqrt(2)"),
        ("sqrt(2) mod 1", "-1 + sqrt(2)"),
        ("text(sqrt(2))", "\"sqrt(2)\""),
    ] {
        assert_eq!(
            core(&format!("answer {src}")),
            format!("answer: {want}\nevidence: computed"),
            "{src}"
        );
    }
    let src = "answer (1 + sqrt(5)) / 2";
    let json = result(src, None).to_json(src);
    assert!(
        json.contains(r#"{"type": "exact", "a": "1", "b": "1", "d": "5", "c": "2"}"#),
        "{json}"
    );
}

#[test]
fn exact_roots_compare_by_value() {
    assert_eq!(
        core("check sqrt(2) < 1.5\ncheck sqrt(8) = 2 * sqrt(2)\ncheck sqrt(2) + 1 > sqrt(3)"),
        "check 1: true    sqrt(2) < 1.5\ncheck 2: true    2 * sqrt(2) = 2 * sqrt(2)\ncheck 3: true    1 + sqrt(2) > sqrt(3)\nevidence: computed"
    );
    assert_eq!(
        core("answer set([sqrt(2), 1, sqrt(8) / 2])"),
        "answer: set([1, sqrt(2)])\nevidence: computed"
    );
}

#[test]
fn formulas_print_and_compare() {
    for (src, want) in [
        ("symbol x\nanswer expand((x + 1)^2)", "x^2 + 2 * x + 1"),
        ("symbol b, c\nanswer expand(c - b)", "c - b"),
        ("symbol x\nanswer expand(x / 3 - 1)", "x / 3 - 1"),
        ("symbol a, b, c\nanswer (c - b) / a", "(c - b) / a"),
        ("symbol x\nanswer 10 - 2 * x", "-2 * x + 10"),
        ("symbol x\nanswer sin(x) + 1", "sin(x) + 1"),
        // Not a polynomial with fraction coefficients: tidied, as written.
        ("symbol x\nanswer x * sqrt(2)", "x * sqrt(2)"),
        ("symbol x\nanswer [x, x + 1]", "[x, x + 1]"),
        ("symbol x\nanswer x^2 + 1 with x = 3", "10"),
        ("symbol x\nanswer -x", "-x"),
    ] {
        assert_eq!(
            core(src),
            format!("answer: {want}\nevidence: computed"),
            "{src}"
        );
    }
    let src = "symbol x\nanswer x + 1";
    let json = result(src, None).to_json(src);
    assert!(
        json.contains(r#"{"type": "formula", "printed": "x + 1"}"#),
        "{json}"
    );
    assert_eq!(
        core("symbol x\ncheck sin(x)^2 + cos(x)^2 = 1\nanswer sin(x) = cos(x)"),
        "check 1: unknown cannot decide whether sin(x)^2 + cos(x)^2 = 1\nanswer: unknown\nevidence: unknown"
    );
    let src = "symbol x\nanswer sin(x) = cos(x)";
    let json = result(src, None).to_json(src);
    assert!(json.contains(r#"{"type": "unknown"}"#), "{json}");
}

#[test]
fn a_formula_becomes_a_number_where_one_is_needed() {
    assert_eq!(
        core("symbol x\nanswer round((x + 0.5) with x = 2)"),
        "answer: 3\nevidence: computed"
    );
    assert_eq!(
        core("symbol x\ndefine twice(n: Number) gives Number = 2 * n\nanswer twice(x with x = 4)"),
        "answer: 8\nevidence: computed"
    );
    assert_eq!(
        core("symbol x\nanswer (x with x = 2) * 1 km"),
        "answer: 2 km\nevidence: computed"
    );
    assert_eq!(
        core("symbol x\nanswer gcd(x with x = 6, 4)"),
        "answer: 2\nevidence: computed"
    );
}

#[test]
fn errors_of_formulas_when_the_program_runs() {
    let cases: &[(&str, &str)] = &[
        (
            "symbol x\nlet slope = 2 * x\ncheck slope < 0",
            "error at line 3, column 13\n  slope still contains the symbol x\n  give it a value with: with x = …",
        ),
        (
            "symbol x, y\nanswer round(y + x)",
            "error at line 2, column 8\n  y + x still contains the symbol x\n  give it a value with: with x = …",
        ),
        (
            "symbol x\nanswer if sin(x) = cos(x) then 1 else 2",
            "error at line 2, column 18\n  cannot decide whether sin(x) = cos(x)\n  give the symbols values with: with",
        ),
        (
            "symbol x\nanswer [n for n in 1..2 where n * sin(x) = sin(x)]",
            "error at line 2, column 42\n  cannot decide whether n * sin(x) = sin(x)\n  give the symbols values with: with",
        ),
        (
            "symbol x\nlet t = sin(x)^2 + cos(x)^2 = 1\nanswer 1",
            "error at line 2, column 29\n  cannot decide whether sin(x)^2 + cos(x)^2 = 1\n  give the symbols values with: with",
        ),
        // `no_exact_root` fills in the call as written, not its values.
        (
            "let x = -4\nanswer sqrt(x)",
            "error at line 2, column 8\n  sqrt(x) has no exact value\n  a negative number has no real square root",
        ),
        (
            "answer sqrt(-2/3)",
            "error at line 1, column 8\n  sqrt(-2 / 3) has no exact value\n  a negative number has no real square root",
        ),
        (
            "let a = 0 - 4\nanswer sqrt(a)",
            "error at line 2, column 8\n  sqrt(a) has no exact value\n  a negative number has no real square root",
        ),
        // A root whose number is too large to factor says so, not that it has no value.
        (
            "answer sqrt(2^127 - 1)",
            "error at line 1, column 8\n  cannot find the exact form of sqrt(2^127 - 1): the number is too large to factor\n  use: estimate sqrt(2^127 - 1)",
        ),
        (
            "let n = 2^127 - 1\nanswer 3 + sqrt(n)",
            "error at line 2, column 12\n  cannot find the exact form of sqrt(n): the number is too large to factor\n  use: estimate sqrt(n)",
        ),
        (
            "symbol x\nanswer x / 0",
            "error at line 2, column 10\n  division by zero",
        ),
        (
            "symbol x\nanswer 1 / x with x = 0",
            "error at line 2, column 8\n  division by zero",
        ),
        (
            "answer gcd(sqrt(2), 2)",
            "error at line 1, column 8\n  gcd needs a whole number, found sqrt(2)",
        ),
        (
            "answer 1..sqrt(2)",
            "error at line 1, column 9\n  a range needs a whole number, found sqrt(2)",
        ),
        (
            "answer date(2026, 1, 1) + sqrt(2) * 1 day",
            "error at line 1, column 25\n  the number of a quantity must be an exact fraction, found sqrt(2) * 1 day\n  round it first: round(sqrt(2) * 1 day)",
        ),
    ];
    for (src, want) in cases {
        assert_eq!(core(src), *want, "{src}");
    }
}

#[test]
fn symbols_and_with_follow_the_scope_rules() {
    // The unknown after `for` is a symbol from the start of its statement.
    let f = Fake::deriving(Ok(int(2)));
    assert_eq!(
        out(
            "let d = differentiate 2 * x for x\nanswer d + x with x = 1",
            Some(&f)
        ),
        "answer: 3\nevidence: computed"
    );
    // A symbol is visible in a definition's body.
    assert_eq!(
        core("symbol t\ndefine sq(n: Number) gives Formula = n * t\nanswer sq(3) with t = 2"),
        "answer: 6\nevidence: computed"
    );
    // One symbol per `with`, applied in turn.
    assert_eq!(
        core("symbol a, b, x\nanswer a * x + b with a = 2 with b = 3"),
        "answer: 2 * x + 3\nevidence: computed"
    );
}

// -- Property tests ------------------------------------------------------------

/// An exact root printed by the interpreter reads back as the same value.
#[test]
fn exact_roots_paste_back() {
    property("exact roots paste back", 0xA1_0001, 60, |rng: &mut Rng| {
        let a = rng.range_i64(-12, 12);
        let b = rng.range_i64(-12, 12);
        let c = rng.range_i64(1, 12);
        let d = rng.range_i64(2, 30);
        let src = format!("answer ({a} + {b} * sqrt({d})) / {c}");
        let first = core(&src);
        let Some(printed) = first
            .strip_prefix("answer: ")
            .and_then(|r| r.strip_suffix("\nevidence: computed"))
        else {
            return Err(format!("{src}: {first}"));
        };
        let again = core(&format!("answer {printed}"));
        if again != first {
            return Err(format!("{src}: {first} then {again}"));
        }
        // The value agrees with a + b·√d over c by the definition: squaring
        // c·v - a gives b²d.
        let check = core(&format!(
            "check ({c} * ({printed}) - {a})^2 = {}",
            Int::from_i64(b * b * d)
        ));
        if !check.starts_with("check 1: true") {
            return Err(format!("{src}: {check}"));
        }
        Ok(())
    });
}

/// Formula arithmetic agrees with numbers once every symbol has a value:
/// `(p with x = v)` equals `p` computed with `v` in place of `x`.
#[test]
fn with_agrees_with_numbers() {
    property(
        "with agrees with numbers",
        0xA1_0002,
        60,
        |rng: &mut Rng| {
            let k: Vec<i64> = (0..4).map(|_| rng.range_i64(-9, 9)).collect();
            let v = rng.range_i64(-6, 6);
            let poly = |t: &str| {
                format!(
                    "({k0}) * {t}^3 + ({k1}) * {t}^2 - ({k2}) * {t} + ({k3})",
                    k0 = k[0],
                    k1 = k[1],
                    k2 = k[2],
                    k3 = k[3]
                )
            };
            let with = core(&format!("symbol x\nanswer {} with x = {v}", poly("x")));
            let direct = core(&format!("answer {}", poly(&format!("({v})"))));
            if with == direct {
                Ok(())
            } else {
                Err(format!("{with} against {direct}"))
            }
        },
    );
}

#[test]
fn a_formula_value_keeps_its_tree() {
    // The text is the canonical form; the tree is as built, which solve
    // substitutes into (see a_zero_denominator_in_the_equation_as_written).
    let r = result("symbol x\nanswer x / x", None);
    match r.answer {
        Some(crate::value::Value::Formula(f)) => {
            assert_eq!(f.text(), "1");
            let mut b = crate::budget::Budget::new(Limits::DEFAULT);
            assert_eq!(
                print_raw(f.formula(), &mut b).ok().as_deref(),
                Some("x / x")
            );
        }
        other => panic!("{other:?}"),
    }
    let _ = Rc::new(0);
}

#[test]
fn exact_extensions_stay_symbolic() {
    for src in [
        "let y = 1 + sqrt(2)\nanswer sqrt(y)",
        "answer sqrt(2) + sqrt(3)",
        "answer 2^(1 / 3)",
    ] {
        let got = core(src);
        assert!(
            got.starts_with("answer: ") && got.ends_with("evidence: computed"),
            "{got}"
        );
    }
}

#[test]
fn mixed_and_nested_radicals_remain_exact() {
    for expr in [
        "(sqrt(2) + sqrt(3))^2 = 5 + 2 * sqrt(6)",
        "sqrt(sqrt(2))^2 = sqrt(2)",
        "sqrt(sqrt(2)+sqrt(3))^2 = sqrt(2)+sqrt(3)",
        "(2^(1/3))^3 = 2",
    ] {
        assert_eq!(
            core(&format!("answer {expr}\n")),
            "answer: true\nevidence: computed",
            "{expr}"
        );
    }
    for expr in [
        "floor(sqrt(2)+sqrt(3))",
        "round(2^(1/3))",
        "sum([sqrt(2)+sqrt(3)])",
    ] {
        let text = core(&format!("answer {expr}\n"));
        assert!(!text.contains("internal error"), "{expr}: {text}");
    }
}

#[test]
fn rounding_a_constant_without_the_engine_is_as_before() {
    // The bounds come from the engine: without it, the errors of exact evaluation.
    assert_eq!(
        core("answer round(pi * 3, 2)"),
        "error at line 1, column 8\n  pi * 3 still contains the symbol pi\n  give it a value with: with pi = …"
    );
    assert_eq!(
        core("answer floor(sqrt(2) + sqrt(3))"),
        "error at line 1, column 8\n  sqrt(2) + sqrt(3) has no exact value\n  use: estimate sqrt(2) + sqrt(3)"
    );
    assert_eq!(
        core("answer sqrt(2) + sqrt(3) > 3"),
        "error at line 1, column 26\n  sqrt(2) + sqrt(3) has no exact value\n  use: estimate sqrt(2) + sqrt(3)"
    );
    // The square root of a fraction needs only the whole square root.
    assert_eq!(
        core(
            "answer [floor(sqrt(10^24 + 1)), round(sqrt(2), 5), ceiling(sqrt(16)), round(sqrt(-0))]"
        ),
        "answer: [1000000000000, 1.41421, 4, 0]\nevidence: computed"
    );
    // A formula with an exact value rounds as its number does.
    assert_eq!(
        core("symbol x\nanswer round(x^2 / 3 with x = 2, 1)"),
        "answer: 1.3\nevidence: computed"
    );
    assert_eq!(
        core("let a = -4\nanswer floor(sqrt(a))"),
        "error at line 2, column 14\n  sqrt(a) has no exact value\n  a negative number has no real square root"
    );
}

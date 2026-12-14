//! `Session`: declarations, failures before the run, and the boundary.

use super::*;

fn session() -> Session {
    Session::new(Limits::DEFAULT)
}

#[test]
fn a_parse_error_is_the_result() {
    let program = "let paid = 3 * 9\nanswer 30 - paid)\n";
    let r = session().run(program);
    let d = r.error.as_ref().expect("an error");
    assert_eq!(d.kind.info().phase, crate::syntax::Phase::Reading);
    assert!(r.to_text(program).starts_with("error at line 2"));
    assert!(r.answer.is_none() && r.checks.is_empty() && r.steps_used == 0);
}

#[test]
fn a_check_error_is_the_result() {
    let program = "let paid = 3 * 9\nanswer 30 - paied\n";
    let r = session().run(program);
    assert_eq!(
        r.to_text(program),
        "error at line 2, column 13\n  unknown name: paied\n  did you mean: paid"
    );
    assert_eq!(
        session().check(program).map_err(|d| d.render(program)),
        Err("error at line 2, column 13\n  unknown name: paied\n  did you mean: paid".to_string())
    );
}

#[test]
fn check_without_running() {
    assert_eq!(session().check("answer 1 + 2"), Ok(()));
    let d = session().check("check").expect_err("an error");
    assert_eq!(d.kind.info().phase, crate::syntax::Phase::Reading);
}

#[test]
fn host_units_are_known_to_programs_and_tool_signatures() {
    let mut s = session();
    assert_eq!(s.declare_unit("apple or apples"), Ok(()));
    assert_eq!(s.declare_unit("dozen = 12 apples"), Ok(()));
    assert_eq!(s.check("answer 2 dozen + 1 apple"), Ok(()));
    assert_eq!(
        s.declare_tool("pick(n: Nat) gives Quantity in apples", "apples", |_| Ok(
            Value::int(1)
        )),
        Ok(())
    );
    assert_eq!(s.tools().len(), 1);
    assert_eq!(s.check("answer pick(2)"), Ok(()));
    let d = s.declare_unit("apple").expect_err("declared twice");
    assert_eq!(d.kind, ErrorKind::NameTaken);
}

#[test]
fn tool_names_are_checked() {
    let mut s = session();
    let ok = |_: &[Value]| Ok(Value::int(1));
    let d = s
        .declare_tool("sum(x: Number) gives Number", "", ok)
        .expect_err("a library name");
    assert_eq!(d.message, "sum is a library function");
    assert_eq!(
        s.declare_tool("price(item: Text) gives Number", "", ok),
        Ok(())
    );
    let d = s
        .declare_tool("price(item: Text) gives Number", "", ok)
        .expect_err("declared twice");
    assert_eq!(d.kind, ErrorKind::NameTaken);
    assert_eq!(d.message, "price is built in");
    let d = s
        .declare_tool("f(x: Numbr) gives Number", "", ok)
        .expect_err("unknown type");
    assert_eq!(d.message, "unknown type: Numbr");
    let d = s
        .declare_tool("g(x: Number gives Number", "", ok)
        .expect_err("a parse error");
    assert_eq!(d.kind.info().phase, crate::syntax::Phase::Reading);
    assert_eq!(s.tools().len(), 1);
}

#[test]
fn the_mathematics_library_is_what_the_host_installed() {
    let mut s = session();
    assert!(!s.has_math());
    s.install_math(HalfEngine);
    assert!(s.has_math());
    assert_eq!(s.limits(), Limits::DEFAULT);
}

#[test]
fn runs_keep_nothing_of_each_other() {
    let mut s = session();
    let first = s.run("let x = 1\nanswer x");
    let _ = first;
    // A name of the first program is unknown to the second.
    let second = s.run("answer x");
    assert_eq!(
        second.error.as_ref().map(|d| d.kind),
        Some(ErrorKind::UnknownName)
    );
}

#[test]
fn hostile_text_never_panics() {
    let mut s = session();
    for text in [
        "",
        "\u{feff}",
        "answer",
        "((((((",
        "answer \"",
        "answer 1/0",
        "\0\u{1}",
        "let let = let",
        "answer [1, 2, 3][4]",
    ] {
        let r = s.run(text);
        let _ = r.to_text(text);
        let _ = r.to_json(text);
    }
}

#[test]
fn an_unwinding_bug_is_an_internal_error() {
    let r = failed(internal());
    assert_eq!(
        r.to_text(""),
        "error\n  internal error\n  please report this program"
    );
    assert!(r.to_json("").contains(
        r#""error": {"kind": "internal", "line": null, "column": null, "message": "internal error", "hint": "please report this program"}"#
    ));
}

/// An engine that answers every value estimate with one canned enclosure.
struct HalfEngine;

impl crate::engine::MathEngine for HalfEngine {
    fn estimate_value(
        &self,
        _: &crate::check::CheckedExpr,
        _: u32,
        _: &mut crate::engine::Cx<'_>,
    ) -> Result<crate::engine::Enclosure, crate::engine::Unknown> {
        let half = crate::num::Rat::parse_number_text("0.5", 10).expect("a number");
        Ok(crate::engine::Enclosure::point(half))
    }

    fn estimate_roots(
        &self,
        _: &crate::engine::Equation<'_>,
        _: u32,
        _: &mut crate::engine::Cx<'_>,
    ) -> Result<crate::engine::EstimateOutcome, crate::engine::Unknown> {
        Err(crate::engine::Unknown::Unsupported)
    }

    fn solve(
        &self,
        _: &[crate::engine::Relation],
        _: &[crate::engine::Symbol],
        _: &mut crate::engine::Cx<'_>,
    ) -> Result<crate::engine::SolveOutcome, crate::engine::Unknown> {
        Ok(crate::engine::SolveOutcome::unknown())
    }

    fn differentiate(
        &self,
        _: &crate::formula::Formula,
        _: crate::engine::Symbol,
        _: &mut crate::engine::Cx<'_>,
    ) -> Result<crate::formula::Formula, crate::engine::Unknown> {
        Err(crate::engine::Unknown::Unsupported)
    }
}

#[test]
fn the_installed_engine_reaches_the_run() {
    let program = "answer estimate sqrt(2)";
    let mut s = session();
    assert!(!s.has_math());
    assert_eq!(
        s.run(program).to_text(program),
        "error at line 1, column 8\n  estimate needs the mathematics library"
    );
    s.install_math(HalfEngine);
    assert!(s.has_math());
    assert_eq!(
        s.run(program).to_text(program),
        "answer: ≈ 0.500000\nevidence: estimated, 6 digits"
    );
}

/// The walk meter (`budget::walk`) is armed only while a run is under way:
/// after a run that ends in an answer, an error, a budget stop, a spent
/// meter, a caught panic or a failure before the run, walking a value far
/// larger than the run's allowance is unmetered.
#[test]
fn the_walk_meter_is_disarmed_after_every_run() {
    use crate::budget::walk;
    use crate::syntax::ErrorKind;
    // 3 * 2^14 - 2 = 49 150 values below the top: far above the allowance
    // of 16 * 100 a run of this session has.
    let mut big = Value::list(vec![Value::int(1)]);
    for _ in 0..14 {
        big = Value::list(vec![big.clone(), big]);
    }
    let unmetered = |after: &str| {
        assert!(!walk::armed(), "after {after}");
        assert_eq!(crate::value::tree_nodes(&big), 49_150, "after {after}");
        let text = big.full_text(&Types::new());
        assert!(text.len() > 100_000, "after {after}");
        assert!(!walk::spent() && walk::used() == 0, "after {after}");
    };
    let mut s = Session::new(Limits {
        steps: 100,
        ..Limits::DEFAULT
    });
    s.declare_tool("boom(n: Number) gives Number", "", |_| {
        panic!("a tool that panics")
    })
    .expect("declared");
    let tower = "let a0 = [1]\nlet a1 = [a0, a0]\nlet a2 = [a1, a1]\nlet a3 = [a2, a2]\n\
                 let a4 = [a3, a3]\nlet a5 = [a4, a4]\nlet a6 = [a5, a5]\nlet a7 = [a6, a6]\n\
                 let a8 = [a7, a7]\nanswer a8\n";
    let runs: [(&str, &str, Option<ErrorKind>); 6] = [
        ("an answer", "answer 1 + 2", None),
        ("an error", "answer 1 / 0", Some(ErrorKind::DivisionByZero)),
        (
            "a budget stop",
            "answer repeat s from 0 until s < 0: s + 1",
            Some(ErrorKind::OutOfSteps),
        ),
        ("a spent meter", tower, Some(ErrorKind::OutOfSteps)),
        (
            "a caught panic",
            "answer boom(1)",
            Some(ErrorKind::Internal),
        ),
        (
            "a parse error",
            "answer (",
            Some(ErrorKind::UnclosedBracket),
        ),
    ];
    unmetered("nothing");
    for (what, program, kind) in runs {
        let r = s.run(program);
        assert_eq!(r.error.as_ref().map(|d| d.kind), kind, "{what}");
        unmetered(what);
    }
}

#[test]
fn formula_domains_survive_calls_and_solution_families() {
    let mut s = session();
    s.install_math(crate::math::engine());
    for (src, expected) in [
        (
            "symbol x\ndefine ident(f: Formula) gives Formula = f\nlet unused = ident(x)\nanswer solve ident(x^2/x) = 0 for x",
            "no solution",
        ),
        (
            "symbol x\ndefine ident(f: Formula) gives Formula = f\nlet unused = ident(x^2/x)\nanswer solve ident(x) = 0 for x",
            "x = 0",
        ),
        (
            "answer solve [x + 1/(1/y) = 0] for [x,y]",
            "x = -y, for every y, if y != 0",
        ),
        (
            "symbol a\nanswer solve x + 1/(1/a) = 0 for x",
            "x = -a, if a != 0",
        ),
        (
            "symbol a\nanswer solve x + (a^-1)^-1 = 0 for x",
            "x = -a, if a != 0",
        ),
    ] {
        let got = s.run(src).to_text(src);
        assert_eq!(
            got.lines().next().unwrap(),
            format!("answer: {expected}"),
            "{src}\n{got}"
        );
    }
}

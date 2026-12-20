//! Tests of the checker: the design document's programs, the checked tree's
//! shape, and property tests on random and mutated programs. Every program
//! that checks goes through the validator.

use crate::budget::Limits;
use crate::host::ToolDecl;
use crate::syntax::ast::{BinaryOp, CompareOp, Quantifier};
use crate::syntax::{parse, parse_tool_signature};
use crate::testkit::{Rng, property};
use crate::types::{Accept, Type};

use super::validate::validate;
use super::{
    Callee, CheckedKind, CheckedProgram, CheckedStmtKind, DefineBody, Domain, Scope, check,
};

/// The scope of the tests: built-in units, the mathematics library, and the
/// tools given by their signatures.
pub(super) fn scope_with(tools: &[&str]) -> Scope {
    let mut scope = Scope::new(Limits::DEFAULT);
    scope.math = true;
    for t in tools {
        let sig = parse_tool_signature(t, &scope.units.unit_names()).expect("a tool signature");
        scope
            .tools
            .push(ToolDecl::new(sig, "a tool", &scope.units).expect("a tool"));
    }
    scope
}

pub(super) fn scope_without_math() -> Scope {
    Scope::new(Limits::DEFAULT)
}

/// Parses and checks; the rendered error, if any. A program that checks is
/// validated.
pub(super) fn run(scope: &Scope, src: &str) -> Result<CheckedProgram, String> {
    let program = parse(src, &scope.units.unit_names())
        .map_err(|d| format!("parse error: {}", d.render(src)))?;
    let checked = check(&program, src, scope).map_err(|d| d.render(src))?;
    validate(&checked).map_err(|e| format!("invalid checked tree: {e}"))?;
    Ok(checked)
}

pub(super) fn ok_with(tools: &[&str], src: &str) -> CheckedProgram {
    match run(&scope_with(tools), src) {
        Ok(p) => p,
        Err(e) => panic!("program:\n{src}\ngave:\n{e}"),
    }
}

pub(super) fn ok(src: &str) -> CheckedProgram {
    ok_with(&[], src)
}

pub(super) fn err_scope(scope: &Scope, src: &str) -> String {
    match run(scope, src) {
        Ok(_) => panic!("program:\n{src}\nchecked without error"),
        Err(e) => e,
    }
}

pub(super) fn err_with(tools: &[&str], src: &str) -> String {
    err_scope(&scope_with(tools), src)
}

pub(super) fn err(src: &str) -> String {
    err_with(&[], src)
}

// -- The design document's programs -------------------------------------------

/// Every program of language-design.md that uses only what this stage
/// covers, with the tools its setup declares.
const EXAMPLES: &[(&str, &str)] = &[
    (
        "counting-letters",
        "answer count c in \"strawberry\" where c = \"r\"\n",
    ),
    (
        "following-the-money",
        "let paid = 3 * (10 - 1)  -- what the guests are out\nlet hotel = 30 - 5  -- what the hotel kept\nlet bellboy = 2\nlet returned = 3 * 1\n\ncheck paid = hotel + bellboy  -- where the 27 went\ncheck paid + returned = 30  -- the original 30, fully accounted for\ncheck paid + bellboy = 30  -- the sum the puzzle invites\nanswer paid - hotel - bellboy  -- money unaccounted for\n",
    ),
    (
        "estimate-quintic",
        "answer estimate x^5 - x - 1 = 0 for x in -10..10\n",
    ),
    (
        "estimate-sine",
        "answer estimate sin(x) = 1 / 2 for x in 0..6\n",
    ),
    ("estimate-square-root", "answer estimate sqrt(2)\n"),
    (
        "logic-puzzle",
        "type Pet is cat or dog or fish\n\nanswer find ana, ben, cy in Pet\n  where distinct(ana, ben, cy)\n    and ana != cat\n    and ben != dog\n    and ben != cat\n    and cy != fish\n",
    ),
    (
        "send-more-money",
        "answer find s, e, n, d, m, o, r, y in 0..9\n  where distinct(s, e, n, d, m, o, r, y)\n    and s != 0\n    and m != 0\n    and 1000 * s + 100 * e + 10 * n + d + 1000 * m + 100 * o + 10 * r + e = 10000 * m + 1000 * o + 100 * n + 10 * e + y\n",
    ),
    (
        "stepping-through-rounds",
        "answer repeat s from 5 for round in 1..10: 2 * s - 3\n",
    ),
    (
        "sequence-of-moves",
        "answer search s from (a: 0, b: 0) until s.b = 4: [\n  (a: 3, b: s.b),  -- fill the small jug\n  (a: s.a, b: 5),  -- fill the large jug\n  (a: 0, b: s.b),  -- empty the small jug\n  (a: s.a, b: 0),  -- empty the large jug\n  (a: s.a - min(s.a, 5 - s.b), b: s.b + min(s.a, 5 - s.b)),  -- pour small into large\n  (a: s.a + min(s.b, 3 - s.a), b: s.b - min(s.b, 3 - s.a))  -- pour large into small\n]\n",
    ),
    (
        "cheapest-sequence",
        "answer search s from (n: 1, cost: 0) until s.n = 21 lowest s.cost: [\n  (n: s.n + 1, cost: s.cost + 1),\n  (n: 2 * s.n, cost: s.cost + 3)\n]\n",
    ),
    (
        "highest-product",
        "answer find x, y in 1..19 where x + y = 20 highest x * y\n",
    ),
    (
        "chain-of-tool-calls",
        "let items = [\"bolt\", \"nut\", \"washer\"]\nlet value = sum([price(i) * stock(i) for i in items])\nanswer value\n",
    ),
    (
        "every-case",
        "check all n in 1..1000: (n * n + n) mod 2 = 0\n",
    ),
    (
        "every-number",
        "prove all n in Nat: (n * n + n) mod 2 = 0\n",
    ),
    (
        "prove-induction",
        "prove all n in Nat: sum([i for i in 1..n]) = n * (n + 1) / 2\n",
    ),
    (
        "prove-polynomial-identity",
        "prove all a, b in Number: (a + b)^2 = a^2 + 2 * a * b + b^2\n",
    ),
    ("prove-refuted", "prove all n in Nat: 2^n > n^2\n"),
    (
        "prove-unknown",
        "prove all n in Nat: is_prime(n * n + n + 41)\n",
    ),
    (
        "prove-odd-square",
        "prove all n in Int: n mod 2 = 1 implies n * n mod 2 = 1\n",
    ),
    (
        "prove-odd-sum",
        "prove all a, b in Int: a mod 2 = 1 and b mod 2 = 1 implies (a + b) mod 2 = 0\n",
    ),
    ("prove-square-at-least", "prove all n in Nat: n^2 >= n\n"),
    ("unknown-name-fixed", "let paid = 3 * 9\nanswer 30 - paid\n"),
    (
        "tool-declarations",
        "tool price(item: Text) gives Number  -- current unit price\ntool lookup(query: Text) gives List of Text  -- passages matching the query\nanswer price(\"bolt\")\n",
    ),
    (
        "quantities",
        "let distance = 120 km\nlet time = 1.5 h\nanswer distance / time\n",
    ),
    (
        "own-units",
        "unit apple or apples\nunit dozen = 12 apples\nanswer 3 dozen + 5 apples in apples\n",
    ),
    (
        "dates-and-times",
        "let start = date(2026, 12, 11)\nlet due = start + 45 days\nanswer weekday(due)\n",
    ),
    (
        "counting-stairs",
        "define ways(n: Nat) gives Nat\n  when n is 0: 1\n  when n is 1: 1\n  otherwise: ways(n - 1) + ways(n - 2)\n\nanswer ways(50)\n",
    ),
    (
        "prove-induction-definition",
        "define f(n: Nat) gives Number\n  when n is 0: 0\n  otherwise: f(n - 1) + n\nprove all n in Nat: f(n) = n * (n + 1) / 2\n",
    ),
];

/// The tools of the design document's setups.
const TOOLS: &[&str] = &[
    "price(item: Text) gives Number",
    "stock(item: Text) gives Number",
    "lookup(query: Text) gives List of Text",
];

/// The design document's programs of algebra.
const ALGEBRA_EXAMPLES: &[&str] = &[
    "answer solve 3 * x + 7 = 22 for x\n",
    "answer solve x^2 - 5 * x + 6 = 0 for x\n",
    "answer solve sqrt(x + 3) = x - 3 for x\n",
    "symbol a, b, c\nanswer solve a * x + b = c for x\n",
    "let slope = differentiate x * (10 - x) for x\ncheck (slope with x = 4) > 0  -- still rising before\ncheck (slope with x = 6) < 0  -- falling after\nanswer solve slope = 0 for x\n",
];

#[test]
fn every_example_of_the_design_document_checks() {
    for (name, src) in EXAMPLES {
        if let Err(e) = run(&scope_with(TOOLS), src) {
            panic!("{name}:\n{e}");
        }
    }
}

#[test]
fn examples_of_algebra_check() {
    for src in ALGEBRA_EXAMPLES {
        let p = ok_with(TOOLS, src);
        let ty = &answer(&p).ty;
        assert_eq!(*ty, Type::Solutions, "{src}");
    }
}

// -- The shape of the checked tree --------------------------------------------

fn answer(p: &CheckedProgram) -> &super::CheckedExpr {
    p.answer().expect("an answer")
}

#[test]
fn literals_are_typed_and_converted() {
    let p = ok("answer [1, 2]");
    assert_eq!(answer(&p).ty, Type::list(Type::Int));
    let p = ok("answer [1, 2.5, -3]");
    assert_eq!(answer(&p).ty, Type::list(Type::Number));
    let p = ok("answer -3");
    assert_eq!(answer(&p).ty, Type::Int);
    assert!(answer(&p).literal().is_some());
    let p = ok("answer 15%");
    match &answer(&p).kind {
        CheckedKind::Number { value, written } => {
            assert_eq!(value.to_text(), "0.15");
            assert_eq!(&**written, "15%");
        }
        other => panic!("{other:?}"),
    }
    let p = ok("answer 90 km/h");
    assert!(matches!(answer(&p).ty, Type::Quantity(_)));
    assert_eq!(answer(&p).ty.written(&p.types), "Speed");
    let p = ok("answer 10 km / 2 km");
    assert_eq!(answer(&p).ty, Type::Number);
}

#[test]
fn arithmetic_types() {
    for (src, ty) in [
        ("answer 1 + 1", "Number"),
        ("answer 7 div 2", "Int"),
        ("answer 7.5 mod 2", "Number"),
        ("answer 7 m div 2 m", "Int"),
        ("answer 7 m mod 2 m", "Length"),
        ("answer 2 m * 3 m", "Area"),
        ("answer (2 m)^3", "Volume"),
        ("answer 120 km / 1.5 h", "Speed"),
        ("answer date(2026, 1, 1) - date(2025, 1, 1)", "Duration"),
        ("answer date(2026, 1, 1) + 3 months", "Date"),
        ("answer time(14, 30) + 2 h", "Time"),
        ("answer 20 degC - 5 degC", "TemperatureChange"),
        ("answer 20 degC + 5 delta_degC", "Temperature"),
        ("answer count x in 1..3 where x > 1", "Int"),
        ("answer all x in 1..3: x > 0", "Bool"),
        ("answer find x in 1..3 where x > 1", "List of (x: Int)"),
        ("answer tally([\"a\"])", "Map of Text to Int"),
        ("answer sum([1 km, 2 km])", "Length"),
        ("answer abs(-3 kg)", "Mass"),
        ("answer 26.2 miles in km", "Length"),
        ("answer repeat s from 5 for r in 1..10: 2 * s - 3", "Number"),
        ("answer [x * 2 for x in 1..3 where x > 1]", "List of Number"),
        ("answer \"a\" + \"b\"", "Text"),
        ("answer [1] + [2]", "List of Int"),
        ("answer [1] + [2.5]", "List of Number"),
        ("answer (1..3) + (4..5)", "List of Int"),
        ("answer [] + [\"a\"]", "List of Text"),
        ("answer sqrt(9 m^2)", "Length"),
        ("answer sqrt(16 m^4/s^2)", "Quantity in m^2/s"),
    ] {
        let p = ok(src);
        assert_eq!(answer(&p).ty.written(&p.types), ty, "{src}");
    }
}

#[test]
fn a_quantity_to_a_power_that_is_not_a_literal_has_its_kind_at_run_time() {
    let p = ok("let n = 2\nanswer (3 m)^n");
    assert_eq!(answer(&p).ty, Type::Any);
}

#[test]
fn calls_resolve_to_library_rows_definitions_and_tools() {
    let p = ok_with(
        TOOLS,
        "define half(x: Number) gives Number = x / 2\nanswer [round(2.5, 1), half(3), price(\"bolt\")]",
    );
    let CheckedKind::List(items) = &answer(&p).kind else {
        panic!("a list")
    };
    let callees: Vec<Callee> = items
        .iter()
        .map(|i| match &i.kind {
            CheckedKind::Call(c) => c.callee,
            other => panic!("{other:?}"),
        })
        .collect();
    let round = crate::library::FUNCTIONS
        .iter()
        .position(|f| f.signature == "round(x: Number, places: Whole)")
        .expect("round");
    assert_eq!(
        callees,
        vec![
            Callee::Library {
                row: round,
                overload: 1
            },
            Callee::Define(super::DefineId(0)),
            Callee::Tool(super::ToolId(0)),
        ]
    );
}

#[test]
fn run_time_checks_are_marked() {
    let p = ok("define f(n: Nat) gives Nat = n - 1\nlet x = 3 / 2\nanswer [f(x), gcd(x, 4)]");
    let d = &p.defines[0];
    let DefineBody::Expr(r) = &d.body else {
        panic!("an expression body")
    };
    assert_eq!(r.check.accept, Accept::CheckNat);
    let CheckedKind::List(items) = &answer(&p).kind else {
        panic!("a list")
    };
    for item in items {
        let CheckedKind::Call(c) = &item.kind else {
            panic!("a call")
        };
        assert!(c.args[0].check.is_needed(), "{}", item.print());
    }
    let p = ok("let a = 1 / 2\nanswer a..3");
    let CheckedKind::Range {
        lo_check, hi_check, ..
    } = &answer(&p).kind
    else {
        panic!("a range")
    };
    assert_eq!((*lo_check, *hi_check), (Accept::CheckWhole, Accept::Yes));
}

#[test]
fn frames_and_slots() {
    let p = ok(
        "let a = 1\nlet b = count x in 1..3 where x > a\ndefine f(n: Nat, m: Nat) gives Nat = count k in 1..n where k > m\nanswer f(a, b)",
    );
    // a, b, and the binder x in the program frame.
    assert_eq!(p.frame_size, 3);
    let d = &p.defines[0];
    assert_eq!(d.frame_size, 3);
    assert_eq!(d.params[0].slot.0, 0);
    assert_eq!(d.params[1].slot.0, 1);
    let CheckedStmtKind::Let { slot, .. } = &p.statements[1].kind else {
        panic!("a let")
    };
    assert_eq!(
        slot.0, 2,
        "a let's slot follows the names bound in its value"
    );
}

#[test]
fn the_mark_of_definitions_that_can_reach_a_tool() {
    let p = ok_with(
        TOOLS,
        "define a(x: Text) gives Number = b(x) + 1\ndefine b(x: Text) gives Number = c(x)\ndefine c(x: Text) gives Number = price(x)\ndefine d(n: Nat) gives Nat\n  when n is 0: 0\n  otherwise: d(n - 1)\ndefine e(n: Nat) gives Number = e2(n)\ndefine e2(n: Nat) gives Number = if n = 0 then 1 else e(n - 1) + a(\"x\")\nanswer a(\"bolt\") + d(3) + e(2)",
    );
    let marks: Vec<(&str, bool)> = p
        .defines
        .iter()
        .map(|d| (d.name.as_str(), d.reaches_tool))
        .collect();
    assert_eq!(
        marks,
        vec![
            ("a", true),
            ("b", true),
            ("c", true),
            ("d", false),
            ("e", true),
            ("e2", true)
        ]
    );
}

#[test]
fn conditions_keep_their_shape() {
    let p = ok("answer find x, y in 1..9 where distinct(x, y) and 0 <= y - x <= 3 and x != 2");
    let CheckedKind::Quantified {
        kind,
        binders,
        body,
        ..
    } = &answer(&p).kind
    else {
        panic!("a find")
    };
    assert_eq!(*kind, Quantifier::Find);
    assert_eq!(binders.len(), 1);
    assert_eq!(binders[0].names.len(), 2);
    // ((distinct and chain) and !=)
    let CheckedKind::Binary {
        op: BinaryOp::And,
        lhs,
        rhs,
        ..
    } = &body.as_ref().unwrap().kind
    else {
        panic!("an and")
    };
    assert!(matches!(&rhs.kind, CheckedKind::Chain { links, .. } if links[0].op == CompareOp::Ne));
    let CheckedKind::Binary {
        op: BinaryOp::And,
        lhs: d,
        rhs: chain,
        ..
    } = &lhs.kind
    else {
        panic!("an and")
    };
    assert!(matches!(&d.kind, CheckedKind::Call(c) if c.name.as_str() == "distinct"));
    assert!(matches!(&chain.kind, CheckedKind::Chain { links, .. } if links.len() == 2));
}

#[test]
fn a_dependent_domain_reads_the_earlier_binder() {
    let p = ok("answer find a in 1..3, b in a..5 where b > a");
    let CheckedKind::Quantified { binders, .. } = &answer(&p).kind else {
        panic!("a find")
    };
    let a = binders[0].names[0].slot;
    let Domain::Expr(d) = &binders[1].domain else {
        panic!("an expression domain")
    };
    assert!(d.reads(a));
}

#[test]
fn prove_domains_and_patterns() {
    let p = ok("prove all n in Nat: n^2 >= n");
    let CheckedStmtKind::Prove { n, claim } = &p.statements[0].kind else {
        panic!("a prove")
    };
    assert_eq!(*n, 1);
    let CheckedKind::Quantified { binders, .. } = &claim.kind else {
        panic!("an all")
    };
    assert!(matches!(
        &binders[0].domain,
        Domain::Type { ty: Type::Nat, .. }
    ));
    let p = ok(
        "define f(d: Weekday) gives Nat\n  when d is monday: 1\n  otherwise: 0\nanswer f(weekday(date(2026, 12, 14)))",
    );
    let DefineBody::Clauses { whens, .. } = &p.defines[0].body else {
        panic!("clauses")
    };
    assert_eq!(
        whens[0].pattern,
        crate::value::Value::Named(crate::types::TypeId::WEEKDAY, 0)
    );
}

#[test]
fn the_canonical_print_of_a_node() {
    let p = ok("answer 2^(1 / 5)+  sqrt( 4 )");
    let CheckedKind::Binary { lhs, rhs, .. } = &answer(&p).kind else {
        panic!("a sum")
    };
    assert_eq!(lhs.print(), "2^(1 / 5)");
    assert_eq!(rhs.print(), "sqrt(4)");
    assert_eq!(answer(&p).print(), "2^(1 / 5) + sqrt(4)");
}

#[test]
fn the_estimate_unknown_is_a_symbol_afterwards() {
    let e = err("answer estimate x^2 = 2 for x in 0..2\nlet x = 1");
    assert_eq!(
        e,
        "error at line 2, column 5\n  x is already defined at line 1\n  choose another name"
    );
    // A symbol from the start of its statement: a later statement uses it.
    let p = ok("answer estimate x^2 = 2 for x in 0..2\ncheck x + x = 2 * x");
    assert_eq!(p.statements.len(), 2);
}

#[test]
fn units_and_types_of_the_program_are_kept() {
    let p = ok("unit apple or apples\ntype Pet is cat or dog\nanswer 3 apples");
    assert!(p.units.is_known("apples"));
    assert!(p.types.by_name("Pet").is_some());
}

// -- Property tests -----------------------------------------------------------

/// Tokens for random programs.
const TOKENS: &[&str] = &[
    "let",
    "define",
    "type",
    "unit",
    "check",
    "answer",
    "tool",
    "prove",
    "symbol",
    "x",
    "y",
    "n",
    "s",
    "f",
    "cat",
    "dog",
    "Pet",
    "Nat",
    "Int",
    "Number",
    "Text",
    "List",
    "of",
    "Map",
    "to",
    "Quantity",
    "in",
    "km",
    "h",
    "m",
    "apples",
    "=",
    "+",
    "-",
    "*",
    "/",
    "^",
    "div",
    "mod",
    "<",
    "<=",
    "!=",
    "and",
    "or",
    "not",
    "implies",
    "contains",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    ",",
    ":",
    ".",
    "..",
    "1",
    "2.5",
    "0",
    "\"a\"",
    "true",
    "if",
    "then",
    "else",
    "find",
    "all",
    "some",
    "count",
    "where",
    "for",
    "repeat",
    "from",
    "until",
    "search",
    "lowest",
    "highest",
    "estimate",
    "digits",
    "when",
    "is",
    "otherwise",
    "gives",
    "sum",
    "min",
    "date",
    "sqrt",
    "sin",
    "gcd",
    "price",
    "or",
    "\n",
    "\n",
    "\n",
    "solve",
    "with",
    "differentiate",
];

#[test]
fn random_token_soup_never_panics() {
    let scope = scope_with(TOOLS);
    property(
        "check: random token soup",
        0x5eed_c4ec,
        3000,
        |rng: &mut Rng| {
            let len = rng.below(40) as usize;
            let mut src = String::new();
            for _ in 0..len {
                src.push_str(rng.pick(TOKENS));
                src.push(' ');
            }
            // Either result is fine; only a panic fails.
            let _ = run(&scope, &src);
            Ok(())
        },
    );
}

#[test]
fn mutated_examples_never_panic_and_check_valid_trees() {
    let scope = scope_with(TOOLS);
    let words: Vec<&str> = TOKENS.iter().copied().filter(|t| *t != "\n").collect();
    property(
        "check: mutated examples",
        0xc0ffee,
        3000,
        |rng: &mut Rng| {
            let (_, src) = rng.pick(EXAMPLES);
            let mut toks: Vec<String> = src.split(' ').map(str::to_string).collect();
            for _ in 0..=rng.below(3) {
                let i = rng.index(toks.len());
                match rng.below(3) {
                    0 => toks[i] = rng.pick(&words).to_string(),
                    1 => {
                        toks.remove(i);
                    }
                    _ => toks.insert(i, rng.pick(&words).to_string()),
                }
                if toks.is_empty() {
                    break;
                }
            }
            let mutated = toks.join(" ");
            match run(&scope, &mutated) {
                Err(e) if e.starts_with("invalid checked tree") => Err(format!("{mutated}\n{e}")),
                _ => Ok(()),
            }
        },
    );
}

#[test]
fn deep_programs_do_not_overflow() {
    let deep = format!("answer {}1{}", "(".repeat(190), ")".repeat(190));
    ok(&deep);
    let mut long = String::from("answer 1");
    for _ in 0..190 {
        long.push_str(" + 1");
    }
    ok(&long);
}

#[test]
fn the_deepest_programs_check_on_a_small_stack() {
    // The parser allows 200 levels; the checker must manage them on the
    // 1 MB stack the evaluator's depth is sized for (guide section 3.2).
    let programs = [
        format!("answer {}1{}", "(".repeat(199), ")".repeat(199)),
        format!("answer {}1{}", "[".repeat(199), "]".repeat(199)),
        format!("answer {}1", "-".repeat(199)),
        format!("check {}true", "not ".repeat(199)),
        format!(
            "answer {}1{}",
            "if true then ".repeat(66),
            " else 2".repeat(66)
        ),
        format!(
            "answer {}x{}",
            "[x for x in ".repeat(66),
            " ]".repeat(66).replace(' ', "")
        ),
    ];
    let handle = std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            let scope = scope_with(&[]);
            for src in &programs {
                if let Ok(p) = parse(src, &scope.units.unit_names()) {
                    let _ = check(&p, src, &scope);
                }
            }
        })
        .expect("a thread");
    assert!(handle.join().is_ok());
}

#[test]
fn a_field_of_a_value_whose_type_is_known_only_when_it_runs() {
    let p = ok("answer first([]).a");
    assert!(matches!(
        &answer(&p).kind,
        CheckedKind::Field { index: None, .. }
    ));
}

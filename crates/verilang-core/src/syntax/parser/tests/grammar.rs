//! Each production of grammar.md and each row of its section 5, as text
//! against the tree.

use super::super::super::ast::{ExprKind, Stmt};
use super::super::super::span::Span;
use super::super::{parse_tool_signature, parse_unit_body};
use super::{kind, sexp, sx, tree, units};

/// The tree of one `answer` statement.
fn a(expr: &str) -> String {
    let s = sx(&format!("answer {expr}"));
    s.strip_prefix("(answer ")
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(&s)
        .to_string()
}

#[test]
fn statements() {
    assert_eq!(sx("let x = 1"), "(let x 1)");
    assert_eq!(sx("check x"), "(check x)");
    assert_eq!(sx("answer x"), "(answer x)");
    assert_eq!(
        sx("prove all n in Nat: n >= 0"),
        "(prove (all (n in Nat) (chain n >= 0)))"
    );
    assert_eq!(sx("symbol a"), "(symbol a)");
    assert_eq!(sx("symbol a, b, c"), "(symbol a b c)");
    assert_eq!(
        sx("type Pet is cat or dog or fish"),
        "(type Pet cat dog fish)"
    );
    assert_eq!(sx("type One is only"), "(type One only)");
    assert_eq!(sx("unit apple or apples"), "(unit apple apples)");
    assert_eq!(sx("unit dozen = 12 apples"), "(unit dozen = 12[apples])");
    assert_eq!(
        sx("unit Wh = 3600 kg*m^2/s^2"),
        "(unit Wh = 3600[kg*m^2/s^2])"
    );
    assert_eq!(
        sx("tool price(item: Text) gives Number"),
        "(tool price (item: Text) Number)"
    );
    assert_eq!(sx("tool now() gives Moment"), "(tool now () Moment)");
    assert_eq!(
        sx("define f(x: Number, y: Number) gives Number = x + y"),
        "(define f (x: Number y: Number) Number = (+ x y))"
    );
    assert_eq!(
        sx("define k() gives Number = 1"),
        "(define k () Number = 1)"
    );
    assert_eq!(
        sx(
            "define ways(n: Nat) gives Nat\n  when n is 0: 1\n  when n is 1: 1\n  otherwise: ways(n - 1) + ways(n - 2)"
        ),
        "(define ways (n: Nat) Nat (when n 0 1) (when n 1 1) (otherwise (+ (call ways (- n 1)) (call ways (- n 2)))))"
    );
    assert_eq!(
        sx("define g(x: Text) gives Bool when x is \"a\": true"),
        "(define g (x: Text) Bool (when x \"a\" true))"
    );
}

#[test]
fn patterns() {
    let d = |p: &str| {
        sx(&format!(
            "define f(x: Number) gives Number when x is {p}: 1"
        ))
    };
    assert!(d("-1").contains("(when x -1 1)"));
    assert!(d("2.5").contains("(when x 2.5 1)"));
    assert!(d("\"t\"").contains("(when x \"t\" 1)"));
    assert!(d("true").contains("(when x true 1)"));
    assert!(d("false").contains("(when x false 1)"));
    assert!(d("monday").contains("(when x monday 1)"));
}

#[test]
fn a_statement_ends_at_the_next_keyword() {
    assert_eq!(
        sx("let x = 1 let y = x answer y"),
        "(let x 1)\n(let y x)\n(answer y)"
    );
    assert_eq!(sx(""), "");
    assert_eq!(sx("-- only a comment"), "");
}

#[test]
fn spans() {
    let p = tree("let x = 1\nanswer  x + 22");
    let s = &p.statements[1].stmt;
    assert_eq!(s.span, Span::new(10, 24));
    let Stmt::Answer(e) = &s.kind else {
        panic!("not an answer")
    };
    assert_eq!(e.span, Span::new(18, 24));
    let ExprKind::Binary { op, lhs, rhs } = &e.kind else {
        panic!("not binary")
    };
    assert_eq!(op.span, Span::new(20, 21));
    assert_eq!(lhs.span, Span::new(18, 19));
    assert_eq!(rhs.span, Span::new(22, 24));
    // A bracketed expression's span covers its brackets.
    let p = tree("answer (1 + 2) * 3");
    let Stmt::Answer(e) = &p.statements[0].stmt.kind else {
        panic!()
    };
    assert_eq!(e.span, Span::new(7, 18));
    let ExprKind::Binary { lhs, .. } = &e.kind else {
        panic!()
    };
    assert_eq!(lhs.span, Span::new(7, 14));
    // A chain link and `contains` record where their operator is.
    let p = tree("check 1 < x <= 9\ncheck xs contains x");
    let Stmt::Check(e) = &p.statements[0].stmt.kind else {
        panic!()
    };
    let ExprKind::Chain { rest, .. } = &e.kind else {
        panic!()
    };
    assert_eq!(rest[0].op.span, Span::new(8, 9));
    assert_eq!(rest[1].op.span, Span::new(12, 14));
    let Stmt::Check(e) = &p.statements[1].stmt.kind else {
        panic!()
    };
    let ExprKind::Contains { op, .. } = &e.kind else {
        panic!()
    };
    assert_eq!(op.span, Span::new(26, 34));
    // A quantity spans its number and unit.
    let p = tree("answer 90 km/h");
    let Stmt::Answer(e) = &p.statements[0].stmt.kind else {
        panic!()
    };
    assert_eq!(e.span, Span::new(7, 14));
}

#[test]
fn operator_levels() {
    // Table of grammar.md section 4.1.
    assert_eq!(a("a implies b implies c"), "(implies a (implies b c))");
    assert_eq!(a("a or b or c"), "(or (or a b) c)");
    assert_eq!(a("a and b and c"), "(and (and a b) c)");
    assert_eq!(a("a or b and c"), "(or a (and b c))");
    assert_eq!(a("a and b implies c or d"), "(implies (and a b) (or c d))");
    assert_eq!(a("not a = b"), "(not (chain a = b))");
    assert_eq!(a("not not a"), "(not (not a))");
    assert_eq!(a("not a and b"), "(and (not a) b)");
    assert_eq!(a("1 < x < 10"), "(chain 1 < x < 10)");
    assert_eq!(a("a = b = c"), "(chain a = b = c)");
    assert_eq!(a("a != b"), "(chain a != b)");
    assert_eq!(a("xs contains x"), "(contains xs x)");
    assert_eq!(a("not xs contains x"), "(not (contains xs x))");
    assert_eq!(a("a + b in km"), "(in (+ a b) km)");
    assert_eq!(a("d in km in m"), "(in (in d km) m)");
    assert_eq!(a("f with x = 1 with y = 2"), "(with (with f x 1) y 2)");
    assert_eq!(a("f with x = 1 + 2"), "(with f x (+ 1 2))");
    assert_eq!(a("1..n + 1"), "(.. 1 (+ n 1))");
    assert_eq!(a("a - b - c"), "(- (- a b) c)");
    assert_eq!(a("a + b * c"), "(+ a (* b c))");
    assert_eq!(a("a * b div c mod d / e"), "(/ (mod (div (* a b) c) d) e)");
    assert_eq!(a("-2^2"), "(neg (^ 2 2))");
    assert_eq!(a("- -x"), "(neg (neg x))");
    assert_eq!(a("a - -b"), "(- a (neg b))");
    assert_eq!(a("2^3^2"), "(^ 2 (^ 3 2))");
    assert_eq!(a("2^-3"), "(^ 2 (neg 3))");
    assert_eq!(a("2^-3^2"), "(^ 2 (neg (^ 3 2)))");
    assert_eq!(a("2^- -3"), "(^ 2 (neg (neg 3)))");
    assert_eq!(a("-a.b"), "(neg (. a b))");
    assert_eq!(a("s.a.b"), "(. (. s a) b)");
    assert_eq!(a("s.a^2"), "(^ (. s a) 2)");
    assert_eq!(a("a = b and c < d"), "(and (chain a = b) (chain c < d))");
    assert_eq!(a("x + 1 < y in km"), "(chain (+ x 1) < (in y km))");
    assert_eq!(a("(a + b) * c"), "(* (+ a b) c)");
    assert_eq!(a("((x))"), "x");
    assert_eq!(a("(d in km) * 2"), "(* (in d km) 2)");
    assert_eq!(a("(a = b) = c"), "(chain (chain a = b) = c)");
    assert_eq!(a("(slope with x = 4) > 0"), "(chain (with slope x 4) > 0)");
    assert_eq!(a("a.b with x = 1 in km"), "(in (with (. a b) x 1) km)");
}

#[test]
fn primaries() {
    assert_eq!(a("42"), "42");
    assert_eq!(a("1_000"), "1_000");
    assert_eq!(a("6.02e23"), "6.02e23");
    assert_eq!(a("15%"), "15%");
    assert_eq!(a("\"a\\n\\\"b\\\"\""), "\"a\\n\\\"b\\\"\"");
    assert_eq!(a("true"), "true");
    assert_eq!(a("false"), "false");
    assert_eq!(a("e"), "e");
    assert_eq!(a("f()"), "(call f )");
    assert_eq!(a("f(1)"), "(call f 1)");
    assert_eq!(a("f (1, 2)"), "(call f 1 2)");
    assert_eq!(a("(a: 1)"), "(record a: 1)");
    assert_eq!(a("(a: 1, b: s.b)"), "(record a: 1 b: (. s b))");
    assert_eq!(a("[]"), "[]");
    assert_eq!(a("[1, 2, 3]"), "[1 2 3]");
    assert_eq!(a("[[1], []]"), "[[1] []]");
    assert_eq!(
        a("[i * i for i in 1..9]"),
        "(build (* i i) (i in (.. 1 9)))"
    );
    assert_eq!(
        a("[i for i in xs, j in 1..i where i != j]"),
        "(build i (i in xs) (j in (.. 1 i)) where (chain i != j))"
    );
    assert_eq!(a("{}"), "{}");
    assert_eq!(a("{\"a\": 1, \"b\": 2}"), "{\"a\": 1 \"b\": 2}");
    assert_eq!(a("{1 + 1: [2]}"), "{(+ 1 1): [2]}");
    // A value may share its name with a function.
    assert_eq!(
        sx("let time = 1.5 h\nanswer time(14, 30)"),
        "(let time 1.5[h])\n(answer (call time 14 30))"
    );
}

#[test]
fn quantities_and_units() {
    assert_eq!(a("3 km"), "3[km]");
    assert_eq!(a("90 km/h"), "90[km/h]");
    assert_eq!(a("9.81 m/s^2"), "9.81[m/s^2]");
    assert_eq!(a("5 USD"), "5[USD]");
    assert_eq!(a("2 kg*m/s^2"), "2[kg*m/s^2]");
    assert_eq!(a("1 m^-1"), "1[m^-1]");
    // `*` continues a unit only before a known spelling not followed by `(`.
    assert_eq!(a("2 m * 3 m"), "(* 2[m] 3[m])");
    assert_eq!(a("5 USD * min(a, b)"), "(* 5[USD] (call min a b))");
    assert_eq!(a("5 USD * min"), "5[USD*min]");
    assert_eq!(a("10 km / x"), "(/ 10[km] x)");
    assert_eq!(a("10 km/h / 2"), "(/ 10[km/h] 2)");
    assert_eq!(a("10 km/h"), "10[km/h]");
    // A spelling in a unit position is a unit; elsewhere it is a name.
    assert_eq!(a("m + s"), "(+ m s)");
    assert_eq!(a("x * 1 km"), "(* x 1[km])");
    assert_eq!(a("d in km/h"), "(in d km/h)");
}

#[test]
fn units_declared_by_the_program() {
    assert_eq!(
        sx("unit apple or apples\nunit dozen = 12 apples\nanswer 3 dozen + 5 apples in apples"),
        "(unit apple apples)\n(unit dozen = 12[apples])\n(answer (in (+ 3[dozen] 5[apples]) apples))"
    );
    // A spelling declared with `unit` is not bound by the rule for names.
    assert_eq!(
        sx("unit degX\nanswer 1 degX"),
        "(unit degX)\n(answer 1[degX])"
    );
}

#[test]
fn keyword_forms() {
    assert_eq!(a("if a then b else c"), "(if a b c)");
    assert_eq!(a("if a then b else c + 1"), "(if a b (+ c 1))");
    assert_eq!(
        a("find x in 1..9 where x > 3"),
        "(find (x in (.. 1 9)) (chain x > 3))"
    );
    assert_eq!(
        a("find x, y in 1..19 where x + y = 20 highest x * y"),
        "(find (x y in (.. 1 19)) (chain (+ x y) = 20) highest (* x y))"
    );
    assert_eq!(
        a("find x in 1..9, y in Pet where p lowest x"),
        "(find (x in (.. 1 9)) (y in Pet) p lowest x)"
    );
    assert_eq!(
        a("count c in \"abc\" where c = \"r\""),
        "(count (c in \"abc\") (chain c = \"r\"))"
    );
    assert_eq!(
        a("all n in 1..10: n > 0"),
        "(all (n in (.. 1 10)) (chain n > 0))"
    );
    assert_eq!(
        a("some n in -10..10: n = 0"),
        "(some (n in (.. (neg 10) 10)) (chain n = 0))"
    );
    assert_eq!(
        a("repeat s from 5 for round in 1..10: 2 * s - 3"),
        "(repeat s 5 for (round in (.. 1 10)) (- (* 2 s) 3))"
    );
    assert_eq!(
        a("repeat s from 1 until s > 100: s * 2"),
        "(repeat s 1 until (chain s > 100) (* s 2))"
    );
    assert_eq!(
        a("search s from (n: 1) until s.n = 21 lowest s.c: [s]"),
        "(search s (record n: 1) (chain (. s n) = 21) lowest (. s c) [s])"
    );
    assert_eq!(
        a("search s from 0 until s = 4: [s + 1]"),
        "(search s 0 (chain s = 4) [(+ s 1)])"
    );
    assert_eq!(
        a("solve 3 * x + 7 = 22 for x"),
        "(solve [(chain (+ (* 3 x) 7) = 22)] [x])"
    );
    assert_eq!(
        a("solve x^2 < 4 for x"),
        "(solve [(chain (^ x 2) < 4)] [x])"
    );
    assert_eq!(
        a("solve [x + y = 3, x - y = 1] for [x, y]"),
        "(solves [(chain (+ x y) = 3) (chain (- x y) = 1)] [x y])"
    );
    assert_eq!(a("solve [x = 1] for [x]"), "(solves [(chain x = 1)] [x])");
    assert_eq!(
        a("differentiate x * (10 - x) for x"),
        "(differentiate (* x (- 10 x)) x)"
    );
    assert_eq!(a("estimate sqrt(2)"), "(estimate (call sqrt 2))");
    assert_eq!(
        a("estimate sqrt(2) to 20 digits"),
        "(estimate (call sqrt 2) to 20)"
    );
    assert_eq!(
        a("estimate x^5 - x - 1 = 0 for x in -10..10"),
        "(estimate (- (- (^ x 5) x) 1) = 0 for x in (.. (neg 10) 10))"
    );
    assert_eq!(
        a("estimate sin(x) = 1 / 2 for x in 0..6 to 8 digits"),
        "(estimate (call sin x) = (/ 1 2) for x in (.. 0 6) to 8)"
    );
    // `digits` is an ordinary name elsewhere.
    assert_eq!(a("digits(12)"), "(call digits 12)");
}

#[test]
fn keyword_forms_inside_larger_expressions() {
    // grammar.md section 5: a form extends as far right as its production
    // allows.
    assert_eq!(
        a("2 * count x in xs where x > 0 + 1"),
        "(* 2 (count (x in xs) (chain x > (+ 0 1))))"
    );
    assert_eq!(a("differentiate f for x * 2"), "(* (differentiate f x) 2)");
    assert_eq!(a("(if a then 1 else 2) + 3"), "(+ (if a 1 2) 3)");
    assert_eq!(a("not all x in xs: p"), "(not (all (x in xs) p))");
    assert_eq!(a("-if a then 1 else 2"), "(neg (if a 1 2))");
    assert_eq!(a("1 + estimate x"), "(+ 1 (estimate x))");
}

#[test]
fn types() {
    let t = |ty: &str| {
        let s = sx(&format!("tool t(x: {ty}) gives Number"));
        s.strip_prefix("(tool t (x: ")
            .and_then(|s| s.strip_suffix(") Number)"))
            .unwrap_or(&s)
            .to_string()
    };
    assert_eq!(t("Number"), "Number");
    assert_eq!(t("List of Number"), "(List Number)");
    assert_eq!(t("Set of List of Text"), "(Set (List Text))");
    assert_eq!(t("Map of Text to Number"), "(Map Text Number)");
    assert_eq!(
        t("Map of List of Text to Number"),
        "(Map (List Text) Number)"
    );
    assert_eq!(t("Map of Map of A to B to C"), "(Map (Map A B) C)");
    assert_eq!(t("Quantity in km/h"), "(Quantity km/h)");
    assert_eq!(t("Quantity in EUR/USD"), "(Quantity EUR/USD)");
    assert_eq!(t("Money in USD"), "(Money USD)");
    assert_eq!(
        t("(a: Number, b: List of Text)"),
        "(record a: Number b: (List Text))"
    );
    assert_eq!(t("List of (a: Number)"), "(List (record a: Number))");
}

#[test]
fn host_entry_points() {
    let u = units();
    let sig = parse_tool_signature("price(item: Text) gives Number", &u).map(|s| sexp::tool(&s));
    assert_eq!(sig.as_deref(), Ok("(tool price (item: Text) Number)"));
    let sig =
        parse_tool_signature("lookup(q: Text) gives List of Text -- c", &u).map(|s| sexp::tool(&s));
    assert_eq!(sig.as_deref(), Ok("(tool lookup (q: Text) (List Text))"));
    let body = parse_unit_body("dozen = 12 apples", &u).map(|b| sexp::unit_decl(&b));
    assert_eq!(body.as_deref(), Ok("(unit dozen = 12[apples])"));
    let body = parse_unit_body("apple or apples", &u).map(|b| sexp::unit_decl(&b));
    assert_eq!(body.as_deref(), Ok("(unit apple apples)"));
    let text = "price(item: Text) gives Number x";
    let e = parse_tool_signature(text, &u).map_err(|d| d.render(text));
    assert_eq!(
        e.err().as_deref(),
        Some("error at line 1, column 32\n  expected the end of the statement, found x")
    );
    let text = "dozen = 12 apples apples";
    let e = parse_unit_body(text, &u).map_err(|d| d.render(text));
    assert_eq!(
        e.err().as_deref(),
        Some("error at line 1, column 19\n  expected the end of the statement, found apples")
    );
    // The host's units are not changed.
    assert!(!u.is_known("dozen"));
    let text = "tool price(item: Text) gives Number";
    assert!(parse_tool_signature(text, &u).is_err());
}

#[test]
fn ambiguity_rows() {
    // grammar.md section 5, row by row.
    // Where a statement ends.
    assert_eq!(sx("answer x check y"), "(answer x)\n(check y)");
    // `f (x)`: a name followed by `(` is always a call.
    assert_eq!(a("f (x)"), "(call f x)");
    // `=` names after `let NAME`, unit spellings, `with NAME`, a define body.
    assert_eq!(sx("let a = b = c"), "(let a (chain b = c))");
    assert_eq!(a("f with x = y = 2"), "(chain (with f x y) = 2)");
    // `in` as binder against unit conversion.
    assert_eq!(
        a("all x in xs: x in km = 1 km"),
        "(all (x in xs) (chain (in x km) = 1[km]))"
    );
    // `contains` with exactly two operands.
    assert_eq!(a("a + 1 contains b * 2"), "(contains (+ a 1) (* b 2))");
    // `to` after `Map of type` and before `N digits`.
    assert_eq!(a("estimate x to 3 digits"), "(estimate x to 3)");
    // `or` in `type` and `unit` against logic.
    assert_eq!(
        sx("type T is a or b answer a or b"),
        "(type T a b)\n(answer (or a b))"
    );
    // `:` in records, maps, parameters, after binders and in clauses.
    assert_eq!(
        a("all x in [(a: {1: 2})]: x.a = {1: 2}"),
        "(all (x in [(record a: {1: 2})]) (chain (. x a) = {1: 2}))"
    );
    // `(` as record against brackets.
    assert_eq!(a("(a)"), "a");
    assert_eq!(a("(a: b)"), "(record a: b)");
    // `,` after a binder domain starts another group.
    assert_eq!(
        a("count x in 1..3, y, z in Pet where x = y"),
        "(count (x in (.. 1 3)) (y z in Pet) (chain x = y))"
    );
    // A name directly after a number is always a unit.
    assert_eq!(a("1 min"), "1[min]");
    // `1..10` against decimals.
    assert_eq!(a("1..10"), "(.. 1 10)");
    assert_eq!(a("1.5..2.5"), "(.. 1.5 2.5)");
    // `a-- b` is a comment; `a--b` is a slip.
    assert_eq!(a("a-- b"), "a");
    assert_eq!(kind("answer a--b"), "slip");
    assert_eq!(a("a - -b"), "(- a (neg b))");
}

#[test]
fn the_phrase_table_is_in_the_order_of_its_enum() {
    use super::super::super::diag::{EXPECTATIONS, Expectation};
    for (at, (e, phrase)) in EXPECTATIONS.iter().enumerate() {
        assert_eq!(*e as usize, at);
        assert_eq!(e.phrase(), *phrase);
    }
    assert_eq!(Expectation::Either.filled(&[",", ")"]), ", or )");
}

#[test]
fn parse_works_on_its_own_copy_of_the_units() {
    let u = units();
    let source = "unit foo\nanswer 2 foo";
    assert!(super::super::parse(source, &u).is_ok());
    assert!(!u.is_known("foo"));
    // A spelling is known from the next statement on.
    assert_eq!(super::kind("unit foo = 2 foo"), "unknown_unit");
}

#[test]
fn find_and_count_without_where() {
    assert_eq!(a("count x in xs"), "(count (x in xs))");
    assert_eq!(
        a("find x in 1..9 lowest x"),
        "(find (x in (.. 1 9)) lowest x)"
    );
    assert_eq!(a("find x in xs where true"), "(find (x in xs) true)");
    assert_eq!(a("count x in xs = 3"), "(chain (count (x in xs)) = 3)");
    // A comma starts another binder group only before names and `in`.
    assert_eq!(a("[count x in xs, 2]"), "[(count (x in xs)) 2]");
    assert_eq!(
        a("[count x in xs, y in ys]"),
        "[(count (x in xs) (y in ys))]"
    );
    assert_eq!(a("f(count x in xs, y)"), "(call f (count (x in xs)) y)");
    assert_eq!(a("[(count x in xs), 2]"), "[(count (x in xs)) 2]");
    // Errors as before: a value after the binders, a `:` in place of `where`,
    // and `all` and `some` still need their `:`.
    assert_eq!(kind("answer count x in xs y"), "side_by_side");
    assert_eq!(kind("answer count x in xs, 3 where x > 1"), "expected");
    assert_eq!(kind("answer all x in xs"), "expected");
    assert_eq!(kind("answer some x in xs"), "expected");
}

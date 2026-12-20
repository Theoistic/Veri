//! Each reading error of output.md section 5 that the parser reports, as
//! text against the exact rendered error.

use super::{err, kind};

/// The rendered error, built from its lines.
fn e(line: u32, column: u32, message: &str, hint: Option<&str>) -> String {
    let mut s = format!("error at line {line}, column {column}\n  {message}");
    if let Some(h) = hint {
        s.push_str("\n  ");
        s.push_str(h);
    }
    s
}

#[test]
fn expected() {
    assert_eq!(err("let = 3"), e(1, 5, "expected a name, found =", None));
    assert_eq!(err("let x 3"), e(1, 7, "expected =, found 3", None));
    assert_eq!(
        err("answer if a else b"),
        e(1, 13, "expected then, found else", None)
    );
    assert_eq!(
        err("answer if a then b"),
        e(1, 19, "expected else, found the end of the program", None)
    );
    assert_eq!(
        err("answer where"),
        e(1, 8, "expected an expression, found where", None)
    );
    assert_eq!(
        err("check"),
        e(
            1,
            6,
            "expected an expression, found the end of the program",
            None
        )
    );
    assert_eq!(
        err("check\nanswer 1"),
        e(2, 1, "expected an expression, found answer", None)
    );
    assert_eq!(
        err("answer a = not b"),
        e(
            1,
            12,
            "expected an expression, found not",
            Some("put brackets around it: (not b)")
        )
    );
    assert_eq!(
        err("answer a + Pet"),
        e(1, 12, "expected an expression, found Pet", None)
    );
    assert_eq!(err("answer (1, 2)"), e(1, 10, "expected ), found ,", None));
    assert_eq!(
        err("answer [1 :]"),
        e(1, 11, "expected , or ], found :", None)
    );
    assert_eq!(
        err("answer {1 2}"),
        e(
            1,
            11,
            "two values side by side: 1 2",
            Some("add an operator, or brackets for a call")
        )
    );
    assert_eq!(err("answer {1}"), e(1, 10, "expected :, found }", None));
    assert_eq!(
        err("answer f(1 :)"),
        e(1, 12, "expected , or ), found :", None)
    );
    assert_eq!(
        err("answer s.(x)"),
        e(1, 10, "expected a name, found (", None)
    );
    assert_eq!(
        err("answer f with 1 = 2"),
        e(1, 15, "expected a name, found 1", None)
    );
    assert_eq!(
        err("answer f with x 2"),
        e(1, 17, "expected =, found 2", None)
    );
    assert_eq!(
        err("answer find x 1..2 where x"),
        e(1, 15, "expected in, found 1", None)
    );
    assert_eq!(
        err("answer find x in xs x > 1"),
        e(
            1,
            21,
            "two values side by side: xs x",
            Some("add an operator, or brackets for a call")
        )
    );
    assert_eq!(
        err("answer find x in xs: x"),
        e(1, 20, "expected where, found :", None)
    );
    assert_eq!(
        err("answer all x in xs where x"),
        e(1, 20, "expected :, found where", None)
    );
    assert_eq!(
        err("answer repeat s from 1: s"),
        e(1, 23, "expected for or until, found :", None)
    );
    assert_eq!(
        err("answer repeat s 1 until s: s"),
        e(1, 17, "expected from, found 1", None)
    );
    assert_eq!(
        err("answer search s from 1: s"),
        e(1, 23, "expected until, found :", None)
    );
    assert_eq!(
        err("answer solve x for x"),
        e(1, 16, "expected a comparison, found for", None)
    );
    assert_eq!(
        err("answer solve x != 1 for x"),
        e(1, 16, "expected a comparison, found !=", None)
    );
    assert_eq!(
        err("answer solve x = 1"),
        e(1, 19, "expected for, found the end of the program", None)
    );
    assert_eq!(
        err("answer solve [x = 1] for x"),
        e(1, 26, "expected [, found x", None)
    );
    assert_eq!(
        err("answer differentiate f x"),
        e(
            1,
            24,
            "two values side by side: f x",
            Some("add an operator, or brackets for a call")
        )
    );
    assert_eq!(
        err("define f() gives Number x"),
        e(1, 25, "expected = or when, found x", None)
    );
    assert_eq!(
        err("define f gives Number = 1"),
        e(1, 10, "expected (, found gives", None)
    );
    assert_eq!(
        err("define f(x Number) gives Number = 1"),
        e(1, 12, "expected :, found Number", None)
    );
    assert_eq!(
        err("define f(x: Number y: Number) gives Number = 1"),
        e(1, 20, "expected , or ), found y", None)
    );
    assert_eq!(
        err("define f() Number = 1"),
        e(1, 12, "expected gives, found Number", None)
    );
    assert_eq!(
        err("define f() gives = 1"),
        e(1, 18, "expected a type, found =", None)
    );
    assert_eq!(
        err("define f(x: Number) gives Number when x 1: 1"),
        e(1, 41, "expected is, found 1", None)
    );
    assert_eq!(
        err("define f(x: Number) gives Number when x is y + 1: 1"),
        e(1, 46, "expected :, found +", None)
    );
    assert_eq!(
        err("define f(x: Number) gives Number when x is (1): 1"),
        e(1, 44, "expected a pattern, found (", None)
    );
    assert_eq!(
        err("define f(x: Number) gives Number when x is - y: 1"),
        e(1, 46, "expected a number, found y", None)
    );
    assert_eq!(
        err("type pet is a"),
        e(1, 6, "expected a type name, found pet", None)
    );
    assert_eq!(err("type Pet a"), e(1, 10, "expected is, found a", None));
    assert_eq!(
        err("tool t(x: Map Text) gives Number"),
        e(1, 15, "expected of, found Text", None)
    );
    assert_eq!(
        err("tool t(x: Map of Text Number) gives Number"),
        e(1, 23, "expected to, found Number", None)
    );
    assert_eq!(
        err("tool t(x: Quantity) gives Number"),
        e(1, 19, "expected in, found )", None)
    );
    assert_eq!(
        err("tool t(x: (Number)) gives Number"),
        e(1, 12, "expected a name, found Number", None)
    );
    assert_eq!(err("unit = 3 m"), e(1, 6, "expected a unit, found =", None));
    assert_eq!(
        err("unit x = m"),
        e(1, 10, "expected a number, found m", None)
    );
    assert_eq!(
        err("unit x = 3"),
        e(1, 11, "expected a unit, found the end of the program", None)
    );
    assert_eq!(
        err("answer 1..2..3"),
        e(1, 12, "expected the end of the statement, found ..", None)
    );
    assert_eq!(
        err("answer d in km * 2"),
        e(1, 16, "expected the end of the statement, found *", None)
    );
    assert_eq!(
        err("answer f with x = 1 .. 2"),
        e(1, 21, "expected the end of the statement, found ..", None)
    );
    assert_eq!(
        err("answer x is 3"),
        e(1, 10, "expected the end of the statement, found is", None)
    );
    assert_eq!(
        err("answer count x in xs where x lowest x"),
        e(
            1,
            30,
            "expected the end of the statement, found lowest",
            None
        )
    );
    assert_eq!(
        err("answer 1 )"),
        e(1, 10, "expected the end of the statement, found )", None)
    );
}

#[test]
fn whole_numbers() {
    // grammar.md section 2.5: PLAIN_NUMBER in a unit exponent and in
    // `to N digits`.
    assert_eq!(
        err("answer 3 m^2.5"),
        e(1, 12, "expected a whole number, found 2.5", None)
    );
    assert_eq!(
        err("answer 3 m^1_0"),
        e(1, 12, "expected a whole number, found 1_0", None)
    );
    assert_eq!(
        err("answer 3 m^x"),
        e(1, 12, "expected a whole number, found x", None)
    );
    assert_eq!(
        err("answer 3 m^-"),
        e(
            1,
            13,
            "expected a whole number, found the end of the program",
            None
        )
    );
    assert_eq!(
        err("answer 3 m^2e1"),
        e(1, 12, "expected a whole number, found 2e1", None)
    );
    assert_eq!(
        err("answer estimate sqrt(2) to 2.5 digits"),
        e(1, 28, "expected a whole number, found 2.5", None)
    );
    assert_eq!(
        err("answer estimate sqrt(2) to 5% digits"),
        e(1, 28, "expected a whole number, found 5%", None)
    );
    assert_eq!(
        err("answer estimate sqrt(2) to n digits"),
        e(1, 28, "expected a whole number, found n", None)
    );
    assert_eq!(
        err("answer estimate sqrt(2) to 5 digit"),
        e(1, 30, "expected digits, found digit", None)
    );
    assert_eq!(
        err("answer estimate sqrt(2) to 5"),
        e(1, 29, "expected digits, found the end of the program", None)
    );
}

#[test]
fn prove_needs_all() {
    let hint = Some("use check for a claim about given values");
    assert_eq!(err("prove x > 0"), e(1, 7, "expected all, found x", hint));
    assert_eq!(
        err("prove some n in Nat: n = 1"),
        e(1, 7, "expected all, found some", hint)
    );
    assert_eq!(
        err("prove (all n in Nat: n >= 0)"),
        e(1, 7, "expected all, found (", hint)
    );
    assert_eq!(
        err("prove"),
        e(1, 6, "expected all, found the end of the program", hint)
    );
}

#[test]
fn estimate_needs_for() {
    assert_eq!(
        err("answer estimate x = 1"),
        e(1, 22, "expected for, found the end of the program", None)
    );
    assert_eq!(
        err("answer estimate x = 1 to 3 digits"),
        e(1, 23, "expected for, found to", None)
    );
    assert_eq!(
        err("answer estimate x = 1 for x"),
        e(1, 28, "expected in, found the end of the program", None)
    );
}

#[test]
fn unclosed_bracket() {
    assert_eq!(
        err("answer (1 + 2"),
        e(1, 8, "( opened here is never closed", None)
    );
    assert_eq!(
        err("answer (1 +"),
        e(1, 8, "( opened here is never closed", None)
    );
    assert_eq!(
        err("answer f(1, 2"),
        e(1, 9, "( opened here is never closed", None)
    );
    assert_eq!(
        err("answer [1, 2\nlet x = 1"),
        e(1, 8, "[ opened here is never closed", None)
    );
    assert_eq!(
        err("answer {1: 2"),
        e(1, 8, "{ opened here is never closed", None)
    );
    assert_eq!(
        err("answer [(1"),
        e(1, 9, "( opened here is never closed", None)
    );
    assert_eq!(
        err("answer [i for i in xs"),
        e(1, 8, "[ opened here is never closed", None)
    );
    assert_eq!(
        err("define f(x: Number"),
        e(1, 9, "( opened here is never closed", None)
    );
    assert_eq!(
        err("answer solve [x = 1"),
        e(1, 14, "[ opened here is never closed", None)
    );
}

#[test]
fn missing_statement_keyword() {
    let m = "a statement must start with a keyword";
    assert_eq!(err("x = 1"), e(1, 1, m, Some("did you mean: let x = 1")));
    assert_eq!(err("1 + 2"), e(1, 1, m, Some("did you mean: answer 1 + 2")));
    assert_eq!(
        err("let x = f(1)\ny = x + 1  -- c"),
        e(2, 1, m, Some("did you mean: let y = x + 1"))
    );
    assert_eq!(
        err("let x = f(1)\nx + 1"),
        e(2, 1, m, Some("did you mean: answer x + 1"))
    );
    assert_eq!(err("answer f(1)\nx + 1"), e(2, 1, m, None));
    assert_eq!(
        err("answer f(1)\nx = 1"),
        e(2, 1, m, Some("did you mean: let x = 1"))
    );
    assert_eq!(err("then"), e(1, 1, m, None));
    assert_eq!(err("let x = f(1)\n  Pet"), e(2, 3, m, None));
    assert_eq!(
        err("let x = f(1)\n(x)"),
        e(2, 1, m, Some("did you mean: answer (x)"))
    );
}

#[test]
fn a_number_and_a_name_on_the_next_line() {
    // Line breaks have no meaning (grammar.md section 1), so a name after a
    // number is a unit even on the next line; but when that reading fails at
    // the name and the line before is a whole statement, the keyword is
    // missing.
    let m = "a statement must start with a keyword";
    assert_eq!(
        err("let x = 1\ny = 2"),
        e(2, 1, m, Some("did you mean: let y = 2"))
    );
    assert_eq!(
        err("let x = 1\nreturn x"),
        e(2, 1, m, Some("did you mean: answer x"))
    );
    assert_eq!(
        err("let x = 1\nprint(\"hi\")"),
        e(2, 1, m, Some("did you mean: answer \"hi\""))
    );
    assert_eq!(
        err("let x = 2\nassert x > 1"),
        e(2, 1, m, Some("did you mean: check x > 1"))
    );
    let def = "a function is written: define f(x: Number) gives Number = …";
    assert_eq!(
        err("let x = 1\ndef f(x):\n  return x"),
        e(2, 1, m, Some(def))
    );
    // An answer already given: no second one is suggested.
    assert_eq!(err("answer 1\nreturn 2"), e(2, 1, m, None));
    // A suggestion that would not parse is left out.
    assert_eq!(err("let x = 1\ny = 2 +"), e(2, 1, m, None));
    // Not at the start of a line, or the line before is not whole: as before.
    assert_eq!(
        err("let x = 1 y = 2"),
        e(1, 11, "unknown unit: y", Some("to multiply write: 1 * y"))
    );
    assert_eq!(
        err("let x = 1 +\n2 y"),
        e(2, 3, "unknown unit: y", Some("to multiply write: 2 * y"))
    );
    // A valid unit on the next line still continues the number.
    assert_eq!(err("let x = 1\n  km\nanswer x"), "(no error)");
}

#[test]
fn line_one_suggestions_that_parse() {
    let m = "a statement must start with a keyword";
    assert_eq!(err("return 3"), e(1, 1, m, Some("did you mean: answer 3")));
    assert_eq!(
        err("def f(x):"),
        e(
            1,
            1,
            m,
            Some("a function is written: define f(x: Number) gives Number = …")
        )
    );
    assert_eq!(
        err("assert 1 < 2"),
        e(1, 1, m, Some("did you mean: check 1 < 2"))
    );
    assert_eq!(err("print(1, 2)"), e(1, 1, m, None));
    assert_eq!(err("x = 1 +"), e(1, 1, m, None));
}

#[test]
fn after_a_statement_with_no_value() {
    assert_eq!(
        err("type Pet is a b"),
        e(1, 15, "expected the end of the statement, found b", None)
    );
    assert_eq!(
        err("symbol a b"),
        e(1, 10, "expected the end of the statement, found b", None)
    );
    assert_eq!(
        err("tool t() gives Number x"),
        e(1, 23, "expected the end of the statement, found x", None)
    );
}

#[test]
fn side_by_side() {
    let h = Some("add an operator, or brackets for a call");
    assert_eq!(
        err("answer x y"),
        e(1, 10, "two values side by side: x y", h)
    );
    assert_eq!(
        err("answer f(x) 3"),
        e(1, 13, "two values side by side: f(x) 3", h)
    );
    assert_eq!(
        err("answer 15% x"),
        e(1, 12, "two values side by side: 15% x", h)
    );
    assert_eq!(
        err("answer 2 sqrt(x)"),
        e(1, 10, "two values side by side: 2 sqrt(x)", h)
    );
    assert_eq!(
        err("answer (a) (b + 1)"),
        e(1, 12, "two values side by side: a b + 1", h)
    );
    assert_eq!(
        err("answer [1 2]"),
        e(1, 11, "two values side by side: 1 2", h)
    );
    assert_eq!(
        err("answer a + b \"t\""),
        e(1, 14, "two values side by side: b \"t\"", h)
    );
    assert_eq!(
        err("answer 3 km x"),
        e(1, 13, "two values side by side: 3 km x", h)
    );
    assert_eq!(
        err("answer x [1]"),
        e(
            1,
            10,
            "two values side by side: x [1]",
            Some("write get(x, 1); positions count from 1")
        )
    );
    assert_eq!(
        err("answer if a then b else c d"),
        e(1, 27, "two values side by side: if a then b else c d", h)
    );
}

#[test]
fn chain_not_allowed() {
    let h = Some("join two comparisons with and");
    assert_eq!(
        err("check a != b != c"),
        e(1, 14, "!= cannot be chained", h)
    );
    assert_eq!(
        err("check xs contains x contains y"),
        e(1, 21, "contains cannot be chained", h)
    );
    assert_eq!(err("check a < b != c"), e(1, 13, "!= cannot be chained", h));
    assert_eq!(err("check a != b < c"), e(1, 14, "!= cannot be chained", h));
    assert_eq!(
        err("check a contains b = c"),
        e(1, 20, "contains cannot be chained", h)
    );
    assert_eq!(
        err("check a = b contains c"),
        e(1, 13, "contains cannot be chained", h)
    );
}

#[test]
fn not_a_unit() {
    let m = |found: &str| format!("in must be followed by a unit, found {found}");
    assert_eq!(
        err("answer x in xs"),
        e(
            1,
            13,
            &m("xs"),
            Some("to test membership write: xs contains x")
        )
    );
    assert_eq!(
        err("answer x in set"),
        e(
            1,
            13,
            &m("set"),
            Some("to test membership write: set contains x")
        )
    );
    assert_eq!(
        err("answer x + 1 in [1, 2]"),
        e(
            1,
            17,
            &m("["),
            Some("to test membership write: [1, 2] contains x + 1")
        )
    );
    assert_eq!(
        err("answer x in 1..10"),
        e(
            1,
            13,
            &m("1"),
            Some("to test membership write: 1..10 contains x")
        )
    );
    assert_eq!(
        err("answer 5 in"),
        e(
            1,
            12,
            &m("the end of the program"),
            Some("for inches write: 5 inch")
        )
    );
    assert_eq!(
        err("answer 5 in\ncheck true"),
        e(2, 1, &m("check"), Some("for inches write: 5 inch"))
    );
    assert_eq!(
        err("answer 5 in xs"),
        e(
            1,
            13,
            &m("xs"),
            Some("to test membership write: xs contains 5")
        )
    );
    assert_eq!(
        err("answer m in offset(1)"),
        e(
            1,
            13,
            &m("offset"),
            Some("to change the offset write: at_offset(m, offset(1))")
        )
    );
    assert_eq!(
        err("answer 5 in offset(1, 30)"),
        e(
            1,
            13,
            &m("offset"),
            Some("to change the offset write: at_offset(5, offset(1, 30))")
        )
    );
    assert_eq!(
        err("answer x in min(a)"),
        e(
            1,
            13,
            &m("min"),
            Some("to test membership write: min(a) contains x")
        )
    );
    assert_eq!(
        err("answer x in"),
        e(1, 12, &m("the end of the program"), None)
    );
    assert_eq!(err("answer x in )"), e(1, 13, &m(")"), None));
    // Edit distance is not used after `in`.
    assert_eq!(
        err("answer d in kmm"),
        e(
            1,
            13,
            &m("kmm"),
            Some("to test membership write: kmm contains d")
        )
    );
    // In a type there is no value to name.
    assert_eq!(
        err("tool t(x: Quantity in xs) gives Number"),
        e(1, 23, &m("xs"), None)
    );
    assert_eq!(
        err("tool t(x: Money in 5) gives Number"),
        e(1, 20, &m("5"), None)
    );
}

#[test]
fn unknown_unit() {
    let m = |u: &str| format!("unknown unit: {u}");
    assert_eq!(
        err("answer 3 Km"),
        e(1, 10, &m("Km"), Some("did you mean: km"))
    );
    assert_eq!(
        err("answer 3 KM"),
        e(1, 10, &m("KM"), Some("did you mean: km"))
    );
    assert_eq!(
        err("answer 3 x"),
        e(1, 10, &m("x"), Some("to multiply write: 3 * x"))
    );
    assert_eq!(
        err("answer 2 e"),
        e(1, 10, &m("e"), Some("to multiply write: 2 * e"))
    );
    assert_eq!(
        err("answer 2.5 ab"),
        e(1, 12, &m("ab"), Some("to multiply write: 2.5 * ab"))
    );
    assert_eq!(
        err("answer 3 kgg"),
        e(1, 10, &m("kgg"), Some("did you mean: kg"))
    );
    assert_eq!(
        err("answer 3 kmh"),
        e(1, 10, &m("kmh"), Some("did you mean: km"))
    );
    assert_eq!(
        err("answer 3 Pet"),
        e(1, 10, &m("Pet"), Some("to multiply write: 3 * Pet"))
    );
    assert_eq!(
        err("answer 3 gallon"),
        e(
            1,
            10,
            &m("gallon"),
            Some("say which: us_gallon or imperial_gallon")
        )
    );
    assert_eq!(
        err("answer 3 l"),
        e(1, 10, &m("l"), Some("use L for litre"))
    );
    assert_eq!(
        err("answer d in Km"),
        e(1, 13, &m("Km"), Some("did you mean: km"))
    );
    assert_eq!(
        err("answer d in gallons"),
        e(
            1,
            13,
            &m("gallons"),
            Some("say which: us_gallon or imperial_gallon")
        )
    );
    // An unknown spelling after `/` does not continue the unit.
    assert_eq!(kind("answer 3 km/hh"), "ok");
    // A type name is not a value.
    assert_eq!(
        err("answer 3 km/Hh"),
        e(1, 13, "expected an expression, found Hh", None)
    );
    assert_eq!(
        err("unit x = 2 foo"),
        e(1, 12, &m("foo"), Some("to multiply write: 2 * foo"))
    );
    assert_eq!(
        err("unit dozen = 12 dozen"),
        e(1, 17, &m("dozen"), Some("to multiply write: 12 * dozen"))
    );
    assert_eq!(
        err("tool t(x: Quantity in Km) gives Number"),
        e(1, 23, &m("Km"), Some("did you mean: km"))
    );
}

#[test]
fn reserved_name() {
    let h = Some("choose another name");
    assert_eq!(err("let pi = 3"), e(1, 5, "pi is a reserved word", h));
    assert_eq!(err("let in = 3"), e(1, 5, "in is a reserved word", h));
    assert_eq!(err("symbol a, if"), e(1, 11, "if is a reserved word", h));
    assert_eq!(err("answer s.in"), e(1, 10, "in is a reserved word", h));
    assert_eq!(
        err("answer f with true = 1"),
        e(1, 15, "true is a reserved word", h)
    );
    assert_eq!(
        err("define f(for: Number) gives Number = 1"),
        e(1, 10, "for is a reserved word", h)
    );
    assert_eq!(err("unit to"), e(1, 6, "to is a reserved word", h));
    assert_eq!(
        err("answer all where in xs: 1"),
        e(1, 12, "where is a reserved word", h)
    );
}

#[test]
fn bad_name() {
    let m = |n: &str| format!("names are lower case with underscores: {n}");
    assert_eq!(
        err("let myVar = 1"),
        e(1, 5, &m("myVar"), Some("did you mean: my_var"))
    );
    assert_eq!(err("let X = 1"), e(1, 5, &m("X"), Some("did you mean: x")));
    assert_eq!(
        err("define F() gives Number = 1"),
        e(1, 8, &m("F"), Some("did you mean: f"))
    );
    assert_eq!(
        err("symbol a, bC"),
        e(1, 11, &m("bC"), Some("did you mean: b_c"))
    );
    assert_eq!(
        err("type T is a or Bb"),
        e(1, 16, &m("Bb"), Some("did you mean: bb"))
    );
    assert_eq!(
        err("tool getIt() gives Number"),
        e(1, 6, &m("getIt"), Some("did you mean: get_it"))
    );
    assert_eq!(
        err("answer find aB in 1..2 where true"),
        e(1, 13, &m("aB"), Some("did you mean: a_b"))
    );
    assert_eq!(
        err("answer solve x = 1 for X"),
        e(1, 24, &m("X"), Some("did you mean: x"))
    );
    assert_eq!(
        err("answer repeat sT from 1 until true: 1"),
        e(1, 15, &m("sT"), Some("did you mean: s_t"))
    );
    // Names that are only referred to may have capitals: units such as degC.
    assert_eq!(kind("answer degC"), "ok");
}

#[test]
fn is_in_slip() {
    let h = Some("write: xs contains x");
    assert_eq!(
        err("check x is in xs"),
        e(1, 9, "is in is not part of the language", h)
    );
    assert_eq!(
        err("answer find x in ys where x is in xs"),
        e(1, 29, "is in is not part of the language", h)
    );
    assert_eq!(
        err("check (x is in xs)"),
        e(1, 10, "is in is not part of the language", h)
    );
}

#[test]
fn lexer_errors_come_through() {
    assert_eq!(kind("answer 1 == 1"), "slip");
    assert_eq!(kind("answer \"a"), "unclosed_text");
    assert_eq!(kind("answer 1.2.3"), "bad_number");
    assert_eq!(kind("answer @"), "unexpected_character");
}

/// The hints of `parser/hints.rs`, for the forms of other languages.
#[test]
fn forms_of_other_languages() {
    let cases: &[(&str, &str)] = &[
        // Indexing.
        (
            "let m = 1\nanswer m[\"a\"]",
            "two values side by side: m [\"a\"]\n  write get(m, \"a\"); positions count from 1",
        ),
        (
            "answer g[r][c]",
            "two values side by side: g [r]\n  write get(g, r); positions count from 1",
        ),
        // `if` in place of `where`.
        (
            "answer [x for x in 1..10 if x > 3]",
            "two values side by side: 10 if\n  use where",
        ),
        (
            "answer count c in \"abc\" if c = \"a\"",
            "two values side by side: \"abc\" if\n  use where",
        ),
        (
            "answer sum(i for i in 1..3)",
            "expected , or ), found for\n  put the list in brackets: sum([i for i in 1..3])",
        ),
        // Capitals.
        (
            "answer True",
            "expected an expression, found True\n  write true",
        ),
        (
            "answer true AND false",
            "expected the end of the statement, found AND\n  use and",
        ),
        (
            "answer NOT true",
            "expected an expression, found NOT\n  use not",
        ),
        (
            "Answer 1",
            "a statement must start with a keyword\n  did you mean: answer 1",
        ),
        (
            "LET x = 1",
            "a statement must start with a keyword\n  did you mean: let x = 1",
        ),
        // Other languages.
        (
            "answer if c then 1 elif d then 2 else 3",
            "elif is not part of the language\n  write: else if",
        ),
        (
            "answer 15% of 200",
            "expected the end of the statement, found of\n  write 15% * 200",
        ),
        (
            "answer mod(7, 2)",
            "expected an expression, found mod\n  mod is an operator: a mod b",
        ),
        // A unit after a name.
        (
            "answer start + i days",
            "two values side by side: i days\n  to give a unit to a value write: i * 1 day",
        ),
        (
            "answer (5) km",
            "two values side by side: 5 km\n  to give a unit to a value write: 5 * 1 km",
        ),
        // Reserved words as names.
        (
            "answer (count: 3)",
            "count is a reserved word\n  choose another name",
        ),
        // A range on `solve`.
        (
            "answer solve x^2 = 4 for x in 1..10",
            "in must be followed by a unit, found 1\n  solve takes no range; use find for whole numbers or estimate for a numerical root",
        ),
    ];
    for (source, expected) in cases {
        let got = err(source);
        let (_, rest) = got.split_once("\n  ").unwrap_or(("", &got));
        assert_eq!(rest, *expected, "{source:?}");
    }
    // An `if` outside a binder keeps the plain hint.
    assert!(err("answer x if c").ends_with("add an operator, or brackets for a call"));
}

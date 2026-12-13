use super::*;
use verilang_core::budget::Limits;
use verilang_core::testkit::{Rng, property};

fn ok(text: &str) -> Setup {
    match parse_setup(text) {
        Ok(s) => s,
        Err(e) => panic!("{text:?}: {e}"),
    }
}

fn err(text: &str) -> String {
    match parse_setup(text) {
        Ok(s) => panic!("{text:?} should fail, gave {s:?}"),
        Err(e) => e.to_string(),
    }
}

const CHAIN: &str = "tool price(item: Text) gives Number
  \"bolt\" -> 2.5
  \"nut\" -> 0.25
  \"washer\" -> 0.5
tool stock(item: Text) gives Number
  \"bolt\" -> 100
  \"nut\" -> 450
  \"washer\" -> 100
";

#[test]
fn the_example_of_output_md() {
    let s = ok(CHAIN);
    assert_eq!(s.limits, LimitSettings::default());
    assert!(!s.without_math);
    assert_eq!(s.tools.len(), 2);
    let price = &s.tools[0];
    assert_eq!(price.line, 1);
    assert_eq!(price.name, "price");
    assert_eq!(price.params, 1);
    assert_eq!(price.signature, "price(item: Text) gives Number");
    assert_eq!(
        price.results,
        vec![
            CannedResult {
                line: 2,
                arguments: vec!["\"bolt\"".into()],
                result: "2.5".into()
            },
            CannedResult {
                line: 3,
                arguments: vec!["\"nut\"".into()],
                result: "0.25".into()
            },
            CannedResult {
                line: 4,
                arguments: vec!["\"washer\"".into()],
                result: "0.5".into()
            },
        ]
    );
    assert_eq!(s.tools[1].name, "stock");
    assert_eq!(s.tools[1].line, 5);
    assert_eq!(s.tools[1].results[2].line, 8);
}

#[test]
fn crlf_and_blank_lines_and_bom() {
    let crlf = CHAIN.replace('\n', "\r\n");
    assert_eq!(ok(&crlf), ok(CHAIN));
    let spaced = format!(
        "\u{feff}\n\n{}\n   \n",
        CHAIN.replace("  \"nut\"", "\n  \"nut\"")
    );
    let s = ok(&spaced);
    assert_eq!(s.tools[0].line, 3);
    assert_eq!(s.tools[0].results.len(), 3);
    assert_eq!(s.tools[0].results[1].line, 6);
    assert_eq!(ok(""), Setup::default());
    assert_eq!(ok("\n\r\n  \n"), Setup::default());
}

#[test]
fn limit_lines() {
    let s = ok("steps 5000\nmemory 8\ntool-calls 2\ndepth 10\ndigits 12\n");
    let l = s.limits.apply(Limits::DEFAULT);
    assert_eq!(l.steps, 5000);
    assert_eq!(l.memory_bytes, 8 * 1024 * 1024);
    assert_eq!(l.tool_calls, 2);
    assert_eq!(l.depth, 10);
    assert_eq!(l.number_digits, 12);
    // Only what the file sets changes.
    assert_eq!(
        ok("depth 3").limits.apply(Limits::DEFAULT),
        Limits {
            depth: 3,
            ..Limits::DEFAULT
        }
    );
    assert_eq!(ok("steps\t  7  ").limits.steps, Some(7));
}

#[test]
fn without_math() {
    assert!(ok("without math\n").without_math);
    assert!(ok("without   math").without_math);
}

#[test]
fn unit_lines() {
    let s = ok(
        "unit apple or apples\nunit dozen = 12 apples\ntool basket(n: Number) gives Quantity in apples\n  1 -> 12 apples\n",
    );
    assert_eq!(
        s.units,
        vec![
            SetupLine {
                line: 1,
                text: "apple or apples".into()
            },
            SetupLine {
                line: 2,
                text: "dozen = 12 apples".into()
            },
        ]
    );
    assert_eq!(s.tools[0].results[0].result, "12 apples");
}

#[test]
fn tool_forms() {
    // No canned lines.
    let s = ok("tool lookup(query: Text) gives List of Text\n");
    assert!(s.tools[0].results.is_empty());
    // Two parameters, a list result, a record result.
    let s = ok("tool rate(a: Text, b: Text) gives Number\n  \"EUR\", \"USD\" -> 1.08\n");
    assert_eq!(s.tools[0].results[0].arguments, vec!["\"EUR\"", "\"USD\""]);
    let s = ok("tool lookup(q: Text) gives List of Text\n  \"a, b\" -> [\"x\", \"y -> z\"]\n");
    assert_eq!(s.tools[0].results[0].arguments, vec!["\"a, b\""]);
    assert_eq!(s.tools[0].results[0].result, "[\"x\", \"y -> z\"]");
    let s = ok("tool f(a: List of Number, b: Text) gives Number\n  [1, 2], \"\\\" -> ,\" -> 3\n");
    assert_eq!(
        s.tools[0].results[0].arguments,
        vec!["[1, 2]", "\"\\\" -> ,\""]
    );
    assert_eq!(s.tools[0].results[0].result, "3");
    let s = ok(
        "tool part(id: Number) gives (name: Text, mass: Mass)\n  1 -> (name: \"bolt\", mass: 5 g)\n",
    );
    assert_eq!(s.tools[0].results[0].result, "(name: \"bolt\", mass: 5 g)");
    // No parameters.
    let s = ok("tool now() gives Number\n  -> 5\n");
    assert_eq!(s.tools[0].params, 0);
    assert!(s.tools[0].results[0].arguments.is_empty());
    // Tab indentation.
    assert_eq!(
        ok("tool f(n: Number) gives Number\n\t3 -> 9").tools[0]
            .results
            .len(),
        1
    );
}

#[test]
fn a_now_line_fixes_the_clock() {
    let s = ok("steps 10\nnow moment(date(2026, 12, 13), time(14, 30), offset(1))\n");
    assert_eq!(
        s.now,
        Some(SetupLine {
            line: 2,
            text: "moment(date(2026, 12, 13), time(14, 30), offset(1))".to_string(),
        })
    );
    assert_eq!(ok("steps 10\n").now, None);
    assert_eq!(
        err("now moment(date(2026, 12, 13), time(14, 30), offset(1))\n\nnow x\n"),
        "line 3: now is given twice, first at line 1"
    );
    assert_eq!(err("now\n"), "line 1: now needs a moment");
    assert_eq!(
        err("  now x\n"),
        "line 1: a result line must follow a tool line"
    );
}

#[test]
fn errors_with_their_lines() {
    let cases: &[(&str, &str)] = &[
        ("steps", "line 1: steps needs a whole number"),
        (
            "steps five",
            "line 1: steps needs a whole number, found five",
        ),
        ("steps -1", "line 1: steps needs a whole number, found -1"),
        (
            "steps 5 000",
            "line 1: steps needs a whole number, found 5 000",
        ),
        ("depth 4294967296", "line 1: depth is too large: 4294967296"),
        (
            "steps 1\n\nsteps 2",
            "line 3: steps is set twice, first at line 1",
        ),
        (
            "without math\nwithout math",
            "line 2: without math is given twice, first at line 1",
        ),
        ("with math", "line 1: not a setup line: with math"),
        ("without", "line 1: not a setup line: without"),
        ("-- a comment", "line 1: not a setup line: -- a comment"),
        ("--steps 5", "line 1: not a setup line: --steps 5"),
        ("Steps 5", "line 1: not a setup line: Steps 5"),
        (
            "  \"bolt\" -> 1",
            "line 1: a result line must follow a tool line",
        ),
        (
            "tool f(n: Number) gives Number\nsteps 3\n  1 -> 2",
            "line 3: a result line must follow a tool line",
        ),
        ("tool", "line 1: tool needs a signature"),
        ("unit", "line 1: unit needs a unit"),
        (
            "tool f(n: Number) gives Number\n  1 2",
            "line 2: a result line needs -> between the arguments and the result",
        ),
        (
            "tool f(n: Number) gives Number\n  1 ->",
            "line 2: a result line needs -> between the arguments and the result",
        ),
        (
            "tool f(n: Number) gives Number\n  1 ->   ",
            "line 2: a result line needs -> between the arguments and the result",
        ),
        (
            "tool f(n: Number) gives Number\n  1 -> ",
            "line 2: a result line needs -> between the arguments and the result",
        ),
        (
            "tool f(a: Number, b: Number) gives Number\n  1, -> 2",
            "line 2: a result line has an empty argument",
        ),
        (
            "tool f(n: Number) gives Number\n  1, 2 -> 3",
            "line 2: f takes 1 argument, found 2",
        ),
        (
            "tool f(a: Number, b: Number) gives Number\n  1 -> 3",
            "line 2: f takes 2 arguments, found 1",
        ),
        (
            "tool f() gives Number\n  1 -> 3",
            "line 2: f takes 0 arguments, found 1",
        ),
        (
            "tool f(n: Number) gives Number\n  -> 3",
            "line 2: f takes 1 argument, found 0",
        ),
        (
            "tool f(n: Text) gives Number\n  \"a\" -> 1\n  \"a\" -> 2",
            "line 3: \"a\" already has a result, at line 2",
        ),
        (
            "tool f(a: Text, b: Text) gives Number\n  \"a\", \"b\" -> 1\n  \"a\",\"b\" -> 2",
            "line 3: \"a\", \"b\" already has a result, at line 2",
        ),
        (
            "tool f() gives Number\n  -> 1\n  -> 2",
            "line 3: the call with no arguments already has a result, at line 2",
        ),
        (
            "tool f(n: Number) gives Number\ntool f(m: Text) gives Text",
            "line 2: tool f is declared twice, first at line 1",
        ),
    ];
    let mut failures = Vec::new();
    for (text, want) in cases {
        let got = match parse_setup(text) {
            Ok(s) => format!("ok: {s:?}"),
            Err(e) => e.to_string(),
        };
        if got != *want {
            failures.push(format!("{text:?}\n  expected: {want}\n  actual:   {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn malformed_signatures_and_units_name_the_line() {
    for (text, line) in [
        ("tool price(item: Text) Number", 1),
        ("steps 1\ntool Price(item: Text) gives Number", 2),
        ("tool price(item: Text) gives Number extra", 1),
        ("tool price(item: Txet gives Number", 1),
        ("tool f(n: Number) gives Quantity in apples", 1),
        ("unit 3 apples", 1),
        ("unit dozen = 12 apples", 1),
    ] {
        let e = match parse_setup(text) {
            Ok(s) => panic!("{text:?} should fail, gave {s:?}"),
            Err(e) => e,
        };
        assert_eq!(e.line, line, "{text:?}: {e}");
        assert!(
            e.message.starts_with("in the tool signature: ")
                || e.message.starts_with("in the unit line: "),
            "{text:?}: {e}"
        );
    }
    assert_eq!(
        err("tool price(item: Text) Number"),
        "line 1: in the tool signature: expected gives, found Number"
    );
}

#[test]
fn random_lines_never_panic() {
    const PIECES: &[&str] = &[
        "tool ",
        "steps ",
        "memory ",
        "unit ",
        "without math",
        "  ",
        "\t",
        "\r",
        "\n",
        "\"",
        "\\",
        "(",
        ")",
        "[",
        "]",
        "{",
        "}",
        ",",
        ", ",
        " -> ",
        "->",
        "-> ",
        "price",
        "(item: Text)",
        " gives ",
        "Number",
        "1",
        "99999999999999999999999",
        "é",
        "\u{feff}",
        "\u{0}",
        "--",
        "x",
        "apples",
        " or ",
        " = ",
        "List of ",
    ];
    property("setup_never_panics", 0x0005_e70f, 4000, |rng: &mut Rng| {
        let n = rng.index(24);
        let mut text = String::new();
        for _ in 0..n {
            text.push_str(rng.pick(PIECES));
        }
        // Reading must return; an error names a line of the text.
        if let Err(e) = parse_setup(&text) {
            let lines = text.split('\n').count();
            if e.line == 0 || e.line > lines {
                return Err(format!("{text:?}: line {} of {lines}", e.line));
            }
        }
        Ok(())
    });
    // Arbitrary bytes, as text.
    property("setup_bytes_never_panic", 0xb17e5, 2000, |rng: &mut Rng| {
        let n = rng.index(80);
        let bytes: Vec<u8> = (0..n).map(|_| rng.below(256) as u8).collect();
        let _ = parse_setup(&String::from_utf8_lossy(&bytes));
        Ok(())
    });
}

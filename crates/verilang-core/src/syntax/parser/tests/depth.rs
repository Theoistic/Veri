//! The nesting limit of grammar.md section 4.1, and that no input overflows
//! the stack.

use super::{err, kind, tree};

/// The error at line 1, column `column`.
fn too_deep(column: usize) -> String {
    format!("error at line 1, column {column}\n  nested deeper than 200 levels")
}

/// Runs `f` on a thread with a 1 MB stack, the default main-thread stack
/// on Windows (implementation-guide.md section 3.2).
fn small_stack(f: impl FnOnce() + Send + 'static) {
    let handle = std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(f)
        .map(|h| h.join());
    assert!(
        matches!(handle, Ok(Ok(()))),
        "the parser overflowed a 1 MB stack"
    );
}

#[test]
fn brackets() {
    let ok = format!("answer {}x{}", "(".repeat(200), ")".repeat(200));
    assert_eq!(kind(&ok), "ok");
    let deep = format!("answer {}x{}", "(".repeat(201), ")".repeat(201));
    // The 201st bracket, at column 8 + 200.
    assert_eq!(err(&deep), too_deep(208));
    let huge = format!("answer {}x{}", "(".repeat(100_000), ")".repeat(100_000));
    assert_eq!(kind(&huge), "too_deep");
    let open = format!("answer {}", "(".repeat(100_000));
    assert_eq!(kind(&open), "too_deep");
}

#[test]
fn prefix_operators() {
    let ok = format!("answer {}x", "not ".repeat(200));
    assert_eq!(kind(&ok), "ok");
    let deep = format!("answer {}x", "not ".repeat(201));
    assert_eq!(err(&deep), too_deep(8 + 4 * 200));
    assert_eq!(
        kind(&format!("answer {}x", "not ".repeat(100_000))),
        "too_deep"
    );
    assert_eq!(kind(&format!("answer {}x", "- ".repeat(200))), "ok");
    assert_eq!(kind(&format!("answer {}x", "- ".repeat(201))), "too_deep");
    assert_eq!(
        kind(&format!("answer {}x", "- ".repeat(100_000))),
        "too_deep"
    );
}

#[test]
fn powers_group_to_the_right() {
    assert_eq!(kind(&format!("answer {}2", "2^".repeat(200))), "ok");
    assert_eq!(
        err(&format!("answer {}2", "2^".repeat(201))),
        too_deep(8 + 2 * 200 + 1)
    );
    assert_eq!(
        kind(&format!("answer {}2", "2^".repeat(100_000))),
        "too_deep"
    );
    assert_eq!(
        kind(&format!("answer {}2", "2^-".repeat(100_000))),
        "too_deep"
    );
}

#[test]
fn lists_calls_and_forms() {
    assert_eq!(
        kind(&format!("answer {}{}", "[".repeat(200), "]".repeat(200))),
        "ok"
    );
    assert_eq!(
        kind(&format!("answer {}{}", "[".repeat(201), "]".repeat(201))),
        "too_deep"
    );
    assert_eq!(kind(&format!("answer {}", "[".repeat(100_000))), "too_deep");
    assert_eq!(kind(&format!("answer {}", "{".repeat(100_000))), "too_deep");
    assert_eq!(
        kind(&format!("answer {}", "f(".repeat(100_000))),
        "too_deep"
    );
    assert_eq!(
        kind(&format!("answer {}x{}", "f(".repeat(200), ")".repeat(200))),
        "ok"
    );
    assert_eq!(
        kind(&format!("answer {}x{}", "f(".repeat(201), ")".repeat(201))),
        "too_deep"
    );
    assert_eq!(
        kind(&format!("answer {}", "(a: ".repeat(100_000))),
        "too_deep"
    );
    let ifs = format!(
        "answer {}1{}",
        "if a then ".repeat(200),
        " else 2".repeat(200)
    );
    assert_eq!(kind(&ifs), "ok");
    let ifs = format!(
        "answer {}1{}",
        "if a then ".repeat(201),
        " else 2".repeat(201)
    );
    assert_eq!(kind(&ifs), "too_deep");
    assert_eq!(
        kind(&format!("answer {}", "all x in xs: ".repeat(100_000))),
        "too_deep"
    );
    assert_eq!(
        kind(&format!("answer {}", "x with y = ".repeat(100_000))),
        "too_deep"
    );
}

/// Whether the answer of `source` is read as a flat chain.
fn is_flat(source: &str) -> bool {
    use crate::syntax::ast::{ExprKind, Stmt};
    tree(source)
        .statements
        .iter()
        .any(|s| matches!(&s.stmt.kind, Stmt::Answer(e) if matches!(e.kind, ExprKind::Flat { .. })))
}

#[test]
fn left_grouped_chains_are_flat_past_the_limit() {
    // `a + b + c` is `(a + b) + c`: each operator is one level of the tree,
    // and a chain whose tree fits is read as that tree.
    let ok = format!("answer 1{}", " + 1".repeat(200));
    assert_eq!(kind(&ok), "ok");
    assert!(!is_flat(&ok));
    // One more and the tree would not fit: one flat node, of one level.
    let long = format!("answer 1{}", " + 1".repeat(201));
    assert!(is_flat(&long));
    for (first, op) in [
        ("1", " - 1"),
        ("1", " * 1"),
        ("1", " div 1"),
        ("a", " and a"),
        ("a", " or a"),
    ] {
        let long = format!("answer {first}{}", op.repeat(100_000));
        assert_eq!(kind(&long), "ok", "{op}");
        assert!(is_flat(&long), "{op}");
    }
    // A level of mixed operators: `+` and `-`, `*`, `/`, `div` and `mod`.
    let mixed = format!("answer 1{}", " + 2 - 3".repeat(150));
    assert!(is_flat(&mixed));
    // Postfix and conversion chains build other nodes and keep the limit.
    assert_eq!(
        kind(&format!("answer a{}", ".a".repeat(100_000))),
        "too_deep"
    );
    assert_eq!(
        kind(&format!("answer a{}", " in km".repeat(100_000))),
        "too_deep"
    );
    // Brackets and a flat chain add up: the chain is one level.
    let inside = |brackets: usize, terms: usize| {
        format!(
            "answer {}1{}{}",
            "(".repeat(brackets),
            " + 1".repeat(terms),
            ")".repeat(brackets)
        )
    };
    assert_eq!(kind(&inside(150, 50)), "ok");
    assert_eq!(kind(&inside(150, 51)), "ok");
    assert_eq!(kind(&inside(199, 1_000)), "ok");
    // At 200 brackets the chain is level 201, at its first operator.
    assert_eq!(err(&inside(200, 1_000)), too_deep(8 + 200 + 1 + 1));
    // An operand that is too deep is still too deep.
    let deep_operand = format!(
        "answer 1{} + {}x{}",
        " + 1".repeat(300),
        "(".repeat(200),
        ")".repeat(200)
    );
    assert_eq!(kind(&deep_operand), "too_deep");
}

/// A bracketed chain of the same level is part of the flat chain it
/// starts, as its print reads back: the tree after `format` is the same.
#[test]
fn a_bracketed_chain_joins_the_flat_chain() {
    let long = " + 1".repeat(300);
    let bracketed = format!("answer (1 + 2){long}");
    let written = format!("answer 1 + 2{long}");
    assert_eq!(tree(&bracketed), tree(&written));
    let inner = format!("answer (1{long}) + 2");
    let joined = format!("answer 1{long} + 2");
    assert_eq!(tree(&inner), tree(&joined));
    // Another level stays an operand.
    let product = format!("answer (1 + 2){}", " * 3".repeat(300));
    assert_ne!(
        tree(&product),
        tree(&format!("answer 1 + 2{}", " * 3".repeat(300)))
    );
}

#[test]
fn flat_forms_have_no_limit() {
    // A comparison chain, a list and a call are one level, whatever their
    // length.
    assert_eq!(kind(&format!("check 1{}", " < 2".repeat(10_000))), "ok");
    let items = vec!["1"; 100_000].join(", ");
    assert_eq!(kind(&format!("answer [{items}]")), "ok");
    assert_eq!(kind(&format!("answer f({items})")), "ok");
    let program = "let x = 1\n".repeat(20_000);
    assert_eq!(tree(&program).statements.len(), 20_000);
}

#[test]
fn types() {
    let ok = format!("tool t(x: {}Number) gives Number", "List of ".repeat(199));
    assert_eq!(kind(&ok), "ok");
    let deep = format!("tool t(x: {}Number) gives Number", "List of ".repeat(200));
    assert_eq!(kind(&deep), "too_deep");
    assert_eq!(
        kind(&format!(
            "tool t(x: {}) gives Number",
            "List of ".repeat(100_000)
        )),
        "too_deep"
    );
    assert_eq!(
        kind(&format!(
            "tool t(x: {}) gives Number",
            "(a: ".repeat(100_000)
        )),
        "too_deep"
    );
    assert_eq!(
        kind(&format!(
            "tool t(x: {}) gives Number",
            "Map of ".repeat(100_000)
        )),
        "too_deep"
    );
}

#[test]
fn the_deepest_programs_fit_a_small_stack() {
    small_stack(|| {
        let nests = [
            format!("answer {}x{}", "(".repeat(200), ")".repeat(200)),
            format!("answer {}x", "not ".repeat(200)),
            format!("answer {}2", "2^".repeat(200)),
            format!("answer {}x{}", "f(".repeat(200), ")".repeat(200)),
            format!("answer {}{}", "[".repeat(200), "]".repeat(200)),
            format!(
                "answer {}1{}",
                "if a then ".repeat(200),
                " else 2".repeat(200)
            ),
            format!("answer {}x", "all x in xs: ".repeat(200)),
            format!("answer {}x{}", "(a: ".repeat(200), ")".repeat(200)),
            format!("answer {}", "(".repeat(100_000)),
            format!("answer {} (x y", "[".repeat(199)),
        ];
        for program in &nests {
            let k = kind(program);
            assert!(
                k == "ok" || k == "too_deep" || k == "side_by_side" || k == "unclosed_bracket",
                "{k}"
            );
        }
    });
}

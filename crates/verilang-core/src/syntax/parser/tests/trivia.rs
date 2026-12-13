//! Comments and blank lines (grammar.md section 7.1 and the decisions in the
//! module comment of `parser`).

use super::super::super::ast::{Comment, Expr, ExprKind, Program, Stmt, Trivia};
use super::tree;

/// A comment with this text.
fn c(text: &str) -> Comment {
    Comment { text: text.into() }
}

/// Trivia, written short.
fn t(blank: bool, leading: &[&str], trailing: Option<&str>) -> Trivia {
    Trivia {
        leading: leading.iter().map(|s| c(s)).collect(),
        trailing: trailing.map(c),
        blank_before: blank,
    }
}

/// The trivia of each statement.
fn statements(p: &Program) -> Vec<Trivia> {
    p.statements.iter().map(|s| s.trivia.clone()).collect()
}

/// The trivia of the items of the first list, record, map or call of the
/// expression of statement `n`, searching outermost first.
fn items(p: &Program, n: usize) -> Vec<Trivia> {
    fn find(e: &Expr) -> Option<Vec<Trivia>> {
        match &e.kind {
            ExprKind::List(xs) | ExprKind::Call { args: xs, .. } => {
                Some(xs.iter().map(|i| i.trivia.clone()).collect())
            }
            ExprKind::Record(xs) => Some(xs.iter().map(|i| i.trivia.clone()).collect()),
            ExprKind::Map(xs) => Some(xs.iter().map(|i| i.trivia.clone()).collect()),
            ExprKind::Search(s) => find(&s.moves),
            ExprKind::Binary { rhs, .. } => find(rhs),
            _ => None,
        }
    }
    let e = match &p.statements[n].stmt.kind {
        Stmt::Answer(e) | Stmt::Check(e) | Stmt::Let { value: e, .. } => e,
        _ => panic!("no expression"),
    };
    find(e).unwrap_or_default()
}

#[test]
fn statement_comments_and_blank_lines() {
    let p = tree(
        "-- head\n\nlet a = 1  -- one\nlet b = 2\n\n\n-- about c\n-- more\nlet c = 3 -- three\n\n-- end\n-- end 2\n",
    );
    assert_eq!(
        statements(&p),
        [
            // No blank line is recorded before the first statement.
            t(false, &[" head"], Some(" one")),
            t(false, &[], None),
            t(true, &[" about c", " more"], Some(" three")),
        ]
    );
    assert_eq!(p.end_comments, [c(" end"), c(" end 2")]);
    assert!(p.end_blank_before);
}

#[test]
fn end_comments() {
    let p = tree("answer 1\n-- end");
    assert_eq!(p.end_comments, [c(" end")]);
    assert!(!p.end_blank_before);
    let p = tree("answer 1\n\n\n");
    assert!(p.end_comments.is_empty());
    assert!(!p.end_blank_before);
    let p = tree("\n\n-- only\n\n-- comments\n");
    assert!(p.statements.is_empty());
    assert_eq!(p.end_comments, [c(" only"), c(" comments")]);
    assert!(!p.end_blank_before);
}

#[test]
fn comments_inside_a_statement_lead_it() {
    let p = tree("-- a\nanswer 1 + -- b\n  2 * -- c\n  3  -- d\n");
    assert_eq!(statements(&p), [t(false, &[" a", " b", " c"], Some(" d"))]);
    let p = tree(
        "define f(x: Number) gives Number -- h\n  when x is 0: 1 -- zero\n  otherwise: 2 -- other\n",
    );
    assert_eq!(statements(&p), [t(false, &[" h", " zero"], Some(" other"))]);
}

#[test]
fn item_comments() {
    let source = "\
answer search s from (a: 0, b: 0) until s.b = 4: [
  (a: 3, b: s.b),  -- fill the small jug

  -- empty
  (a: 0, b: s.b),
  (a: s.a, b: 0)  -- empty the large jug
]  -- done
";
    let p = tree(source);
    assert_eq!(statements(&p), [t(false, &[], Some(" done"))]);
    assert_eq!(
        items(&p, 0),
        [
            t(false, &[], Some(" fill the small jug")),
            t(true, &[" empty"], None),
            t(false, &[], Some(" empty the large jug")),
        ]
    );
}

#[test]
fn item_comment_corners() {
    // A comment after the opening bracket leads the first item.
    let p = tree("answer f(  -- args\n  1,\n  2\n)");
    assert_eq!(
        items(&p, 0),
        [t(false, &[" args"], None), t(false, &[], None)]
    );
    // A comment before the comma trails its item.
    let p = tree("answer [\n  1  -- one\n  , 2\n]");
    assert_eq!(
        items(&p, 0),
        [t(false, &[], Some(" one")), t(false, &[], None)]
    );
    // A comment on its own line after the last item leads the statement.
    let p = tree("answer [\n  1,\n  2\n  -- after\n]");
    assert_eq!(items(&p, 0), [t(false, &[], None), t(false, &[], None)]);
    assert_eq!(statements(&p), [t(false, &[" after"], None)]);
    // An empty list keeps nothing: the comment leads the statement.
    let p = tree("answer [  -- nothing\n]");
    assert_eq!(statements(&p), [t(false, &[" nothing"], None)]);
    // A blank line before the first item is kept.
    let p = tree("answer [\n\n  1\n]");
    assert_eq!(items(&p, 0), [t(true, &[], None)]);
    // Records and maps keep item trivia too.
    let p = tree("answer (\n  a: 1,  -- a\n  b: 2\n)");
    assert_eq!(
        items(&p, 0),
        [t(false, &[], Some(" a")), t(false, &[], None)]
    );
    let p = tree("answer {\n  -- k\n  1: 2\n}");
    assert_eq!(items(&p, 0), [t(false, &[" k"], None)]);
    // Comments in a bracketed expression or a list being built lead the
    // statement.
    let p = tree("answer (1 +  -- x\n 2)");
    assert_eq!(statements(&p), [t(false, &[" x"], None)]);
    let p = tree("answer [i  -- x\n for i in xs]");
    assert_eq!(statements(&p), [t(false, &[" x"], None)]);
}

#[test]
fn nested_lists_keep_their_own_items() {
    let p = tree("answer [\n  [\n    1  -- inner\n  ],  -- outer\n  2\n]");
    assert_eq!(
        items(&p, 0),
        [t(false, &[], Some(" outer")), t(false, &[], None)]
    );
    let ExprKind::List(outer) = &(match &p.statements[0].stmt.kind {
        Stmt::Answer(e) => e,
        _ => panic!(),
    })
    .kind
    else {
        panic!()
    };
    let ExprKind::List(inner) = &outer[0].item.kind else {
        panic!()
    };
    assert_eq!(inner[0].trivia, t(false, &[], Some(" inner")));
}

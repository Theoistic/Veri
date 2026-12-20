//! Round trips with the printer (implementation-guide.md section 5.2):
//! `parse(print(tree)) == tree` and `print(parse(print(tree))) ==
//! print(tree)`, for every example program and for generated trees.

use super::super::super::ast::*;
use super::super::super::printer::print;
use super::super::super::span::Span;
use super::super::parse;
use super::examples::EXAMPLES;
use super::{sexp, units};
use crate::testkit::{Rng, compare_text, property};

/// Checks both round trips for a tree.
fn round_trip(t: &Program) -> Result<(), String> {
    let text = print(t);
    let back = parse(&text, &units()).map_err(|d| format!("{}\n{text}", d.render(&text)))?;
    if back != *t {
        return Err(format!(
            "the tree read back differs\n--- printed\n{text}--- tree\n{}\n--- read back\n{}\n{:?}\n{:?}",
            sexp::program(t),
            sexp::program(&back),
            t,
            back
        ));
    }
    compare_text(&text, &print(&back))
}

#[test]
fn examples_round_trip() {
    for (name, source) in EXAMPLES {
        let t = parse(source, &units()).map_err(|d| d.render(source));
        let Ok(t) = t else {
            panic!("{name}: {t:?}");
        };
        if let Err(why) = round_trip(&t) {
            panic!("{name}: {why}");
        }
        // The examples are stored in the canonical layout.
        if let Err(why) = compare_text(source, &print(&t)) {
            panic!("{name} is not printed as written: {why}");
        }
    }
}

/// Every generated tree, including those the printer once got wrong (see
/// [`known_printer_issue`]).
#[test]
fn generated_trees_round_trip() {
    property("parse(print(tree)) == tree", 201, 3000, |rng| {
        let t = program(rng);
        round_trip(&t)
    });
}

#[test]
fn generated_trees_round_trip_apart_from_known_printer_issues() {
    property("parse(print(tree)) == tree", 202, 5000, |rng| {
        let t = program(rng);
        if known_printer_issue(&t).is_some() {
            return Ok(());
        }
        round_trip(&t)
    });
}

/// The smallest trees that show each printer issue, as source text that the
/// parser reads into the tree. The printer now brackets the leading list.
#[test]
fn printer_issues() {
    let mut failures = Vec::new();
    for source in PRINTER_ISSUES {
        let t = parse(source, &units()).map_err(|d| d.render(source));
        match t {
            Ok(t) => {
                if let Err(why) = round_trip(&t) {
                    failures.push(format!("{source}: {why}"));
                }
            }
            Err(why) => failures.push(format!("{source} does not parse: {why}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// One program per printer issue: what it is, and the smallest program
/// whose tree the printer prints wrongly.
const PRINTER_ISSUES: &[&str] = &[
    // A single `solve` whose relation starts with `[` is printed without
    // brackets, and `[` directly after `solve` opens a system
    // (grammar.md section 4.4): printed `answer solve [1]..2 = 3 for x`.
    "answer solve ([1]..2) = 3 for x",
];

/// The first printer issue a tree shows, if any.
fn known_printer_issue(p: &Program) -> Option<&'static str> {
    let mut issue = None;
    for st in &p.statements {
        for_each_expr_of_statement(&st.stmt.kind, &mut |e| {
            if let ExprKind::Solve {
                equations,
                system: false,
                ..
            } = &e.kind
                && equations
                    .first()
                    .is_some_and(|r| super::super::super::printer::print_expr(r).starts_with('['))
            {
                issue = Some("a single solve whose relation starts with [");
            }
        });
    }
    issue
}

/// Calls `f` on every expression of a statement.
fn for_each_expr_of_statement(s: &Stmt, f: &mut dyn FnMut(&Expr)) {
    match s {
        Stmt::Let { value: e, .. } | Stmt::Check(e) | Stmt::Answer(e) | Stmt::Prove(e) => {
            for_each_expr(e, f)
        }
        Stmt::Define(d) => match &d.body {
            DefineBody::Expr(e) => for_each_expr(e, f),
            DefineBody::Clauses { whens, otherwise } => {
                for w in whens {
                    for_each_expr(&w.value, f);
                }
                if let Some(o) = otherwise {
                    for_each_expr(o, f);
                }
            }
        },
        _ => {}
    }
}

/// Calls `f` on `e` and every expression inside it.
fn for_each_expr(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    let mut each = |x: &Expr| for_each_expr(x, f);
    let domains = |bs: &[Binder], each: &mut dyn FnMut(&Expr)| {
        for b in bs {
            if let Domain::Expr(d) = &b.domain {
                each(d);
            }
        }
    };
    match &e.kind {
        ExprKind::Number(_)
        | ExprKind::Text(_)
        | ExprKind::Bool(_)
        | ExprKind::Name(_)
        | ExprKind::Quantity { .. } => {}
        ExprKind::Call { args, .. } | ExprKind::List(args) => {
            args.iter().for_each(|a| each(&a.item));
        }
        ExprKind::Record(fs) => fs.iter().for_each(|i| each(&i.item.1)),
        ExprKind::Map(es) => es.iter().for_each(|i| {
            each(&i.item.0);
            each(&i.item.1);
        }),
        ExprKind::Field { base, .. } => each(base),
        ExprKind::Unary { arg, .. } => each(arg),
        ExprKind::Binary { lhs, rhs, .. } | ExprKind::Range { lo: lhs, hi: rhs } => {
            each(lhs);
            each(rhs);
        }
        ExprKind::Chain { first, rest } => {
            each(first);
            rest.iter().for_each(|l| each(&l.rhs));
        }
        ExprKind::Flat { first, rest } => {
            each(first);
            rest.iter().for_each(|l| each(&l.rhs));
        }
        ExprKind::Contains {
            collection, item, ..
        } => {
            each(collection);
            each(item);
        }
        ExprKind::If {
            cond,
            then,
            otherwise,
        } => {
            each(cond);
            each(then);
            each(otherwise);
        }
        ExprKind::Build {
            item,
            binders,
            filter,
        } => {
            each(item);
            domains(binders, &mut each);
            if let Some(x) = filter {
                each(x);
            }
        }
        ExprKind::Quantified {
            binders,
            body,
            best,
            ..
        } => {
            domains(binders, &mut each);
            if let Some(x) = body {
                each(x);
            }
            if let Some((_, x)) = best {
                each(x);
            }
        }
        ExprKind::Repeat(r) => {
            each(&r.start);
            match &r.control {
                RepeatControl::For {
                    domain: Domain::Expr(d),
                    ..
                } => each(d),
                RepeatControl::Until(x) => each(x),
                RepeatControl::For { .. } => {}
            }
            each(&r.step);
        }
        ExprKind::Search(s) => {
            each(&s.start);
            each(&s.goal);
            if let Some(x) = &s.lowest {
                each(x);
            }
            each(&s.moves);
        }
        ExprKind::Solve { equations, .. } => equations.iter().for_each(&mut each),
        ExprKind::Differentiate { formula, .. } => each(formula),
        ExprKind::With { formula, value, .. } => {
            each(formula);
            each(value);
        }
        ExprKind::Estimate(est) => {
            each(&est.value);
            if let Some(eq) = &est.equation {
                each(&eq.rhs);
                each(&eq.range);
            }
        }
        ExprKind::Convert { value, .. } => each(value),
    }
}

// -- The generator -----------------------------------------------------------

const NAMES: &[&str] = &[
    "x", "y", "n", "s", "total", "m", "h", "min", "e", "digits", "offset", "a_1", "apple",
];
const REFERENCE_NAMES: &[&str] = &["x", "s", "degC", "km", "is_prime"];
const TYPE_NAMES: &[&str] = &["Number", "Nat", "Int", "Text", "Pet", "Bool", "Length"];
const UNITS: &[&str] = &["m", "km", "s", "h", "min", "kg", "USD", "degC", "L", "mL"];
const NEW_UNITS: &[&str] = &["apple", "apples", "dozen", "Wh", "bolt"];
const NUMBERS: &[&str] = &[
    "0", "7", "42", "1_000", "2.5", "0.1", "6.02e23", "1.5e-3", "15%", "2.5%",
];
const PLAIN: &[&str] = &["1", "2", "3", "10", "12"];
const TEXTS: &[&str] = &[
    "",
    "a",
    "strawberry",
    "say \"hi\"",
    "back\\slash",
    "line\nbreak",
    "tab\there",
    "é ✓",
    "-- not a comment",
];
const COMMENTS: &[&str] = &[
    "",
    " note",
    " -- nested",
    "x",
    " ünï",
    "  two spaces",
    " a; b",
];

fn sp() -> Span {
    Span::default()
}

fn id(s: &str) -> Ident {
    Ident::new(s, sp())
}

fn node<T>(kind: T) -> Node<T> {
    Node::new(kind, sp())
}

fn pick(rng: &mut Rng, items: &[&str]) -> Ident {
    id(rng.pick(items))
}

fn comment(rng: &mut Rng) -> Comment {
    Comment {
        text: (*rng.pick(COMMENTS)).into(),
    }
}

fn comments(rng: &mut Rng, most: usize) -> Vec<Comment> {
    (0..rng.index(most + 1)).map(|_| comment(rng)).collect()
}

fn program(rng: &mut Rng) -> Program {
    let count = rng.index(5);
    let mut statements = Vec::with_capacity(count);
    for i in 0..count {
        let stmt = statement(rng);
        let trivia = Trivia {
            leading: comments(rng, 2),
            trailing: rng.chance(1, 3).then(|| comment(rng)),
            blank_before: i > 0 && rng.chance(1, 3),
        };
        statements.push(Statement {
            stmt: node(stmt),
            trivia,
        });
    }
    let end_comments = comments(rng, 2);
    let end_blank_before = !statements.is_empty() && !end_comments.is_empty() && rng.chance(1, 2);
    Program {
        statements,
        end_comments,
        end_blank_before,
    }
}

fn statement(rng: &mut Rng) -> Stmt {
    match rng.below(10) {
        0 => Stmt::Let {
            name: pick(rng, NAMES),
            value: top_expr(rng),
        },
        1 => Stmt::Check(top_expr(rng)),
        2 | 3 => Stmt::Answer(top_expr(rng)),
        4 => Stmt::Prove(quantified(rng, Quantifier::All, 3)),
        5 => Stmt::Symbol((0..1 + rng.index(3)).map(|_| pick(rng, NAMES)).collect()),
        6 => Stmt::Type(TypeDecl {
            name: pick(rng, TYPE_NAMES),
            values: (0..1 + rng.index(3)).map(|_| pick(rng, NAMES)).collect(),
        }),
        7 => Stmt::Unit(UnitDecl {
            spellings: (0..1 + rng.index(2))
                .map(|_| pick(rng, NEW_UNITS))
                .collect(),
            definition: rng
                .chance(1, 2)
                .then(|| (node(plain_number(rng)), unit_expr(rng))),
        }),
        8 => Stmt::Tool(ToolSignature {
            name: pick(rng, NAMES),
            params: params(rng),
            result: ty(rng, 2),
        }),
        _ => Stmt::Define(define(rng)),
    }
}

fn define(rng: &mut Rng) -> Define {
    let body = if rng.chance(1, 2) {
        DefineBody::Expr(expr(rng, 3))
    } else {
        DefineBody::Clauses {
            whens: (0..1 + rng.index(3))
                .map(|_| WhenClause {
                    param: pick(rng, NAMES),
                    pattern: node(pattern(rng)),
                    value: expr(rng, 3),
                })
                .collect(),
            otherwise: rng.chance(1, 2).then(|| expr(rng, 3)),
        }
    };
    Define {
        name: pick(rng, NAMES),
        params: params(rng),
        result: ty(rng, 2),
        body,
    }
}

fn pattern(rng: &mut Rng) -> Pattern {
    match rng.below(4) {
        0 => Pattern::Number {
            negative: rng.chance(1, 2),
            text: (*rng.pick(NUMBERS)).into(),
        },
        1 => Pattern::Text((*rng.pick(TEXTS)).into()),
        2 => Pattern::Bool(rng.chance(1, 2)),
        _ => Pattern::Name(pick(rng, NAMES)),
    }
}

fn params(rng: &mut Rng) -> Vec<Param> {
    (0..rng.index(3))
        .map(|_| Param {
            name: pick(rng, NAMES),
            ty: ty(rng, 2),
        })
        .collect()
}

fn ty(rng: &mut Rng, depth: u32) -> TypeExpr {
    let choice = if depth == 0 { 0 } else { rng.below(6) };
    node(match choice {
        0 | 1 => TypeKind::Named {
            name: pick(rng, TYPE_NAMES),
            of: None,
        },
        2 => TypeKind::Named {
            name: id(rng.pick(&["List", "Set"])),
            of: Some(Box::new(ty(rng, depth - 1))),
        },
        3 => TypeKind::Map {
            key: Box::new(ty(rng, depth - 1)),
            value: Box::new(ty(rng, depth - 1)),
        },
        4 => {
            if rng.chance(1, 2) {
                TypeKind::Quantity(unit_expr(rng))
            } else {
                TypeKind::Money(pick(rng, UNITS))
            }
        }
        _ => TypeKind::Record(
            (0..1 + rng.index(2))
                .map(|_| (pick(rng, NAMES), ty(rng, depth - 1)))
                .collect(),
        ),
    })
}

fn plain_number(rng: &mut Rng) -> Box<str> {
    (*rng.pick(PLAIN)).into()
}

fn unit_expr(rng: &mut Rng) -> UnitExpr {
    let term = |rng: &mut Rng| UnitTerm {
        name: pick(rng, UNITS),
        exponent: rng.chance(1, 4).then(|| {
            node(UnitExponent {
                negative: rng.chance(1, 2),
                digits: plain_number(rng),
            })
        }),
    };
    let first = term(rng);
    let rest = (0..rng.index(3))
        .map(|_| {
            let op = if rng.chance(1, 2) {
                UnitOp::Mul
            } else {
                UnitOp::Div
            };
            (op, term(rng))
        })
        .collect();
    node(UnitTerms { first, rest })
}

/// The expression of a `let`, `check` or `answer`: sometimes a list,
/// record, map or call whose items carry comments, which the printer
/// breaks by step 1 of grammar.md section 7.4.
fn top_expr(rng: &mut Rng) -> Expr {
    if !rng.chance(1, 4) {
        return expr(rng, 4);
    }
    let n = 1 + rng.index(4);
    let mut trivia: Vec<Trivia> = (0..n)
        .map(|_| Trivia {
            leading: comments(rng, 1),
            trailing: rng.chance(1, 2).then(|| comment(rng)),
            blank_before: rng.chance(1, 4),
        })
        .collect();
    // At least one comment, so that the list is always broken.
    if let Some(first) = trivia.first_mut() {
        first.trailing = Some(comment(rng));
    }
    let item = |_: &mut Rng, k: usize| -> Trivia { trivia.get(k).cloned().unwrap_or_default() };
    node(match rng.below(4) {
        0 => ExprKind::List(
            (0..n)
                .map(|k| Item {
                    item: expr(rng, 2),
                    trivia: item(rng, k),
                })
                .collect(),
        ),
        1 => ExprKind::Call {
            callee: pick(rng, NAMES),
            args: (0..n)
                .map(|k| Item {
                    item: expr(rng, 2),
                    trivia: item(rng, k),
                })
                .collect(),
        },
        2 => ExprKind::Record(
            (0..n)
                .map(|k| Item {
                    item: (pick(rng, NAMES), expr(rng, 2)),
                    trivia: item(rng, k),
                })
                .collect(),
        ),
        _ => ExprKind::Map(
            (0..n)
                .map(|k| Item {
                    item: (expr(rng, 2), expr(rng, 2)),
                    trivia: item(rng, k),
                })
                .collect(),
        ),
    })
}

fn boxed(rng: &mut Rng, depth: u32) -> Box<Expr> {
    Box::new(expr(rng, depth))
}

fn binders(rng: &mut Rng, depth: u32) -> Vec<Binder> {
    (0..1 + rng.index(2))
        .map(|_| Binder {
            names: (0..1 + rng.index(2)).map(|_| pick(rng, NAMES)).collect(),
            domain: domain(rng, depth),
        })
        .collect()
}

fn domain(rng: &mut Rng, depth: u32) -> Domain {
    if rng.chance(1, 3) {
        Domain::TypeName(pick(rng, TYPE_NAMES))
    } else {
        Domain::Expr(expr(rng, depth))
    }
}

fn quantified(rng: &mut Rng, kind: Quantifier, depth: u32) -> Expr {
    let d = depth.saturating_sub(1);
    let best = (kind == Quantifier::Find && rng.chance(1, 2)).then(|| {
        let b = if rng.chance(1, 2) {
            Best::Lowest
        } else {
            Best::Highest
        };
        (b, boxed(rng, d))
    });
    node(ExprKind::Quantified {
        kind,
        binders: binders(rng, d),
        // `find` and `count` may have no `where`.
        body: (matches!(kind, Quantifier::All | Quantifier::Some) || rng.chance(2, 3))
            .then(|| boxed(rng, d)),
        best,
    })
}

fn relation(rng: &mut Rng, depth: u32) -> Expr {
    let op = *rng.pick(&[
        CompareOp::Eq,
        CompareOp::Lt,
        CompareOp::Le,
        CompareOp::Gt,
        CompareOp::Ge,
    ]);
    node(ExprKind::Chain {
        first: boxed(rng, depth),
        rest: vec![ChainLink {
            op: node(op),
            rhs: expr(rng, depth),
        }],
    })
}

fn leaf(rng: &mut Rng) -> Expr {
    node(match rng.below(6) {
        0 => ExprKind::Number((*rng.pick(NUMBERS)).into()),
        1 => ExprKind::Text((*rng.pick(TEXTS)).into()),
        2 => ExprKind::Bool(rng.chance(1, 2)),
        3 => ExprKind::Quantity {
            number: (*rng.pick(&NUMBERS[..8])).into(),
            unit: unit_expr(rng),
        },
        4 => ExprKind::Name(pick(rng, REFERENCE_NAMES)),
        _ => ExprKind::Name(pick(rng, NAMES)),
    })
}

fn expr(rng: &mut Rng, depth: u32) -> Expr {
    if depth == 0 || rng.chance(1, 4) {
        return leaf(rng);
    }
    let d = depth - 1;
    let items = |rng: &mut Rng| -> Vec<Item<Expr>> {
        (0..rng.index(3))
            .map(|_| Item::plain(expr(rng, d)))
            .collect()
    };
    node(match rng.below(24) {
        0 => ExprKind::Call {
            callee: pick(rng, NAMES),
            args: items(rng),
        },
        1 => ExprKind::Field {
            base: boxed(rng, d),
            field: pick(rng, REFERENCE_NAMES),
        },
        2 => ExprKind::Unary {
            op: if rng.chance(1, 2) {
                UnaryOp::Neg
            } else {
                UnaryOp::Not
            },
            arg: boxed(rng, d),
        },
        3..=5 => {
            let op = *rng.pick(&[
                BinaryOp::Add,
                BinaryOp::Sub,
                BinaryOp::Mul,
                BinaryOp::Div,
                BinaryOp::IntDiv,
                BinaryOp::Mod,
                BinaryOp::Pow,
                BinaryOp::And,
                BinaryOp::Or,
                BinaryOp::Implies,
            ]);
            ExprKind::Binary {
                op: node(op),
                lhs: boxed(rng, d),
                rhs: boxed(rng, d),
            }
        }
        6 => {
            let rest = if rng.chance(1, 4) {
                vec![ChainLink {
                    op: node(CompareOp::Ne),
                    rhs: expr(rng, d),
                }]
            } else {
                (0..1 + rng.index(3))
                    .map(|_| ChainLink {
                        op: node(*rng.pick(&[
                            CompareOp::Eq,
                            CompareOp::Lt,
                            CompareOp::Le,
                            CompareOp::Gt,
                            CompareOp::Ge,
                        ])),
                        rhs: expr(rng, d),
                    })
                    .collect()
            };
            ExprKind::Chain {
                first: boxed(rng, d),
                rest,
            }
        }
        7 => ExprKind::Contains {
            op: node(ContainsOp),
            collection: boxed(rng, d),
            item: boxed(rng, d),
        },
        8 => ExprKind::List(items(rng)),
        9 => ExprKind::Record(
            (0..1 + rng.index(2))
                .map(|_| Item::plain((pick(rng, NAMES), expr(rng, d))))
                .collect(),
        ),
        10 => ExprKind::Map(
            (0..rng.index(3))
                .map(|_| Item::plain((expr(rng, d), expr(rng, d))))
                .collect(),
        ),
        11 => ExprKind::Range {
            lo: boxed(rng, d),
            hi: boxed(rng, d),
        },
        12 => ExprKind::If {
            cond: boxed(rng, d),
            then: boxed(rng, d),
            otherwise: boxed(rng, d),
        },
        13 => ExprKind::Build {
            item: boxed(rng, d),
            binders: binders(rng, d),
            filter: rng.chance(1, 2).then(|| boxed(rng, d)),
        },
        14 => {
            let kind = *rng.pick(&[
                Quantifier::Find,
                Quantifier::All,
                Quantifier::Some,
                Quantifier::Count,
            ]);
            return quantified(rng, kind, depth);
        }
        15 => ExprKind::Repeat(Box::new(Repeat {
            state: pick(rng, NAMES),
            start: expr(rng, d),
            control: if rng.chance(1, 2) {
                RepeatControl::For {
                    name: pick(rng, NAMES),
                    domain: domain(rng, d),
                }
            } else {
                RepeatControl::Until(expr(rng, d))
            },
            step: expr(rng, d),
        })),
        16 => ExprKind::Search(Box::new(Search {
            state: pick(rng, NAMES),
            start: expr(rng, d),
            goal: expr(rng, d),
            lowest: rng.chance(1, 2).then(|| expr(rng, d)),
            moves: expr(rng, d),
        })),
        17 => {
            let system = rng.chance(1, 2);
            let n = if system { 1 + rng.index(3) } else { 1 };
            ExprKind::Solve {
                equations: (0..n).map(|_| relation(rng, d)).collect(),
                unknowns: (0..n).map(|_| pick(rng, NAMES)).collect(),
                system,
            }
        }
        18 => ExprKind::Differentiate {
            formula: boxed(rng, d),
            unknown: pick(rng, NAMES),
        },
        19 => ExprKind::With {
            formula: boxed(rng, d),
            symbol: pick(rng, NAMES),
            value: boxed(rng, d),
        },
        20 => ExprKind::Estimate(Box::new(Estimate {
            value: expr(rng, d),
            equation: rng.chance(1, 2).then(|| EstimateEquation {
                rhs: expr(rng, d),
                unknown: pick(rng, NAMES),
                range: expr(rng, d),
            }),
            digits: rng.chance(1, 2).then(|| node(plain_number(rng))),
        })),
        21 => ExprKind::Convert {
            value: boxed(rng, d),
            unit: unit_expr(rng),
        },
        _ => return leaf(rng),
    })
}

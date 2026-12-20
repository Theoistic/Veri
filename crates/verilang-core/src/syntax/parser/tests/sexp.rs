//! A compact, fully bracketed print of a tree, so that a test can state the
//! tree it expects in one line. Comments are left out; `trivia.rs` tests them.

use super::super::super::ast::*;

/// The program, one statement per line.
pub(crate) fn program(p: &Program) -> String {
    p.statements
        .iter()
        .map(|s| stmt(&s.stmt.kind))
        .collect::<Vec<_>>()
        .join("\n")
}

fn join<T>(items: &[T], f: impl Fn(&T) -> String) -> String {
    items.iter().map(f).collect::<Vec<_>>().join(" ")
}

pub(crate) fn stmt(s: &Stmt) -> String {
    match s {
        Stmt::Let { name, value } => format!("(let {} {})", name.as_str(), expr(value)),
        Stmt::Define(d) => {
            let body = match &d.body {
                DefineBody::Expr(e) => format!("= {}", expr(e)),
                DefineBody::Clauses { whens, otherwise } => {
                    let mut parts: Vec<String> = whens
                        .iter()
                        .map(|w| {
                            format!(
                                "(when {} {} {})",
                                w.param.as_str(),
                                pattern(&w.pattern.kind),
                                expr(&w.value)
                            )
                        })
                        .collect();
                    if let Some(o) = otherwise {
                        parts.push(format!("(otherwise {})", expr(o)));
                    }
                    parts.join(" ")
                }
            };
            format!(
                "(define {} ({}) {} {})",
                d.name.as_str(),
                params(&d.params),
                ty(&d.result),
                body
            )
        }
        Stmt::Type(t) => format!(
            "(type {} {})",
            t.name.as_str(),
            join(&t.values, |v| v.as_str().to_string())
        ),
        Stmt::Symbol(names) => format!("(symbol {})", join(names, |v| v.as_str().to_string())),
        Stmt::Unit(u) => unit_decl(u),
        Stmt::Check(e) => format!("(check {})", expr(e)),
        Stmt::Answer(e) => format!("(answer {})", expr(e)),
        Stmt::Tool(t) => tool(t),
        Stmt::Prove(e) => format!("(prove {})", expr(e)),
    }
}

pub(crate) fn tool(t: &ToolSignature) -> String {
    format!(
        "(tool {} ({}) {})",
        t.name.as_str(),
        params(&t.params),
        ty(&t.result)
    )
}

pub(crate) fn unit_decl(u: &UnitDecl) -> String {
    let names = join(&u.spellings, |v| v.as_str().to_string());
    match &u.definition {
        Some((n, unit)) => format!("(unit {names} = {}[{}])", n.kind, unit_expr(unit)),
        None => format!("(unit {names})"),
    }
}

fn params(ps: &[Param]) -> String {
    join(ps, |p| format!("{}: {}", p.name.as_str(), ty(&p.ty)))
}

fn pattern(p: &Pattern) -> String {
    match p {
        Pattern::Number { negative, text } => {
            format!("{}{}", if *negative { "-" } else { "" }, text)
        }
        Pattern::Text(t) => format!("{t:?}"),
        Pattern::Bool(b) => b.to_string(),
        Pattern::Name(n) => n.as_str().to_string(),
    }
}

pub(crate) fn ty(t: &TypeExpr) -> String {
    match &t.kind {
        TypeKind::Named { name, of: None } => name.as_str().to_string(),
        TypeKind::Named { name, of: Some(of) } => format!("({} {})", name.as_str(), ty(of)),
        TypeKind::Map { key, value } => format!("(Map {} {})", ty(key), ty(value)),
        TypeKind::Quantity(u) => format!("(Quantity {})", unit_expr(u)),
        TypeKind::Money(u) => format!("(Money {})", u.as_str()),
        TypeKind::Record(fields) => format!(
            "(record {})",
            join(fields, |(n, t)| format!("{}: {}", n.as_str(), ty(t)))
        ),
    }
}

pub(crate) fn unit_expr(u: &UnitExpr) -> String {
    let term = |t: &UnitTerm| {
        let mut s = t.name.as_str().to_string();
        if let Some(e) = &t.exponent {
            s.push('^');
            if e.kind.negative {
                s.push('-');
            }
            s.push_str(&e.kind.digits);
        }
        s
    };
    let mut s = term(&u.kind.first);
    for (op, t) in &u.kind.rest {
        s.push(match op {
            UnitOp::Mul => '*',
            UnitOp::Div => '/',
        });
        s.push_str(&term(t));
    }
    s
}

fn binary(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "+",
        BinaryOp::Sub => "-",
        BinaryOp::Mul => "*",
        BinaryOp::Div => "/",
        BinaryOp::IntDiv => "div",
        BinaryOp::Mod => "mod",
        BinaryOp::Pow => "^",
        BinaryOp::And => "and",
        BinaryOp::Or => "or",
        BinaryOp::Implies => "implies",
    }
}

fn compare(op: CompareOp) -> &'static str {
    match op {
        CompareOp::Eq => "=",
        CompareOp::Ne => "!=",
        CompareOp::Lt => "<",
        CompareOp::Le => "<=",
        CompareOp::Gt => ">",
        CompareOp::Ge => ">=",
    }
}

fn binders(bs: &[Binder]) -> String {
    let one = |b: &Binder| {
        let d = match &b.domain {
            Domain::Expr(e) => expr(e),
            Domain::TypeName(t) => t.as_str().to_string(),
        };
        format!("({} in {})", join(&b.names, |n| n.as_str().to_string()), d)
    };
    join(bs, one)
}

fn items<T>(items: &[Item<T>], f: impl Fn(&T) -> String) -> String {
    items
        .iter()
        .map(|i| f(&i.item))
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn expr(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Number(n) => n.to_string(),
        ExprKind::Text(t) => format!("{t:?}"),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Name(n) => n.as_str().to_string(),
        ExprKind::Call { callee, args } => {
            format!("(call {} {})", callee.as_str(), items(args, expr))
        }
        ExprKind::Field { base, field } => format!("(. {} {})", expr(base), field.as_str()),
        ExprKind::Unary { op, arg } => match op {
            UnaryOp::Neg => format!("(neg {})", expr(arg)),
            UnaryOp::Not => format!("(not {})", expr(arg)),
        },
        ExprKind::Binary { op, lhs, rhs } => {
            format!("({} {} {})", binary(op.kind), expr(lhs), expr(rhs))
        }
        // The left-grouped tree it stands for.
        ExprKind::Flat { first, rest } => {
            let mut s = expr(first);
            for l in rest {
                s = format!("({} {} {})", binary(l.op.kind), s, expr(&l.rhs));
            }
            s
        }
        ExprKind::Chain { first, rest } => {
            let mut s = format!("(chain {}", expr(first));
            for l in rest {
                s.push_str(&format!(" {} {}", compare(l.op.kind), expr(&l.rhs)));
            }
            s.push(')');
            s
        }
        ExprKind::Contains {
            collection, item, ..
        } => format!("(contains {} {})", expr(collection), expr(item)),
        ExprKind::List(xs) => format!("[{}]", items(xs, expr)),
        ExprKind::Record(fs) => format!(
            "(record {})",
            items(fs, |(n, v)| format!("{}: {}", n.as_str(), expr(v)))
        ),
        ExprKind::Map(es) => format!(
            "{{{}}}",
            items(es, |(k, v)| format!("{}: {}", expr(k), expr(v)))
        ),
        ExprKind::Range { lo, hi } => format!("(.. {} {})", expr(lo), expr(hi)),
        ExprKind::If {
            cond,
            then,
            otherwise,
        } => format!("(if {} {} {})", expr(cond), expr(then), expr(otherwise)),
        ExprKind::Build {
            item,
            binders: bs,
            filter,
        } => {
            let f = filter
                .as_ref()
                .map(|f| format!(" where {}", expr(f)))
                .unwrap_or_default();
            format!("(build {} {}{})", expr(item), binders(bs), f)
        }
        ExprKind::Quantified {
            kind,
            binders: bs,
            body,
            best,
        } => {
            let k = match kind {
                Quantifier::Find => "find",
                Quantifier::All => "all",
                Quantifier::Some => "some",
                Quantifier::Count => "count",
            };
            let b = best
                .as_ref()
                .map(|(w, e)| {
                    let w = match w {
                        Best::Lowest => "lowest",
                        Best::Highest => "highest",
                    };
                    format!(" {w} {}", expr(e))
                })
                .unwrap_or_default();
            let body = body
                .as_ref()
                .map(|e| format!(" {}", expr(e)))
                .unwrap_or_default();
            format!("({k} {}{body}{b})", binders(bs))
        }
        ExprKind::Repeat(r) => {
            let c = match &r.control {
                RepeatControl::For { name, domain } => format!(
                    "for {}",
                    binders(&[Binder {
                        names: vec![name.clone()],
                        domain: domain.clone()
                    }])
                ),
                RepeatControl::Until(e) => format!("until {}", expr(e)),
            };
            format!(
                "(repeat {} {} {} {})",
                r.state.as_str(),
                expr(&r.start),
                c,
                expr(&r.step)
            )
        }
        ExprKind::Search(s) => {
            let l = s
                .lowest
                .as_ref()
                .map(|e| format!(" lowest {}", expr(e)))
                .unwrap_or_default();
            format!(
                "(search {} {} {}{l} {})",
                s.state.as_str(),
                expr(&s.start),
                expr(&s.goal),
                expr(&s.moves)
            )
        }
        ExprKind::Solve {
            equations,
            unknowns,
            system,
        } => format!(
            "(solve{} [{}] [{}])",
            if *system { "s" } else { "" },
            join(equations, expr),
            join(unknowns, |n| n.as_str().to_string())
        ),
        ExprKind::Differentiate { formula, unknown } => {
            format!("(differentiate {} {})", expr(formula), unknown.as_str())
        }
        ExprKind::With {
            formula,
            symbol,
            value,
        } => format!(
            "(with {} {} {})",
            expr(formula),
            symbol.as_str(),
            expr(value)
        ),
        ExprKind::Estimate(est) => {
            let mut s = format!("(estimate {}", expr(&est.value));
            if let Some(eq) = &est.equation {
                s.push_str(&format!(
                    " = {} for {} in {}",
                    expr(&eq.rhs),
                    eq.unknown.as_str(),
                    expr(&eq.range)
                ));
            }
            if let Some(d) = &est.digits {
                s.push_str(&format!(" to {}", d.kind));
            }
            s.push(')');
            s
        }
        ExprKind::Quantity { number, unit } => format!("{number}[{}]", unit_expr(unit)),
        ExprKind::Convert { value, unit } => format!("(in {} {})", expr(value), unit_expr(unit)),
    }
}

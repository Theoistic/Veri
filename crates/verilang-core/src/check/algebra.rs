//! The forms of algebra: `symbol`, symbols as values, `with`,
//! `solve` and `differentiate` (language-design.md, "Formulas"; grammar.md
//! sections 3 and 4.4; implementation guide sections 6.1 and 6.2).
//!
//! **Symbols.** A name becomes a symbol through `symbol`, or by being the
//! unknown after `for` in `solve`, `differentiate` or `estimate`; such an
//! unknown is a symbol from the start of its statement to the end of the
//! program, so [`Checker::register_unknowns`] runs before each statement is
//! checked. Naming the same symbol in several of these forms is one symbol
//! used several times. A name that is already a value when it would become a
//! symbol is `name_taken`, and so is a later `let`, binder or parameter that
//! takes a symbol's name (`Checker::declare_value` looks among the symbols).
//!
//! **Choices where the documents are silent** (each also noted at its code):
//!
//! - A symbol is visible in `define` bodies too: it stands for itself, as a
//!   named value does, and is not a top-level `let`.
//! - `symbol x` for a name that is already a symbol is `name_taken`, like any
//!   other reuse of a value name.
//! - `f with y = …` where `y` is no symbol: `wrong_type` (`expected Formula,
//!   found …`) at `y` when `y` is a value in scope, `unknown_name` otherwise.
//! - `div` and `mod` take no formula (`wrong_type`), nor does the exponent of
//!   a quantity.

use std::rc::Rc;

use crate::formula::Symbol;
use crate::syntax::ast::{self, CompareOp, Expr, ExprKind, Ident};
use crate::syntax::{Diagnostic, ErrorKind, Span, nearest};
use crate::types::Type;

use super::Checker;
use super::tree::{Algebra, CheckedExpr, CheckedKind};

/// The fill-ins of `math_not_installed`.
const SOLVE_WORD: &str = "solve";
const DIFFERENTIATE_WORD: &str = "differentiate";

impl Checker<'_> {
    /// Whether `name` is a symbol here.
    pub(super) fn is_symbol(&self, name: &str) -> bool {
        self.symbol_spans.contains_key(name)
    }

    /// Makes `name` a symbol from here on. A name that is already a value in
    /// scope or a named value is `name_taken`; a name that is already a
    /// symbol is reported only when `again_is_taken` (a `symbol` statement).
    fn make_symbol(&mut self, name: &Ident, again_is_taken: bool) {
        if let Some(&earlier) = self.symbol_spans.get(&name.name) {
            if again_is_taken {
                self.taken_at_line(name, earlier);
            }
            return;
        }
        if let Some(e) = self.values.first(&name.name) {
            let earlier = e.decl;
            self.taken_at_line(name, earlier);
        } else if let Some((id, _)) = self.types.value_by_name(name.as_str())
            && id.index() < self.types_visible
        {
            match self.value_spans.get(&name.name).copied() {
                Some(earlier) => self.taken_at_line(name, earlier),
                None => self.taken(name, 2),
            }
        }
        self.symbols.push((name.name.clone(), name.span));
        self.symbol_spans.insert(name.name.clone(), name.span);
    }

    /// `symbol a, b`: each name a symbol from here on.
    pub(super) fn symbol_statement(&mut self, names: &[Ident]) -> Vec<Symbol> {
        names
            .iter()
            .map(|n| {
                self.make_symbol(n, true);
                Symbol::new(n.as_str())
            })
            .collect()
    }

    /// Makes the unknowns after `for` in the `solve`, `differentiate` and
    /// `estimate` forms of a statement symbols, before the statement is
    /// checked (grammar.md section 3: "a symbol from the start of its
    /// statement").
    pub(super) fn register_unknowns(&mut self, stmt: &ast::Stmt) {
        let mut names: Vec<Ident> = Vec::new();
        let mut visit = |e: &Expr| collect_unknowns(e, &mut names);
        match stmt {
            ast::Stmt::Let { value, .. } => visit(value),
            ast::Stmt::Define(d) => match &d.body {
                ast::DefineBody::Expr(e) => visit(e),
                ast::DefineBody::Clauses { whens, otherwise } => {
                    whens.iter().for_each(|w| visit(&w.value));
                    if let Some(e) = otherwise {
                        visit(e);
                    }
                }
            },
            ast::Stmt::Check(e) | ast::Stmt::Answer(e) | ast::Stmt::Prove(e) => visit(e),
            ast::Stmt::Type(_) | ast::Stmt::Symbol(_) | ast::Stmt::Unit(_) | ast::Stmt::Tool(_) => {
            }
        }
        for n in &names {
            self.make_symbol(n, false);
        }
    }

    /// A symbol used as a value.
    pub(super) fn symbol_value(&self, name: &str) -> (CheckedKind, Type) {
        (
            CheckedKind::Algebra(Box::new(Algebra::Symbol(Symbol::new(name)))),
            Type::Formula,
        )
    }

    /// `wrong_type` unless the expression is a formula or a number.
    fn expect_formula(&mut self, e: &CheckedExpr) {
        if !(e.ty.is_numeric() || matches!(e.ty, Type::Formula | Type::Any)) {
            self.wrong_type(&Type::Formula, &e.ty, e.span);
        }
    }

    /// `math_not_installed` for `word` at `at` when the scope has no
    /// mathematics library.
    fn need_math(&mut self, word: &str, at: Span) {
        if !self.scope.math {
            self.report(Diagnostic::at(ErrorKind::MathNotInstalled, at, &[word]));
        }
    }

    /// `formula with NAME = value`.
    pub(super) fn with_kind(
        &mut self,
        formula: &Expr,
        symbol: &Ident,
        value: &Expr,
    ) -> (CheckedKind, Type) {
        let formula = self.expr(formula);
        self.expect_formula(&formula);
        if !self.is_symbol(symbol.as_str()) {
            let in_scope = self.values.last(&symbol.name).map(|e| e.ty.clone());
            match in_scope {
                Some(ty) => self.wrong_type(&Type::Formula, &ty, symbol.span),
                None => {
                    let candidates: Vec<Rc<str>> =
                        self.symbols.iter().map(|(s, _)| s.clone()).collect();
                    let mut d =
                        Diagnostic::at(ErrorKind::UnknownName, symbol.span, &[symbol.as_str()]);
                    if let Some(near) = nearest(symbol.as_str(), candidates.iter().map(|s| &**s)) {
                        d = d.hint(0, &[near]);
                    }
                    self.report(d);
                }
            }
        }
        let value = self.expr(value);
        self.expect_formula(&value);
        (
            CheckedKind::Algebra(Box::new(Algebra::With {
                formula,
                symbol: Symbol::new(symbol.as_str()),
                symbol_span: symbol.span,
                value,
            })),
            Type::Formula,
        )
    }

    /// `solve rel for x`, `solve [rel, …] for [x, …]`.
    pub(super) fn solve_kind(
        &mut self,
        e: &Expr,
        equations: &[Expr],
        unknowns: &[Ident],
        system: bool,
    ) -> (CheckedKind, Type) {
        self.need_math(SOLVE_WORD, e.span);
        let mut relations = Vec::with_capacity(equations.len());
        for eq in equations {
            let rel = self.expr(eq);
            if let CheckedKind::Chain { first, links } = &rel.kind {
                self.expect_formula(first);
                for link in links {
                    self.expect_formula(&link.rhs);
                    if link.op == CompareOp::Ne {
                        // The grammar's `relation` has no `!=`; the parser
                        // never gives one.
                        self.wrong_type(&Type::Formula, &Type::Bool, link.op_span);
                    }
                }
            }
            relations.push(rel);
        }
        let unknowns = unknowns.iter().map(|u| Symbol::new(u.as_str())).collect();
        (
            CheckedKind::Algebra(Box::new(Algebra::Solve {
                relations,
                unknowns,
                system,
            })),
            Type::Solutions,
        )
    }

    /// `differentiate formula for x`.
    pub(super) fn transform_kind(
        &mut self,
        name: &Ident,
        args: &[ast::Item<Expr>],
    ) -> (CheckedKind, Type) {
        self.need_math(name.as_str(), name.span);
        let [arg] = args else {
            self.report(Diagnostic::at(
                ErrorKind::WrongArgumentCount,
                name.span,
                &[name.as_str(), "1", &args.len().to_string()],
            ));
            return (CheckedKind::Invalid, Type::Any);
        };
        let formula = self.expr(&arg.item);
        self.expect_formula(&formula);
        (
            CheckedKind::Algebra(Box::new(Algebra::Transform {
                formula,
                partial: name.as_str() == "partial_fractions",
            })),
            Type::Formula,
        )
    }

    pub(super) fn differentiate_kind(
        &mut self,
        e: &Expr,
        formula: &Expr,
        unknown: &Ident,
    ) -> (CheckedKind, Type) {
        self.need_math(DIFFERENTIATE_WORD, e.span);
        let formula = self.expr(formula);
        self.expect_formula(&formula);
        (
            CheckedKind::Algebra(Box::new(Algebra::Differentiate {
                formula,
                unknown: Symbol::new(unknown.as_str()),
            })),
            Type::Formula,
        )
    }
}

/// The unknowns after `for` in the `solve`, `differentiate` and `estimate`
/// forms inside `e`, in written order. The recursion follows the depth of the
/// syntax tree, which the parser bounds.
fn collect_unknowns(e: &Expr, out: &mut Vec<Ident>) {
    match &e.kind {
        ExprKind::Solve { unknowns, .. } => out.extend(unknowns.iter().cloned()),
        ExprKind::Differentiate { unknown, .. } => out.push(unknown.clone()),
        ExprKind::Estimate(est) => {
            if let Some(eq) = &est.equation {
                out.push(eq.unknown.clone());
            }
        }
        _ => {}
    }
    super::tree::each_child(e, &mut |c| collect_unknowns(c, out));
}

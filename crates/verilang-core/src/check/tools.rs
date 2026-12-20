//! Tool calls against declarations; tool statements against the host's
//! tools. Calls of every kind are checked here, against a tool's declaration,
//! a definition's signature or the library's forms, and so are the values a
//! definition returns.

use std::rc::Rc;

use crate::library::{CallProblem, check_literals, resolve_call, whole_literal_problem};
use crate::syntax::ast::{self, Expr, Ident, ToolSignature};
use crate::syntax::{Diagnostic, ErrorKind, Span, nearest};
use crate::types::{Accept, Type, accepts, common};
use crate::value::Value;

use super::tree::{Arg, Call, Callee, CheckedExpr, CheckedKind, Returned, RunCheck, ToolId, When};
use super::{Checker, DefineSig};

impl Checker<'_> {
    /// A `tool` statement in the first pass: the name must be free, and the
    /// host must have declared a tool of that name with the same parameter
    /// types and result type (grammar.md section 3). The error points at
    /// the statement keyword.
    pub(super) fn declare_tool(&mut self, sig: &ToolSignature, stmt: Span) -> Option<ToolId> {
        if !self.function_name_free(&sig.name, true) {
            return None;
        }
        self.tool_stmts.insert(sig.name.name.clone(), sig.name.span);
        let params: Vec<Type> = sig.params.iter().map(|p| self.resolve(&p.ty)).collect();
        let result = self.resolve(&sig.result);
        let found = self
            .scope
            .tools
            .iter()
            .enumerate()
            .find(|(_, t)| t.name() == sig.name.as_str());
        let Some((index, host)) = found else {
            self.report(Diagnostic::at(
                ErrorKind::ToolMismatch,
                stmt,
                &[sig.name.as_str()],
            ));
            return None;
        };
        let unresolved = params
            .iter()
            .chain([&result])
            .any(|t| matches!(t, Type::Any));
        let same = params.len() == host.params.len()
            && params.iter().zip(&host.params).all(|(a, (_, b))| a == b)
            && result == host.result;
        if !same && !unresolved {
            let written = host.written();
            self.report(
                Diagnostic::at(ErrorKind::ToolMismatch, stmt, &[])
                    .message(1, &[sig.name.as_str(), &written]),
            );
            return None;
        }
        u32::try_from(index).ok().map(ToolId)
    }

    /// A call: of a definition, a host tool or a library function, looked up
    /// in that order among the function names.
    pub(super) fn call(
        &mut self,
        e: &Expr,
        callee: &Ident,
        args: &[ast::Item<Expr>],
    ) -> (CheckedKind, Type) {
        // The arguments are checked in this small frame; the rest has a
        // frame of its own that is not on the stack while they nest
        // (guide section 3.2).
        if matches!(callee.as_str(), "factor" | "partial_fractions") {
            return self.transform_kind(callee, args);
        }
        let args: Vec<CheckedExpr> = args.iter().map(|a| self.expr(&a.item)).collect();
        self.call_checked(e, callee, args)
    }

    /// [`Self::call`] once its arguments are checked.
    #[inline(never)]
    fn call_checked(
        &mut self,
        e: &Expr,
        callee: &Ident,
        args: Vec<CheckedExpr>,
    ) -> (CheckedKind, Type) {
        let name = callee.as_str();
        let (callee_kind, checks, ty) = if let Some(&id) = self.define_names.get(name) {
            self.note_define_call(id.0 as usize);
            let sig = self.defines.get(id.0 as usize).cloned();
            match sig {
                Some(sig) => {
                    let (checks, ty) = self.signature_call(callee, &args, &sig);
                    (Some(Callee::Define(id)), checks, ty)
                }
                None => (None, Vec::new(), Type::Any),
            }
        } else if let Some((index, tool)) = self
            .scope
            .tools
            .iter()
            .enumerate()
            .find(|(_, t)| t.name() == name)
        {
            self.note_tool_call();
            let sig = DefineSig {
                name: tool.signature.name.clone(),
                params: tool.params.clone(),
                result: tool.result.clone(),
            };
            let (checks, ty) = self.signature_call(callee, &args, &sig);
            let id = u32::try_from(index).ok().map(|i| Callee::Tool(ToolId(i)));
            (id, checks, ty)
        } else if crate::library::is_library_function(name) {
            self.library_call(e, callee, &args)
        } else {
            let candidates = self.function_candidates();
            let mut d = Diagnostic::at(ErrorKind::UnknownFunction, callee.span, &[name]);
            if let Some(alias) = crate::syntax::function_alias(name) {
                d = d.hint_text(alias_hint(alias, e));
            } else if let Some(near) =
                crate::syntax::nearest_spelling(name, candidates.iter().map(|s| &**s))
            {
                d = d.hint(0, &[near]);
            }
            self.report(d);
            (None, Vec::new(), Type::Any)
        };
        let Some(callee_kind) = callee_kind else {
            return (CheckedKind::Invalid, ty);
        };
        let args = args
            .into_iter()
            .zip(
                checks
                    .into_iter()
                    .chain(std::iter::repeat_with(|| RunCheck::none(Type::Any))),
            )
            .map(|(expr, check)| Arg { expr, check })
            .collect();
        (
            CheckedKind::Call(Box::new(Call {
                callee: callee_kind,
                name: callee.clone(),
                args,
            })),
            ty,
        )
    }

    /// Records that the body being checked calls a tool, or reads the
    /// clock: the definition can reach a tool.
    fn note_tool_call(&mut self) {
        if let Some(d) = self.current_define
            && let Some(mark) = self.calls_tool.get_mut(d)
        {
            *mark = true;
        }
    }

    /// Records that the body being checked calls definition `id`.
    fn note_define_call(&mut self, id: usize) {
        if let Some(d) = self.current_define
            && let Some(callees) = self.calls.get_mut(d)
        {
            callees.insert(id);
        }
    }

    /// A call against a signature with typed parameters: a definition's or a
    /// tool's. Errors point at the function name.
    fn signature_call(
        &mut self,
        callee: &Ident,
        args: &[CheckedExpr],
        sig: &DefineSig,
    ) -> (Vec<RunCheck>, Type) {
        let name = callee.as_str();
        if args.len() != sig.params.len() {
            let (n, m) = (sig.params.len().to_string(), args.len().to_string());
            self.report(Diagnostic::at(
                ErrorKind::WrongArgumentCount,
                callee.span,
                &[name, &n, &m],
            ));
            return (Vec::new(), sig.result.clone());
        }
        let mut checks = Vec::with_capacity(args.len());
        let mut reported = false;
        for (arg, (_, expected)) in args.iter().zip(&sig.params) {
            let accept = accepts(expected, &arg.ty);
            if !reported {
                if accept == Accept::No {
                    self.wrong_type(expected, &arg.ty, callee.span);
                    reported = true;
                } else if let Some(lit) = arg.literal()
                    && let Some(p) = whole_literal_problem(name, expected, &lit, &self.types)
                {
                    self.report(p.diagnostic(callee.span, &[]));
                    reported = true;
                }
            }
            checks.push(RunCheck {
                accept: if accept == Accept::No {
                    Accept::Yes
                } else {
                    accept
                },
                expected: expected.clone(),
            });
        }
        (checks, sig.result.clone())
    }

    /// A call of a library function: overload resolution, then the checks
    /// of literal arguments. A call of `today` or `now` reads the host's
    /// clock: it is treated as a tool call (the definition around it can
    /// reach a tool), and with no clock it is `no_clock`.
    fn library_call(
        &mut self,
        e: &Expr,
        callee: &Ident,
        args: &[CheckedExpr],
    ) -> (Option<Callee>, Vec<RunCheck>, Type) {
        let name = callee.as_str();
        let types: Vec<Type> = args.iter().map(|a| a.ty.clone()).collect();
        let resolved = resolve_call(name, &types, &self.types, self.in_estimate);
        let chosen = match resolved {
            Some(Ok(chosen)) => chosen,
            Some(Err(problem)) => {
                self.call_problem(e, callee, problem);
                return (None, Vec::new(), Type::Any);
            }
            None => return (None, Vec::new(), Type::Any),
        };
        // Inside `estimate` the functions the table marks `inside_estimate`
        // take and give numbers approximately, so `sqrt(2)` there is no
        // `no_exact_root`: their literal arguments are not pre-checked, and
        // the math engine reports what has no value (`sqrt(-1)`) at run time.
        let approximate = self.in_estimate
            && crate::library::FUNCTIONS
                .get(chosen.row)
                .is_some_and(|f| f.inside_estimate);
        let literals: Vec<Option<Value>> = args.iter().map(CheckedExpr::literal).collect();
        if !approximate && let Some(p) = check_literals(chosen.row, &literals, &self.types) {
            let spans: Vec<Span> = args.iter().map(|a| a.span).collect();
            let mut p = p.written_as(&crate::syntax::print_expr(e));
            // The hint of `missing_key` shows the arguments as written, as
            // the evaluator's does.
            if p.kind == ErrorKind::MissingKey
                && let Some((_, fills)) = &mut p.hint
                && fills.is_empty()
            {
                *fills = args.iter().map(CheckedExpr::print).collect();
            }
            self.report(p.diagnostic(callee.span, &spans));
        }
        if crate::library::FUNCTIONS
            .get(chosen.row)
            .is_some_and(|f| f.clock)
        {
            self.note_tool_call();
            if !self.scope.clock {
                self.report(Diagnostic::at(ErrorKind::NoClock, callee.span, &[name]).hint(0, &[]));
            }
        }
        let checks = chosen
            .args
            .into_iter()
            .map(|(expected, accept)| RunCheck { accept, expected })
            .collect();
        (
            Some(Callee::Library {
                row: chosen.row,
                overload: chosen.overload,
            }),
            checks,
            chosen.result,
        )
    }

    fn call_problem(&mut self, e: &Expr, callee: &Ident, problem: CallProblem) {
        let name = callee.as_str();
        let at = callee.span;
        match problem {
            CallProblem::WrongCount { message, counts } => {
                let counts: Vec<String> = counts.iter().map(usize::to_string).collect();
                let mut fills: Vec<&str> = vec![name];
                fills.extend(counts.iter().map(String::as_str));
                self.report(
                    Diagnostic::at(ErrorKind::WrongArgumentCount, at, &[]).message(message, &fills),
                );
            }
            CallProblem::WrongType { expected, found } => {
                let d = Diagnostic::at(ErrorKind::WrongType, at, &[&expected, &found]);
                self.report(wrong_argument_hint(d, name, &found, e));
            }
            CallProblem::NotOrdered(t) => {
                let w = t.written(&self.types);
                self.report(Diagnostic::at(ErrorKind::NotComparable, at, &[&w]));
            }
            CallProblem::NotANumber => {
                let printed = crate::syntax::print_expr(e);
                self.report(
                    Diagnostic::at(ErrorKind::NotANumberHere, at, &[&printed]).hint(0, &[&printed]),
                );
            }
            CallProblem::LaterStage => {
                // No form of the table waits for a later stage.
                let mut d = Diagnostic::at(ErrorKind::Internal, at, &[]).hint(0, &[]);
                d.message = format!("{}: {name} is not delivered", d.message);
                self.report(d);
            }
        }
    }

    // -- What a definition returns --------------------------------------------

    /// A value the definition returns: its type must be accepted as the
    /// result type, with a check when the value is returned if needed, and a
    /// literal is checked now.
    pub(super) fn returned(&mut self, e: &Expr, sig: &DefineSig) -> Returned {
        let expr = self.expr(e);
        let accept = accepts(&sig.result, &expr.ty);
        if accept == Accept::No {
            let result = sig.result.clone();
            self.mismatch(&result, &expr.ty, expr.span);
        } else if let Some(lit) = expr.literal()
            && let Some(p) =
                whole_literal_problem(sig.name.as_str(), &sig.result, &lit, &self.types)
        {
            self.report(p.diagnostic(expr.span, &[]));
        }
        Returned {
            expr,
            check: RunCheck {
                accept: if accept == Accept::No {
                    Accept::Yes
                } else {
                    accept
                },
                expected: sig.result.clone(),
            },
        }
    }

    /// `when NAME is pattern: value`: `NAME` is a parameter (otherwise
    /// `unknown_name`), and the pattern is a value of its type.
    pub(super) fn when_clause(&mut self, w: &ast::WhenClause, sig: &DefineSig) -> Option<When> {
        let param = sig.params.iter().position(|(n, _)| *n == w.param);
        let pattern = self.pattern(&w.pattern);
        let value = self.returned(&w.value, sig);
        let Some(param) = param else {
            let mut d = Diagnostic::at(ErrorKind::UnknownName, w.param.span, &[w.param.as_str()]);
            if let Some(near) =
                nearest(w.param.as_str(), sig.params.iter().map(|(n, _)| n.as_str()))
            {
                d = d.hint(0, &[near]);
            }
            self.report(d);
            return None;
        };
        let (pattern, pattern_ty) = pattern?;
        let param_ty = sig.params.get(param).map_or(Type::Any, |(_, t)| t.clone());
        if !matches!(param_ty, Type::Any) && common(&param_ty, &pattern_ty).is_none() {
            self.mismatch(&param_ty, &pattern_ty, w.pattern.span);
        } else if let Some(p) =
            whole_literal_problem(w.param.as_str(), &param_ty, &pattern, &self.types)
        {
            // A number the parameter can never be: `when n is -1` or
            // `when n is 0.5` for a `Nat`.
            self.report(p.diagnostic(w.pattern.span, &[]));
        }
        Some(When {
            param,
            pattern,
            pattern_span: w.pattern.span,
            value,
        })
    }

    /// A pattern's value and type.
    fn pattern(&mut self, p: &ast::Node<ast::Pattern>) -> Option<(Value, Type)> {
        match &p.kind {
            ast::Pattern::Number { negative, text } => {
                let n = self.number(text, p.span)?;
                let n = if *negative { n.neg() } else { n };
                let ty = if n.is_whole() {
                    Type::Int
                } else {
                    Type::Number
                };
                Some((Value::Number(n), ty))
            }
            ast::Pattern::Text(t) => Some((Value::Text(Rc::from(&**t)), Type::Text)),
            ast::Pattern::Bool(b) => Some((Value::Bool(*b), Type::Bool)),
            ast::Pattern::Name(id) => {
                let (ty, pos) = self.pattern_name(id)?;
                Some((Value::Named(ty, pos), Type::Named(ty)))
            }
        }
    }
}

/// The hint of a row of `FUNCTION_ALIASES` for the call `e`. Only `range`
/// fills anything in: the range its arguments give, counted as Python
/// counts, so `range(1, 10)` gives `1..9`; `a..b` for any other arguments.
fn alias_hint(alias: &crate::syntax::FunctionAlias, e: &Expr) -> String {
    let printed: Vec<String> = match &e.kind {
        ast::ExprKind::Call { args, .. } => args
            .iter()
            .map(|a| crate::syntax::print_expr(&a.item))
            .collect(),
        _ => Vec::new(),
    };
    let below = |hi: &str| match hi.parse::<i64>().ok().and_then(|n| n.checked_sub(1)) {
        Some(n) => n.to_string(),
        None => format!("{hi} - 1"),
    };
    let range = match printed.as_slice() {
        [hi] => format!("0..{}", below(hi)),
        [lo, hi] => format!("{lo}..{}", below(hi)),
        _ => "a..b".to_string(),
    };
    alias.filled(&[&range])
}

/// The functions that take a list, to which a program often gives a text.
const LIST_FUNCTIONS: &[&str] = &["tally", "sort", "unique", "distinct"];

/// The hint of `wrong_type` for an argument of the call `e` to `name` of
/// type `found`: a text where a list is expected, or the result of `solve`.
fn wrong_argument_hint(d: Diagnostic, name: &str, found: &str, e: &Expr) -> Diagnostic {
    let first = match &e.kind {
        ast::ExprKind::Call { args, .. } => {
            args.first().map(|a| crate::syntax::print_expr(&a.item))
        }
        _ => None,
    };
    let Some(first) = first else {
        return d;
    };
    if found == "Text" && LIST_FUNCTIONS.contains(&name) {
        d.hint(1, &[&first])
    } else if found == "Solutions" {
        d.hint(2, &[&first])
    } else {
        d
    }
}

/// The hint `did you mean: …` of `expected`.
const EXPECTED_DID_YOU_MEAN: usize = 4;

/// A reading error at a capitalised word directly followed by `(` whose
/// lower-case form is a library function, as in `Sum([1, 2])`, gets the
/// hint `did you mean: sum`. The parser cannot give it, since the library
/// is not known there. Any other error is returned as it is.
pub fn reading_hint(d: Diagnostic, source: &str) -> Diagnostic {
    if d.kind != ErrorKind::Expected || d.suggestion.is_some() {
        return d;
    }
    let Some(span) = d.span else {
        return d;
    };
    let rest = source.get(span.start as usize..).unwrap_or("");
    let len = rest
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count();
    let word = rest.get(..len).unwrap_or("");
    let called = rest.get(len..).is_some_and(|r| r.starts_with('('));
    if !called || !word.starts_with(|c: char| c.is_ascii_uppercase()) {
        return d;
    }
    let lower = word.to_ascii_lowercase();
    if crate::library::is_library_function(&lower) {
        d.hint(EXPECTED_DID_YOU_MEAN, &[&lower])
    } else {
        d
    }
}

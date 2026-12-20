//! The checker: resolves every name to a slot and types every expression.
//!
//! [`check`] takes a parsed program and what the host set up ([`Scope`]) and
//! gives a [`CheckedProgram`] (see `tree` for its frames and nodes), or the
//! one error to report.
//!
//! **Which error.** The checker looks at the whole program and reports the
//! error with the earliest position (output.md section 5); an error with no
//! place (`no_output`) only when there is no other. To get there it keeps
//! going after an error, giving the expression that failed the type
//! [`Type::Any`], which is accepted everywhere, so one mistake does not cause
//! others.
//!
//! **Two passes.** The first registers, in program order, the `type` and
//! `unit` statements and the signatures of every `define` and `tool`
//! statement, so that a body can call any function of the program. The
//! second checks the statements in order; a named value is visible only after
//! its `type` statement, a `let` only after its statement.
//!
//! **Choices where the documents are silent**, each also noted at its code:
//!
//! - `name_taken` points at the name declared again; for a host tool that the
//!   program did not state with a `tool` statement it reads `… is built in`.
//! - `unknown_field` fills in the expression before the dot in its canonical
//!   print (`s has no field c`) and points at the field name.
//! - `function_as_value` fills its hint with the parameter names of the first
//!   form: `call it with brackets: sum(xs)`.
//! - `wrong_type` writes a whole-number literal's type as `Int` (grammar.md
//!   section 3: a whole-number literal has the type `Int`); errors about a
//!   call's arguments point at the function name, as the corpus does.
//! - A type that is not one of the forms of grammar.md section 4.5 with
//!   meaning (`List` without `of`, `Number of Text`, `Money in km`) is
//!   `unknown_type` with the type as written and no hint.
//! - A domain whose type is not a range, list, set or text is `wrong_type`
//!   with `Range` as the expected type.
//! - The arithmetic types: `+`, `-`, `*`, `/`, `mod` and `^` on numbers give
//!   `Number`, `div` gives `Int`, `count` gives `Int`, and `-` before a
//!   whole-number literal is that literal, an `Int`.
//! - The state of `repeat` and `search` has the type of its start value with
//!   every `Int` and `Nat` in it widened to `Number`, so that a step such as
//!   `2 * s - 3` fits it. An unknown item type in it (a start of `[]` or
//!   `{}`) is filled in from the step's type and the step checked again,
//!   while later re-checks leave fewer unknown item types; a state type that
//!   does not settle so, such as that of `repeat s from [] for i in 1..3:
//!   [s]`, is `wrong_type` at the step.
//!
//! - The arithmetic of formulas: `+`, `-`, `*`, `/` and `^` with a formula
//!   operand and a number or formula operand give `Formula`; a formula with a
//!   quantity is taken as a number (turned into one when the program runs).
//!   `=`, `!=` and the order comparisons take a formula and a number or two
//!   formulas.
//!
//! The forms of algebra are in `algebra.rs`, with their own choices.

mod algebra;
mod infer;
mod resolve;
mod tools;
mod tree;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_errors;
#[cfg(test)]
mod validate;

pub use tools::reading_hint;
pub use tree::{
    Algebra, Arg, Binder, Bound, Call, Callee, CheckedDefine, CheckedExpr, CheckedKind,
    CheckedProgram, CheckedStmt, CheckedStmtKind, DefineBody, DefineId, Domain, Estimate,
    EstimateEquation, FlatStep, Link, Origin, Param, RANGE_WHAT, Repeat, RepeatControl, Returned,
    RunCheck, Search, Slot, ToolId, When,
};

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::budget::Limits;
use crate::host::ToolDecl;
use crate::library::{DeclaredBy, UnitRegistry};
use crate::syntax::ast::{self, Ident, TypeExpr};
use crate::syntax::{Diagnostic, ErrorKind, Span, line_column};
use crate::types::{Type, TypeId, Types};

/// What the host set up for a program: units, tools, whether the
/// mathematics library is installed, whether there is a clock, and the
/// limits.
#[derive(Clone, Debug)]
pub struct Scope {
    /// The units: built in, then the host's.
    pub units: UnitRegistry,
    /// The host's tools, in the order declared. [`ToolId`] indexes this.
    pub tools: Vec<ToolDecl>,
    /// Whether the mathematics library is installed (`estimate` needs it).
    pub math: bool,
    /// Whether the host set a clock (`today()` and `now()` need one).
    pub clock: bool,
    /// The limits; number literals are converted with
    /// [`Limits::number_digits`].
    pub limits: Limits,
}

impl Scope {
    /// The built-in units, no tools, no mathematics library, no clock.
    pub fn new(limits: Limits) -> Scope {
        Scope {
            units: UnitRegistry::new(),
            tools: Vec::new(),
            math: false,
            clock: false,
            limits,
        }
    }
}

impl Default for Scope {
    fn default() -> Scope {
        Scope::new(Limits::DEFAULT)
    }
}

/// Checks a parsed program. `source` is the program text the spans point
/// into; messages that name a line (`… is already defined at line L`) count
/// lines in it.
///
/// Never panics, on any program the parser accepts.
pub fn check(
    program: &ast::Program,
    source: &str,
    scope: &Scope,
) -> Result<CheckedProgram, Diagnostic> {
    let tree = Rc::new(program.clone());
    let mut c = Checker::new(scope, source, tree.clone());
    c.declarations(program);
    let statements = c.statements(program);
    c.mark_tool_reach();
    if let Some(d) = c.first_error() {
        return Err(d);
    }
    Ok(CheckedProgram {
        statements,
        defines: c.checked_defines.into_iter().flatten().collect(),
        tools: scope.tools.clone(),
        types: c.types,
        units: c.units,
        frame_size: c.next_slot,
        tree,
    })
}

/// Resolves a type as written against the built-in types and `units`: what a
/// host tool's signature needs. The first error, if any.
pub fn resolve_type(ty: &TypeExpr, units: &UnitRegistry) -> Result<Type, Diagnostic> {
    let types = Types::new();
    let cx = resolve::TypeCx {
        types: &types,
        visible: u32::try_from(types.all().len()).unwrap_or(u32::MAX),
        units,
        source: None,
    };
    let mut errors = Vec::new();
    let t = resolve::resolve_type(ty, &cx, &mut errors);
    match errors
        .into_iter()
        .min_by_key(|d| d.span.map_or(u32::MAX, |s| s.start))
    {
        Some(d) => Err(d),
        None => Ok(t),
    }
}

/// The signature of a `define`, registered in the first pass.
#[derive(Clone, Debug)]
pub(super) struct DefineSig {
    pub(super) name: Ident,
    pub(super) params: Vec<(Ident, Type)>,
    pub(super) result: Type,
}

/// A value name in scope.
#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub(super) name: Rc<str>,
    pub(super) slot: Slot,
    pub(super) ty: Type,
    pub(super) decl: Span,
}

/// The value names in scope, in declaration order, with an index by name so
/// that a lookup does not walk every name (a program of many `let`s).
#[derive(Clone, Debug, Default)]
pub(super) struct Values {
    entries: Vec<Entry>,
    /// The positions in `entries` of each name, in rising order.
    by_name: BTreeMap<Rc<str>, Vec<usize>>,
}

impl Values {
    /// Adds a name at the end.
    pub(super) fn push(&mut self, e: Entry) {
        self.by_name
            .entry(e.name.clone())
            .or_default()
            .push(self.entries.len());
        self.entries.push(e);
    }

    /// How many names are in scope.
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Keeps the first `n` names.
    pub(super) fn truncate(&mut self, n: usize) {
        while self.entries.len() > n {
            let Some(e) = self.entries.pop() else {
                break;
            };
            if let Some(positions) = self.by_name.get_mut(&e.name) {
                positions.pop();
                if positions.is_empty() {
                    self.by_name.remove(&e.name);
                }
            }
        }
    }

    /// The first name in scope called `name`.
    pub(super) fn first(&self, name: &str) -> Option<&Entry> {
        let i = *self.by_name.get(name)?.first()?;
        self.entries.get(i)
    }

    /// The last name in scope called `name`.
    pub(super) fn last(&self, name: &str) -> Option<&Entry> {
        let i = *self.by_name.get(name)?.last()?;
        self.entries.get(i)
    }

    /// The names in declaration order.
    pub(super) fn iter(&self) -> std::slice::Iter<'_, Entry> {
        self.entries.iter()
    }
}

/// The state of one check.
pub(super) struct Checker<'a> {
    pub(super) scope: &'a Scope,
    pub(super) source: &'a str,
    pub(super) tree: Rc<ast::Program>,
    pub(super) types: Types,
    /// Named types with an id below this are visible.
    pub(super) types_visible: u32,
    /// Where each program type's name was declared, by name.
    pub(super) type_spans: BTreeMap<Rc<str>, Span>,
    /// Where each program named value was declared, by name.
    pub(super) value_spans: BTreeMap<Rc<str>, Span>,
    pub(super) units: UnitRegistry,
    /// Errors found, each with the position that orders it.
    pub(super) errors: Vec<(u32, Diagnostic)>,
    pub(super) defines: Vec<DefineSig>,
    pub(super) define_names: BTreeMap<Rc<str>, DefineId>,
    pub(super) checked_defines: Vec<Option<CheckedDefine>>,
    /// Program `tool` statements, by name, with the name's span.
    pub(super) tool_stmts: BTreeMap<Rc<str>, Span>,
    /// The value names in scope, outermost first.
    pub(super) values: Values,
    /// The next free slot of the current frame.
    pub(super) next_slot: u32,
    /// The definition whose body is being checked.
    pub(super) current_define: Option<usize>,
    /// For each definition, the definitions its body calls.
    pub(super) calls: Vec<BTreeSet<usize>>,
    /// For each definition, whether its body calls a tool, or reads the
    /// clock with `today()` or `now()`, which counts as a tool call.
    pub(super) calls_tool: Vec<bool>,
    /// Symbols, from their statement on: those of `symbol` statements and
    /// the unknowns after `for` (`algebra.rs`), each with where it was
    /// first declared.
    pub(super) symbols: Vec<(Rc<str>, Span)>,
    /// The same symbols by name, for lookups.
    pub(super) symbol_spans: BTreeMap<Rc<str>, Span>,
    /// True while checking the whole expression of an `answer`.
    pub(super) estimate_ok: bool,
    /// True inside an `estimate`.
    pub(super) in_estimate: bool,
    /// How many times the step of a `repeat` or `search` was checked again
    /// with a filled-in state type, in the whole program.
    pub(super) state_rechecks: u32,
    /// For each statement of the first pass: the type or tool it declared.
    type_ids: Vec<Option<TypeId>>,
    tool_ids: Vec<Option<ToolId>>,
}

impl<'a> Checker<'a> {
    fn new(scope: &'a Scope, source: &'a str, tree: Rc<ast::Program>) -> Checker<'a> {
        let types = Types::new();
        let builtin = u32::try_from(types.all().len()).unwrap_or(u32::MAX);
        Checker {
            scope,
            source,
            tree,
            types,
            types_visible: builtin,
            type_spans: BTreeMap::new(),
            value_spans: BTreeMap::new(),
            units: scope.units.clone(),
            errors: Vec::new(),
            defines: Vec::new(),
            define_names: BTreeMap::new(),
            checked_defines: Vec::new(),
            tool_stmts: BTreeMap::new(),
            values: Values::default(),
            next_slot: 0,
            current_define: None,
            calls: Vec::new(),
            calls_tool: Vec::new(),
            symbols: Vec::new(),
            symbol_spans: BTreeMap::new(),
            estimate_ok: false,
            in_estimate: false,
            state_rechecks: 0,
            type_ids: Vec::new(),
            tool_ids: Vec::new(),
        }
    }

    // -- Errors ---------------------------------------------------------------

    /// Records an error, ordered by its place.
    pub(super) fn report(&mut self, d: Diagnostic) {
        let key = d.span.map_or(u32::MAX, |s| s.start);
        self.errors.push((key, d));
    }

    /// Records an error with no place, ordered as if it were at `at`.
    pub(super) fn report_ordered(&mut self, at: Span, d: Diagnostic) {
        self.errors.push((at.start, d));
    }

    /// The error with the earliest position; of two at one position, the
    /// one found first.
    fn first_error(&mut self) -> Option<Diagnostic> {
        let mut best: Option<usize> = None;
        for (i, (key, _)) in self.errors.iter().enumerate() {
            let better = match best.and_then(|b| self.errors.get(b)) {
                Some((k, _)) => key < k,
                None => true,
            };
            if better {
                best = Some(i);
            }
        }
        let i = best?;
        if i < self.errors.len() {
            Some(self.errors.swap_remove(i).1)
        } else {
            None
        }
    }

    /// The line of a place, as `name_taken` writes it.
    pub(super) fn line(&self, span: Span) -> String {
        line_column(self.source, span.start).0.to_string()
    }

    /// `name_taken`: `… is already defined at line L`, at `at`.
    pub(super) fn taken_at_line(&mut self, name: &Ident, earlier: Span) {
        let line = self.line(earlier);
        self.report(
            Diagnostic::at(ErrorKind::NameTaken, name.span, &[])
                .message(0, &[name.as_str(), &line])
                .hint(0, &[]),
        );
    }

    /// `name_taken` with message `n` (1: a library function, 2: built in).
    pub(super) fn taken(&mut self, name: &Ident, n: usize) {
        self.report(
            Diagnostic::at(ErrorKind::NameTaken, name.span, &[])
                .message(n, &[name.as_str()])
                .hint(0, &[]),
        );
    }

    // -- Pass 1: declarations -------------------------------------------------

    fn declarations(&mut self, program: &ast::Program) {
        for st in &program.statements {
            let span = st.stmt.span;
            let mut type_id = None;
            let mut tool_id = None;
            match &st.stmt.kind {
                ast::Stmt::Type(decl) => {
                    type_id = self.declare_type(decl);
                    self.types_visible = u32::try_from(self.types.all().len()).unwrap_or(u32::MAX);
                }
                ast::Stmt::Unit(decl) => {
                    let by = DeclaredBy::Program {
                        source: self.source,
                    };
                    let digits = self.scope.limits.number_digits;
                    if let Err(e) = self.units.declare(decl, by, digits) {
                        self.report(e.diagnostic(span));
                    }
                }
                ast::Stmt::Define(d) => self.declare_define(d),
                ast::Stmt::Tool(sig) => tool_id = self.declare_tool(sig, span),
                ast::Stmt::Let { .. }
                | ast::Stmt::Symbol(_)
                | ast::Stmt::Check(_)
                | ast::Stmt::Answer(_)
                | ast::Stmt::Prove(_) => {}
            }
            self.type_ids.push(type_id);
            self.tool_ids.push(tool_id);
        }
        self.types_visible = u32::try_from(Types::new().all().len()).unwrap_or(u32::MAX);
    }

    fn declare_type(&mut self, decl: &ast::TypeDecl) -> Option<TypeId> {
        let name = &decl.name;
        if resolve::builtin_type_names().contains(&name.as_str()) {
            self.taken(name, 2);
            return None;
        }
        if let Some(&earlier) = self.type_spans.get(&name.name) {
            self.taken_at_line(name, earlier);
            return None;
        }
        let mut ok = true;
        // The first place each value name of this type was written.
        let mut written: BTreeMap<&str, Span> = BTreeMap::new();
        for v in &decl.values {
            if crate::types::WEEKDAYS.contains(&v.as_str()) {
                self.taken(v, 2);
                ok = false;
            } else if let Some(&earlier) = self.value_spans.get(&v.name) {
                self.taken_at_line(v, earlier);
                ok = false;
            } else if let Some(&earlier) = written.get(v.as_str()) {
                self.taken_at_line(v, earlier);
                ok = false;
            }
            written.entry(v.as_str()).or_insert(v.span);
        }
        if !ok {
            return None;
        }
        let values: Vec<&str> = decl.values.iter().map(Ident::as_str).collect();
        let id = self.types.declare(name.as_str(), &values).ok()?;
        self.type_spans.insert(name.name.clone(), name.span);
        for v in &decl.values {
            self.value_spans.insert(v.name.clone(), v.span);
        }
        Some(id)
    }

    fn declare_define(&mut self, d: &ast::Define) {
        let free = self.function_name_free(&d.name, false);
        let mut params = Vec::with_capacity(d.params.len());
        for p in &d.params {
            let t = self.resolve(&p.ty);
            params.push((p.name.clone(), t));
        }
        let result = self.resolve(&d.result);
        let id = DefineId(u32::try_from(self.defines.len()).unwrap_or(u32::MAX));
        if free {
            self.define_names.insert(d.name.name.clone(), id);
        }
        self.defines.push(DefineSig {
            name: d.name.clone(),
            params,
            result,
        });
        self.calls.push(BTreeSet::new());
        self.calls_tool.push(false);
        self.checked_defines.push(None);
    }

    /// Whether a `define` (`tool` false) or `tool` statement may take
    /// `name`; reports `name_taken` when not. A `define` may not take the
    /// name of a host tool either: `… is built in` (a choice; the documents
    /// give no wording for it).
    pub(super) fn function_name_free(&mut self, name: &Ident, tool: bool) -> bool {
        if crate::library::is_library_function(name.as_str()) {
            self.taken(name, 1);
            return false;
        }
        let earlier_define = self
            .define_names
            .get(&name.name)
            .and_then(|id| self.defines.get(id.0 as usize))
            .map(|d| d.name.span);
        if let Some(earlier) = earlier_define.or_else(|| self.tool_stmts.get(&name.name).copied()) {
            self.taken_at_line(name, earlier);
            return false;
        }
        if !tool && self.scope.tools.iter().any(|t| t.name() == name.as_str()) {
            self.taken(name, 2);
            return false;
        }
        true
    }

    /// Resolves a type at the current position.
    pub(super) fn resolve(&mut self, ty: &TypeExpr) -> Type {
        let cx = resolve::TypeCx {
            types: &self.types,
            visible: self.types_visible,
            units: &self.units,
            source: Some(self.source),
        };
        let mut errors = Vec::new();
        let t = resolve::resolve_type(ty, &cx, &mut errors);
        for d in errors {
            if d.kind == ErrorKind::Internal {
                self.report_ordered(ty.span, d);
            } else {
                self.report(d);
            }
        }
        t
    }

    // -- Pass 2: statements ---------------------------------------------------

    fn statements(&mut self, program: &ast::Program) -> Vec<CheckedStmt> {
        let mut out = Vec::with_capacity(program.statements.len());
        let mut answer: Option<Span> = None;
        let mut outputs = 0usize;
        let (mut checks, mut proves) = (0u32, 0u32);
        let mut defines = 0usize;
        for (i, st) in program.statements.iter().enumerate() {
            let span = st.stmt.span;
            self.register_unknowns(&st.stmt.kind);
            let kind = match &st.stmt.kind {
                ast::Stmt::Let { name, value } => {
                    let value = self.expr(value);
                    let slot = self.declare_value(name, value.ty.clone());
                    Some(CheckedStmtKind::Let {
                        name: name.clone(),
                        slot,
                        value,
                    })
                }
                ast::Stmt::Define(d) => {
                    let id = defines;
                    defines += 1;
                    self.define_body(id, d, span);
                    Some(CheckedStmtKind::Define(DefineId(
                        u32::try_from(id).unwrap_or(u32::MAX),
                    )))
                }
                ast::Stmt::Type(decl) => {
                    self.type_statement(decl);
                    let id = self.type_ids.get(i).copied().flatten();
                    if let Some(id) = id {
                        self.types_visible = id.index().saturating_add(1);
                    }
                    id.map(CheckedStmtKind::Type)
                }
                ast::Stmt::Symbol(names) => {
                    Some(CheckedStmtKind::Symbol(self.symbol_statement(names)))
                }
                ast::Stmt::Unit(_) => Some(CheckedStmtKind::Unit),
                ast::Stmt::Tool(_) => self
                    .tool_ids
                    .get(i)
                    .copied()
                    .flatten()
                    .map(CheckedStmtKind::Tool),
                ast::Stmt::Check(cond) => {
                    outputs += 1;
                    checks = checks.saturating_add(1);
                    let cond = self.expr(cond);
                    self.expect_bool(&cond);
                    Some(CheckedStmtKind::Check { n: checks, cond })
                }
                ast::Stmt::Answer(value) => {
                    outputs += 1;
                    if answer.is_some() {
                        self.report(Diagnostic::at(ErrorKind::AnswerCount, span, &[]));
                    }
                    answer = Some(span);
                    self.estimate_ok = true;
                    let value = self.expr(value);
                    self.estimate_ok = false;
                    Some(CheckedStmtKind::Answer(value))
                }
                ast::Stmt::Prove(claim) => {
                    outputs += 1;
                    proves = proves.saturating_add(1);
                    let claim = self.claim(claim);
                    Some(CheckedStmtKind::Prove { n: proves, claim })
                }
            };
            if let Some(kind) = kind {
                out.push(CheckedStmt { kind, span });
            }
        }
        if outputs == 0 {
            self.report(Diagnostic::nowhere(ErrorKind::NoOutput, &[]).hint(0, &[]));
        }
        out
    }

    /// A `type` statement in the second pass: its named values must not take
    /// a value name already in scope.
    fn type_statement(&mut self, decl: &ast::TypeDecl) {
        for v in &decl.values {
            let earlier = self
                .values
                .first(&v.name)
                .map(|e| e.decl)
                .or_else(|| self.symbol_spans.get(&v.name).copied());
            if let Some(earlier) = earlier {
                self.taken_at_line(v, earlier);
            }
        }
    }

    /// The body of definition `id`, in a frame of its own.
    fn define_body(&mut self, id: usize, d: &ast::Define, span: Span) {
        let Some(sig) = self.defines.get(id).cloned() else {
            return;
        };
        let saved_values = std::mem::take(&mut self.values);
        let saved_slot = std::mem::replace(&mut self.next_slot, 0);
        let saved_define = self.current_define.replace(id);
        let mut params = Vec::with_capacity(sig.params.len());
        for (name, ty) in &sig.params {
            let slot = self.declare_value(name, ty.clone());
            params.push(Param {
                name: name.clone(),
                ty: ty.clone(),
                slot,
            });
        }
        let body = match &d.body {
            ast::DefineBody::Expr(e) => DefineBody::Expr(self.returned(e, &sig)),
            ast::DefineBody::Clauses { whens, otherwise } => {
                let mut checked = Vec::with_capacity(whens.len());
                for w in whens {
                    if let Some(when) = self.when_clause(w, &sig) {
                        self.when_again(&checked, &when, &sig);
                        checked.push(when);
                    }
                }
                let otherwise = otherwise.as_ref().map(|e| self.returned(e, &sig));
                DefineBody::Clauses {
                    whens: checked,
                    otherwise,
                }
            }
        };
        let frame_size = self.next_slot;
        self.values = saved_values;
        self.next_slot = saved_slot;
        self.current_define = saved_define;
        if let Some(slot) = self.checked_defines.get_mut(id) {
            *slot = Some(CheckedDefine {
                name: sig.name.clone(),
                span,
                params,
                result: sig.result.clone(),
                body,
                frame_size,
                reaches_tool: false,
            });
        }
    }

    /// `invalid_argument` for a `when` clause whose parameter and pattern an
    /// earlier clause already has, so that it could never be chosen:
    /// `n needs different when patterns, found 0 twice`.
    fn when_again(&mut self, earlier: &[When], when: &When, sig: &DefineSig) {
        if earlier
            .iter()
            .any(|e| e.param == when.param && e.pattern == when.pattern)
        {
            let printed = when.pattern.full_text(&self.types);
            let name = sig.params.get(when.param).map_or("", |(n, _)| n.as_str());
            self.report(
                Diagnostic::at(ErrorKind::InvalidArgument, when.pattern_span, &[]).message(
                    0,
                    &[name, "different when patterns", &format!("{printed} twice")],
                ),
            );
        }
    }

    /// The marks of section 6.1: a definition can reach a tool when its body
    /// calls one, or calls a definition so marked; repeated until no mark is
    /// added.
    fn mark_tool_reach(&mut self) {
        let mut marked = self.calls_tool.clone();
        loop {
            let mut changed = false;
            for (i, callees) in self.calls.iter().enumerate() {
                if marked.get(i).copied().unwrap_or(true) {
                    continue;
                }
                if callees
                    .iter()
                    .any(|&c| marked.get(c).copied().unwrap_or(false))
                {
                    if let Some(m) = marked.get_mut(i) {
                        *m = true;
                    }
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for (def, mark) in self.checked_defines.iter_mut().zip(marked) {
            if let Some(def) = def {
                def.reaches_tool = mark;
            }
        }
    }
}

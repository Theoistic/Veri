//! Names, scopes and nearest-name suggestions; types as written.

use std::rc::Rc;

use crate::library::{Dimension, KINDS, forms, library_names};
use crate::syntax::ast::{self, Ident, TypeExpr, TypeKind};
use crate::syntax::{Diagnostic, ErrorKind, Span, line_column, nearest, print_type};
use crate::types::{Type, TypeId, Types, WEEKDAYS};

use super::tree::{CheckedKind, Slot};
use super::{Checker, Entry};

/// The built-in type names of grammar.md section 4.5, then the kind names of
/// units.md section 2 from the kind table: the names no `type` statement may
/// declare, and the candidates of `unknown_type`'s suggestion before the
/// program's own.
pub(super) fn builtin_type_names() -> Vec<&'static str> {
    let mut names = vec![
        "Number",
        "Nat",
        "Int",
        "Text",
        "Bool",
        "Formula",
        "Date",
        "Time",
        "Moment",
        "Offset",
        "Weekday",
        "Solutions",
        "List",
        "Set",
        "Map",
        "Quantity",
        "Money",
    ];
    for row in KINDS {
        if !row.type_name.contains(' ') && !names.contains(&row.type_name) {
            names.push(row.type_name);
        }
    }
    names
}

/// What a type is resolved against.
pub(super) struct TypeCx<'b> {
    pub(super) types: &'b Types,
    /// Named types with an id below this are visible.
    pub(super) visible: u32,
    pub(super) units: &'b crate::library::UnitRegistry,
    /// The program text, for the line in `name_taken`; `None` for a host's
    /// signature, which is one line.
    pub(super) source: Option<&'b str>,
}

impl TypeCx<'_> {
    fn named(&self, name: &str) -> Option<TypeId> {
        self.types
            .by_name(name)
            .filter(|id| id.index() < self.visible)
    }
}

/// `unknown_type` for a form with no meaning, written as the program wrote
/// it, with no hint (a choice: the documents have no error for these).
fn no_such_form(ty: &TypeExpr) -> Diagnostic {
    Diagnostic::at(ErrorKind::UnknownType, ty.span, &[&print_type(ty)])
}

/// Resolves a type as written (grammar.md section 4.5). Errors go to
/// `errors`; the type of a part that did not resolve is [`Type::Any`].
pub(super) fn resolve_type(ty: &TypeExpr, cx: &TypeCx<'_>, errors: &mut Vec<Diagnostic>) -> Type {
    match &ty.kind {
        TypeKind::Named { name, of } => {
            let n = name.as_str();
            if let Some(of) = of {
                return match n {
                    "List" => Type::list(resolve_type(of, cx, errors)),
                    "Set" => Type::set(resolve_type(of, cx, errors)),
                    _ => {
                        errors.push(no_such_form(ty));
                        Type::Any
                    }
                };
            }
            let simple = match n {
                "Number" => Some(Type::Number),
                "Nat" => Some(Type::Nat),
                "Int" => Some(Type::Int),
                "Text" => Some(Type::Text),
                "Bool" => Some(Type::Bool),
                "Date" => Some(Type::Date),
                "Time" => Some(Type::Time),
                "Moment" => Some(Type::Moment),
                "Offset" => Some(Type::Offset),
                _ => None,
            };
            if let Some(t) = simple {
                return t;
            }
            match n {
                "Formula" => return Type::Formula,
                "Solutions" => return Type::Solutions,
                _ => {}
            }
            if let Some(d) = Dimension::named(n) {
                return Type::Quantity(d);
            }
            if let Some(id) = cx.named(n) {
                return Type::Named(id);
            }
            if builtin_type_names().contains(&n) {
                // `List`, `Set`, `Map`, `Quantity` or `Money` without its form.
                errors.push(no_such_form(ty));
                return Type::Any;
            }
            let mut candidates: Vec<&str> = builtin_type_names();
            candidates.extend(
                cx.types
                    .all()
                    .iter()
                    .take(cx.visible as usize)
                    .filter(|t| !t.builtin)
                    .map(|t| &*t.name),
            );
            let mut d = Diagnostic::at(ErrorKind::UnknownType, name.span, &[n]);
            if let Some(near) = nearest(n, candidates) {
                d = d.hint(0, &[near]);
            }
            errors.push(d);
            Type::Any
        }
        TypeKind::Map { key, value } => Type::map(
            resolve_type(key, cx, errors),
            resolve_type(value, cx, errors),
        ),
        TypeKind::Quantity(unit) => match cx.units.resolve(unit) {
            Ok((u, _)) => match u.dimension() {
                Ok(d) if d.is_none() => Type::Number,
                Ok(d) => Type::Quantity(d),
                Err(e) => {
                    errors.push(e.diagnostic(unit.span));
                    Type::Any
                }
            },
            Err(e) => {
                errors.push(e.diagnostic(unit.span));
                Type::Any
            }
        },
        TypeKind::Money(code) => match cx.units.money(code.as_str()) {
            Some(d) => Type::Quantity(d),
            None => {
                errors.push(no_such_form(ty));
                Type::Any
            }
        },
        TypeKind::Record(fields) => {
            let mut out: Vec<(Ident, Type)> = Vec::with_capacity(fields.len());
            // The first place each field name was written.
            let mut first: std::collections::BTreeMap<&str, Span> =
                std::collections::BTreeMap::new();
            for (name, fty) in fields {
                if let Some(earlier) = first.get(name.as_str()) {
                    let line = cx
                        .source
                        .map_or(1, |s| line_column(s, earlier.start).0)
                        .to_string();
                    errors.push(
                        Diagnostic::at(ErrorKind::NameTaken, name.span, &[])
                            .message(0, &[name.as_str(), &line])
                            .hint(0, &[]),
                    );
                }
                first.entry(name.as_str()).or_insert(name.span);
                out.push((name.clone(), resolve_type(fty, cx, errors)));
            }
            Type::Record(out.into())
        }
    }
}

impl Checker<'_> {
    /// A slot in the current frame.
    fn fresh_slot(&mut self) -> Slot {
        let s = Slot(self.next_slot);
        self.next_slot = self.next_slot.saturating_add(1);
        s
    }

    /// Where an earlier value of this name was declared, if one is in scope:
    /// `Some(None)` for a built-in one (a weekday).
    fn earlier_value(&self, name: &str) -> Option<Option<Span>> {
        if let Some(e) = self.values.first(name) {
            return Some(Some(e.decl));
        }
        if let Some((id, _)) = self.types.value_by_name(name)
            && id.index() < self.types_visible
        {
            return Some(self.value_spans.get(name).copied());
        }
        if let Some(s) = self.symbol_spans.get(name) {
            return Some(Some(*s));
        }
        None
    }

    /// Declares a value name with a fresh slot. A name already in scope is
    /// `name_taken` (grammar.md section 3: a value name is never reused while
    /// it is in scope); the new name is still declared, so that later uses
    /// do not fail as well.
    pub(super) fn declare_value(&mut self, name: &Ident, ty: Type) -> Slot {
        match self.earlier_value(name.as_str()) {
            Some(Some(earlier)) => self.taken_at_line(name, earlier),
            Some(None) => self.taken(name, 2),
            None => {}
        }
        let slot = self.fresh_slot();
        self.values.push(Entry {
            name: name.name.clone(),
            slot,
            ty,
            decl: name.span,
        });
        slot
    }

    /// Declares the unknown of an `estimate` on an equation, a number inside
    /// the form, with a fresh slot. The name is a symbol already (it is one
    /// from the start of its statement), so only a value in scope is
    /// `name_taken` here; that one was reported when the name became a
    /// symbol.
    pub(super) fn declare_unknown(&mut self, name: &Ident, ty: Type) -> Slot {
        let slot = self.fresh_slot();
        self.values.push(Entry {
            name: name.name.clone(),
            slot,
            ty,
            decl: name.span,
        });
        slot
    }

    /// The number of names in scope, to end a scope with [`Checker::end_scope`].
    pub(super) fn begin_scope(&self) -> usize {
        self.values.len()
    }

    /// Ends the scopes opened since `mark`.
    pub(super) fn end_scope(&mut self, mark: usize) {
        self.values.truncate(mark);
    }

    /// Whether `name` is a value name here: a name in scope, a visible named
    /// value or a symbol. For `unit_or_name`.
    pub(super) fn is_value_name(&self, name: &str) -> bool {
        self.earlier_value(name).is_some()
    }

    /// A name used as a value.
    pub(super) fn value_name(&mut self, id: &Ident) -> (CheckedKind, Type) {
        let n = id.as_str();
        if let Some(e) = self.values.last(n) {
            return (CheckedKind::Local(e.slot), e.ty.clone());
        }
        if let Some((ty, pos)) = self.types.value_by_name(n)
            && ty.index() < self.types_visible
        {
            return (CheckedKind::NamedValue { ty, pos }, Type::Named(ty));
        }
        if self.is_symbol(n) {
            return self.symbol_value(n);
        }
        if let Some(params) = self.function_params(n) {
            self.report(
                Diagnostic::at(ErrorKind::FunctionAsValue, id.span, &[n]).hint(0, &[n, &params]),
            );
            return (CheckedKind::Invalid, Type::Any);
        }
        let candidates = self.value_candidates();
        let mut d = Diagnostic::at(ErrorKind::UnknownName, id.span, &[n]);
        if let Some(near) = nearest(n, candidates.iter().map(|s| &**s)) {
            d = d.hint(0, &[near]);
        }
        self.report(d);
        (CheckedKind::Invalid, Type::Any)
    }

    /// The value names visible here, in declaration order: the weekdays, then
    /// the program's named values and the names in scope by where they were
    /// declared.
    pub(super) fn value_candidates(&self) -> Vec<Rc<str>> {
        let mut out: Vec<Rc<str>> = WEEKDAYS.iter().map(|d| Rc::from(*d)).collect();
        let mut declared: Vec<(u32, Rc<str>)> = Vec::new();
        for t in self.types.all().iter().take(self.types_visible as usize) {
            if t.builtin {
                continue;
            }
            for v in &t.values {
                let at = self.value_spans.get(v).map_or(0, |s| s.start);
                declared.push((at, v.clone()));
            }
        }
        for e in self.values.iter() {
            declared.push((e.decl.start, e.name.clone()));
        }
        declared.sort_by_key(|(at, _)| *at);
        out.extend(declared.into_iter().map(|(_, n)| n));
        out
    }

    /// The parameter names of a function's first form, joined with `, `, if
    /// `name` is a function: the fill of `function_as_value`'s hint.
    pub(super) fn function_params(&self, name: &str) -> Option<String> {
        let joined = |ps: &[(Ident, Type)]| {
            ps.iter()
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        if let Some(id) = self.define_names.get(name) {
            return self.defines.get(id.0 as usize).map(|d| joined(&d.params));
        }
        if let Some(t) = self.scope.tools.iter().find(|t| t.name() == name) {
            return Some(joined(&t.params));
        }
        forms(name).next().map(|s| s.parameter_names())
    }

    /// Every function name, in declaration order: the library's, the
    /// program's definitions, the host's tools.
    pub(super) fn function_candidates(&self) -> Vec<Rc<str>> {
        let mut out: Vec<Rc<str>> = library_names().into_iter().map(Rc::from).collect();
        out.extend(self.defines.iter().map(|d| d.name.name.clone()));
        out.extend(self.scope.tools.iter().map(|t| Rc::from(t.name())));
        out
    }

    /// The span of `word` (an operator such as `..` or the word `in`) in the
    /// text between `from` and `to`, skipping comments; an empty span at
    /// `from` if it is not found.
    pub(super) fn find_word(&self, from: u32, to: u32, word: &str) -> Span {
        let bytes = self.source.as_bytes();
        let w = word.as_bytes();
        let end = (to as usize).min(bytes.len());
        let mut i = from as usize;
        let is_name = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        while i < end {
            if bytes.get(i..i + 2) == Some(b"--") {
                while i < end && bytes.get(i) != Some(&b'\n') {
                    i += 1;
                }
                continue;
            }
            if bytes.get(i..i + w.len()) == Some(w) {
                let alpha = w.first().is_some_and(|b| b.is_ascii_alphabetic());
                let before_ok = !alpha || i == 0 || !bytes.get(i - 1).copied().is_some_and(is_name);
                let after_ok = !alpha || !bytes.get(i + w.len()).copied().is_some_and(is_name);
                if before_ok && after_ok {
                    let start = u32::try_from(i).unwrap_or(from);
                    let len = u32::try_from(w.len()).unwrap_or(0);
                    return Span::new(start, start.saturating_add(len));
                }
            }
            i += 1;
        }
        Span::at(from)
    }

    /// A named value used as a `when` pattern.
    pub(super) fn pattern_name(&mut self, id: &Ident) -> Option<(TypeId, u32)> {
        if let Some((ty, pos)) = self.types.value_by_name(id.as_str())
            && ty.index() < self.types_visible
        {
            return Some((ty, pos));
        }
        let mut candidates: Vec<Rc<str>> = Vec::new();
        for t in self.types.all().iter().take(self.types_visible as usize) {
            candidates.extend(t.values.iter().cloned());
        }
        let mut d = Diagnostic::at(ErrorKind::UnknownName, id.span, &[id.as_str()]);
        if let Some(near) = nearest(id.as_str(), candidates.iter().map(|s| &**s)) {
            d = d.hint(0, &[near]);
        }
        self.report(d);
        None
    }

    /// The type name of a binder domain: its type, or an error.
    pub(super) fn domain_type(&mut self, name: &Ident) -> Type {
        let ty: TypeExpr = ast::Node::new(
            TypeKind::Named {
                name: name.clone(),
                of: None,
            },
            name.span,
        );
        self.resolve(&ty)
    }
}

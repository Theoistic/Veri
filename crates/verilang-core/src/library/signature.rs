//! The library's signatures as data the checker can use, and overload
//! resolution among the forms of one name.
//!
//! The signatures are read once from the `signature` and `gives` texts of
//! [`FUNCTIONS`]; nothing here lists the functions a second time. A form is
//! named by the pair the evaluator dispatches on: its row in [`FUNCTIONS`] and
//! its overload, the position of the row among the rows of its name.
//!
//! How library.md's notation is read (library.md section 1):
//!
//! - `T`, `K` and `V` stand for any type. One letter is one type within a
//!   call; two arguments for one letter are taken at their common type
//!   ([`common`]), so `min(1, 2.5)` is a `Number`.
//! - `Whole` is a `Number` checked to be whole; as a result it is `Int`.
//! - `Quantity` (only in rows stated in the Notes column) is a quantity of any
//!   one kind; a result written `Quantity` has the kind of the argument.
//! - `name(a, b, …)` takes two or more arguments of one type `T`.
//! - A range is accepted wherever a list of whole numbers is.
//!
//! **Choices where the documents are silent** (each also noted at its code):
//! the forms of `min`, `max` and `sort` need a type with an order, which the
//! signature text cannot say, so [`ORDERED`] names them; an unfilled letter in
//! the expected type of a `wrong_type` message is written as library.md writes
//! it (`expected List of T, found Int`), and `Whole` as `Number`; a name with
//! three or more argument counts, such as `time` (1, 2 or 3), is described by
//! its fewest and most: `time takes 1 or 3 arguments, found 4`.

use std::sync::OnceLock;

use crate::syntax::Delivery;
use crate::types::{Accept, Type, TypeId, Types, accepts, common, has_order};

use super::table::{FUNCTIONS, Function};
use super::unit::{BaseKind, Dimension};
use crate::syntax::Span;
use crate::syntax::ast::Ident;

/// The forms whose type letter must have an order (library.md sections 2 and
/// 4: "any type with an order"). The signature texts cannot say this.
pub const ORDERED: &[&str] = &["min", "max", "sort"];

/// A type as a library signature writes it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SigType {
    /// `Number`: any number.
    Number,
    /// `Whole`: a number checked to be whole; as a result, `Int`.
    Whole,
    /// `Int`, as in the result of `tally`.
    Int,
    /// `Text`.
    Text,
    /// `Bool`.
    Bool,
    /// `Date`.
    Date,
    /// `Time`.
    Time,
    /// `Moment`.
    Moment,
    /// `Offset`.
    Offset,
    /// `Weekday`.
    Weekday,
    /// `Formula`: algebra.
    Formula,
    /// `Solutions`: algebra.
    Solutions,
    /// `Quantity`: a quantity of any one kind.
    Quantity,
    /// `Duration`: a quantity of the kind duration.
    Duration,
    /// `(name: X, …)`: a record with these fields, in this order.
    Record(Vec<(&'static str, SigType)>),
    /// `T`, `K` or `V`.
    Var(TypeVar),
    /// `List of X`.
    List(Box<SigType>),
    /// `Set of X`.
    Set(Box<SigType>),
    /// `Map of K to V`.
    Map(Box<SigType>, Box<SigType>),
}

/// The letters that stand for any type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TypeVar {
    /// `T`
    T,
    /// `K`
    K,
    /// `V`
    V,
}

/// One form of a library function, read from its row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    /// The row in [`FUNCTIONS`].
    pub row: usize,
    /// The position of the row among the rows of its name, from 0.
    pub overload: usize,
    /// The function's name.
    pub name: &'static str,
    /// The parameters with their names. For a form written `name(a, b, …)`
    /// these are `a` and `b`, both `T`, and [`Signature::variadic`] is true.
    pub params: Vec<(&'static str, SigType)>,
    /// True for `name(a, b, …)`: two or more arguments of the type of the
    /// parameters.
    pub variadic: bool,
    /// The result.
    pub gives: SigType,
    /// The milestone or stage that delivers the form.
    pub delivery: Delivery,
    /// True for the functions usable inside `estimate`.
    pub inside_estimate: bool,
}

impl Signature {
    /// The row of the table this form was read from.
    pub fn function(&self) -> Option<&'static Function> {
        FUNCTIONS.get(self.row)
    }

    /// Whether the form takes `n` arguments.
    pub fn takes(&self, n: usize) -> bool {
        if self.variadic {
            n >= self.params.len()
        } else {
            n == self.params.len()
        }
    }

    /// Whether a later release delivers the form. Every form of the table
    /// is delivered by algebra or earlier, so none is held back now.
    pub fn is_later_stage(&self) -> bool {
        !matches!(
            self.delivery,
            Delivery::Milestone1 | Delivery::Milestone2 | Delivery::Algebra
        )
    }

    /// Whether every parameter is a `Formula`: `sin`, `cos`, `exp`, `log`,
    /// `expand`, `simplify`.
    fn formula_only(&self) -> bool {
        !self.params.is_empty() && self.params.iter().all(|(_, t)| *t == SigType::Formula)
    }

    /// The parameter names joined with `, `, as a hint shows the call:
    /// `xs`, `a, b, …`.
    pub fn parameter_names(&self) -> String {
        let mut names: Vec<&str> = self.params.iter().map(|(n, _)| *n).collect();
        if self.variadic {
            names.push("…");
        }
        names.join(", ")
    }
}

/// Every form of every library function, read once from [`FUNCTIONS`]. A
/// row whose text cannot be read is left out; a unit test checks that every
/// row is read.
pub fn signatures() -> &'static [Signature] {
    static SIGNATURES: OnceLock<Vec<Signature>> = OnceLock::new();
    SIGNATURES.get_or_init(|| {
        let mut out = Vec::with_capacity(FUNCTIONS.len());
        for (row, f) in FUNCTIONS.iter().enumerate() {
            let overload = FUNCTIONS.get(..row).map_or(0, |before| {
                before.iter().filter(|g| g.name == f.name).count()
            });
            if let Some(sig) = read_signature(row, overload, f) {
                out.push(sig);
            }
        }
        out
    })
}

/// The forms of `name`, in table order.
pub fn forms(name: &str) -> impl Iterator<Item = &'static Signature> {
    signatures().iter().filter(move |s| s.name == name)
}

/// Whether `name` is a library function.
pub fn is_library_function(name: &str) -> bool {
    FUNCTIONS.iter().any(|f| f.name == name)
}

/// The names of the library functions, each once, in table order: the
/// candidates of a nearest-name suggestion.
pub fn library_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = Vec::new();
    for f in FUNCTIONS {
        if !names.contains(&f.name) {
            names.push(f.name);
        }
    }
    names
}

fn read_signature(row: usize, overload: usize, f: &'static Function) -> Option<Signature> {
    let inner = f
        .signature
        .strip_prefix(f.name)?
        .strip_prefix('(')?
        .strip_suffix(')')?;
    let mut params = Vec::new();
    let mut variadic = false;
    if !inner.trim().is_empty() {
        for part in inner.split(", ") {
            let part = part.trim();
            if part == "…" {
                variadic = true;
                continue;
            }
            match part.split_once(": ") {
                Some((name, ty)) => params.push((name, read_type(ty)?)),
                // `min(a, b, …)`: names without types are of one type `T`.
                None => params.push((part, SigType::Var(TypeVar::T))),
            }
        }
    }
    Some(Signature {
        row,
        overload,
        name: f.name,
        params,
        variadic,
        gives: read_type(f.gives)?,
        delivery: f.delivery,
        inside_estimate: f.inside_estimate,
    })
}

/// Reads a type as the table writes it: `Number`, `List of List of T`,
/// `Map of K to V`.
fn read_type(text: &'static str) -> Option<SigType> {
    if let Some(fields) = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        let mut out = Vec::new();
        for field in fields.split(", ") {
            let (name, ty) = field.split_once(": ")?;
            out.push((name, read_type(ty)?));
        }
        return Some(SigType::Record(out));
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let (ty, rest) = read_words(&words)?;
    rest.is_empty().then_some(ty)
}

fn read_words<'a>(words: &'a [&'a str]) -> Option<(SigType, &'a [&'a str])> {
    let (first, rest) = words.split_first()?;
    let simple = match *first {
        "Number" => Some(SigType::Number),
        "Whole" => Some(SigType::Whole),
        "Int" => Some(SigType::Int),
        "Text" => Some(SigType::Text),
        "Bool" => Some(SigType::Bool),
        "Date" => Some(SigType::Date),
        "Time" => Some(SigType::Time),
        "Moment" => Some(SigType::Moment),
        "Offset" => Some(SigType::Offset),
        "Weekday" => Some(SigType::Weekday),
        "Formula" => Some(SigType::Formula),
        "Solutions" => Some(SigType::Solutions),
        "Quantity" => Some(SigType::Quantity),
        "Duration" => Some(SigType::Duration),
        "T" => Some(SigType::Var(TypeVar::T)),
        "K" => Some(SigType::Var(TypeVar::K)),
        "V" => Some(SigType::Var(TypeVar::V)),
        _ => None,
    };
    if let Some(t) = simple {
        return Some((t, rest));
    }
    match (*first, rest.split_first()) {
        ("List", Some((&"of", rest))) => {
            let (item, rest) = read_words(rest)?;
            Some((SigType::List(Box::new(item)), rest))
        }
        ("Set", Some((&"of", rest))) => {
            let (item, rest) = read_words(rest)?;
            Some((SigType::Set(Box::new(item)), rest))
        }
        ("Map", Some((&"of", rest))) => {
            let (key, rest) = read_words(rest)?;
            let rest = rest.strip_prefix(&["to"])?;
            let (value, rest) = read_words(rest)?;
            Some((SigType::Map(Box::new(key), Box::new(value)), rest))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Overload resolution
// ---------------------------------------------------------------------------

/// The form a call resolved to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    /// The row in [`FUNCTIONS`].
    pub row: usize,
    /// The overload: the position of the row among the rows of its name.
    pub overload: usize,
    /// The type of the result.
    pub result: Type,
    /// For each argument, the type it is taken at and whether it must be
    /// checked when the call is made: [`Accept::CheckWhole`] for a `Number`
    /// given where `Whole` is expected (the expected type is then `Int`).
    pub args: Vec<(Type, Accept)>,
}

/// Why a call to a library function does not check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallProblem {
    /// `wrong_argument_count`, with the message number and its fill-ins:
    /// 0 `… takes N arguments, found M`, 1 `… takes N or M arguments, found
    /// K`, 2 `… takes at least N arguments, found K`.
    WrongCount {
        /// The message number.
        message: usize,
        /// The fill-ins after the name.
        counts: Vec<usize>,
    },
    /// `wrong_type`: `expected …, found …`.
    WrongType {
        /// The expected type, written.
        expected: String,
        /// The type found, written.
        found: String,
    },
    /// `not_comparable`: a form that needs an order got a type without one.
    NotOrdered(Type),
    /// `not_a_number_here`: `sin`, `cos`, `exp` or `log` turned into a number
    /// outside `estimate`.
    NotANumber,
    /// A form that a later release delivers; no row of the table has one.
    LaterStage,
}

/// The letters and the kind bound so far while a call is resolved.
#[derive(Clone, Debug, Default)]
struct Bindings {
    vars: [Option<Type>; 3],
    kind: Option<Dimension>,
}

impl Bindings {
    fn var(&self, v: TypeVar) -> Option<&Type> {
        self.vars.get(v as usize).and_then(|t| t.as_ref())
    }

    fn set_var(&mut self, v: TypeVar, t: Type) {
        if let Some(slot) = self.vars.get_mut(v as usize) {
            *slot = Some(t);
        }
    }
}

/// Resolves a call of the library function `name` with arguments of types
/// `args`. `None` when `name` is not a library function. Inside `estimate`,
/// the functions usable there take one number and give a number.
pub fn resolve_call(
    name: &str,
    args: &[Type],
    types: &Types,
    inside_estimate: bool,
) -> Option<Result<Chosen, CallProblem>> {
    let all: Vec<&Signature> = forms(name).collect();
    let first = *all.first()?;
    if inside_estimate && first.inside_estimate {
        return Some(estimate_form(first, args, types));
    }
    let delivered: Vec<&Signature> = all
        .iter()
        .copied()
        .filter(|s| !s.is_later_stage())
        .collect();
    if delivered.is_empty() {
        return Some(Err(CallProblem::LaterStage));
    }
    // `sin(1)` outside `estimate` asks for a number that has no exact value
    // (language-design.md, "Checker"): `sin`, `cos`, `exp` and `log` have only
    // their formula forms, which a number is accepted by, but a call whose
    // arguments are all numbers would be a number.
    let numeric = !args.is_empty()
        && args
            .iter()
            .all(|a| a.is_numeric() || matches!(a, Type::Any));
    if name != "exp"
        && first.inside_estimate
        && numeric
        && delivered.iter().all(|s| s.formula_only())
    {
        return Some(Err(CallProblem::NotANumber));
    }
    let candidates: Vec<&Signature> = delivered
        .iter()
        .copied()
        .filter(|s| s.takes(args.len()))
        .collect();
    if candidates.is_empty() {
        return Some(Err(wrong_count(&delivered, args.len())));
    }
    // A formula is accepted where a number is needed, turned into a number
    // when the call is made; a form that takes the formula as it is wins, so
    // `sqrt(f)` and `abs(f)` keep their formula forms (implementation guide
    // section 6.2).
    let mut first_failure: Option<CallProblem> = None;
    for loose in [false, true] {
        for sig in &candidates {
            match try_form(sig, args, types, loose) {
                Ok(chosen) => return Some(Ok(chosen)),
                Err(problem) => {
                    if first_failure.is_none() {
                        first_failure = Some(problem);
                    }
                }
            }
        }
    }
    Some(Err(first_failure.unwrap_or(CallProblem::LaterStage)))
}

/// The form inside `estimate`: one number in, a number out.
fn estimate_form(sig: &Signature, args: &[Type], types: &Types) -> Result<Chosen, CallProblem> {
    if args.len() != 1 {
        return Err(CallProblem::WrongCount {
            message: 0,
            counts: vec![1, args.len()],
        });
    }
    let found = args.first().cloned().unwrap_or(Type::Any);
    let accept = accepts(&Type::Number, &found);
    if !accept.is_accepted() {
        return Err(CallProblem::WrongType {
            expected: Type::Number.written(types),
            found: found.written(types),
        });
    }
    Ok(Chosen {
        row: sig.row,
        overload: sig.overload,
        result: Type::Number,
        args: vec![(Type::Number, Accept::Yes)],
    })
}

/// `wrong_argument_count` for the forms of one name.
fn wrong_count(forms: &[&Signature], found: usize) -> CallProblem {
    let mut fixed: Vec<usize> = forms
        .iter()
        .filter(|s| !s.variadic)
        .map(|s| s.params.len())
        .collect();
    fixed.sort_unstable();
    fixed.dedup();
    let at_least = forms
        .iter()
        .filter(|s| s.variadic)
        .map(|s| s.params.len())
        .min();
    if let Some(v) = at_least {
        let least = fixed.first().map_or(v, |&f| f.min(v));
        return CallProblem::WrongCount {
            message: 2,
            counts: vec![least, found],
        };
    }
    match fixed.as_slice() {
        [one] => CallProblem::WrongCount {
            message: 0,
            counts: vec![*one, found],
        },
        // Two counts, or (a choice: the documents have no wording for
        // three) the fewest and the most of three or more.
        [lo, .., hi] => CallProblem::WrongCount {
            message: 1,
            counts: vec![*lo, *hi, found],
        },
        [] => CallProblem::WrongCount {
            message: 0,
            counts: vec![0, found],
        },
    }
}

/// Tries one form against the argument types.
fn try_form(
    sig: &Signature,
    args: &[Type],
    types: &Types,
    loose: bool,
) -> Result<Chosen, CallProblem> {
    let mut b = Bindings::default();
    let mut checks = Vec::with_capacity(args.len());
    for (i, found) in args.iter().enumerate() {
        let param = if sig.variadic {
            sig.params
                .get(i)
                .or_else(|| sig.params.last())
                .map(|(_, t)| t)
        } else {
            sig.params.get(i).map(|(_, t)| t)
        };
        let Some(param) = param else {
            return Err(CallProblem::LaterStage);
        };
        match unify(param, found, &mut b, loose) {
            Some(accept) => checks.push((param, accept)),
            None => {
                return Err(CallProblem::WrongType {
                    expected: written(param, &b, types),
                    found: found.written(types),
                });
            }
        }
    }
    if ORDERED.contains(&sig.name)
        && let Some(t) = b.var(TypeVar::T)
        && !has_order(t)
    {
        return Err(CallProblem::NotOrdered(t.clone()));
    }
    let args = checks
        .into_iter()
        .map(|(param, accept)| (instantiate(param, &b), accept))
        .collect();
    let mut result = instantiate(&sig.gives, &b);
    // `sqrt(q: Quantity)` halves the kind's powers: `Length` for `Area`; a
    // kind with an odd power has no root (library.md section 2).
    if sig.name == "sqrt"
        && let Type::Quantity(d) = &result
    {
        let Some(half) = d.half() else {
            return Err(CallProblem::WrongType {
                expected: Type::Number.written(types),
                found: result.written(types),
            });
        };
        result = Type::Quantity(half);
    }
    Ok(Chosen {
        row: sig.row,
        overload: sig.overload,
        result,
        args,
    })
}

/// Whether a value of type `found` fits `param`, binding letters and the
/// kind as it goes. `None` when it does not fit; otherwise the run-time
/// check the argument needs. With `loose`, a formula fits where a number is
/// needed ([`Accept::CheckNumber`]).
fn unify(param: &SigType, found: &Type, b: &mut Bindings, loose: bool) -> Option<Accept> {
    if matches!(found, Type::Any) {
        return Some(Accept::Yes);
    }
    if loose
        && *found == Type::Formula
        && matches!(param, SigType::Number | SigType::Whole | SigType::Int)
    {
        return Some(Accept::CheckNumber);
    }
    let exact = |t: Type| (accepts(&t, found) == Accept::Yes).then_some(Accept::Yes);
    match param {
        SigType::Number => exact(Type::Number),
        SigType::Int => match accepts(&Type::Int, found) {
            Accept::No | Accept::CheckNumber => None,
            a => Some(a),
        },
        SigType::Whole => match found {
            Type::Int | Type::Nat => Some(Accept::Yes),
            Type::Number => Some(Accept::CheckWhole),
            _ => None,
        },
        SigType::Text => exact(Type::Text),
        SigType::Bool => exact(Type::Bool),
        SigType::Date => exact(Type::Date),
        SigType::Time => exact(Type::Time),
        SigType::Moment => exact(Type::Moment),
        SigType::Offset => exact(Type::Offset),
        SigType::Weekday => exact(Type::Named(TypeId::WEEKDAY)),
        // A number is accepted where a formula is expected (guide section 6.2).
        SigType::Formula => exact(Type::Formula),
        SigType::Solutions => exact(Type::Solutions),
        SigType::Quantity => match found {
            Type::Quantity(d) => match &b.kind {
                Some(k) if k != d => None,
                _ => {
                    b.kind = Some(d.clone());
                    Some(Accept::Yes)
                }
            },
            _ => None,
        },
        SigType::Duration => exact(duration()),
        // A record is only ever a result.
        SigType::Record(_) => None,
        SigType::Var(v) => {
            let joined = match b.var(*v) {
                Some(bound) => common(bound, found)?,
                None => found.clone(),
            };
            b.set_var(*v, joined);
            Some(Accept::Yes)
        }
        SigType::List(item) => match found {
            Type::List(f) => unify(item, f, b, false),
            Type::Range => unify(item, &Type::Int, b, false),
            _ => None,
        },
        SigType::Set(item) => match found {
            Type::Set(f) => unify(item, f, b, false),
            _ => None,
        },
        SigType::Map(k, v) => match found {
            Type::Map(fk, fv) => {
                let a = unify(k, fk, b, false)?;
                let c = unify(v, fv, b, false)?;
                Some(if a == Accept::Yes { c } else { a })
            }
            _ => None,
        },
    }
}

/// The type a signature type stands for once letters are bound. An unbound
/// letter, or an unbound kind, is [`Type::Any`].
fn instantiate(t: &SigType, b_vars: &Bindings) -> Type {
    match t {
        SigType::Number => Type::Number,
        SigType::Whole | SigType::Int => Type::Int,
        SigType::Text => Type::Text,
        SigType::Bool => Type::Bool,
        SigType::Date => Type::Date,
        SigType::Time => Type::Time,
        SigType::Moment => Type::Moment,
        SigType::Offset => Type::Offset,
        SigType::Weekday => Type::Named(TypeId::WEEKDAY),
        SigType::Formula => Type::Formula,
        SigType::Solutions => Type::Solutions,
        SigType::Quantity => b_vars
            .kind
            .as_ref()
            .map_or(Type::Any, |d| Type::Quantity(d.clone())),
        SigType::Duration => duration(),
        SigType::Record(fields) => Type::Record(
            fields
                .iter()
                .map(|(name, t)| (Ident::new(name, Span::at(0)), instantiate(t, b_vars)))
                .collect(),
        ),
        SigType::Var(v) => b_vars.var(*v).cloned().unwrap_or(Type::Any),
        SigType::List(item) => Type::list(instantiate(item, b_vars)),
        SigType::Set(item) => Type::set(instantiate(item, b_vars)),
        SigType::Map(k, v) => Type::map(instantiate(k, b_vars), instantiate(v, b_vars)),
    }
}

/// The type of a duration.
fn duration() -> Type {
    Type::Quantity(Dimension::base(BaseKind::Duration))
}

/// The expected type of a `wrong_type` message: bound letters filled in, an
/// unbound letter as library.md writes it, `Whole` as `Number`.
fn written(t: &SigType, b: &Bindings, types: &Types) -> String {
    match t {
        SigType::Var(v) => match b.var(*v) {
            Some(bound) => bound.written(types),
            None => match v {
                TypeVar::T => "T".to_string(),
                TypeVar::K => "K".to_string(),
                TypeVar::V => "V".to_string(),
            },
        },
        SigType::Quantity => match &b.kind {
            Some(d) => d.kind_name(),
            None => "Quantity".to_string(),
        },
        SigType::Whole => Type::Number.written(types),
        SigType::Formula => "Formula".to_string(),
        SigType::Solutions => "Solutions".to_string(),
        SigType::List(item) => format!("List of {}", written(item, b, types)),
        SigType::Set(item) => format!("Set of {}", written(item, b, types)),
        SigType::Map(k, v) => format!(
            "Map of {} to {}",
            written(k, b, types),
            written(v, b, types)
        ),
        other => instantiate(other, b).written(types),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(name: &str, args: &[Type]) -> Result<Chosen, CallProblem> {
        resolve_call(name, args, &Types::new(), false).expect("a library function")
    }

    #[test]
    fn every_row_is_read() {
        assert_eq!(signatures().len(), FUNCTIONS.len());
        for (i, s) in signatures().iter().enumerate() {
            assert_eq!(s.row, i);
        }
    }

    #[test]
    fn overloads_count_rows_of_one_name() {
        let rounds: Vec<usize> = forms("round").map(|s| s.overload).collect();
        assert_eq!(rounds, vec![0, 1, 2, 3]);
        let min = forms("min").next().expect("min");
        assert!(min.variadic);
        assert_eq!(min.params.len(), 2);
        assert_eq!(min.parameter_names(), "a, b, …");
    }

    #[test]
    fn types_are_read() {
        let tally = forms("tally").next().expect("tally");
        assert_eq!(
            tally.gives,
            SigType::Map(Box::new(SigType::Var(TypeVar::T)), Box::new(SigType::Int))
        );
        let perms = forms("permutations").next().expect("permutations");
        assert_eq!(
            perms.gives,
            SigType::List(Box::new(SigType::List(Box::new(SigType::Var(TypeVar::T)))))
        );
    }

    #[test]
    fn simple_calls_resolve() {
        let c = resolve("gcd", &[Type::Int, Type::Number]).expect("ok");
        assert_eq!(c.result, Type::Int);
        assert_eq!(c.args[1], (Type::Int, Accept::CheckWhole));
        let c = resolve("sum", &[Type::list(Type::Any)]).expect("ok");
        assert_eq!(c.result, Type::Number);
        let c = resolve("sum", &[Type::Range]).expect("ok");
        assert_eq!(c.result, Type::Number);
        let c = resolve("min", &[Type::Int, Type::Number, Type::Nat]).expect("ok");
        assert_eq!(c.result, Type::Number);
        let c = resolve("tally", &[Type::list(Type::Text)]).expect("ok");
        assert_eq!(c.result, Type::map(Type::Text, Type::Int));
        let c = resolve("round", &[Type::Number, Type::Int]).expect("ok");
        assert_eq!((c.overload, c.result), (1, Type::Number));
    }

    #[test]
    fn wrong_counts_are_worded_from_every_form() {
        assert_eq!(
            resolve("gcd", &[Type::Int]),
            Err(CallProblem::WrongCount {
                message: 0,
                counts: vec![2, 1]
            })
        );
        assert_eq!(
            resolve("round", &[Type::Int, Type::Int, Type::Int]),
            Err(CallProblem::WrongCount {
                message: 1,
                counts: vec![1, 2, 3]
            })
        );
        assert_eq!(
            resolve("max", &[]),
            Err(CallProblem::WrongCount {
                message: 2,
                counts: vec![1, 0]
            })
        );
    }

    #[test]
    fn wrong_types_name_the_first_form() {
        assert_eq!(
            resolve("upper", &[Type::Int]),
            Err(CallProblem::WrongType {
                expected: "Text".into(),
                found: "Int".into()
            })
        );
        assert_eq!(
            resolve("first", &[Type::Int]),
            Err(CallProblem::WrongType {
                expected: "List of T".into(),
                found: "Int".into()
            })
        );
        assert_eq!(
            resolve(
                "min",
                &[Type::Set(Type::Int.into()), Type::Set(Type::Int.into())]
            ),
            Err(CallProblem::NotOrdered(Type::Set(Type::Int.into())))
        );
        assert!(resolve("min", &[Type::Bool, Type::Bool]).is_ok());
    }

    #[test]
    fn formula_forms_resolve() {
        let c = resolve("expand", &[Type::Int]).expect("a number is a formula");
        assert_eq!(c.result, Type::Formula);
        let c = resolve("sqrt", &[Type::Int]).expect("ok");
        assert_eq!(c.result, Type::Number);
        let c = resolve("sqrt", &[Type::Formula]).expect("ok");
        assert_eq!(c.result, Type::Formula);
        let c = resolve("abs", &[Type::Formula]).expect("ok");
        assert_eq!(c.result, Type::Formula);
        let c = resolve("sin", &[Type::Formula]).expect("ok");
        assert_eq!(c.result, Type::Formula);
        let c = resolve("round", &[Type::Formula]).expect("a formula as a number");
        assert_eq!(c.args[0].1, Accept::CheckNumber);
        let c = resolve("solution", &[Type::Solutions]).expect("ok");
        assert_eq!(c.result, Type::Number);
        assert!(resolve("solution", &[Type::Int]).is_err());
        assert_eq!(
            resolve("min", &[Type::Formula, Type::Formula]),
            Err(CallProblem::NotOrdered(Type::Formula))
        );
    }

    #[test]
    fn numbers_into_sin_are_refused() {
        assert_eq!(resolve("sin", &[Type::Int]), Err(CallProblem::NotANumber));
        let inside = resolve_call("sin", &[Type::Int], &Types::new(), true)
            .expect("a library function")
            .expect("ok inside estimate");
        assert_eq!(inside.result, Type::Number);
        assert!(resolve_call("nothing", &[], &Types::new(), false).is_none());
    }
}

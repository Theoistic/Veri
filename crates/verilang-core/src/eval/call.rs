//! User functions, when-clauses, pattern matching; the table of remembered
//! results; tool calls.
//!
//! **Remembered results** (implementation guide section 6.4): a call of a
//! definition whose arguments print the same (`Value::full_text`) as those
//! of an earlier call in the run gives the earlier result; the keys
//! (`value::key`) tell that apart without printing. The table stores
//! the result with only the evidence the body itself adds (the parameters
//! are bound with no evidence of their own), so the identities of the
//! enumerations and searches the body evaluated stay with it; the call
//! combines that with the evidence of its arguments, as a fresh call does. A
//! definition the checker marked `reaches_tool` is never remembered. The
//! depth limit applies to the first, real evaluation.

use crate::budget::{BudgetError, walk};
use crate::check::{
    Arg, Call, Callee, CheckedDefine, CheckedExpr, CheckedKind, DefineBody, DefineId, Returned,
    RunCheck, ToolId,
};
use crate::evidence::Evidence;
use crate::library::whole_literal_problem;
use crate::syntax::{Diagnostic, ErrorKind, Span};
use crate::types::{ConformError, Passed, Type, Types, conform, conform_with};
use crate::value::key::SHARE_AT;
use crate::value::{NESTING_CAP, Nesting, Value, drop_deep, equal, probe_nesting, tree_nodes};

use super::{Ev, Interp, Known, MemoKey, Out, Stop, internal};

/// The error of a value that fails its run-time check (implementation guide
/// section 6.2): `not_a_whole_number`, or `invalid_argument` for a negative
/// value where a `Nat` is expected; `what` names the function.
pub(super) fn conform_error(what: &str, error: ConformError, types: &Types, at: Span) -> Stop {
    let (expected, n) = match error {
        ConformError::NotWhole(n) => (Type::Int, Value::Number(n)),
        ConformError::Negative(n) => (Type::Nat, Value::Number(n)),
        ConformError::NotWholeValue(v) => {
            let found = v.answer_text(types);
            return Diagnostic::at(ErrorKind::NotAWholeNumber, at, &[what, &found]).into();
        }
    };
    match whole_literal_problem(what, &expected, &n, types) {
        Some(p) => p.diagnostic(at, &[]).into(),
        None => internal("a value that failed its check and then passed"),
    }
}

/// How [`Interp::begin_call`] ends.
enum Begun<'p> {
    /// The call is done: a library function, a tool, or a remembered result;
    /// the value is in place, with this evidence.
    Done(Ev),
    /// The body of a definition is to be evaluated: this expression, with
    /// the evidence of the arguments.
    Body(&'p CheckedExpr, Ev),
}

/// What a run knows of a large list, set, map or record by the allocation
/// that holds it, while that lives (`value::seen`; implementation guide
/// section 6.5): the types it passed the run-time check against, and whether
/// it holds no formula. Only what a whole walk found is noted, never what a
/// walk cut short by the walk meter gave.
#[derive(Debug, Default)]
pub(super) struct Checked {
    passed: Vec<Type>,
    pub(super) no_formula: bool,
    /// It holds no constant without a canonical form (`eval/same.rs`).
    pub(super) no_open: bool,
}

/// The most entries the run's table of checked values holds.
pub(super) const KNOWN_CAP: usize = 64;

/// The most types one value is noted to have passed.
const TYPES_PER_VALUE: usize = 8;

/// Whether `v` is a collection large enough to be remembered: at least
/// `SHARE_AT` items, as for keys (`value::key`).
pub(super) fn is_large(v: &Value) -> bool {
    match v {
        Value::List(x) => x.len() >= SHARE_AT,
        Value::Set(x) => x.len() >= SHARE_AT,
        Value::Map(x) => x.len() >= SHARE_AT,
        Value::Record(r) => r.fields().len() >= SHARE_AT,
        _ => false,
    }
}

/// Notes that the large collection `v` holds no formula.
pub(super) fn note_no_formula(known: &mut Known, v: &Value) {
    match known.get_mut(v) {
        Some(c) => c.no_formula = true,
        None => known.insert(
            v,
            Checked {
                no_formula: true,
                ..Checked::default()
            },
        ),
    }
}

/// Notes that the large collection `v` holds no constant without a canonical
/// form.
pub(super) fn note_no_open(known: &mut Known, v: &Value) {
    match known.get_mut(v) {
        Some(c) => c.no_open = true,
        None => known.insert(
            v,
            Checked {
                no_open: true,
                ..Checked::default()
            },
        ),
    }
}

/// The run's table of checked values, as `conform` reads it.
struct PassedIn<'a>(&'a mut Known);

impl Passed for PassedIn<'_> {
    fn passed(&mut self, v: &Value, t: &Type) -> bool {
        is_large(v) && self.0.get(v).is_some_and(|c| c.passed.contains(t))
    }

    fn pass(&mut self, v: &Value, t: &Type) {
        if !is_large(v) {
            return;
        }
        match self.0.get_mut(v) {
            Some(c) => {
                if c.passed.len() < TYPES_PER_VALUE && !c.passed.contains(t) {
                    c.passed.push(t.clone());
                }
            }
            None => self.0.insert(
                v,
                Checked {
                    passed: vec![t.clone()],
                    ..Checked::default()
                },
            ),
        }
    }
}

/// A call of a definition whose body is being evaluated.
pub(super) struct Pending<'p> {
    def: &'p CheckedDefine,
    ret: &'p Returned,
    key: Option<MemoKey>,
}

impl<'p> Interp<'p> {
    /// A call into `dst`: its arguments, each checked, then the function.
    /// A call of a definition runs its body here, with the work before and
    /// after in helpers and what lies between kept on the interpreter, so
    /// that one small frame of this function is all a level of recursion
    /// adds besides the body's own expressions (see `Interp::eval_to`).
    #[inline(never)]
    pub(super) fn call_to(&mut self, e: &CheckedExpr, dst: &mut Value) -> Result<Ev, Stop> {
        let (body, ev) = match self.begin_call(e, dst) {
            Ok(Begun::Done(ev)) => return Ok(ev),
            Ok(Begun::Body(body, ev)) => (body, ev),
            Err(s) => return Err(s),
        };
        let result = self.eval_to(body, dst);
        self.end_call(dst, result, ev)
    }

    /// The arguments, then: a library function or a tool called; a
    /// remembered result recalled; or the depth counted, a fresh frame
    /// pushed, and the expression the body returns chosen (the expression,
    /// the first `when` clause whose pattern equals its parameter's value,
    /// or `otherwise`), what [`Interp::end_call`] needs being pushed onto
    /// the pending calls.
    #[inline(never)]
    fn begin_call(&mut self, e: &CheckedExpr, dst: &mut Value) -> Result<Begun<'p>, Stop> {
        let CheckedKind::Call(call) = &e.kind else {
            return Err(internal("a call expected"));
        };
        let (args, ev) = self.arguments(call)?;
        let Callee::Define(id) = call.callee else {
            return self.other_call_to(e, call, args, ev, dst).map(Begun::Done);
        };
        let program = self.program;
        let Some(def) = program.define(id) else {
            return Err(internal("a call of a definition that does not exist"));
        };
        let key = self.memo_key(def, id, &args)?;
        if let Some(k) = &key
            && let Some(body_ev) = self.recall(k, dst)
        {
            // A remembered call: its call node's step, charged already.
            return Ok(Begun::Done(ev.combined(&body_ev)));
        }
        self.budget
            .enter()
            .map_err(|e| Stop::Budget(e, Some(call.name.span)))?;
        self.push_frame(def, args);
        let Some(ret) = self.choose(def, call.name.span)? else {
            return Err(self.no_match(call));
        };
        self.pending.push(Pending { def, ret, key });
        Ok(Begun::Body(&ret.expr, ev))
    }

    /// After a body ran: the frame popped, the depth given back, the value
    /// checked against the result type at the returned expression, the
    /// result remembered.
    #[inline(never)]
    fn end_call(&mut self, dst: &mut Value, result: Result<Ev, Stop>, ev: Ev) -> Result<Ev, Stop> {
        self.frames.pop();
        self.budget.leave();
        let Some(Pending { def, ret, key }) = self.pending.pop() else {
            return Err(internal("a call ended that never began"));
        };
        let body_ev = result?;
        if ret.check.accept == crate::types::Accept::CheckNumber {
            let v = std::mem::replace(dst, Value::Bool(false));
            *dst = self.numbers_in(v, &ret.check.expected, &ret.expr, ret.expr.span)?;
        }
        self.run_check(dst, &ret.check, def.name.as_str(), ret.expr.span)?;
        if let Some(k) = key {
            self.remember_result(k, dst, &body_ev)?;
        }
        Ok(ev.combined(&body_ev))
    }

    /// A call of a library function or a tool, into `dst`.
    #[inline(never)]
    fn other_call_to(
        &mut self,
        e: &CheckedExpr,
        call: &Call,
        args: Vec<Value>,
        ev: Ev,
        dst: &mut Value,
    ) -> Result<Ev, Stop> {
        let (v, ev) = match call.callee {
            Callee::Library { row, overload } => {
                self.call_library(e, call, row, overload, args, ev)?
            }
            Callee::Tool(id) => self.call_tool(call, id, args, ev)?,
            Callee::Define(_) => return Err(internal("a definition among the other calls")),
        };
        *dst = v;
        Ok(ev)
    }

    /// The arguments in order, each with its run-time check, which points at
    /// the function name.
    #[inline(never)]
    pub(super) fn arguments(&mut self, call: &Call) -> Result<(Vec<Value>, Ev), Stop> {
        let keep = super::same::compares(call);
        let mut values = Vec::with_capacity(call.args.len());
        let mut ev = Ev::computed();
        // `floor`, `ceiling` and `round` decide a formula themselves.
        let mut rounding = super::formula::is_rounding(call);
        for Arg { expr, check } in &call.args {
            let (v, aev) = if rounding {
                self.rounded_arg(expr)?
            } else {
                self.eval(expr)?
            };
            ev.combine(&aev);
            // A formula where a number is needed becomes a number (guide
            // section 6.2); `symbols_left` points at the function name.
            let v = if std::mem::take(&mut rounding) && matches!(v, Value::Formula(_)) {
                v
            } else if check.accept == crate::types::Accept::CheckNumber {
                let before = std::mem::replace(&mut self.keep_constants, keep);
                let r = self.numbers_in(v, &check.expected, expr, call.name.span);
                self.keep_constants = before;
                r?
            } else {
                v
            };
            self.run_check(&v, check, call.name.as_str(), call.name.span)?;
            values.push(v);
        }
        Ok((values, ev))
    }

    /// A value's run-time check against the type it is passed or returned as;
    /// a large collection that passed against that type before, and is still
    /// alive, is not walked again (`Checked`).
    fn run_check(&mut self, v: &Value, check: &RunCheck, what: &str, at: Span) -> Result<(), Stop> {
        if !check.is_needed() {
            return Ok(());
        }
        conform_with(v, &check.expected, &mut PassedIn(&mut self.known))
            .map_err(|e| conform_error(what, e, self.types(), at))
    }

    // -- Definitions ----------------------------------------------------------

    /// The key of a call's remembered result, when the definition is
    /// remembered: the work of the keys charged as steps, and the memory of
    /// the nodes they add to the table (`value::key`).
    #[inline(never)]
    fn memo_key(
        &mut self,
        def: &CheckedDefine,
        id: DefineId,
        args: &[Value],
    ) -> Result<Option<MemoKey>, Stop> {
        if !self.remember || def.reaches_tool {
            return Ok(None);
        }
        let mut ids = Vec::with_capacity(args.len());
        let (mut units, mut bytes, mut formula) = (0u64, 0u64, false);
        let held = self.memo_keys.held();
        let per_step = crate::budget::walk::NODES_PER_STEP;
        // The units the steps left can pay for: the walk stops past them.
        let affordable = self
            .budget
            .steps_remaining()
            .saturating_add(1)
            .saturating_mul(per_step)
            .saturating_sub(1);
        for a in args {
            let left = affordable.saturating_sub(units);
            let Some(k) = self.memo_keys.key(a, &self.types, left) else {
                // More than the steps left: they are all used.
                let all = self.budget.steps_remaining().saturating_add(1);
                return self.charge(all).map(|()| None);
            };
            units = units.saturating_add(k.units);
            bytes = bytes.saturating_add(k.bytes);
            formula |= k.formula;
            ids.push(k.id);
        }
        if self.memo_keys.held() != held {
            // The table now holds a clone of a large argument.
            self.escape();
        }
        self.charge(units / per_step)?;
        self.charge_pinned(bytes)?;
        // Canonical printing erases holes in the domain (x^2/x prints x).
        // A cached result must preserve the actual tree even inside collections.
        if formula {
            return Ok(None);
        }
        Ok(Some((id.0, ids.into())))
    }

    /// The remembered result of `key` into `dst`, with the evidence its body
    /// added.
    #[inline(never)]
    fn recall(&self, key: &MemoKey, dst: &mut Value) -> Option<Ev> {
        let (v, ev) = self.memo.get(key)?;
        *dst = v.clone();
        Some(ev.clone())
    }

    /// Stores a result, charged once with its key.
    #[inline(never)]
    fn remember_result(&mut self, key: MemoKey, v: &Value, ev: &Ev) -> Result<(), Stop> {
        let left = self
            .limits()
            .memory_bytes
            .saturating_sub(self.budget.memory_used());
        self.charge_pinned(Self::memo_bytes(&key, v, left))?;
        if ev.weight() > 0 {
            // The table holds evidence that no charge counts.
            self.escape();
        }
        self.memo.insert(key, (v.clone(), ev.clone()));
        Ok(())
    }

    /// A fresh frame for a call of `def`, the arguments in its first slots.
    #[inline(never)]
    fn push_frame(&mut self, def: &CheckedDefine, args: Vec<Value>) {
        self.bodies = self.bodies.saturating_add(1);
        let mut frame = vec![None; def.frame_size as usize];
        for (slot, v) in frame.iter_mut().zip(args) {
            *slot = Some((v, Ev::computed()));
        }
        self.frames.push(frame);
    }

    /// What the body returns: the expression, the first `when` clause that
    /// matches, or `otherwise`; `None` when nothing matches.
    #[inline(never)]
    fn choose<'d>(
        &mut self,
        def: &'d CheckedDefine,
        at: Span,
    ) -> Result<Option<&'d Returned>, Stop> {
        match &def.body {
            DefineBody::Expr(ret) => Ok(Some(ret)),
            DefineBody::Clauses { whens, otherwise } => {
                for w in whens {
                    let Some(arg) = self.slot(crate::check::Slot(w.param as u32)) else {
                        return Err(internal("a when clause on a parameter with no value"));
                    };
                    if equal(arg, &w.pattern) == Some(true) {
                        return Ok(Some(&w.value));
                    }
                    // A constant with no canonical form is decided as `=`
                    // decides it (`eval/same.rs`); a pattern is a literal.
                    if super::same::is_open(arg) {
                        let arg = arg.clone();
                        let cache = &mut super::same::Bounds::default();
                        match self.same_value(&arg, &w.pattern, cache, at)? {
                            crate::truth::Truth::True => return Ok(Some(&w.value)),
                            crate::truth::Truth::Unknown => {
                                return Err(self.undecided_stop(at, &arg, &w.pattern));
                            }
                            crate::truth::Truth::False => {}
                        }
                    }
                }
                Ok(otherwise.as_ref())
            }
        }
    }

    /// `no_match`, filled with the call and its argument values, `f(3)`, at
    /// the function name of the call (a choice: the documents give no
    /// example).
    fn no_match(&self, call: &Call) -> Stop {
        let n = self
            .frames
            .last()
            .map_or(0, |f| f.len())
            .min(call.args.len());
        let args: Vec<String> = (0..n)
            .filter_map(|i| self.slot(crate::check::Slot(i as u32)))
            .map(|v| v.answer_text(self.types()))
            .collect();
        let printed = format!("{}({})", call.name.as_str(), args.join(", "));
        Diagnostic::at(ErrorKind::NoMatch, call.name.span, &[&printed])
            .hint(0, &[])
            .into()
    }

    // -- Tools ----------------------------------------------------------------

    /// A tool call: counted against the budget, its result checked against
    /// the declared type, logged; its value is `observed`.
    fn call_tool(&mut self, call: &Call, id: ToolId, args: Vec<Value>, ev: Ev) -> Out {
        super::scaled::tool_arguments(call, &args)?;
        let program = self.program;
        let index = id.0 as usize;
        let Some(decl) = program.tool(id) else {
            return Err(internal("a call of a tool that does not exist"));
        };
        if self.host.decl(index).map(|d| d.name()) != Some(decl.name()) {
            return Err(internal(
                "the host's tools differ from the checked program's",
            ));
        }
        // The log keeps the arguments and the result past every round.
        self.escape();
        // The log keeps the arguments and the result, and the JSON form
        // writes each once: their trees are counted against the walk meter
        // when they are logged, so that writing the log is bounded.
        for a in &args {
            tree_nodes(a);
        }
        if walk::spent() {
            return Err(Stop::Budget(BudgetError::Steps, None));
        }
        self.budget
            .count_tool_call()
            .map_err(|e| Stop::Budget(e, None))?;
        let name = &decl.signature.name;
        let at = call.name.span;
        let outcome = match self.host.call(index, &args) {
            Some(o) => o,
            None => return Err(internal("a tool the host does not have")),
        };
        if walk::spent() {
            // The tool function walked a value past the allowance.
            self.log.record(name, args, None);
            return Err(Stop::Budget(BudgetError::Steps, None));
        }
        let v = match outcome {
            Err(failure) => {
                self.log.record(name, args, None);
                return Err(Diagnostic::at(
                    ErrorKind::ToolFailed,
                    at,
                    &[name.as_str(), &failure.message],
                )
                .into());
            }
            Ok(v) => v,
        };
        // A value from outside may nest at most `NESTING_CAP` levels; this
        // walk is iterative, and every walk below relies on it. A deeper one
        // is logged as no result, and taken apart without recursion.
        // The probe and the count of the result for the log are metered;
        // past the allowance the result is logged as none.
        let nesting = probe_nesting(&v, NESTING_CAP, u64::MAX).0;
        if nesting == Nesting::Within {
            tree_nodes(&v);
        }
        if walk::spent() {
            self.log.record(name, args, None);
            drop_deep(v);
            return Err(Stop::Budget(BudgetError::Steps, None));
        }
        if nesting != Nesting::Within {
            self.log.record(name, args, None);
            drop_deep(v);
            return Err(Diagnostic::at(ErrorKind::TooDeep, at, &[]).into());
        }
        self.log.record(name, args, Some(v.clone()));
        if has_control_text(&v) {
            return Err(Diagnostic::at(ErrorKind::ToolWrongResult, at, &[])
                .message(1, &[name.as_str()])
                .into());
        }
        if !has_type(&v, &decl.result, self.types()) {
            let found = v.answer_text(self.types());
            let expected = decl.result.written(self.types());
            return Err(Diagnostic::at(
                ErrorKind::ToolWrongResult,
                at,
                &[name.as_str(), &found, &expected],
            )
            .into());
        }
        self.charge_deep(&v, at)?;
        check_numbers(&v, &mut |n| self.check_digits(n, at))?;
        Ok((
            v,
            ev.combined(&Ev::from_evidence(Evidence::observed(name.clone()))),
        ))
    }
}

/// Whether a text anywhere in the value holds a control character other
/// than a line feed or a tab.
fn has_control_text(v: &Value) -> bool {
    if !tick_items(v) {
        return false;
    }
    match v {
        Value::Text(t) => t
            .chars()
            .any(|c| c != '\n' && c != '\t' && crate::unicode::is_control(c)),
        Value::List(items) => items.iter().any(has_control_text),
        Value::Set(items) => items.iter().any(has_control_text),
        Value::Map(entries) => entries
            .iter()
            .any(|(k, v)| has_control_text(k) || has_control_text(v)),
        Value::Record(r) => r.fields().iter().any(|(_, v)| has_control_text(v)),
        _ => false,
    }
}

/// Counts the values directly inside a list, set, map or record against the
/// walk meter (`budget::walk`). False once it is spent: the walks of a tool
/// result below then stop, and the run ends in `out_of_steps`.
fn tick_items(v: &Value) -> bool {
    let n = |len: usize| u64::try_from(len).unwrap_or(u64::MAX);
    match v {
        Value::List(items) => walk::tick(n(items.len())),
        Value::Set(items) => walk::tick(n(items.len())),
        Value::Map(entries) => walk::tick(n(entries.len()).saturating_mul(2)),
        Value::Record(r) => walk::tick(n(r.fields().len())),
        _ => true,
    }
}

/// Calls `f` on every number shown in the value, at any depth.
fn check_numbers(
    v: &Value,
    f: &mut dyn FnMut(&crate::num::Rat) -> Result<(), Stop>,
) -> Result<(), Stop> {
    if !tick_items(v) {
        return Err(Stop::Budget(BudgetError::Steps, None));
    }
    match v {
        Value::Number(n) | Value::Time(n) => f(n),
        Value::Quantity(q) => f(q.value()),
        Value::Scaled(q) => f(q.amount().value()),
        Value::List(items) => items.iter().try_for_each(|x| check_numbers(x, f)),
        Value::Set(items) => items.iter().try_for_each(|x| check_numbers(x, f)),
        Value::Map(entries) => entries.iter().try_for_each(|(k, x)| {
            check_numbers(k, f)?;
            check_numbers(x, f)
        }),
        Value::Record(r) => r.fields().iter().try_for_each(|(_, x)| check_numbers(x, f)),
        _ => Ok(()),
    }
}

/// Whether a value a tool returned has the declared type: the kind of every
/// part, and for `Nat` and `Int` a whole number, not negative for `Nat`.
/// The walk follows the type, whose depth the parser bounds.
pub(super) fn has_type(v: &Value, t: &Type, types: &Types) -> bool {
    if !tick_items(v) {
        return false;
    }
    match (t, v) {
        (Type::Any, _) => true,
        (Type::Number, Value::Number(_)) => true,
        (Type::Int | Type::Nat, Value::Number(_)) => conform(v, t).is_ok(),
        (Type::Text, Value::Text(_))
        | (Type::Bool, Value::Bool(_))
        | (Type::Date, Value::Date(..))
        | (Type::Time, Value::Time(_))
        | (Type::Moment, Value::Moment(_))
        | (Type::Offset, Value::Offset(_))
        | (Type::Range, Value::Range(..)) => true,
        (Type::Quantity(d), Value::Quantity(q)) => q.dimension() == d,
        (Type::List(item), Value::List(items)) => items.iter().all(|x| has_type(x, item, types)),
        (Type::List(item), Value::Range(..)) => {
            matches!(**item, Type::Number | Type::Int | Type::Any)
                || (matches!(**item, Type::Nat) && conform(v, t).is_ok())
        }
        (Type::Set(item), Value::Set(items)) => items.iter().all(|x| has_type(x, item, types)),
        (Type::Map(k, x), Value::Map(entries)) => entries
            .iter()
            .all(|(key, val)| has_type(key, k, types) && has_type(val, x, types)),
        (Type::Record(fields), Value::Record(r)) => {
            fields.len() == r.fields().len()
                && fields
                    .iter()
                    .zip(r.fields())
                    .all(|((tn, tt), (vn, vv))| tn == vn && has_type(vv, tt, types))
        }
        (Type::Named(id), Value::Named(vid, pos)) => id == vid && *pos < types.value_count(*id),
        _ => false,
    }
}

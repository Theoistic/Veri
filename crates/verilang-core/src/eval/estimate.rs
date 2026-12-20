//! `estimate`: the way from the evaluator into the math engine.
//!
//! Trusted for: printing only digits that the engine's enclosure fixes.
//! Core takes the enclosure itself on trust (implementation guide section
//! 6.9) and checks that it is narrow enough: both bounds, in order, must
//! truncate towards zero to the same N-digit value, which is then the value
//! printed. An enclosure that is too wide is `cannot_estimate`.
//!
//! The engine is given a [`Cx`] whose callback evaluates, through this
//! interpreter, the parts of the expression it does not handle itself. The
//! evidence of those parts is combined into the answer's, which is
//! `estimated, N digits`, for an equation with the root-count ending of
//! output.md section 4.
//!
//! Decisions the documents leave open:
//!
//! - For an equation, the ends of the range are evaluated first, then the
//!   engine evaluates the parts of the two sides it hands back, in written
//!   order.
//! - `cannot_estimate` fills in the expression as written: for an equation,
//!   both sides joined by ` = `.
//! - A form the engine cannot evaluate over an interval is
//!   `cannot_estimate` ([`Unknown::Unsupported`]).

use std::rc::Rc;

use crate::budget::{Budget, BudgetError};
use crate::check::{CheckedExpr, CheckedKind, Estimate};
use crate::engine::{Cx, Enclosure, Equation, Evaluator, Halt, Unknown};
use crate::evidence::{Evidence, EvidenceKind};
use crate::formula::Formula;
use crate::num::{Int, Rat};
use crate::syntax::{Diagnostic, ErrorKind, Span};
use crate::value::{Digits, Estimated, Value};

use super::{Interp, Stop, internal};

/// The keyword, as `math_not_installed` fills it in.
const ESTIMATE_WORD: &str = "estimate";

/// The fill-ins of `invalid_argument` for `log` of a number not above zero.
/// The documents give no wording; this follows the library's pattern.
const LOG_WHAT: &str = "log";
const LOG_NEEDS: &str = "a number above 0";

/// The precisions, in digits after the point, at which core asks the engine
/// for bounds on a constant to decide `round`, `floor`, `ceiling` or an
/// order: doubling up to 1040, the highest working precision of `estimate`.
const REFINE_DIGITS: [u64; 7] = [20, 40, 80, 160, 320, 640, 1040];

/// The interpreter as the engine's callback, gathering the evidence of what
/// it evaluates.
pub(super) struct Callback<'i, 'p> {
    pub(super) interp: &'i mut Interp<'p>,
    pub(super) evidence: Evidence,
}

impl Evaluator for Callback<'_, '_> {
    fn budget(&mut self) -> &mut Budget {
        &mut self.interp.budget
    }

    fn evaluate(&mut self, e: &CheckedExpr) -> Result<Value, Halt> {
        let (v, ev) = self.interp.eval_expr(e).map_err(Halt)?;
        self.evidence.combine(&ev);
        Ok(v)
    }
}

/// `x` times `10^digits`, truncated towards zero, charged as a conversion to
/// decimal text.
fn truncated(x: &Rat, scale: &Int, budget: &mut Budget) -> Result<Int, BudgetError> {
    let top = x.numer() * scale;
    let q = top
        .div_rem_trunc(x.denom())
        .map(|(q, _)| q)
        .unwrap_or_default();
    let limbs = top.limbs().max(x.denom().limbs());
    budget.charge_number_op(u64::try_from(limbs).unwrap_or(u64::MAX))?;
    Ok(q)
}

/// Core's check of an enclosure (guide section 6.9): its bounds are in
/// order and truncate to the same `digits`-digit value, which is returned.
/// `None` when the enclosure is too wide.
pub(crate) fn fix_digits(
    e: &Enclosure,
    digits: u32,
    budget: &mut Budget,
) -> Result<Option<Digits>, BudgetError> {
    if e.lower > e.upper {
        return Ok(None);
    }
    let scale = Int::from_i64(10).pow(u64::from(digits));
    budget.charge_number_op(u64::try_from(scale.limbs()).unwrap_or(u64::MAX))?;
    let lo = truncated(&e.lower, &scale, budget)?;
    let hi = truncated(&e.upper, &scale, budget)?;
    Ok((lo == hi).then(|| Digits::new(lo, digits)))
}

/// A number the range of an equation's estimate needs.
fn number_of(v: &Value) -> Option<Rat> {
    match v {
        Value::Number(n) => Some(n.clone()),
        _ => None,
    }
}

impl<'p> Interp<'p> {
    /// The engine's bounds on the constant `f` (no symbol but `pi`), refined
    /// at the precisions of [`REFINE_DIGITS`], each plus `extra`, until
    /// `decide` gives an answer from them. `None` with no engine, for a
    /// formula the engine cannot bound, or when the bounds never decide, as
    /// for two equal values: the caller then reports what it would without.
    /// The engine's work is charged as for `estimate`.
    pub(super) fn refine<T>(
        &mut self,
        f: &Formula,
        extra: u64,
        at: Span,
        decide: impl FnMut(&Enclosure) -> Option<T>,
    ) -> Result<Option<T>, Stop> {
        self.refine_at(f, &REFINE_DIGITS, extra, at, decide)
    }

    /// [`Interp::refine`] at the precisions `levels`, each plus `extra`.
    pub(super) fn refine_at<T>(
        &mut self,
        f: &Formula,
        levels: &[u64],
        extra: u64,
        at: Span,
        mut decide: impl FnMut(&Enclosure) -> Option<T>,
    ) -> Result<Option<T>, Stop> {
        let Some(engine) = self.math else {
            return Ok(None);
        };
        for &digits in levels {
            let mut cb = Callback {
                interp: self,
                evidence: Evidence::computed(),
            };
            let bounds = engine.enclose(f, digits.saturating_add(extra), &mut Cx::new(&mut cb));
            match bounds {
                Ok(e) => {
                    if let Some(t) = decide(&e) {
                        return Ok(Some(t));
                    }
                    if e.lower == e.upper {
                        return Ok(None);
                    }
                }
                Err(Unknown::CannotEstimate) => {}
                Err(Unknown::Budget(BudgetError::Digits)) => {
                    return Err(Stop::Budget(BudgetError::Digits, Some(at)));
                }
                Err(Unknown::Budget(b)) => return Err(Stop::Budget(b, None)),
                Err(Unknown::Stopped(h)) => return Err(h.0),
                Err(_) => return Ok(None),
            }
        }
        Ok(None)
    }

    /// `estimate`, its errors placed at `at`: the value or the roots, fixed
    /// to their digits, with `estimated` evidence.
    pub(super) fn estimate_at(
        &mut self,
        at: Span,
        est: &Estimate,
    ) -> Result<(Value, Evidence), Stop> {
        let Some(engine) = self.math else {
            return Err(Diagnostic::at(ErrorKind::MathNotInstalled, at, &[ESTIMATE_WORD]).into());
        };
        let digits = est.digits;
        let mut evidence = Evidence::of_kind(EvidenceKind::Estimated);
        evidence.digits = Some(digits);
        let written = match &est.equation {
            None => est.value.print(),
            Some(eq) => format!("{} = {}", est.value.print(), eq.rhs.print()),
        };
        let value = match &est.equation {
            // A quantity: evaluated exactly, then its number fixed.
            None if matches!(est.value.ty, crate::types::Type::Quantity(_)) => {
                let (v, ev) = self.eval_expr(&est.value)?;
                evidence.combine(&ev);
                self.estimate_quantity(&v, digits, at, &written)?
            }
            None => {
                let mut cb = Callback {
                    interp: self,
                    evidence: Evidence::computed(),
                };
                let outcome = engine.estimate_value(&est.value, digits, &mut Cx::new(&mut cb));
                evidence.combine(&cb.evidence);
                // A number made of quantities whose units cancel, which the
                // engine cannot bound (`(pi + sqrt(2)) * 3 lb / 10 kg`): the
                // value computed exactly, then its number fixed.
                let exactly =
                    |u: &Unknown| matches!(u, Unknown::CannotEstimate | Unknown::Unsupported);
                let enclosure = match outcome {
                    Err(u) if exactly(&u) && super::scaled::has_quantity(&est.value) => {
                        // Should that fail too, the engine's error stands;
                        // a budget spent stays spent.
                        let exact = self.eval_expr(&est.value).and_then(|(v, ev)| {
                            Ok((self.estimate_quantity(&v, digits, at, &written)?, ev))
                        });
                        let (fixed, ev) = match exact {
                            Ok(r) => r,
                            Err(s @ Stop::Budget(..)) => return Err(s),
                            Err(Stop::Error(_)) => {
                                return Err(unknown_stop(u, at, digits, &written));
                            }
                        };
                        evidence.combine(&ev);
                        let value = Value::Estimated(Rc::new(fixed));
                        self.charge_value(&value)?;
                        return Ok((value, evidence));
                    }
                    other => other.map_err(|u| unknown_stop(u, at, digits, &written))?,
                };
                let fixed = fix_digits(&enclosure, digits, &mut self.budget)
                    .map_err(|e| Stop::Budget(e, Some(at)))?;
                match fixed {
                    Some(d) => Estimated::Value(d),
                    None => return Err(cannot_fix(&enclosure, at, digits, &written)),
                }
            }
            Some(eq) => {
                let (lo, hi, range_ev) = self.interval(&eq.range)?;
                evidence.combine(&range_ev);
                let equation = Equation {
                    lhs: &est.value,
                    rhs: &eq.rhs,
                    unknown: eq.unknown.slot,
                    unknown_name: eq.unknown.name.as_str(),
                    range: (&lo, &hi),
                };
                let mut cb = Callback {
                    interp: self,
                    evidence: Evidence::computed(),
                };
                let outcome = engine.estimate_roots(&equation, digits, &mut Cx::new(&mut cb));
                evidence.combine(&cb.evidence);
                let outcome = outcome.map_err(|u| unknown_stop(u, at, digits, &written))?;
                let mut roots = Vec::with_capacity(outcome.roots.len());
                for r in &outcome.roots {
                    let fixed = fix_digits(r, digits, &mut self.budget)
                        .map_err(|e| Stop::Budget(e, Some(at)))?;
                    match fixed {
                        Some(d) => roots.push(d),
                        None => return Err(cannot_estimate(at, digits, &written)),
                    }
                }
                let found = crate::num::Nat::from_usize(roots.len());
                evidence.all_roots_found = Some(outcome.count.as_ref() == Some(&found));
                evidence.roots = outcome.count;
                Estimated::Roots {
                    unknown: eq.unknown.name.clone(),
                    digits,
                    roots,
                }
            }
        };
        let value = Value::Estimated(Rc::new(value));
        self.charge_value(&value)?;
        Ok((value, evidence))
    }

    /// The ends of the interval of `estimate … for x in a..b`: exact
    /// numbers, not a range value. The range node costs its step; each end
    /// is evaluated as written.
    fn interval(&mut self, range: &CheckedExpr) -> Result<(Rat, Rat, Evidence), Stop> {
        match &range.kind {
            CheckedKind::Range { lo, hi, .. } => {
                self.node_step()?;
                let (a, ev_a) = self.eval_expr(lo)?;
                let (b, ev_b) = self.eval_expr(hi)?;
                match (number_of(&a), number_of(&b)) {
                    (Some(a), Some(b)) => Ok((a, b, ev_a.combined(&ev_b))),
                    _ => Err(internal("an estimate range end that is not a number")),
                }
            }
            _ => {
                let (v, ev) = self.eval_expr(range)?;
                match v {
                    Value::Range(lo, hi) => Ok((Rat::from_int(lo), Rat::from_int(hi), ev)),
                    _ => Err(internal("an estimate range that is not a range")),
                }
            }
        }
    }
}

/// The error for an engine's [`Unknown`].
fn unknown_stop(u: Unknown, at: Span, digits: u32, written: &str) -> Stop {
    match u {
        Unknown::Stopped(Halt(stop)) => stop,
        Unknown::Budget(BudgetError::Digits) => Stop::Budget(BudgetError::Digits, Some(at)),
        Unknown::Budget(e) => Stop::Budget(e, None),
        Unknown::CannotEstimate | Unknown::Unsupported => cannot_estimate(at, digits, written),
        Unknown::DivisionByZero { at } => Diagnostic::at(ErrorKind::DivisionByZero, at, &[]).into(),
        Unknown::NegativeRoot { at, written } => {
            Diagnostic::at(ErrorKind::NoExactRoot, at, &[&written])
                .hint(1, &[])
                .into()
        }
        Unknown::LogOfNonPositive { at, found } => Diagnostic::at(
            ErrorKind::InvalidArgument,
            at,
            &[LOG_WHAT, LOG_NEEDS, &found],
        )
        .into(),
        Unknown::SymbolsLeft {
            at,
            written,
            symbol,
        } => Diagnostic::at(ErrorKind::SymbolsLeft, at, &[&written, &symbol])
            .hint(0, &[&symbol])
            .into(),
    }
}

/// `cannot_estimate`: `cannot fix 6 digits of sin(1)^2 + cos(1)^2`.
pub(super) fn cannot_estimate(at: Span, digits: u32, written: &str) -> Stop {
    Diagnostic::at(
        ErrorKind::CannotEstimate,
        at,
        &[&digits.to_string(), written],
    )
    .hint(0, &[])
    .into()
}

/// `cannot_estimate` for bounds that do not truncate alike. Bounds narrower
/// than one unit of the last digit straddle one digit boundary: the message
/// names it, and when fewer digits meet the same boundary (it has at most one
/// decimal) the hint is to write the value exactly or to round it instead.
fn cannot_fix(e: &Enclosure, at: Span, digits: u32, written: &str) -> Stop {
    let scale = Int::from_i64(10).pow(u64::from(digits));
    let near = Rat::new(Int::one(), scale.clone())
        .ok()
        .filter(|unit| e.lower <= e.upper && &(&e.upper - &e.lower) < unit)
        .and_then(|_| {
            let s = Rat::from_int(scale.clone());
            let lo = (&e.lower * &s).trunc();
            let hi = (&e.upper * &s).trunc();
            let k = if hi.is_positive() {
                hi.clone()
            } else {
                lo.clone()
            };
            ((&hi - &lo).is_one()).then(|| Rat::new(k, scale.clone()).ok())?
        });
    let Some(b) = near else {
        return cannot_estimate(at, digits, written);
    };
    let n = digits.to_string();
    let d = Diagnostic::at(ErrorKind::CannotEstimate, at, &[&n, written])
        .message(1, &[&n, written, &b.to_text()]);
    let fewer_help = !(&b * &Rat::from_i64(10)).is_whole();
    if fewer_help {
        d.hint(0, &[]).into()
    } else {
        d.hint(1, &[written, &n]).into()
    }
}

#[cfg(test)]
mod tests {
    //! The estimate path with fake engines: core's narrowness check, the
    //! printing, the evidence, the callback and the errors. The evaluator never
    //! imports `math`.

    use std::cell::RefCell;

    use super::*;
    use crate::budget::Limits;
    use crate::check::{Scope, check};
    use crate::engine::{EstimateOutcome, MathEngine};
    use crate::eval::{RunOptions, run_inner};
    use crate::host::Host;
    use crate::library::UnitRegistry;
    use crate::num::Nat;
    use crate::syntax::parse;

    fn r(text: &str) -> Rat {
        Rat::parse_number_text(text, 1000).unwrap()
    }

    fn enc(lo: &str, hi: &str) -> Enclosure {
        Enclosure {
            lower: r(lo),
            upper: r(hi),
        }
    }

    /// An engine that gives canned results, and records the digits asked for
    /// and the range it was given.
    struct Fake {
        value: Result<Enclosure, Unknown>,
        roots: Result<EstimateOutcome, Unknown>,
        /// Evaluate the whole expression (or both sides) through the
        /// callback first, as a real engine does with constant parts.
        call_back: bool,
        seen: RefCell<Vec<String>>,
    }

    impl Fake {
        fn value(value: Result<Enclosure, Unknown>) -> Fake {
            Fake {
                value,
                roots: Err(Unknown::Unsupported),
                call_back: false,
                seen: RefCell::new(Vec::new()),
            }
        }

        fn roots(roots: Result<EstimateOutcome, Unknown>) -> Fake {
            Fake {
                value: Err(Unknown::Unsupported),
                roots,
                call_back: false,
                seen: RefCell::new(Vec::new()),
            }
        }
    }

    impl MathEngine for Fake {
        fn estimate_value(
            &self,
            e: &CheckedExpr,
            digits: u32,
            cx: &mut Cx<'_>,
        ) -> Result<Enclosure, Unknown> {
            self.seen.borrow_mut().push(format!("value {digits}"));
            if self.call_back {
                let v = cx.evaluate(e)?;
                self.seen.borrow_mut().push(format!("got {v:?}"));
                cx.budget().charge(7)?;
            }
            self.value.clone()
        }

        fn estimate_roots(
            &self,
            eq: &Equation<'_>,
            digits: u32,
            cx: &mut Cx<'_>,
        ) -> Result<EstimateOutcome, Unknown> {
            self.seen.borrow_mut().push(format!(
                "roots {digits} {}..{} reads {}",
                eq.range.0,
                eq.range.1,
                eq.lhs.reads(eq.unknown)
            ));
            if self.call_back {
                let v = cx.evaluate(eq.rhs)?;
                self.seen.borrow_mut().push(format!("got {v:?}"));
            }
            self.roots.clone()
        }

        fn solve(
            &self,
            _: &[crate::engine::Relation],
            _: &[crate::engine::Symbol],
            _: &mut Cx<'_>,
        ) -> Result<crate::engine::SolveOutcome, Unknown> {
            Ok(crate::engine::SolveOutcome::unknown())
        }

        fn differentiate(
            &self,
            _: &crate::formula::Formula,
            _: crate::engine::Symbol,
            _: &mut Cx<'_>,
        ) -> Result<crate::formula::Formula, Unknown> {
            Err(Unknown::Unsupported)
        }
    }

    /// Runs `src` (checked with the mathematics library) with `engine`,
    /// rendered as the text form.
    fn out(src: &str, engine: Option<&dyn MathEngine>) -> String {
        let units = UnitRegistry::new();
        let program = match parse(src, &units.unit_names()) {
            Ok(p) => p,
            Err(d) => return d.render(src),
        };
        let mut scope = Scope::new(Limits::DEFAULT);
        scope.math = true;
        let checked = match check(&program, src, &scope) {
            Ok(c) => c,
            Err(d) => return d.render(src),
        };
        let mut host = Host::new();
        let (result, _) = run_inner(
            &checked,
            &mut host,
            Limits::DEFAULT,
            RunOptions::default(),
            engine,
        );
        result.to_text(src)
    }

    #[test]
    fn a_narrow_enclosure_prints_its_digits() {
        let f = Fake::value(Ok(enc("1.41421356", "1.41421357")));
        assert_eq!(
            out("answer estimate sqrt(2)", Some(&f)),
            "answer: ≈ 1.414213\nevidence: estimated, 6 digits"
        );
        assert_eq!(*f.seen.borrow(), ["value 6"]);
        let f = Fake::value(Ok(enc("1.41421356", "1.41421357")));
        assert_eq!(
            out("answer estimate sqrt(2) to 1 digits", Some(&f)),
            "answer: ≈ 1.4\nevidence: estimated, 1 digit"
        );
    }

    #[test]
    fn exact_values_negative_values_and_zero() {
        let f = Fake::value(Ok(Enclosure::point(r("1.5"))));
        assert_eq!(
            out("answer estimate sqrt(9 / 4)", Some(&f)),
            "answer: ≈ 1.500000\nevidence: estimated, 6 digits"
        );
        let f = Fake::value(Ok(enc("-0.52359878", "-0.52359877")));
        assert_eq!(
            out("answer estimate 1 + 1", Some(&f)),
            "answer: ≈ -0.523598\nevidence: estimated, 6 digits"
        );
        // Both bounds truncate to zero, whatever their signs: no sign.
        let f = Fake::value(Ok(enc("-0.0000001", "0.0000009")));
        assert_eq!(
            out("answer estimate 1 + 1", Some(&f)),
            "answer: ≈ 0.000000\nevidence: estimated, 6 digits"
        );
        let f = Fake::value(Ok(Enclosure::point(r("22026.4657948"))));
        assert_eq!(
            out("answer estimate 1 + 1 to 2 digits", Some(&f)),
            "answer: ≈ 22026.46\nevidence: estimated, 2 digits"
        );
    }

    #[test]
    fn an_enclosure_too_wide_is_refused() {
        let cannot =
            "error at line 1, column 8\n  cannot fix 6 digits of sqrt(2)\n  ask for fewer digits";
        for e in [
            enc("1.4142135", "1.4142145"),
            enc("1.41", "1.42"),
            // Across zero by more than a unit.
            enc("-0.000001", "0.0000001"),
            // Bounds out of order.
            enc("1.41421357", "1.41421356"),
        ] {
            let f = Fake::value(Ok(e.clone()));
            assert_eq!(out("answer estimate sqrt(2)", Some(&f)), cannot, "{e:?}");
        }
    }

    #[test]
    fn roots_print_in_the_solve_layout() {
        let f = Fake::roots(Ok(EstimateOutcome {
            roots: vec![enc("0.5235987", "0.5235988"), enc("2.6179938", "2.6179939")],
            count: None,
        }));
        assert_eq!(
            out("answer estimate sin(x) = 1 / 2 for x in 0..6", Some(&f)),
            "answer: x ≈ 0.523598 or x ≈ 2.617993\nevidence: estimated, 6 digits; other roots in range not excluded"
        );
        assert_eq!(*f.seen.borrow(), ["roots 6 0..6 reads true"]);
        let f = Fake::roots(Ok(EstimateOutcome {
            roots: vec![],
            count: None,
        }));
        assert_eq!(
            out(
                "answer estimate x^2 = -1 for x in -5..5 to 3 digits",
                Some(&f)
            ),
            "answer: no root found in range\nevidence: estimated, 3 digits; other roots in range not excluded"
        );
        // The range is an interval whose ends may be any exact numbers.
        let f = Fake::roots(Ok(EstimateOutcome {
            roots: vec![enc("1.4142135", "1.4142136")],
            count: None,
        }));
        assert_eq!(
            out(
                "let a = 1\nanswer estimate t^2 = 2 for t in a..3 / 2",
                Some(&f)
            ),
            "answer: t ≈ 1.414213\nevidence: estimated, 6 digits; other roots in range not excluded"
        );
        assert_eq!(*f.seen.borrow(), ["roots 6 1..1.5 reads true"]);
    }

    #[test]
    fn a_counted_root_set_reads_found() {
        let f = Fake::roots(Ok(EstimateOutcome {
            roots: vec![enc("1.16730397", "1.16730398")],
            count: Some(Nat::from_usize(1)),
        }));
        assert_eq!(
            out("answer estimate x^5 - x - 1 = 0 for x in -10..10", Some(&f)),
            "answer: x ≈ 1.167303\nevidence: estimated, 6 digits; exactly 1 real root exists, found"
        );
        let f = Fake::roots(Ok(EstimateOutcome {
            roots: vec![],
            count: Some(Nat::zero()),
        }));
        assert_eq!(
            out("answer estimate x^2 = -1 for x in -5..5", Some(&f)),
            "answer: no root found in range\nevidence: estimated, 6 digits; no real root exists in range"
        );
    }

    #[test]
    fn a_root_too_wide_is_refused() {
        let f = Fake::roots(Ok(EstimateOutcome {
            roots: vec![enc("0.5235987", "0.5235988"), enc("2.61", "2.62")],
            count: None,
        }));
        assert_eq!(
            out("answer estimate sin(x) = 1 / 2 for x in 0..6", Some(&f)),
            "error at line 1, column 8\n  cannot fix 6 digits of sin(x) = 1 / 2\n  ask for fewer digits"
        );
    }

    #[test]
    fn the_callback_evaluates_through_the_interpreter() {
        let mut f = Fake::value(Ok(Enclosure::point(r("6"))));
        f.call_back = true;
        let src =
            "define double(n: Number) gives Number = 2 * n\nlet a = 3\nanswer estimate double(a)";
        assert_eq!(
            out(src, Some(&f)),
            "answer: ≈ 6.000000\nevidence: estimated, 6 digits"
        );
        assert_eq!(*f.seen.borrow(), ["value 6", "got Number(Rat(6))"]);
        // An error inside the callback is the program's error.
        let mut f = Fake::roots(Ok(EstimateOutcome {
            roots: vec![],
            count: None,
        }));
        f.call_back = true;
        assert_eq!(
            out("answer estimate x = 1 / 0 for x in 0..1", Some(&f)),
            "error at line 1, column 23\n  division by zero"
        );
    }

    #[test]
    fn every_unknown_has_its_error() {
        let cases = [
            (
                Unknown::CannotEstimate,
                "error at line 1, column 8\n  cannot fix 6 digits of sqrt(2)\n  ask for fewer digits",
            ),
            (
                Unknown::Unsupported,
                "error at line 1, column 8\n  cannot fix 6 digits of sqrt(2)\n  ask for fewer digits",
            ),
            (
                Unknown::Budget(BudgetError::Steps),
                "error\n  step budget used up after 1000000 steps",
            ),
            (
                Unknown::Budget(BudgetError::Digits),
                "error at line 1, column 8\n  result would have more than 100000 digits",
            ),
            (
                Unknown::DivisionByZero { at: Span::at(16) },
                "error at line 1, column 17\n  division by zero",
            ),
            (
                Unknown::NegativeRoot {
                    at: Span::at(16),
                    written: "sqrt(-1)".to_string(),
                },
                "error at line 1, column 17\n  sqrt(-1) has no exact value\n  a negative number has no real square root",
            ),
            (
                Unknown::LogOfNonPositive {
                    at: Span::at(16),
                    found: "0".to_string(),
                },
                "error at line 1, column 17\n  log needs a number above 0, found 0",
            ),
        ];
        for (u, want) in cases {
            let f = Fake::value(Err(u.clone()));
            assert_eq!(out("answer estimate sqrt(2)", Some(&f)), want, "{u:?}");
        }
    }

    #[test]
    fn without_an_engine_the_run_says_so() {
        assert_eq!(
            out("answer estimate sqrt(2)", None),
            "error at line 1, column 8\n  estimate needs the mathematics library"
        );
    }

    #[test]
    fn the_checker_lets_the_five_functions_take_literals_inside_estimate() {
        let f = Fake::value(Ok(enc("1.41421356", "1.41421357")));
        // sqrt(2) and sqrt(-1) are not pre-checked inside estimate.
        assert!(out("answer estimate sqrt(2)", Some(&f)).starts_with("answer: "));
        let f = Fake::value(Ok(enc("1", "1")));
        assert!(out("answer estimate sqrt(-1) + log(0)", Some(&f)).starts_with("answer: "));
        // Outside estimate they still are: `sqrt(2)` is the
        // exact root, and `sqrt(-1)` has none.
        assert_eq!(
            out("answer sqrt(2)", None),
            "answer: sqrt(2)\nevidence: computed"
        );
        assert_eq!(
            out("answer sqrt(-1)", None),
            "error at line 1, column 8\n  sqrt(-1) has no exact value\n  a negative number has no real square root"
        );
        assert_eq!(
            out("answer sin(1)", None),
            "error at line 1, column 8\n  sin(1) has no exact value\n  use: estimate sin(1)"
        );
        // Other library functions keep their literal checks inside estimate.
        assert!(
            out("answer estimate sqrt(sum(factors(0)))", None)
                .contains("factors needs a whole number of at least 1, found 0")
        );
        // `to N digits` from 1 to 1000.
        assert_eq!(
            out("answer estimate sqrt(2) to 0 digits", None),
            "error at line 1, column 28\n  digits needs a whole number from 1 to 1000, found 0"
        );
        assert_eq!(
            out("answer estimate sqrt(2) to 1001 digits", None),
            "error at line 1, column 28\n  digits needs a whole number from 1 to 1000, found 1001"
        );
        assert_eq!(
            out("answer 1 + estimate sqrt(2)", None),
            "error at line 1, column 12\n  an estimate cannot be used in a calculation\n  write: answer estimate sqrt(2)"
        );
    }

    #[test]
    fn the_estimate_is_charged_and_its_json_form() {
        let f = Fake::value(Ok(enc("1.41421356", "1.41421357")));
        let src = "answer estimate sqrt(2)";
        let units = UnitRegistry::new();
        let program = parse(src, &units.unit_names()).unwrap();
        let mut scope = Scope::new(Limits::DEFAULT);
        scope.math = true;
        let checked = check(&program, src, &scope).unwrap();
        let mut host = Host::new();
        let (result, _) = run_inner(
            &checked,
            &mut host,
            Limits::DEFAULT,
            RunOptions::default(),
            Some(&f),
        );
        // The statement and the estimate node.
        assert_eq!(result.steps_used, 2);
        assert_eq!(
            result.to_json(src),
            "{\"ok\": true, \"answer\": {\"text\": \"≈ 1.414213\", \"value\": {\"type\": \"estimate\", \"digits\": 6, \"printed\": \"1.414213\", \"lower\": {\"type\": \"number\", \"num\": \"1414213\", \"den\": \"1000000\"}, \"upper\": {\"type\": \"number\", \"num\": \"707107\", \"den\": \"500000\"}}}, \"checks\": [], \"proves\": [], \"evidence\": {\"kind\": \"estimated\", \"text\": \"estimated, 6 digits\", \"digits\": 6, \"tools\": []}, \"tool_log\": [], \"clock\": null, \"steps_used\": 2, \"error\": null}"
        );
    }

    #[test]
    fn fix_digits_matches_a_slow_truncation() {
        // Truncation towards zero by decimal text, compared on hostile bounds.
        fn slow(x: &Rat, n: u32) -> String {
            let neg = x.is_negative();
            let a = x.abs();
            let int = a.trunc();
            let mut frac = &a - &Rat::from_int(int.clone());
            let mut s = format!("{int}.");
            for _ in 0..n {
                frac = &frac * &Rat::from_i64(10);
                let d = frac.trunc();
                s.push_str(&d.to_string());
                frac = &frac - &Rat::from_int(d);
            }
            let zero = s.chars().all(|c| c == '0' || c == '.');
            if neg && !zero { format!("-{s}") } else { s }
        }
        crate::testkit::property("fix_digits", 0xe57, 500, |rng| {
            let den = rng.range_i64(1, 1_000_000);
            let num = rng.range_i64(-10_000_000, 10_000_000);
            let x = Rat::new(Int::from_i64(num), Int::from_i64(den)).unwrap();
            let n = rng.range_i64(1, 9) as u32;
            let mut b = Budget::new(Limits::DEFAULT);
            let got = fix_digits(&Enclosure::point(x.clone()), n, &mut b)
                .unwrap()
                .unwrap()
                .printed();
            if got == slow(&x, n) {
                Ok(())
            } else {
                Err(format!("{x} to {n}: {got} vs {}", slow(&x, n)))
            }
        });
    }
}

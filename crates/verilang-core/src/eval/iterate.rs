//! `repeat` and list building.
//!
//! Both report `computed`, combined with the evidence of what they evaluate.
//! List building walks its binders as an enumeration does (implementation
//! guide section 6.7): every domain that does not depend on an earlier
//! binder is computed first, in written order; a domain that depends on one
//! is computed when the walk reaches it. Binders are assigned in written
//! order, each over its domain in the domain's order; one step per value
//! given to one binder. The condition after `where` is decided at each
//! complete case, and the item evaluated when it holds.
//!
//! Both release memory at the end of each round (`eval/rounds.rs`): a case
//! of list building keeps the item it produced; a round of `repeat` keeps
//! the new state, and releases the old one.

use std::collections::BTreeSet;
use std::rc::Rc;

use crate::budget::BudgetError;
use crate::check::{Binder, CheckedExpr, Repeat, RepeatControl, Slot};
use crate::syntax::Span;
use crate::value::Value;

use super::{Ev, Interp, Items, Mark, Out, Progress, Rounds, Stop};

/// What the walk of a list building needs at every level.
struct Build<'a> {
    item: &'a CheckedExpr,
    binders: &'a [Binder],
    filter: Option<&'a CheckedExpr>,
    /// The domains computed before the walk, by group; `None` for one that
    /// depends on an earlier binder.
    fixed: Vec<Option<Rc<Items>>>,
}

/// Whether a binder group's domain reads a slot of an earlier group.
fn depends(binder: &Binder, earlier: &BTreeSet<Slot>) -> bool {
    binder
        .domain
        .expr()
        .is_some_and(|e| earlier.iter().any(|s| e.reads(*s)))
}

impl Interp<'_> {
    /// `[item for binders where filter]`.
    pub(super) fn build(
        &mut self,
        at: Span,
        item: &CheckedExpr,
        binders: &[Binder],
        filter: Option<&CheckedExpr>,
    ) -> Out {
        let mut ev = Ev::computed();
        let mut fixed = Vec::with_capacity(binders.len());
        let mut earlier = BTreeSet::new();
        for b in binders {
            if depends(b, &earlier) {
                fixed.push(None);
            } else {
                let (items, dev) = self.domain_ev(&b.domain)?;
                ev.combine(&dev);
                fixed.push(Some(Rc::new(items)));
            }
            earlier.extend(b.names.iter().map(|n| n.slot));
        }
        let cx = Build {
            item,
            binders,
            filter,
            fixed,
        };
        let mut out = Vec::new();
        let mut rounds = Rounds::new(self, ev.weight());
        self.build_group(&cx, 0, &mut out, &mut ev, &mut rounds)?;
        self.probe_items(at, out.iter().map(|v| (&item.ty, v)))?;
        let v = Value::list(out);
        self.charge_value(&v)?;
        Ok((v, ev))
    }

    /// The walk from binder group `g` on.
    fn build_group(
        &mut self,
        cx: &Build<'_>,
        g: usize,
        out: &mut Vec<Value>,
        ev: &mut Ev,
        rounds: &mut Rounds,
    ) -> Result<(), Stop> {
        let Some(binder) = cx.binders.get(g) else {
            // A complete case.
            if let Some(f) = cx.filter {
                let (holds, fev) = self.decide(f)?;
                ev.combine(&fev);
                if !holds {
                    return Ok(());
                }
            }
            let (v, iev) = self.eval(cx.item)?;
            ev.combine(&iev);
            rounds.keep(self, &v);
            out.push(v);
            return Ok(());
        };
        let items = match cx.fixed.get(g).cloned().flatten() {
            Some(items) => items,
            None => {
                let (items, dev) = self.domain_ev(&binder.domain)?;
                ev.combine(&dev);
                Rc::new(items)
            }
        };
        self.build_names(cx, g, 0, &items, out, ev, rounds)
    }

    /// The names of group `g` from the `k`-th on, each over `items`. Each
    /// value given to a name is a round, which keeps the items it produced.
    #[allow(clippy::too_many_arguments)]
    fn build_names(
        &mut self,
        cx: &Build<'_>,
        g: usize,
        k: usize,
        items: &Items,
        out: &mut Vec<Value>,
        ev: &mut Ev,
        rounds: &mut Rounds,
    ) -> Result<(), Stop> {
        let Some(name) = cx.binders.get(g).and_then(|b| b.names.get(k)) else {
            return self.build_group(cx, g.saturating_add(1), out, ev, rounds);
        };
        // One level of this walk per name, which the program's length alone
        // bounds: the stack guard of `Interp::eval_to` applies here too.
        if self.stack_spent() {
            return Err(Stop::Budget(BudgetError::Stack, Some(name.name.span)));
        }
        rounds.enter(self);
        for v in items.values() {
            let cost = Self::item_cost(items, &v);
            // The value before is dead once this one is bound.
            self.set_slot(name.slot, v)?;
            rounds.next(self, ev.weight())?;
            self.charge_bytes(cost)?;
            self.charge_case()?;
            self.build_names(cx, g, k.saturating_add(1), items, out, ev, rounds)?;
        }
        self.clear_slot(name.slot);
        rounds.leave(self, ev.weight())
    }

    /// Ends a round of `repeat` that began at `m`: the state it computed is
    /// kept, at most what the state before was kept at (`carried`, which
    /// includes the binder's value) plus what the round charged, and so is
    /// the binder's value now bound, `item` bytes, and what the evidence
    /// gained; the state before is released. Gives what the next round
    /// carries.
    fn end_round(
        &mut self,
        m: Mark,
        carried: u64,
        state: &Value,
        item: u64,
        gained: u64,
    ) -> Result<u64, Stop> {
        let cap = carried.saturating_add(self.charged_since(m));
        let kept = self.kept_cost(state, cap).saturating_add(item);
        if self.release(m.below(carried), kept.saturating_add(gained))? {
            Ok(kept)
        } else {
            // Nothing released: all that stands now stays.
            Ok(0)
        }
    }

    /// `repeat s from start (for x in domain | until cond): step`.
    pub(super) fn repeat(&mut self, r: &Repeat) -> Out {
        let (mut state, mut ev) = self.eval(&r.start)?;
        // What scratch holds for the state and the binder's value beyond
        // where the round began less it: nothing for the start, which was
        // charged before the first round and may be shared.
        let mut carried = 0u64;
        match &r.control {
            RepeatControl::For { name, domain, .. } => {
                let (items, dev) = self.domain_ev(domain)?;
                ev.combine(&dev);
                self.push_progress(Progress::Repeat { round: 0 });
                for v in items.values() {
                    let m = self.mark();
                    let weight = ev.weight();
                    self.bump_progress();
                    let item = Self::item_cost(&items, &v);
                    self.charge_bytes(item)?;
                    self.charge_case()?;
                    self.set_slot(r.state.slot, state)?;
                    self.set_slot(name.slot, v)?;
                    let (next, sev) = self.eval(&r.step)?;
                    ev.combine(&sev);
                    // The state before is dead once the new one is bound.
                    self.set_slot(r.state.slot, next.clone())?;
                    state = next;
                    let gained = ev.weight().saturating_sub(weight);
                    carried = self.end_round(m, carried, &state, item, gained)?;
                }
                self.clear_slot(name.slot);
                self.pop_progress();
            }
            RepeatControl::Until(cond) => {
                // Round 0 tests the start value; round K computes the K-th
                // value and tests it.
                self.push_progress(Progress::Repeat { round: 0 });
                loop {
                    let m = self.mark();
                    let weight = ev.weight();
                    self.charge_case()?;
                    self.set_slot(r.state.slot, state.clone())?;
                    let (done, cev) = self.decide(cond)?;
                    ev.combine(&cev);
                    if done {
                        break;
                    }
                    self.bump_progress();
                    let (next, sev) = self.eval(&r.step)?;
                    ev.combine(&sev);
                    self.set_slot(r.state.slot, next.clone())?;
                    state = next;
                    let gained = ev.weight().saturating_sub(weight);
                    carried = self.end_round(m, carried, &state, 0, gained)?;
                }
                self.pop_progress();
            }
        }
        self.clear_slot(r.state.slot);
        Ok((state, ev))
    }
}

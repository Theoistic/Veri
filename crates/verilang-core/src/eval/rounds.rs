//! Releasing memory at the end of a round (implementation guide section 6.5,
//! "Budgets").
//!
//! A looping form releases, at the end of each round, what the round built
//! and did not keep: scratch goes back to where it stood when the round
//! began, plus the cost of what the round kept. The kept value's cost is its
//! deep cost by the table, capped at what could have been charged for it, so
//! a release never raises the count, and its walk is charged as steps at the
//! rate `+` copies items.
//!
//! [`Mark`] is where a round began; [`Rounds`] keeps the marks of a walk of
//! nested binders (an enumeration, a list building, the counterexample walk
//! of `prove`), whose rounds nest.

use crate::check::Slot;
use crate::value::{Value, kept_cost};

use super::{Interp, Stop};

/// Values a kept value's walk reads per step: the rate at which `+` on lists
/// is charged for the items it copies.
pub(crate) const KEPT_READS_PER_STEP: u64 = 64;

/// Where scratch stood when a round began, and how many values had escaped
/// every round by then (`Interp::escape`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    scratch: u64,
    escapes: u64,
}

impl Mark {
    /// The mark `bytes` lower: where a round began, less what the form
    /// carries from round to round (the state of a `repeat`).
    pub fn below(self, bytes: u64) -> Mark {
        Mark {
            scratch: self.scratch.saturating_sub(bytes),
            ..self
        }
    }
}

impl Interp<'_> {
    /// Where the meter stands now, for a round that begins.
    pub fn mark(&self) -> Mark {
        Mark {
            scratch: self.budget.scratch_used(),
            escapes: self.escapes,
        }
    }

    /// The bytes charged to scratch since `m`, net of releases.
    pub fn charged_since(&self, m: Mark) -> u64 {
        self.budget.scratch_used().saturating_sub(m.scratch)
    }

    /// The cost of `v`, kept by a round, capped at `cap`
    /// ([`crate::value::kept_cost`]). The values read are counted, and
    /// charged as steps at the next [`Interp::release`], one per
    /// `KEPT_READS_PER_STEP` (64) of the round, rounded down. On the meter that
    /// never releases nothing is read.
    pub fn kept_cost(&mut self, v: &Value, cap: u64) -> u64 {
        if cap == 0 || !self.budget.releases() {
            return cap;
        }
        let (bytes, read) = kept_cost(v, cap);
        self.kept_reads = self.kept_reads.saturating_add(read);
        bytes
    }

    /// Ends a round that began at `m` and keeps `kept` bytes: scratch becomes
    /// at most `m`'s plus `kept`, and the walks of the kept values are
    /// charged. Gives false, releasing nothing, when a value escaped every
    /// round since `m` (`Interp::escape`); the caller then counts what
    /// stands now as the start of its next round.
    ///
    /// Soundness: when a round ends, all it built is dead but the kept value,
    /// what was pinned and the seen-set of `search` (whose new states and key
    /// nodes it keeps), since check records are made only at statements,
    /// errors end the run, evidence holds no value (what it gains is kept)
    /// and binder slots are cleared when their walk ends. What else could
    /// outlive a round makes it an escape and releases nothing: a tool call
    /// (the log holds its arguments and result), a key that clones a large
    /// value at a new place into the shared table of `value::key` (its pinned
    /// node charges are proportional to the nodes, not to the clones), a
    /// remembered result with evidence, a list newly held by the cache of
    /// possible-value sets of the enumeration.
    pub fn release(&mut self, m: Mark, kept: u64) -> Result<bool, Stop> {
        let reads = std::mem::take(&mut self.kept_reads);
        self.charge(reads / KEPT_READS_PER_STEP)?;
        self.forget_dead();
        if self.escapes != m.escapes {
            return Ok(false);
        }
        self.budget.release_to(m.scratch.saturating_add(kept));
        Ok(true)
    }

    /// Notes that a value built now may outlive every round open: no round
    /// open now releases.
    pub(crate) fn escape(&mut self) {
        self.escapes = self.escapes.saturating_add(1);
    }

    /// Unbinds `slot` of the current frame: a binder whose walk has left it,
    /// so that its last value does not outlive the round that charged it.
    pub fn clear_slot(&mut self, slot: Slot) {
        if let Some(b) = self.frames.last_mut().and_then(|f| f.get_mut(slot.index())) {
            *b = None;
        }
    }
}

/// The rounds of a walk of nested binders: one level per binder entered,
/// whose round is one value given to it with everything below.
#[derive(Debug)]
pub struct Rounds {
    /// Where the walk began.
    start: Mark,
    /// The bytes kept since the walk began: items, solutions, evidence.
    kept: u64,
    /// For each level, where its current round began and what was kept then.
    levels: Vec<(Mark, u64)>,
    /// The weight of the form's evidence when last measured.
    weight: u64,
}

impl Rounds {
    /// A walk that begins now, its evidence weighing `weight`
    /// ([`crate::evidence::Evidence::weight`]).
    pub fn new(interp: &Interp<'_>, weight: u64) -> Rounds {
        Rounds {
            start: interp.mark(),
            kept: 0,
            levels: Vec::new(),
            weight,
        }
    }

    /// The most a value kept now can cost: what the walk charged and has not
    /// kept yet.
    fn cap(&self, interp: &Interp<'_>) -> u64 {
        interp.charged_since(self.start).saturating_sub(self.kept)
    }

    /// Keeps `bytes`, at most what the walk charged and has not kept yet.
    pub fn keep_bytes(&mut self, interp: &Interp<'_>, bytes: u64) {
        let kept = bytes.min(self.cap(interp));
        self.kept = self.kept.saturating_add(kept);
    }

    /// Keeps `v`: its deep cost, at most what the walk charged and has not kept yet.
    pub fn keep(&mut self, interp: &mut Interp<'_>, v: &Value) {
        let cap = self.cap(interp);
        let kept = interp.kept_cost(v, cap);
        self.kept = self.kept.saturating_add(kept);
    }

    /// Keeps what the form's evidence gained since it was last measured.
    fn keep_weight(&mut self, interp: &Interp<'_>, weight: u64) {
        let gained = weight.saturating_sub(self.weight);
        self.weight = weight;
        self.keep_bytes(interp, gained);
    }

    /// Enters a level: its first round begins now.
    pub fn enter(&mut self, interp: &Interp<'_>) {
        self.levels.push((interp.mark(), self.kept));
    }

    /// Ends the round of the innermost level, whose next round begins now;
    /// `weight` is the form's evidence as it stands.
    pub fn next(&mut self, interp: &mut Interp<'_>, weight: u64) -> Result<(), Stop> {
        self.keep_weight(interp, weight);
        let Some((m, k)) = self.levels.last().copied() else {
            return Ok(());
        };
        if !interp.release(m, self.kept.saturating_sub(k))? {
            let now = (interp.mark(), self.kept);
            if let Some(top) = self.levels.last_mut() {
                *top = now;
            }
        }
        Ok(())
    }

    /// Leaves the innermost level; when it was the last, the walk ends and
    /// keeps only what it kept.
    pub fn leave(&mut self, interp: &mut Interp<'_>, weight: u64) -> Result<(), Stop> {
        self.levels.pop();
        if self.levels.is_empty() {
            self.keep_weight(interp, weight);
            interp.release(self.start, self.kept)?;
        }
        Ok(())
    }
}

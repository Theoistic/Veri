//! Limits and the fixed cost table.
//!
//! Budgets are counted, never timed. Every cost here is a constant or a
//! function of sizes the language defines, so the same program is charged the
//! same on every machine, whatever algorithm an implementation chooses. The
//! numbers are those of the implementation guide, section 6.5, "Budgets".
//!
//! [`Budget`] is the meter a run counts against these limits.

use crate::num::Rat;

/// The budgets of one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Steps the program may use.
    pub steps: u64,
    /// Bytes of values the program may build, counted from the table in [`memory`].
    pub memory_bytes: u64,
    /// Tool calls the program may make.
    pub tool_calls: u32,
    /// How deep calls may nest.
    pub depth: u32,
    /// The most decimal digits a number may have: those of its numerator,
    /// plus those of its denominator when that is not 1.
    pub number_digits: u64,
}

impl Limits {
    /// The limits of `veri run` and the corpus runner when nothing changes them.
    pub const DEFAULT: Limits = Limits {
        steps: 1_000_000,
        memory_bytes: 64 * 1024 * 1024,
        tool_calls: 32,
        depth: 500,
        number_digits: 100_000,
    };
}

impl Default for Limits {
    fn default() -> Self {
        Limits::DEFAULT
    }
}

/// What a program is charged in steps.
pub mod steps {
    /// Each node of the checked tree that is evaluated, statements included.
    pub const NODE: u64 = 1;
    /// A `define`, `type`, `unit`, `symbol` or `tool` statement.
    pub const DECLARATION: u64 = 1;
    /// Each case tried by `find`, `count`, `all` and `some`, which is one
    /// value given to one binder; each case of list building and
    /// `repeat … for`; each round of `repeat … until`; each state `search`
    /// takes from its frontier or queue; in `prove`, each value given to one
    /// variable by the counterexample search, every case and cases of a
    /// remainder.
    pub const CASE: u64 = 1;
    /// Each application of a narrowing part.
    pub const NARROWING: u64 = 1;
    /// A call to a `define` whose result is remembered.
    pub const REMEMBERED_CALL: u64 = 1;
    /// The fixed part of the library cost of a function. The call node's
    /// step is charged as well.
    pub const LIBRARY_CALL: u64 = 1;
    /// Per item of every list, set, map or text a library function is given,
    /// and per item of one it returns.
    pub const LIBRARY_ITEM: u64 = 1;
    /// The library cost of `contains` on a range.
    pub const CONTAINS_ON_RANGE: u64 = 1;
    /// Per term of each polynomial a symbolic `prove` method builds.
    pub const PROVE_TERM: u64 = 1;
    /// Per round of each loop of the math engine.
    pub const ENGINE_ROUND: u64 = 1;

    /// The library cost of a function with the ordinary cost: 1, plus 1 per
    /// item given, plus 1 per item returned.
    pub const fn library(items_given: u64, items_returned: u64) -> u64 {
        LIBRARY_CALL
            .saturating_add(items_given.saturating_mul(LIBRARY_ITEM))
            .saturating_add(items_returned.saturating_mul(LIBRARY_ITEM))
    }

    /// The library cost of `sort` on `n` items: `n * ceil(log2(n + 1))`.
    pub const fn sort(n: u64) -> u64 {
        // ceil(log2(n + 1)) is the number of bits needed to write n.
        let bits = (u64::BITS - n.leading_zeros()) as u64;
        n.saturating_mul(bits)
    }

    /// The library cost of `is_prime(n)`: 1, plus the cube of the number of
    /// decimal digits of `n`.
    pub const fn is_prime(decimal_digits: u64) -> u64 {
        let cube = decimal_digits
            .saturating_mul(decimal_digits)
            .saturating_mul(decimal_digits);
        cube.saturating_add(1)
    }

    /// The library cost of `factors(n)` and `prime_factors(n)`: 1, plus the
    /// whole part of the square root of `n`. The caller passes that whole
    /// part, held at `u64::MAX` if it is larger.
    pub const fn factors(whole_root: u64) -> u64 {
        whole_root.saturating_add(1)
    }

    /// Addition, subtraction or comparison of whole numbers, beyond the node
    /// step. `limbs` is the largest size, in 64-bit limbs, of any numerator
    /// or denominator among the operands and the result.
    pub const fn whole_add(limbs: u64) -> u64 {
        if limbs <= 1 { 0 } else { limbs }
    }

    /// Any other number operation, beyond the node step: multiplication,
    /// division, `div`, `mod`, powers, roots, gcd, any operation on
    /// fractions, conversion to or from decimal text. The cost is
    /// `ceil(limbs² / 64)`, with `limbs` as in [`whole_add`].
    pub const fn number_other(limbs: u64) -> u64 {
        if limbs <= 1 {
            0
        } else {
            limbs.saturating_mul(limbs).div_ceil(64)
        }
    }
}

/// What a value is charged in bytes when it is built. The count comes from
/// this table and never from the machine's own sizes.
pub mod memory {
    /// Every value, as a fixed amount.
    pub const VALUE: u64 = 16;
    /// A number: per limb of numerator and denominator. A number that fits
    /// in one limb counts one limb each.
    pub const NUMBER_LIMB: u64 = 8;
    /// Text: per character.
    pub const TEXT_CHARACTER: u64 = 4;
    /// A list or set: per item.
    pub const LIST_ITEM: u64 = 8;
    /// A map: per entry.
    pub const MAP_ENTRY: u64 = 16;
    /// A record: per field.
    pub const RECORD_FIELD: u64 = 8;
    /// A quantity: per unit atom, on top of its number.
    pub const UNIT_ATOM: u64 = 8;
    /// A formula: per node, on top of its numbers.
    pub const FORMULA_NODE: u64 = 16;
    /// A state in the seen-set of `search`: its parent link.
    pub const SEEN_PARENT_LINK: u64 = 16;
}

/// Which budget ran out. The evaluator turns it into the diagnostic, adding
/// for steps how far the program got (`in find, N cases tried`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BudgetError {
    /// [`Limits::steps`]: the error `out_of_steps`.
    Steps,
    /// [`Limits::memory_bytes`]: the error `out_of_memory`.
    Memory,
    /// [`Limits::tool_calls`]: the error `out_of_tool_calls`.
    ToolCalls,
    /// [`Limits::depth`]: the error `too_deep_calls`.
    Depth,
    /// [`Limits::number_digits`]: the error `number_too_large`.
    Digits,
}

/// The run-time meter: what one run has used of each budget.
///
/// A charge that brings a count above its limit is refused with the
/// [`BudgetError`] of that budget; a count exactly at its limit is allowed.
/// The refused charge is still added to the count (saturating), so a count
/// can end above its limit only after an error. All counting saturates at the
/// type's maximum, and nothing here panics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Budget {
    limits: Limits,
    steps: u64,
    memory: u64,
    tool_calls: u32,
    depth: u32,
}

impl Budget {
    /// A meter with nothing used.
    pub const fn new(limits: Limits) -> Budget {
        Budget {
            limits,
            steps: 0,
            memory: 0,
            tool_calls: 0,
            depth: 0,
        }
    }

    /// The limits the meter counts against.
    pub const fn limits(&self) -> &Limits {
        &self.limits
    }

    /// Charges `steps`. Refused when the total would pass [`Limits::steps`].
    pub fn charge(&mut self, steps: u64) -> Result<(), BudgetError> {
        self.steps = self.steps.saturating_add(steps);
        if self.steps > self.limits.steps || walk::spent() {
            Err(BudgetError::Steps)
        } else {
            Ok(())
        }
    }

    /// Steps used so far.
    pub const fn steps_used(&self) -> u64 {
        self.steps
    }

    /// Steps left before [`Limits::steps`]; zero once it is reached.
    pub const fn steps_remaining(&self) -> u64 {
        self.limits.steps.saturating_sub(self.steps)
    }

    /// Charges `bytes` of memory, counted from the table in [`memory`].
    /// Refused when the total would pass [`Limits::memory_bytes`].
    pub fn charge_memory(&mut self, bytes: u64) -> Result<(), BudgetError> {
        self.memory = self.memory.saturating_add(bytes);
        if walk::spent() {
            // The walk meter is spent: the run ends in `out_of_steps`.
            Err(BudgetError::Steps)
        } else if self.memory > self.limits.memory_bytes {
            Err(BudgetError::Memory)
        } else {
            Ok(())
        }
    }

    /// Bytes charged so far.
    pub const fn memory_used(&self) -> u64 {
        self.memory
    }

    /// Counts one tool call. Refused, without counting, when
    /// [`Limits::tool_calls`] calls have been made already: the call must not
    /// happen.
    pub fn count_tool_call(&mut self) -> Result<(), BudgetError> {
        if self.tool_calls >= self.limits.tool_calls {
            return Err(BudgetError::ToolCalls);
        }
        self.tool_calls = self.tool_calls.saturating_add(1);
        Ok(())
    }

    /// Tool calls made so far.
    pub const fn tool_calls_used(&self) -> u32 {
        self.tool_calls
    }

    /// Enters a call. Refused, without entering, when [`Limits::depth`] calls
    /// are open already, so at most that many calls nest.
    pub fn enter(&mut self) -> Result<(), BudgetError> {
        if self.depth >= self.limits.depth {
            return Err(BudgetError::Depth);
        }
        self.depth = self.depth.saturating_add(1);
        Ok(())
    }

    /// Leaves a call entered with [`Budget::enter`].
    pub fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// How many calls are open.
    pub const fn depth(&self) -> u32 {
        self.depth
    }

    /// Checks a number result against [`Limits::number_digits`]: its digits
    /// are those of the numerator, plus those of the denominator when that is
    /// not 1. The step cost of the operation is charged separately, before.
    pub fn check_digits(&self, value: &Rat) -> Result<(), BudgetError> {
        if value.fits_digits(self.limits.number_digits) {
            Ok(())
        } else {
            Err(BudgetError::Digits)
        }
    }

    /// Charges an addition, subtraction or comparison of whole numbers,
    /// beyond its node step: `limbs` is the largest size of any operand or
    /// the result ([`steps::whole_add`]).
    pub fn charge_whole_add(&mut self, limbs: u64) -> Result<(), BudgetError> {
        self.charge(steps::whole_add(limbs))
    }

    /// Charges any other number operation, beyond its node step: `limbs` is
    /// the largest size of any numerator or denominator among the operands
    /// and the result ([`steps::number_other`]).
    pub fn charge_number_op(&mut self, limbs: u64) -> Result<(), BudgetError> {
        self.charge(steps::number_other(limbs))
    }

    /// Charges an addition, subtraction or comparison from its operands and
    /// result: by [`steps::whole_add`] when every one is whole, otherwise as
    /// an operation on fractions, by [`steps::number_other`].
    pub fn charge_add_like(&mut self, numbers: &[&Rat]) -> Result<(), BudgetError> {
        let limbs = max_limbs(numbers);
        if numbers.iter().all(|n| n.is_whole()) {
            self.charge_whole_add(limbs)
        } else {
            self.charge_number_op(limbs)
        }
    }

    /// Charges any other number operation from its operands and result, by
    /// [`steps::number_other`].
    pub fn charge_other_op(&mut self, numbers: &[&Rat]) -> Result<(), BudgetError> {
        self.charge_number_op(max_limbs(numbers))
    }
}

/// The walk meter: a bound on the work of walks over values.
///
/// A value can share its parts, so its size as a tree can be exponential in
/// the memory it was charged (`[a, a]` nested forty times). The walks that
/// visit a value's tree (comparing, ordering, hashing, printing, measuring,
/// checking a type, writing JSON) count the values they visit here, one unit
/// each, against an allowance of [`NODES_PER_STEP`] times the run's step
/// limit. The count is separate from the steps: no step count changes.
///
/// `Ord` and `Hash` take no context, so the meter is kept per thread. The
/// evaluator arms it for a run ([`arm`]) and the guard disarms it however the
/// run ends; disarmed, walks are not metered. When the allowance is used up,
/// the walk in progress stops at once with a harmless result and the meter is
/// [`spent`]: every charge of a [`Budget`] then fails with
/// [`BudgetError::Steps`], and the evaluator ends the run with `out_of_steps`,
/// so no result computed after that escapes.
pub mod walk {
    use std::cell::Cell;

    /// Values a walk may visit per step of the run's step limit: the ratio
    /// of the evaluator's nesting probe.
    pub const NODES_PER_STEP: u64 = 16;

    std::thread_local! {
        /// Values left to visit; `u64::MAX` when disarmed, which no walk
        /// can use up.
        static LEFT: Cell<u64> = const { Cell::new(u64::MAX) };
        /// Whether a walk wanted more than was left.
        static SPENT: Cell<bool> = const { Cell::new(false) };
        /// The allowance armed, for [`used`].
        static ALLOWANCE: Cell<u64> = const { Cell::new(u64::MAX) };
    }

    /// Disarms the meter when dropped, restoring what was there before.
    #[derive(Debug)]
    #[must_use = "the meter is disarmed when the guard is dropped"]
    pub struct Guard {
        left: u64,
        spent: bool,
        allowance: u64,
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            LEFT.with(|c| c.set(self.left));
            SPENT.with(|c| c.set(self.spent));
            ALLOWANCE.with(|c| c.set(self.allowance));
        }
    }

    /// Arms the meter with an allowance of [`NODES_PER_STEP`] values per
    /// step of `steps` (saturating) until the guard is dropped.
    pub fn arm(steps: u64) -> Guard {
        arm_nodes(steps.saturating_mul(NODES_PER_STEP))
    }

    /// Arms the meter with an allowance of `nodes` values.
    pub fn arm_nodes(nodes: u64) -> Guard {
        let guard = Guard {
            left: LEFT.with(Cell::get),
            spent: SPENT.with(Cell::get),
            allowance: ALLOWANCE.with(Cell::get),
        };
        LEFT.with(|c| c.set(nodes));
        SPENT.with(|c| c.set(false));
        ALLOWANCE.with(|c| c.set(nodes));
        guard
    }

    /// Counts `n` values visited. False, and the meter spent, when fewer are
    /// left: the walk stops at once.
    #[inline]
    pub fn tick(n: u64) -> bool {
        LEFT.with(|c| {
            let left = c.get();
            if left >= n {
                c.set(left - n);
                true
            } else {
                c.set(0);
                SPENT.with(|s| s.set(true));
                false
            }
        })
    }

    /// Whether a walk has wanted more than the allowance.
    #[inline]
    pub fn spent() -> bool {
        SPENT.with(Cell::get)
    }

    /// Whether the meter is armed with an allowance below `u64::MAX` (one
    /// of `u64::MAX` meters nothing).
    pub fn armed() -> bool {
        ALLOWANCE.with(Cell::get) != u64::MAX
    }

    /// The values counted since the meter was armed; 0 when it is not
    /// armed (a disarmed meter counts down from `u64::MAX`, which no walk
    /// can reach, and nothing reads that count).
    pub fn used() -> u64 {
        if !armed() {
            return 0;
        }
        ALLOWANCE
            .with(Cell::get)
            .saturating_sub(LEFT.with(Cell::get))
    }
}

/// The largest size, in 64-bit limbs, of any numerator or denominator among
/// `numbers`; a number that fits in one limb counts one. Zero for no numbers.
pub fn max_limbs(numbers: &[&Rat]) -> u64 {
    numbers
        .iter()
        .map(|n| u64::try_from(n.limbs()).unwrap_or(u64::MAX))
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_those_of_the_guide() {
        let limits = Limits::default();
        assert_eq!(limits.steps, 1_000_000);
        assert_eq!(limits.memory_bytes, 67_108_864);
        assert_eq!(limits.tool_calls, 32);
        assert_eq!(limits.depth, 500);
        assert_eq!(limits.number_digits, 100_000);
    }

    #[test]
    fn sort_cost_is_n_times_ceil_log2_of_n_plus_1() {
        // (n, ceil(log2(n + 1))), worked by hand.
        let cases = [
            (0, 0),
            (1, 1),
            (2, 2),
            (3, 2),
            (4, 3),
            (7, 3),
            (8, 4),
            (1000, 10),
            (1023, 10),
            (1024, 11),
        ];
        for (n, log) in cases {
            assert_eq!(steps::sort(n), n * log, "sort({n})");
        }
        assert_eq!(steps::sort(u64::MAX), u64::MAX);
    }

    #[test]
    fn is_prime_and_factors_costs() {
        assert_eq!(steps::is_prime(1), 2);
        assert_eq!(steps::is_prime(10), 1001);
        assert_eq!(steps::is_prime(u64::MAX), u64::MAX);
        assert_eq!(steps::factors(0), 1);
        assert_eq!(steps::factors(31), 32);
        assert_eq!(steps::factors(u64::MAX), u64::MAX);
    }

    #[test]
    fn number_costs() {
        // One limb costs nothing beyond the node.
        assert_eq!(steps::whole_add(0), 0);
        assert_eq!(steps::whole_add(1), 0);
        assert_eq!(steps::number_other(1), 0);
        // Otherwise n, or ceil(n² / 64).
        assert_eq!(steps::whole_add(2), 2);
        assert_eq!(steps::whole_add(1000), 1000);
        assert_eq!(steps::number_other(2), 1);
        assert_eq!(steps::number_other(8), 1);
        assert_eq!(steps::number_other(9), 2);
        assert_eq!(steps::number_other(16), 4);
        assert_eq!(steps::number_other(1000), 15_625);
        assert_eq!(steps::number_other(u64::MAX), u64::MAX.div_ceil(64));
    }

    #[test]
    fn library_cost() {
        assert_eq!(steps::library(0, 0), 1);
        assert_eq!(steps::library(5, 3), 9);
        assert_eq!(steps::library(u64::MAX, 1), u64::MAX);
    }
}

#[cfg(test)]
mod meter_tests {
    use super::*;
    use crate::num::Int;

    fn limits(steps: u64, memory_bytes: u64, tool_calls: u32, depth: u32, digits: u64) -> Limits {
        Limits {
            steps,
            memory_bytes,
            tool_calls,
            depth,
            number_digits: digits,
        }
    }

    #[test]
    fn steps_exactly_at_the_limit_pass_and_one_over_fails() {
        let mut b = Budget::new(limits(10, 0, 0, 0, 1));
        assert_eq!(b.charge(4), Ok(()));
        assert_eq!(b.steps_remaining(), 6);
        assert_eq!(b.charge(6), Ok(()));
        assert_eq!(b.steps_used(), 10);
        assert_eq!(b.steps_remaining(), 0);
        assert_eq!(b.charge(0), Ok(()));
        assert_eq!(b.charge(1), Err(BudgetError::Steps));
        assert_eq!(b.steps_remaining(), 0);
        // A zero limit refuses the first step.
        let mut z = Budget::new(limits(0, 0, 0, 0, 1));
        assert_eq!(z.charge(0), Ok(()));
        assert_eq!(z.charge(1), Err(BudgetError::Steps));
    }

    #[test]
    fn counts_saturate_at_the_maximum() {
        let mut b = Budget::new(limits(u64::MAX, u64::MAX, u32::MAX, u32::MAX, u64::MAX));
        assert_eq!(b.charge(u64::MAX), Ok(()));
        assert_eq!(b.charge(u64::MAX), Ok(()));
        assert_eq!(b.steps_used(), u64::MAX);
        assert_eq!(b.steps_remaining(), 0);
        assert_eq!(b.charge_memory(u64::MAX), Ok(()));
        assert_eq!(b.charge_memory(1), Ok(()));
        assert_eq!(b.memory_used(), u64::MAX);
        let mut small = Budget::new(limits(5, 5, 0, 0, 1));
        assert_eq!(small.charge(u64::MAX), Err(BudgetError::Steps));
        assert_eq!(small.charge(u64::MAX), Err(BudgetError::Steps));
        assert_eq!(small.steps_used(), u64::MAX);
        assert_eq!(small.charge_memory(u64::MAX), Err(BudgetError::Memory));
    }

    #[test]
    fn memory_at_the_limit() {
        let mut b = Budget::new(limits(0, 64, 0, 0, 1));
        assert_eq!(b.charge_memory(48), Ok(()));
        assert_eq!(b.charge_memory(16), Ok(()));
        assert_eq!(b.memory_used(), 64);
        assert_eq!(b.charge_memory(1), Err(BudgetError::Memory));
    }

    #[test]
    fn tool_calls_stop_at_the_limit_without_counting() {
        let mut b = Budget::new(limits(0, 0, 2, 0, 1));
        assert_eq!(b.count_tool_call(), Ok(()));
        assert_eq!(b.count_tool_call(), Ok(()));
        assert_eq!(b.count_tool_call(), Err(BudgetError::ToolCalls));
        assert_eq!(b.tool_calls_used(), 2);
        let mut max = Budget::new(limits(0, 0, u32::MAX, 0, 1));
        max.tool_calls = u32::MAX - 1;
        assert_eq!(max.count_tool_call(), Ok(()));
        assert_eq!(max.count_tool_call(), Err(BudgetError::ToolCalls));
        assert_eq!(max.tool_calls_used(), u32::MAX);
    }

    #[test]
    fn depth_allows_exactly_the_limit() {
        let mut b = Budget::new(limits(0, 0, 0, 3, 1));
        for _ in 0..3 {
            assert_eq!(b.enter(), Ok(()));
        }
        assert_eq!(b.depth(), 3);
        assert_eq!(b.enter(), Err(BudgetError::Depth));
        assert_eq!(b.depth(), 3);
        b.leave();
        assert_eq!(b.enter(), Ok(()));
        for _ in 0..10 {
            b.leave();
        }
        assert_eq!(b.depth(), 0);
    }

    #[test]
    fn digits_of_a_result() {
        let b = Budget::new(limits(0, 0, 0, 0, 5));
        assert_eq!(b.check_digits(&Rat::from_i64(99_999)), Ok(()));
        assert_eq!(b.check_digits(&Rat::from_i64(-99_999)), Ok(()));
        assert_eq!(
            b.check_digits(&Rat::from_i64(100_000)),
            Err(BudgetError::Digits)
        );
        // 1/7 has two digits, 123/7 four, 1234/77 six.
        let frac = |n: i64, d: i64| Rat::new(Int::from_i64(n), Int::from_i64(d)).unwrap();
        assert_eq!(b.check_digits(&frac(123, 7)), Ok(()));
        assert_eq!(b.check_digits(&frac(1234, 7)), Ok(()));
        assert_eq!(b.check_digits(&frac(1234, 77)), Err(BudgetError::Digits));
    }

    #[test]
    fn number_operations_charge_by_the_table() {
        let big = Rat::from_int(Int::from_i128(1i128 << 70)); // two limbs
        let one = Rat::from_i64(1);
        let half = Rat::new(Int::from_i64(1), Int::from_i64(2)).unwrap();
        assert_eq!(max_limbs(&[]), 0);
        assert_eq!(max_limbs(&[&one, &big]), 2);

        let mut b = Budget::new(Limits::DEFAULT);
        b.charge_add_like(&[&one, &one, &one]).unwrap();
        assert_eq!(b.steps_used(), 0);
        b.charge_add_like(&[&big, &one, &big]).unwrap();
        assert_eq!(b.steps_used(), 2);
        // A fraction among two-limb numbers: ceil(4 / 64) = 1.
        b.charge_add_like(&[&big, &half, &big]).unwrap();
        assert_eq!(b.steps_used(), 3);
        b.charge_other_op(&[&big, &big, &big]).unwrap();
        assert_eq!(b.steps_used(), 4);
        b.charge_whole_add(1000).unwrap();
        assert_eq!(b.steps_used(), 1004);
        b.charge_number_op(1000).unwrap();
        assert_eq!(b.steps_used(), 1004 + 15_625);
    }
}

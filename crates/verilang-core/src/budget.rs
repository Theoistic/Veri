//! Limits and the fixed cost table.
//!
//! Budgets are counted, never timed. Every cost here is a constant or a
//! function of sizes the language defines, so the same program is charged the
//! same on every machine, whatever algorithm an implementation chooses. The
//! numbers are those of the implementation guide, section 6.5, "Budgets".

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

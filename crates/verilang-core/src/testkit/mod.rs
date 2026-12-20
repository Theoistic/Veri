//! Feature `testkit`: a seeded generator, property loops and text comparison for tests. No file I/O.
//!
//! This stands in for what would normally come from third-party crates. It is
//! compiled for this crate's own tests and, behind the feature `testkit`, for
//! the tests of the other crates. It adds code and changes none.

use std::fmt::Write as _;

/// Sets, for the current thread, whether the parser reads every chain of
/// three or more terms of one left-grouped level (`a + b + c`, `p and q and
/// r`) as a flat chain, which it otherwise builds only for a chain too long
/// for the nesting limit. A test runs programs both ways and compares what
/// they print: the flat chain must mean exactly what the tree means. Off
/// unless set.
pub fn force_flat(on: bool) {
    crate::syntax::FORCE_FLAT.with(|f| f.set(on));
}

/// A seeded generator: SplitMix64. The same seed gives the same values on
/// every machine.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// A generator that starts from `seed`.
    pub fn new(seed: u64) -> Rng {
        Rng { state: seed }
    }

    /// The next 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A value from 0 up to, but not including, `bound`. Gives 0 when `bound` is 0.
    pub fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        // Rejection keeps every value equally likely.
        let zone = u64::MAX - (u64::MAX % bound);
        loop {
            let value = self.next_u64();
            if value < zone {
                return value % bound;
            }
        }
    }

    /// A value from `lo` to `hi`, both included. Gives `lo` when `hi < lo`.
    pub fn range_i64(&mut self, lo: i64, hi: i64) -> i64 {
        if hi <= lo {
            return lo;
        }
        let width = (hi as i128 - lo as i128 + 1) as u128;
        let offset = if width > u64::MAX as u128 {
            self.next_u64()
        } else {
            self.below(width as u64)
        };
        (lo as i128 + offset as i128) as i64
    }

    /// A position from 0 up to, but not including, `len`. Gives 0 when `len` is 0.
    pub fn index(&mut self, len: usize) -> usize {
        self.below(len as u64) as usize
    }

    /// True with probability `numerator / denominator`.
    pub fn chance(&mut self, numerator: u64, denominator: u64) -> bool {
        self.below(denominator) < numerator
    }

    /// One item of a slice that is not empty.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.index(items.len())]
    }

    /// A whole number whose size is spread over many magnitudes, so that small
    /// values, values near a limb boundary and large values all turn up.
    pub fn spread_u64(&mut self) -> u64 {
        let bits = self.below(65) as u32;
        if bits == 0 {
            return 0;
        }
        let value = self.next_u64() >> (64 - bits);
        match self.below(8) {
            0 => u64::MAX >> (64 - bits),
            1 => 1u64 << (bits - 1),
            _ => value,
        }
    }
}

/// Runs `body` on `cases` generators, each with its own seed derived from
/// `seed`. A failing case reports the property's name and the seed of that
/// case, so that `property_case` can run it again alone.
///
/// `body` returns `Err` with a description when the property does not hold.
pub fn property<F>(name: &str, seed: u64, cases: u32, mut body: F)
where
    F: FnMut(&mut Rng) -> Result<(), String>,
{
    let mut seeds = Rng::new(seed);
    for case in 0..cases {
        let case_seed = seeds.next_u64();
        let mut rng = Rng::new(case_seed);
        if let Err(why) = body(&mut rng) {
            panic!("property {name} failed at case {case} (seed {case_seed:#018x}): {why}");
        }
    }
}

/// Runs `body` once with the seed a failing [`property`] reported.
pub fn property_case<F>(name: &str, case_seed: u64, mut body: F)
where
    F: FnMut(&mut Rng) -> Result<(), String>,
{
    let mut rng = Rng::new(case_seed);
    if let Err(why) = body(&mut rng) {
        panic!("property {name} failed (seed {case_seed:#018x}): {why}");
    }
}

/// Compares two texts line by line. `Ok` when they are the same; otherwise a
/// short description of the first line that differs, for a test to print.
pub fn compare_text(expected: &str, actual: &str) -> Result<(), String> {
    if expected == actual {
        return Ok(());
    }
    let mut expected_lines = expected.split('\n');
    let mut actual_lines = actual.split('\n');
    let mut line = 1usize;
    loop {
        match (expected_lines.next(), actual_lines.next()) {
            (Some(e), Some(a)) if e == a => line += 1,
            (e, a) => {
                let mut out = String::new();
                let _ = writeln!(out, "texts differ at line {line}");
                let _ = writeln!(out, "  expected: {}", show(e));
                let _ = write!(out, "  actual:   {}", show(a));
                return Err(out);
            }
        }
    }
}

/// A line as a test failure shows it: quoted, with escapes, or a note that the
/// text ended.
fn show(line: Option<&str>) -> String {
    match line {
        Some(text) => format!("{text:?}"),
        None => "(the text ends here)".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_values() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        // The published first outputs of SplitMix64 from seed 0.
        let mut zero = Rng::new(0);
        assert_eq!(zero.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(zero.next_u64(), 0x6E78_9E6A_A1B9_65F4);
    }

    #[test]
    fn ranges_stay_inside_their_ends() {
        let mut rng = Rng::new(1);
        for _ in 0..1000 {
            let value = rng.range_i64(-3, 3);
            assert!((-3..=3).contains(&value));
            assert!(rng.below(5) < 5);
        }
        assert_eq!(rng.below(0), 0);
        assert_eq!(rng.range_i64(4, 4), 4);
        let _ = rng.range_i64(i64::MIN, i64::MAX);
    }

    #[test]
    fn compare_text_names_the_first_line_that_differs() {
        assert!(compare_text("a\nb", "a\nb").is_ok());
        let why = compare_text("a\nb\nc", "a\nx\nc").unwrap_err();
        assert!(why.contains("line 2"), "{why}");
        let why = compare_text("a", "a\n").unwrap_err();
        assert!(why.contains("line 2"), "{why}");
    }

    #[test]
    #[should_panic(expected = "seed")]
    fn a_failing_property_reports_its_seed() {
        property("always fails", 3, 4, |_| Err("no".to_string()));
    }
}

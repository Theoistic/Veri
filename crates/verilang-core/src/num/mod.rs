//! Arbitrary-size whole numbers and exact fractions. Imports nothing. Every result rests on it.
//!
//! Trusted for: every exact number in a result, `computed` and `proved` results included. A
//! change here needs two reviewers (implementation guide, section 4).
//!
//! - [`Nat`]: unsigned, `Vec<u64>` limbs, little-endian, no leading zero limb.
//! - [`Int`]: sign and magnitude, with an inline, allocation-free form for values that fit in
//!   an `i64`.
//! - [`Rat`]: an `Int` numerator over a positive denominator, always reduced. The denominator
//!   is kept as a positive [`Int`] rather than a [`Nat`] so that a small fraction clones
//!   without allocating; [`Rat::denom`] returns it.
//!
//! Everything is exact: no floating point, no `unsafe`, `u128` intermediates for limb
//! arithmetic. No operation panics; the ones that can fail return [`NumError`], which other
//! modules turn into a diagnostic.
//!
//! **Sizes.** `limbs()` counts 64-bit limbs, zero and every one-limb value counting one;
//! `bit_len()` is the bit length of the magnitude; `decimal_digits()` is exact and costs
//! O(limbs) except when the value is within about 2^-56 of a power of ten, where one exact
//! power of ten is computed. [`Rat::digits`] is "the digits of a number" of guide section 4.
//! [`power_too_large`] is the refusal of a power before it is computed.

/// Implements `+`, `-` or `*` for every mix of owned and borrowed operands from one function
/// taking two references.
macro_rules! forward_binop {
    ($t:ty, $tr:ident, $method:ident, $imp:path) => {
        impl std::ops::$tr<&$t> for &$t {
            type Output = $t;
            fn $method(self, rhs: &$t) -> $t {
                $imp(self, rhs)
            }
        }
        impl std::ops::$tr<$t> for $t {
            type Output = $t;
            fn $method(self, rhs: $t) -> $t {
                $imp(&self, &rhs)
            }
        }
        impl std::ops::$tr<&$t> for $t {
            type Output = $t;
            fn $method(self, rhs: &$t) -> $t {
                $imp(&self, rhs)
            }
        }
        impl std::ops::$tr<$t> for &$t {
            type Output = $t;
            fn $method(self, rhs: $t) -> $t {
                $imp(self, &rhs)
            }
        }
    };
}

mod div;
mod gcd;
mod int;
mod mul;
mod nat;
mod pow;
mod radix;
mod rat;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod vector_tests;

pub use int::Int;
pub use nat::Nat;
pub use pow::{PROVEN_PRIME_BOUND, power_too_large};
pub use rat::Rat;

/// Why a number operation has no result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NumError {
    /// Division, `div` or `mod` by zero, or zero to a negative power.
    DivisionByZero,
    /// A fractional power or root whose result is not an exact fraction.
    NoExactRoot,
    /// The result must have more decimal digits than the limit allows.
    TooLarge,
    /// Text that is not a number in the accepted form.
    InvalidText,
}

impl std::fmt::Display for NumError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            NumError::DivisionByZero => "division by zero",
            NumError::NoExactRoot => "no exact root",
            NumError::TooLarge => "number too large",
            NumError::InvalidText => "not a number",
        })
    }
}

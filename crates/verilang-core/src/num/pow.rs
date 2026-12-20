//! Powers, integer roots, perfect-power tests, modular powers and primality.

use super::NumError;
use super::nat::Nat;
use super::rat::Rat;

/// `base^e` by square-and-multiply. The caller bounds the size of the result.
pub(super) fn pow_nat(base: &Nat, e: u64) -> Nat {
    if e == 0 {
        return Nat::one();
    }
    if base.is_zero() || base.is_one() {
        return base.clone();
    }
    let mut result = base.clone();
    for bit in (0..63 - e.leading_zeros()).rev() {
        result = &result * &result;
        if (e >> bit) & 1 == 1 {
            result = &result * base;
        }
    }
    result
}

/// Whether the power `base^exp` must be refused before it is computed (guide section 4): when
/// `|exp|` times one less than the larger of the bit lengths of the numerator and the
/// denominator of `base` is greater than four times `digit_limit`. For a fractional exponent
/// `p/q` the comparison is `|p| · (bits - 1) > 4 · digit_limit · q`, that is, it uses the value
/// of the exponent. Costs O(limbs of the exponent).
pub fn power_too_large(base: &Rat, exp: &Rat, digit_limit: u64) -> bool {
    let bits = base
        .numer()
        .bit_len()
        .max(base.denom().bit_len())
        .saturating_sub(1);
    if bits == 0 {
        return false;
    }
    let lhs = exp.numer().magnitude().mul_u64(bits);
    let rhs = exp.denom().magnitude() * Nat::from_u128(u128::from(digit_limit) * 4);
    lhs > rhs
}

impl Nat {
    /// `self^e`. The caller bounds the size of the result, for example with
    /// [`power_too_large`]; the interpreter's checked path is [`Rat::pow`].
    pub fn pow(&self, e: u64) -> Nat {
        pow_nat(self, e)
    }

    /// `floor(self^(1/k))`, or `None` for `k = 0`.
    pub fn root_floor(&self, k: u64) -> Option<Nat> {
        if k == 0 {
            return None;
        }
        if self.is_zero() || k == 1 {
            return Some(self.clone());
        }
        let b = self.bit_len();
        if k >= b {
            // 1 <= self < 2^b <= 2^k, so the root is 1.
            return Some(Nat::one());
        }
        let r = b.div_ceil(k); // the root has at most r bits
        if r <= 64 {
            return Some(Nat::from_u64(root_bits(self, k, r)));
        }
        // A first value above the root from the top bits: with m = floor(self / 2^(k·s)) and
        // t = floor(m^(1/k)), self < (m + 1)·2^(k·s) <= ((t + 1)·2^s)^k.
        let s = r - 64;
        let m = self.shr(k.saturating_mul(s));
        let t = root_bits(&m, k, 64);
        let mut x = Nat::from_u128(u128::from(t) + 1).shl(s);
        // Newton from above: decreases strictly until it reaches floor(root).
        loop {
            let xk1 = pow_nat(&x, k - 1);
            let Ok((q, _)) = self.div_rem(&xk1) else {
                return Some(x);
            };
            let Ok((y, _)) = (&x.mul_u64(k - 1) + &q).div_rem(&Nat::from_u64(k)) else {
                return Some(x);
            };
            if y >= x {
                return Some(x);
            }
            x = y;
        }
    }

    /// The whole `k`-th root when `self` is a perfect `k`-th power; `None` otherwise or for
    /// `k = 0`.
    pub fn exact_root(&self, k: u64) -> Option<Nat> {
        let r = self.root_floor(k)?;
        if pow_nat(&r, k) == *self {
            Some(r)
        } else {
            None
        }
    }

    /// `floor(sqrt(self))`.
    pub fn isqrt(&self) -> Nat {
        self.root_floor(2).unwrap_or_default()
    }

    /// Whether `self` is the square of a whole number.
    pub fn is_perfect_square(&self) -> bool {
        // Squares mod 64 are one of 12 residues: a cheap filter first.
        let low = self.as_limbs().first().copied().unwrap_or(0) & 63;
        if (0x0202_0212_0203_0213u64 >> low) & 1 == 0 {
            return false;
        }
        self.exact_root(2).is_some()
    }

    /// `self^e mod m`; `m = 0` is [`NumError::DivisionByZero`].
    pub fn mod_pow(&self, e: &Nat, m: &Nat) -> Result<Nat, NumError> {
        if m.is_zero() {
            return Err(NumError::DivisionByZero);
        }
        if m.is_one() {
            return Ok(Nat::zero());
        }
        let base = self.div_rem(m)?.1;
        let mut result = Nat::one();
        for bit in (0..e.bit_len()).rev() {
            result = (&result * &result).div_rem(m)?.1;
            if e.bit(bit) {
                result = (&result * &base).div_rem(m)?.1;
            }
        }
        Ok(result)
    }

    /// Whether `self` is prime, as far as it is proven: `Some(false)` is a proof of
    /// compositeness (a factor or a Miller–Rabin witness), `Some(true)` a proof of primality,
    /// and `None` a number at or above [`PROVEN_PRIME_BOUND`] that passes every test, which
    /// is not a proof (see [`Nat::is_prime`]).
    pub fn proven_prime(&self) -> Option<bool> {
        if !self.is_prime() {
            return Some(false);
        }
        if self.to_u128().is_some_and(|v| v < MR_BOUND) {
            Some(true)
        } else {
            None
        }
    }

    /// Whether `self` is prime or passes every test. Exact below
    /// [`PROVEN_PRIME_BOUND`], and `false` is exact for every size:
    ///
    /// - below `1 000 000`: trial division by the primes below 1000;
    /// - below `3 317 044 064 679 887 385 961 981`: strong Miller–Rabin to the 13 prime bases 2
    ///   to 41, proven deterministic below that bound (Sorenson and Webster, 2015);
    /// - above: the Baillie–PSW test (strong Miller–Rabin to base 2 and a strong Lucas test
    ///   with Selfridge's parameters), plus Miller–Rabin to the bases 3 to 41. Its correctness
    ///   rests on the fact that no Baillie–PSW pseudoprime is known; none exists below 2^64
    ///   (Feitsma and Galway's list of base-2 pseudoprimes, checked by Gilchrist). A `true`
    ///   is not a proof for numbers above the bound; [`Nat::proven_prime`] says so.
    pub fn is_prime(&self) -> bool {
        let Some(small) = self.to_u64() else {
            return big_is_prime(self);
        };
        if small < 2 {
            return false;
        }
        for &p in SMALL_PRIMES {
            if small == p {
                return true;
            }
            if small % p == 0 {
                return false;
            }
        }
        if small < 1_000_000 {
            return true;
        }
        BASES.iter().all(|&a| miller_rabin_u64(small, a))
    }
}

/// The largest `x < 2^r` with `x^k <= n`, bit by bit.
fn root_bits(n: &Nat, k: u64, r: u64) -> u64 {
    let mut x = 0u64;
    for bit in (0..r.min(64)).rev() {
        let cand = x | (1u64 << bit);
        if pow_nat(&Nat::from_u64(cand), k) <= *n {
            x = cand;
        }
    }
    x
}

/// The primes below 1000.
const SMALL_PRIMES: &[u64] = &[
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97,
    101, 103, 107, 109, 113, 127, 131, 137, 139, 149, 151, 157, 163, 167, 173, 179, 181, 191, 193,
    197, 199, 211, 223, 227, 229, 233, 239, 241, 251, 257, 263, 269, 271, 277, 281, 283, 293, 307,
    311, 313, 317, 331, 337, 347, 349, 353, 359, 367, 373, 379, 383, 389, 397, 401, 409, 419, 421,
    431, 433, 439, 443, 449, 457, 461, 463, 467, 479, 487, 491, 499, 503, 509, 521, 523, 541, 547,
    557, 563, 569, 571, 577, 587, 593, 599, 601, 607, 613, 617, 619, 631, 641, 643, 647, 653, 659,
    661, 673, 677, 683, 691, 701, 709, 719, 727, 733, 739, 743, 751, 757, 761, 769, 773, 787, 797,
    809, 811, 821, 823, 827, 829, 839, 853, 857, 859, 863, 877, 881, 883, 887, 907, 911, 919, 929,
    937, 941, 947, 953, 967, 971, 977, 983, 991, 997,
];

/// The Miller–Rabin bases 2 to 41.
const BASES: &[u64] = &[2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41];

/// The bound below which the bases 2 to 41 are deterministic (Sorenson and Webster).
const MR_BOUND: u128 = 3_317_044_064_679_887_385_961_981;

/// The bound below which [`Nat::proven_prime`] proves every prime: `3 317 044 064 679 887
/// 385 961 981`, about `3.3 · 10^24`.
pub const PROVEN_PRIME_BOUND: u128 = MR_BOUND;

/// Strong probable-prime test to base `a` for odd `n > a`.
fn miller_rabin_u64(n: u64, a: u64) -> bool {
    let n128 = u128::from(n);
    let mulmod = |x: u64, y: u64| ((u128::from(x) * u128::from(y)) % n128) as u64;
    let d0 = n - 1;
    let s = d0.trailing_zeros();
    let d = d0 >> s;
    let mut x = 1u64;
    let mut base = a % n;
    let mut e = d;
    while e > 0 {
        if e & 1 == 1 {
            x = mulmod(x, base);
        }
        base = mulmod(base, base);
        e >>= 1;
    }
    if x == 1 || x == n - 1 {
        return true;
    }
    for _ in 1..s {
        x = mulmod(x, x);
        if x == n - 1 {
            return true;
        }
    }
    false
}

/// Strong probable-prime test to base `a` for odd `n > a`.
fn miller_rabin(n: &Nat, a: u64) -> bool {
    let one = Nat::one();
    let Some(n1) = n.checked_sub(&one) else {
        return false;
    };
    let s = n1.trailing_zeros();
    let d = n1.shr(s);
    let Ok(mut x) = Nat::from_u64(a).mod_pow(&d, n) else {
        return false;
    };
    if x == one || x == n1 {
        return true;
    }
    for _ in 1..s {
        x = match (&x * &x).div_rem(n) {
            Ok((_, r)) => r,
            Err(_) => return false,
        };
        if x == n1 {
            return true;
        }
    }
    false
}

/// Primality for values above `u64`: trial division, then Miller–Rabin, then (above the
/// deterministic bound) the strong Lucas test.
fn big_is_prime(n: &Nat) -> bool {
    for &p in SMALL_PRIMES {
        if n.rem_u64(p) == Ok(0) {
            return false;
        }
    }
    if !BASES.iter().all(|&a| miller_rabin(n, a)) {
        return false;
    }
    if n.to_u128().is_some_and(|v| v < MR_BOUND) {
        return true;
    }
    strong_lucas(n)
}

/// Baillie–PSW for odd `n` above 1000 with no factor below 1000: Miller–Rabin to base 2 and
/// the strong Lucas test. The tests compare it with a sieve on small numbers.
#[cfg(test)]
pub(super) fn bpsw(n: &Nat) -> bool {
    miller_rabin(n, 2) && strong_lucas(n)
}

/// The strong Lucas test alone, for the tests.
#[cfg(test)]
pub(super) fn strong_lucas_for_test(n: &Nat) -> bool {
    strong_lucas(n)
}

/// The Jacobi symbol `(a / n)` for odd `n > 0`.
fn jacobi_u64(mut a: u64, mut n: u64) -> i32 {
    a %= n;
    let mut result = 1;
    while a != 0 {
        while a.is_multiple_of(2) {
            a /= 2;
            if n % 8 == 3 || n % 8 == 5 {
                result = -result;
            }
        }
        std::mem::swap(&mut a, &mut n);
        if a % 4 == 3 && n % 4 == 3 {
            result = -result;
        }
        a %= n;
    }
    if n == 1 { result } else { 0 }
}

/// The Jacobi symbol `(d / n)` for a small signed odd `d` and odd `n > |d|`.
fn jacobi_signed(d: i64, n: &Nat) -> i32 {
    let ad = d.unsigned_abs();
    let n_mod_4 = n.as_limbs().first().copied().unwrap_or(0) & 3;
    // (-1 / n) = 1 when n = 1 mod 4, else -1.
    let sign = if d < 0 && n_mod_4 == 3 { -1 } else { 1 };
    // (|d| / n) = (n / |d|), times -1 when both are 3 mod 4 (reciprocity, both odd).
    let Ok(r) = n.rem_u64(ad) else {
        return 0;
    };
    let mut j = jacobi_u64(r, ad);
    if ad % 4 == 3 && n_mod_4 == 3 {
        j = -j;
    }
    sign * j
}

/// The strong Lucas probable-prime test with Selfridge's method A: `D` is the first of 5,
/// -7, 9, -11, … with `(D / n) = -1`, `P = 1`, `Q = (1 - D) / 4`. For odd `n` with no small
/// factor.
fn strong_lucas(n: &Nat) -> bool {
    if n.is_perfect_square() {
        return false;
    }
    let mut d: i64 = 5;
    loop {
        match jacobi_signed(d, n) {
            -1 => break,
            // D shares a factor with n, and n is not D itself: composite.
            0 if Nat::from_u64(d.unsigned_abs()) != *n => return false,
            _ => {}
        }
        d = if d > 0 { -(d + 2) } else { -d + 2 };
        if d.unsigned_abs() > 1_000_000 {
            // Unreachable for a non-square n; refuse rather than loop.
            return false;
        }
    }
    let q: i64 = (1 - d) / 4;
    let to_mod = |v: i64| -> Nat {
        let a = Nat::from_u64(v.unsigned_abs());
        let r = a.div_rem(n).map(|(_, r)| r).unwrap_or_default();
        if v < 0 && !r.is_zero() {
            n.checked_sub(&r).unwrap_or_default()
        } else {
            r
        }
    };
    let dm = to_mod(d);
    let qm = to_mod(q);
    let modn = |x: Nat| -> Nat { x.div_rem(n).map(|(_, r)| r).unwrap_or_default() };
    let sub = |a: &Nat, b: &Nat| -> Nat {
        if a >= b {
            a.checked_sub(b).unwrap_or_default()
        } else {
            (a + n).checked_sub(b).unwrap_or_default()
        }
    };
    let half = |x: Nat| -> Nat {
        if x.is_even() {
            x.shr(1)
        } else {
            (&x + n).shr(1)
        }
    };
    let n1 = n.add_u64(1);
    let s = n1.trailing_zeros();
    let k = n1.shr(s);
    // U_1 = 1, V_1 = P = 1, Q^1.
    let mut u = Nat::one();
    let mut v = Nat::one();
    let mut qk = qm.clone();
    let top = k.bit_len();
    for bit in (0..top.saturating_sub(1)).rev() {
        // Doubling: U_2k = U_k V_k, V_2k = V_k^2 - 2 Q^k, Q^2k = (Q^k)^2.
        u = modn(&u * &v);
        v = sub(&modn(&v * &v), &modn(qk.shl(1)));
        qk = modn(&qk * &qk);
        if k.bit(bit) {
            // Step: U_k+1 = (P U_k + V_k) / 2, V_k+1 = (D U_k + P V_k) / 2, with P = 1.
            let nu = half(modn(&u + &v));
            let nv = half(modn(&modn(&dm * &u) + &v));
            u = nu;
            v = nv;
            qk = modn(&qk * &qm);
        }
    }
    if u.is_zero() || v.is_zero() {
        return true;
    }
    for _ in 1..s {
        v = sub(&modn(&v * &v), &modn(qk.shl(1)));
        if v.is_zero() {
            return true;
        }
        qk = modn(&qk * &qk);
    }
    false
}

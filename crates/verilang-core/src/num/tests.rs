//! Property tests and the guide's examples for `num`.

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

use super::div::knuth_d;
use super::gcd::gcd_euclid;
use super::mul::{KARATSUBA_THRESHOLD, mul, schoolbook};
use super::pow::bpsw;
use super::{Int, Nat, NumError, Rat, power_too_large};
use crate::testkit::{Rng, property};

const LIMIT: u64 = 100_000;

fn r(s: &str) -> Rat {
    Rat::parse_number_text(s, LIMIT).unwrap()
}

fn rand_nat(rng: &mut Rng, max_limbs: usize) -> Nat {
    let n = rng.index(max_limbs + 1);
    let mut limbs: Vec<u64> = (0..n)
        .map(|_| match rng.below(6) {
            0 => 0,
            1 => u64::MAX,
            2 => 1 << 63,
            _ => rng.next_u64(),
        })
        .collect();
    if rng.chance(1, 3)
        && let Some(top) = limbs.last_mut()
    {
        *top >>= rng.below(64);
    }
    Nat::from_limbs(limbs)
}

fn rand_int(rng: &mut Rng, max_limbs: usize) -> Int {
    if rng.chance(1, 2) {
        let v = rng.spread_u64() as i64;
        return Int::from_i64(if rng.chance(1, 2) {
            v.wrapping_neg()
        } else {
            v
        });
    }
    Int::from_parts(rng.chance(1, 2), rand_nat(rng, max_limbs))
}

fn rand_rat(rng: &mut Rng, max_limbs: usize) -> Rat {
    let n = rand_int(rng, max_limbs);
    let d = match rng.below(3) {
        0 => Int::one(),
        1 => Int::from_i64(rng.range_i64(1, 1000)),
        _ => Int::from_parts(false, rand_nat(rng, max_limbs)),
    };
    if d.is_zero() {
        Rat::from_int(n)
    } else {
        Rat::new(n, d).unwrap()
    }
}

fn hash_of<T: Hash>(x: &T) -> u64 {
    // SipHash with fixed keys: deterministic, and only compared, never iterated.
    let mut h = std::hash::DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

fn check(cond: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if cond { Ok(()) } else { Err(what()) }
}

/// `Rat` invariants: positive denominator, reduced, zero is 0/1.
fn reduced(x: &Rat) -> bool {
    x.denom().is_positive() && x.numer().gcd(x.denom()).is_one()
        || (x.is_zero() && x.denom().is_one())
}

// ---------------------------------------------------------------- the guide's examples

#[test]
fn guide_section_4_examples() {
    // 0.1 is 1/10.
    assert_eq!(
        r("0.1"),
        Rat::new(Int::from_i64(1), Int::from_i64(10)).unwrap()
    );
    // Powers.
    assert_eq!(r("4").pow(&r("1/2"), LIMIT), Ok(r("2")));
    assert_eq!(r("-8").pow(&r("1/3"), LIMIT), Ok(r("-2")));
    assert_eq!(r("0").pow(&r("0"), LIMIT), Ok(r("1")));
    assert_eq!(r("0").pow(&r("-1"), LIMIT), Err(NumError::DivisionByZero));
    assert_eq!(r("2").pow(&r("-2"), LIMIT), Ok(r("1/4")));
    assert_eq!(r("2").pow(&r("1/2"), LIMIT), Err(NumError::NoExactRoot));
    assert_eq!(r("-4").pow(&r("1/2"), LIMIT), Err(NumError::NoExactRoot));
    // 2^2^40 is refused at once.
    let e = Rat::from_int(Int::from_i64(2).pow(40));
    assert!(power_too_large(&r("2"), &e, LIMIT));
    assert_eq!(r("2").pow(&e, LIMIT), Err(NumError::TooLarge));
    assert!(power_too_large(&r("2"), &e.neg(), LIMIT));
    // div and mod floor.
    assert_eq!(r("-7").div_floor(&r("2")), Ok(Int::from_i64(-4)));
    assert_eq!(r("-7").mod_floor(&r("2")), Ok(r("1")));
    assert_eq!(r("7.5").div_floor(&r("2")), Ok(Int::from_i64(3)));
    assert_eq!(r("7.5").mod_floor(&r("2")), Ok(r("1.5")));
    assert_eq!(r("7").mod_floor(&r("-2")), Ok(r("-1")));
    assert_eq!(r("1").div_floor(&r("0")), Err(NumError::DivisionByZero));
    // Digits of a number.
    assert_eq!(r("7/3").digits(), 2);
    assert_eq!(r("-123").digits(), 3);
    assert_eq!(r("1/1000").digits(), 5);
}

#[test]
fn library_examples() {
    assert_eq!(r("2.5").round(), Int::from_i64(3));
    assert_eq!(r("-2.5").round(), Int::from_i64(-3));
    assert_eq!(r("3.14159").round_places(2, LIMIT), Ok(r("3.14")));
    assert_eq!(r("9/4").sqrt_exact(), Some(r("1.5")));
    assert_eq!(r("8").sqrt_exact(), None);
    assert_eq!(r("-4").sqrt_exact(), None);
    assert_eq!(Int::from_i64(0).gcd(&Int::from_i64(0)), Int::zero());
    assert_eq!(Int::from_i64(0).lcm(&Int::from_i64(5)), Int::zero());
    assert_eq!(Int::from_i64(-4).gcd(&Int::from_i64(6)), Int::from_i64(2));
    assert_eq!(Int::from_i64(-4).lcm(&Int::from_i64(6)), Int::from_i64(12));
    assert_eq!(
        Rat::parse_number_text("abc", LIMIT),
        Err(NumError::InvalidText)
    );
}

#[test]
fn printing_examples_of_output_md() {
    for (text, printed) in [
        ("2051", "2051"),
        ("0-7", "-7"),
        ("0.125", "0.125"),
        ("412.5", "412.5"),
        ("7/3", "7/3"),
        ("-1/3", "-1/3"),
        ("15%", "0.15"),
        ("0.50", "0.5"),
        ("6.02e23", "602000000000000000000000"),
        ("1.5e-3", "0.0015"),
    ] {
        let x = if let Some(t) = text.strip_prefix("0-") {
            r(t).neg()
        } else {
            r(text)
        };
        assert_eq!(x.to_text(), printed, "{text}");
        assert_eq!(format!("{x}"), printed);
    }
}

#[test]
fn literals_of_grammar_md() {
    let lit = |t: &str| Rat::parse_literal(t, LIMIT);
    assert_eq!(lit("42"), Ok(r("42")));
    assert_eq!(lit("1_000_000"), Ok(r("1000000")));
    assert_eq!(lit("19.99"), Ok(r("1999/100")));
    assert_eq!(lit("1.5e-3"), Ok(r("3/2000")));
    assert_eq!(lit("15%"), Ok(r("3/20")));
    assert_eq!(lit("2.5%"), Ok(r("1/40")));
    assert_eq!(lit(".5"), Err(NumError::InvalidText));
    assert_eq!(lit("5."), Err(NumError::InvalidText));
    assert_eq!(lit("1e999999999"), Err(NumError::TooLarge));
    assert_eq!(lit("1e-999999999"), Err(NumError::TooLarge));
    assert_eq!(lit("0e999999999"), Ok(Rat::zero()));
    assert_eq!(
        lit("1e99999999999999999999999999999999999999999"),
        Err(NumError::TooLarge)
    );
    // The digit limit is exact: 10^99999 has 100000 digits.
    assert!(lit("1e99999").is_ok());
    assert_eq!(lit("1e100000"), Err(NumError::TooLarge));
}

// ---------------------------------------------------------------- properties

#[test]
fn ring_identities() {
    property("ring identities", 1, 400, |rng| {
        let (a, b, c) = (rand_rat(rng, 3), rand_rat(rng, 3), rand_rat(rng, 3));
        check(&a + &b == &b + &a, || format!("a+b {a:?} {b:?}"))?;
        check(&a * &b == &b * &a, || format!("ab {a:?} {b:?}"))?;
        check(&(&a + &b) + &c == &a + &(&b + &c), || "assoc +".into())?;
        check(&(&a * &b) * &c == &a * &(&b * &c), || "assoc *".into())?;
        check(&a * &(&b + &c) == &(&a * &b) + &(&a * &c), || {
            "distrib".into()
        })?;
        check(&(&a - &b) + &b == a, || "sub".into())?;
        check(&a + &a.neg() == Rat::zero(), || "neg".into())?;
        for x in [&a + &b, &a - &b, &a * &b] {
            check(reduced(&x), || format!("not reduced {x:?}"))?;
        }
        if !b.is_zero() {
            let q = a.checked_div(&b).unwrap();
            check(reduced(&q), || "quotient reduced".into())?;
            check(&q * &b == a, || "div".into())?;
        }
        Ok(())
    });
}

#[test]
fn int_ring_identities_on_big_values() {
    property("int ring", 2, 300, |rng| {
        let (a, b, c) = (rand_int(rng, 40), rand_int(rng, 40), rand_int(rng, 40));
        check(&(&a + &b) - &b == a, || "add sub".into())?;
        check(&a * &(&b + &c) == &(&a * &b) + &(&a * &c), || {
            "distrib".into()
        })?;
        check(&a * &b == &b * &a, || "comm".into())?;
        Ok(())
    });
}

#[test]
fn floor_division_law() {
    property("div mod", 3, 600, |rng| {
        let a = rand_int(rng, 6);
        let b = rand_int(rng, 4);
        if b.is_zero() {
            return check(a.div_rem_floor(&b) == Err(NumError::DivisionByZero), || {
                "zero".into()
            });
        }
        let (q, m) = a.div_rem_floor(&b).unwrap();
        check(&(&q * &b) + &m == a, || {
            format!("a = q b + m for {a:?} {b:?}")
        })?;
        check(m.is_zero() || m.is_negative() == b.is_negative(), || {
            "sign of mod".into()
        })?;
        check(m.abs() < b.abs(), || "|m| < |b|".into())?;
        // Rationals: a = (a div b)·b + a mod b, 0 <= (a mod b)/b < 1.
        let (x, y) = (rand_rat(rng, 2), rand_rat(rng, 2));
        if !y.is_zero() {
            let (q, m) = x.div_mod_floor(&y).unwrap();
            check(&(&Rat::from_int(q) * &y) + &m == x, || {
                format!("rat law {x:?} {y:?}")
            })?;
            let ratio = m.checked_div(&y).unwrap();
            check(!ratio.is_negative() && ratio < Rat::one(), || {
                "rat mod range".into()
            })?;
        }
        Ok(())
    });
}

#[test]
fn division_against_multiplication() {
    property("div vs mul", 4, 300, |rng| {
        let q = rand_nat(rng, 50);
        let d = rand_nat(rng, 40);
        if d.is_zero() {
            return Ok(());
        }
        let extra = rand_nat(rng, 40);
        let r = extra.div_rem(&d).unwrap().1;
        let n = &(&q * &d) + &r;
        let (q2, r2) = n.div_rem(&d).unwrap();
        check(q2 == q && r2 == r, || format!("{n:?} / {d:?}"))
    });
}

#[test]
fn karatsuba_against_schoolbook() {
    property("karatsuba", 5, 120, |rng| {
        let sizes = [1, 2, 31, 32, 33, 47, 64, 65, 100, 130, 200];
        let m = *rng.pick(&sizes);
        let n = *rng.pick(&sizes);
        let a: Vec<u64> = (0..m)
            .map(|_| rng.next_u64() | (u64::from(rng.chance(1, 5)) * u64::MAX))
            .collect();
        let b: Vec<u64> = (0..n)
            .map(|_| {
                if rng.chance(1, 4) {
                    u64::MAX
                } else {
                    rng.next_u64()
                }
            })
            .collect();
        let fast = mul(&a, &b);
        let slow = schoolbook(&a, &b);
        check(fast == slow, || format!("{m} x {n} limbs"))
    });
    assert_eq!(KARATSUBA_THRESHOLD, 32);
}

#[test]
fn gcd_laws() {
    property("gcd", 6, 300, |rng| {
        let a = rand_int(rng, 20);
        let b = rand_int(rng, 20);
        let g = a.gcd(&b);
        check(!g.is_negative(), || "sign".into())?;
        check(
            g == gcd_euclid(&a.magnitude(), &b.magnitude()).into(),
            || format!("euclid {a:?} {b:?}"),
        )?;
        check(g == b.gcd(&a), || "symmetric".into())?;
        if !g.is_zero() {
            check(
                a.mod_floor(&g).unwrap().is_zero() && b.mod_floor(&g).unwrap().is_zero(),
                || "divides".into(),
            )?;
            let l = a.lcm(&b);
            check(&l * &g == (&a * &b).abs(), || "lcm·gcd".into())?;
        }
        // gcd(k·x, k·y) = k·gcd(x, y).
        let k = Int::from_parts(false, rand_nat(rng, 10));
        check((&a * &k).gcd(&(&b * &k)) == &g * &k, || "scaling".into())
    });
    // Large co-prime and common-factor cases, where Lehmer's steps run.
    let f = Nat::from_u64(3).pow(2000);
    let g = Nat::from_u64(2).pow(3000).add_u64(1);
    let h = Nat::from_u64(7).pow(500);
    let x = Int::from(&f * &h);
    let y = Int::from(&g * &h);
    assert_eq!(
        x.gcd(&y),
        Int::from(h.clone()) * Int::from(gcd_euclid(&f, &g))
    );
}

#[test]
fn print_parse_round_trip() {
    property("print parse", 7, 300, |rng| {
        let x = rand_rat(rng, 8);
        let text = x.to_text();
        let back = Rat::parse_number_text(&text, LIMIT).unwrap();
        check(back == x, || format!("{x:?} -> {text}"))?;
        let n = rand_nat(rng, 80);
        let dec = n.to_decimal();
        check(Nat::parse_decimal(&dec).unwrap() == n, || "nat".into())?;
        check(n.decimal_digits() == dec.len() as u64, || {
            format!("digits of {dec}")
        })
    });
}

#[test]
fn decimal_digits_near_powers_of_ten() {
    for k in [1u64, 18, 19, 20, 38, 39, 40, 63, 64, 100, 1000, 4000] {
        let p = super::radix::pow10(k);
        assert_eq!(p.decimal_digits(), k + 1, "10^{k}");
        assert_eq!(p.checked_sub(&Nat::one()).unwrap().decimal_digits(), k);
        assert_eq!(p.add_u64(1).decimal_digits(), k + 1);
        assert_eq!(p.cmp_pow10(k), Ordering::Equal);
        assert_eq!(p.add_u64(1).cmp_pow10(k), Ordering::Greater);
        assert_eq!(
            p.checked_sub(&Nat::one()).unwrap().cmp_pow10(k),
            Ordering::Less
        );
    }
    assert_eq!(Nat::zero().decimal_digits(), 1);
    assert_eq!(Int::from_i64(i64::MIN).decimal_digits(), 19);
}

#[test]
fn roots_against_powers() {
    property("roots", 8, 200, |rng| {
        let n = rand_nat(rng, 12);
        let k = *rng.pick(&[1u64, 2, 3, 4, 5, 7, 11, 64, 200, 1000]);
        let root = n.root_floor(k).unwrap();
        check(root.pow(k) <= n, || format!("root^k <= n for {n:?} {k}"))?;
        check(root.add_u64(1).pow(k) > n, || {
            format!("(root+1)^k > n for {n:?} {k}")
        })?;
        let p = root.pow(k);
        check(p.exact_root(k) == Some(root.clone()), || "exact".into())?;
        if !root.is_zero() && k > 1 {
            check(p.add_u64(1).exact_root(k).is_none() || p.is_zero(), || {
                "not exact".into()
            })?;
        }
        Ok(())
    });
    assert_eq!(Nat::from_u64(10).root_floor(0), None);
}

#[test]
fn rat_powers_against_repeated_multiplication() {
    property("rat pow", 9, 200, |rng| {
        let x = rand_rat(rng, 1);
        let e = rng.range_i64(-6, 6);
        let mut expected = Rat::one();
        for _ in 0..e.unsigned_abs() {
            expected = &expected * &x;
        }
        let got = x.pow(&Rat::from_i64(e), LIMIT);
        if e < 0 {
            if x.is_zero() {
                return check(got == Err(NumError::DivisionByZero), || "0^-n".into());
            }
            expected = expected.recip().unwrap();
        }
        check(got == Ok(expected.clone()), || format!("{x:?}^{e}"))?;
        // A fractional power of an exact power gives back the base.
        if e > 1 && !x.is_negative() {
            let back = expected.pow(&Rat::new(Int::one(), Int::from_i64(e)).unwrap(), LIMIT);
            check(back == Ok(x.clone()), || format!("root of {expected:?}"))?;
        }
        Ok(())
    });
}

#[test]
fn small_path_against_general_path() {
    property("small vs big", 10, 2000, |rng| {
        let pick = |rng: &mut Rng| -> Int {
            let edge = [
                0,
                1,
                -1,
                2,
                -2,
                i64::MAX,
                i64::MIN,
                i64::MAX - 1,
                i64::MIN + 1,
                1 << 32,
                -(1 << 31),
            ];
            if rng.chance(1, 3) {
                Int::from_i64(*rng.pick(&edge))
            } else {
                Int::from_i64(rng.next_u64() as i64 >> rng.below(64))
            }
        };
        let (a, b) = (pick(rng), pick(rng));
        let (fa, fb) = (a.force_big(), b.force_big());
        let pairs = [
            (&a + &b, Int::add_big(&fa, &fb)),
            (&a - &b, Int::add_big(&fa, &fb.neg())),
            (&a * &b, Int::mul_big(&fa, &fb)),
            (a.neg(), Int::add_big(&Int::zero().force_big(), &fa.neg())),
        ];
        for (fast, slow) in pairs {
            check(fast == slow, || {
                format!("{a:?} {b:?}: {fast:?} vs {slow:?}")
            })?;
            check(fast.is_small() == fast.to_i64().is_some(), || {
                "canonical".into()
            })?;
            check(hash_of(&fast) == hash_of(&slow), || "hash".into())?;
        }
        check(a.cmp(&b) == Int::cmp_big(&fa, &fb), || "cmp".into())?;
        if !b.is_zero() {
            check(
                a.div_rem_trunc(&b) == Int::div_rem_trunc_big(&fa, &fb),
                || "div".into(),
            )?;
        }
        // i128 reference.
        let (x, y) = (
            i128::from(a.to_i64().unwrap()),
            i128::from(b.to_i64().unwrap()),
        );
        check((&a * &b).to_i128() == Some(x * y), || "i128 mul".into())?;
        check((&a - &b).to_i128() == Some(x - y), || "i128 sub".into())?;
        if y != 0 {
            let (q, m) = a.div_rem_floor(&b).unwrap();
            check(
                q.to_i128() == Some(x.div_euclid(y) - i128::from(y < 0 && x.rem_euclid(y) != 0)),
                || "floor q".into(),
            )?;
            check(&(&q * &b) + &m == a, || "floor law".into())?;
        }
        Ok(())
    });
}

#[test]
fn hash_agrees_with_equality() {
    property("hash eq", 11, 300, |rng| {
        let x = rand_rat(rng, 2);
        // The same value built another way: (x·k)/k for a random k.
        let k = Rat::from_int(Int::from_parts(false, rand_nat(rng, 2).add_u64(1)));
        let y = (&x * &k).checked_div(&k).unwrap();
        check(x == y && hash_of(&x) == hash_of(&y), || format!("{x:?}"))?;
        check(x.cmp(&y) == Ordering::Equal, || "cmp".into())
    });
    let a = Int::from_i64(5);
    let b = &Int::from_u128(1 << 70) - &Int::from_u128((1 << 70) - 5);
    assert!(b.is_small());
    assert_eq!(hash_of(&a), hash_of(&b));
}

#[test]
fn ordering_is_total_and_consistent() {
    property("order", 12, 400, |rng| {
        let (a, b) = (rand_rat(rng, 2), rand_rat(rng, 2));
        let d = &a - &b;
        let expect = d.signum().cmp(&0);
        check(a.cmp(&b) == expect, || format!("{a:?} {b:?}"))
    });
}

#[test]
fn rounding_rules() {
    property("round", 13, 300, |rng| {
        let x = rand_rat(rng, 2);
        let f = Rat::from_int(x.floor());
        let c = Rat::from_int(x.ceil());
        check(f <= x && x < &f + &Rat::one(), || "floor".into())?;
        check(c >= x && x > &c - &Rat::one(), || "ceil".into())?;
        let t = Rat::from_int(x.trunc());
        check(t.abs() <= x.abs(), || "trunc".into())?;
        let rd = Rat::from_int(x.round());
        let half = r("1/2");
        let diff = (&rd - &x).abs();
        check(diff <= half, || "round near".into())?;
        if diff == half {
            check(rd.abs() > x.abs(), || "half away from zero".into())?;
        }
        let places = rng.below(5);
        let rp = x.round_places(places, LIMIT).unwrap();
        let scale = Rat::from_int(Int::from_i64(10).pow(places));
        check((&rp * &scale).is_whole(), || "places".into())?;
        check(
            (&rp - &x).abs() <= r("1/2").checked_div(&scale).unwrap(),
            || "near".into(),
        )
    });
    assert_eq!(
        r("1/3").round_places(10_000_000, LIMIT),
        Err(NumError::TooLarge)
    );
    assert_eq!(r("0.5").round_places(10_000_000, LIMIT), Ok(r("0.5")));
}

#[test]
fn small_clones_do_not_allocate() {
    // A small Int and a small Rat hold no heap data: their size is fixed and clone copies
    // the inline value. This checks the representation chosen, by value.
    let x = Rat::new(Int::from_i64(-7), Int::from_i64(3)).unwrap();
    assert!(x.numer().is_small() && x.denom().is_small());
    let y = x.clone();
    assert_eq!(x, y);
}

#[test]
fn primality_against_a_sieve() {
    let limit = 200_000usize;
    let mut sieve = vec![true; limit];
    sieve[0] = false;
    sieve[1] = false;
    for i in 2..limit {
        if sieve[i] {
            let mut j = i * i;
            while j < limit {
                sieve[j] = false;
                j += i;
            }
        }
    }
    for (n, &p) in sieve.iter().enumerate() {
        let nat = Nat::from_usize(n);
        assert_eq!(nat.is_prime(), p, "{n}");
        // Baillie-PSW on its own, for odd n with no factor below 1000.
        if n > 1000 && n % 2 == 1 && (2..1000).all(|q| n % q != 0) {
            assert_eq!(bpsw(&nat), p, "bpsw {n}");
        }
    }
}

#[test]
fn strong_lucas_pseudoprimes_are_found() {
    // OEIS A217255: strong Lucas pseudoprimes with Selfridge's parameters. The strong Lucas
    // test alone calls them prime; Miller-Rabin to base 2 rejects them.
    let known = [
        5459u64, 5777, 10877, 16109, 18971, 22499, 24569, 25199, 40309, 58519, 75077, 97439,
    ];
    let mut found = Vec::new();
    for n in (1001u64..100_000).step_by(2) {
        let nat = Nat::from_u64(n);
        let composite = !nat.is_prime();
        if composite && super::pow::strong_lucas_for_test(&nat) {
            found.push(n);
        }
    }
    assert_eq!(found, known);
    for n in known {
        assert!(!bpsw(&Nat::from_u64(n)));
    }
}

#[test]
fn large_primes_and_pseudoprimes() {
    let m127 = Nat::from_u64(2).pow(127).checked_sub(&Nat::one()).unwrap();
    assert!(m127.is_prime());
    assert!(!(&m127 * &m127).is_prime());
    // Strong pseudoprime to every base 2..41, exactly at the deterministic bound.
    let n = Int::parse_decimal("3317044064679887385961981")
        .unwrap()
        .magnitude();
    assert!(!n.is_prime());
    assert_eq!(
        Nat::from_u64(4).mod_pow(&Nat::from_u64(13), &Nat::from_u64(497)),
        Ok(Nat::from_u64(445))
    );
    assert_eq!(
        Nat::from_u64(4).mod_pow(&Nat::from_u64(13), &Nat::zero()),
        Err(NumError::DivisionByZero)
    );
}

#[test]
fn add_back_is_reached() {
    // From the committed vectors: the classic case scaled to 64-bit limbs.
    let u = [0u64, 0, 1 << 63, (1 << 63) - 1];
    let v = [1u64, 0, 1 << 63];
    let mut count = Some(0);
    let (q, rem) = knuth_d(&u, &v, &mut count);
    let (un, vn) = (Nat::from_limbs(u.to_vec()), Nat::from_limbs(v.to_vec()));
    assert_eq!(
        &(&Nat::from_limbs(q) * &vn) + &Nat::from_limbs(rem.clone()),
        un
    );
    assert!(Nat::from_limbs(rem) < vn);
    assert!(
        count.unwrap() > 0,
        "the classic add-back case did not add back"
    );
}

#[test]
fn hundred_thousand_digits_print_and_parse() {
    let n = Nat::from_u64(7).pow(118_000); // about 99 700 digits
    let text = n.to_decimal();
    assert!(text.len() > 99_000);
    assert_eq!(Nat::parse_decimal(&text).unwrap(), n);
    assert_eq!(n.decimal_digits(), text.len() as u64);
}

#[test]
fn sizes() {
    assert_eq!(Nat::zero().limbs(), 1);
    assert_eq!(Int::zero().limbs(), 1);
    assert_eq!(Int::from_u128(u128::MAX).limbs(), 2);
    assert_eq!(r("1/18446744073709551616").limbs(), 2);
    assert_eq!(Int::from_i64(-8).bit_len(), 4);
    assert_eq!(Nat::zero().bit_len(), 0);
    assert!(r("1/3").fits_digits(2) && !r("1/3").fits_digits(1));
}

#[test]
fn a_copy_of_a_number_shares_its_limbs() {
    let n = Nat::from_u64(7).pow(1000);
    let copy = n.clone();
    assert!(std::rc::Rc::ptr_eq(&n.limbs, &copy.limbs));
    assert_eq!(copy, n);
}

#[test]
fn two_gcd_addition_against_multiply_then_reduce() {
    // Denominators that share a factor often, so both paths of the two-gcd
    // method run; and plain random fractions.
    property("two-gcd addition", 23, 4000, |rng| {
        let (a, b) = if rng.chance(1, 2) {
            let g = Int::from_parts(false, rand_nat(rng, 2)).abs();
            let g = if g.is_zero() { Int::from_i64(6) } else { g };
            let make = |rng: &mut Rng| -> Rat {
                let n = rand_int(rng, 3);
                let k = Int::from_i64(rng.range_i64(1, 1_000_000));
                let d = &g * &k;
                Rat::new(n, d).unwrap()
            };
            (make(rng), make(rng))
        } else {
            (rand_rat(rng, 3), rand_rat(rng, 3))
        };
        let fast = Rat::add_general(&a, &b);
        let reference = Rat::add_reference(&a, &b);
        check(fast == reference, || format!("{a:?} + {b:?}"))?;
        check(reduced(&fast), || format!("{a:?} + {b:?} not reduced"))?;
        check(&a + &b == reference, || format!("{a:?} + {b:?} by +"))?;
        Ok(())
    });
}

#[test]
fn primality_is_proven_below_the_bound_only() {
    use super::PROVEN_PRIME_BOUND;
    let nat = |v: u128| Nat::from_u128(v);
    assert_eq!(nat(97).proven_prime(), Some(true));
    assert_eq!(nat(1_000_000_007).proven_prime(), Some(true));
    assert_eq!(nat(1_000_000_008).proven_prime(), Some(false));
    // 10^24 + 7 is prime and below the bound.
    assert_eq!(
        nat(1_000_000_000_000_000_000_000_007).proven_prime(),
        Some(true)
    );
    // The bound itself is composite: a strong pseudoprime to the bases 2 to
    // 41, which the strong Lucas test exposes, and that is a proof.
    assert_eq!(nat(PROVEN_PRIME_BOUND).proven_prime(), Some(false));
    // 10^30 + 57 is prime: above the bound it passes every test but is not
    // proven. 10^30 + 1 is composite, which is still proven.
    let p = &Nat::from_u128(10u128.pow(30)) + &nat(57);
    assert!(p.is_prime());
    assert_eq!(p.proven_prime(), None);
    let c = &Nat::from_u128(10u128.pow(30)) + &nat(1);
    assert_eq!(c.proven_prime(), Some(false));
}

#[test]
fn division_by_one_limb_against_128_bit_division() {
    use super::div::{div_rem_small, div_rem_small_reference, rem_small};
    let edges = [
        1u64,
        2,
        3,
        7,
        10,
        (1 << 32) - 1,
        1 << 32,
        (1 << 63) - 1,
        1 << 63,
        u64::MAX - 1,
        u64::MAX,
    ];
    property("one-limb division", 31, 4000, |rng| {
        let d = if rng.chance(1, 3) {
            *rng.pick(&edges)
        } else {
            (rng.next_u64() >> rng.below(64)).max(1)
        };
        let n = rng.index(6);
        let u: Vec<u64> = (0..n)
            .map(|_| match rng.below(5) {
                0 => 0,
                1 => u64::MAX,
                2 => d.wrapping_sub(1),
                _ => rng.next_u64(),
            })
            .collect();
        let fast = div_rem_small(&u, d);
        let slow = div_rem_small_reference(&u, d);
        check(fast == slow, || {
            format!("{u:?} / {d}: {fast:?} against {slow:?}")
        })?;
        check(rem_small(&u, d) == slow.1, || format!("{u:?} mod {d}"))?;
        Ok(())
    });
}

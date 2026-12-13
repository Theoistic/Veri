//! Tests against the committed vectors from `tools/vectors/gen_num_vectors.py`, whose
//! expected values come from Python's `int` and `fractions.Fraction`.

use super::div::knuth_d;
use super::mul::schoolbook;
use super::{Int, Nat, NumError, Rat};

/// The data lines of a vector file, each split on spaces.
fn rows(text: &str) -> Vec<Vec<&str>> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| l.split(' ').collect())
        .collect()
}

fn int(s: &str) -> Int {
    Int::parse_decimal(s).unwrap_or_else(|e| panic!("bad int {s}: {e}"))
}

fn rat(s: &str) -> Rat {
    match s.split_once('/') {
        Some((n, d)) => Rat::new(int(n), int(d)).unwrap(),
        None => Rat::from_int(int(s)),
    }
}

/// The vectors write fractions as `n/d` or `n`; this is that text for a value.
fn frac_text(x: &Rat) -> String {
    if x.is_whole() {
        x.numer().to_string()
    } else {
        format!("{}/{}", x.numer(), x.denom())
    }
}

fn from_hex(s: &str) -> Nat {
    let mut limbs = Vec::new();
    let bytes = s.as_bytes();
    let mut end = bytes.len();
    while end > 0 {
        let start = end.saturating_sub(16);
        let chunk = std::str::from_utf8(&bytes[start..end]).unwrap();
        limbs.push(u64::from_str_radix(chunk, 16).unwrap());
        end = start;
    }
    Nat::from_limbs(limbs)
}

fn error_name(e: NumError) -> &'static str {
    match e {
        NumError::DivisionByZero => "!DivisionByZero",
        NumError::NoExactRoot => "!NoExactRoot",
        NumError::TooLarge => "!TooLarge",
        NumError::InvalidText => "!InvalidText",
    }
}

fn check_arith(text: &str) -> usize {
    let mut count = 0;
    for r in rows(text) {
        let (a, b) = (int(r[0]), int(r[1]));
        assert_eq!((&a + &b).to_string(), r[2], "{} + {}", r[0], r[1]);
        assert_eq!((&a - &b).to_string(), r[3], "{} - {}", r[0], r[1]);
        assert_eq!((&a * &b).to_string(), r[4], "{} * {}", r[0], r[1]);
        match a.div_rem_floor(&b) {
            Ok((q, m)) => {
                assert_eq!(q.to_string(), r[5], "{} div {}", r[0], r[1]);
                assert_eq!(m.to_string(), r[6], "{} mod {}", r[0], r[1]);
            }
            Err(e) => {
                assert_eq!(e, NumError::DivisionByZero);
                assert_eq!(r[5], "!");
            }
        }
        assert_eq!(a.gcd(&b).to_string(), r[7], "gcd {} {}", r[0], r[1]);
        assert_eq!(a.lcm(&b).to_string(), r[8], "lcm {} {}", r[0], r[1]);
        // The general path on the same values gives the same results.
        let (fa, fb) = (a.force_big(), b.force_big());
        assert_eq!(&fa + &fb, int(r[2]));
        assert_eq!(&fa - &fb, int(r[3]));
        assert_eq!(&fa * &fb, int(r[4]));
        count += 1;
    }
    count
}

#[test]
fn arith_vectors() {
    assert!(check_arith(include_str!("vectors/arith.txt")) > 300);
    assert!(check_arith(include_str!("vectors/arith_random.txt")) >= 260);
}

#[test]
fn mul_big_vectors() {
    let all = rows(include_str!("vectors/mul_big.txt"));
    assert!(all.len() >= 20);
    for r in all {
        let (a, b, p) = (int(r[0]), int(r[1]), int(r[2]));
        assert_eq!(&a * &b, p, "{} limbs x {} limbs", a.limbs(), b.limbs());
        assert_eq!(&b * &a, p);
        let s = schoolbook(a.magnitude().as_limbs(), b.magnitude().as_limbs());
        assert_eq!(Nat::from_limbs(s), p.magnitude());
    }
}

#[test]
fn div_big_vectors() {
    let all = rows(include_str!("vectors/div_big.txt"));
    let mut addbacks = 0;
    for r in &all {
        let (a, b) = (int(r[0]), int(r[1]));
        let (q, m) = a.div_rem_floor(&b).unwrap();
        assert_eq!(q, int(r[2]), "{} div {}", r[0], r[1]);
        assert_eq!(m, int(r[3]), "{} mod {}", r[0], r[1]);
        if r.get(4) == Some(&"addback") {
            let (u, v) = (a.magnitude(), b.magnitude());
            let mut count = Some(0);
            let (kq, kr) = knuth_d(u.as_limbs(), v.as_limbs(), &mut count);
            assert!(count.unwrap() > 0, "no add-back for {} / {}", r[0], r[1]);
            let (tq, tr) = u.div_rem(&v).unwrap();
            assert_eq!((Nat::from_limbs(kq), Nat::from_limbs(kr)), (tq, tr));
            addbacks += 1;
        }
    }
    assert!(addbacks >= 10, "only {addbacks} add-back vectors");
}

#[test]
fn pow_vectors() {
    for r in rows(include_str!("vectors/pow.txt")) {
        let e: u64 = r[1].parse().unwrap();
        assert_eq!(int(r[0]).pow(e), int(r[2]), "{}^{}", r[0], r[1]);
        let p = rat(r[0]).pow(&rat(r[1]), 100_000).unwrap();
        assert_eq!(p, rat(r[2]));
    }
}

#[test]
fn rat_pow_vectors() {
    let all = rows(include_str!("vectors/rat_pow.txt"));
    assert!(all.len() > 200);
    for r in all {
        let got = match rat(r[0]).pow(&rat(r[1]), 100_000) {
            Ok(v) => frac_text(&v),
            Err(e) => error_name(e).to_string(),
        };
        assert_eq!(got, r[2], "{}^{}", r[0], r[1]);
    }
}

#[test]
fn root_vectors() {
    for r in rows(include_str!("vectors/roots.txt")) {
        let n = int(r[0]).magnitude();
        let k: u64 = r[1].parse().unwrap();
        assert_eq!(
            n.root_floor(k).unwrap(),
            int(r[2]).magnitude(),
            "root {k} of {}",
            r[0]
        );
        assert_eq!(
            n.exact_root(k).is_some(),
            r[3] == "1",
            "exact root {k} of {}",
            r[0]
        );
        if k == 2 {
            assert_eq!(n.is_perfect_square(), r[3] == "1");
            assert_eq!(n.isqrt(), int(r[2]).magnitude());
        }
    }
}

fn check_radix(text: &str) {
    for r in rows(text) {
        let n = from_hex(r[0]);
        assert_eq!(n.to_decimal(), r[1], "print of {}", r[0]);
        assert_eq!(Nat::parse_decimal(r[1]).unwrap(), n, "parse of {}", r[1]);
        assert_eq!(n.decimal_digits(), r[1].len() as u64, "digits of {}", r[1]);
        let len = r[1].len() as u64;
        assert!(n.fits_digits(len) && !n.fits_digits(len - 1));
    }
}

#[test]
fn radix_vectors() {
    check_radix(include_str!("vectors/radix.txt"));
}

#[test]
fn radix_big_vector() {
    check_radix(include_str!("vectors/radix_big.txt"));
}

#[test]
fn rat_vectors() {
    let all = rows(include_str!("vectors/rat.txt"));
    assert!(all.len() > 400);
    for r in all {
        let (a, b) = (rat(r[0]), rat(r[1]));
        let ctx = format!("{} {}", r[0], r[1]);
        assert_eq!(frac_text(&(&a + &b)), r[2], "{ctx} +");
        assert_eq!(frac_text(&(&a - &b)), r[3], "{ctx} -");
        assert_eq!(frac_text(&(&a * &b)), r[4], "{ctx} *");
        if r[5] == "!" {
            assert_eq!(a.checked_div(&b), Err(NumError::DivisionByZero));
            assert_eq!(a.div_floor(&b), Err(NumError::DivisionByZero));
            assert_eq!(a.mod_floor(&b), Err(NumError::DivisionByZero));
        } else {
            assert_eq!(frac_text(&a.checked_div(&b).unwrap()), r[5], "{ctx} /");
            assert_eq!(a.div_floor(&b).unwrap().to_string(), r[6], "{ctx} div");
            assert_eq!(frac_text(&a.mod_floor(&b).unwrap()), r[7], "{ctx} mod");
        }
        let cmp: i32 = r[8].parse().unwrap();
        assert_eq!(a.cmp(&b) as i32, cmp, "{ctx} cmp");
    }
}

#[test]
fn rat_unary_vectors() {
    for r in rows(include_str!("vectors/rat_unary.txt")) {
        let x = rat(r[0]);
        assert_eq!(x.floor().to_string(), r[1], "floor {}", r[0]);
        assert_eq!(x.ceil().to_string(), r[2], "ceil {}", r[0]);
        assert_eq!(x.trunc().to_string(), r[3], "trunc {}", r[0]);
        assert_eq!(x.round().to_string(), r[4], "round {}", r[0]);
        assert_eq!(
            frac_text(&x.round_places(2, 100_000).unwrap()),
            r[5],
            "round {} to 2 places",
            r[0]
        );
        assert_eq!(x.to_text(), r[6], "printing {}", r[0]);
        assert_eq!(Rat::parse_number_text(r[6], 100_000).unwrap(), x);
    }
}

/// Undoes the escapes `\xHH` and `\uXXXX` of the vector files, and `<empty>`.
fn unescape(s: &str) -> String {
    if s == "<empty>" {
        return String::new();
    }
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let kind = chars.next().unwrap();
            let len = if kind == 'x' { 2 } else { 4 };
            let code: String = (0..len).map(|_| chars.next().unwrap()).collect();
            out.push(char::from_u32(u32::from_str_radix(&code, 16).unwrap()).unwrap());
        } else {
            out.push(c);
        }
    }
    out
}

#[test]
fn literal_vectors() {
    let all = rows(include_str!("vectors/literal.txt"));
    assert!(all.len() > 50);
    for r in all {
        let limit: u64 = r[0].parse().unwrap();
        let text = unescape(r[1]);
        let got = match Rat::parse_literal(&text, limit) {
            Ok(v) => frac_text(&v),
            Err(e) => error_name(e).to_string(),
        };
        assert_eq!(got, r[2], "literal {text:?}");
    }
}

#[test]
fn number_text_vectors() {
    for r in rows(include_str!("vectors/number_text.txt")) {
        let limit: u64 = r[0].parse().unwrap();
        let text = unescape(r[1]);
        let got = match Rat::parse_number_text(&text, limit) {
            Ok(v) => frac_text(&v),
            Err(e) => error_name(e).to_string(),
        };
        assert_eq!(got, r[2], "number({text:?})");
    }
}

#[test]
fn prime_vectors() {
    let all = rows(include_str!("vectors/prime.txt"));
    assert!(all.len() > 300);
    for r in all {
        let n = int(r[0]).magnitude();
        assert_eq!(n.is_prime(), r[1] == "1", "is_prime {}", r[0]);
    }
}

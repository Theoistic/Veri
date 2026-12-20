//! Tests of the unit algebra: the table, the documents' examples, a slow
//! reference for the algebra, and hostile inputs.

use std::collections::BTreeMap;
use std::hash::{BuildHasher, Hash};

use super::*;
use crate::fixed_hash::FixedState;
use crate::library::unit_table::{CURRENCIES, KINDS, Kind, REJECTED, UNITS, Unit as Row};
use crate::syntax::ast::{Ident, Node, UnitExponent, UnitTerms};
use crate::testkit::{Rng, property};

const LIMIT: u64 = 100_000;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn term(text: &str) -> UnitTerm {
    let (name, exp) = match text.split_once('^') {
        Some((n, e)) => (n, Some(e)),
        None => (text, None),
    };
    UnitTerm {
        name: Ident::new(name, Span::at(0)),
        exponent: exp.map(|e| {
            Node::new(
                UnitExponent {
                    negative: e.starts_with('-'),
                    digits: e.trim_start_matches('-').into(),
                },
                Span::new(7, 8),
            )
        }),
    }
}

/// A unit expression from its text, `kg*m/s^2`, built without the parser.
fn uexpr(text: &str) -> UnitExpr {
    let mut terms: Vec<(UnitOp, UnitTerm)> = Vec::new();
    let mut op = UnitOp::Mul;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if c == '*' || c == '/' {
            terms.push((op, term(&text[start..i])));
            op = if c == '*' { UnitOp::Mul } else { UnitOp::Div };
            start = i + 1;
        }
    }
    terms.push((op, term(&text[start..])));
    let mut it = terms.into_iter();
    let first = it.next().unwrap().1;
    Node::new(
        UnitTerms {
            first,
            rest: it.collect(),
        },
        Span::new(3, 4),
    )
}

fn num(text: &str) -> Rat {
    match text.strip_prefix('-') {
        Some(rest) => Rat::parse_literal(rest, LIMIT).unwrap().neg(),
        None => Rat::parse_literal(text, LIMIT).unwrap(),
    }
}

fn unit_of(reg: &UnitRegistry, text: &str) -> CompoundUnit {
    let (u, scale) = reg.resolve(&uexpr(text)).unwrap();
    assert!(scale.is_one(), "{text} has a scale");
    u
}

/// A literal `3 km`, `-2 km`, `0.92 EUR/USD`.
fn m(reg: &UnitRegistry, text: &str) -> Measure {
    let (n, u) = text.split_once(' ').unwrap();
    Quantity::literal(&num(n), reg.resolve(&uexpr(u)).unwrap()).unwrap()
}

fn q(reg: &UnitRegistry, text: &str) -> Quantity {
    match m(reg, text) {
        Measure::Quantity(q) => q,
        Measure::Number(n) => panic!("{text} is the number {n}"),
    }
}

fn show(m: &Measure) -> String {
    match m {
        Measure::Quantity(q) => q.to_string(),
        Measure::Number(n) => n.to_text(),
    }
}

fn err_text(e: &QuantityError) -> String {
    e.diagnostic(Span::at(0)).to_string()
}

fn reg() -> UnitRegistry {
    UnitRegistry::new()
}

fn decl(spellings: &[&str], definition: Option<(&str, &str)>) -> UnitDecl {
    UnitDecl {
        spellings: spellings
            .iter()
            .enumerate()
            .map(|(i, s)| Ident::new(s, Span::at(i as u32)))
            .collect(),
        definition: definition.map(|(n, u)| (Node::new(n.into(), Span::at(20)), uexpr(u))),
    }
}

fn program(reg: &mut UnitRegistry, text: &str) -> Result<(), QuantityError> {
    reg.declare(
        &decl_from(text),
        DeclaredBy::Program { source: SOURCE },
        LIMIT,
    )
}

/// A program text whose lines give the line numbers of `name_taken`.
const SOURCE: &str = "line one\nline two\nline three\n";

/// `apple or apples`, `dozen = 12 apples`.
fn decl_from(text: &str) -> UnitDecl {
    let (names, def) = match text.split_once(" = ") {
        Some((names, def)) => (names, Some(def.split_once(' ').unwrap())),
        None => (text, None),
    };
    let spellings: Vec<&str> = names.split(" or ").collect();
    decl(&spellings, def)
}

fn hash<T: Hash>(t: &T) -> u64 {
    FixedState.hash_one(t)
}

// ---------------------------------------------------------------------------
// The table
// ---------------------------------------------------------------------------

fn row_spellings(row: &Row) -> Vec<&'static str> {
    row.symbol
        .into_iter()
        .chain(row.words.iter().copied())
        .collect()
}

fn ratio_rat(r: crate::library::unit_table::Ratio) -> Rat {
    Rat::new(Int::from_u64(r.num), Int::from_u64(r.den)).unwrap()
}

#[test]
fn every_row_converts_to_its_base_exactly() {
    let reg = reg();
    for row in UNITS {
        let base = Dimension::of_kind(row.kind).base_unit();
        for s in row_spellings(row) {
            let one = q(&reg, &format!("1 {s}"));
            let converted = one.convert(&base).unwrap();
            let expected = &ratio_rat(row.factor) + &ratio_rat(row.offset);
            assert_eq!(converted.value(), &expected, "1 {s} in {base}");
            let text = match expected.to_text().split_once('/') {
                Some((n, d)) => format!("({n} {base}) / {d}"),
                None => format!("{expected} {base}"),
            };
            assert_eq!(converted.to_string(), text);
        }
    }
    for c in CURRENCIES {
        assert_eq!(q(&reg, &format!("1 {c}")).to_string(), format!("1 {c}"));
    }
}

#[test]
fn the_document_sizes() {
    let reg = reg();
    let cases = [
        ("1 inch", "cm", "2.54 cm"),
        ("1 mi", "m", "1609.344 m"),
        ("1 acre", "m^2", "4046.8564224 m^2"),
        ("1 us_gallon", "L", "3.785411784 L"),
        ("1 us_gallon", "inch^3", "231 inch^3"),
        ("1 lb", "kg", "0.45359237 kg"),
        ("1 imperial_gallon", "L", "4.54609 L"),
        ("1 mph", "mi/h", "1 mi/h"),
        ("1 kn", "nmi/h", "1 nmi/h"),
        ("1 ft", "inch", "12 inch"),
        ("1 yd", "ft", "3 ft"),
        ("1 mi", "yd", "1760 yd"),
        ("1 st", "lb", "14 lb"),
        ("1 short_ton", "lb", "2000 lb"),
        ("1 long_ton", "lb", "2240 lb"),
        ("1 oz", "lb", "0.0625 lb"),
        ("1 acre", "ft^2", "43560 ft^2"),
        ("1 us_teaspoon", "us_tablespoon", "(1 us_tablespoon) / 3"),
        (
            "1 imperial_fluid_ounce",
            "imperial_gallon",
            "0.00625 imperial_gallon",
        ),
        ("1 wk", "d", "7 d"),
        ("1 d", "s", "86400 s"),
        ("1 century", "years", "100 years"),
        ("1 decade", "months", "120 months"),
        ("1 ha", "m^2", "10000 m^2"),
        ("1 L", "m^3", "0.001 m^3"),
        ("1 L", "cm^3", "1000 cm^3"),
        ("1 delta_degF", "delta_K", "(5 delta_K) / 9"),
        ("0 degC", "K", "273.15 K"),
        ("32 degF", "degC", "0 degC"),
        ("212 degF", "degC", "100 degC"),
        ("20 degC", "degF", "68 degF"),
        ("26.2 miles", "km", "42.1648128 km"),
        ("3 kilometres", "km", "3 km"),
    ];
    for (from, to, expected) in cases {
        let got = q(&reg, from).convert(&unit_of(&reg, to)).unwrap();
        assert_eq!(got.to_string(), expected, "{from} in {to}");
    }
}

#[test]
fn round_trips_between_every_two_units_of_a_kind() {
    let reg = reg();
    let values = ["1", "-7.25", "1/3", "123456789.000001"];
    for a in UNITS {
        for b in UNITS.iter().filter(|b| b.kind == a.kind) {
            let (sa, sb) = (row_spellings(a)[0], row_spellings(b)[0]);
            let (ua, ub) = (unit_of(&reg, sa), unit_of(&reg, sb));
            for v in values {
                let n = if v == "1/3" {
                    Rat::new(Int::from_i64(1), Int::from_i64(3)).unwrap()
                } else {
                    num(v)
                };
                let x = match Quantity::measure(n.clone(), ua.clone()).unwrap() {
                    Measure::Quantity(x) => x,
                    Measure::Number(_) => unreachable!(),
                };
                let back = x.convert(&ub).unwrap().convert(&ua).unwrap();
                assert_eq!(back.value(), &n, "{v} {sa} -> {sb} -> {sa}");
                assert_eq!(back.to_string(), x.to_string());
            }
        }
    }
}

#[test]
fn unit_names_follow_the_table() {
    let mut reg = reg();
    program(&mut reg, "apple or apples").unwrap();
    let names = reg.unit_names();
    let spellings: Vec<&str> = names.spellings().collect();
    let mut expected: Vec<&str> = UNITS.iter().flat_map(row_spellings).collect();
    expected.extend(CURRENCIES.iter().copied());
    expected.extend(["apple", "apples"]);
    assert_eq!(spellings, expected);
    for r in REJECTED {
        for s in r.spellings {
            assert_eq!(names.rejected_hint(s), Some(r.hint));
        }
    }
    assert!(names.is_known("km") && names.is_known("USD") && names.is_known("apples"));
    assert!(!names.is_known("Km"));
}

// ---------------------------------------------------------------------------
// The documents' examples
// ---------------------------------------------------------------------------

#[test]
fn multiplying_and_dividing_table() {
    let r = reg();
    let div = |a: &str, b: &str| show(&q(&r, a).div(&q(&r, b)).unwrap());
    let mul = |a: &str, b: &str| show(&q(&r, a).mul(&q(&r, b)).unwrap());
    assert_eq!(div("10 km", "2 km"), "5");
    assert_eq!(div("10 km", "500 m"), "20");
    assert_eq!(mul("2 m", "3 m"), "6 m^2");
    assert_eq!(mul("90 min", "80 km/h"), "120 km");
    assert_eq!(div("120 kilometres", "1.5 hours"), "80 kilometres/hours");
    assert_eq!(
        Quantity::number_div(&num("6"), &q(&r, "3 s"))
            .unwrap()
            .to_string(),
        "2 s^-1"
    );
    assert_eq!(mul("50 USD", "0.92 EUR/USD"), "46 EUR");
    // language-design.md, "Quantities".
    assert_eq!(div("120 km", "1.5 h"), "80 km/h");
}

#[test]
fn adding_and_converting_examples() {
    let r = reg();
    let add = |a: &str, b: &str| q(&r, a).add(&q(&r, b));
    assert_eq!(add("3 km", "200 m").unwrap().to_string(), "3.2 km");
    assert_eq!(
        err_text(&add("3 km", "2 kg").unwrap_err()),
        "cannot combine Length and Mass"
    );
    assert_eq!(
        err_text(&add("5 USD", "3 EUR").unwrap_err()),
        "cannot combine Money in USD and Money in EUR"
    );
    assert_eq!(add("2 h", "30 min").unwrap().to_string(), "2.5 h");
    assert!(q(&r, "1 km") == q(&r, "1000 m"));
    assert_eq!(hash(&q(&r, "1 km")), hash(&q(&r, "1000 m")));
    assert_eq!(
        q(&r, "1 km").compare(&q(&r, "999 m")).unwrap(),
        Ordering::Greater
    );
    // A quantity whose number does not end as a decimal.
    let third = q(&r, "1 km").div_number(&num("3")).unwrap();
    assert_eq!(third.to_string(), "(1 km) / 3");
    let neg = q(&r, "-2 km").div_number(&num("3")).unwrap();
    assert_eq!(neg.to_string(), "(-2 km) / 3");
    assert_eq!(q(&r, "3.2 km").to_string(), "3.2 km");
    // div and mod on quantities (library.md section 2).
    assert_eq!(
        q(&r, "7 m").div_floor(&q(&r, "2 m")).unwrap(),
        Int::from_i64(3)
    );
    assert_eq!(
        q(&r, "7 m").mod_floor(&q(&r, "2 m")).unwrap().to_string(),
        "1 m"
    );
    assert_eq!(
        q(&r, "1 km")
            .mod_floor(&q(&r, "300 m"))
            .unwrap()
            .to_string(),
        "0.1 km"
    );
    // A compound unit as written.
    let force = q(&r, "1 kg*m/s^2");
    assert_eq!(force.to_string(), "1 kg*m/s^2");
    assert_eq!(q(&r, "9.81 m/s^2").to_string(), "9.81 m/s^2");
    let per = Quantity::number_div(&num("1"), &q(&r, "1 s*m")).unwrap();
    assert_eq!(per.to_string(), "1 s^-1/m");
    assert_eq!(q(&r, "2 m/s/kg").to_string(), "2 m/s/kg");
    // (2 m)^2
    assert_eq!(show(&q(&r, "2 m").pow(&num("2"), LIMIT).unwrap()), "4 m^2");
    assert_eq!(
        show(&q(&r, "2 m").pow(&num("-1"), LIMIT).unwrap()),
        "0.5 m^-1"
    );
    assert_eq!(show(&q(&r, "2 m").pow(&num("0"), LIMIT).unwrap()), "1");
    // An inch is exactly 2.54 cm.
    assert_eq!(
        q(&r, "1 inch")
            .convert(&unit_of(&r, "cm"))
            .unwrap()
            .to_string(),
        "2.54 cm"
    );
    // A dimensionless unit expression is a plain number.
    assert_eq!(show(&m(&r, "1 L/m^3")), "0.001");
    assert_eq!(show(&m(&r, "5 m/m")), "5");
    // Two atoms of one kind in a written unit merge.
    assert_eq!(show(&m(&r, "3 m*cm")), "0.03 m^2");
}

#[test]
fn own_units_example() {
    // unit apple or apples; unit dozen = 12 apples;
    // answer 3 dozen + 5 apples in apples  ->  41 apples
    let mut r = reg();
    program(&mut r, "apple or apples").unwrap();
    program(&mut r, "dozen = 12 apples").unwrap();
    let sum = q(&r, "3 dozen").add(&q(&r, "5 apples")).unwrap();
    assert_eq!(sum.to_string(), "(41 dozen) / 12");
    let apples = sum.convert(&unit_of(&r, "apples")).unwrap();
    assert_eq!(apples.to_string(), "41 apples");
    assert_eq!(apples.kind_name(), "Quantity in apples");
    assert_eq!(q(&r, "1 dozen").kind_name(), "Quantity in apples");
    assert_eq!(
        err_text(&q(&r, "1 apple").add(&q(&r, "1 kg")).unwrap_err()),
        "cannot combine Quantity in apples and Mass"
    );
}

#[test]
fn temperature_rules() {
    let r = reg();
    let hint = " - use delta_degC for a change in temperature";
    let sub = |a: &str, b: &str| q(&r, a).sub(&q(&r, b));
    let add = |a: &str, b: &str| q(&r, a).add(&q(&r, b));
    assert_eq!(
        sub("25 degC", "68 degF").unwrap().to_string(),
        "5 delta_degC"
    );
    assert_eq!(
        sub("68 degF", "20 degC").unwrap().to_string(),
        "0 delta_degF"
    );
    assert_eq!(sub("300 K", "0 degC").unwrap().to_string(), "26.85 delta_K");
    assert_eq!(
        sub("1 celsius", "0 degC").unwrap().to_string(),
        "1 delta_degC"
    );
    assert_eq!(
        add("20 degC", "5 delta_degC").unwrap().to_string(),
        "25 degC"
    );
    assert_eq!(
        add("32 degF", "5 delta_degC").unwrap().to_string(),
        "41 degF"
    );
    assert_eq!(
        add("5 delta_degC", "20 degC").unwrap().to_string(),
        "25 degC"
    );
    assert_eq!(
        sub("20 degC", "9 delta_degF").unwrap().to_string(),
        "15 degC"
    );
    assert_eq!(
        add("5 delta_degC", "9 delta_degF").unwrap().to_string(),
        "10 delta_degC"
    );
    assert_eq!(
        err_text(&add("20 degC", "20 degC").unwrap_err()),
        format!("cannot combine Temperature and Temperature{hint}")
    );
    assert_eq!(
        err_text(&sub("5 delta_degC", "20 degC").unwrap_err()),
        format!("cannot combine TemperatureChange and Temperature{hint}")
    );
    // Multiplying: only K, and only by a number.
    assert_eq!(
        q(&r, "300 K").mul_number(&num("2")).unwrap().to_string(),
        "600 K"
    );
    assert_eq!(
        q(&r, "300 kelvin")
            .div_number(&num("2"))
            .unwrap()
            .to_string(),
        "150 kelvin"
    );
    assert_eq!(
        err_text(&q(&r, "20 degC").mul_number(&num("2")).unwrap_err()),
        format!("cannot combine Temperature and Number{hint}")
    );
    assert_eq!(
        err_text(&q(&r, "300 K").mul(&q(&r, "2 s")).unwrap_err()),
        format!("cannot combine Temperature and Duration{hint}")
    );
    assert!(q(&r, "300 K").div(&q(&r, "300 K")).is_err());
    assert_eq!(
        err_text(&Quantity::number_div(&num("1"), &q(&r, "300 K")).unwrap_err()),
        format!("cannot combine Number and Temperature{hint}")
    );
    assert!(q(&r, "300 K").pow(&num("2"), LIMIT).is_err());
    // Compound units use the change units.
    let change = sub("30 degC", "20 degC").unwrap();
    assert_eq!(show(&change.div(&q(&r, "2 h")).unwrap()), "5 delta_degC/h");
    let e = r.resolve(&uexpr("degC/h")).unwrap_err();
    assert_eq!(
        err_text(&e),
        format!("cannot combine Temperature and Duration{hint}")
    );
    assert!(r.resolve(&uexpr("h/degF")).is_err());
    assert!(r.resolve(&uexpr("K^2")).is_err());
    assert!(r.resolve(&uexpr("delta_degC/h")).is_ok());
    // Comparing across scales converts.
    assert_eq!(
        q(&r, "25 degC").compare(&q(&r, "68 degF")).unwrap(),
        Ordering::Greater
    );
    assert!(q(&r, "20 degC") == q(&r, "68 degF"));
    assert!(q(&r, "0 degC") != q(&r, "273.15 delta_K"));
    // Negating a reading keeps its scale.
    assert_eq!(q(&r, "5 degC").neg().to_string(), "-5 degC");
    assert_eq!(q(&r, "-5 degC").abs().to_string(), "5 degC");
    // A temperature and a change do not convert into each other.
    assert!(q(&r, "5 degC").convert(&unit_of(&r, "delta_degC")).is_err());
}

#[test]
fn calendar_steps() {
    let r = reg();
    let e = q(&r, "1 year").convert(&unit_of(&r, "days")).unwrap_err();
    assert_eq!(
        err_text(&e),
        "cannot convert Quantity in months to Duration - subtract two dates to count days"
    );
    assert_eq!(
        q(&r, "2 years")
            .convert(&unit_of(&r, "months"))
            .unwrap()
            .to_string(),
        "24 months"
    );
    assert_eq!(
        q(&r, "1 year").add(&q(&r, "3 months")).unwrap().to_string(),
        "1.25 year"
    );
    assert_eq!(
        err_text(&q(&r, "1 month").add(&q(&r, "30 days")).unwrap_err()),
        "cannot combine Quantity in months and Duration"
    );
    // A rate per month is an ordinary compound quantity.
    let rent = q(&r, "1000 USD/month").mul(&q(&r, "1 year")).unwrap();
    assert_eq!(show(&rent), "12000 USD");
}

#[test]
fn kind_names() {
    let r = reg();
    let name = |t: &str| q(&r, &format!("1 {t}")).kind_name();
    assert_eq!(name("km"), "Length");
    assert_eq!(name("g"), "Mass");
    assert_eq!(name("h"), "Duration");
    assert_eq!(name("ha"), "Area");
    assert_eq!(name("m^2"), "Area");
    assert_eq!(name("L"), "Volume");
    assert_eq!(name("km/h"), "Speed");
    assert_eq!(name("mph"), "Speed");
    assert_eq!(name("degF"), "Temperature");
    assert_eq!(name("delta_degF"), "TemperatureChange");
    assert_eq!(name("months"), "Quantity in months");
    assert_eq!(name("USD"), "Money in USD");
    assert_eq!(name("USD/h"), "Quantity in USD/h");
    assert_eq!(name("kg/m^3"), "Quantity in kg/m^3");
    assert_eq!(name("EUR/USD"), "Quantity in EUR/USD");
    let density = unit_of(&r, "g/cm^3").dimension().unwrap();
    assert_eq!(density.kind_name(), "Quantity in kg/m^3");
    let rate = unit_of(&r, "USD/EUR").dimension().unwrap();
    assert_eq!(rate.kind_name(), "Quantity in USD/EUR");
    assert_eq!(Dimension::none().kind_name(), "Number");
    for row in KINDS {
        assert_eq!(Dimension::of_kind(row.kind).kind_name(), row.type_name);
        assert_eq!(
            Dimension::of_kind(row.kind).base_unit().to_string(),
            row.base_unit
        );
        if !row.type_name.contains(' ') {
            assert_eq!(
                Dimension::named(row.type_name),
                Some(Dimension::of_kind(row.kind))
            );
        }
    }
    assert_eq!(Dimension::named("Quantity in months"), None);
    assert_eq!(Dimension::named("Number"), None);
    assert_eq!(
        r.money("USD"),
        Some(unit_of(&r, "USD").dimension().unwrap())
    );
    assert_eq!(r.money("km"), None);
    assert_eq!(
        Dimension::of_kind(Kind::Speed).base_unit().to_string(),
        "m/s"
    );
}

#[test]
fn type_level_checks() {
    let r = reg();
    let d = |t: &str| unit_of(&r, t).dimension().unwrap();
    let length = d("m");
    let temp = d("degC");
    let change = d("delta_degC");
    assert_eq!(dim_add(&length, &d("km")).unwrap(), length);
    assert_eq!(dim_add(&temp, &change).unwrap(), temp);
    assert_eq!(dim_add(&change, &temp).unwrap(), temp);
    assert_eq!(dim_sub(&temp, &temp).unwrap(), change);
    assert_eq!(dim_sub(&temp, &change).unwrap(), temp);
    assert!(dim_add(&temp, &temp).is_err());
    assert!(dim_sub(&change, &temp).is_err());
    let e = dim_add(&length, &d("kg")).unwrap_err();
    let diag = e.diagnostic(Span::new(5, 6));
    assert_eq!(diag.kind, ErrorKind::KindMismatch);
    assert_eq!(diag.span, Some(Span::new(5, 6)));
    assert_eq!(diag.message, "cannot combine Length and Mass");
    assert_eq!(diag.suggestion, None);
    assert_eq!(dim_mul(&length, &length).unwrap(), d("m^2"));
    assert_eq!(dim_div(&d("km"), &d("h")).unwrap(), d("m/s"));
    assert!(dim_div(&length, &length).unwrap().is_none());
    assert_eq!(dim_mul(&temp, &Dimension::none()).unwrap(), temp);
    assert!(dim_mul(&temp, &length).is_err());
    assert!(dim_div(&Dimension::none(), &temp).is_err());
    assert!(dim_mul(&change, &d("h")).is_ok());
    assert_eq!(dim_pow(&length, 3).unwrap(), d("L"));
    assert!(dim_pow(&length, 0).unwrap().is_none());
    assert!(dim_pow(&temp, 2).is_err());
    assert!(dim_pow(&length, 1001).is_err());
    assert!(dim_convert(&d("mi"), &d("km")).is_ok());
    let e = dim_convert(&d("years"), &d("d")).unwrap_err();
    assert_eq!(
        err_text(&e),
        "cannot convert Quantity in months to Duration - subtract two dates to count days"
    );
    assert!(dim_compare(&d("USD"), &d("EUR")).is_err());
    assert!(dim_div_mod(&length, &length).is_ok());
    assert!(dim_div_mod(&temp, &temp).is_err());
}

// ---------------------------------------------------------------------------
// The registry
// ---------------------------------------------------------------------------

#[test]
fn declaring_units() {
    let mut r = reg();
    program(&mut r, "apple or apples").unwrap();
    assert!(r.is_known("apple") && r.is_known("apples"));
    // A currency already built in: allowed, and nothing changes.
    program(&mut r, "USD").unwrap();
    assert_eq!(q(&r, "1 USD").kind_name(), "Money in USD");
    // A new currency code is a currency.
    program(&mut r, "BTC").unwrap();
    assert_eq!(q(&r, "1 BTC").kind_name(), "Money in BTC");
    assert_eq!(r.money("BTC"), Some(q(&r, "1 BTC").dimension().clone()));
    let e = program(&mut r, "BTC").unwrap_err();
    assert_eq!(
        err_text(&e),
        "BTC is already defined at line 1 - choose another name"
    );
    // A built-in spelling.
    let e = program(&mut r, "m").unwrap_err();
    assert_eq!(err_text(&e), "m is built in - choose another name");
    let e = program(&mut r, "USD or dollars").unwrap_err();
    assert_eq!(err_text(&e), "USD is built in - choose another name");
    assert!(!r.is_known("dollars"));
    let e = program(&mut r, "kilometre = 1000 m").unwrap_err();
    assert_eq!(err_text(&e), "kilometre is built in - choose another name");
    // The same spelling twice in one statement.
    assert!(program(&mut r, "pear or pear").is_err());
    assert!(!r.is_known("pear"));
    // A reserved word.
    let e = program(&mut r, "in").unwrap_err();
    assert_eq!(err_text(&e), "in is a reserved word - choose another name");
    // A factor that is not positive.
    let e = program(&mut r, "none = 0 apples").unwrap_err();
    assert_eq!(
        err_text(&e),
        "a unit factor needs a positive number, found 0"
    );
    assert_eq!(e.at, Some(Span::at(20)));
    // A definition in a temperature scale.
    let e = program(&mut r, "mK = 0.001 K").unwrap_err();
    assert!(err_text(&e).ends_with("use delta_degC for a change in temperature"));
    // Definitions in other units.
    program(&mut r, "kmph = 1 km/h").unwrap();
    assert_eq!(q(&r, "36 kmph").kind_name(), "Speed");
    assert_eq!(
        q(&r, "36 kmph")
            .convert(&unit_of(&r, "m/s"))
            .unwrap()
            .to_string(),
        "10 m/s"
    );
    program(&mut r, "cent or cents = 0.01 USD").unwrap();
    assert_eq!(
        q(&r, "5 USD").add(&q(&r, "50 cents")).unwrap().to_string(),
        "5.5 USD"
    );
    // A rejected name may be declared.
    program(&mut r, "gallon = 4.54609 L").unwrap();
    assert!(r.reg_names_known("gallon"));
    // A host unit, then the program declaring it again.
    let mut r = reg();
    r.declare(&decl_from("widget"), DeclaredBy::Host, LIMIT)
        .unwrap();
    let e = program(&mut r, "widget").unwrap_err();
    assert_eq!(err_text(&e), "widget is built in - choose another name");
    r.declare(&decl_from("VND"), DeclaredBy::Host, LIMIT)
        .unwrap();
    program(&mut r, "VND").unwrap();
    assert_eq!(r.declared().collect::<Vec<_>>(), ["widget", "VND"]);
}

impl UnitRegistry {
    fn reg_names_known(&self, s: &str) -> bool {
        self.unit_names().is_known(s) && self.unit_names().rejected_hint(s).is_none()
    }
}

#[test]
fn line_numbers_of_earlier_declarations() {
    let mut r = reg();
    let mut d = decl_from("apple");
    d.spellings[0].span = Span::at(12); // on line 2
    r.declare(&d, DeclaredBy::Program { source: SOURCE }, LIMIT)
        .unwrap();
    let e = program(&mut r, "apple").unwrap_err();
    assert_eq!(
        err_text(&e),
        "apple is already defined at line 2 - choose another name"
    );
}

// ---------------------------------------------------------------------------
// Hostile inputs
// ---------------------------------------------------------------------------

#[test]
fn hostile_exponents() {
    let r = reg();
    let e = r.resolve(&uexpr("m^0")).unwrap_err();
    assert_eq!(
        err_text(&e),
        "a unit exponent needs a number other than 0, found 0"
    );
    assert_eq!(e.at, Some(Span::new(7, 8)));
    assert!(r.resolve(&uexpr("m^-0")).is_err());
    assert!(r.resolve(&uexpr("m^000")).is_err());
    let e = r.resolve(&uexpr("m^1001")).unwrap_err();
    assert_eq!(
        err_text(&e),
        "a unit exponent needs a whole number from -1000 to 1000, found 1001"
    );
    assert!(r.resolve(&uexpr("m^99999999999999999999999999")).is_err());
    assert!(r.resolve(&uexpr("m^-99999999999999999999999999")).is_err());
    assert!(r.resolve(&uexpr("m^1000")).is_ok());
    assert!(r.resolve(&uexpr("m^-1000")).is_ok());
    // Exponents adding past the bound.
    assert!(r.resolve(&uexpr("m^1000*cm")).is_err());
    let big = q(&r, "1 m^600");
    assert!(big.mul(&big).is_err());
    assert!(r.resolve(&uexpr("L^400")).is_err());
    // Powers of quantities.
    assert!(q(&r, "1 m").pow(&num("1001"), LIMIT).is_err());
    assert!(q(&r, "2 m").pow(&num("0.5"), LIMIT).is_err());
    let e = q(&r, "2 m").pow(&num("0.5"), LIMIT).unwrap_err();
    assert_eq!(
        e.diagnostic(Span::at(0)).message,
        "a power of a quantity needs a whole number, found 0.5"
    );
    assert!(matches!(
        q(&r, "0 m").pow(&num("-1"), LIMIT).unwrap_err().problem,
        Problem::DivisionByZero
    ));
    assert!(matches!(
        q(&r, "10 m").pow(&num("1000"), 10).unwrap_err().problem,
        Problem::TooLarge { limit: 10 }
    ));
    assert!(
        q(&r, "1 m")
            .pow(&num("99999999999999999999999"), LIMIT)
            .is_err()
    );
    // An unknown spelling.
    let e = r.resolve(&uexpr("Km")).unwrap_err();
    assert_eq!(err_text(&e), "unknown unit: Km");
}

#[test]
fn hostile_operations() {
    let r = reg();
    assert!(matches!(
        q(&r, "1 m").div(&q(&r, "0 s")).unwrap_err().problem,
        Problem::DivisionByZero
    ));
    assert!(q(&r, "1 m").div_number(&Rat::zero()).is_err());
    assert!(Quantity::number_div(&num("1"), &q(&r, "0 s")).is_err());
    assert!(q(&r, "1 m").div_floor(&q(&r, "0 m")).is_err());
    assert!(q(&r, "1 m").mod_floor(&q(&r, "0 cm")).is_err());
    assert!(q(&r, "1 USD").add(&q(&r, "1 EUR")).is_err());
    assert!(q(&r, "1 USD").compare(&q(&r, "1 EUR")).is_err());
    assert!(q(&r, "1 USD").convert(&unit_of(&r, "EUR")).is_err());
    assert!(q(&r, "1 m").convert(&unit_of(&r, "s")).is_err());
    let e = q(&r, "1 m").convert(&unit_of(&r, "s")).unwrap_err();
    assert_eq!(err_text(&e), "cannot convert Length to Duration");
    // Same size, different kinds: not equal, but ordered.
    let a = q(&r, "1000 m");
    let b = q(&r, "1000 s");
    assert!(a != b);
    assert_ne!(a.cmp(&b), Ordering::Equal);
    assert_eq!(a.cmp(&b), b.cmp(&a).reverse());
}

// ---------------------------------------------------------------------------
// The algebra against a slow reference
// ---------------------------------------------------------------------------

const POOL: &[&str] = &[
    "m",
    "km",
    "cm",
    "inch",
    "ft",
    "mi",
    "kg",
    "g",
    "lb",
    "oz",
    "s",
    "min",
    "h",
    "d",
    "L",
    "mL",
    "us_gallon",
    "ha",
    "acre",
    "mph",
    "kn",
    "USD",
    "EUR",
    "months",
    "years",
    "delta_degC",
    "delta_degF",
    "nm",
    "t",
];

/// The base kinds of a built-in spelling, as text keys, and its factor,
/// worked out from the tables alone.
fn reference_unit(s: &str) -> (Vec<(String, i64)>, Rat) {
    if CURRENCIES.contains(&s) {
        return (vec![(format!("currency {s}"), 1)], Rat::one());
    }
    let row = crate::library::unit_table::unit(s).unwrap();
    let k = KINDS.iter().find(|k| k.kind == row.kind).unwrap();
    let kinds = if k.built_from.is_empty() {
        vec![(format!("{:?}", row.kind), 1)]
    } else {
        k.built_from
            .iter()
            .map(|(b, e)| (format!("{b:?}"), i64::from(*e)))
            .collect()
    };
    (kinds, ratio_rat(row.factor))
}

/// A quantity as the reference sees it: its size in base units and its
/// base kinds.
#[derive(Debug, PartialEq)]
struct Ref {
    size: Rat,
    kinds: BTreeMap<String, i64>,
}

fn slow_pow(r: &Rat, e: i64) -> Rat {
    let mut out = Rat::one();
    for _ in 0..e.unsigned_abs() {
        out = &out * r;
    }
    if e < 0 { out.recip().unwrap() } else { out }
}

fn reference(value: &Rat, terms: &[(String, i64)]) -> Ref {
    let mut size = value.clone();
    let mut kinds = BTreeMap::new();
    for (s, e) in terms {
        let (ks, f) = reference_unit(s);
        size = &size * &slow_pow(&f, *e);
        for (k, ke) in ks {
            *kinds.entry(k).or_insert(0) += ke * e;
        }
    }
    kinds.retain(|_, e| *e != 0);
    Ref { size, kinds }
}

fn key(k: &BaseKind) -> String {
    match k {
        BaseKind::Currency(c) => format!("currency {c}"),
        other => format!("{other:?}"),
    }
}

fn ref_of(m: &Measure) -> Ref {
    match m {
        Measure::Number(n) => Ref {
            size: n.clone(),
            kinds: BTreeMap::new(),
        },
        Measure::Quantity(q) => Ref {
            size: q.base_value().clone(),
            kinds: q
                .dimension()
                .parts()
                .iter()
                .map(|(k, e)| (key(k), i64::from(*e)))
                .collect(),
        },
    }
}

fn random_rat(rng: &mut Rng) -> Rat {
    let n = rng.range_i64(-1000, 1000);
    let d = rng.range_i64(1, 12);
    Rat::new(Int::from_i64(n), Int::from_i64(d)).unwrap()
}

/// Random terms with no two of one kind, so the written unit is the unit.
fn random_terms(rng: &mut Rng) -> Vec<(String, i64)> {
    let count = 1 + rng.index(3);
    let mut terms: Vec<(String, i64)> = Vec::new();
    while terms.len() < count {
        let s = *rng.pick(POOL);
        let kind = reference_unit(s).0;
        if terms.iter().any(|(t, _)| reference_unit(t).0 == kind) {
            continue;
        }
        let mut e = rng.range_i64(-3, 3);
        if e == 0 {
            e = 1;
        }
        terms.push((s.to_string(), e));
    }
    terms
}

fn terms_text(terms: &[(String, i64)]) -> String {
    let mut out = String::new();
    for (i, (s, e)) in terms.iter().enumerate() {
        if i > 0 {
            out.push(if *e < 0 { '/' } else { '*' });
        }
        let shown = if i > 0 { e.abs() } else { *e };
        out.push_str(s);
        if shown != 1 {
            out.push_str(&format!("^{shown}"));
        }
    }
    out
}

fn make(reg: &UnitRegistry, value: &Rat, terms: &[(String, i64)]) -> Measure {
    let resolved = reg.resolve(&uexpr(&terms_text(terms))).unwrap();
    Quantity::literal(value, resolved).unwrap()
}

/// The printed unit of `a * b` (or `a / b`) by a second, plain reading of
/// the rule: walk the atoms, merge by kind into the first, drop zeros at
/// the end, print positives then negatives.
fn reference_merge(a: &[(String, i64)], b: &[(String, i64)], sign: i64) -> String {
    let mut atoms: Vec<(String, i64)> = a.to_vec();
    for (s, e) in b {
        let kind = reference_unit(s).0;
        let mut found = false;
        for atom in atoms.iter_mut() {
            if reference_unit(&atom.0).0 == kind {
                atom.1 += e * sign;
                found = true;
                break;
            }
        }
        if !found {
            atoms.push((s.clone(), e * sign));
        }
    }
    let atoms: Vec<(String, i64)> = atoms.into_iter().filter(|a| a.1 != 0).collect();
    let pos: Vec<String> = atoms
        .iter()
        .filter(|a| a.1 > 0)
        .map(|(s, e)| {
            if *e == 1 {
                s.clone()
            } else {
                format!("{s}^{e}")
            }
        })
        .collect();
    let neg: Vec<&(String, i64)> = atoms.iter().filter(|a| a.1 < 0).collect();
    let mut out = pos.join("*");
    for (i, (s, e)) in neg.iter().enumerate() {
        if pos.is_empty() && i == 0 {
            out.push_str(&format!("{s}^{e}"));
        } else if *e == -1 {
            out.push_str(&format!("/{s}"));
        } else {
            out.push_str(&format!("/{s}^{}", -e));
        }
    }
    out
}

fn unit_text(m: &Measure) -> String {
    match m {
        Measure::Quantity(q) => q.unit().to_string(),
        Measure::Number(_) => String::new(),
    }
}

#[test]
fn literals_match_the_reference() {
    let r = reg();
    property("literal sizes", 0x5eed_0001, 400, |rng| {
        let terms = random_terms(rng);
        let v = random_rat(rng);
        let got = ref_of(&make(&r, &v, &terms));
        let want = reference(&v, &terms);
        (got == want)
            .then_some(())
            .ok_or_else(|| format!("{v} {terms:?}: {got:?} != {want:?}"))
    });
}

#[test]
fn products_and_quotients_match_the_reference() {
    let r = reg();
    property("mul and div", 0x5eed_0002, 400, |rng| {
        let (ta, tb) = (random_terms(rng), random_terms(rng));
        let (va, vb) = (random_rat(rng), random_rat(rng));
        let (Measure::Quantity(a), Measure::Quantity(b)) = (make(&r, &va, &ta), make(&r, &vb, &tb))
        else {
            return Ok(());
        };
        let (ra, rb) = (reference(&va, &ta), reference(&vb, &tb));
        let mut kinds = ra.kinds.clone();
        for (k, e) in &rb.kinds {
            *kinds.entry(k.clone()).or_insert(0) += e;
        }
        kinds.retain(|_, e| *e != 0);
        let product = a.mul(&b).map_err(|e| format!("{e:?}"))?;
        let want = Ref {
            size: &ra.size * &rb.size,
            kinds,
        };
        if ref_of(&product) != want {
            return Err(format!("{a} * {b} = {}", show(&product)));
        }
        if unit_text(&product) != reference_merge(&ta, &tb, 1) {
            return Err(format!("{a} * {b} prints {}", show(&product)));
        }
        if vb.is_zero() {
            return Ok(());
        }
        let quotient = a.div(&b).map_err(|e| format!("{e:?}"))?;
        if ref_of(&quotient).size != ra.size.checked_div(&rb.size).unwrap() {
            return Err(format!("{a} / {b} = {}", show(&quotient)));
        }
        if unit_text(&quotient) != reference_merge(&ta, &tb, -1) {
            return Err(format!("{a} / {b} prints {}", show(&quotient)));
        }
        // (a / b) * b has the size of a.
        if let Measure::Quantity(qt) = &quotient {
            let back = qt.mul(&b).map_err(|e| format!("{e:?}"))?;
            if ref_of(&back).size != ra.size {
                return Err(format!("({a} / {b}) * {b} = {}", show(&back)));
            }
        }
        Ok(())
    });
}

/// Another spelling of the same kinds: each term replaced by a random pool
/// unit of the same kind.
fn respell(rng: &mut Rng, terms: &[(String, i64)]) -> Vec<(String, i64)> {
    terms
        .iter()
        .map(|(s, e)| {
            let kind = reference_unit(s).0;
            let same: Vec<&str> = POOL
                .iter()
                .copied()
                .filter(|p| reference_unit(p).0 == kind)
                .collect();
            (rng.pick(&same).to_string(), *e)
        })
        .collect()
}

#[test]
fn sums_and_conversions_match_the_reference() {
    let r = reg();
    property("add and in", 0x5eed_0003, 400, |rng| {
        let ta = random_terms(rng);
        let (tb, tu) = (respell(rng, &ta), respell(rng, &ta));
        let (va, vb) = (random_rat(rng), random_rat(rng));
        let (Measure::Quantity(a), Measure::Quantity(b)) = (make(&r, &va, &ta), make(&r, &vb, &tb))
        else {
            return Ok(());
        };
        let u = r.resolve(&uexpr(&terms_text(&tu))).unwrap().0;
        let sum = a.add(&b).map_err(|e| format!("{e:?}"))?;
        if sum.base_value() != &(a.base_value() + b.base_value()) {
            return Err(format!("{a} + {b} = {sum}"));
        }
        if sum.unit() != a.unit() {
            return Err(format!("{a} + {b} is shown in {}", sum.unit()));
        }
        // (a + b) in u == (a in u) + (b in u), exactly and as printed.
        let left = sum.convert(&u).map_err(|e| format!("{e:?}"))?;
        let au = a.convert(&u).map_err(|e| format!("{e:?}"))?;
        let bu = b.convert(&u).map_err(|e| format!("{e:?}"))?;
        let right = au.add(&bu).map_err(|e| format!("{e:?}"))?;
        if left.to_string() != right.to_string() {
            return Err(format!("({a} + {b}) in {u}: {left} != {right}"));
        }
        // Round trip, and the difference.
        let back = au.convert(a.unit()).map_err(|e| format!("{e:?}"))?;
        if back.value() != a.value() || back.to_string() != a.to_string() {
            return Err(format!("{a} in {u} and back gives {back}"));
        }
        let diff = sum.sub(&b).map_err(|e| format!("{e:?}"))?;
        if diff != a {
            return Err(format!("{a} + {b} - {b} = {diff}"));
        }
        // Order, equality and hash agree with the size.
        let ord = a.compare(&b).map_err(|e| format!("{e:?}"))?;
        if ord != a.base_value().cmp(b.base_value()) || ord != a.cmp(&b) {
            return Err(format!("{a} against {b}"));
        }
        if a == au && hash(&a) != hash(&au) {
            return Err(format!("{a} and {au} hash apart"));
        }
        if a != au {
            return Err(format!("{a} != {au}"));
        }
        Ok(())
    });
}

#[test]
fn temperatures_match_the_reference() {
    let r = reg();
    let scales = ["K", "degC", "degF", "kelvin", "celsius", "fahrenheit"];
    // Kelvin of a reading, by the document's own definitions.
    let kelvin = |v: &Rat, s: &str| -> Rat {
        let c = |v: &Rat| v + &num("273.15");
        match s {
            "K" | "kelvin" => v.clone(),
            "degC" | "celsius" => c(v),
            _ => c(&(v - &num("32")).checked_div(&num("1.8")).unwrap()),
        }
    };
    property("temperatures", 0x5eed_0004, 300, |rng| {
        let (sa, sb) = (*rng.pick(&scales), *rng.pick(&scales));
        let (va, vb) = (random_rat(rng), random_rat(rng));
        let a = Quantity::measure(va.clone(), unit_of(&r, sa)).unwrap();
        let b = Quantity::measure(vb.clone(), unit_of(&r, sb)).unwrap();
        let (Measure::Quantity(a), Measure::Quantity(b)) = (a, b) else {
            return Err("not quantities".into());
        };
        if a.base_value() != &kelvin(&va, sa) {
            return Err(format!("{a} is {} K", a.base_value()));
        }
        let converted = a.convert(b.unit()).map_err(|e| format!("{e:?}"))?;
        if converted != a || converted.convert(a.unit()).unwrap().value() != &va {
            return Err(format!("{a} in {sb} gives {converted}"));
        }
        // b + (a - b) has the size of a.
        let change = a.sub(&b).map_err(|e| format!("{e:?}"))?;
        let back = b.add(&change).map_err(|e| format!("{e:?}"))?;
        if back != a {
            return Err(format!("{b} + ({a} - {b}) = {back}"));
        }
        if change.base_value() != &(&kelvin(&va, sa) - &kelvin(&vb, sb)) {
            return Err(format!("{a} - {b} = {change}"));
        }
        Ok(())
    });
}

#[test]
fn quantity_printing_reads_back() {
    let r = reg();
    property("printing", 0x5eed_0005, 300, |rng| {
        let terms = random_terms(rng);
        let v = random_rat(rng);
        let Measure::Quantity(x) = make(&r, &v, &terms) else {
            return Ok(());
        };
        let text = x.to_string();
        // `n unit` or `(n unit) / d`: read the parts back.
        let (number, unit, den) = match text.strip_prefix('(') {
            Some(rest) => {
                let (inner, den) = rest.split_once(") / ").unwrap();
                let (n, u) = inner.split_once(' ').unwrap();
                (n.to_string(), u.to_string(), Some(den.to_string()))
            }
            None => {
                let (n, u) = text.split_once(' ').unwrap();
                (n.to_string(), u.to_string(), None)
            }
        };
        let mut value = num(&number);
        if let Some(d) = den {
            value = value.checked_div(&num(&d)).unwrap();
        }
        let again = make_from_text(&r, &value, &unit);
        if again.to_string() != text || again != x {
            return Err(format!("{text} reads back as {again}"));
        }
        Ok(())
    });
}

fn make_from_text(r: &UnitRegistry, value: &Rat, unit: &str) -> Quantity {
    match Quantity::literal(value, r.resolve(&uexpr(unit)).unwrap()).unwrap() {
        Measure::Quantity(q) => q,
        Measure::Number(n) => panic!("{n}"),
    }
}

#[test]
fn halves_of_kinds_and_units_for_sqrt() {
    let r = reg();
    let area = q(&r, "9 km^2");
    assert_eq!(
        area.dimension().half(),
        Some(q(&r, "1 m").dimension().clone())
    );
    assert_eq!(
        area.unit().half().map(|u| u.to_string()),
        Some("km".to_string())
    );
    assert_eq!(
        q(&r, "1 m^4/s^2").unit().half().map(|u| u.to_string()),
        Some("m^2/s".to_string())
    );
    assert_eq!(q(&r, "1 m").dimension().half(), None);
    assert_eq!(q(&r, "1 m").unit().half(), None);
    // An even kind in a unit with odd powers.
    let odd = q(&r, "9 L/cm");
    assert!(odd.dimension().half().is_some());
    assert_eq!(odd.unit().half(), None);
}

#[test]
fn minus_and_abs_of_temperatures() {
    let r = reg();
    for t in ["5 degC", "-5 degF"] {
        let e = q(&r, t).checked_neg().unwrap_err();
        assert_eq!(
            err_text(&e),
            "cannot combine Number and Temperature - use delta_degC for a change in temperature"
        );
        let e = q(&r, t).checked_abs().unwrap_err();
        assert_eq!(
            err_text(&e),
            "cannot combine Temperature and Number - use delta_degC for a change in temperature"
        );
    }
    for t in ["5 K", "-5 delta_degC", "3 delta_degF", "-2 m"] {
        assert_eq!(q(&r, t).checked_neg().unwrap(), q(&r, t).neg());
        assert_eq!(q(&r, t).checked_abs().unwrap(), q(&r, t).abs());
    }
}

// ---------------------------------------------------------------------------
// Energy, power, pressure, data
// ---------------------------------------------------------------------------

#[test]
fn energy_power_and_pressure_are_the_compounds_they_equal() {
    let r = reg();
    let conv = |from: &str, to: &str| q(&r, from).convert(&unit_of(&r, to)).unwrap().to_string();
    assert_eq!(conv("1 kWh", "J"), "3600000 J");
    assert_eq!(conv("1 J", "kg*m^2/s^2"), "1 kg*m^2/s^2");
    assert_eq!(conv("1 cal", "J"), "4.184 J");
    assert_eq!(conv("2 kcal", "kJ"), "8.368 kJ");
    assert_eq!(conv("1 kW", "J/s"), "1000 J/s");
    assert_eq!(conv("1 bar", "kPa"), "100 kPa");
    assert_eq!(conv("1 Pa", "kg/m/s^2"), "1 kg/m/s^2");
    assert_eq!(conv("1 Pa", "J/m^3"), "1 J/m^3");
    assert_eq!(conv("1000 psi", "Pa"), "(8896443230521 Pa) / 1290320");
    let wh = q(&r, "1 W").mul(&q(&r, "1 h")).unwrap();
    let Measure::Quantity(wh) = wh else {
        panic!("a quantity")
    };
    assert_eq!(
        wh.convert(&unit_of(&r, "kWh")).unwrap().to_string(),
        "0.001 kWh"
    );
    let name = |t: &str| q(&r, &format!("1 {t}")).kind_name();
    assert_eq!(name("J"), "Energy");
    assert_eq!(name("kg*m^2/s^2"), "Energy");
    assert_eq!(name("W*h"), "Energy");
    assert_eq!(name("J/s"), "Power");
    assert_eq!(name("psi"), "Pressure");
    assert_eq!(name("B"), "Data");
    assert_eq!(name("Mbps"), "DataRate");
    assert_eq!(name("GB/s"), "DataRate");
    assert_eq!(name("kph"), "Speed");
    assert_eq!(
        Dimension::named("Energy").unwrap().base_unit().to_string(),
        "J"
    );
    assert_eq!(
        Dimension::named("DataRate")
            .unwrap()
            .base_unit()
            .to_string(),
        "bit/s"
    );
}

#[test]
fn data_units_count_powers_of_1000_and_1024() {
    let r = reg();
    let conv = |from: &str, to: &str| q(&r, from).convert(&unit_of(&r, to)).unwrap().to_string();
    assert_eq!(conv("1 B", "bit"), "8 bit");
    assert_eq!(conv("1 TB", "GB"), "1000 GB");
    assert_eq!(conv("1 TiB", "B"), "1099511627776 B");
    assert_eq!(conv("1 GiB", "MiB"), "1024 MiB");
    assert_eq!(conv("1 KiB", "kB"), "1.024 kB");
    assert_eq!(conv("1 Gbps", "MB/s"), "125 MB/s");
    assert_eq!(conv("1 kbps", "bit/s"), "1000 bit/s");
    assert_eq!(conv("36 kph", "m/s"), "10 m/s");
}

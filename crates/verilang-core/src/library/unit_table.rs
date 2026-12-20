//! The built-in units: spellings, kind, exact size, offset.
//!
//! This is the single source in code for units.md. Every size is an exact
//! fraction of the base unit of its kind, held as two whole numbers, so this
//! table needs no arithmetic to be read. A test in
//! `verilang-cli/tests/doc_tables` compares it with the document, working
//! each size out again from the document's own definitions.

/// An exact, non-negative fraction in lowest terms, with `den` above zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ratio {
    /// The numerator.
    pub num: u64,
    /// The denominator.
    pub den: u64,
}

impl Ratio {
    /// Zero.
    pub const ZERO: Ratio = Ratio { num: 0, den: 1 };
    /// One.
    pub const ONE: Ratio = Ratio { num: 1, den: 1 };
}

/// What a built-in unit measures. Each currency is a kind of its own and is
/// listed in [`CURRENCIES`]; a unit a program declares without a factor is a
/// kind of its own too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Length, base unit `m`.
    Length,
    /// Mass, base unit `kg`.
    Mass,
    /// Duration, base unit `s`.
    Duration,
    /// Area, base unit `m^2`.
    Area,
    /// Volume, base unit `m^3`.
    Volume,
    /// Speed, base unit `m/s`.
    Speed,
    /// Temperature, base unit `K`.
    Temperature,
    /// Temperature change, base unit `delta_K`.
    TemperatureChange,
    /// Calendar step, base unit `months`. Not a duration.
    CalendarStep,
    /// Energy, base unit `J`, which is `kg*m^2/s^2`.
    Energy,
    /// Power, base unit `W`, which is `J/s`.
    Power,
    /// Pressure, base unit `Pa`, which is `J/m^3`.
    Pressure,
    /// Data, base unit `bit`.
    Data,
    /// Data rate, base unit `bit/s`.
    DataRate,
}

/// One row of the table of kinds, units.md section 2.
#[derive(Clone, Copy, Debug)]
pub struct KindRow {
    /// The kind.
    pub kind: Kind,
    /// Its name in the Kind column: `Temperature change`.
    pub name: &'static str,
    /// How a type writes it: `TemperatureChange`, `Quantity in months`.
    pub type_name: &'static str,
    /// Its base unit, as a unit expression: `m^2`.
    pub base_unit: &'static str,
    /// The base kinds it is built from, each with its exponent. Empty for a
    /// base kind.
    pub built_from: &'static [(Kind, i8)],
}

const fn kind(
    kind: Kind,
    name: &'static str,
    type_name: &'static str,
    base_unit: &'static str,
    built_from: &'static [(Kind, i8)],
) -> KindRow {
    KindRow {
        kind,
        name,
        type_name,
        base_unit,
        built_from,
    }
}

/// The built-in kinds that have a row of their own in units.md section 2,
/// in its order.
pub static KINDS: &[KindRow] = &[
    kind(Kind::Length, "Length", "Length", "m", &[]),
    kind(Kind::Mass, "Mass", "Mass", "kg", &[]),
    kind(Kind::Duration, "Duration", "Duration", "s", &[]),
    kind(Kind::Area, "Area", "Area", "m^2", &[(Kind::Length, 2)]),
    kind(
        Kind::Volume,
        "Volume",
        "Volume",
        "m^3",
        &[(Kind::Length, 3)],
    ),
    kind(
        Kind::Speed,
        "Speed",
        "Speed",
        "m/s",
        &[(Kind::Length, 1), (Kind::Duration, -1)],
    ),
    kind(
        Kind::Energy,
        "Energy",
        "Energy",
        "J",
        &[(Kind::Mass, 1), (Kind::Length, 2), (Kind::Duration, -2)],
    ),
    kind(
        Kind::Power,
        "Power",
        "Power",
        "W",
        &[(Kind::Mass, 1), (Kind::Length, 2), (Kind::Duration, -3)],
    ),
    kind(
        Kind::Pressure,
        "Pressure",
        "Pressure",
        "Pa",
        &[(Kind::Mass, 1), (Kind::Length, -1), (Kind::Duration, -2)],
    ),
    kind(Kind::Temperature, "Temperature", "Temperature", "K", &[]),
    kind(
        Kind::TemperatureChange,
        "Temperature change",
        "TemperatureChange",
        "delta_K",
        &[],
    ),
    kind(
        Kind::CalendarStep,
        "Calendar step",
        "Quantity in months",
        "months",
        &[],
    ),
    kind(Kind::Data, "Data", "Data", "bit", &[]),
    kind(
        Kind::DataRate,
        "Data rate",
        "DataRate",
        "bit/s",
        &[(Kind::Data, 1), (Kind::Duration, -1)],
    ),
];

/// One built-in unit.
#[derive(Clone, Copy, Debug)]
pub struct Unit {
    /// Its symbol, if it has one: `km`.
    pub symbol: Option<&'static str>,
    /// Its words, each spelling written out, in the order of the document:
    /// `kilometre`, `kilometres`, `kilometer`, `kilometers`.
    pub words: &'static [&'static str],
    /// What it measures.
    pub kind: Kind,
    /// One of this unit is this many base units of its kind.
    pub factor: Ratio,
    /// For a temperature scale: a reading `x` is `x * factor + offset` in
    /// the base unit. Zero for every other unit.
    pub offset: Ratio,
}

/// A unit with no offset, one of which is `num / den` base units.
const fn u(
    symbol: Option<&'static str>,
    words: &'static [&'static str],
    kind: Kind,
    num: u64,
    den: u64,
) -> Unit {
    Unit {
        symbol,
        words,
        kind,
        factor: Ratio { num, den },
        offset: Ratio::ZERO,
    }
}

/// A temperature scale: a reading `x` is `x * factor + offset` kelvin.
const fn scale(
    symbol: &'static str,
    words: &'static [&'static str],
    factor: Ratio,
    offset: Ratio,
) -> Unit {
    Unit {
        symbol: Some(symbol),
        words,
        kind: Kind::Temperature,
        factor,
        offset,
    }
}

use Kind::{Area, CalendarStep, Duration, Length, Mass, Speed, TemperatureChange, Volume};
use Kind::{Data, DataRate, Energy, Power, Pressure};

/// Every built-in unit except the currencies, in the order of units.md
/// sections 3 to 7.
pub static UNITS: &[Unit] = &[
    // 3. Metric, length. Base `m`.
    u(
        Some("nm"),
        &["nanometre", "nanometres", "nanometer", "nanometers"],
        Length,
        1,
        1_000_000_000,
    ),
    u(
        None,
        &["micrometre", "micrometres", "micrometer", "micrometers"],
        Length,
        1,
        1_000_000,
    ),
    u(
        Some("mm"),
        &["millimetre", "millimetres", "millimeter", "millimeters"],
        Length,
        1,
        1000,
    ),
    u(
        Some("cm"),
        &["centimetre", "centimetres", "centimeter", "centimeters"],
        Length,
        1,
        100,
    ),
    u(
        Some("dm"),
        &["decimetre", "decimetres", "decimeter", "decimeters"],
        Length,
        1,
        10,
    ),
    u(
        Some("m"),
        &["metre", "metres", "meter", "meters"],
        Length,
        1,
        1,
    ),
    u(
        Some("km"),
        &["kilometre", "kilometres", "kilometer", "kilometers"],
        Length,
        1000,
        1,
    ),
    // 3. Metric, mass. Base `kg`.
    u(None, &["microgram", "micrograms"], Mass, 1, 1_000_000_000),
    u(Some("mg"), &["milligram", "milligrams"], Mass, 1, 1_000_000),
    u(Some("g"), &["gram", "grams"], Mass, 1, 1000),
    u(
        Some("kg"),
        &["kilogram", "kilograms", "kilo", "kilos"],
        Mass,
        1,
        1,
    ),
    u(Some("t"), &["tonne", "tonnes"], Mass, 1000, 1),
    // 3. Metric, volume. Base `m^3`.
    u(
        Some("mL"),
        &["millilitre", "millilitres", "milliliter", "milliliters"],
        Volume,
        1,
        1_000_000,
    ),
    u(
        Some("cL"),
        &["centilitre", "centilitres", "centiliter", "centiliters"],
        Volume,
        1,
        100_000,
    ),
    u(
        Some("dL"),
        &["decilitre", "decilitres", "deciliter", "deciliters"],
        Volume,
        1,
        10_000,
    ),
    u(
        Some("L"),
        &["litre", "litres", "liter", "liters"],
        Volume,
        1,
        1000,
    ),
    // 3. Metric, area. Base `m^2`.
    u(Some("ha"), &["hectare", "hectares"], Area, 10_000, 1),
    // 3. Metric, speed. Base `m/s`.
    u(Some("kph"), &[], Speed, 5, 18),
    // 3. Metric, energy. Base `J`.
    u(Some("J"), &["joule", "joules"], Energy, 1, 1),
    u(Some("kJ"), &["kilojoule", "kilojoules"], Energy, 1000, 1),
    u(Some("Wh"), &["watt_hour", "watt_hours"], Energy, 3600, 1),
    u(
        Some("kWh"),
        &["kilowatt_hour", "kilowatt_hours"],
        Energy,
        3_600_000,
        1,
    ),
    u(Some("cal"), &["calorie", "calories"], Energy, 523, 125),
    u(
        Some("kcal"),
        &["kilocalorie", "kilocalories"],
        Energy,
        4184,
        1,
    ),
    // 3. Metric, power. Base `W`.
    u(Some("W"), &["watt", "watts"], Power, 1, 1),
    u(Some("kW"), &["kilowatt", "kilowatts"], Power, 1000, 1),
    // 3. Metric, pressure. Base `Pa`.
    u(Some("Pa"), &["pascal", "pascals"], Pressure, 1, 1),
    u(
        Some("kPa"),
        &["kilopascal", "kilopascals"],
        Pressure,
        1000,
        1,
    ),
    u(None, &["bar", "bars"], Pressure, 100_000, 1),
    // 3. Metric, data. Base `bit`.
    u(None, &["bit", "bits"], Data, 1, 1),
    u(Some("kbit"), &["kilobit", "kilobits"], Data, 1000, 1),
    u(Some("Mbit"), &["megabit", "megabits"], Data, 1_000_000, 1),
    u(
        Some("Gbit"),
        &["gigabit", "gigabits"],
        Data,
        1_000_000_000,
        1,
    ),
    u(Some("B"), &["byte", "bytes"], Data, 8, 1),
    u(Some("kB"), &["kilobyte", "kilobytes"], Data, 8000, 1),
    u(Some("MB"), &["megabyte", "megabytes"], Data, 8_000_000, 1),
    u(
        Some("GB"),
        &["gigabyte", "gigabytes"],
        Data,
        8_000_000_000,
        1,
    ),
    u(
        Some("TB"),
        &["terabyte", "terabytes"],
        Data,
        8_000_000_000_000,
        1,
    ),
    u(Some("KiB"), &["kibibyte", "kibibytes"], Data, 8192, 1),
    u(Some("MiB"), &["mebibyte", "mebibytes"], Data, 8_388_608, 1),
    u(
        Some("GiB"),
        &["gibibyte", "gibibytes"],
        Data,
        8_589_934_592,
        1,
    ),
    u(
        Some("TiB"),
        &["tebibyte", "tebibytes"],
        Data,
        8_796_093_022_208,
        1,
    ),
    // 3. Metric, data rate. Base `bit/s`.
    u(Some("kbps"), &[], DataRate, 1000, 1),
    u(Some("Mbps"), &[], DataRate, 1_000_000, 1),
    u(Some("Gbps"), &[], DataRate, 1_000_000_000, 1),
    // 4. Time. Base `s`.
    u(
        None,
        &["nanosecond", "nanoseconds"],
        Duration,
        1,
        1_000_000_000,
    ),
    u(
        None,
        &["microsecond", "microseconds"],
        Duration,
        1,
        1_000_000,
    ),
    u(
        Some("ms"),
        &["millisecond", "milliseconds"],
        Duration,
        1,
        1000,
    ),
    u(
        Some("s"),
        &["second", "seconds", "sec", "secs"],
        Duration,
        1,
        1,
    ),
    u(Some("min"), &["minute", "minutes", "mins"], Duration, 60, 1),
    u(
        Some("h"),
        &["hour", "hours", "hr", "hrs"],
        Duration,
        3600,
        1,
    ),
    u(Some("d"), &["day", "days"], Duration, 86_400, 1),
    u(Some("wk"), &["week", "weeks"], Duration, 604_800, 1),
    // 5. Calendar steps. Base `months`.
    u(None, &["month", "months"], CalendarStep, 1, 1),
    u(None, &["year", "years"], CalendarStep, 12, 1),
    u(None, &["decade", "decades"], CalendarStep, 120, 1),
    u(None, &["century", "centuries"], CalendarStep, 1200, 1),
    // 6. Imperial and US customary, length. Base `m`.
    u(None, &["inch", "inches"], Length, 127, 5000),
    u(Some("ft"), &["foot", "feet"], Length, 381, 1250),
    u(Some("yd"), &["yard", "yards"], Length, 1143, 1250),
    u(Some("mi"), &["mile", "miles"], Length, 201_168, 125),
    u(
        Some("nmi"),
        &["nautical_mile", "nautical_miles"],
        Length,
        1852,
        1,
    ),
    // 6. Imperial and US customary, mass. Base `kg`.
    u(
        Some("oz"),
        &["ounce", "ounces"],
        Mass,
        45_359_237,
        1_600_000_000,
    ),
    u(
        Some("lb"),
        &["pound", "pounds", "lbs"],
        Mass,
        45_359_237,
        100_000_000,
    ),
    u(
        Some("st"),
        &["stone", "stones"],
        Mass,
        317_514_659,
        50_000_000,
    ),
    u(None, &["short_ton", "short_tons"], Mass, 45_359_237, 50_000),
    u(None, &["long_ton", "long_tons"], Mass, 317_514_659, 312_500),
    // 6. Imperial and US customary, area. Base `m^2`.
    u(None, &["acre", "acres"], Area, 316_160_658, 78_125),
    // 6. Volume, US. Base `m^3`.
    u(
        None,
        &["us_gallon", "us_gallons"],
        Volume,
        473_176_473,
        125_000_000_000,
    ),
    u(
        None,
        &["us_quart", "us_quarts"],
        Volume,
        473_176_473,
        500_000_000_000,
    ),
    u(
        None,
        &["us_pint", "us_pints"],
        Volume,
        473_176_473,
        1_000_000_000_000,
    ),
    u(
        None,
        &["us_cup", "us_cups"],
        Volume,
        473_176_473,
        2_000_000_000_000,
    ),
    u(
        None,
        &["us_fluid_ounce", "us_fluid_ounces"],
        Volume,
        473_176_473,
        16_000_000_000_000,
    ),
    u(
        None,
        &["us_tablespoon", "us_tablespoons"],
        Volume,
        473_176_473,
        32_000_000_000_000,
    ),
    u(
        None,
        &["us_teaspoon", "us_teaspoons"],
        Volume,
        157_725_491,
        32_000_000_000_000,
    ),
    // 6. Volume, imperial. Base `m^3`.
    u(
        None,
        &["imperial_gallon", "imperial_gallons"],
        Volume,
        454_609,
        100_000_000,
    ),
    u(
        None,
        &["imperial_quart", "imperial_quarts"],
        Volume,
        454_609,
        400_000_000,
    ),
    u(
        None,
        &["imperial_pint", "imperial_pints"],
        Volume,
        454_609,
        800_000_000,
    ),
    u(
        None,
        &["imperial_fluid_ounce", "imperial_fluid_ounces"],
        Volume,
        454_609,
        16_000_000_000,
    ),
    // 6. Speed. Base `m/s`.
    u(Some("mph"), &[], Speed, 1397, 3125),
    u(Some("kn"), &["knot", "knots"], Speed, 463, 900),
    // 6. Pressure. Base `Pa`.
    u(Some("psi"), &[], Pressure, 8_896_443_230_521, 1_290_320_000),
    // 7. Temperature. Base `K`.
    scale("K", &["kelvin"], Ratio::ONE, Ratio::ZERO),
    scale(
        "degC",
        &["celsius"],
        Ratio::ONE,
        Ratio { num: 5463, den: 20 },
    ),
    scale(
        "degF",
        &["fahrenheit"],
        Ratio { num: 5, den: 9 },
        Ratio {
            num: 45_967,
            den: 180,
        },
    ),
    // 7. Temperature change. Base `delta_K`.
    u(Some("delta_K"), &[], TemperatureChange, 1, 1),
    u(Some("delta_degC"), &[], TemperatureChange, 1, 1),
    u(Some("delta_degF"), &[], TemperatureChange, 5, 9),
];

/// The built-in currency codes, in the order of units.md section 7.
pub static CURRENCIES: &[&str] = &[
    "USD", "EUR", "GBP", "JPY", "CHF", "CAD", "AUD", "NZD", "SEK", "NOK", "DKK", "ISK", "PLN",
    "CZK", "HUF", "RON", "TRY", "CNY", "HKD", "SGD", "KRW", "INR", "IDR", "THB", "MXN", "BRL",
    "ZAR", "ILS", "AED", "SAR",
];

/// Spellings that are not units and are rejected as `unknown_unit` with a
/// hint of their own.
#[derive(Clone, Copy, Debug)]
pub struct Rejected {
    /// The spellings, as units.md section 8 lists them.
    pub spellings: &'static [&'static str],
    /// The hint.
    pub hint: &'static str,
}

/// The `unknown_unit` rows of units.md section 8, in its order.
pub static REJECTED: &[Rejected] = &[
    Rejected {
        spellings: &["gallon", "gallons"],
        hint: "say which: us_gallon or imperial_gallon",
    },
    Rejected {
        spellings: &["quart", "quarts"],
        hint: "say which: us_quart or imperial_quart",
    },
    Rejected {
        spellings: &["pint", "pints"],
        hint: "say which: us_pint or imperial_pint",
    },
    Rejected {
        spellings: &["fluid_ounce", "fluid_ounces"],
        hint: "say which: us_fluid_ounce or imperial_fluid_ounce",
    },
    Rejected {
        spellings: &["cup", "cups"],
        hint: "use us_cup",
    },
    Rejected {
        spellings: &["tablespoon", "tablespoons"],
        hint: "use us_tablespoon",
    },
    Rejected {
        spellings: &["teaspoon", "teaspoons"],
        hint: "use us_teaspoon",
    },
    Rejected {
        spellings: &["ton", "tons"],
        hint: "say which: tonne (1000 kg), short_ton or long_ton",
    },
    Rejected {
        spellings: &["l"],
        hint: "use L for litre",
    },
    Rejected {
        spellings: &["kmh"],
        hint: "use km/h",
    },
    Rejected {
        spellings: &["mpg"],
        hint: "say which: mi/us_gallon or mi/imperial_gallon",
    },
    Rejected {
        spellings: &["tsp"],
        hint: "use us_teaspoon",
    },
    Rejected {
        spellings: &["tbsp"],
        hint: "use us_tablespoon",
    },
    Rejected {
        spellings: &["gal"],
        hint: "say which: us_gallon or imperial_gallon",
    },
    Rejected {
        spellings: &["floz"],
        hint: "say which: us_fluid_ounce or imperial_fluid_ounce",
    },
    Rejected {
        spellings: &["yr", "yrs"],
        hint: "use year",
    },
    Rejected {
        spellings: &["sqft"],
        hint: "use ft^2",
    },
    Rejected {
        spellings: &["sqm"],
        hint: "use m^2",
    },
    Rejected {
        spellings: &["cc"],
        hint: "use cm^3",
    },
    Rejected {
        spellings: &["pct", "percent"],
        hint: "write 5%",
    },
    Rejected {
        spellings: &["dollar", "dollars", "buck", "bucks"],
        hint: "use USD",
    },
    Rejected {
        spellings: &["euro", "euros"],
        hint: "use EUR",
    },
    Rejected {
        spellings: &["cent", "cents"],
        hint: "write 0.05 USD",
    },
    Rejected {
        spellings: &["C"],
        hint: "use degC",
    },
    Rejected {
        spellings: &["F"],
        hint: "use degF",
    },
];

/// The built-in unit with this spelling, a symbol or a word. Spellings are
/// case-sensitive. Currencies are not looked up here.
pub fn unit(spelling: &str) -> Option<&'static Unit> {
    UNITS
        .iter()
        .find(|u| u.symbol == Some(spelling) || u.words.contains(&spelling))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gcd(a: u64, b: u64) -> u64 {
        if b == 0 { a } else { gcd(b, a % b) }
    }

    fn spellings(u: &Unit) -> impl Iterator<Item = &'static str> + '_ {
        u.symbol.into_iter().chain(u.words.iter().copied())
    }

    /// Every spelling of the table: units, currencies and rejected names.
    fn all_spellings() -> Vec<&'static str> {
        let mut out: Vec<&'static str> = UNITS.iter().flat_map(spellings).collect();
        out.extend(CURRENCIES.iter().copied());
        out.extend(REJECTED.iter().flat_map(|r| r.spellings.iter().copied()));
        out
    }

    #[test]
    fn every_ratio_is_in_lowest_terms_and_every_factor_is_positive() {
        for u in UNITS {
            for (what, r) in [("factor", u.factor), ("offset", u.offset)] {
                assert!(r.den > 0, "{u:?}: {what} has a zero denominator");
                assert_eq!(gcd(r.num, r.den), 1, "{u:?}: {what} is not in lowest terms");
            }
            assert!(u.factor.num > 0, "{u:?}: the factor is zero");
        }
    }

    #[test]
    fn only_the_two_temperature_scales_have_an_offset() {
        for u in UNITS {
            let scale = matches!(u.symbol, Some("degC" | "degF"));
            assert_eq!(
                u.offset != Ratio::ZERO,
                scale,
                "{u:?}: an offset belongs to degC and degF only"
            );
        }
    }

    #[test]
    fn no_spelling_occurs_twice() {
        let all = all_spellings();
        for (i, s) in all.iter().enumerate() {
            assert!(!all[..i].contains(s), "the spelling {s:?} occurs twice");
        }
    }

    #[test]
    fn no_spelling_is_a_reserved_word() {
        for s in all_spellings() {
            assert_eq!(
                crate::syntax::word_class(s),
                None,
                "the spelling {s:?} is a reserved word"
            );
        }
    }

    #[test]
    fn unit_finds_every_spelling_and_the_right_row() {
        for u in UNITS {
            for s in spellings(u) {
                let found = unit(s).unwrap_or_else(|| panic!("unit({s:?}) finds nothing"));
                assert!(std::ptr::eq(found, u), "unit({s:?}) finds {found:?}");
            }
        }
        for s in CURRENCIES {
            assert!(unit(s).is_none(), "unit({s:?}) finds a currency");
        }
        for r in REJECTED {
            for s in r.spellings {
                assert!(unit(s).is_none(), "unit({s:?}) finds a rejected name");
            }
        }
        assert!(unit("Km").is_none(), "spellings are case-sensitive");
    }

    #[test]
    fn each_kind_with_a_single_base_unit_has_exactly_one_row_for_it() {
        let single = [
            Kind::Length,
            Kind::Mass,
            Kind::Duration,
            Kind::Temperature,
            Kind::TemperatureChange,
            Kind::CalendarStep,
            Kind::Data,
        ];
        for kind in single {
            let row = KINDS
                .iter()
                .find(|k| k.kind == kind)
                .unwrap_or_else(|| panic!("no row of KINDS for {kind:?}"));
            let base: Vec<&Unit> = UNITS
                .iter()
                .filter(|u| {
                    u.kind == kind
                        && u.factor == Ratio::ONE
                        && u.offset == Ratio::ZERO
                        && spellings(u).any(|s| s == row.base_unit)
                })
                .collect();
            assert_eq!(base.len(), 1, "{kind:?}: base unit rows {base:?}");
        }
        for k in KINDS {
            if k.built_from.is_empty() {
                assert!(single.contains(&k.kind), "{:?} is a base kind", k.kind);
            } else {
                assert!(!single.contains(&k.kind), "{:?} is built", k.kind);
            }
        }
    }
}

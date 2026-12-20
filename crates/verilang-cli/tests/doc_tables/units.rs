//! The unit tables of `verilang_core::library` compared with units.md:
//! kinds (section 2), units (sections 3 to 7), currencies (section 7) and
//! rejected names (section 8). Every factor and offset is worked out again
//! from the document's own chain of definitions, with exact fractions.

use std::collections::BTreeMap;

use super::markdown::{code_spans, document, fenced_blocks, section, table, tables};
use verilang_core::library::{CURRENCIES, KINDS, Kind, REJECTED, Ratio, UNITS};

fn units_md() -> String {
    document("units.md")
}

// ---------------------------------------------------------------------------
// Exceptions. Each is a place where the document's text is not read by the
// general rule; every one is listed here with the reason.

/// Rows of the kinds table in section 2 that stand for a family of kinds,
/// one per currency or per declared unit, and so have no row in `KINDS`.
const FAMILY_KINDS: &[&str] = &["Money", "Declared unit"];

/// Headings in sections 3 to 7 whose text is not a kind name of section 2,
/// with the kind their unit tables measure.
const HEADING_KINDS: &[(&str, &str)] = &[
    ("4. Time", "Duration"),
    ("5. Calendar steps", "Calendar step"),
    ("Volume, US", "Volume"),
    ("Volume, imperial", "Volume"),
];

/// Built-from cells of section 2 that mark a base kind without the words
/// "A base kind": the calendar step is a base kind that says why it is not
/// a duration instead.
const BASE_KIND_CELLS: &[&str] = &["Not a duration; see section 5"];

/// Tables in sections 3 to 7 that are not unit tables, by header. None.
const OTHER_TABLES: &[&[&str]] = &[];

/// Words of a section 8 hint that the rule of `hint_units` takes for a unit
/// name but are not one. None.
const HINT_NON_UNITS: &[&str] = &[];

// ---------------------------------------------------------------------------
// Cells.

/// The code spans of a cell that holds nothing but code spans separated by
/// `, `. Any other text in the cell is a failure.
fn span_list(cell: &str, at: &str) -> Vec<String> {
    let spans = code_spans(cell);
    let rebuilt: Vec<String> = spans.iter().map(|s| format!("`{s}`")).collect();
    assert_eq!(
        rebuilt.join(", "),
        cell,
        "{at}: the cell {cell:?} is not a list of code spans"
    );
    spans
}

/// The one code span of a cell that holds exactly one.
fn one_span(cell: &str, at: &str) -> String {
    let spans = span_list(cell, at);
    assert_eq!(spans.len(), 1, "{at}: expected one code span in {cell:?}");
    spans[0].clone()
}

/// A Words cell with `(s)` written out: `metre(s)` is `metre`, `metres`.
fn words(cell: &str, at: &str) -> Vec<String> {
    let mut out = Vec::new();
    for span in span_list(cell, at) {
        if let Some(stem) = span.strip_suffix("(s)") {
            out.push(stem.to_string());
            out.push(format!("{stem}s"));
        } else {
            out.push(span);
        }
    }
    for w in &out {
        assert!(
            !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "{at}: {w:?} is not a spelling"
        );
    }
    out
}

// ---------------------------------------------------------------------------
// Section 2: kinds.

#[derive(Debug)]
struct DocKind {
    name: String,
    type_name: String,
    base_unit: String,
    /// Type names with their exponent.
    built_from: Vec<(String, i8)>,
}

fn doc_kinds(doc: &str) -> Vec<DocKind> {
    let t = table(
        &section(doc, "2. Kinds"),
        &["Kind", "Type", "Base unit", "Built from"],
    );
    let mut out = Vec::new();
    for row in &t.rows {
        let name = row[0].clone();
        if FAMILY_KINDS.contains(&name.as_str()) {
            continue;
        }
        let at = format!("units.md section 2, row {name:?}");
        let built = &row[3];
        let built_from = if built.is_empty()
            || built.starts_with("A base kind;")
            || BASE_KIND_CELLS.contains(&built.as_str())
        {
            Vec::new()
        } else {
            built_from_cell(built, &at)
        };
        out.push(DocKind {
            type_name: one_span(&row[1], &at),
            base_unit: one_span(&row[2], &at),
            name,
            built_from,
        });
    }
    out
}

/// A Built from cell that names kinds: factors joined by ` times `, each a
/// type name with ` squared` or ` cubed` after it or nothing, and after the
/// first ` per ` every factor divides: `Mass` per `Length` times `Duration`
/// squared is kg/(m*s^2).
fn built_from_cell(cell: &str, at: &str) -> Vec<(String, i8)> {
    let (above, below) = match cell.split_once(" per ") {
        Some((a, b)) => (a, Some(b)),
        None => (cell, None),
    };
    let mut out = Vec::new();
    for (side, sign) in [(Some(above), 1i8), (below, -1i8)] {
        for factor in side.into_iter().flat_map(|s| s.split(" times ")) {
            let (name, power) = if let Some(x) = factor.strip_suffix(" squared") {
                (x, 2)
            } else if let Some(x) = factor.strip_suffix(" cubed") {
                (x, 3)
            } else {
                (factor, 1)
            };
            out.push((one_span(name, at), sign * power));
        }
    }
    out
}

/// The name in `KINDS` of a kind of the code.
fn kind_name(kind: Kind) -> &'static str {
    KINDS
        .iter()
        .find(|k| k.kind == kind)
        .unwrap_or_else(|| panic!("{kind:?} has no row in KINDS"))
        .name
}

/// The type name in `KINDS` of a kind of the code.
fn kind_type_name(kind: Kind) -> &'static str {
    KINDS
        .iter()
        .find(|k| k.kind == kind)
        .unwrap_or_else(|| panic!("{kind:?} has no row in KINDS"))
        .type_name
}

#[test]
fn kinds_match_section_2() {
    let doc = doc_kinds(&units_md());
    let n = doc.len().max(KINDS.len());
    for i in 0..n {
        let (d, k) = match (doc.get(i), KINDS.get(i)) {
            (Some(d), Some(k)) => (d, k),
            (Some(d), None) => panic!("units.md section 2, row {:?}: missing from KINDS", d.name),
            (None, Some(k)) => panic!("KINDS[{i}] {:?}: not in units.md section 2", k.name),
            (None, None) => unreachable!(),
        };
        let at = format!("units.md section 2, row {:?}, against KINDS[{i}]", d.name);
        assert_eq!(k.name, d.name, "{at}: name");
        assert_eq!(k.type_name, d.type_name, "{at}: type name");
        assert_eq!(k.base_unit, d.base_unit, "{at}: base unit");
        let code: Vec<(String, i8)> = k
            .built_from
            .iter()
            .map(|(kind, e)| (kind_type_name(*kind).to_string(), *e))
            .collect();
        assert_eq!(code, d.built_from, "{at}: built from");
    }
}

// ---------------------------------------------------------------------------
// Sections 3 to 7: units.

#[derive(Debug)]
struct DocUnit {
    /// Where it is, for messages: the heading and the first spelling.
    at: String,
    kind: String,
    symbol: Option<String>,
    words: Vec<String>,
    exactly: String,
}

impl DocUnit {
    fn spellings(&self) -> impl Iterator<Item = &str> {
        self.symbol
            .iter()
            .chain(self.words.iter())
            .map(String::as_str)
    }
}

/// The heading of each part of sections 3 to 7, with its body up to the
/// next heading.
fn parts_3_to_7(doc: &str) -> Vec<(String, String)> {
    let mut parts: Vec<(String, String)> = Vec::new();
    let mut numbers: Vec<u32> = Vec::new();
    let mut in_scope = false;
    let mut fenced = false;
    for line in doc.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        let level = line.chars().take_while(|c| *c == '#').count();
        if !fenced && level > 0 && line[level..].starts_with(' ') {
            let text = line[level..].trim().to_string();
            if level <= 2 {
                let number: Option<u32> = text
                    .split_once(". ")
                    .and_then(|(n, _)| n.parse().ok())
                    .filter(|_| level == 2);
                in_scope = number.is_some_and(|n| (3..=7).contains(&n));
                if in_scope {
                    numbers.extend(number);
                }
            }
            if in_scope {
                parts.push((text, String::new()));
            }
            continue;
        }
        if in_scope && let Some((_, body)) = parts.last_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    assert_eq!(
        numbers,
        [3, 4, 5, 6, 7],
        "units.md: expected sections 3 to 7 once each"
    );
    parts
}

fn doc_units(doc: &str) -> Vec<DocUnit> {
    let kinds = doc_kinds(doc);
    let mut out = Vec::new();
    for (heading, body) in parts_3_to_7(doc) {
        for t in tables(&body) {
            let header: Vec<&str> = t.header.iter().map(String::as_str).collect();
            let shape = match header.as_slice() {
                ["Symbol", "Words", "Exactly"] => (true, true),
                ["Words", "Exactly"] => (false, true),
                ["Symbol", "Exactly"] => (true, false),
                other => {
                    assert!(
                        OTHER_TABLES.contains(&other),
                        "units.md {heading:?}: a table with the header {other:?}"
                    );
                    continue;
                }
            };
            let kind = match kinds.iter().find(|k| k.name == heading) {
                Some(k) => k.name.clone(),
                None => HEADING_KINDS
                    .iter()
                    .find(|(h, _)| *h == heading)
                    .unwrap_or_else(|| {
                        panic!("units.md {heading:?}: a unit table under a heading with no kind")
                    })
                    .1
                    .to_string(),
            };
            assert!(
                kinds.iter().any(|k| k.name == kind),
                "units.md {heading:?}: {kind:?} is not a kind of section 2"
            );
            for (r, row) in t.rows.iter().enumerate() {
                let at = format!("units.md {heading:?}, row {}", r + 1);
                let symbol = if shape.0 && !row[0].is_empty() {
                    Some(one_span(&row[0], &at))
                } else {
                    None
                };
                let words = if shape.1 {
                    let cell = &row[usize::from(shape.0)];
                    if cell.is_empty() {
                        Vec::new()
                    } else {
                        words(cell, &at)
                    }
                } else {
                    Vec::new()
                };
                let exactly = row[row.len() - 1].clone();
                assert!(
                    !exactly.contains('`'),
                    "{at}: the Exactly cell {exactly:?} has markup"
                );
                let first = symbol.clone().or_else(|| words.first().cloned());
                let first = first.unwrap_or_else(|| panic!("{at}: a row with no spelling"));
                out.push(DocUnit {
                    at: format!("units.md {heading:?}, row {} ({first})", r + 1),
                    kind: kind.clone(),
                    symbol,
                    words,
                    exactly,
                });
            }
        }
    }
    out
}

#[test]
fn units_match_sections_3_to_7() {
    let doc = doc_units(&units_md());
    let n = doc.len().max(UNITS.len());
    for i in 0..n {
        let (d, u) = match (doc.get(i), UNITS.get(i)) {
            (Some(d), Some(u)) => (d, u),
            (Some(d), None) => panic!("{}: missing from UNITS (index {i})", d.at),
            (None, Some(u)) => panic!("UNITS[{i}] {u:?}: not in units.md"),
            (None, None) => unreachable!(),
        };
        let at = format!("{}, against UNITS[{i}]", d.at);
        assert_eq!(u.symbol, d.symbol.as_deref(), "{at}: symbol");
        let code_words: Vec<&str> = u.words.to_vec();
        assert_eq!(code_words, d.words, "{at}: words");
        assert_eq!(kind_name(u.kind), d.kind, "{at}: kind");
    }
}

// ---------------------------------------------------------------------------
// Exact fractions.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Frac {
    num: u128,
    den: u128,
}

fn gcd(a: u128, b: u128) -> u128 {
    if b == 0 { a } else { gcd(b, a % b) }
}

impl Frac {
    fn new(num: u128, den: u128) -> Frac {
        assert!(den != 0, "a fraction with a zero denominator");
        let g = gcd(num, den);
        Frac {
            num: num / g,
            den: den / g,
        }
    }
    fn int(n: u128) -> Frac {
        Frac::new(n, 1)
    }
    fn mul(self, o: Frac) -> Frac {
        let num = self.num.checked_mul(o.num);
        let den = self.den.checked_mul(o.den);
        match (num, den) {
            (Some(n), Some(d)) => Frac::new(n, d),
            _ => panic!("overflow multiplying {self:?} by {o:?}"),
        }
    }
    fn recip(self) -> Frac {
        assert!(self.num != 0, "division by zero");
        Frac::new(self.den, self.num)
    }
    fn div(self, o: Frac) -> Frac {
        self.mul(o.recip())
    }
    fn add(self, o: Frac) -> Frac {
        let num = self
            .num
            .checked_mul(o.den)
            .zip(o.num.checked_mul(self.den))
            .and_then(|(a, b)| a.checked_add(b));
        let den = self.den.checked_mul(o.den);
        match (num, den) {
            (Some(n), Some(d)) => Frac::new(n, d),
            _ => panic!("overflow adding {self:?} and {o:?}"),
        }
    }
    fn sub(self, o: Frac, at: &str) -> Frac {
        let a = self.num.checked_mul(o.den);
        let b = o.num.checked_mul(self.den);
        let den = self.den.checked_mul(o.den);
        match (a, b, den) {
            (Some(a), Some(b), Some(d)) if a >= b => Frac::new(a - b, d),
            (Some(_), Some(_), Some(_)) => panic!("{at}: an offset below zero"),
            _ => panic!("overflow subtracting {o:?} from {self:?}"),
        }
    }
    fn pow(self, e: i32) -> Frac {
        let mut out = Frac::int(1);
        for _ in 0..e.unsigned_abs() {
            out = out.mul(self);
        }
        if e < 0 { out.recip() } else { out }
    }
    fn of(r: Ratio) -> Frac {
        Frac {
            num: u128::from(r.num),
            den: u128::from(r.den),
        }
    }
}

/// Digits, with groups of three separated by single spaces (`86 400`), or
/// with one decimal point (`0.0254`).
fn decimal(text: &str, at: &str) -> Frac {
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let parse = |s: &str| -> u128 {
        s.parse()
            .unwrap_or_else(|_| panic!("{at}: cannot read the number {text:?}"))
    };
    let groups: Vec<&str> = text.split(' ').collect();
    if groups.len() > 1 {
        let ok = (1..=3).contains(&groups[0].len())
            && groups.iter().all(|g| digits(g))
            && groups[1..].iter().all(|g| g.len() == 3);
        assert!(ok, "{at}: cannot read the number {text:?}");
        return Frac::int(parse(&groups.concat()));
    }
    match text.split_once('.') {
        Some((whole, frac)) => {
            assert!(
                digits(whole) && digits(frac),
                "{at}: cannot read the number {text:?}"
            );
            let scale = 10u128.pow(
                u32::try_from(frac.len())
                    .unwrap_or_else(|_| panic!("{at}: too many decimals in {text:?}")),
            );
            Frac::new(parse(&format!("{whole}{frac}")), scale)
        }
        None => {
            assert!(digits(text), "{at}: cannot read the number {text:?}");
            Frac::int(parse(text))
        }
    }
}

/// A decimal, or a fraction of two decimals: `1/1 000 000 000`, `5/9`.
fn number(text: &str, at: &str) -> Frac {
    match text.split_once('/') {
        Some((a, b)) => decimal(a, at).div(decimal(b, at)),
        None => decimal(text, at),
    }
}

/// A unit expression as atoms with exponents: `mi/h` is `mi` 1, `h` -1.
fn unit_expr(text: &str, at: &str) -> Vec<(String, i32)> {
    let mut out = Vec::new();
    let mut sign = 1;
    let mut rest = text;
    loop {
        let end = rest.find(['*', '/']).unwrap_or(rest.len());
        let atom = &rest[..end];
        let (name, exp) = match atom.split_once('^') {
            Some((n, e)) => (
                n,
                e.parse::<i32>()
                    .unwrap_or_else(|_| panic!("{at}: cannot read the exponent in {text:?}")),
            ),
            None => (atom, 1),
        };
        assert!(
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "{at}: cannot read the unit expression {text:?}"
        );
        out.push((name.to_string(), sign * exp));
        if end == rest.len() {
            return out;
        }
        sign = if rest[end..].starts_with('/') { -1 } else { 1 };
        rest = &rest[end + 1..];
    }
}

/// The forms an Exactly cell takes.
#[derive(Debug)]
enum Exactly {
    /// `base`: the base unit of its kind.
    Base,
    /// `n unit_expr`, one or more forms that must agree (`X, which is Y`).
    Linear(Vec<(Frac, Vec<(String, i32)>)>),
    /// `U minus n`: a reading in this unit is a reading in `U` minus `n`.
    Minus(String, Frac),
    /// `U times a, plus b`: a reading in this unit is a reading in `U`
    /// times `a`, plus `b`.
    TimesPlus(String, Frac, Frac),
}

fn unit_name(text: &str, at: &str) -> String {
    let e = unit_expr(text, at);
    assert!(
        e.len() == 1 && e[0].1 == 1,
        "{at}: expected one unit, found {text:?}"
    );
    e[0].0.clone()
}

fn exactly(cell: &str, at: &str) -> Exactly {
    if cell == "base" {
        return Exactly::Base;
    }
    if let Some((u, rest)) = cell.split_once(" times ") {
        let (a, b) = rest
            .split_once(", plus ")
            .unwrap_or_else(|| panic!("{at}: cannot read {cell:?}"));
        return Exactly::TimesPlus(unit_name(u, at), number(a, at), number(b, at));
    }
    if let Some((u, n)) = cell.split_once(" minus ") {
        return Exactly::Minus(unit_name(u, at), number(n, at));
    }
    let forms = cell
        .split(", which is ")
        .map(|side| {
            let (n, u) = side
                .rsplit_once(' ')
                .unwrap_or_else(|| panic!("{at}: cannot read {cell:?}"));
            (number(n, at), unit_expr(u, at))
        })
        .collect();
    Exactly::Linear(forms)
}

// ---------------------------------------------------------------------------
// Resolving every unit to the base unit of its kind.

/// A unit worked out in base units: a reading `x` is `x * factor + offset`
/// base units, of the dimension `dims` (base kind name to exponent).
#[derive(Clone, Debug, PartialEq)]
struct Resolved {
    factor: Frac,
    offset: Frac,
    dims: BTreeMap<String, i32>,
}

struct Resolver<'a> {
    units: &'a [DocUnit],
    by_spelling: BTreeMap<&'a str, usize>,
    done: Vec<Option<Resolved>>,
    busy: Vec<bool>,
}

impl<'a> Resolver<'a> {
    fn new(units: &'a [DocUnit]) -> Self {
        let mut by_spelling = BTreeMap::new();
        for (i, u) in units.iter().enumerate() {
            for s in u.spellings() {
                if let Some(j) = by_spelling.insert(s, i) {
                    panic!("{} and {}: both spell {s:?}", units[j].at, u.at);
                }
            }
        }
        Resolver {
            units,
            by_spelling,
            done: vec![None; units.len()],
            busy: vec![false; units.len()],
        }
    }

    fn atom(&mut self, name: &str, at: &str) -> Resolved {
        let i = *self
            .by_spelling
            .get(name)
            .unwrap_or_else(|| panic!("{at}: {name:?} is not a unit of the document"));
        self.row(i)
    }

    /// `n` times the product of the atoms. No atom may have an offset.
    fn expr(&mut self, n: Frac, atoms: &[(String, i32)], at: &str) -> Resolved {
        let mut factor = n;
        let mut dims: BTreeMap<String, i32> = BTreeMap::new();
        for (name, exp) in atoms {
            let r = self.atom(name, at);
            assert_eq!(
                r.offset,
                Frac::int(0),
                "{at}: {name:?} has an offset and cannot be used in a unit expression"
            );
            factor = factor.mul(r.factor.pow(*exp));
            for (k, e) in r.dims {
                *dims.entry(k).or_insert(0) += e * exp;
            }
        }
        dims.retain(|_, e| *e != 0);
        Resolved {
            factor,
            offset: Frac::int(0),
            dims,
        }
    }

    fn row(&mut self, i: usize) -> Resolved {
        if let Some(r) = &self.done[i] {
            return r.clone();
        }
        let unit = &self.units[i];
        let at = unit.at.clone();
        assert!(!self.busy[i], "{at}: its definition goes round in a circle");
        self.busy[i] = true;
        let r = match exactly(&unit.exactly, &at) {
            Exactly::Base => Resolved {
                factor: Frac::int(1),
                offset: Frac::int(0),
                dims: BTreeMap::from([(unit.kind.clone(), 1)]),
            },
            Exactly::Linear(forms) => {
                let mut sides = forms.iter().map(|(n, e)| self.expr(*n, e, &at));
                let first = sides
                    .next()
                    .unwrap_or_else(|| panic!("{at}: an empty Exactly cell"));
                for other in sides {
                    assert_eq!(other, first, "{at}: the two sides of \"which is\" differ");
                }
                first
            }
            Exactly::Minus(name, n) => {
                // this = ref - n, so ref = this + n.
                let r = self.atom(&name, &at);
                Resolved {
                    factor: r.factor,
                    offset: r.factor.mul(n).add(r.offset),
                    dims: r.dims,
                }
            }
            Exactly::TimesPlus(name, a, b) => {
                // this = ref * a + b, so ref = (this - b) / a.
                let r = self.atom(&name, &at);
                Resolved {
                    factor: r.factor.div(a),
                    offset: r.offset.sub(r.factor.mul(b).div(a), &at),
                    dims: r.dims,
                }
            }
        };
        self.busy[i] = false;
        self.done[i] = Some(r.clone());
        r
    }
}

#[test]
fn factors_and_offsets_follow_the_documents_definitions() {
    let text = units_md();
    let kinds = doc_kinds(&text);
    let units = doc_units(&text);
    let mut resolver = Resolver::new(&units);

    // Each kind's base unit, worked out; it must have the dimension its
    // Built from cell states and be one base unit of itself.
    let mut base: BTreeMap<String, Resolved> = BTreeMap::new();
    for k in &kinds {
        let at = format!("units.md section 2, row {:?}", k.name);
        let r = resolver.expr(Frac::int(1), &unit_expr(&k.base_unit, &at), &at);
        let expected: BTreeMap<String, i32> = if k.built_from.is_empty() {
            BTreeMap::from([(k.name.clone(), 1)])
        } else {
            k.built_from
                .iter()
                .map(|(type_name, e)| {
                    let kind = kinds
                        .iter()
                        .find(|x| &x.type_name == type_name)
                        .unwrap_or_else(|| {
                            panic!("{at}: {type_name:?} is not a type of section 2")
                        });
                    (kind.name.clone(), i32::from(*e))
                })
                .collect()
        };
        assert_eq!(
            r.dims, expected,
            "{at}: the base unit does not match Built from"
        );
        assert_eq!(
            r.factor,
            Frac::int(1),
            "{at}: the base unit is not one base unit"
        );
        base.insert(k.name.clone(), r);
    }

    assert_eq!(
        units.len(),
        UNITS.len(),
        "units.md has {} units, UNITS {}",
        units.len(),
        UNITS.len()
    );
    for (i, (d, u)) in units.iter().zip(UNITS).enumerate() {
        let at = format!("{}, against UNITS[{i}]", d.at);
        let r = resolver.row(i);
        let b = &base[&d.kind];
        assert_eq!(r.dims, b.dims, "{at}: not of the kind {:?}", d.kind);
        if matches!(exactly(&d.exactly, &at), Exactly::Base) {
            assert!(
                d.spellings()
                    .any(|s| { kinds.iter().any(|k| k.name == d.kind && k.base_unit == s) }),
                "{at}: marked base, but it is not the base unit of {:?}",
                d.kind
            );
        }
        let factor = r.factor.div(b.factor);
        assert_eq!(
            Frac::of(u.factor),
            factor,
            "{at}: factor, the document gives {}/{}",
            factor.num,
            factor.den
        );
        assert_eq!(
            Frac::of(u.offset),
            r.offset,
            "{at}: offset, the document gives {}/{}",
            r.offset.num,
            r.offset.den
        );
    }
}

#[test]
fn the_reader_of_exactly_cells_reads_what_it_should() {
    let at = "self-test";
    assert_eq!(number("1/1 000 000 000", at), Frac::new(1, 1_000_000_000));
    assert_eq!(number("0.0254", at), Frac::new(127, 5000));
    assert_eq!(number("5/9", at), Frac::new(5, 9));
    assert_eq!(number("86 400", at), Frac::int(86_400));
    assert_eq!(
        unit_expr("kg*m/s^2", at),
        [("kg".into(), 1), ("m".into(), 1), ("s".into(), -2)]
    );
    assert!(matches!(exactly("12 inches", at), Exactly::Linear(f) if f.len() == 1));
    assert!(
        matches!(exactly("1760 yd, which is 1609.344 m", at), Exactly::Linear(f) if f.len() == 2)
    );
    assert!(matches!(exactly("K minus 273.15", at), Exactly::Minus(..)));
    assert!(matches!(
        exactly("degC times 9/5, plus 32", at),
        Exactly::TimesPlus(..)
    ));
}

#[test]
#[should_panic(expected = "cannot read the number")]
fn a_badly_grouped_number_is_a_failure() {
    number("1 0000", "self-test");
}

#[test]
#[should_panic(expected = "cannot read")]
fn an_unknown_cell_is_a_failure() {
    exactly("about 3 m", "self-test");
}

// ---------------------------------------------------------------------------
// Section 7: currencies.

/// An English number word up to ninety-nine: `Thirty`, `thirty-two`.
fn number_word(word: &str) -> Option<usize> {
    const ONES: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let word = word.to_ascii_lowercase();
    let (tens, ones) = match word.split_once('-') {
        Some((t, o)) => (t.to_string(), Some(o.to_string())),
        None => (word.clone(), None),
    };
    if let Some(n) = ONES.iter().position(|w| *w == word) {
        return Some(n);
    }
    let t = TENS.iter().position(|w| *w == tens)?;
    let o = match ones {
        Some(o) => ONES[1..10].iter().position(|w| *w == o)? + 1,
        None => 0,
    };
    Some(20 + 10 * t + o)
}

#[test]
fn currencies_match_section_7() {
    let doc = units_md();
    let part = section(&section(&doc, "7. Temperature and currency"), "Currency");
    let blocks = fenced_blocks(&part);
    assert_eq!(
        blocks.len(),
        1,
        "units.md Currency: expected one fenced block"
    );
    let codes: Vec<&str> = blocks[0].split_whitespace().collect();
    for c in &codes {
        assert!(
            c.len() == 3 && c.chars().all(|ch| ch.is_ascii_uppercase()),
            "units.md Currency: {c:?} is not a three-letter code"
        );
    }
    let n = codes.len().max(CURRENCIES.len());
    for i in 0..n {
        assert_eq!(
            CURRENCIES.get(i),
            codes.get(i),
            "units.md Currency, code {} against CURRENCIES[{i}]",
            i + 1
        );
    }
    let lines: Vec<&str> = part.lines().collect();
    let fence = lines
        .iter()
        .position(|l| l.trim_start().starts_with("```"))
        .unwrap_or_else(|| panic!("units.md Currency: no fenced block"));
    let sentence = lines[..fence]
        .iter()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_else(|| panic!("units.md Currency: no sentence above the codes"));
    assert!(
        sentence.ends_with(" currencies are built in:"),
        "units.md Currency: the sentence above the codes is {sentence:?}"
    );
    let word = sentence.split(' ').next().unwrap_or_default();
    let count = number_word(word)
        .unwrap_or_else(|| panic!("units.md Currency: {word:?} is not a number word"));
    assert_eq!(
        count,
        codes.len(),
        "units.md Currency: {word:?} codes are said"
    );
    assert_eq!(count, CURRENCIES.len(), "CURRENCIES has the wrong count");
}

// ---------------------------------------------------------------------------
// Section 8: rejected names.

fn doc_rejected(doc: &str) -> Vec<(Vec<String>, String)> {
    let t = table(
        &section(doc, "8. Names that are rejected with a hint"),
        &["Written", "Error", "Hint"],
    );
    let mut out = Vec::new();
    for (r, row) in t.rows.iter().enumerate() {
        let at = format!("units.md section 8, row {} ({})", r + 1, row[0]);
        match one_span(&row[1], &at).as_str() {
            "unknown_unit" => out.push((span_list(&row[0], &at), one_span(&row[2], &at))),
            // A slip is not a unit name; its row belongs to the slips table.
            "slip" => {}
            other => panic!("{at}: the error {other:?} is neither unknown_unit nor slip"),
        }
    }
    out
}

#[test]
fn rejected_names_match_section_8() {
    let doc = doc_rejected(&units_md());
    let n = doc.len().max(REJECTED.len());
    for i in 0..n {
        let (d, r) = match (doc.get(i), REJECTED.get(i)) {
            (Some(d), Some(r)) => (d, r),
            (Some(d), None) => panic!("units.md section 8 {:?}: missing from REJECTED", d.0),
            (None, Some(r)) => panic!("REJECTED[{i}] {r:?}: not in units.md section 8"),
            (None, None) => unreachable!(),
        };
        let at = format!("units.md section 8, {:?}, against REJECTED[{i}]", d.0);
        assert_eq!(r.spellings.to_vec(), d.0, "{at}: spellings");
        assert_eq!(r.hint, d.1, "{at}: hint");
    }
}

/// The words of a hint that name a unit. The rule: after taking off `(`,
/// `)` and `,` around a word, it is a unit name if it contains `_`, or the
/// word before it is `use` or ends with `:` (`say which: tonne`), or the
/// word before it is a whole number (`1000 kg`).
fn hint_units(hint: &str) -> Vec<String> {
    let words: Vec<&str> = hint
        .split_whitespace()
        .map(|w| w.trim_matches(|c| c == '(' || c == ')' || c == ','))
        .collect();
    let raw: Vec<&str> = hint.split_whitespace().collect();
    let mut out = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let after = |p: &dyn Fn(&str, &str) -> bool| i > 0 && p(raw[i - 1], words[i - 1]);
        let is_unit = w.contains('_')
            || after(&|raw, _| raw == "use" || raw.ends_with(':'))
            || after(&|_, w| {
                w.chars().any(|c| c.is_ascii_digit())
                    && w.chars().all(|c| c.is_ascii_digit() || c == '.')
            });
        if is_unit && !HINT_NON_UNITS.contains(w) {
            // A unit expression names each of its atoms: `mi/us_gallon`,
            // `ft^2`.
            for atom in w.split(['/', '*']) {
                let name = atom.split_once('^').map_or(atom, |(n, _)| n);
                out.push(name.to_string());
            }
        }
    }
    out
}

/// Hints of section 8 that name no unit, with the reason.
const HINTS_WITHOUT_UNITS: &[(&str, &str)] = &[("write 5%", "a percentage is a number")];

#[test]
fn every_unit_a_hint_names_is_a_unit() {
    assert_eq!(
        hint_units("say which: tonne (1000 kg), short_ton or long_ton"),
        ["tonne", "kg", "short_ton", "long_ton"]
    );
    assert_eq!(
        hint_units("say which: mi/us_gallon or mi/imperial_gallon"),
        ["mi", "us_gallon", "mi", "imperial_gallon"]
    );
    assert_eq!(hint_units("write 0.05 USD"), ["USD"]);
    for r in REJECTED {
        let names = hint_units(r.hint);
        let without = HINTS_WITHOUT_UNITS.iter().any(|(h, _)| *h == r.hint);
        assert_eq!(
            names.is_empty(),
            without,
            "the hint {:?} names no unit, or is listed as naming none",
            r.hint
        );
        for name in names {
            assert!(
                UNITS
                    .iter()
                    .any(|u| u.symbol == Some(&*name) || u.words.contains(&&*name))
                    || CURRENCIES.contains(&&*name),
                "the hint {:?} names {name:?}, which is not a spelling in UNITS",
                r.hint
            );
        }
    }
}

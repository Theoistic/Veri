//! The JSON writer and the typed form of values (output.md section 6).
//!
//! The JSON form is written on one line, with `": "` after a key and `", "`
//! between items. Non-ASCII characters are written as they are; the only
//! escapes are `\"`, `\\`, `\n`, `\t` and `\u00XX` for other control
//! characters. There are no floating-point numbers: a number that can grow
//! without bound is a string of digits, and a field with a small fixed range
//! is a JSON number written from an integer.

use std::fmt::Write as _;
use std::rc::Rc;

use crate::budget::walk;
use crate::eval::{CheckRecord, Layout, RunResult, ToolCall};
use crate::evidence::{Evidence, Source};
use crate::library::time_parts;
use crate::num::Rat;
use crate::prove::{Method, ProveRecord, Verdict};
use crate::syntax::{Diagnostic, Span};
use crate::types::Types;
use crate::value::{Digits, Estimated, Solutions, Value, child_count};

/// Writes `text` as a JSON string, in double quotes.
///
/// Decision (output.md section 6 says "`\u00XX` for other control
/// characters"): every character for which `char::is_control` holds, other
/// than a line feed and a tab, is escaped, with lower-case hex digits. These
/// are U+0000 to U+001F, U+007F and U+0080 to U+009F, which all fit `\u00XX`.
pub fn write_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A JSON string as its own text.
pub fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len().saturating_add(2));
    write_string(&mut out, text);
    out
}

/// Builds one JSON object, keys in the order they are added.
#[derive(Debug, Default)]
pub struct Object {
    out: String,
    empty: bool,
}

impl Object {
    /// An empty object.
    pub fn new() -> Object {
        Object {
            out: String::from("{"),
            empty: true,
        }
    }

    /// Adds `key` with a value already written as JSON.
    pub fn raw(mut self, key: &str, json: &str) -> Object {
        if !self.empty {
            self.out.push_str(", ");
        }
        self.empty = false;
        write_string(&mut self.out, key);
        self.out.push_str(": ");
        self.out.push_str(json);
        self
    }

    /// Adds `key` with a string value.
    pub fn str(self, key: &str, value: &str) -> Object {
        let json = string(value);
        self.raw(key, &json)
    }

    /// Adds `key` with a string value, or `null`.
    pub fn opt_str(self, key: &str, value: Option<&str>) -> Object {
        match value {
            Some(v) => self.str(key, v),
            None => self.raw(key, "null"),
        }
    }

    /// Adds `key` with a whole-number value written as a JSON number.
    pub fn num<N: std::fmt::Display>(self, key: &str, value: N) -> Object {
        let json = value.to_string();
        self.raw(key, &json)
    }

    /// Adds `key` with a truth value.
    pub fn bool(self, key: &str, value: bool) -> Object {
        self.raw(key, if value { "true" } else { "false" })
    }

    /// The object's text.
    pub fn end(mut self) -> String {
        self.out.push('}');
        self.out
    }
}

/// A JSON array of items already written as JSON.
pub fn array<I: IntoIterator<Item = String>>(items: I) -> String {
    let mut out = String::from("[");
    for (i, item) in items.into_iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&item);
    }
    out.push(']');
    out
}

/// A typed number: `{"type": "number", "num": "-7", "den": "3"}`.
pub fn number(n: &Rat) -> String {
    Object::new()
        .str("type", "number")
        .str("num", &n.numer().to_string())
        .str("den", &n.denom().to_string())
        .end()
}

/// A date: `{"type": "date", "year": 2027, "month": 1, "day": 25}`.
fn date(y: i32, m: u8, d: u8) -> String {
    Object::new()
        .str("type", "date")
        .num("year", y)
        .num("month", m)
        .num("day", d)
        .end()
}

/// A time: hour and minute as numbers, the second as a typed number.
fn time(t: &Rat) -> String {
    let (h, m, s) = time_parts(t);
    Object::new()
        .str("type", "time")
        .num("hour", h)
        .num("minute", m)
        .raw("second", &number(&s))
        .end()
}

/// An offset: minutes from UTC.
fn offset(minutes: i16) -> String {
    Object::new()
        .str("type", "offset")
        .num("minutes", minutes)
        .end()
}

/// A value in the typed form of output.md section 6, "Typed values".
///
/// Recursion follows the depth of the value, which the evaluator's memory
/// and depth budgets bound. The values inside each list, set, map, record
/// and solutions count against the walk meter (`budget::walk`) when it is
/// armed; once it is spent the rest is written as `null`.
pub fn value(v: &Value, types: &Types) -> String {
    let mut out = String::new();
    write_value(&mut out, v, types);
    out
}

/// [`value`], written at the end of `out`: a list, set, map or record is
/// written in place, so the work is linear in the text written however
/// deep the value nests.
fn write_value(out: &mut String, v: &Value, types: &Types) {
    if !walk::tick(child_count(v)) {
        out.push_str("null");
        return;
    }
    // `{"type": "<kind>", "<key>": [`, the items, then `]}`.
    let open = |out: &mut String, kind: &str, key: &str| {
        out.push_str("{\"type\": ");
        write_string(out, kind);
        out.push_str(", ");
        write_string(out, key);
        out.push_str(": [");
    };
    let sep = |out: &mut String, i: usize| {
        if i > 0 {
            out.push_str(", ");
        }
    };
    match v {
        Value::List(items) => {
            open(out, "list", "items");
            for (i, item) in items.iter().enumerate() {
                sep(out, i);
                write_value(out, item, types);
            }
            out.push_str("]}");
        }
        Value::Set(items) => {
            open(out, "set", "items");
            for (i, item) in items.iter().enumerate() {
                sep(out, i);
                write_value(out, item, types);
            }
            out.push_str("]}");
        }
        Value::Map(entries) => {
            open(out, "map", "entries");
            for (i, (k, x)) in entries.iter().enumerate() {
                sep(out, i);
                out.push_str("{\"key\": ");
                write_value(out, k, types);
                out.push_str(", \"value\": ");
                write_value(out, x, types);
                out.push('}');
            }
            out.push_str("]}");
        }
        Value::Record(r) => {
            open(out, "record", "fields");
            for (i, (name, x)) in r.fields().iter().enumerate() {
                sep(out, i);
                out.push_str("{\"name\": ");
                write_string(out, name.as_str());
                out.push_str(", \"value\": ");
                write_value(out, x, types);
                out.push('}');
            }
            out.push_str("]}");
        }
        _ => out.push_str(&leaf(v, types)),
    }
}

/// The typed form of a value that holds no list, set, map or record.
fn leaf(v: &Value, types: &Types) -> String {
    match v {
        Value::Number(n) => number(n),
        Value::Exact(x) => {
            let (a, b, d, c) = x.print_parts();
            Object::new()
                .str("type", "exact")
                .str("a", &a.to_string())
                .str("b", &b.to_string())
                .str("d", &d.to_string())
                .str("c", &c.to_string())
                .end()
        }
        Value::Formula(f) => Object::new()
            .str("type", "formula")
            .str("printed", f.text())
            .end(),
        Value::Solutions(s) => solutions(s, types),
        Value::Text(t) => Object::new().str("type", "text").str("value", t).end(),
        Value::Bool(b) => Object::new().str("type", "bool").bool("value", *b).end(),
        Value::Quantity(q) => Object::new()
            .str("type", "quantity")
            .raw("amount", &number(q.value()))
            .str("unit", &q.unit().to_string())
            .end(),
        // A quantity with a constant: the quantity's form for its rational
        // part, and the factor as an exact number is written.
        Value::Scaled(q) => Object::new()
            .str("type", "quantity")
            .raw("amount", &number(q.amount().value()))
            .str("unit", &q.unit().to_string())
            .raw("factor", &leaf(q.factor(), types))
            .end(),
        Value::Date(y, m, d) => date(*y, *m, *d),
        Value::Time(t) => time(t),
        Value::Moment(m) => {
            let (y, mo, d) = m.date();
            Object::new()
                .str("type", "moment")
                .raw("date", &date(y, mo, d))
                .raw("time", &time(m.time()))
                .raw("offset", &offset(m.offset()))
                .end()
        }
        Value::Offset(o) => offset(*o),
        // Written in place by `write_value`.
        Value::List(_) | Value::Set(_) | Value::Map(_) | Value::Record(_) => {
            let mut out = String::new();
            write_value(&mut out, v, types);
            out
        }
        Value::Range(lo, hi) => Object::new()
            .str("type", "range")
            .str("from", &lo.to_string())
            .str("to", &hi.to_string())
            .end(),
        Value::Named(t, p) => Object::new()
            .str("type", "named")
            .str("of", types.type_name(*t))
            .str("name", types.value_name(*t, *p).unwrap_or("?"))
            .end(),
        Value::Estimated(e) => estimated(e),
    }
}

/// The result of `solve` (output.md section 6): one item per solution in
/// printed order, none for `no solution`; a `solve` with no exact method is
/// `{"type": "unknown"}`.
fn solutions(s: &Solutions, types: &Types) -> String {
    if s.unknown {
        return Object::new().str("type", "unknown").end();
    }
    Object::new()
        .str("type", "solutions")
        .raw(
            "unknowns",
            &array(s.unknowns.iter().map(|u| string(u.name()))),
        )
        .raw(
            "items",
            &array(s.items.iter().map(|item| {
                Object::new()
                    .str("printed", &item.printed)
                    .raw(
                        "values",
                        &array(item.values.iter().map(|(name, v)| {
                            Object::new()
                                .str("name", name.name())
                                .raw("value", &value(v, types))
                                .end()
                        })),
                    )
                    .raw("free", &array(item.free.iter().map(|f| string(f.name()))))
                    .raw(
                        "conditions",
                        &array(item.conditions.iter().map(|c| string(c))),
                    )
                    .end()
            })),
        )
        .end()
}

/// An estimate: `{"type": "estimate", "digits": 6, "printed": "1.414213",
/// "lower": …, "upper": …}`.
fn estimate(d: &Digits) -> String {
    estimate_object(d).end()
}

/// The fields of [`estimate`], for an estimate of a quantity to add its
/// unit to.
fn estimate_object(d: &Digits) -> Object {
    let (lower, upper) = d.bounds();
    Object::new()
        .str("type", "estimate")
        .num("digits", d.digits())
        .str("printed", &d.printed())
        .raw("lower", &number(&lower))
        .raw("upper", &number(&upper))
}

/// The answer of an `estimate`: an estimate, or for an equation the
/// solutions form, one item per root found and none for
/// `no root found in range` (output.md section 6). Each item's `printed` is
/// the root as the answer prints it, `x ≈ 0.523598`.
fn estimated(e: &Estimated) -> String {
    match e {
        Estimated::Value(d) => estimate(d),
        // An estimate of a quantity: the estimate of its number, and the
        // unit as printed.
        Estimated::Quantity(d, unit) => estimate_object(d).str("unit", unit).end(),
        Estimated::Roots { unknown, roots, .. } => Object::new()
            .str("type", "solutions")
            .raw("unknowns", &array([string(unknown.as_str())]))
            .raw(
                "items",
                &array(roots.iter().map(|r| {
                    let value = Object::new()
                        .str("name", unknown.as_str())
                        .raw("value", &estimate(r))
                        .end();
                    Object::new()
                        .str("printed", &Estimated::root_printed(unknown, r))
                        .raw("values", &array([value]))
                        .raw("free", "[]")
                        .raw("conditions", "[]")
                        .end()
                })),
            )
            .end(),
    }
}

// ---------------------------------------------------------------------------
// The result.

/// The lines of a program, so that the line of each of many check and prove
/// records is found without counting from the start each time.
struct Lines {
    /// The offset of every line feed, in rising order.
    feeds: Vec<usize>,
}

impl Lines {
    fn new(source: &str) -> Lines {
        Lines {
            feeds: source
                .bytes()
                .enumerate()
                .filter(|&(_, b)| b == b'\n')
                .map(|(i, _)| i)
                .collect(),
        }
    }

    /// The line of a span's start, as `Span::line_column` counts it: one
    /// more than the line feeds before it.
    fn line_of(&self, span: Span) -> u32 {
        let at = span.start as usize;
        let before = self.feeds.partition_point(|&f| f < at);
        u32::try_from(before).unwrap_or(u32::MAX).saturating_add(1)
    }
}

/// `answer`: the text, uncut, and the typed value; `null` with no answer.
fn answer(r: &RunResult) -> String {
    let Some(text) = super::text::answer_text(r, false) else {
        return "null".to_string();
    };
    let typed = match (r.layout, &r.answer) {
        (Layout::Unknown, _) | (_, None) => Object::new().str("type", "unknown").end(),
        (_, Some(v)) => value(v, &r.types),
    };
    Object::new().str("text", &text).raw("value", &typed).end()
}

fn check(c: &CheckRecord, lines: &Lines) -> String {
    Object::new()
        .num("n", c.n)
        .str("result", super::text::truth_word(c.result))
        .opt_str("detail", c.full_detail.as_deref().or(c.detail.as_deref()))
        .num("line", lines.line_of(c.span))
        .end()
}

/// The `method` of a prove record.
fn method_name(m: &Method) -> &'static str {
    match m {
        Method::EveryCase { .. } => "cases",
        Method::PolynomialIdentity => "identity",
        Method::Remainder { .. } => "remainder",
        Method::Signs { .. } => "signs",
        Method::Linear | Method::LinearNumbers => "linear",
        Method::Divisible { .. } => "remainder",
        Method::Squares => "squares",
        Method::Induction { .. } => "induction",
    }
}

fn prove(p: &ProveRecord, r: &RunResult, lines: &Lines) -> String {
    let method = match &p.verdict {
        Verdict::Proved(m) => Some(method_name(m)),
        Verdict::Refuted(_) | Verdict::Unknown => None,
    };
    let mut obj = Object::new();
    if p.observed {
        obj = obj.bool("observed", true);
    }
    obj.num("n", p.n)
        .str("result", super::text::verdict_word(&p.verdict))
        .opt_str("method", method)
        .str("detail", &super::text::prove_detail(&p.verdict, &r.types))
        .num("line", lines.line_of(p.span))
        .end()
}

fn evidence(e: &Evidence) -> String {
    use crate::evidence::EvidenceKind;
    let mut obj = Object::new()
        .str("kind", e.kind.json_name())
        .str("text", &e.line());
    if matches!(
        e.kind,
        EvidenceKind::SolvedComplete | EvidenceKind::SolvedPartial
    ) {
        obj = obj
            .bool("complete", e.kind == EvidenceKind::SolvedComplete)
            .bool("verified", true)
            .raw("rejected", &array(e.rejected.iter().map(|s| string(s))));
    }
    if let Some(n) = e.digits {
        obj = obj.num("digits", n);
    }
    if let Some(k) = &e.roots {
        obj = obj.str("root_count", &k.to_decimal());
    }
    if let Some(all) = e.all_roots_found {
        obj = obj.bool("all_roots_found", all);
    }
    obj.raw(
        "tools",
        &array(e.tools.iter().filter_map(|(source, calls)| {
            match source {
                Source::Tool(name) => Some(
                    Object::new()
                        .str("name", name.as_str())
                        .num("calls", calls)
                        .end(),
                ),
                // The clock is in the text, not among the tools.
                Source::Clock => None,
            }
        })),
    )
    .end()
}

fn tool_call(c: &ToolCall, types: &Types) -> String {
    Object::new()
        .num("n", c.n)
        .str("tool", &c.tool)
        .raw(
            "arguments",
            &array(c.arguments.iter().map(|a| value(a, types))),
        )
        .raw(
            "result",
            &c.result
                .as_ref()
                .map_or_else(|| "null".to_string(), |v| value(v, types)),
        )
        .end()
}

/// The error record; `null` when there is no error.
pub fn error(d: Option<&Diagnostic>, source: &str) -> String {
    let Some(d) = d else {
        return "null".to_string();
    };
    let place = d.span.map(|s| s.line_column(source));
    let o = Object::new().str("kind", d.kind.name());
    let o = match place {
        Some((line, column)) => o.num("line", line).num("column", column),
        None => o.raw("line", "null").raw("column", "null"),
    };
    o.str("message", &d.message)
        .opt_str("hint", d.suggestion.as_deref())
        .end()
}

/// The JSON form of a result (output.md section 6), on one line with no
/// line feed. `source` is the program text, which lines are counted in.
///
/// Decision: on failure `answer` is `null` whatever the result holds, since
/// a program that fails has no answer (output.md section 1).
pub fn to_json(r: &RunResult, source: &str) -> String {
    let answer_json = if r.error.is_some() {
        "null".to_string()
    } else {
        answer(r)
    };
    let lines = Lines::new(source);
    Object::new()
        .bool("ok", r.error.is_none())
        .raw("answer", &answer_json)
        .raw("checks", &array(r.checks.iter().map(|c| check(c, &lines))))
        .raw(
            "proves",
            &array(r.proves.iter().map(|p| prove(p, r, &lines))),
        )
        .raw("evidence", &evidence(&r.evidence))
        .raw(
            "tool_log",
            &array(r.tool_log.iter().map(|c| tool_call(c, &r.types))),
        )
        .raw(
            "clock",
            &r.clock.as_ref().map_or_else(
                || "null".to_string(),
                |c| value(&Value::Moment(Rc::new(c.moment().clone())), &r.types),
            ),
        )
        .num("steps_used", r.steps_used)
        .raw("error", &error(r.error.as_ref(), source))
        .end()
}

impl RunResult {
    /// The JSON form (output.md section 6), on one line, without a final
    /// line feed. `source` is the program text the result came from.
    pub fn to_json(&self, source: &str) -> String {
        to_json(self, source)
    }
}

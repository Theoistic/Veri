//! Tool declarations, `ToolFn`, the call log; host units.
//!
//! Trusted for: nothing a tool returns. A tool is the outside world; its
//! results are untrusted input that the evaluator checks against the
//! declaration, and anything resting on them is `observed` (the design
//! document's evidence table).
//!
//! - [`ToolDecl`]: what the checker needs from a host, the declaration of
//!   each tool (implementation guide section 6.10).
//! - [`Host`]: the tools a run may call, each a declaration with its
//!   [`ToolFn`], in the order declared. That order is the order of
//!   [`Host::decls`], which the checker's `Scope::tools` takes, so a checked
//!   program's `ToolId` is a position in the host.
//! - [`ToolLog`]: the calls of one run, in call order, with the count per
//!   tool in order of first use for the evidence line.
//! - [`ClockReading`]: one reading of the host's clock, which `today()` and
//!   `now()` give. The interpreter never reads a system clock: the host sets
//!   a [`ClockFn`] ([`Host::set_clock`]), and a run calls it at most once,
//!   on its first `today()` or `now()`. Like a tool result, the reading is
//!   the outside world, and what rests on it is `observed`.

use crate::check::resolve_type;
use crate::eval::ToolCall;
use crate::evidence::Source;
use crate::library::{
    DAY_SECONDS, MAX_OFFSET_MINUTES, Moment, UnitRegistry, from_day_number, is_library_function,
};
use crate::num::Rat;
use crate::syntax::ast::{Ident, ToolSignature};
use crate::syntax::{Diagnostic, ErrorKind, print_tool_signature};
use crate::types::Type;
use crate::value::Value;

/// A tool function: called with the checked arguments, it gives a value or
/// fails with a message (`tool … failed: …`).
pub type ToolFn = Box<dyn FnMut(&[Value]) -> Result<Value, ToolError>>;

/// Why a tool call failed: the text after `tool … failed: `.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolError {
    /// The message, as the host words it.
    pub message: String,
}

impl ToolError {
    /// A failure with this message.
    pub fn new(message: impl Into<String>) -> ToolError {
        ToolError {
            message: message.into(),
        }
    }
}

/// The host's clock: called with nothing, it gives the current moment.
pub type ClockFn = Box<dyn FnMut() -> ClockReading>;

/// Days from 0001-01-01, day number 0, to 1970-01-01, where Unix time starts.
const UNIX_EPOCH_DAY: i64 = 719_162;

/// Why a clock reading was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockError {
    /// The offset is not within 14 hours of UTC.
    Offset,
    /// The date in that offset is outside the years 1 to 9999.
    Year,
    /// The moment is not a whole number of seconds
    /// ([`ClockReading::from_moment`]).
    NotWholeSecond,
}

impl std::fmt::Display for ClockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ClockError::Offset => "the offset must be from -14 to 14 hours",
            ClockError::Year => "the date must be in the years 1 to 9999",
            ClockError::NotWholeSecond => "the moment must be a whole second",
        })
    }
}

/// One reading of the host's clock: an instant to the whole second, shown
/// in an offset from UTC. `today()` gives its date and `now()` the moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockReading {
    unix_seconds: i64,
    offset_minutes: i32,
    moment: Moment,
}

impl ClockReading {
    /// The reading `unix_seconds` after 1970-01-01 00:00:00 UTC, shown at
    /// `offset_minutes` from UTC. The offset must be within 14 hours either
    /// way, and the date in that offset in the years 1 to 9999.
    pub fn new(unix_seconds: i64, offset_minutes: i32) -> Result<ClockReading, ClockError> {
        if offset_minutes.unsigned_abs() > u32::from(MAX_OFFSET_MINUTES.unsigned_abs()) {
            return Err(ClockError::Offset);
        }
        let offset = i16::try_from(offset_minutes).map_err(|_| ClockError::Offset)?;
        let local = i128::from(unix_seconds) + i128::from(offset_minutes) * 60;
        let day = local.div_euclid(i128::from(DAY_SECONDS));
        let second = local.rem_euclid(i128::from(DAY_SECONDS));
        let day = i64::try_from(day + i128::from(UNIX_EPOCH_DAY)).map_err(|_| ClockError::Year)?;
        let second = i64::try_from(second).map_err(|_| ClockError::Year)?;
        let date = from_day_number(day).map_err(|_| ClockError::Year)?;
        let moment =
            Moment::new(date, Rat::from_i64(second), offset).map_err(|_| ClockError::Year)?;
        Ok(ClockReading {
            unix_seconds,
            offset_minutes,
            moment,
        })
    }

    /// The reading of a moment, shown in its own offset; it must be a whole
    /// second. What a host uses to fix the clock to a moment written in
    /// Veri, as `veri run --now` does.
    pub fn from_moment(m: &Moment) -> Result<ClockReading, ClockError> {
        let instant = m.instant();
        let whole = instant
            .to_int()
            .and_then(|n| n.to_i64())
            .ok_or(ClockError::NotWholeSecond)?;
        let unix = whole
            .checked_sub(UNIX_EPOCH_DAY * DAY_SECONDS)
            .ok_or(ClockError::Year)?;
        ClockReading::new(unix, i32::from(m.offset()))
    }

    /// Seconds since 1970-01-01 00:00:00 UTC.
    pub fn unix_seconds(&self) -> i64 {
        self.unix_seconds
    }

    /// The offset from UTC, in minutes.
    pub fn offset_minutes(&self) -> i32 {
        self.offset_minutes
    }

    /// The moment, in the reading's offset: what `now()` gives.
    pub fn moment(&self) -> &Moment {
        &self.moment
    }
}

/// The tools a run may call, and the clock it may read. Between runs a
/// session keeps it; a run only calls its functions.
#[derive(Default)]
pub struct Host {
    tools: Vec<(ToolDecl, ToolFn)>,
    clock: Option<ClockFn>,
}

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.tools.iter().map(|(d, _)| d.written()))
            .finish()
    }
}

impl Host {
    /// A host with no tools and no clock.
    pub fn new() -> Host {
        Host {
            tools: Vec::new(),
            clock: None,
        }
    }

    /// Sets the clock that `today()` and `now()` read, replacing any set
    /// before.
    pub fn set_clock(&mut self, clock: ClockFn) {
        self.clock = Some(clock);
    }

    /// Whether a clock is set.
    pub fn has_clock(&self) -> bool {
        self.clock.is_some()
    }

    /// Calls the clock. `None` when there is none. The interpreter calls
    /// this at most once per run.
    pub fn read_clock(&mut self) -> Option<ClockReading> {
        self.clock.as_mut().map(|clock| clock())
    }

    /// Adds a tool after those already declared. The caller (the session)
    /// has refused a name taken by the library or by another tool.
    pub fn add_tool(&mut self, decl: ToolDecl, function: ToolFn) {
        self.tools.push((decl, function));
    }

    /// The declarations, in the order declared: the checker's
    /// `Scope::tools`.
    pub fn decls(&self) -> Vec<ToolDecl> {
        self.tools.iter().map(|(d, _)| d.clone()).collect()
    }

    /// The declaration of the tool at `index`.
    pub fn decl(&self, index: usize) -> Option<&ToolDecl> {
        self.tools.get(index).map(|(d, _)| d)
    }

    /// Calls the tool at `index`. `None` when there is no such tool.
    pub fn call(&mut self, index: usize, args: &[Value]) -> Option<Result<Value, ToolError>> {
        let (_, function) = self.tools.get_mut(index)?;
        Some(function(args))
    }
}

/// The tool calls of one run, and its reads of the clock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolLog {
    calls: Vec<ToolCall>,
    counts: Vec<(Source, u32)>,
}

impl ToolLog {
    /// An empty log.
    pub fn new() -> ToolLog {
        ToolLog::default()
    }

    /// Records a call of `tool` with its arguments and what it returned
    /// (`None` for a failed call).
    pub fn record(&mut self, tool: &Ident, arguments: Vec<Value>, result: Option<Value>) {
        let n = u32::try_from(self.calls.len())
            .unwrap_or(u32::MAX)
            .saturating_add(1);
        self.calls.push(ToolCall {
            n,
            tool: tool.as_str().to_string(),
            arguments,
            result,
        });
        self.count(Source::Tool(tool.clone()));
    }

    /// Records a call of `today()` or `now()`: the clock takes its place
    /// among the tools in order of first use. It is not a tool call, so the
    /// calls do not list it.
    pub fn record_clock(&mut self) {
        self.count(Source::Clock);
    }

    fn count(&mut self, source: Source) {
        match self.counts.iter_mut().find(|(s, _)| *s == source) {
            Some((_, c)) => *c = c.saturating_add(1),
            None => self.counts.push((source, 1)),
        }
    }

    /// The calls, in call order.
    pub fn calls(&self) -> &[ToolCall] {
        &self.calls
    }

    /// Calls per tool, in order of first use, the clock among them: the
    /// tools of the evidence line.
    pub fn counts(&self) -> &[(Source, u32)] {
        &self.counts
    }

    /// The calls, in call order, taking them out of the log.
    pub fn into_calls(self) -> Vec<ToolCall> {
        self.calls
    }
}

/// A tool the host declared: its name, typed parameters, result type and a
/// one-line description. The same declaration is shown to whoever writes the
/// program and enforced by the checker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolDecl {
    /// The signature as the host wrote it, for messages and listings.
    pub signature: ToolSignature,
    /// The parameters with their types, in order.
    pub params: Vec<(Ident, Type)>,
    /// The type of the result.
    pub result: Type,
    /// The one-line description.
    pub description: String,
}

impl ToolDecl {
    /// A declaration from a parsed `tool_signature`, its types resolved
    /// against the built-in types and the unit registry (which holds the
    /// host's units). A name the library has is `name_taken`
    /// (`… is a library function`); a type that does not resolve gives the
    /// checker's error for it, such as `unknown_type`.
    pub fn new(
        signature: ToolSignature,
        description: &str,
        units: &UnitRegistry,
    ) -> Result<ToolDecl, Diagnostic> {
        if is_library_function(signature.name.as_str()) {
            return Err(
                Diagnostic::at(ErrorKind::NameTaken, signature.name.span, &[])
                    .message(1, &[signature.name.as_str()])
                    .hint(0, &[]),
            );
        }
        let mut params = Vec::with_capacity(signature.params.len());
        for p in &signature.params {
            params.push((p.name.clone(), resolve_type(&p.ty, units)?));
        }
        let result = resolve_type(&signature.result, units)?;
        Ok(ToolDecl {
            signature,
            params,
            result,
            description: description.to_string(),
        })
    }

    /// The tool's name.
    pub fn name(&self) -> &str {
        self.signature.name.as_str()
    }

    /// The signature in canonical form: `price(item: Text) gives Number`.
    pub fn written(&self) -> String {
        print_tool_signature(&self.signature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse_tool_signature;

    fn decl(text: &str) -> Result<ToolDecl, Diagnostic> {
        let units = UnitRegistry::new();
        let sig = parse_tool_signature(text, &units.unit_names()).expect("parses");
        ToolDecl::new(sig, "a tool", &units)
    }

    #[test]
    fn a_declaration_resolves_its_types() {
        let d = decl("lookup(query: Text, n: Nat) gives List of Text").expect("ok");
        assert_eq!(d.name(), "lookup");
        assert_eq!(d.params.len(), 2);
        assert_eq!(d.params[1].1, Type::Nat);
        assert_eq!(d.result, Type::list(Type::Text));
        assert_eq!(
            d.written(),
            "lookup(query: Text, n: Nat) gives List of Text"
        );
    }

    /// Seconds from 1970-01-01 to the start of 0001-01-01 and of
    /// 10000-01-01, in UTC.
    const YEAR_1: i64 = -62_135_596_800;
    const YEAR_10000: i64 = 253_402_300_800;

    fn shown(r: &ClockReading) -> String {
        r.moment().to_string()
    }

    #[test]
    fn a_reading_is_shown_in_its_offset() {
        let r = ClockReading::new(1_797_168_600, 60).expect("valid");
        assert_eq!(
            shown(&r),
            "moment(date(2026, 12, 13), time(14, 30), offset(1))"
        );
        assert_eq!((r.unix_seconds(), r.offset_minutes()), (1_797_168_600, 60));
        // The local date is a day after UTC's, and a day before it.
        let r = ClockReading::new(1_797_204_600, 60).expect("valid");
        assert_eq!(
            shown(&r),
            "moment(date(2026, 12, 14), time(0, 30), offset(1))"
        );
        let r = ClockReading::new(1_797_168_600, -840).expect("valid");
        assert_eq!(
            shown(&r),
            "moment(date(2026, 12, 12), time(23, 30), offset(-14))"
        );
        let r = ClockReading::new(1_797_168_600, 840).expect("valid");
        assert_eq!(
            shown(&r),
            "moment(date(2026, 12, 14), time(3, 30), offset(14))"
        );
        let r = ClockReading::new(1_797_168_600, 330).expect("valid");
        assert_eq!(
            shown(&r),
            "moment(date(2026, 12, 13), time(19, 0), offset(5.5))"
        );
        // 29 February, and the last second of a year.
        let r = ClockReading::new(1_835_438_400, 0).expect("valid");
        assert_eq!(
            shown(&r),
            "moment(date(2028, 2, 29), time(12, 0), offset(0))"
        );
        let r = ClockReading::new(1_798_761_599, 0).expect("valid");
        assert_eq!(
            shown(&r),
            "moment(date(2026, 12, 31), time(23, 59, 59), offset(0))"
        );
        // Before 1970.
        let r = ClockReading::new(-1, 0).expect("valid");
        assert_eq!(
            shown(&r),
            "moment(date(1969, 12, 31), time(23, 59, 59), offset(0))"
        );
    }

    #[test]
    fn the_edges_of_years_1_and_9999() {
        let r = ClockReading::new(YEAR_1, 0).expect("the first second");
        assert_eq!(shown(&r), "moment(date(1, 1, 1), time(0, 0), offset(0))");
        assert_eq!(ClockReading::new(YEAR_1 - 1, 0), Err(ClockError::Year));
        // In year 0 in UTC, but in year 1 at +14 hours.
        let r = ClockReading::new(YEAR_1 - 14 * 3600, 840).expect("local year 1");
        assert_eq!(shown(&r), "moment(date(1, 1, 1), time(0, 0), offset(14))");
        assert_eq!(
            ClockReading::new(YEAR_1 - 14 * 3600 - 1, 840),
            Err(ClockError::Year)
        );
        let r = ClockReading::new(YEAR_10000 - 1, 0).expect("the last second");
        assert_eq!(
            shown(&r),
            "moment(date(9999, 12, 31), time(23, 59, 59), offset(0))"
        );
        assert_eq!(ClockReading::new(YEAR_10000, 0), Err(ClockError::Year));
        // In year 10000 in UTC, but in year 9999 at -14 hours.
        let r = ClockReading::new(YEAR_10000 + 14 * 3600 - 1, -840).expect("local year 9999");
        assert_eq!(
            shown(&r),
            "moment(date(9999, 12, 31), time(23, 59, 59), offset(-14))"
        );
        assert_eq!(
            ClockReading::new(YEAR_10000 + 14 * 3600, -840),
            Err(ClockError::Year)
        );
    }

    #[test]
    fn invalid_readings_are_refused() {
        assert_eq!(ClockReading::new(0, 841), Err(ClockError::Offset));
        assert_eq!(ClockReading::new(0, -841), Err(ClockError::Offset));
        assert_eq!(ClockReading::new(0, i32::MAX), Err(ClockError::Offset));
        assert_eq!(ClockReading::new(0, i32::MIN), Err(ClockError::Offset));
        assert_eq!(ClockReading::new(i64::MAX, 0), Err(ClockError::Year));
        assert_eq!(ClockReading::new(i64::MIN, 0), Err(ClockError::Year));
        assert_eq!(ClockReading::new(i64::MAX, 840), Err(ClockError::Year));
        assert_eq!(ClockReading::new(i64::MIN, -840), Err(ClockError::Year));
        assert!(ClockReading::new(0, 840).is_ok());
        assert!(ClockReading::new(0, -840).is_ok());
    }

    #[test]
    fn a_reading_from_a_moment() {
        let m = |seconds: i64, offset: i16| {
            Moment::new((2026, 12, 13), Rat::from_i64(seconds), offset).expect("a moment")
        };
        let r = ClockReading::from_moment(&m(14 * 3600 + 30 * 60, 60)).expect("whole");
        assert_eq!((r.unix_seconds(), r.offset_minutes()), (1_797_168_600, 60));
        assert_eq!(
            r.moment().to_string(),
            m(14 * 3600 + 30 * 60, 60).to_string()
        );
        let half = Moment::new(
            (2026, 12, 13),
            Rat::new(crate::num::Int::from_i64(1), crate::num::Int::from_i64(2)).expect("a half"),
            0,
        )
        .expect("a moment");
        assert_eq!(
            ClockReading::from_moment(&half),
            Err(ClockError::NotWholeSecond)
        );
        // Every whole second of a day round-trips through the reading.
        for s in (0..86_400).step_by(3_599) {
            for o in [-840i16, -330, 0, 60, 840] {
                let r = ClockReading::from_moment(&m(s, o)).expect("whole");
                assert_eq!(r.moment().to_string(), m(s, o).to_string());
                assert_eq!(ClockReading::new(r.unix_seconds(), i32::from(o)), Ok(r));
            }
        }
    }

    #[test]
    fn the_log_puts_the_clock_among_the_tools_but_not_the_calls() {
        let mut log = ToolLog::new();
        let price = Ident::new("price", crate::syntax::Span::default());
        log.record(&price, Vec::new(), None);
        log.record_clock();
        log.record(&price, Vec::new(), None);
        log.record_clock();
        assert_eq!(log.calls().len(), 2);
        assert_eq!(
            log.counts(),
            &[(Source::Tool(price), 2), (Source::Clock, 2)]
        );
    }

    #[test]
    fn library_names_and_unknown_types_are_refused() {
        let e = decl("sum(x: Number) gives Number").expect_err("refused");
        assert_eq!(e.message, "sum is a library function");
        let e = decl("f(x: Numbr) gives Number").expect_err("refused");
        assert_eq!(e.message, "unknown type: Numbr");
        assert_eq!(e.suggestion.as_deref(), Some("did you mean: Number"));
    }
}

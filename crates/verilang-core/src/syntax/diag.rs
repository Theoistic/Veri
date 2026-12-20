//! The error kinds, their fixed wording, and the slips.
//!
//! The kinds, messages and hints are those of output.md section 5, "Errors",
//! and the slips are those of grammar.md section 2.8, "Slips". This file
//! holds them as tables and nothing else spells them out. A test in
//! `verilang-cli/tests/doc_tables` compares the tables with the documents.

/// The milestone or feature that delivers a part of the language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Delivery {
    /// Milestone 1: the core evaluator.
    Milestone1,
    /// Milestone 2: search and estimate.
    Milestone2,
    /// Milestone 3: the host kit and tooling.
    Milestone3,
    /// Milestone 4: prove.
    Milestone4,
    /// Algebra.
    Algebra,
}

/// When an error is reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// While reading the program: the lexer and the parser.
    Reading,
    /// While checking the program, before it runs.
    Checking,
    /// While the program runs.
    Running,
}

/// Every kind of error, in the order of output.md section 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    // Reading the program.
    /// A character that is not allowed where it stands.
    UnexpectedCharacter,
    /// A text that is never closed.
    UnclosedText,
    /// An unknown escape inside a text.
    BadEscape,
    /// A number that is not well formed.
    BadNumber,
    /// Something that is not part of the language, recognised to give a hint.
    Slip,
    /// A token other than the one the grammar expects.
    Expected,
    /// A bracket that is never closed.
    UnclosedBracket,
    /// A statement that does not start with a keyword.
    MissingStatementKeyword,
    /// Two values side by side with nothing between them.
    SideBySide,
    /// A comparison that cannot be chained.
    ChainNotAllowed,
    /// An expression nested deeper than the parser allows.
    TooDeep,
    /// Something after `in` that is not a unit.
    NotAUnit,
    /// A spelling in a unit position that is not a known unit.
    UnknownUnit,
    /// A reserved word where a name is expected.
    ReservedName,
    /// A name that is not lower case with underscores.
    BadName,
    // Checking the program.
    /// A name that is not defined.
    UnknownName,
    /// A function that is not defined.
    UnknownFunction,
    /// A type that is neither built in nor declared.
    UnknownType,
    /// A field that a record does not have.
    UnknownField,
    /// A name that is already taken.
    NameTaken,
    /// A function used as a value.
    FunctionAsValue,
    /// A spelling that is both a unit and a name.
    UnitOrName,
    /// A value of the wrong type.
    WrongType,
    /// A call with the wrong number of arguments.
    WrongArgumentCount,
    /// Two kinds of quantity that cannot be combined.
    KindMismatch,
    /// A conversion between units that cannot be made.
    CannotConvert,
    /// A function that never has an exact value, outside `estimate`.
    NotANumberHere,
    /// A domain with infinitely many values.
    InfiniteDomain,
    /// A `tool` statement that does not match the host's tools.
    ToolMismatch,
    /// An estimate used in a calculation.
    EstimateNotAValue,
    /// More than one answer.
    AnswerCount,
    /// A program with nothing to report.
    NoOutput,
    /// Values of a type that cannot be compared.
    NotComparable,
    /// Something that needs the mathematics library when it is not installed.
    MathNotInstalled,
    /// `today()` or `now()` when the host has set no clock.
    NoClock,
    // Running the program.
    /// A division by zero.
    DivisionByZero,
    /// A value that is not whole where a whole number is needed.
    NotAWholeNumber,
    /// A position outside a list or a text.
    OutOfRange,
    /// A key that a map does not have.
    MissingKey,
    /// An operation that needs a non-empty collection.
    EmptyCollection,
    /// A library argument outside its stated range.
    InvalidArgument,
    /// A date that does not exist.
    InvalidDate,
    /// A root or power with no exact value.
    NoExactRoot,
    /// A value that no `when` clause matches.
    NoMatch,
    /// A condition whose truth value cannot be decided.
    CannotDecide,
    /// A formula that still has symbols where a number is needed.
    SymbolsLeft,
    /// An enumeration larger than the steps that remain.
    TooManyCases,
    /// An estimate that cannot fix the digits asked for.
    CannotEstimate,
    /// The step budget used up.
    OutOfSteps,
    /// The memory budget used up.
    OutOfMemory,
    /// Calls nested deeper than the limit.
    TooDeepCalls,
    /// A number with more digits than the limit.
    NumberTooLarge,
    /// A tool that failed.
    ToolFailed,
    /// A tool that returned a result of the wrong form.
    ToolWrongResult,
    /// The tool call budget used up.
    OutOfToolCalls,
    /// A bug in the interpreter.
    Internal,
}

impl ErrorKind {
    /// The row of this kind in [`ERRORS`].
    pub fn info(self) -> &'static ErrorInfo {
        // The rows are in the order of the variants; a unit test checks it.
        &ERRORS[self as usize]
    }

    /// The stable name of this kind: `unknown_name`.
    pub fn name(self) -> &'static str {
        self.info().name
    }

    /// The kind with this stable name, if there is one.
    pub fn from_name(name: &str) -> Option<ErrorKind> {
        ERRORS
            .iter()
            .find(|row| row.name == name)
            .map(|row| row.kind)
    }
}

/// One row of the error table.
#[derive(Clone, Copy, Debug)]
pub struct ErrorInfo {
    /// The kind.
    pub kind: ErrorKind,
    /// Its stable name, as the JSON form and the documents write it: `unknown_name`.
    pub name: &'static str,
    /// When it is reported.
    pub phase: Phase,
    /// The milestone or stage from which a program can raise it.
    pub delivery: Delivery,
    /// False for the errors with no place, which print `error` alone.
    pub has_place: bool,
    /// The fixed message texts, with `…` where something from the program is
    /// filled in. The first is the usual one.
    pub messages: &'static [&'static str],
    /// The fixed hint texts, in the order the document gives them. Empty
    /// when the kind never has a hint.
    pub hints: &'static [&'static str],
}

use Delivery::{Algebra, Milestone1 as M1, Milestone2 as M2, Milestone3 as M3};
use Phase::{Checking, Reading, Running};

/// One row, written short.
const fn row(
    kind: ErrorKind,
    name: &'static str,
    phase: Phase,
    delivery: Delivery,
    messages: &'static [&'static str],
    hints: &'static [&'static str],
) -> ErrorInfo {
    ErrorInfo {
        kind,
        name,
        phase,
        delivery,
        has_place: true,
        messages,
        hints,
    }
}

/// A row of an error with no place, which prints `error` alone.
const fn no_place(row: ErrorInfo) -> ErrorInfo {
    ErrorInfo {
        has_place: false,
        ..row
    }
}

use ErrorKind as K;

/// The error table: one row per kind, in the order of [`ErrorKind`].
pub static ERRORS: &[ErrorInfo] = &[
    // Reading the program.
    row(
        K::UnexpectedCharacter,
        "unexpected_character",
        Reading,
        M1,
        &["character not allowed here: …"],
        &[
            // For a non-ASCII character outside text and comments.
            "only plain ASCII outside text and comments",
            // For a control character inside text.
            "write a line break as \\n and a tab as \\t",
            // For a character of `PLAIN_FORMS`, with its plain form.
            "write … instead",
        ],
    ),
    row(
        K::UnclosedText,
        "unclosed_text",
        Reading,
        M1,
        &["text is not closed"],
        &["add a closing \""],
    ),
    row(
        K::BadEscape,
        "bad_escape",
        Reading,
        M1,
        &["unknown escape: \\…"],
        &["use \\\", \\\\, \\n or \\t"],
    ),
    row(
        K::BadNumber,
        "bad_number",
        Reading,
        M1,
        &["not a number: …"],
        // For a comma written as a thousands separator.
        &["write … or …; for separate items put a space after the comma"],
    ),
    // The hints of `slip` are those of [`SLIPS`], one per slip.
    row(
        K::Slip,
        "slip",
        Reading,
        M1,
        &["… is not part of the language"],
        &[],
    ),
    row(
        K::Expected,
        "expected",
        Reading,
        M1,
        &[
            "expected …, found …",
            // For a unit exponent or the N of `to N digits`.
            "expected a whole number, found …",
            // After `prove`, where the claim must be an `all` form.
            "expected all, found …",
        ],
        // After `prove`; then the hints of `parser/hints.rs`, and the
        // capitalised library function of `check::reading_hint`.
        &[
            "use check for a claim about given values",
            "put the list in brackets: …",
            "write …",
            "use …",
            "did you mean: …",
            "write … * …",
            "put brackets around it: (…)",
        ],
    ),
    row(
        K::UnclosedBracket,
        "unclosed_bracket",
        Reading,
        M1,
        &[
            "( opened here is never closed",
            "[ opened here is never closed",
            "{ opened here is never closed",
        ],
        &[],
    ),
    row(
        K::MissingStatementKeyword,
        "missing_statement_keyword",
        Reading,
        M1,
        &["a statement must start with a keyword"],
        // When one fits and the text suggested parses; the fourth for `def`.
        &[
            "did you mean: let …",
            "did you mean: answer …",
            "did you mean: check …",
            "a function is written: define f(x: Number) gives Number = …",
            // A statement keyword written with capitals.
            "did you mean: …",
        ],
    ),
    row(
        K::SideBySide,
        "side_by_side",
        Reading,
        M1,
        &["two values side by side: … …"],
        // Otherwise, before `[`, before `if` in a binder, and before a unit.
        &[
            "add an operator, or brackets for a call",
            "write get(…, …); positions count from 1",
            "use where",
            "to give a unit to a value write: … * 1 …",
        ],
    ),
    row(
        K::ChainNotAllowed,
        "chain_not_allowed",
        Reading,
        M1,
        // With `!=` or `contains` filled in.
        &["… cannot be chained"],
        &["join two comparisons with and"],
    ),
    row(
        K::TooDeep,
        "too_deep",
        Reading,
        M1,
        &["nested deeper than 200 levels"],
        &[],
    ),
    row(
        K::NotAUnit,
        "not_a_unit",
        Reading,
        M1,
        &["in must be followed by a unit, found …"],
        // The first that applies: after `solve … for x`; before `offset(`;
        // before what can start a value; after a bare number.
        &[
            "solve takes no range; use find for whole numbers or estimate for a numerical root",
            "to change the offset write: at_offset(…, offset(…))",
            "to test membership write: … contains …",
            "for inches write: … inch",
        ],
    ),
    row(
        K::UnknownUnit,
        "unknown_unit",
        Reading,
        M1,
        &["unknown unit: …"],
        // The first that applies: the hint of the unit table for the names of
        // units.md section 8 (held there, not here); then these two.
        &["did you mean: …", "to multiply write: … * …"],
    ),
    row(
        K::ReservedName,
        "reserved_name",
        Reading,
        M1,
        &["… is a reserved word"],
        &["choose another name"],
    ),
    row(
        K::BadName,
        "bad_name",
        Reading,
        M1,
        &["names are lower case with underscores: …"],
        &["did you mean: …"],
    ),
    // Checking the program.
    row(
        K::UnknownName,
        "unknown_name",
        Checking,
        M1,
        &["unknown name: …"],
        &["did you mean: …"],
    ),
    row(
        K::UnknownFunction,
        "unknown_function",
        Checking,
        M1,
        &["unknown function: …"],
        &["did you mean: …"],
    ),
    row(
        K::UnknownType,
        "unknown_type",
        Checking,
        M1,
        &["unknown type: …"],
        &["did you mean: …"],
    ),
    row(
        K::UnknownField,
        "unknown_field",
        Checking,
        M1,
        &["… has no field …"],
        // Then for the result of `solve`.
        &["did you mean: …", "write solution(…, …)"],
    ),
    row(
        K::NameTaken,
        "name_taken",
        Checking,
        M1,
        &[
            "… is already defined at line L",
            "… is a library function",
            "… is built in",
        ],
        &["choose another name"],
    ),
    row(
        K::FunctionAsValue,
        "function_as_value",
        Checking,
        M1,
        &["… is a function"],
        &["call it with brackets: …(…)"],
    ),
    row(
        K::UnitOrName,
        "unit_or_name",
        Checking,
        M1,
        &["… is both a unit and a name here"],
        // After `/`, after `*`, and directly after a number.
        &[
            "add brackets: (…) / …",
            "add brackets: (…) * …",
            "to multiply write: … * …",
        ],
    ),
    row(
        K::WrongType,
        "wrong_type",
        Checking,
        M1,
        &["expected …, found …"],
        // `text + x` with `x` no text; for a text given where a list is
        // expected; and for the result of `solve` given to `get`.
        &[
            "write text(…)",
            "for the characters write: [c for c in …]",
            "write solution(…, …)",
        ],
    ),
    row(
        K::WrongArgumentCount,
        "wrong_argument_count",
        Checking,
        M1,
        // With N or M equal to 1, `arguments` is written `argument`.
        &[
            "… takes N arguments, found M",
            "… takes N or M arguments, found K",
            "… takes at least N arguments, found K",
        ],
        &[],
    ),
    row(
        K::KindMismatch,
        "kind_mismatch",
        Checking,
        M1,
        &["cannot combine … and …"],
        // When temperatures are involved.
        &["use delta_degC for a change in temperature"],
    ),
    row(
        K::CannotConvert,
        "cannot_convert",
        Checking,
        M1,
        &["cannot convert … to …"],
        // For a calendar step.
        &["subtract two dates to count days"],
    ),
    row(
        K::NotANumberHere,
        "not_a_number_here",
        Checking,
        M2,
        &["… has no exact value"],
        &["use: estimate …"],
    ),
    row(
        K::InfiniteDomain,
        "infinite_domain",
        Checking,
        M1,
        &["… has infinitely many values"],
        &["use a range such as 1..100, or prove for every value"],
    ),
    row(
        K::ToolMismatch,
        "tool_mismatch",
        Checking,
        M3,
        &[
            "tool … is not provided by the host",
            "tool … is declared by the host as: …",
        ],
        &[],
    ),
    row(
        K::EstimateNotAValue,
        "estimate_not_a_value",
        Checking,
        M2,
        &["an estimate cannot be used in a calculation"],
        &["write: answer estimate …"],
    ),
    row(
        K::AnswerCount,
        "answer_count",
        Checking,
        M1,
        &["a program has at most one answer"],
        &[],
    ),
    no_place(row(
        K::NoOutput,
        "no_output",
        Checking,
        M1,
        &["nothing to report"],
        &["add an answer, check or prove"],
    )),
    row(
        K::NotComparable,
        "not_comparable",
        Checking,
        M1,
        &["values of type … cannot be compared"],
        &[],
    ),
    row(
        K::MathNotInstalled,
        "math_not_installed",
        Checking,
        M2,
        &["… needs the mathematics library"],
        &[],
    ),
    row(
        K::NoClock,
        "no_clock",
        Checking,
        M3,
        &["… needs a clock, and the host gives none"],
        &["write the date or time from the question into the program"],
    ),
    // Running the program.
    row(
        K::DivisionByZero,
        "division_by_zero",
        Running,
        M1,
        &["division by zero"],
        &[],
    ),
    row(
        K::NotAWholeNumber,
        "not_a_whole_number",
        Running,
        M1,
        &["… needs a whole number, found …"],
        &[],
    ),
    row(
        K::OutOfRange,
        "out_of_range",
        Running,
        M1,
        &["position … is outside 1..N"],
        &[],
    ),
    row(
        K::MissingKey,
        "missing_key",
        Running,
        M1,
        &["key not found: …"],
        &["test with: … contains …"],
    ),
    row(
        K::EmptyCollection,
        "empty_collection",
        Running,
        M1,
        &["… of an empty list"],
        &[],
    ),
    row(
        K::InvalidArgument,
        "invalid_argument",
        Running,
        M1,
        &["… needs …, found …"],
        &[],
    ),
    row(
        K::InvalidDate,
        "invalid_date",
        Running,
        M1,
        &["no such date: …"],
        &[],
    ),
    row(
        K::NoExactRoot,
        "no_exact_root",
        Running,
        M1,
        &[
            "… has no exact value",
            // A constant where a quantity's number must be a fraction.
            "the number of a quantity must be an exact fraction, found …",
            // A square root whose number is too large to factor.
            "cannot find the exact form of …: the number is too large to factor",
        ],
        &[
            "use: estimate …",
            // For the square root of a negative number.
            "a negative number has no real square root",
            // A constant where a quantity's number must be a fraction.
            "round it first: round(…)",
        ],
    ),
    row(
        K::NoMatch,
        "no_match",
        Running,
        M1,
        &["no when clause matches …"],
        &["add an otherwise clause"],
    ),
    row(
        K::CannotDecide,
        "cannot_decide",
        Running,
        Algebra,
        &["cannot decide whether …"],
        &["give the symbols values with: with"],
    ),
    row(
        K::SymbolsLeft,
        "symbols_left",
        Running,
        Algebra,
        &["… still contains the symbol …"],
        &["give it a value with: with … = …"],
    ),
    row(
        K::TooManyCases,
        "too_many_cases",
        Running,
        M1,
        &["N cases is more than the budget of M steps"],
        &["narrow the ranges or add a condition"],
    ),
    row(
        K::CannotEstimate,
        "cannot_estimate",
        Running,
        M2,
        &[
            "cannot fix … digits of …",
            // Bounds that straddle one digit boundary.
            "cannot fix … digits of …, which is too close to …",
        ],
        &[
            "ask for fewer digits",
            // When fewer digits meet the same boundary.
            "write it in exact form, or use round(…, N)",
        ],
    ),
    // The message is the first entry, then at most one of the endings
    // appended directly: the innermost `repeat`, `search` or enumeration in
    // which the budget ran out. With no such form, the first entry stands
    // alone. A count of one is singular: `1 state seen`, `1 case tried`.
    no_place(row(
        K::OutOfSteps,
        "out_of_steps",
        Running,
        M1,
        &[
            "step budget used up after N steps",
            " in repeat, round K",
            " in search, N states seen",
            " in find, N cases tried",
            " in count, N cases tried",
            " in all, N cases tried",
            " in some, N cases tried",
            " in prove, N cases tried",
        ],
        &[],
    )),
    no_place(row(
        K::OutOfMemory,
        "out_of_memory",
        Running,
        M1,
        &["memory budget of N bytes used up"],
        &[],
    )),
    row(
        K::TooDeepCalls,
        "too_deep_calls",
        Running,
        M1,
        // The count's stop; the stack guard's stop.
        &[
            "calls nested deeper than N",
            "calls nested deeper than the stack allows",
        ],
        &[],
    ),
    row(
        K::NumberTooLarge,
        "number_too_large",
        Running,
        M1,
        &["result would have more than N digits"],
        &[],
    ),
    row(
        K::ToolFailed,
        "tool_failed",
        Running,
        M3,
        &["tool … failed: …"],
        &[],
    ),
    row(
        K::ToolWrongResult,
        "tool_wrong_result",
        Running,
        M3,
        &[
            "tool … returned …, expected …",
            // For text with a control character other than a line feed or a tab.
            "tool … returned text with a control character",
        ],
        &[],
    ),
    no_place(row(
        K::OutOfToolCalls,
        "out_of_tool_calls",
        Running,
        M3,
        &["tool call budget of N used up"],
        &[],
    )),
    no_place(row(
        K::Internal,
        "internal",
        Running,
        M1,
        &["internal error"],
        &["please report this program"],
    )),
];

/// Something that is not part of the language and is recognised only to give
/// a hint. The program is rejected with the error `slip`.
#[derive(Clone, Copy, Debug)]
pub struct Slip {
    /// What the program wrote, as grammar.md section 2.8 shows it.
    pub written: &'static [&'static str],
    /// The hint.
    pub hint: &'static str,
}

/// The slips, in the order of grammar.md section 2.8.
pub static SLIPS: &[Slip] = &[
    Slip {
        written: &["=="],
        hint: "use = to compare",
    },
    Slip {
        written: &["&&", "||"],
        hint: "use and, or",
    },
    // Only when not followed by `=`.
    Slip {
        written: &["!"],
        hint: "use not",
    },
    Slip {
        written: &["**"],
        hint: "use ^",
    },
    // Directly between two operands; anywhere else `--` starts a comment.
    Slip {
        written: &["--"],
        hint: "write 5 - -3, or put a space before -- to start a comment",
    },
    // Anywhere except as the last character of a number.
    Slip {
        written: &["%"],
        hint: "use mod",
    },
    Slip {
        written: &["'text'"],
        hint: "use double quotes",
    },
    // Anywhere outside text and comments.
    Slip {
        written: &[";"],
        hint: "statements need no terminator",
    },
    // `is` followed by `in` in an expression; found by the parser.
    Slip {
        written: &["x is in xs"],
        hint: "write: xs contains x",
    },
    Slip {
        written: &["$", "€", "£"],
        hint: "use the currency code after the number: 5 USD",
    },
    Slip {
        written: &["°"],
        hint: "use degC, degF",
    },
    // The forms of other languages. A `…` is filled from the program.
    // `%` after a name or `)` with no operand after it.
    Slip {
        written: &["x%"],
        hint: "for a percentage write: … / 100",
    },
    // `%` after a number and a space.
    Slip {
        written: &["15 %"],
        hint: "write …%",
    },
    Slip {
        written: &["in %"],
        hint: "to show a percentage multiply by 100",
    },
    Slip {
        written: &["//"],
        hint: "use div; a comment starts with --",
    },
    Slip {
        written: &["#"],
        hint: "a comment starts with --",
    },
    Slip {
        written: &["..."],
        hint: "write a range with two points: …",
    },
    // Found by the parser, at a `NAME` that is an error where it stands.
    Slip {
        written: &["elif"],
        hint: "write: else if",
    },
];

/// A function name of another language, and the hint that gives the Veri
/// form (output.md section 5, "Checking the program"). It is consulted
/// before the nearest spelling, for `unknown_function`, and for `mod` and
/// `div` written as calls, which the parser reports.
#[derive(Clone, Copy, Debug)]
pub struct FunctionAlias {
    /// The names, as the program writes them.
    pub written: &'static [&'static str],
    /// The hint. A `…` is filled from the call: for `range`, the range.
    pub hint: &'static str,
}

/// The function names of other languages, in the order of output.md.
pub static FUNCTION_ALIASES: &[FunctionAlias] = &[
    FunctionAlias {
        written: &["len", "size"],
        hint: "did you mean: length",
    },
    FunctionAlias {
        written: &["str", "string"],
        hint: "did you mean: text",
    },
    FunctionAlias {
        written: &["int", "float", "num"],
        hint: "did you mean: number",
    },
    FunctionAlias {
        written: &["ceil"],
        hint: "did you mean: ceiling",
    },
    FunctionAlias {
        written: &["avg", "average"],
        hint: "did you mean: mean",
    },
    FunctionAlias {
        written: &["index", "index_of", "find_index"],
        hint: "did you mean: position",
    },
    FunctionAlias {
        written: &["pow"],
        hint: "write a ^ b",
    },
    FunctionAlias {
        written: &["mod"],
        hint: "mod is an operator: a mod b",
    },
    FunctionAlias {
        written: &["div"],
        hint: "div is an operator: a div b",
    },
    FunctionAlias {
        written: &["append", "concat"],
        hint: "join two lists with +",
    },
    FunctionAlias {
        written: &["map", "filter"],
        hint: "write [expr for x in xs where condition]",
    },
    FunctionAlias {
        written: &["print", "return"],
        hint: "use answer",
    },
    FunctionAlias {
        written: &["substring", "slice"],
        hint: "write [get(xs, i) for i in a..b]",
    },
    FunctionAlias {
        written: &["range"],
        hint: "write …; a range includes both ends",
    },
];

impl FunctionAlias {
    /// The hint with its places filled in order.
    pub fn filled(&self, fills: &[&str]) -> String {
        fill(self.hint, fills)
    }
}

/// The alias row for the function name `name`, if there is one.
pub fn function_alias(name: &str) -> Option<&'static FunctionAlias> {
    FUNCTION_ALIASES
        .iter()
        .find(|row| row.written.contains(&name))
}

/// Characters beyond ASCII that stand for an operator or a value, with the
/// plain form the hint `write … instead` of `unexpected_character` gives.
pub static PLAIN_FORMS: &[(char, &str)] = &[
    ('≤', "<="),
    ('≥', ">="),
    ('≠', "!="),
    ('×', "*"),
    ('÷', "/"),
    ('−', "-"),
    ('²', "^2"),
    ('³', "^3"),
    ('√', "sqrt(…)"),
    ('π', "pi"),
    ('“', "\""),
    ('”', "\""),
    ('‘', "\""),
    ('’', "\""),
];

// ---------------------------------------------------------------------------
// Diagnostic: one error, built from the tables above.
// ---------------------------------------------------------------------------

use super::span::Span;

/// One error: what is wrong, where, and at most one hint.
///
/// Messages and hints are always built from the templates in [`ERRORS`] and
/// [`SLIPS`]; no other file spells one out. A template marks each place where
/// something from the program goes with `…`, or with one of the capital
/// letters `N`, `M`, `K`, `L` standing alone (a number: `N steps`, `line L`).
/// The fill-ins replace those places in order. When a letter is filled with
/// `1` and the next word ends in `s`, that `s` is dropped: `1 argument`,
/// `1 case tried`.
///
/// ```
/// use verilang_core::syntax::{Diagnostic, ErrorKind, Span};
/// let span = Span::new(28, 33);
/// // The first message and the first hint of the kind, filled in.
/// let d = Diagnostic::at(ErrorKind::UnknownName, span, &["paied"]).hint(0, &["paid"]);
/// assert_eq!(d.message, "unknown name: paied");
/// assert_eq!(d.suggestion.as_deref(), Some("did you mean: paid"));
/// // Another message of the kind: the second one of `expected`.
/// let d = Diagnostic::at(ErrorKind::Expected, span, &[]).message(1, &["2.5"]);
/// assert_eq!(d.message, "expected a whole number, found 2.5");
/// // A kind with no place, and an ending appended to the message.
/// let d = Diagnostic::nowhere(ErrorKind::OutOfSteps, &["100"]).append(3, &["1"]);
/// assert_eq!(d.message, "step budget used up after 100 steps in find, 1 case tried");
/// assert_eq!(d.render(""), "error\n  step budget used up after 100 steps in find, 1 case tried");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Where the error is; `None` for a kind with no place, which prints
    /// `error` alone.
    pub span: Option<Span>,
    /// The kind.
    pub kind: ErrorKind,
    /// What is wrong, filled in: `unknown name: paied`.
    pub message: String,
    /// The hint line, filled in: `did you mean: paid`.
    pub suggestion: Option<String>,
}

impl Diagnostic {
    /// An error of `kind` with its first message filled from `fills`. The
    /// span is dropped for a kind with no place.
    pub fn new(kind: ErrorKind, span: Option<Span>, fills: &[&str]) -> Diagnostic {
        let info = kind.info();
        Diagnostic {
            span: if info.has_place { span } else { None },
            kind,
            message: info
                .messages
                .first()
                .map_or_else(String::new, |t| fill(t, fills)),
            suggestion: None,
        }
    }

    /// An error of `kind` at `span`, with its first message filled from `fills`.
    pub fn at(kind: ErrorKind, span: Span, fills: &[&str]) -> Diagnostic {
        Diagnostic::new(kind, Some(span), fills)
    }

    /// An error of `kind` with no place, with its first message filled from
    /// `fills`.
    pub fn nowhere(kind: ErrorKind, fills: &[&str]) -> Diagnostic {
        Diagnostic::new(kind, None, fills)
    }

    /// Uses the kind's message number `n` (from 0) instead, filled from
    /// `fills`. A number with no message leaves the message as it was.
    pub fn message(mut self, n: usize, fills: &[&str]) -> Diagnostic {
        if let Some(template) = self.kind.info().messages.get(n) {
            self.message = fill(template, fills);
        }
        self
    }

    /// Appends the kind's message number `n`, filled from `fills`, to the
    /// message: the endings of `out_of_steps`, `" in find, N cases tried"`.
    pub fn append(mut self, n: usize, fills: &[&str]) -> Diagnostic {
        if let Some(template) = self.kind.info().messages.get(n) {
            self.message.push_str(&fill(template, fills));
        }
        self
    }

    /// Gives the kind's hint number `n` (from 0), filled from `fills`. A
    /// number with no hint leaves the hint as it was.
    pub fn hint(mut self, n: usize, fills: &[&str]) -> Diagnostic {
        if let Some(template) = self.kind.info().hints.get(n) {
            self.suggestion = Some(fill(template, fills));
        }
        self
    }

    /// Gives a hint held in another table: the unit table's hints for the
    /// names of units.md section 8. Never a text written out at the call.
    pub fn hint_text(mut self, text: impl Into<String>) -> Diagnostic {
        self.suggestion = Some(text.into());
        self
    }

    /// The error `slip` at `span`: `written` is what the program wrote, put in
    /// the message, and `slip` names the row of [`SLIPS`] whose hint is given,
    /// by one of its `written` entries (`"=="`, `"x is in xs"`, `"'text'"`).
    ///
    /// ```
    /// use verilang_core::syntax::{Diagnostic, Span};
    /// let d = Diagnostic::slip(Span::new(8, 13), "x is in xs", "is in");
    /// assert_eq!(d.message, "is in is not part of the language");
    /// assert_eq!(d.suggestion.as_deref(), Some("write: xs contains x"));
    /// ```
    pub fn slip(span: Span, slip: &str, written: &str) -> Diagnostic {
        Diagnostic::slip_filled(span, slip, written, &[])
    }

    /// As [`Diagnostic::slip`], with the places of the hint filled from
    /// `fills`.
    pub fn slip_filled(span: Span, slip: &str, written: &str, fills: &[&str]) -> Diagnostic {
        let hint = SLIPS
            .iter()
            .find(|row| row.written.contains(&slip))
            .map(|row| fill(row.hint, fills));
        Diagnostic {
            suggestion: hint,
            ..Diagnostic::at(ErrorKind::Slip, span, &[written])
        }
    }

    /// The error as printed: at most three lines, with no line feed at the
    /// end (output.md section 5, "Errors").
    ///
    /// ```text
    /// error at line 2, column 13
    ///   unknown name: paied
    ///   did you mean: paid
    /// ```
    ///
    /// `source` is the program text the span points into; see
    /// [`line_column`](super::span::line_column) for how lines and columns are
    /// counted.
    pub fn render(&self, source: &str) -> String {
        let mut out = match self.span {
            Some(span) => {
                let (line, column) = span.line_column(source);
                format!("error at line {line}, column {column}")
            }
            None => "error".to_string(),
        };
        out.push_str("\n  ");
        out.push_str(&self.message);
        if let Some(hint) = &self.suggestion {
            out.push_str("\n  ");
            out.push_str(hint);
        }
        out
    }
}

impl core::fmt::Display for Diagnostic {
    /// The message alone, with the hint after ` - ` when there is one; the
    /// place needs the program text, which [`Diagnostic::render`] takes.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.message)?;
        if let Some(hint) = &self.suggestion {
            write!(f, " - {hint}")?;
        }
        Ok(())
    }
}

/// The letters that stand for a number in a template, when they stand alone.
const NUMBER_LETTERS: &[char] = &['N', 'M', 'K', 'L'];

/// A template with its places filled in order; see [`Diagnostic`]. A place
/// with no fill-in left is kept as written.
fn fill(template: &str, fills: &[&str]) -> String {
    let chars: Vec<char> = template.chars().collect();
    let mut out = String::with_capacity(template.len());
    let mut fills = fills.iter();
    let mut skip: Option<usize> = None;
    for (at, &c) in chars.iter().enumerate() {
        if skip == Some(at) {
            continue;
        }
        if !is_place(&chars, at) {
            out.push(c);
            continue;
        }
        match fills.next() {
            Some(value) => {
                out.push_str(value);
                if c != '…' && *value == "1" {
                    skip = plural_s(&chars, at + 1);
                }
            }
            None => out.push(c),
        }
    }
    out
}

/// True when the character at `at` is a place to fill: `…`, or one of
/// [`NUMBER_LETTERS`] with no letter or digit on either side.
fn is_place(chars: &[char], at: usize) -> bool {
    let Some(&c) = chars.get(at) else {
        return false;
    };
    if c == '…' {
        return true;
    }
    let near = |i: Option<usize>| {
        i.and_then(|i| chars.get(i))
            .is_some_and(|n| n.is_ascii_alphanumeric())
    };
    NUMBER_LETTERS.contains(&c) && !near(at.checked_sub(1)) && !near(at.checked_add(1))
}

/// When `chars` has, from `from`, a space and then a word ending in `s`, the
/// position of that `s`.
fn plural_s(chars: &[char], from: usize) -> Option<usize> {
    if chars.get(from) != Some(&' ') {
        return None;
    }
    let start = from + 1;
    let mut end = start;
    while chars.get(end).is_some_and(|c| c.is_ascii_alphabetic()) {
        end += 1;
    }
    let last = end.checked_sub(1)?;
    (end > start + 1 && chars.get(last) == Some(&'s')).then_some(last)
}
/// The restricted Damerau–Levenshtein distance between two texts, counted in
/// Unicode scalar values: the fewest insertions, deletions, substitutions and
/// swaps of two neighbouring characters that turn one into the other, where
/// no character is edited twice (optimal string alignment).
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    osa(&a, &b, usize::MAX)
}

/// The distance of [`edit_distance`] when it is at most `limit`, computed
/// only in the band of width `limit` around the diagonal; `limit + 1` when it
/// is more. Saturates rather than overflowing.
fn osa(a: &[char], b: &[char], limit: usize) -> usize {
    let cap = limit.saturating_add(1);
    if a.len().abs_diff(b.len()) > limit {
        return cap;
    }
    let width = b.len() + 1;
    let mut two_back = vec![cap; width];
    let mut one_back: Vec<usize> = (0..width).map(|j| j.min(cap)).collect();
    let mut current = vec![cap; width];
    for i in 1..=a.len() {
        let lo = i.saturating_sub(limit).max(1);
        let hi = i.saturating_add(limit).min(b.len());
        // Only the band and one cell on each side of it are ever read, so
        // only those are reset: the time is that of the band, not the table.
        current[0] = i.min(cap);
        if let Some(cell) = current.get_mut(lo - 1).filter(|_| lo > 1) {
            *cell = cap;
        }
        if let Some(cell) = current.get_mut(hi.saturating_add(1)) {
            *cell = cap;
        }
        for j in lo..=hi {
            let (ca, cb) = (a[i - 1], b[j - 1]);
            let cost = usize::from(ca != cb);
            let mut best = one_back[j - 1].saturating_add(cost);
            best = best.min(one_back[j].saturating_add(1));
            best = best.min(current[j - 1].saturating_add(1));
            if i > 1 && j > 1 && ca == b[j - 2] && a[i - 2] == cb {
                best = best.min(two_back[j - 2].saturating_add(1));
            }
            current[j] = best.min(cap);
        }
        core::mem::swap(&mut two_back, &mut one_back);
        core::mem::swap(&mut one_back, &mut current);
    }
    one_back.get(b.len()).copied().unwrap_or(cap).min(cap)
}

/// The greatest edit distance at which [`nearest`] offers a name.
pub const NEAREST_LIMIT: usize = 2;

/// The candidate nearest to `written` by [`edit_distance`], if one is within
/// [`NEAREST_LIMIT`]. A tie goes to the candidate given first, so give the
/// candidates in declaration order. A candidate equal to `written` is never
/// offered.
///
/// ```
/// use verilang_core::syntax::nearest;
/// assert_eq!(nearest("paied", ["total", "paid", "pained"]), Some("paid"));
/// assert_eq!(nearest("x", ["abc"]), None);
/// ```
pub fn nearest<'a>(
    written: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    nearest_within(written, candidates, NEAREST_LIMIT)
}

/// The written length from which [`nearest_spelling`] allows two edits.
pub const LONG_SPELLING: usize = 6;

/// As [`nearest`], for function names and unit spellings, where a short
/// word is near too many others: within edit distance 1, or 2 when
/// `written` has at least `LONG_SPELLING` characters.
///
/// ```
/// use verilang_core::syntax::nearest_spelling;
/// assert_eq!(nearest_spelling("lenght", ["min", "length"]), Some("length"));
/// assert_eq!(nearest_spelling("len", ["min"]), None);
/// assert_eq!(nearest_spelling("mx", ["max"]), Some("max"));
/// ```
pub fn nearest_spelling<'a>(
    written: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let limit = if written.chars().count() >= LONG_SPELLING {
        2
    } else {
        1
    };
    nearest_within(written, candidates, limit)
}

/// [`nearest`] with the greatest distance `limit`.
fn nearest_within<'a>(
    written: &str,
    candidates: impl IntoIterator<Item = &'a str>,
    limit: usize,
) -> Option<&'a str> {
    let written: Vec<char> = written.chars().collect();
    let mut best: Option<(usize, &'a str)> = None;
    let mut chars = Vec::new();
    for candidate in candidates {
        chars.clear();
        chars.extend(candidate.chars());
        if chars == written {
            continue;
        }
        // A later candidate must be strictly nearer to replace the best.
        let limit = best.map_or(limit, |(d, _)| d.saturating_sub(1));
        let distance = osa(&written, &chars, limit);
        if distance <= limit {
            best = Some((distance, candidate));
        }
    }
    best.map(|(_, name)| name)
}

/// The lower-case-with-underscores form of a name, for the hint of
/// `bad_name`: `myVar` gives `my_var`, `HTTPServer` gives `http_server`.
///
/// An underscore goes before a capital letter that follows a lower-case
/// letter or a digit, and before a capital that follows a capital and is
/// followed by a lower-case letter; then every letter is made lower case.
pub fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            let before = chars.get(i - 1).copied().unwrap_or('_');
            let after = chars.get(i + 1).copied();
            let starts_word = before.is_ascii_lowercase()
                || before.is_ascii_digit()
                || (before.is_ascii_uppercase() && after.is_some_and(|a| a.is_ascii_lowercase()));
            if starts_word {
                out.push('_');
            }
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

// ---------------------------------------------------------------------------
// The things a reading error expects.
// ---------------------------------------------------------------------------

/// A thing the parser expects, or finds, that is not one token. Its short
/// fixed phrase fills a `…` of `expected …, found …` (implementation-guide.md
/// section 5.3, "Diagnostics"). A token that is expected or found is shown as
/// written instead: `expected then, found x`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Expectation {
    /// A `NAME`.
    Name,
    /// A `TYPE_NAME`.
    TypeName,
    /// A unit spelling.
    Unit,
    /// An expression.
    Expression,
    /// A type.
    Type,
    /// The pattern of a `when` clause.
    Pattern,
    /// A `NUMBER`.
    Number,
    /// One of the comparisons of a relation.
    Comparison,
    /// Nothing more in the statement: a statement keyword or the end.
    EndOfStatement,
    /// What is found after the last token.
    EndOfProgram,
    /// Two things, either of which would do: `, or )`.
    Either,
}

/// The phrases of [`Expectation`], one row per variant, in its order.
pub static EXPECTATIONS: &[(Expectation, &str)] = &[
    (Expectation::Name, "a name"),
    (Expectation::TypeName, "a type name"),
    (Expectation::Unit, "a unit"),
    (Expectation::Expression, "an expression"),
    (Expectation::Type, "a type"),
    (Expectation::Pattern, "a pattern"),
    (Expectation::Number, "a number"),
    (Expectation::Comparison, "a comparison"),
    (Expectation::EndOfStatement, "the end of the statement"),
    (Expectation::EndOfProgram, "the end of the program"),
    (Expectation::Either, "… or …"),
];

impl Expectation {
    /// The phrase, with `…` where [`Expectation::Either`] takes its two
    /// things.
    pub fn phrase(self) -> &'static str {
        EXPECTATIONS
            .iter()
            .find(|(e, _)| *e == self)
            .map_or("", |(_, phrase)| phrase)
    }

    /// The phrase with its places filled in order.
    pub fn filled(self, fills: &[&str]) -> String {
        fill(self.phrase(), fills)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_row_is_at_the_position_of_its_kind() {
        assert_eq!(ERRORS.len(), ErrorKind::Internal as usize + 1);
        for (at, row) in ERRORS.iter().enumerate() {
            assert_eq!(
                row.kind as usize, at,
                "row {at} ({}) is out of place",
                row.name
            );
            assert_eq!(row.kind.info().name, row.name);
            assert_eq!(row.kind.name(), row.name);
            assert_eq!(ErrorKind::from_name(row.name), Some(row.kind));
        }
        assert_eq!(ErrorKind::from_name("no_such_kind"), None);
    }

    #[test]
    fn no_name_occurs_twice() {
        for (at, row) in ERRORS.iter().enumerate() {
            for other in &ERRORS[at + 1..] {
                assert_ne!(row.name, other.name, "the name {} occurs twice", row.name);
            }
        }
    }

    #[test]
    fn the_phases_come_in_order() {
        let order = |phase: Phase| match phase {
            Phase::Reading => 0,
            Phase::Checking => 1,
            Phase::Running => 2,
        };
        for pair in ERRORS.windows(2) {
            assert!(
                order(pair[0].phase) <= order(pair[1].phase),
                "{} comes after {}",
                pair[1].name,
                pair[0].name
            );
        }
    }

    // -- Diagnostic --------------------------------------------------------

    use crate::testkit::{Rng, property};

    #[test]
    fn fill_replaces_places_in_order() {
        assert_eq!(fill("unknown name: …", &["paied"]), "unknown name: paied");
        assert_eq!(fill("… has no field …", &["s", "b"]), "s has no field b");
        assert_eq!(fill("… has no field …", &["s"]), "s has no field …");
        assert_eq!(fill("unknown escape: \\…", &["q"]), "unknown escape: \\q");
        assert_eq!(
            fill("N cases is more than the budget of M steps", &["40", "30"]),
            "40 cases is more than the budget of 30 steps"
        );
        assert_eq!(
            fill("position … is outside 1..N", &["5", "3"]),
            "position 5 is outside 1..3"
        );
        assert_eq!(
            fill("… is already defined at line L", &["x", "1"]),
            "x is already defined at line 1"
        );
        // Letters inside words are not places.
        assert_eq!(
            fill("use delta_degC for a change in temperature", &["x"]),
            "use delta_degC for a change in temperature"
        );
        assert_eq!(
            fill("use \\\", \\\\, \\n or \\t", &["x"]),
            "use \\\", \\\\, \\n or \\t"
        );
    }

    #[test]
    fn a_count_of_one_is_singular() {
        let count = |n: usize, fills: &[&str]| {
            Diagnostic::at(ErrorKind::WrongArgumentCount, Span::at(0), &[])
                .message(n, fills)
                .message
        };
        assert_eq!(
            count(0, &["gcd", "2", "1"]),
            "gcd takes 2 arguments, found 1"
        );
        assert_eq!(
            count(0, &["sqrt", "1", "2"]),
            "sqrt takes 1 argument, found 2"
        );
        assert_eq!(
            count(1, &["round", "1", "2", "3"]),
            "round takes 1 or 2 arguments, found 3"
        );
        assert_eq!(
            count(1, &["f", "0", "1", "3"]),
            "f takes 0 or 1 argument, found 3"
        );
        assert_eq!(
            count(2, &["max", "1", "0"]),
            "max takes at least 1 argument, found 0"
        );
        let steps = Diagnostic::nowhere(ErrorKind::OutOfSteps, &["1000000"]).append(3, &["52000"]);
        assert_eq!(
            steps.message,
            "step budget used up after 1000000 steps in find, 52000 cases tried"
        );
        let steps = Diagnostic::nowhere(ErrorKind::OutOfSteps, &["10"]).append(2, &["1"]);
        assert_eq!(
            steps.message,
            "step budget used up after 10 steps in search, 1 state seen"
        );
        let steps = Diagnostic::nowhere(ErrorKind::OutOfSteps, &["10"]).append(1, &["1"]);
        assert_eq!(
            steps.message,
            "step budget used up after 10 steps in repeat, round 1"
        );
    }

    #[test]
    fn every_template_can_be_built() {
        for row in ERRORS {
            for (n, template) in row.messages.iter().enumerate() {
                let d = Diagnostic::at(row.kind, Span::at(0), &[]).message(n, &[]);
                assert_eq!(d.message, *template, "{}", row.name);
            }
            for (n, template) in row.hints.iter().enumerate() {
                let d = Diagnostic::at(row.kind, Span::at(0), &[]).hint(n, &[]);
                assert_eq!(d.suggestion.as_deref(), Some(*template), "{}", row.name);
            }
            let d = Diagnostic::at(row.kind, Span::at(0), &[]);
            assert_eq!(d.span.is_some(), row.has_place, "{}", row.name);
            // A number with no template changes nothing.
            let same = d.clone().message(99, &[]).hint(99, &[]).append(99, &[]);
            assert_eq!(same, d);
        }
        for slip in SLIPS {
            for written in slip.written {
                let d = Diagnostic::slip(Span::at(0), written, written);
                assert_eq!(d.kind, ErrorKind::Slip);
                assert_eq!(d.message, format!("{written} is not part of the language"));
                assert_eq!(d.suggestion.as_deref(), Some(slip.hint));
            }
        }
    }

    #[test]
    fn rendering() {
        let source = "let paid = 3 * 9\nanswer 30 - paied";
        let d = Diagnostic::at(ErrorKind::UnknownName, Span::new(29, 34), &["paied"])
            .hint(0, &["paid"]);
        assert_eq!(
            d.render(source),
            "error at line 2, column 13\n  unknown name: paied\n  did you mean: paid"
        );
        let d = Diagnostic::nowhere(ErrorKind::NoOutput, &[]).hint(0, &[]);
        assert_eq!(
            d.render(""),
            "error\n  nothing to report\n  add an answer, check or prove"
        );
        // A kind with no place drops a span given to it.
        let d = Diagnostic::at(ErrorKind::Internal, Span::at(3), &[]);
        assert_eq!(d.render("abcd"), "error\n  internal error");
        // A span past the end of the text counts as the end.
        let d = Diagnostic::at(ErrorKind::DivisionByZero, Span::at(99), &[]);
        assert_eq!(
            d.render("ab\ncd"),
            "error at line 2, column 3\n  division by zero"
        );
        let d = Diagnostic::at(ErrorKind::Expected, Span::at(0), &[])
            .message(2, &["check"])
            .hint(0, &[]);
        assert_eq!(
            d.render("x"),
            "error at line 1, column 1\n  expected all, found check\n  use check for a claim about given values"
        );
        let d = Diagnostic::at(ErrorKind::UnknownUnit, Span::at(0), &["gallon"])
            .hint_text("from the unit table");
        assert_eq!(d.suggestion.as_deref(), Some("from the unit table"));
        assert_eq!(d.to_string(), "unknown unit: gallon - from the unit table");
    }

    /// The textbook recurrence over the whole table.
    fn slow_distance(a: &str, b: &str) -> usize {
        let a: Vec<char> = a.chars().collect();
        let b: Vec<char> = b.chars().collect();
        let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
        for (i, row) in d.iter_mut().enumerate() {
            row[0] = i;
        }
        for (j, cell) in d[0].iter_mut().enumerate() {
            *cell = j;
        }
        for i in 1..=a.len() {
            for j in 1..=b.len() {
                let cost = usize::from(a[i - 1] != b[j - 1]);
                let mut v = (d[i - 1][j] + 1)
                    .min(d[i][j - 1] + 1)
                    .min(d[i - 1][j - 1] + cost);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    v = v.min(d[i - 2][j - 2] + 1);
                }
                d[i][j] = v;
            }
        }
        d[a.len()][b.len()]
    }

    fn short_word(rng: &mut Rng) -> String {
        let alphabet = ['a', 'b', 'c', '_', 'é'];
        let len = rng.index(12);
        (0..len).map(|_| *rng.pick(&alphabet)).collect()
    }

    #[test]
    fn edit_distance_matches_the_slow_version() {
        assert_eq!(edit_distance("", ""), 0);
        assert_eq!(edit_distance("abc", ""), 3);
        assert_eq!(edit_distance("paid", "paied"), 1);
        assert_eq!(edit_distance("ab", "ba"), 1);
        // Restricted: no character is edited twice.
        assert_eq!(edit_distance("ca", "abc"), 3);
        property("osa", 21, 5000, |rng| {
            let a = short_word(rng);
            let b = if rng.chance(1, 2) {
                // A few edits of `a`.
                let mut chars: Vec<char> = a.chars().collect();
                for _ in 0..rng.below(4) {
                    match rng.below(4) {
                        0 if !chars.is_empty() => {
                            let i = rng.index(chars.len());
                            chars.remove(i);
                        }
                        1 => {
                            let i = rng.index(chars.len() + 1);
                            chars.insert(i, 'x');
                        }
                        2 if chars.len() > 1 => {
                            let i = rng.index(chars.len() - 1);
                            chars.swap(i, i + 1);
                        }
                        _ if !chars.is_empty() => {
                            let i = rng.index(chars.len());
                            chars[i] = 'b';
                        }
                        _ => {}
                    }
                }
                chars.into_iter().collect()
            } else {
                short_word(rng)
            };
            let slow = slow_distance(&a, &b);
            if edit_distance(&a, &b) != slow {
                return Err(format!("{a:?} {b:?}: {} != {slow}", edit_distance(&a, &b)));
            }
            let ac: Vec<char> = a.chars().collect();
            let bc: Vec<char> = b.chars().collect();
            for limit in 0..4 {
                let banded = osa(&ac, &bc, limit);
                if banded != slow.min(limit + 1) {
                    return Err(format!("{a:?} {b:?} limit {limit}: {banded} != {slow}"));
                }
            }
            Ok(())
        });
    }

    #[test]
    fn nearest_takes_the_first_of_the_closest() {
        assert_eq!(nearest("paied", ["paid"]), Some("paid"));
        assert_eq!(nearest("totl", ["tot", "total"]), Some("tot"));
        assert_eq!(nearest("ab", ["xy", "ba", "abc"]), Some("ba"));
        assert_eq!(nearest("abcd", ["ab", "abc"]), Some("abc"));
        assert_eq!(nearest("x", ["x"]), None);
        assert_eq!(nearest("x", ["x", "y"]), Some("y"));
        assert_eq!(nearest("abcdef", ["uvwxyz"]), None);
        assert_eq!(nearest("a", std::iter::empty()), None);
        let long = "a".repeat(100_000);
        let other = format!("{long}bb");
        assert_eq!(nearest(&long, [other.as_str()]), Some(other.as_str()));
        property("nearest", 22, 2000, |rng| {
            let written = short_word(rng);
            let candidates: Vec<String> = (0..rng.index(6)).map(|_| short_word(rng)).collect();
            let expected = candidates
                .iter()
                .filter(|c| **c != written)
                .map(|c| (slow_distance(&written, c), c.as_str()))
                .filter(|(d, _)| *d <= NEAREST_LIMIT)
                .min_by_key(|(d, _)| *d)
                .map(|(_, c)| c);
            let got = nearest(&written, candidates.iter().map(String::as_str));
            if got != expected {
                return Err(format!(
                    "{written:?} {candidates:?}: {got:?} != {expected:?}"
                ));
            }
            Ok(())
        });
    }

    #[test]
    fn nearest_spelling_allows_two_edits_only_for_long_words() {
        // `len` is two edits from `min`, and `tsp` from `t`.
        assert_eq!(nearest_spelling("len", ["min", "max"]), None);
        assert_eq!(nearest_spelling("tsp", ["t"]), None);
        assert_eq!(nearest_spelling("kmm", ["km"]), Some("km"));
        assert_eq!(nearest_spelling("lenght", ["length"]), Some("length"));
        assert_eq!(nearest_spelling("lengthh", ["lngth"]), Some("lngth"));
        assert_eq!(nearest_spelling("summ", ["sum"]), Some("sum"));
        assert_eq!(nearest_spelling("sum", ["sum"]), None);
    }

    #[test]
    fn every_alias_and_plain_form_is_filled_as_written() {
        for alias in FUNCTION_ALIASES {
            assert!(!alias.written.is_empty(), "{}", alias.hint);
            assert_eq!(alias.filled(&[]), alias.hint);
            for name in alias.written {
                assert_eq!(function_alias(name).map(|a| a.hint), Some(alias.hint));
            }
        }
        assert_eq!(
            function_alias("range")
                .map(|a| a.filled(&["1..9"]))
                .as_deref(),
            Some("write 1..9; a range includes both ends")
        );
        for (c, plain) in PLAIN_FORMS {
            assert!(!c.is_ascii() && !plain.is_empty(), "{c}");
        }
        let d = Diagnostic::slip_filled(Span::at(0), "x%", "%", &["rate"]);
        assert_eq!(d.message, "% is not part of the language");
        assert_eq!(
            d.suggestion.as_deref(),
            Some("for a percentage write: rate / 100")
        );
    }

    #[test]
    fn snake_case_for_bad_name() {
        assert_eq!(snake_case("myVar"), "my_var");
        assert_eq!(snake_case("HTTPServer"), "http_server");
        assert_eq!(snake_case("degC"), "deg_c");
        assert_eq!(snake_case("Foo"), "foo");
        assert_eq!(snake_case("a_B"), "a_b");
        assert_eq!(snake_case("x2Y"), "x2_y");
        assert_eq!(snake_case("myVAR"), "my_var");
        assert_eq!(snake_case("plain"), "plain");
        let d = Diagnostic::at(ErrorKind::BadName, Span::at(4), &["myVar"])
            .hint(0, &[&snake_case("myVar")]);
        assert_eq!(
            d.render("let myVar = 1"),
            "error at line 1, column 5\n  names are lower case with underscores: myVar\n  did you mean: my_var"
        );
    }
}

//! The error kinds, their fixed wording, and the slips.
//!
//! The kinds, messages and hints are those of output.md section 5, "Errors",
//! and the slips are those of grammar.md section 2.8, "Slips". This file
//! holds them as tables and nothing else spells them out. A test in
//! `verilang-cli/tests/doc_tables` compares the tables with the documents.

/// The milestone or algebra stage that delivers a part of the language.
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
    /// Algebra stage A1.
    StageA1,
    /// Algebra stage A2.
    StageA2,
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

use Delivery::{Milestone1 as M1, Milestone2 as M2, Milestone3 as M3, StageA1 as A1};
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
        &[],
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
        // After `prove`.
        &["use check for a claim about given values"],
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
        // When one fits.
        &["did you mean: let …", "did you mean: answer …"],
    ),
    row(
        K::SideBySide,
        "side_by_side",
        Reading,
        M1,
        &["two values side by side: … …"],
        &["add an operator, or brackets for a call"],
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
        // The first that applies: before `offset(`; after a bare number;
        // otherwise.
        &[
            "to change the offset write: at_offset(…, offset(…))",
            "for inches write: … inch",
            "to test membership write: … contains …",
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
        &["did you mean: …"],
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
        &["add brackets: (…) / …"],
    ),
    row(
        K::WrongType,
        "wrong_type",
        Checking,
        M1,
        &["expected …, found …"],
        &[],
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
        &["… has no exact value"],
        &[
            "use: estimate …",
            // For the square root of a negative number.
            "a negative number has no real square root",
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
        A1,
        &["cannot decide whether …"],
        &["give the symbols values with: with"],
    ),
    row(
        K::SymbolsLeft,
        "symbols_left",
        Running,
        A1,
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
        &["cannot fix … digits of …"],
        &["ask for fewer digits"],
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
        &["calls nested deeper than N"],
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
];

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
}

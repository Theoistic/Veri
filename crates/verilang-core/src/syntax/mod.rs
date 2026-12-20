//! Text to syntax tree and back.
//!
//! Imports nothing except the leaf module `unicode`. Number literals stay as
//! digit text in the tree, so the parser, the printer and the grammar export
//! are free of everything else.

pub mod ast;
mod diag;
mod grammar;
mod keyword;
mod lexer;
mod parser;
mod printer;
mod span;
mod token;

pub use diag::{Delivery, ERRORS, ErrorInfo, ErrorKind, Phase, SLIPS, Slip};
pub use diag::{Diagnostic, NEAREST_LIMIT, edit_distance, nearest, snake_case};
pub use diag::{EXPECTATIONS, Expectation};
pub use diag::{FUNCTION_ALIASES, FunctionAlias, PLAIN_FORMS, function_alias, nearest_spelling};
pub use grammar::{CharSet, Grammar, Level, Rule, Term};
pub use keyword::{
    Grouping, KEYWORDS, Keyword, OPERATORS, Operator, POSITION_WORDS, SYMBOLS, WordClass,
    word_class,
};
pub use lexer::lex;
#[cfg(any(test, feature = "testkit"))]
pub(crate) use parser::FORCE_FLAT;
#[cfg(test)]
pub(crate) use parser::SECOND_READING;
pub use parser::{NESTING_LIMIT, UnitNames, parse, parse_tool_signature, parse_unit_body};
pub(crate) use printer::print_flat_prefix;
pub use printer::{
    print, print_expr, print_tool_signature, print_type, print_unit, print_unit_decl,
};
pub use span::{Span, line_column};
pub use token::{Token, TokenComment, TokenKind};

/// The name of the language, for every string a user sees.
pub const LANGUAGE_NAME: &str = "Veri";

/// The extension of a source file, without the point.
pub const FILE_EXTENSION: &str = "veri";

//! Text to syntax tree and back.
//!
//! Imports nothing except the leaf module `unicode`. Number literals stay as
//! digit text in the tree, so the parser, the printer and the grammar export
//! are free of everything else.

mod ast;
mod diag;
mod grammar;
mod keyword;
mod lexer;
mod parser;
mod printer;
mod span;
mod token;

pub use diag::{Delivery, ERRORS, ErrorInfo, ErrorKind, Phase, SLIPS, Slip};
pub use keyword::{
    Grouping, KEYWORDS, Keyword, OPERATORS, Operator, POSITION_WORDS, SYMBOLS, WordClass,
    word_class,
};

/// The name of the language, for every string a user sees.
pub const LANGUAGE_NAME: &str = "Veri";

/// The extension of a source file, without the point.
pub const FILE_EXTENSION: &str = "veri";

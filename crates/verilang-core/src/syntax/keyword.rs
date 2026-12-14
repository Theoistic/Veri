//! The keyword table, and beside it the operator table.
//!
//! This is the single source in code for grammar.md section 2.4, "Reserved
//! words", section 2.7, "Symbols", and the level table of section 4.1,
//! "Operators". The lexer, the parser and the grammar export read these
//! tables, and a test in `verilang-cli/tests/doc_tables` compares them with
//! the document.

/// The class of a reserved word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WordClass {
    /// Opens a statement and appears only at statement level.
    Statement,
    /// Opens an expression form.
    Expression,
    /// A structure word inside a statement or a form.
    Structure,
    /// An operator written as a word.
    Operator,
    /// `true` and `false`.
    Value,
    /// Algebra operation or constant.
    Algebra,
}

/// One reserved word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keyword {
    /// The word as written.
    pub word: &'static str,
    /// Its class.
    pub class: WordClass,
}

/// Shorthand for one row of `KEYWORDS`.
const fn kw(word: &'static str, class: WordClass) -> Keyword {
    Keyword { word, class }
}

/// Every reserved word, in the order of grammar.md section 2.4.
pub static KEYWORDS: &[Keyword] = &[
    kw("let", WordClass::Statement),
    kw("define", WordClass::Statement),
    kw("type", WordClass::Statement),
    kw("symbol", WordClass::Statement),
    kw("unit", WordClass::Statement),
    kw("tool", WordClass::Statement),
    kw("check", WordClass::Statement),
    kw("answer", WordClass::Statement),
    kw("prove", WordClass::Statement),
    kw("if", WordClass::Expression),
    kw("find", WordClass::Expression),
    kw("all", WordClass::Expression),
    kw("some", WordClass::Expression),
    kw("count", WordClass::Expression),
    kw("repeat", WordClass::Expression),
    kw("search", WordClass::Expression),
    kw("solve", WordClass::Expression),
    kw("differentiate", WordClass::Expression),
    kw("estimate", WordClass::Expression),
    kw("in", WordClass::Structure),
    kw("where", WordClass::Structure),
    kw("for", WordClass::Structure),
    kw("from", WordClass::Structure),
    kw("until", WordClass::Structure),
    kw("with", WordClass::Structure),
    kw("then", WordClass::Structure),
    kw("else", WordClass::Structure),
    kw("when", WordClass::Structure),
    kw("is", WordClass::Structure),
    kw("otherwise", WordClass::Structure),
    kw("gives", WordClass::Structure),
    kw("of", WordClass::Structure),
    kw("to", WordClass::Structure),
    kw("lowest", WordClass::Structure),
    kw("highest", WordClass::Structure),
    kw("and", WordClass::Operator),
    kw("or", WordClass::Operator),
    kw("not", WordClass::Operator),
    kw("implies", WordClass::Operator),
    kw("div", WordClass::Operator),
    kw("mod", WordClass::Operator),
    kw("contains", WordClass::Operator),
    kw("true", WordClass::Value),
    kw("false", WordClass::Value),
    kw("factor", WordClass::Algebra),
    kw("partial_fractions", WordClass::Algebra),
    kw("pi", WordClass::Algebra),
];

/// Words that are not reserved and are recognised only in their own position.
pub static POSITION_WORDS: &[&str] = &["digits"];

/// The class of `word` if it is reserved.
pub fn word_class(word: &str) -> Option<WordClass> {
    KEYWORDS.iter().find(|k| k.word == word).map(|k| k.class)
}

/// How the operators of one level group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grouping {
    /// `a - b - c` is `(a - b) - c`.
    Left,
    /// `a ^ b ^ c` is `a ^ (b ^ c)`.
    Right,
    /// Written before its operand.
    Prefix,
    /// A comparison that chains: `1 < x < 10`.
    Chain,
    /// Takes exactly two operands and does not repeat at its level: `..`,
    /// `!=` and `contains`.
    Once,
    /// Written after its operand: `.field`.
    Postfix,
}

/// One operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Operator {
    /// The operator as written. The minus sign has two rows: level 8 and level 10.
    pub spelling: &'static str,
    /// Its level in grammar.md section 4.1: 1 is the loosest, 12 the tightest.
    pub level: u8,
    /// How it groups.
    pub grouping: Grouping,
}

/// Every operator, from the loosest level to the tightest, and within a
/// level in the order of grammar.md section 4.1.
pub static OPERATORS: &[Operator] = &[
    op("implies", 1, Grouping::Right),
    op("or", 2, Grouping::Left),
    op("and", 3, Grouping::Left),
    op("not", 4, Grouping::Prefix),
    op("=", 5, Grouping::Chain),
    op("!=", 5, Grouping::Once),
    op("<", 5, Grouping::Chain),
    op("<=", 5, Grouping::Chain),
    op(">", 5, Grouping::Chain),
    op(">=", 5, Grouping::Chain),
    op("contains", 5, Grouping::Once),
    op("in", 6, Grouping::Left),
    op("with", 6, Grouping::Left),
    op("..", 7, Grouping::Once),
    op("+", 8, Grouping::Left),
    op("-", 8, Grouping::Left),
    op("*", 9, Grouping::Left),
    op("/", 9, Grouping::Left),
    op("div", 9, Grouping::Left),
    op("mod", 9, Grouping::Left),
    op("-", 10, Grouping::Prefix),
    op("^", 11, Grouping::Right),
    op(".", 12, Grouping::Postfix),
];

/// Shorthand for one row of `OPERATORS`.
const fn op(spelling: &'static str, level: u8, grouping: Grouping) -> Operator {
    Operator {
        spelling,
        level,
        grouping,
    }
}

/// Every symbol token, in the order of grammar.md section 2.7.
pub static SYMBOLS: &[&str] = &[
    "+", "-", "*", "/", "^", "=", "!=", "<", "<=", ">", ">=", "..", ".", ",", ":", "(", ")", "[",
    "]", "{", "}", "%",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_word_is_listed_twice() {
        for (i, a) in KEYWORDS.iter().enumerate() {
            for b in &KEYWORDS[i + 1..] {
                assert_ne!(a.word, b.word, "{} is listed twice", a.word);
            }
            assert!(
                !POSITION_WORDS.contains(&a.word),
                "{} is both reserved and a position word",
                a.word
            );
        }
    }

    #[test]
    fn no_operator_row_is_listed_twice() {
        for (i, a) in OPERATORS.iter().enumerate() {
            for b in &OPERATORS[i + 1..] {
                assert!(
                    !(a.spelling == b.spelling && a.level == b.level),
                    "{} at level {} is listed twice",
                    a.spelling,
                    a.level
                );
            }
        }
        let minus: Vec<(u8, Grouping)> = OPERATORS
            .iter()
            .filter(|o| o.spelling == "-")
            .map(|o| (o.level, o.grouping))
            .collect();
        assert_eq!(minus, [(8, Grouping::Left), (10, Grouping::Prefix)]);
    }

    #[test]
    fn levels_run_from_loosest_to_tightest() {
        assert!(OPERATORS.windows(2).all(|w| w[0].level <= w[1].level));
        assert_eq!(OPERATORS.first().map(|o| o.level), Some(1));
        assert_eq!(OPERATORS.last().map(|o| o.level), Some(12));
    }

    #[test]
    fn no_symbol_is_listed_twice() {
        for (i, a) in SYMBOLS.iter().enumerate() {
            assert!(!SYMBOLS[i + 1..].contains(a), "{a} is listed twice");
        }
    }

    #[test]
    fn word_class_answers() {
        assert_eq!(word_class("let"), Some(WordClass::Statement));
        assert_eq!(word_class("estimate"), Some(WordClass::Expression));
        assert_eq!(word_class("contains"), Some(WordClass::Operator));
        assert_eq!(word_class("pi"), Some(WordClass::Algebra));
        assert_eq!(word_class("total"), None);
        assert_eq!(word_class("e"), None);
        assert_eq!(word_class("digits"), None);
    }
}

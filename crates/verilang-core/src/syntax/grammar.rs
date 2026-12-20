//! Exports the core grammar from the keyword, operator and unit tables
//! (implementation-guide.md section 5.4).
//!
//! The grammar is held as a small data structure, [`Grammar`]: rules made of
//! sequences, alternatives, repetition, optional parts, literals, character
//! classes and references. [`Grammar::core`] builds it from `KEYWORDS`,
//! `OPERATORS` and `SYMBOLS`, following grammar.md production by production
//! for everything the tables do not decide, and lists the unit spellings it
//! is given as the alternatives of `UNIT_NAME`. Three emitters print it:
//!
//! - [`Grammar::gbnf`]: GBNF, the form used to restrict generated text
//!   (`veri grammar`);
//! - [`Grammar::ebnf`]: W3C EBNF, for documentation (`veri grammar --ebnf`);
//! - [`Grammar::textmate`]: a TextMate grammar for the VS Code extension
//!   (`veri grammar --textmate`).
//!
//! Where the exported grammar departs from grammar.md's productions, and
//! why (each is stated again in the EBNF header):
//!
//! - **Names.** A declared name (`let`, `define`, `symbol`, `type`, `tool`,
//!   parameters, binders, the unknown after `for`, the state of `repeat` and
//!   `search`) is `DECL_NAME`, `[a-z][a-z0-9_]*`: any other spelling is the
//!   reading error `bad_name`, so the grammar leaves it out. `NAME` keeps
//!   grammar.md's wider pattern for the names a program refers to.
//! - **Numbers.** `NUMBER` is split three ways: `PLAIN_NUMBER` (digits
//!   only), `DECIMAL_NUMBER` (an underscore, a fraction or an exponent) and
//!   `PERCENT_NUMBER` (ending in `%`). A unit follows only the first two;
//!   this carries the `%` restriction of grammar.md section 2.5.
//! - **Value names spelled like units.** A bare name in an expression is
//!   `UNIT_LIKE_NAME` when its spelling is a built-in unit, and `OTHER_NAME`
//!   otherwise. The split lets the GBNF express grammar.md section 4.3: after
//!   a unit, `*` or `/` followed by a unit spelling continues the unit.
//! - **`estimate`** is allowed only as the whole expression of `answer`
//!   (grammar.md section 4.4, `estimate_not_a_value`), so it is an
//!   alternative of `answer_stmt` and not of `keyword_form`.
//! - **Types.** `Map`, `Quantity` and `Money` take only their own forms
//!   (grammar.md section 4.5), so the plain type name is `OTHER_TYPE_NAME`.
//! - **Fields** follow only a value that can have them: not a number, a
//!   quantity, a text, a truth value or a keyword form (a field after a form
//!   belongs to the form's last part).
//! - **Closed operands.** A keyword form that ends in an `expr` extends as
//!   far right as it can, so before a comparison it would take the
//!   comparison in. The operands before a comparison, the first side of a
//!   relation and of the equation of `estimate` are `word_expr_closed`,
//!   without such forms (they stand there in brackets); the first side of
//!   `solve relation for x` is `word_expr_head`, which also does not start
//!   with `[`, since `[` after `solve` opens a system.
//!
//! Each of these leaves out only texts that do not read, or that read with
//! another structure the grammar also derives, or that the checker rejects.
//!
//! The GBNF is the grammar with the lexical rules between tokens made
//! explicit (see `fit.rs`), since GBNF has no implicit token separation.

mod ebnf;
mod fit;
mod gbnf;
mod model;
mod rules;
mod textmate;

#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod tests;

use super::parser::UnitNames;

/// The core grammar: its rules, the first of which is `program`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grammar {
    /// The rules, in the order they are printed.
    pub rules: Vec<Rule>,
}

/// One rule: `name ::= body`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    /// The name, as grammar.md writes it: `let_stmt`, `NAME`.
    pub name: String,
    /// Whether the rule is over tokens or over characters.
    pub level: Level,
    /// What the rule derives.
    pub body: Term,
    /// A one-line remark printed beside the rule in the EBNF, or empty.
    pub note: String,
}

/// What a rule derives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// A sequence of tokens, with separators between them.
    Syntax,
    /// One token, as characters with nothing between them.
    Token,
    /// A piece of a token, as characters: `DIGITS`, `ESCAPE`.
    Fragment,
}

/// A grammar expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    /// One after the other.
    Seq(Vec<Term>),
    /// One of them.
    Alt(Vec<Term>),
    /// Zero or one.
    Opt(Box<Term>),
    /// Zero or more.
    Star(Box<Term>),
    /// One or more.
    Plus(Box<Term>),
    /// The literal text. In a syntax rule it is one token.
    Lit(String),
    /// One character of the set. Only in token and fragment rules.
    Chars(CharSet),
    /// The rule of this name.
    Ref(String),
    /// What the first derives, except the words the second derives. The
    /// first is one character of a set followed by any number of characters
    /// of another set; the second is a finite set of literals. Only in token
    /// rules: `NAME` is a word that is not a reserved word.
    Except(Box<Term>, Box<Term>),
}

/// A set of characters: ranges, or every character outside them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharSet {
    /// True when the set is every character outside the ranges.
    pub negated: bool,
    /// Inclusive ranges, in increasing order, not overlapping.
    pub ranges: Vec<(char, char)>,
}

impl CharSet {
    /// The set of the given ranges.
    pub fn of(ranges: &[(char, char)]) -> CharSet {
        CharSet {
            negated: false,
            ranges: ranges.to_vec(),
        }
    }

    /// Every character outside the given ranges.
    pub fn except(ranges: &[(char, char)]) -> CharSet {
        CharSet {
            negated: true,
            ranges: ranges.to_vec(),
        }
    }

    /// True when `c` is in the set.
    pub fn contains(&self, c: char) -> bool {
        self.ranges.iter().any(|&(lo, hi)| lo <= c && c <= hi) != self.negated
    }
}

impl Grammar {
    /// The core grammar, with `units` as the built-in unit spellings: the
    /// alternatives of `UNIT_NAME`, in the order given. A spelling that is not
    /// a `NAME` or `TYPE_NAME` token cannot be written and is left out.
    pub fn core(units: &UnitNames) -> Grammar {
        rules::core(units)
    }

    /// The rule called `name`.
    pub fn rule(&self, name: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.name == name)
    }

    /// The grammar in GBNF, with explicit separators between tokens. The
    /// header comment states where it accepts more than the language.
    pub fn gbnf(&self) -> String {
        match fit::fit(self) {
            Ok(fitted) => gbnf::emit(self, &fitted),
            // Only a malformed grammar fails to fit; `core` never builds one,
            // which the tests check.
            Err(why) => format!("# the grammar cannot be exported: {why}\n"),
        }
    }

    /// The generation profile in GBNF (`veri grammar --model`): programs in
    /// the canonical layout of `veri format`, one line per statement and no
    /// comments, with the spacing written into the literals (see `model.rs`).
    pub fn gbnf_model(&self) -> String {
        match model::emit(self, true) {
            Ok(text) => text,
            // As for `gbnf`: only a malformed grammar fails, which the tests
            // check.
            Err(why) => format!("# the grammar cannot be exported: {why}\n"),
        }
    }

    /// The grammar in W3C EBNF, for documentation.
    pub fn ebnf(&self) -> String {
        ebnf::emit(self)
    }

    /// A TextMate grammar (JSON) for the VS Code extension: comments, text
    /// with escapes, numbers with units, keywords by class, operator words,
    /// type names, function calls, and the slips marked invalid.
    pub fn textmate(&self) -> String {
        textmate::emit(self)
    }
}

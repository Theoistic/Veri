//! Builds the core grammar: grammar.md sections 2 to 4, rule by rule, with
//! the reserved words, operators and symbols read from `keyword.rs` and the
//! unit spellings given by the caller.

use super::super::keyword::{Grouping, KEYWORDS, OPERATORS, POSITION_WORDS, WordClass};
use super::super::parser::UnitNames;
use super::{CharSet, Grammar, Level, Rule, Term};

/// The type names that take only their own form (grammar.md section 4.5).
pub(super) const OWN_FORM_TYPES: [&str; 3] = ["Map", "Quantity", "Money"];

/// The keyword form that is allowed only as the whole expression of
/// `answer` (grammar.md section 4.4).
pub(super) const ANSWER_ONLY_FORM: &str = "estimate";

/// Names of the rules other parts of the export refer to.
pub(super) mod names {
    /// The start rule.
    pub(crate) const PROGRAM: &str = "program";
    /// The built-in unit spellings.
    pub(crate) const UNIT_NAME: &str = "UNIT_NAME";
    /// A value name spelled like a built-in unit.
    pub(crate) const UNIT_LIKE_NAME: &str = "UNIT_LIKE_NAME";
    /// A plain whole number.
    pub(crate) const PLAIN_NUMBER: &str = "PLAIN_NUMBER";
    /// A comment.
    pub(crate) const COMMENT: &str = "COMMENT";
    /// The reserved words.
    pub(crate) const RESERVED: &str = "RESERVED";
    /// A spelling declared by a `unit` statement.
    pub(crate) const UNIT_SPELLING: &str = "unit_spelling";
}

// -- Constructors ------------------------------------------------------------

fn seq(items: Vec<Term>) -> Term {
    Term::Seq(items)
}

fn alt(items: Vec<Term>) -> Term {
    Term::Alt(items)
}

fn opt(t: Term) -> Term {
    Term::Opt(Box::new(t))
}

fn star(t: Term) -> Term {
    Term::Star(Box::new(t))
}

fn plus(t: Term) -> Term {
    Term::Plus(Box::new(t))
}

fn lit(s: &str) -> Term {
    Term::Lit(s.to_string())
}

fn r(name: &str) -> Term {
    Term::Ref(name.to_string())
}

fn chars(ranges: &[(char, char)]) -> Term {
    Term::Chars(CharSet::of(ranges))
}

/// `x ( sep x )*`
fn list_of(x: Term, sep: &str) -> Term {
    seq(vec![x.clone(), star(seq(vec![lit(sep), x]))])
}

const LOWER: (char, char) = ('a', 'z');
const UPPER: (char, char) = ('A', 'Z');
const DIGIT: (char, char) = ('0', '9');
const UNDERSCORE: (char, char) = ('_', '_');

/// The spellings of the operators at `level` whose grouping `keep` accepts,
/// in table order.
fn ops(level: u8, keep: impl Fn(Grouping) -> bool) -> Vec<&'static str> {
    OPERATORS
        .iter()
        .filter(|o| o.level == level && keep(o.grouping))
        .map(|o| o.spelling)
        .collect()
}

/// The alternatives of the operators at `level`.
fn op_alt(level: u8, keep: impl Fn(Grouping) -> bool) -> Term {
    let mut spellings = ops(level, keep);
    spellings.dedup();
    let mut alts: Vec<Term> = spellings.into_iter().map(lit).collect();
    if alts.len() == 1 {
        alts.pop().unwrap_or_else(|| alt(Vec::new()))
    } else {
        alt(alts)
    }
}

/// The reserved words of `class`, in table order.
fn words(class: WordClass) -> impl Iterator<Item = &'static str> {
    KEYWORDS
        .iter()
        .filter(move |k| k.class == class)
        .map(|k| k.word)
}

/// True for a spelling the lexer reads as one `NAME` token.
pub(super) fn is_name_token(s: &str) -> bool {
    let mut b = s.bytes();
    b.next().is_some_and(|c| c.is_ascii_lowercase())
        && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && !KEYWORDS.iter().any(|k| k.word == s)
}

/// True for a spelling the lexer reads as one `TYPE_NAME` token.
pub(super) fn is_type_name_token(s: &str) -> bool {
    let mut b = s.bytes();
    b.next().is_some_and(|c| c.is_ascii_uppercase()) && b.all(|c| c.is_ascii_alphanumeric())
}

// -- The grammar ---------------------------------------------------------------

/// The rules under construction.
struct Rules(Vec<Rule>);

impl Rules {
    fn add(&mut self, level: Level, name: &str, body: Term, note: &str) {
        self.0.push(Rule {
            name: name.to_string(),
            level,
            body,
            note: note.to_string(),
        });
    }

    fn syntax(&mut self, name: &str, body: Term) {
        self.add(Level::Syntax, name, body, "");
    }

    fn syntax_noted(&mut self, name: &str, body: Term, note: &str) {
        self.add(Level::Syntax, name, body, note);
    }
}

/// The core grammar with the unit spellings of `units`.
pub(super) fn core(units: &UnitNames) -> Grammar {
    let mut g = Rules(Vec::new());
    statements(&mut g);
    expressions(&mut g);
    keyword_forms(&mut g);
    types(&mut g);
    tokens(&mut g, units);
    Grammar { rules: g.0 }
}

/// grammar.md section 3.
fn statements(g: &mut Rules) {
    g.syntax(names::PROGRAM, star(r("statement")));
    g.syntax(
        "statement",
        alt(words(WordClass::Statement)
            .map(|w| r(&format!("{w}_stmt")))
            .collect()),
    );
    g.syntax(
        "let_stmt",
        seq(vec![lit("let"), r("DECL_NAME"), lit("="), r("expr")]),
    );
    g.syntax(
        "define_stmt",
        seq(vec![
            lit("define"),
            r("DECL_NAME"),
            lit("("),
            opt(r("params")),
            lit(")"),
            lit("gives"),
            r("type"),
            r("define_body"),
        ]),
    );
    g.syntax(
        "type_stmt",
        seq(vec![
            lit("type"),
            r("TYPE_NAME"),
            lit("is"),
            list_of(r("DECL_NAME"), "or"),
        ]),
    );
    g.syntax(
        "symbol_stmt",
        seq(vec![lit("symbol"), list_of(r("DECL_NAME"), ",")]),
    );
    g.syntax("unit_stmt", seq(vec![lit("unit"), r("unit_body")]));
    g.syntax("tool_stmt", seq(vec![lit("tool"), r("tool_signature")]));
    g.syntax("check_stmt", seq(vec![lit("check"), r("expr")]));
    g.syntax_noted(
        "answer_stmt",
        seq(vec![
            lit("answer"),
            alt(vec![r("expr"), r("estimate_expr")]),
        ]),
        "an estimate is allowed only as the whole expression of answer",
    );
    g.syntax("prove_stmt", seq(vec![lit("prove"), r("all_expr")]));
    g.syntax_noted(
        "unit_body",
        seq(vec![
            list_of(r(names::UNIT_SPELLING), "or"),
            opt(seq(vec![
                lit("="),
                alt(vec![r("PLAIN_NUMBER"), r("DECIMAL_NUMBER")]),
                r("unit_expr"),
            ])),
        ]),
        "the spellings are units from the next statement on",
    );
    g.syntax(names::UNIT_SPELLING, alt(vec![r("NAME"), r("TYPE_NAME")]));
    g.syntax(
        "tool_signature",
        seq(vec![
            r("DECL_NAME"),
            lit("("),
            opt(r("params")),
            lit(")"),
            lit("gives"),
            r("type"),
        ]),
    );
    g.syntax(
        "define_body",
        alt(vec![
            seq(vec![lit("="), r("expr")]),
            seq(vec![plus(r("when_clause")), opt(r("otherwise_clause"))]),
        ]),
    );
    g.syntax(
        "when_clause",
        seq(vec![
            lit("when"),
            r("NAME"),
            lit("is"),
            r("pattern"),
            lit(":"),
            r("expr"),
        ]),
    );
    g.syntax(
        "otherwise_clause",
        seq(vec![lit("otherwise"), lit(":"), r("expr")]),
    );
    g.syntax(
        "pattern",
        alt(vec![
            seq(vec![
                opt(lit("-")),
                alt(vec![
                    r("PLAIN_NUMBER"),
                    r("DECIMAL_NUMBER"),
                    r("PERCENT_NUMBER"),
                ]),
            ]),
            r("TEXT"),
            lit("true"),
            lit("false"),
            r("NAME"),
        ]),
    );
    g.syntax("params", list_of(r("param"), ","));
    g.syntax("param", seq(vec![r("DECL_NAME"), lit(":"), r("type")]));
}

/// grammar.md sections 4.1 to 4.3: the levels of the operator table, from
/// the loosest to the tightest.
fn expressions(g: &mut Rules) {
    g.syntax("expr", r("implies_expr"));
    // Level 1, to the right.
    g.syntax(
        "implies_expr",
        seq(vec![
            r("or_expr"),
            opt(seq(vec![
                op_alt(1, |gr| gr == Grouping::Right),
                r("implies_expr"),
            ])),
        ]),
    );
    // Levels 2 and 3, to the left.
    g.syntax(
        "or_expr",
        seq(vec![
            r("and_expr"),
            star(seq(vec![
                op_alt(2, |gr| gr == Grouping::Left),
                r("and_expr"),
            ])),
        ]),
    );
    g.syntax(
        "and_expr",
        seq(vec![
            r("not_expr"),
            star(seq(vec![
                op_alt(3, |gr| gr == Grouping::Left),
                r("not_expr"),
            ])),
        ]),
    );
    // Level 4, prefix.
    g.syntax(
        "not_expr",
        alt(vec![
            seq(vec![op_alt(4, |gr| gr == Grouping::Prefix), r("not_expr")]),
            r("comparison"),
        ]),
    );
    // Level 5: the chain, and the two that take exactly two operands.
    let once: Vec<Term> = ops(5, |gr| gr == Grouping::Once)
        .into_iter()
        .map(|o| seq(vec![lit(o), r("word_expr")]))
        .collect();
    let mut level5 = once;
    level5.push(seq(vec![
        star(seq(vec![r("chain_op"), r(&format!("word_expr{CLOSED}"))])),
        r("chain_op"),
        r("word_expr"),
    ]));
    // An operand followed by a comparison is closed: an open keyword form
    // there would take the comparison into its last part (see `Variant`).
    g.syntax_noted(
        "comparison",
        alt(vec![
            r("word_expr"),
            seq(vec![r(&format!("word_expr{CLOSED}")), alt(level5)]),
        ]),
        "an operand before a comparison takes an open keyword form only in brackets",
    );
    g.syntax("chain_op", op_alt(5, |gr| gr == Grouping::Chain));
    levels(g, Variant::Open);
    levels(g, Variant::Closed);
    levels(g, Variant::Head);
    field_bases(g);
    g.syntax(
        "call",
        seq(vec![
            alt(vec![r("NAME"), lit("factor"), lit("partial_fractions")]),
            lit("("),
            opt(list_of(r("expr"), ",")),
            lit(")"),
        ]),
    );
    g.syntax(
        "record",
        seq(vec![
            lit("("),
            list_of(seq(vec![r("NAME"), lit(":"), r("expr")]), ","),
            lit(")"),
        ]),
    );
    g.syntax(
        "list",
        seq(vec![lit("["), opt(list_of(r("expr"), ",")), lit("]")]),
    );
    g.syntax(
        "list_build",
        seq(vec![
            lit("["),
            r("expr"),
            lit("for"),
            r("binders"),
            opt(seq(vec![lit("where"), r("expr")])),
            lit("]"),
        ]),
    );
    g.syntax(
        "map",
        seq(vec![
            lit("{"),
            opt(list_of(seq(vec![r("expr"), lit(":"), r("expr")]), ",")),
            lit("}"),
        ]),
    );
    g.syntax(
        "unit_expr",
        seq(vec![
            r("unit_term"),
            star(seq(vec![alt(vec![lit("*"), lit("/")]), r("unit_term")])),
        ]),
    );
    g.syntax(
        "unit_term",
        seq(vec![
            r(names::UNIT_NAME),
            opt(seq(vec![lit("^"), opt(lit("-")), r(names::PLAIN_NUMBER)])),
        ]),
    );
}

/// The suffix of the closed variants of levels 6 to 12.
const CLOSED: &str = "_closed";

/// The suffix of the variants that are closed and do not start with `[`.
const HEAD: &str = "_head";

/// The keyword forms that end in a name or a bracket, and so stop where
/// their production ends.
const CLOSED_FORMS: [&str; 2] = ["solve", "differentiate"];

/// Which variant of levels 6 to 12 to build.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Variant {
    /// grammar.md's levels.
    Open,
    /// Without the keyword forms that end in an `expr`. Such a form extends
    /// as far right as it can (grammar.md section 4.4), so after it no
    /// comparison can follow at the level of the enclosing production: in
    /// `solve [x ^ if a then b else c = d] for [x]` the `= d` belongs to the
    /// `else` part, and the relation is left without its comparison. The
    /// first side of a relation, and of the equation of `estimate`, is
    /// closed: an open form stands there only in brackets.
    Closed,
    /// Closed, and not starting with `[`: the first side of the relation of
    /// `solve relation for NAME`, since `[` after `solve` always opens a
    /// system of equations.
    Head,
}

/// Levels 6 to 12 of the operator table: `word_expr`, …, `primary`, with
/// the suffix of the variant added to each name.
fn levels(g: &mut Rules, variant: Variant) {
    let (suffix, rest_suffix) = match variant {
        Variant::Open => ("", ""),
        Variant::Closed => (CLOSED, CLOSED),
        Variant::Head => (HEAD, CLOSED),
    };
    // The first operand of each level is of the same variant; the others
    // are only closed.
    let first = |base: &str| r(&format!("{base}{suffix}"));
    let rest = |base: &str| r(&format!("{base}{rest_suffix}"));
    let name = |base: &str| format!("{base}{suffix}");
    // Level 6: `in` before a unit, `with` before a symbol.
    let level6: Vec<Term> = ops(6, |gr| gr == Grouping::Left)
        .into_iter()
        .filter_map(|o| match o {
            "in" => Some(seq(vec![lit(o), r("unit_expr")])),
            "with" => Some(seq(vec![lit(o), r("NAME"), lit("="), rest("additive")])),
            _ => None,
        })
        .collect();
    g.syntax(
        &name("word_expr"),
        seq(vec![first("range_expr"), star(alt(level6))]),
    );
    // Level 7, once.
    g.syntax(
        &name("range_expr"),
        seq(vec![
            first("additive"),
            opt(seq(vec![
                op_alt(7, |gr| gr == Grouping::Once),
                rest("additive"),
            ])),
        ]),
    );
    // Levels 8 and 9, to the left.
    g.syntax(
        &name("additive"),
        seq(vec![
            first("term"),
            star(seq(vec![
                op_alt(8, |gr| gr == Grouping::Left),
                rest("term"),
            ])),
        ]),
    );
    g.syntax(
        &name("term"),
        seq(vec![
            first("unary"),
            star(seq(vec![
                op_alt(9, |gr| gr == Grouping::Left),
                rest("unary"),
            ])),
        ]),
    );
    // Level 10, prefix.
    g.syntax(
        &name("unary"),
        alt(vec![
            seq(vec![op_alt(10, |gr| gr == Grouping::Prefix), rest("unary")]),
            first("power"),
        ]),
    );
    // Level 11, to the right; the exponent may be negative.
    g.syntax(
        &name("power"),
        seq(vec![
            first("postfix"),
            opt(seq(vec![
                op_alt(11, |gr| gr == Grouping::Right),
                rest("exponent"),
            ])),
        ]),
    );
    if variant != Variant::Head {
        g.syntax(
            &name("exponent"),
            alt(vec![
                seq(vec![
                    op_alt(10, |gr| gr == Grouping::Prefix),
                    first("exponent"),
                ]),
                first("power"),
            ]),
        );
    }
    // Level 12: fields. Only a value that can have fields takes them: a
    // field of a number, a quantity, a text or a truth value is an error, and
    // a field after a keyword form belongs to the form's last part.
    let field_base = if variant == Variant::Head {
        format!("field_base{HEAD}")
    } else {
        "field_base".to_string()
    };
    let postfix = alt(vec![
        first("primary"),
        seq(vec![
            r(&field_base),
            plus(seq(vec![
                op_alt(12, |gr| gr == Grouping::Postfix),
                r("NAME"),
            ])),
        ]),
    ]);
    if variant == Variant::Open {
        g.syntax_noted(
            &name("postfix"),
            postfix,
            "a number, text, truth value or keyword form takes no field",
        );
    } else {
        g.syntax(&name("postfix"), postfix);
    }
    let mut primary = vec![
        seq(vec![
            alt(vec![r("PLAIN_NUMBER"), r("DECIMAL_NUMBER")]),
            opt(r("unit_expr")),
        ]),
        r("PERCENT_NUMBER"),
        r("TEXT"),
    ];
    primary.extend(words(WordClass::Value).map(lit));
    primary.push(lit("pi"));
    if variant == Variant::Open {
        primary.push(r("keyword_form"));
    } else {
        primary.extend(CLOSED_FORMS.iter().map(|w| r(&format!("{w}_expr"))));
    }
    primary.push(r(&field_base));
    match variant {
        Variant::Open => g.syntax(&name("primary"), alt(primary)),
        Variant::Closed => g.syntax_noted(
            &name("primary"),
            alt(primary),
            "no keyword form that ends in an expr",
        ),
        Variant::Head => g.syntax_noted(
            &name("primary"),
            alt(primary),
            "no keyword form that ends in an expr, and no list",
        ),
    }
}

/// The values that may take a field.
fn field_bases(g: &mut Rules) {
    let mut bases = vec![
        r(names::UNIT_LIKE_NAME),
        r("OTHER_NAME"),
        r("call"),
        seq(vec![lit("("), r("expr"), lit(")")]),
        r("record"),
    ];
    g.syntax(&format!("field_base{HEAD}"), alt(bases.clone()));
    bases.extend([r("list"), r("list_build"), r("map")]);
    g.syntax("field_base", alt(bases));
}

/// grammar.md section 4.4.
fn keyword_forms(g: &mut Rules) {
    g.syntax(
        "keyword_form",
        alt(words(WordClass::Expression)
            .filter(|w| *w != ANSWER_ONLY_FORM)
            .map(|w| r(&format!("{w}_expr")))
            .collect()),
    );
    g.syntax(
        "if_expr",
        seq(vec![
            lit("if"),
            r("expr"),
            lit("then"),
            r("expr"),
            lit("else"),
            r("expr"),
        ]),
    );
    g.syntax(
        "find_expr",
        seq(vec![
            lit("find"),
            r("binders"),
            opt(seq(vec![lit("where"), r("expr")])),
            opt(seq(vec![
                alt(vec![lit("lowest"), lit("highest")]),
                r("expr"),
            ])),
        ]),
    );
    g.syntax(
        "all_expr",
        seq(vec![lit("all"), r("binders"), lit(":"), r("expr")]),
    );
    g.syntax(
        "some_expr",
        seq(vec![lit("some"), r("binders"), lit(":"), r("expr")]),
    );
    g.syntax(
        "count_expr",
        seq(vec![
            lit("count"),
            r("binders"),
            opt(seq(vec![lit("where"), r("expr")])),
        ]),
    );
    g.syntax("binders", list_of(r("binder_group"), ","));
    g.syntax(
        "binder_group",
        seq(vec![list_of(r("DECL_NAME"), ","), lit("in"), r("domain")]),
    );
    // Closed: a `find` or `count` with no `where` in a domain would take the
    // binder groups after it, so a keyword form stands there only in
    // brackets, as the formatter prints it.
    g.syntax_noted(
        "domain",
        alt(vec![r(&format!("range_expr{CLOSED}")), r("TYPE_NAME")]),
        "no keyword form that ends in an expr",
    );
    g.syntax(
        "repeat_expr",
        seq(vec![
            lit("repeat"),
            r("DECL_NAME"),
            lit("from"),
            r("expr"),
            alt(vec![
                seq(vec![lit("for"), r("DECL_NAME"), lit("in"), r("domain")]),
                seq(vec![lit("until"), r("expr")]),
            ]),
            lit(":"),
            r("expr"),
        ]),
    );
    g.syntax(
        "search_expr",
        seq(vec![
            lit("search"),
            r("DECL_NAME"),
            lit("from"),
            r("expr"),
            lit("until"),
            r("expr"),
            opt(seq(vec![lit("lowest"), r("expr")])),
            lit(":"),
            r("expr"),
        ]),
    );
    g.syntax(
        "solve_expr",
        alt(vec![
            seq(vec![
                lit("solve"),
                r(&format!("word_expr{HEAD}")),
                r("chain_op"),
                r("word_expr"),
                lit("for"),
                r("DECL_NAME"),
            ]),
            seq(vec![
                lit("solve"),
                lit("["),
                list_of(r("relation"), ","),
                lit("]"),
                lit("for"),
                lit("["),
                list_of(r("DECL_NAME"), ","),
                lit("]"),
            ]),
        ]),
    );
    g.syntax(
        "relation",
        seq(vec![
            r(&format!("word_expr{CLOSED}")),
            r("chain_op"),
            r("word_expr"),
        ]),
    );
    g.syntax(
        "differentiate_expr",
        seq(vec![
            lit("differentiate"),
            r("word_expr"),
            lit("for"),
            r("DECL_NAME"),
        ]),
    );
    let digits = POSITION_WORDS.first().copied().unwrap_or("digits");
    g.syntax(
        "estimate_expr",
        seq(vec![
            lit(ANSWER_ONLY_FORM),
            alt(vec![
                seq(vec![
                    r(&format!("word_expr{CLOSED}")),
                    lit("="),
                    r("word_expr"),
                    lit("for"),
                    r("DECL_NAME"),
                    lit("in"),
                    r("range_expr"),
                ]),
                r("word_expr"),
            ]),
            opt(seq(vec![lit("to"), r(names::PLAIN_NUMBER), lit(digits)])),
        ]),
    );
}

/// grammar.md section 4.5.
fn types(g: &mut Rules) {
    let [map, quantity, money] = OWN_FORM_TYPES;
    g.syntax(
        "type",
        alt(vec![
            seq(vec![lit(map), lit("of"), r("type"), lit("to"), r("type")]),
            seq(vec![
                r("OTHER_TYPE_NAME"),
                opt(seq(vec![lit("of"), r("type")])),
            ]),
            seq(vec![lit(quantity), lit("in"), r("unit_expr")]),
            seq(vec![lit(money), lit("in"), r(names::UNIT_NAME)]),
            r("record_type"),
        ]),
    );
    g.syntax(
        "record_type",
        seq(vec![
            lit("("),
            list_of(seq(vec![r("NAME"), lit(":"), r("type")]), ","),
            lit(")"),
        ]),
    );
}

/// grammar.md section 2: the tokens, and the pieces they are made of.
fn tokens(g: &mut Rules, units: &UnitNames) {
    let name_pattern = || {
        seq(vec![
            chars(&[LOWER]),
            star(chars(&[UPPER, LOWER, DIGIT, UNDERSCORE])),
        ])
    };
    let type_pattern = || seq(vec![chars(&[UPPER]), star(chars(&[DIGIT, UPPER, LOWER]))]);
    g.add(
        Level::Token,
        "NAME",
        Term::Except(Box::new(name_pattern()), Box::new(r(names::RESERVED))),
        "a name a program refers to",
    );
    g.add(
        Level::Token,
        "DECL_NAME",
        Term::Except(
            Box::new(seq(vec![
                chars(&[LOWER]),
                star(chars(&[DIGIT, UNDERSCORE, LOWER])),
            ])),
            Box::new(r(names::RESERVED)),
        ),
        "a name a program declares: lower case with underscores",
    );
    g.add(
        Level::Token,
        "OTHER_NAME",
        Term::Except(
            Box::new(name_pattern()),
            Box::new(alt(vec![r(names::RESERVED), r(names::UNIT_LIKE_NAME)])),
        ),
        "a value name that is not spelled like a built-in unit",
    );
    let mut written: Vec<&str> = Vec::new();
    for s in units.spellings() {
        if (is_name_token(s) || is_type_name_token(s)) && !written.contains(&s) {
            written.push(s);
        }
    }
    g.add(
        Level::Token,
        names::UNIT_LIKE_NAME,
        alt(written
            .iter()
            .filter(|s| is_name_token(s))
            .map(|s| lit(s))
            .collect()),
        "a value name spelled like a built-in unit",
    );
    g.add(Level::Token, "TYPE_NAME", type_pattern(), "");
    g.add(
        Level::Token,
        "OTHER_TYPE_NAME",
        Term::Except(
            Box::new(type_pattern()),
            Box::new(alt(OWN_FORM_TYPES.iter().map(|t| lit(t)).collect())),
        ),
        "",
    );
    g.add(
        Level::Token,
        names::UNIT_NAME,
        alt(written.iter().map(|s| lit(s)).collect()),
        "the built-in unit spellings; units a host or a program declares are not listed",
    );
    g.add(Level::Token, names::PLAIN_NUMBER, plus(chars(&[DIGIT])), "");
    let digits_ = || plus(chars(&[DIGIT]));
    g.add(
        Level::Token,
        "DECIMAL_NUMBER",
        alt(vec![
            seq(vec![
                digits_(),
                plus(seq(vec![lit("_"), digits_()])),
                opt(r("FRACTION")),
                opt(r("EXPONENT")),
            ]),
            seq(vec![digits_(), r("FRACTION"), opt(r("EXPONENT"))]),
            seq(vec![digits_(), r("EXPONENT")]),
        ]),
        "a NUMBER with an underscore, a fraction or an exponent",
    );
    g.add(
        Level::Token,
        "PERCENT_NUMBER",
        seq(vec![
            r("DIGITS"),
            opt(r("FRACTION")),
            opt(r("EXPONENT")),
            lit("%"),
        ]),
        "takes no unit",
    );
    g.add(
        Level::Token,
        "TEXT",
        seq(vec![
            lit("\""),
            star(alt(vec![
                r("ESCAPE"),
                Term::Chars(CharSet::except(&[
                    ('\u{0}', '\u{1F}'),
                    ('"', '"'),
                    ('\\', '\\'),
                    ('\u{7F}', '\u{9F}'),
                ])),
            ])),
            lit("\""),
        ]),
        "",
    );
    g.add(
        Level::Fragment,
        "DIGITS",
        seq(vec![digits_(), star(seq(vec![lit("_"), digits_()]))]),
        "",
    );
    g.add(
        Level::Fragment,
        "FRACTION",
        seq(vec![lit("."), r("DIGITS")]),
        "",
    );
    g.add(
        Level::Fragment,
        "EXPONENT",
        seq(vec![lit("e"), opt(lit("-")), r("DIGITS")]),
        "",
    );
    g.add(
        Level::Fragment,
        "ESCAPE",
        alt(vec![lit("\\\""), lit("\\\\"), lit("\\n"), lit("\\t")]),
        "",
    );
    g.add(
        Level::Fragment,
        names::RESERVED,
        alt(KEYWORDS.iter().map(|k| lit(k.word)).collect()),
        "never a NAME",
    );
    g.add(
        Level::Fragment,
        names::COMMENT,
        seq(vec![
            lit("--"),
            star(Term::Chars(CharSet::except(&[('\n', '\n')]))),
        ]),
        "runs to the end of the line; may stand between any two tokens",
    );
}

//! The syntax tree, with comments and blank lines.
//!
//! The tree is what the parser builds and the printer prints. It follows
//! grammar.md production by production and implementation-guide.md section
//! 5.2. Three rules hold everywhere:
//!
//! - Every node keeps its span.
//! - Two trees are compared with their comments and without their spans, so
//!   `==` on [`Node`] and [`Ident`] ignores the span. `parse(print(tree)) ==
//!   tree` is then an ordinary comparison.
//! - Brackets are not in the tree. The printer puts them back where the
//!   grammar or the canonical layout needs them (grammar.md section 7.3).

use std::rc::Rc;

use super::span::Span;

/// A piece of the tree with the place it was read from.
///
/// Equality compares the kind and ignores the span.
#[derive(Clone, Debug)]
pub struct Node<T> {
    /// What the node is.
    pub kind: T,
    /// Where it was read.
    pub span: Span,
}

impl<T> Node<T> {
    /// A node of this kind at this place.
    pub fn new(kind: T, span: Span) -> Node<T> {
        Node { kind, span }
    }
}

impl<T: PartialEq> PartialEq for Node<T> {
    fn eq(&self, other: &Node<T>) -> bool {
        self.kind == other.kind
    }
}

impl<T: Eq> Eq for Node<T> {}

/// A name as written: a `NAME`, a `TYPE_NAME` or a unit spelling.
///
/// Equality, order and hashing use the name and ignore the span.
#[derive(Clone, Debug)]
pub struct Ident {
    /// The spelling.
    pub name: Rc<str>,
    /// Where it was read.
    pub span: Span,
}

impl Ident {
    /// A name at a place.
    pub fn new(name: &str, span: Span) -> Ident {
        Ident {
            name: Rc::from(name),
            span,
        }
    }

    /// The spelling.
    pub fn as_str(&self) -> &str {
        &self.name
    }
}

impl PartialEq for Ident {
    fn eq(&self, other: &Ident) -> bool {
        self.name == other.name
    }
}

impl Eq for Ident {}

impl PartialOrd for Ident {
    fn partial_cmp(&self, other: &Ident) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ident {
    fn cmp(&self, other: &Ident) -> std::cmp::Ordering {
        self.name.cmp(&other.name)
    }
}

impl std::hash::Hash for Ident {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.name.hash(state);
    }
}

/// A comment: the text after `--`, with spaces at its end removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// The text after the two minus signs, as written.
    pub text: Box<str>,
}

/// Comments and blank lines, kept so that `veri format` can print them again
/// (grammar.md section 7.1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trivia {
    /// Comments above, each on its own line.
    pub leading: Vec<Comment>,
    /// A comment at the end of the last line.
    pub trailing: Option<Comment>,
    /// One or more blank lines before, above the leading comments.
    pub blank_before: bool,
}

/// A whole program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    /// The statements, in order.
    pub statements: Vec<Statement>,
    /// Comments after the last statement, each on its own line.
    pub end_comments: Vec<Comment>,
    /// One or more blank lines before `end_comments`.
    pub end_blank_before: bool,
}

/// A statement with its comments and blank line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    /// The statement. Its span starts at the statement keyword.
    pub stmt: Node<Stmt>,
    /// Its comments and blank line.
    pub trivia: Trivia,
}

/// One item of a bracketed list (a list, record, map or call), with the
/// comments and blank line it has when the list is broken over several lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item<T> {
    /// The item.
    pub item: T,
    /// Its comments and blank line.
    pub trivia: Trivia,
}

impl<T> Item<T> {
    /// An item with no comments.
    pub fn plain(item: T) -> Item<T> {
        Item {
            item,
            trivia: Trivia::default(),
        }
    }
}

/// The statements of grammar.md section 3.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stmt {
    /// `let NAME = expr`
    Let {
        /// The name being bound.
        name: Ident,
        /// Its value.
        value: Expr,
    },
    /// `define NAME(params) gives type …`
    Define(Define),
    /// `type TYPE_NAME is NAME or NAME …`
    Type(TypeDecl),
    /// `symbol NAME, NAME …`
    Symbol(Vec<Ident>),
    /// `unit spelling or spelling = NUMBER unit_expr`
    Unit(UnitDecl),
    /// `check expr`
    Check(Expr),
    /// `answer expr`
    Answer(Expr),
    /// `tool NAME(params) gives type`
    Tool(ToolSignature),
    /// `prove all_expr`: always an [`ExprKind::Quantified`] whose kind is
    /// [`Quantifier::All`].
    Prove(Expr),
}

/// `define NAME(params) gives type` and its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Define {
    /// The function's name.
    pub name: Ident,
    /// Its parameters, in order.
    pub params: Vec<Param>,
    /// The type after `gives`.
    pub result: TypeExpr,
    /// The body.
    pub body: DefineBody,
}

/// The body of a `define`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DefineBody {
    /// `= expr`
    Expr(Expr),
    /// One or more `when` clauses and an optional `otherwise` clause.
    Clauses {
        /// The `when` clauses, in order.
        whens: Vec<WhenClause>,
        /// The expression of the `otherwise` clause.
        otherwise: Option<Expr>,
    },
}

/// `when NAME is pattern: expr`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WhenClause {
    /// The parameter named before `is`.
    pub param: Ident,
    /// The pattern after `is`.
    pub pattern: Node<Pattern>,
    /// The value of the clause.
    pub value: Expr,
}

/// A pattern of a `when` clause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pattern {
    /// `-`? NUMBER: the number as written, and whether a minus sign precedes it.
    Number {
        /// True when a minus sign is written before the number.
        negative: bool,
        /// The number as written.
        text: Box<str>,
    },
    /// A text, decoded.
    Text(Box<str>),
    /// `true` or `false`.
    Bool(bool),
    /// A named value such as `monday`.
    Name(Ident),
}

/// `NAME: type`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    /// The parameter's name.
    pub name: Ident,
    /// Its type.
    pub ty: TypeExpr,
}

/// `type TYPE_NAME is NAME or NAME …`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeDecl {
    /// The type's name.
    pub name: Ident,
    /// Its named values, in declaration order.
    pub values: Vec<Ident>,
}

/// The body of a `unit` statement, which is also what a host passes to
/// `Session::declare_unit`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitDecl {
    /// The spellings, separated by `or`.
    pub spellings: Vec<Ident>,
    /// `= NUMBER unit_expr`: the number as written, and the unit.
    pub definition: Option<(Node<Box<str>>, UnitExpr)>,
}

/// `NAME(params) gives type`: a `tool` statement without its keyword, which
/// is also what a host passes to `Session::declare_tool`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolSignature {
    /// The tool's name.
    pub name: Ident,
    /// Its parameters, in order.
    pub params: Vec<Param>,
    /// The type after `gives`.
    pub result: TypeExpr,
}

/// A type as written (grammar.md section 4.5).
pub type TypeExpr = Node<TypeKind>;

/// The forms of a type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeKind {
    /// `Number`, `Length`, `Pet`, `List of Text`, `Set of Number`.
    Named {
        /// The `TYPE_NAME`.
        name: Ident,
        /// The type after `of`.
        of: Option<Box<TypeExpr>>,
    },
    /// `Map of K to V`
    Map {
        /// The key type.
        key: Box<TypeExpr>,
        /// The value type.
        value: Box<TypeExpr>,
    },
    /// `Quantity in unit_expr`
    Quantity(UnitExpr),
    /// `Money in USD`
    Money(Ident),
    /// `(a: Number, b: Number)`
    Record(Vec<(Ident, TypeExpr)>),
}

/// A unit expression: `km`, `km/h`, `kg*m/s^2` (grammar.md section 4.3).
pub type UnitExpr = Node<UnitTerms>;

/// The terms of a unit expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitTerms {
    /// The first term.
    pub first: UnitTerm,
    /// Each later term with the operator before it.
    pub rest: Vec<(UnitOp, UnitTerm)>,
}

/// `*` or `/` inside a unit expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitOp {
    /// `*`
    Mul,
    /// `/`
    Div,
}

/// One unit with its optional exponent: `s^2`, `m^-1`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitTerm {
    /// The unit spelling.
    pub name: Ident,
    /// The exponent, when one is written.
    pub exponent: Option<Node<UnitExponent>>,
}

/// The exponent of a unit: an optional minus sign and plain digits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitExponent {
    /// True when a minus sign is written.
    pub negative: bool,
    /// The digits as written.
    pub digits: Box<str>,
}

/// An expression.
pub type Expr = Node<ExprKind>;

/// The forms of an expression (grammar.md section 4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprKind {
    /// A number as written, including underscores, an exponent and `%`. The
    /// checker converts it.
    Number(Box<str>),
    /// A text, decoded.
    Text(Box<str>),
    /// `true` or `false`.
    Bool(bool),
    /// A name used as a value.
    Name(Ident),
    /// `NAME(args)`
    Call {
        /// The function's name.
        callee: Ident,
        /// The arguments.
        args: Vec<Item<Expr>>,
    },
    /// `base.field`
    Field {
        /// The record.
        base: Box<Expr>,
        /// The field's name.
        field: Ident,
    },
    /// `-x` or `not x`. The span starts at the operator.
    Unary {
        /// The operator.
        op: UnaryOp,
        /// The operand.
        arg: Box<Expr>,
    },
    /// `lhs op rhs` for the arithmetic and logic operators.
    Binary {
        /// The operator and where it was written; an error at the node
        /// points there.
        op: Node<BinaryOp>,
        /// The left operand.
        lhs: Box<Expr>,
        /// The right operand.
        rhs: Box<Expr>,
    },
    /// A flat chain of one left-grouped level of arithmetic or logic:
    /// `a + b - c + …`, `p and q and …`. It means exactly the left-grouped
    /// tree of [`ExprKind::Binary`] nodes `((first op b) op c) …`, and the
    /// parser builds it only for a chain too long for that tree to fit the
    /// nesting limit (grammar.md section 4.1), so every operator in it has
    /// the same level and none is `^` or `implies`. It counts as one level.
    Flat {
        /// The first operand.
        first: Box<Expr>,
        /// Each later operand with the operator before it; at least one.
        rest: Vec<FlatLink>,
    },
    /// A comparison or a chain of them: `a = b`, `1 < x < 10`. A single
    /// comparison is a chain of one link. A link with [`CompareOp::Ne`] is
    /// always the only link.
    Chain {
        /// The first operand.
        first: Box<Expr>,
        /// Each later operand with the operator before it.
        rest: Vec<ChainLink>,
    },
    /// `collection contains item`. It never chains.
    Contains {
        /// Where `contains` was written; an error at the node points there.
        op: Node<ContainsOp>,
        /// The list, set, range, map or text.
        collection: Box<Expr>,
        /// The value looked for.
        item: Box<Expr>,
    },
    /// `[a, b, c]`
    List(Vec<Item<Expr>>),
    /// `(a: 1, b: 2)`
    Record(Vec<Item<(Ident, Expr)>>),
    /// `{k: v, k: v}`
    Map(Vec<Item<(Expr, Expr)>>),
    /// `lo..hi`
    Range {
        /// The first value.
        lo: Box<Expr>,
        /// The last value.
        hi: Box<Expr>,
    },
    /// `if cond then a else b`
    If {
        /// The condition.
        cond: Box<Expr>,
        /// The value when it holds.
        then: Box<Expr>,
        /// The value when it does not.
        otherwise: Box<Expr>,
    },
    /// `[item for binders where filter]`
    Build {
        /// The expression that gives each item.
        item: Box<Expr>,
        /// The binders after `for`.
        binders: Vec<Binder>,
        /// The condition after `where`.
        filter: Option<Box<Expr>>,
    },
    /// `find`, `all`, `some` or `count`.
    Quantified {
        /// Which of the four.
        kind: Quantifier,
        /// The binders.
        binders: Vec<Binder>,
        /// The condition: after `where` for `find` and `count`, after `:`
        /// for `all` and `some`. `None` for a `find` or `count` written with
        /// no `where`, which takes every case.
        body: Option<Box<Expr>>,
        /// `find` only: `lowest expr` or `highest expr`.
        best: Option<(Best, Box<Expr>)>,
    },
    /// `repeat …`
    Repeat(Box<Repeat>),
    /// `search …`
    Search(Box<Search>),
    /// `solve relation for NAME`, or the system form with two lists.
    Solve {
        /// The relations. Each is a [`ExprKind::Chain`] of one link whose
        /// operator is not [`CompareOp::Ne`].
        equations: Vec<Expr>,
        /// The unknowns.
        unknowns: Vec<Ident>,
        /// True when written as a system, `solve [ … ] for [ … ]`.
        system: bool,
    },
    /// `differentiate formula for NAME`
    Differentiate {
        /// The formula.
        formula: Box<Expr>,
        /// The unknown.
        unknown: Ident,
    },
    /// `formula with NAME = value`: one symbol per `with`.
    With {
        /// The formula.
        formula: Box<Expr>,
        /// The symbol replaced.
        symbol: Ident,
        /// What replaces it.
        value: Box<Expr>,
    },
    /// `estimate …`
    Estimate(Box<Estimate>),
    /// A number literal followed by a unit: `3 km`, `90 km/h`.
    Quantity {
        /// The number as written.
        number: Box<str>,
        /// The unit.
        unit: UnitExpr,
    },
    /// `value in unit`
    Convert {
        /// The quantity.
        value: Box<Expr>,
        /// The unit to show it in.
        unit: UnitExpr,
    },
}

/// One link of a comparison chain: an operator and the operand after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainLink {
    /// The comparison and where it was written; an error at the link points
    /// there.
    pub op: Node<CompareOp>,
    /// The operand after the operator.
    pub rhs: Expr,
}

/// One link of a flat chain ([`ExprKind::Flat`]): an operator and the
/// operand after it. The link stands for the node `prefix op rhs` of the
/// left-grouped tree, whose span runs from the chain's first operand to the
/// end of `rhs`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatLink {
    /// The operator and where it was written; an error at the link points
    /// there.
    pub op: Node<BinaryOp>,
    /// The operand after the operator.
    pub rhs: Expr,
}

/// The word `contains`. It has one spelling; the node that holds it records
/// where it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ContainsOp;

/// A prefix operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnaryOp {
    /// The minus sign.
    Neg,
    /// `not`
    Not,
}

/// A binary operator other than the comparisons, `contains`, `..`, `in` and `with`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinaryOp {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/`
    Div,
    /// `div`
    IntDiv,
    /// `mod`
    Mod,
    /// `^`
    Pow,
    /// `and`
    And,
    /// `or`
    Or,
    /// `implies`
    Implies,
}

/// A comparison operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompareOp {
    /// `=`
    Eq,
    /// `!=`; never part of a longer chain.
    Ne,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
}

/// Which of `find`, `all`, `some` and `count` a form is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Quantifier {
    /// `find`
    Find,
    /// `all`
    All,
    /// `some`
    Some,
    /// `count`
    Count,
}

/// `lowest` or `highest` after the condition of a `find`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Best {
    /// `lowest`
    Lowest,
    /// `highest`
    Highest,
}

/// One binder group: `ana, ben, cy in Pet`. The grouping and the domain are
/// kept as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binder {
    /// The names, which share the domain.
    pub names: Vec<Ident>,
    /// The domain after `in`.
    pub domain: Domain,
}

/// The domain of a binder: a range expression or a type name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Domain {
    /// A `range_expr`: a range, or an expression that gives a list, set or text.
    Expr(Expr),
    /// A `TYPE_NAME`.
    TypeName(Ident),
}

/// `repeat NAME from start (for NAME in domain | until cond): step`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repeat {
    /// The name of the value carried from round to round.
    pub state: Ident,
    /// The start value.
    pub start: Expr,
    /// What ends the rounds.
    pub control: RepeatControl,
    /// The expression that gives the next value.
    pub step: Expr,
}

/// What ends a `repeat`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepeatControl {
    /// `for NAME in domain`
    For {
        /// The name bound in each round.
        name: Ident,
        /// The domain it runs over.
        domain: Domain,
    },
    /// `until cond`
    Until(Expr),
}

/// `search NAME from start until goal (lowest cost)?: moves`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Search {
    /// The name of the state.
    pub state: Ident,
    /// The start state.
    pub start: Expr,
    /// The goal condition.
    pub goal: Expr,
    /// The expression after `lowest`.
    pub lowest: Option<Expr>,
    /// The expression that gives the next states.
    pub moves: Expr,
}

/// `estimate value (= rhs for NAME in range)? (to N digits)?`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Estimate {
    /// The expression, or the left side of the equation.
    pub value: Expr,
    /// The rest of an equation form.
    pub equation: Option<EstimateEquation>,
    /// The `N` of `to N digits`, as written.
    pub digits: Option<Node<Box<str>>>,
}

/// `= rhs for NAME in range` in an `estimate`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstimateEquation {
    /// The right side of the equation.
    pub rhs: Expr,
    /// The unknown.
    pub unknown: Ident,
    /// The `range_expr` after `in`.
    pub range: Expr,
}

//! `Formula`: an immutable tree, kept as it was built; `Symbol`; the raw printer.
//!
//! Every traversal here is iterative, with an explicit stack, so a formula of any depth can be
//! printed, folded, compared and dropped without overflowing the thread's stack.

use std::fmt;
use std::rc::Rc;

use super::FormulaError;
use super::exact::ExactValue;
use crate::budget::{Budget, Limits, memory};
use crate::num::Rat;

/// A symbol: a name that stands for itself. Cheap to clone; ordered by its name.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Symbol(Rc<str>);

impl Symbol {
    /// The symbol with this name.
    pub fn new(name: &str) -> Symbol {
        Symbol(Rc::from(name))
    }

    /// Its name.
    pub fn name(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Symbol({})", self.0)
    }
}

/// The library functions that have a formula form (library.md section 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Func {
    /// `sqrt`.
    Sqrt,
    /// `abs`.
    Abs,
    /// `sin`.
    Sin,
    /// `cos`.
    Cos,
    /// `exp`.
    Exp,
    /// `log`, the natural logarithm.
    Log,
}

impl Func {
    /// Every function, in a fixed order.
    pub const ALL: [Func; 6] = [
        Func::Sqrt,
        Func::Abs,
        Func::Sin,
        Func::Cos,
        Func::Exp,
        Func::Log,
    ];

    /// The library name.
    pub const fn name(self) -> &'static str {
        match self {
            Func::Sqrt => "sqrt",
            Func::Abs => "abs",
            Func::Sin => "sin",
            Func::Cos => "cos",
            Func::Exp => "exp",
            Func::Log => "log",
        }
    }

    /// The function with this library name.
    pub fn from_name(name: &str) -> Option<Func> {
        Func::ALL.into_iter().find(|f| f.name() == name)
    }
}

/// One node of a formula.
#[derive(Clone)]
pub enum Kind {
    /// An exact number. It may be negative or a fraction when it came from a value.
    Num(Rat),
    /// A symbol.
    Sym(Symbol),
    /// The minus sign.
    Neg(Formula),
    /// `a + b`.
    Add(Formula, Formula),
    /// `a - b`.
    Sub(Formula, Formula),
    /// `a * b`.
    Mul(Formula, Formula),
    /// `a / b`.
    Div(Formula, Formula),
    /// `a^b`, with any exponent.
    Pow(Formula, Formula),
    /// A library function applied to one argument.
    Call(Func, Formula),
}

struct Node {
    kind: Kind,
    /// Nodes in the tree, shared parts counted once per use; saturating.
    nodes: u64,
    /// Limbs of the numbers in the tree, numerator and denominator, each at least one.
    number_limbs: u64,
    has_symbols: bool,
}

impl Drop for Node {
    /// Drops the tree without recursion: children that no other formula shares are taken apart
    /// one at a time from an explicit list.
    fn drop(&mut self) {
        let mut pending: Vec<Formula> = Vec::new();
        take_children(&mut self.kind, &mut pending);
        while let Some(f) = pending.pop() {
            if let Ok(mut node) = Rc::try_unwrap(f.0) {
                take_children(&mut node.kind, &mut pending);
            }
        }
    }
}

/// Moves the children of `kind` into `out`, leaving a leaf behind.
fn take_children(kind: &mut Kind, out: &mut Vec<Formula>) {
    let old = std::mem::replace(kind, Kind::Num(Rat::zero()));
    match old {
        Kind::Num(_) | Kind::Sym(_) => {}
        Kind::Neg(a) | Kind::Call(_, a) => out.push(a),
        Kind::Add(a, b) | Kind::Sub(a, b) | Kind::Mul(a, b) | Kind::Div(a, b) | Kind::Pow(a, b) => {
            out.push(a);
            out.push(b);
        }
    }
}

/// A formula: an immutable tree with shared, reference-counted children. Cloning is cheap.
///
/// The tree is kept as it was built, so the check of a `solve` candidate can substitute into the
/// equation as the program wrote it. [`super::formula_text`] gives the printed form.
#[derive(Clone)]
pub struct Formula(Rc<Node>);

impl Formula {
    /// The formula with this top node.
    pub fn from_kind(kind: Kind) -> Formula {
        let (nodes, number_limbs, has_symbols) = match &kind {
            Kind::Num(r) => (1, number_limbs(r), false),
            Kind::Sym(_) => (1, 0, true),
            Kind::Neg(a) | Kind::Call(_, a) => (
                a.0.nodes.saturating_add(1),
                a.0.number_limbs,
                a.0.has_symbols,
            ),
            Kind::Add(a, b)
            | Kind::Sub(a, b)
            | Kind::Mul(a, b)
            | Kind::Div(a, b)
            | Kind::Pow(a, b) => (
                a.0.nodes.saturating_add(b.0.nodes).saturating_add(1),
                a.0.number_limbs.saturating_add(b.0.number_limbs),
                a.0.has_symbols || b.0.has_symbols,
            ),
        };
        Formula(Rc::new(Node {
            kind,
            nodes,
            number_limbs,
            has_symbols,
        }))
    }

    /// An exact number.
    pub fn num(r: Rat) -> Formula {
        Formula::from_kind(Kind::Num(r))
    }

    /// A whole number.
    pub fn int(v: i64) -> Formula {
        Formula::num(Rat::from_i64(v))
    }

    /// A symbol.
    pub fn symbol(s: Symbol) -> Formula {
        Formula::from_kind(Kind::Sym(s))
    }

    /// `-a`.
    pub fn negate(a: Formula) -> Formula {
        Formula::from_kind(Kind::Neg(a))
    }

    /// `a + b`.
    pub fn plus(a: Formula, b: Formula) -> Formula {
        Formula::from_kind(Kind::Add(a, b))
    }

    /// `a - b`.
    pub fn minus(a: Formula, b: Formula) -> Formula {
        Formula::from_kind(Kind::Sub(a, b))
    }

    /// `a * b`.
    pub fn times(a: Formula, b: Formula) -> Formula {
        Formula::from_kind(Kind::Mul(a, b))
    }

    /// `a / b`.
    pub fn over(a: Formula, b: Formula) -> Formula {
        Formula::from_kind(Kind::Div(a, b))
    }

    /// `a^b`.
    pub fn pow(a: Formula, b: Formula) -> Formula {
        Formula::from_kind(Kind::Pow(a, b))
    }

    /// `func(a)`.
    pub fn call(func: Func, a: Formula) -> Formula {
        Formula::from_kind(Kind::Call(func, a))
    }

    /// An exact value as a formula, in the shape output.md prints it: a number, or
    /// `(a + b * sqrt(d)) / c` with the parts equal to 0 or 1 left out.
    pub fn from_exact(v: &ExactValue) -> Formula {
        match v {
            ExactValue::Rat(r) => Formula::num(r.clone()),
            ExactValue::Real(x) => {
                let (a, b, d, c) = x.print_parts();
                let root = Formula::call(Func::Sqrt, Formula::num(Rat::from_int(d)));
                let b_abs = b.abs();
                let b_term = |magnitude: crate::num::Int, root: Formula| {
                    if magnitude.is_one() {
                        root
                    } else {
                        Formula::times(Formula::num(Rat::from_int(magnitude)), root)
                    }
                };
                let top = if a.is_zero() {
                    if b.is_negative() {
                        if b_abs.is_one() {
                            Formula::negate(root)
                        } else {
                            Formula::times(Formula::num(Rat::from_int(b)), root)
                        }
                    } else {
                        b_term(b_abs, root)
                    }
                } else {
                    let left = Formula::num(Rat::from_int(a));
                    if b.is_negative() {
                        Formula::minus(left, b_term(b_abs, root))
                    } else {
                        Formula::plus(left, b_term(b_abs, root))
                    }
                };
                if c.is_one() {
                    top
                } else {
                    Formula::over(top, Formula::num(Rat::from_int(c)))
                }
            }
        }
    }

    /// The top node.
    pub fn kind(&self) -> &Kind {
        &self.0.kind
    }

    /// The number of nodes, each use of a shared part counted; saturating at `u64::MAX`.
    pub fn node_count(&self) -> u64 {
        self.0.nodes
    }

    /// Bytes the memory budget charges for this formula when it is built (guide section 6.5):
    /// 16 for the value, 16 per node, and 8 per limb of the numerator and the denominator of
    /// each number in it.
    pub fn memory_bytes(&self) -> u64 {
        memory::VALUE
            .saturating_add(self.0.nodes.saturating_mul(memory::FORMULA_NODE))
            .saturating_add(self.0.number_limbs.saturating_mul(memory::NUMBER_LIMB))
    }

    /// Whether any symbol occurs in the formula.
    pub fn has_symbols(&self) -> bool {
        self.0.has_symbols
    }

    /// The number, when the formula is a single number node.
    pub fn as_num(&self) -> Option<&Rat> {
        match self.kind() {
            Kind::Num(r) => Some(r),
            _ => None,
        }
    }

    /// The address of the shared node, for a table of what was computed for it while the
    /// node lives. Never used for order.
    pub(super) fn address(&self) -> usize {
        Rc::as_ptr(&self.0).cast::<()>() as usize
    }

    /// Whether two formulas are the same shared node. A shortcut only; never used for order.
    pub fn same_node(a: &Formula, b: &Formula) -> bool {
        Rc::ptr_eq(&a.0, &b.0)
    }

    /// The children, left first.
    pub(super) fn children(&self) -> (Option<&Formula>, Option<&Formula>) {
        match self.kind() {
            Kind::Num(_) | Kind::Sym(_) => (None, None),
            Kind::Neg(a) | Kind::Call(_, a) => (Some(a), None),
            Kind::Add(a, b)
            | Kind::Sub(a, b)
            | Kind::Mul(a, b)
            | Kind::Div(a, b)
            | Kind::Pow(a, b) => (Some(a), Some(b)),
        }
    }

    /// The number of children.
    pub(super) fn arity(&self) -> usize {
        match self.children() {
            (None, _) => 0,
            (Some(_), None) => 1,
            (Some(_), Some(_)) => 2,
        }
    }

    /// This node with new children, in the order of [`Formula::children`]. The node itself is
    /// reused when every child is the same shared node as before.
    pub(super) fn with_children(&self, new: &[Formula]) -> Result<Formula, FormulaError> {
        let same = match (self.children(), new) {
            ((None, None), []) => true,
            ((Some(a), None), [x]) => Formula::same_node(a, x),
            ((Some(a), Some(b)), [x, y]) => Formula::same_node(a, x) && Formula::same_node(b, y),
            _ => return Err(FormulaError::Internal),
        };
        if same {
            return Ok(self.clone());
        }
        let one = |i: usize| new.get(i).cloned().ok_or(FormulaError::Internal);
        Ok(Formula::from_kind(match self.kind() {
            Kind::Num(_) | Kind::Sym(_) => return Ok(self.clone()),
            Kind::Neg(_) => Kind::Neg(one(0)?),
            Kind::Call(func, _) => Kind::Call(*func, one(0)?),
            Kind::Add(..) => Kind::Add(one(0)?, one(1)?),
            Kind::Sub(..) => Kind::Sub(one(0)?, one(1)?),
            Kind::Mul(..) => Kind::Mul(one(0)?, one(1)?),
            Kind::Div(..) => Kind::Div(one(0)?, one(1)?),
            Kind::Pow(..) => Kind::Pow(one(0)?, one(1)?),
        }))
    }
}

/// Limbs of a number for the memory table: numerator and denominator, each at least one.
fn number_limbs(r: &Rat) -> u64 {
    let n = u64::try_from(r.numer().limbs()).unwrap_or(u64::MAX);
    let d = u64::try_from(r.denom().limbs()).unwrap_or(u64::MAX);
    n.max(1).saturating_add(d.max(1))
}

/// Folds a formula from its leaves up, without recursion: `combine` receives each node with the
/// results of its children, left first. Charges one step per node visited.
pub(super) fn fold<T, F>(
    root: &Formula,
    budget: &mut Budget,
    mut combine: F,
) -> Result<T, FormulaError>
where
    F: FnMut(&Formula, Vec<T>, &mut Budget) -> Result<T, FormulaError>,
{
    let mut stack: Vec<(&Formula, bool)> = vec![(root, false)];
    let mut results: Vec<T> = Vec::new();
    while let Some((node, expanded)) = stack.pop() {
        if expanded {
            let start = results
                .len()
                .checked_sub(node.arity())
                .ok_or(FormulaError::Internal)?;
            let args = results.split_off(start);
            budget.charge(1)?;
            let r = combine(node, args, budget)?;
            results.push(r);
        } else {
            stack.push((node, true));
            let (a, b) = node.children();
            if let Some(b) = b {
                stack.push((b, false));
            }
            if let Some(a) = a {
                stack.push((a, false));
            }
        }
    }
    if results.len() != 1 {
        return Err(FormulaError::Internal);
    }
    results.pop().ok_or(FormulaError::Internal)
}

// Binding levels of the printer, loosest first (grammar.md section 4.1).
const ADD: u8 = 1;
const MUL: u8 = 2;
const UNARY: u8 = 3;
const POW: u8 = 4;
const ATOM: u8 = 5;

/// The binding level of a number as it prints: `7/3` reads as a division, `-2` as a minus sign.
fn num_level(r: &Rat) -> u8 {
    if !r.is_whole() && r.to_text().contains('/') {
        MUL
    } else if r.is_negative() {
        UNARY
    } else {
        ATOM
    }
}

fn level(f: &Formula) -> u8 {
    match f.kind() {
        Kind::Num(r) => num_level(r),
        Kind::Sym(_) | Kind::Call(..) => ATOM,
        Kind::Neg(_) => UNARY,
        Kind::Pow(..) => POW,
        Kind::Mul(..) | Kind::Div(..) => MUL,
        Kind::Add(..) | Kind::Sub(..) => ADD,
    }
}

/// Whether the printed form starts with a minus sign that a minus sign before it would turn into
/// a comment (`--`).
fn starts_with_minus(f: &Formula) -> bool {
    match f.kind() {
        Kind::Neg(_) => true,
        Kind::Num(r) => r.is_negative(),
        _ => false,
    }
}

enum Item<'a> {
    Node(&'a Formula),
    Text(&'static str),
}

/// Prints a formula as it stands, without tidying or canonical form: one space on each side of
/// `+`, `-`, `*` and `/`, none around `^`, the minus sign with no space after it, brackets
/// only where grammar.md section 4.1 needs them to read the tree back. Numbers print as
/// output.md writes them (`7/3`, `0.5`). Charges one step per node.
pub fn print_raw(f: &Formula, budget: &mut Budget) -> Result<String, FormulaError> {
    let mut out = String::new();
    let mut stack: Vec<Item<'_>> = vec![Item::Node(f)];
    while let Some(item) = stack.pop() {
        let node = match item {
            Item::Text(t) => {
                out.push_str(t);
                continue;
            }
            Item::Node(node) => node,
        };
        budget.charge(1)?;
        match node.kind() {
            Kind::Num(r) => out.push_str(&r.to_text()),
            Kind::Sym(s) => out.push_str(s.name()),
            Kind::Neg(a) => {
                out.push('-');
                push_operand(&mut stack, a, level(a) < UNARY || starts_with_minus(a));
            }
            Kind::Call(func, a) => {
                out.push_str(func.name());
                out.push('(');
                stack.push(Item::Text(")"));
                stack.push(Item::Node(a));
            }
            Kind::Add(a, b) | Kind::Sub(a, b) | Kind::Mul(a, b) | Kind::Div(a, b) => {
                let (own, op) = match node.kind() {
                    Kind::Add(..) => (ADD, " + "),
                    Kind::Sub(..) => (ADD, " - "),
                    Kind::Mul(..) => (MUL, " * "),
                    _ => (MUL, " / "),
                };
                push_operand(&mut stack, b, level(b) <= own);
                stack.push(Item::Text(op));
                push_operand(&mut stack, a, level(a) < own);
            }
            Kind::Pow(a, b) => {
                // The exponent may be a minus sign, a power or an atom; the base an atom.
                push_operand(&mut stack, b, level(b) < UNARY);
                stack.push(Item::Text("^"));
                push_operand(&mut stack, a, level(a) <= POW);
            }
        }
    }
    Ok(out)
}

/// Pushes `f` to be printed, in brackets when `bracket` holds.
fn push_operand<'a>(stack: &mut Vec<Item<'a>>, f: &'a Formula, bracket: bool) {
    if bracket {
        stack.push(Item::Text(")"));
        stack.push(Item::Node(f));
        stack.push(Item::Text("("));
    } else {
        stack.push(Item::Node(f));
    }
}

/// Shows the raw tree, for debugging; a formula too large to print within a fixed budget is cut.
impl fmt::Display for Formula {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut budget = Budget::new(Limits {
            steps: 100_000,
            ..Limits::DEFAULT
        });
        match print_raw(self, &mut budget) {
            Ok(text) => f.write_str(&text),
            Err(_) => f.write_str("<formula too large to show>"),
        }
    }
}

impl fmt::Debug for Formula {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Formula({self})")
    }
}

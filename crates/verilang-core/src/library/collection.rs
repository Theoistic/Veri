//! The starting library: lists, sets and maps.
//!
//! The functions of library.md section 4, "Lists, sets and maps": `get` (list,
//! text and map forms), `first`, `last`, `sort`, `unique`, `distinct` (both
//! forms), `tally`, `set`, `list`, `keys`, `values`, `union`, `intersection`,
//! `difference`, `permutations`, `combinations`, `subsets`, finite probability and graph operations. The list forms
//! of `length` and `reverse`, and `min` and `max`, are rows of sections 2 and
//! 3 and live in their files. `library/call.rs` states the calling convention.
//!
//! - **Equality and order.** Membership, `unique`, `distinct`, `tally` and the
//!   sets use the language's equality, which `Value`'s `Eq` agrees with: `1 km`
//!   and `1000 m` are one item, and the first one met is kept with its
//!   spelling. Two forms of a constant with no canonical form (`pi` and
//!   `sqrt(pi)^2`) are decided by the evaluator before the call, which gives
//!   each the first form of its value (`eval/same.rs`). `sort` uses the language's order (`value::compare`, text in the
//!   dictionary order of `value::text_order`), and is a stable merge sort of
//!   its own, so equal items keep their order and nothing can panic.
//! - **Ranges** are accepted wherever a list of whole numbers is. A range is
//!   read through [`Items`] and turned into a list only when the result is one
//!   (`sort`, `unique`, `set`, `tally`, the three enumerations); `get`,
//!   `first`, `last` and `distinct` never build it. Before a range is built
//!   its list's memory is checked against what remains, so a range too large
//!   to hold is `out_of_memory` before anything is allocated.
//! - **Costs.** The evaluator charges the library cost (`sort` its own). Every
//!   loop here runs over the items given or over the items of the result, both
//!   of which the evaluator charges. No function here performs a number
//!   operation by its definition except the counting in `tally`, whose counts
//!   fit in one limb and so cost nothing. Comparisons made to find equal items
//!   are not charged: their number depends on the algorithm, and the guide's
//!   costs must not (section 6.5).
//! - **Enumerations.** `permutations`, `combinations` and `subsets` first
//!   compute exactly `N`, the number of lists the result would have, and
//!   refuse with `too_many_cases` (`N cases is more than the budget of M
//!   steps`) when `N` is greater than `M`, the steps that remain (output.md
//!   section 5, the notes under "Running the program"). Then the memory of the
//!   result's lists is checked before any is built.
//! - Every error points at the function name (output.md section 5: "for a
//!   call, the function name"), so each [`LiteralProblem`] has `arg: None`.
//! - Each rule a literal argument can break is one function used by both
//!   [`call`] and [`precheck`]: [`char_at`] and [`size_problem`].
//!
//! **Choices where the documents are silent** (each also noted at its code):
//! a negative `size` of `combinations` is `invalid_argument` with the `Nat`
//! phrase (`combinations needs a whole number of at least 0, found -1`), and a
//! `size` above the length gives `[]`; when `N` itself would have more digits
//! than `max(Limits::number_digits, 20)` the refusal is `number_too_large`,
//! since `N` cannot be written; the hint of `missing_key` (`test with: …
//! contains …`) is given with no fill-ins, because it shows the arguments as
//! written in the program, which only the evaluator has.

use std::cmp::Ordering;

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use super::call::{LibCx, LibError};
use super::precheck::{LiteralProblem, NAT_NEEDS};
use super::signature::signatures;
use super::table::FUNCTIONS;
use crate::budget::{BudgetError, memory};
use crate::num::{Int, Rat};
use crate::syntax::{Delivery, ErrorKind};
use crate::value::{RangeIter, Value, compare, range_get, range_len};

/// The hint of `missing_key` and of `too_many_cases`: each kind's first.
const FIRST_HINT: usize = 0;

/// The fewest digits the count of an enumeration may have before it is
/// refused as too long to write: the digits of `u64::MAX`, so a count that
/// could still be within a step budget is always computed exactly.
const COUNT_DIGITS_FLOOR: u64 = 20;

/// Calls the function `name` if this file holds it. `None` for a function of
/// another section.
pub(super) fn call(
    name: &str,
    row: usize,
    overload: usize,
    args: &[Value],
    cx: &mut LibCx<'_>,
) -> Option<Result<Value, LibError>> {
    if !FUNCTIONS
        .get(row)
        .is_some_and(|f| f.delivery == Delivery::Milestone1)
    {
        return None;
    }
    let result = match (name, overload) {
        ("get", 0) => get_list(args),
        ("get", 1) => get_text(args),
        ("get", 2) => get_map(args, cx),
        ("first", _) => end(name, args, End::First),
        ("last", _) => end(name, args, End::Last),
        ("sort", _) => sort(name, args, cx),
        ("unique", _) => unique(name, args, cx),
        ("position", 0) => position_in_list(name, args, cx),
        ("position", _) => position_in_text(name, args, cx),
        ("distinct", 0) => Ok(Value::Bool(all_distinct(args.iter()))),
        ("distinct", _) => distinct_list(name, args),
        ("tally", _) => tally(name, args, cx),
        ("set", _) => set(name, args, cx),
        ("list", _) => list_of_set(name, args),
        ("keys", _) => keys(name, args),
        ("values", _) => values(name, args),
        ("union", _) => union(name, args),
        ("intersection", _) => intersection(name, args),
        ("difference", _) => difference(name, args),
        ("permutations", _) => permutations(name, args, cx),
        ("combinations", _) => combinations(name, args, cx),
        ("subsets", _) => subsets(name, args, cx),
        (
            "reachable" | "shortest_path" | "connected" | "has_cycle" | "dependencies"
            | "topological_sort" | "dependency_layers" | "flatten" | "reshape" | "transpose"
            | "blocks" | "matmul" | "assignments" | "bidirectional_path" | "cheapest_path"
            | "astar_path" | "path_cost",
            _,
        ) => super::algorithms::call(name, args, cx),
        ("probability", _) => probability(name, args, cx),
        _ => return None,
    };
    Some(result)
}

/// The literal rules of the function `name`, if this file holds it: a
/// position outside a literal text in `get`, and a negative literal `size` in
/// `combinations`.
pub(super) fn precheck(name: &str, row: usize, args: &[Option<Value>]) -> Option<LiteralProblem> {
    let overload = signatures().iter().find(|s| s.row == row)?.overload;
    match (name, overload) {
        ("get", 1) => {
            let (Some(Some(Value::Text(t))), Some(Some(Value::Number(p)))) =
                (args.first(), args.get(1))
            else {
                return None;
            };
            // A position that is not whole is `check_literals`' error.
            char_at(t, &p.to_int()?).err()
        }
        ("position", 1) => match args {
            [Some(Value::Text(text)), Some(Value::Text(piece))] => {
                piece_position(text, piece).err()
            }
            _ => None,
        },
        ("combinations", _) => {
            let Some(Some(Value::Number(size))) = args.get(1) else {
                return None;
            };
            size_problem(&size.to_int()?)
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Errors.

/// A value of a kind the checker should have refused: a bug in the
/// interpreter, never a program's error.
pub(super) fn unexpected(name: &str) -> LibError {
    LibError::Problem(LiteralProblem::new(
        ErrorKind::Internal,
        vec![format!("{name} was given a value of the wrong kind")],
    ))
}

/// `out_of_range`: `position 5 is outside 1..3`.
fn out_of_range(position: &Int, len: &Int) -> LiteralProblem {
    LiteralProblem::new(
        ErrorKind::OutOfRange,
        vec![position.to_string(), len.to_string()],
    )
}

/// `empty_collection`: `first of an empty list`.
fn empty(name: &str) -> LibError {
    LibError::Problem(LiteralProblem::new(
        ErrorKind::EmptyCollection,
        vec![name.to_string()],
    ))
}

/// Refused with `out_of_memory` when `bytes` more would pass the memory
/// budget: what a value about to be built will at least be charged.
pub(super) fn ensure_memory(cx: &LibCx<'_>, bytes: u64) -> Result<(), LibError> {
    let budget = &*cx.budget;
    let remaining = budget
        .limits()
        .memory_bytes
        .saturating_sub(budget.memory_used());
    if bytes > remaining {
        Err(LibError::Budget(BudgetError::Memory))
    } else {
        Ok(())
    }
}

/// The least memory a list or set of `n` items is charged, not counting the
/// items: 16, plus 8 per item.
fn list_bytes(n: u64) -> u64 {
    memory::VALUE.saturating_add(n.saturating_mul(memory::LIST_ITEM))
}

// ---------------------------------------------------------------------------
// Reading arguments.

/// The items of a list argument: a list, or a range read without building it.
pub(super) enum Items<'a> {
    List(&'a [Value]),
    Range(&'a Int, &'a Int),
}

impl<'a> Items<'a> {
    pub(super) fn of(name: &str, value: &'a Value) -> Result<Items<'a>, LibError> {
        match value {
            Value::List(items) => Ok(Items::List(items)),
            Value::Range(lo, hi) => Ok(Items::Range(lo, hi)),
            _ => Err(unexpected(name)),
        }
    }

    pub(super) fn len(&self) -> Int {
        match self {
            Items::List(items) => Int::from_usize(items.len()),
            Items::Range(lo, hi) => range_len(lo, hi),
        }
    }

    /// The items as a list. A range's list memory is checked first.
    pub(super) fn to_vec(&self, cx: &LibCx<'_>) -> Result<Vec<Value>, LibError> {
        match self {
            Items::List(items) => Ok(items.to_vec()),
            Items::Range(lo, hi) => {
                let n = range_len(lo, hi)
                    .to_u64()
                    .ok_or(LibError::Budget(BudgetError::Memory))?;
                ensure_memory(cx, list_bytes(n))?;
                Ok(RangeIter::new(lo, hi).map(number).collect())
            }
        }
    }
}

// Each position is one equally likely outcome, including duplicates.
fn probability(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let Value::List(items) = only(name, args)? else {
        return Err(unexpected(name));
    };
    if items.is_empty() {
        return Err(empty(name));
    }
    let success = items
        .iter()
        .filter(|v| matches!(v, Value::Bool(true)))
        .count();
    let ratio = Rat::new(Int::from_usize(success), Int::from_usize(items.len()))
        .map_err(|_| unexpected(name))?;
    cx.budget.charge_other_op(&[&ratio])?;
    Ok(Value::Number(ratio))
}

fn number(n: Int) -> Value {
    Value::Number(Rat::from_int(n))
}

/// The one argument of a one-argument form.
fn only<'a>(name: &str, args: &'a [Value]) -> Result<&'a Value, LibError> {
    match args {
        [one] => Ok(one),
        _ => Err(unexpected(name)),
    }
}

/// The two arguments of a two-argument form.
fn pair<'a>(name: &str, args: &'a [Value]) -> Result<(&'a Value, &'a Value), LibError> {
    match args {
        [a, b] => Ok((a, b)),
        _ => Err(unexpected(name)),
    }
}

/// A whole-number argument, which the evaluator has checked.
fn whole(name: &str, value: &Value) -> Result<Int, LibError> {
    match value {
        Value::Number(n) => n.to_int().ok_or_else(|| unexpected(name)),
        _ => Err(unexpected(name)),
    }
}

fn set_arg<'a>(name: &str, value: &'a Value) -> Result<&'a BTreeSet<Value>, LibError> {
    match value {
        Value::Set(items) => Ok(items),
        _ => Err(unexpected(name)),
    }
}

fn map_arg<'a>(name: &str, value: &'a Value) -> Result<&'a BTreeMap<Value, Value>, LibError> {
    match value {
        Value::Map(entries) => Ok(entries),
        _ => Err(unexpected(name)),
    }
}

// ---------------------------------------------------------------------------
// get, first, last.

/// `get(xs, position)`: counts from 1; a range is read without building it.
fn get_list(args: &[Value]) -> Result<Value, LibError> {
    let name = "get";
    let (xs, position) = pair(name, args)?;
    let position = whole(name, position)?;
    match Items::of(name, xs)? {
        Items::List(items) => position
            .to_usize()
            .and_then(|p| p.checked_sub(1))
            .and_then(|i| items.get(i))
            .cloned()
            .ok_or_else(|| out_of_range(&position, &Int::from_usize(items.len())).into()),
        Items::Range(lo, hi) => match range_get(lo, hi, &position) {
            Some(n) => Ok(number(n)),
            None => Err(out_of_range(&position, &range_len(lo, hi)).into()),
        },
    }
}

/// `get(t, position)`: one character as a reader sees it.
fn get_text(args: &[Value]) -> Result<Value, LibError> {
    let name = "get";
    let (text, position) = pair(name, args)?;
    let Value::Text(text) = text else {
        return Err(unexpected(name));
    };
    Ok(char_at(text, &whole(name, position)?)?)
}

/// The character of `text` at `position`, counting from 1, or `out_of_range`
/// with the number of characters. Used by `call` and `precheck`.
fn char_at(text: &str, position: &Int) -> Result<Value, LiteralProblem> {
    let found = position
        .to_usize()
        .and_then(|p| p.checked_sub(1))
        .and_then(|i| crate::unicode::graphemes(text).nth(i));
    match found {
        Some(c) => Ok(Value::text(c)),
        None => {
            let len = Int::from_usize(crate::unicode::grapheme_count(text));
            Err(out_of_range(position, &len))
        }
    }
}

/// `get(m, key)`: a missing key is `missing_key`, `key not found: "b"`. The
/// hint, `test with: m contains "b"`, shows the two arguments as written in
/// the program; the evaluator fills it in (a choice: see the module comment).
fn get_map(args: &[Value], cx: &LibCx<'_>) -> Result<Value, LibError> {
    let name = "get";
    let (m, key) = pair(name, args)?;
    match map_arg(name, m)?.get(key) {
        Some(v) => Ok(v.clone()),
        None => Err(LibError::Problem(LiteralProblem {
            hint: Some((FIRST_HINT, Vec::new())),
            ..LiteralProblem::new(ErrorKind::MissingKey, vec![key.full_text(cx.types)])
        })),
    }
}

// ---------------------------------------------------------------------------
// position.

/// `missing_key` for an item or piece that is not there: `key not found:
/// "z"`, with the hint of `get` on a map, `test with: xs contains "z"`,
/// which the evaluator fills in with the arguments as written.
fn not_found(found: String) -> LiteralProblem {
    LiteralProblem {
        hint: Some((FIRST_HINT, Vec::new())),
        ..LiteralProblem::new(ErrorKind::MissingKey, vec![found])
    }
}

/// `position(xs, x)`: the position, from 1, of the first item equal to `x`
/// by the language's equality. A range is read without building it.
fn position_in_list(name: &str, args: &[Value], cx: &LibCx<'_>) -> Result<Value, LibError> {
    let (xs, x) = pair(name, args)?;
    let missing = || LibError::from(not_found(x.full_text(cx.types)));
    match Items::of(name, xs)? {
        Items::List(items) => items
            .iter()
            .position(|item| item == x)
            .map(|i| number(Int::from_usize(i.saturating_add(1))))
            .ok_or_else(missing),
        Items::Range(lo, hi) => match x {
            Value::Number(n) => match n.to_int() {
                Some(k) if lo <= &k && &k <= hi => Ok(number(&(&k - lo) + &Int::from_i64(1))),
                _ => Err(missing()),
            },
            _ => Err(missing()),
        },
    }
}

/// `position(t, piece)`: see [`piece_position`].
fn position_in_text(name: &str, args: &[Value], _cx: &LibCx<'_>) -> Result<Value, LibError> {
    let (Value::Text(t), Value::Text(piece)) = pair(name, args)? else {
        return Err(unexpected(name));
    };
    Ok(piece_position(t, piece)?)
}

/// The position, in characters from 1, of the first occurrence of `piece` in
/// `t` at character boundaries, as `contains` matches. The empty piece is at
/// position 1, as every text contains it (a choice). Used by `call` and
/// `precheck`.
fn piece_position(t: &str, piece: &str) -> Result<Value, LiteralProblem> {
    let mut found = String::new();
    crate::value::write_quoted(&mut found, piece);
    match super::text::first_match(t, piece) {
        Some(start) => Ok(number(Int::from_usize(start.saturating_add(1)))),
        None => Err(not_found(found)),
    }
}

#[derive(Clone, Copy)]
enum End {
    First,
    Last,
}

/// `first(xs)` and `last(xs)`: an empty list is `empty_collection`.
fn end(name: &str, args: &[Value], which: End) -> Result<Value, LibError> {
    let found = match Items::of(name, only(name, args)?)? {
        Items::List(items) => match which {
            End::First => items.first().cloned(),
            End::Last => items.last().cloned(),
        },
        Items::Range(lo, hi) if lo <= hi => Some(number(match which {
            End::First => lo.clone(),
            End::Last => hi.clone(),
        })),
        Items::Range(..) => None,
    };
    found.ok_or_else(|| empty(name))
}

// ---------------------------------------------------------------------------
// sort, unique, distinct, tally.

/// The language's order between two items of one ordered type; the printing
/// order, which agrees with it, for any other pair the checker let through.
fn order(a: &Value, b: &Value) -> Ordering {
    compare(a, b).unwrap_or_else(|| a.cmp(b))
}

/// A stable merge sort. Its depth is the base-2 logarithm of the length, and
/// it cannot panic whatever the comparison does.
pub(super) fn merge_sort(mut items: Vec<Value>) -> Vec<Value> {
    if items.len() <= 1 {
        return items;
    }
    let right = items.split_off(items.len() / 2);
    merge(merge_sort(items), merge_sort(right))
}

/// Merges two sorted runs, taking from the left run unless the right item is
/// strictly smaller, so equal items keep their order.
fn merge(left: Vec<Value>, right: Vec<Value>) -> Vec<Value> {
    let mut out = Vec::with_capacity(left.len().saturating_add(right.len()));
    let mut l = left.into_iter().peekable();
    let mut r = right.into_iter().peekable();
    loop {
        let take_left = match (l.peek(), r.peek()) {
            (Some(a), Some(b)) => order(b, a) != Ordering::Less,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => break,
        };
        if let Some(item) = if take_left { l.next() } else { r.next() } {
            out.push(item);
        }
    }
    out
}

/// `sort(xs)`: rising order, equal items in their original order.
fn sort(name: &str, args: &[Value], cx: &LibCx<'_>) -> Result<Value, LibError> {
    let items = Items::of(name, only(name, args)?)?;
    let sorted = match items {
        // A range is in rising order already.
        Items::Range(..) => items.to_vec(cx)?,
        Items::List(list) => merge_sort(list.to_vec()),
    };
    Ok(Value::list(sorted))
}

/// `unique(xs)`: the first appearance of each item, in order.
fn unique(name: &str, args: &[Value], cx: &LibCx<'_>) -> Result<Value, LibError> {
    let items = Items::of(name, only(name, args)?)?;
    match items {
        // The items of a range are all different.
        Items::Range(..) => Ok(Value::list(items.to_vec(cx)?)),
        Items::List(list) => {
            let mut seen: BTreeSet<&Value> = BTreeSet::new();
            let kept = list
                .iter()
                .filter(|item| seen.insert(item))
                .cloned()
                .collect();
            Ok(Value::list(kept))
        }
    }
}

/// Whether no two of the values are equal.
fn all_distinct<'a>(values: impl Iterator<Item = &'a Value>) -> bool {
    let mut seen: BTreeSet<&Value> = BTreeSet::new();
    for v in values {
        if !seen.insert(v) {
            return false;
        }
    }
    true
}

/// `distinct(xs)`. The items of a range are always distinct.
fn distinct_list(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let distinct = match Items::of(name, only(name, args)?)? {
        Items::List(items) => all_distinct(items.iter()),
        Items::Range(..) => true,
    };
    Ok(Value::Bool(distinct))
}

/// `tally(xs)`: each value with how many times it occurs. Of two equal items
/// the key is the first, with its spelling. The counts fit in one limb, so
/// counting costs nothing beyond the items (guide section 6.5).
fn tally(name: &str, args: &[Value], cx: &LibCx<'_>) -> Result<Value, LibError> {
    let items = Items::of(name, only(name, args)?)?;
    let mut counts: BTreeMap<Value, u64> = BTreeMap::new();
    match items {
        Items::List(list) => {
            for item in list {
                let count = counts.entry(item.clone()).or_insert(0);
                *count = count.saturating_add(1);
            }
        }
        Items::Range(lo, hi) => {
            let n = range_len(lo, hi)
                .to_u64()
                .ok_or(LibError::Budget(BudgetError::Memory))?;
            ensure_memory(
                cx,
                memory::VALUE.saturating_add(n.saturating_mul(memory::MAP_ENTRY)),
            )?;
            for item in RangeIter::new(lo, hi) {
                counts.insert(number(item), 1);
            }
        }
    }
    let map = counts
        .into_iter()
        .map(|(k, n)| (k, Value::Number(Rat::from_u64(n))))
        .collect();
    Ok(Value::Map(Rc::new(map)))
}

// ---------------------------------------------------------------------------
// Sets and maps.

/// `set(xs)`: of two equal items the first is kept.
fn set(name: &str, args: &[Value], cx: &LibCx<'_>) -> Result<Value, LibError> {
    match Items::of(name, only(name, args)?)? {
        Items::List(items) => Ok(Value::set_from(items.iter().cloned())),
        Items::Range(lo, hi) => {
            let n = range_len(lo, hi)
                .to_u64()
                .ok_or(LibError::Budget(BudgetError::Memory))?;
            ensure_memory(cx, list_bytes(n))?;
            Ok(Value::set_from(RangeIter::new(lo, hi).map(number)))
        }
    }
}

/// `list(s)`: the items in printing order.
fn list_of_set(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let items = set_arg(name, only(name, args)?)?;
    Ok(Value::list(items.iter().cloned().collect()))
}

/// `keys(m)`: in printing order.
fn keys(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let entries = map_arg(name, only(name, args)?)?;
    Ok(Value::list(entries.keys().cloned().collect()))
}

/// `values(m)`: in the order of their keys.
fn values(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let entries = map_arg(name, only(name, args)?)?;
    Ok(Value::list(entries.values().cloned().collect()))
}

/// `union(a, b)`: the items of `a`, then those of `b` not equal to one of
/// them, so of two equal items the one in `a` is kept.
fn union(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let (a, b) = pair(name, args)?;
    let (a, b) = (set_arg(name, a)?, set_arg(name, b)?);
    Ok(Value::set_from(a.iter().chain(b.iter()).cloned()))
}

/// `intersection(a, b)`: the items of `a` that are in `b`, as `a` has them.
fn intersection(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let (a, b) = pair(name, args)?;
    let (a, b) = (set_arg(name, a)?, set_arg(name, b)?);
    Ok(Value::set_from(
        a.iter().filter(|item| b.contains(*item)).cloned(),
    ))
}

/// `difference(a, b)`: the items of `a` that are not in `b`.
fn difference(name: &str, args: &[Value]) -> Result<Value, LibError> {
    let (a, b) = pair(name, args)?;
    let (a, b) = (set_arg(name, a)?, set_arg(name, b)?);
    Ok(Value::set_from(
        a.iter().filter(|item| !b.contains(*item)).cloned(),
    ))
}

// ---------------------------------------------------------------------------
// permutations, combinations, subsets.

/// The most digits a count may have before it is refused as too long to
/// write.
fn count_digits(cx: &LibCx<'_>) -> u64 {
    cx.limits.number_digits.max(COUNT_DIGITS_FLOOR)
}

/// Refuses a count with more than `digits` digits.
fn fits(count: &Int, digits: u64) -> Result<(), LibError> {
    if count.fits_digits(digits) {
        Ok(())
    } else {
        Err(LibError::Budget(BudgetError::Digits))
    }
}

/// `n!`, the number of orderings of `n` items. Each partial product is at
/// most `n!`, so the loop stops as soon as one is too long; it runs at most
/// about `digits` rounds.
fn permutation_count(n: &Int, digits: u64) -> Result<Int, LibError> {
    let mut count = Int::one();
    let mut i = Int::from_i64(2);
    while i <= *n {
        count = &count * &i;
        fits(&count, digits)?;
        i = &i + &Int::one();
    }
    Ok(count)
}

/// `C(n, k)`, the number of choices of `k` of `n` items: 0 when `k` is above
/// `n`. With `j = min(k, n - k)`, the loop computes `C(n, i)` for `i` up to
/// `j`, each exactly (`C(n, i + 1) = C(n, i) * (n - i) / (i + 1)`), and each
/// at most `C(n, j)`, so it stops as soon as one is too long. Before it, a
/// lower bound refuses a count that must be too long: `C(n, j) >= q^j >=
/// 2^(L * j)` with `q = floor(n / j)` and `L = floor(log2(q))`, and `2^B`
/// has more than `digits` digits once `B * 0.30102 >= digits`, since
/// `log10(2) > 0.30102`.
fn combination_count(n: &Int, k: &Int, digits: u64) -> Result<Int, LibError> {
    if k.is_negative() || k > n {
        return Ok(Int::zero());
    }
    let rest = n - k;
    let j = if rest < *k { rest } else { k.clone() };
    if j.is_zero() {
        return Ok(Int::one());
    }
    let q = n
        .div_rem_trunc(&j)
        .map(|(q, _)| q)
        .unwrap_or_else(|_| Int::one());
    let log2_q = q.bit_len().saturating_sub(1);
    let bits = &Int::from_u64(log2_q) * &j;
    let lower = &bits * &Int::from_u64(30_102);
    let limit = &Int::from_u64(digits) * &Int::from_u64(100_000);
    if lower >= limit {
        return Err(LibError::Budget(BudgetError::Digits));
    }
    let mut count = Int::one();
    let mut i = Int::zero();
    while i < j {
        let next = &i + &Int::one();
        let product = &count * &(n - &i);
        count = product
            .div_rem_trunc(&next)
            .map(|(q, _)| q)
            .map_err(|_| unexpected("combinations"))?;
        fits(&count, digits)?;
        i = next;
    }
    Ok(count)
}

/// `2^n`, the number of subsets of `n` items. `2^n` has more than `digits`
/// digits once `n >= 4 * digits`, since `16^digits > 10^digits`.
fn subset_count(n: &Int, digits: u64) -> Result<Int, LibError> {
    let bound = Int::from_u64(digits.saturating_mul(4));
    let Some(e) = n.to_u64().filter(|_| *n < bound) else {
        return Err(LibError::Budget(BudgetError::Digits));
    };
    let count = Int::from_i64(2).pow(e);
    fits(&count, digits)?;
    Ok(count)
}

/// Refuses a result of `count` lists when that is more than the steps that
/// remain, then checks the least memory of the result: the outer list and
/// `count` inner lists holding `inner_items` items in all. Gives the count.
fn ensure_fits(cx: &LibCx<'_>, count: &Int, inner_items: u64) -> Result<u64, LibError> {
    let remaining = cx.budget.steps_remaining();
    let n = match count.to_u64() {
        Some(n) if n <= remaining => n,
        _ => {
            return Err(LibError::Problem(LiteralProblem {
                hint: Some((FIRST_HINT, Vec::new())),
                ..LiteralProblem::new(
                    ErrorKind::TooManyCases,
                    vec![count.to_string(), remaining.to_string()],
                )
            }));
        }
    };
    let bytes = list_bytes(n)
        .saturating_add(n.saturating_mul(memory::VALUE))
        .saturating_add(inner_items.saturating_mul(memory::LIST_ITEM));
    ensure_memory(cx, bytes)?;
    Ok(n)
}

/// `permutations(xs)`: every ordering, in the order produced by position:
/// `permutations([1, 2, 3])` is `[[1, 2, 3], [1, 3, 2], [2, 1, 3], …]`.
/// Items in different positions count as different even when equal.
fn permutations(name: &str, args: &[Value], cx: &LibCx<'_>) -> Result<Value, LibError> {
    let items = Items::of(name, only(name, args)?)?;
    let len = items.len();
    let count = permutation_count(&len, count_digits(cx))?;
    let n = len.to_u64().unwrap_or(u64::MAX);
    let total = ensure_fits(cx, &count, count.to_u64().unwrap_or(0).saturating_mul(n))?;
    // `n! <= total <= u64::MAX`, so `n <= 20`: the recursion is that deep.
    let items = items.to_vec(cx)?;
    let mut out = Vec::with_capacity(usize::try_from(total).unwrap_or(0));
    let mut used = vec![false; items.len()];
    let mut current = Vec::with_capacity(items.len());
    permute(&items, &mut used, &mut current, &mut out);
    Ok(Value::list(out))
}

/// Appends every ordering of the unused items after `current`, smallest
/// position first.
fn permute(items: &[Value], used: &mut [bool], current: &mut Vec<Value>, out: &mut Vec<Value>) {
    if current.len() == items.len() {
        out.push(Value::list(current.clone()));
        return;
    }
    for (i, item) in items.iter().enumerate() {
        let Some(slot) = used.get_mut(i) else {
            continue;
        };
        if *slot {
            continue;
        }
        *slot = true;
        current.push(item.clone());
        permute(items, used, current, out);
        current.pop();
        if let Some(slot) = used.get_mut(i) {
            *slot = false;
        }
    }
}

/// The literal rule of `combinations`: a negative `size` is
/// `invalid_argument`. library.md states no range for `size`; a choice, as a
/// count of items cannot be negative. Used by `call` and `precheck`.
fn size_problem(size: &Int) -> Option<LiteralProblem> {
    size.is_negative().then(|| {
        LiteralProblem::new(
            ErrorKind::InvalidArgument,
            vec![
                "combinations".to_string(),
                NAT_NEEDS.to_string(),
                size.to_string(),
            ],
        )
    })
}

/// `combinations(xs, size)`: every choice of `size` items, each in the list's
/// order, listed in order of position: `combinations([1, 2, 3], 2)` is
/// `[[1, 2], [1, 3], [2, 3]]`. A `size` above the length gives `[]`.
fn combinations(name: &str, args: &[Value], cx: &LibCx<'_>) -> Result<Value, LibError> {
    let (xs, size) = pair(name, args)?;
    let items = Items::of(name, xs)?;
    let size = whole(name, size)?;
    if let Some(problem) = size_problem(&size) {
        return Err(problem.into());
    }
    let count = combination_count(&items.len(), &size, count_digits(cx))?;
    let k = size.to_u64().unwrap_or(u64::MAX);
    let total = ensure_fits(cx, &count, count.to_u64().unwrap_or(0).saturating_mul(k))?;
    let mut out = Vec::with_capacity(usize::try_from(total).unwrap_or(0));
    if total == 1 && k == 0 {
        // The one empty choice; the items are not needed.
        out.push(Value::list(Vec::new()));
    } else if total > 0 {
        let items = items.to_vec(cx)?;
        let k = usize::try_from(k).map_err(|_| LibError::Budget(BudgetError::Memory))?;
        choose(&items, k, &mut out);
    }
    Ok(Value::list(out))
}

/// Appends every choice of `k` of the items, in order of position, without
/// recursion: the positions chosen move like the digits of a counter.
fn choose(items: &[Value], k: usize, out: &mut Vec<Value>) {
    let n = items.len();
    let Some(top) = n.checked_sub(k) else {
        return;
    };
    let mut chosen: Vec<usize> = (0..k).collect();
    loop {
        out.push(Value::list(
            chosen
                .iter()
                .filter_map(|&i| items.get(i).cloned())
                .collect(),
        ));
        // The last position that can still move right: position `i` can
        // hold at most `top + i`.
        let movable = chosen
            .iter()
            .enumerate()
            .rev()
            .find(|&(i, &p)| p < top.saturating_add(i))
            .map(|(i, &p)| (i, p));
        let Some((i, p)) = movable else {
            return;
        };
        for (offset, slot) in chosen.iter_mut().skip(i).enumerate() {
            *slot = p.saturating_add(1).saturating_add(offset);
        }
    }
}

/// `subsets(xs)`: all `2^n`, by size, smallest first, and within one size in
/// order of position: `subsets([1, 2])` is `[[], [1], [2], [1, 2]]`.
fn subsets(name: &str, args: &[Value], cx: &LibCx<'_>) -> Result<Value, LibError> {
    let items = Items::of(name, only(name, args)?)?;
    let len = items.len();
    let count = subset_count(&len, count_digits(cx))?;
    // Each item is in half of the subsets.
    let n = len.to_u64().unwrap_or(u64::MAX);
    let inner = (count.to_u64().unwrap_or(0) / 2).saturating_mul(n);
    let total = ensure_fits(cx, &count, inner)?;
    // `2^n <= total <= u64::MAX`, so `n < 64`.
    let items = items.to_vec(cx)?;
    let mut out = Vec::with_capacity(usize::try_from(total).unwrap_or(0));
    for k in 0..=items.len() {
        choose(&items, k, &mut out);
    }
    Ok(Value::list(out))
}

#[cfg(test)]
#[path = "collection_tests.rs"]
mod tests;

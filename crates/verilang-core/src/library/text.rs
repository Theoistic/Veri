//! The starting library: text.
//!
//! The functions of library.md section 3, "Text". `library/call.rs` states the
//! calling convention.
//!
//! A character is an extended grapheme cluster ([`crate::unicode::graphemes`]).
//! Positions and lengths count characters. Matching (`split`, `replace`,
//! `occurrences`, `starts_with`, `ends_with`, and the `contains` operator
//! through [`contains_piece`]) accepts a match only where both of its ends are
//! character boundaries of the text searched, so it never matches part of a
//! character (library.md section 1; implementation guide section 6.10).
//!
//! This file also holds the list, set, map and range forms of `length` and the
//! list form of `reverse`: library.md states them in the Notes cells of rows of
//! section 3, and the table keeps their rows in section 3.
//!
//! **Choices where the documents are silent** (each also noted at its code):
//!
//! - `replace` with an empty `old` is `invalid_argument`, like an empty
//!   `separator` of `split` and an empty `piece` of `occurrences`.
//! - `starts_with` and `ends_with` with an empty piece are true, as
//!   `t contains ""` is.
//! - The wording of the three empty-text errors is the `…needs…` phrase in
//!   [`SPLIT_NEEDS`], [`OCCURRENCES_NEEDS`] and [`REPLACE_NEEDS`].
//! - "Spaces, tabs and line breaks" of `words` and `trim` are the characters
//!   U+0020, U+0009 and U+000A, each standing alone as a character; a line
//!   break in Veri text is a line feed (grammar.md section 2), and a space that
//!   carries a combining mark is a different character.
//! - A result that could be huge (`replace`, `join`, `text`, and `reverse` of a
//!   range) is sized before it is built and refused with `out_of_memory` when
//!   its UTF-8 bytes alone pass the memory that remains. The evaluator charges
//!   the result by characters afterwards, as the table says.
//! - `text(x)` charges a number operation for each number it writes in
//!   decimal (implementation guide section 6.5: "conversion to or from
//!   decimal text"), and one step for each value it visits below the items of
//!   its argument, which the evaluator has not counted.

use std::rc::Rc;

use super::call::{LibCx, LibError};
use super::precheck::LiteralProblem;
use crate::budget::{BudgetError, memory};
use crate::num::Rat;
use crate::syntax::ErrorKind;
use crate::types::Types;
use crate::value::{Value, range_len, text_of, write_quoted};

/// What `invalid_argument` says `split` needs (library.md section 3: "An
/// empty `separator` is an error").
pub(super) const SPLIT_NEEDS: &str = "a separator that is not empty";

/// What `invalid_argument` says `occurrences` needs (library.md section 3:
/// "An empty `piece` is an error").
pub(super) const OCCURRENCES_NEEDS: &str = "a piece that is not empty";

/// What `invalid_argument` says `replace` needs. library.md does not say
/// what an empty `old` does; it is refused like the empty separator of
/// `split`, since "every occurrence" of empty text has no answer.
pub(super) const REPLACE_NEEDS: &str = "a text to replace that is not empty";

/// Calls the function `name` if this file holds it.
pub(super) fn call(
    name: &str,
    row: usize,
    overload: usize,
    args: &[Value],
    cx: &mut LibCx<'_>,
) -> Option<Result<Value, LibError>> {
    // Every form of this section is told apart by its argument values; the
    // row and overload say nothing more.
    let _ = (row, overload);
    let result = match name {
        "length" => length(args, cx),
        "lower" => one_text(name, args).map(|t| text_value(crate::unicode::to_lower(t))),
        "upper" => one_text(name, args).map(|t| text_value(crate::unicode::to_upper(t))),
        "reverse" => reverse(args, cx),
        "split" => split_call(args),
        "join" => join_call(args, cx),
        "occurrences" => occurrences_call(args),
        "words" => one_text(name, args).map(|t| text_list(words(t))),
        "trim" => one_text(name, args).map(|t| Value::text(trim(t))),
        "replace" => replace_call(args, cx),
        "starts_with" => two_texts(name, args).map(|(t, p)| Value::Bool(starts_with(t, p))),
        "ends_with" => two_texts(name, args).map(|(t, p)| Value::Bool(ends_with(t, p))),
        "text" => text_call(args, cx),
        _ => return None,
    };
    Some(result)
}

/// The literal rules of the function `name`, if this file holds it.
pub(super) fn precheck(name: &str, row: usize, args: &[Option<Value>]) -> Option<LiteralProblem> {
    let _ = row;
    let rule = empty_rule(name)?;
    match args.get(rule.arg) {
        Some(Some(Value::Text(t))) => not_empty(name, rule, t),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// The one validation of this section: a text argument that must not be empty.

/// Which argument of a function must not be empty, and what the error says it
/// needs.
#[derive(Clone, Copy)]
struct EmptyRule {
    arg: usize,
    needs: &'static str,
}

fn empty_rule(name: &str) -> Option<EmptyRule> {
    match name {
        "split" => Some(EmptyRule {
            arg: 1,
            needs: SPLIT_NEEDS,
        }),
        "occurrences" => Some(EmptyRule {
            arg: 1,
            needs: OCCURRENCES_NEEDS,
        }),
        "replace" => Some(EmptyRule {
            arg: 1,
            needs: REPLACE_NEEDS,
        }),
        _ => None,
    }
}

/// `invalid_argument` when `t` is empty: `split needs a separator that is
/// not empty, found ""`, pointing at the argument.
fn not_empty(name: &str, rule: EmptyRule, t: &str) -> Option<LiteralProblem> {
    if !t.is_empty() {
        return None;
    }
    let mut found = String::new();
    write_quoted(&mut found, t);
    let mut problem = LiteralProblem::new(
        ErrorKind::InvalidArgument,
        vec![name.to_string(), rule.needs.to_string(), found],
    );
    problem.arg = Some(rule.arg);
    Some(problem)
}

/// Checks the argument of `name` that must not be empty, if it has one.
fn check_not_empty(name: &str, args: &[Value]) -> Result<(), LibError> {
    let Some(rule) = empty_rule(name) else {
        return Ok(());
    };
    if let Some(Value::Text(t)) = args.get(rule.arg)
        && let Some(problem) = not_empty(name, rule, t)
    {
        return Err(LibError::Problem(problem));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Arguments.

/// An argument of a kind the checker should never let through: a bug.
fn internal(name: &str) -> LibError {
    LibError::Problem(LiteralProblem::new(
        ErrorKind::Internal,
        vec![format!("{name} was given an argument of the wrong kind")],
    ))
}

fn text_arg<'a>(name: &str, args: &'a [Value], i: usize) -> Result<&'a str, LibError> {
    match args.get(i) {
        Some(Value::Text(t)) => Ok(&**t),
        _ => Err(internal(name)),
    }
}

fn one_text<'a>(name: &str, args: &'a [Value]) -> Result<&'a str, LibError> {
    if args.len() != 1 {
        return Err(internal(name));
    }
    text_arg(name, args, 0)
}

fn two_texts<'a>(name: &str, args: &'a [Value]) -> Result<(&'a str, &'a str), LibError> {
    if args.len() != 2 {
        return Err(internal(name));
    }
    Ok((text_arg(name, args, 0)?, text_arg(name, args, 1)?))
}

fn text_value(t: String) -> Value {
    Value::Text(Rc::from(t))
}

fn text_list(pieces: Vec<&str>) -> Value {
    Value::list(pieces.into_iter().map(Value::text).collect())
}

fn count_value(n: usize) -> Value {
    Value::Number(Rat::from_usize(n))
}

/// The memory that remains before the budget runs out.
fn memory_left(cx: &LibCx<'_>) -> u64 {
    cx.budget
        .limits()
        .memory_bytes
        .saturating_sub(cx.budget.memory_used())
}

/// Refuses a result of `bytes` UTF-8 bytes that cannot fit in the memory
/// that remains (a choice: see the module comment).
fn fits(bytes: u64, cx: &LibCx<'_>) -> Result<(), LibError> {
    if bytes > memory_left(cx) {
        Err(LibError::Budget(BudgetError::Memory))
    } else {
        Ok(())
    }
}

fn to_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

// ---------------------------------------------------------------------------
// Character boundaries and matching.

/// The byte offsets of the character boundaries of `t`, from 0 to its
/// length, in rising order.
fn boundaries(t: &str) -> Vec<usize> {
    let mut out = Vec::with_capacity(t.len().saturating_add(1));
    let mut at = 0usize;
    out.push(at);
    for g in crate::unicode::graphemes(t) {
        at = at.saturating_add(g.len());
        out.push(at);
    }
    out
}

fn is_boundary(bounds: &[usize], at: usize) -> bool {
    bounds.binary_search(&at).is_ok()
}

/// The matches of a piece that is not empty in `t`, as byte ranges, left to
/// right without overlap, each starting and ending at a character boundary
/// of `t`. Empty for an empty piece.
fn find_matches(t: &str, piece: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    if piece.is_empty() {
        return out;
    }
    let bounds = boundaries(t);
    let mut pos = 0usize;
    while let Some(rest) = t.get(pos..) {
        let Some(found) = rest.find(piece) else {
            break;
        };
        let start = pos.saturating_add(found);
        let end = start.saturating_add(piece.len());
        if is_boundary(&bounds, start) && is_boundary(&bounds, end) {
            out.push((start, end));
            pos = end;
        } else {
            // A code-point match that is not a character match: look again
            // from the next code point.
            let step = t
                .get(start..)
                .and_then(|s| s.chars().next())
                .map_or(1, char::len_utf8);
            pos = start.saturating_add(step);
        }
    }
    out
}

/// Whether `piece` occurs in `t` as whole characters: the text form of the
/// operator `t contains piece`. Every text contains the empty text.
/// The evaluator uses it for `contains` on text.
pub fn contains_piece(t: &str, piece: &str) -> bool {
    piece.is_empty() || !find_matches(t, piece).is_empty()
}

/// The number of characters of `t` before the first occurrence of `piece`
/// at character boundaries, as `contains` matches; `Some(0)` for the empty
/// piece. For `position`.
pub(super) fn first_match(t: &str, piece: &str) -> Option<usize> {
    if piece.is_empty() {
        return Some(0);
    }
    let (start, _) = *find_matches(t, piece).first()?;
    boundaries(t).binary_search(&start).ok()
}

/// `starts_with`: the empty piece starts every text (a choice).
fn starts_with(t: &str, piece: &str) -> bool {
    if piece.is_empty() {
        return true;
    }
    t.starts_with(piece) && is_boundary(&boundaries(t), piece.len())
}

/// `ends_with`: the empty piece ends every text (a choice).
fn ends_with(t: &str, piece: &str) -> bool {
    if piece.is_empty() {
        return true;
    }
    match t.len().checked_sub(piece.len()) {
        Some(start) => t.ends_with(piece) && is_boundary(&boundaries(t), start),
        None => false,
    }
}

/// The pieces of `t` between the matches of `separator`, empty pieces kept.
fn split<'a>(t: &'a str, separator: &str) -> Vec<&'a str> {
    let mut pieces = Vec::new();
    let mut from = 0usize;
    for (start, end) in find_matches(t, separator) {
        pieces.push(t.get(from..start).unwrap_or(""));
        from = end;
    }
    pieces.push(t.get(from..).unwrap_or(""));
    pieces
}

/// Whether a character is a space, a tab or a line break.
fn is_blank(character: &str) -> bool {
    matches!(character, " " | "\t" | "\n")
}

/// The runs of characters between runs of spaces, tabs and line breaks.
fn words(t: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut at = 0usize;
    let mut word_start: Option<usize> = None;
    for g in crate::unicode::graphemes(t) {
        if is_blank(g) {
            if let Some(s) = word_start.take() {
                out.push(t.get(s..at).unwrap_or(""));
            }
        } else if word_start.is_none() {
            word_start = Some(at);
        }
        at = at.saturating_add(g.len());
    }
    if let Some(s) = word_start {
        out.push(t.get(s..).unwrap_or(""));
    }
    out
}

/// `t` without spaces, tabs and line breaks at either end.
fn trim(t: &str) -> &str {
    let mut at = 0usize;
    let mut first: Option<usize> = None;
    let mut last_end = 0usize;
    for g in crate::unicode::graphemes(t) {
        let end = at.saturating_add(g.len());
        if !is_blank(g) {
            if first.is_none() {
                first = Some(at);
            }
            last_end = end;
        }
        at = end;
    }
    match first {
        Some(s) => t.get(s..last_end).unwrap_or(""),
        None => "",
    }
}

// ---------------------------------------------------------------------------
// The functions.

/// `length` of a text, list, set, map or range.
fn length(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let [arg] = args else {
        return Err(internal("length"));
    };
    match arg {
        Value::Text(t) => Ok(count_value(crate::unicode::grapheme_count(t))),
        Value::List(items) => Ok(count_value(items.len())),
        Value::Set(items) => Ok(count_value(items.len())),
        Value::Map(entries) => Ok(count_value(entries.len())),
        Value::Range(lo, hi) => {
            let n = Rat::from_int(range_len(lo, hi));
            // `hi - lo + 1`: one subtraction and one addition of whole numbers.
            let operands = [&Rat::from_int(lo.clone()), &Rat::from_int(hi.clone()), &n];
            cx.budget.charge_add_like(&operands)?;
            cx.budget.charge_add_like(&operands)?;
            cx.budget.check_digits(&n)?;
            Ok(Value::Number(n))
        }
        _ => Err(internal("length")),
    }
}

/// `reverse` of a text, character by character, or of a list or range.
fn reverse(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let [arg] = args else {
        return Err(internal("reverse"));
    };
    match arg {
        Value::Text(t) => Ok(text_value(crate::unicode::graphemes(t).rev().collect())),
        Value::List(items) => Ok(Value::list(items.iter().rev().cloned().collect())),
        Value::Range(lo, hi) => {
            // A range given where a list is expected; the result must be a list.
            let n = range_len(lo, hi);
            let bytes = n
                .to_u64()
                .map_or(u64::MAX, |n| n.saturating_mul(memory::LIST_ITEM));
            fits(bytes, cx)?;
            let mut items: Vec<Value> = crate::value::RangeIter::new(lo, hi)
                .map(|i| Value::Number(Rat::from_int(i)))
                .collect();
            items.reverse();
            Ok(Value::list(items))
        }
        _ => Err(internal("reverse")),
    }
}

fn split_call(args: &[Value]) -> Result<Value, LibError> {
    let (t, separator) = two_texts("split", args)?;
    check_not_empty("split", args)?;
    Ok(text_list(split(t, separator)))
}

fn occurrences_call(args: &[Value]) -> Result<Value, LibError> {
    let (t, piece) = two_texts("occurrences", args)?;
    check_not_empty("occurrences", args)?;
    Ok(count_value(find_matches(t, piece).len()))
}

fn replace_call(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    if args.len() != 3 {
        return Err(internal("replace"));
    }
    let t = text_arg("replace", args, 0)?;
    let old = text_arg("replace", args, 1)?;
    let new = text_arg("replace", args, 2)?;
    check_not_empty("replace", args)?;
    let matches = find_matches(t, old);
    let k = to_u64(matches.len());
    let bytes = to_u64(t.len())
        .saturating_sub(k.saturating_mul(to_u64(old.len())))
        .saturating_add(k.saturating_mul(to_u64(new.len())));
    fits(bytes, cx)?;
    let mut out = String::with_capacity(usize::try_from(bytes).unwrap_or(0));
    let mut from = 0usize;
    for (start, end) in matches {
        out.push_str(t.get(from..start).unwrap_or(""));
        out.push_str(new);
        from = end;
    }
    out.push_str(t.get(from..).unwrap_or(""));
    Ok(text_value(out))
}

fn join_call(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let [Value::List(items), Value::Text(separator)] = args else {
        return Err(internal("join"));
    };
    let mut bytes = 0u64;
    let mut pieces: Vec<&str> = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let Value::Text(piece) = item else {
            return Err(internal("join"));
        };
        if i > 0 {
            bytes = bytes.saturating_add(to_u64(separator.len()));
        }
        bytes = bytes.saturating_add(to_u64(piece.len()));
        fits(bytes, cx)?;
        pieces.push(piece);
    }
    Ok(text_value(pieces.join(&**separator)))
}

fn text_call(args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let [arg] = args else {
        return Err(internal("text"));
    };
    if let Value::Text(_) = arg {
        // A text is returned unchanged, without quotes.
        return Ok(arg.clone());
    }
    let left = memory_left(cx);
    let types = cx.types;
    printed_len(arg, types, left, cx)?;
    Ok(text_value(text_of(arg, types)))
}

/// The exact length in UTF-8 bytes of `value.full_text(types)`, worked out
/// without building it. Stops with `out_of_memory` as soon as the length
/// passes `limit`. Charges a number operation for each number written in
/// decimal, and one step for each value visited below the items of `value`.
/// The walk keeps its own stack, so a deep value cannot overflow the
/// machine's.
fn printed_len(
    value: &Value,
    types: &Types,
    limit: u64,
    cx: &mut LibCx<'_>,
) -> Result<u64, LibError> {
    let mut total = 0u64;
    let mut stack: Vec<(&Value, usize)> = vec![(value, 0)];
    while let Some((v, depth)) = stack.pop() {
        if depth >= 2 {
            cx.budget.charge(1)?;
        }
        let own = match v {
            Value::Text(t) => quoted_len(t),
            Value::Bool(b) => {
                if *b {
                    4
                } else {
                    5
                }
            }
            Value::Number(n) => {
                cx.budget.charge_other_op(&[n])?;
                to_u64(v.full_text(types).len())
            }
            Value::Quantity(q) => {
                cx.budget.charge_other_op(&[q.value()])?;
                to_u64(v.full_text(types).len())
            }
            Value::Scaled(q) => {
                cx.budget.charge_other_op(&[q.amount().value()])?;
                to_u64(v.full_text(types).len())
            }
            Value::Time(t) => {
                cx.budget.charge_other_op(&[t])?;
                to_u64(v.full_text(types).len())
            }
            Value::Moment(m) => {
                cx.budget.charge_other_op(&[m.time()])?;
                to_u64(v.full_text(types).len())
            }
            Value::Range(lo, hi) => {
                cx.budget
                    .charge_number_op(to_u64(lo.limbs().max(hi.limbs())))?;
                to_u64(v.full_text(types).len())
            }
            // An estimate is never an argument (it is only ever an answer).
            // Exact roots, formulas and solutions print from parts the value
            // holds already.
            Value::Date(..)
            | Value::Offset(_)
            | Value::Named(..)
            | Value::Estimated(_)
            | Value::Exact(_)
            | Value::Formula(_)
            | Value::Solutions(_) => to_u64(v.full_text(types).len()),
            Value::List(items) => {
                for item in items.iter() {
                    stack.push((item, depth.saturating_add(1)));
                }
                2u64.saturating_add(separators(items.len()))
            }
            Value::Set(items) => {
                for item in items.iter() {
                    stack.push((item, depth.saturating_add(1)));
                }
                // `set([` and `])`.
                7u64.saturating_add(separators(items.len()))
            }
            Value::Map(entries) => {
                for (k, val) in entries.iter() {
                    stack.push((k, depth.saturating_add(1)));
                    stack.push((val, depth.saturating_add(1)));
                }
                // `{`, `}`, and `: ` in each entry.
                2u64.saturating_add(separators(entries.len()))
                    .saturating_add(to_u64(entries.len()).saturating_mul(2))
            }
            Value::Record(r) => {
                let mut own = 2u64.saturating_add(separators(r.fields().len()));
                for (name, val) in r.fields() {
                    own = own.saturating_add(to_u64(name.as_str().len()).saturating_add(2));
                    stack.push((val, depth.saturating_add(1)));
                }
                own
            }
        };
        total = total.saturating_add(own);
        if total > limit {
            return Err(LibError::Budget(BudgetError::Memory));
        }
    }
    Ok(total)
}

/// The bytes of `, ` between `n` items.
fn separators(n: usize) -> u64 {
    to_u64(n.saturating_sub(1)).saturating_mul(2)
}

/// The UTF-8 length of `t` in double quotes with its escapes.
fn quoted_len(t: &str) -> u64 {
    let mut n = 2u64;
    for c in t.chars() {
        let len = match c {
            '"' | '\\' | '\n' | '\t' => 2,
            other => other.len_utf8(),
        };
        n = n.saturating_add(to_u64(len));
    }
    n
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;

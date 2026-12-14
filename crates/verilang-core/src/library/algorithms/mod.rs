//! Budgeted, reusable algorithms. Language syntax and evaluation are independent
//! of the puzzle being modeled. The only bridge is the ordinary library call.
mod domains;
mod graph;
mod grid;
pub(crate) mod matching;
mod route;

use super::collection::{Items, ensure_memory, unexpected};
use super::{LibCx, LibError, LibResult, LiteralProblem};
use crate::{num::Rat, syntax::ErrorKind, value::Value};

fn invalid(name: &str, need: &str, found: &str) -> LibError {
    LiteralProblem::new(
        ErrorKind::InvalidArgument,
        vec![name.into(), need.into(), found.into()],
    )
    .into()
}

fn positive(name: &str, v: &Value) -> Result<usize, LibError> {
    let Value::Number(n) = v else {
        return Err(unexpected(name));
    };
    n.to_i64()
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| invalid(name, "a positive integer", &n.to_text()))
}

fn list(name: &str, v: &Value, cx: &mut LibCx<'_>) -> Result<Vec<Value>, LibError> {
    let items = Items::of(name, v)?;
    let n = items.len().to_u64().unwrap_or(u64::MAX);
    ensure_memory(cx, n.saturating_mul(64))?;
    cx.budget.charge(n)?;
    items.to_vec(cx)
}

fn rows(name: &str, v: &Value, cx: &mut LibCx<'_>) -> Result<Vec<Vec<Value>>, LibError> {
    let Value::List(input) = v else {
        return Err(unexpected(name));
    };
    let mut count = input.len() as u64;
    for row in input.iter() {
        count = count.saturating_add(Items::of(name, row)?.len().to_u64().unwrap_or(u64::MAX));
    }
    ensure_memory(cx, count.saturating_mul(160))?;
    input.iter().map(|row| list(name, row, cx)).collect()
}

fn add(a: &Rat, b: &Rat, cx: &mut LibCx<'_>) -> Result<Rat, LibError> {
    let result = a + b;
    cx.budget.charge_add_like(&[a, b, &result])?;
    cx.budget.check_digits(&result)?;
    Ok(result)
}

pub(super) fn call(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> LibResult {
    match name {
        "flatten" | "reshape" | "transpose" | "blocks" | "matmul" => grid::call(name, args, cx),
        "assignments" => domains::call(name, args, cx),
        "cheapest_path" | "astar_path" | "path_cost" => route::call(name, args, cx),
        _ => graph::call(name, args, cx),
    }
}

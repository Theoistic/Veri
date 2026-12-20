//! Nonnegative exact costs. Keep one best label per vertex, never a
//! separate search state for every accumulated distance around a cycle.
use super::*;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
};

fn cost(name: &str, x: &Value) -> Result<Rat, LibError> {
    let Value::Number(c) = x else {
        return Err(unexpected(name));
    };
    if c.is_negative() {
        return Err(invalid(
            name,
            "nonnegative costs and estimates",
            &c.to_text(),
        ));
    }
    Ok(c.clone())
}

pub(super) fn call(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> LibResult {
    let [edges, costs, tail @ ..] = args else {
        return Err(unexpected(name));
    };
    let Value::List(edges) = edges else {
        return Err(unexpected(name));
    };
    let costs = list(name, costs, cx)?;
    if edges.len() != costs.len() {
        return Err(invalid(name, "one cost per edge", "different lengths"));
    }
    ensure_memory(cx, (edges.len() as u64).saturating_mul(1024))?;
    let mut ids = BTreeMap::new();
    let mut nodes = Vec::new();
    let mut id = |v: &Value| {
        *ids.entry(v.clone()).or_insert_with(|| {
            nodes.push(v.clone());
            nodes.len() - 1
        })
    };
    let mut pairs = BTreeMap::new();
    for (edge, weight) in edges.iter().zip(costs) {
        let endpoints = list(name, edge, cx)?;
        let [u, v] = endpoints.as_slice() else {
            return Err(invalid(name, "two endpoints per edge", "malformed edge"));
        };
        let weight = cost(name, &weight)?;
        let old = pairs
            .entry((id(u), id(v)))
            .or_insert_with(|| weight.clone());
        if weight < *old {
            *old = weight
        }
    }
    if let ("path_cost", [path]) = (name, tail) {
        let path = list(name, path, cx)?;
        if path.is_empty() {
            return Err(invalid(name, "a nonempty path", "an empty list"));
        }
        let mut total = Rat::zero();
        for pair in path.windows(2) {
            let cost = pairs
                .get(&(id(&pair[0]), id(&pair[1])))
                .ok_or_else(|| invalid(name, "a directed path", "a missing edge"))?;
            total = add(&total, cost, cx)?;
        }
        return Ok(Value::Number(total));
    }
    let [from, to, rest @ ..] = tail else {
        return Err(unexpected(name));
    };
    let (start, goal) = (id(from), id(to));
    let n = nodes.len();
    let mut h = vec![Rat::zero(); n];
    if let [Value::Map(map)] = rest {
        for (i, node) in nodes.iter().enumerate() {
            if let Some(x) = map.get(node) {
                h[i] = cost(name, x)?
            }
        }
        if !h[goal].is_zero() {
            return Err(invalid(name, "a zero goal estimate", "a positive estimate"));
        }
    } else if name != "cheapest_path" {
        return Err(unexpected(name));
    }
    // The nodes from which the goal can be reached. An edge into any other
    // node lies on no path to the goal, so its estimates cannot change the
    // path found and are not checked.
    let mut reaches = vec![false; n];
    let mut into = vec![Vec::new(); n];
    for (i, j) in pairs.keys() {
        into[*j].push(*i);
    }
    let mut todo = vec![goal];
    reaches[goal] = true;
    while let Some(v) = todo.pop() {
        for &u in &into[v] {
            if !reaches[u] {
                reaches[u] = true;
                todo.push(u);
            }
        }
    }
    let mut next = vec![Vec::new(); n];
    for ((i, j), weight) in pairs {
        if reaches[j] && !h[i].is_zero() && h[i] > add(&weight, &h[j], cx)? {
            return Err(invalid(
                name,
                "consistent estimates",
                "an estimate exceeding cost plus the next estimate",
            ));
        }
        next[i].push((j, weight));
    }
    let mut best = vec![None; n];
    let mut parent = vec![start; n];
    let mut frontier = BinaryHeap::new();
    best[start] = Some(Rat::zero());
    frontier.push(Reverse((h[start].clone(), start, Rat::zero())));
    while let Some(Reverse((_, u, d))) = frontier.pop() {
        cx.budget.charge(1)?;
        if best[u].as_ref() != Some(&d) {
            continue;
        }
        if u == goal {
            let mut path = vec![nodes[u].clone()];
            let mut v = u;
            while v != start {
                v = parent[v];
                path.push(nodes[v].clone())
            }
            path.reverse();
            return Ok(Value::list(path));
        }
        for (v, w) in &next[u] {
            cx.budget.charge(1)?;
            let candidate = add(&d, w, cx)?;
            if best[*v].as_ref().is_none_or(|old| candidate < *old) {
                let priority = add(&candidate, &h[*v], cx)?;
                parent[*v] = u;
                best[*v] = Some(candidate.clone());
                frontier.push(Reverse((priority, *v, candidate)));
            }
        }
    }
    Ok(Value::list(Vec::new()))
}

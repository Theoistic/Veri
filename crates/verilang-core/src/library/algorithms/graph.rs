//! Directed edges are [prerequisite, dependent]. Compact vertex IDs follow
//! input order. Iterative traversals also work for long dependency chains.
use super::{Items, LibCx, LibError, ensure_memory, unexpected};

use crate::value::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::invalid;

#[derive(Default)]
struct Graph {
    ids: BTreeMap<Value, usize>,
    nodes: Vec<Value>,
    next: Vec<Vec<usize>>,
    prev: Vec<Vec<usize>>,
}

impl Graph {
    fn id(&mut self, node: &Value) -> usize {
        let id = self.nodes.len();
        *self.ids.entry(node.clone()).or_insert_with(|| {
            self.nodes.push(node.clone());
            self.next.push(Vec::new());
            self.prev.push(Vec::new());
            id
        })
    }

    fn read(
        name: &str,
        edges: &Value,
        nodes: Option<&Value>,
        cx: &mut LibCx<'_>,
    ) -> Result<Self, LibError> {
        let Value::List(edges) = edges else {
            return Err(unexpected(name));
        };
        let mut g = Self::default();
        if let Some(nodes) = nodes {
            let entries = Items::of(name, nodes)?;
            let n = entries.len().to_u64().unwrap_or(u64::MAX);
            ensure_memory(cx, n.saturating_mul(192))?;
            cx.budget.charge(n)?;
            for node in entries.to_vec(cx)? {
                g.id(&node);
            }
        }
        let mut seen = BTreeSet::new();
        for edge in edges.iter() {
            cx.budget.charge(1)?;
            let pair = Items::of(name, edge)?;
            if pair.len() != crate::num::Int::from_i64(2) {
                return Err(invalid(
                    name,
                    "two endpoints per edge",
                    &format!("{} endpoints", pair.len()),
                ));
            }
            let pair = pair.to_vec(cx)?;
            let [from, to] = pair.as_slice() else {
                return Err(unexpected(name));
            };
            let i = g.id(from);
            let j = g.id(to);
            if seen.insert((i, j)) {
                g.next[i].push(j);
                g.prev[j].push(i);
            }
            ensure_memory(cx, (g.nodes.len() as u64) * 192 + (seen.len() as u64) * 80)?;
        }
        Ok(g)
    }

    fn list(&self, ids: impl IntoIterator<Item = usize>) -> Value {
        Value::list(ids.into_iter().map(|i| self.nodes[i].clone()).collect())
    }

    fn walk(
        &self,
        name: &str,
        start: usize,
        goal: Option<usize>,
        cx: &mut LibCx<'_>,
    ) -> Result<Value, LibError> {
        let mut queue = VecDeque::from([start]);
        let mut parent = vec![None; self.nodes.len()];
        parent[start] = Some(start);
        let mut visited = Vec::new();
        while let Some(u) = queue.pop_front() {
            cx.budget.charge(1)?;
            if Some(u) == goal {
                if name == "reachable" {
                    return Ok(Value::Bool(true));
                }
                let mut path = vec![u];
                let mut v = u;
                while v != start {
                    v = parent[v].ok_or_else(|| unexpected(name))?;
                    path.push(v);
                }
                return Ok(self.list(path.into_iter().rev()));
            }
            if u != start {
                visited.push(u);
            }
            let (first, second): (&[usize], &[usize]) = match name {
                "dependencies" => (&self.prev[u], &[]),
                "connected" => (&self.prev[u], &self.next[u]),
                _ => (&self.next[u], &[]),
            };
            for &v in first.iter().chain(second) {
                cx.budget.charge(1)?;
                if parent[v].is_none() {
                    parent[v] = Some(u);
                    queue.push_back(v);
                }
            }
        }
        Ok(match name {
            "connected" => Value::Bool(visited.len() + 1 == self.nodes.len()),
            "reachable" => Value::Bool(false),
            "dependencies" => self.list(visited),
            _ => Value::list(Vec::new()),
        })
    }

    // Complete a whole BFS layer before choosing the shortest meeting.
    // The backward frontier follows reversed edges on directed graphs.
    fn bidirectional(&self, a: usize, b: usize, cx: &mut LibCx<'_>) -> Result<Value, LibError> {
        if a == b {
            return Ok(self.list([a]));
        }
        let n = self.nodes.len();
        let mut parents = [vec![None; n], vec![None; n]];
        let mut depths = [vec![0usize; n], vec![0usize; n]];
        let mut fronts = [vec![a], vec![b]];
        parents[0][a] = Some(a);
        parents[1][b] = Some(b);
        while !fronts[0].is_empty() && !fronts[1].is_empty() {
            let side = usize::from(fronts[0].len() > fronts[1].len());
            let adj = if side == 0 { &self.next } else { &self.prev };
            let mut best = None;
            for u in std::mem::take(&mut fronts[side]) {
                cx.budget.charge(1 + adj[u].len() as u64)?;
                for &v in &adj[u] {
                    if parents[side][v].is_some() {
                        continue;
                    }
                    parents[side][v] = Some(u);
                    depths[side][v] = depths[side][u] + 1;
                    fronts[side].push(v);
                    if parents[1 - side][v].is_some() {
                        let pair = (depths[0][v] + depths[1][v], v);
                        if best.is_none_or(|old| pair < old) {
                            best = Some(pair)
                        }
                    }
                }
            }
            if let Some((_, meet)) = best {
                let mut path = VecDeque::from([meet]);
                let mut u = meet;
                while u != a {
                    u = parents[0][u].ok_or_else(|| unexpected("bidirectional_path"))?;
                    path.push_front(u)
                }
                u = meet;
                while u != b {
                    u = parents[1][u].ok_or_else(|| unexpected("bidirectional_path"))?;
                    path.push_back(u)
                }
                return Ok(self.list(path));
            }
        }
        Ok(Value::list(vec![]))
    }
    // Kahn's algorithm. Drain one entire frontier before scheduling tasks
    // that it releases. A residual vertex certifies a directed cycle.
    fn schedule(&self, name: &str, cx: &mut LibCx<'_>) -> Result<Value, LibError> {
        let mut waiting: Vec<_> = self.prev.iter().map(Vec::len).collect();
        let mut ready: Vec<_> = (0..waiting.len()).filter(|&i| waiting[i] == 0).collect();
        let mut result = Vec::new();
        let mut count = 0;
        while !ready.is_empty() {
            let layer = std::mem::take(&mut ready);
            count += layer.len();
            for &u in &layer {
                cx.budget.charge(1 + self.next[u].len() as u64)?;
                for &v in &self.next[u] {
                    waiting[v] -= 1;
                    if waiting[v] == 0 {
                        ready.push(v);
                    }
                }
            }
            if name == "dependency_layers" {
                result.push(self.list(layer));
            } else if name == "topological_sort" {
                result.extend(layer.into_iter().map(|i| self.nodes[i].clone()));
            }
        }
        let cyclic = count != self.nodes.len();
        if name == "has_cycle" {
            return Ok(Value::Bool(cyclic));
        }
        if cyclic {
            return Err(invalid(name, "an acyclic graph", "a dependency cycle"));
        }
        Ok(Value::list(result))
    }
}

pub(super) fn call(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> Result<Value, LibError> {
    let Some((edges, args)) = args.split_first() else {
        return Err(unexpected(name));
    };
    let scheduling = matches!(name, "topological_sort" | "dependency_layers" | "has_cycle");
    let mut g = Graph::read(
        name,
        edges,
        if scheduling || name == "connected" {
            args.first()
        } else {
            None
        },
        cx,
    )?;
    match (name, args) {
        ("bidirectional_path", [from, to]) => {
            let (a, b) = (g.id(from), g.id(to));
            g.bidirectional(a, b, cx)
        }
        ("shortest_path" | "reachable", [from, to]) => {
            let start = g.id(from);
            let goal = g.id(to);
            g.walk(name, start, Some(goal), cx)
        }
        ("dependencies", [node]) => {
            let start = g.id(node);
            g.walk(name, start, None, cx)
        }
        ("connected", [] | [_]) if g.nodes.is_empty() => Ok(Value::Bool(true)),
        ("connected", [] | [_]) => g.walk(name, 0, None, cx),
        _ if scheduling => g.schedule(name, cx),
        _ => Err(unexpected(name)),
    }
}

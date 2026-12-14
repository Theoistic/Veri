//! Finite all-different constraints with propagation and minimum-remaining-values search.
use super::matching::{WIDTH, supported};
use super::*;
use std::collections::{BTreeMap, VecDeque};

struct Problem {
    values: Vec<Value>,
    groups: Vec<Vec<usize>>,
    incident: Vec<Vec<usize>>,
}
impl Problem {
    // Only revisit constraints affected by a previous deletion. A candidate
    // survives exactly when it can participate in a matching for this group.
    fn propagate(
        &self,
        masks: &mut [u64],
        initial: &[usize],
        cx: &mut LibCx<'_>,
    ) -> Result<bool, LibError> {
        cx.budget.charge(self.groups.len() as u64)?;
        let mut queue = VecDeque::from(initial.to_vec());
        let mut pending = vec![false; self.groups.len()];
        for &g in initial {
            pending[g] = true
        }
        while let Some(k) = queue.pop_front() {
            pending[k] = false;
            let group = &self.groups[k];
            cx.budget.charge((group.len() + 1) as u64)?;
            let mut used = 0;
            let mut free = Vec::new();
            for &i in group {
                let mask = masks[i];
                if mask.count_ones() == 1 {
                    if used & mask != 0 {
                        return Ok(false);
                    }
                    used |= mask;
                } else {
                    free.push(i)
                }
            }
            let mut domains: Vec<_> = free.iter().map(|&i| masks[i] & !used).collect();
            if domains.contains(&0) {
                return Ok(false);
            }
            if domains
                .iter()
                .any(|d| d.count_ones() < domains.len() as u32)
            {
                cx.budget.charge((free.len() * free.len()) as u64)?;
                let Some(filtered) = supported(&domains) else {
                    return Ok(false);
                };
                domains = filtered;
            }
            for (i, mask) in free.into_iter().zip(domains) {
                if masks[i] == mask {
                    continue;
                }
                masks[i] = mask;
                for &other in &self.incident[i] {
                    if other != k && !pending[other] {
                        pending[other] = true;
                        queue.push_back(other);
                    }
                }
            }
        }
        Ok(true)
    }
    fn solve(&self, mut masks: Vec<u64>, limit: usize, cx: &mut LibCx<'_>) -> LibResult {
        let mut results = Vec::new();
        if masks.contains(&0)
            || !self.propagate(&mut masks, &(0..self.groups.len()).collect::<Vec<_>>(), cx)?
        {
            return Ok(Value::list(results));
        }
        // An explicit stack avoids growing the native/WASM stack with grid size.
        let mut stack = vec![(masks, None::<usize>)];
        while let Some((mut domains, changed)) = stack.pop() {
            cx.budget.charge(domains.len() as u64 + 1)?;
            if let Some(i) = changed
                && !self.propagate(&mut domains, self.incident[i].as_slice(), cx)?
            {
                continue;
            }
            let next = domains
                .iter()
                .enumerate()
                .filter(|(_, d)| d.count_ones() > 1)
                .min_by_key(|(i, d)| {
                    (
                        d.count_ones(),
                        std::cmp::Reverse(self.incident[*i].len()),
                        *i,
                    )
                });
            if let Some((i, &choices)) = next {
                let first = 1u64 << choices.trailing_zeros();
                let mut alternative = domains.clone();
                alternative[i] &= !first;
                stack.push((alternative, Some(i)));
                domains[i] = first;
                stack.push((domains, Some(i)));
            } else {
                ensure_memory(
                    cx,
                    (domains.len() as u64 + 1).saturating_mul(128 * (results.len() as u64 + 1)),
                )?;
                results.push(Value::list(
                    domains
                        .iter()
                        .map(|mask| self.values[mask.trailing_zeros() as usize].clone())
                        .collect(),
                ));
                if results.len() == limit {
                    break;
                }
            }
            let n = self.incident.len() as u64 + 1;
            ensure_memory(
                cx,
                n.saturating_mul(16 * stack.len() as u64 + 128 * results.len() as u64),
            )?;
        }
        Ok(Value::list(results))
    }
}
pub(super) fn call(name: &str, args: &[Value], cx: &mut LibCx<'_>) -> LibResult {
    let [input, groups, limit] = args else {
        return Err(unexpected(name));
    };
    let limit = positive(name, limit)?;
    let domains = rows(name, input, cx)?;
    let mut ids = BTreeMap::new();
    let mut values = Vec::new();
    let mut masks = Vec::new();
    for domain in domains {
        let mut mask = 0u64;
        for item in domain {
            let id = *ids.entry(item.clone()).or_insert_with(|| {
                values.push(item);
                values.len() - 1
            });
            if id >= WIDTH {
                return Err(invalid(name, "at most 64 different values", "more than 64"));
            }
            mask |= 1 << id;
        }
        masks.push(mask);
    }
    let mut incident = vec![Vec::new(); masks.len()];
    let mut constraints = Vec::new();
    let mut impossible = false;
    for (k, group) in rows(name, groups, cx)?.iter().enumerate() {
        let mut indices = Vec::new();
        for item in group {
            let i = positive(name, item)? - 1;
            let Some(neighbors) = incident.get_mut(i) else {
                return Err(invalid(
                    name,
                    "a valid variable index",
                    &(i + 1).to_string(),
                ));
            };
            if neighbors.last() == Some(&k) {
                impossible = true
            }
            neighbors.push(k);
            indices.push(i);
        }
        impossible |= indices.len() > values.len();
        constraints.push(indices);
    }
    if impossible {
        return Ok(Value::list(vec![]));
    }
    Problem {
        values,
        groups: constraints,
        incident,
    }
    .solve(masks, limit, cx)
}

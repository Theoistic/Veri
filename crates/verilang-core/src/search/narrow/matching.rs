//! Domain consistency for distinct binders using a bipartite matching.
//! Large or implicit domains keep the existing singleton propagation.
use super::{Interp, Poss, Sets, Stop, modify, set_of};
use crate::num::{Int, Rat};
use crate::value::Value;
use std::collections::{BTreeMap, BTreeSet};

use crate::library::algorithms::matching::{WIDTH, supported};

pub(super) fn prune(xs: &[usize], sets: &mut Sets, interp: &mut Interp<'_>) -> Result<bool, Stop> {
    // Singleton values have already been removed from every other domain.
    // If every remaining domain can fit all remaining binders, fix any
    // one edge and greedily assign the others. Every choice is supported.
    let remaining = xs
        .iter()
        .filter_map(|&i| set_of(sets, i))
        .filter(|d| d.single().is_none())
        .count();
    if xs
        .iter()
        .filter_map(|&i| set_of(sets, i))
        .all(|d| d.single().is_some() || d.size() >= crate::num::Nat::from_usize(remaining))
    {
        return Ok(false);
    }
    let mut ids = BTreeMap::new();
    let mut domains = Vec::with_capacity(xs.len());
    for &i in xs {
        let Some(domain) = set_of(sets, i) else {
            return Ok(false);
        };
        let Some(n) = domain.size().to_u64().filter(|&n| n <= WIDTH as u64) else {
            return Ok(false);
        };
        interp.charge(1 + n)?;
        let mut mask = 0;
        let mut insert = |v: Value| {
            let next = ids.len();
            let id = *ids.entry(v).or_insert(next);
            if id == WIDTH {
                return false;
            }
            mask |= 1u64 << id;
            true
        };
        match domain {
            Poss::Explicit(values) => {
                for v in values {
                    if !insert(v.clone()) {
                        return Ok(false);
                    }
                }
            }
            Poss::Interval { lo, hi, holes } => {
                let mut x = lo.clone();
                while x <= *hi {
                    if !holes.contains(&x) && !insert(Value::Number(Rat::from_int(x.clone()))) {
                        return Ok(false);
                    }
                    x = &x + &Int::one();
                }
            }
        }
        domains.push(mask);
    }
    // A matching search and the transitive closure each visit at most
    // one row per binder per pass. The inner operations use 64-bit masks.
    interp.charge((xs.len() * xs.len()) as u64)?;
    let Some(allowed) = supported(&domains) else {
        return Ok(modify(sets, xs[0], |_| {
            Some(Poss::Explicit(BTreeSet::new()))
        }));
    };
    let mut changed = false;
    for ((&i, before), after) in xs.iter().zip(domains).zip(allowed) {
        if before == after {
            continue;
        }
        for (value, id) in &ids {
            if (before & !after) & (1u64 << id) != 0 {
                changed |= modify(sets, i, |p| p.without(value));
            }
        }
    }
    Ok(changed)
}

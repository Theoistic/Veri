//! Support filtering shared by the enumerator and finite-domain solver.
pub(crate) const WIDTH: usize = 64;
const FREE: usize = usize::MAX;

pub(crate) fn indices(mut mask: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if mask == 0 {
            return None;
        }
        let next = mask.trailing_zeros() as usize;
        mask &= mask - 1;
        Some(next)
    })
}

// Each recursive call displaces a different owner. At most 64 variables
// reach this method, regardless of the size of the written ranges.
fn augment(i: usize, domains: &[u64], owner: &mut [usize; WIDTH], seen: &mut u64) -> bool {
    for value in indices(domains[i]) {
        let bit = 1u64 << value;
        if *seen & bit != 0 {
            continue;
        }
        *seen |= bit;
        if owner[value] == FREE || augment(owner[value], domains, owner, seen) {
            owner[value] = i;
            return true;
        }
    }
    false
}

// A value is supported if its current owner can move down a chain
// to an unused value or back to the binder's original matched value.
pub(crate) fn supported(domains: &[u64]) -> Option<Vec<u64>> {
    let mut owner = [FREE; WIDTH];
    for i in 0..domains.len() {
        if !augment(i, domains, &mut owner, &mut 0) {
            return None;
        }
    }
    let mut reach = [0u64; WIDTH];
    let mut used = 0u64;
    for (v, &i) in owner.iter().enumerate() {
        if i != FREE {
            used |= 1 << v;
            reach[v] = domains[i];
        }
    }
    for k in indices(used) {
        let possible = reach[k];
        for i in indices(used) {
            if reach[i] & (1 << k) != 0 {
                reach[i] |= possible;
            }
        }
    }
    let mut supported = vec![0; domains.len()];
    for original in indices(used) {
        let i = owner[original];
        for v in indices(domains[i]) {
            if owner[v] == FREE || reach[v] & (!used | (1 << original)) != 0 {
                supported[i] |= 1 << v;
            }
        }
    }
    Some(supported)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_exhaustive_assignments() {
        // Independently enumerate all 4-variable assignments over 5 values.
        crate::testkit::property("matching support", 0xD1571, 500, |rng| {
            let domains: Vec<u64> = (0..4).map(|_| rng.below(32)).collect();
            let mut want = vec![0; 4];
            for a in indices(domains[0]) {
                for b in indices(domains[1] & !(1 << a)) {
                    for c in indices(domains[2] & !(1 << a | 1 << b)) {
                        for d in indices(domains[3] & !(1 << a | 1 << b | 1 << c)) {
                            for (i, x) in [a, b, c, d].into_iter().enumerate() {
                                want[i] |= 1 << x;
                            }
                        }
                    }
                }
            }
            let expected = (want[0] != 0).then_some(want);
            let got = supported(&domains);
            if got != expected {
                return Err(format!("{domains:?}: {got:?} vs {expected:?}"));
            }
            Ok(())
        });
    }
    #[test]
    fn handles_high_bit_and_spare_values() {
        let high = 1u64 << 63;
        assert_eq!(supported(&[3, 3, 7, 4 | high]), Some(vec![3, 3, 4, high]));
        assert_eq!(supported(&[3, 3, 3, high]), None);
    }
}

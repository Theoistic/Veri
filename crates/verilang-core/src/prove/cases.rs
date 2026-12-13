//! 2. Every case (implementation guide section 6.8).
//!
//! Applies when every variable has a finite domain. The claim is evaluated
//! as an `all` over its domains: holding everywhere gives `proved` with the
//! number of cases, and a case at which it is false gives `refuted` with its
//! values. The number of cases, in the size check and in the detail, is the
//! case count of section 6.7: the product of the sizes of the domains that
//! do not depend on an earlier variable, one factor per name. If it does not
//! pass the size check of section 6.5 (it is greater than the steps that
//! remain), the method does not apply.
//!
//! `search::quantified` is not reused: its size check is the error
//! `too_many_cases`, where here the method only does not apply, and it
//! names `all`, not `prove`, in `out_of_steps`. The walk here (`super::walk`)
//! is the same: domains in written order, a dependent domain computed when
//! the walk reaches it, one case step per value given, the whole claim
//! evaluated at each complete case, stopping at the first that is false.

use crate::eval::{Interp, Stop};
use crate::num::Nat;

use super::{Claim, Kind, Method, Source, Verdict, walk};

/// Every case: `proved` or `refuted`, or no verdict when a domain is
/// infinite or the size check fails.
pub(super) fn every_case(
    interp: &mut Interp<'_>,
    claim: &Claim<'_>,
) -> Result<Option<Verdict>, Stop> {
    if claim.vars.iter().any(|v| v.kind != Kind::Finite) {
        return Ok(None);
    }
    let mut cases = Nat::one();
    for v in &claim.vars {
        if let Some(Some(items)) = claim.fixed.get(v.group) {
            cases = &cases * &items.len();
        }
    }
    let remaining = interp.budget().steps_remaining();
    if cases > Nat::from_u64(remaining) {
        return Ok(None);
    }
    let sources = vec![Source::Domain; claim.vars.len()];
    Ok(Some(match walk(interp, claim, &sources)? {
        Some(case) => Verdict::Refuted(case),
        None => Verdict::Proved(Method::EveryCase { cases }),
    }))
}

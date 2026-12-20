use super::*;
use crate::syntax::Span;
use crate::testkit::{Rng, property};

fn tool(name: &str) -> Ident {
    Ident::new(name, Span::default())
}

fn cases(form: u32, n: u64) -> Evidence {
    Evidence::exhaustive_cases(FormId(form), Nat::from_u64(n))
}

fn with_tools(mut e: Evidence, tools: &[(&str, u32)]) -> Evidence {
    e.set_tools(
        tools
            .iter()
            .map(|(t, n)| (Source::Tool(tool(t)), *n))
            .collect(),
    );
    e
}

#[test]
fn plain_kinds() {
    assert_eq!(Evidence::computed().line(), "computed");
    assert_eq!(Evidence::proved().line(), "proved");
    assert_eq!(Evidence::of_kind(EvidenceKind::Refuted).line(), "refuted");
    assert_eq!(Evidence::of_kind(EvidenceKind::Unknown).line(), "unknown");
    let mut no_method = Evidence::of_kind(EvidenceKind::Unknown);
    no_method.no_exact_method = true;
    assert_eq!(
        no_method.line(),
        "unknown; no exact method applies, try estimate"
    );
    assert_eq!(
        Evidence::of_kind(EvidenceKind::SolvedComplete).line(),
        "solved, complete, checked by substitution"
    );
    assert_eq!(
        Evidence::of_kind(EvidenceKind::SolvedPartial).line(),
        "solved, partial, checked by substitution"
    );
}

#[test]
fn exhaustive_wordings() {
    assert_eq!(cases(0, 27).line(), "exhaustive, 27 cases");
    assert_eq!(cases(0, 1).line(), "exhaustive, 1 case");
    assert_eq!(cases(0, 0).line(), "exhaustive, 0 cases");
    let shortest = Evidence::exhaustive_search(FormId(0), SearchOutcome::Shortest);
    assert_eq!(shortest.line(), "exhaustive, no shorter sequence exists");
    let lowest = Evidence::exhaustive_search(FormId(0), SearchOutcome::Lowest);
    assert_eq!(
        lowest.line(),
        "exhaustive, no sequence with a lower value exists"
    );
    let none =
        |n| Evidence::exhaustive_search(FormId(0), SearchOutcome::NoSequence(Nat::from_u64(n)));
    assert_eq!(none(12).line(), "exhaustive, 12 states");
    assert_eq!(none(1).line(), "exhaustive, 1 state");
    // Enumerations and a search.
    let both = cases(1, 10).combined(&Evidence::exhaustive_search(
        FormId(2),
        SearchOutcome::Shortest,
    ));
    assert_eq!(
        both.line(),
        "exhaustive, 10 cases; no shorter sequence exists"
    );
    let both = cases(1, 10).combined(&Evidence::exhaustive_search(
        FormId(2),
        SearchOutcome::Lowest,
    ));
    assert_eq!(
        both.line(),
        "exhaustive, 10 cases; no sequence with a lower value exists"
    );
    // A number past u64 prints in full.
    let huge = Nat::from_u128(u128::MAX);
    let e = Evidence::exhaustive_cases(FormId(0), huge.clone()).combined(&cases(1, 1));
    assert_eq!(
        e.line(),
        format!("exhaustive, {} cases", &huge + &Nat::one())
    );
}

#[test]
fn case_counts_are_by_identity() {
    // c(3) + c(3), where c holds a find over ten cases: one evaluation.
    let c3 = cases(4, 10);
    let sum = Evidence::computed().combined(&c3).combined(&c3);
    assert_eq!(sum.line(), "exhaustive, 10 cases");
    // Two evaluations add up.
    let two = cases(4, 10).combined(&cases(5, 7));
    assert_eq!(two.line(), "exhaustive, 17 cases");
}

#[test]
fn estimated_wordings() {
    let est = |digits: u32, found: Option<bool>, roots: Option<u64>| {
        let mut e = Evidence::of_kind(EvidenceKind::Estimated);
        e.digits = Some(digits);
        e.all_roots_found = found;
        e.roots = roots.map(Nat::from_u64);
        e.line()
    };
    assert_eq!(est(6, None, None), "estimated, 6 digits");
    assert_eq!(est(1, None, None), "estimated, 1 digit");
    assert_eq!(
        est(6, Some(false), None),
        "estimated, 6 digits; other roots in range not excluded"
    );
    assert_eq!(
        est(6, Some(true), Some(1)),
        "estimated, 6 digits; exactly 1 real root exists, found"
    );
    assert_eq!(
        est(6, Some(true), Some(3)),
        "estimated, 6 digits; exactly 3 real roots exist, found"
    );
    assert_eq!(
        est(6, Some(true), Some(0)),
        "estimated, 6 digits; no real root exists in range"
    );
}

#[test]
fn tools_are_joined_and_counted() {
    let observed = with_tools(
        Evidence::of_kind(EvidenceKind::Observed),
        &[("price", 3), ("stock", 3)],
    );
    assert_eq!(
        observed.line(),
        "observed, from price (3 calls) and stock (3 calls)"
    );
    let one = with_tools(Evidence::of_kind(EvidenceKind::Observed), &[("price", 1)]);
    assert_eq!(one.line(), "observed, from price (1 call)");
    let three = with_tools(
        Evidence::of_kind(EvidenceKind::Observed),
        &[("a", 1), ("b", 2), ("c", 1)],
    );
    assert_eq!(
        three.line(),
        "observed, from a (1 call), b (2 calls) and c (1 call)"
    );
    // Tools are listed whatever the kind.
    let computed = with_tools(Evidence::computed(), &[("price", 1)]);
    assert_eq!(computed.line(), "computed, from price (1 call)");
    let ex = with_tools(cases(0, 27), &[("price", 2)]);
    assert_eq!(ex.line(), "exhaustive, 27 cases, from price (2 calls)");
}

#[test]
fn join_and_forms() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(join_and(&s(&[])), "");
    assert_eq!(join_and(&s(&["a"])), "a");
    assert_eq!(join_and(&s(&["a", "b"])), "a and b");
    assert_eq!(join_and(&s(&["a", "b", "c", "d"])), "a, b, c and d");
}

#[test]
fn mixed_kinds_name_only_the_weakest() {
    let mixed = cases(0, 27).combined(&Evidence::observed(tool("price")));
    assert_eq!(mixed.line(), "observed, from price (1 call)");
    assert_eq!(
        Evidence::proved().combined(&Evidence::computed()).kind,
        EvidenceKind::Computed
    );
}

#[test]
fn the_clock_is_named_among_the_tools_without_a_count() {
    assert_eq!(
        Evidence::observed_clock().line(),
        "observed, from the clock"
    );
    let clock_first = Evidence::observed_clock().combined(&Evidence::observed(tool("price")));
    assert_eq!(
        clock_first.line(),
        "observed, from the clock and price (1 call)"
    );
    let tool_first = Evidence::observed(tool("price")).combined(&Evidence::observed_clock());
    assert_eq!(
        tool_first.line(),
        "observed, from price (1 call) and the clock"
    );
    let mut e = cases(0, 27);
    e.set_tools(vec![
        (Source::Tool(tool("price")), 2),
        (Source::Clock, 5),
        (Source::Tool(tool("stock")), 1),
    ]);
    assert_eq!(
        e.line(),
        "exhaustive, 27 cases, from price (2 calls), the clock and stock (1 call)"
    );
    // The clock is weaker than exhaustive and stronger than estimated.
    assert_eq!(
        cases(0, 3).combined(&Evidence::observed_clock()).line(),
        "observed, from the clock"
    );
    let mut estimated = Evidence::of_kind(EvidenceKind::Estimated);
    estimated.digits = Some(6);
    assert_eq!(
        estimated.combined(&Evidence::observed_clock()).line(),
        "estimated, 6 digits, from the clock"
    );
}

#[test]
fn refuted_does_not_combine() {
    let refuted = Evidence::of_kind(EvidenceKind::Refuted);
    assert_eq!(
        refuted.clone().combined(&Evidence::proved()).kind,
        EvidenceKind::Proved
    );
    assert_eq!(
        Evidence::computed().combined(&refuted).kind,
        EvidenceKind::Computed
    );
    assert_eq!(refuted.clone().combined(&refuted).line(), "refuted");
}

#[test]
fn json_names() {
    assert_eq!(EvidenceKind::SolvedPartial.json_name(), "solved");
    assert_eq!(EvidenceKind::Exhaustive.json_name(), "exhaustive");
}

fn random_evidence(rng: &mut Rng) -> Evidence {
    let kinds = [
        EvidenceKind::Proved,
        EvidenceKind::Computed,
        EvidenceKind::Exhaustive,
        EvidenceKind::SolvedComplete,
        EvidenceKind::SolvedPartial,
        EvidenceKind::Observed,
        EvidenceKind::Estimated,
        EvidenceKind::Unknown,
        EvidenceKind::Refuted,
    ];
    let mut e = Evidence::of_kind(*rng.pick(&kinds));
    for _ in 0..rng.below(4) {
        // The same identity always carries the same count.
        let form = rng.below(6) as u32;
        std::rc::Rc::make_mut(&mut e.cases)
            .insert(FormId(form), Nat::from_u64(u64::from(form) * 7 + 1));
    }
    let names = ["a", "b", "c", "d"];
    for _ in 0..rng.below(4) {
        let name = *rng.pick(&names);
        if !e.tools.iter().any(|(t, _)| t.as_str() == name) {
            e.tools
                .push((Source::Tool(tool(name)), rng.below(5) as u32 + 1));
        }
    }
    e
}

#[test]
fn combining_is_associative_and_commutative_in_kind_and_cases() {
    property("evidence_combine_laws", 0x5eed_e71d, 2000, |rng| {
        let (a, b, c) = (
            random_evidence(rng),
            random_evidence(rng),
            random_evidence(rng),
        );
        let ab = a.clone().combined(&b);
        let ba = b.clone().combined(&a);
        if ab.kind != ba.kind || ab.cases != ba.cases || ab.case_count() != ba.case_count() {
            return Err(format!("not commutative: {a:?} {b:?}"));
        }
        let left = ab.combined(&c);
        let right = a.clone().combined(&b.clone().combined(&c));
        if left.kind != right.kind || left.cases != right.cases || left.tools != right.tools {
            return Err(format!("not associative: {a:?} {b:?} {c:?}"));
        }
        // Idempotent: a value used twice counts once.
        let aa = a.clone().combined(&a);
        if aa != a {
            return Err(format!("not idempotent: {a:?}"));
        }
        // Tools keep the order of first use: a's first, then b's new ones.
        let mut expected: Vec<&str> = a.tools.iter().map(|(t, _)| t.as_str()).collect();
        for (t, _) in &b.tools {
            if !expected.contains(&t.as_str()) {
                expected.push(t.as_str());
            }
        }
        let ab = a.clone().combined(&b);
        let got: Vec<&str> = ab.tools.iter().map(|(t, _)| t.as_str()).collect();
        if got != expected {
            return Err(format!("tool order {got:?}, expected {expected:?}"));
        }
        Ok(())
    });
}

#[test]
fn combining_shared_evidence_copies_nothing() {
    let mut big = Evidence::proved();
    for form in 0..1000 {
        big.combine(&cases(form, 2));
    }
    let copy = big.clone();
    assert!(Rc::ptr_eq(&copy.cases, &big.cases));
    let mut again = big.clone();
    again.combine(&big);
    assert!(Rc::ptr_eq(&again.cases, &big.cases));
    let mut held = big.clone();
    held.combine(&cases(3, 2));
    assert!(Rc::ptr_eq(&held.cases, &big.cases));
    let from_computed = Evidence::computed().combined(&big);
    assert!(Rc::ptr_eq(&from_computed.cases, &big.cases));
    assert_eq!(from_computed.line(), "exhaustive, 2000 cases");
}

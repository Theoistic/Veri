//! `UnitNames`: the one thing the parser takes from outside.
//!
//! Whether a spelling is a unit decides how a program is read
//! (grammar.md section 4.3), and the unit table lives in `library/`, which
//! `syntax` may not import. So the caller fills a `UnitNames` from the table
//! (implementation-guide.md section 5.1, last paragraphs): first the built-in
//! spellings, then the host's, and `parse` adds the program's own as it meets
//! `unit` statements, on its own copy. The rejected spellings of units.md
//! section 8 come with their hints, so that `unknown_unit` can give them.

use std::collections::BTreeSet;

use super::super::diag::nearest_spelling;

/// The known unit spellings, in the order they were added, and the spellings
/// rejected with a hint of their own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnitNames {
    /// Known spellings, in the order added: built-in, host, program.
    known: Vec<Box<str>>,
    /// The same spellings, for lookup.
    known_set: BTreeSet<Box<str>>,
    /// Rejected spellings with their hints, in the order added.
    rejected: Vec<(Box<str>, Box<str>)>,
}

impl UnitNames {
    /// No spellings at all.
    pub fn new() -> UnitNames {
        UnitNames::default()
    }

    /// Adds a known spelling after those already there. A spelling already
    /// known keeps its place.
    pub fn add(&mut self, spelling: &str) {
        if self.known_set.insert(spelling.into()) {
            self.known.push(spelling.into());
        }
    }

    /// Adds a spelling that is rejected with `hint` (units.md section 8). The
    /// first hint given for a spelling is kept. A known spelling is never
    /// rejected: if it is also added with [`UnitNames::add`], it is a unit.
    pub fn reject(&mut self, spelling: &str, hint: &str) {
        if !self.rejected.iter().any(|(s, _)| &**s == spelling) {
            self.rejected.push((spelling.into(), hint.into()));
        }
    }

    /// True when `spelling` is a known unit spelling. Case matters.
    pub fn is_known(&self, spelling: &str) -> bool {
        self.known_set.contains(spelling)
    }

    /// The hint of a rejected spelling that is not known.
    pub fn rejected_hint(&self, spelling: &str) -> Option<&str> {
        if self.is_known(spelling) {
            return None;
        }
        self.rejected
            .iter()
            .find(|(s, _)| &**s == spelling)
            .map(|(_, hint)| &**hint)
    }

    /// The first known spelling, in order, that differs from `spelling` only
    /// in the case of its letters.
    pub fn case_match(&self, spelling: &str) -> Option<&str> {
        self.known
            .iter()
            .map(|s| &**s)
            .find(|s| *s != spelling && s.eq_ignore_ascii_case(spelling))
    }

    /// The nearest known spelling within edit distance 1, or 2 from six
    /// characters, the first in order on a tie, when `spelling` has at least
    /// three characters (grammar.md section 4.3).
    pub fn near(&self, spelling: &str) -> Option<&str> {
        if spelling.chars().count() < 3 {
            return None;
        }
        nearest_spelling(spelling, self.known.iter().map(|s| &**s))
    }

    /// The `did you mean` of `unknown_unit` after a number: a spelling that
    /// differs only in case, or else a near one.
    pub fn suggestion(&self, spelling: &str) -> Option<&str> {
        self.case_match(spelling).or_else(|| self.near(spelling))
    }

    /// The known spellings, in the order added.
    pub fn spellings(&self) -> impl Iterator<Item = &str> {
        self.known.iter().map(|s| &**s)
    }

    /// The rejected spellings with their hints, in the order added.
    pub fn rejected(&self) -> impl Iterator<Item = (&str, &str)> {
        self.rejected.iter().map(|(s, h)| (&**s, &**h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_and_rejected() {
        let mut u = UnitNames::new();
        u.add("km");
        u.add("m");
        u.add("km");
        u.reject("gallon", "say which");
        u.reject("gallon", "another");
        assert!(u.is_known("km"));
        assert!(!u.is_known("Km"));
        assert_eq!(u.spellings().collect::<Vec<_>>(), ["km", "m"]);
        assert_eq!(u.rejected_hint("gallon"), Some("say which"));
        assert_eq!(u.rejected().count(), 1);
        assert_eq!(u.case_match("KM"), Some("km"));
        assert_eq!(u.case_match("km"), None);
        assert_eq!(u.near("kmm"), Some("km"));
        assert_eq!(u.near("kk"), None);
        assert_eq!(u.suggestion("Km"), Some("km"));
        u.add("gallon");
        assert_eq!(u.rejected_hint("gallon"), None);
    }
}

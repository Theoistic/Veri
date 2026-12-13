//! `Truth`: true, false or unknown.
//!
//! Trusted for: the three-valued logic of conditions. A condition evaluates to
//! a [`Truth`], not a `bool`, because comparing two formulas can be unknown;
//! that is the only way an unknown arises (implementation guide, section 6.3).
//! `check` records an unknown and `answer` prints it; everywhere else the
//! evaluator turns it into the error `cannot_decide`.

use std::fmt;

/// The value of a condition: true, false or unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Truth {
    /// Holds.
    True,
    /// Does not hold.
    False,
    /// Could not be decided.
    Unknown,
}

impl Truth {
    /// `not`: true and false swap, unknown stays unknown.
    #[allow(clippy::should_implement_trait)]
    pub const fn not(self) -> Truth {
        match self {
            Truth::True => Truth::False,
            Truth::False => Truth::True,
            Truth::Unknown => Truth::Unknown,
        }
    }

    /// `and`: false if either side is false, true if both are true,
    /// otherwise unknown.
    pub const fn and(self, other: Truth) -> Truth {
        match (self, other) {
            (Truth::False, _) | (_, Truth::False) => Truth::False,
            (Truth::True, Truth::True) => Truth::True,
            _ => Truth::Unknown,
        }
    }

    /// `or`: true if either side is true, false if both are false,
    /// otherwise unknown.
    pub const fn or(self, other: Truth) -> Truth {
        match (self, other) {
            (Truth::True, _) | (_, Truth::True) => Truth::True,
            (Truth::False, Truth::False) => Truth::False,
            _ => Truth::Unknown,
        }
    }

    /// `implies`: `not self or other`.
    pub const fn implies(self, other: Truth) -> Truth {
        self.not().or(other)
    }

    /// The truth of a `bool`.
    pub const fn from_bool(value: bool) -> Truth {
        if value { Truth::True } else { Truth::False }
    }

    /// The `bool`, or `None` for unknown.
    pub const fn to_bool(self) -> Option<bool> {
        match self {
            Truth::True => Some(true),
            Truth::False => Some(false),
            Truth::Unknown => None,
        }
    }

    /// Whether it is unknown.
    pub const fn is_unknown(self) -> bool {
        matches!(self, Truth::Unknown)
    }

    /// The word a check line prints: `true`, `false` or `unknown`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Truth::True => "true",
            Truth::False => "false",
            Truth::Unknown => "unknown",
        }
    }
}

impl From<bool> for Truth {
    fn from(value: bool) -> Truth {
        Truth::from_bool(value)
    }
}

impl fmt::Display for Truth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Truth; 3] = [Truth::True, Truth::False, Truth::Unknown];

    /// Kleene logic, worked out from the meaning of unknown: a result is known
    /// only when every way of filling in the unknowns gives the same answer.
    fn by_cases(a: Truth, b: Truth, op: fn(bool, bool) -> bool) -> Truth {
        let fill = |t: Truth| -> Vec<bool> {
            match t {
                Truth::True => vec![true],
                Truth::False => vec![false],
                Truth::Unknown => vec![false, true],
            }
        };
        let mut results = Vec::new();
        for x in fill(a) {
            for y in fill(b) {
                results.push(op(x, y));
            }
        }
        if results.iter().all(|r| *r) {
            Truth::True
        } else if results.iter().all(|r| !*r) {
            Truth::False
        } else {
            Truth::Unknown
        }
    }

    #[test]
    fn connectives_match_filling_in_the_unknowns() {
        for a in ALL {
            for b in ALL {
                assert_eq!(a.and(b), by_cases(a, b, |x, y| x && y), "{a} and {b}");
                assert_eq!(a.or(b), by_cases(a, b, |x, y| x || y), "{a} or {b}");
                assert_eq!(
                    a.implies(b),
                    by_cases(a, b, |x, y| !x || y),
                    "{a} implies {b}"
                );
            }
            assert_eq!(a.not(), by_cases(a, a, |x, _| !x), "not {a}");
            assert_eq!(a.not().not(), a);
        }
    }

    #[test]
    fn conversions() {
        assert_eq!(Truth::from(true), Truth::True);
        assert_eq!(Truth::from(false), Truth::False);
        assert_eq!(Truth::True.to_bool(), Some(true));
        assert_eq!(Truth::False.to_bool(), Some(false));
        assert_eq!(Truth::Unknown.to_bool(), None);
        assert!(Truth::Unknown.is_unknown());
        assert_eq!(Truth::Unknown.to_string(), "unknown");
        assert_eq!(Truth::False.as_str(), "false");
    }
}

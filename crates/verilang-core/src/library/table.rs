//! The library table: every function that exists without being declared.
//!
//! This is the single source in code for library.md. The checker reads the
//! forms a function accepts from it, and the evaluator its cost. A test in
//! `verilang-cli/tests/doc_tables` compares it with the document.

use crate::syntax::Delivery;

/// How the library cost of a function is counted (implementation guide,
/// section 6.5). The call node's step is charged as well.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cost {
    /// 1, plus 1 per item of every list, set, map or text it is given, plus
    /// 1 per item of one it returns.
    Standard,
    /// `sort`: `n * ceil(log2(n + 1))` on `n` items.
    Sort,
    /// `is_prime`: 1, plus the cube of the number of decimal digits.
    IsPrime,
    /// `factors` and `prime_factors`: 1, plus 1 per trial division and divisor.
    Factors,
}

/// Where library.md states a form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stated {
    /// In the Function column of one of its tables.
    Column,
    /// Only in the Notes column, as "also accepts" or "also takes".
    Notes,
}

/// One form of a library function. A function with several forms, such as
/// `round`, has one row for each.
#[derive(Clone, Copy, Debug)]
pub struct Function {
    /// The name: `round`.
    pub name: &'static str,
    /// The call as library.md writes it: `round(x: Number, places: Whole)`.
    /// In a row stated only in the Notes column, `Quantity` stands for a
    /// quantity of any one kind, and a result written `Quantity` has the
    /// kind of the argument. library.md has no type name for this.
    pub signature: &'static str,
    /// The type of the result as library.md writes it: `Number`.
    pub gives: &'static str,
    /// Where library.md states this form.
    pub stated: Stated,
    /// How its library cost is counted.
    pub cost: Cost,
    /// The milestone or stage that delivers this form.
    pub delivery: Delivery,
    /// True for `sin`, `cos`, `exp`, `log` and `sqrt`, which from milestone 2
    /// take a number and give a number inside `estimate`.
    pub inside_estimate: bool,
    /// True for `today` and `now`, which read the host's clock: the
    /// evaluator answers them, not the library's files, and the checker
    /// treats a call of one as it treats a tool call.
    pub clock: bool,
    /// One line that says what the function does.
    pub description: &'static str,
}

/// A form stated in the Function column, with the standard cost, delivered
/// in milestone 1 and not usable inside `estimate`. The methods below change
/// one of these.
const fn row(
    name: &'static str,
    signature: &'static str,
    gives: &'static str,
    description: &'static str,
) -> Function {
    Function {
        name,
        signature,
        gives,
        stated: Stated::Column,
        cost: Cost::Standard,
        delivery: Delivery::Milestone1,
        inside_estimate: false,
        clock: false,
        description,
    }
}

impl Function {
    /// Stated only in the Notes column.
    const fn notes(self) -> Self {
        Self {
            stated: Stated::Notes,
            ..self
        }
    }

    /// With its own library cost.
    const fn cost(self, cost: Cost) -> Self {
        Self { cost, ..self }
    }

    /// Delivered with algebra.
    const fn algebra(self) -> Self {
        Self {
            delivery: Delivery::Algebra,
            ..self
        }
    }

    /// Usable inside `estimate` from milestone 2.
    const fn estimate(self) -> Self {
        Self {
            inside_estimate: true,
            ..self
        }
    }

    /// Reads the host's clock.
    const fn clock(self) -> Self {
        Self {
            clock: true,
            ..self
        }
    }
}

/// Every form of every library function, in the order of library.md.
pub static FUNCTIONS: &[Function] = &[
    // Section 2, "Numbers".
    row(
        "abs",
        "abs(x: Number)",
        "Number",
        "The distance of a number from zero",
    ),
    row(
        "abs",
        "abs(q: Quantity)",
        "Quantity",
        "The size of a quantity without its sign, in its own unit",
    )
    .notes(),
    row(
        "min",
        "min(a, b, …)",
        "T",
        "The smallest of two or more values of one ordered type",
    ),
    row(
        "min",
        "min(xs: List of T)",
        "T",
        "The smallest item of a non-empty list",
    ),
    row(
        "max",
        "max(a, b, …)",
        "T",
        "The largest of two or more values of one ordered type",
    ),
    row(
        "max",
        "max(xs: List of T)",
        "T",
        "The largest item of a non-empty list",
    ),
    row(
        "sum",
        "sum(xs: List of Number)",
        "Number",
        "The total of a list of numbers, 0 for an empty list",
    ),
    row(
        "sum",
        "sum(xs: List of Quantity)",
        "Quantity",
        "The total of quantities of one kind, 0 in the base unit when empty",
    )
    .notes(),
    row(
        "product",
        "product(xs: List of Number)",
        "Number",
        "The product of a list of numbers, 1 for an empty list",
    ),
    row(
        "mean",
        "mean(xs: List of Number)",
        "Number",
        "The exact mean of a non-empty list of numbers",
    ),
    row(
        "mean",
        "mean(xs: List of Quantity)",
        "Quantity",
        "The mean of quantities of one kind, in the unit of the first",
    )
    .notes(),
    row(
        "median",
        "median(xs: List of Number)",
        "Number",
        "The middle item, or the mean of the two middle items",
    ),
    row(
        "median",
        "median(xs: List of Quantity)",
        "Quantity",
        "The median of quantities of one kind, in the unit of the first",
    )
    .notes(),
    row(
        "gcd",
        "gcd(a: Whole, b: Whole)",
        "Whole",
        "The greatest common divisor, never negative",
    ),
    row(
        "lcm",
        "lcm(a: Whole, b: Whole)",
        "Whole",
        "The least common multiple, never negative",
    ),
    row(
        "factorial",
        "factorial(n: Whole)",
        "Whole",
        "The product of the integers from 1 through n",
    ),
    row(
        "binomial",
        "binomial(n: Whole, k: Whole)",
        "Whole",
        "The number of k-element subsets of n elements",
    ),
    row(
        "is_prime",
        "is_prime(n: Whole)",
        "Bool",
        "Whether a whole number is prime, decided exactly",
    )
    .cost(Cost::IsPrime),
    row(
        "factors",
        "factors(n: Whole)",
        "List of Whole",
        "Every positive divisor in rising order",
    )
    .cost(Cost::Factors),
    row(
        "prime_factors",
        "prime_factors(n: Whole)",
        "List of Whole",
        "The prime factors with repeats, in rising order",
    )
    .cost(Cost::Factors),
    row(
        "digits",
        "digits(n: Whole)",
        "List of Whole",
        "The decimal digits, most significant first",
    ),
    row(
        "sqrt",
        "sqrt(x: Number)",
        "Number",
        "The exact square root, an error when there is none",
    )
    .estimate(),
    row(
        "sqrt",
        "sqrt(q: Quantity)",
        "Quantity",
        "The exact square root of a quantity whose kind has even powers",
    )
    .notes()
    .estimate(),
    row(
        "floor",
        "floor(x: Number)",
        "Whole",
        "The largest whole number not above the argument",
    ),
    row(
        "floor",
        "floor(q: Quantity)",
        "Quantity",
        "The shown number of a quantity floored, in its own unit",
    )
    .notes(),
    row(
        "ceiling",
        "ceiling(x: Number)",
        "Whole",
        "The smallest whole number not below the argument",
    ),
    row(
        "ceiling",
        "ceiling(q: Quantity)",
        "Quantity",
        "The shown number of a quantity raised to a whole number, in its own unit",
    )
    .notes(),
    row(
        "round",
        "round(x: Number)",
        "Whole",
        "The nearest whole number, a half rounding away from zero",
    ),
    row(
        "round",
        "round(x: Number, places: Whole)",
        "Number",
        "Rounded to that many decimal places, a half away from zero",
    ),
    row(
        "round",
        "round(q: Quantity)",
        "Quantity",
        "The shown number of a quantity rounded, in its own unit",
    )
    .notes(),
    row(
        "round",
        "round(q: Quantity, places: Whole)",
        "Quantity",
        "The shown number of a quantity rounded to that many places, in its own unit",
    )
    .notes(),
    row(
        "number",
        "number(t: Text)",
        "Number",
        "Reads text written as a number literal",
    ),
    // Section 3, "Text".
    row(
        "length",
        "length(t: Text)",
        "Whole",
        "The number of characters in a text",
    ),
    row(
        "length",
        "length(xs: List of T)",
        "Whole",
        "The number of items in a list or a range",
    )
    .notes(),
    row(
        "length",
        "length(s: Set of T)",
        "Whole",
        "The number of items in a set",
    )
    .notes(),
    row(
        "length",
        "length(m: Map of K to V)",
        "Whole",
        "The number of entries in a map",
    )
    .notes(),
    row(
        "lower",
        "lower(t: Text)",
        "Text",
        "The text in lower case, by the full Unicode mapping",
    ),
    row(
        "upper",
        "upper(t: Text)",
        "Text",
        "The text in upper case, by the full Unicode mapping",
    ),
    row(
        "reverse",
        "reverse(t: Text)",
        "Text",
        "The characters of a text in reverse order",
    ),
    row(
        "reverse",
        "reverse(xs: List of T)",
        "List of T",
        "The items of a list in reverse order",
    )
    .notes(),
    row(
        "split",
        "split(t: Text, separator: Text)",
        "List of Text",
        "The pieces between separators, empty pieces kept",
    ),
    row(
        "join",
        "join(xs: List of Text, separator: Text)",
        "Text",
        "The texts joined with a separator between them",
    ),
    row(
        "occurrences",
        "occurrences(t: Text, piece: Text)",
        "Whole",
        "How many times a piece occurs, left to right without overlap",
    ),
    row(
        "words",
        "words(t: Text)",
        "List of Text",
        "The words of a text, split on runs of spaces, tabs and line breaks",
    ),
    row(
        "trim",
        "trim(t: Text)",
        "Text",
        "The text without spaces, tabs and line breaks at either end",
    ),
    row(
        "replace",
        "replace(t: Text, old: Text, new: Text)",
        "Text",
        "Every occurrence of one piece replaced by another, left to right",
    ),
    row(
        "starts_with",
        "starts_with(t: Text, piece: Text)",
        "Bool",
        "Whether the text begins with the piece",
    ),
    row(
        "ends_with",
        "ends_with(t: Text, piece: Text)",
        "Bool",
        "Whether the text ends with the piece",
    ),
    row(
        "text",
        "text(x: T)",
        "Text",
        "The value as an answer would print it",
    ),
    row(
        "text",
        "text(x: Number, places: Whole)",
        "Text",
        "The number with exactly that many digits after the point",
    ),
    row(
        "text",
        "text(q: Quantity, places: Whole)",
        "Text",
        "The quantity with exactly that many digits after the point",
    )
    .notes(),
    // Section 4, "Lists, sets and maps".
    row(
        "get",
        "get(xs: List of T, position: Whole)",
        "T",
        "The item at a position of a list, counting from 1",
    ),
    row(
        "get",
        "get(t: Text, position: Whole)",
        "Text",
        "The character at a position of a text, counting from 1",
    ),
    row(
        "get",
        "get(m: Map of K to V, key: K)",
        "V",
        "The value stored under a key of a map",
    ),
    row(
        "first",
        "first(xs: List of T)",
        "T",
        "The first item of a non-empty list",
    ),
    row(
        "last",
        "last(xs: List of T)",
        "T",
        "The last item of a non-empty list",
    ),
    row(
        "sort",
        "sort(xs: List of T)",
        "List of T",
        "The items in rising order, equal items in their original order",
    )
    .cost(Cost::Sort),
    row(
        "unique",
        "unique(xs: List of T)",
        "List of T",
        "The list without later duplicates",
    ),
    row(
        "position",
        "position(xs: List of T, x: T)",
        "Whole",
        "The position of the first item equal to x, counting from 1",
    ),
    row(
        "position",
        "position(t: Text, piece: Text)",
        "Whole",
        "The position of the first occurrence of a piece, counting from 1",
    ),
    row(
        "distinct",
        "distinct(a, b, …)",
        "Bool",
        "Whether no two of the values are equal",
    ),
    row(
        "distinct",
        "distinct(xs: List of T)",
        "Bool",
        "Whether no two items of the list are equal",
    ),
    row(
        "tally",
        "tally(xs: List of T)",
        "Map of T to Int",
        "How many times each value occurs in a list",
    ),
    row(
        "set",
        "set(xs: List of T)",
        "Set of T",
        "The set of the items of a list",
    ),
    row(
        "list",
        "list(s: Set of T)",
        "List of T",
        "The items of a set in printing order",
    ),
    row(
        "keys",
        "keys(m: Map of K to V)",
        "List of K",
        "The keys of a map in printing order",
    ),
    row(
        "values",
        "values(m: Map of K to V)",
        "List of V",
        "The values of a map in the order of their keys",
    ),
    row(
        "union",
        "union(a: Set of T, b: Set of T)",
        "Set of T",
        "The items that are in either set",
    ),
    row(
        "intersection",
        "intersection(a: Set of T, b: Set of T)",
        "Set of T",
        "The items that are in both sets",
    ),
    row(
        "difference",
        "difference(a: Set of T, b: Set of T)",
        "Set of T",
        "The items of the first set that are not in the second",
    ),
    row(
        "permutations",
        "permutations(xs: List of T)",
        "List of List of T",
        "Every ordering of a list",
    ),
    row(
        "combinations",
        "combinations(xs: List of T, size: Whole)",
        "List of List of T",
        "Every choice of that many items, each in the list's order",
    ),
    row(
        "subsets",
        "subsets(xs: List of T)",
        "List of List of T",
        "Every subset of a list, by size, smallest first",
    ),
    row(
        "probability",
        "probability(outcomes: List of Bool)",
        "Number",
        "Fraction of equally likely outcomes that are true",
    ),
    row(
        "reachable",
        "reachable(edges: List of List of T, start: T, goal: T)",
        "Bool",
        "Whether a directed path exists from start to goal",
    ),
    row(
        "shortest_path",
        "shortest_path(edges: List of List of T, start: T, goal: T)",
        "List of T",
        "A shortest directed path including both ends, or an empty list",
    ),
    row(
        "connected",
        "connected(edges: List of List of T)",
        "Bool",
        "Whether all endpoints are connected ignoring direction",
    ),
    row(
        "connected",
        "connected(edges: List of List of T, nodes: List of T)",
        "Bool",
        "Connectivity including isolated nodes, ignoring direction",
    ),
    row(
        "has_cycle",
        "has_cycle(edges: List of List of T)",
        "Bool",
        "Whether a directed cycle exists",
    ),
    row(
        "dependencies",
        "dependencies(edges: List of List of T, node: T)",
        "List of T",
        "All direct and indirect prerequisites in breadth-first order",
    ),
    row(
        "topological_sort",
        "topological_sort(edges: List of List of T)",
        "List of T",
        "A prerequisite-first ordering, or an error on a cycle",
    ),
    row(
        "topological_sort",
        "topological_sort(edges: List of List of T, nodes: List of T)",
        "List of T",
        "A prerequisite-first ordering including isolated nodes",
    ),
    row(
        "dependency_layers",
        "dependency_layers(edges: List of List of T)",
        "List of List of T",
        "Parallel groups of tasks in prerequisite order",
    ),
    row(
        "dependency_layers",
        "dependency_layers(edges: List of List of T, nodes: List of T)",
        "List of List of T",
        "Parallel groups of tasks including isolated nodes",
    ),
    row(
        "flatten",
        "flatten(rows: List of List of T)",
        "List of T",
        "Concatenate the rows in order",
    ),
    row(
        "reshape",
        "reshape(xs: List of T, width: Whole)",
        "List of List of T",
        "Split into rows of equal positive width",
    ),
    row(
        "transpose",
        "transpose(rows: List of List of T)",
        "List of List of T",
        "Exchange rows and columns of a rectangular grid",
    ),
    row(
        "blocks",
        "blocks(rows: List of List of T, height: Whole, width: Whole)",
        "List of List of T",
        "Partition a rectangle into blocks in reading order",
    ),
    row(
        "matmul",
        "matmul(a: List of List of Number, b: List of List of Number)",
        "List of List of Number",
        "Exact matrix product",
    ),
    row(
        "assignments",
        "assignments(domains: List of List of T, groups: List of List of Int, limit: Whole)",
        "List of List of T",
        "Up to limit assignments with distinct values within each index group",
    ),
    row(
        "bidirectional_path",
        "bidirectional_path(edges: List of List of T, start: T, goal: T)",
        "List of T",
        "Fewest directed hops by searching from both endpoints",
    ),
    row(
        "cheapest_path",
        "cheapest_path(edges: List of List of T, costs: List of Number, start: T, goal: T)",
        "List of T",
        "Minimum total nonnegative edge cost, or an empty list",
    ),
    row(
        "astar_path",
        "astar_path(edges: List of List of T, costs: List of Number, start: T, goal: T, estimates: Map of T to Number)",
        "List of T",
        "Minimum cost with consistent estimates to the goal",
    ),
    row(
        "path_cost",
        "path_cost(edges: List of List of T, costs: List of Number, path: List of T)",
        "Number",
        "Sum the cheapest edge for each consecutive pair of vertices",
    ),
    // Section 5, "Dates and times".
    row(
        "date",
        "date(year: Whole, month: Whole, day: Whole)",
        "Date",
        "The date with this year, month and day",
    ),
    row(
        "time",
        "time(hour: Whole, minute: Whole)",
        "Time",
        "The time of day with this hour and minute",
    ),
    row(
        "time",
        "time(hour: Whole, minute: Whole, second: Number)",
        "Time",
        "The time of day with this hour, minute and second",
    ),
    row(
        "offset",
        "offset(hours: Number)",
        "Offset",
        "An offset from UTC given in hours, in whole minutes",
    ),
    row(
        "moment",
        "moment(d: Date, t: Time, o: Offset)",
        "Moment",
        "The instant at this date and time in this offset",
    ),
    row(
        "at_offset",
        "at_offset(m: Moment, o: Offset)",
        "Moment",
        "The same instant shown in another offset",
    ),
    row(
        "weekday",
        "weekday(d: Date)",
        "Weekday",
        "The day of the week of a date",
    ),
    row("year", "year(d: Date)", "Whole", "The year of a date"),
    row("month", "month(d: Date)", "Whole", "The month of a date"),
    row(
        "day",
        "day(d: Date)",
        "Whole",
        "The day of the month of a date",
    ),
    row(
        "year",
        "year(m: Moment)",
        "Whole",
        "The year of a moment, in its own offset",
    )
    .notes(),
    row(
        "month",
        "month(m: Moment)",
        "Whole",
        "The month of a moment, in its own offset",
    )
    .notes(),
    row(
        "day",
        "day(m: Moment)",
        "Whole",
        "The day of the month of a moment, in its own offset",
    )
    .notes(),
    row("hour", "hour(t: Time)", "Whole", "The hour of a time"),
    row("minute", "minute(t: Time)", "Whole", "The minute of a time"),
    row(
        "hour",
        "hour(m: Moment)",
        "Whole",
        "The hour of a moment, in its own offset",
    )
    .notes(),
    row(
        "minute",
        "minute(m: Moment)",
        "Whole",
        "The minute of a moment, in its own offset",
    )
    .notes(),
    row(
        "date",
        "date(m: Moment)",
        "Date",
        "The date of a moment, in its own offset",
    ),
    row(
        "time",
        "time(m: Moment)",
        "Time",
        "The time of day of a moment, in its own offset",
    ),
    row(
        "is_leap_year",
        "is_leap_year(year: Whole)",
        "Bool",
        "Whether a year is a leap year in the Gregorian calendar",
    ),
    row(
        "days_in_month",
        "days_in_month(year: Whole, month: Whole)",
        "Whole",
        "The number of days in a month of a year",
    ),
    row(
        "years_between",
        "years_between(a: Date, b: Date)",
        "Whole",
        "The whole calendar years from one date to another",
    ),
    row(
        "months_between",
        "months_between(a: Date, b: Date)",
        "Whole",
        "The whole calendar months from one date to another",
    ),
    row(
        "hours_minutes",
        "hours_minutes(d: Duration)",
        "(hours: Whole, minutes: Number)",
        "A duration as whole hours and the minutes left over",
    ),
    row(
        "today",
        "today()",
        "Date",
        "The current date, from the host's clock",
    )
    .clock(),
    row(
        "now",
        "now()",
        "Moment",
        "The current moment, from the host's clock",
    )
    .clock(),
    // Section 6, "Formulas".
    row(
        "expand",
        "expand(f: Formula)",
        "Formula",
        "Multiplies out the brackets of a formula",
    )
    .algebra(),
    row(
        "simplify",
        "simplify(f: Formula)",
        "Formula",
        "Reduces a formula to its canonical form, or else tidies it",
    )
    .algebra(),
    row(
        "sqrt",
        "sqrt(f: Formula)",
        "Formula",
        "The square root of a formula",
    )
    .algebra()
    .estimate(),
    row(
        "abs",
        "abs(f: Formula)",
        "Formula",
        "The absolute value of a formula",
    )
    .algebra(),
    row(
        "sin",
        "sin(f: Formula)",
        "Formula",
        "The sine of a formula, kept as written",
    )
    .algebra()
    .estimate(),
    row(
        "cos",
        "cos(f: Formula)",
        "Formula",
        "The cosine of a formula, kept as written",
    )
    .algebra()
    .estimate(),
    row(
        "exp",
        "exp(f: Formula)",
        "Formula",
        "The exponential of a formula, kept as written",
    )
    .algebra()
    .estimate(),
    row(
        "log",
        "log(f: Formula)",
        "Formula",
        "The natural logarithm of a formula, kept as written",
    )
    .algebra()
    .estimate(),
    row(
        "solution",
        "solution(s: Solutions)",
        "Number",
        "The one exact, unconditional solution of a solve",
    )
    .algebra(),
    row(
        "solution",
        "solution(s: Solutions, x: Formula)",
        "Number",
        "The value of the unknown x in the one exact, unconditional solution of a solve",
    )
    .algebra(),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_signature_is_its_name_and_brackets() {
        for f in FUNCTIONS {
            let open = format!("{}(", f.name);
            assert!(
                f.signature.starts_with(&open) && f.signature.ends_with(')'),
                "{} does not start with {open:?} and end with ')'",
                f.signature
            );
            assert!(
                !f.name.is_empty() && f.name.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                "{:?} is not a plain lower-case name",
                f.name
            );
        }
    }

    #[test]
    fn no_two_rows_have_one_signature() {
        for (i, a) in FUNCTIONS.iter().enumerate() {
            for b in &FUNCTIONS[i + 1..] {
                assert_ne!(a.signature, b.signature, "a signature appears twice");
            }
        }
    }

    #[test]
    fn every_notes_row_shares_a_name_with_a_column_row() {
        for f in FUNCTIONS.iter().filter(|f| f.stated == Stated::Notes) {
            assert!(
                FUNCTIONS
                    .iter()
                    .any(|g| g.stated == Stated::Column && g.name == f.name),
                "{} is stated only in the Notes column, but no Column row has its name",
                f.signature
            );
        }
    }

    #[test]
    fn descriptions_are_short_single_lines() {
        for f in FUNCTIONS {
            let d = f.description;
            assert!(!d.trim().is_empty(), "{} has no description", f.signature);
            assert!(
                d.chars().count() <= 80,
                "the description of {} is longer than 80 characters",
                f.signature
            );
            assert!(
                !d.contains('\n') && !d.contains('\r'),
                "the description of {} is more than one line",
                f.signature
            );
            assert!(
                !d.ends_with('.'),
                "the description of {} ends with a full stop",
                f.signature
            );
        }
    }

    #[test]
    fn rows_of_one_name_agree_on_cost_and_estimate() {
        for a in FUNCTIONS {
            for b in FUNCTIONS.iter().filter(|b| b.name == a.name) {
                assert_eq!(a.cost, b.cost, "{} and {}", a.signature, b.signature);
                assert_eq!(
                    a.inside_estimate, b.inside_estimate,
                    "{} and {}",
                    a.signature, b.signature
                );
            }
        }
    }
}

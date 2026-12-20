# Veri starting library

*A lightweight language for logic, reasoning and exact computation, designed to be written by language models.*

This is the list of functions that exist in every Veri program without being declared. It fixes each function's name, what it takes, what it gives back, and what it does at the edges. The code keeps the same list as data in `verilang-core/src/library/table.rs`, and a test compares the two.

Status: Draft for implementation. The **Source** column says where each function comes from: *spec* for those the design document names or the language owner has settled, *draft* for those this document adds because programs cannot be written without them.

## 1. Rules for every function

- **Called with brackets.** `sum(xs)`, never `sum xs`.
- **Exact.** A function returns an exact value or an error. None returns an approximation.
- **No surprises on bad input.** A function given a value it has no answer for stops the program with an error ([output.md](output.md) section 5). It never returns a placeholder.
- **Arguments outside their range are `invalid_argument`.** Each function below states the range of its arguments. An argument outside it is the error `invalid_argument`, with the message `… needs …, found …`: `factors needs a whole number of at least 1, found 0`, or `time needs an hour from 0 to 23, found 25`. `invalid_date` is kept for a day past the end of its month and for date arithmetic that leaves the years 1 to 9999 (section 5).
- **Errors decided from literals are reported before the program runs.** A literal is a number, a text, or `-` followed by a number, as written in the program. Every library error that can be decided from literal arguments alone, `invalid_date` included, is reported before the program runs: `date(2026, 2, 30)` and `factors(0)` are errors at check time.
- **Positions count from 1.** The first item of a list and the first character of text are at position 1, matching ranges such as `1..10`.
- **A character is what a reader sees.** A letter with its accent, or an emoji, is one character. Text follows Unicode 17.0, named in one constant in the code.
- **Text is compared as written.** `=` compares text code point by code point, without normalisation, so an accented letter written as one code point is not equal to the same letter written as two.
- **Text comparison is case-sensitive.** `"R" = "r"` is false. A program that wants to ignore case applies `lower` first.
- **Text matches only at character boundaries.** `contains`, `split`, `replace`, `occurrences`, `starts_with` and `ends_with` never match part of a character.
- **A range is a list of whole numbers.** A range is accepted wherever a list of whole numbers is: `sum(1..100)` is `5050`, and `length`, `contains` and `for` take one too. `10..1` is empty and is not an error.
- **Nothing is changed in place.** Every function returns a new value.
- **Cost is counted.** Every call is charged steps from the cost table in [implementation-guide.md](implementation-guide.md) section 6.5, "Budgets". A function whose result could be huge checks the size first and refuses if it will not fit.
- **Types are checked before the program runs.** Calling `sum` on a list of text is an error at check time, with the line and column.

In the tables, `T`, `K` and `V` stand for any type and `Number` includes whole numbers and fractions. `Whole` is not a type name: an argument marked `Whole` is a `Number` that is checked to be whole when the call is made, and a result marked `Whole` has the type `Int`. A value that is not whole is `not_a_whole_number`, reported before the program runs when the argument is a literal. A whole-number literal has the type `Int`, so `[1, 2]` is a `List of Int`. [implementation-guide.md](implementation-guide.md) section 6.2, "Types", states these rules. `Solutions` is the type of the result of `solve` (section 6).

## 2. Numbers

| Function | Gives | Notes | Source |
| --- | --- | --- | --- |
| `abs(x: Number)` | `Number` | Also accepts a quantity, and keeps its unit; of a quantity with a constant the sign of the constant is decided as an order is (below). Also takes a `Formula` (section 6) | spec |
| `min(a, b, …)`, `min(xs: List of T)` | `T` | Any type with an order (section 4): numbers, quantities of one kind, text, dates, times, moments, calendar steps, the named values of one type, truth values, and lists and records of these. An empty list is an error | spec |
| `max(a, b, …)`, `max(xs: List of T)` | `T` | As `min` | spec |
| `sum(xs: List of Number)` | `Number` | An empty list gives `0`. Also sums quantities of one kind; an empty list of quantities gives `0` in the base unit of the kind, such as `0 m`. `sum([])` with no item type is `0` | spec |
| `product(xs: List of Number)` | `Number` | An empty list gives `1` | draft |
| `mean(xs: List of Number)` | `Number` | The exact mean: `mean([1, 2, 4])` is `7/3`. Also takes quantities of one kind, and gives the mean in the unit of the first item; the mean of temperatures is a temperature, worked out from their differences. An empty list is an error | draft |
| `median(xs: List of Number)` | `Number` | The middle item in the order of `sort`, or the mean of the two middle items when the count is even: `median([5, 1, 4, 2])` is `3`. Also takes quantities of one kind, as `mean` does. An empty list is an error | draft |
| `gcd(a: Whole, b: Whole)` | `Whole` | Never negative. `gcd(0, 0)` is `0` | spec |
| `lcm(a: Whole, b: Whole)` | `Whole` | Never negative. `lcm(0, n)` is `0` | draft |
| `factorial(n: Whole)` | `Whole` | Product from 1 through n, with 0! = 1. Requires n >= 0 | spec |
| `binomial(n: Whole, k: Whole)` | `Whole` | Number of subsets of size k. Requires nonnegative arguments and returns zero for k > n | spec |
| `is_prime(n: Whole)` | `Bool` | False for every `n` below 2. Always exact, never probabilistic: proven for every `n` below 3317044064679887385961981 (about `3.3 * 10^24`). Above that bound `false` is still proven, but a number that would be `true` is `invalid_argument`, `is_prime needs a whole number below 3317044064679887385961981 to prove it prime, found …` | spec |
| `factors(n: Whole)` | `List of Whole` | Every positive divisor in rising order: `factors(12)` is `[1, 2, 3, 4, 6, 12]`. `n` must be at least 1 | spec |
| `prime_factors(n: Whole)` | `List of Whole` | With repeats, in rising order: `prime_factors(12)` is `[2, 2, 3]`. `n` must be at least 2 | draft |
| `digits(n: Whole)` | `List of Whole` | Decimal digits, most significant first: `digits(305)` is `[3, 0, 5]`. A negative `n` is an error | spec |
| `sqrt(x: Number)` | `Number` | The exact square root, including symbolic nested roots. Negative arguments give `no_exact_root`. Also takes a quantity whose kind has only even powers, and halves them: `sqrt(9 m^2)` is `3 m`, `sqrt(6.25 km^2)` is `2.5 km`. A unit with an odd power, such as `km*m`, is first shown in the base unit of the kind. A shown number with no rational root gives a quantity with a constant: `sqrt(2 m^2)` is `sqrt(2) * 1 m`, and `sqrt(pi * 4 m^2)` is `sqrt(pi) * 2 m`. A negative quantity is `no_exact_root`; a kind with an odd power is `wrong_type` | spec |
| `floor(x: Number)` | `Whole` | The largest whole number not above `x`. Also accepts a quantity, and keeps its unit: `floor(7.9 m)` is `7 m` | draft |
| `ceiling(x: Number)` | `Whole` | The smallest whole number not below `x`. Also accepts a quantity, and keeps its unit | draft |
| `round(x: Number)` | `Whole` | To the nearest whole number; a half rounds away from zero, so `round(2.5)` is `3` and `round(-2.5)` is `-3`. Also accepts a quantity, and keeps its unit | draft |
| `round(x: Number, places: Whole)` | `Number` | To that many decimal places, same rule. `round(3.14159, 2)` is `3.14`. Also accepts a quantity and rounds the number it shows: `round(7 lb in kg, 2)` is `3.18 kg` | draft |
| `number(t: Text)` | `Number` | Reads text written as a number literal, with an optional leading minus. Any other text, such as `number("abc")`, is `invalid_argument` | spec |

`div` and `mod` are operators, not functions. They accept any two numbers and floor: `7.5 div 2` is `3` and `7.5 mod 2` is `1.5`. They also accept two quantities of one kind: `7 m div 2 m` is `3`, and `7 m mod 2 m` is `1 m`. Any other pair is `wrong_type`. Dividing by zero with `/`, `div` or `mod` is an error.

`^` raises to a power. Negative whole exponents give reciprocals and `0^0` gives `1`. Zero to a negative power is `division_by_zero`. Fractional powers can give exact rationals, square roots or symbolic cube roots. Other unsupported roots give `no_exact_root`. A quantity takes whole-number exponents only.

The digits of a number are the decimal digits of its numerator, plus those of its denominator when that is not 1. Every number result is checked against `Limits::number_digits` (100 000 by default) after it is computed, and one with more digits is the error `number_too_large`; its step cost has been charged already. A power whose result must be too long is refused before it is computed, so `2^2^40` is refused at once; [implementation-guide.md](implementation-guide.md) section 4, "`verilang-core::num`", gives the rule.

A quantity may carry an exact constant ([units.md](units.md) section 1). `floor`, `ceiling` and `round` of one give an ordinary quantity in its unit: `round(pi * (3 m)^2, 2)` is `28.27 m^2`. `sum` and `mean` take such quantities, as does `text` (with places, the number rounded first: `text(pi * 1 m, 3)` is `"3.142 m"`); `min`, `max`, `sort` and `median` order a constant that is an exact root exactly and refuse one that is a formula, as they refuse such constants without a unit. `hours_minutes` and date and time arithmetic need a fraction: `date(2026, 1, 1) + pi * 1 day` is `no_exact_root`. `estimate` also takes a quantity: `estimate pi * (3 m)^2 to 2 digits` is `≈ 28.27 m^2` ([output.md](output.md) section 2, "Estimates").

Rounding is the only way a program loses precision, and it has to ask. The evidence stays `computed`, because the rounded value is itself exact. `floor`, `ceiling`, `round` and the order comparisons also decide a constant with no exact value, such as `round(pi * 3, 2)` (`9.42`) or `sqrt(2) + sqrt(3) > 3`, from the mathematics library's guaranteed bounds, refined until they decide; if they never do, as for two equal values, the error is the one without the library.

## 3. Text

| Function | Gives | Notes | Source |
| --- | --- | --- | --- |
| `length(t: Text)` | `Whole` | Number of characters. Also the number of items in a list, set, map or range | spec |
| `lower(t: Text)` | `Text` | Unicode full lower-case mapping, with no language-specific rules, independent of the machine's language settings | spec |
| `upper(t: Text)` | `Text` | Unicode full upper-case mapping, as `lower`: `upper("ß")` is `"SS"` | spec |
| `reverse(t: Text)` | `Text` | Character by character, so an accented letter stays whole. Also reverses a list | spec |
| `split(t: Text, separator: Text)` | `List of Text` | Empty pieces are kept: `split("a,,b", ",")` is `["a", "", "b"]`. An empty `separator` is an error | spec |
| `join(xs: List of Text, separator: Text)` | `Text` | `join(["a", "b"], "-")` is `"a-b"`. Two texts are joined with `+`: `"a" + "b"` is `"ab"` | spec |
| `occurrences(t: Text, piece: Text)` | `Whole` | Counted left to right without overlap: `occurrences("aaaa", "aa")` is `2`. An empty `piece` is an error | spec |
| `words(t: Text)` | `List of Text` | Splits on runs of spaces, tabs and line breaks; no empty pieces | draft |
| `trim(t: Text)` | `Text` | Removes spaces, tabs and line breaks from both ends | draft |
| `replace(t: Text, old: Text, new: Text)` | `Text` | Every occurrence, left to right without overlap | draft |
| `starts_with(t: Text, piece: Text)` | `Bool` | | draft |
| `ends_with(t: Text, piece: Text)` | `Bool` | | draft |
| `text(x: T)` | `Text` | The value as an answer would print it, on one line and never cut. A `Text` argument is returned unchanged, without quotes; text inside a collection keeps its quotes | spec |
| `text(x: Number, places: Whole)` | `Text` | Exactly `places` digits after the point, rounded as `round` rounds and padded with zeros: `text(3.5, 2)` is `"3.50"`, `text(2 / 3, 3)` is `"0.667"`, `text(7, 0)` is `"7"`. Also takes a quantity, written with its unit: `text(12.5 USD, 2)` is `"12.50 USD"`. `places` is from 0 to 1000 | draft |

Whether one text is inside another is the operator `t contains piece`, not a function.

## 4. Lists, sets and maps

| Function | Gives | Notes | Source |
| --- | --- | --- | --- |
| `get(xs: List of T, position: Whole)` | `T` | Counts from 1. A position below 1 or above the length is the error `out_of_range` | spec |
| `get(t: Text, position: Whole)` | `Text` | One character | spec |
| `get(m: Map of K to V, key: K)` | `V` | A missing key is an error. Test first with `m contains key` | spec |
| `first(xs: List of T)`, `last(xs: List of T)` | `T` | An empty list is an error | draft |
| `sort(xs: List of T)` | `List of T` | Rising order, for any type with an order (below). Equal items keep their original order | spec |
| `unique(xs: List of T)` | `List of T` | Removes later duplicates, keeping first appearances in order | spec |
| `position(xs: List of T, x: T)`, `position(t: Text, piece: Text)` | `Whole` | Counts from 1: the first item equal to `x`, or the first character of the first occurrence of `piece`, matched as `contains` matches. `position("abcdefghijklmnopqrstuvwxyz", "e")` is `5`, which turns a letter into a number. An item or piece that is not there is an error, as a missing key of `get` is. Test first with `xs contains x` | draft |
| `distinct(a, b, …)`, `distinct(xs: List of T)` | `Bool` | True when no two values are equal | spec |
| `tally(xs: List of T)` | `Map of T to Int` | How many times each value occurs: `tally(["a", "b", "a"])` is `{"a": 2, "b": 1}`. An empty list gives `{}` | spec |
| `set(xs: List of T)` | `Set of T` | | spec |
| `list(s: Set of T)` | `List of T` | In printing order (below) | draft |
| `keys(m: Map of K to V)` | `List of K` | In printing order (below) | draft |
| `values(m: Map of K to V)` | `List of V` | In the order of their keys | draft |
| `union(a: Set of T, b: Set of T)` | `Set of T` | | draft |
| `intersection(a: Set of T, b: Set of T)` | `Set of T` | | draft |
| `difference(a: Set of T, b: Set of T)` | `Set of T` | The items of `a` that are not in `b` | draft |
| `permutations(xs: List of T)` | `List of List of T` | Every ordering, in the order produced by position. Refused with `too_many_cases` before it starts if the count exceeds the budget | spec |
| `combinations(xs: List of T, size: Whole)` | `List of List of T` | Every choice of `size` items, each in the list's order. The choices are listed in order of position in the input: `combinations([1, 2, 3], 2)` is `[[1, 2], [1, 3], [2, 3]]`. Refused with `too_many_cases` before it starts if the count exceeds the budget | spec |
| `subsets(xs: List of T)` | `List of List of T` | All 2^n of them, by size, smallest first, and within one size in order of position: `subsets([1, 2])` is `[[], [1], [2], [1, 2]]`. Refused with `too_many_cases` before it starts if the count exceeds the budget | spec |
| `probability(outcomes: List of Bool)` | `Number` | Fraction of equally likely outcomes that are true | spec |
| `reachable(edges: List of List of T, start: T, goal: T)` | `Bool` | Whether a directed path exists from start to goal | spec |
| `shortest_path(edges: List of List of T, start: T, goal: T)` | `List of T` | A shortest directed path including both ends, or an empty list | spec |
| `connected(edges: List of List of T)` | `Bool` | Whether all endpoints are connected ignoring direction | spec |
| `connected(edges: List of List of T, nodes: List of T)` | `Bool` | Connectivity including isolated nodes, ignoring direction | spec |
| `has_cycle(edges: List of List of T)` | `Bool` | Whether a directed cycle exists | spec |
| `dependencies(edges: List of List of T, node: T)` | `List of T` | All direct and indirect prerequisites in breadth-first order | spec |
| `topological_sort(edges: List of List of T)` | `List of T` | A prerequisite-first ordering, or an error on a cycle | spec |
| `topological_sort(edges: List of List of T, nodes: List of T)` | `List of T` | A prerequisite-first ordering including isolated nodes | spec |
| `dependency_layers(edges: List of List of T)` | `List of List of T` | Parallel groups of tasks in prerequisite order | spec |
| `dependency_layers(edges: List of List of T, nodes: List of T)` | `List of List of T` | Parallel groups of tasks including isolated nodes | spec |
| `flatten(rows: List of List of T)` | `List of T` | Concatenate the rows in order. Two lists are joined with `+`: `[1, 2] + [3]` is `[1, 2, 3]` | spec |
| `reshape(xs: List of T, width: Whole)` | `List of List of T` | Split into rows of equal positive width | spec |
| `transpose(rows: List of List of T)` | `List of List of T` | Exchange rows and columns of a rectangular grid | spec |
| `blocks(rows: List of List of T, height: Whole, width: Whole)` | `List of List of T` | Partition a rectangle into blocks in reading order | spec |
| `matmul(a: List of List of Number, b: List of List of Number)` | `List of List of Number` | Exact matrix product | spec |
| `assignments(domains: List of List of T, groups: List of List of Int, limit: Whole)` | `List of List of T` | Up to limit assignments with distinct values within each index group | spec |
| `bidirectional_path(edges: List of List of T, start: T, goal: T)` | `List of T` | Fewest directed hops by searching from both endpoints | spec |
| `cheapest_path(edges: List of List of T, costs: List of Number, start: T, goal: T)` | `List of T` | Minimum total nonnegative edge cost, or an empty list | spec |
| `astar_path(edges: List of List of T, costs: List of Number, start: T, goal: T, estimates: Map of T to Number)` | `List of T` | Minimum cost with consistent estimates to the goal | spec |
| `path_cost(edges: List of List of T, costs: List of Number, path: List of T)` | `Number` | Sum the cheapest edge for each consecutive pair of vertices | spec |

**Equality.** `=` and `!=` are defined between two values of one type; any other pair is `wrong_type`. Quantities are equal when their sizes are equal, whatever the units: `1 km = 1000 m` is true. Moments are equal when they are the same instant. A set keeps the first of two equal items, so `set([1 km, 1000 m])` has one item, `1 km`.

**Formulas with no canonical form.** A formula printed as a polynomial or a fraction of polynomials in its symbols is in canonical form: two that print differently are different values (`x` and `2 * x`). Any other formula, one with `sin`, `cos`, `exp`, `log` or a root in it, can be stored in two forms that are one value: `sin(x) * 2` and `2 * sin(x)`, `pi` and `sqrt(pi)^2`; so can a constant such as `sqrt(2) + sqrt(3)`, and a quantity whose number holds one, such as `pi * 2 m`. Wherever a result depends on whether two values are the same (`=` and `!=` on lists, records, sets and maps, `contains`, `distinct`, `unique`, `tally`, `set`, `position`, `get` on a map, `union`, `intersection`, `difference`, the nodes of the graph functions and the values of `assignments`, the keys of a map written with `{…}`, a `when` pattern), two such forms are decided as `=` decides them, item by item. Decided the same, they are one value, and the first one met is kept: `unique([sqrt(pi)^2, pi])` is `[sqrt(pi)^2]`. Not decided, a truth value is `unknown`, as for `pi = sqrt(pi^2)` (`distinct(pi, sqrt(pi^2))`, `[sin(x)^2 + cos(x)^2] = [1]`), and any other result is `cannot_decide`: `unique([pi, sqrt(pi^2)])` gives `cannot decide whether pi = sqrt(pi^2)`. `=` tells two formulas with a symbol apart when they take different values at a point where both are defined, so `set([x, sin(x)])` has two members, while `unique([sin(x)^2 + cos(x)^2, 1])` is `cannot_decide`.

**Order.** `<` and the other comparisons, `sort`, `min` and `max` are defined for numbers, quantities of one kind, text, dates, times, moments, calendar steps, the named values of one type, in declaration order, and truth values, `false` before `true`. Two lists compare item by item, the shorter first when it is the start of the other, and a range as the list of its numbers; two records of one type compare field by field in their written order. Both need items or fields of types with an order: `sort([(age: p.age, name: p.name) for p in people])` sorts by age and then by name. Any other type, sets and maps among them, is `not_comparable`. `sort` is stable.

**Dictionary order for text.** Two texts are compared by their lower-case forms, made with the full case mapping that `lower` uses, code point by code point. If those are equal, the texts themselves are compared code point by code point. No other rule applies, such as a rule for accents, and the order does not depend on the machine's settings: `sort(["banana", "Apple", "cherry"])` is `["Apple", "banana", "cherry"]`. `sort`, `min`, `max`, `<` and the order inside sets and maps all use this rule for text.

**Order inside sets and maps.** A set has no order of its own. Wherever one is needed, for printing, for `list` and for `keys`, the printing order is used, so output never depends on how the set was built. The printing order is the order above, extended to every value: `false` before `true`, lists and records item by item, and sets and maps as their sorted items. A type used as a domain is enumerated in declaration order.

### Graphs and finite probability

Each edge is a two-item list `[prerequisite, dependent]`. Edges are directed. Repeated edges count once. Supply a second list to `connected`, `topological_sort` or `dependency_layers` to include isolated nodes. The examples in the [graph guide](graphs.md) show ordering and failure cases.

`probability` divides the number of true entries by the list length. It counts repeated outcomes separately. The empty list gives `empty_collection`.

## 5. Dates and times

| Function | Gives | Notes | Source |
| --- | --- | --- | --- |
| `date(year: Whole, month: Whole, day: Whole)` | `Date` | In the Gregorian calendar extended backwards. A year outside 1 to 9999, a month outside 1 to 12 or a day outside 1 to 31 is `invalid_argument`; a day past the end of its month, such as `date(2026, 2, 30)`, is `invalid_date` | spec |
| `time(hour: Whole, minute: Whole)` | `Time` | Hour 0 to 23, minute 0 to 59 | spec |
| `time(hour: Whole, minute: Whole, second: Number)` | `Time` | Second from 0 up to but not including 60 | draft |
| `offset(hours: Number)` | `Offset` | From UTC, between -14 and 14, in whole minutes: `offset(5.5)` | spec |
| `moment(d: Date, t: Time, o: Offset)` | `Moment` | | spec |
| `at_offset(m: Moment, o: Offset)` | `Moment` | The same instant shown in another offset | spec |
| `weekday(d: Date)` | `Weekday` | One of `monday`, `tuesday`, `wednesday`, `thursday`, `friday`, `saturday`, `sunday` | spec |
| `year(d: Date)`, `month(d: Date)`, `day(d: Date)` | `Whole` | Also accept a `Moment` | draft |
| `hour(t: Time)`, `minute(t: Time)` | `Whole` | Also accept a `Moment` | draft |
| `date(m: Moment)`, `time(m: Moment)` | `Date`, `Time` | In the moment's own offset | draft |
| `is_leap_year(year: Whole)` | `Bool` | | draft |
| `days_in_month(year: Whole, month: Whole)` | `Whole` | | draft |
| `years_between(a: Date, b: Date)` | `Whole` | The largest `k` with `a + k years <= b`, clamped to the end of the month as `+` is, so an age is `years_between(born, on)`. When `b` is before `a`, it is `-k` for the largest `k` with `a - k years >= b` | draft |
| `months_between(a: Date, b: Date)` | `Whole` | As `years_between`, in months: `months_between(date(2026, 1, 31), date(2026, 2, 28))` is `1` | draft |
| `hours_minutes(d: Duration)` | `(hours: Whole, minutes: Number)` | The whole hours and the minutes left over, which may have a fraction: `hours_minutes(7 h + 25 min)` is `(hours: 7, minutes: 25)`. A negative duration is an error | draft |
| `today()` | `Date` | The current date, in the offset of the host's clock (below) | spec |
| `now()` | `Moment` | The current moment, in the offset of the host's clock (below) | spec |

Arithmetic on dates and times uses operators:

| Written | Gives |
| --- | --- |
| `date - date` | A duration, printed in `days`: `45 days` |
| `date + duration`, `date - duration` | A date. A duration that is not a whole number of days is `invalid_argument` |
| `date + 3 months`, `date - 1 year` | A date, clamped to the end of the month |
| `moment - moment` | A duration, printed in `s`, correct across offsets |
| `moment + duration` | A moment in the same offset |
| `moment + 3 months`, `moment - 1 year` | A moment. The date is clamped to the end of the month; the time and the offset do not change |
| `time + duration`, `time - duration` | A time. It wraps past midnight: `time(23, 0) + 2 h` is `time(1, 0)` |
| `time - time` | A duration with its sign, printed in `min`: `time(17, 0) - time(14, 30)` is `150 min` |
| `date < date`, `time < time`, `moment < moment` | Comparison in time order, and likewise with the other comparisons |

Date arithmetic whose result leaves the years 1 to 9999, on a date or on the date of a moment, is `invalid_date`.

A gap between two times of day that may pass midnight is `(later - earlier) mod 1 day`: from `time(22, 30)` to `time(1, 15)` it is `165 min`.

A time has no date, so a program that needs to know the day uses a moment. To show a moment in another offset, call `at_offset(m, offset(1))`. `in` converts units and nothing else, so `moment in offset(1)` is the error `not_a_unit`, with the hint `to change the offset write: at_offset(…, offset(…))` ([units.md](units.md) section 8, "Names that are rejected with a hint").

`Weekday` is a built-in type with seven named values. They are reserved in the same way as any declared named value: a program cannot declare another `monday`. They may be used as `when` patterns.

**The current date and time.** The language cannot read a clock itself; the host supplies the current moment, to the whole second and with its offset from UTC. `today()` and `now()` read it once per run: the first call of either reads the host's clock, and every later call in the run gives that same reading, so `today()` is always `date(now())`. A run that calls neither never reads the clock, and nothing is kept for the next run. A value that rests on the clock is `observed`, as if it came from a tool, and the evidence line names `the clock` among the tools ([output.md](output.md) section 4); reading it is not a tool call and does not count against the tool-call budget. When the host supplies no clock, a call of either is the error `no_clock`, reported before the program runs. When the question gives the date or time, the program writes it as a value instead: `date(2026, 12, 13)`.

## 6. Formulas

`expand` and `simplify` work in the core. `solve`, `differentiate`, `factor`, `partial_fractions` and `estimate` require an installed engine.

| Function | Gives | Notes | Source |
| --- | --- | --- | --- |
| `expand(f: Formula)` | `Formula` | Multiplies out brackets | spec |
| `simplify(f: Formula)` | `Formula` | Reduces to the canonical form where one exists; otherwise tidies | spec |
| `sqrt(f: Formula)`, `abs(f: Formula)` | `Formula` | The formula forms of the functions in section 2 | spec |
| `sin(f: Formula)`, `cos(f: Formula)`, `exp(f: Formula)`, `log(f: Formula)` | `Formula` | Stay as written inside a formula. `log` is the natural logarithm | spec |
| `solution(s: Solutions)` | `Number` | The one exact, unconditional solution of a `solve`. Any other result of `solve` is `invalid_argument` | spec |
| `solution(s: Solutions, x: Formula)` | `Number` | The value of the unknown `x` in the one exact, unconditional solution of a `solve`: `solution(fit, a)`. Any other result of `solve`, or an `x` that is not one of its unknowns, is `invalid_argument` | spec |

**Inside `estimate`.** From milestone 2, `sin`, `cos`, `exp`, `log` and `sqrt` can be used inside `estimate`, before formulas exist. There they take a number and give a number, and the unknown is a number: `answer estimate sin(x) = 1 / 2 for x in 0..6`. Turning `sin`, `cos`, `exp` or `log` into a number anywhere else is an error at check time.

`pi` and `exp(1)` remain exact symbolic constants. `e` is available as an ordinary name. See [algebra expressions](language-reference.md) for `factor` and `partial_fractions`.

## 7. Names the library takes

Every function name above is taken as a function name in every program: a `define` or a `tool` cannot use it, so a program can never change what `sum` or `sort` means.

Values are named separately, and the brackets tell the two apart. A program may write `let time = 1.5 h`, `let year = 2026`, `let today = date(2026, 12, 13)` or `let length = 3 m`, and still call `time(14, 30)`. A function name written without brackets is an error.

A `define` body sees its parameters, named values, every tool and every function, the library's and the program's own, including functions defined later. It does not see top-level `let` names. A call to a `define` whose arguments print the same as those of an earlier call returns the remembered result for one step, unless an argument contains a formula (its printed form may lose domain restrictions) or the definition can reach a tool, `today()` or `now()` ([language-design.md](language-design.md), "Interpreter"). The key of a remembered result is the function and the printed form of each argument, the full form that `text` gives, never cut, so `label(1 km)` and `label(1000 m)` are two entries ([implementation-guide.md](implementation-guide.md) section 6.3, "Values").

The seven weekday values are values, so a program cannot declare another value called `monday`.

Built-in type and kind names, such as `Date`, `Weekday`, `Offset`, `Solutions` and `Length`, cannot be declared again: the error is `name_taken`, with the message `… is built in`.

`pi` is a reserved word (section 6) and cannot be declared as a name. `e` is an ordinary name.

Unit spellings are separate and take no names: `min` is both the function and the minute, told apart by position. A spelling directly followed by `(` is always a call, so `5 USD * min(a, b)` multiplies by the result of `min`.

## 8. What is deliberately absent

- Anything random, anything that reads a file or the network. The clock is read only by `today()` and `now()`, from the host (section 5).
- Floating-point functions. Trigonometry and logarithms exist only inside formulas and `estimate`.
- Functions that take functions, such as `map` and `filter`. A list is built with `[expr for x in xs where condition]`, which covers both.
- Statistics beyond `sum`, `min`, `max`, `mean`, `median` and finite `probability`.
- Text formatting with patterns. `text` and `join` are the tools.

## 9. Delivery

| Functions | Arrive in |
| --- | --- |
| Sections 2, 3, 4 | Milestone 1 |
| Section 5 | Milestone 1, with quantities |
| `sin`, `cos`, `exp`, `log` and `sqrt` inside `estimate` | Milestone 2 |
| Section 6, with `solution` and the formula forms of `sqrt`, `abs`, `sin`, `cos`, `exp` and `log` | Algebra |
| The exact values of `pi` and `exp(1)` | Algebra; `pi` is reserved from milestone 1 |

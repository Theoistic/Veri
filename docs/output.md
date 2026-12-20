# Veri output format

*A lightweight language for logic, reasoning and exact computation, designed to be written by language models.*

This document fixes what the interpreter prints: the result of a program, the way each kind of value is written, the evidence line, and every error. The text form is the primary output and is what `Session::run(...).to_text()` and `veri run` produce. The JSON form in section 6 carries the same information for programs to read.

Status: Draft for implementation. The design document shows the format by example only. This document turns those examples into rules and fills the cases they do not cover.

## 1. Shape of a result

A result is a sequence of lines in a fixed order: all check lines in program order, then all prove lines in program order, then the answer, then the evidence. The design document's `following-the-money` program:

```
let paid = 3 * (10 - 1)  -- what the guests are out
let hotel = 30 - 5  -- what the hotel kept
let bellboy = 2
let returned = 3 * 1

check paid = hotel + bellboy  -- where the 27 went
check paid + returned = 30  -- the original 30, fully accounted for
check paid + bellboy = 30  -- the sum the puzzle invites
answer paid - hotel - bellboy  -- money unaccounted for
```

prints:

```
check 1: true    27 = 27
check 2: true    30 = 30
check 3: false   29 = 30
answer: 0
evidence: computed
```

| Line | Appears | Form |
| --- | --- | --- |
| `check N:` | Once per `check` statement, in program order, numbered from 1 | `check N: ` then `true`, `false` or `unknown`, then the detail if there is one (section 3) |
| `prove N:` | Once per `prove` statement, in program order, numbered from 1 | `prove N: ` then `proved`, `refuted` or `unknown`, padded to 9 characters, then the detail (section 3) |
| `answer:` | Once, if the program has an `answer` | `answer: ` then the value (section 2), on one line whatever its length. Only the layouts of `find`, `search` and a system with several solutions use further lines |
| `evidence:` | Once, last | `evidence: ` then the evidence (section 4) |

- A program that fails prints an error (section 5) and nothing else. Checks that ran before the failure are not printed in the text form; they are in the JSON form.
- No line ends in a space. There is no trailing blank line, and lines end with a single line feed on every platform.
- The output is the same on every machine for the same program, the same limits, the same tool results and the same reading of the host's clock.

## 2. How values are written

The rule behind every row: **a value is printed as the Veri text that would produce it.** Output can be pasted back into a program. The exceptions are an estimate, marked with `≈`, and the layouts of section 2, "Results with their own layout".

| Kind | Printed as | Examples |
| --- | --- | --- |
| Whole number | Digits, with a leading `-` if negative. No separators, whatever the size | `2051`, `-7` |
| Fraction | A decimal if it terminates, otherwise numerator `/` denominator in lowest terms, with no spaces | `0.125`, `412.5`, `7/3`, `-1/3` |
| Exact root | `(a + b * sqrt(d)) / c`, below | `sqrt(2)`, `2 * sqrt(2)`, `(1 + sqrt(5)) / 2` |
| Estimate | `≈`, a space, then exactly N digits after the point, below. Only as an answer | `≈ 1.414213`, `≈ 1.500000` |
| Text | In double quotes, with the four escapes `\"`, `\\`, `\n` and `\t` | `"strawberry"`, `"a\tb"` |
| Truth value | | `true`, `false` |
| Named value | Its name | `dog`, `monday` |
| List | Square brackets, comma and space | `[1, 2, 3]`, `[]` |
| Set | `set(` list `)`, items in printing order (below) | `set([1, 2])` |
| Map | Curly brackets, entries in printing order of their keys | `{"bolt": 4, "nut": 10}`, `{}` |
| Record | Round brackets, fields in declared order | `(a: 0, b: 5)` |
| Range | | `1..10`, `10..1` |
| Quantity | Number, space, unit, below. A number that does not end as a decimal gives `(n unit) / d`. A number with an exact constant gives the constant, ` * `, then the quantity | `3.2 km`, `80 km/h`, `41 apples`, `(1 km) / 3`, `pi * 9 m^2` |
| Date | | `date(2027, 1, 25)` |
| Time | Seconds only when not zero | `time(14, 30)`, `time(14, 30, 15)` |
| Offset | Hours from UTC, as a number | `offset(1)`, `offset(5.5)`, `offset(-3)` |
| Moment | | `moment(date(2026, 12, 11), time(14, 30), offset(1))` |
| Formula | Canonical form for polynomials and their fractions, below; otherwise as `simplify` tidies it. Spaced as the formatter spaces it | `-2 * x + 10`, `(c - b) / a` |
| Result of `solve` | The layout of the next subsection | `x = 2 or x = 3` |

- A fraction is never rounded. `1/3` prints as `1/3`, not `0.333`.
- A decimal prints every digit it has, with no trailing zeros and at least one digit before the point: `0.5`, never `.5` or `0.50`. An estimate is the one exception.
- A number that carries a `%` or an `e` in the program prints as a plain number: `15%` prints as `0.15`.
- `/` has one space on each side in a formula and in an exact root: `(c - b) / a`. It has none inside a unit (`km/h`) or inside a printed fraction (`7/3`). The minus sign has no space after it.
- A text value never holds a control character other than a line feed or a tab ([grammar.md](grammar.md) section 2.6, "Text", and the `tool_wrong_result` error), so the four escapes cover every text. A line feed prints as `\n` and a tab as `\t`.
- Values inside a list, record or map follow the same rules. Text inside them is quoted.
- `text(x)` gives the value as an answer would print it, on one line and never cut. For a `Text` argument it returns the text unchanged, without quotes; text inside a collection is quoted.

### Quantities and units

- The number follows the rules for numbers. If it does not end as a decimal, the quantity prints as `(n unit) / d`, with `n` the numerator and `d` the denominator: `1 km / 3` prints `(1 km) / 3`, and `-2 km / 3` prints `(-2 km) / 3`. This is valid Veri and reads back as the same value.
- Each named unit is one atom with an exponent. A compound unit prints its atoms in order of first appearance: those with a positive exponent first, joined by `*`, then each with a negative exponent after a `/`: `kg*m/s^2`. If every exponent is negative, the first is written with its sign: `s^-1`.
- Each atom prints with the spelling the program first used for it, unchanged for singular or plural. Atoms of one kind merge into the one seen first. So `90 min * 80 km/h` prints `120 km`, `2 m * 3 m` prints `6 m^2`, and `120 kilometres / 1.5 hours` prints `80 kilometres/hours`.
- A result with no dimension is a plain number: `10 km / 2 km` prints `5`, and `10 km / 500 m` prints `20`.
- Three results have a unit the program did not spell. `date - date` prints with `days`: `45 days`. `moment - moment` prints in `s`: `3600 s`. `time - time` prints in `min`, with its sign: `-150 min`.
- `sum` of an empty list of quantities gives 0 in the base unit of the kind, written with its symbol from [units.md](units.md) section 2, Kinds: `0 m`.
- A quantity whose number is an exact constant prints the constant, ` * `, then a quantity as above. The number is split into a rational content, which is positive and goes into the quantity, and the constant left, which carries the sign and prints as an exact root or a formula prints, in brackets when it is a sum. The content is the greatest common divisor of the rational coefficients, so a sum whose terms share none keeps 1. The text reads back as the same value.

| Written | Prints |
| --- | --- |
| `pi * r^2` with `r = 3 m` | `pi * 9 m^2` |
| `sqrt(2) * (3 m)` | `sqrt(2) * 3 m` |
| `(1 + sqrt(2)) * (3 m)` | `(1 + sqrt(2)) * 3 m` |
| `2 * pi * (1 m)` | `pi * 2 m` |
| `-pi * (3 m)` | `-pi * 3 m` |
| `pi / 3 * (1 m)` | `pi * (1 m) / 3` |
| `(2 * pi + 4) * (1 m)` | `(pi + 2) * 2 m` |
| `pi * (1 m) + 2 m` | `(pi + 2) * 1 m` |
| `(1 - sqrt(2)) * (6 m)` | `(1 - sqrt(2)) * 6 m` |
| `-(1 + sqrt(2)) * (3 m)` | `(-1 - sqrt(2)) * 3 m` |
| `sqrt(2) / 2 * (1 m)` | `sqrt(2) * 0.5 m` |
| `6 / (pi * 3 s)` | `1 / pi * 2 s^-1` |

- When the units cancel the result is the exact number: `(pi * 9 m^2) / (1 m^2)` prints `9 * pi`. When the constant cancels it is an ordinary quantity: `(pi * 9 m^2) / pi` prints `9 m^2`.

### Formulas and exact roots

A polynomial prints its terms by falling total degree. Within one degree, terms with a positive coefficient come first, then the terms are ordered alphabetically by their symbols. Inside a term the coefficient comes first and the symbols follow in alphabetical order. A coefficient of 1 is not written, and a coefficient of -1 is written as a leading `-`. A fraction coefficient is written by dividing: `x / 3`, `2 * x / 3`. A constant term prints as a number does.

| Written | Prints |
| --- | --- |
| `differentiate x * (10 - x) for x` | `-2 * x + 10` |
| `expand((x + 1)^2)` | `x^2 + 2 * x + 1` |
| `expand(c - b)` | `c - b` |
| `expand(x / 3 - 1)` | `x / 3 - 1` |

A fraction of polynomials is reduced, has whole-number coefficients and a positive leading coefficient below, and prints as `(above) / (below)`. Brackets are left out around a part that is a single term: `(c - b) / a`, `(x + 1) / (x - 1)`. A single term below that is a product keeps its brackets, so that the text reads back as the same value: `c / (a * b)`.

An exact root prints as `(a + b * sqrt(d)) / c`, with whole numbers `a`, `b`, `c` and `d`, `d` free of square factors, `c` positive, and no factor common to `a`, `b` and `c`. Parts equal to 0 or 1 are left out, and so are the brackets when only one term remains or `c` is 1. A negative `b` is written with `-` in place of `+`.

| Value | Prints |
| --- | --- |
| a = 0, b = 1, d = 2, c = 1 | `sqrt(2)` |
| a = 0, b = 2, d = 2, c = 1 | `2 * sqrt(2)` |
| a = 0, b = -1, d = 3, c = 1 | `-sqrt(3)` |
| a = 0, b = 1, d = 2, c = 2 | `sqrt(2) / 2` |
| a = 1, b = 1, d = 5, c = 2 | `(1 + sqrt(5)) / 2` |
| a = 1, b = -1, d = 5, c = 2 | `(1 - sqrt(5)) / 2` |

Mixed roots such as `sqrt(2) + sqrt(3)` can remain exact symbolic formulas.

### Estimates

- `answer estimate sqrt(2)` prints `answer: ≈ 1.414213`. On an equation each root is written `x ≈ …`.
- An estimate always prints exactly N digits after the point, N being the digits asked for (6 by default), with zeros added if needed.
- Digits are truncated towards zero, never rounded, so every printed digit is a digit of the true value: the root of `x^5 - x - 1` near 1.1673039 prints `x ≈ 1.167303`, and `-0.5235987…` prints `-0.523598`. This rule has no exception.
- The engine first tries to evaluate the expression exactly: exact arithmetic, `exp(0)`, `log(1)`, `sin(0)`, `cos(0)` and exact square roots. An exact value is printed with its N digits: `estimate sqrt(9 / 4)` prints `≈ 1.500000`.
- Otherwise the engine computes bounds at increasing working precisions and prints only when both bounds truncate to the same N-digit value; if they never do, the error is `cannot_estimate` (section 5). The precisions and the rule for when bounds agree are in [implementation-guide.md](implementation-guide.md) section 7, "`verilang_core::math`".
- An estimate of a quantity fixes the number the quantity shows, in its unit, then writes the unit: `estimate pi * (3 m)^2 to 2 digits` prints `≈ 28.27 m^2`, and `estimate 3 km / 7 to 4 digits` prints `≈ 0.4285 km`.
- On an equation, a root is reported only where both sides have defined bounds over the whole of the final interval. A change of order across a point where a side is undefined, such as a division by an interval that contains zero, is not a root and is not printed.
- A value that truncates to zero prints without a sign: `≈ 0.000000`.
- An `estimate` form is allowed only directly after `answer`, so an estimate never appears inside a list, a record or a later calculation. Output with `≈` is the one exception to the paste-back rule.

### Order inside sets and maps

Sets and maps print their items in printing order, so output never depends on how they were built. Printing order is the order of `<` and `sort`: numbers by value, quantities of one kind by size (a quantity whose constant is a formula, such as `pi * 1 m`, after the others of its kind, by the printed constant and then by size, as formulas are ordered by their printed text), text in dictionary order ([library.md](library.md) section 4, "Lists, sets and maps"), dates, times and moments in time order, calendar steps by size, and the named values of one type in declaration order. It extends to every other value: `false` before `true`, lists and records item by item, and sets and maps as their sorted items.

Equal values are one item: `1 km = 1000 m` is true, and a set keeps the first of two equal items, with the spelling it had.

### Results with their own layout

These layouts apply when the result is answered directly. `find` gives a list of records, one field per binder, and `search` gives the list of states on the path. Both are ordinary lists: named with `let` and answered later, they print as lists (`[(ana: dog, ben: fish, cy: cat)]`). A `search` that finds no sequence gives `[]`. `solve` gives a value of the type `Solutions`, which prints in the layout below wherever it is answered.

| Result of | Printed as |
| --- | --- |
| `solve`, one unknown | `x = 5`. Several solutions in rising order, joined by ` or `: `x = 2 or x = 3`, `x = (1 - sqrt(5)) / 2 or x = (1 + sqrt(5)) / 2`. No solution: `no solution`. Every value: `every x` |
| `solve` with a condition | The condition after a comma and `if`: `x = (c - b) / a, if a != 0`. Several conditions are joined by ` and `: `x = c / (a * b), if a != 0 and b != 0` |
| `solve` on an inequality | Intervals in rising order, joined by ` or `: `x < 2 or x > 3`, `1 <= x <= 4` |
| `solve` on a system | The unknowns in the order given, joined by `, `: `x = 2, y = 1`. Several solutions: a count line, then one indented line each, in rising order of the first unknown, then of the next |
| `solve` with a family of solutions | The bound unknowns, then `for every` and the free unknowns: `x = -y + 3, for every y`. Two or more free unknowns are joined by ` and `: `for every y and z` |
| `solve` with no exact method | `unknown`, with the evidence `unknown; no exact method applies, try estimate` |
| `estimate` on an equation | As `solve`, with `≈`: `x ≈ 0.523598 or x ≈ 2.617993`. No root found: `no root found in range` |
| `find` | A count line, then one indented line per solution: `ana = dog, ben = fish, cy = cat`. With `lowest` or `highest`, only the solutions with the best value are listed, and the count line counts those |
| `search` | A count line, then the path on one indented line, states joined by ` -> `. The same with `lowest`; only the evidence line differs (section 4) |
| `count`, `all`, `some`, `repeat` | The value: a whole number, a truth value, or whatever `repeat` carried |
| A comparison of formulas that cannot be decided | `unknown`, with the evidence `unknown` |

```
answer: 1 solution
  ana = dog, ben = fish, cy = cat
evidence: exhaustive, 27 cases
```

```
answer: 6 moves
  (a: 0, b: 0) -> (a: 0, b: 5) -> (a: 3, b: 2) -> (a: 0, b: 2) -> (a: 2, b: 0) -> (a: 2, b: 5) -> (a: 3, b: 4)
evidence: exhaustive, no shorter sequence exists
```

```
answer: 2 solutions
  x = -1, y = 1
  x = 1, y = 1
evidence: solved, complete, checked by substitution
```

```
answer: unknown
evidence: unknown; no exact method applies, try estimate
```

- The count line reads `no solutions`, `1 solution` or `N solutions`; for `search`, `no sequence exists`, `0 moves`, `1 move` or `N moves`. A system with no solution prints `no solution`, and a system with one solution prints it on the answer line.
- Solutions of a `find` are listed in a fixed order: the first variable runs slowest, and each variable runs through its domain in the domain's own order. A type used as a domain runs in declaration order.
- **Long results are cut.** A `find` prints its first 10 solutions and then `  ... N more` on its own line. A list, set or map with more than 100 items prints its first 100 and then `, ... N more`, still on one line. The count line always gives the true total, and the JSON form always carries everything.
- A `search` path is never cut.

## 3. Check and prove lines

| The condition is | Detail shown |
| --- | --- |
| A comparison or a chain | Both sides evaluated, with the operator: `27 = 27`, `2 > 0`, `1 < 5 < 10`. A chain stops at its first false link and shows the operands evaluated so far: `3 < 2 < n` shows `3 < 2` |
| `xs contains x` | Both operands evaluated, the collection first: `[2, 3, 5, 7] contains 5`. The collection is cut as in section 2 |
| `all …: …` that fails | The first complete case, every binder with a value, at which the condition is false, where `all` stops: `fails at n = 7`, or `fails at a = 1, b = 2` for several binders |
| `some …: …` that holds | The first complete case at which the condition holds, where `some` stops: `holds at n = 3` |
| `all …: …` that holds, `some …: …` that fails | None |
| Joined with `and`, `or`, `not`, `implies` | None |
| A bare truth value, a name or a call | None |
| Anything that is `unknown` | The reason: `cannot decide whether sin(x)^2 + cos(x)^2 = 1` |

Values in a detail are cut as in section 2. When two sides of a comparison differ but print the same once cut, the detail adds where they first differ: `; first difference at position 250: 7 and 8`, the positions counted from 1 down through the lists, sets, maps and records that hold the difference, then the two differing parts. The JSON form's detail is never cut and has no such note.

An unknown truth value can arise only from comparing formulas. When a detail follows, the truth value is padded with spaces to a width of 8 characters, so that the details line up: `true    `, `false   `, `unknown `. When there is no detail the line ends with the truth value:

```
check 1: true
```

A `check` that is false does not stop the program. Only an error does.

A prove verdict is padded with spaces to a width of 9 characters when a detail follows, and every prove line has one: `proved   `, `refuted  `, `unknown  `. The interpreter tries its methods in a fixed order, given in the design document's section "Proving", and the first that settles the claim gives the line.

| Verdict | Detail |
| --- | --- |
| `proved` | The method that settled the claim: `by checking N cases` (`by checking 1 case`) when every variable has a finite domain, `N` being the case count of [implementation-guide.md](implementation-guide.md) section 6.7, "Search and formulas"; `by polynomial identity`; `by cases of n mod 2`, with the variable and the modulus `L` of its cases filled in (`by cases of n mod 4` when a condition `n mod 2 = 1` meets a claim modulo 4; implementation guide section 6.8, "Prove"), and with several variables `by cases of a mod 2 and b mod 2`, joined as the evidence line joins tools; `by sign of terms`, followed by the starts that are not the default, joined with ` and `, with the variable and the start filled in: `by sign of terms from n = 1` when the claim holds from a later start. Over `Int` the claim is proved in two halves, `n >= 0` with the default start 0 and `n < 0` with the default start -1, so a claim that holds from 1 and from -2 gives `by sign of terms from n = 1 and n = -2`; `by induction on n`, with the variable filled in; `by a sum of squares`; `by coefficients divisible by 41`, with the modulus filled in; `by linear integer constraints`, or `by linear constraints` when a variable is over `Number` |
| `refuted` | A value of the domain at which the whole claim, conditions included, is false, from whichever method found it: the counterexample search, every case, cases of a remainder, or a value that sign of terms or induction checks by computation. `fails at n = 2`, or `fails at a = 1, b = 2` for several variables |
| `unknown` | `no method applies` |

A `prove` that uses up a budget stops the program with that budget's error, such as `out_of_steps`, like any other statement. It is not a verdict.

```
prove all n in Nat: (n * n + n) mod 2 = 0
```

```
prove 1: proved   by cases of n mod 2
evidence: proved
```

The design document's section "Proving" shows one example of each outcome.

## 4. Evidence line

One line. It describes the answer: the weakest kind of evidence among everything evaluated to produce it, including the conditions that selected it. Checks and proves do not change it. The kinds, from strongest to weakest, are `proved`, `computed`, `exhaustive`, `solved, complete`, `solved, partial`, `observed`, `estimated` and `unknown`.

The line is made of these parts, in this order, each left out when it does not apply:

1. The kind and its details, from the table below.
2. Tools: `, from ` and every tool the program called, wherever it was called, in order of first use. Each is written `name (N calls)`, or `name (1 call)`. Two tools are joined by ` and `; three or more by `, ` with a final ` and `. When `today()` or `now()` read the host's clock ([library.md](library.md) section 5), the clock is listed among the tools in the place of its first read, as `the clock` with no count: `observed, from the clock`, `observed, from the clock and price (2 calls)`.

| Kind | Form |
| --- | --- |
| Computed | `computed` |
| Exhaustive | `exhaustive, N cases`, or `exhaustive, 1 case`. For `search`, `exhaustive, no shorter sequence exists`; for a `search` with `lowest`, `exhaustive, no sequence with a lower value exists`; or `exhaustive, N states` (`1 state`) when no sequence exists |
| Solved | `solved, complete, checked by substitution` or `solved, partial, checked by substitution`. Values that core rejected follow in brackets: `(x = 1 rejected)`, or `(x = 1 and x = 4 rejected)`, joined as tools are. Values the method discarded itself are not listed |
| Estimated | `estimated, N digits` (`1 digit`), then for an equation one of `; exactly K real roots exist, found`, `; exactly 1 real root exists, found`, `; no real root exists in range` or `; other roots in range not excluded` |
| Observed | `observed`, followed by its tools: `observed, from price (3 calls) and stock (3 calls)` |
| Proved | `proved` |
| Refuted | `refuted` |
| Unknown | `unknown`. For a `solve` with no exact method, `unknown; no exact method applies, try estimate` |

- `find`, `all`, `some` and `search` report `exhaustive`. `count`, list building and `repeat` report `computed`. `N cases` is the sum over every evaluation of a `find`, `all` or `some` that the result rests on. For each of them the number is the product of the sizes of the domains that do not depend on an earlier binder, the same number the size check uses (section 5, `too_many_cases`). Each evaluation of an enumeration or search counts once, however often its value is used, and a remembered result keeps the evaluations its body made: `c(3) + c(3)`, where `c` holds a `find` over ten cases, reads `exhaustive, 10 cases` ([implementation-guide.md](implementation-guide.md) section 6.6, "Evidence").
- An answer that rests on enumerations and on a search reads `exhaustive, N cases; no shorter sequence exists`, or with `lowest`, `exhaustive, N cases; no sequence with a lower value exists`.
- The expression after `lowest` or `highest` contributes its own evidence like any other expression, so a tool call there makes the answer `observed`.
- When an answer mixes kinds, only the weakest is named, with its own details. Tools are always listed, whatever the kind: a program that calls a tool only in a check and answers `2` prints `computed, from price (1 call)`.
- A program with no `answer` reports the weakest evidence among its checks and proves.
- A refuted prove shows `refuted` on its own prove line. The evidence line then reports the weakest of the other kinds. `evidence: refuted` appears only when a refuted prove is the program's only output.
- For an inequality, `checked by substitution` means that core substituted every endpoint into the matching equation and tested one point inside every interval and every gap. It trusts the method that no endpoint is missing.
- Polynomial equations can report the exact number of distinct roots on the closed interval. If the scan misses roots the suffix is `exactly 1 real root exists, not located` or `exactly K real roots exist, some not located`. With no certified count the report says `other roots in range not excluded`.
- Numbers of cases, states, calls and digits are printed in full, without separators.
- Observed proofs carry the origin of their host data. An early failure without a check or proof has unknown evidence.

## 5. Errors

An error replaces the whole result. It is at most three lines. The program

```
let paid = 3 * 9
answer 30 - paied
```

prints:

```
error at line 2, column 13
  unknown name: paied
  did you mean: paid
```

| Line | Content |
| --- | --- |
| 1 | `error at line L, column C`, counted from 1; the column counts characters as a reader sees them. A tab counts as one column, and a byte-order mark at the very start of the program is skipped and not counted. An error with no place reads `error` alone: `no_output`, `internal`, `out_of_steps`, `out_of_memory` and `out_of_tool_calls`. Every other error, `too_many_cases`, `too_deep_calls` and `number_too_large` included, gives the place of the expression that raised it |
| 2 | Two spaces, then what is wrong, with no full stop |
| 3 | Two spaces, then one suggestion. Left out when there is none |

Only one error is reported. The checker reports the error with the earliest position in the program. An error points at the start of the smallest expression that raised it: for a binary operator, the operator; for a call, the function name; for a statement-level error, the statement keyword.

The message and hint texts below are fixed. `…` marks where something from the program is filled in:

- a type is written as in [grammar.md](grammar.md) section 4.5, "Types";
- a kind of quantity by its kind name: `Length`, `Money in USD`, `Quantity in apples`;
- an expression in its canonical print;
- a token found in the program as written;
- the thing expected, in `expected …, found …`, as a short fixed phrase kept in the diagnostics table ([implementation-guide.md](implementation-guide.md) section 5.3, "Diagnostics"): `a name`, `an expression`, `)` and so on.

The fixed wording is in lower case; what is filled in keeps its own spelling, as in `unknown type: Numbr`.

Some errors are reported before the program runs when their arguments are literals. A literal, for this rule, is a `NUMBER`, a `TEXT`, or `-` followed by a `NUMBER`. Every library error that can be decided from literal arguments alone, `invalid_date` included, is reported before the program runs.

Each kind has a stored test case from the milestone that delivers it, except `internal`. A hint that names a case is given only in that case; otherwise the hint line is left out.

### Reading the program

| Kind | Message | Hint |
| --- | --- | --- |
| `unexpected_character` | `character not allowed here: …` | For a non-ASCII character outside text and comments, `only plain ASCII outside text and comments`; for a control character inside text, `write a line break as \n and a tab as \t`; for one of ≤ ≥ ≠ × ÷ − ² ³ √ π and the curly quotes, `write … instead` with its plain form, as in write <= instead. A printable ASCII character that is no token, such as `@`, `~`, a backtick or a backslash outside text, has no hint |
| `unclosed_text` | `text is not closed` | `add a closing "` |
| `bad_escape` | `unknown escape: \…` | `use \", \\, \n or \t` |
| `bad_number` | `not a number: …` | For a comma written as a thousands separator ([grammar.md](grammar.md) section 2.5), `write … or …; for separate items put a space after the comma`, filled with the number without commas and with underscores |
| `slip` | `… is not part of the language` | The hint from [grammar.md](grammar.md) section 2.8, Slips |
| `expected` | `expected …, found …`. For a unit exponent or the `N` of `to N digits`: `expected a whole number, found …`. After `prove`, where the claim must be an `all` form: `expected all, found …` | After `prove`: `use check for a claim about given values`. For `for` inside the brackets of a call, `put the list in brackets: …`, with the call filled in. For true, false or pi written with capitals, `write …`; for another reserved word written with capitals, `use …`; for a library function written with a capital and directly followed by a bracket, `did you mean: …`. For `of` after a percentage, `write … * …`. For `not` where only a tighter operand may stand, `put brackets around it: (…)`. For `mod` or `div` written as a call, the hint of the table of function names below |
| `unclosed_bracket` | `( opened here is never closed`, and likewise for `[` and `{` | |
| `missing_statement_keyword` | `a statement must start with a keyword` | `did you mean: let …`, `answer …` or `check …`, when one fits and the text suggested parses (let for a name and =, answer for return, print or a value, check for assert); for a line that starts with def, `a function is written: define f(x: Number) gives Number = …`; for a statement keyword written with capitals, `did you mean: …` with it in lower case |
| `side_by_side` | `two values side by side: … …` | `add an operator, or brackets for a call`; before `[`, `write get(…, …); positions count from 1`; before `if` after the domain of a binder of a list, `count` or `find`, `use where`; before a unit spelling after a name or a bracket, `to give a unit to a value write: … * 1 …` |
| `chain_not_allowed` | `… cannot be chained`, with `!=` or `contains` filled in | `join two comparisons with and` |
| `too_deep` | `nested deeper than 200 levels`, counting every level of the expression tree ([grammar.md](grammar.md) section 4.1, "Operators") | |
| `not_a_unit` | `in must be followed by a unit, found …` | The first that applies: after `solve … for x`, `solve takes no range; use find for whole numbers or estimate for a numerical root`; before `offset(`, `to change the offset write: at_offset(…, offset(…))`; before a name, a number, a text or a bracket, `to test membership write: … contains …`; after a bare number, `for inches write: … inch` |
| `unknown_unit` | `unknown unit: …` | The first that applies: the hint of [units.md](units.md) section 8, Names that are rejected with a hint; `did you mean: …` for a known spelling that differs only in case, or, when the spelling written has at least three characters, is within edit distance 1 of it, or 2 when it has at least six; otherwise `to multiply write: … * …` ([grammar.md](grammar.md) section 4.3) |
| `reserved_name` | `… is a reserved word` | `choose another name` |
| `bad_name` | `names are lower case with underscores: …` | `did you mean: …` |

- A `NAME` or `TYPE_NAME` directly after a number is always read as a unit, so an unknown spelling there is `unknown_unit`: `3 Km` gives `did you mean: km`, and `3 x` gives `to multiply write: 3 * x`.
- After `in`, a spelling that is not a known unit is `unknown_unit` only when it is listed in units.md section 8 or differs from a known spelling only in case (`d in Km` gives `did you mean: km`), and `not_a_unit` otherwise; edit distance is not used after `in` ([grammar.md](grammar.md) section 4.3). `x in xs` gives `not_a_unit` with `to test membership write: xs contains x`, and so does `1 in [1, 2]`, with `to test membership write: [1, 2] contains 1`; `5 in` at the end of a statement gives `for inches write: 5 inch`. `m in offset(1)` is also `not_a_unit`, with `to change the offset write: at_offset(m, offset(1))`.
- `reserved_name` is reported where a name is expected and a reserved word is found: `let pi = 3`.
- The slips of [grammar.md](grammar.md) section 2.8, Slips, include `x is in xs` (`write: xs contains x`); `$`, `€`, `£` and `°` with the hints of units.md section 8; `%` except directly after the digits of a number and not directly followed by a digit, a letter or `(`, between two operands (`use mod`) and elsewhere with a hint for a percentage; the forms of other languages `//`, `#`, `...` and `elif`; and `;` anywhere outside text and comments. These characters are slips, not `unexpected_character`.

### Checking the program

| Kind | Message | Hint |
| --- | --- | --- |
| `unknown_name` | `unknown name: …` | `did you mean: …` |
| `unknown_function` | `unknown function: …` | For a name in the table of function names below, its hint; otherwise `did you mean: …`, for a function within edit distance 1, or 2 when the name written has at least six characters |
| `unknown_type` | `unknown type: …` | `did you mean: …` |
| `unknown_field` | `… has no field …` | `did you mean: …`; for the result of `solve`, `write solution(…, …)` |
| `name_taken` | `… is already defined at line L`, `… is a library function`, or `… is built in` | `choose another name` |
| `function_as_value` | `… is a function` | `call it with brackets: …(…)` |
| `unit_or_name` | `… is both a unit and a name here` | After a division, `add brackets: (…) / …`, and after a multiplication, `add brackets: (…) * …`, filled from the program: `add brackets: (10 km) / h`. Directly after a number, `to multiply write: … * …` |
| `wrong_type` | `expected …, found …` | When text is joined to a value that is not text: `write text(…)`, filled from the program: `write text(5)`; for a text given to tally, sort, unique or distinct, `for the characters write: [c for c in …]`; for the result of `solve` given to `get`, `write solution(…, …)` |
| `wrong_argument_count` | `… takes N arguments, found M`, `… takes N or M arguments, found K`, or `… takes at least N arguments, found K`. `1 argument` is singular | |
| `kind_mismatch` | `cannot combine … and …` | When temperatures are involved: `use delta_degC for a change in temperature` |
| `cannot_convert` | `cannot convert … to …` | For a calendar step: `subtract two dates to count days` |
| `not_a_number_here` | `… has no exact value` | `use: estimate …` |
| `infinite_domain` | `… has infinitely many values` | `use a range such as 1..100, or prove for every value` |
| `tool_mismatch` | `tool … is not provided by the host`, or `tool … is declared by the host as: …` | |
| `estimate_not_a_value` | `an estimate cannot be used in a calculation` | `write: answer estimate …` |
| `answer_count` | `a program has at most one answer` | |
| `no_output` | `nothing to report` | `add an answer, check or prove` |
| `not_comparable` | `values of type … cannot be compared` | |
| `math_not_installed` | `… needs the mathematics library` | |
| `no_clock` | `… needs a clock, and the host gives none` | `write the date or time from the question into the program` |

- `wrong_argument_count` examples: `gcd takes 2 arguments, found 1`; `round takes 1 or 2 arguments, found 3`; `max takes at least 1 argument, found 0`.
- `unknown_name` is also the error for `when x is …` where `x` is not a parameter of the function.
- `unknown_field` is for a field that a record does not have, after `.` ([grammar.md](grammar.md) section 4.2, "Primary expressions").
- `name_taken` with `… is built in` covers the built-in type and kind names, such as `Number` and `Length`. `name_taken` is also the error for the same field name twice in a record or a record type.
- `unknown_type` is for every type name that is neither built in nor declared by a `type` statement, including a single capital letter such as `A`.
- `not_a_number_here` is for a function that never has an exact value as a number, such as `sin(1)` outside `estimate`. A root or power that happens to have no exact value is `no_exact_root`, when the program runs.
- `infinite_domain` is for `Nat`, `Int`, `Number` or `Text` as the domain of `find`, `count`, `all`, `some`, list building or `repeat … for`: `Nat has infinitely many values`. `prove all n in Nat: …` is not affected.
- `tool_mismatch` is for a `tool` statement in the program that does not match a tool the host declared, in name, parameter types and result type.
- `kind_mismatch` is reported when the program runs if a unit's exponent is not a literal.
- `no_clock` is for a call of `today()` or `now()` when the host supplies no clock: `today needs a clock, and the host gives none`.
- A function name of another language is answered before any near spelling, with the hint of this table. A `…` is filled from the call: `range(1, 10)` gives `write 1..9; a range includes both ends`.

| Written | Hint |
| --- | --- |
| `len`, `size` | `did you mean: length` |
| `str`, `string` | `did you mean: text` |
| `int`, `float`, `num` | `did you mean: number` |
| `ceil` | `did you mean: ceiling` |
| `avg`, `average` | `did you mean: mean` |
| `index`, `index_of`, `find_index` | `did you mean: position` |
| `pow` | `write a ^ b` |
| `mod` | `mod is an operator: a mod b` |
| `div` | `div is an operator: a div b` |
| `append`, `concat` | `join two lists with +` |
| `map`, `filter` | `write [expr for x in xs where condition]` |
| `print`, `return` | `use answer` |
| `substring`, `slice` | `write [get(xs, i) for i in a..b]` |
| `range` | `write …; a range includes both ends` |

### Running the program

| Kind | Message | Hint |
| --- | --- | --- |
| `division_by_zero` | `division by zero` | |
| `not_a_whole_number` | `… needs a whole number, found …` | |
| `out_of_range` | `position … is outside 1..N` | |
| `missing_key` | `key not found: …` | `test with: … contains …` |
| `empty_collection` | `… of an empty list` | |
| `invalid_argument` | `… needs …, found …` | |
| `invalid_date` | `no such date: …` | |
| `no_exact_root` | `… has no exact value`; for a constant where a quantity's number must be a fraction, `the number of a quantity must be an exact fraction, found …`; for a square root whose number is too large to factor, `cannot find the exact form of …: the number is too large to factor` | `use: estimate …`. For the square root of a negative number: `a negative number has no real square root`. For a constant where a fraction is needed: `round it first: round(…)` |
| `no_match` | `no when clause matches …` | `add an otherwise clause` |
| `cannot_decide` | `cannot decide whether …` | `give the symbols values with: with`; none when two values with no symbol left cannot be told apart |
| `symbols_left` | `… still contains the symbol …` | `give it a value with: with … = …` |
| `too_many_cases` | `N cases is more than the budget of M steps` | `narrow the ranges or add a condition` |
| `cannot_estimate` | `cannot fix … digits of …`; for bounds that straddle one digit boundary, `cannot fix … digits of …, which is too close to …` | `ask for fewer digits`. When fewer digits meet the same boundary: `write it in exact form, or use round(…, N)` |
| `out_of_steps` | `step budget used up after N steps`, then where: ` in repeat, round K`, ` in search, N states seen`, or ` in find, N cases tried` and likewise for `count`, `all`, `some` and `prove` (` in prove, N cases tried`) | |
| `out_of_memory` | `memory budget of N bytes used up` | |
| `too_deep_calls` | `calls nested deeper than N` when the calls pass the depth limit; `calls nested deeper than the stack allows` when the run's native stack runs out first | |
| `number_too_large` | `result would have more than N digits` | |
| `tool_failed` | `tool … failed: …` | |
| `tool_wrong_result` | `tool … returned …, expected …`; for text with a control character other than a line feed or a tab, `tool … returned text with a control character` | |
| `out_of_tool_calls` | `tool call budget of N used up` | |
| `internal` | `internal error` | `please report this program` |

- `invalid_argument` covers every library argument outside its stated range: `factors needs a whole number of at least 1, found 0`, `time needs an hour from 0 to 23, found 25`, `solution needs one exact, unconditional solution, found 2`. It also covers `to N digits` outside 1 to 1000 (`digits needs a whole number from 1 to 1000, found 0`), a unit factor that is not positive (`a unit factor needs a positive number, found 0`) and a unit exponent of zero (`a unit exponent needs a number other than 0, found 0`), and a `search` whose `lowest` value goes down from a state to one of its next states (`lowest needs a value that never goes down along a move, found … after …`). It is also the error for the same key twice in a map written with `{…}` (`a map needs different keys, found … twice`), for the same `when` pattern twice (`n needs different when patterns, found 0 twice`), for `date + duration` where the duration is not a whole number of days, for `number` given a text that is not a number, as in `number("abc")`, and for a negative value passed or returned where a `Nat` is expected (`… needs a whole number of at least 0, found …`).
- `not_a_whole_number` is for a value that is not whole where a whole number is expected, a `Nat` or an `Int` included.
- `invalid_date` is for dates that do not exist, and for date arithmetic that leaves the years 1 to 9999.
- `no_exact_root` fills in the expression as written: `2^(1 / 5) has no exact value`, with the hint `use: estimate 2^(1 / 5)`. It is also the error for `sqrt` of a negative number at every stage, and for numeric operations requiring a value outside the supported exact forms. A quantity may carry an exact constant (section 2), except where only a fraction can be used: in a scale with an offset (`degC`, `degF`), as a duration added to a date, a time or a moment, in `hours_minutes(d)`, and as a tool's argument. There it is `the number of a quantity must be an exact fraction, found pi * 1 day`, filled with the operand as written, with the hint `round it first: round(pi * 1 day)`. `sort`, `min`, `max` and `median` of a quantity whose constant has no exact order, such as `pi * 1 m`, are `pi * 1 m has no exact value`, as for the same constants without a unit; so is such a value after `search … lowest`, where a formula without a unit is `not_comparable`, as in `sort`. So is an order comparison of two constants that the engine's bounds cannot separate: `sqrt(pi^2) < pi` is `sqrt(pi^2) has no exact value`.
- `cannot_decide` is for an unknown truth value where a condition must be decided: `if`, `where`, `until`, a search goal, `all`, `some`, `count`, `find`, list building and `let`. `check` records `unknown`, and `answer` prints `unknown`, instead. It is also the error of any other result that depends on whether two values are the same when that cannot be decided ([library.md](library.md) section 4, "Formulas with no canonical form"): `unique([pi, sqrt(pi^2)])` is `cannot decide whether pi = sqrt(pi^2)`, filled with the two values, with the hint only when one of them still has a symbol.
- `symbols_left` is for a formula used where a number is needed while it still has symbols, and for `<` and the other order comparisons on such a formula: `slope still contains the symbol x`.
- `too_many_cases` is reported before an enumeration starts, and only when its condition gives nothing to cut with, which is always so for `all`. The size check multiplies the sizes of all the form's domains that do not depend on an earlier binder, and refuses when that number is greater than the steps that remain. `N` is that number and `M` the steps that remain. Every other enumeration runs within the budget and ends with `out_of_steps` if it runs out ([implementation-guide.md](implementation-guide.md) section 6.5, "Budgets"). `permutations`, `combinations` and `subsets` whose result would be too large are also `too_many_cases`, with `N` the number of items the result would have.
- `out_of_steps` always says how far the program got. `N` is the step budget. When the budget runs out inside a `repeat`, `search` or enumeration, the innermost one is named, with singular counts for one (`1 state seen`, `1 case tried`): `step budget used up after 1000000 steps in find, 52000 cases tried`. `out_of_memory` and `out_of_tool_calls` state the budget and need no more.
- `number_too_large`: the digits of a number are the decimal digits of its numerator, plus those of its denominator when that is not 1. Every number result is checked against the limit after it is computed. One check happens beforehand: a power `a^n` is refused before it is computed when its result must be too long, so `2^2^40` is refused at once; [implementation-guide.md](implementation-guide.md) section 4, "`verilang-core::num`", gives the rule. `N` is `Limits::number_digits`, 100 000 by default.
- `cannot_estimate` fills in the digits asked for and the expression as written (section 2, "Estimates"). Bounds narrower than one unit of the last digit that still disagree straddle a boundary, such as `1` for `sin(1)^2 + cos(1)^2`; the message names it, and when it has at most one decimal no number of digits can be fixed: `cannot fix 6 digits of sin(1)^2 + cos(1)^2, which is too close to 1`, with the hint `write it in exact form, or use round(sin(1)^2 + cos(1)^2, 6)`.

An internal error means a bug in the interpreter. It is the only message a correct interpreter never prints.

## 6. JSON form

`veri run --json` and `RunResult::to_json()` give one JSON object. The answer appears twice: as the text of section 2, uncut, and as a typed structure.

The JSON form is written on one line, with `": "` after a key and `", "` between items. Non-ASCII characters are written as they are, and the only escapes are `\"`, `\\`, `\n`, `\t` and `\u00XX` for other control characters. The examples in this section are laid out over several lines for reading.

```json
{
  "ok": true,
  "answer": { "text": "0", "value": { "type": "number", "num": "0", "den": "1" } },
  "checks": [
    { "n": 1, "result": "true", "detail": "27 = 27", "line": 6 },
    { "n": 2, "result": "true", "detail": "30 = 30", "line": 7 },
    { "n": 3, "result": "false", "detail": "29 = 30", "line": 8 }
  ],
  "proves": [],
  "evidence": { "kind": "computed", "text": "computed", "tools": [] },
  "tool_log": [],
  "clock": null,
  "steps_used": 14,
  "error": null
}
```

This is the `following-the-money` program of section 1. The value of `steps_used` is illustrative; the real count follows from the cost table of the implementation guide.

- Numbers are written as text, numerator and denominator, because JSON numbers cannot hold them exactly. A field that can grow without bound is a string of digits; a field with a small fixed range, such as a month, a line or a count of calls, is a JSON number.
- Nothing is cut in the JSON form: every solution and every item is present, and `text` holds the whole answer as printed after `answer: `, with its further lines joined by line feeds.
- `answer` is `null` when the program has no `answer`.
- `clock` is the moment the run read from the host's clock, as a typed moment; it is `null` when the run read no clock ([library.md](library.md) section 5).
- On failure, `ok` is false and `error` holds the error record. `checks` holds those that ran before the failure.
- Keys are always written in the order shown, so the output can be compared as text.

### Typed values

Every typed value is an object whose first key is `type`. A value inside another is written in the same typed form.

| Kind | Structure |
| --- | --- |
| Number | `{ "type": "number", "num": "-7", "den": "3" }`. Lowest terms; `den` is positive, and `"1"` for a whole number |
| Exact root | `{ "type": "exact", "a": "1", "b": "1", "d": "5", "c": "2" }`, the parts of `(a + b * sqrt(d)) / c` |
| Estimate | `{ "type": "estimate", "digits": 6, "printed": "1.414213", "lower": …, "upper": … }`, the bounds as numbers: the printed value and the printed value plus one unit in the last digit, or for a negative value minus one unit, the lower of the two being `lower`; for a printed `0.000000` they are minus and plus one unit in the last digit. An estimate of a quantity adds `"unit": "m^2"` last |
| Formula | `{ "type": "formula", "printed": "-2 * x + 10" }` |
| Text | `{ "type": "text", "value": "a\tb" }`, a JSON string |
| Truth value | `{ "type": "bool", "value": true }` |
| Unknown | `{ "type": "unknown" }`, for an unknown truth value and for a `solve` with no exact method |
| Named value | `{ "type": "named", "of": "Pet", "name": "dog" }` |
| List | `{ "type": "list", "items": [ … ] }` |
| Set | `{ "type": "set", "items": [ … ] }`, in printing order |
| Map | `{ "type": "map", "entries": [ { "key": …, "value": … } ] }`, in printing order of the keys |
| Record | `{ "type": "record", "fields": [ { "name": "a", "value": … } ] }`, in declared order |
| Range | `{ "type": "range", "from": "1", "to": "10" }` |
| Quantity | `{ "type": "quantity", "amount": …, "unit": "km/h" }`, the amount as a number and the unit as printed. Calendar steps and temperatures are quantities. A quantity with an exact constant adds `"factor": …` last, the constant as an exact root or a formula is written; the amount is then its rational part: `pi * 9 m^2` has the amount 9 and the factor `{ "type": "formula", "printed": "pi" }` |
| Date | `{ "type": "date", "year": 2027, "month": 1, "day": 25 }` |
| Time | `{ "type": "time", "hour": 14, "minute": 30, "second": { "type": "number", "num": "15", "den": "1" } }`. The second is a typed number, since it may be a fraction |
| Offset | `{ "type": "offset", "minutes": 60 }`, minutes from UTC |
| Moment | `{ "type": "moment", "date": …, "time": …, "offset": … }` |
| Solutions | `{ "type": "solutions", "unknowns": ["x"], "items": [ … ] }`, one item per solution in printed order, and none for `no solution` or `no root found in range` |

A solutions item is `{ "printed": "x = (c - b) / a, if a != 0", "values": [ { "name": "x", "value": … } ], "free": [], "conditions": ["a != 0"] }`. `values` holds the bound unknowns in the order given, `free` the unknowns of a family, and `conditions` the printed conditions. An interval of an inequality has empty `values`; `printed` carries it. `every x` is one item with `free` set to `["x"]`. An estimate on an equation gives items whose values are estimates.

### Records

| Record | Structure |
| --- | --- |
| Check | `{ "n": 1, "result": "true", "detail": "27 = 27", "line": 6 }`. `result` is `"true"`, `"false"` or `"unknown"`; `detail` is `null` when the line shows none |
| Prove | `{ "n": 1, "result": "proved", "method": "induction", "detail": "by induction on n", "line": 3 }`. `result` is `"proved"`, `"refuted"` or `"unknown"`. `method` names the method that proved the claim: `"cases"` (every case), `"identity"` (polynomial identity), `"remainder"` (cases of a remainder), `"signs"` (sign of terms), `"squares"` (sum of squares), `"induction"` or `"linear"` (linear constraints), and `"remainder"` also for `by coefficients divisible by k`; it is `null` for `refuted` and `unknown`. `detail` is the detail of the prove line |
| Evidence | `{ "kind": "observed", "text": "observed, from price (3 calls) and stock (3 calls)", "tools": [ { "name": "price", "calls": 3 }, { "name": "stock", "calls": 3 } ] }`. `kind` is one of `computed`, `exhaustive`, `solved`, `estimated`, `observed`, `proved`, `refuted` and `unknown`; `text` is the evidence line after `evidence: `; `tools` is in order of first use and lists tools only, so the clock appears in `text` alone |
| Tool-log entry | `{ "n": 1, "tool": "price", "arguments": [ { "type": "text", "value": "bolt" } ], "result": { "type": "number", "num": "5", "den": "2" } }`, numbered from 1 in call order. `result` is `null` for a call that failed |
| Error | `{ "kind": "unknown_name", "line": 2, "column": 13, "message": "unknown name: paied", "hint": "did you mean: paid" }`. `line` and `column` are `null` for an error with no place, and `hint` is `null` when there is none |

The [version 1 schema](result.schema.json) covers `run --json`. Discover the version through `veri capabilities`. Solved evidence adds `complete`, `verified` and `rejected`. Estimated evidence includes `digits` and can include a decimal string `root_count` and boolean `all_roots_found`. Proof records depending on a host observation carry `observed: true`. A failed program can retain completed statements. An early error without evidence has kind `unknown`.

The tool log lists every call in call order. The text form does not print it.

## 7. Command-line behaviour

`verilang-cli` builds one binary, `veri`. `veri` installs the mathematics library unless a setup file says `without math`.

| Command | Does |
| --- | --- |
| `veri --help` and `veri --version` | Show usage or the build version |
| `veri capabilities` | Emit JSON with commands, keywords, function signatures and schema version |
| `veri batch` | Read one JSON-encoded program string per line. Flush one run report or transport error per line; a line that is not a JSON string, not UTF-8 or empty gets `invalid_request` and the stream goes on. It takes `--setup`, the limit flags and the clock flags as `veri run` does, for every request |
| `veri check --json -` | Check stdin and emit `ok` and `error`. A file path works in place of `-` |
| `veri run --json -` | Run a complete stdin program and emit a version 1 report |
| `veri run <file>` | Runs the program and prints its result. `--json` prints the JSON form. `--setup <file>` loads a setup file, below. The limit flags are under Limits, and the clock flags under Clock, below |
| `veri check <file>` | Parses and checks the program without running it, and prints `ok` or the one error. It takes `--setup` and the clock flags as `veri run` does |
| `veri format <file>` | Rewrites the file in place in the canonical layout |
| `veri format -` | Reads a program from standard input and writes it in the canonical layout to standard output |
| `veri format --check <file>` | Writes nothing; exits with 1 if the file is not in the canonical layout |
| `veri grammar` | Prints the core grammar as GBNF; `--ebnf` prints W3C EBNF, `--textmate` the TextMate grammar and `--model` the GBNF profile for generation, in canonical layout |
| `veri` | The interactive prompt: keeps the text entered so far and runs it again with each new line (milestone 3). It takes the clock flags: `veri --offset 1` |

| Situation | Standard output | Exit code |
| --- | --- | --- |
| The program ran | The result | 0 |
| The program has an error | The error | 1 |
| `veri check` found no error | `ok` | 0 |
| `veri format` on a program with a parse error | The error; the file is left unchanged | 1 |
| `veri format --check` on a file that is not canonical | Nothing | 1 |
| The command was used wrongly, or a file cannot be read | Nothing; a message on standard error | 2 |

A `check` that is false is not an error and exits with 0.

### Limits

`veri run` and the corpus runner use the same default limits. A flag changes one for a single run.

| Limit | Default | Flag |
| --- | --- | --- |
| Steps | 1 000 000 | `--steps N` |
| Memory | 64 MiB | `--memory N`, in MiB |
| Tool calls | 32 | `--tool-calls N` |
| Call depth | 10 000 | `--depth N` |
| Digits of a number | 100 000 | `--digits N` |

The native stack of a run counts against its memory limit: a run may use as much stack as the memory limit, at least 64 MiB and at most 1 008 MiB, and one that needs more stops with `too_deep_calls` (`calls nested deeper than the stack allows`). Raising `--memory` raises it.

### Clock

The language cannot read a clock itself. `veri` supplies the current moment that `today()` and `now()` read ([library.md](library.md) section 5): by default the system clock, shown at offset 0, which is UTC. The machine's time zone is never used.

| Flag | Clock |
| --- | --- |
| `--offset <hours>` | The system clock, shown at this offset from UTC: a decimal number of hours in the range of `offset(…)`, such as `--offset 1`, `--offset 5.5`, `--offset -3` |
| `--now <moment>` | Fixed to a moment, written on one line as a Veri expression from literals and library functions, to the whole second: `--now "moment(date(2026, 12, 13), time(14, 30), offset(1))"` |
| `--no-clock` | None: `today()` and `now()` are the error `no_clock`, as when a host supplies no clock |

- Two of the three flags together are a command used wrongly, and so is a `--now` that does not give a moment.
- A setup file's `now` line fixes the clock as `--now` does; any of the flags replaces it, as a limit flag replaces a limit line.
- The corpus runner never reads the system clock: a case has a clock only when its setup file has a `now` line, and otherwise `today()` is the error `no_clock`.

### Setup files

A setup file sets limits, says whether the mathematics library is installed, declares tools with canned results, and may fix the clock. `veri run --setup <file>` loads one, and a corpus case may have one beside its program as `name.setup`. Limit lines and `without math` work from milestone 1; tool declarations and their canned results from milestone 3.

The setup of the design document's `chain-of-tool-calls` example:

```
tool price(item: Text) gives Number
  "bolt" -> 2.5
  "nut" -> 0.25
  "washer" -> 0.5
tool stock(item: Text) gives Number
  "bolt" -> 100
  "nut" -> 450
  "washer" -> 100
```

- A limit line is the name of a flag without its dashes, then a whole number in the unit of the flag: `steps 5000`, `memory 8`.
- `without math` leaves the mathematics library out for one run.
- `now` and a moment, as `--now` takes it, fixes the clock: `now moment(date(2026, 12, 13), time(14, 30), offset(1))`. A file has at most one such line.
- A tool is declared with a line `tool` and a signature, as in a `tool` statement. Each indented line below it gives the arguments of one call, separated by `, `, then ` -> ` and the result, all written as Veri values.
- A call whose arguments have no line is the error `tool_failed`, with the message `tool … failed: no result given for …`.

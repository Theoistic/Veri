# Veri 0.3.0 release notes

December 19, 2026

Programs that ran correctly under 0.2.0 print the same under 0.3.0, with the exceptions listed under Migration.

## Highlights

- **Quantities with exact constants.** A quantity may carry an exact constant: with `r = 3 m`, `pi * r^2` is `pi * 9 m^2`, and `sqrt(2 m^2)` is `sqrt(2) * 1 m`. Such quantities add, multiply, convert, compare, round and sum like other quantities. `estimate` takes quantities and prints the unit: `estimate pi * (3 m)^2 to 2 digits` is `≈ 28.27 m^2`. See [units](units.md).
- **Search.** `find`, `count` and `some` narrow with comparisons of sums of products such as `x * y = 36` or `x * x + y^2 <= 625`, so `find x, y in 1..1000000 where x * y = 36 and x <= y` answers at once. A `find … lowest` or `highest` over such an expression skips branches that cannot beat the best solution found so far. `where` is optional in `find` and `count`.
- **Deeper programs.** A `define` may recurse 10,000 calls deep by default, up from 500. A long chain of `+`, `-`, `*`, `/`, `div`, `mod`, `and` or `or`, such as a sum of 250 terms, no longer fails with `nested deeper than 200 levels`.
- **Large values.** A definition called again and again with the same large list, record or number no longer walks it on every call. A value that has passed its type check, or whose key has been built, is remembered while it lives.
- **Algebra.** `factor` and `partial_fractions` split off a linear factor for each rational root of a polynomial in one symbol that they find within the step limit, so `factor(expand((x - 1001) * (x - 1003) * (x - 1007)))` gives `(x - 1001) * (x - 1003) * (x - 1007)`. `solve` finds rational roots directly and handles inequalities with absolute values, denominators and higher degrees, and systems by substitution.
- **One value, one item.** Sets, map keys, `unique`, `tally`, `distinct`, `contains`, `position` and `=` on lists and records now agree with `=` on formulas that have no canonical form: `distinct(pi, sqrt(pi^2))` is `unknown`, where 0.2.0 said `true`, and `unique([sqrt(pi)^2, pi])` keeps one item. `=` itself proves more pairs different, so `2^(1/3) = 7` and `sin(x) = cos(x)` are `false`.
- **Proof.** `prove` adds sums of squares, wider linear and remainder shapes, one bound before `implies`, and counterexamples at the claim's own numbers.

## Changes

**Now errors, where 0.2.0 gave a wrong result.** A thousands separator such as `[1,500]`; a number followed by a unit spelling that is also a name in scope (`2 h` after `let h = 5`); `--` between two operands (`5--3`); the square root of a negative number reached through `with`; `abs` and unary minus on `degC` and `degF`; a `repeat` or `search` whose state changes type; a `true` from `is_prime` above 3317044064679887385961981. `simplify` and `expand` now keep excluded values. Two forms of one value that `=` cannot decide, such as `pi` and `sqrt(pi^2)` or `sin(x)^2 + cos(x)^2` and `1`, were counted as two different items by sets, map keys, `unique`, `tally`, `distinct`, `position`, `union`, `intersection`, `difference`, the graph functions and `=` on lists, records, sets and maps; now a truth value is `unknown` and any other result is `cannot_decide`, naming the two values ([library](library.md), "Formulas with no canonical form"). Two forms that `=` does decide are one item, so `distinct(pi - pi, 0)` is `false` and `[pi - pi] = [0]` is `true`, where 0.2.0 said the opposite. `sort` and `median` ordered a mixed radical such as `sqrt(2) + sqrt(3)` by its text, not its value; they now refuse it with `no_exact_root`, as `min` and `max` did.

**Limits.** The default call depth is 10,000. When the native stack runs out before the depth limit, the error says `calls nested deeper than the stack allows`; the command line ties the native stack to `--memory`. Memory is released at the end of each round of a loop, and now also in the fewest-values-first walk of a search. Keys of remembered results and of `search` states are structural and their work is counted. A proof or solving method that runs out of its share gives no verdict, and the program continues.

**Costs.** `get`, `first`, `last` and `length` cost one step. `contains` on a set or map costs a tree search. `sum`, `min` and `max` of a range are closed forms. Multiplication is charged by both operand sizes. `prime_factors` and `factors` charge the divisions they make. `(a ^ b) mod m` uses modular exponentiation. Step counts of existing programs fall or stay the same, apart from a single step more in a few programs, with four exceptions: a loop that keeps a large value; a search whose condition compares products or that has a `lowest` or `highest` bound, where each narrowing is charged and a search it does not help can cost a little more than before; and a `factor` that leaves a factor of degree two or more, which spends up to half of the steps left on the search for rational roots; and a comparison of two formulas with no canonical form, where the attempts to tell them apart are charged, up to 4,000 steps for a pair: `pi = sqrt(pi^2)` costs 644 steps, up from 72, and a collection pays what `=` costs for each pair of such items it has to decide.

**Added.** `+` on two texts and on two lists. Order on lists, records and truth values. `mean`, `median`, `position`, `text(x, places)`, `hours_minutes`, `years_between`, `months_between`, `solution(s, x)`. `round`, `floor` and `ceiling` on quantities and on exact constants such as `pi`; `sqrt` of a quantity. Units for energy, power, pressure, data and data rates, and `kph`. `search … lowest` orders costs with exact roots such as `sqrt(2) * 1 m`, and refuses a cost with no exact order, such as `pi * 1 m`, with the error `sort` gives. `veri grammar --model`, `veri batch` flags and `--no-clock`. Hints name the right form for common slips from other languages.

## Migration

- The new function names and `kph` cannot be declared by a program; nor can the kinds `Energy`, `Power`, `Pressure`, `Data` and `DataRate`.
- Programs that ran correctly under 0.2.0 print the same, with five exceptions: a `solve` answer that was partial may list more solutions; `factor` and `partial_fractions` split a polynomial that 0.2.0 returned whole although it has a rational root; a false check on two long lists adds where they first differ; JSON check details are no longer cut; and `=` or `!=` on two constants or two formulas that 0.2.0 left `unknown` is now decided in more cases: equal when their difference works out to exactly zero (`log(exp(2)) = 2`, `cos(pi / 4) = sqrt(2) / 2`), different by guaranteed bounds for constants (`exp(1) = 3`) and by their values at a fixed point for formulas with symbols (`sin(x) = cos(x)`). A pair that is equal but not provably so, such as `sin(x)^2 + cos(x)^2 = 1`, stays `unknown`.
- Some programs that ended in an error now give an answer: a quantity times a constant, `estimate` of a quantity, recursion between 500 and 10,000 calls deep, a chain of more than 200 operators, searches that ran out of steps or cases before narrowing, and a condition on two formulas that `=` now decides (`if sin(x) = cos(x) then … else …`).
- In JSON, a quantity may have a last field `factor`: its number is the factor times `amount`. An estimate of a quantity has a last field `unit`. Both appear only for the new values. `too_deep_calls` has a second message.
- `Limits::DEFAULT.depth` is 10,000. The stack guard keeps a host on a small native stack from overflowing; a host whose stack the guard cannot measure, such as WebAssembly in a browser, sets its own depth. The browser host uses 500.
- Rust enums gained variants: `Value::Scaled`, `Estimated::Quantity`, `ExprKind::Flat`, `CheckedKind::Flat`, `BudgetError::Stack`, and `Method::Divisible`, `Squares` and `LinearNumbers`. `CheckRecord` has `full_detail`.
- Rebuild the browser interpreter, manual and puzzle catalog together using the [local build instructions](embedding.md#local-browser-build).

## Validation and limits

See [measurements](evaluation.md), [limits](limitations.md) and the [release checklist](roadmap.md). Local Windows verification does not cover the hosted operating-system matrix. See the [release workflow](https://github.com/Theoistic/Veri/actions/workflows/release.yml) for platform builds and publication status.

## 0.2.0

December 14, 2026

### Highlights

- [Reasoning puzzles](puzzles.md) include 33 executable examples with an editable playground. Explore the Tower of Hanoi, Sudoku, chess problems, journeys and resource schedules. The website builds the examples directly from the repository.
- [Graph operations](graphs.md) include exact nonnegative weighted paths, consistent-heuristic A*, bidirectional search, path costs, cycle detection, prerequisite closure and parallel layers.
- General [library](library.md) operations support grids, matrices and bounded all-different assignments. Matching propagation, forward checking and branching on the smallest remaining domain support overlapping constraints.
- Algebra adds factoring, partial fractions, exact real-root counts, symbolic quadratics, higher-degree solutions, two-equation elimination, scaled exponentials, constants and radicals. Proofs support linear integer implications. Counting, combinatorics and finite probability use exact arithmetic.
- The CLI adds stdin, structured diagnostics, capability discovery and persistent JSON Lines. The browser runs locally with WebAssembly. The VS Code extension uses structured locations and skips stale edits.

### Correctness fixes

Function calls and solution families retain excluded inputs. Failed evaluation stays distinct from a refutation. Observed proofs retain provenance. Finite tool calls avoid replay. The formatter preserves unary minus and checks reparsing before writing. Generated GBNF quotes empty productions.

### Migration

- Use `Algebra` in exhaustive matches on `Delivery` and `WordClass`. Handle `Method::Linear` when matching proof methods. Proof records include `observed`.
- `partial_fractions` is reserved. Check user-defined names against the [function table](library.md), including `blocks`, `assignments`, `reshape`, `transpose`, `flatten`, `matmul`, `bidirectional_path`, `cheapest_path`, `astar_path` and `path_cost`.
- JSON schema v1 includes optional evidence fields. A polynomial estimate can include an exact root count. Consumers should inspect the structured evidence instead of matching human-readable output.
- Custom math engines may retain the default unsupported implementations of the two transformation methods.

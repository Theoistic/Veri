# Veri language design document

*A lightweight language for logic, reasoning and exact computation, designed to be written by language models.*

Dec 11, 2026 · @Theodor Solbjorg

Status: design document, draft for implementation.

## Summary

Veri is a small language that a language model writes and an interpreter runs, so that the model's answers on logic, arithmetic and algebra rest on computation and not on recall. It is built first for small models, well under a billion parameters, which cannot carry long chains of exact reasoning on their own.

The language and its tools do not depend on any model. Nothing in this project trains, prompts or evaluates one; that is the work of whoever embeds the interpreter.

A model answers a question by writing a short Veri program. The interpreter runs it and returns the answer together with its evidence: computed, checked on every case, proved, or unknown.

Four things define it:

- **Small and regular.** Every statement starts with a keyword, layout never changes meaning, and the whole core fits on one page.
- **Exact.** Whole numbers have no size limit, and fractions and decimals are exact. Nothing is rounded unless the program asks.
- **More than a calculator.** Searching over possibilities, solving equations and calling tools are statements of the language. Claims about every number are settled by a fixed list of decision methods.
- **Light.** A Rust library, an optional mathematics library and one command-line tool, `veri`, with no third-party dependencies, started fresh for each program.

This document is for the developers who will build it. It assumes Rust experience; the glossary at the end defines the terms it uses.

| Area | Status |
| --- | --- |
| Purpose: a reasoning backbone for small language models | Settled |
| Scope: core, search and solve, tools, and `prove` by fixed decision methods | Settled |
| Rust, interpreted, zero dependencies | Settled |
| Core syntax | Settled; its formal grammar is grammar.md |
| `prove` and its decision methods | Settled |
| Host and tool interface | Settled |
| Name: Veri, from the Latin for truth. Crates are named `verilang-*` | Settled |
| File extension: `.veri` | Settled |
| Quantities with units, dates and times | Settled; the unit table is in units.md |
| Built-in algebra engine | Settled |

The first milestone is the core evaluator, because it is the part a model can call.

## Why a purpose-built language

Most deployments hand the model Python for this job. Veri has to earn its place against that, and the table is the case for and against.

| Need | Python as the tool | Veri |
| --- | --- | --- |
| Exact arithmetic | Decimals are binary floats by default: `0.1 + 0.2` is not `0.3` | Exact by default; approximation is opt-in and labelled |
| Searching for a solution | The model writes the loops | `find … where …` is one expression |
| Solving for x | Needs an external library | `solve … for …` is one expression, and each solution is checked by substitution |
| Knowing how far to trust a result | A printed value | Every answer carries its evidence |
| Claims about every case | Tested on examples at best | Checked on every case of a finite range, or proved by a named method |
| Running model-written code safely | A sandbox around a general-purpose language | No file or network access exists, and no clock but the one the host supplies; only tools the host declares |
| Size of what the model must learn | A large language and library | A core that fits on one page |
| Familiarity | Very high for general models | None: the model has to be taught the language or shown a description of it |

The last row is the cost. How a model comes to know the language, by training or by a description in its prompt, is the host's concern and outside this project. The language is kept small and regular so that either is practical.

## Goals and non-goals

The first release succeeds if the interpreter gives the known answer and evidence for every program in its question suite, which includes every example in this document whose features ship in that release. No model is involved in that test.

**Goals**

- **A backbone for small models.** The model states the problem; the interpreter does the exact work and reports how far the result can be trusted.
- **Compact and unambiguous.** One way to write each thing, a grammar small enough to enforce during generation, and no meaning carried by layout.
- **Versatile.** One language covers counting letters, money puzzles, equations, logic puzzles, step-by-step puzzles, chained tool calls and claims about every number.
- **A built-in algebra engine.** Solving, rearranging, differentiating and factoring are part of the runtime.
- **Self-sufficient.** Everything described here ships with the runtime. Nothing a model needs depends on an outside library.
- **Exact and repeatable.** Nothing is rounded unless the program asks, and the same program always gives the same answer.
- **Never a guess.** When the interpreter cannot establish a result, it says unknown.
- **Fast and light.** Cheap enough to call many times while composing one reply, from a single library with zero third-party dependencies.
- **Repairable failures.** An error is short, points at the place and says what was expected, so that a model can fix its program on the next attempt.
- **Safe to run.** A model-written program reaches nothing but the tools its host declares and the clock it supplies, within a fixed step and memory budget.

**Non-goals**

- Reaching the outside world from inside the language. There are no files, network, random numbers or long-running processes; anything of that kind is a tool the host provides. The language cannot read a clock itself either: the host supplies the current moment, read once per run (library.md section 5). Computation itself is not restricted: functions, recursion, loops and search are all available.
- Matching commercial algebra systems. The built-in algebra engine covers school-level algebra and answers unknown where it cannot verify a result.
- A proof assistant. A program states a claim and never writes a proof.
- Numerical simulation, statistics or plotting.
- Named time zones and daylight-saving rules. A time carries a fixed offset from UTC; anything else comes from the question or a tool.
- Built-in exchange rates. A currency is a unit, and a rate is a value the program is given.
- Compiling to native code. Veri is interpreted.
- A language server. Editor support is a VS Code extension for highlighting, formatting and showing errors, which calls the command-line tool.
- A large standard mathematics library of our own.

## Design principles

Seven rules decide every trade-off in this design.

1. **The model states, the machine computes.** A program describes the problem: the quantities, the conditions, the question. Counting, searching, solving and proving are the interpreter's work.
2. **Every answer carries its evidence.** A result says whether it was computed, checked on every case, proved, observed from a tool or the clock, or only estimated, and which tools it depends on.
3. **The keyword states the trust.** `solve` and `check` are exact, `estimate` is approximate, and `prove` covers every case. One never quietly turns into another, so the program itself shows what was asked for.
4. **Unknown is a valid answer.** The interpreter never fills a gap with a guess. A claim is reported false only when a counterexample has been found.
5. **One way to write each thing.** A small grammar, a keyword at the start of every statement, no meaning in layout, and one canonical formatting. Fewer choices mean fewer ways for a small model to go wrong.
6. **Familiar before clever.** Arithmetic and comparison use the symbols of school mathematics. Structure and logic use plain English words. No symbol is invented.
7. **A proof names its method.** `prove` succeeds only through a fixed list of decision methods, each small enough to test exhaustively against known claims; the verdict line names the method, and a claim outside the list is `unknown`.

## The core language

The core is what a model writes day to day: a handful of statements over exact numbers, text and lists. The syntax here is settled, and its formal grammar is grammar.md.

### Questions and their programs

**Counting letters.** How many times does the letter r appear in "strawberry"?

```
answer count c in "strawberry" where c = "r"
```

```
answer: 3
evidence: computed
```

**Following the money.** Three guests pay 10 each for a room. The clerk returns 5; the bellboy keeps 2 and hands 1 back to each guest. Each guest has now paid 9, which makes 27, and the bellboy has 2, which makes 29. Where is the missing dollar?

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

```
check 1: true    27 = 27
check 2: true    30 = 30
check 3: false   29 = 30
answer: 0
evidence: computed
```

The program does not solve the riddle for the model. It pins down which sums hold, so the model can say that the bellboy's 2 is already inside the 27.

**Solving for x.**

```
answer solve 3 * x + 7 = 22 for x
```

```
answer: x = 5
evidence: solved, complete, checked by substitution
```

```
answer solve x^2 - 5 * x + 6 = 0 for x
```

```
answer: x = 2 or x = 3
evidence: solved, complete, checked by substitution
```

`solve` only ever returns exact answers, and it checks each one in the original equation. Squaring both sides of the next equation gives two candidates, and the check removes the false one.

```
answer solve sqrt(x + 3) = x - 3 for x
```

```
answer: x = 6
evidence: solved, complete, checked by substitution (x = 1 rejected)
```

With symbols declared, `solve` rearranges a formula and states the condition its answer depends on.

```
symbol a, b, c
answer solve a * x + b = c for x
```

```
answer: x = (c - b) / a, if a != 0
evidence: solved, complete, checked by substitution
```

**When no exact answer exists.** Some equations have no exact solution that can be written down. `solve` answers `unknown` for them and never falls back by itself. The model asks for an estimate instead, and must state a range.

```
answer estimate x^5 - x - 1 = 0 for x in -10..10
```

```
answer: x ≈ 1.167303
evidence: estimated, 6 digits; exactly 1 real root exists, found
```

The exact count covers distinct real roots in the closed interval. The displayed digits are an estimate.

```
answer estimate sin(x) = 1 / 2 for x in 0..6
```

```
answer: x ≈ 0.523598 or x ≈ 2.617993
evidence: estimated, 6 digits; other roots in range not excluded
```

Estimated digits are truncated towards zero, never rounded, so every printed digit is a digit of the true value. For a decimal rounded to N places write `round(expr, N)`, which is exact and works for constants such as `round(pi * 3, 2)`.

**Rate of change.** For which x is x \* (10 - x) largest?

```
let slope = differentiate x * (10 - x) for x
check (slope with x = 4) > 0  -- still rising before
check (slope with x = 6) < 0  -- falling after
answer solve slope = 0 for x
```

```
check 1: true    2 > 0
check 2: true    -2 < 0
answer: x = 5
evidence: solved, complete, checked by substitution
```

`slope` holds the formula `-2 * x + 10`. A formula is a value like any other: it can be named, handed to `solve`, and given numbers with `with`. The later statements may write `slope with x = 4` because `x` stays a symbol after its `differentiate`, by the scope rule under Checker.

**A logic puzzle.** Ana, Ben and Cy each own a different pet. Ana does not own the cat. Ben owns neither the dog nor the cat. Cy does not own the fish. Who owns what?

```
type Pet is cat or dog or fish

answer find ana, ben, cy in Pet
  where distinct(ana, ben, cy)
    and ana != cat
    and ben != dog
    and ben != cat
    and cy != fish
```

```
answer: 1 solution
  ana = dog, ben = fish, cy = cat
evidence: exhaustive, 27 cases
```

**A puzzle in digits.** Each letter stands for a different digit, and no number starts with 0. Which digits make SEND + MORE = MONEY?

```
answer find s, e, n, d, m, o, r, y in 0..9
  where distinct(s, e, n, d, m, o, r, y)
    and s != 0
    and m != 0
    and 1000 * s + 100 * e + 10 * n + d + 1000 * m + 100 * o + 10 * r + e = 10000 * m + 1000 * o + 100 * n + 10 * e + y
```

```
answer: 1 solution
  s = 9, e = 5, n = 6, d = 7, m = 1, o = 0, r = 8, y = 2
evidence: exhaustive, 100000000 cases
```

The evidence covers all hundred million cases, but almost none of them is tried: after each digit is chosen, the conditions narrow the digits still possible for the other letters, and only a handful of cases remain. Narrowing is set out under Search, solve and estimate.

**Stepping through rounds.** A value starts at 5. Each round it is doubled and then reduced by 3. What is it after 10 rounds?

```
answer repeat s from 5 for round in 1..10: 2 * s - 3
```

```
answer: 2051
evidence: computed
```

**A sequence of moves.** A 3-litre jug and a 5-litre jug stand empty next to a tap. Measure exactly 4 litres.

```
answer search s from (a: 0, b: 0) until s.b = 4: [
  (a: 3, b: s.b),  -- fill the small jug
  (a: s.a, b: 5),  -- fill the large jug
  (a: 0, b: s.b),  -- empty the small jug
  (a: s.a, b: 0),  -- empty the large jug
  (a: s.a - min(s.a, 5 - s.b), b: s.b + min(s.a, 5 - s.b)),  -- pour small into large
  (a: s.a + min(s.b, 3 - s.a), b: s.b - min(s.b, 3 - s.a))  -- pour large into small
]
```

```
answer: 6 moves
  (a: 0, b: 0) -> (a: 0, b: 5) -> (a: 3, b: 2) -> (a: 0, b: 2) -> (a: 2, b: 0) -> (a: 2, b: 5) -> (a: 3, b: 4)
evidence: exhaustive, no shorter sequence exists
```

`search` explores the moves level by level and remembers every state it has seen, so the first sequence it finds is the shortest. A river-crossing puzzle is written the same way: a starting state, a goal, and the list of states one move away.

**The cheapest sequence.** Start at 1 and reach 21. Adding one costs 1 and doubling costs 3. What is the cheapest way?

```
answer search s from (n: 1, cost: 0) until s.n = 21 lowest s.cost: [
  (n: s.n + 1, cost: s.cost + 1),
  (n: 2 * s.n, cost: s.cost + 3)
]
```

```
answer: 7 moves
  (n: 1, cost: 0) -> (n: 2, cost: 1) -> (n: 3, cost: 2) -> (n: 4, cost: 3) -> (n: 5, cost: 4) -> (n: 10, cost: 7) -> (n: 20, cost: 10) -> (n: 21, cost: 11)
evidence: exhaustive, no sequence with a lower value exists
```

The fewest moves would be six (1, 2, 4, 5, 10, 20, 21), at a cost of 12. The bridge-and-torch puzzle is written the same way, with the time carried in the state.

`find` takes `lowest` or `highest` too, and keeps only the best solutions. Which two numbers from 1 to 19 that add up to 20 have the largest product?

```
answer find x, y in 1..19 where x + y = 20 highest x * y
```

```
answer: 1 solution
  x = 10, y = 10
evidence: exhaustive, 361 cases
```

**A chain of tool calls.** The host has declared two tools, `price` and `stock`. One program plans the whole chain, so the model does not take a turn per call. The example runs with this setup, which declares the tools and their results:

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

```
let items = ["bolt", "nut", "washer"]
let value = sum([price(i) * stock(i) for i in items])
answer value
```

```
answer: 412.5
evidence: observed, from price (3 calls) and stock (3 calls)
```

The value is 250 + 112.5 + 50.

**Every case, or every number.** The same claim can be checked on a range or proved for all numbers. Only the keyword and the domain change.

```
check all n in 1..1000: (n * n + n) mod 2 = 0
```

```
check 1: true
evidence: exhaustive, 1000 cases
```

```
prove all n in Nat: (n * n + n) mod 2 = 0
```

```
prove 1: proved   by cases of n mod 2
evidence: proved
```

The second program asks about every natural number, which no enumeration covers. `prove` settles it by one of a fixed list of methods, set out under Proving, and names the method it used.

### Statements and expressions

| Form | Does |
| --- | --- |
| `let name = expr` | Name a value. A name is never reassigned, and cannot be reused while it is in scope |
| `define f(x: Number) gives Number = expr` | Define a function. Longer definitions use `when` clauses |
| `type Name is a or b or c` | Declare a set of named values |
| `symbol a, b` | Declare names that stand for themselves, so that formulas can be written with them |
| `unit apple or apples` | Declare a unit of the program's own. `unit dozen = 12 apples` declares one in terms of another |
| `check condition` | Evaluate a condition, record true or false with both sides shown, and carry on |
| `answer expr` | The program's result. A program has at most one, and must contain an `answer`, a `check` or a `prove` |
| `find x, y in D where condition` | Every assignment that satisfies the condition. With no `where`, every assignment |
| `find x, y in D where condition lowest expr`, or `highest expr` | The solutions with the lowest or highest value of an expression |
| `all x in D: condition` | Whether the condition holds in every case |
| `some x in D: condition` | Whether it holds in at least one case |
| `count x in D where condition` | How many cases satisfy it. With no `where`, how many cases there are |
| `[expr for x in D where condition]` | Build a list |
| `if condition then a else b` | Choose between two values |
| `repeat s from start for x in D: next` | Carry a value forward, one step per item. The result is the final value |
| `repeat s from start until condition: next` | Carry a value forward until the condition holds, within the step budget. The condition is tested on the start value before any step, and the result is the first value that meets it |
| `search s from start until goal: next states` | The shortest sequence of moves from the start to a state that meets the goal |
| `search s from start until goal lowest expr: next states` | The sequence of moves that ends with the lowest value, for example the least total cost |
| `solve equation for x` | Solve by exact algebra. Exact answers only, as numbers or as formulas |
| `solve [eq1, eq2] for [x, y]` | Solve several equations for several unknowns |
| `xs contains x` | Whether a list, set or range holds a value, a map has a key, or a text holds a piece of text |
| `differentiate expr for x` | The derivative of a formula, as a formula |
| `expr with x = value` | Put a value in place of a symbol |
| `quantity in unit` | Convert a quantity to another unit of the same kind |
| `estimate equation for x in a..b` | Numerical roots within a range, to a stated number of digits. Written only directly after `answer` |
| `estimate expr` | The numerical value of an expression that has no exact form, a number or a quantity in its unit. Written only directly after `answer` |
| `prove claim` | Ask the interpreter to establish a claim for every value, by a fixed list of methods |

`estimate` gives 6 digits after the decimal point unless the program says otherwise, as in `estimate sqrt(2) to 10 digits`, where the number of digits is from 1 to 1000. It always prints exactly that many digits after the point, with zeros if needed: `answer estimate sqrt(2)` prints `answer: ≈ 1.414213`, and a value of one and a half prints as `≈ 1.500000`. An `estimate` anywhere but directly after `answer` is the error `estimate_not_a_value`.

The domain of `find`, `count`, `all`, `some`, list building and `repeat … for` must be finite: a range, list, set, text, or a type with finitely many values. Both truth values are the domain `in Bool`: `count b in Bool where b` is `1`. `Nat`, `Int`, `Number` or `Text` there is the error `infinite_domain`. The domains `prove` accepts are set out under Proving.

`find` gives a list of records, one field per binder, which prints in the find layout when it is answered directly. `search` gives the list of states on the path, printed in the search layout when answered directly. `solve` gives a value of the type `Solutions`, which can be named with `let` and answered; the library function `solution(s)` returns its one exact, unconditional solution, and is the error `invalid_argument` otherwise.

A definition remembers its results: a second call in the same run whose arguments print the same as those of the first returns the first result. So the definition below, counting the ways to climb 50 stairs one or two at a time, runs 51 bodies and not billions. Definitions that call tools are the exception, set out under Interpreter, so every tool call happens and is logged.

```
define ways(n: Nat) gives Nat
  when n is 0: 1
  when n is 1: 1
  otherwise: ways(n - 1) + ways(n - 2)

answer ways(50)
```

```
answer: 20365011074
evidence: computed
```

Use `factor(f)` for a univariate polynomial or `partial_fractions(f)` for a rational function. The interpreter verifies both transformations as identities.

### Values

| Kind | Examples | Notes |
| --- | --- | --- |
| Whole numbers | `42`, `-7`, `2^200`, `1_000_000`, `6.02e23` | No size limit. Underscores between digits are ignored. The `e` form is exact: `6.02e23` is a whole number |
| Fractions and decimals | `7 / 2`, `0.1`, `19.99`, `15%` | Exact: `0.1 + 0.2 = 0.3` is true, and `15%` is exactly `15 / 100` |
| Exact roots | `sqrt(2)`, `2 * sqrt(2)`, `(1 + sqrt(5)) / 2` | Appear in `solve` answers; kept exact, never rounded. Printed as `(a + b * sqrt(d)) / c`, leaving out parts equal to 0 or 1 |
| Formulas | `(c - b) / a`, `-2 * x + 10` | Built from symbols; returned by `solve` and `differentiate` |
| Estimated numbers | `estimate sqrt(2) to 10 digits` | Only on request and only directly after `answer`; marks the answer estimated |
| Text | `"strawberry"` | A `for` or `count` over text visits its characters. A character is what a reader sees as one: a letter with its accent, or an emoji, counts once |
| Truth values | `true`, `false` |  |
| Lists and sets | `[1, 2, 3]`, `set([1, 2])` |  |
| Records | `(a: 0, b: 5)` | A field is read with a dot: `s.a` |
| Maps | `{"bolt": 4, "nut": 10}` | Read with `get(m, "bolt")` |
| Ranges | `1..100` | Both ends included. The ends are whole numbers, and `10..1` is empty. A range is accepted wherever a list of whole numbers is |
| Named values | `cat`, `dog`, `fish` | Declared with `type` |
| Quantities | `3 km`, `2.5 kg`, `90 km/h`, `5 USD`, `pi * 9 m^2` | An exact number with a unit; the number may be an exact constant |
| Dates and times | `date(2026, 12, 11)`, `time(14, 30)` | Calendar dates, times of day, and moments with a fixed offset from UTC |

The starting library covers numbers (`abs`, `min`, `max`, `sum`, `gcd`, `is_prime`, `factors`, `digits`), text (`length`, `lower`, `upper`, `reverse`, `split`, `join`, `occurrences`), collections (`sort`, `unique`, `distinct`, `tally`, `permutations`, `combinations`, `subsets`), dates, and units of measurement with conversion. The exact list, with each function's behaviour, is in library.md. How results and errors are printed is in output.md.

`distinct` is a test: `distinct(a, b, c)` and `distinct(list)` are true when no two of the values are equal. `unique(list)` removes duplicates. `tally(list)` gives a map from each value to how many times it occurs, so a puzzle that asks which value occurs exactly once, such as the sum-and-product puzzle, takes a single pass instead of a count inside a count.

Functions that have no exact value in general, such as `sin`, `cos`, `exp` and `log`, can be turned into a number only inside `estimate`. Inside a formula they stay as written and stay exact: the derivative of `sin(x)` is `cos(x)`.

Formulas made of polynomials and their fractions are always shown in one form: expanded, with terms by falling total degree, and reduced. Within one degree, terms with a positive coefficient come first, then the symbols in alphabetical order. A coefficient of 1 is not written, and a fraction coefficient is written by dividing: `2 * x / 3`. A fraction of polynomials prints as `(above) / (below)`, with whole-number coefficients and a positive leading coefficient below. `expand` and `simplify` are the library functions for reshaping the rest; they are part of the core.

An exact fraction is printed as a decimal when the decimal terminates, and as a fraction otherwise: `1 / 8` prints as `0.125` and `7 / 3` prints as `7/3`. Neither form is rounded.

### Quantities, dates and times

Word problems are full of lengths, prices and dates, and a model that drops a unit or miscounts a month gets the wrong answer with full confidence. Veri carries units and dates through the calculation and refuses to combine things that do not belong together.

**Quantities.** A number written directly before a unit is a quantity. This is the one place where two tokens stand side by side.

```
let distance = 120 km
let time = 1.5 h
answer distance / time
```

```
answer: 80 km/h
evidence: computed
```

- The numbers stay exact, and so do the conversions: an inch is exactly `2.54 cm`.
- Adding or comparing two quantities of the same kind converts automatically, and the result takes the unit of the first: `3 km + 200 m` is `3.2 km`.
- Combining different kinds is an error: `3 km + 2 kg` is refused, before the program runs wherever the units are visible in the program text.
- Multiplying and dividing build compound units, as in `km/h` above. A compound unit can also be written after a number: `90 km/h`.
- `in` converts: `26.2 miles in km` is `42.1648128 km`. Converting to a different kind is an error.
- A unit can only follow a number written out in digits. To give a unit to a computed value, multiply: `x * 1 km`.
- Unit names are recognised only after a number and after `in`, so a program may use `s`, `m` or `h` as ordinary names elsewhere. A name directly after a number is always read as a unit, and a spelling that is not a known unit is the error `unknown_unit`. A spelling that is also a value name in scope is the error `unit_or_name` there: after `let h = 5`, `2 h` asks for `2 * h`. After `*` or `/` the unit continues only with a known unit spelling not followed by `(`, so `5 USD * min(a, b)` multiplies by the result of the call. Where a spelling after `*` or `/` would continue a unit and is also a name in scope, the checker reports the error `unit_or_name` and asks for brackets: `(10 km) / h`.
- A type can name any kind of quantity with `Quantity in` and a unit: `Quantity in km/h`, `Quantity in apples`.

**Units that ship.** Metric length, mass, time, area, volume, speed, energy, power, pressure and data with the usual prefixes; imperial and US units with exact conversion factors; temperature; and currencies. A unit can be written as its symbol or as its word, singular or plural, in either English spelling: `3 km`, `3 kilometre`, `3 kilometres`, `3 kilometers`. An answer is printed with the spelling the program used.

- Temperatures convert with their offsets: `20 degC in degF` is `68 degF`.
- A temperature and a change in temperature are different kinds. Subtracting two temperatures gives a change, and adding a change to a temperature gives a temperature: `20 degC + 5 delta_degC` is `25 degC`. Adding two temperatures is an error. Compound units use the change units: `delta_degC/h`.
- Each currency is its own kind, so `5 USD + 3 EUR` is an error. No exchange rate is built in. A rate is an ordinary quantity that the question or a tool supplies, such as `0.92 EUR/USD`.

**Units of the program's own.** `unit` declares a new kind of thing to count, with any alternative spellings, and can define one unit in terms of another.

```
unit apple or apples
unit dozen = 12 apples
answer 3 dozen + 5 apples in apples
```

```
answer: 41 apples
evidence: computed
```

**Dates and times.** A date is built with `date(year, month, day)` and a time of day with `time(hour, minute)`. A date that does not exist, such as 30 February, is an error.

```
let start = date(2026, 12, 11)
let due = start + 45 days
answer weekday(due)
```

```
answer: monday
evidence: computed
```

- Durations are quantities: `45 days`, `2 h + 30 min`. Subtracting two dates gives a duration in days, which prints as `45 days`. Subtracting two times gives a signed duration in `min`, and adding a duration to a time wraps past midnight.
- `months` and `years` are calendar steps, not fixed lengths. They can be added to a date, to a moment and to each other, and cannot be converted to days.
- A moment in time is a date and a time with a fixed offset from UTC: `moment(date(2026, 12, 11), time(14, 30), offset(1))`. Moments with different offsets compare and subtract correctly, and `at_offset(meeting, offset(2))` shows the same instant in another offset. `in` converts units and nothing else, so `meeting in offset(2)` is the error `not_a_unit`.
- Named time zones and daylight saving are not built in. The offset comes from the question, from a tool or from the host's clock.
- The language cannot read a clock itself. The host supplies the current moment, read once per run, and `today()` and `now()` give its date and the moment; what rests on them is `observed`, from the clock. library.md section 5 sets out the rule. A date or time the question gives is written as a value instead.

### Evidence

| Evidence | Meaning | Rests on |
| --- | --- | --- |
| `computed` | The value was calculated exactly. `count`, list building and `repeat` report it | The interpreter; for `differentiate`, also the mathematics library |
| `exhaustive, N cases` | Every case of a finite range was covered by `find`, `all` or `some`: tried, ruled out by narrowing, or passed over because an earlier case of `all` or `some` decided the result. For one enumeration, `N` is the product of the sizes of its domains that do not depend on an earlier binder; for several, the sum, each evaluation of an enumeration counted once however often its value is used, through a remembered result too. For `search`, every shorter sequence of moves was ruled out, or with `lowest`, every sequence with a lower value. An answer that rests on enumerations and on a search reads `exhaustive, N cases; no shorter sequence exists`, or with `lowest`, `exhaustive, N cases; no sequence with a lower value exists` | The interpreter |
| `solved, complete` | Exact solutions were found by algebra, each was checked by substitution, and there are no others | The interpreter for each solution; the mathematics library for "no others", and for an answer in intervals, for not missing an endpoint |
| `solved, partial` | As above, but other solutions may exist | The interpreter |
| `estimated, N digits` | The value or roots are numerical. Digits are truncated, never rounded, so every printed digit is a digit of the true value; a value whose digits cannot be fixed is the error `cannot_estimate`. Roots in the range may have been missed, unless the line says that all were found | The interpreter and the mathematics library |
| `observed` | The result depends on what a tool returned, or on the host's clock | The tool, or the host's clock |
| `proved` | A named method of `prove` established the claim for every value | The interpreter's implementation of that method |
| `refuted` | A counterexample was found, and is shown | The interpreter |
| `unknown` | None of the above could be established | Nothing |

The evidence line describes the answer: the weakest kind among everything evaluated to produce it, including the conditions that selected it. Checks and proves do not change it. A program with no `answer` reports the weakest kind among its checks and proves. The line lists every tool the program called, wherever it was called, and `the clock` if `today()` or `now()` read it. From strongest to weakest the order is: proved, computed, exhaustive, solved complete, solved partial, observed, estimated, unknown. `refuted` is a verdict on a claim and is not combined with the others: a refuted prove shows `refuted` on its own prove line, and the evidence line reports the weakest of the other kinds, or reads `evidence: refuted` if the refuted prove is the only output.

### Syntax rules

- Every statement starts with a keyword. Spaces, line breaks and indentation separate words and carry no other meaning, so a program means the same however it is laid out.
- A comment runs from `--` to the end of the line.
- A function is always called with brackets: `sum(xs)`, `gcd(12, 18)`. Two names side by side are never a call. Multiplication is always written, with a space on each side in the canonical layout: `3 * x`. The one exception to names and numbers never standing side by side is a unit after a number: `3 km`.
- Arithmetic is `+ - * / ^`, with the words `div` and `mod` for floored division and remainder. They accept any two numbers, or two quantities of one kind, and round towards negative infinity, so the remainder takes the sign of the divisor: `-7 div 2` is `-4`, `-7 mod 2` is `1`, and `7.5 mod 2` is `1.5`. `+` also joins two texts, `"a" + "b"` is `"ab"`, and two lists whose items are of one type, a range counting as a list of whole numbers: `[1, 2] + [3]` is `[1, 2, 3]`. Comparison is `= != < <= > >=`. Logic is the words `not`, `and`, `or`, `implies`.
- Comparisons chain as in school mathematics: `1 < x < 10` means `1 < x and x < 10`. `!=` and `contains` do not chain; a chain that contains either is the error `chain_not_allowed`.
- Membership is written `xs contains x`, with the collection first: `[2, 3, 5, 7] contains 5`. `contains` has the level of the comparisons and takes exactly two operands. It tests a value in a list, set or range, a key in a map, and a piece of text in another text. Its negation is `not xs contains x`. The form `x is in xs` is a slip, rejected with the hint `write: xs contains x`.
- The word `in` has two uses only: after a binder name, as in `all n in 1..10`, and before a unit, as in `26.2 miles in km`. An `in` followed by anything else is the error `not_a_unit`, with the first of these hints that applies: after `solve … for x`, `solve takes no range; use find for whole numbers or estimate for a numerical root`; before `offset(`, `to change the offset write: at_offset(…, offset(…))`; before a name, a number, a text or a bracket, `to test membership write: … contains …`; after a bare number, `for inches write: … inch`. A spelling after `in` that is listed in units.md section 8 (Names that are rejected with a hint), or that differs from a known unit only in case, is the error `unknown_unit` instead. The word `is` appears only in `type … is` and `when … is`.
- Text is written in double quotes and may contain any character except a control character, so a line break is written `\n` and a tab `\t`. Inside it, `\"` is a quote and `\\` a backslash. There are no other escapes.
- `=` names after `let name`, after the spellings in a `unit` statement, after `with name`, and at the start of a `define` body. Everywhere else it compares. There is no `==`.
- Well-known slips from other languages, such as `==`, `&&`, `||` and `!`, are rejected with a one-line hint that names the correct form. They are never accepted silently.
- Binding order, tightest first: brackets and `.field`; `^`; the minus sign; `* / div mod`; `+ -`; `..`; `in` (unit conversion) and `with`; comparisons and `contains`; `not`; `and`; `or`; `implies`. So `-2^2` is `-4`, as in mathematics. A form that begins with a keyword and ends in an expression, such as `all` or `find`, extends as far right as it can. A `with` or `in` expression that is an operand of another operator is always printed in brackets, as in `check (slope with x = 4) > 0`.
- `and`, `or`, `implies`, `if` and comparison chains evaluate left to right and stop as soon as the result is known.
- Names of values and functions are lower case with underscores; any other declared name is the error `bad_name`. Names of types are capitalised. A type name that is not declared is the error `unknown_type`.
- A name never hides another. A `let`, a parameter, a binder in `find`, `count`, `all`, `some` or `repeat`, and a symbol cannot reuse a value name that is already in scope. Two separate scopes may use the same name. A named value belongs to one type: declaring `orange` in two types is an error.
- A `define` body sees its parameters, the named values and every function of the program, including itself and functions defined later, so definitions may call each other. It does not see top-level `let` names, and a top-level `let` may have the same name as a parameter. A `define` may recurse freely; the depth and step budgets stop a runaway.
- Values and functions are named separately, and the brackets tell them apart: `time(14, 30)` is the function and `time` alone is a value. So a program may write `let time = 1.5 h` or `let year = 2026` although the library has functions of those names. A function name without brackets is an error.
- A function or a tool cannot take the name of a library function or of another function. A program can never change what `sum` or `sort` means.
- Positions count from 1: `get(xs, 1)` is the first item of a list and the first character of text.
- Comparing text is case-sensitive: `"R" = "r"` is false. `sort` and the order comparisons order text as library.md section 4 (Lists, sets and maps) defines: by their lower-case forms and then by the texts themselves, each code point by code point, so `sort(["banana", "Apple", "cherry"])` is `["Apple", "banana", "cherry"]`.
- Dividing by zero is an error. Nonnegative square roots stay exact and negative arguments give `no_exact_root`.
- Outside text and comments, only ASCII characters are used.
- `veri format` prints any program in the one canonical layout. Examples always use it: one space on each side of `=` and of `/` in an expression (`(c - b) / a`), none inside a unit (`km/h`), no space after the minus sign, a colon with no space before it and one after, two spaces before a trailing comment, and no alignment into columns. A statement longer than 100 characters is broken by fixed steps, set out in grammar.md section 7 (Canonical layout).

### Tools

A tool is a function the host provides. The host declares each tool's name, parameter types, result type and a one-line description. The same declaration is what the host shows to whoever writes the program and what the checker enforces.

```
tool price(item: Text) gives Number  -- current unit price
tool lookup(query: Text) gives List of Text  -- passages matching the query
answer price("bolt")
```

With a setup that declares `price` and `lookup` and gives `"bolt" -> 2.5` for `price`, it prints:

```
answer: 2.5
evidence: observed, from price (1 call)
```

A program calls a tool like any function. A tool cannot be named after a keyword or after a library function. A `define` may call a tool; its result is then `observed`, like any other tool result.

A program may also contain a `tool` statement, which states a tool the program expects. It must match a tool the host declared, in name, parameter types and result type; otherwise it is the error `tool_mismatch`.

### Errors and limits

An error is at most three short lines: where, what, and one suggestion. This program misspells a name:

```
let paid = 3 * 9
answer 30 - paied
```

```
error at line 2, column 13
  unknown name: paied
  did you mean: paid
```

- The host sets a step budget, a memory budget, a limit on call depth and a limit on the digits of a number. All are counted, not timed, so a program that exceeds them does so identically on every machine.
- A `find`, `count`, `all` or `some` is refused at once, with the number of cases, only when its condition gives nothing to cut with: it has no condition, or no part of it narrows and no part can be tested before the last binder is bound. An `all` gives nothing to cut with, so it is always checked. The size check multiplies the sizes of all the form's domains that do not depend on an earlier binder, and refuses when that number is greater than the steps that remain. Every other form runs within the budget, and passing the check does not promise that the form will finish.
- A `find`, `count`, `all`, `some`, `repeat … until` or `search` that runs out of budget ends in an error that says how far it got. It never returns a partial result as the answer.
- A program has no access to files, the network or random numbers. Tool calls and the clock the host supplies are its only contact with the outside. Tool calls have their own budget; reading the clock does not count against it.
- Between runs a session keeps only what the host set: tools, units, limits, the clock and the mathematics library.
- A long result is cut in the printed form: a `find` shows its count and its first 10 solutions. The full result is always in the JSON output.

## Proving

`prove claim` asks the interpreter to establish a claim for every value. The model states the claim and writes no proof. The interpreter tries a fixed list of methods in order, and the first that settles the claim gives the verdict. Nothing else is ever tried, and a method never guesses.

The claim is an `all` form, `all x in D: condition`, with one or more variables; anything else after `prove` is a reading error (grammar.md section 3, "Statements"). A domain in `prove` is any finite domain that `all` accepts (a range, list, set, text, or a type with finitely many values) or one of `Nat`, `Int` and `Number`, whose values relate as set out under Checker. A claim over any other type, such as `Text`, is not an error; its verdict is `unknown`.

Two rules govern every verdict. **`proved` needs a closed shape:** a method other than counterexample search and every case applies only when the whole claim, as written, is built from the forms that method lists and from nothing else, however harmless an extra piece looks. **`refuted` needs a false case:** it is reported only when the whole claim, exactly as written and with any conditions before `implies`, is false at a value of its domain, and the verdict shows that value. If evaluating the claim at a value of its domain raises an error, the program stops with that error, as any evaluation would.

The shapes are stated with one term. A *polynomial expression* is built only from number literals, the claim's variables, names bound by `let` to whole numbers or exact fractions, `+`, `-`, `*`, `^` with a whole-number literal exponent that is not negative, `/` by a literal number other than zero, and brackets: no call, no `mod`, no `div` and no other name. A *whole* polynomial expression has no `/` and no decimal either, and its `let` names are bound to whole numbers. A variable of the claim that does not occur in the comparison is ignored by the symbolic methods, and a condition on such a variable puts the claim outside their shapes. The implementation guide, section 6.8 (Prove), gives the exact lists.

| Order | Method | Applies when | Verdict line |
| --- | --- | --- | --- |
| 1 | Counterexample search | Always. Tries small values, in this order: `Nat` 0, 1, 2, … 20; `Int` 0, 1, -1, 2, -2, … 10, -10; `Number` 0, 0.5, -0.5, 1, -1, 1.5, -1.5, … 10, -10; any finite domain in its own order. With several variables it tries all combinations, the first variable changing slowest, within a tenth of the step budget. After every other method, it also tries `L - 1`, `L` and `L + 1` for each whole-number literal `L` of the claim, in the rest of that tenth | `refuted  fails at n = 2` |
| 2 | Every case | Every variable has a finite domain: a range, list, set, text, or a type with finitely many values. `N` is the case count of the enumeration, and must pass the size check | `proved   by checking N cases` |
| 3 | Polynomial identity | The claim is `A = B`, where `A` and `B` are polynomial expressions in its variables. The two canonical forms are compared | `proved   by polynomial identity` |
| 4 | Cases of a remainder | The claim is `P mod k = r` or `P mod k = Q mod k`, where `P` and `Q` are whole polynomial expressions in variables over `Nat` or `Int`, `k` is a whole-number literal from 2 to 1000 and `r` is a whole-number literal. Such a polynomial leaves the same remainder modulo `k` when a variable is replaced by a value that differs from it by a multiple of `k`, so each variable takes the cases from 0 to `L - 1`, where `L` is `k`, or with a condition the least common multiple of `k` and the condition's modulus, keeping the cases that meet the condition; the claim is evaluated for every combination of kept cases, and all must hold. `L` is at most 1000, and the number of combinations must pass the size check. When there are too many cases and every coefficient of `P - Q` (or `P - r`, `r` from 0 to `k - 1`) is a multiple of `k`, the claim holds without cases. A claim built only from `P mod k = r`, `P mod k != r` and `P mod k = Q mod k`, with `and`, `or`, `not` and `implies`, gives every variable the cases 0 to `L - 1`, `L` the least common multiple of every `k` | `proved   by cases of n mod 2`, or `by cases of a mod 2 and b mod 2`, naming `L`; `proved   by coefficients divisible by 41` |
| 5 | Sign of terms | The claim is `P >= Q`, `P > Q`, `P <= Q` or `P < Q`, where `P` and `Q` are whole polynomial expressions in variables over `Nat` or `Int`. It holds if no term of the difference that must be at least zero has a negative coefficient (and, for a strict comparison, its constant term is positive). When exactly one variable occurs in the difference, a later start `n = c` from 1 to 20 is also tried. A variable over `Int` is handled as two halves, `n >= 0` with the default start 0 and `n < 0` with the default start -1. If any half has no start, the method does not apply; otherwise the values below the starts are checked by computation, in the order the implementation guide gives. The detail names the starts that are not the default, joined with ` and `: `from n = 1` for the half `n >= 0`, and `from n = -2` for the half `n < 0`, as in `by sign of terms from n = 1 and n = -2`. One bound `n >= c` or `n > c` before `implies`, on the only variable of a difference of degree at least 2, sets the start: `n > 2 implies n^2 > 2 * n` | `proved   by sign of terms`, or `by sign of terms from n = 1` |
| 6 | Sum of squares | The claim is `P >= Q`, `P > Q`, `P <= Q` or `P < Q` with no conditions, `P` and `Q` polynomial expressions in variables over `Nat`, `Int` or `Number`, and the difference has degree at most 2. Its matrix of coefficients is tested exactly for being positive semidefinite (definite for a strict comparison); then the claim holds for every real value | `proved   by a sum of squares` |
| 7 | Induction | The claim is `all n in Nat: L = R`, with one variable and no conditions, where `L` and `R` are polynomial expressions in `n` that may also contain two other forms. One is a sum `sum([p for i in a..n])`, whose range ends in exactly `n`, with `a` a whole-number literal no greater than 1 and `p` a polynomial expression in `i` alone. The other is a call `f(n)`, with the claim's variable itself as the argument, to a definition with one `Nat` parameter and the result type `Number`, whose `when` clauses give literal numbers, one of them for 0, and whose `otherwise` clause is `f(n - 1) + q`, `q + f(n - 1)` or `f(n - 1) - q`, with `q` a polynomial expression in `n`. Each sum and call is a term that is added or subtracted; it may be negated, and multiplied or divided by a literal number. The step, which compares `L(n + 1) - L(n)` with `R(n + 1) - R(n)` as a polynomial identity, is tested first; if it holds, the base cases, `n = 0` and each `when` value, are checked by computation | `proved   by induction on n` |
| 8 | Linear constraints | Affine comparisons and chains joined by `and`, `or` and `not`, before and after `implies`, in variables over `Nat`, `Int`, `Number` or a range with literal ends. Each way the claim could fail becomes a system of rows, fractions cleared; each is refuted by eliminating variables, rounding rows over whole numbers. Proved only when every system yields a contradiction | `proved   by linear integer constraints`, or `by linear constraints` with a variable over `Number` |
| | None applies | | `unknown  no method applies` |

- `proved` means a named method established the claim for every value. It rests on the interpreter's implementation of that method and on the polynomial canonical form, which is the same code that `check` and `solve` already rest on. The line always names the method.
- `refuted` shows a value at which the whole claim is false. It comes from the counterexample search (either part), every case, cases of a remainder, or a value that sign of terms or induction checks by computation.
- `unknown` is never read as true or false. A claim can be false and still `unknown`, if its counterexample lies beyond the values tried.

The counterexample search, every case and cases of a remainder charge steps as `all` does, and the symbolic methods by the polynomials they build. A method that runs out of its share of the steps gives no verdict and the next is tried; every method leaves a hundredth of the step budget for the rest of the program. The implementation guide, section 6.8 (Prove), gives the costs.

A claim may also have the form `all … : H implies C`, where `H` is one condition `v mod h = r`, or several joined by `and`, each on a different variable over `Nat` or `Int`, with `h` a whole-number literal from 2 to 1000 and `r` one from 0 to `h - 1`. The modulus `h` need not be the one in `C`. Each such variable is then known to leave the remainder `r`. Cases of a remainder keeps for that variable only the cases that leave the remainder `r`, so `prove all n in Int: n mod 2 = 1 implies n * n mod 4 = 1` is proved `by cases of n mod 4`. Polynomial identity and sign of terms prove `C` alone, and sign of terms evaluates the whole claim at each value it checks by computation. Induction takes no conditions. The implementation guide, section 6.8 (Prove), gives the rule. Counterexample search and every case apply to any claim, whatever its shape. Any other use of `implies` is outside these shapes; only cases of a remainder (its second shape), sign of terms (with a bound) and linear constraints take one, as their rows say, and otherwise the verdict is `unknown` unless methods 1 and 2 settle the claim.

The claim under Every case, or every number is settled by cases of a remainder. Five more claims show the other outcomes.

```
prove all n in Nat: sum([i for i in 1..n]) = n * (n + 1) / 2
```

```
prove 1: proved   by induction on n
evidence: proved
```

```
prove all a, b in Number: (a + b)^2 = a^2 + 2 * a * b + b^2
```

```
prove 1: proved   by polynomial identity
evidence: proved
```

```
prove all n in Nat: 2^n > n^2
```

```
prove 1: refuted  fails at n = 2
evidence: refuted
```

```
prove all n in Nat: is_prime(n * n + n + 41)
```

```
prove 1: refuted  fails at n = 40
evidence: refuted
```

```
prove all n in Nat: n * n != 1225
```

```
prove 1: unknown  no method applies
evidence: unknown
```

The fourth claim is false at `n = 40`, beyond the small values; the search finds it last, next to the literal 41. The last claim is false at `n = 35`, which is neither a small value nor next to a literal. It shows why `unknown` is never read as true.

Three more claims use a condition, several variables and a comparison: if `n` is odd then `n` squared is odd, the sum of two odd numbers is even, and `n` squared is at least `n`.

```
prove all n in Int: n mod 2 = 1 implies n * n mod 2 = 1
```

```
prove 1: proved   by cases of n mod 2
evidence: proved
```

```
prove all a, b in Int: a mod 2 = 1 and b mod 2 = 1 implies (a + b) mod 2 = 0
```

```
prove 1: proved   by cases of a mod 2 and b mod 2
evidence: proved
```

```
prove all n in Nat: n^2 >= n
```

```
prove 1: proved   by sign of terms from n = 1
evidence: proved
```

## Architecture overview

Every program takes the same path: parse, check, run.

```mermaid
flowchart TD
    src([Program text]) --> parse[Parse]
    parse --> check[Check]
    check --> run[Run]
    run --> report([Report: answer, checks, evidence])
    run <-. "tool calls, clock" .-> host([Host tools and clock])
```

1. **Parse.** The lexer and parser turn text into a syntax tree. The grammar is keyword-led, fixed, and ignores layout.
2. **Check.** The checker resolves every name and checks simple types, so that mistakes are reported before anything runs.
3. **Run.** The interpreter evaluates the statements in order, within a step and memory budget. Searching, solving, proving and tool calls happen here. It records each `check`, each `prove` verdict and the evidence for the answer.
4. **Report.** The result is the answer, the checks, the prove verdicts and the evidence, or one short error.

| Component | Responsibility | Relative size |
| --- | --- | --- |
| Lexer, parser and printer | Layout-free, keyword-led parsing over a fixed grammar; canonical printing; grammar export | Small |
| Checker | Names and simple types | Small |
| Interpreter | Evaluate statements; exact numbers, text, collections; budgets; evidence | Medium |
| Search, solve and estimate | `find`, `count`, `all` and `some` by enumeration with narrowing; `search` by levels or in order of a value; `solve` by exact algebra; `estimate` by numerical methods with error bounds | Medium |
| Prove | Counterexample search and the proof methods | Small |
| Host interface | Tool declarations, argument checking, call log, the host's clock | Small |
| Command-line tool and library interface | `run`, `check`, `format`, `grammar`, the interactive prompt | Small |

## Component design

The components appear in the order a program meets them.

### Lexer and parser

- The lexer is hand-written. Spaces, line breaks and indentation separate tokens and carry no meaning. A comment runs from `--` to the end of the line.
- Every statement starts with a reserved keyword, so the parser always knows where one statement ends and the next begins. The grammar needs only a short, fixed look-ahead: two tokens to recognise a record, and up to three for unit continuation (the operator, the spelling, and whether `(` follows).
- The grammar is fixed. Nothing a program declares changes how it is parsed, except the unit table: `unit` statements, like the built-in units and those the host declares, add unit spellings, and whether a `*` or `/` continues a unit depends on that table. A name directly after a number is always read as a unit.
- Expressions are parsed by a Pratt parser over a fixed operator table that lives beside the keyword table.
- A call always uses brackets, so the parser never has to guess whether two adjacent names form a call.
- The printer is the parser's inverse and produces the one canonical layout. The syntax tree carries comments and blank lines, so printing keeps them. Printing a parsed file and parsing the result gives the same tree, comments included.
- Every syntax node keeps its source position. An error gives the position, says what was expected, and offers at most one suggestion.

### Checker

The checker runs on every program before anything executes. A mistake caught here costs the model one short error instead of a wrong answer.

- Resolves every name. An unknown name is reported with the nearest known one. A name becomes a symbol only through `symbol`, or by being the variable named after `for` in `solve`, `differentiate` or `estimate`. Such a variable is a symbol from the start of its statement to the end of the program. It is an error if the name is already a value, and no later `let`, binder or parameter may take it.
- Infers the type of every `let`. Function parameters and results are annotated.
- Core types are `Number`, `Formula`, `Text`, `Bool`, `List of T`, `Set of T`, `Map of K to V`, records, named-value types and `Solutions`, the result of `solve`. A function is not a value: it can be called but not stored or passed. A quantity has the type of its kind, such as `Length`, `Quantity in km/h` or `Money in USD`, and there are `Date`, `Time` and `Moment`. `Number` covers whole numbers, fractions and decimals. `Nat` and `Int` are its whole-number subsets, used as parameter and result types and as domains in `prove`. A `Nat` or `Int` is accepted wherever a `Number` is, and a `Number` where a `Nat` or `Int` is expected, checked when the value is passed or returned; a whole-number literal has the type `Int`. The implementation guide, section 6.2 (Types), gives the rules.
- Text and numbers never convert silently: `number("12")` and `text(12)` are explicit.
- Rejects turning `sin`, `cos`, `exp`, `log` and similar functions into a number outside `estimate`. Inside a formula they are allowed.
- Checks every tool call against the tool's declaration, and refuses `today()` and `now()` with `no_clock` when the host supplies no clock.

### Interpreter

- Runs the statements of a program in order, and records every `check`, every `prove` verdict and the evidence for the `answer`.
- Starts fresh for each program. Between runs a session keeps only what the host set.
- Numbers are exact. Whole numbers have no size limit, and fractions and decimals are stored as exact ratios. Estimated values exist only inside `estimate` and mark the evidence.
- Enforces a step budget and a memory budget. Both are counted, not timed.
- Has no access to files, the network or random numbers, and never reads a system clock. Tool calls and the host's clock are the only ways out.
- Definitions run from their checked syntax tree, with pattern matching on `when` clauses.
- A call to a definition whose arguments print the same as those of an earlier call in the same run returns the remembered result, for one step. Arguments print the same when their full printed forms, never cut, are equal. The remembered result keeps only the evidence the body itself adds, with the enumerations and searches it rests on, so each still counts once in the evidence however often the result is used; the call combines it with the evidence of its arguments, as a fresh call would. Each remembered result is charged to the memory budget once, when it is stored, together with its key, and the depth limit applies to the first evaluation. A definition that calls a tool, `today()` or `now()`, directly or through another definition, is never remembered.
- Evaluation is strict: arguments are computed before a function is called. `and`, `or`, `implies`, `if` and comparison chains evaluate left to right and stop as soon as the result is known; `all` and `some` stop early as set out under Search, solve and estimate.
- Version one walks the syntax tree. A bytecode machine replaces it only if profiling shows the need.

### Search, solve and estimate

`find`, `count`, `all` and `some` enumerate a finite domain. Binders are assigned in written order, each over its domain in the domain's own order. In `find`, `count` and `some`, the condition is split at its top-level `and`s, and each part is tested as soon as the names it uses are bound, in written order among the parts ready at the same binder; a failing part skips the rest of that case, so most branches are cut early. A form is decided only at complete cases, where every binder has a value: early tests and narrowing only skip branches. `all` tests nothing early: it evaluates its whole condition at each complete case and stops at the first where it is false. `some` stops at the first complete case where its condition holds. No later case is evaluated, and the reported case count is unchanged. A prefix whose later domain is empty has no complete case and decides nothing, so `all x in 1..3, y in 1..(x - 1): x > 1` is true. Every domain that does not depend on an earlier binder is computed, in written order, before the walk starts; a domain that depends on an earlier binder is computed when the walk first needs it. An error raised while computing a domain stops the program. This order is part of the definition of the form, so errors, tool calls and step counts follow from it. `find`, `all` and `some` report `exhaustive` evidence with the number of cases, the product of the sizes of the domains that do not depend on an earlier binder; a domain that depends on an earlier binder is computed only for the values the walk reaches. `count` and list building report `computed`.

After each assignment, narrowing runs first, and only then are the parts that have just become ready tested. In `find`, `count` and `some`, four kinds of part also narrow the values still possible for the binders not yet assigned: `distinct` over binders, a linear comparison of whole-number binders, a comparison of sums of products of whole-number binders, and an equality or inequality between a binder and a value or another binder. A part narrows only when nothing in it is a formula. Narrowing keeps a binder's own values, so `find d in [1 km, 2 km] where d = 1000 m` gives `d = 1 km`. Narrowing never changes which solutions are found or their order, only how many cases are tried, and a case it rules out is never evaluated. The rules and their cost are in the implementation guide, section 6.7 (Search and formulas), and the size check in its section 6.5 (Budgets).

With `find … lowest expr` or `highest expr`, the result keeps only the solutions with the lowest or highest value of `expr`, ties included in the usual order.

`repeat` carries one value forward. With `for` it takes one step per item and always ends; over an empty domain it gives the start value. With `until` it tests the condition on the start value before any step, and ends with the first value that meets it, or when the step budget runs out.

Without `lowest`, `search` explores states level by level from the start, using the list of next states the program gives. It keeps every state it has seen, compared by full printed form, and never revisits one, so `(d: 1 km)` and `(d: 1000 m)` are two states. It tests the goal on each state when it takes the state from its frontier, the start state first. The first state that meets the goal is therefore reached by a shortest sequence of moves. If every reachable state has been seen and none meets the goal, the answer is that no sequence exists, with exhaustive evidence.

With `lowest expr`, `search` explores states in rising order of `expr`, computed from each state, and among equal values in the order they were found, so the first state that meets the goal ends the sequence with the lowest value. It keeps the states it has seen and tests the goal in the same way as plain `search`. `expr` must never go down along a move; if it does, the error is `invalid_argument`. This is how a puzzle that asks for the least total time or cost is solved.

#### The algebra engine

The algebra engine proposes candidates. The interpreter checks every solution against the original relation and multiplies factors back to verify the identity.

| Operation | Found by | Verified by |
| --- | --- | --- |
| `solve` | The methods in the table below | Substituting each solution into the original equation |
| `differentiate` | The standard rules | Nothing further; the rules are exact |
| `expand`, `simplify` | Reduction to canonical form, in the core | Canonical forms match exactly when the formulas are equal |
| `factor` | A factoring algorithm | Multiplying the factors back together |
| `partial_fractions` | Polynomial division and modular inverses | Recombining the terms and checking the rational identity |

The core provides formula arithmetic, `expand`, `simplify` and verification. The `verilang_core::math` module implements solving, polynomial transformations, differentiation and estimation. A derivative or an enclosure relies on the installed engine.

#### Exact solving

`solve` uses exact algebra and covers a stated set of equation kinds. A kind is added to this table only when the method can say whether it has found every solution.

| Equation kind | Method | "No other solutions" |
| --- | --- | --- |
| Linear, one unknown | Rearrangement over exact numbers | Always established |
| Linear in the unknown, with symbols around it | Collect the unknown and divide by what multiplies it | Always; the answer states the condition that the divisor is not zero |
| Linear system | Elimination | Always: one solution, none, or a family with its free unknowns named |
| Inequality in one unknown | Solve the matching equation, then test each interval between the break points: its roots, the zeros of every denominator (never in the answer) and the points where an absolute value changes sign | When every break point is found exactly, checked with the exact real-root count; the answer is a set of intervals |
| Absolute values | Split into cases at each point where an absolute value changes sign | Always |
| Polynomial in one unknown, degree 2 | Quadratic formula, with square roots kept exact | Always |
| Unknown in a denominator | Multiply through, solve the resulting polynomial, discard values that make a denominator zero | As for the resulting polynomial |
| Unknown under a square root | Square, solve the resulting polynomial, and let the substitution check remove false roots | As for the resulting polynomial |
| Exponential with an exact answer, such as `2^x = 32` | Compare powers of the same base | Always, when the method applies |
| Polynomial in one unknown, higher degree | Rational roots, isolated with Sturm counts, then factoring and the quadratic formula on what remains | The number of real roots is always counted exactly. `solved, complete` when all are found in exact form; `solved, partial` when some are; `unknown` when none is |
| Quadratic in the unknown, with symbols around it | Quadratic formula on formulas | Always; the answer states its conditions |
| Equations where one is linear in an unknown with a numeric coefficient | Substitute that unknown into the others, repeated while it applies, then solve the resulting polynomial | As for the resulting polynomial |
| Anything else | None | The answer is `unknown`, and the evidence line reads `unknown; no exact method applies, try estimate` |  |

A problem whose unknowns are whole numbers in a stated range is written with `find`, not `solve`.

Every solution is substituted back into the equation as the program wrote it, without reducing it first, by the interpreter before it is reported. A zero denominator there rejects the candidate, and the values the interpreter rejects are listed in the evidence line. An answer in intervals is checked by substituting every endpoint into the matching equation (an endpoint where a denominator is zero must lie outside the answer) and testing one point inside every interval and every gap; that no endpoint is missing rests on the method. A solving method can therefore miss solutions, but it cannot report a wrong one.

#### Formulas

A formula is an expression that contains symbols. It is an ordinary value: it can be named, returned, compared and handed to `solve`.

- A symbol is declared with `symbol`, or is the variable named after `for` (see Checker). An undeclared name is still an error, so a misspelt name never becomes a symbol by accident.
- Polynomials and fractions of polynomials have one canonical form: expanded, with terms by falling total degree, reduced. Two such formulas are equal exactly when their canonical forms match, so `check` on them is a real test of identity.
- Other formulas, such as those containing `sin`, are only tidied: constants are folded and zeros and ones removed. When `check` cannot decide whether two of them are equal, it records `unknown`. Wherever else a condition must be decided, such as in `if` or `where`, an undecided comparison is the error `cannot_decide`.
- `solve` rearranges an equation in which the unknown appears to the first power, whatever symbols surround it. The answer carries every condition it depends on, such as a divisor not being zero.
- `differentiate` applies the standard rules: sums, products, quotients, powers, the chain rule, and the known derivatives of `sin`, `cos`, `exp` and `log`. The result is exact, and its evidence is `computed`.
- `with` replaces a symbol by a value and gives a formula. A formula is accepted where a number is needed once it has no symbols left; if it still has one, the error is `symbols_left`. Order comparisons such as `<` on a formula with symbols are the same error.
- See the [language reference](language-reference.md) for transformations and their limits.

#### Estimating

`estimate` is the only way to get a numerical approximation. For an equation, a range is required.

- It scans the range for places where the two sides of the equation change order, and narrows in on each until the requested digits are fixed.
- Functions are evaluated with guaranteed error bounds, using exact fractions internally. `sin`, `cos`, `exp`, `log` and `sqrt` can be used inside `estimate` from milestone 2.
- Digits are truncated towards zero, never rounded, so every printed digit is a digit of the true value. The engine first tries to evaluate the expression exactly (exact arithmetic, exact square roots, `exp(log(r)) = r` and `log(exp(r)) = r`, `log` of a fraction that factors quickly as a combination of logs of primes, so `log(8) / log(2)` is 3, and `sin` and `cos` at whole multiples of `pi / 6` and `pi / 4`); an exact value is printed with its N digits. Otherwise it computes bounds at increasing working precisions, up to N + 40 digits after the point, and prints only when both bounds truncate to the same N-digit value; if they never do, the error is `cannot_estimate`. The implementation guide, section 7 (`verilang_core::math`), gives the precisions. A value that truncates to zero prints without a sign: `0.000000`.
- A root is reported only where both sides of the equation have defined bounds over the whole of the final interval. A change of order across a point where a side is undefined, such as `1 / x` at 0, is not a root and is skipped.
- For a polynomial, the interpreter counts distinct real roots in the range so the evidence can say whether all were found.
- For other equations, a scan can miss a root where two sides touch or roots are very close. The evidence says that other roots are possible.
- `solve` never turns into `estimate` by itself. When `solve` answers `unknown` it names `estimate` as the next thing to try, and the model decides.

### Prove

`prove` is part of the interpreter, in `verilang-core`, and does not need `verilang_core::math`; the implementation guide, section 6.8 "Prove", gives its module.

- The methods are tried in the order of the table under Proving. Counterexample search spends at most a tenth of the step budget; the others count their steps against the same budget.
- A method gives `refuted` only when the whole claim is false at a value of its domain, and shows that value, as the rules under Proving say. A method that does not apply, or applies but cannot establish the claim otherwise, gives no verdict and leaves no trace, and the next is tried.
- The verdict is recorded on its own prove line. `proved` is the strongest evidence kind; `refuted` is not combined with the others, as set out under Evidence.

### Host and tool interface

The host is the program that embeds Veri, usually the one that runs the model.

- The host declares tools with a name, typed parameters, a result type and a one-line description. The declarations are data: the same list can be printed for whoever writes the program, and is enforced by the checker.
- The host can declare units, with the text of a `unit` statement without its keyword, such as `dozen = 12 apples`. Host units can be used in tool signatures.
- Arguments are checked before a call leaves the interpreter, and the returned value is checked against the declared result type.
- A failed call is an ordinary error that names the tool.
- Every call is logged with its arguments and result, and the log is returned with the answer.
- The host may supply a clock: a function that gives the current moment, to the whole second, with its offset from UTC. A run calls it at most once, on its first `today()` or `now()`, and the reading is returned with the answer. Without one, those calls are the error `no_clock`.
- The host sets the budgets: steps, memory, number of tool calls, call depth and the digits of a number.

### Grammar and formatter

Two outputs keep programs regular. Both are generated from the tables the parser itself uses, so they cannot drift from the implementation.

- **The grammar** (`veri grammar`) is the grammar in GBNF, the form used to restrict generated text; `--ebnf` prints it in W3C EBNF and `--textmate` as a TextMate grammar. It documents the language, drives the syntax highlighting of the VS Code extension, and is tested by sampling: any text the grammar generates must parse. A host can also use it to restrict generated text to valid programs.
- **The formatter** (`veri format`) rewrites any program into the one canonical layout, keeping its comments and blank lines.

## Implementation constraints

The toolchain is written in stable Rust using only the standard library. It ships as a library that a host embeds, an optional mathematics library on top of it, and one command-line binary, `veri`, built on both.

### Rules

- Stable Rust only. No nightly features.
- No third-party crates anywhere in the workspace.
- `unsafe` needs a written justification in review.
- The mathematics library is installed by the host at run time, with one call on the session. A host that does not install `verilang_core::math` stays under 2 MB, and a size check in the build confirms it.
- The libraries never open a file. Only the command-line crate may. Nothing in the workspace starts a process or opens a socket.

### What zero dependencies means we write ourselves

| Need | Used by |
| --- | --- |
| Arbitrary-size whole numbers and exact fractions | Interpreter |
| Elementary functions with guaranteed error bounds | `estimate` |
| Unicode character data for text functions | Interpreter |
| JSON writer | Result output |
| Command-line argument parsing | Command-line tool |

Each is small and well specified. Tests use Rust's built-in test harness.

### Workspace layout

| Crate | Contents | May depend on |
| --- | --- | --- |
| `verilang-core` | Numbers, syntax, values, formulas and their exact checks, checker, interpreter, search, prove, host and library interface | Nothing |
| `verilang-cli` | The `veri` command-line tool | `verilang-core` |

The library includes an optional math engine in `src/math`. The host installs it with `Session::install_math`. The implementation guide lists the module boundaries.

### Embedding

A host creates a session, declares its tools and units, and runs program text. The sketch below shows the intended shape of the library interface.

```rust
let mut session = verilang_core::Session::new(verilang_core::Limits {
    steps: 1_000_000,
    memory_bytes: 64 << 20,
    tool_calls: 32,
    depth: 10_000,
    number_digits: 100_000,
});
session.install_math(verilang_math::engine());   // solve, estimate, differentiate; optional
session.declare_tool("price(item: Text) gives Number", "current unit price", price_fn)?;
session.declare_unit("dozen = 12 apples")?;
session.set_clock(clock_fn);                     // what today() and now() read; optional

let result = session.run(program_text);
// result.answer, result.checks, result.proves, result.evidence, result.tool_log, result.clock, result.error
let reply_for_model = result.to_text();   // the compact form shown in this document
```

The limits in the sketch are the defaults of `veri run` and of the corpus runner. The flags `--steps`, `--memory`, `--tool-calls`, `--depth` and `--digits` change them.

### Performance targets

These are targets. The team measures the start-up and size targets, and a `count` over one million cases, at milestone 1, and the `find` target at milestone 2, and either meets them or proposes new numbers with a reason. The performance cases run with the step budget set to 100 000 000. The targets do not gate a release.

| Measure | Target |
| --- | --- |
| Create a session and run a ten-line program | Under 1 millisecond |
| A `find` over one million cases with simple conditions | Under 1 second |
| Size of a host program that does not install `verilang_core::math` | Under 2 MB |

### Command-line surface

| Command | Does | Milestone |
| --- | --- | --- |
| `veri run <file>` | Run a program and print its result. The limit flags change the budgets. `--setup <file>` loads limits and whether the mathematics library is installed; from milestone 3 it also declares tools and their canned results, for tests, and may fix the clock. `--offset <hours>` shows the system clock at an offset from UTC, 0 by default, and `--now <moment>` fixes the clock | 1 |
| `veri run --json <file>` | Run a program and print its result in the typed JSON form | 1 |
| `veri check <file>` | Parse and check a program without running it; print `ok` or the one error, and exit with 0 or 1 | 3 |
| `veri format <file>` | Rewrite the file in place in the canonical layout. `veri format -` reads standard input and writes standard output; `veri format --check <file>` writes nothing and exits with 1 if the file is not canonical. On a parse error it prints the error, exits with 1 and leaves the file unchanged | 3 |
| `veri grammar` | Print the grammar as GBNF; `--ebnf` prints W3C EBNF, `--textmate` the TextMate grammar and `--model` the GBNF profile for generation | 3 |
| `veri` | Interactive prompt. It keeps the text entered so far and runs it again with each new line | 3 |

`veri` installs the mathematics library by default; a `.setup` file turns it off with the line `without math`. `veri run`, `veri check` and the interactive prompt give the program the system clock unless a flag or a setup file says otherwise; output.md section 7, "Command-line behaviour", gives the rules.

### Testing

| Component | Test |
| --- | --- |
| Interpreter and library | A suite of puzzle, arithmetic and text questions with known answers, including every example in this document whose milestone or stage has been delivered |
| Numbers, JSON | Published test vectors; the same inputs compared against a second implementation |
| Search, solve and estimate | Generated equations and puzzles with known solution sets; every reported solution substituted back; estimated digits compared with a high-precision reference; state puzzles with known shortest sequences |
| Prove | The agreed list of claims for milestone 4, each with its expected verdict and, for `proved`, its method; every counterexample reported by `refuted` evaluated again |
| Parser, printer and grammar | Print, then parse, on every example of a delivered milestone: the tree, comments included, must not change. Text sampled from the exported grammar must always parse |
| Errors | A stored copy of every error message, so that wording changes are deliberate |

## Milestones

Work proceeds in a decision milestone, four delivery milestones and algebra, each with a test that decides whether it is done.

| # | Milestone | Delivers | Done when | Needs |
| --- | --- | --- | --- | --- |
| 0 | Decisions | The repository skeleton and the tables as data | The four companion documents, grammar.md, units.md, library.md and output.md, are accepted | Nothing |
| 1 | Core evaluator | `verilang-core` without search, solve and `prove`, but with `count`, `all` and `some` over a single binder (a range, list, set, text or finite type), with their walk, narrowing by a linear comparison and by an equality or inequality, the classification of parts and the size check; the evidence kinds `computed` and `exhaustive`, and the combining of kinds; definitions that remember their results; `tally`; `veri run`, the JSON writer and `veri run --json`; the library interface | The question suite gives the known answers, including the `counting-letters`, `following-the-money` and `counting-stairs` programs; the start-up and size targets and a `count` over one million cases are measured | 0 |
| 2 | Search and estimate | `find`, and `count`, `all` and `some` over several variables, with narrowing extended to several binders and narrowing by `distinct`; `lowest` and `highest`; `search`, including ordered search; `estimate` with error bounds, with `sin`, `cos`, `exp`, `log` and `sqrt` inside it; the evidence kind `estimated` | Benchmark sets of logic puzzles and state puzzles give the known answers, including the `logic-puzzle`, `send-more-money`, `sequence-of-moves`, `cheapest-sequence` and `highest-product` programs; every digit `estimate` prints matches a reference; the `find` target is measured | 1 |
| 3 | Host kit and tooling | Tool declarations and the call log; the evidence kind `observed`; `veri check`; `veri grammar`, `veri format`; the interactive prompt; the VS Code extension | The `chain-of-tool-calls` program runs and returns a correct call log; text sampled from the exported grammar always parses; formatting any example and parsing the result gives the same tree; the VS Code extension highlights, formats, shows errors and runs a file | 2 |
| 4 | Prove | `prove` with counterexample search and the proof methods, including cases of a remainder over several variables, sign of terms, and conditions on remainders; the evidence kinds `proved` and `refuted` | An agreed list of claims of each kind gives `proved` with the right method, including the `prove-odd-square`, `prove-odd-sum` and `prove-square-at-least` programs; false claims give `refuted` with their counterexample, and claims outside the methods give `unknown` | 2, Algebra |

### Algebra

The algebra engine has one corpus covering formulas, transformations, solutions and evidence.

| Area | Features | Acceptance checks | Depends on |
| --- | --- | --- | --- |
| Algebra | Formulas, symbolic constants, exact radicals, differentiation, verified solutions, factoring, partial fractions, root counts | Substitution into original equations, multiplication of factors, and independent counts for generated polynomials | 1, 2 |

### Releases

The 0.3.0 release covers milestones 0 to 4 and algebra. See the [release roadmap](roadmap.md).

Effort estimates are not included. The team sizes each milestone after reading this document.

## Risks and open questions

The largest risk is that the algebra engine has no natural finish line. No open question blocks the repository skeleton.

### Risks

| Risk | Why it matters | Mitigation |
| --- | --- | --- |
| "Source of truth" is overstated | A computed answer is only as right as the interpreter, and a tool result only as right as the tool | Evidence on every answer; a `proved` verdict always names its method; numbers and text functions tested against a second implementation |
| Unbounded algebra scope | New methods can crowd out correctness work | The [supported operations](language-reference.md) have dedicated cases and explicit [limits](limitations.md) |
| `estimate` misses a root | A numerical scan cannot see a root where the two sides touch without crossing | The evidence line says so. For polynomials the roots are counted exactly first |
| An estimate is read as exact | A model could report six digits as if they were the whole truth | A separate keyword and a separate evidence label; `solve` never falls back to `estimate` |
| Search blows up | A puzzle with many unknowns or many states has too much to enumerate | Narrowing of the values each binder can still take; conditions tested as early as possible; a size check when a condition gives nothing to cut with; `search` never revisits a state; a refusal that tells the model to narrow the problem |
| Limited proof methods | A claim outside them is `unknown` | Each proof names its method. The corpus includes linear integer implications and counterexamples |
| Zero-dependency cost | Exact arithmetic, bounded function evaluation and Unicode handling are easy to get subtly wrong | Published test vectors; comparison with a second implementation |
| Formula handling grows without limit | Simplifying and comparing general formulas has no natural stopping point | One canonical form for polynomials and their fractions only; other formulas are just tidied; an undecided comparison answers unknown |

### Decisions

- [x] A proof corpus covering the supported methods including [bounded linear integer reasoning](limitations.md).
- [x] MIT OR Apache-2.0.

## Glossary

| Term | Meaning |
| --- | --- |
| Core | The part of the language a model writes day to day: values, conditions, search, solving and tool calls |
| Host | The program that embeds Veri, usually the one that runs the model |
| Tool | A function the host provides and a program may call |
| Evidence | The label on an answer that says how it was established and what it rests on |
| Budget | The limit on steps, memory, tool calls, call depth and the digits of a number for one program, set by the host |
| Checker | The component that resolves names and checks simple types before a program runs |
| Claim | A condition stated for every value of its variables' domains, given to `prove` |
| Decision method | One of the fixed procedures `prove` tries in order; each applies to claims of a stated shape, and gives `proved`, `refuted` or no verdict |
| Canonical form | The one form of a polynomial or fraction of polynomials; two such formulas are equal exactly when their canonical forms match |
| Symbol | A name declared to stand for itself, with no value yet |
| Formula | An expression that contains symbols, held and returned as a value |

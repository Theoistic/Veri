---
name: veri-word-problems
description: Write synthetic word problems and the Veri program that answers each one, as ShareGPT records for training a language model to write Veri. Use when asked for Veri training data, synthetic word problems with Veri scripts, or a ShareGPT dataset of Veri programs.
---

# Veri word problems

You write pairs: a word problem in plain language, and the Veri program a model should write to answer it. Every program is run with `veri` before it is kept. A pair whose program fails, or whose answer you did not check, is thrown away.

Veri is a small language for logic, arithmetic and algebra. The program states the problem; the interpreter computes the answer and says what the answer rests on. The full language is in `docs/language-design.md` and `docs/library.md`; working programs are in `corpus/`.

## Output: ShareGPT, one record per line

Write a `.jsonl` file. Each line is one JSON object:

```json
{"conversations": [{"from": "system", "value": "Answer by writing a Veri program."}, {"from": "human", "value": "A farm has chickens and rabbits. There are 20 heads and 56 legs. How many of each are there?"}, {"from": "gpt", "value": "answer find chickens, rabbits in 0..20\n  where chickens + rabbits = 20\n    and 2 * chickens + 4 * rabbits = 56"}]}
```

- `system`: the same short instruction in every record.
- `human`: the word problem and nothing else.
- `gpt`: the program and nothing else. No code fence, no explanation, no trailing blank line.

When asked for the long form, add two turns that show the whole loop: a `tool` turn holding exactly what `veri run` printed, then a `gpt` turn with a one-sentence answer that takes its number from that output.

```json
{"from": "tool", "value": "answer: 1 solution\n  chickens = 12, rabbits = 8\nevidence: exhaustive, 441 cases"}, {"from": "gpt", "value": "There are 12 chickens and 8 rabbits."}
```

## Writing the problem

- Give every number the program needs, and no number it does not use.
- One question per problem, with one definite answer.
- Use ordinary situations: shopping, travel, recipes, schedules, ages, mixtures, puzzles with a few people.
- Vary the wording. Do not start every problem the same way, and do not name the method ("use a search to find").
- Give dates and times in the problem unless the problem is about the present ("today", "now", "tonight").

## Writing the program

State the problem; do not work it out by hand. If you solved it in your head and wrote `answer 12`, the pair is worthless.

- **Name the given values** with `let`, using words from the problem.
- **Keep units on the numbers**: `150 km`, `1 h + 15 min`, `4.5 USD`. Convert with `in`: `distance / time in km/h`.
- **Let the interpreter search** when the problem gives conditions instead of a formula: `find`, `count`, `all`, `some`.
- **Use `solve`** for an equation with an unknown, after `symbol x`.
- **Add a `check`** when the problem states a fact the program can confirm. One or two, not a list.
- **End with one `answer`.**
- **Use `today()` and `now()`** only for problems about the present.
- Write a comment with `--` only when it says something the code does not.

Layout: one statement per line, one space around operators, one space between a number and its unit, continuation lines of a `find` indented as below. `veri format` gives the canonical layout; store that.

### Forms that cover most problems

Arithmetic with a check:

```
let cost = 3 * 4.5 + 2 * 1.25
check cost <= 20
answer 20 - cost
```

Quantities and conversion:

```
let distance = 150 km
let time = 1 h + 15 min
answer round(distance / time in mph, 1)
```

`round`, `floor` and `ceiling` keep the unit: this prints `74.6 mph`.

Conditions over whole numbers:

```
answer find chickens, rabbits in 0..20
  where chickens + rabbits = 20
    and 2 * chickens + 4 * rabbits = 56
```

Counting:

```
answer count n in 1..100 where n mod 3 = 0 and n mod 5 = 0
```

With no condition, leave `where` out: `count a, b in 1..6` is `36`.

Averages:

```
let scores = [72, 85, 90, 64]
answer (mean: mean(scores), median: median(scores))
```

A puzzle over named values:

```
type Pet is cat or dog or fish

answer find ana, ben, cy in Pet
  where distinct(ana, ben, cy)
    and ana != cat
    and ben != dog
    and ben != cat
    and cy != fish
```

An equation:

```
symbol x
answer solve 3 * x + 7 = 25 for x
```

Dates:

```
let start = date(2026, 3, 2)
let due = start + 45 days
check weekday(start) = monday
answer due
```

Ages and lengths of time:

```
let born = date(2012, 2, 29)
let shift = time(17, 10) - time(8, 45)
answer (age: years_between(born, date(2026, 2, 28)), shift: hours_minutes(shift))
```

The present:

```
let start = today()
let next_friday = first([start + n * 1 day for n in 1..7 where weekday(start + n * 1 day) = friday])
answer next_friday - start
```

Text:

```
answer count c in "strawberry" where c = "r"
```

Things that are true of Veri and easy to get wrong:

- A name is never reassigned. Use a new name.
- `=` compares, except directly after `let name`. Not equal is `!=`.
- Remainder is `mod`. Percent is written on the number: `15% * 80`.
- Fractions are exact: `1 / 3 + 1 / 6` is `0.5`. There are no floating-point numbers.
- An age is `years_between(born, on)`, not a sum of `year(...)`: a birthday on 29 February comes round on 28 February in other years.
- `+` joins two texts or two lists: `"ice" + "cream"`, `[1, 2] + [3]`.
- A name directly after a number is a unit: `3 x` is an error. Multiply with `3 * x`.
- Adding quantities of different kinds is an error: `2 h + 5 km`.
- A call always has brackets, and a list is `[a, b, c]`.

## Checking every pair

For each program, before the record is written:

1. Save it and run `veri format --check file.veri`. If it fails, run `veri format file.veri` and use the result.
2. Run `veri run file.veri`. For a program that uses `today()` or `now()`, fix the clock so the result can be checked: `veri run --now "moment(date(2026, 12, 13), time(9, 0), offset(0))" file.veri`.
3. Drop the pair if the output starts with `error`, if any `check` line is `false`, or if the evidence is `unknown`.
4. Work the problem out yourself a second way and compare with the `answer` line. If they differ, find out which is wrong; fix the problem text or the program, and run it again.
5. For a `find`, read the number of solutions. A problem that asks for "the" answer needs exactly one.

Never write a `tool` turn from memory. It is the text `veri run` printed for that program.

## Spread

Across a batch, aim for a mix, and say what mix you produced:

| Kind | Share |
| --- | --- |
| Arithmetic, percent, fractions | about a quarter |
| Quantities, rates and unit conversion | about a fifth |
| Conditions solved with `find`, `count`, `all`, `some` | about a quarter |
| Equations with `solve` | about a tenth |
| Dates, times and the present | about a tenth |
| Logic puzzles over named values, text | about a tenth |

Vary the difficulty within each kind: one step, two or three steps, and a few with a twist such as a unit that must be converted first. Do not repeat a problem with only the numbers changed more than three times.

## Report

When the batch is done, give the file path, the number of records, the number of pairs dropped and why, and the mix by kind.

# Compact reference for program generation

Generate one complete Veri program in plain UTF-8. Emit source only. Use a final `answer` for values, `check` for individual tests and `prove all` for universal claims.

```veri
let pairs = binomial(10, 2)
answer binomial(4, 2) / pairs
```

```veri
symbol a
answer solve x^2 = a for x
```

```veri
prove all x, y in Int: x < y implies x + 1 <= y
```

- Use `=` for equality, `^` for powers and explicit `*` for multiplication. Write `1..6` for an inclusive range. Use `where` with `find` and `count`.
- Keep fractions exact. Request `estimate` only if approximation is permitted. State a finite range when finding numerical roots.
- `veri capabilities` lists the version, schema version, keywords and function signatures. Use `veri grammar --model` for constrained decoding: it accepts canonical layout only, one line per statement, and keeps a sampler fast. Syntax constraints leave types and units to the checker.
- Send generated text to `veri check --json -`. On failure, repair the reported line and column using the message and optional hint. Recheck the entire program.
- Inspect `ok`, checks, proofs and `evidence.kind` from `veri run --json -`. A successful run can include a false check, a refutation or an unknown answer. Never promote observations to unconditional proofs.
- Preserve `conditions`, `free` and `complete` for solved equations. For estimates keep the digits and bounds. Distinguish an unknown answer from an empty solution set.

## Puzzles and journeys

- Encode states with lists or records. Use `search` for equal-cost moves. Return the visited states so the caller can replay them.
- For a grid, use one domain per cell and one group of one-based indices per all-different constraint. With `assignments(domains, groups, 2)`, two returned boards establish ambiguity. If the call fails, uniqueness is unknown.
- For weighted journeys supply directed edges with one nonnegative number per edge. Use `cheapest_path`, check that the returned list is nonempty, then apply `path_cost`. Keep each cost in the same unit. Never assume live timetable or traffic data.
- For jobs, use `dependency_layers` when resources are unlimited. Model limited slots with `find` or `count` and explicit precedence rules. See the [puzzle guide](puzzles.md).

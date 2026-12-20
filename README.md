# Veri 0.3.0

Veri is a small language for exact computation, search and proof. Each program returns an answer with evidence. It can also tell you that no exact method applies.

```veri
answer solve sqrt(x + 3) = x - 3 for x
```

```text
answer: x = 6
evidence: solved, complete, checked by substitution (x = 1 rejected)
```

Squaring the equation introduces a second candidate. Veri substitutes both values into the original equation and reports which one it rejected.

## Reasoning puzzles

Try the [interactive collection](https://theoistic.github.io/Veri/#puzzles) or run the [33 Veri programs](examples/puzzles/) locally. Replay the [Tower of Hanoi](examples/puzzles/hanoi.veri), check [Sudoku](examples/puzzles/sudoku.veri) for uniqueness or compare the [shortest](examples/puzzles/route.veri) and [fastest](examples/puzzles/fastest.veri) roads.

The [puzzle guide](docs/puzzles.md) explains the constraints and search strategies. The runtime supplies general operations for grids, assignments and graphs in a separate [algorithms module](crates/verilang-core/src/library/algorithms/). Puzzle rules stay in Veri.

## Run from source

Install Rust through rustup. The repository pins the toolchain. The interpreter and CLI use no third-party Rust crates.

```sh
cargo build --release --locked
cargo run --release --locked -- run examples/puzzles/hanoi.veri
cargo run --release --locked -- run examples/quartic.veri
cargo run --release --locked -- run --json examples/draw.veri
cargo test --workspace --locked
```

Use `cargo install --locked --path crates/verilang-cli` for a local `veri` command. Run `veri` for the interactive prompt or `veri --help` for all commands.

## What's in 0.3.0

- Quantities may carry an exact constant: with `r = 3 m`, `pi * r^2` is `pi * 9 m^2`. `estimate` takes quantities and prints the unit.
- `find`, `count` and `some` narrow with comparisons of products such as `x * y = 36`, and `find … lowest` skips branches that cannot beat the best solution so far.
- A `define` may recurse 10,000 calls deep by default, and a long chain of operators no longer hits the nesting limit.
- `factor` splits off rational roots of any size. `solve` handles more inequalities and systems, and `prove` covers sums of squares and wider linear and remainder shapes.
- Sets, map keys, `unique` and `distinct` no longer count two forms of one value as two: `distinct(pi, sqrt(pi^2))` is `unknown`, as `pi = sqrt(pi^2)` is.
- The library adds `mean`, `median`, `years_between`, `hours_minutes` and units for energy, power, pressure and data.
- The [release notes](docs/release-notes.md) list every change and what to check when moving from 0.2.0. The [0.3.0 roadmap](docs/roadmap.md) tracks delivery and remaining validation, including the [model evaluation](evaluation/README.md).

## Guides

| Goal | Start here |
| --- | --- |
| Run a first program | [Quickstart](docs/quickstart.md) and [examples](examples/) |
| Write Veri | [Language reference](docs/language-reference.md), [library](docs/library.md), [units](docs/units.md) |
| Understand results | [Limitations](docs/limitations.md), [output](docs/output.md), [JSON schema v1](docs/result.schema.json) |
| Generate programs | [Model reference](docs/model-reference.md), [grammar](docs/grammar.md), [GBNF](grammar/veri.gbnf) |
| Build a host | [Embedding](docs/embedding.md) and [VS Code extension](veri-vscode/README.md) |
| Contribute | [Language design](docs/language-design.md) and [implementation guide](docs/implementation-guide.md) |

Veri is licensed under either the [MIT licence](LICENSE-MIT) or the [Apache License, Version 2.0](LICENSE-APACHE), at your choice.

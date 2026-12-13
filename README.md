# Veri

*A lightweight language for logic, reasoning and exact computation, designed to be written by language models.*

A small language that a language model writes and an interpreter runs, so that answers on logic, arithmetic and algebra rest on computation and not on recall.

The interpreter is written in Rust, in two crates under `crates/`: the core library, which includes the mathematics, and the `veri` command-line tool. `cargo build --release` builds `veri`, and `veri run program.veri` runs a program and prints its answer and evidence; `veri check` checks a program without running it, `veri format` lays it out, `veri grammar` prints the grammar for constrained decoding, and `veri` alone opens an interactive session. `cargo test` runs the unit tests and every corpus case under `corpus/`.

Start with the documents:

- [docs/language-design.md](docs/language-design.md): what the language is and why.
- [docs/grammar.md](docs/grammar.md): the formal grammar.
- [docs/units.md](docs/units.md): the built-in units and their exact sizes.
- [docs/library.md](docs/library.md): every built-in function and its behaviour.
- [docs/output.md](docs/output.md): how results, values and errors are printed.
- [docs/implementation-guide.md](docs/implementation-guide.md): repository layout, crate contents, interfaces between crates, rules, testing and the work plan.

Veri is licensed under either the [MIT licence](LICENSE-MIT) or the [Apache License, Version 2.0](LICENSE-APACHE), at your choice.

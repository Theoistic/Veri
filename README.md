# Veri

*A lightweight language for logic, reasoning and exact computation, designed to be written by language models.*

A small language that a language model writes and an interpreter runs, so that answers on logic, arithmetic and algebra rest on computation and not on recall.

The interpreter is being built in Rust, in three crates under `crates/`. So far there is the workspace and the language's tables as data (milestone 0); nothing runs a program yet. `cargo test` is the only command a developer needs.

Start with the documents:

- [docs/language-design.md](docs/language-design.md): what the language is and why.
- [docs/grammar.md](docs/grammar.md): the formal grammar.
- [docs/units.md](docs/units.md): the built-in units and their exact sizes.
- [docs/library.md](docs/library.md): every built-in function and its behaviour.
- [docs/output.md](docs/output.md): how results, values and errors are printed.
- [docs/implementation-guide.md](docs/implementation-guide.md): repository layout, crate contents, interfaces between crates, rules, testing and the work plan.

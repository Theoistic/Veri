# Veri 0.2.0 roadmap

This roadmap covers the features and verification for **0.2.0**. See the [release notes](release-notes.md) for migration guidance.

| Area | 0.2.0 work | Acceptance evidence |
| --- | --- | --- |
| Correctness | Preserve formula domains through function calls and solved families. Keep error and refutation distinct. Track observed proofs and avoid replaying finite tool calls. Reparse formatter output before writing. | Session, evaluator, CLI and corpus regressions |
| Algebra | One [algebra corpus](../corpus/algebra). Polynomial factoring, partial fractions, Sturm counts, symbolic quadratics, higher-degree solutions, two-equation elimination, scaled exponentials, exact constants and radicals. | Multiply back, verify substitutions, compare counts with constructed roots and test missed numerical roots. See [limitations](limitations.md). |
| Reasoning | Linear integer implications, exact counting, permutations, combinations, factorials, binomial coefficients and exact finite probability | Independent proof reference, generated examples and finite outcome tests |
| Graphs and puzzles | Exact weighted routes, A*, bidirectional paths, reachability, cycles, prerequisite closure, topological order, parallel layers, matching, propagation and minimum-domain branching | [Graph guide](graphs.md), all 512 directed graphs on three nodes, independent weighted closure comparisons and 400 overlapping domain problems checked against enumeration |
| Host and CLI | Help, version, stdin, structured diagnostics, capabilities, persistent JSON Lines and [schema v1](result.schema.json) | CLI and stream tests, malformed requests, fresh runs, solved and estimated evidence |
| Documentation | [Quickstart](quickstart.md), [language](language-reference.md), [model](model-reference.md), [embedding](embedding.md), examples, limits and updated design documents | Runnable examples, linked references and documentation table tests |
| Website | [33 reasoning puzzles](puzzles.md), editable clues and costs, solution playback, 16 general examples and a searchable manual | WASM regressions for each example, board legality, unique and ambiguous grids, route changes, phone and desktop review |
| Tooling | VS Code diagnostics, stale edit protection, generated grammars and browser WASI host | TypeScript build and packaged VSIX verified in a fresh editor profile with format on save, diagnostics, clearing and the run command |
| Performance and packaging | Compact host, offline workspace packaging and [CI](../.github/workflows/ci.yml) | Local Windows compact host 1,853,952 bytes. All 12 release performance tests passed. Both packaged Rust crates rebuilt in an isolated Cargo home. |
| Evaluation | [Reference and model results](evaluation.md) | 102 public questions, 20 separate pilot questions, two models across four modes, recorded outputs and repair metrics |

## Release checks

- [x] Check the local Windows release build, packaged crates, editor extension and browser examples.
- [x] Compare equivalent puzzle encodings. Report reference checks separately from small-model results.
- [x] Prepare [release notes](release-notes.md) and document changes to public interfaces.

Follow the [hosted checks](https://github.com/Theoistic/Veri/actions/workflows/ci.yml) and [release workflow](https://github.com/Theoistic/Veri/actions/workflows/release.yml) for cross-platform results, archives and crate publication.

The arithmetic pilot is too small for broad claims about model reliability. Full-language constrained generation exceeded the local timeout. See [evaluation](evaluation.md) before making performance claims.

## Compatibility

`partial_fractions` is a reserved word. New library names can conflict with user-defined functions. The public Rust enums `Delivery` and `WordClass` now use `Algebra`. Exhaustive matches over proof methods need `Method::Linear`. Proof records include `observed`. The JSON interface adds optional evidence fields, and polynomial estimate text can now state exact root counts. Existing custom math engines may keep the default unsupported implementations of the two transformation methods.

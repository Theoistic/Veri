# Veri 0.2.0 release notes

December 14, 2026

## Highlights

- [Reasoning puzzles](puzzles.md) include 33 executable examples with an editable playground. Explore the Tower of Hanoi, Sudoku, chess problems, journeys and resource schedules. The website builds the examples directly from the repository.
- [Graph operations](graphs.md) include exact nonnegative weighted paths, consistent-heuristic A*, bidirectional search, path costs, cycle detection, prerequisite closure and parallel layers.
- General [library](library.md) operations support grids, matrices and bounded all-different assignments. Matching propagation, forward checking and branching on the smallest remaining domain support overlapping constraints.
- Algebra adds factoring, partial fractions, exact real-root counts, symbolic quadratics, higher-degree solutions, two-equation elimination, scaled exponentials, constants and radicals. Proofs support linear integer implications. Counting, combinatorics and finite probability use exact arithmetic.
- The CLI adds stdin, structured diagnostics, capability discovery and persistent JSON Lines. The browser runs locally with WebAssembly. The VS Code extension uses structured locations and skips stale edits.

## Correctness fixes

Function calls and solution families retain excluded inputs. Failed evaluation stays distinct from a refutation. Observed proofs retain provenance. Finite tool calls avoid replay. The formatter preserves unary minus and checks reparsing before writing. Generated GBNF quotes empty productions.

## Migration

- Use `Algebra` in exhaustive matches on `Delivery` and `WordClass`. Handle `Method::Linear` when matching proof methods. Proof records include `observed`.
- `partial_fractions` is reserved. Check user-defined names against the [function table](library.md), including `blocks`, `assignments`, `reshape`, `transpose`, `flatten`, `matmul`, `bidirectional_path`, `cheapest_path`, `astar_path` and `path_cost`.
- JSON schema v1 includes optional evidence fields. A polynomial estimate can include an exact root count. Consumers should inspect the structured evidence instead of matching human-readable output.
- Custom math engines may retain the default unsupported implementations of the two transformation methods.
- Rebuild the browser interpreter, manual and puzzle catalog together using the [local build instructions](embedding.md#local-browser-build).

## Validation and limits

See [measurements](evaluation.md), [limits](limitations.md) and the [release checklist](roadmap.md). Local Windows verification does not cover the hosted operating-system matrix. See the [release workflow](https://github.com/Theoistic/Veri/actions/workflows/release.yml) for platform builds and publication status.

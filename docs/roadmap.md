# Veri 0.3.0 roadmap

This roadmap covers the features and verification for **0.3.0**. See the [release notes](release-notes.md) for migration guidance.

| Area | 0.3.0 work | Acceptance evidence |
| --- | --- | --- |
| Correctness | Inputs that gave a wrong result under 0.2.0 are now errors. `simplify` and `expand` keep excluded values. Failing methods give no verdict instead of a wrong one. | Corpus regressions. 15,019 recorded programs print the same as under 0.2.0. |
| Quantities | A quantity may carry an exact constant. `estimate`, rounding, order, sums and conversion work on such quantities. | Generated expressions compared with independent high-precision values. Every printed form reads back as the same value. |
| Search | Narrowing with comparisons of products. A bound for `find … lowest` and `highest`. Memory release in the fewest-values-first walk. Optional `where`. | Generated programs compared with plain enumeration and with the previous build. An independent slow walk gives the same output and step counts. |
| Limits | Default call depth of 10,000 behind the stack guard. Long operator chains read as one flat node. Large values remembered while they live. | Every recursive path stops cleanly on a 1 MB thread. Chains of 100,000 terms. The corpus read with forced flat chains prints the same. Remembering switched on and off gives the same output. |
| Algebra and proof | `factor` and `partial_fractions` split off rational roots. `solve` handles more inequalities and systems. `prove` adds sums of squares and wider linear and remainder shapes. | Multiply back, verify substitutions, search for counterexamples. See [limitations](limitations.md). |
| Library and CLI | `mean`, `median`, `position`, `years_between`, `months_between`, `hours_minutes`, `solution`, new units, `veri grammar --model`, `veri batch` flags and `--no-clock` | Documentation table tests and CLI snapshots |
| Documentation | Language, library, units, output, limits and design documents follow the changes | Runnable examples, linked references and documentation table tests |
| Website | Browser interpreter, manual and puzzle catalog rebuilt from the repository | The site check passes for 33 puzzles, 16 examples and 17 chapters, and the playground was run in a desktop browser. No phone review. |
| Tooling | VS Code extension version 0.3.0 | Not yet packaged or checked in a fresh editor profile |
| Performance and packaging | Release performance tests and the compact host | All 13 release performance tests passed. The local Windows compact host is 2,537,984 bytes, over the 2 MB target; it was 1,853,952 bytes in 0.2.0. Crates not yet packaged. |
| Evaluation | [Reference and model results](evaluation.md), and a timing of constrained decoding in llama.cpp | 102 public questions and 20 pilot questions match. The model grammar decodes; the full grammar does not start within the time limit. |

## Release checks

- [x] Check the local Windows release build: format, lints, tests and performance tests.
- [x] Compare recorded programs with their 0.2.0 output.
- [x] Prepare [release notes](release-notes.md) and document changes to public interfaces.
- [ ] Package the VS Code extension and check it in a fresh editor profile.
- [ ] Package both crates in an isolated Cargo home.
- [ ] Bring the compact host back under the 2 MB target, or set a new target.

Follow the [hosted checks](https://github.com/Theoistic/Veri/actions/workflows/ci.yml) and [release workflow](https://github.com/Theoistic/Veri/actions/workflows/release.yml) for cross-platform results, archives and crate publication.

The arithmetic pilot is too small for broad claims about model reliability. Constrained generation with the full grammar is too slow to use; the model grammar is the one to use. See [evaluation](evaluation.md) before making performance claims.

## Compatibility

The [release notes](release-notes.md) list what a program or a host must check when moving from 0.2.0: reserved names, the few outputs that changed, the new JSON fields, the default call depth and the new enum variants.

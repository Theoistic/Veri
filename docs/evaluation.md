# Evaluation and benchmarks

## Reference answers

All **102 public questions** and **20 separate arithmetic pilot questions** matched their expected answers and evidence kinds with the local 0.3.0 release interpreter. These checks run authored Veri programs. They measure the interpreter and fixtures. They do not establish model accuracy.

## Equivalent puzzle programs

The [comparison script](../evaluation/puzzles.py) checks the same solutions in two representations. For Sudoku it compares all 81 digits and requires one board from both methods. For Hanoi it compares every state. Local Windows medians cover five fresh CLI processes per case, including startup and JSON output. The step limit for this comparison was 20 million. The normal limit is one million.

| Input | Representation | Steps | Median ms |
| --- | --- | ---: | ---: |
| Sudoku | Individual variables and distinct constraints | 1,655 | 17.74 |
| Sudoku | Domains and index groups | 3,927 | 13.61 |
| Hard Sudoku | Individual variables and distinct constraints | 252,581 | 34.97 |
| Hard Sudoku | Domains and index groups | 112,902 | 16.00 |
| Four disks | Shortest move search | 26,819 | 18.25 |
| Four disks | Disk move counts | 1,601 | 13.71 |
| Five disks | Shortest move search | 113,975 | 35.70 |
| Five disks | Disk move counts | 3,898 | 21.96 |

Both hard Sudoku programs now fit the default budget; under 0.2.0 the one with individual variables needed 4,168,538 steps. The direct Hanoi program exploits the three-peg recurrence and still produces an exponential number of states. Execution steps are interpreter accounting units. Wall time varies by platform and load.

## Local model pilot

Two small SmolLM2 Instruct models each attempted the same 20 arithmetic word problems in four modes. The score requires a bare integer for direct answers. For example, an explanation containing the correct distance and a unit does not satisfy the requested output format. Python accepts a bounded arithmetic expression interpreted by a small syntax-tree evaluator. Veri requires a runnable answer with the expected evidence. Constrained decoding uses the [arithmetic subset](../evaluation/arithmetic.gbnf).

| Model | Mode | First / 20 | Final / 20 | Fixed / retried | Final wrong | Check errors | Median tokens | Median ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 135M | Direct | 0 | 1 | 1 / 15 | 19 | 0 | 19.5 | 291.75 |
| 135M | Python expression | 0 | 0 | 0 / 18 | 20 | 0 | 23 | 387.65 |
| 135M | Veri | 0 | 0 | 0 / 10 | 16 | 4 | 15 | 241.10 |
| 135M | Constrained Veri | 2 | 2 | 0 / 1 | 17 | 1 | 8 | 161.80 |
| 360M | Direct | 0 | 0 | 0 / 11 | 20 | 0 | 10 | 625.85 |
| 360M | Python expression | 2 | 2 | 0 / 12 | 18 | 0 | 24 | 868.80 |
| 360M | Veri | 2 | 2 | 0 / 2 | 18 | 0 | 8 | 401.25 |
| 360M | Constrained Veri | 4 | 4 | 0 / 0 | 16 | 0 | 8 | 382.35 |

Every mode has 20 recorded outputs per model. No attempt was missing or classified as unknown. Wrong includes invalid direct responses and invalid Python expressions. Each retry used format feedback only. Median generated tokens and local request times include retries. Times include the Python expression conversion where applicable and exclude separate CLI validation and scoring.

**The best result was 4/20.** This pilot shows how often these small models fail to express the question or follow the response format. With one seed, a small sample, strict formatting and different output languages, it cannot establish a general advantage over direct answers or Python. It does not measure generation of full puzzle solutions or of programs in the full language. The next section times constrained decoding with the grammars of the full language.

## Constrained decoding speed

`veri grammar --model` gives a grammar for canonical layout only, one line per statement. `veri grammar` gives the full grammar with free spacing and comments. Both were timed in llama.cpp on one machine, with all layers of each model on an RTX 4070: four prompts, three rounds each, at most 200 tokens, temperature zero.

| Model | Constraint | Median tokens per second | Range | Median seconds to first token |
| --- | --- | ---: | ---: | ---: |
| LFM2.5 230M, Q4_0 | None | 674 | 573 to 751 | 0.02 |
| LFM2.5 230M, Q4_0 | Model grammar | 159 | 20 to 443 | 0.03 |
| LFM2.5 1.2B Instruct, Q8_0 | None | 234 | 225 to 251 | 0.01 |
| LFM2.5 1.2B Instruct, Q8_0 | Model grammar | 103 | 76 to 139 | 0.04 |

**The model grammar decodes at between a quarter and a half of the unconstrained speed. The full grammar is not usable:** it produced no token within 180 seconds, on four of four prompts with the smaller model and on the one prompt tried with the larger. The low end of the range for the smaller model comes from outputs of 13 tokens, where the start of the request dominates.

These models were not trained on Veri, and none of the 24 constrained outputs passed `veri check`: a grammar keeps the syntax valid, but names, types and units are left to the checker. The timing says nothing about accuracy.

See the [protocol and recorded outputs](../evaluation/README.md) for exact commands, generation settings and model hashes.

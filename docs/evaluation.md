# Evaluation and benchmarks

## Reference answers

All **102 public questions** and **20 separate arithmetic pilot questions** matched their expected answers and evidence kinds with the local 0.2.0 release interpreter. These checks run authored Veri programs. They measure the interpreter and fixtures. They do not establish model accuracy.

## Equivalent puzzle programs

The [comparison script](../evaluation/puzzles.py) checks the same solutions in two representations. For Sudoku it compares all 81 digits and requires one board from both methods. For Hanoi it compares every state. Local Windows medians cover five fresh CLI processes per case, including startup and JSON output. The step limit for this comparison was 20 million. The normal limit is one million.

| Input | Representation | Steps | Median ms |
| --- | --- | ---: | ---: |
| Sudoku | Individual variables and distinct constraints | 6,450 | 14.64 |
| Sudoku | Domains and index groups | 3,926 | 10.68 |
| Hard Sudoku | Individual variables and distinct constraints | 4,168,538 | 141.73 |
| Hard Sudoku | Domains and index groups | 112,901 | 12.76 |
| Four disks | Shortest move search | 38,319 | 11.02 |
| Four disks | Disk move counts | 1,601 | 10.72 |
| Five disks | Shortest move search | 177,735 | 20.62 |
| Five disks | Disk move counts | 3,898 | 11.16 |

The hard Sudoku fits the default budget with grouped constraints. The direct Hanoi program exploits the three-peg recurrence and still produces an exponential number of states. Execution steps are interpreter accounting units. Wall time varies by platform and load.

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

**The best result was 4/20.** This pilot shows how often these small models fail to express the question or follow the response format. With one seed, a small sample, strict formatting and different output languages, it cannot establish a general advantage over direct answers or Python. It does not measure generation of full puzzle solutions. A separate full-grammar generation attempt exceeded the local 45-second timeout. Full-language constrained decoding still needs performance work and broader evaluation.

See the [protocol and recorded outputs](../evaluation/README.md) for exact commands, generation settings and model hashes.

# Evaluation protocol for 0.2.0

The 102 public questions are a small integration benchmark. They cover exact numbers, units, counting, probability, graph paths, algebra and proof. Run from the repository root with Python 3.10 or later.

```sh
cargo build --locked --release
python evaluation/score.py --reference
python -m unittest discover -s evaluation
python evaluation/score.py --questions
python evaluation/score.py --predictions attempts.jsonl
```

The local Windows reference run returned **102/102** matching answers and evidence kinds. See [benchmarks](../docs/evaluation.md) for separate model scores and equivalent puzzle programs.

## Collect a comparison

Use just the output of `--questions` as the common task set. Hold model revision, decoding parameters, order, seed and generation budget fixed. Use one JSONL file per model and seed. Record the environment and instructions alongside it. The public cases are useful for integration tests. Reserve separate unseen questions for claims about generalisation.

| Mode | What to put in `output` |
| --- | --- |
| `direct` | Model's final answer in the requested format |
| `python` | Final answer already obtained in an isolated Python environment |
| `veri` | Source generated using the [model reference](../docs/model-reference.md) |
| `grammar` | Source under the same instruction with [GBNF](../grammar/veri.gbnf) constrained decoding |

```json
{"id":"decimal","mode":"veri","output":"answer 0.1 +","repair":"answer 0.1 + 0.2","tokens":18,"latency_ms":230}
```

Allow one repair after a diagnostic, without showing the expected answer. Record total generated tokens and end-to-end latency for both attempts together if available. The scorer checks and runs only Veri source. It treats Python results as text. It reports first and final counts, repairs, missing responses, wrong answers, unsupported evidence, partial results, unknowns, check errors, runtime errors and timeouts. Divide by the full question count for accuracy. Median token and latency values include sample counts.

The scorer uses exact text after trimming outer whitespace. This penalises equivalent answers in a different format. Review failures and hard-coded answers before interpreting a comparison. Correct final text alone cannot demonstrate that a model reasoned correctly.

## Reproduce the arithmetic pilot

Use Python 3.10 or later and a release build. The pilot has 20 separate prompts. The predictions in [results](results/) came from llama.cpp b13264 on Windows with the following bartowski GGUF files.

| Model | SHA-256 |
| --- | --- |
| SmolLM2-135M-Instruct-Q4_K_M.gguf | `2e8040ceae7815abe0dcb3540b9995eaa1fa0d2ca9e797d0a635ae4433c68c2d` |
| SmolLM2-360M-Instruct-Q4_K_M.gguf | `2fa3f013dcdd7b99f9b237717fa0b12d75bbb89984cc1274be1471a465bac9c2` |

Start a local server with one model at a time. Use the corresponding model filename in place of MODEL.gguf. Write to a fresh output file for each model.

```sh
llama-server -m MODEL.gguf --host 127.0.0.1 --port 8080 -np 1 -c 768 -t 4 --no-warmup --no-webui
```

```sh
python evaluation/score.py --cases evaluation/pilot.jsonl --questions > questions.jsonl
python evaluation/compare.py questions.jsonl attempts.jsonl --repair
python evaluation/score.py --cases evaluation/pilot.jsonl --predictions attempts.jsonl
```

The [runner](compare.py) uses ChatML with one example, seed 42, temperature zero, a 48-token limit per attempt, no prompt caching and a newline stop. It retries only invalid integer format, invalid arithmetic syntax or evaluation, and invalid or nonnumeric Veri results. It has no answer key. The Python mode interprets numeric literals and bounded arithmetic operators in an AST. It never runs arbitrary generated code. The constrained mode uses [arithmetic.gbnf](arithmetic.gbnf). The full grammar was too slow for this run.

Rescore both recorded runs without a model, check the reference programs and compare equivalent puzzle formulations with the following commands.

```sh
python evaluation/score.py --cases evaluation/pilot.jsonl --predictions evaluation/results/smol135.jsonl
python evaluation/score.py --cases evaluation/pilot.jsonl --predictions evaluation/results/smol360.jsonl
python evaluation/score.py --cases evaluation/pilot.jsonl --reference
python evaluation/puzzles.py
```

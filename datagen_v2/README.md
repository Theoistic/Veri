# datagen_v2

Computational and reasoning conversations for training a small model to answer with Veri. Multi-turn, ShareGPT, written locally. 671 problem families in 31 kinds: sums, ages, money, travel, units, dates, clocks, directions, schedules, counting and chances, number puzzles, algebra, symbolic algebra, claims to prove or refute, geometry, statistics, sets, pasted tables, rates, yes/no decisions, trick riddles, logic puzzles, if/then reasoning, grid puzzles, games and plans, and questions about the user's own documents. In two kinds the user also says how to reply: `instructions` (a form to keep: "just the number", "in capitals", "as JSON", "from now on ...") and `branching` (a reply that depends on the result: "reply "over" if it is above 50, otherwise "under"").

- `families/*.py` draw each problem: the question in many wordings, the Veri program, the answer worked out in Python, the reply, follow-up questions.
- Veri runs every program. A problem is kept only when Veri prints the answer the family worked out.
- In the `lookup` families the answer stands in the user's documents: the program searches them (`answer lookup("X200 warranty")`), and the reply says what the passages say, says that they do not say it, or goes on to a second program with the number it read. The documents are invented (`families/lookup_worlds.py`, `worlds_*.py`: 84 sorts, drawn afresh each time), and a check holds every fact in a reply to a passage that was printed. The results are those of Bantam's runtime, to the letter: its `lookup` gives at most three passages, the best first, and the same errors.
- Where the user says how the reply must look, every reply is checked against rules (`core.RULES`), and the record keeps them in `spec.rules`.
- A local model behind llama.cpp's server rewords a share of the opening questions and nothing else. A rewording that fails a check is replaced by the family's own wording.

```sh
cargo build --release --locked
python datagen_v2/gen.py check                       # every family against Veri: answers, sentence frames, sums done in the head
python datagen_v2/gen.py sample --count 5 --no-llm   # read a few
python datagen_v2/gen.py run --name big --count 300000 --model path/to/LFM3-Q4_K_M.gguf
python datagen_v2/gen.py stats --name big
python datagen_v2/gen.py lint --name big             # faults in a finished set, by family, with examples
```

`run` uses the server at `--url` (default `http://127.0.0.1:8091`), or starts `llama-server` with `--model` when none answers there. It can be stopped and run again. `--reword` is the share of opening questions the model rewords (default 0.3), in the kinds where that is safe; `--no-llm` writes the families' own wordings only, at a few hundred conversations a second. The set is `data/generated/<name>/scripts.jsonl`. `KIND_WEIGHTS` in `core.py` sets how often each kind opens a conversation.

`lint` reads a finished set for wording faults, replies that break what the user asked for, replies that say a number Veri did not print, and follow-ups whose program uses a number that nobody gave and nothing printed. Its patterns are wide, so read the examples it prints.

The header of `gen.py` gives the record format, and `core.py` says how to write a family. After adding or changing one, run `check --file <name>`. It must end with three lines: every family agrees with Veri, none is thin (too few sentence frames), and every reply says only what was said or printed. The last is the strict look for sums done in the head: `says` counts replies with a number that is in neither the question, the program nor the result, and `brings` counts follow-ups whose program holds such a number.

## Levels

A small model cannot learn to write a long search. Every exchange has a level, 1 to 5 (`nano`, `small`, `medium`, `large`, `full`), read from its program alone: how long it is and what it uses. `core.py` gives the rule (above `LEVELS`) and its tests. A conversation has the level of its hardest exchange, and a record says it in `spec.level`.

```sh
python datagen_v2/gen.py run --name level1_nano --count 400000 --no-llm --level 1 --seed 101
```

`--level` writes a set of that level only: the families' problems of that level, and the freely worded items of that level that are not held out for testing (a fifth of the set at most, an item about 20 times in a set of 400,000). A model of a given size is trained on the sets up to its own level. `stats` reads every record's level again from its text and says so when a record claims another.

## Freely worded questions (`free.py`, `free/*.txt`)

The families make many questions from few sentence patterns. The 10,283 items in `free/` are the other way round: each is a question of its own, as people type them (pay, shopping, kitchen, dates, travel, school, chance and logic, lists, and 350 pieces of plain talk that need no program), and only its numbers and names are drawn afresh. Every draw runs through Veri and is held against an answer worked out in Python. The header of `free.py` gives the format.

```sh
python datagen_v2/free.py check                 # every item, several draws of each
python datagen_v2/free.py run --name free       # scripts.jsonl, and test.jsonl of the items kept out of it (`Item.held`)
```

## Corrections and user challenges

A family opts into changing an input by setting `Problem.correct` to a function of the random generator. Capture the original facts in the function. Return a new `Problem` whose `ask` names the changed quantity, whose program is rebuilt from the revised facts, and whose `expect` is calculated independently in Python. Keep dependent values consistent and check bounds such as stock, capacity and age. The original problem stays unchanged. Do not search for digits in rendered programs. Families without a callback can still explain an answer, answer a different question or ask for clarification.

`gen.corrected` checks the revision, its available numbers and its level. `gen.check_exchange` checks generated replies. Challenges can use an alternative verified program, an explanation or a request for clarification. A stop ends the conversation. The assistant's original answer is verified, so these conversations teach handling a changed input and responding to doubt. They do not demonstrate recovery from an incorrect assistant program.

## Rebuilding the five R3 sets

Run from this folder with the original R2 files and the matching evaluation inputs available. Choose an empty staging directory outside the training data. Allow each command to finish before the next one. The commands below use PowerShell.

```powershell
$base = (Resolve-Path ../../AweMod/work/runs/text-448x20-nano).Path
$stage = Join-Path $env:TEMP ("veri-r3-" + [guid]::NewGuid())
python -B -X utf8 -m unittest test_corrections -v
foreach ($level in 1..5) {
    python -B -X utf8 rebuild.py $level --inputs "$base/in" --out $stage
    if ($LASTEXITCODE) { throw "Rebuild failed at level $level" }
}
python -B -X utf8 audit_r3.py $stage --inputs "$base/in" --bantam "$base/bin/bantam.exe"
if ($LASTEXITCODE) { throw "Audit failed" }
Get-ChildItem $stage -Directory | ForEach-Object {
    python -B -X utf8 publish_r3.py $_.FullName
    if ($LASTEXITCODE) { throw "Publication failed" }
}
```

The rebuild replaces entire conversations containing a check, a contrast follow-up or a held-out item. The exclusion scan uses held-out item IDs and opening questions from dev300, F4 and G4 after lowercasing and collapsing whitespace. Paraphrases can still overlap. Unaffected R2 lines are copied byte for byte. Regenerated lines use the 301 to 305 ID prefixes. A separate question can set the required difficulty of a conversation containing a simpler correction.

Keep `regenerated.jsonl` and `indices.txt` in staging. Only `scripts.jsonl` from each published folder is training data. The audit compares the release with R2, checks uniqueness within each level and runs Bantam on the regenerated conversations. Document lookups run with their fixtures during generation and are counted separately by the standalone checker. Publication checks the audited file digest, cleans redundant user acknowledgements and singular day wording without changing any numbers, programs or interpreter results, checks uniqueness again, writes a manifest and refuses to overwrite an existing release.


For the higher levels an optional local helper avoids starting the CLI for each document fixture. Build `veri_stream.rs` with the same `verilang_cli` release library used for generation. Supply the matching library path for your machine. A fresh interpreter session is created for each input. The published format and the independent Bantam check stay the same.

```powershell
$deps = (Resolve-Path ../target/release/deps).Path
$rlib = Get-ChildItem $deps -Filter 'libverilang_cli-*.rlib' | Sort-Object LastWriteTime -Descending | Select-Object -First 1
rustc --edition=2024 veri_stream.rs -o "$stage-veri.exe" --extern "verilang_cli=$($rlib.FullName)" -L "dependency=$deps" -C opt-level=1 -C lto=thin
# Use in place of the rebuild command for this level
python -B -X utf8 stream_rebuild.py "$stage-veri.exe" $level "$base/in" $stage
```

Run `python -B -X utf8 audit_corrections.py path/to/scripts.jsonl` to verify the final numeric corrections. It compares the serialized program inputs before and after each correction against independent checks for the 11 supported families.

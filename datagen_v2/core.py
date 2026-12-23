"""What a problem family is, and what every family shares: the registry, Veri, word pools and number formats.

A family is a function that draws one problem: the question in plain words, the Veri program that answers it, the
answer Veri must print, and the sentence the assistant says. The numbers are drawn in Python, so the family works the
answer out a second way (`expect`), and `gen.py` keeps a problem only when Veri prints that same answer.

    @family("ages")
    def age_at_birth(rng):
        a, b = people(rng, 2)
        x = rng.randint(4, 40); y = x + rng.randint(1, 12)
        return Problem(
            ask=spin(rng, f"<{a} is {x} and {b} is {y}|{b} is {y} and {a} is {x}>. "
                          f"<How old|What age> was {b} when {a} was born?"),
            program=f"answer {y} - {x}",
            expect=str(y - x),
            say=[f"{b} was {y - x} when {a} was born.", f"{b} was {y - x}."],
        )

A set of hundreds of thousands of conversations needs every family to be asked in many ways. `spin` writes them:
"<a|b|c>" in a text is one of a, b, c, drawn afresh each time, and alternatives nest. Vary the order of the facts,
the sentence form (a statement and a question, one "if" sentence, the question first, a request), who tells it
(I, we, a named person, a thing) and the words, never the facts. `gen.py check` counts the sentence frames a family
produces (`frame`) and marks a family that produces few.
"""

from __future__ import annotations

import functools
import json
import os
import random
import re
import subprocess
import tempfile
from dataclasses import dataclass, field
from fractions import Fraction
from pathlib import Path
from typing import Callable

HERE = Path(__file__).resolve().parent
VERI_EXE = Path(os.environ.get("VERI_EXE", HERE.parent / "target" / "release" / "veri.exe"))
MAX_RESULT_CHARS = 600   # the runtime's cut of a result
MAX_LOOKUP_CHARS = 3000  # the same for a program that looked something up; its evidence line is always kept
MAX_PROGRAM_CHARS = 600  # a program in a reply is short
MAX_PASSAGE_CHARS = 700  # the runtime cuts documents into passages of at most 160 tokens
MAX_PASSAGES = 3         # and a lookup gives the best three
# why the runtime could not search, as the model reads it ("tool lookup failed: ..")
LOOKUP_ERRORS = ("there are no documents to search", "the documents could not be searched",
                 "no room is left to read what was found")
NO_CLOCK = re.compile(r"\b(today|now)\s*\(")  # the runtime gives Veri no clock: dates come from the user


@dataclass
class Problem:
    """One question and its answer.

    ask      the question, in two or more plain wordings that mean exactly the same; one is drawn, and the local model
             may reword it. Every number the program uses is in it as digits, and no other number is.
    program  the Veri source; the last line is `answer ...`. A claim about every integer is one `prove all ...` line
             and no answer; its `expect` is "proved", or "refuted n = 0" with the case Veri reports.
    expect   what Veri prints after "answer: ", worked out in Python and not copied from a run. A `find` answer is
             its solution ("c = 12, r = 8"; several joined with "; "), without the "1 solution" line.
    say      the assistant's sentence after the result, in one or more wordings. Its numbers come from the result.
    follow   follow-up questions: functions of rng that give a Problem whose `ask` leans on this one ("And if he
             were 20?", "What is that in miles?"). Its program is complete on its own. It is asked straight after
             this question and nowhere else; what may follow it is its own `follow`.
    clarify  (ask with one number left out, the assistant's short question back, the user's reply that gives it).
    keep     words a rewording must still contain, beside the numbers and the names (found automatically).
    also     numbers the reply says that are in neither the question nor the result as printed: the "1." and "2."
             of a numbered list, or another form of the result ("2 hours and 30 minutes" for `150 min`). Keep it
             rare. A reply says what Veri printed: when it shows working or a count, the program prints that too
             (`answer (cost: cost, change: 50 - cost)`), and `gen.py lint` counts the replies that do not.
    obey     when the question says how the reply must look ("just the number", "in capitals", "reply \"over\" if
             it is above 50"): the rules every wording of `say` follows, as `obeys` reads them. Such a reply is
             given with no words before the program.
    holds    the question says how to reply "from now on": only this problem's follow-ups may come after it, each
             with its own `obey` and `holds`, and the conversation ends when there is none.

    A program can search the user's documents with `lookup("a few words")`, which gives a list of passages:
    docs     what the documents give for each query a program of this problem asks: {query: [passages, the best one
             first]}, [] when nothing matches. One of LOOKUP_ERRORS in place of the dict when they cannot be searched.
    first    programs run before `program` in the same reply, in order: the lookups whose passages must be read before
             the sum can be written. An item is a program, or (program, the words said after its result).
    fact     what the reply takes from the passages, letter for letter ("24 months", "Edda Quill"): each must stand in
             a passage that was printed and in every wording of `say`.
    absent   when the documents do not answer the question: the texts that would; no passage may hold one.

    When the user looks at an answer again (the step `check` of gen.py), a family that knows more helps:
    explain    how the answer comes about, in words, in one or more wordings ("It is 70% full, so 70% of the 600
               litres are in it."). Its numbers stand in the program or the result. Said when the user asks how the
               answer was reached, or calls it wrong.
    other_way  a second program for the same answer, written another way (`answer 600 * 70 / 100` beside
               `answer 600 * 70%`). Veri must print the same answer for both, and it brings no number of its own.
               Run when the user doubts the answer.
    correct    optional family function of rng returning a new Problem. Its ask states exactly which input
               changed, and its program, expect and say are rebuilt from the revised facts. Never infer
               editable inputs by searching a rendered program. Without this function no number is edited.
    meant      what the user may have wanted instead, when they say they were misunderstood: functions of rng that
               give a Problem whose `ask` is that question with the facts left out ("How much more can it hold?").
    """
    ask: list[str]
    program: str
    expect: str
    say: list[str]
    follow: list[Callable[[random.Random], "Problem"]] = field(default_factory=list)
    explain: list[str] = field(default_factory=list)
    other_way: str = ""
    meant: list[Callable[[random.Random], "Problem"]] = field(default_factory=list)
    clarify: tuple[str, str, str] | None = None
    keep: list[str] = field(default_factory=list)
    also: list = field(default_factory=list)
    obey: list = field(default_factory=list)
    holds: bool = False
    docs: dict | str | None = None
    first: list = field(default_factory=list)
    fact: list[str] = field(default_factory=list)
    absent: list[str] = field(default_factory=list)
    kind: str = ""
    family: str = ""
    correct: Callable[[random.Random], "Problem"] | None = None


FAMILIES: dict[str, list[tuple[str, float, Callable[[random.Random], Problem]]]] = {}  # kind -> (name, weight, fn)
# how often each kind opens a conversation; a kind not listed counts 1
KIND_WEIGHTS = {"arithmetic": 10, "ages": 5, "everyday": 9, "money": 11, "travel": 9, "units": 8, "dates_times": 8,
                "counting": 7, "numbers": 6, "algebra": 6, "logic": 10, "planning": 6, "geometry": 5, "text": 3,
                "riddles": 9, "grids": 5, "games": 3, "sets": 4, "statistics": 5, "tables": 5, "decisions": 8,
                "rates": 6, "symbolic": 4, "claims": 3, "directions": 5, "clocks": 5, "schedules": 4,
                "conditionals": 10, "branching": 8, "instructions": 12, "lookup": 24, "contrast": 9}
# the kinds whose questions say how the reply must look: every opening problem there has rules in `obey`
FORMAT_KINDS = {"branching", "instructions"}


def family(kind: str, weight: float = 1.0):
    """Register a family under a kind. The weight is its share within the kind."""
    def wrap(fn):
        @functools.wraps(fn)
        def made(rng):
            return _stamp(fn(rng), kind, fn.__name__)
        FAMILIES.setdefault(kind, []).append((fn.__name__, weight, made))
        return made
    return wrap


def _stamp(p: Problem, kind: str, name: str) -> Problem:
    p.kind, p.family = p.kind or kind, p.family or name
    p.ask = [one(a) for a in ([p.ask] if isinstance(p.ask, str) else p.ask)]
    p.say = [one(a) for a in ([p.say] if isinstance(p.say, str) else p.say)]
    p.explain = [one(a) for a in ([p.explain] if isinstance(p.explain, str) else p.explain)]
    p.follow = [(lambda r, f=f: _stamp(f(r), kind, name)) for f in p.follow]
    if p.correct is not None:
        p.correct = (lambda r, f=p.correct: _stamp(f(r), kind, name))
    p.meant = [(lambda r, f=f: _stamp(f(r), kind, name)) for f in p.meant]
    return p


def draw(rng: random.Random, kind: str | None = None, name: str | None = None, file: str | None = None) -> Problem:
    """One problem, drawn by weight: of a kind first, then of a family within it. `kind`, `name` and `file` (the
    module a family is written in) narrow the choice."""
    fams = {k: [f for f in fs if name in (None, f[0]) and file in (None, f[2].__module__)]
            for k, fs in FAMILIES.items() if kind in (None, k)}
    kinds = sorted(k for k, fs in fams.items() if fs)
    if not kinds:
        raise SystemExit(f"no family matches kind={kind} family={name} file={file}")
    k = rng.choices(kinds, [KIND_WEIGHTS.get(k, 1) for k in kinds])[0]
    return rng.choices(fams[k], [w for _, w, _ in fams[k]])[0][2](rng)


# ------------------------------------------------------------------------------------------------- Veri

@functools.lru_cache(maxsize=200_000)
def run_veri(program: str, setup: str = "") -> str:
    """What the runtime puts between <|result|> and <|/result|>: Veri's own text, cut at 600 characters. `setup` is
    the text of a Veri setup file, which declares `lookup` and what it gives (`result`)."""
    given = []
    if setup:
        with tempfile.NamedTemporaryFile("w", encoding="utf-8", newline="\n", suffix=".setup", delete=False) as f:
            f.write(setup)
        given = ["--setup", f.name]
    try:
        out = subprocess.run([str(VERI_EXE), "run", *given, "-"], input=program.strip(), capture_output=True, text=True,
                             encoding="utf-8", timeout=60)
    finally:
        if setup:
            os.unlink(f.name)
    text = (out.stdout.strip() or out.stderr.strip() or "error: the program could not be run").strip()
    if "lookup(" in program and setup:  # as the runtime cuts it (bantam-native's veri.rs): the evidence line stays
        body, _, last = text.rpartition("\n")
        if body and last.startswith("evidence: "):
            return (body[:MAX_LOOKUP_CHARS] + " ..." if len(body) > MAX_LOOKUP_CHARS else body) + "\n" + last
        return text[:MAX_LOOKUP_CHARS] + " ..." if len(text) > MAX_LOOKUP_CHARS else text
    return text[:MAX_RESULT_CHARS] + " ..." if len(text) > MAX_RESULT_CHARS else text


def text_value(s: str) -> str:
    """A text as Veri writes it, in quotes."""
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def listed(passages) -> str:
    """A list of passages as `answer lookup(..)` prints it: what `expect` is when the reply only reads them."""
    return "[" + ", ".join(text_value(p) for p in passages) + "]"


def result(program: str, docs=None) -> str:
    """What the runtime puts after a program whose `lookup` searches `docs` (`Problem.docs`)."""
    if docs is None:
        return run_veri(program)
    lines = ["tool lookup(query: Text) gives List of Text"]
    if isinstance(docs, dict):
        lines += [f"  {text_value(q)} -> {listed(found)}" for q, found in docs.items()]
    text = run_veri(program, "\n".join(lines) + "\n")
    return text if isinstance(docs, dict) else re.sub(r'(?m)no result given for ".*"$', docs, text)


def programs(p: Problem) -> list[tuple[str, str, str]]:
    """The programs of a reply in order, each with its result and the words said after it ("" after the last)."""
    steps = [(s, "") if isinstance(s, str) else tuple(s) for s in p.first] + [(p.program, "")]
    return [(prog.strip(), result(prog.strip(), p.docs), words) for prog, words in steps]


def printed(p: Problem) -> str:
    """All that stands in the conversation once a problem is answered, beside the question and the reply."""
    return " ".join(f"{prog} {text} {words}" for prog, text, words in programs(p))


# ------------------------------------------------------------------------------------------------- levels

# How much an exchange asks of the model that writes its program, so that a small model is trained on what it can
# learn. A set of level n holds the conversations whose hardest exchange is of level n; a model of that size is
# trained on the sets up to its own.
#   1 nano    one `answer` line of plain arithmetic, units, a date or a time, up to 14 tokens; talk with no program
#   2 small   up to 32 tokens: named values, a record, if/else, a comparison, a list with its sum; a number asked back
#   3 medium  up to 70 tokens, or a list read with `for` / `where`; one search of the user's documents
#   4 large   up to 140 tokens; a search, an equation, a proof, a function, a type or a loop in up to 60 tokens;
#             the documents searched and then a calculation
#   5 full    all that is longer
# and one level more (5 at most) where the user says how the reply must look.
LEVELS = ("nano", "small", "medium", "large", "full")
_LEVEL_TOKEN = re.compile(r'--[^\n]*|"[^"]*"|[A-Za-z_][A-Za-z_0-9]*|\d+(?:\.\d+)?|\.\.|[<>!]=|\S')
_HARD_WORDS = frozenset(
    "find solve prove some all distinct implies permutations subsets lowest highest estimate symbol expand "
    "differentiate assignments cheapest_path path reachable cycle define type repeat until search".split())
_NOT_PLAIN_WORDS = frozenset("let if for where and or not true false".split())
_NOT_PLAIN_MARKS = frozenset(("[", "<", ">", "=", "<=", ">=", "!=", ":"))


def program_size(program: str) -> tuple[int, set[str], list[str]]:
    """(tokens, the words outside texts and comments, the tokens). A text counts as one token; a comment's words count,
    for the model writes them too."""
    tokens, n, words = _LEVEL_TOKEN.findall(program), 0, set()
    for t in tokens:
        if t.startswith("--"):
            n += len(t.split()) - 1
        else:
            n += 1
            if t[0].isalpha() or t[0] == "_":
                words.add(t)
    return n, words, tokens


def program_level(program: str) -> int:
    n, words, tokens = program_size(program)
    if words & _HARD_WORDS:
        return 4 if n <= 60 else 5
    lines = sum(1 for x in program.split("\n") if x.strip() and not x[0].isspace() and not x.startswith("--"))
    plain = lines == 1 and not words & _NOT_PLAIN_WORDS and not any(t in _NOT_PLAIN_MARKS or t[0] == '"' for t in tokens)
    if plain and n <= 14:
        return 1
    if n <= 32 and not words & {"for", "where"}:
        return 2
    return 3 if n <= 70 else 4 if n <= 140 else 5


def turn_level(progs: list[str], rules: bool = False, asked_back: bool = False) -> int:
    """The level of one exchange: its programs in order, whether the user said how the reply must look, and whether
    the assistant first asked for a number that was missing."""
    if not progs:
        return 1
    level = max(program_level(p) for p in progs)
    if any("lookup(" in p for p in progs):
        level = max(level, 3 if len(progs) == 1 else 4)
    if asked_back:
        level = max(level, 2)
    return min(5, level + 1) if rules else level


def problem_level(p: Problem, asked_back: bool = False) -> int:
    progs = [(s if isinstance(s, str) else s[0]).strip() for s in p.first] + [p.program.strip()]
    return turn_level(progs, bool(p.obey), asked_back)


def by_step(rec: dict):
    """A finished record's exchanges in order: (step, family, rules, the user's turns, the assistant's turns). An
    exchange is one question and one reply, or two of each where the assistant first asked for a number that was
    missing ("+clarify"). The turns after the last step are the thanks."""
    spec, conv = rec["spec"], rec["conversations"][1:]
    rules, k = spec.get("rules") or [], 0
    for i, step in enumerate(spec["steps"]):
        part = conv[k:k + (4 if "+clarify" in step else 2)]
        k += len(part)
        yield (step, spec["families"][i], rules[i] if i < len(rules) else [],
               [c["value"] for c in part if c["from"] == "human"], [c["value"] for c in part if c["from"] == "gpt"])


def record_levels(rec: dict) -> list[int]:
    """The levels of a finished record's exchanges, read from its text alone: one for each exchange with a program."""
    def progs(turns):
        return [x.strip() for t in turns for x in re.findall(r"<\|veri\|>(.*?)<\|/veri\|>", t, re.S)]
    if "steps" not in rec["spec"]:  # a freely worded item: no rules, nothing asked back
        return [turn_level(p) for c in rec["conversations"] if c["from"] == "gpt" and (p := progs([c["value"]]))]
    return [turn_level(p, bool(rules), "+clarify" in step) for step, _, rules, _, replies in by_step(rec) if (p := progs(replies))]


# Programs at the edges of the levels. `gen.py check` runs these first.
LEVEL_TESTS = [
    (1, ["answer 7 * 8"], {}),
    (1, ["answer time(15, 20) + 140 mi / 35 mph"], {}),                       # 13 tokens
    (2, ["answer round(time(15, 20) + 140 mi / 35 mph, 1)"], {}),              # 18 tokens
    (2, ["answer 12 > 7"], {}),                                               # a comparison is not plain
    (2, ['answer if 3 > 2 then "a" else "b"'], {}),
    (2, ["let a = 4\nanswer a * 2"], {}),
    (2, ["answer (each: floor(34 / 10), left: 34 mod 10)"], {}),
    (2, ["answer sum([1, 2, 3])"], {}),
    (2, ['answer length("find all the distinct paths")'], {}),                # words in a text do not count
    (1, ["-- find it\nanswer 7 * 8"], {}),                                    # nor in a comment
    (3, ["let xs = [1, 2, 3]\nanswer count x in xs where x > 1"], {}),
    (2, ["answer " + " + ".join(["1"] * 16)], {}),                            # 32 tokens
    (3, ["answer " + " + ".join(["1"] * 17)], {}),                            # 34
    (3, ["answer " + " + ".join(["1"] * 35)], {}),                            # 70
    (4, ["answer " + " + ".join(["1"] * 36)], {}),                            # 72
    (4, ["answer " + " + ".join(["1"] * 70)], {}),                            # 140
    (5, ["answer " + " + ".join(["1"] * 71)], {}),                            # 142
    (4, ["answer solve 2 * x + 1 = 7 for x"], {}),
    (4, ["prove all n in Nat: n^2 >= n"], {}),
    (4, ["answer find a in 1..9 where " + " and ".join(["a > 0"] * 13)], {}),   # 60
    (5, ["answer find a in 1..9 where " + " and ".join(["a > 0"] * 14)], {}),   # 64
    (3, ['answer lookup("X200 warranty")'], {}),
    (4, ['answer lookup("X200 warranty")', "answer 24 / 12"], {}),
    (2, ["answer 7 * 8"], {"asked_back": True}),
    (2, ["answer 7 * 8"], {"rules": True}),
    (5, ["answer " + " + ".join(["1"] * 71)], {"rules": True}),
    (1, [], {}),
]


def level_failures() -> list[str]:
    """What the levels get wrong on their own tests: nothing, when they are sound."""
    return [f"level {got}, not {want}, for {progs!r} {how or ''}".rstrip()
            for want, progs, how in LEVEL_TESTS if (got := turn_level(progs, **how)) != want]


def answer_text(result: str) -> str | None:
    """What a result gives after "answer:", up to its evidence line; None when the program failed. A program that
    only proves gives its verdicts: "proved", or "refuted n = 0" with the case Veri found ("; " between several)."""
    lines = result.splitlines()
    k = next((i for i, l in enumerate(lines) if l.startswith("answer:")), None)
    if k is None:
        proofs = [m for l in lines if (m := re.match(r"prove \d+: (proved|refuted)\b(?:\s+fails at (.*))?", l))]
        return "; ".join(f"{m.group(1)} {m.group(2) or ''}".strip() for m in proofs) or None
    e = next((i for i in range(k + 1, len(lines)) if lines[i].startswith("evidence:")), len(lines))
    return " ".join([lines[k][len("answer:"):].strip()] + [l.strip() for l in lines[k + 1:e]]).strip()


NUMBER = re.compile(r"\d+(?:\.\d+)?(?:/\d+)?")
_PART = re.compile(r"-?" + NUMBER.pattern + r'|"[^"]*"|[A-Za-z_]+|≈|->')


def _parts(x: str) -> list:
    x = re.sub(r"^\s*\d+ solutions?\b", "", x.strip())
    return [Fraction(t) if re.fullmatch("-?" + NUMBER.pattern, t) else t for t in _PART.findall(x)]


def same_answer(expect: str, got: str) -> bool:
    """Veri's answer against the family's: the same words, texts and marks in the same order, and the same numbers
    exactly ("12.90" is "12.9", "1/2" is "0.5"). A `find` may leave out its "1 solution" line."""
    return _parts(expect) == _parts(got)


def verify(p: Problem, follow: bool = False) -> str:
    """"" when the problem's program runs and prints the answer the family worked out; otherwise what is wrong.
    The wordings of a follow-up may differ in what they repeat of the question before."""
    earlier = ""
    for prog, text, _ in programs(p):
        if len(prog) > MAX_PROGRAM_CHARS:
            return f"a program of {len(prog)} characters"
        if NO_CLOCK.search(prog) or "<|" in prog or "`" in prog:
            return "the program reads the clock or holds a mark"
        got = answer_text(text)
        if got is None and isinstance(p.docs, str) and text.endswith(f"tool lookup failed: {p.docs}"):
            got = "error: " + p.docs  # what such a problem expects
        if got is None:
            return "the program fails: " + " / ".join(text.splitlines()[:3])[:160]
        if "evidence: unknown" in text or re.search(r"^(check \d+: (false|unknown)|prove \d+: unknown)", text, re.M):
            return "a check is false or the answer is unknown: " + text[:120]
        earlier, before_last = earlier + " " + text, earlier
    if not same_answer(p.expect, got):
        return f"Veri answers {got[:80]!r}, the family expects {p.expect[:80]!r}"
    if why := _grounded(p, "" if follow else " ".join(p.ask) + before_last, earlier):
        return why
    if not p.ask or not p.say or any(not s.strip() for s in p.ask + p.say):
        return "no question or no reply"
    said = [numbers(s) for s in p.say]
    known = numbers(got) + numbers(p.ask[0]) + numbers(prog) + numbers(before_last) + [Fraction(str(n)) for n in p.also]
    known += [Fraction(int(a), int(b)) for a, b in re.findall(r"(\d+)/(\d+)", got) if int(b)]  # "1/6" said as 16.7%
    for s in said:
        if extra := [n for n in s if not any(_near(n, k) for k in known)]:
            return f"the reply says {extra}, which is in neither the question nor the result"
    for s in p.explain:
        if extra := [n for n in numbers(s) if n not in numbers(prog) + numbers(got)]:
            return f"the explanation says {extra}, which is in neither the program nor the result: {s[:70]!r}"
        if re.search(r"[<>{}|]", s):
            return f"the explanation holds a mark of its template: {s[:70]!r}"
    if p.other_way:
        way = p.other_way.strip()
        if way == prog or not same_answer(p.expect, answer_text(run_veri(way)) or ""):
            return f"the second way {way[:60]!r} is the program again, or answers {answer_text(run_veri(way))!r}, not {p.expect[:40]!r}"
        if new := program_numbers(way) - program_numbers(prog) - COMMON:
            return f"the second way brings {sorted(vnum(n) for n in new)}, which the program does not hold"
    for s in p.say:
        if why := obeys(s, p.obey):
            return f"the reply {s[:70]!r} {why}"
    if p.kind in FORMAT_KINDS and not follow and not p.obey:
        return "the question says how to reply, and the problem has no rule for the reply"
    return ""


def _grounded(p: Problem, given: str, shown: str) -> str:
    """"" when a problem with documents takes what it says from them; otherwise what is wrong. `given` is what stands
    before its last program ("" for a follow-up, whose conversation `gen.py check` knows), `shown` every result."""
    if p.docs is None:
        return "" if not (p.first or p.fact or p.absent or "lookup(" in p.program) else "a lookup without `docs`"
    if isinstance(p.docs, str):
        return "" if p.docs in LOOKUP_ERRORS else f"no such lookup error: {p.docs!r}"
    asked = set(queries(p))
    if asked != set(p.docs):
        return f"the programs ask {sorted(asked)}, and `docs` answers {sorted(p.docs)}"
    for found in p.docs.values():
        if len(found) > MAX_PASSAGES or len(set(found)) < len(found):
            return f"a lookup gives {len(found)} passages, or one twice"
        for t in found:
            if len(t) > MAX_PASSAGE_CHARS or t != " ".join(t.split()):
                return f"a passage is too long ({len(t)} characters), or has line ends or double spaces: {t[:60]!r}"
            if m := re.search(r"[<>{}|]|[a-z][.?!][A-Z]|(?<![.]{2})[.?!] [a-z]", t):
                return f"a passage holds a mark of its template, or a sentence that opens small: {t[max(0, m.start() - 40):m.end() + 30]!r}"
    plain = shown.replace('\\"', '"').replace("\\\\", "\\")
    for f in p.fact:
        if f.lower() not in plain.lower():
            return f"the fact {f!r} is in no passage that was printed"
        if missing := next((s for s in p.say if f.lower() not in s.lower()), None):
            return f"the fact {f!r} is not in the reply {missing[:80]!r}"
    if held := next((a for a in p.absent if a.lower() in plain.lower()), None):
        return f"the documents should not answer this, and a passage holds {held!r}"
    if given:
        if new := program_numbers(p.program) - set(numbers(given)) - COMMON:
            return f"the program holds {sorted(vnum(n) for n in new)}, which nobody said and no passage gives"
        if new := unsaid_in_queries(p, given):
            return f"a query asks for {new}, which nobody said"
    return ""


def queries(p: Problem) -> list[str]:
    """What the programs of a problem look up, in order."""
    texts = [s if isinstance(s, str) else s[0] for s in p.first] + [p.program]
    return [q.replace('\\"', '"').replace("\\\\", "\\") for t in texts for q in re.findall(r'lookup\("((?:[^"\\]|\\.)*)"\)', t)]


def unsaid_in_queries(p: Problem, given: str) -> list[str]:
    """The names and numbers in a problem's queries that stand nowhere in `given`: a model could not know them."""
    have = given.lower()
    return sorted({w for q in queries(p) for w in re.findall(r"\b(?:[A-Z][\w-]*|[\w-]*\d[\w-]*)", q) if w.lower() not in have})


# ------------------------------------------------------------------------------------------------- how a reply must look

def _between(n: int, lo, hi) -> bool:
    return (lo is None or n >= lo) and (hi is None or n <= hi)


def _word_count(reply: str, lo, hi=None) -> bool:
    """Words as people count them (what stands between spaces and holds a letter or a digit) and as a tokenizer
    does ("12.50" is two): an exact count is the first; a least or a most holds for both."""
    spaced = len([w for w in reply.split() if re.search(r"\w", w)])
    tokens = len(re.findall(r"\w+", reply))
    return spaced == lo if lo == hi else _between(min(spaced, tokens), lo, None) and _between(max(spaced, tokens), None, hi)


def _sentence_count(reply: str) -> int:
    """A sentence ends at . ! or ? before a space or the end, so "12.5" is not an end. No "e.g." or "a.m." in such
    a reply."""
    return len([s for s in re.split(r"(?<=[.!?])[\"')\]]?\s+", reply.strip()) if re.search(r"\w", s)])


def _occurs(reply: str, word: str) -> int:
    return len(re.findall(rf"(?<!\w){re.escape(word)}(?!\w)", reply, re.I))


def _json_keys(reply: str, keys=None) -> bool:
    try:
        value = json.loads(reply)
    except ValueError:
        return False
    return isinstance(value, dict) and (keys is None or sorted(value) == sorted(keys))


def _in_order(reply: str, texts) -> bool:
    at = -1
    for t in texts:
        at = reply.find(t, at + 1)
        if at < 0:
            return False
    return True


def _lines(reply: str) -> list[str]:
    return [l for l in reply.splitlines() if l.strip()]


def _paragraphs(reply: str, n: int, divider: str | None = None) -> bool:
    parts = re.split(r"\n[ \t]*\n", reply.strip()) if divider is None else reply.split(divider)
    return len(parts) == n and all(re.search(r"\w", p) for p in parts)


# rule name -> test(reply, *what the rule gives). A rule is a tuple: ("words", 1, 5), ("upper",), ("is", "PASS").
RULES: dict[str, Callable[..., bool]] = {
    "is": lambda r, text: r == text,                                   # the whole reply, to the letter
    "one_of": lambda r, texts: r in texts,
    "number": lambda r: re.fullmatch(r"-?\d+(?:,\d{3})*(?:\.\d+)?(?:/\d+)?", r) is not None,  # a number and nothing else
    "words": _word_count,                                              # ("words", lo, hi); None for no limit
    "sentences": lambda r, lo, hi=None: _between(_sentence_count(r), lo, hi),
    "lines": lambda r, lo, hi=None: _between(len(_lines(r)), lo, hi),  # lines that are not empty
    "paragraphs": _paragraphs,                                         # ("paragraphs", n) by empty lines, or (n, "***")
    "upper": lambda r: r.isupper(),                                    # letters, and none of them small
    "lower": lambda r: r.islower(),
    "without": lambda r, *texts: not any(t.lower() in r.lower() for t in texts),   # ("without", ",")
    "no_word": lambda r, *words: not any(_occurs(r, w) for w in words),            # whole words, any case
    "has": lambda r, word, lo=1, hi=None: _between(_occurs(r, word), lo, hi),      # a whole word or phrase, any case
    "starts": lambda r, text: r.startswith(text),
    "ends": lambda r, text: r.endswith(text),                          # nothing after it
    "order": _in_order,                                                # ("order", [a, b]): a, and later b
    "bullets": lambda r, n: len(re.findall(r"(?m)^[*-] \S", r)) == n,  # lines that open "* " or "- "
    "numbered": lambda r, n: re.findall(r"(?m)^(\d+)[.)] (?=\S)", r) == [str(k) for k in range(1, n + 1)],
    "json": _json_keys,                                                # the reply is one JSON object with these keys
    "quoted": lambda r: len(r) > 2 and r[0] == r[-1] == '"',
    "title": lambda r: re.search(r"<<[^\n<>]+>>", r) is not None,      # <<a title>>
    "sections": lambda r, mark, n: re.findall(rf"(?m)^{re.escape(mark)} (\d+)\b", r) == [str(k) for k in range(1, n + 1)],
    "postscript": lambda r, mark="P.S.": len(_lines(r)) > 1 and _lines(r)[-1].startswith(mark),
    "split": lambda r, divider, n: len(r.split(divider)) == n and all(re.search(r"\w", p) for p in r.split(divider)),
    "highlights": lambda r, lo, hi=None: _between(len(re.findall(r"(?<![*\w])\*[^\s*][^\n*]*\*", r)), lo, hi),  # *marked*
    "caps_words": lambda r, lo, hi=None: _between(len(re.findall(r"\b[A-Z]{2,}\b", r)), lo, hi),
    "letter": lambda r, ch, lo, hi=None: _between(r.lower().count(ch.lower()), lo, hi),
    "matches": lambda r, pattern: re.search(pattern, r) is not None,   # for a form no other rule names
    "no_match": lambda r, pattern: re.search(pattern, r) is None,      # ("no_match", r"\d{4}"): no four digits in a row
}


def obeys(reply: str, rules) -> str:
    """"" when the reply follows every rule, otherwise the rule it breaks."""
    for rule in rules:
        name, *given = rule if isinstance(rule, (tuple, list)) else (rule,)
        if name not in RULES:
            return f"has a rule that does not exist: {rule!r}"
        try:
            ok = RULES[name](reply, *given)
        except TypeError as e:
            return f"has a rule that is given wrongly: {rule!r} ({e})"
        if not ok:
            return f"breaks {rule!r}"
    return ""


# Every rule against a reply that follows it and replies that nearly do. `gen.py check` runs these first.
RULE_TESTS = [
    (("is", "PASS"), ["PASS"], ["PASS.", "pass", "It is PASS", ""]),
    (("one_of", ["yes", "no"]), ["no", "yes"], ["No", "no.", "maybe", "yes or no"]),
    (("number",), ["42", "1,250.5", "-7/3", "0.25"], ["42 km", "about 12", "twelve", "12.", "$12", "", "12 000"]),
    (("words", 3, 3), ["It is 12.5", "- about 40 km"], ["It is", "It is 12.5 km", ""]),
    (("words", None, 5), ["$12 in total", "42"], ["one two three four five six", "a b c d 12.50"]),
    (("words", 6, None), ["one two three four five six"], ["one two three four five", "a-b c-d e-f g-h"]),
    (("sentences", 2, 2), ["It is 12.5 km. That is far!"], ["It is 12.5 km.", "One. Two. Three.", "No stop at all"]),
    (("sentences", 1, 1), ["It is 12.5 km.", "It is 3.40 in all"], ["Yes. It is 12."]),
    (("lines", 3, 3), ["a\nb\n\nc"], ["a\nb", "a\nb\nc\nd"]),
    (("paragraphs", 2), ["One.\n\nTwo."], ["One.\nTwo.", "One.\n\nTwo.\n\nThree.", "One.\n\n"]),
    (("paragraphs", 2, "***"), ["One.\n***\nTwo."], ["One.\n\nTwo.", "One.\n***\n"]),
    (("upper",), ["THE TOTAL IS 42."], ["The total is 42.", "42", "THE TOTAL IS 42 km."]),
    (("lower",), ["the total is 42."], ["The total is 42.", "42", "it is 42 USD."]),
    (("without", ","), ["It is 1250 so yes."], ["It is 1,250.", "Yes, it is."]),
    (("no_word", "is", "total"), ["This island costs 42."], ["It is 42.", "The Total: 42", "IS it?"]),
    (("has", "budget"), ["Within budget.", "BUDGET kept"], ["Within the budgets.", "Fine."]),
    (("has", "very", 2, 2), ["Very, very close."], ["Very close.", "very very very close"]),
    (("starts", "Answer:"), ["Answer: 42"], ["The answer: 42", " Answer: 42", "answer: 42"]),
    (("ends", "Anything else?"), ["It is 42. Anything else?"],
     ["It is 42. Anything else? No.", "Anything else? 42", "It is 42. anything else?"]),
    (("order", ["first", "then"]), ["first add, then halve"], ["then halve, first add", "first add"]),
    (("bullets", 2), ["* one\n* two", "Here:\n- one\n- two"], ["* one", "* one\n* two\n* three", "*one\n*two", "1. one\n2. two"]),
    (("numbered", 3), ["1. a\n2. b\n3. c"], ["1. a\n2. b", "1. a\n3. b\n2. c", "1. a\n2. b\n3. c\n4. d", "a\nb\nc"]),
    (("json", ["answer"]), ['{"answer": 42}'],
     ['{"answer": 42} done', "answer: 42", '{"result": 42}', '{"answer": 42, "unit": "km"}', "[42]", "{'answer': 42}"]),
    (("quoted",), ['"It is 42."'], ['It is "42".', '"It is 42.', '"']),
    (("title",), ["<<Total>>\nIt is 42."], ["<Total>\nIt is 42.", "Total: 42", "<<>>"]),
    (("sections", "PART", 2), ["PART 1\nAdd them.\nPART 2\n42"],
     ["PART 1\n42", "PART 2\nx\nPART 1\ny", "Part 1\nx\nPart 2\ny", "PART 1\nx\nPART 2\ny\nPART 3\nz"]),
    (("postscript",), ["It is 42.\nP.S. That is 6 times 7."], ["P.S. It is 42.", "It is 42. PS it is 6 times 7.", "It is 42."]),
    (("split", "******", 2), ["42 km\n******\n26 miles"], ["42 km", "42 km\n******\n", "a\n******\nb\n******\nc"]),
    (("highlights", 2), ["The *total* is *42*."], ["The *total* is 42.", "The total is 42.", "* one\n* two"]),
    (("caps_words", 1, 1), ["The total is EXACTLY 42."], ["The total is 42.", "THE TOTAL is 42.", "A total of 42."]),
    (("letter", "e", None, 0), ["It is forty."], ["It is twelve."]),
    (("matches", r"^\d+\.\d\d kilometres$"), ["12.50 kilometres"], ["12.5 kilometres", "It is 12.50 kilometres", "12.500 kilometres"]),
    (("no_match", r"\d{4}"), ["It is 12,500 metres."], ["It is 12500 metres.", "1250"]),
]


def rule_failures() -> list[str]:
    """What the rules get wrong on their own tests: nothing, when they are sound."""
    out = []
    for rule, good, bad in RULE_TESTS:
        out += [f"{rule!r} turns away {g!r}: {why}" for g in good if (why := obeys(g, [rule]))]
        out += [f"{rule!r} lets {b!r} through" for b in bad if not obeys(b, [rule])]
    seen = {rule[0] for rule, _, _ in RULE_TESTS}
    out += [f"the rule {name!r} has no test" for name in RULES if name not in seen]
    return out


def numbers(text: str) -> list[Fraction]:
    """The numbers written in digits in a text: "1,250.50", and "8:30" and "8.30 pm" (as 8 and 30) included."""
    text = re.sub(r"(?<=\d),(?=\d{3}\b)", "", text)
    text = re.sub(r"\b(\d{1,2})\.(\d{2})(?=\s?[ap]\.?m\b)", r"\1:\2", text)  # a time of day, not a decimal
    return [Fraction(m) for m in re.findall(r"\d+(?:\.\d+)?", text)]


def _near(said: Fraction, known: Fraction) -> bool:
    """A reply may round a result to fewer digits, and may say a share as a percentage."""
    return any(said == k or said in (round(k), dec(k, 1), dec(k, 2)) for k in (known, known * 100))


# ------------------------------------------------------------------------------------------------- only what was printed

# A small model must say what Veri printed and never do a sum, a count or a rounding in its head. `verify` lets a
# reply round a result and takes a family's word (`also`); these two look strictly, and `gen.py check` and `lint`
# report what they find.

# numbers a program may bring by itself: nought, one and two, places to round to, how many of one unit make another
COMMON = {Fraction(n) for n in (0, 1, 2, 7, 10, 12, 24, 60, 100, 365, 1000, 3600)}
_LAYOUT = re.compile(r"(?m)^\d+[.)] |^[A-Za-z]+ \d+$")  # the numbers of a list and of a section head


def unprinted(reply: str, given: str) -> list[Fraction]:
    """The numbers a reply says that are nowhere in `given`: what the user said, the program, and what Veri printed.
    "$12.50" for 12.5 is the same number; "12.35" for 12.345, "50%" for 0.5 and "2 hours" for 120 min are not."""
    have = set(numbers(given))
    return [n for n in numbers(_LAYOUT.sub("", reply)) if n not in have]


def program_numbers(program: str) -> set:
    """The numbers a program is written with: not those in its texts, names or comments, nor the month of a date."""
    text = re.sub(r'"[^"]*"|--[^\n]*', " ", program)
    text = re.sub(r"\bdate\((\d+), \d+, (\d+)\)", r"\1 \2", text)
    return set(numbers(re.sub(r"[A-Za-z_]\w*", " ", text)))


# ------------------------------------------------------------------------------------------------- formats

def vnum(x) -> str:
    """A number as Veri prints it: whole, a finite decimal, or a fraction in lowest terms ("500/3")."""
    x = Fraction(x)
    if x.denominator == 1:
        return str(x.numerator)
    d = x.denominator
    for p in (2, 5):
        while d % p == 0:
            d //= p
    if d != 1:
        return f"{x.numerator}/{x.denominator}"
    digits = 0
    while (x * 10 ** digits).denominator != 1:
        digits += 1
    whole = abs(x.numerator * 10 ** digits // x.denominator)
    s = str(whole).rjust(digits + 1, "0")
    return ("-" if x < 0 else "") + s[:-digits] + "." + s[-digits:]


def dec(x, places: int = 2) -> Fraction:
    """x rounded to a number of decimal places, halves away from zero, as Veri's round(x, places)."""
    x = Fraction(x)
    q = abs(x) * 10 ** places
    n = q.numerator // q.denominator
    if (q - n) * 2 >= 1:
        n += 1
    return Fraction(n, 10 ** places) * (1 if x >= 0 else -1)


def money(x, sign: str = "$") -> str:
    """An amount as people write it: $12, $12.90."""
    x = dec(x, 2)
    return f"{sign}{x.numerator}" if x.denominator == 1 else f"{sign}{float(x):.2f}"


_IRREGULAR = {"person": "people", "child": "children", "man": "men", "woman": "women", "foot": "feet", "loaf": "loaves",
              "shelf": "shelves", "leaf": "leaves", "half": "halves", "knife": "knives", "potato": "potatoes", "tomato": "tomatoes"}


def plural(n, one: str, many: str | None = None) -> str:
    """"1 apple", "3 apples", "2 sandwiches", "4 candies", "2 children"."""
    if many is None:
        many = (_IRREGULAR[one] if one in _IRREGULAR else one + "es" if re.search(r"(s|x|z|ch|sh)$", one) else
                one[:-1] + "ies" if re.search(r"[^aeiou]y$", one) else one + "s")
    return f"{vnum(n)} {one if Fraction(n) == 1 else many}"


_ONE_OF = {many: one for one, many in (
    [(w, w + "s") for w in (
        "degree litre liter square kilometre kilometer metre meter centimetre bag goal pound kilogram gram visit sister "
        "brother year letter sequence car day session outcome chicken block spider colour follower stool chair bicycle "
        "tricycle liar player duck cow shirt one two five ten cell departure singer guest book tile sibling cup hour road "
        "starter unit number bread base pet vowel student sheet pupil device member minute second point prime swim adult "
        "trip beetle can worker motorbike tonne evening coin goat runner bottle pizza marble step card week month time "
        "rabbit horse sheet seat ticket page plant tree egg apple pencil sticker stamp way move word row box").split()]
    + [("nappy", "nappies"), ("twenty", "twenties"), ("fifty", "fifties"), ("copy", "copies"), ("inch", "inches"),
       ("ostrich", "ostriches"), ("bus", "buses"), ("box", "boxes")]
    + list(_IRREGULAR.items())) if many not in ("boxs", "leaves", "halves")}
# not after a digit, a sign, or as the last of a list ("3, 7 and 1 goals"); "1 times $26.99" is a product
_ONE = re.compile(r"(?<![\w.,/:$\u00a3\u20ac^+*=-])(?<![+*=/-] )(?<!\d, )(?<!\d and )(?<!\d or )(?<!\d to )"
                  rf"1 ({'|'.join(sorted(_ONE_OF, key=len, reverse=True))})\b(?! [$\u00a3\u20ac\d])")
_AFTER_ONE = {"are": "is", "were": "was", "do": "does", "need": "needs", "have": "has", "leave": "leaves"}


def one(text: str) -> str:
    """A sentence whose count came out as 1, put right: "1 litres" is "1 litre", "There are 1 outcomes" is "There is 1
    outcome" and "1 students do none of them" is "1 student does none of them"."""
    text = _ONE.sub(lambda m: f"1 {_ONE_OF[m.group(1)]}", text)
    text = re.sub(rf"\b([Tt]here) are (?=1 (?:{'|'.join(_ONE_OF.values())})\b)", r"\1 is ", text)
    return re.sub(rf"(?:(?<=^)|(?<=[.:,!?] )|(?<=[Ss]o )|(?<=, and )|(?<=> ))(1 (?:{'|'.join(_ONE_OF.values())})) ({'|'.join(_AFTER_ONE)})\b",
                  lambda m: f"{m.group(1)} {_AFTER_ONE[m.group(2)]}", text)


_ALT = re.compile(r"<([^<>]*)>")


def spin(rng: random.Random, text: str) -> str:
    """One wording of a text that holds alternatives: "<What is|What's|Work out> 3 + 4<?|, please?>". Alternatives
    nest, and one may be empty ("<Please |>"). Spaces are tidied and the first word gets its capital; a formula at
    the start ("x^2 - 4", "f(x)", "n + 1") keeps its small letter."""
    while (m := _ALT.search(text)) is not None:
        text = text[:m.start()] + rng.choice(m.group(1).split("|")) + text[m.end():]
    text = re.sub(r"[ \t]+", " ", text)
    text = re.sub(r" ([,.?!;:])(?=\s|$)", r"\1", text).strip()
    first = re.match(r"[A-Za-z]+", text)
    if first and (len(first.group(0)) > 1 or first.group(0) in ("a", "i")) and not text[len(first.group(0)):].startswith(("^", "(")):
        text = text[:1].upper() + text[1:]
    return text


def an(what) -> str:
    """"a" or "an" before a word or a number: an apple, an 8 m wall, a 12 kg bag, an 18-year-old, a euro."""
    w = str(what).strip().lower()
    if re.match(r"(8|11\b|18\b|8\d\b|11\d{3}\b|18\d{3}\b)", w):
        return "an"
    if re.match(r"(hour|honest|heir|[aeio]|u(?!ni|se|su|ti|ro))", w) and not re.match(r"(one|once|eu)", w):
        return "an"
    return "a"


def and_list(items, last: str = "and") -> str:
    """"a", "a and b", "a, b and c"."""
    items = [str(i) for i in items]
    return items[0] if len(items) == 1 else ", ".join(items[:-1]) + f" {last} " + items[-1]


def ordinal(n: int) -> str:
    """1st, 2nd, 3rd, 4th, 11th, 22nd."""
    return f"{n}{'th' if 10 < n % 100 < 14 else {1: 'st', 2: 'nd', 3: 'rd'}.get(n % 10, 'th')}"


_FUNCTION_WORDS = set(
    "a an the and or but if then so of to in on at by for from with without into over after before between is are "
    "was were be been do does did will would can could should may might must have has had how what which who whose "
    "when where why many much more most less least fewer each every all both some any no not than as that this "
    "these those it its they them their he she his her i me my we our you your there here up down out off first "
    "last next same other another only also just still now ago per".split())


def frame(text: str) -> str:
    """The sentence frame of a text: its function words and sentence marks in order, with every run of other words
    and numbers as one blank. Two questions with the same frame differ only in what is being talked about."""
    out: list[str] = []
    for w in re.findall(r"[A-Za-z']+|\d+(?:[.:/]\d+)*|[?.!;:]", text.lower()):
        k = w if (w in _FUNCTION_WORDS or not w[0].isalnum()) else "_"
        if k == "_" and out and out[-1] == "_":
            continue
        out.append(k)
    return " ".join(out)


def ident(name: str) -> str:
    """A name from the problem as a Veri name: "Sara" is sara, "olive oil" is olive_oil."""
    return re.sub(r"[^a-z0-9]+", "_", name.lower()).strip("_")


MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
          "November", "December"]
WEEKDAYS = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]


def say_date(d) -> str:
    """A datetime.date as people write it: "13 January 2027"."""
    return f"{d.day} {MONTHS[d.month - 1]} {d.year}"


def say_time(h: int, m: int) -> str:
    """A time of day as people write it: "8:05"."""
    return f"{h}:{m:02d}"


# ------------------------------------------------------------------------------------------------- word pools

# First names that are safe as Veri names in lower case (`gen.py check` runs every one).
NAMES = ("Ada Aisha Alma Amir Ana Anton Arjun Astrid Bao Bea Ben Bruno Carla Chen Chloe Dana Daniel Diego Elena Eli "
         "Emma Erik Farah Felix Finn Freya Gabriel Greta Hana Hugo Ines Isak Ivan Jamal Jonas John Julia Kai Karin "
         "Kofi Lars Layla Lena Leo Lina Lucas Maya Mei Mia Milan Nadia Nico Nina Noah Nora Omar Oskar Pablo Paula "
         "Priya Rafael Rosa Ruben Sam Sara Selma Sofia Stefan Tariq Tess Theo Tomas Vera Viktor Yara Yusuf Zoe").split()
FRUIT = ["apple", "orange", "pear", "banana", "peach", "plum", "mango", "lemon"]
SNACKS = ["cookie", "biscuit", "muffin", "candy", "chocolate bar", "sandwich", "granola bar", "cupcake"]
THINGS = ["book", "pencil", "marble", "sticker", "coin", "stamp", "card", "balloon", "toy car", "bead"]
SHOP = ["notebook", "pen", "mug", "candle", "T-shirt", "poster", "plant", "lamp", "scarf", "backpack"]
CITIES = ["Oslo", "Lyon", "Porto", "Graz", "Turin", "Leeds", "Gdansk", "Bergen", "Malmo", "Ghent", "Bilbao",
          "Dresden", "Split", "Tartu", "Cork", "Basel"]
VEHICLES = ["car", "train", "bus", "cyclist", "truck", "ferry", "runner"]


def people(rng: random.Random, n: int) -> list[str]:
    """n different first names."""
    return rng.sample(NAMES, n)


def pick(rng: random.Random, items):
    return rng.choice(list(items))

"""Freely worded questions, written one by one by hand, each with slots for its numbers and names.

The families (`families/*.py`) make many questions from few sentence patterns. The items here are the other way round:
every question is a sentence of its own, as people type them, and only its numbers and names are drawn afresh. An item
stands in `free/*.txt`:

    === coffee-round                    a name of its own in the file
    n = 2..6                            a whole number drawn from a range
    p = 2.20..4.80 / 0.10               a decimal, in steps
    who = Tom | Ana | Grandma           one of a list
    if n * p < 25                       only draws where this holds
    let total = n * p                   a value worked out
    also: 52                            a number the program may use though nobody said it (weeks in a year)
    Q: I got {n:w} coffees for the office at {p} each, {who} owes me for all of them. How much?
    V: answer {n} * {p}
    A: {total}
    R: {who} owes you {total:2}.
    R: That's {total:2} for the {n:w} of them.
    Q: ...                              a follow-up, with its own V, A and R; its program is complete on its own

V is the Veri program, A what Veri must print after "answer: ", worked out here in Python and not by the program, R the
reply, in one or more wordings. Q may be given in more wordings too. An exchange without V and A is plain talk: no
program. A field goes on over the lines below it until the next field.

{..} holds a Python expression over the slots, with exact numbers (`/` gives a fraction). After a colon, how it is
written: nothing (12, 3.5, 1/3; a date as "4 July 2026" in Q and R and as date(2026, 7, 4) in V and A), 2 (money: 12,
12.50), w (in words: twelve), "," (12,500), o (3rd), s ("" for one, "s" for more), t (minutes after midnight as 7:05), T
(7:05 pm), c (first letter large), l (small letters). Inside an expression: vnum(x) for a plain number, cash(x) for money.

    python datagen_v2/free.py check [FILE ..]            # every item against Veri, several draws of each
    python datagen_v2/free.py show FILE [ITEM]           # read the items as conversations
    python datagen_v2/free.py blind --out DIR            # questions alone and answers apart, to be solved by another
    python datagen_v2/free.py run --name free --draws 12 # data/generated/NAME/scripts.jsonl, and test.jsonl of the
                                                         # items kept out of it (`Item.held`)
"""

from __future__ import annotations

import argparse
import ast
import functools
import hashlib
import json
import math
import random
import re
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from datetime import date, timedelta
from fractions import Fraction
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE / "families"))
import core  # noqa: E402

core.run_veri = functools.lru_cache(maxsize=None)(core.run_veri)
import gen  # noqa: E402

SYSTEM = "You are Bantam, made by Theoistic. You are warm, direct and a little playful, and you keep your replies short."
ONES = ("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen "
        "seventeen eighteen nineteen").split()
TENS = "_ _ twenty thirty forty fifty sixty seventy eighty ninety".split()


def words(n: int) -> str:
    n = int(n)
    if n < 20:
        return ONES[n]
    if n < 100:
        return TENS[n // 10] + (f"-{ONES[n % 10]}" if n % 10 else "")
    if n < 1000:
        return ONES[n // 100] + " hundred" + (f" and {words(n % 100)}" if n % 100 else "")
    return words(n // 1000) + " thousand" + (f" {words(n % 1000)}" if n % 1000 else "")


WORD_NUMBERS = {words(n): Fraction(n) for n in range(1, 100)} | {
    "half": Fraction(1, 2), "halves": Fraction(1, 2), "quarter": Fraction(1, 4), "quarters": Fraction(1, 4),
    "third": Fraction(1, 3), "thirds": Fraction(1, 3), "fifth": Fraction(1, 5), "fifths": Fraction(1, 5),
    "twice": Fraction(2), "double": Fraction(2), "couple": Fraction(2), "pair": Fraction(2), "thrice": Fraction(3),
    "triple": Fraction(3), "dozen": Fraction(12), "fortnight": Fraction(14), "hundred": Fraction(100),
    "thousand": Fraction(1000), "million": Fraction(10 ** 6), "noon": Fraction(12), "midday": Fraction(12),
    "midnight": Fraction(0), "once": Fraction(1), "both": Fraction(2)}


def said_numbers(text: str) -> set[Fraction]:
    """The numbers a text says, in digits or in words; "two and a half" also as 2.5, "one hundred and five" as 105."""
    have = set(core.numbers(text))
    low = text.lower()
    for w in re.findall(r"[a-z]+(?:-[a-z]+)?", low):
        if w in WORD_NUMBERS:
            have.add(WORD_NUMBERS[w])
        have |= {WORD_NUMBERS[x] for x in w.split("-") if x in WORD_NUMBERS}
    for a, b in re.findall(r"([a-z-]+|\d+) and a (half|quarter)", low):
        whole = Fraction(a) if a.isdigit() else WORD_NUMBERS.get(a, Fraction(1))
        have.add(whole + WORD_NUMBERS[b])
    for n in re.findall(r"three[- ]quarters", low):
        have.add(Fraction(3, 4))
    for n in range(100, 1000):
        if words(n) in low:
            have.add(Fraction(n))
    for h, m, ap in re.findall(r"\b(\d{1,2})(?:[:.](\d{2}))?\s?([ap])\.?m\b", low):  # 7 pm is 19
        have.add(Fraction(int(h) % 12 + (12 if ap == "p" else 0)))
    return have


# ------------------------------------------------------------------------------------------------- expressions

def _div(a, b):
    q = Fraction(a) / Fraction(b)
    return q.numerator if q.denominator == 1 else q


class _Exact(ast.NodeTransformer):
    """`/` and decimal numbers made exact."""
    def visit_BinOp(self, node):
        self.generic_visit(node)
        if isinstance(node.op, ast.Div):
            return ast.Call(ast.Name("_div", ast.Load()), [node.left, node.right], [])
        return node

    def visit_Constant(self, node):
        if isinstance(node.value, float):
            return ast.Call(ast.Name("Fraction", ast.Load()), [ast.Constant(repr(node.value))], [])
        return node


PI = Fraction("3.14159265358979323846264338327950288419716939937510")  # for `round(.. pi .., n)`: dec(2 * PI * r, 2)
KNOWN = {"_div": _div, "Fraction": Fraction, "PI": PI, "date": date, "timedelta": timedelta, "days": lambda n: timedelta(days=int(n)),
         "floor": math.floor, "ceil": math.ceil, "dec": core.dec, "abs": abs, "min": min, "max": max, "sum": sum,
         "sorted": sorted, "len": len, "range": range, "gcd": math.gcd, "lcm": math.lcm, "comb": math.comb, "perm": math.perm,
         "factorial": math.factorial, "isqrt": math.isqrt, "int": int, "str": str, "list": list, "set": set, "any": any,
         "all": all, "zip": zip, "enumerate": enumerate, "prod": math.prod, "vnum": core.vnum, "an": core.an,
         "and_list": core.and_list, "weekday": lambda d: core.WEEKDAYS[d.weekday()], "divmod": divmod, "reversed": reversed,
         "month": lambda m: core.MONTHS[m - 1], "words": words, "cash": lambda x: written(x, "2", False), "True": True, "False": False, "__builtins__": {}}


@functools.lru_cache(maxsize=None)
def _code(src: str):
    return compile(ast.fix_missing_locations(_Exact().visit(ast.parse(src.strip(), mode="eval"))), src, "eval")


def value(src: str, env: dict):
    return eval(_code(src), {**KNOWN, **env})  # the items are our own files


def written(x, how: str, program: bool) -> str:
    if how == "w":
        return words(x)
    if how == "2":
        x = core.dec(x, 2)
        return str(x.numerator) if x.denominator == 1 else f"{float(x):.2f}"
    if how == ",":
        x = core.dec(x, 2)
        return f"{x.numerator:,}" if x.denominator == 1 else f"{float(x):,.2f}"
    if how == "o":
        return core.ordinal(int(x))
    if how == "s":
        return "" if x == 1 else "s"
    if how in ("t", "T"):
        h, m = divmod(int(x) % 1440, 60)
        return f"{h}:{m:02d}" if how == "t" else f"{(h - 1) % 12 + 1}" + (f":{m:02d}" if m else "") + (" pm" if h >= 12 else " am")
    if how == "c":
        return str(x)[:1].upper() + str(x)[1:]
    if how == "l":
        return str(x).lower()
    if how:
        raise ValueError(f"no such form: {how!r}")
    if isinstance(x, bool):
        return "true" if x else "false"
    if isinstance(x, date):
        return f"date({x.year}, {x.month}, {x.day})" if program else core.say_date(x)
    if isinstance(x, (int, Fraction)):
        return core.vnum(x)
    if isinstance(x, (list, tuple)):
        return "[" + ", ".join(written(y, "", program) if not isinstance(y, str) else core.text_value(y) for y in x) + "]"
    if isinstance(x, str):
        return x
    raise ValueError(f"cannot write {x!r} (a float? a timedelta? take .days)")


_HOLE = re.compile(r"\{((?:[^{}]|\{[^{}]*\})*?)(?::([2wosctTl,]))?\}")


def fill(text: str, env: dict, program: bool = False) -> str:
    """The text with its {..} worked out. "{{" and "}}" are braces (a Veri map)."""
    text = text.replace("{{", "\x01").replace("}}", "\x02")
    out = _HOLE.sub(lambda m: written(value(m.group(1), env), m.group(2) or "", program), text)
    return out.replace("\x01", "{").replace("\x02", "}")


# ------------------------------------------------------------------------------------------------- items

FIRST = set("chance_logic compare_lists kitchen_home plain_talk school_numbers shopping time_dates travel_sport work_home_money".split())


@dataclass
class Exchange:
    q: list[str] = field(default_factory=list)
    v: str = ""
    a: str = ""
    r: list[str] = field(default_factory=list)


@dataclass
class Item:
    file: str
    name: str
    slots: list[tuple[str, str, str]] = field(default_factory=list)  # (what, name, source)
    also: list[Fraction] = field(default_factory=list)
    turns: list[Exchange] = field(default_factory=list)

    @property
    def id(self) -> str:
        return f"{self.file}/{self.name}"

    @property
    def held(self) -> bool:
        """Kept out of the training set, to test on: every tenth item of the first nine files, every fortieth of the rest."""
        return int(hashlib.sha1(self.id.encode()).hexdigest(), 16) % (10 if self.file in FIRST else 40) == 0


def _aligned(program: str) -> str:
    """The program with its statements at the margin, when the item's file sets them in under the first one."""
    first, *rest = program.split("\n")
    heads = [len(x) - len(x.lstrip()) for x in rest if re.match(r"\s*(let|answer|type|symbol|define|prove|check|--)", x)]
    cut = min(heads, default=0)
    return "\n".join([first] + [x[cut:] if not x[:cut].strip() else x.lstrip() for x in rest])


def read(path: Path) -> list[Item]:
    items, it, last = [], None, None
    for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if line.startswith("==="):
            it, last = Item(path.stem, line.strip("= ").strip()), None
            items.append(it)
            continue
        if it is None or (not line.strip() and last is None) or line.startswith("#"):
            continue
        if m := re.match(r"([QVAR]):\s?(.*)$", line):
            kind, text = m.groups()
            if kind == "Q" and (not it.turns or it.turns[-1].r):
                it.turns.append(Exchange())
            if not it.turns:
                raise SystemExit(f"{path.name}:{n}: {kind} before any Q")
            t = it.turns[-1]
            if kind == "Q":
                t.q.append(text)
            elif kind == "R":
                t.r.append(text)
            elif kind == "V":
                t.v = text
            else:
                t.a = text
            last = kind
        elif last:  # the field goes on
            if last != "V" and re.match(r"(also:|let \w+ =|\w+ = \S+( \||\.\.)|if .*(==|!=|<|>|%))", line):
                raise SystemExit(f"{path.name}:{n}: a slot line stands after a Q, A or R; slots come first: {line!r}")
            t = it.turns[-1]
            if last == "Q":
                t.q[-1] += "\n" + line
            elif last == "R":
                t.r[-1] += "\n" + line
            elif last == "V":
                t.v += "\n" + line
            else:
                t.a += "\n" + line
        elif m := re.match(r"also:\s*(.+)$", line):
            it.also += [Fraction(x.strip()) for x in m.group(1).split(",")]
        elif m := re.match(r"if\s+(.+)$", line):
            it.slots.append(("if", "", m.group(1)))
        elif m := re.match(r"let\s+(\w+)\s*=\s*(.+)$", line):
            it.slots.append(("let", m.group(1), m.group(2)))
        elif m := re.match(r"(\w+)\s*=\s*(.+)$", line):
            it.slots.append(("slot", m.group(1), m.group(2)))
        else:
            raise SystemExit(f"{path.name}:{n}: not a line of an item: {line!r}")
    for i in items:
        for t in i.turns:
            t.v, t.a = _aligned(t.v.strip()), t.a.strip()
            t.q, t.r = [x.strip() for x in t.q], [x.strip() for x in t.r]
    return items


def _slot(rng: random.Random, src: str):
    if m := re.fullmatch(r"(-?\d+)\s*\.\.\s*(-?\d+)(?:\s*/\s*(\d+))?", src.strip()):
        lo, hi, step = int(m.group(1)), int(m.group(2)), int(m.group(3) or 1)
        return rng.randrange(lo, hi + 1, step)
    if m := re.fullmatch(r"(\d+(?:\.\d+)?)\s*\.\.\s*(\d+(?:\.\d+)?)\s*/\s*(\d*\.?\d+)", src.strip()):
        lo, hi, step = map(Fraction, m.groups())
        x = lo + step * rng.randint(0, int((hi - lo) / step))
        return x.numerator if x.denominator == 1 else x
    pick = rng.choice([x.strip() for x in src.split("|")])
    if re.fullmatch(r"-?\d+", pick):
        return int(pick)
    return Fraction(pick) if re.fullmatch(r"-?\d+\.\d+", pick) else pick


def drawn(item: Item, rng: random.Random) -> dict:
    for _ in range(2000):
        env: dict = {}
        for what, name, src in item.slots:
            if what == "slot":
                env[name] = _slot(rng, src)
            elif what == "let":
                env[name] = value(src, env)
            elif not value(src, env):
                break
        else:
            return env
    raise ValueError("no draw satisfies its `if` lines")


# things an item counts, whose count can come out as 1
_COUNTED = ("slice reel mile item round trip bag box pack euro pound dollar fiver tenner minute hour day week month year "
            "kilo litre gram game goal point card lap page step stop night spare ticket bottle tin jar roll tile plant "
            "person place seat spot coin sweet marble sock shirt stamp sticker way pair book lesson session shift "
            "pin fortnight bye ball three six gold silver bronze draw kid win penny try penalty")


def _many(w: str) -> str:
    return w + "es" if w.endswith("x") else w[:-1] + "ies" if w[-2:] in ("ny", "ry", "ty") and w != "day" else w + "s"


_SINGLE = {_many(w): w for w in _COUNTED.split()}
_ONE = re.compile(r"(?<![\d.,:/£$€-])\b([Oo]ne|1) (" + "|".join(map(_many, _COUNTED.split())) + r")\b(?!')")


_MAYBE_ONE = re.compile(r"(?<![\d.,:/£$€-])\b1 (?!is\b|was\b|less\b|has\b|does\b|goes\b|costs\b|takes\b|plus\b|minus\b|times\b|makes\b|gives\b|gets\b|leaves\b|puts\b|class\b|glass\b|as\b|across\b|this\b)[a-z]{3,}[^s\W]s\b")


def tidy(text: str) -> str:
    """"1 slices" as "1 slice", "a 8 m roll" as "an 8 m roll"."""
    text = _ONE.sub(lambda m: f"{m.group(1)} {_SINGLE[m.group(2)]}", text)
    text = re.sub(r"\b([Tt]here) were (?=1 [a-z]+[^s]\b)", r"\1 was ", re.sub(r"\b([Aa]) (?=(?:eighth|ace)\b)", r"\1n ", text))
    return re.sub(r"\b([Aa]) (?=\d)(\d[\d,]*)", lambda m: (m.group(1) + core.an(m.group(2).replace(",", ""))[1:]) + " " + m.group(2), core.one(text))


def problems(item: Item, env: dict) -> list[core.Problem]:
    out = []
    for t in item.turns:
        p = core.Problem(ask=[tidy(fill(x, env)) for x in t.q], program=fill(t.v, env, True), expect=fill(t.a, env, True),
                         say=[tidy(fill(x, env)) for x in t.r])
        p.kind, p.family = item.file, item.name
        out.append(p)
    return out


def faults(item: Item, env: dict) -> str:
    """"" when every exchange of this draw is right; otherwise what is wrong."""
    said, shown, earlier_replies = "", "", ""
    for k, p in enumerate(problems(item, env), 1):
        at = f"exchange {k}: "
        if not p.ask or not p.say or any(not x for x in p.ask + p.say):
            return at + "a Q or an R is missing or empty"
        for x in p.ask + p.say + [p.program]:
            if "<|" in x or re.search(r"[{}]", x if x is not p.program else ""):
                return at + f"a mark or a brace is left: {x[:80]!r}"
        said += " " + " ".join(p.ask)
        if not p.program:
            if p.expect:
                return at + "A without V"
            shown += " " + " ".join(p.say)
            continue
        if not p.expect:
            return at + "V without A"
        if core.NO_CLOCK.search(p.program):
            return at + "the program reads the clock"
        if len(p.program) > core.MAX_PROGRAM_CHARS:
            return at + f"a program of {len(p.program)} characters"
        text = core.run_veri(p.program)
        got = core.answer_text(text)
        if got is None:
            return at + "the program fails: " + " / ".join(text.splitlines()[:4])[:260]
        if "evidence: unknown" in text:
            return at + "the answer is unknown: " + text[:120]
        if not core.same_answer(p.expect, got):
            return at + f"Veri answers {got[:120]!r}, A is {p.expect[:120]!r}"
        new = core.program_numbers(p.program) - said_numbers(said + " " + shown) - core.COMMON - set(item.also)
        if new:
            return at + f"the program holds {sorted(core.vnum(n) for n in new)}, which nobody said (a constant goes into `also:`)"
        shown += " " + text
        names = {str(x) for x in env.values() if isinstance(x, str) and re.fullmatch(r"[A-Z][a-z]+", x)} | set(core.NAMES)
        names -= set(core.MONTHS) | {d.capitalize() for d in core.WEEKDAYS}
        for s in p.say:
            if new := [n for n in names if re.search(rf"\b{n}\b", s) and not re.search(rf"\b{n}\b", said + " " + earlier_replies, re.I)]:
                return at + f"the reply names {new}, whom the user never mentioned"
            if bad := [n for n in core.unprinted(s, said + " " + shown) if n not in said_numbers(said)]:
                if not all(any(_clock(n, s)) for n in bad):
                    return at + f"the reply {s[:80]!r} says {[core.vnum(n) for n in bad]}, which Veri did not print: let the program print it"
        shown += " " + " ".join(p.say)
        earlier_replies += " " + " ".join(p.say)
    return ""


def _clock(n: Fraction, s: str):
    """A number that is part of a time of day: 7:05, 3 pm."""
    yield bool(re.search(rf"\b0?{n}(:\d\d|\s?[ap]m)|:0?{n}\b", s))


# ------------------------------------------------------------------------------------------------- modes

def files(names: list[str]) -> list[Path]:
    paths = [HERE / "free" / (n if n.endswith(".txt") else n + ".txt") for n in names] if names else sorted((HERE / "free").glob("*.txt"))
    if missing := [p.name for p in paths if not p.exists()]:
        raise SystemExit(f"no such file in free/: {missing}")
    return paths


def load(names: list[str]) -> list[Item]:
    items = [i for p in files(names) for i in read(p)]
    if twice := [k for k, n in Counter(i.id for i in items).items() if n > 1]:
        raise SystemExit(f"a name is used twice: {twice}")
    return items


def check(args) -> int:
    items = load(args.files)

    def one(item: Item) -> tuple[str, int]:
        seen = set()
        for k in range(args.draws):
            try:
                env = drawn(item, random.Random(f"check:{item.id}:{k}"))
                if why := faults(item, env):
                    return why + f"   with {({a: str(b) for a, b in env.items()})}", 0
                seen.add(problems(item, env)[0].ask[0])
            except Exception as e:  # noqa: BLE001 (an item's own expression can fail in any way)
                return f"{type(e).__name__}: {e}", 0
        return "", len(seen)
    with ThreadPoolExecutor(args.threads) as pool:
        got = list(pool.map(one, items))
    bad = [(i, w) for i, (w, _) in zip(items, got) if w]
    for i, w in bad:
        print(f"{i.id}: {w}")
    frames = Counter(core.frame(re.sub(r"\{[^{}]*\}", "9", i.turns[0].q[0])) for i in items if i.turns)
    for f, n in frames.most_common(8):
        if n > 2:
            print(f"{n} items share the frame {f[:100]!r}")
    plain = sum(not any(t.v for t in i.turns) for i in items)
    odd = {}
    for i in items:
        for k in range(40):
            try:
                texts = [x for p in problems(i, drawn(i, random.Random(f"odd:{i.id}:{k}"))) for x in p.ask + p.say]
            except (ZeroDivisionError, ValueError):
                break
            if m := next((m for x in texts for m in _MAYBE_ONE.finditer(x)), None):
                odd[i.id] = m.group(0)
                break
    if odd:
        print(f"a count of 1 with a plural? write {{n:s}}, or leave 1 out ({len(odd)} items): {dict(list(odd.items())[:12])}")
    still = [i.name for i, (w, n) in zip(items, got) if not w and n == 1 and any(t.v for t in i.turns)]
    if still:
        print(f"{len(still)} items with a program never change: {still[:10]}")
    print(f"{len(items)} items, {sum(len(i.turns) for i in items)} exchanges, {plain} plain, {len(bad)} with a fault")
    return 1 if bad else 0


def show(args) -> int:
    items = load(args.files[:1])
    for i in items:
        if len(args.files) > 1 and i.name not in args.files[1:]:
            continue
        env = drawn(i, random.Random(f"show:{i.id}:{args.seed}"))
        print(f"\n=== {i.name}")
        for p in problems(i, env):
            print("U:", p.ask[0])
            if p.program:
                print("V:", p.program, "\n=>", core.answer_text(core.run_veri(p.program)))
            print("B:", " || ".join(p.say))
    return 0


def blind(args) -> int:
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    for path in files(args.files):
        q, a = [], []
        for i in read(path):
            if not any(t.v for t in i.turns):
                continue
            ps = problems(i, drawn(i, random.Random(f"blind:{i.id}")))
            q.append(f"## {i.name}\n" + "\n".join(f"{k}. {p.ask[0]}" for k, p in enumerate(ps, 1)))
            a.append(f"## {i.name}\n" + "\n".join(f"{k}. {core.answer_text(core.run_veri(p.program)) if p.program else '-'}   | {p.say[0]}" for k, p in enumerate(ps, 1)))
        (out / f"{path.stem}.questions.md").write_text("\n\n".join(q) + "\n", encoding="utf-8")
        (out / f"{path.stem}.answers.md").write_text("\n\n".join(a) + "\n", encoding="utf-8")
        print(path.stem, len(q))
    return 0


def turns_of(item: Item, rng: random.Random, style: str) -> list[dict]:
    out = []
    for _ in range(20):
        env = drawn(item, rng)
        try:
            if not faults(item, env):
                break
        except ZeroDivisionError:
            pass
    else:
        raise ValueError(f"{item.id}: no draw of 20 is right")
    for p in problems(item, env):
        ask = rng.choice(p.ask)
        if "\n" not in ask:
            ask = gen.typed(rng, ask, style, gen.must_keep(ask, []))
        out.append({"from": "human", "value": ask})
        out.append({"from": "gpt", "value": gen.veri_turn(rng, p) if p.program else rng.choice(p.say)})
    return out


def run(args) -> int:
    items = load(args.files)
    train, test = [i for i in items if not i.held], [i for i in items if i.held]
    folder = HERE / "data" / "generated" / args.name
    folder.mkdir(parents=True, exist_ok=True)
    made = {}
    for part, its, draws, name in (("train", train, args.draws, "scripts.jsonl"), ("test", test, 1, "test.jsonl")):
        jobs = [(i, k) for i in its for k in range(draws if any(t.v for t in i.turns) else min(draws, args.plain))]

        def build(job) -> dict | None:
            item, k = job
            rng = random.Random(f"{args.seed}:{part}:{item.id}:{k}")
            style = rng.choices(["clean", "lower", "slips"], [60, 28, 12])[0]
            used, talk = [item], turns_of(item, rng, style)
            if part == "train" and rng.random() < args.join:  # something else after it, as talk goes
                other = rng.choice(its)
                if other is not item:
                    used.append(other)
                    talk += turns_of(other, rng, style)
            return {"id": f"free-{part}-{item.file}-{item.name}-{k}", "voice": False, "strand": "compute",
                    "spec": {"items": [u.id for u in used], "typing": style},
                    "conversations": [{"from": "system", "value": SYSTEM}] + talk}
        with ThreadPoolExecutor(args.threads) as pool:
            recs = list(pool.map(build, jobs))
        keys, kept = set(), []
        for r in recs:
            key = gen.same_key(r)
            if key not in keys:
                keys.add(key)
                kept.append(r)
        random.Random(args.seed).shuffle(kept)
        with open(folder / name, "w", encoding="utf-8", newline="\n") as f:
            f.writelines(json.dumps(r, ensure_ascii=False) + "\n" for r in kept)
        made[part] = (len(its), len(kept), len(recs) - len(kept))
    for part, (n, k, d) in made.items():
        print(f"{part}: {n} items, {k} conversations ({d} repeats left out)")
    print(folder)
    return 0


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("mode", choices=["check", "show", "blind", "run"])
    a.add_argument("files", nargs="*")
    a.add_argument("--draws", type=int, default=12)
    a.add_argument("--plain", type=int, default=4, help="draws of an item without a program")
    a.add_argument("--join", type=float, default=0.25, help="share of conversations that go on with another item")
    a.add_argument("--threads", type=int, default=12)
    a.add_argument("--seed", type=int, default=0)
    a.add_argument("--name", default="free")
    a.add_argument("--out", default="")
    args = a.parse_args()
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit({"check": check, "show": show, "blind": blind, "run": run}[args.mode](args))


if __name__ == "__main__":
    main()

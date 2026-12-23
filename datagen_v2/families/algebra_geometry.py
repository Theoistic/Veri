"""Unknowns from equations told in words, and lengths, areas, volumes and angles."""

from __future__ import annotations

import functools
import random
import re
from decimal import ROUND_DOWN, Decimal, localcontext
from fractions import Fraction as F

from core import Problem, an, and_list, dec, family, ident, money, people, pick, plural, spin, vnum

# ------------------------------------------------------------------------------------------------- helpers

_AN = re.compile(r"(?:\b(a)|(?:^|(?<=[.?!:] ))(A)) (?=8|1[18](?!\d)|(?!one\b|once\b|eu)[aeioAEIO]|u(?!ni|se|su|ti|ro|r))")


def _an(text: str) -> str:
    """"a 8 m ladder" is "an 8 m ladder", "a office" is "an office"."""
    return _AN.sub(lambda m: (m.group(1) or m.group(2)) + "n ", text)


def _fix(p: Problem) -> Problem:
    p.ask = [_an(x) for x in ([p.ask] if isinstance(p.ask, str) else p.ask)]
    p.say = [_an(x) for x in ([p.say] if isinstance(p.say, str) else p.say)]
    if p.clarify:
        p.clarify = tuple(_an(x) for x in p.clarify)
    p.follow = [_Follow(f) for f in p.follow]
    return p


class _Follow:
    """A follow-up with its articles put right and a word of thanks. It carries the code of the follow-up as written
    (`__code__`), so that `gen.py check` counts the numbers each follow-up brings at its own place in this file."""

    def __init__(self, f):
        self.f = f
        inner = (getattr(f, "__defaults__", None) or [f])[0]
        self.__code__ = getattr(inner, "__code__", None) or getattr(f, "__code__", None)

    def __call__(self, r):
        return _ack(r, _fix(self.f(r)))


_ACKS = ["OK. ", "Thanks. ", "Great. ", "Got it. ", "Nice. ", "Thanks! ", "Cool. ", "Perfect. "]


def _ack(rng, p: Problem) -> Problem:
    """A follow-up sometimes opens with a word of thanks."""
    p.ask = [(rng.choice(_ACKS) + x) if rng.random() < 0.3 else x for x in p.ask]
    return p


_SO = ["So ", "Then ", "In the end, ", "All in all, ", "Worked out, "]
_STARTS = ("The ", "It ", "It's ", "That ", "That's ", "They ", "They're ", "There ", "Each ", "You ", "Its ", "About ", "Roughly ",
           "Together ", "One ", "Every ", "Both ", "Half ")


def _so(p: Problem) -> Problem:
    """A reply to an opening question sometimes starts with "So" or "Then" (drawn from the reply itself, so a
    problem always gets the same one)."""
    r = random.Random(p.say[0])
    p.say = [(r.choice(_SO) + s[0].lower() + s[1:]) if s.startswith(_STARTS) and r.random() < 0.3 else s for s in p.say]
    return p


def fam(kind: str, weight: float = 1.0):
    """core.family, with the articles of every wording put right."""
    def wrap(fn):
        @functools.wraps(fn)
        def fixed(rng):
            return _so(_fix(fn(rng)))
        family(kind, weight)(fixed)
        return fixed
    return wrap


def cap(s: str) -> str:
    """The first letter made a capital, unless the text starts with an unknown such as "x^2" or "x satisfies"."""
    if s.startswith("<"):  # a text that opens with alternatives: each of them gets its capital
        depth, start, parts = 0, 1, []
        for i, ch in enumerate(s):
            if ch == "<":
                depth += 1
            elif ch == ">":
                depth -= 1
                if depth == 0:
                    parts.append(s[start:i])
                    return "<" + "|".join(cap(p) for p in parts) + ">" + s[i + 1:]
            elif ch == "|" and depth == 1:
                parts.append(s[start:i])
                start = i + 1
        return s
    if re.match(r"[nxy](?![a-z'])", s):
        return s
    return s[:1].upper() + s[1:]


def sp(rng, text: str) -> str:
    """spin, keeping the first letter as written (for a clause inside a sentence)."""
    return spin(rng, "\x00" + text)[1:].strip()


_REQ = [("Can you work out", "?"), ("Could you work out", "?"), ("Please work out", "."), ("Help me work out", "."),
        ("I need to know", "."), ("I'd like to know", "."), ("Can you tell me", "?"), ("Tell me", "."),
        ("Work out", "."), ("I want to know", "."), ("Could you figure out", "?"), ("Do you know", "?")]
_OPEN = ["", "", "", "", "", "Here's one: ", "Quick one: ", "Try this: ", "A question: ", "Puzzle: "]


def pose(rng, facts, qs, lead=None, shuffle=True, cond=True) -> str:
    """A question told in one of many forms: the facts as sentences then the question, one "if" sentence, the
    question first, or a request. facts are clauses (spun here, lower case unless a name); qs is a list of
    (direct question, the same as an indirect question), both without a mark; lead is a sentence (or a list of
    them) that always comes before the facts. shuffle when the facts may come in any order; cond when they read
    well after "if"."""
    fs = [sp(rng, f) for f in facts]
    if shuffle:
        rng.shuffle(fs)
    q, iq = rng.choice(qs)
    q, iq = sp(rng, q), sp(rng, iq)
    leads = [lead] if isinstance(lead, str) else list(lead or [])
    ld = "".join(cap(sp(rng, x)) + ". " for x in leads)
    said = " ".join(cap(x) + "." for x in fs)
    joined = and_list(fs)
    form = rng.choice([0, 1, 4, 5, 6, 7] + ([2, 3, 8] if cond else []))
    if form == 0:
        t = f"{ld}{said} {cap(q)}?"
    elif form == 1:
        t = f"{ld}{cap(joined)}. {cap(q)}?"
    elif form == 2:
        t = f"{ld}If {joined}, {q}?"
    elif form == 3:
        t = f"{ld}{cap(q)} if {joined}?"
    elif form == 4:
        t = f"{cap(q)}? {ld}{said}"
    elif form == 5:
        r, end = rng.choice(_REQ)
        t = f"{r} {iq}{end} {ld}{said}"
    elif form == 6:
        r, end = rng.choice(_REQ)
        t = f"{ld}{said} {r} {iq}{end}"
    elif form == 7:
        t = f"{ld}{cap(joined)}, so {q}?"
    else:
        t = f"{ld}Given that {joined}, {q}?"
    return cap(sp(rng, rng.choice(_OPEN) + t))


def P(rng, ask, program, expect, say, **kw) -> Problem:
    """A Problem whose ask (a template, a function giving a wording, or the wordings) and say (a template) are spun."""
    if callable(ask):
        asks = [ask(), ask()]
    elif isinstance(ask, str):
        asks = [spin(rng, ask), spin(rng, ask)]
    else:
        asks = list(ask)
    says = [spin(rng, say), spin(rng, say)] if isinstance(say, str) else [spin(rng, s) for s in say]
    if kw.get("clarify"):
        kw["clarify"] = tuple(spin(rng, x) for x in kw["clarify"])
    return Problem(ask=asks, program=program, expect=expect, say=says, **kw)


_PI = Decimal("3.14159265358979323846264338327950288419716939937510582097494459230781640628620899862803482534211706798")


def _trunc(x: Decimal, n: int) -> str:
    return f"≈ {x.quantize(Decimal(1).scaleb(-n), rounding=ROUND_DOWN):f}"


def est(a, n: int, pi_power: int = 0, root: bool = False, cube: bool = False) -> str:
    """What `estimate ... to n digits` prints for a * pi^pi_power, or sqrt(a) (cube root of a) when root (cube):
    "≈ 1.13", truncated."""
    with localcontext() as ctx:
        ctx.prec = 90
        a = F(a)
        x = Decimal(a.numerator) / Decimal(a.denominator)
        if root:
            x = x.sqrt()
        if cube:
            x = x ** (Decimal(1) / Decimal(3))
        x *= _PI ** pi_power
        return _trunc(x, n)


def est_num(s: str) -> str:
    """The digits of an estimate, for the reply."""
    return s.replace("≈", "").strip()


def finite(x) -> bool:
    """A fraction Veri prints as a finite decimal."""
    d = F(x).denominator
    for p in (2, 5):
        while d % p == 0:
            d //= p
    return d == 1


def square_root(x):
    """The exact rational square root of x, or None."""
    x = F(x)
    rn, rd = _isqrt(x.numerator), _isqrt(x.denominator)
    return F(rn, rd) if rn is not None and rd is not None else None


def _isqrt(n: int):
    r = int(n ** 0.5 + 0.5)
    for c in (r - 1, r, r + 1):
        if c >= 0 and c * c == n:
            return c
    return None


def pl(n, word: str) -> str:
    """"3 peaches", "1 candy", "2 candies"."""
    if F(n) == 1:
        return f"{vnum(n)} {word}"
    if word.endswith(("ch", "sh", "x", "s")):
        w = word + "es"
    elif word.endswith("y") and word[-2] not in "aeiou":
        w = word[:-1] + "ies"
    else:
        w = word + "s"
    return f"{vnum(n)} {w}"


def halves(rng, lo, hi):
    """A number from lo to hi in steps of a half."""
    return F(rng.randint(int(lo * 2), int(hi * 2)), 2)


def term(c, x: str = "x", first: bool = False, prog: bool = False) -> str:
    """One term of a typed equation: "+ 3x", "- 5", "2x"."""
    c = F(c)
    if c == 0:
        return ""
    sign = "-" if c < 0 else "+"
    a = abs(c)
    if x:
        if prog:
            body = x if a == 1 else f"{vnum(a)} * {x}"
        else:
            body = x if a == 1 else f"{vnum(a)}{x}"
    else:
        body = vnum(a)
    if first:
        return ("-" if c < 0 else "") + body
    return f"{sign} {body}"


def poly(cs: list, prog: bool) -> str:
    """a x^2 + b x + c, typed (`2x^2 - 5x + 3`) or as Veri (`2 * x^2 - 5 * x + 3`)."""
    parts, first = [], True
    for c, x in zip(cs, ["x^2", "x", ""]):
        if c == 0:
            continue
        parts.append(term(c, x, first, prog))
        first = False
    return " ".join(parts) or "0"


def m2(x, unit="m") -> str:
    return f"{vnum(x)} {unit}^2"


UNIT_WORD = {"m": ("metre", "metres"), "cm": ("centimetre", "centimetres")}


def sq(x, unit="m") -> str:
    """"14 square metres"."""
    one, many = UNIT_WORD[unit]
    return f"{vnum(x)} square {one if F(x) == 1 else many}"


def area_txt(x, unit="m") -> str:
    """An area as a question writes it: "12 m²" or "12 square metres", as a template."""
    return f"<{vnum(x)} {unit}²|{sq(x, unit)}>"


# ================================================================================================= algebra

@fam("algebra", 2)
def typed_linear(rng):
    form = rng.randrange(4)
    a = rng.randint(2, 12)
    x = F(rng.randint(-12, 30))
    if form == 0 and rng.random() < 0.25:
        x = F(rng.randint(1, 60), a)
    b = rng.randint(1, 40)
    if form == 0:
        lt, lp = f"{a}x + {b}", f"{a} * x + {b}"
        rhs = a * x + b
    elif form == 1:
        lt, lp = f"{a}x - {b}", f"{a} * x - {b}"
        rhs = a * x - b
    elif form == 2:
        lt, lp = f"{a}(x + {b})", f"{a} * (x + {b})"
        rhs = a * (x + b)
    else:
        d = rng.randint(1, a - 1)
        lt, lp = f"{a}x + {b}", f"{a} * x + {b}"
        e = a * x + b - d * x
        rt = f"{term(d, 'x', True)} {term(e, '')}".strip() if e != 0 else term(d, "x", True)
        rp = f"{term(d, 'x', True, True)} {term(e, '')}".strip() if e != 0 else term(d, "x", True, True)
    if form < 3:
        rt = rp = vnum(rhs)
    eq_t, eq_p = f"{lt} = {rt}", f"{lp} = {rp}"
    xs = vnum(x)
    lhs = lambda v: a * v + b if form in (0, 3) else a * v - b if form == 1 else a * (v + b)

    def check(v):
        def f(r2):
            vs, val = vnum(v), vnum(lhs(v))
            return P(r2, f"<Can you check it by putting x = {vs} back in?|Check it: what is {lt} when x is {vs}?|"
                         f"What does {lt} come to at x = {vs}?|Let's check. What's {lt} with x = {vs}?|"
                         f"Plug x = {vs} into the left side. What do you get?|Does it work? Work out {lt} for x = {vs}.>",
                     f"let x = {vs}\nanswer {lp}", val,
                     f"<With x = {vs} the left side is {val}<, so it checks out|, as it should|>.|"
                     f"It gives {val}<, as it should|, so it works|>.|The left side comes to {val}.|"
                     f"Putting {vs} in gives {val}.|That makes it {val}, so x = {vs} is right.|It works out to {val}.>")
        return f

    def other_rhs(r2):
        x2 = F(pick(r2, [k for k in range(-10, 40) if k != x]))
        r = vnum(lhs(x2))
        return P(r2, f"<And if it equalled {r} instead?|What if the right side were {r}?|"
                     f"Same left side, but equal to {r}. What's x then?|Now try {lt} = {r}.|And {lt} = {r}?|"
                     f"What about if it came to {r}?>",
                 f"answer solve {lp} = {r} for x", f"x = {vnum(x2)}",
                 f"<Then x = {vnum(x2)}.|That gives x = {vnum(x2)}.|This time x is {vnum(x2)}.|In that case x = {vnum(x2)}.>",
                 follow=[check(x2)])

    return P(
        rng, lambda: pose(rng, [f"<{eq_t}|x satisfies {eq_t}|we know that {eq_t}|the equation is {eq_t}>"],
                          [("what is x", "what x is"), ("what does x equal", "what x equals"),
                           ("what must x be", "what x must be"), ("which number is x", "which number x is"),
                           ("what value does x have", "what value x has"), ("can you solve it for x", "how to solve it for x")]),
        f"answer solve {eq_p} for x", f"x = {xs}",
        f"<So x = {xs}.|The solution is x = {xs}.|That gives x = {xs}.|It comes out as x = {xs}.|"
        f"The answer is x = {xs}.|Solving it, x = {xs}.|Then x is {xs}.|It's x = {xs}.|Here x must be {xs}.|"
        f"One solution: x = {xs}.>",
        follow=[check(x)] + ([other_rhs] if form < 3 else []),
    )


_THINK = [
    # (I do it, someone does it, it is done to a number, program with n, value, n must be a multiple of)
    ("multiply it by {a} and add {b}", "multiplies it by {a} and adds {b}", "multiplied by {a} and then increased by {b}",
     "{a} * n + {b}", lambda n, a, b: a * n + b, 1),
    ("multiply it by {a} and subtract {b}", "multiplies it by {a} and subtracts {b}",
     "multiplied by {a} and then decreased by {b}", "{a} * n - {b}", lambda n, a, b: a * n - b, 1),
    ("add {b} and then multiply by {a}", "adds {b} and then multiplies by {a}", "increased by {b} and then multiplied by {a}",
     "{a} * (n + {b})", lambda n, a, b: a * (n + b), 1),
    ("subtract {b} and multiply the result by {a}", "subtracts {b} and multiplies the result by {a}",
     "decreased by {b} and then multiplied by {a}", "{a} * (n - {b})", lambda n, a, b: a * (n - b), 1),
    ("divide it by {a} and add {b}", "divides it by {a} and adds {b}", "divided by {a} and then increased by {b}",
     "n / {a} + {b}", lambda n, a, b: F(n, a) + b, 0),
    ("double it and take away {b}", "doubles it and takes away {b}", "doubled and then decreased by {b}",
     "2 * n - {b}", lambda n, a, b: 2 * n - b, 1),
]


@fam("algebra", 2)
def think_of_number(rng):
    k = rng.randrange(len(_THINK))
    w1, w3, wp, pr, val, mult = _THINK[k]
    a, b = rng.randint(2, 9), rng.randint(1, 30)
    step = a if mult == 0 else 1
    make = lambda j: step * j + (b if k == 3 else 0)
    n = make(rng.randint(1, 30))
    r = val(n, a, b)
    prog = pr.format(a=a, b=b)
    me, you, pas = w1.format(a=a, b=b), w3.format(a=a, b=b), wp.format(a=a, b=b)
    p = people(rng, 1)[0]
    rv = vnum(r)

    def forward(m):
        def f(r2):
            return P(r2, f"<And what would {m} give?|What do you get if you do that to {m}?|"
                         f"Same steps, starting from {m}: what comes out?|And starting with {m}?|Try it on {m}. What's the result?>",
                     f"let n = {m}\nanswer {prog}", vnum(val(m, a, b)),
                     f"<{m} gives {vnum(val(m, a, b))}.|You'd get {vnum(val(m, a, b))}.|That comes out as {vnum(val(m, a, b))}.>")
        return f

    def again(r2):
        n2 = pick(r2, [make(j) for j in range(1, 40) if make(j) != n])
        r_2 = vnum(val(n2, a, b))
        return P(r2, f"<And if the result were {r_2}?|What if it came out as {r_2} instead?|And if the answer had been {r_2}?|"
                     f"Same steps, but ending at {r_2}. What was the number?|Suppose the result is {r_2}. What's the number then?>",
                 f"answer solve {prog} = {r_2} for n", f"n = {n2}",
                 f"<Then the number is {n2}.|It would be {n2}.|That one starts from {n2}.|Then it's {n2}.>",
                 follow=[forward(pick(r2, [j for j in range(1, 50) if j not in (n, n2)]))])

    form = rng.randrange(4)
    if form == 0:
        ask = lambda: spin(rng, f"<I'm thinking of|I've picked|I have chosen> a <number|whole number|secret number>. "
                                f"<If I {me}, I get {rv}.|When I {me}, the result is {rv}.|I {me}, and I get {rv}.> "
                                f"<What is my number?|What number did I start with?|Which number did I pick?|"
                                f"Can you find my number?|What was it?>")
    elif form == 1:
        ask = lambda: spin(rng, f"<Think of a number, {me}, and you get {rv}. What was the number?|"
                                f"What number gives {rv} if you {me}?|Which number do I start with if I {me} and end up with {rv}?|"
                                f"If you {me} and get {rv}, what number did you start with?>")
    elif form == 2:
        ask = lambda: spin(rng, f"<{p} thinks of a number, {you}, and gets {rv}.|{p} picks a number, {you}, and ends up with {rv}.|"
                                f"{p} has a secret number. {p} {you} and gets {rv}.> "
                                f"<What number did {p} start with?|What is {p}'s number?|Which number did {p} pick?|What was it?>")
    else:
        ask = lambda: spin(rng, f"<A number is {pas}, and the result is {rv}.|When a number is {pas}, the result is {rv}.|"
                                f"A number {pas} gives {rv}.|If a number is {pas}, you get {rv}.> "
                                f"<What is the number?|Find the number.|What number was it?|Which number is it?>")
    return P(
        rng, ask, f"answer solve {prog} = {rv} for n", f"n = {n}",
        f"<The number is {n}.|It's {n}.|It was {n}.|The starting number is {n}.|That's {n}.|The number must be {n}.|"
        f"Working back, it's {n}.|The answer is {n}.|It started as {n}.|So the number was {n}.|It is {n}.|Then it is {n}.|"
        f"It must have been {n}.|That gives {n} as the number.|Only {n} works.>",
        follow=[again, forward(pick(rng, [j for j in range(1, 50) if j != n]))], keep=["number"],
    )


_HEADS = [
    # plural a, plural b, one a, one b, parts each, what is counted, what the whole is called, who has them
    ("chickens", "rabbits", "chicken", "rabbit", 2, 4, "legs", "heads", "<a farm has|a farmer keeps|there's a yard with> chickens and rabbits"),
    ("ducks", "cows", "duck", "cow", 2, 4, "legs", "heads", "<a field has|in a field there are|a farm keeps> ducks and cows"),
    ("ostriches", "goats", "ostrich", "goat", 2, 4, "legs", "heads", "<a petting zoo has|a petting zoo keeps> ostriches and goats"),
    ("spiders", "beetles", "spider", "beetle", 8, 6, "legs", "creatures", "<a jar holds|a glass box at the museum holds|a tank has> spiders and beetles"),
    ("bicycles", "tricycles", "bicycle", "tricycle", 2, 3, "wheels", "cycles", "<a shop sells|a hire shop has|a shed holds> bicycles and tricycles"),
    ("cars", "motorbikes", "car", "motorbike", 4, 2, "wheels", "vehicles", "<a car park holds|a garage has|a street has> cars and motorbikes parked"),
    ("stools", "chairs", "stool", "chair", 3, 4, "legs", "seats", "<a cafe has|a bar has|a kitchen has> stools and chairs"),
]


@fam("algebra", 3)
def heads_and_legs(rng):
    a, b, sa, sb, pa, pb, part, whole, intro = pick(rng, _HEADS)
    x, y = rng.randint(1, 40), rng.randint(1, 40)
    total, parts = x + y, pa * x + pb * y
    prog = lambda p: f"answer solve [{a} + {b} = {total}, {pa} * {a} + {pb} * {b} = {p}] for [{a}, {b}]"
    each = f"<each {sa} has {pa} {part} and each {sb} has {pb}|{a} have {pa} {part} and {b} have {pb}|{an(sa)} {sa} has {pa} {part} and {an(sb)} {sb} has {pb}>"
    f_total = f"<there are {total} {whole}|I count {total} {whole}|there are {total} {whole} in all|{total} {whole} can be counted>"
    f_parts = f"<there are {parts} {part}|I count {parts} {part}|they have {parts} {part} between them|there are {parts} {part} altogether>"
    qs = [("how many {a} and how many {b} are there".format(a=a, b=b), f"how many {a} and how many {b} there are"),
          ("how many of each are there", "how many of each there are"), (f"how many {a} are there", f"how many {a} there are"),
          ("how many of each kind are there", "how many of each kind there are")]

    def legs_of(y2, kk=None):
        def f(r2):
            n_a = total - y2
            return P(r2, f"<And how many {part} do the {a} have then?|How many of those {part} belong to the {a}?|"
                         f"And the {a}' {part} come to how many?|So how many {part} are on the {a}?|And how many {part} is that for the {a}?>",
                     f"answer {pa} * {n_a}", str(pa * n_a),
                     f"<The {a} have {pa * n_a} {part}.|{pa * n_a} of them.|That's {pa * n_a} {part}.>")
        return f

    def other_parts(r2):
        y2 = pick(r2, [j for j in range(1, total) if j != y])
        p2 = pa * (total - y2) + pb * y2
        return P(r2, f"<And with {p2} {part}?|What if there were {p2} {part} instead?|Same number of {whole}, but {p2} {part}?|"
                     f"Now say there are {p2} {part}. How many of each?|And if I counted {p2} {part}?|How about {p2} {part}?|"
                     f"What if the {part} came to {p2} in all?>",
                 prog(p2), f"{a} = {total - y2}, {b} = {y2}",
                 f"<Then there would be {total - y2} {a} and {y2} {b}.|{total - y2} {a} and {y2} {b}.|That makes {total - y2} {a} and {y2} {b}.>",
                 follow=[legs_of(y2)])

    return P(
        rng, lambda: pose(rng, [f_total, f_parts], qs, lead=[intro, each]),
        prog(parts), f"{a} = {x}, {b} = {y}",
        f"<There are {x} {a} and {y} {b}.|{x} {a} and {y} {b}.|That's {x} {a} and {y} {b}.|"
        f"There must be {x} {a} and {y} {b}.|It works out to {x} {a} and {y} {b}.|So {x} {a} and {y} {b}.|"
        f"The answer is {x} {a} and {y} {b}.|I make it {x} {a} with {y} {b}.|You have {x} {a} and {y} {b}.>",
        follow=[other_parts, legs_of(y)] if total > 2 else [legs_of(y)],
        clarify=(pose(rng, [f_parts], qs, lead=[intro, each]),
                 f"<How many {whole} are there altogether?|How many {whole} are there in all?|And how many {whole} are there?>",
                 f"<{total} {whole}.|There are {total}.|{total}.>"),
        keep=[a, b],
    )


@fam("algebra", 2)
def tickets(rng):
    venue = pick(rng, ["school play", "museum", "zoo", "cinema", "concert", "football match", "theatre", "circus"])
    pa = pick(rng, [F(rng.randint(8, 30)), F(rng.randint(16, 60), 2)])
    pc = pick(rng, [F(k, 2) for k in range(4, int(pa * 2))])
    x, y = rng.randint(5, 300), rng.randint(5, 300)
    n, total = x + y, pa * x + pc * y
    prog = lambda t: f"answer solve [adults + children = {n}, {vnum(pa)} * adults + {vnum(pc)} * children = {vnum(t)}] for [adults, children]"
    f_n = f"<the {venue} sold {n} tickets|{n} tickets were sold for the {venue}|the {venue} sold {n} tickets in all>"
    f_t = f"<the takings were {money(total)}|the tickets brought in {money(total)}|they took {money(total)} in total>"
    f_p = f"<adult tickets cost {money(pa)} and child tickets {money(pc)}|an adult pays {money(pa)} and a child {money(pc)}|" \
          f"tickets are {money(pa)} for adults and {money(pc)} for children>"
    qs = [("how many of each were sold", "how many of each were sold"),
          ("how many adult and how many child tickets were sold", "how many adult and how many child tickets were sold"),
          ("how many adults and how many children came", "how many adults and how many children came"),
          ("how many tickets of each kind were sold", "how many tickets of each kind were sold")]

    def adult_money(xx):
        def f(r2):
            return P(r2, "<And how much of that came from adults?|How much did the adult tickets bring in?|"
                         "What did the adult tickets take, then?|And the adults' share of the money?>",
                     f"answer {xx} * {vnum(pa)}", vnum(xx * pa),
                     f"<The adult tickets took {money(xx * pa)}.|{money(xx * pa)} from adults.|That's {money(xx * pa)}.>")
        return f

    def other_total(r2):
        y2 = pick(r2, [j for j in range(1, n) if j != y])
        t2 = pa * (n - y2) + pc * y2
        return P(r2, f"<And if they had taken {money(t2)}?|What if the takings were {money(t2)}?|"
                     f"Same {n} tickets, but {money(t2)} taken. How many of each?|And with {money(t2)} in total?|"
                     f"Suppose the total was {money(t2)} instead?|How about {money(t2)}?|What if they had only taken {money(t2)}?>",
                 prog(t2), f"adults = {n - y2}, children = {y2}",
                 f"<Then {n - y2} adult and {y2} child tickets were sold.|{n - y2} adults and {y2} children.|"
                 f"That would be {n - y2} adults and {y2} children.>",
                 follow=[adult_money(n - y2)])

    return P(
        rng, lambda: pose(rng, [f_n, f_t, f_p], qs),
        prog(total), f"adults = {x}, children = {y}",
        f"<{x} adult tickets and {y} child tickets.|They sold {x} adult and {y} child tickets.|"
        f"There were {x} adults and {y} children.|That's {x} adult tickets and {y} for children.|"
        f"The {venue} sold {x} adult tickets and {y} child tickets.|So {x} adults and {y} children came.|"
        f"It works out to {x} adults with {y} children.|The answer is {x} adult and {y} child tickets.>",
        follow=[other_total, adult_money(x)],
        clarify=(pose(rng, [f_n, f_p], qs),
                 "<How much did the tickets bring in altogether?|What were the total takings?|How much money was taken in all?>",
                 f"<{money(total)}.|They took {money(total)}.|{money(total)} in total.>"),
        keep=["adult", "child"],
    )


def money_count(k, d, what):
    """"1 $5 note", "3 $5 notes"."""
    return f"{k} ${d} {what[:-1] if k == 1 else what}"


_COINS = [(1, 2, "coins", "ones", "twos"), (2, 5, "coins", "twos", "fives"), (5, 10, "notes", "fives", "tens"),
          (10, 20, "notes", "tens", "twenties"), (20, 50, "notes", "twenties", "fifties"), (1, 5, "coins", "ones", "fives")]


@fam("algebra", 2)
def coins_two_kinds(rng):
    d1, d2, what, v1, v2 = pick(rng, _COINS)
    one = what[:-1]
    who = people(rng, 1)[0]
    x, y = rng.randint(1, 30), rng.randint(1, 30)
    n, t = x + y, d1 * x + d2 * y
    prog = lambda tt: f"answer solve [{v1} + {v2} = {n}, {d1} * {v1} + {d2} * {v2} = {tt}] for [{v1}, {v2}]"
    holder = pick(rng, [f"{who} has", "I have", "my wallet holds" if what == "notes" else "my jar holds",
                        "the till holds", f"{who}'s purse holds"])
    f_n = f"{holder} {n} {what}"
    f_kind = f"<each one is either a ${d1} or a ${d2} {one}|they are all ${d1} and ${d2} {what}|there are only ${d1} and ${d2} {what}>"
    f_t = f"<they are worth ${t}|they add up to ${t}|together they make ${t}|the total is ${t}>"
    qs = [("how many of each are there", "how many of each there are"),
          (f"how many {v1} and how many {v2} are there", f"how many {v1} and how many {v2} there are"),
          ("how many of each kind are there", "how many of each kind there are"),
          (f"how many ${d1} {what} are there", f"how many ${d1} {what} there are")]

    def worth(yy):
        def f(r2):
            return P(r2, f"<And how much are the {v2} worth together?|What are the ${d2} {what} worth in all?|"
                         f"How much money is in {v2}?|And the value of the {v2}?>",
                     f"answer {d2} * {yy}", str(d2 * yy),
                     f"<The {v2} are worth ${d2 * yy}.|${d2 * yy}.|That's ${d2 * yy} in {v2}.>")
        return f

    def other(r2):
        y2 = pick(r2, [j for j in range(1, n) if j != y])
        t2 = d1 * (n - y2) + d2 * y2
        return P(r2, f"<And if they were worth ${t2}?|What if the {n} {what} added up to ${t2}?|"
                     f"Same {n} {what}, but worth ${t2}. How many of each?|And with a total of ${t2}?|How about ${t2}?|"
                     f"Suppose they came to ${t2} instead. What then?>",
                 prog(t2), f"{v1} = {n - y2}, {v2} = {y2}",
                 f"<Then there are {money_count(n - y2, d1, what)} and {money_count(y2, d2, what)}.|"
                 f"{money_count(n - y2, d1, what)} and {money_count(y2, d2, what)}.>",
                 follow=[worth(y2)])

    return P(
        rng, lambda: pose(rng, [f_kind, f_t], qs, lead=f_n),
        prog(t), f"{v1} = {x}, {v2} = {y}",
        f"<{money_count(x, d1, what)} and {money_count(y, d2, what)}.|There are {money_count(x, d1, what)} and {money_count(y, d2, what)}.|"
        f"That's {money_count(x, d1, what)} with {money_count(y, d2, what)}.|So {money_count(x, d1, what)} and {money_count(y, d2, what)}.|"
        f"It must be {money_count(x, d1, what)} and {money_count(y, d2, what)}.|The answer is {x} {v1} and {y} {v2}.|"
        f"I make it {x} {v1} and {y} {v2}.|You have {x} {v1} and {y} {v2}.>",
        follow=([other] if n > 2 else []) + [worth(y)],
    )


_ITEMS = [("apple", 30, 120), ("pear", 30, 120), ("orange", 40, 150), ("banana", 20, 90), ("lemon", 30, 100),
          ("muffin", 150, 400), ("cookie", 50, 250), ("notebook", 150, 600), ("pen", 50, 300), ("mug", 300, 1200),
          ("candle", 200, 900), ("sandwich", 300, 800), ("coffee", 200, 500), ("croissant", 100, 350)]


@fam("algebra", 2)
def two_baskets(rng):
    (i1, lo1, hi1), (i2, lo2, hi2) = rng.sample(_ITEMS, 2)
    p1, p2 = F(rng.randint(lo1 // 5, hi1 // 5) * 5, 100), F(rng.randint(lo2 // 5, hi2 // 5) * 5, 100)
    while True:
        a1, b1, a2, b2 = (rng.randint(1, 6) for _ in range(4))
        if a1 * b2 != a2 * b1:
            break
    t1, t2 = a1 * p1 + b1 * p2, a2 * p1 + b2 * p2
    v1, v2 = ident(i1), ident(i2)
    who = people(rng, 2)
    c = lambda k, v: v if k == 1 else f"{k} * {v}"
    prog = (f"answer solve [{c(a1, v1)} + {c(b1, v2)} = {vnum(t1)}, {c(a2, v1)} + {c(b2, v2)} = {vnum(t2)}] "
            f"for [{v1}, {v2}]")
    items = lambda k1, k2: f"{pl(k1, i1)} and {pl(k2, i2)}"

    def bought(w, t, k1, k2):
        return (f"<{w} pays {money(t)} for {items(k1, k2)}|{w} spends {money(t)} on {items(k1, k2)}|"
                f"{w} buys {items(k1, k2)} for {money(t)}|{items(k1, k2)} cost {w} {money(t)}>")

    qs = [(f"what does one {i1} cost, and one {i2}", f"what one {i1} costs and what one {i2} costs"),
          (f"how much is one {i1} and how much is one {i2}", f"how much one {i1} is and how much one {i2} is"),
          ("what is the price of each", "the price of each"), (f"what does each {i1} and each {i2} cost", f"what each {i1} and each {i2} costs")]

    def change(tot):
        def f(r2):
            note = next(k for k in (5, 10, 20, 50, 100) if k >= tot)
            return P(r2, f"<And the change from a ${note} note?|If I pay with ${note}, what's my change?|"
                         f"How much change from ${note}?|What's left of ${note} after that?>",
                     f"answer {note} - {vnum(tot)}", vnum(note - tot),
                     f"<{money(note - tot)} change.|You'd get {money(note - tot)} back.|The change is {money(note - tot)}.>")
        return f

    def basket(r2):
        c1, c2 = r2.randint(1, 8), r2.randint(1, 8)
        tot = c1 * p1 + c2 * p2
        return P(r2, f"<So what would {items(c1, c2)} cost?|And how much for {items(c1, c2)}?|"
                     f"Then what do {items(c1, c2)} come to?|What would I pay for {items(c1, c2)}?|And {items(c1, c2)}?>",
                 f"answer {c1} * {vnum(p1)} + {c2} * {vnum(p2)}", vnum(tot),
                 f"<That would be {money(tot)}.|{money(tot)}.|They'd come to {money(tot)}.|You'd pay {money(tot)}.>",
                 follow=[change(tot)] if tot < 100 and tot not in (5, 10, 20, 50, 100) else [])

    def gap(r2):
        hi, lo, ph, plo = (i1, i2, p1, p2) if p1 >= p2 else (i2, i1, p2, p1)
        return P(r2, f"<How much more is one {hi} than one {lo}?|What's the difference between the two prices?|"
                     f"By how much does one {hi} cost more than one {lo}?|And the gap between the prices?>",
                 f"answer {vnum(ph)} - {vnum(plo)}", vnum(ph - plo),
                 f"<One {hi} costs {money(ph - plo)} more.|The difference is {money(ph - plo)}.|{money(ph - plo)}.>")

    return P(
        rng, lambda: pose(rng, [bought(who[0], t1, a1, b1), bought(who[1], t2, a2, b2)], qs, cond=True),
        prog, f"{v1} = {vnum(p1)}, {v2} = {vnum(p2)}",
        f"<One {i1} costs {money(p1)} and one {i2} costs {money(p2)}.|{cap(i1)}: {money(p1)}, {i2}: {money(p2)}.|"
        f"{an(i1).capitalize()} {i1} is {money(p1)} and {an(i2)} {i2} is {money(p2)}.|They cost {money(p1)} for each {i1} and {money(p2)} for each {i2}.|"
        f"So {money(p1)} {an(i1)} {i1} and {money(p2)} {an(i2)} {i2}.|The {i1} is {money(p1)}, the {i2} {money(p2)}.|"
        f"Each {i1} costs {money(p1)}; each {i2} costs {money(p2)}.|That makes {money(p1)} per {i1} and {money(p2)} per {i2}.>",
        follow=[basket] + ([gap] if p1 != p2 else []),
    )


@fam("algebra", 2)
def sum_and_difference(rng):
    b = rng.randint(1, 200)
    d = rng.randint(1, 80)
    a = b + d
    s = a + b
    if rng.random() < 0.5:
        def product(r2):
            return P(r2, "<And what's their product?|What do they give multiplied together?|And if you multiply them?|"
                         "What's one times the other?>",
                     f"answer {a} * {b}", str(a * b),
                     f"<{a} times {b} is {a * b}.|Their product is {a * b}.|{a * b}.|Multiplied, they make {a * b}.>")

        def other(r2):
            d2 = pick(r2, [k for k in range(2, s, 2) if k != d] if s % 2 == 0 else [k for k in range(1, s, 2) if k != d])
            return P(r2, f"<And if they differed by {d2}?|What if the difference were {d2} instead?|"
                         f"Same sum, but a difference of {d2}?|Now make the difference {d2}. What are they?>",
                     f"answer solve [a + b = {s}, a - b = {d2}] for [a, b]",
                     f"a = {(s + d2) // 2}, b = {(s - d2) // 2}",
                     f"<Then they'd be {(s + d2) // 2} and {(s - d2) // 2}.|{(s + d2) // 2} and {(s - d2) // 2}.|"
                     f"That gives {(s + d2) // 2} and {(s - d2) // 2}.>")

        return P(
            rng, lambda: pose(rng, [f"<two numbers add up to {s}|the sum of two numbers is {s}|two numbers have a sum of {s}>",
                                    f"<they differ by {d}|their difference is {d}|one is {d} more than the other>"],
                              [("what are the numbers", "what the numbers are"), ("which two numbers are they", "which two numbers they are"),
                               ("what are they", "what they are"), ("what are the two numbers", "what the two numbers are")],
                              shuffle=False),
            f"answer solve [a + b = {s}, a - b = {d}] for [a, b]", f"a = {a}, b = {b}",
            f"<The numbers are {a} and {b}.|They're {a} and {b}.|{a} and {b}.|It's {a} and {b}.|"
            f"The larger is {a} and the smaller {b}.|So {a} and {b}.|That gives {a} and {b}.|The two numbers are {a} and {b}.>",
            follow=[product] + ([other] if s > 3 else []),
        )
    p, q = people(rng, 2)
    thing = pick(rng, ["stickers", "marbles", "stamps", "cards", "books", "shells", "coins", "beads"])
    vp, vq = ident(p), ident(q)

    def give(r2):
        g = r2.randint(1, b)
        return P(r2, f"<If {q} then gives {p} {g}, how many does each have?|And after {q} hands {g} to {p}?|"
                     f"Then {q} gives {g} of them to {p}. How many does each have now?|What if {q} passes {g} to {p}?>",
                 f"answer ({vp}: {a} + {g}, {vq}: {b} - {g})", f"({vp}: {a + g}, {vq}: {b - g})",
                 f"<{p} would have {a + g} and {q} {b - g}.|Then {p} has {a + g} and {q} has {b - g}.|{a + g} for {p}, {b - g} for {q}.>")

    def gap(r2):
        return P(r2, f"<How many would {p} have to give {q} to make it even?|How many should {p} hand over so they have the same?|"
                     f"And to even it out, how many must {p} give {q}?>",
                 f"answer ({a} - {b}) / 2", vnum(F(a - b, 2)),
                 f"<{p} would give {vnum(F(a - b, 2))}.|{vnum(F(a - b, 2))} of them.|Half the gap: {vnum(F(a - b, 2))}.>")

    return P(
        rng, lambda: pose(rng, [f"<{p} and {q} have {s} {thing} between them|together {p} and {q} own {s} {thing}|{p} and {q} have {s} {thing} in total>",
                                f"<{p} has {d} more than {q}|{q} has {d} fewer than {p}|{p} has {d} {thing} more than {q}>"],
                          [("how many does each have", "how many each has"), (f"how many {thing} does each of them have", f"how many {thing} each of them has"),
                           (f"how many does {p} have, and how many does {q} have", f"how many {p} has and how many {q} has")]),
        f"answer solve [{vp} + {vq} = {s}, {vp} = {vq} + {d}] for [{vp}, {vq}]",
        f"{vp} = {a}, {vq} = {b}",
        f"<{p} has {a} and {q} has {b}.|{q} has {b}, so {p} has {a}.|{p}: {a}, {q}: {b}.|It's {a} for {p} and {b} for {q}.|"
        f"That gives {p} {a} and {q} {b}.|So {p} has {a} {thing} and {q} has {b}.|{a} belong to {p} and {b} to {q}.|"
        f"The split is {a} and {b}, with {p} having more.>",
        follow=[give] + ([gap] if d % 2 == 0 else []), keep=["more"],
    )


_ORD = {2: "two", 3: "three", 4: "four", 5: "five"}


@fam("algebra", 2)
def consecutive_numbers(rng):
    k = rng.randint(2, 5)
    kind = pick(rng, ["", "", "even ", "odd "])
    step = 1 if not kind else 2
    n = rng.randint(1, 400)
    if kind == "even " and n % 2:
        n += 1
    if kind == "odd " and n % 2 == 0:
        n += 1
    nums = [n + step * i for i in range(k)]
    s = sum(nums)
    eq = " + ".join("n" if i == 0 else f"(n + {step * i})" for i in range(k))
    lst = "[" + ", ".join("first" if i == 0 else f"first + {step * i}" for i in range(k)) + "]"
    prog = lambda total: f"let first = solution(solve {eq} = {total} for n)\nanswer {lst}"
    exp = lambda xs: "[" + ", ".join(map(str, xs)) + "]"
    said = lambda xs: ", ".join(map(str, xs[:-1])) + f" and {xs[-1]}"
    word = "whole numbers" if not kind else "numbers"
    K = _ORD[k]
    what = f"{K} consecutive {kind}{word}"

    def other(r2):
        n2 = pick(r2, [j for j in range(1, 200) if j % step == n % step and j != n])
        xs = [n2 + step * i for i in range(k)]
        return P(r2, f"<And if they added up to {sum(xs)}?|What if the total were {sum(xs)}?|And {K} that sum to {sum(xs)}?|"
                     f"Same again, but adding up to {sum(xs)}?>",
                 prog(sum(xs)), exp(xs),
                 f"<Then they'd be {said(xs)}.|{cap(said(xs))}.|They are {said(xs)}.>")

    def product(r2):
        val = 1
        for v in nums:
            val *= v
        return P(r2, "<And what do they make multiplied together?|What's their product?|Multiply them: what do you get?|"
                     "And their product?>",
                 "answer " + " * ".join(map(str, nums)), str(val),
                 f"<Their product is {val}.|Multiplied together they make {val}.|{val}.>")

    def largest(r2):
        return P(r2, "<Which is the biggest of them?|And the largest one?|What's the last of them?|The biggest is which?>",
                 f"answer {nums[0]} + {step * (k - 1)}", str(nums[-1]),
                 f"<The largest is {nums[-1]}.|{nums[-1]}.|It's {nums[-1]}.>")

    return P(
        rng, lambda: (spin(rng, f"<Find {what} whose sum is {s}.|<Which|What> {what} <add up to|sum to|make> {s}?|"
                                f"I added up {what} and got {s}. <What were they?|Which ones were they?>|"
                                f"{s} is the sum of {what}. <Which ones?|What are they?>|Can you find {what} that add up to {s}?|"
                                f"I need {what} with a total of {s}. What are they?>") if rng.random() < 0.3 else
                      pose(rng, [f"<{what} add up to {s}|the sum of {what} is {s}|{what} have a sum of {s}|{what} make {s} together>"],
                           [("what are they", "what they are"), ("which numbers are they", "which numbers they are"),
                            ("what are the numbers", "what the numbers are"), ("which are they", "which they are")])),
        prog(s), exp(nums),
        f"<They are {said(nums)}.|The numbers are {said(nums)}.|{cap(said(nums))}.|It's {said(nums)}.|"
        f"That's {said(nums)}.|So {said(nums)}.|They're {said(nums)}, adding up to {s}.|The answer is {said(nums)}.|"
        f"Then they are {said(nums)}.|It is {said(nums)}.|These work: {said(nums)}.|Only {said(nums)} fit.>",
        follow=[other, product, largest] if k <= 3 else [other, largest], keep=["consecutive"],
    )


@fam("algebra", 2)
def rectangle_sides(rng):
    form = rng.randrange(3)
    thing = pick(rng, ["garden", "room", "field", "patio", "rug", "table top", "vegetable bed", "poster"])
    unit = "cm" if thing in ("rug", "table top", "poster") and form else "m"
    w = rng.randint(2, 14)
    lead = f"<I have|We have|There's|My neighbour has|The plan shows> a rectangular {thing}"
    if form == 0:
        d = rng.randint(1, 10)
        ln = w + d
        area = w * ln
        cond = f"length = width + {d} and width * length = {area}"
        rng_hi = area
        facts = [f"<it is {d} {unit} longer than it is wide|its length is {d} {unit} more than its width|it is {d} {unit} longer than its width>",
                 f"<its area is {area_txt(area, unit)}|it covers {area_txt(area, unit)}|it has an area of {area_txt(area, unit)}>"]
    elif form == 1:
        k = rng.randint(2, 5)
        ln = k * w
        per = 2 * (w + ln)
        cond = f"length = {k} * width and 2 * (width + length) = {per}"
        rng_hi = per
        facts = [f"<its perimeter is {per} {unit}|it is {per} {unit} all the way round|the distance round it is {per} {unit}>",
                 f"<it is {k} times as long as it is wide|its length is {k} times its width|the length is {k} times the width>"]
    else:
        ln = w + rng.randint(1, 12)
        per, area = 2 * (w + ln), w * ln
        cond = f"width < length and 2 * (width + length) = {per} and width * length = {area}"
        rng_hi = per  # a bound that is given, not half of it worked out in the head
        facts = [f"<its area is {area_txt(area, unit)}|it has an area of {area_txt(area, unit)}>",
                 f"<its perimeter is {per} {unit}|it is {per} {unit} all the way round|it has a perimeter of {per} {unit}>"]
    prog = f"answer find width, length in 1..{rng_hi}\n  where {cond}"
    qs = [("how wide and how long is it", "how wide and how long it is"), ("what are its width and length", "its width and length"),
          ("what are its sides", "how long its sides are"), ("what size is it", "what size it is"),
          ("how long are its sides", "how long its sides are")]

    def perimeter(r2):
        return P(r2, "<What's its perimeter, then?|And how far is it all the way round?|How long is the edge all round?|"
                     "And the perimeter?|What's the distance round it?>",
                 f"answer 2 * ({w} {unit} + {ln} {unit})", f"{2 * (w + ln)} {unit}",
                 f"<The perimeter is {2 * (w + ln)} {unit}.|{2 * (w + ln)} {unit} all the way round.|It's {2 * (w + ln)} {unit} round.>")

    def area_f(r2):
        return P(r2, "<And its area?|What's the area, then?|How much ground does it cover?|And how big is it in area?>",
                 f"answer {w} {unit} * {ln} {unit}", f"{w * ln} {unit}^2",
                 f"<The area is {sq(w * ln, unit)}.|{sq(w * ln, unit)}.|It covers {sq(w * ln, unit)}.>")

    def diagonal(r2):
        q = w * w + ln * ln
        r = square_root(q)
        if r is not None:
            return P(r2, "<How long is its diagonal?|And the diagonal?|How far is it corner to corner?|What's the diagonal across it?>",
                     f"answer sqrt({w}^2 + {ln}^2)", vnum(r),
                     f"<The diagonal is {vnum(r)} {unit}.|{vnum(r)} {unit} corner to corner.|It's {vnum(r)} {unit}.>")
        e = est(q, 2, root=True)
        return P(r2, "<How long is its diagonal, to 2 decimal places?|And the diagonal, to 2 decimals?|"
                     "How far is it corner to corner, to 2 decimal places?|What's the diagonal, to 2 places?>",
                 f"answer estimate sqrt({w}^2 + {ln}^2) to 2 digits", e,
                 f"<The diagonal is about {est_num(e)} {unit}.|About {est_num(e)} {unit}.|Roughly {est_num(e)} {unit} corner to corner.>")

    return P(
        rng, lambda: pose(rng, facts, qs, lead=lead), prog, f"width = {w}, length = {ln}",
        f"<It is {w} {unit} wide and {ln} {unit} long.|{w} {unit} by {ln} {unit}.|The width is {w} {unit} and the length {ln} {unit}.|"
        f"It measures {w} {unit} by {ln} {unit}.|So it's {w} {unit} wide and {ln} {unit} long.|Its sides are {w} {unit} and {ln} {unit}.|"
        f"That makes it {ln} {unit} long and {w} {unit} wide.|The {thing} is {w} {unit} by {ln} {unit}.>",
        follow=[[perimeter, diagonal], [area_f, diagonal], [diagonal]][form],
    )


@fam("algebra", 2)
def quadratic(rng):
    if rng.random() < 0.5:
        x0, k = rng.randint(2, 40), rng.randint(1, 20)
        p = x0 * (x0 + k)

        def total(r2):
            return P(r2, "<And what's their sum?|What do the two add up to?|And added together?|What's their total?>",
                     f"answer {x0} + {x0 + k}", str(2 * x0 + k),
                     f"<{x0} + {x0 + k} is {2 * x0 + k}.|They add up to {2 * x0 + k}.|{2 * x0 + k}.>")

        def diff_sq(r2):
            return P(r2, "<And the difference of their squares?|What's the bigger one squared minus the smaller one squared?|"
                         "How far apart are their squares?>",
                     f"answer {x0 + k}^2 - {x0}^2", str((x0 + k) ** 2 - x0 ** 2),
                     f"<It's {(x0 + k) ** 2 - x0 ** 2}.|The squares differ by {(x0 + k) ** 2 - x0 ** 2}.|{(x0 + k) ** 2 - x0 ** 2}.>")

        return P(
            rng, lambda: pose(rng, [f"<two positive numbers differ by {k}|one positive number is {k} more than another|"
                                    f"one positive whole number is {k} bigger than another>",
                                    f"<they multiply to {p}|their product is {p}|multiplied together they make {p}>"],
                              [("what are they", "what they are"), ("what are the two numbers", "what the two numbers are"),
                               ("which numbers are they", "which numbers they are")], shuffle=False),
            f"answer solve x * (x + {k}) = {p} for x", f"x = {-(x0 + k)} or x = {x0}",
            f"<The positive solution is x = {x0}, so the numbers are {x0} and {x0 + k}.|They are {x0} and {x0 + k}.|"
            f"Taking the positive root, {x0} and {x0 + k}.|The numbers are {x0} and {x0 + k}.|So {x0} and {x0 + k}.|"
            f"Only x = {x0} is positive, giving {x0} and {x0 + k}.|It's {x0} and {x0 + k}.|"
            f"The smaller is {x0} and the larger {x0 + k}.>",
            follow=[total, diff_sq],
        )
    r1, r2_ = sorted(rng.sample(range(-15, 16), 2))
    a = pick(rng, [1, 1, 1, 1, 2, 3, -1])
    cs = [a, -a * (r1 + r2_), a * r1 * r2_]
    t, pr = poly(cs, False), poly(cs, True)

    def check(rr):
        return P(rr, f"<Check it: what is {t} at x = {r2_}?|Can you plug x = {r2_} back in to check?|"
                     f"Does x = {r2_} really work?|What does it give with x = {r2_}?|Put x = {r2_} in. Is it zero?>",
                 f"let x = {r2_}\nanswer {pr}", "0",
                 f"<It gives 0, so it checks out.|At x = {r2_} it comes to 0, as it should.|Yes, it gives 0.>")

    def roots_sum(rr):
        return P(rr, "<And the sum of the two roots?|What do the two solutions add up to?|Add the roots: what's that?|"
                     "And the roots added together?>",
                 f"answer {r1} + {r2_}", str(r1 + r2_),
                 f"<They add up to {r1 + r2_}.|The roots sum to {r1 + r2_}.|That's {r1 + r2_}.>")

    return P(
        rng, lambda: pose(rng, [f"<{t} = 0|the equation is {t} = 0|we have {t} = 0>"],
                          [("what is x", "what x is"), ("what are the roots", "what the roots are"),
                           ("what are the solutions", "what the solutions are"), ("which values can x take", "which values x can take"),
                           ("what can x be", "what x can be")]),
        f"answer solve {pr} = 0 for x", f"x = {r1} or x = {r2_}",
        f"<x = {r1} or x = {r2_}.|The two solutions are {r1} and {r2_}.|So x is {r1} or {r2_}.|The roots are {r1} and {r2_}.|"
        f"It has two roots: {r1} and {r2_}.|Either x = {r1} or x = {r2_}.|That gives x = {r1} or x = {r2_}.|"
        f"Both {r1} and {r2_} work.>".replace("<x = ", "<So x = "),
        follow=[check, roots_sum],
    )


_WORKERS = [
    ("paint a fence", "hours", "people"), ("clean the house", "hours", "people"), ("mow the lawn", "hours", "people"),
    ("fill the tank", "minutes", "pipes"), ("fill the pool", "hours", "hoses"), ("print the order", "hours", "machines"),
    ("pick the orchard", "days", "people"), ("tidy the garden", "hours", "people"), ("empty the tank", "minutes", "pumps"),
]


def _say_time(t, unit):
    if finite(t) and len(vnum(t)) <= 5:
        return f"{vnum(t)} {unit}"
    return f"about {vnum(dec(t, 2))} {unit}"


def _together(eq: str, t):
    """The program and the answer for a job done together: exact when it is a short decimal, else to 2 places."""
    if finite(t) and len(vnum(t)) <= 5:
        return f"answer solve {eq} = 1 for t", f"t = {vnum(t)}"
    return f"let time = solution(solve {eq} = 1 for t)\nanswer round(time, 2)", vnum(dec(t, 2))


@fam("algebra", 2)
def work_together(rng):
    job, unit, who = pick(rng, _WORKERS)
    a, b = sorted(rng.sample(range(2, 25), 2))
    if rng.random() < 0.5:
        a, b = b, a
    t = F(a * b, a + b)
    if who == "people":
        p, q = people(rng, 2)
        facts = [f"<{p} can {job} in {a} {unit}|{p} takes {a} {unit} to {job} alone|on {p}'s own it takes {a} {unit} to {job}>",
                 f"<{q} can do it in {b} {unit}|{q} takes {b} {unit} on {q}'s own|{q} needs {b} {unit} for the same job>"]
        pair = f"{p} and {q}"
        qs = [("how long does it take them working together", "how long it takes them working together"),
              ("how long will it take if they work together", "how long it will take if they work together"),
              ("how long do they need together", "how long they need together"),
              ("how long will the job take with both of them on it", "how long the job will take with both of them on it")]
    else:
        s = who[:-1]
        facts = [f"<one {s} can {job} in {a} {unit}|one {s} takes {a} {unit} to {job}|on its own one {s} takes {a} {unit} to {job}>",
                 f"<a second {s} can do it in {b} {unit}|another {s} takes {b} {unit}|a second {s} needs {b} {unit} for the same job>"]
        pair = f"both {who}"
        qs = [("how long do they take working together", "how long they take working together"),
              ("how long will it take with both at once", "how long it will take with both at once"),
              (f"how long does it take with both {who} going", f"how long it takes with both {who} going"),
              ("how long will the job take if both run together", "how long the job will take if both run together")]

    def third(r2):
        c = pick(r2, [k for k in range(2, 20) if k not in (a, b)])
        t3 = F(a * b * c, a * b + b * c + a * c)
        pr, ex = _together(f"t / {a} + t / {b} + t / {c}", t3)
        return P(r2, f"<And if a third helper who needs {c} {unit} alone joins in?|What if a third one, taking {c} {unit} alone, helps too?|"
                     f"Add a third that would take {c} {unit} by itself. How long now?|And with a third one that takes {c} {unit}?|"
                     f"How about if a third joins, one that needs {c} {unit} on its own?>",
                 pr, ex,
                 f"<Then it takes {_say_time(t3, unit)}.|All three together need {_say_time(t3, unit)}.|{cap(_say_time(t3, unit))}.>")

    def slower(r2):
        b2 = pick(r2, [k for k in range(2, 24) if k not in (a, b)])
        t2 = F(a * b2, a + b2)
        pr, ex = _together(f"t / {a} + t / {b2}", t2)
        return P(r2, f"<And if the second one took {b2} {unit} instead?|What if it were {b2} {unit} for the second?|"
                     f"Suppose the second needed {b2} {unit}. How long together?|And with {b2} {unit} for the second?|How about {b2} {unit} for the other one?>",
                 pr, ex, f"<Then together they need {_say_time(t2, unit)}.|{cap(_say_time(t2, unit))} together.|That makes {_say_time(t2, unit)}.>")

    pr, ex = _together(f"t / {a} + t / {b}", t)
    return P(
        rng, lambda: pose(rng, facts, qs, shuffle=False), pr, ex,
        f"<Together it takes {_say_time(t, unit)}.|With {pair} working it takes {_say_time(t, unit)}.|"
        f"Working together they need {_say_time(t, unit)}.|{cap(_say_time(t, unit))} together.|It would take {_say_time(t, unit)}.|"
        f"Side by side, the job takes {_say_time(t, unit)}.|The two of them need {_say_time(t, unit)}.|"
        f"That comes to {_say_time(t, unit)} with both on it.>",
        follow=[third, slower], keep=["together"],
    )


@fam("algebra", 2)
def mixture(rng):
    what = pick(rng, ["juice", "salt solution", "cleaning solution", "syrup", "fertiliser mix"])
    pct_word = {"juice": "fruit", "salt solution": "salt", "cleaning solution": "bleach", "syrup": "sugar",
                "fertiliser mix": "fertiliser"}[what]
    while True:
        v = rng.randint(2, 40)
        water = rng.random() < 0.35
        if water:
            p1 = rng.randrange(10, 95, 5)
            t = rng.randrange(5, p1, 5)
            x = F(v * (p1 - t), t)
        else:
            p1, p2 = sorted(rng.sample(range(0, 100, 5), 2))
            t = rng.randrange(p1 + 5, p2, 5) if p2 - p1 > 5 else None
            if t is None:
                continue
            x = F(v * (t - p1), p2 - t)
        if (x * 2).denominator == 1 and 0 < x <= 200:
            break
    have = f"<I have {v} litres of {what} that is {p1}% {pct_word}|I've got {v} litres of {p1}% {what}|a jug holds {v} litres of {what} at {p1}% {pct_word}|there are {v} litres of {p1}% {what} in a tank>"
    have_c = f"<I have some {what} that is {p1}% {pct_word}|I've got some {p1}% {what}>"
    if water:
        prog = lambda tt: f"answer solve {p1}% * {v} = {tt}% * ({v} + water) for water"
        name = "water"
        want = f"<I want it at {t}%|it should come down to {t}%|I need it to be {t}% {pct_word}>"
        qs = [("how much water must I add", "how much water I must add"), ("how many litres of water should I add", "how many litres of water I should add"),
              ("how much water do I need to add", "how much water I need to add")]
        said = (f"<Add {vnum(x)} litres of water.|You need {vnum(x)} litres of water.|That takes {vnum(x)} litres of water.|"
                f"Pour in {vnum(x)} litres of water.|{vnum(x)} litres of water.|The water to add is {vnum(x)} litres.|"
                f"It needs {vnum(x)} more litres, all water.|So {vnum(x)} litres of water.>")
    else:
        prog = lambda tt: f"answer solve {p1}% * {v} + {p2}% * added = {tt}% * ({v} + added) for added"
        name = "added"
        want = f"<I want {an(t)} {t}% mix|the mix should be {t}% {pct_word}|I need it at {t}%>"
        qs = [(f"how many litres of {p2}% {what} must I add", f"how many litres of {p2}% {what} I must add"),
              (f"how much of {an(p2)} {p2}% {what} do I add", f"how much of {an(p2)} {p2}% {what} I should add"),
              (f"how much {p2}% {what} should go in", f"how much {p2}% {what} should go in")]
        said = (f"<Add {vnum(x)} litres of the {p2}% {what}.|You need {vnum(x)} litres of it.|{vnum(x)} litres of the {p2}% one.|"
                f"Pour in {vnum(x)} litres of the {p2}% {what}.|That takes {vnum(x)} litres.|The amount to add is {vnum(x)} litres.|"
                f"So {vnum(x)} litres of the stronger {what}.|It needs {vnum(x)} litres of the {p2}% mix.>")

    def total(r2):
        return P(r2, "<How much will there be in all, then?|And how many litres is that altogether?|What's the total volume after that?|"
                     "So how much do I end up with?|How many litres will that make in the end?|And the volume at the end?>",
                 f"answer {v} L + {vnum(x)} L", f"{vnum(v + x)} L",
                 f"<{vnum(v + x)} litres altogether.|You'd have {vnum(v + x)} litres.|That makes {vnum(v + x)} litres.>")

    def amount(r2):
        return P(r2, f"<And how much {pct_word} is in it at the end?|How many litres of that is {pct_word}?|"
                     f"How much pure {pct_word} does the final mix hold?|And of all that, how much is {pct_word}?>",
                 f"answer {t}% * ({v} L + {vnum(x)} L)", f"{vnum(F(t, 100) * (v + x))} L",
                 f"<{vnum(F(t, 100) * (v + x))} litres of it.|It holds {vnum(F(t, 100) * (v + x))} litres of {pct_word}.|That's {vnum(F(t, 100) * (v + x))} litres.>")

    return P(
        rng, lambda: pose(rng, [have, want], qs, shuffle=False), prog(t), f"{name} = {vnum(x)}", said,
        follow=[total, amount],
        clarify=(pose(rng, [have_c, want], qs, shuffle=False),
                 "<How many litres do you have now?|How much do you start with?|How many litres is it at the moment?>",
                 f"<{v} litres.|I have {v} litres.|{v} litres of it.>"),
    )


_SELL = [("cups", "cup", "lemonade stand", 1, 3), ("loaves", "loaf", "bakery", 1, 6), ("shirts", "shirt", "T-shirt printer", 4, 25),
         ("mugs", "mug", "pottery studio", 3, 20), ("candles", "candle", "candle maker", 2, 15), ("books", "book", "small publisher", 3, 20),
         ("pizzas", "pizza", "food truck", 3, 15), ("tickets", "ticket", "festival", 5, 40)]


@fam("algebra", 2)
def break_even(rng):
    var, one, who, clo, chi = pick(rng, _SELL)
    c = F(rng.randint(clo * 2, chi * 2), 2)
    margin = F(rng.randint(1, max(2, int(c * 2))), 2)
    p = c + margin
    n = rng.randint(2, 200) * pick(rng, [1, 5, 10])
    fixed = n * margin
    if fixed.denominator != 1:
        n *= 2
        fixed = n * margin
    prog = f"answer solve {vnum(fixed)} + {vnum(c)} * {var} = {vnum(p)} * {var} for {var}"
    lead = f"<I run|We run|My friend runs|There's> {an(who)} {who}"
    f_fix = f"<the fixed costs are {money(fixed)}|it has {money(fixed)} of fixed costs|setting it up cost {money(fixed)}>"
    f_c = f"<each {one} costs {money(c)} to make|making one {one} costs {money(c)}|every {one} costs {money(c)} to produce>"
    f_p = f"<each {one} sells for {money(p)}|they sell at {money(p)} each|the selling price is {money(p)} {an(one)} {one}>"
    qs = [(f"how many {var} must it sell to break even", f"how many {var} it must sell to break even"),
          (f"at how many {var} does it break even", f"at how many {var} it breaks even"),
          (f"how many {var} until it covers its costs", f"how many {var} it takes to cover the costs"),
          ("what is the break-even number of sales", "the break-even number of sales")]

    def profit(r2):
        m = n + r2.randint(1, 200)
        val = m * p - (fixed + m * c)
        return P(r2, f"<And what's the profit if they sell {m}?|How much profit at {m} {var}?|What if {m} {var} are sold: how much profit?|"
                     f"And selling {m}, what's left over as profit?>",
                 f"answer {m} * {vnum(p)} - ({vnum(fixed)} + {m} * {vnum(c)})", vnum(val),
                 f"<Selling {m} gives a profit of {money(val)}.|{money(val)} profit.|The profit is {money(val)}.>")

    def dearer(r2):
        p2 = p + F(r2.randint(1, 4), 2)
        n2 = fixed / (p2 - c)
        if not finite(n2) or n2.denominator != 1:
            return P(r2, "<And how much does each one earn over its cost?|What's the margin on each one?|How much does each sale make above its cost?>",
                     f"answer {vnum(p)} - {vnum(c)}", vnum(p - c),
                     f"<{money(p - c)} each.|Each makes {money(p - c)} over its cost.|The margin is {money(p - c)}.>")
        return P(r2, f"<And if the price went up to {money(p2)}?|What if each sold for {money(p2)} instead?|At {money(p2)} each, how many then?>",
                 f"answer solve {vnum(fixed)} + {vnum(c)} * {var} = {vnum(p2)} * {var} for {var}", f"{var} = {vnum(n2)}",
                 f"<Then it breaks even at {vnum(n2)} {var}.|{vnum(n2)} {var}.|Only {vnum(n2)} {var} then.>")

    return P(
        rng, lambda: pose(rng, [f_fix, f_c, f_p], qs, lead=lead),
        prog, f"{var} = {n}",
        f"<It breaks even at {n} {var}.|{n} {var}.|It has to sell {n} {var}.|After {n} {var} the costs are covered.|"
        f"The break-even point is {n} {var}.|That takes {n} {var}.|So {n} {var} to break even.|Exactly {n} {var} cover the costs.>",
        follow=[profit, dearer],
        clarify=(pose(rng, [f_fix, f_c], qs, lead=lead),
                 f"<What does it sell each {one} for?|What's the selling price of one {one}?|How much does each {one} sell for?>",
                 f"<{money(p)}.|{money(p)} each.|They sell at {money(p)}.>"),
        keep=["break"],
    )


_PLANS = [
    # kind, the unknown, its unit as said, first plan, second plan, a fact told of a plan, questions
    ("taxi", "distance", "km", "taxi A", "taxi B", "{X} <charges|costs> {a} plus {r} per km",
     [("for what distance do they cost the same", "for what distance they cost the same"),
      ("how long must a trip be for both to cost the same", "how long a trip must be for both to cost the same"),
      ("at how many km do the two fares match", "at how many km the two fares match")]),
    ("phone", "gigabytes", "GB", "plan A", "plan B", "{X} costs {a} a month plus {r} per GB",
     [("at how many GB do they cost the same", "at how many GB they cost the same"),
      ("for how much data are the two plans equal", "for how much data the two plans are equal"),
      ("how many GB make both plans cost the same", "how many GB make both plans cost the same")]),
    ("gym", "visits", "visits", "gym A", "gym B", "{X} <has a joining fee of {a} and charges {r} a visit|charges {a} to join and {r} a visit>",
     [("after how many visits have they cost the same", "after how many visits they have cost the same"),
      ("at how many visits do the two gyms cost the same", "at how many visits the two gyms cost the same")]),
    ("van", "n", "hours", "van hire A", "van hire B", "{X} costs {a} plus {r} an hour",
     [("for how many hours do they cost the same", "for how many hours they cost the same"),
      ("after how many hours do both cost the same", "after how many hours both cost the same")]),
]


@fam("algebra", 2)
def two_plans(rng):
    kind, var, uw, A, B, text, qs = pick(rng, _PLANS)
    s = F(rng.randint(1, 16), 4)
    r = s + F(rng.randint(1, 12), 4)
    d = rng.randint(2, 60)
    a = F(rng.randint(2, 60))
    b = a + (r - s) * d
    if b.denominator != 1 and (b * 100).denominator != 1:
        return two_plans(rng)
    facts = [text.format(X=A, a=money(a), r=money(r)), text.format(X=B, a=money(b), r=money(s))]
    prog = f"answer solve {vnum(a)} + {vnum(r)} * {var} = {vnum(b)} + {vnum(s)} * {var} for {var}"

    def cost_then(r2):
        val = a + r * d
        return P(r2, "<And what does each cost at that point?|How much is that, then?|What's the price where they meet?|"
                     "And how much do both cost there?|So what is the cost at that point?|How much would that be on each?>",
                 f"answer {vnum(a)} + {vnum(r)} * {d}", vnum(val),
                 f"<Both cost {money(val)}.|{money(val)} either way.|Each comes to {money(val)}.>")

    def which(r2):
        e = pick(r2, [k for k in range(2, 3 * d) if k != d])
        ca, cb = a + r * e, b + s * e
        cheaper = A if ca < cb else B
        return P(r2, f"<Which is cheaper for {e} {uw}?|And at {e} {uw}, which one wins?|Which should I pick for {e} {uw}?|"
                     f"For {e} {uw}, which costs less?|How about {e} {uw}: which is the better deal?>",
                 f"answer (a: {vnum(a)} + {vnum(r)} * {e}, b: {vnum(b)} + {vnum(s)} * {e})",
                 f"(a: {vnum(ca)}, b: {vnum(cb)})",
                 f"<{cap(cheaper)} is cheaper: {A} costs {money(ca)} and {B} {money(cb)}.|"
                 f"Go with {cheaper}: {money(min(ca, cb))} against {money(max(ca, cb))} for {B if cheaper == A else A}.>")

    return P(
        rng, lambda: pose(rng, facts, qs), prog, f"{var} = {d}",
        f"<They cost the same at {d} {uw}.|At {d} {uw}.|The two match at {d} {uw}.|It's {d} {uw}.|"
        f"At exactly {d} {uw} both cost the same.|The break point is {d} {uw}.|So {d} {uw}.|They meet at {d} {uw}.>",
        follow=[cost_then, which],
    )


@fam("algebra", 2)
def percent_unknown(rng):
    form = rng.randrange(4)
    p = pick(rng, [5, 10, 15, 20, 25, 30, 40, 50, 60, 12, 35, 8]) if form != 1 else pick(rng, [2, 3, 4, 5, 6, 8, 10, 12, 15])
    while True:
        orig = F(rng.randint(1500, 9000)) if form == 1 else F(rng.randint(10, 1500)) * pick(rng, [1, 1, F(1, 2), F(1, 4)])
        after = orig * (1 - F(p, 100)) if form == 0 else orig * (1 + F(p, 100)) if form in (1, 2) else orig * F(p, 100)
        if form == 3:
            orig = F(rng.randint(2, 400) * pick(rng, [1, 5, 10]))
            after = orig * F(p, 100)
        if (after * 100).denominator == 1 and (orig * 100).denominator == 1 and after > 0 and (form < 3 or (after * 10).denominator == 1):
            break
    item = pick(rng, ["jacket", "bike", "sofa", "laptop", "pair of shoes", "lamp", "watch", "rug"])
    if form == 0:
        name = "price"
        prog = f"answer solve price * (1 - {p}%) = {vnum(after)} for price"
        ask = lambda: pose(rng, [f"<{an(item)} {item} is {p}% off|there's {p}% off {an(item)} {item}|{an(item)} {item} is reduced by {p}%>",
                                 f"<it now costs {money(after)}|the sale price is {money(after)}|I paid {money(after)} for it>"],
                           [("what was the original price", "what the original price was"), ("what did it cost before", "what it cost before"),
                            ("what was the full price", "what the full price was"), ("how much was it before the sale", "how much it was before the sale")],
                           shuffle=False)
        said = f"<The original price was {money(orig)}.|It cost {money(orig)} before the discount.|The full price was {money(orig)}.|" \
               f"Before the sale it was {money(orig)}.|{money(orig)} originally.|It used to be {money(orig)}.|" \
               f"So it was {money(orig)} at full price.|The price was {money(orig)} before {p}% came off.>"
        diff = ("<How much did the discount save?|And how much did I save?|What's the saving?|How much came off?>",
                f"answer {vnum(orig)} - {vnum(after)}", orig - after)
    elif form == 1:
        name = "salary"
        prog = f"answer solve salary * (1 + {p}%) = {vnum(after)} for salary"
        who = people(rng, 1)[0]
        ask = lambda: pose(rng, [f"<{who} got {an(p)} {p}% raise|{who}'s monthly pay went up {p}%|{who}'s pay rose by {p}%>",
                                 f"<{who} now earns {money(after)} a month|the new pay is {money(after)} a month>"],
                           [(f"what did {who} earn before", f"what {who} earned before"),
                            ("what was the pay before the raise", "what the pay was before the raise"),
                            (f"how much did {who} make a month before", f"how much {who} made a month before")], shuffle=False)
        said = f"<{who} earned {money(orig)} a month before.|Before the raise it was {money(orig)}.|The old pay was {money(orig)}.|" \
               f"It was {money(orig)} a month.|{money(orig)} before the raise.|So {who} made {money(orig)} a month.|" \
               f"The pay used to be {money(orig)}.|That's {money(orig)} before it went up {p}%.>"
        diff = ("<How much is the raise?|And how much more a month is that?|What's the raise worth each month?|How big was the raise?>",
                f"answer {vnum(after)} - {vnum(orig)}", after - orig)
    elif form == 2:
        name = "price"
        prog = f"answer solve price * (1 + {p}%) = {vnum(after)} for price"
        ask = lambda: pose(rng, [f"<{an(item)} {item} costs {money(after)} including {p}% tax|with {p}% sales tax {an(item)} {item} is {money(after)}|"
                                 f"I paid {money(after)} for {an(item)} {item}, {p}% tax included>"],
                           [("what is the price before tax", "what the price is before tax"), ("what's the price without tax", "the price without tax"),
                            ("how much is it before tax", "how much it is before tax")])
        said = f"<Before tax it's {money(orig)}.|The price without tax is {money(orig)}.|{money(orig)} before tax.|" \
               f"It's {money(orig)} plus tax.|The pre-tax price is {money(orig)}.|So {money(orig)} without the tax.|" \
               f"Take the tax off and it's {money(orig)}.|That's {money(orig)} before {p}% tax.>"
        diff = ("<And how much of that is tax?|How much tax did I pay?|What's the tax part?|And the tax itself?>",
                f"answer {vnum(after)} - {vnum(orig)}", after - orig)
    else:
        name = "n"
        prog = f"answer solve {p}% * n = {vnum(after)} for n"
        ask = lambda: spin(rng, f"<{p}% of a number is {vnum(after)}. <What is the number?|Find it.|What's the number?>|"
                                f"If {vnum(after)} is {p}% of some number, what is that number?|What number has {vnum(after)} as its {p}%?|"
                                f"{vnum(after)} is {p}% of what?|Of which number is {vnum(after)} the {p}%?|"
                                f"I know {p}% of a number is {vnum(after)}. What's the number?|Find the number whose {p}% is {vnum(after)}.|"
                                f"Can you tell me what number {vnum(after)} is {p}% of?|{vnum(after)} is {p} percent of a number. Which one?>")
        said = f"<The number is {vnum(orig)}.|It's {vnum(orig)}.|{vnum(orig)}.|That's {vnum(orig)}.|The whole is {vnum(orig)}.|" \
               f"So it's {vnum(orig)}.|It must be {vnum(orig)}.|The answer is {vnum(orig)}.>"
        diff = None
    follow = []
    if diff:
        q, pr, val = diff
        follow.append(lambda r2: P(r2, q, pr, vnum(val), f"<{money(val)}.|The difference is {money(val)}.|That's {money(val)}.>"))
    else:
        follow.append(lambda r2: P(r2, f"<And what's the other {100 - p}% of it?|How much is the remaining {100 - p}% of the number?|"
                                       f"What's left, the other {100 - p}%?|And the rest of it?>",
                                   f"answer {vnum(orig)} - {vnum(after)}", vnum(orig - after),
                                   f"<The rest is {vnum(orig - after)}.|{vnum(orig - after)}.|That leaves {vnum(orig - after)}.>"))
        follow.append(lambda r2: (lambda q2: P(r2, f"<And {q2}% of it?|What's {q2}% of that number?|How much is {q2}% of it?>",
                                               f"answer {q2}% * {vnum(orig)}", vnum(F(q2, 100) * orig),
                                               f"<{q2}% of it is {vnum(F(q2, 100) * orig)}.|{vnum(F(q2, 100) * orig)}.|That's {vnum(F(q2, 100) * orig)}.>"))(
            pick(r2, [k for k in (10, 20, 25, 50, 75) if k != p])))
    return P(rng, ask, prog, f"{name} = {vnum(orig)}", said, follow=follow)


@fam("algebra", 2)
def ratio_split(rng):
    k = pick(rng, [2, 2, 2, 3])
    who = people(rng, k)
    parts = [rng.randint(1, 9) for _ in range(k)]
    unit_ = rng.randint(1, 60) * pick(rng, [1, 5, 10])
    total = sum(parts) * unit_
    what, fmt = pick(rng, [("dollars", lambda x: f"${vnum(x)}"), ("sweets", lambda x: f"{vnum(x)}"),
                           ("marbles", lambda x: f"{vnum(x)}"), ("dollars of prize money", lambda x: f"${vnum(x)}")])
    vs = [ident(w) for w in who]
    ratio = ":".join(map(str, parts))
    names = and_list(who)
    style = rng.random() < 0.3
    plus = " + ".join(map(str, parts))
    prog = (lambda t: f"let part = {t} / ({plus})\nanswer ({', '.join(f'{v}: {p} * part' for v, p in zip(vs, parts))})") \
        if not style else (lambda t: f"answer ({', '.join(f'{v}: {t} * {p} / ({plus})' for v, p in zip(vs, parts))})")
    rec = lambda t: "(" + ", ".join(f"{v}: {vnum(F(t * p, sum(parts)))}" for v, p in zip(vs, parts)) + ")"
    tell = lambda t: ", ".join(f"{w} gets {fmt(F(t * p, sum(parts)))}" for w, p in zip(who[:-1], parts)) + \
        f" and {who[-1]} gets {fmt(F(t * parts[-1], sum(parts)))}"
    money_ = what.startswith("dollars")
    total_txt = f"${total}" if money_ else f"{total} {what}"
    fact = pick(rng, [f"<{names} share {total_txt} in the ratio {ratio}|{total_txt} is split between {names} in the ratio {ratio}|"
                      f"{names} divide {total_txt} in the ratio {ratio}>",
                      f"<{names} won {total_txt}|{names} were given {total_txt}> and <split|share> it in the ratio {ratio}"])
    qs = [("how much does each get", "how much each gets"), ("what does each of them get", "what each of them gets"),
          ("how much goes to each person", "how much goes to each person"), ("what is each share", "what each share is"),
          ("how big is each share", "how big each share is")]

    def gap(r2):
        i, j = max(range(k), key=lambda m: parts[m]), min(range(k), key=lambda m: parts[m])
        g = F(total * (parts[i] - parts[j]), sum(parts))
        return P(r2, f"<How much more does {who[i]} get than {who[j]}?|What's the gap between {who[i]}'s share and {who[j]}'s?|"
                     f"And {who[i]} gets how much more than {who[j]}?|So what is the difference between the biggest and smallest share?>",
                 f"answer {total} * ({parts[i]} - {parts[j]}) / ({plus})", vnum(g),
                 f"<{who[i]} gets {fmt(g)} more.|The gap is {fmt(g)}.|{fmt(g)} more.>")

    def other_total(r2):
        t2 = sum(parts) * r2.randint(1, 80)
        tt = f"${t2}" if money_ else f"{t2} {what}"
        return P(r2, f"<And if there were {tt}?|What if it were {tt} instead?|Same ratio, but {tt}?|And with {tt} to share?|How about {tt}?|"
                     f"Suppose there were {tt} to split. Then what?>",
                 prog(t2), rec(t2), f"<Then {tell(t2)}.|{cap(tell(t2))}.|This time {tell(t2)}.>")

    return P(
        rng, lambda: pose(rng, [fact], qs), prog(total), rec(total),
        f"<{cap(tell(total))}.|Split {ratio}: {tell(total)}.|So {tell(total)}.|In the ratio {ratio}, {tell(total)}.|"
        f"That means {tell(total)}.|Shared that way, {tell(total)}.|Here {tell(total)}.|The shares: {tell(total)}.>",
        follow=[other_total] + ([gap] if len(set(parts)) > 1 else []), keep=["ratio"],
    )


@fam("algebra", 2)
def proportion(rng):
    form = rng.randrange(3)
    if form == 0:
        item = pick(rng, ["notebooks", "pens", "candles", "mugs", "rolls of tape", "light bulbs", "towels"])
        u = F(rng.randint(20, 900), 100)
        n1, n2 = rng.sample(range(2, 25), 2)
        c1 = n1 * u
        if (c1 * 100).denominator != 1:
            return proportion(rng)
        prog = lambda m: f"answer {vnum(c1)} / {n1} * {m}"
        val = lambda m: c1 / n1 * m
        ask = lambda: pose(rng, [f"<{n1} {item} cost {money(c1)}|{n1} {item} are {money(c1)}|a pack of {n1} {item} is {money(c1)}>"],
                           [(f"how much do {n2} cost", f"how much {n2} cost"), (f"what would {n2} cost", f"what {n2} would cost"),
                            (f"what's the price of {n2} {item}", f"the price of {n2} {item}"), (f"how much for {n2}", f"how much {n2} would be")])
        say = lambda m: f"<{m} {item} cost {money(val(m))}.|That's {money(val(m))}.|{money(val(m))}.|They'd cost {money(val(m))}.|" \
                        f"It comes to {money(val(m))}.|You'd pay {money(val(m))}.|So {money(val(m))} for {m}.|The price is {money(val(m))}.>"
        exp = lambda m: vnum(val(m))
        fq = lambda m: f"<And {m}?|What about {m} of them?|And for {m} {item}?|What would {m} cost?>"
    elif form == 1:
        job = pick(rng, ["build a wall", "paint a school", "harvest a field", "pack the orders", "dig a trench"])
        w1 = rng.randint(2, 12)
        d1 = rng.randint(2, 30)
        cands = [w for w in range(2, 25) if w != w1 and finite(F(w1 * d1, w)) and (F(w1 * d1, w) * 10).denominator == 1]
        if not cands:
            return proportion(rng)
        w2 = pick(rng, cands)
        prog = lambda m: f"answer {w1} * {d1} / {m}"
        val = lambda m: F(w1 * d1, m)
        ask = lambda: pose(rng, [f"<{w1} workers take {d1} days to {job}|it takes {w1} workers {d1} days to {job}|{w1} workers can {job} in {d1} days>"],
                           [(f"how long would {w2} workers take at the same pace", f"how long {w2} workers would take at the same pace"),
                            (f"how many days would {w2} workers need", f"how many days {w2} workers would need"),
                            (f"how long does it take {w2} workers working just as fast", f"how long it takes {w2} workers working just as fast")])
        say = lambda m: f"<{m} workers would take {vnum(val(m))} days.|{vnum(val(m))} days.|It takes {vnum(val(m))} days.|" \
                        f"They'd need {plural(val(m), 'day')}.|That's {plural(val(m), 'day')}.|So {plural(val(m), 'day')} with {m} workers.|" \
                        f"The job takes {vnum(val(m))} days.|With {m} of them, {vnum(val(m))} days.>"
        exp = lambda m: vnum(val(m))
        fq = lambda m: f"<And with {m} workers?|What if there were {m}?|How about {m} workers?|And {m} of them?>"
        n2 = w2
        cands_f = [w for w in cands if w != w2] or [w1]
    else:
        km1 = rng.randint(4, 40) * 10
        l1 = F(rng.randint(10, 90), 10) * km1 / 100
        km2 = rng.randint(2, 80) * 10
        if (l1 * 10).denominator != 1:
            return proportion(rng)
        prog = lambda m: f"answer {vnum(l1)} L / {km1} km * {m} km"
        val = lambda m: l1 / km1 * m
        ask = lambda: pose(rng, [f"<my car used {vnum(l1)} litres of fuel for {km1} km|a car burns {vnum(l1)} litres over {km1} km|"
                                 f"the van needed {vnum(l1)} litres for {km1} km>"],
                           [(f"how much will it use for {km2} km", f"how much it will use for {km2} km"),
                            (f"how many litres does it need for {km2} km", f"how many litres it needs for {km2} km"),
                            (f"what does {an(km2)} {km2} km trip take", f"what {an(km2)} {km2} km trip takes")])
        say = lambda m: f"<{vnum(val(m))} litres.|It needs {vnum(val(m))} litres.|That's {vnum(val(m))} litres.|" \
                        f"About {vnum(val(m))} L.|{m} km takes {vnum(val(m))} litres.|You'd use {vnum(val(m))} litres.|" \
                        f"So {vnum(val(m))} litres of fuel.|The trip uses {vnum(val(m))} litres.>"
        exp = lambda m: f"{vnum(val(m))} L"
        fq = lambda m: f"<And for {m} km?|What about {m} km?|How much for {m} km?|And {an(m)} {m} km trip?>"
        n2 = km2
        if not finite(val(km2)):
            return proportion(rng)
    if form == 0:
        others = [m for m in range(2, 40) if m not in (n1, n2)]
    elif form == 1:
        others = cands_f
    else:
        others = [m for m in range(20, 1000, 10) if m != km2 and finite(val(m))]

    def again(r2):
        m = pick(r2, others)
        return P(r2, fq(m), prog(m), exp(m), say(m))

    def again2(r2):
        m = pick(r2, others)
        return P(r2, fq(m), prog(m), exp(m), say(m), follow=[again])

    return P(rng, ask, prog(n2), exp(n2), say(n2), follow=[again2])


_BUY = [("tickets", "ticket", "a booking fee"), ("rides", "ride", "an entry fee"), ("lessons", "lesson", "a sign-up fee"),
        ("prints", "print", "a set-up fee"), ("games", "game", "a shoe hire fee")]


@fam("algebra", 2)
def most_affordable(rng):
    var, one, fee_word = pick(rng, _BUY)
    p = pick(rng, [F(rng.randint(2, 40)), F(rng.randint(5, 60), 2)])
    fee = pick(rng, [F(0), F(rng.randint(1, 15))])
    budget = F(rng.randint(int(fee + p) + 1, 200))
    n = int((budget - fee) // p)
    prog = (f"answer find {var} in 0..{budget} where {vnum(fee)} + {vnum(p)} * {var} <= {budget} highest {var}" if fee
            else f"answer find {var} in 0..{budget} where {vnum(p)} * {var} <= {budget} highest {var}")
    left = budget - fee - n * p
    who = pick(rng, [("I", "I have", "I can"), ("we", "we have", "we can")])
    facts = [f"<{who[1]} {money(budget)}|{who[1]} {money(budget)} to spend|{who[0]}'ve got {money(budget)}>",
             f"<{var} cost {money(p)} each|each {one} is {money(p)}|one {one} costs {money(p)}>"]
    if fee:
        facts.append(f"<there's {fee_word} of {money(fee)}|on top there's {fee_word} of {money(fee)}|{fee_word} of {money(fee)} is added once>")
    qs = [(f"what is the most {var} {who[0]} can afford", f"the most {var} {who[0]} can afford"),
          (f"how many {var} can {who[0]} get", f"how many {var} {who[0]} can get"),
          (f"how many {var} can {who[0]} buy at most", f"how many {var} {who[0]} can buy at most")]

    def leftover(r2):
        return P(r2, f"<And how much of the {money(budget)} would be left over?|How much is left after that?|"
                     f"What change would there be?|And what's left of the {money(budget)}?|So how much is still in the budget?>",
                 (f"answer {budget} - {vnum(fee)} - {n} * {vnum(p)}" if fee else f"answer {budget} - {n} * {vnum(p)}"),
                 vnum(left), f"<{money(left)} would be left.|You'd have {money(left)} left.|{money(left)} over.>")

    def more_money(r2):
        b2 = budget + r2.randint(5, 100)
        n2 = int((b2 - fee) // p)
        pr = prog.replace(f"0..{budget}", f"0..{b2}").replace(f"<= {budget}", f"<= {b2}")
        return P(r2, f"<And with {money(b2)}?|What if {who[0]} had {money(b2)}?|And on a budget of {money(b2)}?|How about {money(b2)}?|Suppose there were {money(b2)} to spend?>",
                 pr, f"{var} = {n2}", f"<Then you could get {n2}.|{n2} {var}.|That buys {n2}.>")

    return P(
        rng, lambda: pose(rng, facts, qs), prog, f"{var} = {n}",
        f"<You can afford {pl(n, one)}.|At most {pl(n, one)}.|{pl(n, one)}.|That buys {pl(n, one)}.|The most is {pl(n, one)}.|"
        f"You can get {pl(n, one)}.|It stretches to {pl(n, one)}.|So {pl(n, one)}, no more.|The budget covers {pl(n, one)}.|"
        f"There is enough for {pl(n, one)}.|Then {pl(n, one)} is the limit.>",
        follow=[leftover, more_money],
    )


# ================================================================================================= geometry

_ROOMS = ["bedroom", "kitchen", "living room", "office", "hall", "classroom", "studio", "garage", "dining room",
          "playroom", "workshop", "meeting room", "nursery", "attic"]


@fam("geometry", 3)
def room_area(rng):
    room = pick(rng, _ROOMS)
    l, w = halves(rng, 2.5, 14), halves(rng, 2, 10)
    if w > l:
        l, w = w, l
    lt, wt = vnum(l), vnum(w)
    owner = pick(rng, ["my", "our", "the", "a", "my sister's"])
    size = f"<{lt} m by {wt} m|{lt} m long and {wt} m wide|{lt} metres by {wt} metres>"
    prog = pick(rng, [f"answer {lt} m * {wt} m", f"let length = {lt} m\nlet width = {wt} m\nanswer length * width"])
    qs = [("what is its area", "its area"), ("how many square metres is that", "how many square metres that is"),
          ("what's the floor area", "the floor area"), ("how big is the floor", "how big the floor is"),
          ("how much floor space does it have", "how much floor space it has")]

    def perim(r2):
        return P(r2, "<What's its perimeter?|And how long are the walls all the way round?|How far is it round the edge?|"
                     "And the distance round the room?|What about the perimeter?>",
                 f"answer 2 * ({lt} m + {wt} m)", f"{vnum(2 * (l + w))} m",
                 f"<The perimeter is {vnum(2 * (l + w))} m.|{vnum(2 * (l + w))} metres all round.|It's {vnum(2 * (l + w))} m round.>")

    def floor_cost(r2):
        price = r2.randint(8, 90)

        def boards(r3):
            c = dec(l * w * price * F(11, 10), 2)
            return P(r3, "<And if I add 10% for waste?|What if I buy 10% extra for offcuts?|Plus 10% for cutting waste?>",
                     f"let cost = {lt} m * {wt} m * {price} USD/m^2 * (1 + 10%)\nanswer round(cost / 1 USD, 2)", vnum(c),
                     f"<Then it's {money(c)}.|{money(c)} with the extra.|About {money(c)} with the 10% added.>")
        return P(r2, f"<And flooring at ${price} per square metre?|How much to floor it at ${price} a square metre?|"
                     f"What would flooring cost at ${price} per m²?|If flooring is ${price} a square metre, what's the total?>",
                 f"answer {lt} m * {wt} m * {price} USD/m^2", f"{vnum(l * w * price)} USD",
                 f"<The flooring would cost {money(l * w * price)}.|{money(l * w * price)}.|That comes to {money(l * w * price)}.>",
                 follow=[boards])

    return P(
        rng, lambda: pose(rng, [f"<{owner} {room} is {size}|{owner} {room} measures {size}|the floor of {owner} {room} is {size}>"], qs),
        prog, m2(l * w),
        f"<It's {sq(l * w)}.|The {room} is {sq(l * w)}.|That's {sq(l * w)}.|The area is {vnum(l * w)} m².|"
        f"It comes to {sq(l * w)}.|The floor is {sq(l * w)}.|So {sq(l * w)} of floor.|It has {sq(l * w)} of floor space.|"
        f"There are {sq(l * w)} in it.|{lt} times {wt} gives {sq(l * w)}.|Its area is {sq(l * w)}.|So it is {sq(l * w)} in all.|"
        f"The whole floor comes to {vnum(l * w)} m².>",
        follow=[perim, floor_cost],
        clarify=(pose(rng, [f"<{owner} {room} is {lt} m long|the {room} is {lt} m in length>"], qs),
                 "<How wide is it?|And how wide is the room?|What's its width?>", f"<{wt} m.|It's {wt} m wide.|{wt} metres.>"),
    )


@fam("geometry", 2)
def paint_tins(rng):
    room = pick(rng, _ROOMS)
    l, w = halves(rng, 2.5, 9), halves(rng, 2, 7)
    h = pick(rng, [F(24, 10), F(25, 10), F(26, 10), F(27, 10), F(3), F(28, 10)])
    cover = pick(rng, [5, 6, 8, 10, 12, 15])
    coats = pick(rng, [1, 1, 2])
    walls = 2 * (l + w) * h
    tins = -(-(coats * walls) // cover)
    ct = f"{coats} * walls" if coats > 1 else "walls"
    prog = f"let walls = 2 * ({vnum(l)} m + {vnum(w)} m) * {vnum(h)} m\nanswer ceiling({ct} / {cover} m^2)"
    f_room = f"<the {room} is {vnum(l)} m by {vnum(w)} m|the {room} floor is {vnum(l)} m by {vnum(w)} m|the {room} measures {vnum(l)} m by {vnum(w)} m>"
    f_h = f"<the walls are {vnum(h)} m high|the ceiling is {vnum(h)} m high|it is {vnum(h)} m from floor to ceiling>"
    f_c = f"<a tin covers {cover} m²|one tin does {cover} square metres|each tin covers {cover} square metres>"
    f_coat = [f"<I want {coats} coats|it needs {coats} coats|I'm doing {coats} coats>"] if coats > 1 else []
    qs = [("how many tins do I need for the walls", "how many tins I need for the walls"),
          ("how many tins of paint will the walls take", "how many tins of paint the walls will take"),
          ("how many tins should I buy to paint the walls", "how many tins I should buy to paint the walls")]

    def cost(r2):
        price = F(r2.randint(80, 600), 10)
        return P(r2, f"<At {money(price)} a tin, what does the paint cost?|And the cost if a tin is {money(price)}?|"
                     f"How much is that at {money(price)} per tin?|If tins are {money(price)} each, what do I spend?>",
                 f"{prog.splitlines()[0]}\nlet tins = ceiling({ct} / {cover} m^2)\nanswer tins * {vnum(price)}",
                 vnum(tins * price), f"<The paint comes to {money(tins * price)}.|{money(tins * price)} for the paint.|That's {money(tins * price)}.>")

    def area(r2):
        return P(r2, "<What's the wall area?|How many square metres of wall is that?|And how much wall is there to paint?|"
                     "What area do the walls cover?>",
                 prog.splitlines()[0].replace("let walls = ", "answer "), m2(walls),
                 f"<The walls come to {sq(walls)}.|{sq(walls)} of wall.|There are {sq(walls)} of wall.>")

    return P(
        rng, lambda: pose(rng, [f_room, f_h, f_c] + f_coat, qs, lead=None),
        prog, str(tins),
        f"<You need {pl(tins, 'tin')}.|{pl(tins, 'tin')} of paint.|That takes {pl(tins, 'tin')}.|Buy {pl(tins, 'tin')}.|"
        f"It needs {pl(tins, 'tin')}.|The walls take {pl(tins, 'tin')}.|So {pl(tins, 'tin')}, rounding up.|"
        f"You'll want {pl(tins, 'tin')}.|Get {pl(tins, 'tin')} to be sure of enough.|There is enough with {pl(tins, 'tin')}.>",
        follow=[cost, area],
        clarify=(pose(rng, [f_room, f_h] + f_coat, qs),
                 "<How many square metres does one tin cover?|What does one tin cover?|How much wall does a tin do?>",
                 f"<{cover} m² a tin.|One tin does {cover} square metres.|{cover} square metres.>"),
        keep=["tin"],
    )


@fam("geometry", 2)
def floor_tiles(rng):
    room = pick(rng, ["bathroom", "kitchen", "hall", "patio", "terrace", "laundry room"])
    l, w = halves(rng, 1.5, 8), halves(rng, 1.5, 6)
    s = pick(rng, [20, 25, 30, 40, 45, 50, 60])
    area_cm = l * w * 10000
    tiles = -(-area_cm // (s * s))
    prog = f"answer ceiling(({vnum(l)} m * {vnum(w)} m) / ({s} cm * {s} cm))"
    f_floor = f"<the {room} floor is {vnum(l)} m by {vnum(w)} m|the {room} measures {vnum(l)} m by {vnum(w)} m|I'm tiling {an(vnum(l))} {vnum(l)} m by {vnum(w)} m {room}>"
    f_tile = f"<the tiles are {s} cm square|each tile is {s} cm by {s} cm|I'm using square tiles of {s} cm>"
    qs = [("how many tiles do I need", "how many tiles I need"), ("how many tiles will it take", "how many tiles it will take"),
          ("how many tiles does it take to cover the floor", "how many tiles it takes to cover the floor"),
          ("how many tiles should I get", "how many tiles I should get")]

    def boxes(r2):
        k = pick(r2, [5, 6, 8, 10, 12, 20])
        return P(r2, f"<They come in boxes of {k}. How many boxes?|And if they're sold {k} to a box?|How many boxes of {k} is that?|"
                     f"If a box holds {k}, how many boxes do I buy?>",
                 f"let tiles = ceiling(({vnum(l)} m * {vnum(w)} m) / ({s} cm * {s} cm))\nanswer ceiling(tiles / {k})",
                 str(-(-tiles // k)), f"<{pl(-(-tiles // k), 'box')}.|You'd need {pl(-(-tiles // k), 'box')}.|That's {pl(-(-tiles // k), 'box')}.>")

    def extra(r2):
        p = pick(r2, [5, 10, 15])
        t2 = -(-(area_cm * (100 + p)) // (s * s * 100))
        return P(r2, f"<And with {p}% extra for cutting?|What if I add {p}% for breakage and cuts?|Plus {p}% spare: how many then?|"
                     f"How many if I allow {p}% extra?>",
                 f"answer ceiling(({vnum(l)} m * {vnum(w)} m) / ({s} cm * {s} cm) * (1 + {p}%))",
                 str(t2), f"<Then {pl(t2, 'tile')}.|{t2} tiles.|That makes {t2} tiles.>")

    return P(
        rng, lambda: pose(rng, [f_floor, f_tile], qs), prog, str(tiles),
        f"<You need {pl(tiles, 'tile')}.|{tiles} tiles, counting cut ones as whole.|It takes {pl(tiles, 'tile')}.|"
        f"That's {pl(tiles, 'tile')}.|The floor needs {pl(tiles, 'tile')}.|So {pl(tiles, 'tile')}, rounding up.|"
        f"Get {pl(tiles, 'tile')}.|There is room for {pl(tiles, 'tile')} once cut ones count as whole.|"
        f"You'll use {pl(tiles, 'tile')}.|It is {pl(tiles, 'tile')} in all.|Then {pl(tiles, 'tile')} cover it.|"
        f"With whole tiles only, {pl(tiles, 'tile')}.>",
        follow=[boxes, extra], keep=["tiles"],
    )


@fam("geometry", 2)
def triangle_area(rng):
    what = pick(rng, ["triangular sail", "triangular flag", "triangle", "triangular garden bed", "triangular pennant", "triangular sign"])
    unit = "m" if what in ("triangular sail", "triangular garden bed") else "cm"
    b = halves(rng, 2, 40) if unit == "cm" else halves(rng, 1, 12)
    h = halves(rng, 2, 40) if unit == "cm" else halves(rng, 1, 12)
    area = b * h / 2
    f_b = f"<its base is {vnum(b)} {unit}|it has a base of {vnum(b)} {unit}|the base is {vnum(b)} {unit} long>"
    f_h = f"<its height is {vnum(h)} {unit}|it is {vnum(h)} {unit} high|the height is {vnum(h)} {unit}>"
    lead = f"<I have|There's|We're making|I'm cutting out> {an(what)} {what}"
    qs = [("what is its area", "its area"), ("how big is its area", "how big its area is"),
          (f"how many square {UNIT_WORD[unit][1]} is it", f"how many square {UNIT_WORD[unit][1]} it is"),
          ("how much material is that", "how much material it takes")]

    def other_h(r2):
        h2 = pick(r2, [k for k in range(max(1, int(h) - 8), int(h) + 9) if k != h])
        return P(r2, f"<And with a height of {h2} {unit}?|What if the height were {h2} {unit}?|Same base, {h2} {unit} high?|"
                     f"How about a height of {h2} {unit}?>",
                 f"answer {vnum(b)} {unit} * {h2} {unit} / 2", m2(b * h2 / 2, unit),
                 f"<Then it's {sq(b * h2 / 2, unit)}.|{sq(b * h2 / 2, unit)}.|That gives {sq(b * h2 / 2, unit)}.>")

    def two(r2):
        return P(r2, "<And two of them?|How much for a pair of them?|What if I need 2 of them?|And the area of two together?>",
                 f"answer 2 * {vnum(b)} {unit} * {vnum(h)} {unit} / 2", m2(b * h, unit),
                 f"<Two cover {sq(b * h, unit)}.|{sq(b * h, unit)} for both.|That's {sq(b * h, unit)}.>")

    return P(
        rng, lambda: pose(rng, [f_b, f_h], qs, lead=lead),
        f"answer {vnum(b)} {unit} * {vnum(h)} {unit} / 2", m2(area, unit),
        f"<The area is {sq(area, unit)}.|It's {sq(area, unit)}.|{sq(area, unit)}.|That comes to {sq(area, unit)}.|"
        f"Half of {vnum(b)} times {vnum(h)}: {sq(area, unit)}.|So {sq(area, unit)}.|It covers {sq(area, unit)}.|"
        f"The {what} is {sq(area, unit)}.|There are {sq(area, unit)} in it.|Its area is {vnum(area)} {unit}².>",
        follow=[other_h, two],
    )


@fam("geometry", 3)
def circle(rng):
    thing = pick(rng, ["round table", "pond", "pizza", "circular rug", "round flower bed", "clock face", "trampoline"])
    unit = "cm" if thing in ("pizza", "clock face") else "m"
    r = F(rng.randint(5, 25)) if unit == "cm" else halves(rng, 0.5, 6) if rng.random() < 0.6 else F(rng.randint(3, 19), 10)
    by_d = rng.random() < 0.5
    d = 2 * r
    n = pick(rng, [1, 2, 2, 2, 3])
    places = "1 decimal place" if n == 1 else f"{n} decimal places"
    size = (f"<a diameter of {vnum(d)} {unit}|a width of {vnum(d)} {unit} across>" if by_d else
            f"<a radius of {vnum(r)} {unit}|{an(vnum(r))} {vnum(r)} {unit} radius>")
    size2 = (f"<it is {vnum(d)} {unit} across|its diameter is {vnum(d)} {unit}>" if by_d else
             f"<its radius is {vnum(r)} {unit}|it is {vnum(r)} {unit} from the centre to the edge>")
    rexpr = f"({vnum(d)} / 2)" if by_d else vnum(r)
    word = UNIT_WORD[unit][1]
    lead = f"<I have|There's|We have|My neighbour has> {an(thing)} {thing}"
    tail = f"<, to {places}|, rounded down to {places}>"

    def area_p(nn):
        return f"answer estimate pi * {rexpr}^2 to {nn} digits"

    def circ_p(nn):
        return f"answer estimate pi * {vnum(d)} to {nn} digits" if by_d else f"answer estimate 2 * pi * {vnum(r)} to {nn} digits"

    def circ(r2):
        e = est(d, n, 1)
        return P(r2, "<And its circumference?|How far is it around the edge?|What's the distance round it?|And the length of the rim?|"
                     "How long is the edge all the way round?>",
                 circ_p(n), e,
                 f"<About {est_num(e)} {word} around.|The circumference is about {est_num(e)} {unit}.|Roughly {est_num(e)} {unit}.>")

    def bigger(r2):
        r_2 = r + pick(r2, [1, 2, 3]) if unit == "cm" else r + F(pick(r2, [1, 2, 3]), 2)
        e = est(r_2 * r_2, n, 1)
        return P(r2, f"<And with a radius of {vnum(r_2)} {unit}?|What if the radius were {vnum(r_2)} {unit}?|"
                     f"How about one with {an(vnum(r_2))} {vnum(r_2)} {unit} radius?|And a radius of {vnum(r_2)} {unit}: what area?>",
                 f"answer estimate pi * {vnum(r_2)}^2 to {n} digits", e,
                 f"<Then the area is about {est_num(e)} square {word}.|About {est_num(e)} {unit}².|Roughly {est_num(e)} square {word}.>")

    if rng.random() < 0.7:
        e = est(r * r, n, 1)
        qs = [(f"what is its area{tail}", f"its area{tail}"), (f"how big is its area{tail}", f"how big its area is{tail}"),
              (f"how many square {word} does it cover{tail}", f"how many square {word} it covers{tail}")]
        return P(
            rng, lambda: (pose(rng, [size2], qs, lead=lead) if rng.random() < 0.7 else
                          spin(rng, f"<What is the area of {an(thing)} {thing} with {size}, to {places}?|"
                                    f"<Give me|I need> the area of {an(thing)} {thing} with {size}, to {places}<.|, please.>|"
                                    f"{an(thing).capitalize()} {thing} has {size}. How big is its area, to {places}?>")),
            area_p(n), e,
            f"<About {est_num(e)} square {word}.|The area is about {est_num(e)} {unit}².|Roughly {est_num(e)} square {word}.|"
            f"It covers about {est_num(e)} {unit}².|That's about {est_num(e)} square {word}.|Close to {est_num(e)} square {word}.|"
            f"So about {est_num(e)} {unit}², cut to {places}.|The {thing} is about {est_num(e)} square {word}.|"
            f"It comes to {est_num(e)} {unit}² or a little more.>",
            follow=[circ, bigger],
        )
    e = est(d, n, 1)
    qs = [(f"what is its circumference{tail}", f"its circumference{tail}"), (f"how far is it around the edge{tail}", f"how far it is around the edge{tail}"),
          (f"how long is the edge all round{tail}", f"how long the edge is all round{tail}")]
    return P(
        rng, lambda: pose(rng, [size2], qs, lead=lead),
        circ_p(n), e,
        f"<About {est_num(e)} {word}.|The circumference is about {est_num(e)} {unit}.|Roughly {est_num(e)} {unit} round.|"
        f"It's about {est_num(e)} {word} around.|That comes to about {est_num(e)} {unit}.|So about {est_num(e)} {unit} of edge.|"
        f"The edge is about {est_num(e)} {word} long.|Just over {est_num(e)} {unit}.|It is about {est_num(e)} {unit} all round.>",
        follow=[lambda r2: P(r2, f"<And its area?|What's its area, to {places}?|How big is it in area?|And how much area does it cover?>",
                             area_p(n), est(r * r, n, 1),
                             f"<About {est_num(est(r * r, n, 1))} square {word}.|Roughly {est_num(est(r * r, n, 1))} {unit}².>"),
                lambda r2: P(r2, f"<And half of it, a semicircle: what area, to {places}?|What's the area of half of it, to {places}?|"
                                 f"If I only cover half of it, how much area is that, to {places}?>",
                             f"answer estimate pi * {rexpr}^2 / 2 to {n} digits", est(r * r / 2, n, 1),
                             f"<About {est_num(est(r * r / 2, n, 1))} square {word}.|Half is about {est_num(est(r * r / 2, n, 1))} {unit}².>")],
    )


_TRIPLES = [(3, 4, 5), (5, 12, 13), (8, 15, 17), (7, 24, 25), (6, 8, 10), (9, 12, 15), (20, 21, 29), (9, 40, 41)]


@fam("geometry", 3)
def pythagoras(rng):
    form = rng.randrange(3)
    n = pick(rng, [1, 2])
    places = "1 decimal place" if n == 1 else "2 decimal places"
    if rng.random() < 0.4:
        a, b, c = pick(rng, _TRIPLES)
        k = pick(rng, [F(1), F(2), F(1, 2), F(3), F(4), F(3, 2), F(5, 2)])
        a, b, c = a * k, b * k, c * k
    else:
        a, b = halves(rng, 1, 30), halves(rng, 1, 30)
        c = None

    def hyp_prog(x, y):
        q = x * x + y * y
        r = square_root(q)
        if r is not None:
            return f"answer sqrt({vnum(x)}^2 + {vnum(y)}^2)", vnum(r), vnum(r), ""
        e = est(q, n, root=True)
        return f"answer estimate sqrt({vnum(x)}^2 + {vnum(y)}^2) to {n} digits", e, "about " + est_num(e), f", to {places}"

    if form == 0:
        w, h = (max(a, b), min(a, b))
        prog, exp, said, tail = hyp_prog(w, h)
        thing = pick(rng, ["screen", "TV", "tablet", "monitor", "laptop screen", "picture frame", "poster"])
        unit = "inches" if thing in ("screen", "TV", "tablet", "monitor", "laptop screen") else "cm"
        if max(w, h) < (20 if unit == "cm" else 9) or min(w, h) * 4 < max(w, h):
            w, h = max(w, h) * (4 if max(w, h) < 9 else 1), max(w, h) * (4 if max(w, h) < 9 else 1) * F(rng.randint(5, 8), 10)
            prog, exp, said, tail = hyp_prog(w, h)

        def other(r2):
            h2 = pick(r2, [k for k in range(max(2, int(h) - 10), int(h) + 10) if k != h and k < w])
            pr, ex, sd, _ = hyp_prog(w, F(h2))
            return P(r2, f"<And if it were {h2} {unit} high?|What if the height were {h2} {unit}?|Same width, {h2} {unit} tall?|"
                         f"How about {h2} {unit} high?>",
                     pr, ex, f"<Then the diagonal is {sd} {unit}.|{cap(sd)} {unit}.|That gives {sd} {unit}.>")

        return P(
            rng, lambda: pose(rng, [f"<it is {vnum(w)} {unit} wide|its width is {vnum(w)} {unit}>",
                                    f"<it is {vnum(h)} {unit} high|its height is {vnum(h)} {unit}>"],
                              [(f"how long is its diagonal{tail}", f"how long its diagonal is{tail}"),
                               (f"what is the diagonal{tail}", f"the diagonal{tail}"),
                               (f"how far is it corner to corner{tail}", f"how far it is corner to corner{tail}")],
                              lead=f"<I have|There's|I'm looking at> {an(thing)} {thing}"),
            prog, exp, f"<The diagonal is {said} {unit}.|{cap(said)} {unit}.|It measures {said} {unit} across.|"
                       f"Corner to corner it's {said} {unit}.|That's {said} {unit}.|So {said} {unit} on the diagonal.|"
                       f"The {thing} is {said} {unit} across the diagonal.|It is {said} {unit} from corner to corner.>",
            follow=[other],
        )
    if form == 1:
        if c is None or c > 12:
            c = halves(rng, 2, 12)
            a = halves(rng, 0.5, float(c) - 0.5)
        else:
            a = min(a, b)
        q = c * c - a * a
        r = square_root(q)
        if r is not None:
            prog, exp, said, tail = f"answer sqrt({vnum(c)}^2 - {vnum(a)}^2)", vnum(r), vnum(r), ""
        else:
            e = est(q, n, root=True)
            prog, exp, said, tail = f"answer estimate sqrt({vnum(c)}^2 - {vnum(a)}^2) to {n} digits", e, "about " + est_num(e), f", to {places}"

        def move(r2):
            a2 = pick(r2, [F(k, 2) for k in range(1, int(c * 2)) if F(k, 2) != a])
            q2 = c * c - a2 * a2
            r_ = square_root(q2)
            if r_ is not None:
                return P(r2, f"<And if the foot is {vnum(a2)} m from the wall?|What if I move the foot to {vnum(a2)} m out?|"
                             f"And with the foot {vnum(a2)} m away?>",
                         f"answer sqrt({vnum(c)}^2 - {vnum(a2)}^2)",
                         vnum(r_), f"<Then it reaches {vnum(r_)} m up.|{vnum(r_)} m up the wall.>")
            e2 = est(q2, 2, root=True)
            return P(r2, f"<And if the foot is {vnum(a2)} m from the wall, to 2 decimal places?|What if the foot is {vnum(a2)} m out? To 2 decimal places.|"
                         f"And with the foot {vnum(a2)} m away, to 2 decimal places?>",
                     f"answer estimate sqrt({vnum(c)}^2 - {vnum(a2)}^2) to 2 digits", e2,
                     f"<Then it reaches about {est_num(e2)} m up the wall.|About {est_num(e2)} m up.>")

        return P(
            rng, lambda: pose(rng, [f"<{an(vnum(c))} {vnum(c)} m ladder leans against a wall|I lean {an(vnum(c))} {vnum(c)} m ladder against a wall|a ladder {vnum(c)} m long rests on a wall>",
                                    f"<its foot is {vnum(a)} m from the wall|the foot stands {vnum(a)} m out from the wall|the bottom is {vnum(a)} m away from the wall>"],
                              [(f"how high up the wall does it reach{tail}", f"how high up the wall it reaches{tail}"),
                               (f"how far up does the top go{tail}", f"how far up the top goes{tail}"),
                               (f"at what height does it touch the wall{tail}", f"at what height it touches the wall{tail}")], shuffle=False),
            prog, exp, f"<It reaches {said} m up the wall.|{cap(said)} metres.|The top is {said} m up.|It touches the wall at {said} m.|"
                       f"That's {said} m high.|So {said} m up.|The ladder reaches {said} m.|It gets to {said} m above the ground.>",
            follow=[move], keep=["ladder"],
        )
    prog, exp, said, tail = hyp_prog(a, b)
    per_said = vnum(a + b + square_root(a * a + b * b)) if not tail else "about " + est_num(est_sum(a + b, a * a + b * b, n))
    return P(
        rng, lambda: pose(rng, [f"<a right triangle has legs of {vnum(a)} cm and {vnum(b)} cm|the two short sides of a right-angled triangle are {vnum(a)} cm and {vnum(b)} cm|"
                                f"a right-angled triangle has short sides {vnum(a)} cm and {vnum(b)} cm>"],
                          [(f"how long is the hypotenuse{tail}", f"how long the hypotenuse is{tail}"),
                           (f"what is the long side{tail}", f"the long side{tail}"), (f"how long is the third side{tail}", f"how long the third side is{tail}")]),
        prog, exp, f"<The hypotenuse is {said} cm.|{cap(said)} cm.|The long side is {said} cm.|It's {said} cm.|That gives {said} cm.|"
                   f"So the third side is {said} cm.|The longest side comes to {said} cm.|It is {said} cm long.>",
        follow=[lambda r2: P(r2, "<And the triangle's area?|What's its area?|How big is the triangle in area?|And its area, then?>",
                             f"answer {vnum(a)} cm * {vnum(b)} cm / 2", m2(a * b / 2, "cm"),
                             f"<The area is {sq(a * b / 2, 'cm')}.|{sq(a * b / 2, 'cm')}.>"),
                lambda r2: P(r2, "<And its perimeter?|How far is it round all three sides?|What do the three sides add up to?>",
                             (f"answer {vnum(a)} + {vnum(b)} + sqrt({vnum(a)}^2 + {vnum(b)}^2)" if not tail else
                              f"answer estimate {vnum(a)} + {vnum(b)} + sqrt({vnum(a)}^2 + {vnum(b)}^2) to {n} digits"),
                             vnum(a + b + square_root(a * a + b * b)) if not tail else est_sum(a + b, a * a + b * b, n),
                             f"<The perimeter is {per_said} cm.|{cap(per_said)} cm all round.>")],
    )


def est_sum(k, q, n):
    """What `estimate k + sqrt(q) to n digits` prints."""
    with localcontext() as ctx:
        ctx.prec = 90
        k, q = F(k), F(q)
        x = Decimal(k.numerator) / Decimal(k.denominator) + (Decimal(q.numerator) / Decimal(q.denominator)).sqrt()
        return _trunc(x, n)


@fam("geometry", 2)
def tank_litres(rng):
    thing = pick(rng, ["fish tank", "aquarium", "water trough", "planter box", "storage box", "cool box", "bath"])
    l, w, h = rng.randint(2, 20) * 5, rng.randint(2, 12) * 5, rng.randint(2, 12) * 5
    if thing == "bath":
        l, w, h = rng.randint(30, 36) * 5, rng.randint(14, 18) * 5, rng.randint(8, 12) * 5
    vol = F(l * w * h, 1000)
    prog = pick(rng, [f"answer {l} cm * {w} cm * {h} cm in L", f"let volume = {l} cm * {w} cm * {h} cm\nanswer volume in L"])
    size = f"<{l} cm long, {w} cm wide and {h} cm deep|{l} cm by {w} cm by {h} cm>"
    qs = [("how many litres does it hold", "how many litres it holds"), ("how much water fits in it", "how much water fits in it"),
          ("what is its volume in litres", "its volume in litres"), ("how many litres will fill it", "how many litres will fill it")]

    def fill(r2):
        rates = [r for r in (2, 4, 5, 6, 8, 10, 12, 15, 20) if finite(vol / r) and len(vnum(vol / r)) <= 6]
        if not rates:
            rates = [5]
        r = pick(r2, rates)
        t = vol / r
        if not finite(t):
            return P(r2, "<How many litres is half of that?|And half full?|What's half of it?>",
                     f"answer ({l} cm * {w} cm * {h} cm in L) / 2",
                     f"{vnum(vol / 2)} L", f"<Half is {vnum(vol / 2)} litres.|{vnum(vol / 2)} litres.>")
        return P(r2, f"<How long to fill it at {r} litres a minute?|And at {r} L per minute, how long does filling take?|"
                     f"If the hose gives {r} litres a minute, how long?|How many minutes at {r} L a minute?>",
                 f"answer ({l} cm * {w} cm * {h} cm in L) / ({r} L/min)", f"{vnum(t)} min",
                 f"<{vnum(t)} minutes.|It takes {vnum(t)} minutes.|About {vnum(t)} min.>")

    def depth(r2):
        d = pick(r2, [k for k in range(1, h // 5) if k * 5 != h] or [1]) * 5
        return P(r2, f"<And how much if I fill it only {d} cm deep?|How many litres to a depth of {d} cm?|"
                     f"What if the water is just {d} cm deep?|And filled to {d} cm?>",
                 f"answer {l} cm * {w} cm * {d} cm in L", f"{vnum(F(l * w * d, 1000))} L",
                 f"<{vnum(F(l * w * d, 1000))} litres.|Then it holds {vnum(F(l * w * d, 1000))} litres.>")

    return P(
        rng, lambda: pose(rng, [f"<the {thing} is {size}|it measures {size} inside>"], qs,
                          lead=f"<I have|We bought|There's|My neighbour has> {an(thing)} {thing}"),
        prog, f"{vnum(vol)} L",
        f"<It holds {vnum(vol)} litres.|{vnum(vol)} litres.|That's {vnum(vol)} litres.|The {thing} takes {vnum(vol)} litres.|"
        f"Its volume is {vnum(vol)} L.|So {vnum(vol)} litres fit in it.|It fills with {vnum(vol)} litres.|"
        f"There is room for {vnum(vol)} litres.|It can hold {vnum(vol)} L of water.>",
        follow=[fill, depth],
    )


@fam("geometry", 2)
def cylinder(rng):
    thing = pick(rng, ["tin can", "cooking pot", "rain barrel", "glass", "vase", "water tank", "bucket"])
    big = thing in ("rain barrel", "water tank")
    r = rng.randint(20, 60) if big else rng.randint(3, 15)
    h = rng.randint(50, 150) if big else rng.randint(8, 40)
    by_d = rng.random() < 0.4
    size = f"<a diameter of {2 * r} cm|{an(2 * r)} {2 * r} cm diameter>" if by_d else f"<a radius of {r} cm|{an(r)} {r} cm radius>"
    rx = f"({2 * r} / 2)" if by_d else str(r)
    e = est(r * r * h, 1, 1)
    f_shape = f"<it is a cylinder with {size}|it's cylindrical, with {size}>"
    f_h = f"<it is {h} cm tall|its height is {h} cm|it stands {h} cm high>"
    qs = [("what is its volume in cm³, to 1 decimal place", "its volume in cm³, to 1 decimal place"),
          ("how many cubic centimetres does it hold, to 1 decimal place", "how many cubic centimetres it holds, to 1 decimal place"),
          ("what's its volume to 1 decimal place, in cubic centimetres", "its volume to 1 decimal place, in cubic centimetres")]

    def litres(r2):
        e2 = est(F(r * r * h, 1000), 2, 1)
        return P(r2, "<And how many litres is that, at 1000 cm³ to the litre, to 2 decimal places?|"
                     "What's that in litres (1000 cm³ each), to 2 decimal places?|In litres, with 1000 cm³ a litre, to 2 decimal places?>",
                 f"answer estimate pi * {rx}^2 * {h} / 1000 to 2 digits", e2,
                 f"<About {est_num(e2)} litres.|That's about {est_num(e2)} litres.|Roughly {est_num(e2)} L.>")

    def taller(r2):
        h2 = pick(r2, [k for k in range(5, 200, 5) if k != h])
        e3 = est(r * r * h2, 1, 1)
        return P(r2, f"<And if it were {h2} cm tall?|What if the height were {h2} cm?|Same width, {h2} cm high?|How about {h2} cm tall?>",
                 f"answer estimate pi * {rx}^2 * {h2} to 1 digits", e3,
                 f"<Then about {est_num(e3)} cm³.|About {est_num(e3)} cubic centimetres.>")

    return P(
        rng, lambda: pose(rng, [f_shape, f_h], qs, lead=f"<I have|There's|We use|My kitchen has> {an(thing)} {thing}"),
        f"answer estimate pi * {rx}^2 * {h} to 1 digits", e,
        f"<About {est_num(e)} cm³.|Its volume is about {est_num(e)} cubic centimetres.|Roughly {est_num(e)} cm³.|"
        f"It holds about {est_num(e)} cm³.|That's about {est_num(e)} cubic centimetres.|So about {est_num(e)} cm³.|"
        f"The {thing} takes about {est_num(e)} cm³.|There is room for about {est_num(e)} cm³.|Just over {est_num(e)} cm³.>",
        follow=[litres, taller],
    )


@fam("geometry", 2)
def triangle_angle(rng):
    form = rng.randrange(4)
    if form == 3:
        a, b, c = rng.randint(40, 140), rng.randint(40, 140), rng.randint(30, 130)
        if a + b + c >= 345:
            a, b, c = a - 40, b - 30, c - 20
        d = 360 - a - b - c
        shape = pick(rng, ["quadrilateral", "four-sided field", "kite-shaped garden", "four-sided plot", "four-sided room"])
        return P(
            rng, lambda: pose(rng, [f"<three angles of {an(shape)} {shape} are {a}°, {b}° and {c}°|{an(shape)} {shape} has angles of {a}, {b} and {c} degrees|"
                                    f"three of the corners of {an(shape)} {shape} measure {a}°, {b}° and {c}°>"],
                              [("what is the fourth angle", "the fourth angle"), ("how big is the last angle", "how big the last angle is"),
                               ("what does the fourth corner measure", "what the fourth corner measures")]),
            f"answer 360 - {a} - {b} - {c}", str(d),
            f"<The fourth angle is {d} degrees.|It's {d}°.|{d} degrees.|That leaves {d}°.|The last corner is {d}°.|"
            f"So the fourth is {d} degrees.|It must be {d}°.|What's left of 360 is {d}°.|The missing angle is {d}°.>",
            follow=[lambda r2: P(r2, "<Which is the biggest angle, then?|And the largest of the four?|What's the biggest of them?>",
                                 f"answer max([{a}, {b}, {c}, {d}])", str(max(a, b, c, d)),
                                 f"<The biggest is {max(a, b, c, d)}°.|{max(a, b, c, d)} degrees.>")],
        )
    if form == 0:
        a = rng.randint(10, 150)
        b = rng.randint(5, 170 - a)
        c = 180 - a - b

        def other(r2):
            b2 = pick(r2, [k for k in range(5, 175 - a) if k != b])
            return P(r2, f"<And if the second angle were {b2} degrees?|What if it were {b2}° instead of {b}°?|Same first angle, but {b2}° for the second?|"
                         f"How about {a}° and {b2}°?>",
                     f"answer 180 - {a} - {b2}", str(180 - a - b2),
                     f"<Then the third angle is {180 - a - b2} degrees.|{180 - a - b2}°.|That leaves {180 - a - b2}°.>")

        def kind(r2):
            big = max(a, b, c)
            word = "obtuse" if big > 90 else "right-angled" if big == 90 else "acute"
            return P(r2, "<So is the triangle acute, right-angled or obtuse?|What kind of triangle is it, by its biggest angle?|"
                         "Is it acute or obtuse, then?>",
                     f"answer max([{a}, {b}, {c}])", str(big),
                     f"<The biggest angle is {big}°, so it's {word}.|It's {word}: its largest angle is {big}°.>")

        return P(
            rng, lambda: pose(rng, [f"<two angles of a triangle are {a}° and {b}°|a triangle has angles of {a} degrees and {b} degrees|"
                                    f"one angle of a triangle is {a}° and another is {b}°>"],
                              [("what is the third angle", "the third angle"), ("how big is the third one", "how big the third one is"),
                               ("what does the last angle measure", "what the last angle measures")]),
            f"answer 180 - {a} - {b}", str(c),
            f"<The third angle is {c} degrees.|It's {c}°.|{c} degrees.|That leaves {c}°.|So the third is {c}°.|"
            f"It must be {c} degrees.|The missing angle is {c}°.|Then the last one is {c}°.|The third one comes to {c}°.>",
            follow=[other, kind],
        )
    if form == 1:
        apex = rng.randrange(10, 170, 2)
        base = (180 - apex) // 2
        return P(
            rng, lambda: pose(rng, [f"<an isosceles triangle has a top angle of {apex}°|in an isosceles triangle the angle between the equal sides is {apex} degrees|"
                                    f"the apex angle of an isosceles triangle is {apex}°>"],
                              [("what are the two equal base angles", "the two equal base angles"),
                               ("how big is each of the other two angles", "how big each of the other two angles is"),
                               ("what is each base angle", "what each base angle is")]),
            f"answer (180 - {apex}) / 2", str(base),
            f"<Each base angle is {base} degrees.|They're {base}° each.|{base}° each.|Both are {base} degrees.|"
            f"So each one is {base}°.|The two base angles are {base}° each.|That gives {base}° for each.|Each of them is {base}°.>",
            keep=["isosceles"],
            follow=[lambda r2: (lambda ap: P(r2, f"<And with a top angle of {ap}°?|What if the top angle were {ap}°?|How about {ap}° at the top?>",
                                             f"answer (180 - {ap}) / 2",
                                             vnum(F(180 - ap, 2)), f"<Then each is {vnum(F(180 - ap, 2))} degrees.|{vnum(F(180 - ap, 2))}° each.>"))(
                pick(r2, [k for k in range(20, 160, 4) if k != apex]))],
        )
    a = rng.randint(5, 85)
    return P(
        rng, lambda: pose(rng, [f"<a right-angled triangle has one angle of {a}°|one of the acute angles in a right triangle is {a} degrees|"
                                f"a right triangle has {an(a)} {a}° angle>"],
                          [("what is the other small angle", "the other small angle"), ("what's the other acute angle", "the other acute angle"),
                           ("how big is the remaining angle", "how big the remaining angle is")]),
        f"answer 180 - 90 - {a}", str(90 - a),
        f"<The other angle is {90 - a} degrees.|It's {90 - a}°.|{90 - a} degrees.|That leaves {90 - a}°.|So it is {90 - a}°.|"
        f"The other acute angle is {90 - a}°.|It must be {90 - a} degrees.|Then the last one is {90 - a}°.>",
        follow=[lambda r2: P(r2, "<And the right angle plus the other two?|What do all three add up to?|Check: what's the total of the three?>",
                             f"answer 90 + {a} + {90 - a}", "180", "<They add up to 180°.|180 degrees, as they must.>")],
    )


@fam("geometry", 2)
def map_scale(rng):
    scale = pick(rng, [10000, 20000, 25000, 50000, 100000, 200000, 250000, 500000])
    place = pick(rng, ["two villages", "the campsite and the lake", "the station and the castle", "two towns",
                       "the farm and the bridge", "the school and the harbour"])
    f_scale = f"<the map's scale is 1:{scale}|my map is 1:{scale}|the map has a scale of 1:{scale}>"
    if rng.random() < 0.65:
        d = halves(rng, 1, 30)
        real = d * scale / 100000

        def again(r2):
            d2 = pick(r2, [F(k, 2) for k in range(2, 60) if F(k, 2) != d])
            return P(r2, f"<And {vnum(d2)} cm on the same map?|What about {vnum(d2)} cm?|How far is {vnum(d2)} cm on it?|And a gap of {vnum(d2)} cm?>",
                     f"answer {vnum(d2)} cm * {scale} in km", f"{vnum(d2 * scale / 100000)} km",
                     f"<That's {vnum(d2 * scale / 100000)} km.|{vnum(d2 * scale / 100000)} km in real life.>")

        def walk(r2):
            v = pick(r2, [4, 5])
            t = real / v
            return P(r2, f"<How long would that take to walk at {v} km/h?|And walking at {v} km an hour, how long?|At {v} km/h on foot, how long is that?>",
                     f"answer {vnum(d)} cm * {scale} / ({v} km/h) in min", f"{vnum(t * 60)} min",
                     f"<About {vnum(t * 60)} minutes.|{vnum(t * 60)} minutes on foot.>")

        return P(
            rng, lambda: pose(rng, [f_scale, f"<{place} are {vnum(d)} cm apart on it|on the map, {place} are {vnum(d)} cm apart|{place} are {vnum(d)} cm apart on the map>"],
                              [("how far apart are they in real life, in km", "how far apart they are in real life, in km"),
                               ("what's the real distance in kilometres", "the real distance in kilometres"),
                               ("how many km apart are they really", "how many km apart they really are")], shuffle=False),
            f"answer {vnum(d)} cm * {scale} in km", f"{vnum(real)} km",
            f"<They are {vnum(real)} km apart.|{vnum(real)} km in real life.|That's {vnum(real)} km.|The real distance is {vnum(real)} km.|"
            f"So {vnum(real)} km on the ground.|It works out to {vnum(real)} km.|On the ground it is {vnum(real)} km.|"
            f"In real life they're {vnum(real)} km apart.>",
            follow=[again] + ([walk] if finite(real * 60 / 4) and finite(real * 60 / 5) and (real * 12).denominator == 1 else []),
            clarify=(pose(rng, [f"<{place} are {vnum(d)} cm apart on my map|on my map, {place} are {vnum(d)} cm apart>"],
                          [("how far is that in km", "how far that is in km"), ("what's that in real life", "what that is in real life")]),
                     "<What is the map's scale?|What scale is the map?|Which scale does the map use?>", f"<1:{scale}.|It's 1:{scale}.>"),
        )
    km = F(rng.randint(1, 80), 2) if scale < 100000 else F(rng.randint(2, 200))
    cm = km * 100000 / scale
    return P(
        rng, lambda: pose(rng, [f"<{place} are {vnum(km)} km apart|the distance between {place} is {vnum(km)} km>", f_scale],
                          [("how far apart are they on the map, in cm", "how far apart they are on the map, in cm"),
                           ("how many centimetres is that on the map", "how many centimetres that is on the map"),
                           ("how long is the line between them on the map, in cm", "how long the line between them is on the map, in cm")]),
        f"answer {vnum(km)} km / {scale} in cm", f"{vnum(cm)} cm",
        f"<{vnum(cm)} cm on the map.|They'd be {vnum(cm)} cm apart on the map.|That's {vnum(cm)} cm.|On the map it is {vnum(cm)} cm.|"
        f"So {vnum(cm)} cm.|It comes to {vnum(cm)} cm on paper.|The line is {vnum(cm)} cm long.|Measure {vnum(cm)} cm on the map.>",
        follow=[lambda r2: (lambda k2: P(r2, f"<And {k2} km?|What about {k2} km on the same map?|How long is {k2} km on it?>",
                                         f"answer {k2} km / {scale} in cm", f"{vnum(F(k2 * 100000, scale))} cm",
                                         f"<{vnum(F(k2 * 100000, scale))} cm.|That's {vnum(F(k2 * 100000, scale))} cm on the map.>"))(
            pick(r2, [k for k in range(1, 60) if k != km]))],
    )


@fam("geometry", 2)
def fencing_cost(rng):
    what = pick(rng, ["garden", "paddock", "yard", "vegetable plot", "dog run", "playground"])
    l, w = rng.randint(4, 60), rng.randint(3, 40)
    price = pick(rng, [F(rng.randint(5, 60)), F(rng.randint(10, 120), 2)])
    gate = pick(rng, [0, 0, 1, 2, 3])
    length = 2 * (l + w) - gate
    prog = (f"answer (2 * ({l} m + {w} m) - {gate} m) * {vnum(price)} USD/m" if gate
            else pick(rng, [f"answer 2 * ({l} m + {w} m) * {vnum(price)} USD/m",
                            f"let fence = 2 * ({l} m + {w} m)\nanswer fence * {vnum(price)} USD/m"]))
    facts = [f"<the {what} is a rectangle {l} m by {w} m|the {what} is rectangular, {l} m by {w} m|the {what} measures {l} m by {w} m>",
             f"<fencing costs {money(price)} a metre|fence is {money(price)} per metre|the fencing is {money(price)} a metre>"]
    if gate:
        facts.append(f"<I'm leaving {an(gate)} {gate} m gap for a gate|there's {an(gate)} {gate} m gap for the gate|{an(gate)} {gate} m gateway stays open>")
    qs = [("what will the fence cost", "what the fence will cost"), ("how much will it cost to fence it", "how much it will cost to fence it"),
          ("what does the fencing come to", "what the fencing comes to"), ("how much do I spend on fencing", "how much I spend on fencing")]

    def area(r2):
        return P(r2, f"<And the area inside the fence?|How big is the {what}?|What area does it enclose?|And how much ground is inside?>",
                 f"answer {l} m * {w} m", m2(l * w),
                 f"<It's {sq(l * w)}.|The {what} is {sq(l * w)}.|{sq(l * w)} inside.>")

    def fence_len(r2):
        def posts(r3):
            g = pick(r3, [k for k in (2, 3, 4, 5) if (2 * (l + w)) % k == 0])
            return P(r3, f"<With a post every {g} m, how many posts?|And posts {g} m apart: how many?|How many posts at {g} m spacing?>",
                     f"answer 2 * ({l} + {w}) / {g}", str(2 * (l + w) // g),
                     f"<{2 * (l + w) // g} posts.|You'd need {2 * (l + w) // g} posts all round.>")
        return P(r2, "<How many metres of fence is that?|And how long is the fence?|What length of fencing do I need?|And the total length of fence?>",
                 f"answer 2 * ({l} m + {w} m) - {gate} m" if gate else f"answer 2 * ({l} m + {w} m)",
                 f"{length} m", f"<{length} metres of fence.|The fence is {length} m long.|You need {length} m.>",
                 follow=[] if gate else [posts])

    return P(
        rng, lambda: pose(rng, facts, qs, lead=f"<I want to fence|We're fencing|My neighbour is fencing> {an(what)} {what}"),
        prog, f"{vnum(length * price)} USD",
        f"<The fence will cost {money(length * price)}.|{money(length * price)}.|That comes to {money(length * price)}.|"
        f"It costs {money(length * price)} to fence.|So {money(length * price)} for the fencing.|The fencing is {money(length * price)} in all.|"
        f"You'll spend {money(length * price)}.|Fencing it all comes to {money(length * price)}.|It is {money(length * price)} for the lot.>",
        follow=[area, fence_len],
    )


@fam("geometry", 1)
def boxes_fit(rng):
    small = [rng.randint(2, 30) for _ in range(3)]
    big = [s * rng.randint(1, 6) + rng.randint(0, s - 1) for s in small]
    what, inside = pick(rng, [("shipping crate", "boxes"), ("storage bin", "shoe boxes"), ("carton", "packets"),
                              ("drawer", "cases"), ("van", "crates")])
    count = 1
    for s, b in zip(small, big):
        count *= b // s
    prog = "answer " + " * ".join(f"floor({b} cm / {s} cm)" for s, b in zip(small, big))
    dims = lambda xs: " by ".join(map(str, xs)) + " cm"
    room = [b // s for s, b in zip(small, big)]

    def layer(r2):
        return P(r2, "<How many go in one layer on the bottom?|And how many fit on the floor of it?|How many in the bottom layer?>",
                 f"answer floor({big[0]} cm / {small[0]} cm) * floor({big[1]} cm / {small[1]} cm)", str(room[0] * room[1]),
                 f"<{room[0] * room[1]} in a layer.|The bottom layer takes {room[0] * room[1]}.>")

    def layers(r2):
        return P(r2, "<And how many layers high?|How many layers can I stack?|How many rows go up?>",
                 f"answer floor({big[2]} cm / {small[2]} cm)", str(room[2]),
                 f"<{pl(room[2], 'layer')}.|It stacks {room[2]} high.>")

    return P(
        rng, lambda: pose(rng, [f"<the {what} measures {dims(big)} inside|the inside of the {what} is {dims(big)}>",
                                f"<each of the {inside} is {dims(small)}|the {inside} are {dims(small)}>",
                                "<they all face the same way|every one stands the same way as the " + what + ">"],
                          [(f"how many {inside} fit", f"how many {inside} fit"), (f"how many {inside} can I pack in it", f"how many {inside} I can pack in it"),
                           (f"how many {inside} will go in", f"how many {inside} will go in")]),
        prog, str(count),
        f"<{count} {inside} fit.|You can fit {count}.|{count} of them.|It takes {count} {inside}.|That's {count}.|So {count} fit in.|"
        f"There is room for {count}.|It holds {count} {inside}, all facing one way.|The {what} takes {count}.>",
        follow=[layer, layers],
    )


@fam("geometry", 2)
def square_from_area(rng):
    thing = pick(rng, ["square garden", "square room", "square field", "square tile", "square rug", "square plot"])
    unit = "cm" if thing in ("square tile", "square rug") else "m"
    top = {"square tile": 60, "square rug": 300, "square room": 10, "square plot": 60}.get(thing, 120)
    if rng.random() < 0.5:
        s = rng.randint(2, top)
        a = s * s
        prog, exp, said, tail = pick(rng, [f"answer sqrt({a})", f"answer find side in 1..{a} where side^2 = {a}"]), str(s), str(s), ""
        if "find" in prog:
            exp = f"side = {s}"
        p_prog, p_exp, p_said = f"answer 4 * sqrt({a})", str(4 * s), str(4 * s)
    else:
        a = pick(rng, [k for k in range(5, top * top) if square_root(k) is None])
        n = pick(rng, [1, 2])
        tail = f"<, to {'1 decimal place' if n == 1 else '2 decimal places'}|, rounded down to {'1 decimal place' if n == 1 else '2 decimal places'}>"
        exp = est(a, n, root=True)
        prog, said = f"answer estimate sqrt({a}) to {n} digits", "about " + est_num(exp)
        p_exp = est(16 * a, n, root=True)
        p_prog, p_said = f"answer estimate 4 * sqrt({a}) to {n} digits", "about " + est_num(p_exp)

    return P(
        rng, lambda: pose(rng, [f"<it has an area of {area_txt(a, unit)}|its area is {area_txt(a, unit)}|it covers {area_txt(a, unit)}>"],
                          [(f"how long is each side{tail}", f"how long each side is{tail}"), (f"what is its side length{tail}", f"its side length{tail}"),
                           (f"how wide is it{tail}", f"how wide it is{tail}")],
                          lead=f"<I have|There's|We have|My neighbour has> {an(thing)} {thing}"),
        prog, exp,
        f"<Each side is {said} {unit}.|{cap(said)} {unit} a side.|The side is {said} {unit}.|It's {said} {unit} on each side.|"
        f"So {said} {unit} each way.|Its sides are {said} {unit}.|That gives {said} {unit}.|It is {said} {unit} wide.|"
        f"The {thing} is {said} {unit} by {said} {unit}.>",
        follow=[lambda r2: P(r2, "<And its perimeter?|How far is it around?|What's the distance round the edge?|And all four sides together?>",
                             p_prog, p_exp, f"<The perimeter is {p_said} {unit}.|{cap(p_said)} {unit} round.>"),
                lambda r2: (lambda k: P(r2, f"<And a square with {k} times the area?|What if the area were {k} times bigger: what side?|"
                                            f"How long are the sides of one with {k} times the area?>",
                                        f"answer estimate sqrt({k} * {a}) to 2 digits" if square_root(k * a) is None else f"answer sqrt({k} * {a})",
                                        est(k * a, 2, root=True) if square_root(k * a) is None else vnum(square_root(k * a)),
                                        "<About {0} {1}.|The side would be {0} {1}.>".format(
                                            est_num(est(k * a, 2, root=True)) if square_root(k * a) is None else vnum(square_root(k * a)), unit)))(
                    pick(r2, [2, 4, 9]))],
    )


@fam("geometry", 2)
def shadow(rng):
    obj = pick(rng, ["tree", "flagpole", "lamp post", "church tower", "building", "statue"])
    ref, rh = pick(rng, [("person", None), ("1 m stick", F(1)), ("person", None)])
    while True:
        h = rh if rh else F(rng.randint(150, 195), 100)
        s = F(rng.randint(5, 40), 10) * (h if rh else 1)
        S = F(rng.randint(20, 400), 10)
        H = h / s * S
        poles = [F(k, 2) for k in range(2, 40) if (s / h * F(k, 2) * 100).denominator == 1]
        if (H * 100).denominator == 1 and max(h, 4) < H <= 80 and poles and s.denominator <= 10 and s != h:
            break
    who = pick(rng, ["a person", "I", "my friend"]) if ref == "person" else "a 1 m stick"
    tall = {"a person": "is", "I": "am", "my friend": "is"}.get(who, "is")
    casts = "cast" if who == "I" else "casts"
    f_ref = (f"<{who} {tall} {vnum(h)} m tall and {casts} {an(vnum(s))} {vnum(s)} m shadow|{who}, {vnum(h)} m tall, {casts} a shadow {vnum(s)} m long>"
             if ref == "person" else f"<a 1 m stick casts {an(vnum(s))} {vnum(s)} m shadow|the shadow of a 1 m stick is {vnum(s)} m long>")
    f_obj = f"<at the same time {an(obj)} {obj} casts {an(vnum(S))} {vnum(S)} m shadow|the {obj}'s shadow is {vnum(S)} m long at that moment|{an(obj)} {obj} nearby has a shadow of {vnum(S)} m>"
    qs = [(f"how tall is the {obj}", f"how tall the {obj} is"), (f"what is the height of the {obj}", f"the height of the {obj}"),
          (f"how high is the {obj}", f"how high the {obj} is")]

    def other(r2):
        ph = pick(r2, poles)
        L = s / h * ph
        return P(r2, f"<And how long is the shadow of {an(vnum(ph))} {vnum(ph)} m pole at the same moment?|At the same time, what shadow does {an(vnum(ph))} {vnum(ph)} m pole cast?|"
                     f"How long a shadow would {an(vnum(ph))} {vnum(ph)} m pole have then?>",
                 f"answer {vnum(s)} m / {vnum(h)} m * {vnum(ph)} m", f"{vnum(L)} m",
                 f"<Its shadow is {vnum(L)} m long.|{vnum(L)} m.>")

    return P(
        rng, lambda: pose(rng, [f_ref, f_obj], qs, shuffle=False),
        f"answer {vnum(h)} m / {vnum(s)} m * {vnum(S)} m", f"{vnum(H)} m",
        f"<The {obj} is {vnum(H)} m tall.|{vnum(H)} metres.|It's {vnum(H)} m high.|That makes it {vnum(H)} m tall.|So {vnum(H)} m.|"
        f"Its height is {vnum(H)} m.|It stands {vnum(H)} m high.|The height comes to {vnum(H)} m.|It is {vnum(H)} m tall.>",
        follow=[other],
        clarify=(pose(rng, [f_ref], [(f"how tall is {an(obj)} {obj} nearby", f"how tall {an(obj)} {obj} nearby is")]),
                 f"<How long is the {obj}'s shadow?|What length is the {obj}'s shadow?|And the {obj}'s shadow is how long?>",
                 f"<{vnum(S)} m.|It's {vnum(S)} m long.|{vnum(S)} metres.>"),
        keep=["shadow"],
    )


@fam("geometry", 2)
def slope(rng):
    form = rng.randrange(3)
    if form == 0:
        run = rng.randint(2, 80) * 25
        while True:
            rise = rng.randint(1, run // 5)
            g = F(rise * 100, run)
            if finite(g) and (g * 100).denominator == 1:
                break
        what = pick(rng, ["road", "path", "railway", "ski slope", "driveway"])

        def climb(r2):
            d = pick(r2, [k * 100 for k in range(2, 41) if k * 100 != run])
            if finite(F(rise * d, run)):
                return P(r2, f"<At that gradient, how much does it climb over {d} m?|And the climb over {d} m?|How high does it go in {d} m?>",
                         f"answer {rise} m / {run} m * {d} m", f"{vnum(F(rise * d, run))} m",
                         f"<It climbs {vnum(F(rise * d, run))} m.|{vnum(F(rise * d, run))} m up.>")
            return P(r2, "<What's the gradient as a fraction?|And as a fraction?|Can you give it as a fraction?>",
                     f"answer {rise} / {run}", vnum(F(rise, run)), f"<It's {vnum(F(rise, run))}.|{vnum(F(rise, run))}.>")

        return P(
            rng, lambda: pose(rng, [f"<{an(what)} {what} rises {rise} m over a horizontal distance of {run} m|{an(what)} {what} climbs {rise} m over {run} m|"
                                    f"over {run} m across, {an(what)} {what} goes up {rise} m>"],
                              [("what is its gradient in percent", "its gradient in percent"), ("what's the gradient as a percentage", "the gradient as a percentage"),
                               ("how steep is it, in percent", "how steep it is, in percent")]),
            f"answer {rise} m / {run} m * 100", vnum(g),
            f"<The gradient is {vnum(g)}%.|It's a slope of {vnum(g)}%.|{vnum(g)}%.|That's {an(vnum(g))} {vnum(g)}% gradient.|So {vnum(g)}%.|"
            f"It climbs at {vnum(g)}%.|The slope comes to {vnum(g)} percent.|It is {vnum(g)}% steep.>",
            follow=[climb],
        )
    if form == 1:
        k = pick(rng, [8, 10, 12, 15, 16, 20])
        rise = F(rng.randint(5, 120), 100)
        return P(
            rng, lambda: pose(rng, [f"<it needs a slope of 1 in {k}|it must slope 1:{k}|the rule for it is a slope of 1 in {k}>",
                                    f"<it has to climb {vnum(rise)} m|it must rise {vnum(rise)} m|the step it climbs is {vnum(rise)} m high>"],
                              [("how long must the ramp be", "how long the ramp must be"), ("how far along must it run", "how far along it must run"),
                               ("what length of ramp is needed", "what length of ramp is needed")],
                              lead="<I'm building|We need|The shop needs|There's going to be> a wheelchair ramp"),
            f"answer {vnum(rise)} m * {k}", f"{vnum(rise * k)} m",
            f"<It must run {vnum(rise * k)} m.|{vnum(rise * k)} metres.|The ramp is {vnum(rise * k)} m long.|That's {vnum(rise * k)} m.|"
            f"So {vnum(rise * k)} m of ramp.|It needs {vnum(rise * k)} m.|The run comes to {vnum(rise * k)} m.|It is {vnum(rise * k)} m along.>",
            follow=[lambda r2: (lambda k2: P(r2, f"<And at 1 in {k2}?|What if the slope were 1:{k2}?|How long at 1 in {k2} instead?>",
                                             f"answer {vnum(rise)} m * {k2}", f"{vnum(rise * k2)} m",
                                             f"<Then {vnum(rise * k2)} m.|{vnum(rise * k2)} metres.>"))(pick(r2, [x for x in (8, 10, 12, 15, 16, 20) if x != k]))],
        )
    p = pick(rng, [4, 5, 6, 8, 10, 12, 15])
    km = halves(rng, 0.5, 12)
    return P(
        rng, lambda: pose(rng, [f"<a hill has {an(p)} {p}% gradient|the road climbs at {p}%|a road has a steady {p}% gradient>",
                                f"<I ride {vnum(km)} km of it|the climb is {vnum(km)} km long|I walk {vnum(km)} km up it>"],
                          [("how many metres do I climb", "how many metres I climb"), ("how much height do I gain, in metres", "how much height I gain, in metres"),
                           ("how far up do I go, in metres", "how far up I go, in metres")], shuffle=False),
        f"answer {p}% * {vnum(km)} km in m", f"{vnum(F(p, 100) * km * 1000)} m",
        f"<You climb {vnum(F(p, 100) * km * 1000)} m.|{vnum(F(p, 100) * km * 1000)} metres up.|That's {vnum(F(p, 100) * km * 1000)} m of climbing.|"
        f"So {vnum(F(p, 100) * km * 1000)} m.|The height gain is {vnum(F(p, 100) * km * 1000)} m.|It comes to {vnum(F(p, 100) * km * 1000)} m.|"
        f"You end up {vnum(F(p, 100) * km * 1000)} m higher.|It is {vnum(F(p, 100) * km * 1000)} m of height.>",
        follow=[lambda r2: (lambda k2: P(r2, f"<And over {vnum(k2)} km?|What about {vnum(k2)} km of it?|How much for {vnum(k2)} km?>",
                                         f"answer {p}% * {vnum(k2)} km in m", f"{vnum(F(p, 100) * k2 * 1000)} m",
                                         f"<{vnum(F(p, 100) * k2 * 1000)} m.|That's {vnum(F(p, 100) * k2 * 1000)} m up.>"))(halves(r2, 0.5, 20)),
                lambda r2: (lambda H: P(r2, f"<How far would I have to go to climb {H} m?|And how much road gives {H} m of height?|"
                                            f"How many km of it to gain {H} m?>",
                                        f"answer {H} m / {p}% in km", f"{vnum(F(H * 100, p * 1000))} km",
                                        f"<{vnum(F(H * 100, p * 1000))} km.|That takes {vnum(F(H * 100, p * 1000))} km of road.>"))(
                    pick(r2, [k for k in (50, 100, 150, 200, 300, 400, 500) if finite(F(k * 100, p * 1000))]))],
    )


# ================================================================================================= more algebra

_CAFE = ["coffee", "muffin", "sandwich", "juice", "bagel", "salad", "soup", "cake", "tea", "croissant"]


@fam("algebra", 2)
def items_from_pairs(rng):
    """Three prices (or ages) from the sums of each pair."""
    if rng.random() < 0.6:
        names = rng.sample(_CAFE, 3)
        vals = [F(rng.randint(4, 36), 4) for _ in range(3)]
        show = money
        vs = [ident(x) for x in names]
        a_ = lambda x: f"{an(x)} {x}"
        pair = lambda i, j, v: (f"<{a_(names[i])} and {a_(names[j])} cost {show(v)}|{a_(names[i])} with {a_(names[j])} comes to {show(v)}|"
                                f"{a_(names[i])} plus {a_(names[j])} is {show(v)}>")
        qs = [("what does each item cost", "what each item costs"), ("what is the price of each", "the price of each"),
              (f"how much is one {names[0]}, one {names[1]} and one {names[2]}", f"how much one {names[0]}, one {names[1]} and one {names[2]} cost"),
              ("how much is each thing on its own", "how much each thing is on its own")]
        lead = "<I'm at a cafe|We're at a bakery|This is at a cafe near me|Here are some cafe prices>"
        tell = lambda xs: f"{an(names[0])} {names[0]} is {show(xs[0])}, {an(names[1])} {names[1]} is {show(xs[1])} and {an(names[2])} {names[2]} is {show(xs[2])}"
        ages = False
    else:
        names = people(rng, 3)
        vals = [F(rng.randint(4, 70)) for _ in range(3)]
        show = vnum
        vs = [ident(x) for x in names]
        pair = lambda i, j, v: (f"<{names[i]} and {names[j]} are {v} years old together|the ages of {names[i]} and {names[j]} add up to {v}|"
                                f"{names[i]} and {names[j]} have a combined age of {v}>")
        qs = [("how old is each of them", "how old each of them is"), ("what are their ages", "their ages"),
              (f"how old are {names[0]}, {names[1]} and {names[2]}", f"how old {names[0]}, {names[1]} and {names[2]} are")]
        lead = None
        tell = lambda xs: f"{names[0]} is {vnum(xs[0])}, {names[1]} is {vnum(xs[1])} and {names[2]} is {vnum(xs[2])}"
        ages = True
    s01, s12, s02 = vals[0] + vals[1], vals[1] + vals[2], vals[0] + vals[2]
    if rng.random() < 0.6:
        prog = (f"answer solve [{vs[0]} + {vs[1]} = {vnum(s01)}, {vs[1]} + {vs[2]} = {vnum(s12)}, {vs[0]} + {vs[2]} = {vnum(s02)}] "
                f"for [{vs[0]}, {vs[1]}, {vs[2]}]")
        exp = ", ".join(f"{v} = {vnum(x)}" for v, x in zip(vs, vals))
    else:
        prog = (f"let total = ({vnum(s01)} + {vnum(s12)} + {vnum(s02)}) / 2\n"
                f"answer ({vs[0]}: total - {vnum(s12)}, {vs[1]}: total - {vnum(s02)}, {vs[2]}: total - {vnum(s01)})")
        exp = "(" + ", ".join(f"{v}: {vnum(x)}" for v, x in zip(vs, vals)) + ")"
    facts = [pair(0, 1, s01), pair(1, 2, s12), pair(0, 2, s02)]

    def all_three(r2):
        tot = sum(vals)
        if ages:
            k = r2.randint(2, 10)
            return P(r2, f"<And what will their ages add up to in {k} years?|In {k} years, what's the total of their ages?|"
                         f"How old will the three be together in {k} years?>",
                     f"let ages = [{vnum(vals[0])}, {vnum(vals[1])}, {vnum(vals[2])}]\nanswer sum(ages) + length(ages) * {k}", vnum(tot + 3 * k),
                     f"<Together they'll be {vnum(tot + 3 * k)}.|{vnum(tot + 3 * k)} years in all.|Their ages will add up to {vnum(tot + 3 * k)}.>")
        return P(r2, "<And all three together?|What would one of each cost?|How much for one of each?|And the three together come to?>",
                 f"answer ({vnum(s01)} + {vnum(s12)} + {vnum(s02)}) / 2", vnum(tot),
                 f"<One of each costs {money(tot)}.|{money(tot)} for all three.|That's {money(tot)}.>")

    def gap(r2):
        hi, lo = max(range(3), key=lambda i: vals[i]), min(range(3), key=lambda i: vals[i])
        what = "older" if ages else "more"
        return P(r2, f"<How much {what} is {names[hi] if ages else 'the ' + names[hi]} than {names[lo] if ages else 'the ' + names[lo]}?|"
                     f"What's the gap between the {'oldest' if ages else 'dearest'} and the {'youngest' if ages else 'cheapest'}?|"
                     f"And the difference between the {'oldest' if ages else 'most expensive'} and the {'youngest' if ages else 'cheapest'}?>",
                 f"answer {vnum(vals[hi])} - {vnum(vals[lo])}", vnum(vals[hi] - vals[lo]),
                 f"<{show(vals[hi] - vals[lo])}.|The difference is {show(vals[hi] - vals[lo])}.|It's {show(vals[hi] - vals[lo])}.>")

    return P(
        rng, lambda: pose(rng, facts, qs, lead=lead), prog, exp,
        f"<{cap(tell(vals))}.|So {tell(vals)}.|That gives: {tell(vals)}.|It works out that {tell(vals)}.|Here {tell(vals)}.|"
        f"The answer: {tell(vals)}.|Solving the three sums, {tell(vals)}.|Each one: {tell(vals)}.|Then {tell(vals)}.>",
        follow=[all_three] + ([gap] if len(set(vals)) == 3 else []),
    )


_TIMES = {2: "twice", 3: "three times", 4: "four times"}


@fam("algebra", 2)
def twice_plus(rng):
    """One number is k more (or less) than m times another, and they add up to s."""
    m = pick(rng, [2, 2, 3, 4])
    more = rng.random() < 0.65
    while True:
        b = rng.randint(2, 60)
        k = rng.randint(2, 30)
        a = m * b + k if more else m * b - k
        if a > b:
            break
    s = a + b
    rel = "more" if more else "less"
    T = _TIMES[m]
    sign = "+" if more else "-"
    ctx = rng.randrange(3)
    if ctx == 0:
        va, vb = "a", "b"
        facts = [f"<one number is {k} {rel} than {T} another|the bigger of two numbers is {k} {rel} than {T} the smaller>",
                 f"<they add up to {s}|together they make {s}|their sum is {s}>"]
        qs = [("what are the two numbers", "what the two numbers are"), ("what are they", "what they are"),
              ("which numbers are they", "which numbers they are")]
        tell = lambda x, y: f"the numbers are {x} and {y}"
        unit = ""
    elif ctx == 1:
        va, vb = "longer", "shorter"
        what = pick(rng, ["rope", "ribbon", "plank", "length of pipe", "cable"])
        facts = [f"<{an(s)} {s} m {what} is cut into two pieces|I cut {an(s)} {s} m {what} in two>",
                 f"<the longer piece is {k} m {rel} than {T} the shorter|one piece is {k} m {rel} than {T} the other>"]
        qs = [("how long is each piece", "how long each piece is"), ("what are the two lengths", "what the two lengths are"),
              ("how long are the pieces", "how long the pieces are")]
        tell = lambda x, y: f"the pieces are {x} m and {y} m"
        unit = " m"
    else:
        p, q = people(rng, 2)
        va, vb = ident(p), ident(q)
        facts = [f"<{p}'s age is {k} {rel} than {T} {q}'s|{p} is {k} years {'older' if more else 'younger'} than {T} {q}'s age>",
                 f"<their ages add up to {s}|together they are {s} years old>"]
        qs = [("how old is each of them", "how old each of them is"), (f"how old are {p} and {q}", f"how old {p} and {q} are"),
              ("what are their ages", "their ages")]
        tell = lambda x, y: f"{p} is {x} and {q} is {y}"
        unit = ""
    if rng.random() < 0.6:
        prog = lambda tot: f"answer solve [{va} + {vb} = {tot}, {va} = {m} * {vb} {sign} {k}] for [{va}, {vb}]"
        exp = lambda x, y: f"{va} = {x}, {vb} = {y}"
    else:
        prog = lambda tot: f"let small = solution(solve {vb} + ({m} * {vb} {sign} {k}) = {tot} for {vb})\nanswer [{m} * small {sign} {k}, small]"
        exp = lambda x, y: f"[{x}, {y}]"

    def diff(r2):
        return P(r2, "<And how far apart are they?|What's the difference between them?|By how much do they differ?|And the gap between the two?>",
                 f"answer {a} - {b}", str(a - b),
                 f"<They differ by {a - b}{unit}.|The difference is {a - b}{unit}.|{a - b}{unit}.>")

    def other(r2):
        b2 = pick(r2, [j for j in range(2, 80) if j != b and (m * j + k if more else m * j - k) > j])
        a2 = m * b2 + k if more else m * b2 - k
        return P(r2, f"<And if the total were {a2 + b2}?|What if they added up to {a2 + b2} instead?|Same rule, but {a2 + b2} in all?|"
                     f"Now make the total {a2 + b2}.>",
                 prog(a2 + b2), exp(a2, b2), f"<Then {tell(a2, b2)}.|{cap(tell(a2, b2))}.|This time {tell(a2, b2)}.>",
                 follow=[diff_of(a2, b2, unit)])

    return P(
        rng, lambda: pose(rng, facts, qs, shuffle=ctx != 1), prog(s), exp(a, b),
        f"<{cap(tell(a, b))}.|So {tell(a, b)}.|That gives {a}{unit} and {b}{unit}.|It works out to {a}{unit} and {b}{unit}.|"
        f"The answer is {a}{unit} and {b}{unit}.|Here {tell(a, b)}.|Then {tell(a, b)}.|They are {a}{unit} and {b}{unit}.|"
        f"Solving it, {tell(a, b)}.>",
        follow=[diff, other],
    )


def diff_of(a, b, unit):
    def f(r2):
        return P(r2, "<And the difference now?|How far apart are those two?|What's the gap this time?>",
                 f"answer {a} - {b}", str(a - b), f"<{a - b}{unit}.|They differ by {a - b}{unit}.>")
    return f


@fam("algebra", 2)
def interest_unknown(rng):
    """Simple interest with the rate, the years or the amount unknown."""
    while True:
        P0 = rng.randint(5, 200) * 100
        rate = pick(rng, [F(1), F(3, 2), F(2), F(5, 2), F(3), F(7, 2), F(4), F(9, 2), F(5), F(6), F(7), F(8)])
        yrs = rng.randint(2, 10)
        I = P0 * rate * yrs / 100
        if (I * 100).denominator == 1:
            break
    form = rng.randrange(3)
    who = pick(rng, [("I", "my"), ("we", "our"), (people(rng, 1)[0], None)])
    subj, poss = who
    poss = poss or f"{subj}'s"
    put = "puts" if subj not in ("I", "we") else "put"
    rv = vnum(rate)
    f_p = f"<{subj} {put} {money(P0)} in a savings account|{subj} {'invests' if put == 'puts' else 'invest'} {money(P0)}|{money(P0)} goes into {poss} account>"
    f_r = f"<it pays {rv}% simple interest a year|the account pays {rv}% a year, simple interest|the rate is {rv}% a year, simple>"
    f_y = f"<it stays there {yrs} years|after {yrs} years|over {yrs} years>"
    f_i = f"<it earns {money(I)} in interest|the interest comes to {money(I)}|{money(I)} of interest is paid>"
    if form == 0:
        style = rng.random() < 0.6
        prog = f"answer solve {P0} * r / 100 * {yrs} = {vnum(I)} for r" if style else f"answer {vnum(I)} / ({P0} * {yrs}) * 100"
        exp = f"r = {rv}" if style else rv
        facts = [f_p, f"<it earns simple interest for {yrs} years|it is left {yrs} years at simple interest>", f_i]
        qs = [("what is the yearly interest rate", "the yearly interest rate"), ("what rate does it pay", "what rate it pays"),
              ("what percentage a year is that", "what percentage a year that is")]
        said = (f"<The rate is {rv}% a year.|That's {rv}% a year.|It pays {rv}% a year.|{rv}% a year, simple interest.|"
                f"So the rate is {rv}%.|The interest rate comes to {rv}% a year.|It is {an(rv)} {rv}% yearly rate.|"
                f"Working back, it's {rv}% per year.|The account pays {rv}% each year.>")
    elif form == 1:
        prog = f"answer solve {P0} * {rv}% * n = {vnum(I)} for n"
        exp = f"n = {yrs}"
        facts = [f_p, f_r, f"<{subj} {'want' if subj in ('I', 'we') else 'wants'} {money(I)} of interest|the goal is {money(I)} in interest>"]
        qs = [("how many years will that take", "how many years that will take"), ("how long must the money stay in", "how long the money must stay in"),
              ("after how many years is the interest there", "after how many years the interest is there")]
        said = (f"<{yrs} years.|It takes {yrs} years.|After {yrs} years.|That needs {yrs} years.|So {yrs} years.|"
                f"The money must stay {yrs} years.|It is {yrs} years.|Exactly {yrs} years at {rv}%.|Then {yrs} years.>")
    else:
        prog = f"answer solve amount * {rv}% * {yrs} = {vnum(I)} for amount"
        exp = f"amount = {P0}"
        facts = [f"<an account pays {rv}% simple interest a year|a savings account pays {rv}% a year, simple>",
                 f"<after {yrs} years the interest is {money(I)}|{yrs} years of interest come to {money(I)}>"]
        qs = [("how much was put in", "how much was put in"), ("how much money went in at the start", "how much money went in at the start"),
              ("what was the amount saved", "what the amount saved was")]
        said = (f"<{money(P0)} was put in.|The amount was {money(P0)}.|{money(P0)}.|It started with {money(P0)}.|So {money(P0)} went in.|"
                f"That takes {money(P0)} at the start.|The deposit was {money(P0)}.|It is {money(P0)}.|Then {money(P0)} was saved.>")

    def total(r2):
        return P(r2, "<And how much is in the account at the end?|So what's the total after that?|What does it grow to?|"
                     "And the balance at the end?>",
                 f"answer {P0} + {vnum(I)}", vnum(P0 + I),
                 f"<{money(P0 + I)} in all.|The balance is {money(P0 + I)}.|It grows to {money(P0 + I)}.>")

    def longer(r2):
        y2 = pick(r2, [k for k in range(2, 16) if k != yrs])
        i2 = P0 * rate * y2 / 100
        return P(r2, f"<And the interest after {y2} years?|How much interest in {y2} years at that rate?|What about over {y2} years?>",
                 f"answer {P0} * {rv}% * {y2}", vnum(i2),
                 f"<{money(i2)}.|After {y2} years it's {money(i2)}.|That earns {money(i2)}.>")

    return P(rng, lambda: pose(rng, facts, qs, shuffle=False), prog, exp, said, follow=[total, longer])


_SPLITS = [("a savings account", "savings", "bonds", "bonds"), ("a deposit account", "deposit", "a fund", "fund"),
           ("a bank account", "bank", "a bond fund", "bonds")]


@fam("algebra", 2)
def invest_split(rng):
    """Money split between two rates; the year's interest gives the parts."""
    w1, v1, w2, v2 = pick(rng, _SPLITS)
    r1, r2_ = sorted(rng.sample([2, 3, 4, 5, 6, 7, 8, 9], 2))
    x, y = rng.randint(1, 80) * 100, rng.randint(1, 80) * 100
    tot, inc = x + y, F(r1 * x + r2_ * y, 100)
    who = pick(rng, ["I", "we", people(rng, 1)[0]])
    split = "split" if who in ("I", "we") else "splits"
    facts = [f"<{who} {split} {money(tot)} between {w1} at {r1}% and {w2} at {r2_}%|{money(tot)} is put partly in {w1} paying {r1}% and the rest in {w2} paying {r2_}%>",
             f"<after one year the interest is {money(inc)}|together they earn {money(inc)} in a year|a year's interest comes to {money(inc)}>"]
    qs = [("how much went into each", "how much went into each"), (f"how much is in {w1} and how much in {w2}", f"how much is in {w1} and how much in {w2}"),
          ("how was the money split", "how the money was split")]
    prog = f"answer solve [{v1} + {v2} = {tot}, {r1}% * {v1} + {r2_}% * {v2} = {vnum(inc)}] for [{v1}, {v2}]"

    def each(r2):
        return P(r2, "<And how much interest did each part earn?|What did each one earn in the year?|How is the interest split between them?>",
                 f"answer ({v1}: {r1}% * {x}, {v2}: {r2_}% * {y})", f"({v1}: {vnum(F(r1 * x, 100))}, {v2}: {vnum(F(r2_ * y, 100))})",
                 f"<{cap(w1)} earned {money(F(r1 * x, 100))} and {w2} {money(F(r2_ * y, 100))}.|{money(F(r1 * x, 100))} and {money(F(r2_ * y, 100))}.>")

    def all_high(r2):
        return P(r2, f"<And if it had all gone in at {r2_}%?|What would the lot earn at {r2_}%?|How much if everything earned {r2_}%?>",
                 f"answer {r2_}% * {tot}", vnum(F(r2_ * tot, 100)),
                 f"<{money(F(r2_ * tot, 100))} a year.|It would earn {money(F(r2_ * tot, 100))}.>")

    return P(
        rng, lambda: pose(rng, facts, qs, shuffle=False), prog, f"{v1} = {x}, {v2} = {y}",
        f"<{money(x)} in {w1} and {money(y)} in {w2}.|So {money(x)} went into {w1} and {money(y)} into {w2}.|"
        f"The split is {money(x)} at {r1}% and {money(y)} at {r2_}%.|{money(x)} at {r1}%, {money(y)} at {r2_}%.|"
        f"It was {money(x)} and {money(y)}.|That gives {money(x)} in {w1}, {money(y)} in {w2}.|Then {money(x)} and {money(y)}.|"
        f"There is {money(x)} in {w1} and {money(y)} in {w2}.>",
        follow=[each, all_high],
    )


@fam("algebra", 2)
def exponent_find(rng):
    """An exponent from a power: 2^x = 64, or a colony that doubles until it reaches a count."""
    form = rng.randrange(3)
    if form == 0:
        b = pick(rng, [2, 2, 3, 4, 5, 6, 7, 10])
        x = rng.randint(2, {2: 16, 3: 9, 4: 7, 5: 6, 6: 5, 7: 5, 10: 6}[b])
        v = b ** x
        prog = pick(rng, [f"answer solve {b}^x = {v} for x", f"answer find x in 1..30 where {b}^x = {v}"])
        ask = lambda: pose(rng, [f"<{b}^x = {v}|{b} to the power x is {v}|{b} raised to the power x equals {v}>"],
                           [("what is x", "what x is"), ("which power is it", "which power it is"), ("what must x be", "what x must be")])
        said = f"<x = {x}.|So x is {x}.|It's {x}: {b}^{x} = {v}.|The power is {x}.|That's x = {x}.|Then x = {x}.|" \
               f"It takes {x} factors of {b}.|The answer is x = {x}.|Here x must be {x}.>"

        def nxt(r2):
            return P(r2, f"<And {b}^{x + 1}?|What's {b} to the power {x + 1}?|And one power higher?>",
                     f"answer {b}^({x} + 1)", str(b ** (x + 1)), f"<{b ** (x + 1)}.|That's {b ** (x + 1)}.|It is {b ** (x + 1)}.>")

        def other(r2):
            x2 = pick(r2, [k for k in range(2, 12) if k != x])
            return P(r2, f"<And {b}^x = {b ** x2}?|What if it were {b ** x2}?|Same base, {b ** x2} on the right?>",
                     f"answer solve {b}^x = {b ** x2} for x", f"x = {x2}", f"<Then x = {x2}.|x is {x2} there.|That one is {x2}.>".replace("<x is", "<Now x is"))
        return P(rng, ask, prog, f"x = {x}", said, follow=[nxt, other])
    if form == 1:
        f_ = pick(rng, [2, 2, 3])
        n0 = pick(rng, [1, 2, 3, 5, 10, 20, 25, 50, 100, 200, 500])
        x = rng.randint(2, {2: 12, 3: 7}[f_])
        v = n0 * f_ ** x
        what, per = pick(rng, [("bacteria", "hour"), ("cells", "day"), ("fruit flies", "week"), ("followers", "month"), ("algae cells", "day")])
        grow = f"<doubles|grows 2-fold|multiplies by 2>" if f_ == 2 else f"<triples|grows 3-fold|multiplies by 3>"
        prog = f"answer find n in 1..40 where {n0} * {f_}^n = {v}"
        ask = lambda: pose(rng, [f"<a colony starts with {n0} {what}|there are {n0} {what} at the start|it begins with {n0} {what}>",
                                 f"<the number {grow} every {per}|it {grow} each {per}>"],
                           [(f"after how many {per}s are there {v}", f"after how many {per}s there are {v}"),
                            (f"how many {per}s until there are {v}", f"how many {per}s it takes to reach {v}"),
                            (f"when does it reach {v}", f"when it reaches {v}")], shuffle=False)
        said = f"<After {x} {per}s.|It takes {x} {per}s.|{x} {per}s.|That's {x} {per}s.|So {x} {per}s.|It reaches {v} after {x} {per}s.|" \
               f"Then {x} {per}s.|There are {v} after {x} {per}s.|The answer is {x} {per}s.>"

        def later(r2):
            k = x + r2.randint(1, 3)
            return P(r2, f"<And after {k} {per}s?|How many after {k} {per}s?|What's the count at {k} {per}s?>",
                     f"answer {n0} * {f_}^{k}", str(n0 * f_ ** k),
                     f"<{n0 * f_ ** k}.|There'd be {n0 * f_ ** k}.|After {k} {per}s, {n0 * f_ ** k}.>")

        def past(r2):
            goal = v * r2.randint(3, 9) + r2.randint(1, 50)
            k = next(j for j in range(0, 60) if n0 * f_ ** j > goal)
            return P(r2, f"<When does it first pass {goal}?|After how many {per}s is it over {goal}?|How long until there are more than {goal}?>",
                     f"answer find n in 1..60 where {n0} * {f_}^n > {goal} lowest n", f"n = {k}",
                     f"<After {k} {per}s.|It passes {goal} after {k} {per}s.|{k} {per}s.>")
        return P(rng, ask, prog, f"n = {x}", said, follow=[later, past])
    n0 = pick(rng, [64, 128, 256, 512, 1024, 2048, 4096]) * pick(rng, [1, 1, 3, 5])
    x = rng.randint(2, 7)
    v = F(n0, 2 ** x)
    if v.denominator != 1:
        return exponent_find(rng)
    what = pick(rng, [("a sample", "g", "day", "sample"), ("a dose of medicine in the blood", "mg", "hour", "medicine in the blood")])
    prog = f"answer find n in 1..40 where {n0} / 2^n = {vnum(v)}"
    ask = lambda: pose(rng, [f"<{what[0]} starts at {n0} {what[1]}|there are {n0} {what[1]} of {what[3]} at first>",
                             f"<it halves every {what[2]}|each {what[2]} half of it is lost|it drops to half each {what[2]}>"],
                       [(f"after how many {what[2]}s is it down to {vnum(v)} {what[1]}", f"after how many {what[2]}s it is down to {vnum(v)} {what[1]}"),
                        (f"how many {what[2]}s until only {vnum(v)} {what[1]} is left", f"how many {what[2]}s until only {vnum(v)} {what[1]} is left")],
                       shuffle=False)
    return P(rng, ask, prog, f"n = {x}",
             f"<After {x} {what[2]}s.|It takes {x} {what[2]}s.|{x} {what[2]}s.|That's {x} {what[2]}s.|So {x} halvings, {x} {what[2]}s.|"
             f"It is {vnum(v)} {what[1]} after {x} {what[2]}s.|Then {x} {what[2]}s.|The answer is {x} {what[2]}s.>",
             follow=[lambda r2: P(r2, f"<And how much is left after {x + 1} {what[2]}s?|What about {x + 1} {what[2]}s?|And one {what[2]} later?>",
                                  f"answer {n0} / 2^({x} + 1)", vnum(F(n0, 2 ** (x + 1))),
                                  f"<{vnum(F(n0, 2 ** (x + 1)))} {what[1]}.|Then {vnum(F(n0, 2 ** (x + 1)))} {what[1]} is left.>")])


@fam("algebra", 2)
def inequality_whole(rng):
    """Whole numbers that satisfy an inequality: how many, or the largest."""
    form = rng.randrange(3)
    if form == 0:
        a, b = rng.randint(2, 12), rng.randint(1, 40)
        c = b + a * rng.randint(2, 15) + rng.randint(0, a)
        cnt = sum(1 for n in range(1, c + 1) if a * n + b < c)
        ns = [n for n in range(1, c + 1) if a * n + b < c]
        ask = lambda: pose(rng, [f"<{a}n + {b} is less than {c}|{a}n + {b} stays below {c}|{a}n + {b} must be under {c}>"],
                           [("how many positive whole numbers n work", "how many positive whole numbers n work"),
                            (f"for how many whole numbers n from 1 up is that true", f"for how many whole numbers n from 1 up that is true"),
                            ("how many counting numbers n satisfy it", "how many counting numbers n satisfy it")])
        prog = f"answer count n in 1..{c} where {a} * n + {b} < {c}"

        def which(r2):
            return P(r2, "<Which ones are they?|Can you list them?|And which numbers exactly?|List them for me.>",
                     f"answer [n for n in 1..{c} where {a} * n + {b} < {c}]", "[" + ", ".join(map(str, ns)) + "]",
                     f"<They are {and_list(ns)}.|{cap(and_list(ns))}.>")

        def bigger_c(r2):
            c2 = c + a * r2.randint(1, 6)
            k2 = sum(1 for n in range(1, c2 + 1) if a * n + b < c2)
            return P(r2, f"<And if it only had to be under {c2}?|What if the limit were {c2}?|And with {c2} instead of {c}?>",
                     f"answer count n in 1..{c2} where {a} * n + {b} < {c2}", str(k2),
                     f"<Then {k2} of them.|{k2} numbers.|That makes {k2}.>")
        return P(rng, ask, prog, str(cnt),
                 f"<{cnt} of them.|There are {cnt}.|{cnt} numbers work.|Exactly {cnt}.|So {cnt} whole numbers.|It is true for {cnt} of them.|"
                 f"That's {cnt} numbers, from 1 to {ns[-1]}.|The count is {cnt}.|Only {cnt} work.>",
                 follow=([which] if cnt <= 12 else []) + [bigger_c])
    if form == 1:
        a, b = rng.randint(2, 15), rng.randint(1, 50)
        c = rng.randint(b + 2 * a, b + 40 * a)
        top = (c + b) // a
        if top > c:
            return inequality_whole(rng)
        ask = lambda: pose(rng, [f"<{a}n - {b} is at most {c}|{a}n - {b} is no more than {c}|{a}n - {b} does not go over {c}>"],
                           [("what is the largest whole number n", "the largest whole number n"), ("how big can the whole number n be", "how big the whole number n can be"),
                            ("which is the biggest whole number n that works", "which is the biggest whole number n that works")])
        prog = f"answer find n in 1..{c} where {a} * n - {b} <= {c} highest n"

        def check(r2):
            return P(r2, f"<Check it: what is {a}n - {b} for that n?|And what does {a}n - {b} come to there?|What's the value at n = {top}?>",
                     f"let n = {top}\nanswer {a} * n - {b}", str(a * top - b),
                     f"<It comes to {a * top - b}.|{a * top - b}.|At n = {top} it is {a * top - b}.>")
        return P(rng, ask, prog, f"n = {top}",
                 f"<The largest is n = {top}.|n can be at most {top}.|So n = {top}.|It's {top}.|Up to {top}.|The biggest that works is {top}.|"
                 f"That's n = {top}.|Then n = {top} is the limit.|The answer is {top}.>".replace("<n can", "<So n can").replace("|n can", "|So n can"),
                 follow=[check])
    cap_ = rng.randint(30, 120) * 10
    w = rng.randint(55, 110)
    bw = pick(rng, [15, 20, 25, 30, 35, 40, 45, 50])
    top = (cap_ - w) // bw
    who = pick(rng, ["a mover", "the porter", "I", "my friend"])
    weighs = "weigh" if who == "I" else "weighs"
    ask = lambda: pose(rng, [f"<a lift can carry at most {cap_} kg|the lift's limit is {cap_} kg>", f"{who} {weighs} {w} kg",
                             f"<each box weighs {bw} kg|the boxes are {bw} kg each>"],
                       [(f"how many boxes can go up with {who if who != 'I' else 'me'} in one trip", f"how many boxes can go up with {who if who != 'I' else 'me'} in one trip"),
                        ("what is the most boxes per trip", "the most boxes per trip"), ("how many boxes fit the limit", "how many boxes fit the limit")])
    prog = f"answer find boxes in 0..{cap_} where {w} + {bw} * boxes <= {cap_} highest boxes"
    return P(rng, ask, prog, f"boxes = {top}",
             f"<{top} boxes.|At most {top} boxes.|It can take {top}.|So {top} boxes a trip.|The limit allows {top} boxes.|That's {top}.|"
             f"Only {top} fit the limit.|There is room for {top} boxes.|The answer is {top}.>",
             follow=[lambda r2: P(r2, f"<And how much spare weight is left then?|How far under the limit is that?|What's left of the {cap_} kg?>",
                                  f"answer {cap_} - {w} - {bw} * {top}", str(cap_ - w - bw * top),
                                  f"<{cap_ - w - bw * top} kg spare.|It is {cap_ - w - bw * top} kg under.>")])


_SEQ = [
    # what is counted, the first one, the step, what one term is, the unit said
    ("row", "row 1 of a theatre has {a} seats, and each row has {d} more than the row in front",
     "which row has {v} seats", "which row has {v} seats", "seats", "Row {n} has {v} seats", "rows"),
    ("week", "in week 1 I save ${a}, and each week I save ${d} more than the week before",
     "in which week do I save ${v}", "in which week I save ${v}", "dollars", "In week {n} you save ${v}", "weeks"),
    ("day", "on day 1 I read {a} pages, and each day I read {d} more pages than the day before",
     "on which day do I read {v} pages", "on which day I read {v} pages", "pages", "On day {n} you read {v} pages", "days"),
    ("week", "in week 1 of training I run {a} km, and every week I add {d} km",
     "in which week do I run {v} km", "in which week I run {v} km", "km", "In week {n} you run {v} km", "weeks"),
]


@fam("algebra", 2)
def sequence_term(rng):
    """Which term of an arithmetic sequence is a given value."""
    what, fact, q, iq, unit, tell, plural_ = pick(rng, _SEQ)
    a, d = rng.randint(8 if what == "row" else 2, 30), rng.randint(1, 6)
    n = rng.randint(4, 40)
    v = a + (n - 1) * d
    if what == "day" or unit == "km":
        a, d, n = rng.randint(2, 12), rng.randint(1, 3), rng.randint(3, 15)
        v = a + (n - 1) * d
    prog = pick(rng, [f"answer solve {a} + (n - 1) * {d} = {v} for n", f"answer find n in 1..200 where {a} + (n - 1) * {d} = {v}"])
    word = what.capitalize()
    said = tell.format(n=n, v=v)

    def total(r2):
        tot = n * (2 * a + (n - 1) * d) // 2
        return P(r2, f"<And how many {unit} is that over {plural_} 1 to {n} together?|What's the total for {plural_} 1 to {n}?|"
                     f"Added up from {what} 1 to {what} {n}, how many {unit}?>",
                 f"answer sum([{a} + (i - 1) * {d} for i in 1..{n}])", str(tot),
                 f"<{tot} {unit} in all.|Altogether {tot} {unit}.|The total is {tot} {unit}.>".replace("dollars in all", "dollars in all"))

    def kth(r2):
        k = pick(r2, [j for j in range(2, 50) if j != n])
        val = a + (k - 1) * d
        return P(r2, f"<And {what} {k}?|How many {unit} in {what} {k}?|What about {what} {k}?|And the value for {what} {k}?>",
                 f"answer {a} + ({k} - 1) * {d}", str(val),
                 f"<{word} {k}: {val} {unit}.|{val} {unit}.|In {what} {k}, {val} {unit}.>",
                 follow=[total])

    return P(rng, lambda: pose(rng, [fact.format(a=a, d=d)], [(q.format(v=v), iq.format(v=v))]), prog, f"n = {n}",
             f"<{said}.|{word} {n}.|It's {what} {n}.|That's {what} {n}.|So {what} {n}.|The answer is {what} {n}.|"
             f"It happens in {what} {n}.|Then {what} {n}: {v} {unit}.|There it is: {what} {n}.>",
             follow=[kth, total])


_MIXES = [
    # what, the part counted, unit, low name, high name, the amount word
    ("juice", "fruit", "L", "weak", "strong", "litres"),
    ("alloy", "gold", "kg", "low", "high", "kg"),
    ("salt solution", "salt", "L", "weak", "strong", "litres"),
    ("coffee", None, "kg", "cheaper", "pricier", "kg"),
]


@fam("algebra", 2)
def mix_to_target(rng):
    """Two strengths (or prices) mixed to a total at a target strength: how much of each."""
    what, part, unit, lo, hi, uw = pick(rng, _MIXES)
    while True:
        if part:
            p1, p2 = sorted(rng.sample(range(5, 100, 5), 2))
            if p2 - p1 < 10:
                continue
            t = rng.randrange(p1 + 5, p2, 5)
        else:
            p1, p2 = sorted(rng.sample(range(6, 30), 2))
            if p2 - p1 < 2:
                continue
            t = rng.randint(p1 + 1, p2 - 1)
        T = rng.randint(2, 60) * 5
        x = F(T * (p2 - t), p2 - p1)
        if (x * 10).denominator == 1 and 0 < x < T:
            break
    y = T - x
    if part:
        facts = [f"<I mix {an(p1)} {p1}% {what} with {an(p2)} {p2}% {what}|one {what} is {p1}% {part} and another is {p2}% {part}>",
                 f"<I want {T} {uw} that is {t}% {part}|the mix should be {T} {uw} at {t}% {part}>"]
        prog = f"answer solve [{lo} + {hi} = {T}, {p1}% * {lo} + {p2}% * {hi} = {t}% * {T}] for [{lo}, {hi}]"
        names = (f"the {p1}% {what}", f"the {p2}% {what}")
    else:
        facts = [f"<one coffee costs ${p1} a kg and another ${p2} a kg|I blend beans at ${p1} per kg with beans at ${p2} per kg>",
                 f"<I want {T} kg of blend worth ${t} a kg|the blend should be {T} kg at ${t} per kg>"]
        prog = f"answer solve [{lo} + {hi} = {T}, {p1} * {lo} + {p2} * {hi} = {t} * {T}] for [{lo}, {hi}]"
        names = (f"the ${p1} beans", f"the ${p2} beans")
    qs = [("how much of each do I need", "how much of each I need"), ("how much of each goes in", "how much of each goes in"),
          (f"how many {uw} of each should I use", f"how many {uw} of each I should use")]

    def amount(r2):
        if part:
            return P(r2, f"<And how much {part} is in the mix?|How many {uw} of that is {part}?|What's the amount of pure {part}?>",
                     f"answer {t}% * {T}", vnum(F(t * T, 100)),
                     f"<{vnum(F(t * T, 100))} {uw} of {part}.|It holds {vnum(F(t * T, 100))} {uw}.>")
        return P(r2, "<And what is the whole blend worth?|What does the blend cost in all?|And the total value?>",
                 f"answer {t} * {T}", str(t * T), f"<${t * T}.|The blend is worth ${t * T}.>")

    def ratio(r2):
        return P(r2, f"<So how much more of {names[0]} than {names[1]}?|What's the difference between the two amounts?|By how much do the amounts differ?>",
                 f"answer {vnum(x)} - {vnum(y)}", vnum(x - y),
                 f"<{vnum(x - y)} {uw}.|The difference is {vnum(x - y)} {uw}.|It's {vnum(x - y)} {uw}.>")

    return P(
        rng, lambda: pose(rng, facts, qs, shuffle=False), prog, f"{lo} = {vnum(x)}, {hi} = {vnum(y)}",
        f"<{vnum(x)} {uw} of {names[0]} and {vnum(y)} {uw} of {names[1]}.|Use {vnum(x)} {uw} of {names[0]} and {vnum(y)} of {names[1]}.|"
        f"So {vnum(x)} {uw} and {vnum(y)} {uw}.|That's {vnum(x)} {uw} of {names[0]}, {vnum(y)} of {names[1]}.|"
        f"It takes {vnum(x)} {uw} and {vnum(y)} {uw}.|The mix is {vnum(x)} {uw} with {vnum(y)} {uw}.|Then {vnum(x)} and {vnum(y)} {uw}.|"
        f"You need {vnum(x)} {uw} of one and {vnum(y)} of the other.|The answer is {vnum(x)} {uw} and {vnum(y)} {uw}.|"
        f"Mix {vnum(x)} {uw} of {names[0]} with {vnum(y)} {uw} of {names[1]}.|Of the {T} {uw}, {vnum(x)} are {names[0]}.>",
        follow=[amount] + ([ratio] if x != y else []),
    )


# ================================================================================================= more geometry

@fam("geometry", 2)
def trapezium(rng):
    """The area of a trapezium, or of a parallelogram."""
    thing = pick(rng, ["garden bed", "field", "plot of land", "window", "table top", "roof panel", "patio"])
    unit = "cm" if thing in ("window", "table top") else "m"
    if rng.random() < 0.65:
        a, b = sorted(rng.sample(range(2, 40 if unit == "cm" else 30), 2))
        if unit == "cm":
            a, b = a * 5, b * 5
        h = rng.randint(2, 30) * (5 if unit == "cm" else 1)
        area = F(a + b, 2) * h
        prog = pick(rng, [f"answer ({a} {unit} + {b} {unit}) / 2 * {h} {unit}",
                          f"let sides = {a} {unit} + {b} {unit}\nanswer sides / 2 * {h} {unit}"])
        facts = [f"<its parallel sides are {a} {unit} and {b} {unit}|the two parallel sides measure {a} {unit} and {b} {unit}>",
                 f"<they are {h} {unit} apart|the distance between them is {h} {unit}|it is {h} {unit} high>"]
        lead = f"<I have|There's|We have|The plan shows> {an(thing)} {thing} shaped like a trapezium"
        shape = "trapezium"
    else:
        a = rng.randint(3, 40) * (5 if unit == "cm" else 1)
        h = rng.randint(2, 30) * (5 if unit == "cm" else 1)
        area = F(a * h)
        b = None
        prog = f"answer {a} {unit} * {h} {unit}"
        facts = [f"<its base is {a} {unit}|one side is {a} {unit} long>",
                 f"<its height is {h} {unit}|the height to that side is {h} {unit}|it is {h} {unit} high, measured square to that side>"]
        lead = f"<I have|There's|We have|The plan shows> {an(thing)} {thing} shaped like a parallelogram"
        shape = "parallelogram"
    qs = [("what is its area", "its area"), (f"how many square {UNIT_WORD[unit][1]} is it", f"how many square {UNIT_WORD[unit][1]} it is"),
          ("how big is it", "how big it is"), ("what area does it cover", "what area it covers")]

    def cost(r2):
        if unit == "cm":
            return P(r2, "<And in square metres?|What's that in m²?|How many square metres is that?>",
                     f"answer ({a} {unit} + {b} {unit}) / 2 * {h} {unit} in m^2" if b else f"answer {a} {unit} * {h} {unit} in m^2",
                     f"{vnum(area / 10000)} m^2", f"<{vnum(area / 10000)} m².|That's {vnum(area / 10000)} square metres.>")
        price = r2.randint(3, 40)
        return P(r2, f"<And turf at ${price} a square metre?|What would it cost to cover at ${price} per m²?|At ${price} per square metre, how much?>",
                 f"answer {vnum(area)} m^2 * {price} USD/m^2", f"{vnum(area * price)} USD",
                 f"<{money(area * price)}.|It would cost {money(area * price)}.|That comes to {money(area * price)}.>")

    def other(r2):
        h2 = pick(r2, [k for k in range(2, 40) if k != h])
        a2 = (F(a + b, 2) if b else a) * h2
        return P(r2, f"<And if it were {h2} {unit} high?|What if the height were {h2} {unit}?|Same sides, {h2} {unit} apart?>",
                 f"answer ({a} {unit} + {b} {unit}) / 2 * {h2} {unit}" if b else f"answer {a} {unit} * {h2} {unit}",
                 m2(a2, unit), f"<Then {sq(a2, unit)}.|{sq(a2, unit)}.|It would be {sq(a2, unit)}.>")

    return P(
        rng, lambda: pose(rng, facts, qs, lead=lead), prog, m2(area, unit),
        f"<The area is {sq(area, unit)}.|It's {sq(area, unit)}.|{sq(area, unit)}.|That comes to {sq(area, unit)}.|So {sq(area, unit)}.|"
        f"It covers {sq(area, unit)}.|The {thing} is {sq(area, unit)}.|There are {sq(area, unit)} in it.|Its area is {vnum(area)} {unit}².>",
        follow=[cost, other], keep=[shape],
    )


@fam("geometry", 2)
def l_shaped_room(rng):
    """The floor area of an L-shaped room: a rectangle with a corner cut out, or two rectangles."""
    room = pick(rng, ["living room", "kitchen", "office", "studio", "bedroom", "classroom", "hall", "shop"])
    L, W = rng.randint(5, 16), rng.randint(4, 12)
    c1, c2 = rng.randint(1, L - 2), rng.randint(1, W - 2)
    form = rng.random() < 0.6
    if form:
        area = L * W - c1 * c2
        prog = pick(rng, [f"answer {L} m * {W} m - {c1} m * {c2} m",
                          f"let whole = {L} m * {W} m\nlet cut = {c1} m * {c2} m\nanswer whole - cut"])
        facts = [f"<it would be {an(L)} {L} m by {W} m rectangle|its outline is {L} m by {W} m|the full rectangle is {L} m by {W} m>",
                 f"<{an(c1)} {c1} m by {c2} m corner is missing from it|{an(c1)} {c1} m by {c2} m corner is cut out of it|{an(c1)} {c1} m by {c2} m corner of it belongs to the next room>"]
    else:
        area = L * W + c1 * c2
        prog = pick(rng, [f"answer {L} m * {W} m + {c1} m * {c2} m",
                          f"let main = {L} m * {W} m\nlet side = {c1} m * {c2} m\nanswer main + side"])
        facts = [f"<one part is {L} m by {W} m|the main part measures {L} m by {W} m>",
                 f"<the other part is {c1} m by {c2} m|an extra {c1} m by {c2} m part sticks out|{an(c1)} {c1} m by {c2} m part joins it>"]
    lead = f"<Our|My|The> {room} is L-shaped"
    qs = [("what is its area", "its area"), ("how many square metres is it", "how many square metres it is"),
          ("how big is it", "how big it is"), ("what area does it cover in all", "the area it covers in all")]

    def carpet(r2):
        price = r2.randint(10, 60)
        return P(r2, f"<And carpet at ${price} a square metre?|What would flooring cost at ${price} per m²?|How much at ${price} a square metre?>",
                 f"answer {area} m^2 * {price} USD/m^2", f"{area * price} USD",
                 f"<{money(area * price)}.|That comes to {money(area * price)}.|It would cost {money(area * price)}.>")

    def edge(r2):
        per = 2 * (L + W)

        def strips(r3):
            k = pick(r3, [2, 3, 4])
            return P(r3, f"<Skirting comes in {k} m lengths. How many?|How many {k} m boards is that?|In {k} m lengths, how many do I buy?>",
                     f"answer ceiling({per} / {k})", str(-(-per // k)),
                     f"<{-(-per // k)} lengths.|You'd buy {-(-per // k)}.>")
        return P(r2, "<How long is the edge all the way round?|And the perimeter of the L?|What length of skirting goes round it?>",
                 f"answer 2 * ({L} m + {W} m)", f"{per} m",
                 f"<{per} m, the same as the full rectangle.|The edge is {per} m all round.|{per} metres.>",
                 follow=[strips])

    return P(
        rng, lambda: pose(rng, facts, qs, lead=lead, shuffle=False), prog, f"{area} m^2",
        f"<It's {sq(area)}.|The floor is {sq(area)}.|{sq(area)}.|That comes to {sq(area)}.|So {sq(area)} in all.|"
        f"The {room} covers {sq(area)}.|Its area is {area} m².|There are {sq(area)} of floor.|Altogether it is {sq(area)}.>",
        follow=[carpet] + ([edge] if form else []),
    )


@fam("geometry", 2)
def ring_path(rng):
    """The area of a ring: a path round a pond, mulch round a tree."""
    thing, ring = pick(rng, [("pond", "gravel path"), ("round lawn", "paved path"), ("fountain", "stone path"),
                             ("round pool", "paved edge"), ("round flower bed", "grass border")])
    r = halves(rng, 1, 8)
    w = pick(rng, [F(1, 2), F(1), F(3, 2), F(2), F(3, 4), F(5, 4)])
    n = pick(rng, [1, 2])
    places = "1 decimal place" if n == 1 else "2 decimal places"
    q = (r + w) ** 2 - r ** 2
    e = est(q, n, 1)
    prog = pick(rng, [f"answer estimate pi * ({vnum(r)} + {vnum(w)})^2 - pi * {vnum(r)}^2 to {n} digits",
                      f"answer estimate pi * (({vnum(r)} + {vnum(w)})^2 - {vnum(r)}^2) to {n} digits"])
    facts = [f"<the {thing} has a radius of {vnum(r)} m|the {thing} is a circle of radius {vnum(r)} m|it is {vnum(r)} m from the centre of the {thing} to its edge>",
             f"<{an(ring)} {ring} {vnum(w)} m wide goes all round it|there's {an(vnum(w))} {vnum(w)} m wide {ring} around it|it has {an(ring)} {ring} of width {vnum(w)} m round it>"]
    qs = [(f"what is the area of the {ring}, to {places}", f"the area of the {ring}, to {places}"),
          (f"how many square metres does the {ring} cover, to {places}", f"how many square metres the {ring} covers, to {places}"),
          (f"how big is the {ring} in area, to {places}", f"how big the {ring} is in area, to {places}")]

    def cost(r2):
        price = r2.randint(5, 40)
        e2 = est(q * price, 2, 1)
        return P(r2, f"<At ${price} a square metre, what does it cost, to 2 decimal places?|And the cost at ${price} per m², to 2 decimal places?|"
                     f"How much at ${price} a square metre? To 2 decimal places, please.>",
                 f"answer estimate pi * (({vnum(r)} + {vnum(w)})^2 - {vnum(r)}^2) * {price} to 2 digits", e2,
                 f"<About ${est_num(e2)}.|Roughly ${est_num(e2)}.|It comes to about ${est_num(e2)}.>")

    def outer(r2):
        e3 = est(2 * (r + w), n, 1)
        return P(r2, f"<And how long is the outer edge, to {places}?|How far is it round the outside, to {places}?|What's the outer circumference, to {places}?>",
                 f"answer estimate 2 * pi * ({vnum(r)} + {vnum(w)}) to {n} digits", e3,
                 f"<About {est_num(e3)} m.|The outer edge is about {est_num(e3)} m.>")

    return P(
        rng, lambda: pose(rng, facts, qs, shuffle=False), prog, e,
        f"<About {est_num(e)} m².|The {ring} covers about {est_num(e)} square metres.|Roughly {est_num(e)} m².|It's about {est_num(e)} square metres.|"
        f"That comes to about {est_num(e)} m².|So about {est_num(e)} m² of {ring}.|It is just over {est_num(e)} m².|"
        f"The ring is about {est_num(e)} square metres.|There are about {est_num(e)} m² in it.|A little more than {est_num(e)} m².|"
        f"The answer is about {est_num(e)} square metres.|It needs about {est_num(e)} m² of {ring}.>",
        follow=[cost, outer],
    )


@fam("geometry", 2)
def sphere_cone(rng):
    """The volume of a ball or a cone, as an estimate."""
    n = pick(rng, [1, 2])
    places = "1 decimal place" if n == 1 else "2 decimal places"
    if rng.random() < 0.5:
        thing, lo, hi = pick(rng, [("ball", 3, 15), ("globe", 10, 25), ("ball of dough", 3, 10), ("snow globe", 4, 8),
                                   ("water balloon", 3, 8), ("melon", 6, 12)])
        r = F(rng.randint(lo, hi))
        by_d = rng.random() < 0.4
        size = f"<it is {vnum(2 * r)} cm across|its diameter is {vnum(2 * r)} cm>" if by_d else f"<its radius is {vnum(r)} cm|it has a radius of {vnum(r)} cm>"
        rx = f"({vnum(2 * r)} / 2)" if by_d else vnum(r)
        q = F(4, 3) * r ** 3
        prog = pick(rng, [f"answer estimate 4 / 3 * pi * {rx}^3 to {n} digits", f"answer estimate 4 * pi * {rx}^3 / 3 to {n} digits"])
        lead = f"<I have|There's|We have> {an(thing)} {thing}"
        shape = "sphere"

        def area(r2):
            e2 = est(4 * r * r, n, 1)
            return P(r2, f"<And its surface area, to {places}?|How much surface does it have, to {places}?|What's the area of its skin, to {places}?>",
                     f"answer estimate 4 * pi * {rx}^2 to {n} digits", e2, f"<About {est_num(e2)} cm².|Roughly {est_num(e2)} square centimetres.>")
        extra = area
    else:
        thing, rlo, rhi, hlo, hhi = pick(rng, [("ice cream cone", 2, 4, 8, 14), ("funnel", 4, 10, 6, 15), ("paper cone cup", 3, 5, 7, 12),
                                               ("party hat", 6, 10, 15, 25), ("traffic cone", 10, 20, 30, 75)])
        r = F(rng.randint(rlo, rhi))
        h = rng.randint(hlo, hhi)
        size = f"<its radius is {vnum(r)} cm and it is {h} cm tall|it has {an(vnum(r))} {vnum(r)} cm radius and a height of {h} cm>"
        rx = vnum(r)
        q = r * r * h / 3
        prog = pick(rng, [f"answer estimate pi * {rx}^2 * {h} / 3 to {n} digits", f"answer estimate 1 / 3 * pi * {rx}^2 * {h} to {n} digits"])
        lead = f"<I have|There's|We have> {an(thing)} {thing} shaped like a cone"
        shape = "cone"

        def taller(r2):
            h2 = pick(r2, [k for k in range(max(5, h - 10), h + 11) if k != h])
            e3 = est(r * r * h2 / 3, n, 1)
            return P(r2, f"<And if it were {h2} cm tall?|What if the height were {h2} cm?|Same radius, {h2} cm high?>",
                     f"answer estimate pi * {rx}^2 * {h2} / 3 to {n} digits", e3, f"<About {est_num(e3)} cm³.|Then roughly {est_num(e3)} cm³.>")
        extra = taller
    e = est(q, n, 1)
    qs = [(f"what is its volume in cm³, to {places}", f"its volume in cm³, to {places}"),
          (f"how many cubic centimetres does it hold, to {places}", f"how many cubic centimetres it holds, to {places}"),
          (f"what's its volume to {places}", f"its volume to {places}")]

    def litres(r2):
        e2 = est(q / 1000, 3, 1)
        return P(r2, "<And in litres, at 1000 cm³ a litre, to 3 decimal places?|What's that in litres (1000 cm³ each), to 3 decimal places?|"
                     "How many litres is that, with 1000 cm³ to the litre? 3 decimal places.>",
                 prog.rsplit(" to ", 1)[0] + f" / 1000 to 3 digits", e2,
                 f"<About {est_num(e2)} litres.|Roughly {est_num(e2)} L.>")

    return P(
        rng, lambda: pose(rng, [size], qs, lead=lead), prog, e,
        f"<About {est_num(e)} cm³.|Its volume is about {est_num(e)} cubic centimetres.|Roughly {est_num(e)} cm³.|It holds about {est_num(e)} cm³.|"
        f"That's about {est_num(e)} cm³.|So about {est_num(e)} cubic centimetres.|It comes to just over {est_num(e)} cm³.|"
        f"The {thing} is about {est_num(e)} cm³.|There is room for about {est_num(e)} cm³.>",
        follow=[litres, extra], keep=[shape] if shape == "cone" else [],
    )


@fam("geometry", 2)
def box_wrapping(rng):
    """The surface of a box: paper to wrap it, its volume and its longest diagonal."""
    thing = pick(rng, ["gift box", "shoe box", "cereal box", "parcel", "jewellery box", "moving box"])
    l, w, h = sorted((rng.randint(5, 60) for _ in range(3)), reverse=True)
    sa = 2 * (l * w + l * h + w * h)
    prog = pick(rng, [f"answer 2 * ({l} cm * {w} cm + {l} cm * {h} cm + {w} cm * {h} cm)",
                      f"let top = {l} cm * {w} cm\nlet front = {l} cm * {h} cm\nlet side = {w} cm * {h} cm\nanswer 2 * (top + front + side)"])
    size = f"<{l} cm long, {w} cm wide and {h} cm high|{l} cm by {w} cm by {h} cm>"
    qs = [("how much paper covers it exactly, with no overlap", "how much paper covers it exactly, with no overlap"),
          ("what is its surface area", "its surface area"), ("how many square centimetres of paper does it take, without overlap", "how many square centimetres of paper it takes, without overlap")]

    def volume(r2):
        return P(r2, "<And its volume?|How much does it hold?|What's the volume inside?|And how many cm³ is it?>",
                 f"answer {l} cm * {w} cm * {h} cm", f"{l * w * h} cm^3",
                 f"<{l * w * h} cm³.|It holds {l * w * h} cubic centimetres.|The volume is {l * w * h} cm³.>")

    def diag(r2):
        q = l * l + w * w + h * h
        r = square_root(q)
        if r is not None:
            return P(r2, "<How long a stick fits inside, corner to corner?|And the longest straight line inside it?|What's the diagonal through the box?>",
                     f"answer sqrt({l}^2 + {w}^2 + {h}^2)", vnum(r), f"<{vnum(r)} cm.|{an(vnum(r)).capitalize()} {vnum(r)} cm stick just fits.>")
        e = est(q, 1, root=True)
        return P(r2, "<How long a stick fits inside, corner to corner, to 1 decimal place?|And the longest diagonal through it, to 1 decimal place?|"
                     "What's the space diagonal, to 1 decimal place?>",
                 f"answer estimate sqrt({l}^2 + {w}^2 + {h}^2) to 1 digits", e,
                 f"<About {est_num(e)} cm.|Roughly {est_num(e)} cm corner to corner.>")

    def overlap(r2):
        p = pick(r2, [10, 15, 20, 25])
        return P(r2, f"<And with {p}% extra for overlap?|What if I add {p}% for folding over?|Plus {p}% for overlaps?>",
                 f"answer 2 * ({l} cm * {w} cm + {l} cm * {h} cm + {w} cm * {h} cm) * (1 + {p}%)", f"{vnum(sa * F(100 + p, 100))} cm^2",
                 f"<{vnum(sa * F(100 + p, 100))} cm².|Then {vnum(sa * F(100 + p, 100))} square centimetres.>")

    return P(
        rng, lambda: pose(rng, [f"<the {thing} is {size}|it measures {size}>"], qs, lead=f"<I'm wrapping|I want to wrap|We have> {an(thing)} {thing}"),
        prog, f"{sa} cm^2",
        f"<{sa} cm².|It takes {sa} square centimetres.|The surface is {sa} cm².|That's {sa} cm² of paper.|So {sa} square centimetres.|"
        f"You need {sa} cm².|The six faces add up to {sa} cm².|It comes to {sa} cm² without overlap.|There are {sa} cm² to cover.>",
        follow=[volume, diag, overlap],
    )


@fam("geometry", 2)
def cube_from_volume(rng):
    """The edge of a cube from its volume."""
    thing, unit = pick(rng, [("cube-shaped box", "cm"), ("ice cube", "cm"), ("cube-shaped planter", "cm"), ("cube-shaped tank", "m"),
                             ("block of wood", "cm"), ("cube of cheese", "cm")])
    s = rng.randint(2, 40) if unit == "cm" else rng.randint(1, 4)
    if thing in ("ice cube", "cube of cheese"):
        s = rng.randint(2, 8)
    V = s ** 3
    prog = pick(rng, [f"answer {V}^(1 / 3)", f"answer find side in 1..{V} where side^3 = {V}"])
    exp = str(s) if "find" not in prog else f"side = {s}"
    vtxt = f"<{V} {unit}³|{V} cubic {UNIT_WORD[unit][1]}>"
    qs = [("how long is each edge", "how long each edge is"), ("what is its side length", "its side length"),
          ("how long are its sides", "how long its sides are"), ("how wide is it", "how wide it is")]

    def surface(r2):
        return P(r2, "<And its surface area?|How much surface do its six faces have?|What area do all the faces cover?>",
                 f"answer 6 * {s}^2", str(6 * s * s), f"<{6 * s * s} {unit}².|The faces cover {6 * s * s} square {UNIT_WORD[unit][1]}.>")

    def double(r2):
        e = est(2 * V, 2, cube=True)
        return P(r2, "<And the edge of a cube with twice the volume, to 2 decimal places?|What edge gives double the volume, to 2 decimal places?|"
                     "If the volume doubled, how long is the edge? To 2 decimal places.>",
                 f"answer estimate (2 * {V})^(1 / 3) to 2 digits", e, f"<About {est_num(e)} {unit}.|Roughly {est_num(e)} {unit}.>")

    return P(
        rng, lambda: pose(rng, [f"<its volume is {vtxt}|it holds {vtxt}|it has a volume of {vtxt}>"], qs,
                          lead=f"<I have|There's|We have|I'm making> {an(thing)} {thing}"),
        prog, exp,
        f"<Each edge is {s} {unit}.|{s} {unit}.|The side is {s} {unit} long.|It's {s} {unit} on each side.|So {s} {unit}.|"
        f"That gives {s} {unit}, since {s} cubed is {V}.|The edges are {s} {unit}.|It is {s} {unit} wide.|Then {s} {unit} each way.>",
        follow=[surface, double],
    )


_POLY = {3: "triangle", 4: "square", 5: "pentagon", 6: "hexagon", 8: "octagon", 9: "nonagon", 10: "decagon", 12: "dodecagon"}


@fam("geometry", 2)
def polygon_angles(rng):
    """Angles of a regular polygon: each inside angle, their sum, or the number of sides from an angle."""
    form = rng.randrange(3)
    nn = pick(rng, [5, 6, 8, 9, 10, 12, 15, 18, 20, 24, 30, 36])
    inner = (nn - 2) * 180 // nn
    named = f"a regular {_POLY[nn]}, which has {nn} sides" if nn in _POLY else f"a regular polygon with {nn} sides"
    named = pick(rng, [named, f"a regular {nn}-sided polygon", f"a regular shape with {nn} equal sides"])
    obj = pick(rng, ["", "", f"a tile shaped like ", f"a table top shaped like ", f"a coin shaped like "])

    def ext(r2):
        return P(r2, "<And each outside angle?|What's the exterior angle?|How big is each turn going round the outside?>",
                 f"answer 360 / {nn}", vnum(F(360, nn)), f"<{vnum(F(360, nn))}° each.|The exterior angle is {vnum(F(360, nn))}°.>")

    def diag(r2):
        return P(r2, "<And how many diagonals does it have?|How many diagonals can you draw in it?|What's its number of diagonals?>",
                 f"answer {nn} * ({nn} - 3) / 2", str(nn * (nn - 3) // 2), f"<{nn * (nn - 3) // 2} diagonals.|It has {nn * (nn - 3) // 2}.>")

    if form == 0:
        return P(
            rng, lambda: pose(rng, [f"<I have {obj}{named}|take {obj}{named}|picture {obj}{named}>"],
                              [("how big is each inside angle", "how big each inside angle is"), ("what is each interior angle", "each interior angle"),
                               ("what does each corner measure inside", "what each corner measures inside")], cond=False),
            pick(rng, [f"answer ({nn} - 2) * 180 / {nn}", f"answer 180 - 360 / {nn}"]), str(inner),
            f"<Each angle is {inner}°.|{inner} degrees.|It's {inner}° at each corner.|Every inside angle is {inner}°.|So {inner}°.|"
            f"That's {inner} degrees each.|The interior angle comes to {inner}°.|Each corner is {inner}°.|Then {inner}° each.>",
            follow=[ext, diag],
        )
    if form == 1:
        tot = (nn - 2) * 180
        return P(
            rng, lambda: pose(rng, [f"<I have {obj}{named}|take {obj}{named}|picture {obj}{named}>"],
                              [("what do its inside angles add up to", "what its inside angles add up to"),
                               ("what is the sum of its interior angles", "the sum of its interior angles"),
                               ("how many degrees do all its corners make together", "how many degrees all its corners make together")], cond=False),
            f"answer ({nn} - 2) * 180", str(tot),
            f"<They add up to {tot}°.|{tot} degrees.|The sum is {tot}°.|All together {tot}°.|So {tot} degrees.|That's {tot}°.|"
            f"The angles total {tot}°.|It comes to {tot} degrees.|Then {tot}° in all.>",
            follow=[lambda r2: P(r2, "<So each one is how big?|And each single angle?|What is each angle on its own?>",
                                 f"answer ({nn} - 2) * 180 / {nn}", str(inner), f"<{inner}° each.|Each is {inner}°.>"), ext],
        )
    return P(
        rng, lambda: pose(rng, [f"<each inside angle of a regular polygon is {inner}°|a regular polygon has interior angles of {inner} degrees|"
                                f"every corner of a regular shape measures {inner}° inside>"],
                          [("how many sides does it have", "how many sides it has"), ("how many sides is that", "how many sides that is"),
                           ("how many corners does it have", "how many corners it has")]),
        f"answer find n in 3..360 where (n - 2) * 180 / n = {inner}", f"n = {nn}",
        f"<It has {nn} sides.|{nn} sides.|That's {an(nn)} {nn}-sided shape.|So {nn} sides.|The polygon has {nn} sides.|There are {nn} sides.|"
        f"It must have {nn} sides.|Then it is {nn}-sided.|The answer is {nn} sides.>",
        follow=[ext, diag],
    )


@fam("geometry", 2)
def angle_pairs(rng):
    """Angles that make a right angle, a straight line or a full turn."""
    form = rng.randrange(4)
    if form == 0:
        a = rng.randint(3, 87)
        return P(
            rng, lambda: pose(rng, [f"<two angles together make a right angle|two angles are complementary|two angles add up to a right angle>",
                                    f"<one of them is {a}°|the first is {a} degrees|one measures {a}°>"],
                              [("what is the other", "what the other is"), ("how big is the second angle", "how big the second angle is"),
                               ("what does the other one measure", "what the other one measures")], shuffle=False),
            f"answer 90 - {a}", str(90 - a),
            f"<The other is {90 - a}°.|{90 - a} degrees.|It's {90 - a}°.|So {90 - a}°.|That leaves {90 - a}°.|The second angle is {90 - a}°.|"
            f"It must be {90 - a} degrees.|Then the other one is {90 - a}°.|Together they make 90, so {90 - a}°.>",
            follow=[lambda r2: P(r2, f"<And the angle that makes a straight line with {a}°?|What about its supplement?|And {a}° on a straight line: the other part?>",
                                 f"answer 180 - {a}", str(180 - a), f"<{180 - a}°.|That one is {180 - a} degrees.>")],
        )
    if form == 1:
        a = rng.randint(5, 175)
        return P(
            rng, lambda: pose(rng, [f"<two angles sit on a straight line|two angles together make a straight line|two angles are supplementary>",
                                    f"<one is {a}°|one of them measures {a} degrees|the first is {a}°>"],
                              [("what is the other", "what the other is"), ("how big is the other angle", "how big the other angle is"),
                               ("what does the second one measure", "what the second one measures")], shuffle=False),
            f"answer 180 - {a}", str(180 - a),
            f"<The other is {180 - a}°.|{180 - a} degrees.|It's {180 - a}°.|So {180 - a}°.|That leaves {180 - a}°.|The second angle is {180 - a}°.|"
            f"It must be {180 - a} degrees.|Then the other one is {180 - a}°.|The straight line needs {180 - a}° more.>",
            follow=[lambda r2: P(r2, "<And which is bigger, by how much?|What's the difference between the two?|How far apart are the two angles?>",
                                 f"answer abs({180 - a} - {a})", str(abs(180 - 2 * a)), f"<They differ by {abs(180 - 2 * a)}°.|{abs(180 - 2 * a)} degrees.>")],
        )
    if form == 2:
        while True:
            xs = [rng.randint(20, 150) for _ in range(3)]
            if sum(xs) < 345:
                break
        d = 360 - sum(xs)
        return P(
            rng, lambda: pose(rng, [f"<four angles meet at a point|four angles go all the way round a point|four slices of a round cake meet in the middle>",
                                    f"<three of them are {xs[0]}°, {xs[1]}° and {xs[2]}°|three measure {xs[0]}, {xs[1]} and {xs[2]} degrees>"],
                              [("what is the fourth", "what the fourth is"), ("how big is the last angle", "how big the last angle is"),
                               ("what does the fourth one measure", "what the fourth one measures")], shuffle=False),
            f"answer 360 - {xs[0]} - {xs[1]} - {xs[2]}", str(d),
            f"<The fourth is {d}°.|{d} degrees.|It's {d}°.|So {d}°.|That leaves {d}°.|The last angle is {d}°.|It must be {d} degrees.|"
            f"Then the fourth one is {d}°.|The full turn needs {d}° more.>",
            follow=[lambda r2: P(r2, "<Which of the four is biggest?|And the largest of them?|What's the biggest angle there?>",
                                 f"answer max([{xs[0]}, {xs[1]}, {xs[2]}, {d}])", str(max(xs + [d])),
                                 f"<{max(xs + [d])}°.|The biggest is {max(xs + [d])} degrees.>")],
        )
    total = pick(rng, [90, 180])
    k = rng.randint(2, total // 2 - 6)
    if (total - k) % 2:
        k += 1
    big, small = (total + k) // 2, (total - k) // 2
    line = "make a straight line" if total == 180 else "make a right angle"
    prog = f"answer solve [a + b = {total}, a = b + {k}] for [a, b]"
    return P(
        rng, lambda: pose(rng, [f"<two angles {line}|two angles together {line}>",
                                f"<one is {k}° bigger than the other|one is {k} degrees more than the other|they differ by {k}°>"],
                          [("what are the two angles", "what the two angles are"), ("how big is each", "how big each is"),
                           ("what does each measure", "what each measures")], shuffle=False),
        prog, f"a = {big}, b = {small}",
        f"<They are {big}° and {small}°.|{big} and {small} degrees.|One is {big}° and the other {small}°.|So {big}° and {small}°.|"
        f"That gives {big}° and {small}°.|The bigger is {big}°, the smaller {small}°.|It's {big}° with {small}°.|Then {big}° and {small}°.>",
        follow=[lambda r2: P(r2, f"<And if they differed by {k + 2}°?|What if one were {k + 2}° bigger?|Same, but a difference of {k + 2}°?>",
                             f"answer solve [a + b = {total}, a = b + {k + 2}] for [a, b]", f"a = {big + 1}, b = {small - 1}",
                             f"<Then {big + 1}° and {small - 1}°.|{big + 1} and {small - 1} degrees.>")],
    )


@fam("geometry", 2)
def grid_points(rng):
    """Points on a grid: the distance between two, their midpoint, or the area of a triangle."""
    form = rng.randrange(3)
    scene = pick(rng, [("<Take|Picture|Look at> a town map with a grid in km", "km", "the library", "the pool", "the station"),
                       ("<Take|Picture> a game board marked out in squares", "squares", "my piece", "the goal", "the castle"),
                       ("<Take|Draw|Look at> a graph", "units", "point A", "point B", "point C"),
                       ("<Take|Picture|Look at> a park plan with a grid in km", "km", "the gate", "the lake", "the cafe")])
    lead_, unit, A, B, C = scene
    pts = [(rng.randint(0, 12), rng.randint(0, 12)) for _ in range(3)]
    (x1, y1), (x2, y2), (x3, y3) = pts
    if (x1, y1) == (x2, y2):
        return grid_points(rng)
    at = lambda name, p: f"<{name} is at ({p[0]}, {p[1]})|{name} sits at ({p[0]}, {p[1]})>"
    q = (x2 - x1) ** 2 + (y2 - y1) ** 2
    r = square_root(q)
    dist_prog = f"answer sqrt(({x2} - {x1})^2 + ({y2} - {y1})^2)" if r is not None else \
        f"answer estimate sqrt(({x2} - {x1})^2 + ({y2} - {y1})^2) to 2 digits"
    dist_exp = vnum(r) if r is not None else est(q, 2, root=True)
    dist_said = vnum(r) if r is not None else "about " + est_num(dist_exp)
    tail = "" if r is not None else ", to 2 decimal places"
    mid = [F(x1 + x2, 2), F(y1 + y2, 2)]
    mid_prog = f"answer [({x1} + {x2}) / 2, ({y1} + {y2}) / 2]"
    mid_exp = f"[{vnum(mid[0])}, {vnum(mid[1])}]"

    def midpoint(r2):
        return P(r2, "<And the point halfway between them?|Where is the midpoint?|What point is exactly in the middle?|And halfway along?>",
                 mid_prog, mid_exp, f"<({vnum(mid[0])}, {vnum(mid[1])}).|The midpoint is ({vnum(mid[0])}, {vnum(mid[1])}).>")

    def distance(r2):
        return P(r2, f"<And how far apart are they in a straight line{tail}?|What's the straight-line distance between them{tail}?|How far is one from the other{tail}?>",
                 dist_prog, dist_exp, f"<{cap(dist_said)} {unit}.|They're {dist_said} {unit} apart.>")

    def blocks(r2):
        return P(r2, "<And along the grid lines, not cutting across?|How far if I keep to the grid lines?|And walking only along the grid?>",
                 f"answer abs({x2} - {x1}) + abs({y2} - {y1})", str(abs(x2 - x1) + abs(y2 - y1)),
                 f"<{abs(x2 - x1) + abs(y2 - y1)} {unit}.|Along the grid it's {abs(x2 - x1) + abs(y2 - y1)} {unit}.>")

    if form == 0:
        return P(
            rng, lambda: pose(rng, [at(A, pts[0]), at(B, pts[1])],
                              [(f"how far apart are they in a straight line{tail}", f"how far apart they are in a straight line{tail}"),
                               (f"what's the straight-line distance between them{tail}", f"the straight-line distance between them{tail}"),
                               (f"how far is it from {A} to {B}{tail}", f"how far it is from {A} to {B}{tail}")], lead=lead_),
            dist_prog, dist_exp,
            f"<{cap(dist_said)} {unit}.|They're {dist_said} {unit} apart.|The distance is {dist_said} {unit}.|It's {dist_said} {unit}.|"
            f"So {dist_said} {unit}.|That comes to {dist_said} {unit}.|In a straight line it is {dist_said} {unit}.|Then {dist_said} {unit} apart.>",
            follow=[midpoint, blocks],
        )
    if form == 1:
        return P(
            rng, lambda: pose(rng, [at(A, pts[0]), at(B, pts[1])],
                              [("where is the point halfway between them", "where the point halfway between them is"),
                               ("what is the midpoint", "the midpoint"), ("which point lies exactly in the middle", "which point lies exactly in the middle")],
                              lead=lead_),
            mid_prog, mid_exp,
            f"<The midpoint is ({vnum(mid[0])}, {vnum(mid[1])}).|({vnum(mid[0])}, {vnum(mid[1])}).|Halfway is ({vnum(mid[0])}, {vnum(mid[1])}).|"
            f"It's at ({vnum(mid[0])}, {vnum(mid[1])}).|So ({vnum(mid[0])}, {vnum(mid[1])}).|That gives ({vnum(mid[0])}, {vnum(mid[1])}).|"
            f"The middle point is ({vnum(mid[0])}, {vnum(mid[1])}).|Then it is ({vnum(mid[0])}, {vnum(mid[1])}).>",
            follow=[distance],
        )
    area2 = abs(x1 * (y2 - y3) + x2 * (y3 - y1) + x3 * (y1 - y2))
    if area2 == 0:
        return grid_points(rng)
    area = F(area2, 2)
    return P(
        rng, lambda: pose(rng, [at(A, pts[0]), at(B, pts[1]), at(C, pts[2])],
                          [(f"what is the area of the triangle they make", f"the area of the triangle they make"),
                           (f"how big is the triangle between them", f"how big the triangle between them is"),
                           (f"what area does the triangle {A}, {B}, {C} cover", f"what area the triangle {A}, {B}, {C} covers")], lead=lead_),
        f"answer abs({x1} * ({y2} - {y3}) + {x2} * ({y3} - {y1}) + {x3} * ({y1} - {y2})) / 2", vnum(area),
        f"<The triangle covers {vnum(area)} square {unit}.|{vnum(area)} square {unit}.|Its area is {vnum(area)}.|It's {vnum(area)} square {unit}.|"
        f"So {vnum(area)}.|That comes to {vnum(area)} square {unit}.|The area is {vnum(area)}.|Then {vnum(area)} square {unit}.>".replace("square squares", "squares"),
        follow=[distance],
    )


@fam("geometry", 2)
def wheel_turns(rng):
    """How many turns a wheel makes over a distance, as an estimate."""
    thing = pick(rng, ["bike wheel", "wheelchair wheel", "wheelbarrow wheel", "measuring wheel", "pram wheel"])
    D = pick(rng, [F(k, 100) for k in range(30, 76)])
    if thing in ("bike wheel", "wheelchair wheel") and rng.random() < 0.6:
        dist, du = rng.randint(1, 40), "km"
        prog = f"answer estimate ({dist} km / {vnum(D)} m) / pi to 1 digits"
        q = F(dist * 1000) / D
    else:
        dist, du = rng.randint(2, 99) * 10, "m"
        prog = pick(rng, [f"answer estimate {dist} / (pi * {vnum(D)}) to 1 digits", f"answer estimate ({dist} m / {vnum(D)} m) / pi to 1 digits"])
        q = F(dist) / D
    e = est(q, 1, -1)
    facts = [f"<the {thing} is {vnum(D)} m across|{an(thing)} {thing} has a diameter of {vnum(D)} m|the {thing} measures {vnum(D)} m from edge to edge>",
             f"<it rolls {dist} {du}|it travels {dist} {du}|the trip is {dist} {du}>"]
    qs = [("how many times does it turn, to 1 decimal place", "how many times it turns, to 1 decimal place"),
          ("how many turns does it make, to 1 decimal place", "how many turns it makes, to 1 decimal place"),
          ("how many times does it go round, to 1 decimal place", "how many times it goes round, to 1 decimal place")]

    def far(r2):
        N = r2.randint(10, 500)
        e2 = est(D * N, 1, 1)
        return P(r2, f"<And how far does it go in {N} turns, in metres, to 1 decimal place?|How many metres is {N} turns, to 1 decimal place?|"
                     f"What distance do {N} turns cover, to 1 decimal place?>",
                 f"answer estimate pi * {vnum(D)} * {N} to 1 digits", e2, f"<About {est_num(e2)} m.|Roughly {est_num(e2)} metres.>")

    def round_once(r2):
        e3 = est(D, 2, 1)
        return P(r2, "<And how far is one turn, to 2 decimal places?|What's the distance round the wheel once, to 2 decimal places?|"
                     "How many metres per turn, to 2 decimal places?>",
                 f"answer estimate pi * {vnum(D)} to 2 digits", e3, f"<About {est_num(e3)} m a turn.|Roughly {est_num(e3)} metres.>")

    return P(
        rng, lambda: pose(rng, facts, qs, shuffle=False), prog, e,
        f"<About {est_num(e)} turns.|It turns about {est_num(e)} times.|Roughly {est_num(e)} times.|That's about {est_num(e)} turns.|"
        f"So about {est_num(e)} turns.|It goes round about {est_num(e)} times.|Just over {est_num(e)} turns.|The wheel makes about {est_num(e)} turns.|"
        f"It is about {est_num(e)} turns in all.|Over the whole trip, about {est_num(e)} turns.|A little more than {est_num(e)} turns.|"
        f"The answer is about {est_num(e)} turns.>",
        follow=[far, round_once],
    )

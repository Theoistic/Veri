"""Plain sums, ages, and things that are used up, saved, grown or counted day by day.

Helpers defined here because core has none like them: `third` (a verb for he/she/a name), `Who` (the teller of a
story: I, we or a named person, and how a reply speaks of them), `plain` (replies that only state a value),
`ask_expr` (the ways to ask for a written sum), `_step` (a follow-up that does one more operation to a result) and
`fev` (a sum written as Veri writes it, worked out exactly in Python).
"""

from __future__ import annotations

import functools
import re
from fractions import Fraction as F

from core import (CITIES, FRUIT, SNACKS, THINGS, Problem, an, and_list, dec, family, ident, people, money, pick, plural,
                  spin, vnum)

# ------------------------------------------------------------------------------------------------- helpers

_IRREGULAR = {"have": "has", "do": "does", "go": "goes", "be": "is"}


def third(verb: str) -> str:
    """The verb after a name: "eat" is "eats", "multiply it by" is "multiplies it by"."""
    head, _, rest = verb.partition(" ")
    if head in _IRREGULAR:
        head = _IRREGULAR[head]
    elif re.search(r"(s|x|z|ch|sh)$", head):
        head += "es"
    elif re.search(r"[^aeiou]y$", head):
        head = head[:-1] + "ies"
    else:
        head += "s"
    return head + (" " + rest if rest else "")


class Who:
    """Who tells a story (I, we, a named person) and how the reply speaks of them (you, you, the name)."""

    def __init__(self, rng, forms=("I", "we", "name"), name: str | None = None):
        self.k = rng.choice(list(forms))
        n = self.name = name or people(rng, 1)[0]
        self.s, self.o, self.p = {"I": ("I", "me", "my"), "we": ("we", "us", "our"), "name": (n, n, n + "'s")}[self.k]
        named = self.k == "name"
        self.r, self.rp = (n, n + "'s") if named else ("you", "your")
        self.be = {"I": "am", "we": "are", "name": "is"}[self.k]
        self.rbe = "is" if named else "are"
        self.was = "were" if self.k == "we" else "was"
        self.rwas = "was" if named else "were"
        self.do = "does" if named else "do"

    @property
    def S(self):
        return self.s[:1].upper() + self.s[1:]

    @property
    def R(self):
        return self.r[:1].upper() + self.r[1:]

    def v(self, verb: str) -> str:
        """The verb for the teller, and for the reply's subject: "eat" for I, we and you, "eats" for a name."""
        return third(verb) if self.k == "name" else verb


def plain(v, *extra) -> list[str]:
    """Replies that only state a value."""
    return list(extra) + [f"That's {v}.", f"The answer is {v}.", f"It comes to {v}.", f"You get {v}.",
                          f"That makes {v}.", f"That gives {v}.", f"It works out to {v}.", f"{v}.",
                          f"So it is {v}.", f"The result is {v}.", f"It is {v}.",
                          f"That would be {v}.", f"It should be {v}.", f"The value is {v}."]


def ask_expr(rng, e: str) -> str:
    """One of many ways to ask for the value of a written sum."""
    return spin(rng, pick(rng, [
        f"<What is|What's|How much is> {e}?",
        f"<Work out|Calculate|Compute> {e}<.|, please.| for me.>",
        f"<Can|Could> you <work out|calculate> {e}<?| for me?>",
        f"{e} <is|equals|makes> what?",
        f"What does {e} <come to|make|equal>?",
        f"What do you get <for|from> {e}?",
        f"<Quick one|Quick sum|Mental maths>: {e}?",
        f"I need the <answer to|value of|result of> {e}.",
        f"Tell me what {e} <is|comes to>.",
        f"What's the answer to {e}?",
        f"Help me with {e}<.|, please.>",
        f"I can't do {e} in my head. What is it?",
        f"What is the value of {e}?", f"Find the value of {e}.", f"Without a calculator, what is {e}?",
        f"What number do you get from {e}?", f"Check my maths: what is {e}?",
        f"My answer for {e} was wrong. What should it be?", f"What should {e} come out as?",
        f"Evaluate {e}<.|, please.>",
        f"What does {e} work out to?",
        f"<Can|Could> you tell me what {e} is?",
        f"What would {e} be?",
        f"How much does {e} come to?",
        f"Do {e} for me<.|, please.>",
        f"What's {e} equal to?",
        f"Give me the answer to {e}.",
        f"My worksheet says {e}. What's the answer?",
    ]))


def fev(text: str) -> F:
    """A sum written as Veri writes it (+ - * / ^ and brackets on whole numbers and decimals), worked out exactly."""
    return eval(re.sub(r"\d+(?:\.\d+)?", lambda m: f"F('{m.group()}')", text).replace("^", "**"))


def _step(expr: str, val: F, depth: int = 0, whole: bool = True):
    """A follow-up that does one more operation to the result before."""
    def make(r):
        op = pick(r, "+-*/" if whole and val != 0 else "+-*")
        ds = [d for d in range(2, 13) if whole and val != 0 and val % d == 0]
        if op == "/" and not ds:
            op = "+"
        c = pick(r, ds) if op == "/" else r.randint(2, (50 if whole else 5) if op != "*" else (12 if whole else 5))
        new = {"+": val + c, "-": val - c, "*": val * c, "/": val / c}[op]
        verb = {"+": f"<add {c}|add {c} to <that|it>|add another {c}>",
                "-": f"<subtract {c}|take away {c}|take {c} off|subtract {c} from <that|it>>",
                "*": f"<multiply <that|it> by {c}|multiply the result by {c}>",
                "/": f"<divide <that|it> by {c}|divide the result by {c}>"}[op]
        e2 = f"({expr}) {op} {c}"
        v = vnum(new)
        return Problem(
            ask=spin(r, f"<And if you {verb}?|Now {verb}. <What do you get?|What's the result?>|{verb} and tell me "
                        f"what you get.|What if I {verb}?|Then {verb}. <What is it now?|Where does that leave us?>|"
                        f"And after you {verb}?|OK, now {verb}.|And what happens if we {verb}?>"),
            program=f"answer {e2}", expect=v,
            say=[f"That gives {v}.", f"Now it's {v}.", f"You'd get {v}.", f"Then it's {v}.", f"That makes {v}.",
                 f"It comes to {v}.", f"{v} now.", f"The result is {v}.", f"So we're at {v}."],
            follow=[_step(e2, new, depth + 1, whole)] if depth == 0 and r.random() < 0.5 else [],
        )
    return make


def _wrap(f):
    def g(r):
        p = f(r)
        if isinstance(p.ask, str) and r.random() < 0.3:
            p.ask = alt(r, "<Thanks. |OK. |Got it. |Right. |Great. |Hmm, OK. |Thanks for that. >") + p.ask
        p.follow = [_wrap(h) for h in p.follow]
        return p
    return g


def leads(fn):
    """A family whose follow-ups sometimes open with a word of thanks, as people do."""
    @functools.wraps(fn)
    def made(rng):
        p = fn(rng)
        p.follow = [_wrap(h) for h in p.follow]
        return p
    return made


def two_styles(rng, one: str, lets: str) -> str:
    return one if rng.random() < 0.5 else lets


def cap(s: str) -> str:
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
    return s[:1].upper() + s[1:]


def alt(rng, text: str) -> str:
    """One wording of a part of a sentence: `spin` without its tidying and its capital letter."""
    while (m := re.search(r"<([^<>]*)>", text)) is not None:
        text = text[:m.start()] + rng.choice(m.group(1).split("|")) + text[m.end():]
    return text


_LEADS = ["Work out", "Tell me", "Help me work out", "Figure out", "I want to know", "I'd like to know",
          "Please work out", "I need to know"]
_QLEADS = ["Can you work out", "Could you tell me", "Can you tell me", "Do you know", "Could you work out"]


def tell(rng, facts: list[str], q: str, qe: str | None = None, qf: str | None = None, qe_first: bool = False,
         cond=(), shuffle: bool = True) -> str:
    """A question told in one of many sentence forms. `facts` are clauses (lower case unless they start with a name
    or I), `q` the direct question after them ("How many are left?"), `qe` the same question embedded ("how many
    apples I have left"), `qf` a direct question that can come before the facts (it names what it asks about),
    `qe_first` that `qe` can too, `cond` whole questions in other forms (an "if" sentence). Every form holds the
    same facts."""
    facts = [alt(rng, f) for f in facts]
    if shuffle:
        rng.shuffle(facts)
    full = ". ".join(cap(f) for f in facts) + "."
    joined = cap(", ".join(facts[:-1]) + (", and " if len(facts) > 2 else " and ") + facts[-1] + ".") \
        if len(facts) > 1 else full
    leads, qleads = f"<{'|'.join(_LEADS)}>", f"<{'|'.join(_QLEADS)}>"
    forms = [f"{full} {q}", f"{joined} {q}", f"{full} {q}"]
    if qe:
        forms += [f"{full} {leads} {qe}.", f"{joined} {qleads} {qe}?"]
        if qe_first:
            forms += [f"{leads} {qe}. {full}", f"{qleads} {qe}? {full}"]
    if qf:
        forms += [f"{qf} {full}", f"{qf} {joined}"]
    forms += list(cond) * 2
    return spin(rng, pick(rng, forms))


# ------------------------------------------------------------------------------------------------- arithmetic

_WORDS = {"+": ["plus"], "-": ["minus", "take away"], "*": ["times", "multiplied by"]}


@family("arithmetic", 3)
@leads
def two_numbers(rng):
    op = pick(rng, "+-*")
    size = pick(rng, ["small", "mid", "big"])
    if size == "small":
        a, b = rng.randint(2, 20), rng.randint(2, 20)
    elif size == "mid":
        a, b = rng.randint(12, 999), rng.randint(12, 999)
    else:
        a, b = rng.randint(1000, 999999), rng.randint(100, 99999)
    if op == "*" and size != "small":
        a, b = rng.randint(12, 9999), rng.randint(3, 999 if size == "big" else 99)
    r = {"+": a + b, "-": a - b, "*": a * b}[op]
    word = pick(rng, _WORDS[op])
    e = f"{a} {op} {b}" if rng.random() < 0.5 else f"{a} {word} {b}"
    special = {
        "+": [f"What is the sum of {a} and {b}?", f"<Add|Add up> {a} and {b}<.| for me.>",
              f"What do {a} and {b} add up to?", f"If you add {a} and {b}, what do you get?",
              f"I add {a} to {b}. What do I get?"],
        "-": [f"Subtract {b} from {a}<.| for me.>", f"What do you get if you subtract {b} from {a}?",
              f"What is {a} take away {b}?"] + ([f"Take {b} away from {a}. What's left?"] if a > b else []),
        "*": [f"What is the product of {a} and {b}?", f"Multiply {a} by {b}<.| for me.>",
              f"What are {a} lots of {b}?", f"What do you get if you multiply {a} by {b}?"],
    }
    ask = spin(rng, pick(rng, special[op])) if rng.random() < 0.35 else ask_expr(rng, e)
    even = r % 2 == 0

    def parity(r2):
        eo = "even" if even else "odd"
        return Problem(
            ask=spin(r2, "<<Is that|Is the answer|Is the result> <even or odd|an even number|even>?|Even or odd?|"
                         "And is it even or odd?|Is that number even?>"),
            program=f"answer ({a} {op} {b}) mod 2 = 0", expect="true" if even else "false",
            say=[f"It's {eo}.", f"{eo.capitalize()}.", f"That's an {eo} number.", f"It is {eo}.",
                 f"The result is {eo}." if even else "No, it's odd.",
                 "It divides by 2 exactly, so it's even." if even else "It doesn't divide by 2 exactly, so it's odd."],
        )

    def correction(r2):
        x = a + r2.randint(1, 12)
        v = {"+": x+b, "-": x-b, "*": x*b}[op]
        return Problem(ask=[f"I meant {x} {word} {b}.", f"Make that {x} {op} {b}."],
                       program=f"answer {x} {op} {b}", expect=str(v),
                       say=[f"{x} {op} {b} = {v}.", f"With {x}, I get {v}."])

    return Problem(
        ask=ask, program=f"answer {a} {op} {b}", expect=str(r), correct=correction,
        say=plain(r, f"{a} {word} {b} is {r}."),
        follow=[_step(f"{a} {op} {b}", F(r)), parity],
    )


@family("arithmetic", 2)
@leads
def division(rng):
    b = rng.randint(2, 25)
    a = b * rng.randint(2, 60) + (rng.randint(1, b - 1) if rng.random() < 0.6 else 0)
    q = F(a, b)
    quo, rem = divmod(a, b)
    rounded = dec(q, 2) != q
    val = vnum(dec(q, 2))

    def whole_times(r2):
        return Problem(
            ask=spin(r2, f"<And how many whole times does it go in?|How many times does {b} go into {a} completely?|"
                         f"And the whole number part?|So how many full {b}s are there in {a}?|"
                         f"How many whole times does {b} fit into {a}?>"),
            program=two_styles(r2, f"answer {a} div {b}", f"answer floor({a} / {b})"), expect=str(quo),
            say=[f"It goes in {quo} times.", f"{b} fits into {a} {quo} times.", f"{quo} whole times.",
                 f"{quo} times.", f"There are {quo} full {b}s in {a}.", f"The whole part is {quo}."])

    def remainder(r2, then=True):
        return Problem(
            ask=spin(r2, "<And the remainder?|What's the remainder?|And what is left over?|Is there a remainder?|"
                         "How much is left over when you do that?|What remains after that?>"),
            program=f"answer {a} mod {b}", expect=str(rem),
            say=([f"The remainder is {rem}.", f"{rem} is left over.", f"{a} divided by {b} leaves {rem}.",
                  f"There's {rem} left over.", f"It leaves {rem}.", f"{rem} remains."] if rem else
                 ["There is no remainder: it's 0.", "Nothing is left over.", "The remainder is 0.",
                  f"{b} goes into {a} exactly, so 0.", "None, it divides exactly.", "It's 0."]),
            follow=[whole_times] if then else [])

    def one_place(r2):
        v1 = vnum(dec(q, 1))
        return Problem(
            ask=spin(r2, "<And to 1 decimal place?|What about to 1 decimal place?|Round it to 1 decimal place instead.|"
                         "And if I only want 1 decimal place?>"),
            program=f"answer round({a} / {b}, 1)", expect=v1,
            say=[f"To 1 decimal place it's {v1}.", f"{v1}.", f"That's {v1}.", f"About {v1}.", f"It rounds to {v1}."])

    def as_decimal(r2):
        if rounded:
            ask = spin(r2, f"<And as a decimal, to 2 places?|What is it as a decimal, to 2 decimal places?|"
                           f"And {a} divided by {b} to 2 decimal places?>")
            prog = f"answer round({a} / {b}, 2)"
        else:
            ask = spin(r2, f"<And as a decimal?|What is it as a decimal?|And {a} divided by {b} exactly?|"
                           f"What's the exact answer, then?>")
            prog = f"answer {a} / {b}"
        return Problem(ask=ask, program=prog, expect=val,
                       say=[f"It's {'about ' if rounded else ''}{val}.", f"{val}.",
                            f"{a} divided by {b} is {'about ' if rounded else ''}{val}.", f"That comes to {val}."])

    if rng.random() < 0.55 or rem == 0:
        R = alt(rng, " <to 2 decimal places|rounded to 2 decimal places|correct to 2 decimal places>") if rounded else ""
        ask = spin(rng, pick(rng, [
            f"<What is|What's> {a} divided by {b}{R}?", f"Divide {a} by {b}{R}<.|, please.>",
            f"What do you get when you divide {a} by {b}{R}?", f"<What is|What's> {a} / {b}{R}?",
            f"If you divide {a} by {b}, what do you get{R}?", f"<Work out|Calculate> {a} ÷ {b}{R}.",
            f"<Can|Could> you divide {a} by {b}{R} for me?", f"How much is {a} divided by {b}{R}?",
            f"I need {a} divided by {b}{R}.", f"{a} split into {b} equal parts: how big is each part{R}?",
            f"Tell me {a} over {b}{R}.",
            f"What would {a} divided by {b} be{R}?"]))
        if rng.random() < 0.4:
            wd = Who(rng, ("I", "we", "name"))
            fact, qq, qe = pick(rng, [
                (f"a ribbon {a} cm long is cut into {b} equal pieces", f"How long is each piece{R}?",
                 f"how long each piece is{R}"),
                (f"{wd.s} {wd.v('share')} ${a} equally between {b} people", f"How much does each person get{R}?",
                 f"how much each person gets{R}"),
                (f"{an(a)} {a} km route is split into {b} equal stages", f"How long is each stage{R}?",
                 f"how long each stage is{R}"),
                (f"{wd.s} <{wd.v('pour')}|{wd.v('split')}> {a} mL of juice into {b} glasses equally",
                 f"How much goes in each glass{R}?", f"how much goes in each glass{R}"),
                (f"{an(a)} {a}-minute film is shown in {b} equal parts", f"How long is each part{R}?",
                 f"how long each part is{R}")])
            ask = tell(rng, [fact], qq, qe)
        say = ([f"{a} divided by {b} is about {val}.", f"That's about {val}.", f"About {val}.", f"Roughly {val}.",
                f"It comes to about {val}.", f"To 2 decimal places it's {val}.", f"You get {val}, rounded.",
                f"It's {val} to 2 places.", f"Rounded, it is {val}."] if rounded else plain(val, f"{a} divided by {b} is {val}."))
        return Problem(
            ask=ask, program=f"answer round({a} / {b}, 2)" if rounded else f"answer {a} / {b}", expect=val, say=say,
            follow=[remainder, whole_times] + ([one_place] if rounded else []),
        )
    return Problem(
        ask=spin(rng, pick(rng, [
            f"What is the remainder when {a} is divided by {b}?", f"<What's|What is> {a} mod {b}?",
            f"If I divide {a} by {b}, what is left over?", f"What's left over when you divide {a} by {b}?",
            f"{a} divided by {b} leaves what remainder?", f"Find the remainder of {a} divided by {b}.",
            f"<Can|Could> you tell me the remainder of {a} divided by {b}?",
            f"When {b} goes into {a} as many times as it can, how much is left over?",
            f"I need the remainder of {a} ÷ {b}."])),
        program=f"answer {a} mod {b}", expect=str(rem),
        say=[f"The remainder is {rem}.", f"{rem} is left over.", f"{a} divided by {b} leaves {rem}.",
             f"There's {rem} left over.", f"It leaves {rem}.", f"{rem}.", f"That's {rem}.", f"You have {rem} left."],
        follow=[lambda r2: Problem(**{**whole_times(r2).__dict__, "follow": [as_decimal]}), as_decimal],
    )


_STEP_FORMS = ["{a} + {b} * {c}", "({a} + {b}) * {c}", "{a} * {b} - {c} * {d}", "{a} * ({b} + {c}) - {d}",
               "{a} + {b} + {c} + {d}", "{ac} / {c} + {b}", "({a} - {b}) * ({c} - {d})", "{a} * {b} + {c}",
               "{a} - {b} + {c} * {d}", "({a} + {b} + {c}) * {d}", "{a}^2 + {b} * {c}", "{a} * {b} - {c}",
               "({a} + {b}) * ({c} + {d})", "{ab} / {b} - {c}", "{a} * {b} * {c}", "{a} + {b} * {c} - {d}"]


@family("arithmetic", 2)
@leads
def several_steps(rng):
    a, b, c, d = (rng.randint(2, 30) for _ in range(4))
    text = pick(rng, _STEP_FORMS).format(a=a, b=b, c=c, d=d, ac=a * c, ab=a * b)
    val = fev(text)
    lead = rng.random() < 0.2
    ask = (spin(rng, f"<Mind the order of operations|Careful with the order of operations>: <what is|what's> {text}?")
           if lead else ask_expr(rng, text))
    follow = [_step(text, val)]
    if "(" in text:
        flat = text.replace("(", "").replace(")", "")

        def no_brackets(r2):
            v2 = vnum(fev(flat))
            return Problem(
                ask=spin(r2, f"<And without the brackets?|What if there were no brackets?|And {flat}?|"
                             f"What would it be without the brackets, {flat}?|And if I leave the brackets out?>"),
                program=f"answer {flat}", expect=v2,
                say=[f"Without the brackets it's {v2}.", f"Then it's {v2}.", f"{v2}: the multiplication goes first.",
                     f"That gives {v2}.", f"{flat} is {v2}."])
        follow.append(no_brackets)
    return Problem(ask=ask, program=f"answer {text}", expect=vnum(val), say=plain(vnum(val), f"{text} is {vnum(val)}."),
                   follow=follow)


@family("arithmetic", 2)
@leads
def percent_of(rng):
    p = pick(rng, [1, 3, 5, 8, 10, 12, 15, 20, 25, 30, 35, 40, 45, 50, 60, 65, 75, 80, 90, 2.5, 12.5, 17.5])
    n = pick(rng, [rng.randint(2, 40) * 10, rng.randint(11, 999), rng.randint(2, 90) * 50, rng.randint(1, 60) * 100])
    pf = F(str(p))
    val = pf * n / 100
    out, rest = vnum(val), vnum(n - val)

    def other(r2, correction=False):
        q = pick(r2, [x for x in (5, 10, 20, 25, 50, 70, 90) if x != p])
        v = vnum(F(q * n, 100))
        return Problem(
            ask=f"I meant {q}%, not {p}%." if correction else spin(r2, f"<And {q}% of it?|What about {q}%?|And if it were {q}% instead?|Now {q}% of {n}?|"
                         f"And {q} percent of the same number?>"),
            program=f"answer {q}% * {n}", expect=v,
            say=[f"{q}% of {n} is {v}.", f"Then it's {v}.", f"That's {v}.", f"{v}.", f"It would be {v}."])

    def left_then(r2):
        q = pick(r2, [10, 20, 25, 50])
        v = vnum(F(q, 100) * (n - val))
        return Problem(
            ask=spin(r2, f"<And {q}% of what's left?|Then take {q}% of the remainder. How much is that?|"
                         f"What's {q}% of that remainder?>"),
            program=two_styles(r2, f"answer {q}% * ({n} - {p}% * {n})", f"let left = {n} - {p}% * {n}\nanswer {q}% * left"),
            expect=v, say=[f"That's {v}.", f"It comes to {v}.", f"{v}.", f"{q}% of the rest is {v}."])

    def left(r2):
        return Problem(
            ask=spin(r2, f"<And what is {n} minus that?|So what's left if I take that off {n}?|"
                         f"And how much remains after taking it away?|What's left of the {n}?>"),
            program=two_styles(r2, f"answer {n} - {p}% * {n}", f"let part = {p}% * {n}\nanswer {n} - part"),
            expect=rest, say=[f"That leaves {rest}.", f"Then {rest} is left.", f"{rest} remains.", f"{rest}.",
                              f"What's left is {rest}."],
            follow=[left_then])

    def plus(r2):
        v = vnum(n + val)
        return Problem(
            ask=spin(r2, f"<And if I add it to {n}?|What's {n} plus that?|And {n} with that added on?|"
                         f"So what is {n} increased by {p}%?>"),
            program=f"answer {n} + {p}% * {n}", expect=v,
            say=[f"That gives {v}.", f"It's {v}.", f"{v} altogether.", f"{n} increased by {p}% is {v}."])

    return Problem(
        ask=spin(rng, pick(rng, [
            f"<What is|What's|How much is> {p}% of {n}?", f"<Work out|Calculate|Find> {p}% of {n}<.|, please.>",
            f"What do you get if you take {p}% of {n}?", f"{p} percent of {n} is how much?",
            f"I need {p}% of {n}. What is it?", f"<Can|Could> you tell me what {p} percent of {n} is?",
            f"Take {n}. What's {p}% of it?", f"If I want {p}% of {n}, how much is that?",
            f"How big is {p}% of {n}?", f"What's {p} per cent of {n}?",
            f"If you take {p}% of {n}, what's that?", f"What number is {p}% of {n}?",
            f"Find {p} percent of the number {n}.", f"How much do you get when you take {p}% of {n}?",
            f"{p}% of {n}: what does that come to?", f"Tell me {p}% of {n}.",
            f"<Can|Could> you work out {p}% of {n} for me?", f"I need to know what {p}% of {n} is.",
            f"What would {p}% of {n} be?", f"I'm trying to find {p}% of {n}. What is it?",
            f"There are {n} of something and I want {p}% of them. How many is that?",
            f"Out of {n}, how much is {p}%?"])) if rng.random() < 0.6 else tell(rng, *pick(rng, [
            ([f"a restaurant bill comes to ${n}"], f"How much is {an(p)} {p}% tip?", f"how much {an(p)} {p}% tip on it is"),
            ([f"a tank holds {n} litres"], f"How much is {p}% of it?", f"how many litres {p}% of it is"),
            ([f"a coat costs ${n}", f"it is {p}% off"], "How much is the discount?", "how big the discount is"),
            ([f"a field is {n} square metres", f"{p}% of it is planted"], "How much is planted?",
             "how many square metres are planted"),
            ([f"a company makes ${n} a week", f"{p}% goes on rent"], "How much goes on rent?",
             "how much goes on rent")]), shuffle=False),
        program=f"answer {p}% * {n}", expect=out,
        say=plain(out, f"{p}% of {n} is {out}.", f"{p} percent of {n} comes to {out}."),
        follow=[left, other, plus], correct=lambda r: other(r, True),
        other_way=f"answer {n} * {p} / 100",
    )


@family("arithmetic", 1)
@leads
def what_percent(rng):
    whole = pick(rng, [15, 20, 24, 25, 30, 36, 40, 48, 50, 60, 64, 70, 75, 80, 90, 120, 150, 160, 200, 250, 300, 400,
                       500, 600, 800, 1000])
    part = rng.randint(1, whole - 1)
    exact = F(part * 100, whole)
    rounded = dec(exact, 1) != exact
    val = vnum(dec(exact, 1))
    R = alt(rng, " <to 1 decimal place|, to 1 decimal place|rounded to 1 decimal place>") if rounded else ""
    prog = f"answer round({part} / {whole} * 100, 1)" if rounded else f"answer {part} / {whole} * 100"
    w = Who(rng, ("I", "name"))
    things = pick(rng, ["questions", "answers", "free throws", "penalties", "spelling words"])
    plain_forms = [
        f"What percent of {whole} is {part}{R}?", f"{part} is what percentage of {whole}{R}?",
        f"{part} out of {whole} is how many percent{R}?", f"<Express|Write> {part} out of {whole} as a percentage{R}.",
        f"What percentage is {part} of {whole}{R}?", f"How many percent of {whole} is {part}{R}?",
        f"If {w.s} got {part} out of {whole} {things} right, what percentage is that{R}?",
        f"What is {part} out of {whole} as a percentage{R}?", f"Turn {part}/{whole} into a percentage{R}."]
    ask = (spin(rng, pick(rng, plain_forms)) if rng.random() < 0.5 else
           tell(rng, [f"{w.s} got {part} out of {whole} {things} right"],
                f"<What percentage is that|What is that as a percentage|How many percent is that>{R}?",
                f"what percentage of the {things} {w.s} got right{R}", qe_first=True))
    pct = f"{'about ' if rounded else ''}{val}%"

    def whole_pct(r2):
        v = str(round(dec(exact, 0)))
        return Problem(
            ask=spin(r2, "<And to the nearest whole percent?|What's that rounded to a whole percent?|"
                         "And as a whole number of percent?|Round that to the nearest percent.>"),
            program=f"answer round({part} / {whole} * 100)", expect=v,
            say=[f"About {v}%.", f"{v}%, to the nearest percent.", f"That rounds to {v}%.", f"It's {v}%."])

    def rest(r2):
        ex2 = F((whole - part) * 100, whole)
        rd2 = dec(ex2, 1) != ex2
        v = vnum(dec(ex2, 1))
        return Problem(
            ask=spin(r2, f"<And what percentage is the rest|What percent is the other part|And the remaining "
                         f"{whole - part}, what percent are they>{' to 1 decimal place' if rd2 else ''}?"),
            program=(f"answer round(({whole} - {part}) / {whole} * 100, 1)" if rd2 else
                     f"answer ({whole} - {part}) / {whole} * 100"),
            expect=v, say=[f"The rest is {'about ' if rd2 else ''}{v}%.", f"{v}%.", f"That's {v}%.",
                           f"The other part is {v}%."])

    return Problem(
        ask=ask, program=prog, expect=val,
        say=[f"{part} is {pct} of {whole}.", f"That's {pct}.", f"It's {pct}.", f"{pct}.", f"It comes to {pct}.",
             f"{part} out of {whole} is {pct}.", f"The percentage is {pct}.", f"You get {pct}.",
             f"That works out to {pct}.", f"As a percentage it is {pct}.", f"So {pct} of the whole."],
        follow=[whole_pct, rest] if rounded else [rest],
    )


def _frac(x: F) -> str:
    return f"{x.numerator}/{x.denominator}"


@family("arithmetic", 1)
@leads
def fractions(rng):
    d1, d2 = rng.sample([2, 3, 4, 5, 6, 7, 8, 9, 10, 12], 2)
    a, b = F(rng.randint(1, d1 - 1), d1), F(rng.randint(1, d2 - 1), d2)
    op = pick(rng, "+-*/")
    if op == "-" and a < b:
        a, b = b, a
    fa, fb = _frac(a), _frac(b)
    val = {"+": a + b, "-": a - b, "*": a * b, "/": a / b}[op]
    word = {"+": "plus", "-": "minus", "*": "times", "/": "divided by"}[op]
    e = f"{fa} {op} {fb}" if rng.random() < 0.5 else f"{fa} {word} {fb}"
    special = {"+": [f"Add {fa} and {fb}.", f"What do {fa} and {fb} add up to?"],
               "-": [f"Take {fb} away from {fa}. What's left?", f"Subtract {fb} from {fa}."],
               "*": [f"What is {fb} of {fa}?", f"What's {fa} of {fb}?", f"Multiply {fa} by {fb}."],
               "/": [f"Divide {fa} by {fb}.", f"How many times does {fb} go into {fa}?"]}[op]
    ask = spin(rng, pick(rng, special)) if rng.random() < 0.3 else ask_expr(rng, e)
    if rng.random() < 0.25:
        ask = ask.rstrip(".?") + spin(rng, "<, as a fraction?|, as a fraction, please.|? Give it as a fraction.>")
    v = vnum(val)
    expr = f"({fa}) / ({fb})" if op == "/" else f"{fa} {op} {fb}"
    follow = [_step(expr, val, whole=False),
              lambda r2: Problem(
                  ask=spin(r2, "<Is that more than 1?|Is it bigger than 1?|And is the answer more than 1?|"
                               "Is that over 1?>"),
                  program=f"answer {expr} > 1", expect="true" if val > 1 else "false",
                  say=(["Yes, it's more than 1.", "Yes, it's over 1.", "Yes.", "It is, yes."] if val > 1 else
                       ["No, it's less than 1." if val < 1 else "No, it's exactly 1.", "No.", "It isn't, no.",
                        "No, it's not over 1."]))]
    if vnum(val) != vnum(dec(val, 2)) and "/" in v:
        dv = vnum(dec(val, 2))
        follow.append(lambda r2: Problem(
            ask=spin(r2, "<And as a decimal, to 2 places?|What's that as a decimal, to 2 decimal places?|"
                         "Can you give it as a decimal to 2 places?>"),
            program=f"answer round({expr}, 2)", expect=dv,
            say=[f"About {dv}.", f"{dv}, to 2 places.", f"It's roughly {dv}.", f"That's {dv}."]))
    return Problem(ask=ask, program=f"answer {expr}", expect=v, say=plain(v, f"{fa} {word} {fb} is {v}."), follow=follow)


@family("arithmetic", 1)
@leads
def average(rng):
    n = rng.randint(3, 8)
    xs = [rng.randint(1, 100) for _ in range(n)]
    mean = F(sum(xs), n)
    rounded = dec(mean, 2) != mean
    val = vnum(dec(mean, 2))
    lst = ", ".join(map(str, xs))
    R = alt(rng, " <to 2 decimal places|, to 2 decimal places|rounded to 2 decimal places>") if rounded else ""
    core_ = "round(mean(xs), 2)" if rounded else "mean(xs)"
    w = Who(rng, ("I", "name"))
    kind = pick(rng, ["test scores", "scores", "times in minutes", "marks", "daily steps in thousands"])
    forms = [
        f"What is the average of {lst}{R}?", f"What's the mean of <these numbers|these>{R}: {lst}?",
        f"Average these for me{R}: {lst}.", f"Find the mean of {lst}{R}.",
        f"I have the numbers {lst}. What is their average{R}?", f"<Can|Could> you average {lst}{R}?",
        f"{lst}: what's the average{R}?", f"What do {lst} average out at{R}?", f"Take {lst} and give me the mean{R}.",
        f"What's the mean of the list {lst}{R}?", f"If you average {lst}, what do you get{R}?"]
    ask = (spin(rng, pick(rng, forms)) if rng.random() < 0.5 else
           tell(rng, [f"{w.p} {kind} were {lst}"], f"<What's|What is> the <average|mean><| of them|>{R}?",
                f"the <average|mean> of {w.p} {kind}{R}", qe_first=True))
    prog = f"let xs = [{lst}]\nanswer {core_}"
    ab = "about " if rounded else ""

    def without(r2):
        k = pick(r2, [i for i in range(n) if xs.count(xs[i]) == 1] or [0])
        ys = xs[:k] + xs[k + 1:]
        m2 = F(sum(ys), len(ys))
        rd = dec(m2, 2) != m2
        v2 = vnum(dec(m2, 2))
        ly = ", ".join(map(str, ys))
        return Problem(
            ask=spin(r2, f"<And without the {xs[k]}|What if I leave out the {xs[k]}|And the average of {ly} only>"
                         f"{', to 2 decimal places' if rd else ''}?"),
            program=f"let xs = [{ly}]\nanswer {'round(mean(xs), 2)' if rd else 'mean(xs)'}",
            expect=v2, say=[f"Then the average is {'about ' if rd else ''}{v2}.", f"{v2}.", f"It becomes {v2}.",
                            f"Without it, the mean is {v2}."])

    total = lambda r2: Problem(
        ask=spin(r2, "<And the total?|What do they add up to?|And their sum?|What's the total of them all?>"),
        program=two_styles(r2, f"answer sum([{lst}])", f"let xs = [{lst}]\nanswer sum(xs)"), expect=str(sum(xs)),
        say=[f"They add up to {sum(xs)}.", f"The total is {sum(xs)}.", f"{sum(xs)}.", f"Together that's {sum(xs)}."])
    return Problem(
        ask=ask, program=prog, expect=val,
        say=[f"The average is {ab}{val}.", f"That averages {ab}{val}.", f"The mean is {ab}{val}.", f"It's {ab}{val}.",
             f"{val}{', rounded' if rounded else ''}.", f"On average, {val}.", f"They average out to {ab}{val}.",
             f"It comes to {ab}{val}.", f"You get a mean of {val}.", f"Their average is {ab}{val}.",
             f"That works out to an average of {val}.", f"So the mean comes to {ab}{val}."],
        follow=[
            total,
            lambda r2: Problem(
                ask=spin(r2, "<Which is the biggest, and which the smallest?|What are the largest and smallest of them?|"
                             "And the biggest and smallest numbers?|What's the range: biggest and smallest?>"),
                program=f"let xs = [{lst}]\nanswer (biggest: max(xs), smallest: min(xs))",
                expect=f"(biggest: {max(xs)}, smallest: {min(xs)})",
                say=[f"The biggest is {max(xs)} and the smallest is {min(xs)}.", f"{max(xs)} and {min(xs)}.",
                     f"Largest {max(xs)}, smallest {min(xs)}.", f"From {min(xs)} up to {max(xs)}."]),
            without,
        ],
    )


@family("arithmetic", 1)
@leads
def powers_roots(rng):
    mode = pick(rng, ["square", "cube", "power", "root", "root"])
    if mode == "square":
        b = rng.randint(2, 99)
        e, val = 2, b * b
        ask = spin(rng, pick(rng, [f"<What is|What's> <{b} squared|the square of {b}|{b} times itself|{b}^2><?| for me?>",
                                   f"<Work out|Calculate|Find> <{b} squared|the square of {b}|{b}^2><.|, please.>",
                                   f"<Can|Could> you square {b}<?| for me?>", f"What do you get if you square {b}?",
                                   f"If you multiply {b} by itself, what do you get?", f"{b} squared is what?",
                                   f"How much is {b} squared?", f"What is the area of a square with sides of {b}?"]))
        prog = f"answer {b}^2"
        say = plain(val, f"{b} squared is {val}.", f"The square of {b} is {val}.")
    elif mode == "cube":
        b = rng.randint(2, 30)
        e, val = 3, b ** 3
        ask = spin(rng, pick(rng, [f"<What is|What's> <{b} cubed|the cube of {b}|{b}^3|{b} to the power of 3><?| for me?>",
                                   f"<Work out|Calculate|Find> <{b} cubed|the cube of {b}|{b}^3><.|, please.>",
                                   f"<Can|Could> you cube {b}<?| for me?>", f"What do you get if you cube {b}?",
                                   f"{b} cubed is what?", f"How much is {b} cubed?",
                                   f"What is the volume of a cube with sides of {b}?",
                                   f"If you multiply {b} by itself and then by {b} again, what do you get?"]))
        prog = f"answer {b}^3"
        say = plain(val, f"{b} cubed is {val}.", f"The cube of {b} is {val}.")
    elif mode == "power":
        b, e = rng.randint(2, 12), rng.randint(4, 10)
        val = b ** e
        ask = spin(rng, pick(rng, [f"<What is|What's> {b} to the power of {e}?", f"<What's|What is> {b}^{e}?",
                                   f"<Work out|Calculate> {b} raised to the power {e}.",
                                   f"What do you get if you multiply {e} {b}s together?",
                                   f"How much is {b} to the {e}th power?", f"{b} to the power of {e} is what?",
                                   f"<Can|Could> you work out {b}^{e}<?| for me?>",
                                   f"If you raise {b} to the power of {e}, what do you get?",
                                   f"Tell me what {b}^{e} comes to."]))
        prog = f"answer {b}^{e}"
        say = plain(val, f"{b} to the power of {e} is {val}.")
    else:
        r = rng.randint(4, 120)
        ask = spin(rng, pick(rng, [f"<What is|What's> the square root of {r * r}?",
                                   f"Square root of {r * r}<?|, please?>", f"<Work out|Find> the square root of {r * r}.",
                                   f"Which number times itself makes {r * r}?",
                                   f"<What|Which> number squared gives {r * r}?",
                                   f"I need the square root of {r * r}.", f"<Can|Could> you find the square root of {r * r}?",
                                   f"The area of a square is {r * r}. How long is each side?",
                                   f"What is the side of a square with an area of {r * r}?",
                                   f"Tell me the square root of {r * r}.", f"If x squared is {r * r}, what positive number is x?"]))
        return Problem(
            ask=ask, program=f"answer sqrt({r * r})", expect=str(r),
            say=plain(r, f"The square root of {r * r} is {r}.", f"{r} times {r} is {r * r}, so {r}."),
            follow=[lambda r2: (lambda k: Problem(
                ask=spin(r2, f"<And the square root of {k * k}?|What about {k * k}?|And of {k * k}?|"
                             f"Now the square root of {k * k}.>"),
                program=f"answer sqrt({k * k})", expect=str(k),
                say=[f"That's {k}.", f"The square root of {k * k} is {k}.", f"{k}.", f"It's {k}."]))(
                pick(r2, [x for x in range(4, 60) if x != r])),
                lambda r2: Problem(
                    ask=spin(r2, f"<And {r} cubed?|What is {r}^3, then?|And the cube of {r}?>"),
                    program=f"answer {r}^3", expect=str(r ** 3),
                    say=[f"{r} cubed is {r ** 3}.", f"That's {r ** 3}.", f"{r ** 3}."])],
        )
    if rng.random() < 0.3:
        ask = ask_expr(rng, f"{b}^{e}")
    nxt = e + 1
    return Problem(
        ask=ask, program=prog, expect=str(val), say=say,
        follow=[lambda r2: Problem(
                    ask=spin(r2, f"<And to the power of {nxt}?|What about {b}^{nxt}?|And {b} to the power {nxt}?|"
                                 f"One power higher, {nxt}?>"),
                    program=f"answer {b}^{nxt}", expect=str(b ** nxt),
                    say=[f"{b}^{nxt} is {b ** nxt}.", f"That's {b ** nxt}.", f"{b ** nxt}.", f"It's {b ** nxt}."]),
                lambda r2: Problem(
                    ask=spin(r2, f"<Is {val} even?|Is that an even number?|Is it even or odd?>"),
                    program=f"answer {val} mod 2 = 0", expect="true" if val % 2 == 0 else "false",
                    say=[f"It's {'even' if val % 2 == 0 else 'odd'}.", f"{val} is {'even' if val % 2 == 0 else 'odd'}.",
                         "Even." if val % 2 == 0 else "Odd.", f"That's an {'even' if val % 2 == 0 else 'odd'} number."])],
    )


@family("arithmetic", 2)
@leads
def rounding(rng):
    if rng.random() < 0.5:
        k = pick(rng, [10, 100, 1000])
        n = rng.randint(k + 1, k * 1000 - 1)
        if rng.random() < 0.2:
            n = (n // k) * k + k // 2  # a half, which rounds up
        val = round(dec(F(n, k), 0)) * k
        prog = f"answer round({n} / {k}) * {k}"
        forms = [
            f"Round {n} to the nearest {k}<.|, please.>", f"What is {n} rounded to the nearest {k}?",
            f"What's {n} to the nearest {k}?", f"If I round {n} to the nearest {k}, what do I get?",
            f"<Can|Could> you round {n} to the nearest {k}?", f"{n} to the nearest {k} is what?",
            f"How would you write {n} rounded to the nearest {k}?", f"I need {n} rounded to the nearest {k}."]
        ctx = pick(rng, [f"the stadium holds {n} people", f"the town has {n} people", f"the trip is {n} km",
                         f"our car has done {n} km", f"we sold {n} tickets", f"the school has {n} books",
                         f"the hall has {n} seats", f"the bridge is {n} m long"])
        ask = (spin(rng, pick(rng, forms)) if rng.random() < 0.5 else
               tell(rng, [ctx], f"<What is that|What's that number|How much is that> <rounded to|to> the nearest {k}?",
                    f"what that is to the nearest {k}"))
        up = val > n

        def updown(r2):
            return Problem(
                ask=spin(r2, "<Did that round up or down?|Is that rounding up or down?|So did it go up or down?>"),
                program=f"answer round({n} / {k}) * {k} > {n}", expect="true" if up else "false",
                say=[f"It rounded {'up' if up else 'down'}.", "Up." if up else "Down.",
                     f"{'Up' if up else 'Down'}.", f"It went {'up' if up else 'down'}."])

        def other(r2):
            k2 = pick(r2, [x for x in (10, 100, 1000) if x != k])
            v2 = round(dec(F(n, k2), 0)) * k2
            return Problem(
                ask=spin(r2, f"<And to the nearest {k2}?|What about the nearest {k2}?|Now round it to the nearest {k2}.|"
                             f"And {n} to the nearest {k2}?>"),
                program=f"answer round({n} / {k2}) * {k2}", expect=str(v2),
                say=[f"To the nearest {k2} it's {v2}.", f"{v2}.", f"That's {v2}.", f"It rounds to {v2}."],
                follow=[updown] if r2.random() < 0.3 and val != n else [])
        say = plain(val, f"{n} rounds to {val}.", f"To the nearest {k}, {n} is {val}.")
        return Problem(ask=ask, program=prog, expect=str(val), say=say, follow=[other] + ([updown] if val != n else []))
    places = pick(rng, [0, 1, 1, 2, 2, 3])
    digits = places + rng.randint(1, 2)
    x = F(rng.randint(1, 99999), 10 ** digits) + rng.randint(0, 50)
    xs = vnum(x)
    val = vnum(dec(x, places))
    if places == 0:
        prog = f"answer round({xs})"
        how = "<to the nearest whole number|to a whole number>"
    else:
        prog = f"answer round({xs}, {places})"
        how = f"to {places} decimal place{'s' if places > 1 else ''}"
    forms = [f"Round {xs} {how}<.|, please.>", f"What is {xs} rounded {how}?", f"What's {xs} {how}?",
             f"If I round {xs} {how}, what do I get?", f"<Can|Could> you round {xs} {how}?",
             f"How do you write {xs} {how}?", f"I need {xs} {how}."]
    ctx = pick(rng, [f"a parcel weighs {xs} kg", f"the run took {xs} minutes", f"a board is {xs} m long",
                     f"the reading on the meter is {xs}", f"my calculator shows {xs}", f"the bottle holds {xs} litres"])
    ask = (spin(rng, pick(rng, forms)) if rng.random() < 0.5 else
           tell(rng, [ctx], f"<What is that|What's that|How would I write that> {how}?", f"what that is {how}"))

    def tens(r2):
        t = vnum(dec(x / 10, 0) * 10)
        return Problem(
            ask=spin(r2, "<And to the nearest 10?|What about to the nearest 10?|And rounded to the nearest 10?>"),
            program=f"answer round({xs} / 10) * 10", expect=t,
            say=[f"{t}.", f"To the nearest 10 it's {t}.", f"That's {t}."])

    def fewer(r2):
        p2 = places - 1
        v2 = vnum(dec(x, p2))
        return Problem(
            ask=spin(r2, f"<And {'to the nearest whole number' if p2 == 0 else f'to {p2} decimal place' + ('s' if p2 > 1 else '')}?|"
                         f"What about {'a whole number' if p2 == 0 else f'{p2} decimal place' + ('s' if p2 > 1 else '')}?>"),
            program=f"answer round({xs})" if p2 == 0 else f"answer round({xs}, {p2})", expect=v2,
            say=[f"Then it's {v2}.", f"{v2}.", f"That gives {v2}.", f"It rounds to {v2}."],
            follow=[fewer2] if p2 > 0 else [])

    def fewer2(r2):
        return Problem(
            ask=spin(r2, "<And to the nearest whole number?|And as a whole number?|What about a whole number?>"),
            program=f"answer round({xs})", expect=vnum(dec(x, 0)),
            say=[f"{vnum(dec(x, 0))}.", f"That's {vnum(dec(x, 0))}.", f"It rounds to {vnum(dec(x, 0))}."])
    return Problem(ask=ask, program=prog, expect=val, say=plain(val, f"{xs} rounds to {val}."),
                   follow=([fewer] if places > 0 else []) + ([tens] if x > 10 else []))


_STEPS = {  # verb (I form), how Veri writes it, the operand when it is shown in words
    "add": ("add {c}", "+"), "sub": ("subtract {c}", "-"), "mul": ("multiply it by {c}", "*"),
    "double": ("double it", "* 2"), "halve": ("halve it", "/ 2"), "div": ("divide it by {c}", "/"),
    "take": ("take away {c}", "-"),
}


def _chain(rng, start: int, n: int):
    """n steps applied to a start number, each kept whole: [(verb, veri), ...] and the value after each."""
    val, steps = F(start), []
    for _ in range(n):
        kinds = ["add", "sub", "mul", "double", "take"] + (["halve"] if val % 2 == 0 else []) + \
                (["div"] if any(val % d == 0 for d in range(3, 10)) and val else [])
        k = pick(rng, kinds)
        verb, op = _STEPS[k]
        if k == "div":
            c = pick(rng, [d for d in range(3, 10) if val % d == 0])
        else:
            c = rng.randint(2, 9) if k == "mul" else rng.randint(2, 40)
        veri = f"{op} {c}" if "{c}" in verb else op
        val = fev(f"({vnum(val)}) {veri}") if val >= 0 else fev(f"(0 - {vnum(-val)}) {veri}")
        steps.append((verb.format(c=c), veri))
    return steps, val


def _chain_prog(start, steps):
    e = str(start)
    for _, v in steps:
        e = f"({e}) {v}" if e != str(start) else f"{e} {v}"
    return e


@family("arithmetic", 2)
@leads
def words_sum(rng):
    if rng.random() < 0.6:
        start = rng.randint(2, 60)
        steps, val = _chain(rng, start, rng.randint(2, 3))
        e = _chain_prog(start, steps)
        w = Who(rng, ("I", "name"))
        verbs = [s for s, _ in steps]
        joined = lambda vs: ", ".join(vs[:-1]) + alt(rng, " <and then|then|and> ") + vs[-1]
        ask = spin(rng, pick(rng, [
            f"<Start with|Take|Begin with> {start}, {joined(verbs)}. <What do you get?|What's the result?|"
            f"Where do you end up?|What number do you have?>",
            f"{w.S} {w.v('think')} of {start}. {w.S} "
            f"{joined([w.v(v) for v in verbs])}. What {w.do} {w.s} <get|end up with>?",
            f"What do you get if you take {start} and {joined(verbs)}?",
            f"If you start at {start} and {joined(verbs)}, what number do you reach?",
            f"<Work out|Tell me> what you get when you <start with|take> {start} and {joined(verbs)}."]))
        prog = (f"answer {e}" if rng.random() < 0.5 else
                "let start = " + str(start) + "\n" + "\n".join(
                    f"let step{i + 1} = {'start' if i == 0 else f'step{i}'} {v}" for i, (_, v) in enumerate(steps[:-1]))
                + ("\n" if len(steps) > 1 else "") + f"answer {'start' if len(steps) == 1 else f'step{len(steps) - 1}'} {steps[-1][1]}")
        v = vnum(val)

        def again(r2):
            s2 = pick(r2, [x for x in range(2, 61) if x != start])
            v2 = s2
            for _, op in steps:
                v2 = fev(f"({vnum(v2)}) {op}") if v2 >= 0 else fev(f"(0 - {vnum(-v2)}) {op}")
            e2 = _chain_prog(s2, steps)
            return Problem(
                ask=spin(r2, f"<And if you start with {s2}?|What if the first number is {s2}?|Same steps, but from {s2}?|"
                             f"And starting from {s2} instead?>"),
                program=f"answer {e2}", expect=vnum(v2),
                say=[f"Then you end up with {vnum(v2)}.", f"From {s2} you get {vnum(v2)}.", f"{vnum(v2)}.",
                     f"That gives {vnum(v2)}."])
        return Problem(ask=ask, program=prog, expect=v,
                       say=plain(v, f"You end up with {v}.", f"You get to {v}."), follow=[again, _step(e, val)])
    a, b, c = rng.randint(2, 20), rng.randint(2, 20), rng.randint(2, 50)
    form = pick(rng, ["add", "sub", "summul", "more", "less"])
    if form == "add":
        e = f"{a} * {b} + {c}"
        ask = pick(rng, [f"Add {c} to {a} times {b}.", f"What do you get if you add {c} to {a} times {b}?",
                         f"Take {a} times {b} and add {c}. What is it?"])
    elif form == "sub":
        e = f"{a} * {b} - {c}"
        ask = pick(rng, [f"Subtract {c} from {a} times {b}.", f"What is {a} times {b}, minus {c}?",
                         f"Take {c} away from {a} times {b}. What's left?"])
    elif form == "summul":
        e = f"({a} + {b}) * {c}"
        ask = pick(rng, [f"Multiply the sum of {a} and {b} by {c}.", f"What do you get if you add {a} and {b}, "
                         f"then multiply by {c}?", f"Add {a} and {b} together and multiply the total by {c}."])
    elif form == "more":
        e = f"{a} * {b} + {c}"
        ask = pick(rng, [f"What is {c} more than {a} times {b}?", f"What number is {c} more than {a} lots of {b}?"])
    else:
        e = f"{a} * {b} - {c}"
        ask = pick(rng, [f"What is {c} less than {a} times {b}?", f"What number is {c} less than the product of "
                         f"{a} and {b}?"])
    ask = spin(rng, ask)
    v = vnum(fev(e))
    return Problem(ask=ask, program=f"answer {e}", expect=v, say=plain(v), follow=[_step(e, fev(e))])


@family("arithmetic", 2)
@leads
def temperature(rng):
    place = pick(rng, CITIES + ["the mountains", "our garden", "the village", "the desert"])
    where = place
    mode = pick(rng, ["drop", "drop", "rise", "range"])
    t = rng.randint(-15, 20)
    deg = lambda x: f"{x}°C"
    if mode == "range":
        lo = rng.randint(-25, 5)
        hi = lo + rng.randint(3, 30)
        val = hi - lo
        ask = spin(rng, pick(rng, [
            f"In {where} the high was {deg(hi)} and the low was {deg(lo)}. <How big was the difference?|"
            f"What was the difference between them?|How many degrees apart were they?>",
            f"What's the difference between {deg(hi)} and {deg(lo)}?",
            f"The low in {where} was {deg(lo)} and the high was {deg(hi)}. By how many degrees did it change?",
            f"How many degrees warmer is {deg(hi)} than {deg(lo)}?"]))
        prog = two_styles(rng, f"answer {hi} - ({lo})", f"let high = {hi}\nlet low = {lo}\nanswer high - low")
        say = [f"The difference is {val} degrees.", f"{val} degrees.", f"They're {val} degrees apart.",
               f"That's {an(val)} {val}-degree difference.", f"It changed by {val} degrees.", f"A gap of {val} degrees.",
               f"From {deg(lo)} up to {deg(hi)} is {val} degrees.", f"That's {val} degrees."]
        return Problem(ask=ask, program=prog, expect=str(val), say=say)
    d = rng.randint(3, 25)
    val = t - d if mode != "rise" else t + d
    when1, when2 = pick(rng, [("in the afternoon", "at night"), ("at noon", "by midnight"), ("in the evening", "by dawn"),
                              ("at sunset", "by morning")]) if mode == "drop" else \
        pick(rng, [("at dawn", "by noon"), ("in the morning", "by the afternoon"), ("at night", "by lunchtime")])
    verb = alt(rng, "<dropped|fallen|gone down>") if mode == "drop" else alt(rng, "<risen|gone up|climbed>")
    verb1 = alt(rng, "<drops|falls|goes down>") if mode == "drop" else alt(rng, "<rises|goes up|climbs>")
    ask = spin(rng, pick(rng, [
        f"In {where} it was {deg(t)} {when1}, and {when2} it had {verb} {d} degrees. What was the temperature {when2}?",
        f"The temperature in {where} is {deg(t)} {when1}. If it {verb1} by {d} degrees, what will it be?",
        f"What is the temperature after it {verb1} {d} degrees from {deg(t)}?",
        f"It's {deg(t)} {when1}. {cap(when2)} it has {verb} {d} degrees. How warm is it?",
        f"Start at {deg(t)} and the temperature {verb1} {d} degrees. Where does it end up?",
        f"A thermometer reads {deg(t)}, then {verb1} {d} degrees. What does it read?"]))
    sign = "-" if mode != "rise" else "+"
    prog = two_styles(rng, f"answer {t} {sign} {d}", f"let start = {t}\nanswer start {sign} {d}")

    def more(r2):
        e = r2.randint(2, 12)
        v2 = val - e
        return Problem(
            ask=spin(r2, f"<And if it drops another {e} degrees?|Then it falls {e} more degrees. What then?|"
                         f"What if it goes down a further {e}?|And after another {e}-degree drop?|Suppose it cools "
                         f"by {e} more. What's the reading?|How cold is it if it loses {e} more degrees?>"),
            program=f"answer {t} {sign} {d} - {e}", expect=str(v2),
            say=[f"Then it's {deg(v2)}.", f"{deg(v2)}.", f"It would be {deg(v2)}.", f"That takes it to {deg(v2)}."])

    def freeze(r2):
        return Problem(
            ask=spin(r2, "<Is that below freezing?|Is it below zero?|So is that under 0°C?|Is that colder than 0°C?|"
                         "Would water freeze at that temperature?|Does that count as freezing?>"),
            program=f"answer {t} {sign} {d} < 0", expect="true" if val < 0 else "false",
            say=(["Yes, it's below zero.", "Yes, it's below freezing.", "Yes.", "Yes, that's freezing."] if val < 0 else
                 ["No, it's not below zero.", "No, it's not below freezing.", "No.", "No, not freezing."]))
    return Problem(
        ask=ask, program=prog, expect=str(val),
        say=[f"It's {deg(val)}.", f"The temperature is {deg(val)}.", f"That's {val} degrees.", f"{deg(val)}.",
             f"It {'goes down' if mode == 'drop' else 'goes up'} to {deg(val)}.", f"It ends up at {deg(val)}.",
             f"It would read {deg(val)}.", f"So {deg(val)}."],
        follow=[more, freeze, lambda r2: (lambda e: Problem(
            ask=spin(r2, f"<And if it then warms up by {e} degrees?|Then it rises {e} degrees. What is it?|What if it "
                         f"climbs back up {e} degrees after that?>"),
            program=f"answer {t} {sign} {d} + {e}", expect=str(val + e),
            say=[f"Then it's {deg(val + e)}.", f"{deg(val + e)}.", f"It would be back up to {deg(val + e)}."]))(
            r2.randint(2, 15))],
    )


@family("arithmetic", 2)
@leads
def compare_numbers(rng):
    fr = rng.random() < 0.5
    if fr:
        while True:
            d1, d2 = rng.sample([2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], 2)
            x, y = F(rng.randint(1, d1 - 1), d1), F(rng.randint(1, d2 - 1), d2)
            if x != y:
                break
        sx, sy = _frac(x), _frac(y)
    else:
        while True:
            x = F(rng.randint(1, 999), pick(rng, [10, 100, 1000]))
            y = F(rng.randint(1, 999), pick(rng, [10, 100, 1000]))
            if x != y and abs(x - y) < 1:
                break
        sx, sy = vnum(x), vnum(y)
    if fr and rng.random() < 0.3:  # a fraction against a decimal
        y = dec(x + F(rng.choice([-1, 1]) * rng.randint(1, 30), 100), 2)
        if y <= 0 or y == x:
            y = x + F(1, 10)
        sy = vnum(y)
    big, small = (sx, sy) if x > y else (sy, sx)
    vb, vs = (x, y) if x > y else (y, x)
    w = Who(rng, ("I", "name"))
    kind = pick(rng, ["which", "which", "more", "less"])
    if kind == "which":
        thing = pick(rng, ["", "", f" of a cake", f" of a pizza", f" of a bottle"] if fr else
                     ["", "", " kg", " m", " km"])
        sxt, syt = f"{sx}{thing}", f"{sy}{thing}"
        adj = {" kg": "heavier", " m": "longer", " km": "longer"}.get(thing, pick(rng, ["bigger", "larger", "greater"]))
        ask = spin(rng, pick(rng, [
            f"Which is {adj}, {sxt} or {syt}?", f"Which is {adj}: {sxt} or {syt}?", f"{sxt} or {syt}: which is {adj}?",
            f"Of {sxt} and {syt}, which is {adj}?", f"Tell me which is {adj}, {sxt} or {syt}.",
            f"<Can|Could> you tell me which is {adj}, {sxt} or {syt}?", f"I can never tell. Is {sxt} or {syt} {adj}?",
            f"Between {sxt} and {syt}, which one is {adj}?", f"Which would be {adj}, {sxt} or {syt}?",
            f"{w.S} {w.v('have')} to pick the {adj} of {sxt} and {syt}. Which is it?"]))
        prog = two_styles(rng, f"answer {sx} > {sy}", f"answer max({sx}, {sy})")
        exp = ("true" if x > y else "false") if ">" in prog else vnum(vb)
        say = [f"{big}{thing} is {adj}.", f"{big}{thing} is the {adj} one.", f"{big}{thing}.",
               f"The {adj} one is {big}{thing}.", f"{small}{thing} is less, so {big}{thing}.",
               f"It's {big}{thing}.", f"{big}{thing} wins.", f"Go with {big}{thing}: it is {adj}."]
    else:
        more = kind == "more"
        rel = pick(rng, ["bigger than", "more than", "greater than", "larger than"]) if more else \
            pick(rng, ["smaller than", "less than"])
        ask = spin(rng, pick(rng, [
            f"Is {sx} {rel} {sy}?", f"Is {sx} really {rel} {sy}?", f"{w.S} {w.v('think')} {sx} is {rel} {sy}. "
            f"<Is that right?|{'Am I right?' if w.k == 'I' else f'Is {w.name} right?'}>",
            f"My friend says {sx} is {rel} {sy}. Is that true?", f"True or false: {sx} is {rel} {sy}.",
            f"Can you check if {sx} is {rel} {sy}?", f"Quick check: is {sx} {rel} {sy}?"]))
        prog = f"answer {sx} {'>' if more else '<'} {sy}"
        yes = (x > y) if more else (x < y)
        exp = "true" if yes else "false"
        say = ([f"Yes, {sx} is {rel} {sy}.", "Yes, that's right.", "Yes.", f"That's true: {big} is bigger.",
                "Correct.", f"Yes: {small} is the smaller one.", "It is, yes.", "Right."] if yes else
               [f"No, {sx} is not {rel} {sy}.", "No, it's the other way round.", "No.",
                f"That's false: {big} is bigger.", "Not quite.", f"No: {small} is the smaller one.",
                "It isn't, no.", "That's wrong."])

    def by_how_much(r2):
        diff = vb - vs
        return Problem(
            ask=spin(r2, "<By how much?|How much bigger is the bigger one?|What's the difference between them?|"
                         "And by how much do they differ?|How far apart are they?>"),
            program=f"answer {big} - {small}", expect=vnum(diff),
            say=[f"By {vnum(diff)}.", f"The difference is {vnum(diff)}.", f"They are {vnum(diff)} apart.", f"{vnum(diff)}."])

    def third_one(r2):
        z = (vb + vs) / 2 if r2.random() < 0.5 else vb + F(1, 4)
        sz = vnum(z) if "/" not in vnum(z) else _frac(z)
        top = z > vb
        return Problem(
            ask=spin(r2, f"<And is {sz} bigger than both?|What about {sz}: is it bigger than both of them?|"
                         f"Is {sz} larger than either?|Does {sz} beat both of them?>"),
            program=f"answer {sz} > max({sx}, {sy})", expect="true" if top else "false",
            say=([f"Yes, {sz} is bigger than both.", "Yes, it beats both.", "Yes."] if top else
                 [f"No, {sz} is not bigger than {big}.", "No, it isn't.", "No."]))

    def as_decimals(r2):
        return Problem(
            ask=spin(r2, "<What are they as decimals, to 2 places?|Can you write both as decimals to 2 places?|"
                         "And as decimals, rounded to 2 places?>"),
            program=f"answer [round({sx}, 2), round({sy}, 2)]", expect=f"[{vnum(dec(x, 2))}, {vnum(dec(y, 2))}]",
            say=[f"{vnum(dec(x, 2))} and {vnum(dec(y, 2))}.", f"About {vnum(dec(x, 2))} and {vnum(dec(y, 2))}.",
                 f"They're {vnum(dec(x, 2))} and {vnum(dec(y, 2))}."])
    return Problem(ask=ask, program=prog, expect=exp, say=say,
                   follow=[by_how_much, third_one] + ([as_decimals] if fr else []))


@family("arithmetic", 2)
@leads
def percent_change(rng):
    what = pick(rng, [("price", "$", "a jacket"), ("rent", "$", "a flat"), ("salary", "$", "a job"),
                      ("population", "", "a town"), ("number of members", "", "a club"), ("price", "$", "a bike"),
                      ("weekly visitors", "", "a museum"), ("bill", "$", "a phone plan")])
    noun, cur, obj = what
    up = rng.random() < 0.5
    p = pick(rng, [5, 8, 10, 12, 15, 20, 25, 30, 40, 50])
    n = pick(rng, [rng.randint(2, 60) * 10, rng.randint(1, 40) * 25, rng.randint(1, 20) * 100])
    new = n * (100 + p) / F(100) if up else n * (100 - p) / F(100)
    amt = lambda x: money(x) if cur else vnum(x)
    sgn = "+" if up else "-"
    dir_ = alt(rng, "<goes up|rises|increases>") if up else alt(rng, "<goes down|falls|drops|decreases>")
    dir2 = "increase" if up else "decrease"
    w = Who(rng, ("I", "we"))
    whose = (f"<the {noun} of {obj}|{w.p} {noun}>" if noun in ("rent", "salary", "bill") else f"the {noun} of {obj}")
    if rng.random() < 0.3:  # the old and new value: find the percent
        ask = tell(rng, [f"{whose} went from {amt(n)} to {amt(new)}"],
                   f"<By what percent did it {'rise' if up else 'fall'}?|What percentage {dir2} is that?|What was the "
                   f"percent {dir2}?|By how many percent did it change?>", f"the percentage {dir2}", qe_first=True,
                   cond=[
            f"The {noun} of {obj} went from {amt(n)} to {amt(new)}. By what percent did it {'rise' if up else 'fall'}?",
            f"What is the percent {dir2} from {amt(n)} to {amt(new)}?",
            f"{amt(n)} became {amt(new)}. What percentage {dir2} is that?",
            f"If the {noun} of {obj} changed from {amt(n)} to {amt(new)}, what was the percentage {dir2}?"])
        diff = f"{vnum(new)} - {n}" if up else f"{n} - {vnum(new)}"
        prog = two_styles(rng, f"answer ({diff}) / {n} * 100",
                          f"let before = {n}\nlet after = {vnum(new)}\nanswer ({'after - before' if up else 'before - after'}) / before * 100")
        return Problem(ask=ask, program=prog, expect=str(p),
                       say=[f"It {'rose' if up else 'fell'} by {p}%.", f"That's {an(p)} {p}% {dir2}.", f"{p}%.",
                            f"{an(p).capitalize()} {p} percent {dir2}.", f"It changed by {p}%.", f"It's {p}%.",
                            f"{p}% {'up' if up else 'down'}.", f"That works out to {p}%."])
    facts = pick(rng, [[f"{whose} is {amt(n)}", f"it {'goes up' if up else 'goes down'} by {p}%"],
                       [f"{whose} was {amt(n)}", f"it {'went up' if up else 'went down'} by {p}%"]])
    ask = tell(rng, facts, f"<What is the new {noun}?|What is it after the change?|Where does it end up?|"
                           f"What does it come to after that?>", f"the new {noun}", qe_first=True, shuffle=False, cond=[
        f"The {noun} of {obj} is {amt(n)}. If it {dir_} by {p}%, what is the new {noun}?",
        f"{amt(n)} {'increased' if up else 'decreased'} by {p}% is how much?",
        f"What is {amt(n)} after {an(p)} {p}% {dir2}?",
        f"<Work out|Calculate> {amt(n)} with {an(p)} {p}% {dir2}.",
        f"{cap(an(p))} {p}% {dir2} on {amt(n)}: what do you get?",
        f"The {noun} of {obj} was {amt(n)} and then {'went up' if up else 'went down'} {p}%. What is it after that?",
        f"If the {noun} {dir_} {p}% from {amt(n)}, where does it end up?"])
    prog = two_styles(rng, f"answer {n} {sgn} {p}% * {n}", f"let {ident(noun.split()[-1])} = {n}\n"
                                                       f"answer {ident(noun.split()[-1])} {sgn} {p}% * {ident(noun.split()[-1])}")
    v = amt(new)

    def again(r2):
        up2 = r2.random() < 0.5
        q = pick(r2, [5, 10, 20, 25, 50])
        after = new * (100 + q) / F(100) if up2 else new * (100 - q) / F(100)
        s2 = "+" if up2 else "-"

        def compare(r3):
            return Problem(
                ask=spin(r3, f"<Is that more or less than the original {amt(n)}?|So is it back above {amt(n)}?|"
                             f"Is it higher than where it started?>"),
                program=f"let after = ({n} {sgn} {p}% * {n}) {s2} {q}% * ({n} {sgn} {p}% * {n})\nanswer after > {n}",
                expect="true" if after > n else "false",
                say=([f"Yes, it's more than {amt(n)}.", "Yes, it's higher.", "Yes, it ends up above the start."]
                     if after > n else
                     [f"No, it's less than {amt(n)}." if after < n else "No, it's exactly back where it started.",
                      "No, it's not higher.", "No."]))
        last, shown = f"first {s2} {q}% * first", after
        if cur and dec(after, 2) != after:  # an amount of money is said to the cent: the program rounds it
            last, shown = f"round({last}, 2)", dec(after, 2)
        return Problem(
            ask=spin(r2, f"<And if it then {'goes up' if up2 else 'goes down'} by {q}%?|What if after that it "
                         f"{'rises' if up2 else 'falls'} {q}%?|Then {an(q)} {q}% {'increase' if up2 else 'decrease'} on top. "
                         f"What is it then?>"),
            program=f"let first = {n} {sgn} {p}% * {n}\nanswer {last}", expect=vnum(shown),
            say=[f"Then it's {amt(shown)}.", f"{amt(shown)}.", f"It would be {amt(shown)}.", f"That makes {amt(shown)}."],
            follow=[compare])

    def change(r2):
        c = n * p / F(100)
        return Problem(
            ask=spin(r2, f"<And how much is the {dir2} itself?|By how much did it change?|What is the {dir2} in "
                         f"{'dollars' if cur else 'numbers'}?|How big is the change?>"),
            program=f"answer {p}% * {n}", expect=vnum(c),
            say=[f"The {dir2} is {amt(c)}.", f"{amt(c)}.", f"It changed by {amt(c)}.", f"That's {amt(c)}."])
    return Problem(
        ask=ask, program=prog, expect=vnum(new),
        say=[f"The new figure is {v}.", f"It becomes {v}.", f"That's {v}.", f"{v}.", f"It ends up at {v}.",
             f"After the {dir2} it's {v}.", f"You get {v}.", f"It would be {v}."],
        follow=[again, change],
        clarify=(spin(rng, f"{cap(alt(rng, whose))} is {amt(n)} and it {'goes up' if up else 'goes down'} by a percentage. "
                           f"What's the new {noun}?"),
                 spin(rng, f"<By what percent|By how many percent|How big is the {dir2}, in percent>?"),
                 spin(rng, f"<By {p}%.|{p}%.|It's {p} percent.>")),
    )


_RATIO = [("boys", "girls", "a class has {a} boys and {b} girls", "what fraction of the class are boys"),
          ("red", "blue", "a bag holds {a} red marbles and {b} blue ones", "what fraction of the marbles are red"),
          ("cats", "dogs", "a shelter has {a} cats and {b} dogs", "what fraction of the animals are cats"),
          ("flour", "sugar", "a recipe uses {a} g of flour and {b} g of sugar", "what fraction of the mix is flour"),
          ("adults", "children", "{a} adults and {b} children came to a show", "what fraction of the audience were adults"),
          ("wins", "losses", "a team has {a} wins and {b} losses", "what fraction of the games were wins"),
          ("tea", "coffee", "at the office {a} people drink tea and {b} drink coffee",
           "what fraction of the drinkers have tea")]


@family("arithmetic", 2)
@leads
def simplify(rng):
    while True:
        k = rng.randint(2, 15)
        x, y = rng.randint(1, 12), rng.randint(1, 12)
        from math import gcd
        if gcd(x, y) == 1 and x != y and y > 1:
            break
    a, b = x * k, y * k
    if rng.random() < 0.45:
        top, bot = (a, b)
        ask = spin(rng, pick(rng, [
            f"Simplify {top}/{bot}<.|, please.>", f"What is {top}/{bot} in its simplest form?",
            f"Reduce the fraction {top}/{bot}.", f"Write {top}/{bot} in lowest terms.",
            f"<Can|Could> you simplify the fraction {top}/{bot}?", f"What's {top}/{bot} as simply as possible?",
            f"How does {top}/{bot} simplify?", f"What does {top}/{bot} reduce to?",
            f"I have the fraction {top}/{bot}. What is it in lowest terms?", f"Put {top}/{bot} in its simplest form.",
            f"If you simplify {top}/{bot}, what do you get?", f"Tell me {top}/{bot} in its simplest form.",
            f"My homework says to simplify {top}/{bot}. What's the answer?", f"Cancel down {top}/{bot}."]))
        prog = (f"let common = gcd({top}, {bot})\nanswer (numerator: {top} / common, denominator: {bot} / common)")
        exp = f"(numerator: {x}, denominator: {y})"
        say = [f"{top}/{bot} simplifies to {x}/{y}.", f"It's {x}/{y}.", f"{x}/{y}.", f"In lowest terms that's {x}/{y}.",
               f"Divide top and bottom by the same number and you get {x}/{y}.", f"The simplest form is {x}/{y}.", f"That reduces to {x}/{y}.",
               f"You get {x}/{y}."]
        follow = [lambda r2: Problem(
            ask=spin(r2, f"<What did you divide by?|What's the biggest number that divides both?|"
                         f"And the greatest common divisor of {top} and {bot}?>"),
            program=f"answer gcd({top}, {bot})", expect=str(k),
            say=[f"{k}.", f"Both divide by {k}.", f"The greatest common divisor is {k}.", f"By {k}."])]
        if dec(F(x, y), 2) == F(x, y):
            follow.append(lambda r2: Problem(
                ask=spin(r2, "<And as a decimal?|What's that as a decimal?|How would you write it as a decimal?>"),
                program=f"answer {top} / {bot}", expect=vnum(F(x, y)),
                say=[f"It's {vnum(F(x, y))}.", f"{vnum(F(x, y))}.", f"As a decimal, {vnum(F(x, y))}."]))
        return Problem(ask=ask, program=prog, expect=exp, say=say, follow=follow)
    first, second, story, share = pick(rng, _RATIO)
    st = story.format(a=a, b=b)
    if rng.random() < 0.6:
        f1, f2 = first, second
        ask = tell(rng, [st], f"<What is the ratio of {first} to {second} in its simplest form?|What's the ratio of "
                              f"{first} to {second}, simplified?|Give the ratio of {first} to {second} in lowest terms.>",
                   f"the ratio of {first} to {second} in its simplest form", qe_first=True,
                   cond=[f"If {st}, what's the ratio of {first} to {second}, simplified?"])
        q2 = f"<And {share}?|What fraction {share[5:]}?|So {share}?>"
    else:
        f1, f2 = "first", "second"
        ask = spin(rng, pick(rng, [
            f"<Simplify|Reduce> the ratio {a}:{b}<.|, please.>", f"What is {a}:{b} in its simplest form?",
            f"Write the ratio {a} to {b} as simply as possible.", f"<Can|Could> you simplify the ratio {a}:{b}?",
            f"What does the ratio {a}:{b} simplify to?", f"How do you write {a}:{b} in lowest terms?",
            f"I have a ratio of {a} to {b}. What is it in simplest form?"]))
        q2 = "<And what fraction of the total is the first part?|What share of the whole is the first part?>"
    prog = (f"let common = gcd({a}, {b})\nanswer ({f1}: {a} / common, {f2}: {b} / common)")
    exp = f"({f1}: {x}, {f2}: {y})"
    say = [f"The ratio is {x}:{y}.", f"It's {x}:{y}.", f"{x} to {y}.", f"{x}:{y} in simplest form.",
           f"That simplifies to {x}:{y}.", f"In its simplest form it is {x}:{y}.", f"You get {x}:{y}.", f"{x}:{y}.",
           f"It comes down to {x} to {y}."]
    total = a + b
    follow = [lambda r2: Problem(
        ask=spin(r2, q2), program=f"answer {a} / ({a} + {b})", expect=vnum(F(a, total)),
        say=[f"{vnum(F(a, total))} of the total.", f"That's {vnum(F(a, total))}.", f"{vnum(F(a, total))}.",
             f"The share is {vnum(F(a, total))}."]),
        lambda r2: Problem(
            ask=spin(r2, f"<What number did you divide both by?|What's the biggest number that divides {a} and {b}?|"
                         f"And the greatest common divisor of {a} and {b}?>"),
            program=f"answer gcd({a}, {b})", expect=str(k),
            say=[f"{k}.", f"Both divide by {k}.", f"The greatest common divisor is {k}.", f"By {k}."])]
    return Problem(ask=ask, program=prog, expect=exp, say=say, follow=follow)


@family("arithmetic", 2)
@leads
def decimals(rng):
    op = pick(rng, "+-*+-")
    places = lambda: pick(rng, [1, 2, 2, 3])
    a = F(rng.randint(1, 9999), 10 ** places())
    b = F(rng.randint(1, 999), 10 ** places())
    if op == "*":
        a, b = F(rng.randint(1, 99), pick(rng, [10, 100])), F(rng.randint(2, 99), pick(rng, [1, 10]))
    sa, sb = vnum(a), vnum(b)
    val = {"+": a + b, "-": a - b, "*": a * b}[op]
    e = f"{sa} {op} {sb}" if rng.random() < 0.6 else f"{sa} {pick(rng, _WORDS[op])} {sb}"
    v = vnum(val)
    special = {"+": [f"Add {sa} and {sb}.", f"What do {sa} and {sb} add up to?", f"What is {sa} plus {sb}?"],
               "-": [f"Subtract {sb} from {sa}.", f"What's {sa} take away {sb}?",
                     f"How much bigger is {sa} than {sb}?" if a > b else f"What is {sa} minus {sb}?"],
               "*": [f"Multiply {sa} by {sb}.", f"What is {sa} times {sb}?"]}[op]
    ask = spin(rng, pick(rng, special)) if rng.random() < 0.3 else ask_expr(rng, e)
    expr = f"{sa} {op} {sb}"
    follow = [_step(expr, val, whole=False)]
    if "." in v and len(v.split(".")[1]) >= 2:
        follow.append(lambda r2: Problem(
            ask=spin(r2, "<And rounded to 1 decimal place?|Round that to 1 decimal place.|What is it to 1 decimal place?>"),
            program=f"answer round({expr}, 1)", expect=vnum(dec(val, 1)),
            say=[f"{vnum(dec(val, 1))}.", f"That's {vnum(dec(val, 1))}.", f"It rounds to {vnum(dec(val, 1))}."]))
    return Problem(ask=ask, program=f"answer {expr}", expect=v, say=plain(v), follow=follow)


# ------------------------------------------------------------------------------------------------- ages

@family("ages", 3)
@leads
def age_at_birth(rng):
    a, b = people(rng, 2)
    x = rng.randint(3, 45)
    y = x + rng.randint(1, 14)
    va, vb = ident(a), ident(b)
    me = rng.random() < 0.3
    rel = pick(rng, ["sister", "brother", "cousin", "friend"]) if me else ""
    A, am, aw = ("I", "am", "I was") if me else (a, "is", f"{a} was")
    vA = "me" if me else va
    B = f"my {rel} {b}" if me else b
    factsA, factsB = f"{A} {am} {x}", f"{B} is {y}"
    facts = spin(rng, pick(rng, [f"{factsA} and {B} is {y}", f"{factsB} and {A} {am} {x}",
                                 f"{factsA}<| years old>. {B[:1].upper() + B[1:]} is {y}"]))
    born = f"{aw} born"
    q = spin(rng, pick(rng, [f"How old was {b} when {born}?", f"What age was {b} when {born}?",
                             f"How old was {b} at the time {born}?", f"When {born}, how old was {b}?",
                             f"What was {b}'s age when {born}?", f"How many years old was {b} when {born}?",
                             f"At the time {born}, what age was {b}?"]))
    ask = spin(rng, pick(rng, [
        f"{facts}. {q}", f"{facts}. {q}",
        f"If {A} {am} {x} and {B} is {y}, how old was {b} when {born}?",
        f"{q} {facts}.",
        f"<Work out|Tell me> how old {b} was when {born}. {facts}."]))
    you = "you were" if me else f"{a} was"
    prog = f"let {vA} = {x}\nlet {vb} = {y}\nanswer {vb} - {vA}" if rng.random() < 0.6 else f"answer {y} - {x}"
    d = y - x

    def revised_age(r2):
        age = y + r2.randint(1, 5)
        return Problem(ask=[f"I meant {b} is {age}, not {y}.", f"The older one is {age}, not {y}."],
                       program=f"answer {age} - {x}", expect=str(age-x),
                       say=[f"{b} was {age-x} when {you} born.", f"The age gap is {plural(age-x, 'year')}."])

    def other_age(r2):
        x2 = pick(r2, [n for n in range(max(1, x - 6), x + 7) if n not in (x, y) and n < y])
        return Problem(
            ask=spin(r2, f"<And if {A} {'were' if me else 'were'} {x2}?|What if {A} {am} {x2} instead?|"
                         f"Say {A} {'was' if me else 'was'} {x2}, not {x}. Then?|And with {A} at {x2}?>"),
            program=f"let {vA} = {x2}\nlet {vb} = {y}\nanswer {vb} - {vA}", expect=str(y - x2),
            say=[f"Then {b} was {y - x2} when {you} born.", f"In that case {b} was {y - x2}.", f"{y - x2}.",
                 f"Then {b} would have been {y - x2}."])

    def later(r2):
        n = r2.randint(2, 30)
        both = "we" if me else "they"

        def combined(r3):
            return Problem(
                ask=spin(r3, "<And together?|What do those ages add up to?|And their combined age then?>"),
                program=f"answer ({x} + {n}) + ({y} + {n})", expect=str(x + y + 2 * n),
                say=[f"Together {x + y + 2 * n}.", f"{x + y + 2 * n}.", f"They add up to {x + y + 2 * n}."])
        return Problem(
            ask=spin(r2, f"<How old will {both} both be in {n} years?|And {'our' if me else 'their'} ages {n} years from now?|"
                         f"What ages will {both} be in {n} years?>"),
            program=f"answer ({vA}: {x} + {n}, {vb}: {y} + {n})", expect=f"({vA}: {x + n}, {vb}: {y + n})",
            say=[f"In {n} years {'you' if me else a} will be {x + n} and {b} will be {y + n}.",
                 f"{x + n} and {y + n}.", f"{b} will be {y + n}, and {'you' if me else a} {x + n}."],
            follow=[combined])

    def when_b(r2):
        z = r2.randint(x + 1, x + 40)
        return Problem(
            ask=spin(r2, f"<And how old will {b} be when {A} {am} {z}?|When {A} {'turn' if me else 'turns'} {z}, "
                         f"how old will {b} be?|What age is {b} when {A} {'reach' if me else 'reaches'} {z}?>"),
            program=f"answer {z} + ({y} - {x})", expect=str(z + d),
            say=[f"{b} will be {z + d}.", f"{z + d}.", f"Then {b} is {z + d}.", f"{b} will be {z + d} by then."])
    return Problem(
        ask=ask, program=prog, expect=str(d),
        say=[f"{b} was {d} when {you} born.", f"{b} was {plural(d, 'year')} old when {you} born.", f"{b} was {d}.",
             f"{d}.", f"{plural(d, 'year')} old.", f"{b} was {d} at the time.", f"Just {d}: that's the age gap.",
             f"The gap is {plural(d, 'year')}, so {d}.", f"At the time {b} was {d}.",
             f"{b} had already turned {d}.", f"{b} was {d} by then."],
        follow=[other_age, later, when_b], keep=["born"],
        correct=revised_age,
        clarify=(f"{factsA}. How old was {b} when {born}?", spin(rng, f"<How old is {b}?|And {b}'s age?|What age is {b}?>"),
                 spin(rng, f"<{b} is {y}.|{y}.|{b}'s {y}.>")),
    )


@family("ages", 2)
@leads
def age_in_years(rng):
    w = Who(rng, ("I", "name", "name"))
    x, n = rng.randint(4, 60), rng.randint(2, 35)
    old = f"<{x}|{x} years old>"
    back = rng.random() < 0.4 and x > 5
    ro = "you" if w.k == "I" else w.name
    if back:
        n = rng.randint(2, x - 2)
        q = spin(rng, pick(rng, [f"How old was {w.s} {n} years ago?", f"What age was {w.s} {n} years ago?",
                                 f"How old {w.was} {w.s} {n} years back?"]))
        ask = spin(rng, pick(rng, [f"{w.S} {w.be} {old}. {q}", f"If {w.s} {w.be} {old}, how old was {w.s} {n} years ago?",
                                   f"{q} {w.S} {w.be} {old}.", f"<Work out|Tell me> how old {w.s} was {n} years ago: "
                                   f"{w.s} {w.be} {old}."]))
        v = x - n

        def more_back(r2):
            m = pick(r2, [k for k in range(2, x) if k != n])
            return Problem(
                ask=spin(r2, f"<And {m} years ago?|What about {m} years ago?|And how old {w.was} {w.s} {m} years ago?>"),
                program=f"answer {x} - {m}", expect=str(x - m),
                say=[f"{w.R} {w.rwas} {x - m}.", f"{x - m}.", f"{w.R} {w.rwas} {x - m} then."])
        return Problem(
            ask=ask, program=two_styles(rng, f"answer {x} - {n}", f"let age = {x}\nanswer age - {n}"), expect=str(v),
            say=[f"{w.R} {w.rwas} {v}.", f"{n} years ago {w.r} {w.rwas} {v}.", f"{v}.", f"{w.R} {w.rwas} {v} then.",
                 f"That makes {ro} {v} back then.", f"{plural(v, 'year')} old.", f"Back then: {v}.",
                 f"{w.R} {w.rwas} just {v}."],
            follow=[more_back])
    q = spin(rng, pick(rng, [f"How old will {w.s} be in {n} years?", f"What age will {w.s} be in {n} years?",
                             f"How old will {w.s} be {n} years from now?", f"In {n} years, how old will {w.s} be?"]))
    ask = spin(rng, pick(rng, [f"{w.S} {w.be} {old}. {q}", f"If {w.s} {w.be} {old}, how old will {w.s} be in {n} years?",
                               f"{q} {w.S} {w.be} {old}.", f"<Work out|Tell me> how old {w.s} will be in {n} years. "
                               f"{w.S} {w.be} {old}.", f"{w.S} {w.be} {old} this year. What age will {w.s} be in {n} years?",
                               f"In {n} years, what age will {w.s} be if {w.s} {w.be} {old}?",
                               f"Add {n} years to {w.p} age of {x}. How old is that?",
                               f"{w.S} just turned {x}. How old will {w.s} be {n} years from now?"]))
    v = x + n

    def other(r2):
        m = pick(r2, [k for k in range(2, 50) if k != n])
        return Problem(
            ask=spin(r2, f"<And in {m} years?|What about {m} years from now?|And {m} years on?|How about in {m} years?>"),
            program=f"answer {x} + {m}", expect=str(x + m),
            say=[f"Then {w.r} will be {x + m}.", f"{x + m}.", f"{w.R} will be {x + m}.", f"In {m} years, {x + m}."])

    def until(r2):
        t = pick(r2, [k for k in (18, 21, 30, 40, 50, 60, 65, 70, 80, 90, 100) if k > x])
        return Problem(
            ask=spin(r2, f"<And how many years until {w.s} {w.be} {t}?|How long until {w.s} {w.v('turn')} {t}?|"
                         f"In how many years will {w.s} be {t}?>"),
            program=f"answer {t} - {x}", expect=str(t - x),
            say=[f"{plural(t - x, 'year')}.", f"In {plural(t - x, 'year')}.", f"That's {t - x} years away.",
                 f"{t - x} more years."])
    return Problem(
        ask=ask, program=two_styles(rng, f"answer {x} + {n}", f"let age = {x}\nanswer age + {n}"), expect=str(v),
        say=[f"{w.R} will be {v}.", f"In {n} years {w.r} will be {v}.", f"{v}.", f"{w.R} will be {v} by then.",
             f"That makes {ro} {v}.", f"{plural(v, 'year')} old.", f"{v} years old.", f"{w.R} will have turned {v}."],
        follow=[other, until],
    )


@family("ages", 2)
@leads
def born_in(rng):
    w = Who(rng, ("I", "name"))
    born, year = rng.randint(1940, 2015), rng.randint(2020, 2060)
    q = pick(rng, [f"How old {w.do} {w.s} turn in {year}?", f"What age {w.do} {w.s} reach in {year}?",
                   f"How old will {w.s} be on {w.p} birthday in {year}?", f"What age will {w.s} turn in {year}?",
                   f"How old will {w.s} be in {year}?", f"In {year}, what age will {w.s} be?"])
    ask = tell(rng, [f"{w.s} {w.was} born <in|back in> {born}"], q,
               f"<how old {w.s} will be in {year}|what age {w.s} {w.v('reach')} in {year}|how old {w.s} {w.v('turn')} "
               f"in {year}>", qf=q, qe_first=True,
               cond=[f"If {w.s} {w.was} born in {born}, what age {w.do} {w.s} reach in {year}?",
                     f"{w.S} {w.was} born in {born}, so how old will {w.s} be in {year}?"])
    v = year - born
    ro = "you" if w.k == "I" else w.name
    return Problem(
        ask=ask, program=two_styles(rng, f"answer {year} - {born}", f"let born = {born}\nanswer {year} - born"),
        expect=str(v),
        say=[f"{w.R} {w.v('turn')} {v} in {year}.", f"{w.R} will be {v}.", f"{v}.", f"{v} years old.",
             f"In {year} {w.r} {w.v('turn')} {v}.", f"That makes {ro} {v}.", f"{w.R} {w.v('reach')} {v}.",
             f"{year} minus {born} is {v}."],
        follow=[lambda r2: (lambda t: Problem(
            ask=spin(r2, f"<In which year {w.do} {w.s} turn {t}?|And when {w.do} {w.s} turn {t}?|"
                         f"What year will {w.s} be {t}?|And the year {w.s} {w.v('reach')} {t}?>"),
            program=f"let born = {born}\nanswer born + {t}", expect=str(born + t),
            say=[f"{w.R} {w.v('turn')} {t} in {born + t}.", f"That's in {born + t}.", f"In {born + t}.",
                 f"{born + t}."]))(pick(r2, [18, 21, 30, 40, 50, 65, 80, 100])),
                lambda r2: (lambda y2: Problem(
                    ask=spin(r2, f"<And how old {w.was} {w.s} in {y2}?|What age {w.was} {w.s} in {y2}?|"
                                 f"And in {y2}, how old?>"),
                    program=f"answer {y2} - {born}", expect=str(y2 - born),
                    say=[f"{w.R} {w.rwas} {y2 - born} in {y2}.", f"{y2 - born}.", f"{w.R} {w.rwas} {y2 - born}."]))(
                    r2.randint(born + 1, min(2019, born + 70)))],
    )


@family("ages", 2)
@leads
def times_as_old(rng):
    a, b = people(rng, 2)
    k = rng.randint(2, 5)
    young = rng.randint(3, 14)
    old = k * young
    k2 = pick(rng, [j for j in range(2, k)] or [2]) if k > 2 else None
    va, vb = ident(a), ident(b)
    if k2 is not None and (old - k2 * young) % (k2 - 1) == 0:
        n = (old - k2 * young) // (k2 - 1)
        q = (f"<In how many years will {a} be {k2} times as old as {b}?|How many years until {a} is {k2} times {b}'s "
             f"age?|When will {a} be exactly {k2} times as old as {b}?|After how many years is {a} {k2} times as old "
             f"as {b}?>")
        ask = tell(rng, [f"{a} is {old}<| years old>", f"{b} is {young}<| years old>"], q,
                   f"<in how many years|how many years from now> {a} will be {k2} times as old as {b}", qf=q,
                   qe_first=True, cond=[
            f"In how many years will {a} be {k2} times as old as {b}, if {a} is {old} and {b} is {young}?",
            f"If {a} is {old} and {b} is {young}, when will {a} be exactly {k2} times as old as {b}?"])
        return Problem(
            ask=ask, program=f"answer solve {old} + n = {k2} * ({young} + n) for n", expect=f"n = {n}",
            say=[f"In {plural(n, 'year')}, {a} will be {k2} times as old as {b}.",
                 f"That happens in {plural(n, 'year')}.", f"In {plural(n, 'year')}.", f"{plural(n, 'year')} from now.",
                 f"After {plural(n, 'year')}, {a} is {k2} times as old.", f"{n} years."],
            follow=[lambda r2: (lambda m: Problem(
                ask=spin(r2, f"<How old will they be in {m} years?|And their ages in {m} years?|"
                             f"What will each be in {m} years?>"),
                program=f"answer ({va}: {old} + {m}, {vb}: {young} + {m})", expect=f"({va}: {old + m}, {vb}: {young + m})",
                say=[f"{a} will be {old + m} and {b} {young + m}.", f"{old + m} and {young + m}."]))(r2.randint(2, 20)),
                lambda r2: Problem(
                    ask=spin(r2, f"<How many years older is {a}?|What's the gap between them?|And the age difference?>"),
                    program=f"answer {old} - {young}", expect=str(old - young),
                    say=[f"{a} is {old - young} years older.", f"{old - young} years.", f"The gap is {old - young}."])],
        )
    total = old + young
    ask = tell(rng, [f"<{a} is {k} times as old as {b}|{a}'s age is {k} times {b}'s>",
                     f"<together they are {total}|their ages add up to {total}|the two ages add up to {total}>"],
               "<How old is each?|What are their ages?|How old are they?|How old is each of them?|What is each one's age?>",
               f"<how old {a} and {b} are|the ages of {a} and {b}>", qf=f"<How old are {a} and {b}?|What are the ages "
               f"of {a} and {b}?>", qe_first=True, shuffle=False, cond=[
        f"Together {a} and {b} are {total} years old. {a} is {k} times as old as {b}. What are their ages?",
        f"If {a} is {k} times as old as {b} and their ages add up to {total}, how old are they?"])
    return Problem(
        ask=ask, program=f"answer find {va}, {vb} in 1..{total}\n  where {va} = {k} * {vb}\n    and {va} + {vb} = {total}",
        expect=f"{va} = {old}, {vb} = {young}",
        say=[f"{a} is {old} and {b} is {young}.", f"{b} is {young}, so {a} is {old}.", f"{old} and {young}.",
             f"{a} must be {old}, which makes {b} {young}.",
             f"{a}: {old}, {b}: {young}.", f"{b} is {young} and {a} is {k} times that, {old}.",
             f"They're {old} and {young}.", f"{a} is {old}; {b} is {young}.", f"The ages are {old} and {young}."],
        keep=["times"],
        follow=[lambda r2: Problem(
            ask=spin(r2, f"<How many years older is {a}?|What's the gap between them?|And the age difference?>"),
            program=f"answer {old} - {young}", expect=str(old - young),
            say=[f"{a} is {old - young} years older.", f"{old - young} years.", f"The gap is {old - young}."]),
                lambda r2: (lambda m: Problem(
                    ask=spin(r2, f"<And what will their ages add up to in {m} years?|What's their total age {m} years "
                                 f"from now?|In {m} years, how old will they be together?>"),
                    program=f"answer {total} + {m} + {m}", expect=str(total + 2 * m),
                    say=[f"{total + 2 * m}.", f"Together they'll be {total + 2 * m}.", f"It will be {total + 2 * m}."]))(
                    r2.randint(2, 20))],
    )


@family("ages", 1)
@leads
def age_sum_gap(rng):
    a, b = people(rng, 2)
    y, gap = rng.randint(4, 40), rng.randint(1, 12)
    total = 2 * y + gap
    va, vb = ident(a), ident(b)
    yrs = plural(gap, "year")
    ask = tell(rng, [f"<{a} is {yrs} older than {b}|{b} is {yrs} younger than {a}>",
                     f"<their ages add up to {total}|together they are {total}|the two of them are {total} altogether|"
                     f"their combined age is {total}>"],
               "<How old are they?|How old is each of them?|What are their ages?|What age is each?|How old is each?>",
               f"<how old {a} and {b} are|the ages of {a} and {b}>", qf=f"<How old are {a} and {b}?|What are the ages "
               f"of {a} and {b}?>", qe_first=True, shuffle=False, cond=[
        f"If {a} is {yrs} older than {b} and together they are {total}, what are their ages?",
        f"How old are {a} and {b}, if their ages add up to {total} and {a} is {yrs} older?",
        f"The ages of {a} and {b} add up to {total}, and {a} is {yrs} older. How old is each of them?"])
    return Problem(
        ask=ask, program=f"answer solve [{va} = {vb} + {gap}, {va} + {vb} = {total}] for [{va}, {vb}]",
        expect=f"{va} = {y + gap}, {vb} = {y}",
        say=[f"{a} is {y + gap} and {b} is {y}.", f"{b} is {y} and {a} is {y + gap}.", f"{y + gap} and {y}.",
             f"{a}: {y + gap}, {b}: {y}.", f"They're {y + gap} and {y}.", f"{b} is {y}, so {a} is {y + gap}.",
             f"The ages are {y + gap} and {y}.", f"{a} is {y + gap}; {b} is {y}.",
             f"So {b} must be {y}, which makes {a} {y + gap}.", f"{a} is the older one at {y + gap}, and {b} is {y}.",
             f"Their ages are {y + gap} for {a} and {y} for {b}."],
        keep=["older"],
        follow=[lambda r2: (lambda n: Problem(
            ask=spin(r2, f"<What will their ages add up to in {n} years?|And their total age {n} years from now?|"
                         f"In {n} years, what's their combined age?>"),
            program=f"answer {total} + {n} + {n}", expect=str(total + 2 * n),
            say=[f"{total + 2 * n}.", f"Together they'll be {total + 2 * n}.", f"It will be {total + 2 * n}."]))(
            r2.randint(2, 25)),
            lambda r2: (lambda z: Problem(
                ask=spin(r2, f"<How old will {b} be when {a} is {z}?|And when {a} turns {z}, how old is {b}?|What age is "
                             f"{b} when {a} reaches {z}?>"),
                program=f"answer {z} - {gap}", expect=str(z - gap),
                say=[f"{b} will be {z - gap}.", f"{z - gap}.", f"Still {gap} years behind: {z - gap}."]))(
                r2.randint(y + gap + 1, y + gap + 40))],
    )


@family("ages", 2)
@leads
def combined_age_later(rng):
    k = pick(rng, [2, 2, 3])
    ns = people(rng, k)
    ages = [rng.randint(2, 60) for _ in ns]
    n = rng.randint(2, 30)
    facts = ", ".join(f"{p} is {x}" for p, x in zip(ns[:-1], ages[:-1])) + f" and {ns[-1]} is {ages[-1]}"
    who = " and ".join(ns) if k == 2 else ", ".join(ns[:-1]) + " and " + ns[-1]
    total = sum(ages) + k * n
    q = (f"<What will their ages add up to in {n} years?|What will their combined age be in {n} years?|"
         f"How old will they be all together in {n} years?|In {n} years, what is the total of their ages?>")
    ask = tell(rng, [f"{p} is {x}" for p, x in zip(ns, ages)], q,
               f"<what their ages will add up to|their combined age|the total of their ages> in {n} years",
               qf=f"<What will the ages of {who} add up to in {n} years?|In {n} years, how old will {who} be put "
                  f"together?|What is the combined age of {who} in {n} years?>",
               cond=[f"If {facts}, what will their ages add up to in {n} years?"])
    lets = "\n".join(f"let {ident(p)} = {x}" for p, x in zip(ns, ages))
    prog = two_styles(rng, "answer " + " + ".join(f"({x} + {n})" for x in ages),
                      f"{lets}\nanswer " + " + ".join(f"({ident(p)} + {n})" for p in ns))

    def ago(r2):
        m = r2.randint(2, min(ages) - 1)
        return Problem(
            ask=spin(r2, f"<And {m} years ago?|What was their combined age {m} years ago?|And their total {m} years back?|"
                         f"How about {m} years ago?>"),
            program="answer " + " + ".join(f"({x} - {m})" for x in ages), expect=str(sum(ages) - k * m),
            say=[f"{sum(ages) - k * m}.", f"Back then it was {sum(ages) - k * m}.", f"They added up to {sum(ages) - k * m}."])

    def now_total(r2):
        return Problem(
            ask=spin(r2, "<And what do their ages add up to at the moment?|What's their combined age as things stand?|"
                         "And their total age as it is?|What do they add up to at present?>"),
            program="answer " + " + ".join(str(x) for x in ages), expect=str(sum(ages)),
            say=[f"{sum(ages)}.", f"At the moment they add up to {sum(ages)}.", f"Their total is {sum(ages)}."])
    return Problem(
        ask=ask, program=prog, expect=str(total),
        say=[f"Their ages will add up to {total}.", f"{total}.", f"Together they'll be {total}.",
             f"In {n} years the total is {total}.", f"That's {total} years in all.", f"It will be {total}.",
             f"Their combined age will be {total}.", f"They'll add up to {total} years.", f"By then the total is {total}.", f"All together they will be {total}."],
        follow=[ago, now_total] if min(ages) > 2 else [now_total],
        clarify=(spin(rng, f"{facts}. What will their ages add up to in a few years?"),
                 spin(rng, "<In how many years?|How many years from now?|How many years ahead?>"),
                 spin(rng, f"<In {n} years.|{n} years.|{n}.>")),
    )


@family("ages", 2)
@leads
def age_gap_constant(rng):
    a, b = people(rng, 2)
    x = rng.randint(2, 30)
    y = x + rng.randint(1, 15)
    rel = pick(rng, ["cousin", "neighbour", "friend", "classmate"])
    later = rng.random() < 0.6
    z = rng.randint(x + 1, x + 50) if later else rng.randint(1, x - 1) if x > 1 else None
    if z is None:
        later, z = True, x + 5
    d = y - x
    v = z + d
    if later:
        q = spin(rng, pick(rng, [f"When {a} is {z}, how old will {b} be?", f"How old will {b} be when {a} is {z}?",
                                 f"What age will {b} be when {a} turns {z}?"]))
    else:
        q = spin(rng, pick(rng, [f"How old was {b} when {a} was {z}?", f"When {a} was {z}, how old was {b}?",
                                 f"What age was {b} back when {a} was {z}?"]))
    qe = (f"how old {b} will be when {a} is {z}" if later else f"how old {b} was when {a} was {z}")
    ask = tell(rng, [f"{a} is {x}<| years old>", f"<{a}'s {rel} |>{b} is {y}<| years old>"], q, qe, qf=q,
               qe_first=True, cond=[f"If {a} is {x} and {b} is {y}, {q[0].lower() + q[1:]}",
                                    f"{a} is {x}; {b} is {y}. {q}"])
    prog = two_styles(rng, f"answer {z} + ({y} - {x})",
                      f"let {ident(a)} = {x}\nlet {ident(b)} = {y}\nanswer {z} + ({ident(b)} - {ident(a)})")
    tense = "will be" if later else "was"

    def gap(r2):
        return Problem(
            ask=spin(r2, "<And how big is the age gap then?|What's the difference in their ages at that point?|"
                         "Has the gap between them changed?|And the age difference then?>"),
            program=f"answer {y} - {x}", expect=str(d),
            say=[f"It's still {plural(d, 'year')}: the gap never changes.", f"Still {plural(d, 'year')}.", f"{d}, the same as now.",
                 f"The gap stays at {d}."])

    def other(r2):
        z2 = pick(r2, [k for k in range(x + 1, x + 60) if k != z])
        return Problem(
            ask=spin(r2, f"<And when {a} is {z2}?|What about when {a} is {z2}?|And at {z2}?>"),
            program=f"answer {z2} + ({y} - {x})", expect=str(z2 + d),
            say=[f"Then {b} will be {z2 + d}.", f"{z2 + d}.", f"{b} will be {z2 + d}."],
            follow=[gap] if r2.random() < 0.5 else [])
    return Problem(
        ask=ask, program=prog, expect=str(v),
        say=[f"{b} {tense} {v}.", f"{v}.", f"{b} {tense} {plural(v, 'year')} old.", f"{v}: the gap stays the same.",
             f"{b} {tense} {v} then.", f"The age gap doesn't change, so {v}.", f"Then {b} {tense} {v}.", f"That makes {b} {v}."],
        follow=[gap, other],
    )


@family("ages", 2)
@leads
def chained_ages(rng):
    a, b, c = people(rng, 3)
    cz = rng.randint(20, 60)
    d1 = rng.randint(1, 9)
    up1 = rng.random() < 0.5
    bz = cz + d1 if up1 else cz - d1
    d2 = rng.randint(1, 9)
    up2 = rng.random() < 0.5
    az = bz + d2 if up2 else bz - d2
    rel = lambda up, d, x, y: (f"<{x} is {plural(d, 'year')} {'older' if up else 'younger'} than {y}|{y} is "
                               f"{plural(d, 'year')} {'younger' if up else 'older'} than {x}|{x} was born "
                               f"{plural(d, 'year')} "
                               f"{'before' if up else 'after'} {y}>")
    s1, s2, s3 = rel(up1, d1, b, c), rel(up2, d2, a, b), f"{c} is {cz}<| years old>"
    q = f"<How old is {a}?|What is {a}'s age?|What age is {a}?|So how old is {a}?>"
    ask = tell(rng, [s1, s2, s3], q, f"<how old {a} is|{a}'s age>", qf=q.replace("So how", "How"), qe_first=True)
    va, vb, vc = ident(a), ident(b), ident(c)
    prog = (f"let {vc} = {cz}\nlet {vb} = {vc} {'+' if up1 else '-'} {d1}\nlet {va} = {vb} {'+' if up2 else '-'} {d2}\n"
            f"answer {va}")

    def everyone(r2):
        def total(r3):
            return Problem(
                ask=spin(r3, "<And all three ages added together?|What's their combined age?|And the total of the three?>"),
                program=prog.rsplit("\n", 1)[0] + f"\nanswer {va} + {vb} + {vc}", expect=str(az + bz + cz),
                say=[f"{az + bz + cz}.", f"Together they are {az + bz + cz}.", f"That adds up to {az + bz + cz}."])
        return Problem(
            ask=spin(r2, "<And all three ages?|What are all their ages?|So how old is each of them?|List all three ages.>"),
            program=prog.rsplit("\n", 1)[0] + f"\nanswer ({va}: {va}, {vb}: {vb}, {vc}: {vc})",
            expect=f"({va}: {az}, {vb}: {bz}, {vc}: {cz})",
            say=[f"{a} is {az}, {b} is {bz} and {c} is {cz}.", f"{az}, {bz} and {cz}.",
                 f"{c} {cz}, {b} {bz}, {a} {az}."],
            follow=[total])

    def oldest(r2):
        agesd = {a: az, b: bz, c: cz}
        top = max(agesd, key=agesd.get)
        if list(agesd.values()).count(agesd[top]) > 1:
            return everyone(r2)
        return Problem(
            ask=spin(r2, "<Who is the oldest?|Which of the three is oldest, and how old?|And who's the eldest?>"),
            program=prog.rsplit("\n", 1)[0] + f"\nanswer max({va}, {vb}, {vc})", expect=str(agesd[top]),
            say=[f"{top} is the oldest, at {agesd[top]}.", f"{top}, who is {agesd[top]}.", f"{top} ({agesd[top]})."])
    return Problem(
        ask=ask, program=prog, expect=str(az),
        say=[f"{a} is {az}.", f"{az}.", f"{a} is {plural(az, 'year')} old.", f"That makes {a} {az}.",
             f"Going through {b}, {a} is {az}.", f"{a}'s age is {az}.", f"{a} is {plural(az, 'year')} old.", f"So {a} is {az}.",
             f"Working down from {c}: {a} is {az}.", f"It comes out at {az} for {a}.", f"Then {a} must be {az}.",
             f"{a} would be {plural(az, 'year')} old."],
        follow=[everyone, oldest],
    )


# ------------------------------------------------------------------------------------------------- everyday

def _pl(thing):
    return plural(2, thing)[2:]


@family("everyday", 3)
@leads
def eat_per_day(rng):
    thing = pick(rng, FRUIT + SNACKS)
    per, days = rng.randint(1, 4), rng.randint(2, 9)
    start = per * days + rng.randint(1, 20)
    left = start - per * days
    things = _pl(thing)
    w = Who(rng)
    a_day = alt(rng, "<a day|every day|each day|per day>")
    have = f"{w.S} {w.v('have')} {plural(start, thing)}"
    eat = f"{w.s} {w.v('eat')} {per} {a_day}"
    q = spin(rng, pick(rng, [f"How many {things} {w.do} {w.s} have left after {plural(days, 'day')}?",
                             f"How many are left after {plural(days, 'day')}?",
                             f"How many {things} remain after {plural(days, 'day')}?",
                             f"What's left after {plural(days, 'day')}?"]))
    ask = spin(rng, pick(rng, [
        f"{have} and {eat}. {q}",
        f"{have}. {eat[:1].upper() + eat[1:]}. {q}",
        f"If {w.s} {w.v('have')} {plural(start, thing)} and {w.v('eat')} {per} {a_day}, how many are left after "
        f"{plural(days, 'day')}?",
        f"{q} {have}, and {eat}.",
        f"<Work out|Tell me> how many {things} {w.s} will have after {plural(days, 'day')}: {w.s} {w.v('start')} with "
        f"{start} and {w.v('eat')} {per} {a_day}.",
        f"Every day {w.s} {w.v('eat')} {per} of {w.p} {plural(start, thing)}. How many are left after "
        f"{plural(days, 'day')}?"]))
    ask = ask.replace(". and", " and")

    def correction(r2):
        # Change the daily rate only within the available stock. Otherwise change starting stock.
        rates = [k for k in range(1, 7) if k != per and k*days <= start]
        if rates and r2.random() < 0.6:
            k, stock = pick(r2, rates), start
            edit = [f"I meant {k} a day, not {per}.", f"Make that {k} per day."]
        else:
            k, stock = per, start + r2.randint(1, 12)
            edit = [f"The starting amount was {stock}, not {start}.", f"It started with {stock} {things}."]
        result = stock - k * days
        return Problem(ask=edit, program=f"answer {stock} - {k} * {days}", expect=str(result),
                       say=[f"That leaves {plural(result, thing)}.", f"After {plural(days, 'day')}, {result} left."])

    def more(r2):
        per2 = pick(r2, [p for p in range(1, 7) if p != per])
        if per2 * days > start:
            return Problem(
                ask=spin(r2, f"<Could {w.s} eat {per2} a day for those {plural(days, 'day')}?|Would {start} be enough for "
                             f"{per2} a day?|Is {start} enough for {per2} a day for {plural(days, 'day')}?>"),
                program=f"answer {per2} * {days} <= {start}", expect="false",
                say=[f"No, {per2} a day for {plural(days, 'day')} is more than {start}.", f"No, {w.r} would run out first.",
                     "No, not enough.", f"No: {per2} times {days} is more than {start}."])
        return Problem(
            ask=spin(r2, f"<And if {w.s} {w.v('eat')} {per2} a day?|What if it's {per2} a day instead?|And at {per2} a day?|"
                         f"Same, but {per2} each day?>"),
            program=f"let start = {start}\nlet eaten = {per2} * {days}\nanswer start - eaten", expect=str(start - per2 * days),
            say=[f"Then {w.r} would have {start - per2 * days} left.", f"At {per2} a day: {start - per2 * days}.",
                 f"{start - per2 * days} left.", f"That leaves {start - per2 * days}."])

    def lasts(r2):
        def spare(r3):
            return Problem(
                ask=spin(r3, "<And how many are left over at the end?|How many are left over after those full days?|"
                             "And the leftovers?>"),
                program=f"answer {start} mod {per}", expect=str(start % per),
                say=[f"{start % per} left over.", f"{start % per}.", f"There would be {start % per} left."])
        return Problem(
            ask=spin(r2, f"<How many full days would all {start} last at {per} a day?|And how long until all {start} are "
                         f"gone, counting only full days?|How many whole days would the {start} last?>"),
            program=f"answer floor({start} / {per})", expect=str(start // per),
            say=[f"They'd last {plural(start // per, 'full day')}.", f"{plural(start // per, 'full day')}.",
                 f"{start // per} days.", f"Long enough for {plural(start // per, 'day')}."],
            follow=[spare] if start % per else [])

    def eaten(r2):
        return Problem(
            ask=spin(r2, "<How many did that make in total?|And how many were eaten altogether?|"
                         "So how many got eaten?>"),
            program=f"answer {per} * {days}", expect=str(per * days),
            say=[f"{per * days} in total.", f"{per * days}.", f"{per * days} were eaten.", f"That's {per * days} altogether."])
    return Problem(
        ask=ask,
        program=two_styles(rng, f"answer {start} - {per} * {days}",
                           f"let start = {start}\nlet eaten = {per} * {days}\nanswer start - eaten"),
        expect=str(left),
        say=[f"{w.R} {w.v('have')} {plural(left, thing)} left.", f"{w.R} would have {plural(left, thing)}.",
             f"{plural(left, thing)} left.", f"That leaves {plural(left, thing)}.", f"There are {left} left.",
             f"{left} remaining.", f"After {plural(days, 'day')}, {left}.", f"Just {left}."],
        follow=[more, lasts, eaten], correct=correction,
        clarify=(spin(rng, f"{have} and {w.v('eat')} some every day for {plural(days, 'day')}. How many are left?"),
                 spin(rng, f"<How many {w.do} {w.s} eat a day?|How many a day?|How many per day?>").replace(" I ", " you ")
                 .replace(" we ", " you "),
                 spin(rng, f"<{per} a day.|{per}.|{per} each day.>")),
    )


@family("everyday", 2)
@leads
def give_and_get(rng):
    _, b = people(rng, 2)
    w = Who(rng, ("I", "name"))
    if w.name == b:
        b = pick(rng, [n for n in people(rng, 3) if n != w.name])
    thing = pick(rng, THINGS)
    start, got = rng.randint(8, 80), rng.randint(2, 40)
    gave = rng.randint(1, start - 1)
    left = start - gave + got
    how = pick(rng, ["finds", "gets", "is given", "buys", "wins"])
    how_v = {"finds": "find", "gets": "get", "is given": "am given", "buys": "buy", "wins": "win"}[how] if w.k == "I" else how
    things = _pl(thing)
    qf = f"How many {things} {w.do} {w.s} <end up with|have at the end|have after all that>?"
    ask = tell(rng, [f"{w.s} <{w.v('have')}|{w.v('start')} with|{w.v('begin')} with> {plural(start, thing)}",
                     f"{w.s} {w.v('give')} <{gave} to {b}|{b} {gave} of them|{gave} away to {b}>",
                     f"<then |later |after that |>{w.s} {how_v} {got} more"],
               f"<How many {w.do} {w.s} have now?|How many {w.do} {w.s} have at the end?|{qf}>",
               f"how many {things} {w.s} <{w.v('have')} now|{w.v('end')} up with>", qf=qf, qe_first=True, shuffle=False,
               cond=[
        f"{w.S} {w.v('have')} {plural(start, thing)}, {w.v('give')} {gave} to {b} and then {how_v} {got} more. "
        f"How many {w.do} {w.s} have now?",
        f"{w.S} {w.v('start')} with {plural(start, thing)}. {w.S} {w.v('give')} {b} {gave} of them and later {how_v} "
        f"{got} more. How many {w.do} {w.s} have?",
        f"How many {_pl(thing)} {w.do} {w.s} end up with? {w.S} had {start}, gave {gave} to {b}, then got {got} more.",
        f"If {w.s} {w.v('have')} {plural(start, thing)}, {w.v('give')} {gave} away to {b} and {how_v} {got} more, how many "
        f"{w.do} {w.s} have at the end?",
        f"<Work out|Count up> how many {_pl(thing)} {w.s} {w.v('have')}: {start} to begin with, {gave} given to {b}, and "
        f"{got} more {'found' if how == 'finds' else 'added'} later."])

    def compare(r2):
        diff = left - start
        return Problem(
            ask=spin(r2, f"<And how many more or fewer is that than at the start?|How does that compare with the {start} "
                         f"at the start?|Is that more or less than before, and by how much?>"),
            program=f"answer ({start} - {gave} + {got}) - {start}", expect=str(diff),
            say=([f"That's {abs(diff)} {'more' if diff > 0 else 'fewer'} than at the start.",
                  f"{abs(diff)} {'more' if diff > 0 else 'fewer'}.",
                  f"{'Up' if diff > 0 else 'Down'} by {abs(diff)}."] if diff else
                 ["The difference is 0: it's the same as at the start.", "Exactly the same, 0 difference."]))

    def need(r2):
        t = left + r2.randint(3, 40)

        def days(r3):
            per = r3.randint(2, 6)
            return Problem(
                ask=spin(r3, f"<If {w.s} {w.v('get')} {per} a day, how many days is that?|At {per} a day, how many days "
                             f"until then?|And at {per} more each day, how long does that take?>"),
                program=f"answer ceiling(({t} - ({start} - {gave} + {got})) / {per})",
                expect=str(-(-(t - left) // per)),
                say=[f"{plural(-(-(t - left) // per), 'day')}.", f"It takes {plural(-(-(t - left) // per), 'day')}.",
                     f"About {-(-(t - left) // per)} days."])
        return Problem(
            ask=spin(r2, f"<How many more would {w.s} need to have {t}?|And how many short of {t} is that?|"
                         f"How many more to reach {t}?>"),
            program=f"answer {t} - ({start} - {gave} + {got})", expect=str(t - left),
            say=[f"{t - left} more.", f"{w.R} would need {t - left} more.", f"{t - left} short.", f"{t - left}."],
            follow=[days])
    def correction(r2):
        amount = got + r2.randint(1, 8)
        total = start - gave + amount
        return Problem(ask=[f"I meant {amount} more at the end, not {got}.", f"The last amount added was {amount}."],
                       program=f"answer {start} - {gave} + {amount}", expect=str(total),
                       say=[f"That makes {plural(total, thing)}.", f"After adding {amount}, the total is {total}."])

    return Problem(
        ask=ask, program=two_styles(rng, f"answer {start} - {gave} + {got}",
                                    f"let start = {start}\nlet after = start - {gave}\nanswer after + {got}"),
        expect=str(left),
        say=[f"{w.R} {w.v('have')} {plural(left, thing)} now.", f"{w.R} {w.v('end')} up with {left}.", f"{left}.",
             f"{plural(left, thing)}.", f"That makes {left}.", f"{start} minus {gave} plus {got} is {left}.",
             f"It comes to {left}.", f"There are {left} now.", f"So {w.r} {w.v('have')} {left} at the end."],
        follow=[compare, need], correct=correction,
    )


@family("everyday", 2)
@leads
def share_equally(rng):
    thing = pick(rng, THINGS + SNACKS + FRUIT)
    n = rng.randint(2, 12)
    total = n * rng.randint(2, 20) + rng.randint(0, n - 1)
    each, left = divmod(total, n)
    things = _pl(thing)
    who = pick(rng, ["friends", "children", "people", "players", "cousins", "classmates"])
    w = Who(rng, ("I", "name"))
    q = ("<How many does each get, and how many are left over?|How many does each one get, and what's left?|"
         "How many for each, and how many remain?|What does each get, and how many are spare?>")
    one = {"friends": "friend", "children": "child", "people": "person", "players": "player", "cousins": "cousin",
           "classmates": "classmate"}[who]
    qf = (f"<How many {things} does each {one} get, and how many are left over?|What does each {one} get, and "
          f"what is left over?>")
    ask = tell(rng, [f"<there are|we have|I have> {total} {things}", f"<they are|they're> shared equally between {n} {who}"],
               q, "how many each one gets and how many are left over", qf=qf, shuffle=False, cond=[
        f"{n} {who} share {total} {things} equally. How many does each get, and how many are left over?",
        f"If {total} {things} are split evenly between {n} {who}, how many does each get and what's left?",
        f"{w.S} {w.v('split')} {total} {things} equally between {n} {who}. How many does each one get, and how many "
        f"are left?",
        f"How many {things} does each of {n} {who} get from {total}, and how many are left over?",
        f"There are {total} {things} and {n} {who}. Each gets the same whole number. How many each, and how many "
        f"remain?",
        f"<Work out|Tell me> how {total} {things} divide between {n} {who}: how many each, and the leftover.",
        f"{w.S} {w.v('have')} {total} {things} to hand out to {n} {who}, the same number each. How many does each get, "
        f"and how many are left?"])

    def other(r2):
        m = pick(r2, [k for k in range(2, 13) if k != n])
        return Problem(
            ask=spin(r2, f"<And with {m} {who}?|What if there are {m} of them?|And if {m} {who} share them?|"
                         f"Same {total}, but {m} {who}?|How about between {m} instead?|Now split them {m} ways.>"),
            program=f"answer (each: floor({total} / {m}), left: {total} mod {m})",
            expect=f"(each: {total // m}, left: {total % m})",
            say=[f"Then each gets {total // m}, with {total % m} left over.", f"{total // m} each, {total % m} left.",
                 f"Each gets {total // m} and {total % m} remain."])

    def top_up(r2):
        return Problem(
            ask=spin(r2, f"<How many more {things} would make it share out exactly?|How many more would we need so none "
                         f"are left over?|And how many extra to split them with nothing left?|What's the fewest we could "
                         f"add so it comes out even?|How many should we add to make it fair with none over?>"),
            program=f"answer {n} - {total} mod {n}", expect=str(n - left),
            say=[f"{n - left} more.", f"Just {n - left} more.", f"{n - left} more would make it exact.",
                 f"Another {n - left}."])
    return Problem(
        ask=ask, program=f"answer (each: floor({total} / {n}), left: {total} mod {n})",
        expect=f"(each: {each}, left: {left})",
        say=[f"Each gets {each}, with {left} left over.", f"{each} each, and {left} left over.",
             f"{each} each; {left} remaining.", f"Each one gets {each}, with {left} left over.", f"{each} apiece, {left} spare.",
             f"Everyone gets {each}, and {left} are left over.", f"{each} for each, {left} left.",
             f"That's {each} each with {left} over.", f"Each of them gets {each}; {left} left over.",
             f"They get {each} apiece and there are {left} over."],
        follow=[other, top_up] if left else [other],
    )


_SUPPLIES = [("a bag of dog food", "g", 150, 450, [2000, 3000, 5000, 7500, 12000]),
             ("a bottle of shampoo", "mL", 8, 20, [250, 400, 500, 750]),
             ("a pack of printer paper", "sheets", 12, 60, [250, 500, 1000]),
             ("a jar of coffee", "g", 8, 24, [200, 250, 500]),
             ("a box of tea bags", "tea bags", 2, 6, [40, 80, 100, 160]),
             ("a sack of bird seed", "g", 40, 120, [1000, 2500, 5000]),
             ("a bottle of olive oil", "mL", 15, 45, [500, 750, 1000]),
             ("a tub of protein powder", "g", 25, 60, [900, 1000, 2000]),
             ("a roll of bin bags", "bags", 1, 3, [30, 50, 60]),
             ("a pack of nappies", "nappies", 5, 9, [60, 84, 120])]


@family("everyday", 2)
@leads
def supply_lasts(rng):
    what, unit, per_lo, per_hi, size = pick(rng, _SUPPLIES)
    per, total = rng.randint(per_lo, per_hi), pick(rng, size)
    days, left = divmod(total, per)
    w = Who(rng)
    use = w.v("use")
    q = ("<How many full days does it last, and how much is left after that?|For how many whole days is that enough, "
         "and what remains?|How many whole days will it last, and what's left over?>")
    ask = tell(rng, [f"{what} holds {total} {unit}", f"{w.s} {use} {per} {unit} <a day|every day|each day>"], q,
               "how many full days it lasts and how much is left over", cond=[
        f"{what.capitalize()} holds {total} {unit} and {w.s} {use} {per} {unit} a day. How many full days does it last, "
        f"and how much is left after that?",
        f"{w.S} {use} {per} {unit} a day from {what} of {total} {unit}. For how many whole days is that enough, and what "
        f"remains?",
        f"How many full days will {what} with {total} {unit} in it last if {w.s} {use} {per} {unit} a day? And how much is "
        f"left over?",
        f"If {w.s} {use} {per} {unit} every day, how long does {what} with {total} {unit} last in whole days, and what is "
        f"left at the end?",
        f"<Work out|Tell me> how many whole days {what} with {total} {unit} lasts at {per} {unit} a day, and the "
        f"leftover."])

    def other(r2):
        p2 = pick(r2, [p for p in range(per_lo, per_hi + 1) if p != per])
        return Problem(
            ask=spin(r2, f"<And if {w.s} {use} {p2} {unit} a day?|What about at {p2} {unit} a day?|And with {p2} a day?>"),
            program=f"answer (days: floor({total} / {p2}), left: {total} mod {p2})",
            expect=f"(days: {total // p2}, left: {total % p2})",
            say=[f"Then it lasts {plural(total // p2, 'day')} with {total % p2} {unit} left.",
                 f"{total // p2} days, {total % p2} {unit} over.", f"{plural(total // p2, 'full day')}, {total % p2} left."])

    def need(r2):
        dd = r2.randint(30, 365)
        return Problem(
            ask=spin(r2, f"<How much would {w.s} need for {dd} days?|And for {dd} days, how much is that?|"
                         f"How much would last {dd} days?>"),
            program=f"answer {per} * {dd}", expect=str(per * dd),
            say=[f"{per * dd} {unit}.", f"{w.R} would need {per * dd} {unit}.", f"That's {per * dd} {unit}."])
    return Problem(
        ask=ask, program=two_styles(rng, f"answer (days: floor({total} / {per}), left: {total} mod {per})",
                                    f"let total = {total}\nlet daily = {per}\nanswer (days: floor(total / daily), "
                                    f"left: total mod daily)"),
        expect=f"(days: {days}, left: {left})",
        say=[f"It lasts {plural(days, 'full day')}, with {left} {unit} left.", f"{plural(days, 'day')}, and {left} {unit} "
             f"are left over.", f"{days} days, {left} {unit} spare.", f"{days} full days; {left} {unit} remain.",
             f"Enough for {plural(days, 'day')}, with {left} {unit} at the end.", f"{days} days. {left} {unit} left.",
             f"It covers {days} days and leaves {left} {unit}.", f"That's {days} whole days and {left} {unit} over.",
             f"It will last {plural(days, 'day')}, and then there are {left} {unit} left."],
        follow=[other, need],
    )


@family("everyday", 2)
@leads
def saving_up(rng):
    w = Who(rng)
    per = pick(rng, [5, 8, 10, 12, 15, 20, 25, 30, 40, 50, 75, 100])
    has = rng.randint(0, 30) * 10
    goal = has + per * rng.randint(3, 40) - rng.randint(0, per - 1)
    weeks = -(-(goal - has) // per)
    item = pick(rng, ["a bike", "a games console", "a guitar", "a trip", "a new phone", "a tent", "concert tickets"])
    save = w.v("save")
    q = (f"<How many weeks until {w.s} {w.v('have')} ${goal}?|How many weeks will it take to reach ${goal}?|"
         f"After how many weeks {w.do} {w.s} have ${goal}?|When will {w.s} have ${goal}, in weeks?>")
    ask = tell(rng, [f"{w.s} <already |>{w.v('have')} ${has}<| saved>", f"{w.s} {save} ${per} <a week|every week|each week>"],
               q, f"how many weeks it takes {w.o} to get to ${goal}", qf=f"How many weeks until {w.s} {w.v('have')} "
               f"${goal}?", qe_first=True, cond=[
        f"{w.S} {w.v('have')} ${has} and {save} ${per} a week. How many weeks until {w.s} {w.v('have')} ${goal}?",
        f"{w.S} {w.v('want')} ${goal} for {item}, {w.v('have')} ${has} already and {w.v('put')} away ${per} every week. "
        f"How many weeks does it take?",
        f"How many weeks will it take {w.o} to save ${goal} if {w.s} already {w.v('have')} ${has} and {save} ${per} a "
        f"week?",
        f"If {w.s} {save} ${per} each week, starting from ${has}, how many weeks until {w.s} can afford {item} at "
        f"${goal}?",
        f"{item[:1].upper() + item[1:]} costs ${goal}. {w.S} {w.v('have')} ${has} and {save} ${per} a week. How many "
        f"weeks until {w.s} {w.v('have')} enough?",
        f"<Work out|Tell me> how many weeks of saving ${per} it takes to get from ${has} to ${goal}."])
    has_s = f"${has}"

    def other(r2):
        p2 = pick(r2, [q for q in (5, 10, 15, 20, 30, 60) if q != per])
        wk = -(-(goal - has) // p2)

        def total(r3):
            return Problem(
                ask=spin(r3, f"<And how much will {w.s} have by then?|How much is saved after those {plural(wk, 'week')}?|"
                             f"What's the total after {plural(wk, 'week')}?>"),
                program=f"answer {has} + {p2} * {wk}", expect=str(has + p2 * wk),
                say=[f"${has + p2 * wk}.", f"{w.R} will have ${has + p2 * wk}.", f"That's ${has + p2 * wk}."])
        return Problem(
            ask=spin(r2, f"<And saving ${p2} a week?|What if {w.s} {save} ${p2} a week instead?|And at ${p2} a week?>"),
            program=f"answer ceiling(({goal} - {has}) / {p2})", expect=str(wk),
            say=[f"Then it takes {plural(wk, 'week')}.", f"{plural(wk, 'week')}.", f"{plural(wk, 'week')} at that rate."],
            follow=[total])

    def after(r2):
        k = r2.randint(2, 20)
        return Problem(
            ask=spin(r2, f"<How much will {w.s} have after {k} weeks?|And after {k} weeks of saving?|"
                         f"What's in the pot after {k} weeks?>"),
            program=f"answer {has} + {per} * {k}", expect=str(has + per * k),
            say=[f"${has + per * k}.", f"{w.R} will have ${has + per * k}.", f"After {k} weeks: ${has + per * k}."])
    return Problem(
        ask=ask, program=two_styles(rng, f"answer ceiling(({goal} - {has}) / {per})",
                                    f"let goal = {goal}\nlet saved = {has}\nanswer ceiling((goal - saved) / {per})"),
        expect=str(weeks),
        say=[f"It takes {plural(weeks, 'week')}.", f"{w.R} {w.v('get')} there in {plural(weeks, 'week')}.",
             f"{plural(weeks, 'week')}.", f"After {plural(weeks, 'week')}.", f"{weeks} weeks of saving.",
             f"That's {weeks} weeks.", f"In {weeks} weeks {w.r} will have enough.", f"{weeks} weeks, rounding up."],
        follow=[other, after], keep=["week"],
        clarify=(spin(rng, f"{w.S} {w.v('have')} ${has} and {save} a fixed amount every week. How many weeks until "
                           f"{w.s} {w.v('have')} ${goal}?"),
                 spin(rng, "<How much a week?|How much is saved each week?|How much goes in every week?>"),
                 spin(rng, f"<${per} a week.|${per}.|${per} each week.>")),
    )


@family("everyday", 1)
@leads
def doubling(rng):
    what, unit, per = pick(rng, [("a lily patch", "lilies", "day"), ("a colony of bacteria", "bacteria", "hour"),
                                 ("a rumour", "people who know it", "day"), ("a pile of grains", "grains", "day"),
                                 ("a video's view count", "views", "day"), ("a chain letter", "copies", "week"),
                                 ("a jar of yeast cells", "cells", "hour"), ("a group of rabbits", "rabbits", "month")])
    start, n = rng.randint(1, 10), rng.randint(2, 20)
    val = start * 2 ** n
    q = (f"<How many {unit} are there after {plural(n, per)}?|How many {unit} will there be after {plural(n, per)}?|"
         f"What is the count after {plural(n, per)}?|How big is it after {plural(n, per)}?>")
    ask = tell(rng, [f"{what} <starts at|starts with|begins at> {start}", f"it doubles <every|each> {per}"], q,
               f"how many {unit} there are after {plural(n, per)}", shuffle=False, cond=[
        f"{what.capitalize()} starts at {start} and doubles every {per}. How many {unit} are there after {plural(n, per)}?",
        f"If {what} doubles each {per}, starting from {start}, how many {unit} is that after {plural(n, per)}?",
        f"How many {unit} after {plural(n, per)}, if {what} begins at {start} and doubles every {per}?",
        f"{what.capitalize()} doubles every {per}. It starts with {start}. <What is it|How big is it> after "
        f"{plural(n, per)}?",
        f"<Work out|Tell me> the size of {what} after {plural(n, per)}: it starts at {start} and doubles every {per}.",
        f"Starting from {start}, {what} doubles every {per}. What is it after {plural(n, per)}?"])

    def later(r2):
        m = pick(r2, [k for k in range(2, 25) if k != n])
        return Problem(
            ask=spin(r2, f"<And after {plural(m, per)}?|What about after {plural(m, per)}?|And {plural(m, per)} in?|"
                         f"How many would there be after {plural(m, per)}?|Now try {plural(m, per)}.>"),
            program=f"answer {start} * 2^{m}", expect=str(start * 2 ** m),
            say=[f"{start * 2 ** m}.", f"Then there are {start * 2 ** m}.", f"After {plural(m, per)}: {start * 2 ** m}."])

    def passes(r2):
        t = r2.randint(start * 4, start * 2 ** 18)
        k = next(k for k in range(1, 60) if start * 2 ** k > t)
        return Problem(
            ask=spin(r2, f"<After how many {per}s does it pass {t}?|When does it first go over {t}?|"
                         f"How many {per}s until it is more than {t}?|At what point is it bigger than {t}?|"
                         f"How long until there are more than {t}?>"),
            program=f"answer first([k for k in 1..60 where {start} * 2^k > {t}])", expect=str(k),
            say=[f"After {plural(k, per)}.", f"{plural(k, per)}.", f"It passes {t} after {plural(k, per)}."])
    return Problem(
        ask=ask, program=two_styles(rng, f"answer {start} * 2^{n}", f"let start = {start}\nanswer start * 2^{n}"),
        expect=str(val),
        say=[f"After {plural(n, per)} there are {val}.", f"That's {val}.", f"{val}.", f"{val} {unit}.",
             f"It reaches {val}.", f"There would be {val} {unit}.", f"You end up with {val}.", f"It's {val} by then.",
             f"By then there are {val}.", f"It will have grown to {val}."],
        keep=["doubles"], follow=[later, passes],
    )


@family("everyday", 2)
@leads
def recipe_scale(rng):
    dish, item, unit = pick(rng, [("pancakes", "flour", "g"), ("pancakes", "milk", "mL"), ("soup", "stock", "mL"),
                                  ("risotto", "rice", "g"), ("bread", "flour", "g"), ("curry", "rice", "g"),
                                  ("lemonade", "sugar", "g"), ("porridge", "milk", "mL"), ("shortbread", "butter", "g"),
                                  ("a fruit salad", "fruit", "g"), ("chili", "minced beef", "g"), ("a smoothie", "yoghurt", "g")])
    base, want = rng.sample([2, 3, 4, 5, 6, 8, 10, 12], 2)
    amount = pick(rng, [50, 75, 100, 120, 150, 180, 200, 250, 300, 350, 400, 450, 500, 600])
    exact = F(amount * want, base)
    rounded = exact.denominator != 1
    val = vnum(dec(exact, 0)) if rounded else vnum(exact)
    w = Who(rng)
    prog = (f"answer round({amount} * {want} / {base})" if rounded else
            two_styles(rng, f"answer {amount} * {want} / {base}",
                       f"let per_person = {amount} / {base}\nanswer per_person * {want}"))
    bare = dish.removeprefix("a ")
    q = (f"<How much {item} {w.do} {w.s} need for {want} people?|How much {item} is needed for {want}?|How much {item} "
         f"for {want} people?|What amount of {item} does it take for {want}?>")
    ask = tell(rng, [f"<the|{w.p}> recipe for {bare} <serves|feeds|is for> {base}",
                     f"it <uses|needs|takes> {amount} {unit} of {item}",
                     f"{w.s} <{w.v('want')} to cook for {want}|{w.v('need')} enough for {want}|{w.v('want')} to make it "
                     f"for {want} people>"],
               q, f"how much {item} {w.s} {w.v('need')}", shuffle=False, cond=[
        f"A recipe for {dish} for {base} people needs {amount} {unit} of {item}. How much {item} {w.do} {w.s} need for "
        f"{want} people?",
        f"{cap(w.p)} {bare} recipe serves {base} and uses {amount} {unit} of {item}. How much {item} for {want}?",
        f"How much {item} {w.do} {w.s} need to make {dish} for {want}, if the recipe uses {amount} {unit} for {base} "
        f"people?",
        f"If {amount} {unit} of {item} makes {dish} for {base}, how much is needed for {want} people?",
        f"{w.S} {w.v('want')} to make {dish} for {want} people. The recipe is for {base} and takes {amount} {unit} of "
        f"{item}. How much {item} is that?",
        f"<Scale|Work out> the {item} for {dish}: {amount} {unit} feeds {base}, and {w.s} {w.v('need')} enough for "
        f"{want}."])
    ab = "about " if rounded else ""

    def other(r2):
        w2 = pick(r2, [k for k in (7, 9, 14, 15, 16, 20, 24) if k not in (base, want)])
        ex2 = F(amount * w2, base)
        rd2 = ex2.denominator != 1
        v2 = vnum(dec(ex2, 0)) if rd2 else vnum(ex2)
        return Problem(
            ask=spin(r2, f"<And for {w2} people?|What about {w2}?|And if {w2} are coming?|Now for {w2}?|"
                         f"How much would I need for {w2}?|And with {w2} at the table?>"),
            program=f"answer round({amount} * {w2} / {base})" if rd2 else f"answer {amount} * {w2} / {base}",
            expect=v2,
            say=[f"For {w2} {w.r} need {'about ' if rd2 else ''}{v2} {unit}.".replace(f" {w.name} need ", f" {w.name} needs "),
                 f"{'About ' if rd2 else ''}{v2} {unit}.", f"That's {'about ' if rd2 else ''}{v2} {unit} of {item}."])

    def per_person(r2):
        pp = F(amount, base)
        rd = dec(pp, 1) != pp
        v = vnum(dec(pp, 1))
        return Problem(
            ask=spin(r2, f"<How much is that per person{' to 1 decimal place' if rd else ''}?|And how much {item} per "
                         f"person{', to 1 decimal place' if rd else ''}?>"),
            program=f"answer round({amount} / {base}, 1)" if rd else f"answer {amount} / {base}", expect=v,
            say=[f"{'About ' if rd else ''}{v} {unit} each.", f"{v} {unit} per person.", f"That's {v} {unit} a head."])
    return Problem(
        ask=ask, program=prog, expect=val,
        say=[f"{w.R} {w.v('need')} {ab}{val} {unit} of {item}.", f"{ab.capitalize()}{val} {unit}.",
             f"That's {ab}{val} {unit}.", f"{ab.capitalize()}{val} {unit} of {item}.",
             f"For {want} people it's {ab}{val} {unit}.", f"Use {ab}{val} {unit}.", f"{val} {unit}{', rounded' if rounded else ''}.",
             f"It comes to {ab}{val} {unit}.", f"With {want} people {w.r} {w.v('need')} {ab}{val} {unit}.",
             f"So {w.r} should use {ab}{val} {unit} of {item}.", f"It works out at {ab}{val} {unit} in all.",
             f"Scaled up from {base} to {want}, that is {ab}{val} {unit}." if want > base else
             f"Scaled down from {base} to {want}, that is {ab}{val} {unit}."],
        follow=[other, per_person],
        clarify=(spin(rng, f"A recipe for {dish} for {base} people needs {amount} {unit} of {item}. How much do I need?"),
                 spin(rng, "<For how many people?|How many are you cooking for?|How many people is it for?>"),
                 spin(rng, f"<For {want}.|{want} people.|{want}.>")),
    )


_STOCK = [("a shop", "bottles of water", "sells", "sold", "gets a delivery of", "delivered"),
          ("a bakery", "loaves", "sells", "sold", "bakes", "baked"),
          ("a library", "books on the shelf", "lends out", "lent out", "gets back", "returned"),
          ("a café", "muffins", "sells", "sold", "bakes another", "baked"),
          ("a warehouse", "boxes", "ships out", "shipped", "receives", "received"),
          ("a garden centre", "plants", "sells", "sold", "gets in", "brought in"),
          ("a school shop", "pencils", "sells", "sold", "orders in", "ordered in")]


@family("everyday", 2)
@leads
def running_stock(rng):
    place, things, out, outp, inn, innp = pick(rng, _STOCK)
    start = rng.randint(40, 400)
    s1 = rng.randint(5, start - 5)
    d1 = rng.randint(10, 200)
    s2 = rng.randint(1, start - s1 + d1)
    left = start - s1 + d1 - s2
    when = pick(rng, [("in the morning", "at lunch", "in the afternoon"), ("on Monday", "on Tuesday", "on Wednesday"),
                      ("before noon", "at midday", "after that")])
    ask = spin(rng, pick(rng, [
        f"{place[:1].upper() + place[1:]} has {start} {things}. {when[0][:1].upper() + when[0][1:]} it {out} {s1}, "
        f"{when[1]} it {inn} {d1}, and {when[2]} it {out} {s2}. How many {things.split()[0]} does it have <at the end|now>?",
        f"{place[:1].upper() + place[1:]} starts with {start} {things}, {out} {s1}, {inn} {d1}, then {out} {s2}. "
        f"How many are left?",
        f"How many {things.split()[0]} does {place} have left? It started with {start}, {outp} {s1}, {innp} {d1} and "
        f"then {outp} {s2}.",
        f"If {place} has {start} {things}, {out} {s1}, {inn} {d1} and {out} {s2} more, how many does it end with?",
        f"<Work out|Keep track of> the stock: {place} has {start} {things}. It {out} {s1}, {inn} {d1}, then {out} "
        f"{s2}. What's the count?"]))
    prog = two_styles(rng, f"answer {start} - {s1} + {d1} - {s2}",
                      f"let start = {start}\nlet sold = {s1} + {s2}\nanswer start - sold + {d1}")

    def total_out(r2):
        return Problem(
            ask=spin(r2, f"<How many went out in total?|And how many were {outp} altogether?|What's the total {outp}?>"),
            program=f"answer {s1} + {s2}", expect=str(s1 + s2),
            say=[f"{s1 + s2} in total.", f"{s1 + s2}.", f"{s1 + s2} altogether.", f"That's {s1 + s2}."])

    def target(r2):
        t = left + r2.randint(5, 150)
        boxes = pick(r2, [6, 10, 12, 20, 24])

        def packs(r3):
            return Problem(
                ask=spin(r3, f"<If they come in packs of {boxes}, how many packs is that?|In packs of {boxes}, how many "
                             f"packs must it order?|And how many packs of {boxes}?>"),
                program=f"answer ceiling(({t} - ({start} - {s1} + {d1} - {s2})) / {boxes})",
                expect=str(-(-(t - left) // boxes)),
                say=[f"{plural(-(-(t - left) // boxes), 'pack')}.", f"It needs {plural(-(-(t - left) // boxes), 'pack')}.",
                     f"{-(-(t - left) // boxes)}, rounding up."])
        return Problem(
            ask=spin(r2, f"<To have {t} by tomorrow, how many more does it need?|How many more to get back up to {t}?|"
                         f"And how many short of {t} is it?>"),
            program=f"answer {t} - ({start} - {s1} + {d1} - {s2})", expect=str(t - left),
            say=[f"{t - left} more.", f"It needs {t - left} more.", f"{t - left} short.", f"Another {t - left}."],
            follow=[packs])
    return Problem(
        ask=ask, program=prog, expect=str(left),
        say=[f"It has {left} left.", f"{left}.", f"{left} {things}.", f"That leaves {left}.", f"There are {left} now.",
             f"It ends with {left}.", f"The count is {left}.", f"{left} at the end."],
        follow=[total_out, target],
    )


@family("everyday", 2)
@leads
def pages_per_day(rng):
    w = Who(rng, ("I", "name", "name"))
    pages = rng.randint(80, 900)
    book = pick(rng, ["a book", "a novel", "a textbook", "a biography", "a fantasy book", "a cookbook"])
    if rng.random() < 0.5:
        per = rng.randint(5, 60)
        days = -(-pages // per)
        ask = tell(rng, [f"{book} has {pages} pages", f"{w.s} {w.v('read')} {per} pages <a day|every day|each day>"],
                   "<How many days will it take to finish?|How many days until it's finished?|How long will it take, "
                   "in days?|After how many days is the book done?>", f"how many days it takes {w.o} to finish it",
                   cond=[
            f"{book[:1].upper() + book[1:]} has {pages} pages. If {w.s} {w.v('read')} {per} pages a day, how many days "
            f"to finish it?",
            f"{w.S} {w.v('read')} {per} pages a day of {book} with {pages} pages. How many days does it take to finish?",
            f"How many days will it take {w.o} to read {book} of {pages} pages at {per} pages a day?",
            f"At {per} pages a day, how long does {book} of {pages} pages take?",
            f"<Work out|Tell me> how many days {w.s} {w.v('need')} for {an(pages)} {pages}-page book, reading {per} pages a day."])
        last = pages - per * (days - 1)

        def last_day(r2):
            return Problem(
                ask=spin(r2, "<And how many pages are left for the last day?|How many pages on the final day?|"
                             "How much is left to read on the last day?>"),
                program=f"answer {pages} - {per} * floor({pages} / {per})",
                expect=str(pages % per),
                say=[f"{plural(pages % per, 'page')}.", f"Just {plural(pages % per, 'page')}.",
                     f"{pages % per} on the last day."])

        def faster(r2):
            p2 = pick(r2, [p for p in range(10, 80, 5) if p != per])
            return Problem(
                ask=spin(r2, f"<And at {p2} pages a day?|What if {w.s} {w.v('read')} {p2} a day?|And with {p2} pages a day?>"),
                program=f"answer ceiling({pages} / {p2})", expect=str(-(-pages // p2)),
                say=[f"{plural(-(-pages // p2), 'day')}.", f"Then it takes {plural(-(-pages // p2), 'day')}.",
                     f"{-(-pages // p2)} days."])
        return Problem(
            ask=ask, program=two_styles(rng, f"answer ceiling({pages} / {per})",
                                        f"let pages = {pages}\nlet daily = {per}\nanswer ceiling(pages / daily)"),
            expect=str(days),
            say=[f"{plural(days, 'day')}.", f"It takes {plural(days, 'day')}.", f"{w.R} {w.v('finish')} on day {days}.",
                 f"{days} days, counting the last short one." if pages % per else f"Exactly {days} days.",
                 f"That's {days} days.", f"{days} days of reading.", f"{w.R} will need {days} days.", f"About {days} days."],
            follow=[last_day, faster] if pages % per else [faster],
            clarify=(spin(rng, f"{book[:1].upper() + book[1:]} has {pages} pages. How many days will it take {w.o} to "
                               f"finish it?"),
                     spin(rng, "<How many pages a day?|How many pages per day?|How fast, in pages a day?>"),
                     spin(rng, f"<{per} pages a day.|{per} a day.|{per}.>")),
        )
    days = rng.randint(3, 30)
    done = rng.randint(0, pages // 2) if rng.random() < 0.4 else 0
    per = -(-(pages - done) // days)
    already = f", and {w.s} {w.v('have')} already read {done}" if done else ""
    ask = tell(rng, [f"{book} has {pages} pages"] + ([f"{w.s} {w.v('have')} already read {done}"] if done else []) +
               [f"{w.s} <{w.v('want')} to finish it|{w.v('plan')} to be done> in {plural(days, 'day')}"],
               f"<How many pages a day is that, rounding up?|How many pages a day must {w.s} read?|How many pages "
               f"does that make each day?>", f"how many pages a day {w.s} <must|should> read", shuffle=False,
               cond=[
        f"{book[:1].upper() + book[1:]} has {pages} pages{already}. How many pages a day must {w.s} read to finish in "
        f"{days} days?",
        f"{w.S} {w.v('want')} to finish {an(pages)} {pages}-page book in {plural(days, 'day')}{already}. How many pages a day is that, "
        f"rounding up?",
        f"How many pages a day does it take to finish {pages} pages in {plural(days, 'day')}{already}?",
        f"<Work out|Tell me> the pages per day for {book} of {pages} pages, finished in {plural(days, 'day')}{already}."])
    prog = (f"answer ceiling(({pages} - {done}) / {days})" if done else f"answer ceiling({pages} / {days})")
    return Problem(
        ask=ask.replace("have already read", "has already read" if w.k == "name" else "have already read"),
        program=prog, expect=str(per),
        say=[f"{plural(per, 'page')} a day.", f"{per} pages a day.", f"At least {per} a day.",
             f"{w.R} {w.v('need')} {per} pages a day.", f"{per} a day, rounding up.", f"That's {per} pages a day.",
             f"Read {per} a day.", f"{per}."],
        follow=[lambda r2: (lambda d2: Problem(
            ask=spin(r2, f"<And to finish in {d2} days?|What about in {d2} days?|And with {d2} days?>"),
            program=f"answer ceiling(({pages} - {done}) / {d2})", expect=str(-(-(pages - done) // d2)),
            say=[f"{-(-(pages - done) // d2)} pages a day.", f"Then {-(-(pages - done) // d2)} a day.",
                 f"{-(-(pages - done) // d2)}."]))(pick(r2, [k for k in range(2, 40) if k != days]))],
    )


_FIT = [("people", "buses", "bus", "seats {c}", "{n} people are going on a trip and each bus seats {c}"),
        ("eggs", "boxes", "box", "holds {c}", "I have {n} eggs and each box holds {c}"),
        ("pencils", "packs", "pack", "holds {c}", "a teacher needs {n} pencils and they come in packs of {c}"),
        ("guests", "tables", "table", "seats {c}", "{n} guests are coming and each table seats {c}"),
        ("books", "boxes", "box", "takes {c}", "we are packing {n} books and a box takes {c}"),
        ("players", "teams", "team", "has {c} players", "{n} players are split into teams of {c}"),
        ("litres of paint", "tins", "tin", "holds {c} litres", "a wall needs {n} litres of paint and a tin holds {c}"),
        ("photos", "pages", "page", "fits {c}", "an album page fits {c} photos and I have {n}")]


@family("everyday", 2)
@leads
def boxes_needed(rng):
    things, conts, cont, _, story = pick(rng, _FIT)
    c = rng.randint(4, 60) if cont in ("bus",) else rng.randint(3, 24)
    n = rng.randint(c + 1, c * 30)
    k = -(-n // c)
    st = story.format(n=n, c=c)
    st = st[:1].upper() + st[1:]
    ask = tell(rng, [st], f"<How many {conts} are needed?|How many {conts} does that take?|What's the smallest number "
                        f"of {conts} that will do?|How many {conts} do we need?>",
               f"how many {conts} <are needed|we need>", qe_first=True, cond=[
        f"{st}. How many {conts} are needed?", f"{st}. How many {conts} does that take?",
        f"How many {conts} are needed? {st}.", f"{st}. What is the smallest number of {conts} that will do?",
        f"If {st[0].lower() + st[1:]}, how many {conts} do we need?",
        f"<Work out|Tell me> how many {conts} we need: {st[0].lower() + st[1:]}."])
    full, rest = divmod(n, c)

    def spare(r2):
        def nextsize(r3):
            c2 = c + r3.randint(1, 10)
            return Problem(
                ask=spin(r3, f"<And if each {cont} took {c2}?|What if {an(cont)} {cont} held {c2} instead?|And with {c2} per {cont}?>"),
                program=f"answer ceiling({n} / {c2})", expect=str(-(-n // c2)),
                say=[f"Then {plural(-(-n // c2), cont)}.", f"{-(-n // c2)}.", f"{plural(-(-n // c2), cont)} would do."])
        return Problem(
            ask=spin(r2, "<How many empty spaces will there be?|And how many spare places are left?|"
                         "How much room is left over in the last one?>"),
            program=f"answer ceiling({n} / {c}) * {c} - {n}", expect=str(k * c - n),
            say=[f"{k * c - n} spare.", f"{k * c - n} empty places.", f"There will be {k * c - n} left free.",
                 f"{k * c - n}."],
            follow=[nextsize])

    def split(r2):
        return Problem(
            ask=spin(r2, f"<How many full {conts}, and how many in the last one?|And how full is the last {cont}?|"
                         f"So how many {conts} are full, and what goes in the last?>"),
            program=f"answer (full: floor({n} / {c}), last: {n} mod {c})", expect=f"(full: {full}, last: {rest})",
            say=[f"{full} full, with {rest} in the last one.", f"{full} full {conts} and {rest} in the last.",
                 f"{full} full; the last has {rest}."])
    return Problem(
        ask=ask, program=two_styles(rng, f"answer ceiling({n} / {c})", f"let total = {n}\nlet each = {c}\n"
                                                                    f"answer ceiling(total / each)"),
        expect=str(k),
        say=[f"{plural(k, cont)}.", f"You need {plural(k, cont)}.", f"{k}: the last one isn't full."
             if rest else f"Exactly {k}.", f"That takes {plural(k, cont)}.", f"{k} {conts if k != 1 else cont}, rounding up.",
             f"At least {k}.", f"We need {k}.", f"It takes {k}.", f"You'll have to use {k} of them.",
             f"With {plural(k, cont)} there is room for all."],
        follow=[spare, split] if rest else [spare],
        clarify=(spin(rng, f"We have {n} {things} to fit. How many {conts} do we need?"),
                 spin(rng, f"<How many fit in one {cont}?|How many does each {cont} take?|What's the size of {an(cont)} {cont}?>"),
                 spin(rng, f"<{c} each.|{c}.|Each {cont} takes {c}.>")),
    )


@family("everyday", 1)
@leads
def tank_fill_drain(rng):
    what = pick(rng, ["A tank", "A bath", "A pool", "A water butt", "A cistern", "A fish tank"])
    fin = rng.randint(5, 60)
    fout = rng.randint(1, fin - 1)
    net = fin - fout
    k = rng.randint(3, 40)
    cap = net * k
    the = "the " + what[2:].lower()
    ask = tell(rng, [f"{what.lower()} holds {cap} litres", f"water <flows|pours|runs> in at {fin} litres a minute",
                     f"<it drains out at|it leaks> {fout} litres a minute",
                     "<it starts empty|it is empty at the start|at first it is empty>"],
               "<How many minutes until it is full?|How long does it take to fill?|After how many minutes is it full?|"
               "How long until it's full, in minutes?>", "how long it takes to fill",
               qf=f"<How many minutes until {the} is full?|How long does {the} take to fill?>", shuffle=False, cond=[
        f"{what} holds {cap} litres. Water flows in at {fin} litres a minute and drains out at {fout} litres a minute. "
        f"Starting empty, how many minutes until it is full?",
        f"{what} of {cap} litres is filling at {fin} litres per minute while it leaks {fout} litres per minute. How long "
        f"does it take to fill from empty?",
        f"How many minutes does it take to fill {what.lower()} of {cap} litres if {fin} litres a minute go in and {fout} "
        f"litres a minute run out?",
        f"If water pours into {what.lower()} at {fin} litres a minute and drains at {fout} a minute, how long until "
        f"{cap} litres are in it?",
        f"<Work out|Tell me> how long it takes to fill {what.lower()} holding {cap} litres: {fin} litres a minute in, "
        f"{fout} out."])

    def closed(r2):
        ex = F(cap, fin)
        rd = ex.denominator != 1
        v = vnum(dec(ex, 0)) if rd else vnum(ex)
        return Problem(
            ask=spin(r2, f"<And with the drain closed{', to the nearest minute' if rd else ''}?|How long if nothing "
                         f"drains out{', to the nearest minute' if rd else ''}?>"),
            program=f"answer round({cap} / {fin})" if rd else f"answer {cap} / {fin}", expect=v,
            say=[f"{'About ' if rd else ''}{plural(v, 'minute')}.", f"Then it takes {'about ' if rd else ''}{plural(v, 'minute')}.",
                 f"{plural(v, 'minute')}."])

    def after(r2):
        t = r2.randint(1, k - 1) if k > 1 else 1
        return Problem(
            ask=spin(r2, f"<How much water is in it after {plural(t, 'minute')}?|And after {plural(t, 'minute')}, how many litres?|"
                         f"How full is it after {plural(t, 'minute')}?>"),
            program=f"answer ({fin} - {fout}) * {t}", expect=str(net * t),
            say=[f"{net * t} litres.", f"It holds {net * t} litres then.", f"{net * t} litres after {plural(t, 'minute')}."])
    return Problem(
        ask=ask, program=two_styles(rng, f"answer {cap} / ({fin} - {fout})",
                                    f"let inflow = {fin}\nlet outflow = {fout}\nanswer {cap} / (inflow - outflow)"),
        expect=str(k),
        say=[f"{plural(k, 'minute')}.", f"It takes {plural(k, 'minute')}.", f"{k} minutes to fill.",
             f"It fills in {k} minutes.", f"It is full after {plural(k, 'minute')}.", f"That's {k} minutes.",
             f"After {k} minutes it's full.", f"{k} minutes.", f"It will be full in {plural(k, 'minute')}.",
             f"From empty, it takes {k} minutes.", f"You need to wait {plural(k, 'minute')}."],
        follow=[closed, after] if cap >= 2 * fin else [after],
    )


@family("everyday", 2)
@leads
def battery_drain(rng):
    dev = pick(rng, ["phone", "laptop", "tablet", "watch", "camera", "e-bike"])
    w = Who(rng, ("I", "name"))
    start = rng.randint(30, 100)
    rate = rng.randint(3, 25)
    mine = f"{w.p} {dev}" if w.k != "I" else f"my {dev}"
    Mine = mine[:1].upper() + mine[1:]
    if rng.random() < 0.5:
        h = rng.randint(1, start // rate)
        v = start - rate * h
        ask = tell(rng, [f"{mine} is at {start}%", f"it loses {rate}% <an hour|every hour|per hour>"],
                       f"<How much is left after {plural(h, 'hour')}?|What will it show after {plural(h, 'hour')}?|"
                       f"What percent is left after {plural(h, 'hour')}?|Where will it be after {plural(h, 'hour')}?>",
                       f"how much battery is left after {plural(h, 'hour')}", shuffle=False, cond=[
            f"{Mine} is at {start}% and loses {rate}% an hour. How much is left after {plural(h, 'hour')}?",
            f"{Mine} battery shows {start}% and drops {rate}% every hour. What will it show after {plural(h, 'hour')}?",
            f"If {mine} starts at {start}% and uses {rate}% per hour, what percent is left after {plural(h, 'hour')}?",
            f"What's left on {mine} after {plural(h, 'hour')}, if it starts at {start}% and loses {rate}% an hour?",
            f"<Work out|Tell me> the battery on {mine} after {plural(h, 'hour')}: {start}% to start, {rate}% gone each "
            f"hour."])

        def more(r2):
            h2 = pick(r2, [x for x in range(1, start // rate + 1) if x != h] or [h])
            return Problem(
                ask=spin(r2, f"<And after {plural(h2, 'hour')}?|What about after {plural(h2, 'hour')}?|And {plural(h2, 'hour')} in?>"),
                program=f"answer {start} - {rate} * {h2}", expect=str(start - rate * h2),
                say=[f"{start - rate * h2}%.", f"It would be at {start - rate * h2}%.", f"{start - rate * h2}% left."])

        def empty(r2):
            return Problem(
                ask=spin(r2, "<How many full hours until it's flat?|And how many whole hours does it last from the start?|"
                             "How long until it's empty, in full hours?>"),
                program=f"answer floor({start} / {rate})", expect=str(start // rate),
                say=[f"{plural(start // rate, 'full hour')}.", f"{start // rate} whole hours.",
                     f"It lasts {plural(start // rate, 'full hour')}."])
        return Problem(
            ask=ask, program=two_styles(rng, f"answer {start} - {rate} * {h}",
                                        f"let battery = {start}\nanswer battery - {rate} * {h}"), expect=str(v),
            say=[f"{v}% is left.", f"It's at {v}%.", f"{v}%.", f"It will show {v}%.", f"That leaves {v}%.",
                 f"Down to {v}%.", f"{v} percent.", f"After {plural(h, 'hour')}, {v}%."],
            follow=[more, empty],
            clarify=(spin(rng, f"{Mine} is at {start}% and loses some battery every hour. How much is left after "
                               f"{plural(h, 'hour')}?"),
                     spin(rng, "<How much does it lose per hour?|How many percent an hour?|How fast does it drain?>"),
                     spin(rng, f"<{rate}% an hour.|{rate}% per hour.|{rate}.>")))
    low = rng.randint(5, start - rate)
    h = (start - low) // rate
    ask = tell(rng, [f"{mine} is at {start}%", f"it loses {rate}% <an hour|every hour|per hour>"],
               f"<For how many full hours does it stay at {low}% or more?|How many whole hours until it would drop "
               f"below {low}%?>", f"how many full hours it stays at {low}% or above", shuffle=False, cond=[
        f"{Mine} is at {start}% and loses {rate}% an hour. For how many full hours does it stay at {low}% or more?",
        f"If {mine} starts at {start}% and drains {rate}% an hour, how many whole hours until it would drop below {low}%?",
        f"How many full hours can {w.s} use {mine} before it goes below {low}%? It starts at {start}% and uses {rate}% an "
        f"hour."])
    return Problem(
        ask=ask, program=f"answer floor(({start} - {low}) / {rate})", expect=str(h),
        say=[f"{plural(h, 'full hour')}.", f"{plural(h, 'whole hour')}.", f"It stays at {low}% or more for "
             f"{plural(h, 'hour')}.", f"{plural(h, 'hour')}.", f"For {plural(h, 'full hour')}.", f"That's {plural(h, 'hour')}.",
             f"{h}.", f"It lasts {plural(h, 'full hour')} before it gets that low."],
        follow=[lambda r2: Problem(
            ask=spin(r2, f"<And what does it show after those {plural(h, 'hour')}?|What percent is it at then?|"
                         f"And the battery level at that point?>"),
            program=f"answer {start} - {rate} * {h}", expect=str(start - rate * h),
            say=[f"{start - rate * h}%.", f"It shows {start - rate * h}%.", f"{start - rate * h}% at that point."])],
    )


@family("everyday", 2)
@leads
def plant_growth(rng):
    plant = pick(rng, ["sunflower", "bean plant", "tomato plant", "bamboo shoot", "hedge", "young tree", "cactus"])
    h0 = rng.randint(2, 80)
    g = rng.randint(1, 15)
    per = pick(rng, ["week", "week", "month", "day"])
    w = Who(rng, ("I", "name", "we"))
    mine = f"{w.p} {plant}"
    if rng.random() < 0.55:
        n = rng.randint(2, 20)
        v = h0 + g * n
        ask = tell(rng, [f"{mine} is {h0} cm tall", f"it grows {g} cm <a|every|each> {per}"],
                       f"<How tall is it after {plural(n, per)}?|How tall will it be after {plural(n, per)}?|What is "
                       f"its height after {plural(n, per)}?|How tall will it be in {plural(n, per)}?>",
                       f"how tall it will be after {plural(n, per)}", shuffle=False, cond=[
            f"{mine[:1].upper() + mine[1:]} is {h0} cm tall and grows {g} cm {an(per)} {per}. How tall is it after "
            f"{plural(n, per)}?",
            f"{an(plant).capitalize()} {plant} grows {g} cm every {per}. It is {h0} cm tall at the start. How tall will it be after "
            f"{plural(n, per)}?",
            f"How tall will {mine} be in {plural(n, per)}, if it is {h0} cm now and grows {g} cm each {per}?"
            .replace(" now", ""),
            f"If {an(plant)} {plant} starts at {h0} cm and grows {g} cm per {per}, what is its height after {plural(n, per)}?",
            f"<Work out|Tell me> the height of {mine} after {plural(n, per)}: {h0} cm to start, {g} cm more each {per}."])

        def grown(r2):
            return Problem(
                ask=spin(r2, f"<How much did it grow in those {plural(n, per)}?|And how much of that is new growth?|"
                             f"How many cm did it gain?>"),
                program=f"answer {g} * {n}", expect=str(g * n),
                say=[f"{g * n} cm.", f"It grew {g * n} cm.", f"{g * n} cm of growth."])

        def later(r2):
            m = pick(r2, [k for k in range(2, 30) if k != n])
            return Problem(
                ask=spin(r2, f"<And after {plural(m, per)}?|What about after {plural(m, per)}?|And in {plural(m, per)}?>"),
                program=f"answer {h0} + {g} * {m}", expect=str(h0 + g * m),
                say=[f"{h0 + g * m} cm.", f"It would be {h0 + g * m} cm.", f"{h0 + g * m} cm tall."],
                follow=[grown] if r2.random() < 0.4 else [])
        return Problem(
            ask=ask, program=two_styles(rng, f"answer {h0} + {g} * {n}", f"let height = {h0}\nlet growth = {g}\n"
                                                                     f"answer height + growth * {n}"),
            expect=str(v),
            say=[f"It's {v} cm tall.", f"{v} cm.", f"It reaches {v} cm.", f"After {plural(n, per)} it's {v} cm.",
                 f"That makes it {v} cm.", f"{v} cm tall.", f"It will be {v} cm.", f"The height is {v} cm.",
                 f"By then it is {v} cm.", f"It will have grown to {v} cm."],
            follow=[grown, later])
    t = h0 + rng.randint(5, 200)
    k = -(-(t - h0) // g)
    ask = tell(rng, [f"{mine} is {h0} cm tall", f"it grows {g} cm <a|every|each> {per}"],
               f"<After how many {per}s is it at least {t} cm?|How many {per}s until it reaches {t} cm?|When will "
               f"it be {t} cm or taller?>", f"how many {per}s it takes to reach {t} cm", shuffle=False, cond=[
        f"{mine[:1].upper() + mine[1:]} is {h0} cm tall and grows {g} cm {an(per)} {per}. After how many {per}s is it at least "
        f"{t} cm?",
        f"{an(plant).capitalize()} {plant} starts at {h0} cm and grows {g} cm every {per}. How many {per}s until it reaches {t} cm?",
        f"How many {per}s until {mine} is {t} cm or taller? It is {h0} cm and grows {g} cm per {per}."])
    return Problem(
        ask=ask, program=f"answer ceiling(({t} - {h0}) / {g})", expect=str(k),
        say=[f"{plural(k, per)}.", f"After {plural(k, per)}.", f"It takes {plural(k, per)}.", f"{plural(k, per)}.",
             f"It gets there in {plural(k, per)}.", f"That's {plural(k, per)}.", f"{k}.", f"In {plural(k, per)}."],
        follow=[lambda r2: Problem(
            ask=spin(r2, f"<And how tall is it then?|How tall will it be at that point?|What's its height after those "
                         f"{plural(k, per)}?>"),
            program=f"answer {h0} + {g} * {k}", expect=str(h0 + g * k),
            say=[f"{h0 + g * k} cm.", f"It's {h0 + g * k} cm then.", f"{h0 + g * k} cm tall."])],
    )


@family("everyday", 2)
@leads
def game_scores(rng):
    game = pick(rng, ["darts", "bowling", "a quiz", "a card game", "mini golf", "a board game", "basketball practice"])
    rounds = rng.randint(3, 6)
    a, b = people(rng, 2)
    xa = [rng.randint(0, 30) for _ in range(rounds)]
    la = ", ".join(map(str, xa))
    va, vb = ident(a), ident(b)
    if rng.random() < 0.45:
        sa = sum(xa)
        ask = tell(rng, [f"<in {game}, {a} scored {la}|{a}'s scores in {game} were {la}|{a} played {game} and got "
                             f"{la}>"],
                       f"<What is {a}'s total?|What do the scores add up to?|How many points is that in all?|"
                       f"What's the total?>", f"{a}'s total", qe_first=True, cond=[
            f"In {game}, {a} scored {la}. What is {a}'s total?", f"{a}'s scores in {game} were {la}. What do they add "
            f"up to?", f"What's the total of {a}'s scores in {game}: {la}?",
            f"Add up {a}'s scores from {game}: {la}.", f"{a} played {game} and got {la}. How many points is that in all?"])
        mean = F(sa, rounds)
        rd = dec(mean, 2) != mean
        return Problem(
            ask=ask, program=two_styles(rng, f"answer {' + '.join(map(str, xa))}", f"let {va} = [{la}]\nanswer sum({va})"),
            expect=str(sa),
            say=[f"{a} scored {sa} in total.", f"{sa} points.", f"The total is {sa}.", f"{sa}.", f"That adds up to {sa}.",
                 f"{a} has {sa}.", f"{sa} in all.", f"It comes to {sa} points."],
            follow=[lambda r2: Problem(
                ask=spin(r2, f"<And the average per round{' to 2 decimal places' if rd else ''}?|What's the mean score"
                             f"{', to 2 decimal places' if rd else ''}?>"),
                program=f"let {va} = [{la}]\nanswer {'round(' if rd else ''}mean({va}){', 2)' if rd else ''}",
                expect=vnum(dec(mean, 2)),
                say=[f"{'About ' if rd else ''}{vnum(dec(mean, 2))} a round.", f"{vnum(dec(mean, 2))}.",
                     f"The average is {vnum(dec(mean, 2))}."])])
    while True:
        xb = [rng.randint(0, 30) for _ in range(rounds)]
        if sum(xb) != sum(xa):
            break
    lb = ", ".join(map(str, xb))
    sa, sb = sum(xa), sum(xb)
    win, lose = (a, b) if sa > sb else (b, a)
    ask = tell(rng, [f"{a} and {b} played {game}", f"{a} scored {la}", f"{b} scored {lb}"],
               "<What are their totals?|What did each of them score in total?|What's each player's total?|"
               "How many points did each get altogether?>", "each player's total", shuffle=False, cond=[
        f"In {game}, {a} scored {la} and {b} scored {lb}. What are their totals?",
        f"{a} and {b} played {game}. {a}'s scores: {la}. {b}'s scores: {lb}. What did each of them score in total?",
        f"Total up the scores from {game}: {a} got {la}, {b} got {lb}.",
        f"What are the totals for {a} ({la}) and {b} ({lb}) in {game}?",
        f"Here are the scores from {game}. {b}: {lb}. {a}: {la}. What's each player's total?"])

    def margin(r2):
        return Problem(
            ask=spin(r2, "<Who won, and by how much?|By how many points did the winner win?|What's the winning margin?>"),
            program=f"let {va} = sum([{la}])\nlet {vb} = sum([{lb}])\nanswer abs({va} - {vb})", expect=str(abs(sa - sb)),
            say=[f"{win} won by {abs(sa - sb)}.", f"{win}, by {plural(abs(sa - sb), 'point')}.",
                 f"{win} won; the margin is {abs(sa - sb)}."])
    return Problem(
        ask=ask, program=f"let {va} = [{la}]\nlet {vb} = [{lb}]\nanswer ({va}: sum({va}), {vb}: sum({vb}))",
        expect=f"({va}: {sa}, {vb}: {sb})",
        say=[f"{a} has {sa} and {b} has {sb}.", f"{a}: {sa}, {b}: {sb}.", f"{sa} for {a}, {sb} for {b}.",
             f"{b} scored {sb} and {a} {sa}.", f"{win} wins, {max(sa, sb)} to {min(sa, sb)}.",
             f"Totals: {a} {sa}, {b} {sb}.", f"{a} ends on {sa}; {b} on {sb}.", f"{sa} and {sb}."],
        follow=[margin],
    )


_FOOD = [("a slice of toast", 80), ("a boiled egg", 78), ("a banana", 105), ("an apple", 95), ("a pot of yoghurt", 150),
         ("a coffee with milk", 30), ("a glass of orange juice", 110), ("a bowl of porridge", 160),
         ("a cheese sandwich", 350), ("a side salad", 120), ("a plate of pasta", 450), ("a cookie", 50),
         ("a bowl of soup", 180), ("a handful of nuts", 170), ("a chocolate bar", 230), ("a glass of milk", 120),
         ("a slice of pizza", 285), ("a muffin", 340), ("a portion of rice", 200), ("a grilled chicken breast", 165)]


@family("everyday", 2)
@leads
def meal_calories(rng):
    k = rng.randint(2, 5)
    items = rng.sample(_FOOD, k)
    items = [(n, c + rng.choice([0, 0, -5, 5, 10])) for n, c in items]
    w = Who(rng, ("I", "name"))
    meal = pick(rng, ["breakfast", "lunch", "dinner", "a snack", "my meal"])
    meal = meal if w.k == "I" or meal != "my meal" else f"{w.p} meal"
    parts = [f"{n} ({c} calories)" for n, c in items]
    parts2 = [f"{n} has {c} calories" for n, c in items]
    total = sum(c for _, c in items)
    ask = tell(rng, [f"for {meal} {w.s} <ate|had> {and_list(parts)}"],
               "<How many calories is that?|How many calories in all?|What's the total?|What does that come to in "
               "calories?>", f"how many calories {w.s} ate", qe_first=True, cond=[
        f"For {meal} {w.s} ate {and_list(parts)}. How many calories is that?",
        f"{and_list(parts2)[:1].upper() + and_list(parts2)[1:]}. How many calories in all?",
        f"How many calories did {w.s} eat? {w.S} had {and_list(parts)}.",
        f"Add up the calories: {and_list(parts)}.",
        f"{w.S} had {and_list(parts)} for {meal}. What's the total?".replace("for my meal", "for a meal"),
        f"<Work out|Count up> the calories in {and_list(parts)}."])
    nums = [str(c) for _, c in items]

    def left(r2):
        lim = pick(r2, [1800, 2000, 2200, 2500])
        return Problem(
            ask=spin(r2, f"<How many are left out of {an(lim)} {lim}-calorie day?|If the day's limit is {lim}, how many calories "
                         f"are left?|What's left of {lim} calories?>"),
            program=f"answer {lim} - ({' + '.join(nums)})", expect=str(lim - total),
            say=[f"{lim - total} calories left.", f"{lim - total}.", f"That leaves {lim - total} calories."])

    def week(r2):
        dd = pick(r2, [5, 7, 14, 30])
        return Problem(
            ask=spin(r2, f"<And if {w.s} {w.v('eat')} that every day for {dd} days?|What about the same every day for {dd} "
                         f"days?|Over {dd} days of that, how many calories?>"),
            program=f"answer ({' + '.join(nums)}) * {dd}", expect=str(total * dd),
            say=[f"{total * dd} calories.", f"{total * dd}.", f"Over {dd} days, {total * dd} calories."])
    return Problem(
        ask=ask, program=two_styles(rng, f"answer {' + '.join(nums)}", f"let meal = [{', '.join(nums)}]\nanswer sum(meal)"),
        expect=str(total),
        say=[f"That's {total} calories.", f"{total} calories.", f"{total}.", f"It comes to {total} calories.",
             f"{total} calories in all.", f"The total is {total}.", f"About {total} calories, as listed.",
             f"Altogether {total} calories.", f"The meal has {total} calories.", f"It adds up to {total}.",
             f"You get {total} calories in total.", f"So that is {total} calories."],
        follow=[left, week],
    )

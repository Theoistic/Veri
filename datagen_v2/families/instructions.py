"""Instructions: the question says how the reply must look (just the number, in capitals, a set number of words, JSON,
an exact last phrase), and the reply does exactly that. Every problem has rules in `obey`; `core.RULES` lists them.

The file has two layers. A pool of small tasks (`Task`, drawn by the `t_...` functions): a question, its program, the
answer, and the pieces a reply is built from (a short answer, full sentences, the steps of the working). Then the
families, one per kind of instruction, each drawing a task that suits it and building the reply to fit.
"""

from __future__ import annotations

import datetime
import json
import re
from dataclasses import dataclass, field
from fractions import Fraction as F
from typing import Callable

from core import (FRUIT, NAMES, SHOP, SNACKS, THINGS, Problem, an, and_list, dec, family, ident, money, numbers,
                  people, pick, plural, say_date, spin, vnum)

# ------------------------------------------------------------------------------------------------- helpers


def cap(s: str) -> str:
    return s[:1].upper() + s[1:]


def low(s: str) -> str:
    """The first letter small, unless the text opens with a name, "I" or a quote."""
    w = re.match(r"[A-Za-z]+", s)
    if not w or w.group(0) in NAMES or w.group(0) in ("I", "I'm") or s.startswith('"'):
        return s
    return s[:1].lower() + s[1:]


_ONES = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen " \
        "seventeen eighteen nineteen".split()
_TENS = "_ _ twenty thirty forty fifty sixty seventy eighty ninety".split()


def in_words(n: int) -> str:
    """A whole number below 1,000 in words: 342 is "three hundred and forty-two"."""
    if n < 20:
        return _ONES[n]
    if n < 100:
        return _TENS[n // 10] + ("-" + _ONES[n % 10] if n % 10 else "")
    rest = n % 100
    return _ONES[n // 100] + " hundred" + (" and " + in_words(rest) if rest else "")


def with_unit(v, unit: str) -> str:
    """"3 kilometres", "1 square metre", "12.5 kilometres per hour"."""
    head, per, tail = unit.partition(" per ")
    return plural(v, head) + (f" per {tail}" if per else "")


@dataclass
class Task:
    """One small question and the pieces a reply is built from.

    q        the question, as spin text
    kind     "num" (a number, perhaps with a unit), "yes" (yes or no), "list" (items) or "word" (a name, a weekday)
    value    a Fraction for "num", a bool for "yes", a list of texts for "list", a text for "word"
    unit     the unit for one, spelled out ("dollar", "kilometre", "square metre"); "" for none
    cash     the value is money: "$17" in a plain reply, "17 dollars" where words are wanted
    subject  what the answer is ("the total"), for "The total is $17."
    title    a short title ("Total cost")
    forms    full sentences with {a} for the answer phrase; no commas in them
    fact     for "yes": why, as a clause with no commas and no final stop ("68 is more than 65")
    steps    the working, as sentences that each end in a full stop and hold no comma
    full     a second program that answers with a record of the working too, for replies that say it
             ("let cost = 4.5 + 7.5" / "answer (cost: cost, change: 20 - cost)"); "" when the plain one prints all
    full_expect  what Veri prints for `full`
    exact    for an `approx` task, the answer before rounding
    approx   the plain program rounds an answer that never ends, and the replies say "about"
    what     what the working finds, when it differs from the subject ("the number of metres")
    be       "is", or "are" after a subject that is a list
    tag      for "yes": the short reply after yes and after no ("it is", "it is not")
    other    another form of the answer (phrase, its numbers): ("150 minutes", [150]); its numbers are printed by `full`
    redo     draws another task of the same sort
    """
    q: str
    program: str
    expect: str
    kind: str
    value: object
    unit: str = ""
    cash: bool = False
    subject: str = "the answer"
    be: str = "is"
    what: str = ""
    title: str = "Answer"
    forms: list = field(default_factory=list)
    fact: str = ""
    steps: list = field(default_factory=list)
    full: str = ""
    full_expect: str = ""
    approx: bool = False
    exact: object = None
    other: tuple | None = None
    tag: tuple = ("", "")
    redo: Callable | None = None

    # the answer as a short phrase
    def num(self) -> str:
        return vnum(self.value)

    def a(self, comma: bool = True, words: bool = False) -> str:
        """The answer as a short phrase: "$17", "17 dollars" (words), "42 kilometres", "yes", "1, 2 and 4"."""
        if self.kind == "num":
            if self.approx:  # rounded by the program
                v = vnum(self.value)
                return "about " + (with_unit(v, self.unit) if self.unit else v)
            if self.cash and not words:
                return money(self.value)
            if self.cash:
                return plural(self.value, "dollar") if F(self.value).denominator == 1 else f"{money(self.value)[1:]} dollars"
            return with_unit(self.value, self.unit) if self.unit else vnum(self.value)
        if self.kind == "yes":
            return "yes" if self.value else "no"
        if self.kind == "list":
            return and_list(self.value) if comma else " ".join(self.value[:-1]) + " and " + self.value[-1]
        return str(self.value)

    def bare(self) -> str:
        """The number alone, as a plain number: "17", "12.50" for money."""
        return money(self.value)[1:] if self.cash else vnum(self.value)

    def sentence(self, rng, comma: bool = True) -> str:
        """One full sentence that gives the answer."""
        if self.kind == "yes":
            y = self.a()
            return pick(rng, [f"{cap(y)}, {self.fact}." if comma else f"{cap(y)} because {self.fact}.",
                              f"The answer is {y} because {self.fact}.", f"{cap(self.fact)} so the answer is {y}."])
        return cap(pick(rng, self.forms).format(a=self.a(comma)))

    def sentences(self, rng, comma: bool = True) -> list[str]:
        return list(dict.fromkeys(self.sentence(rng, comma) for _ in range(4)))

    def working(self, rng, comma: bool = True) -> str:
        """The steps, then the answer, as a short paragraph."""
        if self.kind == "yes":
            return f"{cap(self.fact)}. So the answer is {self.a()}."
        return " ".join(self.steps + [self.sentence(rng, comma)])

    def lines(self, rng) -> list[str]:
        """The working as sentences, the last one the answer."""
        if self.kind == "yes":
            return [cap(self.fact) + ".", f"So the answer is {self.a()}."]
        return self.steps + [self.sentence(rng)]

    def again(self, rng) -> "Task":
        return self.redo(rng)


def task_of(maker):
    """A task maker whose tasks know how to draw another of their sort."""
    def make(rng):
        t = maker(rng)
        t.redo = make
        return t
    make.__name__ = maker.__name__
    return make


# ------------------------------------------------------------------------------------------------- the tasks

GOODS = [w for w in SHOP if w != "scarf"] + ["towel", "cushion", "kettle"]  # plurals that take an s


@task_of
def t_arith(rng):
    """A product, a sum of three, or a difference."""
    k = rng.randrange(3)
    full = full_expect = ""
    if k == 0:
        a, b = rng.randint(12, 49), rng.randint(3, 12)
        v = a * b
        q = pick(rng, [f"<What is|What's> {a} <times|multiplied by> {b}?", f"<Multiply {a} by {b}|Work out {a} times {b}|Calculate {a} times {b}>."])
        prog, subj, title = f"answer {a} * {b}", "the product", "Product"
        steps = [f"{a} times {b} is {v}."]
    elif k == 1:
        a, b, c = rng.randint(12, 99), rng.randint(12, 99), rng.randint(12, 99)
        v = a + b + c
        q = pick(rng, [f"<What is|What's> {a} <plus|+> {b} <plus|+> {c}?", f"<Add up|Work out the sum of> {a}, {b} and {c}."])
        prog, subj, title = f"answer {a} + {b} + {c}", "the sum", "Sum"
        steps = [f"{a} plus {b} is {a + b}.", f"Adding {c} gives {v}."]
        full, full_expect = f"answer (part: {a} + {b}, total: {a} + {b} + {c})", f"(part: {a + b}, total: {v})"
    else:
        a, b = rng.randint(120, 600), rng.randint(15, 99)
        v = a - b
        q = pick(rng, [f"<What is|What's> {a} <minus|take away> {b}?", f"<Work out|Calculate> {a} minus {b}.", f"Take {b} away from {a}."])
        prog, subj, title = f"answer {a} - {b}", "the difference", "Difference"
        steps = [f"Taking {b} away from {a} leaves {v}."]
    return Task(q=q, program=prog, expect=str(v), kind="num", value=F(v), subject=subj, title=title,
                forms=["The answer is {a}.", "It comes to {a}.", f"{cap(subj)} is {{a}}.", "That makes {a}."],
                steps=steps, full=full, full_expect=full_expect)


@task_of
def t_shop(rng):
    """Several of one thing and one of another: the total."""
    item, other = rng.sample(GOODS, 2)
    n, p, c = rng.randint(2, 6), rng.choice([3, 4, 5, 6, 7, 8, 9, 12, 2.5, 4.5, 6.5]), rng.randint(2, 15)
    p = F(str(p))
    total = n * p + c
    q = (f"<I buy|I'm buying|I get> {plural(n, item)} at {money(p)} each and {an(other)} {other} for {money(c)}. "
         f"<What is the total|How much is that in total|What do I pay altogether|How much do I spend>?")
    x = ident(item) + "s"
    return Task(q=q, program=f"let {x} = {n} * {vnum(p)}\nanswer {x} + {c}", expect=vnum(total),
                full=f"let {x} = {n} * {vnum(p)}\nanswer ({x}: {x}, total: {x} + {c})",
                full_expect=f"({x}: {vnum(n * p)}, total: {vnum(total)})",
                kind="num", value=total, cash=True, subject="the total", title="Total cost",
                forms=["The total is {a}.", "That comes to {a} in all.", "You pay {a} altogether.",
                       "You spend {a}."],
                steps=[f"{plural(n, item)} at {money(p)} each cost {money(n * p)}.",
                       f"Adding {money(c)} for the {other} gives {money(total)}."])


@task_of
def t_change(rng):
    """Change from a note after two things."""
    x, y = rng.sample(SNACKS + FRUIT, 2)
    a, b = F(rng.randint(4, 30), 2), F(rng.randint(4, 30), 2)
    note = rng.choice([20, 50]) if a + b < 20 else 50
    c = note - a - b
    q = (f"<I pay|I hand over|I pay with> {an(note)} {note} dollar note for {an(x)} {x} at {money(a)} and {an(y)} {y} "
         f"at {money(b)}. <How much change do I get|What change should I get back|What is my change>?")
    return Task(q=q, program=f"let cost = {vnum(a)} + {vnum(b)}\nanswer {note} - cost", expect=vnum(c), kind="num",
                full=f"let cost = {vnum(a)} + {vnum(b)}\nanswer (cost: cost, change: {note} - cost)",
                full_expect=f"(cost: {vnum(a + b)}, change: {vnum(c)})",
                value=c, cash=True, subject="the change", title="Change",
                forms=["Your change is {a}.", "You get {a} back.", "The change comes to {a}.",
                       "You should get {a} in change."],
                steps=[f"The {x} and the {y} cost {money(a + b)} together.",
                       f"{note} dollars minus {money(a + b)} leaves {money(c)}."])


@task_of
def t_split(rng):
    """A bill shared equally."""
    n, k = rng.randint(2, 6), rng.randint(9, 45)
    bill = n * k
    what = pick(rng, ["dinner", "lunch", "the taxi", "the pizza", "the cabin", "the shopping"])
    q = (f"<The bill for {what} is|{cap(what)} costs> {money(bill)} and <we split it equally between {n} people|"
         f"{n} of us share it equally>. How much <does each person pay|is each share|do we each pay>?")
    return Task(q=q, program=f"answer {bill} / {n}", expect=str(k), kind="num", value=F(k), cash=True,
                subject="each share", title="Each share",
                forms=["Each person pays {a}.", "That is {a} each.", "Everyone pays {a}.", "Each share is {a}."],
                steps=[f"The bill is {money(bill)}.", f"Dividing it by {n} gives {money(k)} each."])


@task_of
def t_trip(rng):
    """A journey: the time from distance and speed, or the distance from speed and time."""
    who = pick(rng, ["train", "bus", "car", "coach", "ferry", "van"])
    s = rng.choice([40, 50, 60, 70, 80, 90, 100, 120])
    t = F(rng.choice([2, 3, 4, 5, 3, 5])) / 2 if rng.random() < 0.5 else F(rng.choice([2, 3, 4, 5]))
    d = s * t
    if d.denominator != 1:
        t, d = t * 2, d * 2
    if rng.random() < 0.5:
        q = (f"A {who} <travels|covers|goes> {vnum(d)} kilometres at {s} kilometres per hour. "
             f"<How many hours does the trip take|How long does it take in hours|How many hours is that>?")
        m = t * 60
        return Task(q=q, program=f"answer {vnum(d)} / {s}", expect=vnum(t), kind="num", value=t, unit="hour",
                    subject="the trip", title="Travel time",
                    forms=["The trip takes {a}.", "It takes {a}.", "That is {a} on the road.",
                           "The journey lasts {a}."],
                    steps=["Time is distance divided by speed.", f"{vnum(d)} divided by {s} is {vnum(t)}."],
                    other=(plural(m, "minute"), [m]), full=f"answer (hours: {vnum(d)} / {s}, minutes: {vnum(d)} / {s} * 60)",
                    full_expect=f"(hours: {vnum(t)}, minutes: {vnum(m)})")
    q = (f"A {who} <travels|goes|keeps going> at {s} kilometres per hour for {plural(t, 'hour')}. "
         f"<How far does it go|How many kilometres does it cover|What distance does it cover>?")
    return Task(q=q, program=f"answer {s} * {vnum(t)}", expect=vnum(d), kind="num", value=d, unit="kilometre",
                subject="the distance", title="Distance",
                forms=["It covers {a}.", "The distance is {a}.", "It goes {a}.", "That is {a}."],
                steps=["Distance is speed times time.", f"{s} times {vnum(t)} is {vnum(d)}."],
                other=(plural(d * 1000, "metre"), [d * 1000]),
                full=f"answer (kilometres: {s} * {vnum(t)}, metres: {s} * {vnum(t)} * 1000)",
                full_expect=f"(kilometres: {vnum(d)}, metres: {vnum(d * 1000)})")


_CONVERT = [("kilometre", "metre", 1000), ("hour", "minute", 60), ("kilogram", "gram", 1000), ("litre", "millilitre", 1000),
            ("metre", "centimetre", 100), ("minute", "second", 60), ("day", "hour", 24), ("week", "day", 7)]


@task_of
def t_convert(rng):
    """A unit conversion."""
    big, small, k = pick(rng, _CONVERT)
    x = F(rng.choice([2, 3, 4, 5, 6, 7, 8, 9, 12, 15])) if k in (24, 7) else F(rng.choice([3, 5, 7, 9, 11, 15, 25]), rng.choice([1, 2]))
    v = x * k
    q = pick(rng, [f"<How many {small}s are there in|How many {small}s make|How many {small}s is> {plural(x, big)}?",
                   f"What is {plural(x, big)} in {small}s?", f"Convert {plural(x, big)} into {small}s."])
    return Task(q=q, program=f"answer {vnum(x)} * {k}", expect=vnum(v), kind="num", value=v, unit=small,
                subject=plural(x, big), what=f"the number of {small}s", title=f"{cap(big)}s to {small}s",
                forms=[f"{cap(plural(x, big))} is {{a}}.", "That is {a}.", "It comes to {a}.", "The answer is {a}."],
                steps=[f"There are {k} {small}s in {an(big)} {big}.", f"{vnum(x)} times {k} is {vnum(v)}."],
                other=(plural(x, big), [x]))


@task_of
def t_age(rng):
    """An age from a year of birth."""
    name = pick(rng, NAMES)
    y1 = rng.randint(1950, 2015)
    y2 = y1 + rng.randint(6, 70)
    v = y2 - y1
    q = pick(rng, [f"{name} was born in {y1}. How old <will {name} be|is {name}> on their birthday in {y2}?",
                   f"How old <does {name} turn|is {name}> in {y2} if <{name} was|they were> born in {y1}?"])
    return Task(q=q, program=f"let born = {y1}\nanswer {y2} - born", expect=str(v), kind="num", value=F(v),
                unit="year", subject=f"{name}'s age", title=f"{name}'s age",
                forms=[f"{name} turns {{a}} old.", f"{name} will be {{a}} old.", f"{name} is {{a}} old then.",
                       f"That makes {name} {{a}} old."],
                steps=[f"{name} was born in {y1}.", f"{y2} minus {y1} is {v}."])


@task_of
def t_days(rng):
    """The days between two dates."""
    y = rng.randint(2025, 2030)
    d1 = datetime.date(y, rng.randint(1, 10), rng.randint(1, 28))
    d2 = d1 + datetime.timedelta(days=rng.randint(9, 80))
    v = (d2 - d1).days
    q = pick(rng, [f"How many days <are there|is it> from {say_date(d1)} to {say_date(d2)}?",
                   f"<My trip runs|The course runs|The loan lasts> from {say_date(d1)} to {say_date(d2)}. How many days is that?",
                   f"How many days <lie|are there> between {say_date(d1)} and {say_date(d2)}?"])
    return Task(q=q, program=f"answer date({d2.year}, {d2.month}, {d2.day}) - date({d1.year}, {d1.month}, {d1.day})",
                expect=f"{v} days", kind="num", value=F(v), unit="day", subject="the gap", title="Days between",
                forms=["It is {a}.", "That is {a}.", "There are {a} between them.", "The gap is {a}."],
                steps=[f"I count the days from {say_date(d1)} to {say_date(d2)}.", f"The difference is {plural(v, 'day')}."],
                other=None)


@task_of
def t_percent(rng):
    """A percentage of an amount, or a discount."""
    p = rng.choice([10, 20, 25, 30, 40, 50, 75, 15, 5])
    n = rng.choice([40, 60, 80, 120, 160, 200, 240, 300, 360, 400])
    v = F(p, 100) * n
    if rng.random() < 0.5:
        q = pick(rng, [f"<What is|What's> {p}% of {n}?", f"<Work out|Calculate|Find> {p}% of {n}."])
        return Task(q=q, program=f"answer {p} / 100 * {n}", expect=vnum(v), kind="num", value=v,
                    subject=f"{p}% of {n}", title="Percentage",
                    forms=[f"{p}% of {n} is {{a}}.", "It is {a}.", "That comes to {a}.", "The answer is {a}."],
                    steps=[f"{p}% means {p} out of every 100.", f"{n} times {p} divided by 100 is {vnum(v)}."])
    item = pick(rng, GOODS)
    q = f"<A|The> {item} costs {money(n)} and is {p}% off. How much <is the discount|do I save>?"
    return Task(q=q, program=f"let price = {n}\nanswer price * {p} / 100", expect=vnum(v), kind="num", value=v,
                cash=True, subject="the discount", title="Discount",
                forms=["The discount is {a}.", "You save {a}.", "It saves you {a}.", "The saving is {a}."],
                steps=[f"{p}% of {money(n)} is {n} times {p} divided by 100.", f"That gives {money(v)}."])


@task_of
def t_average(rng):
    """The mean of a few scores."""
    k = rng.randint(3, 5)
    while True:
        xs = [rng.randint(6, 30) for _ in range(k)]
        if sum(xs) % k == 0:
            break
    s, m = sum(xs), sum(xs) // k
    who = pick(rng, NAMES)
    q = pick(rng, [f"{who} <scored|got> {and_list(xs)} <in|on> {k} <tests|games|quizzes>. What is the average score?",
                   f"What is the average of {and_list(xs)}?",
                   f"<Find|Work out> the mean of {and_list(xs)}."])
    return Task(q=q, program=f"let xs = [{', '.join(map(str, xs))}]\nanswer mean(xs)", expect=str(m),
                kind="num", value=F(m), subject="the average", title="Average",
                forms=["The average is {a}.", "The mean is {a}.", "It averages out to {a}.", "That gives a mean of {a}."],
                steps=[f"The {k} numbers add up to {s}.", f"{s} divided by {k} is {m}."],
                full=f"let xs = [{', '.join(map(str, xs))}]\nanswer (total: sum(xs), how_many: length(xs), mean: mean(xs))",
                full_expect=f"(total: {s}, how_many: {k}, mean: {m})")


@task_of
def t_remainder(rng):
    """What is left over when things are shared out equally."""
    k = rng.randint(3, 9)
    each, r = rng.randint(3, 12), rng.randint(2, k - 1) if k > 3 else 2
    n = k * each + r
    thing = pick(rng, SNACKS + THINGS)
    q = pick(rng, [f"<I share|We share> {plural(n, thing)} equally among {k} <children|friends|people>. "
                   f"How many are left over?",
                   f"{plural(n, thing)} are shared out equally between {k} <children|friends|people>. "
                   f"How many <are left over|remain>?"])
    return Task(q=q, program=f"answer {n} mod {k}", expect=str(r), kind="num", value=F(r), unit=thing,
                subject="what is left", title="Left over",
                forms=["{a} are left over.", "There are {a} left over.", "That leaves {a}.", "You have {a} spare."],
                steps=[f"Each of the {k} gets {each}.", f"That uses {each * k} and leaves {r}."],
                full=f"answer (each: {n} div {k}, used: {k} * ({n} div {k}), left: {n} mod {k})",
                full_expect=f"(each: {each}, used: {each * k}, left: {r})")


@task_of
def t_area(rng):
    """The area or the perimeter of a rectangle."""
    l, w = rng.randint(4, 25), rng.randint(2, 15)
    what = pick(rng, ["room", "garden", "yard", "rug", "patio", "field", "pool"])
    if rng.random() < 0.5:
        v = l * w
        q = (f"<A|The> {what} is {l} metres long and {w} metres wide. What is its area<| in square metres>?")
        return Task(q=q, program=f"let length = {l}\nlet width = {w}\nanswer length * width", expect=str(v), kind="num",
                    value=F(v), unit="square metre", subject="the area", title="Area",
                    forms=["The area is {a}.", "It covers {a}.", f"The {what} is {{a}}.", "That is {a}."],
                    steps=["The area is the length times the width.", f"{l} times {w} is {v}."])
    v = 2 * (l + w)
    q = (f"<A|The> {what} is {l} metres long and {w} metres wide. <What is its perimeter|How far is it all the way round>?")
    return Task(q=q, program=f"let length = {l}\nlet width = {w}\nanswer 2 * (length + width)", expect=str(v), kind="num",
                value=F(v), unit="metre", subject="the perimeter", title="Perimeter",
                forms=["The perimeter is {a}.", "It is {a} all the way round.", "That is {a}.", "The way round is {a}."],
                steps=["The perimeter is the length plus the width and then doubled.", f"2 times {l + w} is {v}."],
                full=f"let length = {l}\nlet width = {w}\nanswer (sides: length + width, perimeter: 2 * (length + width))",
                full_expect=f"(sides: {l + w}, perimeter: {v})")


@task_of
def t_compare(rng):
    """A yes or no: a comparison, a budget, a prime, a divisor."""
    k = rng.randrange(4)
    if k == 0:
        a, b = rng.randint(12, 40), rng.randint(3, 9)
        c = a * b + rng.choice([-7, -3, -1, 2, 5, 9])
        v = a * b > c
        q = f"Is {a} times {b} <more|greater|bigger> than {c}?"
        prog = f"answer {a} * {b} > {c}"
        fact = f"{a} times {b} is {a * b} and that is {'more' if v else 'not more'} than {c}"
        tag = ("it is", "it is not")
        full, full_expect = f"answer (product: {a} * {b}, more: {a} * {b} > {c})", f"(product: {a * b}, more: {str(v).lower()})"
    elif k == 1:
        n, p = rng.randint(2, 6), rng.randint(5, 25)
        budget = n * p + rng.choice([-9, -4, -1, 0, 3, 6, 10])
        item = pick(rng, GOODS)
        v = n * p <= budget
        q = f"I have {money(budget)}. Can I <buy|afford> {plural(n, item)} at {money(p)} each?"
        prog = f"let budget = {budget}\nanswer {n} * {p} <= budget"
        fact = f"{plural(n, item)} cost {money(n * p)} and that is {'within' if v else 'more than'} {money(budget)}"
        tag = ("you can", "you cannot")
        full = f"let budget = {budget}\nanswer (cost: {n} * {p}, enough: {n} * {p} <= budget)"
        full_expect = f"(cost: {n * p}, enough: {str(v).lower()})"
    elif k == 2:
        n = pick(rng, [91, 97, 87, 89, 51, 53, 57, 59, 77, 79, 83, 119, 121, 127, 133, 137, 143, 149])
        f = next((d for d in range(2, n) if n % d == 0), None)
        v = f is None
        q = f"Is {n} a prime number?"
        prog = f"answer is_prime({n})"
        pf, m = [], n
        while m > 1:
            d = next(d for d in range(2, m + 1) if m % d == 0)
            pf.append(d)
            m //= d
        fact = f"{n} has no smaller factor that divides it" if v else f"{n} is {' times '.join(map(str, pf))}"
        tag = ("it is prime", "it is not prime")
        full = "" if v else f"answer (prime: is_prime({n}), factors: prime_factors({n}))"
        full_expect = "" if v else f"(prime: false, factors: {', '.join(map(str, pf))})"
    else:
        d = rng.randint(3, 12)
        n = d * rng.randint(5, 30) + rng.choice([0, 0, 1, 2, 3])
        v = n % d == 0
        q = f"Is {n} divisible by {d}?"
        prog = f"answer {n} mod {d} = 0"
        fact = (f"{n} divided by {d} is exactly {n // d}" if v else f"{n} divided by {d} leaves a remainder of {n % d}")
        tag = ("it is", "it is not")
        full = (f"answer (quotient: {n} div {d}, divisible: {n} mod {d} = 0)" if v else
                f"answer (remainder: {n} mod {d}, divisible: {n} mod {d} = 0)")
        full_expect = f"(quotient: {n // d}, divisible: true)" if v else f"(remainder: {n % d}, divisible: false)"
    return Task(q=q, program=prog, expect="true" if v else "false", kind="yes", value=v, subject="the answer",
                title="Yes or no", fact=fact, steps=[cap(fact) + "."], tag=tag, full=full, full_expect=full_expect,
                forms=["{a}, " + tag[0 if v else 1] + ".", "The answer is {a}.", "{a}."])


@task_of
def t_factors(rng):
    """The factors of a number."""
    n = pick(rng, [12, 15, 18, 20, 21, 24, 28, 30, 32, 36, 40, 42, 45, 48, 50, 54, 56, 60, 63, 64, 66, 70, 72])
    fs = [d for d in range(1, n + 1) if n % d == 0]
    q = pick(rng, [f"What are the factors of {n}?", f"List the factors of {n}.", f"Which numbers divide {n} exactly?"])
    return Task(q=q, program=f"answer factors({n})", expect=", ".join(map(str, fs)), kind="list",
                value=[str(d) for d in fs], subject=f"the factors of {n}", be="are", title=f"Factors of {n}",
                forms=[f"The factors of {n} are {{a}}.", f"{n} divides by {{a}}.", "They are {a}."],
                steps=[f"I test every number from 1 to {n}.", f"{plural(len(fs), 'number')} divide it exactly."],
                full=f"answer (factors: factors({n}), how_many: length(factors({n})))",
                full_expect=f"(factors: {', '.join(map(str, fs))}, how_many: {len(fs)})")


@task_of
def t_evens(rng):
    """The even numbers in a list."""
    while True:
        xs = rng.sample(range(2, 60), rng.randint(5, 8))
        ev = [x for x in xs if x % 2 == 0]
        if 2 <= len(ev) < len(xs):
            break
    q = pick(rng, [f"Which of these numbers are even: {', '.join(map(str, xs))}?",
                   f"<Pick out|List> the even numbers in {', '.join(map(str, xs))}.",
                   f"From {and_list(xs)}, which are even?"])
    return Task(q=q, program=f"let xs = [{', '.join(map(str, xs))}]\nanswer [x for x in xs where x mod 2 = 0]",
                expect=", ".join(map(str, ev)), kind="list", value=[str(x) for x in ev], subject="the even ones", be="are",
                title="Even numbers", forms=["The even numbers are {a}.", "The even ones are {a}.", "{a} are even."],
                steps=["An even number divides by 2 with nothing left over.",
                       f"{plural(len(ev), 'number')} in the list pass that test."],
                full=f"let xs = [{', '.join(map(str, xs))}]\nlet evens = [x for x in xs where x mod 2 = 0]\n"
                     f"answer (evens: evens, how_many: length(evens))",
                full_expect=f"(evens: {', '.join(map(str, ev))}, how_many: {len(ev)})")


@task_of
def t_names(rng):
    """Names put in alphabetical order."""
    ns = people(rng, rng.randint(3, 5))
    srt = sorted(ns)
    q = pick(rng, [f"Put these names in alphabetical order: {', '.join(ns)}.",
                   f"Sort {and_list(ns)} <alphabetically|in alphabetical order>.",
                   f"In alphabetical order, how do {and_list(ns)} go?"])
    names = "[" + ", ".join(f'"{n}"' for n in ns) + "]"
    return Task(q=q, program=f"answer sort({names})",
                full=f"let names = {names}\nanswer (order: sort(names), how_many: length(names))",
                full_expect="(order: " + ", ".join(f'"{n}"' for n in srt) + f", how_many: {len(ns)})",
                expect=", ".join(f'"{n}"' for n in srt), kind="list", value=srt, subject="the order",
                title="In alphabetical order", forms=["In alphabetical order they are {a}.", "The order is {a}.",
                                                      "They go {a}."],
                steps=["I compare the names letter by letter.", f"{srt[0]} comes first and {srt[-1]} comes last."])


@task_of
def t_weekday(rng):
    """The weekday of a date."""
    d = datetime.date(rng.randint(2025, 2032), rng.randint(1, 12), rng.randint(1, 28))
    w = d.strftime("%A")
    q = pick(rng, [f"What day of the week is {say_date(d)}?", f"Which weekday does {say_date(d)} fall on?",
                   f"On what day of the week is {say_date(d)}?"])
    return Task(q=q, program=f"answer weekday(date({d.year}, {d.month}, {d.day}))", expect=w.lower(), kind="word",
                value=w, subject="the day", title="Day of the week",
                forms=[f"{say_date(d)} is a {{a}}.", "It is a {a}.", "That date falls on a {a}.", "It falls on a {a}."],
                steps=[f"I look up {say_date(d)} in the calendar.", f"It falls on a {w}."])


@task_of
def t_oldest(rng):
    """Who of three is the oldest, or the youngest."""
    ns = people(rng, 3)
    ages = rng.sample(range(6, 70), 3)
    old = rng.random() < 0.5
    best = (max if old else min)(zip(ages, ns))[1]
    op, word = (">", "oldest") if old else ("<", "youngest")
    a, b, c = (ident(n) for n in ns)
    q = (f"{', '.join(f'{n} is {x}' for n, x in zip(ns[:2], ages[:2]))} and {ns[2]} is {ages[2]}. "
         f"Who is the {word}?")
    prog = (f"let {a} = {ages[0]}\nlet {b} = {ages[1]}\nlet {c} = {ages[2]}\n"
            f"answer if {a} {op} {b} and {a} {op} {c} then \"{ns[0]}\" else if {b} {op} {c} then \"{ns[1]}\" else \"{ns[2]}\"")
    x = dict(zip(ns, ages))[best]
    return Task(q=q, program=prog, expect=f'"{best}"', kind="word", value=best, subject=f"the {word}",
                title=f"The {word}", forms=[f"{{a}} is the {word}.", f"The {word} is {{a}}.", f"{{a}} is the {word} at {x}."],
                steps=["I compare the three ages.", f"{best} is {x} and that is the {'highest' if old else 'lowest'}."])


NUM_TASKS = [t_arith, t_shop, t_change, t_split, t_trip, t_convert, t_age, t_days, t_percent, t_average, t_remainder,
             t_area]
WHOLE_TASKS = [t_arith, t_split, t_age, t_days, t_average, t_remainder, t_area]  # always a whole number
ALL_TASKS = NUM_TASKS + [t_compare, t_factors, t_evens, t_names, t_weekday, t_oldest]
LIST_TASKS = [t_factors, t_evens, t_names]
WORD_TASKS = [t_weekday, t_oldest]


def jval(t: Task):
    """The answer as a JSON value."""
    if t.kind == "num":
        return int(t.value) if F(t.value).denominator == 1 else float(t.value)
    if t.kind == "list":
        return [int(x) for x in t.value] if all(x.isdigit() for x in t.value) else list(t.value)
    return t.value


def unit_word(t: Task) -> str:
    """The unit as a word for the value, "dollars", "kilometres"; "" for none."""
    if t.cash:
        return "dollar" if t.value == 1 else "dollars"
    return with_unit(t.value, t.unit).split(" ", 1)[1] if t.unit else ""


def draw_task(rng, makers, ok=lambda t: True, tries=300) -> Task:
    for _ in range(tries):
        t = pick(rng, makers)(rng)
        if ok(t):
            return t
    raise ValueError("no task fits")


def fit(rng, makers, render, ok=lambda t: True, tries=300):
    """A task the render suits, and what the render gives for it."""
    for _ in range(tries):
        t = pick(rng, makers)(rng)
        if ok(t) and (got := render(t, rng)):
            return t, got
    raise ValueError("no task fits the rule")


# ------------------------------------------------------------------------------------------------- the question


def stop(r: str) -> str:
    if r.endswith('"'):
        return "" if r[-2:-1] in (".", "!", "?") else "."
    return "" if r.endswith((".", "!", "?", ":")) else "."


_LEADS = ["Also,", "Oh, and", "One more thing:", "Note:", "And remember:", "Just so you know:", "By the way,"]
_TAGS = ["Rule:", "Format:", "Important:", "Instruction:", "Reply format:", "Constraint:"]


def place(rng, rule: str, q: str) -> str:
    """The instruction and the question together: the rule first, after, or in a sentence of its own. "@L@" and "@R@"
    in a rule stand for "<<" and ">>", which spin would read as its own marks."""
    r, qq = spin(rng, rule).replace("@L@", "<<").replace("@R@", ">>"), spin(rng, q)
    k = rng.randrange(5)
    if k == 0:
        return f"{cap(r)}{stop(r)} {qq}"
    if k == 1:
        return f"{qq} {cap(r)}{stop(r)}"
    if k == 2:
        return f"{qq} {pick(rng, _LEADS)} {low(r)}{stop(r)}"
    if k == 3:
        return f"{pick(rng, _TAGS)} {low(r)}{stop(r)} {qq}"
    return f"{qq} {pick(rng, ['Please note:', 'Format rule:', 'And one thing:', 'Answer format:'])} {low(r)}{stop(r)}"


def asks(rng, rule: str, q: str, n: int = 3) -> list[str]:
    return list(dict.fromkeys(place(rng, rule, q) for _ in range(n)))


_SAME = ["Same again:", "Same rules:", "Same format:", "Same format, new question:", "Next one, same way:",
         "Again, keep the same format:", "Another one like that:", "Same instructions:", "Same deal:",
         "Keep the same format for this one:", "Follow the same rule here:", "Like before:", "One more, same rule:"]


def fitted(t: Task, says, layout=()) -> tuple[str, str]:
    """The program a reply needs, and what Veri prints for it: the plain one when every number the replies say is in
    the question, the plain program or its answer; otherwise the full one, whose record holds the working too.
    `layout` is the numbers of a numbered list or of section markers."""
    said = {n for s in says for n in numbers(re.sub(r"(?m)^\d+[.)] |^[A-Za-z]+ \d+$", "", s))}  # not the layout
    if said <= set(numbers(t.q) + numbers(t.program) + numbers(t.expect)) or not t.full:
        return t.program, t.expect
    return t.full, t.full_expect


def problem(t: Task, ask, got, **kw) -> Problem:
    """A problem from a task and what a render gave: (says, obey, layout, keep), and perhaps a (program, expect) of
    its own when the form the user asked for is worked out by the program (a rounding, a fraction)."""
    says, obey, layout, keep, *own = got
    program, expect = own[0] if own else fitted(t, says, layout)
    return Problem(ask=ask, program=program, expect=expect, say=says, obey=obey, also=list(layout), keep=list(keep), **kw)


def _same_numbers(a: Task, b: Task | None) -> bool:
    """The same question again: the same numbers, or, with none, the same names."""
    return b is not None and sorted(numbers(a.q)) == sorted(numbers(b.q)) and (numbers(a.q) or a.q == b.q)


def same_rule(render, makers, ok=lambda t: True, holds=False, more=None, prev=None):
    """A follow-up: the same instruction on a new question. `render(t, rng)` gives (says, obey, layout, keep) or
    None. `more(t)` gives the follow-up after it, for the task this one drew; `prev` is the task asked before, which
    is not asked again."""
    def make(r):
        t, got = fit(r, makers, render, lambda u: ok(u) and not _same_numbers(u, prev))
        ask = f"{pick(r, _SAME)} {spin(r, t.q)}" if not holds else pick(r, [
            f"{pick(r, ['Next:', 'And this one:', 'OK, next:', 'Now this:', 'Another:', 'Next question:', 'Then this one:'])} {spin(r, t.q)}",
            spin(r, t.q)])
        return problem(t, ask, got, holds=holds, follow=[more(t)] if more else [])
    return make


def build(rng, t: Task, rule: str, got, follow=(), holds=False) -> Problem:
    return problem(t, asks(rng, rule, t.q), got, follow=list(follow), holds=holds)


# ------------------------------------------------------------------------------------------------- a changed instruction for the same answer
# each gives (ask, says, obey, also) for a task, or None when it does not suit the task


def ch_caps(t, r):
    return ("<Now|OK, now> say it as a full sentence, <in capitals|in all caps|all in capital letters>.|"
            "Say that again as a sentence in capital letters.|"
            "Same answer as a full sentence, but your whole reply in capitals.|Now one sentence, all uppercase.",
            [s.upper() for s in t.sentences(r)], [("upper",)], [])


def ch_lower(t, r):
    return ("<Now|Again,> as a full sentence, all in small letters.|Say it in a sentence, lowercase, no capitals at "
            "all.|Write that out as a sentence with no capital letters.|A full sentence please, lowercase only.", [s.lower() for s in t.sentences(r)], [("lower",)], [])


def ch_sentence(t, r):
    return ("Say that as a full sentence.|Put that in one sentence.|<Now|OK,> answer in one complete sentence.|"
            "Give me that as one proper sentence.", t.sentences(r), [("sentences", 1, 1)], [])


def ch_number(t, r):
    if t.kind != "num":
        return None
    return ("Just the number this time.|Now only the number, no unit.|Give me the bare number.|Again, digits only.",
            [t.bare()], [("number",)], [])


def ch_json(t, r):
    key = pick(r, ["answer", "result", "value"])
    return (f'Same again as JSON with the key "{key}".|Now as a JSON object with one key, "{key}".|'
            f'Give me that as JSON: one key, "{key}".', [json.dumps({key: jval(t)})], [("json", [key])], [])


def ch_normal(t, r):
    return ("OK, explain it normally.|Fine, now walk me through it.|How did you get that?|Can you show the working?|"
            "Thanks. Now explain how you got it.", [t.working(r)], [], [])


def ch_words(t, r):
    if t.kind != "num" or F(t.value).denominator != 1 or not 0 < t.value < 1000:
        return None
    w = in_words(int(t.value))
    u = unit_word(t)
    return ("Now write the number in words.|Spell the number out, no digits.|Again, but with the number in words.",
            [cap(f"{w} {u}".strip()) + "."], [("without", *"0123456789")], [])


def ch_bullets(t, r):
    items = t.lines(r)
    if len(items) < 2:
        return None
    return (f"Show the working as <bullet points|bullets>.|Now as a bulleted list, one step per bullet.|"
            f"Break it into bullet points.", ["\n".join("* " + s for s in items)], [("bullets", len(items))], [])


def ch_quoted(t, r):
    return ("Now say it as a sentence and put your whole reply in double quotes.|Again as a full sentence, wrapped in "
            "quotation marks.|One sentence, in double quotation marks.", ['"' + s + '"' for s in t.sentences(r)], [("quoted",)], [])


def ch_short(t, r):
    if t.kind == "list":
        return None
    s = cap(t.a()) + "."
    return ("Shorter, please. Five words at most.|Again in no more than 5 words.|Keep it under 6 words.",
            [s], [("words", None, 5)], [])


CHANGES = {"caps": ch_caps, "lower": ch_lower, "sentence": ch_sentence, "number": ch_number, "json": ch_json,
           "normal": ch_normal, "words": ch_words, "bullets": ch_bullets, "quoted": ch_quoted, "short": ch_short}


def changes(rng, t: Task, skip=(), n=None):
    """One or two follow-ups that change the instruction for the same answer."""
    out = []
    for name in rng.sample(sorted(CHANGES), len(CHANGES)):
        if name in skip:
            continue
        got = CHANGES[name](t, rng)
        if got:
            ask, says, obey, layout = got
            out.append(lambda r, ask=ask, got=(says, obey, layout, []): problem(t, spin(r, "<" + ask + ">"), got))
        if len(out) == (n or rng.choice([1, 2])):
            break
    return out


# ------------------------------------------------------------------------------------------------- length


_JUST_NUMBER = ["just the number pls", "number only", "only the number, nothing else", "digits only, no words",
                "no words, just the number", "<answer|reply> with only the number",
                "reply with the number alone: no words and no unit",
                "your response must <consist of|be> a single number and nothing else",
                "respond with the numerical answer only. Do not include units or words",
                "give me the number and nothing else", "I just need the number, no unit and no sentence",
                "only output the final number"]


def _number(t, r):
    return [t.bare()], [("number",)], [], []


@family("instructions", 3)
def just_the_number(rng):
    """Only the number: no words, no unit."""
    t = draw_task(rng, NUM_TASKS)
    return build(rng, t, pick(rng, _JUST_NUMBER), _number(t, rng),
                 follow=[same_rule(_number, NUM_TASKS, prev=t)] + changes(rng, t, skip=("number", "short")))


@family("instructions", 2)
def number_only_from_now(rng):
    """"From now on, just the number": every question after it is answered with the number and nothing else."""
    def after(prev):
        return same_rule(_number, NUM_TASKS, holds=True, more=after, prev=prev)

    t = draw_task(rng, NUM_TASKS)
    rule = pick(rng, ["<from now on|for the rest of this chat|until I say otherwise>, <reply|answer> with <just|only> "
                      "the number<, nothing else| and nothing else|>",
                      "numbers only from here on: no words and no units",
                      "<please answer|answer> every question <below|I ask from now on> with the number alone",
                      "for the rest of this conversation, your replies must be a single number with no words",
                      "from here on, just give me numbers, no units and no sentences"])
    return build(rng, t, rule, _number(t, rng), follow=[after(t)], holds=True)


def _one_word(t, r):
    if t.kind not in ("yes", "word"):
        return None
    w = cap(t.a())
    return [w + ".", w], [("words", 1, 1)], [], []


@family("instructions", 3)
def one_word(rng):
    """A yes or no, a weekday or a name, in one word."""
    t = draw_task(rng, [t_compare, t_compare, t_weekday, t_oldest])
    rule = pick(rng, ["answer in one word", "one word answer pls", "one word only", "just one word",
                      "your response must be a single word", "reply using exactly one word",
                      "answer with a single word and nothing more", "keep it to one word",
                      "respond in one word. Do not explain"])
    return build(rng, t, rule, _one_word(t, rng),
                 follow=[same_rule(_one_word, [t_compare, t_weekday, t_oldest], prev=t)] + changes(rng, t, skip=("short",)))


def spaced(s: str) -> int:
    """Words as people count them."""
    return len([w for w in s.split() if re.search(r"\w", w)])


def tokens(s: str) -> int:
    return len(re.findall(r"\w+", s))


_FILL = ["", "So ", "In short, ", "By my count, ", "All told, ", "Put simply, ", "Worked out exactly, ",
         "Having checked it, "]


def short_replies(t: Task, fill: bool = True) -> list[str]:
    """Short replies of many lengths, each one full sentence: for "exactly N words" and "at most N words"."""
    if t.kind == "list":
        bases = [f.format(a=t.a()) for f in t.forms]
    else:
        As = [t.a()] + ([t.a(words=True)] if t.cash else [])
        bases = [f.format(a=a) for f in t.forms for a in As]
        if t.kind != "yes":
            bases += [f"{cap(t.subject)} {t.be} {a}." for a in As]
            bases += [f"The answer is {a}." for a in As] if t.subject != "the answer" else []
    bases = [cap(b) for b in bases]
    out = [b if not f else f + low(b) for b in bases for f in (_FILL if fill else [""])
           if not (f and b.startswith(("Yes.", "No.")))]
    if t.kind in ("yes", "word"):
        out.append(cap(t.a()) + ".")
    return list(dict.fromkeys(out))


def explain(t: Task, r) -> str:
    """A short explanation of the working that says the numbers."""
    a = t.a()
    end = f"So {t.subject} {t.be} {a}." if t.kind != "yes" else f"So the answer is {a}."
    w = t.what or t.subject
    return " ".join([pick(r, [f"Here is how I worked out {w}.", f"This is how I found {w}.",
                              f"Let me show how I got {w}."])] + t.steps + [end])


def _n(n: int) -> str:
    """A count in the instruction, as digits or in words."""
    return f"<{n}|{in_words(n)}>"


@family("instructions", 2)
def exact_words(rng):
    """"In exactly N words", N from 3 to 9."""
    def fits(n):
        def render(t, r):
            got = [s for s in short_replies(t) if spaced(s) == n]
            return (got[:6], [("words", n, n)], [], []) if got else None
        return render

    for _ in range(40):
        t = draw_task(rng, ALL_TASKS, lambda t: t.kind != "list")
        counts = sorted({spaced(s) for s in short_replies(t)} & set(range(3, 10)))
        if counts:
            break
    n = pick(rng, counts)
    rule = pick(rng, [f"answer in exactly {_n(n)} words", f"use exactly {_n(n)} words<, no more and no fewer|>",
                      f"your response must contain exactly {n} words", f"reply in {_n(n)} words exactly",
                      f"{n} words, not one more", f"I want a reply of exactly {_n(n)} words",
                      f"the answer must be exactly {n} words long"])
    return build(rng, t, rule, fits(n)(t, rng),
                 follow=[same_rule(fits(n), ALL_TASKS, lambda t: t.kind != "list", prev=t)] + changes(rng, t, skip=("short",)))


@family("instructions", 2)
def at_most_words(rng):
    """"In fewer than N words" or "no more than N words"."""
    def within(hi):
        def render(t, r):
            got = [s for s in short_replies(t) if max(spaced(s), tokens(s)) <= hi and spaced(s) >= 2]
            return (got[:6], [("words", None, hi)], [], []) if got else None
        return render

    n = rng.randint(5, 12)
    if rng.random() < 0.5:
        hi = n - 1
        rule = pick(rng, [f"answer in fewer than {_n(n)} words", f"use fewer than {n} words",
                          f"your response must be under {n} words", f"keep it under {_n(n)} words",
                          f"less than {n} words please"])
    else:
        hi = n
        rule = pick(rng, [f"no more than {_n(n)} words", f"answer in at most {_n(n)} words",
                          f"your response should not exceed {n} words", f"{n} words max",
                          f"keep your answer to {_n(n)} words or fewer"])
    t, got = fit(rng, ALL_TASKS, within(hi))
    return build(rng, t, rule, got,
                 follow=[same_rule(within(hi), ALL_TASKS, prev=t)] + changes(rng, t, skip=("short",)))


@family("instructions", 2)
def at_least_words(rng):
    """"Use at least N words": a short explanation of the working that says the numbers."""
    def render_for(lo):
        def render(t, r):
            got = [s for s in (explain(t, r) for _ in range(4)) if min(spaced(s), tokens(s)) >= lo]
            return (list(dict.fromkeys(got)), [("words", lo, None)], [], []) if got else None
        return render

    for _ in range(40):
        t = draw_task(rng, ALL_TASKS)
        e = explain(t, rng)
        if min(spaced(e), tokens(e)) >= 15:
            break
    lo = rng.randint(15, min(30, min(spaced(e), tokens(e))))
    rule = pick(rng, [f"use at least {lo} words", f"answer in no fewer than {lo} words",
                      f"your response must contain at least {lo} words", f"explain it in {lo} words or more",
                      f"give me at least {lo} words, with the working", f"write a minimum of {lo} words"])
    got = render_for(lo)(t, rng)
    if not got:
        got = ([e], [("words", lo, None)], [], [])
    return build(rng, t, rule, got, follow=[same_rule(render_for(lo), ALL_TASKS, prev=t)] + changes(rng, t, skip=("normal",)))


@family("instructions", 3)
def exact_sentences(rng):
    """Exactly 1, 2 or 3 sentences."""
    def render_for(n):
        def render(t, r):
            if n == 1:
                says = t.sentences(r)
            elif n == 2:
                lines = t.lines(r)
                says = [f"{lines[-2]} {lines[-1]}"]
            else:
                lines = t.lines(r)
                if len(lines) < 3:
                    lines = [pick(r, ["Here is the working.", "This is how it goes."])] + lines
                says = [" ".join(lines[-3:])]
            return list(dict.fromkeys(says)), [("sentences", n, n)], [], []
        return render

    n = rng.choice([1, 1, 2, 2, 3])
    t = draw_task(rng, ALL_TASKS)
    word = {1: "one", 2: "two", 3: "three"}[n]
    if n == 1:
        rule = pick(rng, ["keep it to one sentence", "answer in a single sentence", "one sentence only",
                          "your response should contain exactly 1 sentence", "reply in exactly one sentence",
                          "just one sentence please"])
    else:
        rule = pick(rng, [f"answer in exactly <{n}|{word}> sentences", f"your response should contain exactly {n} sentences",
                          f"{word} sentences, no more and no fewer", f"use {word} sentences exactly",
                          f"reply with exactly {word} sentences", f"write <{n}|{word}> sentences, not more"])
    return build(rng, t, rule, render_for(n)(t, rng),
                 follow=[same_rule(render_for(n), ALL_TASKS, prev=t)] + changes(rng, t, skip=("sentence",) if n == 1 else ()))


# ------------------------------------------------------------------------------------------------- case and marks


def _caps(t, r):
    return [s.upper() for s in t.sentences(r)], [("upper",)], [], []


@family("instructions", 3)
def all_capitals(rng):
    """The whole reply in capital letters."""
    t = draw_task(rng, ALL_TASKS)
    rule = pick(rng, ["all caps", "all caps please", "answer in capital letters", "reply in capitals only",
                      "your entire response must be in capital letters", "write your whole reply in uppercase",
                      "use only capital letters in your answer", "your answer should be in English and in all capital "
                      "letters", "everything in caps, like you are shouting"])
    return build(rng, t, rule, _caps(t, rng), follow=[same_rule(_caps, ALL_TASKS, prev=t)] + changes(rng, t, skip=("caps",)))


def _small(t, r):
    return [s.lower() for s in t.sentences(r)], [("lower",)], [], []


@family("instructions", 2)
def all_small(rng):
    """The whole reply in small letters."""
    t = draw_task(rng, ALL_TASKS)
    rule = pick(rng, ["all lowercase", "all lowercase please, no capitals", "no capital letters at all",
                      "write your reply in small letters only", "your entire response should be in lowercase letters. "
                      "No capital letters are allowed", "answer in lowercase", "don't use any capital letters",
                      "your whole answer must be in lower case"])
    return build(rng, t, rule, _small(t, rng), follow=[same_rule(_small, ALL_TASKS, prev=t)] + changes(rng, t, skip=("lower",)))


_COMMA_TASKS = LIST_TASKS + [t_compare, t_compare, t_convert, t_shop, t_change]


def _no_commas(t, r):
    if t.kind == "num":
        says = [t.working(r, comma=False)]
    else:
        says = t.sentences(r, comma=False)
    return says, [("without", ",")], [], []


@family("instructions", 2)
def no_commas(rng):
    """No commas anywhere, on answers that would otherwise have them."""
    t = draw_task(rng, _COMMA_TASKS)
    rule = pick(rng, ["no commas", "no commas please", "do not use any commas in your response",
                      "don't use a single comma", "avoid commas completely", "no commas anywhere in the reply",
                      "your response must not contain any commas", "write it without commas"])
    return build(rng, t, rule, _no_commas(t, rng),
                 follow=[same_rule(_no_commas, _COMMA_TASKS, prev=t)] + changes(rng, t, skip=("json",)))


def _one_cap(t, r):
    if t.kind == "list" or (t.kind == "num" and not (t.unit or t.cash)):
        return None
    if t.kind == "num":
        a = t.a(words=True)
        num, unit = a.split(" ", 1)
        a = f"{num} {unit.upper()}"
    else:
        a = t.a().upper()
    says = [cap(f.format(a=a)) for f in t.forms]
    says = [s for s in says if len(re.findall(r"\b[A-Z]{2,}\b", s)) == 1]
    return (says, [("caps_words", 1, 1)], [], []) if says else None


@family("instructions", 1)
def one_capital_word(rng):
    """Exactly one word in capitals: the unit or the answer word."""
    t, got = fit(rng, ALL_TASKS, _one_cap)
    rule = pick(rng, ["exactly one word in all caps<, the key word|>", "write exactly one word of your reply in capital "
                      "letters", "in your response, exactly one word should appear in all capital letters",
                      "put the most important word in capitals, and only that one",
                      "use capitals for one word only: the unit or the answer",
                      "one word in caps, no more"])
    return build(rng, t, rule, got,
                 follow=[same_rule(_one_cap, ALL_TASKS, prev=t)] + changes(rng, t, skip=("caps",)))


# ------------------------------------------------------------------------------------------------- words


_OPENINGS = ["Answer:", "Result:", "Here it is:", "My answer:", "Okay.", "Got it.", "Right,", "Well,", "So",
             "Simple:", "Done:", "Short answer:", "Alright.", "Easy one:", "Final answer:"]


def _opening(phrase):
    def render(t, r):
        says = []
        for sent in t.sentences(r):
            if phrase[-1] in ":.":
                says.append(f"{phrase} {sent}")
            else:
                says.append(f"{phrase} {low(sent)}")
        return says, [("starts", phrase)], [], [phrase]
    return render


@family("instructions", 2)
def start_with(rng):
    """Begin with an exact word or phrase given in quotes."""
    phrase = pick(rng, _OPENINGS)
    t = draw_task(rng, ALL_TASKS)
    q = f'"{phrase}"'
    rule = pick(rng, [f"start your reply with {q}", f"begin your response with the exact words {q}",
                      f"your answer must start with {q}", f"open with {q}", f"the first word of your reply should be {q}"
                      if " " not in phrase else f"the first words of your reply should be {q}",
                      f"start with {q}, then the answer", f"kick off your reply with {q}"])
    return build(rng, t, rule, _opening(phrase)(t, rng),
                 follow=[same_rule(_opening(phrase), ALL_TASKS, prev=t)] + changes(rng, t))


_CLOSINGS = ["Over and out.", "Hope that helps.", "Is there anything else I can help with?", "That is all.", "Done.",
             "Any other questions?", "Let me know if you need more.", "End of answer.", "Hope this is useful!",
             "That's my answer.", "Case closed."]


def _closing(phrase):
    def render(t, r):
        return [f"{s} {phrase}" for s in t.sentences(r)], [("ends", phrase)], [], [phrase]
    return render


@family("instructions", 2)
def end_with(rng):
    """Finish with an exact phrase given in quotes, nothing after it."""
    phrase = pick(rng, _CLOSINGS)
    t = draw_task(rng, ALL_TASKS)
    q = f'"{phrase}"'
    rule = pick(rng, [f"finish your response with this exact phrase: {q}. No other words should follow it",
                      f"end your reply with {q}", f"sign off with {q}", f"your last words must be {q}",
                      f"close with the exact phrase {q} and nothing after it", f"always end with {q}",
                      f"put {q} at the very end"])
    rule = rule.replace(f'{q}. No', f'{q} No')
    return build(rng, t, rule, _closing(phrase)(t, rng),
                 follow=[same_rule(_closing(phrase), ALL_TASKS, prev=t)] + changes(rng, t))


_PREFIX = {"clearly": "Clearly", "indeed": "Indeed", "calculation": "By my calculation", "count": "By my count",
           "reckoning": "By my reckoning", "fact": "In fact", "short": "In short", "simply": "Put simply"}


def _core(t, word):
    a = t.a()
    if word == "exactly":
        return None if t.kind != "num" else f"{cap(t.subject)} {t.be} exactly {a}."
    if t.kind == "yes":
        return f"The {word} is {a} because {t.fact}."
    return f"The {word} is {a}."


def _uses(words, twice=False):
    def render(t, r):
        if twice:
            w = words[0]
            says = [f"The {w} is {t.a()}, and I have checked that {w}.", f"My {w} is {t.a()}. That {w} comes from Veri."]
            return says, [("has", w, 2, 2)], [], [w]
        cores = [w for w in words if w in ("result", "answer", "exactly")]
        pres = [w for w in words if w in _PREFIX]
        if cores:
            c = _core(t, cores[0])
            if c is None:
                return None
            bodies = [c]
        else:
            bodies = t.sentences(r)
        if pres:
            bodies = [f"{_PREFIX[pres[0]]}, {low(b)}" for b in bodies]
        says = [b for b in bodies if all(re.search(rf"\b{w}\b", b, re.I) for w in words)]
        return (says, [("has", w) for w in words], [], list(words)) if says else None
    return render


@family("instructions", 2)
def use_the_word(rng):
    """Include a given word, two given words, or one word exactly twice."""
    k = rng.randrange(3)
    if k == 0:
        words = [pick(rng, list(_PREFIX) + ["result", "answer", "exactly"])]
        w = f'"{words[0]}"'
        rule = pick(rng, [f"include the word {w}", f"use the word {w} somewhere in your answer",
                          f"your response must contain the word {w}", f"make sure you say {w}",
                          f"work the word {w} into your reply"])
    elif k == 1:
        words = [pick(rng, list(_PREFIX)), pick(rng, ["result", "answer", "exactly"])]
        rng.shuffle(words)
        w1, w2 = (f'"{x}"' for x in words)
        rule = pick(rng, [f"include the words {w1} and {w2}", f"use both {w1} and {w2} in your answer",
                          f"your response must contain the keywords {w1} and {w2}",
                          f"make sure the words {w1} and {w2} both appear"])
    else:
        words = [pick(rng, ["answer", "result"])]
        w = f'"{words[0]}"'
        rule = pick(rng, [f"use the word {w} exactly twice", f"the word {w} should appear exactly 2 times",
                          f"say {w} twice, no more and no less", f"in your response, the word {w} must appear exactly two times"])
    render = _uses(words, twice=k == 2)
    t, got = fit(rng, ALL_TASKS, render)
    return build(rng, t, rule, got,
                 follow=[same_rule(render, ALL_TASKS, prev=t)] + changes(rng, t))


_AVOIDABLE = ["is", "the", "it", "total", "that", "answer", "are", "each", "you", "change", "they", "years", "a"]


def _avoids(words):
    def render(t, r):
        pool = list(dict.fromkeys(t.sentences(r) + short_replies(t)))
        pool = [s for s in pool if spaced(s) >= 3 and not s.startswith(("So ", "In short", "Put simply", "Worked",
                                                                         "Having", "All told", "By my"))]
        says = [s for s in pool if not any(re.search(rf"(?<!\w){re.escape(w)}(?!\w)", s, re.I) for w in words)]
        return (says[:5], [("no_word", *words)], [], list(words)) if says else None
    return render


@family("instructions", 2)
def avoid_the_word(rng):
    """Do not use one or two given words that the plain answer would use."""
    for _ in range(300):
        t = draw_task(rng, ALL_TASKS)
        plain = " ".join(t.sentences(rng)).lower()
        used = [w for w in _AVOIDABLE if re.search(rf"\b{w}\b", plain)]
        if not used:
            continue
        words = rng.sample(used, min(len(used), rng.choice([1, 1, 2])))
        if _avoids(words)(t, rng):
            break
    qs = [f'"{w}"' for w in words]
    if len(words) == 1:
        rule = pick(rng, [f"do not use the word {qs[0]}", f"don't say {qs[0]} anywhere", f"avoid the word {qs[0]}",
                          f"your response must not include the word {qs[0]}", f"no {qs[0]} in your reply"])
    else:
        rule = pick(rng, [f"do not use the words {qs[0]} or {qs[1]}", f"avoid the words {qs[0]} and {qs[1]}",
                          f"your response must not include the words {qs[0]} or {qs[1]}",
                          f"don't say {qs[0]} or {qs[1]} anywhere"])
    return build(rng, t, rule, _avoids(words)(t, rng),
                 follow=[same_rule(_avoids(words), ALL_TASKS, prev=t)] + changes(rng, t))


def _whole_small(t) -> bool:
    return t.kind == "num" and F(t.value).denominator == 1 and 0 < t.value < 1000


def _spelled(t, r):
    if not _whole_small(t):
        return None
    a = f"{in_words(int(t.value))} {unit_word(t)}".strip()
    says = [cap(f.format(a=a)) for f in t.forms]
    says = [s for s in says if not re.search(r"\d", s)] or [cap(a) + "."]
    return says, [("without", *"0123456789")], [], []


@family("instructions", 2)
def spelled_out(rng):
    """The number written in words, no digits."""
    t = draw_task(rng, NUM_TASKS, _whole_small)
    rule = pick(rng, ["write the number in words, no digits", "spell out the number", "do not use any digits in your "
                      "response", "no numerals please, write numbers as words", "give the answer in words, not figures",
                      "your reply must not contain a single digit", "spell the answer out in letters"])
    return build(rng, t, rule, _spelled(t, rng),
                 follow=[same_rule(_spelled, NUM_TASKS, _whole_small, prev=t)] + changes(rng, t, skip=("words",)))


_PAIRS = [("My answer is yes.", "My answer is no."), ("Yes.", "No."), ("YES", "NO"), ("True", "False"),
          ("The answer is yes.", "The answer is no."), ("Yes, definitely.", "No, definitely not."),
          ("Affirmative.", "Negative."), ("yes", "no")]


def _choice(opts):
    def render(t, r):
        if t.kind == "yes" and len(opts) == 2:
            return [opts[0] if t.value else opts[1]], [("one_of", list(opts))], [], list(opts)
        return None
    return render


@family("instructions", 2)
def fixed_choice(rng):
    """Answer with one of a few fixed texts: yes or no sentences, or one of the names."""
    if rng.random() < 0.3:
        t = t_oldest(rng)
        names = re.findall(r"[A-Z][a-z]+(?= is \d)", spin(rng, t.q))
        opts = [f'"{n}"' for n in names]
        rule = pick(rng, [f"answer with one of these exactly: {and_list(opts, 'or')}",
                          f"reply with just one of {and_list(opts, 'or')}, nothing else",
                          f"your answer must be exactly one of the following: {', '.join(opts)}"])
        return Problem(ask=asks(rng, rule, t.q), program=t.program, expect=t.expect, say=[t.value],
                       obey=[("one_of", names)], keep=names,
                       follow=changes(rng, t, skip=("short",), n=2))
    opts = pick(rng, _PAIRS)
    t = t_compare(rng)
    a, b = (f'"{o}"' for o in opts)
    rule = pick(rng, [f"answer with one of these exactly: {a} or {b}",
                      f"answer with one of the following options: {a}, {b}",
                      f"reply with exactly {a} or {b}, nothing else", f"choose one: {a} or {b}",
                      f"your entire response must be either {a} or {b}",
                      f"only say {a} or {b}"])
    return build(rng, t, rule, _choice(opts)(t, rng), follow=[same_rule(_choice(opts), [t_compare], prev=t)] + changes(rng, t, n=1))


# ------------------------------------------------------------------------------------------------- layout


def _json(keys):
    def render(t, r):
        if keys == ["value", "unit"]:
            if t.kind != "num" or not (t.unit or t.cash):
                return None
            obj = {"value": jval(t), "unit": unit_word(t)}
        elif keys == ["answer", "reason"]:
            if t.kind != "yes":
                return None
            obj = {"answer": t.a(), "reason": cap(t.fact) + "."}
        elif keys == ["items", "count"]:
            if t.kind != "list":
                return None
            obj = {"items": jval(t), "count": len(t.value)}
        else:
            obj = {keys[0]: jval(t)}
        return [json.dumps(obj)], [("json", keys)], [], keys
    return render


@family("instructions", 2)
def json_reply(rng):
    """One JSON object with exactly the keys the question gives."""
    keys = pick(rng, [[pick(rng, ["answer", "result", "value"])], ["value", "unit"], ["answer", "reason"],
                      ["items", "count"]])
    render = _json(keys)
    t, got = fit(rng, ALL_TASKS, render)
    ks = [f'"{k}"' for k in keys]
    if len(keys) == 1:
        rule = pick(rng, [f"reply in JSON with one key, {ks[0]}", f"json only pls, key {ks[0]}",
                          f"your entire output should be a JSON object with the key {ks[0]}",
                          f"answer as a JSON object that has just the key {ks[0]}",
                          f"format the reply as JSON: a single key {ks[0]}"])
    else:
        rule = pick(rng, [f"reply in JSON with exactly the keys {ks[0]} and {ks[1]}",
                          f"json only, with the keys {ks[0]} and {ks[1]}",
                          f"your entire output should be a JSON object with two keys: {ks[0]} and {ks[1]}",
                          f"give me a JSON object with {ks[0]} and {ks[1]}, nothing else"])
    return build(rng, t, rule, got, follow=[same_rule(render, ALL_TASKS, prev=t)] + changes(rng, t, skip=("json",)))


def _items(t, r, n, intro=True, items=True):
    """n lines for a list: the items of a list answer, or the working with the answer last."""
    w = t.what or t.subject
    if items and t.kind == "list" and len(t.value) == n and r.random() < 0.6:
        return list(t.value)
    lines = t.lines(r)
    if len(lines) == n:
        return lines
    if intro and len(lines) + 1 == n:
        return [pick(r, [f"We want {w}.", f"The question asks for {w}.", f"First I note what we need: {w}."])] + lines
    return None


def _bullets(n):
    def render(t, r):
        got = _items(t, r, n)
        return (["\n".join("* " + x for x in got)], [("bullets", n)], [], []) if got else None
    return render


@family("instructions", 2)
def bullet_points(rng):
    """Exactly N markdown bullet points: the steps, or the items of a list answer."""
    n = rng.randint(2, 4)
    t, got = fit(rng, ALL_TASKS, _bullets(n))
    rule = pick(rng, [f"answer in exactly {_n(n)} bullet points", f"use {_n(n)} markdown bullets, like * this",
                      f"your answer must contain exactly {n} bullet points. Use markdown bullets such as: * This is a "
                      f"point", f"{_n(n)} bullets, no more", f"give me {n} bullet points and nothing else",
                      f"lay it out as {_n(n)} bullet points"])
    return build(rng, t, rule, got,
                 follow=[same_rule(_bullets(n), ALL_TASKS, prev=t)] + changes(rng, t, skip=("bullets",)))


def _numbered(n):
    def render(t, r):
        got = _items(t, r, n, items=False)
        if not got:
            return None
        return ["\n".join(f"{k}. {x}" for k, x in enumerate(got, 1))], [("numbered", n)], list(range(1, n + 1)), []
    return render


@family("instructions", 2)
def numbered_steps(rng):
    """A numbered list of exactly N lines, the last one the answer."""
    n = rng.randint(2, 4)
    render = _numbered(n)
    t, got = fit(rng, ALL_TASKS, render)
    rule = pick(rng, [f"answer as a numbered list of exactly {_n(n)} steps, the last one the answer",
                      f"give me {_n(n)} numbered steps, ending with the answer", f"use a numbered list with {n} items",
                      f"your response must be a numbered list of {n} lines, the final line giving the answer",
                      f"show it in {_n(n)} numbered steps"])
    return build(rng, t, rule, got, follow=[same_rule(render, ALL_TASKS, prev=t)] + changes(rng, t, skip=("bullets",)))


def _titled(t, r):
    return [f"<<{t.title}>>\n{s}" for s in t.sentences(r)], [("title",)], [], []


@family("instructions", 2)
def with_a_title(rng):
    """A title in double angle brackets on the first line, then the answer."""
    t = draw_task(rng, ALL_TASKS)
    rule = pick(rng, ["give your answer a title wrapped in double angular brackets, such as @L@title@R@",
                      "start with a title in double angle brackets, like @L@My title@R@",
                      "put a title on the first line, in @L@ and @R@", "your response must have a title, wrapped in "
                      "double angle brackets, e.g. @L@answer@R@", "add a title in @L@double angle brackets@R@ first"])
    return build(rng, t, rule, _titled(t, rng), follow=[same_rule(_titled, ALL_TASKS, prev=t)] + changes(rng, t))


def _sections(mark, n):
    def render(t, r):
        w = t.what or t.subject
        lines = t.lines(r)
        parts = [" ".join(lines[:-1]), lines[-1]]
        if n == 3:
            parts = [pick(r, [f"We want {w}.", f"The question asks for {w}."])] + parts
        return ["\n".join(f"{mark} {k}\n{p}" for k, p in enumerate(parts, 1))], [("sections", mark, n)], \
            list(range(1, n + 1)), [mark]
    return render


@family("instructions", 1)
def in_sections(rng):
    """2 or 3 sections, each opening with a marker and its number on its own line."""
    n, mark = rng.choice([2, 3]), pick(rng, ["SECTION", "PART", "Section", "Part", "STEP"])
    t = draw_task(rng, ALL_TASKS)
    m = f'"{mark}"'
    rule = pick(rng, [f"your response must have {n} sections. Mark the beginning of each section with {m} and its number",
                      f"split the reply into {_n(n)} parts, each starting with {m} and its number on its own line",
                      f'use {_n(n)} sections headed "{mark} 1", "{mark} 2" and so on',
                      f"answer in {_n(n)} sections; begin each with {m} followed by the section number"])
    return build(rng, t, rule, _sections(mark, n)(t, rng),
                 follow=[same_rule(_sections(mark, n), ALL_TASKS, prev=t)] + changes(rng, t))


def _postscript(t, r):
    if t.other:
        ps = pick(r, [f"P.S. That is the same as {t.other[0]}.", f"P.S. In other words, {t.other[0]}."])
    else:
        ps = "P.S. " + t.steps[0]
    main = [cap(t.a()) + "."] if t.kind == "yes" else t.sentences(r)
    return [f"{s}\n{ps}" for s in main], [("postscript",)], [], ["P.S."]


@family("instructions", 1)
def with_postscript(rng):
    """The answer, then a last line that begins "P.S." and adds one more fact."""
    t = draw_task(rng, ALL_TASKS + [t_trip, t_convert])
    rule = pick(rng, ['at the end of your response, add a postscript starting with "P.S."',
                      'finish with a "P.S." line', 'add a postscript that begins with "P.S."',
                      'end with a short "P.S." that adds one more fact'])
    return build(rng, t, rule, _postscript(t, rng), follow=[same_rule(_postscript, ALL_TASKS, prev=t)] + changes(rng, t))


def _quoted(t, r):
    return ['"' + s + '"' for s in t.sentences(r)], [("quoted",)], [], []


@family("instructions", 1)
def in_quotes(rng):
    """The whole reply wrapped in double quotation marks."""
    t = draw_task(rng, ALL_TASKS)
    rule = pick(rng, ["wrap your entire response in double quotation marks", "put the whole reply in quotes",
                      "your answer should be enclosed in double quotes", "quote marks around the whole answer pls",
                      "put your reply inside double quotes"])
    return build(rng, t, rule, _quoted(t, rng), follow=[same_rule(_quoted, ALL_TASKS, prev=t)] + changes(rng, t, skip=("quoted",)))


# tasks kept out of the shared pool: their answers want a stated rounding or form


@task_of
def t_share(rng):
    """What share of a group does something: a fraction, a decimal, a percentage."""
    n = rng.choice([8, 16, 20, 25, 32, 40, 50, 80])  # a share that ends as a decimal
    k = rng.randint(2, n - 1)
    while F(k, n).denominator == 1:
        k = rng.randint(2, n - 1)
    who = pick(rng, ["walk to school", "own a bike", "play chess", "wear glasses", "take the bus", "have a dog"])
    group = pick(rng, ["a class", "a club", "a team", "an office", "a group"])
    q = pick(rng, [f"In {group} of {n}, {k} {who}. What share of them {who}?",
                   f"{k} out of {n} people in {group} {who}. What fraction is that?",
                   f"Of the {n} people in {group}, {k} {who}. What part of the {group.split()[-1]} is that?"])
    v = F(k, n)
    return Task(q=q, program=f"answer {k} / {n}", expect=vnum(v), kind="num", value=v, subject="the share",
                title="Share", forms=["The share is {a}.", "It is {a}.", "That is {a} of them."],
                steps=[f"The share is {k} divided by {n}."],
                other=(f"{v.numerator}/{v.denominator}", [v.numerator, v.denominator]),
                full=f"answer (share: {k} / {n}, top: {k} div gcd({k}, {n}), bottom: {n} div gcd({k}, {n}))",
                full_expect=f"(share: {vnum(v)}, top: {v.numerator}, bottom: {v.denominator})")


@task_of
def t_rate(rng):
    """An average speed that does not come out whole."""
    t = rng.choice([3, 6, 7, 9, 11, 12])
    d = rng.randint(20, 400)
    while (d * 10) % t == 0:
        d = rng.randint(20, 400)
    who = pick(rng, ["cyclist", "runner", "boat", "hiker", "skater"])
    q = pick(rng, [f"A {who} covers {d} kilometres in {plural(t, 'hour')}. What is the average speed in kilometres per hour?",
                   f"What is the average speed of a {who} that goes {d} kilometres in {plural(t, 'hour')}, in kilometres per hour?"])
    v = dec(F(d, t), 2)  # the division never ends, so the program rounds it
    return Task(q=q, program=f"let distance = {d}\nlet hours = {t}\nanswer round(distance / hours, 2)", expect=vnum(v),
                kind="num", value=v, approx=True, exact=F(d, t), unit="kilometre per hour", subject="the average speed",
                title="Average speed", forms=["The average speed is {a}.", "That is {a}.", "It averages {a}."],
                steps=["Speed is distance divided by time.", f"{d} divided by {t} is about {vnum(v)}."])


def _two_forms(t, r):
    if not t.other:
        return None
    if t.redo is t_share:
        first = pick(r, [f"As a decimal it is {t.num()}.", f"The share is {t.num()} as a decimal."])
        second = pick(r, [f"As a fraction it is {t.other[0]}.", f"The share is {t.other[0]} as a fraction."])
    else:
        first, second = t.sentence(r), pick(r, [f"That is the same as {t.other[0]}.", f"In other words, that is {t.other[0]}."])
    return [f"{first}\n******\n{second}"], [("split", "******", 2)], [], []


def _forms_named(t) -> str:
    if t.redo is t_share:
        return "as a decimal and as a fraction"
    return f"in {unit_word(t)} and in {t.other[0].split(' ', 1)[1]}"


@family("instructions", 1)
def two_forms_divided(rng):
    """The answer in two forms, separated by a line of six asterisks."""
    t, got = fit(rng, [t_trip, t_convert, t_share], _two_forms)
    two = _forms_named(t)
    rule = pick(rng, [f"give the answer in two forms, {two}, separated by 6 asterisks: ******",
                      f"answer {two}. Put a line of six asterisks (******) between the two",
                      f"two forms of the answer please ({two}), split by ******",
                      f"your response must hold two answers, {two}, separated by six asterisk symbols: ******"])
    return build(rng, t, rule, got, follow=[same_rule(_two_forms, [t_trip, t_convert, t_share], prev=t)] + changes(rng, t))


def _highlight(n):
    def render(t, r):
        if n == 1:
            a = t.a()
            if t.kind == "yes":
                return [f"*{cap(a)}*, {t.fact}."], [("highlights", 1, 1)], [], []
            return [cap(f.format(a=f"*{a}*")) for f in t.forms if not f.startswith("{a}")] or None, \
                [("highlights", 1, 1)], [], []
        if t.kind == "yes":
            return None
        *head, last = t.subject.split(" ")
        s = " ".join(head + [f"*{last}*"])
        return [f"{cap(s)} {t.be} *{t.a()}*."], [("highlights", 2, 2)], [], []
    return render


@family("instructions", 2)
def highlighted(rng):
    """The answer marked with asterisks, once or twice."""
    n = rng.choice([1, 1, 2])
    t, got = fit(rng, ALL_TASKS, _highlight(n), lambda t: n == 1 or t.subject[:1].islower())
    if n == 1:
        rule = pick(rng, ["highlight the answer with markdown, like *this*", "put the answer in *asterisks*",
                          "mark the key part of your reply with asterisks, e.g. *42*",
                          "highlight exactly one section of your answer with markdown, i.e. *highlighted section*",
                          "bold the answer with single asterisks, *like so*"])
    else:
        rule = pick(rng, ["highlight exactly 2 parts of your reply with asterisks, like *this*",
                          "mark two things with *asterisks*: what is asked and the answer",
                          "highlight at least 2 sections with markdown, i.e. *highlighted section*, and no more than 2"])
    ok = (lambda t: n == 1 or t.subject[:1].islower())
    return build(rng, t, rule, got, follow=[same_rule(_highlight(n), ALL_TASKS, ok, prev=t)] + changes(rng, t))


def _paragraphs(divider):
    def render(t, r):
        sep = "\n\n" if divider is None else "\n***\n"
        first = explain(t, r).rsplit(" So ", 1)[0]
        return [first + sep + t.lines(r)[-1]], [("paragraphs", 2) if divider is None else ("paragraphs", 2, "***")], [], []
    return render


@family("instructions", 2)
def two_paragraphs(rng):
    """Two paragraphs, the working and then the answer, split by an empty line or by ***."""
    divider = rng.choice([None, "***"])
    t = draw_task(rng, ALL_TASKS)
    if divider is None:
        rule = pick(rng, ["answer in two paragraphs, the working first and then the answer, with an empty line between them",
                          "there should be 2 paragraphs, separated by a blank line: first the working, then the answer",
                          "write exactly two paragraphs. Put the working in the first and the answer in the second"])
    else:
        rule = pick(rng, ["there should be 2 paragraphs, the working and then the answer. Paragraphs are separated with "
                          "the markdown divider: ***", "two paragraphs split by *** please: working, then answer",
                          "give me two paragraphs, the second one just the answer, with *** between them"])
    return build(rng, t, rule, _paragraphs(divider)(t, rng),
                 follow=[same_rule(_paragraphs(divider), ALL_TASKS, prev=t)] + changes(rng, t))


def _layout(how):
    def render(t, r):
        items = list(t.value)
        if how == "semi":
            text = "; ".join(items)
        elif how == "lines":
            text = "\n".join(items)
        elif how == "down":
            items = sorted(items, key=lambda x: (int(x) if x.isdigit() else 0, x), reverse=True)
            text = ", ".join(items)
        else:
            text = and_list(items)
        return [text], [("is", text)] + ([("lines", len(items), len(items))] if how == "lines" else []), [], []
    return render


@family("instructions", 2)
def list_layout(rng):
    """A list answer laid out as asked: semicolons, one per line, descending order, or with "and"."""
    how = pick(rng, ["semi", "lines", "down", "and"])
    t = draw_task(rng, LIST_TASKS)
    names = t.redo is t_names
    rule = {"semi": ["list them separated by semicolons and nothing else", "just the items, separated by ;",
                     "separate the items with semicolons, no other text"],
            "lines": ["one item per line, nothing else", "put each one on its own line, no other words",
                      "list them one per line with no extra text"],
            "down": ([f"list them in reverse alphabetical order, separated by commas, nothing else",
                      "from Z to A please, just the names with commas"] if names else
                     ["list them in descending order, separated by commas, nothing else",
                      "largest first, just the numbers separated by commas"]),
            "and": ['just the list, with commas and "and" before the last one',
                    'only the items, written like "a, b and c"']}[how]
    rule = pick(rng, rule)
    ok = (lambda u: (u.redo is t_names) == names) if how == "down" else (lambda u: True)
    return build(rng, t, rule, _layout(how)(t, rng),
                 follow=[same_rule(_layout(how), LIST_TASKS, ok, prev=t)] + changes(rng, t, skip=("short",)))


def rounded(t: Task, places: int = 0, scale: str = "") -> tuple[str, str]:
    """The task's program rounding its answer (times `scale`, as " * 100"), and what Veri prints for it."""
    head, last = t.program.rsplit("answer ", 1)
    inner = m.group(1) if (m := re.fullmatch(r"round\((.*), \d+\)", last.strip())) else last.strip()
    v = F(t.exact if t.exact is not None else t.value) * (100 if scale else 1)
    return f"{head}answer round({inner}{scale}{f', {places}' if places else ''})", vnum(dec(v, places))


def _fmt_sentences(t, r, shown: str) -> list[str]:
    """The task's sentences with the number written as `shown` (and the unit, if any)."""
    if t.cash:
        a = "$" + shown
    elif t.unit:
        a = f"{shown} {unit_word(t) if '.' not in shown else with_unit(2, t.unit).split(' ', 1)[1]}"
    else:
        a = shown
    return list(dict.fromkeys(cap(pick(r, t.forms).format(a=a)) for _ in range(4)))


def _form(how):
    def render(t, r):
        v = F(t.value) if t.kind == "num" else None
        if v is None:
            return None
        if how == "2dp":
            if t.redo not in (t_trip, t_rate, t_change, t_shop, t_percent, t_convert, t_average):
                return None
            shown = f"{float(dec(v, 2)):.2f}"
            return _fmt_sentences(t, r, shown), [("has", shown), ("no_match", r"\.\d(?!\d)|\.\d{3}")], [], [], \
                rounded(t, 2)
        if how == "pct":
            if t.redo is not t_share:
                return None
            prog = rounded(t, 0, " * 100")
            shown = prog[1] + "%"
            return [pick(r, [f"That is {shown} of them.", f"The share is {shown}.", f"It comes to {shown}."])], \
                [("has", shown), ("no_match", r"\.\d+ ?%")], [], [], prog
        if how == "frac":
            if t.redo is not t_share:
                return None
            shown = f"{v.numerator}/{v.denominator}"
            return [pick(r, [f"As a fraction it is {shown}.", f"The share is {shown}.", f"That is {shown} of them."])], \
                [("has", shown)], [], []
        if v.denominator != 1 or v < 1000:
            return None
        if how == "comma":
            shown = f"{int(v):,}"
            return _fmt_sentences(t, r, shown), [("has", shown), ("no_match", r"\d{4}")], [], []
        shown = str(int(v))
        return _fmt_sentences(t, r, shown), [("has", shown), ("without", ",")], [], []
    return render


_FORM_TASKS = {"2dp": [t_trip, t_rate, t_change, t_shop, t_rate], "pct": [t_share], "frac": [t_share],
               "comma": [t_convert, t_trip], "plain": [t_convert, t_trip]}


@family("instructions", 2)
def number_form(rng):
    """The number in a given form: 2 decimal places, a whole percentage, a fraction, with or without a thousands comma."""
    how = pick(rng, list(_FORM_TASKS))
    t, got = fit(rng, _FORM_TASKS[how], _form(how))
    rule = pick(rng, {
        "2dp": ["give the number to 2 decimal places", "round it to two decimal places", "show the answer with exactly "
                "two decimals", "write the number with 2 digits after the point"],
        "pct": ["give it as a percentage with no decimals", "as a whole percentage please", "answer as a percentage, "
                "rounded to a whole number"],
        "frac": ["give it as a fraction in lowest terms", "answer with a fraction, not a decimal", "as a simplified "
                 "fraction please"],
        "comma": ["write the number with a comma for the thousands", "use a thousands separator, like 1,000",
                  "format the number with commas, e.g. 12,500"],
        "plain": ["write the number with no thousands separator", "no commas in the number please, like 12500",
                  "don't put a comma in the number"]}[how])
    return build(rng, t, rule, got, follow=[same_rule(_form(how), _FORM_TASKS[how], prev=t)] + changes(rng, t, skip=("short",)))


# ------------------------------------------------------------------------------------------------- several at once


def _atoms(rng):
    """Instructions that can be put together: name -> (rule, obey, map of a reply, keep). A map returns the reply
    changed, and the rules pick out the replies that follow them all."""
    n_max = rng.randint(6, 10)
    w = pick(rng, ["clearly", "indeed", "count", "calculation", "short", "simply"])
    opening = pick(rng, ["Answer:", "Result:", "My answer:", "Short answer:", "Final answer:"])
    closing = pick(rng, ["Over and out.", "Hope that helps.", "That is all.", "Done."])
    tail = pick(rng, ["and that is final.", "according to my sums.", "and nothing more."])
    return {
        "caps": (pick(rng, ["answer in capital letters", "use all caps", "write the whole reply in uppercase"]),
                 [("upper",)], str.upper, []),
        "lower": (pick(rng, ["use only small letters", "all lowercase", "no capital letters at all"]),
                  [("lower",)], str.lower, []),
        "nocomma": (pick(rng, ["do not use any commas", "no commas", "leave out every comma"]),
                    [("without", ",")], None, []),
        "one": (pick(rng, ["keep it to one sentence", "use a single sentence", "answer in exactly one sentence"]),
                [("sentences", 1, 1)], None, []),
        "max": (pick(rng, [f"use at most {n_max} words", f"no more than {n_max} words", f"stay under {n_max + 1} words"]),
                [("words", None, n_max)], None, []),
        "word": (pick(rng, [f'include the word "{w}"', f'use the word "{w}"', f'make sure "{w}" appears']),
                 [("has", w)], lambda s: f"{_PREFIX[w]}, {low(s)}", [w]),
        "start": (pick(rng, [f'start with "{opening}"', f'begin your reply with "{opening}"']),
                  [("starts", opening)], lambda s: f"{opening} {s}", [opening]),
        "end": (pick(rng, [f'end with "{closing}"', f'finish with the exact phrase "{closing}"']),
                [("ends", closing)], lambda s: f"{s} {closing}", [closing]),
        "tail": (pick(rng, [f'end your sentence with "{tail}"', f'finish with the words "{tail}"']),
                 [("ends", tail)], lambda s: s[:-1] + " " + tail if s.endswith(".") else s, [tail]),
        "quoted": (pick(rng, ["wrap the whole reply in double quotes", "put it all in quotation marks"]),
                   [("quoted",)], lambda s: f'"{s}"', []),
        "digits": (pick(rng, ["no digits, write the number in words", "spell the number out"]),
                   [("without", *"0123456789")], None, []),
    }


# atoms that cannot go together: the case of an exact phrase, two endings, quotes around a set opening or ending
_CLASH = [{"caps", "lower"}, {"caps", "start"}, {"caps", "end"}, {"caps", "word"}, {"lower", "start"}, {"lower", "end"},
          {"end", "tail"}, {"quoted", "start"}, {"quoted", "end"}, {"quoted", "tail"}, {"one", "end"},
          {"word", "start"}, {"max", "end"}, {"max", "digits"}, {"caps", "tail"}, {"lower", "tail"}]
_ORDER = ["word", "start", "tail", "end", "caps", "lower", "quoted", "nocomma", "one", "max", "digits"]


def _base(t, r, digits, comma):
    """Plain replies to start from."""
    if digits:
        got = _spelled(t, r)
        return got[0] if got else []
    return list(dict.fromkeys(t.sentences(r, comma=comma) + short_replies(t, fill=False)))


def _combined(names, atoms):
    from core import obeys
    obey = [rule for n in names for rule in atoms[n][1]]
    keep = [k for n in names for k in atoms[n][3]]

    def render(t, r):
        out = []
        for s in _base(t, r, "digits" in names, "nocomma" not in names):
            for n in _ORDER:
                if n in names and atoms[n][2]:
                    s = atoms[n][2](s)
            if not obeys(s, obey) and s not in out:
                out.append(s)
        return (out[:5], obey, [], keep) if out else None
    return render


def _together(rng, k):
    """k instructions that do not clash, a task they suit, and the reply."""
    for _ in range(200):
        atoms = _atoms(rng)
        names = rng.sample(sorted(atoms), k)
        if any(c <= set(names) for c in _CLASH):
            continue
        render = _combined(names, atoms)
        try:
            t, got = fit(rng, ALL_TASKS, render, tries=60)
        except ValueError:
            continue
        rules = [spin(rng, atoms[n][0]) for n in names]
        return t, got, render, rules, names
    raise ValueError("no instructions fit together")


def _already(names) -> list[str]:
    """The changed instructions that would ask again for what the instructions already gave."""
    same = {"digits": "words", "caps": "caps", "lower": "lower", "quoted": "quoted", "one": "sentence", "max": "short"}
    return [same[n] for n in names if n in same]


def _join_rules(rng, rules) -> str:
    rules = [low(r) for r in rules]
    k = rng.randrange(3)
    if k == 0:
        return and_list(rules)
    if k == 1:
        return ". ".join(cap(r) for r in rules)
    return "; ".join(rules)


@family("instructions", 2)
def two_at_once(rng):
    """Two instructions together that do not clash."""
    if rng.random() < 0.2:  # just the number, rounded to 1 decimal place
        t = t_rate(rng)
        prog = rounded(t, 1)
        shown = f"{float(F(prog[1])):.1f}"
        rule = pick(rng, ["just the number, rounded to 1 decimal place", "only the number, to one decimal place",
                          "reply with the number alone, rounded to 1 decimal"])
        got = ([shown], [("number",), ("is", shown)], [], [], prog)

        def again(r):
            t2 = t_rate(r)
            while _same_numbers(t2, t):
                t2 = t_rate(r)
            p2 = rounded(t2, 1)
            s2 = f"{float(F(p2[1])):.1f}"
            return problem(t2, f"{pick(r, _SAME)} {spin(r, t2.q)}", ([s2], [("number",), ("is", s2)], [], [], p2))
        return build(rng, t, rule, got, follow=[again] + changes(rng, t, skip=("number", "short", "json")))
    t, got, render, rules, names = _together(rng, 2)
    return build(rng, t, _join_rules(rng, rules), got,
                 follow=[same_rule(render, ALL_TASKS, prev=t)] + changes(rng, t, skip=_already(names)))


@family("instructions", 1)
def three_at_once(rng):
    """Three instructions together."""
    t, got, render, rules, names = _together(rng, 3)
    return build(rng, t, _join_rules(rng, rules), got,
                 follow=[same_rule(render, ALL_TASKS, prev=t)] + changes(rng, t, skip=_already(names)))


# ------------------------------------------------------------------------------------------------- over several turns


def _one_sentence(t, r):
    return t.sentences(r), [("sentences", 1, 1)], [], []


# a standing format: what the user says (a clause that "from now on" can go before or after), the reply, the tasks
_STANDING = {
    "caps": (["answer in capital letters", "write everything in caps", "reply in uppercase only"], _caps, ALL_TASKS),
    "lower": (["use only small letters", "write in lowercase, no capitals", "reply in all lowercase"], _small, ALL_TASKS),
    "over": (['end every reply with "Over."', 'finish each answer with "Over."'], _closing("Over."), ALL_TASKS),
    "json": (['reply in JSON with the key "answer"', 'answer as a JSON object with one key, "answer"'], _json(["answer"]),
             ALL_TASKS),
    "number": (["reply with just the number", "give me only the number, no words"], _number, NUM_TASKS),
    "start": (['start every reply with "Answer:"', 'begin each answer with "Answer:"'], _opening("Answer:"), ALL_TASKS),
    "one": (["keep every reply to one sentence", "answer in a single sentence each time"], _one_sentence, ALL_TASKS),
    "nocomma": (["don't use any commas", "leave commas out of every reply"], _no_commas, ALL_TASKS),
    "quoted": (["put every reply in double quotes", "wrap each answer in quotation marks"], _quoted, ALL_TASKS),
}


def _standing_rule(rng, clause: str) -> str:
    forms = [f"<from now on|for the rest of this chat|until I say otherwise|from here on>, {clause}",
             f"for every question I ask from now on, {clause}"]
    if not clause.endswith('"'):  # a quoted text at the end would run into the time
        forms.append(f"{clause} <from now on|for the rest of this conversation|from here on>")
    return pick(rng, forms)


def _chain(name):
    """Follow-ups that go on under the same standing format, each drawing the next task: `_chain(name)(prev)`."""
    _, render, tasks = _STANDING[name]

    def after(prev):
        return same_rule(render, tasks, holds=True, more=after, prev=prev)
    return after


@family("instructions", 2)
def format_from_now(rng):
    """A standing format ("from now on, in capitals"), then more questions of different sorts under it."""
    name = pick(rng, list(_STANDING))
    clauses, render, tasks = _STANDING[name]
    t, got = fit(rng, tasks, render)
    rule = _standing_rule(rng, pick(rng, clauses))
    return build(rng, t, rule, got, follow=[_chain(name)(t)], holds=True)


_SWITCH = ["Actually,", "Change of plan:", "New rule:", "Scratch that:", "Forget the old rule:", "OK, switch:",
           "Let's change it up:", "Different rule now:"]


@family("instructions", 2)
def change_of_plan(rng):
    """A standing format, and in a later turn the user changes it; the replies after that follow the new one."""
    a, b = rng.sample(sorted(_STANDING), 2)
    clauses, render, tasks = _STANDING[a]
    t, got = fit(rng, tasks, render)

    def change_after(prev):
        return lambda r: change(r, prev)

    def change(r, prev):
        clauses_b, render_b, tasks_b = _STANDING[b]
        t2, got2 = fit(r, tasks_b, render_b, lambda u: not _same_numbers(u, prev))
        lead = pick(r, _SWITCH)
        clause = pick(r, clauses_b)
        rule = spin(r, f"<from now on|from here on|for the rest of the chat>, {clause}" if clause.endswith('"') else
                    f"{clause} <from now on|from here on|for the rest of the chat|instead>")
        q = spin(r, t2.q)
        ask = pick(r, [f"{lead} {low(rule)}{stop(rule)} {q}", f"{q} {lead} {low(rule)}{stop(rule)}"])
        return problem(t2, ask, got2, holds=True, follow=[_chain(b)(t2)])

    first = change_after(t)
    if rng.random() < 0.5:  # one more turn under the old format first
        first = same_rule(render, tasks, holds=True, more=change_after, prev=t)
    return build(rng, t, _standing_rule(rng, pick(rng, clauses)), got, follow=[first], holds=True)

"""Riddles: arithmetic trick questions whose quick answer is wrong and whose honest model gives the right one.

Every riddle is written in plain words of our own, with its numbers and its setting drawn at random. The program states
the riddle (the equation, the count, the simulation); `expect` is worked out here a second way, by brute force or exact
fractions.
"""

from __future__ import annotations

import functools
import itertools
import math
from fractions import Fraction as F

from core import Problem, an, dec, family, ordinal, people, pick, plural, spin, vnum

# ------------------------------------------------------------------------------------------------- helpers

LEAD = ("<||||||||Here's one that trips people up.|Quick riddle for you.|A little puzzle.|Try this one, and don't rush "
        "it.|This looks easy, but I'm not so sure.|My friend asked me this and we can't agree.|Careful, it's a trick "
        "question.|I saw this in a quiz.|Don't go with your first guess on this one.|A brain teaser for you.|My kid "
        "brought this home from school.|Riddle time.|We argued about this at dinner.>")
CLOSE = ("<|||||||||Most people get this wrong.|Think it through.|I want the exact answer.|My gut says it's simple.|Is "
         "it as simple as it looks?|What's your answer?|Show me how you'd work it out.|I keep second-guessing myself.>")

GIRLS = ["Ana", "Emma", "Sara", "Nora", "Lena", "Mia", "Yara", "Zoe", "Hana", "Rosa", "Julia", "Maya", "Ines", "Freya"]
BOYS = ["Ben", "Omar", "Leo", "Hugo", "Ivan", "Noah", "Lucas", "Diego", "Felix", "Jonas", "Kofi", "Tariq", "Milan"]
CUR = ["$", "€", "£"]


FOLLOW_LEADS = ["", "", "", "OK, ", "Right, ", "Thanks. ", "Got it. ", "Hmm, ", "One more: ", "Follow-up: ",
                "Interesting. ", "Wait, ", "Nice. ", "Okay, and "]
_LOWER = {"And", "So", "What", "How", "Which", "When", "Same", "Suppose", "Why", "Compare", "Then", "Wait", "Does",
          "Where", "Counting", "Fast", "Skip", "Isn't", "But", "Say", "Now", "For", "If", "On"}


def _lead_in(r, text: str) -> str:
    lead = r.choice(FOLLOW_LEADS)
    first = text.split(" ", 1)[0]
    if lead.endswith(", ") or lead.endswith("and "):
        if lead.endswith("and ") and first in ("And", "So"):
            text = text.split(" ", 1)[1]
            text = text[:1].upper() + text[1:]
            first = text.split(" ", 1)[0]
        if first in _LOWER or first.rstrip(",") in _LOWER:
            text = text[:1].lower() + text[1:]
        else:
            lead = lead[:-2] + ". " if lead.endswith(", ") else "Okay. "
    return lead + text


def _varied(f):
    """A follow-up whose question may open with a few words ("OK, ", "Thanks. ") that change nothing."""
    def g(r):
        p = f(r)
        p.ask = [_lead_in(r, a) for a in ([p.ask] if isinstance(p.ask, str) else p.ask)]
        p.follow = [_varied(x) for x in p.follow]
        return p
    return g


def riddle(weight: float = 1.0):
    """Register a riddle family; its follow-ups get the varied openings."""
    def wrap(fn):
        @functools.wraps(fn)
        def inner(rng):
            p = fn(rng)
            p.follow = [_varied(f) for f in p.follow]
            return p
        return family("riddles", weight)(inner)
    return wrap


def tell(rng, facts, q, iffs=(), shuffle=True) -> str:
    """The facts and the question in one of several orders, with an optional lead-in and closing line. Every fact is
    a whole sentence; `iffs` are one-sentence wordings of the whole riddle."""
    fs = [spin(rng, f) for f in facts]
    if shuffle:
        rng.shuffle(fs)
    r = rng.random()
    if iffs and r < 0.3:
        body = spin(rng, pick(rng, iffs))
    elif r < 0.75:
        body = " ".join(fs + [spin(rng, q)])
    else:
        body = " ".join([spin(rng, q)] + fs)
    return spin(rng, f"{LEAD} {body} {CLOSE}")


def asks(rng, facts, q, iffs=(), shuffle=True) -> list[str]:
    return [tell(rng, facts, q, iffs, shuffle) for _ in range(2)]


def says(rng, texts) -> list[str]:
    return [spin(rng, t) for t in texts]


def amt(x) -> str:
    """An amount as digits for a program: 12, 0.05, 1.10."""
    x = dec(x, 2)
    if x.denominator == 1:
        return str(x.numerator)
    c = abs(x * 100).numerator
    return ("-" if x < 0 else "") + f"{c // 100}.{c % 100:02d}"


def cash(x, sym: str) -> str:
    """$1.10, €3, £0.45."""
    return f"{sym}{amt(x)}"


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


def teller(rng):
    """Who tells it: (subject, possessive, 'is' form, name or None, he/she)."""
    if rng.random() < 0.4:
        return dict(s="I", p="my", o="me", be="am", was="was", has="have", n=None, he="I", self="myself")
    if rng.random() < 0.5:
        n = pick(rng, GIRLS)
        return dict(s=n, p=f"{n}'s", o=n, be="is", was="was", has="has", n=n, he="she", self="herself")
    n = pick(rng, BOYS)
    return dict(s=n, p=f"{n}'s", o=n, be="is", was="was", has="has", n=n, he="he", self="himself")


# ------------------------------------------------------------------------------------------------- total and gap

PAIRS = [("lamp", "lamp", "bulb", "bulb"), ("notebook", "notebook", "pencil", "pencil"),
         ("kite", "kite", "spool of string", "string"), ("cup", "cup", "saucer", "saucer"), ("coat", "coat", "hat", "hat"),
         ("sandwich", "sandwich", "apple", "apple"), ("picture frame", "frame", "postcard", "postcard"),
         ("bike lock", "lock", "bell", "bell"), ("phone case", "case", "charging cable", "cable"),
         ("loaf of bread", "bread", "jar of jam", "jam"), ("watch", "watch", "spare strap", "strap"),
         ("teapot", "teapot", "tea towel", "towel"), ("umbrella", "umbrella", "keyring", "keyring")]


@riddle(1.2)
def total_and_gap(rng):
    xd, xv, yd, yv = pick(rng, PAIRS)
    sym = pick(rng, CUR)
    y = F(rng.randint(1, 60) * 5, 100)
    d = F(rng.randint(1, 20)) if rng.random() < 0.7 else F(rng.randint(2, 30) * 50, 100)
    t = 2 * y + d
    x = y + d
    T, D, Y, X, W = (cash(v, sym) for v in (t, d, y, x, t - d))
    ax, ay = f"{an(xd)} {xd}", f"{an(yd)} {yd}"
    q = f"<How much is the {yd}|How much does the {yd} cost|What does the {yd} cost|What's the price of the {yd}>?"
    if rng.random() < 0.7:
        facts = [f"{cap(ax)} and {ay} cost {T} <together|in total|between them>.",
                 f"The {xd} costs {D} more than the {yd}."]
        iffs = [f"If {ax} and {ay} cost {T} <together|in total> and the {xd} is {D} <dearer|more expensive> than the "
                f"{yd}, <how much is the {yd}|what does the {yd} cost>?",
                f"<How much is the {yd}|What does the {yd} cost> if {ax} and {ay} cost {T} together and the {xd} costs "
                f"{D} more than the {yd}?"]
    else:
        w = teller(rng)
        facts = [f"{w['s']} <paid|spent> {T} on {ax} and {ay}<.| at <a market stall|the shop|a car boot sale>.>",
                 f"The {xd} <was|cost> {D} more than the {yd}."]
        iffs = [f"{w['s']} paid {T} for {ax} and {ay}, and the {xd} was {D} more than the {yd}: <how much was the "
                f"{yd}|what did the {yd} cost>?"]
        q = f"<How much was the {yd}|What did the {yd} cost>?"
    if rng.random() < 0.6:
        prog = (f"let cheaper = solution(solve {yv} + ({yv} + {amt(d)}) = {amt(t)} for {yv})\n"
                f"answer ({yv}: cheaper, {xv}: cheaper + {amt(d)})")
        exp = f"({yv}: {vnum(y)}, {xv}: {vnum(x)})"
    else:
        prog = f"answer solve [{xv} + {yv} = {amt(t)}, {xv} - {yv} = {amt(d)}] for [{xv}, {yv}]"
        exp = f"{xv} = {vnum(x)}, {yv} = {vnum(y)}"
    # a second route: every whole number of cents for the cheaper item
    assert [c for c in range(int(t * 100) + 1) if c + (c + d * 100) == t * 100] == [y * 100]

    def other(dd, xx, yy):
        def f(r2):
            return Problem(
                ask=[spin(r2, f"<And the {xd}?|So what does the {xd} cost?|And how much is the {xd}, then?|What's the "
                              f"{xd} on its own?|Then what's the price of the {xd}?>")],
                program=f"answer solution(solve {yv} + ({yv} + {amt(dd)}) = {amt(2 * yy + dd)} for {yv}) + {amt(dd)}",
                expect=vnum(xx),
                say=says(r2, [f"The {xd} costs {cash(xx, sym)}.", f"<That's|It's> {cash(xx, sym)} for the {xd}.",
                              f"{cash(xx, sym)}<, which is {cash(dd, sym)} more than the {yd}|>.",
                              f"The {xd} <is|comes to> {cash(xx, sym)}."]))
        return f

    def wrong(r2):
        tot = 2 * (t - d) + d
        return Problem(
            ask=[spin(r2, f"<Why isn't it|But isn't it just|Why can't it be|Wait, isn't it> {W}?"),
                 spin(r2, f"My first thought was {W}. What's wrong with that?")],
            program=(f"let {yv} = {amt(t - d)}\nlet {xv} = {yv} + {amt(d)}\n"
                     f"answer (total: {xv} + {yv}, over: {xv} + {yv} - {amt(t)})"),
            expect=f"(total: {vnum(tot)}, over: {vnum(tot - t)})",
            say=says(r2, [f"If the {yd} were {W}, the pair would cost {cash(tot, sym)}, which is {cash(tot - t, sym)} too "
                          f"much.", f"<Then|In that case> the total would be {cash(tot, sym)}, not {T}.",
                          f"{W} <for the {yd}|> makes the pair {cash(tot, sym)}<: too much|>."]))

    def change(r2):
        opts = [k for k in range(5, int(t * 100), 5) if (int(t * 100) - k) % 2 == 0 and F(k, 100) != d]
        d2 = F(pick(r2, opts), 100)
        y2 = (t - d2) / 2
        return Problem(
            ask=[spin(r2, f"<And|What> if the {xd} cost {cash(d2, sym)} more than the {yd}<, with the same total|>?"),
                 spin(r2, f"Same total, but the {xd} is {cash(d2, sym)} more than the {yd}. <How much is the {yd} "
                          f"now|And the {yd}>?")],
            program=f"answer solve {yv} + ({yv} + {amt(d2)}) = {amt(t)} for {yv}", expect=f"{yv} = {vnum(y2)}",
            say=says(r2, [f"Then the {yd} costs {cash(y2, sym)}.", f"The {yd} would be {cash(y2, sym)}.",
                          f"<That makes it|It's> {cash(y2, sym)}."]),
            follow=[other(d2, y2 + d2, y2)])

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False),
        program=prog, expect=exp,
        say=says(rng, [f"The {yd} costs {Y}<.|, and the {xd} {X}.>",
                       f"<It's|That's> {Y}<: the {xd} is the {yd} plus {D}, and the two make {T}|>.",
                       f"{Y}. <Then|That way> the {xd} is {X}, which is {D} more<.|, and the two add up to {T}.>",
                       f"Only {Y}<: the total holds the {yd}'s price twice and the gap once|>.",
                       f"The {yd} is {Y}<, and the {xd} {X}|>."]),
        follow=[other(d, x, y), wrong, change])


# ------------------------------------------------------------------------------------------------- doubling cover

COVERS = [("A patch of algae", "the pond", "covers"), ("Duckweed", "the lake", "covers"), ("Ivy", "the wall", "covers"),
          ("A spot of mould", "the slice of bread", "covers"), ("Moss", "the roof", "covers"),
          ("A yeast culture", "the jar", "fills"), ("Lichen", "the rock", "covers"), ("Clover", "the lawn", "covers"),
          ("A spill of foam", "the tank", "fills")]
SHARE = {1: "half", 2: "a quarter", 3: "an eighth"}


@riddle(1.0)
def doubling_cover(rng):
    thing, space, verb = pick(rng, COVERS)
    n = rng.randint(10, 60)
    k = rng.choices([1, 2, 3], [5, 3, 2])[0]
    full = "full" if verb == "fills" else "covered"
    sh = SHARE[k]
    facts = [f"{thing} doubles <in size|its area> every day.",
             f"It {verb} <all of |>{space} on day {n}."]
    q = f"<On which day|On what day|When> was {space} {sh} {full}?"
    iffs = [f"If {thing.lower()} doubles every day and {verb} {space} on day {n}, <on which day|when> was {space} {sh} "
            f"{full}?", f"{thing} doubles every day and {verb} {space} completely on day {n}. <So |>when was it {sh} "
            f"{full}?"]
    day = next(dd for dd in range(n + 1) if 2 ** dd * 2 ** k == 2 ** n)
    if rng.random() < 0.5:
        prog = f"answer find day in 1..{n} where 2^({n} - day) = {2 ** k}"
    else:
        prog = f"let whole = 2^{n}\nanswer find day in 1..{n} where 2^day = whole / {2 ** k}"

    def other(r2):
        k2 = pick(r2, [j for j in (1, 2, 3, 4) if j != k])
        s2 = {4: "1/16", **SHARE}[k2]
        return Problem(
            ask=[spin(r2, f"<And|What about> {s2} {full}?"), spin(r2, f"When was it {s2} {full}?")],
            program=f"answer find day in 1..{n} where 2^({n} - day) = {2 ** k2}", expect=f"day = {n - k2}",
            say=says(r2, [f"On day {n - k2}.", f"Day {n - k2}<, close to the end|>.", f"<That was|It's> day {n - k2}.",
                          f"It was {s2} {full} on day {n - k2}."]))

    def two(r2):
        return Problem(
            ask=[spin(r2, f"<And|What> if it had started as 2 patches that size instead of 1?"),
                 spin(r2, f"Suppose it began with 2 of those starting patches. <When|On which day> would {space} be "
                          f"{full}?")],
            program=f"answer find day in 1..{n} where 2 * 2^day = 2^{n}", expect=f"day = {n - 1}",
            say=says(r2, [f"On day {n - 1}: doubling the start only saves 1 day.", f"Day {n - 1}: a head start of one doubling.",
                          f"<Just|Only> 1 day sooner, on day {n - 1}."]))

    def share_on(r2):
        m = n - r2.randint(1, 5)
        return Problem(
            ask=[spin(r2, f"<What|How much> of {space} was {full} on day {m}?"),
                 spin(r2, f"And on day {m}, what share was {full}?")],
            program=f"answer 1 / 2^({n} - {m})", expect=vnum(F(1, 2 ** (n - m))),
            say=says(r2, [f"{vnum(F(1, 2 ** (n - m)))} of it.", f"<Only|Just> {vnum(F(1, 2 ** (n - m)))} of {space}.",
                          f"On day {m} it was {vnum(F(1, 2 ** (n - m)))} {full}."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=f"day = {day}",
        say=says(rng, [f"On day {day}<, not halfway to day {n}|>.", f"Day {day}: it doubles from there to {n}.",
                       f"<It was|That was> day {day}.", f"{space.capitalize()} was {sh} {full} on day {day}.",
                       f"Day {day}<, only {['one doubling', 'two doublings', 'three doublings'][k - 1]} before it "
                       f"was {full}|>."]),
        follow=[other, two, share_on])


# ------------------------------------------------------------------------------------------------- n machines

WORKERS = [("machines", "machine", "buttons", "make"), ("printers", "printer", "posters", "print"),
           ("bakers", "baker", "cakes", "ice"), ("robots", "robot", "parcels", "wrap"), ("looms", "loom", "rugs", "weave"),
           ("cooks", "cook", "pizzas", "make"), ("painters", "painter", "signs", "paint"),
           ("presses", "press", "badges", "stamp"), ("tailors", "tailor", "shirts", "hem")]


@riddle(1.1)
def machines_items(rng):
    ws, w1, items, verb = pick(rng, WORKERS)
    n = rng.randint(3, 12)
    m = pick(rng, [k for k in range(2, 150) if k != n and (k * k) % n == 0])
    facts = [f"{n} {ws} {verb} {n} {items} in {n} minutes<| between them| working together>."]
    q = f"<How long|How many minutes> <does it take|would it take> {m} {ws} to {verb} {m} {items}?"
    iffs = [f"If {n} {ws} {verb} {n} {items} in {n} minutes, how long do {m} {ws} take to {verb} {m} {items}?",
            f"<How long|How many minutes> would {m} {ws} need for {m} {items}, if {n} {ws} {verb} {n} {items} in {n} "
            f"minutes?", f"It takes {n} {ws} {n} minutes to {verb} {n} {items}. How long would it take {m} {ws} to "
            f"{verb} {m} {items}?"]
    rate = F(n, n * n)  # items per machine per minute
    t = F(m) / (m * rate)
    if rng.random() < 0.5:
        prog = f"let rate = {n} / ({n} * {n} min)\nanswer {m} / ({m} * rate)"
    else:
        prog = f"let per_{w1} = {n} / ({n} min) / {n}\nanswer {m} / ({m} * per_{w1})"

    def output(r2):
        m2, mins = r2.randint(2, 40), n * r2.randint(2, 12)
        k = F(m2 * mins) * rate
        return Problem(
            ask=[spin(r2, f"<And|OK, and> how many {items} <can|would> {m2} {ws} {verb} in {mins} minutes?"),
                 spin(r2, f"How many {items} do {m2} {ws} get through in {mins} minutes?")],
            program=f"let rate = {n} / ({n} * {n} min)\nanswer {m2} * {mins} min * rate", expect=vnum(k),
            say=says(r2, [f"{vnum(k)} {items}.", f"<They'd|They would> {verb} {vnum(k)} {items}.",
                          f"{m2} {ws} make {vnum(k)} in {mins} minutes."]))

    def one(r2):
        k = r2.randint(2, 20)
        tt = F(k) / rate
        return Problem(
            ask=[spin(r2, f"And how long would 1 {w1} take <to {verb}|for> {k} {items}?"),
                 spin(r2, f"<What about|And> a single {w1} doing {k} {items}?")],
            program=f"let rate = {n} / ({n} * {n} min)\nanswer {k} / rate", expect=f"{vnum(tt)} min",
            say=says(r2, [f"{vnum(tt)} minutes.", f"<One|A single> {w1} needs {vnum(tt)} minutes for {k}.",
                          f"<That takes|It needs> {vnum(tt)} min."]))

    def wrong(r2):
        made = F(m * m) * rate
        return Problem(
            ask=[spin(r2, f"<Isn't it|Why not> {m} minutes?"), spin(r2, f"My friend says {m} minutes. Who's right?")],
            program=f"let rate = {n} / ({n} * {n} min)\nanswer {m} * {m} min * rate", expect=vnum(made),
            say=says(r2, [f"In {m} minutes {m} {ws} would {verb} {vnum(made)} {items}, far more than {m}.",
                          f"{m} minutes is too long: they'd finish {vnum(made)} {items} in that time.",
                          f"No: in {m} minutes they'd have {vnum(made)}."]))

    return Problem(
        ask=asks(rng, facts, q, iffs), program=prog, expect=f"{vnum(t)} min",
        say=says(rng, [f"Still {vnum(t)} minutes<, not {m}|>.", f"{vnum(t)} minutes: each {w1} makes one in {n} "
                       f"minutes.", f"<It takes|That takes> {vnum(t)} minutes.",
                       f"{vnum(t)} min<, the same as before|>.", f"<Just|Only> {vnum(t)} minutes, whatever the number "
                       f"of {ws}.", f"The answer is {vnum(t)} minutes<, because each {w1} works on its own|>.",
                       f"It's {vnum(t)} minutes; more {ws} just make more {items} at once.",
                       f"{vnum(t)} minutes. Every {w1} needs {vnum(t)} minutes per item."]),

        follow=[output, one, wrong])


# ------------------------------------------------------------------------------------------------- the climber

CLIMBERS = [("snail", "the bottom of a well", "out of the well", "deep well"),
            ("beetle", "the foot of a wall", "to the top of the wall", "tall wall"),
            ("frog", "the bottom of a pit", "out of the pit", "deep pit"),
            ("caterpillar", "the foot of a pole", "to the top of the pole", "tall pole"),
            ("lizard", "the bottom of a drainpipe", "out of the drainpipe", "long drainpipe"),
            ("ladybird", "the foot of a fence post", "to the top of the post", "tall fence post")]


def climb_day(h, a, b):
    day, top = 1, a
    while top < h:
        day, top = day + 1, top - b + a
    return day


@riddle(1.1)
def climber_slip(rng):
    who, start, out, what = pick(rng, CLIMBERS)
    a = rng.randint(2, 7)
    b = rng.randint(1, a - 1)
    h = (a - b) * rng.randint(3, 20) if rng.random() < 0.7 else rng.randint(a + 3, 60)
    h = max(h, 2 * a - b + 1)  # at least three days
    am, bm = plural(a, "metre"), plural(b, "metre")
    d = climb_day(h, a, b)
    naive = "<, as the last climb takes it over the top|>"
    facts = [f"{an(who).capitalize()} {who} <sits|is> at {start}, {h} metres <from|below> the top.",
             f"<Every|Each> day it climbs {am}, and <every|each> night it slips back {bm}."]
    q = f"<On which day does it get {out}|On what day does it get {out}|How many days until it gets {out}|When does it finally get {out}>?"
    iffs = [f"{an(who).capitalize()} {who} climbs {am} by day and slips back {bm} by night. <On which day|When> does it get "
            f"{out}, if it starts {h} metres <below|from> the top?"]
    if rng.random() < 0.5:
        prog = f"answer find day in 1..{h} where (day - 1) * ({a} - {b}) + {a} >= {h} lowest day"
        exp = f"day = {d}"
    else:
        prog = (f"let s = repeat s from (day: 1, top: {a}) until s.top >= {h}: (day: s.day + 1, top: s.top - {b} + "
                f"{a})\nanswer s.day")
        exp = str(d)

    def sim(h2, a2, b2):
        return (f"let s = repeat s from (day: 1, top: {a2}) until s.top >= {h2}: (day: s.day + 1, top: s.top - {b2} + "
                f"{a2})\n")

    def deeper(r2):
        h2 = pick(r2, [k for k in range(a + 2, 90) if k != h])
        d2 = climb_day(h2, a, b)
        return Problem(
            ask=[spin(r2, f"<And|What> if it were {h2} metres?"), spin(r2, f"Same {who}, but {h2} metres <this time|>?")],
            program=sim(h2, a, b) + "answer s.day", expect=str(d2),
            say=says(r2, [f"Then it gets out on day {d2}.", f"Day {d2}.", f"<It takes|That's> {d2} days."]))

    def slips(r2):
        return Problem(
            ask=[spin(r2, "<And|So> how many times does it slip back<| on the way>?"),
                 spin(r2, "How many nights does it spend slipping?")],
            program=sim(h, a, b) + "answer s.day - 1", expect=str(d - 1),
            say=says(r2, [f"{d - 1} times: there's no slip after the last climb.", f"It slips back {plural(d - 1, 'time')}.",
                          f"{d - 1} nights<; on the last day it's out before night falls|>.",
                          f"<Only|Just> {d - 1}<, because it never slips after its last climb|>."]))

    def faster(r2):
        a2 = a + r2.randint(1, 3)
        d2 = climb_day(h, a2, b)
        return Problem(
            ask=[spin(r2, f"And if it climbed {a2} metres a day instead?"),
                 spin(r2, f"What if it managed {a2} metres each day<, same slip|>?")],
            program=sim(h, a2, b) + "answer s.day", expect=str(d2),
            say=says(r2, [f"Then it's out on day {d2}.", f"Day {d2}.", f"<It would take|That makes it> {plural(d2, 'day')}."]),
            follow=[slips_for(h, a2, b, d2)])

    def slips_for(h2, a2, b2, d2):
        def f(r3):
            return Problem(
                ask=[spin(r3, "<And|So> how many slips is that?"), spin(r3, "How many nights does it slip then?")],
                program=sim(h2, a2, b2) + "answer s.day - 1", expect=str(d2 - 1),
                say=says(r3, [f"{plural(d2 - 1, 'slip')}.", f"It slips {plural(d2 - 1, 'time')}."]))
        return f

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=exp,
        say=says(rng, [f"On day {d}.", f"Day {d}<: on the last day it climbs out before it can slip|>.",
                       f"<It's|It is> out on day {d}, since the last climb takes it over the top.",
                       f"After {d} days{naive}.", f"The {who} gets {out} on day {d}.",
                       f"It gets out on day {d}{naive}.", f"<It takes|That's> {d} days.",
                       f"Day {d}<, because the last climb needs no night after it|>."]),
        follow=[deeper, slips, faster])


# ------------------------------------------------------------------------------------------------- the drawer

DRAWERS = [("socks", "sock", "a drawer"), ("marbles", "marble", "a bag"), ("beads", "bead", "a jar"),
           ("buttons", "button", "a tin"), ("crayons", "crayon", "a box"), ("tennis balls", "tennis ball", "a bin"),
           ("gloves", "glove", "a basket"), ("sweets", "sweet", "a paper bag")]
COLOURS = ["red", "blue", "green", "black", "white", "yellow", "grey", "brown"]


def fewest_sure(counts, ok):
    """The fewest draws after which every possible handful satisfies ok (brute force over handfuls)."""
    for n in range(1, sum(counts) + 1):
        if all(ok(h) for h in itertools.product(*[range(c + 1) for c in counts]) if sum(h) == n):
            return n
    raise ValueError("never sure")


@riddle(1.0)
def drawer_pair(rng):
    things, one, box = pick(rng, DRAWERS)
    k = rng.choice([2, 3, 3, 4])
    cols = rng.sample(COLOURS, k)
    counts = [rng.randint(3, 12 if k < 4 else 8) for _ in cols]
    have = ", ".join(f"{c} {col}" for c, col in zip(counts[:-1], cols[:-1])) + f" and {counts[-1]} {cols[-1]}"
    dark = "<in the dark|without looking|blindfolded>"
    facts = [f"<There are {have} {things} in {box}.|{cap(box)} holds {have} {things}.>"]
    q = (f"<How many must I|What is the fewest number of {things} I must|How many {things} do I need to> take out {dark} to be sure of <getting |>two of "
         f"the same colour?")

    iffs = [f"If {box} holds {have} {things}, how many must I <take|pull> out {dark} to be sure of two of the same "
            f"colour?"]
    need = fewest_sure(counts, lambda h: max(h) >= 2)
    lst = ", ".join(map(str, counts))
    if rng.random() < 0.5:
        prog = f"let colours = [{lst}]\nanswer length(colours) + 1"
    else:
        prog = f"let worst = count c in [{lst}] where c > 0  -- one of each colour\nanswer worst + 1"

    def of_colour(r2):
        i = r2.randrange(k)
        n2 = fewest_sure(counts, lambda h: h[i] >= 2)
        others = [f"{cols[j]}" for j in range(k) if j != i]
        lets = "\n".join(f"let {cols[j]} = {counts[j]}" for j in range(k) if j != i)
        return Problem(
            ask=[spin(r2, f"And to be sure of two {cols[i]} ones?"),
                 spin(r2, f"<What if|And if> I need <a pair of|two> {cols[i]} {things}?")],
            program=f"{lets}\nanswer {' + '.join(others)} + 2", expect=str(n2),
            say=says(r2, [f"{n2}: in the worst case every other {one} comes out first.", f"{n2} {things}.",
                          f"<You'd need|It takes> {n2}<, since all the others could come first|>."]))

    def each(r2):
        n2 = fewest_sure(counts, lambda h: min(h) >= 1)
        return Problem(
            ask=[spin(r2, "<And|What about> to be sure of one of every colour?"),
                 spin(r2, "How many to be certain I have every colour?")],
            program=f"let counts = [{lst}]\nanswer sum(counts) - min(counts) + 1", expect=str(n2),
            say=says(r2, [f"{n2}: all but the smallest colour could come out first.", f"{n2} {things}.",
                          f"<That takes|You need> {n2}."]))

    def three(r2):
        n2 = fewest_sure(counts, lambda h: max(h) >= 3)
        return Problem(
            ask=[spin(r2, "And to be sure of three of the same colour?"), spin(r2, "What about 3 matching ones?")],
            program=f"answer sum([min(c, 2) for c in [{lst}]]) + 1", expect=str(n2),
            say=says(r2, [f"{n2}: two of each colour can come out first.", f"{n2} {things}.", f"<You need|It's> {n2}."]))

    return Problem(
        ask=asks(rng, facts, q, iffs), program=prog, expect=str(need),
        say=says(rng, [f"{need}<: one of each colour, then the next must match|>.", f"<Just|Only> {need} {things}.",
                       f"{need}, however many of each there are.", f"<You need|Take out> {need}.",
                       f"{need}<, not half the {box[2:]}|>.", f"If you take {need}, two must match.",
                       f"The fewest is {need}<, by the pigeonhole idea|>.", f"With {need} you are sure<; with fewer you might not be|>."]),
        follow=[of_colour, each, three])


# ------------------------------------------------------------------------------------------------- fence posts

ROWS = [("fence", "posts", "post"), ("road", "street lamps", "street lamp"), ("path", "trees", "tree"),
        ("race track", "flags", "flag"), ("pier", "lanterns", "lantern"), ("hedge", "stakes", "stake"),
        ("canal bank", "benches", "bench")]


@riddle(1.0)
def fence_posts(rng):
    line, posts, post = pick(rng, ROWS)
    s = rng.choice([2, 3, 4, 5, 6, 8, 10, 12, 15, 20, 25])
    g = rng.randint(3, 40)
    ln = s * g
    facts = [f"A straight {line} is {ln} metres long.",
             f"There's <a|one> {post} every {s} metres along it, <including|with> one at each end."]
    q = f"How many {posts} are there<| in all| altogether>?"
    iffs = [f"If a straight {line} {ln} metres long has {an(post)} {post} every {s} metres, with one at each end, how many "
            f"{posts} does it have?", f"How many {posts} stand along {an(ln)} {ln} metre {line} with one every {s} metres "
            f"and one at each end?"]
    gaps = len(range(0, ln, s))
    nposts = len(range(0, ln + 1, s))
    if rng.random() < 0.5:
        prog, exp = f"let gaps = {ln} m / {s} m\nanswer (gaps: gaps, posts: gaps + 1)", f"(gaps: {gaps}, posts: {nposts})"
    else:
        prog, exp = f"answer (posts: {ln} / {s} + 1, gaps: {ln} / {s})", f"(posts: {nposts}, gaps: {gaps})"

    def loop(r2):
        per = s * r2.randint(4, 40)
        return Problem(
            ask=[spin(r2, f"And if it went all the way round a field with a perimeter of {per} metres, still every "
                          f"{s} metres?"),
                 spin(r2, f"<What about|And> a closed loop {per} metres round, one every {s} metres?")],
            program=f"answer {per} / {s}  -- a loop has as many {posts} as gaps", expect=str(per // s),
            say=says(r2, [f"{per // s}: on a loop the ends meet, so there's no extra one.", f"{per // s} {posts}.",
                          f"<On a loop|Round a closed loop> it's {per // s}<, one per gap|>.",
                          f"<Just|Then it's> {per // s}."]))

    def no_ends(r2):
        return Problem(
            ask=[spin(r2, f"<And|What> if there's no {post} at either end?"),
                 spin(r2, f"<What if|Suppose> the two end ones are left out?"),
                 spin(r2, f"How many without the <ones|{posts}> at the ends?")],
            program=f"answer {ln} / {s} - 1", expect=str(gaps - 1),
            say=says(r2, [f"Then it's {gaps - 1}.", f"{gaps - 1} {post if gaps - 1 == 1 else posts}.", f"<That leaves|You'd have> {gaps - 1}."]))

    def spacing(r2):
        s2 = pick(r2, [d for d in range(1, ln) if ln % d == 0 and d != s] or [1])
        return Problem(
            ask=[spin(r2, f"<And|What about> with one every {plural(s2, 'metre')}?"), spin(r2, f"<What if|And if> they're {plural(s2, 'metre')} apart?"),
                 spin(r2, f"Same {line}, but spaced {plural(s2, 'metre')} apart?")],
            program=f"let gaps = {ln} m / {s2} m\nanswer gaps + 1", expect=str(ln // s2 + 1),
            say=says(r2, [f"{ln // s2 + 1} {posts}.", f"Then you need {ln // s2 + 1}.", f"<It's|That makes> {ln // s2 + 1}."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=exp,
        say=says(rng, [f"{nposts} {posts}<: {gaps} is the number of gaps|>.", f"{nposts}: {gaps} gaps need one more {post} than gaps.",
                       f"<There are|You need> {nposts}.", f"{nposts}<, counting both ends|>.",
                       f"{nposts} {posts} for {gaps} gaps.", f"It's {nposts}<: one more than the number of gaps|>.",
                       f"Count the gaps and add one: {nposts}.",
                       f"There must be {nposts}<, as both ends get one|>.", f"The answer is {nposts}."]),
        follow=[loop, no_ends, spacing],
        clarify=(spin(rng, f"A straight {line} has {an(post)} {post} every {s} metres, including one at each end. How many {posts} "
                           f"are there?"), f"How long is the {line}?", f"{ln} metres."))


# ------------------------------------------------------------------------------------------------- stairs

BUILDINGS = ["an office block", "a hotel", "a block of flats", "a car park", "a library", "a hospital", "a school"]


@riddle(0.9)
def stairs_floors(rng):
    where = pick(rng, BUILDINGS)
    k = rng.randint(2, 6)
    per = rng.choice([8, 9, 10, 12, 15, 16, 18, 20, 24, 25, 30])
    t = per * (k - 1)
    m = pick(rng, [j for j in range(3, 16) if j != k and j > k])
    w = teller(rng)
    obj = "me" if w["n"] is None else w["s"]
    facts = [f"<Walking up|Climbing> the stairs of {where} from floor 1 to floor {k} takes {obj} {t} seconds.",
             "The pace stays the same<| all the way up>."]
    q = f"How long <will it take|does it take> {obj} to get from floor 1 to floor {m}?"
    iffs = [f"If it takes {obj} {t} seconds to climb from floor 1 to floor {k} of {where}, how long <does it take|will "
            f"it take> to climb from floor 1 to floor {m} at the same pace?",
            f"How many seconds from floor 1 to floor {m}, if floor 1 to floor {k} takes {t} seconds at a steady pace?"]
    ans = (m - 1) * F(t, k - 1)
    assert ans == sum(F(t, k - 1) for _ in range(1, m))
    if rng.random() < 0.5:
        prog = (f"let per_flight = {t} s / ({k} - 1)\n"
                f"answer (flights: {m} - 1, per_flight: per_flight, time: ({m} - 1) * per_flight)")
    else:
        prog = (f"let flights = {m} - 1\nlet per_flight = {t} s / ({k} - 1)\n"
                f"answer (flights: flights, per_flight: per_flight, time: flights * per_flight)")
    exp = f"(flights: {m - 1}, per_flight: {vnum(F(t, k - 1))} s, time: {vnum(ans)} s)"

    def down(r2):
        j = r2.randint(1, m - 1)
        tt = (m - j) * F(t, k - 1)
        return Problem(
            ask=[spin(r2, f"And from floor {m} down to floor {j} at the same pace?"),
                 spin(r2, f"<How long|What about> going down from floor {m} to floor {j}<, same speed|>?")],
            program=(f"let per_flight = {t} s / ({k} - 1)\n"
                     f"answer (flights: {m} - {j}, time: ({m} - {j}) * per_flight)"),
            expect=f"(flights: {m - j}, time: {vnum(tt)} s)",
            say=says(r2, [f"{vnum(tt)} seconds.", f"<That's|It takes> {vnum(tt)} s.",
                          f"{vnum(tt)} seconds for {plural(m - j, 'flight')}."]))

    def reach(r2):
        n = r2.randint(2, 14)
        tt = n * per
        return Problem(
            ask=[spin(r2, f"Which floor <would|could> {w['s']} reach from floor 1 in {tt} seconds?"),
                 spin(r2, f"And in {tt} seconds, how high <would|could> {w['s']} get from floor 1?")],
            program=(f"let per_flight = {t} s / ({k} - 1)\nlet flights = {tt} s / per_flight\n"
                     f"answer (flights: flights, floor: 1 + flights)"),
            expect=f"(flights: {n}, floor: {1 + n})",
            say=says(r2, [f"Floor {1 + n}.", f"<Up to|As far as> floor {1 + n}.", f"Floor {1 + n}, {n} flights up."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=exp,
        say=says(rng, [f"{vnum(ans)} seconds<: there are {m - 1} flights between the floors|>.", f"<It takes|That's> {vnum(ans)} s.",
                       f"{vnum(ans)} seconds, at {vnum(F(t, k - 1))} seconds a flight.",
                       f"The answer is {vnum(ans)} seconds<, because the floors are one more than the flights|>.",
                       f"{vnum(ans)} s<: {plural(m - 1, 'flight')} of stairs|>.", f"Roughly {vnum(ans)} seconds if the pace holds.",
                       f"So it's {vnum(ans)} seconds.", f"I get {vnum(ans)} s: count the flights, not the floors.",
                       f"That works out to {vnum(ans)} seconds."]),
        follow=[down, reach])



# ------------------------------------------------------------------------------------------------- sisters

@riddle(0.9)
def sisters_count(rng):
    girl = rng.random() < 0.6
    b = rng.randint(2, 6)
    s = rng.randint(2, 7)
    if girl:  # a girl with b brothers; each brother has s sisters
        name, she, her = pick(rng, GIRLS), "she", "her"
        mine, other, ask_of = "brothers", "sisters", "sisters"
        same_cnt, other_cnt = b, s
    else:     # a boy with s sisters; each sister has b brothers
        name, she, her = pick(rng, BOYS), "he", "his"
        mine, other, ask_of = "sisters", "brothers", "brothers"
        same_cnt, other_cnt = s, b
    facts = [f"{name} has {same_cnt} {mine}.", f"Each of {her} {mine} has {other_cnt} {other}."]
    q = f"How many {ask_of} does {name} have?"
    iffs = [f"If {name} has {same_cnt} {mine} and each of them has {other_cnt} {other}, how many {ask_of} does "
            f"{name} have?", f"{name} has {same_cnt} {mine}, and every one of them has {other_cnt} {other}: how many "
            f"{ask_of} has {name} got?"]
    # brute force: a family of g girls and b boys where the facts hold
    girls_n, boys_n = (s, b)
    fam = [(g, bb) for g in range(1, 15) for bb in range(1, 15)
           if (girl and bb == b and g == s) or (not girl and g == s and bb == b)]
    assert fam == [(girls_n, boys_n)]
    ans = other_cnt - 1
    var = ask_of
    if rng.random() < 0.5:
        prog = f"answer find {var} in 0..{other_cnt} where {var} + 1 = {other_cnt}  -- they count {name} too"
        exp = f"{var} = {ans}"
    else:
        grp = "girls" if girl else "boys"
        prog = f"let {grp} = {other_cnt}  -- all the {grp} in the family, {name} included\nanswer {grp} - 1"
        exp = str(ans)

    def children(r2):
        return Problem(
            ask=[spin(r2, "<And|So> how many children are there in the family?"),
                 spin(r2, "How many kids <in total|altogether>, then?"),
                 spin(r2, "What's the total number of children<| in the family>?"),
                 spin(r2, f"Counting {name}, how many children are there?")],
            program=f"let boys = {b}\nlet girls = {s}\nanswer boys + girls", expect=str(b + s),
            say=says(r2, [f"{b + s} children: {s} girls and {b} boys.", f"{b + s} in all.", f"<There are|That's> {b + s}."]))

    def change(r2):
        o2 = r2.randint(2, 9)
        return Problem(
            ask=[spin(r2, f"And if each of {her} {mine} had {o2} {other}?"),
                 spin(r2, f"What if every one of them had {o2} {other} instead?"),
                 spin(r2, f"<Suppose|Say> each of the {mine} has {o2} {other}. <Then what|How many then>?")],

            program=f"answer find {var} in 0..{o2} where {var} + 1 = {o2}", expect=f"{var} = {o2 - 1}",
            say=says(r2, [f"Then {name} has {plural(o2 - 1, ask_of[:-1])}.", f"{o2 - 1}.", f"<Just|Only> {o2 - 1}<, as {she} is one of the {o2}|>."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=exp,
        say=says(rng, [f"{name} has {plural(ans, ask_of[:-1])}<: {she} is one of the {other_cnt}|>.",
                       f"<Just|Only> {ans}<, not {other_cnt}|>.", f"{ans}, because the {other_cnt} include {name}.",
                       f"<That's|It makes> {plural(ans, ask_of[:-1])} besides {name}.", f"{plural(ans, ask_of[:-1])}.",
                       f"The answer is {ans}; {name} counts among the {other_cnt}.", f"{name}'s {ask_of}: {ans}.",
                       f"It's {ans}<, since {she} is one of them|>."]),
        follow=[children, change])


# ------------------------------------------------------------------------------------------------- half my age

@riddle(1.0)
def half_my_age(rng):
    sib = pick(rng, ["sister", "brother", "cousin"])
    x = 2 * rng.randint(2, 15)
    y = rng.randint(x + 2, 80)
    gap = x - x // 2
    ans = y - gap
    w = teller(rng)
    if w["n"] is None:
        facts = [f"When I was {x}, my {sib} was half my age.", f"<Now I'm|I'm now|Today I am> {y}."]
        q = f"How old is my {sib} <now|today>?"
        iffs = [f"If my {sib} was half my age when I was {x}, how old is my {sib} now that I'm {y}?",
                f"My {sib} was half my age when I was {x}. I'm {y} now: how old is my {sib}?"]
    else:
        n, p = w["n"], ("her" if w["he"] == "she" else "his")
        facts = [f"When {n} was {x}, {p} {sib} was half {p} age.", f"{n} is {y} <now|today>."]
        q = f"How old is {n}'s {sib} <now|today>?"
        iffs = [f"If {n}'s {sib} was half {p} age when {n} was {x}, how old is the {sib} now that {n} is {y}?"]
    assert next(s for s in range(y) if y - s == x - x // 2) == ans
    if rng.random() < 0.5:
        prog, exp = f"let gap = {x} - {x} / 2\nanswer (gap: gap, {sib}: {y} - gap)", f"(gap: {gap}, {sib}: {ans})"
    else:
        prog = f"answer (gap: {x} - {x} / 2, {sib}: solution(solve {y} - {sib} = {x} - {x} / 2 for {sib}))"
        exp = f"(gap: {gap}, {sib}: {ans})"

    def later(r2):
        z = r2.randint(y + 1, y + 40)
        me = "I'm" if w["n"] is None else f"{w['n']} is"
        return Problem(
            ask=[spin(r2, f"And when {me} {z}?"), spin(r2, f"How old will the {sib} be when {me} {z}?"),
                 spin(r2, f"<Then|So> how old is the {sib} once {me} {z}?"),
                 spin(r2, f"<Fast forward|Skip ahead> to when {me} {z}: <how old is the {sib} then|the {sib}'s age>?")],
            program=f"let gap = {x} - {x} / 2\nanswer {z} - gap", expect=str(z - gap),
            say=says(r2, [f"{z - gap}.", f"The {sib} will be {z - gap}.", f"<Then|At that point> the {sib} is {z - gap}."]))

    def gap_q(r2):
        return Problem(
            ask=[spin(r2, "<And|So> what's the age gap?"), spin(r2, "How many years apart are they?"),
                 spin(r2, f"<By how much|How much> older is the older one?"), spin(r2, "What's the difference in their ages?")],
            program=f"answer {x} - {x} / 2", expect=str(gap),
            say=says(r2, [f"{gap} years.", f"The gap is {gap} years<, and it never changes|>.", f"<Always|It stays> {gap} years."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=exp,
        say=says(rng, [f"The {sib} is {ans}<, not half of {y}|>.", f"{ans}: the gap of {gap} years stays the same.",
                       f"<They're|The {sib} is> {ans}.", f"{ans}<, because the {sib} stays {gap} years younger|>.",
                       f"The {sib} is {ans} now.", f"The answer is {ans}<; half of {y} is the trap|>.",
                       f"Now the {sib} is {ans}.", f"{ans} years, {gap} fewer than {y}."]),
        follow=[later, gap_q])


# ------------------------------------------------------------------------------------------------- half its own weight

HEAVY = [("brick", "brick"), ("melon", "melon"), ("fish", "fish"), ("loaf", "loaf"), ("wheel of cheese", "cheese"),
         ("pumpkin", "pumpkin"), ("parcel", "parcel"), ("bag of flour", "flour"), ("watermelon", "melon")]
PARTS = {2: "half", 3: "a third", 4: "a quarter"}


@riddle(1.0)
def own_weight(rng):
    thing, var = pick(rng, HEAVY)
    k = rng.choices([2, 3, 4], [6, 3, 2])[0]
    unit = pick(rng, ["kg", "kilograms", "pounds"])
    w0 = (k - 1) * rng.randint(1, 12)
    wt = F(w0 * k, k - 1)
    part = PARTS[k]
    facts = [f"<A|One> {thing} weighs {w0} {unit} plus {part} of its own weight."]
    q = "<How much does it weigh|What does it weigh|How heavy is it>?"
    iffs = [f"<How much|What> does {an(thing)} {thing} weigh if it weighs {w0} {unit} plus {part} of its own weight?",
            f"If {an(thing)} {thing} weighs {w0} {unit} and {part} of its own weight, how heavy is it?",
            f"{an(thing).capitalize()} {thing} is {w0} {unit} plus {part} of its own weight. <How heavy is it|What is its "
            f"weight>?"]
    assert [v for v in range(1, 200) if v == w0 + F(v, k)] == [wt]
    if rng.random() < 0.6:
        prog = f"answer solve {var} = {w0} + {var} / {k} for {var}"
    else:
        prog = f"answer find {var} in 1..{w0 * k} where {var} = {w0} + {var} / {k}"

    wrong_w = w0 + F(w0, k)
    nw = f"<, not {w0} plus {part} of {w0}|>"

    def wrong(r2):
        got = w0 + wrong_w / k
        return Problem(
            ask=[spin(r2, f"<Isn't it|Why not> {vnum(wrong_w)} {unit}?"),
                 spin(r2, f"I said {vnum(wrong_w)} {unit}. Where did I go wrong?"),
                 spin(r2, f"<My friend|Someone> says {vnum(wrong_w)} {unit}. <Is that right|Could that be it>?")],
            program=f"let {var} = {vnum(wrong_w)}\nanswer {w0} + {var} / {k}", expect=vnum(got),
            say=says(r2, [f"{w0} plus {part} of {vnum(wrong_w)} is {vnum(got)}, not {vnum(wrong_w)}, so it doesn't fit.",
                          f"That doesn't check out: it gives {vnum(got)}.", f"<With|Try> {vnum(wrong_w)} and you get {vnum(got)}<: no match|>."]))

    def other(r2):
        k2 = pick(r2, [j for j in (2, 3, 4) if j != k])
        w2 = (k2 - 1) * r2.randint(1, 12)
        a2 = F(w2 * k2, k2 - 1)
        return Problem(
            ask=[spin(r2, f"And one that weighs {w2} {unit} plus {PARTS[k2]} of its own weight?"),
                 spin(r2, f"<What about|Now try> {w2} {unit} plus {PARTS[k2]} of its own weight."),
                 spin(r2, f"If it were {w2} {unit} plus {PARTS[k2]} of its weight, how heavy would it be?")],

            program=f"answer solve {var} = {w2} + {var} / {k2} for {var}", expect=f"{var} = {vnum(a2)}",
            say=says(r2, [f"That one weighs {vnum(a2)} {unit}.", f"{vnum(a2)} {unit}.", f"<It's|It comes to> {vnum(a2)} {unit}."]))

    return Problem(
        ask=asks(rng, facts, q, iffs), program=prog, expect=f"{var} = {vnum(wt)}",
        say=says(rng, [f"It weighs {vnum(wt)} {unit}{nw}.", f"{vnum(wt)} {unit}.",
                       f"{vnum(wt)} {unit}: {w0} {unit} is the rest after {part}.",
                       f"<The|That> {thing} weighs {vnum(wt)} {unit}.", f"The answer is {vnum(wt)} {unit}.",
                       f"{vnum(wt)} {unit}, since {w0} plus {part} of {vnum(wt)} is {vnum(wt)}.",
                       f"It's {vnum(wt)} {unit}{nw}.", f"A total of {vnum(wt)} {unit}."]),
        follow=[wrong, other] if k == 2 else [other])


# ------------------------------------------------------------------------------------------------- page digits

def digits_upto(n: int) -> int:
    """Digits written to number 1..n, counted by blocks of equal length."""
    total, lo, d = 0, 1, 1
    while lo <= n:
        total += (min(n, 10 * lo - 1) - lo + 1) * d
        lo, d = lo * 10, d + 1
    return total


NUMBERING = [("the pages of a book", "pages", "page", "the book has {n} pages"),
             ("the seats in a theatre", "seats", "seat", "the theatre has {n} seats"),
             ("the lockers in a gym", "lockers", "locker", "there are {n} lockers"),
             ("the houses on a long street", "houses", "house", "the street has {n} houses"),
             ("the tickets in a raffle", "tickets", "ticket", "there are {n} tickets"),
             ("the spaces in a car park", "spaces", "space", "the car park has {n} spaces")]


@riddle(1.0)
def page_digits(rng):
    what, many, one, has = pick(rng, NUMBERING)
    n = rng.choice([rng.randint(12, 99), rng.randint(100, 999), rng.randint(100, 999), rng.randint(1000, 2500)])
    tot = digits_upto(n)
    assert tot == sum(len(str(p)) for p in range(1, n + 1))
    facts = [f"<Someone|A sign-maker|A printer> numbers {what}, starting from 1.", f"{cap(has.format(n=n))}."]
    q = "How many digits <are used|does that take|are needed> <in all|altogether|in total>?"
    iffs = [f"If {has.format(n=n)}, numbered from 1, how many digits are <printed|used> in all?",
            f"How many digits does it take to number {many} 1 to {n}?",
            f"Numbering {many} from 1 to {n}, how many digits do you <write|need>?"]
    if rng.random() < 0.5:
        prog = f"answer sum([length(text({one[0]})) for {one[0]} in 1..{n}])"
    else:
        prog = f"answer sum([length(digits(number)) for number in 1..{n}])"

    def inverse(r2):
        n2 = r2.randint(20, 1500)
        d2 = digits_upto(n2)
        return Problem(
            ask=[spin(r2, f"<And the other way round|Now backwards>: if numbering used {d2} digits, how many {many} "
                          f"were there?"),
                 spin(r2, f"Suppose it took {d2} digits. How many {many} is that?")],
            program=(f"let s = repeat s from (done: 0, used: 0) until s.used = {d2}: (done: s.done + 1, used: s.used "
                     f"+ length(text(s.done + 1)))\nanswer s.done"),
            expect=str(n2),
            say=says(r2, [f"{n2} {many}.", f"<That's|There were> {n2}.", f"{d2} digits number {n2} {many}."]))

    def ones(r2):
        c = sum(str(p).count("1") for p in range(1, n + 1))
        return Problem(
            ask=[spin(r2, "And how many of those digits are 1s?"), spin(r2, "How many times is the digit 1 used?")],
            program=f'answer occurrences(join([text(p) for p in 1..{n}], ""), "1")', expect=str(c),
            say=says(r2, [f"{c} of them are 1s.", f"The digit 1 appears {c} times.", f"{c} times."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=str(tot),
        say=says(rng, [f"{tot} digits<, not {n}|>.", f"<It takes|That's> {tot} digits.",
                       f"{tot}: the longer numbers need more digits each.", f"The answer is {tot} digits.",
                       f"{tot} digits for {n} {many}.", f"<In all|Altogether>, {tot} digits.",
                       f"You'd use {tot} of them.", f"{tot} digits<, counting each one|>."]),
        follow=[inverse, ones])


# ------------------------------------------------------------------------------------------------- one digit

WRITE_OUT = ["<I write|I'm writing> out every whole number from 1 to {n}.",
             "A painter paints the house numbers 1 to {n} on the doors of a street.",
             "A machine prints the numbers 1 to {n} on raffle tickets.",
             "<We|My class> wrote the numbers from 1 to {n} on the board.",
             "Someone numbers the pages of {a} {n}-page notebook, starting at 1."]


@riddle(1.0)
def digit_tally(rng):
    n = rng.choice([99, 100, 100, 120, 150, 200, 250, 300, 500, 1000, rng.randint(60, 999)])
    d = rng.randint(1, 9) if rng.random() < 0.85 else 0
    c = sum(str(p).count(str(d)) for p in range(1, n + 1))
    facts = [pick(rng, WRITE_OUT).format(n=n, a=an(n))]
    q = f"How many times <is the digit {d} written|does the digit {d} appear|does {an(d)} {d} turn up>?"
    iffs = [f"Writing the numbers 1 to {n}, how many times do you write the digit {d}?",
            f"How many {d}s are there in all the numbers from 1 to {n}?"]
    if rng.random() < 0.5:
        prog = f'answer occurrences(join([text(p) for p in 1..{n}], ""), "{d}")'
    else:
        prog = f'answer sum([occurrences(text(p), "{d}") for p in 1..{n}])'

    def containing(r2):
        k = sum(1 for p in range(1, n + 1) if str(d) in str(p))
        return Problem(
            ask=[spin(r2, f"And how many of the numbers have at least one {d} in them?"),
                 spin(r2, f"How many different numbers contain {an(d)} {d}<, though|>?")],
            program=f'answer count p in 1..{n} where text(p) contains "{d}"', expect=str(k),
            say=says(r2, [f"{k} numbers<, fewer than the count of digits because some have two|>.", f"{k} of them.",
                          f"<There are|That's> {k} numbers with {an(d)} {d}."]))

    def other(r2):
        d2 = pick(r2, [j for j in range(0, 10) if j != d])
        c2 = sum(str(p).count(str(d2)) for p in range(1, n + 1))
        return Problem(
            ask=[spin(r2, f"<And|What about> the digit {d2}?"), spin(r2, f"Same question for {d2}<s|>.")],
            program=f'answer occurrences(join([text(p) for p in 1..{n}], ""), "{d2}")', expect=str(c2),
            say=says(r2, [f"The digit {d2} appears {c2} times.", f"{c2} times.", f"<That one|{d2}> turns up {c2} times."]))

    return Problem(
        ask=asks(rng, facts, q, iffs), program=prog, expect=str(c),
        say=says(rng, [f"{c} times.", f"The digit {d} appears {c} times<, counting both places in a number that has it twice|>." if d else f"The digit {d} appears {c} times.",
                       f"<It's|That's> {c}.", f"{c}: count every place, not just the last digit.",
                       f"The answer is {c}.", f"{c} of them<, more than most people guess|>.",
                       f"You write it {c} times.", f"A total of {c}."]),
        follow=[containing, other])


# ------------------------------------------------------------------------------------------------- handshakes

GREETINGS = [("everyone shook hands with everyone else exactly once", "handshakes", "people", "people",
              ["At a meeting", "At a party", "At a reunion", "At a club evening"]),
             ("every team played every other team exactly once", "games", "teams", "teams",
              ["In a football league", "In a hockey tournament", "In a school league"]),
             ("every guest clinked glasses with every other guest once", "clinks", "guests", "guests",
              ["At a wedding", "At a birthday dinner", "At a party"]),
             ("each player played each other player once", "games", "players", "players",
              ["In a chess tournament", "In a table tennis contest", "In a darts league"]),
             ("every pair of colleagues swapped business cards once", "swaps", "colleagues", "colleagues",
              ["At a conference", "At a trade fair", "At a networking lunch"])]


@riddle(1.0)
def everyone_meets(rng):
    deed, acts, who, var, events = pick(rng, GREETINGS)
    n = rng.randint(4, 40)
    h = n * (n - 1) // 2
    assert sum(1 for a in range(n) for b in range(n) if a < b) == h
    ev = pick(rng, events)

    facts = [f"{ev}, {deed}.", f"There were {h} {acts} <in all|altogether|in total>."]
    q = f"How many {who} were there?"
    iffs = [f"If {deed} and there were {h} {acts}, how many {who} were there?",
            f"How many {who} were there if {deed} and that made {h} {acts}?"]
    if rng.random() < 0.6 or n > 30:
        prog = f"answer find {var} in 2..{h} where {var} * ({var} - 1) / 2 = {h}"
    else:
        prog = f"answer find {var} in 2..{h} where sum(1..{var} - 1) = {h}  -- each new one meets all before"

    def forward(r2):
        m = pick(r2, [j for j in range(3, 41) if j != n])
        return Problem(
            ask=[spin(r2, f"<And|What> if there had been {m} {who}?"), spin(r2, f"How many {acts} would {m} {who} make?")],
            program=f"answer count a in 1..{m}, b in 1..{m} where a < b", expect=str(m * (m - 1) // 2),
            say=says(r2, [f"{m * (m - 1) // 2} {acts}.", f"<That would be|Then it's> {m * (m - 1) // 2}.",
                          f"{m} {who} make {m * (m - 1) // 2} {acts}."]))

    def one_more(r2):
        return Problem(
            ask=[spin(r2, f"<And|So> if one more joined, how many extra {acts} would there be?"),
                 spin(r2, f"How many new {acts} does one late arrival add?")],
            program=f"let {var} = first([p for p in 2..{h} where p * (p - 1) / 2 = {h}])\nanswer {var}",
            expect=str(n),
            say=says(r2, [f"{n} more: the newcomer meets each of the {n}.", f"{n} extra {acts}.", f"<Exactly|Just> {n}."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=f"{var} = {n}",
        say=says(rng, [f"There were {n} {who}.", f"{n} {who}<, since {n} {who} make {h} pairs|>.",
                       f"<It was|That's> {n}.", f"{n}: each pair counts once.", f"The answer is {n} {who}.",
                       f"{n} of them<: each pair is counted once, not twice|>.", f"Just {n} {who}.", f"{n}, which gives exactly {h}."]),
        follow=[forward, one_more])


# ------------------------------------------------------------------------------------------------- bell strokes

BELLS = [("clock", "strikes", "strike", "stroke"), ("church bell", "rings", "ring", "ring"),
         ("ship's bell", "rings", "ring", "ring"), ("smoke alarm", "beeps", "beep", "beep"),
         ("lighthouse", "flashes", "flash", "flash"), ("cuckoo clock", "calls", "call", "call"),
         ("school bell", "rings", "ring", "ring")]


@riddle(1.0)
def bell_strokes(rng):
    bell, does, do, stroke = pick(rng, BELLS)
    g = rng.randint(2, 6)
    k = rng.randint(3, 8)
    t = (k - 1) * g
    m = pick(rng, [j for j in range(3, 13) if j != k])
    ans = (m - 1) * F(t, k - 1)
    assert ans == F(t, k - 1) * len(range(1, m))
    sts = stroke + ("es" if stroke.endswith("sh") else "s")
    facts = [f"{an(bell).capitalize()} {bell} {does} {k} times in {t} seconds, <counting|timed> from the first {stroke} to the last."]
    q = f"How long does it take to {do} {m} times<| in the same way>?"
    iffs = [f"If {an(bell)} {bell} takes {t} seconds to {do} {k} times, from the first {stroke} to the last, how long does it "
            f"take to {do} {m} times?", f"How many seconds does {an(bell)} {bell} need for {m} {sts}, if {k} {sts} take {t} "
            f"seconds from first to last?"]
    if rng.random() < 0.5:
        prog = f"let gap = {t} s / ({k} - 1)\nanswer (gaps: {m} - 1, gap: gap, time: ({m} - 1) * gap)"
    else:
        prog = f"let gaps = {m} - 1\nlet gap = {t} s / ({k} - 1)\nanswer (gaps: gaps, gap: gap, time: gaps * gap)"
    exp = f"(gaps: {m - 1}, gap: {g} s, time: {vnum(ans)} s)"
    naive = "<, since the time is in the gaps, not the strokes|>".replace("strokes", sts)

    def fit(r2):
        tt = g * r2.randint(2, 20)
        return Problem(
            ask=[spin(r2, f"<And|So> how many {sts} fit in {tt} seconds, first to last?"),
                 spin(r2, f"If it {does} for {tt} seconds from first {stroke} to last, how many {sts} is that?")],
            program=f"let gap = {t} s / ({k} - 1)\nanswer {tt} s / gap + 1", expect=str(tt // g + 1),
            say=says(r2, [f"{tt // g + 1} {sts}.", f"<That's|It makes> {tt // g + 1}.", f"{tt // g + 1}, one more than the gaps."]))

    def other(r2):
        m2 = pick(r2, [j for j in range(3, 25) if j not in (k, m)])
        a2 = (m2 - 1) * F(t, k - 1)
        return Problem(
            ask=[spin(r2, f"And {m2} times?"), spin(r2, f"<What about|How long for> {m2} {sts}?")],
            program=f"let gap = {t} s / ({k} - 1)\nanswer ({m2} - 1) * gap", expect=f"{vnum(a2)} s",
            say=says(r2, [f"{vnum(a2)} seconds.", f"<That takes|It's> {vnum(a2)} s.", f"{m2} {sts} take {vnum(a2)} seconds."]))

    return Problem(
        ask=asks(rng, facts, q, iffs), program=prog, expect=exp,
        say=says(rng, [f"{vnum(ans)} seconds{naive}.", f"{vnum(ans)} s: {m} {sts} have {m - 1} gaps.",
                       f"<It takes|That's> {vnum(ans)} seconds.", f"The answer is {vnum(ans)} seconds.",
                       f"{vnum(ans)} seconds, since the time is in the gaps between {sts}.",
                       f"Exactly {vnum(ans)} seconds<, not a fraction more|>.",
                       f"It's {vnum(ans)} s<, at {g} seconds a gap|>.", f"{vnum(ans)} seconds from first to last."]),
        follow=[fit, other])


# ------------------------------------------------------------------------------------------------- full and half full

CONTAINERS = [("jar", "honey"), ("bucket", "water"), ("tin", "paint"), ("bottle", "oil"), ("pot", "soup"),
              ("barrel", "cider"), ("can", "milk"), ("crate", "apples")]


@riddle(1.0)
def half_full(rng):
    box, stuff = pick(rng, CONTAINERS)
    e = rng.randint(5, 90) * 10
    c = rng.randint(2, 50) * 40
    w1, w2 = e + c, e + c // 2
    sol = [(j, s) for j in range(0, w1 + 1, 10) for s in range(0, w1 + 1, 20) if j + s == w1 and j + s // 2 == w2]
    assert sol == [(e, c)]
    facts = [f"{an(box).capitalize()} {box} full of {stuff} weighs {w1} grams.", f"<With half the {stuff} gone|When it's half full>, it "
             f"weighs {w2} grams."]
    q = f"<How much does the empty {box} weigh|What does the {box} weigh on its own|How heavy is the empty {box}>?"
    iffs = [f"If {an(box)} {box} full of {stuff} weighs {w1} grams and the same {box} half full weighs {w2} grams, what does "
            f"the empty {box} weigh?"]
    if rng.random() < 0.5:
        prog = f"answer solve [{box} + {stuff} = {w1}, {box} + {stuff} / 2 = {w2}] for [{box}, {stuff}]"
        exp = f"{box} = {e}, {stuff} = {c}"
        why = [f"{e} grams for the {box} and {c} for the {stuff}.", f"{e} g<, with {c} g of {stuff} when full|>."]
    else:
        prog = f"let half = {w1} - {w2}  -- the {stuff} that went\nanswer ({box}: {w2} - half, half: half)"
        exp = f"({box}: {e}, half: {c // 2})"
        why = [f"{e} grams<: the {stuff} that went weighed {c // 2}|>.", f"{e} g, since half the {stuff} weighs {c // 2}."]

    def quarter(r2):
        return Problem(
            ask=[spin(r2, f"And what would it weigh a quarter full?"), spin(r2, f"<What about|And> with a quarter of the {stuff} left?")],
            program=f"let half = {w1} - {w2}\nlet {box} = {w2} - half\nanswer {box} + half / 2", expect=str(e + c // 4),
            say=says(r2, [f"{e + c // 4} grams.", f"<It would weigh|That's> {e + c // 4} g.", f"A quarter full, {e + c // 4} grams."]))

    def stuff_q(r2):
        return Problem(
            ask=[spin(r2, f"And how much {stuff} was in it when full?"), spin(r2, f"How much did the {stuff} itself weigh?")],
            program=f"answer 2 * ({w1} - {w2})", expect=str(c),
            say=says(r2, [f"{c} grams of {stuff}.", f"The {stuff} weighed {c} g.", f"{c} grams<, twice the drop|>."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=exp,
        say=says(rng, [f"The empty {box} weighs {e} grams.", f"<It's|That's> {e} g.",
                       f"The answer is {e} grams<, not half of {w1}|>.", f"On its own the {box} is {e} grams.",
                       f"Just {e} grams.", f"{e} grams<: the drop from {w1} to {w2} is half the {stuff}|>."] + why),
        follow=[quarter, stuff_q])


# ------------------------------------------------------------------------------------------------- up and down

GOODS = ["jacket", "bike", "television", "sofa", "phone", "lawnmower", "guitar", "camera", "rug", "desk"]


@riddle(1.0)
def up_then_down(rng):
    item, sym = pick(rng, GOODS), pick(rng, CUR)
    while True:
        p = rng.choice([5, 10, 10, 15, 20, 20, 25, 30, 40, 50])
        P = rng.randint(4, 120) * 5
        res = F(P) * (1 + F(p, 100)) * (1 - F(p, 100))
        if (res * 100).denominator == 1:
            break
    down_first = rng.random() < 0.3
    a, b = ("down", "up") if down_first else ("up", "down")
    facts = [f"{an(item).capitalize()} {item} costs {cash(P, sym)}.", f"Its price goes {a} {p}%<,| and> then <later |>goes {b} {p}%."]
    q = "<What does it cost now|What is the price now|How much is it now>?"
    iffs = [f"If {an(cash(P, sym))} {cash(P, sym)} {item} goes {a} {p}% and then {b} {p}%, what does it cost now?",
            f"{an(item).capitalize()} {item} at {cash(P, sym)} is marked {a} {p}%, then {b} {p}%. <What's the price now|Where does it end up>?"]
    s1, s2 = ("-", "+") if down_first else ("+", "-")
    loss = P - res
    if rng.random() < 0.5:
        prog = f"let price = {P} * (1 {s1} {p}%) * (1 {s2} {p}%)\nanswer (price: price, drop: {P} - price)"
    else:
        prog = f"let step = {P} * (1 {s1} {p}%)\nlet price = step {s2} step * {p}%\nanswer (price: price, drop: {P} - price)"
    exp = f"(price: {vnum(res)}, drop: {vnum(loss)})"

    def overall(r2):
        ch = ((1 + F(p, 100)) * (1 - F(p, 100)) - 1) * 100
        return Problem(
            ask=[spin(r2, "<And|So> what's the overall change in percent?"), spin(r2, "By what percentage did it change overall?")],
            program=f"answer ((1 + {p}%) * (1 - {p}%) - 1) * 100", expect=vnum(ch),
            say=says(r2, [f"Down {vnum(-ch)}% overall.", f"A drop of {vnum(-ch)}%.", f"<It's|Overall it's> {vnum(-ch)}% lower."]))

    def swap(r2):
        return Problem(
            ask=[spin(r2, f"<And|What> if it had gone {b} {p}% first and then {a} {p}%?"),
                 spin(r2, "Does the order matter? Try it the other way round.")],
            program=f"answer {P} * (1 {s2} {p}%) * (1 {s1} {p}%)", expect=vnum(res),
            say=says(r2, [f"Same result: {cash(res, sym)}.", f"{cash(res, sym)} again<: the order doesn't matter|>.",
                          f"Still {cash(res, sym)}."]))

    follows = [overall, swap]
    if p in (20, 50, 25, 40) and False:
        pass
    if p in (20, 50):
        def undo(r2):
            r = F(100 * p, 100 - p)
            return Problem(
                ask=[spin(r2, f"What rise would undo {an(p)} {p}% drop?"), spin(r2, f"After {an(p)} {p}% cut, what percentage rise gets back to the start?")],
                program=f"answer solve (1 - {p}%) * (1 + r / 100) = 1 for r", expect=f"r = {vnum(r)}",
                say=says(r2, [f"{an(vnum(r)).capitalize()} {vnum(r)}% rise.", f"{vnum(r)}%, not {p}%.", f"<You'd need|It takes> {vnum(r)}%."]))
        follows.append(undo)

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=exp,
        say=says(rng, [f"It costs {cash(res, sym)}<, not {cash(P, sym)}|>.", f"{cash(res, sym)}: {cash(loss, sym)} less than before.",
                       f"<Now it's|It ends at> {cash(res, sym)}.", f"The answer is {cash(res, sym)}.",
                       f"{cash(res, sym)}, because the second {p}% is of a different amount.",
                       f"Not back to {cash(P, sym)}: it's {cash(res, sym)}.", f"{cash(res, sym)} now.",
                       f"A bit lower, at {cash(res, sym)}."]),
        follow=follows)


# ------------------------------------------------------------------------------------------------- candles

@riddle(0.8)
def birthday_candles(rng):
    n = rng.randint(5, 90)
    tot = 0
    for age in range(1, n + 1):
        tot += age
    w = teller(rng)
    if w["n"] is None:
        facts = [f"I've had a cake on every birthday from my 1st to my {ordinal(n)}.",
                 "Each cake had one candle for each year of my age."]
        q = "How many candles have I blown out in all?"
        iffs = [f"If every birthday cake from my 1st to my {ordinal(n)} had one candle per year of age, how many "
                f"candles have I blown out<| altogether>?"]
    else:
        nm, his = w["n"], ("her" if w["he"] == "she" else "his")
        facts = [f"{nm} has had a cake on every birthday from {his} 1st to {his} {ordinal(n)}.",
                 f"Each cake had one candle for each year of {his} age."]
        q = f"How many candles has {nm} blown out <in all|altogether|so far>?"
        iffs = [f"How many candles has {nm} blown out, if every birthday cake from the 1st to the {ordinal(n)} had "
                f"one candle per year?"]
    r = rng.random()
    prog = (f"answer sum(1..{n})" if r < 0.4 else f"answer sum([age for age in 1..{n}])" if r < 0.7 else
            f"answer repeat total from 0 for age in 1..{n}: total + age")

    def passes(r2):
        x = r2.randint(20, tot + 200)
        s, a = 0, 0
        while s <= x:
            a, s = a + 1, s + a + 1
        return Problem(
            ask=[spin(r2, f"At which birthday did the total first pass {x}?"),
                 spin(r2, f"<And|So> on what birthday did the running total go over {x} candles?")],
            program=(f"let s = repeat s from (age: 0, total: 0) until s.total > {x}: (age: s.age + 1, total: s.total + "
                     f"s.age + 1)\nanswer s.age"), expect=str(a),
            say=says(r2, [f"On the {ordinal(a)} birthday.", f"At birthday number {a}.", f"<It passed|It went over> {x} at {a}."]))

    def from_to(r2):
        a0 = r2.randint(2, n - 1) if n > 3 else 2
        return Problem(
            ask=[spin(r2, f"And just from the {ordinal(a0)} birthday to the {ordinal(n)}?"),
                 spin(r2, f"How many from age {a0} to age {n}<, both included|>?")],
            program=f"answer sum({a0}..{n})", expect=str(sum(range(a0, n + 1))),
            say=says(r2, [f"{sum(range(a0, n + 1))} candles.", f"<That's|Then it's> {sum(range(a0, n + 1))}.",
                          f"{sum(range(a0, n + 1))} of them."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=str(tot),
        say=says(rng, [f"{tot} candles<, not {n}|>.", f"<That's|It comes to> {tot} candles.",
                       f"{tot}: every age from 1 to {n}, added up.", f"The answer is {tot}.", f"{tot} candles in all.",
                       f"A total of {tot}.", f"{tot}, adding every cake's candles.", f"All together, {tot}."]),
        follow=[passes, from_to])



# ------------------------------------------------------------------------------------------------- back and forth

SHUTTLES = [("walk", "dog", (3, 6), (8, 20), "runs", "run"),
            ("cycle", "drone", (10, 25), (30, 60), "flies", "fly"),
            ("row", "gull", (4, 9), (20, 40), "flies", "fly"),
            ("ride", "swallow", (8, 20), (30, 50), "flies", "fly"),
            ("jog", "puppy", (5, 9), (10, 18), "runs", "run")]


@riddle(1.0)
def back_and_forth(rng):
    pair, runner, (lo, hi), (rlo, rhi), goes, go = pick(rng, SHUTTLES)
    v1, v2, v3 = rng.randint(lo, hi), rng.randint(lo, hi), rng.randint(rlo, rhi)
    tm = F(rng.randint(1, 12), rng.choice([1, 2, 4]))
    d = (v1 + v2) * tm
    if d.denominator != 1 or d < 2:
        tm, d = F(2), F(2 * (v1 + v2))
    dist = v3 * tm
    assert d / (v1 + v2) * v3 == dist
    a, b = people(rng, 2)
    facts = [f"{a} and {b} start {d} km apart and {pair} straight towards each other, {a} at {v1} km/h "

             f"and {b} at {v2} km/h.",
             f"<At the same moment|As they set off>, {an(runner)} {runner} {goes} from {a} to {b}, turns back to {a}, and keeps "
             f"going back and forth at {v3} km/h until the two meet."]
    q = f"How far does the {runner} {go} <in total|altogether|before they meet>?"
    iffs = [f"If {a} and {b} start {d} km apart and walk towards each other at {v1} km/h and {v2} km/h, while a "
            f"{runner} shuttles between them at {v3} km/h until they meet, how far does the {runner} {go}?".replace(
                "walk towards", "move towards")]
    if rng.random() < 0.5:
        prog = f"let time = {d} km / ({v1} km/h + {v2} km/h)\nanswer time * {v3} km/h in km"
        exp = f"{vnum(dist)} km"
    else:
        prog = f"let hours = {d} / ({v1} + {v2})  -- until they meet\nanswer {v3} * hours"
        exp = vnum(dist)

    def how_long(r2):
        return Problem(
            ask=[spin(r2, f"<And|So> how long is the {runner} on the move?"),
                 spin(r2, f"For how many minutes does the {runner} keep going?")],
            program=f"answer {d} km / ({v1} km/h + {v2} km/h) in min", expect=f"{vnum(tm * 60)} min",
            say=says(r2, [f"{vnum(tm * 60)} minutes.", f"<Until they meet|The whole time>: {vnum(tm * 60)} min.",
                          f"It keeps going for {vnum(tm * 60)} minutes."]))

    def faster(r2):
        v4 = pick(r2, [v for v in range(rlo, rhi + 15) if v != v3])
        return Problem(
            ask=[spin(r2, f"And if the {runner} went at {v4} km/h?"), spin(r2, f"<What about|And> {an(runner)} {runner} doing {v4} km/h?")],
            program=f"let time = {d} km / ({v1} km/h + {v2} km/h)\nanswer time * {v4} km/h in km", expect=f"{vnum(v4 * tm)} km",
            say=says(r2, [f"Then it covers {vnum(v4 * tm)} km.", f"{vnum(v4 * tm)} km.", f"<That makes|It's> {vnum(v4 * tm)} km."]))

    def where(r2):
        return Problem(
            ask=[spin(r2, f"<And|So> how far from {a}'s start do they meet?"), spin(r2, f"Where do {a} and {b} meet?")],
            program=f"let time = {d} km / ({v1} km/h + {v2} km/h)\nanswer time * {v1} km/h in km", expect=f"{vnum(v1 * tm)} km",
            say=says(r2, [f"{vnum(v1 * tm)} km from {a}'s start.", f"After {a} has gone {vnum(v1 * tm)} km.",
                          f"{vnum(v1 * tm)} km along<, from {a}'s side|>."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=exp,
        say=says(rng, [f"The {runner} covers {vnum(dist)} km.", f"{vnum(dist)} km: it {goes} for as long as they walk.",
                       f"<It's|That's> {vnum(dist)} km<, no endless sum needed|>.", f"The answer is {vnum(dist)} km.",
                       f"{vnum(dist)} km<, in the time the two take to meet|>.", f"Just time it: {vnum(dist)} km.",
                       f"{vnum(dist)} km<, at {v3} km/h until they meet|>.", f"A total of {vnum(dist)} km."]),
        follow=[how_long, faster, where])


# ------------------------------------------------------------------------------------------------- doubling squares

DOUBLERS = [("grain", "grains", "of rice on the first square of a chessboard", "square", "squares", "on"),
            ("coin", "coins", "in the first box of a long row of boxes", "box", "boxes", "in"),
            ("bead", "beads", "on the first peg of a long rack", "peg", "pegs", "on"),
            ("stamp", "stamps", "on the first page of an album", "page", "pages", "on"),
            ("seed", "seeds", "in the first pot of a long row of pots", "pot", "pots", "in")]


@riddle(1.0)
def doubling_squares(rng):
    one, many, first, slot, slots, prep = pick(rng, DOUBLERS)
    a = rng.choice([1, 1, 1, 2, 3])
    k = rng.randint(6, 64 if one == "grain" else 40)
    v = a
    for _ in range(2, k + 1):
        v *= 2
    w = teller(rng)
    put = "put" if w["n"] is None else "puts"
    facts = [f"{w['s']} {put} {a} {one if a == 1 else many} {first}.",
             f"<Each|Every> {slot} after that gets <twice as many as|double the number on> the one before."]
    q = f"How many {many} go {prep} the {ordinal(k)} {slot}?"
    iffs = [f"If the 1st {slot} gets {a} {one if a == 1 else many} and each {slot} after it gets double the one "
            f"before, how many {many} are {prep} the {ordinal(k)} {slot}?"]
    if rng.random() < 0.5:
        prog = f"answer {a} * 2^({k} - 1)"
    else:
        prog = f"answer repeat {many} from {a} for {slot} in 2..{k}: 2 * {many}"
    tot = sum(a * 2 ** (s - 1) for s in range(1, k + 1))

    def total(r2):
        return Problem(
            ask=[spin(r2, f"<And|So> how many on the first {k} {slots} together?"), spin(r2, f"What's the total over all {k} {slots}?")],
            program=f"answer sum([{a} * 2^({slot} - 1) for {slot} in 1..{k}])", expect=str(tot),
            say=says(r2, [f"{tot} {many} in all.", f"<Together|Altogether> it's {tot}.", f"{tot}, just short of double the last."]))

    def passes(r2):
        x = r2.randint(a * 3, max(a * 4, v - 1))
        j = next(s for s in range(1, k + 1) if a * 2 ** (s - 1) > x)
        return Problem(
            ask=[spin(r2, f"Which is the first {slot} with more than {x} {many}?"), spin(r2, f"<When|On which {slot}> does it first go over {x}?")],
            program=f"answer find {slot} in 1..{k} where {a} * 2^({slot} - 1) > {x} lowest {slot}", expect=f"{slot} = {j}",
            say=says(r2, [f"The {ordinal(j)} {slot}.", f"{cap(slot)} {j}.", f"<It passes|It goes over> {x} on {slot} {j}."]))

    def compare(r2):
        return Problem(
            ask=[spin(r2, f"How many more are on the {ordinal(k)} {slot} than on all the earlier {slots} put together?"),
                 spin(r2, f"Compare the {ordinal(k)} {slot} with all the ones before it combined.")],
            program=f"answer {a} * 2^({k} - 1) - sum([{a} * 2^(s - 1) for s in 1..{k} - 1])", expect=str(a),
            say=says(r2, [f"Just {a} more.", f"<Only|Exactly> {a} more: each {slot} beats all before it by {a}.", f"{a} more."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=str(v),
        say=says(rng, [f"{v} {many}.", f"<It's|That's> {v}<, far more than you'd guess|>.", f"The {ordinal(k)} {slot} gets {v}.",
                       f"{v}: it doubles at every {slot} after the first.", f"The answer is {v}.", f"A whopping {v} {many}.",
                       f"{v} {many} on that {slot} alone.", f"Exactly {v}.", f"So it's {v}.",
                       f"I get {v}: doubling grows fast.", f"That works out to {v} {many}.", f"It comes to {v} by then."]),
        follow=[total, passes, compare])


# ------------------------------------------------------------------------------------------------- doubling pay

@riddle(0.9)
def doubling_pay(rng):
    sym = pick(rng, ["$", "€"])
    c = rng.choice([1, 1, 2, 5])
    n = rng.randint(15, 31)
    tot = sum(F(c, 100) * 2 ** (dd - 1) for dd in range(1, n + 1))
    while True:
        x = int(tot * F(rng.randint(30, 300), 100))
        step = 10 ** max(1, len(str(x)) - 2)
        x = max(step, x // step * step)
        if x != tot:
            break
    diff = tot - x
    who = pick(rng, ["A rich uncle", "A game show", "My boss", "A strange benefactor", "A contest"])
    cents = "cent" if c == 1 else "cents"
    facts = [f"{who} offers me a choice.",
             f"Option one: {cash(x, sym)} <straight away|today|in one go>.",
             f"Option two: {c} {cents} on day 1, then each day double the day before, for {n} days."]
    q = "Which option pays more in total, and by how much?"
    if rng.random() < 0.6:
        prog = (f"let doubling = sum([{amt(F(c, 100))} * 2^(day - 1) for day in 1..{n}])\n"
                f"answer (doubling: doubling, lump: {x}, difference: doubling - {x})")
    else:
        prog = (f"let doubling = sum([{c} * 2^(day - 1) for day in 1..{n}]) / 100\n"
                f"answer (doubling: doubling, lump: {x}, difference: doubling - {x})")
    win = (f"<the doubling wins|option two wins|the doubling comes out ahead> by {cash(diff, sym)}" if diff > 0 else
           f"<the lump sum wins|option one wins|the {cash(x, sym)} comes out ahead> by {cash(-diff, sym)}")

    def last_day(r2):
        p = F(c, 100) * 2 ** (n - 1)
        return Problem(
            ask=[spin(r2, f"<And|So> how much is paid on day {n} alone?"), spin(r2, f"What does the last day, day {n}, pay?")],
            program=f"answer {amt(F(c, 100))} * 2^({n} - 1)", expect=vnum(p),
            say=says(r2, [f"{cash(p, sym)} on day {n}.", f"Day {n} alone pays {cash(p, sym)}.", f"<That's|It's> {cash(p, sym)}."]))

    def tops(r2):
        y = pick(r2, [10, 100, 1000, 10000])
        j = next(dd for dd in range(1, 80) if F(c, 100) * 2 ** (dd - 1) > y)
        if j > n:
            y, j = 1, next(dd for dd in range(1, 80) if F(c, 100) * 2 ** (dd - 1) > 1)
        return Problem(
            ask=[spin(r2, f"On which day does a single day's payment first top {cash(y, sym)}?"),
                 spin(r2, f"When is the first day that pays more than {cash(y, sym)}?")],
            program=f"answer find day in 1..{n} where {amt(F(c, 100))} * 2^(day - 1) > {y} lowest day", expect=f"day = {j}",
            say=says(r2, [f"Day {j}.", f"On day {j}.", f"<It first tops|It passes> {cash(y, sym)} on day {j}."]))

    return Problem(
        ask=asks(rng, facts, q, shuffle=False), program=prog, expect=f"(doubling: {vnum(tot)}, lump: {x}, difference: {vnum(diff)})",
        say=says(rng, [f"{win}.", f"{win}<, since the doubling totals {cash(tot, sym)}|>.",
                       f"The doubling adds up to {cash(tot, sym)}, so {win}.", f"In the end {win}.",
                       f"<Here|This time> {win}.", f"{win}<. The last days do most of the work.|.>",
                       f"Over {n} days the doubling gives {cash(tot, sym)}; {win}.", f"The answer: {win}."]),
        follow=[last_day, tops])



# ------------------------------------------------------------------------------------------------- brothers and sisters

def _holds(spec, own_n, other_n):
    """Does a relation hold for a child with own_n others of its sex and other_n of the other?"""
    if spec[0] == "eq":
        return other_n == own_n
    if spec[0] == "add":
        return other_n == own_n + spec[1]
    return other_n == spec[1] * own_n


def _relation(rng, mine):
    other_w, own_w = ("brothers", "sisters") if mine == "girls" else ("sisters", "brothers")
    theirs = "boys" if mine == "girls" else "girls"
    own = f"{mine} - 1"
    kind = rng.choice(["eq", "eq", "more", "fewer", "times", "times"])
    if kind == "eq":
        return f"has as many {other_w} as {own_w}", f"{theirs} = {own}", ("eq",)
    if kind == "more":
        d = rng.randint(1, 3)
        return f"has {d} more {other_w if d > 1 else other_w[:-1]} than {own_w}", f"{theirs} = {own} + {d}", ("add", d)
    if kind == "fewer":
        d = rng.randint(1, 2)
        return f"has {d} fewer {other_w if d > 1 else other_w[:-1]} than {own_w}", f"{theirs} = {own} - {d}", ("add", -d)
    r = rng.choice([2, 3])
    word = "twice" if r == 2 and rng.random() < 0.5 else f"{r} times"
    return f"has {word} as many {other_w} as {own_w}", f"{theirs} = {r} * ({own})", ("times", r)


@riddle(1.0)
def brothers_and_sisters(rng):
    while True:
        gw, gc, gs = _relation(rng, "girls")
        bw, bc, bs = _relation(rng, "boys")
        sols = [(g, b) for g in range(1, 21) for b in range(1, 21) if _holds(gs, g - 1, b) and _holds(bs, b - 1, g)]
        if len(sols) == 1 and sum(sols[0]) <= 14 and min(sols[0]) >= 2:
            break
    g, b = sols[0]
    girl, boy = pick(rng, GIRLS), pick(rng, BOYS)
    if rng.random() < 0.5:
        facts = [f"In a family, each girl {gw}.", f"Each boy {bw}."]
    else:
        facts = [f"{girl} {gw}.", f"Her brother {boy} {bw}."]
    q = "How many <girls and how many boys|daughters and how many sons> are there<| in the family>?"
    iffs = [f"If every girl in a family {gw} and every boy {bw}, how many girls and how many boys are there?"]
    cond = f"{gc} and {bc}"
    prog = f"answer find girls in 1..20, boys in 1..20 where {cond}"

    def children(r2):
        return Problem(
            ask=[spin(r2, "<And|So> how many children is that?"), spin(r2, "How many kids in total?"),
                 spin(r2, "What's the size of the family<, children only|>?")],
            program=f"answer first([girls + boys for girls in 1..20, boys in 1..20 where {cond}])", expect=str(g + b),
            say=says(r2, [f"{g + b} children.", f"<That's|There are> {g + b} in all.", f"{g + b} children<, girls and boys together|>."]))

    def sisters(r2):
        return Problem(
            ask=[spin(r2, "<And|So> how many sisters does each girl have?"), spin(r2, "How many sisters has each girl got?")],
            program=f"answer first([girls - 1 for girls in 1..20, boys in 1..20 where {cond}])", expect=str(g - 1),
            say=says(r2, [f"{g - 1} sisters each.", f"Each girl has {g - 1}.", f"{g - 1}<, not counting herself|>."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=f"girls = {g}, boys = {b}",
        say=says(rng, [f"{g} girls and {b} boys.", f"There are {g} girls and {b} boys<: nobody is their own sibling|>.",
                       f"<It's|That's> {g} girls, {b} boys.", f"{b} boys and {g} girls<: a child never counts as their own sibling|>.",
                       f"The family has {g} girls and {b} boys.", f"Girls: {g}. Boys: {b}.",
                       f"{g} daughters and {b} sons.", f"The answer is {g} girls and {b} boys.",
                       f"So it's {g} girls and {b} boys.", f"I get {g} girls with {b} boys.", f"That works out to {g} and {b}."]),
        follow=[children, sisters])


# ------------------------------------------------------------------------------------------------- swapped digits

ELDERS = [("mother", "mum", "she"), ("father", "dad", "he"), ("grandmother", "gran", "she"),
          ("grandfather", "grandad", "he"), ("aunt", "aunt", "she"), ("uncle", "uncle", "he")]


def _swap_sols(k, r, future):
    out = []
    for c in range(10, 100):
        p = 10 * (c % 10) + c // 10
        if not 10 <= p <= 99:
            continue
        if (future and p + k == r * (c + k)) or (not future and p - k == r * (c - k)):
            out.append((c, p))
    return out


@riddle(0.9)
def swapped_ages(rng):
    rel, var, he = pick(rng, ELDERS)
    while True:
        k, r, future = rng.randint(2, 30), rng.choice([2, 2, 3]), rng.random() < 0.6
        sols = _swap_sols(k, r, future)
        if len(sols) == 1 and sols[0][1] - sols[0][0] >= 16 and (future or sols[0][0] - k >= 1):
            break
    c, p = sols[0]
    times = ("twice" if r == 2 else "3 times")
    w = teller(rng)
    if w["n"] is None:
        me, my, kid = "me", "my", "me"
        facts = [f"My {rel}'s age is my age with the two digits swapped<, and we both have two-digit ages|; we both have two-digit ages>.",
                 f"In {k} years {he} will be {times} as old as me." if future else
                 f"{k} years ago {he} was {times} as old as me."]
        q = "How old are we <now|today>?"
    else:
        nm = w["n"]
        me, my, kid = nm, f"{nm}'s", ident_name(nm)
        facts = [f"{nm}'s {rel} has an age that is {nm}'s age with the two digits swapped; both ages have two digits.",
                 f"In {k} years the {rel} will be {times} as old as {nm}." if future else
                 f"{k} years ago the {rel} was {times} as old as {nm}."]
        q = f"How old are {nm} and the {rel} <now|today>?"
    op = "+" if future else "-"
    prog = (f"answer find {kid} in 10..99, {var} in 10..99 where {var} = 10 * ({kid} mod 10) + {kid} div 10 "
            f"and {var} {op} {k} = {r} * ({kid} {op} {k})")
    where = f"{kid} in 10..99, {var} in 10..99 where {var} = 10 * ({kid} mod 10) + {kid} div 10 and {var} {op} {k} = {r} * ({kid} {op} {k})"

    def born(r2):
        return Problem(
            ask=[spin(r2, f"<So|And> how old was the {rel} when {'I was' if me == 'me' else me + ' was'} born?"),
                 spin(r2, f"What's the age gap between them?")],
            program=f"answer first([{var} - {kid} for {where}])", expect=str(p - c),
            say=says(r2, [f"{p - c}.", f"The gap is {p - c} years.", f"<They're|That's> {p - c} years apart."]))

    def later(r2):
        j = r2.randint(1, 20)
        return Problem(
            ask=[spin(r2, f"And what will their ages add up to in {plural(j, 'year')}?"), spin(r2, f"In {plural(j, 'year')}, what's the sum of the two ages?")],
            program=f"answer first([{var} + {kid} + 2 * {j} for {where}])", expect=str(p + c + 2 * j),
            say=says(r2, [f"{p + c + 2 * j}.", f"They'll add up to {p + c + 2 * j}.", f"<A total of|Together> {p + c + 2 * j}."]))

    return Problem(
        ask=asks(rng, facts, q, shuffle=False), program=prog, expect=f"{kid} = {c}, {var} = {p}",
        say=says(rng, [f"{cap(me) if me != 'me' else 'You'} {'are' if me == 'me' else 'is'} {c} and the {rel} is {p}.",
                       f"{c} and {p}<: swap the digits of {c} to get {p}|>.", f"The ages are {c} and {p}.",
                       f"{c} for {me if me != 'me' else 'you'}, {p} for the {rel}.", f"<It's|That's> {c} and {p}.",
                       f"The {rel} is {p}, the younger one {c}.", f"Ages {c} and {p}.", f"{p} and {c}, digits swapped.",
                       f"So it's {c} and {p}.", f"I get {c} for the younger and {p} for the {rel}."]),
        follow=[born, later])


def ident_name(n: str) -> str:
    return n.lower()


# ------------------------------------------------------------------------------------------------- drying

PRODUCE = ["cucumbers", "watermelons", "mushrooms", "grapes", "tomatoes", "strawberries", "courgettes"]
DRY = [(99, 98), (99, 97), (99, 96), (99, 95), (98, 96), (98, 95), (98, 90), (96, 92), (95, 90), (90, 80), (99, 90)]


@riddle(1.0)
def drying_out(rng):
    stuff = pick(rng, PRODUCE)
    while True:
        p1, p2 = pick(rng, DRY)
        m = rng.choice([rng.randint(1, 50) * 10, rng.randint(10, 200)])
        new = F(m) * (100 - p1) / (100 - p2)
        if (new * 10).denominator == 1:
            break
    facts = [f"<{cap(an(m))}|One> {m} kg <batch|load|crate> of {stuff} is {p1}% water.",
             f"After <a few days in the sun|some time drying|a week in storage>, it is {p2}% water."]
    q = "How much does it weigh now?"
    iffs = [f"If {m} kg of {stuff} that are {p1}% water dry out until they are {p2}% water, what do they weigh then?",
            f"What does {an(m)} {m} kg load of {stuff} weigh after drying from {p1}% water to {p2}% water?"]
    assert next(w for w in [F(j, 10) for j in range(1, 10 * m + 1)] if w * (100 - p2) == m * (100 - p1)) == new
    dry = F(m * (100 - p1), 100)
    if rng.random() < 0.5:
        prog = f"let solid = {m} kg * (100% - {p1}%)\nanswer (solid: solid, weight: solid / (100% - {p2}%))"
        exp = f"(solid: {vnum(dry)} kg, weight: {vnum(new)} kg)"
    else:
        prog = f"let solid = {m} * (100% - {p1}%)\nanswer (solid: solid, w: solution(solve solid = w * (100% - {p2}%) for w))"
        exp = f"(solid: {vnum(dry)}, w: {vnum(new)})"

    def lost(r2):
        return Problem(
            ask=[spin(r2, "<And|So> how much water <dried off|was lost>?"), spin(r2, "How many kilograms of water went?")],
            program=f"let solid = {m} kg * (100% - {p1}%)\nanswer {m} kg - solid / (100% - {p2}%)", expect=f"{vnum(m - new)} kg",
            say=says(r2, [f"{vnum(m - new)} kg of water.", f"<It lost|That's> {vnum(m - new)} kg.", f"{vnum(m - new)} kg went."]))

    def further(r2):
        opts = [q3 for q3 in range(50, p2) if (F(m) * (100 - p1) / (100 - q3) * 10).denominator == 1]
        q3 = pick(r2, opts) if opts else p2
        n3 = F(m) * (100 - p1) / (100 - q3)
        return Problem(
            ask=[spin(r2, f"And if it dried further, down to {q3}% water?"), spin(r2, f"What would it weigh at {q3}% water?")],
            program=f"let solid = {m} kg * (100% - {p1}%)\nanswer solid / (100% - {q3}%)", expect=f"{vnum(n3)} kg",
            say=says(r2, [f"{vnum(n3)} kg.", f"<Then it weighs|It would be> {vnum(n3)} kg.", f"At {q3}% water: {vnum(n3)} kg."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=exp,
        say=says(rng, [f"{vnum(new)} kg<, far less than it looks|>.", f"It now weighs {vnum(new)} kg.",
                       f"{vnum(new)} kg: the dry part stays at {vnum(dry)} kg.",
                       f"<Only|Just> {vnum(new)} kg.", f"The answer is {vnum(new)} kg.",
                       f"Down to {vnum(new)} kg.", f"{vnum(new)} kg, because the solid share grows.",
                       f"{an(m).capitalize()} {m} kg load ends up at {vnum(new)} kg."]),
        follow=[lost, further])


# ------------------------------------------------------------------------------------------------- overlap

GROUPS = [("a class", "pupils", "play football", "play chess", "do"),
          ("an office", "people", "drink tea", "drink coffee", "drink"),
          ("a book club", "members", "own a dog", "own a cat", "own"),
          ("a tour group", "travellers", "have been to Spain", "have been to Italy", "have been to"),
          ("a choir", "singers", "play the piano", "play the guitar", "play"),
          ("a running club", "runners", "swim", "cycle", "do")]


@riddle(1.0)
def both_groups(rng):
    grp, ppl, va, vb, do = pick(rng, GROUPS)
    while True:
        n = rng.randint(15, 60)
        neither = rng.randint(0, n // 4)
        both = rng.randint(1, n // 3)
        oa, ob = rng.randint(1, n), rng.randint(1, n)
        if oa + ob + both + neither == n:
            break
    a, b = oa + both, ob + both
    assert [x for x in range(n + 1) if a + b - x + neither == n] == [both]
    union = f"({n} - {neither})" if neither else str(n)
    none = (f"{neither} <do neither|do none of these|do neither of the two>" if neither else
            "")
    facts = [f"In {grp} of {n} {ppl}, {a} {va} and {b} {vb}.",
             f"<Of the {n}|Of them>, {none}." if neither else
             "<Everyone|Each of them> <does at least one of the two|does one or the other, or both>."]
    q = "How many <of them |>do both?"
    if rng.random() < 0.5:
        prog = (f"answer find both in 0..{n} where {a} + {b} - both + {neither} = {n}" if neither else
                f"answer find both in 0..{n} where {a} + {b} - both = {n}")
        exp = f"both = {both}"
    else:
        prog = (f"let at_least_one = {n} - {neither}\nanswer {a} + {b} - at_least_one" if neither else
                f"answer {a} + {b} - {n}  -- everyone is in at least one")
        exp = str(both)

    def only_a(r2):
        return Problem(
            ask=[spin(r2, f"<And|So> how many {va} but not the other?"), spin(r2, f"How many only {va}?")],
            program=f"let both = {a} + {b} - {union}\nanswer (both: both, only: {a} - both)", expect=f"(both: {both}, only: {oa})",
            say=says(r2, [f"{oa} {ppl}.", f"<Only|Just> {oa}.", f"{oa} of them<, {a} minus the {both} who do both|>."]))


    def one(r2):
        return Problem(
            ask=[spin(r2, "<And|So> how many do exactly one of the two?"), spin(r2, "How many do one but not both?")],
            program=f"let both = {a} + {b} - {union}\nanswer {a} + {b} - 2 * both", expect=str(oa + ob),
            say=says(r2, [f"{oa + ob} {ppl}.", f"<Exactly|Just> one: {oa + ob}.", f"{oa + ob} of them."]))

    return Problem(
        ask=asks(rng, facts, q, shuffle=False), program=prog, expect=exp,

        say=says(rng, [f"{both} {do} both.", f"{both} of them<: {a} + {b} counts them twice|>.",
                       f"<It's|That's> {both}.", f"The answer is {both}.", f"{both}, the overlap.",
                       f"{both} {'is' if both == 1 else 'are'} in both groups.", f"Exactly {both}.", f"{both}<, the ones counted in both groups|>."]),
        follow=[only_a, one])


# ------------------------------------------------------------------------------------------------- folding paper

@riddle(0.9)
def paper_folds(rng):
    t = pick(rng, [F(1, 10), F(5, 100), F(8, 100), F(2, 10), F(1, 10)])
    n = rng.randint(6, 20)
    cm = t * 2 ** n / 10
    stack = t
    for _ in range(n):
        stack *= 2
    assert stack / 10 == cm
    sheet = pick(rng, ["sheet of paper", "page from a notebook", "sheet of tissue paper", "sheet of foil"])
    facts = [f"{an(sheet).capitalize()} {sheet} is {vnum(t)} mm thick.", f"<Imagine|Suppose|Say> you could fold it in half {n} times."]
    q = "How thick would the folded stack be, in cm?"
    iffs = [f"If {an(vnum(t))} {vnum(t)} mm {sheet} could be folded in half {n} times, how thick would it be in cm?",
            f"How many cm thick is {an(vnum(t))} {vnum(t)} mm {sheet} after being folded in half {n} times?"]
    if rng.random() < 0.6:
        prog = f"answer {vnum(t)} mm * 2^{n} in cm"
    else:
        prog = f"let stack = repeat thick from {vnum(t)} mm for fold in 1..{n}: 2 * thick\nanswer stack in cm"

    def height(r2):
        hm = pick(r2, [1, 2, 10, 50, 100, 330, 1000, 8848])
        j = next(f for f in range(1, 61) if t * 2 ** f >= hm * 1000)
        return Problem(
            ask=[spin(r2, f"How many folds would it take to reach {plural(hm, 'metre')}?"),
                 spin(r2, f"<And|So> after how many folds is it at least {hm} m thick?")],
            program=f"answer find folds in 1..60 where {vnum(t)} mm * 2^folds >= {hm} m lowest folds", expect=f"folds = {j}",
            say=says(r2, [f"{j} folds.", f"<Just|Only> {j} folds.", f"After {j} folds it passes {hm} m."]))

    def metres(r2):
        n2 = r2.randint(21, 42)
        mm = t * 2 ** n2 / 1000
        return Problem(
            ask=[spin(r2, f"And with {n2} folds, in metres?"), spin(r2, f"<What about|And> {n2} folds? Give it in metres.")],
            program=f"answer {vnum(t)} mm * 2^{n2} in m", expect=f"{vnum(mm)} m",
            say=says(r2, [f"{vnum(mm)} m.", f"<That's|It's> {vnum(mm)} metres.", f"{vnum(mm)} metres<, astonishingly|>."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=f"{vnum(cm)} cm",
        say=says(rng, [f"{vnum(cm)} cm<: each fold doubles the stack rather than adding a sheet|>.", f"{vnum(cm)} cm: each fold doubles it.",
                       f"{vnum(cm)} cm thick.", f"The answer is {vnum(cm)} cm.", f"<It's|That's> {vnum(cm)} cm.",
                       f"{vnum(cm)} cm, since it doubles {n} times.", f"A stack {vnum(cm)} cm thick.", f"Exactly {vnum(cm)} cm.",
                       f"So it's {vnum(cm)} cm.", f"I get {vnum(cm)} cm, not a few millimetres.",
                       f"That works out to {vnum(cm)} cm.", f"It comes to {vnum(cm)} cm after {n} folds."]),
        follow=[height, metres])


# ------------------------------------------------------------------------------------------------- there and back

TRIPS = [("drives", "drive", (30, 120), "to the coast"), ("cycles", "cycle", (10, 36), "to the next town"),
         ("runs", "run", (6, 16), "to the lighthouse"), ("rides", "ride", (12, 40), "to the farm"),
         ("sails", "sail", (6, 30), "to the island")]


@riddle(1.0)
def there_and_back(rng):
    verb, base, (lo, hi), place = pick(rng, TRIPS)
    while True:
        v1, v2 = rng.randint(lo, hi), rng.randint(lo, hi)
        avg = F(2 * v1 * v2, v1 + v2)
        if v1 != v2 and avg.denominator == 1:
            break
    ds = [j for j in range(5, 301) if (j * 60) % v1 == 0 and (j * 60) % v2 == 0]
    d = pick(rng, ds) if ds else v1 * v2
    w = teller(rng)
    s = w["s"]
    vv = base if w["n"] is None else verb
    come = "come" if w["n"] is None else "comes"
    facts = [f"{s} {vv} {d} km {place} at {v1} km/h<,| and> {come} back the same way at {v2} km/h."]
    q = "What is the average speed for the whole round trip?"
    iffs = [f"If {s} {vv} {d} km {place} at {v1} km/h and back at {v2} km/h, what's the average speed overall?"]
    assert 2 * F(d) / (F(d, v1) + F(d, v2)) == avg
    if rng.random() < 0.6:
        prog = (f"let d = {d} km\nlet time = d / ({v1} km/h) + d / ({v2} km/h)\nanswer 2 * d / time in km/h")
        exp = f"{vnum(avg)} km/h"
    else:
        prog = f"let hours = {d} / {v1} + {d} / {v2}\nanswer 2 * {d} / hours"
        exp = vnum(avg)

    def total_time(r2):
        tmin = F(d * 60, v1) + F(d * 60, v2)
        return Problem(
            ask=[spin(r2, "<And|So> how long does the round trip take?"), spin(r2, "What's the total time, there and back?")],
            program=f"answer ({d} km / ({v1} km/h) + {d} km / ({v2} km/h)) in min", expect=f"{vnum(tmin)} min",
            say=says(r2, [f"{vnum(tmin)} minutes.", f"<It takes|That's> {vnum(tmin)} min.", f"{vnum(tmin)} minutes in all."]))

    def target(r2):
        opts = [x for x in range(v1 + 1, 2 * v1) if (F(x * v1, 2 * v1 - x)).denominator == 1 and x != avg]
        if not opts:
            return total_time(r2)
        x = pick(r2, opts)
        back = F(x * v1, 2 * v1 - x)
        return Problem(
            ask=[spin(r2, f"How fast would the way back need to be for an average of {x} km/h?"),
                 spin(r2, f"<And|What> if I wanted the round trip to average {x} km/h: what speed back?")],
            program=f"answer solve 2 / (1 / {v1} + 1 / back) = {x} for back", expect=f"back = {vnum(back)}",
            say=says(r2, [f"{vnum(back)} km/h on the way back.", f"<You'd need|It takes> {vnum(back)} km/h.", f"{vnum(back)} km/h."]))

    return Problem(
        ask=asks(rng, facts, q, iffs, shuffle=False), program=prog, expect=exp,
        say=says(rng, [f"{vnum(avg)} km/h<, not the mean of the two speeds|>.", f"The average is {vnum(avg)} km/h.",
                       f"{vnum(avg)} km/h: more time is spent at the slower speed.", f"<It's|That's> {vnum(avg)} km/h.",
                       f"The answer is {vnum(avg)} km/h.", f"{vnum(avg)} km/h over the round trip.",
                       f"Total distance over total time: {vnum(avg)} km/h.", f"Only {vnum(avg)} km/h.",
                       f"So it's {vnum(avg)} km/h.", f"I get {vnum(avg)} km/h, below the simple mean.",
                       f"That works out to {vnum(avg)} km/h.", f"It comes to {vnum(avg)} km/h for the trip."]),

        follow=[total_time, target],
        clarify=(spin(rng, f"I go {d} km {place} at {v1} km/h and come back the same way. What's my average speed?"),
                 "How fast is the trip back?", f"{v2} km/h."))

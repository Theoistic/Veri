"""Lookup, then a sum: the documents give one or more values, the user gives the rest, and a second program works it
out. The ways of `lookup.py` hold here too:
    - the lookup program is `answer lookup("item topic")`, or one list of lookups for several values;
    - the sum is a second program, written with the numbers as the passages print them;
    - a follow-up that changes the user's number ("And for 6?") reuses the number already printed: no new lookup;
    - the user gives the value themselves: no lookup at all (`docs` stays None).

Every family is generic over worlds: it draws a topic by its sort, unit and `sums` hints and speaks of the item through
`t.noun` ("going by the pitch fee for Elmwood campsite"), so that a world written later reads as well.
"""

from __future__ import annotations

import calendar
import datetime
import re
from fractions import Fraction as F

from core import Problem, an, dec, family, money, plural, say_date, say_time, spin, text_value, vnum
from lookup import add_months, cued, look, other_topic
from lookup_worlds import World, bare, cap, draw_world, short

# ------------------------------------------------------------------------------------------------- helpers

# how Veri writes a span of each unit, and the units it knows for a measure
SPAN = {"minute": "min", "hour": "h", "day": "days", "week": "weeks", "month": "months", "year": "years"}
UNITS = {"kg", "g", "km", "m", "cm", "mm", "litres"}


def asks(rng, w: World, forms: list[str], k: int = 3, chance: float = 0.5) -> list[str]:
    """k wordings of one question, from different forms, some with a word about the documents."""
    return [cued(rng, w, spin(rng, s), chance) for s in rng.sample(forms, min(k, len(forms)))]


def says(rng, forms: list[str], k: int = 4) -> list[str]:
    return [spin(rng, s) for s in rng.sample(forms, min(k, len(forms)))]


IRREGULAR = {"child": "children", "person": "people", "man": "men", "woman": "women", "foot": "feet", "sheep": "sheep",
             "mouse": "mice", "tooth": "teeth", "goose": "geese", "fish": "fish", "series": "series"}


def many(n, one: str) -> str:
    """"6 nights", "1 ticket", "5 children"."""
    return plural(n, one, IRREGULAR.get(one))


def ones(one: str) -> str:
    """The plural of a word, without a number."""
    return many(2, one)[2:]


def sign_of(w: World) -> str:
    return w.sign


def vspan(n, unit: str) -> str:
    return f"{vnum(n)} {SPAN[unit].rstrip('s') if n == 1 else SPAN[unit]}"


def vdate(d: datetime.date) -> str:
    return f"date({d.year}, {d.month}, {d.day})"


def vtime(h: int, m: int) -> str:
    return f"time({h}, {m})"


def shift(d: datetime.date, n: int, unit: str, back: bool = False) -> datetime.date:
    """A day so many days, weeks, months or years on (or back)."""
    s = -1 if back else 1
    if unit in ("month", "year"):
        return add_months(d, s * n * (12 if unit == "year" else 1))
    return d + datetime.timedelta(days=s * n * (7 if unit == "week" else 1))


def a_date(rng, lo: int = 2022, hi: int = 2026) -> datetime.date:
    return datetime.date(rng.randint(lo, hi), rng.randint(1, 12), rng.randint(1, 28))


def again_n(rng, m: int, what: str) -> list[str]:
    """"And for 6?": the same question with the user's number changed; `what` is the thing counted, in the plural."""
    forms = [f"<And|And for|What about|How about> {m}?", f"And if <it's|it were|I make it> {m} {what}<?| instead?>",
             f"<Make that|Change that to|Now try> {m} {what}<.|, please.>", f"<Same question|The same> for {m} {what}<.|?>",
             f"What about {m} {what}?", f"<OK, and|Right, and> {m} {what}?", f"And with {m} {what}?",
             f"<Hm, |>{m} {what} then?"]
    return [spin(rng, s) for s in rng.sample(forms, 2)]


def follow_n(build, n: int, lo: int, hi: int, what: str):
    """A follow-up that asks again with another number; `build(rng, m, ask)` makes the problem."""
    def ask(rng):
        m = rng.choice([x for x in range(lo, hi + 1) if x != n])
        return build(rng, m, again_n(rng, m, what))
    return ask


def money_each(t) -> bool:
    return t.sort == "money" and "each" in t.sums


# ------------------------------------------------------------------------------------------------- money for several

@family("lookup", 1.2)
def buy_several(rng):
    """n of something at a price that was read."""
    w, it, t = draw_world(rng, money_each)
    x, n, each = w.facts[it, t.name], rng.randint(2, 12), t.sums["each"]
    q, noun, shown, eaches = w.query(rng, it, t.name), t.noun, w.shown(it, t.name), ones(each)
    a_each = f"{an(each)} {each}"

    def reply(rng, n, named=True):
        """A follow-up's reply does not name the item: its name may hold a number the follow-up did not say."""
        tot = w.show(t, x * n)
        return says(rng, [
            f"{shown} <each|{a_each}|per {each}>, so {n} {eaches} <come to|cost> {tot}.",
            f"{n} {eaches} cost {tot}, at {shown} <each|{a_each}>.",
            f"<The total is|It comes to> {tot} for {n} {eaches} at {shown} each.",
            f"At {shown} per {each}, you'd pay {tot} for {n}.",
            f"{cap(noun)} for {it} is {shown}, so {n} {eaches} <add up to|make> {tot}." if named else
            f"{cap(noun)} is {shown}, so {n} {eaches} <add up to|make> {tot}.",
            f"That's {tot}: {shown} <each|{a_each}>, times {n}.",
            f"<You'll|You would> pay {tot}. <The documents give|I found> {shown} per {each}."])

    def more(rng, m, ask):
        return Problem(ask=ask, program=f"answer {m} * {vnum(x)}", expect=vnum(x * m), say=reply(rng, m, False),
                       follow=[follow_n(more, m, 2, 15, eaches)])

    forms = [
        f"<I need|I want|We need> {n} {eaches}. <Going by|Using|With> {noun} for {it}, <what will that cost|how much is that|what does that come to>?",
        f"How much <are|would I pay for> {n} {eaches}, <going by|at> {noun} for {it}?",
        f"What do {n} {eaches} cost <at|going by> {noun} for {it}?",
        f"Work out the cost of {n} {eaches} <at|with> {noun} for {it}<.|, please.>",
        f"<I'm|We're> <planning|budgeting> for {n} {eaches}. What's the total, going by {noun} for {it}?",
        f"{cap(noun)} for {it}, times {n}: what's the total?",
        f"Before I decide, what would {n} {eaches} come to <with|at> {noun} for {it}?",
        f"Take {noun} for {it} and tell me what {n} {eaches} <cost|come to>.",
        f"If I <get|take> {n} {eaches}, how much is that in total, <at|going by> {noun} for {it}?"]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer {n} * {vnum(x)}", expect=vnum(x * n), say=reply(rng, n), fact=[shown],
        follow=[follow_n(more, n, 2, 15, eaches)] + [f for f in (other_topic(w, it, t.name),) if f])


@family("lookup", 1)
def budget_left(rng):
    """What is left of a budget after n of something."""
    w, it, t = draw_world(rng, money_each)
    x, n, each = w.facts[it, t.name], rng.randint(2, 9), t.sums["each"]
    cost = x * n
    step = 10 if cost < 200 else 100 if cost < 3000 else 1000
    budget = (int(cost) // step + rng.randint(1, 6)) * step
    q, noun, shown, eaches = w.query(rng, it, t.name), t.noun, w.shown(it, t.name), ones(each)
    b, c, left = money(budget, w.sign), w.show(t, cost), w.show(t, budget - cost)
    forms = [
        f"I have {b} <to spend|in my budget|set aside>. <If I buy|After> {n} {eaches}, <going by|at> {noun} for {it}, how much <is left|will I have left|remains>?",
        f"My budget is {b}. What's left after {n} {eaches} at {noun} for {it}?",
        f"How much of my {b} is left if I <pay for|buy> {n} {eaches}<,| going by> {noun} for {it}?",
        f"<We've got|There's> {b} <for this|in the kitty>. {n} {eaches} at {noun} for {it}: what remains?",
        f"Out of {b}, I <need|want> {n} {eaches}. With {noun} for {it}, what's the cost and what's left?",
        f"<Tell me|Work out> what's left of {b} once I've paid for {n} {eaches}, <going by|at> {noun} for {it}.",
        f"If {noun} for {it} applies to {n} {eaches}, how much of {b} do I keep?"]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer (cost: {n} * {vnum(x)}, left: {budget} - {n} * {vnum(x)})",
        expect=f"(cost: {vnum(cost)}, left: {vnum(budget - cost)})", fact=[shown],
        say=says(rng, [
            f"{n} {eaches} at {shown} cost {c}, which leaves {left} of your {b}.",
            f"<You'd have|You'll have> {left} left: {n} {eaches} come to {c} at {shown} each.",
            f"At {shown} <each|per {each}>, {n} cost {c}. That leaves {left}.",
            f"The cost is {c} ({shown} per {each}), so {left} <remains|is left> of {b}.",
            f"{left} is left. {n} {eaches} <take|use up> {c} of it, at {shown} each.",
            f"<With|Going by> {shown} per {each}, you spend {c} and keep {left}."]))


@family("lookup", 1)
def how_many_for_budget(rng):
    """How many can be bought with a budget, and what is left over."""
    w, it, t = draw_world(rng, money_each)
    x, each = w.facts[it, t.name], t.sums["each"]
    k = rng.randint(2, 12)
    step = next(v for lim, v in ((5, 1), (50, 5), (200, 10), (1000, 50), (10 ** 9, 100)) if x < lim)
    budget = int((x * k + x * rng.randint(1, 9) / 10) // step * step)
    budget += step if budget < x * k else 0
    k = int(budget // x)
    left = budget - k * x
    q, noun, shown, eaches = w.query(rng, it, t.name), t.noun, w.shown(it, t.name), ones(each)
    b = money(budget, w.sign)
    forms = [
        f"I have {b}. How many {eaches} can I <get|afford|pay for>, going by {noun} for {it}?",
        f"With {b} to spend, how many {eaches} <is that|will that buy> at {noun} for {it}?",
        f"How many {eaches} does {b} cover, <going by|at> {noun} for {it}? And what's left over?",
        f"<My budget is|I've set aside> {b}. <Going by|With> {noun} for {it}, how many {eaches} <fit in it|can I have>?",
        f"<Tell me|Work out> how many {eaches} {b} buys at {noun} for {it}, and what's left.",
        f"<At|Going by> {noun} for {it}, what's the most {eaches} I can get for {b}?",
        f"If I spend no more than {b}, how many {eaches} is that, with {noun} for {it}?"]
    lf = w.show(t, left)
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer ({ident_of(each)}: {budget} div {vnum(x)}, left: {budget} - ({budget} div {vnum(x)}) * {vnum(x)})",
        expect=f"({ident_of(each)}: {k}, left: {vnum(left)})", fact=[shown],
        say=says(rng, [
            f"At {shown} <each|per {each}>, {b} <buys|covers|gets you> {many(k, each)}, with {lf} left over.",
            f"You can <get|afford> {many(k, each)}. {cap(noun)} is {shown}, so {lf} is left.",
            f"{many(k, each)}, and {lf} to spare: {noun} for {it} is {shown}.",
            f"<That's|It's> {many(k, each)} at {shown} each, leaving {lf}.",
            f"{cap(noun)} for {it} is {shown}. {b} is enough for {many(k, each)}, with {lf} left.",
            f"With {shown} per {each}, the most is {many(k, each)}; {lf} remains."]))


def ident_of(word: str) -> str:
    """A word as a field name of a Veri record: "ticket" is tickets."""
    return re.sub(r"[^a-z0-9]+", "_", ones(word).lower()).strip("_")


@family("lookup", 1)
def change_from_note(rng):
    """n of something paid with one note: the cost, and the change."""
    w, it, t = draw_world(rng, money_each)
    for _ in range(50):
        x = w.facts[it, t.name]
        n = rng.randint(1, 6)
        notes = [v for v in (5, 10, 20, 50, 100, 200, 500) if v > x * n and v <= x * n * 4 + 5]
        if notes:
            break
        w, it, t = draw_world(rng, money_each)
    else:
        raise ValueError("no price fits a note")
    note = rng.choice(notes)
    cost = x * n
    q, noun, shown, eaches = w.query(rng, it, t.name), t.noun, w.shown(it, t.name), ones(t.sums["each"])
    what = many(n, t.sums["each"])
    b, c, ch = money(note, w.sign), w.show(t, cost), w.show(t, note - cost)
    forms = [
        f"I'm paying for {what} with {an(note)} {b} note. <Going by|At> {noun} for {it}, what change do I get?",
        f"How much change from {b} for {what}, <going by|at> {noun} for {it}?",
        f"If I hand over {b} for {what}, what comes back? <Use|Take> {noun} for {it}.",
        f"I've only got {an(note)} {b} note. {cap(what)} at {noun} for {it}: what's my change?",
        f"What change should I get from {b}, buying {what} at {noun} for {it}?",
        f"<Work out|Tell me> the change from {b} for {what}, <going by|with> {noun} for {it}.",
        f"{cap(noun)} for {it} applies, and I pay {b} for {what}. How much do I get back?"]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer (cost: {n} * {vnum(x)}, change: {note} - {n} * {vnum(x)})" if n > 1 else
                f"answer (cost: {vnum(x)}, change: {note} - {vnum(x)})",
        expect=f"(cost: {vnum(cost)}, change: {vnum(note - cost)})", fact=[shown],
        say=says(rng, [
            f"{cap(what)} at {shown} <come to|cost> {c}, so you get {ch} back from {b}." if n > 1 else
            f"It costs {shown}, so you get {ch} back from {b}.",
            f"Your change is {ch}: {noun} is {shown}, and the total is {c}." if n > 1 else
            f"Your change is {ch}: {noun} is {shown}.",
            f"<You'll get|Expect> {ch} <back|in change>. The cost is {c} at {shown} <each|per {t.sums['each']}>." if n > 1 else
            f"<You'll get|Expect> {ch} <back|in change> from {b}, at {shown}.",
            f"{ch} change. {cap(noun)} for {it} is {shown}, which makes {c}." if n > 1 else
            f"{ch} change. {cap(noun)} for {it} is {shown}.",
            f"The total is {c} ({shown} <each|per {t.sums['each']}>), leaving {ch} from your {b} note." if n > 1 else
            f"It's {shown}, leaving {ch} from your {b} note.",
            f"From {b} you get {ch} back, since {what} at {shown} <cost|come to> {c}."]))


@family("lookup", 1)
def discount_on_price(rng):
    """A discount the user states, on a price that was read."""
    w, it, t = draw_world(rng, money_each)
    x, p = w.facts[it, t.name], rng.choice([5, 10, 12, 15, 20, 25, 30, 35, 40, 50])
    off, pay = dec(x * p / 100), dec(x * (100 - p) / 100)
    q, noun, shown = w.query(rng, it, t.name), t.noun, w.shown(it, t.name)
    o, y = w.show(t, off), w.show(t, pay)
    forms = [
        f"There's {p}% off {noun} for {it}. What do I pay now?",
        f"I have a {p}% discount. <What does that make|How much is> {noun} for {it}?",
        f"With {p}% off, what's {noun} for {it}?",
        f"<If|Say> I get {p}% off {noun} for {it}, how much do I save and what do I pay?",
        f"<The shop gives|They give> {p}% off this week. What's {noun} for {it} after that?",
        f"<Work out|Tell me> {noun} for {it} less {p}%.",
        f"My member card gives {p}% off. <Going by|Taking> {noun} for {it}, what's the new price?",
        f"How much is {p}% off {noun} for {it}, and what's left to pay?"]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer (off: round({vnum(x)} * {p}%, 2), pay: round({vnum(x)} * (1 - {p}%), 2))",
        expect=f"(off: {vnum(off)}, pay: {vnum(pay)})", fact=[shown],
        say=says(rng, [
            f"{cap(noun)} is {shown}, so {p}% off takes {o} off and you pay {y}.",
            f"You pay {y}: {p}% of {shown} is {o}.",
            f"<With|After> {p}% off, {shown} becomes {y}. You save {o}.",
            f"{p}% off {shown} saves {o}, which leaves {y} to pay.",
            f"That's {y} instead of {shown}, a saving of {o}.",
            f"It comes down to {y} from {shown}; the discount is {o}.",
            f"The discount is {o} on {shown}, so the price is now {y}.",
            f"Now {y}. {p}% off {noun} of {shown} is {o} less."]))


@family("lookup", 1)
def share_the_cost(rng):
    """n of something, the cost split evenly between k people."""
    w, it, t = draw_world(rng, money_each)
    x, n, k, each = w.facts[it, t.name], rng.randint(2, 10), rng.randint(2, 6), t.sums["each"]
    tot, per = x * n, dec(x * n / k)
    q, noun, shown, eaches = w.query(rng, it, t.name), t.noun, w.shown(it, t.name), ones(each)

    def reply(rng, k, named=True):
        tot, per = x * n, dec(x * n / k)
        T, P = w.show(t, tot), w.show(t, per)
        about = "about " if per != x * n / k else ""
        return says(rng, [
            f"{n} {eaches} at {shown} come to {T}, so each of the {k} of you pays {about}{P}.",
            f"<Each person|Everyone> pays {about}{P}: the total is {T} for {n} {eaches} at {shown} each.",
            f"The total is {T} at {shown} <each|per {each}>. Split {k} ways, that's {about}{P} each.",
            f"{about.capitalize()}{P} each. {n} {eaches} cost {T} at {shown} <each|per {each}>.",
            f"At {shown} per {each}, {n} cost {T}; {k} people share it at {about}{P} each.",
            f"{T} for {n} {eaches} at {shown}, which is {about}{P} for each of the {k} of you."])

    def more(rng, m, ask):
        return Problem(ask=ask, program=f"answer (total: {n} * {vnum(x)}, each: round({n} * {vnum(x)} / {m}, 2))",
                       expect=f"(total: {vnum(tot)}, each: {vnum(dec(tot / m))})", say=reply(rng, m, False),
                       follow=[follow_k(more, m)])

    def follow_k(build, k):
        def ask(rng):
            m = rng.choice([v for v in range(2, 9) if v != k])
            forms = [f"And if <there are|we're> {m} of us?", f"What if {m} people share it?", f"<And|What about> split {m} ways?",
                     f"Now <make it|say> {m} people.", f"And for {m} of us<?|, please?>", f"Same, but {m} people<.|?>",
                     f"<OK, and|Hm, and> if {m} share?", f"What does each pay if we're {m}?"]
            return build(rng, m, [spin(rng, s) for s in rng.sample(forms, 2)])
        return ask

    forms = [
        f"We need {n} {eaches} and <there are {k} of us|we're a group of {k}>. <Going by|With> {noun} for {it}, what does each person pay?",
        f"{k} of us are splitting {n} {eaches} at {noun} for {it}. How much each?",
        f"How much does each of {k} people pay for {n} {eaches}, <going by|at> {noun} for {it}?",
        f"<Split|Divide> the cost of {n} {eaches} {k} ways, <going by|at> {noun} for {it}.",
        f"What's the total for {n} {eaches} at {noun} for {it}, and each person's share if {k} of us pay?",
        f"<We're|There are> {k} friends sharing {n} {eaches}. What's everyone's part, going by {noun} for {it}?",
        f"If {k} people share the bill for {n} {eaches}, <what's each share|how much is that each>? Use {noun} for {it}."]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer (total: {n} * {vnum(x)}, each: round({n} * {vnum(x)} / {k}, 2))",
        expect=f"(total: {vnum(tot)}, each: {vnum(per)})", fact=[shown], say=reply(rng, k),
        follow=[follow_k(more, k)])


# ------------------------------------------------------------------------------------------------- spans from a day

def span_topic(t) -> bool:
    return t.sort == "span" and t.unit in ("day", "week", "month", "year") and "start" in t.sums and "end" in t.sums


def clauses(rng, w: World, it: str, t):
    """The topic's two clauses for this item: what happens on the first day, and what is over after the span."""
    return mid(w._fill(rng, t.sums["start"], it), it), mid(w._fill(rng, t.sums["end"], "it"), "it")


PERSON = {"I": "you", "I'm": "you're", "I've": "you've", "I'd": "you'd", "me": "you", "my": "your", "mine": "yours",
          "we": "you", "We": "You", "we're": "you're", "We're": "You're", "us": "you", "our": "your", "Our": "Your"}


def you(text: str) -> str:
    """A clause the user said, as the reply says it back: "I bought" is "you bought"."""
    return re.sub(r"\b(I'm|I've|I'd|We're|we're|I|me|my|mine|we|We|us|our|Our)\b", lambda m: PERSON[m.group(1)], text)


def mid(text: str, it: str) -> str:
    """A clause for the middle of a sentence: `spin` gave it a capital, which only "I" and a name keep."""
    if text.startswith(("I ", "I'")) or (text.startswith(it) and it[:1].isupper()):
        return text
    return text[:1].lower() + text[1:]


@family("lookup", 1.2)
def span_from_start(rng):
    """A span read from the documents, from a day the user names: the day it is over."""
    w, it, t = draw_world(rng, span_topic)
    n, unit = w.facts[it, t.name], t.unit
    d = a_date(rng)
    e = shift(d, n, unit)
    start, end = clauses(rng, w, it, t)
    q, shown = w.query(rng, it, t.name), w.shown(it, t.name)

    def reply(rng, d, e):
        D, E = say_date(d), say_date(e)
        return says(rng, [
            f"{cap(t.noun)} is {shown}, so {you(end)} on {E}.",
            f"{shown} from {D} <takes you to|is> {E}: that's when {you(end)}.",
            f"On {E}. <That's|It's> {shown} after {D}.",
            f"<It'll be|That's> {E}, since {t.noun} is {shown}.",
            f"{E}: {shown} on from {D}.",
            f"With {shown}, {you(end)} on {E}."])

    def other_day(rng):
        d2 = a_date(rng)
        e2 = shift(d2, n, unit)
        D2 = say_date(d2)
        forms = [f"And if it had been {D2}?", f"What if <it was|that was> {D2} instead?", f"And from {D2}?",
                 f"Same, but <starting|from> {D2}.", f"<OK, and|Now> {D2}?", f"And if the first day were {D2}?",
                 f"What about {D2}?", f"How about a start on {D2}?"]
        return Problem(ask=[spin(rng, s) for s in rng.sample(forms, 2)],
                       program=f"answer {vdate(d2)} + {vspan(n, unit)}", expect=vdate(e2), say=reply(rng, d2, e2))

    D = say_date(d)
    forms = [
        f"{cap(start)} on {D}. <What's|Tell me> the date {end}<?|.>",
        f"If {start} on {D}, <on what date|when> <does that end|is it over>? I mean the date {end}.",
        f"<What date|Which day> will it be when {end}, if {start} on {D}?",
        f"<Work out|I need> the date {end}. {cap(start)} on {D}.",
        f"{cap(start)} on {D}<,| —> so <when|on what day> <is that over|does that run out>? The day {end}, please.",
        f"I want to know the date {end}, given that {start} on {D}.",
        f"Going by {t.noun} for {it}: {start} on {D}, so what's the date {end}?",
        f"Counting from {D}, the day {start}, what's the date {end}?"]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer {vdate(d)} + {vspan(n, unit)}", expect=vdate(e), fact=[shown], say=reply(rng, d, e),
        follow=[other_day])


@family("lookup", 1)
def span_back_from_end(rng):
    """Counted back from the day the span is over: the day it began."""
    w, it, t = draw_world(rng, span_topic)
    n, unit = w.facts[it, t.name], t.unit
    e = a_date(rng, 2023, 2028)
    d = shift(e, n, unit, back=True)
    start, end = clauses(rng, w, it, t)
    q, shown, E, D = w.query(rng, it, t.name), w.shown(it, t.name), say_date(e), say_date(d)
    forms = [
        f"If {end} on {E}, what's the date {start}?",
        f"Say {end} on {E}. Counting back, what's the date {start}?",
        f"<Work back|Count back> from {E}, the day {end}: what's the date {start}?",
        f"I need the date {start}, if {end} on {E}.",
        f"<Going by|Using> {t.noun} for {it}: {end} on {E}. What's the date {start}?",
        f"{cap(end)} on {E}. <So|Then> what's the date {start}?",
        f"Tell me the date {start}. <I know|I'm told> {end} on {E}."]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer {vdate(e)} - {vspan(n, unit)}", expect=vdate(d), fact=[shown],
        say=says(rng, [
            f"{cap(t.noun)} is {shown}, so counting back from {E} gives {D}.",
            f"{D}: that's {shown} before {E}.",
            f"<It's|That's> {D}, {shown} back from {E}.",
            f"With {shown}, the date {you(start)} is {D}.",
            f"Counting {shown} back from {E} lands on {D}.",
            f"{shown} before {E} is {D}."]))


@family("lookup", 1)
def days_left(rng):
    """Days left until the span is over, from a day the user calls today."""
    w, it, t = draw_world(rng, span_topic)
    n, unit = w.facts[it, t.name], t.unit
    d = a_date(rng, 2023, 2026)
    e = shift(d, n, unit)
    today = d + datetime.timedelta(days=rng.randint(0, (e - d).days - 1))
    left = (e - today).days
    start, end = clauses(rng, w, it, t)
    q, shown, D, E, T = w.query(rng, it, t.name), w.shown(it, t.name), say_date(d), say_date(e), say_date(today)
    forms = [
        f"Today is {T}. {cap(start)} on {D}. How many days <until|before> {end}?",
        f"{cap(start)} on {D}, and it's {T} today. How many days are left <until|before> {end}?",
        f"How many days from today, {T}, until {end}? {cap(start)} on {D}.",
        f"<It's|Today's> {T}. {cap(start)} on {D}<,| —> how long <until|before> {end}, in days?",
        f"<Work out|Tell me> how many days <I have left|are left> before {end}. {cap(start)} on {D}, and today is {T}.",
        f"Counting from today ({T}), how many days until {end}, if {start} on {D}?",
        f"If {start} on {D}, how many days <remain|are left> <until|before> {end}? Today is {T}."]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"let ends = {vdate(d)} + {vspan(n, unit)}\nanswer (ends: ends, days_left: ends - {vdate(today)})",
        expect=f"(ends: {vdate(e)}, days_left: {left} days)", fact=[shown],
        say=says(rng, [
            f"{cap(t.noun)} is {shown}, so {you(end)} on {E}: {many(left, 'day')} from today.",
            f"{many(left, 'day')}. {cap(end)} on {E}, {shown} after {D}.",
            f"<That's|It's> {E}, which is {many(left, 'day')} away. {cap(t.noun)} is {shown}.",
            f"With {shown} from {D}, {you(end)} on {E}, so {many(left, 'day')} <are left|remain>.",
            f"You have {many(left, 'day')}: {shown} from {D} ends on {E}.",
            f"{E} is the date, {shown} after {D}; that leaves {many(left, 'day')}."]))


@family("lookup", 1)
def still_before_end(rng):
    """Is a day the user names still before the span is over? A yes or no, with the date."""
    w, it, t = draw_world(rng, span_topic)
    n, unit = w.facts[it, t.name], t.unit
    d = a_date(rng, 2022, 2026)
    e = shift(d, n, unit)
    span = (e - d).days
    x = e + datetime.timedelta(days=rng.choice([-1, 1]) * rng.randint(1, max(2, span // 2)))
    yes = x < e
    start, end = clauses(rng, w, it, t)
    q, shown, D, E, X = w.query(rng, it, t.name), w.shown(it, t.name), say_date(d), say_date(e), say_date(x)
    forms = [
        f"{cap(start)} on {D}. Is {X} still before the date {end}?",
        f"If {start} on {D}, is {X} still before the date {end}, or after it?",
        f"{cap(start)} on {D}. On {X}, is that still <inside|within> {t.noun}?",
        f"<Does {X} still fall|Is {X} still> before the day {end}, if {start} on {D}?",
        f"Quick check: {start} on {D}. Is {X} too late, or is it still before the date {end}?",
        f"I'm looking at {X}. {cap(start)} on {D}; <is that day|is it> still before the date {end}?",
        f"<Tell me|Check> whether {X} comes before the date {end}. {cap(start)} on {D}."]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"let ends = {vdate(d)} + {vspan(n, unit)}\nanswer (ends: ends, before: {vdate(x)} < ends)",
        expect=f"(ends: {vdate(e)}, before: {'true' if yes else 'false'})", fact=[shown],
        say=says(rng, [
            f"Yes. {cap(t.noun)} is {shown}, so {you(end)} on {E}, after {X}." if yes else
            f"No. {cap(t.noun)} is {shown}, so {you(end)} on {E}, before {X}.",
            f"<Yes|Yes, it is>: {end} on {E} ({shown} from {D}), and {X} comes first." if yes else
            f"<No|No, it isn't>: {end} on {E} ({shown} from {D}), and {X} is after that.",
            f"{X} is still before it. With {shown}, {you(end)} on {E}." if yes else
            f"{X} is too late. With {shown}, {you(end)} on {E}.",
            f"Yes, {shown} from {D} runs to {E}, so {X} is still before." if yes else
            f"No, {shown} from {D} runs to {E}, so {X} is past it.",
            f"{E} is the date {you(end)} ({shown}), so yes, {X} is before it." if yes else
            f"{E} is the date {you(end)} ({shown}), so no, {X} is after it."]))


# ------------------------------------------------------------------------------------------------- times of day

def clock_topic(t) -> bool:
    return t.sort == "span" and t.unit in ("minute", "hour") and "begin" in t.sums and "done" in t.sums


def at_minutes(m: int) -> tuple[int, int]:
    return divmod(m, 60)


def minutes_of(n, unit: str):
    """A span in whole minutes, or None."""
    m = n * (60 if unit == "hour" else 1)
    return int(m) if m == int(m) else None


def clock_world(rng):
    """A world, item and topic whose span fits within a day."""
    for _ in range(100):
        w, it, t = draw_world(rng, clock_topic)
        m = minutes_of(w.facts[it, t.name], t.unit)
        if m and m <= 14 * 60:
            return w, it, t
    raise ValueError("no span fits in a day")


def clock_problem(rng, w, it, t, forward: bool):
    """A span in minutes or hours from (or back from) a time of day."""
    n, unit = w.facts[it, t.name], t.unit
    total = minutes_of(n, unit)
    while True:
        a = rng.randrange(6 * 60, 22 * 60, 5)
        b = a + total if forward else a - total
        if 5 * 60 <= b < 23 * 60 + 30:
            break
    begin = mid(w._fill(rng, t.sums["begin"], it), it)
    done = mid(w._fill(rng, t.sums["done"], "it"), "it")
    return n, unit, a, b, begin, done


@family("lookup", 1.2)
def time_when_done(rng):
    """Minutes or hours read from the documents, from a time of day the user names: when it is over."""
    w, it, t = clock_world(rng)
    n, unit, a, b, begin, done = clock_problem(rng, w, it, t, True)
    q, shown = w.query(rng, it, t.name), w.shown(it, t.name)

    def reply(rng, a, b):
        A, B = say_time(*at_minutes(a)), say_time(*at_minutes(b))
        return says(rng, [
            f"{cap(t.noun)} is {shown}, so {you(done)} at {B}.",
            f"At {B}: {shown} after {A}.",
            f"{shown} from {A} <takes you to|brings you to|makes it> {B}.",
            f"<It'll be|That's> {B}, since {t.noun} is {shown}.",
            f"{B}. That's {A} plus {shown}.",
            f"With {shown}, {you(done)} at {B}."])

    def other_time(rng):
        a2 = a
        while a2 == a:
            a2 = rng.randrange(6 * 60, 22 * 60, 5)
            if not 5 * 60 <= a2 + minutes_of(n, unit) < 23 * 60 + 30:
                a2 = a
        b2 = a2 + minutes_of(n, unit)
        A2 = say_time(*at_minutes(a2))
        forms = [f"And if I start at {A2}?", f"What if it's {A2} instead?", f"And from {A2}?", f"<Same|The same>, but at {A2}.",
                 f"<OK, and|Now> {A2}?", f"How about {A2}?", f"And starting at {A2}?", f"Make that {A2}."]
        return Problem(ask=[spin(rng, s) for s in rng.sample(forms, 2)],
                       program=f"answer {vtime(*at_minutes(a2))} + {vspan(n, unit)}", expect=vtime(*at_minutes(b2)),
                       say=reply(rng, a2, b2))

    A = say_time(*at_minutes(a))
    forms = [
        f"{cap(begin)} at {A}. What time will it be when {done}?",
        f"If {begin} at {A}, what time is it when {done}?",
        f"<Tell me|Work out> the time {done}, if {begin} at {A}.",
        f"{cap(begin)} at {A}<,| —> so what's the time {done}?",
        f"What time is it when {done}? {cap(begin)} at {A}.",
        f"Going by {t.noun} for {it}: {begin} at {A}. What's the time {done}?",
        f"Starting at {A}, the time {begin}, what's the time {done}?",
        f"I need the time {done}. {cap(begin)} at {A}."]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer {vtime(*at_minutes(a))} + {vspan(n, unit)}", expect=vtime(*at_minutes(b)), fact=[shown],
        say=reply(rng, a, b), follow=[other_time])


@family("lookup", 1)
def time_to_begin(rng):
    """When to begin, to be done at a time the user names."""
    w, it, t = clock_world(rng)
    n, unit, b, a, begin, done = clock_problem(rng, w, it, t, False)
    q, shown, A, B = w.query(rng, it, t.name), w.shown(it, t.name), say_time(*at_minutes(a)), say_time(*at_minutes(b))
    forms = [
        f"<I'd like it if|I need it so that> {done} at {B}. What's the latest time {begin}?",
        f"<If|Say> {done} at {B}, what's the time {begin}?",
        f"<Work out|Tell me> the time {begin}, so that {done} at {B}.",
        f"{cap(done)} at {B}, I hope. So what's the latest time {begin}?",
        f"Going by {t.noun} for {it}, what's the time {begin} if {done} at {B}?",
        f"<The plan is that|Ideally> {done} at {B}<,| —> so when's the latest time {begin}?",
        f"<Counting|Working> back from {B}, the time {done}, what's the time {begin}?",
        f"I need the latest time {begin}. {cap(done)} at {B}."]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer {vtime(*at_minutes(b))} - {vspan(n, unit)}", expect=vtime(*at_minutes(a)), fact=[shown],
        say=says(rng, [
            f"{cap(t.noun)} is {shown}, so the latest time is {A}.",
            f"At {A}: {shown} before {B}.",
            f"{A}<, | — >{shown} back from {B}.",
            f"<By|No later than> {A}, since {t.noun} is {shown}.",
            f"{shown} before {B} is {A}.",
            f"With {shown}, start <by|at> {A}."]))


@family("lookup", 1)
def before_or_after(rng):
    """A time of day the user names against one that was read: before or after it, and by how many minutes."""
    w, it, t = draw_world(rng, lambda t: t.sort == "time")
    h, m = w.facts[it, t.name]
    o = h * 60 + m
    for _ in range(100):
        a = o + rng.choice([-1, 1]) * rng.randrange(5, 125, 5)
        if 0 <= a < 24 * 60:
            break
    early, gap = a < o, abs(a - o)
    q, shown, A = w.query(rng, it, t.name), w.shown(it, t.name), say_time(*at_minutes(a))
    forms = [
        f"I'll be at {it} at {A}. Is that before or after {t.noun}, and by how many minutes?",
        f"<If I get there|Say I arrive> at {A}, am I early or late for {t.noun} at {it}? By how much?",
        f"How many minutes is {A} from {t.noun} for {it}, and is it before or after?",
        f"I can make it to {it} by {A}. <Before or after|Early or late compared with> {t.noun}? How many minutes?",
        f"<Check|Tell me> whether {A} is before or after {t.noun} for {it}, and the gap in minutes.",
        f"My plan has me at {it} at {A}. How does that compare with {t.noun}, in minutes?",
        f"Compare {A} with {t.noun} for {it}: which comes first, and how many minutes apart are they?"]
    word = "before" if early else "after"
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer (before: {vtime(*at_minutes(a))} < {vtime(h, m)}, minutes: abs({vtime(h, m)} - {vtime(*at_minutes(a))}))",
        expect=f"(before: {'true' if early else 'false'}, minutes: {gap} min)", fact=[shown],
        say=says(rng, [
            f"{A} is {gap} minutes {word} {t.noun}, which is {shown}.",
            f"{cap(t.noun)} is {shown}, so {A} is {gap} minutes {word} it.",
            f"<You'd be|That's> {gap} minutes {'early' if early else 'late'}: {t.noun} is {shown}.",
            f"{word.capitalize()}, by {gap} minutes. {cap(t.noun)} for {it} is {shown}.",
            f"With {t.noun} at {shown}, {A} comes {gap} minutes {word}.",
            f"{gap} minutes {word}: {A} against {shown}."]))


# ------------------------------------------------------------------------------------------------- limits

def fits_topic(t) -> bool:
    return t.sort == "count" and "fits" in t.sums


def lots_topic(t) -> bool:
    return fits_topic(t) and "lots" in t.sums


def over(rng, c: int) -> int:
    """A group too large for one, and no exact fit."""
    g = rng.randint(c + 1, c * 6 - 1) if c > 1 else rng.randint(2, 9)
    return g + 1 if c > 1 and g % c == 0 else g


@family("lookup", 0.7)
def how_many_needed(rng):
    """How many batches, boxes or crossings a group needs, each with a limit that was read: rounded up."""
    w, it, t = draw_world(rng, lots_topic)
    c, who, lot = w.facts[it, t.name], t.sums["fits"], t.sums["lots"]
    q, shown, whos, lots = w.query(rng, it, t.name), w.shown(it, t.name), ones(who), ones(lot)
    g = over(rng, c)

    def reply(rng, g):
        k = many(-(-g // c), lot)
        return says(rng, [
            f"{g} {whos} need {k}, at {shown} <each|a {lot}>.",
            f"You need {k}: one {lot} is for {shown}.",
            f"{k}, rounding up. Each {lot} is for {shown}.",
            f"With {shown} to {an(lot)} {lot}, {g} {whos} <take|need> {k}.",
            f"<That's|It takes> {k}, since one {lot} is for {shown}.",
            f"One {lot} covers {shown}, so {g} {whos} means {k}."])

    def more(rng, g2, ask):
        return Problem(ask=ask, program=f"answer ceiling({g2} / {c})", expect=str(-(-g2 // c)), say=reply(rng, g2))

    def other(rng):
        g2 = g
        while g2 == g:
            g2 = over(rng, c)
        return more(rng, g2, again_n(rng, g2, whos))

    forms = [
        f"<We have|There are> {g} {whos}. How many {lots} of {it} <do we need|would it take>?",
        f"For {g} {whos}, how many {lots} of {it} are needed, rounding up?",
        f"How many {lots} of {it} <does it take|would I need> for {g} {whos}?",
        f"<Work out|Tell me> how many {lots} of {it} I need for {g} {whos}.",
        f"{g} {whos}: how many {lots} of {it} <is that|do we need>?",
        f"I have {g} {whos} to think of. How many {lots} of {it} will cover them all?",
        f"One {lot} of {it} isn't enough for {g} {whos}. How many are?"]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer ceiling({g} / {c})", expect=str(-(-g // c)), fact=[shown], say=reply(rng, g),
        follow=[other])


@family("lookup", 1)
def does_it_fit(rng):
    """Does a group fit a limit that was read, and how many places are left (or short)."""
    w, it, t = draw_world(rng, fits_topic)
    c, who = w.facts[it, t.name], t.sums["fits"]
    q, shown, whos = w.query(rng, it, t.name), w.shown(it, t.name), ones(who)
    g = rng.randint(max(1, c // 2), c - 1) if rng.random() < 0.6 and c > 2 else c + rng.randint(1, max(1, c // 3))
    ok, spare = g <= c, c - g
    forms = [
        f"<We have|There are> {g} {whos}. Is {it} big enough, going by {t.noun}?",
        f"Will {g} {whos} fit <at|with> {it}? How many places are left over?",
        f"Is {it} enough for {g} {whos}? <And how many spare|How many to spare|And by how much>?",
        f"<Check|Tell me> whether {g} {whos} fit with {it}, and what's left.",
        f"I have {g} {whos}. Going by {t.noun} for {it}, do they all fit?",
        f"{g} {whos} <are coming|need a place>. Does {it} take them all, and with how many to spare?",
        f"Can {it} take {g} {whos}? <Use|Go by> {t.noun}."]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer (fits: {g} <= {c}, spare: {c} - {g})",
        expect=f"(fits: {'true' if ok else 'false'}, spare: {spare})", fact=[short(t, shown)],
        say=says(rng, [
            f"Yes: {t.noun} is {short(t, shown)}, so {g} {whos} fit with {spare} to spare." if ok else
            f"No: {t.noun} is {short(t, shown)}, so {g} {whos} are {-spare} too many.",
            f"<Yes, they fit|They fit>. {cap(t.noun)} is {short(t, shown)}, leaving {spare}." if ok else
            f"<No, they don't fit|They don't fit>. {cap(t.noun)} is {short(t, shown)}, {-spare} short.",
            f"{cap(t.noun)} for {it} is {short(t, shown)}: room for all {g}, and {spare} left." if ok else
            f"{cap(t.noun)} for {it} is {short(t, shown)}: {-spare} of the {g} {whos} won't fit.",
            f"It's enough. With {shown}, you have {spare} to spare after {g}." if ok else
            f"It's not enough. With {shown}, you're {-spare} over.",
            f"Yes, with {spare} to spare ({shown})." if ok else f"No, {-spare} too many ({shown})."]))


# ------------------------------------------------------------------------------------------------- measures

def of_(t) -> str:
    """"the weight of the Kestrel 40", but "the price you paid for The Long Tower"."""
    return "of" if len(t.noun.split()) == 2 and t.noun.startswith("the ") else "for"


def measure_topic(t) -> bool:
    return t.sort == "measure" and t.unit in UNITS


# unit -> (Veri unit, words, exact) for what a measure can be turned into; an inexact one is rounded to 2 places
CONVERT = {
    "kg": [("g", "grams", True), ("lb", "pounds", False)],
    "g": [("kg", "kilograms", True), ("oz", "ounces", False)],
    "km": [("m", "metres", True), ("mi", "miles", False)],
    "m": [("cm", "centimetres", True), ("km", "kilometres", True), ("ft", "feet", False)],
    "cm": [("mm", "millimetres", True), ("m", "metres", True), ("inch", "inches", False)],
    "mm": [("cm", "centimetres", True)],
    "litres": [("mL", "millilitres", True)],
}
FACTOR = {("kg", "g"): 1000, ("g", "kg"): F(1, 1000), ("km", "m"): 1000, ("m", "cm"): 100, ("m", "km"): F(1, 1000),
          ("cm", "mm"): 10, ("cm", "m"): F(1, 100), ("mm", "cm"): F(1, 10), ("litres", "mL"): 1000,
          ("kg", "lb"): F(100000000, 45359237), ("g", "oz"): F(16 * 100000, 45359237), ("km", "mi"): F(1000000, 1609344),
          ("m", "ft"): F(10000, 3048), ("cm", "inch"): F(100, 254)}


@family("lookup", 1)
def measure_times_n(rng):
    """A weight, length or volume that was read, times a number the user gives."""
    w, it, t = draw_world(rng, stacks)
    x, n, u = w.facts[it, t.name], rng.randint(2, 12), t.unit
    q, shown = w.query(rng, it, t.name), w.shown(it, t.name)
    of = of_(t)

    def reply(rng, n):
        tot = f"{vnum(x * n)} {u}"
        return says(rng, [
            f"{cap(t.noun)} is {shown}, so {n} times that is {tot}.",
            f"{n} lots of {shown} <is|make> {tot}.",
            f"<That's|It comes to> {tot}: {shown}, {n} times over.",
            f"{tot}. <Each one is|One is> {shown}.",
            f"At {shown}, {n} times makes {tot}.",
            f"{shown} times {n} gives {tot}."])

    def more(rng, m, ask):
        return Problem(ask=ask, program=f"answer {m} * {vnum(x)} {u}", expect=f"{vnum(x * m)} {u}", say=reply(rng, m),
                       follow=[follow_n(more, m, 2, 15, "times")])

    forms = [
        f"What's {n} times {t.noun} {of} {it}?",
        f"<Work out|Tell me> {t.noun} {of} {it}, {n} times over.",
        f"I need {n} times {t.noun} {of} {it}. What does that come to?",
        f"Multiply {t.noun} {of} {it} by {n}<.|, please.>",
        f"If I count {t.noun} {of} {it} {n} times, what's the total?",
        f"How much is {t.noun} {of} {it} times {n}?",
        f"{cap(t.noun)} {of} {it}, {n} times: what do I get?",
        f"Going by {t.noun} {of} {it}, what are {n} of them together?"]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer {n} * {vnum(x)} {u}", expect=f"{vnum(x * n)} {u}", fact=[shown], say=reply(rng, n),
        follow=[follow_n(more, n, 2, 15, "times")])


def sensible(x, u: str, to: str) -> bool:
    """A conversion people ask for: no 134000 cm for a mountain, no 0.0055 km for a wall."""
    return {("m", "cm"): x < 20, ("m", "km"): x >= 100, ("cm", "mm"): x < 50, ("cm", "m"): x >= 50,
            ("kg", "g"): x < 20, ("km", "m"): x < 20, ("g", "kg"): x >= 100}.get((u, to), True)


@family("lookup", 1)
def convert_measure(rng):
    """A measure that was read, in another unit."""
    w, it, t = draw_world(rng, measure_topic)
    x, u = w.facts[it, t.name], t.unit
    to, words, exact = rng.choice([c for c in CONVERT[u] if sensible(x, u, c[0])])
    y = x * FACTOR[u, to] if exact else dec(x * FACTOR[u, to])
    q, shown = w.query(rng, it, t.name), w.shown(it, t.name)
    of = of_(t)
    res = f"{vnum(y)} {to}" if exact else f"{vnum(y)} {words}"
    forms = [
        f"What's {t.noun} {of} {it} in {words}?",
        f"How many {words} is {t.noun} {of} {it}?",
        f"<Give me|Tell me> {t.noun} {of} {it} in {words}<.|, please.>",
        f"I think in {words}. What's {t.noun} {of} {it} in those?",
        f"<Convert|Turn> {t.noun} {of} {it} into {words}.",
        f"{cap(t.noun)} {of} {it}: how much is that in {words}?",
        f"In {words}, what's {t.noun} {of} {it}?"]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer {vnum(x)} {u} in {to}" if exact else f"answer round({vnum(x)} {u} / 1 {to}, 2)",
        expect=f"{vnum(y)} {to}" if exact else vnum(y), fact=[shown],
        say=says(rng, [
            f"{cap(t.noun)} is {shown}, which is {'' if exact else 'about '}{res}.",
            f"{shown} is {'' if exact else 'about '}{res}.",
            f"<That's|It's> {'' if exact else 'about '}{res}: the documents give {shown}.",
            f"{'About ' if not exact else ''}{res}. {cap(t.noun)} {of} {it} is {shown}.",
            f"In {words}, {shown} comes to {'about ' if not exact else ''}{res}.",
            f"{shown}, or {'about ' if not exact else ''}{res}."]))


# ------------------------------------------------------------------------------------------------- several items

def looks(*qs: str) -> str:
    """One program with several lookups in a list."""
    return "answer [" + ", ".join(f"lookup({text_value(q)})" for q in qs) + "]"


def stacks(t) -> bool:
    """A measure that people add up or take several times: weights, amounts and distances, not heights and widths."""
    return t.sort == "measure" and t.unit in ("kg", "g", "km", "litres") and not re.search("mileage|ridden", t.noun)


def addable(t) -> bool:
    return t.sort == "money" or stacks(t)


def veri_value(t, x) -> str:
    """A value as the sum writes it: a measure with its unit, the rest as a plain number."""
    return f"{vnum(x)} {t.unit}" if t.sort == "measure" else vnum(x)


def several(rng, k: int, want):
    """A world, k different items and a topic every one of them has."""
    w, it, t = draw_world(rng, want, items=k)
    others = rng.sample([i for i in w.items if i != it], k - 1)
    return w, [it] + others, t


@family("lookup", 1)
def two_added(rng):
    """The same value for two items, added up."""
    w, (a, b), t = several(rng, 2, addable)
    x, y = w.facts[a, t.name], w.facts[b, t.name]
    qa, qb = f"{bare(a)} {t.name}", f"{bare(b)} {t.name}"
    sa, sb, tot = w.shown(a, t.name), w.shown(b, t.name), w.show(t, x + y)
    of = of_(t)
    forms = [
        f"What's {t.noun} {of} {a} and {b} together?",
        f"Add up {t.noun} {of} {a} and {of} {b}<.|, please.>",
        f"<Together|Combined>, what do {a} and {b} come to? I mean {t.noun}.",
        f"I need the total of {t.noun} {of} {a} plus {t.noun} {of} {b}.",
        f"{cap(t.noun)} {of} {a} plus {t.noun} {of} {b}: how much is that?",
        f"How much is {t.noun} {of} {a} and {b}, added together?",
        f"<What's|Give me> the sum of {t.noun} {of} {a} and {t.noun} {of} {b}."]
    return Problem(
        ask=asks(rng, w, forms), first=[looks(qa, qb)], docs={qa: w.search(rng, a, t.name), qb: w.search(rng, b, t.name)},
        program=f"answer {veri_value(t, x)} + {veri_value(t, y)}", expect=veri_value(t, x + y), fact=[sa, sb],
        say=says(rng, [
            f"{sa} for {a} and {sb} for {b} make {tot} together.",
            f"<Together|Combined> they come to {tot}: {sa} and {sb}.",
            f"{tot}. {cap(a)} has {sa}, {b} {sb}.",
            f"The total is {tot} ({sa} plus {sb}).",
            f"{sa} plus {sb} is {tot}.",
            f"<That's|It's> {tot} in all: {a} {sa}, {b} {sb}."]))


@family("lookup", 1)
def three_added(rng):
    """The same value for three items in one program, and their total."""
    w, (a, b, c), t = several(rng, 3, addable)
    xs = [w.facts[i, t.name] for i in (a, b, c)]
    qs = [f"{bare(i)} {t.name}" for i in (a, b, c)]
    ss = [w.shown(i, t.name) for i in (a, b, c)]
    tot = w.show(t, sum(xs))
    of = of_(t)
    forms = [
        f"What's {t.noun} {of} {a}, {b} and {c} <together|added up|in total>?",
        f"Add up {t.noun} {of} {a}, {b} and {c}<.|, please.>",
        f"I need the total of {t.noun} {of} {a}, {b} and {c}.",
        f"<For|With> {a}, {b} and {c}, how much is {t.noun} <in all|together>?",
        f"{cap(t.noun)} {of} {a}, {b} and {c}: what's the sum?",
        f"How much do {a}, {b} and {c} come to <together|in all>? I mean {t.noun}."]
    listing = f"{ss[0]}, {ss[1]} and {ss[2]}"
    return Problem(
        ask=asks(rng, w, forms), first=[looks(*qs)], docs={q: w.search(rng, i, t.name) for q, i in zip(qs, (a, b, c))},
        program="answer " + " + ".join(veri_value(t, x) for x in xs), expect=veri_value(t, sum(xs)), fact=ss,
        say=says(rng, [
            f"{listing} make {tot} together.",
            f"<Together|Combined> they come to {tot}: {listing}.",
            f"{tot}. That's {ss[0]} for {a}, {ss[1]} for {b} and {ss[2]} for {c}.",
            f"The total is {tot} ({ss[0]}, {ss[1]} and {ss[2]}).",
            f"{ss[0]} plus {ss[1]} plus {ss[2]} is {tot}.",
            f"<That's|It's> {tot} in all, from {listing}."]))


def ranked(t) -> bool:
    """A value one can rank three items by, with a noun that reads after "the highest"."""
    return (t.sort in ("money", "count", "span") or measure_topic(t)) and t.noun.startswith("the ")


@family("lookup", 1)
def highest_of_three(rng):
    """The highest or lowest of three values that were read: Veri picks it."""
    w, items, t = several(rng, 3, ranked)
    a, b, c = items
    xs = {i: w.facts[i, t.name] for i in items}
    hi = rng.random() < 0.5
    best = (max if hi else min)(items, key=lambda i: xs[i])
    qs = [f"{bare(i)} {t.name}" for i in items]
    word = ("longest" if hi else "shortest") if t.sort == "span" else ("highest" if hi else "lowest")
    plainn = t.noun[4:]
    sb = w.shown(best, t.name)
    forms = [
        f"Which of {a}, {b} and {c} has the {word} {plainn}?",
        f"<Of|Out of> {a}, {b} and {c}, which has the {word} {plainn}?",
        f"Compare {t.noun} <of|for> {a}, {b} and {c}. Which is {word}?",
        f"I'm choosing between {a}, {b} and {c}. Which one has the {word} {plainn}?",
        f"<Find|Tell me> the one with the {word} {plainn}: {a}, {b} or {c}.",
        f"Which comes {'top' if hi else 'bottom'} for {plainn}: {a}, {b} or {c}?",
        f"{cap(a)}, {b} or {c}: which has the {word} {plainn}?"]
    table = ", ".join(f"{text_value(bare(i))}: {veri_value(t, xs[i])}" for i in items)
    return Problem(
        ask=asks(rng, w, forms), first=[looks(*qs)], docs={q: w.search(rng, i, t.name) for q, i in zip(qs, items)},
        program=f"let v = {{{table}}}\nanswer find x in keys(v) {'highest' if hi else 'lowest'} get(v, x)",
        expect=f"x = {text_value(bare(best))}", fact=[sb],
        say=says(rng, [
            f"{cap(best)}, with {sb}.",
            f"{cap(best)} has the {word} {plainn}: {sb}.",
            f"<It's|That's> {best}, at {sb}.",
            f"The {word} is {best}, with {plainn} of {sb}.",
            f"{cap(best)}: {sb}, the {word} of the three.",
            f"Of the three, {best} has the {word}, {sb}."]))


@family("lookup", 1)
def percent_of_amount(rng):
    """A percentage that was read, taken of an amount of money the user gives."""
    w, it, t = draw_world(rng, lambda t: t.sort == "percent" and "of" in t.sums)
    p, what = w.facts[it, t.name], t.sums["of"]
    amt = rng.choice([rng.randrange(120, 1000, 10), rng.randrange(1000, 6000, 50), rng.randint(90, 2500)])
    r = dec(amt * F(p) / 100)
    q, shown, m, got = w.query(rng, it, t.name), w.shown(it, t.name), money(amt, w.sign), money(r, w.sign)

    def reply(rng, shown, m, got, named=True):
        return says(rng, [
            f"{shown} of {m} is {got}.",
            f"{cap(t.noun)} is {shown}, so that's {got}.",
            f"<It's|That's|It comes to> {got}: {shown} of {m}.",
            f"{got}. {cap(t.noun)} for {it} is {shown}." if named else f"{got}, at {shown}.",
            f"At {shown}, {m} gives {got}.",
            f"{got}, which is {shown} of {m}."])

    def other(rng):
        a2 = amt
        while a2 == amt:
            a2 = rng.randrange(100, 6000, 50)
        r2 = dec(a2 * F(p) / 100)
        m2 = money(a2, w.sign)
        return Problem(
            ask=[spin(rng, s) for s in (f"And <if it's|for|at> {m2}?", f"What if it were {m2}?", f"And with {m2} instead?",
                                        f"<Make it|Try> {m2}<.|, please.>", f"<Same question|The same> for {m2}<.|?>")],
            program=f"answer round({a2} * {vnum(p)}%, 2)", expect=vnum(r2), say=reply(rng, shown, m2, money(r2, w.sign), False))

    forms = [
        f"If {what} is {m}, how much is {t.noun} for {it}?",
        f"{cap(what)} is {m}. What does {t.noun} for {it} come to?",
        f"<Work out|Tell me> {t.noun} for {it} in money, if {what} is {m}.",
        f"How much money is {t.noun} for {it}, when {what} is {m}?",
        f"With {m} as {what}, what's {t.noun} for {it} in {'euros' if w.sign == '€' else 'pounds' if w.sign == '£' else 'dollars'}?",
        f"Say {what} is {m}. How much would {t.noun} for {it} be?",
        f"What would {t.noun} for {it} be worth if {what} is {m}?"]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer round({amt} * {vnum(p)}%, 2)", expect=vnum(r), fact=[shown],
        say=reply(rng, shown, m, got), follow=[other])


@family("lookup", 1)
def price_per_person(rng):
    """A price that was read, shared evenly by a number of people."""
    w, it, t = draw_world(rng, lambda t: t.sort == "money" and not re.search(r" per | of an? ", t.noun))
    x, k = w.facts[it, t.name], rng.randint(2, 8)
    per = dec(x / k)
    rough = "about " if per != x / k else ""
    q, shown, P = w.query(rng, it, t.name), w.shown(it, t.name), w.show(t, per)
    forms = [
        f"We're splitting {t.noun} for {it} {k} ways. How much each?",
        f"<There are|We're> {k} of us sharing {t.noun} for {it}. What's each share?",
        f"What's {t.noun} for {it} per person, if {k} of us pay?",
        f"<Split|Divide> {t.noun} for {it} between {k} people.",
        f"If {k} people share {t.noun} for {it}, what does each pay?",
        f"How much is each person's part of {t.noun} for {it}? We're {k}.",
        f"{cap(t.noun)} for {it}, shared by {k}: how much is that a head?"]
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer round({vnum(x)} / {k}, 2)", expect=vnum(per), fact=[shown],
        say=says(rng, [
            f"{cap(t.noun)} is {shown}, so each of the {k} pays {rough}{P}.",
            f"{rough.capitalize()}{P} each: {shown} split {k} ways.",
            f"<Each person pays|That's> {rough}{P}, from {shown}.",
            f"{shown} between {k} people is {rough}{P} each.",
            f"Split {k} ways, {shown} comes to {rough}{P} a person.",
            f"{rough.capitalize()}{P} a head. {cap(t.noun)} for {it} is {shown}."]))


# ------------------------------------------------------------------------------------------------- dates that were read

def whole_years(a: datetime.date, b: datetime.date) -> int:
    """Whole years from a to b (b later), as Veri's `years_between`: a 29 February comes round on 28 February in a
    common year."""
    day = min(a.day, calendar.monthrange(b.year, a.month)[1])
    return b.year - a.year - (b < datetime.date(b.year, a.month, day))


def years_program(a: datetime.date, b: datetime.date) -> str:
    """Whole years from a to b in Veri."""
    return f"answer years_between({vdate(a)}, {vdate(b)})"


@family("lookup", 1)
def how_long_ago(rng):
    """How long ago a date that was read is, from a day the user calls today: days, or whole years."""
    w, it, t = draw_world(rng, lambda t: t.sort == "date")
    d = w.facts[it, t.name]
    years = rng.random() < 0.5
    today = d + datetime.timedelta(days=rng.randint(800, 20000) if years else rng.randint(5, 700))
    if today.year > 9000:
        today = datetime.date(2026, 12, 1)
    years = years and whole_years(d, today) >= 2
    q, shown, T = w.query(rng, it, t.name), w.shown(it, t.name), say_date(today)
    span = "whole years" if years else "days"
    forms = [
        f"Today is {T}. How many {span} ago was {t.noun} for {it}?",
        f"How many {span} <have passed|is it> since {t.noun} for {it}? It's {T} today.",
        f"<It's|Today's> {T}. How long ago, in {span}, was {t.noun} for {it}?",
        f"<Work out|Tell me> how many {span} it's been since {t.noun} for {it}. Today is {T}.",
        f"Counting to today, {T}, how many {span} since {t.noun} for {it}?",
        f"From {t.noun} for {it} to today ({T}): how many {span}?"]
    if years:
        k = whole_years(d, today)
        prog, expect, res = years_program(d, today), str(k), many(k, "year")
    else:
        k = (today - d).days
        prog, expect, res = f"answer {vdate(today)} - {vdate(d)}", f"{k} days", many(k, "day")
    return Problem(
        ask=asks(rng, w, forms), first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=prog, expect=expect, fact=[shown],
        say=says(rng, [
            f"{cap(t.noun)} is {shown}, so that's {res} ago.",
            f"{res} ago: {shown}.",
            f"<It's been|That's> {res} since {shown}.",
            f"{shown} was {res} before {T}.",
            f"From {shown} to {T} is {res}.",
            f"{res}. {cap(t.noun)} for {it} is {shown}."]))


@family("lookup", 1)
def years_between(rng):
    """Two dates that were read, for two items: how many years (or days) lie between them."""
    w, (a, b), t = several(rng, 2, lambda t: t.sort == "date")
    da, db = w.facts[a, t.name], w.facts[b, t.name]
    (e, x), (l, y) = sorted([(a, da), (b, db)], key=lambda p: p[1])
    qa, qb = f"{bare(a)} {t.name}", f"{bare(b)} {t.name}"
    sa, sb = w.shown(a, t.name), w.shown(b, t.name)
    years = whole_years(x, y) >= 2
    span = "whole years" if years else "days"
    if years:
        k = whole_years(x, y)
        prog, expect, res = years_program(x, y), str(k), many(k, "year")
    else:
        k = (y - x).days
        prog, expect, res = f"answer {vdate(y)} - {vdate(x)}", f"{k} days", many(k, "day")
    forms = [
        f"How many {span} are there between {t.noun} for {a} and {t.noun} for {b}?",
        f"<Compare|Take> {t.noun} for {a} and for {b}. How many {span} apart are they?",
        f"How far apart, in {span}, are {t.noun} for {a} and {t.noun} for {b}?",
        f"<Work out|Tell me> the gap in {span} between {t.noun} for {a} and for {b}.",
        f"{cap(t.noun)} for {a}, and for {b}: how many {span} lie between them?",
        f"I'd like to know how many {span} separate {t.noun} for {a} from that for {b}."]
    return Problem(
        ask=asks(rng, w, forms), first=[looks(qa, qb)], docs={qa: w.search(rng, a, t.name), qb: w.search(rng, b, t.name)},
        program=prog, expect=expect, fact=[sa, sb],
        say=says(rng, [
            f"{res}: {sa} for {a}, {sb} for {b}.",
            f"{cap(a)} has {sa} and {b} {sb}, so {res} lie between them.",
            f"<They're|That's> {res} apart ({sa} and {sb}).",
            f"From {w.shown(e, t.name)} ({e}) to {w.shown(l, t.name)} ({l}) is {res}.",
            f"The gap is {res}: {sa} against {sb}.",
            f"{sa} for {a} and {sb} for {b}: {res} between them."]))


# ------------------------------------------------------------------------------------------------- two topics of one item

def pair_world(rng):
    """A world and item with two topics that make one sum: an amount and a number of people (a share each), or a
    distance and a time in hours (a speed). Gives (w, it, top, bottom, kind)."""
    for _ in range(300):
        if rng.random() < 0.5:
            w, it, b = draw_world(rng, lambda t: t.sort == "count" and t.unit == "person")
            tops = [t for t in w.topics if (t.sort == "money" and "each" not in t.sums) or measure_topic(t)]
            kind = "each"
        else:
            w, it, b = draw_world(rng, lambda t: t.sort == "span" and t.unit == "hour")
            tops = [t for t in w.topics if t.sort == "measure" and t.unit == "km"]
            kind = "speed"
        tops = [t for t in tops if (it, t.name) in w.facts]
        if tops and w.facts[it, b.name]:
            return w, it, rng.choice(tops), b, kind
    raise ValueError("no world has two such topics")


@family("lookup", 1.2)
def two_topics_one_sum(rng):
    """Two topics of one item in one program (`answer [lookup(a), lookup(b)]`), then one sum with both."""
    w, it, t, b, kind = pair_world(rng)
    x, n = w.facts[it, t.name], w.facts[it, b.name]
    qa, qb = w.query(rng, it, t.name), w.query(rng, it, b.name)
    if qa == qb:
        qb = f"{b.name} {bare(it)}"
    sa, sb = w.shown(it, t.name), w.shown(it, b.name)
    r = dec(F(x) / n, 2)
    if kind == "each":
        res = w.show(t, r) if t.sort == "money" else f"{vnum(r)} {t.unit}"
        forms = [
            f"How much is {t.noun} for {it} per person, going by {b.noun}?",
            f"<Divide|Share out> {t.noun} for {it} by {b.noun}. What's that a person?",
            f"Going by {b.noun} for {it}, what's each person's part of {t.noun}?",
            f"What does {t.noun} for {it} come to per head, using {b.noun}?",
            f"<Work out|Tell me> {t.noun} for {it} per person, taking {b.noun} into account.",
            f"If {t.noun} for {it} is shared by {b.noun}, how much is each share?"]
        say = [
            f"{cap(t.noun)} is {sa} and {b.noun} is {sb}, so that's {res} per person.",
            f"{res} a person: {sa} shared by {sb}.",
            f"<About |>{res} each. {cap(it)} has {sa} for {sb}.",
            f"{sa} for {sb} works out at {res} per person.",
            f"Each person's part is {res} ({sa} divided by {sb}).",
            f"With {sa} and {sb}, it's {res} a head."]
    else:
        res = f"{vnum(r)} km an hour"
        forms = [
            f"What's the average speed on {it}, going by {t.noun} and {b.noun}?",
            f"How fast is that, in km an hour: {t.noun} for {it} over {b.noun}?",
            f"<Work out|Tell me> the average speed for {it} from {t.noun} and {b.noun}.",
            f"Going by {t.noun} for {it} and {b.noun}, how many km is that an hour?",
            f"<Using|With> {t.noun} and {b.noun} for {it}, what speed is that?",
            f"How many km an hour does {it} work out at, from {t.noun} and {b.noun}?"]
        say = [
            f"{sa} in {sb} is {res}<, on average|>.",
            f"<About|Roughly> {res}: {sa} over {sb}.",
            f"{cap(t.noun)} is {sa} and {b.noun} is {sb}, so the average is {res}.",
            f"That works out at {res}, from {sa} in {sb}.",
            f"<An average of|On average> {res} ({sa}, {sb}).",
            f"{res}. {cap(it)} is {sa} and takes {sb}."]
    return Problem(
        ask=asks(rng, w, forms), first=[looks(qa, qb)],
        docs={qa: w.search(rng, it, t.name), qb: w.search(rng, it, b.name)},
        program=f"answer round({vnum(x)} / {vnum(n)}, 2)", expect=vnum(r), fact=[sa, sb], say=says(rng, say))


# ------------------------------------------------------------------------------------------------- the user gives the value

def their_docs(rng, w: World) -> str:
    d = spin(rng, f"<{w.docs}>")
    return d[:1].lower() + d[1:]


def told(rng, w: World, it: str, t, v: str) -> str:
    """"The manual says the warranty on the Kestrel 40 is 24 months": what the user read for themselves."""
    d = their_docs(rng, w)
    return spin(rng, rng.choice([
        f"I found this in {d}: {t.noun} for {it} is {v}.", f"According to {d}, {t.noun} for {it} is {v}.",
        f"I <checked|looked in> {d}: {t.noun} for {it} is {v}.", f"{cap(t.noun)} for {it} is {v}, <it says in|going by> {d}.",
        f"I read in {d} that {t.noun} for {it} is {v}."]))


@family("lookup", 0.7)
def told_span_end(rng):
    """The user gives the span and the day it starts: nothing to look up."""
    w, it, t = draw_world(rng, span_topic)
    n, unit = w.facts[it, t.name], t.unit
    d = a_date(rng)
    e = shift(d, n, unit)
    start, end = clauses(rng, w, it, t)
    shown, D, E = w.shown(it, t.name), say_date(d), say_date(e)
    fact = told(rng, w, it, t, shown)
    ask = [spin(rng, s) for s in rng.sample([
        f"{fact} {cap(start)} on {D}. <What's|Tell me> the date {end}<?|.>",
        f"{fact} If {start} on {D}, what's the date {end}?",
        f"{cap(start)} on {D}. {fact} So what's the date {end}?",
        f"What's the date {end}? {fact} {cap(start)} on {D}.",
        f"{fact} <Work out|I need> the date {end}: {start} on {D}."], 2)]
    return Problem(
        ask=ask, program=f"answer {vdate(d)} + {vspan(n, unit)}", expect=vdate(e),
        say=says(rng, [
            f"{shown} from {D} is {E}, so {you(end)} on {E}.",
            f"On {E}: {shown} after {D}.",
            f"<That's|It's> {E}.",
            f"{cap(you(end))} on {E}.",
            f"{E}, {shown} on from {D}.",
            f"Counting {shown} from {D} gives {E}."]))


@family("lookup", 0.7)
def told_price_budget(rng):
    """The user gives the price and a budget: how many, and what is left."""
    w, it, t = draw_world(rng, money_each)
    x, each = w.facts[it, t.name], t.sums["each"]
    k = rng.randint(2, 12)
    budget = int(x * k + x * rng.randint(1, 9) / 10) // 5 * 5
    budget = budget if budget >= x * k else int(x * k) + 5
    k = int(budget // x)
    left = budget - k * x
    shown, b, lf = w.shown(it, t.name), money(budget, w.sign), w.show(t, left)
    fact = told(rng, w, it, t, shown)
    eaches = ones(each)
    ask = [spin(rng, s) for s in rng.sample([
        f"{fact} I have {b}. How many {eaches} can I <get|afford>?",
        f"{fact} How many {eaches} does {b} cover, and what's left?",
        f"I've got {b} to spend. {fact} How many {eaches} is that?",
        f"How many {eaches} can I pay for with {b}? {fact}",
        f"{fact} <Work out|Tell me> how many {eaches} {b} buys, and the change."], 2)]
    return Problem(
        ask=ask, program=f"answer ({ident_of(each)}: {budget} div {vnum(x)}, left: {budget} - ({budget} div {vnum(x)}) * {vnum(x)})",
        expect=f"({ident_of(each)}: {k}, left: {vnum(left)})",
        say=says(rng, [
            f"{b} <buys|covers> {many(k, each)} at {shown}, with {lf} left.",
            f"You can <get|afford> {many(k, each)}, and {lf} is left over.",
            f"{many(k, each)}, with {lf} to spare.",
            f"<That's|It's> {many(k, each)}; {lf} remains.",
            f"At {shown} each, {many(k, each)}, leaving {lf}.",
            f"The most is {many(k, each)}, and you keep {lf}.",
            f"{b} is enough for {many(k, each)}. What's left is {lf}.",
            f"<Going by|With> {shown} per {each}, {b} gets you {many(k, each)} and {lf} back.",
            f"If you buy {many(k, each)}, {lf} of {b} remains."], 6))


@family("lookup", 0.7)
def told_time_done(rng):
    """The user gives the minutes or hours and the time they begin: nothing to look up."""
    w, it, t = clock_world(rng)
    n, unit, a, b, begin, done = clock_problem(rng, w, it, t, True)
    shown, A, B = w.shown(it, t.name), say_time(*at_minutes(a)), say_time(*at_minutes(b))
    fact = told(rng, w, it, t, shown)
    ask = [spin(rng, s) for s in rng.sample([
        f"{fact} {cap(begin)} at {A}. What time will it be when {done}?",
        f"{fact} If {begin} at {A}, what time is it when {done}?",
        f"{cap(begin)} at {A}. {fact} <So|Then> what's the time {done}?",
        f"What time is it when {done}? {fact} {cap(begin)} at {A}.",
        f"{fact} <Tell me|Work out> the time {done}: {begin} at {A}."], 2)]
    return Problem(
        ask=ask, program=f"answer {vtime(*at_minutes(a))} + {vspan(n, unit)}", expect=vtime(*at_minutes(b)),
        say=says(rng, [
            f"{shown} after {A} is {B}.",
            f"At {B}.",
            f"{cap(you(done))} at {B}.",
            f"<It'll be|That's> {B}: {A} plus {shown}.",
            f"{B}, {shown} after {A}.",
            f"Counting {shown} from {A} gives {B}."]))


@family("lookup", 0.7)
def told_fits(rng):
    """The user gives a limit and a group: how many are needed, rounded up."""
    w, it, t = draw_world(rng, lots_topic)
    c, who, lot = w.facts[it, t.name], t.sums["fits"], t.sums["lots"]
    shown, whos, lots = w.shown(it, t.name), ones(who), ones(lot)
    g = over(rng, c)
    k = many(-(-g // c), lot)
    fact = told(rng, w, it, t, short(t, shown))
    ask = [spin(rng, s) for s in rng.sample([
        f"{fact} <We have|There are> {g} {whos}. How many {lots} <do we need|would it take>?",
        f"{fact} For {g} {whos}, how many {lots} are needed, rounding up?",
        f"I have {g} {whos} to think of. {fact} How many {lots} do I need?",
        f"How many {lots} of {it} for {g} {whos}? {fact}",
        f"{fact} <Work out|Tell me> how many {lots} I need for {g} {whos}."], 2)]
    return Problem(
        ask=ask, program=f"answer ceiling({g} / {c})", expect=str(-(-g // c)),
        say=says(rng, [
            f"{k}: one {lot} is for {shown}, so {g} {whos} need that many.",
            f"You need {k}, rounding up.",
            f"<That's|It takes> {k}.",
            f"{g} {whos} at {shown} {an(lot)} {lot} means {k}.",
            f"{k}. One {lot} only takes {shown}.",
            f"With {shown} to {an(lot)} {lot}, {k} cover {g} {whos}.",
            f"For {g} {whos} you need {k}.",
            f"<Rounding up|Whole ones only>, it's {k}."], 6))

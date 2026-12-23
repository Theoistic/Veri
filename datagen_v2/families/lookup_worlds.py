"""Worlds: small invented sets of documents for the lookup families (`lookup*.py`). No family is registered here.

A world is what one user's documents say: a few items of one sort (four pumps, three rooms, five dogs) and, for each,
the same topics (the warranty, the weight, the price). Everything is drawn afresh, so no fact can be known beforehand:
the answer is in the passage or nowhere. The passages are fixed once the world is drawn, as they are in a real index,
and `World.search` gives what the runtime's search would: up to three passages, mostly with the right one first, with
passages about the other items and the other topics around it.

    @world
    def pumps(rng):
        return World(
            docs="<the|our> pump manual|the manual", title="Pump manual",
            items=[f"the {n}" for n in models(rng, 4)],
            topics=[
                Topic("warranty", "span", "month", lambda r: r.choice([12, 24, 36, 60]), noun="the warranty",
                      tells="{It} comes with a warranty of {v}.|The warranty on {it} is {v} from the date of purchase.",
                      asks="How long is the warranty on {it}?|What warranty does {it} come with?",
                      again="And the warranty?|How long is the warranty?",
                      says="{It} has a warranty of {v}.|The warranty is {v}."),
            ],
            asides=["Keep this manual for later use."])

In `tells`, `asks`, `again` and `says`, "|" separates whole alternatives and "<a|b>" alternatives inside one, as in
`core.spin`. {it} is the item ("the Kestrel 40"), {It} the same with a capital, {its} "the Kestrel 40's", {v} the value
as the passage writes it. A question must be answerable by the value alone and must not hold it.

Items are singular ("the walnut bread", never "the oat biscuits"), so that "{It} weighs" and "it weighs" are right.
"""

from __future__ import annotations

import datetime
import functools
import random
import re
from dataclasses import dataclass, field
from fractions import Fraction as F
from typing import Callable

from core import MAX_PASSAGE_CHARS, NAMES, money, plural, say_date, say_time, spin, vnum

WORLDS: list[Callable[[random.Random], "World"]] = []


def world(fn):
    """Register a world: a function of rng that gives a `World`."""
    WORLDS.append(fn)
    return fn


# what a value is, and so what can be worked out with it
SORTS = {
    "span": "a length of time: unit is minute, hour, day, week, month or year",
    "money": "an amount; the world's `sign` goes before it",
    "measure": "an amount with a unit Veri knows, as it is written: kg, g, km, m, cm, litres, kW",
    "count": "a number of things; unit is the thing for one: seat, page",
    "percent": "a percentage",
    "date": "a datetime.date",
    "time": "a time of day, as (hour, minute)",
    "name": "a person, a place or a thing with a name",
    "text": "a few words that stand in the passage as they are: 'on the top shelf', 'a 13 mm socket'",
    "yes": "True or False; `tells` and `says` are then a pair, for yes and for no",
}


@dataclass
class Topic:
    """One thing the documents say about every item.

    name    the words a query uses for it: "warranty", "opening time", "weight"
    draw    the value, drawn for each item; two items never get the same one (except for "yes")
    noun    what it is, to fit "I couldn't find .. for the Kestrel 40": "the warranty", "the price of entry"
    tells   the sentence of the document. After an item's first sentence {it} may be written "it"
    asks    the question, naming the item
    again   the same question straight after another one about the same item: "And how much does it weigh?"
    says    the reply
    sums    what can be worked out with the value, for the families that go on to a sum; leave out what makes no sense:
            start, end  a span that runs from a day: what happens on that day, and what is over after it, as clauses
                        with no date in them: "I bought {it}", "the warranty <ends|runs out>"
            begin, done the same for minutes or hours that run from a time of day: "I put {it} in the oven", "it is done"
            each        money for one of something that can be had several times: "ticket", "night", "bag" (singular)
            fits        a count that is a limit: who or what fills it, singular: "guest", "egg"
            lots        beside `fits`, when one can have the item several times: what one of it is: "batch", "crossing"
            of          a percentage of an amount of money: what the amount is: "the base pay", "our order"
    """
    name: str
    sort: str
    unit: str
    draw: Callable[[random.Random], object]
    noun: str
    tells: str | tuple[str, str]
    asks: str
    again: str
    says: str | tuple[str, str]
    sums: dict[str, str] = field(default_factory=dict)


@dataclass
class World:
    """docs: how the user speaks of the documents ("the staff handbook"); title: the heading their passages carry;
    items: the names as they stand in a sentence, "the" included; pronoun: how a document calls an item after its
    first sentence ("" for always by name: people, and names in the plural); asides: sentences about the whole, with no
    number in them that could answer a question."""
    docs: str
    title: str
    items: list[str]
    topics: list[Topic]
    asides: list[str]
    sign: str = "$"
    pronoun: str = "it"
    facts: dict = field(default_factory=dict)      # (item, topic name) -> value
    sections: list = field(default_factory=list)   # (item, the topics it tells, the passage)

    # ------------------------------------------------------------------------------------------- drawing it

    def settle(self, rng: random.Random, missing: tuple[str, str] | None = None) -> "World":
        """Draws the values and writes the passages; `missing` is an (item, topic name) no passage tells."""
        for t in self.topics:
            seen = []
            for it in self.items:
                for _ in range(200):
                    v = t.draw(rng)
                    if t.sort == "yes" or self.show(t, v) not in seen:
                        break
                else:
                    raise ValueError(f"{self.title}: {t.name} has too few values for {len(self.items)} items")
                if isinstance(v, float):
                    raise TypeError(f"{self.title}: {t.name} draws a float; a value is a whole number or a Fraction")
                seen.append(self.show(t, v))
                self.facts[it, t.name] = v
        for it in self.items:
            told = [t for t in self.topics if (it, t.name) != missing]
            rng.shuffle(told)
            while told:
                n = min(len(told), rng.choice([1, 2, 2, 3, 3]))
                part, told = told[:n], told[n:]
                text = self._write(rng, it, part)
                while len(text) > MAX_PASSAGE_CHARS and len(part) > 1:
                    told.append(part.pop())
                    text = self._write(rng, it, part)
                self.sections.append((it, [t.name for t in part], text))
        if missing:
            del self.facts[missing]
        return self

    def _write(self, rng, it: str, topics: list[Topic]) -> str:
        parts = []
        for k, t in enumerate(topics):
            v = self.facts[it, t.name]
            text = t.tells if t.sort != "yes" else t.tells[0 if v else 1]
            called = self.pronoun if self.pronoun and k and rng.random() < 0.65 else it
            parts.append(self._fill(rng, text, called, t, v))
        if self.asides and rng.random() < 0.35:
            parts.insert(rng.randrange(len(parts) + 1), spin(rng, rng.choice(self.asides)))
        return f"{self.title} ({cap(bare(it))}): " + " ".join(parts)

    def _fill(self, rng, text: str, it: str, t: Topic | None = None, v=None) -> str:
        its = {"it": "its", "they": "their"}.get(it) or it + ("'" if it.endswith("s") else "'s")
        whole = _split(text)
        if it in ("it", "they"):  # "Its price is", not "The price of it is"
            whole = [x for x in whole if not re.search(r"(?i)\b(of|for|on|at|to|in|by|with|from|about) \{it\}|\{it\}:", x)] or whole
        one = rng.choice(whole)
        one = one.replace("{it}", it).replace("{It}", cap(it)).replace("{its}", its).replace("{Its}", cap(its))
        # the value goes in last: it may hold a mark that `spin` reads
        out = spin(rng, one).replace("{v}", self.show(t, v) if t is not None else "")
        return cap(out) if one.startswith("{v}") else out

    # ------------------------------------------------------------------------------------------- reading it

    def topic(self, name: str) -> Topic:
        return next(t for t in self.topics if t.name == name)

    def show(self, t: Topic, v) -> str:
        """A value as the passages write it, and the reply after them."""
        if t.sort == "span":
            return plural(v, t.unit)
        if t.sort == "count" and not t.unit:
            return vnum(v)
        if t.sort == "money":
            return money(v, self.sign)
        if t.sort == "measure":
            return f"{vnum(v)} {t.unit}"
        if t.sort == "count":
            return plural(v, t.unit)
        if t.sort == "percent":
            return f"{vnum(v)}%"
        if t.sort == "date":
            return say_date(v)
        if t.sort == "time":
            return say_time(*v)
        return str(v)

    def shown(self, it: str, name: str) -> str:
        return self.show(self.topic(name), self.facts[it, name])

    def ask(self, rng, it: str, name: str) -> str:
        return self._fill(rng, self.topic(name).asks, it)

    def ask_again(self, rng, name: str) -> str:
        return self._fill(rng, self.topic(name).again, "it")

    def say(self, rng, it: str, name: str) -> str:
        t, v = self.topic(name), self.facts[it, name]
        return self._fill(rng, t.says if t.sort != "yes" else t.says[0 if v else 1], it, t, v)

    def says(self, rng, it: str, name: str, n: int = 2) -> list[str]:
        return list(dict.fromkeys(self.say(rng, it, name) for _ in range(n)))

    def query(self, rng, it: str, name: str) -> str:
        """What a program looks up: the item's name and the topic, in a few words."""
        return rng.choice([f"{bare(it)} {name}"] * 5 + [f"{name} {bare(it)}", f"{name} of {it}"])

    def search(self, rng, it: str, name: str) -> list[str]:
        """What the search gives for an item and a topic, the best one first: the passage that tells it, when one
        does, in the first place mostly, and passages close to it."""
        right = [s for i, ts, s in self.sections if i == it and name in ts]
        near = [(3 if name in ts else 2 if i == it else 1, s) for i, ts, s in self.sections if s not in right]
        rng.shuffle(near)
        near.sort(key=lambda x: -x[0] * rng.uniform(0.6, 1.4))
        n = rng.choice([3, 3, 3, 3, 3, 3, 2, 1])
        out = [s for _, s in near[:n - len(right)]]
        for s in right:
            out.insert(min(len(out), rng.choice([0, 0, 0, 0, 0, 0, 0, 1, 1, 2])), s)
        return out


def _split(text: str) -> list[str]:
    """The whole alternatives of a text: "a|b <c|d>" is "a" and "b <c|d>"."""
    out, depth = [""], 0
    for c in text:
        depth += (c == "<") - (c == ">")
        if c == "|" and depth == 0:
            out.append("")
        else:
            out[-1] += c
    return [s.strip() for s in out]


@functools.lru_cache(maxsize=1)
def _openers() -> frozenset:
    """The words the sentences of the worlds open with, beside names and values: those that go small in the middle
    of a sentence."""
    rng, words = random.Random(0), set()
    for fn in WORLDS:
        for t in fn(rng).topics:
            both = [x for pair in (t.tells, t.says) for x in (pair if isinstance(pair, tuple) else (pair,))]
            for text in (t.asks, t.again, t.noun, *both):
                for one in _split(text):
                    words.update(re.findall(r"^([A-Z][a-z']*)", spin(rng, one) if not one.startswith("{") else ""))
    return frozenset(words | set("The It Its It's A An There They Their That That's This You You'll You're Your What's Here Here's "
                                 "Is Are Do Does Can Yes No Please Find Compare Tell Give My Our".split()) - set(NAMES) - {"I", "I'm", "I'll"})


def soft(s: str, w: World | None = None) -> str:
    """A sentence for the middle of another: the first letter small, unless it opens with a name, a value or "I".
    With its world the names are known; without, only words that open sentences elsewhere go small."""
    first = re.match(r"[A-Za-z']+", s)
    if w is not None and first:
        proper = [i for i in w.items if i[:1].isupper()] + [x for (i, n), v in w.facts.items() if (x := w.show(w.topic(n), v))[:1].isupper()]
        names = {re.match(r"[A-Za-z']*", x).group(0) for x in proper} | set(NAMES) | {"I", "I'm", "I'll", "I've", "I'd"}
        return s if first.group(0) in names or first.group(0).removesuffix("'s") in names else s[:1].lower() + s[1:]
    return s[:1].lower() + s[1:] if first and first.group(0) in _openers() else s


def short(t: Topic, shown: str) -> str:
    """A value after its noun: "the number of devices is 4", not "is 4 devices"; "the weight is 4 kg"."""
    return shown.split(" ")[0] if t.sort == "count" and t.noun.startswith("the number") else shown


def cap(s: str) -> str:
    return s[:1].upper() + s[1:]


def bare(it: str) -> str:
    """An item without its article, as a heading or a query has it."""
    return it[4:] if it.startswith("the ") else it


def draw_world(rng, want: Callable[[Topic], bool] = lambda t: True, missing: bool = False, items: int = 2):
    """(world, item, topic) with a topic that `want` takes, in a world of at least `items` items, values and passages
    drawn. With `missing` no passage tells that topic of that item."""
    for fn in rng.sample(WORLDS, len(WORLDS)) * 3:  # every world gets its turn: some topics stand in one world only
        w = fn(rng)
        topics = [t for t in w.topics if want(t)]
        if topics and len(w.items) >= items:
            it, t = rng.choice(w.items), rng.choice(topics)
            return w.settle(rng, (it, t.name) if missing else None), it, t
    raise ValueError("no world has such a topic")


# ------------------------------------------------------------------------------------------------- names and values

_HEADS = ("Kestrel Heron Falcon Otter Lynx Badger Puffin Marlin Osprey Bison Viper Comet Orbit Delta Nova Atlas Titan "
          "Summit Ridge Harbor Aspen Cedar Maple Juniper Onyx Cobalt Ember Breeze Tempo Pulse Vector Argon Zephyr "
          "Polar Arrow Condor Raven Sable Ibex Mistral Solis Quanta Rivet Anvil Tundra Fjord Meridian").split()
_FIRST = ("Al Bel Cor Dor El Fen Gar Hol Ing Jor Kel Lor Mar Nor Or Pen Quil Ros Sel Tor Ul Ver Wen Yar Zel Bran Cal "
          "Dun Esk Far Gren Hart Kirk Lan Mor").split()
_LAST = ("by dale ford ham holm wick stad mere ton bury field gate haven moor port ridge shaw stead well worth").split()
_SURNAMES = ("Abara Bergman Castell Dietrich Eklund Ferro Gallagher Haddad Ivarsson Jansen Kovacs Lindqvist Moreau "
             "Nakata Okafor Petrov Quill Rossi Sorensen Tanaka Ueda Varga Whitlock Yilmaz Zeller Brandt Cho Duarte "
             "Engel Fontaine Grieg Holm Iyer Joshi Klein Larsen Mendes Novak Osei Pereira Rahman Silva Toft").split()


def models(rng, n: int) -> list[str]:
    """Names of products: "Kestrel 40", "Orbit X7", "Cedar 310"."""
    out = []
    for head in rng.sample(_HEADS, n):
        out.append(f"{head} {rng.choice([str(rng.randrange(10, 100, 5)), str(rng.randrange(100, 1000, 10)), rng.choice('XSRT') + str(rng.randint(1, 9)), rng.choice(['Mini', 'Pro', 'Plus', 'Max'])])}")
    return out


def places(rng, n: int) -> list[str]:
    """Names of villages and towns that do not exist: "Fenwick", "Torhaven"."""
    out: list[str] = []
    while len(out) < n:
        p = rng.choice(_FIRST) + rng.choice(_LAST)
        if p not in out:
            out.append(p)
    return out


def full_names(rng, n: int) -> list[str]:
    """First name and surname."""
    return [f"{a} {b}" for a, b in zip(rng.sample(NAMES, n), rng.sample(_SURNAMES, n))]


def someone(rng) -> str:
    return full_names(rng, 1)[0]


def a_day(lo: int = 2015, hi: int = 2026):
    """A draw for a date topic: a day up to the 28th, in the years lo to hi."""
    return lambda r: datetime.date(r.randint(lo, hi), r.randint(1, 12), r.randint(1, 28))


def a_time(lo: int, hi: int, step: int = 15):
    """A draw for a time topic: from lo o'clock to before hi o'clock."""
    return lambda r: divmod(r.randrange(lo * 60, hi * 60, step), 60)


def one_of(*values):
    return lambda r: r.choice(values)


def between(lo: int, hi: int, step: int = 1):
    return lambda r: r.randrange(lo, hi + 1, step)


def cents(lo: int, hi: int, step: int = 10):
    """A draw for an amount of money in steps of so many cents, from lo to hi whole units."""
    return lambda r: F(r.randrange(lo * 100, hi * 100 + 1, step), 100)


def tenths(lo: int, hi: int):
    """A draw for a measure with one decimal."""
    return lambda r: F(r.randint(lo * 10, hi * 10), 10)


# ------------------------------------------------------------------------------------------------- worlds

@world
def machines(rng):
    sort = rng.choice(["pump", "drill", "mower", "heater", "compressor", "sewing machine", "dehumidifier", "generator"])
    return World(
        docs=f"<the|our|my> {sort} manual|the manual|the <product|{sort}> documentation", title=f"{cap(sort)} manual",
        items=[f"the {n}" for n in models(rng, rng.randint(3, 4))],
        topics=[
            Topic("warranty", "span", "month", one_of(6, 12, 18, 24, 30, 36, 48, 60), "the warranty",
                  tells="{It} comes with a warranty of {v}.|The warranty on {it} is {v} from the date of purchase.|"
                        "{It} is covered for {v} after purchase.",
                  asks="How long is the warranty on {it}?|What warranty does {it} come with?|"
                       "How many months of warranty does {it} have?|For how long is {it} under warranty?",
                  again="And <how long is|what about> the warranty?|How long is it under warranty?",
                  says="{It} has a warranty of {v}.|The warranty on {it} is {v}.|It's covered for {v}.",
                  sums={"start": "I bought {it}", "end": "the warranty <ends|runs out>"}),
            Topic("weight", "measure", "kg", tenths(4, 60), "the weight",
                  tells="{It} weighs {v}.|{Its} weight is {v} <without accessories|when empty>.",
                  asks="How much does {it} weigh?|What does {it} weigh?|How heavy is {it}?|What's the weight of {it}?",
                  again="And how <heavy is it|much does it weigh>?|What does it weigh?",
                  says="{It} weighs {v}.|It weighs {v}."),
            Topic("price", "money", "", cents(60, 900, 500), "the price",
                  tells="{It} costs {v}.|{Its} list price is {v}.|{It} is sold for {v}.",
                  asks="What does {it} cost?|How much is {it}?|What's the price of {it}?",
                  again="And the price?|What does it cost?|How much is it?",
                  says="{It} costs {v}.|The price is {v}.", sums={"each": "machine"}),
            Topic("service interval", "span", "hour", between(50, 900, 50), "the service interval",
                  tells="{It} needs a service every {v} of use.|Service {it} after every {v} of running.",
                  asks="How often does {it} need a service?|After how many hours should {it} be serviced?|"
                       "What's the service interval for {it}?",
                  again="And how often does it need a service?|How many hours between services?",
                  says="{It} needs a service every {v}.|Every {v} of use."),
            Topic("noise level", "count", "decibel", between(48, 96), "the noise level",
                  tells="{It} runs at {v}.|At full power {it} reaches {v}.",
                  asks="How loud is {it}?|What's the noise level of {it}?|How much noise does {it} make?",
                  again="And how loud is it?|How noisy is it?",
                  says="{It} runs at {v}.|It reaches {v}."),
            Topic("filter", "text", "", one_of("a paper filter", "a washable foam filter", "a steel mesh filter",
                                              "a carbon filter", "a two-stage filter"), "the kind of filter",
                  tells="{It} uses {v}.|Fit {it} with {v} only.",
                  asks="What filter does {it} use?|Which kind of filter goes in {it}?|What sort of filter does {it} need?",
                  again="And what filter does it take?|Which filter does it need?",
                  says="{It} uses {v}.|It takes {v}."),
        ],
        asides=["Keep this manual for later use.", "Read the safety notes before <first use|you start>.",
                "Spare parts are sold by the dealer.", "Unplug the machine before cleaning it."],
        sign=rng.choice(["$", "$", "€", "£"]))


@world
def venues(rng):
    sort = rng.choice(["hall", "museum", "pool", "library", "gallery", "climbing gym", "theatre"])
    return World(
        docs="the <visitor|venue|town> guide|our guide|the <visitor|venue> information", title="Visitor guide",
        items=[f"the {p} {cap(sort) if ' ' not in sort else sort}" for p in places(rng, rng.randint(3, 5))],
        topics=[
            Topic("opening time", "time", "", a_time(7, 12, 15), "the opening time",
                  tells="{It} opens at {v} on weekdays.|The doors of {it} open at {v}.|{Its} opening time is {v}.",
                  asks="When does {it} open?|What time does {it} open?|What's the opening time of {it}?",
                  again="And when does it open?|What time does it open?",
                  says="{It} opens at {v}.|It opens at {v}."),
            Topic("entry price", "money", "", cents(2, 28, 50), "the entry price",
                  tells="Entry to {it} costs {v}.|A ticket for {it} is {v}.|{It} charges {v} for entry.",
                  asks="How much is entry to {it}?|What does a ticket for {it} cost?|What's the entry price at {it}?",
                  again="And how much is entry?|What does a ticket cost?",
                  says="Entry to {it} costs {v}.|A ticket is {v}.", sums={"each": "ticket"}),
            Topic("capacity", "count", "person", between(40, 900, 10), "the capacity",
                  tells="{It} holds up to {v}.|The capacity of {it} is {v}.|{Its} capacity is {v}.",
                  asks="How many people fit in {it}?|What's the capacity of {it}?|How many people can {it} hold?",
                  again="And how many people does it hold?|What's its capacity?",
                  says="{It} holds {v}.|Up to {v} fit in."),
            Topic("year it opened", "date", "", a_day(1961, 2024), "the opening date",
                  tells="{It} first opened on {v}.|{It} was opened to the public on {v}.",
                  asks="When was {it} first opened?|On what date did {it} open to the public?|When did {it} first open?",
                  again="And when was it first opened?|On what date did it first open?",
                  says="{It} first opened on {v}.|It was opened on {v}."),
            Topic("manager", "name", "", someone, "the manager",
                  tells="{It} is run by {v}.|The manager of {it} is {v}.",
                  asks="Who runs {it}?|Who is the manager of {it}?|Who's in charge of {it}?",
                  again="And who runs it?|Who's in charge there?",
                  says="{v} runs {it}.|{It} is run by {v}."),
            Topic("parking", "yes", "", one_of(True, False), "parking",
                  tells=("{It} has its own car park.|Visitors can park <behind|beside> {it}.",
                         "There is no parking at {it}.|{It} has no car park; please come by bus."),
                  asks="Is there parking at {it}?|Can I park at {it}?|Does {it} have a car park?",
                  again="And can I park there?|Is there parking?",
                  says=("Yes, {it} has parking.|Yes, you can park there.", "No, there's no parking at {it}.|No, {it} has no car park.")),
        ],
        asides=["Please leave large bags at the entrance.", "Group visits can be booked by phone.",
                "Dogs are welcome outside.", "The guide is updated every spring."],
        sign=rng.choice(["$", "€", "£"]))


@world
def staff_rules(rng):
    return World(
        docs="<the|our> <staff|employee|company> handbook|the HR <policy|rules>|our policy", title="Staff handbook",
        items=rng.sample(["parental leave", "study leave", "sick leave", "adoption leave", "moving leave", "volunteer leave",
                          "bereavement leave", "sabbatical leave"], rng.randint(3, 5)),
        topics=[
            Topic("length", "span", "day", between(2, 60), "the number of days",
                  tells="{It} lasts up to {v}.|Staff can take up to {v} of {it}.|The limit for {it} is {v} a year.",
                  asks="How many days of {it} can I take?|How long can I take {it} for?|What's the limit for {it}?",
                  again="And how many days is it?|How long can I take it for?",
                  says="You can take up to {v} of {it}.|The limit is {v}.", sums={"start": "my {it} starts", "end": "it is over"}),
            Topic("notice", "span", "week", between(1, 16), "the notice needed",
                  tells="Ask for {it} at least {v} ahead.|{It} needs {v} of notice.",
                  asks="How much notice do I have to give for {it}?|How far ahead must I ask for {it}?|"
                       "How many weeks of notice does {it} need?",
                  again="And how much notice do I give?|How far ahead do I have to ask?",
                  says="{It} needs {v} of notice.|Ask at least {v} ahead."),
            Topic("share of pay", "percent", "", between(20, 100, 5), "the share of pay",
                  tells="During {it} staff receive {v} of their pay.|{It} is paid at {v} of the normal wage.",
                  asks="What share of my pay do I get during {it}?|How much of my pay do I get on {it}?|"
                       "At what percentage is {it} paid?",
                  again="And how much of my pay do I get?|At what percentage is it paid?",
                  says="{It} is paid at {v}.|You get {v} of your pay.", sums={"of": "my normal pay for that time"}),
            Topic("approval", "name", "", one_of("the team lead", "the HR office", "the department head", "the director",
                                                "the payroll office", "the shift manager"), "the person who approves",
                  tells="{It} is approved by {v}.|Requests for {it} go to {v}.",
                  asks="Who approves {it}?|Who do I ask about {it}?|Who signs off {it}?",
                  again="And who approves it?|Who signs it off?",
                  says="{It} is approved by {v}.|That goes to {v}."),
            Topic("doctor's note", "yes", "", one_of(True, False), "the rule on a doctor's note",
                  tells=("A doctor's note is needed for {it}.|{It} requires a doctor's note.",
                         "No doctor's note is needed for {it}.|{It} does not require a doctor's note."),
                  asks="Do I need a doctor's note for {it}?|Does {it} require a doctor's note?|Is a doctor's note needed for {it}?",
                  again="And do I need a doctor's note?|Does it need a doctor's note?",
                  says=("Yes, {it} needs a doctor's note.|Yes, you need one.", "No, {it} doesn't need a doctor's note.|No, you don't need one.")),
        ],
        asides=["The handbook applies to all <staff|employees>.", "Questions go to the HR office.",
                "Part-time staff have the same rights."])


@world
def recipes(rng):
    return World(
        docs="my <recipe notes|recipes|cookbook>|<grandma's|our family> recipes|the recipe <file|folder>", title="Recipes",
        items=[f"the {n}" for n in rng.sample(["lentil soup", "walnut bread", "fish pie", "plum cake", "potato gratin", "rye crispbread",
                                               "lemon tart", "bean stew", "apple crumble", "onion pie", "honey cake", "oat loaf"],
                                              rng.randint(3, 5))],
        topics=[
            Topic("baking time", "span", "minute", between(15, 150, 5), "the cooking time",
                  tells="{It} <takes|needs> {v} in the oven.|Cook {it} for {v}.",
                  asks="How long does {it} cook for?|How many minutes does {it} need?|What's the cooking time for {it}?",
                  again="And how long does it cook?|How many minutes does it need?",
                  says="{It} cooks for {v}.|It needs {v}.", sums={"begin": "I put {it} in the oven", "done": "it is done"}),
            Topic("flour", "measure", "g", between(120, 900, 10), "the amount of flour",
                  tells="{It} uses {v} of flour.|Weigh out {v} of flour for {it}.",
                  asks="How much flour goes in {it}?|How many grams of flour does {it} need?|How much flour do I need for {it}?",
                  again="And how much flour?|How many grams of flour does it take?",
                  says="{It} uses {v} of flour.|You need {v} of flour."),
            Topic("servings", "count", "person", between(2, 14), "the number of servings",
                  tells="{It} <serves|is enough for> {v}.|The amounts for {it} are for {v}.",
                  asks="How many people does {it} serve?|How many people is {it} for?|How many does {it} feed?",
                  again="And how many people does it serve?|How many is it for?",
                  says="{It} serves {v}.|It's enough for {v}.", sums={"fits": "guest", "lots": "batch"}),
            Topic("oven temperature", "count", "degree", between(140, 240, 5), "the oven temperature",
                  tells="Set the oven to {v} for {it}.|{It} goes in at {v}.",
                  asks="What temperature do I set the oven to for {it}?|How hot should the oven be for {it}?|"
                       "What's the oven temperature for {it}?",
                  again="And how hot should the oven be?|What temperature?",
                  says="Set the oven to {v}.|{It} goes in at {v}."),
            Topic("secret ingredient", "text", "", one_of("a spoon of mustard", "a pinch of cardamom", "smoked salt", "a dash of cider",
                                                         "grated orange peel", "a bay leaf", "brown butter"), "the secret ingredient",
                  tells="The secret of {it} is {v}.|What makes {it} special is {v}.",
                  asks="What's the secret ingredient in {it}?|What makes {it} special?|What's the secret of {it}?",
                  again="And what's the secret ingredient?|What makes it special?",
                  says="The secret of {it} is {v}.|It's {v}."),
        ],
        asides=["Taste before you serve.", "All of these freeze well.", "Use a heavy pan if you have one."])

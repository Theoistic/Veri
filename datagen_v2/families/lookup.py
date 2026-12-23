"""Lookup: the answer stands in the user's own documents. The program searches them (`answer lookup("X200 warranty")`),
and the reply says what the passages say, says that they do not say it, or goes on to a sum with what they gave.

The documents are worlds (`lookup_worlds.py`), drawn afresh for every conversation. One way is taught for each thing:
    - a fact to read out: one program, `answer lookup("item topic")`, and the reply from the right passage;
    - a fact to calculate with: that program, and then a second one with the number that was read;
    - two facts: one program with both lookups in a list, `answer [lookup("a"), lookup("b")]`;
    - a sum on a fact already printed in the conversation: no new lookup;
    - the user gives the fact: no lookup at all.
"""

from __future__ import annotations

import datetime
import re

from core import LOOKUP_ERRORS, Problem, family, listed, people, pick, plural, say_date, spin, text_value, vnum
from lookup_worlds import World, bare, cap, draw_world, soft

# ------------------------------------------------------------------------------------------------- helpers


def cued(rng, w: World, q: str, chance: float = 0.6) -> str:
    """A question, mostly with a word about where the answer is to be found."""
    if rng.random() > chance:
        return q
    docs = spin(rng, f"<{w.docs}>")
    docs = docs[:1].lower() + docs[1:]
    return spin(rng, rng.choice([
        f"<Check|Look in|Have a look in> {docs}<:|, please:|.> {{q}}", f"{{q}} <It's|It should be|That's> in {docs}.",
        f"{{q}} <Check|Look in> {docs}<, please|>.", f"<Going by|According to|In> {docs}, {{l}}",
        f"<Can|Could> you look <this up|it up> in {docs}? {{q}}",
        f"I need something from {docs}. {{q}}", f"<I can't find this in {docs}|A question about {docs}>: {{l}}",
    ])).replace("{q}", q).replace("{l}", soft(q, w))


def look(q: str) -> str:
    return f"answer lookup({text_value(q)})"


def read_out(rng, w: World, it: str, name: str, ask: list[str], follow=True) -> Problem:
    """The problem of reading one fact out, with the follow-ups that fit it."""
    q = w.query(rng, it, name)
    found = w.search(rng, it, name)
    t = w.topic(name)
    return Problem(
        ask=ask, program=look(q), docs={q: found}, expect=listed(found), say=w.says(rng, it, name, 3),
        fact=[] if t.sort == "yes" else [w.shown(it, name)],
        follow=[f for f in (other_topic(w, it, name), other_item(w, it, name)) if f] if follow else [])


def other_topic(w: World, it: str, name: str):
    """"And how much does it weigh?": the query must name the item the user no longer names."""
    names = [t.name for t in w.topics if t.name != name and (it, t.name) in w.facts]
    if not names:
        return None

    def ask(rng):
        new = pick(rng, names)
        return read_out(rng, w, it, new, [w.ask_again(rng, new) for _ in range(2)], follow=False)
    return ask


def other_item(w: World, it: str, name: str):
    """"And the Heron 12?": the query must name the topic the user no longer names."""
    items = [i for i in w.items if i != it and (i, name) in w.facts]
    if not items:
        return None

    def ask(rng):
        new = pick(rng, items)
        return read_out(rng, w, new, name, [spin(rng, f"<And|And for|What about|How about|And what about> {new}?"),
                                            spin(rng, f"<Same question for|The same for> {new}<, please|>.")], follow=False)
    return ask


# ------------------------------------------------------------------------------------------------- reading a fact

@family("lookup", 9)
def read_a_fact(rng):
    w, it, t = draw_world(rng)
    return read_out(rng, w, it, t.name, [cued(rng, w, w.ask(rng, it, t.name)) for _ in range(2)])


@family("lookup", 3.5)
def not_in_the_documents(rng):
    """The search finds passages close by, and none answers: the reply says so and names no value of its own."""
    w, it, t = draw_world(rng, lambda t: t.sort != "yes", missing=True)
    q = w.query(rng, it, t.name)
    found = w.search(rng, it, t.name)
    docs = "your documents"
    say = [spin(rng, s) for s in (
        f"<I looked, but|I checked, and> {docs} don't <say|give> {t.noun} for {it}.",
        f"I couldn't find {t.noun} for {it} in {docs}.",
        f"{cap(docs)} <mention|talk about> {it}, but not {t.noun}." if any(bare(it).lower() in p.lower() for p in found)
        else f"Nothing in {docs} gives {t.noun} for {it}.",
        f"That isn't in {docs}: I found nothing on {t.noun} for {it}.")]
    return Problem(ask=[cued(rng, w, w.ask(rng, it, t.name)) for _ in range(2)], program=look(q), docs={q: found},
                   expect=listed(found), say=say,
                   follow=[f for f in (other_topic(w, it, t.name), other_item(w, it, t.name)) if f])


# ------------------------------------------------------------------------------------------------- nothing to search

@family("lookup", 1.5)
def no_documents(rng):
    """The runtime has nothing to search, and says why."""
    w, it, t = draw_world(rng)
    q = w.query(rng, it, t.name)
    why = rng.choices(LOOKUP_ERRORS, [75, 18, 7])[0]
    say = {
        LOOKUP_ERRORS[0]: ["<I don't have any documents to look in|There are no documents here for me to search|"
                           "I have no documents to search> yet. <Add them|Add the file> and I'll <look it up|check>.",
                           f"I can't check: no documents are loaded. <Once you add them, I can|Add them and I'll> look up {t.noun}."],
        LOOKUP_ERRORS[1]: ["<Sorry, the|The> search <didn't work|failed> just now, so I <can't tell you|don't know>. <Try|Ask me> again in a moment.",
                           "I couldn't search your documents just now. Could you ask me again?"],
        LOOKUP_ERRORS[2]: ["This conversation has <got|become> too long for me to read what I found. <Start a new one|Open a new chat> and ask me again.",
                           "I found something, but there's no room left here to read it. Ask me in a new conversation."],
    }[why]
    return Problem(ask=[cued(rng, w, w.ask(rng, it, t.name), 0.8) for _ in range(2)], program=look(q), docs=why,
                   expect="error: " + why, say=[spin(rng, s) for s in say])


# ------------------------------------------------------------------------------------------------- a sum with what was read

def add_months(d: datetime.date, n: int) -> datetime.date:
    """The same day so many months on (the day is at most the 28th)."""
    y, m = divmod(d.year * 12 + d.month - 1 + n, 12)
    return datetime.date(y, m + 1, d.day)


@family("lookup", 0.6)
def warranty_ends(rng):
    """The documents give a length of time, the user gives the day it starts."""
    w, it, t = draw_world(rng, lambda t: t.name == "warranty" and t.unit == "month")
    n = w.facts[it, t.name]
    d = datetime.date(rng.randint(2021, 2026), rng.randint(1, 12), rng.randint(1, 28))
    end = add_months(d, n)
    q = w.query(rng, it, t.name)
    ask = [cued(rng, w, spin(rng, s), 0.5) for s in (
        f"I bought {it} on {say_date(d)}. <When does the warranty <end|run out>|Until when is it under warranty|How long am I covered>?",
        f"<When|On what date> does the warranty on {it} <end|run out> if I bought it on {say_date(d)}?",
        f"{cap(it)} was bought on {say_date(d)}. <Until what date|How long> is it covered by the warranty?")]
    return Problem(
        ask=ask, first=[look(q)], docs={q: w.search(rng, it, t.name)},
        program=f"answer date({d.year}, {d.month}, {d.day}) + {n} months", expect=f"date({end.year}, {end.month}, {end.day})",
        say=[spin(rng, s) for s in (
            f"The warranty <lasts|is> {n} months, so it <ends|runs out> on {say_date(end)}.",
            f"<You're|It's> covered until {say_date(end)}: the warranty is {n} months.")],
        fact=[f"{n} months"], follow=[f for f in (other_topic(w, it, t.name),) if f])


@family("lookup", 1.5)
def which_is_more(rng):
    """Two lookups in one program, and the difference in a second."""
    w, a, t = draw_world(rng, lambda t: t.sort in ("money", "measure", "count", "span"), items=2)
    b = pick(rng, [i for i in w.items if i != a])
    x, y = w.facts[a, t.name], w.facts[b, t.name]
    qa, qb = f"{bare(a)} {t.name}", f"{bare(b)} {t.name}"
    hi, lo = (a, b) if x > y else (b, a)
    more = "higher" if t.sort != "span" else "greater" if re.search(r"\bage\b", t.noun) else "longer"
    gap = w.show(t, abs(x - y))
    unit = f" {t.unit}" if t.sort in ("measure",) else ""
    big, small = vnum(max(x, y)), vnum(min(x, y))
    program = f"answer {big}{unit} - {small}{unit}"
    expect = f"{vnum(abs(x - y))}{unit}"
    return Problem(
        ask=[cued(rng, w, spin(rng, s), 0.5) for s in (
            f"<Compare|Can you compare> {t.noun} for {a} and {b}<: which is {more}, and by how much|. Which one is {more}, and by how much>?",
            f"Is {t.noun} {more} for {a} or for {b}, and <by how much|what's the difference>?",
            f"{cap(a)} or {b}: <for which is {t.noun} {more}|which one has {t.noun} that's {more}>, and by how much?",
            f"How far apart are {a} and {b} on {t.noun}, and which is {more}?")],
        first=[f"answer [lookup({text_value(qa)}), lookup({text_value(qb)})]"],
        docs={qa: w.search(rng, a, t.name), qb: w.search(rng, b, t.name)}, program=program, expect=expect,
        say=[spin(rng, s).replace("{x}", w.shown(hi, t.name)).replace("{y}", w.shown(lo, t.name)).replace("{d}", gap) for s in (
            f"{cap(hi)}<, with|:> {{x}} against {{y}} for {lo}. <That's a difference of {{d}}|The difference is {{d}}>.",
            f"{cap(t.noun)} is {more} for {hi}, {{x}} to {{y}}. <That's {{d}} more|The gap is {{d}}>.",
            f"<It's|That's> {hi}: {{x}}, and {lo} has {{y}}. <They are {{d}} apart|That makes {{d}} between them>.",
            f"{cap(lo)} has {{y}} and {hi} {{x}}, so {hi} is ahead by {{d}}.",
            f"The difference is {{d}}: {{x}} for {hi}, {{y}} for {lo}.")],
        fact=[w.shown(a, t.name), w.shown(b, t.name)])


@family("lookup", 0.8)
def fact_is_given(rng):
    """The user says what the documents say: there is nothing to look up."""
    w, it, t = draw_world(rng, lambda t: "each" in t.sums)
    x, n = w.facts[it, t.name], rng.randint(2, 12)
    who, lot = people(rng, 1)[0], plural(n, t.sums["each"])
    total = w.show(t, x * n)
    docs = spin(rng, f"<{w.docs}>")
    docs = docs[:1].lower() + docs[1:]
    return Problem(
        ask=[spin(rng, s).replace("{x}", w.shown(it, t.name)) for s in (
            f"<In|According to> {docs}, {t.noun} for {it} is {{x}}. <What do {lot} cost|How much is that for {lot}|What's the total for {lot}>?",
            f"{who} found {t.noun} for {it} in {docs}: {{x}}. <What would {lot} come to|How much for {lot}>?",
            f"<How much|What> would {lot} cost if {t.noun} for {it} is {{x}}, <going by|as I read in> {docs}?")],
        program=f"answer {n} * {vnum(x)}", expect=vnum(x * n),
        say=[spin(rng, s).replace("{v}", total).replace("{x}", w.shown(it, t.name)) for s in (
            f"<That's|It comes to|You'd pay> {{v}} for {lot}.", f"{lot} <come to|cost|add up to> {{v}}.", f"{{v}} <in total|altogether|for all {n}>.",
            f"At {{x}} each, {lot} cost {{v}}.", "The total <is|comes to> {v}.")])

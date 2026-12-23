"""Lookup, reading well: the passages hold the answer, and the reply reads them closely, with no sum or almost none.

Two topics of one item or one topic of several items in one program (`answer [lookup("a"), lookup("b")]`); a value the
user states, right or wrong; a reverse question (which item has this value); one fact found and the other not; the
value found only for another item; nothing found; a second search with other words; two versions of a document that
disagree; where a fact stands; a reply the user doubts; a fact told in passing; a list read out; a short summary; and
replies in a form the user asks for (`obey`).

Where a program would add nothing after the lookup, the program is the lookup itself and `expect` is what it prints.
Passages built here (lists, versions, long passages) look like the worlds' ("Title (Section): sentences.").
"""

from __future__ import annotations

import json
from fractions import Fraction as F

from core import MONTHS, NAMES, Problem, and_list, family, ident, listed, obeys, pick, spin, text_value
from lookup import cued, look, other_item, other_topic
from lookup_worlds import _SURNAMES, World, _split, bare, cap, draw_world, places, short, soft

# ------------------------------------------------------------------------------------------------- helpers


def looks(*qs: str) -> str:
    """One program with several lookups in a list."""
    return "answer [" + ", ".join(f"lookup({text_value(q)})" for q in qs) + "]"


def lists(*found) -> str:
    """What `looks` prints."""
    return "[" + ", ".join(listed(f) for f in found) + "]"


def plain(t) -> str:
    """A topic's noun without its article: "warranty", "price of entry"."""
    return t.noun[4:] if t.noun.startswith("the ") else t.noun


def tell(rng, w: World, it: str, name: str, called: str | None = None, named: bool = False) -> str:
    """The reply sentence for a fact, from the topic's `says`; `called` is how the item is called ("it"); `named`
    takes only the wordings that name the item."""
    t, v = w.topic(name), w.facts[it, name]
    text = t.says if t.sort != "yes" else t.says[0 if v else 1]
    alts = _split(text)
    if named:
        alts = [a for a in alts if "{it}" in a.lower()] or [f"{cap(t.noun)} <of|for> {{it}} is {{v}}."]
    return w._fill(rng, rng.choice(alts), called or it, t, v)


def pron(w: World, it: str) -> str:
    return w.pronoun or it


def nounlike(t) -> bool:
    """A noun that fits "What are the weight and the price for ..": it opens with "the"."""
    return t.noun.startswith("the ")


def unand(q: str) -> str:
    """A follow-up question without its "And": "And how heavy is it?" is "how heavy is it?"."""
    return q[4:] if q.startswith("And ") else q


def number_sorts(t) -> bool:
    return t.sort not in ("yes", "text")


def told(t) -> bool:
    return t.sort != "yes"


LEADS = ["", "", "", "", "Quick one: ", "Quick question. ", "I need to check something. ", "Hi! ", "For my notes: ",
         "Before I forget, ", "Help me out here. ", "One thing: ", "Hey, ", "So, ", "OK, "]


def lead(rng, q: str) -> str:
    """A question with a few words before it, now and then."""
    first = pick(rng, LEADS)
    if first.endswith(", ") and q:
        if soft(q) == q:  # opens with a name: no comma before it
            return pick(rng, ["Quick one: ", "One thing: ", "For my notes: ", ""]) + q
        q = soft(q)
    return first + q


def asked(rng, w: World, q: str, chance: float = 0.5) -> str:
    """A question with a word about the documents (`cued`) or a few words before it, or as it is."""
    return cued(rng, w, q, 1.0) if rng.random() < chance else lead(rng, q)


# ------------------------------------------------------------------------------------------------- two facts at once

@family("lookup", 1.4)
def two_topics_one_item(rng):
    """Two topics of one item asked at once: one program with two lookups."""
    w, it, t1 = draw_world(rng, told)
    others = [t for t in w.topics if t.name != t1.name and told(t)]
    if not others:
        return two_topics_one_item(rng)
    t2 = pick(rng, others)
    q1, q2 = w.query(rng, it, t1.name), w.query(rng, it, t2.name)
    f1, f2 = w.search(rng, it, t1.name), w.search(rng, it, t2.name)
    a1 = w.ask(rng, it, t1.name)
    forms = [f"{a1} {w.ask_again(rng, t2.name)}",
             f"{a1} <Also,|And then,|Oh, and> {soft(unand(w.ask_again(rng, t2.name)))}",
             f"{w.ask(rng, it, t2.name)} {w.ask_again(rng, t1.name)}",
             f"<Two things|Two questions> about {it}. {w.ask(rng, it, t1.name)} {w.ask_again(rng, t2.name)}"]
    if nounlike(t1) and nounlike(t2):
        forms += ["<What are {X}?|Can you tell me {X}?|Tell me {X}.|I need {X}.>".replace("{X}", f"{t1.noun} and {t2.noun} for {it}"),
                  f"<For|About> {it}, <what are {t1.noun} and {t2.noun}?|I'd like to know {t1.noun} and {t2.noun}.>",
                  f"<Please look up|Look up|Find> {t1.noun} and {t2.noun} for {it}<.|, please.>",
                  f"I need {t1.noun} for {it}<, and|. And> {t2.noun} too<.|, please.>"]
    ask = [asked(rng, w, spin(rng, pick(rng, forms))) for _ in range(3)]
    p = pron(w, it)
    say = [spin(rng, s) for s in (
        f"{tell(rng, w, it, t1.name, named=True)} {tell(rng, w, it, t2.name, p, named=True)}",
        f"{tell(rng, w, it, t1.name, named=True)} <Also,|And> {soft(tell(rng, w, it, t2.name, p, named=True))}",
        f"{tell(rng, w, it, t2.name, named=True)} {tell(rng, w, it, t1.name, p, named=True)}",
        f"<Here's what I found|Both are there|I found both>: {soft(tell(rng, w, it, t1.name, named=True))} "
        f"{tell(rng, w, it, t2.name, p, named=True)}")]
    return Problem(ask=ask, program=looks(q1, q2), docs={q1: f1, q2: f2}, expect=lists(f1, f2), say=say,
                   fact=[w.shown(it, t1.name), w.shown(it, t2.name)])


@family("lookup", 1.4)
def one_topic_several_items(rng):
    """The same topic of two or three items: one program with a lookup for each."""
    w, a, t = draw_world(rng, told, items=3)
    n = rng.choice([2, 2, 3]) if len(w.items) >= 3 else 2
    its = [a] + rng.sample([i for i in w.items if i != a], n - 1)
    qs = [w.query(rng, i, t.name) for i in its]
    found = [w.search(rng, i, t.name) for i in its]
    named = and_list(its)
    forms = [f"{w.ask(rng, its[0], t.name)} " + " ".join(spin(rng, f"<And|What about|And for|How about> {i}?") for i in its[1:]),
             f"{w.ask(rng, its[0], t.name)} <I also need it for|Same question for|And the same for> {and_list(its[1:])}.",
             f"<I'm deciding between|I'm looking at|I'm comparing> {named}. {w.ask(rng, its[0], t.name)} "
             + " ".join(spin(rng, f"<And|And for> {i}?") for i in its[1:])]
    if nounlike(t):
        forms += ["<What are {X}?|Can you give me {X}?|Tell me {X}.|I need {X}.>".replace("{X}", f"{t.noun} for {named}"),
                  f"<Compare|Look up> {t.noun} for {named}<.|, please.>",
                  f"{cap(named)}: what's {t.noun} for each?",
                  f"<I'm deciding between|I'm looking at> {named}. What's {t.noun} for each<?| of them?>",
                  f"<For each of|For> {named}, <what's {t.noun}?|what is {t.noun}?|give me {t.noun}.>"]
    ask = [asked(rng, w, spin(rng, pick(rng, forms))) for _ in range(3)]
    listing = and_list([f"{w.shown(i, t.name)} for {i}" for i in its])
    say = [spin(rng, s) for s in (
        " ".join(tell(rng, w, i, t.name, named=True) for i in its),
        f"<Here they are|Here's what I found|I found them all>: {listing}.",
        f"{tell(rng, w, its[0], t.name, named=True)} " + " ".join(f"For {i}, it's {w.shown(i, t.name)}." for i in its[1:]),
        f"<It's|That's> {listing}.")]
    return Problem(ask=ask, program=looks(*qs), docs=dict(zip(qs, found)), expect=lists(*found), say=say,
                   fact=[w.shown(i, t.name) for i in its])


# ------------------------------------------------------------------------------------------------- the user states a value

def other_value(rng, w: World, it: str, t) -> str:
    """A value of the topic as the passages would write it, other than the item's own."""
    own = w.shown(it, t.name)
    for _ in range(100):
        v = t.draw(rng)
        v = w.show(t, F(str(v)) if isinstance(v, float) else v)  # a world that draws floats
        if v != own:
            return v
    raise ValueError(f"{t.name} has one value only")


def claim(rng, w: World, it: str, t, v: str) -> list[str]:
    """The user says a value and asks whether it is right."""
    v = short(t, v)
    forms = [f"Is {t.noun} for {it} {v}?",
             f"<I think|I believe|I'm fairly sure> {t.noun} for {it} is {v}. <Is that right|Am I right|Correct>?",
             f"<My note says|Someone told me|I wrote down> {t.noun} for {it} is {v}. <Is that right|Can you check|Is that true>?",
             f"<Can you confirm|Could you check> that {t.noun} for {it} is {v}?",
             f"{cap(t.noun)} for {it} is {v}, <right|isn't it|yes>?",
             f"Is it true that {t.noun} for {it} is {v}?",
             f"<Quick check|Just checking>: {t.noun} for {it}, is it {v}?",
             f"{v} for {t.noun} of {it}: <is that right|is that correct|did I get that right>?",
             f"<I'm about to tell someone|I'm filling in a form, and I put down> {v} as {t.noun} for {it}. <Is that right|Is that correct>?"]
    return [asked(rng, w, spin(rng, pick(rng, forms))) for _ in range(3)]


def follows(w: World, it: str, name: str) -> list:
    return [f for f in (other_topic(w, it, name), other_item(w, it, name)) if f]


@family("lookup", 1.0)
def stated_value_right(rng):
    """"Is the warranty 24 months?", and it is: the reply confirms it from the passage."""
    w, it, t = draw_world(rng, lambda t: told(t) and nounlike(t))
    v = w.shown(it, t.name)
    q = w.query(rng, it, t.name)
    found = w.search(rng, it, t.name)
    say = [spin(rng, s) for s in (
        f"Yes, {t.noun} for {it} is {short(t, v)}.",
        f"<That's right|Yes, that's right|Correct>. {tell(rng, w, it, t.name, named=True)}",
        f"Yes: {soft(tell(rng, w, it, t.name, named=True))}",
        f"<You're right|Right>, it's {v}.",
        f"Yes, {v} is right.")]
    return Problem(ask=claim(rng, w, it, t, v), program=look(q), docs={q: found}, expect=listed(found), say=say,
                   fact=[short(t, v)], follow=follows(w, it, t.name))


@family("lookup", 1.0)
def stated_value_wrong(rng):
    """"Is the warranty 36 months?", and it is not: the reply gives the value the passage has."""
    w, it, t = draw_world(rng, lambda t: told(t) and nounlike(t))
    v = w.shown(it, t.name)
    wrong = other_value(rng, w, it, t)
    q = w.query(rng, it, t.name)
    found = w.search(rng, it, t.name)
    say = [spin(rng, s) for s in (
        f"No, {t.noun} for {it} is {short(t, v)}, not {short(t, wrong)}.",
        f"<Not quite|No, not quite|Not according to the documents>. {tell(rng, w, it, t.name, named=True)}",
        f"No: {soft(tell(rng, w, it, t.name, named=True))}",
        f"No, it's {v}<.|, not {wrong}.>",
        f"<That's not what I found|The documents say otherwise>: it's {v}.")]
    return Problem(ask=claim(rng, w, it, t, wrong), program=look(q), docs={q: found}, expect=listed(found), say=say,
                   fact=[short(t, v)], follow=follows(w, it, t.name))


# ------------------------------------------------------------------------------------------------- which item has it

@family("lookup", 1.0)
def which_one_has(rng):
    """A reverse question: the user gives the value, the search is for the topic and the value, and the passage
    names the item."""
    w, it, t = draw_world(rng, lambda t: number_sorts(t) and t.sort != "name" and nounlike(t))
    v = w.shown(it, t.name)
    v = short(t, v)
    q = rng.choice([f"{t.name} {v}", f"{v} {t.name}"])
    found = w.search(rng, it, t.name)
    docs = spin(rng, f"<{w.docs}>")
    docs = docs[:1].lower() + docs[1:]
    forms = [f"Which one is it where {t.noun} is {v}?",
             f"{cap(t.noun)} is {v} for one of them. Which one?",
             f"For which one is {t.noun} {v}?",
             f"I remember that {t.noun} is {v} for one of them. Which one was that?",
             f"Something in {docs} has {v} as {t.noun}. <Which one|What is it>?",
             f"<Which one|Which of them> has {v} as {t.noun}?",
             f"<Find|Look up> the one where {t.noun} is {v}<.|, please.>",
             f"In {docs}, for which one is {t.noun} {v}?",
             f"I'm looking for the one for which {t.noun} is {v}. Which is it?",
             f"{v} is {t.noun} for which one?",
             f"<Whose|Which one's> is {v}? I mean {t.noun}."]
    ask = [lead(rng, spin(rng, pick(rng, forms))) for _ in range(3)]
    say = [spin(rng, s) for s in (
        f"That's {it}. {tell(rng, w, it, t.name, named=True)}",
        f"It's {it}: {t.noun} is {v}.",
        tell(rng, w, it, t.name, named=True),
        f"For {it}, {t.noun} is {v}.",
        f"<The one with {v} is|{v} is> {it}.")]
    right = [s for i, ts, s in w.sections if i == it and t.name in ts]
    return Problem(ask=ask, program=look(q), docs={q: found}, expect=listed(found), say=say,
                   fact=[v] + [bare(it)] * all(bare(it) in s for s in right),
                   follow=[f for f in (other_topic(w, it, t.name),) if f])


# ------------------------------------------------------------------------------------------------- what is not there

YOUR = "<your documents|the documents|your files>"
YOURS = "<Your documents|The documents|Your files>"


@family("lookup", 1.0)
def one_found_one_not(rng):
    """Two topics of one item; the documents give one and not the other, and the reply says both things."""
    w, it, gone = draw_world(rng, missing=True)
    others = [t for t in w.topics if t.name != gone.name and told(t)]
    if not others:
        return one_found_one_not(rng)
    t = pick(rng, others)
    pair = [t, gone] if rng.random() < 0.5 else [gone, t]
    qs = [w.query(rng, it, x.name) for x in pair]
    found = [w.search(rng, it, x.name) for x in pair]
    a, b = pair
    forms = [f"{w.ask(rng, it, a.name)} {w.ask_again(rng, b.name)}",
             f"{w.ask(rng, it, a.name)} <Also,|Oh, and> {soft(unand(w.ask_again(rng, b.name)))}",
             f"<Two things|Two questions> about {it}. {w.ask(rng, it, a.name)} {w.ask_again(rng, b.name)}"]
    if nounlike(a) and nounlike(b):
        forms += ["<What are {X}?|Can you tell me {X}?|Tell me {X}.|I need {X}.>".replace("{X}", f"{a.noun} and {b.noun} for {it}"),
                  f"<Please look up|Look up|Find> {a.noun} and {b.noun} for {it}<.|, please.>",
                  f"<For|About> {it}, <what are {a.noun} and {b.noun}?|I'd like to know {a.noun} and {b.noun}.>"]
    ask = [asked(rng, w, spin(rng, pick(rng, forms))) for _ in range(3)]
    have = tell(rng, w, it, t.name, named=True)
    say = [spin(rng, s) for s in (
        f"{have} <But|However,> I couldn't find {gone.noun} for {it} in {YOUR}.",
        f"{have} {YOURS} don't <say|give> {gone.noun}, though.",
        f"I found one of the two. {have} Nothing <in {YOUR}|I found> gives {gone.noun}.",
        f"{YOURS} don't give {gone.noun} for {it}. <What they do say|What I did find> is this: {soft(have)}",
        f"Only half of it is there. {have} {cap(gone.noun)} isn't in {YOUR}.")]
    return Problem(ask=ask, program=looks(*qs), docs=dict(zip(qs, found)), expect=lists(*found), say=say,
                   fact=[w.shown(it, t.name)])


@family("lookup", 1.0)
def found_for_another_item(rng):
    """The documents give the topic only for other items: the reply says whose value it found and that it is not
    the one asked for."""
    w, it, t = draw_world(rng, told, missing=True)
    q = w.query(rng, it, t.name)
    found = w.search(rng, it, t.name)
    near = [(i, s) for i, ts, s in w.sections if i != it and t.name in ts]
    if not near:
        return found_for_another_item(rng)
    have = [(i, s) for i, s in near if s in found]
    if not have:
        found = [pick(rng, near)[1]] + found[:2]
        have = [(i, s) for i, s in near if s in found]
    other, _ = have[0]
    v = w.shown(other, t.name)
    say = [spin(rng, s) for s in (
        f"I couldn't find {t.noun} for {it}. <The only one I found is for|I did find it for> {other}, {v}, but that's not the one you asked about.",
        f"{YOURS} give {t.noun} for {other}, {short(t, v)}, but not for {it}.",
        f"<Not for {it}, I'm afraid|There's nothing for {it}>. {tell(rng, w, other, t.name, named=True)} That's a different one, though.",
        f"I only found {t.noun} for {other}: {short(t, v)}. For {it}, {YOUR} don't say.",
        f"{cap(t.noun)} for {it} isn't there. What I found is {short(t, v)}, and that's for {other}.")]
    return Problem(ask=[asked(rng, w, w.ask(rng, it, t.name)) for _ in range(3)], program=look(q), docs={q: found},
                   expect=listed(found), say=say, fact=[short(t, v)],
                   follow=[f for f in (other_topic(w, it, t.name),) if f])


@family("lookup", 0.8)
def nothing_found(rng):
    """The search finds nothing at all: an empty list, and the reply says so."""
    w, it, t = draw_world(rng)
    q = w.query(rng, it, t.name)
    say = [spin(rng, s) for s in (
        f"I found nothing about that in {YOUR}<.| at all.>",
        f"<The search came back empty|Nothing came up>: {YOUR} don't mention {it}.",
        f"I couldn't find {t.noun} for {it}. <The search found nothing at all|Nothing in {YOUR} matched>.",
        f"Nothing <came up|turned up> for {it}, so I can't tell you {t.noun}.",
        f"{YOURS} have nothing on {it}<.|, I'm afraid.> <Is it under another name?|Maybe it's in a file I don't have?|>")]
    return Problem(ask=[asked(rng, w, w.ask(rng, it, t.name), 0.7) for _ in range(3)], program=look(q), docs={q: []},
                   expect="[]", say=say, absent=[w.shown(it, t.name)] if told(t) else [])


# ------------------------------------------------------------------------------------------------- searching again

def misses(rng, w: World, it: str, name: str) -> list[str]:
    """What a search gives that misses the passage telling the topic of the item: passages close to it."""
    near = [(2 if name in ts else 1, s) for i, ts, s in w.sections if not (i == it and name in ts)]
    rng.shuffle(near)
    near.sort(key=lambda x: -x[0] * rng.uniform(0.6, 1.4))
    return [s for _, s in near[:rng.choice([2, 3, 3])]]


def by_item(rng, w: World, it: str) -> list[str]:
    """What a search for the item's name alone gives: its own passages first, then others."""
    own = [s for i, _, s in w.sections if i == it]
    rng.shuffle(own)
    rest = [s for i, _, s in w.sections if i != it]
    rng.shuffle(rest)
    return (own + rest)[:3]


def again_words(rng, w: World, it: str, t) -> tuple[str, str, str]:
    """(the first query, the second, the words between them): the second search uses other words."""
    q1 = rng.choice([f"{t.name} {bare(it)}", f"{bare(it)} {t.name}"])
    other = plain(t) if plain(t) != t.name and len(plain(t).split()) <= 4 else None
    how = rng.choice(["alone", "noun", "of"] if other else ["alone", "of"])
    if how == "alone":
        q2 = bare(it)
        words = spin(rng, f"<Not there|That didn't find it|No luck|Nothing useful there>. <Let me search for|Let me try|I'll look for> {bare(it)} <alone|on its own|by itself>.")
    elif how == "noun":
        q2 = rng.choice([f"{other} {bare(it)}", f"{bare(it)} {other}"])
        words = spin(rng, "<Not there|That didn't find it|No luck|Nothing useful>. <Let me try other words|I'll try different words|Trying again with other words>.")
    else:
        q2 = f"{t.name} of {it}"
        words = spin(rng, "<Not there|That missed|No luck there>. <Let me try other words|One more try, worded differently|Let me put it another way>.")
    return q1, q2, words


@family("lookup", 1.0)
def second_search_finds(rng):
    """The first search misses, and a second one with other words finds it."""
    w, it, t = draw_world(rng, told)
    q1, q2, words = again_words(rng, w, it, t)
    f1 = misses(rng, w, it, t.name)
    f2 = by_item(rng, w, it) if q2 == bare(it) else w.search(rng, it, t.name)
    if not any(i == it and t.name in ts and s in f2 for i, ts, s in w.sections):
        f2 = [next(s for i, ts, s in w.sections if i == it and t.name in ts)] + [x for x in f2 if x not in f1][:2]
    have = tell(rng, w, it, t.name, named=True)
    say = [spin(rng, s) for s in (
        have, f"Found it<.| on the second try.> {have}", f"<There it is|Got it>: {soft(have)}",
        f"The second search found it. {have}")]
    return Problem(ask=[asked(rng, w, w.ask(rng, it, t.name)) for _ in range(3)], first=[(look(q1), words)],
                   program=look(q2), docs={q1: f1, q2: f2}, expect=listed(f2), say=say, fact=[w.shown(it, t.name)],
                   follow=follows(w, it, t.name))


@family("lookup", 0.8)
def second_search_misses(rng):
    """The first search misses, and the second, with other words, misses too: the reply says it isn't there."""
    w, it, t = draw_world(rng, missing=True)
    q1, q2, words = again_words(rng, w, it, t)
    f1 = w.search(rng, it, t.name)
    f2 = by_item(rng, w, it) if q2 == bare(it) else w.search(rng, it, t.name)
    say = [spin(rng, s) for s in (
        f"I searched twice, but {YOUR} don't give {t.noun} for {it}.",
        f"<Still nothing|No luck again>. I couldn't find {t.noun} for {it} in {YOUR}.",
        f"Neither search found it: {t.noun} for {it} isn't in {YOUR}.",
        f"{YOURS} <mention|talk about> {it}, but not {t.noun}<.|, as far as I can find.>"
        if any(bare(it).lower() in x.lower() for x in f1 + f2) else f"Nothing in {YOUR} gives {t.noun} for {it}.")]
    return Problem(ask=[asked(rng, w, w.ask(rng, it, t.name)) for _ in range(3)], first=[(look(q1), words)],
                   program=look(q2), docs={q1: f1, q2: f2}, expect=listed(f2), say=say,
                   follow=[f for f in (other_item(w, it, t.name),) if f])


# ------------------------------------------------------------------------------------------------- two versions

def dated(rng, w: World, it: str, t, v: str, year: int) -> tuple[str, str]:
    """A passage of one version of a document, with its year in the heading or in a sentence; and how the reply
    names that version."""
    month = pick(rng, MONTHS)
    sentence = _tell_with(rng, w, it, t, v)
    aside = spin(rng, pick(rng, w.asides)) + " " if w.asides and rng.random() < 0.3 else ""
    how = rng.randrange(4)
    if how == 0:
        return f"{w.title} ({cap(bare(it))}, {year}): {aside}{sentence}", f"{year}"
    if how == 1:
        return f"{w.title} ({cap(bare(it))}, {month} {year} edition): {aside}{sentence}", f"{month} {year}"
    if how == 2:
        return f"{w.title} ({cap(bare(it))}): Updated {month} {year}. {aside}{sentence}", f"{month} {year}"
    return f"{w.title} ({cap(bare(it))}): {aside}{sentence} This page was last revised in {year}.", f"{year}"


def _tell_with(rng, w: World, it: str, t, v: str) -> str:
    """The document's sentence for a topic of an item, with a value given as it is written."""
    one = rng.choice(_split(t.tells))
    one = one.replace("{it}", it).replace("{It}", cap(it))
    its = it + ("'" if it.endswith("s") else "'s")
    one = one.replace("{its}", its).replace("{Its}", cap(its))
    out = spin(rng, one).replace("{v}", v)
    return cap(out) if one.startswith("{v}") else out


@family("lookup", 1.0)
def two_versions(rng):
    """Two versions of one document disagree: the reply goes by the newer one and says so."""
    w, it, t = draw_world(rng, lambda t: told(t) and t.sort != "date")
    new = w.shown(it, t.name)
    old = other_value(rng, w, it, t)
    y2 = rng.randint(2017, 2026)
    y1 = y2 - rng.randint(1, 6)
    p_old, n_old = dated(rng, w, it, t, old, y1)
    p_new, n_new = dated(rng, w, it, t, new, y2)
    near = [s for i, ts, s in w.sections if i != it]
    rng.shuffle(near)
    found = [p_new, p_old] if rng.random() < 0.55 else [p_old, p_new]
    if rng.random() < 0.7 and near:
        found.insert(rng.randrange(3), near[0])
    q = w.query(rng, it, t.name)
    say = [spin(rng, s) for s in (
        f"<Two versions disagree|Your documents have two versions>. The newer one, from {n_new}, says {new}; the {n_old} one said {old}.",
        f"{new}, going by the newer version ({n_new}). An older one from {n_old} says {old}.",
        f"It's {new} now: that's from {n_new}. The {n_old} version still says {old}, but it's older.",
        f"The latest version ({n_new}) gives {new}<.|; the {n_old} one had {old}.>",
        f"<I found two versions|There are two versions>: {old} in {n_old} and {new} in {n_new}. The newer one counts, so it's {new}.")]
    return Problem(ask=[asked(rng, w, w.ask(rng, it, t.name)) for _ in range(3)], program=look(q), docs={q: found},
                   expect=listed(found), say=say, fact=[new])


# ------------------------------------------------------------------------------------------------- where it stands, and doubt

def heading(w: World, it: str) -> str:
    return f"{w.title} ({cap(bare(it))})"


def where_follow(w: World, it: str, name: str, q: str, found: list[str]):
    """"In which document does it say that?": the same search again, and the heading of the passage."""
    def ask(rng):
        head = heading(w, it)
        say = [spin(rng, s) for s in (
            f'<It\'s|That\'s> in the passage headed "{head}".',
            f"In {w.title}, in the <section|part> on {cap(bare(it))}.",
            f'<It stands|You\'ll find it> under "{head}"<.|, in {w.title}.>',
            f"{w.title}, under {cap(bare(it))}: {soft(tell(rng, w, it, name, named=True))}")]
        return Problem(ask=[spin(rng, s) for s in (
            "<In which|Which> document <does it say that|is that in>?", "Where does it say that?",
            "<Where|In which file> did you find that?", "Which part of the documents is that from?",
            "<Can you tell me|Tell me> where that <stands|is written>?", "Where's that from?",
            "<And|OK, and> where <exactly|> does it say so?", "Which section is that in?",
            "I'd like to check it myself. Where is it?", "Where in the documents is that?")],
            program=look(q), docs={q: found}, expect=listed(found), say=say, fact=[w.title, cap(bare(it))])
    return ask


def doubt_follow(w: World, it: str, name: str, q: str, found: list[str]):
    """"Are you sure?" or "I thought it was 12": the same search again, and the value confirmed from the passage."""
    t = w.topic(name)
    v = w.shown(it, name)

    def ask(rng):
        wrong = other_value(rng, w, it, t)
        if rng.random() < 0.5:
            asks = [spin(rng, s) for s in ("Are you sure?", "<Really|Hm>? Are you sure about that?", "Can you check that again?",
                                          "That sounds wrong. <Can you look again|Could you double-check>?",
                                          "Are you certain? <Please check again|Look again, please>.", "Is that right? Double-check, please.")]
        else:
            asks = [spin(rng, s) for s in (f"I thought it was {wrong}.", f"<Really|Hm>? I thought it was {wrong}.",
                                          f"Are you sure? I had {wrong} in my head.", f"That's odd, I remember {wrong}.",
                                          f"<Wasn't it|Isn't it> {wrong}?", f"Hm, I was told {wrong}. <Can you check|Check again>?")]
        say = [spin(rng, s) for s in (
            f"<I checked again|I looked again>, and it's {v}. {tell(rng, w, it, name, named=True)}",
            f"Yes, I'm sure: {w.title} says {v}.",
            f"<I looked again|Checked again>: it's {v}, under \"{heading(w, it)}\".",
            f"Yes. {tell(rng, w, it, name, named=True)} <That's what the passage says|That's what it says>.",
            f"<The documents say|It still says> {v}<.|, so I'd go with that.>")]
        return Problem(ask=asks, program=look(q), docs={q: found}, expect=listed(found), say=say, fact=[v])
    return ask


def read_with(rng, w: World, it: str, t, more) -> Problem:
    """Reading one fact, with the follow-ups given (`more(w, it, name, q, found)`)."""
    q = w.query(rng, it, t.name)
    found = w.search(rng, it, t.name)
    return Problem(ask=[asked(rng, w, w.ask(rng, it, t.name)) for _ in range(3)], program=look(q), docs={q: found},
                   expect=listed(found), say=w.says(rng, it, t.name, 3), fact=[w.shown(it, t.name)],
                   follow=[m(w, it, t.name, q, found) for m in more] + follows(w, it, t.name)[:1])


@family("lookup", 0.8)
def where_it_says(rng):
    """A fact read out, and then "Where does it say that?": the heading of the passage."""
    w, it, t = draw_world(rng, told)
    return read_with(rng, w, it, t, [where_follow])


@family("lookup", 0.8)
def are_you_sure(rng):
    """A fact read out, and then the user doubts it: a look again, and the value confirmed."""
    w, it, t = draw_world(rng, told)
    return read_with(rng, w, it, t, [doubt_follow])


@family("lookup", 0.7)
def what_and_where(rng):
    """The value and where it stands, asked at once."""
    w, it, t = draw_world(rng, told)
    q = w.query(rng, it, t.name)
    found = w.search(rng, it, t.name)
    a = w.ask(rng, it, t.name)
    asks = [asked(rng, w, spin(rng, s)) for s in (
        f"{a} And where does it say so?", f"{a} Tell me where you found it, too.",
        f"{a} <Please give|Please tell|Give|Tell> me the document it's in<, too|>.", f"{a[:-1]}, and in which document?",
        f"I need the source as well. {a}")]
    head = heading(w, it)
    have = tell(rng, w, it, t.name, named=True)
    say = [spin(rng, s) for s in (
        f'{have} It\'s in the passage headed "{head}".', f"{have} That's in {w.title}, under {cap(bare(it))}.",
        f'"{head}" says so: {soft(have)}', f"{w.title}, in the <section|part> on {cap(bare(it))}: {soft(have)}")]
    return Problem(ask=asks, program=look(q), docs={q: found}, expect=listed(found), say=say,
                   fact=[w.shown(it, t.name), w.title, cap(bare(it))], follow=[doubt_follow(w, it, t.name, q, found)])


# ------------------------------------------------------------------------------------------------- reading closely

@family("lookup", 0.8)
def told_in_passing(rng):
    """The fact is told in passing, inside a longer passage about the item that is mostly about other things."""
    w, it, t = draw_world(rng, told)
    rest = [x for x in w.topics if x.name != t.name and told(x)]
    if len(rest) < 2:
        return told_in_passing(rng)
    rng.shuffle(rest)
    target = _tell_with(rng, w, it, t, w.shown(it, t.name))
    target = spin(rng, pick(rng, ["({s})", "<By the way|Also worth knowing|Note|For the record>: {s}",
                                  "<As noted before|As before|As in earlier years>, {l}"])).replace("{s}", target).replace("{l}", soft(target))
    asides = [spin(rng, a) for a in rng.sample(w.asides, min(len(w.asides), 2))]
    for _ in range(4):
        others = [_tell_with(rng, w, it, x, w.shown(it, x.name)) for x in rest]
        body = others[:1] + asides + others[1:]
        body.insert(rng.randint(1, len(body)), target)
        text = f"{heading(w, it)}: " + " ".join(body)
        while len(text) > 700 and len(rest) > 2:
            rest = rest[:-1]
            body = [b for b in body if b not in others[len(rest):]]
            text = f"{heading(w, it)}: " + " ".join(body)
        if len(text) <= 700:
            break
    else:
        return told_in_passing(rng)
    near = [s for i, _, s in w.sections if i != it]
    rng.shuffle(near)
    found = [text] + near[:rng.choice([1, 2, 2])]
    if rng.random() < 0.25 and len(found) > 1:
        found[0], found[1] = found[1], found[0]
    q = w.query(rng, it, t.name)
    have = tell(rng, w, it, t.name, named=True)
    say = [spin(rng, s) for s in (have, f"<It's mentioned in passing|It's only mentioned in passing|It's tucked into the passage on {it}>: {soft(have)}",
                                  f"{have} <It's a side note in|It's mentioned along the way in> the passage on {it}.",
                                  f"{w.shown(it, t.name)}<.|, going by the passage on {it}.>")]
    return Problem(ask=[asked(rng, w, w.ask(rng, it, t.name)) for _ in range(3)], program=look(q), docs={q: found},
                   expect=listed(found), say=say, fact=[w.shown(it, t.name)], follow=follows(w, it, t.name))


@family("lookup", 0.9)
def all_about_one(rng):
    """A short summary of what the passages say about one item: a search for its name alone."""
    w, it, _ = draw_world(rng)
    q = bare(it)
    found = by_item(rng, w, it)
    seen = [n for i, ts, s in w.sections if i == it and s in found for n in ts if told(w.topic(n))]
    if len(seen) < 2:
        return all_about_one(rng)
    names = seen[:rng.choice([2, 3, 3])]
    p = pron(w, it)
    parts = [tell(rng, w, it, names[0], named=True)] + [tell(rng, w, it, n, p, named=True) for n in names[1:]]
    docs = spin(rng, f"<{w.docs}>")
    docs = docs[:1].lower() + docs[1:]
    ask = [lead(rng, spin(rng, s)) for s in (
        f"What do my <documents|files|notes> say about {it}?", f"Tell me what's in {docs} on {it}.",
        f"<Can you|Could you> sum up what's in {docs} about {it}?", f"<Give me|I'd like> a short summary of {it} from {docs}.",
        f"What's in {docs} about {it}?", f"Everything in {docs} about {it}, please<.|, briefly.>",
        f"I've forgotten what {docs} had on {it}. <Remind me|What was it>?",
        f"Anything about {it} in {docs}?", f"Summarise {docs} on {it}<, please|>.")]
    facts = [w.shown(it, n) for n in names if told(w.topic(n))]
    say = [spin(rng, s) for s in (" ".join(parts), f"<Here's what I found|In short|Briefly>: {soft(parts[0])} " + " ".join(parts[1:]),
                                  " ".join(parts) + " <That's what the passages say.|That's all I found on it.|>")]
    return Problem(ask=ask, program=look(q), docs={q: found}, expect=listed(found), say=say, fact=facts)


# ------------------------------------------------------------------------------------------------- lists in a passage

_BRING = ["a water bottle", "sturdy shoes", "a packed lunch", "a rain jacket", "sun cream", "a hat", "gloves", "a torch",
          "a towel", "a notebook", "a pencil", "a warm jumper", "a sleeping bag", "a map", "a whistle", "spare socks",
          "an apron", "a camera", "binoculars", "a swimsuit", "a padlock", "a first aid kit", "insect spray",
          "a flask of tea", "a cushion", "a phone charger", "some cash", "a bike helmet", "a mug", "a pen", "wellies",
          "a head torch", "a sun hat", "a fleece", "walking poles", "a bin bag", "work gloves", "a ruler",
          "a calculator", "an old shirt", "a reading light", "a lunch box", "a picnic rug", "a waterproof bag"]
_EVENTS = ["hill walk", "sailing course", "beach clean", "pottery class", "camping weekend", "bird count", "river swim",
           "orienteering day", "cycling tour", "school trip", "choir camp", "climbing day", "night hike", "fishing trip",
           "kayak trip", "photo walk", "painting class", "tree planting day", "stargazing night", "litter pick"]
_GROUPS = ["garden committee", "board of trustees", "safety team", "events committee", "parents' council",
           "book club board", "road group", "finance committee", "choir board", "allotment committee",
           "tenants' committee", "youth panel", "hall committee", "festival team", "welcome team"]
_ROUTES = ["coach tour", "harbour walk", "heritage trail", "Sunday bus", "cycle loop", "river cruise", "garden trail",
           "castle tour", "night bus", "ferry run", "pub walk", "school bus", "market bus", "coast drive"]
_AGENDA = ["the budget", "the summer fair", "new members", "the website", "the roof repair", "the car park",
           "the annual report", "the next outing", "the newsletter", "the cleaning rota", "the insurance",
           "the hall booking", "the noise complaint", "the bike shed", "the Christmas party", "the new kettle",
           "the bank account", "the open day", "the garden plan", "the key holders", "the street party",
           "the minutes of the last meeting", "the fundraising", "the noticeboard", "the recycling bins"]


def _kind_bring(rng):
    x = f"the {places(rng, 1)[0]} {pick(rng, _EVENTS)}"
    return dict(x=x, title=pick(rng, ["Club newsletter", "Trip notes", "Course letter", "Event notes", "School letter"]),
                pool=_BRING, n=rng.randint(3, 5), word=pick(rng, ["what to bring", "kit list", "things to bring"]),
                tells=["Bring {list}.", "Please bring {list}.", "You will need {list}.",
                       "Everyone should have {list} with them.", "For {x}, pack {list}."],
                asides=["Meet at the church.", "Dogs on leads are welcome.", "It goes ahead in any weather.",
                        "Ask the leader if you are unsure.", "Tell us by email if you can't come.", "Children come with an adult."],
                asks=["What do I need to bring to {x}?", "What should I take to {x}?", "What's on the kit list for {x}?",
                      "What do we bring for {x}?", "What do I pack for {x}?", "Which things should I bring to {x}?"],
                says=["Bring {list}.", "You'll need {list}.", "The list for {x} is {list}.", "Pack {list}."],
                inq=["Do I need to bring {e} to {x}?", "Should I take {e} to {x}?", "Is {e} on the kit list for {x}?"],
                yes=["Yes, bring {e}.", "Yes, {e} is on the list for {x}."],
                no=["No, {e} isn't on the list. Bring {list}.", "No. The list for {x} is {list}."])


def _kind_members(rng):
    x = f"the {places(rng, 1)[0]} {pick(rng, _GROUPS)}"
    return dict(x=x, title=pick(rng, ["Club minutes", "Association notes", "Village papers", "Residents' group notes"]),
                pool=[f"{a} {b}" for a in NAMES for b in _SURNAMES[:12]], n=rng.randint(3, 5),
                word="members",
                tells=["The members of {x} are {list}.", "{list} sit on {x}.", "{x} is made up of {list}.",
                       "Sitting on {x} this year: {list}."],
                asides=["New members are always welcome.", "Meetings are open to all residents.",
                        "Minutes are kept in the blue folder.", "Apologies go to the chair."],
                asks=["Who is on {x}?", "Who sits on {x}?", "Who are the members of {x}?", "Who's on {x} this year?",
                      "Which people make up {x}?"],
                says=["The members are {list}.", "{list} sit on {x}.", "{x} is {list}.", "On {x}: {list}."],
                inq=["Is {e} on {x}?", "Does {e} sit on {x}?", "Is {e} one of the members of {x}?"],
                yes=["Yes, {e} sits on {x}.", "Yes, {e} is a member."],
                no=["No, {e} isn't on {x}. The members are {list}.", "No. {x} is {list}."])


def _kind_stops(rng):
    x = f"the {places(rng, 1)[0]} {pick(rng, _ROUTES)}"
    return dict(x=x, title=pick(rng, ["Tour plan", "Route sheet", "Walking guide", "Trip itinerary"]),
                pool=places(rng, 12), n=rng.randint(3, 5), word=pick(rng, ["stops", "route"]),
                tells=["{x} stops at {list}, in that order.", "The route of {x}: {list}.", "{x} calls at {list}.",
                       "From the start, {x} goes by way of {list}."],
                asides=["Times may change on holidays.", "Tickets are sold on board.", "There are toilets at every stop.",
                        "Please be on time."],
                asks=["Where does {x} stop?", "Which places does {x} stop at?", "What's the route of {x}?",
                      "Which stops does {x} make?", "Where does {x} go?"],
                says=["It stops at {list}.", "{x} calls at {list}.", "The stops are {list}, in that order.", "The route: {list}."],
                inq=["Does {x} stop at {e}?", "Is {e} one of the stops of {x}?", "Will {x} take me to {e}?"],
                yes=["Yes, {x} stops at {e}.", "Yes, {e} is one of the stops."],
                no=["No, {x} doesn't stop at {e}. It calls at {list}.", "No. The stops are {list}."])


def _kind_agenda(rng):
    x = f"the {places(rng, 1)[0]} {pick(rng, _GROUPS)} meeting"
    return dict(x=x, title=pick(rng, ["Meeting notes", "Agenda papers", "Club minutes"]),
                pool=_AGENDA, n=rng.randint(3, 5), word="agenda",
                tells=["On the agenda for {x}: {list}.", "{x} will discuss {list}.", "The agenda for {x} is {list}.",
                       "Items for {x}: {list}."],
                asides=["Tea from half past.", "Send apologies to the chair.", "The room is upstairs.",
                        "Bring your own cup."],
                asks=["What's on the agenda for {x}?", "What will {x} discuss?", "What are the topics at {x}?",
                      "What's being talked about at {x}?"],
                says=["On the agenda: {list}.", "{x} will discuss {list}.", "The agenda is {list}.", "They'll talk about {list}."],
                inq=["Is {e} on the agenda for {x}?", "Will {x} discuss {e}?", "Does {x} talk about {e}?"],
                yes=["Yes, {e} is on the agenda.", "Yes, {x} will discuss {e}."],
                no=["No, {e} isn't on the agenda. It's {list}.", "No. The agenda is {list}."])


_LIST_KINDS = [_kind_bring, _kind_members, _kind_stops, _kind_agenda]


def list_world(rng):
    """Three or four sections of one kind, each with its own list: (the sections as (x, list, passage), the kind)."""
    make = pick(rng, _LIST_KINDS)
    kinds = []
    while len(kinds) < rng.randint(3, 4):
        k = make(rng)
        if all(k["x"] != o["x"] for o in kinds):
            kinds.append(k)
    title = kinds[0]["title"]
    out = []
    for k in kinds:
        items = rng.sample(k["pool"], k["n"])
        x = k["x"]
        body = [spin(rng, pick(rng, k["tells"]).replace("{list}", and_list(items)).replace("{x}", x))]
        for a in rng.sample(k["asides"], rng.randint(0, 2)):
            body.insert(rng.randint(0, len(body)), a)
        body = [cap(b) for b in body]
        out.append((x, items, f"{title} ({cap(bare(x))}): " + " ".join(body)))
    return out, kinds[0]


def fill(text: str, x: str, items=(), e: str = "") -> str:
    out = text.replace("{list}", and_list(items) if items else "").replace("{e}", e).replace("{x}", x)
    return cap(out)


@family("lookup", 1.0)
def list_read_out(rng):
    """A list in a passage (what to bring, the members, the stops, the agenda), read out in full."""
    secs, k = list_world(rng)
    x, items, passage = secs[0]
    q = rng.choice([f"{bare(x)} {k['word']}", f"{k['word']} {bare(x)}"])
    others = [s for _, _, s in secs[1:]]
    found = [passage] + others[:rng.choice([1, 2, 2])]
    if rng.random() < 0.2 and len(found) > 1:
        found[0], found[1] = found[1], found[0]
    ask = [lead(rng, spin(rng, fill(s, x))) for s in rng.sample(k["asks"], 3)]
    ask = [a if rng.random() < 0.6 else spin(rng, f"{a} <It's in my notes.|Check my files.|Look it up, please.>") for a in ask]
    return Problem(ask=ask, program=look(q), docs={q: found}, expect=listed(found),
                   say=[fill(s, x, items) for s in k["says"]], fact=items)


@family("lookup", 0.8)
def on_the_list(rng):
    """Is this one on the list? The passage's list is read, and the reply says yes, or no with the list."""
    secs, k = list_world(rng)
    x, items, passage = secs[0]
    yes = rng.random() < 0.5
    e = pick(rng, items) if yes else pick(rng, [p for p in k["pool"] if p not in items])
    q = rng.choice([f"{bare(x)} {k['word']}", f"{k['word']} {bare(x)}"])
    others = [s for _, _, s in secs[1:]]
    found = [passage] + others[:rng.choice([1, 2, 2])]
    ask = [lead(rng, spin(rng, s)) for s in (fill(a, x, e=e) for a in k["inq"])]
    ask = [a if rng.random() < 0.6 else spin(rng, f"{a} <It's in my notes.|Check my files.|Look it up, please.>") for a in ask]
    say = [fill(s, x, items, e) for s in (k["yes"] if yes else k["no"])]
    return Problem(ask=ask, program=look(q), docs={q: found}, expect=listed(found), say=say,
                   fact=[e] if yes else items)


# ------------------------------------------------------------------------------------------------- the user says how to reply

def ruled(rng, w: World, q: str, rules: list[str]) -> list[str]:
    """A question with the user's rule for the reply, before or after it."""
    out = []
    for _ in range(3):
        r = spin(rng, pick(rng, rules))
        r = r if r.startswith("JSON") else r[:1].lower() + r[1:]
        form = rng.randrange(4)
        text = (f"{q} {cap(r)}." if form == 0 else f"{cap(r)}: {soft(q)}" if form == 1 else
                f"{q} {cap(r)}{'' if r.endswith('please') else ', please'}." if form == 2 else f"{q} ({r})")
        out.append(asked(rng, w, spin(rng, text), 0.35))
    return out


@family("lookup", 0.6)
def reply_just_the_value(rng):
    """"Just the value": the reply is the value as the passage writes it, and nothing else."""
    w, it, t = draw_world(rng, told)
    v = w.shown(it, t.name)
    q = w.query(rng, it, t.name)
    found = w.search(rng, it, t.name)
    ask = ruled(rng, w, w.ask(rng, it, t.name), [
        "just the value", "only the value<, nothing else|>", "reply with the value only", "no sentence, just the answer",
        "give me only the answer", "the bare answer<, no words around it|>", "answer only, no full sentence"])
    return Problem(ask=ask, program=look(q), docs={q: found}, expect=listed(found), say=[v], fact=[v], obey=[("is", v)])


@family("lookup", 0.5)
def reply_one_word(rng):
    """A yes or no question about an item, answered in one word."""
    w, it, t = draw_world(rng, lambda t: t.sort == "yes")
    yes = w.facts[it, t.name]
    q = w.query(rng, it, t.name)
    found = w.search(rng, it, t.name)
    ask = ruled(rng, w, w.ask(rng, it, t.name), [
        "one word", "answer in one word", "one word only", "reply with a single word", "in a word<, please|>",
        "just one word"])
    word = "Yes" if yes else "No"
    return Problem(ask=ask, program=look(q), docs={q: found}, expect=listed(found), say=[word, word + "."],
                   obey=[("words", 1, 1)])


@family("lookup", 0.6)
def reply_in_capitals(rng):
    """The reply in capitals: the passage's value, the whole sentence upper case."""
    w, it, t = draw_world(rng, told)
    q = w.query(rng, it, t.name)
    found = w.search(rng, it, t.name)
    ask = ruled(rng, w, w.ask(rng, it, t.name), [
        "all caps", "answer in capital letters", "reply in capitals only", "in capitals<, please|>",
        "write the whole reply in upper case", "caps lock on for the answer<, please|>"])
    say = [s for s in dict.fromkeys(tell(rng, w, it, t.name, named=rng.random() < 0.6).upper() for _ in range(3))
           if not obeys(s, [("upper",)])] or [f"IT'S {w.shown(it, t.name).upper()}."]
    return Problem(ask=ask, program=look(q), docs={q: found}, expect=listed(found), say=say,
                   fact=[w.shown(it, t.name)], obey=[("upper",)])


@family("lookup", 0.5)
def reply_as_json(rng):
    """The reply as one JSON object with the keys the user gives."""
    w, it, t = draw_world(rng, told)
    v = w.shown(it, t.name)
    k1, k2 = pick(rng, [("item", "value"), ("name", "answer"), ("item", ident(t.name)), ("what", ident(t.name)),
                        ("subject", "value"), ("item", "answer")])
    q = w.query(rng, it, t.name)
    found = w.search(rng, it, t.name)
    ask = ruled(rng, w, w.ask(rng, it, t.name), [
        f"reply in JSON with the keys {k1} and {k2}", f"JSON only, keys {k1} and {k2}",
        f"give me a JSON object with {k1} and {k2}<, nothing else|>", f"answer as JSON: {k1}, {k2}",
        f"format the reply as a JSON object with exactly the keys {k1} and {k2}"])
    say = [json.dumps({k1: bare(it), k2: v}, ensure_ascii=False), json.dumps({k1: it, k2: v}, ensure_ascii=False)]
    return Problem(ask=ask, program=look(q), docs={q: found}, expect=listed(found), say=list(dict.fromkeys(say)),
                   fact=[v], obey=[("json", [k1, k2])], keep=[k1, k2])


@family("lookup", 0.6)
def reply_yes_or_no(rng):
    """The user states a value and wants only yes or no: the passage decides."""
    w, it, t = draw_world(rng, lambda t: told(t) and nounlike(t))
    right = rng.random() < 0.5
    v = short(t, w.shown(it, t.name) if right else other_value(rng, w, it, t))
    q = w.query(rng, it, t.name)
    found = w.search(rng, it, t.name)
    small = rng.random() < 0.5
    forms = [f"Is {t.noun} for {it} {v}?", f"{cap(t.noun)} for {it} is {v}, right?",
             f"Is it true that {t.noun} for {it} is {v}?", f"Can you confirm that {t.noun} for {it} is {v}?"]
    ask = ruled(rng, w, spin(rng, pick(rng, forms)), [
        "yes or no only", "just yes or no", "answer yes or no<, nothing else|>", "reply with yes or no",
        "only yes or no<, please|>"])
    word = ("yes" if right else "no") if small else ("Yes" if right else "No")
    return Problem(ask=ask, program=look(q), docs={q: found}, expect=listed(found), say=[word],
                   obey=[("one_of", ["yes", "no", "Yes", "No"])])


_COUNT = {3: "three", 4: "four", 5: "five", 6: "six", 7: "seven", 8: "eight"}


@family("lookup", 0.6)
def reply_few_words(rng):
    """"In at most six words": a short reply that still holds the value."""
    w, it, t = draw_world(rng, told)
    v = w.shown(it, t.name)
    n = rng.randint(3, 8)
    q = w.query(rng, it, t.name)
    found = w.search(rng, it, t.name)
    rule = ("words", None, n)
    pool = list(dict.fromkeys([tell(rng, w, it, t.name, named=rng.random() < 0.5) for _ in range(4)] +
                              [f"{cap(v)}.", f"It's {v}.", f"{cap(plain(t))}: {v}." if nounlike(t) else f"{v}, per the passage."]))
    say = [s for s in pool if not obeys(s, [rule]) and v.lower() in s.lower()]
    if not say:
        return reply_few_words(rng)
    words = _COUNT[n]
    ask = ruled(rng, w, w.ask(rng, it, t.name), [
        f"<in|use> at most {words} words", f"no more than {words} words", f"{words} words or fewer",
        f"keep it under {_COUNT.get(n + 1, 'nine')} words" if n < 8 else "keep it to eight words or fewer",
        f"<answer|reply> in {words} words at most"])
    return Problem(ask=ask, program=look(q), docs={q: found}, expect=listed(found), say=say[:4], fact=[v], obey=[rule])

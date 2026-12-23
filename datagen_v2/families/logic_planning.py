"""Logic puzzles and plans: who has what, orders and seats, liars, coins, letters for digits, routes, jugs, jobs,
crossings, sliding tiles, lamps, ladders of words, boxes, shops and deliveries.

Every puzzle is drawn from its solution: the hidden answer first, then clues that are true of it, added until a
solver written here (brute force over every candidate, breadth-first search, Dijkstra) leaves exactly one answer, and
the clues that are not needed dropped again. Optimisation puzzles are redrawn until their best answer is the only best
one. A `search` is replayed here move by move in the order the program lists its moves (`_veri_search`), so the one
sequence Veri prints is the one this file expects. None of this asks Veri: `gen.py check` compares these answers with
what Veri prints.

Wordings are spun (`spin`, and `_r` for a piece of a sentence): every clue has several forms, and every question,
reply and follow-up several frames.
"""

from __future__ import annotations

import heapq
import itertools
import re
from collections import deque
from math import gcd

from core import CITIES, Problem, an, family, ident, ordinal, people, pick, plural, spin

# ------------------------------------------------------------------------------------------------- helpers

_ALT = re.compile(r"<([^<>]*)>")


def _r(rng, text: str) -> str:
    """One wording of a piece of a sentence: "<a|b>" alternatives resolved, case and spaces kept (core's `spin` also
    capitalises, which a piece in the middle of a sentence must not be)."""
    while (m := _ALT.search(text)) is not None:
        text = text[:m.start()] + rng.choice(m.group(1).split("|")) + text[m.end():]
    return text


def _alts(templates, **kw) -> str:
    """Several templates as one set of alternatives: "<form 1|form 2>"."""
    return "<" + "|".join(t.format(**kw) for t in templates) + ">"


def _sp(rng, templates, n: int = 2) -> list[str]:
    """n wordings, each from a template drawn from the list and spun."""
    return [spin(rng, pick(rng, templates)) for _ in range(n)]


_LEADS = ["", "", "", "", "", "Puzzle: ", "Here's one for you. ", "Help me with this. ", "Can you work this out? ",
          "I'm stuck on this one. ", "Try this. ", "A question for you. ", "Think about this. ", "Quick puzzle. "]


def _ask(rng, parts, q, front: float = 0.3) -> list[str]:
    """One question built from parts: each part a list of alternative sentences (one drawn), then the question (also a
    list); sometimes the question comes first, and sometimes a few words lead in."""
    body = " ".join(_r(rng, pick(rng, p)) for p in parts if p)
    qq = _r(rng, pick(rng, q))
    lead = pick(rng, _LEADS)
    return [spin(rng, f"{lead}{qq} {body}" if rng.random() < front else f"{lead}{body} {qq}")]


def _and(xs) -> str:
    """"a", "a and b", "a, b and c"."""
    xs = [str(x) for x in xs]
    return xs[0] if len(xs) == 1 else ", ".join(xs[:-1]) + " and " + xs[-1]


def _or(xs) -> str:
    xs = [str(x) for x in xs]
    return xs[0] if len(xs) == 1 else ", ".join(xs[:-1]) + " or " + xs[-1]


def _vl(xs) -> str:
    """A list as Veri prints it: ["a", "b"] for texts, [1, 2] for numbers."""
    return "[" + ", ".join(f'"{x}"' if isinstance(x, str) else str(x) for x in xs) + "]"


def _cap(s: str) -> str:
    return s[:1].upper() + s[1:]


def _verb(n, one: str, many: str) -> str:
    return one if n == 1 else many


def _sent(rng, clues) -> str:
    """The clues, each in one of its forms, as sentences, as a list after a colon, or as "we know that ..."."""
    parts = [_r(rng, c[0]) for c in clues]
    k = rng.random()
    if k < 0.5 or len(parts) == 1:
        return " ".join(_cap(p) + "." for p in parts)
    if k < 0.7:
        return _r(rng, "<Clues|The clues|Here is what we know|What we know|The facts>: ") + "; ".join(parts) + "."
    if k < 0.85:
        return _r(rng, "<We know|I know|We are told|It is known> ") + _and([f"that {p}" for p in parts]) + "."
    return (" ".join(_cap(p) + "." for p in parts[:-1]) + " " + _r(rng, "<Also|And finally|Lastly|One more thing>")
            + ", " + parts[-1] + ".")


def _findp(binders, domain, conds, word="find", pre="") -> str:
    """answer find a, b in D / where ... / and ..."""
    lines = [f"answer {word} {', '.join(binders)} in {domain}"]
    conds = list(conds) or ["true"]
    lines.append(f"  where {conds[0]}")
    lines += [f"    and {c}" for c in conds[1:]]
    return pre + "\n".join(lines)


def _fits(cands, clues) -> list:
    return [x for x in cands if all(c[2](x) for c in clues)]


def _settle(rng, cands, pool, keep=()):
    """Clues from the pool, (text, veri, test) each, until one candidate is left; then the ones not needed are
    dropped. None when the pool can't pin one down."""
    pool = list(pool)
    rng.shuffle(pool)
    chosen, alive = list(keep), _fits(cands, keep)
    for c in pool:
        if len(alive) == 1:
            break
        left = [x for x in alive if c[2](x)]
        if len(left) < len(alive):
            chosen.append(c)
            alive = left
    if len(alive) != 1:
        return None
    for c in list(chosen):
        if c in keep:
            continue
        rest = [d for d in chosen if d is not c]
        if len(_fits(cands, rest)) == 1:
            chosen = rest
    rng.shuffle(chosen)
    return chosen


def _drop_follow(cands, clues, build, things, one=None):
    """A follow-up: without one of the clues, how many answers would fit? `build(clues)` gives the count program."""
    one = one or things[:-1]

    def f(r2):
        k = r2.randrange(len(clues))
        rest = clues[:k] + clues[k + 1:]
        n = len(_fits(cands, rest))
        c = _r(r2, clues[k][0])
        pl = plural(n, one, things)
        fit = _verb(n, "fits", "fit")
        return Problem(
            ask=_sp(r2, [f"<Without|Leaving out|Ignoring|Dropping> the clue that {c}, how many {things} would <fit|work|be possible>?",
                         f"And if we didn't know that {c}? How many {things} would <work|fit> then?",
                         f"Suppose <nobody told us|we had never been told> that {c}. How many {things} <would be possible|would fit the other clues>?",
                         f"<What if|And if> the clue that {c} <were|was> left out: how many {things} <would there be|would fit>?",
                         f"How many {things} fit <all the other clues|the rest of the clues> if we forget that {c}?",
                         f"Take away the clue that {c}. How many {things} are possible <now|then>?"]),
            program=build(rest), expect=str(n),
            say=_sp(r2, [f"<Then|In that case> {pl} would fit.", f"Without that clue, {pl} {fit} <the rest|the other clues>.",
                         f"{pl} {fit} the other clues.", f"<That leaves|Then there are> {pl}.",
                         f"The <other|remaining> clues allow {pl}.", f"Counting them, {pl} {fit}."]))
    return f


def _only_follow(build, things, one=None):
    """A follow-up: is that the only answer? (a count of every answer, which is 1)."""
    one = one or things[:-1]
    return lambda r2: Problem(
        ask=_sp(r2, ["Is that the only answer?", "Could there be another solution?", "Is it the only one that works?",
                     "<Are you sure|How sure are you> there is no other <answer|solution>?",
                     "Does any other <answer|solution> fit <the clues|all the clues>?",
                     "Is there more than one way to <solve it|satisfy the clues>?",
                     "<Could|Might> a different answer <also work|fit as well>?", "<Is|Was> the answer unique?"]),
        program=build(), expect="1",
        say=_sp(r2, [f"It is the only one: <counting every {one} that fits gives 1|when I count every {one} that fits, I get 1>.",
                     f"Exactly 1 {one} fits all the clues, so there is no other.",
                     f"<There is|There's> no other: the count of {things} that fit is 1.",
                     "The count is 1, so the answer is unique.",
                     f"Only 1 {one} <survives|passes> every clue."]))


ORD = {1: "1st", 2: "2nd", 3: "3rd", 4: "4th", 5: "5th", 6: "6th"}
NUMWORD = {1: "once", 2: "twice", 3: "three times", 4: "four times", 5: "five times", 6: "six times",
           7: "seven times", 8: "eight times", 9: "nine times"}


# ------------------------------------------------------------------------------------------------- logic: who has what

_KINDS = [
    dict(typ="Pet", items=["cat", "dog", "fish", "rabbit", "parrot", "hamster", "turtle"], noun="pet",
         pos=["{p} has the {x}", "the {x} is {p}'s", "the {x} belongs to {p}", "{p} owns the {x}"],
         neg=["{p} doesn't have the {x}", "the {x} isn't {p}'s", "{p} does not own the {x}", "the {x} doesn't belong to {p}"],
         or2=["{p} has the {a} or the {b}", "{p}'s pet is either the {a} or the {b}", "{p} owns the {a} or the {b}"],
         either=["either {p} or {q} has the {x}", "the {x} belongs to {p} or to {q}", "the {x} is {p}'s or {q}'s"],
         sol=["{p} has the {x}", "the {x} is {p}'s", "{p} owns the {x}"],
         q=["Who has which pet?", "Which pet belongs to whom?", "Whose pet is which?",
            "Can you match each person to their pet?", "Who owns what?"]),
    dict(typ="Drink", items=["tea", "coffee", "juice", "milk", "cocoa", "lemonade", "water"], noun="favourite drink",
         pos=["{p} drinks {x}", "{p}'s favourite drink is {x}", "{x} is {p}'s favourite", "{p} likes {x} best"],
         neg=["{p} doesn't drink {x}", "{p}'s favourite isn't {x}", "{x} is not {p}'s favourite", "{p} doesn't like {x} best"],
         or2=["{p} drinks {a} or {b}", "{p}'s favourite is either {a} or {b}", "{p} likes {a} or {b} best"],
         either=["either {p} or {q} drinks {x}", "{x} is the favourite of {p} or of {q}", "{x} is {p}'s favourite or {q}'s"],
         sol=["{p} drinks {x}", "{p}'s favourite is {x}", "{p} likes {x} best"],
         q=["Who drinks what?", "What is each person's favourite drink?", "Which drink is whose?",
            "Work out everyone's favourite drink.", "Who likes which drink best?"]),
    dict(typ="Colour", items=["red", "blue", "green", "yellow", "purple", "orange", "white"], noun="colour",
         pos=["{p} picked {x}", "{p} chose {x}", "{x} was {p}'s pick", "{p}'s colour is {x}"],
         neg=["{p} didn't pick {x}", "{p} did not choose {x}", "{x} isn't {p}'s colour", "{x} was not {p}'s pick"],
         or2=["{p} picked {a} or {b}", "{p}'s colour is either {a} or {b}", "{p} chose {a} or {b}"],
         either=["either {p} or {q} picked {x}", "{x} was picked by {p} or by {q}", "{x} is {p}'s colour or {q}'s"],
         sol=["{p} picked {x}", "{p}'s colour is {x}", "{p} chose {x}"],
         q=["Who picked which colour?", "Which colour did each of them choose?", "Whose colour is which?",
            "Work out everyone's colour.", "What colour did each person pick?"]),
    dict(typ="Instrument", items=["piano", "guitar", "violin", "drums", "flute", "cello", "trumpet"], noun="instrument",
         pos=["{p} plays the {x}", "the {x} is {p}'s instrument", "the {x} player is {p}", "{p} is the one on the {x}"],
         neg=["{p} doesn't play the {x}", "the {x} isn't {p}'s instrument", "the {x} player is not {p}",
              "{p} never touches the {x}"],
         or2=["{p} plays the {a} or the {b}", "{p}'s instrument is the {a} or the {b}", "{p} plays either the {a} or the {b}"],
         either=["either {p} or {q} plays the {x}", "the {x} is played by {p} or by {q}", "the {x} player is {p} or {q}"],
         sol=["{p} plays the {x}", "the {x} player is {p}", "{p} is on the {x}"],
         q=["Who plays which instrument?", "Which instrument does each of them play?", "Who plays what?",
            "Work out who plays each instrument.", "Who is on which instrument?"]),
    dict(typ="Sport", items=["tennis", "football", "hockey", "golf", "judo", "rugby", "chess"], noun="game",
         pos=["{p} plays {x}", "{x} is {p}'s game", "{p}'s game is {x}", "{p} is the {x} player"],
         neg=["{p} doesn't play {x}", "{x} isn't {p}'s game", "{p}'s game is not {x}", "{p} never plays {x}"],
         or2=["{p} plays {a} or {b}", "{p}'s game is either {a} or {b}", "{p} plays either {a} or {b}"],
         either=["either {p} or {q} plays {x}", "{x} is played by {p} or by {q}", "{x} is {p}'s game or {q}'s"],
         sol=["{p} plays {x}", "{p}'s game is {x}", "{x} is {p}'s game"],
         q=["Who plays which game?", "Which game does each of them play?", "Whose game is which?",
            "Work out everyone's game.", "Who plays what?"]),
    dict(typ="Job", items=["baker", "nurse", "pilot", "teacher", "farmer", "chef", "driver"], noun="job",
         pos=["{p} is the {x}", "the {x} is {p}", "{p} works as the {x}", "{p}'s job is {x}"],
         neg=["{p} isn't the {x}", "the {x} is not {p}", "{p} doesn't work as the {x}", "{p} is not the {x}"],
         or2=["{p} is the {a} or the {b}", "{p} works as the {a} or the {b}", "{p} is either the {a} or the {b}"],
         either=["either {p} or {q} is the {x}", "the {x} is {p} or {q}", "the {x} is one of {p} and {q}"],
         sol=["{p} is the {x}", "the {x} is {p}", "{p} works as the {x}"],
         q=["Who has which job?", "What does each of them do?", "Who does which job?",
            "Work out everyone's job.", "Which job is whose?"]),
]


@family("logic", 3)
def owners(rng):
    K = pick(rng, _KINDS)
    typ, noun = K["typ"], K["noun"]
    n = rng.choice([3, 3, 4])
    names = people(rng, n)
    vs = [ident(p) for p in names]
    items = rng.sample(K["items"], n)
    truth = dict(zip(vs, rng.sample(items, n)))
    cands = [dict(zip(vs, perm)) for perm in itertools.permutations(items)]
    art = (lambda x: ("an " if x[0] in "aeiou" else "a ") + x) if typ == "Job" else (lambda x: x)
    pool = []
    for p, v in zip(names, vs):
        for x in items:
            if x != truth[v]:
                pool.append((_alts(K["neg"], p=p, x=x).replace("job is " + x, "job is " + art(x)),
                             f"{v} != {x}", lambda c, v=v, x=x: c[v] != x))
        if rng.random() < 0.3:
            x = truth[v]
            pool.append((_alts(K["pos"], p=p, x=x).replace("job is " + x, "job is " + art(x)),
                         f"{v} = {x}", lambda c, v=v, x=x: c[v] == x))
        if rng.random() < 0.5:
            y = pick(rng, [x for x in items if x != truth[v]])
            a, b = sorted([truth[v], y], key=items.index)
            pool.append((_alts(K["or2"], p=p, a=a, b=b), f"({v} = {a} or {v} = {b})",
                         lambda c, v=v, a=a, b=b: c[v] in (a, b)))
    for x in items:
        if rng.random() < 0.4:
            owner = next(v for v in vs if truth[v] == x)
            other = pick(rng, [v for v in vs if v != owner])
            pa, pb = sorted([owner, other], key=vs.index)
            na, nb = names[vs.index(pa)], names[vs.index(pb)]
            pool.append((_alts(K["either"], p=na, q=nb, x=x), f"({pa} = {x} or {pb} = {x})",
                         lambda c, pa=pa, pb=pb, x=x: x in (c[pa], c[pb])))
    clues = _settle(rng, cands, pool)
    if clues is None:
        return owners(rng)
    decl = f"type {typ} is {' or '.join(items)}\n"

    def build(cl, word="find"):
        return _findp(vs, typ, [f"distinct({', '.join(vs)})"] + [c[1] for c in cl], word, decl)

    expect = ", ".join(f"{v} = {truth[v]}" for v in vs)
    listed = _and(items)
    nouns = noun + "s"
    N = _and(names)
    setup = _r(rng, f"<{N} each have a different {noun}: {listed}.|{N} have one {noun} each, all different: {listed}."
                    f"|Each of {N} has exactly one {noun}, and no two are the same. The {nouns} are {listed}."
                    f"|The {nouns} are {listed}, one for each of {N}.|There are {n} {nouns}, {listed}, and each of {N} "
                    f"has a different one.>")
    q = _r(rng, "<" + "|".join(K["q"]) + ">")

    def sol(r):
        return _and([_r(r, _alts(K["sol"], p=p, x=truth[v])) for p, v in zip(names, vs)])

    return Problem(
        ask=[spin(rng, f"{setup} {_sent(rng, clues)} {q}"),
             spin(rng, f"{q} {setup} {_sent(rng, clues)}")] if rng.random() < 0.25 else
            [spin(rng, f"<|A puzzle: |Logic puzzle: |Try this one. >{setup} {_sent(rng, clues)} {q}")],
        program=build(clues), expect=expect,
        say=_sp(rng, [f"<|So |It works out like this: |Here's the match: |The answer: >{sol(rng)}.",
                      f"{sol(rng)}<; nothing else fits the clues.|, and that is the only way it works.|.>",
                      f"<Only one match fits|One match fits every clue>: {sol(rng)}."]),
        follow=[_drop_follow(cands, clues, lambda cl: build(cl, "count"), "arrangements"),
                _only_follow(lambda: build(clues, "count"), "arrangements")],
    )


_HOUSE_ATTRS = [
    # name, things, positive clue in house k, short reference
    ("colour", ["red", "blue", "green", "yellow", "white"], "<the {x} house is number {k}|house {k} is the {x} one|"
     "house number {k} is painted {x}>", "the {x} house"),
    ("pet", ["cat", "dog", "fish", "bird", "rabbit"], "<the {x} lives in house {k}|house {k} has the {x}|"
     "the {x} is kept in house number {k}>", "the {x}'s house"),
    ("drink", ["tea", "coffee", "milk", "juice", "water"], "<they drink {x} in house {k}|house {k} drinks {x}|"
     "the people in house {k} drink {x}>", "the {x} drinkers' house"),
]


@family("logic", 2)
def houses(rng):
    n = rng.choice([3, 3, 4])
    a1, a2 = sorted(rng.sample(_HOUSE_ATTRS, 2), key=_HOUSE_ATTRS.index)  # colour before pet before drink
    it1, it2 = rng.sample(a1[1], n), rng.sample(a2[1], n)
    h1, h2 = rng.sample(range(1, n + 1), n), rng.sample(range(1, n + 1), n)
    truth = dict(zip(it1 + it2, h1 + h2))
    cands = [dict(zip(it1 + it2, p + q)) for p in itertools.permutations(range(1, n + 1))
             for q in itertools.permutations(range(1, n + 1))]
    ref = {x: a1[3].format(x=x) for x in it1} | {x: a2[3].format(x=x) for x in it2}
    pool = []
    for x in it1 + it2:
        at = a1 if x in it1 else a2
        pool.append((at[2].format(x=x, k=truth[x]), f"{x} = {truth[x]}", lambda c, x=x: c[x] == truth[x]))
    for x, y in itertools.permutations(it1 + it2, 2):
        tx, ty = truth[x], truth[y]
        if x in it1 and y in it2:
            same = ("<the {y} lives in the {x} house|the {x} house has the {y}>" if a2[0] == "pet" else
                    "<they drink {y} in the {x} house|the {x} house drinks {y}>" if a1[0] == "colour" else
                    "<the {x} lives with the {y} drinkers|the {y} drinkers keep the {x}>").format(x=x, y=y)
            if tx == ty:
                pool.append((same, f"{x} = {y}", lambda c, x=x, y=y: c[x] == c[y]))
            elif rng.random() < 0.5:
                nots = ("<the {y} does not live in the {x} house|the {x} house doesn't have the {y}>" if a2[0] == "pet" else
                        "<they don't drink {y} in the {x} house|nobody in the {x} house drinks {y}>" if a1[0] == "colour"
                        else "<the {x} doesn't live with the {y} drinkers|the {y} drinkers don't keep the {x}>").format(x=x, y=y)
                pool.append((nots, f"{x} != {y}", lambda c, x=x, y=y: c[x] != c[y]))
        if tx + 1 == ty:
            pool.append((f"<{ref[x]} is just left of {ref[y]}|{ref[y]} is directly right of {ref[x]}>", f"{x} + 1 = {y}",
                         lambda c, x=x, y=y: c[x] + 1 == c[y]))
        if abs(tx - ty) == 1 and x < y and rng.random() < 0.6:
            pool.append((f"<{ref[x]} is next to {ref[y]}|{ref[x]} and {ref[y]} are neighbours>", f"abs({x} - {y}) = 1",
                         lambda c, x=x, y=y: abs(c[x] - c[y]) == 1))
        if tx < ty and rng.random() < 0.4:
            pool.append((f"<{ref[x]} is somewhere left of {ref[y]}|{ref[y]} is somewhere to the right of {ref[x]}>",
                         f"{x} < {y}", lambda c, x=x, y=y: c[x] < c[y]))
    clues = _settle(rng, cands, pool)
    if clues is None or len(clues) > 8:
        return houses(rng)
    bs = it1 + it2

    def build(cl, word="find"):
        return _findp(bs, f"1..{n}", [f"distinct({', '.join(it1)})", f"distinct({', '.join(it2)})"] + [c[1] for c in cl], word)

    def thing(x):
        return f"the {x}" if a2[0] == "pet" else x
    per = [f"house {k} is {next(x for x in it1 if truth[x] == k)} {'with' if a2[0] == 'pet' else 'and drinks'} "
           f"{thing(next(x for x in it2 if truth[x] == k))}" for k in range(1, n + 1)]
    q = "Which colour and which pet" if a2[0] == "pet" and a1[0] == "colour" else \
        "Which colour and which drink" if a1[0] == "colour" else "Which pet and which drink"
    if a1[0] != "colour":
        per = [f"house {k} has the {next(x for x in it1 if truth[x] == k)} and drinks "
               f"{next(x for x in it2 if truth[x] == k)}" for k in range(1, n + 1)]
    setup = (f"<{n} houses stand in a row, numbered 1 to {n} from the left.|A street has {n} houses in a row, "
             f"numbered 1 to {n} from left to right.> Each has a different {a1[0]} ({_and(it1)}) and a different "
             f"{a2[0]} ({_and(it2)}).")
    return Problem(
        ask=[spin(rng, f"{setup} {_sent(rng, clues)} {q} does each house have?"),
             spin(rng, f"{setup} {_sent(rng, clues)} <Work out|Find> the {a1[0]} and the {a2[0]} of every house.")],
        program=build(clues), expect=", ".join(f"{x} = {truth[x]}" for x in bs),
        say=_sp(rng, [_cap(_and(per)) + ".", f"From the left: {_and(per)}.", f"<Going|Reading> from house 1: {_and(per)}."]),
        follow=[_drop_follow(cands, clues, lambda cl: build(cl, "count"), "arrangements"),
                _only_follow(lambda: build(clues, "count"), "arrangements")],
    )


# ------------------------------------------------------------------------------------------------- logic: orders

_LINES = {
    "race": dict(
        setup=["<{names} ran a race and there were no ties.|In a race between {names}, nobody tied.|"
               "{names} raced each other, and no two finished together.> <Places go from 1 (the winner) to {n} (last).|"
               "Place 1 is the winner and place {n} comes last.|They finished in places 1 to {n}, 1 being first.>"],
        q=["In what order did they finish?", "What was the finishing order?", "Who came where?",
           "Give me the full finishing order.", "What place did each runner get?"],
        say=["The finishing order was {order}.", "They finished in this order: {order}.", "{first} won, and the order was {order}.",
             "From first to last: {order}.", "The order is {order}<; no other order fits.|.>", "Places 1 to {n}: {order}."],
        things="finishing orders",
        before="<{a} finished ahead of {b}|{b} finished behind {a}|{a} beat {b}|{b} came in after {a}>",
        right_after="<{a} finished right after {b}|{a} crossed the line just behind {b}|{b} finished just ahead of {a}|"
                    "{a} came in directly after {b}>",
        not_last="<{a} was not last|{a} didn't finish last|someone finished behind {a}>",
        not_first="<{a} did not win|{a} wasn't first|someone finished ahead of {a}>",
        at="<{a} finished in place {k}|{a} came {o}|{a} took place {k}>",
        gap2="<exactly one runner finished between {a} and {b}|there was exactly one runner between {a} and {b}>"),
    "seats": dict(
        setup=["<{names} sit in a row of {n} seats, numbered 1 to {n} from the left.|There are {n} seats in a row, "
               "numbered 1 to {n} from the left, and {names} take one each.|{names} sit side by side on {n} chairs, "
               "numbered 1 to {n} from left to right.>"],
        q=["Who sits where?", "Which seat does each of them have?", "What is the seating from left to right?",
           "Who is in each seat?", "How are they seated?"],
        say=["From the left: {order}.", "Left to right, they sit {order}.", "The seats go {order}, from seat 1.",
             "Seat by seat from the left: {order}.", "{first} has seat 1; the full row is {order}."],
        things="seatings",
        before="<{a} sits somewhere left of {b}|{b} sits somewhere to the right of {a}|{a}'s seat number is lower than {b}'s|"
               "{b}'s seat has a higher number than {a}'s>",
        right_after="<{a} sits directly right of {b}|{b} sits immediately to the left of {a}|{a}'s seat number is one more than {b}'s>",
        next="<{a} sits next to {b}|{a} and {b} sit side by side|{b} is {a}'s neighbour>",
        not_next="<{a} doesn't sit next to {b}|{a} and {b} are not neighbours|{a} and {b} don't sit side by side>",
        end="<{a} sits at one of the ends|{a} has an end seat|{a} is in seat 1 or seat {n}>",
        not_end="<{a} doesn't sit at either end|{a} doesn't have an end seat|{a} sits somewhere in the middle, not at an end>",
        at="<{a} is in seat {k}|{a} has seat {k}|seat {k} is {a}'s>"),
    "queue": dict(
        setup=["<{names} stand in a queue. Place 1 is the front and place {n} the back.|{n} people, {names}, wait in a "
               "queue, place 1 at the front and place {n} at the back.|There's a queue of {names}; the front is place 1 "
               "and the back is place {n}.>"],
        q=["What order are they in?", "Who is where in the queue?", "What's the order from front to back?",
           "Who is first, and what's the full order?", "How is the queue lined up?"],
        say=["From the front: {order}.", "Front to back: {order}.", "The queue runs {order}, from the front.",
             "{first} is at the front; the order is {order}.", "Places 1 to {n}: {order}."],
        things="orders",
        before="<{a} is somewhere ahead of {b}|{b} stands somewhere behind {a}|{a} will be served before {b}>",
        right_after="<{a} is right behind {b}|{b} is directly in front of {a}|{a} stands just behind {b}>",
        not_last="<{a} isn't at the back|{a} is not last in the queue|someone stands behind {a}>",
        not_first="<{a} isn't at the front|{a} is not first in the queue|someone stands in front of {a}>",
        at="<{a} is in place {k}|{a} is {o} in the queue|{a} stands in place {k}>",
        next="<{a} stands next to {b}|{a} and {b} stand one right behind the other|{a} and {b} are neighbours in the queue>"),
    "lockers": dict(
        setup=["<{names} each have one of {n} lockers in a row, numbered 1 to {n} from the left.|In a row of {n} lockers, "
               "numbered 1 to {n} from the left, {names} have one each.|{names} share a row of {n} lockers, numbered 1 to "
               "{n} from left to right, one locker each.>"],
        q=["Who has which locker?", "Which locker is whose?", "What locker number does each of them have?",
           "Whose locker is where?"],
        say=["Lockers from the left: {order}.", "From locker 1 to locker {n}: {order}.", "The lockers go {order}, left to right.",
             "Locker 1 is {first}'s, and the row goes {order}."],
        things="assignments", one="assignment",
        before="<{a}'s locker is somewhere left of {b}'s|{a}'s locker number is lower than {b}'s|"
               "{b}'s locker is further right than {a}'s>",
        right_after="<{a}'s locker is just right of {b}'s|{a}'s locker number is one more than {b}'s|"
                    "{b}'s locker is directly left of {a}'s>",
        next="<{a}'s and {b}'s lockers are side by side|{a}'s locker is next to {b}'s>",
        not_next="<{a}'s locker is not next to {b}'s|{a} and {b} don't have neighbouring lockers>",
        end="<{a} has an end locker|{a}'s locker is at one end of the row>",
        not_end="<{a}'s locker is not at either end|{a} doesn't have an end locker>",
        at="<{a} has locker {k}|locker {k} is {a}'s>"),
    "floors": dict(
        setup=["<{names} live in a building with {n} floors, one on each floor, numbered 1 (the bottom) to {n} (the top).|"
               "A house has {n} floors, from floor 1 at the bottom to floor {n} at the top, and {names} live on one floor each.>"],
        q=["Who lives on which floor?", "Which floor is each of them on?", "Who lives where, from the bottom up?",
           "What floor does each of them live on?"],
        say=["From the bottom: {order}.", "Floor by floor from the bottom: {order}.", "Bottom to top: {order}.",
             "{first} lives on floor 1, and going up it's {order}."],
        things="arrangements",
        before="<{a} lives somewhere below {b}|{b} lives on a higher floor than {a}|{a}'s floor is lower than {b}'s>",
        right_after="<{a} lives directly above {b}|{b} lives one floor below {a}|{a}'s floor is just above {b}'s>",
        not_last="<{a} doesn't live on the top floor|{a} isn't at the top>",
        not_first="<{a} doesn't live on the bottom floor|{a} isn't on floor 1>",
        at="<{a} lives on floor {k}|{a} is on the {o} floor>",
        next="<{a} and {b} live on neighbouring floors|{a} lives one floor away from {b}>",
        gap2="<exactly one floor lies between {a}'s and {b}'s|{a} and {b} live two floors apart>"),
}


@family("logic", 3)
def line_order(rng):
    scene = pick(rng, list(_LINES))
    T = _LINES[scene]
    n = rng.choice([4, 4, 5])
    names = people(rng, n)
    vs = [ident(p) for p in names]
    truth = dict(zip(vs, rng.sample(range(1, n + 1), n)))
    cands = [dict(zip(vs, p)) for p in itertools.permutations(range(1, n + 1))]
    N = dict(zip(vs, names))
    pool = []
    for a in vs:
        ta = truth[a]
        if "at" in T and rng.random() < 0.5:
            pool.append((T["at"].format(a=N[a], k=ta, o=ordinal(ta)), f"{a} = {ta}", lambda c, a=a, t=ta: c[a] == t))
        if "not_last" in T and ta != n:
            pool.append((T["not_last"].format(a=N[a]), f"{a} != {n}", lambda c, a=a: c[a] != n))
        if "not_first" in T and ta != 1:
            pool.append((T["not_first"].format(a=N[a]), f"{a} != 1", lambda c, a=a: c[a] != 1))
        if "end" in T and ta in (1, n):
            pool.append((T["end"].format(a=N[a], n=n), f"({a} = 1 or {a} = {n})", lambda c, a=a: c[a] in (1, n)))
        if "not_end" in T and ta not in (1, n):
            pool.append((T["not_end"].format(a=N[a]), f"{a} != 1 and {a} != {n}", lambda c, a=a: c[a] not in (1, n)))
        for b in vs:
            if a == b:
                continue
            tb = truth[b]
            if ta < tb:
                pool.append((T["before"].format(a=N[a], b=N[b]), f"{a} < {b}", lambda c, a=a, b=b: c[a] < c[b]))
            if ta == tb + 1:
                pool.append((T["right_after"].format(a=N[a], b=N[b]), f"{a} = {b} + 1",
                             lambda c, a=a, b=b: c[a] == c[b] + 1))
            if a < b:
                if "next" in T and abs(ta - tb) == 1:
                    pool.append((T["next"].format(a=N[a], b=N[b]), f"abs({a} - {b}) = 1",
                                 lambda c, a=a, b=b: abs(c[a] - c[b]) == 1))
                if "not_next" in T and abs(ta - tb) != 1:
                    pool.append((T["not_next"].format(a=N[a], b=N[b]), f"abs({a} - {b}) != 1",
                                 lambda c, a=a, b=b: abs(c[a] - c[b]) != 1))
                if "gap2" in T and abs(ta - tb) == 2:
                    pool.append((T["gap2"].format(a=N[a], b=N[b]), f"abs({a} - {b}) = 2",
                                 lambda c, a=a, b=b: abs(c[a] - c[b]) == 2))
    clues = _settle(rng, cands, pool)
    if clues is None:
        return line_order(rng)

    def build(cl, word="find"):
        return _findp(vs, f"1..{n}", [f"distinct({', '.join(vs)})"] + [c[1] for c in cl], word)

    ordered = [N[v] for v in sorted(vs, key=truth.get)]
    order = _and(ordered)
    setup = _r(rng, pick(rng, T["setup"]).format(names=_and(names), n=n))
    q = pick(rng, T["q"])
    ask = (f"{setup} {_sent(rng, clues)} {q}" if rng.random() < 0.75 else f"{q} {setup} {_sent(rng, clues)}")
    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)], program=build(clues), expect=", ".join(f"{v} = {truth[v]}" for v in vs),
        say=_sp(rng, [s.format(order=order, first=ordered[0], n=n) for s in T["say"]]),
        follow=[_drop_follow(cands, clues, lambda cl: build(cl, "count"), T["things"], T.get("one")),
                _only_follow(lambda: build(clues, "count"), T["things"], T.get("one"))],
    )


_COMPARE = [
    # more, less, most, least, forms of "a is more than b"
    ("older", "younger", "oldest", "youngest",
     ["{a} is older than {b}", "{b} is younger than {a}", "{a} was born before {b}", "{b} was born after {a}"]),
    ("taller", "shorter", "tallest", "shortest",
     ["{a} is taller than {b}", "{b} is shorter than {a}", "{a} stands taller than {b}", "{b} is not as tall as {a}"]),
    ("faster", "slower", "fastest", "slowest",
     ["{a} runs faster than {b}", "{b} runs slower than {a}", "{a} can outrun {b}", "{b} is slower than {a}"]),
    ("heavier", "lighter", "heaviest", "lightest",
     ["{a} is heavier than {b}", "{b} weighs less than {a}", "{a} weighs more than {b}", "{b} is lighter than {a}"]),
    ("stronger", "weaker", "strongest", "weakest",
     ["{a} is stronger than {b}", "{b} is weaker than {a}", "{a} can lift more than {b}", "{b} is not as strong as {a}"]),
]


@family("logic", 2)
def oldest(rng):
    more, less, most, least, forms = pick(rng, _COMPARE)
    n = rng.choice([4, 4, 5])
    names = people(rng, n)
    vs = [ident(p) for p in names]
    N = dict(zip(vs, names))
    truth = dict(zip(vs, rng.sample(range(1, n + 1), n)))
    cands = [dict(zip(vs, p)) for p in itertools.permutations(range(1, n + 1))]
    pool = []
    for a, b in itertools.permutations(vs, 2):
        if truth[a] > truth[b]:
            pool.append((_alts(forms, a=N[a], b=N[b]), f"{a} > {b}", lambda c, a=a, b=b: c[a] > c[b]))
    clues = _settle(rng, cands, pool)
    if clues is None:
        return oldest(rng)
    note = f"-- each name is a place from the {least} (1) to the {most} ({n})\n"

    def build(cl, word="find"):
        return _findp(vs, f"1..{n}", [f"distinct({', '.join(vs)})"] + [c[1] for c in cl], word, note)

    order = [N[v] for v in sorted(vs, key=truth.get)]
    NN = _and(names)
    q = _r(rng, f"<Who is the {most}? Put them in order from {least} to {most}.|Order them from the {least} to the {most}."
                f"|Rank {NN} from {least} to {most}.|What is the order, from {least} to {most}?|Who is the {most}, and "
                f"what is the full order from the {least} up?|Line them up from the {least} to the {most}.>")
    intro = _r(rng, f"<{NN}. |Think about {NN}. |Here are {n} friends, {NN}. |Some facts about {NN}. |There are {n} of them: {NN}. >")
    return Problem(
        ask=[spin(rng, intro + _sent(rng, clues) + " " + q)],
        program=build(clues), expect=", ".join(f"{v} = {truth[v]}" for v in vs),
        say=_sp(rng, [f"From {least} to {most}: {_and(order)}. So {order[-1]} is the {most}.",
                      f"{order[-1]} is the {most}; from the {least} up the order is {_and(order)}.",
                      f"The order from {least} to {most} is {_and(order)}.",
                      f"{_and(order)}, from {least} to {most}.",
                      f"Ranked from {least} to {most}: {_and(order)}, which makes {order[-1]} the {most}.",
                      f"{order[0]} is the {least} and {order[-1]} the {most}: {_and(order)}.",
                      f"<Going|Counting> up from the {least}: {_and(order)}.",
                      f"The {most} is {order[-1]} and the {least} is {order[0]}; in full, {_and(order)}.",
                      f"It has to be {_and(order)}, {least} first.",
                      f"Only one order fits the clues: {_and(order)}, from {least} to {most}."], 2),
        follow=[_drop_follow(cands, clues, lambda cl: build(cl, "count"), "orders"),
                _only_follow(lambda: build(clues, "count"), "orders")],
    )


@family("logic", 2)
def age_order(rng):
    n = rng.choice([3, 4, 4])
    names = people(rng, n)
    vs = [ident(p) for p in names]
    N = dict(zip(vs, names))
    ages = sorted(rng.sample(range(3, 17), n))
    truth = dict(zip(vs, rng.sample(ages, n)))
    cands = [dict(zip(vs, p)) for p in itertools.permutations(ages)]
    lo, hi = ages[0], ages[-1]
    pool = []
    for a in vs:
        if truth[a] != lo:
            pool.append((f"<{N[a]} is not the youngest|someone is younger than {N[a]}|{N[a]} isn't the youngest of them>",
                         f"{a} != {lo}", lambda c, a=a: c[a] != lo))
        if truth[a] != hi:
            pool.append((f"<{N[a]} is not the oldest|someone is older than {N[a]}|{N[a]} isn't the oldest of them>",
                         f"{a} != {hi}", lambda c, a=a: c[a] != hi))
    for a, b in itertools.permutations(vs, 2):
        d = truth[a] - truth[b]
        if d > 0:
            pool.append((f"<{N[a]} is older than {N[b]}|{N[b]} is younger than {N[a]}|{N[a]} was born before {N[b]}>",
                         f"{a} > {b}", lambda c, a=a, b=b: c[a] > c[b]))
            yr = plural(d, "year")
            pool.append((f"<{N[a]} is {yr} older than {N[b]}|{N[b]} is {yr} younger than {N[a]}|"
                         f"{N[a]} was born {yr} before {N[b]}>", f"{a} = {b} + {d}",
                         lambda c, a=a, b=b, d=d: c[a] == c[b] + d))
        if a < b and rng.random() < 0.5:
            s = truth[a] + truth[b]
            pool.append((f"<{N[a]} and {N[b]} are {s} together|{N[a]}'s and {N[b]}'s ages add up to {s}|"
                         f"together {N[a]} and {N[b]} are {s} years old>", f"{a} + {b} = {s}",
                         lambda c, a=a, b=b, s=s: c[a] + c[b] == s))
    clues = _settle(rng, cands, pool)
    if clues is None:
        return age_order(rng)

    def build(cl, word="find"):
        return _findp(vs, _vl(ages), [f"distinct({', '.join(vs)})"] + [c[1] for c in cl], word)

    NN, AA = _and(names), _and(ages)
    setup = _r(rng, f"<{NN} are {AA} years old, in some order.|The ages of {NN} are {AA}, but which is whose?|"
                    f"{NN} have the ages {AA}, one each.|Their ages are {AA}: that's {NN}, though not necessarily in that order.|"
                    f"Between them, {NN} are {AA} years old.>")
    q = _r(rng, "<How old is each of them?|Who is which age?|Work out everyone's age.|Give each person's age.|"
                "How old is each one?|Can you tell who is how old?>")

    def sol(r):
        return _and([_r(r, f"<{N[v]} is {truth[v]}|{N[v]} is {truth[v]} years old>") for v in vs])
    return Problem(
        ask=[spin(rng, f"{setup} {_sent(rng, clues)} {q}") if rng.random() < 0.8 else spin(rng, f"{q} {setup} {_sent(rng, clues)}")],
        program=build(clues), expect=", ".join(f"{v} = {truth[v]}" for v in vs),
        say=_sp(rng, [f"{sol(rng)}.", f"Their ages: {sol(rng)}.", f"<It has to be|It must be|The only fit is>: {sol(rng)}.",
                      f"{sol(rng)}; no other way fits the clues.", f"So {sol(rng)}."]),
        follow=[_drop_follow(cands, clues, lambda cl: build(cl, "count"), "ways"),
                _only_follow(lambda: build(clues, "count"), "ways")],
    )


# ------------------------------------------------------------------------------------------------- logic: who lies

def _statements(rng, vs, N, knights):
    """One statement for each speaker: (text, test(truth), Veri as a Bool, Veri over knight/knave)."""
    lie, liars = ("a knave", "knaves") if knights else ("a liar", "liars")
    honest = "a knight" if knights else "honest"
    kinds = "both knights or both knaves" if knights else "both honest or both liars"
    out = []
    for s in vs:
        others = [v for v in vs if v != s]
        x = pick(rng, others)
        y = pick(rng, [v for v in others if v != x]) if len(others) > 1 else None
        forms = [
            (f"<{N[x]} is {lie}|{N[x]} always lies|{N[x]} never tells the truth>", lambda t, x=x: not t[x], f"not {x}",
             f"{x} = knave"),
            (f"<{N[x]} is {honest}|{N[x]} always tells the truth|{N[x]} never lies>", lambda t, x=x: t[x], f"{x}",
             f"{x} = knight"),
            (f"<we are both {liars}|{N[x]} and I are both {liars}|both of us are {liars}>",
             lambda t, s=s, x=x: not t[s] and not t[x], f"not {s} and not {x}", f"{s} = knave and {x} = knave"),
            (f"<at least one of us is {lie}|{N[x]} or I, or both, are {liars}|we are not both {honest if knights else 'honest'}>"
             .replace("both a knight", "both knights"),
             lambda t, s=s, x=x: not t[s] or not t[x], f"not {s} or not {x}", f"{s} = knave or {x} = knave"),
            (f"<{N[x]} and I are the same kind|{N[x]} and I are {kinds}>", lambda t, s=s, x=x: t[s] == t[x], f"{s} = {x}",
             f"{s} = {x}"),
        ]
        if y:
            forms += [
                (f"<{N[x]} and {N[y]} are both {liars}|neither {N[x]} nor {N[y]} tells the truth>",
                 lambda t, x=x, y=y: not t[x] and not t[y], f"not {x} and not {y}", f"{x} = knave and {y} = knave"),
                (f"<at least one of {N[x]} and {N[y]} is {lie}|{N[x]} and {N[y]} are not both {honest}>"
                 .replace("both a knight", "both knights"),
                 lambda t, x=x, y=y: not t[x] or not t[y], f"not {x} or not {y}", f"{x} = knave or {y} = knave"),
                (f"<exactly one of {N[x]} and {N[y]} is {lie}|one of {N[x]} and {N[y]} lies and the other doesn't>",
                 lambda t, x=x, y=y: t[x] != t[y], f"{x} != {y}", f"{x} != {y}"),
            ]
        out.append((s,) + pick(rng, forms))
    return out


def _liars_draw(rng, knights):
    while True:
        n = rng.choice([2, 3, 3])
        names = people(rng, n)
        vs = [ident(p) for p in names]
        N = dict(zip(vs, names))
        st = _statements(rng, vs, N, knights)
        if len({x[1] for x in st}) < n:
            continue
        sols = [dict(zip(vs, bits)) for bits in itertools.product([True, False], repeat=n)
                if all(dict(zip(vs, bits))[s] == f(dict(zip(vs, bits))) for s, _, f, _, _ in st)]
        if len(sols) == 1:
            return names, vs, N, st, sols[0]


_AGAIN = ["Is that the only way it can be?", "Could it work out any other way?", "Is there another possibility?",
          "<Are you sure|How sure are you> that's the only answer?", "Is there really just one way to read what they say?",
          "Can you check that nothing else works?", "How many ways are there to make their statements fit?",
          "<And|But> is that the only <solution|answer>?", "Might another answer also fit?",
          "Count the ways that fit what they said."]


def _quotes(rng, st, N):
    out = []
    for s, text, _, _, _ in st:
        t = _cap(_r(rng, text))
        out.append(_r(rng, f'<{N[s]} says: "{t}."|{N[s]} says, "{t}."|"{t}," says {N[s]}.|{N[s]} tells you: "{t}."|'
                           f'"{t}," {N[s]} says.>'))
    return " ".join(out)


@family("logic", 2)
def liars(rng):
    names, vs, N, st, truth = _liars_draw(rng, False)
    said = _quotes(rng, st, N)
    conds = " and ".join(f"{s} = ({b})" for s, _, _, b, _ in st)
    prog = f"answer find {', '.join(vs)} in [true, false] where " + conds
    good = [N[v] for v in vs if truth[v]]
    bad = [N[v] for v in vs if not truth[v]]
    parts = ([f"{_and(good)} {'tells' if len(good) == 1 else 'tell'} the truth"] if good else []) + \
            ([f"{_and(bad)} {'is a liar' if len(bad) == 1 else 'are liars'}"] if bad else [])
    parts2 = ([f"{_and(good)} {'is' if len(good) == 1 else 'are'} honest"] if good else []) + \
             ([f"{_and(bad)} {'lies' if len(bad) == 1 else 'lie'}"] if bad else [])
    NN = _and(names)
    intro = pick(rng, [f"Each of {NN} either always tells the truth or always lies.",
                       f"{NN} are each a truth-teller or a liar.",
                       f"Every one of {NN} is either always honest or always lying.",
                       f"{NN} each either always lie or always tell the truth."])
    q = pick(rng, ["Who tells the truth and who lies?", "Who is honest?", "Who is lying?", "Which of them are liars?",
                   "Who can be trusted?", "Who is a truth-teller and who is a liar?"])

    def again(r2):
        return Problem(
            ask=_sp(r2, _AGAIN + ["Does any other choice fit what they said?"]),
            program=f"answer count {', '.join(vs)} in [true, false] where " + conds, expect="1",
            say=_sp(r2, ["It is the only way: counting every choice that fits gives 1.",
                         "Exactly 1 choice of honest and lying fits every statement.",
                         "The count is 1, so no other answer works.", "Only 1 of the possible choices fits."]))
    return Problem(
        ask=[spin(rng, f"{intro} {said} {q}" if rng.random() < 0.8 else f"{q} {intro} {said}")],
        program=prog, expect=", ".join(f"{v} = {'true' if truth[v] else 'false'}" for v in vs),
        say=_sp(rng, [_cap(" and ".join(parts)) + ".", f"{_cap('; '.join(parts))}. That is the only way it works.",
                      _cap(" and ".join(parts2)) + ".", f"<So|It works out that> {' and '.join(parts2)}.",
                      f"{_cap(', and '.join(parts))}: nothing else fits what they say."]),
        follow=[again],
    )


@family("logic", 2)
def knights(rng):
    names, vs, N, st, truth = _liars_draw(rng, True)
    said = _quotes(rng, st, N)
    conds = "\n    and ".join(f"({s} = knight) = ({k})" for s, _, _, _, k in st)
    head = "type Kind is knight or knave\n"
    prog = f"{head}answer find {', '.join(vs)} in Kind\n  where " + conds
    kind = {v: "knight" if truth[v] else "knave" for v in vs}
    NN = _and(names)

    def sol(r):
        return _and([_r(r, f"<{N[v]} is {an(kind[v])} {kind[v]}|{N[v]} is {an('truthful' if truth[v] else 'lying')} {'truthful' if truth[v] else 'lying'} {kind[v]}>") for v in vs])
    intro = pick(rng, [f"On an island, knights always tell the truth and knaves always lie. You meet {NN}.",
                       "Knights always tell the truth, knaves always lie.",
                       f"On the island of knights and knaves, knights never lie and knaves never tell the truth. "
                       f"{NN} live there.",
                       f"You meet {NN} on an island where every knight tells the truth and every knave lies."])
    q = pick(rng, ["Who is a knight and who is a knave?", f"What are {NN}?", "Which of them are knights?",
                   "Who is a knave?", "Work out who is a knight and who is a knave."])

    def again(r2):
        return Problem(
            ask=_sp(r2, _AGAIN + ["Could they be anything else?", "Could the knights and knaves be mixed differently?"]),
            program=f"{head}answer count {', '.join(vs)} in Kind\n  where " + conds, expect="1",
            say=_sp(r2, ["It is the only way: counting every choice that fits gives 1.",
                         "Exactly 1 choice of knights and knaves fits every statement.",
                         "The count is 1, so no other answer works."]))
    return Problem(
        ask=[spin(rng, f"{intro} {said} {q}")],
        program=prog, expect=", ".join(f"{v} = {kind[v]}" for v in vs),
        say=_sp(rng, [_cap(sol(rng)) + ".", f"{_cap(sol(rng))}: no other choice fits what they say.",
                      f"<So|Then> {sol(rng)}.", f"It has to be this: {sol(rng)}.", f"{_cap(sol(rng))}; that's the only way."]),
        follow=[again],
    )


@family("logic", 2)
def one_true(rng):
    doors = rng.random() < 0.4
    while True:
        n = rng.choice([3, 3, 4])
        lie_mode = rng.random() < 0.35  # exactly one is false, instead of exactly one true
        if doors:
            opts = list(range(1, n + 1))
            st = []
            for i in opts:
                j = pick(rng, [k for k in opts if k != i])
                st.append(pick(rng, [
                    ("<the prize is behind this door|this door hides the prize>", lambda c, i=i: c == i, f"door = {i}"),
                    ("<the prize is not behind this door|this door does not hide the prize>", lambda c, i=i: c != i,
                     f"door != {i}"),
                    (f"<the prize is behind door {j}|door {j} hides the prize>", lambda c, j=j: c == j, f"door = {j}"),
                    (f"<the prize is not behind door {j}|door {j} is empty>", lambda c, j=j: c != j, f"door != {j}"),
                ]))
        else:
            names = people(rng, n)
            opts = names
            st = []
            for p in names:
                q = pick(rng, [x for x in names if x != p])
                r = pick(rng, [x for x in names if x not in (p, q)])
                st.append(pick(rng, [
                    (f"<it was {q}|{q} did it>", lambda c, q=q: c == q, f'culprit = "{q}"'),
                    ("<it wasn't me|I didn't do it>", lambda c, p=p: c != p, f'culprit != "{p}"'),
                    (f"<it wasn't {q}|{q} didn't do it>", lambda c, q=q: c != q, f'culprit != "{q}"'),
                    (f"<it was {q} or {r}|either {q} or {r} did it>", lambda c, q=q, r=r: c in (q, r),
                     f'(culprit = "{q}" or culprit = "{r}")'),
                ]))
        if len({s[0] for s in st}) < n:
            continue
        want = n - 1 if lie_mode else 1
        sols = [c for c in opts if sum(f(c) for _, f, _ in st) == want]
        if len(sols) == 1:
            break
    ans = sols[0]
    cnt = f"(count s in [{', '.join(v for _, _, v in st)}] where {'not s' if lie_mode else 's'}) = 1"
    if doors:
        signs = " ".join(_r(rng, f'<Door {i} says: "{_cap(_r(rng, t))}."|The sign on door {i} reads: "{_cap(_r(rng, t))}."'
                                 f'|"{_cap(_r(rng, t))}," says door {i}.>') for i, (t, _, _) in zip(opts, st))
        rule = _r(rng, "<exactly one of the signs is false|just one sign lies|only one sign is wrong>" if lie_mode else
                  "<exactly one of the signs is true|just one sign tells the truth|only one sign is right>")
        return Problem(
            ask=[spin(rng, pick(rng, [
                f"A prize is behind one of {n} doors, numbered 1 to {n}. Each door has a sign. {signs} If {rule}, "
                "<which door hides the prize|where is the prize>?",
                f"There are {n} doors (1 to {n}) and a prize behind one of them. {signs} We know {rule}. "
                "<Where is the prize?|Which door should I open?>",
                f"{n} doors, numbered 1 to {n}, hide one prize between them. {signs} <Given that|Knowing that> {rule}, "
                "which door has the prize?"]))],
            program=f"answer find door in 1..{n}\n  where {cnt}", expect=f"door = {ans}",
            say=_sp(rng, [f"The prize is behind door {ans}.", f"Door {ans}: that is the only door for which {rule}.",
                          f"Open door {ans}.", f"It's behind door {ans}<; every other door breaks the rule.|.>",
                          f"<Only|Just> door {ans} <works|fits>: the prize is there."]),
        )
    said = " ".join(_r(rng, f'<{p} says: "{_cap(_r(rng, t))}."|"{_cap(_r(rng, t))}," says {p}.|{p} says, "{_cap(_r(rng, t))}.">')
                    for p, (t, _, _) in zip(names, st))
    thing, did = pick(rng, [("broke the vase", "broke it"), ("ate the last cookie", "ate it"),
                            ("left the door open", "left it open"), ("took the umbrella", "took it"),
                            ("spilled the paint", "spilled it"), ("hid the remote", "hid it")])
    rule = _r(rng, "<exactly one of them lies|just one of them is lying|only one of them lies>" if lie_mode else
              "<exactly one of them tells the truth|just one of them is telling the truth|only one of them tells the truth>")
    return Problem(
        ask=[spin(rng, pick(rng, [f"One of {_and(names)} {thing}. {said} If {rule}, who {thing}?",
                                  f"Someone {thing}: {_or(names)}. {said} We know {rule}. Who was it?",
                                  f"{_and(names)} are asked who {thing}. {said} <Given that|Knowing that> {rule}, who {did}?",
                                  f"Who {thing}? It was one of {_and(names)}. {said} And {rule}."]))],
        program=f"answer find culprit in {_vl(names)}\n  where {cnt}", expect=f'culprit = "{ans}"',
        say=[spin(rng, s) for s in [pick(rng, [f"It was {ans}.", f"{ans} {thing}: that is the only case in which {rule}.",
                                               f"{ans} {did}.", f"The culprit is {ans}.",
                                               f"<So|Then> it was {ans}; anyone else breaks the rule."])]],
    )


# ------------------------------------------------------------------------------------------------- logic: numbers

_COINS = [
    (["nickels", "dimes", "quarters"], [5, 10, 25], "cents", "nickels (5 cents), dimes (10 cents) and quarters (25 cents)"),
    (["tens", "twenties", "fifties"], [10, 20, 50], "cents", "10-cent, 20-cent and 50-cent coins"),
    (["ones", "twos", "fives"], [1, 2, 5], "crowns", "1-crown, 2-crown and 5-crown coins"),
    (["dimes", "quarters"], [10, 25], "cents", "dimes (10 cents) and quarters (25 cents)"),
    (["twos", "fives", "tens"], [2, 5, 10], "pence", "2p, 5p and 10p coins"),
    (["fives", "tens", "twenties"], [5, 10, 20], "cents", "5-cent, 10-cent and 20-cent coins"),
    (["ones", "threes", "sevens"], [1, 3, 7], "tokens", "1-token, 3-token and 7-token chips"),
]
_ONE = {"nickels": "nickel", "dimes": "dime", "quarters": "quarter", "tens": "ten", "twenties": "twenty",
        "fifties": "fifty", "ones": "one", "twos": "two", "fives": "five", "threes": "three", "sevens": "seven"}


def _coin_sols(vals, n, total):
    return [c for c in itertools.product(range(n + 1), repeat=len(vals)) if sum(c) == n and
            sum(a * v for a, v in zip(c, vals)) == total]


@family("logic", 2)
def coins(rng):
    while True:
        names, vals, unit, desc = pick(rng, _COINS)
        k = len(names)
        cnt = [rng.randint(0, 6) for _ in range(k)]
        n = sum(cnt)
        if n < 3 or sum(1 for c in cnt if c) < 2:
            continue
        total = sum(c * v for c, v in zip(cnt, vals))
        if len(_coin_sols(vals, n, total)) == 1:
            break
    what = "chips" if unit == "tokens" else "coins"

    def cond(t):
        return f"{' + '.join(f'{v} * {nm}' for v, nm in zip(vals, names))} = {t}"

    def prog(nn, t):
        return f"answer find {', '.join(names)} in 0..{nn}\n  where {cond(t)}\n    and {' + '.join(names)} = {nn}"

    def said(c):
        return _and([plural(x, _ONE[nm], nm) for x, nm in zip(c, names) if x])

    def count_any(r2):
        ways = sum(1 for c in itertools.product(*[range(total // v + 1) for v in vals])
                   if sum(a * v for a, v in zip(c, vals)) == total)
        return Problem(
            ask=_sp(r2, [f"How many ways are there to make that amount if the number of {what} doesn't matter?",
                         f"<Suppose|Say> the count of {what} were free. How many ways to reach {total} {unit} then?",
                         f"How many mixes of those {what} make {total} {unit}, any number of {what} allowed?",
                         f"And with any number of {what}, how many ways make {total} {unit}?",
                         f"<Forget|Ignore> how many {what} there are: in how many ways can {total} {unit} be made from them?",
                         f"If I could use as many {what} as I liked, how many different mixes would give {total} {unit}?"]),
            program=f"answer count {', '.join(names)} in 0..{total} div {min(vals)} where {cond(total)}", expect=str(ways),
            say=_sp(r2, [f"There {'is' if ways == 1 else 'are'} {plural(ways, 'way')} to make {total} {unit} from those {what}.",
                         f"With any number of {what}, {plural(ways, 'way')}.",
                         f"{plural(ways, 'mix', 'mixes')} <give|make> {total} {unit}."]))

    def other_n(r2):
        opts = [m for m in range(3, 25) if m != n and len(_coin_sols(vals, m, total)) == 1]
        if not opts:
            return count_any(r2)
        m = pick(r2, opts)
        c2 = _coin_sols(vals, m, total)[0]
        return Problem(
            ask=_sp(r2, [f"And if there were {m} {what} worth the same {total} {unit}?",
                         f"What if it were {m} {what} instead, still {total} {unit} in all?",
                         f"Same total, {total} {unit}, but {m} {what}. How many of each then?",
                         f"<Now|OK, now> make it {m} {what} for {total} {unit}. What's the mix?",
                         f"And with {m} {what} adding up to {total} {unit}?"]),
            program=prog(m, total), expect=", ".join(f"{nm} = {x}" for nm, x in zip(names, c2)),
            say=_sp(r2, [f"Then it's {said(c2)}.", f"With {m} {what}: {said(c2)}.", f"<That would be|Then you'd have> {said(c2)}."]))

    asks = [f"<I have|My pocket holds|There are> {n} {what} worth {total} {unit} in all, only {desc}.",
            f"{n} {what} add up to {total} {unit}. They are all {desc}.",
            f"A jar holds {n} {what}, worth {total} {unit} altogether. Each is one of these: {desc}.",
            f"I've got {desc}: {n} {what} in all, worth {total} {unit} together.",
            f"In my wallet there are exactly {n} {what}, and they come to {total} {unit}. The only kinds are {desc}.",
            f"{_cap(desc)} are the only {what} in a box. There are {n} of them, and they make {total} {unit}.",
            f"Somebody hands me {n} {what} totalling {total} {unit}; every one is from {desc}."]
    qs = ["How many of each <do I have|are there>?", "How many of each kind are there?", f"How many {what} of each kind?",
          "Work out how many of each there are.", "What is the mix?", "How many of each type must there be?",
          f"Which mix of {what} is it?", "Can you tell me how many there are of each?"]
    sol = said(cnt)
    return Problem(
        ask=[spin(rng, pick(rng, asks) + " " + pick(rng, qs))],
        program=prog(n, total), expect=", ".join(f"{nm} = {c}" for nm, c in zip(names, cnt)),
        say=_sp(rng, [f"<There are|It's|The mix is> {sol}.", f"{sol}<.|: the only mix that works.>",
                      f"{sol}, and no other mix of {n} {what} makes {total} {unit}.", f"It must be {sol}.",
                      f"<So|That makes> {sol}.", f"Only one mix works: {sol}.", f"The {what} are {sol}.",
                      f"With {n} {what} and {total} {unit}, it has to be {sol}."]),
        follow=[count_any, other_n],
    )


def _word_val(word: str) -> str:
    k = len(word)
    return " + ".join((f"{10 ** (k - 1 - i)} * {ch.lower()}" if k - 1 - i else ch.lower()) for i, ch in enumerate(word))


@family("logic", 2)
def alphametic(rng):
    pool = "ABCDEFGHKLMNPRSTUWXYZ"
    for _ in range(400):
        letters = rng.sample(pool, 3)
        shape = pick(rng, ["ab+ba", "ab+ab", "aa+bb", "ab+ca", "aba+ba", "ab+bc", "ab+b", "aa+ab", "abc+cb"])
        w1, w2 = shape.split("+")
        used = sorted(set(w1 + w2))
        m = dict(zip("abc", letters))
        digit = dict(zip(used, rng.sample(range(10), len(used))))
        if digit[w1[0]] == 0 or digit[w2[0]] == 0:
            continue
        val = lambda w, d: int("".join(str(d[c]) for c in w))
        s = str(val(w1, digit) + val(w2, digit))
        back = {v: k for k, v in digit.items()}
        res, extra = "", None
        for ch in s:
            d = int(ch)
            if d in back:
                res += back[d]
            elif extra is None and len(used) < 4:
                extra = "d"
                back[d] = "d"
                digit["d"] = d
                res += "d"
            elif extra and digit["d"] == d:
                res += "d"
            else:
                res = None
                break
        if res is None:
            continue
        if "d" in digit:
            m["d"] = pick(rng, [x for x in pool if x not in letters])
        keys = sorted(digit)
        leads = {w1[0], w2[0], res[0]}
        sols = []
        for perm in itertools.permutations(range(10), len(keys)):
            d = dict(zip(keys, perm))
            if any(d[c] == 0 for c in leads):
                continue
            if val(w1, d) + val(w2, d) == val(res, d):
                sols.append(d)
                if len(sols) > 1:
                    break
        if len(sols) == 1:
            break
    else:
        raise RuntimeError("no alphametic found")
    W1, W2, R = ("".join(m[c] for c in w) for w in (w1, w2, res))
    order = sorted(keys, key=lambda c: m[c])
    bs = [m[c].lower() for c in order]
    conds = [f"distinct({', '.join(bs)})"] + [f"{m[c].lower()} != 0" for c in sorted(leads, key=lambda c: m[c])]
    conds.append(f"{_word_val(W1)} + {_word_val(W2)} = {_word_val(R)}")
    sol = _and([f"{m[c]} is {digit[c]}" for c in order])
    rules = _r(rng, "<each letter stands for a different digit|different letters are different digits|"
                    "every letter is one digit, and no two letters share a digit>")
    zero = _r(rng, "<no number starts with 0|a number never starts with 0|no word begins with a zero|"
                   "the first letter of a word is never 0>")
    return Problem(
        ask=[spin(rng, pick(rng, [
            f"In the sum {W1} + {W2} = {R}, {rules}, and {zero}. <What digit is each letter?|Which digits are the letters?>",
            f"Solve the letter sum {W1} + {W2} = {R}: {rules}, and {zero}.",
            f"<Here's|Try> a cryptarithm: {W1} + {W2} = {R}. {_cap(rules)}; {zero}. What are the letters?",
            f"What digits make {W1} + {W2} = {R} true, if {rules} and {zero}?",
            f"{W1} plus {W2} equals {R}, where {rules} and {zero}. Find the digits."]))],
        program=_findp(bs, "0..9", conds), expect=", ".join(f"{m[c].lower()} = {digit[c]}" for c in order),
        say=_sp(rng, [f"{sol}.", f"The only answer: {sol}.", f"<So|Then> {sol}.", f"{sol}, so {W1} + {W2} = {R} works out.",
                      f"It works with {sol}."]),
        keep=[W1, W2, R],
        follow=[_only_follow(lambda: _findp(bs, "0..9", conds, "count"), "solutions")],
    )


_DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
_GIVEN = {1: ["tomorrow is {d}", "tomorrow will be {d}", "it will be {d} tomorrow"],
          2: ["the day after tomorrow is {d}", "in 2 days it will be {d}"],
          3: ["in 3 days it will be {d}", "3 days from now it will be {d}"],
          -1: ["yesterday was {d}", "it was {d} yesterday"],
          -2: ["the day before yesterday was {d}", "2 days ago it was {d}"],
          -3: ["3 days ago it was {d}", "it was {d} 3 days ago"],
          4: ["in 4 days it will be {d}"], 5: ["5 days from today it will be {d}"], -4: ["4 days ago it was {d}"],
          0: ["today is {d}", "it is {d} today"]}


def _asked(k):
    """(question, reply) templates for the day k days from today."""
    if k == 0:
        return (["What day is it today?", "What day is today?", "What day is it, then?", "Which day of the week is it today?"],
                ["Today is {d}.", "It's {d} today.", "{d}: that's today."])
    if k == 1:
        return (["What day is it tomorrow?", "What day will tomorrow be?", "Which day comes tomorrow?"],
                ["Tomorrow is {d}.", "It will be {d} tomorrow.", "{d}."])
    if k == -1:
        return (["What day was it yesterday?", "What day was yesterday?", "Which day was yesterday?"],
                ["Yesterday was {d}.", "It was {d} yesterday.", "{d}."])
    if k == 2:
        return (["What day is the day after tomorrow?", "What day will it be the day after tomorrow?"],
                ["The day after tomorrow is {d}.", "It will be {d} the day after tomorrow.", "{d}."])
    if k == -2:
        return (["What day was the day before yesterday?", "What day was it the day before yesterday?"],
                ["The day before yesterday was {d}.", "It was {d} the day before yesterday.", "{d}."])
    if k > 0:
        return ([f"What day will it be in {k} days?", f"What day is it {k} days from today?",
                 f"Which weekday is {k} days after today?"],
                [f"In {k} days it will be {{d}}.", f"{k} days from today is a {{d}}.", f"It will be {{d}}."])
    return ([f"What day was it {-k} days ago?", f"Which weekday was it {-k} days before today?"],
            [f"{-k} days ago it was {{d}}.", f"It was a {{d}}.", f"{{d}}, {-k} days ago."])


def _day_prog(g, gd, a):
    def sh(x, k):
        return x if k == 0 else f"({x} + {k})" if k > 0 else f"({x} - {-k})"
    return (f"let days = {_vl(_DAYS)}\n"
            f'let today = first([i for i in 0..6 where get(days, {sh("i", g)} mod 7 + 1) = "{gd}"])\n'
            f"answer get(days, {sh('today', a)} mod 7 + 1)")


@family("logic", 2)
def which_day(rng):
    g = pick(rng, list(_GIVEN))
    a = pick(rng, [k for k in [0, 0, 1, -1, 2, -2, 3, 5, 10, 30, 100, -3, -10] if k != g])
    if a not in (0, 1, -1, 2, -2) and rng.random() < 0.5:
        a = rng.choice([rng.randint(3, 60), -rng.randint(3, 20), rng.randint(60, 400)])
    today = rng.randrange(7)
    gd, ad = _DAYS[(today + g) % 7], _DAYS[(today + a) % 7]
    given = _r(rng, "<" + "|".join(_GIVEN[g]) + ">").format(d=gd)
    qs, rs = _asked(a)
    q = pick(rng, qs)
    ql = q[0].lower() + q[1:]
    ask = pick(rng, [f"{_cap(given)}. {q}", f"If {given}, {ql}", f"{q} I know that {given}.", f"Suppose {given}. {q}",
                     f"{_cap(given)}, so {ql}", f"Given that {given}, {ql}", f"Quick one: {given}. {q}"])

    def later(r2):
        m = r2.choice([r2.randint(3, 100), -r2.randint(3, 30), r2.randint(100, 1000)])
        dd = _DAYS[(today + m) % 7]
        qs2, rs2 = _asked(m)
        return Problem(ask=_sp(r2, ["And " + q2[0].lower() + q2[1:] for q2 in qs2] + qs2), program=_day_prog(g, gd, m),
                       expect=f'"{dd}"', say=_sp(r2, [r.format(d=dd) for r in rs2]))

    def near(r2):
        m = pick(r2, [k for k in (0, 1, -1, 2, -2) if k != a])
        dd = _DAYS[(today + m) % 7]
        qs2, rs2 = _asked(m)
        return Problem(ask=_sp(r2, ["And " + q2[0].lower() + q2[1:] for q2 in qs2] + [f"<OK, and|Then> {q2[0].lower() + q2[1:]}"
                                                                                      for q2 in qs2]),
                       program=_day_prog(g, gd, m), expect=f'"{dd}"', say=_sp(r2, [r.format(d=dd) for r in rs2]))

    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)], program=_day_prog(g, gd, a), expect=f'"{ad}"',
        say=_sp(rng, [r.format(d=ad) for r in rs] + [rs[0].format(d=ad)[:-1] + f", since {given}.",
                                                     f"<Counting|Counting on> from {gd}, it's {ad}."]),
        follow=[later, near],
    )


@family("logic", 2)
def two_digit(rng):
    n = rng.randint(10, 99)
    t, o = divmod(n, 10)
    pool = [
        (f"<its digits add up to {t + o}|the sum of its digits is {t + o}>", f"n div 10 + n mod 10 = {t + o}",
         lambda x: sum(divmod(x, 10)) == t + o),
        (f"<the product of its digits is {t * o}|its digits multiply to {t * o}>", f"(n div 10) * (n mod 10) = {t * o}",
         lambda x: (x // 10) * (x % 10) == t * o),
        (f"<it is {'even' if n % 2 == 0 else 'odd'}|it's an {'even' if n % 2 == 0 else 'odd'} number>", f"n mod 2 = {n % 2}",
         lambda x: x % 2 == n % 2),
    ]
    if n != 50:
        pool.append((f"<it is {'more' if n > 50 else 'less'} than 50|it's {'above' if n > 50 else 'below'} 50>",
                     f"n {'>' if n > 50 else '<'} 50", lambda x: (x > 50) if n > 50 else (x < 50)))
    if t > o:
        pool.append((f"<the tens digit is {t - o} more than the ones digit|the ones digit is {t - o} less than the tens digit>",
                     f"n div 10 = n mod 10 + {t - o}", lambda x: x // 10 == x % 10 + t - o))
    if o > t:
        pool.append((f"<the ones digit is {o - t} more than the tens digit|the tens digit is {o - t} less than the ones digit>",
                     f"n mod 10 = n div 10 + {o - t}", lambda x: x % 10 == x // 10 + o - t))
    for k in (3, 4, 6, 7, 9):
        if n % k == 0:
            pool.append((f"<it is divisible by {k}|it is a multiple of {k}|{k} divides it exactly>", f"n mod {k} = 0",
                         lambda x, k=k: x % k == 0))
        elif rng.random() < 0.3:
            pool.append((f"<divided by {k} it leaves {n % k}|it leaves a remainder of {n % k} when divided by {k}>",
                         f"n mod {k} = {n % k}", lambda x, k=k: x % k == n % k))
    if o != 0:
        r = 10 * o + t
        if r > n:
            pool.append((f"<reversing its digits gives a number {r - n} bigger|with its digits swapped it grows by {r - n}>",
                         f"10 * (n mod 10) + n div 10 = n + {r - n}",
                         lambda x: x % 10 and 10 * (x % 10) + x // 10 == x + r - n))
        elif r < n:
            pool.append((f"<reversing its digits gives a number {n - r} smaller|with its digits swapped it shrinks by {n - r}>",
                         f"10 * (n mod 10) + n div 10 = n - {n - r}",
                         lambda x: 10 * (x % 10) + x // 10 == x - (n - r)))
    if t == 2 * o and o:
        pool.append(("the tens digit is twice the ones digit", "n div 10 = 2 * (n mod 10)", lambda x: x // 10 == 2 * (x % 10)))
    if o == 2 * t:
        pool.append(("the ones digit is twice the tens digit", "n mod 10 = 2 * (n div 10)", lambda x: x % 10 == 2 * (x // 10)))
    cands = list(range(10, 100))
    clues = _settle(rng, cands, [(a, b, (lambda x, f=f: bool(f(x)))) for a, b, f in pool])
    if clues is None or len(clues) > 4:
        return two_digit(rng)

    def build(cl):
        return "answer find n in 10..99 where " + (" and ".join(c[1] for c in cl) or "true")

    def without(r2):
        k = r2.randrange(len(clues))
        rest = clues[:k] + clues[k + 1:]
        fit = _fits(cands, rest)
        c = _r(r2, clues[k][0])
        if len(fit) > 12:
            return Problem(ask=_sp(r2, [f"Without the clue that {c}, how many numbers would fit?",
                                        f"And if we didn't know that {c}, how many would fit?",
                                        f"<Drop|Forget> the clue that {c}: how many two-digit numbers are left?"]),
                           program="answer count " + build(rest)[12:], expect=str(len(fit)),
                           say=_sp(r2, [f"Then {len(fit)} two-digit numbers would fit.", f"{len(fit)} numbers would fit."]))
        return Problem(
            ask=_sp(r2, [f"Which numbers would fit without the clue that {c}?",
                         f"And if we didn't know that {c}, which numbers would work?",
                         f"<Drop|Forget> the clue that {c}: which numbers are possible then?"]),
            program=f"answer [n for n in 10..99 where {' and '.join(x[1] for x in rest) or 'true'}]",
            expect=_vl(fit), say=_sp(r2, [f"Then {_and(fit)} would all fit.", f"These would fit: {_and(fit)}."]))

    text = " and ".join(_r(rng, c[0]) for c in clues)
    return Problem(
        ask=[spin(rng, pick(rng, [f"I'm thinking of a two-digit number: {text}. <What is it?|Which number is it?>",
                                  f"A two-digit number has these properties: {_sent(rng, clues)} Which number is it?",
                                  f"Guess my number. It has two digits; {text}.",
                                  f"Which two-digit number fits this? {_sent(rng, clues)}",
                                  f"Find the two-digit number where {text}."]))],
        program=build(clues), expect=f"n = {n}",
        say=_sp(rng, [f"The number is {n}.", f"It's {n}.", f"{n}<.|, and no other two-digit number fits.>",
                      f"Your number is {n}.", f"<Only|Just> {n} fits.", f"You're thinking of {n}.",
                      f"It must be {n}.", f"The answer is {n}.", f"{n} is the one that fits every clue."]),
        follow=[without],
    )


# ------------------------------------------------------------------------------------------------- logic: switches, squares, shifts, sets

_SWITCHES = ["hall", "kitchen", "porch", "garden", "attic", "cellar", "garage", "landing"]


@family("logic", 2)
def switches(rng):
    lamps = rng.random() < 0.5
    on, off, typ, thing = ("on", "off", "State", "lamp") if lamps else ("up", "down", "Pos", "switch")
    n = rng.choice([3, 4, 4])
    sw = rng.sample(_SWITCHES, n)
    truth = {s: rng.choice([on, off]) for s in sw}
    cands = [dict(zip(sw, b)) for b in itertools.product([on, off], repeat=n)]
    T = lambda s: f"the {s} {thing}"
    pool = []
    for s in sw:
        pool.append((f"{T(s)} is {truth[s]}", f"{s} = {truth[s]}", lambda c, s=s: c[s] == truth[s]))
    for a, b in itertools.combinations(sw, 2):
        if truth[a] == truth[b]:
            pool.append((f"<{T(a)} and {T(b)} are both {on} or both {off}|{T(a)} and {T(b)} are the same way>", f"{a} = {b}",
                         lambda c, a=a, b=b: c[a] == c[b]))
        else:
            pool.append((f"<exactly one of {T(a)} and {T(b)} is {on}|{T(a)} and {T(b)} are different ways>", f"{a} != {b}",
                         lambda c, a=a, b=b: c[a] != c[b]))
        if truth[a] == on or truth[b] == on:
            pool.append((f"<at least one of {T(a)} and {T(b)} is {on}|{T(a)} and {T(b)} are not both {off}>",
                         f"({a} = {on} or {b} = {on})", lambda c, a=a, b=b: on in (c[a], c[b])))
        for x, y in ((a, b), (b, a)):
            if truth[x] == off or truth[y] == off:
                pool.append((f"<if {T(x)} is {on}, {T(y)} is {off}|{T(x)} and {T(y)} are not both {on}>"
                             if rng.random() < 0.7 else f"if {T(x)} is {on}, {T(y)} is {off}",
                             f"({x} = {on} implies {y} = {off})", lambda c, x=x, y=y: c[x] == off or c[y] == off))
    clues = _settle(rng, cands, pool)
    if clues is None:
        return switches(rng)
    decl = f"type {typ} is {on} or {off}\n"

    def build(cl, word="find"):
        return _findp(sw, typ, [c[1] for c in cl], word, decl)

    sol = _and([f"{T(s)} is {truth[s]}" for s in sw])
    return Problem(
        ask=[f"There are {n} {thing}{'s' if lamps else 'es'}: {_and(sw)}. Each is {on} or {off}. {_sent(rng, clues)} "
             f"Which way is each {thing}?",
             f"Each of the {_and(sw)} {thing}{'s' if lamps else 'es'} is {on} or {off}. {_sent(rng, clues)} "
             f"Work out every {thing}."],
        program=build(clues), expect=", ".join(f"{s} = {truth[s]}" for s in sw),
        say=[_cap(sol) + ".", f"{_cap(sol)}; nothing else fits."],
        follow=[_drop_follow(cands, clues, lambda cl: build(cl, "count"), "settings")],
    )


def _magic_squares(k: int):
    base = [[2, 7, 6], [9, 5, 1], [4, 3, 8]]
    out, g = [], base
    for _ in range(4):
        g = [list(r) for r in zip(*g[::-1])]
        out += [g, [r[::-1] for r in g]]
    return [[[x + k - 1 for x in r] for r in sq] for sq in out]


@family("logic", 1)
def magic_square(rng):
    k = pick(rng, [1, 1, 1, 2, 3, 5, 11])
    total = 3 * (k + 4)
    squares = _magic_squares(k)
    sq = pick(rng, squares)
    cells = [(r, c) for r in range(3) for c in range(3) if (r, c) != (1, 1)]
    rng.shuffle(cells)
    given = {(1, 1)} if rng.random() < 0.5 else set()
    for cell in cells:
        if sum(all(s[r][c] == sq[r][c] for r, c in given) for s in squares) == 1:
            break
        given.add(cell)
    letters = iter("abcdefghi")
    grid = [[str(sq[r][c]) if (r, c) in given else next(letters) for c in range(3)] for r in range(3)]
    blanks = [(grid[r][c], sq[r][c]) for r in range(3) for c in range(3) if (r, c) not in given]
    bs = [b for b, _ in blanks]
    lines = [[grid[r][c] for c in range(3)] for r in range(3)] + [[grid[r][c] for r in range(3)] for c in range(3)] + \
            [[grid[i][i] for i in range(3)], [grid[i][2 - i] for i in range(3)]]
    nums = [str(sq[r][c]) for r, c in sorted(given)]
    conds = [f"distinct({', '.join(bs + nums)})"] + [f"{' + '.join(l)} = {total}" for l in lines]
    rows = _r(rng, "<" + " / ".join(" ".join(r) for r in grid) + "|" + "; ".join(", ".join(r) for r in grid) + ">")
    sep = "slashes" if "/" in rows else "semicolons"
    use = _r(rng, f"<the numbers {k} to {k + 8}, each used once|each of {k} to {k + 8} exactly once|{k} to {k + 8}, once each>")
    rule = _r(rng, f"<every row, column and diagonal adds up to {total}|all rows, columns and both diagonals sum to {total}|"
                   f"each row, each column and each diagonal makes {total}>")
    grid_txt = _r(rng, f"<Row by row, with letters for the blanks|The rows, separated by {sep}, letters for the blanks|"
                       f"Here it is row by row ({sep} between rows, letters are empty cells)>: {rows}")
    return Problem(
        ask=[spin(rng, pick(rng, [
            f"Fill in this magic square with {use}, so that {rule}. {grid_txt}. What are the letters?",
            f"Complete the 3 by 3 magic square using {use}, where {rule}. {grid_txt}.",
            f"{grid_txt}. This is a magic square: {rule}, using {use}. <Which number is each letter?|Fill in the letters.>",
            f"A 3 by 3 magic square uses {use}, and {rule}. {grid_txt}. What goes in each blank?"]))],
        program=_findp(bs, f"{k}..{k + 8}", conds), expect=", ".join(f"{b} = {v}" for b, v in blanks),
        say=_sp(rng, ["The rows are " + "; ".join(", ".join(str(x) for x in r) for r in sq) + ".",
                      _cap(_and([f"{b} is {v}" for b, v in blanks])) + ".",
                      "<Filled in|Completed>, the square reads " + " / ".join(" ".join(str(x) for x in r) for r in sq) + ".",
                      f"<So|Then> {_and([f'{b} = {v}' for b, v in blanks])}."]),
        follow=[_only_follow(lambda: _findp(bs, f"{k}..{k + 8}", conds, "count"), "ways to fill it", "way to fill it")],
    )


_SHIFTS = ["morning", "afternoon", "evening", "night", "weekend"]


@family("logic", 2)
def shifts(rng):
    n = rng.choice([3, 4, 4])
    names = people(rng, n)
    vs = [ident(p) for p in names]
    N = dict(zip(vs, names))
    chosen = set(rng.sample(_SHIFTS, n))
    sh = [s for s in _SHIFTS if s in chosen]
    truth = dict(zip(vs, rng.sample(sh, n)))
    cands = [dict(zip(vs, p)) for p in itertools.permutations(sh)]
    pool = []
    for v in vs:
        for s in sh:
            if s != truth[v]:
                pool.append((f"<{N[v]} can't work the {s} shift|{N[v]} is not free for the {s} shift|"
                             f"the {s} shift is not {N[v]}'s>", f"{v} != {s}", lambda c, v=v, s=s: c[v] != s))
    for a, b in itertools.permutations(vs, 2):
        for s in sh:
            for t in sh:
                if s == t or rng.random() > 0.15:
                    continue
                if truth[a] != s or truth[b] == t:
                    pool.append((f"<if {N[a]} works the {s} shift, {N[b]} works the {t} shift|"
                                 f"{N[b]} takes the {t} shift if {N[a]} takes the {s} shift>",
                                 f"({a} = {s} implies {b} = {t})", lambda c, a=a, b=b, s=s, t=t: c[a] != s or c[b] == t))
    for s in sh:
        if rng.random() < 0.4:
            w = next(v for v in vs if truth[v] == s)
            o = pick(rng, [v for v in vs if v != w])
            a, b = sorted([w, o], key=vs.index)
            pool.append((f"<either {N[a]} or {N[b]} works the {s} shift|the {s} shift goes to {N[a]} or {N[b]}>",
                         f"({a} = {s} or {b} = {s})", lambda c, a=a, b=b, s=s: s in (c[a], c[b])))
    clues = _settle(rng, cands, pool)
    if clues is None or len(clues) > 6:
        return shifts(rng)
    decl = f"type Shift is {' or '.join(sh)}\n"

    def build(cl, word="find"):
        return _findp(vs, "Shift", [f"distinct({', '.join(vs)})"] + [c[1] for c in cl], word, decl)

    def sol(r):
        return _and([_r(r, f"<{N[v]} works the {truth[v]} shift|{N[v]} takes the {truth[v]} shift|"
                           f"the {truth[v]} shift is {N[v]}'s>") for v in vs])
    NN, SS = _and(names), _and(sh)
    return Problem(
        ask=[spin(rng, pick(rng, [
            f"{NN} cover {n} shifts, one each: {SS}. {_sent(rng, clues)} <Who works which shift?|Who gets which shift?>",
            f"Plan the {SS} shifts for {NN}, one shift per person. {_sent(rng, clues)} Who gets which shift?",
            f"There are {n} shifts, {SS}, and {n} workers, {NN}, one shift each. {_sent(rng, clues)} What's the rota?",
            f"Who should work which shift? The shifts are {SS}, the workers {NN}, one each. {_sent(rng, clues)}"]))],
        program=build(clues), expect=", ".join(f"{v} = {truth[v]}" for v in vs),
        say=_sp(rng, [_cap(sol(rng)) + ".", f"The plan: {sol(rng)}.", f"The rota: {sol(rng)}.",
                      f"<Only one rota fits|One plan fits every clue>: {sol(rng)}.", f"{_cap(sol(rng))}; nothing else works."]),
        follow=[_drop_follow(cands, clues, lambda cl: build(cl, "count"), "plans"),
                _only_follow(lambda: build(clues, "count"), "plans")],
    )


_GROUPS = [("chess", "play chess", "plays chess"), ("swim", "swim", "swims"), ("choir", "sing in the choir", "sings in the choir"),
           ("piano", "play the piano", "plays the piano"), ("cycle", "cycle to work", "cycles to work"),
           ("french", "speak French", "speaks French"), ("dogs", "have a dog", "has a dog"),
           ("garden", "keep a garden", "keeps a garden"), ("tennis", "play tennis", "plays tennis")]


@family("logic", 2)
def syllogism(rng):
    pool_names = people(rng, rng.randint(5, 7))
    (g1, p1, s1), (g2, p2, s2) = rng.sample(_GROUPS, 2)
    A = sorted(rng.sample(pool_names, rng.randint(2, 4)), key=pool_names.index)
    want = rng.random() < 0.5
    form = pick(rng, ["all", "some", "some_not"])
    rest = [x for x in pool_names if x not in A]
    if form == "all":
        inner = A if want else A[:-1]
    elif form == "some":
        inner = [pick(rng, A)] if want else []
    else:  # someone in A is not in B
        inner = A[:-1] if want else A
    B = sorted(set(inner) | set(rng.sample(rest, rng.randint(1, len(rest)))), key=pool_names.index)
    if form == "all":
        val = all(x in B for x in A)
        q = f"Does everyone who {s1} also {p2}?"
        prog = f"answer all p in {g1}: {g2} contains p"
        yes, no = f"Yes, everyone who {s1} also {s2}.", f"No, not everyone who {s1} {s2}."
        odd = [x for x in A if x not in B]
        fq = [f"Who {s1} but doesn't {p2}?", "Who are the exceptions?"]
        fprog, fsay = f"[p for p in {g1} where not ({g2} contains p)]", f"{_and(odd) if odd else 'Nobody'}"
    elif form == "some":
        val = any(x in B for x in A)
        q = f"Is there anyone who both {s1} and {s2}?"
        prog = f"answer some p in {g1}: {g2} contains p"
        yes, no = f"Yes, at least one person {s1} and {s2}.", f"No, nobody both {s1} and {s2}."
        odd = [x for x in A if x in B]
        fq = [f"Who does both?", f"Who both {s1} and {s2}?"]
        fprog, fsay = f"[p for p in {g1} where {g2} contains p]", f"{_and(odd) if odd else 'Nobody'}"
    else:
        val = any(x not in B for x in A)
        q = f"Is there someone who {s1} but doesn't {p2}?"
        prog = f"answer some p in {g1}: not ({g2} contains p)"
        yes, no = f"Yes, at least one person {s1} but doesn't {p2}.", f"No: everyone who {s1} also {s2}."
        odd = [x for x in A if x not in B]
        fq = [f"Who is that?", f"Who {s1} but doesn't {p2}?"]
        fprog, fsay = f"[p for p in {g1} where not ({g2} contains p)]", f"{_and(odd) if odd else 'Nobody'}"
    head = f"let {g1} = {_vl(A)}\nlet {g2} = {_vl(B)}\n"
    facts = f"{_and(A)} {p1 if len(A) > 1 else s1}. {_and(B)} {p2 if len(B) > 1 else s2}."

    def who(r2):
        return Problem(ask=fq, program=head + "answer " + fprog, expect=_vl(odd),
                       say=[f"{fsay}.", f"That's {fsay}." if odd else "Nobody."])

    follow = [who] if odd else []
    return Problem(
        ask=[f"In our group, {facts} {q}", f"{facts} Nobody else does either. {q}"],
        program=head + prog, expect="true" if val else "false",
        say=[yes if val else no], follow=follow,
    )


# ------------------------------------------------------------------------------------------------- planning: searches

def _veri_search(start, nexts, goal, limit=400_000):
    """Veri's `search`, level by level: states are compared whole (their move label included), the goal is tested
    when a state leaves the frontier. Returns the states on the way, or None."""
    seen, prev, q = {start}, {start: None}, deque([start])
    while q:
        s = q.popleft()
        if goal(s):
            path = []
            while s is not None:
                path.append(s)
                s = prev[s]
            return path[::-1]
        for t in nexts(s):
            if t not in seen:
                seen.add(t)
                prev[t] = s
                q.append(t)
        if len(seen) > limit:
            return None
    return None


def _veri_lowest(start, nexts, goal, cost, limit=400_000):
    """Veri's `search ... lowest`: states leave in rising order of their cost, ties in the order they were found."""
    seen, prev, heap, k = {start}, {start: None}, [(cost(start), 0, start)], 1
    while heap:
        _, _, s = heapq.heappop(heap)
        if goal(s):
            path = []
            while s is not None:
                path.append(s)
                s = prev[s]
            return path[::-1]
        for t in nexts(s):
            if t not in seen:
                seen.add(t)
                prev[t] = s
                heapq.heappush(heap, (cost(t), k, t))
                k += 1
        if len(seen) > limit:
            return None
    return None


def _bfs_dist(start, nexts, goal):
    """Fewest moves from start to a goal state (states without labels), or None."""
    seen, layer, d = {start}, [start], 0
    while layer:
        if any(goal(x) for x in layer):
            return d
        nxt = []
        for x in layer:
            for y in nexts(x):
                if y not in seen:
                    seen.add(y)
                    nxt.append(y)
        layer, d = nxt, d + 1
    return None


def _shortest_count(start, moves, goal, bound):
    """Fewest moves from start to a goal state, and how many different move sequences of that length there are.
    moves(x) gives (label, y); states outside bound(y) are not followed."""
    dist, cnt, layer = {start: 0}, {start: 1}, [start]
    d = 0
    while layer:
        hits = [x for x in layer if goal(x)]
        if hits:
            return d, sum(cnt[x] for x in hits)
        nxt = {}
        for x in layer:
            for _, y in moves(x):
                if not bound(y) or (y in dist and dist[y] <= d):
                    continue
                nxt[y] = nxt.get(y, 0) + cnt[x]
        d += 1
        for y, c in nxt.items():
            dist[y], cnt[y] = d, c
        layer = list(nxt)
    return None, 0


def _say_moves(ms):
    return ", then ".join([", ".join(ms[:-1]), ms[-1]]) if len(ms) > 1 else ms[0]


def _a(n) -> str:
    """"a 5", "an 8", "an 11"."""
    return f"{'an' if str(n)[0] == '8' or n in (11, 18) else 'a'} {n}"


_FEWEST = ["How many <moves|steps> is that?", "How many moves does that take?", "And how many steps in all?",
           "So how many moves is the shortest way?", "What's the number of moves?", "Count the moves for me.",
           "How long is that, in moves?", "How many steps did that need?"]


# ------------------------------------------------------------------------------------------------- planning: jugs

def _jug_moves(A, B):
    """The six moves on two jugs of A and B litres: (label, next state)."""
    return [
        (f"fill the {A}", lambda a, b: (A, b)),
        (f"fill the {B}", lambda a, b: (a, B)),
        (f"empty the {A}", lambda a, b: (0, b)),
        (f"empty the {B}", lambda a, b: (a, 0)),
        (f"pour the {A} into the {B}", lambda a, b: (a - min(a, B - b), b + min(a, B - b))),
        (f"pour the {B} into the {A}", lambda a, b: (a + min(b, A - a), b - min(b, A - a))),
    ]


def _jugs_solve(A, B, t, either, order):
    """The moves Veri's search finds with the moves listed in `order`, or None when there is none."""
    ms = [_jug_moves(A, B)[i] for i in order]
    path = _veri_search(("", 0, 0), lambda s: [(lab, *f(s[1], s[2])) for lab, f in ms],
                        lambda s: (t in s[1:]) if either else s[2] == t)
    return [s[0] for s in path[1:]] if path else None


def _jugs_prog(A, B, t, either, order, tail='answer [s.did for s in path where s.did != ""]'):
    ms = _jug_moves(A, B)
    exprs = [f"a: {A}, b: s.b", f"a: s.a, b: {B}", "a: 0, b: s.b", "a: s.a, b: 0",
             f"a: s.a - min(s.a, {B} - s.b), b: s.b + min(s.a, {B} - s.b)",
             f"a: s.a + min(s.b, {A} - s.a), b: s.b - min(s.b, {A} - s.a)"]
    lines = [f'  (did: "{ms[i][0]}", {exprs[i]})' for i in order]
    goal = f"s.a = {t} or s.b = {t}" if either else f"s.b = {t}"
    return (f'let path = search s from (did: "", a: 0, b: 0) until {goal}: [\n' + ",\n".join(lines)
            + "\n]\n" + tail)


def _jug_text(rng, A, B, c):
    return _r(rng, f"<{_a(A)}-litre {c} and {_a(B)}-litre {c}|two {c}s, one of {A} litres and one of {B} litres|"
                   f"{c}s that hold {A} and {B} litres>")


@family("planning", 3)
def jugs(rng):
    while True:
        A, B = sorted(rng.sample(range(2, 14), 2))
        g = gcd(A, B)
        either = rng.random() < 0.4
        opts = [t for t in range(1, B) if t % g == 0 and t != A]
        if not opts:
            continue
        t = pick(rng, opts)
        order = list(range(6))
        rng.shuffle(order)
        moves = _jugs_solve(A, B, t, either, order)
        if moves and (3 <= len(moves) <= 10 or (len(moves) == 2 and rng.random() < 0.15)):
            break
    c = pick(rng, ["jug", "jug", "bucket", "can", "bottle"])
    src = pick(rng, ["a tap", "a tap", "a well", "a big tank", "a lake"])
    where = (_r(rng, f"<in one of the {c}s|in either {c}|in one {c} or the other>") if either else
             _r(rng, f"<in the {B}-litre {c}|in the bigger {c}|in the {B}-litre one>"))

    def steps(r2):
        return Problem(ask=_sp(r2, _FEWEST), program=_jugs_prog(A, B, t, either, order, "answer length(path) - 1"),
                       expect=str(len(moves)),
                       say=_sp(r2, [f"It takes {plural(len(moves), 'step')}.", f"{plural(len(moves), 'move')}, and nothing shorter works.",
                                    f"<That's|That is> {plural(len(moves), 'move')}.", f"{plural(len(moves), 'step')} in all.",
                                    f"The shortest way has {plural(len(moves), 'move')}."]))

    def other(r2):
        ts = [u for u in range(1, B) if u % g == 0 and u not in (t, A) and _jugs_solve(A, B, u, either, order)]
        if not ts:
            return steps(r2)
        u = pick(r2, ts)
        mv = _jugs_solve(A, B, u, either, order)
        if len(mv) > 12:
            return steps(r2)
        return Problem(
            ask=_sp(r2, [f"And to get {plural(u, 'litre')} instead?", f"What about measuring {plural(u, 'litre')}?",
                         f"<OK, and|Now> how would I get exactly {plural(u, 'litre')} {where}?",
                         f"Same {c}s, but I need {plural(u, 'litre')}. What are the moves?",
                         f"And for {plural(u, 'litre')}?"]),
            program=_jugs_prog(A, B, u, either, order), expect=_vl(mv),
            say=_sp(r2, [_cap(_say_moves(mv)) + ".", f"For {plural(u, 'litre')}: {_say_moves(mv)}.",
                         f"<Then|This time> {_say_moves(mv)}.", f"Do this: {_say_moves(mv)}."]))

    def bigger(r2):
        for _ in range(40):
            B2 = r2.randint(A + 1, 15)
            if B2 == B or t >= B2 or t % gcd(A, B2):
                continue
            mv = _jugs_solve(A, B2, t, either, order)
            if mv and len(mv) <= 12:
                w2 = (f"in one of the {c}s" if either else f"in the {B2}-litre {c}")
                return Problem(
                    ask=_sp(r2, [f"And if the big {c} held {B2} litres instead of {B}?",
                                 f"What if the {B}-litre {c} were {_a(B2)}-litre one?",
                                 f"Now suppose the {c}s are {A} and {B2} litres. How do I get {plural(t, 'litre')} {w2}?"]),
                    program=_jugs_prog(A, B2, t, either, order), expect=_vl(mv),
                    say=_sp(r2, [f"With {A} and {B2} litres: {_say_moves(mv)}.", f"Then {_say_moves(mv)}.",
                                 _cap(_say_moves(mv)) + "."]))
        return other(r2)

    intro = _r(rng, f"<I have|There are|You have|We've got> {_jug_text(rng, A, B, c)}, both empty, <and {src}|beside {src}|"
                    f"next to {src}>.")
    rules = _r(rng, f"<I can fill {an(c)} {c}, empty it, or pour one into the other until the first is empty or the second is full."
                    f"|Allowed moves: fill {an(c)} {c}, empty {an(c)} {c}, or pour from one {c} into the other until one is empty or the other is full."
                    f"|Each step fills {an(c)} {c}, empties one, or pours one into the other until it runs out or the other is full.>")
    q = _r(rng, f"<How do I get|What is the quickest way to get|How can I end up with|What are the fewest steps to get> "
                f"exactly {plural(t, 'litre')} {where}?")
    return Problem(
        ask=[spin(rng, pick(rng, [f"{intro} {rules} {q}", f"{q} {intro} {rules}",
                                  f"<Water jug puzzle|Classic puzzle|Measuring puzzle>: {intro} {rules} {q}",
                                  f"{intro} {q} {rules}"]))],
        program=_jugs_prog(A, B, t, either, order), expect=_vl(moves),
        say=_sp(rng, [_cap(_say_moves(moves)) + ".", f"Do this: {_say_moves(moves)}.", f"<First|Start:> {_say_moves(moves)}.",
                      f"The shortest way: {_say_moves(moves)}.", f"{_cap(_say_moves(moves))}<; that leaves {plural(t, 'litre')} {where}.|.>",
                      f"Here's how: {_say_moves(moves)}."]),
        follow=[steps, other, bigger],
    )


@family("planning", 2)
def three_jugs(rng):
    """Three jugs, the biggest full, the others empty: pour (never fill from a tap) until one holds the target."""
    while True:
        caps = rng.choice([[8, 5, 3], [10, 7, 3], [12, 8, 5], [9, 7, 4], [10, 6, 4], [12, 7, 4], [11, 6, 4], [8, 6, 3],
                           [7, 4, 3], [9, 5, 2], [10, 7, 4], [6, 5, 2]])
        t = rng.randint(1, caps[0] - 1)
        if t in caps:
            continue

        def nexts(s):
            out = []
            for i in range(3):
                for j in range(3):
                    if i != j and s[1][i] > 0 and s[1][j] < caps[j]:
                        m = min(s[1][i], caps[j] - s[1][j])
                        v = list(s[1])
                        v[i] -= m
                        v[j] += m
                        out.append((f"pour the {caps[i]} into the {caps[j]}", tuple(v)))
            return out
        path = _veri_search(("", (caps[0], 0, 0)), nexts, lambda s: t in s[1])
        if path and 3 <= len(path) - 1 <= 9:
            break
    moves = [s[0] for s in path[1:]]
    prog = (f"let caps = {_vl(caps)}\n"
            "define pour(v: List of Int, c: List of Int, i: Int, j: Int) gives List of Int =\n"
            "  [if k = i then get(v, i) - min(get(v, i), get(c, j) - get(v, j))\n"
            "   else if k = j then get(v, j) + min(get(v, i), get(c, j) - get(v, j)) else get(v, k) for k in 1..3]\n"
            f'let path = search s from (did: "", v: [{caps[0]}, 0, 0]) until s.v contains {t}: [\n'
            '  (did: join(["pour the", text(get(caps, i)), "into the", text(get(caps, j))], " "), v: pour(s.v, caps, i, j))\n'
            "  for i in 1..3, j in 1..3 where i != j and get(s.v, i) > 0 and get(s.v, j) < get(caps, j)\n]\n")
    A, B, C = caps
    liquid = pick(rng, ["water", "milk", "juice", "wine", "oil"])
    jug = pick(rng, ["jug", "jug", "jar", "can"])
    ask = _ask(rng, [[f"<I have|There are> three {jug}s of {A}, {B} and {C} litres.", f"Three {jug}s hold {A}, {B} and {C} litres.",
                      f"My {jug}s take {A}, {B} and {C} litres."],
                     [f"The {A}-litre {jug} is full of {liquid}; the other two are empty.",
                      f"Only the {A}-litre one has {liquid} in it, and it is full.",
                      f"The biggest is full of {liquid}, and the other two are empty."],
                     [f"I can only pour from one {jug} into another, until the first is empty or the second is full.",
                      f"Pouring goes on until the {jug} poured from is empty or the other is full, and nothing can be added or thrown away.",
                      f"There's no tap and no drain: a move pours one {jug} into another until one is empty or the other full."]],
               [f"How do I get exactly {plural(t, 'litre')} in one {jug}, in the fewest pours?",
                f"What are the fewest pours that leave {plural(t, 'litre')} in some {jug}?",
                f"How can I measure exactly {plural(t, 'litre')} with as few pours as possible?",
                f"Which pours, in order, give {plural(t, 'litre')} in one of the {jug}s soonest?"])

    def count(r2):
        return Problem(ask=_sp(r2, _FEWEST + ["How many pours is that?", "So how many pours?"]),
                       program=prog + "answer length(path) - 1", expect=str(len(moves)),
                       say=_sp(r2, [f"{plural(len(moves), 'pour')}.", f"It takes {plural(len(moves), 'pour')}.",
                                    f"<That's|That is> {plural(len(moves), 'pour')}, and no shorter way exists.",
                                    f"{plural(len(moves), 'pour')} in all."]))

    def other(r2):
        for _ in range(20):
            u = r2.randint(1, caps[0] - 1)
            if u == t or u in caps:
                continue
            p2 = _veri_search(("", (caps[0], 0, 0)), nexts, lambda s, u=u: u in s[1])
            if p2 and len(p2) > 2:
                mv = [s[0] for s in p2[1:]]
                return Problem(
                    ask=_sp(r2, [f"And to get {plural(u, 'litre')}?", f"What about {plural(u, 'litre')} instead?",
                                 f"Same {jug}s, but I need exactly {plural(u, 'litre')}. How?",
                                 f"<OK, now|Now> measure {plural(u, 'litre')}."]),
                    program=prog.replace(f"until s.v contains {t}", f"until s.v contains {u}") + 'answer [s.did for s in path where s.did != ""]',
                    expect=_vl(mv), say=_sp(r2, [_cap(_say_moves(mv)) + ".", f"For {plural(u, 'litre')}: {_say_moves(mv)}.",
                                                 f"Then {_say_moves(mv)}."]))
        return count(r2)

    return Problem(
        ask=ask, program=prog + 'answer [s.did for s in path where s.did != ""]', expect=_vl(moves),
        say=_sp(rng, [_cap(_say_moves(moves)) + ".", f"Pour like this: {_say_moves(moves)}.",
                      f"The fewest pours: {_say_moves(moves)}.", f"<First|Start:> {_say_moves(moves)}.",
                      f"{_cap(_say_moves(moves))}; then one {jug} holds {plural(t, 'litre')}."]),
        follow=[count, other],
    )


# ------------------------------------------------------------------------------------------------- planning: routes

def _road_map(rng, names, lo, hi, directed=False):
    """A connected random map: a tree plus a few more roads, never two roads between the same two places."""
    order = list(names)
    rng.shuffle(order)
    pairs = set()
    for i in range(1, len(order)):
        pairs.add((order[rng.randrange(i)], order[i]))
    for _ in range(rng.randint(1, 3)):
        a, b = rng.sample(order, 2)
        if (a, b) not in pairs and (b, a) not in pairs:
            pairs.add((a, b))
    roads = sorted(pairs, key=lambda p: (names.index(p[0]), names.index(p[1])))
    if directed:
        roads = [p if rng.random() < 0.7 else p[::-1] for p in roads]
    return [(a, b, rng.randint(lo, hi)) for a, b in roads]


def _best_route(roads, directed, s, t):
    """The cheapest route from s to t, by trying every simple path; None when there is none or two tie."""
    adj = {}
    for a, b, w in roads:
        adj.setdefault(a, []).append((b, w))
        if not directed:
            adj.setdefault(b, []).append((a, w))
    best, ties = None, 0
    stack = [(s, [s], 0)]
    while stack:
        x, path, c = stack.pop()
        if x == t:
            if best is None or c < best[1]:
                best, ties = (path, c), 1
            elif c == best[1]:
                ties += 1
            continue
        for y, w in adj.get(x, []):
            if y not in path:
                stack.append((y, path + [y], c + w))
    return best if best and ties == 1 else None


def _route_prog(roads, directed, s, t, cost, field, unit="", tail=None):
    head = f"let roads = [{', '.join(_vl([a, b]) for a, b, _ in roads)}]\nlet {cost} = {_vl([w for _, _, w in roads])}\n"
    q = f" * 1 {unit}" if unit else ""
    if directed:
        return head + (f'let r = cheapest_path(roads, {cost}, "{s}", "{t}")\n'
                       + (tail or f"answer (path: r, {field}: path_cost(roads, {cost}, r){q})"))
    return head + ("let both = roads + [reverse(x) for x in roads]\n"
                   f"let c = {cost} + {cost}\n"
                   f'let r = cheapest_path(both, c, "{s}", "{t}")\n'
                   + (tail or f"answer (path: r, {field}: path_cost(both, c, r){q})"))


def _roads_text(rng, roads, unit, directed):
    one = pick(rng, ["{a} to {b} {w} {u}", "{a} - {b}: {w} {u}", "{w} {u} between {a} and {b}", "{a} to {b} is {w} {u}"]
               if not directed else
               ["from {a} to {b} {w} {u}", "{a} to {b}: {w} {u}", "{a} to {b} (one way) {w} {u}", "{w} {u} from {a} to {b}"])
    sep = pick(rng, ["; ", "; ", ", "])
    return sep.join(one.format(a=a, b=b, w=w, u=unit) for a, b, w in roads)


def _route_problem(rng, roads, directed, s, t, unit, field, ask, says, thens):
    """A route puzzle, with follow-ups that change one road, close one, or ask the length or the stops.
    `says` and `thens` are reply templates with {p} (the route) and {c} (its length)."""
    best = _best_route(roads, directed, s, t)
    cost = "km" if unit == "km" else "minutes"
    vunit = "" if unit == "km" else "min"

    def exp(b):
        return f"(path: {_vl(b[0])}, {field}: {b[1]}{' min' if vunit else ''})"

    def word(a, b):
        return f"from {a} to {b}" if directed else f"between {a} and {b}"

    def told(r2, b, temps):
        return _sp(r2, [x.format(p=" - ".join(b[0]), c=b[1]) for x in temps])

    def change(r2):
        for _ in range(20):
            i = r2.randrange(len(roads))
            a, b, w = roads[i]
            w2 = max(1, w + r2.choice([-1, 1]) * r2.randint(5, 40))
            new = roads[:i] + [(a, b, w2)] + roads[i + 1:]
            nb = _best_route(new, directed, s, t)
            if nb and w2 != w:
                return Problem(
                    ask=_sp(r2, [f"And if the road {word(a, b)} were {w2} {unit}?", f"What if {a} to {b} took {w2} {unit} instead?",
                                 f"Suppose the {a} - {b} road is {w2} {unit}. Which way then?",
                                 f"<OK, but|Hmm,> the road {word(a, b)} is actually {w2} {unit}. Does that change things?",
                                 f"Say {a} to {b} is {w2} {unit} rather than {w}. What's best now?"]),
                    program=_route_prog(new, directed, s, t, cost, field, vunit), expect=exp(nb),
                    say=told(r2, nb, thens))
        return close(r2)

    def close(r2):
        legs = [{x, y} for x, y in zip(best[0], best[0][1:])]
        on = [i for i, (a, b, _) in enumerate(roads) if {a, b} in legs]
        r2.shuffle(on)
        for i in on:
            new = roads[:i] + roads[i + 1:]
            nb = _best_route(new, directed, s, t)
            if nb:
                a, b, _ = roads[i]
                return Problem(
                    ask=_sp(r2, [f"What if the road {word(a, b)} is closed?", f"And without the road {word(a, b)}?",
                                 f"The road {word(a, b)} is shut today. What now?",
                                 f"<Suppose|Say> I can't use the road {word(a, b)}. Which way then?",
                                 f"And if the {a} - {b} road were closed?"]),
                    program=_route_prog(new, directed, s, t, cost, field, vunit), expect=exp(nb),
                    say=told(r2, nb, thens))
        return stops(r2)

    def stops(r2):
        k = len(best[0]) - 2
        return Problem(ask=_sp(r2, ["How many places does that route pass on the way?", "How many stops are there in between?",
                                    "How many places do I go through between start and end?",
                                    "How many places lie on the way, not counting the ends?"]),
                       program=_route_prog(roads, directed, s, t, cost, field, vunit, "answer length(r) - 2"),
                       expect=str(k), say=_sp(r2, [f"It passes {plural(k, 'place')} on the way.",
                                                   f"{plural(k, 'place')} in between.", f"There {'is' if k == 1 else 'are'} {k} on the way."]))

    def length(r2):
        q = f" * 1 {vunit}" if vunit else ""
        tail = f"answer path_cost({'roads' if directed else 'both'}, {'km' if directed and cost == 'km' else cost if directed else 'c'}, r){q}"
        return Problem(ask=_sp(r2, ["And how long is that route?", "How far is it in total?", "What's the total length?",
                                    "<So|And> how long does it take?" if vunit else "<So|And> how many km is it?",
                                    "What does the whole route add up to?"]),
                       program=_route_prog(roads, directed, s, t, cost, field, vunit, tail),
                       expect=f"{best[1]}{' min' if vunit else ''}",
                       say=_sp(r2, [f"{best[1]} {unit} in all.", f"It adds up to {best[1]} {unit}.", f"The route is {best[1]} {unit}."]))

    return Problem(ask=[spin(rng, pick(rng, _LEADS) + ask)], program=_route_prog(roads, directed, s, t, cost, field, vunit), expect=exp(best),
                   say=told(rng, best, says), follow=[change, close, length])


def _route_draw(rng, names, lo, hi, directed):
    for _ in range(50):
        roads = _road_map(rng, names, lo, hi, directed)
        s, t = rng.sample(names, 2)
        b = _best_route(roads, directed, s, t)
        if b and len(b[0]) >= 3:
            return roads, s, t
    return None


@family("planning", 3)
def shortest_route(rng):
    names = rng.sample(CITIES, rng.randint(5, 6))
    directed = rng.random() < 0.35
    got = _route_draw(rng, names, 15, 120, directed)
    if not got:
        return shortest_route(rng)
    roads, s, t = got
    kind = _r(rng, "<one-way roads|roads, each one way only|roads (one way each)>" if directed else
              "<roads, each usable both ways|two-way roads|roads, which go both ways>")
    text = _roads_text(rng, roads, "km", directed)
    q = _r(rng, f"<What is the shortest route|Which way is shortest|What's the shortest way> from {s} to {t}<, and how long is it|"
                f", and how many km is it|>?")
    ask = pick(rng, [f"Here are the {kind}: {text}. {q}", f"I need to drive from {s} to {t}. The {kind}: {text}. {q}",
                     f"{q} The {kind} are: {text}.", f"<Map|Road map> of {kind}: {text}. {q}",
                     f"Planning a drive from {s} to {t}. These are the {kind}: {text}. What's the shortest way, and how far?"])
    return _route_problem(rng, roads, directed, s, t, "km", "km", ask,
                          ["Go {p}, {c} km in all.", "The shortest way is {p}: {c} km.", "Take {p}, which is {c} km.",
                           "{p}, {c} km.", "Drive {p}; that's {c} km.", "<Best|Shortest> route: {p}, {c} km in total.",
                           "Head {p}. It comes to {c} km.", "It's {p}, a total of {c} km."],
                          ["Then go {p}, {c} km.", "Then the best way is {p}: {c} km.", "In that case, {p}, {c} km.",
                           "Now it's {p}, {c} km in all.", "Then take {p}: {c} km."])


_PLACES = ["home", "school", "park", "station", "library", "market", "harbour", "museum", "bakery", "office",
           "stadium", "airport", "hospital", "beach"]


def _the(place):
    return place if place == "home" else "the " + place


@family("planning", 2)
def fastest_route(rng):
    names = rng.sample(_PLACES, rng.randint(5, 6))
    got = _route_draw(rng, names, 3, 30, False)
    if not got:
        return fastest_route(rng)
    roads, s, t = got
    text = _roads_text(rng, roads, "min", False)
    how = pick(rng, ["walk", "walk", "bike", "drive"])
    q = _r(rng, f"<What is the quickest way|What's the fastest route|How do I get fastest> from {_the(s)} to {_the(t)}<, and how "
                f"long does it take|, and how many minutes is it|>?")
    ask = pick(rng, [f"<Times to {how}|Minutes to {how}> between places in town, either way: {text}. {q}",
                     f"I want to get from {_the(s)} to {_the(t)} as fast as possible. The {how}s (both ways): {text}. Which way, "
                     "and how many minutes?",
                     f"{q} Here are the {how}ing times, which are the same both ways: {text}.",
                     f"<In my town|Around town>, these are the minutes to {how}, the same in each direction: {text}. {q}"])
    return _route_problem(rng, roads, False, s, t, "min", "time", ask,
                          ["Go {p}, which takes {c} minutes.", "The quickest way is {p}: {c} minutes.", "{p}, {c} minutes.",
                           "Take {p}; it takes {c} minutes.", "Fastest: {p}, {c} minutes in all.",
                           "Head {p}. That's {c} minutes.", "<Use|Follow> {p}, for {c} minutes.",
                           "It's {p}, {c} minutes door to door."],
                          ["Then go {p}: {c} minutes.", "Then the quickest is {p}, {c} minutes.",
                           "In that case {p}, {c} minutes.", "Now it's {p}: {c} minutes."])


@family("planning", 2)
def via_stop(rng):
    for _ in range(200):
        names = rng.sample(CITIES, rng.randint(5, 6))
        roads = _road_map(rng, names, 5, 60, True)
        s, stop, t = rng.sample(names, 3)
        a = _best_route(roads, True, s, stop)
        b = _best_route(roads, True, stop, t)
        direct = _best_route(roads, True, s, t)
        if a and b and direct and stop not in direct[0] and not set(a[0]) & set(b[0][1:]):
            break
    else:
        return via_stop(rng)
    head = f"let roads = [{', '.join(_vl([x, y]) for x, y, _ in roads)}]\nlet km = {_vl([w for _, _, w in roads])}\n"
    prog = head + (f'let a = cheapest_path(roads, km, "{s}", "{stop}")\nlet b = cheapest_path(roads, km, "{stop}", "{t}")\n'
                   "answer (to_stop: a, from_stop: b, km: path_cost(roads, km, a) + path_cost(roads, km, b))")
    text = _roads_text(rng, roads, "km", True)
    tot = a[1] + b[1]
    A_, B_ = " - ".join(a[0]), " - ".join(b[0])

    def nostop(r2):
        return Problem(
            ask=_sp(r2, [f"And if I didn't have to stop in {stop}?", f"How would I go without the stop in {stop}?",
                         f"What if I skip {stop}?", f"<Forget|Drop> the stop in {stop}: what's the shortest way then?",
                         f"And straight from {s} to {t}, no stop?"]),
            program=head + f'let r = cheapest_path(roads, km, "{s}", "{t}")\nanswer (path: r, km: path_cost(roads, km, r))',
            expect=f"(path: {_vl(direct[0])}, km: {direct[1]})",
            say=_sp(r2, [f"Then go {' - '.join(direct[0])}, {direct[1]} km.", f"Without the stop: {' - '.join(direct[0])}, {direct[1]} km.",
                         f"<Straight through|Directly>, it's {' - '.join(direct[0])}: {direct[1]} km."]))

    def extra(r2):
        return Problem(
            ask=_sp(r2, [f"How much longer is that than going without the stop?", f"How many extra km does the stop in {stop} cost?",
                         f"What does the detour through {stop} add?", f"How far out of my way is {stop}?",
                         f"Compared with driving straight, what does stopping in {stop} cost me?"]),
            program=prog.rsplit("\n", 1)[0] + f'\nlet r = cheapest_path(roads, km, "{s}", "{t}")\n'
                    "answer path_cost(roads, km, a) + path_cost(roads, km, b) - path_cost(roads, km, r)",
            expect=str(tot - direct[1]),
            say=_sp(r2, [f"The stop adds {tot - direct[1]} km.", f"{tot - direct[1]} km more.",
                         f"It costs {tot - direct[1]} km extra."]))

    ask = pick(rng, [f"One-way roads: {text}. I must drive from {s} to {t} and stop in {stop} on the way. What is the "
                     "shortest way, and how far is it?",
                     f"The roads only go one way: {text}. What's the shortest drive from {s} to {t} that passes through {stop}?",
                     f"I'm going from {s} to {t}, but I have to call in at {stop}. Roads (one way each): {text}. Which way is "
                     "shortest, and how many km?",
                     f"<Route with a stop|A drive with a stopover>: start in {s}, visit {stop}, end in {t}. The one-way roads are "
                     f"{text}. Shortest way?"])
    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)],
        program=prog, expect=f"(to_stop: {_vl(a[0])}, from_stop: {_vl(b[0])}, km: {tot})",
        say=_sp(rng, [f"Drive {A_}, then {B_}: {tot} km in all.", f"First {A_}, then on to {' - '.join(b[0][1:])}, {tot} km.",
                      f"Go {A_} to reach {stop}, then {B_}. That's {tot} km.", f"<To|Getting to> {stop}: {A_}. From there: {B_}. "
                      f"{tot} km in total.", f"The best way is {A_}, then {B_}, {tot} km.",
                      f"{A_} gets you to {stop}; then take {B_}. {tot} km.", f"Shortest: {A_} and on with {B_}, {tot} km in all.",
                      f"It's {tot} km: {A_}, then {B_}.", f"You'll drive {tot} km, going {A_} and then {B_}."]),
        follow=[nostop, extra],
    )


@family("planning", 2)
def round_trip(rng):
    while True:
        n = rng.choice([4, 4, 5])
        towns = rng.sample([c for c in CITIES if len(c) <= 6], n)
        d = {}
        for a, b in itertools.combinations(towns, 2):
            d[a, b] = d[b, a] = rng.randint(10, 90)
        home, rest = towns[0], towns[1:]

        def best(dd):
            tours = [[home, *p, home] for p in itertools.permutations(rest)]
            costs = [sum(dd[x, y] for x, y in zip(tr, tr[1:])) for tr in tours]
            m = min(costs)
            win = [tr for tr, c in zip(tours, costs) if c == m]
            return (win, m) if len(win) == 2 else None
        b = best(d)
        if b:
            break

    def prog(dd, last):
        km = "{" + ", ".join(f'"{a}": {{' + ", ".join(f'"{x}": {dd[a, x]}' for x in towns if x != a) + "}"
                             for a in towns) + "}"
        head = f'let km = {km}\nlet tours = [["{home}"] + p + ["{home}"] for p in permutations({_vl(rest)})]\n'
        leg = f"sum([get(get(km, get(t, i)), get(t, i + 1)) for i in 1..{n}])"
        if last == "find":
            return head + f"answer find t in tours\n  lowest {leg}"
        return head + f"answer min([{leg} for t in tours])"

    if len(prog(d, "find")) > 595:
        return round_trip(rng)
    pairs = pick(rng, ["; ", ", "]).join(_r(rng, pick(rng, [f"{a} to {b} {d[a, b]} km", f"{a} - {b}: {d[a, b]} km",
                                                            f"{d[a, b]} km between {a} and {b}"]))
                                         for a, b in itertools.combinations(towns, 2))

    def length(r2):
        return Problem(ask=_sp(r2, ["How long is that loop?", "How many km is the whole trip?", "What's the total distance?",
                                    "And how far is the round trip in all?", "How many km will I drive?",
                                    "What does the loop add up to?", "So how far is that, there and back?"]),
                       program=prog(d, "min"), expect=str(b[1]),
                       say=_sp(r2, [f"The loop is {b[1]} km.", f"{b[1]} km in all.", f"The whole trip is {b[1]} km.",
                                    f"It comes to {b[1]} km."]))

    def change(r2):
        for _ in range(20):
            x, y = r2.sample(towns, 2)
            w = max(5, d[x, y] + r2.choice([-1, 1]) * r2.randint(10, 40))
            d2 = dict(d)
            d2[x, y] = d2[y, x] = w
            b2 = best(d2)
            if b2 and b2[0] != b[0] and len(prog(d2, "find")) <= 600:
                L = " - ".join(b2[0][0])
                return Problem(
                    ask=_sp(r2, [f"And if {x} to {y} were {w} km?", f"What if the road between {x} and {y} were {w} km?",
                                 f"Suppose {x} - {y} is {w} km instead. Which loop then?",
                                 f"<Say|Imagine> the distance from {x} to {y} changes to {w} km. Best order now?"]),
                    program=prog(d2, "find"), expect="; ".join(f"t = {_vl(tr)}" for tr in b2[0]),
                    say=_sp(r2, [f"Then go {L}, or the same loop the other way round.",
                                 f"Then the shortest loop is {L}, or that loop backwards.",
                                 f"Now it's {L}; going round the other way is just as short."]))
        return length(r2)

    loop = " - ".join(b[0][0])
    R = _and(rest)
    ask = pick(rng, [
        f"I live in {home} and want to visit {R} once each and come back home. The distances (km, either way): {pairs}. "
        "<Which order gives the shortest round trip?|What is the shortest loop?>",
        f"Starting and ending in {home}, I must visit {R}. Distances: {pairs}. What is the shortest loop?",
        f"<A sales trip|A tour|A delivery run>: from {home}, through {R} (each once), and back to {home}. The road distances "
        f"are {pairs}. In which order should I go to drive the least?",
        f"What's the shortest round trip from {home} that visits {R} and returns? Distances, the same both ways: {pairs}."])
    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)],
        program=prog(d, "find"), expect="; ".join(f"t = {_vl(tr)}" for tr in b[0]),
        say=_sp(rng, [f"Go {loop}; the same loop the other way round is just as short.",
                      f"The shortest loop is {loop}, or that loop backwards.",
                      f"{loop} is shortest, and so is its reverse.", f"Drive {loop}. Going the other way round ties with it.",
                      f"<Best|Shortest> order: {loop}, or the reverse of it.", f"Take the loop {loop}, in either direction.",
                      f"Two loops tie: {loop} and the same one backwards.", f"Go round {loop}; reversed, it is just as short.",
                      f"Either way round, the loop {loop} is shortest."]),
        follow=[length, change],
    )


# ------------------------------------------------------------------------------------------------- planning: graphs

_TOWNS = CITIES


def _closure(edges, a):
    out, todo = {a}, [a]
    while todo:
        x = todo.pop()
        for u, v in edges:
            if u == x and v not in out:
                out.add(v)
                todo.append(v)
    return out


def _edge_list(edges):
    return "[" + ", ".join(_vl(e) for e in edges) + "]"


@family("planning", 2)
def reach(rng):
    """One-way links: can you get from A to B? (`reachable`)"""
    mode = pick(rng, ["flights", "ferries", "roads", "trains"])
    n = rng.randint(5, 7)
    towns = rng.sample(_TOWNS, n)
    edges = []
    for _ in range(rng.randint(n - 1, n + 2)):
        a, b = rng.sample(towns, 2)
        if (a, b) not in edges:
            edges.append((a, b))
    nodes = sorted({x for e in edges for x in e}, key=towns.index)
    if len(nodes) < 4:
        return reach(rng)
    s, t = rng.sample(nodes, 2)
    want = rng.random() < 0.5
    tries = [(x, y) for x in nodes for y in nodes if x != y and (y in _closure(edges, x)) == want]
    if tries:
        s, t = pick(rng, tries)
    ok = t in _closure(edges, s)
    ev = _edge_list(edges)
    one = {"flights": ["a flight from {a} to {b}", "{a} has a flight to {b}", "you can fly {a} to {b}"],
           "ferries": ["a ferry from {a} to {b}", "a ferry runs {a} to {b}", "{a} has a boat to {b}"],
           "roads": ["a one-way road from {a} to {b}", "a road runs one way from {a} to {b}", "{a} to {b}, one way"],
           "trains": ["a train from {a} to {b}", "a train runs {a} to {b}", "{a} has a direct train to {b}"]}[mode]
    links = "; ".join(_r(rng, _alts(one, a=a, b=b)) for a, b in edges)
    note = {"flights": "There are no return flights unless listed.", "ferries": "Each ferry only sails the way listed.",
            "roads": "Each road only goes the way listed.", "trains": "Each train only runs the way listed."}[mode]
    q = _r(rng, f"<Can I get from {s} to {t}|Is it possible to travel from {s} to {t}|Can someone in {s} reach {t}|"
                f"Is there a way from {s} to {t}>, <changing as often as needed|with any number of changes|directly or not>?")
    ask = pick(rng, [f"The {mode}: {links}. {note} {q}", f"{q} The {mode} are: {links}. {note}",
                     f"<Here are the|These are all the> {mode} there are: {links}. {note} {q}"])

    def back(r2):
        ok2 = s in _closure(edges, t)
        return Problem(ask=_sp(r2, [f"And from {t} back to {s}?", f"What about the other way, {t} to {s}?",
                                    f"Can I get back from {t} to {s}?", f"And the return trip, {t} to {s}?"]),
                       program=f'let links = {ev}\nanswer reachable(links, "{t}", "{s}")', expect="true" if ok2 else "false",
                       say=_sp(r2, [f"Yes, you can get from {t} to {s}." if ok2 else f"No, there's no way from {t} to {s}.",
                                    f"{'Yes' if ok2 else 'No'}: {t} {'does' if ok2 else 'does not'} lead back to {s}."]))

    def legs(r2):
        p = _bfs_path(edges, s, t)
        return Problem(ask=_sp(r2, [f"What's the fewest number of {mode} to get there?", f"How few {mode} can I take?",
                                    f"What route uses the fewest {mode}?", f"How do I get there with the fewest changes?"]),
                       program=f'let links = {ev}\nanswer shortest_path(links, "{s}", "{t}")', expect=_vl(p),
                       say=_sp(r2, [f"Go {' - '.join(p)}.", f"The fewest {mode}: {' - '.join(p)}.", f"<Take|Use> {' - '.join(p)}."]))

    def where(r2):
        rs = sorted(_closure(edges, s) - {s})
        return Problem(ask=_sp(r2, [f"Which places can I reach from {s} at all?", f"Where can someone from {s} get to?",
                                    f"List every place reachable from {s}."]),
                       program=f'let links = {ev}\nlet places = {_vl(nodes)}\n'
                               f'answer sort([p for p in places where p != "{s}" and reachable(links, "{s}", p)])',
                       expect=_vl(rs),
                       say=_sp(r2, [f"From {s} you can reach {_and(rs)}." if rs else f"Nowhere: nothing leaves {s}.",
                                    f"{_cap(_and(rs))}." if rs else "None."]))

    fl = [back, where] + ([legs] if ok and _bfs_unique(edges, s, t) else [])
    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)], program=f'let links = {ev}\nanswer reachable(links, "{s}", "{t}")',
        expect="true" if ok else "false",
        say=_sp(rng, [f"Yes, you can get from {s} to {t}." if ok else f"No, there is no way from {s} to {t}.",
                      f"{'Yes' if ok else 'No'}: {t} {'can' if ok else 'cannot'} be reached from {s}.",
                      f"{'Yes, it is possible' if ok else 'No, it is not possible'}, going only the way the {mode} run.",
                      f"{'It can be done' if ok else 'It cannot be done'}: {s} {'does' if ok else 'does not'} lead to {t}."]),
        follow=fl,
    )


def _bfs_path(edges, s, t):
    """Veri's shortest_path: breadth first, neighbours in the order of the edge list."""
    prev, q = {s: None}, deque([s])
    while q:
        x = q.popleft()
        if x == t:
            break
        for u, v in edges:
            if u == x and v not in prev:
                prev[v] = x
                q.append(v)
    if t not in prev:
        return []
    p = [t]
    while prev[p[-1]] is not None:
        p.append(prev[p[-1]])
    return p[::-1]


def _bfs_unique(edges, s, t):
    """True when exactly one path from s to t has the fewest edges."""
    dist, cnt, q = {s: 0}, {s: 1}, deque([s])
    while q:
        x = q.popleft()
        for u, v in edges:
            if u != x:
                continue
            if v not in dist:
                dist[v], cnt[v] = dist[x] + 1, cnt[x]
                q.append(v)
            elif dist[v] == dist[x] + 1:
                cnt[v] += cnt[x]
    return cnt.get(t, 0) == 1


def _components(nodes, edges):
    parent = {x: x for x in nodes}

    def f(x):
        while parent[x] != x:
            x = parent[x]
        return x
    for a, b in edges:
        parent[f(a)] = f(b)
    return len({f(x) for x in nodes})


@family("planning", 2)
def network(rng):
    """Cables or paths between places: is everything connected? (`connected`)"""
    kind = pick(rng, [("computers", "cable", ["PC" + str(i) for i in range(1, 8)]),
                      ("islands", "bridge", ["North", "South", "East", "West", "Rock", "Gull", "Pine"]),
                      ("rooms", "door", ["hall", "kitchen", "study", "attic", "cellar", "bedroom", "bathroom"]),
                      ("villages", "path", rng.sample(CITIES, 7))])
    what, link, pool = kind
    n = rng.randint(5, 7)
    nodes = rng.sample(pool, n)
    want = rng.random() < 0.5
    for _ in range(100):
        edges = []
        for _ in range(rng.randint(n - 2, n + 1)):
            a, b = sorted(rng.sample(nodes, 2), key=nodes.index)
            if (a, b) not in edges:
                edges.append((a, b))
        if (_components(nodes, edges) == 1) == want:
            break
    ok = _components(nodes, edges) == 1
    ev = _edge_list(edges)
    links = "; ".join(_r(rng, f"<{a} - {b}|{a} and {b}|between {a} and {b}>") for a, b in edges)
    q = _r(rng, f"<Is every one of the {what} connected to every other, directly or through others?|Can you get between any two "
                f"of the {what}?|Are all the {what} joined up into one network?|Is any {what[:-1]} cut off from the rest?>")
    neg = "cut off" in q
    ask = pick(rng, [f"There are {n} {what}: {_and(nodes)}. Each {link} joins two of them and works both ways. The {link}s: "
                     f"{links}. {q}",
                     f"{q} The {what} are {_and(nodes)}, and these {link}s join them (both ways): {links}.",
                     f"<My|Our> {what}: {_and(nodes)}. {_cap(link)}s, usable either way: {links}. {q}"])
    prog = f"let links = {ev}\nanswer {'not ' if neg else ''}connected(links, {_vl(nodes)})"
    val = (not ok) if neg else ok
    yes = ("Yes, every one can reach every other." if ok else "No, they are not all connected.")
    if neg:
        yes = "Yes, at least one is cut off from the rest." if not ok else "No, every one is connected to every other."

    def parts(r2):
        k = _components(nodes, edges)
        return Problem(ask=_sp(r2, ["How many separate groups are there?", f"Into how many separate groups do the {what} fall?",
                                    f"How many groups of {what} can't reach each other?", f"How many pieces does the network fall into?",
                                    f"Counting groups that are joined inside, how many are there?"]),
                       program=f"let links = {ev}\nlet places = {_vl(nodes)}\n"
                               f"answer length(unique([sort([y for y in places where y = x or reachable(links + "
                               f"[reverse(e) for e in links], x, y)]) for x in places]))",
                       expect=str(k), say=_sp(r2, [f"{plural(k, 'group')}.", f"They fall into {plural(k, 'group')}.",
                                                   f"There {'is' if k == 1 else 'are'} {plural(k, 'separate group')}."]))

    def cut(r2):
        i = r2.randrange(len(edges))
        e2 = edges[:i] + edges[i + 1:]
        ok2 = _components(nodes, e2) == 1
        a, b = edges[i]
        return Problem(ask=_sp(r2, [f"And if the {link} between {a} and {b} were gone?", f"What if the {a} - {b} {link} broke?",
                                    f"Suppose there were no {link} between {a} and {b}. Still all connected?",
                                    f"<Take away|Remove> the {link} joining {a} and {b}: is everything still joined?",
                                    f"Would losing the {a} - {b} {link} cut anything off?"]),
                       program=f"let links = {_edge_list(e2)}\nanswer connected(links, {_vl(nodes)})",
                       expect="true" if ok2 else "false",
                       say=_sp(r2, ["Then they would all still be connected." if ok2 else "Then they would not all be connected.",
                                    f"{'Yes' if ok2 else 'No'}: without it {'everything is still joined' if ok2 else 'something is cut off'}."]))

    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)], program=prog, expect="true" if val else "false",
        say=_sp(rng, [yes, ("All of them are joined into one network." if ok else "Some of them can't reach the others."),
                      ("Every pair is linked, directly or through others." if ok else "Not every pair is linked; the network falls apart."),
                      ("The answer is " + ("yes" if val else "no") + ": " + ("it is all one network." if ok else "they are not all connected."))]),
        follow=[parts, cut],
    )


_JOBS = [
    ["shop", "chop", "boil water", "make sauce", "cook pasta", "set the table", "serve", "wash up"],
    ["design", "write code", "write tests", "lint", "build", "review", "test", "ship"],
    ["pack", "book a van", "clean", "load", "drive", "unload", "unpack", "hang pictures"],
    ["buy seeds", "dig", "weed", "plant", "water", "mulch", "build a fence", "harvest"],
    ["send invites", "book a room", "buy food", "decorate", "cook", "set up music", "party", "clean up"],
]


def _layers(edges, nodes=()):
    """Veri's dependency_layers: jobs registered in the order they first appear; each layer is released in the
    order the previous layer's jobs, edge by edge in the order given, free their last prerequisite."""
    order, pre, out = [], {}, {}
    for x in list(nodes) + [x for e in edges for x in e]:
        if x not in pre:
            order.append(x)
            pre[x], out[x] = 0, []
    for a, b in edges:
        pre[b] += 1
        out[a].append(b)
    layer, res = [x for x in order if pre[x] == 0], []
    while layer:
        res.append(layer)
        nxt = []
        for x in layer:
            for y in out[x]:
                pre[y] -= 1
                if pre[y] == 0:
                    nxt.append(y)
        layer = nxt
    return res


def _rules_text(rng, edges):
    one = ["{a} before {b}", "{b} after {a}", "{a} comes before {b}", "first {a}, then {b}", "{a} must be done before {b}"]
    k = rng.random()
    parts = [_r(rng, _alts(one, a=a, b=b)) for a, b in edges]
    return "; ".join(parts) if k < 0.7 else ", ".join(parts)


def _dag(rng, lo=5, hi=7, p=0.3, maxe=9):
    while True:
        scene = pick(rng, _JOBS)
        chosen = set(rng.sample(scene, rng.randint(lo, hi)))
        jobs = [j for j in scene if j in chosen]
        edges = [(a, b) for i, a in enumerate(jobs) for b in jobs[i + 1:] if rng.random() < p]
        if {x for e in edges for x in e} == set(jobs) and len(edges) <= maxe:
            rng.shuffle(edges)
            return jobs, edges


def _ancestors(edges, x):
    anc, todo = set(), [x]
    while todo:
        y = todo.pop()
        for a, b in edges:
            if b == y and a not in anc:
                anc.add(a)
                todo.append(a)
    return sorted(anc)


@family("planning", 2)
def job_layers(rng):
    jobs, edges = _dag(rng)
    lay = _layers(edges)
    ev = _edge_list(edges)
    rules = _rules_text(rng, edges)
    steps = "first " + ", then ".join(_and(l) + (" together" if len(l) > 1 else "") for l in lay)

    def rounds(r2):
        return Problem(ask=_sp(r2, ["How many rounds is that?", "So how many rounds does it take at least?",
                                    "What's the smallest number of rounds?", "How many rounds in all?"]),
                       program=f"answer length(dependency_layers({ev}))", expect=str(len(lay)),
                       say=_sp(r2, [f"It takes {plural(len(lay), 'round')}.", f"{plural(len(lay), 'round')}.",
                                    f"At least {plural(len(lay), 'round')}."]))

    def before(r2):
        x = pick(r2, sorted({b for _, b in edges}))
        anc = _ancestors(edges, x)
        return Problem(ask=_sp(r2, [f"What has to be done before {x}?", f"Which jobs have to come before {x}, directly or not?",
                                    f"Before I can {x}, what must be finished?", f"What does {x} depend on, all the way back?"]),
                       program=f'answer sort(dependencies({ev}, "{x}"))', expect=_vl(anc),
                       say=_sp(r2, [f"Before {x}: {_and(anc)}.", f"{_cap(_and(anc))} must be done before {x}.",
                                    f"{x} needs {_and(anc)} first."]))

    return Problem(
        ask=[spin(rng, pick(rng, [
            f"I have these jobs: {_and(jobs)}. Rules: {rules}. If every job takes one round and I have enough "
            "helpers, which jobs can be done at the same time, round by round?",
            f"Jobs: {_and(jobs)}. Order rules: {rules}. With enough helpers and each job taking one round, how do the "
            "jobs group into rounds?",
            f"<We|My friends and I> have to {_and(jobs)}, with these rules: {rules}. Every job takes one round, and there "
            "are plenty of people. What can happen in each round?"]))],
        program=f"answer dependency_layers({ev})", expect="[" + ", ".join(_vl(l) for l in lay) + "]",
        say=_sp(rng, [_cap(steps) + ".", f"Do it in rounds: {steps}.", f"Round by round: {steps}.", f"<So|The plan:> {steps}."]),
        follow=[rounds, before],
    )


@family("planning", 2)
def job_order(rng):
    """A valid order for one worker (`topological_sort`)."""
    jobs, edges = _dag(rng)
    order = [x for l in _layers(edges) for x in l]
    ev = _edge_list(edges)
    rules = _rules_text(rng, edges)
    who = pick(rng, ["I", "I", "Sam", "Mia", "the crew"])
    ask = pick(rng, [
        f"{_cap(who)} must {_and(jobs)}, one job at a time. Rules: {rules}. In what order can the jobs be done?",
        f"Give me an order for these jobs, one after another: {_and(jobs)}. The rules: {rules}.",
        f"Jobs: {_and(jobs)}. {_cap(rules)}. Doing one job at a time, what is a workable order?",
        f"What order works for {_and(jobs)}, if {rules}? Only one job can happen at once."])

    def needs(r2):
        x = pick(r2, sorted({b for _, b in edges}))
        anc = _ancestors(edges, x)
        return Problem(ask=_sp(r2, [f"What has to be done before {x}?", f"Which jobs must come before {x}, directly or not?",
                                    f"Everything {x} depends on?"]),
                       program=f'answer sort(dependencies({ev}, "{x}"))', expect=_vl(anc),
                       say=_sp(r2, [f"Before {x}: {_and(anc)}.", f"{_cap(_and(anc))} must come before {x}."]))

    def can(r2):
        a, b = r2.sample(jobs, 2)
        must = a in _ancestors(edges, b)
        return Problem(ask=_sp(r2, [f"Does {a} have to happen before {b}?", f"Must {a} come before {b}?",
                                    f"Is {a} needed, directly or not, before {b}?"]),
                       program=f'answer reachable({ev}, "{a}", "{b}")', expect="true" if must else "false",
                       say=_sp(r2, [f"Yes, {a} must come before {b}." if must else f"No, {a} doesn't have to come before {b}.",
                                    f"{'Yes' if must else 'No'}: the rules {'do' if must else 'do not'} put {a} before {b}."]))

    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)], program=f"answer topological_sort({ev})", expect=_vl(order),
        say=_sp(rng, [f"One order that works: {', '.join(order)}.", f"Do them in this order: {', '.join(order)}.",
                      f"{_cap(', then '.join(order))}.", f"<Try|Use> {', '.join(order)}; every rule is kept.",
                      f"This order keeps every rule: {', '.join(order)}."]),
        follow=[needs, can],
    )


@family("planning", 2)
def loop_check(rng):
    """Do the rules contain a loop? (`has_cycle`)"""
    jobs, edges = _dag(rng, 4, 6, 0.35, 8)
    cyc = rng.random() < 0.5
    if cyc:
        a, b = pick(rng, edges)
        anc = _ancestors(edges, a)
        x = pick(rng, anc + [a]) if anc and rng.random() < 0.6 else a
        edges = edges + [(b, x)]
        rng.shuffle(edges)
    ev = _edge_list(edges)
    rules = _rules_text(rng, edges)
    ask = pick(rng, [f"These are the rules for our jobs: {rules}. Can every rule be kept, or do they go round in a circle?",
                     f"Rules: {rules}. Is there a loop in these rules, so that no order could keep them all?",
                     f"Can the jobs {_and(jobs)} be put in an order that keeps all of these rules: {rules}?",
                     f"I wrote down some rules: {rules}. Do any of them chase each other round in a loop?"])
    can_q = "Can the jobs" in ask or "Can every rule" in ask
    val = (not cyc) if can_q else cyc
    prog = f"answer {'not ' if can_q else ''}has_cycle({ev})"

    def fix(r2):
        for i in r2.sample(range(len(edges)), len(edges)):
            e2 = edges[:i] + edges[i + 1:]
            if not _has_cycle(e2):
                a, b = edges[i]
                order = [x for l in _layers(e2) for x in l]
                return Problem(ask=_sp(r2, [f"And if we dropped the rule that {a} comes before {b}? Give me an order then.",
                                            f"Without the rule {a} before {b}, what order works?"]),
                               program=f"answer topological_sort({_edge_list(e2)})", expect=_vl(order),
                               say=_sp(r2, [f"Then this order works: {', '.join(order)}.", f"Then: {', '.join(order)}."]))
        return order_f(r2)

    def order_f(r2):
        order = [x for l in _layers(edges) for x in l]
        return Problem(ask=_sp(r2, ["Then what order works?", "So give me an order that keeps them.",
                                    "What's one order that keeps every rule?"]),
                       program=f"answer topological_sort({ev})", expect=_vl(order),
                       say=_sp(r2, [f"This order works: {', '.join(order)}.", f"{_cap(', then '.join(order))}."]))

    yes_loop = ["The rules go round in a loop, so no order keeps them all.",
                "There is a loop: some jobs would each have to come before the others.",
                "The rules contradict each other: they contain a circle.", "They can't all be kept, because the rules loop back on themselves.",
                "A loop runs through the rules, so there is no valid order.", "The rules are circular; no order works."]
    no_loop = ["There's no loop: the rules can all be kept.", "There is no circle in the rules, so an order exists.",
               "The rules are fine: some order keeps every one.", "They can all be kept, since nothing loops back.",
               "The rules never go round in a circle, so they can be followed.", "No circle: every rule can be kept at once."]
    says = yes_loop if cyc else no_loop
    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)], program=prog, expect="true" if val else "false", say=_sp(rng, says),
        follow=[fix] if cyc else [order_f],
    )


def _has_cycle(edges):
    nodes = {x for e in edges for x in e}
    return sum(len(l) for l in _layers(edges)) < len(nodes)


@family("planning", 2)
def project_time(rng):
    """Jobs with durations and prerequisites, unlimited helpers: how long is the project? (the longest chain)"""
    jobs, edges = _dag(rng, 4, 6, 0.35, 8)
    unit = pick(rng, ["days", "hours", "weeks"])
    dur = {j: rng.randint(1, 6) for j in jobs}
    memo = {}

    def done(j):
        if j not in memo:
            memo[j] = dur[j] + max([0] + [done(a) for a, b in edges if b == j])
        return memo[j]
    total = max(done(j) for j in jobs)
    ev = _edge_list(edges)
    mp = "{" + ", ".join(f'"{j}": {dur[j]}' for j in jobs) + "}"
    prog = (f"let dur = {mp}\nlet needs = {ev}\n"
            "define done(j: Text, t: Map of Text to Int, e: List of List of Text) gives Int =\n"
            "  get(t, j) + max([0] + [done(first(x), t, e) for x in e where last(x) = j])\n")
    sing = unit[:-1]
    durs = ", ".join(_r(rng, f"<{j} {plural(dur[j], sing)}|{j} takes {plural(dur[j], sing)}>") for j in jobs)
    rules = _rules_text(rng, edges)
    ask = pick(rng, [
        f"A project has these jobs: {durs}. Rules: {rules}. A job starts only when the jobs it needs are done, and there are "
        "enough people to do any number of jobs at once. How long does the whole project take?",
        f"How many {unit} will this take at the least? Jobs and their times: {durs}. Order rules: {rules}. Jobs that don't "
        "depend on each other can run side by side.",
        f"Jobs: {durs}. {_cap(rules)}. With as many helpers as we like, what is the shortest time to finish everything?"])

    def one(r2):
        j = pick(r2, [x for x in jobs if any(b == x for _, b in edges)])
        return Problem(ask=_sp(r2, [f"When is {j} finished, at the earliest?", f"How soon can {j} be done?",
                                    f"What's the earliest that {j} can be finished?"]),
                       program=prog + f'answer done("{j}", dur, needs)', expect=str(done(j)),
                       say=_sp(r2, [f"{j} can be done after {plural(done(j), sing)}.", f"After {plural(done(j), sing)}.",
                                    f"At the earliest, {plural(done(j), sing)} in."]))

    def faster(r2):
        j = pick(r2, jobs)
        if dur[j] == 1:
            return one(r2)
        d2 = dict(dur)
        d2[j] = r2.randint(1, dur[j] - 1)
        memo2 = {}

        def done2(x):
            if x not in memo2:
                memo2[x] = d2[x] + max([0] + [done2(a) for a, b in edges if b == x])
            return memo2[x]
        t2 = max(done2(x) for x in jobs)
        mp2 = "{" + ", ".join(f'"{x}": {d2[x]}' for x in jobs) + "}"
        return Problem(ask=_sp(r2, [f"And if {j} took only {plural(d2[j], sing)}?", f"What if we got {j} down to {plural(d2[j], sing)}?",
                                    f"Suppose {j} takes {plural(d2[j], sing)} instead. How long then?"]),
                       program=prog.replace(f"let dur = {mp}", f"let dur = {mp2}") + "answer max([done(j, dur, needs) for j in keys(dur)])",
                       expect=str(t2), say=_sp(r2, [f"Then it takes {plural(t2, sing)}.", f"{plural(t2, sing)}.",
                                                    f"Then the project takes {plural(t2, sing)}."]))

    full = prog + "answer max([done(j, dur, needs) for j in keys(dur)])"
    if len(full) > 600:
        return project_time(rng)
    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)], program=full, expect=str(total),
        say=_sp(rng, [f"The project takes {plural(total, sing)}.", f"{plural(total, sing)} at the least.",
                      f"It can be done in {plural(total, sing)}.", f"The longest chain of jobs sets it: {plural(total, sing)}.",
                      f"<Everything|All of it> is finished after {plural(total, sing)}.",
                      f"The whole project needs {plural(total, sing)}.", f"With enough helpers it's done in {plural(total, sing)}.",
                      f"{plural(total, sing)}: that's the longest chain of jobs."]),
        follow=[one, faster],
    )


# ------------------------------------------------------------------------------------------------- planning: choosing

_ITEMS = ["tent", "stove", "food", "water", "rope", "camera", "map", "jacket", "torch", "blanket", "radio", "book"]


def _knap(kg, worth, cap):
    """The one best set of items within the limit (in alphabetical order), and its worth; None on a tie."""
    names = sorted(kg)
    best, ties = None, 0
    for r in range(len(names) + 1):
        for sub in itertools.combinations(names, r):
            if sum(kg[x] for x in sub) <= cap:
                v = sum(worth[x] for x in sub)
                if best is None or v > best[1]:
                    best, ties = (list(sub), v), 1
                elif v == best[1]:
                    ties += 1
    return best if ties == 1 else None


@family("planning", 2)
def knapsack(rng):
    while True:
        items = rng.sample(_ITEMS, rng.randint(4, 6))
        kg = {x: rng.randint(1, 6) for x in items}
        worth = {x: rng.randint(2, 15) for x in items}
        cap = rng.randint(max(kg.values()), sum(kg.values()) - 1)
        b = _knap(kg, worth, cap)
        if b and b[0]:
            break
    pts = pick(rng, ["points", "dollars"])
    mk = lambda m: "{" + ", ".join(f'"{x}": {m[x]}' for x in items) + "}"
    head = f"let kg = {mk(kg)}\nlet worth = {mk(worth)}\n"
    find = ("find bag in subsets(keys(kg))\n  where sum([get(kg, x) for x in bag]) <= {cap}\n"
            "  highest sum([get(worth, x) for x in bag])")
    form = pick(rng, ["{x} {k} kg, worth {w} {p}", "{x}: {k} kg, {w} {p}", "the {x} ({k} kg, {w} {p})",
                      "{x} weighing {k} kg and worth {w} {p}"])
    desc = pick(rng, ["; ", ", "]).join(form.format(x=x, k=kg[x], w=worth[x], p=pts) for x in items)
    bag = pick(rng, ["backpack", "bag", "suitcase", "kayak"])

    def the(xs):
        return _and(["the " + x for x in xs])

    def value(r2):
        return Problem(ask=_sp(r2, [f"How many {pts} is that worth?", "And what is that load worth?", f"What's the total in {pts}?",
                                    "How much is that worth in all?"]),
                       program=head + f"let best = {find.format(cap=cap)}\nanswer sum([get(worth, x) for x in first(best).bag])",
                       expect=str(b[1]), say=_sp(r2, [f"It is worth {b[1]} {pts}.", f"{b[1]} {pts}.", f"That load is worth {b[1]} {pts}."]))

    def limit(r2):
        caps = [c for c in range(max(kg.values()), sum(kg.values())) if c != cap and _knap(kg, worth, c)]
        if not caps:
            return value(r2)
        c = pick(r2, caps)
        b2 = _knap(kg, worth, c)
        return Problem(ask=_sp(r2, [f"What if the limit is {c} kg?", f"And with {c} kg allowed?",
                                    f"Suppose I could carry {c} kg instead. What then?", f"And for {an(c)} {c} kg limit?"]),
                       program=head + "answer " + find.format(cap=c), expect=f"bag = {_vl(b2[0])}",
                       say=_sp(r2, [f"Then take {the(b2[0])}.", f"With {c} kg: {the(b2[0])}.", f"<Pack|Bring> {the(b2[0])}."]))

    def without(r2):
        x = pick(r2, b[0])
        rest = [y for y in items if y != x]
        b2 = _knap({y: kg[y] for y in rest}, {y: worth[y] for y in rest}, cap)
        if not b2 or not b2[0]:
            return value(r2)
        h2 = f"let kg = {{{', '.join(f'{chr(34)}{y}{chr(34)}: {kg[y]}' for y in rest)}}}\nlet worth = {{{', '.join(f'{chr(34)}{y}{chr(34)}: {worth[y]}' for y in rest)}}}\n"
        return Problem(ask=_sp(r2, [f"And if I left the {x} at home?", f"What if the {x} isn't available?",
                                    f"Without the {x}, what should I take?"]),
                       program=h2 + "answer " + find.format(cap=cap), expect=f"bag = {_vl(b2[0])}",
                       say=_sp(r2, [f"Then take {the(b2[0])}.", f"Without the {x}: {the(b2[0])}."]))

    ask = pick(rng, [
        f"I can carry at most {cap} kg. The things I could take: {desc}. What should I take to get the most {pts} without "
        f"going over {cap} kg?",
        f"Which of these fit in {an(cap)} {cap} kg limit for the highest total worth? {_cap(desc)}.",
        f"My {bag} takes {cap} kg at most. Choices: {desc}. Which items give the most {pts}?",
        f"<Packing|Packing problem>: {desc}. The limit is {cap} kg. What's the most valuable load?"])
    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)],
        program=head + "answer " + find.format(cap=cap), expect=f"bag = {_vl(b[0])}",
        say=_sp(rng, [f"Take {the(b[0])}.", f"The best choice is {the(b[0])}.", f"<Pack|Bring> {the(b[0])}.",
                      f"{_cap(the(b[0]))} give the most {pts} within {cap} kg.", f"Go with {the(b[0])}."]),
        follow=[limit, value, without],
    )


_CHORES = ["dishes", "laundry", "ironing", "cooking", "vacuuming", "dusting", "shopping", "windows", "mopping", "bins"]


def _assign(mins, vs, ch):
    best, ties = None, 0
    for p in itertools.permutations(ch):
        c = sum(mins[v][x] for v, x in zip(vs, p))
        if best is None or c < best[1]:
            best, ties = (p, c), 1
        elif c == best[1]:
            ties += 1
    return best if ties == 1 else None


@family("planning", 2)
def chores(rng):
    while True:
        n = rng.choice([3, 3, 4])
        names = people(rng, n)
        vs = [ident(p) for p in names]
        ch = rng.sample(_CHORES, n)
        mins = {v: {x: rng.randint(5, 40) for x in ch} for v in vs}
        b = _assign(mins, vs, ch)
        if b:
            break

    def prog(m, total=False):
        mp = "{" + ", ".join(f'"{v}": {{' + ", ".join(f'"{x}": {m[v][x]}' for x in ch) + "}" for v in vs) + "}"
        cost = " + ".join(f'get(get(mins, "{v}"), {v})' for v in vs)
        f = f"find {', '.join(vs)} in {_vl(ch)}\n  where distinct({', '.join(vs)})\n  lowest {cost}"
        if total:
            return (f"let mins = {mp}\nlet best = first({f})\nanswer "
                    + " + ".join(f'get(get(mins, "{v}"), best.{v})' for v in vs))
        return f"let mins = {mp}\nanswer {f}"

    if len(prog(mins)) > 600:
        return chores(rng)
    row = pick(rng, ["{x} {m} min", "{x}: {m} minutes", "the {x} in {m} min"])
    table = " ".join(f"{p}: " + ", ".join(row.format(x=x, m=mins[v][x]) for x in ch) + "." for p, v in zip(names, vs))
    exp = lambda bb: ", ".join(f'{v} = "{x}"' for v, x in zip(vs, bb[0]))

    def sol(r, bb):
        return _and([_r(r, f"<{p} does the {x}|{p} takes the {x}|{p} gets the {x}>") for p, x in zip(names, bb[0])])

    def total(r2):
        return Problem(ask=_sp(r2, ["How many minutes is that in total?", "And the total time?", "How long does that take altogether?",
                                    "What's the combined time?", "How many minutes do they spend in all?",
                                    "Add it up: how long is that?"]),
                       program=prog(mins, True), expect=str(b[1]),
                       say=_sp(r2, [f"{b[1]} minutes in total.", f"Together that's {b[1]} minutes.", f"It adds up to {b[1]} minutes."]))

    def change(r2):
        for _ in range(30):
            v, x = pick(r2, vs), pick(r2, ch)
            w = max(2, mins[v][x] + r2.choice([-1, 1]) * r2.randint(3, 15))
            m2 = {a: dict(mins[a]) for a in vs}
            m2[v][x] = w
            b2 = _assign(m2, vs, ch)
            if b2 and w != mins[v][x] and len(prog(m2)) <= 600:
                p = names[vs.index(v)]
                return Problem(ask=_sp(r2, [f"What if {p} took {w} minutes for the {x}?", f"And if the {x} took {p} {w} minutes?",
                                            f"Suppose {p} needs {w} minutes for the {x}. Who does what then?",
                                            f"{p} is {'faster' if w < mins[v][x] else 'slower'} at the {x} now: {w} minutes. New plan?",
                                            f"And with {p} at {w} minutes for the {x}?"]),
                               program=prog(m2), expect=exp(b2),
                               say=_sp(r2, [f"Then {sol(r2, b2)}.", f"In that case {sol(r2, b2)}."]))
        return total(r2)

    follows = ([total] if len(prog(mins, True)) <= 600 else []) + [change]
    NN, CC = _and(names), _and(ch)
    ask = pick(rng, [
        f"{NN} share {n} chores (the {CC}), one each. Minutes each would take: {table} Who should do which chore so the "
        "total time is as small as possible?",
        f"Give each of {NN} one chore, the {CC}, so the minutes add up to the least. {table}",
        f"<House rota|Chore rota>: {NN}, one chore each from the {CC}. How long each would take: {table} Which split "
        "finishes in the least total time?",
        f"Who should do which job? The jobs are the {CC}; the people {NN}, one job each. {table} Keep the total minutes lowest."])
    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)], program=prog(mins), expect=exp(b),
        say=_sp(rng, [_cap(sol(rng, b)) + ".", f"The quickest split: {sol(rng, b)}.", f"<Best|Fastest> rota: {sol(rng, b)}.",
                      f"{_cap(sol(rng, b))}; that gives the least total time.", f"Have it so {sol(rng, b)}."]),
        follow=follows,
    )


def _boxes_needed(kg, cap):
    best = len(kg)
    order = sorted(kg, reverse=True)

    def go(i, loads):
        nonlocal best
        if len(loads) >= best:
            return
        if i == len(order):
            best = len(loads)
            return
        for j in range(len(loads)):
            if loads[j] + order[i] <= cap:
                loads[j] += order[i]
                go(i + 1, loads)
                loads[j] -= order[i]
        loads.append(order[i])
        go(i + 1, loads)
        loads.pop()
    go(0, [])
    return best


# ------------------------------------------------------------------------------------------------- planning: moves

def _press_moves(spec):
    """(label, step in Python, step in Veri) for each button."""
    out = []
    for kind, k in spec:
        if kind == "add":
            out.append((f"add {k}", lambda n, k=k: n + k, f"s.n + {k}"))
        elif kind == "sub":
            out.append((f"subtract {k}", lambda n, k=k: n - k, f"s.n - {k}"))
        else:
            out.append(("double" if k == 2 else f"times {k}", lambda n, k=k: n * k, f"{k} * s.n"))
    return out


def _presses(start, target, spec, costs=None):
    """(moves, cost) of the one best sequence of presses, or None when there is no single best one."""
    ms = _press_moves(spec)
    bound = lambda n: -3 <= n <= 3 * target + 3
    if costs is None:
        d, cnt = _shortest_count(start, lambda n: [(m[0], m[1](n)) for m in ms], lambda n: n == target, bound)
        if d is None or cnt != 1 or d > 9:
            return None
        path = _veri_search(("", start), lambda s: [(m[0], m[1](s[1])) for m in ms], lambda s: s[1] == target)
        return [s[0] for s in path[1:]], None
    dist, cnt, prev = {start: 0}, {start: 1}, {start: None}
    heap, done = [(0, start)], set()
    while heap:
        c, n = heapq.heappop(heap)
        if n in done:
            continue
        done.add(n)
        if n == target:
            break
        for (lab, f, _), w in zip(ms, costs):
            y = f(n)
            if not bound(y) or y in done:
                continue
            if y not in dist or c + w < dist[y]:
                dist[y], cnt[y], prev[y] = c + w, cnt[n], (n, lab)
                heapq.heappush(heap, (c + w, y))
            elif c + w == dist[y]:
                cnt[y] += cnt[n]
    if target not in done or cnt[target] != 1:
        return None
    seq, n = [], target
    while prev[n]:
        n, lab = prev[n]
        seq.append(lab)
    return seq[::-1], dist[target]


def _runs(ms):
    """"add 1 three times, double twice, then add 1"."""
    out, i = [], 0
    while i < len(ms):
        j = i
        while j < len(ms) and ms[j] == ms[i]:
            j += 1
        out.append(ms[i] + ("" if j - i == 1 else " " + NUMWORD[j - i]))
        i = j
    return _say_moves(out)


@family("planning", 2)
def buttons(rng):
    while True:
        start = rng.randint(0, 5)
        spec = pick(rng, [[("add", rng.randint(1, 3)), ("times", 2)], [("add", 1), ("times", 3)],
                          [("add", rng.randint(2, 5)), ("times", 2), ("sub", 1)], [("add", 1), ("times", 2), ("times", 3)]])
        costs = [rng.randint(1, 5) for _ in spec] if rng.random() < 0.4 else None
        target = rng.randint(max(start + 5, 10), 70)
        r = _presses(start, target, spec, costs)
        if r and 3 <= len(r[0]) <= 9:
            break
    ms = _press_moves(spec)

    def prog(tg, tail=None):
        if costs:
            lines = [f'  (did: "{m[0]}", n: {m[2]}, cost: s.cost + {c})' for m, c in zip(ms, costs)]
            head = f'let path = search s from (did: "", n: {start}, cost: 0) until s.n = {tg} lowest s.cost: [\n'
            ans = tail or 'answer (cost: last(path).cost, presses: [s.did for s in path where s.did != ""])'
        else:
            lines = [f'  (did: "{m[0]}", n: {m[2]})' for m in ms]
            head = f'let path = search s from (did: "", n: {start}) until s.n = {tg}: [\n'
            ans = tail or 'answer [s.did for s in path where s.did != ""]'
        return head + ",\n".join(lines) + "\n]\n" + ans

    def exp(res):
        return f"(cost: {res[1]}, presses: {_vl(res[0])})" if costs else _vl(res[0])

    def tell(res):
        return _runs(res[0]) + (f", for a cost of {res[1]}" if costs else "")

    dev = pick(rng, ["counter", "counter", "calculator", "machine", "display"])
    names = _and([f'"{m[0]}"' + (f" (costs {c})" if costs else "") for m, c in zip(ms, costs or [0] * len(ms))])
    goal = (_r(rng, "<for the least total cost|as cheaply as possible|with the lowest total cost>") if costs else
            _r(rng, "<in the fewest presses|with as few presses as possible|in as few steps as possible>"))

    def count(r2):
        return Problem(ask=_sp(r2, ["How many presses is that?", "How many button presses in all?", "So how many presses?",
                                    "Count the presses for me.", "And that's how many presses?"]),
                       program=prog(target, "answer length(path) - 1"), expect=str(len(r[0])),
                       say=_sp(r2, [f"{plural(len(r[0]), 'press', 'presses')}.", f"That's {plural(len(r[0]), 'press', 'presses')}.",
                                    f"It takes {plural(len(r[0]), 'press', 'presses')}."]))

    def other(r2):
        for _ in range(30):
            tg = r2.randint(max(start + 5, 10), 70)
            r3 = _presses(start, tg, spec, costs)
            if tg != target and r3 and 2 <= len(r3[0]) <= 9:
                return Problem(ask=_sp(r2, [f"And to reach {tg}?", f"What about getting to {tg}?", f"And if the target were {tg}?",
                                            f"Now get it to {tg}.", f"Same buttons, target {tg}?"]), program=prog(tg),
                               expect=exp(r3), say=_sp(r2, [f"Press {tell(r3)}.", f"For {tg}: {tell(r3)}.", f"Then {tell(r3)}."]))
        return count(r2)

    ask = pick(rng, [f"{an(dev).capitalize()} {dev} shows {start}. The buttons are {names}. How do I get it to {target} {goal}?",
                     f"Starting from {start}, with buttons {names}, what presses reach {target} {goal}?",
                     f"My {dev} reads {start} and has these buttons: {names}. I want {target}, {goal}. Which presses?",
                     f"How do I turn {start} into {target} {goal}? The {dev}'s buttons: {names}.",
                     f"<Button puzzle|Puzzle>: the {dev} is at {start}, the buttons are {names}. Reach {target} {goal}."])
    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)], program=prog(target), expect=exp(r),
        say=_sp(rng, [f"Press {tell(r)}.", f"{_cap(tell(r))}.", f"<Do this|Here's how>: {tell(r)}.", f"The best way: {tell(r)}.",
                      f"From {start}: {tell(r)}.", f"<Go|Press> {tell(r)}, and you're at {target}."]),
        follow=[count, other],
    )


_PEGS = [["left", "middle", "right"], ["A", "B", "C"], ["first", "second", "third"], ["red", "green", "blue"]]
_DISKS = [["small", "medium", "large"], ["tiny", "medium", "huge"]]


def _hanoi(n, a, b, c, out):
    """Move n disks from a to c by way of b: (disk, peg) for each move, disk 1 the smallest."""
    if n:
        _hanoi(n - 1, a, c, b, out)
        out.append((n, c))
        _hanoi(n - 1, b, a, c, out)


def _hanoi_count(rng, k, follow_up=False):
    asks = ([f"And with {k} disks?", f"What about {k} disks?", f"How many for {k} disks, then?",
             f"And if the tower had {k} disks?"] if follow_up else
            [f"In the Tower of Hanoi, what is the least number of moves to move {k} disks from one peg to another, one disk "
             "at a time, never putting a bigger disk on a smaller one?",
             f"How many moves does {_a(k)}-disk Tower of Hanoi take at least? (One disk per move, never a bigger disk on a smaller one.)",
             f"A Tower of Hanoi has {k} disks on one peg and two empty pegs. Moving one disk at a time and never putting a larger "
             "disk on a smaller one, how few moves can move the whole tower?",
             f"What's the minimum number of moves for the Tower of Hanoi with {k} disks?",
             f"{k} disks, three pegs, Tower of Hanoi rules: what is the fewest moves to move the stack?"])
    v = 2 ** k - 1
    return Problem(ask=_sp(rng, asks),
                   program=f"define moves(n: Int) gives Int = if n = 0 then 0 else 2 * moves(n - 1) + 1\nanswer moves({k})",
                   expect=str(v),
                   say=_sp(rng, [f"At least {v} moves.", f"It takes {v} moves at the least.", f"{v} moves.",
                                 f"The minimum is {v} moves.", f"You need {v} moves."]))


@family("planning", 2)
def hanoi(rng):
    if rng.random() < 0.3:
        k = rng.randint(3, 20)
        p = _hanoi_count(rng, k)
        p.follow = [lambda r2: _hanoi_count(r2, pick(r2, [x for x in range(3, 25) if x != k]), True)]
        return p
    disks = pick(rng, _DISKS)
    pegs = pick(rng, _PEGS)
    src, dst = rng.sample([1, 2, 3], 2)
    mv = []
    _hanoi(3, src, 6 - src - dst, dst, mv)
    moves = [f"{disks[d - 1]} to {pegs[p - 1]}" for d, p in mv]

    def prog(a, b):
        return (f"let disks = {_vl(disks)}\nlet pegs = {_vl(pegs)}\n"
                f'let path = search t from (did: "", s: [{a}, {a}, {a}]) until t.s = [{b}, {b}, {b}]: [\n'
                '  (did: join([get(disks, d), "to", get(pegs, p)], " "), s: [if i = d then p else get(t.s, i) for i in 1..3])\n'
                "  for d in 1..3, p in 1..3\n  where p != get(t.s, d)\n"
                "    and (all j in 1..(d - 1): get(t.s, j) != get(t.s, d) and get(t.s, j) != p)\n]\n")
    peg = lambda i: f"peg {pegs[i - 1]}" if pegs[0] == "A" else f"the {pegs[i - 1]} peg"
    D = _and(disks)

    def how_many(r2):
        return Problem(ask=_sp(r2, _FEWEST), program=prog(src, dst) + "answer length(path) - 1", expect="7",
                       say=_sp(r2, ["That's 7 moves.", "7 moves, the fewest possible.", "It takes 7 moves.", "7 moves in all."]))

    def bigger(r2):
        return _hanoi_count(r2, r2.randint(4, 12), True)

    def other_goal(r2):
        d2 = pick(r2, [x for x in (1, 2, 3) if x not in (src, dst)])
        m2 = []
        _hanoi(3, src, 6 - src - d2, d2, m2)
        mm = [f"{disks[d - 1]} to {pegs[p - 1]}" for d, p in m2]
        return Problem(ask=_sp(r2, [f"And to move them to {peg(d2)} instead?", f"What if the goal were {peg(d2)}?",
                                    f"Same start, but end on {peg(d2)}. What are the moves?"]),
                       program=prog(src, d2) + 'answer [t.did for t in path where t.did != ""]', expect=_vl(mm),
                       say=_sp(r2, [f"Then: {_say_moves(mm)}.", f"To {peg(d2)}: {_say_moves(mm)}.", _cap(_say_moves(mm)) + "."]))

    def after(r2):
        k = r2.randint(2, 6)
        st = [src] * 3
        for d, p in mv[:k]:
            st[d - 1] = p
        names = [pegs[p - 1] for p in st]
        where = _and([f"the {disks[i]} disk is on {peg(st[i])}" for i in range(3)])
        return Problem(ask=_sp(r2, [f"Where is each disk after {k} moves?", f"After the first {k} moves, which peg is each disk on?",
                                    f"If I stop after move {k}, where are the disks?"]),
                       program=prog(src, dst) + f"answer [get(pegs, p) for p in get(path, {k} + 1).s]", expect=_vl(names),
                       say=_sp(r2, [f"After {k} moves, {where}.", f"{_cap(where)}.", f"<At that point|Then> {where}."]))

    ask = pick(rng, [
        f"Tower of Hanoi with 3 disks ({D}), all on {peg(src)}. Move them all to {peg(dst)}, one disk at a time, never putting "
        f"a bigger disk on a smaller one. The pegs are {_and(pegs)}. What are the moves?",
        f"Three disks, {D}, sit on {peg(src)} of the pegs {_and(pegs)}. List the fewest moves to get them all onto "
        f"{peg(dst)}, never placing a larger disk on a smaller one.",
        f"I have pegs {_and(pegs)} and three disks ({D}) stacked on {peg(src)}. How do I move the stack to {peg(dst)} in the "
        "fewest moves, one disk at a time, with no disk ever on a smaller one?",
        f"What are the moves to shift a 3-disk tower ({D}) from {peg(src)} to {peg(dst)}? The pegs are {_and(pegs)}; "
        "move one disk at a time and never put a disk on a smaller one."])
    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)],
        program=prog(src, dst) + 'answer [t.did for t in path where t.did != ""]', expect=_vl(moves),
        say=_sp(rng, [f"Move: {_say_moves(moves)}.", f"The moves are {_say_moves(moves)}.", f"{_cap(_say_moves(moves))}.",
                      f"In order: {_say_moves(moves)}.", f"Here they are: {_say_moves(moves)}."]),
        follow=[how_many, rng.choice([bigger, other_goal]), after],
    )


_RIVER = [("wolf", "goat", "cabbage"), ("fox", "goose", "beans"), ("fox", "chicken", "corn"), ("dog", "cat", "fish"),
          ("lion", "sheep", "hay"), ("cat", "mouse", "cheese")]


def _river_prog(names, groups):
    return ("define safe(s: List of Int) gives Bool =\n  get(s, 1) = get(s, 3) or (get(s, 2) != get(s, 3) and get(s, 4) != get(s, 3))\n"
            "define go(s: List of Int, c: List of Int) gives List of Int =\n"
            "  [if i = 1 or c contains i then 1 - get(s, i) else get(s, i) for i in 1..4]\n"
            f"let who = {_vl(names)}\n"
            'let path = search t from (did: "", s: [0, 0, 0, 0]) until t.s = [1, 1, 1, 1]: [\n'
            '  (did: join([get(who, i) for i in c], " and "), s: go(t.s, c))\n'
            f"  for c in {groups} where (all i in c: get(t.s, i) = get(t.s, 1)) and safe(go(t.s, c))\n]\n")


@family("planning", 2)
def river(rng):
    a, mid, c = pick(rng, _RIVER)
    art = {"beans": "a bag of beans", "corn": "a sack of corn", "hay": "a bale of hay", "cheese": "a piece of cheese"}
    the = {"beans": "beans", "corn": "corn", "hay": "hay", "cheese": "cheese"}
    A_, M_, C_ = (art.get(x, f"{an(x)} {x}") for x in (a, mid, c))
    who = pick(rng, ["farmer", "farmer", pick(rng, ["Ana", "Ben", "Kofi", "Mia", "Leo", "Sara", "Omar"])])
    order = [a, mid, c] if rng.random() < 0.5 else [c, mid, a]
    two = rng.random() < 0.3
    groups = "[[1], [2], [3], [4], [2, 3], [2, 4], [3, 4]]" if two else "[[1], [2], [3], [4]]"
    names = ["alone"] + order
    G = [(1,), (2,), (3,), (4,), (2, 3), (2, 4), (3, 4)] if two else [(1,), (2,), (3,), (4,)]

    def safe(s):
        return s[0] == s[2] or (s[1] != s[2] and s[3] != s[2])

    def nexts(st):
        s, out = st[1], []
        for g in G:
            if all(s[i - 1] == s[0] for i in g):
                t = tuple(1 - s[i] if i == 0 or (i + 1) in g else s[i] for i in range(4))
                if safe(t):
                    out.append((" and ".join(names[i - 1] for i in g), t))
        return out
    prog = _river_prog(names, groups)
    if len(prog + 'answer [t.did for t in path where t.did != ""]') > 600:
        two, groups, G = False, "[[1], [2], [3], [4]]", [(1,), (2,), (3,), (4,)]
        prog = _river_prog(names, groups)
    path = _veri_search(("", (0, 0, 0, 0)), nexts, lambda st: st[1] == (1, 1, 1, 1))
    moves = [st[0] for st in path[1:]]
    W = "the farmer" if who == "farmer" else who
    T = lambda x: "the " + the.get(x, x)

    def tell(r, m, k):
        over = k % 2 == 0
        if m == "alone":
            return _r(r, f"<{W} crosses alone|{W} rows over alone>" if over else
                      f"<{W} comes back alone|{W} rows back alone|{W} returns alone>")
        xs = _and([T(x) for x in m.split(" and ")])
        return _r(r, f"<take {xs} over|row {xs} across|carry {xs} to the far bank>" if over else
                  f"<bring {xs} back|take {xs} back|row {xs} back>")

    def said(r):
        return _say_moves([tell(r, m, k) for k, m in enumerate(moves)])

    def count(r2):
        return Problem(ask=_sp(r2, ["How many crossings is that?", "How many trips across the river does that take?",
                                    "So how many crossings in all?", "Count the crossings for me.", "How many times does the boat cross?"]),
                       program=prog + "answer length(path) - 1", expect=str(len(moves)),
                       say=_sp(r2, [f"{plural(len(moves), 'crossing')}.", f"It takes {plural(len(moves), 'crossing')}.",
                                    f"{plural(len(moves), 'crossing')}, and none fewer will do."]))

    boat = (f"<The boat carries {W} and at most two of them.|{_cap(W)} can row across with up to two of them at a time.>" if two
            else f"<The boat carries {W} and at most one of them.|Only {W} can row, taking at most one passenger.|"
                 f"{_cap(W)} can take just one of them in the boat at a time.>")
    danger = _r(rng, f"<Left without {W}, the {a} would eat the {the.get(mid, mid)}, and the {mid} would eat the {T(c)[4:]}.|"
                     f"The {a} can't be left alone with the {mid}, nor the {mid} with {T(c)}.|"
                     f"If {W} is not there, the {a} eats the {mid} and the {mid} eats {T(c)}.>")
    q = _r(rng, "<How can everything get across in the fewest crossings?|What are the crossings?|How does everyone get over "
                "safely, as quickly as possible?|What is the shortest plan?>")
    ask = pick(rng, [f"{_cap(W)} has to get {A_}, {M_} and {C_} across a river. {boat} {danger} {q}",
                     f"River crossing: {W}, {A_}, {M_} and {C_}. {boat} {danger} {q}",
                     f"{q} {_cap(W)} must take {A_}, {M_} and {C_} over a river. {boat} {danger}"])
    fl = [count]
    if not two:
        def boat2(r2):
            G2 = [(1,), (2,), (3,), (4,), (2, 3), (2, 4), (3, 4)]
            gs = "[[1], [2], [3], [4], [2, 3], [2, 4], [3, 4]]"
            p2 = _river_prog(names, gs)

            def nx(st):
                s, out = st[1], []
                for g in G2:
                    if all(s[i - 1] == s[0] for i in g):
                        t = tuple(1 - s[i] if i == 0 or (i + 1) in g else s[i] for i in range(4))
                        if safe(t):
                            out.append((" and ".join(names[i - 1] for i in g), t))
                return out
            pth = _veri_search(("", (0, 0, 0, 0)), nx, lambda st: st[1] == (1, 1, 1, 1))
            mv2 = [st[0] for st in pth[1:]]
            prg = p2 + "answer length(path) - 1"
            if len(prg) > 600:
                return count(r2)
            return Problem(ask=_sp(r2, ["And if the boat could take two passengers?", f"What if {W} could take two at once?",
                                        "With room for two passengers, how many crossings then?",
                                        f"Suppose there's space for {W} and two more. How many crossings?",
                                        "And with a bigger boat that holds two of them?"]),
                           program=prg, expect=str(len(mv2)),
                           say=_sp(r2, [f"Then {plural(len(mv2), 'crossing')}.", f"With two seats: {plural(len(mv2), 'crossing')}."]))
        fl.append(boat2)
    return Problem(
        ask=[spin(rng, pick(rng, _LEADS) + ask)],
        program=prog + 'answer [t.did for t in path where t.did != ""]', expect=_vl(moves),
        say=_sp(rng, [f"Crossings: {said(rng)}.", f"Like this: {said(rng)}.", f"{_cap(said(rng))}.", f"First {said(rng)}.",
                      f"Here's the plan: {said(rng)}."]),
        follow=fl,
    )


_DENOMS = [[1, 3, 4], [1, 5, 6, 9], [1, 7, 10], [1, 4, 6], [2, 5, 10], [1, 2, 5, 10], [1, 5, 8], [1, 6, 10], [1, 3, 7, 11],
           [1, 4, 9], [2, 3, 7], [1, 5, 12], [3, 5, 11], [1, 6, 9, 11], [2, 7, 10]]
_DNAME = {1: "ones", 2: "twos", 3: "threes", 4: "fours", 5: "fives", 6: "sixes", 7: "sevens", 8: "eights", 9: "nines",
          10: "tens", 11: "elevens", 12: "twelves"}
_DONE = {1: "one", 2: "two", 3: "three", 4: "four", 5: "five", 6: "six", 7: "seven", 8: "eight", 9: "nine", 10: "ten",
         11: "eleven", 12: "twelve"}


def _change(ds, amt):
    """The one way to pay amt with the fewest coins, or None on a tie."""
    best, ties = None, 0
    for c in itertools.product(*[range(amt // d + 1) for d in ds]):
        if sum(a * d for a, d in zip(c, ds)) == amt:
            if best is None or sum(c) < sum(best):
                best, ties = c, 1
            elif sum(c) == sum(best):
                ties += 1
    return best if ties == 1 else None


@family("planning", 2)
def make_change(rng):
    while True:
        ds = pick(rng, _DENOMS)
        amt = rng.randint(8, 40)
        b = _change(ds, amt)
        if b:
            break
    unit = pick(rng, ["crowns", "marks", "florins", "credits", "tokens", "cents"])
    bs = [_DNAME[d] for d in ds]

    def prog(a, total=False):
        f = (f"find {', '.join(bs)} in 0..{a}\n  where {' + '.join(x if d == 1 else f'{d} * {x}' for x, d in zip(bs, ds))} = {a}\n"
             f"  lowest {' + '.join(bs)}")
        if total:
            return f"let best = first({f})\nanswer {' + '.join(f'best.{x}' for x in bs)}"
        return "answer " + f

    def exp(bb):
        return ", ".join(f"{x} = {k}" for x, k in zip(bs, bb))

    def said(bb):
        return _and([f"{k} {_DONE[d] if k == 1 else _DNAME[d]}" for k, d in zip(bb, ds) if k])

    def total(r2):
        return Problem(ask=_sp(r2, ["How many coins is that?", "So how many coins in all?", "And how many coins altogether?",
                                    "What's the total number of coins?"]), program=prog(amt, True),
                       expect=str(sum(b)), say=_sp(r2, [f"{plural(sum(b), 'coin')}.", f"That's {plural(sum(b), 'coin')} in all.",
                                                        f"{plural(sum(b), 'coin')} altogether."]))

    def other(r2):
        for _ in range(30):
            a2 = r2.randint(8, 40)
            b2 = _change(ds, a2)
            if b2 and a2 != amt:
                return Problem(ask=_sp(r2, [f"And for {a2} {unit}?", f"What about {a2} {unit}?", f"Now do {a2} {unit}.",
                                            f"And if I had to pay {a2} {unit}?"]), program=prog(a2), expect=exp(b2),
                               say=_sp(r2, [f"For {a2} {unit}: {said(b2)}.", f"Then {said(b2)}.", f"{_cap(said(b2))}."]))
        return total(r2)

    def greedy(r2):
        g, left = [], amt
        for d in sorted(ds, reverse=True):
            g.append(left // d)
            left %= d
        g = g[::-1]
        if left or sum(g) == sum(b):
            return total(r2)
        return Problem(ask=_sp(r2, ["Wouldn't taking the biggest coin first be just as good?",
                                    "What if I always grab the largest coin that fits? How many coins would that use?",
                                    "How many coins does the biggest-coin-first way use?"]),
                       program=f"let left = {amt}\n" + "\n".join(
                           f"let n{d} = {'left' if i == 0 else f'r{ds_prev}'} div {d}\nlet r{d} = {'left' if i == 0 else f'r{ds_prev}'} mod {d}"
                           for i, (d, ds_prev) in enumerate(zip(sorted(ds, reverse=True), [None] + sorted(ds, reverse=True))))
                       + "\nanswer " + " + ".join(f"n{d}" for d in sorted(ds, reverse=True)),
                       expect=str(sum(g)),
                       say=_sp(r2, [f"Biggest coin first uses {plural(sum(g), 'coin')}, so it is not the best here.",
                                    f"That way takes {plural(sum(g), 'coin')}, more than the fewest."]))

    coins_text = _and([str(d) for d in ds])
    ask = _ask(rng, [[f"Coins come in {coins_text} {unit}.", f"In this country the coins are worth {coins_text} {unit}.",
                      f"The only coins are {coins_text} {unit}, and I have plenty of each.", f"I have lots of coins worth {coins_text} {unit}."],
                     [f"I need to pay exactly {amt} {unit}.", f"Something costs {amt} {unit}, and I want to pay it exactly.",
                      f"The amount is {amt} {unit}.", ""]],
               [f"What is the fewest number of coins that make exactly {amt} {unit}?",
                f"How do I pay exactly {amt} {unit} using as few coins as possible?",
                f"What is the smallest set of coins for {amt} {unit}?", f"How few coins make {amt} {unit}?",
                f"Which coins should I use for {amt} {unit}, as few as possible?"])
    return Problem(
        ask=ask,
        program=prog(amt), expect=exp(b),
        say=_sp(rng, [f"Use {said(b)}.", f"The fewest: {said(b)}.", f"{_cap(said(b))}.", f"<Pay with|Hand over> {said(b)}.",
                      f"Best is {said(b)}.", f"It's {said(b)}."]),
        follow=[total, other, greedy],
    )


_TASKS = ["email", "shop", "cook", "clean", "iron", "call", "study", "garden", "bake", "post"]
_TASK_TEXT = {"email": "answering emails", "shop": "the shopping", "cook": "cooking", "clean": "cleaning",
              "iron": "ironing", "call": "the phone calls", "study": "studying", "garden": "gardening", "bake": "baking",
              "post": "the trip to the post office"}


@family("planning", 2)
def deadlines(rng):
    n = rng.choice([4, 4, 5])
    ts = rng.sample(_TASKS, n)
    truth = dict(zip(ts, rng.sample(range(1, n + 1), n)))
    cands = [dict(zip(ts, p)) for p in itertools.permutations(range(1, n + 1))]
    T = lambda x: _TASK_TEXT[x]
    pool = []
    for x in ts:
        for k in range(truth[x], n):
            pool.append((f"<{T(x)} must be done by hour {k}|{T(x)} has to happen in hour {k} or earlier>", f"{x} <= {k}",
                         lambda c, x=x, k=k: c[x] <= k))
        for k in range(1, truth[x]):
            if rng.random() < 0.4:
                pool.append((f"<{T(x)} can't happen before hour {k + 1}|{T(x)} has to wait until hour {k + 1} or later>",
                             f"{x} > {k}", lambda c, x=x, k=k: c[x] > k))
    for x, y in itertools.permutations(ts, 2):
        if truth[x] < truth[y] and rng.random() < 0.5:
            pool.append((f"<{T(x)} comes before {T(y)}|{T(y)} comes after {T(x)}>", f"{x} < {y}",
                         lambda c, x=x, y=y: c[x] < c[y]))
    clues = _settle(rng, cands, pool)
    if clues is None:
        return deadlines(rng)

    def build(cl, word="find"):
        return _findp(ts, f"1..{n}", [f"distinct({', '.join(ts)})"] + [c[1] for c in cl], word)

    sched = ", ".join(f"hour {truth[x]}: {T(x)}" for x in sorted(ts, key=truth.get))
    jobs = _and([T(x) for x in ts])
    return Problem(
        ask=[f"I have {n} one-hour jobs to do one after another, in hours 1 to {n}: {jobs}. {_sent(rng, clues)} In which "
             "hour should I do each job?",
             f"Schedule these one-hour jobs in hours 1 to {n}, one per hour: {jobs}. {_sent(rng, clues)} What is the plan?"],
        program=build(clues), expect=", ".join(f"{x} = {truth[x]}" for x in ts),
        say=[_cap(sched) + ".", f"The plan: {sched}."],
        follow=[_drop_follow(cands, clues, lambda cl: build(cl, "count"), "schedules"),
                _only_follow(lambda: build(clues, "count"), "schedules")],
    )


# ------------------------------------------------------------------------------------------------- planning: crossings and slides

_WORDS3 = ("cat cot cog dog dot hot hat bat bag big pig pin pan man men ten tan can cap cup pup pop top tip tin sin son sun "
           "bun bud bed red rod nod not net pet pot pit sit sat mat map mop hop hip lip lap tap tag rag rat ran fan fin fit "
           "fat hit him hum gum gun fun fur far car bar bus but cut hut nut").split()
_WORDS4 = ("cold cord card ward warm worm word wore core care dare dark bark bard hard herd here hire fire fine wine mine mind "
           "kind find fond bond band hand land lane cane cone bone bore more mare male mile mild wild will wall ball bell belt "
           "melt meat heat head read road load lord lard hold gold bold bolt boot boat coat cost most mist list lost lose rose "
           "rise wise wide wade made mode code").split()


def _diff1(a, b):
    return sum(x != y for x, y in zip(a, b)) == 1


@family("planning", 2)
def word_ladder(rng):
    """Change one letter at a time, every step a word on the given list (`shortest_path` on edges built in the program)."""
    while True:
        pool = pick(rng, [_WORDS3, _WORDS4])
        a = pick(rng, pool)
        walk = [a]
        for _ in range(rng.randint(3, 5)):
            nxt = [w for w in pool if _diff1(walk[-1], w) and w not in walk]
            if not nxt:
                break
            walk.append(pick(rng, nxt))
        if len(walk) < 4:
            continue
        extra = rng.sample([w for w in pool if w not in walk], rng.randint(2, 4))
        words = walk + extra
        rng.shuffle(words)
        edges = [(x, y) for x in words for y in words if _diff1(x, y)]
        s, t = walk[0], walk[-1]
        if _diff1(s, t):
            continue
        if not _bfs_unique(edges, s, t):
            continue
        p = _bfs_path(edges, s, t)
        if len(p) >= 4:
            break
    L = len(s)
    prog = (f"let words = {_vl(words)}\n"
            f"let steps = [[a, b] for a in words, b in words where (count i in 1..{L} where get(a, i) != get(b, i)) = 1]\n")
    ask = pick(rng, [
        f"Word ladder: get from {s.upper()} to {t.upper()} by changing one letter at a time. Every word along the way must be "
        f"one of these: {', '.join(words)}. What is the shortest ladder?",
        f"Using only the words {', '.join(words)}, turn {s} into {t}, one letter change per step. Shortest way?",
        f"Here are some words: {', '.join(words)}. Change {s} into {t} one letter at a time, staying on the list. Which words "
        "do I pass through, in the fewest steps?"])

    def steps(r2):
        return Problem(ask=_sp(r2, ["How many steps is that?", "How many letter changes?", "So how many changes in all?"]),
                       program=prog + f'answer length(shortest_path(steps, "{s}", "{t}")) - 1', expect=str(len(p) - 1),
                       say=_sp(r2, [f"{plural(len(p) - 1, 'step')}.", f"{plural(len(p) - 1, 'change')} of one letter each."]))

    def can(r2):
        u = pick(r2, [w for w in words if w not in (s, t)])
        ok = bool(_bfs_path(edges, s, u)) if u != s else True
        return Problem(ask=_sp(r2, [f"And can {s} reach {u} the same way?", f"Is {u} reachable from {s} too?"]),
                       program=prog + f'answer reachable(steps, "{s}", "{u}")', expect="true" if ok else "false",
                       say=_sp(r2, [f"{'Yes' if ok else 'No'}, {s} {'can' if ok else 'cannot'} reach {u} on this list."]))

    return Problem(ask=[spin(rng, pick(rng, _LEADS) + ask)], program=prog + f'answer shortest_path(steps, "{s}", "{t}")', expect=_vl(p),
                   say=_sp(rng, [f"{' - '.join(p)}.", f"The ladder: {' - '.join(p)}.", f"Go {', '.join(p)}.",
                                 f"Shortest way: {', then '.join(p)}.",
                                 f"{_cap(s)} becomes {t} like this: {', '.join(p)}."]),
                   keep=[s, t], follow=[steps, can])


@family("planning", 2)
def fewest_boxes(rng):
    """Parcels of given weights into boxes (trips, bags) of one limit: how few? (`some` over assignments)"""
    while True:
        n = rng.randint(4, 5)
        cap = rng.choice([10, 12, 15, 20])
        kg = [rng.randint(2, cap - 1) for _ in range(n)]
        k = _boxes_needed(kg, cap)
        lower = -(-sum(kg) // cap)
        if 2 <= k <= 4 and (k > lower or rng.random() < 0.5):
            break
    wl = _vl(kg)

    def prog(c, nn=n, w=wl):
        b = list("abcdef"[:nn])
        return (f"let kg = {w}\n"
                f"answer first([k for k in 1..{nn} where some {', '.join(f'{x} in 1..k' for x in b)}:\n"
                f"  all box in 1..k: sum([get(kg, i) for i in 1..{nn} where get([{', '.join(b)}], i) = box]) <= {c}])")
    thing, th1, cont, one, verb = pick(rng, [("parcels", "parcel", "boxes", "box", "packed"),
                                             ("suitcases", "suitcase", "trips of the lift", "trip of the lift", "carried"),
                                             ("bags of sand", "bag of sand", "wheelbarrow loads", "wheelbarrow load", "moved"),
                                             ("crates", "crate", "van trips", "van trip", "taken")])
    ws = _and([f"{w} kg" for w in kg])
    ask = _ask(rng, [[f"I have {n} {thing} weighing {ws}.", f"There are {n} {thing}: {ws}.", f"{_cap(thing)} to move: {ws}.",
                      f"My {n} {thing} weigh {ws}."],
                     [f"Each {one} can take at most {cap} kg, and {an(th1)} {th1} can't be split.",
                      f"The limit is {cap} kg per {one}, and no {th1} may be split.",
                      f"No {one} may hold more than {cap} kg, and every {th1} goes whole."]],
               [f"What is the fewest number of {cont} needed?", f"How many {cont} do I need at least?",
                f"What's the smallest number of {cont} that gets them all {verb}?", f"How few {cont} can do it?"])
    say = [f"{plural(k, one, cont)}.", f"You need {plural(k, one, cont)}.", f"At least {plural(k, one, cont)}, and that many is enough.",
           f"It takes {plural(k, one, cont)}.", f"The fewest is {plural(k, one, cont)}.", f"{plural(k, one, cont)} will do it; fewer won't.",
           f"<So|That makes> {plural(k, one, cont)}.", f"No fewer than {plural(k, one, cont)}."]

    def limit(r2):
        c2 = r2.choice([x for x in (8, 10, 12, 14, 15, 16, 18, 20, 25) if x != cap and x >= max(kg)])
        k2 = _boxes_needed(kg, c2)
        return Problem(ask=_sp(r2, [f"And if each {one} could take {c2} kg?", f"What if the limit were {c2} kg?",
                                    f"With {c2} kg allowed per {one}, how many then?", f"Suppose the limit is {c2} kg instead.",
                                    f"<OK, and|And> for {_a(c2)} kg limit?"]),
                       program=prog(c2), expect=str(k2),
                       say=_sp(r2, [f"Then {plural(k2, one, cont)}.", f"With {c2} kg: {plural(k2, one, cont)}.",
                                    f"{plural(k2, one, cont)} then."]))

    def plus(r2):
        w = r2.randint(2, cap - 1)
        kg2 = kg + [w]
        if len(kg2) > 5:
            return limit(r2)
        k2 = _boxes_needed(kg2, cap)
        return Problem(ask=_sp(r2, [f"And if there were one more {th1} of {w} kg?", f"Add {an(w)} {w} kg {th1}. How many now?",
                                    f"What about with an extra {th1} weighing {w} kg?", f"One more {th1} turns up: {w} kg. Then?"]),
                       program=prog(cap, len(kg2), _vl(kg2)), expect=str(k2),
                       say=_sp(r2, [f"Then {plural(k2, one, cont)}.", f"{plural(k2, one, cont)} with the extra one."]))

    return Problem(ask=ask, program=prog(cap), expect=str(k), say=_sp(rng, say), follow=[limit, plus])


@family("planning", 2)
def shop_split(rng):
    """Buy a list across two shops, each visit costing a trip: the cheapest plan."""
    items_pool = ["milk", "bread", "eggs", "rice", "apples", "cheese", "coffee", "soap", "pasta", "tea"]

    def solve(A, B, fa, fb, items):
        def cost(sub):
            return (sum(A[x] for x in sub) + sum(B[x] for x in items if x not in sub)
                    + (fa if sub else 0) + (fb if len(sub) < len(items) else 0))
        subs = [list(s) for r in range(len(items) + 1) for s in itertools.combinations(items, r)]
        cs = [cost(s) for s in subs]
        m = min(cs)
        return (subs[cs.index(m)], m) if cs.count(m) == 1 else None

    while True:
        items = sorted(rng.sample(items_pool, rng.randint(3, 5)))
        A = {x: rng.randint(1, 9) for x in items}
        B = {x: rng.randint(1, 9) for x in items}
        fa, fb = rng.randint(1, 6), rng.randint(1, 6)
        got = solve(A, B, fa, fb, items)
        if got and (0 < len(got[0]) < len(items) or rng.random() < 0.3):
            best, total = got
            break
    sa, sb = pick(rng, [("the market", "the corner shop"), ("Shop A", "Shop B"), ("the big store", "the bakery"),
                        ("the supermarket", "the farm shop")])
    mk = lambda d: "{" + ", ".join(f'"{x}": {d[x]}' for x in items) + "}"
    n = len(items)

    def cost_expr(f1, f2):
        return (f"sum([get(a, x) for x in at_a]) + sum([get(b, x) for x in keys(b) where not (at_a contains x)])\n"
                f"    + (if length(at_a) > 0 then {f1} else 0) + (if length(at_a) < {n} then {f2} else 0)")

    def prog(f1, f2):
        return f"let a = {mk(A)}\nlet b = {mk(B)}\nanswer find at_a in subsets(keys(a))\n  lowest {cost_expr(f1, f2)}"

    pa = ", ".join(f"{x} ${A[x]}" for x in items)
    pb = ", ".join(f"{x} ${B[x]}" for x in items)
    ask = _ask(rng, [[f"I need {_and(items)}.", f"My shopping list: {_and(items)}.", f"I have to buy {_and(items)}."],
                     [f"At {sa}: {pa}. At {sb}: {pb}.", f"Prices at {sa} are {pa}; at {sb} they are {pb}.",
                      f"{_cap(sa)} charges {pa}, and {sb} charges {pb}."],
                     [f"Going to {sa} costs ${fa} in fares and going to {sb} costs ${fb}, paid only if I shop there.",
                      f"A trip to {sa} costs ${fa}, a trip to {sb} ${fb}, and I only pay for a trip if I buy something there.",
                      f"Each shop I visit costs a trip: ${fa} for {sa}, ${fb} for {sb}."]],
               [f"Where should I buy each thing to spend the least in all?", "What's the cheapest plan?",
                f"Which things should I get at {sa} and which at {sb}?", "How do I split the shopping to pay the least, trips included?"])
    other = [x for x in items if x not in best]

    def plan(bb, ot):
        parts = ([f"buy {_and(bb)} at {sa}"] if bb else []) + ([f"buy {_and(ot)} at {sb}"] if ot else [])
        return " and ".join(parts)

    def cost_f(r2):
        return Problem(ask=_sp(r2, ["How much do I spend in all?", "What does that cost, trips included?",
                                    "And the total cost?", "How much is that altogether?", "So what do I pay?"]),
                       program=f"let a = {mk(A)}\nlet b = {mk(B)}\nanswer min([{cost_expr(fa, fb)}\n  for at_a in subsets(keys(a))])",
                       expect=str(total),
                       say=_sp(r2, [f"${total} in all.", f"It comes to ${total}, trips included.", f"${total} altogether."]))

    def dearer(r2):
        f2 = fa + r2.randint(2, 6)
        got2 = solve(A, B, f2, fb, items)
        if not got2:
            return cost_f(r2)
        b2 = got2[0]
        o2 = [x for x in items if x not in b2]
        return Problem(ask=_sp(r2, [f"And if the trip to {sa} cost ${f2}?", f"What if getting to {sa} cost ${f2} instead?",
                                    f"Suppose the fare to {sa} goes up to ${f2}. Where do I shop then?",
                                    f"<Now|OK, now> {sa} costs ${f2} to reach. Same plan?"]),
                       program=prog(f2, fb), expect=f"at_a = {_vl(b2)}",
                       say=_sp(r2, [f"Then {plan(b2, o2)}.", f"With that fare: {plan(b2, o2)}."]))

    return Problem(
        ask=ask, program=prog(fa, fb), expect=f"at_a = {_vl(best)}",
        say=_sp(rng, [f"{_cap(plan(best, other))}.", f"<Cheapest|The cheapest plan>: {plan(best, other)}.",
                      f"{_cap(plan(best, other))}; that costs the least, trips included.", f"Best to {plan(best, other)}.",
                      f"<You should|I'd> {plan(best, other)}."]),
        follow=[cost_f, dearer],
    )


@family("planning", 2)
def due_order(rng):
    """One worker, jobs with lengths and deadlines: the one order that meets every deadline."""
    jobs_pool = ["the report", "the cake", "the repair", "the newsletter", "the parcel", "the poster", "the invoice", "the slideshow"]
    while True:
        n = rng.choice([3, 4, 4])
        jobs = rng.sample(jobs_pool, n)
        keys = [ident(j[4:]) for j in jobs]
        mins = {k: rng.choice([10, 15, 20, 25, 30, 40, 45]) for k in keys}
        order = rng.sample(keys, n)
        t, due = 0, {}
        for k in order:
            t += mins[k]
            due[k] = t + rng.choice([0, 0, 5, 10, 15])
        ok = [p for p in itertools.permutations(sorted(keys))
              if all(sum(mins[x] for x in p[:i + 1]) <= due[p[i]] for i in range(n))]
        if len(ok) == 1:
            sol = list(ok[0])
            break
    J = dict(zip(keys, jobs))
    mk = lambda d: "{" + ", ".join(f'"{k}": {d[k]}' for k in keys) + "}"
    prog = (f"let mins = {mk(mins)}\nlet due = {mk(due)}\n"
            f"answer find order in permutations(keys(mins))\n"
            f"  where all i in 1..{n}: sum([get(mins, get(order, k)) for k in 1..i]) <= get(due, get(order, i))")
    lines = "; ".join(_r(rng, f"<{J[k]}: {mins[k]} minutes, due {due[k]} minutes from now|{J[k]} takes {mins[k]} min and must be "
                              f"done within {due[k]} min|{J[k]} ({mins[k]} min, deadline at minute {due[k]})>") for k in keys)
    who = pick(rng, ["I", "I", "Ana", "the baker", "our one printer"])
    ask = _ask(rng, [[f"Starting now, {who} can do one job at a time, with no breaks.", "One job at a time, back to back, from now.",
                      f"{_cap(who)} must work through these one after another, starting now."],
                     [f"The jobs: {lines}.", f"Jobs: {lines}.", f"Here they are: {lines}."]],
               ["In what order must the jobs be done so every one is finished by its deadline?", "Which order meets every deadline?",
                "What order works?", "How should the jobs be ordered so none is late?"])
    S = [J[k] for k in sol]
    say = [f"Do them in this order: {', '.join(S)}.", f"The only order that works: {', '.join(S)}.",
           f"{_cap(', then '.join(S))}.", f"Start with {S[0]}, then {', then '.join(S[1:])}.",
           f"Go {', '.join(S)}; any other order misses a deadline.", f"First {S[0]}, last {S[-1]}: {', '.join(S)}.",
           f"<Only one order is on time|Just one order works>: {', '.join(S)}.", f"Put {S[0]} first; the full order is {', '.join(S)}."]
    end = sum(mins.values())

    def finish(r2):
        return Problem(ask=_sp(r2, ["When is everything done?", "How many minutes until the last job is finished?",
                                    "And when does the last one finish?", "How long until all of it is done?",
                                    "When will I be finished?"]),
                       program=f"let mins = {mk(mins)}\nanswer sum(values(mins))", expect=str(end),
                       say=_sp(r2, [f"After {end} minutes.", f"Everything is done {end} minutes from now.", f"In {end} minutes."]))

    def count(r2):
        return Problem(ask=_sp(r2, ["Is that the only order that works?", "Could another order meet the deadlines too?",
                                    "How many orders meet every deadline?", "<Are you sure|Is it certain> no other order works?",
                                    "Is there any other order that's on time?"]),
                       program=prog.replace("answer find order", "answer count order"), expect="1",
                       say=_sp(r2, ["Only 1 order meets every deadline.", "The count is 1: no other order works.",
                                    "Exactly 1 order is on time."]))

    return Problem(ask=ask, program=prog, expect=f"order = {_vl(sol)}", say=_sp(rng, say), follow=[count, finish])


_VNAME = {1: "ones", 2: "twos", 3: "threes", 5: "fives", 7: "sevens", 8: "eights", 10: "tens", 12: "twelves", 15: "fifteens",
          20: "twenties", 25: "twentyfives", 50: "fifties"}


@family("planning", 2)
def stamps(rng):
    """The fewest stamps (or coins) to make an amount exactly, with a limited stock of each."""
    def solve(vals, stock, amt):
        sols = [c for c in itertools.product(*[range(s + 1) for s in stock]) if sum(a * v for a, v in zip(c, vals)) == amt]
        if len(sols) < 2:
            return None
        m = min(sum(c) for c in sols)
        best = [c for c in sols if sum(c) == m]
        return best[0] if len(best) == 1 else None

    while True:
        kind = pick(rng, ["stamps", "coins"])
        vals = sorted(rng.sample([v for v in _VNAME if v > 1], 3))
        stock = [rng.randint(1, 5) for _ in vals]
        amt = rng.randint(15, 90)
        best = solve(vals, stock, amt)
        if best:
            break
    m = sum(best)
    bs = [_VNAME[v] for v in vals]
    unit = "cents" if kind == "stamps" else pick(rng, ["cents", "pence", "crowns"])
    noun = "stamp" if kind == "stamps" else "coin"

    def prog(a):
        return (f"answer find {', '.join(f'{x} in 0..{s}' for x, s in zip(bs, stock))}\n"
                f"  where {' + '.join(x if v == 1 else f'{v} * {x}' for v, x in zip(vals, bs))} = {a}\n  lowest {' + '.join(bs)}")
    have = _and([f"{s} of {v} {unit}" for s, v in zip(stock, vals)])
    ask = _ask(rng, [[f"I have {noun}s of three values: {have}.", f"My {noun}s: {have}.", f"In my drawer there are {have} {noun}s."
                      .replace(f"{unit} {noun}s", f"{unit}, all {noun}s"), f"I've got only these {noun}s: {have}."],
                     [f"I need exactly {amt} {unit}{' in postage' if kind == 'stamps' else ''}.",
                      f"<A letter needs|The bill is> exactly {amt} {unit}.", f"The amount to make is {amt} {unit}."],
                     ["I can't use more than I have.", "Each one can be used once.", ""]],
               [f"How do I make it with as few {noun}s as possible?", f"What's the fewest {noun}s that add up to it?",
                f"Which {noun}s should I use, as few as possible?", f"How can I make {amt} {unit} with the smallest number of {noun}s?"])
    exp = ", ".join(f"{x} = {c}" for x, c in zip(bs, best))
    sol = _and([f"{c} of {v} {unit}" for c, v in zip(best, vals) if c])

    def total(r2):
        return Problem(ask=_sp(r2, [f"How many {noun}s is that?", f"So how many {noun}s in all?", "And how many is that in total?",
                                    f"Count the {noun}s for me.", f"That's how many {noun}s?"]),
                       program=prog(amt).replace("answer find", "let best = first(find") + ")"
                       + f"\nanswer {' + '.join('best.' + x for x in bs)}",
                       expect=str(m), say=_sp(r2, [f"{plural(m, noun)}.", f"That's {plural(m, noun)} in all.", f"{plural(m, noun)} altogether."]))

    def more(r2):
        for _ in range(30):
            a2 = r2.randint(15, 90)
            b2 = solve(vals, stock, a2) if a2 != amt else None
            if b2:
                s2 = _and([f"{c} of {v} {unit}" for c, v in zip(b2, vals) if c])
                return Problem(ask=_sp(r2, [f"And for {a2} {unit}?", f"What about {a2} {unit} with the same {noun}s?",
                                            f"Now I need {a2} {unit}. Fewest {noun}s?", f"And if it were {a2} {unit}?",
                                            f"Same {noun}s, {a2} {unit} this time?"]),
                               program=prog(a2), expect=", ".join(f"{x} = {c}" for x, c in zip(bs, b2)),
                               say=_sp(r2, [f"Then use {s2}.", f"For {a2} {unit}: {s2}."]))
        return total(r2)

    return Problem(ask=ask, program=prog(amt), expect=exp,
                   say=_sp(rng, [f"Use {sol}.", f"The fewest: {sol}.", f"Take {sol}.", f"{_cap(sol)} makes it with the fewest {noun}s.",
                                 f"Best is {sol}.", f"<Go with|Pick> {sol}.", f"It's {sol}.", f"You want {sol}."]),
                   follow=[total, more])


@family("planning", 2)
def bridge_torch(rng):
    """People cross a bridge at night, two at a time with one torch, at the slower one's pace (`search ... lowest`)."""
    def plan(names, ts):
        n = len(names)
        full = tuple([1] * n)

        def nexts(s):
            out = []
            for i in range(n):
                for j in range(n):
                    if i <= j and s[1][i] == s[2] and s[1][j] == s[2]:
                        at = tuple(1 - s[2] if k in (i, j) else s[1][k] for k in range(n))
                        did = " and ".join(dict.fromkeys([names[i], names[j]]))
                        out.append((did, at, 1 - s[2], s[3] + max(ts[i], ts[j])))
            return out
        return _veri_lowest(("", tuple([0] * n), 0, 0), nexts, lambda s: s[1] == full, lambda s: s[3])

    while True:
        n = rng.choice([3, 4, 4])
        names = people(rng, n)
        ts = rng.sample([1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 15], n)
        path = plan(names, ts)
        if path:
            break
    total = path[-1][3]
    moves = [s[0] for s in path[1:]]

    def prog(tt):
        return (f"let who = {_vl(names)}\nlet mins = {_vl(tt)}\n"
                f"let path = search s from (did: \"\", at: {_vl([0] * n)}, torch: 0, t: 0) until s.at = {_vl([1] * n)} lowest s.t: [\n"
                f"  (did: join(unique([get(who, i), get(who, j)]), \" and \"), at: [if k = i or k = j then 1 - s.torch else get(s.at, k) for k in 1..{n}], "
                f"torch: 1 - s.torch, t: s.t + max(get(mins, i), get(mins, j)))\n"
                f"  for i in 1..{n}, j in 1..{n} where i <= j and get(s.at, i) = s.torch and get(s.at, j) = s.torch\n]\n")
    tail = 'answer (minutes: last(path).t, crossings: [s.did for s in path where s.did != ""])'
    if len(prog(ts) + tail) > 600:
        return bridge_torch(rng)
    times = _and([f"{p} {t} {'minute' if t == 1 else 'minutes'}" for p, t in zip(names, ts)])
    times2 = _and([f"{p} takes {t}" for p, t in zip(names, ts)]) + (" minute" if ts[-1] == 1 else " minutes") + " to cross"
    ask = _ask(rng, [[f"{_and(names)} must cross a bridge at night.", f"It's dark, and {_and(names)} have to get over a narrow bridge.",
                      f"{_and(names)} reach a rickety bridge after sunset."],
                     ["At most two can cross at once, and they have one torch, which every crossing needs, so someone has to bring it back.",
                      "The bridge holds two people at a time, and the single torch must be carried on every crossing.",
                      "Only two fit on the bridge together, and nobody crosses without their one torch."],
                     [f"Crossing times: {times}.", f"Alone, the crossing takes {times}.", f"How long each needs to cross: {times}.",
                      f"{times2}."],
                     ["A pair walks at the slower one's pace.", "Two together go as fast as the slower of them.",
                      "When two cross together, they move at the slower one's speed."]],
               ["What is the quickest way to get everyone across?", "How do they all get over fastest?",
                "What plan gets everyone across in the least time, and how long does it take?",
                "What's the fastest crossing plan?", "How can they all cross in the shortest time?"], front=0.15)

    def tell(r):
        out = []
        for k, m in enumerate(moves):
            if k % 2 == 0:
                out.append(_r(r, f"<{m} cross|{m} go over>" if " and " in m else f"<{m} crosses|{m} goes over>"))
            else:
                out.append(_r(r, f"<{m} brings the torch back|{m} comes back|{m} returns with the torch>" if " and " not in m
                              else f"{m} come back"))
        return _say_moves(out)

    def time_only(r2):
        return Problem(ask=_sp(r2, ["So how many minutes in all?", "How long does that take?", "What's the total time?",
                                    "And the least time is?", "How many minutes does the whole crossing take?",
                                    "What's the best possible time?", "How many minutes is that plan?",
                                    "Add up the crossings: how long is it?"]),
                       program=prog(ts) + "answer last(path).t", expect=str(total),
                       say=_sp(r2, [f"{total} minutes.", f"It takes {total} minutes in all.", f"The least time is {total} minutes."]))

    def slower(r2):
        i = r2.randrange(n)
        t2 = ts[i] + r2.randint(1, 6)
        if t2 in ts:
            return time_only(r2)
        ts2 = ts[:i] + [t2] + ts[i + 1:]
        p2 = plan(names, ts2)
        return Problem(ask=_sp(r2, [f"And if {names[i]} took {t2} minutes?", f"What if {names[i]} needed {t2} minutes to cross?",
                                    f"Suppose {names[i]} is slower: {t2} minutes. What's the least time now?",
                                    f"{names[i]} hurt an ankle and now needs {t2} minutes. How long in all?",
                                    f"Say {names[i]} walks slower, at {t2} minutes. Best time then?",
                                    f"If {names[i]}'s time went up to {t2} minutes, how many minutes would it take?"]),
                       program=prog(ts2) + "answer last(path).t", expect=str(p2[-1][3]),
                       say=_sp(r2, [f"Then {p2[-1][3]} minutes.", f"The least time becomes {p2[-1][3]} minutes.",
                                    f"{p2[-1][3]} minutes then."]))

    return Problem(
        ask=ask, program=prog(ts) + tail, expect=f"(minutes: {total}, crossings: {_vl(moves)})",
        say=_sp(rng, [f"{_cap(tell(rng))}: {total} minutes in all.", f"In {total} minutes: {tell(rng)}.",
                      f"The quickest plan takes {total} minutes. {_cap(tell(rng))}.", f"{total} minutes, like this: {tell(rng)}.",
                      f"Do it like this: {tell(rng)}. That's {total} minutes."]),
        follow=[time_only, slower],
    )


def _mc(N, K):
    def ok(m, c):
        return 0 <= m <= N and 0 <= c <= N and (m == 0 or m >= c) and (m == N or N - m >= N - c)

    def nexts(s):
        m, c, b = s
        d = 2 * b - 1
        return [(m - d * x, c - d * y, 1 - b) for x in range(K + 1) for y in range(K + 1)
                if 1 <= x + y <= K and ok(m - d * x, c - d * y)]
    return _bfs_dist((N, N, 1), nexts, lambda s: s == (0, 0, 0))


_MC_SIZES = [(N, K, _mc(N, K)) for N in (2, 3, 4, 5) for K in (2, 3, 4) if _mc(N, K)]


def _mc_prog(N, K):
    return (f"define ok(m: Int, c: Int) gives Bool =\n  m >= 0 and m <= {N} and c >= 0 and c <= {N} and (m = 0 or m >= c) "
            f"and (m = {N} or {N} - m >= {N} - c)\n"
            f"let path = search s from (m: {N}, c: {N}, b: 1) until s.m + s.c + s.b = 0: [\n"
            f"  (m: s.m - (2 * s.b - 1) * x, c: s.c - (2 * s.b - 1) * y, b: 1 - s.b)\n"
            f"  for x in 0..{K}, y in 0..{K} where x + y >= 1 and x + y <= {K} and ok(s.m - (2 * s.b - 1) * x, s.c - (2 * s.b - 1) * y)\n]\n"
            "answer length(path) - 1")


@family("planning", 2)
def missionaries(rng):
    """Missionaries and cannibals in small sizes: the fewest crossings (`search`)."""
    N, K, d = pick(rng, [s for s in _MC_SIZES if s[:2] in ((2, 2), (3, 2), (3, 2), (3, 2), (3, 3), (4, 3), (5, 3), (4, 4))])
    A, B = pick(rng, [("missionaries", "cannibals"), ("explorers", "bandits"), ("knights", "trolls"), ("hikers", "bears")])
    ask = _ask(rng, [[f"{N} {A} and {N} {B} must cross a river.", f"There are {N} {A} and {N} {B} on one bank of a river.",
                      f"{N} {A} and {N} {B} want to get over a river with one boat."],
                     [f"The boat holds at most {K} and needs at least 1 to row.",
                      f"Up to {K} can ride in the boat, and it never crosses empty.",
                      f"The boat carries 1 to {K} people each time."],
                     [f"On either bank, the {B} must never outnumber the {A} when any {A} are there.",
                      f"If {A} are on a bank, there must not be more {B} than {A} on it.",
                      f"Wherever there are {A}, the {B} may not outnumber them."],
                     ["(Count the people in the boat as on the bank it lands at.)",
                      "(Those in the boat count as being on the bank where it lands.)"]],
               ["What is the fewest number of crossings?", "How few crossings can get everyone across?",
                "How many crossings does it take at least?", "What's the smallest number of boat trips that does it?"], front=0.2)

    def other(r2):
        N2, K2, d2 = pick(r2, [o for o in _MC_SIZES if o[:2] != (N, K)])
        if N2 == N:
            asks = [f"And if the boat held {K2}?", f"What if the boat took {K2} at a time?", f"With a boat for {K2}, how many crossings?",
                    f"Same people, but room for {K2} in the boat?"]
        elif K2 == K:
            asks = [f"And with {N2} of each?", f"What about {N2} {A} and {N2} {B}?", f"And if there were {N2} {A} and {N2} {B}?",
                    f"Same boat, {N2} of each: how many crossings?"]
        else:
            asks = [f"And with {N2} of each and a boat for {K2}?", f"What about {N2} {A} and {N2} {B}, the boat holding {K2}?",
                    f"Same rules, but {N2} {A}, {N2} {B} and room for {K2} in the boat?"]
        return Problem(ask=_sp(r2, asks), program=_mc_prog(N2, K2), expect=str(d2),
                       say=_sp(r2, [f"Then {plural(d2, 'crossing')}.", f"{plural(d2, 'crossing')}.",
                                    f"That takes {plural(d2, 'crossing')}.", f"{plural(d2, 'crossing')} at the least."]))

    return Problem(ask=ask, program=_mc_prog(N, K), expect=str(d),
                   say=_sp(rng, [f"{plural(d, 'crossing')}.", f"It takes {plural(d, 'crossing')} at least.",
                                 f"The fewest is {plural(d, 'crossing')}.", f"{plural(d, 'crossing')}, and no fewer will do.",
                                 f"At least {plural(d, 'crossing')}.", f"They need {plural(d, 'crossing')}.",
                                 f"<Everyone|All of them> can be across after {plural(d, 'crossing')}.",
                                 f"{plural(d, 'crossing')} is the minimum."]),
                   follow=[other, other])


def _frog_moves(cells, start, goal):
    def nexts(s):
        out = []
        r = s[1]
        for i in range(cells):
            for j in range(cells):
                if r[j] == "_" and ((r[i] == "R" and j in (i + 1, i + 2)) or (r[i] == "L" and j in (i - 1, i - 2))):
                    t = list(r)
                    t[j], t[i] = r[i], "_"
                    out.append((f"{r[i]} from {i + 1} to {j + 1}", "".join(t)))
        return out
    path = _veri_search(("", start), nexts, lambda s: s[1] == goal)
    return [s[0] for s in path[1:]] if path else None


def _frog_prog(cells, start, goal):
    return (f'let path = search s from (did: "", r: "{start}") until s.r = "{goal}": [\n'
            f'  (did: join([get(s.r, i), "from", text(i), "to", text(j)], " "), '
            f'r: join([if k = i then "_" else if k = j then get(s.r, i) else get(s.r, k) for k in 1..length(s.r)], ""))\n'
            "  for i in 1..length(s.r), j in 1..length(s.r)\n"
            '  where get(s.r, j) = "_" and ((get(s.r, i) = "R" and (j = i + 1 or j = i + 2))'
            ' or (get(s.r, i) = "L" and (j = i - 1 or j = i - 2)))\n]\n')


@family("planning", 2)
def frogs(rng):
    """Counters on a row swap sides: slide into the gap or jump one counter (`search`)."""
    a, b = rng.choice([(1, 1), (1, 2), (2, 1), (2, 2), (2, 3), (3, 2), (3, 3), (1, 3), (3, 1)])
    cells = a + b + 1
    start, goal = "R" * a + "_" + "L" * b, "L" * b + "_" + "R" * a
    moves = _frog_moves(cells, start, goal)
    k = len(moves)
    prog = _frog_prog(cells, start, goal)
    thing, R1, R_, L1, L_ = pick(rng, [("frogs", "frog facing right", "frogs facing right", "frog facing left", "frogs facing left"),
                                       ("counters", "red counter", "red counters", "blue counter", "blue counters"),
                                       ("toads", "toad facing right", "toads facing right", "toad facing left", "toads facing left")])
    ask = _ask(rng, [[f"On a row of {cells} squares there are {plural(a, R1, R_)} on the left (marked R), an empty square, "
                      f"and {plural(b, L1, L_)} on the right (marked L): {start}.",
                      f"{_cap(thing)} sit in a row like this: {start}, with R for the {R_}, L for the {L_} and _ for the one gap.",
                      f"The row is {start}: R pieces on the left, L pieces on the right, _ the empty square."],
                     ["R ones only move right and L ones only move left.", "R pieces may only go right, L pieces only left.",
                      "Nothing moves backwards: R goes right, L goes left."],
                     ["Each move either slides one into the empty square next to it or jumps over one into the empty square just beyond.",
                      "A move is a step into the empty square beside it, or a hop over a single neighbour into the empty square.",
                      "A piece can step into the gap next to it or jump over exactly one piece into the gap."]],
               [f"What is the fewest number of moves to reach {goal}?", f"How many moves does it take at least to get to {goal}?",
                f"How few moves swap the sides to make {goal}?", f"In how few moves can the row become {goal}?"])

    def lst(r2):
        return Problem(ask=_sp(r2, ["What are the moves?", "Can you list the moves?", "Which moves, in order?",
                                    "And what exactly are the moves?", "Show me the moves one by one.",
                                    "Which piece moves where, step by step?", "Walk me through the moves."]),
                       program=prog + 'answer [s.did for s in path where s.did != ""]', expect=_vl(moves),
                       say=_sp(r2, [f"{_cap(_say_moves(moves))}.", f"The moves: {_say_moves(moves)}.", f"In order: {_say_moves(moves)}."]))

    def bigger(r2):
        a2, b2 = pick(r2, [x for x in [(1, 1), (1, 2), (2, 1), (2, 2), (2, 3), (3, 2), (3, 3), (4, 4), (4, 3)] if x != (a, b)])
        c2 = a2 + b2 + 1
        s2, g2 = "R" * a2 + "_" + "L" * b2, "L" * b2 + "_" + "R" * a2
        m2 = _frog_moves(c2, s2, g2)
        return Problem(ask=_sp(r2, [f"And with {a2} on the left and {b2} on the right?", f"What about {s2}?",
                                    f"How many moves for {s2} to become {g2}?", f"Same rules, starting from {s2}?",
                                    f"And if the row were {s2}?", f"What's the fewest for {s2}?"]),
                       program=_frog_prog(c2, s2, g2) + "answer length(path) - 1", expect=str(len(m2)),
                       say=_sp(r2, [f"{plural(len(m2), 'move')}.", f"Then it takes {plural(len(m2), 'move')}."]))

    return Problem(ask=ask, program=prog + "answer length(path) - 1", expect=str(k),
                   say=_sp(rng, [f"{plural(k, 'move')}.", f"It takes {plural(k, 'move')}.", f"The fewest is {plural(k, 'move')}.",
                                 f"At least {plural(k, 'move')}.", f"{plural(k, 'move')}, no fewer.",
                                 f"You need {plural(k, 'move')}.", f"<The swap takes|Swapping them takes> {plural(k, 'move')}.",
                                 f"{plural(k, 'move')} is the minimum."]),
                   follow=([lst] if k <= 10 else []) + [bigger])


@family("planning", 2)
def sliding(rng):
    """A 2 by 3 sliding puzzle: which tiles to slide, in the fewest moves (`search`)."""
    goal = (1, 2, 3, 4, 5, 0)

    def nb(i):
        return [j for j in range(6) if abs(i - j) == 3 or (abs(i - j) == 1 and i // 3 == j // 3)]
    while True:
        b = list(goal)
        for _ in range(rng.randint(3, 14)):
            z = b.index(0)
            j = pick(rng, nb(z))
            b[z], b[j] = b[j], 0
        start = tuple(b)

        def nexts(s):
            v = s[1]
            out = []
            for i in range(6):
                for j in range(6):
                    if v[i] == 0 and j in nb(i):
                        w = list(v)
                        w[i], w[j] = v[j], 0
                        out.append((str(v[j]), tuple(w)))
            return out
        path = _veri_search(("", start), nexts, lambda s: s[1] == goal)
        if path and 3 <= len(path) - 1 <= 12:
            break
    moves = [s[0] for s in path[1:]]
    prog = (f'let path = search s from (did: "", b: {_vl(list(start))}) until s.b = [1, 2, 3, 4, 5, 0]: [\n'
            "  (did: text(get(s.b, j)), b: [if k = i then get(s.b, j) else if k = j then 0 else get(s.b, k) for k in 1..6])\n"
            "  for i in 1..6, j in 1..6\n"
            "  where get(s.b, i) = 0 and (abs(i - j) = 3 or (abs(i - j) = 1 and (i - 1) div 3 = (j - 1) div 3))\n]\n")
    row = lambda v: " ".join("_" if x == 0 else str(x) for x in v)
    top, bot = row(start[:3]), row(start[3:])
    ask = _ask(rng, [[f"A sliding puzzle has 2 rows of 3: the top row is {top} and the bottom row is {bot}, with _ the empty space.",
                      f"2 by 3 sliding tiles: top row {top}, bottom row {bot} (_ is the gap).",
                      f"My sliding puzzle has 2 rows of 3 tiles. Top: {top}. Bottom: {bot}. The _ is the empty spot."],
                     ["A move slides a tile next to the space into it.", "Slide tiles into the gap one at a time.",
                      "Each move pushes one tile beside the gap into it."],
                     ["The goal is 1 2 3 on top and 4 5 _ below.", "I want to end with 1 2 3 over 4 5 _.",
                      "It is solved when the rows read 1 2 3 and 4 5 _."]],
               ["Which tiles do I slide, in order, in the fewest moves?", "What is the shortest sequence of tiles to slide?",
                "List the tiles to slide, in order, for the quickest solution.", "How do I solve it fastest?"])

    def count(r2):
        return Problem(ask=_sp(r2, _FEWEST), program=prog + "answer length(path) - 1", expect=str(len(moves)),
                       say=_sp(r2, [f"{plural(len(moves), 'move')}.", f"It takes {plural(len(moves), 'move')}."]))

    def first(r2):
        return Problem(ask=_sp(r2, ["Which tile do I move first?", "What's the first move?", "And which tile goes first?"]),
                       program=prog + 'answer first([s.did for s in path where s.did != ""])', expect=f'"{moves[0]}"',
                       say=_sp(r2, [f"Tile {moves[0]} first.", f"Start by sliding {moves[0]}.", f"First, slide {moves[0]}."]))

    return Problem(ask=ask, program=prog + 'answer [s.did for s in path where s.did != ""]', expect=_vl(moves),
                   say=_sp(rng, [f"Slide {_and(moves)}, in that order.", f"Slide the tiles {', '.join(moves)}.",
                                 f"Move {', then '.join(moves)}.", f"The tiles to slide, in order: {', '.join(moves)}.",
                                 f"In order: {', '.join(moves)}.", f"<Push|Slide> {', '.join(moves)}, and it's solved."]),
                   follow=[count, first])


@family("planning", 2)
def lights_out(rng):
    """Lamps in a row; pressing one flips it and its neighbours. The fewest presses to turn all off (`search`)."""
    def solve(on):
        n = len(on)

        def nexts(s):
            return [(f"lamp {p}", tuple(1 - s[1][k] if abs(k + 1 - p) <= 1 else s[1][k] for k in range(n)))
                    for p in range(1, n + 1)]
        path = _veri_search(("", on), nexts, lambda s: not any(s[1]))
        return [s[0] for s in path[1:]] if path else None

    def prog(on):
        n = len(on)
        return (f'let path = search s from (did: "", on: {_vl(list(on))}) until s.on = {_vl([0] * n)}: [\n'
                f'  (did: join(["lamp", text(p)], " "), on: [if abs(k - p) <= 1 then 1 - get(s.on, k) else get(s.on, k) for k in 1..{n}])\n'
                f"  for p in 1..{n}\n]\n")
    while True:
        n = rng.choice([3, 4, 4, 5])
        on = tuple(rng.randint(0, 1) for _ in range(n))
        moves = solve(on) if any(on) else None
        if moves and len(moves) >= 2:
            break
    state = ", ".join(f"lamp {i + 1} {'on' if x else 'off'}" for i, x in enumerate(on))
    lit = [str(i + 1) for i, x in enumerate(on) if x]
    ask = _ask(rng, [[f"{n} lamps stand in a row, numbered 1 to {n}: {state}.",
                      f"There are {n} lamps in a row (1 to {n}). Lamp{'s' if len(lit) > 1 else ''} {_and(lit)} "
                      f"{'are' if len(lit) > 1 else 'is'} on, the rest off.",
                      f"A row of {n} lamps, numbered from 1: {state}."],
                     ["Pressing a lamp's button flips that lamp and the lamps right next to it.",
                      "Each press flips the lamp pressed and its neighbours.",
                      "A press switches one lamp and the lamps on either side of it, on to off and off to on."]],
               ["Which buttons do I press to turn every lamp off, with as few presses as possible?",
                "What's the shortest way to switch them all off?", "Fewest presses to get them all off?",
                "How do I turn them all off in the fewest presses?"])

    def count(r2):
        return Problem(ask=_sp(r2, ["How many presses is that?", "So how many presses in all?", "Count the presses.",
                                    "And that's how many presses?", "How many presses does it take?"]),
                       program=prog(on) + "answer length(path) - 1", expect=str(len(moves)),
                       say=_sp(r2, [f"{plural(len(moves), 'press', 'presses')}.", f"Just {plural(len(moves), 'press', 'presses')}."]))

    def other(r2):
        for _ in range(20):
            i = r2.randrange(n)
            on2 = tuple(1 - x if k == i else x for k, x in enumerate(on))
            m2 = solve(on2) if any(on2) else None
            if m2:
                return Problem(ask=_sp(r2, [f"And if lamp {i + 1} were {'on' if on2[i] else 'off'} too?" if on2[i] else
                                            f"And if lamp {i + 1} were off instead?",
                                            f"What if lamp {i + 1} started {'on' if on2[i] else 'off'}?",
                                            f"Suppose lamp {i + 1} is {'on' if on2[i] else 'off'} at the start. Which presses then?"]),
                               program=prog(on2) + 'answer [s.did for s in path where s.did != ""]', expect=_vl(m2),
                               say=_sp(r2, [f"Then press {_and(m2)}.", f"Press {', then '.join(m2)}."]))
        return count(r2)

    return Problem(ask=ask, program=prog(on) + 'answer [s.did for s in path where s.did != ""]', expect=_vl(moves),
                   say=_sp(rng, [f"Press {_and(moves)}.", f"<Press|Hit> {', then '.join(moves)}.",
                                 f"The fewest presses: {_and(moves)}.", f"{_cap(_and(moves))}, and they're all off.",
                                 f"Press {', '.join(moves)}; every lamp ends up off.", f"Just press {_and(moves)}.",
                                 f"Pressing {_and(moves)} turns everything off.", f"Go {', '.join(moves)}."]),
                   follow=[count, other])

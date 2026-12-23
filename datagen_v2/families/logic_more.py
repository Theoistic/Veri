"""More logic and deduction puzzles, beside those in logic_planning.py: code breakers, four houses with three
attributes, jobs and cities, wrongly labelled boxes, a round table, statements that count true statements, creatures
that lie on some days, if-then reasoning, necessary and sufficient conditions, syllogisms, tournament tables, number
pairs, locks, odd ones out, number rules, hats, culprits among liars, height and age, birthdays, talk slots, a
multiplication cryptarithm and truth tables.

Every puzzle is drawn from its solution: the hidden answer first, then clues that are true of it, added until a brute
force solver written here leaves exactly one answer, and the clues that are not needed dropped again. Questions of
"does it follow" are decided by going through every case in Python. None of this asks Veri.
"""

from __future__ import annotations

import itertools

from core import CITIES, Problem, an, and_list, family, ident, people, pick, plural, spin

# ------------------------------------------------------------------------------------------------- helpers


def _cap(s: str) -> str:
    return s[:1].upper() + s[1:]


def _orl(xs) -> str:
    return and_list(xs, "or")


def _vlist(xs) -> str:
    """A list as Veri prints it: ["a", "b"] for texts, [1, 2] for numbers, [true] for booleans."""
    def one(x):
        if isinstance(x, bool):
            return "true" if x else "false"
        if isinstance(x, str):
            return f'"{x}"'
        if isinstance(x, (list, tuple)):
            return _vlist(x)
        return str(x)
    return "[" + ", ".join(one(x) for x in xs) + "]"


def _tf(b: bool) -> str:
    return "true" if b else "false"


def _block(rng, texts) -> str:
    """Clues (each a clause starting in lower case) written out in one of several ways."""
    texts = list(texts)
    k = rng.randrange(4)
    if k == 0 or len(texts) == 1:
        return " ".join(_cap(t) + "." for t in texts)
    if k == 1:
        return spin(rng, "<Clues|The clues|Here is what we know|What we know|The facts>:") + " " + "; ".join(texts) + "."
    if k == 2:
        return spin(rng, "<We know|We are told|It is known|You know>") + " " + and_list(["that " + t for t in texts]) + "."
    return " ".join(_cap(t) + "." for t in texts[:-1]) + " " + spin(rng, "<Also|And finally|Last|Finally>,") + " " + texts[-1] + "."


def _sl(rng, text: str) -> str:
    """spin, keeping the first letter as written: for a clause that goes inside a sentence."""
    return spin(rng, "@" + text)[1:]


def _clue(text, veri, test, vs=()):
    """A clue: its words, its Veri condition, its test on a candidate and the names it talks about."""
    return (text, veri, test, tuple(vs))


def _fits(cands, clues):
    return [x for x in cands if all(c[2](x) for c in clues)]


def _settle(rng, cands, pool, keep=(), most=None):
    """Clues from the pool, each one cutting the candidates left, until one is left; then the ones not needed are
    dropped. None when the pool can't pin one down or more than `most` clues are needed."""
    pool = list(pool)
    rng.shuffle(pool)
    chosen, alive = list(keep), _fits(cands, keep)
    for c in pool:
        if len(alive) == 1:
            break
        left = [x for x in alive if c[2](x)]
        if 0 < len(left) < len(alive):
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
    if most and len(chosen) > most:
        return None
    rng.shuffle(chosen)
    return chosen


def _search(groups, clues, limit=2):
    """Solutions of the clues, up to `limit`. A group is (names, values, distinct): the names take values from the
    list, all different when `distinct`. A clue is tested as soon as every name it talks about has a value."""
    where = {v: i for i, (vs, _, _) in enumerate(groups) for v in vs}
    by = [[] for _ in groups]
    for c in clues:
        by[max(where[v] for v in c[3]) if c[3] else 0].append(c[2])
    out, cur = [], {}

    def rec(i):
        if i == len(groups):
            out.append(dict(cur))
            return len(out) >= limit
        vs, dom, dis = groups[i]
        for vals in (itertools.permutations(dom, len(vs)) if dis else itertools.product(dom, repeat=len(vs))):
            cur.update(zip(vs, vals))
            if all(t(cur) for t in by[i]) and rec(i + 1):
                return True
        return False

    rec(0)
    return out


def _pin(rng, solve, pool, keep=(), most=None):
    """As _settle, for puzzles too big to list: `solve(clues, limit)` gives up to `limit` solutions."""
    pool = list(pool)
    rng.shuffle(pool)
    chosen = list(keep)
    n = len(solve(chosen, 2))
    for c in pool:
        if n == 1:
            break
        chosen.append(c)
        n = len(solve(chosen, 2))
    if n != 1:
        return None
    for c in list(chosen):
        if c in keep:
            continue
        rest = [d for d in chosen if d is not c]
        if len(solve(rest, 2)) == 1:
            chosen = rest
    if most and len(chosen) > most:
        return None
    rng.shuffle(chosen)
    return chosen


def _lines(head, conds, word="find", binders="") -> str:
    """answer find <binders> / where ... / and ..."""
    conds = list(conds) or ["true"]
    out = [f"answer {word} {binders}", f"  where {conds[0]}"] + [f"    and {c}" for c in conds[1:]]
    return head + "\n".join(out)


# A follow-up that removes one clue and counts what then fits, one that asks whether the answer is the only one,
# and one that swaps a clue for another and solves again. `count(clues)` gives the number of solutions,
# `prog(clues, word)` the program, `sols(clues, limit)` the solutions.

def _drop_fu(clues, count, prog, things):
    def f(r):
        k = r.randrange(len(clues))
        rest = clues[:k] + clues[k + 1:]
        n = count(rest)
        c = clues[k][0]
        one, many = things
        return Problem(
            ask=spin(r, pick(r, [
                f"<Without|Leaving out> the clue that {c}, how many {many} would <fit|work|be possible>?",
                f"<And|OK, and> if we didn't know that {c}? How many {many} would <fit|work> then?",
                f"Suppose <nobody told us|we never learned> that {c}. How many {many} <would be possible|could there be>?",
                f"How many {many} <are there|would there be> <if we drop|without> the clue that {c}?",
                f"<Now|And now> forget that {c}. <How many {many} fit the rest|In how many ways could the rest work out>?",
            ])),
            program=prog(rest, "count"), expect=str(n),
            say=[spin(r, f"<Then|Without it,|In that case> <there would be|you'd have> {plural(n, one, many)}."),
                 spin(r, f"{plural(n, one, many)} <would fit|would then fit|fit the other clues>."),
                 spin(r, f"<The count is|That gives> {n}<.| {many if n != 1 else one}.>")])
    return f


def _only_fu(clues, prog, things):
    one, many = things
    return lambda r: Problem(
        ask=spin(r, pick(r, ["Is that the only <answer|solution|way>?", "Could there be another <solution|answer>?",
                             f"Is it the only {one} that <works|fits>?", f"<Are you sure|Can you check> no other {one} fits?",
                             "<And|But> is it unique?", f"How many {many} fit <all the clues|every clue>?"])),
        program=prog(clues, "count"), expect="1",
        say=[spin(r, f"Exactly 1 {one} fits every clue, so <it is unique|there is no other|that is the only one>."),
             spin(r, f"<The count is 1|Just 1 {one} fits>: <no other {one} works|it is the only one>."),
             spin(r, f"Only 1 {one} <works|fits>, so <it is the only one|there is no second answer>.")])


def _swap_fu(rng, clues, pool_of, sols, prog, expect_of, tell):
    """A follow-up that replaces one clue with another that is true of a different solution, if one pins it down."""
    order = list(range(len(clues)))
    rng.shuffle(order)
    for k in order[:3]:
        rest = clues[:k] + clues[k + 1:]
        alive = sols(rest, 40)
        if len(alive) < 2 or len(alive) >= 40:
            continue
        other = pick(rng, alive[1:] if len(alive) > 1 else alive)
        if all(other == s for s in alive[:1]):
            continue
        cands = [c for c in pool_of(other) if c[2](other)]
        rng.shuffle(cands)
        for c in cands[:12]:
            got = [s for s in alive if c[2](s)]
            if len(got) == 1 and got[0] == other and not c[2](sols(clues, 1)[0]):
                new = rest[:k] + [c] + rest[k:]
                old = clues[k][0]

                def f(r, c=c, new=new, old=old, other=other):
                    return Problem(
                        ask=spin(r, pick(r, [
                            f"<What if|And what if>, instead of the clue that {old}, we knew that {c[0]}?",
                            f"<Now|OK, now> change one clue: not that {old}, but that {c[0]}. <What then|What is the answer then|How does it work out now>?",
                            f"Suppose we <learn|find out> that {c[0]}, and not that {old}. <What's the answer now|How does it work out then>?",
                            f"And if the clue were that {c[0]} instead of that {old}?",
                        ])),
                        program=prog(new, "find"), expect=expect_of(other), say=tell(r, other))
                return f
    return None


# ------------------------------------------------------------------------------------------------- code breaker

_FEED = {
    (0, 0): ["nothing is correct", "none of its digits is in the code", "no digit is right"],
    (1, 0): ["1 digit is right and in the right place", "1 digit is correct and well placed",
             "exactly 1 digit is correct and in its right position"],
    (0, 1): ["1 digit is right but in the wrong place", "1 digit is correct but wrongly placed",
             "exactly 1 digit is in the code, but not in that position"],
    (0, 2): ["2 digits are right but both are in the wrong place", "2 digits are correct but wrongly placed"],
    (1, 1): ["2 digits are right, but only 1 of them is in the right place",
             "1 digit is right and in place, and another is right but in the wrong place"],
    (2, 0): ["2 digits are right and in the right places", "2 digits are correct and well placed"],
    (0, 3): ["all 3 digits are right but all are in the wrong places",
             "all 3 digits are in the code, but none is in the right place"],
    (1, 2): ["all 3 digits are right, but only 1 is in the right place"],
}
_CODES = list(itertools.permutations(range(10), 3))


def _score(g, k):
    p = sum(a == b for a, b in zip(g, k))
    return p, len(set(g) & set(k)) - p


@family("logic", 3)
def code_breaker(rng):
    while True:
        code = pick(rng, _CODES)
        guesses = rng.sample([g for g in _CODES if g != code], 40)
        pool = []
        for g in guesses:
            fb = _score(g, code)
            if fb not in _FEED:
                continue
            s = "".join(map(str, g))
            text = f"{s}: {pick(rng, _FEED[fb])}"
            pool.append(_clue(text, f"score({_vlist(g)}, [a, b, c]) = [{fb[0]}, {fb[0] + fb[1]}]",
                              lambda k, g=g, fb=fb: _score(g, k) == fb))
        clues = _settle(rng, _CODES, pool, most=5)
        if clues and len(clues) >= 3:
            break
    cs = "-".join(map(str, code))  # the digits as Veri prints them, one by one
    head = ("-- score: [digits in the right place, digits in the code at all]\n"
            "define score(g: List of Int, k: List of Int) gives List of Int = "
            "[count i in 1..3 where get(g, i) = get(k, i), count x in g where k contains x]\n")

    def prog(cl, word="find"):
        return _lines(head, ["distinct(a, b, c)"] + [c[1] for c in cl], word, "a, b, c in 0..9")

    setting = pick(rng, [
        "<A lock|A padlock|A safe> has a 3-digit code <made of|with> 3 different digits<| from 0 to 9>.",
        "<I'm trying to open|I need to open|We're stuck on> a <lock|padlock|safe> whose code is 3 different digits.",
        "The code <of|for> <a lock|the safe|the box> is 3 digits, all different<| (0 is allowed)>.",
        "<Here is|Try> a code puzzle: <the code|a secret code> is 3 different digits.",
    ])
    hint = pick(rng, ["<Some guesses|The hints|The clues>, <each with what it got right|with feedback>:",
                      "<Here are|These are> <some guesses|a few tries> and <the feedback|what each one got right>:",
                      "For each guess<,|> we know how <close|good> it <is|was>:"])
    q = pick(rng, ["What is the code?", "<What's|Which is> the code?", "Can you <crack|find|work out> the code?",
                   "<Work out|Find> the code.", "<Which|What> 3 digits open it<|, in order>?"])
    clue_txt = " ".join(_cap(c[0]) + "." for c in clues) if rng.random() < 0.6 else "; ".join(c[0] for c in clues) + "."
    d1, d2, d3 = code
    tell = [spin(rng, f"The code is {cs}."), spin(rng, f"<It's|It must be> {cs}<.|: no other code fits every hint.>"),
            spin(rng, f"<Only|Just> {cs} fits <all the hints|every guess's feedback>, so <that's the code|the code is {cs}>."),
            spin(rng, f"<The lock opens with|Use> {d1}, {d2} and {d3}<|, in that order>.")]

    def which(r):
        k = r.randrange(len(clues))
        rest = clues[:k] + clues[k + 1:]
        fit = _fits(_CODES, rest)
        shown = clues[k][0].split(":")[0]
        if len(fit) <= 6:
            return Problem(
                ask=spin(r, f"<Which codes|What codes> would <fit|be possible> <without|if we didn't have> the hint for {shown}?"),
                program="define score(g: List of Int, k: List of Int) gives List of Int = "
                        "[count i in 1..3 where get(g, i) = get(k, i), count x in g where k contains x]\n"
                        f"answer [[a, b, c] for a, b, c in 0..9 where distinct(a, b, c) and "
                        + " and ".join(c[1] for c in rest) + "]",
                expect=_vlist([list(x) for x in fit]),
                say=[spin(r, "<Then|Without it,> these codes would fit: " +
                     and_list(["-".join(map(str, x)) for x in fit]) + "."),
                     spin(r, "<These would fit|Possible codes then>: " + and_list(["-".join(map(str, x)) for x in fit]) + ".")])
        return Problem(
            ask=spin(r, f"How many codes would <fit|be possible> <without|if we didn't have> the hint for {shown}?"),
            program=prog(rest, "count"), expect=str(len(fit)),
            say=[spin(r, f"<Then|Without it,> {len(fit)} codes would fit."), f"{len(fit)} codes."])

    return Problem(
        ask=spin(rng, f"{setting} {hint} {clue_txt} {q}"),
        program=prog(clues), expect=f"a = {code[0]}, b = {code[1]}, c = {code[2]}",
        say=tell,
        follow=[which, _only_fu(clues, prog, ("code", "codes"))],
    )


# ------------------------------------------------------------------------------------------------- four houses, three attributes

_HOUSE_ITEMS = {
    "colour": ["red", "blue", "green", "yellow", "white"],
    "pet": ["cat", "dog", "fish", "bird", "rabbit", "hamster"],
    "drink": ["tea", "coffee", "milk", "juice", "water", "cocoa"],
}


def _hx(kind, x, N):
    """Phrases for one thing in a house puzzle: its house, the person who has it, what is said of a person."""
    if kind == "person":
        return dict(house=f"{N[x]}'s house", who=N[x], pred=f"is {N[x]}", neg=f"isn't {N[x]}",
                    at=[f"{N[x]} lives in house {{k}}", f"{N[x]}'s house is number {{k}}"], short=N[x])
    if kind == "colour":
        return dict(house=f"the {x} house", who=pick_one([f"the person in the {x} house", f"whoever lives in the {x} house"], x),
                    pred=f"lives in the {x} house", neg=f"doesn't live in the {x} house",
                    at=[f"house {{k}} is {x}", f"the {x} house is number {{k}}"], short=x)
    if kind == "pet":
        return dict(house=pick_one([f"the house with the {x}", f"the {x}'s house"], x),
                    who=pick_one([f"the {x} owner", f"the person with the {x}"], x),
                    pred=pick_one([f"has the {x}", f"keeps the {x}"], x), neg=f"doesn't have the {x}",
                    at=[f"the {x} lives in house {{k}}", f"the {x} is in house {{k}}"], short=f"the {x}")
    return dict(house=pick_one([f"the {x} drinker's house", f"the house where they drink {x}"], x),
                who=f"the {x} drinker", pred=f"drinks {x}", neg=f"doesn't drink {x}",
                at=[f"they drink {x} in house {{k}}", f"the {x} drinker lives in house {{k}}"], short=x)


def pick_one(xs, key):
    """One of the forms, always the same one for the same thing (so one puzzle names a thing one way)."""
    return xs[sum(map(ord, key)) % len(xs)]


@family("logic", 3)
def four_houses(rng):
    kinds = sorted(rng.sample(["person", "colour", "pet", "drink"], 3), key=["person", "colour", "pet", "drink"].index)
    names = people(rng, 4)
    N = {ident(p): p for p in names}
    items = {k: (list(N) if k == "person" else rng.sample(_HOUSE_ITEMS[k], 4)) for k in kinds}
    kind_of = {x: k for k in kinds for x in items[k]}
    P = {x: _hx(kind_of[x], x, N) for x in kind_of}
    truth = {}
    for k in kinds:
        truth.update(zip(items[k], rng.sample(range(1, 5), 4)))
    groups = [(items[k], [1, 2, 3, 4], True) for k in kinds]
    xs = [x for k in kinds for x in items[k]]

    def pool_of(t):
        out = []
        for x in xs:
            if rng.random() < 0.45:
                out.append(_clue(pick(rng, P[x]["at"]).format(k=t[x]), f"{x} = {t[x]}", lambda c, x=x, v=t[x]: c[x] == v, [x]))
            if t[x] in (1, 4) and rng.random() < 0.4:
                out.append(_clue(f"{P[x]['house']} is at one end of the row", f"({x} = 1 or {x} = 4)",
                                 lambda c, x=x: c[x] in (1, 4), [x]))
            if rng.random() < 0.2:
                k = pick(rng, [k for k in range(1, 5) if k != t[x]])
                out.append(_clue(f"{P[x]['house']} is not number {k}", f"{x} != {k}", lambda c, x=x, k=k: c[x] != k, [x]))
        for x, y in itertools.permutations(xs, 2):
            kx, ky = kind_of[x], kind_of[y]
            if kx != ky and (kx == "person" or (ky != "person" and rng.random() < 0.5)):
                if t[x] == t[y]:
                    out.append(_clue(f"{P[x]['who']} {P[y]['pred']}", f"{x} = {y}", lambda c, x=x, y=y: c[x] == c[y], [x, y]))
                elif rng.random() < 0.25:
                    out.append(_clue(f"{P[x]['who']} {P[y]['neg']}", f"{x} != {y}", lambda c, x=x, y=y: c[x] != c[y], [x, y]))
            if kx == ky:
                continue
            if t[x] + 1 == t[y] and rng.random() < 0.6:
                out.append(_clue(f"{P[x]['house']} is <directly|immediately|just> left of {P[y]['house']}",
                                 f"{x} + 1 = {y}", lambda c, x=x, y=y: c[x] + 1 == c[y], [x, y]))
            if abs(t[x] - t[y]) == 1 and xs.index(x) < xs.index(y) and rng.random() < 0.6:
                out.append(_clue(f"{P[x]['house']} is <next to|beside|next door to> {P[y]['house']}",
                                 f"abs({x} - {y}) = 1", lambda c, x=x, y=y: abs(c[x] - c[y]) == 1, [x, y]))
            if t[x] < t[y] - 1 and rng.random() < 0.3:
                out.append(_clue(f"{P[x]['house']} is somewhere left of {P[y]['house']}", f"{x} < {y}",
                                 lambda c, x=x, y=y: c[x] < c[y], [x, y]))
        return [(_sl(rng, c[0]),) + c[1:] for c in out]

    def sols(cl, limit=2):
        return _search(groups, cl, limit)

    clues = None
    while clues is None:
        clues = _pin(rng, sols, pool_of(truth), most=9)
    binders = ", ".join(xs) + " in 1..4"

    def prog(cl, word="find"):
        return _lines("-- each name is the number of its house, 1 to 4 from the left\n",
                      [f"distinct({', '.join(items[k])})" for k in kinds] + [c[1] for c in cl], word, binders)

    def expect_of(t):
        return ", ".join(f"{x} = {t[x]}" for x in xs)

    def per_house(t):
        return [f"house {h}: " + ", ".join(P[x]["short"] for x in xs if t[x] == h) for h in range(1, 5)]

    def tell(r, t):
        ph = per_house(t)
        return [spin(r, "<From the left|Left to right|House by house>:") + " " + "; ".join(ph) + ".",
                _cap("; ".join(ph)) + spin(r, "<.|. That is the only way it fits.|. No other arrangement works.>"),
                spin(r, "<It works out like this|Here's the answer|The arrangement>:") + " " + "; ".join(ph) + "."]

    noun = {"person": "owner", "colour": "colour", "pet": "pet", "drink": "drink"}
    lists = {"person": f"<the people are|the owners are|living there are> {and_list(names)}",
             "colour": f"the colours are {and_list(items.get('colour', ['']))}",
             "pet": f"the pets are {and_list(items.get('pet', ['']))}",
             "drink": f"the drinks are {and_list(items.get('drink', ['']))}"}
    setup = pick(rng, [
        "4 houses stand in a row, numbered 1 to 4 from the left.",
        "<There are|Picture> 4 houses in a row, numbered 1 to 4 <from left to right|starting on the left>.",
        "<A street has|On a street there are> 4 houses side by side, number 1 on the left and number 4 on the right.",
    ])
    each = ("<Every|Each> house has <one|a> different " + and_list([noun[k] for k in kinds]) + ": "
            + "; ".join(lists[k] for k in kinds) + ".")
    the3 = and_list(["the " + noun[k] for k in kinds])
    q = pick(rng, ["Work out " + the3 + " <for|of> every house.",
                   "<Who lives where|What is in each house>? Give " + the3 + " of each house.",
                   "<Solve the puzzle|Solve it|Find the full arrangement>: " + the3 + " for houses 1 to 4.",
                   "What <does each house have|is in each of the 4 houses>?",
                   "Which " + and_list([noun[k] for k in kinds]) + " <goes with|belong to> each house?"])
    t0 = truth
    focus = pick(rng, [x for x in xs if kind_of[x] != "person"] or xs)

    def one(r):
        h = t0[focus]
        mates = [P[x]["short"] for x in xs if t0[x] == h and x != focus]
        return Problem(
            ask=spin(r, pick(r, [f"So <where is|which house has> {P[focus]['short'] if kind_of[focus] != 'colour' else 'the ' + focus + ' house'}?"
                                 if kind_of[focus] != "colour" else f"So which number is the {focus} house?",
                                 f"<Just tell me|And>: which house <has|goes with> {P[focus]['short'] if kind_of[focus] != 'colour' else 'the colour ' + focus}?"])),
            program=prog(clues), expect=expect_of(t0),
            say=[spin(r, f"<It's|That's> house {h}, <together with|with> {and_list(mates)}."),
                 spin(r, f"House {h}<.|, which also has {and_list(mates)}.>")])

    fol = [_drop_fu(clues, lambda cl: len(sols(cl, 100000)), prog, ("arrangement", "arrangements")),
           _only_fu(clues, prog, ("arrangement", "arrangements")), one]
    sw = _swap_fu(rng, clues, pool_of, sols, prog, expect_of, tell)
    if sw:
        fol.append(sw)
    return Problem(
        ask=spin(rng, f"{setup} {each} {_block(rng, [c[0] for c in clues])} {q}"),
        program=prog(clues), expect=expect_of(truth), say=tell(rng, truth), follow=fol)


# ------------------------------------------------------------------------------------------------- jobs and cities

_JOBS = ["baker", "nurse", "pilot", "teacher", "chef", "doctor", "farmer", "painter", "lawyer", "plumber", "dentist",
         "florist"]
_TOWNS = [c for c in CITIES if c != "Split"]


@family("logic", 3)
def jobs_cities(rng):
    n = rng.choice([3, 3, 4])
    names = people(rng, n)
    N = {ident(p): p for p in names}
    ps = list(N)
    jobs = rng.sample(_JOBS, n)
    towns = rng.sample(_TOWNS, n)
    tv = [ident(t) for t in towns]
    T = dict(zip(tv, towns))
    lives = pick(rng, [("lives in", "doesn't live in", "the person from", "lives"), ("comes from", "doesn't come from", "the person from", "comes"),
                       ("works in", "doesn't work in", "the one who works in", "works")])
    truth = dict(zip(jobs, rng.sample(ps, n))) | dict(zip(tv, rng.sample(ps, n)))
    groups = [(jobs, ps, True), (tv, ps, True)]

    def pool_of(t):
        out = []
        for j in jobs:
            for p in ps:
                if t[j] != p and rng.random() < 0.5:
                    out.append(_clue(f"{N[p]} <is not|isn't> the {j}", f"{j} != {p}", lambda c, j=j, p=p: c[j] != p, [j]))
            if rng.random() < 0.25:
                out.append(_clue(f"{N[t[j]]} is the {j}", f"{j} = {t[j]}", lambda c, j=j, p=t[j]: c[j] == p, [j]))
            if rng.random() < 0.4:
                o = pick(rng, [p for p in ps if p != t[j]])
                a, b = sorted([t[j], o], key=ps.index)
                out.append(_clue(f"the {j} is either {N[a]} or {N[b]}", f"({j} = {a} or {j} = {b})",
                                 lambda c, j=j, a=a, b=b: c[j] in (a, b), [j]))
            for v in tv:
                if t[j] == t[v]:
                    out.append(_clue(f"the {j} {lives[0]} {T[v]}", f"{j} = {v}", lambda c, j=j, v=v: c[j] == c[v], [j, v]))
                elif rng.random() < 0.35:
                    out.append(_clue(f"the {j} {lives[1]} {T[v]}", f"{j} != {v}", lambda c, j=j, v=v: c[j] != c[v], [j, v]))
        for v in tv:
            for p in ps:
                if t[v] != p and rng.random() < 0.4:
                    out.append(_clue(f"{N[p]} {lives[1]} {T[v]}", f"{v} != {p}", lambda c, v=v, p=p: c[v] != p, [v]))
            if rng.random() < 0.25:
                out.append(_clue(f"{N[t[v]]} {lives[0]} {T[v]}", f"{v} = {t[v]}", lambda c, v=v, p=t[v]: c[v] == p, [v]))
        for p in ps:
            j = pick(rng, [j for j in jobs if t[j] != p])
            v = pick(rng, [v for v in tv if t[v] != p])
            if rng.random() < 0.3:
                out.append(_clue(f"{N[p]} is not the {j} and {lives[1]} {T[v]}", f"{j} != {p} and {v} != {p}",
                                 lambda c, j=j, v=v, p=p: c[j] != p and c[v] != p, [j, v]))
        return [(_sl(rng, c[0]),) + c[1:] for c in out]

    def sols(cl, limit=2):
        return _search(groups, cl, limit)

    clues = None
    while clues is None:
        clues = _pin(rng, sols, pool_of(truth), most=7)
    decl = f"type Person is {' or '.join(ps)}\n-- each job and each city names the person who has it\n"
    binders = ", ".join(jobs + tv) + " in Person"

    def prog(cl, word="find"):
        return _lines(decl, [f"distinct({', '.join(jobs)})", f"distinct({', '.join(tv)})"] + [c[1] for c in cl],
                      word, binders)

    def expect_of(t):
        return ", ".join(f"{x} = {t[x]}" for x in jobs + tv)

    def tell(r, t):
        each = [f"{N[p]} is the {next(j for j in jobs if t[j] == p)} and {lives[0]} {T[next(v for v in tv if t[v] == p)]}"
                for p in ps]
        return [_cap("; ".join(each)) + ".", spin(r, "<So|It works out like this|Here it is>:") + " " + "; ".join(each) + ".",
                _cap(and_list(each)) + spin(r, "<.|, and nothing else fits.|: no other match works.>")]

    setup = pick(rng, [
        f"{and_list(names)} <have|do> different jobs ({and_list(jobs)}) and each {lives[3]} <in|from> a different city "
        f"({and_list(towns)}).",
        f"<Three|Some|These> friends, {and_list(names)}, are {an(', a '.join(jobs[:-1]))} {', a '.join(jobs[:-1])} and {an(jobs[-1])} {jobs[-1]}, in some order. "
        f"<Each|And each> {lives[3]} <in|from> a different one of {and_list(towns)}.",
        f"<Each of|Every one of> {and_list(names)} has one of the jobs {and_list(jobs)}, and one of the cities "
        f"{and_list(towns)}: no two share a job or a city.",
    ]).replace(f" {lives[3]} <in|from>", f" {lives[3]} {'from' if lives[3] == 'comes' else 'in'}")
    if n == 4:
        setup = setup.replace("<Three|Some|These>", "<Four|Some|These>")
    q = pick(rng, ["Who <does what|has which job>, and <where|in which city>?",
                   "<Match|Work out> each person's job and city.",
                   "What <does each of them do|is each person's job>, and <which city goes with whom|where is each of them>?",
                   "<Find|Give> the job and the city of <each person|everyone>."])
    fol = [_drop_fu(clues, lambda cl: len(sols(cl, 100000)), prog, ("match", "matches")),
           _only_fu(clues, prog, ("match", "matches"))]
    sw = _swap_fu(rng, clues, pool_of, sols, prog, expect_of, tell)
    if sw:
        fol.append(sw)
    p0 = pick(rng, ps)

    def about(r):
        t = truth
        j = next(j for j in jobs if t[j] == p0)
        v = next(v for v in tv if t[v] == p0)
        return Problem(ask=spin(r, f"<So|And> what about {N[p0]}<?|: what job, and which city?>"),
                       program=prog(clues), expect=expect_of(t),
                       say=[spin(r, f"{N[p0]} is the {j} and {lives[0]} {T[v]}."),
                            spin(r, f"<The|That's the> {j}, <in|from> {T[v]}.")])
    fol.append(about)
    return Problem(ask=spin(rng, f"{setup} {_block(rng, [c[0] for c in clues])} {q}"),
                   program=prog(clues), expect=expect_of(truth), say=tell(rng, truth), follow=fol)


# ------------------------------------------------------------------------------------------------- labelled boxes

_BOX_THEMES = [
    # contents, mixed name, what is drawn, "a fruit"
    (["apples", "oranges", "pears"], "{x}", {"apples": "an apple", "oranges": "an orange", "pears": "a pear"}, "a fruit"),
    (["red", "blue", "green"], "{x} marbles", {"red": "a red marble", "blue": "a blue marble", "green": "a green marble"},
     "a marble"),
    (["mints", "toffees", "jellies"], "{x}", {"mints": "a mint", "toffees": "a toffee", "jellies": "a jelly"}, "a sweet"),
    (["black", "white", "grey"], "{x} socks", {"black": "a black sock", "white": "a white sock", "grey": "a grey sock"},
     "a sock"),
]


@family("logic", 2)
def labelled_boxes(rng):
    kinds, form, drawn, one = pick(rng, _BOX_THEMES)
    n = rng.choice([3, 3, 4])
    pure = kinds[:n - 1]
    vals = pure + ["mixed"]
    say_of = lambda x: "mixed" if x == "mixed" else form.format(x=x)
    mode = rng.choice(["wrong", "wrong", "one"])
    bs = [f"box{i}" for i in range(1, n + 1)]
    cands = [dict(zip(bs, p)) for p in itertools.permutations(vals)]
    while True:
        labels = dict(zip(bs, rng.sample(vals, n)))
        truth = pick(rng, cands)
        right = sum(truth[b] == labels[b] for b in bs)
        if right == (0 if mode == "wrong" else 1):
            break
    rule = ((lambda c: all(c[b] != labels[b] for b in bs)) if mode == "wrong" else
            (lambda c: sum(c[b] == labels[b] for b in bs) == 1))
    base = [x for x in cands if rule(x)]
    pool = []
    for i, b in enumerate(bs, 1):
        got = [k for k in pure if truth[b] in (k, "mixed")]
        for k in got:
            pool.append(_clue(f"<you take|you pull|someone takes> {drawn[k]} out of box {i}<| without looking>",
                              f"({b} = {k} or {b} = mixed)", lambda c, b=b, k=k: c[b] in (k, "mixed")))
        for x in vals:
            if x != truth[b] and rng.random() < 0.3:
                pool.append(_clue(f"box {i} <does not hold|doesn't contain> " + ("the mixed ones" if x == "mixed" else
                                                                                   "only " + say_of(x)), f"{b} != {x}",
                                  lambda c, b=b, x=x: c[b] != x))
        if truth[b] == "mixed" and rng.random() < 0.3:
            pool.append(_clue(f"2 different kinds come out of box {i}", f"{b} = mixed", lambda c, b=b: c[b] == "mixed"))
    pool = [(_sl(rng, c[0]),) + c[1:] for c in pool]
    clues = _settle(rng, base, pool, most=3)
    if clues is None or len(base) == 1 and rng.random() < 0.7:
        return labelled_boxes(rng)
    decl = f"type Box is {' or '.join(vals)}\n-- each name is what that box really holds\n"
    rule_v = (" and ".join(f"{b} != {labels[b]}" for b in bs) if mode == "wrong" else
              f"(count x in [{', '.join(f'{b} = {labels[b]}' for b in bs)}] where x) = 1")

    def prog(cl, word="find"):
        return _lines(decl, [f"distinct({', '.join(bs)})", rule_v] + [c[1] for c in cl], word, ", ".join(bs) + " in Box")

    sols_of = lambda cl: [x for x in base if all(c[2](x) for c in cl)]
    lab = "; ".join(f"box {i} says \"{say_of(labels[b])}\"" for i, b in enumerate(bs, 1))
    lab2 = ", ".join(f"box {i} \"{say_of(labels[b])}\"" for i, b in enumerate(bs, 1))
    things = and_list([say_of(x) for x in pure])
    setup = pick(rng, [
        f"There are {n} boxes. One holds only {things.replace(' and ', ' and one only ', 1) if n == 3 else 'one kind each of ' + things}, "
        f"and one holds a mix.",
        f"{n} boxes: <each|every one> holds either just 1 kind ({things}) or a mix, and no 2 boxes hold the same.",
    ]) if False else f"<There are|We have|I have> {n} boxes. <Each|Every one> holds <only|just> {_orl([say_of(x) for x in pure])}, or a mix, and no 2 boxes hold the same thing."
    labels_txt = pick(rng, [f"The labels: {lab}.", f"They are labelled {lab2}.", f"<Labels|On the lids>: {lab2}."])
    rule_t = (pick(rng, ["Every label is wrong.", "All the labels are wrong.", "<But|Sadly,> every label is wrong.",
                         "Not one label is right."]) if mode == "wrong" else
              pick(rng, ["Exactly 1 label is right.", "Only 1 of the labels is correct.", "Just 1 label is true."]))
    q = pick(rng, ["What is in each box?", "What does each box really hold?", "<Work out|Find> what each box holds.",
                   "Which box holds what?"])
    t0 = next(x for x in base if all(c[2](x) for c in clues))

    def tell(r, t):
        each = [f"box {i} holds {'the mix' if t[b] == 'mixed' else 'only ' + say_of(t[b])}" for i, b in enumerate(bs, 1)]
        return [_cap(and_list(each)) + ".", spin(r, "<So|It turns out|Then>:") + " " + "; ".join(each) + ".",
                _cap("; ".join(each)) + spin(r, "<.|. Nothing else fits.>")]

    def no_clue(r):
        n2 = len(base)
        return Problem(
            ask=spin(r, f"<And|But> <without|if we had no> {'clue' if len(clues) == 1 else 'clues'} <from the boxes|about what came out>, "
                        f"how many ways would fit <the labels|the rule about the labels>?"),
            program=prog([], "count"), expect=str(n2),
            say=[spin(r, f"<Then|With the labels alone,> {plural(n2, 'way', 'ways')} would fit."),
                 spin(r, f"{plural(n2, 'way', 'ways')}<.| would be possible.>")])
    fol = [_only_fu(clues, prog, ("way", "ways")), no_clue]
    return Problem(ask=spin(rng, f"{setup} {labels_txt} {rule_t} {_block(rng, [c[0] for c in clues])} {q}"),
                   program=prog(clues), expect=", ".join(f"{b} = {t0[b]}" for b in bs), say=tell(rng, t0), follow=fol)


# ------------------------------------------------------------------------------------------------- round table

@family("logic", 3)
def round_table(rng):
    n = rng.choice([5, 6, 6])
    names = people(rng, n)
    N = {ident(p): p for p in names}
    vs = list(N)
    truth = dict(zip(vs, rng.sample(range(1, n + 1), n)))
    groups = [(vs, list(range(1, n + 1)), True)]
    seat = pick(rng, ["chair", "seat", "place"])

    def nxt(a, b):
        return abs(a - b) in (1, n - 1)

    def pool_of(t):
        out = []
        for a in vs:
            if rng.random() < 0.35:
                out.append(_clue(f"{N[a]} <sits in|has> {seat} {t[a]}", f"{a} = {t[a]}", lambda c, a=a, k=t[a]: c[a] == k, [a]))
            if rng.random() < 0.2:
                k = pick(rng, [k for k in range(1, n + 1) if k != t[a]])
                out.append(_clue(f"{N[a]} is not in {seat} {k}", f"{a} != {k}", lambda c, a=a, k=k: c[a] != k, [a]))
        for a, b in itertools.permutations(vs, 2):
            if vs.index(a) < vs.index(b):
                if nxt(t[a], t[b]) and rng.random() < 0.7:
                    out.append(_clue(f"{N[a]} sits <next to|beside> {N[b]}", f"(abs({a} - {b}) = 1 or abs({a} - {b}) = {n - 1})",
                                     lambda c, a=a, b=b: nxt(c[a], c[b]), [a, b]))
                if not nxt(t[a], t[b]) and rng.random() < 0.4:
                    out.append(_clue(f"{N[a]} <does not sit|doesn't sit> next to {N[b]}",
                                     f"abs({a} - {b}) != 1 and abs({a} - {b}) != {n - 1}",
                                     lambda c, a=a, b=b: not nxt(c[a], c[b]), [a, b]))
                if n == 6 and abs(t[a] - t[b]) == 3:
                    out.append(_clue(f"{N[a]} sits <directly opposite|right across the table from> {N[b]}", f"abs({a} - {b}) = 3",
                                     lambda c, a=a, b=b: abs(c[a] - c[b]) == 3, [a, b]))
            if t[b] == t[a] % n + 1 and rng.random() < 0.7:
                out.append(_clue(pick(rng, [f"{N[b]} sits <directly|immediately> clockwise from {N[a]}",
                                            f"going clockwise, {N[b]} comes right after {N[a]}",
                                            f"{N[b]} is {N[a]}'s clockwise neighbour"]),
                                 f"{b} = {a} mod {n} + 1", lambda c, a=a, b=b: c[b] == c[a] % n + 1, [a, b]))
        return [(_sl(rng, c[0]),) + c[1:] for c in out]

    def sols(cl, limit=2):
        return _search(groups, cl, limit)

    clues = None
    while clues is None:
        clues = _pin(rng, sols, pool_of(truth), most=8)

    def prog(cl, word="find"):
        return _lines(f"-- each name is {an(seat)} {seat} number, 1 to {n} clockwise round the table\n",
                      [f"distinct({', '.join(vs)})"] + [c[1] for c in cl], word, ", ".join(vs) + f" in 1..{n}")

    def expect_of(t):
        return ", ".join(f"{v} = {t[v]}" for v in vs)

    def tell(r, t):
        order = [N[v] for v in sorted(vs, key=t.get)]
        each = [f"{N[v]} in {t[v]}" for v in sorted(vs, key=t.get)]
        return [spin(r, f"<Clockwise from {seat} 1|Going round from {seat} 1|By {seat}>:") + " " + ", ".join(each) + ".",
                spin(r, f"{_cap(seat)} 1 is {order[0]}, then <clockwise|going clockwise|round the table>") + " " + and_list(order[1:]) + ".",
                _cap(and_list([f"{N[v]} has {seat} {t[v]}" for v in vs])) + spin(r, "<.|. That is the only seating that fits.|; nothing else works.>"),
                spin(r, "<The seating is|Here is the seating|It works out as>:") + " " + and_list([f"{N[v]} in {seat} {t[v]}" for v in vs]) + "."]

    setup = pick(rng, [
        f"{and_list(names)} sit <round|around|at> a table with {n} {seat}s, numbered 1 to {n} clockwise.",
        f"{n} friends, {and_list(names)}, <sit|are seated> at a round table. The {seat}s are numbered 1 to {n} going clockwise.",
        f"At a round table the {seat}s are numbered 1 to {n} clockwise, and {and_list(names)} take one each.",
        f"<Dinner|Lunch|A card game> at a round table: {and_list(names)}, in {seat}s numbered 1 to {n} clockwise.",
    ])
    note = pick(rng, ["", "", f"{_cap(seat)} {n} is next to {seat} 1."])
    q = pick(rng, [f"Who <sits|is> in which {seat}?", f"Which {seat} does each of them have?",
                   "<Work out|Find> the seating.", f"Where does everyone sit?"])
    fol = [_drop_fu(clues, lambda cl: len(sols(cl, 100000)), prog, ("seating", "seatings")),
           _only_fu(clues, prog, ("seating", "seatings"))]
    sw = _swap_fu(rng, clues, pool_of, sols, prog, expect_of, tell)
    if sw:
        fol.append(sw)
    a0 = pick(rng, vs)

    def nb(r):
        t = truth
        left = [N[v] for v in vs if nxt(t[v], t[a0])]
        return Problem(ask=spin(r, f"<So|And> who <sits|are> {N[a0]}'s <neighbours|two neighbours>?").replace("who sits", "who sits next to").replace(f"next to {N[a0]}'s <neighbours|two neighbours>", f"either side of {N[a0]}") if False else
                       spin(r, f"<So|And> who <sits|is sitting> <next to|either side of> {N[a0]}?"),
                       program=prog(clues), expect=expect_of(t),
                       say=[spin(r, f"{and_list(left)} <sit|are> <next to|either side of> {N[a0]}."),
                            spin(r, f"{N[a0]}'s neighbours are {and_list(left)}.")])
    fol.append(nb)
    return Problem(ask=spin(rng, f"{setup} {note} {_block(rng, [c[0] for c in clues])} {q}"),
                   program=prog(clues), expect=expect_of(truth), say=tell(rng, truth), follow=fol)


# ------------------------------------------------------------------------------------------------- statements about statements

def _stmt_forms(rng, i, n):
    """A statement for statement number i of n: (text, test(bits, total), veri)."""
    others = [j for j in range(1, n + 1) if j != i]
    j, l = sorted(rng.sample(others, 2))
    k = rng.randint(1, n - 1)
    cnt = f"(count x in [{', '.join(f's{q}' for q in range(1, n + 1))}] where x)"
    return pick(rng, [
        (f"exactly {k} of these statements <are|is> true".replace("<are|is>", "is" if k == 1 else "are"),
         lambda b, t, k=k: t == k, f"{cnt} = {k}"),
        (f"exactly {k} of these statements <are|is> false".replace("<are|is>", "is" if k == 1 else "are"),
         lambda b, t, k=k: n - t == k, f"{cnt} = {n - k}"),
        (f"at least {k} of these statements {'is' if k == 1 else 'are'} true", lambda b, t, k=k: t >= k, f"{cnt} >= {k}"),
        (f"at most {k} of these statements <are|is> true".replace("<are|is>", "is" if k == 1 else "are"),
         lambda b, t, k=k: t <= k, f"{cnt} <= {k}"),
        (f"statement {j} is false", lambda b, t, j=j: not b[j - 1], f"not s{j}"),
        (f"statement {j} is true", lambda b, t, j=j: b[j - 1], f"s{j}"),
        (f"statements {j} and {l} are both true", lambda b, t, j=j, l=l: b[j - 1] and b[l - 1], f"s{j} and s{l}"),
        (f"exactly 1 of statements {j} and {l} is true", lambda b, t, j=j, l=l: b[j - 1] != b[l - 1], f"s{j} != s{l}"),
        (f"statements {j} and {l} are both false", lambda b, t, j=j, l=l: not b[j - 1] and not b[l - 1],
         f"not s{j} and not s{l}"),
    ])


def _consistent(st, n):
    return [b for b in itertools.product([True, False], repeat=n)
            if all(b[i] == st[i][1](b, sum(b)) for i in range(n))]


@family("logic", 2)
def statements_count(rng):
    while True:
        n = rng.choice([3, 4, 4, 5])
        st = [_stmt_forms(rng, i, n) for i in range(1, n + 1)]
        if sum("of these" in s[0] for s in st) == 0 or sum("count" in s[2] for s in st) > 3:
            continue
        if len({s[0] for s in st}) < n:
            continue
        sol = _consistent(st, n)
        if len(sol) == 1:
            break
    truth = sol[0]
    vs = [f"s{i}" for i in range(1, n + 1)]

    def prog_of(sts, word="find"):
        return _lines("-- s1, s2, ...: whether each statement is true; each is true exactly when what it says holds\n",
                      [f"s{i} = ({s[2]})" for i, s in enumerate(sts, 1)], word, ", ".join(vs) + " in [true, false]")

    shown = pick(rng, ["Statement {i}: \"{t}.\"", "{i}. {t}.", "({i}) {t}."])
    lst = " ".join(shown.format(i=i, t=_cap(s[0])) for i, s in enumerate(st, 1))
    intro = pick(rng, [f"<Here are|Consider> {n} statements<| on a card| on a board>.",
                       f"A <card|sheet of paper|sign> has {n} numbered statements on it.",
                       f"<Look at|Take> these {n} statements, <each of which|and each> is either true or false."])
    q = pick(rng, ["Which of them are true?", "Which statements are true, and which are false?",
                   "<Work out|Decide> which statements are true.", "Which ones can be true, if everything is consistent?"])
    yes = [str(i) for i in range(1, n + 1) if truth[i - 1]]
    no = [str(i) for i in range(1, n + 1) if not truth[i - 1]]

    def tell(r):
        if not yes:
            return [spin(r, "<None of them is true|They are all false>."), "All of them are false."]
        if not no:
            return [spin(r, "<All of them are true|Every statement is true>."), "They are all true."]
        a = f"statement {yes[0]} is" if len(yes) == 1 else f"statements {and_list(yes)} are"
        b = f"statement {no[0]} is" if len(no) == 1 else f"statements {and_list(no)} are"
        return [_cap(a) + " true; " + b + " false.", spin(r, f"<Only|Just> {a} true.") if len(yes) < n else a + " true.",
                spin(r, f"{_cap(a)} true <and the rest are false|, the others false>.")]

    def how_many(r):
        return Problem(
            ask=spin(r, "<So|And> how many of them are true?"),
            program=f"answer [(count x in [{', '.join(vs)}] where x) for {', '.join(vs)} in [true, false]\n  where "
                    + "\n    and ".join(f"s{i} = ({s[2]})" for i, s in enumerate(st, 1)) + "]",
            expect=f"[{sum(truth)}]",
            say=[f"{sum(truth)} of them {'is' if sum(truth) == 1 else 'are'} true.",
                 spin(r, f"<Exactly|Just> {sum(truth)}.")])

    def change(r):
        i = r.randrange(n)
        for _ in range(30):
            new = _stmt_forms(r, i + 1, n)
            if new[0] != st[i][0]:
                break
        sts = st[:i] + [new] + st[i + 1:]
        k = len(_consistent(sts, n))
        return Problem(
            ask=spin(r, f"<What if|And if> statement {i + 1} said \"{_cap(new[0])}\" instead? How many consistent ways would there be?"),
            program=prog_of(sts, "count"), expect=str(k),
            say=[spin(r, f"<Then|In that case> there would be {plural(k, 'consistent way', 'consistent ways')}.") if k else
                 spin(r, "<Then|In that case> there would be no consistent way at all."),
                 spin(r, f"{plural(k, 'way', 'ways')}<.| would be consistent.>") if k else "None: no choice of true and false would be consistent."])

    return Problem(ask=spin(rng, f"{intro} {lst} {q}"), program=prog_of(st), expect=", ".join(f"{v} = {_tf(b)}" for v, b in zip(vs, truth)),
                   say=tell(rng), follow=[how_many, change])


_NUM_PROPS = [
    ("it is even", "n mod 2 = 0", lambda x: x % 2 == 0),
    ("it is odd", "n mod 2 = 1", lambda x: x % 2 == 1),
    ("it is a prime number", "is_prime(n)", lambda x: x in (2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47)),
    ("it is a square number", "some k in 1..7: k * k = n", lambda x: x in (1, 4, 9, 16, 25, 36, 49)),
]


def _num_pool(rng, top):
    out = list(_NUM_PROPS)
    for d in rng.sample([3, 4, 5, 6, 7], 3):
        out.append((f"it is a multiple of {d}", f"n mod {d} = 0", lambda x, d=d: x % d == 0))
    t = rng.randint(5, top - 5)
    out.append((f"it is <bigger|greater|more> than {t}", f"n > {t}", lambda x, t=t: x > t))
    t2 = rng.randint(5, top - 5)
    out.append((f"it is less than {t2}", f"n < {t2}", lambda x, t=t2: x < t))
    s = rng.randint(3, 11)
    out.append((f"its digits add up to {s}", f"sum(digits(n)) = {s}", lambda x, s=s: sum(map(int, str(x))) == s))
    e = rng.randint(0, 9)
    out.append((f"its last digit is {e}", f"n mod 10 = {e}", lambda x, e=e: x % 10 == e))
    return out


def _howmany(k, m):
    return "none" if k == 0 else "all" if k == m else f"exactly {k}"


@family("logic", 2)
def statements_number(rng):
    top = rng.choice([20, 30, 30, 40, 50])
    while True:
        m = rng.choice([4, 4, 5])
        st = rng.sample(_num_pool(rng, top), m)
        k = rng.choice([1, 2, 2, 3] if m == 4 else [2, 3, 3])
        fit = [x for x in range(1, top + 1) if sum(s[2](x) for s in st) == k]
        if len(fit) == 1:
            break
    ans = fit[0]
    st = [(_sl(rng, s[0]),) + s[1:] for s in st]
    who = pick(rng, people(rng, 3))
    cnt = lambda kk, word="find": (f"answer {word} n in 1..{top}\n  where (count x in [{', '.join(s[1] for s in st)}] where x) = {kk}")
    lst = pick(rng, ["; ".join(s[0] for s in st) + ".", " ".join(_cap(s[0]) + "." for s in st),
                     and_list(s[0] for s in st) + "."])
    kt = f"exactly {k} {'is' if k == 1 else 'are'} true"
    ask = pick(rng, [
        f"{who} <thinks of|picks> a whole number from 1 to {top} and says {m} things about it, but only {k} of them {'is' if k == 1 else 'are'} true: {lst} What is the number?",
        f"I'm thinking of a whole number from 1 to {top}. Of these {m} statements, {kt}: {lst} Which number is it?",
        f"A number from 1 to {top} is hidden. Exactly {k} of the following {m} statements {'is' if k == 1 else 'are'} true: {lst} <Find|What is> the number<.|?>",
        f"{who} says: \"My number is between 1 and {top}.\" Then {who} makes {m} <claims|statements> about it and {kt}. {_cap(lst)} <What is|Which is> the number?",
    ])

    def which(r):
        return Problem(
            ask=spin(r, "<And|So> which of the statements are true <for it|for that number>?"),
            program=f"let n = {ans}\nanswer [{', '.join(s[1] for s in st)}]",
            expect=_vlist([bool(s[2](ans)) for s in st]),
            say=[spin(r, "<The true ones|True for it>:") + " " + and_list([s[0] for s in st if s[2](ans)]) + "."])

    def other_k(r):
        k2 = pick(r, [x for x in range(0, m + 1) if x != k])
        fit2 = [x for x in range(1, top + 1) if sum(s[2](x) for s in st) == k2]
        if len(fit2) <= 8:
            return Problem(
                ask=spin(r, f"<And if|What if> {_howmany(k2, m)} of the statements were true? Which numbers would fit?"),
                program=f"answer [n for n in 1..{top} where (count x in [{', '.join(s[1] for s in st)}] where x) = {k2}]",
                expect=_vlist(fit2),
                say=[spin(r, "<Then|In that case>") + " " + (f"{and_list(map(str, fit2))} would fit." if fit2 else "no number would fit."),
                     (f"Those numbers: {and_list(map(str, fit2))}." if fit2 else "None at all.")])
        return Problem(
            ask=spin(r, f"<And if|What if> {_howmany(k2, m)} of the statements were true? How many numbers would fit?"),
            program=cnt(k2, "count"), expect=str(len(fit2)),
            say=[spin(r, f"<Then|In that case> {len(fit2)} numbers would fit."), f"{len(fit2)} numbers."])

    return Problem(ask=spin(rng, ask), program=cnt(k), expect=f"n = {ans}",
                   say=[spin(rng, f"The number is {ans}<.|: for it, exactly {k} of the statements hold.>"),
                        spin(rng, f"<It's|It must be|That's> {ans}<.|: it is the only number with exactly {k} true statements.|; no other number fits.>"),
                        spin(rng, f"{ans}<.|, the only one that fits.|. Only for {ans} are exactly {k} of them true.>"),
                        spin(rng, f"<Only|Just> {ans} <works|fits>.")],
                   follow=[which, other_k])


# ------------------------------------------------------------------------------------------------- lying days

_DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
_SAYINGS = [
    # text, Veri with L the speaker's list and d today, test(lies, d)
    ("Yesterday I lied", "{L} contains ((d + 5) mod 7 + 1)", lambda L, d: (d + 5) % 7 + 1 in L),
    ("Yesterday I told the truth", "not ({L} contains ((d + 5) mod 7 + 1))", lambda L, d: (d + 5) % 7 + 1 not in L),
    ("Tomorrow I will lie", "{L} contains (d mod 7 + 1)", lambda L, d: d % 7 + 1 in L),
    ("Tomorrow I will tell the truth", "not ({L} contains (d mod 7 + 1))", lambda L, d: d % 7 + 1 not in L),
    ("I lied yesterday and I will lie tomorrow", "{L} contains ((d + 5) mod 7 + 1) and {L} contains (d mod 7 + 1)",
     lambda L, d: (d + 5) % 7 + 1 in L and d % 7 + 1 in L),
]
_CREATURES = [("the lion", "lion"), ("the unicorn", "unicorn"), ("the parrot", "parrot"), ("the robot", "robot"),
              ("the troll", "troll"), ("the goblin", "goblin")]


def _day_list(L):
    return and_list([_DAYS[d - 1] + "s" for d in sorted(L)])


@family("logic", 2)
def lying_days(rng):
    while True:
        cs = rng.sample(_CREATURES, rng.choice([1, 2, 2]))
        lies = []
        for _ in cs:
            if rng.random() < 0.6:
                s = rng.randint(1, 7)
                lies.append(sorted({(s + i - 1) % 7 + 1 for i in range(rng.randint(2, 4))}))
            else:
                lies.append(sorted(rng.sample(range(1, 8), rng.randint(2, 4))))
        says = [pick(rng, _SAYINGS) for _ in cs]
        ok = lambda d, idx=None: all((d not in L) == f[2](L, d) for (c, L, f) in zip(cs, lies, says))
        days = [d for d in range(1, 8) if ok(d)]
        if len(days) == 1 and (len(cs) == 1 or len(set(map(tuple, lies))) == 2):
            break
    ans = _DAYS[days[0] - 1]
    head = "let days = " + _vlist(_DAYS) + "\n" + "".join(
        f"let {v} = {_vlist(L)}  -- the days the {v} lies, Monday is 1\n" for (_, v), L in zip(cs, lies))
    head += "-- yesterday is (d + 5) mod 7 + 1, tomorrow is d mod 7 + 1; a speaker tells the truth exactly on a day it doesn't lie\n"

    def prog(cs2, lies2, says2):
        conds = [f"(not ({v} contains d)) = ({f[1].format(L=v)})" for (_, v), f in zip(cs2, says2)]
        return head + f"answer [get(days, d) for d in 1..7 where {' and '.join(conds)}]"

    rules = " ".join(_cap(spin(rng, f"{c} <lies|always lies> on {_day_list(L)} and tells the truth on the other days."))
                     for (c, _), L in zip(cs, lies))
    said = " ".join(spin(rng, pick(rng, [f"{_cap(c)} says: \"{f[0]}.\"", f"\"{f[0]},\" says {c}."]))
                    for (c, _), f in zip(cs, says))
    one = len(cs) == 1
    q = pick(rng, ["What day is it today?", "Which day of the week is it?", "<So|Then> what day is it?",
                   "On which day <does this happen|could this be>?"])
    ask = spin(rng, pick(rng, [f"{rules} {'One day' if one else 'One day they meet.'} {said} {q}",
                               f"{rules} <Today|On a certain day> {said[0].lower() + said[1:] if said.startswith('The') else said} {q}",
                               f"<A puzzle|Try this one>: {rules} {said} {q}"]))

    def solo(r):
        (c, v), L, f = cs[0], lies[0], says[0]
        others = [x for x in _SAYINGS if x is not f]
        g = pick(r, others)
        ds = [d for d in range(1, 8) if (d not in L) == g[2](L, d)]
        names = [_DAYS[d - 1] for d in ds]
        return Problem(
            ask=spin(r, f"<And|OK, and> on which days could {c} say \"{g[0]}\"?"),
            program=head.split("let", 2)[0] + "let days = " + _vlist(_DAYS) + "\n" +
                    f"let {v} = {_vlist(L)}  -- the days the {v} lies, Monday is 1\n"
                    f"answer [get(days, d) for d in 1..7 where (not ({v} contains d)) = ({g[1].format(L=v)})]",
            expect=_vlist(names),
            say=[spin(r, "<On|Only on> " + and_list(names) + ".") if names else "On no day at all: it can never say that.",
                 (f"{_cap(c)} could say it on {and_list(names)}." if names else f"{_cap(c)} could never say that.")])

    fol = [solo]
    if not one:
        def first_only(r):
            (c, v), L, f = cs[0], lies[0], says[0]
            ds = [d for d in range(1, 8) if (d not in L) == f[2](L, d)]
            names = [_DAYS[d - 1] for d in ds]
            return Problem(
                ask=spin(r, f"<And if|What if> only {c} had spoken, which days would be possible?"),
                program=prog(cs[:1], lies[:1], says[:1]).replace(
                    "".join(f"let {v2} = {_vlist(L2)}  -- the days the {v2} lies, Monday is 1\n" for (_, v2), L2 in zip(cs[1:], lies[1:])), ""),
                expect=_vlist(names),
                say=[spin(r, "<Then|In that case> it could be") + " " + _orl(names) + ".",
                     "Any of " + and_list(names) + "." if len(names) > 1 else f"Still only {names[0]}."])
        fol.append(first_only)
    return Problem(ask=ask, program=prog(cs, lies, says), expect=_vlist([ans]),
                   say=[spin(rng, f"Today is {ans}<.|: on every other day someone's statement wouldn't fit.>"),
                        spin(rng, f"It's {ans}<.|: no other day fits.|; that is the only day that works.>"),
                        spin(rng, f"<It must be|It can only be|The day is> {ans}<.|, since no other day fits what was said.>"),
                        spin(rng, f"<Only|Just> {ans} <works|fits>.")], follow=fol)


# ------------------------------------------------------------------------------------------------- if-then reasoning

_ATOMS = [
    ("rain", "it rains", "it doesn't rain"), ("match", "the match goes ahead", "the match doesn't go ahead"),
    ("bus_late", "the bus is late", "the bus isn't late"), ("icy", "the road is icy", "the road isn't icy"),
    ("alarm", "the alarm rings", "the alarm doesn't ring"), ("open", "the shop is open", "the shop is closed"),
    ("lights", "the lights are on", "the lights are off"), ("cake", "the cake is ready", "the cake isn't ready"),
    ("wins", "{P} wins the race", "{P} doesn't win the race"), ("medal", "{P} gets a medal", "{P} doesn't get a medal"),
    ("late", "{P} is late", "{P} isn't late"), ("bus", "{P} takes the bus", "{P} doesn't take the bus"),
    ("picnic", "we have a picnic", "we don't have a picnic"), ("sunny", "it is sunny", "it isn't sunny"),
    ("tired", "{Q} is tired", "{Q} isn't tired"), ("tv", "{Q} watches TV", "{Q} doesn't watch TV"),
    ("homework", "{Q} finishes the homework", "{Q} doesn't finish the homework"),
    ("garden", "the garden gets watered", "the garden doesn't get watered"),
]


def _lit(a, pos):
    """A literal: (Veri, text, test)."""
    v, yes, no = a
    return (v if pos else f"(not {v})", yes if pos else no, (lambda m, v=v: m[v]) if pos else (lambda m, v=v: not m[v]))


def _premise(rng, x, y):
    """A rule over two literals: (Veri, text, test)."""
    kind = pick(rng, ["if", "if", "if", "or", "nand", "iff"])
    if kind == "if":
        text = pick(rng, [f"if {x[1]}, {y[1]}", f"if {x[1]}, then {y[1]}", f"{y[1]} whenever {x[1]}",
                          f"whenever {x[1]}, {y[1]}"])
        return f"({x[0]} implies {y[0]})", text, lambda m: (not x[2](m)) or y[2](m)
    if kind == "or":
        return f"({x[0]} or {y[0]})", pick(rng, [f"{x[1]} or {y[1]}, or both", f"at least one of these is true: {x[1]}, or {y[1]}"]), \
            lambda m: x[2](m) or y[2](m)
    if kind == "nand":
        return f"not ({x[0]} and {y[0]})", pick(rng, [f"it never happens that {x[1]} and {y[1]}", f"it is never the case that {x[1]} and {y[1]}"]), \
            lambda m: not (x[2](m) and y[2](m))
    return f"({x[0]} = {y[0]})", pick(rng, [f"{x[1]} exactly when {y[1]}", f"{x[1]} if and only if {y[1]}"]), \
        lambda m: x[2](m) == y[2](m)


@family("logic", 3)
def if_then(rng):
    P, Q = people(rng, 2)
    mode = pick(rng, ["follows", "follows", "possible", "possible", "both"])
    want = rng.random() < 0.5
    while True:
        k = rng.choice([2, 2, 3])
        atoms = [(v, y.format(P=P, Q=Q), n.format(P=P, Q=Q)) for v, y, n in rng.sample(_ATOMS, k)]
        vs = [a[0] for a in atoms]
        models = [dict(zip(vs, b)) for b in itertools.product([True, False], repeat=k)]
        prem = []
        pairs = list(itertools.combinations(range(k), 2))
        for i, j in rng.sample(pairs, min(len(pairs), rng.choice([1, 2]))):
            prem.append(_premise(rng, _lit(atoms[i], rng.random() < 0.7), _lit(atoms[j], rng.random() < 0.6)))
        f = _lit(pick(rng, atoms), rng.random() < 0.5)
        prem.append(f)
        rng.shuffle(prem)
        if len({p[1] for p in prem}) < len(prem):
            continue
        fit = [m for m in models if all(p[2](m) for p in prem)]
        if not fit:
            continue
        if rng.random() < 0.75:
            concl = _lit(pick(rng, [a for a in atoms if a[0] != (f[0][5:-1] if f[0].startswith("(not ") else f[0])]), rng.random() < 0.5)
        else:
            i, j = rng.sample(range(k), 2)
            a, b = _lit(atoms[i], rng.random() < 0.6), _lit(atoms[j], rng.random() < 0.6)
            concl = (f"({a[0]} implies {b[0]})", f"if {a[1]}, then {b[1]}", lambda m, a=a, b=b: (not a[2](m)) or b[2](m))
        if any(concl[1] == p[1] for p in prem):
            continue
        follows = all(concl[2](m) for m in fit)
        possible = any(concl[2](m) for m in fit)
        key = follows if mode == "follows" else possible if mode == "possible" else (follows or not possible)
        if key == want or (mode == "both" and rng.random() < 0.5):
            break
    note = "-- " + "; ".join(f"{a[0]}: {a[1]}" for a in atoms) + "\n"
    binders = ", ".join(vs) + " in [true, false]"
    pv = " and ".join(p[0] for p in prem)

    def prog_for(prems, c, m):
        pv2 = " and ".join(p[0] for p in prems)
        if m == "follows":
            return note + f"answer all {binders}: ({pv2}) implies {c[0]}"
        if m == "possible":
            return note + f"answer some {binders}: {pv2} and {c[0]}"
        return (note + f"answer (follows: all {binders}: ({pv2}) implies {c[0]},\n"
                f"  possible: some {binders}: {pv2} and {c[0]})")

    facts = _block(rng, [p[1] for p in prem])
    c = concl[1]
    qs = {"follows": [f"Does it follow that {c}?", f"Can we be sure that {c}?", f"Must it be true that {c}?",
                      f"Is it certain that {c}?", f"So, {c}: is that guaranteed?"],
          "possible": [f"Is it possible that {c}?", f"Could it be that {c}?", f"Can it still be true that {c}?",
                       f"Is there any way that {c}?"],
          "both": [f"Does it follow that {c}? And is it at least possible?",
                   f"Must it be true that {c}, and could it be true?",
                   f"Is \"{c}\" certain, possible, or ruled out?"]}
    intro = pick(rng, ["", "", "<Suppose|Assume> all of this is true.", "Here are the facts.", "Some rules and a fact:",
                       f"<Logic question|A reasoning question>:"])
    ask = spin(rng, f"{intro} {facts} {pick(rng, qs[mode])}")

    def verdict(r, m, fo, po, c):
        if m == "follows":
            return [spin(r, f"<Yes|Yes, it follows>: in every case that fits the facts, {c}."),
                    spin(r, "<Yes|It does>: no case fits all the facts without it.")] if fo else \
                   [spin(r, "<No|No, it doesn't follow>: <there is|I can find> a case that fits all the facts in which it is false."),
                    spin(r, "No. The facts allow it to be false<.|, so we can't be sure.>")]
        if m == "possible":
            return [spin(r, "<Yes|Yes, it's possible>: at least one case fits the facts and that too."),
                    spin(r, "Yes, that is consistent with <the facts|everything we know>.")] if po else \
                   [spin(r, "<No|No, it's impossible>: no case fits both the facts and that."),
                    spin(r, "No. <The facts rule it out|It contradicts the facts>.")]
        if fo:
            return [spin(r, "It <follows|is certain>, so of course it is also possible."),
                    "It is certain: every case that fits the facts has it."]
        if po:
            return [spin(r, "<It doesn't follow|It isn't certain>, but it is possible."),
                    "Not certain, but possible: some cases that fit the facts have it and some don't."]
        return [spin(r, "<It is ruled out|It's impossible>: it doesn't follow, and no case fits the facts with it."),
                "Neither: it is impossible given the facts."]

    expect = (_tf(follows) if mode == "follows" else _tf(possible) if mode == "possible"
              else f"(follows: {_tf(follows)}, possible: {_tf(possible)})")

    def other(r):
        m2 = pick(r, ["follows", "possible"])
        c2 = pick(r, [x for a in atoms for x in (_lit(a, True), _lit(a, False)) if x[1] != concl[1]])
        fo = all(c2[2](m) for m in fit)
        po = any(c2[2](m) for m in fit)
        return Problem(
            ask=spin(r, pick(r, [f"<And|OK, and> <must it be|is it certain> that {c2[1]}?",
                                 f"And does it follow that {c2[1]}?"] if m2 == "follows" else
                             [f"<And|What about this:> is it possible that {c2[1]}?", f"And could it be that {c2[1]}?"])),
            program=prog_for(prem, c2, m2), expect=_tf(fo if m2 == "follows" else po),
            say=verdict(r, m2, fo, po, c2[1]))

    def drop(r):
        i = r.randrange(len(prem))
        rest = prem[:i] + prem[i + 1:]
        fit2 = [m for m in models if all(p[2](m) for p in rest)]
        m2 = mode if mode != "both" else "follows"
        fo = all(concl[2](m) for m in fit2)
        po = any(concl[2](m) for m in fit2)
        q2 = "would it still follow" if m2 == "follows" else "would it still be possible"
        return Problem(
            ask=spin(r, f"<And|What> if we didn't know that {prem[i][1]}? {_cap(q2)} that {c}?"),
            program=prog_for(rest, concl, m2), expect=_tf(fo if m2 == "follows" else po),
            say=verdict(r, m2, fo, po, c))

    return Problem(ask=ask, program=prog_for(prem, concl, mode), expect=expect,
                   say=verdict(rng, mode, follows, possible, c), follow=[other, drop])


# ------------------------------------------------------------------------------------------------- necessary and sufficient

_PAIRS = [
    ("ticket", "{X} has a ticket", "board", "{X} can board the train"),
    ("water", "the plant gets water", "grows", "the plant grows"),
    ("switch", "the switch is on", "lit", "the lamp is lit"),
    ("passes", "{X} passes the exam", "certificate", "{X} gets the certificate"),
    ("homework", "{X} finishes the homework", "outside", "{X} plays outside"),
    ("member", "{X} is a member", "enter", "{X} can enter the club"),
    ("key", "{X} has the key", "opens", "{X} opens the door"),
    ("charged", "the phone is charged", "works", "the phone works"),
    ("fuel", "the car has fuel", "starts", "the car starts"),
    ("practice", "{X} practises every day", "team", "{X} makes the team"),
    ("password", "{X} knows the password", "login", "{X} can log in"),
    ("sunny", "it is sunny", "picnic", "we have a picnic"),
]


def _rule(rng, a, b, form):
    """A rule between clauses a and b (texts): (Veri over pv, qv, text, test(p, q))."""
    (pv, pt), (qv, qt) = a, b
    if form == "pq":
        return f"({pv} implies {qv})", pick(rng, [f"if {pt}, then {qt}", f"{qt} if {pt}", f"{pt} only if {qt}",
                                                   f"whenever {pt}, {qt}"]), lambda p, q: (not p) or q
    if form == "qp":
        return f"({qv} implies {pv})", pick(rng, [f"if {qt}, then {pt}", f"{qt} only if {pt}", f"{pt} if {qt}",
                                                   f"{qt} only when {pt}"]), lambda p, q: (not q) or p
    return f"({pv} = {qv})", pick(rng, [f"{pt} if and only if {qt}", f"{qt} exactly when {pt}"]), lambda p, q: p == q


@family("logic", 2)
def necessary_sufficient(rng):
    pv, pt, qv, qt = pick(rng, _PAIRS)
    X = pick(rng, people(rng, 1))
    pt, qt = pt.format(X=X), qt.format(X=X)
    form = pick(rng, ["pq", "pq", "qp", "qp", "iff"])
    rv, rt, rtest = _rule(rng, (pv, pt), (qv, qt), form)
    swap = rng.random() < 0.3  # ask about q for p
    a, b = ((qv, qt), (pv, pt)) if swap else ((pv, pt), (qv, qt))
    cases = list(itertools.product([True, False], repeat=2))

    def judge(test, a_is_p):
        ok = [(p, q) for p, q in cases if test(p, q)]
        if a_is_p:
            return all(q for p, q in ok if p), all(p for p, q in ok if q)
        return all(p for p, q in ok if q), all(q for p, q in ok if p)

    suf, nec = judge(rtest, not swap)
    note = f"-- {pv}: {pt}; {qv}: {qt}\n"

    def prog_for(rv2, a2, b2):
        bs = f"{pv}, {qv} in [true, false]"
        return (note + f"answer (sufficient: all {bs}: {rv2} implies ({a2[0]} implies {b2[0]}),\n"
                f"  necessary: all {bs}: {rv2} implies ({b2[0]} implies {a2[0]}))")

    def tell(r, s, n, a2, b2):
        A, B = f"\"{a2[1]}\"", f"\"{b2[1]}\""
        if s and n:
            return [spin(r, f"<Both|It is both>: {A} is sufficient and necessary for {B}."),
                    spin(r, f"{A} is <both sufficient and necessary|necessary and sufficient> for {B}<.|: the rule ties them together.>")]
        if s:
            return [spin(r, f"Sufficient but not necessary: {A} guarantees {B}, but {B} can happen without it."),
                    spin(r, f"{A} is <enough|sufficient> for {B}, but not necessary.")]
        if n:
            return [spin(r, f"Necessary but not sufficient: {B} can't happen without {A}, but {A} alone doesn't guarantee it."),
                    spin(r, f"{A} is necessary for {B}, but not <enough|sufficient>.")]
        return [spin(r, f"Neither: by this rule alone {A} is not sufficient and not necessary for {B}."),
                f"Neither sufficient nor necessary."]

    ask = spin(rng, pick(rng, [
        f"<The rule is|Rule|Here is the rule>: {rt}. According to this rule alone, is \"{a[1]}\" a sufficient condition for \"{b[1]}\"? Is it a necessary one?",
        f"<Suppose|Assume> that {rt}. <From that alone|Going by that rule only>, is \"{a[1]}\" necessary for \"{b[1]}\", sufficient, both or neither?",
        f"{_cap(rt)}. Is \"{a[1]}\" sufficient for \"{b[1]}\", and is it necessary?",
        f"Given only the rule \"{_cap(rt)}\", <say whether|tell me if> \"{a[1]}\" is a sufficient condition and whether it is a necessary condition for \"{b[1]}\".",
    ]))

    def other_way(r):
        s2, n2 = judge(rtest, swap)
        return Problem(
            ask=spin(r, f"<And|What about> the other way round: is \"{b[1]}\" sufficient for \"{a[1]}\", and is it necessary?"),
            program=prog_for(rv, b, a), expect=f"(sufficient: {_tf(s2)}, necessary: {_tf(n2)})",
            say=tell(r, s2, n2, b, a))

    def new_rule(r):
        f2 = pick(r, [f for f in ["pq", "qp", "iff"] if f != form])
        rv2, rt2, rtest2 = _rule(r, (pv, pt), (qv, qt), f2)
        s2, n2 = judge(rtest2, not swap)
        return Problem(
            ask=spin(r, f"<And if|What if> the rule <were|was> \"{_cap(rt2)}\" instead?"),
            program=prog_for(rv2, a, b), expect=f"(sufficient: {_tf(s2)}, necessary: {_tf(n2)})",
            say=tell(r, s2, n2, a, b))

    return Problem(ask=ask, program=prog_for(rv, a, b), expect=f"(sufficient: {_tf(suf)}, necessary: {_tf(nec)})",
                   say=tell(rng, suf, nec, a, b), follow=[other_way, new_rule])


# ------------------------------------------------------------------------------------------------- syllogisms

_TERMS = ["painters", "runners", "teachers", "cyclists", "musicians", "gardeners", "chess players", "early risers",
          "tea drinkers", "students", "drivers", "singers", "bakers", "swimmers", "dancers", "poets"]
_ONE_TERM = {"chess players": "chess player", "early risers": "early riser", "tea drinkers": "tea drinker"}
_SYL_KINDS = [[a, b, c] for a in (True, False) for b in (True, False) for c in (True, False)]
_SYL_TEXT = {"A": "all {x} are {y}", "I": "some {x} are {y}", "E": "no {x} are {y}", "O": "some {x} are not {y}"}
_SYL_VERI = {"A": "every(w, {i}, {j})", "I": "overlap(w, {i}, {j})", "E": "not overlap(w, {i}, {j})",
             "O": "not every(w, {i}, {j})"}


def _syl_holds(form, regions, i, j):
    every = all(r[j] for r in regions if r[i])
    over = any(r[i] and r[j] for r in regions)
    return {"A": every, "I": over, "E": not over, "O": not every}[form]


_SYL_CACHE: dict = {}


def _syl_valid(stmts):
    """(valid, valid when every term has members): over every set of kinds of things that exist."""
    key = tuple(stmts)
    if key not in _SYL_CACHE:
        modern = trad = True
        for bits in range(1, 256):
            regs = [_SYL_KINDS[k] for k in range(8) if bits >> k & 1]
            prem = all(_syl_holds(f, regs, i, j) for f, i, j in stmts[:-1])
            if prem and not _syl_holds(*stmts[-1][:1], regs, *stmts[-1][1:]):
                modern = False
                if all(any(r[t] for r in regs) for t in range(3)):
                    trad = False
        _SYL_CACHE[key] = (modern, trad)
    return _SYL_CACHE[key]


@family("logic", 2)
def syllogism_check(rng):
    want = rng.random() < 0.5
    while True:
        A, B, C = rng.sample(_TERMS, 3)
        p1 = (pick(rng, "AIEO"), *rng.choice([(0, 1), (1, 0)]))
        p2 = (pick(rng, "AIEO"), *rng.choice([(1, 2), (2, 1)]))
        c = (pick(rng, "AIEO"), *rng.choice([(0, 2), (0, 2), (2, 0)]))
        modern, trad = _syl_valid([p1, p2, c])
        if modern == trad and modern == want:
            break
    T = [A, B, C]

    def text(s):
        return _SYL_TEXT[s[0]].format(x=T[s[1]], y=T[s[2]])

    def veri(s, w="w"):
        return _SYL_VERI[s[0]].format(i=s[1] + 1, j=s[2] + 1).replace("(w,", f"({w},")

    def prog_for(prems, concl, mode="valid"):
        used = {x[0] for x in prems + [concl]}
        head = (f"-- a thing is [{', '.join(_ONE_TERM.get(t, t[:-1]) for t in T)}]: whether it is each one\n"
                "let kinds = [[a, b, c] for a, b, c in [true, false]]\n")
        if used & {"A", "O"}:
            head += "define every(w: List of List of Bool, i: Int, j: Int) gives Bool = all t in w: get(t, i) implies get(t, j)\n"
        if used & {"I", "E"}:
            head += "define overlap(w: List of List of Bool, i: Int, j: Int) gives Bool = some t in w: get(t, i) and get(t, j)\n"
        pv = " and ".join(veri(p, "[x, y, z]") for p in prems)
        cv = veri(concl, "[x, y, z]")
        if mode == "valid":
            return head + f"-- 3 things are enough to break any of these\nanswer all x, y, z in kinds: ({pv}) implies {cv}"
        return head + f"answer some x, y, z in kinds: {pv} and {cv}"

    prem_txt = pick(rng, [f"Premise 1: {_cap(text(p1))}. Premise 2: {_cap(text(p2))}. Conclusion: {_cap(text(c))}.",
                          f"{_cap(text(p1))}. {_cap(text(p2))}. <Therefore|So>, {text(c)}.",
                          f"<From|Given> \"{_cap(text(p1))}\" and \"{_cap(text(p2))}\", <someone concludes|we conclude> \"{_cap(text(c))}\"."])
    q = pick(rng, ["Does the conclusion follow?", "Is this argument valid?", "Is the reasoning valid?",
                   "Does the conclusion <have to|necessarily> follow from the premises?", "Valid or not?"])
    intro = pick(rng, ["", "", "<A logic question|A syllogism|Check this argument>:"])

    def tell(r, ok):
        return ([spin(r, "<Yes|Yes, it is valid>: <whenever|in every case where> both premises hold, the conclusion holds too."),
                 spin(r, "<Valid|It's valid>: there is no way to make the premises true and the conclusion false.")] if ok else
                [spin(r, "<No|No, it is not valid>: the premises can both be true while the conclusion is false."),
                 spin(r, "<Not valid|Invalid>: <there is|I found> a case where both premises hold and the conclusion fails.")])

    def maybe(r):
        regs_ok = any(all(_syl_holds(f, [_SYL_KINDS[k] for k in range(8) if bits >> k & 1], i, j) for f, i, j in [p1, p2, c])
                      for bits in range(1, 256) if bin(bits).count("1") <= 3)
        return Problem(
            ask=spin(r, "<And|OK, and> could the conclusion <at least|still> be true, <given|together with> the premises?"),
            program=prog_for([p1, p2], c, "some"), expect=_tf(regs_ok),
            say=([spin(r, "Yes, it can be true <alongside|together with> the premises<.|; it just isn't guaranteed.>")
                  if not want else "Yes: it follows, so it is certainly possible."] if regs_ok else
                 [spin(r, "No: the premises rule it out completely.")]))

    def other(r):
        while True:
            c2 = (pick(r, "AIEO"), *r.choice([(0, 2), (2, 0)]))
            m2, t2 = _syl_valid([p1, p2, c2])
            if c2 != c and m2 == t2:
                break
        return Problem(
            ask=spin(r, f"<And|What about> \"{_cap(text(c2))}\"? Does that follow from the same premises?"),
            program=prog_for([p1, p2], c2), expect=_tf(m2), say=tell(r, m2))

    return Problem(ask=spin(rng, f"{intro} {prem_txt} {q}"), program=prog_for([p1, p2], c), expect=_tf(want),
                   say=tell(rng, want), follow=[maybe, other])


# ------------------------------------------------------------------------------------------------- tournament tables

_TEAMS = ["Lions", "Bears", "Owls", "Foxes", "Wolves", "Hawks", "Sharks", "Tigers", "Eagles", "Rovers"]


@family("logic", 2)
def tournament(rng):
    chess = rng.random() < 0.4
    n = 4
    while True:
        teams = people(rng, n) if chess else rng.sample(_TEAMS, n)
        res = []
        for a, b in itertools.combinations(teams, 2):
            r = rng.random()
            res.append(("draw", a, b) if r < 0.25 else ("win", a, b) if r < 0.625 else ("win", b, a))
        rng.shuffle(res)
        pts = _points(res, teams, chess)
        top = max(pts.values())
        bottom = min(pts.values())
        if list(pts.values()).count(top) == 1 and list(pts.values()).count(bottom) == 1:
            break
    the = "" if chess else "the "
    win_pts, draw_pts = ("1", "1/2") if chess else ("3", "1")

    def game_text(g):
        k, a, b = g
        A, B = the + a, the + b
        if k == "draw":
            return pick(rng, [f"{A} and {B} drew", f"{A} drew with {B}", f"the game between {A} and {B} was a draw"])
        return pick(rng, [f"{A} beat {B}", f"{A} won against {B}", f"{B} lost to {A}"])

    texts = [game_text(g) for g in res]

    def lets(rs):
        return (f"let players = {_vlist(teams)}\n" if chess else f"let teams = {_vlist(teams)}\n") + \
            f"let wins = {_vlist([[a, b] for k, a, b in rs if k == 'win'])}  -- winner first\n" + \
            f"let draws = {_vlist([[a, b] for k, a, b in rs if k == 'draw'])}\n"

    dom = "players" if chess else "teams"

    def pexpr(t):
        if chess:
            return f"(count g in wins where first(g) = {t}) + (count g in draws where g contains {t}) / 2"
        return f"3 * (count g in wins where first(g) = {t}) + (count g in draws where g contains {t})"

    rule = (pick(rng, ["A win <is worth|gives> 1 point, a draw half a point and a loss nothing.",
                       "<Scoring|Points>: 1 for a win, 1/2 for a draw, 0 for a loss."]) if chess else
            pick(rng, ["A win <is worth|gives> 3 points, a draw 1 point and a loss nothing.",
                       "<Scoring|Points>: 3 for a win, 1 for a draw, 0 for a loss."]))
    setup = (pick(rng, [f"{and_list(teams)} played a chess tournament, each against each once.",
                        f"In a chess club tournament, {and_list(teams)} each played everyone else once."]) if chess else
             pick(rng, [f"{n} teams, {and_list(['the ' + t for t in teams])}, played each other once.",
                        f"In a <small league|tournament>, {and_list(['the ' + t for t in teams])} each played every other team once."]))
    low = rng.random() < 0.3
    q = (pick(rng, [f"Who <finished|came> last?", f"Who has the fewest points?", "Who is bottom of the table?"]) if low else
         pick(rng, [f"Who <won the tournament|finished first|came top>?", "Who has the most points?", "Who tops the table?",
                    "<Which|Who> <finished|ended up> on top?"]))
    ans = (min if low else max)(teams, key=pts.get)
    ask = spin(rng, f"{setup} {rule} <The results|Results|Here are the results>: " + "; ".join(texts) + f". {q}")
    prog = lets(res) + f"answer find t in {dom} {'lowest' if low else 'highest'} {pexpr('t')}"

    def tell(r):
        where = "last" if low else "first"
        return [_cap(spin(r, f"{the}{ans} <finished|came|ended up> {where}<.|: nobody else has as <few|many> points.>".replace(
                    "<few|many>", "few" if low else "many"))),
                _cap(spin(r, f"{the}{ans}<.|, clearly.| finished {where}.>")),
                _cap(spin(r, f"<It's|That's|That would be> {the}{ans}<.|: the {'lowest' if low else 'highest'} total.>")),
                _cap(spin(r, f"<The|Top of the table:|Bottom of the table:> {the}{ans}.".replace(
                    "<The|Top of the table:|Bottom of the table:>", "Bottom of the table:" if low else "Top of the table:")))]

    def how_many(r):
        t = pick(r, teams)
        return Problem(
            ask=spin(r, f"<And|OK, and> how many points did {the}{t} get?"),
            program=lets(res) + f"answer {pexpr(_vlist([t])[1:-1])}", expect=_fmt_pts(pts[t]),
            say=[_cap(f"{the}{t} got {_fmt_pts(pts[t])} {_pt_word(pts[t])}."), f"{_fmt_pts(pts[t])}."])

    def table(r):
        return Problem(
            ask=spin(r, "<Can you give me|What is> the full table<|, with everyone's points>?"),
            program=lets(res) + f"answer [({'player' if chess else 'team'}: t, points: {pexpr('t')}) for t in {dom}]",
            expect="[" + ", ".join(f"({'player' if chess else 'team'}: \"{t}\", points: {_fmt_pts(pts[t])})" for t in teams) + "]",
            say=[_cap("; ".join(f"{the}{t} {_fmt_pts(pts[t])}" for t in sorted(teams, key=pts.get, reverse=True))) + ".",
                 spin(r, "<From the top|Top to bottom>:") + " " + ", ".join(f"{the}{t} {_fmt_pts(pts[t])}"
                                                                           for t in sorted(teams, key=pts.get, reverse=True)) + "."])

    def flip(r):
        order = list(range(len(res)))
        r.shuffle(order)
        for i in order:
            k, a, b = res[i]
            new = ("win", a, b) if k == "draw" else ("draw", a, b)
            res2 = res[:i] + [new] + res[i + 1:]
            p2 = _points(res2, teams, chess)
            best = (min if low else max)(p2.values())
            if list(p2.values()).count(best) == 1:
                w = next(t for t in teams if p2[t] == best)
                what = (f"{the}{a} and {the}{b} had drawn" if new[0] == "draw" else f"{the}{a} had beaten {the}{b}")
                return Problem(
                    ask=spin(r, f"<What if|And if> {what} instead? Who would <be|finish> {'last' if low else 'on top'} then?"),
                    program=lets(res2) + f"answer find t in {dom} {'lowest' if low else 'highest'} {pexpr('t')}",
                    expect=f't = "{w}"',
                    say=[_cap(spin(r, f"<Then|In that case> {the}{w}<.| would.>")), _cap(f"{the}{w} would.")])
        return how_many(r)

    return Problem(ask=ask, program=prog, expect=f't = "{ans}"', say=tell(rng), follow=[how_many, table, flip])


def _points(res, teams, chess):
    from fractions import Fraction
    p = {t: Fraction(0) for t in teams}
    for k, a, b in res:
        if k == "draw":
            p[a] += Fraction(1, 2) if chess else 1
            p[b] += Fraction(1, 2) if chess else 1
        else:
            p[a] += 1 if chess else 3
    return p


def _fmt_pts(x):
    from core import vnum
    return vnum(x)


def _pt_word(x):
    return "point" if x == 1 else "points"


# ------------------------------------------------------------------------------------------------- two numbers from clues

@family("logic", 2)
def number_pair(rng):
    kind = pick(rng, ["sp", "sp", "sq", "sd", "pd"])
    while True:
        a, b = sorted(rng.sample(range(1, 30), 2))
        S, P, D, Q = a + b, a * b, b - a, b * b - a * a
        if kind == "pd" and P > 300:
            continue
        break
    setting = pick(rng, ["two whole numbers", "two positive whole numbers", "two different whole numbers"])
    if kind == "sp":
        facts = [f"they add up to {S}", f"their product is {P}"]
        conds, dom = [f"a + b = {S}", f"a * b = {P}", "a < b"], f"1..{S}"
    elif kind == "sq":
        facts = [f"they add up to {S}", f"the difference of their squares is {Q}"]
        conds, dom = [f"a + b = {S}", f"b^2 - a^2 = {Q}", "a < b"], f"1..{S}"
    elif kind == "sd":
        facts = [f"their sum is {S}", f"their difference is {D}"]
        conds, dom = [f"a + b = {S}", f"b - a = {D}"], f"1..{S}"
    else:
        facts = [f"their product is {P}", f"the bigger one is {D} more than the smaller one"]
        conds, dom = [f"a * b = {P}", f"b - a = {D}"], f"1..{P}"
    if rng.random() < 0.5:
        facts = facts[::-1]
    head = "-- a is the smaller number, b the bigger\n"
    prog = head + f"answer find a, b in {dom} where " + " and ".join(conds)
    ask = spin(rng, pick(rng, [
        f"<I'm thinking of|Find|There are> {setting}: {facts[0]} and {facts[1]}. What are they?",
        f"{_cap(setting)}<| have this property>: {facts[0]}, and {facts[1]}. Which numbers are they?",
        f"<Take|Consider> {setting}. {_cap(facts[0])}. {_cap(facts[1])}. <Find them.|What are the 2 numbers?>",
        f"What are the {setting} <if|when> {facts[0]} and {facts[1]}?",
    ]))
    say = [spin(rng, f"The numbers are {a} and {b}<.|; no other pair fits.>"),
           spin(rng, f"<They are|They're|It's> {a} and {b}<.|: nothing else works.|, the only pair that works.>"),
           spin(rng, f"{a} and {b}<.| are the only pair that fits.| fit both facts.>"),
           spin(rng, f"<The smaller is|The smaller one is> {a} and the bigger <is|one is> {b}.")]

    def diff(r):
        if kind in ("sd", "pd"):
            what, ex, val = "their sum", "a + b", S
        elif kind == "sq":
            what, ex, val = "their product", "a * b", P
        else:
            what, ex, val = pick(r, [("their difference", "b - a", D), ("the sum of their squares", "a^2 + b^2", a * a + b * b)])
        return Problem(ask=spin(r, f"<And|So|OK, and> what <is|would be> {what}<?|, then?>"),
                       program=head + f"answer [{ex} for a, b in {dom} where {' and '.join(conds)}]", expect=f"[{val}]",
                       say=[spin(r, f"{_cap(what)} is {val}."), f"{val}."])

    def change(r):
        if kind not in ("sp", "sd"):
            return diff(r)
        S2 = S + r.choice([-2, -1, 1, 2, 3])
        conds2 = [c.replace(f"a + b = {S}", f"a + b = {S2}") for c in conds]
        sols = [(x, y) for x in range(1, S2 + 1) for y in range(1, S2 + 1)
                if x + y == S2 and ((kind == "sp" and x * y == P and x < y) or (kind == "sd" and y - x == D))]
        return Problem(
            ask=spin(r, f"<And if|What if|Now suppose> they added up to {S2} <instead|rather than {S}><?|, with the other fact the same?|. Which numbers then?>"),
            program=head + f"answer find a, b in 1..{S2} where " + " and ".join(conds2),
            expect="; ".join(f"a = {x}, b = {y}" for x, y in sols) or "no solutions",
            say=([spin(r, f"Then they would be {sols[0][0]} and {sols[0][1]}.")] if sols else
                 [spin(r, "<Then|In that case> no two whole numbers fit<.| both facts.>"), "No whole numbers would work then."]))

    return Problem(ask=ask, program=prog, expect=f"a = {a}, b = {b}", say=say, follow=[diff, change])


# ------------------------------------------------------------------------------------------------- lock digits

_POS = ["left", "middle", "right"]
_LOCKS = list(itertools.product(range(10), repeat=3))


@family("logic", 2)
def lock_digits(rng):
    t = pick(rng, _LOCKS)
    L = dict(zip(_POS, t))
    pool = [
        (f"the digits add up to {sum(t)}", f"left + middle + right = {sum(t)}", lambda c, s=sum(t): sum(c) == s),
    ]
    if 0 not in t:
        pool.append((f"the product of the digits is {t[0] * t[1] * t[2]}", f"left * middle * right = {t[0] * t[1] * t[2]}",
                     lambda c, p=t[0] * t[1] * t[2]: c[0] * c[1] * c[2] == p))
        pool.append(("no digit is 0", "left != 0 and middle != 0 and right != 0", lambda c: 0 not in c))
    for i, p in enumerate(_POS):
        pool.append((f"the {p} digit is {'odd' if t[i] % 2 else 'even'}", f"{p} mod 2 = {t[i] % 2}",
                     lambda c, i=i, v=t[i] % 2: c[i] % 2 == v))
    for i, j in itertools.permutations(range(3), 2):
        a, b = _POS[i], _POS[j]
        if t[i] == 2 * t[j] and t[j]:
            pool.append((f"the {a} digit is twice the {b} digit", f"{a} = 2 * {b}", lambda c, i=i, j=j: c[i] == 2 * c[j]))
        if t[i] > t[j]:
            d = t[i] - t[j]
            pool.append((f"the {a} digit is {d} more than the {b} digit", f"{a} = {b} + {d}",
                         lambda c, i=i, j=j, d=d: c[i] == c[j] + d))
            pool.append((f"the {a} digit is bigger than the {b} digit", f"{a} > {b}", lambda c, i=i, j=j: c[i] > c[j]))
        if t[i] == t[j] and i < j:
            pool.append((f"the {a} and {b} digits are the same", f"{a} = {b}", lambda c, i=i, j=j: c[i] == c[j]))
    if len(set(t)) == 3:
        pool.append(("all 3 digits are different", "distinct(left, middle, right)", lambda c: len(set(c)) == 3))
    if t[0] < t[1] < t[2]:
        pool.append(("the digits go up from left to right", "left < middle and middle < right", lambda c: c[0] < c[1] < c[2]))
    ev = sum(x % 2 == 0 for x in t)
    pool.append((f"exactly {ev} of the digits {'is' if ev == 1 else 'are'} even" if ev else "none of the digits is even",
                 f"(count x in [left, middle, right] where x mod 2 = 0) = {ev}", lambda c, e=ev: sum(x % 2 == 0 for x in c) == e))
    num = 100 * t[0] + 10 * t[1] + t[2]
    for k in (3, 4, 7, 9):
        if num % k == 0 and t[0]:
            pool.append((f"the 3-digit number they make is divisible by {k}", f"(100 * left + 10 * middle + right) mod {k} = 0",
                         lambda c, k=k: (100 * c[0] + 10 * c[1] + c[2]) % k == 0))
    clues = _settle(rng, _LOCKS, [_clue(*c) for c in pool], most=5)
    if clues is None:
        return lock_digits(rng)
    clues = [(_sl(rng, c[0]),) + c[1:] for c in clues]

    def prog(cl, word="find"):
        return _lines("", [c[1] for c in cl], word, "left, middle, right in 0..9")

    code = "-".join(map(str, t))
    setup = pick(rng, ["A <lock|bike lock|suitcase lock> has 3 dials, left, middle and right, each showing a digit from 0 to 9.",
                       "<My|The> <padlock|locker> code is 3 digits (left, middle, right), each 0 to 9, and digits may repeat.",
                       "<I forgot|I can't remember> the 3-digit code <of|on> my <lock|suitcase>: left, middle and right digit, each 0 to 9."])
    q = pick(rng, ["What is the code?", "<Which|What> digits <open it|are on the dials>?", "<Find|Work out> the code.",
                   "Can you <find|figure out> the combination?"])
    say = [spin(rng, f"The code is {code}<.|: left {t[0]}, middle {t[1]}, right {t[2]}.|; it is the only one that fits.>"),
           spin(rng, f"<Left|The left dial> {t[0]}, middle {t[1]}, right {t[2]}<.|; no other code fits.|. That's the only code that works.>"),
           spin(rng, f"<It's|It must be|That gives> {code}<.|, and nothing else fits the clues.>"),
           spin(rng, f"<Set|Turn> the dials to {code}.")]
    return Problem(ask=spin(rng, f"{setup} {_block(rng, [c[0] for c in clues])} {q}"), program=prog(clues),
                   expect=f"left = {t[0]}, middle = {t[1]}, right = {t[2]}", say=say,
                   follow=[_drop_fu(clues, lambda cl: len(_fits(_LOCKS, cl)), prog, ("code", "codes")),
                           _only_fu(clues, prog, ("code", "codes"))])


# ------------------------------------------------------------------------------------------------- odd one out

_SQ = {k * k for k in range(1, 21)}
_CUBES = {k ** 3 for k in range(1, 11)}
_POW2 = {2 ** k for k in range(0, 11)}


def _isprime(x):
    return x > 1 and all(x % d for d in range(2, int(x ** 0.5) + 1))


def _odd_props(rng):
    k = rng.randint(3, 9)
    s = rng.randint(5, 14)
    return [
        ("prime", "a prime number", "prime numbers", "is_prime(n)", _isprime, range(11, 100)),
        ("square", "a square number", "square numbers", "some k in 1..20: k * k = n", lambda x: x in _SQ, range(10, 200)),
        ("cube", "a cube", "cubes", "some k in 1..10: k^3 = n", lambda x: x in _CUBES, range(5, 400)),
        ("pow2", "a power of 2", "powers of 2", "some k in 0..10: 2^k = n", lambda x: x in _POW2, range(3, 600)),
        (f"mult{k}", f"a multiple of {k}", f"multiples of {k}", f"n mod {k} = 0", lambda x, k=k: x % k == 0, range(10, 150)),
        (f"digits{s}", f"a number whose digits add up to {s}", f"numbers whose digits add up to {s}", f"sum(digits(n)) = {s}",
         lambda x, s=s: sum(map(int, str(x))) == s, range(10, 100)),
    ]


@family("logic", 2)
def odd_one_out(rng):
    key, one, many, veri, test, rg = pick(rng, _odd_props(rng))
    yes = [x for x in rg if test(x)]
    no = [x for x in rg if not test(x) and (key != "prime" or (x % 2 and x % 5))]
    if key in ("square", "cube", "pow2"):
        no = [x for x in no if any(abs(x - y) <= 3 or x == 3 * y or x == 2 * y for y in yes)]
    if len(yes) < 4:
        return odd_one_out(rng)
    nums = rng.sample(yes, 4) + [pick(rng, no)]
    rng.shuffle(nums)
    odd = next(x for x in nums if not test(x))
    shown = and_list(map(str, nums))
    ask = spin(rng, pick(rng, [
        f"All but one of these numbers are {many}: {shown}. Which one <isn't|is not>?",
        f"<Which|Which one> of {shown} is not {one}?",
        f"<Find|Spot> the odd one out: {shown}. <Every number but one is {one}|All but one of them are {many}>.",
        f"Exactly one of the numbers {shown} is not {one}. Which is it?",
        f"{shown}: <every one|each> of these is {one} except one. Which?",
        f"<Look at|Here are|Take> these numbers: {shown}. <They are all|All are> {many} but one. <Which one breaks the pattern|Which one is it|Can you find it>?",
        f"<My teacher|My friend|Someone> says that only one of {shown} is not {one}. Which <one|number> is <that|it>?",
        f"<I have|There are> 5 numbers, {shown}, and all <except|but> one of them are {many}. <Which|What> is the odd one out?",
        f"Of the numbers {shown}, which <one |>is not {one}?",
        f"<Is there|Find> a number in the list {shown} that is not {one}<?|. Which is it?>",
        f"<Which number doesn't belong|What doesn't fit> in {shown}, if the rest are all {many}?",
    ]))
    prog = f"answer [n for n in {_vlist(nums)} where not ({veri})]"

    def sumrest(r):
        rest = [x for x in nums if x != odd]
        return Problem(ask=spin(r, pick(r, ["<And|OK, and> what do the other 4 add up to?", "What is the sum of the other 4?",
                                            f"<And|Now> add up the ones that are {many}<.|: what do you get?>"])),
                       program=f"answer sum([n for n in {_vlist(nums)} where {veri}])", expect=str(sum(rest)),
                       say=[spin(r, f"<The others|The rest|Those> add up to {sum(rest)}."), f"{sum(rest)}."])

    def which(r):
        d = r.choice([2, 3, 5])
        got = [x for x in nums if x % d == 0]
        return Problem(ask=spin(r, pick(r, [f"<And|Now> which of <them|the 5 numbers> are divisible by {d}?",
                                            f"Which of those numbers can be divided by {d} with nothing left over?",
                                            f"<OK. |>Which ones are multiples of {d}?"])),
                       program=f"answer [n for n in {_vlist(nums)} where n mod {d} = 0]", expect=_vlist(got),
                       say=[(f"{_cap(and_list(map(str, got)))}." if got else f"None of them is divisible by {d}."),
                            (spin(r, f"<Those divisible by {d}|The ones divisible by {d}>: {and_list(map(str, got))}.") if got
                             else "None.")])

    return Problem(ask=ask, program=prog, expect=f"[{odd}]",
                   say=[spin(rng, f"{odd} is the odd one out<.|: it is not {one}.>"),
                        spin(rng, f"<It's|That's> {odd}<.|; the rest are {many}.>"),
                        spin(rng, f"{odd}<.| is not {one}, and every other number is.>")],
                   follow=[sumrest, which])


# ------------------------------------------------------------------------------------------------- number rules

@family("logic", 2)
def number_rule(rng):
    kind = pick(rng, ["lin", "lin", "sq", "ksq", "addx2"])
    xs = rng.sample(range(1, 10), 3)
    if kind == "lin":
        a, b = rng.randint(2, 9), rng.randint(-9, 15)
        f = lambda x: a * x + b
        rule = pick(rng, ["the rule multiplies the number by a fixed whole number and then adds a fixed whole number (which may be negative)",
                          "every output is the input times some whole number, plus some whole number that may be negative"])
        prog = lambda x3: (f"answer [a * {x3} + b for a in 1..9, b in -20..20 where "
                           f"a * {xs[0]} + b = {f(xs[0])} and a * {xs[1]} + b = {f(xs[1])}]")
        rprog = f"answer find a, b in -20..20 where a * {xs[0]} + b = {f(xs[0])} and a * {xs[1]} + b = {f(xs[1])}"
        rexp = f"a = {a}, b = {b}"
        rsay = f"Multiply by {a}, then {'add ' + str(b) if b >= 0 else 'subtract ' + str(-b)}."
        params = dict(a=a, b=b)
        examples = 2
    elif kind == "sq":
        k = rng.randint(-9, 20)
        f = lambda x: x * x + k
        rule = pick(rng, ["the rule squares the number and then adds a fixed whole number (which may be negative)",
                          "each output is the input squared, plus the same whole number every time"])
        prog = lambda x3: f"answer [{x3}^2 + k for k in -20..20 where {xs[0]}^2 + k = {f(xs[0])} and {xs[1]}^2 + k = {f(xs[1])}]"
        rprog = f"answer find k in -20..20 where {xs[0]}^2 + k = {f(xs[0])} and {xs[1]}^2 + k = {f(xs[1])}"
        rexp, rsay, params, examples = f"k = {k}", f"Square it, then {'add ' + str(k) if k >= 0 else 'subtract ' + str(-k)}.", dict(k=k), 2
    elif kind == "ksq":
        k = rng.randint(2, 6)
        f = lambda x: k * x * x
        rule = pick(rng, ["the rule multiplies the number by itself and then by a fixed whole number",
                          "each output is the input squared, times the same whole number every time"])
        prog = lambda x3: f"answer [k * {x3}^2 for k in 1..9 where k * {xs[0]}^2 = {f(xs[0])} and k * {xs[1]}^2 = {f(xs[1])}]"
        rprog = f"answer find k in 1..9 where k * {xs[0]}^2 = {f(xs[0])} and k * {xs[1]}^2 = {f(xs[1])}"
        rexp, rsay, params, examples = f"k = {k}", f"Square it, then multiply by {k}.", dict(k=k), 2
    else:
        k = rng.randint(1, 12)
        f = lambda x: 2 * (x + k)
        rule = pick(rng, ["the rule adds a fixed whole number to the number and then doubles the result",
                          "each output is double the input plus some fixed whole number"])
        rule = rule if "adds" in rule else "the rule adds a fixed whole number to the number and then doubles it"
        prog = lambda x3: f"answer [2 * ({x3} + k) for k in 0..20 where 2 * ({xs[0]} + k) = {f(xs[0])} and 2 * ({xs[1]} + k) = {f(xs[1])}]"
        rprog = f"answer find k in 0..20 where 2 * ({xs[0]} + k) = {f(xs[0])} and 2 * ({xs[1]} + k) = {f(xs[1])}"
        rexp, rsay, params, examples = f"k = {k}", f"Add {k}, then double.", dict(k=k), 2
    x3 = xs[2]
    arrow = pick(rng, ["{x} → {y}", "{x} gives {y}", "{x} becomes {y}", "in {x}, out {y}"])
    ex = "; ".join(arrow.format(x=x, y=f(x)) for x in xs[:examples])
    ask = spin(rng, pick(rng, [
        f"<A number machine|A machine|A rule> turns numbers into numbers: {ex}. We know {rule}. What does {x3} give?",
        f"{_cap(ex)}. If {rule}, what does {x3} become?",
        f"<Here is a pattern|Find the pattern>: {ex}; {arrow.format(x=x3, y='?')}. <Assume|We are told> {rule}. What is the missing number?",
        f"<Given|With> {ex}, and knowing that {rule}, <what comes out for|what is the output for> {x3}?",
    ]))

    def rule_fu(r):
        return Problem(ask=spin(r, pick(r, ["<What is the rule exactly|What exactly is the rule|Which rule is it>?",
                                            "<Can you|Could you> <tell me|state> the rule?", "So what does the machine do to a number?",
                                            "And how does the rule go, exactly?"])),
                       program=rprog, expect=rexp, say=[rsay, spin(r, f"<The rule is:|It's:> {rsay[0].lower() + rsay[1:]}")])

    def inverse(r):
        y = f(r.randint(10, 20))
        xs2 = [x for x in range(0, 50) if f(x) == y]
        # the rule is found again from the two examples: its numbers were never said
        body = {"lin": "a * n + b", "sq": "n^2 + k", "ksq": "k * n^2", "addx2": "2 * (n + k)"}[kind]
        binds = {"lin": "a in 1..9, b in -20..20", "sq": "k in -20..20", "ksq": "k in 1..9", "addx2": "k in 0..20"}[kind]
        fits = " and ".join(body.replace("n", str(x)) + f" = {f(x)}" for x in xs[:2])
        return Problem(ask=spin(r, pick(r, [f"<And|OK, and> which whole number <from 0 to 49 |>gives {y}?",
                                            f"What would you have to put in to get {y}?", f"Which input <gives|leads to> {y}?"])),
                       program=f"answer [n for n in 0..49, {binds} where {fits} and {body} = {y}]", expect=_vlist(xs2),
                       say=[spin(r, f"{and_list(map(str, xs2))} gives {y}."), f"{xs2[0]}."])

    return Problem(ask=ask, program=prog(x3), expect=f"[{f(x3)}]",
                   say=[spin(rng, f"{x3} gives {f(x3)}<.|: the examples fix the rule.|; only one rule of that kind fits.>"),
                        spin(rng, f"<The answer is|It's|You get> {f(x3)}<.|, by the only rule that fits.>"),
                        spin(rng, f"{f(x3)}<.| comes out.| is the missing number.>"),
                        spin(rng, f"<The machine gives|Out comes|That makes it> {f(x3)}.")],
                   follow=[rule_fu, inverse])


# ------------------------------------------------------------------------------------------------- hats

@family("logic", 2)
def hat_colours(rng):
    liar = pick(rng, ["red", "blue"])
    honest = "blue" if liar == "red" else "red"
    while True:
        n = rng.choice([3, 3, 4])
        names = people(rng, n)
        N = {ident(p): p for p in names}
        vs = list(N)
        st = []
        for s in vs:
            others = [v for v in vs if v != s]
            x = pick(rng, others)
            y = pick(rng, [v for v in others if v != x])
            k = rng.randint(0, n - 1)
            col = pick(rng, ["red", "blue"])
            st.append(pick(rng, [
                (f"I see {k} {col} {'hat' if k == 1 else 'hats'}" if k else f"I see no {col} hats", lambda c, o=others, k=k, col=col: sum(c[v] == col for v in o) == k,
                 f"(count h in [{', '.join(others)}] where h = {col}) = {k}"),
                (f"{N[x]}'s hat is {col}", lambda c, x=x, col=col: c[x] == col, f"{x} = {col}"),
                (f"{N[x]} and {N[y]} have the same colour", lambda c, x=x, y=y: c[x] == c[y], f"{x} = {y}"),
                (f"{N[x]} and {N[y]} have different colours", lambda c, x=x, y=y: c[x] != c[y], f"{x} != {y}"),
                (f"I see at least 1 {col} hat", lambda c, o=others, col=col: any(c[v] == col for v in o),
                 f"(count h in [{', '.join(others)}] where h = {col}) >= 1"),
            ]))
        cands = [dict(zip(vs, b)) for b in itertools.product(["red", "blue"], repeat=n)]
        sols = [c for c in cands if all((c[s] == honest) == f[1](c) for s, f in zip(vs, st))]
        if len(sols) == 1 and len({f[0] for f in st}) == n:
            break
    t = sols[0]
    decl = "type Hat is red or blue\n"
    head = f"-- {honest} hats tell the truth, {liar} hats lie: a statement is true exactly when its speaker wears {honest}\n"
    prog = _lines(decl + head, [f"({s} = {honest}) = ({f[2]})" for s, f in zip(vs, st)], "find", ", ".join(vs) + " in Hat")
    said = " ".join(spin(rng, pick(rng, [f"{N[s]} says: \"{_cap(f[0])}.\"", f"\"{_cap(f[0])},\" says {N[s]}."]))
                    for s, f in zip(vs, st))
    setup = pick(rng, [
        f"{and_list(names)} each wear a red or a blue hat. Each can see the others' hats but not their own.",
        f"<Everyone|Each person> in a group of {n} ({and_list(names)}) wears a hat, red or blue, and sees every hat but their own.",
        f"{n} <friends|players>, {and_list(names)}, have red or blue hats on; nobody can see their own hat.",
    ])
    rule = pick(rng, [f"Anyone in {an(honest)} {honest} hat tells the truth, and anyone in {an(liar)} {liar} hat lies.",
                      f"People in {liar} hats always lie; people in {honest} hats always tell the truth.",
                      f"{an(liar).capitalize()} {liar} hat means you lie and {an(honest)} {honest} hat means you tell the truth."])
    q = pick(rng, ["What colour is each hat?", "Who wears which colour?", "<Work out|Find> every hat colour.",
                   "Which hats are red and which are blue?"])
    reds = [N[v] for v in vs if t[v] == "red"]
    blues = [N[v] for v in vs if t[v] == "blue"]
    parts = ([f"{and_list(reds)} {'wears' if len(reds) == 1 else 'wear'} red"] if reds else []) + \
            ([f"{and_list(blues)} {'wears' if len(blues) == 1 else 'wear'} blue"] if blues else [])
    say = [_cap(" and ".join(parts)) + ".", spin(rng, "<So|It works out that|Then>:") + " " + "; ".join(parts) + ".",
           _cap("; ".join(parts)) + spin(rng, "<.|. Any other choice makes someone's statement break the rule.|; nothing else fits.>"),
           _cap(and_list([f"{N[v]}: {t[v]}" for v in vs])) + "."]

    def count_fu(r):
        cnt = sum(1 for c in cands if all((c[s] == honest) == f[1](c) for s, f in zip(vs, st[:-1])))
        return Problem(
            ask=spin(r, pick(r, [f"<And|What> if {names[-1]} had said nothing? How many colourings would fit?",
                                 f"Suppose {names[-1]} kept quiet. In how many ways could the hats be coloured then?",
                                 f"<Without|Leaving out> what {names[-1]} said, how many colourings <would work|fit the rest>?",
                                 f"How many ways would there be if we didn't hear from {names[-1]}?"])),
            program=_lines(decl + head, [f"({s} = {honest}) = ({f[2]})" for s, f in zip(vs[:-1], st[:-1])], "count",
                           ", ".join(vs) + " in Hat"),
            expect=str(cnt),
            say=[spin(r, f"<Then|Without that,> {plural(cnt, 'colouring', 'colourings')} would fit."),
                 f"{plural(cnt, 'colouring', 'colourings')}."])

    def only(r):
        return Problem(ask=spin(r, pick(r, ["<Is that the only way|Could the hats be any other way|Is it unique>?",
                                            "How many colourings fit everything they said?",
                                            "Are you sure no other colouring <works|fits>?",
                                            "<And|But> is there just one answer?"])),
                       program=prog.replace("answer find", "answer count"), expect="1",
                       say=[spin(r, "Exactly 1 colouring fits<, so it is the only one.|: there is no other.>"),
                            "Only 1 way fits, so it is unique."])

    return Problem(ask=spin(rng, f"{setup} {rule} {said} {q}"), program=prog,
                   expect=", ".join(f"{v} = {t[v]}" for v in vs), say=say, follow=[count_fu, only])


# ------------------------------------------------------------------------------------------------- culprit with liars

@family("logic", 2)
def liar_culprit(rng):
    while True:
        n = rng.choice([4, 4, 5])
        names = people(rng, n)
        mode = pick(rng, ["lie", "true"])
        k = 2 if n == 4 else rng.choice([2, 3])
        st = []
        for i, p in enumerate(names):
            q, r_ = rng.sample([x for x in names if x != p], 2)
            forms = [(f"it was {q}", lambda c, q=q: c == q, f'culprit = "{q}"'),
                     ("it wasn't me", lambda c, p=p: c != p, f'culprit != "{p}"'),
                     (f"it wasn't {q}", lambda c, q=q: c != q, f'culprit != "{q}"'),
                     (f"it was {q} or {r_}", lambda c, q=q, r_=r_: c in (q, r_), f'(culprit = "{q}" or culprit = "{r_}")'),
                     (f"it was me", lambda c, p=p: c == p, f'culprit = "{p}"')]
            if i > 0 and rng.random() < 0.4:
                j = rng.randrange(i)
                if "lying" not in st[j][0] and "truth" not in st[j][0]:
                    tj = st[j]
                    forms.append((f"{names[j]} is lying", lambda c, tj=tj: not tj[1](c), f"not ({tj[2]})"))
                    forms.append((f"{names[j]} is telling the truth", lambda c, tj=tj: tj[1](c), f"({tj[2]})"))
            st.append(pick(rng, forms))
        if len({s[0] for s in st}) < n:
            continue
        want = (n - k) if mode == "lie" else k
        sols = [c for c in names if sum(s[1](c) for s in st) == want]
        if len(sols) == 1:
            break
    ans = sols[0]
    exprs = ", ".join(s[2] for s in st)
    cond = f"(count s in [{exprs}] where {'not s' if mode == 'lie' else 's'}) = {k}"
    prog = f"answer find culprit in {_vlist(names)}\n  where {cond}"
    thing = pick(rng, ["took the last slice of cake", "broke the window", "ate the cookies", "hid the remote",
                       "spilled the paint", "left the gate open"])
    said = " ".join(pick(rng, [f"{p}: \"{_cap(s[0])}.\"", f"{p} says, \"{_cap(s[0])}.\""]) for p, s in zip(names, st))
    rule = (f"exactly {k} of them <lie|are lying>" if mode == "lie" else f"exactly {k} of them <tell|are telling> the truth")
    ask = spin(rng, pick(rng, [
        f"One of {and_list(names)} {thing}. {said} If {rule}, who {thing.split(' ')[0]} {' '.join(thing.split(' ')[1:])}?",
        f"Someone {thing}, and it was one of {and_list(names)}. {said} We know that {rule}. Who did it?",
        f"<Exactly one person|One person> {thing}. The suspects say: {said} <But|And> {rule}. Who was it?",
    ]))
    liars_ = [p for p, s in zip(names, st) if not s[1](ans)]

    def who_lied(r):
        return Problem(
            ask=spin(r, pick(r, ["<So|And> who <was lying|lied>?", "Which of them told the truth, then? I mean, who lied?",
                                 "<Can you tell me|Tell me> who the liars are.", "Who are the <liars|ones lying>?",
                                 "And whose statements are false?"])),
            program=f"let culprit = \"{ans}\"\nanswer [p for p, s in []]" if False else
                    f"let culprit = \"{ans}\"\nlet said = [{exprs}]\nanswer [get({_vlist(names)}, i) for i in 1..{n} where not get(said, i)]",
            expect=_vlist(liars_),
            say=[spin(r, f"{and_list(liars_)} <lied|were lying>."), spin(r, f"The liars <are|were> {and_list(liars_)}.")])

    def other_k(r):
        k2 = pick(r, [x for x in range(0, n + 1) if x != k])
        want2 = (n - k2) if mode == "lie" else k2
        s2 = [c for c in names if sum(s[1](c) for s in st) == want2]
        cond2 = cond.rsplit("=", 1)[0] + f"= {k2}"
        return Problem(
            ask=spin(r, pick(r, [f"<And if|What if> exactly {k2} of them {'lied' if mode == 'lie' else 'told the truth'}? Who could it be then?",
                                 f"Suppose instead that exactly {k2} of them {'lied' if mode == 'lie' else 'told the truth'}. Which suspects would fit?",
                                 f"With exactly {k2} {'liars' if mode == 'lie' else 'truth-tellers'}, who could have done it?"])),
            program=f"answer [culprit for culprit in {_vlist(names)} where {cond2}]", expect=_vlist(s2),
            say=[spin(r, "<Then|In that case> it could be") + " " + _orl(s2) + "." if s2 else "Then nobody fits: it couldn't happen.",
                 (f"{_cap(and_list(s2))}." if s2 else "Nobody.")])

    return Problem(ask=ask, program=prog, expect=f'culprit = "{ans}"',
                   say=[spin(rng, f"It was {ans}<.|: only then do exactly {k} {'lie' if mode == 'lie' else 'tell the truth'}.>"),
                        spin(rng, f"{ans} {thing}<.|; no one else fits.>"),
                        spin(rng, f"<The culprit is|It must be> {ans}.")],
                   follow=[who_lied, other_k])


# ------------------------------------------------------------------------------------------------- height and age

@family("logic", 2)
def height_age(rng):
    n = rng.choice([3, 4, 4])
    names = people(rng, n)
    N = {ident(p): p for p in names}
    ps = list(N)
    H = {p: f"{p}_h" for p in ps}
    A = {p: f"{p}_a" for p in ps}
    truth = dict(zip(H.values(), rng.sample(range(1, n + 1), n))) | dict(zip(A.values(), rng.sample(range(1, n + 1), n)))
    groups = [(list(H.values()), list(range(1, n + 1)), True), (list(A.values()), list(range(1, n + 1)), True)]

    def pool_of(t):
        out = []
        for a, b in itertools.permutations(ps, 2):
            ha, hb, aa, ab = H[a], H[b], A[a], A[b]
            if t[ha] > t[hb] and rng.random() < 0.5:
                out.append(_clue(pick(rng, [f"{N[a]} is taller than {N[b]}", f"{N[b]} is shorter than {N[a]}"]),
                                 f"{ha} > {hb}", lambda c, x=ha, y=hb: c[x] > c[y], [x for x in (ha, hb)]))
            if t[aa] > t[ab] and rng.random() < 0.5:
                out.append(_clue(pick(rng, [f"{N[a]} is older than {N[b]}", f"{N[b]} is younger than {N[a]}"]),
                                 f"{aa} > {ab}", lambda c, x=aa, y=ab: c[x] > c[y], [aa, ab]))
            if t[ha] > t[hb] and t[aa] < t[ab] and rng.random() < 0.5:
                out.append(_clue(f"{N[a]} is taller but younger than {N[b]}", f"{ha} > {hb} and {aa} < {ab}",
                                 lambda c, h1=ha, h2=hb, a1=aa, a2=ab: c[h1] > c[h2] and c[a1] < c[a2], [ha, hb, aa, ab]))
            if t[ha] > t[hb] and t[aa] > t[ab] and rng.random() < 0.5:
                out.append(_clue(f"{N[a]} is both taller and older than {N[b]}", f"{ha} > {hb} and {aa} > {ab}",
                                 lambda c, h1=ha, h2=hb, a1=aa, a2=ab: c[h1] > c[h2] and c[a1] > c[a2], [ha, hb, aa, ab]))
        for p in ps:
            if t[H[p]] == n:
                out.append(_clue(f"{N[p]} is the tallest", f"{H[p]} = {n}", lambda c, x=H[p]: c[x] == n, [H[p]]))
            if t[H[p]] == 1:
                out.append(_clue(f"{N[p]} is the shortest", f"{H[p]} = 1", lambda c, x=H[p]: c[x] == 1, [H[p]]))
            if t[A[p]] == n:
                out.append(_clue(f"{N[p]} is the oldest", f"{A[p]} = {n}", lambda c, x=A[p]: c[x] == n, [A[p]]))
            if t[A[p]] == 1:
                out.append(_clue(f"{N[p]} is the youngest", f"{A[p]} = 1", lambda c, x=A[p]: c[x] == 1, [A[p]]))
            if t[H[p]] != n and rng.random() < 0.3:
                out.append(_clue(f"{N[p]} is not the tallest", f"{H[p]} != {n}", lambda c, x=H[p]: c[x] != n, [H[p]]))
            if t[A[p]] != 1 and rng.random() < 0.3:
                out.append(_clue(f"{N[p]} is not the youngest", f"{A[p]} != 1", lambda c, x=A[p]: c[x] != 1, [A[p]]))
            if t[H[p]] == t[A[p]] and rng.random() < 0.4:
                out.append(_clue(f"{N[p]} has the same place in height as in age", f"{H[p]} = {A[p]}",
                                 lambda c, x=H[p], y=A[p]: c[x] == c[y], [H[p], A[p]]))
        return [(_sl(rng, c[0]),) + c[1:] for c in out]

    def sols(cl, limit=2):
        return _search(groups, cl, limit)

    clues = None
    while clues is None:
        clues = _pin(rng, sols, pool_of(truth), most=8)
    vs = list(H.values()) + list(A.values())

    def prog(cl, word="find"):
        return _lines(f"-- name_h: place by height, 1 the shortest; name_a: place by age, 1 the youngest\n",
                      [f"distinct({', '.join(H.values())})", f"distinct({', '.join(A.values())})"] + [c[1] for c in cl],
                      word, ", ".join(vs) + f" in 1..{n}")

    def expect_of(t):
        return ", ".join(f"{v} = {t[v]}" for v in vs)

    def tell(r, t):
        by_h = [N[p] for p in sorted(ps, key=lambda p: t[H[p]])]
        by_a = [N[p] for p in sorted(ps, key=lambda p: t[A[p]])]
        return [spin(r, "<By height|From shortest to tallest>:") + " " + ", ".join(by_h) + spin(r, ". <By age|From youngest to oldest>:") + " " + ", ".join(by_a) + ".",
                (f"{by_h[-1]} is the tallest and {by_a[-1]} the oldest." if by_h[-1] != by_a[-1] else
                 f"{by_h[-1]} is both the tallest and the oldest.") + f" Shortest to tallest: {', '.join(by_h)}; youngest to oldest: {', '.join(by_a)}.",
                spin(r, f"Height, <shortest first|from the shortest|going up>: {', '.join(by_h)}. Age, <youngest first|from the youngest|going up>: {', '.join(by_a)}.")]

    setup = pick(rng, [f"{and_list(names)} all have different heights and different ages.",
                       f"<No two of|Among> {and_list(names)}<, no two| are> the same height or the same age.".replace(
                           "<No two of|Among>", "Among").replace("<, no two| are>", ", no two are"),
                       f"Think of {and_list(names)}: no two are equally tall, and no two are the same age."])
    q = pick(rng, ["Order them by height and by age.", "Who is the tallest, who is the oldest, and what are both orders?",
                   "<Give|Work out> the order by height and the order by age.", "Rank them by height, then by age."])
    fol = [_drop_fu(clues, lambda cl: len(sols(cl, 100000)), prog, ("ordering", "orderings")),
           _only_fu(clues, prog, ("ordering", "orderings"))]
    sw = _swap_fu(rng, clues, pool_of, sols, prog, expect_of, tell)
    if sw:
        fol.append(sw)
    return Problem(ask=spin(rng, f"{setup} {_block(rng, [c[0] for c in clues])} {q}"), program=prog(clues),
                   expect=expect_of(truth), say=tell(rng, truth), follow=fol)


# ------------------------------------------------------------------------------------------------- birthdays

_MONTHS = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october",
           "november", "december"]


@family("logic", 2)
def birthday_months(rng):
    n = rng.choice([3, 4, 4])
    names = people(rng, n)
    N = {ident(p): p for p in names}
    ps = list(N)
    ms = sorted(rng.sample(range(12), n))
    mv = [_MONTHS[m] for m in ms]
    M = {m: m.capitalize() for m in mv}
    truth = dict(zip(ps, rng.sample(mv, n)))
    cands = [dict(zip(ps, perm)) for perm in itertools.permutations(mv)]
    o = mv.index
    pool = []
    for a in ps:
        for m in mv:
            if truth[a] != m and rng.random() < 0.4:
                pool.append(_clue(pick(rng, [f"{N[a]} wasn't born in {M[m]}", f"{N[a]}'s birthday is not in {M[m]}"]),
                                  f"{a} != {m}", lambda c, a=a, m=m: c[a] != m))
        if rng.random() < 0.2:
            pool.append(_clue(f"{N[a]} was born in {M[truth[a]]}", f"{a} = {truth[a]}", lambda c, a=a, m=truth[a]: c[a] == m))
        if o(truth[a]) == 0:
            pool.append(_clue(f"{N[a]} has the earliest birthday in the year", " and ".join(f"{a} < {b}" for b in ps if b != a),
                              lambda c, a=a: all(o(c[a]) < o(c[b]) for b in ps if b != a)))
        if o(truth[a]) == n - 1 and rng.random() < 0.5:
            pool.append(_clue(f"{N[a]}'s birthday comes last in the year", " and ".join(f"{a} > {b}" for b in ps if b != a),
                              lambda c, a=a: all(o(c[a]) > o(c[b]) for b in ps if b != a)))
    for a, b in itertools.permutations(ps, 2):
        if o(truth[a]) < o(truth[b]) and rng.random() < 0.5:
            pool.append(_clue(pick(rng, [f"{N[a]}'s birthday comes before {N[b]}'s", f"{N[b]} was born later in the year than {N[a]}"]),
                              f"{a} < {b}", lambda c, a=a, b=b: o(c[a]) < o(c[b])))
        if o(truth[b]) == o(truth[a]) + 1 and rng.random() < 0.5:
            pool.append(_clue(f"{N[b]}'s birthday is the next one after {N[a]}'s", f"{b} = {a}".replace(" = ", " > ") + " and " +
                              " and ".join(f"({c} < {a} or {c} > {b})" for c in ps if c not in (a, b)) if n > 2 else f"{b} > {a}",
                              lambda c, a=a, b=b: o(c[b]) > o(c[a]) and all(o(c[x]) < o(c[a]) or o(c[x]) > o(c[b]) for x in ps if x not in (a, b))))
    for m in mv:
        if rng.random() < 0.35:
            w = next(p for p in ps if truth[p] == m)
            x = pick(rng, [p for p in ps if p != w])
            a, b = sorted([w, x], key=ps.index)
            pool.append(_clue(f"the {M[m]} birthday is {N[a]}'s or {N[b]}'s", f"({a} = {m} or {b} = {m})",
                              lambda c, a=a, b=b, m=m: m in (c[a], c[b])))
    pool = [(_sl(rng, c[0]),) + c[1:] for c in pool]
    clues = _settle(rng, cands, pool, most=6)
    if clues is None:
        return birthday_months(rng)
    decl = f"type Month is {' or '.join(mv)}  -- in calendar order, so < means earlier in the year\n"

    def prog(cl, word="find"):
        return _lines(decl, [f"distinct({', '.join(ps)})"] + [c[1] for c in cl], word, ", ".join(ps) + " in Month")

    sol = [f"{N[p]} in {M[truth[p]]}" for p in sorted(ps, key=lambda p: o(truth[p]))]
    setup = pick(rng, [
        f"{and_list(names)} have birthdays in different months: {and_list([M[m] for m in mv])}.",
        f"The birthdays of {and_list(names)} fall in {and_list([M[m] for m in mv])}, one each.",
        f"{n} friends, {and_list(names)}, were born in {and_list([M[m] for m in mv])}, <in some order|one month each>.",
    ])
    q = pick(rng, ["Whose birthday is in which month?", "Who was born in which month?", "<Match|Work out> each birthday.",
                   "In which month is each birthday?"])
    say = [spin(rng, "<Through the year|In order|From January on>:") + " " + ", ".join(sol) + ".",
           _cap(and_list([f"{N[p]} was born in {M[truth[p]]}" for p in ps])) + ".",
           _cap(and_list([f"{N[p]}'s birthday is in {M[truth[p]]}" for p in ps])) + spin(rng, "<.|; nothing else fits.>")]
    return Problem(ask=spin(rng, f"{setup} {_block(rng, [c[0] for c in clues])} {q}"), program=prog(clues),
                   expect=", ".join(f"{p} = {truth[p]}" for p in ps), say=say,
                   follow=[_drop_fu(clues, lambda cl: len(_fits(cands, cl)), prog, ("match", "matches")),
                           _only_fu(clues, prog, ("match", "matches"))])


# ------------------------------------------------------------------------------------------------- talk slots

@family("logic", 2)
def talk_slots(rng):
    n = rng.choice([4, 4, 5])
    start = rng.choice([9, 10, 13, 14])
    slots = list(range(start, start + n))
    names = people(rng, n)
    N = {ident(p): p for p in names}
    ps = list(N)
    truth = dict(zip(ps, rng.sample(slots, n)))
    cands = [dict(zip(ps, perm)) for perm in itertools.permutations(slots)]
    o = "o'clock"
    pool = []
    for a in ps:
        t = truth[a]
        if rng.random() < 0.5:
            alt = sorted({t, pick(rng, [s for s in slots if s != t])})
            pool.append(_clue(pick(rng, [f"{N[a]} can only <come|present> at {alt[0]} or {alt[1]}",
                                         f"{N[a]} is free only at {alt[0]} and at {alt[1]}"]),
                              f"{_vlist(alt)} contains {a}", lambda c, a=a, alt=alt: c[a] in alt))
        for s in slots:
            if s != t and rng.random() < 0.25:
                pool.append(_clue(pick(rng, [f"{N[a]} can't present at {s}", f"{N[a]} is busy at {s}"]),
                                  f"{a} != {s}", lambda c, a=a, s=s: c[a] != s))
        if t != slots[0] and rng.random() < 0.3:
            pool.append(_clue(f"{N[a]} doesn't want the first slot", f"{a} != {slots[0]}", lambda c, a=a: c[a] != slots[0]))
    for a, b in itertools.permutations(ps, 2):
        ta, tb = truth[a], truth[b]
        if ta < tb and rng.random() < 0.4:
            pool.append(_clue(pick(rng, [f"{N[a]} must present before {N[b]}", f"{N[b]} needs to go after {N[a]}"]),
                              f"{a} < {b}", lambda c, a=a, b=b: c[a] < c[b]))
        if tb == ta + 1 and rng.random() < 0.5:
            pool.append(_clue(f"{N[b]} presents straight after {N[a]}", f"{b} = {a} + 1", lambda c, a=a, b=b: c[b] == c[a] + 1))
        if ps.index(a) < ps.index(b) and abs(ta - tb) != 1 and rng.random() < 0.3:
            pool.append(_clue(f"{N[a]} and {N[b]} <must not|can't> present back to back", f"abs({a} - {b}) != 1",
                              lambda c, a=a, b=b: abs(c[a] - c[b]) != 1))
    pool = [(_sl(rng, c[0]),) + c[1:] for c in pool]
    clues = _settle(rng, cands, pool, most=6)
    if clues is None:
        return talk_slots(rng)

    def prog(cl, word="find"):
        return _lines("-- each name is the hour of that person's talk\n", [f"distinct({', '.join(ps)})"] + [c[1] for c in cl],
                      word, ", ".join(ps) + f" in {_vlist(slots)}")

    times = and_list(map(str, slots))
    setup = pick(rng, [
        f"{and_list(names)} each give one talk at a <meeting|workshop|conference>. The talks are at {times} {o}, one per hour.",
        f"<There are|We have> {n} talk slots, at {times}, and {n} speakers: {and_list(names)}.",
        f"<I'm planning|I need to plan> a <seminar|club meeting> with talks at {times} {o}, one each for {and_list(names)}.",
    ])
    q = pick(rng, ["Who talks at what time?", "<Make|Find> the schedule.", "Which slot does each speaker get?",
                   "When does each of them present?"])
    sched = [f"{N[p]} at {truth[p]}" for p in sorted(ps, key=truth.get)]
    say = [spin(rng, "<The schedule|The order|Here is the plan>:") + " " + ", ".join(sched) + ".",
           _cap(and_list(sched)) + spin(rng, "<.|; that is the only schedule that works.>"),
           spin(rng, f"{N[min(ps, key=truth.get)]} <opens|goes first> at {slots[0]}, then") + " " + and_list(sched[1:]) + "."]
    return Problem(ask=spin(rng, f"{setup} {_block(rng, [c[0] for c in clues])} {q}"), program=prog(clues),
                   expect=", ".join(f"{p} = {truth[p]}" for p in ps), say=say,
                   follow=[_drop_fu(clues, lambda cl: len(_fits(cands, cl)), prog, ("schedule", "schedules")),
                           _only_fu(clues, prog, ("schedule", "schedules"))])


# ------------------------------------------------------------------------------------------------- multiplication puzzles

def _rgs(ds):
    """The shape of a list of digits: [1, 2, 1] for 3 1 3."""
    seen, out = {}, []
    for d in ds:
        seen.setdefault(d, len(seen))
        out.append(seen[d])
    return tuple(out)


_MUL: dict = {}
for _ab in range(10, 100):
    for _c in range(1, 10):
        _p = _ab * _c
        _ds = [_ab // 10, _ab % 10, _c] + [int(x) for x in str(_p)]
        if _p >= 10:
            _MUL.setdefault(_rgs(_ds), []).append(tuple(_ds))
_LETTERS = "ABCEFKNPRTUWXYZ"


@family("logic", 2)
def multiply_puzzle(rng):
    shapes = [s for s, v in _MUL.items() if len(v) <= 6]
    shape = pick(rng, shapes)
    sols = _MUL[shape]
    k = max(shape) + 1
    letters = rng.sample(_LETTERS, k)
    word = [letters[i] for i in shape]
    vs = [x.lower() for x in letters]
    W = [x.lower() for x in word]
    ab, c, res = word[:2], word[2], word[3:]
    truth = pick(rng, sols)
    val = {word[i]: truth[i] for i in range(len(word))}
    cands = [{word[i]: s[i] for i in range(len(word))} for s in sols]
    pool = []
    for x in letters:
        pool.append(_clue(f"{x} is {val[x]}", f"{x.lower()} = {val[x]}", lambda m, x=x: m[x] == val[x]))
        pool.append(_clue(f"{x} is {'even' if val[x] % 2 == 0 else 'odd'}", f"{x.lower()} mod 2 = {val[x] % 2}",
                          lambda m, x=x: m[x] % 2 == val[x] % 2))
    for x, y in itertools.permutations(letters, 2):
        if val[x] > val[y]:
            pool.append(_clue(f"{x} is bigger than {y}", f"{x.lower()} > {y.lower()}", lambda m, x=x, y=y: m[x] > m[y]))
    pool = [p for p in pool if not p[0].endswith(f" is {val[p[0][0]]}") or rng.random() < 0.3]
    clues = _settle(rng, cands, pool, most=2) if len(sols) > 1 else []
    if clues is None:
        return multiply_puzzle(rng)
    lead = sorted({ab[0], c, res[0]})
    num = lambda ws: " + ".join(f"{10 ** (len(ws) - 1 - i)} * {w.lower()}" if len(ws) - 1 - i else w.lower()
                                for i, w in enumerate(ws))
    conds = ([f"distinct({', '.join(vs)})"] if k > 1 else []) + [f"{x.lower()} != 0" for x in lead] + \
            [f"({num(ab)}) * {c.lower()} = {num(res)}"] + [cl[1] for cl in clues]
    prog = _lines("-- each letter is a different digit; no number starts with 0\n", conds, "find", ", ".join(vs) + " in 0..9")
    sum_txt = f"{''.join(ab)} × {c} = {''.join(res)}"
    rules = pick(rng, ["Each letter stands for a different digit, and the same letter is always the same digit.",
                       "Different letters are different digits; equal letters are equal digits.",
                       "Every letter is a digit, no two letters share a digit."])
    lead_t = pick(rng, ["No number starts with 0.", "None of the numbers begins with 0.", "There are no leading zeros."])
    ask = spin(rng, pick(rng, [
        f"<Solve|Crack> this <multiplication|letter sum|cryptarithm>: {sum_txt}. {rules} {lead_t} {_block(rng, [x[0] for x in clues]) if clues else ''} <Which digit is each letter|What are the letters>?",
        f"In the multiplication {sum_txt}, {rules[0].lower() + rules[1:]} {lead_t} {_block(rng, [x[0] for x in clues]) if clues else ''} Find every letter.",
        f"{rules} {lead_t} {_block(rng, [x[0] for x in clues]) if clues else ''} What digits make {sum_txt} true?",
    ]))
    # the reply gives the digits as Veri printed them, letter by letter: the numbers they make are not printed
    each = and_list([f"{x} = {val[x]}" for x in letters])
    say = [spin(rng, f"{_cap(each)}<.|, which makes {sum_txt} work.|: those digits make {sum_txt} true.>"),
           spin(rng, f"<It's|The letters are|That gives> {each}."),
           spin(rng, f"{each}<.|; with those digits {sum_txt} holds.>")]

    def count_fu(r):
        n2 = len(sols)
        return Problem(
            ask=spin(r, pick(r, ["<And|But> how many solutions does the <multiplication|puzzle> have <on its own|without the extra clues|with no clues>?",
                                 "If we drop the extra <clue|clues>, how many ways are there to fill in the letters?",
                                 "Without that hint, how many solutions would there be?"]))
            if clues else spin(r, pick(r, ["<Is that the only solution|Is the solution unique|Could another set of digits work>?",
                                           "How many solutions does it have in all?", "Are there other ways to fill in the letters?",
                                           "<Can you check|Make sure> that no other digits work."])),
            program=_lines("-- each letter is a different digit; no number starts with 0\n", conds[:len(conds) - len(clues)], "count",
                           ", ".join(vs) + " in 0..9"),
            expect=str(n2),
            say=[spin(r, f"<On its own it has|Without them there are> {plural(n2, 'solution', 'solutions')}.") if clues
                 else spin(r, "<Yes|It is unique>: exactly 1 solution."),
                 f"{plural(n2, 'solution', 'solutions')}."])
    return Problem(ask=ask, program=prog, expect=", ".join(f"{x.lower()} = {val[x]}" for x in letters), say=say,
                   follow=[count_fu])


# ------------------------------------------------------------------------------------------------- truth tables

def _formula(rng, atoms, depth):
    """(text, Veri, test) for a random formula."""
    if depth == 0 or rng.random() < 0.25:
        a = pick(rng, atoms)
        return a.upper(), a, lambda m, a=a: m[a]
    op = pick(rng, ["and", "or", "not", "and", "or"])
    if op == "not":
        t, v, f = _formula(rng, atoms, depth - 1)
        t2 = f"not {t}" if len(t) == 1 else f"not ({t})"
        return t2, f"(not {v})", lambda m, f=f: not f(m)
    l, r = _formula(rng, atoms, depth - 1), _formula(rng, atoms, depth - 1)
    while r[0] == l[0] or r[0] in l[0] or l[0] in r[0]:
        r = _formula(rng, atoms, depth - 1)
    lt = l[0] if len(l[0]) == 1 or l[0].startswith("not ") and "(" not in l[0] else f"({l[0]})"
    rt = r[0] if len(r[0]) == 1 or r[0].startswith("not ") and "(" not in r[0] else f"({r[0]})"
    if op == "and":
        return f"{lt} and {rt}", f"({l[1]} and {r[1]})", lambda m, l=l, r=r: l[2](m) and r[2](m)
    return f"{lt} or {rt}", f"({l[1]} or {r[1]})", lambda m, l=l, r=r: l[2](m) or r[2](m)


def _row_text(m, atoms):
    return " and ".join(f"{a.upper()} is {_tf(m[a])}" for a in atoms)


@family("logic", 2)
def truth_table(rng):
    while True:
        atoms = ["a", "b"] if rng.random() < 0.65 else ["a", "b", "c"]
        top = rng.random()
        if top < 0.25:
            l, r = _formula(rng, atoms, 1), _formula(rng, atoms, 1)
            F = (f"if {l[0]}, then {r[0]}", f"({l[1]} implies {r[1]})", lambda m, l=l, r=r: (not l[2](m)) or r[2](m))
        else:
            F = _formula(rng, atoms, 2)
        rows = [dict(zip(atoms, b)) for b in itertools.product([True, False], repeat=len(atoms))]
        used = {a for a in atoms if a.upper() in F[0].replace("not", "").replace("and", "").replace("or", "").replace("if", "").replace("then", "")}
        if used != set(atoms) or len(F[0]) < 7:
            continue
        tr = [m for m in rows if F[2](m)]
        if 0 < len(tr) < len(rows) or rng.random() < 0.15:
            break
    mode = pick(rng, ["false", "false", "true", "count", "always"])
    names = and_list([a.upper() for a in atoms])
    binders = ", ".join(atoms) + " in [true, false]"
    fq = f"\"{F[0]}\""
    fals = [m for m in rows if not F[2](m)]
    if mode in ("false", "true") and not (1 <= len(fals if mode == "false" else tr) <= 2):
        mode = "count"
    if mode == "false":
        ask = pick(rng, [f"For which values of {names} is {fq} false?", f"When is {fq} false?",
                         f"<Find|Give> every <row|case> where {fq} comes out false."])
        prog = f"answer find {binders} where not {F[1]}"
        expect = "; ".join(", ".join(f"{a} = {_tf(m[a])}" for a in atoms) for m in fals)
        say = [spin(rng, f"It is false <only|exactly> when {', or when '.join(_row_text(m, atoms) for m in fals)}."),
               spin(rng, "<It comes out false only|False only|It is false just>") + " when " + ", or when ".join(_row_text(m, atoms) for m in fals) + "."]
    elif mode == "true":
        ask = pick(rng, [f"For which values of {names} is {fq} true?", f"When is {fq} true?",
                         f"<List|Give> the cases where {fq} is true."])
        prog = f"answer find {binders} where {F[1]}"
        expect = "; ".join(", ".join(f"{a} = {_tf(m[a])}" for a in atoms) for m in tr)
        say = [spin(rng, f"It is true <only|exactly> when {', or when '.join(_row_text(m, atoms) for m in tr)}."),
               spin(rng, "<It comes out true only|True only|It is true just>") + " when " + ", or when ".join(_row_text(m, atoms) for m in tr) + "."]
    elif mode == "count":
        ask = pick(rng, [f"In how many of the {len(rows)} rows of its truth table is {fq} true?",
                         f"How many of the {len(rows)} ways to set {names} make {fq} true?"])
        prog = f"answer count {binders} where {F[1]}"
        expect = str(len(tr))
        say = [spin(rng, f"<In|It is true in> {len(tr)} of the {len(rows)} rows<.| it is true.>").replace("It is true in", "It is true in").replace("rows it is true.", "rows it is true."),
               f"{len(tr)}."]
        say[0] = f"It is true in {len(tr)} of the {len(rows)} rows." if "It is true in" in say[0] else f"In {len(tr)} of the {len(rows)} rows."
    else:
        ask = pick(rng, [f"Is {fq} true for every choice of {names}?", f"Is {fq} always true?",
                         f"Does {fq} come out true <whatever|no matter what> {names} are?"])
        prog = f"answer all {binders}: {F[1]}"
        expect = _tf(len(tr) == len(rows))
        say = ([spin(rng, "<Yes|Yes, always|It is>: it is true in every row.")] if len(tr) == len(rows) else
               [spin(rng, "<No|Not always>: " + _row_text(fals[0], atoms) + " makes it false."),
                spin(rng, "No, it can be false<.|, for example when " + _row_text(fals[0], atoms) + ".>")])
    intro = pick(rng, ["", "", f"{names} are each true or false.", "A logic question.", "Truth tables:"])
    ask = spin(rng, f"{intro} {ask}")

    def count_true(r):
        return Problem(ask=spin(r, pick(r, [f"<And|OK, and> in how many of the {len(rows)} <rows|cases> is it true?",
                                            f"How many rows of the truth table make it true?",
                                            f"Out of the {len(rows)} ways to set {names}, how many make it true?",
                                            "And how often is it true, counting rows?"])),
                       program=f"answer count {binders} where {F[1]}", expect=str(len(tr)),
                       say=[f"It is true in {plural(len(tr), 'row', 'rows')}.", spin(r, f"<In|Just in|Only in> {plural(len(tr), 'row', 'rows')}.")])

    def ever_false(r):
        return Problem(ask=spin(r, pick(r, ["<Is it always true|Is it true in every row>?",
                                            "So is it a tautology, true whatever the values?",
                                            f"Does it come out true for every choice of {names}?",
                                            "Is it true no matter what?"])),
                       program=f"answer all {binders}: {F[1]}", expect=_tf(len(tr) == len(rows)),
                       say=["It is true in every row." if len(tr) == len(rows) else
                            spin(r, "<No, not always|It is not>: for example " + _row_text(fals[0], atoms) + " makes it false.")])
    fol = [count_true] if mode != "count" else [ever_false]
    return Problem(ask=ask, program=prog, expect=expect, say=say, follow=fol)

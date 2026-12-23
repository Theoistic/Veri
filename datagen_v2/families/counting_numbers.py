"""Counting and chances, number puzzles, and letters and words.

Every question is written with `spin` and put together by `pose`: the facts and the question in either order, an "if"
sentence, or a request ("Can you tell me how many ..."), so one family gives many sentence frames.
"""

from __future__ import annotations

import functools
import itertools
import math
import re
from collections import Counter
from fractions import Fraction as F

from core import NAMES, Problem, an, dec, people, pick, plural, spin, vnum
from core import family as _register


def ordinal(n: int) -> str:
    """1st, 2nd, 3rd, 11th, 22nd."""
    end = "th" if 10 <= n % 100 <= 20 else {1: "st", 2: "nd", 3: "rd"}.get(n % 10, "th")
    return f"{n}{end}"


def and_list(xs) -> str:
    xs = [str(x) for x in xs]
    return xs[0] if len(xs) == 1 else ", ".join(xs[:-1]) + " and " + xs[-1]


def vlist(xs) -> str:
    """A list as Veri prints it."""
    return "[" + ", ".join(f'"{x}"' if isinstance(x, str) else vnum(x) for x in xs) + "]"


def yes(q: bool) -> str:
    return "Yes" if q else "No"


def ident_(s: str) -> str:
    return "_".join(s.lower().split())


# ------------------------------------------------------------------------------------------------- wording helpers

_LOWER = {"how", "what", "in", "which", "is", "are", "does", "do", "can", "who", "will", "out", "of", "find", "where",
          "when", "would", "could", "should", "at", "after"}


def lc(s: str) -> str:
    """A question put after "If ..., ": its first word in lower case when that is not a name."""
    w = s.split(" ", 1)[0]
    return s[:1].lower() + s[1:] if w.lower() in _LOWER else s


# The question as asked straight out ({q}) or as a request around its indirect form ({i}).
_WRAP = ["{q}", "{q}", "{q}", "{q}", "Can you tell me {i}?", "Could you work out {i}?", "I'd like to know {i}.",
         "Do you know {i}?", "Please work out {i}.", "Tell me {i}, please.", "I need to know {i}.",
         "Work out {i} for me.", "Can you figure out {i}?", "I want to find out {i}.", "Help me work out {i}.",
         "I'm trying to work out {i}.", "Can you help me find out {i}?", "Please find out {i}.", "Could you tell me {i}?",
         "I'd love to know {i}."]


def pose(rng, facts: str, q: str, i: str, cond: str | None = None, cq: str | None = None, n: int = 2) -> list[str]:
    """Wordings of one question. `facts` is a statement, `q` the question asked straight out, `i` its indirect form
    ("how many handshakes there are"), `cond` the facts as an if-clause and `cq` the question that goes with it.
    Each may hold <a|b> alternatives."""
    def one() -> str:
        w = spin(rng, rng.choice(_WRAP).format(q=q, i=i))
        forms = [f"{spin(rng, facts)} {w}"] * 3 if facts else [w] * 3
        if cond:
            c, d = spin(rng, cond), spin(rng, cq or q)
            if c.split(" ", 1)[0] not in NAMES + ["I"]:
                c = c[:1].lower() + c[1:]
            e = spin(rng, rng.choice(_WRAP).format(q=cq, i=i)) if cq else w
            forms += [f"If {c}, {lc(d)}", f"{d[:-1]} if {c}?", f"Suppose {c}. {e}", f"Say {c}. {e}"]
        return spin(rng, rng.choice(forms))
    return [one() for _ in range(n)]


def sp(rng, texts) -> list[str]:
    """Every text spun once."""
    return [spin(rng, t) for t in texts]


_ACK = ["OK", "Right", "Thanks", "Great", "Got it", "Nice", "Cool", "Hmm"]


def P(rng, ask, program, expect, say, **kw) -> Problem:
    """A follow-up whose question and reply texts may still hold <a|b> alternatives. One more wording of the
    question starts with a short acknowledgement ("OK, and with 5?")."""
    asks = sp(rng, [ask] if isinstance(ask, str) else ask)
    asks.append(f"{pick(rng, _ACK)}{pick(rng, [', ', '. '])}" + rng.choice(asks))
    head, _, rest = asks[-1].partition(", ")
    if rest and head in _ACK and rest.split(" ", 1)[0].strip("?.,") not in NAMES + ["I", "I'm", "I'd"]:
        asks[-1] = f"{head}, {rest[:1].lower()}{rest[1:]}"
    return Problem(ask=asks, program=program, expect=expect, say=sp(rng, [say] if isinstance(say, str) else say), **kw)


_SAY_NUM = ["The answer is {v}.", "It is {v}.", "So it's {v}.", "I get {v}.", "That comes to {v}.",
            "It works out to {v}.", "{v} is the answer.", "That gives {v}.", "The result is {v}.", "My answer: {v}."]
_SAY_YES = ["Yes.", "The answer is yes.", "That's a yes.", "Short answer: yes."]
_SAY_NO = ["No.", "The answer is no.", "That's a no.", "Short answer: no."]


def _plain_replies(rng, expect: str) -> list[str]:
    """Two short replies that only state the result, whatever the question was."""
    if expect in ("true", "false"):
        return rng.sample(_SAY_YES if expect == "true" else _SAY_NO, 2)
    m = re.fullmatch(r"[a-z_]+ = (.+)", expect)
    v = m.group(1) if m and "," not in m.group(1) else expect
    if v.startswith(("[", "(", "time(")) or " = " in v or re.search(r"\.\d{7}", v):  # a long decimal is said otherwise
        return []
    return [t.format(v=v) for t in rng.sample(_SAY_NUM, 2)]


def family(kind: str, weight: float = 1.0):
    """core's `family`, with two plain replies added to every opening question's own."""
    def wrap(fn):
        @functools.wraps(fn)
        def made(rng):
            p = fn(rng)
            p.say = ([p.say] if isinstance(p.say, str) else list(p.say)) + _plain_replies(rng, p.expect)
            return p
        return _register(kind, weight)(made)
    return wrap


_LEAD = "<The chance is|The probability is|It's|That's|It comes to>"


def long_dec(x: F) -> bool:
    """A chance whose exact decimal has more than 6 places: the program prints it as a percentage too."""
    v = vnum(x)
    return "." in v and len(v.split(".")[1]) > 6


def chance_says(x: F, lead: str = _LEAD) -> list[str]:
    """Replies for a chance that Veri printed as a plain number: that number, and "1 in n" for a fraction 1/n."""
    v = vnum(x)
    out = [f"{lead} {v}.", f"<It's|That's|So it's|That works out to|I get> {v}<.|, exactly.>"]
    if "/" in v and x.numerator == 1:
        out.append(f"<That's|It's|The chance is> 1 in {x.denominator}.")
    elif "/" in v:
        out.append(f"<{lead}|So it's|That gives> {v}<.|, as an exact fraction.>")
    else:
        out.append(f"<{lead}|So it's|That gives> {v}<.|, exactly.>")
    return out


def chance(prog: str, x: F, lead: str = _LEAD) -> tuple[str, str, list[str]]:
    """The program, the expected result and the replies for a chance. A long decimal is printed with its
    percentage, rounded in the program, and the reply says the percentage."""
    if not long_dec(x):
        return prog, vnum(x), chance_says(x, lead)
    places = 2
    while dec(x * 100, places) == 0:
        places += 1
    p, v = vnum(dec(x * 100, places)), vnum(x)
    head, expr = prog.rsplit("answer ", 1)
    return (f"{head}let p = {expr}\nanswer (chance: p, percent: round(p * 100, {places}))",
            f"(chance: {v}, percent: {p})",
            # a decimal of many places is not read out: the reply gives the percentage Veri printed beside it
            [f"{lead} about {p}%.", f"<Roughly|About|Just about> {p}%.", f"<It's|That's|The chance is> about {p}%.",
             f"<About|Roughly> {p}%, rounded from the exact value."])


def pct_follow(prog: str, x: F) -> list:
    """A follow-up that asks for a chance as a percentage, rounded to 1 place; none when the answer said one."""
    head, expr = prog.rsplit("answer ", 1)
    if long_dec(x) or x == 0:
        return []

    def go(r2):
        p = dec(x * 100, 1)
        ab = "" if p == x * 100 else "<About|Roughly|That's about|It's around> "
        return P(r2, ["<And|What's that|What is that|So what's that> as a percentage?", "<And|What about> in percent?",
                      "Can you give that as a percentage?", "How much is that in percent<| terms>?"],
                 f"{head}answer round(({expr}) * 100, 1)", vnum(p),
                 [f"{ab}{vnum(p)}%.", f"{vnum(p)}%<.|, rounded to 1 decimal place.>" if ab else f"<That's|It's> {vnum(p)}%.",
                  f"<Rounded|To 1 decimal place>, <it's|that's> {vnum(p)}%." if ab else f"{vnum(p)}%, exactly."])
    return [go]


# ================================================================================================= counting

_ARRANGE = [("books", "arranged on a shelf"), ("songs", "played on a playlist"), ("photos", "hung in a row"),
            ("cards", "laid out in a row"), ("dishes", "served one after another"), ("tasks", "done one after another"),
            ("plants", "lined up on a windowsill"), ("flags", "hung in a line"), ("jars", "lined up on a shelf"),
            ("paintings", "hung along a wall"), ("speeches", "given at a wedding"), ("stops", "visited on a tour"),
            ("candles", "placed in a row"), ("trophies", "lined up in a cabinet"), ("runners", "lined up at the start"),
            ("cakes", "set out along a table"), ("posters", "put up along a corridor"), ("bands", "put on at a festival")]


def _fact_prog(rng, n: int) -> str:
    styles = [f"answer factorial({n})", f"answer product(1..{n})"]
    if n <= 7:
        styles.append(f"answer length(permutations(1..{n}))")
    return pick(rng, styles)


@family("counting", 2)
def arrange_in_order(rng):
    things, how = pick(rng, _ARRANGE)
    a = pick(rng, NAMES)
    n = rng.randint(3, 10)
    r = math.prod(range(1, n + 1))

    def unordered(k):
        def go(r2):
            v = math.comb(n, k)
            return P(r2, [f"And if the order of those {k} didn't matter?", f"What if only which {k} are chosen counts, not the order?",
                          f"<And|Now> ignoring the order<| of the {k}>?", f"How many if the order of the {k} is not important?"],
                     f"answer binomial({n}, {k})", str(v),
                     [f"<Then|Ignoring the order,> there are {v} <ways|choices>.", f"{v} <sets|groups> of {k}<.| from {n}.>",
                      f"<That's|It's> binomial({n}, {k}), which is {v}."])
        return go

    def more(r2):
        m = pick(r2, [k for k in range(3, 12) if k != n])
        v = math.prod(range(1, m + 1))
        return P(r2, [f"<And|What about|How about> <with|for> {m} {things}?", f"What if there were {m}<| {things}| of them> instead?",
                      f"And {m}?", f"<Now|And> suppose there are {m}."],
                 _fact_prog(r2, m), str(v),
                 [f"With {m} {things} there are {v} orders.", f"<Then it's|That gives|That makes> {v}<.| ways.>",
                  f"{m} factorial: {v}."])

    def some(r2):
        k = r2.randint(2, n - 1)
        v = math.perm(n, k)
        return P(r2, [f"And if only {k} of the {n} are used, in order?",
                      f"What if just {k} of them are picked and put in order?",
                      f"How many ordered choices of {k} out of the {n} are there?",
                      f"And if only {k} of the {n} <are|get> {how}?"],
                 f"answer factorial({n}) / factorial({n} - {k})", str(v),
                 [f"<Then|In that case> there are {v} ways.", f"{v} ordered choices of {k} from {n}.",
                  f"<That's|It comes to> {v}."], follow=[unordered(k)])

    facts = f"<{a} has|There are|We have|I have|{a} owns> {n} different {things}."
    q = f"<In how many <different |>orders|How many <different |possible |>ways> can <they|the {things}|these> be {how}?"
    i = f"<in how many <different |>orders|how many <different |possible |>ways> <they|the {things}> can be {how}"
    cond = f"{n} different {things} <are to be|will be|need to be> {how}"
    cq = "<How many <different |>orders are possible|In how many ways can it be done|How many arrangements are there>?"
    return Problem(
        ask=pose(rng, facts, q, i, cond, cq),
        program=_fact_prog(rng, n), expect=str(r),
        say=sp(rng, [f"<There are|That's|You get|I count> {r} <different |possible |>orders.",
                     f"{n} {things} can be {how} in {r} <different |>ways.",
                     f"<That's|It comes to|The answer is> {r}<.| ways.>",
                     f"{r} <ways|orders|arrangements><.|, since {n} factorial is {r}.>"]),
        follow=[more, some], keep=[things],
        clarify=(spin(rng, f"In how many different orders can {a}'s {things} be {how}?"),
                 spin(rng, f"How many {things} <are there|does {a} have>?"), f"{n}."),
    )


# (setup with {n}, {k} and {a}; who chooses; what they do; the groups; one of the things, for a follow-up)
_CHOOSE = [
    ("<A pizza place offers|There are> {n} toppings<| on the menu>.", "I", "choose {k} different toppings",
     "pizzas with {k} different toppings", "topping"),
    ("There are {n} players at practice.", "the coach", "pick a team of {k}", "teams of {k}", "player"),
    ("A club has {n} members.", "the club", "form a committee of {k}", "committees of {k}", "member"),
    ("{a} has {n} unread books.", "{a}", "pick {k} of them to take on holiday", "sets of {k} books", "book"),
    ("An ice cream shop has {n} flavours.", "I", "choose {k} different flavours for a cup",
     "cups of {k} different flavours", "flavour"),
    ("{a} has {n} friends but room for only {k} at dinner.", "{a}", "choose which {k} to invite",
     "groups of {k} guests", "friend"),
    ("A school offers {n} electives and each student takes {k}.", "a student", "choose {k} electives",
     "combinations of electives", "elective"),
    ("A salad bar has {n} ingredients.", "I", "make a salad with exactly {k} different ingredients",
     "salads with exactly {k} different ingredients", "ingredient"),
    ("A test has {n} questions and you must answer {k} of them.", "you", "choose which questions to answer",
     "choices of questions", "question"),
    ("A florist has {n} kinds of flowers.", "she", "make a bouquet of {k} different kinds",
     "bouquets of {k} different kinds", "kind"),
    ("There are {n} museums in town and {a} wants to visit {k} of them.", "{a}", "choose the museums",
     "sets of museums", "museum"),
    ("A band has {n} new songs.", "they", "pick {k} of them to record", "sets of {k} songs", "song"),
    ("A box holds {n} different chocolates.", "I", "take {k} of them", "handfuls of {k} chocolates", "chocolate"),
    ("{a} owns {n} board games.", "{a}", "pack {k} of them for a trip", "sets of {k} games", "game"),
]


def _choose_prog(rng, n: int, k: int) -> str:
    styles = [f"answer binomial({n}, {k})", f"answer binomial({n}, {k})"]
    if math.comb(n, k) <= 5000:
        styles.append(f"answer length(combinations(1..{n}, {k}))")
    return pick(rng, styles)


@family("counting", 2)
def choose_group(rng):
    setup, who, vp, groups, one_ = pick(rng, _CHOOSE)
    a = pick(rng, NAMES)
    n = rng.randint(5, 20)
    k = rng.randint(2, min(n - 2, 7))
    r = len(list(itertools.combinations(range(n), k))) if n <= 14 else math.comb(n, k)
    fill = dict(n=n, k=k, a=a)
    setup, who, vp, groups = (s.format(**fill) for s in (setup, who, vp, groups))
    can = "can I" if who == "I" else "can you" if who == "you" else f"can {who}"
    can_i = "I can" if who == "I" else "you can" if who == "you" else f"{who} can"

    def ordered(r2):
        v = math.perm(n, k)
        return P(r2, ["And if the order mattered?", "What if the order of the choice counts?",
                      f"<And|Now> if the {k} were chosen in order?", "How many if the order <matters|is important>?"],
                 f"answer factorial({n}) / factorial({n} - {k})", str(v),
                 [f"If order matters there are {v} ways.", f"<Then it's|That gives> {v}.", f"{v} ordered choices."])

    def other_k(r2):
        k2 = pick(r2, [j for j in range(1, min(n, 9)) if j != k])
        v = math.comb(n, k2)

        def ord2(r3):
            w = math.perm(n, k2)
            return P(r3, [f"And if the order of those {k2} mattered?", "What if order counts there?",
                          "<And|Now> with order mattering?"],
                     f"answer factorial({n}) / factorial({n} - {k2})", str(w),
                     [f"<Then|With order> there are {w}.", f"{w} ordered ways.", f"<That's|It comes to> {w}."])
        return P(r2, [f"And if it were {k2} instead of {k}?", f"What about choosing {k2}?",
                      f"<How about|And> {k2} out of the {n}?", f"What if {k2} are chosen instead?"],
                 _choose_prog(r2, n, k2), str(v),
                 [f"Choosing {k2} of {n} gives {v} ways.", f"<Then there are|That gives> {v} ways.",
                  f"{v}<.| choices.>"], follow=[ord2])

    def one_fixed(r2):
        v = math.comb(n - 1, k - 1)
        return P(r2, [f"And if one particular {one_} must be included?",
                      f"How many of those include one {one_} I pick in advance?",
                      f"What if a certain {one_} has to be <in|among> the {k}?"],
                 f"answer binomial({n} - 1, {k} - 1)", str(v),
                 [f"Then you choose the rest from the others: {v} ways.",
                  f"<That leaves|Then there are> {v} ways.", f"{v}<.| choices.>"])

    q = (f"<In how many <different |>ways {can} {vp}|How many <different |possible |>ways are there to {vp}"
         f"|How many <different |possible |>{groups} are there>?")
    i = (f"<in how many <different |>ways {can_i} {vp}|how many <different |possible |>ways there are to {vp}"
         f"|how many <different |possible |>{groups} there are>")
    return Problem(
        ask=pose(rng, setup, q, i),
        program=_choose_prog(rng, n, k), expect=str(r),
        say=sp(rng, [f"<There are|That's|I count> {r} ways to choose {k} from {n}.",
                     f"<That's|It comes to|There are> {r} <different |possible |>choices.",
                     f"{r} ways<.|: binomial({n}, {k}).>", f"<That's|It's> binomial({n}, {k}), which is {r}<.|, so {r} ways.>"]),
        follow=[ordered, other_k, one_fixed],
    )


@family("counting", 2)
def handshakes(rng):
    n = rng.randint(4, 40)
    r = len(list(itertools.combinations(range(n), 2)))
    if rng.random() < 0.5:
        noun, unit = "handshakes", "people"
        facts = (f"<There are {n} people at a meeting|{n} people meet|{n} guests come to a party|A party has {n} guests"
                 f"|{n} delegates meet at a conference>, and <each shakes hands with everyone else once"
                 f"|everyone shakes hands with everyone else exactly once|every pair shakes hands once>.")
        q = "How many handshakes <is that|are there|happen|take place><| in all| altogether>?"
        i = "how many handshakes <there are|that is|happen|take place><| in all| altogether>"
        cond = f"{n} people <each shake hands with everyone else once|all shake hands with each other once>"
        cq = "how many handshakes <are there|happen|is that>?"
        ask_n = "How many people are there?"
        bare = spin(rng, "<Everyone at a party|Everybody at a meeting> shakes hands with everyone else exactly once. How many handshakes is that?")
    else:
        sport = pick(rng, ["chess players", "teams", "tennis players", "darts players", "school teams", "clubs"])
        noun = pick(rng, ["games", "matches"])
        unit = sport
        facts = (f"<In a round-robin, |In a league, |In a tournament, |>{n} {sport} each <play|meet> "
                 f"every other one once.")
        q = f"How many {noun} <are played|is that|are needed|take place><| in all| in total>?"
        i = f"how many {noun} <are played|that is|are needed|take place><| in all| in total>"
        cond = f"{n} {sport} each <play|meet> every other one once"
        cq = f"how many {noun} <are played|are needed|is that>?"
        ask_n = f"How many {sport} are there?"
        bare = spin(rng, f"In a round-robin, the {sport} each play every other one once. How many {noun} are played?")

    def prog(m):
        return pick(rng, [f"answer binomial({m}, 2)", f"answer {m} * ({m} - 1) / 2",
                          f"answer count a in 1..{m}, b in 1..{m} where a < b"])

    def more(r2):
        j = r2.randint(2, 10)
        v = math.comb(n + j, 2)

        def leave(r3):
            m2 = n + j - r3.randint(1, 3)
            w = math.comb(m2, 2)
            return P(r3, [f"And if only {m2} <are left|stay>?", f"<What about|And with> {m2}?"],
                     f"answer binomial({m2}, 2)", str(w), [f"<With|For> {m2} it's {w} {noun}.", f"<Then|That gives> {w}."])
        return P(r2, [f"And if {j} more join?", f"What if {j} more {unit} come?", f"<Suppose|And if> {j} more {unit} turn up."],
                 f"let {ident_(unit)} = {n} + {j}\nanswer ({ident_(unit)}: {ident_(unit)}, {noun}: binomial({ident_(unit)}, 2))",
                 f"({ident_(unit)}: {n + j}, {noun}: {v})",
                 [f"With {n + j} it's {v} {noun}.", f"<Then there are|That makes> {v} {noun}.", f"{v}<.| {noun}.>"],
                 follow=[leave])

    def other(r2):
        m = pick(r2, [k for k in range(3, 60) if k != n])
        v = math.comb(m, 2)
        return P(r2, [f"And with {m}?", f"What about {m} {unit}?", f"<How about|And for> {m} {unit}?"],
                 f"answer binomial({m}, 2)", str(v),
                 [f"With {m} there are {v} {noun}.", f"{v} {noun}.", f"<That gives|Then it's> {v}."])

    return Problem(ask=pose(rng, facts, q, i, cond, cq), program=prog(n), expect=str(r),
                   say=sp(rng, [f"<That's|There are|You get> {r} {noun}<.| in all.| altogether.>",
                                f"<They come|It comes> to {r} {noun}.", f"{r}<.|, one for each pair.>",
                                f"Every pair counts once, so {r} {noun}."]),
                   follow=[more, other],
                   clarify=(bare, ask_n, f"{n}.") if rng.random() < 0.3 else None)


# (setup with {x}, {y}, {z} and {a}; the things; what the question asks; one more choice, for a follow-up)
_OUTFITS = [
    ("{a} has {x} shirts, {y} pairs of trousers and {z} pairs of shoes.", "outfits", "can {a} wear", "hats", "shirts"),
    ("A café offers {x} starters, {y} mains and {z} desserts.", "meals", "can you order", "drinks", "starters"),
    ("A sandwich shop has {x} breads, {y} fillings and {z} sauces.", "sandwiches", "can you get", "cheeses", "breads"),
    ("A car comes in {x} colours, with {y} engines and {z} wheel styles.", "versions of the car", "can be built",
     "interior trims", "colours"),
    ("To get from home to work {a} can take {x} roads to the river, {y} bridges across it and {z} streets after that.",
     "routes", "can {a} take", "car parks at the end", "roads"),
    ("A desk lamp comes in {x} colours, {y} shade shapes and {z} bulb types.", "lamps", "can be ordered",
     "cable lengths", "colours"),
    ("A pizza can have {x} bases, {y} sauces and {z} cheeses.", "pizzas", "can you order", "toppings", "bases"),
    ("A phone comes in {x} colours, {y} memory sizes and {z} cases.", "phones", "can you buy", "chargers", "colours"),
]


@family("counting", 2)
def outfits(rng):
    setup, noun, vp, extra, first = pick(rng, _OUTFITS)
    a = pick(rng, NAMES)
    x, y, z = rng.randint(2, 12), rng.randint(2, 9), rng.randint(2, 8)
    r = len(list(itertools.product(range(x), range(y), range(z))))
    setup, vp = setup.format(a=a, x=x, y=y, z=z), vp.format(a=a)
    pro = f"answer {x} * {y} * {z}" if rng.random() < 0.6 else f"answer product([{x}, {y}, {z}])"

    def add(r2):
        w = r2.randint(2, 6)
        v = x * y * z * w

        def drop(r3):
            return P(r3, [f"And without the {extra} again?", f"What if we leave the {extra} out after all?"],
                     f"answer {x} * {y} * {z}", str(r), [f"<Back to|Then it's> {r}.", f"{r} {noun}<.|, as before.>"])
        return P(r2, [f"And with {w} {extra} to choose from as well?", f"What if there are also {w} {extra}?",
                      f"<And|Now> add {w} {extra}<| to choose from>."],
                 f"answer {x} * {y} * {z} * {w}", str(v),
                 [f"Then there are {v} {noun}.", f"That makes {v}.", f"With {w} {extra} as well, {v}."], follow=[drop])

    def fewer(r2):
        x2 = r2.randint(1, x - 1)
        v = x2 * y * z
        return P(r2, [f"And if only {x2} of the {x} {first} <are|were> available?", f"What if there were {x2} {first} instead of {x}?"],
                 f"answer {x2} * {y} * {z}", str(v), [f"Then it's {v}.", f"<That gives|That leaves> {v} {noun}."])

    q = f"How many <different |possible |>{noun} {vp}<| in all|, taking one of each>?"
    if vp.startswith("can be"):
        i = f"how many <different |possible |>{noun} {vp}<| in all>"
    else:
        subj, verb = vp[4:].rsplit(" ", 1)
        i = f"how many <different |possible |>{noun} {subj} can {verb}<| in all|, taking one of each>"
    return Problem(ask=pose(rng, setup, q, i), program=pro, expect=str(r),
                   say=sp(rng, [f"<There are|That's|You get> {r} <different |possible |>{noun}.",
                                f"{x} times {y} times {z} is {r}<.| {noun}.>",
                                f"<Multiplying the choices gives|One of each gives> {r}.", f"{r}<.| in all.>"]),
                   follow=[add, fewer] if x > 2 else [add])


_CODE_KINDS = ["pin", "letters", "dials", "symbols"]


@family("counting", 2)
def codes(rng):
    kind = pick(rng, _CODE_KINDS)
    repeat = rng.random() < 0.5
    if kind == "pin":
        L, d = rng.randint(2, 6), 10
        noun = pick(rng, ["codes", "PINs"])
        facts = (f"<<A|My|The> <door|phone|bank card|locker>|An alarm|My alarm|The alarm> <code|PIN> has {L} digits<,| and> each <is |>one of "
                 f"the 10 digits.")
        unit = "digit"
    elif kind == "letters":
        L, d = rng.randint(2, 4), 26
        noun = "codes"
        facts = f"<A|Each> <code|tag|label> is made of {L} letters from the 26 letters of the alphabet."
        unit = "letter"
    elif kind == "dials":
        L = rng.randint(2, 6)
        d = rng.randint(max(4, L), 12)
        noun = "settings"
        facts = f"A <bike|suitcase|padlock|gym locker> lock has {L} dials, <each with {d} symbols|and each dial has {d} symbols>."
        unit = "symbol"
    else:
        L = rng.randint(2, 5)
        d = rng.randint(max(6, L), 30)
        noun = "passwords"
        facts = f"A <password|passcode> has {L} characters, each <one|chosen> from a set of {d} symbols."
        unit = "symbol"
    rule = ("<Repeats are allowed.|A {u} can be used more than once.|{U}s may repeat.>" if repeat else
            "<No {u} may be used twice.|All the {u}s must be different.|No {u} can repeat.>")
    rule = rule.replace("{u}", unit).replace("{U}", unit.capitalize())

    def prob(rep):
        if rep:
            v = len(list(itertools.product(range(d), repeat=L))) if d ** L <= 10 ** 5 else d ** L
            return f"answer {d}^{L}", v
        return f"answer factorial({d}) / factorial({d} - {L})", math.perm(d, L)

    prog, r = prob(repeat)

    def share(r2):
        x = F(math.perm(d, L), d ** L)
        return P(r2, [f"So what's the chance a random one has no repeated {unit}?",
                      f"<And|Then> what share of all the {noun} use no {unit} twice?",
                      f"If one is chosen at random from all {d}^{L}, how likely is it that no {unit} repeats?"],
                 *chance(f"answer (factorial({d}) / factorial({d} - {L})) / {d}^{L}", x))

    def flip(r2):
        p2, v2 = prob(not repeat)
        return P(r2, ["And if repeats are allowed?" if not repeat else "And if no repeats are allowed?",
                      "What if repeats were allowed?" if not repeat else f"And without repeating any {unit}?",
                      f"<And|Now> {'with' if not repeat else 'without'} repeated {unit}s?"],
                 p2, str(v2), [f"Then there are {v2}.", f"That gives {v2} <possibilities|{noun}>.", f"{v2}<.| {noun}.>"],
                 follow=[share])

    q = f"How many <different |possible |>{noun} are <there|possible>?"
    i = f"how many <different |possible |>{noun} there are"
    return Problem(ask=pose(rng, facts + " " + rule, q, i), program=prog, expect=str(r),
                   say=sp(rng, [f"<There are|That's|That gives> {r} <possibilities|possible {noun}|{noun}>.",
                                f"<That's|It comes to> {r} different ones.", f"{r}<.| in all.>",
                                f"{r} {noun}<| in total>."]),
                   follow=[flip], keep=[unit])


@family("counting", 3)
def dice_total(rng):
    who = pick(rng, NAMES + ["I", "you"])
    why = pick(rng, ["", " in a board game", " to decide who goes first", " at a game night", " for a bet", " once"])
    roll = {"I": "roll", "you": "roll"}.get(who, "rolls")
    atleast = rng.random() < 0.3
    if atleast:
        t = rng.randint(3, 12)
        val = F(sum(6 - abs(s - 7) for s in range(t, 13)), 36)
        tot = pick(rng, [f"at least {t}", f"{t} or more"])
        op = ">="
    else:
        t = rng.randint(2, 12)
        val = F(6 - abs(t - 7), 36)
        tot = pick(rng, [f"{t}", f"exactly {t}"])
        op = "="
    prog = pick(rng, [f"answer (count a in 1..6, b in 1..6 where a + b {op} {t}) / 36",
                      f"answer probability([a + b {op} {t} for a in 1..6, b in 1..6])"])
    facts = f"{who} {roll} two <standard|fair|ordinary> dice{why}."
    q = f"<What is the <chance|probability> <that|> the total is {tot}|How likely is a total of {tot}>?"
    i = f"<what the <chance|probability> is that the total is {tot}|how likely a total of {tot} is>"
    cond = f"<I|you> <roll|throw> two <standard|fair> dice{why}"
    cq = f"what is the <chance|probability> <of a total of {tot}|that the total is {tot}|that they add up to {tot}>?"

    def three(r2):
        t3 = r2.randint(3, 18)
        v = F(sum(1 for x in itertools.product(range(1, 7), repeat=3) if sum(x) == t3), 216)
        p3 = f"answer (count a in 1..6, b in 1..6, c in 1..6 where a + b + c = {t3}) / 6^3"
        return P(r2, [f"And a total of exactly {t3} with 3 dice?", f"What about 3 dice and a total of {t3}?",
                      f"<How about|And> rolling 3 dice for a total of {t3}?"],
                 *chance(p3, v, "With 3 dice it's"), follow=pct_follow(p3, v))

    def ways(r2):
        n = sum(1 for a, b in itertools.product(range(1, 7), repeat=2) if (a + b >= t if atleast else a + b == t))
        return P(r2, [f"How many of the 36 outcomes of two dice give a total of {tot}?",
                      f"In how many of the 36 ways two dice can land is the total {tot}?",
                      "<And|So> how many of the 36 outcomes is that?"],
                 f"answer count a in 1..6, b in 1..6 where a + b {op} {t}", str(n),
                 [f"{n} of the 36 outcomes.", f"It happens in {plural(n, 'way')}.", f"<That's|There are> {n}<.| outcomes.>"])

    cp, ce, cs = chance(prog, val)
    return Problem(ask=pose(rng, facts, q, i, cond, cq), program=cp, expect=ce, say=sp(rng, cs),
                   follow=[three, ways, *pct_follow(prog, val)], keep=["dice"])


_FACE = ["six", "one", "two", "three", "four", "five"]


@family("counting", 2)
def at_least_one_six(rng):
    n = rng.randint(2, 15)
    word = pick(rng, _FACE)
    who = pick(rng, NAMES)
    why = pick(rng, ["", " in a board game", " to start a game", " at a party", " during a lesson"])
    v = F(sum(math.comb(n, k) * 5 ** (n - k) for k in range(1, n + 1)), 6 ** n)
    prog = pick(rng, [f"answer 1 - (5/6)^{n}", f"let miss = 5/6\nanswer 1 - miss^{n}"])

    def other(r2):
        m = pick(r2, [k for k in range(2, 13) if k != n])
        w = 1 - F(5, 6) ** m
        return P(r2, [f"And with {m} rolls?", f"What if I roll {m} times?", f"<How about|And> {m} rolls instead?"],
                 *chance(f"answer 1 - (5/6)^{m}", w, f"With {m} rolls it's"),
                 follow=pct_follow(f"answer 1 - (5/6)^{m}", w))

    def none(r2):
        w = F(5, 6) ** n
        return P(r2, [f"And the chance of no {word} at all?", f"What's the probability that no {word} comes up<| in the {n} rolls>?",
                      f"<And|So> how likely is it that I never see {an(word)} {word}?"],
                 *chance(f"answer (5/6)^{n}", w))

    facts = f"{who} rolls a <standard|fair> die {n} times{why}."
    q = (f"<What is the <chance|probability> of <getting|rolling> at least one {word}"
         f"|How likely is it that {an(word)} {word} comes up at least once>?")
    i = (f"<what the <chance|probability> of <getting|rolling> at least one {word} is"
         f"|how likely it is that {an(word)} {word} comes up at least once>")
    cond = f"<I|you> roll a <standard|fair> die {n} times{why}"
    cp, ce, cs = chance(prog, v)
    return Problem(
        ask=pose(rng, facts, q, i, cond, q), program=cp, expect=ce, say=sp(rng, cs),
        follow=[*pct_follow(prog, v), other, none], keep=["at least"],
        clarify=(spin(rng, f"What is the chance of getting at least one {word} when I roll a standard die a few times?"),
                 spin(rng, "How many times do you roll it?"), f"{n} times."),
    )


@family("counting", 2)
def coin_heads(rng):
    n = rng.randint(2, 16)
    k = rng.randint(1, n)
    side = pick(rng, ["heads", "tails"])
    sides = side[:-1] if k == 1 else side
    v = F(sum(1 for f in itertools.product((0, 1), repeat=n) if sum(f) == k), 2 ** n)
    styles = [f"answer binomial({n}, {k}) / 2^{n}"]
    if n <= 10:
        styles.append(f"answer (count s in subsets(1..{n}) where length(s) = {k}) / 2^{n}")
    prog = pick(rng, styles)

    def atleast(r2):
        w = F(sum(math.comb(n, i) for i in range(k, n + 1)), 2 ** n)
        return P(r2, [f"And at least {k} {sides}?", f"What about {k} or more {sides}?",
                      f"<How about|And> the chance of {k} or more?"],
                 *chance(f"answer sum([binomial({n}, i) for i in {k}..{n}]) / 2^{n}", w, f"For at least {k} it's"))

    def ways(r2):
        c = math.comb(n, k)
        return P(r2, [f"How many of the 2^{n} sequences have exactly {k} {sides}?",
                      f"<And|So> in how many of the 2^{n} ways the coins can land are there {k} {sides}?"],
                 f"answer binomial({n}, {k})", str(c), [f"{c} of them.", f"<There are|That's> {c} sequences."])

    who = pick(rng, ["I", "you", pick(rng, NAMES)])
    flip = "flips" if who not in ("I", "you") else "flip"
    facts = f"{who} {flip} a fair coin {n} times."
    q = (f"<What is the <chance|probability> of <getting|seeing> exactly {k} {sides}"
         f"|How likely is it to <land|come up> {side} exactly {plural(k, 'time')}>?")
    i = (f"<what the <chance|probability> of <getting|seeing> exactly {k} {sides} is"
         f"|how likely it is to <land|come up> {side} exactly {plural(k, 'time')}>")
    cond = f"<I|you> <flip|toss> a fair coin {n} times"
    cp, ce, cs = chance(prog, v)
    return Problem(ask=pose(rng, facts, q, i, cond, q), program=cp, expect=ce, say=sp(rng, cs),
                   follow=[atleast, ways, *pct_follow(prog, v)], keep=["exactly"])


_BAGS = [("marbles", "a bag"), ("sweets", "a jar"), ("socks", "a drawer"), ("balls", "a box"), ("beads", "a tin"),
         ("buttons", "a pot"), ("tickets", "a hat"), ("pens", "a cup"), ("counters", "a pouch"), ("cubes", "a bucket")]
_COLOURS = ["red", "blue", "green", "yellow", "white", "black", "purple", "orange"]


@family("counting", 3)
def draw_colour(rng):
    thing, box = pick(rng, _BAGS)
    cols = rng.sample(_COLOURS, rng.choice([2, 3]))
    counts = [rng.randint(1, 12) for _ in cols]
    target = rng.randrange(len(cols))
    col = cols[target]
    if counts[target] < 2:
        counts[target] = rng.randint(2, 9)
    c = counts[target]
    total = sum(counts)
    desc = and_list(f"{n} {cl}" for n, cl in zip(counts, cols))
    lets = "\n".join(f"let {cl} = {n}" for n, cl in zip(counts, cols))
    tot = " + ".join(cols)
    mode = pick(rng, ["one", "without", "with"])
    vals = {"one": F(c, total), "without": F(c * (c - 1), total * (total - 1)), "with": F(c, total) ** 2}
    progs = {"one": f"{lets}\nanswer {col} / ({tot})",
             "without": pick(rng, [f"{lets}\nanswer binomial({col}, 2) / binomial({tot}, 2)",
                                   f"{lets}\nanswer {col} / ({tot}) * ({col} - 1) / ({tot} - 1)"]),
             "with": f"{lets}\nanswer ({col} / ({tot}))^2"}
    B = box.capitalize()
    facts = (f"<{B} holds {desc} {thing}|There are {desc} {thing} in {box}|{B} has {desc} {thing}"
             f"|In {box} there are {desc} {thing}>.")
    qs = {
        "one": (f"<If I take one without looking, what is the <chance|probability> it is {col}"
                f"|What is the <chance|probability> that a random one is {col}>?",
                f"<what the <chance|probability> is that a random one is {col}|how likely a random one is to be {col}>"),
        "without": (f"<I take 2 without putting the first back. What is the chance both are {col}"
                    f"|If I draw 2 at once, what is the <chance|probability> that both are {col}>?",
                    f"<what the chance is that 2 drawn at once are both {col}"
                    f"|how likely it is that 2 taken without replacement are both {col}>"),
        "with": (f"<I take one, put it back, and take another. What is the chance both are {col}"
                 f"|If I draw 2 with replacement, what is the <chance|probability> that both are {col}>?",
                 f"<what the chance is that 2 draws with replacement are both {col}"
                 f"|how likely it is that both are {col} if the first goes back before the second draw>"),
    }

    def to(m, ask):
        return lambda r2: P(r2, ask, *chance(progs[m], vals[m], "<Then it's|In that case it's>"))

    follow = {"one": [to("without", [f"And if I take 2 without putting the first back, both {col}?",
                                     f"What about drawing 2 {col} ones in a row, no replacing?",
                                     f"<And|Now> 2 {col} in a row without putting one back?"])],
              "without": [to("with", ["And if I put the first one back before the second draw?",
                                      "What if the first goes back in before I draw again?",
                                      "<And|How about> with replacement?"]),
                          to("one", [f"And the chance a single one is {col}?", "What about just one draw?",
                                     f"<And|So> what's the chance for a single {col}?"])],
              "with": [to("without", ["And if I don't put the first one back?", "What about without replacement?",
                                      "<And|Now> if the first stays out?"])]}[mode]
    q, i = qs[mode]
    cp, ce, cs = chance(progs[mode], vals[mode])
    return Problem(ask=pose(rng, facts, q, i), program=cp, expect=ce,
                   say=sp(rng, cs), follow=follow + pct_follow(progs[mode], vals[mode]), keep=[col])


_CARDS = [("an ace", "aces", 4), ("a king", "kings", 4), ("a queen", "queens", 4), ("a jack", "jacks", 4),
          ("a heart", "hearts", 13), ("a spade", "spades", 13), ("a club", "clubs", 13), ("a diamond", "diamonds", 13),
          ("a red card", "red cards", 26), ("a black card", "black cards", 26), ("a face card", "face cards", 12)]


@family("counting", 2)
def cards(rng):
    one, many, c = pick(rng, _CARDS)
    who = pick(rng, NAMES)
    two = rng.random() < 0.5
    single = F(c, 52)
    both = F(math.comb(c, 2), math.comb(52, 2))
    p_both = pick(rng, [f"answer binomial({c}, 2) / binomial(52, 2)", f"answer {c} / 52 * ({c} - 1) / (52 - 1)"])

    def other(r2):
        o2, m2, c2 = pick(r2, [x for x in _CARDS if x[2] != c])
        if two:
            w = F(c2 * (c2 - 1), 52 * 51)
            return P(r2, [f"And both {m2}? There are {c2} of them.", f"What about 2 {m2}, of which the deck has {c2}?",
                          f"<And|How about> 2 {m2}, with {c2} in the deck?"],
                     *chance(f"answer binomial({c2}, 2) / binomial(52, 2)", w, f"For 2 {m2} it's"))
        w = F(c2, 52)
        return P(r2, [f"And {o2}? The deck has {c2}.", f"What about {o2}, with {c2} {m2} in the deck?",
                      f"<How about|And> {o2}? There are {c2} {m2}."],
                 *chance(f"answer {c2} / 52", w, f"For {o2} it's"))

    def pair(r2):
        return P(r2, [f"And if 2 cards are drawn, what's the chance both are {many}?",
                      f"What about 2 cards, both {many}?", f"<And|Now> drawing 2, both {many}?"],
                 *chance(p_both, both, "Then it's"), follow=pct_follow(p_both, both))

    deck = f"<A standard deck|A standard 52-card deck|An ordinary deck of 52 cards> has {c} {many}."
    if two:
        facts = deck + f" {who} draws 2 cards<| at random| without looking>."
        q = f"<What is the <chance|probability> that both are {many}|How likely is it that both are {many}>?"
        i = f"<what the <chance|probability> is that both are {many}|how likely it is that both are {many}>"
        cp, ce, cs = chance(p_both, both)
        return Problem(ask=pose(rng, facts, q, i), program=cp, expect=ce, say=sp(rng, cs),
                       follow=[other, *pct_follow(p_both, both)])
    facts = deck + f" {who} draws one card at random."
    q = f"<What is the <chance|probability> that it is {one}|How likely is it to be {one}>?"
    i = f"<what the <chance|probability> is that it is {one}|how likely it is to be {one}>"
    prog = pick(rng, [f"answer {c} / 52", f"let {ident_(many)} = {c}\nanswer {ident_(many)} / 52"])
    cp, ce, cs = chance(prog, single)
    return Problem(ask=pose(rng, facts, q, i), program=cp, expect=ce, say=sp(rng, cs),
                   follow=[other, pair])


@family("counting", 3)
def count_in_range(rng):
    while True:
        a = pick(rng, [1, 1, 1, rng.randint(2, 500)])
        b = a + rng.randint(30, 2000)
        k, j = rng.sample([2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 15], 2)
        if k % j and j % k and b // math.lcm(k, j) > (a - 1) // math.lcm(k, j):  # at least one multiple of both
            break

    def mult(x):
        return b // x - (a - 1) // x

    l = k * j // math.gcd(k, j)
    mode = pick(rng, ["one", "both", "either", "but"])
    if mode == "one":
        v, cond, txt = mult(k), f"n mod {k} = 0", f"<divisible by {k}|multiples of {k}>"
        ok = lambda n: n % k == 0  # noqa: E731
    elif mode == "both":
        v, cond, txt = mult(l), f"n mod {k} = 0 and n mod {j} = 0", f"divisible by both {k} and {j}"
        ok = lambda n: n % k == 0 and n % j == 0  # noqa: E731
    elif mode == "either":
        v, cond, txt = mult(k) + mult(j) - mult(l), f"n mod {k} = 0 or n mod {j} = 0", f"divisible by {k} or {j}<| or both>"
        ok = lambda n: n % k == 0 or n % j == 0  # noqa: E731
    else:
        v, cond, txt = mult(k) - mult(l), f"n mod {k} = 0 and n mod {j} != 0", f"divisible by {k} but not by {j}"
        ok = lambda n: n % k == 0 and n % j != 0  # noqa: E731
    assert v == sum(1 for n in range(a, b + 1) if ok(n))
    prog = pick(rng, [f"answer count n in {a}..{b} where {cond}", f"answer length([n for n in {a}..{b} where {cond}])"])
    span = f"<from {a} to {b}|between {a} and {b} inclusive|from {a} up to {b}|from {a} to {b}, both included>"

    def plain(r2):
        m = pick(r2, [x for x in (3, 4, 6, 7, 9, 10, 11) if x not in (k, j)])
        w = mult(m)
        return P(r2, [f"And how many are divisible by {m}?", f"What about multiples of {m} in that range?",
                      f"<And|Now> how many are multiples of {m}?"],
                 f"answer count n in {a}..{b} where n mod {m} = 0", str(w),
                 [f"{w} of them are divisible by {m}.", f"There are {w}.", f"<That's|I count> {w}."])

    def largest(r2):
        top = max(n for n in range(a, b + 1) if ok(n))
        return P(r2, ["Which is the largest of them?", "And the biggest one?", "<So|And> what is the largest such number?"],
                 f"answer max([n for n in {a}..{b} where {cond}])", str(top),
                 [f"The largest is {top}.", f"<It's|That's> {top}."])

    if rng.random() < 0.5:
        facts = f"<Take|Consider|Look at|Think of> the whole numbers {span}."
        q, i = f"How many <of them|of those> are {txt}?", f"how many of them are {txt}"
    else:
        facts = ""
        q = f"How many <whole numbers|integers|numbers> {span} are {txt}?"
        i = f"how many <whole numbers|integers|numbers> {span} are {txt}"
    return Problem(
        ask=pose(rng, facts, q, i, f"you count the whole numbers {span}", f"how many are {txt}?"),
        program=prog, expect=str(v),
        say=sp(rng, [f"{v} numbers from {a} to {b} are {txt}.", f"There are {v}.", f"I count {v}.",
                     f"<That's|It comes to> {v}<.| numbers.>"]),
        follow=[plain, largest] if v else [plain],
    )


_SEATS = ["chairs in a row", "seats in a row at the cinema", "places in a queue", "spots in a line for a photo",
          "seats along one side of a bench", "places in a line at the bus stop", "seats in a row on a train"]


@family("counting", 2)
def not_adjacent(rng):
    n = rng.randint(4, 7)
    x, y = people(rng, 2)
    where = pick(rng, _SEATS)
    fact = math.factorial(n)
    apart = sum(1 for s in itertools.permutations(range(n)) if abs(s.index(0) - s.index(1)) != 1)
    op = pick(rng, ["!= 1", "> 1"])

    def free(r2):
        return P(r2, ["And with no rule at all?", "How many if anyone can go anywhere?", "<And|What about> without the rule?"],
                 f"answer factorial({n})", str(fact),
                 [f"Without the rule there are {fact}.", f"{fact} ways.", f"<That's|Then it's> {fact}."])

    def together(r2):
        w = sum(1 for s in itertools.permutations(range(n)) if abs(s.index(0) - s.index(1)) == 1)
        return P(r2, [f"And if {x} and {y} must be next to each other?", "What if they insist on being side by side?",
                      f"<And|Now> how many keep {x} and {y} together?"],
                 f"answer count s in permutations(1..{n}) where abs(get(s, 1) - get(s, 2)) = 1",
                 str(w), [f"Then there are {w} ways.", f"{w} arrangements keep them together.", f"<That's|It's> {w}."],
                 follow=[free])

    facts = (f"<{n} people, including {x} and {y}, take {n} {where}|{x}, {y} and {n - 2} others take {n} {where}>."
             f" {x} and {y} <must not be next to each other|can't be side by side|must not be neighbours>.")
    q = "<How many arrangements are possible|In how many ways can they be placed|How many orders work>?"
    i = "<how many arrangements are possible|in how many ways they can be placed|how many orders work>"
    cond = f"{n} people, {x} and {y} among them, take {n} {where} and {x} and {y} must not be next to each other"
    cq = "<how many arrangements are possible|in how many ways can it be done>?"
    return Problem(
        ask=pose(rng, facts, q, i, cond, cq),
        program=f"answer count s in permutations(1..{n}) where abs(get(s, 1) - get(s, 2)) {op}",
        expect=str(apart),
        say=sp(rng, [f"There are {apart} arrangements with {x} and {y} apart.", f"{apart} ways.",
                     f"<That's|It comes to> {apart}<.| arrangements.>", f"{apart} of the possible orders keep them apart."]),
        follow=[together, free],
    )


def _paths(w, h):
    row = [1] * (w + 1)
    for _ in range(h):
        for i in range(1, w + 1):
            row[i] += row[i - 1]
    return row[w]


@family("counting", 2)
def grid_paths(rng):
    w, h = rng.randint(2, 9), rng.randint(2, 9)
    r = _paths(w, h)
    a = pick(rng, NAMES)
    form = pick(rng, ["walk", "robot", "grid"])
    prog = pick(rng, [f"answer binomial({w} + {h}, {w})", f"answer factorial({w} + {h}) / (factorial({w}) * factorial({h}))"])
    if form == "walk":
        facts = (f"<{a}'s school is|The park is|The café is> {w} blocks east and {h} blocks north of {a}'s home,"
                 f" and {a} <always heads|only walks> east or north.")
        q = "How many <different |>shortest routes are there?"
        i = "how many <different |>shortest routes there are"
        cond = f"{a} walks {w} blocks east and {h} blocks north, only ever heading east or north"
        cq = "how many routes are there?"
    elif form == "robot":
        facts = "A robot on a grid <moves|can move> only right or up<.|, one square at a time.>"
        q = f"How many paths take it {w} steps right and {h} steps up?"
        i = f"how many paths take it {w} steps right and {h} steps up"
        cond = f"a robot must go {w} squares right and {h} squares up, moving only right or up"
        cq = "how many different paths can it take?"
    else:
        facts = f"<A grid is|Picture a grid> {w} squares wide and {h} squares tall."
        q = "How many paths go from the bottom-left corner to the top-right corner moving only right or up?"
        i = "how many paths go from the bottom-left corner to the top-right corner, moving only right or up"
        cond = f"you cross {an(w)} {w} by {h} grid from one corner to the opposite one, moving only right or up"
        cq = "how many paths are there?"

    def bigger(r2):
        w2, h2 = r2.randint(2, 10), r2.randint(2, 10)
        v = _paths(w2, h2)
        return P(r2, [f"And for {w2} across and {h2} up?", f"What about {w2} by {h2}?", f"<And|How about> {w2} right and {h2} up?"],
                 f"answer binomial({w2} + {h2}, {w2})", str(v), [f"Then there are {v} paths.", f"{v} routes.", f"<That's|It's> {v}."])

    def square(r2):
        m = max(w, h)
        v = _paths(m, m)
        return P(r2, [f"And if it were {m} by {m}?", f"What about a square, {m} each way?"],
                 f"answer binomial({m} + {m}, {m})", str(v), [f"{v} paths.", f"<Then|That gives> {v}."])

    return Problem(ask=pose(rng, facts, q, i, cond, cq), program=prog, expect=str(r),
                   say=sp(rng, [f"There are {r} <shortest routes|paths>.", f"{r} different paths.",
                                f"<That's|It comes to> {r}<.| routes.>", f"<That's|It's> binomial({w} + {h}, {w}), which gives {r}."]),
                   follow=[bigger, square] if w != h else [bigger])


_ANAGRAM = ("banana apple letter coffee balloon pepper committee success assess tomato cheese puzzle little parallel "
            "address google bubble giraffe kitten mammal noodle rabbit summer teepee tattoo bottle cookie butter "
            "cabbage dinner hammer ladder marble pizza puppy carrot cotton mirror pillow sleeve tennis yellow "
            "banner arrow window kettle needle level mommy happy shell hello street sheep tree moon book door "
            "letters papaya potato bread river mississippi").split()


def _anagrams(w: str) -> int:
    if len(w) <= 7:
        return len(set(itertools.permutations(w)))
    r = math.factorial(len(w))
    for k in Counter(w).values():
        r //= math.factorial(k)
    return r


def _anagram_prog(rng, w: str) -> str:
    styles = [f'let w = "{w}"\nanswer factorial(length(w)) / product([factorial(n) for n in values(tally([c for c in w]))])']
    if len(w) <= 6:
        styles.append(f'answer length(unique(permutations([c for c in "{w}"])))')
    return pick(rng, styles)


@family("counting", 2)
def anagrams(rng):
    pool = _ANAGRAM + [x for x in WORDS if len(x) <= 10]
    w = pick(rng, pool)
    r = _anagrams(w)

    def other(r2):
        w2 = pick(r2, [x for x in pool if x != w])
        v = _anagrams(w2)
        return P(r2, [f'And for "{w2}"?', f'What about the word "{w2}"?', f'<How about|And> "{w2}"?'],
                 _anagram_prog(r2, w2), str(v), [f'"{w2}" has {v} arrangements.', f"That one gives {v}.", f"{v}<.| for that one.>"],
                 keep=[w2])

    def distinct_letters(r2):
        v = math.factorial(len(w))
        return P(r2, ["And if every letter counted as different?", "How many if the repeated letters were told apart?",
                      "<And|What about> if no two letters were alike?"],
                 f'answer factorial(length("{w}"))', str(v), [f"Then it would be {v}.", f"{v} orders.", f"<That's|It'd be> {v}."])

    def length_(r2):
        return P(r2, ["How many letters does it have?", f'<And|So> how long is "{w}"?'],
                 f'answer length("{w}")', str(len(w)), [f'"{w}" has {len(w)} letters.', f"{len(w)} letters."])

    q = (f'<How many different arrangements are there of the letters in "{w}"'
         f'|In how many distinct ways can the letters of "{w}" be ordered'
         f'|How many different "words" can be made by rearranging all the letters of "{w}">?')
    i = (f'<how many different arrangements there are of the letters in "{w}"'
         f'|in how many distinct ways the letters of "{w}" can be ordered'
         f'|how many different "words" can be made by rearranging all the letters of "{w}">')
    facts = pick(rng, ["", "", "<I'm playing a word game.|We're playing with letter tiles.|My kid is doing a word puzzle.>"])
    return Problem(
        ask=pose(rng, facts, q, i), program=_anagram_prog(rng, w), expect=str(r),
        say=sp(rng, [f'The letters of "{w}" can be arranged in {r} different ways.', f"There are {r} distinct arrangements.",
                     f"<That's|It comes to> {r}<.| arrangements.>", f'{r} for "{w}".']),
        follow=[other, distinct_letters, length_], keep=[w],
    )


@family("counting", 1)
def lottery(rng):
    n = rng.randint(20, 90)
    k = rng.randint(3, 7)
    c = math.comb(n, k)
    kind = pick(rng, ["lottery", "raffle draw", "number game", "prize draw"])

    def tickets(r2):
        return P(r2, ["How many different tickets are possible?", "And how many possible tickets are there?",
                      f"<So|And> how many ways are there to pick {k} of the {n}?"],
                 f"answer binomial({n}, {k})", str(c),
                 [f"There are {c} possible tickets.", f"{c} different tickets.", f"<That's|It's> {c}."])

    def tickets2(n2, c2):
        return lambda r3: P(r3, ["And how many tickets is that?", "So how many different tickets?"],
                            f"answer binomial({n2}, {k})", str(c2), [f"{c2} tickets.", f"<That's|There are> {c2}."])

    def other(r2):
        n2 = pick(r2, [x for x in range(20, 91) if x != n])
        c2 = math.comb(n2, k)
        return P(r2, [f"And if the numbers ran from 1 to {n2}?", f"What if it were {k} from {n2}?",
                      f"<How about|And> with numbers 1 to {n2}?"],
                 f"answer 1 / binomial({n2}, {k})", vnum(F(1, c2)),
                 [f"Then it's 1 in {c2}.", f"That would be 1/{c2}.", f"<Only|Just> 1 in {c2}."], follow=[tickets2(n2, c2)])

    def two(r2):
        m = r2.randint(2, 10)
        v = F(m, c)
        return P(r2, [f"And if I buy {m} different tickets?", f"What if I play {m} different tickets?"],
                 *chance(f"answer {m} / binomial({n}, {k})", v, "Then it's"))

    facts = f"<A|The> {kind} draws {k} <different |>numbers from 1 to {n}."
    q = (f"<If I pick {k}, what is the chance I match them all|What is the chance that my {k} numbers are the ones drawn"
         f"|How likely is it that I get all {k} right>?")
    i = (f"<what the chance is that my {k} numbers are the ones drawn|how likely it is that I get all {k} right"
         f"|what my chance of matching all {k} is>")
    cond = f"<I|you> choose {k} different numbers from 1 to {n} and {k} are drawn"
    cq = f"what is the chance <of matching all {k}|that <I|you> get all {k} right>?"
    return Problem(
        ask=pose(rng, facts, q, i, cond, cq), program=f"answer 1 / binomial({n}, {k})", expect=vnum(F(1, c)),
        say=sp(rng, [f"The chance is 1 in {c}.", f"It's 1/{c}.", f"<Only|Just> 1 in {c}.", f"1 in {c}<.|: very unlikely.>"]),
        follow=[tickets, other, two],
    )


# ------------------------------------------------------------------------------------------------- counting: new

_GROUPS = ["club", "class", "team", "choir", "book club", "chess club", "student council", "band", "drama group"]
_ROLES = ["a president", "a secretary", "a treasurer", "a captain", "a vice-captain", "a chair", "a spokesperson",
          "a note-taker"]


@family("counting", 2)
def committee_roles(rng):
    n = rng.randint(4, 15)
    k = rng.randint(2, min(4, n - 1))
    roles = rng.sample(_ROLES, k)
    group = pick(rng, _GROUPS)
    v = math.perm(n, k)
    assert v == sum(1 for _ in itertools.permutations(range(n), k))
    styles = [f"answer factorial({n}) / factorial({n} - {k})"]
    if k <= 3 and n <= 12:
        bs = ", ".join(f"{b} in 1..{n}" for b in "abc"[:k])
        styles.append(f"answer count {bs} where distinct({', '.join('abc'[:k])})")
    facts = (f"<The|Our|A> {group} has {n} members<.| and will vote soon.> <It needs|They must choose|It has to elect> "
             f"{and_list(roles)}<, and no one can hold two roles|, all different people|, each a different member>.")
    q = "<In how many ways can the roles be filled|How many different ways are there to choose them|How many outcomes are possible>?"
    i = "<in how many ways the roles can be filled|how many different ways there are to choose them|how many outcomes are possible>"
    cond = f"<a|the> {group} of {n} <members|people> <chooses|elects> {and_list(roles)}, each a different member"
    cq = "<in how many ways can that be done|how many different results are possible>?"

    def no_roles(r2):
        w = math.comb(n, k)
        return P(r2, [f"And if it were just a committee of {k}, with no roles?", f"What if the {k} had no titles, just a group?",
                      "<And|Now> ignoring who gets which role?"],
                 f"answer binomial({n}, {k})", str(w), [f"Then it's {w}.", f"{w} groups.", f"<That's|There are> {w} ways."])

    def double(r2):
        w = n ** k
        return P(r2, ["And if one person could hold several roles?", "What if the same member may take more than one role?",
                      "<And|Now> if roles may be doubled up?"],
                 f"answer {n}^{k}", str(w), [f"Then there are {w}.", f"{w} ways.", f"<That gives|That's> {w}."])

    return Problem(ask=pose(rng, facts, q, i, cond, cq), program=pick(rng, styles), expect=str(v),
                   say=sp(rng, [f"<There are|That's|You get> {v} ways.", f"{v} <different |possible |>outcomes.",
                                f"<That's|It comes to> {v}<.| ways to fill them.>",
                                f"{v} ways to fill the roles."]),
                   follow=[no_roles, double])


_SWEETS = ["sweets", "marbles", "stickers", "apples", "coins", "biscuits", "balloons", "pencils"]


@family("counting", 2)
def share_sweets(rng):
    c = rng.randint(2, 4)
    kids = people(rng, c)
    s = rng.randint(3, 15 if c <= 3 else 12)
    thing = pick(rng, _SWEETS)
    least = pick(rng, [0, 1])

    def ways(s, c, least):
        return sum(1 for xs in itertools.product(range(least, s + 1), repeat=c) if sum(xs) == s)

    v = ways(s, c, least)
    assert v == math.comb(s - least * c + c - 1, c - 1)
    names = [n.lower() for n in kids]

    def prog(s, least):
        return (f"answer count {', '.join(f'{x} in {least}..{s}' for x in names)} "
                f"where {' + '.join(names)} = {s}")

    rule = ("<Each child can get any number, 0 included.|Some may get 0.|A child may end up with 0.>" if least == 0 else
            "<Each gets at least 1.|Everyone gets at least 1.|No one gets fewer than 1.>")
    facts = f"{and_list(kids)} share {s} identical {thing}<| between them|>. {rule}"
    q = (f"<In how many ways can the {thing} be shared out|How many different ways are there to share them"
         f"|How many different splits are possible>?")
    i = (f"<in how many ways the {thing} can be shared out|how many different ways there are to share them"
         f"|how many different splits are possible>")

    def flip(r2):
        l2 = 1 - least
        w = ways(s, c, l2)
        return P(r2, ["And if everyone must get at least 1?" if l2 else "And if some may get 0?",
                      "What if each child gets at least 1?" if l2 else "What if a child can get 0?"],
                 prog(s, l2), str(w), [f"Then there {'is' if w == 1 else 'are'} {plural(w, 'way')}.", f"{w}<.| {'split' if w == 1 else 'splits'}.>", f"<That's|It's> {w}."])

    def more(r2):
        s2 = pick(r2, [x for x in range(3, 13) if x != s])
        w = ways(s2, c, least)
        return P(r2, [f"And with {s2} {thing}?", f"What if there were {s2}?", f"<How about|And> with {s2} {thing}?"],
                 prog(s2, least), str(w), [f"With {s2} it's {w}.", f"{plural(w, 'way')}.", f"<Then|That gives> {w}."])

    return Problem(ask=pose(rng, facts, q, i), program=prog(s, least), expect=str(v),
                   say=sp(rng, [f"<There {'is' if v == 1 else 'are'}|That's|I count> {plural(v, 'way')}.", f"{v} different {'split' if v == 1 else 'splits'}.",
                                f"<It comes to|That gives> {v}<.| {'way' if v == 1 else 'ways'}.>", f"{plural(v, 'way')} to share the {s} {thing}."]),
                   follow=[flip, more])


@family("counting", 2)
def round_table(rng):
    n = rng.randint(3, 10)
    v = math.factorial(n - 1)
    if n <= 7:  # count the seatings that differ by more than a turn, by brute force
        assert v == len({min(p[i:] + p[:i] for i in range(n)) for p in itertools.permutations(range(n))})
    where = pick(rng, ["a round table", "a round dinner table", "a circular table", "a campfire", "a round picnic table"])
    who = pick(rng, ["friends", "guests", "people", "players", "cousins", "colleagues"])
    styles = [f"answer factorial({n}) / {n}"]
    if n <= 7:
        styles.append(f"answer length(permutations(1..{n})) / {n}")
    rule = ("<Seatings that are rotations of each other count as the same."
            "|Only who sits next to whom matters, so turning everyone round the table changes nothing."
            "|Two seatings are the same if one is the other turned round the table.>")
    facts = f"{n} {who} sit around {where}. {rule}"
    q = "<How many different seatings are there|In how many ways can they sit|How many arrangements are possible>?"
    i = "<how many different seatings there are|in how many ways they can sit|how many arrangements are possible>"

    def row(r2):
        w = math.factorial(n)
        return P(r2, ["And if they sat in a row instead?", "What if they sat on a bench in a line?",
                      "<And|How about> in a straight row?"],
                 f"answer factorial({n})", str(w), [f"In a row it's {w}.", f"{w} orders.", f"<Then it's|That gives> {w}."])

    def more(r2, correction=False):
        m = pick(r2, [x for x in range(3, 12) if x != n])
        w = math.factorial(m - 1)
        return P(r2, [f"I meant {m} {who}, not {n}.", f"There are actually {m} {who}."] if correction else
                 [f"And with {m} {who}?", f"What if {m} sat down instead?", f"<How about|And> {m} of them?"],
                 f"answer factorial({m}) / {m}", str(w), [f"With {m} it's {w}.", f"{w}.", f"<Then|That's> {w} seatings."])

    return Problem(ask=pose(rng, facts, q, i), program=pick(rng, styles), expect=str(v),
                   say=sp(rng, [f"<There are|That's> {v} different seatings.", f"{v} ways.",
                                f"<It comes to|That gives> {v}<.|: {n} factorial divided by {n}.>",
                                f"{v} arrangements round the table."]),
                   follow=[row, more], correct=lambda r: more(r, True))


def _derange(n: int) -> int:
    d = [1, 0]
    for k in range(2, n + 1):
        d.append((k - 1) * (d[-1] + d[-2]))
    return d[n]


_DERANGE = [("{n} letters are put into {n} addressed envelopes at random, one in each.",
             "none goes into its own envelope", "letters"),
            ("{n} friends draw names from a hat for a gift swap, one name each.",
             "nobody draws their own name", "friends"),
            ("{n} guests leave their coats, and the coats are handed back at random, one each.",
             "nobody gets their own coat back", "guests"),
            ("{n} students swap their tests for marking, each marking one test.",
             "nobody marks their own test", "students")]


@family("counting", 2)
def derangements(rng):
    n = rng.randint(3, 7)
    setup, cond_, who = pick(rng, _DERANGE)
    v = sum(1 for p in itertools.permutations(range(n)) if all(p[i] != i for i in range(n)))
    assert v == _derange(n)
    prog = f"answer count p in permutations(1..{n}) where all i in 1..{n}: get(p, i) != i"
    facts = setup.format(n=n)
    q = f"<In how many of the possible ways does it happen that {cond_}|How many ways are there in which {cond_}>?"
    i = f"<in how many ways it can happen that {cond_}|how many ways there are in which {cond_}>"

    def likely(r2):
        x = F(v, math.factorial(n))
        cprog = f"answer (count p in permutations(1..{n}) where all i in 1..{n}: get(p, i) != i) / factorial({n})"
        return P(r2, ["And what is the chance of that?", "So how likely is that?", "<And|What's> the probability of it?"],
                 *chance(cprog, x), follow=pct_follow(cprog, x))

    def more(r2):
        m = pick(r2, [x for x in range(3, 8) if x != n])
        w = _derange(m)
        return P(r2, [f"And with {m} {who}?", f"What about {m}?", f"<How about|And if there were> {m}?"],
                 f"answer count p in permutations(1..{m}) where all i in 1..{m}: get(p, i) != i", str(w),
                 [f"With {m} it's {w}.", f"{w} ways.", f"<Then|That gives> {w}."])

    return Problem(ask=pose(rng, facts, q, i), program=prog, expect=str(v),
                   say=sp(rng, [f"In {v} of the possible orders.", f"{v} ways.",
                                f"<That's|It comes to> {v}.", f"{v}<.| of them.>"]),
                   follow=[likely, more])


# traits: (key, plural, singular, plural not, singular not)
_TRAITS = [("sport", "play sport", "plays sport", "don't play sport", "doesn't play sport"),
           ("music", "play an instrument", "plays an instrument", "don't play an instrument", "doesn't play an instrument"),
           ("dog", "have a dog", "has a dog", "don't have a dog", "doesn't have a dog"),
           ("glasses", "wear glasses", "wears glasses", "don't wear glasses", "doesn't wear glasses"),
           ("coffee", "drink coffee", "drinks coffee", "don't drink coffee", "doesn't drink coffee"),
           ("bike", "cycle to work", "cycles to work", "don't cycle to work", "doesn't cycle to work"),
           ("garden", "have a garden", "has a garden", "don't have a garden", "doesn't have a garden"),
           ("spanish", "speak Spanish", "speaks Spanish", "don't speak Spanish", "doesn't speak Spanish")]


@family("counting", 2)
def two_way_table(rng):
    A, B = rng.sample(_TRAITS, 2)
    both, a_only, b_only, neither = (rng.randint(3, 60) for _ in range(4))
    where = pick(rng, ["In a survey", "In a class", "At an office", "In a club", "In a group of people asked"])
    ka, kb = A[0], B[0]
    lets = f"let both = {both}\nlet {ka}_only = {a_only}\nlet {kb}_only = {b_only}\nlet neither = {neither}"
    table = (f"{where}, {both} {A[1]} and {B[1]}, {a_only} {A[1]} but {B[3]}, {b_only} {B[1]} but {A[3]}, "
             f"and {neither} do neither.")
    modes = {  # (value, program, given (singular), target after "they", target after "someone who ...")
        "a|b": (F(both, both + b_only), f"both / (both + {kb}_only)", B[2], f"also {A[1]}", f"also {A[2]}"),
        "b|a": (F(both, both + a_only), f"both / (both + {ka}_only)", A[2], f"also {B[1]}", f"also {B[2]}"),
        "a|nb": (F(a_only, a_only + neither), f"{ka}_only / ({ka}_only + neither)", B[4], A[1], A[2]),
        "b|na": (F(b_only, b_only + neither), f"{kb}_only / ({kb}_only + neither)", A[4], B[1], B[2]),
    }
    mode = pick(rng, list(modes))
    x, expr, given, they, target = modes[mode]
    prog = f"{lets}\nanswer {expr}"
    q = (f"<If <one of them|someone> chosen at random {given}, what is the <chance|probability> that they {they}"
         f"|What is the <chance|probability> that someone who {given} {target}>?")
    i = f"<what the chance is that someone who {given} {target}|how likely it is that a person who {given} {target}>"

    def total(r2):
        t = both + a_only + b_only + neither
        return P(r2, ["How many people is that in all?", "And how many were asked altogether?", "<So|And> how many in total?"],
                 f"answer {both} + {a_only} + {b_only} + {neither}", str(t), [f"{t} people.", f"<That's|There are> {t} in all."])

    def other(r2):
        m2 = pick(r2, [m for m in modes if m != mode])
        x2, e2, g2, _, t2 = modes[m2]
        return P(r2, [f"And the chance that someone who {g2} {t2}?", f"What about the chance that a person who {g2} {t2}?"],
                 *chance(f"{lets}\nanswer {e2}", x2, "<Then it's|That one is>"))

    cp, ce, cs = chance(prog, x)
    return Problem(ask=pose(rng, table, q, i), program=cp, expect=ce, say=sp(rng, cs),
                   follow=[other, total, *pct_follow(prog, x)])


@family("counting", 2)
def ordered_draws(rng):
    thing, box = pick(rng, _BAGS)
    cols = rng.sample(_COLOURS, rng.choice([2, 3]))
    counts = [rng.randint(2, 9) for _ in cols]
    k = pick(rng, [2, 2, 3])
    order = [pick(rng, cols) for _ in range(k)]
    items = [c for c, n in zip(cols, counts) for _ in range(n)]
    hits = sum(1 for p in itertools.permutations(range(len(items)), k) if [items[j] for j in p] == order)
    x = F(hits, math.perm(len(items), k))
    lets = "\n".join(f"let {c} = {n}" for c, n in zip(cols, counts)) + f"\nlet total = {' + '.join(cols)}"
    parts = []
    for j, c in enumerate(order):
        used = sum(1 for o in order[:j] if o == c)
        num = c if used == 0 else f"({c} - {used})"
        den = "total" if j == 0 else f"(total - {j})"
        parts.append(f"{num} / {den}")
    prog = f"{lets}\nanswer {' * '.join(parts)}"
    B = box.capitalize()
    desc = and_list(f"{n} {c}" for n, c in zip(counts, cols))
    facts = f"<{B} holds {desc} {thing}|There are {desc} {thing} in {box}|{B} has {desc} {thing}>."
    seq = ", then ".join(order)
    q = (f"<If I take {k} out one at a time without putting any back, what is the chance I get {seq}, in that order"
         f"|Drawing {k} without replacement, what is the <chance|probability> of {seq}, in that order>?")
    i = (f"<what the chance is of drawing {seq}, in that order, without putting any back"
         f"|how likely {seq} is, in that order, when {k} are drawn without replacement>")

    def back(r2):
        y = F(1)
        tot = sum(counts)
        for c in order:
            y *= F(counts[cols.index(c)], tot)
        p2 = f"{lets}\nanswer {' * '.join(f'{c} / total' for c in order)}"
        return P(r2, ["And if each one goes back before the next draw?", "What if I put each one back first?",
                      "<And|How about> with replacement?"], *chance(p2, y, "<Then it's|With replacement it's>"))

    cp, ce, cs = chance(prog, x)
    return Problem(ask=pose(rng, facts, q, i), program=cp, expect=ce, say=sp(rng, cs),
                   follow=[back, *pct_follow(prog, x)], keep=["order"])


@family("counting", 2)
def birthday_month(rng):
    n = rng.randint(3, 8)
    if n <= 4:
        same = sum(1 for ms in itertools.product(range(12), repeat=n) if len(set(ms)) < n)
        x = F(same, 12 ** n)
    else:
        x = 1 - F(math.perm(12, n), 12 ** n)
    assert x == 1 - F(math.prod(range(12 - n + 1, 13)), 12 ** n)
    prog = pick(rng, [f"answer 1 - factorial(12) / factorial(12 - {n}) / 12^{n}",
                      f"answer 1 - binomial(12, {n}) * factorial({n}) / 12^{n}"])
    who = pick(rng, ["friends", "people", "colleagues", "children", "players"])
    facts = (f"<There are {n} {who} at a party|{n} {who} meet up|A room holds {n} {who}>. <Assume|Suppose> each was born "
             f"in one of the 12 months, all equally likely<| and independently>.")
    q = "<What is the chance that at least 2 share a birth month|How likely is it that at least 2 of them were born in the same month>?"
    i = "<what the chance is that at least 2 share a birth month|how likely it is that at least 2 were born in the same month>"

    def alldiff(r2):
        y = 1 - x
        return P(r2, ["And the chance that all the months are different?", "What about everyone in a different month?",
                      "<So|And> how likely is it that no 2 share a month?"],
                 *chance(f"answer factorial(12) / factorial(12 - {n}) / 12^{n}", y))

    def more(r2, correction=False):
        m = pick(r2, [k for k in range(2, 10) if k != n])
        y = 1 - F(math.perm(12, m), 12 ** m)
        p2 = f"answer 1 - factorial(12) / factorial(12 - {m}) / 12^{m}"
        return P(r2, [f"I meant {m} {who}, not {n}.", f"There are actually {m} {who}."] if correction else
                 [f"And with {m} {who}?", f"What if there were {m}?", f"<How about|And for> {m} of them?"],
                 *chance(p2, y, f"With {m} it's"), follow=pct_follow(p2, y))

    cp, ce, cs = chance(prog, x)
    return Problem(ask=pose(rng, facts, q, i), program=cp, expect=ce, say=sp(rng, cs),
                   follow=[alldiff, more, *pct_follow(prog, x)], keep=["month"], correct=lambda r: more(r, True))


# ================================================================================================= numbers

@family("numbers", 2)
def common_divisor(rng):
    g = rng.randint(2, 30)
    while True:
        x, y = rng.randint(2, 15), rng.randint(2, 15)
        if x != y and math.gcd(x, y) == 1:
            break
    a, b = g * x, g * y
    r = max(d for d in range(1, min(a, b) + 1) if a % d == 0 and b % d == 0)
    c1, c2 = rng.sample(_COLOURS, 2)
    name = pick(rng, NAMES)
    form = pick(rng, ["plain", "bouquet", "tile", "bags"])
    prog = pick(rng, [f"answer gcd({a}, {b})", f"answer max([d for d in factors({a}) where {b} mod d = 0])"])
    if form == "plain":
        facts = ""
        q = (f"<What is the greatest common divisor of {a} and {b}|What's the gcd of {a} and {b}"
             f"|What is the largest number that divides both {a} and {b}|Which is the biggest number that goes into both {a} and {b}>?")
        i = (f"<what the greatest common divisor of {a} and {b} is|what the gcd of {a} and {b} is"
             f"|the largest number that divides both {a} and {b}>")
        say = [f"The greatest common divisor is {r}.", f"<It's|That's> {r}.", f"The gcd of {a} and {b} is {r}.",
               f"{r} is the largest number that <divides|goes into> both."]
    elif form == "bouquet":
        facts = (f"<{name} has|There are> {a} {c1} roses and {b} {c2} roses<| for a wedding>, and {name} wants identical "
                 f"bouquets<,| that use them all,> with no roses left over.")
        q = "<What is the most bouquets that can be made|How many bouquets can there be at most>?"
        i = "<the largest number of bouquets that can be made|how many bouquets there can be at most>"
        say = [f"{name} can make {r} bouquets.", f"At most {r} identical bouquets.", f"<That's|It's> {r} bouquets<.|, each the same.>",
               f"{r}<.|, the gcd of {a} and {b}.>"]
    elif form == "tile":
        facts = f"<A floor|A room|A patio> is {a} cm by {b} cm<| and needs square tiles>."
        q = ("<What is the largest square tile, in whole centimetres, that covers it exactly"
             "|How big can a square tile be, in whole centimetres, if it covers it with no cutting>?")
        i = ("<the largest square tile, in whole centimetres, that covers it exactly"
             "|how big a square tile can be, in whole centimetres, if none are cut>")
        say = [f"The largest tile is {r} cm on each side.", f"Tiles of {r} cm by {r} cm.", f"<It's|That's> {r} cm.",
               f"{r} cm<.| squares.>"]
    else:
        facts = f"<{name} has|There are> {a} pencils and {b} erasers to pack into identical bags with nothing left over."
        q = "<How many bags at most|What is the largest number of bags|How many bags can be filled at most>?"
        i = "<how many bags can be filled at most|the largest number of bags>"
        say = [f"{r} bags at most.", f"{name} can fill {r} identical bags.", f"<That's|It's> {r} bags.", f"{r}<.| bags.>"]

    def the_lcm(r2):
        v = a * b // r
        return P(r2, ["And the lowest common multiple?", f"What's the lcm of {a} and {b}?",
                      f"<And|Now> the smallest number that both {a} and {b} divide?"],
                 f"answer lcm({a}, {b})", str(v),
                 [f"The lowest common multiple is {v}.", f"The lcm is {v}.", f"<That's|It's> {v}."])

    def per(r2):
        return P(r2, ["And what goes into each one?", "How many of each go in one?", "<So|And> what is in each?"],
                 f"let g = gcd({a}, {b})\nanswer [{a} / g, {b} / g]", vlist([a // r, b // r]),
                 [f"{a // r} and {b // r}.", f"Each gets {a // r} and {b // r}<.| of the two.>"])

    return Problem(ask=pose(rng, facts, q, i), program=prog, expect=str(r), say=sp(rng, say),
                   follow=[the_lcm, per] if form in ("bouquet", "bags") else [the_lcm])


# (what repeats, with {a} and {b}; what happened just now; the unit; whether the start is a time of day)
_EVERY = [("The {x} bus leaves the station every {a} minutes and the {y} bus every {b} minutes.",
           "Both just left at {t}.", "minutes", True),
          ("A tram leaves every {a} minutes and a ferry every {b} minutes.", "Both just left at {t}.", "minutes", True),
          ("One lighthouse flashes every {a} seconds and another every {b} seconds.", "They just flashed together.",
           "seconds", False),
          ("{p} waters the plants every {a} days and cleans the fish tank every {b} days.", "Both were done today.",
           "days", False),
          ("Two runners lap a track, one every {a} seconds and the other every {b} seconds.",
           "They just crossed the start line together.", "seconds", False),
          ("One alarm beeps every {a} minutes and another every {b} minutes.", "They just beeped together.", "minutes",
           False),
          ("{p} visits the library every {a} days and the pool every {b} days.", "{p} went to both today.", "days", False),
          ("Two gears turn, one with {a} teeth and one with {b}, and a tooth on each is marked.",
           "The marks just met.", "teeth", False)]


@family("numbers", 2)
def together_again(rng):
    text, now, unit, timed = pick(rng, _EVERY)
    a, b = rng.sample(range(4, 61), 2)
    r = next(t for t in range(1, a * b + 1) if t % a == 0 and t % b == 0)
    p = pick(rng, NAMES)
    bx, by = rng.sample(_COLOURS, 2)
    h, m = rng.randint(6, 18), pick(rng, [0, 5, 10, 15, 20, 30, 40, 45])
    setup = text.format(a=a, b=b, x=bx, y=by, p=p) + " " + now.format(t=f"{h}:{m:02d}", p=p)
    prog = pick(rng, [f"answer lcm({a}, {b})", f"answer find t in 1..{a} * {b} where t mod {a} = 0 and t mod {b} = 0 lowest t"])
    expect = str(r) if prog.startswith("answer lcm") else f"t = {r}"
    if unit == "teeth":
        q = "<After how many teeth will the marks meet again|How many teeth must pass before the marks meet again>?"
        i = "<after how many teeth the marks meet again|how many teeth must pass before the marks meet again>"
    else:
        q = (f"<After how many {unit} will they next <coincide|happen together|line up>"
             f"|How many {unit} until that happens again|When, in {unit}, will that next happen>?")
        i = (f"<after how many {unit} they next <coincide|happen together|line up>"
             f"|how many {unit} it will be until that happens again>")

    def at_time(r2):
        tot = h * 60 + m + r
        hh, mm = tot // 60 % 24, tot % 60
        return P(r2, ["At what time is that?", "So what time will that be?", "<And|So> when is that on the clock?"],
                 f"answer time({h}, {m}) + lcm({a}, {b}) * 1 min", f"time({hh}, {mm})",
                 [f"At {hh}:{mm:02d}.", f"That's at {hh}:{mm:02d}.", f"<It'll be|They meet at> {hh}:{mm:02d}."])

    def third(r2):
        c = pick(r2, [k for k in range(4, 31) if k not in (a, b)])
        v = math.lcm(a, b, c)
        return P(r2, [f"And if a third one repeats every {c} {unit}?", f"What if there's a third, every {c} {unit}?",
                      f"<And|Now> add a third that repeats every {c} {unit}."] if unit != "teeth" else
                 [f"And a third gear with {c} teeth?", f"What if a third marked gear has {c} teeth?"],
                 f"answer lcm(lcm({a}, {b}), {c})", str(v),
                 [f"All three line up after {v} {unit}.", f"After {v} {unit}.", f"<That's|It's> {v}."])

    def twice(r2):
        return P(r2, ["And the time after that?", "When is the next time after that one?", "<And|So> the second time?"],
                 f"answer 2 * lcm({a}, {b})", str(2 * r),
                 [f"After {2 * r} {unit}.", f"<That's|It's> {2 * r} {unit} from now."])

    return Problem(
        ask=pose(rng, setup, q, i), program=prog, expect=expect,
        say=sp(rng, [f"They next line up after {r} {unit}.", f"In {r} {unit}.", f"<That's|It's> {r} {unit}<.| from now.>",
                     f"After {r} {unit}<.|, the lcm of {a} and {b}.>"]),
        follow=[at_time, third] if timed else [third, twice],
    )


def _isprime(n: int) -> bool:
    return n > 1 and all(n % d for d in range(2, math.isqrt(n) + 1))


@family("numbers", 2)
def is_it_prime(rng):
    n = rng.randint(2, 10000)
    if rng.random() < 0.4:
        while not _isprime(n):
            n += 1
    p = _isprime(n)
    word = "true" if p else "false"

    def facs(r2):
        fs = [d for d in range(1, n + 1) if n % d == 0]
        return P(r2, ["What are its factors?", f"And the factors of {n}?", f"<So|And> which numbers divide {n}?"],
                 f"answer factors({n})", vlist(fs),
                 [f"The factors of {n} are {and_list(fs)}.", f"{n} has these factors: {', '.join(map(str, fs))}.",
                  f"<They are|It's divisible by> {and_list(fs)}."])

    def other(r2):
        m = r2.randint(2, 2000)
        q = _isprime(m)
        return P(r2, [f"And {m}?", f"What about {m}?", f"<How about|And is> {m}<?| prime?>"], f"answer is_prime({m})",
                 "true" if q else "false",
                 [f"{m} is {'' if q else 'not '}prime.", f"{yes(q)}, {m} is {'' if q else 'not '}a prime.",
                  f"{yes(q)}<.|, it {'is' if q else 'is not'}.>"])

    def nxt(r2):
        v = next(k for k in range(n + 1, 3 * n) if _isprime(k))
        return P(r2, ["And what is the next prime after it?", f"Which prime comes right after {n}?"],
                 f"answer repeat p from {n} + 1 until is_prime(p): p + 1", str(v),
                 [f"The next prime is {v}.", f"<It's|That's> {v}."])

    facts = pick(rng, ["", "", f"<My daughter|A friend|My teacher|Someone at work> <says|claims|thinks> {n} is prime."])
    if facts:
        q, i = "<Is that right|Is that true|Is that correct>?", "<whether that is right|if that's true>"
    else:
        q = f"<Is {n} <a prime|prime|a prime number>|Is {n} prime or not|Does {n} have no divisors except 1 and itself>?"
        i = f"<whether {n} is <prime|a prime number>|if {n} is a prime>"
    return Problem(
        ask=pose(rng, facts, q, i), program=f"answer is_prime({n})", expect=word,
        say=sp(rng, [f"{yes(p)}, {n} is {'' if p else 'not '}prime.", f"{n} is {'a prime' if p else 'not a prime'} number.",
                     f"{yes(p)}<.|, it {'is' if p else 'is not'}.>", f"<It {'is' if p else 'is not'}|{n} {'is' if p else 'is not'}> prime."]),
        follow=[facs, other, nxt],
    )


@family("numbers", 2)
def factor_list(rng):
    if rng.random() < 0.5:
        n = rng.randint(6, 300)
        fs = [d for d in range(1, n + 1) if n % d == 0]

        def how_many(r2):
            return P(r2, ["How many factors is that?", "So how many are there?", "<And|So> how many divisors in all?"],
                     f"answer length(factors({n}))", str(len(fs)),
                     [f"{n} has {plural(len(fs), 'factor')}.", f"There are {len(fs)}.", f"<That's|It's> {len(fs)}."])

        def total(r2):
            return P(r2, ["And what do they add up to?", "What's the sum of the factors?", "<And|So> their sum?"],
                     f"answer sum(factors({n}))", str(sum(fs)),
                     [f"They add up to {sum(fs)}.", f"The sum is {sum(fs)}.", f"<That's|It's> {sum(fs)}."])

        q = f"<What are the factors of {n}|Which numbers divide {n} exactly|What are all the divisors of {n}>?"
        i = f"<what the factors of {n} are|which numbers divide {n} exactly|all the divisors of {n}>"
        return Problem(
            ask=pose(rng, "", q, i), program=f"answer factors({n})", expect=vlist(fs),
            say=sp(rng, [f"The factors of {n} are {and_list(fs)}.", f"{n} is divisible by {', '.join(map(str, fs))}.",
                         f"<They are|Its divisors are> {and_list(fs)}.", f"<Here they are|In order>: {', '.join(map(str, fs))}.",
                         f"{n} has these factors: {', '.join(map(str, fs))}.", f"Each of {and_list(fs)} divides {n}."]),
            follow=[how_many, total],
        )
    n = rng.randint(2, 5000)
    while _isprime(n):
        n += 1
    ps, m, d = [], n, 2
    while m > 1:
        while m % d == 0:
            ps.append(d)
            m //= d
        d += 1

    def prime(r2):
        return P(r2, [f"So is {n} prime?", "Is it a prime, then?", f"<And|So> is {n} a prime number?"], f"answer is_prime({n})",
                 "false", [f"No, {n} is not prime.", f"No: it has prime factors, so {n} isn't prime.", "<No|Right>, it's not prime."])

    def distinct(r2):
        u = sorted(set(ps))
        return P(r2, ["And which different primes are those?", "Which primes appear, without repeats?"],
                 f"answer unique(prime_factors({n}))", vlist(u),
                 [f"{and_list(u)}.", f"<The different primes are|Just> {and_list(u)}."])

    q = f"<What is the prime factorisation of {n}|What primes multiply to make {n}|How does {n} break into primes>?"
    i = f"<the prime factorisation of {n}|what primes multiply to make {n}|how {n} breaks into primes>"
    return Problem(
        ask=pose(rng, "", q, i), program=f"answer prime_factors({n})", expect=vlist(ps),
        say=sp(rng, [f"{n} = {' * '.join(map(str, ps))}.", f"The prime factors of {n} are {and_list(ps)}.",
                     f"<It's|That's> {' * '.join(map(str, ps))}.", f"In primes, {n} is {' * '.join(map(str, ps))}.",
                     f"As a product of primes: {' * '.join(map(str, ps))}.", f"{n} breaks down as {' * '.join(map(str, ps))}."]),
        follow=[prime, distinct] if len(set(ps)) < len(ps) else [prime],
    )


@family("numbers", 2)
def digit_sum(rng):
    n = rng.randint(10, 10 ** rng.randint(3, 9))
    ds = [int(c) for c in str(n)]
    s = sum(ds)

    def count(r2):
        return P(r2, ["And how many digits does it have?", "How many digits is that number?", f"<And|So> how long is {n}, in digits?"],
                 f"answer length(digits({n}))", str(len(ds)),
                 [f"{n} has {len(ds)} digits.", f"It has {len(ds)}.", f"{len(ds)} digits."])

    def by(r2):
        d = pick(r2, [3, 9])
        q = n % d == 0
        return P(r2, [f"Is {n} divisible by {d}?", f"So is the number divisible by {d}?", f"<And|Does> {d} go into it?"],
                 f"answer {n} mod {d} = 0", "true" if q else "false",
                 [f"{yes(q)}, {n} is {'' if q else 'not '}divisible by {d}.", f"{yes(q)}<.|, it {'is' if q else 'is not'}.>"])

    q = f"<What is the sum of the digits of {n}|What do the digits of {n} add up to|What is the digit sum of {n}>?"
    i = f"<what the digits of {n} add up to|the sum of the digits of {n}|what the digit sum of {n} is>"
    return Problem(
        ask=pose(rng, "", q, i), program=f"answer sum(digits({n}))", expect=str(s),
        say=sp(rng, [f"The digits of {n} add up to {s}.", f"The digit sum is {s}.", f"<That's|It's> {s}.", f"{s}<.| in total.>"]),
        follow=[count, by],
    )


def _thinking(x: int, form: int, a: int, b: int):
    """(words, equation, result) for 'I'm thinking of a number' with the number x."""
    if form == 0:
        return f"multiply it by {a} and add {b}", f"{a} * x + {b}", a * x + b
    if form == 1:
        return f"multiply it by {a} and subtract {b}", f"{a} * x - {b}", a * x - b
    if form == 2:
        return f"add {b} and then multiply by {a}", f"(x + {b}) * {a}", (x + b) * a
    return f"divide it by {a} and add {b}", f"x / {a} + {b}", x // a + b


@family("numbers", 2)
def thinking_of(rng):
    form = rng.randrange(4)
    a, b = rng.randint(2, 9), rng.randint(1, 40)
    x = rng.randint(1, 60) * (a if form == 3 else 1)
    words, eq, c = _thinking(x, form, a, b)
    if c <= 0:
        b = 1
        words, eq, c = _thinking(x, form, a, b)
    sol = [v for v in range(-1000, 5000) if _thinking(v, form, a, b)[2] == c and (form != 3 or v % a == 0)]
    assert sol == [x]
    who = pick(rng, ["I", pick(rng, NAMES)])
    think = "I'm thinking of" if who == "I" else f"{who} is thinking of"
    get = "I get" if who == "I" else f"{who} gets"
    prog = pick(rng, [f"answer solve {eq} = {c} for x", f"answer find x in 1..{c} where {eq} = {c}"]) \
        if form != 3 else f"answer solve {eq} = {c} for x"
    if prog.startswith("answer find") and x > c:
        prog = f"answer solve {eq} = {c} for x"

    def other(r2):
        x2 = pick(r2, [v * (a if form == 3 else 1) for v in range(1, 80) if v * (a if form == 3 else 1) != x])
        c2 = _thinking(x2, form, a, b)[2]
        return P(r2, [f"And if the result were {c2}?", f"What if the result was {c2} instead?", f"<And|Now> with {c2} at the end?"],
                 f"answer solve {eq} = {c2} for x", f"x = {x2}",
                 [f"Then the number is {x2}.", f"Then it's {x2}.", f"<That would be|It'd be> {x2}."])

    def check(r2):
        return P(r2, ["Can you check that?", "Does that really give it?", "<Check|Verify> it for me."],
                 f"let x = {x}\nanswer {eq}", str(c),
                 [f"{x} gives {c}, as it should.", f"<Yes|Right>: it comes out at {c}."])

    facts = f"{think} a number. If {'I' if who == 'I' else 'you'} {words}, {get if who == 'I' else 'you get'} {c}."
    q = "<What is the number|Which number is it|What number <was it|is it>>?"
    i = "<what the number is|which number it is>"
    cond = f"<a number|some number> gives {c} when you {words}"
    cq = "<what is the number|which number is it>?"
    return Problem(
        ask=pose(rng, facts, q, i, cond, cq), program=prog,
        expect=f"x = {x}",
        say=sp(rng, [f"The number is {x}.", f"It's {x}.", f"<That's|It was> {x}.", f"{x}<.|, since that gives {c}.>"]),
        follow=[other, check],
    )


@family("numbers", 2)
def remainder_puzzle(rng):
    while True:
        divs = sorted(rng.sample([2, 3, 4, 5, 6, 7, 8, 9], rng.choice([2, 3])))
        L = math.lcm(*divs)
        rems = [rng.randrange(d) for d in divs]
        sols = [x for x in range(1, L + 1) if all(x % d == r for d, r in zip(divs, rems))]
        if sols and sols[0] >= 6:
            break
    first = sols[0]
    thing = pick(rng, ["eggs", "marbles", "coins", "apples", "chairs", "stamps", "beads", "sweets"])
    who = pick(rng, NAMES)

    def clue(d, r):
        return (f"in {d}s, {r} {'is' if r == 1 else 'are'} left over" if r else f"in {d}s, none are left over")
    clues = "; ".join(clue(d, r) for d, r in zip(divs, rems))
    cond = " and ".join(f"x mod {d} = {r}" for d, r in zip(divs, rems))
    if rng.random() < 0.5:
        top = first + rng.randrange(L)  # below the second solution, so the answer is unique
        facts = f"{who} has <no more than|at most> {top} {thing}. <Counted|When {who} counts them> {clues}."
        q = f"<How many {thing} are there|How many does {who} have|How many {thing} does {who} have>?"
        i = f"<how many {thing} there are|how many {who} has>"
        return Problem(
            ask=pose(rng, facts, q, i), program=f"answer find x in 1..{top} where {cond}", expect=f"x = {first}",
            say=sp(rng, [f"There are {first} {thing}.", f"{who} has {first} {thing}.", f"<That's|It's> {first}.",
                         f"{first}<.| {thing}.>"]),
            keep=["left over"],
        )
    top = pick(rng, [t for t in (100, 200, 500, 1000) if t >= 2 * first] or [1000])

    def change(r2):
        i = r2.randrange(len(divs))
        r_new = pick(r2, [r for r in range(divs[i]) if r != rems[i]])
        rems2 = rems[:i] + [r_new] + rems[i + 1:]
        s2 = [x for x in range(1, top + 1) if all(x % d == r for d, r in zip(divs, rems2))]
        cond2 = " and ".join(f"x mod {d} = {r}" for d, r in zip(divs, rems2))
        asks = [f"And if the remainder when dividing by {divs[i]} were {r_new}?",
                f"What if dividing by {divs[i]} left {r_new} instead?", f"<And|Now> with {r_new} left over from {divs[i]}?"]
        if not s2:
            return P(r2, asks, f"answer count x in 1..{top} where {cond2}", "0",
                     [f"Then no number up to {top} works.", "<Then there's none.|None works then.>"])
        return P(r2, asks, f"answer find x in 1..{top} where {cond2} lowest x", f"x = {s2[0]}",
                 [f"Then the smallest is {s2[0]}.", f"It would be {s2[0]}.", f"<That gives|Then it's> {s2[0]}."])

    def howmany(r2):
        k = len([x for x in range(1, top + 1) if all(x % d == r for d, r in zip(divs, rems))])
        return P(r2, [f"And how many numbers up to {top} work?", f"How many such numbers are there from 1 to {top}?"],
                 f"answer count x in 1..{top} where {cond}", str(k), [f"{k} of them.", f"<There are|That's> {k}."])

    phr = and_list(f"{r} when divided by {d}" for d, r in zip(divs, rems))
    q = (f"<What is the smallest number from 1 to {top} that leaves a remainder of {phr}"
         f"|Which is the smallest whole number between 1 and {top} that leaves {phr}>?")
    i = (f"<the smallest number from 1 to {top} that leaves a remainder of {phr}"
         f"|which is the smallest whole number between 1 and {top} that leaves {phr}>")
    return Problem(
        ask=pose(rng, "", q, i), program=f"answer find x in 1..{top} where {cond} lowest x", expect=f"x = {first}",
        say=sp(rng, [f"The smallest such number is {first}.", f"It's {first}.", f"<That's|The answer is> {first}.",
                     f"{first}<.| is the smallest.>"]),
        follow=[change, howmany], keep=["smallest"],
    )


@family("numbers", 2)
def consecutive_sum(rng):
    k = rng.randint(2, 5)
    step = pick(rng, [1, 1, 2])
    n = rng.randint(1, 200)
    kind = ""
    if step == 2:
        kind = pick(rng, ["even", "odd"])
        if (n % 2 == 0) != (kind == "even"):
            n += 1
    xs = [n + step * i for i in range(k)]
    S = sum(xs)
    eq = " + ".join(["n"] + [f"(n + {step * i})" for i in range(1, k)])
    what = "consecutive whole numbers" if step == 1 else f"consecutive {kind} numbers"
    sol = [m for m in range(-500, S + 1) if sum(m + step * i for i in range(k)) == S]
    assert sol == [n]

    def prog(total):
        return (f"let start = solution(solve {eq} = {total} for n)\n"
                f"answer [start + {'i - 1' if step == 1 else f'{step} * (i - 1)'} for i in 1..{k}]")

    def other(r2):
        m2 = pick(r2, [v for v in range(1, 200) if v != n and (step == 1 or v % 2 == n % 2)])
        xs2 = [m2 + step * i for i in range(k)]
        T = sum(xs2)
        return P(r2, [f"And if they added up to {T}?", f"What if the total were {T}?", f"<And|Now> with a sum of {T}?"],
                 prog(T), vlist(xs2),
                 [f"Then they are {and_list(xs2)}.", f"Then the numbers start at {m2}: {and_list(xs2)}.",
                  f"<That gives|It's> {and_list(xs2)}."])

    def big(r2):
        return P(r2, ["Can you check that they add up?", "Do those really sum to that?", "<Check|Make sure> that they add up."],
                 f"answer {' + '.join(map(str, xs))}", str(S),
                 [f"<Yes|Right>, they add up to {S}.", f"{' + '.join(map(str, xs))} = {S}."])

    facts = f"<{k} {what} add up to {S}.|The sum of {k} {what} is {S}.|I added up {k} {what} and got {S}.>"
    q = "<What are they|Which numbers are they|What are the numbers|Which ones are they>?"
    i = "<what they are|which numbers they are>"
    cond = f"{k} {what} add up to {S}"
    cq = "<what are they|which numbers are they>?"
    return Problem(
        ask=pose(rng, facts, q, i, cond, cq), program=prog(S), expect=vlist(xs),
        say=sp(rng, [f"They are {and_list(xs)}.", f"The numbers are {and_list(xs)}.", f"<It's|That's> {and_list(xs)}.",
                     f"{and_list(xs)}<.|, starting at {n}.>", f"<The first is {n}|They start at {n}>, so {and_list(xs)}.",
                     f"<Solving gives|The solve gives|I get> {and_list(xs)}.", f"{and_list(xs)} <add|sum> up to {S}."]),
        follow=[other, big], keep=["consecutive"],
    )


@family("numbers", 2)
def arithmetic_sequence(rng):
    a = rng.randint(-20, 60)
    d = pick(rng, [x for x in range(-9, 13) if x != 0])
    terms = [a + d * i for i in range(4)]
    n = rng.randint(8, 100)
    seq = list(itertools.islice(itertools.count(a, d), n))
    shown = ", ".join(map(str, terms))
    lets = f"let first = {terms[0]}\nlet step = {terms[1]} - {terms[0] if terms[0] >= 0 else f'({terms[0]})'}"

    def total(r2):
        return P(r2, [f"And the sum of the first {n} terms?", f"What do the first {n} terms add up to?",
                      f"<And|So> if you add up the first {n}?"],
                 f"{lets}\nanswer sum([first + (k - 1) * step for k in 1..{n}])", str(sum(seq)),
                 [f"The first {n} terms add up to {sum(seq)}.", f"Their sum is {sum(seq)}.", f"<That's|It's> {sum(seq)}."])

    def which(r2):
        k = r2.randint(5, 150)
        v = a + d * (k - 1)
        return P(r2, [f"Which term is {v}?", f"Where in the sequence is {v}?", f"<And|So> at what position is {v}?"],
                 f"{lets}\nanswer solve first + (k - 1) * step = {v} for k", f"k = {k}",
                 [f"{v} is the {ordinal(k)} term.", f"It's term number {k}.", f"<At|In> position {k}."])

    facts = f"<The sequence goes|A sequence starts|A pattern goes> {shown}, and so on<| with the same step>."
    q = f"<What is the {ordinal(n)} term|What is term number {n}|What number is in position {n}>?"
    i = f"<what the {ordinal(n)} term is|what term number {n} is|which number is in position {n}>"
    return Problem(
        ask=pose(rng, facts, q, i), program=f"{lets}\nanswer first + ({n} - 1) * step", expect=str(seq[-1]),
        say=sp(rng, [f"The {ordinal(n)} term is {seq[-1]}.", f"It's {seq[-1]}.", f"Term {n} is {seq[-1]}.",
                     f"<That's|You get> {seq[-1]}."]),
        follow=[total, which],
    )


@family("numbers", 2)
def geometric_sequence(rng):
    if rng.random() < 0.7:
        r = F(rng.randint(2, 5))
        a = rng.randint(1, 9)
    else:
        r = F(1, pick(rng, [2, 3]))
        a = int(r.denominator) ** rng.randint(4, 7) * rng.randint(1, 3)
    terms = [a * r ** i for i in range(4)]
    shown = ", ".join(vnum(t) for t in terms)
    n = rng.randint(5, 12)
    term = a
    for _ in range(n - 1):
        term = term * r
    lets = f"let first = {vnum(terms[0])}\nlet ratio = {vnum(terms[1])} / {vnum(terms[0])}"

    def total(r2):
        s = sum(a * r ** i for i in range(n))
        return P(r2, [f"And the sum of the first {n} terms?", f"What do the first {n} add up to?", f"<And|So> their total, {n} terms?"],
                 f"{lets}\nanswer sum([first * ratio^(k - 1) for k in 1..{n}])", vnum(s),
                 [f"They add up to {vnum(s)}.", f"The sum is {vnum(s)}.", f"<That's|It's> {vnum(s)}."])

    def nxt(r2):
        return P(r2, ["And what comes right after the 4 shown?", "What's the next term after those 4?",
                      "<And|So> the 5th term?"],
                 f"{lets}\nanswer first * ratio^4", vnum(a * r ** 4),
                 [f"The next term is {vnum(a * r ** 4)}.", f"Next comes {vnum(a * r ** 4)}.", f"<It's|That's> {vnum(a * r ** 4)}."])

    facts = (f"<The sequence|A sequence|The pattern> {shown}, and so on, <multiplies by the same number each time"
             f"|has the same ratio between neighbours|is geometric>.")
    q = f"<What is the {ordinal(n)} term|What is term {n}|Which number is in position {n}>?"
    i = f"<what the {ordinal(n)} term is|what term {n} is|which number is in position {n}>"
    return Problem(
        ask=pose(rng, facts, q, i), program=f"{lets}\nanswer first * ratio^({n} - 1)", expect=vnum(term),
        say=sp(rng, [f"The {ordinal(n)} term is {vnum(term)}.", f"It's {vnum(term)}.", f"Term {n} is {vnum(term)}.",
                     f"<That's|You get> {vnum(term)}."]),
        follow=[total, nxt] if n != 5 else [total],
    )


@family("numbers", 2)
def sum_range(rng):
    mode = pick(rng, ["one", "range", "even", "odd"])
    a = 1 if mode == "one" else rng.randint(1, 300)
    b = a + rng.randint(5, 1000)
    if mode in ("one", "range"):
        xs = range(a, b + 1)
        prog = f"answer sum({a}..{b})"
        what = f"<all the whole numbers|the whole numbers|every whole number> from {a} to {b}"
        cnt = f"length({a}..{b})"
    else:
        rem = 0 if mode == "even" else 1
        xs = [x for x in range(a, b + 1) if x % 2 == rem]
        prog = f"answer sum([n for n in {a}..{b} where n mod 2 = {rem}])"
        what = f"<the|all the> {mode} numbers from {a} to {b}"
        cnt = f"length([n for n in {a}..{b} where n mod 2 = {rem}])"
    s = (xs[0] + xs[-1]) * len(xs) // 2
    assert s == sum(xs)

    def avg(r2):
        m = F(s, len(xs))
        return P(r2, ["And their average?", "What is the mean of those numbers?", "<And|So> what's the average?"],
                 f"answer {prog[len('answer '):]} / {cnt}", vnum(m),
                 [f"The average is {vnum(m)}.", f"Their mean is {vnum(m)}.", f"<It's|That's> {vnum(m)}."])

    def how_many(r2):
        return P(r2, ["How many numbers is that?", "And how many numbers are there?"], f"answer {cnt}", str(len(xs)),
                 [f"{len(xs)} numbers.", f"<There are|That's> {len(xs)}."])

    q = f"<What is the sum of {what}|What do {what} add up to|What is the total of {what}>?"
    i = f"<what the sum of {what} is|what {what} add up to|the total of {what}>"
    return Problem(ask=pose(rng, "", q, i), program=prog, expect=str(s),
                   say=sp(rng, [f"The sum is {s}.", f"They add up to {s}.", f"<That's|It's> {s}.", f"{s}<.| in total.>"]),
                   follow=[avg, how_many])


@family("numbers", 1)
def largest_product(rng):
    S = rng.randint(6, 300)
    best = max(x * (S - x) for x in range(1, S))
    sols = [(x, S - x) for x in range(1, S) if x * (S - x) == best]
    exp = "; ".join(f"x = {x}, y = {y}" for x, y in sols)
    lo, hi = min(sols[0]), max(sols[0])
    pair = f"{lo} and {hi}"

    def prod(r2):
        return P(r2, ["And what is that product?", "How big is the product then?", "<So|And> the product is?"],
                 f"answer max([x * ({S} - x) for x in 1..{S}])", str(best),
                 [f"The largest product is {best}.", f"It's {best}.", f"<That's|You get> {best}."])

    facts = (f"<Two positive whole numbers add up to {S}.|The sum of two positive whole numbers is {S}."
             f"|I split {S} into two positive whole numbers.>")
    q = "<Which two give the largest product|Which pair has the biggest product|What are they if their product is as big as possible>?"
    i = "<which two give the largest product|which pair has the biggest product>"
    cond = f"two positive whole numbers add up to {S}"
    cq = "<which two give the largest product|which pair has the biggest product>?"
    return Problem(
        ask=pose(rng, facts, q, i, cond, cq),
        program=f"answer find x, y in 1..{S} where x + y = {S} highest x * y", expect=exp,
        say=sp(rng, [f"The numbers are {pair}.", f"{pair} give the largest product.", f"<It's|That's> {pair}.",
                     f"Split it into {pair}.", f"The best pair is {pair}.", f"Take {pair}; no other pair does better."]
               if lo != hi else
               [f"Both numbers are {lo}.", f"{lo} and {lo}: split it evenly.", f"<It's|That's> {lo} and {lo}.",
                f"Split it into {lo} and {lo}.", f"The best pair is {lo} and {lo}.", f"Take {lo} twice; no other pair does better."]),
        follow=[prod], keep=["product"],
    )


@family("numbers", 1)
def squares_in_range(rng):
    a = rng.randint(1, 500)
    b = a + rng.randint(20, 3000)
    sq = [n * n for n in range(1, math.isqrt(b) + 1) if n * n >= a]
    cond = f"n * n >= {a} and n * n <= {b}"

    def which(r2):
        return P(r2, ["Which ones are they?", "Can you list them?", "<And|So> what are they?"],
                 f"answer [n * n for n in 1..{b} where {cond}]", vlist(sq),
                 [f"They are {and_list(sq)}." if sq else "There are none.", f"{and_list(sq)}." if sq else "None."])

    def cubes(r2):
        cb = [n ** 3 for n in range(1, 200) if a <= n ** 3 <= b]
        return P(r2, ["And how many perfect cubes?", "What about cubes in that range?", "<And|How many> cubes?"],
                 f"answer count n in 1..{b} where n * n * n >= {a} and n * n * n <= {b}",
                 str(len(cb)), [f"There are {len(cb)} perfect cubes.", f"{len(cb)}.", f"<That's|I count> {len(cb)}."])

    q = (f"<How many perfect squares are there from {a} to {b}|How many square numbers lie between {a} and {b}, inclusive"
         f"|How many of the numbers from {a} to {b} are perfect squares>?")
    i = (f"<how many perfect squares there are from {a} to {b}|how many square numbers lie between {a} and {b}, inclusive"
         f"|how many of the numbers from {a} to {b} are perfect squares>")
    return Problem(
        ask=pose(rng, pick(rng, ["", "", "<Count both ends.|Both ends count.|Include both ends.>"]), q, i,
                 f"you go through the numbers from {a} to {b}", "how many of them are perfect squares?"), program=f"answer count n in 1..{b} where {cond}", expect=str(len(sq)),
        say=sp(rng, [f"There are {len(sq)} perfect squares from {a} to {b}.", f"{len(sq)} of them.",
                     f"<That's|I count> {len(sq)}.", f"{len(sq)}<.| squares.>"]),
        follow=[which, cubes] if len(sq) <= 15 else [cubes], keep=["square"],
    )


@family("numbers", 1)
def reversed_number(rng):
    n = rng.randint(12, 99999)
    while n % 10 == 0 or str(n) == str(n)[::-1]:
        n = rng.randint(12, 99999)
    rv = int(str(n)[::-1])
    mode = pick(rng, ["plus", "minus", "rev"])
    if mode == "plus":
        v = n + rv
        prog = f"let back = number(reverse(text({n})))\nanswer (reversed: back, total: {n} + back)"
        expect = f"(reversed: {rv}, total: {v})"
        q = f"<What do I get if I add {n} to its reverse|What is {n} plus the number with its digits reversed>?"
        i = f"<what I get if I add {n} to its reverse|what {n} plus its reverse is>"
        say = [f"{n} + {rv} = {v}.", f"You get {v}<.|: {n} plus {rv}.>", f"<That's|It's> {v}."]
    elif mode == "minus":
        v = abs(n - rv)
        prog = f"answer abs({n} - number(reverse(text({n}))))"
        q = (f"<What is the difference between {n} and the number you get by reversing its digits"
             f"|How far apart are {n} and its digits reversed>?")
        i = f"<the difference between {n} and its digits reversed|how far apart {n} and its reverse are>"
        say = [f"The difference is {v}.", f"They are {v} apart.", f"<That's|It's> {v}."]
        expect = str(v)
    else:
        v = rv
        prog = f"answer number(reverse(text({n})))"
        q = f"<What is {n} with its digits reversed|What number do you get by reversing {n}>?"
        i = f"<what {n} is with its digits reversed|what number you get by reversing {n}>"
        say = [f"Reversed, it's {v}.", f"{n} backwards is {v}.", f"<That's|It's> {v}."]
        expect = str(v)

    def pal(r2):
        s = str(v)
        q2 = s == s[::-1]
        return P(r2, ["Is the result a palindrome?", "Does that read the same backwards?", "<And|So> is it a palindrome?"],
                 f"let s = text({v})\nanswer s = reverse(s)", "true" if q2 else "false",
                 [f"{yes(q2)}, {v} {'reads' if q2 else 'does not read'} the same backwards.", f"{yes(q2)}<.|, it {'is' if q2 else 'is not'}.>"])

    return Problem(ask=pose(rng, "", q, i), program=prog, expect=expect, say=sp(rng, say), follow=[pal],
                   keep=["revers"])


@family("numbers", 2)
def divisible(rng):
    d = rng.randint(2, 13)
    n = rng.randint(10, 99999)
    if rng.random() < 0.5:
        n -= n % d
        n = max(n, d)
    q = n % d == 0
    word = "true" if q else "false"
    if d == 2:
        qq = f"<Is {n} even|Is {n} an even number|Is {n} even or odd>?"
        i = f"<whether {n} is even|if {n} is an even number>"
        say = [f"{yes(q)}, {n} is {'even' if q else 'odd'}.", f"{n} is {'even' if q else 'odd'}.",
               f"{yes(q)}<.|, it's {'even' if q else 'odd'}.>"]
    else:
        qq = f"<Is {n} divisible by {d}|Does {d} go into {n} exactly|Can {n} be divided by {d} with nothing left>?"
        i = f"<whether {n} is divisible by {d}|if {d} goes into {n} exactly>"
        say = [f"{yes(q)}, {n} is {'' if q else 'not '}divisible by {d}.",
               f"{yes(q)}: {d} {'goes' if q else 'does not go'} into {n} exactly.",
               f"{yes(q)}<.|, it {'is' if q else 'is not'} divisible by {d}.>"]

    def rem(r2):
        return P(r2, ["What's the remainder?", f"And what is left over when {n} is divided by {d}?", "<And|So> the remainder is?"],
                 f"answer {n} mod {d}", str(n % d),
                 [f"The remainder is {n % d}.", f"{n % d} is left over.", f"<It's|That's> {n % d}."])

    def other(r2):
        d2 = pick(r2, [k for k in range(3, 16) if k != d])
        q2 = n % d2 == 0
        return P(r2, [f"And by {d2}?", f"What about {d2}?", f"<And|Is it> divisible by {d2}?"], f"answer {n} mod {d2} = 0",
                 "true" if q2 else "false",
                 [f"{yes(q2)}, {n} is {'' if q2 else 'not '}divisible by {d2}.",
                  f"{yes(q2)}<.|, it {'is' if q2 else 'is not'} divisible by {d2}.>"])

    return Problem(ask=pose(rng, "", qq, i), program=f"answer {n} mod {d} = 0", expect=word, say=sp(rng, say),
                   follow=[rem, other])


@family("numbers", 2)
def grow_by_steps(rng):
    mode = pick(rng, ["fib", "tri", "double"])
    if mode == "fib":
        n = rng.randint(5, 60)
        f = [1, 1]
        while len(f) < n:
            f.append(f[-1] + f[-2])
        v = f[n - 1]

        def other(r2):
            m = pick(r2, [k for k in range(3, 70) if k != n])
            g = [1, 1]
            while len(g) < m:
                g.append(g[-1] + g[-2])
            return P(r2, [f"And the {ordinal(m)}?", f"What about the {ordinal(m)} one?", f"<And|How about> number {m}?"],
                     f"answer (repeat p from (a: 0, b: 1) for i in 1..{m}: (a: p.b, b: p.a + p.b)).a",
                     str(g[m - 1]), [f"The {ordinal(m)} Fibonacci number is {g[m - 1]}.", f"<It's|That's> {g[m - 1]}."])

        facts = "<The Fibonacci numbers start with 1 and 1, and each one after is the sum of the two before.|In the Fibonacci numbers the first two are both 1 and each next one adds the two before it.>"
        q = f"<What is the {ordinal(n)} one|Which is the {ordinal(n)} Fibonacci number|What is Fibonacci number {n}>?"
        i = f"<what the {ordinal(n)} one is|which is the {ordinal(n)} Fibonacci number>"
        return Problem(
            ask=pose(rng, facts, q, i),
            program=f"answer (repeat p from (a: 0, b: 1) for i in 1..{n}: (a: p.b, b: p.a + p.b)).a",
            expect=str(v), say=sp(rng, [f"The {ordinal(n)} Fibonacci number is {v}.", f"It's {v}.", f"<That's|You get> {v}."]),
            follow=[other], keep=["Fibonacci"])
    if mode == "tri":
        n = rng.randint(4, 300)
        v = n * (n + 1) // 2
        rows = pick(rng, ["cans", "oranges", "logs", "bricks", "cups"])

        def other(r2):
            m = pick(r2, [k for k in range(4, 400) if k != n])
            return P(r2, [f"And with {m} rows?", f"What about {m} rows?", f"<How about|And for> {m} rows?"],
                     f"answer repeat t from 0 for row in 1..{m}: t + row", str(m * (m + 1) // 2),
                     [f"With {m} rows it takes {m * (m + 1) // 2} {rows}.", f"<That's|It's> {m * (m + 1) // 2}."])

        facts = (f"<A stack of {rows} has|{rows.capitalize()} are stacked in> {n} rows, with 1 in the top row and one "
                 f"more in each row below.")
        q = f"<How many {rows} are there in all|How many {rows} does that take|How many are there altogether>?"
        i = f"<how many {rows} there are in all|how many {rows} that takes>"
        return Problem(
            ask=pose(rng, facts, q, i), program=pick(rng, [f"answer repeat t from 0 for row in 1..{n}: t + row",
                                                           f"answer sum(1..{n})"]), expect=str(v),
            say=sp(rng, [f"There are {v} {rows} in the stack.", f"{v} {rows} altogether.", f"<That's|It takes> {v}."]),
            follow=[other])
    a = rng.randint(1, 50)
    n = rng.randint(2, 30)
    what, per = pick(rng, [("lily pads on a pond", "day"), ("bacteria in a dish", "hour"), ("followers of an account", "week"),
                           ("people who have heard a rumour", "hour"), ("copies of a chain letter", "day")])
    v = a * 2 ** n

    def other(r2):
        m = pick(r2, [k for k in range(2, 40) if k != n])
        return P(r2, [f"And after {m} {per}s?", f"What about after {m} {per}s?", f"<And|How many> after {m} {per}s?"],
                 f"answer repeat s from {a} for {per} in 1..{m}: 2 * s", str(a * 2 ** m),
                 [f"After {m} {per}s there would be {a * 2 ** m}.", f"<That's|It's> {a * 2 ** m}."])

    facts = f"<The number of {what} doubles every {per}. It starts at {a}.|There are {a} {what}, and the number doubles each {per}.>"
    q = f"<How many are there after {n} {per}s|How many will there be after {n} {per}s>?"
    i = f"<how many there are after {n} {per}s|how many there will be after {n} {per}s>"
    return Problem(
        ask=pose(rng, facts, q, i), program=pick(rng, [f"answer repeat s from {a} for {per} in 1..{n}: 2 * s", f"answer {a} * 2^{n}"]),
        expect=str(v), say=sp(rng, [f"After {n} {per}s there are {v}.", f"It grows to {v}.", f"<That's|You get> {v}."]),
        follow=[other], keep=["double"])


# ------------------------------------------------------------------------------------------------- numbers: new

_PART_OF = [("{a} of the {b} pupils in a class walk to school.", "of the pupils walk"),
            ("{name} scored {a} out of {b} on a test.", "of the marks {name} got"),
            ("{a} of the {b} seats on a bus are taken.", "of the seats are taken"),
            ("A recipe uses {a} g of sugar for every {b} g of flour.", "sugar is to flour"),
            ("{a} of the {b} trees in a park are oaks.", "of the trees are oaks"),
            ("{name} has read {a} of the {b} pages of a book.", "of the book {name} has read")]


@family("numbers", 2)
def simplify_fraction(rng):
    g = rng.randint(2, 25)
    while True:
        x, y = rng.randint(1, 15), rng.randint(2, 20)
        if x != y and math.gcd(x, y) == 1:
            break
    a, b = g * x, g * y
    assert F(a, b) == F(x, y) and math.gcd(a // g, b // g) == 1
    name = pick(rng, NAMES)
    list_style = rng.random() < 0.3 or "/" not in vnum(F(x, y))
    prog = f"let g = gcd({a}, {b})\nanswer [{a} / g, {b} / g]" if list_style else f"answer {a} / {b}"
    expect = vlist([x, y]) if list_style else vnum(F(x, y))
    if rng.random() < 0.5 or x > y:
        facts = ""
        q = f"<What is {a}/{b} in lowest terms|How does {a}/{b} simplify|What is the simplest form of {a}/{b}>?"
        i = f"<what {a}/{b} is in lowest terms|how {a}/{b} simplifies|the simplest form of {a}/{b}>"
    else:
        setup, what = pick(rng, _PART_OF)
        facts = setup.format(a=a, b=b, name=name)
        what = what.format(name=name)
        q = (f"<What fraction is that, in lowest terms|As a fraction in lowest terms, how much is that"
             f"|What is that as a simplified fraction>?")
        i = "<what fraction that is, in lowest terms|what that is as a simplified fraction>"
    top, bot = (f"{x}", f"{y}")

    def as_pct(r2):
        p = dec(F(a, b) * 100, 1)
        return P(r2, ["And as a percentage?", "What is that in percent?", "<And|So> what percentage is it?"],
                 f"answer round({a} / {b} * 100, 1)", vnum(p),
                 [f"<About|That's> {vnum(p)}%.", f"{vnum(p)}%<.|, rounded to 1 place.>"])

    def the_gcd(r2):
        return P(r2, ["What did you divide by?", "Which number cancels from top and bottom?", "<And|So> what is the gcd?"],
                 f"answer gcd({a}, {b})", str(g), [f"Both divide by {g}.", f"<The gcd is|I divided by> {g}."])

    return Problem(ask=pose(rng, facts, q, i), program=prog, expect=expect,
                   say=sp(rng, [f"{a}/{b} <simplifies to|is> {top}/{bot}.", f"<It's|That's> {top}/{bot}<.| in lowest terms.>",
                                f"{top}/{bot}<.|, once top and bottom are divided by their gcd.>",
                                f"In lowest terms, {top}/{bot}."]),
                   follow=[as_pct, the_gcd])


@family("numbers", 1)
def digital_root(rng):
    n = rng.randint(100, 10 ** rng.randint(3, 9))
    m, rounds = n, 0
    while m >= 10:
        m, rounds = sum(int(c) for c in str(m)), rounds + 1
    assert m == 1 + (n - 1) % 9
    prog = pick(rng, [f"answer repeat n from {n} until length(digits(n)) = 1: sum(digits(n))",
                      f"answer repeat n from {n} until n < 10: sum(digits(n))"])
    rule = ("<add up its digits, then add up the digits of that, and keep going until only 1 digit is left"
            "|keep adding up the digits until a single digit under 10 is left>")
    rule1 = "add up the digits, then the digits of that, and keep going until only 1 digit is left"
    if "under 10" in prog or "n < 10" in prog:
        rule = "<keep adding up the digits until the number is below 10|add up its digits again and again until you get a number below 10>"
        rule1 = "keep adding up the digits until the number is below 10"
    facts = f"<Start|Begin> with {n} and {rule}."
    q = "<What number do you end with|Where does it stop|What is the final digit>?"
    i = "<what number you end with|where it stops|what the final digit is>"
    cond = f"you take {n} and {rule1}"
    cq = "<what do you end with|where does it stop>?"

    def other(r2):
        m2 = r2.randint(100, 10 ** 6)
        v = 1 + (m2 - 1) % 9
        return P(r2, [f"And starting from {m2}?", f"What about {m2}?", f"<How about|And for> {m2}?"],
                 prog.replace(str(n), str(m2)), str(v), [f"{m2} ends at {v}.", f"<That gives|Then it's> {v}."])

    def first(r2):
        s = sum(int(c) for c in str(n))
        return P(r2, ["And after just the first round?", "What do the digits add up to the first time?"],
                 f"answer sum(digits({n}))", str(s), [f"The first round gives {s}.", f"<That's|It's> {s}."])

    return Problem(ask=pose(rng, facts, q, i, cond, cq), program=prog, expect=str(m),
                   say=sp(rng, [f"You end with {m}.", f"<It's|That's> {m}.", f"{n} comes down to {m}.", f"{m}<.| in the end.>"]),
                   follow=[other, first])


def _collatz(n: int) -> int:
    k = 0
    while n != 1:
        n = n // 2 if n % 2 == 0 else 3 * n + 1
        k += 1
    return k


@family("numbers", 1)
def collatz_steps(rng):
    n = rng.randint(3, 100)
    v = _collatz(n)
    prog = (f"answer (repeat s from (n: {n}, steps: 0) until s.n = 1: "
            f"(n: if s.n mod 2 = 0 then s.n / 2 else 3 * s.n + 1, steps: s.steps + 1)).steps")
    rule = ("<if it is even, halve it; if it is odd, multiply it by 3 and add 1"
            "|halve it when it's even, and when it's odd multiply by 3 and add 1>")
    facts = f"<Start|Begin> with {n}. At each step, {rule}."
    q = "<How many steps does it take to reach 1|After how many steps do you get to 1|How many steps until it hits 1>?"
    i = "<how many steps it takes to reach 1|after how many steps you get to 1>"

    def other(r2):
        m = pick(r2, [k for k in range(3, 100) if k != n])
        w = _collatz(m)
        return P(r2, [f"And starting from {m}?", f"What about {m}?", f"<How about|And for> {m}?"],
                 prog.replace(f"n: {n},", f"n: {m},"), str(w),
                 [f"From {m} it takes {w} steps.", f"<That's|It's> {w} steps.", f"{w}<.| steps.>"])

    def nxt(r2):
        w = n // 2 if n % 2 == 0 else 3 * n + 1
        return P(r2, ["What is the number after the first step?", f"And what does {n} turn into first?"],
                 f"answer if {n} mod 2 = 0 then {n} / 2 else 3 * {n} + 1", str(w),
                 [f"{n} becomes {w}.", f"<It's|That's> {w}."])

    return Problem(ask=pose(rng, facts, q, i), program=prog, expect=str(v),
                   say=sp(rng, [f"It takes {v} steps.", f"<That's|You need> {v} steps.", f"From {n}, {v} steps.",
                                f"{v}<.| steps to reach 1.>"]),
                   follow=[other, nxt])


@family("numbers", 2)
def next_prime(rng):
    n = rng.randint(10, 5000)
    v = next(k for k in range(n + 1, 2 * n + 2) if _isprime(k))
    prog = f"answer repeat p from {n} + 1 until is_prime(p): p + 1"
    q = f"<What is the first prime after {n}|Which prime comes next after {n}|What is the smallest prime bigger than {n}>?"
    i = f"<the first prime after {n}|which prime comes next after {n}|the smallest prime bigger than {n}>"

    def before(r2):
        w = next(k for k in range(n - 1, 1, -1) if _isprime(k))
        return P(r2, [f"And the last prime before {n}?", f"What is the biggest prime below {n}?",
                      "<And|What about> the one just below it?"],
                 f"answer repeat p from {n} - 1 until is_prime(p): p - 1", str(w),
                 [f"The prime before {n} is {w}.", f"<It's|That's> {w}."])

    def gap(r2):
        return P(r2, ["How far is that from it?", f"So how much bigger than {n} is it?"],
                 f"answer {v} - {n}", str(v - n), [f"{v} is {v - n} more than {n}.", f"<It's|That's> {v - n} more."])

    return Problem(ask=pose(rng, "", q, i), program=prog, expect=str(v),
                   say=sp(rng, [f"The next prime after {n} is {v}.", f"<It's|That's> {v}.", f"{v}<.| is the next one.>",
                                f"After {n} comes {v}."]),
                   follow=[before, gap] if n > 3 else [gap])


@family("numbers", 2)
def primes_in_range(rng):
    a = rng.randint(1, 400)
    b = a + rng.randint(10, 200)
    ps = [n for n in range(a, b + 1) if _isprime(n)]
    if len(ps) <= 10 and rng.random() < 0.5:
        prog = f"answer [n for n in {a}..{b} where is_prime(n)]"
        expect = vlist(ps)
        q = f"<Which primes are there from {a} to {b}|What are the prime numbers between {a} and {b}>?"
        i = f"<which primes there are from {a} to {b}|the prime numbers between {a} and {b}>"
        say = [f"<They are|The primes are> {and_list(ps)}." if ps else "There are none.", f"{and_list(ps)}." if ps else "None at all."]
    else:
        prog = pick(rng, [f"answer count n in {a}..{b} where is_prime(n)", f"answer length([n for n in {a}..{b} where is_prime(n)])"])
        expect = str(len(ps))
        q = f"<How many primes are there from {a} to {b}|How many prime numbers lie between {a} and {b}>?"
        i = f"<how many primes there are from {a} to {b}|how many prime numbers lie between {a} and {b}>"
        say = [f"There are {len(ps)} primes from {a} to {b}.", f"<That's|I count> {len(ps)}.", f"{len(ps)}<.| primes.>"]
    facts = pick(rng, ["", "", f"<Count|Include> both ends."])
    if facts:
        q = q.replace("between", "from").replace(" and ", " to ")
        i = i.replace("between", "from").replace(" and ", " to ")

    def largest(r2):
        return P(r2, ["Which is the largest of them?", "And the biggest one?", "<So|And> which prime is largest?"],
                 f"answer max([n for n in {a}..{b} where is_prime(n)])", str(ps[-1]),
                 [f"The largest is {ps[-1]}.", f"<It's|That's> {ps[-1]}."])

    def total(r2):
        return P(r2, ["And what do they add up to?", "What is their sum?", "<And|So> their total?"],
                 f"answer sum([n for n in {a}..{b} where is_prime(n)])", str(sum(ps)),
                 [f"They add up to {sum(ps)}.", f"<The sum is|That's> {sum(ps)}."])

    return Problem(ask=pose(rng, facts, q, i), program=prog, expect=expect, say=sp(rng, say),
                   follow=[largest, total] if ps else [], keep=["prime"])


@family("numbers", 1)
def perfect_abundant(rng):
    mode = pick(rng, ["abundant", "perfect", "sum"])
    n = pick(rng, [6, 28, 496, rng.randint(2, 500)]) if mode == "perfect" else rng.randint(2, 1000)
    s = sum(d for d in range(1, n) if n % d == 0)
    styles = {"abundant": [f"answer sum(factors({n})) - {n} > {n}", f"answer sum([d for d in factors({n}) where d < {n}]) > {n}"],
              "perfect": [f"answer sum(factors({n})) - {n} = {n}", f"answer sum([d for d in factors({n}) where d < {n}]) = {n}"],
              "sum": [f"answer sum(factors({n})) - {n}", f"answer sum([d for d in factors({n}) where d < {n}])"]}
    prog = pick(rng, styles[mode])
    if mode == "abundant":
        val = s > n
        facts = ("<A number is called abundant when its divisors other than itself add up to more than the number."
                 "|Call a number abundant if the divisors smaller than it add up to more than it.>")
        q, i = f"<Is {n} abundant|Is {n} an abundant number>?", f"<whether {n} is abundant|if {n} is an abundant number>"
        say = [f"{yes(val)}, {n} is {'' if val else 'not '}abundant.",
               f"{yes(val)}<.|: its other divisors add up to {'more' if val else 'no more'} than {n}.>"]
    elif mode == "perfect":
        val = s == n
        facts = ("<A number is perfect when its divisors other than itself add up to exactly the number."
                 "|Call a number perfect if the divisors smaller than it add up to it exactly.>")
        q, i = f"<Is {n} perfect|Is {n} a perfect number>?", f"<whether {n} is perfect|if {n} is a perfect number>"
        say = [f"{yes(val)}, {n} is {'' if val else 'not '}perfect.",
               f"{yes(val)}<.|: the smaller divisors add up to {'exactly' if val else 'something other than'} {n}.>"]
    else:
        val = None
        facts = ""
        q = f"<What do the divisors of {n} smaller than {n} add up to|What is the sum of the divisors of {n}, leaving out {n} itself>?"
        i = f"<what the divisors of {n} smaller than {n} add up to|the sum of the divisors of {n}, leaving out {n} itself>"
        say = [f"They add up to {s}.", f"<The sum is|That's> {s}.", f"{s}<.| in all.>"]
    expect = str(s) if val is None else ("true" if val else "false")

    def the_sum(r2):
        return P(r2, ["What do they add up to, then?", "And what is that sum?", "<So|And> what's the total of those divisors?"],
                 f"answer sum(factors({n})) - {n}", str(s), [f"They add up to {s}.", f"<It's|That's> {s}."])

    def which(r2):
        ds = [d for d in range(1, n) if n % d == 0]
        return P(r2, [f"Which divisors of {n} are smaller than it?", f"Can you list the divisors of {n} below {n}?",
                      f"<And|So> which divisors of {n} are those?"],
                 f"answer [d for d in factors({n}) where d < {n}]", vlist(ds),
                 [f"{and_list(ds)}.", f"<They are|The divisors are> {and_list(ds)}."], also=[len(ds)])

    return Problem(ask=pose(rng, facts, q, i), program=prog, expect=expect, say=sp(rng, say),
                   follow=[the_sum, which] if mode != "sum" else [which])


_HYP = [c for c in range(5, 101)
        if len([(a, b) for a in range(1, c) for b in range(a + 1, c) if a * a + b * b == c * c]) == 1]


@family("numbers", 1)
def pythagorean(rng):
    c = pick(rng, _HYP)
    (a, b), = [(a, b) for a in range(1, c) for b in range(a + 1, c) if a * a + b * b == c * c]
    facts = f"<A right triangle|A right-angled triangle> has whole-number sides and a hypotenuse of {c}."
    q = "<How long are the other two sides|What are the other two sides|What are the lengths of the legs>?"
    i = "<how long the other two sides are|what the other two sides are|the lengths of the legs>"
    cond = f"a right triangle with whole-number sides has a hypotenuse of {c}"
    cq = "<what are the other two sides|how long are the legs>?"

    def area(r2):
        return P(r2, ["And what is its area?", "How big is the triangle's area?", "<So|And> the area is?"],
                 f"answer {a} * {b} / 2", vnum(F(a * b, 2)), [f"The area is {vnum(F(a * b, 2))}.", f"<It's|That's> {vnum(F(a * b, 2))}."])

    def perim(r2):
        return P(r2, ["And the perimeter?", "What is its perimeter?", "<So|And> all three sides together?"],
                 f"answer {a} + {b} + {c}", str(a + b + c), [f"The perimeter is {a + b + c}.", f"<It's|That's> {a + b + c}."])

    return Problem(ask=pose(rng, facts, q, i, cond, cq),
                   program=f"answer find a, b in 1..{c} where a * a + b * b = {c} * {c} and a < b",
                   expect=f"a = {a}, b = {b}",
                   say=sp(rng, [f"The other sides are {a} and {b}.", f"<It's|That's> {a} and {b}.",
                                f"{a} and {b}<.| long.>", f"{a}, {b} and {c}<.|: a Pythagorean triple.>",
                                f"The legs are {a} and {b}.", f"So the triangle is {a} by {b} by {c}.",
                                f"Only {a} and {b} work.", f"They are {a} and {b}.",
                                f"The sides are {a} and {b}, with {c} the longest.", f"It must be {a} by {b}; no other pair fits."]),
                   follow=[area, perim])


@family("numbers", 2)
def nearest_multiple(rng):
    k = rng.randint(3, 50)
    n = rng.randint(k + 1, 5000)
    mode = pick(rng, ["below", "above", "round"])
    if mode == "below":
        v = max(m for m in range(k, n + 1, k))
        prog = pick(rng, [f"answer {k} * ({n} div {k})", f"answer max([m for m in 1..{n} where m mod {k} = 0])"])
        q = f"<What is the largest multiple of {k} that is not more than {n}|Which is the biggest multiple of {k} up to {n}>?"
        i = f"<the largest multiple of {k} that is not more than {n}|which is the biggest multiple of {k} up to {n}>"
        say = [f"The largest is {v}.", f"<It's|That's> {v}.", f"{v}<.|, a multiple of {k}.>"]
    elif mode == "above":
        v = min(m for m in range(k, n + k + 1, k) if m >= n)
        prog = f"answer {k} * ceiling({n} / {k})"
        q = f"<What is the smallest multiple of {k} that is at least {n}|Which is the first multiple of {k} that is {n} or more>?"
        i = f"<the smallest multiple of {k} that is at least {n}|which is the first multiple of {k} that is {n} or more>"
        say = [f"The smallest is {v}.", f"<It's|That's> {v}.", f"{v}<.|, a multiple of {k}.>"]
    else:
        while (2 * n) % k == 0 and (2 * n // k) % 2 == 1:  # no halves: rounding stays plain
            n += 1
        v = min(range(0, n + k + 1, k), key=lambda m: abs(m - n))
        prog = f"answer {k} * round({n} / {k})"
        q = f"<What is {n} rounded to the nearest multiple of {k}|What do you get rounding {n} to the nearest multiple of {k}>?"
        i = f"<what {n} is rounded to the nearest multiple of {k}|what you get rounding {n} to the nearest multiple of {k}>"
        say = [f"{n} rounds to {v}.", f"<It's|That's> {v}.", f"{v}<.| is the nearest multiple.>"]
    ctx = pick(rng, ["", "", f"<Eggs are packed in boxes of {k}.|Chairs come in stacks of {k}.|Tickets are sold in books of {k}.>"])
    if ctx and mode == "round":
        ctx = ""

    def times(r2):
        return P(r2, [f"And how many times {k} is that?", f"So how many {k}s make it?"],
                 f"answer {v} / {k}", str(v // k), [f"{v // k} times.", f"<It's|That's> {v // k} lots of {k}."])

    return Problem(ask=pose(rng, ctx, q, i), program=prog, expect=str(v), say=sp(rng, say), follow=[times],
                   keep=["multiple"])


# ================================================================================================= text

WORDS = ("strawberry banana apple orange cherry lemon mango peach grape melon potato tomato carrot pepper onion garlic "
         "butter cheese bread coffee kettle teapot window garden flower forest river mountain valley island ocean "
         "planet rocket pencil paper letter bottle basket pillow blanket mirror ladder hammer bucket candle castle "
         "dragon rabbit turtle monkey giraffe elephant penguin dolphin octopus spider beetle sparrow parrot pigeon "
         "kitchen bedroom hallway library school teacher student doctor farmer baker painter dancer singer sailor "
         "village market bridge harbour station airport ticket suitcase holiday summer winter autumn spring weather "
         "thunder rainbow sunshine morning evening midnight tomorrow yesterday birthday present balloon cookie muffin "
         "pancake noodle pizza sandwich chocolate vanilla cinnamon pumpkin cabbage lettuce broccoli celery spinach "
         "zebra camel tiger lion horse sheep chicken goose duck mouse squirrel hedgehog badger beaver otter "
         "guitar piano violin trumpet drum whistle concert theatre picture camera bicycle tractor engine wheel "
         "hammock blossom meadow pebble puddle feather cottage chimney curtain cupboard drawer button needle thread "
         "mississippi committee bookkeeper assessment necessary accommodate parallel embarrass occurrence success "
         "address coffee puzzle bubble giraffe balloon jelly yellow purple silver golden marble cotton velvet").split()
WORDS = list(dict.fromkeys(WORDS))
PALINDROMES = ("level radar kayak civic rotor refer madam noon racecar stats tenet deed peep sagas solos redder "
               "repaper reviver minim wow anna otto").split()
_VOWELS = "aeiou"

_SUBJ = ["my sister", "the old man", "our teacher", "my neighbour", "the children", "a tired student", "the farmer",
         "my best friend", "a young painter", "the captain", "my grandmother", "the new teacher", "our neighbours",
         "my little brother", "the shopkeeper"]
_VERB = ["found", "painted", "carried", "bought", "cleaned", "borrowed", "fixed", "sold", "moved", "noticed",
         "photographed", "wrapped", "described", "remembered", "repaired", "polished"]
_ADJ = ["red", "heavy", "little", "shiny", "broken", "wooden", "beautiful", "enormous", "strange", "golden",
        "dusty", "colourful", "ancient", "tiny", "old", "blue", "expensive", "fragile"]
_OBJ = ["umbrella", "bicycle", "basket", "lantern", "suitcase", "boat", "piano", "kettle", "clock", "blanket",
        "violin", "chair", "mirror", "painting", "lamp", "trunk", "teapot", "wardrobe", "guitar", "statue"]
_PLACE = ["near the river", "after lunch", "in the morning", "behind the station", "at the market",
          "before the storm", "on a sunny afternoon", "in the old town", "by the harbour", "last weekend",
          "yesterday", "on the weekend", "", ""]


def sentence(rng) -> str:
    """A plain lower-case sentence without punctuation, from a small grammar."""
    s = f"{pick(rng, _SUBJ)} {pick(rng, _VERB)} the {pick(rng, _ADJ)} {pick(rng, _OBJ)} {pick(rng, _PLACE)}".strip()
    if rng.random() < 0.3:
        s += f" and {pick(rng, _VERB)} it {pick(rng, ['again', 'slowly', 'carefully', 'quickly', 'at once', 'later'])}"
    return s


_SPELL = ["", "", "", "<Spelling question.|Quick word question.|Word puzzle time.|My kid asked me this.>"]


@family("text", 3)
def letter_count(rng):
    w = pick(rng, WORDS)
    letter = pick(rng, w) if rng.random() < 0.85 else pick(rng, [c for c in "abcdefghijklmnopqrstuvwxyz" if c not in w])
    v = sum(1 for c in w if c == letter)
    prog = pick(rng, [f'answer count c in "{w}" where c = "{letter}"', f'answer occurrences("{w}", "{letter}")',
                      f'answer length([c for c in "{w}" where c = "{letter}"])'])

    def other(r2):
        l2 = pick(r2, [c for c in sorted(set(w)) if c != letter] or ["z"])
        v2 = w.count(l2)
        return P(r2, [f'And how many "{l2}"s?', f'What about the letter "{l2}"?', f'<And|How about> "{l2}"?'],
                 f'answer count c in "{w}" where c = "{l2}"', str(v2),
                 [f'"{w}" has {v2} "{l2}"{"" if v2 == 1 else "s"}.', f"There {'is' if v2 == 1 else 'are'} {v2}.", f"{v2}."])

    def total(r2):
        return P(r2, ["And how many letters does it have in total?", "How long is the word?", "<And|So> how many letters altogether?"],
                 f'answer length("{w}")', str(len(w)), [f'"{w}" has {len(w)} letters.', f"{len(w)} letters.", f"<It has|That's> {len(w)}."])

    def different(r2):
        u = len(set(w))
        return P(r2, ["And how many different letters does it use?", "How many distinct letters are in it?"],
                 f'answer length(unique([c for c in "{w}"]))', str(u),
                 [f'"{w}" uses {u} different letters.', f"<It uses|That's> {u}."])

    if v == 0:
        say = [f'There are no "{letter}"s in "{w}".', f'"{letter}" does not appear in "{w}" at all: 0 times.', "<None|Zero>: 0 times."]
    elif v == 1:
        say = [f'The letter "{letter}" appears once in "{w}".', f'There is 1 "{letter}" in "{w}".', "<Just|Only> once."]
    else:
        say = [f'The letter "{letter}" appears {v} times in "{w}".', f'There are {v} "{letter}"s in "{w}".', f"{v} times<.| in all.>"]
    q = (f'<How many times does the letter "{letter}" appear in "{w}"|How many "{letter}"s are there in the word "{w}"'
         f'|How often does "{letter}" occur in "{w}">?')
    i = (f'<how many times the letter "{letter}" appears in "{w}"|how many "{letter}"s there are in the word "{w}"'
         f'|how often "{letter}" occurs in "{w}">')
    return Problem(ask=pose(rng, pick(rng, _SPELL), q, i), program=prog, expect=str(v), say=sp(rng, say),
                   follow=[other, total, different], keep=[w])


@family("text", 2)
def vowel_count(rng):
    w = pick(rng, WORDS)
    v = sum(c in _VOWELS for c in w)

    def cons(r2):
        k = len(w) - v
        return P(r2, ["And how many consonants?", "What about the consonants?", "<And|So> the rest are consonants: how many?"],
                 f'answer count c in "{w}" where not ("aeiou" contains c)', str(k),
                 [f'"{w}" has {k} consonants.', f"{k} consonants.", f"<That's|There are> {k}."])

    def which(r2):
        vs = [c for c in w if c in _VOWELS]
        return P(r2, ["Which vowels are they?", "Can you list them in order?"],
                 f'answer [c for c in "{w}" where "aeiou" contains c]', vlist(vs),
                 [f"{', '.join(vs)}." if vs else "None.", f"<In order|They are>: {', '.join(vs)}." if vs else "There are none."])

    q = (f'<How many vowels are in the word "{w}"|How many of the letters in "{w}" are vowels'
         f'|How many vowels does "{w}" have>, counting <a, e, i, o and u|only a, e, i, o, u>?')
    i = (f'<how many vowels are in the word "{w}"|how many of the letters in "{w}" are vowels>, counting '
         f'<a, e, i, o and u|only a, e, i, o, u>')
    return Problem(
        ask=pose(rng, pick(rng, _SPELL), q, i),
        program=f'answer count c in "{w}" where "aeiou" contains c', expect=str(v),
        say=sp(rng, [f'"{w}" has {plural(v, "vowel")}.', f"There are {v} vowels.", f"<That's|I count> {v}.", f"{v}<.| vowels.>"]),
        follow=[cons, which] if v else [cons], keep=[w, "vowel"],
    )


@family("text", 2)
def word_count(rng):
    s = sentence(rng)
    ws = s.split()
    n = len(ws)
    prog = pick(rng, [f'answer length(words("{s}"))', f'answer length(split("{s}", " "))'])

    def longer(r2):
        k = r2.randint(3, 6)
        v = sum(len(x) > k for x in ws)
        return P(r2, [f"How many of those words have more than {k} letters?", f"And how many are longer than {k} letters?",
                      f"<And|So> how many words exceed {k} letters?"],
                 f'answer count w in words("{s}") where length(w) > {k}', str(v),
                 [f"{v} of them have more than {k} letters.", f"{v}.", f"<That's|I count> {v}."])

    def chars(r2):
        v = len(s.replace(" ", ""))
        return P(r2, ["And how many letters, not counting spaces?", "How many letters is that, without the spaces?",
                      "<And|So> how many characters without the spaces?"],
                 f'answer length(replace("{s}", " ", ""))', str(v),
                 [f"{v} letters, not counting spaces.", f"{v} letters.", f"<That's|It has> {v}."])

    q = f'<How many words are in <this sentence: |the sentence |>"{s}"|How many words does "{s}" have>?'
    i = f'<how many words are in <the sentence |>"{s}"|how many words "{s}" has>'
    return Problem(
        ask=pose(rng, "", q, i), program=prog, expect=str(n),
        say=sp(rng, [f"The sentence has {n} words.", f"{n} words.", f"<That's|I count> {n} words.", f"<It has|There are> {n}."]),
        follow=[longer, chars], keep=ws,
    )


@family("text", 2)
def reverse_word(rng):
    w = pick(rng, WORDS + PALINDROMES[:6] + ["stressed", "drawer", "stops", "diaper", "reward", "lived", "parts"])
    r = w[::-1]

    def upper(r2):
        return P(r2, ["And in capitals?", "Can you write it reversed in upper case?", "<And|Now> in capital letters?"],
                 f'answer upper(reverse("{w}"))', f'"{r.upper()}"',
                 [f'In capitals: "{r.upper()}".', f'"{r.upper()}".', f'<That gives|It\'s> "{r.upper()}".'])

    def pal(r2):
        q = w == r
        return P(r2, ["So is it a palindrome?", "Does it read the same both ways?", "<And|So> is it the same backwards?"],
                 f'let w = "{w}"\nanswer w = reverse(w)', "true" if q else "false",
                 [f'{yes(q)}, "{w}" {"is" if q else "is not"} a palindrome.', f"{yes(q)}<.|, it {'does' if q else 'does not'}.>"],
                 follow=[upper])

    q = f'<What is "{w}" spelled backwards|What do you get if you reverse "{w}"|How is "{w}" written in reverse>?'
    i = f'<what "{w}" is spelled backwards|what you get if you reverse "{w}"|how "{w}" is written in reverse>'
    return Problem(
        ask=pose(rng, pick(rng, _SPELL), q, i), program=f'answer reverse("{w}")', expect=f'"{r}"',
        say=sp(rng, [f'"{w}" backwards is "{r}".', f'It\'s "{r}".', f'<Reversed|Backwards>, it reads "{r}".', f'"{r}".']),
        follow=[pal, upper], keep=[w],
    )


@family("text", 2)
def palindrome(rng):
    w = pick(rng, PALINDROMES) if rng.random() < 0.5 else pick(rng, WORDS)
    q = w == w[::-1]

    def other(r2):
        w2 = pick(r2, PALINDROMES + WORDS[:60])
        q2 = w2 == w2[::-1]
        return P(r2, [f'And "{w2}"?', f'What about "{w2}"?', f'<How about|Is> "{w2}"<?| one?>'],
                 f'let w = "{w2}"\nanswer w = reverse(w)', "true" if q2 else "false",
                 [f'{yes(q2)}, "{w2}" {"is" if q2 else "is not"} a palindrome.', f"{yes(q2)}<.|, it {'is' if q2 else 'is not'} one.>"],
                 keep=[w2])

    def back(r2):
        return P(r2, ["What is it backwards?", "And how does it read in reverse?"], f'answer reverse("{w}")', f'"{w[::-1]}"',
                 [f'Backwards it is "{w[::-1]}".', f'"{w[::-1]}".'])

    q_ = (f'<Is "{w}" a palindrome|Does the word "{w}" read the same forwards and backwards|Is "{w}" spelled the same backwards>?')
    i = f'<whether "{w}" is a palindrome|if "{w}" reads the same forwards and backwards>'
    return Problem(
        ask=pose(rng, pick(rng, _SPELL), q_, i), program=f'let w = "{w}"\nanswer w = reverse(w)', expect="true" if q else "false",
        say=sp(rng, [f'{yes(q)}, "{w}" {"is" if q else "is not"} a palindrome.', f'{yes(q)}: backwards it is "{w[::-1]}".',
                     f"{yes(q)}<.|, it {'is' if q else 'is not'} a palindrome.>",
                     f"<It {'reads' if q else 'does not read'} the same both ways.|{yes(q)}.>"]),
        follow=[other, back], keep=[w],
    )


@family("text", 2)
def word_length(rng):
    w = pick(rng, WORDS)

    def other(r2):
        w2 = pick(r2, [x for x in WORDS if x != w])
        return P(r2, [f'And "{w2}"?', f'What about "{w2}"?', f'<How about|And for> "{w2}"?'], f'answer length("{w2}")',
                 str(len(w2)), [f'"{w2}" has {len(w2)} letters.', f"{len(w2)}.", f"<That's|It has> {len(w2)}."], keep=[w2])

    def both(r2):
        w2 = pick(r2, [x for x in WORDS if x != w])
        return P(r2, [f'And "{w}" and "{w2}" together?', f'How many letters in "{w}" plus "{w2}"?'],
                 f'answer length("{w}") + length("{w2}")', str(len(w) + len(w2)),
                 [f"Together they have {len(w) + len(w2)} letters.", f"{len(w) + len(w2)}."], keep=[w, w2])

    q = f'<How many letters are in the word "{w}"|How long is the word "{w}"|How many letters does "{w}" have>?'
    i = f'<how many letters are in the word "{w}"|how long the word "{w}" is|how many letters "{w}" has>'
    return Problem(
        ask=pose(rng, pick(rng, _SPELL), q, i), program=f'answer length("{w}")', expect=str(len(w)),
        say=sp(rng, [f'"{w}" has {len(w)} letters.', f"{len(w)} letters.", f"<It's|That's> {len(w)}<.| letters long.>",
                     f'<There are|I count> {len(w)}.']),
        follow=[other, both], keep=[w],
    )


@family("text", 2)
def longest_word(rng):
    for _ in range(100):
        s = sentence(rng)
        ws = s.split()
        m = max(len(x) for x in ws)
        best = [x for x in ws if len(x) == m]
        if len(best) == 1:
            break
    else:
        s = "the cat found an enormous box"
        ws, m, best = s.split(), 8, ["enormous"]
    b = best[0]

    def how_long(r2):
        return P(r2, ["How many letters does it have?", "And how long is it?", "<So|And> how many letters is that?"],
                 f'answer length("{b}")', str(m), [f'"{b}" has {m} letters.', f"{m} letters.", f"<It has|That's> {m}."])

    def shortest(r2):
        k = min(len(x) for x in ws)
        return P(r2, ["And how long is the shortest word?", "What about the shortest one, how many letters?"],
                 f'answer min([length(w) for w in words("{s}")])', str(k), [f"The shortest has {k} letters.", f"{k}."])

    q = f'<Which is the longest word in "{s}"|What is the longest word in the sentence "{s}">?'
    i = f'<which is the longest word in "{s}"|the longest word in the sentence "{s}">'
    return Problem(
        ask=pose(rng, "", q, i), program=f'answer find w in words("{s}") highest length(w)', expect=f'w = "{b}"',
        say=sp(rng, [f'The longest word is "{b}".', f'It\'s "{b}".', f'"{b}"<.| is the longest.>', f'<That would be|That\'s> "{b}".']),
        follow=[how_long, shortest], keep=["longest"] + ws,
    )


@family("text", 2)
def sort_words(rng):
    ws = rng.sample(WORDS, rng.randint(3, 7))
    lst = ", ".join(ws)
    srt = sorted(ws)
    shown = "[" + ", ".join(f'"{w}"' for w in ws) + "]"

    def rev(r2):
        return P(r2, ["And from Z to A?", "Now in reverse alphabetical order.", "<And|Can you do it> backwards, Z to A?"],
                 f"answer reverse(sort({shown}))", vlist(srt[::-1]),
                 [f"From Z to A: {', '.join(srt[::-1])}.", f"{', '.join(srt[::-1])}."])

    def first(r2):
        return P(r2, ["Which one comes first?", "So which is first in the dictionary?", "<And|So> which comes first?"],
                 f"answer first(sort({shown}))", f'"{srt[0]}"', [f'"{srt[0]}" comes first.', f'<It\'s|That\'s> "{srt[0]}".'])

    q = f"<What is the alphabetical order of these words: {lst}|In what order do {lst} come alphabetically>?"
    i = f"<the alphabetical order of these words: {lst}|in what order {lst} come alphabetically>"
    return Problem(
        ask=pose(rng, pick(rng, ["", "<I'm making an index.|This is for a word list.|For a spelling test.>"]), q, i)
        if rng.random() < 0.6 else
        sp(rng, [f"<Put|Sort> these <words |>in alphabetical order<|, please|, from A to Z>: {lst}.",
                 f"<Can you alphabetise|Please sort|Could you sort> {lst}<?|.| for me?>",
                 f"{lst}: <how do they go|what order do they go in> alphabetically?"]),
        program=f"answer sort({shown})", expect=vlist(srt),
        say=sp(rng, [f"In order: {', '.join(srt)}.", f"Alphabetically: {', '.join(srt)}.", f"<That's|It goes> {', '.join(srt)}.",
                     f"The order is {', '.join(srt)}.", f"From A to Z: {', '.join(srt)}.", f"Here they are sorted: {', '.join(srt)}.",
                     f"First comes {srt[0]}, and the full order is {', '.join(srt)}."]),
        follow=[rev, first], keep=ws,
    )


# ------------------------------------------------------------------------------------------------- text: new

def _overlaps(t: str, piece: str) -> int:
    return sum(1 for i in range(len(t) - len(piece) + 1) if t[i:i + len(piece)] == piece)


@family("text", 2)
def piece_occurrences(rng):
    for _ in range(100):
        t = pick(rng, [pick(rng, WORDS), sentence(rng), sentence(rng)])
        L = pick(rng, [2, 2, 3])
        starts = [i for i in range(len(t) - L + 1) if " " not in t[i:i + L]]
        if not starts:
            continue
        piece = t[pick(rng, starts):][:L]
        v = t.count(piece)
        ws = t.split()
        whole = piece not in ws or ws.count(piece) == v  # a whole word counted only as itself
        if v == _overlaps(t, piece) and whole and (v > 1 or rng.random() < 0.3):
            break
    prog = f'answer occurrences("{t}", "{piece}")'
    q = (f'<How many times does "{piece}" appear in "{t}"|How often does "{piece}" occur in "{t}"'
         f'|How many times can you find "{piece}" in "{t}">?')
    i = (f'<how many times "{piece}" appears in "{t}"|how often "{piece}" occurs in "{t}"'
         f'|how many times you can find "{piece}" in "{t}">')

    def letter(r2):
        c = piece[0]
        k = t.count(c)
        return P(r2, [f'And just the letter "{c}"?', f'How many times does "{c}" alone appear?'],
                 f'answer occurrences("{t}", "{c}")', str(k), [f'"{c}" appears {k} times.' if k != 1 else f'"{c}" appears once.', f"{k}."])

    return Problem(ask=pose(rng, "", q, i), program=prog, expect=str(v),
                   say=sp(rng, [f'"{piece}" appears {plural(v, "time")}.', f"{plural(v, 'time')}.", f"<That's|I count> {v}.",
                                f'<It shows up|"{piece}" occurs> {plural(v, "time")}.']),
                   follow=[letter], keep=[piece])


_NEW_WORDS = ["green", "small", "silver", "lovely", "plain", "modern", "rusty", "bright", "huge", "dirty"]


@family("text", 2)
def replace_word(rng):
    for _ in range(100):
        s = sentence(rng)
        cands = [w for w in s.split() if s.count(w) == 1 and w in _ADJ + _OBJ]
        if cands:
            break
    old = pick(rng, cands)
    pool = _NEW_WORDS + _ADJ if old in _ADJ else _OBJ + ["table", "radio", "bucket", "ladder", "camera"]
    new = pick(rng, [w for w in pool if w != old and w not in s.split()])
    out = s.replace(old, new)
    prog = f'answer replace("{s}", "{old}", "{new}")'
    q = (f'<What does "{s}" become if "{old}" is replaced by "{new}"|How does "{s}" read with "{new}" in place of "{old}">?')
    i = (f'<what "{s}" becomes if "{old}" is replaced by "{new}"|how "{s}" reads with "{new}" in place of "{old}">')
    req = f'<Replace|Swap> "{old}" <with|for> "{new}" in "{s}"<.|, please.>'

    def caps(r2):
        return P(r2, ["And in capitals?", "Now write that in upper case.", "<Can you|Please> make it all capitals."],
                 f'answer upper(replace("{s}", "{old}", "{new}"))', f'"{out.upper()}"', [f'"{out.upper()}".', f'In capitals: "{out.upper()}".'])

    def length_(r2):
        return P(r2, ["How many characters does the new sentence have?", "And how long is it now, spaces included?"],
                 f'answer length(replace("{s}", "{old}", "{new}"))', str(len(out)),
                 [f"It has {len(out)} characters.", f"{len(out)}<.| characters, spaces included.>"])

    asks = pose(rng, "", q, i) if rng.random() < 0.6 else [spin(rng, req), spin(rng, req)]
    return Problem(ask=asks, program=prog, expect=f'"{out}"',
                   say=sp(rng, [f'It becomes "{out}".', f'"{out}".', f'<Now it reads|That gives> "{out}".', f'<Here it is|Done>: "{out}".']),
                   follow=[caps, length_], keep=[old, new])


_ANAGRAM_PAIRS = [("listen", "silent"), ("earth", "heart"), ("night", "thing"), ("below", "elbow"), ("state", "taste"),
                  ("cider", "cried"), ("dusty", "study"), ("inch", "chin"), ("lemon", "melon"), ("angel", "glean"),
                  ("peach", "cheap"), ("sword", "words"), ("stressed", "desserts"), ("brag", "grab"), ("save", "vase"),
                  ("notes", "stone"), ("ocean", "canoe"), ("secure", "rescue"), ("players", "parsley"),
                  ("cheater", "teacher"), ("danger", "garden"), ("march", "charm"), ("meat", "team"), ("lead", "deal"),
                  ("dormitory", "dirtyroom"), ("rail", "liar"), ("tops", "spot"), ("evil", "vile"), ("fried", "fired")]
_NEAR = [("listen", "silence"), ("earth", "heard"), ("night", "thins"), ("lemon", "melons"), ("peach", "chape"),
         ("garden", "grand"), ("state", "tastes"), ("below", "bowel"), ("stone", "tones"), ("inch", "chins"),
         ("march", "charms"), ("secure", "recuse"), ("angle", "angel"), ("dusty", "studs")]


@family("text", 2)
def same_letters(rng):
    if rng.random() < 0.5:
        a, b = pick(rng, _ANAGRAM_PAIRS)
    elif rng.random() < 0.5:
        a, b = pick(rng, _NEAR)
    else:
        a, b = rng.sample(WORDS, 2)
    if rng.random() < 0.5:
        a, b = b, a
    q_ = sorted(a) == sorted(b)
    prog = f'answer sort([c for c in "{a}"]) = sort([c for c in "{b}"])'
    q = (f'<Do "{a}" and "{b}" use exactly the same letters|Is "{b}" an anagram of "{a}"'
         f'|Can the letters of "{a}" be rearranged to spell "{b}">?')
    i = (f'<whether "{a}" and "{b}" use exactly the same letters|if "{b}" is an anagram of "{a}"'
         f'|whether the letters of "{a}" can be rearranged to spell "{b}">')
    facts = pick(rng, ["", "", "<An anagram uses all the same letters, each as often.|Anagrams use exactly the same letters.>"])

    def sorted_(r2):
        return P(r2, [f'What are the letters of "{a}" in alphabetical order?', f'<Can you|Could you> sort the letters of "{a}"?'],
                 f'answer join(sort([c for c in "{a}"]), "")', f'"{"".join(sorted(a))}"',
                 [f'"{"".join(sorted(a))}".', f'Sorted, they read "{"".join(sorted(a))}".'])

    def lens(r2):
        return P(r2, ["Are they at least the same length?", "Do they have the same number of letters?"],
                 f'answer length("{a}") = length("{b}")', "true" if len(a) == len(b) else "false",
                 [f"{yes(len(a) == len(b))}<.|, they {'do' if len(a) == len(b) else 'do not'}.>"])

    return Problem(ask=pose(rng, facts, q, i), program=prog, expect="true" if q_ else "false",
                   say=sp(rng, [f'{yes(q_)}, "{a}" and "{b}" {"use" if q_ else "do not use"} the same letters.',
                                f'{yes(q_)}<.|, "{b}" {"is" if q_ else "is not"} an anagram of "{a}".>',
                                f"<They {'are' if q_ else 'are not'} anagrams.|{yes(q_)}: {'same' if q_ else 'different'} letters.>",
                                f"{yes(q_)}."]),
                   follow=[sorted_, lens], keep=[a, b])


@family("text", 2)
def most_common_letter(rng):
    for _ in range(200):
        t = pick(rng, [pick(rng, WORDS), pick(rng, WORDS), sentence(rng)])
        cnt = Counter(c for c in t if c != " ")
        top = cnt.most_common(2)
        if len(top) > 1 and top[0][1] > top[1][1]:
            break
    c, k = top[0]
    if " " in t:
        prog = f'let t = tally([c for c in "{t}" where c != " "])\nanswer find c in keys(t) highest get(t, c)'
    else:
        prog = f'let t = tally([c for c in "{t}"])\nanswer find c in keys(t) highest get(t, c)'
    if " " in t:
        q = f'<Which letter appears most often in "{t}", not counting spaces|What is the most common letter in "{t}", ignoring spaces>?'
        i = f'<which letter appears most often in "{t}", not counting spaces|the most common letter in "{t}", ignoring spaces>'
    else:
        q = f'<Which letter appears most often in "{t}"|What is the most common letter in "{t}">?'
        i = f'<which letter appears most often in "{t}"|the most common letter in "{t}">'

    def times(r2):
        return P(r2, ["How many times does it appear?", f'And how often is "{c}" there?', "<So|And> how many of them?"],
                 f'answer occurrences("{t}", "{c}")', str(k), [f'"{c}" appears {k} times.', f"{k} times."])

    def distinct(r2):
        u = [x for x in dict.fromkeys(t) if x != " "]
        return P(r2, ["And which different letters does it use?", "List its different letters, in order of first appearance."],
                 f'answer unique([c for c in "{t}" where c != " "])', vlist(u),
                 [f"{', '.join(u)}.", f"<These|The letters are>: {', '.join(u)}."])

    return Problem(ask=pose(rng, "", q, i), program=prog, expect=f'c = "{c}"',
                   say=sp(rng, [f'The most common letter is "{c}".', f'It\'s "{c}".', f'"{c}"<.| comes up most.>',
                                f'<That\'s|The winner is> "{c}".']),
                   follow=[times, distinct] if len(set(t)) <= 12 else [times], keep=[c])


@family("text", 2)
def nth_letter(rng):
    w = pick(rng, WORDS)
    mode = pick(rng, ["nth", "nth", "first", "last"])
    if mode == "nth":
        k = rng.randint(2, len(w) - 1)
        v = w[k - 1]
        prog = f'answer get("{w}", {k})'
        q = f'<What is the {ordinal(k)} letter of "{w}"|Which letter is in position {k} in "{w}">?'
        i = f'<the {ordinal(k)} letter of "{w}"|which letter is in position {k} in "{w}">'
    elif mode == "first":
        k, v = 1, w[0]
        prog = pick(rng, [f'answer get("{w}", 1)', f'answer first([c for c in "{w}"])'])
        q = f'<What is the first letter of "{w}"|Which letter does "{w}" start with>?'
        i = f'<the first letter of "{w}"|which letter "{w}" starts with>'
    else:
        k, v = len(w), w[-1]
        prog = pick(rng, [f'let w = "{w}"\nanswer get(w, length(w))', f'answer last([c for c in "{w}"])'])
        q = f'<What is the last letter of "{w}"|Which letter does "{w}" end with>?'
        i = f'<the last letter of "{w}"|which letter "{w}" ends with>'

    def after(r2):
        j = k + 1 if k < len(w) else k - 1
        at = ("2" if k == 1 else f"{k} + 1") if j > k else "length(w) - 1"
        return P(r2, ["And the letter after it?" if j > k else "And the one before it?",
                      "What comes next?" if j > k else "And the letter before?"],
                 f'let w = "{w}"\nanswer get(w, {at})', f'"{w[j - 1]}"', [f'"{w[j - 1]}".', f'<It\'s|That\'s> "{w[j - 1]}".'])

    def length_(r2):
        return P(r2, ["How many letters does the word have?", f'And how long is "{w}"?'], f'answer length("{w}")', str(len(w)),
                 [f'"{w}" has {len(w)} letters.', f"{len(w)}."])

    return Problem(ask=pose(rng, pick(rng, _SPELL), q, i), program=prog, expect=f'"{v}"',
                   say=sp(rng, [f'It\'s "{v}".', f'The letter is "{v}".', f'"{v}"<.| is in that spot.>', f'<That\'s|You get> "{v}".']),
                   follow=[after, length_], keep=[w])

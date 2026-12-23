"""Sets (groups that overlap), statistics (summaries of a few numbers) and tables (questions about a pasted table)."""

from __future__ import annotations

import functools
import itertools
from collections import Counter
from fractions import Fraction as F

import random
import re

from core import NAMES, Problem, an, and_list, dec, ident, money, people, pick, vnum
from core import family as _core_family

# ================================================================================================= helpers

_ALT = re.compile(r"<([^<>]*)>")


def spin(rng: random.Random, text: str) -> str:
    """core.spin, but the first letter is left as written: these texts are often pieces of a sentence."""
    while (m := _ALT.search(text)) is not None:
        text = text[:m.start()] + rng.choice(m.group(1).split("|")) + text[m.end():]
    text = re.sub(r"[ \t]+", " ", text)
    return re.sub(r" ([,.?!;:])(?=\s|$)", r"\1", text).strip()


_SAY_LEADS = ["So ", "From those numbers, ", "By my count, ", "With those figures, ", "Going by what you gave me, ",
              "As far as I can tell, ", "Working from those, ", "All told, "]
_LED = {"so", "then", "working", "by", "from", "with", "going", "as", "all", "overall", "counting", "rounded"}
_ASK_LEADS = ["Also, ", "Now, ", "Next, ", "So ", "One more thing: ", "Then "]
_NO_LEAD = {"and", "now", "so", "also", "next", "ok", "ok.", "actually", "oh", "correction:", "then", "say", "suppose"}


def family(kind: str, weight: float = 1.0):
    """core.family, with each reply also said after a few plain words ("So ...", "By my count, ..."), and each
    follow-up also asked after a few ("Also, ...", "Next, ..."). The words change nothing about the answer."""
    def wrap(fn):
        @functools.wraps(fn)
        def made(rng):
            return _widen(fn(rng), rng, False)
        return _core_family(kind, weight)(made)
    return wrap


def _widen(p: Problem, rng, follow: bool) -> Problem:
    p.say = [p.say] if isinstance(p.say, str) else list(p.say)
    p.say += [rng.choice(_SAY_LEADS) + low(x) for x in rng.sample(p.say, min(2, len(p.say)))
              if x.split(" ", 1)[0].lower().rstrip(",") not in _LED]
    if follow:
        p.ask = [p.ask] if isinstance(p.ask, str) else list(p.ask)
        p.ask += [rng.choice(_ASK_LEADS) + low(a) for a in p.ask[:2]
                  if a.split(" ", 1)[0].lower().rstrip(",") not in _NO_LEAD and "\n" not in a]
    p.follow = [(lambda r, f=f: _widen(f(r), r, True)) for f in p.follow]
    return p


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


def low(s: str) -> str:
    """A sentence's first word in lower case, unless it is a name."""
    w = re.split(r"[ ',]", s, 1)[0]
    return s if w in NAMES or w in _DAYS or w == "I" else s[:1].lower() + s[1:]



def compose(rng, facts: list[str], q: str, emb: str) -> str:
    """One question from facts (sentences without a final mark), a direct question ("How many do neither?") and the
    same question as a clause ("how many do neither"). The forms: facts then the question, the question first, one
    "if" sentence, a request after the facts, a request before them."""
    sent = " ".join(cap(f) + "." for f in facts)
    form = rng.randrange(7)
    if form in (0, 1):
        return f"{sent} {cap(q)}"
    if form == 2:
        return f"{cap(q)} {sent}"
    if form == 3:
        return spin(rng, "<If|Given that|Say>") + " " + and_list([low(f) for f in facts]) + ", " + low(q)
    if form == 4:
        return f"{sent} " + spin(rng, f"<Can you work out|Could you tell me|Can you figure out|Do you know> {emb}?")
    if form == 5:
        return f"{sent} " + spin(rng, f"<Work out|Tell me|Please work out|Figure out|I'd like to know|I need to know> {emb}.")
    return spin(rng, f"<Can you work out|Could you tell me|Can you help me work out> {emb}?") + f" {sent}"


def asks(rng, n: int, make) -> list[str]:
    """n wordings of a question, each drawn afresh by `make(rng)`; repeats dropped."""
    out: list[str] = []
    for _ in range(n):
        a = make(rng)
        if a not in out:
            out.append(a)
    return out


def says(rng, *templates: str) -> list[str]:
    return [cap(spin(rng, t)) for t in templates]


def lead_in(rng, short: str, leads=("", "And ", "OK. ", "Now ")) -> str:
    """A follow-up question with a few words in front, never "And And"."""
    w = rng.choice(leads)
    if w.strip() and short.split(" ", 1)[0].lower() in ("and", "now", "what", "how", "which", "who", "can") and w.strip() != "OK.":
        w = ""
    return cap(w + (low(short) if w and w != "OK. " else short))


def vtext(xs) -> str:
    """Texts in the order Veri prints a set or sorts: by their lower-case form, then as written."""
    return ", ".join(f'"{x}"' for x in sorted(xs, key=lambda s: (s.lower(), s)))


def vset(xs) -> str:
    return f"set([{vtext(xs)}])"


def vlist(xs) -> str:
    return "[" + ", ".join(f'"{x}"' if isinstance(x, str) else vnum(x) for x in xs) + "]"


def nums(xs) -> str:
    """Numbers for a program: 3, 4.5, -2."""
    return ", ".join(vnum(x) for x in xs)


def said(xs, rng=None, last: str = "and") -> str:
    """Numbers as a person lists them: "3, 4 and 5" or "3, 4, 5"."""
    xs = [vnum(x) for x in xs]
    if rng is not None and rng.random() < 0.4:
        return ", ".join(xs)
    return and_list(xs, last)


def rounded(expr: str, x, places: int = 2):
    """A program expression and the value it prints: rounded in the program only when the exact value needs more
    places. Also "about " when rounding lost something."""
    x = F(x)
    if dec(x, places) == x:
        return expr, x, ""
    return f"round({expr}, {places})", dec(x, places), "about "


# ================================================================================================= sets

# where the groups are: (the place, the people, a place word for "in the ..."), activities as (verb phrase, name)
_GROUPS = [
    ("the class", "students", [("play football", "football"), ("play an instrument", "instrument"),
                               ("speak Spanish", "spanish"), ("take the bus to school", "bus"), ("have a pet", "pet"),
                               ("sing in the choir", "choir"), ("take French", "french"), ("do drama", "drama")]),
    ("the office", "employees", [("drink coffee", "coffee"), ("cycle to work", "cycle"), ("work from home sometimes", "remote"),
                                 ("speak German", "german"), ("go to the gym", "gym"), ("bring lunch from home", "lunch")]),
    ("the club", "members", [("swim", "swim"), ("run", "run"), ("play tennis", "tennis"), ("do yoga", "yoga"),
                             ("play squash", "squash"), ("go hiking", "hiking")]),
    ("the street", "households", [("own a car", "car"), ("have a garden", "garden"), ("own a dog", "dog"),
                                  ("own a cat", "cat"), ("have solar panels", "solar")]),
    ("the team", "players", [("wear glasses", "glasses"), ("play another sport", "other_sport"),
                             ("live nearby", "nearby"), ("have a younger sibling", "sibling")]),
]


def _two_groups(rng):
    place, who, acts = pick(rng, _GROUPS)
    (va, a_id), (vb, b_id) = rng.sample(acts, 2)
    both = rng.randint(2, 15)
    oa, ob, nn = rng.randint(2, 18), rng.randint(2, 18), rng.randint(2, 15)
    return place, who, va, a_id, vb, b_id, oa + both, ob + both, both, oa + ob + both + nn


def _two_q(rng, target, who, va, vb):
    """(question, clause) for one count of two overlapping groups."""
    if target == "neither":
        return spin(rng, f"<How many {who}|How many of the {who}> <do neither|do neither of the two|{va} nor {vb}>?".replace(
            f"{va} nor", f"neither {va} nor")), f"how many {who} do neither"
    if target == "one":
        return spin(rng, f"<How many {who}|How many of the {who}> <do just one of the two|do exactly one of them|{va} or {vb} but not both>?"), \
            f"how many {who} do exactly one of the two"
    if target == "least":
        return spin(rng, f"<How many {who}|How many of the {who}> <do at least one of the two|{va} or {vb}, or both>?"), \
            f"how many {who} do at least one of the two"
    if target == "only_a":
        return spin(rng, f"<How many {who}|How many of the {who}> {va} but not {vb}?"), f"how many {who} {va} but not {vb}"
    return spin(rng, f"<How many {who}|How many of the {who}> {vb} but not {va}?"), f"how many {who} {vb} but not {va}"


def _two_value(target, a, b, both, total):
    return {"neither": total - (a + b - both), "one": a + b - 2 * both, "least": a + b - both,
            "only_a": a - both, "only_b": b - both}[target]


def _two_expr(target, a_id, b_id):
    return {"neither": f"total - ({a_id} + {b_id} - both)", "one": f"{a_id} + {b_id} - 2 * both",
            "least": f"{a_id} + {b_id} - both", "only_a": f"{a_id} - both", "only_b": f"{b_id} - both"}[target]


@family("sets", 3)
def two_groups(rng):
    place, who, va, a_id, vb, b_id, a, b, both, total = _two_groups(rng)
    target = pick(rng, ["neither", "neither", "one", "least"])
    use_total = target == "neither"

    def facts(r, with_both=True):
        fs = [(a, va), (b, vb)]
        r.shuffle(fs)
        out = []
        for i, (n, v) in enumerate(fs):
            if i == 0 and not use_total:
                out.append(spin(r, f"<{n} {who} in {place} {v}|{n} of the {who} in {place} {v}>"))
            elif not use_total:
                out.append(spin(r, f"<{n} {v}|{n} of the {who} {v}>"))
            elif i == 0:
                out.append(spin(r, f"<{n} {v}|{n} of them {v}|{n} of the {who} {v}>"))
            else:
                out.append(spin(r, f"<{n} {v}|{n} of the {who} {v}>"))
        if with_both:
            out.append(spin(r, f"<{both} do both|{both} {va} and {vb}>"))
        if use_total:
            out.insert(0, spin(r, f"<there are {total} {who} in {place}|{place} has {total} {who}|{total} {who} are in {place}>"))
        return out

    def make(r):
        q, emb = _two_q(r, target, who, va, vb)
        return compose(r, facts(r), q, emb)

    lets = (f"let total = {total}\n" if use_total else "") + f"let {a_id} = {a}\nlet {b_id} = {b}\nlet both = {both}\n"
    v = _two_value(target, a, b, both, total)
    word = {"neither": "do neither", "one": "do exactly one", "least": "do at least one"}[target]
    say_ = says(rng, f"<{v} {who} {word} of the two.|{v} of them {word} of the two.>", f"<That's|It's> {v}.",
                f"<The answer is|I get> {v} {who}.", f"{v} {who}.")

    def other(t2):
        def f(r2):
            q, _ = _two_q(r2, t2, who, va, vb)
            pre = "" if t2 != "neither" or use_total else spin(
                r2, f"<There are {total} {who} in all.|{cap(place)} has {total} {who} altogether.|Say there are {total} {who} in total.>") + " "
            v2 = _two_value(t2, a, b, both, total)
            prog = (f"let total = {total}\n" if t2 == "neither" else "") + \
                f"let {a_id} = {a}\nlet {b_id} = {b}\nlet both = {both}\nanswer {_two_expr(t2, a_id, b_id)}"
            return Problem(ask=[pre + spin(r2, "<And|OK, and|Now|Next:>") + " " + low(q) for _ in range(3)],
                           program=prog, expect=str(v2),
                           say=says(r2, f"<{v2}.|That's {v2}.|{v2} of them.>", f"<Then it's|The answer is> {v2}.",
                                    f"{v2} {who}."), follow=[] if t2 == "neither" else [more_both])
        return f

    def more_both(r2):
        nb = min(both + r2.randint(1, 3), a, b)
        if nb == both:
            nb = both - 1
        v2 = _two_value(target, a, b, nb, total)
        return Problem(ask=says(r2, f"<And if|What if> {nb} <did|do> both<?| instead?>",
                                f"<Suppose|Say> it's {nb} who do both. <What then?|How many then?>",
                                f"Make that {nb} doing both. <Now|And now> how many?"),
                       program=lets.replace(f"let both = {both}", f"let both = {nb}") + f"answer {_two_expr(target, a_id, b_id)}",
                       expect=str(v2), say=says(r2, f"<Then|With {nb} doing both,> it's {v2}.", f"{v2} {who} {word}."))

    follows = [other(t) for t in ["neither", "one", "least", "only_a", "only_b"] if t != target]
    rng.shuffle(follows)
    return Problem(
        ask=asks(rng, 3, make), program=lets + f"answer {_two_expr(target, a_id, b_id)}", expect=str(v), say=say_,
        follow=follows[:3] + [more_both],
        clarify=(compose(rng, facts(rng, False), *_two_q(rng, target, who, va, vb)),
                 spin(rng, f"<How many|And how many> <do both|{va} and {vb}>?"),
                 spin(rng, f"<{both}.|{both} do both.|{both} of them.>")),
    )


_THREE = [
    ("the language school", "students", [("study English", "english"), ("study French", "french"), ("study Italian", "italian")]),
    ("the sports club", "members", [("swim", "swim"), ("cycle", "cycle"), ("run", "run")]),
    ("the survey", "people", [("like tea", "tea"), ("like coffee", "coffee"), ("like juice", "juice")]),
    ("the school", "pupils", [("play chess", "chess"), ("play football", "football"), ("play the piano", "piano")]),
    ("the office", "staff", [("drive to work", "drive"), ("cycle to work", "cycle"), ("take the train", "train")]),
]


@family("sets", 2)
def three_groups(rng):
    place, who, acts = pick(rng, _THREE)
    (va, ia), (vb, ib), (vc, ic) = acts
    # the seven regions of the diagram, then the counts a person would be told
    abc = rng.randint(2, 6)
    ab, ac, bc = (abc + rng.randint(1, 8) for _ in range(3))
    a = ab + ac - abc + rng.randint(2, 15)
    b = ab + bc - abc + rng.randint(2, 15)
    c = ac + bc - abc + rng.randint(2, 15)
    union = a + b + c - ab - ac - bc + abc
    target = pick(rng, ["least", "none"])
    total = union + rng.randint(2, 20)
    v = union if target == "least" else total - union

    def facts(r):
        singles = [(a, va), (b, vb), (c, vc)]
        r.shuffle(singles)
        fs = []
        for i, (n, v) in enumerate(singles):
            if i == 0 and target != "none":
                fs.append(spin(r, f"<{n} {who} in {place} {v}|{n} of the {who} in {place} {v}>"))
            elif target != "none":
                fs.append(spin(r, f"<{n} {v}|{n} of the {who} {v}>"))
            else:
                fs.append(spin(r, f"<{n} {v}|{n} of them {v}>" if i == 0 else f"{n} {v}"))
        pairs = [spin(r, f"{ab} {va} and {vb}"), spin(r, f"{ac} {va} and {vc}"), spin(r, f"{bc} {vb} and {vc}")]
        if r.random() < 0.5:
            r.shuffle(pairs)
        fs += pairs
        fs.append(spin(r, f"<{abc} do all three|{abc} do all three of these>"))
        if target == "none":
            fs.insert(0, spin(r, f"<there are {total} {who} in {place}|{place} has {total} {who}>"))
        return fs

    def make(r):
        if target == "least":
            q = spin(r, f"<How many {who}|How many of the {who}> <do at least one of the three|do at least one of them>?")
            emb = f"how many {who} do at least one of the three"
        else:
            q = spin(r, f"<How many {who}|How many of the {who}> <do none of the three|do none of them>?")
            emb = f"how many {who} do none of the three"
        return compose(r, facts(r), q, emb)

    lets = (f"let total = {total}\n" if target == "none" else "") + \
        f"let {ia} = {a}\nlet {ib} = {b}\nlet {ic} = {c}\nlet {ia}_{ib} = {ab}\nlet {ia}_{ic} = {ac}\nlet {ib}_{ic} = {bc}\nlet all3 = {abc}\n"
    at_least = f"{ia} + {ib} + {ic} - {ia}_{ib} - {ia}_{ic} - {ib}_{ic} + all3"
    prog = lets + (f"answer {at_least}" if target == "least" else f"answer total - ({at_least})")

    def only_c(r2):
        v2 = c - ac - bc + abc
        return Problem(ask=says(r2, f"<And how many|How many> <only {vc}|{vc} and nothing else>?", f"What about those who only {vc}?"),
                       program=f"let {ic} = {c}\nlet {ia}_{ic} = {ac}\nlet {ib}_{ic} = {bc}\nlet all3 = {abc}\nanswer {ic} - {ia}_{ic} - {ib}_{ic} + all3",
                       expect=str(v2), say=says(r2, f"<{v2} only {vc}.|{v2} {who} {vc} and nothing else.>", f"<That's|It's> {v2}."))

    def exactly_two(r2):
        v2 = ab + ac + bc - 3 * abc
        return Problem(ask=says(r2, "<And how many|How many> do exactly two of the three?", "How many do two of them but not all three?"),
                       program=f"let {ia}_{ib} = {ab}\nlet {ia}_{ic} = {ac}\nlet {ib}_{ic} = {bc}\nlet all3 = {abc}\nanswer {ia}_{ib} + {ia}_{ic} + {ib}_{ic} - 3 * all3",
                       expect=str(v2), say=says(r2, f"<{v2} do exactly two.|Exactly two: {v2}.>", f"<That's|It's> {v2} {who}."),
                       follow=[only_c])

    def other_total(r2):
        t2 = union + r2.randint(1, 25)
        return Problem(ask=says(r2, f"<And if there were|What if there are> {t2} {who} in all, how many do none?",
                                f"Say {place} has {t2} {who}. How many do none of the three?"),
                       program=f"let total = {t2}\n" + lets.replace(f"let total = {total}\n", "") + f"answer total - ({at_least})",
                       expect=str(t2 - union), say=says(r2, f"<Then|In that case> {t2 - union} do none.", f"{t2 - union} {who} do none of them."))

    return Problem(ask=asks(rng, 3, make), program=prog, expect=str(v),
                   say=says(rng, f"<{v} {who}|{v} of them> do {'at least one' if target == 'least' else 'none'} of the three.",
                            f"<That's|It comes to> {v}.", f"<The answer is|I get> {v}.",
                            f"{v} {who} {'do at least one' if target == 'least' else 'do none of them'}."),
                   follow=[exactly_two, only_c] + ([other_total] if target == "least" else []))


_CLUBS = ["chess club", "drama club", "choir", "robotics club", "book club", "art club", "debate club",
          "photography club", "hiking club", "film club", "garden club", "running club"]


def _club_sets(rng):
    names = people(rng, rng.randint(7, 11))
    k = rng.randint(1, 3)
    shared = names[:k]
    rest = names[k:]
    rng.shuffle(rest)
    cut = rng.randint(1, len(rest) - 1)
    a = shared + rest[:cut]
    b = shared + rest[cut:]
    rng.shuffle(a)
    rng.shuffle(b)
    return a, b


def _set_op(op, A, B):
    return {"both": A & B, "either": A | B, "a_not_b": A - B, "b_not_a": B - A, "one": (A | B) - (A & B)}[op]


def _set_expr(op, x, y):
    return {"both": f"intersection({x}, {y})", "either": f"union({x}, {y})", "a_not_b": f"difference({x}, {y})",
            "b_not_a": f"difference({y}, {x})", "one": f"difference(union({x}, {y}), intersection({x}, {y}))"}[op]


@family("sets", 3)
def two_club_lists(rng):
    c1, c2 = rng.sample(_CLUBS, 2)
    a, b = _club_sets(rng)
    x, y = ident(c1.replace(" club", "")), ident(c2.replace(" club", ""))
    if x == y:
        y = y + "2"
    op = pick(rng, ["both", "both", "either", "a_not_b", "one"])
    A, B = set(a), set(b)

    def lists(r):
        fa = spin(r, f"<the {c1} has {and_list(a)}|in the {c1} are {and_list(a)}|{and_list(a)} are in the {c1}>")
        fb = spin(r, f"<the {c2} has {and_list(b)}|in the {c2} are {and_list(b)}|{and_list(b)} are in the {c2}>")
        return [fa, fb]

    def q_of(r, op):
        return {"both": (spin(r, f"<Who is in both clubs?|Which people are in both?|Who belongs to both the {c1} and the {c2}?>"),
                         f"who is in both the {c1} and the {c2}"),
                "either": (spin(r, f"<Who is in at least one of the two?|Who is in either club?|Who belongs to the {c1} or the {c2}, or both?>"),
                           "who is in at least one of the two"),
                "a_not_b": (spin(r, f"<Who is in the {c1} but not the {c2}?|Which members of the {c1} are not in the {c2}?>"),
                            f"who is in the {c1} but not the {c2}"),
                "b_not_a": (spin(r, f"<Who is in the {c2} but not the {c1}?|Which members of the {c2} are not in the {c1}?>"),
                            f"who is in the {c2} but not the {c1}"),
                "one": (spin(r, "<Who is in exactly one of the two?|Who is in one club but not the other?>"),
                        "who is in just one of the two")}[op]

    def make(r):
        if r.random() < 0.3:
            q, _ = q_of(r, op)
            lines = f"{cap(c1)}: " + ", ".join(a) + f"\n{cap(c2)}: " + ", ".join(b)
            return spin(r, "<Here are the two member lists.|Two clubs, and who is in each.|These are the members of two clubs.>") + \
                f" {q}\n{lines}"
        q, emb = q_of(r, op)
        return compose(r, lists(r), q, emb)

    setup = f'let {x} = set([{", ".join(chr(34) + n + chr(34) for n in a)}])\nlet {y} = set([{", ".join(chr(34) + n + chr(34) for n in b)}])\n'
    res = _set_op(op, A, B)
    ordered = sorted(res, key=lambda s: (s.lower(), s))

    def reply(r, names_):
        lst = and_list(sorted(names_, key=lambda s: (s.lower(), s)))
        if len(names_) == 1:
            return says(r, f"<Just|Only> {lst}.", f"<That's|It's> just {lst}.", f"Only one person: {lst}.")
        return says(r, f"<That's|It's> {lst}.", f"{lst}.", f"<The answer is|You're looking at> {lst}.",
                    f"<Those are|That would be> {lst}.")

    def ask_op(op2):
        def f(r2):
            q, _ = q_of(r2, op2)
            res2 = _set_op(op2, A, B)
            return Problem(ask=[spin(r2, "<And|OK. And|Now,>") + " " + low(q) for _ in range(3)],
                           program=setup + f"answer {_set_expr(op2, x, y)}", expect=vset(res2), say=reply(r2, res2),
                           follow=[count_of(op2)])
        return f

    def count_of(op2):
        def f(r2):
            n = len(_set_op(op2, A, B))
            return Problem(ask=says(r2, "<How many is that?|How many people is that?|And how many are there?>"),
                           program=setup + f"answer length({_set_expr(op2, x, y)})", expect=str(n),
                           say=says(r2, f"<That's|It's> {n}.", f"{n} <people|of them>." if n != 1 else "<Just|Only> 1 person."))
        return f

    def joins(r2):
        newcomer = pick(r2, [n for n in b if n not in A])
        res2 = _set_op(op, A | {newcomer}, B)
        prog = setup.replace(f'let {x} = set([', f'let {x} = set(["{newcomer}", ') + f"answer {_set_expr(op, x, y)}"
        q = "<what's the answer now|who is it now|how does that change it>?"
        return Problem(ask=says(r2, f"{newcomer} <has just joined|is joining> the {c1} too. {cap(q)}",
                                f"<If|Say> {newcomer} also joins the {c1}, {q}"),
                       program=prog, expect=vset(res2), say=reply(r2, res2))

    others = [ask_op(o) for o in ["both", "either", "a_not_b", "b_not_a", "one"] if o != op]
    rng.shuffle(others)
    return Problem(ask=asks(rng, 3, make), program=setup + f"answer {_set_expr(op, x, y)}", expect=vset(ordered),
                   say=reply(rng, res), follow=[count_of(op)] + others[:2] + [joins])


_GROCERIES = ["milk", "eggs", "bread", "butter", "apples", "rice", "pasta", "cheese", "tomatoes", "onions", "coffee",
              "tea", "yoghurt", "bananas", "carrots", "flour", "sugar", "lemons", "potatoes", "honey", "oats", "beans"]


@family("sets", 2)
def shared_shopping(rng):
    who = people(rng, 1)[0]
    items = rng.sample(_GROCERIES, rng.randint(7, 10))
    k = rng.randint(1, 3)
    rest = items[k:]
    cut = rng.randint(1, len(rest) - 1)
    mine, theirs = items[:k] + rest[:cut], items[:k] + rest[cut:]
    rng.shuffle(mine)
    rng.shuffle(theirs)
    M, T = set(mine), set(theirs)
    op = pick(rng, ["both", "both", "a_not_b", "count_either"])
    setup = f'let mine = set([{", ".join(chr(34) + n + chr(34) for n in mine)}])\nlet {ident(who)} = set([{", ".join(chr(34) + n + chr(34) for n in theirs)}])\n'
    w = ident(who)

    def make(r):
        lm = spin(r, f"<my shopping list has|I need|I have to buy> {and_list(mine)}")
        lt = spin(r, f"<{who}'s list has|{who} needs|{who} has to buy> {and_list(theirs)}")
        fs = [lm, lt] if r.random() < 0.6 else [lt, lm]
        q, emb = {"both": (spin(r, "<Which items are on both lists?|What do both lists have in common?|What do we both need?>"),
                           "which items are on both lists"),
                  "a_not_b": (spin(r, f"<What's on my list but not on {who}'s?|Which things do I need that {who} doesn't?>"),
                              f"which items are on my list but not on {who}'s"),
                  "count_either": (spin(r, "<How many different items do we need altogether?|How many different things are on the two lists together?>"),
                                   "how many different items are on the two lists together")}[op]
        if r.random() < 0.25:
            return f"{cap(q)}\nMine: " + ", ".join(mine) + f"\n{who}: " + ", ".join(theirs)
        return compose(r, fs, q, emb)

    expr = {"both": f"intersection(mine, {w})", "a_not_b": f"difference(mine, {w})", "count_either": f"length(union(mine, {w}))"}[op]
    res = {"both": M & T, "a_not_b": M - T, "count_either": len(M | T)}[op]
    expect = str(res) if op == "count_either" else vset(res)

    def reply(r, res_):
        if isinstance(res_, int):
            return says(r, f"<That's|It's> {res_} different items.", f"{res_} items.", f"<You need|Together you need> {res_} different items.")
        lst = and_list(sorted(res_, key=lambda s: (s.lower(), s)))
        if len(res_) == 1:
            return says(r, f"<Just|Only> {lst}.", f"<That's|It's> just {lst}.", f"One item: {lst}.")
        return says(r, f"<That's|It's> {lst}.", f"{cap(lst)}.", f"<Those are|The items are> {lst}.")

    def other(op2):
        def f(r2):
            q = {"both": "<And which items are on both lists?|What's on both lists, then?>",
                 "a_not_b": f"<And what's on my list but not {who}'s?|Which do I need that {who} doesn't?>",
                 "b_not_a": f"<And what does {who} need that I don't?|What's on {who}'s list but not mine?>",
                 "count_either": "<How many different items is that altogether?|How many different things do we need in all?>"}[op2]
            e2 = {"both": f"intersection(mine, {w})", "a_not_b": f"difference(mine, {w})", "b_not_a": f"difference({w}, mine)",
                  "count_either": f"length(union(mine, {w}))"}[op2]
            r_ = {"both": M & T, "a_not_b": M - T, "b_not_a": T - M, "count_either": len(M | T)}[op2]
            return Problem(ask=[spin(r2, q) for _ in range(3)], program=setup + f"answer {e2}",
                           expect=str(r_) if op2 == "count_either" else vset(r_), say=reply(r2, r_))
        return f

    return Problem(ask=asks(rng, 3, make), program=setup + f"answer {expr}", expect=expect, say=reply(rng, res),
                   follow=[other(o) for o in ["both", "a_not_b", "b_not_a", "count_either"] if o != op])


_SURVEY = [("people", "own a cat", "cats", "own a dog", "dogs", "own neither", "own both"),
           ("customers", "bought bread", "bread", "bought milk", "milk", "bought neither", "bought both"),
           ("students", "passed the maths test", "maths", "passed the science test", "science", "passed neither",
            "passed both"),
           ("guests", "ordered soup", "soup", "ordered dessert", "dessert", "ordered neither", "ordered both"),
           ("readers", "read the news online", "online", "read a printed paper", "paper", "do neither", "do both"),
           ("voters", "support the new park", "park", "support the new library", "library", "support neither",
            "support both")]


@family("sets", 2)
def both_from_neither(rng):
    who, va, ia, vb, ib, vn, vboth = pick(rng, _SURVEY)
    both = rng.randint(2, 20)
    a, b = both + rng.randint(2, 30), both + rng.randint(2, 30)
    nn = rng.randint(2, 20)
    total = a + b - both + nn

    def make(r):
        lead = spin(r, f"<{total} {who} took part in a survey|a survey asked {total} {who}|{total} {who} were surveyed>")
        rest = [(a, va), (b, vb), (nn, vn)]
        r.shuffle(rest)
        rest = [spin(r, f"<{n} {v}|{n} of them {v}>" if i == 0 else f"<{n} {v}|{n} of the {who} {v}>") for i, (n, v) in enumerate(rest)]
        q = spin(r, f"<How many {who}|How many of the {who}|How many> {vboth}?")
        return compose(r, [lead] + rest, q, f"how many {who} {vboth}")

    lets = f"let total = {total}\nlet {ia} = {a}\nlet {ib} = {b}\nlet neither = {nn}\n"

    def only_one(r2):
        v2 = a + b - 2 * both
        return Problem(ask=says(r2, "<And how many|How many> <did just one of the two|are in just one of the two groups>?",
                                "How many are in exactly one of the two groups?"),
                       program=lets + f"let both = {ia} + {ib} - (total - neither)\nanswer {ia} + {ib} - 2 * both",
                       expect=str(v2), say=says(r2, f"<{v2} are in exactly one.|That's {v2}.>", f"{v2} {who}."))

    def no_neither(r2):
        t2 = a + b - both
        return Problem(ask=says(r2, f"<And if|What if> only {t2} {who} had been asked, <with nobody in neither group|and every one of them was in at least one of the two groups>?"),
                       program=f"let total = {t2}\nlet {ia} = {a}\nlet {ib} = {b}\nanswer {ia} + {ib} - total",
                       expect=str(both), say=says(r2, f"<Then|In that case> it's still {both}.", f"{both}, the same."))

    def fewer_neither(r2):
        lo2 = max(2, nn - both + 2)
        n2 = r2.randint(lo2, nn - 1) if lo2 <= nn - 1 else nn + 1
        v2 = a + b - (total - n2)
        return Problem(ask=says(r2, f"<And if|What if> {n2} {vn} instead?", f"Say it was {n2} who {vn}. <What then?|How many {vboth} then?>"),
                       program=lets.replace(f"let neither = {nn}", f"let neither = {n2}") + f"answer {ia} + {ib} - (total - neither)",
                       expect=str(v2), say=says(r2, f"<Then|In that case> {v2} {vboth}.", f"{v2}."))

    return Problem(ask=asks(rng, 3, make), program=lets + f"answer {ia} + {ib} - (total - neither)", expect=str(both),
                   say=says(rng, f"<{both} {who}|{both} of them> {vboth}.", f"<That's|It's> {both}.", f"<The answer is|I get> {both}.",
                            f"{both} {who} are in both groups."),
                   follow=[only_one, no_neither, fewer_neither])


_EVERYONE = [("at a party", "guests", "had cake", "cake", "had ice cream", "ice_cream", "had both", "everyone had at least one of the two"),
             ("in a class", "students", "study French", "french", "study German", "german", "study both", "everyone studies at least one of the two"),
             ("on a trip", "travellers", "visited the museum", "museum", "visited the castle", "castle", "visited both", "everyone visited at least one of them"),
             ("at a camp", "children", "went canoeing", "canoe", "went climbing", "climb", "did both", "every child did at least one of the two"),
             ("in a book club", "members", "read the novel", "novel", "read the poems", "poems", "read both", "every member read at least one of them")]


@family("sets", 2)
def everyone_at_least_one(rng):
    w, who, va, ia, vb, ib, vboth, every = pick(rng, _EVERYONE)
    both = rng.randint(2, 20)
    a, b = both + rng.randint(2, 25), both + rng.randint(2, 25)
    total = a + b - both

    def make(r):
        lead = spin(r, f"<there are {total} {who} {w}|{total} {who} are {w}>")
        mid = [(a, va), (b, vb)]
        r.shuffle(mid)
        mid = [spin(r, f"<{n} {v}|{n} of them {v}>" if i == 0 else f"<{n} {v}|{n} of the {who} {v}>") for i, (n, v) in enumerate(mid)]
        q = spin(r, f"<How many {vboth}?|How many of the {who} {vboth}?|How many {who} {vboth}?>")
        return compose(r, [lead] + mid + [every], q, f"how many {vboth}")

    prog = f"let total = {total}\nlet {ia} = {a}\nlet {ib} = {b}\nanswer {ia} + {ib} - total"

    def only_a(r2):
        return Problem(ask=says(r2, f"<And how many|How many> only {va}?", f"How many {va} but not the other?"),
                       program=f"let total = {total}\nlet {ia} = {a}\nlet {ib} = {b}\nanswer total - {ib}",
                       expect=str(a - both), say=says(r2, f"<{a - both}.|That's {a - both}.|{a - both} of them.>"))

    def fewer_people(r2):
        t2 = total - r2.randint(1, min(a, b) - both)
        return Problem(ask=says(r2, f"<What if|And if> there were {t2} {who}<?| instead, with the same numbers?>"),
                       program=f"let total = {t2}\nlet {ia} = {a}\nlet {ib} = {b}\nanswer {ia} + {ib} - total",
                       expect=str(a + b - t2), say=says(r2, f"<Then|In that case> {a + b - t2} {vboth}.", f"{a + b - t2}."),
                       follow=[only_a2(t2)])

    def only_a2(t2):
        def f(r3):
            v3 = t2 - b
            return Problem(ask=says(r3, f"<And how many|How many> only {va} then?"),
                           program=f"let total = {t2}\nlet {ia} = {a}\nlet {ib} = {b}\nanswer total - {ib}",
                           expect=str(v3), say=says(r3, f"<{v3}.|Then {v3}.>"))
        return f

    return Problem(ask=asks(rng, 3, make), program=prog, expect=str(both),
                   say=says(rng, f"<{both} {who}|{both} of them> {vboth}.", f"<That's|It's> {both}.",
                            f"<The answer is|I get> {both}.", f"{both}, since {a} plus {b} counts them twice."),
                   follow=[only_a, fewer_people])


_LIKES = [("tea", "coffee", "people", "like"), ("cats", "dogs", "people", "like"), ("pop", "rock", "students", "like"),
          ("football", "basketball", "fans", "watch"), ("Spanish", "French", "pupils", "speak"),
          ("the beach", "the mountains", "travellers", "enjoy"), ("crime novels", "science fiction", "readers", "read")]


@family("sets", 2)
def percent_overlap(rng):
    x, y, who, verb = pick(rng, _LIKES)
    pb = 5 * rng.randint(1, 6)
    pa, pyy = pb + 5 * rng.randint(1, 10), pb + 5 * rng.randint(1, 10)
    while pa + pyy - pb > 95:
        pa, pyy = pa - 5 if pa - 5 > pb else pa, pyy - 5 if pyy - 5 > pb else pyy
    target = pick(rng, ["neither", "least", "one"])
    ix, iy = ident(x.replace("the ", "")), ident(y.replace("the ", ""))
    v = {"neither": 100 - (pa + pyy - pb), "least": pa + pyy - pb, "one": pa + pyy - 2 * pb}[target]
    expr = {"neither": f"100 - ({ix} + {iy} - both)", "least": f"{ix} + {iy} - both", "one": f"{ix} + {iy} - 2 * both"}[target]

    def make(r):
        two = [(pa, x), (pyy, y)]
        r.shuffle(two)
        fs = [spin(r, f"<{two[0][0]}% of the {who} {verb} {two[0][1]}|{two[0][0]}% {verb} {two[0][1]}>"),
              spin(r, f"<{two[1][0]}% {verb} {two[1][1]}|{two[1][0]}% of the {who} {verb} {two[1][1]}>"),
              spin(r, f"<{pb}% {verb} both|{pb}% {verb} both {x} and {y}>")]
        q, emb = {"neither": (spin(r, f"<What percentage|What percent|What share> <{verb} neither|of the {who} {verb} neither>?"),
                              f"what percentage {verb} neither"),
                  "least": (spin(r, f"<What percentage|What percent> {verb} at least one of the two?"),
                            f"what percentage {verb} at least one of the two"),
                  "one": (spin(r, f"<What percentage|What percent> {verb} exactly one of the two?"),
                          f"what percentage {verb} exactly one of them")}[target]
        return compose(r, fs, q, emb)

    lets = f"let {ix} = {pa}\nlet {iy} = {pyy}\nlet both = {pb}\n"

    def head(r2):
        n = 20 * r2.randint(2, 25)
        cnt = F(n * v, 100)
        return Problem(ask=says(r2, f"<And if|If> {n} {who} were asked, how many is that?", f"How many {who} is that out of {n}?"),
                       program=lets + f"answer {n} * ({expr}) / 100", expect=vnum(cnt),
                       say=says(r2, f"<That's|It's> {vnum(cnt)} {who}.", f"{vnum(cnt)} of the {n}."))

    def other(t2):
        def f(r2):
            v2 = {"neither": 100 - (pa + pyy - pb), "least": pa + pyy - pb, "one": pa + pyy - 2 * pb, "only": pa - pb}[t2]
            e2 = {"neither": f"100 - ({ix} + {iy} - both)", "least": f"{ix} + {iy} - both", "one": f"{ix} + {iy} - 2 * both",
                  "only": f"{ix} - both"}[t2]
            q = {"neither": f"<And what percentage {verb} neither?|What percent {verb} neither, then?>",
                 "least": f"<And what percentage {verb} at least one?|What percent {verb} one or both?>",
                 "one": f"<And what percentage {verb} only one of the two?|What percent {verb} exactly one?>",
                 "only": f"<And what percentage {verb} {x} but not {y}?|What percent {verb} only {x}?>"}[t2]
            return Problem(ask=[spin(r2, q) for _ in range(2)], program=lets + f"answer {e2}", expect=str(v2),
                           say=says(r2, f"<That's|It's> {v2}%.", f"{v2}%."), follow=[head] if t2 == "neither" else [])
        return f

    return Problem(ask=asks(rng, 3, make), program=lets + f"answer {expr}", expect=str(v),
                   say=says(rng, f"<{v}%|{v} percent> of them {verb} {'neither' if target == 'neither' else 'at least one' if target == 'least' else 'exactly one'}.",
                            f"<That's|It's> {v}%.", f"<The answer is|I get> {v}%.", f"{v}% <of the {who}|in all>."),
                   follow=[other(t) for t in ["neither", "least", "one", "only"] if t != target] + ([head] if target == "neither" else []))


_LEAST = [("the class", "students", "have a brother", "brother", "have a sister", "sister"),
          ("the office", "workers", "drink tea", "tea", "drink coffee", "coffee"),
          ("the hotel", "guests", "eat breakfast there", "breakfast", "use the pool", "pool"),
          ("the team", "players", "live in town", "town", "walk to practice", "walk"),
          ("the choir", "singers", "read music", "read", "play the piano", "piano")]


@family("sets", 2)
def least_overlap(rng):
    place, who, va, ia, vb, ib = pick(rng, _LEAST)
    total = rng.randint(15, 60)
    a = rng.randint(total // 2, total - 1)
    b = rng.randint(total - a + 1, total - 1)
    v = a + b - total

    def make(r):
        fs = [spin(r, f"<there are {total} {who} in {place}|{place} has {total} {who}>")]
        mid = [(a, va), (b, vb)]
        r.shuffle(mid)
        mid = [spin(r, f"{n} <of them |>{v}" if i == 0 else f"{n} <of the {who} |>{v}") for i, (n, v) in enumerate(mid)]
        q = spin(r, f"<What is the smallest number of {who} who could|What's the fewest {who} who could|At least how many {who} must> <{va} and {vb}|do both>?")
        emb = spin(r, f"<the smallest number of {who} who could|the fewest {who} who could|at least how many {who} must> <{va} and {vb}|do both>")
        return compose(r, [fs[0]] + mid, q, emb)

    prog = f"let total = {total}\nlet {ia} = {a}\nlet {ib} = {b}\nanswer max(0, {ia} + {ib} - total)"

    def most(r2):
        return Problem(ask=says(r2, "<And the most|What's the largest number> who could do both?", "And at most how many could do both?"),
                       program=f"let {ia} = {a}\nlet {ib} = {b}\nanswer min({ia}, {ib})", expect=str(min(a, b)),
                       say=says(r2, f"<At most|No more than> {min(a, b)}.", f"The most is {min(a, b)}."), follow=[most_neither])

    def most_neither(r2):
        v2 = total - max(a, b)
        return Problem(ask=says(r2, "<And|So> what's the most who could do neither?", "How many could do neither, at most?"),
                       program=f"let total = {total}\nlet {ia} = {a}\nlet {ib} = {b}\nanswer total - max({ia}, {ib})", expect=str(v2),
                       say=says(r2, f"<At most|Up to> {v2}.", f"{v2} at the most."))

    def bigger(r2):
        t2 = total + r2.randint(1, 30)
        v2 = max(0, a + b - t2)
        return Problem(ask=says(r2, f"<And if|What if> there were {t2} {who}<?| instead?>"),
                       program=f"let total = {t2}\nlet {ia} = {a}\nlet {ib} = {b}\nanswer max(0, {ia} + {ib} - total)", expect=str(v2),
                       say=says(r2, f"<Then|In that case> at least {v2}." if v2 else "<Then|In that case> it could be 0: nobody has to do both."))

    return Problem(ask=asks(rng, 3, make), program=prog, expect=str(v),
                   say=says(rng, f"At least {v} <{who}|of them> must do both.", f"<The smallest number is|The fewest is> {v}.",
                            f"{v}, since {a} plus {b} is more than {total}.", f"<It's|That's> {v}."),
                   follow=[most, bigger])


_SUBSET_SETS = [("numbered", "cards"), ("worth", "coins"), ("weighing", "bags"), ("showing", "tiles"),
                ("weighing", "parcels"), ("with the numbers", "balls")]


@family("sets", 2)
def subsets_rule(rng):
    lead, thing = pick(rng, _SUBSET_SETS)
    xs = sorted(rng.sample(range(1, 16), rng.randint(4, 6)))
    rule = pick(rng, ["eq", "eq", "gt", "size_eq"])
    k = pick(rng, [2, 2, 3])
    subs = [list(c) for n in range(len(xs) + 1) for c in itertools.combinations(xs, n)]

    def ok_for(t_):
        return {"eq": lambda s: sum(s) == t_, "gt": lambda s: sum(s) > t_,
                "size_eq": lambda s: len(s) == k and sum(s) == t_}[rule]

    if rule == "gt":
        t = rng.randint(sum(xs) // 3, 2 * sum(xs) // 3)
    else:
        cands = [t_ for t_ in range(4, sum(xs)) if t_ not in xs and 1 <= sum(1 for s in subs if ok_for(t_)(s)) <= 4]
        if not cands:
            rule, t = "gt", sum(xs) // 2
        else:
            t = pick(rng, cands)
    ok = ok_for(t)
    v = sum(1 for s in subs if ok(s))
    lst = said(xs, rng)
    var = ident(thing)
    cond = {"eq": f"sum(s) = {t}", "gt": f"sum(s) > {t}", "size_eq": f"length(s) = {k} and sum(s) = {t}"}[rule]

    def make(r):
        have = spin(r, f"<I have|there are|we've got|on the table there are> {thing} {lead} {lst}")
        q = {"eq": spin(r, f"<In how many ways can I pick|How many ways are there to pick|How many ways can I choose> some of them <so that they add|that add> up to exactly {t}?"),
             "gt": spin(r, f"<How many groups of one or more of them|How many different selections of them> add up to more than {t}?"),
             "size_eq": spin(r, f"<How many groups of {k} of them add up to {t}?|In how many ways can I pick {k} of them that add up to {t}?|How many ways are there to choose {k} of them with a total of {t}?>")}[rule]
        emb = {"eq": spin(r, f"<how many groups of them add up to exactly {t}|in how many ways some of them can add up to exactly {t}>"),
               "gt": spin(r, f"<how many groups of them add up to more than {t}|how many selections of them total more than {t}>"),
               "size_eq": spin(r, f"<how many groups of {k} add up to {t}|in how many ways {k} of them can total {t}>")}[rule]
        return compose(r, [have], q, emb)

    prog = f"let {var} = [{nums(xs)}]\nanswer count s in subsets({var}) where {cond}"

    def which(r2):
        found = [s for s in subs if ok(s)]
        e = "[" + ", ".join("[" + nums(s) + "]" for s in found) + "]"
        return Problem(ask=says(r2, "<Which are they?|List them.|Which groups are those?>", "Can you list them?"),
                       program=f"let {var} = [{nums(xs)}]\nanswer [s for s in subsets({var}) where {cond}]", expect=e,
                       say=says(r2, "<They are|Here they are:> " + "; ".join(and_list([vnum(z) for z in s]) for s in found) + "."))

    def other_t(r2):
        t2 = t + pick(r2, [-2, -1, 1, 2])
        v2 = sum(1 for s in subs if ok_for(t2)(s))
        c2 = cond.replace(f"= {t}", f"= {t2}").replace(f"> {t}", f"> {t2}")
        return Problem(ask=says(r2, f"<And for|What about> {t2}?", f"<And if the target is|And with> {t2} <instead|>?"),
                       program=f"let {var} = [{nums(xs)}]\nanswer count s in subsets({var}) where {c2}", expect=str(v2),
                       say=says(r2, f"<Then there are|That gives> {v2}.", f"{v2} {'way' if v2 == 1 else 'ways'}."))

    return Problem(ask=asks(rng, 3, make), program=prog, expect=str(v),
                   say=says(rng, f"<There are|I count> {v} {'way' if v == 1 else 'ways'}.", f"{v}.",
                            f"<That's|It's> {v} {'group' if v == 1 else 'groups'}.", f"<The answer is|I get> {v}."),
                   follow=[which, other_t] if v <= 6 else [other_t])


# ================================================================================================= statistics

# (the sentence that gives the numbers, with {L} for them and {who} for a name; the list's name; lowest; highest;
#  the unit said after a value; what the numbers are)
_STAT = [
    ("{who}'s test scores <this term|so far> are {L}", "scores", 45, 100, "", "test scores"),
    ("<our team|the team> scored {L} goals in <its|the> last few games", "goals", 0, 7, " goals", "goal counts"),
    ("the noon temperatures <this week|over the last few days> were {L} degrees", "temps", -6, 24, " degrees", "temperatures"),
    ("the children at <the|a> party are aged {L}", "ages", 3, 12, "", "ages"),
    ("my <commute|trip to work> took {L} minutes <on recent days|on the last few days>", "minutes", 18, 55, " minutes", "times"),
    ("the bowling scores <tonight|in our league game> were {L}", "scores", 80, 230, "", "scores"),
    ("the <shop|cafe> had {L} customers <on recent days|on each of the last few days>", "customers", 20, 95, " customers", "counts"),
    ("{who} read {L} pages <each evening|on each night> <this week|last week>", "pages", 8, 60, " pages", "page counts"),
    ("the quiz marks in <our|the> class were {L}", "marks", 2, 10, "", "marks"),
    ("{who} ran {L} laps on <each|the> training days", "laps", 4, 25, " laps", "lap counts"),
]

_STAT_WORD = {"mean": "<mean|average>", "median": "median", "range": "range", "mode": "mode",
              "variance": "<variance|population variance>"}


def _median(xs):
    s = sorted(xs)
    n = len(s)
    return F(s[n // 2]) if n % 2 else F(s[n // 2 - 1] + s[n // 2], 2)


def _median_prog(var, n, rng):
    """The middle of the sorted list, its position worked out from the length."""
    return f"let ordered = sort({var})\nlet n = length(ordered)\n" + (
        "answer get(ordered, (n + 1) div 2)" if n % 2 else "answer (get(ordered, n div 2) + get(ordered, n div 2 + 1)) / 2")


def _variance(xs):
    m = F(sum(xs), len(xs))
    return sum((x - m) ** 2 for x in xs) / len(xs)


def _stat(kind, var, xs, rng=None):
    """(program after the data line, expect, value as said, "about " or "") for one summary of a list."""
    if kind == "mean":
        e, v, ab = rounded(f"mean({var})", F(sum(xs), len(xs)))
        return f"answer {e}", vnum(v), vnum(v), ab
    if kind == "median":
        v = _median(xs)
        return _median_prog(var, len(xs), rng), vnum(v), vnum(v), ""
    if kind == "range":
        return f"answer max({var}) - min({var})", vnum(max(xs) - min(xs)), vnum(max(xs) - min(xs)), ""
    if kind == "mode":
        c = Counter(xs)
        m = max(c, key=c.get)
        return (f"let counts = tally({var})\nanswer find value in keys(counts) highest get(counts, value)",
                f"value = {vnum(m)}", vnum(m), "")
    if kind == "variance":
        v = _variance(xs)
        return f"let m = mean({var})\nanswer sum([(x - m)^2 for x in {var}]) / length({var})", vnum(v), vnum(v), ""
    raise ValueError(kind)


def _stat_q(r, kind):
    """(question, clause, short follow-up question) for one summary."""
    w = _STAT_WORD[kind]
    q = spin(r, f"<What is|What's|Can you tell me> the {w}<?| of these?| of those numbers?>")
    if kind == "range":
        q = spin(r, f"<{q}|What's the difference between the highest and the lowest?>")
    if kind == "mode":
        q = spin(r, f"<{q}|Which value comes up most often?|What's the most common value?>")
    emb = spin(r, f"the {w}") if kind not in ("mode",) else spin(r, "<the mode|which value comes up most often>")
    short = spin(r, f"<And the {w}?|What's the {w}, then?|And what about the {w}?|Now the {w}?>")
    return q, emb, short


def _unique_mode(rng, lo, hi, n):
    """n values with one value that occurs more often than any other."""
    while True:
        m = rng.randint(lo, hi)
        k = rng.randint(2, 3)
        rest = [rng.randint(lo, hi) for _ in range(n - k)]
        xs = [m] * k + rest
        c = Counter(xs)
        top = max(c.values())
        if c[m] == top and list(c.values()).count(top) == 1:
            rng.shuffle(xs)
            return xs


def _ctx(rng, mode=False, n=None):
    tpl, var, lo, hi, unit, what = pick(rng, _STAT)
    n = n or rng.randint(5, 9)
    xs = _unique_mode(rng, lo, hi, n) if mode else [rng.randint(lo, hi) for _ in range(n)]
    return tpl, var, unit, what, xs


def _stat_sentence(r, tpl, xs, who):
    return spin(r, tpl.replace("{L}", said(xs, r)).replace("{who}", who))


def _stat_reply(r, kind, val, unit="", about=""):
    w = _STAT_WORD[kind]
    if val in ("1", "-1"):
        unit = unit[:-1]
    out = says(r, f"<The|So the> {w} is {about}{val}{unit}.", f"<It's|That's> {about}{val}.",
               f"<That gives|I get> {an(w)} {w} of {about}{val}.", f"{cap(about)}{val}{unit}<.| is the {w}.>",
               f"<Working it out, the|The> {w} comes to {about}{val}.")
    return [x.replace(" a average", " an average") for x in out]



def _stat_problem(rng, kind, tpl, var, unit, what, xs, follow_kinds, extra_follow=()):
    who = people(rng, 1)[0]
    data = f"let {var} = [{nums(xs)}]\n"
    prog, expect, val, ab = _stat(kind, var, xs, rng)

    def make(r):
        q, emb, _ = _stat_q(r, kind)
        if r.random() < 0.2:
            w = _STAT_WORD[kind]
            return spin(r, f"<What is the {w} of {said(xs, r)}?|Find the {w} of {said(xs, r)}.|Work out the {w} of these: {said(xs, r)}.>")
        return compose(r, [_stat_sentence(r, tpl, xs, who)], q, emb)

    def fol(k2):
        def f(r2):
            p2, e2, v2, ab2 = _stat(k2, var, xs, r2)
            return Problem(ask=[_stat_q(r2, k2)[2] for _ in range(3)], program=data + p2, expect=e2,
                           say=_stat_reply(r2, k2, v2, unit, ab2))
        return f

    return Problem(ask=asks(rng, 3, make), program=data + prog, expect=expect, say=_stat_reply(rng, kind, val, unit, ab),
                   follow=[fol(k) for k in follow_kinds] + list(extra_follow))


def _add_value(var, xs, unit, kind, lo, hi):
    """A follow-up: one more value comes in; the summary again."""
    def f(r2):
        x = r2.randint(lo, hi)
        ys = xs + [x]
        p2, e2, v2, ab2 = _stat(kind, var, ys, r2)
        w = _STAT_WORD[kind]
        return Problem(ask=says(r2, f"<And if|What if> <we add|I add|there's one more value,> {x}<?|, what's the {w} then?>",
                                f"Add {x} to the list. <What's the {w} now?|What is the {w} then?>"),
                       program=f"let {var} = [{nums(ys)}]\n{p2}", expect=e2,
                       say=says(r2, f"<Then|With {x} added,> the {w} is {ab2}{v2}.", f"<It becomes|It's now> {ab2}{v2}."))
    return f


def _bounds(var):
    for tpl, v, lo, hi, unit, what in _STAT:
        if v == var:
            return lo, hi
    return 0, 10


@family("statistics", 3)
def median_of_list(rng):
    tpl, var, unit, what, xs = _ctx(rng, n=pick(rng, [5, 6, 7, 8, 9]))
    lo, hi = _bounds(var)
    return _stat_problem(rng, "median", tpl, var, unit, what, xs, ["mean", "range"], [_add_value(var, xs, unit, "median", lo, hi)])


@family("statistics", 2)
def mode_of_list(rng):
    tpl, var, unit, what, xs = _ctx(rng, mode=True, n=rng.randint(6, 10))
    c = Counter(xs)
    m = max(c, key=c.get)

    def times(r2):
        return Problem(ask=says(r2, "<How many times does it come up?|How often does it appear?|And how many times is that?>"),
                       program=f"let {var} = [{nums(xs)}]\nanswer max(values(tally({var})))", expect=str(c[m]),
                       say=says(r2, f"<It comes up|It appears> {c[m]} times.", f"{c[m]} times."))

    return _stat_problem(rng, "mode", tpl, var, unit, what, xs, ["median", "mean"], [times])


@family("statistics", 2)
def range_of_list(rng):
    tpl, var, unit, what, xs = _ctx(rng)
    lo, hi = _bounds(var)
    return _stat_problem(rng, "range", tpl, var, unit, what, xs, ["mean", "median"], [_add_value(var, xs, unit, "range", lo, hi)])


@family("statistics", 2)
def variance_of_list(rng):
    tpl, var, unit, what, xs = _ctx(rng, n=rng.randint(4, 7))
    return _stat_problem(rng, "variance", tpl, var, "", what, xs, ["mean", "range"])


@family("statistics", 2)
def mean_median_range(rng):
    tpl, var, unit, what, xs = _ctx(rng, n=rng.randint(5, 8))
    who = people(rng, 1)[0]
    n = len(xs)
    me, mv, ab = rounded(f"mean({var})", F(sum(xs), n))
    med = _median(xs)
    mexpr = "get(ordered, (n + 1) div 2)" if n % 2 else "(get(ordered, n div 2) + get(ordered, n div 2 + 1)) / 2"
    data = f"let {var} = [{nums(xs)}]\n"
    prog = data + f"let ordered = sort({var})\nlet n = length(ordered)\nanswer (mean: {me}, median: {mexpr}, range: max({var}) - min({var}))"
    expect = f"(mean: {vnum(mv)}, median: {vnum(med)}, range: {vnum(max(xs) - min(xs))})"

    def make(r):
        trio = r.choice(["the mean, median and range", "the mean, the median and the range", "the average, the median and the range"])
        q = spin(r, f"<What are {trio}?|Can you give me {trio}?|I'd like {trio}, please.|What are {trio}, please?>")
        emb = trio
        if r.random() < 0.2:
            return spin(r, f"<Give me|Work out|Find> {trio} of {said(xs, r)}.")
        return compose(r, [_stat_sentence(r, tpl, xs, who)], q, emb)

    def add_one(r2):
        lo, hi = _bounds(var)
        x = r2.randint(lo, hi)
        ys = xs + [x]
        p2, e2, v2, ab2 = _stat("mean", var, ys)
        return Problem(ask=says(r2, f"<And if|What if> <we add|I add|there's another value of> {x}, what's the <mean|average> then?",
                                f"<Add|Throw in> {x}. <What's the new mean?|What's the average now?>"),
                       program=f"let {var} = [{nums(ys)}]\n{p2}", expect=e2,
                       say=says(r2, f"<Then the mean is|The new average is> {ab2}{v2}.", f"{cap(ab2)}{v2}<.|, then.>"))

    def mode_q(r2):
        c = Counter(xs)
        top = max(c.values())
        modes = sorted(k for k, v in c.items() if v == top)
        prog2 = data + f"let counts = tally({var})\nanswer [value for value in keys(counts) where get(counts, value) = max(values(counts))]"
        if top == 1:
            sy = says(r2, "Every value comes up once, so there's no single mode.", "Each value appears just once: no mode.")
        elif len(modes) == 1:
            sy = says(r2, f"<The mode is|It's> {vnum(modes[0])}.", f"{vnum(modes[0])} comes up most often.")
        else:
            sy = says(r2, f"<There's a tie:|It has more than one mode:> {and_list([vnum(m) for m in modes])}.",
                      f"{and_list([vnum(m) for m in modes])} come up most often.")
        return Problem(ask=says(r2, "<And the mode?|Is there a mode?|Which value comes up most often?>"), program=prog2,
                       expect=vlist(modes), say=sy)

    return Problem(ask=asks(rng, 3, make), program=prog, expect=expect,
                   say=says(rng, f"The mean is {ab}{vnum(mv)}, the median {vnum(med)} and the range {vnum(max(xs) - min(xs))}.",
                            f"<Mean|Average> {ab}{vnum(mv)}, median {vnum(med)}, range {vnum(max(xs) - min(xs))}.",
                            f"<I get|That gives> a mean of {ab}{vnum(mv)}, a median of {vnum(med)} and a range of {vnum(max(xs) - min(xs))}."),
                   follow=[add_one, mode_q])


@family("statistics", 2)
def mean_after_change(rng):
    tpl, var, unit, what, xs = _ctx(rng, n=rng.randint(5, 8))
    lo, hi = _bounds(var)
    who = people(rng, 1)[0]
    how = pick(rng, ["drop_low", "drop_high", "add"])
    x = rng.randint(lo, hi)
    data = f"let {var} = [{nums(xs)}]\n"
    if how == "drop_low":
        val = F(sum(xs) - min(xs), len(xs) - 1)
        e, v, ab = rounded(f"(sum({var}) - min({var})) / (length({var}) - 1)", val)
        qs = ["<If|Say> the lowest <one|value> is <dropped|left out>, what's the <mean|average> of the rest?",
              "What's the <mean|average> without the lowest <one|value>?"]
        emb = "the <mean|average> once the lowest value is left out"
    elif how == "drop_high":
        val = F(sum(xs) - max(xs), len(xs) - 1)
        e, v, ab = rounded(f"(sum({var}) - max({var})) / (length({var}) - 1)", val)
        qs = ["<If|Say> the highest <one|value> is <dropped|left out>, what's the <mean|average> of the rest?",
              "What's the <mean|average> without the highest <one|value>?"]
        emb = "the <mean|average> once the highest value is left out"
    else:
        val = F(sum(xs) + x, len(xs) + 1)
        e, v, ab = rounded(f"(sum({var}) + {x}) / (length({var}) + 1)", val)
        qs = [f"<If|Say> <one more value|another value> of {x} is added, what's the new <mean|average>?",
              f"What's the <mean|average> with {x} added?"]
        emb = f"the new <mean|average> once {x} is added"

    def make(r):
        if r.random() < 0.3 and how == "add":
            return spin(r, f"<The values are|My numbers are|I have> {said(xs, r)}. <What's the mean if I add {x}?|Add {x}: what's the average now?>")
        return compose(r, [_stat_sentence(r, tpl, xs, who)], spin(r, pick(r, qs)), spin(r, emb))

    def before(r2):
        p2, e2, v2, ab2 = _stat("mean", var, xs)
        return Problem(ask=says(r2, "<And what was it before?|What was the mean before that?|And the original average?>"),
                       program=data + p2, expect=e2, say=says(r2, f"<Before, it was|The original mean was> {ab2}{v2}.", f"{cap(ab2)}{v2}."))

    def median_too(r2):
        ys = sorted(xs)
        ys = ys[1:] if how == "drop_low" else ys[:-1] if how == "drop_high" else xs + [x]
        v2 = vnum(_median(ys))
        if how == "add":
            p2 = f"let more = {var} + [{x}]\n" + _median_prog("more", len(ys), r2)
        else:
            keep = "i > 1" if how == "drop_low" else "i < length(ordered)"
            m = len(ys)
            p2 = (f"let ordered = sort({var})\nlet rest = [get(ordered, i) for i in 1..length(ordered) where {keep}]\n"
                  "let n = length(rest)\n"
                  + ("answer get(rest, (n + 1) div 2)" if m % 2 else "answer (get(rest, n div 2) + get(rest, n div 2 + 1)) / 2"))
        e2 = v2
        return Problem(ask=says(r2, "<And the median of those?|What's the median then?|And the new median?>"),
                       program=data + p2, expect=e2,
                       say=says(r2, f"<The median is|Then the median is> {v2}.", f"{v2}<.| is the median.>"))

    return Problem(ask=asks(rng, 3, make), program=data + f"answer {e}", expect=vnum(v),
                   say=says(rng, f"<The|Then the> <mean|average> is {ab}{vnum(v)}{unit}.", f"<It comes to|It's> {ab}{vnum(v)}.",
                            f"{cap(ab)}{vnum(v)}<.|, then.>", f"<That gives|I get> {ab}{vnum(v)}."),
                   follow=[before, median_too])


_PARTS = ["homework", "the quiz average", "the midterm", "the project", "the final exam", "the lab work", "the essay", "the presentation"]


def _weights(rng, k):
    while True:
        ws = [5 * rng.randint(2, 10) for _ in range(k - 1)]
        if sum(ws) <= 90:
            return ws + [100 - sum(ws)]


@family("statistics", 2)
def weighted_grade(rng):
    k = rng.randint(3, 4)
    parts = rng.sample(_PARTS, k)
    if "the final exam" in parts:
        parts.remove("the final exam")
        parts.append("the final exam")
    ws = _weights(rng, k)
    sc = [rng.randint(55, 100) for _ in range(k)]
    who = people(rng, 1)[0]
    ids = [ident(p.replace("the ", "")) for p in parts]
    expr = " + ".join(f"{i} * {w}%" for i, w in zip(ids, ws))
    lets = "".join(f"let {i} = {s}\n" for i, s in zip(ids, sc))
    v = sum(F(s * w, 100) for s, w in zip(sc, ws))

    def facts(r, skip_last=False):
        items = list(zip(parts, ws, sc))
        out = []
        for p, w, s in (items[:-1] if skip_last else items):
            out.append(spin(r, f"<{p} counts {w}% and {who} got {s}|{who} got {s} on {p}, which counts {w}%|{p} is worth {w}%, and {who} scored {s}>"))
        return out

    def make(r):
        fs = facts(r)
        q = spin(r, f"<What is|What's> {who}'s <overall grade|weighted average|final mark>?")
        return compose(r, fs, q, spin(r, f"{who}'s <overall grade|weighted average>"))

    last_p, last_w, last_s = parts[-1], ws[-1], sc[-1]
    li = ids[-1]

    def need(r2):
        rest = sum(F(s * w, 100) for s, w in zip(sc[:-1], ws[:-1]))
        ok = [t for t in range(int(v) + 1, int(v) + 10) if (t - rest) * 100 / last_w <= 100]
        tgt = pick(r2, ok) if ok else int(v) + 1
        x = (tgt - rest) * 100 / last_w
        e2 = " + ".join(f"{i} * {w}%" for i, w in zip(ids[:-1], ws[:-1]))
        return Problem(ask=says(r2, f"<What would|What score would> {who} need on {last_p} to get {tgt} overall?",
                                f"<And|OK, and> to finish with {tgt}, what's needed on {last_p}?"),
                       program="".join(f"let {i} = {s}\n" for i, s in zip(ids[:-1], sc[:-1])) + f"symbol {li}\nanswer solve {e2} + {li} * {last_w}% = {tgt} for {li}",
                       expect=f"{li} = {vnum(x)}",
                       say=says(r2, f"<{who} would need|It would take> {vnum(x)} on {last_p}.", f"{vnum(x)}<.| on {last_p}.>")
                       if x <= 100 else says(r2, f"{who} would need {vnum(x)}, which is more than full marks, so it can't be done.",
                                             f"It would take {vnum(x)}, so that's out of reach."))

    def change(r2):
        j = r2.randrange(k)
        s2 = min(100, sc[j] + r2.randint(3, 15))
        v2 = v + F((s2 - sc[j]) * ws[j], 100)
        return Problem(ask=says(r2, f"<And if|What if> {who} <had got|got> {s2} on {parts[j]}<?| instead?>"),
                       program=lets.replace(f"let {ids[j]} = {sc[j]}\n", f"let {ids[j]} = {s2}\n") + f"answer {expr}", expect=vnum(v2),
                       say=says(r2, f"<Then|In that case> the overall grade is {vnum(v2)}.", f"{vnum(v2)}<.| overall.>"))

    return Problem(ask=asks(rng, 3, make), program=lets + f"answer {expr}", expect=vnum(v),
                   say=says(rng, f"<{who}'s|The> <overall grade|weighted average> is {vnum(v)}.", f"<It comes to|That's> {vnum(v)}.",
                            f"{vnum(v)} overall.", f"{who} ends up with {vnum(v)}."),
                   follow=[need, change],
                   clarify=(compose(rng, facts(rng, True) + [spin(rng, f"<{last_p} counts {last_w}%|{last_p} is worth {last_w}%>")],
                                    f"What is {who}'s overall grade?", f"{who}'s overall grade"),
                            f"What did {who} get on {last_p}?", spin(rng, f"<{last_s}.|{who} got {last_s}.|{last_s} on that one.>")))


_FREQ = [("goals", "goal", "games", "game", "our team scored", "in", "the average number of goals per game"),
         ("children", "child", "families", "family", "", "have", "the average number of children per family"),
         ("pets", "pet", "students", "student", "", "have", "the average number of pets per student"),
         ("cars", "car", "households", "household", "", "own", "the average number of cars per household"),
         ("siblings", "sibling", "pupils", "pupil", "", "have", "the mean number of siblings per pupil")]


@family("statistics", 2)
def frequency_mean(rng):
    things, thing, units, unit1, lead, verb, what = pick(rng, _FREQ)
    vals = list(range(0, rng.randint(3, 5)))
    fr = {x: rng.randint(1, 12) for x in vals}
    var = ident(units)
    total = sum(fr.values())
    mean = F(sum(x * f for x, f in fr.items()), total)
    e, v, ab = rounded(f"sum([k * get({var}, k) for k in keys({var})]) / sum(values({var}))", mean)
    data = f"let {var} = {{{', '.join(f'{x}: {f}' for x, f in fr.items())}}}\n"

    def piece(r, x, f):
        tw = thing if x == 1 else things
        uw = unit1 if f == 1 else units
        if verb == "in":
            return spin(r, f"<{x} {tw} in {f} {uw}|{f} {uw} with {x} {tw}>")
        v_ = verb if f != 1 else {"have": "has", "own": "owns"}[verb]
        return spin(r, f"<{f} {uw} {v_} {x} {tw}|{f} of the {units} {verb} {x} {tw}>") if f != 1 else f"{f} {uw} {v_} {x} {tw}"

    def make(r):
        items = [piece(r, x, f) for x, f in fr.items()]
        if r.random() < 0.5:
            items.reverse()
        fact = ((lead if lead else spin(r, "<in a survey,|in our group,|>")) + " " + and_list(items)).strip()
        if r.random() < 0.25:
            head = spin(r, f"<{cap(things)}|Number of {things}> and how many {units}:")
            lines = "\n".join(f"{x}: {f}" for x, f in fr.items())
            return spin(r, f"<What is|What's|Work out> {what}?") + f" {head}\n{lines}"
        return compose(r, [fact], spin(r, f"<What is|What's> {what}?"), what)

    def n_units(r2):
        return Problem(ask=says(r2, f"<How many {units} is that in total?|And how many {units} altogether?>"),
                       program=data + f"answer sum(values({var}))", expect=str(total),
                       say=says(r2, f"<That's|There are> {total} {units}.", f"{total} {units}<.| in all.>"))

    def most_common(r2):
        top = max(fr.values())
        ks = [x for x, f in fr.items() if f == top]
        if len(ks) > 1:
            return n_units(r2)
        return Problem(ask=says(r2, f"<And what's the most common number of {things}?|Which number of {things} is most common?>"),
                       program=data + f"answer find k in keys({var}) highest get({var}, k)", expect=f"k = {ks[0]}",
                       say=says(r2, f"<The most common is|It's> {ks[0]}.", f"{ks[0]} {thing if ks[0] == 1 else things}, for {top} {unit1 if top == 1 else units}."))

    return Problem(ask=asks(rng, 3, make), program=data + f"answer {e}", expect=vnum(v),
                   say=says(rng, f"<The|So the> <average|mean> is {ab}{vnum(v)} {things} per {unit1}.", f"<It's|That's> {ab}{vnum(v)}.",
                            f"{cap(ab)}{vnum(v)} {things} per {unit1}.", f"<I get|That gives> {ab}{vnum(v)}."),
                   follow=[n_units, most_common])


@family("statistics", 2)
def score_needed(rng):
    who = people(rng, 1)[0]
    k = rng.randint(2, 5)
    while True:
        sc = [rng.randint(60, 98) for _ in range(k)]
        need = rng.randint(55, 100)
        if (sum(sc) + need) % (k + 1) == 0:
            break
    tgt = (sum(sc) + need) // (k + 1)
    what = pick(rng, ["test", "quiz", "exam"])
    whats = {"test": "tests", "quiz": "quizzes", "exam": "exams"}[what]
    data = f"let scores = [{nums(sc)}]\nsymbol last_{what}\n"

    def prog_for(t):
        return data + f"answer solve (sum(scores) + last_{what}) / (length(scores) + 1) = {t} for last_{what}"

    def make(r):
        f1 = spin(r, f"<{who} has scored {said(sc, r)} on the {whats} so far|{who}'s {what} scores so far are {said(sc, r)}|so far {who} has got {said(sc, r)} on the {whats}>")
        f2 = spin(r, f"<there is one {what} left|one more {what} is coming|there's one last {what} to go>")
        q = spin(r, f"<What does {who} need on the last {what}|What score does {who} need on the last one> <to average|for an average of> {tgt}?")
        emb = spin(r, f"<what {who} needs on the last {what} to average {tgt}|the score {who} needs on the last {what} for an average of {tgt}>")
        return compose(r, [f1, f2], q, emb)

    def other_target(r2):
        t2 = tgt + pick(r2, [-3, -2, 2, 3])
        n2 = t2 * (k + 1) - sum(sc)
        return Problem(ask=says(r2, f"<And for an average of|What about an average of> {t2}?", f"And to average {t2}?"),
                       program=prog_for(t2), expect=f"last_{what} = {n2}",
                       say=says(r2, f"<Then|For that> {who} would need {n2}.", f"{n2}<.| on the last one.>")
                       if 0 <= n2 <= 100 else says(r2, f"That would take {n2}, which isn't possible.", f"{n2}, so it can't be done."))

    def got(r2):
        g = max(0, min(100, need + pick(r2, [-6, -4, 3, 5])))
        e, v, ab = rounded(f"(sum(scores) + {g}) / (length(scores) + 1)", F(sum(sc) + g, k + 1))
        return Problem(ask=says(r2, f"<And if|What if> {who} <gets|scores> {g} on it, what's the average?",
                                f"Say {who} gets {g}. What's the <average|mean> then?"),
                       program=f"let scores = [{nums(sc)}]\nanswer {e}", expect=vnum(v),
                       say=says(r2, f"<Then the|The> average is {ab}{vnum(v)}.", f"{cap(ab)}{vnum(v)}."))

    return Problem(ask=asks(rng, 3, make), program=prog_for(tgt), expect=f"last_{what} = {need}",
                   say=says(rng, f"{who} needs <{need}|at least {need}> on the last {what}.", f"<It takes|That needs> {need}.",
                            f"{need}<.| on the last one.>", f"<The answer is|I get> {need}."),
                   follow=[other_target, got])


_MEAN_OF = [("test scores", "scores", 50, 100), ("numbers", "numbers", 2, 40), ("bags of flour", "bags", 8, 30),
            ("players' points", "points", 4, 30), ("daily step counts in hundreds", "steps", 20, 120),
            ("customers' bills in dollars", "bills", 10, 80)]


@family("statistics", 2)
def missing_value(rng):
    what, var, lo, hi = pick(rng, _MEAN_OF)
    n = rng.randint(4, 7)
    while True:
        xs = [rng.randint(lo, hi) for _ in range(n)]
        if sum(xs) % n == 0:
            break
    m = sum(xs) // n
    known, miss = xs[:-1], xs[-1]

    def make(r):
        f1 = spin(r, f"<the mean of {n} {what} is {m}|{n} {what} have an average of {m}|the average of {n} {what} is {m}>")
        f2 = spin(r, f"<{len(known) == 1 and 'one' or 'all but one'} of them are {said(known, r)}|all but one of them are {said(known, r)}|the known ones are {said(known, r)}>")
        q = spin(r, "<What is the missing one?|What's the last one?|What is the one that's missing?>")
        return compose(r, [f1, f2], q, "the missing one")

    prog = f"symbol missing\nanswer solve ({' + '.join(map(str, known))} + missing) / {n} = {m} for missing"

    def other_mean(r2):
        m2 = m + pick(r2, [-2, -1, 1, 2, 3])
        x2 = m2 * n - sum(known)
        return Problem(ask=says(r2, f"<And if the mean were|What if the average is> {m2}<?| instead?>"),
                       program=prog.replace(f"= {m} for", f"= {m2} for"), expect=f"missing = {x2}",
                       say=says(r2, f"<Then the missing one is|Then it's> {x2}.", f"{x2}."))

    def total(r2):
        return Problem(ask=says(r2, f"<And what do all {n} add up to?|What's the total of all {n}?>"),
                       program=f"answer {n} * {m}", expect=str(n * m),
                       say=says(r2, f"<They add up to|The total is> {n * m}.", f"{n * m}."))

    return Problem(ask=asks(rng, 3, make), program=prog, expect=f"missing = {miss}",
                   say=says(rng, f"<The missing one is|The last one is> {miss}.", f"<It's|That's> {miss}.", f"{miss}<.|, to make the mean {m}.>",
                            f"<It has to be|It must be> {miss}."),
                   follow=[other_mean, total])


@family("statistics", 2)
def mean_after_correction(rng):
    what, var, lo, hi = pick(rng, _MEAN_OF[:3] + _MEAN_OF[4:])
    n = rng.randint(5, 30)
    m = rng.randint(lo + 3, hi - 3)
    wrong = rng.randint(lo, hi)
    right = rng.randint(lo, hi)
    while right == wrong:
        right = rng.randint(lo, hi)
    new = F(n * m - wrong + right, n)
    e, v, ab = rounded(f"(n * mean - wrong + right) / n", new)
    prog = f"let n = {n}\nlet mean = {m}\nlet wrong = {wrong}\nlet right = {right}\nanswer {e}"

    def make(r):
        f1 = spin(r, f"<the mean of {n} {what} is {m}|{n} {what} have a mean of {m}|the average of {n} {what} came out at {m}>")
        f2 = spin(r, f"<one of them was entered as {wrong} but should be {right}|a value of {wrong} was a mistake and should have been {right}|one {wrong} should really be {right}>")
        q = spin(r, "<What is the correct mean?|What's the right average?|What is the mean once it's fixed?>")
        return compose(r, [f1, f2], q, "the correct mean")

    def removed(r2):
        e2, v2, ab2 = rounded("(n * mean - wrong) / (n - 1)", F(n * m - wrong, n - 1))
        return Problem(ask=says(r2, f"<And if the {wrong} is just removed instead?|What if we drop the wrong value instead of fixing it?>"),
                       program=f"let n = {n}\nlet mean = {m}\nlet wrong = {wrong}\nanswer {e2}", expect=vnum(v2),
                       say=says(r2, f"<Then the mean is|Without it the mean is> {ab2}{vnum(v2)}.", f"{cap(ab2)}{vnum(v2)}."))

    def total(r2):
        t = n * m - wrong + right
        return Problem(ask=says(r2, "<And the correct total?|What's the corrected total, then?>"),
                       program=f"let n = {n}\nlet mean = {m}\nanswer n * mean - {wrong} + {right}", expect=str(t),
                       say=says(r2, f"<The total is|It's> {t}.", f"{t}."))

    return Problem(ask=asks(rng, 3, make), program=prog, expect=vnum(v),
                   say=says(rng, f"<The correct|The right> <mean|average> is {ab}{vnum(v)}.", f"<It's|That makes it> {ab}{vnum(v)}.",
                            f"{cap(ab)}{vnum(v)}<.|, not {m}.>", f"<Fixed, the mean is|Corrected, it's> {ab}{vnum(v)}."),
                   follow=[removed, total])


_TEAMS = [("red", "blue"), ("lions", "tigers"), ("north", "south"), ("green", "gold"), ("hawks", "owls"), ("morning", "evening")]
_TEAM_WHAT = [("scored", "points in each game", "points"), ("sold", "tickets each day", "tickets"),
              ("collected", "cans each week", "cans"), ("ran", "laps in each session", "laps")]


@family("statistics", 2)
def compare_two_groups(rng):
    t1, t2 = pick(rng, _TEAMS)
    verb, per, unit = pick(rng, _TEAM_WHAT)
    group = pick(rng, ["team", "group", "class"])
    while True:
        a = [rng.randint(3, 40) for _ in range(rng.randint(3, 6))]
        b = [rng.randint(3, 40) for _ in range(rng.randint(3, 6))]
        ea, va, aba = rounded(f"mean({t1})", F(sum(a), len(a)))
        eb, vb, abb = rounded(f"mean({t2})", F(sum(b), len(b)))
        if va != vb:
            break
    hi_n, hi_v, lo_n, lo_v = (t1, va, t2, vb) if va > vb else (t2, vb, t1, va)
    data = f"let {t1} = [{nums(a)}]\nlet {t2} = [{nums(b)}]\n"
    prog = data + f"answer ({t1}: {ea}, {t2}: {eb})"

    def make(r):
        groups = {"class": "classes"}.get(group, group + "s")
        fa = spin(r, f"<the {t1} {group} {verb} {said(a, r)} {unit}|the {t1} {group}'s {unit} were {said(a, r)}>")
        fb = spin(r, f"<the {t2} {group} {verb} {said(b, r)} {unit}|the {t2} {group}'s {unit} were {said(b, r)}>")
        fs = [fa, fb] if r.random() < 0.6 else [fb, fa]
        intro = spin(r, f"<we're comparing two {groups}|I'm comparing two {groups}|two {groups} are being compared>")
        q = spin(r, f"<Which {group} has the higher average?|Which has the better average, the {t1} {group} or the {t2} {group}?|Whose average is higher?>")
        return compose(r, [intro] + fs, q, spin(r, f"which {group} has the higher average"))

    def by_how_much(r2):
        d = F(sum(a), len(a)) - F(sum(b), len(b))
        e2, v2, ab2 = rounded(f"abs(mean({t1}) - mean({t2}))", abs(d))
        return Problem(ask=says(r2, "<By how much?|How big is the gap?|And by how much is it higher?>"), program=data + f"answer {e2}",
                       expect=vnum(v2), say=says(r2, f"<By|It's higher by> {ab2}{vnum(v2)}.", f"{cap(ab2)}{vnum(v2)} {unit}."))

    def totals(r2):
        return Problem(ask=says(r2, "<And which has the bigger total?|What about the totals?|And the totals?>"),
                       program=data + f"answer ({t1}: sum({t1}), {t2}: sum({t2}))", expect=f"({t1}: {sum(a)}, {t2}: {sum(b)})",
                       say=says(r2, f"{cap(t1)} {verb} {sum(a)} in all and {t2} {sum(b)}.", f"<Totals:|The totals are> {t1} {sum(a)}, {t2} {sum(b)}."))

    return Problem(ask=asks(rng, 3, make), program=prog, expect=f"({t1}: {vnum(va)}, {t2}: {vnum(vb)})",
                   say=says(rng, f"<The|It's the> {hi_n} {group}<, with| at> {vnum(hi_v)} against {vnum(lo_v)}.",
                            f"{cap(hi_n)}<: | has the higher average, >{vnum(hi_v)} to {vnum(lo_v)}.",
                            f"{cap(hi_n)} averages {vnum(hi_v)} and {lo_n} {vnum(lo_v)}, so {hi_n} is higher."),
                   follow=[by_how_much, totals])


@family("statistics", 2)
def share_above(rng):
    tpl, var, unit, what, xs = _ctx(rng, n=rng.randint(5, 10))
    who = people(rng, 1)[0]
    s = sorted(set(xs))
    t = pick(rng, s[:-1]) if len(s) > 1 else s[0] - 1
    c = sum(1 for x in xs if x > t)
    e, v, ab = rounded(f"(count x in {var} where x > {t}) / length({var}) * 100", F(c * 100, len(xs)), 1)
    data = f"let {var} = [{nums(xs)}]\n"

    def make(r):
        q = spin(r, f"<What percentage of the values|What percent of those numbers|What share of the values, as a percentage,> <are above|are more than|are over> {t}?")
        emb = spin(r, f"<what percentage of the values are above {t}|what percent of those numbers are over {t}>")
        return compose(r, [_stat_sentence(r, tpl, xs, who)], q, emb)

    def how_many(r2):
        return Problem(ask=says(r2, "<How many is that?|And how many values is that?|So how many are above it?>"),
                       program=data + f"answer count x in {var} where x > {t}", expect=str(c),
                       say=says(r2, f"<That's|It's> {c} of them.", f"{c}<.| of the values.>"))

    def at_most(r2):
        e2, v2, ab2 = rounded(f"(count x in {var} where x <= {t}) / length({var}) * 100", F((len(xs) - c) * 100, len(xs)), 1)
        return Problem(ask=says(r2, f"<And what percentage are {t} or less?|What percent are at most {t}?>"), program=data + f"answer {e2}",
                       expect=vnum(v2), say=says(r2, f"<That's|It's> {ab2}{vnum(v2)}%.", f"{cap(ab2)}{vnum(v2)}%."))

    return Problem(ask=asks(rng, 3, make), program=data + f"answer {e}", expect=vnum(v),
                   say=says(rng, f"<That's|It's> {ab}{vnum(v)}%.", f"{cap(ab)}{vnum(v)}% of them are above {t}.",
                            f"<Of the values,|Of these,> {ab}{vnum(v)}% are above {t}.", f"<I get|The share is> {ab}{vnum(v)}%."),
                   follow=[how_many, at_most])


_DAILY = [("the cafe's coffee sales each day, oldest first, were {L}", "sales"),
          ("the daily high temperatures, in order, were {L}", "temps"),
          ("the number of visitors each day, in order, was {L}", "visitors"),
          ("{who}'s daily step counts in hundreds, oldest first, were {L}", "steps"),
          ("the website's sign-ups each day, in order, were {L}", "signups")]


@family("statistics", 2)
def moving_average(rng):
    tpl, var = pick(rng, _DAILY)
    who = people(rng, 1)[0]
    lo, hi = (-4, 22) if var == "temps" else (20, 140)
    xs = [rng.randint(lo, hi) for _ in range(rng.randint(5, 8))]
    data = f"let {var} = [{nums(xs)}]\n"
    mode = pick(rng, ["list", "last", "last"])
    w = 3 if mode == "list" else pick(rng, [3, 3, 4])
    n = len(xs)
    if mode == "list":
        vals = [dec(F(xs[i - 2] + xs[i - 1] + xs[i], 3), 1) for i in range(2, n)]
        prog = data + f"answer [round(sum([get({var}, j) for j in i - 3 + 1..i]) / 3, 1) for i in 3..length({var})]"
        expect = "[" + ", ".join(vnum(x) for x in vals) + "]"
        sv = said(vals)
    else:
        e, v, ab = rounded(f"sum([get({var}, i) for i in n - {w} + 1..n]) / {w}", F(sum(xs[-w:]), w))
        prog = data + f"let n = length({var})\nanswer {e}"
        expect = vnum(v)

    def make(r):
        fact = spin(r, tpl.replace("{L}", said(xs, r)).replace("{who}", who))
        if mode == "list":
            q = spin(r, "<What is the 3-day moving average for each day from the third on?|What are the 3-day moving averages, to 1 decimal place?|Give me the 3-day moving average, rounded to 1 decimal.>")
            q = q if "1 decimal" in q else q.replace("?", ", to 1 decimal place?")
            emb = "the 3-day moving averages to 1 decimal place"
        else:
            q = spin(r, f"<What is the average of the last {w} days?|What's the mean over the last {w} days?|What did the last {w} days average?>")
            emb = f"the average of the last {w} days"
        return compose(r, [fact], q, emb)

    def last_mean(r2):
        k = pick(r2, [3, 4, 5]) if mode == "list" else (w + 1 if w + 1 <= n else w - 1)
        e2, v2, ab2 = rounded(f"sum([get({var}, i) for i in n - {k} + 1..n]) / {k}", F(sum(xs[-k:]), k))
        return Problem(ask=says(r2, f"<And the average of the last {k} days?|What about the last {k} days?|And over the last {k} days?>"),
                       program=data + f"let n = length({var})\nanswer {e2}", expect=vnum(v2),
                       say=says(r2, f"<That's|It's> {ab2}{vnum(v2)}.", f"{cap(ab2)}{vnum(v2)} over the last {k} days."))

    def all_mean(r2):
        p2, e2, v2, ab2 = _stat("mean", var, xs)
        return Problem(ask=says(r2, "<And the average of all of them?|What's the overall average?|And for the whole period?>"),
                       program=data + p2, expect=e2, say=says(r2, f"<Overall it's|The overall average is> {ab2}{v2}.", f"{cap(ab2)}{v2}."))

    if mode == "list":
        sy = says(rng, f"<The moving averages are|They are> {sv}.", f"{cap(sv)}.", f"<In order:|From the third day on:> {sv}.")
    else:
        sy = says(rng, f"<The|So the> average of the last {w} days is {ab}{vnum(v)}.", f"<It's|That's> {ab}{vnum(v)}.",
                  f"{cap(ab)}{vnum(v)}.", f"<I get|That comes to> {ab}{vnum(v)}.")
    return Problem(ask=asks(rng, 3, make), program=prog, expect=expect, say=sy, follow=[last_mean, all_mean])


_TOTALS = [("students", "test score", "scores"), ("boxes", "weight in kilos", "kilos"), ("runners", "finishing time in minutes", "minutes"),
           ("shops", "daily takings in pounds", "pounds"), ("players", "season score", "points"), ("families", "monthly bill in euros", "euros")]



@family("statistics", 2)
def total_from_mean(rng):
    who, what, unit = pick(rng, _TOTALS)
    n = rng.randint(4, 40)
    m = pick(rng, [rng.randint(5, 95), F(rng.randint(50, 950), 10)])
    tot = n * m

    def make(r):
        f1 = spin(r, f"<the average {what} of {n} {who} is {vnum(m)}|{n} {who} have an average {what} of {vnum(m)}|across {n} {who}, the mean {what} is {vnum(m)}>")
        q = spin(r, f"<What is the total?|What do they add up to?|What's the sum of all {n}?>")
        return compose(r, [f1], q, spin(r, "<the total|what they add up to>"))

    prog = f"let n = {n}\nlet mean = {vnum(m)}\nanswer n * mean"

    def new_one(r2):
        x = r2.randint(int(m * F(1, 2)) + 1, int(m * F(3, 2)) + 2)
        e, v, ab = rounded(f"(n * mean + {x}) / (n + 1)", F(tot + x, n + 1))
        return Problem(ask=says(r2, f"<And if one more|What if another one> comes in at {x}, what's the new average?",
                                f"Add one more with {x}. <What's the average now?|New mean?>"),
                       program=f"let n = {n}\nlet mean = {vnum(m)}\nanswer {e}", expect=vnum(v),
                       say=says(r2, f"<The new average is|Then it's> {ab}{vnum(v)}.", f"{cap(ab)}{vnum(v)}."))

    return Problem(ask=asks(rng, 3, make), program=prog, expect=vnum(tot),
                   say=says(rng, f"<The total is|They add up to> {vnum(tot)}.", f"<It's|That's> {vnum(tot)}.",
                            f"{vnum(tot)}<.| in all.>", f"{n} times {vnum(m)} is {vnum(tot)}."),
                   follow=[new_one])


# ================================================================================================= tables

class Tab:
    """A two-column table: what its rows are, its column names and the words that talk about it."""

    def __init__(self, var, key, col, keys, lo, hi, row, rows, vs, vp, base, unit, title):
        self.var, self.key, self.col, self.keys, self.lo, self.hi = var, key, col, keys, lo, hi
        self.row, self.rows, self.vs, self.vp, self.base, self.unit, self.title = row, rows, vs, vp, base, unit, title


_FRUITS = ["apples", "pears", "plums", "lemons", "mangoes", "peaches", "oranges", "limes", "kiwis", "cherries"]
_DISHES = ["pizza", "tacos", "sushi", "curry", "pasta", "burgers", "salad", "ramen", "falafel"]
_FLAVOURS = ["vanilla", "chocolate", "strawberry", "mint", "lemon", "mango", "coffee", "pistachio"]
_DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]

_TABS = [
    Tab("sales", "name", "sales", NAMES, 12, 95, "person", "people", "made", "made", "make", "sales",
        "<this month's sales figures by person|the sales each of us made this month|our sales numbers for the month>"),
    Tab("crates", "fruit", "crates", _FRUITS, 5, 60, "fruit", "fruits", "sold", "sold", "sell", "crates",
        "<the crates of fruit we sold this week|this week's fruit sales in crates|the crates sold at the market, by fruit>"),
    Tab("points", "player", "points", NAMES, 3, 45, "player", "players", "scored", "scored", "score", "points",
        "<the points each player scored|the points from last night's game|our players' points this season>"),
    Tab("visitors", "day", "visitors", _DAYS, 40, 320, "day", "days", "had", "had", "have", "visitors",
        "<the museum's visitor numbers by day|the visitors we had each day last week|the daily visitor counts at the pool>"),
    Tab("votes", "dish", "votes", _DISHES, 2, 40, "dish", "dishes", "got", "got", "get", "votes",
        "<the votes for the team dinner|the results of the lunch vote|the votes each dish got>"),
    Tab("books", "name", "books", NAMES, 1, 35, "person", "people", "read", "read", "read", "books",
        "<the numbers of books each of us read this year|our book club's reading totals|the books each member read>"),
    Tab("scoops", "flavour", "scoops", _FLAVOURS, 10, 130, "flavour", "flavours", "sold", "sold", "sell", "scoops",
        "<the scoops of ice cream sold today by flavour|today's ice cream sales in scoops|the scoops sold of each flavour>"),
]


def render(rng, header, rows, two=True):
    """Table lines in one of the layouts people paste: commas, colons, tabs, aligned columns, pipes or a list."""
    styles = ["comma", "tab", "aligned", "pipe"] + (["colon", "colon", "dash", "equals"] if two else ["at"])
    st = rng.choice(styles)
    head = rng.random() < 0.5 and st not in ("dash", "at", "equals")
    hdr = [h.capitalize() for h in header] if rng.random() < 0.5 else list(header)
    lines = ([hdr] if head else []) + [[str(c) for c in rw] for rw in rows]
    if st == "comma":
        out = [", ".join(l) for l in lines]
    elif st == "tab":
        out = ["\t".join(l) for l in lines]
    elif st == "pipe":
        out = [" | ".join(l) for l in lines]
    elif st == "colon":
        out = [f"{l[0]}: " + ", ".join(l[1:]) for l in lines]
    elif st == "dash":
        out = [f"- {l[0]}: " + ", ".join(l[1:]) for l in lines]
    elif st == "equals":
        out = [f"{l[0]} = " + ", ".join(l[1:]) for l in lines]
    elif st == "at":
        out = [f"{l[0]}: {l[1]} at {l[2]}" + (f", {', '.join(l[3:])}" if len(l) > 3 else "") for l in lines]
    else:
        widths = [max(len(l[i]) for l in lines) for i in range(len(lines[0]))]
        out = ["   ".join(c.ljust(widths[i]) if i == 0 else c.rjust(widths[i]) for i, c in enumerate(l)).rstrip() for l in lines]
    return "\n".join(out)


def _table_ask(rng, title, q, emb, table):
    """The sentence, then the table on its own lines."""
    form = rng.randrange(6)
    t = spin(rng, title)
    if form == 0:
        s = spin(rng, f"<Here are|These are|Below are> {t}. {q}")
    elif form == 1:
        s = spin(rng, f"<I have|I've got> {t}. {q}")
    elif form == 2:
        s = q
    elif form == 3:
        s = spin(rng, f"{q} <Here's the table:|This is the table:|The data:|Here it is:>")
    elif form == 4:
        s = spin(rng, f"<Can you work out|Could you tell me|Can you find> {emb}? <Here are|These are> {t}:")

    else:
        s = spin(rng, f"<Using|From> {t}, {low(q)}")
    return s + "\n" + table


def _map(var, m):
    return f"let {var} = {{" + ", ".join(f'"{k}": {vnum(v)}' for k, v in m.items()) + "}\n"


def _t2_q(r, kind, T: Tab, m, extra):
    """For one question about a two-column table: (question, clause, short follow-up, program after the data, expect,
    replies)."""
    v, b = T.var, ident(T.key)
    vals = list(m.values())
    if kind == "total":
        tot = sum(vals)
        return (spin(r, f"<How many {T.unit} is that in total?|What's the total number of {T.unit}?|What do the {T.col} add up to?|What's the total of the {T.col} column?>"),
                spin(r, f"<the total number of {T.unit}|the total of the {T.col} column>"),
                spin(r, f"<And the total?|What's the total, then?|And how many {T.unit} altogether?>"),
                f"answer sum(values({v}))", vnum(tot),
                says(r, f"<The total is|That's> {vnum(tot)} {T.unit}.", f"{vnum(tot)}<.| in total.| altogether.>",
                     f"<They add up to|It comes to> {vnum(tot)}.", f"<There are|I count> {vnum(tot)} {T.unit} in all."))
    if kind in ("most", "fewest"):
        k = max(m, key=m.get) if kind == "most" else min(m, key=m.get)
        word = "the most" if kind == "most" else "the fewest"
        hl = "highest" if kind == "most" else "lowest"
        return (spin(r, f"<Which {T.row} {T.vs} {word} {T.unit}?|Which {T.row} has the {hl} number of {T.unit}?|Which row has the {hl} {T.col}?>"),
                spin(r, f"which {T.row} {T.vs} {word} {T.unit}"),
                spin(r, f"<And which {T.row} {T.vs} {word}?|Which one {T.vs} {word}?|And {word}?>"),
                f"answer find {b} in keys({v}) {hl} get({v}, {b})", f'{b} = "{k}"',
                says(r, f"{k}, with {vnum(m[k])} {T.unit[:-1] if m[k] == 1 else T.unit}.", f"<It's|That's> {k}.", f"{k} {T.vs} {word}<.|: {vnum(m[k])}.>",
                     f"<The answer is|The {hl} is> {k}."))
    if kind == "average":
        e, x, ab = rounded(f"sum(values({v})) / length({v})", F(sum(vals), len(vals)))
        return (spin(r, f"<What's the average number of {T.unit} per {T.row}?|What is the mean of the {T.col} column?|On average, how many {T.unit} per {T.row}?>"),
                spin(r, f"<the average number of {T.unit} per {T.row}|the mean of the {T.col} column>"),
                spin(r, "<And the average?|What's the mean, then?|And on average?>"),
                f"answer {e}", vnum(x),
                says(r, f"<The average is|On average it's> {ab}{vnum(x)} {T.unit} per {T.row}.", f"<It's|That's> {ab}{vnum(x)}.",
                     f"{cap(ab)}{vnum(x)}<.| on average.>", f"<The mean is|I get> {ab}{vnum(x)}."))
    if kind in ("count_above", "which_above"):
        t = extra["t"]
        ks = [k for k in m if m[k] > t]
        if kind == "count_above":
            return (spin(r, f"<How many {T.rows} {T.vp} more than {t} {T.unit}?|How many rows have {T.col} above {t}?>"),
                    spin(r, f"how many {T.rows} {T.vp} more than {t} {T.unit}"),
                    spin(r, f"<And how many {T.rows} {T.vp} more than {t}?|How many are above {t}?|And how many over {t}?>"),
                    f"answer count {b} in keys({v}) where get({v}, {b}) > {t}", str(len(ks)),
                    says(r, f"<{len(ks)} of them|{len(ks)} {T.rows if len(ks) != 1 else T.row}>.", f"<It's|That's> {len(ks)}.",
                         f"{len(ks)} {T.vp if len(ks) != 1 else T.vs} more than {t}.", f"<I count|There are> {len(ks)}."))
        srt = sorted(ks, key=lambda s: (s.lower(), s))
        return (spin(r, f"<Which {T.rows} {T.vp} more than {t} {T.unit}?|Which rows have {T.col} above {t}?>"),
                spin(r, f"which {T.rows} {T.vp} more than {t} {T.unit}"),
                spin(r, f"<And which {T.rows} {T.vp} more than {t}?|Which ones are above {t}?|And which are over {t}?>"),
                f"answer [{b} for {b} in keys({v}) where get({v}, {b}) > {t}]", vlist(srt),
                says(r, f"<That's|Those are> {and_list(srt)}.", f"{and_list(srt)}.", f"<Above {t}:|Over {t}:> {and_list(srt)}."))
    if kind == "diff":
        a, c = extra["a"], extra["c"]
        d = m[a] - m[c]
        return (spin(r, f"<How many more {T.unit} did {a} {T.base} than {c}?|What's the difference between {a} and {c}?>"),
                spin(r, f"how many more {T.unit} {a} {T.vs} than {c}"),
                spin(r, f"<And how many more did {a} {T.base} than {c}?|What's the gap between {a} and {c}?>"),
                f'answer get({v}, "{a}") - get({v}, "{c}")', vnum(d),
                says(r, f"{a} {T.vs} {vnum(d)} more than {c}.", f"<The difference is|That's> {vnum(d)}.", f"{vnum(d)} more.",
                     f"<It's|The gap is> {vnum(d)} {T.unit[:-1] if d == 1 else T.unit}."))
    if kind == "percent":
        a = extra["a"]
        e, x, ab = rounded(f'get({v}, "{a}") / sum(values({v})) * 100', F(m[a] * 100, sum(vals)), 1)
        return (spin(r, f"<What percentage of all the {T.unit} did {a} {T.base}?|What share of the total, in percent, is {a}'s?|{cap(a)} accounts for what percent of the total?>"),
                spin(r, f"what percentage of all the {T.unit} {a} {T.vs}"),
                spin(r, f"<And what percentage is {a}'s?|What share of the total is {a}, in percent?|And {a}'s share in percent?>"),
                f"answer {e}", vnum(x),
                says(r, f"<That's|It's> {ab}{vnum(x)}%.", f"{a} {T.vs} {ab}{vnum(x)}% of the {T.unit}.", f"{cap(ab)}{vnum(x)}% of the total.",
                     f"<{a}'s share is|The share is> {ab}{vnum(x)}%."))
    if kind in ("sorted_up", "sorted_down"):
        order = sorted(m, key=m.get, reverse=kind == "sorted_down")
        expr = f"sort(values({v}))" if kind == "sorted_up" else f"reverse(sort(values({v})))"
        hi_lo = "<from the most to the fewest|highest first|from top to bottom>" if kind == "sorted_down" else "<from the fewest to the most|lowest first|from bottom to top>"
        return (spin(r, f"<Can you list the {T.rows} by {T.col}, {hi_lo}?|Please sort the {T.rows} by {T.col}, {hi_lo}.|List the {T.rows} by {T.col}, {hi_lo}.|In what order do the {T.rows} come by {T.col}, {hi_lo}?>"),
                spin(r, f"the order of the {T.rows} by {T.col}, {hi_lo}"),
                spin(r, f"<And sorted by {T.col}, {hi_lo}?|Now list them {hi_lo}.|Can you put them in order, {hi_lo}?>"),
                f"let ranked = {expr}\nanswer [first([{b} for {b} in keys({v}) where get({v}, {b}) = x]) for x in ranked]",
                vlist(order),
                says(r, f"<In order:|Sorted:> {and_list(order)}.", f"{and_list(order)}.", f"<It goes|The order is> {', '.join(order)}."))
    if kind == "top3":
        order = sorted(m, key=m.get, reverse=True)[:3]
        return (spin(r, f"<Which 3 {T.rows} {T.vp} the most {T.unit}?|Who are the top 3 by {T.col}?|What are the top 3 rows by {T.col}?>"),
                spin(r, f"the top 3 {T.rows} by {T.col}"),
                spin(r, "<And the top 3?|Which are the top 3?|Now the top 3, please.>"),
                f"let ranked = reverse(sort(values({v})))\nanswer [first([{b} for {b} in keys({v}) where get({v}, {b}) = get(ranked, i)]) for i in 1..3]",
                vlist(order),
                says(r, f"<The top 3 are|It's> {and_list(order)}.", f"{and_list(order)}, in that order.", f"First {order[0]}, then {order[1]}, then {order[2]}."))
    raise ValueError(kind)


def _t2_data(rng, n=None):
    T = pick(rng, _TABS)
    n = n or rng.randint(4, 7)
    keys = rng.sample(T.keys, n)
    if T.keys is _DAYS:
        keys = [d for d in _DAYS if d in keys]
    vals = rng.sample(range(T.lo, T.hi + 1), n)
    return T, dict(zip(keys, vals))


def _t2_extra(rng, m):
    vals = sorted(m.values())
    a, c = rng.sample(list(m), 2)
    if m[a] < m[c]:
        a, c = c, a
    return {"t": pick(rng, vals[:-1]), "a": a, "c": c}


def _t2_family(rng, kind):
    T, m = _t2_data(rng)
    extra = _t2_extra(rng, m)
    head = (T.key, T.col)
    data = _map(T.var, m)

    def make(r):
        q, emb, _, _, _, _ = _t2_q(r, kind, T, m, extra)
        return _table_ask(r, T.title, q, emb, render(r, head, list(m.items())))

    q, emb, short, prog, expect, say = _t2_q(rng, kind, T, m, extra)

    def other(k2, m2=None, lead=""):
        def f(r2):
            mm = m2 or m
            ex = _t2_extra(r2, mm) if m2 else extra
            q2, _, s2, p2, e2, y2 = _t2_q(r2, k2, T, mm, ex)
            return Problem(ask=[lead_in(r2, s2 if r2.random() < 0.7 else q2) for _ in range(3)],
                           program=_map(T.var, mm) + p2, expect=e2, say=y2)
        return f

    def changed(r2):
        k = pick(r2, list(m))
        new = pick(r2, [x for x in range(T.lo, T.hi + 1) if x not in m.values()])
        m2 = dict(m)
        m2[k] = new
        lead = spin(r2, f"<Actually|Oh wait,|Correction:> {k} {T.vs} {new}, not {m[k]}.") + " "
        k2 = kind if kind not in ("diff", "percent", "which_above") else "total"
        q2, _, s2, p2, e2, y2 = _t2_q(r2, k2, T, m2, extra)
        return Problem(ask=[lead + spin(r2, "<What's the answer now?|How does that change it?|Redo it with that.>"),
                            lead + q2], program=_map(T.var, m2) + p2, expect=e2, say=y2,
                       follow=[other("most", m2)] if k2 == "total" else [other("total", m2)])

    def added(r2):
        k = pick(r2, [k for k in T.keys if k not in m])
        new = pick(r2, [x for x in range(T.lo, T.hi + 1) if x not in m.values()])
        m2 = dict(m)
        m2[k] = new
        k2 = pick(r2, ["total", "average", "most"])
        lead = spin(r2, f"<Add|Let's add|There's one more row:> {k} with {new}.") + " "
        q2 = spin(r2, {"total": "<What's the total now?|What's the new total?>",
                       "average": "<What's the average now?|And the new average?>",
                       "most": f"<Which {T.row} {T.vs} the most now?|Which one is on top now?>"}[k2])
        _, _, _, p2, e2, y2 = _t2_q(r2, k2, T, m2, extra)
        return Problem(ask=[lead + q2], program=_map(T.var, m2) + p2, expect=e2, say=y2)

    pool = ["total", "most", "fewest", "average", "count_above", "which_above", "diff", "percent", "sorted_down", "top3"]
    if len(m) < 4:
        pool.remove("top3")
    pool = [k for k in pool if k != kind and not (kind in ("sorted_down", "sorted_up") and k == "top3")]
    picks = rng.sample(pool, 3)
    return Problem(ask=asks(rng, 3, make), program=data + prog, expect=expect, say=say,
                   follow=[other(k) for k in picks] + [changed] + ([added] if len(m) < len(T.keys) else []))


@family("tables", 3)
def table_total(rng):
    return _t2_family(rng, "total")


@family("tables", 3)
def table_largest(rng):
    return _t2_family(rng, pick(rng, ["most", "most", "fewest"]))


@family("tables", 2)
def table_average(rng):
    return _t2_family(rng, "average")


@family("tables", 2)
def table_threshold(rng):
    return _t2_family(rng, pick(rng, ["count_above", "which_above"]))


@family("tables", 2)
def table_difference(rng):
    return _t2_family(rng, "diff")


@family("tables", 2)
def table_percent(rng):
    return _t2_family(rng, "percent")


@family("tables", 2)
def table_sorted(rng):
    return _t2_family(rng, pick(rng, ["sorted_up", "sorted_down"]))


@family("tables", 2)
def table_top3(rng):
    return _t2_family(rng, "top3")


_SPEND = [("groceries", "food"), ("takeaway", "food"), ("coffee", "food"), ("bakery", "food"), ("bus pass", "transport"),
          ("fuel", "transport"), ("taxi", "transport"), ("parking", "transport"), ("cinema", "fun"), ("concert", "fun"),
          ("books", "fun"), ("games", "fun"), ("electricity", "bills"), ("phone", "bills"), ("internet", "bills"),
          ("water", "bills")]


def _spend_rows(rng):
    while True:
        rows = rng.sample(_SPEND, rng.randint(5, 7))
        cats = Counter(c for _, c in rows)
        if any(n >= 2 for n in cats.values()) and len(cats) >= 2:
            break
    amounts = rng.sample(range(6, 160), len(rows))
    amounts = [F(a) if rng.random() < 0.7 else F(a) + F(rng.choice([25, 50, 75, 99]), 100) for a in amounts]
    return [(i, c, a) for (i, c), a in zip(rows, amounts)]


def _amt(x) -> str:
    x = F(x)
    return str(x.numerator) if x.denominator == 1 else f"{float(x):.2f}"


def _recs(rows, fields):
    return "let rows = [" + ", ".join("(" + ", ".join(f'{f}: "{v}"' if isinstance(v, str) else f"{f}: {_amt(v)}"
                                                       for f, v in zip(fields, rw)) + ")" for rw in rows) + "]\n"


def _spend_q(r, kind, rows, cat):
    """(question, clause, short follow-up, program after the data, expect, replies) for a spending table."""
    if kind == "cat_sum":
        t = sum(a for _, c, a in rows if c == cat)
        return (spin(r, f"<How much did I spend on {cat}?|What's the total for {cat}?|What do the {cat} rows add up to?>"),
                spin(r, f"<how much I spent on {cat}|the total for {cat}>"),
                spin(r, f"<And on {cat}?|What about {cat}?|And the {cat} total?>"),
                f'answer sum([r.amount for r in rows where r.category = "{cat}"])', vnum(t),
                says(r, f"<You spent|That's> {money(t)} on {cat}.", f"{money(t)}<.| for {cat}.>", f"<The {cat} total is|It comes to> {money(t)}."))
    if kind == "total":
        t = sum(a for _, _, a in rows)
        return (spin(r, "<How much did I spend in total?|What's the grand total?|What does it all add up to?>"), "the total",
                spin(r, "<And the total?|What's the grand total?|And everything together?>"),
                "answer sum([r.amount for r in rows])", vnum(t),
                says(r, f"<The total is|You spent> {money(t)}.", f"{money(t)}<.| in all.>", f"<It comes to|That's> {money(t)} altogether."))
    if kind == "biggest":
        i, c, a = max(rows, key=lambda x: x[2])
        return (spin(r, "<What was the biggest single expense?|Which row is the largest?|Which item cost the most?>"),
                "which item cost the most",
                spin(r, "<And the biggest single item?|Which one was the most expensive?>"),
                "answer find r in rows highest r.amount", f'r = (item: "{i}", category: "{c}", amount: {vnum(a)})',
                says(r, f"<The biggest was|It's> {i}, at {money(a)}.", f"{cap(i)}<: {money(a)}.|, with {money(a)}.>"))
    if kind == "cat_count":
        n = sum(1 for _, c, _ in rows if c == cat)
        return (spin(r, f"<How many rows are {cat}?|How many of the items are in {cat}?>"), f"how many items are in {cat}",
                spin(r, f"<And how many {cat} rows are there?|How many items are {cat}?>"),
                f'answer count r in rows where r.category = "{cat}"', str(n),
                says(r, f"<There are|I count> {n}.", f"{n} of them."))
    if kind == "cat_share":
        t = sum(a for _, c, a in rows if c == cat)
        e, x, ab = rounded(f'sum([r.amount for r in rows where r.category = "{cat}"]) / sum([r.amount for r in rows]) * 100', t * 100 / sum(a for _, _, a in rows), 1)
        return (spin(r, f"<What percentage of my spending was on {cat}?|What share of the total went on {cat}, in percent?>"),
                f"what percentage of the total went on {cat}",
                spin(r, f"<And what percentage is {cat}?|What share is {cat}, in percent?>"),
                f"answer {e}", vnum(x),
                says(r, f"<That's|It's> {ab}{vnum(x)}%.", f"{cap(cat)} is {ab}{vnum(x)}% of the total."))
    raise ValueError(kind)


@family("tables", 2)
def table_category_sum(rng):
    rows = _spend_rows(rng)
    cats = Counter(c for _, c, _ in rows)
    cat = pick(rng, [c for c, n in cats.items() if n >= 2])
    data = _recs(rows, ["item", "category", "amount"])
    head = ("item", "category", "amount")
    title = "<my expenses this month|last month's expenses|our household bills and costs for the month|the things I paid for this week>"

    def make(r):
        q, emb, *_ = _spend_q(r, "cat_sum", rows, cat)
        return _table_ask(r, title, q, emb, render(r, head, [(i, c, _amt(a)) for i, c, a in rows], two=False))

    q, emb, short, prog, expect, say = _spend_q(rng, "cat_sum", rows, cat)

    def other(kind, cat2=cat, rows2=rows, lead=""):
        def f(r2):
            q2, _, s2, p2, e2, y2 = _spend_q(r2, kind, rows2, cat2)
            return Problem(ask=[lead_in(r2, s2 if r2.random() < 0.6 else q2) for _ in range(2)], program=_recs(rows2, ["item", "category", "amount"]) + p2,
                           expect=e2, say=y2)
        return f

    def removed(r2):
        k = pick(r2, [j for j, (_, c, _) in enumerate(rows) if c == cat])
        rows2 = rows[:k] + rows[k + 1:]
        lead = spin(r2, f"<Leave out the {rows[k][0]}.|Actually, drop the {rows[k][0]} row.|Ignore the {rows[k][0]}.>") + " "
        q2, _, s2, p2, e2, y2 = _spend_q(r2, "cat_sum", rows2, cat)
        return Problem(ask=[lead + spin(r2, f"<What's the {cat} total now?|How much on {cat} then?>")],
                       program=_recs(rows2, ["item", "category", "amount"]) + p2, expect=e2, say=y2,
                       follow=[other("total", cat, rows2)])

    others = [c for c in cats if c != cat]
    follows = [other("total"), other("biggest"), other("cat_share"), removed]
    if others:
        follows.append(other("cat_sum", pick(rng, others)))
    return Problem(ask=asks(rng, 3, make), program=data + prog, expect=expect, say=say, follow=follows)


_ORDER = [("notebook", 2, 6), ("pen", 1, 4), ("mug", 4, 12), ("candle", 3, 15), ("poster", 5, 20), ("plant", 6, 25),
          ("lamp", 15, 45), ("scarf", 9, 30), ("stapler", 4, 10), ("folder", 1, 5), ("printer paper", 4, 9),
          ("marker", 1, 3), ("glue stick", 1, 3), ("calendar", 5, 14), ("tape", 1, 4)]


def _order_rows(rng):
    while True:
        rows = _order_rows1(rng)
        costs = [q * p for _, q, p in rows]
        if len(set(costs)) == len(costs):
            return rows


def _order_rows1(rng):
    items = rng.sample(_ORDER, rng.randint(4, 6))
    out = []
    for name, lo, hi in items:
        cents = rng.randint(lo * 100, hi * 100)
        p = F(cents // 25 * 25, 100) if rng.random() < 0.6 else F(cents // 100 * 100 + 99, 100)
        out.append((name, rng.randint(1, 12), p))
    return out


def _order_q(r, kind, rows, extra):
    if kind == "total":
        t = sum(q * p for _, q, p in rows)
        return (spin(r, "<What does the whole order come to?|What's the total cost?|How much is the order altogether?>"),
                "the total cost of the order", spin(r, "<And the total for the order?|What does it all cost?>"),
                "answer sum([r.qty * r.price for r in rows])", vnum(t),
                says(r, f"<The order comes to|The total is> {money(t)}.", f"{money(t)}<.| in total.>", f"<It's|That's> {money(t)} altogether."))
    if kind == "lines":
        lines = [(i, q * p) for i, q, p in rows]
        return (spin(r, "<What does each line cost (quantity times price)?|Can you add a column with the cost of each line?|What's the line total for each item?>"),
                "the cost of each line, quantity times price",
                spin(r, "<And the cost of each line?|What does each line come to?>"),
                "answer [(item: r.item, cost: r.qty * r.price) for r in rows]",
                "[" + ", ".join(f'(item: "{i}", cost: {vnum(c)})' for i, c in lines) + "]",
                says(r, "<Line by line:|Per line:> " + ", ".join(f"{i} {money(c)}" for i, c in lines) + ".",
                     "; ".join(f"{cap(i) if j == 0 else i}: {money(c)}" for j, (i, c) in enumerate(lines)) + "."))
    if kind == "qty":
        n = sum(q for _, q, _ in rows)
        return (spin(r, "<How many items is that in all?|What's the total quantity?>"), "the total quantity",
                spin(r, "<And how many items altogether?|What's the total quantity?>"),
                "answer sum([r.qty for r in rows])", str(n), says(r, f"<That's|It's> {n} items.", f"{n} <items|in all>."))
    if kind == "dearest":
        i, q, p = max(rows, key=lambda x: x[1] * x[2])
        return (spin(r, "<Which line costs the most?|Which item takes the biggest share of the bill?>"), "which line costs the most",
                spin(r, "<And which line costs the most?|Which is the most expensive line?>"),
                "answer find r in rows highest r.qty * r.price", f'r = (item: "{i}", qty: {q}, price: {vnum(p)})',
                says(r, f"<The {i} line, at|The {i}:> {q} times {money(p)}.", f"<It's the|The> {i}."))
    if kind == "discount":
        d = extra["d"]
        t = dec(sum(q * p for _, q, p in rows) * (100 - d) / 100, 2)
        return (spin(r, f"<What's the total after {an(d)} {d}% discount?|With {d}% off, what does the order cost?>"),
                f"the total after {an(d)} {d}% discount", spin(r, f"<And with {d}% off?|What if I get {d}% off the lot?>"),
                f"answer round(sum([r.qty * r.price for r in rows]) * (1 - {d}%), 2)", vnum(t),
                says(r, f"<With {d}% off it's|That brings it to> {money(t)}.", f"{money(t)}."))
    raise ValueError(kind)


def _order_family(rng, kind):
    rows = _order_rows(rng)
    extra = {"d": pick(rng, [5, 10, 15, 20, 25])}
    data = _recs(rows, ["item", "qty", "price"])
    head = pick(rng, [("item", "qty", "price"), ("item", "quantity", "price each"), ("product", "qty", "unit price")])
    title = "<the items in my order|the lines of the office order|the things we're buying for the shop|the items on this order>"
    tail = pick(rng, ["", " Prices are per item.", " The prices are for one of each."])

    def make(r):
        q, emb, *_ = _order_q(r, kind, rows, extra)
        tab = render(r, head, [(i, str(q_), _amt(p)) for i, q_, p in rows], two=False)
        return _table_ask(r, title, q + tail, emb, tab)

    q, emb, short, prog, expect, say = _order_q(rng, kind, rows, extra)

    def other(k2, rows2=rows, lead=""):
        def f(r2):
            q2, _, s2, p2, e2, y2 = _order_q(r2, k2, rows2, extra)
            return Problem(ask=[lead_in(r2, s2 if r2.random() < 0.6 else q2) for _ in range(2)], program=_recs(rows2, ["item", "qty", "price"]) + p2,
                           expect=e2, say=y2)
        return f

    def more_of(r2):
        j = r2.randrange(len(rows))
        i, q_, p = rows[j]
        q2 = q_ + r2.randint(1, 5)
        rows2 = rows[:j] + [(i, q2, p)] + rows[j + 1:]
        k2 = "total" if kind != "total" or r2.random() < 0.7 else "lines"
        _, _, _, p2, e2, y2 = _order_q(r2, k2, rows2, extra)
        lead = spin(r2, f"<Make that {q2} of the {i}.|Change the {i} to {q2}.|Actually I need {q2} of the {i}.>") + " "
        return Problem(ask=[lead + spin(r2, "<What's the total now?|What does it come to now?>" if k2 == "total" else "<And the line costs now?|What does each line cost now?>")],
                       program=_recs(rows2, ["item", "qty", "price"]) + p2, expect=e2, say=y2, follow=[other("discount", rows2)])

    pool = [k for k in ["total", "lines", "qty", "dearest", "discount"] if k != kind]
    return Problem(ask=asks(rng, 3, make), program=data + prog, expect=expect, say=say,
                   follow=[other(k) for k in rng.sample(pool, 3)] + [more_of])


@family("tables", 3)
def table_order_total(rng):
    return _order_family(rng, pick(rng, ["total", "total", "discount"]))


@family("tables", 2)
def table_line_totals(rng):
    return _order_family(rng, "lines")

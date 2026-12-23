"""Space and time: moves, positions and turns ("directions"), clock faces and weekdays ("clocks"), and fitting things
into time ("schedules").

Positions are records of east and north from the start; a heading is read from a list of compass names, so a result
reads "west", never a code. Weekdays without dates are texts in a list, counted with `mod 7`. Every question states
its own times and days: the programs never read the clock.
"""

from __future__ import annotations

from fractions import Fraction
from itertools import combinations
from math import isqrt

from core import Problem, an, and_list, dec, family, ordinal, people, pick, plural, say_time, spin, vnum

# ------------------------------------------------------------------------------------------------- helpers


def _third(base: str) -> str:
    """The he/she form of a verb: walks, goes, does, has, carries, finishes."""
    irregular = {"be": "is", "have": "has", "do": "does", "go": "goes"}
    if base in irregular:
        return irregular[base]
    if base.endswith(("s", "sh", "ch", "x", "z")):
        return base + "es"
    if len(base) > 1 and base.endswith("y") and base[-2] not in "aeiou":
        return base[:-1] + "ies"
    return base + "s"


class Who:
    """Who tells or does it: "I", a named person, "the robot". `v("walk")` agrees with it."""

    def __init__(self, subj: str, pos: str, obj: str, third: bool = True):
        self.subj, self.pos, self.obj, self.third = subj, pos, obj, third

    @property
    def S(self) -> str:
        return self.subj[:1].upper() + self.subj[1:]

    def v(self, base: str) -> str:
        if base == "be":
            return "is" if self.third else "am" if self.subj == "I" else "are"
        return _third(base) if self.third else base

    def you(self) -> "Who":
        """The same one as the assistant names it in a reply: "I" becomes "you"."""
        return self if self.third else Who("you", "your", "you", third=False)

    @property
    def was(self) -> str:
        return "was" if self.third or self.subj == "I" else "were"


def walker(rng, things=("the robot", "the courier", "the hiker", "the delivery drone", "the dog")) -> Who:
    r = rng.random()
    if r < 0.35:
        return Who("I", "my", "me", third=False)
    if r < 0.7:
        n = people(rng, 1)[0]
        return Who(n, n + "'s", n)
    t = pick(rng, things)
    return Who(t, t + "'s", t)


def sp(rng, text: str) -> str:
    """`spin` where the whole text may also hold top-level alternatives: "a <b|c>|d"."""
    return spin(rng, "<" + text + ">")


def fask(rng, text: str) -> str:
    """A follow-up question, spun, sometimes opened with "And", "So", "OK," and the like."""
    q = sp(rng, text)
    if q.split(" ")[0].rstrip(",") in ("And", "So", "OK", "Now", "Then", "Also", "Right", "What", "How"):
        if q.split(" ")[0] not in ("What", "How"):
            return q
    p = rng.choice(["", "", "", "And ", "So ", "OK, ", "Now ", "Then ", "Right, ", "One more: "])
    if not p:
        return q
    first = q.split(" ")[0].rstrip(",:?")
    if first in LOWERABLE:
        return p + q[0].lower() + q[1:]
    return p + q if first == "I" else q


LOWERABLE = {"What", "Which", "How", "Where", "Who", "Same", "If", "Is", "Do", "Does", "Did", "Add", "Counting",
             "With", "Each", "Going", "Under", "Can", "Could", "When", "At", "Starting", "In", "Will", "Would",
             "Are", "Was", "Were", "From", "For", "By", "Suppose", "Say", "Then", "After"}


def cap(t: str) -> str:
    if t.startswith("<"):  # a text that opens with alternatives: each of them gets its capital
        depth, start, parts = 0, 1, []
        for i, ch in enumerate(t):
            if ch == "<":
                depth += 1
            elif ch == ">":
                depth -= 1
                if depth == 0:
                    parts.append(t[start:i])
                    return "<" + "|".join(cap(p) for p in parts) + ">" + t[i + 1:]
            elif ch == "|" and depth == 1:
                parts.append(t[start:i])
                start = i + 1
        return t
    return t[:1].upper() + t[1:]


def lc(t: str) -> str:
    """The first letter in lower case, unless the text opens with "I"."""
    w = t.split(" ")[0]
    return t if t.startswith(("I ", "I'")) or (len(w) > 1 and w.isupper()) else t[:1].lower() + t[1:]


def ask_q(rng, direct: str, emb: str) -> str:
    """A question asked straight, or as a request around its embedded form."""
    emb = lc(emb)
    return spin(rng, f"<{direct}|{direct}|{direct}|Can you tell me {emb}?|Could you work out {emb}?|"
                     f"Do you know {emb}?|I'd like to know {emb}.|I need to know {emb}.|Please work out {emb}.|"
                     f"Help me figure out {emb}.|Any idea {emb}?|I'm trying to work out {emb}.>")


def says(rng, c: str, *extra: str) -> str:
    """A short reply that gives a result."""
    C = c[:1].upper() + c[1:]
    return rng.choice([f"It's {c}.", f"That's {c}.", f"{C}.", f"So it's {c}.", f"The answer is {c}.",
                       f"That comes to {c}.", f"That would be {c}.", f"It comes out at {c}.", f"I get {c}.",
                       f"Looks like {c}.", *extra])


LEADS = ["", "", "", "", "", "Quick question. ", "For a quiz. ", "My son asked me this. ", "Settle this for me. ",
         "Here's one from a puzzle book. ", "I can't work this out. ", "This came up at work. ",
         "Help me with this one. ", "A puzzle for you. "]


def yo_med(who: Who) -> str:
    y = who.you()
    return f"{y.S} {y.v('take')} them" if who.subj not in ("the dog", "the baby") else f"{y.S} {y.v('get')} them"


def lead(rng) -> str:
    """A few words before a question; they change nothing about it."""
    return pick(rng, LEADS)


def asks(build, rng, n: int = 3) -> list[str]:
    """Several wordings of one question: `build(rng)` draws one."""
    return [build(rng) for _ in range(n)]


def vt(h: int, m: int) -> str:
    return f"time({h}, {m})"


def ft(rng, h: int, m: int, twelve: bool = True) -> str:
    """A time of day as people write it; a 12-hour form always says am or pm."""
    forms = [f"{h}:{m:02d}", f"{h:02d}:{m:02d}", f"{h}:{m:02d}"]
    if twelve and h != 0:
        hh, ap = h % 12 or 12, "am" if h < 12 else "pm"
        forms += [f"{hh}:{m:02d} {ap}", f"{hh}.{m:02d} {ap}"] if m else [f"{hh} {ap}", f"{hh}:00 {ap}"]
    return rng.choice(forms)


def fft(rng, h: int, m: int) -> str:
    """A new time in a follow-up question, written with the hour and minute its program's `time(h, m)` holds: no
    "4 pm" for time(16, 0), no "8.45" for time(8, 45)."""
    forms = [f"{h}:{m:02d}", f"{h:02d}:{m:02d}"]
    if 0 < h < 12:
        forms.append(f"{h}:{m:02d} am" if m else f"{h} am")
    elif h == 12:
        forms.append(f"12:{m:02d} pm" if m else "12 noon")
    return rng.choice(forms)


def rt(h: int, m: int) -> str:
    """A time in a reply, as Veri's result gives its numbers."""
    return say_time(h, m)


def add(h: int, m: int, mins: int) -> tuple[int, int]:
    return divmod((h * 60 + m + mins) % 1440, 60)


def dur(rng, minutes: int) -> tuple[str, str]:
    """(a length of time as a person says it, the Veri for it), minutes first in Veri so a sum prints in minutes."""
    h, m = divmod(minutes, 60)
    if h == 0:
        return rng.choice([f"{m} minutes", f"{m} min"]), f"{m} min"
    if m == 0:
        return rng.choice([plural(h, "hour"), f"{h} h"]), f"{h} h"
    return (rng.choice([f"{plural(h, 'hour')} and {plural(m, 'minute')}", f"{h} h {m} min"]),
            f"{h} h + {m} min")


def hm(minutes: int) -> str:
    h, m = divmod(minutes, 60)
    if h and m:
        return f"{plural(h, 'hour')} and {plural(m, 'minute')}"
    return plural(h, "hour") if h else plural(m, "minute")


def dist(n: int, unit: str) -> str:
    """"1 block", "3 blocks", "2 km"."""
    if unit in ("km", "m"):
        return f"{n} {unit}"
    return plural(n, unit)


UNITS = ["block", "km", "step", "m", "metre"]


def place(e: int, n: int, unit: str) -> str:
    """Where a position is, from the start: "3 blocks east and 2 blocks south of the start"."""
    parts = []
    if n:
        parts.append(f"{dist(abs(n), unit)} {'north' if n > 0 else 'south'}")
    if e:
        parts.append(f"{dist(abs(e), unit)} {'east' if e > 0 else 'west'}")
    if not parts:
        return "back at the start"
    return " and ".join(parts) + " of the start"


def rec(**kw) -> str:
    """A record as Veri prints it."""
    def val(x):
        return f'"{x}"' if isinstance(x, str) and not x.startswith(("time(", "(", "[")) else str(x)
    return "(" + ", ".join(f"{k}: {val(v)}" for k, v in kw.items()) + ")"


def vlist(xs) -> str:
    return "[" + ", ".join(f'"{x}"' if isinstance(x, str) and not x.startswith("time(") else str(x) for x in xs) + "]"


def triple(rng) -> tuple[int, int, int]:
    """A right triangle with whole sides."""
    a, b, c = pick(rng, [(3, 4, 5), (6, 8, 10), (5, 12, 13), (8, 15, 17), (9, 12, 15), (12, 16, 20), (7, 24, 25),
                         (20, 21, 29), (15, 20, 25), (9, 40, 41), (12, 5, 13), (4, 3, 5), (8, 6, 10)])
    return (a, b, c) if rng.random() < 0.5 else (b, a, c)


def hyp(a: int, b: int) -> tuple[str, Fraction, bool]:
    """(how Veri gives the straight line, its value, whether it is whole)."""
    s = a * a + b * b
    r = isqrt(s)
    if r * r == s:
        return f"sqrt({a}^2 + {b}^2)", Fraction(r), True
    return f"round(sqrt({a}^2 + {b}^2), 2)", _root2(s), False


def _root2(s: int) -> Fraction:
    """sqrt(s) rounded to 2 places, halves away from zero, exactly."""
    return dec(Fraction(isqrt(s * 10 ** 6), 1000), 2)  # an irrational root is never exactly halfway


DIRS = ["north", "east", "south", "west"]
VILLAGES = ["Ashby", "Brookfield", "Corran", "Dunmore", "Elmstead", "Fenwick", "Glenrow", "Hartley", "Kelso",
            "Lindale", "Marston", "Northam", "Oakley", "Redhill", "Stanton", "Thornbury", "Westcott", "Millbrook"]
DX = {"north": 0, "east": 1, "south": 0, "west": -1}
DY = {"north": 1, "east": 0, "south": -1, "west": 0}

# ------------------------------------------------------------------------------------------------- directions

K_DIR = "directions"


def _moves_text(rng, moves, unit) -> str:
    parts = [f"{dist(d, unit)} {w}" for w, d in moves]
    return pick(rng, [and_list(parts, "and then"), ", then ".join(parts), and_list(parts), and_list(parts, "then")])


def _moves_prog(rng, moves) -> str:
    if rng.random() < 0.5:
        items = ", ".join(f"(east: {DX[w] * d}, north: {DY[w] * d})" for w, d in moves)
        return (f"let steps = [{items}]\n"
                f"answer (east: sum([s.east for s in steps]), north: sum([s.north for s in steps]))")
    return _axes_prog(moves) + "\nanswer (east: east, north: north)"


def _axes_prog(moves) -> str:
    def axis(pos, neg):
        terms = [(d if w == pos else -d) for w, d in moves if w in (pos, neg)]
        if not terms:
            return "0"
        s = str(terms[0])
        for t in terms[1:]:
            s += f" + {t}" if t > 0 else f" - {-t}"
        return s
    return f"let east = {axis('east', 'west')}\nlet north = {axis('north', 'south')}"


def _end(moves) -> tuple[int, int]:
    return sum(DX[w] * d for w, d in moves), sum(DY[w] * d for w, d in moves)


@family(K_DIR, 3)
def walk_position(rng):
    unit = pick(rng, UNITS)
    k = rng.randint(3, 5)
    moves, last = [], None
    for _ in range(k):
        w = pick(rng, [d for d in DIRS if d != last])
        moves.append((w, rng.randint(1, 12)))
        last = w
    e, n = _end(moves)
    who = walker(rng)
    setting = pick(rng, ["", "", " from the station", " from the gate", " from the campsite", " from the front door",
                         " from the fountain"])

    def build(r):
        M = _moves_text(r, moves, unit)
        where = spin(r, f"<Where {who.v('do')} {who.subj} end up|Where {who.v('be')} {who.subj} now|"
                        f"How far east and north of the start {who.v('be')} {who.subj}|"
                        f"Where {who.v('do')} {who.subj} finish, compared with the start>?")
        emb = spin(r, f"<where {who.subj} {who.v('end')} up|where {who.subj} {who.v('be')} now|"
                      f"how far east and north of the start {who.subj} {who.v('end')} up>")
        return pick(r, [
            spin(r, f"{who.S} <{who.v('walk')}|{who.v('go')}|{who.v('move')}> {M}{setting}.") + " " + ask_q(r, where, emb),
            spin(r, f"<Setting off|Starting>{setting or ' out'}, {who.subj} <{who.v('walk')}|{who.v('go')}> {M}. {where}"),
            spin(r, f"If {who.subj} <{who.v('walk')}|{who.v('go')}> {M}{setting}, <where {who.v('do')} {who.subj} "
                    f"end up|how far east and north of the start {who.v('do')} {who.subj} finish>?"),
            spin(r, f"{where} <The moves are|The route is|Here's the route>: {M}."),
            spin(r, f"<A walk|A route> of {M}{setting}: <where does it end|where do you end up|"
                    f"how far east and north of the start does it finish>?"),
            spin(r, f"<Picture|Imagine> {who.subj} <walking|going> {M}{setting}. "
                    f"<Where is that, compared with the start|Where does that leave {who.obj}>?"),
        ])

    P = place(e, n, unit)
    yo = who.you()
    say = sp(rng, f"<{yo.S} {yo.v('end')} up|{yo.S} {yo.v('finish')}|That's|That leaves {yo.obj}|"
                    f"The walk ends> {P}.|{P[0].upper() + P[1:]}.|"
                    f"<In all|Overall|All told>, {P}.")

    def more(r2):
        w = pick(r2, [d for d in DIRS if d != moves[-1][0]])
        d = r2.randint(1, 9)
        m2 = moves + [(w, d)]
        e2, n2 = _end(m2)
        P2 = place(e2, n2, unit)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> {who.subj} then <{who.v('go')}|{who.v('walk')}> "
                                       f"{dist(d, unit)} {w}<?| after that?>|<Then|After that> {who.subj} "
                                       f"{who.v('go')} {dist(d, unit)} {w}. <Where now|Where is that>?|"
                                       f"One more leg: {dist(d, unit)} {w}. Where <does that leave {who.obj}|"
                                       f"{who.v('be')} {who.subj} now>?"), r2),
            program=_moves_prog(r2, m2), expect=rec(east=e2, north=n2),
            say=sp(r2, f"<Now|Then|After that leg> {yo.subj} {yo.v('be')} {P2}.|{P2[0].upper() + P2[1:]}.|"
                         f"That makes it {P2}."), follow=[lambda r3: back(r3, m2)])

    def back(r2, mv=moves):
        e, n = _end(mv)
        Pb = " and ".join(x for x in [f"{dist(abs(e), unit)} {'west' if e > 0 else 'east'}" if e else "",
                                      f"{dist(abs(n), unit)} {'south' if n > 0 else 'north'}" if n else ""] if x)
        return Problem(
            ask=asks(lambda r: fask(r, f"<How {who.v('do')}|Which way should> {who.subj} <get|go> back to the start?|"
                                       f"What's the way back to the start?|And to go back, how far "
                                       f"<east and north|in each direction>?|How <would|could> {who.subj} "
                                       f"return to the start?"), r2),
            program=_axes_prog(mv) + "\nanswer (east: -east, north: -north)", expect=rec(east=-e, north=-n),
            say=sp(r2, f"<Go|Head|Walk> {Pb}.|{yo.S} {yo.v('need')} to go {Pb}.|"
                         f"<The way back is|Back to the start is> {Pb}.") if Pb else
            f"{yo.S} {yo.v('be')} already back at the start.")

    def line(r2):
        _, v, whole = hyp(abs(e), abs(n))
        tail = "?" if whole else ", to 2 decimal places?"
        return Problem(
            ask=asks(lambda r: fask(r, f"<How far is that from the start|How far from the start is that> "
                                       f"in a straight line{tail}|"
                                       f"And the straight-line distance back to the start{tail}|"
                                       f"As the crow flies, how far is it to the start{tail}"), r2),
            program=_axes_prog(moves) + ("\nanswer sqrt(east^2 + north^2)" if whole else
                                         "\nanswer round(sqrt(east^2 + north^2), 2)"),
            expect=vnum(v),
            say=spin(r2, f"<{'Exactly' if whole else 'About'}|It's {'exactly' if whole else 'about'}> {vnum(v)} "
                         f"{unit if unit in ('km', 'm') else unit + 's'}<.| in a straight line.| as the crow flies.>"))

    return Problem(ask=asks(build, rng), program=_moves_prog(rng, moves), expect=rec(east=e, north=n), say=say,
                   follow=[more, back, line] if (e or n) else [more])


def _legs(rng, a: int, b: int, unit: str):
    """Two legs at right angles: (text pieces, east, north)."""
    we, ns = pick(rng, ["east", "west"]), pick(rng, ["north", "south"])
    legs = [f"{dist(a, unit)} {we}", f"{dist(b, unit)} {ns}"]
    if rng.random() < 0.5:
        legs.reverse()
    return legs, we, ns


def _pair(rng, whole: bool) -> tuple[int, int]:
    if whole:
        a, b, _ = triple(rng)
        return a, b
    while True:
        a, b = rng.randint(2, 15), rng.randint(2, 15)
        if isqrt(a * a + b * b) ** 2 != a * a + b * b:
            return a, b


@family(K_DIR, 2)
def straight_line(rng):
    whole = rng.random() < 0.55
    a, b = _pair(rng, whole)
    unit = pick(rng, UNITS)
    legs, we, ns = _legs(rng, a, b, unit)
    who = walker(rng)
    yo = who.you()
    _, v, _ = hyp(a, b)
    tail = "" if whole else pick(rng, [", to 2 decimal places", " (to 2 decimal places)", ", rounded to 2 decimal places"])

    def build(r):
        L = pick(r, [f"{legs[0]} and then {legs[1]}", f"{legs[0]}, then {legs[1]}", f"{legs[0]} and {legs[1]}"])
        q = spin(r, f"<How far|What distance> {who.v('be')} {who.subj} from the start <in a straight line|"
                    f"as the crow flies>{tail}?")
        e = spin(r, f"how far {who.subj} {who.v('be')} from the start <in a straight line|as the crow flies>{tail}")
        return pick(r, [
            spin(r, f"{who.S} <{who.v('walk')}|{who.v('go')}> {L}.") + " " + ask_q(r, q, e),
            spin(r, f"After <walking|going> {L}, how far from the start {who.v('be')} {who.subj} "
                    f"<in a straight line|as the crow flies>{tail}?"),
            spin(r, f"If {who.subj} <{who.v('walk')}|{who.v('go')}> {L}, <what is|what's> the straight-line "
                    f"distance back to the start{tail}?"),
            spin(r, f"{q} <The walk was|The route was|{who.S} went> {L}."),
            spin(r, f"<Starting|Setting off> from <a tree|a bench|the car|a well|the gate>, {who.subj} "
                    f"{who.v('go')} {L}. <How far away is the start now|How far is it back to the start>, "
                    f"<in a straight line|as the crow flies>{tail}?"),
        ])

    prog = pick(rng, [f"answer {'sqrt' if whole else 'round(sqrt'}({a}^2 + {b}^2){'' if whole else ', 2)'}",
                      f"let {we} = {a}\nlet {ns} = {b}\nanswer "
                      f"{'sqrt' if whole else 'round(sqrt'}({we}^2 + {ns}^2){'' if whole else ', 2)'}"])
    U = unit if unit in ("km", "m") else unit + "s"
    V = vnum(v)
    say = sp(rng, f"<{'Exactly' if whole else 'About'}|It's {'exactly' if whole else 'about'}|"
                  f"{yo.S} {yo.v('be')} {'exactly' if whole else 'about'}> {V} {U}<.| from the start.| "
                  f"in a straight line.>|<The straight line is|As the crow flies, that's> "
                  f"{'' if whole else 'about '}{V} {U}.")

    def total(r2):
        return Problem(
            ask=asks(lambda r: fask(r, f"<How far|What distance> did {who.subj} walk in all?|"
                                       f"And the length of the walk itself?|How long was the whole walk?|"
                                       f"What's the total distance walked?"), r2),
            program=f"answer {a} + {b}", expect=str(a + b),
            say=sp(r2, f"<{a + b} {U} in all.|The walk was {a + b} {U}.|{yo.S} walked {a + b} {U}.|"
                       f"<That's|It's> {a + b} {U} on foot.>"))

    def further(r2):
        c = r2.randint(2, 9)
        a2 = a + c
        _, v2, w2 = hyp(a2, b)
        t2 = "" if w2 else ", to 2 decimal places"
        D = legs[0].split()[-1] if legs[0].endswith(we) else legs[1].split()[-1]
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> {who.subj} <then|also> <{who.v('walk')}|{who.v('go')}> "
                                       f"{dist(c, unit)} more {D}? How far from the start is that{t2}?|"
                                       f"{who.S} <then|now> {who.v('go')} {dist(c, unit)} further {D}. "
                                       f"<What's the straight-line distance now|How far is the start now>{t2}?"),
                     r2),
            program=f"answer {'sqrt' if w2 else 'round(sqrt'}(({a} + {c})^2 + {b}^2){'' if w2 else ', 2)'}",
            expect=vnum(v2),
            say=sp(r2, f"<{'Exactly' if w2 else 'About'}|Now it's {'exactly' if w2 else 'about'}|"
                       f"That makes it {'exactly' if w2 else 'about'}> {vnum(v2)} {U}."))

    missing = legs[1].split()[-1]
    clar = None
    if rng.random() < 0.5:
        clar = (spin(rng, f"{who.S} <{who.v('walk')}|{who.v('go')}> {legs[0]} and then {who.v('turn')} {missing}. "
                          f"How far from the start {who.v('be')} {who.subj} in a straight line{tail}?"),
                spin(rng, f"<How far|How many {U}> did {who.subj} go {missing}?"),
                spin(rng, f"<{legs[1].rsplit(' ', 1)[0]}.|{legs[1]}.|{legs[1].rsplit(' ', 1)[0]}, I think.>"))
    return Problem(ask=asks(build, rng), program=prog, expect=V, say=say, follow=[total, further], clarify=clar)


TURN_WORDS = {"left": ["<turns|turn> left", "<makes|make> a left turn", "<turns|turn> 90 degrees left"],
              "right": ["<turns|turn> right", "<makes|make> a right turn", "<turns|turn> 90 degrees right"],
              "about": ["<turns|turn> around", "<does|do> an about-turn", "<makes|make> a U-turn"]}
QUARTERS = {"right": 1, "left": 3, "about": 2}


def _turn_text(rng, who: Who, t: str) -> str:
    w = pick(rng, [x for x in TURN_WORDS[t] if "90" not in x])
    a, b = w[1:w.index(">")].split("|")
    return (a if who.third else b) + w[w.index(">") + 1:]


@family(K_DIR, 3)
def facing_after_turns(rng):
    start = pick(rng, DIRS)
    turns = [pick(rng, ["left", "right", "left", "right", "about"]) for _ in range(rng.randint(2, 6))]
    q = sum(QUARTERS[t] for t in turns) % 4
    cw = DIRS[DIRS.index(start):] + DIRS[:DIRS.index(start)]
    end = cw[q]
    who = walker(rng, ("the robot", "the soldier", "the guard", "the toy car", "the scout"))
    yo = who.you()

    def tlist(r):
        parts = [_turn_text(r, who, t) for t in turns]
        return pick(r, [", then ".join(parts), and_list(parts), and_list(parts, "and then")])

    def build(r):
        T = tlist(r)
        f = f"{who.v('face')}"
        Q = spin(r, f"<Which way|Which direction|What direction> {who.v('be')} {who.subj} facing now?")
        return pick(r, [
            spin(r, f"{who.S} {who.v('be')} facing {start}. {who.S} {T}.") + " " +
            ask_q(r, Q, f"which way {who.subj} {who.v('be')} facing now"),
            spin(r, f"<Facing|Starting out facing> {start}, {who.subj} {T}. {Q}"),
            spin(r, f"If {who.subj} <{f}|{who.v('start')} out facing> {start} and {T}, <which way|which direction> "
                    f"{who.v('do')} {who.subj} face <at the end|now|after that>?"),
            spin(r, f"{Q} <Start:|At first:> facing {start}. <Then|After that> {who.subj} {T}."),
            spin(r, f"<Which way does|In which direction does> {who.subj} end up facing<,| if> {who.subj} "
                    f"{who.v('start')} facing {start} and {T}?" if who.third else
                    f"<Which way do I|In which direction do I> end up facing if I start facing {start} and {T}?"),
        ])

    turns_v = "[" + ", ".join(f'"{t}"' for t in turns) + "]"
    cwv = "[" + ", ".join(f'"{d}"' for d in cw) + "]"
    prog = pick(rng, [
        f"let clockwise = {cwv}\nlet turns = {turns_v}\n"
        f"let quarters = sum([if t = \"right\" then 1 else if t = \"left\" then 3 else 2 for t in turns])\n"
        f"answer get(clockwise, quarters mod 4 + 1)",
        f"let clockwise = {cwv}\n"
        f"let quarters = repeat q from 0 for t in {turns_v}: if t = \"right\" then q + 1 else if t = \"left\" "
        f"then q + 3 else q + 2\nanswer get(clockwise, quarters mod 4 + 1)"])
    say = sp(rng, f"<{yo.S} {yo.v('be')} facing {end}.|Facing {end}.|{end.capitalize()}.|{yo.S} {yo.v('end')} up "
                  f"facing {end}.|<That's|It's> {end}.|{yo.S} {yo.v('face')} {end} <now|at the end>.>")

    def one_more(r2, base=turns):
        t = pick(r2, ["left", "right", "about"])
        t2 = base + [t]
        e2 = cw[sum(QUARTERS[x] for x in t2) % 4]
        tv = "[" + ", ".join(f'"{x}"' for x in t2) + "]"
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> {who.subj} then {_turn_text(r, who, t)}?|"
                                       f"One more: {who.subj} {_turn_text(r, who, t)}. Which way now?|"
                                       f"<Then|After that> {who.subj} {_turn_text(r, who, t)}. "
                                       f"<Which way is that|Where {who.v('do')} {who.subj} face now>?"), r2),
            program=f"let clockwise = {cwv}\nlet turns = {tv}\n"
                    f"let quarters = sum([if t = \"right\" then 1 else if t = \"left\" then 3 else 2 for t in turns])\n"
                    f"answer get(clockwise, quarters mod 4 + 1)",
            expect=f'"{e2}"',
            say=sp(r2, f"<Then|Now> {yo.subj} {yo.v('face')} {e2}.|{e2.capitalize()}.|<That's|It's> {e2} now.|"
                       f"Facing {e2}."), follow=[lambda r3: one_more(r3, t2)] if len(t2) < 9 else [])

    def other_start(r2):
        s2 = pick(r2, [d for d in DIRS if d != start])
        c2 = DIRS[DIRS.index(s2):] + DIRS[:DIRS.index(s2)]
        c2v = "[" + ", ".join(f'"{d}"' for d in c2) + "]"
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> {who.subj} had started facing {s2}?|"
                                       f"Same turns, but starting facing {s2}?|"
                                       f"<How about|What about> a start facing {s2}?"), r2),
            program=f"let clockwise = {c2v}\nlet turns = {turns_v}\n"
                    f"let quarters = sum([if t = \"right\" then 1 else if t = \"left\" then 3 else 2 for t in turns])\n"
                    f"answer get(clockwise, quarters mod 4 + 1)",
            expect=f'"{c2[q]}"',
            say=sp(r2, f"<Then|In that case> {yo.subj} <would face|would end up facing> {c2[q]}.|{c2[q].capitalize()}.|"
                       f"<That gives|That's> {c2[q]}."))

    return Problem(ask=asks(build, rng), program=prog, expect=f'"{end}"', say=say, follow=[one_more, other_start])


@family(K_DIR, 2)
def blocks_vs_line(rng):
    a, b, c = triple(rng)
    unit = pick(rng, ["block", "km", "m"])
    who = walker(rng, ("the courier", "the taxi", "the postman", "the delivery van"))
    yo = who.you()
    legs, we, ns = _legs(rng, a, b, unit)
    U = unit if unit in ("km", "m") else "blocks"

    def build(r):
        L = pick(r, [f"{legs[0]} and then {legs[1]}", f"{legs[0]}, then {legs[1]}", f"{legs[0]} and {legs[1]}"])
        Q = spin(r, f"How much <further|longer> is that than the straight line<?| between the two points?>")
        return pick(r, [
            spin(r, f"{who.S} <{who.v('go')}|{who.v('travel')}> {L} along the streets.") + " " + Q,
            spin(r, f"Along the streets, {who.subj} <{who.v('cover')}|{who.v('go')}> {L}. "
                    f"<How much shorter would the straight line be|How much would the straight line save>?"),
            spin(r, f"If {who.subj} <{who.v('go')}|{who.v('drive')}> {L}, how much <further|more> is that than "
                    f"going in a straight line?"),
            spin(r, f"<How much further|How much longer> is <going|a route of> {L} than the straight line "
                    f"from start to end?"),
            spin(r, f"<The route|The trip> is {L}. <By how much does it beat|How much longer is it than> the "
                    f"straight line?"),
        ])

    prog = pick(rng, [f"let walked = {a} + {b}\nlet straight = sqrt({a}^2 + {b}^2)\nanswer walked - straight",
                      f"answer {a} + {b} - sqrt({a}^2 + {b}^2)"])
    d = a + b - c
    say = sp(rng, f"<{d} {U} further.|{d} {U} more.|<The streets|The route> <are|is> {d} {U} longer.|"
                  f"<It's|That's> {d} {U} <longer|more>.|<A difference of|Exactly> {d} {U}.|"
                  f"Going straight would save {d} {U}.|The straight line is {d} {U} shorter.|"
                  f"It's {d} {U} more than the straight line.|By {d} {U}.|That's an extra {d} {U}.>")

    def straight(r2):
        return Problem(
            ask=asks(lambda r: fask(r, "<And how long is the straight line itself?|What is the straight-line "
                                       "distance?|And as the crow flies, how far is it?|How far apart are the "
                                       "start and the end?>"), r2),
            program=f"answer sqrt({a}^2 + {b}^2)", expect=str(c),
            say=sp(r2, f"<{c} {U}.|<It's|That's> {c} {U}.|The straight line is {c} {U}.|{c} {U} as the crow flies.>"))

    follow = [straight]
    if unit == "block":
        per = pick(rng, [80, 100, 120, 150, 200, 250])

        def metres(r2):
            return Problem(
                ask=asks(lambda r: fask(r, f"<If a block is|With blocks of|Each block being> {per} m, how many "
                                           f"metres <longer|further> is that?|And in metres, if a block is {per} m?"),
                         r2),
                program=f"answer ({a} + {b} - sqrt({a}^2 + {b}^2)) * {per} m",
                expect=f"{d * per} m",
                say=sp(r2, f"<{d * per} m.|<That's|It's> {d * per} m <longer|further>.|{d * per} metres more.>"))
        follow.append(metres)
    return Problem(ask=asks(build, rng), program=prog, expect=str(d), say=say, follow=follow)


@family(K_DIR, 2)
def triangle_towns(rng):
    whole = rng.random() < 0.6
    a, b = _pair(rng, whole)
    A, B, C = rng.sample(VILLAGES, 3)
    ns, we = pick(rng, ["north", "south"]), pick(rng, ["east", "west"])
    _, v, _ = hyp(a, b)
    tail = "" if whole else pick(rng, [", to 2 decimal places", " (to 2 decimal places)", ", rounded to 2 decimal places"])
    f1 = f"{A} is {a} km {ns} of {B}"
    f2 = f"{C} is {b} km {we} of {B}"

    def build(r):
        F = pick(r, [f"{f1}, and {f2}", f"{f2}, and {f1}", f"{f1}; {f2}"])
        Q = spin(r, f"How far <is it|is the straight line> from {A} to {C}{tail}?")
        E = f"how far it is from {A} to {C} in a straight line{tail}"
        return pick(r, [
            spin(r, f"{F}.") + " " + ask_q(r, Q, E),
            spin(r, f"If {F}, how far apart are {A} and {C}<| in a straight line|, as the crow flies>{tail}?"),
            spin(r, f"{Q} {F}."),
            spin(r, f"<On the map|On a flat map>, {F}. <What's the distance|How far is it> between {A} and {C}"
                    f"<| in a straight line>{tail}?"),
            spin(r, f"<A drone|A bird|A plane> flies straight from {A} to {C}. {F}. How far does it fly{tail}?"),
        ])

    V = vnum(v)
    prog = pick(rng, [f"answer {'sqrt' if whole else 'round(sqrt'}({a}^2 + {b}^2){'' if whole else ', 2)'} * 1 km",
                      f"let {ident_(A)}_{ident_(B)} = {a}\nlet {ident_(B)}_{ident_(C)} = {b}\n"
                      f"answer {'sqrt' if whole else 'round(sqrt'}({ident_(A)}_{ident_(B)}^2 + "
                      f"{ident_(B)}_{ident_(C)}^2){'' if whole else ', 2)'} * 1 km"])
    ab = "about " if not whole else ""
    say = sp(rng, f"<{ab}{V} km.|<It's|That's> {ab}{V} km.|{A} to {C} is {ab}{V} km.|"
                  f"<The straight line is|As the crow flies it's> {ab}{V} km.|{ab}{V} km in a straight line.|"
                  f"They are {ab}{V} km apart.|The distance is {ab}{V} km.|From {A} to {C} it's {ab}{V} km.|"
                  f"{ab}{V} km, as the crow flies.|So {ab}{V} km.>")

    def via(r2):
        return Problem(
            ask=asks(lambda r: fask(r, f"<And by road through {B}|Going through {B} instead|And if you go via {B}>, "
                                       f"how far is it?|How long is the trip {A} to {B} to {C}?|"
                                       f"And the distance going through {B}?"), r2),
            program=f"answer {a} km + {b} km", expect=f"{a + b} km",
            say=sp(r2, f"<{a + b} km.|<That's|It's> {a + b} km.|Via {B} it's {a + b} km.>"))

    def saved(r2):
        if whole:
            p2, ex = f"answer {a} km + {b} km - sqrt({a}^2 + {b}^2) * 1 km", f"{a + b - v} km"
            t2 = ""
        else:
            p2, ex = f"answer round({a} + {b} - sqrt({a}^2 + {b}^2), 2) * 1 km", f"{vnum(dec(a + b - _exact_root(a, b), 2))} km"
            t2 = ", to 2 decimal places"
        val = ex[:-3]
        return Problem(
            ask=asks(lambda r: fask(r, f"How much shorter is the straight line than going via {B}{t2}?|"
                                       f"<How much|How many km> does the direct route save over going through {B}"
                                       f"{t2}?"), r2),
            program=p2, expect=ex,
            say=sp(r2, f"<It saves|That saves|The direct route saves> {'' if whole else 'about '}{val} km.|"
                       f"{'' if whole else 'About '}{val} km <shorter|less>."))

    clar = None
    if rng.random() < 0.4:
        clar = (spin(rng, f"{f1}, and {C} is due {we} of {B}. How far is it from {A} to {C}{tail}?"),
                spin(rng, f"<How far|How many km> {we} of {B} is {C}?"),
                spin(rng, f"<{b} km.|{b} km {we}.|It's {b} km.>"))
    return Problem(ask=asks(build, rng), program=prog, expect=f"{V} km", say=say, follow=[via, saved], clarify=clar)


def ident_(name: str) -> str:
    return name.lower()


def _exact_root(a: int, b: int):
    """sqrt(a^2 + b^2) to enough places that a - root rounds right: exact to 1e-9."""
    s = a * a + b * b
    return Fraction(isqrt(s * 10 ** 18), 10 ** 9)


@family(K_DIR, 2)
def lift_floors(rng):
    while True:
        start = rng.randint(1, 12)
        moves = [rng.choice([1, -1]) * rng.randint(1, 9) for _ in range(rng.randint(2, 5))]
        path = [start]
        for m in moves:
            path.append(path[-1] + m)
        if min(path) >= 1 and max(path) <= 25 and len(set(path)) == len(path):
            break
    end = path[-1]
    who = walker(rng, ("the lift", "the lift", "the elevator", "the cleaner", "the porter"))
    yo = who.you()
    ride = who.subj not in ("the lift", "the elevator")

    def mv(r, m):
        return lc(spin(r, f"<{'up' if m > 0 else 'down'} {plural(abs(m), 'floor')}|"
                          f"{plural(abs(m), 'floor')} {'up' if m > 0 else 'down'}>"))

    def build(r):
        M = pick(r, [", then ".join(mv(r, m) for m in moves), and_list([mv(r, m) for m in moves], "and then")])
        go = who.v("go") if not ride else pick(r, [who.v("go"), who.v("ride"), who.v("travel")])
        F = f"{ordinal(start)} floor"
        Q = spin(r, f"<Which floor|What floor> {who.v('be')} {who.subj} on now?")
        return pick(r, [
            spin(r, f"{who.S} <{who.v('start')} on|{who.v('be')} on> the {F}. {who.S} then {go} {M}.") + " " +
            ask_q(r, Q, f"which floor {who.subj} {who.v('be')} on now"),
            spin(r, f"<Starting|Starting out> on the {F}, {who.subj} {go} {M}. {Q}"),
            spin(r, f"If {who.subj} {who.v('start')} on the {F} and {go} {M}, <which|what> floor "
                    f"{who.v('do')} {who.subj} end up on?"),
            spin(r, f"{Q} <It|{who.S}> started on the {F} and went {M}." if who.third else
                 f"{Q} I started on the {F} and went {M}."),
            spin(r, f"From the {F}, {who.subj} {go} {M}. <Where does that leave {who.obj}|"
                    f"On which floor does {who.subj} stop>?" if who.third else
                 f"From the {F}, I {go} {M}. <Where does that leave me|On which floor do I stop>?"),
        ])

    sgn = "".join(f" + {m}" if m > 0 else f" - {-m}" for m in moves)
    prog = pick(rng, [f"answer {start}{sgn}",
                      f"let moves = [{', '.join(str(m) for m in moves)}]\nanswer {start} + sum(moves)"])
    say = sp(rng, f"<The {ordinal(end)} floor.|{yo.S} {yo.v('be')} on the {ordinal(end)} floor.|"
                  f"<That's|It's> the {ordinal(end)} floor.|Floor {end}.|{yo.S} <end|ends> up on floor {end}.|"
                  f"On the {ordinal(end)} floor.|<Now|So> on floor {end}.|That leaves {yo.obj} on the {ordinal(end)} "
                  f"floor.>").replace("You ends", "You end").replace("I ends", "I end")
    if who.third:
        say = say.replace(f"{who.S} end up", f"{who.S} ends up")
    total = sum(abs(m) for m in moves)

    def travelled(r2, moves=moves):
        total = sum(abs(m) for m in moves)
        h = pick(r2, [3, 4])
        ask_h = r2.random() < 0.5
        return Problem(
            ask=asks(lambda r: fask(r, f"<How many floors|How far, in floors,> did {who.subj} travel in all?|"
                                       f"And the total number of floors <travelled|moved>, up and down?|"
                                       f"Counting up and down, how many floors is that?"
                                    if not ask_h else
                                    f"If each floor is {h} m high, how far did {who.subj} travel in all, up and down?|"
                                    f"With floors {h} m apart, what's the total distance travelled?"), r2),
            program=(f"answer {' + '.join(str(abs(m)) for m in moves)}" if not ask_h else
                     f"answer ({' + '.join(str(abs(m)) for m in moves)}) * {h} m"),
            expect=str(total) if not ask_h else f"{total * h} m",
            say=sp(r2, f"<{plural(total, 'floor')} in all.|<That's|It's> {plural(total, 'floor')}.|"
                       f"{plural(total, 'floor')}, up and down.>" if not ask_h else
                       f"<{total * h} m in all.|<That's|It's> {total * h} m.|{total * h} metres, up and down.>"))

    def another(r2):
        m = r2.choice([1, -1]) * r2.randint(1, 6)
        if end + m < 1:
            m = abs(m)
        e2 = end + m
        moves2 = moves + [m]
        sg = "".join(f" + {x}" if x > 0 else f" - {-x}" for x in moves2)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> {who.subj} then <{who.v('go')}|{who.v('go')} another> "
                                       f"{plural(abs(m), 'floor')} {'up' if m > 0 else 'down'}?|"
                                       f"<Then|After that> {who.subj} {who.v('go')} {'up' if m > 0 else 'down'} "
                                       f"{plural(abs(m), 'floor')}. Which floor now?"), r2),
            program=f"answer {start}{sg}", expect=str(e2),
            say=sp(r2, f"<Then the {ordinal(e2)} floor.|Floor {e2}.|<That's|Now it's> the {ordinal(e2)} floor.>"),
            follow=[lambda r3: travelled(r3, moves2)])

    clar = None
    if rng.random() < 0.3:
        Ms = and_list([f"{'up' if m > 0 else 'down'} {plural(abs(m), 'floor')}" for m in moves], "and then")
        clar = (spin(rng, f"{who.S} {who.v('go')} {Ms}. Which floor {who.v('be')} {who.subj} on now?"),
                spin(rng, f"<Which floor did {who.subj} start on?|What floor was the start?|"
                          f"Which floor was the starting point?>"),
                spin(rng, f"<The {ordinal(start)}.|The {ordinal(start)} floor.|Floor {start}.>"))
    return Problem(ask=asks(build, rng), program=prog, expect=str(end), say=say, follow=[travelled, another],
                   clarify=clar)


def _robot(cmds: str, start: str):
    d = DIRS.index(start)
    x = y = 0
    for c in cmds:
        if c == "F":
            x, y = x + DX[DIRS[d]], y + DY[DIRS[d]]
        elif c == "R":
            d = (d + 1) % 4
        else:
            d = (d + 3) % 4
    return x, y, DIRS[d]


def _robot_prog(cmds: str, start: str) -> str:
    cw = DIRS[DIRS.index(start):] + DIRS[:DIRS.index(start)]
    dx = ", ".join(str(DX[d]) for d in cw)
    dy = ", ".join(str(DY[d]) for d in cw)
    cwv = ", ".join(f'"{d}"' for d in cw)
    return (f"let heading = [{cwv}]\n"
            f"let r = repeat p from (east: 0, north: 0, turn: 0) for c in \"{cmds}\":\n"
            f"  if c = \"F\" then (east: p.east + get([{dx}], p.turn + 1), north: p.north + get([{dy}], p.turn + 1), "
            f"turn: p.turn)\n"
            f"  else if c = \"R\" then (east: p.east, north: p.north, turn: (p.turn + 1) mod 4)\n"
            f"  else (east: p.east, north: p.north, turn: (p.turn + 3) mod 4)\n"
            f"answer (east: r.east, north: r.north, facing: get(heading, r.turn + 1))")


@family(K_DIR, 3)
def robot_commands(rng):
    start = pick(rng, ["north", "north", "east", "south", "west"])
    while True:
        cmds = "".join(rng.choice("FFFFLR") for _ in range(rng.randint(5, 10)))
        if cmds.count("F") >= 2 and ("L" in cmds or "R" in cmds):
            break
    x, y, f = _robot(cmds, start)
    bot = pick(rng, ["robot", "rover", "toy robot", "turtle", "vacuum robot", "drone"])

    def build(r):
        legend = spin(r, f"<F moves it one square forward, L turns it left and R turns it right|"
                         f"F is one square forward, L a quarter turn left, R a quarter turn right|"
                         f"F means forward one square, L means turn left, R means turn right>")
        Q = spin(r, f"<Where does it end up, and which way is it facing|Which square does it end on, and which way "
                    f"does it face|Where is it at the end, and facing which way>?")
        return pick(r, [
            spin(r, f"{an(bot).capitalize()} {bot} starts on a grid facing {start}. It follows the commands {cmds}, where {legend}. {Q}"),
            spin(r, f"{an(bot).capitalize()} {bot} on a grid <starts|begins> facing {start} and runs \"{cmds}\" ({legend}). {Q}"),
            spin(r, f"If {an(bot)} {bot} facing {start} follows {cmds} on a grid, where {legend}, <where does it end up "
                    f"and which way does it face|which square does it stop on, and facing where>?"),
            spin(r, f"{Q} <A|My> {bot} starts facing {start} on a grid and runs {cmds}; {legend}."),
            spin(r, f"Commands for {an(bot)} {bot}: {legend}. It starts facing {start} and gets {cmds}. {Q}"),
            spin(r, f"<I program|I give> my {bot} the commands {cmds}. It starts facing {start}, and {legend}. "
                    f"<Where does it finish|Where does it end up>, <and which way does it face|and facing which way>?"),
        ])

    P = place(x, y, "square")
    say = sp(rng, f"<It ends up|It finishes|It stops> {P}, facing {f}.|{P[0].upper() + P[1:]}, facing {f}.|"
                  f"Facing {f}, {P}.|<The {bot} is|That's> {P}, <and it faces|facing> {f}.")
    prog = _robot_prog(cmds, start)

    def twice(r2):
        x2, y2, f2 = _robot(cmds + cmds, start)
        P2 = place(x2, y2, "square")
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if it runs|What if it runs|What if it follows> {cmds} twice in a row?|"
                                       f"<Then|Now> it repeats the same commands once more. Where is it now?|"
                                       f"Same commands again, straight after: where does it end up?"), r2),
            program=_robot_prog(cmds + cmds, start), expect=rec(east=x2, north=y2, facing=f2),
            say=sp(r2, f"<Then|Now> it's {P2}, facing {f2}.|{P2[0].upper() + P2[1:]}, facing {f2}.|"
                       f"It ends {P2}, <facing|and faces> {f2}."))

    def extra(r2):
        more = "".join(r2.choice("FFLR") for _ in range(r2.randint(2, 4)))
        if "F" not in more:
            more += "F"
        x2, y2, f2 = _robot(cmds + more, start)
        P2 = place(x2, y2, "square")
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> it then also gets {more}?|"
                                       f"<Then|After that> it runs {more}. Where is it now?|"
                                       f"Add {more} to the end. Where does it finish?"), r2),
            program=_robot_prog(cmds + more, start), expect=rec(east=x2, north=y2, facing=f2),
            say=sp(r2, f"<Then|Now> it's {P2}, facing {f2}.|{P2[0].upper() + P2[1:]}, facing {f2}.|"
                       f"It stops {P2}, <facing|and faces> {f2}."))

    return Problem(ask=asks(build, rng), program=prog, expect=rec(east=x, north=y, facing=f), say=say,
                   follow=[twice, extra])


def _swap_prog(line, swaps) -> str:
    lv = ", ".join(f'"{p}"' for p in line)
    sv = ", ".join(f'["{a}", "{b}"]' for a, b in swaps)
    return (f"let line = [{lv}]\nlet swaps = [{sv}]\n"
            f"answer repeat now from line for s in swaps: "
            f"[if p = get(s, 1) then get(s, 2) else if p = get(s, 2) then get(s, 1) else p for p in now]")


def _swap(line, swaps):
    line = list(line)
    for a, b in swaps:
        i, j = line.index(a), line.index(b)
        line[i], line[j] = line[j], line[i]
    return line


@family(K_DIR, 2)
def line_swaps(rng):
    n = rng.randint(4, 6)
    line = people(rng, n)
    swaps = []
    while len(swaps) < rng.randint(2, 4):
        a, b = rng.sample(line, 2)
        if not swaps or {a, b} != set(swaps[-1]):
            swaps.append((a, b))
    end = _swap(line, swaps)
    what = pick(rng, ["queue", "line", "row"])

    def stext(r):
        parts = [spin(r, f"<{a} and {b} swap places|{a} swaps places with {b}|{a} and {b} change places>")
                 for a, b in swaps]
        return pick(r, [", then ".join(parts), and_list(parts, "and then"), "; then ".join(parts)])

    def build(r):
        L = ", ".join(line)
        Q = spin(r, f"<What is the order now|What order are they in now|How does the {what} look now|"
                    f"Who stands where now>, from front to back?")
        return pick(r, [
            spin(r, f"<{n} people stand in {an(what)} {what}|There's {an(what)} {what} of {n} people>, front to back: {L}. "
                    f"Then {stext(r)}. {Q}"),
            spin(r, f"{an(what).capitalize()} {what}, from the front: {L}. {cap(stext(r))}. {Q}"),
            spin(r, f"If the {what} is {L} from front to back and {stext(r)}, <what's the order now|"
                    f"in what order are they standing>?"),
            spin(r, f"{Q} <They start as|The starting order is> {L}, and then {stext(r)}."),
            spin(r, f"The {what} at the <bus stop|ticket desk|café|door> is {L}, front first. "
                    f"<After that,|Then> {stext(r)}. {Q}"),
        ])

    ev = vlist(end)
    E = ", ".join(end)
    say = sp(rng, f"<From front to back:|Front to back, it's|The order is now|Now it's> {E}.|"
                  f"{E}, front to back.|<{end[0]} is at the front|{end[0]} leads>, then {and_list(end[1:])}.|"
                  f"The {what} is now {E}.|It goes {E}, from the front.|They now stand {E}.|"
                  f"After the swaps: {E}.|So it's {E}, with {end[0]} at the front.|"
                  f"{end[0]} first and {end[-1]} last: {E}.")
    prog = _swap_prog(line, swaps)

    def who_at(r2, sw=swaps):
        k = r2.randint(1, n)
        order = _swap(line, sw)
        pg = _swap_prog(line, sw)
        return Problem(
            ask=asks(lambda r: fask(r, f"<Who is|Who's> {ordinal(k)} in the {what} now?|"
                                       f"<And who stands|Who stands> in place {k} now?|"
                                       f"Which person is {ordinal(k)} from the front?"), r2),
            program=pg.replace("answer repeat", "let now_order = repeat") + f"\nanswer get(now_order, {k})",
            expect=f'"{order[k - 1]}"',
            say=sp(r2, f"<{order[k - 1]}.|<That's|It's> {order[k - 1]}.|{order[k - 1]} is {ordinal(k)}.>"))

    def one_more(r2):
        a, b = r2.sample(line, 2)
        e2 = _swap(end, [(a, b)])
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> {a} and {b} then swap too?|"
                                       f"<Then|After that> {a} and {b} swap places. What's the order?|"
                                       f"One more swap: {a} and {b}. <Order now|And the order now>?"), r2),
            program=_swap_prog(line, swaps + [(a, b)]), expect=vlist(e2),
            say=sp(r2, f"<Then it's|Now it's|The order becomes> {', '.join(e2)}.|{', '.join(e2)}, front to back."),
            follow=[lambda r3: who_at(r3, swaps + [(a, b)])])

    return Problem(ask=asks(build, rng), program=prog, expect=ev, say=say, follow=[who_at, one_more])


def _cups_prog(start: str, swaps) -> str:
    sv = ", ".join(f'["{a}", "{b}"]' for a, b in swaps)
    return (f"let swaps = [{sv}]\n"
            f"answer repeat ball from \"{start}\" for s in swaps: if ball = get(s, 1) then get(s, 2) "
            f"else if ball = get(s, 2) then get(s, 1) else ball")


def _cups(start, swaps):
    b = start
    for a, c in swaps:
        b = c if b == a else a if b == c else b
    return b


@family(K_DIR, 2)
def cups_ball(rng):
    four = rng.random() < 0.3
    spots = ["left", "middle", "right"] if not four else ["far left", "left", "right", "far right"]
    start = pick(rng, spots)
    swaps = []
    for _ in range(rng.randint(2, 6)):
        while True:
            a, b = rng.sample(spots, 2)
            if not swaps or {a, b} != set(swaps[-1]):
                break
        swaps.append((a, b))
    end = _cups(start, swaps)
    thing = pick(rng, ["ball", "coin", "pea", "marble", "ring"])
    who = walker(rng, ("the magician", "the street performer", "the dealer"))
    n = len(spots)

    def stext(r, sw=swaps):
        parts = [lc(spin(r, f"<the {a} and {b} cups|the {a} cup and the {b} cup>")) for a, b in sw]
        return pick(r, ["; then ".join(parts), and_list(parts, "and then"), ", then ".join(parts)])

    def build(r):
        Q = spin(r, f"<Which cup is the {thing} under now|Where is the {thing} now|Under which cup is the {thing}>?")
        sw = who.v("swap")
        return pick(r, [
            spin(r, f"<There are {n} cups in a row|{n} cups stand in a row>, and {an(thing)} {thing} is under the {start} cup. "
                    f"{who.S} {sw} {stext(r)}. {Q}"),
            spin(r, f"{an(thing).capitalize()} {thing} is hidden under the {start} one of {n} cups. {who.S} then {sw} {stext(r)}. {Q}"),
            spin(r, f"If the {thing} starts under the {start} cup and {who.subj} {sw} {stext(r)}, <where does it "
                    f"end up|which cup is it under at the end>? There are {n} cups."),
            spin(r, f"{Q} <It started|It began> under the {start} cup of {n}, and {who.subj} swapped {stext(r)}."),
            spin(r, f"<Shell game|Cup game>: {n} cups, the {thing} under the {start} one. Swaps: {stext(r)}. {Q}"),
        ])

    say = sp(rng, f"<Under the {end} cup.|It's under the {end} cup.|The {end} cup.|<It ends up|The {thing} ends up> "
                  f"under the {end} cup.|The {thing} is under the {end} cup.|<That's|So it's> the {end} one.|"
                  f"Look under the {end} cup.|{cap(end)}.|It's in the {end} position now.|After all the swaps it's "
                  f"under the {end} cup.|You'll find it under the {end} one.|If you follow it, it ends on the {end}.>")
    prog = _cups_prog(start, swaps)

    def more(r2, base=swaps):
        a, b = r2.sample(spots, 2)
        e2 = _cups(start, base + [(a, b)])
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> {who.subj} then also {who.v('swap')} the {a} and {b} cups?|"
                                       f"One more swap: the {a} and {b} cups. Where is it now?|"
                                       f"<Then|After that> the {a} and {b} cups are swapped. Which cup now?"), r2),
            program=_cups_prog(start, base + [(a, b)]), expect=f'"{e2}"',
            say=sp(r2, f"<Then|Now> it's under the {e2} cup.|The {e2} cup.|Under the {e2} one now."),
            follow=[lambda r3: more(r3, base + [(a, b)])] if len(base) < 9 else [])

    def other(r2):
        s2 = pick(r2, [x for x in spots if x != start])
        e2 = _cups(s2, swaps)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> the {thing} had started under the {s2} cup?|"
                                       f"Same swaps, but starting under the {s2} cup?|"
                                       f"How about if it began under the {s2} cup?"), r2),
            program=_cups_prog(s2, swaps), expect=f'"{e2}"',
            say=sp(r2, f"<Then|In that case> it <would end up|ends up> under the {e2} cup.|The {e2} cup.|"
                       f"Under the {e2} one."))

    clar = None
    if rng.random() < 0.35:
        clar = (spin(rng, f"{n} cups stand in a row, with {an(thing)} {thing} under one of them. {who.S} {who.v('swap')} "
                          f"{stext(rng)}. Which cup is the {thing} under now?"),
                spin(rng, f"<Which cup was the {thing} under at the start?|Where did the {thing} start?>"),
                spin(rng, f"<The {start} one.|Under the {start} cup.|The {start} cup.>"))
    return Problem(ask=asks(build, rng), program=prog, expect=f'"{end}"', say=say, follow=[more, other],
                   clarify=clar)


MOVES_2D = {
    "quarter turn clockwise": ("(x: p.y, y: -p.x)", lambda x, y: (y, -x),
                               "<turned|rotated> a quarter turn clockwise about the origin"),
    "quarter turn anticlockwise": ("(x: -p.y, y: p.x)", lambda x, y: (-y, x),
                                   "<turned|rotated> a quarter turn anticlockwise about the origin"),
    "half turn": ("(x: -p.x, y: -p.y)", lambda x, y: (-x, -y), "<turned|rotated> a half turn about the origin"),
    "mirror y": ("(x: -p.x, y: p.y)", lambda x, y: (-x, y), "<mirrored|reflected> in the y-axis"),
    "mirror x": ("(x: p.x, y: -p.y)", lambda x, y: (x, -y), "<mirrored|reflected> in the x-axis"),
    "mirror diag": ("(x: p.y, y: p.x)", lambda x, y: (y, x), "<mirrored|reflected> in the line y = x"),
}


@family(K_DIR, 2)
def grid_transform(rng):
    while True:
        x, y = rng.randint(-9, 9), rng.randint(-9, 9)
        if x and y and abs(x) != abs(y):
            break
    k = pick(rng, list(MOVES_2D))
    expr, f, words = MOVES_2D[k]
    x2, y2 = f(x, y)
    P = f"({x}, {y})"
    thing = pick(rng, ["point", "point", "counter", "dot"])

    def build(r):
        W = lc(spin(r, words))
        Q = spin(r, f"<Where does it land|Where does it end up|What are its new coordinates|Where is it now>?")
        return pick(r, [
            spin(r, f"The {thing} {P} on a grid is {W}. {Q}"),
            spin(r, f"{an(thing).capitalize()} {thing} sits at {P}. It is {W}. {Q}"),
            spin(r, f"If the {thing} at {P} is {W}, <where does it land|what are its coordinates then>?"),
            spin(r, f"{Q} <The|A> {thing} at {P} <is|gets> {W}."),
            spin(r, f"<Take|Start with> the {thing} {P} and <imagine it|have it> {W.replace('<turned|rotated>', 'turned').replace('<mirrored|reflected>', 'mirrored')}. {Q}"),
            ask_q(r, spin(r, f"Where does {P} go when it is {W}?"), spin(r, f"where {P} goes when it is {W}")),
        ])

    prog = f"let p = (x: {x}, y: {y})\nanswer {expr}"
    say = sp(rng, f"<It lands on|It ends up at|That's|It goes to|The new point is> ({x2}, {y2}).|({x2}, {y2}).|"
                  f"At ({x2}, {y2}).|<So|Then> x is {x2} and y is {y2}.|The coordinates are now ({x2}, {y2}).")

    def again(r2, x2=x2, y2=y2, k=k, depth=0):
        k2 = pick(r2, [m for m in MOVES_2D if m != k])
        e2, f2, w2 = MOVES_2D[k2]
        x3, y3 = f2(x2, y2)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> it is then {lc(spin(r, w2))}?|"
                                       f"<Then|After that> it is {lc(spin(r, w2))}. Where is it now?|"
                                       f"And now {lc(spin(r, w2.replace(' about the origin', '')))}<| about the origin> "
                                       f"as well?".replace("now turned", "now turn it").replace("now rotated", "now rotate it")
                                       .replace("now mirrored", "now mirror it").replace("now reflected", "now reflect it")),
                     r2),
            program=f"let p = (x: {x2}, y: {y2})\nanswer {e2}", expect=rec(x=x3, y=y3),
            say=sp(r2, f"<Then|Now> it's at ({x3}, {y3}).|({x3}, {y3}).|It lands on ({x3}, {y3})."),
            follow=[lambda r3: again(r3, x3, y3, k2, depth + 1)] if depth < 3 else [])

    return Problem(ask=asks(build, rng), program=prog, expect=rec(x=x2, y=y2), say=say, follow=[again])


LANDMARKS = ["the clock tower", "the fountain", "the old oak", "the bus stop", "the flagpole", "the statue",
             "the main gate", "the well"]


@family(K_DIR, 2)
def furthest_east(rng):
    n = rng.randint(3, 5)
    names = people(rng, n)
    while True:
        pos = [rng.choice([1, -1]) * rng.randint(1, 60) for _ in names]
        if len(set(pos)) == n and any(p < 0 for p in pos) and any(p > 0 for p in pos):
            break
    U = pick(rng, ["m", "km"])
    mark = pick(rng, LANDMARKS)
    best = names[pos.index(max(pos))]

    def stand(r, nm, p):
        return f"{nm} is {p if p > 0 else -p} {U} {'east' if p > 0 else 'west'} of {mark}"

    def build(r):
        facts = [stand(r, nm, p) for nm, p in zip(names, pos)]
        r.shuffle(facts)
        F = pick(r, ["; ".join(facts), and_list(facts), ", ".join(facts)])
        Q = spin(r, f"<Who is furthest east|Who is the furthest east|Which of them is furthest east>?")
        return pick(r, [spin(r, f"{F}. {Q}"), spin(r, f"{Q} {F}."),
                        spin(r, f"<Along a straight road,|On an east-west path,|Along the beach,> {F}. {Q}"),
                        ask_q(r, spin(r, f"{F}. {Q}"), spin(r, f"who is furthest east, if {F}")),
                        spin(r, f"If {F}, <who is|who's> the furthest east?")])

    lv = ", ".join(f'(name: "{nm}", east: {p})' for nm, p in zip(names, pos))
    prog = pick(rng, [f"let spots = [{lv}]\nlet far = max([s.east for s in spots])\n"
                      f"answer first([s.name for s in spots where s.east = far])",
                      f"let spots = [{lv}]\nanswer first([s.name for s in spots where s.east = max([t.east for t in spots])])"])
    say = sp(rng, f"<{best}.|{best} is furthest east.|<That's|It's> {best}.|{best} is the furthest east.|"
                  f"{best}, {max(pos)} {U} east of {mark}.|Furthest east is {best}.|{best} is east of everyone else."
                  f"|So {best}.|No one is further east than {best}.|It has to be {best}, at {max(pos)} {U} east.|"
                  f"The one furthest east is {best}.|Of all of them, {best} is the most easterly.>")

    def west(r2):
        w = names[pos.index(min(pos))]
        return Problem(
            ask=asks(lambda r: fask(r, "<And who is furthest west?|Who is the furthest west?|And the most westerly?|"
                                       "Which one is furthest west, then?>"), r2),
            program=f"let spots = [{lv}]\nlet far = min([s.east for s in spots])\n"
                    f"answer first([s.name for s in spots where s.east = far])",
            expect=f'"{w}"', say=sp(r2, f"<{w}.|<That's|It's> {w}.|{w} is furthest west.|{w}, {-min(pos)} {U} west.>"),
            follow=[gap])

    def gap(r2):
        return Problem(
            ask=asks(lambda r: fask(r, "<How far apart are the two furthest apart?|And how far is it from the most "
                                       "westerly to the most easterly?|What's the distance between the two at the "
                                       "ends?>"), r2),
            program=f"let spots = [{lv}]\nanswer max([s.east for s in spots]) - min([s.east for s in spots])",
            expect=str(max(pos) - min(pos)),
            say=sp(r2, f"<{max(pos) - min(pos)} {U}.|<They are|That's> {max(pos) - min(pos)} {U} apart.|"
                       f"{max(pos) - min(pos)} {U} from end to end.>"))

    return Problem(ask=asks(build, rng), program=prog, expect=f'"{best}"', say=say, follow=[west, gap])


@family(K_DIR, 2)
def two_walkers_apart(rng):
    a_, b_ = people(rng, 2)
    unit = pick(rng, ["km", "m", "block"])
    U = "blocks" if unit == "block" else unit
    kind = pick(rng, ["opposite", "same", "right", "right"])
    d1 = pick(rng, DIRS)
    if kind == "right":
        whole = rng.random() < 0.6
        x, y = _pair(rng, whole)
        d2 = DIRS[(DIRS.index(d1) + pick(rng, [1, 3])) % 4]
    else:
        x, y = rng.sample(range(1, 30), 2)
        d2 = d1 if kind == "same" else DIRS[(DIRS.index(d1) + 2) % 4]
        whole = True
    p1 = (DX[d1] * x, DY[d1] * x)
    p2 = (DX[d2] * y, DY[d2] * y)
    sq = (p1[0] - p2[0]) ** 2 + (p1[1] - p2[1]) ** 2
    r_ = isqrt(sq)
    whole = r_ * r_ == sq
    v = Fraction(r_) if whole else _root2(sq)
    tail = "" if whole else pick(rng, [", to 2 decimal places", " (to 2 decimal places)"])
    spot = pick(rng, ["the same spot", "the car park", "the bridge", "the café", "the same corner", "a crossroads"])

    def build(r):
        X, Y = dist(x, unit), dist(y, unit)
        F = pick(r, [f"{a_} walks {X} {d1} and {b_} walks {Y} {d2}",
                     f"{b_} walks {Y} {d2} and {a_} walks {X} {d1}",
                     f"{a_} goes {X} {d1}, {b_} goes {Y} {d2}"])
        Q = spin(r, f"How far apart are they <now|then|at the end>{tail}?")
        return pick(r, [
            spin(r, f"{a_} and {b_} start at {spot}. {F}. {Q}"),
            spin(r, f"From {spot}, {F}. {Q}"),
            spin(r, f"If {a_} and {b_} leave {spot} and {F}, how far apart <are they|do they end up>{tail}?"),
            spin(r, f"{Q} They both started at {spot}; {F}."),
            ask_q(r, spin(r, f"{a_} and {b_} set off from {spot}: {F}. {Q}"),
                  spin(r, f"how far apart {a_} and {b_} are if they set off from {spot} and {F}")),
        ])

    pv = (f"let {ident_(a_)} = (east: {p1[0]}, north: {p1[1]})\nlet {ident_(b_)} = (east: {p2[0]}, north: {p2[1]})\n")
    core_ = f"({ident_(a_)}.east - {ident_(b_)}.east)^2 + ({ident_(a_)}.north - {ident_(b_)}.north)^2"
    prog = pv + (f"answer sqrt({core_})" if whole else f"answer round(sqrt({core_}), 2)")
    if kind in ("opposite", "same") and rng.random() < 0.5:
        prog = f"answer {x} + {y}" if kind == "opposite" else f"answer abs({x} - {y})"
    V = vnum(v)
    ab = "" if whole else "about "
    say = sp(rng, f"<{ab}{V} {U}.|They are {ab}{V} {U} apart.|<That's|It's> {ab}{V} {U}.|"
                  f"{ab}{V} {U} apart.|The gap is {ab}{V} {U}.|{a_} and {b_} are {ab}{V} {U} apart.|"
                  f"So {ab}{V} {U} between them.|They end up {ab}{V} {U} apart.|There are {ab}{V} {U} between {a_} "
                  f"and {b_}.|From {a_} to {b_} it's {ab}{V} {U}.|The distance between them is {ab}{V} {U}.|"
                  f"In a straight line they're {ab}{V} {U} apart.>")

    def further(r2):
        c = r2.randint(1, 9)
        q2 = (DX[d2] * (y + c), DY[d2] * (y + c))
        s2 = (p1[0] - q2[0]) ** 2 + (p1[1] - q2[1]) ** 2
        w2 = isqrt(s2) ** 2 == s2
        v2 = Fraction(isqrt(s2)) if w2 else _root2(s2)
        t2 = "" if w2 else ", to 2 decimal places"
        def ax(k):  # the sum as written, not its result: "6 blocks further west" of 15 is -(15 + 6)
            return "0" if k == 0 else f"{y} + {c}" if k > 0 else f"-({y} + {c})"
        pv2 = (f"let {ident_(a_)} = (east: {p1[0]}, north: {p1[1]})\n"
               f"let {ident_(b_)} = (east: {ax(DX[d2])}, north: {ax(DY[d2])})\n")
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> {b_} walks {dist(c, unit)} further {d2}? How far apart "
                                       f"then{t2}?|{b_} <then|now> goes another {dist(c, unit)} {d2}. <How far apart "
                                       f"are they now|"
                                       f"What's the gap now>{t2}?"), r2),
            program=pv2 + (f"answer sqrt({core_})" if w2 else f"answer round(sqrt({core_}), 2)"),
            expect=vnum(v2),
            say=sp(r2, f"<{'' if w2 else 'About '}{vnum(v2)} {U}.|<Now|Then> they are {'' if w2 else 'about '}"
                       f"{vnum(v2)} {U} apart.>"))

    return Problem(ask=asks(build, rng), program=prog, expect=V, say=say, follow=[further])

# ------------------------------------------------------------------------------------------------- clocks

K_CLK = "clocks"
DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
DAYS_V = "[" + ", ".join(f'"{d}"' for d in DAYS) + "]"


def week_from(day: str) -> str:
    i = DAYS.index(day)
    return "[" + ", ".join(f'"{d}"' for d in DAYS[i:] + DAYS[:i]) + "]"


def clock_time(rng, h: int, m: int) -> str:
    """A time on a clock face, said the ways people say it."""
    forms = [f"{h}:{m:02d}", f"{h}:{m:02d}"]
    if m == 0:
        forms += [f"{h} o'clock", f"{h}:00"]
    elif m == 30:
        forms.append(f"half past {h}")
    elif m == 15:
        forms.append(f"quarter past {h}")
    elif m == 45:
        forms.append(f"quarter to {h % 12 + 1}")
    return pick(rng, forms)


def _angle(h: int, m: int) -> Fraction:
    g = abs(Fraction(30 * (h % 12)) + Fraction(m, 2) - 6 * m)
    return min(g, 360 - g)


@family(K_CLK, 3)
def hand_angle(rng):
    h, m = rng.randint(1, 12), rng.choice(range(0, 60, pick(rng, [5, 5, 1])))
    a = _angle(h, m)

    def build(r):
        T = clock_time(r, h, m)
        if T.startswith("quarter to"):
            T = f"{h}:{m:02d}"
        Q = spin(r, f"<What is|What's> the <smaller|smallest> angle between the hour hand and the minute hand")
        return pick(r, [
            spin(r, f"{Q} at {T}?"),
            spin(r, f"At {T}, <what angle do the hands of a clock make|how many degrees apart are the clock's hands>"
                    f"<| (the smaller angle)>?"),
            spin(r, f"A clock shows {T}. {Q}?"),
            ask_q(r, spin(r, f"{Q} of a clock at {T}?"),
                  spin(r, f"the smaller angle between the hands of a clock at {T}")),
            spin(r, f"If the time is {T}, <how big is|what's> the smaller angle between the hands?"),
            spin(r, f"<The kitchen clock|My watch|The station clock> says {T}. How many degrees <are there "
                    f"between the hands|apart are the hands>, taking the smaller angle?"),
            spin(r, f"<Work out|Find|Give me> the <smaller |>angle between the hour and minute hands <when it is|at> "
                    f"{T}<.|, please.>"),
            spin(r, f"I looked at <the|a> clock at {T}. What angle <were the hands making|did the hands make>, the smaller "
                    f"way round?"),
            spin(r, f"How many degrees <lie|are there> between the two hands of a clock at {T}<|, the short way>?"),
            spin(r, f"When a clock reads {T}, the hands <form|make> an angle. How big is <it|the smaller one>?"),
            ask_q(r, spin(r, f"At {T}, how far apart are the hands, in degrees?"),
                  spin(r, f"how many degrees apart the hands are at {T}")),
        ])

    hv = h % 12 if h != 12 else 12
    prog = pick(rng, [
        f"let gap = abs(30 * {h} + {m} / 2 - 6 * {m})\nanswer min(gap, 360 - gap)",
        f"let hour_hand = 30 * {h} + {m} / 2\nlet minute_hand = 6 * {m}\nlet gap = abs(hour_hand - minute_hand)\n"
        f"answer min(gap, 360 - gap)"])
    A = vnum(a)
    say = sp(rng, f"<{A} degrees.|<It's|That's> {A} degrees.|The hands are {A} degrees apart.|"
                  f"The smaller angle is {A} degrees.|{A}°.|<So|Exactly> {A} degrees.|An angle of {A} degrees.|"
                  f"They make {A} degrees.|At that time the hands are {A} degrees apart.|I get {A} degrees.|"
                  f"The angle between them is {A} degrees.|It comes to {A} degrees.>")
    del hv

    def other(r2):
        m2 = pick(r2, [x for x in range(0, 60, 5) if x != m])
        a2 = _angle(h, m2)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And at|What about at|How about> {h}:{m2:02d}?|And at {h}:{m2:02d}, what's "
                                       f"the angle?|Same question for {h}:{m2:02d}?"), r2),
            program=f"let gap = abs(30 * {h} + {m2} / 2 - 6 * {m2})\nanswer min(gap, 360 - gap)", expect=vnum(a2),
            say=sp(r2, f"<{vnum(a2)} degrees.|<Then it's|That's> {vnum(a2)} degrees.|At {h}:{m2:02d} it's "
                       f"{vnum(a2)} degrees.>"), follow=[other])

    def bigger(r2):
        return Problem(
            ask=asks(lambda r: fask(r, "<And the larger angle?|What's the bigger angle, the other way round?|"
                                       "And going round the other way?|What about the reflex angle?>"), r2),
            program=f"let gap = abs(30 * {h} + {m} / 2 - 6 * {m})\nanswer max(gap, 360 - gap)",
            expect=vnum(360 - a),
            say=sp(r2, f"<{vnum(360 - a)} degrees.|The other way it's {vnum(360 - a)} degrees.|"
                       f"<That's|It's> {vnum(360 - a)} degrees.>"))

    return Problem(ask=asks(build, rng), program=prog, expect=A, say=say, follow=[other, bigger])


@family(K_CLK, 2)
def clock_drift(rng):
    g = pick(rng, [1, 2, 3, 4, 5, 6, 10, 12, 15])
    gains = rng.random() < 0.5
    h0, m0 = rng.randint(5, 12), rng.choice(range(0, 60, 15))
    n = rng.randint(2, 10)
    shift = (1 if gains else -1) * g * n
    rh, rm = add(h0, m0, n * 60)
    sh, sm = add(rh, rm, shift)
    clock = pick(rng, ["kitchen clock", "old clock", "wall clock", "watch", "alarm clock", "clock in the hall"])
    verb = "gains" if gains else "loses"

    def build(r):
        T0, Tr = ft(r, h0, m0), ft(r, rh, rm)
        Q = spin(r, f"<What does it show|What time does it show|What will it say> at {Tr}<| real time>?")
        return pick(r, [
            spin(r, f"My {clock} {verb} {plural(g, 'minute')} every hour. I set it right at {T0}. {Q}"),
            spin(r, f"{cap(an(clock))} {clock} {verb} {plural(g, 'minute')} <an|per|each> hour. It was set to the right time at {T0}. {Q}"),
            spin(r, f"If {an(clock)} {clock} {verb} {plural(g, 'minute')} an hour and is set right at {T0}, what time does it show "
                    f"when the real time is {Tr}?"),
            spin(r, f"{Q} The {clock} was right at {T0} but {verb} {plural(g, 'minute')} each hour."),
            ask_q(r, spin(r, f"The {clock} {verb} {plural(g, 'minute')} an hour and was correct at {T0}. {Q}"),
                  spin(r, f"what {an(clock)} {clock} that {verb} {plural(g, 'minute')} an hour shows at {Tr}, if it was right at {T0}")),
            spin(r, f"At {T0} I <set|put> the {clock} to the right time, but it {verb} {plural(g, 'minute')} <each|every> hour. "
                    f"When it is really {Tr}, <what does it read|what time is on it>?"),
            spin(r, f"<Suppose|Say> {an(clock)} {clock} {verb} {plural(g, 'minute')} per hour. It's right at {T0}. <What|Which> time "
                    f"does it show <when|once> the real time is {Tr}?"),
            spin(r, f"The {clock} {'runs fast' if gains else 'runs slow'}: it {verb} {plural(g, 'minute')} every hour. "
                    f"<If it was right at {T0}, what will it show at {Tr}?|It was right at {T0}. What does it say at {Tr}?>"),
        ])

    op = "+" if gains else "-"
    prog = pick(rng, [f"let set_at = {vt(h0, m0)}\nlet real = {vt(rh, rm)}\nanswer real {op} (real - set_at) / 1 h * {g} min",
                      f"let hours = ({vt(rh, rm)} - {vt(h0, m0)}) / 1 h\nanswer {vt(rh, rm)} {op} hours * {g} min"])
    S = rt(sh, sm)
    say = sp(rng, f"<It shows|It will show|It says|It'll say> {S}.|{S}.|<The {clock} shows|The {clock} reads> {S}.|"
                  f"<That's|It reads> {S}, after running {'fast' if gains else 'slow'} all that time.|"
                  f"It will be {'ahead' if gains else 'behind'} by then, so {S}.|At {S} on the {clock}.|"
                  f"The {clock} <will read|reads> {S} by then.|By then it shows {S}.")

    def day(r2):
        return Problem(
            ask=asks(lambda r: fask(r, "<How far off is it after a whole day?|And after 24 hours, how many minutes "
                                       "off is it?|How much does it drift in a full day of 24 hours?>"), r2),
            program=f"answer 24 * {g} min", expect=f"{24 * g} min",
            say=sp(r2, f"<{24 * g} minutes.|<It's|That's> {24 * g} minutes {'fast' if gains else 'slow'}.|"
                       f"After a day it's {24 * g} minutes off.>"))

    def hour_off(r2):
        k = 60 // g if 60 % g == 0 else None
        return Problem(
            ask=asks(lambda r: fask(r, f"<After how many hours is it 1 hour {'fast' if gains else 'slow'}?|"
                                       f"How long until it's 1 hour {'ahead' if gains else 'behind'}?|"
                                       f"When will it be off by 1 hour?>"), r2),
            program=f"answer 1 h / {g} min", expect=str(k),
            say=sp(r2, f"<After {k} hours.|In {k} hours.|<That takes|It takes> {k} hours.|{k} hours.>"))

    follow = [day] + ([hour_off] if 60 % g == 0 else [])
    clar = None
    if rng.random() < 0.3:
        clar = (spin(rng, f"My {clock} {verb} a few minutes every hour. I set it right at {ft(rng, h0, m0)}. "
                          f"What does it show at {ft(rng, rh, rm)}?"),
                spin(rng, f"<How many minutes does it {verb[:-1]} each hour?|By how much does it {verb[:-1]} per hour?>"),
                spin(rng, f"<{plural(g, 'minute')}.|{plural(g, 'minute')} an hour.|{g} a hour.>").replace(" a hour", " an hour"))
    return Problem(ask=asks(build, rng), program=prog, expect=vt(sh, sm), say=say, follow=follow, clarify=clar)


@family(K_CLK, 3)
def weekday_after(rng):
    d = pick(rng, DAYS)
    n = pick(rng, [rng.randint(2, 30), rng.randint(30, 400), rng.randint(100, 1000), 100, 365, 1000])
    back = rng.random() < 0.25
    end = DAYS[(DAYS.index(d) + (-n if back else n)) % 7]
    when = "before" if back else "after"

    def build(r):
        Q = spin(r, f"<What day of the week|Which weekday|What weekday|Which day of the week> is it {n} days "
                    f"{'earlier' if back else 'later'}?")
        return pick(r, [
            spin(r, f"Today is {d}. {Q}"),
            spin(r, f"<What day of the week|Which weekday|What weekday> is {n} days {when} {an(d)} {d}?"),
            spin(r, f"If today is {an(d)} {d}, <what|which> day will it be {n} days {'ago' if back else 'from now'}?"
                 if True else ""),
            spin(r, f"It's {d}. {'' if back else 'In'} {n} days{' ago' if back else ''}, <what day|which weekday> "
                    f"<is it|will it be|was it>?".replace("will it be", "was it" if back else "will it be")
                 .replace("is it", "was it" if back else "is it")),
            ask_q(r, spin(r, f"<What day of the week|Which weekday> is {n} days {when} {d}?"),
                  spin(r, f"which weekday is {n} days {when} {d}")),
            spin(r, f"<Counting from a|Starting on a> {d}, which day of the week <comes|is it> {n} days "
                    f"{'earlier' if back else 'later'}?"),
            spin(r, f"<Say|Suppose> it's {d} today. <What|Which> day of the week <was it|is it> {n} days "
                    f"{'ago' if back else 'from now'}?".replace("is it", "will it be" if not back else "was it")),
            spin(r, f"{n} days {when} {an(d)} {d}: <what day is that|which weekday is that|which day does it land on>?"),
            spin(r, f"<My|The> <exam|trip|party|deadline> is {n} days {'before' if back else 'after'} {an(d)} {d}. "
                    f"<Which|What> day of the week <is it on|is that>?"),
            spin(r, f"I need the weekday {n} days {when} {d}<.|, please.>"),
            spin(r, f"Go {'back' if back else 'forward'} {n} days from {an(d)} {d}. <Which|What> day <do I reach|is it>?"),
        ])

    sgn = "-" if back else "+"
    start = DAYS.index(d)
    prog = pick(rng, [
        f"let days = {DAYS_V}\nlet start = first([i for i in 0..6 where get(days, i + 1) = \"{d}\"])\n"
        f"answer get(days, (start {sgn} {n}) mod 7 + 1)",
        f"let week = {week_from(d)}\nanswer get(week, {'(-' + str(n) + ')' if back else n} mod 7 + 1)"])
    del start
    say = sp(rng, f"<It's|That's|It'll be|It falls on> {'a ' if rng.random() < 0.5 else ''}{end}.|{end}.|"
                  f"{n} days {when} {d} is {end}.|<A|So a> {end}.|The weekday is {end}.|You land on {end}.")

    def another(r2):
        n2 = pick(r2, [k for k in range(2, 500) if k != n])
        e2 = DAYS[(DAYS.index(d) + n2) % 7]
        return Problem(
            ask=asks(lambda r: fask(r, f"<And|What about|How about> {n2} days after {d}?|And if it were {n2} days "
                                       f"later?|Same start, {n2} days on?"), r2),
            program=f"let week = {week_from(d)}\nanswer get(week, {n2} mod 7 + 1)", expect=f'"{e2}"',
            say=sp(r2, f"<Then it's|That's|It's> {e2}.|{e2}.|{n2} days after {d} is {e2}."))

    return Problem(ask=asks(build, rng), program=prog, expect=f'"{end}"', say=say, follow=[another])


REL = {-2: "the day before yesterday", -1: "yesterday", 0: "today", 1: "tomorrow", 2: "the day after tomorrow"}


@family(K_CLK, 3)
def day_relative(rng):
    k1, k2 = rng.sample(sorted(REL), 2)
    d = pick(rng, DAYS)
    today_i = (DAYS.index(d) - k1) % 7
    end = DAYS[(today_i + k2) % 7]
    tense1 = "was" if k1 < 0 else "is" if k1 == 0 else "will be"
    tense2 = "was" if k2 < 0 else "is" if k2 == 0 else "will be"
    A, B = REL[k1], REL[k2]

    def build(r):
        return pick(r, [
            spin(r, f"If {A} {tense1} {d}, what day {tense2} {B}?".replace("what day is today", "what day is it today")),
            spin(r, f"{cap(A)} {tense1} {d}. <What day|Which day of the week> {tense2} {B}?"),
            spin(r, f"<What day|Which day> {tense2} {B}, if {A} {tense1} {d}?"),
            spin(r, f"<Riddle|Quick one|Puzzle>: {A} {tense1} {d}. <What day|Which weekday> {tense2} {B}?"),
            ask_q(r, spin(r, f"{cap(A)} {tense1} {an(d)} {d}. What day {tense2} {B}?"),
                  spin(r, f"what day {B} {tense2} if {A} {tense1} {d}")),
            spin(r, f"I know that {A} {tense1} {d}. <So what|Then what> day {tense2} {B}?"),
        ]).replace("what day today is", "what day it is today")

    word = {-2: "before_yesterday", -1: "yesterday", 0: "today", 1: "tomorrow", 2: "after_tomorrow"}
    prog = (f"let days = {DAYS_V}\nlet {word[k1]} = first([i for i in 0..6 where get(days, i + 1) = \"{d}\"])\n"
            + (f"let today = {word[k1]} {'+' if k1 < 0 else '-'} {abs(k1)}\n" if k1 else "")
            + (f"answer get(days, (today {'+' if k2 >= 0 else '-'} {abs(k2)}) mod 7 + 1)" if k2 else
               "answer get(days, today mod 7 + 1)"))
    say = sp(rng, f"<{cap(B)} {tense2} {end}.|{end}.|<That's|It's> {end}.|<So|Then> {B} {tense2} {end}.|"
                  f"{end}, <since|because> today is {DAYS[today_i]}.|Today is {DAYS[today_i]}, so {B} {tense2} {end}.|"
                  f"The answer is {end}.>")

    def today_q(r2):
        return Problem(
            ask=asks(lambda r: fask(r, "<And what day is it today?|So what's today?|Which day is today, then?|"
                                       "And today is which day?|What day of the week is it today?|Can you tell me "
                                       "what today is, then?|Which weekday is it today?|And today?>"), r2),
            program=(f"let days = {DAYS_V}\nlet {word[k1]} = first([i for i in 0..6 where get(days, i + 1) = \"{d}\"])"
                     f"\nanswer get(days, ({word[k1]} {'+' if k1 < 0 else '-'} {abs(k1)}) mod 7 + 1)"),
            expect=f'"{DAYS[today_i]}"',
            say=sp(r2, f"<Today is {DAYS[today_i]}.|{DAYS[today_i]}.|<It's|That's> {DAYS[today_i]}.>"))

    follow = [today_q] if k1 != 0 and k2 != 0 else []
    return Problem(ask=asks(build, rng), program=prog, expect=f'"{end}"', say=say, follow=follow)


@family(K_CLK, 2)
def chimes(rng):
    mode = pick(rng, ["day", "half", "span", "span"])
    clock = pick(rng, ["church clock", "grandfather clock", "town hall clock", "cuckoo clock", "old clock"])
    a = b = 0
    if mode == "day":
        total = 156
    elif mode == "half":
        total = 78
    else:
        a = rng.randint(1, 20)
        b = rng.randint(a + 2, 23)
        total = sum((h - 1) % 12 + 1 for h in range(a, b + 1))

    def build(r):
        rule = lc(spin(r, f"<strikes once at 1 o'clock, twice at 2 o'clock, and so on up to 12 times at 12|"
                       f"strikes the hour: once at 1, twice at 2, and so on, 12 times at 12>"))
        if mode == "day":
            Q = spin(r, "How many times does it strike in a whole day<| of 24 hours>?")
        elif mode == "half":
            Q = spin(r, "How many times does it strike <from 1:00 to 12:00|between 1:00 and 12:00>, counting both?")
        else:
            Q = spin(r, f"How many <strikes|chimes> are there from {a}:00 to {b}:00<, counting both|, both included>?")
        return pick(r, [
            spin(r, f"{an(clock).capitalize()} {clock} {rule}. {Q}"),
            spin(r, f"{Q} The {clock} {rule}."),
            spin(r, f"<The|Our> {clock} {rule}. {Q}"),
            spin(r, f"If {an(clock)} {clock} {rule}, {lc(Q)}"),
        ])

    if mode == "day":
        prog = pick(rng, ["answer 2 * sum(1..12)", "answer 2 * sum([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12])"])
    elif mode == "half":
        prog = "answer sum(1..12)"
    else:
        prog = f"answer sum([(h - 1) mod 12 + 1 for h in {a}..{b}])"
    say = sp(rng, f"<{total} times.|<It strikes|That's|It chimes> {total} times.|{total} strikes.|"
                  f"{total} in all.|<A total of|Altogether,> {total} <strikes|chimes>.|"
                  f"The {clock} strikes {total} times.|So {total}.|I count {total} strikes.|"
                  f"There are {total} strikes in all.|It rings {total} times.>")

    def halves(r2):
        if mode == "span":
            extra, p2 = b - a, f"answer sum([(h - 1) mod 12 + 1 for h in {a}..{b}]) + ({b} - {a})"
        elif mode == "day":
            extra, p2 = 24, "answer 2 * sum(1..12) + 24"
        else:
            extra, p2 = 11, "answer sum(1..12) + 11"
        t2 = total + extra
        return Problem(
            ask=asks(lambda r: fask(r, "<And if it also strikes once at every half hour?|What if it also chimes once "
                                       "on each half hour?|Add a single chime at each half hour: how many now?>"
                                    + (" There are 24 half hours in a day." if mode == "day" else "")), r2),
            program=p2, expect=str(t2),
            say=sp(r2, f"<Then {t2} times.|{t2} in all.|<That makes|That's> {t2}.|{t2} strikes and chimes.>"))

    return Problem(ask=asks(build, rng), program=prog, expect=str(total), say=say,
                   follow=[halves] if mode != "half" else [])


@family(K_CLK, 2)
def twelve_24(rng):
    to24 = rng.random() < 0.5
    if to24:
        h12 = rng.randint(1, 12)
        m = rng.choice(range(0, 60, pick(rng, [5, 1])))
        pm = rng.random() < 0.75 if h12 != 12 else rng.random() < 0.5
        H = (h12 % 12) + (12 if pm else 0)
        T = f"{h12}:{m:02d} {'pm' if pm else 'am'}" if m or rng.random() < 0.5 else f"{h12} {'pm' if pm else 'am'}"
        if pm and h12 != 12:
            prog = f"answer time({h12}, {m}) + 12 h"
        elif not pm and h12 == 12:
            prog = f"answer time(12, {m}) - 12 h"
        else:
            prog = f"answer time({h12}, {m})"
        expect = vt(H, m)
        R = f"{H:02d}:{m:02d}"
        say = sp(rng, f"<{R}.|<That's|It's> {R}.|In 24-hour time it's {R}.|{T} is {R}.|<It reads|You'd write> {R}.|"
                      f"On a 24-hour clock, {R}.|<So|That would be> {R}.|Write it as {R}.|The 24-hour form is {R}.|It becomes {R}.>")
        also = []

        def build(r):
            return pick(r, [
                spin(r, f"What is {T} in 24-hour time?"),
                spin(r, f"I have to type {T} into a form that uses the 24-hour clock. What do I write?"),
                spin(r, f"<On|In> 24-hour time, how is {T} written?"),
                spin(r, f"Which 24-hour time is the same as {T}?"),
                spin(r, f"The <shop|pool|library> <opens|closes> at {T}. How does that read on a 24-hour clock?"),
                spin(r, f"Is there a quick way to put {T} into 24-hour time? What is it?"),
                spin(r, f"<How do I write|How would you write> {T} on a 24-hour clock?"),
                spin(r, f"My <train|flight|bus> leaves at {T}. What's that in 24-hour time?"),
                ask_q(r, spin(r, f"What does {T} look like on a 24-hour clock?"),
                      spin(r, f"what {T} is in 24-hour time")),
                spin(r, f"<Convert|Turn|Change> {T} to 24-hour time<.|, please.>"),
                spin(r, f"If a <meeting|show|match> starts at {T}, what time is that on a 24-hour clock?"),
            ])
    else:
        H = rng.randint(0, 23)
        m = rng.choice(range(0, 60, pick(rng, [5, 1])))
        h12, half = (H + 11) % 12 + 1, "am" if H < 12 else "pm"
        T = f"{H:02d}:{m:02d}" if rng.random() < 0.5 else f"{H}:{m:02d}"
        prog = (f"let t = {vt(H, m)}\nanswer (hour: (hour(t) + 11) mod 12 + 1, minute: minute(t), "
                f"half: if hour(t) < 12 then \"am\" else \"pm\")")
        expect = rec(hour=h12, minute=m, half=half)
        R = f"{h12}:{m:02d} {half}"
        say = sp(rng, f"<{R}.|<That's|It's> {R}.|In 12-hour time it's {R}.|{T} is {R}.|<You'd say|You'd write> {R}.|"
                      f"On a 12-hour clock, {R}.|<So|That would be> {R}.|Write it as {R}.|The 12-hour form is {R}.|It becomes {R}.>")
        also = []

        def build(r):
            return pick(r, [
                spin(r, f"What is {T} in 12-hour time, with am or pm?"),
                spin(r, f"<On|In> 12-hour time, how is {T} written, am or pm?"),
                spin(r, f"Which 12-hour time is the same as {T}? Say am or pm."),
                spin(r, f"My phone shows {T}. What's that on a 12-hour clock?"),
                spin(r, f"The <shop|pool|library> <opens|closes> at {T}. How does that read with am or pm?"),
                spin(r, f"If the timetable says {T}, is that am or pm, and what's the 12-hour time?"),
                spin(r, f"<How do I say|How would you write> {T} on a 12-hour clock?"),
                spin(r, f"The <ticket|timetable|email> says {T}. What's that in am and pm?"),
                ask_q(r, spin(r, f"What is {T} on a 12-hour clock?"), spin(r, f"what {T} is in 12-hour time")),
                spin(r, f"<Convert|Turn|Change> {T} to 12-hour time<.|, please.>"),
                spin(r, f"If something starts at {T}, what time is that with am or pm?"),
            ])

    def midnight(r2):
        left = (24 * 60 - (H * 60 + m)) % 1440 or 1440
        return Problem(
            ask=asks(lambda r: fask(r, "<How long is it from then until midnight?|And how long until midnight from "
                                       "then?|How many minutes is that before midnight?>"), r2),
            program=(f"let left = time(0, 0) - {vt(H, m)} + 24 h\n"
                     f"answer (total: left, hours: floor(left / 1 h), minutes: left mod 1 h)") if H or m else
                    "answer 24 h",
            expect=f"(total: {left} min, hours: {left // 60}, minutes: {left % 60} min)" if H or m else "24 h",
            say=sp(r2, f"<{left} minutes.|<It's|That's> {left} minutes.|{hm(left)}.|"
                       f"{left} minutes, or {hm(left)}.>") if H or m else "A whole day: 24 hours.")

    return Problem(ask=asks(lambda r: lead(r) + build(r), rng), program=prog, expect=expect, say=say,
                   follow=[midnight], also=also)


@family(K_CLK, 2)
def mirror_clock(rng):
    h, m = rng.randint(1, 10), rng.choice(range(0, 60, pick(rng, [5, 1])))
    rh, rm = divmod(12 * 60 - (h * 60 + m), 60)
    where = pick(rng, ["in a mirror", "in the bathroom mirror", "in the mirror behind me", "reflected in a mirror"])
    clock = pick(rng, ["a clock", "the wall clock", "an analogue clock", "the clock"])

    def build(r):
        T = f"{h}:{m:02d}"
        Q = spin(r, "<What is the real time|What time is it really|What's the actual time>?")
        return pick(r, [
            spin(r, f"I see {clock} {where}, and it seems to show {T}. {Q}"),
            spin(r, f"Seen {where}, {clock} with hands <looks like it says|appears to read> {T}. {Q}"),
            spin(r, f"If {clock} seen {where} looks like {T}, <what time is it really|what's the real time>?"),
            spin(r, f"{Q} {cap(clock)} with no numbers, seen {where}, looks like {T}."),
            ask_q(r, spin(r, f"{cap(clock)} {where} reads {T}. {Q}"),
                  spin(r, f"the real time when {clock} seen {where} looks like {T}")),
        ])

    prog = pick(rng, [f"answer time(12, 0) - ({vt(h, m)} - time(0, 0))",
                      f"let seen = {vt(h, m)}\nanswer time(12, 0) - (seen - time(0, 0))"])
    R = f"{rh}:{rm:02d}"
    say = sp(rng, f"<It's really {R}.|The real time is {R}.|{R}.|<That's|So it's> {R}.|The clock really shows {R}.|"
                  f"<In fact|Actually> it's {R}.|The hands mean {R}.|It's {R}, mirrored back.|The time is really {R}.|"
                  f"So it is {R}.|Flip it back and you get {R}.|It must be {R}.>")

    def other(r2):
        h2, m2 = r2.randint(1, 10), r2.choice(range(0, 60, 5))
        a2, b2 = divmod(12 * 60 - (h2 * 60 + m2), 60)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if it looks like|What if it seems to show|What about> {h2}:{m2:02d}?|"
                                       f"Later it looks like {h2}:{m2:02d} in the mirror. Real time?"), r2),
            program=f"answer time(12, 0) - ({vt(h2, m2)} - time(0, 0))", expect=vt(a2, b2),
            say=sp(r2, f"<Then it's {a2}:{b2:02d}.|{a2}:{b2:02d}.|The real time is {a2}:{b2:02d}.>"))

    return Problem(ask=asks(build, rng), program=prog, expect=vt(rh, rm), say=say, follow=[other])


@family(K_CLK, 2)
def lap_times(rng):
    k = rng.randint(3, 5)
    while True:
        laps = [rng.randint(55, 140) for _ in range(k)]
        if sum(laps) % k == 0 and len(set(laps)) == k:
            break
    who = walker(rng, ("the runner", "the swimmer", "the cyclist", "the skater"))
    yo = who.you()
    total = sum(laps)

    how = [rng.randrange(3) if x >= 60 else 2 for x in laps]  # how each lap is told, and so how the program writes it

    def say_lap(x, f):
        mm, ss = divmod(x, 60)
        return [f"{mm}:{ss:02d}", f"{mm} min {ss} s" if ss else f"{mm} min", f"{x} seconds"][f]

    def lv(x, f):
        mm, ss = divmod(x, 60)
        return f"{x} s" if f == 2 else f"{mm} min" if not ss else f"{mm} min + {ss} s"

    def build(r):
        L = and_list([say_lap(x, f) for x, f in zip(laps, how)])
        Q = spin(r, "<What is the total time|How long is that in all|What's the total>, in minutes and seconds?")
        did = who.v("swim") if "swimmer" in who.subj else who.v("run") if "runner" in who.subj else \
            who.v("ride") if "cyclist" in who.subj else who.v("skate") if "skater" in who.subj else who.v("run")
        return pick(r, [
            spin(r, f"{who.S} {did} {k} laps in {L}. {Q}"),
            spin(r, f"My lap times were {L}. {Q}" if not who.third else f"{who.pos} lap times were {L}. {Q}"),
            spin(r, f"If the {k} laps take {L}, <how long is the whole session|what's the total time>, in minutes "
                    f"and seconds?"),
            spin(r, f"{Q} The {k} laps took {L}."),
            ask_q(r, spin(r, f"Lap times: {L}. {Q}"),
                  spin(r, f"the total of these {k} lap times in minutes and seconds: {L}")),
            spin(r, f"<Add up|Please add up|Total up> these {k} laps for me: {L}. <Minutes and seconds, please.|"
                    f"I want minutes and seconds.>"),
            spin(r, f"At training {who.subj} {did} {k} laps: {L}. How long <was that|did that take> altogether, in "
                    f"minutes and seconds?"),
            spin(r, f"I timed {k} laps: {L}. What do they come to in minutes and seconds?" if not who.third else
                 f"I timed {who.obj} over {k} laps: {L}. What do they come to in minutes and seconds?"),
            spin(r, f"How long did all {k} laps take, in minutes and seconds, if they were {L}?"),
        ])

    lapv = ", ".join(lv(x, f) for x, f in zip(laps, how))
    prog = (f"let laps = [{lapv}]\nlet total = sum(laps)\n"
            f"answer (minutes: floor(total / 1 min), seconds: total mod 1 min in s)")
    mm, ss = divmod(total, 60)
    say = sp(rng, f"<{mm} minutes and {ss} seconds.|<That's|It's> {mm} min {ss} s in all.|"
                  f"The total is {mm} minutes {ss} seconds.|{mm}:{ss:02d} in total.|<So|Altogether,> "
                  f"{mm} minutes and {ss} seconds.|{mm} min {ss} s.|The laps add up to {mm}:{ss:02d}.|"
                  f"{yo.S} took {mm} minutes and {ss} seconds.>")

    def avg(r2):
        a = total // k
        return Problem(
            ask=asks(lambda r: fask(r, "<And the average lap|What's the average lap time|And per lap, on average>"
                                       ", in seconds?"), r2),
            program=f"let laps = [{lapv}]\nanswer mean(laps) in s", expect=f"{a} s",
            say=sp(r2, f"<{a} seconds.|<That's|It's> {a} s per lap.|The average is {a} seconds.>"), follow=[best])

    def best(r2):
        b = min(laps)
        return Problem(
            ask=asks(lambda r: fask(r, "<Which was the fastest lap|And the quickest lap|How fast was the best lap>"
                                       ", in seconds?"), r2),
            program=f"let laps = [{lapv}]\nanswer min(laps) in s", expect=f"{b} s",
            say=sp(r2, f"<{b} seconds.|The fastest was {b} s.|<That's|It's> {b} seconds.>"))

    return Problem(ask=asks(build, rng), program=prog, expect=f"(minutes: {mm}, seconds: {ss} s)", say=say,
                   follow=[avg, best])


@family(K_CLK, 2)
def hands_overlap(rng):
    h = rng.randint(1, 10)
    v = dec(Fraction(60 * h, 11), 2)

    def build(r):
        H = pick(r, [f"{h} o'clock", f"{h}:00"])
        return pick(r, [
            spin(r, f"After {H}, when do the hour and minute hands next <overlap|line up|meet>? Give the minutes past "
                    f"{h}, to 2 decimal places."),
            spin(r, f"At {H} the hands are apart. How many minutes later do they <first|next> <overlap|cover each "
                    f"other>, to 2 decimal places?"),
            spin(r, f"How many minutes past {h} do the clock hands <first meet|first overlap>, to 2 decimal places?"),
            ask_q(r, spin(r, f"When do the hands of a clock next overlap after {H}? (Minutes past {h}, to 2 decimal "
                             f"places.)"),
                  spin(r, f"how many minutes after {H} the hands first overlap, to 2 decimal places")),
            spin(r, f"Starting at {H}, the minute hand chases the hour hand. <After how many minutes|How many "
                    f"minutes later> does it catch it, to 2 decimal places?"),
            spin(r, f"The clock says {H}. <When|At what time> will the minute hand be exactly on top of the hour hand? "
                    f"<Minutes past {h}, to 2 decimal places, please.|Give it as minutes past {h}, to 2 decimal places.>"),
            spin(r, f"I want the first moment after {H} when both hands point the same way, as minutes past {h} to "
                    f"2 decimal places."),
            spin(r, f"If it is {H} now, how long until the hands are on top of each other? Answer in minutes, to 2 "
                    f"decimal places."),
            spin(r, f"To 2 decimal places, how many minutes after {H} do the two hands of a clock <coincide|line up>?"),
            spin(r, f"<Puzzle|Clock puzzle>: it's {H}. In how many minutes will the hands overlap? Round to 2 decimal "
                    f"places."),
            spin(r, f"Between {h} and {h + 1} o'clock the hands meet once. How many minutes past {h} is that, to 2 "
                    f"decimal places?"),
        ])

    prog = pick(rng, [f"answer round(solution(solve 6 * x = 30 * {h} + x / 2 for x), 2)",
                      f"let gap = 30 * {h}\nanswer round(solution(solve 6 * x = gap + x / 2 for x), 2)",
                      f"symbol minutes\nanswer round(solution(solve 6 * minutes = 30 * {h} + minutes / 2 for minutes), 2)"])
    V = vnum(v)
    say = sp(rng, f"<About {V} minutes past {h}.|At about {V} minutes past {h}.|<After|In> about {V} minutes.|"
                  f"<They overlap|They meet> about {V} minutes after {h}.|Roughly {V} minutes past {h}.|"
                  f"{V} minutes past {h}, near enough.|That's about {V} minutes.|The hands meet at about {V} past {h}.|"
                  f"So the minute hand catches up after {V} minutes.|It's {V} minutes, rounded.|"
                  f"They are together again at about {V} minutes past {h}.|It happens {V} minutes after {h} o'clock.>")

    def count12(r2):
        return Problem(
            ask=asks(lambda r: fask(r, "<How many times do the hands overlap in 12 hours?|And how often do they "
                                       "overlap in 12 hours?|In 12 hours, how many times do they meet?>"), r2),
            program="answer count k in 0..12 where k * 12 / 11 < 12",
            expect=str(sum(1 for k in range(13) if Fraction(k * 12, 11) < 12)),
            say=sp(r2, "<11 times.|They overlap 11 times.|<It's|That's> 11 times in 12 hours.>"))

    def nxt(r2):
        h2 = h + 1
        v2 = vnum(dec(Fraction(60 * h2, 11), 2))
        return Problem(
            ask=asks(lambda r: fask(r, f"<And after|What about after> {h2} o'clock?|And the next time after "
                                       f"{h2}:00, to 2 decimal places?"), r2),
            program=f"answer round(solution(solve 6 * x = 30 * {h2} + x / 2 for x), 2)", expect=v2,
            say=sp(r2, f"<About {v2} minutes past {h2}.|{v2} minutes past {h2}.|Then at about {v2} minutes past {h2}.>"),
            follow=[count12])

    return Problem(ask=asks(lambda r: lead(r) + build(r), rng), program=prog, expect=V, say=say,
                   follow=[count12, nxt])


@family(K_CLK, 2)
def digit_on_clock(rng):
    H = rng.randint(0, 23)
    hd = [H // 10, H % 10]
    d = pick(rng, [x for x in range(1, 10) if x not in hd] if rng.random() < 0.85 else range(1, 10))
    n = 60 if d in hd else sum(1 for m in range(60) if d in (m // 10, m % 10))

    def build(r):
        T0, T1 = f"{H:02d}:00", f"{H:02d}:59"
        Q = spin(r, f"<For how many minutes|In how many of those minutes|How many minutes> <does the digit {d} show|"
                    f"is {an(d)} {d} on the display|does {an(d)} {d} appear>?")
        return pick(r, [
            spin(r, f"A digital clock shows hours and minutes, from {T0} to {T1}. {Q}"),
            spin(r, f"<Between {T0} and {T1}|From {T0} to {T1}> a digital clock <changes every minute|ticks through 60 "
                    f"minutes>. {Q}"),
            spin(r, f"{Q} The clock is digital and runs from {T0} to {T1}."),
            spin(r, f"If I watch a digital clock from {T0} to {T1}, <for how many minutes do I see {an(d)} {d}|how many "
                    f"of the readings have {an(d)} {d} in them>?"),
            ask_q(r, spin(r, f"From {T0} to {T1}, how many readings of a digital clock contain {an(d)} {d}?"),
                  spin(r, f"how many readings of a digital clock from {T0} to {T1} contain {an(d)} {d}")),
        ])

    prog = pick(rng, [f"answer count m in 0..59 where [{hd[0]}, {hd[1]}, m div 10, m mod 10] contains {d}",
                      f"answer count minute in 0..59 where [{hd[0]}, {hd[1]}, minute div 10, minute mod 10] "
                      f"contains {d}"])
    say = sp(rng, f"<{n} minutes.|<For|In> {n} of them.|<It shows up|{cap(an(d))} {d} shows> in {n} minutes.|<That's|So> {n}.|"
                  f"{n} of the readings.|The {d} appears {n} times.|{n} readings have {an(d)} {d}.|I count {n}.>")

    def other(r2):
        d2 = pick(r2, [x for x in range(0, 10) if x != d])
        n2 = 60 if d2 in hd else sum(1 for m in range(60) if d2 in (m // 10, m % 10))
        return Problem(
            ask=asks(lambda r: fask(r, f"<And for the digit {d2}?|What about {an(d2)} {d2}?|How about the digit {d2}?|"
                                       f"Same hour, digit {d2}?>"), r2),
            program=f"answer count m in 0..59 where [{hd[0]}, {hd[1]}, m div 10, m mod 10] contains {d2}",
            expect=str(n2), say=sp(r2, f"<{n2} minutes.|<Then|That's> {n2}.|{cap(an(d2))} {d2} shows in {n2} of them.>"),
            follow=[other])

    return Problem(ask=asks(build, rng), program=prog, expect=str(n), say=say, follow=[other])


@family(K_CLK, 2)
def rota_on_off(rng):
    on, off = rng.randint(2, 6), rng.randint(1, 4)
    cyc = on + off
    n = rng.randint(cyc + 1, 120)
    works = (n - 1) % cyc < on
    who = walker(rng, ("the nurse", "the night guard", "the lifeguard", "the miner"))
    if not who.third:
        who = Who(people(rng, 1)[0], "", "")
    nm = who.subj
    job = pick(rng, ["shifts", "the rota", "her rota", "the schedule"]) if False else pick(rng, ["rota", "schedule",
                                                                                                "pattern"])

    def build(r):
        fo = plural(off, "day")
        P = spin(r, f"<{on} days on, {fo} off|{on} days on and then {fo} off|{on} days on followed by "
                    f"{fo} off>")
        Q = spin(r, f"<Does {nm} work on day {n}|Is {nm} working on day {n}|Is day {n} a working day for {nm}>?")
        return lead(r) + pick(r, [
            spin(r, f"{nm} works a repeating {job}: {P}. Day 1 is the first working day. {Q}"),
            spin(r, f"{nm}'s {job} repeats: {P}, starting with work on day 1. {Q}"),
            spin(r, f"If {nm} works {P}, over and over, starting on day 1, <does {nm} work on day {n}|is day {n} "
                    f"a work day>?"),
            spin(r, f"{Q} The {job} is {P}, and day 1 is a working day."),
            ask_q(r, spin(r, f"{nm} works {P}, again and again, from day 1. {Q}"),
                  spin(r, f"whether {nm} works on day {n}, if the {job} is {P} from day 1")),
        ])

    prog = pick(rng, [f"let cycle = {on} + {off}\nanswer ({n} - 1) mod cycle < {on}",
                      f"let day = {n}\nlet cycle = {on} + {off}\nanswer (day - 1) mod cycle < {on}"])
    pos = (n - 1) % cyc + 1
    if works:
        say = sp(rng, f"<Yes, {nm} works on day {n}.|Yes.|Yes, day {n} is a working day.|Yes, it's a work day.|"
                      f"<It is|Yes, it is>: day {n} falls in a working stretch.|Yes, {nm} is working then.|"
                      f"Yes, {nm} is on that day.|Day {n} is a work day, yes.>")
    else:
        say = sp(rng, f"<No, day {n} is a day off.|No.|No, {nm} is off on day {n}.|No, that's a rest day.|"
                      f"Day {n} is a day off.|No, {nm} has that day off.|It isn't: day {n} is off.|"
                      f"No, {nm} is free that day.>")

    def next_off(r2):
        d = next(x for x in range(n, n + cyc + 1) if (x - 1) % cyc >= on)
        return Problem(
            ask=asks(lambda r: fask(r, f"<When is the next day off|Which is the first day off>, from day {n} on?|"
                                       f"<And|So> what's the first day off on or after day {n}?|"
                                       f"Counting from day {n}, which day is {nm} next off?"), r2),
            program=f"let cycle = {on} + {off}\nanswer first([d for d in {n}..{n} + cycle where (d - 1) mod cycle "
                    f">= {on}])",
            expect=str(d),
            say=sp(r2, f"<Day {d}.|<It's|That's> day {d}.|The next day off is day {d}.|{nm} is next off on day {d}.>"))

    def later_start(r2):
        s0 = r2.randint(2, min(9, n))
        w2 = (n - s0) % cyc < on
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> {nm} starts on day {s0} instead?|And if the first working "
                                       f"day is day {s0}?|Same {job}, but starting on day {s0}: does {nm} work on day "
                                       f"{n}?"), r2),
            program=f"let cycle = {on} + {off}\nanswer ({n} - {s0}) mod cycle < {on}", expect="true" if w2 else "false",
            say=sp(r2, f"<Then yes, {nm} works on day {n}.|Yes, then it's a work day.|Then yes.>" if w2 else
                       f"<Then no, day {n} is off.|No, then it's a day off.|Then no.>"),
            follow=[next_off2(s0)] if w2 else [])

    def next_off2(s0):
        def f(r2):
            d = next(x for x in range(n, n + cyc + 1) if (x - s0) % cyc >= on)
            return Problem(
                ask=asks(lambda r: fask(r, f"<And the next day off from day {n}?|Then when is the first day off "
                                           f"on or after day {n}?>"), r2),
                program=f"let cycle = {on} + {off}\nanswer first([d for d in {n}..{n} + cycle where (d - {s0}) mod "
                        f"cycle >= {on}])",
                expect=str(d), say=sp(r2, f"<Day {d}.|<It's|That's> day {d}.|{nm} is next off on day {d}.>"))
        return f

    del pos
    return Problem(ask=asks(build, rng), program=prog, expect="true" if works else "false", say=say,
                   follow=[next_off, later_start] if works else [later_start])


@family(K_CLK, 2)
def medicine_doses(rng):
    k = pick(rng, [4, 6, 8, 12, 3, 5])
    n = rng.randint(3, 6 if k <= 6 else 4)
    h0, m0 = rng.randint(5, 11), rng.choice(range(0, 60, 15))
    times = [add(h0, m0, i * k * 60) for i in range(n)]
    who = walker(rng, ("the patient", "Grandpa", "the dog", "the baby"))
    take = "take" if who.subj not in ("the dog", "the baby") else "get"

    def build(r):
        T = ft(r, h0, m0)
        Q = spin(r, f"<When are the doses|At what times are the doses|What times should the doses be>?")
        return lead(r) + pick(r, [
            spin(r, f"{who.S} <{who.v(take)}|{who.v('need')}> {n} doses of medicine, one every {k} hours, starting at "
                    f"{T}. {Q}"),
            spin(r, f"The first dose is at {T}, and {who.subj} <{who.v(take)}|{who.v('need')}> one every {k} hours, "
                    f"{n} in all. {Q}"),
            spin(r, f"If {who.subj} <{who.v('have')}|{who.v(take)}> a dose every {k} hours from {T}, at what times "
                    f"are the first {n} doses?"),
            spin(r, f"{Q} <There are|It's> {n} doses, every {k} hours, the first at {T}."),
            ask_q(r, spin(r, f"A medicine is given every {k} hours from {T}, {n} times. {Q}"),
                  spin(r, f"the times of {n} doses given every {k} hours from {T}")),
            spin(r, f"<The label|The doctor> says: one dose every {k} hours. {who.S} {who.v(take)} the first at {T}. "
                    f"<List|Give me> the times of the first {n} doses."),
        ])

    prog = pick(rng, [f"answer [{vt(h0, m0)} + (dose - 1) * {k} h for dose in 1..{n}]",
                      f"let first_dose = {vt(h0, m0)}\nanswer [first_dose + (dose - 1) * {k} h for dose in 1..{n}]"])
    L = and_list([rt(*t) for t in times])
    say = sp(rng, f"<At {L}.|The doses are at {L}.|{L}.|<That's|So> {L}.|Doses at {L}.|"
                  f"{cap(and_list([rt(*t) for t in times]))}, {k} hours apart.|The times are {L}.|"
                  f"Give them at {L}.|{yo_med(who)} at {L}.|One at each of these: {L}.|They fall at {L}.>")

    def last(r2, h0=h0, m0=m0):
        e = add(h0, m0, n * k * 60)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if there are {n + 1} doses, when is the last one?|When would a "
                                       f"{ordinal(n + 1)} dose be?|And the {ordinal(n + 1)} dose?>"), r2),
            program=f"answer {vt(h0, m0)} + {n} * {k} h", expect=vt(*e),
            say=sp(r2, f"<At {rt(*e)}.|The {ordinal(n + 1)} dose is at {rt(*e)}.|{rt(*e)}.>"))

    def other_start(r2):
        h2, m2 = r2.randint(5, 12), r2.choice(range(0, 60, 15))
        t2 = [add(h2, m2, i * k * 60) for i in range(n)]
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if the first dose is at|What if we start at|Starting at> "
                                       f"{fft(r, h2, m2)} instead?"), r2),
            program=f"answer [{vt(h2, m2)} + (dose - 1) * {k} h for dose in 1..{n}]",
            expect="[" + ", ".join(vt(*t) for t in t2) + "]",
            say=sp(r2, f"<Then at {and_list([rt(*t) for t in t2])}.|{and_list([rt(*t) for t in t2])}.>"),
            follow=[lambda r3: last(r3, h2, m2)])

    return Problem(ask=asks(build, rng), program=prog, expect="[" + ", ".join(vt(*t) for t in times) + "]", say=say,
                   follow=[last, other_start])


@family(K_CLK, 2)
def rotating_duty(rng):
    two = rng.random() < 0.35
    if two:
        names = pick(rng, [["recycling", "garden waste"], ["paper", "plastic"], ["Dad", "Mum"], ["home", "away"]])
        a, b = names
    else:
        names = people(rng, rng.randint(3, 5))
    k = len(names)
    n = rng.randint(k + 1, 52)
    who = names[(n - 1) % k]
    nv = "[" + ", ".join(f'"{x}"' for x in names) + "]"

    def build(r):
        if two and names[0] in ("recycling", "paper"):
            Q = spin(r, f"<Which is collected|What gets collected|Which bin goes out> in week {n}?")
            return lead(r) + pick(r, [
                spin(r, f"The bins alternate: {a} in week 1, {b} in week 2, and so on. {Q}"),
                spin(r, f"{cap(a)} is collected one week and {b} the next, starting with {a} in week 1. {Q}"),
                spin(r, f"If {a} goes out in odd weeks and {b} in even weeks, starting in week 1, <what|which> goes "
                        f"out in week {n}?"),
                spin(r, f"{Q} <It alternates|Collection alternates> weekly: {a}, then {b}, from week 1."),
            ])
        if two:
            Q = spin(r, f"<Where is|Where does> {pick(r, ['the child', 'the boy', 'the girl', 'Ben'])} "
                        f"<stay|spend> week {n}?".replace("Where is", "Where does"))
            subj = "the child" if "child" in Q else "the boy" if "boy" in Q else "the girl" if "girl" in Q else "Ben"
            if names[0] == "home":
                return lead(r) + pick(r, [
                    spin(r, f"The team plays at home in week 1, away in week 2, and keeps alternating. Is the game "
                            f"in week {n} at home or away?"),
                    spin(r, f"Games alternate weekly between home and away, starting at home in week 1. <Where is the "
                            f"week {n} game|Is week {n} home or away>?"),
                    spin(r, f"If week 1 is a home game and they alternate after that, is week {n} home or away?"),
                ])
            return lead(r) + pick(r, [
                spin(r, f"{cap(subj)} spends alternate weeks with {a} and {b}, starting with {a} in week 1. Who is "
                        f"{subj} with in week {n}?"),
                spin(r, f"Week 1 with {a}, week 2 with {b}, and so on: who has {subj} in week {n}?"),
                spin(r, f"If {subj} is with {a} in odd weeks and {b} in even weeks, who has {subj} in week {n}?"),
            ])
        L = and_list(names)
        Q = spin(r, f"<Who is on duty|Whose turn is it|Who does it> in week {n}?")
        task = pick(r, ["cleaning the kitchen", "taking out the bins", "the dishes", "walking the dog",
                        "watering the plants", "making coffee for the office"])
        return lead(r) + pick(r, [
            spin(r, f"{L} take turns at {task}, one week each, in that order, starting with {names[0]} in week 1. {Q}"),
            spin(r, f"The rota for {task} goes {L}, a week each, then starts again. {names[0]} has week 1. {Q}"),
            spin(r, f"If {L} rotate {task} weekly in that order, with {names[0]} in week 1, who has it in week {n}?"),
            spin(r, f"{Q} {L} share {task}, one week each in that order, from week 1."),
            ask_q(r, spin(r, f"Week by week, {task} goes to {L}, round and round, from week 1. {Q}"),
                  spin(r, f"whose turn it is for {task} in week {n}, if {L} take a week each in that order from "
                          f"week 1")),
        ])

    prog = pick(rng, [f"let turns = {nv}\nanswer get(turns, ({n} - 1) mod {k} + 1)",
                      f"let turns = {nv}\nlet week = {n}\nanswer get(turns, (week - 1) mod length(turns) + 1)"])
    W = who if who[0].isupper() else who
    say = sp(rng, f"<{cap(W)}.|<It's|That's> {W}.|Week {n} is {W}.|In week {n}, {W}.|{cap(W)} has week {n}.|"
                  f"<So|Then> it's {W}.|It falls to {W}.|The answer is {W}.>")
    if names[0] == "home":
        say = sp(rng, f"<{cap(who)}.|<It's|That's> {who}.|Week {n} is {who}.|In week {n} they play {who}.|"
                      f"The week {n} game is {who}.|It's an {who} game.|So {who}.|They're {who} that week.>"
                      .replace("an home", "a home"))

    def later(r2):
        n2 = r2.randint(n + 1, n + 30)
        w2 = names[(n2 - 1) % k]
        return Problem(
            ask=asks(lambda r: fask(r, f"<And in week {n2}?|What about week {n2}?|And week {n2}?|How about in week "
                                       f"{n2}?>"), r2),
            program=f"let turns = {nv}\nanswer get(turns, ({n2} - 1) mod {k} + 1)", expect=f'"{w2}"',
            say=sp(r2, f"<{cap(w2)}.|<It's|That's> {w2}.|Week {n2} is {w2}.>"), follow=[later])

    return Problem(ask=asks(build, rng), program=prog, expect=f'"{who}"', say=say, follow=[later])

# ------------------------------------------------------------------------------------------------- schedules

K_SCH = "schedules"


def tlist(ts) -> str:
    return "[" + ", ".join(vt(*t) for t in ts) + "]"


@family(K_SCH, 3)
def common_free_hours(rng):
    k = rng.randint(2, 4)
    names = people(rng, k)
    hours = list(range(8, 18))
    while True:
        common = sorted(rng.sample(hours, rng.randint(1, 3)))
        frees = []
        for _ in names:
            extra = rng.sample([h for h in hours if h not in common], rng.randint(1, 4))
            frees.append(sorted(common + extra))
        both = sorted(set.intersection(*map(set, frees)))
        if both == common:
            break
    ids = [ident_(n) for n in names]

    def hl(r, hs):
        return and_list([pick(r, [f"{h}:00", f"{h}:00"]) for h in hs])

    def build(r):
        facts = [spin(r, f"{n} is free at {hl(r, f)}") for n, f in zip(names, frees)]
        F = pick(r, ["; ".join(facts), and_list(facts), ". ".join(cap(x) for x in facts)])
        Q = spin(r, f"<At which hours|Which hours|When> <are all of them|are they all|is everyone> free?")
        mt = pick(r, ["meeting", "call", "coffee", "rehearsal", "study session"])
        return lead(r) + pick(r, [
            spin(r, f"{F}. {Q}"),
            spin(r, f"I want to <book|set up> an hour-long {mt} for {and_list(names)}. {F}. {Q}"),
            spin(r, f"{Q} {F}."),
            spin(r, f"If {and_list(facts)}, at which hours <could they all meet|is there a slot for everyone>?"),
            ask_q(r, spin(r, f"{F}. Which start times work for {'both' if k == 2 else f'all {k}'}?"),
                  spin(r, f"which hours suit {'both' if k == 2 else f'all {k}'} of them, if {and_list(facts)}")),
            spin(r, f"Each slot is one hour, starting on the hour. {F}. <Which slots work for everyone|"
                    f"Where do they all overlap>?"),
        ])

    lets = "\n".join(f"let {i} = [{', '.join(map(str, f))}]" for i, f in zip(ids, frees))
    cond = " and ".join(f"{i} contains h" for i in ids[1:])
    inter = f"set({ids[0]})"
    for i in ids[1:]:
        inter = f"intersection({inter}, set({i}))"
    prog = pick(rng, [f"{lets}\nanswer [h for h in {ids[0]} where {cond}]", f"{lets}\nanswer list({inter})"])
    C = and_list([f"{h}:00" for h in common])
    one = len(common) == 1
    say = sp(rng, f"<Only at {C}.|Just {C}.|{C} is the only hour.|The one hour that works is {C}.|<So|It has to be> "
                  f"{C}.|Everyone is free at {C}, and only then.|The only common slot is {C}.|Only {C} works.>" if one
              else f"<At {C}.|{cap(C)}.|They are all free at {C}.|The hours that work are {C}.|<So|That's> {C}.|"
                   f"Everyone is free at {C}.|The common slots are {C}.|You can pick {C}.>")

    def earliest(r2, lets=lets, cond=cond, common=common):
        return Problem(
            ask=asks(lambda r: fask(r, "<Which is the earliest?|And the earliest of those?|What's the first hour that "
                                       "works?|So when is the earliest they can meet?>"), r2),
            program=f"{lets}\nanswer min([h for h in {ids[0]} where {cond}])", expect=str(common[0]),
            say=sp(r2, f"<{common[0]}:00.|The earliest is {common[0]}:00.|At {common[0]}:00.>"), also=[0])

    def add_one(r2):
        nn = pick(r2, [x for x in core_names() if x not in names])
        while True:
            f = sorted(r2.sample(hours, r2.randint(3, 6)))
            c2 = [h for h in common if h in f]
            if c2:
                break
        lets2 = lets + f"\nlet {ident_(nn)} = [{', '.join(map(str, f))}]"
        cond2 = cond + f" and {ident_(nn)} contains h"
        C2 = and_list([f"{h}:00" for h in c2])
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> {nn} joins, free at {hl(r, f)}?|{nn} wants to come too and "
                                       f"is free at {hl(r, f)}. Which hours work now?|Add {nn}, free at {hl(r, f)}. "
                                       f"<Which hours now|What's left>?"), r2),
            program=f"{lets2}\nanswer [h for h in {ids[0]} where {cond2}]", expect=f"[{', '.join(map(str, c2))}]",
            say=sp(r2, f"<Then only {C2}.|{cap(C2)}.|<That leaves|Now it's> {C2}.>" if len(c2) == 1 else
                       f"<Then {C2}.|{cap(C2)}.|<That leaves|Now it's> {C2}.>"), also=[0],
            follow=[lambda r3: earliest(r3, lets2, cond2, c2)] if len(c2) > 1 else [])

    clar = None
    if rng.random() < 0.3:
        facts = and_list([f"{n} is free at {hl(rng, f)}" for n, f in zip(names[:-1], frees[:-1])])
        clar = (spin(rng, f"{facts}, and {names[-1]} is free some of the day too. Which hours are they all free?"),
                spin(rng, f"<When is {names[-1]} free?|Which hours is {names[-1]} free?|What are {names[-1]}'s free "
                          f"hours?>"),
                spin(rng, f"<{hl(rng, frees[-1])}.|{names[-1]} is free at {hl(rng, frees[-1])}.>"))
    return Problem(ask=asks(build, rng), program=prog, expect=f"[{', '.join(map(str, common))}]", say=say,
                   follow=[earliest, add_one], clarify=clar)


def core_names():
    from core import NAMES
    return NAMES


@family(K_SCH, 3)
def first_train(rng):
    h0 = rng.randint(6, 20)
    start = (h0, rng.choice(range(0, 60, 5)))
    walk = rng.choice(range(5, 31))
    ready = add(*start, walk)
    rmin = ready[0] * 60 + ready[1]
    n = rng.randint(4, 6)
    while True:
        offs = sorted(rng.sample(range(-25, 50), n))
        deps = [rmin + o for o in offs]
        if any(o >= 0 for o in offs) and any(o < 0 for o in offs) and max(deps) < 1440 and min(deps) >= 0:
            break
    trains = [divmod(d, 60) for d in deps]
    catch = trains[next(i for i, o in enumerate(offs) if o >= 0)]
    mode = pick(rng, ["train", "bus", "tram", "ferry"])
    stop = {"train": "station", "bus": "bus stop", "tram": "tram stop", "ferry": "pier"}[mode]
    modes = plural(2, mode)[2:]
    who = walker(rng, ("Grandma", "the courier"))
    yo = who.you()

    def build(r):
        L = and_list([ft(r, *t, twelve=False) for t in trains])
        T = ft(r, *start)
        W = plural(walk, "minute")
        Wa = f"{walk}-minute"
        Q = spin(r, f"<Which is the first {mode} {who.subj} can catch|What's the first {mode} {who.subj} can get|"
                    f"Which {mode} can {who.subj} catch first>?")
        return lead(r) + pick(r, [
            spin(r, f"{who.S} <{who.v('leave')}|{who.v('set')} off> at {T}, and it's {an(Wa)} {Wa} walk to the {stop}. "
                    f"{cap(modes)} leave at {L}. {Q}"),
            spin(r, f"{cap(modes)} leave the {stop} at {L}. {who.S} {who.v('leave')} home at {T} and "
                    f"{who.v('need')} {W} to walk there. {Q}"),
            spin(r, f"If {who.subj} {who.v('leave')} at {T} and the walk to the {stop} takes {W}, which {mode} "
                    f"<can {who.subj} catch first|is the first {who.subj} can make>? They leave at {L}."),
            spin(r, f"{Q} {who.S} {who.v('leave')} at {T}, the walk is {W}, and the {modes} go at {L}."),
            ask_q(r, spin(r, f"The {modes} go at {L}. {who.S} {who.v('start')} walking at {T}, and it takes {W}. {Q}"),
                  spin(r, f"which {mode} {who.subj} can catch first, leaving at {T} with {an(Wa)} {Wa} walk, if they go at "
                          f"{L}")),
        ])

    prog = pick(rng, [f"let departures = {tlist(trains)}\nlet ready = {vt(*start)} + {walk} min\n"
                      f"answer first([t for t in departures where t >= ready])",
                      f"let departures = {tlist(trains)}\nlet arrive = {vt(*start)} + {walk} min\n"
                      f"answer min([t for t in departures where t >= arrive])"])
    C = rt(*catch)
    say = sp(rng, f"<The {C} {mode}.|The one at {C}.|{C}.|{yo.S} can catch the {C}.|<That's|It's> the {C} {mode}.|"
                  f"After the {walk}-minute walk, {yo.subj} can catch the {C}.|The first one {yo.subj} can make "
                  f"is at {C}.|<Go for|Aim for> the {C}.>")

    def wait(r2, walk=walk, catch=catch):
        w = catch[0] * 60 + catch[1] - (start[0] * 60 + start[1] + walk)
        return Problem(
            ask=asks(lambda r: fask(r, f"<How long|How many minutes> {who.v('do')} {who.subj} wait at the {stop}?|"
                                       f"And how long is the wait <there|for it>?|How long until it leaves, once "
                                       f"{who.subj} {who.v('get')} there?"), r2),
            program=f"let ready = {vt(*start)} + {walk} min\nanswer {vt(*catch)} - ready", expect=f"{w} min",
            say=sp(r2, f"<{plural(w, 'minute')}.|A wait of {plural(w, 'minute')}.|<That's|It's> {w} min.>"))

    def slower(r2):
        w2 = walk + r2.choice(range(5, 21))
        rd = rmin + w2 - walk
        c2 = next((t for t in trains if t[0] * 60 + t[1] >= rd), None)
        if c2 is None:
            return wait(r2)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> the walk takes {w2} minutes?|<With|And with> {an(w2)} {w2}-minute "
                                       f"walk instead?|Say the walk is {w2} minutes. Which {mode} then?"), r2),
            program=f"let departures = {tlist(trains)}\nlet ready = {vt(*start)} + {w2} min\n"
                    f"answer first([t for t in departures where t >= ready])",
            expect=vt(*c2),
            say=sp(r2, f"<Then the {rt(*c2)}.|The {rt(*c2)} {mode}.|{rt(*c2)}.|<That's|Then it's> the one at "
                       f"{rt(*c2)}.>"), follow=[lambda r3: wait(r3, w2, c2)])

    return Problem(ask=asks(build, rng), program=prog, expect=vt(*catch), say=say, follow=[wait, slower])


@family(K_SCH, 2)
def connection_transfer(rng):
    arr = (rng.randint(7, 20), rng.choice(range(0, 60, 1)))
    amin = arr[0] * 60 + arr[1]
    tr = pick(rng, [5, 8, 10, 12, 15, 20])
    n = rng.randint(3, 5)
    while True:
        offs = sorted(rng.sample(range(0, 60), n))
        if any(o >= tr for o in offs) and any(o < tr for o in offs) and amin + max(offs) < 1440:
            break
    deps = [divmod(amin + o, 60) for o in offs]
    cat = next(i for i, o in enumerate(offs) if o >= tr)
    catch, w = deps[cat], offs[cat]
    hub = pick(rng, ["Hartley", "Kelso", "Northam", "Stanton", "Marston", "Corran"])
    who = walker(rng, ("the courier", "the tour guide"))
    yo = who.you()

    def build(r):
        A = ft(r, *arr)
        L = and_list([ft(r, *d, twelve=False) for d in deps])
        Q = spin(r, f"<Which connection can {who.subj} make, and how long is the wait|Which train can {who.subj} "
                    f"catch, and how long {who.v('do')} {who.subj} wait>?")
        return lead(r) + pick(r, [
            spin(r, f"{who.S} {who.v('arrive')} in {hub} at {A}. Changing trains takes at least {tr} minutes. "
                    f"Connections leave at {L}. {Q}"),
            spin(r, f"My train gets to {hub} at {A}, and I need {tr} minutes to change. Onward trains leave at {L}. "
                    f"Which one can I catch, and how long do I wait?" if not who.third else
                 f"{who.pos} train gets to {hub} at {A}, and {who.subj} needs {tr} minutes to change. Onward trains "
                 f"leave at {L}. {Q}"),
            spin(r, f"If {who.subj} {who.v('arrive')} at {hub} at {A} and the change needs {tr} minutes, <which "
                    f"onward train works, and what's the wait|which train can {who.subj} make, and after how long a "
                    f"wait>? They leave at {L}."),
            spin(r, f"{Q} Arrival in {hub}: {A}. Minimum change time: {tr} minutes. Departures: {L}."),
        ])

    prog = (f"let arrive = {vt(*arr)}\nlet departures = {tlist(deps)}\n"
            f"let catch = first([t for t in departures where t >= arrive + {tr} min])\n"
            f"answer (leaves: catch, wait: catch - arrive)")
    C = rt(*catch)
    say = sp(rng, f"<The {C}, after {w} minutes.|{yo.S} can make the {C}; the wait is {w} minutes.|"
                  f"The {C} train, {an(w)} {w}-minute wait.|<That's|It's> the {C}, {w} minutes after arriving.|"
                  f"Catch the {C}. {yo.S} {yo.v('wait')} {w} minutes.|The {C} works: {w} minutes in {hub}.|"
                  f"{C}, with {w} minutes to wait.|The first one is at {C}, {w} minutes later.>")

    def late(r2):
        ok = [d for d in range(3, 16) if any(o >= tr + d for o in offs)]
        d = pick(r2, ok)
        c2 = next(dd for dd, o in zip(deps, offs) if o >= tr + d)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> the train is {d} minutes late?|Say it arrives {d} minutes "
                                       f"late. Which one then?|And with {an(d)} {d}-minute delay, which connection?"), r2),
            program=(f"let arrive = {vt(*arr)} + {d} min\nlet departures = {tlist(deps)}\n"
                     f"answer first([t for t in departures where t >= arrive + {tr} min])"),
            expect=vt(*c2),
            say=sp(r2, f"<Then the {rt(*c2)}.|The {rt(*c2)}.|<That's|Then it's> the one at {rt(*c2)}.|"
                       f"{rt(*c2)}.>"))

    clar = None
    if rng.random() < 0.3:
        clar = (spin(rng, f"{who.S} {who.v('arrive')} in {hub} at {ft(rng, *arr)}, and onward trains leave at "
                          f"{and_list([ft(rng, *d, twelve=False) for d in deps])}. {Q0(who)}"),
                spin(rng, "<How long do you need to change trains?|What's the minimum time to change?|How many "
                          "minutes does the change take?>"),
                spin(rng, f"<{tr} minutes.|At least {tr} minutes.|{tr} min.>"))
    return Problem(ask=asks(build, rng), program=prog, expect=f"(leaves: {vt(*catch)}, wait: {w} min)", say=say,
                   follow=[late], clarify=clar)


def Q0(who: Who) -> str:
    return f"Which connection can {who.subj} make, and how long is the wait?"


@family(K_SCH, 2)
def trip_total(rng):
    k = rng.randint(2, 4)
    legs = [rng.choice(range(25, 300, 5)) for _ in range(k)]
    lays = [rng.choice(range(20, 180, 5)) for _ in range(k - 1)]
    total = sum(legs) + sum(lays)
    modes = [pick(rng, ["flight", "train", "bus", "ferry"]) for _ in legs]
    dep = (rng.randint(5, 14), rng.choice(range(0, 60, 5)))

    def build(r):
        pieces = []
        for i, (L, md) in enumerate(zip(legs, modes)):
            X = dur(r, L)[0]
            pieces.append(lc(spin(r, f"<{X} by air|{X} in the air|the flight, {X}>" if md == "flight" else
                                  f"<{X} by {md}|{X} on the {md}|the {md}, {X}>")))
            if i < k - 1:
                pieces.append(lc(spin(r, f"<a wait of {dur(r, lays[i])[0]}|a layover of {dur(r, lays[i])[0]}|"
                                         f"{dur(r, lays[i])[0]} waiting|{dur(r, lays[i])[0]} to change>")))
        P = pick(r, [", ".join(pieces), "; ".join(pieces), and_list(pieces)])
        Q = spin(r, "<How long is the whole trip|How long does the trip take in all|What's the total travel time>, "
                    "in hours and minutes?")
        return lead(r) + pick(r, [
            spin(r, f"My trip is {P}. {Q}"),
            spin(r, f"{Q} It's {P}."),
            spin(r, f"The journey: {P}. {Q}"),
            spin(r, f"If the route is {P}, how long <is that door to door|does it take altogether>, in hours and "
                    f"minutes?"),
            spin(r, f"I'm travelling: {P}. {Q}"),
            spin(r, f"<Here's|This is> my <route|itinerary> home: {P}. <Add it up in hours and minutes.|What does it "
                    f"come to, in hours and minutes?>"),
        ])

    vals = [dur(rng, x)[1] for x in legs]
    lv = [dur(rng, x)[1] for x in lays]
    terms = []
    for i, v in enumerate(vals):
        terms.append(v)
        if i < k - 1:
            terms.append(lv[i])
    prog = pick(rng, [f"let total = {' + '.join(terms)}\nanswer (hours: floor(total / 1 h), minutes: total mod 1 h in min)",
                      f"let travel = {' + '.join(vals)}\nlet waiting = {' + '.join(lv)}\nlet total = travel + waiting\n"
                      f"answer (hours: floor(total / 1 h), minutes: total mod 1 h in min)"])
    h, m = divmod(total, 60)
    say = sp(rng, f"<{hm(total)}.|<It's|That's> {hm(total)} in all.|The whole trip takes {hm(total)}.|"
                  f"{hm(total)} door to door.|<Altogether,|In total,> {hm(total)}.|The trip is {hm(total)} long.|"
                  f"{h} h {m} min.|You'll be travelling for {hm(total)}.>")

    # the arrival is asked for only when it falls on the day of leaving: Veri prints a time of day, and "the next
    # day" would be the reply's own sum
    same_day = [(hh, mm) for hh in range(5, 15) for mm in range(0, 60, 5) if hh * 60 + mm + total < 24 * 60]
    if same_day:
        dep = rng.choice(same_day)

    def arrival(r2):
        a = add(*dep, total)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if I leave at|Leaving at|If it starts at> {fft(r, *dep)}, when do I "
                                       f"arrive?|What time do I get there if I set off at {fft(r, *dep)}?"), r2),
            program=f"answer {vt(*dep)} + {' + '.join(terms)}", expect=vt(*a),
            say=sp(r2, f"<At {rt(*a)}.|You arrive at {rt(*a)}.|{rt(*a)}.|You'd get in at {rt(*a)}.>"))

    def waiting(r2):
        wt = sum(lays)
        return Problem(
            ask=asks(lambda r: fask(r, "<How much of that is waiting?|And how long do I spend waiting?|What's the "
                                       "total waiting time?>"), r2),
            program=(f"let waiting = {' + '.join(lv)}\n"
                     f"answer (total: waiting in min, hours: floor(waiting / 1 h), minutes: waiting mod 1 h in min)"),
            expect=f"(total: {wt} min, hours: {wt // 60}, minutes: {wt % 60} min)",
            say=sp(r2, f"<{wt} minutes.|<You wait|That's> {wt} minutes.|{hm(wt)} of waiting." +
                       (f"|{wt} minutes, or {hm(wt)}, of waiting.>" if wt >= 60 else ">")))

    return Problem(ask=asks(build, rng), program=prog, expect=f"(hours: {h}, minutes: {m} min)", say=say,
                   follow=[arrival, waiting] if same_day else [waiting])


TASKS = [("shower and dress", 25, 40), ("drive to the airport", 30, 90), ("cook dinner", 30, 80),
         ("pack", 15, 45), ("bake the cake", 40, 90), ("finish the report", 60, 180), ("walk to the station", 10, 30),
         ("ice the cake", 15, 30), ("load the van", 30, 75), ("set up the stall", 20, 60), ("check in", 20, 45),
         ("print the slides", 10, 20), ("clean the flat", 45, 120), ("eat breakfast", 10, 25)]


@family(K_SCH, 3)
def latest_start(rng):
    k = rng.randint(2, 4)
    tasks = rng.sample(TASKS, k)
    mins = [rng.choice(range(lo, hi + 1, 5)) for _, lo, hi in tasks]
    dl = (rng.randint(8, 22), rng.choice(range(0, 60, 15)))
    total = sum(mins)
    st = add(*dl, -total)
    who = walker(rng, ("the caterer", "the team"))
    yo = who.you()
    by = pick(rng, ["be done", "be finished", "be ready", "have it all done"])

    def build(r):
        parts = [f"{t} ({dur(r, x)[0]})" for (t, _, _), x in zip(tasks, mins)]
        T = ft(r, *dl)
        L = and_list(parts)
        Q = spin(r, f"<What is the latest|What's the latest time|When, at the latest,> {who.subj} <can|could> "
                    f"start?".replace("When, at the latest, I can", "When, at the latest, can I"))
        Q = Q.replace(f"When, at the latest, {who.subj} can", f"When, at the latest, can {who.subj}") \
             .replace(f"When, at the latest, {who.subj} could", f"When, at the latest, could {who.subj}")
        return lead(r) + pick(r, [
            spin(r, f"{who.S} <{who.v('have')}|{who.v('need')}> to {L}, one after the other, and must {by} by {T}. "
                    f"{Q}"),
            spin(r, f"By {T} {who.subj} must {by}. Still to do: {L}. {Q}"),
            spin(r, f"If {who.subj} must {L} and {by} by {T}, what's the latest start time?"),
            spin(r, f"{Q} The jobs are {L}, done one at a time, and the deadline is {T}."),
            ask_q(r, spin(r, f"Deadline {T}. Jobs: {L}. {Q}"),
                  spin(r, f"the latest time {who.subj} can start, if {who.subj} <{who.v('have')}|{who.v('need')}> "
                          f"to {L} before {T}")),
            spin(r, f"Working backwards from {T}: {who.subj} <{who.v('have')}|{who.v('need')}> to {L}. "
                    f"<When must {who.subj} begin|What time should {who.subj} start at the latest>?"),
        ])

    dv = [dur(rng, x)[1] for x in mins]
    prog = pick(rng, [f"answer {vt(*dl)} - ({' + '.join(dv)})",
                      f"let deadline = {vt(*dl)}\nlet work = {' + '.join(dv)}\nanswer deadline - work"])
    S = rt(*st)
    say = sp(rng, f"<By {S} at the latest.|{S}.|<Start|Begin> no later than {S}.|The latest start is {S}.|"
                  f"{yo.S} <must|need to> start by {S}.|<That's|It's> {S}.|At {S}, no later.|"
                  f"Counting back from the deadline, start at {S}.>").replace("You need to start", "You need to start")
    if who.third and "need to" in say:
        say = say.replace(f"{who.S} need to", f"{who.S} needs to")

    def extra(r2, dl=dl):
        t2 = pick(r2, [t for t in TASKS if t not in tasks])
        x2 = r2.choice(range(t2[1], t2[2] + 1, 5))
        s2 = add(*dl, -total - x2)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if|What if> {who.subj} also <{who.v('have')} to|{who.v('need')} to> "
                                       f"{t2[0]}, which takes {dur(r, x2)[0]}?|Add one more job: {t2[0]}, "
                                       f"{dur(r, x2)[0]}. The latest start now?"), r2),
            program=f"answer {vt(*dl)} - ({' + '.join(dv + [dur(r2, x2)[1]])})", expect=vt(*s2),
            say=sp(r2, f"<Then {rt(*s2)}.|{rt(*s2)}.|<Start|Begin> by {rt(*s2)} then.|The latest start becomes "
                       f"{rt(*s2)}.>"))

    def moved(r2):
        dd = pick(r2, [-30, -15, 15, 30, 45, 60])
        d2 = add(*dl, dd)
        s2 = add(*d2, -total)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if the deadline is|What if it has to be done by|Suppose the deadline "
                                       f"moves to> {fft(r, *d2)}?"), r2),
            program=f"answer {vt(*d2)} - ({' + '.join(dv)})", expect=vt(*s2),
            say=sp(r2, f"<Then {rt(*s2)}.|{rt(*s2)}.|Then start by {rt(*s2)}.>"),
            follow=[lambda r3: extra(r3, d2)])

    clar = None
    if rng.random() < 0.3:
        parts = and_list([f"{t} ({dur(rng, x)[0]})" for (t, _, _), x in zip(tasks, mins)])
        clar = (spin(rng, f"{who.S} <{who.v('have')}|{who.v('need')}> to {parts}, one after the other. What's the "
                          f"latest {who.subj} can start?"),
                spin(rng, "<By when does it all have to be done?|What's the deadline?|When must it be finished?>"),
                spin(rng, f"<By {ft(rng, *dl)}.|{ft(rng, *dl)}.|It has to be done by {ft(rng, *dl)}.>"))
    return Problem(ask=asks(build, rng), program=prog, expect=vt(*st), say=say, follow=[extra, moved], clarify=clar)


def _span(rng, lo=8, hi=19):
    s = rng.randint(lo * 4, hi * 4) * 15
    e = s + rng.choice(range(30, 181, 15))
    return divmod(s, 60), divmod(min(e, 23 * 60 + 45), 60)


@family(K_SCH, 2)
def bookings_overlap(rng):
    a = _span(rng)
    if rng.random() < 0.5:
        s = a[0][0] * 60 + a[0][1] + rng.choice(range(-90, 120, 15))
        s = max(8 * 60, s)
        b = (divmod(s, 60), divmod(s + rng.choice(range(30, 151, 15)), 60))
    else:
        b = _span(rng)
    if rng.random() < 0.15:
        b = (a[1], add(*a[1], 60))
    am = [x[0] * 60 + x[1] for x in a]
    bm = [x[0] * 60 + x[1] for x in b]
    clash = am[0] < bm[1] and bm[0] < am[1]
    ev1, ev2 = rng.sample(["the yoga class", "the board meeting", "the birthday party", "the choir practice",
                           "the job interview", "the workshop", "the book club", "the training session"], 2)
    room = pick(rng, ["the hall", "room 4", "the studio", "the meeting room", "the gym"])

    def build(r):
        A = f"{ft(r, *a[0])} to {ft(r, *a[1])}"
        B = f"{ft(r, *b[0])} to {ft(r, *b[1])}"
        Q = spin(r, "<Do the two bookings overlap|Do they clash|Is there a clash>?")
        return lead(r) + pick(r, [
            spin(r, f"{cap(room)} is booked for {ev1} from {A}, and for {ev2} from {B}. {Q}"),
            spin(r, f"{cap(ev1)} runs {A} and {ev2} runs {B}, both in {room}. {Q}"),
            spin(r, f"If {ev1} has {room} from {A} and {ev2} from {B}, do the bookings overlap?"),
            spin(r, f"{Q} {cap(ev1)}: {A}. {cap(ev2)}: {B}."),
            ask_q(r, spin(r, f"Two bookings for {room}: {A} and {B}. {Q}"),
                  spin(r, f"whether a booking from {A} clashes with one from {B}")),
            spin(r, f"I've booked {room} from {A}, and someone wants it from {B}. Is that a clash?"),
        ])

    prog = (f"let first_booking = (start: {vt(*a[0])}, end: {vt(*a[1])})\n"
            f"let second_booking = (start: {vt(*b[0])}, end: {vt(*b[1])})\n"
            f"answer first_booking.start < second_booking.end and second_booking.start < first_booking.end")
    if clash:
        say = sp(rng, "<Yes, they overlap.|Yes.|Yes, they clash.|They do overlap.|Yes, there's a clash.|"
                      "They clash, yes.|Yes: one starts before the other ends.|Unfortunately yes.>")
    else:
        say = sp(rng, "<No, they don't overlap.|No.|No clash.|They don't clash.|No, they fit.|"
                      "No: one ends before the other starts.|No, both can go ahead.|There's no overlap.>")

    def how_long(r2):
        o = min(am[1], bm[1]) - max(am[0], bm[0])
        return Problem(
            ask=asks(lambda r: fask(r, "<By how many minutes do they overlap?|How long is the overlap?|For how long "
                                       "do they clash?|How many minutes do they share?>"), r2),
            program=(f"let first_booking = (start: {vt(*a[0])}, end: {vt(*a[1])})\n"
                     f"let second_booking = (start: {vt(*b[0])}, end: {vt(*b[1])})\n"
                     f"answer min(first_booking.end, second_booking.end) - max(first_booking.start, "
                     f"second_booking.start)"),
            expect=f"{o} min",
            say=sp(r2, f"<{o} minutes.|<They overlap|They clash> for {o} minutes.|<That's|It's> {o} min.|"
                       f"An overlap of {o} minutes.>"), also=[o // 60, o % 60])

    def gap(r2):
        g = max(am[0], bm[0]) - min(am[1], bm[1])
        return Problem(
            ask=asks(lambda r: fask(r, "<How long is the gap between them?|How much time is there in between?|"
                                       "And how long between the two?>"), r2),
            program=(f"let first_booking = (start: {vt(*a[0])}, end: {vt(*a[1])})\n"
                     f"let second_booking = (start: {vt(*b[0])}, end: {vt(*b[1])})\n"
                     f"answer max(first_booking.start, second_booking.start) - min(first_booking.end, "
                     f"second_booking.end)"),
            expect=f"{g} min",
            say=sp(r2, f"<{g} minutes.|<There are|That's> {g} minutes in between.|A gap of {g} min.>"
                   if g else "<None: one ends just as the other starts.|0 minutes: they meet exactly.>"),
            also=[g // 60, g % 60])

    return Problem(ask=asks(build, rng), program=prog, expect="true" if clash else "false", say=say,
                   follow=[how_long] if clash else [gap])


@family(K_SCH, 2)
def overlapping_pairs(rng):
    k = rng.randint(3, 5)
    evs = rng.sample(["yoga", "choir", "chess", "pottery", "karate", "drama", "book club", "coding", "dance",
                      "first aid"], k)
    spans = [_span(rng, 9, 18) for _ in evs]
    mins = [[x[0] * 60 + x[1] for x in sp_] for sp_ in spans]
    pairs = [(i, j) for i, j in combinations(range(k), 2)
             if mins[i][0] < mins[j][1] and mins[j][0] < mins[i][1]]
    n = len(pairs)
    room = pick(rng, ["the community hall", "the studio", "the school gym", "room 2"])

    def build(r):
        facts = [f"{e} from {ft(r, *s_[0], twelve=False)} to {ft(r, *s_[1], twelve=False)}"
                 for e, s_ in zip(evs, spans)]
        F = pick(r, ["; ".join(facts), and_list(facts), ", ".join(facts)])
        Q = spin(r, "<How many pairs of bookings overlap|How many pairs clash|How many clashes are there, counting "
                    "each pair once>?")
        return lead(r) + pick(r, [
            spin(r, f"{cap(room)} has these bookings: {F}. {Q}"),
            spin(r, f"Bookings for {room} today: {F}. {Q}"),
            spin(r, f"{Q} The bookings are {F}."),
            spin(r, f"If {room} is booked for {F}, how many pairs of bookings overlap?"),
            ask_q(r, spin(r, f"Here are the bookings: {F}. {Q}"),
                  spin(r, f"how many pairs of these bookings overlap: {F}")),
        ])

    items = ", ".join(f'(name: "{e}", start: {vt(*s_[0])}, end: {vt(*s_[1])})' for e, s_ in zip(evs, spans))
    prog = (f"let bookings = [{items}]\nanswer count p in combinations(bookings, 2) where "
            f"get(p, 1).start < get(p, 2).end and get(p, 2).start < get(p, 1).end")
    say = sp(rng, f"<{plural(n, 'pair')}.|{plural(n, 'pair')} overlap.|<There are|I count> {plural(n, 'clash', 'clashes')}.|"
                  f"{n} of the pairs clash.|<So|That's> {n}.|{plural(n, 'pair')} of bookings overlap.|"
                  f"The answer is {n}.|{n}, counting each pair once.>").replace("1 pairs", "1 pair")
    if n == 0:
        say = sp(rng, "<None of them overlap.|0 pairs.|No clashes at all.|There are 0 clashes.|Nothing overlaps.|"
                      "Zero: every booking fits.|No pair overlaps.|0.>")

    def which(r2):
        e = pick(r2, evs)
        i = evs.index(e)
        yes = any(i in p for p in pairs)
        return Problem(
            ask=asks(lambda r: fask(r, f"<Does {e} clash with anything?|Does anything clash with {e}?|Does anything "
                                       f"overlap {e}?|Is there a clash with {e}?>"), r2),
            program=(f"let bookings = [{items}]\nlet mine = first([b for b in bookings where b.name = \"{e}\"])\n"
                     f"answer some b in bookings: b.name != \"{e}\" and b.start < mine.end and mine.start < b.end"),
            expect="true" if yes else "false",
            say=sp(r2, f"<Yes, {e} clashes with something.|Yes.|Yes, there's an overlap.>" if yes else
                       f"<No, {e} is clear.|No.|No, nothing overlaps {e}.>"))

    return Problem(ask=asks(build, rng), program=prog, expect=str(n), say=say, follow=[which])


@family(K_SCH, 2)
def buses_between(rng):
    k = pick(rng, [10, 12, 15, 20, 30])
    f = (rng.randint(5, 7), rng.choice(range(0, 30, 5)))
    fm = f[0] * 60 + f[1]
    last_m = fm + k * rng.randint(30, (23 * 60 - fm) // k)
    last = divmod(last_m, 60)
    a = rng.randint(fm // 15 + 1, (last_m - 60) // 15) * 15
    b = a + rng.choice(range(30, 241, 15))
    b = min(b, last_m)
    A, B = divmod(a, 60), divmod(b, 60)
    n = sum(1 for t in range(fm, last_m + 1, k) if a <= t <= b)
    mode = pick(rng, ["bus", "tram", "shuttle", "train"])
    modes = plural(2, mode)[2:]

    def build(r):
        Q = spin(r, f"How many {modes} leave between {ft(r, *A)} and {ft(r, *B)}<, both included|, counting both "
                    f"ends|, including any at those exact times>?")
        R = spin(r, f"<The first {mode} leaves at {ft(r, *f)} and the last at {ft(r, *last)}, one every "
                    f"{k} minutes|{cap(modes)} run every {k} minutes from {ft(r, *f)} to {ft(r, *last)}|"
                    f"{an(mode).capitalize()} {mode} leaves every {k} minutes, from {ft(r, *f)} until {ft(r, *last)}>")
        return lead(r) + pick(r, [spin(r, f"{R}. {Q}"), spin(r, f"{Q} {R}."),
                                  spin(r, f"If {lc(R)}, {lc(Q)}"),
                                  ask_q(r, spin(r, f"{R}. {Q}"), spin(r, f"how many {modes} leave between {ft(r, *A)} "
                                                                         f"and {ft(r, *B)}, both included, if {lc(R)}")),
                                  spin(r, f"<The timetable says:|According to the timetable,> {lc(R)}. {Q}")])

    prog = pick(rng, [
        f"let departures = [{vt(*f)} + i * {k} min for i in 0..({vt(*last)} - {vt(*f)}) / {k} min]\n"
        f"answer count t in departures where t >= {vt(*A)} and t <= {vt(*B)}",
        f"let first_one = {vt(*f)}\nlet departures = [first_one + i * {k} min for i in 0..({vt(*last)} - first_one) / "
        f"{k} min]\nanswer count t in departures where t >= {vt(*A)} and t <= {vt(*B)}"])
    say = sp(rng, f"<{plural(n, mode)}.|{plural(n, mode)} leave in that window.|<That's|There are> {plural(n, mode)}.|"
                  f"{n} of them.|<So|I count> {n}.|{plural(n, mode)} leave then.|{n} departures.|The answer is {n}.>")

    def total(r2):
        t = (last_m - fm) // k + 1
        return Problem(
            ask=asks(lambda r: fask(r, f"<And how many leave in the whole day?|How many {modes} run in all?|"
                                       f"What's the total for the day, first to last?|And from the first to the "
                                       f"last, how many is that?|How many departures are there all day?|Can you "
                                       f"count all of them, first to last?|In total, how many {modes} leave?>"), r2),
            program=f"answer ({vt(*last)} - {vt(*f)}) / {k} min + 1", expect=str(t),
            say=sp(r2, f"<{t} in all.|{plural(t, mode)} a day.|<That's|There are> {plural(t, mode)}.>"))

    return Problem(ask=asks(build, rng), program=prog, expect=str(n), say=say, follow=[total])


CHORES = ["mow the lawn", "wash the car", "do the laundry", "paint the fence", "clean the windows", "vacuum",
          "weed the garden", "fix the shelf", "wash the dishes", "sort the post", "iron the shirts", "clear the gutter"]


@family(K_SCH, 2)
def jobs_in_sequence(rng):
    k = rng.randint(2, 5)
    jobs = rng.sample(CHORES, k)
    mins = [rng.choice(range(10, 121, 5)) for _ in jobs]
    st = (rng.randint(7, 15), rng.choice(range(0, 60, 5)))
    end = add(*st, sum(mins))
    who = walker(rng, ("the handyman", "the cleaner"))
    yo = who.you()

    def build(r):
        L = and_list([f"{j} ({dur(r, x)[0]})" for j, x in zip(jobs, mins)])
        T = ft(r, *st)
        Q = spin(r, f"<When will {who.subj} finish|What time will {who.subj} be done|When {who.v('be')} "
                    f"{who.subj} finished>?".replace(f"When {who.v('be')} {who.subj} finished",
                                                     f"When will {who.subj} be finished"))
        return lead(r) + pick(r, [
            spin(r, f"{who.S} <{who.v('start')}|{who.v('begin')}> at {T} and <{who.v('have')}|{who.v('want')}> to "
                    f"{L}, one after another. {Q}"),
            spin(r, f"Starting at {T}, {who.subj} will {L}, in that order, with no breaks. {Q}"),
            spin(r, f"If {who.subj} <{who.v('start')}|{who.v('get')} going> at {T} and <{who.v('do')}|then "
                    f"{who.v('do')}> these jobs back to back: {L}, when <is everything done|{who.v('do')} "
                    f"{who.subj} finish>?"),
            spin(r, f"{Q} The jobs are {L}, done one after the other from {T}."),
            ask_q(r, spin(r, f"Jobs for today, starting at {T}: {L}. {Q}"),
                  spin(r, f"when {who.subj} will finish, starting at {T} with {L} back to back")),
        ])

    dv = [dur(rng, x)[1] for x in mins]
    prog = pick(rng, [f"answer {vt(*st)} + {' + '.join(dv)}",
                      f"let start = {vt(*st)}\nlet work = {' + '.join(dv)}\nanswer start + work"])
    E = rt(*end)
    say = sp(rng, f"<At {E}.|{yo.S}'ll be done at {E}.|By {E}.|{E}.|<That's|It's> {E}.|Everything is done at {E}.|"
                  f"The last job ends at {E}.|{yo.S} <finish|finishes> at {E}.>").replace("I finishes", "I finish") \
        .replace("You finishes", "You finish")
    if who.third:
        say = say.replace(f"{who.S} finish at", f"{who.S} finishes at")

    def when_starts(r2):
        j = r2.randint(2, k) if k > 1 else 1
        s2 = add(*st, sum(mins[:j - 1]))
        return Problem(
            ask=asks(lambda r: fask(r, f"<When does|What time does> the {ordinal(j)} job, {jobs[j - 1]}, start?|"
                                       f"And when does the {ordinal(j)} job start?|At what time <does|will> "
                                       f"{who.subj} <begin|start> the {ordinal(j)} job?"
                                    .replace("does I begin", "do I begin").replace("does I start", "do I start")),
                     r2),
            program=f"answer {vt(*st)} + {' + '.join(dv[:j - 1])}", expect=vt(*s2),
            say=sp(r2, f"<At {rt(*s2)}.|{rt(*s2)}.|That starts at {rt(*s2)}.>"))

    def breaks(r2):
        b = pick(r2, [5, 10, 15])
        e2 = add(*end, b * (k - 1))
        return Problem(
            ask=asks(lambda r: fask(r, f"<And with|What if there's> {an(b)} {b}-minute break between jobs?|Add {an(b)} {b}-minute "
                                       f"break after each job except the last. When <is it|does it all> finish?"), r2),
            program=(f"let jobs = [{', '.join(dv)}]\n"
                     f"answer {vt(*st)} + sum(jobs) + (length(jobs) - 1) * {b} min"), expect=vt(*e2),
            say=sp(r2, f"<Then at {rt(*e2)}.|{rt(*e2)}.|<That moves it to|Then it ends at> {rt(*e2)}.>"),
            keep=[])

    return Problem(ask=asks(build, rng), program=prog, expect=vt(*end), say=say,
                   follow=[when_starts, breaks] if k > 1 else [breaks])


@family(K_SCH, 2)
def two_people_jobs(rng):
    a_, b_ = people(rng, 2)
    k = rng.randint(4, 6)
    jobs = rng.sample(CHORES, k)
    mins = [rng.choice(range(10, 91, 5)) for _ in jobs]
    tot = sum(mins)
    best = min(max(sum(c), tot - sum(c)) for r_ in range(k + 1) for c in combinations(mins, r_))

    def build(r):
        L = and_list([f"{j} ({x} min)" for j, x in zip(jobs, mins)])
        Q = spin(r, "<What is the earliest they can be done|How soon can they finish|What's the shortest time "
                    "until both are done>, in minutes?")
        return lead(r) + pick(r, [
            spin(r, f"{a_} and {b_} share these jobs: {L}. Each job is done by one person, and they work at the same "
                    f"time. {Q}"),
            spin(r, f"There are {k} jobs: {L}. {a_} and {b_} split them, each doing jobs one after another. {Q}"),
            spin(r, f"If {a_} and {b_} split these jobs between them as well as they can, how many minutes until "
                    f"both are done? The jobs: {L}."),
            spin(r, f"{Q} {a_} and {b_} work side by side on these jobs: {L}. A job isn't split."),
            ask_q(r, spin(r, f"Two people, {a_} and {b_}, divide up these jobs: {L}. {Q}"),
                  spin(r, f"how fast {a_} and {b_} can finish these jobs, if they split them between them: {L}")),
        ])

    prog = (f"let jobs = [{', '.join(map(str, mins))}]\nlet total = sum(jobs)\n"
            f"answer min([max(sum(part), total - sum(part)) for part in subsets(jobs)]) * 1 min")
    say = sp(rng, f"<{best} minutes.|In {best} minutes.|<They can be done|Both can finish> in {best} minutes.|"
                  f"<The best split takes|The best they can do is> {best} minutes.|{best} min, with a good split.|"
                  f"<So|That's> {best} minutes.|The busier one works {best} minutes.|It takes {best} minutes at best.>")

    def alone(r2):
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if {a_} does them all alone?|How long would one person take alone?|"
                                       f"What if {b_} is ill and {a_} does everything?>"), r2),
            program=f"answer ({' + '.join(map(str, mins))}) * 1 min", expect=f"{tot} min",
            say=sp(r2, f"<{tot} minutes.|Alone, {tot} minutes.|<That's|Then it's> {tot} minutes.>"),
            also=[tot // 60, tot % 60])

    return Problem(ask=asks(build, rng), program=prog, expect=f"{best} min", say=say, follow=[alone])


DISHES = [("the roast", 60, 150), ("the potatoes", 30, 60), ("the rice", 15, 25), ("the soup", 20, 45),
          ("the pie", 35, 60), ("the vegetables", 10, 25), ("the bread", 25, 45), ("the lasagne", 40, 70),
          ("the curry", 30, 60), ("the pasta", 10, 15)]


@family(K_SCH, 2)
def dishes_ready_together(rng):
    k = rng.randint(2, 4)
    ds = rng.sample(DISHES, k)
    mins = [rng.choice(range(lo, hi + 1, 5)) for _, lo, hi in ds]
    serve = (rng.randint(12, 21), rng.choice(range(0, 60, 15)))
    starts = [add(*serve, -x) for x in mins]
    who = walker(rng, ("the chef", "the cook"))

    def build(r):
        L = and_list([f"{d} take{'s' if not d.endswith('s') else ''} {dur(r, x)[0]}" for (d, _, _), x in zip(ds, mins)])
        L = L.replace("the vegetables take", "the vegetables take").replace("the potatoes take", "the potatoes take")
        T = ft(r, *serve)
        Q = spin(r, "<When should each one go on|What time should each start|When does each dish need to start>?")
        return lead(r) + pick(r, [
            spin(r, f"Dinner is at {T}, and everything should be ready at once. {cap(L)}. {Q}"),
            spin(r, f"{who.S} <{who.v('want')}|{who.v('need')}> {and_list([d for d, _, _ in ds])} ready together at "
                    f"{T}. {cap(L)}. {Q}"),
            spin(r, f"If {L}, and all must be ready at {T}, when does each one start?"),
            spin(r, f"{Q} We eat at {T}; {L}."),
            ask_q(r, spin(r, f"Serving time is {T}. {cap(L)}. {Q}"),
                  spin(r, f"when to start each dish so all are ready at {T}, if {L}")),
        ])

    dv = [dur(rng, x)[1] for x in mins]
    prog = pick(rng, [f"answer [{vt(*serve)} - d for d in [{', '.join(dv)}]]",
                      f"let serve = {vt(*serve)}\nlet cooking = [{', '.join(dv)}]\nanswer [serve - d for d in cooking]"])
    parts = [f"{d} at {rt(*s_)}" for (d, _, _), s_ in zip(ds, starts)]
    say = sp(rng, f"<Start {and_list(parts)}.|{cap(and_list(parts))}.|Put on {and_list(parts)}.|"
                  f"<In order:|Times:> {and_list(parts)}.|{cap(and_list(parts))}, and all are ready together.|"
                  f"Begin {and_list(parts)}.|The start times are: {and_list(parts)}.|<So|Then> {and_list(parts)}.>")

    def first(r2):
        i = mins.index(max(mins))
        return Problem(
            ask=asks(lambda r: fask(r, "<So what's the first thing to start, and when?|When do I start cooking at "
                                       "all?|What time does the cooking begin?>"), r2),
            program=f"answer {vt(*serve)} - max([{', '.join(dv)}])", expect=vt(*starts[i]),
            say=sp(r2, f"<At {rt(*starts[i])}, with {ds[i][0]}.|{rt(*starts[i])}: {ds[i][0]} "
                       f"{'go' if ds[i][0].endswith('s') else 'goes'} first.|"
                       f"Start {ds[i][0]} at {rt(*starts[i])}.>"))

    def later(r2):
        dd = pick(r2, [15, 30, 45])
        s2 = add(*serve, dd)
        st2 = [add(*s2, -x) for x in mins]
        return Problem(
            ask=asks(lambda r: fask(r, f"<And if dinner moves to|What if we eat at|Suppose we serve at> "
                                       f"{fft(r, *s2)}?"), r2),
            program=f"answer [{vt(*s2)} - d for d in [{', '.join(dv)}]]", expect=tlist(st2),
            say=sp(r2, f"<Then {and_list([rt(*x) for x in st2])}.|{cap(and_list([rt(*x) for x in st2]))}.>"),
            follow=[first2(s2)])

    def first2(s2):
        def f(r2):
            i = mins.index(max(mins))
            t = add(*s2, -mins[i])
            return Problem(
                ask=asks(lambda r: fask(r, "<And the first thing goes on when?|So when does the cooking begin now?>"),
                         r2),
                program=f"answer {vt(*s2)} - max([{', '.join(dv)}])", expect=vt(*t),
                say=sp(r2, f"<At {rt(*t)}.|{rt(*t)}, with {ds[i][0]}.>"))
        return f

    clar = None
    if rng.random() < 0.3:
        L = and_list([f"{d} take{'s' if not d.endswith('s') else ''} {dur(rng, x)[0]}" for (d, _, _), x in zip(ds, mins)])
        clar = (spin(rng, f"{cap(L)}. I want them all ready at the same time. When should each start?"),
                spin(rng, "<What time do you want to eat?|When should everything be ready?|What's the serving time?>"),
                spin(rng, f"<At {ft(rng, *serve)}.|{ft(rng, *serve)}.|We eat at {ft(rng, *serve)}.>"))
    return Problem(ask=asks(build, rng), program=prog, expect=tlist(starts), say=say, follow=[first, later],
                   clarify=clar)


@family(K_SCH, 2)
def round_robin(rng):
    n = rng.randint(3, 16)
    what = pick(rng, [("teams", "team"), ("players", "player"), ("clubs", "club"), ("schools", "school")])
    games, rounds = n * (n - 1) // 2, (n - 1 if n % 2 == 0 else n)
    sport = pick(rng, ["chess", "football", "tennis", "table tennis", "quiz", "darts"])

    def build(r):
        Q = spin(r, "<How many games are there, and how many rounds|How many games and how many rounds does it take>"
                    "<?|, if in each round everyone plays at most once?>")
        return lead(r) + pick(r, [
            spin(r, f"{n} {what[0]} play {an(sport)} {sport} round robin: every {what[1]} plays every other {what[1]} once. {Q}"),
            spin(r, f"In {an(sport)} {sport} league of {n} {what[0]}, each pair meets once. {Q}"),
            spin(r, f"If {n} {what[0]} each play all the others once, how many games is that, and how many rounds "
                    f"are needed with each {what[1]} playing at most once a round?"),
            spin(r, f"{Q} It's a round robin with {n} {what[0]}."),
            ask_q(r, spin(r, f"Round robin, {n} {what[0]}, everyone meets everyone once. {Q}"),
                  spin(r, f"how many games and rounds a round robin of {n} {what[0]} needs")),
        ])

    prog = pick(rng, [f"answer (games: binomial({n}, 2), rounds: if {n} mod 2 = 0 then {n} - 1 else {n})",
                      f"let size = {n}\nanswer (games: size * (size - 1) / 2, rounds: if size mod 2 = 0 then size - 1 "
                      f"else size)"])
    say = sp(rng, f"<{games} games over {rounds} rounds.|{plural(games, 'game')} in {plural(rounds, 'round')}.|"
                  f"<There are|That's> {plural(games, 'game')} and {plural(rounds, 'round')}.|"
                  f"{plural(rounds, 'round')}, {plural(games, 'game')} in all.|It takes {plural(rounds, 'round')} "
                  f"and {plural(games, 'game')}.|<So|In total,> {games} games and {rounds} rounds.>")
    if n % 2:
        say = say[:-1] + f"; each round one {what[1]} sits out."

    def twice(r2):
        return Problem(
            ask=asks(lambda r: fask(r, "<And if everyone plays everyone twice, home and away?|What if each pair "
                                       "meets twice?|How many games with a return match for every pair?>"), r2),
            program=f"answer 2 * binomial({n}, 2)", expect=str(2 * games),
            say=sp(r2, f"<{2 * games} games.|Then {2 * games} games.|<That's|It doubles to> {2 * games}.>"))

    def more(r2):
        n2 = n + r2.randint(1, 4)
        g2, r_2 = n2 * (n2 - 1) // 2, (n2 - 1 if n2 % 2 == 0 else n2)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And with|What about|And if there are> {n2} {what[0]}?|Same, but {n2} "
                                       f"{what[0]}?"), r2),
            program=f"answer (games: binomial({n2}, 2), rounds: if {n2} mod 2 = 0 then {n2} - 1 else {n2})",
            expect=f"(games: {g2}, rounds: {r_2})",
            say=sp(r2, f"<{g2} games over {r_2} rounds.|Then {plural(g2, 'game')} and {plural(r_2, 'round')}.|"
                       f"{plural(r_2, 'round')}, {g2} games.>"), follow=[twice2(n2)])

    def twice2(n2):
        def f(r2):
            return Problem(
                ask=asks(lambda r: fask(r, "<And twice each?|With return games?|And if each pair meets twice?>"), r2),
                program=f"answer 2 * binomial({n2}, 2)", expect=str(n2 * (n2 - 1)),
                say=sp(r2, f"<{n2 * (n2 - 1)} games.|Then {n2 * (n2 - 1)}.>"))
        return f

    return Problem(ask=asks(build, rng), program=prog, expect=f"(games: {games}, rounds: {rounds})", say=say,
                   follow=[twice, more])


@family(K_SCH, 2)
def on_shift(rng):
    k = rng.randint(3, 6)
    names = people(rng, k)
    shifts = []
    for _ in names:
        s = rng.randint(0, 16)
        shifts.append((s, min(s + rng.randint(4, 9), 24)))
    edges = {x for se in shifts for x in se}
    h = pick(rng, [x for x in range(min(s for s, _ in shifts), max(e for _, e in shifts)) if x not in edges] or
             [min(s for s, _ in shifts)])
    on = [n for n, (s, e) in zip(names, shifts) if s <= h < e]
    place_ = pick(rng, ["the café", "the warehouse", "the hospital ward", "the help desk", "the shop", "the hotel desk"])

    def hh(x):
        return "24:00" if x == 24 else f"{x}:00"

    def build(r):
        facts = [f"{n} {hh(s)} to {hh(e)}" for n, (s, e) in zip(names, shifts)]
        F = pick(r, ["; ".join(facts), and_list(facts), ", ".join(facts)])
        Q = spin(r, f"How many people are <working|on shift|at work> at {h}:00?")
        return lead(r) + pick(r, [
            spin(r, f"Shifts at {place_} today: {F}. {Q}"),
            spin(r, f"{Q} The shifts are {F}. A shift starting at {h}:00 counts; one ending then doesn't."),
            spin(r, f"At {place_} the shifts are {F}. <Counting someone who starts at {h}:00 but not someone who "
                    f"leaves then,|With anyone starting at {h}:00 counted and anyone leaving then not,> how many are "
                    f"working at {h}:00?"),
            spin(r, f"If the rota is {F}, how many people are on at {h}:00?"),
            ask_q(r, spin(r, f"Today's rota: {F}. {Q}"),
                  spin(r, f"how many people are working at {h}:00, if the rota is {F}")),
        ])

    sv = ", ".join(f"(start: {s}, finish: {e})" for s, e in shifts)
    prog = pick(rng, [f"let shifts = [{sv}]\nanswer count s in shifts where s.start <= {h} and {h} < s.finish",
                      f"let shifts = [{sv}]\nlet hour = {h}\nanswer count s in shifts where s.start <= hour and hour "
                      f"< s.finish"])
    n = len(on)
    say = sp(rng, f"<{plural(n, 'person', 'people')}.|<There are|That's> {plural(n, 'person', 'people')}.|"
                  f"{plural(n, 'person', 'people')} on shift.|<So|Then> {n}.|{n} of them are working.|I count {n}.|"
                  f"At {h}:00 there are {plural(n, 'person', 'people')} working.|{n} at work.>"
                  ).replace("There are 1 person", "There is 1 person").replace("there are 1 person",
                                                                                "there is 1 person")

    def who(r2):
        ids = ", ".join(f'(name: "{nm}", start: {s}, finish: {e})' for nm, (s, e) in zip(names, shifts))
        return Problem(
            ask=asks(lambda r: fask(r, f"<Who is working then?|And who is on at {h}:00?|Which people are working "
                                       f"then?|Can you name them?|Who exactly?>"), r2),
            program=f"let shifts = [{ids}]\nanswer [s.name for s in shifts where s.start <= {h} and {h} < s.finish]",
            expect=vlist(on),
            say=sp(r2, f"<{and_list(on)}.|<It's|That's> {and_list(on)}.|{and_list(on)} are on.>" if on else
                       "<Nobody.|No one is working then.>").replace(" are on.", " is on." if len(on) == 1 else " are on."))

    def other_hour(r2):
        h2 = pick(r2, [x for x in range(0, 24) if x != h and x not in edges] or [h])
        n2 = sum(1 for s, e in shifts if s <= h2 < e)
        return Problem(
            ask=asks(lambda r: fask(r, f"<And at {h2}:00?|What about {h2}:00?|How many at {h2}:00?>"), r2),
            program=f"let shifts = [{sv}]\nanswer count s in shifts where s.start <= {h2} and {h2} < s.finish",
            expect=str(n2),
            say=sp(r2, f"<{n2}.|<Then|At {h2}:00 it's> {n2}.|{plural(n2, 'person', 'people')}.>"), also=[0])

    return Problem(ask=asks(build, rng), program=prog, expect=str(n), say=say, follow=[who, other_hour], also=[0])

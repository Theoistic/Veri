"""Decisions (yes/no and which-is-better, settled by a computation) and rates (so much per so much)."""

from __future__ import annotations

import math
import re
from fractions import Fraction as F

from core import NAMES, Problem, an, dec, family, pick, plural, spin, vnum

# ------------------------------------------------------------------------------------------------- helpers


class Raw(str):
    """A value already written as Veri prints it (a quantity such as "3 min")."""


def fmt(v) -> str:
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, Raw):
        return str(v)
    if isinstance(v, str):
        return f'"{v}"'
    if isinstance(v, list):
        return "[" + ", ".join(fmt(x) for x in v) + "]"
    return vnum(v)


def rec(**kw) -> str:
    """A record as Veri prints it: (enough: true, left: 3.5)."""
    return "(" + ", ".join(f"{k}: {fmt(v)}" for k, v in kw.items()) + ")"


def qty(x, unit: str) -> Raw:
    return Raw(f"{vnum(x)} {unit}")


def amt(x) -> str:
    """An amount as digits: 12, 12.90."""
    x = dec(x, 2)
    if x.denominator == 1:
        return str(x.numerator)
    c = abs(x * 100).numerator
    return ("-" if x < 0 else "") + f"{c // 100}.{c % 100:02d}"


def cash(x, s: str) -> str:
    """$12.90, €12 (the size only: a reply says "short" or "left")."""
    return s + amt(abs(F(x)))


def num(x) -> str:
    """A number as written in a question or a program: 2.5, 12."""
    return vnum(x)


def nw(x, word: str) -> str:
    """A number and its noun: "1 minute", "2.5 minutes"."""
    return f"{vnum(x)} {word if x == 1 else word + 's'}"


def sym(rng) -> str:
    return rng.choices(["$", "€", "£"], [5, 4, 3])[0]


def shop_price(rng, lo, hi) -> F:
    """A shop price with the endings shops use."""
    cents = rng.randint(round(lo * 100), round(hi * 100))
    whole = cents // 100
    s = rng.random()
    if s < 0.3:
        cents = whole * 100
    elif s < 0.55:
        cents = whole * 100 + 99
    elif s < 0.75:
        cents = whole * 100 + pick(rng, [25, 49, 50, 75, 95])
    return F(max(cents, 1), 100)


def near(rng, target, step=F(1), spread=F(1, 5)) -> F:
    """A number close to target, on either side about equally: sometimes a near miss, sometimes a round one."""
    target = F(target)
    r = rng.random()
    if r < 0.35:
        x = target + pick(rng, [-1, 1]) * step * rng.randint(1, 3)
    elif r < 0.7:
        k = max(1, int(target * spread / step))
        x = target + step * rng.randint(-k, k)
    else:
        x = (target / (step * 5)).__round__() * step * 5 + pick(rng, [0, step * 5, -step * 5])
    return max(step, x)


class Who:
    """Who tells the problem: I, we, or a named person; and how the reply addresses them."""

    def __init__(self, rng, we: bool = True):
        r = rng.random()
        self.k = "i" if r < 0.45 else "we" if (r < 0.7 and we) else "name"
        self.name = pick(rng, NAMES)
        self.s, self.o, self.p = {"i": ("I", "me", "my"), "we": ("we", "us", "our")}.get(
            self.k, (self.name, self.name, self.name + "'s"))
        self.y, self.yp = ("you", "your") if self.k != "name" else (self.name, self.name + "'s")

    def v(self, base: str, third: str) -> str:
        """The verb after the teller: I have, we have, Sara has."""
        return third if self.k == "name" else base

    def yv(self, base: str, third: str) -> str:
        """The verb after the reply's subject: you have, Sara has."""
        return third if self.k == "name" else base

    def settle(self, ask: str):
        """A named teller who is not in the question after all: the question is the user's own."""
        if self.k == "name" and not re.search(rf"\b{self.name}\b", ask):
            self.k, self.s, self.o, self.p, self.y, self.yp = "i", "I", "me", "my", "you", "your"

    @property
    def be(self) -> str:
        return {"i": "am", "we": "are"}.get(self.k, "is")

    @property
    def yo(self) -> str:
        return "you" if self.k != "name" else self.name

    @property
    def yre(self) -> str:
        return "you're" if self.k != "name" else f"{self.name} is"


LEADS = "<||||||||Help me decide.|Settle this for me.|I need to know something.>"
PRONOUN = re.compile(r"\b(it|its|it's|that|they|them|both|one|ones|then|those|these|there)\b", re.I)


def lead(rng) -> str:
    t = spin(rng, LEADS)
    return t + " " if t else ""


def tell(rng, facts, q, iffs=(), shuffle=True, opener=True, who: Who | None = None) -> str:
    """The facts and the question in one of several orders: facts then question, question then facts, or one sentence
    from `iffs`. Every fact is a whole sentence ending in a full stop."""
    fs = [spin(rng, f) for f in facts]
    if shuffle:
        rng.shuffle(fs)
    r = rng.random()
    qs = spin(rng, q)
    if iffs and r < 0.3:
        body = spin(rng, pick(rng, iffs))
    elif r < 0.72 or PRONOUN.search(qs):
        body = " ".join(fs + [qs])
    else:
        body = " ".join([qs] + fs)
    text = (lead(rng) if opener else "") + body
    if who is not None:
        who.settle(text)
    return text


def tell_(w: Who, rng, *a, **k) -> str:
    return tell(rng, *a, who=w, **k)


FOLLOW_LEADS = "<||||||OK.|Thanks.|Got it.|Right.|One more thing.|Next:|Now this:|And one more.|Follow-up:|Hmm.>"


def asks(rng, text: str, n: int = 3) -> list[str]:
    """A follow-up's wordings, now and then after a few words that change nothing."""
    out = []
    for _ in range(n):
        q, lead_ = spin(rng, text), spin(rng, FOLLOW_LEADS)
        out.append(f"{lead_} {q}" if lead_ else q)
    return out


def says(rng, text: str, n: int = 8) -> list[str]:
    return [spin(rng, text) for _ in range(n)]


def fu(rng, ask: str, program: str, expect: str, say: str, follow=(), also=()) -> Problem:
    """A follow-up: a spun question, its own complete program, the answer and a spun reply."""
    return Problem(ask=asks(rng, ask), program=program, expect=expect, say=says(rng, say), follow=list(follow),
                   also=list(also))


def two(rng, one_line: str, with_lets: str) -> str:
    """One of two program styles: a one-liner, or the same with names."""
    return one_line if rng.random() < 0.45 else with_lets


def money_verdict(rng, w: Who, ok: bool, m, s: str, n: int = 8) -> list[str]:
    """Yes, with $3.50 to spare. / No: you're $2.10 short."""
    c = cash(m, s)
    if ok and m == 0:
        t = ("<Yes, exactly|Yes, just|Exactly enough>: <nothing is left over|there's nothing to spare|"
             "it uses every bit of it>.")
    elif ok:
        t = (f"<<Yes|Yes, it's enough|Yes, {w.y} can>, <with {c} <left over|to spare>|and {c} is left|leaving {c}>.|"
             f"<That leaves|There's> {c} <left|to spare>, so yes.|Yes. {w.y} {w.yv('have', 'has')} {c} left after that.>")
    else:
        t = (f"<<No|Not quite|No, it's not enough>: {w.yre} {c} short.|No, {w.y} {w.yv('need', 'needs')} {c} more.|"
             f"{w.yre} {c} short, so no.|<No|Not quite>, it's {c} too little.>")
    return says(rng, t, n)


# ================================================================================================= decisions

_BUY = [("concert ticket", "concert tickets", 25, 90), ("pizza", "pizzas", 8, 16), ("notebook", "notebooks", 2, 7),
        ("T-shirt", "T-shirts", 8, 30), ("bag of compost", "bags of compost", 4, 12),
        ("cinema ticket", "cinema tickets", 8, 16), ("plant pot", "plant pots", 3, 15),
        ("paperback", "paperbacks", 6, 15), ("bottle of wine", "bottles of wine", 7, 25),
        ("pair of socks", "pairs of socks", 3, 10), ("board game", "board games", 15, 45),
        ("lunch box", "lunch boxes", 5, 14), ("museum ticket", "museum tickets", 9, 24),
        ("bag of dog food", "bags of dog food", 12, 40), ("phone case", "phone cases", 7, 22)]


@family("decisions", 3)
def afford_items(rng):
    w, s = Who(rng), sym(rng)
    one, many, lo, hi = pick(rng, _BUY)
    k = rng.randint(2, 8)
    p = shop_price(rng, lo, hi)
    cost = k * p
    B = near(rng, cost, F(1) if rng.random() < 0.6 else F(1, 10))
    if rng.random() < 0.3:
        B = dec(cost + pick(rng, [-1, 1]) * F(rng.randint(1, 60), 100), 2)
    B = max(B, p)
    P, Bs = amt(p), amt(B)
    have = f"<{w.s} {w.v('have', 'has')} {cash(B, s)}<| to spend| on {w.o}>.|{w.p} budget is {cash(B, s)}.|There's {cash(B, s)} in {w.p} <wallet|purse|account>.>"
    price = f"<One {one} costs {cash(p, s)}.|The {many} are {cash(p, s)} each.|{many.capitalize()} cost {cash(p, s)} apiece.|The price of one {one} is {cash(p, s)}.>"
    q = (f"<Can {w.s} afford {k} {many}?|{w.v('Do', 'Does')} {w.s} have enough for {k} {many}?|"
         f"Is the money enough for {k} {many}?|Will the money cover {k} {many}?|"
         f"Could {w.s} get {k} {many}?>")
    iffs = [f"If {many} cost {cash(p, s)} each and {w.s} {w.v('have', 'has')} {cash(B, s)}, can {w.s} buy {k}?",
            f"With {cash(B, s)}, can {w.s} afford {k} {many} at {cash(p, s)} each?",
            f"{k} {many} at {cash(p, s)} each: <can|could> {w.s} pay for them with {cash(B, s)}?",
            f"Is {cash(B, s)} enough to buy {k} {many} if one costs {cash(p, s)}?"]
    ask = tell_(w, rng, [have, price], q, iffs)
    prog = two(rng, f"answer (enough: {k} * {P} <= {Bs}, left: {Bs} - {k} * {P})",
               f"let cost = {k} * {P}\nlet budget = {Bs}\nanswer (enough: cost <= budget, left: budget - cost)")

    def verdict_problem(r, k2, p2, ask_text, follow=()):
        c2 = k2 * p2
        return Problem(ask=asks(r, ask_text), program=f"let cost = {k2} * {amt(p2)}\nanswer (enough: cost <= {Bs}, left: {Bs} - cost)",
                       expect=rec(enough=c2 <= B, left=B - c2), say=money_verdict(r, w, c2 <= B, B - c2, s),
                       follow=list(follow))

    def most(r, p2=p):
        n = math.floor(B / p2)
        return fu(r, f"<How many can {w.s} <afford|buy> <at most|in all>|What's the most {many} {w.s} can <buy|afford>> "
                     f"<with {cash(B, s)}|at {cash(p2, s)} each>?",
                  f"answer floor({Bs} / {amt(p2)})", str(n),
                  f"<{w.y} can <buy|afford>|Up to|At most> {plural(n, one, many)}.")

    def more(r):
        k2 = k + r.choice([1, 2, 3])
        return verdict_problem(r, k2, p, f"<And|What about|And what about|What if {w.s} {w.v('want', 'wants')}> {k2}<| of them| {many}>?")

    def cheaper(r):
        p2 = dec(p * F(r.randint(70, 92), 100), 1)
        return verdict_problem(r, k, p2, f"<What if|And if|Suppose> they <were|cost> {cash(p2, s)} each<| instead>?",
                               follow=[lambda r3: most(r3, p2)])

    return Problem(ask=[ask], program=prog, expect=rec(enough=cost <= B, left=B - cost),
                   say=money_verdict(rng, w, cost <= B, B - cost, s), follow=[more, cheaper, most],
                   clarify=(spin(rng, f"{w.s} {w.v('have', 'has')} {cash(B, s)}. <Can {w.s} afford|Is that enough for> {k} {many}?"),
                            spin(rng, f"<How much does one {one} cost?|What's the price of one {one}?|How much is each {one}?>"),
                            spin(rng, f"{cash(p, s)}<| each| apiece>.")))


_DEALS = [("bottle of shampoo", "bottles of shampoo", 3, 9), ("tin of paint", "tins of paint", 12, 35),
          ("scented candle", "scented candles", 5, 18), ("paperback", "paperbacks", 6, 14),
          ("bag of coffee", "bags of coffee", 6, 15), ("pack of batteries", "packs of batteries", 4, 12),
          ("box of tea", "boxes of tea", 3, 8), ("tube of toothpaste", "tubes of toothpaste", 2, 6),
          ("jar of honey", "jars of honey", 5, 12), ("bottle of olive oil", "bottles of olive oil", 6, 16)]


@family("decisions", 3)
def three_for_two(rng):
    w, s = Who(rng), sym(rng)
    one, many, lo, hi = pick(rng, _DEALS)
    while True:
        n = rng.randint(3, 10)
        x = pick(rng, [15, 20, 25, 30, 35, 40])
        p = shop_price(rng, lo, hi)
        deal = (n - n // 3) * p
        sale = n * p * (1 - F(x, 100))
        if dec(deal, 2) != dec(sale, 2):
            break
    P, off = amt(p), f"{x}% off"
    name = lambda d, sa: "3 for 2" if d < sa else off  # noqa: E731
    shops = pick(rng, [
        (f"One shop has them on 3 for 2.", f"Another has {x}% off everything."),
        (f"The supermarket is doing 3 for 2.", f"The shop across the road has {x}% off."),
        (f"Shop A sells them 3 for 2.", f"Shop B takes {x}% off the price."),
        (f"The website offers 3 for 2.", f"The store offers {x}% off instead."),
    ])
    facts = [f"<{many.capitalize()} cost {cash(p, s)} each.|One {one} is {cash(p, s)}.|The usual price is {cash(p, s)} for one {one}.>",
             shops[0], shops[1],
             f"<{w.s} {w.v('need', 'needs')} {n}.|{w.s} {w.v('want', 'wants')} {n} of them.|{w.s} will buy {n}.>"]
    q = (f"<Which deal is cheaper?|Which offer works out cheaper?|Where should {w.s} buy them?|Which is the better deal?|"
         f"Which shop should {w.s} go to?|Which works out cheaper?>")
    iffs = [f"For {n} {many} at {cash(p, s)} each, is 3 for 2 cheaper than {x}% off?",
            f"Is 3 for 2 or {x}% off the better deal on {n} {many} that cost {cash(p, s)} each?",
            f"If {w.s} {w.v('buy', 'buys')} {n} {many} at {cash(p, s)} each, which saves more: 3 for 2 or {x}% off?"]
    ask = tell_(w, rng, [facts[0], facts[1] + " " + facts[2], facts[3]], q, iffs, shuffle=False)
    prog = (f"let deal = ({n} - {n} div 3) * {P}\nlet sale = {n} * {P} * (1 - {x}%)\n"
            f'answer (cheaper: if deal < sale then "3 for 2" else "{off}", saving: round(abs(deal - sale), 2))')

    def result(n2, x2):
        d = (n2 - n2 // 3) * p
        sa = n2 * p * (1 - F(x2, 100))
        return d, sa, f"{x2}% off"

    def verdict(r, d, sa, o):
        win = "3 for 2" if d < sa else o
        m = cash(dec(abs(d - sa), 2), s)
        return says(r, f"<<The|> {win} <deal |offer |>is cheaper by {m}.|{win} wins, by {m}.|"
                       f"<Go for|Take|Pick> {win}: it saves {m}.|{win} saves {m}.|{win} <comes out|works out> {m} cheaper.>")

    def other_n(r):
        n2 = pick(r, [k for k in range(3, 13) if k != n])
        d, sa, o = result(n2, x)
        if dec(d, 2) == dec(sa, 2):
            n2 = n
            d, sa, o = result(n2, x)
        return Problem(ask=asks(r, f"<And|What about|And what if {w.s} {w.v('need', 'needs')}> {n2}<| of them| {many}>?"),
                       program=f"let deal = ({n2} - {n2} div 3) * {P}\nlet sale = {n2} * {P} * (1 - {x}%)\n"
                               f'answer (cheaper: if deal < sale then "3 for 2" else "{o}", saving: round(abs(deal - sale), 2))',
                       expect=rec(cheaper="3 for 2" if d < sa else o, saving=dec(abs(d - sa), 2)),
                       say=verdict(r, d, sa, o))

    def other_x(r):
        x2 = pick(r, [v for v in (10, 20, 25, 30, 33, 40, 45, 50) if v != x])
        d, sa, o = result(n, x2)
        if dec(d, 2) == dec(sa, 2):
            x2 = x
            d, sa, o = result(n, x)
        return Problem(ask=asks(r, f"<And if|What if|Suppose> the other <shop|offer> <were|was> {x2}% off<| instead>?"),
                       program=f"let deal = ({n} - {n} div 3) * {P}\nlet sale = {n} * {P} * (1 - {x2}%)\n"
                               f'answer (cheaper: if deal < sale then "3 for 2" else "{o}", saving: round(abs(deal - sale), 2))',
                       expect=rec(cheaper="3 for 2" if d < sa else o, saving=dec(abs(d - sa), 2)),
                       say=verdict(r, d, sa, o))

    def match(r):
        e = dec(F(n // 3, n) * 100, 1)
        return fu(r, f"<What discount would match|How big a discount equals|What percentage off is the same as> the 3 for 2 on {n}?",
                  f"answer round({n} div 3 / {n} * 100, 1)", vnum(e),
                  f"<About |>{vnum(e)}% off<| would match it| is the same>.")

    return Problem(ask=[ask], program=prog, expect=rec(cheaper=name(deal, sale), saving=dec(abs(deal - sale), 2)),
                   say=verdict(rng, deal, sale, off), follow=[other_n, other_x, match])


_PACKS = [("coffee", "bag", "g", [250, 500], [1000, 2000], 2, 6), ("rice", "bag", "kg", [1, 2], [5, 10], 1.5, 4),
          ("washing powder", "box", "kg", [1, 2], [4, 6], 3, 9), ("orange juice", "carton", "L", [1], [2, 3], 1, 3),
          ("cat food", "bag", "kg", [1, 2], [4, 6, 10], 4, 12), ("oats", "pack", "g", [500], [1000, 1500, 2000], 1, 3),
          ("dish soap", "bottle", "mL", [500], [1000, 1500], 1.5, 4), ("cereal", "box", "g", [375, 500], [750, 1000], 2.5, 5)]


@family("decisions", 2)
def bulk_pack(rng):
    w, s = Who(rng), sym(rng)
    what, box, unit, smalls, bigs, lo, hi = pick(rng, _PACKS)
    small = pick(rng, smalls)
    big = pick(rng, [b for b in bigs if b % small == 0 and b > small] or [small * 2])
    m = F(big, small)
    while True:
        q = shop_price(rng, lo, hi)
        P = dec(m * q * F(rng.randint(80, 118), 100), 2) if rng.random() < 0.7 else dec(m * q + pick(rng, [-1, 1]) * F(rng.randint(1, 40), 100), 2)
        if P != m * q and P > 0:
            break
    bu = f"{big} {unit}" if not (unit in ("g", "mL") and big >= 1000 and rng.random() < 0.8) else f"{num(F(big, 1000))} {'kg' if unit == 'g' else 'L'}"
    su = f"{small} {unit}"
    big_name, small_name = f"the {bu} {box}", f"{su} {box}s"
    smalls_total = m * q
    win = "the big one" if P < smalls_total else "the small ones"
    saving = dec(abs(P - smalls_total), 2)
    facts = [f"<{an(bu).capitalize()} {bu} {box} of {what} costs {cash(P, s)}.|The {bu} {box} of {what} is {cash(P, s)}.|{what.capitalize()} {'come' if what in ('oats',) else 'comes'} in {an(bu)} {bu} {box} for {cash(P, s)}.>",
             f"<{an(su).capitalize()} {su} {box} costs {cash(q, s)}.|The {su} {box} is {cash(q, s)}.|There's also {an(su)} {su} {box} at {cash(q, s)}.>"]
    qq = (f"<Is the big {box} cheaper than buying the same amount in {su} {box}s?|"
          f"<Should {w.s}|Would {w.s} rather> buy the big {box} or several small ones?|"
          f"Which is cheaper for the same amount of {what}, the big {box} or the small ones?|"
          f"Does the big {box} save money over the small ones?>")
    iffs = [f"If {an(bu)} {bu} {box} of {what} costs {cash(P, s)} and {an(su)} {su} {box} costs {cash(q, s)}, which is cheaper for {bu}?",
            f"Which is the better buy: {an(bu)} {bu} {box} of {what} at {cash(P, s)}, or {su} {box}s at {cash(q, s)} each?"]
    ask = tell_(w, rng, facts, qq, iffs, shuffle=False)
    bexp = bu
    prog = two(rng, f'let small = {bexp} / {su} * {amt(q)}\nanswer (cheaper: if {amt(P)} < small then "the big one" else "the small ones", saving: round(abs({amt(P)} - small), 2))',
               f'let big = {amt(P)}\nlet small = {bexp} / {su} * {amt(q)}\nanswer (cheaper: if big < small then "the big one" else "the small ones", saving: round(abs(big - small), 2))')
    say = says(rng, f"<The {bu} {box} is cheaper, by {cash(saving, s)}.|"
                    f"<Buy|Go for|Get> the big {box}: it saves {cash(saving, s)}.|The big {box} saves {cash(saving, s)}.|It's cheaper to buy the big one, by {cash(saving, s)}.|Big {box}: {cash(saving, s)} less in total.>"
               if P < smalls_total else
               f"<The small {box}s are cheaper, by {cash(saving, s)}.|<Buy|Go for|Get> the small {box}s: they save {cash(saving, s)}.|"
               f"The small ones work out {cash(saving, s)} cheaper.|It's cheaper to buy the small {box}s, by {cash(saving, s)}.|Small {box}s: {cash(saving, s)} less in total.>")

    def per_unit(r):
        per = {"g": "100 g", "mL": "100 mL", "kg": "kg", "L": "litre"}[unit]
        k = 100 if unit in ("g", "mL") else 1
        a, b = dec(P / big * k, 2), dec(q / small * k, 2)
        pr = (f"answer (big: round({amt(P)} / ({bu} / 100 {unit}), 2), small: round({amt(q)} / ({su} / 100 {unit}), 2))" if k == 100
              else f"answer (big: round({amt(P)} / {big}, 2), small: round({amt(q)} / {small}, 2))")
        return fu(r, f"<What's the price|How much is it|What does it cost> per {per} <in each|for each size|for each>?",
                  pr, rec(big=a, small=b),
                  f"<The big {box} is {cash(a, s)} and the small one {cash(b, s)} per {per}.|"
                  f"{cash(a, s)} per {per} for the big one, {cash(b, s)} for the small one.>")

    def sale(r):
        x = pick(r, [10, 15, 20, 25])
        q2 = q * (1 - F(x, 100))
        tot = m * q2
        win2 = P < tot
        sv = dec(abs(P - tot), 2)
        return fu(r, f"<And if|What if|Suppose> the small {box}s <were|are> {x}% off?",
                  f'let small = {bexp} / {su} * {amt(q)} * (1 - {x}%)\nanswer (cheaper: if {amt(P)} < small then "the big one" else "the small ones", saving: round(abs({amt(P)} - small), 2))',
                  rec(cheaper="the big one" if win2 else "the small ones", saving=sv),
                  (f"<Then|Even then,|Still,> the big {box} is cheaper, by {cash(sv, s)}." if win2 else
                   f"<Then|In that case> the small {box}s are cheaper, by {cash(sv, s)}."))

    return Problem(ask=[ask], program=prog, expect=rec(cheaper=win, saving=saving), say=say, follow=[per_unit, sale])


_FIT = [("rug", "floor space", (120, 300), (80, 250)), ("dining table", "space in the kitchen", (140, 240), (80, 110)),
        ("bed", "space in the bedroom", (190, 220), (90, 180)), ("desk", "alcove", (100, 180), (50, 80)),
        ("wardrobe", "space against the wall", (80, 200), (50, 65)), ("garden shed", "spot in the garden", (150, 300), (120, 250)),
        ("sofa", "space in the living room", (160, 260), (80, 100)), ("bookcase", "gap between the windows", (60, 120), (25, 40)),
        ("fridge", "space in the kitchen", (55, 90), (60, 75)), ("chest freezer", "corner of the garage", (80, 160), (55, 75))]


@family("decisions", 2)
def fits_space(rng):
    w = Who(rng)
    thing, space, (alo, ahi), (blo, bhi) = pick(rng, _FIT)
    turn = rng.random() < 0.55
    case = rng.choices(["straight", "turned", "no"], [3, 3, 3] if turn else [4, 3, 2])[0]
    while True:
        a, b = rng.randint(alo // 5, ahi // 5) * 5, rng.randint(blo // 5, bhi // 5) * 5
        if case == "straight":
            c, d = a + rng.randint(0, 6) * 5, b + rng.randint(0, 6) * 5
        elif case == "turned":
            c, d = b + rng.randint(0, 4) * 5, a + rng.randint(0, 4) * 5
        else:
            c, d = a - rng.randint(1, 4) * 5, b + rng.randint(0, 6) * 5
        straight, turned = a <= c and b <= d, a <= d and b <= c
        good = {"straight": straight, "turned": turned and not straight, "no": not straight and not turned}[case]
        if good and c > 0 and d > 0 and (a, b) != (c, d):
            break
    ok_straight = a <= c and b <= d
    ok_turned = a <= d and b <= c
    ok = ok_straight or (turn and ok_turned)
    use_m = rng.random() < 0.4
    sc = f"{num(F(c, 100))} m" if use_m else f"{c} cm"
    sd = f"{num(F(d, 100))} m" if use_m else f"{d} cm"
    rule = (f"<It can go either way round.|{w.s} can turn it either way.|Turning it is fine.>" if turn else
            f"<The {a} cm side has to run along the {sc} side.|It can't be turned: the {a} cm side must go along the {sc} side.|"
            f"The {a} cm side has to face the {sc} side.>")
    facts = [f"<The {thing} is {a} cm by {b} cm.|{w.p} {thing} measures {a} cm by {b} cm.|The {thing} {w.s} {w.v('want', 'wants')} is {a} by {b} cm.>",
             f"<The {space} is {sc} by {sd}.|{w.s} {w.v('have', 'has')} {an(space)} {space} of {sc} by {sd}.|The {space} measures {sc} by {sd}.>",
             rule]
    fs = [spin(rng, f) for f in facts[:2]]
    if rng.random() < 0.5:
        fs[0], fs[1] = fs[1], fs[0]
    if rng.random() < 0.62:
        q = f"<Will it fit?|Does it fit?|Will the {thing} fit?|Is there room for it?|Can {w.s} fit it in?|Will it go in?>"
        ask = lead(rng) + " ".join(fs + [spin(rng, rule), spin(rng, q)])
    else:
        q = (f"<Will|Would> <the|{w.p}> {thing} fit <in the {space}|there>?|Is there room for the {thing} in the {space}?|"
             f"Can {w.s} fit the {thing} in the {space}?|<Does|Will> the {thing} fit?")
        ask = lead(rng) + " ".join([spin(rng, "<" + q + ">")] + fs + [spin(rng, rule)])
    w.settle(ask)
    A, Bb, C, D = f"{a} cm", f"{b} cm", sc, sd
    prog = (f"answer ({A} <= {C} and {Bb} <= {D}) or ({A} <= {D} and {Bb} <= {C})" if turn else
            f"answer {A} <= {C} and {Bb} <= {D}")
    if turn:
        yes = ("<Yes, it fits|Yes|It fits> <straight in|as it is>." if ok_straight else
               "<Yes, if it's turned round|Yes, turned the other way|It fits, but only turned round>.")
        no = "<No, it doesn't fit either way|No: it's too big whichever way round|It won't fit, turned or not>."
    else:
        yes = "<Yes, it fits|Yes|It fits, the way it has to go>."
        no = ("<No, not that way round|No: it would only fit turned round|Not the way it has to go>." if ok_turned else
              "<No, it doesn't fit|No: it's too big for the space|It won't fit>.")
    say = says(rng, yes if ok else no)

    def toggle(r):
        if turn:
            o = ok_straight
            return fu(r, f"<And if it couldn't be turned|What if it has to go in as it is|And without turning it|"
                         f"Suppose it can't be turned|And if it had to stay the way it is|What if turning it is not allowed>, "
                         f"with the {a} cm side along the {sc} side?",
                      f"answer {A} <= {C} and {Bb} <= {D}", fmt(o),
                      "<Yes, it still fits|Yes, it fits as it is|Still yes>." if o else
                      "<No, not without turning it|No: it only fits turned round|Then no>." if ok_turned else
                      "<No, it doesn't fit that way either|Still no>.")
        o = ok_straight or ok_turned
        return fu(r, "<And if it could be turned|What if it could go either way round|And if turning it were allowed|"
                     "Suppose it can be turned|What if it may be turned|And if it can go in the other way round>?",
                  f"answer ({A} <= {C} and {Bb} <= {D}) or ({A} <= {D} and {Bb} <= {C})", fmt(o),
                  "<Yes, it fits|Then yes|Yes, it would fit>." + ("" if ok_straight else "<| Turned round.| Turned the other way.>")
                  if o else "<No, not either way|Still no: it's too big either way>.")

    def bigger(r):
        c2, d2 = c + r.randint(1, 4) * 10, d + r.randint(1, 4) * 10
        o = (a <= c2 and b <= d2) or (turn and a <= d2 and b <= c2)
        prog2 = (f"answer ({A} <= {c2} cm and {Bb} <= {d2} cm) or ({A} <= {d2} cm and {Bb} <= {c2} cm)" if turn else
                 f"answer {A} <= {c2} cm and {Bb} <= {d2} cm")
        return fu(r, f"<And|What about|And if the space is|What if the {space} were|And in {an(space)} {space} of|Suppose the space is> {c2} cm by {d2} cm<| instead>?", prog2, fmt(o),
                  "<Yes, then it fits|That fits|Yes>." if o else "<Still no|No, still too small|That doesn't fit either>.")

    return Problem(ask=[ask], program=prog, expect=fmt(ok), say=say, follow=[toggle, bigger])


_PACKING = [("{x} kg of clothes", "the clothes", 4, 11), ("shoes weighing {x} kg", "the shoes", 1.2, 3),
            ("{a} {x} kg laptop", "the laptop", 1.2, 2.6), ("{x} kg of toiletries", "the toiletries", 0.8, 2.5),
            ("{x} kg of books", "the books", 1, 4), ("presents weighing {x} kg", "the presents", 1, 5),
            ("{a} {x} kg camera", "the camera", 0.6, 1.8), ("{a} {x} kg jacket", "the jacket", 0.8, 2.2),
            ("{x} kg of snacks", "the snacks", 0.5, 1.5)]


@family("decisions", 2)
def luggage_limit(rng):
    w = Who(rng)
    cabin = rng.random() < 0.35
    limit = pick(rng, [7, 8, 10]) if cabin else pick(rng, [20, 23, 25, 32])
    bag = dec(F(rng.randint(15, 30) if cabin else rng.randint(25, 55), 10), 1)
    items = rng.sample(_PACKING, rng.randint(2, 4))
    ws = [dec(F(rng.randint(int(lo * 10), int(hi * 10)), 10), 1) for _, _, lo, hi in items]
    scale = (limit - bag) / sum(ws) * F(rng.randint(85, 115), 100)
    ws = [max(F(1, 10), dec(x * scale, 1)) for x in ws]
    total = bag + sum(ws)
    over = total > limit
    what = "cabin bag" if cabin else "suitcase"
    said = [t.format(x=num(x), a=an(num(x))) for (t, _, _, _), x in zip(items, ws)]
    contents = ", ".join(said[:-1]) + " and " + said[-1]
    pack = {"i": "<I pack|I'm packing|I've packed>", "we": "<We pack|We're packing|We've packed>"}.get(
        w.k, f"<{w.s} packs|{w.s} is packing|{w.s} has packed>")
    facts = [f"<{w.p} {what} weighs {num(bag)} kg empty.|The empty {what} is {num(bag)} kg.|Empty, the {what} weighs {num(bag)} kg.>",
             f"<In it go|{pack}|Inside there's|It holds> {contents}.",
             f"<The airline allows|The limit is|The airline's limit is|The allowance is> {limit} kg."]
    q = (f"<Is {w.p} {what} over the limit?|Will {w.p} {what} be too heavy?|{w.be.capitalize()} {w.s} over the limit?|"
         f"Is {w.p} {what} too heavy?|Will {w.p} {what} weigh more than {limit} kg?|Will {w.s} have to pay for extra weight?>")
    ask = tell_(w, rng, facts, q, shuffle=False)
    ws_s = " + ".join(f"{num(x)} kg" for x in ws)
    prog = two(rng, f"let total = {num(bag)} kg + {ws_s}\nanswer (over: total > {limit} kg, total: total)",
               f"let bag = {num(bag)} kg\nlet total = bag + {ws_s}\nanswer (over: total > {limit} kg, total: total)")
    T = f"{num(total)} kg"
    say = says(rng, f"<Yes, it's over: {T} against {limit} kg.|Yes. It weighs {T}, over the {limit} kg limit.|"
                    f"Over, I'm afraid: {T}.|It's {T}, so yes, too heavy.|Yes, by the look of it: the total is {T}.|"
                    f"It comes to {T}, which is more than {limit} kg.|Too heavy: {T} in all.|That's {T}, over the limit.>" if over else
               f"<No, it's {T}, within the {limit} kg limit.|No. It weighs {T}.|Under: {T} against {limit} kg.|"
               f"It's {T}, so it's fine.|No, the total is only {T}.|It comes to {T}, which is under {limit} kg.|"
               f"Fine: {T} in all.|That's {T}, under the limit.>")

    def take_out(r):
        i = r.randrange(len(items))
        t2 = total - ws[i]
        rest = " + ".join(f"{num(x)} kg" for j, x in enumerate(ws) if j != i)
        return fu(r, f"<And if|What if|Suppose> {w.s} {w.v('leave', 'leaves')} {items[i][1]} <out|at home|behind>?",
                  f"let total = {num(bag)} kg + {rest}\nanswer (over: total > {limit} kg, total: total)",
                  rec(over=t2 > limit, total=qty(t2, "kg")),
                  (f"<Still over:|Still too heavy:|Yes, still over at> {num(t2)} kg." if t2 > limit else
                   f"<Then it's|That makes it|It comes to> {num(t2)} kg, <under the limit|which is fine|within {limit} kg>."))

    def spare(r):
        d = limit - total
        return fu(r, f"<How far over or under the limit is it|How much is it over or under the limit|How many kilos from the limit is it>?",
                  f"answer {limit} kg - ({num(bag)} kg + {ws_s})", f"{vnum(d)} kg",
                  (f"<It's|That's> {num(-d)} kg over." if d < 0 else f"<There's|That leaves> {num(d)} kg <to spare|of room>."))

    return Problem(ask=[ask], program=prog, expect=rec(over=over, total=Raw(T)), say=say, follow=[take_out, spare])


@family("decisions", 2)
def lift_load(rng):
    n = rng.randint(3, 7)
    names = rng.sample(NAMES, n)
    ws = [rng.randint(48, 105) for _ in names]
    tot = sum(ws)
    aim = tot * F(rng.randint(90, 110), 100)
    limit = min([225, 300, 320, 375, 400, 450, 480, 525, 600, 630, 675, 750], key=lambda x: abs(x - aim))
    ok = tot <= limit
    people_s = ", ".join(f"{a} {x} kg" for a, x in zip(names[:-1], ws[:-1])) + f" and {names[-1]} {ws[-1]} kg"
    facts = [f"<The lift takes at most {limit} kg.|A sign in the lift says {limit} kg maximum.|The lift's limit is {limit} kg.>",
             f"<Waiting for the lift are|In the group are|The people getting in are|The people are> {people_s}."]
    q = "<Can they all go up together?|Can they all take the lift at once?|Is it safe for all of them to get in?|Are they within the limit together?|Will the lift take them all?>"
    ask = tell(rng, facts, q, shuffle=True)
    ws_s = " + ".join(f"{x} kg" for x in ws)
    prog = two(rng, f"let load = {ws_s}\nanswer (ok: load <= {limit} kg, spare: {limit} kg - load)",
               f"let load = {ws_s}\nlet limit = {limit} kg\nanswer (ok: load <= limit, spare: limit - load)")
    sp = limit - tot
    say = says(rng, (f"<Yes|Yes, all together|They can>, with {sp} kg <to spare|left>." if sp else
                     "<Yes, exactly at the limit|Yes, but with nothing to spare>.") if ok else
               f"<No|No, not all at once|Not together>: they're {-sp} kg over.")

    def bag(r):
        b = r.randint(5, 40)
        t2 = tot + b
        sp2 = limit - t2
        return fu(r, f"<And if|What if> they <also take|bring> {an(b)} {b} kg <trolley|suitcase|box>?",
                  f"let load = {ws_s} + {b} kg\nanswer (ok: load <= {limit} kg, spare: {limit} kg - load)",
                  rec(ok=t2 <= limit, spare=qty(sp2, "kg")),
                  (f"<Still fine|Yes, still OK>, with {sp2} kg to spare." if sp2 > 0 else "<Yes, exactly at the limit|Just: nothing to spare>." if sp2 == 0
                   else f"<Then no|No|Not then>: {-sp2} kg over."))

    def without(r):
        i = r.randrange(n)
        t2 = tot - ws[i]
        rest = " + ".join(f"{x} kg" for j, x in enumerate(ws) if j != i)
        return fu(r, f"<And if {names[i]} takes the stairs|What if {names[i]} waits for the next one|And without {names[i]}>?",
                  f"let load = {rest}\nanswer (ok: load <= {limit} kg, spare: {limit} kg - load)",
                  rec(ok=t2 <= limit, spare=qty(limit - t2, "kg")),
                  (f"<Then they fit|Then yes|That works>, with {limit - t2} kg <to spare|left>." if t2 < limit else
                   "<Then yes, exactly at the limit|Just: nothing to spare>." if t2 == limit else
                   f"<Still no|Still too heavy>: {t2 - limit} kg over."))

    return Problem(ask=[ask], program=prog, expect=rec(ok=ok, spare=qty(sp, "kg")), say=say, follow=[bag, without])


_GO = [("walk", "walking", [4, 5, 6], (5, 40)), ("cycle", "cycling", [12, 15, 16, 18, 20], (2, 12)),
       ("jog", "jogging", [8, 9, 10], (3, 9))]


@family("decisions", 3)
def make_train(rng):
    w = Who(rng)
    verb, ing, speeds, (lo, hi) = pick(rng, _GO)
    while True:
        v = pick(rng, speeds)
        need = F(rng.randint(lo * 10, hi * 10), 10) if verb != "walk" else F(rng.randint(lo, hi))
        d = dec(need * v / 60, 1)
        need = d * 60 / v
        if d > 0 and (need * 10).denominator == 1:
            break
    t = max(3, round(need) + rng.randint(-3, 3))
    what = pick(rng, ["train", "bus", "ferry", "last tram"])
    place = {"train": "station", "bus": "bus stop", "ferry": "harbour", "last tram": "tram stop"}[what]
    ok = need <= t
    spare = t - need
    facts = [f"<The {what} leaves in {t} minutes.|{w.p.capitalize()} {what} goes in {t} minutes.|There are {t} minutes until the {what} leaves.>",
             f"<The {place} is {num(d)} km away.|It's {num(d)} km to the {place}.|{w.s} {w.be} {num(d)} km from the {place}.>",
             f"<{w.s} {w.v(verb, verb + 's')} at {v} km/h.|{w.s} can {verb} at {v} km/h.|{ing.capitalize()}, {w.s} {w.v('do', 'does')} {v} km/h.>"]
    facts[1] = facts[1].replace("I am ", "I'm ")
    q = (f"<Will {w.s} make it?|Can {w.s} make the {what}?|Will {w.s} catch the {what}?|{w.be.capitalize()} {w.s} going to make it?|"
         f"Will {w.s} get there in time?>")
    iffs = [f"If {w.s} {w.v(verb, verb + 's')} {num(d)} km at {v} km/h, will {w.s} catch {an(what)} {what} that leaves in {t} minutes?",
            f"Can {w.s} {verb} {num(d)} km at {v} km/h in {t} minutes?",
            f"The {what} leaves in {t} minutes and the {place} is {num(d)} km away: at {v} km/h, will {w.s} make it?"]
    ask = tell_(w, rng, facts, q, iffs)
    prog = two(rng, f"let trip = {num(d)} km / {v} km/h in min\nanswer (on_time: trip <= {t} min, spare: {t} min - trip)",
               f"let trip = {num(d)} km / {v} km/h in min\nlet left = {t} min\nanswer (on_time: trip <= left, spare: left - trip)")
    sp = qty(spare, "min")
    if spare == 0:
        say = "<Just: you arrive with no time to spare|Yes, exactly on time|Only just, with nothing to spare>."
    elif ok:
        say = (f"<Yes|Yes, {w.y} will|Yes, comfortably>, with {num(spare)} min to spare.|"
               f"Yes: there {'is' if spare == 1 else 'are'} {num(spare)} min to spare.|{nw(spare, 'minute')} to spare, so yes.|"
               f"<Yes|Easily>. {w.y[:1].upper() + w.y[1:]} will be there with {nw(spare, 'minute')} in hand.")
    else:
        say = (f"No: {w.yre} {num(-spare)} min too slow.|<No|Not quite>, it's {nw(-spare, 'minute')} too far.|"
               f"No, {w.y} {w.yv('miss', 'misses')} it by {num(-spare)} min.|<Sadly|I'm afraid> not: {nw(-spare, 'minute')} short.")
    say = says(rng, "<" + say + ">")

    def speed_needed(r):
        e = dec(d / F(t, 60), 1)
        return fu(r, f"<How fast would {w.s} need to go|What speed would {w.s} need|What's the slowest speed that makes it>"
                     f"<| to make it| to catch it>?",
                  f"answer round({num(d)} / ({t} / 60), 1)", vnum(e),
                  f"<About|At least about|Roughly> {vnum(e)} km/h.")

    def other_speed(r):
        v2 = pick(r, [x for x in (4, 5, 6, 8, 10, 12, 15, 18, 20, 24) if x != v and (d * 600 / x).denominator == 1])
        n2 = d * 60 / v2
        s2 = t - n2
        return fu(r, f"<And at|What about at|And if {w.s} {w.v('go', 'goes')}> {v2} km/h?",
                  f"let trip = {num(d)} km / {v2} km/h in min\nanswer (on_time: trip <= {t} min, spare: {t} min - trip)",
                  rec(on_time=n2 <= t, spare=qty(s2, "min")),
                  (f"<Then yes|Yes>, with {num(s2)} min to spare." if s2 > 0 else
                   "<Exactly on time|Just, with nothing to spare>." if s2 == 0 else
                   f"<Still no|No|Then no>: {num(-s2)} min <short|too slow>."))

    return Problem(ask=[ask], program=prog, expect=rec(on_time=ok, spare=sp), say=say,
                   follow=[speed_needed, other_speed],
                   clarify=(spin(rng, f"The {place} is {num(d)} km away and {w.s} {w.v(verb, verb + 's')} at {v} km/h. <Will {w.s} make the {what}?|Can {w.s} catch the {what}?>"),
                            spin(rng, f"<How long until the {what} leaves?|How many minutes are left before it leaves?|When does the {what} leave, in minutes from now?>"),
                            spin(rng, f"<{t} minutes.|In {t} minutes.|It leaves in {t} minutes.>")))


@family("decisions", 2)
def fuel_enough(rng):
    w = Who(rng)
    rate = F(rng.randint(45, 98), 10)
    dist = rng.randint(8, 70) * 10
    need = dist * rate / 100
    fuel = dec(near(rng, need, F(1, 2) if rng.random() < 0.5 else F(1)), 1)
    ok = need <= fuel
    left = fuel - need
    veh = pick(rng, ["car", "van", "camper van", "motorbike"])
    facts = [f"<{w.p.capitalize()} {veh} uses {num(rate)} litres per 100 km.|The {veh} burns {num(rate)} L per 100 km.|{w.p.capitalize()} {veh} does {num(rate)} litres to the 100 km.>",
             f"<There are {num(fuel)} litres in the tank.|The tank has {num(fuel)} L left.|{w.s} {w.v('have', 'has')} {num(fuel)} litres of fuel.>",
             f"<The trip is {dist} km.|It's {dist} km to {w.p} destination.|{w.s} {w.v('need', 'needs')} to drive {dist} km.>"]
    q = (f"<Is there enough fuel?|Will {w.s} get there without filling up?|Can {w.s} make the {dist} km trip without stopping for fuel?|"
         f"Is the fuel in the tank enough?|Will the fuel last the trip?>")
    ask = tell_(w, rng, facts, q, [f"If {w.p} {veh} uses {num(rate)} L per 100 km and has {num(fuel)} L in the tank, can it go {dist} km?",
                              f"With {num(fuel)} litres in the tank and {num(rate)} litres per 100 km, will {w.s} manage {dist} km?"])
    prog = two(rng, f"let need = {dist} * {num(rate)} / 100\nanswer (enough: need <= {num(fuel)}, left: {num(fuel)} - need)",
               f"let need = {dist} km * {num(rate)} L / 100 km\nanswer (enough: need <= {num(fuel)} L, left: {num(fuel)} L - need)")
    with_units = " L" if "km *" in prog else ""
    exp = rec(enough=ok, left=qty(left, "L") if with_units else left)
    yes = (f"<Yes|Yes, enough>, with {num(left)} litres to spare.|<Yes|Enough>: {num(left)} L left at the end.|"
           f"There's enough, with {num(left)} litres left over.")
    no = (f"No: {w.yre} {num(-left)} litres short.|<No|Not quite>, {w.y} {w.yv('need', 'needs')} {num(-left)} L more.|"
          f"Not enough: {num(-left)} litres short<|, so fill up on the way>.")
    say = says(rng, "<" + (("Yes, exactly enough, with nothing left over." if left == 0 else yes) if ok else no) + ">")

    def how_far(r):
        e = dec(fuel / rate * 100, 1)
        return fu(r, f"<How far can {w.s} go on {num(fuel)} litres|What's the range on what's in the tank|How many km will the tank last|"
                     f"And how far would the fuel take {w.o}|What distance is that fuel good for|How many kilometres is {num(fuel)} litres>?",
                  f"answer round({num(fuel)} / {num(rate)} * 100, 1)", vnum(e),
                  f"<About|Roughly|Around> {vnum(e)} km.")

    def other_trip(r):
        d2 = r.randint(8, 70) * 10
        n2 = d2 * rate / 100
        l2 = fuel - n2
        return fu(r, f"<And for|What about|And if the trip is|What if it's|Suppose the trip were|And with a trip of> {d2} km<| instead>?",
                  f"let need = {d2} * {num(rate)} / 100\nanswer (enough: need <= {num(fuel)}, left: {num(fuel)} - need)",
                  rec(enough=n2 <= fuel, left=l2),
                  (f"<Yes|That's fine>, with {num(l2)} litres left." if l2 > 0 else "<Exactly enough|Just enough>." if l2 == 0 else
                   f"<No|Not enough>: {num(-l2)} litres short."), follow=[how_far] if r.random() < 0.4 else [])

    return Problem(ask=[ask], program=prog, expect=exp, say=say, follow=[how_far, other_trip])


@family("decisions", 2)
def paint_enough(rng):
    w = Who(rng)
    walls = rng.randint(1, 4)
    wid = F(rng.randint(20, 60), 10)
    hi = pick(rng, [F(24, 10), F(25, 10), F(26, 10), F(27, 10), F(3)])
    coats = pick(rng, [1, 2, 2])
    cover = pick(rng, [8, 10, 12, 14])
    need = walls * wid * hi * coats / cover
    tin = pick(rng, [F(1), F(25, 10), F(5)])
    tins = max(1, round(need / tin) + pick(rng, [0, 0, 1, -1]))
    have = tins * tin
    ok = need <= have
    left = dec(have - need, 2)
    wall_s = f"{walls} walls, each" if walls > 1 else "1 wall"
    doing = {"i": "<I'm painting|I have to paint>", "we": "<We're painting|We have to paint>"}.get(w.k, f"<{w.s} is painting|{w.s} has to paint>")
    coat_s = plural(coats, "coat")
    tin_s = plural(tins, "tin")
    lit = "litre" if tin == 1 else "litres"
    facts = [f"<{doing} {wall_s} {num(wid)} m wide and {num(hi)} m high.|{w.p.capitalize()} room has {wall_s} {num(wid)} m wide and {num(hi)} m high to paint.>",
             f"<The paint covers {cover} square metres per litre.|One litre covers {cover} m².|The tin says {cover} m² per litre.>",
             f"<{w.s} {w.v('want', 'wants')} {coat_s}.|It needs {coat_s}.|{w.s} {w.v('plan', 'plans')} {coat_s}.>",
             f"<{w.s} {w.v('have', 'has')} {tin_s} of {num(tin)} {lit}.|There <is|are> {tin_s} of {num(tin)} {lit} in the shed.>"
             .replace("<is|are>", "is" if tins == 1 else "are")]
    q = f"<Is that enough paint?|Will the paint be enough?|Is there enough paint for the job?|Can {w.s} do it without buying more paint?|Will the paint {w.s} {w.v('have', 'has')} cover it?>"
    ask = tell_(w, rng, facts, q, shuffle=False)
    prog = two(rng, f"let need = {walls} * {num(wid)} * {num(hi)} * {coats} / {cover}\nanswer (enough: need <= {tins} * {num(tin)}, left: round({tins} * {num(tin)} - need, 2))",
               f"let area = {walls} * {num(wid)} * {num(hi)}\nlet litres = area * {coats} / {cover}\nlet have = {tins} * {num(tin)}\nanswer (enough: litres <= have, left: round(have - litres, 2))")
    if ok:
        say = (f"<Yes|Yes, it's enough>, with <about |>{num(left)} litres left over.|<Enough|Yes>: about {num(left)} L to spare.|"
               f"There's enough, with about {num(left)} L to spare.|It covers it, and about {num(left)} litres are left.|"
               f"Yes. About {num(left)} L will be left in the tins.")
    else:
        say = (f"<No|Not quite>: {w.yre} about {num(-left)} litres short.|No, {w.y} {w.yv('need', 'needs')} about {num(-left)} L more.|"
               f"It's about {num(-left)} litres short, so no.|Not enough: about {num(-left)} L more is needed.|"
               f"No. There's a shortfall of about {num(-left)} litres.")
    say = says(rng, "<" + say + ">")

    def one_coat(r):
        c2 = 1 if coats > 1 else 2
        n2 = walls * wid * hi * c2 / cover
        l2 = dec(have - n2, 2)
        cs = plural(c2, "coat")
        return fu(r, f"<And with {cs}?|What if {w.s} {w.v('do', 'does')} {cs}?|And for {cs}?|What about {cs}?|And if it's {cs}?>",
                  f"let need = {walls} * {num(wid)} * {num(hi)} * {c2} / {cover}\nanswer (enough: need <= {tins} * {num(tin)}, left: round({tins} * {num(tin)} - need, 2))",
                  rec(enough=n2 <= have, left=l2),
                  (f"<Then yes|Yes>, with about {num(l2)} litres to spare." if n2 <= have else f"<Then no|No>: about {num(-l2)} litres short."))

    def tins_needed(r):
        k = math.ceil(need / tin)
        return fu(r, f"<How many {num(tin)}-litre tins <does the job need|are needed> in all|How many tins of {num(tin)} {lit} would cover it>?",
                  f"answer ceiling({walls} * {num(wid)} * {num(hi)} * {coats} / {cover} / {num(tin)})", str(k),
                  f"<{plural(k, 'tin')}.|It needs {plural(k, 'tin')}.|{plural(k, 'tin')} in all.>")

    return Problem(ask=[ask], program=prog, expect=rec(enough=ok, left=left), say=say, follow=[one_coat, tins_needed])


_DEVICES = [("laptop", "<the film|the flight|the lecture|the train ride>"), ("phone", "<the hike|the day out|the journey|the festival>"),
            ("tablet", "<the flight|the car trip|the film>"), ("camera", "<the wedding|the shoot|the match>"),
            ("e-reader", "<the trip|the holiday reading|the flight>"), ("speaker", "<the party|the picnic|the barbecue>")]


@family("decisions", 2)
def battery_enough(rng):
    w = Who(rng)
    dev, event = pick(rng, _DEVICES)
    r = pick(rng, [5, 6, 8, 9, 10, 12, 15, 18, 20, 25])
    h = pick(rng, [F(1), F(3, 2), F(2), F(5, 2), F(3), F(4), F(5), F(6), F(8)])
    b = int(min(100, max(5, near(rng, r * h, F(1), F(1, 4)))))
    if b == 0:
        b = 5
    ok = b >= r * h
    left = b - r * h
    facts = [f"<{w.p.capitalize()} {dev} is at {b}%.|The {dev} battery shows {b}%.|{w.p.capitalize()} {dev} has {b}% left.>",
             f"<It uses {r}% an hour.|It drains about {r}% per hour.|It loses {r}% every hour.>",
             f"<{event} lasts {nw(h, 'hour')}.|{w.s} {w.v('need', 'needs')} it for {nw(h, 'hour')}.|{event} is {nw(h, 'hour')} long.>"]
    facts = [spin(rng, f) for f in facts]
    q = f"<Will the battery last?|Will it last the whole time?|Is that enough battery?|Will it last to the end?|Can {w.s} get through without charging it?>"
    ask = tell_(w, rng, facts, q, [f"If {w.p} {dev} is at {b}% and uses {r}% an hour, will it last {nw(h, 'hour')}?",
                               f"Can {an(dev)} {dev} at {b}% that drains {r}% per hour last {nw(h, 'hour')}?"], shuffle=False)
    prog = two(rng, f"answer (enough: {b} >= {r} * {num(h)}, left: {b} - {r} * {num(h)})",
               f"let use = {r} * {num(h)}\nanswer (enough: {b} >= use, left: {b} - use)")
    say = says(rng, f"<<Yes|Yes, it'll last>, with {num(left)}% left at the end.|It lasts, with {num(left)}% to spare.|"
                    f"<Yes|It'll make it>: {num(left)}% left.>" if ok and left > 0 else
               "<Yes, but it hits 0% right at the end|Only just: it reaches 0% as it ends>." if ok else
               f"<No|Not quite>: it <runs out|would need> {num(-left)}% more.|<No|Not quite>, it's {num(-left)}% short.".join(["<", ">"]))

    def last(r2):
        e = dec(F(b, r), 2)
        return fu(r2, "<How long will it last, then|How many hours will the battery last|How long until it's flat>?",
                  f"answer round({b} / {r}, 2)", vnum(e),
                  f"<About|Roughly|Around> {nw(e, 'hour')}.")

    def saver(r2):
        r3 = pick(r2, [x for x in (4, 5, 6, 8, 10, 12, 15) if x < r] or [max(1, r - 2)])
        l2 = b - r3 * h
        return fu(r2, f"<And if|What if> <battery saver brings it down to|{w.s} dim the screen and it uses> {r3}% an hour?"
                  .replace(f"{w.s} dim", f"{w.s} {w.v('dim', 'dims')}"),
                  f"answer (enough: {b} >= {r3} * {num(h)}, left: {b} - {r3} * {num(h)})",
                  rec(enough=l2 >= 0, left=l2),
                  (f"<Then yes|Yes>, with {num(l2)}% left." if l2 > 0 else "<Just: it reaches 0% at the end|Only just>." if l2 == 0 else
                   f"<Still no|No>: {num(-l2)}% short."), follow=[last] if r2.random() < 0.4 else [])

    return Problem(ask=[ask], program=prog, expect=rec(enough=ok, left=left), say=say, follow=[last, saver])


_ROUTES = [("the motorway", "the coast road", (60, 120), (80, 110), (35, 90), (40, 70)),
           ("the ring road", "through the centre", (10, 30), (60, 80), (6, 18), (20, 35)),
           ("the toll road", "the old road", (40, 150), (90, 120), (30, 120), (50, 80)),
           ("the bypass", "through town", (8, 25), (70, 90), (5, 16), (25, 40)),
           ("the mountain pass", "the valley road", (20, 60), (35, 50), (30, 90), (60, 80))]


def nice_minutes(rng, dlo, dhi, slo, shi):
    """A distance and a speed whose trip takes a whole number of minutes or a tenth of one."""
    while True:
        d, v = rng.randint(dlo, dhi), rng.randint(slo // 5, shi // 5) * 5
        t = F(d * 60, v)
        if (t * 10).denominator == 1:
            return d, v, t


@family("decisions", 2)
def route_faster(rng):
    w = Who(rng)
    a, b, da, va, db, vb = pick(rng, _ROUTES)
    while True:
        d1, v1, t1 = nice_minutes(rng, *da, *va)
        d2, v2, t2 = nice_minutes(rng, *db, *vb)
        if t1 != t2 and abs(t1 - t2) <= max(t1, t2) / 3:
            break
    win = a if t1 < t2 else b
    saved = abs(t1 - t2)
    A, B = (a, b) if rng.random() < 0.5 else (b, a)
    info = {a: (d1, v1), b: (d2, v2)}
    by = lambda X: X.replace("the ", "by the ", 1) if X.startswith("the ") else X  # noqa: E731
    facts = [f"<{X.capitalize()} is {info[X][0]} km at about {info[X][1]} km/h.|Going {by(X)}, it's {info[X][0]} km at {info[X][1]} km/h.|"
             f"{X.capitalize()} means {info[X][0]} km at an average of {info[X][1]} km/h.|"
             f"If {w.s} <go|{w.v('go', 'goes')}> {by(X)}, it's {info[X][0]} km at about {info[X][1]} km/h.>".replace(f"<go|{w.v('go', 'goes')}>", w.v("go", "goes"))
             for X in (A, B)]
    q = (f"<Which way is faster?|Which route is quicker?|Which should {w.s} take?|Which is faster, {A} or {B}?|"
         f"Which gets {w.o} there sooner?|Is it quicker to go {by(A)} or {by(B)}?|Which of the two routes takes less time?>")
    ask = tell_(w, rng, facts, q, shuffle=False)
    ia, ib = ident_(a), ident_(b)
    prog = (f'let {ia} = {d1} km / {v1} km/h in min\nlet {ib} = {d2} km / {v2} km/h in min\n'
            f'answer (faster: if {ia} < {ib} then "{a}" else "{b}", saved: abs({ia} - {ib}))')
    sv = num(saved)
    svm = nw(saved, "minute")
    say = says(rng, f"<{win.capitalize()} is faster, by {svm}.|<Take|Go> {win}: it saves {sv} min.|"
                    f"{win.capitalize()}, by {sv} min.|{win.capitalize()} wins by {svm}.|Go {by(win)}. It's {svm} quicker.|"
                    f"{by(win).capitalize()} is quicker, by {sv} min.|It's faster to go {by(win)}, by {svm}.|"
                    f"{win.capitalize()} saves {w.yo} {svm}.>")

    def times(r):
        return fu(r, "<How long does each take?|What are the two times?|How many minutes is each way?|And how long is each route?|"
                     "What's the time for each, in minutes?>",
                  f"answer ({ia}: {d1} km / {v1} km/h in min, {ib}: {d2} km / {v2} km/h in min)",
                  f"({ia}: {num(t1)} min, {ib}: {num(t2)} min)",
                  f"<{a.capitalize()} takes {num(t1)} min and {b} {num(t2)} min.|{num(t1)} minutes {by(a)}, {num(t2)} {by(b)}.>")

    def verdict(r, t3, t4, q3, prog3):
        win3 = a if t3 < t4 else b
        d = num(abs(t3 - t4))
        return fu(r, q3, prog3, rec(faster=win3, saved=qty(abs(t3 - t4), "min")),
                  f"<Then {win3} is faster, by {d} min.|{win3.capitalize()}, by {nw(abs(t3 - t4), 'minute')}.|Then go {by(win3)}: {d} min quicker.>",
                  follow=[times] if r.random() < 0.3 else [])

    def jam(r):
        opts = [x for x in range(max(20, v1 // 2), v1, 5) if (F(d1 * 60, x) * 10).denominator == 1 and F(d1 * 60, x) != t2]
        v3 = pick(r, opts) if opts else v1
        t3 = F(d1 * 60, v3)
        return verdict(r, t3, t2, f"<And if there's traffic on {a} and it drops to {v3} km/h?|What if {a} slows to {v3} km/h?|"
                                  f"And with {a} at only {v3} km/h?|Suppose {a} is down to {v3} km/h. Which then?>",
                       f'let {ia} = {d1} km / {v3} km/h in min\nlet {ib} = {d2} km / {v2} km/h in min\n'
                       f'answer (faster: if {ia} < {ib} then "{a}" else "{b}", saved: abs({ia} - {ib}))')

    def detour(r):
        opts = [x for x in range(2, 16) if (F((d2 + x) * 60, v2) * 10).denominator == 1 and F((d2 + x) * 60, v2) != t1]
        x = pick(r, opts) if opts else 0
        t4 = F((d2 + x) * 60, v2)
        if not x:
            return jam(r)
        return verdict(r, t1, t4, f"<And if roadworks add {x} km to {b}?|What if there's {an(x)} {x} km detour on {b}?|"
                                  f"Suppose {b} gets {x} km longer because of a diversion?>",
                       f'let {ia} = {d1} km / {v1} km/h in min\nlet {ib} = ({d2} km + {x} km) / {v2} km/h in min\n'
                       f'answer (faster: if {ia} < {ib} then "{a}" else "{b}", saved: abs({ia} - {ib}))')

    return Problem(ask=[ask], program=prog, expect=rec(faster=win, saved=qty(saved, "min")), say=say, follow=[times, jam, detour])


def ident_(name: str) -> str:
    from core import ident
    words = [x for x in ident(name).split("_") if x not in ("the", "through")]
    return "_".join(words) or "route"


@family("decisions", 2)
def phone_plan(rng):
    w, s = Who(rng), sym(rng)
    fa = rng.randint(5, 20)
    inc = rng.randint(2, 15)
    e = pick(rng, [F(1), F(3, 2), F(2), F(5, 2), F(3), F(4), F(5)])
    fb = fa + rng.randint(5, 25)
    while True:
        u = rng.randint(1, 40)
        ca = fa + max(0, u - inc) * e
        if ca != fb:
            break
    win = "basic" if ca < fb else "unlimited"
    facts = [f"<The basic plan is {cash(fa, s)} a month with {inc} GB included and {cash(e, s)} for every GB over.|"
             f"Plan basic costs {cash(fa, s)} a month for {inc} GB, then {cash(e, s)} per extra GB.>",
             f"<The unlimited plan is {cash(fb, s)} a month.|Unlimited data costs {cash(fb, s)} a month.|There's also an unlimited plan for {cash(fb, s)} a month.>",
             f"<{w.s} {w.v('use', 'uses')} about {u} GB a month.|{w.p.capitalize()} usage is about {u} GB a month.|{w.s} usually <get|{w.v('get', 'gets')}> through {u} GB a month.>"
             .replace(f"<get|{w.v('get', 'gets')}>", w.v("get", "gets"))]
    q = f"<Which plan is cheaper?|Which plan should {w.s} pick?|Which works out cheaper for {w.o}?|Is the unlimited plan worth it?|Which one costs less?>"
    ask = tell_(w, rng, facts, q, shuffle=rng.random() < 0.5)
    prog = two(rng, f'let basic = {fa} + max(0, {u} - {inc}) * {num(e)}\n'
                    f'answer (cheaper: if basic < {fb} then "basic" else "unlimited", saving: abs(basic - {fb}))',
               f'let basic = {fa} + max(0, {u} - {inc}) * {num(e)}\nlet unlimited = {fb}\n'
               f'answer (cheaper: if basic < unlimited then "basic" else "unlimited", saving: abs(basic - unlimited))')
    sv = cash(abs(ca - fb), s)
    if "worth it" in ask:
        say = (f"<Yes|Yes, it is>: unlimited saves {sv} a month." if win == "unlimited" else
               f"<No|Not for {w.yo}>: basic is {sv} a month cheaper.")
        say = says(rng, f"<{say}|{'Yes' if win == 'unlimited' else 'No'}. The {win} plan <is|comes out> {sv} a month cheaper.>")
    else:
        say = says(rng, f"<The {win} plan<,| is cheaper,> by {sv} a month.|<Go for|Pick|Take> {win}: it saves {sv} a month.|"
                        f"{win.capitalize()}, <by {sv} a month|saving {sv} a month>.>")

    def other_use(r):
        u2 = pick(r, [x for x in range(1, 45) if x != u and fa + max(0, x - inc) * e != fb])
        c2 = fa + max(0, u2 - inc) * e
        w2 = "basic" if c2 < fb else "unlimited"
        return fu(r, f"<And if|What if> {w.s} <use|{w.v('use', 'uses')}> {u2} GB<| a month>?".replace(f"<use|{w.v('use', 'uses')}>", w.v("use", "uses")),
                  f'let basic = {fa} + max(0, {u2} - {inc}) * {num(e)}\n'
                  f'answer (cheaper: if basic < {fb} then "basic" else "unlimited", saving: abs(basic - {fb}))',
                  rec(cheaper=w2, saving=abs(c2 - fb)),
                  f"<Then {w2} is cheaper, by {cash(abs(c2 - fb), s)}.|{w2.capitalize()}, by {cash(abs(c2 - fb), s)} a month.>")

    def even(r):
        be = inc + F(fb - fa) / e
        return fu(r, "<At what usage do the two cost the same|Where's the break-even point|How many GB a month makes them cost the same>?",
                  f"answer {inc} + ({fb} - {fa}) / {num(e)}", vnum(be),
                  f"<At {vnum(be)} GB a month.|{vnum(be)} GB: above that, unlimited is cheaper.|They cost the same at {vnum(be)} GB.>")

    return Problem(ask=[ask], program=prog, expect=rec(cheaper=win, saving=abs(ca - fb)), say=say, follow=[other_use, even],
                   clarify=(spin(rng, f"The basic plan is {cash(fa, s)} a month with {inc} GB included and {cash(e, s)} for every GB over. "
                                      f"The unlimited plan is {cash(fb, s)} a month. Which is cheaper for {w.o}?"),
                            spin(rng, "<How much data do you use a month?|How many GB do you use in a month?|What's your usual monthly data use?>"),
                            spin(rng, f"<About {u} GB.|Around {u} GB a month.|{u} GB.>")))


_PASSES = [("bus", "a single fare", "a monthly pass", 2, 4, 40, 90, "trips", "month"),
           ("swimming pool", "a single swim", "a 3-month card", 4, 7, 60, 150, "swims", "3 months"),
           ("gym", "a day visit", "a monthly membership", 6, 12, 30, 70, "visits", "month"),
           ("ski lift", "a day pass", "a season pass", 35, 60, 300, 700, "days of skiing", "season"),
           ("museum", "one entry", "a year card", 9, 18, 45, 90, "visits", "year"),
           ("train", "a return ticket", "a monthly season ticket", 8, 20, 150, 400, "return trips", "month")]


@family("decisions", 2)
def season_ticket(rng):
    w, s = Who(rng), sym(rng)
    place, single, passn, lo, hi, plo, phi, trips, period = pick(rng, _PASSES)
    if "3-month" in passn:
        passn = "a season card"
        period = "season"
    f = shop_price(rng, lo, hi)
    S = F(rng.randint(plo, phi)) if rng.random() < 0.6 else F(rng.randint(plo // 5, phi // 5) * 5)
    n = max(1, round(S / f) + rng.randint(-4, 4))
    if n * f == S:
        n += 1
    worth = S < n * f
    diff = abs(n * f - S)
    pn = passn.split(" ", 1)[1]
    at = "On the" if place in ("bus", "train") else "At the"
    facts = [f"<{at} {place}, {single} costs {cash(f, s)}.|{single.capitalize()} {at.lower()} {place} is {cash(f, s)}.|The {place} <company |>charges {cash(f, s)} for {single}.>"
             .replace("The museum <company |>", "The museum ").replace("The gym <company |>", "The gym ").replace("The swimming pool <company |>", "The swimming pool ")
             .replace("The ski lift <company |>", "The ski lift "),
             f"<{passn.capitalize()} costs {cash(S, s)}.|The {pn} is {cash(S, s)}.|There's {passn} for {cash(S, s)}.>",
             f"<{w.s} {w.v('expect', 'expects')} about {n} {trips} this {period}.|{w.s}'ll make about {n} {trips} this {period}.|{w.s} {w.v('plan', 'plans')} {n} {trips} this {period}.>"
             .replace(f"{w.name}'ll", f"{w.name} will")]
    q = (f"<Is the {pn} worth it?|Should {w.s} buy the {pn}?|Is the {pn} cheaper than paying each time?|Does the {pn} pay off?|"
         f"Would the {pn} save {w.o} money?>")
    ask = tell_(w, rng, facts, q, shuffle=False)
    prog = two(rng, f"answer (worth_it: {amt(S)} < {n} * {amt(f)}, difference: abs({n} * {amt(f)} - {amt(S)}))",
               f"let singles = {n} * {amt(f)}\nlet pass = {amt(S)}\nanswer (worth_it: pass < singles, difference: abs(singles - pass))")
    d = cash(diff, s)
    say = says(rng, f"<<Yes|Yes, it is>: it saves {d}.|Yes, by {d}.|It pays off: {d} cheaper than paying each time.|"
                    f"The {pn} wins by {d}.|Yes. Paying each time would cost {d} more.|It's worth it, with {d} saved.>" if worth else
               f"<<No|Not this {period}>: paying each time is {d} cheaper.|No, it costs {d} more.|Not worth it: {d} more than single tickets.|"
               f"Paying each time wins by {d}.|No. The {pn} would cost {d} more.|It isn't worth it: {d} extra.>")

    def breakeven(r):
        k = math.ceil(S / f)
        return fu(r, f"<How many {trips} before it pays for itself|How many {trips} make the {pn} worth it|"
                     f"After how many {trips} does the {pn} cost no more than paying each time>?",
                  f"answer ceiling({amt(S)} / {amt(f)})", str(k),
                  f"<{k} {trips}.|From {k} {trips} on.|It pays for itself at {k} {trips}.>")

    def other_n(r):
        n2 = pick(r, [x for x in range(1, 2 * n + 3) if x != n and x * f != S])
        return fu(r, f"<And if {w.s} only <make|{w.v('make', 'makes')}>|What about|And with> {n2} {trips}?".replace(
                     f"<make|{w.v('make', 'makes')}>", w.v("make", "makes")).replace("only make", "make").replace("only makes", "makes"),
                  f"answer (worth_it: {amt(S)} < {n2} * {amt(f)}, difference: abs({n2} * {amt(f)} - {amt(S)}))",
                  rec(worth_it=S < n2 * f, difference=abs(n2 * f - S)),
                  (f"<Then yes|Yes>, it saves {cash(abs(n2 * f - S), s)}." if S < n2 * f else
                   f"<Then no|No>: it costs {cash(abs(n2 * f - S), s)} more."), follow=[breakeven] if r.random() < 0.35 else [])

    return Problem(ask=[ask], program=prog, expect=rec(worth_it=worth, difference=diff), say=say, follow=[breakeven, other_n],
                   clarify=(spin(rng, f"{single.capitalize()} at the {place} is {cash(f, s)} and {passn} costs {cash(S, s)}. Is the {pn} worth it?"),
                            spin(rng, f"<How many {trips} do you expect to make?|How often will you go?|How many {trips} are you planning?>"),
                            spin(rng, f"<About {n}.|{n} {trips}.|Around {n} this {period}.>")))


_ING = {"flour": ("g", 150, 600, 25), "sugar": ("g", 50, 300, 25), "butter": ("g", 50, 250, 25), "milk": ("mL", 100, 600, 50),
        "eggs": ("", 1, 6, 1), "oats": ("g", 150, 400, 50), "cocoa": ("g", 20, 80, 10), "rice": ("g", 100, 250, 25),
        "cream": ("mL", 100, 400, 50), "cheese": ("g", 50, 300, 25), "honey": ("g", 30, 150, 10), "yoghurt": ("g", 100, 500, 50),
        "golden syrup": ("g", 50, 200, 25), "blueberries": ("g", 100, 250, 25), "pastry": ("g", 250, 500, 50)}
_DISHES = [("chocolate cake", ["flour", "sugar", "butter", "eggs", "cocoa"]), ("batch of cookies", ["flour", "sugar", "butter", "eggs"]),
           ("pancake recipe", ["flour", "milk", "eggs", "butter"]), ("rice pudding", ["rice", "milk", "sugar", "cream"]),
           ("batch of muffins", ["flour", "sugar", "eggs", "milk", "blueberries"]), ("quiche", ["pastry", "eggs", "cream", "cheese"]),
           ("flapjack recipe", ["oats", "butter", "golden syrup", "sugar"]), ("cheesecake", ["cheese", "sugar", "eggs", "cream", "butter"]),
           ("smoothie bowl", ["yoghurt", "blueberries", "honey", "oats"])]
_INGREDIENTS = [(k, *v) for k, v in _ING.items()]


def ing_text(name, unit, x):
    return (f"{x} {name[:-1] if x == 1 else name}" if not unit else f"{x} {unit} of {name}")


@family("decisions", 2)
def recipe_enough(rng):
    w = Who(rng)
    dish, pool = pick(rng, _DISHES)
    ings = [(n, *_ING[n]) for n in rng.sample(pool, min(len(pool), rng.randint(3, 4)))]
    need = {n: rng.randint(lo // st, hi // st) * st for n, u, lo, hi, st in ings}
    have = {}
    short = set(rng.sample([n for n, *_ in ings], rng.choice([1, 1, 2]))) if rng.random() < 0.5 else set()
    for n, u, lo, hi, st in ings:
        if n in short:
            have[n] = max(0, need[n] - st * rng.randint(1, 3))
        else:
            have[n] = need[n] + st * rng.randint(0, 6)
    ok = not short
    unit = {n: u for n, u, *_ in ings}
    names = [n for n, *_ in ings]
    need_s = ", ".join(ing_text(n, unit[n], need[n]) for n in names[:-1]) + " and " + ing_text(names[-1], unit[names[-1]], need[names[-1]])
    order = names[:]
    rng.shuffle(order)
    have_s = ", ".join(ing_text(n, unit[n], have[n]) for n in order[:-1]) + " and " + ing_text(order[-1], unit[order[-1]], have[order[-1]])
    facts = [f"<The {dish} needs|The recipe for the {dish} calls for|For the {dish} you need> {need_s}.",
             f"<{w.s} {w.v('have', 'has')}|In the cupboard there's|{w.p.capitalize()} kitchen has> {have_s}."]
    q = (f"<Is there enough of everything?|{w.v('Do', 'Does')} {w.s} have enough of everything?|Can {w.s} make the {dish}?|"
         f"Is there enough to make the {dish}?|"
         f"Can {w.s} make it without shopping?|Is there enough of each ingredient?>")
    ask = tell_(w, rng, facts, q, shuffle=rng.random() < 0.4)
    mk = lambda d: "{" + ", ".join(f'"{n}": {d[n]}' for n in names) + "}"  # noqa: E731
    prog = (f"let need = {mk(need)}\nlet have = {mk(have)}\nanswer all k in keys(need): get(have, k) >= get(need, k)")
    miss = [n for n in sorted(names) if have[n] < need[n]]
    say = says(rng, f"<Yes, there's enough of everything.|Yes, {w.y} can make it.|Everything is there: yes.|Yes, nothing is short.>" if ok else
               f"<No|Not quite|No, {w.y} can't yet>: <some of it runs short|there isn't enough of {and_or(miss)}|{and_or(miss)} <is|are> short>."
               .replace("<is|are>", "is" if len(miss) == 1 else "are"))

    def which(r):
        return fu(r, "<What's short?|Which ingredients are short?|What do I need to buy?|What's missing, then?>".replace(
                     "What do I need to buy?", f"What {w.v('do', 'does')} {w.s} need to buy?"),
                  prog.rsplit("\n", 1)[0] + "\nanswer [k for k in keys(need) where get(have, k) < get(need, k)]",
                  fmt(miss),
                  ("<Nothing: everything is there.|Nothing is short.>" if not miss else
                   f"<Just|Only|> {and_or(miss)}." if len(miss) == 1 else f"{and_or(miss).capitalize()}."))

    def double(r):
        k = pick(r, [2, 3])
        ok2 = all(have[n] >= k * need[n] for n in names)
        return fu(r, f"<And for {k} batches|What if {w.s} <make|{w.v('make', 'makes')}> {k} of them|And {k} times the recipe>?"
                  .replace(f"<make|{w.v('make', 'makes')}>", w.v("make", "makes")),
                  prog.rsplit("\n", 1)[0] + f"\nanswer all k in keys(need): get(have, k) >= {k} * get(need, k)", fmt(ok2),
                  "<Yes, even for that.|Yes, there's enough.|Still enough, yes.>" if ok2 else "<No, not for that many.|No: something runs short.|Not enough for that.>",
                  follow=[which] if r.random() < 0.4 else [])

    return Problem(ask=[ask], program=prog, expect=fmt(ok), say=say, follow=[which, double])


def and_or(items) -> str:
    from core import and_list
    return and_list(items) if items else "nothing"


@family("decisions", 2)
def exam_pass(rng):
    who = pick(rng, NAMES)
    T = pick(rng, [40, 50, 60, 75, 80, 90, 120, 150, 200])
    p = pick(rng, [40, 45, 50, 55, 60, 65, 70, 75, 80])
    cut = F(p * T, 100)
    sc = max(0, min(T, int(near(rng, cut, F(1), F(1, 6)))))
    ok = F(sc, T) * 100 >= p
    pc = dec(F(sc, T) * 100, 1)
    test = pick(rng, ["the maths test", "the driving theory test", "the chemistry exam", "the entrance exam", "the quiz", "the final exam"])
    facts = [f"<{who} scored {sc} out of {T} on {test}.|{who} got {sc} of {T} points on {test}.|On {test}, {who} scored {sc}/{T}.>",
             f"<The pass mark is {p}%.|You need {p}% to pass.|Passing takes {p}%.>"]
    q = f"<Did {who} pass?|Is that a pass?|Has {who} passed?|Did {who} make the pass mark?|Is {who} through?>"
    ask = tell(rng, facts, q, [f"If the pass mark is {p}%, did {who} pass with {sc} out of {T}?",
                               f"Is {sc} out of {T} a pass when the pass mark is {p}%?"], shuffle=False)
    prog = two(rng, f"answer (passed: {sc} / {T} >= {p}%, percent: round({sc} / {T} * 100, 1))",
               f"let score = {sc} / {T}\nanswer (passed: score >= {p}%, percent: round(score * 100, 1))")
    say = says(rng, f"<Yes|Yes, {who} passed|A pass>, with {vnum(pc)}%.|{vnum(pc)}%, so yes, a pass.|<Yes|Passed>: {vnum(pc)}% against {p}%.".join("<>")
               if ok else
               f"<No|Not quite|Sadly not>: {vnum(pc)}% against {p}%.|{vnum(pc)}%, so no, just under.|No, {who} got {vnum(pc)}%.".join("<>"))
    if not ok and pc < p - 5:
        say = [x.replace(", just under", "") for x in say]

    def lowest(r):
        k = math.ceil(cut)
        return fu(r, f"<What's the lowest passing score|How many points did {who} need to pass|What's the least score that passes> out of {T}?",
                  f"answer ceiling({p}% * {T})", str(k),
                  f"<{k} points.|{k} out of {T}.|At least {k}.>")

    def other(r):
        o = pick(r, [x for x in NAMES if x != who])
        s2 = max(0, min(T, int(near(r, cut, F(1), F(1, 6)))))
        p2 = dec(F(s2, T) * 100, 1)
        ok2 = F(s2, T) * 100 >= p
        return fu(r, f"<And {o}, with {s2}?|What about {o}, who got {s2}?|And if {o} scored {s2}?>",
                  f"answer (passed: {s2} / {T} >= {p}%, percent: round({s2} / {T} * 100, 1))",
                  rec(passed=ok2, percent=p2),
                  (f"<Yes, {o} passed|{o} passed too|Yes>, with {vnum(p2)}%." if ok2 else f"<No|Not {o}>: {vnum(p2)}%."),
                  follow=[lowest] if r.random() < 0.4 else [])

    return Problem(ask=[ask], program=prog, expect=rec(passed=ok, percent=pc), say=say, follow=[lowest, other],
                   clarify=(spin(rng, f"{who} scored {sc} out of {T} on {test}. Did {who} pass?"),
                            spin(rng, "<What's the pass mark?|What percentage do you need to pass?|What score counts as a pass?>"),
                            spin(rng, f"<{p}%.|It's {p}%.|You need {p}%.>")))


_FRACTION_ITEMS = [("pizza", "ate", "of a pizza"), ("cake", "ate", "of a cake"), ("garden", "dug", "of the garden"),
                   ("puzzle", "finished", "of the puzzle"), ("book", "read", "of the book"), ("wall", "painted", "of the wall"),
                   ("field", "mowed", "of the field"), ("bottle", "drank", "of a bottle of juice")]


@family("decisions", 2)
def fraction_bigger(rng):
    while True:
        b, d = rng.randint(2, 12), rng.randint(2, 12)
        a, c = rng.randint(1, b - 1), rng.randint(1, d - 1)
        if F(a, b) != F(c, d) and F(a, b).denominator == b and F(c, d).denominator == d and abs(F(a, b) - F(c, d)) < F(1, 4):
            break
    x, y = F(a, b), F(c, d)
    diff = abs(x - y)
    if rng.random() < 0.45:
        ask = spin(rng, f"<Is {a}/{b} bigger than {c}/{d}?|Which is bigger, {a}/{b} or {c}/{d}?|Is {a}/{b} more than {c}/{d}?|"
                        f"Compare {a}/{b} and {c}/{d}: is the first one bigger?|Is {a}/{b} greater than {c}/{d}, and by how much?|"
                        f"<Quick one|Fractions question|Settle this>: is {a}/{b} bigger than {c}/{d}?|I think {a}/{b} is more than {c}/{d}. Am I right?|"
                        f"Which is more: {a}/{b} or {c}/{d}? And by how much?|Is {a}/{b} of something more than {c}/{d} of it?>")
        prog = f"answer (bigger: {a}/{b} > {c}/{d}, difference: abs({a}/{b} - {c}/{d}))"
        exp = rec(bigger=x > y, difference=diff)
        say = says(rng, (f"<Yes|Yes, it is>: {a}/{b} is bigger by {vnum(diff)}.|<Yes|It is>, by {vnum(diff)}.".join("<>")) if x > y else
                   (f"<No|No, it isn't>: {c}/{d} is bigger, by {vnum(diff)}.|No. {c}/{d} is larger by {vnum(diff)}.".join("<>")))
        follow = []
    else:
        p, q = rng.sample(NAMES, 2)
        thing, verb, of = pick(rng, _FRACTION_ITEMS)
        ask = tell(rng, [f"{p} {verb} {a}/{b} {of}.", f"{q} {verb} {c}/{d} {of}."],
                   f"<Who {verb} more?|Which of them {verb} more?|Did {p} or {q} {base_verb(verb)} more?>",
                   [f"If {p} {verb} {a}/{b} {of} and {q} {verb} {c}/{d}, who {verb} more?"]).replace(f"{of}.", f"{of}.")
        if " of a " in of:
            ask = ask.replace(f"{q} {verb} {c}/{d} {of}", f"{q} {verb} {c}/{d} of another one the same size")
        prog = two(rng, f'answer (more: if {a}/{b} > {c}/{d} then "{p}" else "{q}", difference: abs({a}/{b} - {c}/{d}))',
                   f'let {p.lower()} = {a}/{b}\nlet {q.lower()} = {c}/{d}\nanswer (more: if {p.lower()} > {q.lower()} then "{p}" else "{q}", difference: abs({p.lower()} - {q.lower()}))')
        who = p if x > y else q
        exp = rec(more=who, difference=diff)
        say = says(rng, f"<{who} did, by {vnum(diff)} {of.replace('of a', 'of the').replace('of another', 'of the')}.|{who}, by {vnum(diff)}.|{who} {verb} more: {vnum(diff)} more.>")
        follow = []

    def third(r):
        while True:
            f2 = r.randint(2, 12)
            e2 = r.randint(1, f2 - 1)
            if F(e2, f2).denominator == f2 and F(e2, f2) not in (x, y):
                break
        z = F(e2, f2)
        big = max(x, y, z)
        lab = {x: f"{a}/{b}", y: f"{c}/{d}", z: f"{e2}/{f2}"}[big]
        return fu(r, f"<And which is biggest of {a}/{b}, {c}/{d} and {e2}/{f2}?|Now add {e2}/{f2}: which of the three is biggest?|"
                     f"What's the biggest of {a}/{b}, {c}/{d} and {e2}/{f2}?>",
                  f"answer max([{a}/{b}, {c}/{d}, {e2}/{f2}])", vnum(big),
                  f"<{lab} is the biggest.|The biggest is {lab}.|{lab}.>", also=[big] if lab != vnum(big) else [])

    def decimals(r):
        return fu(r, "<What are they as decimals, to 3 places?|And as decimals to 3 places?|Can you give both as decimals, rounded to 3 places?|What are both to 3 decimal places?>",
                  f"answer (first: round({a}/{b}, 3), second: round({c}/{d}, 3))",
                  rec(first=dec(x, 3), second=dec(y, 3)),
                  f"<{a}/{b} is about {vnum(dec(x, 3))} and {c}/{d} about {vnum(dec(y, 3))}.|About {vnum(dec(x, 3))} and {vnum(dec(y, 3))}.>")

    return Problem(ask=[ask], program=prog, expect=exp, say=say, follow=follow + [third, decimals])


def base_verb(v: str) -> str:
    return {"ate": "eat", "dug": "dig", "finished": "finish", "read": "read", "painted": "paint", "mowed": "mow",
            "drank": "drink"}[v]


_PARTS = [("bolt", "diameter", "mm", [6, 8, 10, 12, 16, 20], [F(1, 10), F(5, 100), F(2, 10)], 2),
          ("shaft", "diameter", "mm", [25, 30, 40, 50], [F(5, 100), F(2, 100), F(1, 10)], 2),
          ("board", "thickness", "mm", [18, 22, 25], [F(5, 10), F(3, 10)], 1),
          ("bag of flour", "weight", "g", [500, 1000, 2000], [F(10), F(15), F(20)], 0),
          ("bottle of water", "volume", "mL", [330, 500, 750], [F(5), F(8), F(10)], 0),
          ("steel rod", "length", "cm", [100, 120, 150, 200], [F(5, 10), F(1), F(2, 10)], 1)]


@family("decisions", 2)
def tolerance_check(rng):
    part, dim, u, targets, tols, places = pick(rng, _PARTS)
    t = pick(rng, targets)
    tol = pick(rng, tols)
    step = F(1, 10 ** max(places, len(vnum(tol).split(".")[1]) if "." in vnum(tol) else places))
    off = tol + pick(rng, [-1, 1]) * step * rng.randint(1, 3) if rng.random() < 0.5 else tol * F(rng.randint(0, 150), 100)
    off = dec(off, max(places, len(vnum(tol).split(".")[1]) if "." in vnum(tol) else places))
    if off <= 0:
        off = step
    x = t + pick(rng, [-1, 1]) * off
    pct = rng.random() < 0.3
    if pct:
        tp = pick(rng, [1, 2, 3, 5])
        tolv = F(tp, 100) * t
        x = t + pick(rng, [-1, 1]) * dec(tolv * F(rng.randint(60, 140), 100), places)
        if x == t:
            x = t + step
        spec = f"{t} {u}, give or take {tp}%"
    else:
        spec = f"{t} {u}, give or take {vnum(tol)} {u}"
    devn = abs(x - t)
    ok = devn <= (F(tp, 100) * t if pct else tol)
    facts = [f"<The {part} should <measure|be> {spec}.|The spec says {spec}.|The {dim} must be {spec}.>",
             f"<One {part} measures {vnum(x)} {u}.|The {part} on the bench measures {vnum(x)} {u}.|{an(part).capitalize()} {part} comes out at {vnum(x)} {u}.>"]
    q = "<Is it within tolerance?|Does it pass?|Is it within spec?|Is that within the tolerance?|Can it be used?|Is it acceptable?>"
    ask = tell(rng, facts, q, shuffle=False)
    X, T_ = f"{vnum(x)} {u}", f"{t} {u}"
    if pct:
        prog = f"let off = abs({X} - {T_})\nanswer (within: off <= {tp}% * {T_}, off_by: off)"
        lim = f"{vnum(F(tp, 100) * t)} {u}"
    else:
        prog = two(rng, f"answer (within: abs({X} - {T_}) <= {vnum(tol)} {u}, off_by: abs({X} - {T_}))",
                   f"let off = abs({X} - {T_})\nanswer (within: off <= {vnum(tol)} {u}, off_by: off)")
        lim = f"{vnum(tol)} {u}"
    d = f"{vnum(devn)} {u}"
    say = says(rng, (f"<Yes|Yes, it's within tolerance|It passes>: it's off by {d}.|<Yes|Within spec>, {d} from the target.|It's {d} out, so yes, it's fine.".join("<>")
                     if ok else f"<No|No, it's out of tolerance|It fails>: it's off by {d}.|<No|Out of spec>, {d} from the target.|It's {d} out, so no.".join("<>")))

    def another(r):
        y = t + pick(r, [-1, 1]) * dec((F(tp, 100) * t if pct else tol) * F(r.randint(20, 160), 100), max(places, 1) if not pct else places)
        dv = abs(y - t)
        ok2 = dv <= (F(tp, 100) * t if pct else tol)
        Y = f"{vnum(y)} {u}"
        prog2 = (f"let off = abs({Y} - {T_})\nanswer (within: off <= {tp}% * {T_}, off_by: off)" if pct else
                 f"let off = abs({Y} - {T_})\nanswer (within: off <= {vnum(tol)} {u}, off_by: off)")
        return fu(r, f"<And one at {Y}?|What about {an(part)} {part} that measures {Y}?|And if the next one is {Y}?|Another comes out at {Y}. That one?>",
                  prog2, rec(within=ok2, off_by=qty(dv, u)),
                  f"<{'Yes' if ok2 else 'No'}: it's off by {vnum(dv)} {u}.|{'That one passes' if ok2 else 'That one fails'}, {vnum(dv)} {u} out.>")

    def limits(r):
        lo, hi = (t - F(tp, 100) * t, t + F(tp, 100) * t) if pct else (t - tol, t + tol)
        tl = f"{tp}% * {T_}" if pct else f"{vnum(tol)} {u}"
        return fu(r, "<What range is allowed?|What are the limits?|What's the lowest and highest it can be?>",
                  f"answer (lowest_ok: {T_} - {tl}, highest_ok: {T_} + {tl})",
                  rec(lowest_ok=qty(lo, u), highest_ok=qty(hi, u)),
                  f"<From {vnum(lo)} to {vnum(hi)} {u}.|Anything between {vnum(lo)} {u} and {vnum(hi)} {u}.>")

    return Problem(ask=[ask], program=prog, expect=rec(within=ok, off_by=Raw(d)), say=say, follow=[limits, another])


_TRIPLES = [(3, 4, 5), (5, 12, 13), (8, 15, 17), (7, 24, 25), (20, 21, 29), (9, 40, 41), (6, 8, 10), (12, 16, 20), (9, 12, 15)]


@family("decisions", 2)
def right_angle(rng):
    k = pick(rng, [1, 1, 2, 3, 5, 10])
    a, b, c = (x * k for x in pick(rng, _TRIPLES))
    right = rng.random() < 0.5
    if not right:
        which = rng.randrange(3)
        delta = pick(rng, [-1, 1]) * pick(rng, [1, 1, 2, k])
        a, b, c = [v + (delta if i == which else 0) for i, v in enumerate((a, b, c))]
        a, b, c = sorted((a, b, c))
    ok = a * a + b * b == c * c
    sides = [a, b, c]
    rng.shuffle(sides)
    what, u = pick(rng, [("triangle", "cm"), ("triangular frame", "cm"), ("corner brace", "mm"), ("garden bed", "m" if c <= 30 else "dm"),
                         ("sail", "m" if c <= 20 else "dm"), ("ramp support", "cm"), ("roof truss", "dm" if c <= 30 else "cm")])
    if u == "dm":
        u = "cm"
    ss = f"{sides[0]} {u}, {sides[1]} {u} and {sides[2]} {u}"
    facts = [f"<{an(what).capitalize()} {what} has sides of {ss}.|The sides of the {what} are {ss}.|I'm building {an(what)} {what} with sides {ss}.>"]
    q = "<Is it right-angled?|Does it have a right angle?|Will the corner be square?|Is one of its angles 90 degrees?>"
    ask = tell(rng, facts, q.replace("90 degrees", "a right angle"))
    prog = two(rng, f"answer {a}^2 + {b}^2 = {c}^2", f"let a = {a}\nlet b = {b}\nlet longest = {c}\nanswer a^2 + b^2 = longest^2")
    say = says(rng, "<Yes, it's right-angled.|Yes: the two short sides squared add up to the longest squared.|Yes, it has a right angle.|"
                    "Yes. The corner opposite the longest side is square.|Right-angled, yes.|It does: Pythagoras checks out.>" if ok else
               "<No, it's not right-angled.|No: the squares of the short sides don't add up to the longest squared.|No right angle, no.|"
               "No. Pythagoras doesn't check out.|Not right-angled: the corner is off square.|It doesn't, no.>")

    def longest(r):
        e = math.isqrt(a * a + b * b)
        return fu(r, f"<What should the longest side be for a right angle?|How long would the longest side have to be?|What length gives a right angle with {a} {u} and {b} {u}?>",
                  f"answer sqrt({a}^2 + {b}^2)", str(e),
                  f"<{e} {u}.|It would need to be {e} {u}.|Exactly {e} {u}.>")

    fol = [longest] if math.isqrt(a * a + b * b) ** 2 == a * a + b * b else []

    def scaled(r):
        m = pick(r, [2, 3, 4])
        return fu(r, f"<And if every side were {m} times as long?|What if all the sides were {m} times longer?|And with each side times {m}?>",
                  f"answer ({m} * {a})^2 + ({m} * {b})^2 = ({m} * {c})^2", fmt(ok),
                  "<Still yes: scaling keeps the angles.|Yes, the angles don't change.>" if ok else "<Still no: scaling keeps the angles.|No, the angles stay the same.>")

    return Problem(ask=[ask], program=prog, expect=fmt(ok), say=say, follow=fol + [scaled])


@family("decisions", 2)
def triangle_sticks(rng):
    w = Who(rng)
    a, b = rng.randint(3, 30), rng.randint(3, 30)
    r0 = rng.random()
    if r0 < 0.3:
        c = a + b
    elif r0 < 0.5:
        c = a + b - 1
    elif r0 < 0.75:
        c = rng.randint(abs(a - b) + 1, a + b - 1)
    else:
        c = a + b + rng.randint(1, 10)
    sides = [a, b, c]
    rng.shuffle(sides)
    a, b, c = sides
    ok = a + b > c and a + c > b and b + c > a
    u = "cm"
    thing = pick(rng, ["sticks", "straws", "strips of card", "rods", "pieces of string", "lengths of wire"])
    facts = [f"<{w.s} {w.v('have', 'has')} three {thing}: {a} {u}, {b} {u} and {c} {u}.|There are three {thing}, of {a} {u}, {b} {u} and {c} {u}.>"]
    q = f"<Can {w.s} make a triangle with them?|Do they make a triangle?|Can they form a triangle?|Will they close into a triangle?>"
    ask = tell_(w, rng, facts, q, [f"Can {thing} of {a} {u}, {b} {u} and {c} {u} make a triangle?",
                               f"Do {a} {u}, {b} {u} and {c} {u} {thing} form a triangle?"])
    prog = f"answer {a} + {b} > {c} and {a} + {c} > {b} and {b} + {c} > {a}"
    big = max(a, b, c)
    rest = a + b + c - big
    say = says(rng, "<Yes, they make a triangle.|Yes: each pair is longer than the third.|They do, yes.|Yes, a triangle works.|"
                    "Yes. Any two of them together are longer than the other one.|A triangle, yes.|It works: they close up.>" if ok else
               "<No: the two shorter ones don't reach past the longest.|No, they can't make a triangle.|No triangle, I'm afraid.|They don't, no.|"
               "No. The longest is too long for the other two.|It can't close up, so no.|Not a triangle: the short ones are too short.>")

    def swap(r):
        c2 = r.randint(1, a + b + 5)
        ok2 = a + b > c2 and a + c2 > b and b + c2 > a
        return fu(r, f"<And if the {c} {u} one were {c2} {u}?|What if {w.s} <swap|{w.v('swap', 'swaps')}> the {c} {u} one for {c2} {u}?|And with {c2} {u} instead of {c} {u}?>"
                  .replace(f"<swap|{w.v('swap', 'swaps')}>", w.v("swap", "swaps")),
                  f"answer {a} + {b} > {c2} and {a} + {c2} > {b} and {b} + {c2} > {a}", fmt(ok2),
                  "<Then yes.|Yes, that works.|That makes a triangle.>" if ok2 else "<Then no.|No, that doesn't work either.|Still no triangle.>")

    def perim(r):
        return fu(r, "<And the perimeter if they did?|What's the total length of the three?|How long are they altogether?>",
                  f"answer {a} {u} + {b} {u} + {c} {u}", f"{a + b + c} {u}", f"<{a + b + c} {u}.|{a + b + c} {u} altogether.>")

    return Problem(ask=[ask], program=prog, expect=fmt(ok), say=say, follow=[swap, perim])


_RENT = [("an e-bike", 60, 120, 1800, 3500), ("a cello", 25, 60, 700, 2500), ("a car seat", 8, 20, 120, 350),
         ("a washing machine", 15, 30, 350, 900), ("a pram", 15, 35, 250, 900), ("a projector", 20, 50, 400, 1200),
         ("a carpet cleaner", 25, 45, 200, 450), ("a dishwasher", 15, 30, 300, 800)]


@family("decisions", 2)
def rent_or_buy(rng):
    w, s = Who(rng), sym(rng)
    item, rlo, rhi, plo, phi = pick(rng, _RENT)
    R = rng.randint(rlo, rhi)
    P = rng.randint(plo // 10, phi // 10) * 10
    n = max(2, round(F(P, R)) + rng.randint(-6, 6))
    if n * R == P:
        n += 1
    renting = n * R
    win = "renting" if renting < P else "buying"
    facts = [f"<Renting {item} costs {cash(R, s)} a month.|{item.capitalize()} rents for {cash(R, s)} a month.|The rental is {cash(R, s)} a month.>",
             f"<Buying one costs {cash(P, s)}.|A new one is {cash(P, s)}.|To buy, it's {cash(P, s)}.>",
             f"<{w.s} {w.v('need', 'needs')} it for {n} months.|It's for {n} months.|{w.s}'ll use it for {n} months.>".replace(f"{w.name}'ll", f"{w.name} will")]
    q = f"<Is it cheaper to rent or to buy?|Should {w.s} rent or buy?|Which is cheaper, renting or buying?|Rent or buy?>"
    ask = tell_(w, rng, facts, q, [f"If renting {item} is {cash(R, s)} a month and buying is {cash(P, s)}, which is cheaper for {n} months?"], shuffle=False)
    prog = two(rng, f'answer (cheaper: if {n} * {R} < {P} then "renting" else "buying", difference: abs({n} * {R} - {P}))',
               f'let renting = {n} * {R}\nlet buying = {P}\nanswer (cheaper: if renting < buying then "renting" else "buying", difference: abs(renting - buying))')
    d = cash(abs(renting - P), s)
    say = says(rng, f"<{win.capitalize()} is cheaper, by {d}.|<Go for|Choose> {win}: it saves {d}.|{win.capitalize()}, by {d}.|{win.capitalize()} saves {d}.|"
                    f"{win.capitalize()} works out {d} cheaper.|It's cheaper to {win[:-3].replace('rent', 'rent').replace('buy', 'buy')}, by {d}.|"
                    f"Over {n} months, {win} comes out {d} ahead.|{win.capitalize()} wins: {d} less in total.|The cheaper option is {win}, by {d}.>")

    def months(r):
        k = math.ceil(F(P, R))
        return fu(r, "<After how many months does renting cost as much as buying?|When does buying start to pay off?|How many months of rent add up to the price?>",
                  f"answer ceiling({P} / {R})", str(k),
                  f"<After {nw(k, 'month')}.|At {nw(k, 'month')}.|{nw(k, 'month')} of rent cost at least the price.>")

    def resale(r):
        v = r.randint(1, 6) * P // 10
        net = P - v
        w2 = "renting" if renting < net else "buying"
        if renting == net:
            v, net = 0, P
            w2 = win
        return fu(r, f"<And if {w.s} can sell it for {cash(v, s)} afterwards?|What if it sells for {cash(v, s)} at the end?|Counting a resale of {cash(v, s)}?>",
                  f'let renting = {n} * {R}\nlet buying = {P} - {v}\nanswer (cheaper: if renting < buying then "renting" else "buying", difference: abs(renting - buying))',
                  rec(cheaper=w2, difference=abs(renting - net)),
                  f"<Then {w2} is cheaper, by {cash(abs(renting - net), s)}.|{w2.capitalize()}, by {cash(abs(renting - net), s)}.>",
                  follow=[months] if r.random() < 0.3 else [])

    return Problem(ask=[ask], program=prog, expect=rec(cheaper=win, difference=abs(renting - P)), say=say, follow=[months, resale],
                   clarify=(spin(rng, f"Renting {item} costs {cash(R, s)} a month and buying one costs {cash(P, s)}. Should {w.s} rent or buy?"),
                            spin(rng, "<For how many months?|How long do you need it for?|How many months will you use it?>"),
                            spin(rng, f"<{n} months.|About {n} months.|For {n} months.>")))


# ================================================================================================= rates

TOOK = ("{v}.|It takes {v}.|That's {v}.|It would take {v}.|It'll take {v}.|{v} in all.|It comes to {v}.|"
        "The answer is {v}.|All done in {v}.|It needs {v}.|You're looking at {v}.|{v}, all told.|It's {v}.|"
        "That works out at {v}.|Altogether, {v}.")
AMOUNT = ("{v}.|That's {v}.|It comes to {v}.|The answer is {v}.|{v} in all.|About {v}.|It works out at {v}.|"
          "So {v}.|{v}, all told.|That makes {v}.|It's {v}.|That gives {v}.|Altogether, {v}.|You get {v}.")


def took(rng, v: str, extra: str = "", pool: str = TOOK, n: int = 8) -> list[str]:
    """Short replies around one value, in many sentence forms."""
    t = pool.replace("{v}", v) + ("|" + extra if extra else "")
    return says(rng, "<" + t + ">", n)


def hours_text(x, unit="hours") -> str:
    return f"{vnum(x)} {unit[:-1] if x == 1 else unit}"


_CREWS = [("painters", "paint the school", "days"), ("builders", "build the wall", "days"), ("pickers", "pick the orchard", "days"),
          ("volunteers", "clean the beach", "hours"), ("movers", "pack up the house", "hours"), ("gardeners", "clear the plot", "hours"),
          ("cleaners", "clean the office block", "hours"), ("roofers", "re-tile the roof", "days")]


@family("rates", 3)
def workers_time(rng):
    crew, job, unit = pick(rng, _CREWS)
    while True:
        k, d = rng.randint(2, 12), rng.randint(2, 20)
        m = rng.randint(2, 15)
        t = F(k * d, m)
        if m != k and (t * 2).denominator == 1:
            break
    facts = [f"<{k} {crew} can {job} in {d} {unit}.|It takes {k} {crew} {d} {unit} to {job}.|With {k} {crew}, it takes {d} {unit} to {job}.>"]
    q = (f"<How long would {m} {crew} take?|How many {unit} would it take {m} {crew}?|With {m} {crew}, how long does it take?|"
         f"If there were {m} {crew} instead, how long would it take?|What if {m} {crew} did it?>")
    ask = tell(rng, facts, q, [f"If {k} {crew} {job} in {d} {unit}, how long would {m} {crew} take, working at the same pace?",
                               f"How long do {m} {crew} need to {job}, if {k} of them take {d} {unit}?"])
    ask = ask.replace("What if", "How long if") if "What if" in ask else ask
    prog = two(rng, f"answer {k} * {d} / {m}", f"let work = {k} * {d}\nanswer work / {m}")
    say = took(rng, hours_text(t, unit), f"{m} {crew} need {hours_text(t, unit)}.|{hours_text(t, unit).capitalize()} at the same pace.")

    def crew_for(r):
        e = r.randint(2, max(2, d - 1))
        n = math.ceil(F(k * d, e))
        return fu(r, f"<How many {crew} would finish in {e} {unit}?|And to do it in {e} {unit}, how many {crew} are needed?|"
                     f"What's the fewest {crew} that can finish in {e} {unit}?>",
                  f"answer ceiling({k} * {d} / {e})", str(n),
                  f"<{n} {crew}.|At least {n} {crew}.|It needs {n} {crew}.|{n} of them.>")

    def other(r):
        m2 = pick(r, [x for x in range(2, 16) if x not in (k, m) and (F(k * d, x) * 2).denominator == 1] or [k])
        t2 = F(k * d, m2)
        return fu(r, f"<And {m2} {crew}?|What about {m2} {crew}?|And with {m2}?>",
                  f"answer {k} * {d} / {m2}", vnum(t2),
                  f"<{hours_text(t2, unit).capitalize()}.|Then it takes {hours_text(t2, unit)}.>",
                  follow=[crew_for] if r.random() < 0.35 else [])

    return Problem(ask=[ask], program=prog, expect=vnum(t), say=say, follow=[crew_for, other],
                   clarify=(spin(rng, f"{k} {crew} can {job} in {d} {unit}. <How long would it take with a different number of them?|How long if the team size changes?|How long with a different team?>"),
                            spin(rng, f"<How many {crew} will there be?|How many {crew} would you have?|How big is the new team?>"),
                            spin(rng, f"<{m}.|{m} {crew}.|There'd be {m}.>")))


@family("rates", 2)
def printer_pages(rng):
    w = Who(rng)
    machine, item, verb = pick(rng, [("printer", "pages", "prints"), ("copier", "copies", "makes"), ("label machine", "labels", "prints"),
                                     ("envelope stuffer", "envelopes", "fills")])
    r1 = rng.randint(8, 60)
    two_m = rng.random() < 0.45
    r2 = rng.randint(8, 60) if two_m else 0
    rate = r1 + r2
    t = F(rng.randint(4, 60)) if rng.random() < 0.7 else F(rng.randint(8, 120), 2)
    P = int(rate * t)
    t = F(P, rate)
    if two_m:
        facts = [f"<One {machine} {verb} {r1} {item} a minute and another {verb} {r2}.|{w.p.capitalize()} two {machine}s do {r1} and {r2} {item} a minute.>",
                 f"<The job is {P} {item}.|{w.s} {w.v('need', 'needs')} {P} {item}.|There are {P} {item} to do.>"]
        q = f"<How long do they take together?|Working together, how many minutes does it take?|How long if both run at once?>"
        prog = two(rng, f"answer {P} / ({r1} + {r2})", f"let rate = {r1} + {r2}\nanswer {P} / rate")
    else:
        facts = [f"<The {machine} {verb} {r1} {item} a minute.|{w.p.capitalize()} {machine} does {r1} {item} per minute.>",
                 f"<The job is {P} {item}.|{w.s} {w.v('need', 'needs')} {P} {item}.|There are {P} {item} to do.>"]
        q = f"<How long will it take?|How many minutes does the job take?|How long until it's done?>"
        prog = two(rng, f"answer {P} / {r1}", f"let rate = {r1}\nanswer {P} / rate")
    ask = tell_(w, rng, facts, q, shuffle=rng.random() < 0.5)
    tm = vnum(t)
    say = took(rng, f"{tm} minutes", f"{'They' if two_m else 'It'} <finish|finishes> in {tm} minutes.".replace("<finish|finishes>", "finish" if two_m else "finishes"))

    def in_time(r):
        mm = r.randint(3, 30)
        return fu(r, f"<How many {item} in {mm} minutes?|And how many {item} can {'they' if two_m else 'it'} do in {mm} minutes?|What gets done in {mm} minutes?>",
                  f"answer {('(' + str(r1) + ' + ' + str(r2) + ')') if two_m else r1} * {mm}", str(rate * mm),
                  f"<{rate * mm} {item}.|{rate * mm} {item} in {mm} minutes.>")

    def add(r):
        r3 = r.randint(8, 60)
        t3 = F(P, rate + r3)
        e = dec(t3, 2)
        rs = f"{r1} + {r2} + {r3}" if two_m else f"{r1} + {r3}"
        return fu(r, f"<And if another {machine} doing {r3} a minute joins in?|What if {an(machine)} {machine} that does {r3} {item} a minute helps?>",
                  f"answer round({P} / ({rs}), 2)", vnum(e),
                  f"<{'About ' if e != t3 else ''}{vnum(e)} minutes.|Then it takes {'about ' if e != t3 else ''}{vnum(e)} minutes.>",
                  follow=[in_time] if r.random() < 0.3 else [])

    if t.denominator not in (1, 2, 4, 5, 8, 10, 16, 20, 25, 40, 50, 100):
        prog = f"answer round({P} / ({r1} + {r2}), 2)" if two_m else f"answer round({P} / {r1}, 2)"
        e = dec(t, 2)
        say = took(rng, f"about {vnum(e)} minutes")
        return Problem(ask=[ask], program=prog, expect=vnum(e), say=say, follow=[in_time, add])
    return Problem(ask=[ask], program=prog, expect=tm, say=say, follow=[in_time, add])


@family("rates", 2)
def bath_leak(rng):
    w = Who(rng)
    tub, liquid, vlo, vhi, alo, ahi = pick(rng, [("bath", "tap", 120, 300, 8, 15), ("paddling pool", "hose", 200, 1500, 10, 20),
                                                 ("water butt", "hose", 100, 300, 5, 15), ("fish tank", "tap", 50, 400, 5, 10),
                                                 ("trough", "pipe", 100, 600, 5, 20)])
    while True:
        a = F(rng.randint(alo * 2, ahi * 2), 2)
        b = F(rng.randint(1, 6), 2)
        net = a - b
        mins = rng.randint(4, 120)
        V = net * mins
        if net > 0 and V.denominator == 1 and vlo <= V <= vhi:
            break
    facts = [f"<The {liquid} runs at {vnum(a)} litres a minute.|The {liquid} gives {vnum(a)} L per minute.>",
             f"<A leak lets out {vnum(b)} litres a minute.|The {tub} leaks {vnum(b)} L per minute.|The plug leaks {vnum(b)} litres a minute.>",
             f"<The {tub} holds {vnum(V)} litres.|It takes {vnum(V)} L to fill the {tub}.>"]
    if tub != "bath":
        facts[1] = facts[1].replace("The plug leaks", f"The {tub} loses")
    q = f"<How long does it take to fill?|How many minutes until it's full?|How long to fill the {tub}?|When will it be full?>"
    q = q.replace("When will it be full?", "How long until it's full?")
    ask = tell_(w, rng, facts, q, [f"If the {liquid} runs at {vnum(a)} L a minute and {vnum(b)} L a minute leaks out, how long does {an(vnum(V))} {vnum(V)} L {tub} take to fill?"])
    prog = two(rng, f"answer {vnum(V)} L / ({vnum(a)} L/min - {vnum(b)} L/min)",
               f"let net = {vnum(a)} L/min - {vnum(b)} L/min\nanswer {vnum(V)} L / net")
    say = took(rng, f"{mins} minutes", f"The {tub} is full after {mins} minutes.|It fills in {mins} minutes.")

    def no_leak(r):
        e = dec(V / a, 1)
        return fu(r, "<And if the leak is fixed?|How long without the leak?|What if the plug didn't leak?>",
                  f"answer round({vnum(V)} / {vnum(a)}, 1)", vnum(e),
                  f"<{'About ' if e != V / a else ''}{vnum(e)} minutes.|Then {'about ' if e != V / a else ''}{vnum(e)} minutes.>")

    def lost(r):
        return fu(r, "<How much water leaks away while it fills?|How many litres are lost on the way?|How much goes down the leak?>",
                  f"answer {vnum(b)} L/min * {mins} min", f"{vnum(b * mins)} L",
                  f"<{vnum(b * mins)} litres.|{vnum(b * mins)} L leak away.>")

    return Problem(ask=[ask], program=prog, expect=f"{mins} min", say=say, follow=[no_leak, lost])


_PAIRS = [(a, b) for a in range(2, 31) for b in range(a, 41) if (F(a * b, a + b) * 100).denominator == 1]


@family("rates", 2)
def together_time(rng):
    a, b = pick(rng, _PAIRS)
    if rng.random() < 0.5:
        a, b = b, a
    unit = pick(rng, ["hours", "minutes"])
    kind = rng.random()
    if kind < 0.5:
        x, y = pick(rng, [("the first pipe", "the second pipe"), ("the big hose", "the small hose"), ("the first pump", "the second pump")])
        tank = pick(rng, ["the pool", "the tank", "the pond", "the reservoir"])
        facts = [f"<{x.capitalize()} fills {tank} in {a} {unit}.|On its own, {x} takes {a} {unit} to fill {tank}.>",
                 f"<{y.capitalize()} fills it in {b} {unit}.|{y.capitalize()} alone takes {b} {unit}.>"]
        q = f"<How long with both running?|How long do they take together?|Together, how long does it take to fill?|With both on, how long until it's full?>"
    else:
        p, q_ = rng.sample(NAMES, 2)
        job = pick(rng, ["paint the fence", "weed the garden", "mark the exams", "fold the leaflets", "stack the wood"])
        facts = [f"<{p} can {job} in {a} {unit}.|Alone, {p} takes {a} {unit} to {job}.>",
                 f"<{q_} can do it in {b} {unit}.|{q_} takes {b} {unit} alone.>"]
        q = f"<How long if they work together?|Together, how long does it take?|How long would it take the two of them?|If they share the job, how long does it take?>"
    ask = tell(rng, facts, q, shuffle=False)
    t = F(a * b, a + b)
    prog = two(rng, f"symbol t\nanswer solve t / {a} + t / {b} = 1 for t", f"answer 1 / (1 / {a} + 1 / {b})")
    exp = f"t = {vnum(t)}" if prog.startswith("symbol") else vnum(t)
    say = took(rng, hours_text(t, unit), f"Together, {hours_text(t, unit)}.|{hours_text(t, unit)} working together.")

    def third(r):
        c = r.randint(2, 40)
        t3 = F(1) / (F(1, a) + F(1, b) + F(1, c))
        e = dec(t3, 2)
        return fu(r, f"<And if a third <one|helper> that takes {c} {unit} alone joins in?|What if a third, who needs {c} {unit} alone, helps too?|And with a third taking {c} {unit} on its own?>",
                  f"answer round(1 / (1 / {a} + 1 / {b} + 1 / {c}), 2)", vnum(e),
                  f"<{'About ' if e != t3 else ''}{hours_text(e, unit)}.|Then {'about ' if e != t3 else ''}{hours_text(e, unit)}.>")

    first = x if kind < 0.5 else p

    def share(r):
        e = dec(F(b, a + b) * 100, 1)
        ab = "" if e == F(b, a + b) * 100 else "about "
        return fu(r, f"<What share of the work does {first} do?|How much of the job does {first} do, in percent?|"
                     f"What percentage of it is done by {first}?>",
                  f"answer round({b} / ({a} + {b}) * 100, 1)", vnum(e),
                  f"<{ab}{vnum(e)}%.|{first[0].upper() + first[1:]} does {ab}{vnum(e)}% of it.|That's {ab}{vnum(e)}% of the work.>".replace("<a", "<A"))

    return Problem(ask=[ask], program=prog, expect=exp, say=say, follow=[third, share])


@family("rates", 2)
def reading_time(rng):
    w = Who(rng)
    if rng.random() < 0.5:
        P = rng.randint(12, 90) * 10
        r = rng.randint(10, 60)
        h = pick(rng, [F(1, 2), F(1), F(3, 2), F(2), F(3)])
        per_day = r * h
        days = math.ceil(P / per_day)
        facts = [f"<The book has {P} pages.|{w.p.capitalize()} novel is {P} pages long.|It's {an(P)} {P}-page book.>",
                 f"<{w.s} {w.v('read', 'reads')} {r} pages an hour.|{w.p.capitalize()} reading speed is {r} pages an hour.>",
                 f"<{w.s} {w.v('read', 'reads')} {vnum(h)} hours a day.|Every day {w.s} {w.v('get', 'gets')} {vnum(h)} hours of reading.>"
                 .replace(" 1 hours", " 1 hour")]
        q = f"<How many days to finish it?|How many days will the book take?|On which day of reading will {w.s} finish?|How long, in days, until it's done?>"
        ask = tell_(w, rng, facts, q, shuffle=rng.random() < 0.5)
        prog = two(rng, f"answer ceiling({P} / ({r} * {vnum(h)}))", f"let per_day = {r} * {vnum(h)}\nanswer ceiling({P} / per_day)")
        say = took(rng, plural(days, "day"), f"{w.y} {w.yv('finish', 'finishes')} on day {days}.|It's done on day {days}.")

        def faster(r2):
            r3 = r + r2.randint(5, 20)
            d3 = math.ceil(F(P) / (r3 * h))
            return fu(r2, f"<And at {r3} pages an hour?|What if {w.s} <read|{w.v('read', 'reads')}> {r3} pages an hour?|And reading {r3} pages an hour?|With {r3} pages an hour instead?>"
                      .replace(f"<read|{w.v('read', 'reads')}>", w.v("read", "reads")),
                      f"answer ceiling({P} / ({r3} * {vnum(h)}))", str(d3), f"<{plural(d3, 'day')}.|Then {plural(d3, 'day')}.|It drops to {plural(d3, 'day')}.>")

        def per_day_q(r2):
            return fu(r2, "<How many pages is that a day?|How many pages a day is that?|And pages per day?>",
                      f"answer {r} * {vnum(h)}", vnum(per_day), f"<{vnum(per_day)} pages a day.|That's {vnum(per_day)} pages each day.>")
        return Problem(ask=[ask], program=prog, expect=str(days), say=say, follow=[faster, per_day_q])
    words = rng.randint(3, 40) * 100
    r = pick(rng, [30, 35, 40, 45, 50, 60, 70, 75, 80])
    t = dec(F(words, r), 1)
    task = pick(rng, ["essay", "report", "cover letter", "blog post", "speech"])
    facts = [f"<{w.s} {w.v('type', 'types')} {r} words a minute.|{w.p.capitalize()} typing speed is {r} words per minute.>",
             f"<The {task} is {words} words.|{w.s} {w.v('have', 'has')} {an(words)} {words}-word {task} to type up.|The {task} runs to {words} words.>"]
    q = "<How long will typing it take?|How many minutes to type it?|How long, in minutes, to type the whole thing?|How long does it take to type up?>"
    ask = tell_(w, rng, facts, q, shuffle=rng.random() < 0.5)
    prog = f"answer round({words} / {r}, 1)"
    ab = "" if t == F(words, r) else "about "
    say = took(rng, f"{ab}{vnum(t)} minutes")

    def speech(r2):
        sp = pick(r2, [120, 130, 140, 150, 160])
        e = dec(F(words, sp), 1)
        return fu(r2, f"<And reading it aloud at {sp} words a minute?|How long to read it out at {sp} words per minute?|If it's read aloud at {sp} words a minute, how long is that?>",
                  f"answer round({words} / {sp}, 1)", vnum(e), f"<{'About ' if e != F(words, sp) else ''}{vnum(e)} minutes.|{'About ' if e != F(words, sp) else ''}{vnum(e)} minutes out loud.>")

    return Problem(ask=[ask], program=prog, expect=vnum(t), say=say, follow=[speech])


@family("rates", 2)
def pump_tank(rng):
    w = Who(rng)
    tank, vlo, vhi, rlo, rhi = pick(rng, [("water tank", 1000, 10000, 20, 100), ("swimming pool", 20000, 60000, 100, 400),
                                          ("rain barrel", 150, 300, 5, 20), ("cistern", 500, 3000, 10, 60),
                                          ("garden pond", 500, 5000, 10, 60), ("hot tub", 800, 1600, 15, 40)])
    while True:
        r = rng.randint(rlo, rhi)
        if r > 50:
            r = r // 5 * 5
        mins = rng.randint(1, 100) * 3
        fill = r * mins
        start = 0 if rng.random() < 0.6 else fill * rng.randint(1, 40) // 1000 * 10
        V = fill + start
        if vlo <= V <= vhi and (fill / r) == mins:
            break
    facts = [f"<The pump moves {r} litres a minute.|{w.p.capitalize()} pump does {r} L per minute.>",
             f"<The {tank} holds {V} litres.|It takes {V} L to fill the {tank}.>"]
    if start:
        facts.append(f"<There are already {start} litres in it.|It already has {start} L in it.>")
    q = "<How long until it's full?|How many minutes to fill it?|How long will the pump take?|How long does filling it take?>"
    ask = tell_(w, rng, facts, q, shuffle=False)
    vol = f"({V} L - {start} L)" if start else f"{V} L"
    prog = two(rng, f"answer {vol} / {r} L/min", f"let rate = {r} L/min\nanswer {vol} / rate")
    say = took(rng, f"{mins} minutes", f"The pump fills it in {mins} minutes.")

    def hours(r2):
        hh = F(mins, 60)
        return fu(r2, "<And in hours?|How many hours is that?|What's that in hours?|Can you give that in hours?>",
                  f"answer {vol} / {r} L/min in h", f"{vnum(hh)} h",
                  f"<{hours_text(hh)}.|That's {vnum(hh)} h.|{hours_text(hh)} exactly.>")

    def second(r2):
        r3 = r2.randint(rlo, rhi)
        e = dec(F(V - start, r + r3), 1)
        return fu(r2, f"<And with a second pump doing {r3} litres a minute?|What if another {r3} L/min pump helps?|Adding a pump of {r3} litres a minute, how long?>",
                  f"answer round({V - start if not start else '(' + str(V) + ' - ' + str(start) + ')'} / ({r} + {r3}), 1)", vnum(e),
                  f"<{'About ' if e != F(V - start, r + r3) else ''}{vnum(e)} minutes.|Then {'about ' if e != F(V - start, r + r3) else ''}{vnum(e)} minutes.|It drops to {'about ' if e != F(V - start, r + r3) else ''}{vnum(e)} minutes.>",
                  )

    return Problem(ask=[ask], program=prog, expect=f"{mins} min", say=say, follow=[hours, second])


_BODY = [("heart beats", "beats", 55, 95, "<My|Her|His> resting heart rate is"), ("breathes", "breaths", 12, 20, "breath"),
         ("blinks", "blinks", 12, 20, "blink")]


@family("rates", 2)
def per_minute_to_day(rng):
    what = pick(rng, ["heart", "breath", "blink", "drip", "steps"])
    w = Who(rng, we=False)
    if what == "heart":
        r = rng.randint(55, 95)
        fact = f"<{w.p.capitalize()} resting heart rate is {r} beats a minute.|{w.p.capitalize()} heart beats {r} times a minute.>"
        noun = "beats"
    elif what == "breath":
        r = rng.randint(12, 20)
        fact = f"<{w.s} {w.v('take', 'takes')} {r} breaths a minute.|{w.p.capitalize()} breathing rate is {r} breaths a minute.>"
        noun = "breaths"
    elif what == "blink":
        r = rng.randint(12, 20)
        fact = f"<{w.s} {w.v('blink', 'blinks')} about {r} times a minute.|{w.p.capitalize()} eyes blink {r} times a minute.>"
        noun = "blinks"
    elif what == "drip":
        r = rng.randint(5, 40)
        fact = f"<A leaky tap drips {r} times a minute.|The tap drips {r} drops a minute.>"
        noun = "drops"
    else:
        r = rng.randint(80, 130)
        fact = f"<On a walk {w.s} {w.v('take', 'takes')} {r} steps a minute.|{w.p.capitalize()} walking pace is {r} steps a minute.>"
        noun = "steps"
    span = pick(rng, ["day", "hour", "week"]) if what not in ("steps",) else pick(rng, ["hour"])
    if what == "steps":
        hrs = pick(rng, [F(1, 2), F(1), F(3, 2), F(2)])
        q = f"<How many steps in {hours_text(hrs)} of walking?|How many steps does {an(vnum(hrs))} {vnum(hrs)}-hour walk take?>".replace(" 1 hours", " 1 hour")
        prog = f"answer {r} * ({vnum(hrs)} h / 1 min)"
        val = r * hrs * 60
    else:
        q = (f"<How many {noun} is that in {an(span)} {span}?|How many {noun} {an(span)} {span}?|What's that per {span}?|"
             f"How many {noun} in one {span}?|Over a whole {span}, how many {noun} is that?>")
        sp = {"day": "1 d", "hour": "1 h", "week": "1 week"}[span]
        prog = two(rng, f"answer {r} * ({sp} / 1 min)", f"let per_minute = {r}\nanswer per_minute * ({sp} / 1 min)")
        val = r * {"day": 1440, "hour": 60, "week": 10080}[span]
    ask = tell_(w, rng, [fact], q)
    say = took(rng, f"{val} {noun}", pool=AMOUNT)

    def year(r2):
        v = r * 525600
        return fu(r2, f"<And in a year of 365 days?|How many in a 365-day year?|What about a whole year of 365 days?|And over 365 days?>",
                  f"answer {r} * (365 d / 1 min)", str(v), f"<{v} {noun}.|About {v} {noun} a year.|{v} in a year.>")

    def slower(r2):
        r3 = max(1, r - r2.randint(2, 10))
        v = r3 * 1440
        return fu(r2, f"<And at {r3} a minute, per day?|What if it were {r3} a minute: how many a day?|At {r3} per minute, how many in a day?>",
                  f"answer {r3} * (1 d / 1 min)", str(v), f"<{v} {noun} a day.|{v} a day.|Then {v} {noun}.>")

    return Problem(ask=[ask], program=prog, expect=vnum(val), say=say, follow=[year, slower])


@family("rates", 2)
def download_time(rng):
    w = Who(rng)
    thing = pick(rng, ["game", "film", "update", "backup", "photo archive", "video course"])
    size = rng.randint(2, 120) * 100
    speed = pick(rng, [5, 8, 10, 12, 15, 20, 25, 40, 50, 100])
    secs = F(size, speed)
    mins = dec(secs / 60, 1)
    facts = [f"<The {thing} is {size} MB.|{w.p.capitalize()} {thing} is {size} MB.|The {thing} file is {size} MB.>",
             f"<The connection downloads {speed} MB a second.|{w.p.capitalize()} internet gets {speed} MB per second.|Downloads run at {speed} MB a second.>"]
    q = "<How many minutes will the download take?|How long to download it, in minutes?|How long until it's downloaded?|In minutes, how long is the download?>"
    ask = tell_(w, rng, facts, q, shuffle=rng.random() < 0.5)
    prog = two(rng, f"answer round({size} / {speed} / 60, 1)", f"let seconds = {size} / {speed}\nanswer round(seconds / 60, 1)")
    ab = "" if mins == secs / 60 else "about "
    say = took(rng, f"{ab}{hours_text(mins, 'minutes')}")

    def in_secs(r):
        return fu(r, "<And in seconds?|How many seconds is that?|What's that in seconds?|Exactly how many seconds?>",
                  f"answer {size} / {speed}", vnum(secs), f"<{vnum(secs)} seconds.|That's {vnum(secs)} s.|{vnum(secs)} seconds exactly.>")

    def slow(r):
        sp = pick(r, [x for x in (2, 4, 5, 8, 10, 20) if x != speed])
        e = dec(F(size, sp) / 60, 1)
        return fu(r, f"<And at {sp} MB a second?|What if the speed drops to {sp} MB per second?|On {an(sp)} {sp} MB/s connection?>",
                  f"answer round({size} / {sp} / 60, 1)", vnum(e),
                  f"<{'About ' if e != F(size, sp) / 60 else ''}{hours_text(e, 'minutes')}.|Then {'about ' if e != F(size, sp) / 60 else ''}{hours_text(e, 'minutes')}.>",
                  follow=[in_secs] if r.random() < 0.3 else [])

    return Problem(ask=[ask], program=prog, expect=vnum(mins), say=say, follow=[in_secs, slow])


@family("rates", 2)
def candle_burn(rng):
    w = Who(rng)
    while True:
        h = rng.randint(8, 30)
        r = F(rng.randint(2, 15), 10)
        t = F(h) / r
        if (t * 10).denominator == 1:
            break
    thing = pick(rng, ["candle", "pillar candle", "church candle", "taper candle"])
    facts = [f"<{an(thing).capitalize()} {thing} is {h} cm tall.|{w.p.capitalize()} {thing} stands {h} cm high.|The {thing} is {h} cm.>",
             f"<It burns {vnum(r)} cm an hour.|It burns down {vnum(r)} cm per hour.|It loses {vnum(r)} cm every hour.>"]
    q = "<How long will it burn?|How many hours does it last?|How long until it's burned down?|For how many hours will it burn?>"
    ask = tell_(w, rng, facts, q, shuffle=False)
    prog = two(rng, f"answer {h} cm / {vnum(r)} cm/h", f"let rate = {vnum(r)} cm/h\nanswer {h} cm / rate")
    say = took(rng, f"{hours_text(t)}", f"It lasts {hours_text(t)}.|It burns for {hours_text(t)}.")

    def after(r2):
        k = r2.randint(1, max(1, int(t) - 1))
        left = h - r * k
        return fu(r2, f"<How tall is it after {k} hours?|What's left after {k} hours?|After {k} hours of burning, how tall is it?|And its height after {k} hours?>"
                  .replace(" 1 hours", " 1 hour"),
                  f"answer {h} cm - {vnum(r)} cm/h * {k} h", f"{vnum(left)} cm",
                  f"<{vnum(left)} cm.|It's {vnum(left)} cm tall then.|{vnum(left)} cm are left.>")

    def evenings(r2):
        e = pick(r2, [2, 3, 4])
        n = math.floor(t / e)
        return fu(r2, f"<How many evenings of {e} hours will it last?|If {w.s} <light|{w.v('light', 'lights')}> it {e} hours an evening, how many full evenings is that?|For {e}-hour evenings, how many does it cover?>"
                  .replace(f"<light|{w.v('light', 'lights')}>", w.v("light", "lights")),
                  f"answer floor({h} / {vnum(r)} / {e})", str(n),
                  f"<{plural(n, 'full evening')}.|{n} evenings, in full.|It covers {plural(n, 'evening')}.>")

    return Problem(ask=[ask], program=prog, expect=f"{vnum(t)} h", say=say, follow=[after, evenings])


@family("rates", 2)
def weekly_pay(rng):
    w = Who(rng, we=False)
    s = sym(rng)
    rate = F(rng.randint(24, 70), 2)
    hpd = pick(rng, [4, 5, 6, 7, F(15, 2), 8])
    days = rng.randint(2, 6)
    week = rate * hpd * days
    job = pick(rng, ["at the café", "at the warehouse", "as a tutor", "at the cinema", "in the shop", "on the farm"])
    facts = [f"<{w.s} {w.v('earn', 'earns')} {cash(rate, s)} an hour {job}.|The pay {job} is {cash(rate, s)} an hour.|{w.s} {w.v('work', 'works')} {job} for {cash(rate, s)} an hour.>",
             f"<{w.s} {w.v('work', 'works')} {vnum(hpd)} hours a day, {days} days a week.|Each week it's {days} days of {vnum(hpd)} hours.|The shifts are {vnum(hpd)} hours long, {days} times a week.>"]
    q = f"<How much is that a week?|What does {w.s} earn per week?|What's the weekly pay?|How much does that come to each week?>"
    ask = tell_(w, rng, facts, q, shuffle=rng.random() < 0.4)
    prog = two(rng, f"answer {amt(rate)} * {vnum(hpd)} * {days}", f"let per_day = {amt(rate)} * {vnum(hpd)}\nanswer per_day * {days}")
    say = took(rng, cash(week, s) + " a week", pool=AMOUNT)

    def year(r):
        wk = r.randint(40, 50)
        return fu(r, f"<And over {wk} weeks?|How much in a year of {wk} working weeks?|What about {wk} weeks of work?|And for {wk} weeks?>",
                  f"answer {amt(rate)} * {vnum(hpd)} * {days} * {wk}", vnum(week * wk),
                  f"<{cash(week * wk, s)}.|That's {cash(week * wk, s)} over {wk} weeks.|{cash(week * wk, s)} in all.>")

    def raise_(r):
        p = pick(r, [3, 4, 5, 8, 10])
        nw = dec(week * (1 + F(p, 100)), 2)
        return fu(r, f"<And after {an(p)} {p}% raise?|What if the hourly pay goes up {p}%?|With {an(p)} {p}% pay rise, what's the week?>",
                  f"answer round({amt(rate)} * (1 + {p}%) * {vnum(hpd)} * {days}, 2)", vnum(nw),
                  f"<{cash(nw, s)} a week.|Then {cash(nw, s)} a week.|It rises to {cash(nw, s)}.>", follow=[year] if r.random() < 0.3 else [])

    return Problem(ask=[ask], program=prog, expect=vnum(week), say=say, follow=[year, raise_],
                   clarify=(spin(rng, f"{w.s} {w.v('earn', 'earns')} {cash(rate, s)} an hour {job} and {w.v('work', 'works')} {days} days a week. How much is that a week?"),
                            spin(rng, "<How many hours a day?|How long is each shift?|How many hours are worked each day?>"),
                            spin(rng, f"<{vnum(hpd)} hours.|{vnum(hpd)} hours a day.|Shifts of {vnum(hpd)} hours.>")))


@family("rates", 2)
def piece_pay(rng):
    w = Who(rng, we=False)
    s = sym(rng)
    job, piece, pieces, plo, phi, nlo, nhi = pick(rng, [
        ("stuffing envelopes", "envelope", "envelopes", 4, 12, 80, 250), ("ironing shirts", "shirt", "shirts", 100, 250, 8, 20),
        ("picking strawberries", "punnet", "punnets", 40, 120, 10, 30), ("making bracelets", "bracelet", "bracelets", 100, 300, 4, 10),
        ("delivering leaflets", "leaflet", "leaflets", 3, 10, 100, 400), ("assembling chairs", "chair", "chairs", 400, 1000, 2, 5),
        ("washing cars", "car", "cars", 600, 1500, 2, 4)])
    p = F(rng.randint(plo, phi), 100)
    n = rng.randint(nlo, nhi)
    h = pick(rng, [2, 3, 4, 5, 6, 8])
    total = p * n * h
    facts = [f"<{w.s} {w.v('get', 'gets')} {cash(p, s)} per {piece} for {job}.|{job.capitalize()} pays {cash(p, s)} {an(piece)} {piece}.>",
             f"<{w.s} can do {n} {pieces} an hour.|{w.p.capitalize()} pace is {n} {pieces} an hour.>",
             f"<{w.s} {w.v('work', 'works')} {h} hours.|The shift is {h} hours.>"]
    q = f"<How much does {w.s} earn?|What does the shift pay?|How much is that for the shift?|What's the pay for {h} hours?>"
    ask = tell_(w, rng, facts, q, shuffle=rng.random() < 0.5)
    prog = two(rng, f"answer {amt(p)} * {n} * {h}", f"let per_hour = {amt(p)} * {n}\nanswer per_hour * {h}")
    say = took(rng, cash(total, s), pool=AMOUNT)

    def target(r):
        T = r.randint(5, 50) * 10
        k = math.ceil(T / p)
        return fu(r, f"<How many {pieces} to earn {cash(T, s)}?|How many {pieces} make {cash(T, s)}?|To earn {cash(T, s)}, how many {pieces} does it take?>",
                  f"answer ceiling({T} / {amt(p)})", str(k), f"<{k} {pieces}.|At least {k} {pieces}.|{k} of them.>")

    def hourly(r):
        return fu(r, "<And per hour?|What's that per hour?|How much is that an hour?|What does it pay an hour?>",
                  f"answer {amt(p)} * {n}", vnum(p * n), f"<{cash(p * n, s)} an hour.|That's {cash(p * n, s)} per hour.>")

    return Problem(ask=[ask], program=prog, expect=vnum(total), say=say, follow=[target, hourly])


_DENS = [("olive oil", F(92, 100), "g/mL", "mL"), ("milk", F(103, 100), "g/mL", "mL"), ("honey", F(14, 10), "g/mL", "mL"),
         ("sea water", F(1025, 1000), "g/mL", "mL"), ("aluminium", F(27, 10), "g/cm^3", "cm^3"), ("oak", F(75, 100), "g/cm^3", "cm^3"),
         ("iron", F(787, 100), "g/cm^3", "cm^3"), ("ice", F(92, 100), "g/cm^3", "cm^3"), ("petrol", F(74, 100), "g/mL", "mL")]


@family("rates", 2)
def density_mass(rng):
    stuff, d, du, vu = pick(rng, _DENS)
    say_u = {"mL": "mL", "cm^3": "cm³"}[vu]
    say_du = {"g/mL": "g per mL", "g/cm^3": "g per cm³"}[du]
    if rng.random() < 0.55:
        V = rng.randint(2, 200) * 5
        m = d * V
        ask = tell(rng, [f"<{stuff.capitalize()} has a density of {vnum(d)} {say_du}.|The density of {stuff} is {vnum(d)} {say_du}.>"],
                   f"<What does {V} {say_u} of {stuff} weigh?|How heavy is {V} {say_u} of it?|What's the mass of {V} {say_u}?|How many grams is {V} {say_u}?>")
        prog = two(rng, f"answer {vnum(d)} {du} * {V} {vu}", f"let density = {vnum(d)} {du}\nanswer density * {V} {vu}")
        exp = f"{vnum(m)} g"
        say = took(rng, f"{vnum(m)} g", "It weighs {v}.".replace("{v}", f"{vnum(m)} g"), pool=AMOUNT.replace("About {v}.|", ""))
    else:
        M = rng.randint(1, 100) * 10
        V = dec(M / d, 1)
        ask = tell(rng, [f"<{stuff.capitalize()} has a density of {vnum(d)} {say_du}.|The density of {stuff} is {vnum(d)} {say_du}.>"],
                   f"<What volume does {M} g of {stuff} take up?|How many {say_u} is {M} g?|What's the volume of {M} g of it?>")
        prog = f"answer round({M} / {vnum(d)}, 1)"
        exp = vnum(V)
        say = took(rng, f"{'about ' if V != M / d else ''}{vnum(V)} {say_u}", pool=AMOUNT.replace("About {v}.|", ""))
    W = rng.randint(2, 20) * 5

    def other(r):
        m2 = d * W
        return fu(r, f"<And {W} {say_u}?|What about {W} {say_u}?|And the mass of {W} {say_u}?|How about {W} {say_u}?>",
                  f"answer {vnum(d)} {du} * {W} {vu}", f"{vnum(m2)} g", f"<{vnum(m2)} g.|That's {vnum(m2)} g.|{vnum(m2)} grams.>")

    def kilo(r):
        e = dec(1000 / d, 1)
        return fu(r, f"<How many {say_u} make a kilogram?|What volume weighs 1 kg?|How much of it is 1 kg, by volume?>",
                  f"answer round(1000 / {vnum(d)}, 1)", vnum(e), f"<{'About ' if e != 1000 / d else ''}{vnum(e)} {say_u}.|{'About ' if e != 1000 / d else ''}{vnum(e)} {say_u} weigh a kilogram.>",
                  also=[1000])

    return Problem(ask=[ask], program=prog, expect=exp, say=say, follow=[other, kilo])


@family("rates", 2)
def dilution(rng):
    w = Who(rng)
    stuff = pick(rng, ["cordial", "bleach solution", "plant food", "cleaning fluid", "juice concentrate", "disinfectant"])
    while True:
        s_ = pick(rng, [10, 20, 25, 30, 40, 50, 60, 80])
        t = pick(rng, [2, 4, 5, 8, 10, 12, 15, 20, 25])
        A = rng.randint(1, 20) * 50
        tot = F(A * s_, t)
        if t < s_ and tot.denominator == 1 and tot <= 10000:
            break
    add = tot - A
    facts = [f"<{w.s} {w.v('have', 'has')} {A} mL of {stuff} at {s_}% strength.|There's {A} mL of {s_}% {stuff}.|A bottle holds {A} mL of {stuff} at {s_}%.>",
             f"<It should be used at {t}%.|The label says to use it at {t}%.|{w.s} {w.v('want', 'wants')} it at {t}%.>"]
    q = "<How much water should be added?|How much water goes in?|How many mL of water does it need?|How much water to add?>"
    ask = tell_(w, rng, facts, q, shuffle=False)
    prog = two(rng, f"answer {A} * {s_}% / {t}% - {A}", f"let total = {A} * {s_}% / {t}%\nanswer total - {A}")
    say = took(rng, f"{vnum(add)} mL of water", pool=AMOUNT.replace("About {v}.|", "").replace("{v}, all told.|", "") + f"|Add {vnum(add)} mL of water.|Top it up with {vnum(add)} mL of water.")

    def total(r):
        return fu(r, "<How much liquid is there then?|And the total amount afterwards?|What's the total volume after that?|How much will there be in all?>",
                  f"answer {A} * {s_}% / {t}%", vnum(tot), f"<{vnum(tot)} mL in all.|{vnum(tot)} mL.|There's {vnum(tot)} mL then.>")

    def weaker(r):
        t2 = pick(r, [x for x in (1, 2, 4, 5, 8, 10) if x < s_ and x != t and F(A * s_, x).denominator == 1] or [t])
        a2 = F(A * s_, t2) - A
        return fu(r, f"<And for {t2}%?|What if it should be {t2}%?|And to get {t2}% instead?>",
                  f"answer {A} * {s_}% / {t2}% - {A}", vnum(a2), f"<{vnum(a2)} mL of water.|Then add {vnum(a2)} mL.>",
                  )

    return Problem(ask=[ask], program=prog, expect=vnum(add), say=say, follow=[total, weaker])


@family("rates", 2)
def defect_rate(rng):
    item = pick(rng, ["light bulbs", "phone screens", "bottles", "bolts", "circuit boards", "eggs", "tiles", "zips"])
    while True:
        n = rng.randint(2, 50) * 100
        d = rng.randint(1, 60)
        per = F(d * 1000, n)
        if (per * 100).denominator == 1 and d < n // 10:
            break
    place = pick(rng, ["A quality check", "An inspector", "The factory", "A sample test"])
    found = f"<{place} found {d} faulty {item} in {n}.|Out of {n} {item} checked, {d} were faulty.|{d} of {n} {item} failed the check.>"
    q = "<How many is that per 1000?|What's the defect rate per 1000?|How many faulty ones per 1000 is that?|Per 1000 items, how many are faulty?>"
    ask = tell(rng, [found], q)
    prog = two(rng, f"answer {d} / {n} * 1000", f"let rate = {d} / {n}\nanswer rate * 1000")
    say = took(rng, f"{vnum(per)} per 1000", pool=AMOUNT.replace("About {v}.|", ""))

    def batch(r):
        m = r.randint(2, 100) * 500
        e = dec(F(d * m, n), 1)
        return fu(r, f"<How many faulty ones would you expect in a batch of {m}?|And in an order of {m}?|About how many of {m} would be faulty?|In {m} {item}, how many faulty?>",
                  f"answer round({d} / {n} * {m}, 1)", vnum(e),
                  f"<{'About ' if e != F(d * m, n) else ''}{vnum(e)}.|Expect {'about ' if e != F(d * m, n) else ''}{vnum(e)} faulty.|{'Around ' if e != F(d * m, n) else ''}{vnum(e)} of them.>")

    def percent(r):
        e = dec(F(d * 100, n), 2)
        return fu(r, "<And as a percentage?|What percentage is that?|What's that in percent?|How many percent is that?>",
                  f"answer round({d} / {n} * 100, 2)", vnum(e), f"<{vnum(e)}%.|That's {vnum(e)}%.|About {vnum(e)}%.>".replace("About", "Exactly" if e == F(d * 100, n) else "About"))

    return Problem(ask=[ask], program=prog, expect=vnum(per), say=say, follow=[batch, percent])


@family("rates", 2)
def percent_growth(rng):
    kind = rng.random()
    n = rng.randint(2, 10)
    if kind < 0.35:
        P = rng.randint(20, 900) * 100
        r = pick(rng, [1, 2, 3, 4, 5, 6, F(15, 10), F(25, 10)])
        town = pick(rng, ["A town", "A village", "A city district", "An island"])
        facts = [f"<{town} has {P} people.|The population of {town.lower()[2:] if town.startswith('A ') else town.lower()[3:]} is {P}.>".replace(
                     "The population of town", "The town's population").replace("The population of village", "The village's population")
                 .replace("The population of city district", "The district's population").replace("The population of island", "The island's population"),
                 f"<It grows {vnum(r)}% a year.|It grows by {vnum(r)}% every year.|The population rises {vnum(r)}% a year.>"]
        q = f"<How many people after {n} years?|What will the population be in {n} years?|How big will it be after {n} years?>"
        val = dec(P * (1 + F(r) / 100) ** n, 0)
        prog = two(rng, f"answer round({P} * (1 + {vnum(r)}%)^{n})",
                   f"answer round(repeat people from {P} for i in 1..{n}: people * (1 + {vnum(r)}%))")
        exp = vnum(val)
        say = took(rng, f"about {vnum(val)} people", pool=AMOUNT.replace("About {v}.|", ""))
        unit_say = lambda v: f"about {vnum(dec(v, 0))} people"  # noqa: E731
        rnd = 0
    else:
        s = sym(rng)
        up = kind < 0.7
        r = pick(rng, [2, 3, 4, 5, 6, 8]) if up else pick(rng, [8, 10, 12, 15, 20, 25])
        if up:
            what, lo, hi = pick(rng, [("a season ticket", 300, 1500), ("a garage's monthly rent", 60, 200), ("a yearly gym membership", 150, 700),
                                      ("a box of printer paper", 20, 60), ("a cinema ticket", 9, 16), ("a loaf of bread", 2, 5)])
            P = shop_price(rng, lo, hi)
        else:
            what, lo, hi = pick(rng, [("a new car", 150, 600), ("a delivery van", 200, 600), ("a tractor", 300, 1500), ("a boat", 50, 400),
                                      ("a laptop", 8, 30)])
            P = F(rng.randint(lo, hi) * 100)
        facts = [f"<{what[0].upper() + what[1:]} is {cash(P, s)} now.|Right now {what} is {cash(P, s)}.>" if up else
                 f"<{what.capitalize()} costs {cash(P, s)}.|{what.capitalize()} is bought for {cash(P, s)}.>",
                 f"<The price goes up {r}% a year.|It rises by {r}% every year.>" if up else
                 f"<It loses {r}% of its value each year.|Its value drops {r}% a year.>"]
        q = (f"<What will it cost in {n} years?|What's the price after {n} years?|How much after {n} years of rises?>" if up else
             f"<What is it worth after {n} years?|What's its value in {n} years?|How much is it worth {n} years on?>")
        f_ = (1 + F(r, 100)) if up else (1 - F(r, 100))
        val = dec(P * f_ ** n, 2)
        sign = "+" if up else "-"
        prog = two(rng, f"answer round({amt(P)} * (1 {sign} {r}%)^{n}, 2)",
                   f"answer round(repeat price from {amt(P)} for i in 1..{n}: price * (1 {sign} {r}%), 2)")
        exp = vnum(val)
        say = took(rng, cash(val, s), pool=AMOUNT.replace("About {v}.|", ""))
        unit_say = lambda v: cash(dec(v, 2), s)  # noqa: E731
        rnd = 2
    ask = tell(rng, facts, q, shuffle=False)
    base = P
    fac = (1 + F(r) / 100) if kind < 0.35 else f_
    sgn = "+" if (kind < 0.35 or kind < 0.7) else "-"
    rs = vnum(r)
    Ps = str(P) if kind < 0.35 else amt(P)

    def longer(r2):
        n2 = n + r2.randint(1, 10)
        v = dec(base * fac ** n2, rnd)
        return fu(r2, f"<And after {n2} years?|What about {n2} years?|And in {n2} years?|How about after {n2} years?>",
                  f"answer round({Ps} * (1 {sgn} {rs}%)^{n2}{', 2' if rnd else ''})", vnum(v),
                  f"<{unit_say(v).capitalize()}.|After {n2} years, {unit_say(v)}.|That's {unit_say(v)}.>")

    def double(r2):
        k = 1
        while (fac ** k < 2) if fac > 1 else (fac ** k > F(1, 2)):
            k += 1
        word = "doubled" if fac > 1 else "halved"
        cond = f"{Ps} * (1 {sgn} {rs}%)^k >= 2 * {Ps}" if fac > 1 else f"{Ps} * (1 {sgn} {rs}%)^k <= {Ps} / 2"
        return fu(r2, f"<After how many years has it {word}?|How many years until it has {word}?|In which year does it first reach {'double' if fac > 1 else 'half'} its start?>",
                  f"answer first([k for k in 1..100 where {cond}])", str(k),
                  f"<After {plural(k, 'year')}.|In year {k}.|It takes {plural(k, 'year')}.>")

    return Problem(ask=[ask], program=prog, expect=exp, say=say, follow=[longer, double])


@family("rates", 2)
def half_life(rng):
    what, u = pick(rng, [("medicine in the blood", "mg"), ("caffeine in the body", "mg"), ("radioactive sample", "g"),
                         ("chlorine in the pool", "g"), ("tracer dye", "mg")])
    T = pick(rng, [2, 3, 4, 5, 6, 8, 12])
    k = rng.randint(2, 6)
    A = rng.randint(1, 40) * 2 ** rng.randint(1, 4) * 5
    t = k * T
    val = F(A, 2 ** k)
    facts = [f"<A dose of {A} {u} of {what.split(' in ')[0]} is taken.|There are {A} {u} of {what} to start with.|The {what} starts at {A} {u}.>"
             .replace("A dose of", "A dose of").replace(f"{A} {u} of radioactive sample is taken", f"{A} {u} of a radioactive sample is measured")
             .replace(f"{A} {u} of chlorine is taken", f"{A} {u} of chlorine is added").replace(f"{A} {u} of tracer dye is taken", f"{A} {u} of tracer dye is injected"),
             f"<Its amount halves every {T} hours.|It has a half-life of {T} hours.|Every {T} hours, half of it is gone.>"]
    q = f"<How much is left after {t} hours?|What's left after {t} hours?|How many {u} remain after {t} hours?>"
    ask = tell(rng, facts, q, shuffle=False)
    prog = two(rng, f"answer {A} {u} / 2^({t} / {T})", f"answer repeat amount from {A} {u} for i in 1..{t} / {T}: amount / 2")
    say = took(rng, f"{vnum(val)} {u}", pool=AMOUNT.replace("About {v}.|", ""))

    def below(r):
        X = max(1, int(val) // 2) if val >= 2 else 1
        kk = 1
        while F(A, 2 ** kk) >= X:
            kk += 1
        return fu(r, f"<After how many hours is it below {X} {u}?|When does it drop under {X} {u}?|How many hours until there's less than {X} {u}?>",
                  f"answer first([n * {T} for n in 1..50 where {A} / 2^n < {X}])", str(kk * T),
                  f"<After {kk * T} hours.|At {kk * T} hours.|It takes {kk * T} hours.>")

    def other_t(r):
        k2 = r.randint(1, 8)
        v2 = F(A, 2 ** k2)
        return fu(r, f"<And after {k2 * T} hours?|What about after {k2 * T} hours?|How much at {k2 * T} hours?>",
                  f"answer {A} {u} / 2^({k2 * T} / {T})", f"{vnum(v2)} {u}",
                  f"<{vnum(v2)} {u}.|{vnum(v2)} {u} are left.|That leaves {vnum(v2)} {u}.>", follow=[below] if r.random() < 0.3 else [])

    return Problem(ask=[ask], program=prog, expect=f"{vnum(val)} {u}", say=say, follow=[below, other_t])


_TRADES = [("apples", "pears", "plums", "cost the same as"), ("shells", "beads", "feathers", "trade for"),
           ("blue tokens", "red tokens", "gold tokens", "are worth"), ("stamps", "postcards", "badges", "swap for"),
           ("marbles", "conkers", "stickers", "trade for")]


@family("rates", 2)
def chained_trade(rng):
    a_, b_, c_, verb = pick(rng, _TRADES)
    while True:
        p, q = rng.randint(2, 6), rng.randint(2, 6)
        r, s_ = rng.randint(2, 6), rng.randint(2, 6)
        n = rng.randint(2, 12) * s_
        res = F(n * r * p, s_ * q)
        if p != q and r != s_ and res.denominator == 1:
            break
    facts = [f"<{p} {a_} {verb} {q} {b_}.|At the market, {p} {a_} {verb} {q} {b_}.|You can get {q} {b_} for {p} {a_}.>",
             f"<{r} {b_} {verb} {s_} {c_}.|And {r} {b_} {verb} {s_} {c_}.|Also, {s_} {c_} can be had for {r} {b_}.>"]
    q_ = (f"<How many {a_} {verb} {n} {c_}?|For {n} {c_}, how many {a_} is that?|How many {a_} equal {n} {c_}?|"
          f"How many {a_} would I need for {n} {c_}?|What's {n} {c_} worth in {a_}?|If I want {n} {c_}, how many {a_} do I give?>")
    ask = tell(rng, facts, q_, shuffle=False)
    prog = two(rng, f"answer {n} * {r} / {s_} * {p} / {q}", f"let {ident2(b_)} = {n} * {r} / {s_}\nanswer {ident2(b_)} * {p} / {q}")
    say = took(rng, f"{vnum(res)} {a_}", pool=AMOUNT.replace("About {v}.|", ""))

    def back(r2):
        m = r2.randint(2, 10) * p * r
        e = F(m * q * s_, p * r)
        return fu(r2, f"<And the other way: how many {c_} for {m} {a_}?|How many {c_} {verb} {m} {a_}?|Going back, {m} {a_} make how many {c_}?>",
                  f"answer {m} * {q} / {p} * {s_} / {r}", vnum(e), f"<{vnum(e)} {c_}.|That's {vnum(e)} {c_}.>")

    def middle(r2):
        e = F(n * r, s_)
        return fu(r2, f"<And how many {b_} is that?|How many {b_} for the {n} {c_}?|What's {n} {c_} in {b_}?>",
                  f"answer {n} * {r} / {s_}", vnum(e), f"<{vnum(e)} {b_}.|That's {vnum(e)} {b_}.>")

    return Problem(ask=[ask], program=prog, expect=vnum(res), say=say, follow=[back, middle])


def ident2(x: str) -> str:
    return x.replace(" ", "_")


@family("rates", 2)
def generator_fuel(rng):
    w = Who(rng)
    while True:
        r = F(rng.randint(5, 40), 10)
        V = rng.randint(5, 60)
        hrs = F(V) / r
        if (hrs * 10).denominator == 1:
            break
    machine = pick(rng, ["generator", "diesel heater", "water pump", "boat engine", "outboard motor"])
    facts = [f"<The {machine} burns {vnum(r)} {'litre' if r == 1 else 'litres'} an hour.|{w.p.capitalize()} {machine} uses {vnum(r)} L of fuel per hour.>",
             f"<Its tank holds {V} litres.|A full tank is {V} L.|The tank takes {V} litres.>"]
    q = "<How long does a full tank last?|How many hours on one tank?|How long will it run on a full tank?|How many hours of running from a full tank?>"
    ask = tell_(w, rng, facts, q, shuffle=rng.random() < 0.5)
    prog = two(rng, f"answer {V} L / {vnum(r)} L/h", f"let rate = {vnum(r)} L/h\nanswer {V} L / rate")
    say = took(rng, f"{hours_text(hrs)}", f"A full tank lasts {hours_text(hrs)}.|It runs for {hours_text(hrs)}.")

    def days(r2):
        h = pick(r2, [3, 4, 5, 6, 8, 10, 12])
        e = dec(F(V) / (r * h), 2)
        return fu(r2, f"<If it runs {h} hours a day, how many days is that?|At {h} hours a day, how many days does a tank last?|And in days, running {h} hours a day?>",
                  f"answer round({V} / ({vnum(r)} * {h}), 2)", vnum(e),
                  f"<{'About ' if e != F(V) / (r * h) else ''}{plural(e, 'day')}.|{'About ' if e != F(V) / (r * h) else ''}{plural(e, 'day')} of running.>")

    def weekend(r2):
        h = r2.randint(10, 60)
        need = r * h
        return fu(r2, f"<How much fuel for {h} hours of running?|And for {h} hours, how many litres?|How many litres does it burn in {h} hours?>",
                  f"answer {vnum(r)} L/h * {h} h", f"{vnum(need)} L",
                  f"<{vnum(need)} litres.|That's {vnum(need)} L.|It burns {vnum(need)} litres.>", follow=[days] if r2.random() < 0.3 else [])

    return Problem(ask=[ask], program=prog, expect=f"{vnum(hrs)} h", say=say, follow=[days, weekend])

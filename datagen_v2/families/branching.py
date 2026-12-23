"""Branching: the question says what to reply in each case ("if it is over 50 reply ..., otherwise ..."), and the
reply is the branch that holds. Every problem has rules in `obey`; `core.RULES` lists them."""

from __future__ import annotations

import json
import re
from fractions import Fraction as F

from core import NAMES, SHOP, Problem, an, and_list, dec, family, ident, money, people, pick, plural, spin, vnum

# ------------------------------------------------------------------------------------------------- helpers

# a closing word on how bare the reply must be; empty now and then
BARE = ("<Nothing else.|No other words.|Don't add anything.|No explanation, please.|Nothing more than that.|"
        "Just that, please.|Leave out everything else.|Say nothing more.||>")
FOLLOW_LEADS = "<|||||OK.|Thanks.|Got it.|Right.|Same rule.|Same deal.|Next:|Now this:|Same again:>"


def wordings(r, build, n: int = 3) -> list[str]:
    """n wordings of one problem: `build(r)` draws the sentence forms afresh each time, never the facts."""
    return [re.sub(r" {2,}", " ", build(r)).strip() for _ in range(n)]


def put(r, facts: str, rule: str, tail: str = "") -> str:
    """The facts and the rule in either order, then the closing words."""
    body = f"{facts} {rule}" if r.random() < 0.6 else f"{rule} {facts}"
    return spin(r, f"{body} {tail}".strip())


def again(r, text: str, n: int = 3, leads: bool = True) -> list[str]:
    """A follow-up's wordings, now and then after a few words that change nothing."""
    out = []
    for _ in range(n):
        lead, q = spin(r, FOLLOW_LEADS) if leads else "", spin(r, text)
        out.append(f"{lead} {q}" if lead else q)
    return out


def q(text: str) -> str:
    """A text the reply must use, in double quotes."""
    return f'"{text}"'


def amt(x) -> str:
    """An amount as digits: 12, 12.90."""
    x = dec(x, 2)
    if x.denominator == 1:
        return str(x.numerator)
    c = abs(x * 100).numerator
    return ("-" if x < 0 else "") + f"{c // 100}.{c % 100:02d}"


def other(r, pool, avoid):
    """A value from pool other than `avoid`."""
    return r.choice([x for x in pool if x != avoid])


# ------------------------------------------------------------------------------------------------- two labels


@family("branching", 2)
def budget_label(rng):
    """One of two exact words, by whether a total is within a budget."""
    yes, no = pick(rng, [("OK", "TOO MUCH"), ("yes", "no"), ("within", "over"), ("FITS", "OVER"), ("go", "stop"),
                         ("fine", "too expensive"), ("affordable", "not affordable"), ("Y", "N")])
    item = pick(rng, SHOP)
    budget = rng.choice([50, 60, 80, 100, 120, 150])
    price = rng.randint(6, budget // 2)

    def count_for(r, fits, avoid=None, B=budget):
        most = B // price
        pool = range(2, most + 1) if fits else range(max(2, most + 1), most + 6)
        if not pool:
            pool = range(max(2, most + 1), most + 6)
        return other(r, pool, avoid) if len(pool) > 1 else pool[0]

    def rule(r):
        Y, N = q(yes), q(no)
        return pick(r, [
            f"If <the total|that|it> <is within|fits|stays within|doesn't go over> <the|my> budget, <reply|answer|say> {Y}; "
            f"<otherwise|if not|if it doesn't>, <reply|answer|say> {N}.",
            f"<Reply|Answer> {Y} if I can afford <it|them|that> and {N} if I can't.",
            f"<Reply|Answer> with {N} if <it|the total> goes over <the|my> budget<, and| and with> {Y} <otherwise|if it doesn't>.",
            f"Unless the total is over my budget, <reply|say> {Y}; if it is, <reply|say> {N}.",
            f"Should the total go over <the|my> budget, reply {N}. Otherwise reply {Y}.",
            f"When it fits, just say {Y}. When it doesn't, just say {N}.",
            f"Your reply must be exactly one of the following: {Y} if the total is within budget, {N} if it is not.",
            f"In case the total is more than I have, say {N}; else {Y}.",
            f"<Tell me|Let me know> {Y} or {N}: {Y} for within budget, {N} for over it.",
        ])

    def make(r, k, B, how="open"):
        fits = k * price <= B
        word = yes if fits else no
        if how == "open":
            def build(r):
                each = f"<at|for> ${price} each"
                facts = pick(r, [f"I have ${B} and want {plural(k, item)} {each}.",
                                 f"My budget is ${B}. I'm buying {plural(k, item)} that cost ${price} each.",
                                 f"{plural(k, item).capitalize()} {each}, with ${B} to spend.",
                                 f"I'd like {plural(k, item)}. They're ${price} each and I've got ${B}.",
                                 f"With ${B} in my pocket, I'm looking at {plural(k, item)} {each}."])
                return put(r, facts, rule(r), BARE)
            ask = wordings(r, build)
        elif how == "count":
            ask = again(r, f"<And|What about|And for|And if I want> {plural(k, item)}<?| instead?| then?>")
        else:
            ask = again(r, f"<And if|What if|Suppose> my budget <were|was> ${B}<?| instead?>")
        nxt = []
        if how != "budget":
            nxt.append(lambda r2: make(r2, k, rebudget(r2, k, not fits), "budget"))
        if how != "count":
            nxt.append(lambda r2: make(r2, count_for(r2, not fits, k, B), B, "count"))
        return Problem(ask=ask, program=f'answer if {k} * {price} <= {B} then "{yes}" else "{no}"',
                       expect=f'"{word}"', say=[word], obey=[("is", word)], keep=[yes, no], follow=nxt)

    def rebudget(r, k, fits):
        cost = k * price
        return -(-cost // 10) * 10 + r.choice([0, 10, 20]) if fits else max(10, (cost - 1) // 10 * 10 - r.choice([0, 10]))

    return make(rng, count_for(rng, rng.random() < 0.5), budget)


# ------------------------------------------------------------------------------------------------- three bands

# what is measured, how it is combined ("avg" or "sum"), the band labels, the two limits, the unit word, the range a
# reading is drawn from, and how the facts are told
_BANDS = [
    dict(what="average", how="avg", labels=("cold", "mild", "hot"), lim=(10, 20), unit="degrees", lo=0, hi=32,
         facts=["The <daytime highs|noon temperatures> <this week|lately> were {list} degrees.",
                "<We recorded|I logged> highs of {list} degrees.",
                "Here are the <daily highs|temperatures>: {list} degrees."]),
    dict(what="average", how="avg", labels=("quiet", "normal", "busy"), lim=(100, 200), unit="visitors", lo=40, hi=280,
         facts=["The <museum|shop|library> had {list} visitors on <recent|the last few> days.",
                "Daily visitor counts <so far|this week>: {list}.",
                "<We counted|I counted> {list} visitors on <successive|consecutive> days."]),
    dict(what="total weight", how="sum", labels=("light", "standard", "heavy"), lim=(5, 15), unit="kg", lo=1, hi=8,
         facts=["I'm packing a parcel with items of {list} kg.",
                "The parcel holds things weighing {list} kg.",
                "Into the box go items of {list} kg."]),
    dict(what="total", how="sum", labels=("bronze", "silver", "gold"), lim=(50, 80), unit="points", lo=5, hi=35,
         facts=["My scores in the rounds were {list}.",
                "I scored {list} points across the rounds.",
                "The team got {list} points in its games."]),
]


def _band(v, lim) -> int:
    return 0 if v < lim[0] else 1 if v <= lim[1] else 2


def _band_rule(r, s) -> str:
    a, b, c = (q(x) for x in s["labels"])
    lo, hi, u, w = s["lim"][0], s["lim"][1], s["unit"], s["what"]
    return pick(r, [
        f"If the {w} is below {lo} {u}, reply {a}; if it is from {lo} to {hi} {u}, reply {b}; if it is above {hi} {u}, reply {c}.",
        f"<Reply|Answer> {a} for <under|below> {lo} {u}, {b} for {lo} to {hi} {u} and {c} for <over|above> {hi} {u}.",
        f"Answer with one word: {a} (the {w} below {lo}), {b} ({lo} to {hi}) or {c} (above {hi}).",
        f"Under {lo} {u} is {a}, {lo} to {hi} {u} is {b}, and anything over {hi} {u} is {c}. <Tell me which.|Which is it?>",
        f"Your reply must be exactly one of the following: {a} if the {w} is under {lo} {u}, {b} if it is between {lo} and "
        f"{hi} {u} inclusive, {c} otherwise.",
        f"Should the {w} come out over {hi} {u}, say {c}; should it be under {lo} {u}, say {a}; else say {b}.",
        f"Label the {w}: {a} when it's below {lo} {u}, {c} when it's above {hi} {u}, and {b} when it's in between "
        f"(both ends included).",
    ])


@family("branching", 2)
def three_bands(rng):
    """One of three exact words, by the band a computed average or total falls in."""
    s = pick(rng, _BANDS)
    lim, labels = s["lim"], s["labels"]

    def readings(r, band):
        while True:
            xs = [r.randint(s["lo"], s["hi"]) for _ in range(r.randint(3, 5))]
            if s["unit"] == "kg" and r.random() < 0.4:
                xs = [x + F(1, 2) * r.randint(0, 1) for x in xs]
            v = sum(xs) / len(xs) if s["how"] == "avg" else sum(xs)
            if _band(v, lim) == band and (s["how"] == "sum" or len(set(xs)) > 1):
                return xs, v

    def make(r, band, how="open"):
        xs, v = readings(r, band)
        lst = and_list([vnum(x) for x in xs])
        word = labels[band]
        if how == "open":
            ask = wordings(r, lambda r: put(r, spin(r, pick(r, s["facts"])).replace("{list}", lst), _band_rule(r, s), BARE))
        else:
            ask = again(r, f"<And|What about|And if they were|And for> {lst}<| {s['unit']}>?")
        nums = ", ".join(vnum(x) for x in xs)
        v_expr = f"mean(xs)" if s["how"] == "avg" else "sum(xs)"
        prog = (f"let xs = [{nums}]\nlet v = {v_expr}\n"
                f'answer if v < {lim[0]} then "{labels[0]}" else if v <= {lim[1]} then "{labels[1]}" else "{labels[2]}"')
        nxt = [] if how == "second" else [lambda r2: make(r2, other(r2, range(3), band), "second")]
        return Problem(ask=ask, program=prog, expect=q(word), say=[word], obey=[("is", word)], keep=list(labels),
                       follow=nxt)

    first = rng.randrange(3)
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, other(r2, range(3), first), "other"))
    return p


# ------------------------------------------------------------------------------------------------- parity


@family("branching", 1)
def even_or_odd(rng):
    """A sum or a product; one exact word for even, another for odd."""
    ev, od = pick(rng, [("even", "odd"), ("EVEN", "ODD"), ("E", "O"), ("yes", "no"), ("pairs up", "one left over")])

    def draw_expr(r, even):
        if r.random() < 0.5:
            xs = [r.randint(11, 99) for _ in range(r.randint(2, 4))]
            if (sum(xs) % 2 == 0) != even:
                xs[-1] += 1
            return xs, "+", sum(xs)
        xs = [r.randrange(3, 40, 2) for _ in range(r.randint(2, 3))]
        if even:
            xs[r.randrange(len(xs))] += 1
        v = 1
        for x in xs:
            v *= x
        return xs, "*", v

    def say_expr(r, xs, op):
        if op == "+":
            t = pick(r, [f"the <sum|total> of {and_list(xs)}", " + ".join(map(str, xs))])
        else:
            t = pick(r, [f"the product of {and_list(xs)}", " times ".join(map(str, xs))])
        return re.sub(r"<([^<>]*)>", lambda m: r.choice(m.group(1).split("|")), t)

    def rule(r, it):
        E, O = q(ev), q(od)
        return pick(r, [
            f"If {it} is even, <reply|answer|say> {E}; if it's odd, <reply|answer|say> {O}.",
            f"<Reply|Answer> {E} when {it} is even and {O} when it is odd.",
            f"Is {it} even? Reply {E} if so, {O} if not.",
            f"Take {it}. Even means {E}, odd means {O}<. Reply with that alone|; that's all I want to hear>.",
            f"Your reply must be exactly {E} or {O}: {E} for an even result, {O} for an odd one. The number is {it}.",
            f"Unless {it} is odd, reply {E}; otherwise reply {O}.",
            f"Should {it} turn out odd, say {O}; else say {E}.",
        ])

    def make(r, even, how="open"):
        xs, op, v = draw_expr(r, even)
        word = ev if v % 2 == 0 else od
        if how == "open":
            ask = wordings(r, lambda r: spin(r, f"{rule(r, say_expr(r, xs, op))} {BARE}"))
        else:
            ask = again(r, f"<And|What about|And for> {say_expr(r, xs, op)}?")
        prog = f'answer if ({f" {op} ".join(map(str, xs))}) mod 2 = 0 then "{ev}" else "{od}"'
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.random() < 0.5, "second")]
        return Problem(ask=ask, program=prog, expect=q(word), say=[word], obey=[("is", word)], keep=[ev, od], follow=nxt)

    first = rng.random() < 0.5
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, not first, "flip"))
    return p


# ------------------------------------------------------------------------------------------------- numbers


def _primes(lo, hi):
    return [n for n in range(lo, hi) if n > 1 and all(n % d for d in range(2, int(n ** 0.5) + 1))]


_PRIMES = _primes(40, 600)


def _composite(r):
    """A composite number and its smallest factor above 1, not always 2."""
    p = r.choice([2, 3, 3, 5, 5, 7, 7, 7, 11, 11, 13, 17, 19, 23])
    while True:
        m = r.randint(p, 600 // p)
        if m >= p and all(m % d for d in range(2, p)) and 40 <= p * m < 600:
            return p * m, p


def _number(r, prime: bool):
    return (r.choice(_PRIMES), None) if prime else _composite(r)


@family("branching", 2)
def prime_or_factor(rng):
    """"prime" for a prime, otherwise its smallest factor above 1 and nothing else."""
    word = pick(rng, ["prime", "PRIME", "Prime", "it's prime"])

    def rule(r, n):
        P = q(word)
        intro = pick(r, ["", "", f"Take {n}.", f"My number is {n}.", f"Here's a number: {n}.", f"Look at {n}.",
                         f"Consider the number {n}."])
        x = n if not intro else pick(r, ["it", "the number", "that number"])
        rule = pick(r, [
            f"If {x} is prime, <reply|answer|say> {P}; if not, <reply|answer> with its smallest factor above 1<| and nothing else>.",
            f"Is {x} prime? If it is, just say {P}. If it isn't, give me only its smallest factor bigger than 1.",
            f"<Reply|Answer> {P} if {x} is a prime number, and otherwise <reply|answer> with the smallest number above 1 "
            f"that divides it<, nothing else|, just the number|>.",
            f"Should {x} be prime, your whole reply is {P}; should it not be, your whole reply is its smallest factor above 1.",
            f"Unless {x} is prime, tell me its smallest factor other than 1<| (just the number)>; if it is prime, reply {P}.",
            f"Your reply must be one of two things: {P} when {x} is prime, or the smallest divisor of {x} above 1 when "
            f"it is not.",
            f"When {x} is prime, say {P}<| and nothing more>. When it's not, say its smallest factor above 1<| and nothing else>.",
            f"In case {x} is not prime, I want its smallest factor above 1 and that's all; else reply {P}.",
            f"<Give me|Tell me> the smallest factor of {x} above 1, or {P} if there is none below {x} itself.",
            f"For a prime, reply {P}. For anything else, reply with the smallest factor above 1. The number is {n}."
            if not intro else f"For a prime, reply {P}. For anything else, reply with the smallest factor above 1.",
        ])
        tail = pick(r, ["", "", "", "No other words.", "Nothing else in the reply.", "Just one of those, please.",
                        "Don't explain."])
        return f"{intro} {rule} {tail}"

    def make(r, prime, how="open"):
        n, p = _number(r, prime)
        reply = word if p is None else str(p)
        if how == "open":
            ask = wordings(r, lambda r: spin(r, rule(r, n)))
        else:
            ask = again(r, f"<<What about|And|And for|Now do> {n}?|Next number: {n}.|Now {n}.|Try {n}.>")
        prog = f'answer if is_prime({n}) then "{word}" else text(first([f for f in factors({n}) where f > 1]))'
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.random() < 0.5, "second")]
        return Problem(ask=ask, program=prog, expect=q(reply), say=[reply], obey=[("is", reply)], keep=[word],
                       follow=nxt)

    first = rng.random() < 0.5
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, not first, "flip"))
    return p


# ------------------------------------------------------------------------------------------------- sharing out

_SHARE = [("sweet", "child", "children"), ("card", "player", "players"), ("sticker", "friend", "friends"),
          ("biscuit", "guest", "guests"), ("marble", "kid", "kids"), ("pencil", "student", "students"),
          ("apple", "horse", "horses"), ("seed", "pot", "pots"), ("coin", "pirate", "pirates")]


@family("branching", 2)
def divides_or_remainder(rng):
    """If a number shares out evenly, how many each gets; if not, how many are left over: two sentence replies."""
    thing, one, many = pick(rng, _SHARE)

    def draw(r, even, k=None, n=None):
        k = k or r.randint(3, 9)
        if n is not None:
            return n, k
        e = r.randint(3, 15)
        return k * e + (0 if even else r.randint(1, k - 1)), k

    def rule(r):
        return pick(r, [
            "If they share out evenly, tell me how many each gets; if not, tell me how many are left over.",
            "Tell me how many each one gets if it comes out even, and how many are left over if it doesn't.",
            "Should there be some left over, just tell me how many; otherwise tell me how many each gets.",
            "When the split is exact, say how many each gets. When it isn't, say only how many are left over.",
            "In case it doesn't divide evenly, I only want to know how many are left over; else how many each gets.",
            "Unless some are left over, tell me how many each gets. If some are, tell me how many are left.",
        ])

    def says(e, l):
        if l == 0:
            return [f"Each {one} gets {plural(e, thing)}.", f"They get {plural(e, thing)} each.",
                    f"Each gets {plural(e, thing)}."]
        be = "is" if l == 1 else "are"
        return [f"{plural(l, thing).capitalize()} {be} left over.", f"There {be} {plural(l, thing)} left over.",
                f"{vnum(l)} {be} left over."]

    def make(r, n, k, how="open"):
        e, l = divmod(n, k)
        if how == "open":
            def build(r):
                facts = spin(r, pick(r, [f"I have {plural(n, thing)} to share between {k} {many}.",
                                         f"{plural(n, thing).capitalize()} go to {k} {many}, the same number each.",
                                         f"We're splitting {plural(n, thing)} equally among {k} {many}.",
                                         f"There are {k} {many} and {plural(n, thing)}<, shared out equally|>."]))
                return put(r, facts, rule(r), "<One sentence.|In one sentence, please.|>")
            ask = wordings(r, build)
        elif how == "people":
            ask = again(r, f"<And|What about|And if there were> {k} {many}<| instead>?")
        else:
            ask = again(r, f"<And|What about|And if there were|And with> {plural(n, thing)}<| instead>?")
        obey = ([("has", "each"), ("no_word", "left", "over"), ("sentences", 1, 1)] if l == 0 else
                [("has", "left over"), ("no_word", "each", "gets"), ("sentences", 1, 1)])
        nxt = []
        if how == "open":
            nxt = [lambda r2: make(r2, *flip_people(r2, n, k, l == 0), "people"),
                   lambda r2: make(r2, *draw(r2, l != 0, k), "things")]
        return Problem(ask=ask, program=f"answer (even: {n} mod {k} = 0, each: {n} div {k}, left: {n} mod {k})",
                       expect=f"(even: {'true' if l == 0 else 'false'}, each: {e}, left: {l})", say=says(e, l),
                       obey=obey, follow=nxt)

    def flip_people(r, n, k, was_even):
        ks = [x for x in range(2, 13) if x != k and (n % x == 0) != was_even]
        return n, r.choice(ks or [x for x in range(2, 13) if x != k])  # the things stay: the question names only the people

    return make(rng, *draw(rng, rng.random() < 0.5))


# ------------------------------------------------------------------------------------------------- money left

_BILLS = ["rent", "groceries", "the phone bill", "the gym", "electricity", "a train pass", "dinner out", "insurance",
          "a new coat", "car repairs", "school fees", "the internet bill", "a birthday present", "petrol"]


def _cents(r, lo, hi) -> F:
    """An amount between lo and hi dollars, whole about half the time."""
    c = r.randint(lo * 100, hi * 100)
    return F(c // 100) if r.random() < 0.5 else F(c, 100)


@family("branching", 2)
def balance_or_overdrawn(rng):
    """After some payments: "Balance:" and the amount when in credit, "Overdrawn by" and the amount when not."""
    pos, neg = pick(rng, [("Balance:", "Overdrawn by"), ("In credit:", "Overdrawn by"), ("Left:", "Short by"),
                          ("Remaining:", "Over by")])
    B = rng.choice(range(200, 1501, 50))
    bills = rng.sample(_BILLS, rng.randint(3, 4))

    def draw(r, credit):
        while True:
            xs = [_cents(r, B // 10, B // 2) for _ in bills]
            left = B - sum(xs)
            if left != 0 and (left > 0) == credit and abs(left) >= 3:
                return xs

    def reply(left):
        return f"{pos if left > 0 else neg} {money(abs(left))}"

    def rule(r):
        P, N = q(pos), q(neg)
        return pick(r, [
            f"If I'm still in credit, reply {P} followed by the amount; if not, reply {N} followed by the amount.",
            f"<Reply|Answer> {P} and what's left if the balance stays above zero, or {N} and how much if it goes below.",
            f"Should I end up below zero, reply {N} and the amount I'm under. Otherwise reply {P} and the amount left.",
            f"Your reply must be {P} and the balance when the balance is positive, or {N} and the shortfall when it "
            f"is negative. Dollar amounts, nothing else.",
            f"Unless I'm overdrawn, just say {P} and the amount. If I am, say {N} and the amount.",
            f"Give me {P} plus the amount when there's money left, and {N} plus the amount when there isn't.",
        ])

    def make(r, xs, start, how="open", extra=None):
        left = start - sum(xs) - (extra[1] if extra else 0)
        pays = and_list([f"{money(x)} for {b}" for x, b in zip(xs, bills)])
        if how == "open":
            def build(r):
                facts = spin(r, pick(r, [f"I have {money(start)} in my account and I'm paying {pays}.",
                                         f"My account holds {money(start)}. Going out: {pays}.",
                                         f"Starting with {money(start)}, I pay {pays}.",
                                         f"There's {money(start)} in the bank<| right now>, and I owe {pays}."]))
                return put(r, facts, rule(r), BARE)
            ask = wordings(r, build)
        elif how == "extra":
            ask = again(r, f"<And if|What if> I also <pay|spend> {money(extra[1])} on {extra[0]}?")
        elif how == "deposit":
            ask = again(r, f"<And if|What if|Suppose> I <pay in|put in|deposit> {money(-extra[1])} first?")
        else:
            ask = again(r, f"<And if|What if|Suppose> I <had started|started> with {money(start)}<| instead>?")
        terms = " - ".join([str(start)] + [amt(x) for x in xs] + ([amt(extra[1])] if extra and extra[1] > 0 else []))
        if extra and extra[1] < 0:
            terms += f" + {amt(-extra[1])}"
        prog = f"let left = {terms}\nanswer (in_credit: left > 0, amount: abs(left))"
        nxt = []
        if how == "open":
            nxt = [lambda r2: make(r2, xs, restart(r2, left), "start")]
            if left > 0:
                nxt.append(lambda r2: make(r2, xs, start, "extra", (pick(r2, [b for b in _BILLS if b not in bills]),
                                                                    F(int(left) + r2.randint(5, 60)))))
            else:
                nxt.append(lambda r2: make(r2, xs, start, "deposit", ("", -F(int(-left) + r2.randint(5, 60)))))
        word = reply(left)
        return Problem(ask=ask, program=prog, expect=f"(in_credit: {'true' if left > 0 else 'false'}, amount: {vnum(abs(left))})",
                       say=[word], obey=[("is", word)], keep=[pos, neg], follow=nxt)

    def restart(r, left):
        spent = B - left
        return int(spent) + r.choice(range(10, 200, 10)) if left < 0 else max(50, int(spent) // 50 * 50 - r.choice([0, 50]))

    return make(rng, draw(rng, rng.random() < 0.5), B)


# ------------------------------------------------------------------------------------------------- marks


@family("branching", 2)
def pass_or_fail(rng):
    """The average of some marks: "PASS" or "FAIL" alone by a pass mark, or a letter grade by bands."""
    grades = rng.random() < 0.4
    subject = pick(rng, ["maths", "history", "French", "biology", "chemistry", "music theory", "geography", "physics"])
    who = pick(rng, ["My", "Our", "The class's", f"{pick(rng, NAMES)}'s"])
    low_who = who if who.endswith("'s") and who != "The class's" else who[0].lower() + who[1:]
    if grades:
        cuts, labels = (80, 65, 50), ("A", "B", "C", "F")
        n_cases = 4
    else:
        cuts = (rng.choice([40, 50, 60, 70]),)
        labels = pick(rng, [("PASS", "FAIL"), ("pass", "fail"), ("Passed", "Failed"), ("through", "not through")])
        n_cases = 2

    def case(avg):
        return next((k for k, c in enumerate(cuts) if avg >= c), len(cuts))

    def draw(r, k):
        while True:
            xs = [r.randint(25, 100) for _ in range(r.randint(3, 5))]
            if case(F(sum(xs), len(xs))) == k:
                return xs

    def rule(r):
        L = [q(x) for x in labels]
        if grades:
            return pick(r, [
                f"Grade it by the average: {L[0]} for 80 or more, {L[1]} for 65 or more, {L[2]} for 50 or more, and "
                f"{L[3]} below that. Reply with the letter only.",
                f"If the average is at least 80 reply {L[0]}; else if it is at least 65 reply {L[1]}; else if it is at "
                f"least 50 reply {L[2]}; otherwise reply {L[3]}. The letter and nothing else.",
                f"Your reply must be exactly one letter: {L[0]} (average 80+), {L[1]} (65 to under 80), {L[2]} (50 to "
                f"under 65) or {L[3]} (under 50).",
                f"<Reply|Answer> with the grade alone: an average of 80 or above is {L[0]}, 65 or above is {L[1]}, 50 or "
                f"above is {L[2]}, anything lower is {L[3]}.",
            ])
        P, Fl = L
        c = cuts[0]
        return pick(r, [
            f"If the average is {c} or more, reply {P}; otherwise reply {Fl}.",
            f"<Reply|Answer> {P} if the average reaches {c} and {Fl} if it doesn't<, nothing else|>.",
            f"The pass mark is {c} on the average. Reply {P} or {Fl}, and only that.",
            f"Unless the average is below {c}, say {P}; if it is, say {Fl}.",
            f"Should the average fall under {c}, reply {Fl}. Otherwise reply {P}.",
            f"Your reply must be exactly {P} or {Fl}: {P} when the average is at least {c}, {Fl} when it is less.",
        ])

    def make(r, k, how="open"):
        xs = draw(r, k)
        word = labels[k]
        lst = and_list(xs)
        if how == "open":
            def build(r):
                facts = spin(r, pick(r, [f"{who} {subject} marks are {lst}.",
                                         f"{who} marks in {subject} this term: {lst}.",
                                         f"In {subject}, {low_who} test marks came "
                                         f"to {lst}.",
                                         f"Here are {low_who} {subject} results: "
                                         f"{lst}."]))
                return put(r, facts, rule(r), "" if grades else BARE)
            ask = wordings(r, build)
        else:
            ask = again(r, f"<And|What about|And if the marks were|And for> {lst}?")
        conds = " else ".join(f'if avg >= {c} then "{labels[i]}"' for i, c in enumerate(cuts))
        prog = f"let marks = [{', '.join(map(str, xs))}]\nlet avg = mean(marks)\nanswer {conds} else \"{labels[-1]}\""
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.randrange(n_cases), "second")]
        return Problem(ask=ask, program=prog, expect=q(word), say=[word], obey=[("is", word)], keep=list(labels),
                       follow=nxt)

    first = rng.randrange(n_cases)
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, other(r2, range(n_cases), first), "flip"))
    return p


# ------------------------------------------------------------------------------------------------- who has more

_TALLIES = [("scored", "points", "in the three rounds", "<points|scores>"), ("read", "pages", "on three evenings", "pages"),
            ("ran", "km", "over three days", "distances"), ("saved", "dollars", "in three weeks", "savings"),
            ("picked", "apples", "in three trips", "apples"), ("sold", "tickets", "on three days", "sales")]


@family("branching", 2)
def more_or_tie(rng):
    """Two people's totals: the name of whoever has more, or the tie word when they are level."""
    a, b = people(rng, 2)
    verb, unit, when, noun = pick(rng, _TALLIES)
    tie = pick(rng, ["tie", "TIE", "level", "draw", "same", "even"])

    def draw(r, k):
        while True:
            xs = [r.randint(3, 30) for _ in range(3)]
            ys = [r.randint(3, 30) for _ in range(3)]
            if k == 2:
                ys[2] = sum(xs) - ys[0] - ys[1]
            if min(ys) > 0 and _outcome(sum(xs), sum(ys)) == k:
                return xs, ys

    def rule(r):
        T = q(tie)
        return pick(r, [
            f"Reply with only the name of whoever has more, or {T} if they have the same.",
            f"<Who|Which of them> has the bigger total? Just the name, please; if it's level, reply {T}.",
            f"If one of them is ahead, reply with that person's name and nothing else; if not, reply {T}.",
            f"Your reply must be exactly one of these: {a}, {b} or {T} (when the totals match).",
            f"Tell me who comes out on top, by name only. Should the totals be equal, say {T} instead.",
            f"Unless the totals are equal, give me the name of the one with more; if they are, give me {T}.",
            f"In case of a tie say {T}; otherwise say the winner's name and stop there.",
        ])

    def make(r, k, how="open"):
        xs, ys = draw(r, k)
        word = [a, b, tie][k]
        la, lb = and_list(xs), and_list(ys)
        if how == "open":
            def build(r):
                facts = spin(r, pick(r, [f"{a} {verb} {la} {unit} {when}; {b} {verb} {lb}.",
                                         f"{when.capitalize()}, {a} {verb} {la} {unit} and {b} {verb} {lb}.",
                                         f"{a}'s {noun}: {la}. {b}'s {noun}: {lb}.",
                                         f"Here are the {noun} {when}. {a}: {la}. {b}: {lb}."]))
                return put(r, facts, rule(r), "")
            ask = wordings(r, build)
        else:
            ask = again(r, f"<And|What about|And if it were|Now> {a} {la} and {b} {lb}?")
        va, vb = ident(a), ident(b)
        prog = (f"let {va} = {' + '.join(map(str, xs))}\nlet {vb} = {' + '.join(map(str, ys))}\n"
                f'answer if {va} > {vb} then "{a}" else if {vb} > {va} then "{b}" else "{tie}"')
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.randrange(3), "second")]
        return Problem(ask=ask, program=prog, expect=q(word), say=[word], obey=[("is", word)], keep=[tie], follow=nxt)

    first = rng.randrange(3)
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, other(r2, range(3), first), "flip"))
    return p


def _outcome(x, y) -> int:
    return 0 if x > y else 1 if y > x else 2


# ------------------------------------------------------------------------------------------------- calendar

_EVENTS = ["My flight is on", "The wedding is on", "Our match is on", "The exam falls on", "My interview is on",
           "The concert is on", "Her birthday party is on", "The delivery comes on", "The meeting is set for"]


@family("branching", 2)
def weekend_or_day(rng):
    """A date: "weekend" when it falls on Saturday or Sunday, otherwise the name of the day."""
    import datetime as dt
    wk = pick(rng, ["weekend", "WEEKEND", "day off", "Weekend"])

    def draw(r, weekend, avoid=None):
        while True:
            d = dt.date(r.choice([2026, 2027, 2028]), r.randint(1, 12), r.randint(1, 28))
            if (d.weekday() >= 5) == weekend and d != avoid:
                return d

    def rule(r, x):
        W = q(wk)
        return pick(r, [
            f"If {x} falls on a weekend, reply {W}; otherwise reply with the name of the day.",
            f"<Reply|Answer> {W} if {x} is a Saturday or a Sunday, and the day of the week if it isn't.",
            f"Should {x} be on a weekend, just say {W}. Otherwise just name the day.",
            f"Which day of the week is {x}? Give me only the day's name, unless it's a weekend day; then reply {W}.",
            f"Your reply must be either {W} (Saturday or Sunday) or the name of the weekday. Nothing else.",
            f"When {x} is a weekday, tell me which one, in one word; when it's a weekend, say {W}.",
        ])

    def make(r, d, how="open", what=None):
        name = MONTHS_WEEK[d.weekday()]
        word = wk if d.weekday() >= 5 else name
        ds = f"{d.day} {_MONTHS[d.month - 1]} {d.year}"
        if how == "open":
            def build(r):
                if r.random() < 0.5:
                    return spin(r, f"{what} {ds}. {rule(r, 'that')}")
                return spin(r, rule(r, ds))
            ask = wordings(r, build)
        else:
            ask = again(r, f"<And|What about|And if it moves to|And for> {ds}?")
        prog = (f"let d = weekday(date({d.year}, {d.month}, {d.day}))\n"
                f'answer if d = saturday or d = sunday then "{wk}" else text(d)')
        expect = q(wk if d.weekday() >= 5 else name.lower())
        nxt = [] if how == "second" else [lambda r2: make(r2, draw(r2, r2.random() < 0.5, d), "second")]
        return Problem(ask=ask, program=prog, expect=expect, say=[word], obey=[("is", word)], keep=[wk], follow=nxt)

    first = rng.random() < 0.5
    d0 = draw(rng, first)
    p = make(rng, d0, what=pick(rng, _EVENTS))
    p.follow.append(lambda r2: make(r2, draw(r2, not first), "flip"))
    return p


_MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
           "November", "December"]
MONTHS_WEEK = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]


# ------------------------------------------------------------------------------------------------- on time

_TRIPS = [("the meeting starts", [("the walk to the station", 5, 20), ("the train", 15, 50), ("the walk from the station", 5, 15)]),
          ("the film starts", [("the bus", 10, 45), ("the walk to the cinema", 3, 15)]),
          ("check-in closes", [("the drive to the airport", 25, 70), ("parking", 5, 15), ("the shuttle to the terminal", 5, 15)]),
          ("the class begins", [("the cycle to school", 10, 35), ("the walk across campus", 3, 10)]),
          ("my shift starts", [("the tram", 10, 40), ("the walk to the shop", 3, 12)]),
          ("the ferry leaves", [("the drive to the port", 20, 60), ("buying a ticket", 5, 15)])]


@family("branching", 2)
def spare_or_late(rng):
    """A start time, travel legs and a deadline: minutes to spare if on time, minutes late if not."""
    deadline_what, legs = pick(rng, _TRIPS)
    dh, dm = rng.randint(7, 19), rng.choice([0, 15, 30, 45])
    dl = dh * 60 + dm

    def legs_for(r):
        return [r.randint(lo, hi) for _, lo, hi in legs]

    def start_for(r, mins, spare):
        gap = r.randint(2, 25) * (1 if spare else -1)
        return dl - sum(mins) - gap

    def says(on_time, g):
        m = plural(g, "minute")
        if on_time:
            return [f"You'll have {m} to spare.", f"{m.capitalize()} to spare.", f"You have {m} to spare."]
        return [f"You'll be {m} late.", f"{m.capitalize()} late.", f"You'll arrive {m} late."]

    def rule(r):
        return pick(r, [
            "If I make it, tell me how many minutes I have to spare; if I don't, tell me how many minutes late I'll be.",
            "Tell me the minutes to spare if I'm on time, or the minutes late if I'm not.",
            "Should I be late, just say by how many minutes; otherwise say how many minutes I have to spare.",
            "Unless I'm late, tell me how many minutes I have to spare. If I am late, tell me by how many minutes.",
            "In case I miss it, give me the minutes late; else the minutes to spare.",
            "When I'm on time, I want the minutes to spare, and when I'm not, the minutes late.",
        ])

    def make(r, start, mins, how="open"):
        arrive = start + sum(mins)
        gap = dl - arrive
        st = f"{start // 60}:{start % 60:02d}"
        trip = and_list([f"{plural(m, 'minute')} for {leg}" for m, (leg, _, _) in zip(mins, legs)])
        if how == "open":
            def build(r):
                facts = spin(r, pick(r, [f"I leave at {st}. It takes {trip}, and {deadline_what} at {dh}:{dm:02d}.",
                                         f"{deadline_what.capitalize()} at {dh}:{dm:02d}. I'm setting off at {st}, and "
                                         f"it takes {trip}.",
                                         f"Setting off at {st}: {trip}. {deadline_what.capitalize()} at {dh}:{dm:02d}."]))
                return put(r, facts, rule(r), "<One sentence.|In one sentence, please.|Keep it to one sentence.|>")
            ask = wordings(r, build)
        else:
            ask = again(r, f"<<And if I leave at|What if I set off at|And if I go at|Suppose I leave at> {st}<| instead>?|"
                           f"I might leave at {st}. Same question.|Same trip, but I leave at {st}.|What about leaving at {st}?>")
        terms = " + ".join(f"{m} min" for m in mins)
        prog = (f"let arrive = time({start // 60}, {start % 60}) + {terms}\nlet gap = time({dh}, {dm}) - arrive\n"
                f"answer (on_time: gap >= 0 min, minutes: abs(gap))")
        obey = ([("has", "spare"), ("no_word", "late"), ("sentences", 1, 1)] if gap > 0 else
                [("has", "late"), ("no_word", "spare"), ("sentences", 1, 1)])
        nxt = [] if how != "open" else [lambda r2: make(r2, start_for(r2, mins, gap < 0), mins, "start"),
                                        lambda r2: make(r2, start_for(r2, mins, r2.random() < 0.5), mins, "start")]
        return Problem(ask=ask, program=prog, expect=f"(on_time: {'true' if gap > 0 else 'false'}, minutes: {abs(gap)} min)",
                       say=says(gap > 0, abs(gap)), obey=obey, follow=nxt)

    mins = legs_for(rng)
    return make(rng, start_for(rng, mins, rng.random() < 0.5), mins)


# ------------------------------------------------------------------------------------------------- enough or not

# what, the unit word, how the need is told and worked out
_SUPPLY = ["paint", "fuel", "flour", "rope", "tiles"]


def _supply(r, s):
    """(facts, need as a program expression, need, have, unit)."""
    if s == "paint":
        area, cover = r.randint(18, 90), r.choice([8, 10, 12])
        have = r.choice([F(5, 2), 3, 4, 5, 6, 7, F(15, 2), 8])
        return (f"I need to paint {area} square metres, and a litre covers {cover} square metres. I have {vnum(have)} "
                f"litres of paint.", f"{area} / {cover}", F(area, cover), have, "litres")
    if s == "fuel":
        dist, use = r.choice(range(150, 701, 10)), r.choice([5, F(11, 2), 6, F(13, 2), 7, 8])
        have = r.randint(10, 55)
        return (f"The trip is {dist} km, the car uses {vnum(use)} litres per 100 km, and there are {have} litres in the "
                f"tank.", f"{dist} * {vnum(use)} / 100", F(dist) * use / 100, have, "litres")
    if s == "flour":
        batches, per = r.randint(2, 6), r.choice([250, 300, 350, 400, 450])
        have = r.choice(range(500, 2501, 100))
        return (f"I'm baking {batches} batches of bread at {per} g of flour each, and I have {have} g of flour.",
                f"{batches} * {per}", batches * per, have, "g")
    if s == "rope":
        pieces, each = r.randint(3, 9), r.choice([F(3, 2), 2, F(5, 2), 3, 4])
        have = r.randint(5, 30)
        return (f"I need {pieces} pieces of rope, each {vnum(each)} m long, and I have {have} m of rope.",
                f"{pieces} * {vnum(each)}", pieces * each, have, "m")
    rows, per = r.randint(4, 12), r.randint(6, 15)
    have = r.randint(30, 150)
    return (f"The floor takes {rows} rows of {per} tiles, and I have {have} tiles.", f"{rows} * {per}", rows * per, have,
            "tiles")


@family("branching", 2)
def enough_or_short(rng):
    """Paint, fuel, flour: "enough" and how much is left, or "short" and how much is missing."""
    yes, no = pick(rng, [("enough", "short"), ("ENOUGH", "SHORT"), ("Enough", "Short")])
    s = pick(rng, _SUPPLY)

    def draw(r, ok):
        while True:
            facts, expr, need, have, unit = _supply(r, s)
            if have != need and (have > need) == ok and (abs(have - need) * 100).denominator == 1:
                return facts, expr, need, have, unit

    def rule(r):
        Y, N = q(yes), q(no)
        return pick(r, [
            f"If it is enough, say {Y} and how much is left; if not, say {N} and how much is missing.",
            f"<Reply|Answer> {Y} with the amount left over when there's enough, and {N} with the amount missing when "
            f"there isn't.",
            f"Should I run short, start with {N} and say how much more I need. Otherwise start with {Y} and say how much "
            f"will be left.",
            f"Unless I'm short, reply {Y} and the amount left. If I am, reply {N} and the amount missing.",
            f"Your reply must start with {Y} or {N}: {Y} plus what's left if I have enough, {N} plus what's missing if "
            f"I don't.",
            f"In case it isn't enough, I want {N} and the shortfall; else {Y} and the leftover.",
        ])

    def says(ok, gap, unit):
        g = f"{vnum(dec(gap, 2))} {unit}"
        if ok:
            return [f"{yes}, {g} left", f"{yes}: {g} left over", f"{yes}, with {g} left"]
        return [f"{no}, {g} missing", f"{no}: {g} missing", f"{no} by {g}"]

    def make(r, ok, how="open"):
        facts, expr, need, have, unit = draw(r, ok)
        gap = abs(have - need)
        if how == "open":
            ask = wordings(r, lambda r: put(r, facts, rule(r), "<One line.|Keep it short.|>"))
        else:
            ask = again(r, f"<And now this one:|What about this:|Same again:|And this:|Same rule, new numbers:|Next:> {facts}", leads=False)
        prog = f"let need = {expr}\nlet have = {vnum(have)}\nanswer (enough: have >= need, gap: abs(have - need))"
        obey = ([("starts", yes), ("no_word", no, "missing"), ("has", "left"), ("sentences", 1, 1)] if ok else
                [("starts", no), ("no_word", yes, "left"), ("sentences", 1, 1)])
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.random() < 0.5, "second")]
        return Problem(ask=ask, program=prog, expect=f"(enough: {'true' if ok else 'false'}, gap: {vnum(gap)})",
                       say=says(ok, gap, unit), obey=obey, keep=[yes, no], follow=nxt)

    first = rng.random() < 0.5
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, not first, "flip"))
    return p


# ------------------------------------------------------------------------------------------------- number forms


@family("branching", 2)
def round_if_needed(rng):
    """A whole number as it is, anything else rounded to 2 decimal places; just the number."""
    def draw(r, whole):
        while True:
            kind = r.randrange(3)
            if kind == 0:
                k, total = r.randint(3, 9), r.randint(30, 400)
                facts, expr = (f"<We're splitting a bill of {total} dollars equally between {k} people. How much is each share?|"
                                f"{k} of us share {an(total)} {total} dollar bill equally. What does each pay?|How much is each "
                                f"share if {k} people split {total} dollars evenly?>", f"{total} / {k}")
                x = F(total, k)
            elif kind == 1:
                xs = [r.randint(10, 99) for _ in range(r.randint(3, 6))]
                facts, expr = f"What's the average of {and_list(xs)}?", f"sum([{', '.join(map(str, xs))}]) / {len(xs)}"
                facts = (f"<I have {len(xs)} numbers: {and_list(xs)}. What's their average?|What's the mean of these "
                         f"{len(xs)} numbers: {and_list(xs)}?|Average these {len(xs)} numbers for me: {and_list(xs)}.>")
                x = F(sum(xs), len(xs))
            else:
                d, t = r.randint(20, 400), r.choice([3, 6, 7, 9, 4, 8])
                facts, expr = (f"<{_cap(an(d))} {d} km trip took {t} hours. What was the average speed in km/h?|"
                               f"What's the average speed in km/h for {d} km in {t} hours?|I drove {d} km in {t} "
                               f"hours. How fast was that on average, in km/h?>", f"{d} / {t}")
                x = F(d, t)
            if whole and x.denominator == 1:
                return facts, expr, x
            if not whole and x.denominator != 1 and (dec(x, 2) * 10).denominator != 1:
                return facts, expr, x

    def rule(r):
        return pick(r, [
            "If the result is a whole number, give it as it is; if not, round it to 2 decimal places. Just the number.",
            "Give me just the number: as it is if it's whole, otherwise rounded to 2 decimal places.",
            "Round to 2 decimal places only when it isn't a whole number. Reply with the number alone.",
            "Should it come out whole, write it without decimals; otherwise round it to 2 decimal places. Nothing but "
            "the number.",
            "Unless it's a whole number, round it to 2 decimal places. Answer with the number and nothing else.",
            "Your reply must be a bare number: whole if the answer is whole, and to 2 decimal places if not.",
            "When it divides out exactly, I want the whole number; when it doesn't, 2 decimal places. No units, no words.",
        ])

    def make(r, whole, how="open"):
        facts, expr, x = draw(r, whole)
        val = vnum(x if x.denominator == 1 else dec(x, 2))
        if how == "open":
            ask = wordings(r, lambda r: put(r, facts, rule(r), "<Thanks.|Please.|I need it for a form.|||>"))
        else:
            ask = again(r, f"<And this one:|Next:|Same rule:|Now this:|Same again:|Another:> {facts}", leads=False)
        prog = f"let x = {expr}\nanswer if x = round(x, 0) then x else round(x, 2)"
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.random() < 0.5, "second")]
        return Problem(ask=ask, program=prog, expect=val, say=[val], obey=[("number",), ("is", val)], follow=nxt)

    first = rng.random() < 0.5
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, not first, "flip"))
    return p


@family("branching", 2)
def metres_or_km(rng):
    """A distance in kilometres when it is 1,000 metres or more, otherwise in metres."""
    s = rng.randrange(3)
    lap, pool = rng.choice([200, 250, 400]), rng.choice([25, 50])

    def draw(r, far):
        while True:
            if s == 0:
                n = r.randint(2, 9)
                facts, expr, d = (f"<I ran {plural(n, 'lap')} of a {lap} m track.|My run today was {plural(n, 'lap')} of a {lap} m "
                                  f"track.|{plural(n, 'lap')} of a {lap} m track: that's what I ran.|On a {lap} m track, I "
                                  f"did {plural(n, 'lap')}.>", f"{n} * {lap} m", n * lap)
                again_ = f"<And|What about|And if I ran> {plural(n, 'lap')}?"
            elif s == 1:
                n = r.randint(8, 70)
                facts, expr, d = (f"<I swam {n} lengths of a {pool} m pool.|In a {pool} m pool, I did {n} lengths.|My swim: {n} "
                                  f"lengths of a {pool} m pool.|Today I managed {n} lengths in a {pool} m pool.>",
                                  f"{n} * {pool} m", n * pool)
                again_ = f"<And|What about|And if I swam> {n} lengths?"
            else:
                legs = [r.randrange(80, 600, 10) for _ in range(3)]
                facts = (f"<From home to the bakery is {legs[0]} m, then {legs[1]} m to the park, then {legs[2]} m back "
                         f"home.|My walk: {legs[0]} m to the bakery, {legs[1]} m on to the park and {legs[2]} m home.|I "
                         f"walk {legs[0]} m to the bakery, {legs[1]} m to the park and {legs[2]} m back.>")
                expr, d = " + ".join(f"{x} m" for x in legs), sum(legs)
                again_ = f"<And if the legs were|What about> {and_list([f'{x} m' for x in legs])}?"
            if (d >= 1000) == far:
                return facts, expr, d, again_

    def rule(r):
        K, M = q("km"), q("m")
        return pick(r, [
            f"If it comes to 1,000 metres or more, give it in kilometres; otherwise in metres. Write the number, a space "
            f"and {K} or {M}, nothing else.",
            f"How far is that in total? Use kilometres ({K}) from 1,000 metres up and metres ({M}) below that. Just the "
            f"distance and the unit.",
            f"Reply with the total distance only: in {K} if it's at least 1,000 m, in {M} if it's less.",
            f"Unless it's under 1,000 metres, give the total in {K}. If it is under, give it in {M}. No other words.",
            f"Your reply must be the number followed by {K} when the total reaches 1,000 m, or by {M} when it doesn't.",
            f"Total distance, please: below 1,000 m keep it in {M}, otherwise switch to {K}. Only the distance.",
        ])

    def make(r, far, how="open"):
        facts, expr, d, again_ = draw(r, far)
        reply = f"{vnum(F(d, 1000))} km" if d >= 1000 else f"{d} m"
        if how == "open":
            ask = wordings(r, lambda r: put(r, facts, rule(r), "<Thanks.|Please.|||>"))
        else:
            ask = again(r, again_)
        prog = f"let d = {expr}\nanswer if d >= 1000 m then d in km else d in m"
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.random() < 0.5, "second")]
        return Problem(ask=ask, program=prog, expect=reply, say=[reply], obey=[("is", reply), ("words", 2, 2)],
                       keep=["km", "m"], follow=nxt)

    first = rng.random() < 0.5
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, not first, "flip"))
    return p


# ------------------------------------------------------------------------------------------------- the form follows the answer


def _yes_no_case(r, yes):
    """A yes/no question settled by a product or a sum: (facts and question, program, value, yes sentence, no sentence)."""
    s = r.randrange(4)
    if s == 0:
        a, b = r.randint(2, 9), r.choice([6, 10, 12, 15, 18, 24, 30])
        v = a * b
        t = r.randint(max(1, v - 15), v) if yes else r.randint(v + 1, v + 15)
        return (f"I have {a} boxes of {b} eggs. Is that at least {t} eggs?", f"{a} * {b} >= {t}", f"{a} * {b}", v,
                f"Yes, there are {v} eggs.", f"No, there are only {v} eggs.")
    if s == 1:
        a, b = r.randint(3, 15), r.randint(5, 20)
        v = a * b
        t = r.randint(max(1, v - 20), v) if yes else r.randint(v + 1, v + 20)
        return (f"The hall has {a} rows of {b} chairs. Are there enough seats for {t} guests?", f"{a} * {b} >= {t}",
                f"{a} * {b}", v, f"Yes, there are {v} seats.", f"No, there are only {v} seats.")
    if s == 2:
        xs = [r.randint(10, 60) for _ in range(3)]
        v = sum(xs)
        t = r.randint(v, v + 20) if yes else r.randint(max(1, v - 20), v - 1)
        return (f"Three jobs take {and_list(xs)} minutes. Can I finish them all in {t} minutes?",
                f"{' + '.join(map(str, xs))} <= {t}", " + ".join(map(str, xs)), v,
                f"Yes, they take {v} minutes.", f"No, they take {v} minutes.")
    a, b = r.randint(2, 8), r.randint(12, 45)
    v = a * b
    t = r.randint(v, v + 40) if yes else r.randint(max(1, v - 40), v - 1)
    return (f"I want {a} tickets at ${b} each, and I have ${t}. Can I pay for them?", f"{a} * {b} <= {t}",
            f"{a} * {b}", v, f"Yes, they cost ${v}.", f"No, they cost ${v}.")


@family("branching", 2)
def case_by_answer(rng):
    """A yes/no question: the reply in capital letters if yes, in small letters if no; one short sentence."""
    def rule(r):
        return pick(r, [
            "If the answer is yes, reply in capital letters; if it is no, reply in small letters. One short sentence.",
            "<Reply|Answer> in one short sentence, all in capitals if the answer is yes and all in lower case if it's no.",
            "Should the answer be yes, write your one-sentence reply in CAPITALS; otherwise write it all in lower case.",
            "Answer in a single short sentence. Unless the answer is no, use only capital letters; if it is no, use no "
            "capital letters at all.",
            "One short sentence, please: uppercase for a yes, lowercase for a no.",
            "When it's a yes, shout it in capital letters; when it's a no, whisper it in small letters. Keep it to one "
            "sentence.",
        ])

    def make(r, yes, how="open"):
        facts, cond, expr, v, ys, ns = _yes_no_case(r, yes)
        if how == "open":
            ask = wordings(r, lambda r: put(r, facts, rule(r), "<Say the total too.|Mention the total.|Include the number.|>"))
        else:
            ask = again(r, f"<And this one:|Same rule:|Now this:|Same again:|Next:|Another:> {facts}", leads=False)
        prog = f"answer (yes: {cond}, total: {expr})"
        say = [ys.upper()] if yes else [ns.lower(), ns.lower().replace(", ", " - ", 1)]
        obey = [("upper",) if yes else ("lower",), ("sentences", 1, 1), ("words", None, 8)]
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.random() < 0.5, "second")]
        return Problem(ask=ask, program=prog, expect=f"(yes: {'true' if yes else 'false'}, total: {v})", say=say,
                       obey=obey, follow=nxt)

    first = rng.random() < 0.5
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, not first, "flip"))
    return p


_ORDERS = [("chair", 15, 60), ("desk", 40, 140), ("lamp", 12, 45), ("printer cartridge", 18, 40), ("monitor", 90, 220),
           ("keyboard", 20, 60), ("office plant", 8, 30), ("filing cabinet", 50, 150), ("whiteboard", 25, 80)]
_FLAGS = [("Needs approval.", "approval"), ("Manager sign-off needed.", "sign-off"), ("Over the limit!", "limit"),
          ("Check with finance.", "finance"), ("needs approval", "approval")]


@family("branching", 2)
def add_a_flag(rng):
    """The total, and only when it is over a limit, a fixed ending."""
    flag, key = pick(rng, _FLAGS)
    items = rng.sample(_ORDERS, 2)
    lo, hi = sum(a for _, a, _ in items), 4 * sum(b for _, _, b in items)
    limit = rng.choice([x for x in range(100, 501, 50) if lo + 20 < x < hi - 20] or [(lo + hi) // 2])

    def draw(r, over):
        while True:
            ks = [r.randint(1, 4) for _ in items]
            ps = [r.randint(lo, hi) for _, lo, hi in items]
            t = sum(k * p for k, p in zip(ks, ps))
            if t != limit and (t > limit) == over:
                return ks, ps, t

    def rule(r):
        Fl, L = q(flag), f"${limit}"
        return pick(r, [
            f"Give me the total; if it is over {L}, end your reply with {Fl}.",
            f"What's the total? If it comes to more than {L}, finish with {Fl}<| as the last words|>.",
            f"Tell me the total in one sentence, and only if it's above {L}, add {Fl} at the end.",
            f"Reply with the total. Should it exceed {L}, your reply must end with {Fl}; otherwise don't add it.",
            f"Unless the total is {L} or less, close your reply with {Fl}. Either way, start with the total.",
            f"I need the total. When it's over {L}, put {Fl} at the very end; when it isn't, leave that out.",
        ])

    def says(t, over):
        base = [f"The total is {money(t)}.", f"Total: {money(t)}.", f"It comes to {money(t)}."]
        if not over:
            return base
        sep = " " if flag[0].isupper() else ""
        return [(b + sep + flag) if sep else (b[:-1] + ", " + flag) for b in base]

    def make(r, over, how="open"):
        ks, ps, t = draw(r, over)
        order = and_list([f"{plural(k, n)} at ${p}<| each>" if k > 1 else f"{an(n)} {n} at ${p}" for k, (n, _, _), p in zip(ks, items, ps)])
        order = order.replace("<| each>", " each")
        if how == "open":
            def build(r):
                facts = spin(r, pick(r, [f"I'm ordering {order}.", f"The order is {order}.",
                                         f"Our office wants {order}.", f"On the list: {order}."]))
                return put(r, facts, rule(r))
            ask = wordings(r, build)
        else:
            ask = again(r, f"<And if the order were|What about|And for> {order}?")
        terms = " + ".join(f"{k} * {p}" if k > 1 else str(p) for k, p in zip(ks, ps))
        prog = f"let total = {terms}\nanswer (total: total, flagged: total > {limit})"
        obey = [("ends", flag), ("has", key)] if over else [("no_word", key), ("sentences", 1, 1)]
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.random() < 0.5, "second")]
        return Problem(ask=ask, program=prog, expect=f"(total: {t}, flagged: {'true' if over else 'false'})",
                       say=says(t, over), obey=obey, keep=[flag], follow=nxt)

    first = rng.random() < 0.5
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, not first, "flip"))
    return p


_WARN = ["Warning:", "Alert:", "Careful:", "Heads up:", "WARNING:"]


def _signed_case(r, neg):
    """(facts, program expression, value, sentence for a value >= 0, sentence for a value < 0, follow-up wording)."""
    s = r.randrange(3)
    while True:
        if s == 0:
            a, b = r.randint(-5, 15), r.randint(2, 20)
            v = a - b
            facts = (f"It was {a} degrees at noon<,| and> the temperature <dropped|fell> by {b} degrees by midnight. "
                     f"<What is it at midnight?|How cold is it at midnight?|What's the midnight temperature?>")
            ok, bad = f"It is {v} degrees at midnight.", f"it is {v} degrees at midnight."
            if a < 0:
                facts = facts.replace(f"It was {a} degrees", f"It was minus {-a} degrees")
            expr = f"{a} - {b}"
        elif s == 1:
            a, b = r.randint(100, 900), r.randint(100, 900)
            v = a - b
            facts = (f"The stall took ${a} and spent ${b} on stock. <What did it make?|How did it do?|What's the profit?|"
                     f"Did it make money?>")
            ok, bad = f"The stall made ${v}.", f"the stall lost ${-v}."
            expr = f"{a} - {b}"
        else:
            a, b, c = r.randint(5, 40), r.randint(5, 50), r.randint(1, 20)
            v = a - b + c
            facts = (f"I had {a} points, lost {b} in the next round, then won {c}. <Where do I stand now?|How many points "
                     f"do I have now?|What's my score now?>")
            ok, bad = f"You have {plural(v, 'point')}.", f"your score is {v}."
            expr = f"{a} - {b} + {c}"
        if v != 0 and (v < 0) == neg:
            return facts, expr, v, ok, bad


@family("branching", 2)
def warning_prefix(rng):
    """Only when the result is negative, the reply starts with a fixed word."""
    w = pick(rng, _WARN)

    def rule(r):
        W = q(w)
        return pick(r, [
            f"Only if the result is negative, start your reply with {W}.",
            f"Tell me where it ends up in one sentence. If it's below zero, begin with {W}; if not, don't.",
            f"Start your answer with {W} when the result is negative, and leave it off when it isn't.",
            f"Should the result come out below zero, open with {W}. Otherwise just give it plainly.",
            f"Unless the result is zero or more, put {W} at the very start. One sentence.",
            f"In case it's negative, your reply must begin with {W}; else no {W} at all.",
        ])

    def make(r, neg, how="open"):
        facts, expr, v, ok, bad = _signed_case(r, neg)
        reply = f"{w} {bad}" if neg else ok
        if how == "open":
            ask = wordings(r, lambda r: put(r, facts, rule(r)))
        else:
            ask = again(r, f"<And this one:|Same rule:|Now this:|Same again:|Next:|Another:> {facts}", leads=False)
        obey = [("starts", w + " "), ("sentences", 1, 1)] if neg else [("without", w.rstrip(":")), ("sentences", 1, 1)]
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.random() < 0.5, "second")]
        return Problem(ask=ask, program=f"answer {expr}", expect=vnum(v), say=[reply], obey=obey, keep=[w], follow=nxt)

    first = rng.random() < 0.5
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, not first, "flip"))
    return p


# ------------------------------------------------------------------------------------------------- cases in order


@family("branching", 2)
def nested_reply(rng):
    """Even: half of it; odd and divisible by 3: a third of it; otherwise a fixed text."""
    none = pick(rng, ["no split", "NO SPLIT", "can't split", "leave it"])

    def draw(r, k):
        while True:
            n = r.randint(11, 299)
            if (0 if n % 2 == 0 else 1 if n % 3 == 0 else 2) == k:
                return n

    def rule(r, x):
        N = q(none)
        return pick(r, [
            f"If {x} is even, give me half of it; if it is odd and divisible by 3, give me a third of it; otherwise "
            f"reply {N}.",
            f"Reply with half of {x} when it's even. When it's odd but divisible by 3, reply with a third of it. In any "
            f"other case, reply {N}.",
            f"Should {x} be even, halve it. Should it be odd, divide it by 3 if that comes out exact, and if it "
            f"doesn't, just say {N}.",
            f"Check {x}: even means I want half of it; odd and a multiple of 3 means I want a third of it; anything else "
            f"means you reply {N}.",
            f"Your reply must be a single number or {N}: half of {x} if it is even, a third of it if it is odd and "
            f"divisible by 3, and {N} if neither.",
            f"Unless {x} is odd, reply with half of it. If it is odd, reply with a third of it when 3 divides it, or "
            f"{N} when it doesn't.",
        ])

    def make(r, k, how="open"):
        n = draw(r, k)
        reply = str(n // 2) if k == 0 else str(n // 3) if k == 1 else none
        if how == "open":
            def build(r):
                if r.random() < 0.5:
                    lead = pick(r, [f"My number is {n}.", f"Take {n}.", f"Here's {n}.", f"The number is {n}."])
                    return spin(r, f"{lead} {rule(r, pick(r, ['it', 'the number']))} <Nothing else.|Just that.||>")
                return spin(r, f"{rule(r, str(n))} <Nothing else.|Just that.||>")
            ask = wordings(r, build)
        else:
            ask = again(r, f"<<And|What about|And for|Now do> {n}?|Now {n}.|Try {n}.|Next: {n}.|What if the number "
                           f"were {n}?|Same rule for {n}.|Do the same with {n}.|And if it's {n}?|How about {n}?|Then {n}.|"
                           f"Same thing with {n}.>", leads=False)
        prog = (f"let n = {n}\nanswer if n mod 2 = 0 then text(n div 2) else if n mod 3 = 0 then text(n div 3) "
                f'else "{none}"')
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.randrange(3), "second")]
        return Problem(ask=ask, program=prog, expect=q(reply), say=[reply], obey=[("is", reply)], keep=[none],
                       follow=nxt)

    first = rng.randrange(3)
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, other(r2, range(3), first), "flip"))
    return p


# a setting: (names and ranges of the data, the rules as (text, Veri condition, label), the label when none fits,
# the facts sentence)
_RULEBOOKS = [
    (dict(weight=(1, 30), side=(20, 150)),
     [("the weight is over 20 kg", "weight > 20", "freight"), ("the longest side is over 100 cm", "side > 100", "oversize"),
      ("the weight is over 5 kg", "weight > 5", "heavy")], "standard",
     ["The parcel weighs {weight} kg and its longest side is {side} cm.",
      "Parcel: {weight} kg, longest side {side} cm.", "This parcel weighs {weight} kg; its longest side is {side} cm."]),
    (dict(total=(40, 900), items=(2, 90), months=(2, 60)),
     [("the order total is over $500", "total > 500", "manual review"), ("there are more than 50 items", "items > 50", "bulk"),
      ("the customer joined less than 12 months ago", "months < 12", "welcome pack")], "standard",
     ["The order comes to ${total} for {items} items, and the customer joined {months} months ago.",
      "Order: ${total}, {items} items, from a customer who signed up {months} months ago.",
      "A customer who joined {months} months ago orders {items} items for ${total}."]),
    (dict(temp=(-8, 34), wind=(5, 90)),
     [("the wind is over 60 km/h", "wind > 60", "stay in"), ("the temperature is below 0", "temp < 0", "wrap up"),
      ("the temperature is over 25", "temp > 25", "sun cream")], "go out",
     ["Tomorrow: {temp} degrees, wind {wind} km/h.", "The forecast says {temp} degrees with wind at {wind} km/h.",
      "It'll be {temp} degrees tomorrow, and the wind {wind} km/h."]),
    (dict(age=(2, 80), height=(80, 200)),
     [("the rider is under 120 cm tall", "height < 120", "too short"), ("the rider is under 12 years old", "age < 12", "with an adult"),
      ("the rider is over 65 years old", "age > 65", "senior gate")], "go ahead",
     ["The rider is {age} years old and {height} cm tall.", "Rider: age {age}, height {height} cm.",
      "This rider is {height} cm tall and {age} years old."]),
]


@family("branching", 3)
def first_rule_that_fits(rng):
    """Numbered rules pasted on their own lines, checked in order; the reply is the text of the first that fits."""
    fields, rules, rest, facts_forms = pick(rng, _RULEBOOKS)

    def fits(vals):
        env = dict(vals)
        for k, (_, cond, label) in enumerate(rules):
            if eval(cond, {}, env):
                return k, label
        return len(rules), rest

    def draw(r, k):
        while True:
            vals = {f: r.randint(lo, hi) for f, (lo, hi) in fields.items()}
            if fits(vals)[0] == k:
                return vals

    def say_vals(r, vals):
        t = pick(r, facts_forms)
        for f, v in vals.items():
            t = t.replace("{" + f + "}", f"minus {-v}" if v < 0 else str(v))
        return t

    def make(r, k, how="open"):
        vals = draw(r, k)
        word = fits(vals)[1]
        if how == "open":
            def build(r):
                head = spin(r, pick(r, ["Check these rules in order and reply with the first one that fits:",
                                        "Go through the rules top to bottom; the first that applies decides your reply:",
                                        "Use the first rule that matches<| and ignore the rest>:",
                                        "Here are my rules. Apply them in order and stop at the first match:",
                                        "Rules, checked in this order:"]))
                lines = [f"{i + 1}. If {t}, reply {q(lab)}." for i, (t, _, lab) in enumerate(rules)]
                lines.append(f"{len(rules) + 1}. Otherwise, reply {q(rest)}.")
                tail = spin(r, pick(r, ["Reply with the words of that rule only.", "Just the reply, nothing else.",
                                        "Only the quoted words, please.", ""]))
                body = "\n".join([head] + lines)
                fact = say_vals(r, vals)
                text = f"{fact}\n{body}" if r.random() < 0.4 else f"{body}\n{fact}"
                return f"{text}\n{tail}".strip() if tail else text
            ask = [build(r) for _ in range(3)]
        else:
            ask = again(r, f"<And this one:|What about this:|Next:|Same rules:|Now:> {say_vals(r, vals)}", leads=False)
        lets = "\n".join(f"let {f} = {v}" for f, v in vals.items())
        chain = " else ".join(f'if {c} then "{lab}"' for _, c, lab in rules)
        prog = f'{lets}\nanswer {chain} else "{rest}"'
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.randrange(len(rules) + 1), "second")]
        return Problem(ask=ask, program=prog, expect=q(word), say=[word], obey=[("is", word)],
                       keep=[lab for _, _, lab in rules] + [rest], follow=nxt)

    first = rng.randrange(len(rules) + 1)
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, other(r2, range(len(rules) + 1), first), "flip"))
    return p


@family("branching", 2)
def unless_too_big(rng):
    """Just the number, unless it is above a limit; then a fixed text."""
    big = pick(rng, ["too big", "TOO BIG", "over the limit", "too much"])
    limit = rng.choice([500, 1000, 1000, 5000])
    L = f"{limit:,}"

    def draw(r, over):
        while True:
            xs = [r.randint(3, 99) for _ in range(r.choice([2, 2, 3]))]
            v = 1
            for x in xs:
                v *= x
            if v != limit and (v > limit) == over and v < 200000:
                return xs, v

    def rule(r):
        B = q(big)
        return pick(r, [
            f"Answer with just the number, unless it is above {L}; then reply {B}.",
            f"If the result is over {L}, reply {B}. Otherwise reply with the number alone.",
            f"Give me only the number<| as digits>. Should it go above {L}, say {B} instead.",
            f"Your reply must be either the number itself, when it is {L} or less, or {B}, when it is more.",
            f"Reply {B} when it exceeds {L}, and the bare number when it doesn't.",
            f"In case it's bigger than {L}, I just want {B}; else just the number.",
        ])

    def say_prod(r, xs):
        return pick(r, [" times ".join(map(str, xs)), f"the product of {and_list(xs)}", " x ".join(map(str, xs))])

    def make(r, over, how="open"):
        xs, v = draw(r, over)
        reply = big if v > limit else str(v)
        if how == "open":
            def build(r):
                e = say_prod(r, xs)
                ques = spin(r, f"<What is {e}?|What's {e}?|Work out {e}.|Tell me {e}.|I need {e}.>")
                return put(r, ques, rule(r))
            ask = wordings(r, build)
        else:
            ask = again(r, f"<And|What about|Now|And for> {say_prod(r, xs)}?")
        prog = f"let x = {' * '.join(map(str, xs))}\nanswer if x > {limit} then \"{big}\" else text(x)"
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.random() < 0.5, "second")]
        obey = [("is", reply)] + ([("number",)] if v <= limit else [])
        return Problem(ask=ask, program=prog, expect=q(reply), say=[reply], obey=obey, keep=[big], follow=nxt)

    first = rng.random() < 0.5
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, not first, "flip"))
    return p


# ------------------------------------------------------------------------------------------------- two options


_OPTIONS = [
    # what is measured, the two options, the limit sentence, the unit, the item ranges, how the facts read
    ("weight", ("red suitcase", "blue suitcase"), "The airline allows {L} kg per bag.", "kg", (20, 23, 25),
     "The {a} holds items of {xa} kg, and the {b} items of {xb} kg."),
    ("time", ("bus route", "train route"), "I have {L} minutes to get there.", "minutes", (45, 60, 75),
     "The {a} has legs of {xa} minutes, and the {b} legs of {xb} minutes."),
    ("cost", ("first hotel", "second hotel"), "My budget is ${L} for the stay.", "dollars", (300, 400, 500),
     "The {a} charges {xa} dollars for the nights, and the {b} {xb} dollars."),
]


@family("branching", 2)
def both_one_neither(rng):
    """Two options against a limit: "both", the name of the one that fits, or "neither"."""
    what, (a, b), limit_s, unit, limits, facts_s = pick(rng, _OPTIONS)
    L = rng.choice(limits)
    both, neither = pick(rng, [("both", "neither"), ("BOTH", "NEITHER"), ("both fit", "none")])

    def draw(r, k):
        # k: 0 both, 1 only a, 2 only b, 3 neither
        while True:
            xa = [r.randint(3, L // 2) for _ in range(r.randint(2, 3))]
            xb = [r.randint(3, L // 2) for _ in range(r.randint(2, 3))]
            fa, fb = sum(xa) <= L, sum(xb) <= L
            if (0 if fa and fb else 1 if fa else 2 if fb else 3) == k:
                return xa, xb

    def rule(r):
        B, N = q(both), q(neither)
        return pick(r, [
            f"Reply {B} if both fit, the name of the one that fits if only one does, and {N} if none does.",
            f"If both are within the limit, say {B}; if just one is, name it; if neither is, say {N}.",
            f"Your reply must be {B}, {N}, or the name of the single one that is within the limit.",
            f"Should only one of them fit, give me its name and nothing else. Otherwise reply {B} or {N}.",
            f"Which of them stay within the limit? {B} for both, {N} for none, or just the one's name.",
            f"Unless exactly one fits, reply {B} or {N}, whichever is true; if exactly one fits, reply with its name.",
        ])

    def make(r, k, how="open"):
        xa, xb = draw(r, k)
        ta, tb = sum(xa), sum(xb)
        word = [both, a, b, neither][k]
        la, lb = " + ".join(map(str, xa)), " + ".join(map(str, xb))
        fact = facts_s.format(a=a, b=b, xa=and_list(xa), xb=and_list(xb), L=L)
        if how == "open":
            ask = wordings(r, lambda r: put(r, f"{limit_s.format(L=L)} {fact}", rule(r), BARE))
        else:
            ask = again(r, f"<And now this:|What about this:|Same rule:|Next:|Now:|Same limit:|Another case:> {fact}",
                        leads=False)
        prog = (f"let a = {la}\nlet b = {lb}\n"
                f'answer if a <= {L} and b <= {L} then "{both}" else if a <= {L} then "{a}" else if b <= {L} then "{b}" '
                f'else "{neither}"')
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.randrange(4), "second")]
        return Problem(ask=ask, program=prog, expect=q(word), say=[word], obey=[("is", word)], keep=[both, neither],
                       follow=nxt)

    first = rng.randrange(4)
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, other(r2, range(4), first), "flip"))
    return p


# ------------------------------------------------------------------------------------------------- standing rules


@family("branching", 2)
def prime_from_now(rng):
    """"For every number I send, reply "prime" or "composite" and nothing else"; then just numbers."""
    yes, no = pick(rng, [("prime", "composite"), ("PRIME", "COMPOSITE"), ("prime", "not prime"), ("yes", "no")])

    def make(r, prime, first=False, seen=()):
        for _ in range(100):
            n = r.choice(_PRIMES) if prime else _composite(r)[0]
            if n not in seen:
                break
        word = yes if prime else no
        if first:
            Y, N = q(yes), q(no)
            def build(r):
                rule = pick(r, [
                    f"For every number I send from now on, reply {Y} or {N} and nothing else.",
                    f"From now on I'll send you numbers. <Reply|Answer> {Y} if a number is prime and {N} if it isn't. "
                    f"No other words.",
                    f"<Until I say otherwise|For the rest of this chat|From here on>, answer each number I give you with "
                    f"{Y} when it's prime, {N} when it's not.",
                    f"Let's play a game: I send a number, you reply only {Y} if it is prime or {N} if it is not.",
                    f"New rule for every number I post: {Y} for a prime, {N} for anything else, and that's the whole reply.",
                ])
                return spin(r, f"{rule} <First one:|Here's the first:|Start with|First:> {n}<.|>")
            ask = wordings(r, build)
        else:
            ask = again(r, f"<{n}|And {n}?|{n}?|What about {n}?|Next: {n}|Now {n}.|Next one: {n}.|How about {n}?|"
                           f"Here's another: {n}|Then {n}.|{n} next.|And then {n}.>", leads=False)
        prog = f'answer if is_prime({n}) then "{yes}" else "{no}"'
        nxt = [lambda r2: make(r2, r2.random() < 0.5, seen=seen + (n,))]
        return Problem(ask=ask, program=prog, expect=q(word), say=[word], obey=[("is", word)], keep=[yes, no],
                       holds=True, follow=nxt)

    return make(rng, rng.random() < 0.5, True)


_STANDING = [
    ("temperature", "degrees", ("cold", "mild", "hot"), (10, 20), (-5, 35), ["{v} degrees", "{v} degrees now", "It's {v} degrees."]),
    ("score", "points", ("low", "medium", "high"), (40, 70), (5, 100), ["{v} points", "Score: {v}", "{v}"]),
    ("weight", "kg", ("light", "normal", "heavy"), (5, 15), (1, 25), ["{v} kg", "This one is {v} kg.", "{v} kg next"]),
    ("speed", "km/h", ("slow", "fine", "too fast"), (30, 50), (10, 80), ["{v} km/h", "Now {v} km/h.", "{v}"]),
]


@family("branching", 2)
def bands_from_now(rng):
    """A standing rule with three bands for a reading the user keeps sending."""
    what, unit, labels, (lo, hi), (vmin, vmax), forms = pick(rng, _STANDING)

    def draw(r, band, seen):
        for tries in range(1000):
            v = r.randint(vmin, vmax)
            if _band(v, (lo, hi)) == band and (v not in seen or tries > 100):
                return v

    def make(r, band, first=False, seen=()):
        v = draw(r, band, seen)
        word = labels[band]
        vs = f"minus {-v}" if v < 0 else str(v)
        if first:
            A, B, C = (q(x) for x in labels)
            def build(r):
                rule = pick(r, [
                    f"I'll keep sending you {what} readings. For each one, reply {A} if it is below {lo} {unit}, {B} if it "
                    f"is from {lo} to {hi} {unit}, and {C} if it is above {hi} {unit}. Nothing else.",
                    f"From now on, every {what} I send gets one word back: {A} under {lo}, {B} for {lo} to {hi}, {C} over "
                    f"{hi}.",
                    f"<Until I say stop|For the rest of this chat>, label each {what} I give you: {A} below {lo} {unit}, "
                    f"{C} above {hi} {unit}, otherwise {B}. Only the label.",
                    f"Whenever I send a {what} from now on, answer {A} if it's under {lo} {unit}, {C} if it's over {hi} "
                    f"{unit}, and {B} in all other cases. No other words.",
                    f"Here's how to reply to each {what} I send you from now on: below {lo} {unit} means {A}; {lo} to "
                    f"{hi} {unit} means {B}; above {hi} {unit} means {C}.",
                    f"Standing rule for every {what} I post: above {hi} {unit} is {C}, below {lo} {unit} is {A}, anything "
                    f"in between (ends included) is {B}. Reply with the word alone.",
                ])
                return spin(r, f"{rule} <First reading:|Here's the first:|First:|Start with> {vs} {unit}<.|>")
            ask = wordings(r, build)
        else:
            ask = again(r, pick(r, forms + [f"And {{v}} {unit}?", f"Next: {{v}} {unit}", f"What about {{v}} {unit}?",
                                            f"Another one: {{v}} {unit}.", "{v} this time."]).replace("{v}", vs),
                        leads=False)
        prog = f'let v = {v}\nanswer if v < {lo} then "{labels[0]}" else if v <= {hi} then "{labels[1]}" else "{labels[2]}"'
        nxt = [lambda r2: make(r2, other(r2, range(3), band) if r2.random() < 0.7 else band, seen=seen + (v,))]
        return Problem(ask=ask, program=prog, expect=q(word), say=[word], obey=[("is", word)], keep=list(labels),
                       holds=True, follow=nxt)

    return make(rng, rng.randrange(3), True)


# ------------------------------------------------------------------------------------------------- yes, no or maybe

# (the first fact, its denial, a question on it; the second fact, its denial, a question on it)
_IFS = [
    ("it is raining", "it is not raining", "Is it raining?", "the match is off", "the match is not off", "Is the match off?"),
    ("the shop is open", "the shop is not open", "Is the shop open?", "the lights are on", "the lights are not on",
     "Are the lights on?"),
    ("Sam is at home", "Sam is not at home", "Is Sam at home?", "his car is in the drive", "his car is not in the drive",
     "Is his car in the drive?"),
    ("the oven is on", "the oven is not on", "Is the oven on?", "the kitchen is warm", "the kitchen is not warm",
     "Is the kitchen warm?"),
    ("the alarm rings", "the alarm does not ring", "Does the alarm ring?", "the dog barks", "the dog does not bark",
     "Does the dog bark?"),
    ("the road is icy", "the road is not icy", "Is the road icy?", "the school bus is late", "the school bus is not late",
     "Is the school bus late?"),
    ("the café has fresh bread", "the café does not have fresh bread", "Does the café have fresh bread?",
     "the queue is long", "the queue is not long", "Is the queue long?"),
    ("the baby is asleep", "the baby is not asleep", "Is the baby asleep?", "the house is quiet", "the house is not quiet",
     "Is the house quiet?"),
    ("the river floods", "the river does not flood", "Does the river flood?", "the path is closed",
     "the path is not closed", "Is the path closed?"),
]


def _cap(t: str) -> str:
    return t[:1].upper() + t[1:]


@family("branching", 3)
def yes_no_maybe(rng):
    """A rule and a fact about everyday things: yes when it follows, no when the opposite follows, maybe otherwise."""
    replies = pick(rng, [("My answer is yes.", "My answer is no.", "My answer is maybe."), ("Yes.", "No.", "Can't tell."),
                         ("YES", "NO", "MAYBE"), ("yes", "no", "unknown")])
    p, np_, qp, q_, nq, qq = pick(rng, _IFS)

    # case -> (fact text, fact in Veri, question, the asked name)
    cases = {0: [(p, "p", qq, "q")], 1: [(nq, "not q", qp, "p")],
             2: [(q_, "q", qp, "p"), (np_, "not p", qq, "q")]}

    def rule(r):
        Y, N, M = (q(x) for x in replies)
        return pick(r, [
            f"Answer with exactly one of these: {Y}, {N}, {M}<.| - nothing else.>",
            f"Your reply must be exactly one of the following: {Y} if it follows, {N} if the opposite follows, {M} if it "
            f"can't be told.",
            f"Reply {Y} when that must be so, {N} when it can't be so, and {M} when there's no way to know. Nothing else.",
            f"Only three replies are allowed: {Y}, {N} or {M}. Pick {M} if what I said doesn't settle it.",
            f"If it follows, say {Y}; if the opposite follows, say {N}; otherwise say {M}.",
        ])

    def make(r, k, how="open"):
        fact, vfact, ques, asked = r.choice(cases[k])
        word = replies[k]
        rule_s = pick(r, [f"If {p}, {q_}.", f"Whenever {p}, {q_}.", f"{_cap(q_)} every time {p}.",
                          f"It's a rule: if {p}, then {q_}."])
        if how == "open":
            def build(r):
                facts = f"{spin(r, rule_s)} {_cap(fact)}. {ques}"
                return put(r, facts, rule(r)) if r.random() < 0.5 else spin(r, f"{rule(r)} {facts}")
            ask = wordings(r, build)
        else:
            ask = again(r, f"<Same rule. This time {fact}.|Same rule, but now {fact}.|Keep the rule, but say {fact}.|"
                           f"New fact, same rule: {fact}.|Suppose instead that {fact}.> {ques}", leads=False)
        cond = f"((p implies q) and {vfact})"
        prog = (f"answer (yes: all p, q in [true, false]: {cond} implies {asked}, "
                f"no: all p, q in [true, false]: {cond} implies not {asked})")
        expect = f"(yes: {'true' if k == 0 else 'false'}, no: {'true' if k == 1 else 'false'})"
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.randrange(3), "second")]
        return Problem(ask=ask, program=prog, expect=expect, say=[word], obey=[("is", word)], keep=list(replies),
                       follow=nxt)

    first = rng.randrange(3)
    p0 = make(rng, first)
    p0.follow.append(lambda r2: make(r2, other(r2, range(3), first), "flip"))
    return p0


# ------------------------------------------------------------------------------------------------- JSON and lists


@family("branching", 2)
def json_with_flag(rng):
    """The reply is a JSON object alone: the total and whether it is over budget."""
    items = rng.sample(SHOP, 2)
    budget = rng.choice([40, 50, 60, 75, 100, 120])
    k1, k2 = "total", "over_budget"

    def draw(r, over):
        while True:
            ks = [r.randint(1, 4) for _ in items]
            ps = [F(r.randint(200, 3500), 100) if r.random() < 0.5 else F(r.randint(2, 35)) for _ in items]
            t = sum(k * p for k, p in zip(ks, ps))
            if t != budget and (t > budget) == over:
                return ks, ps, t

    def rule(r):
        K1, K2 = q(k1), q(k2)
        return pick(r, [
            f"Reply as JSON with the keys {K1} and {K2} (a number and true or false), and nothing else.",
            f"Give me a JSON object only: {K1} is the sum, {K2} is true if it's more than ${budget} and false if not.",
            f"Answer with one JSON object holding {K1} and {K2}. No text around it.",
            f"Your reply must be valid JSON with exactly two keys, {K1} and {K2}; {K2} is true only when the total "
            f"exceeds ${budget}.",
            f"Send back just JSON: the {K1}, and {K2} set to true when the total is over ${budget}, otherwise false.",
        ])

    def make(r, over, how="open"):
        ks, ps, t = draw(r, over)
        order = and_list([f"{plural(k, n)} at {money(p)} each" if k > 1 else f"{an(n)} {n} at {money(p)}"
                          for k, n, p in zip(ks, items, ps)])
        if how == "open":
            def build(r):
                facts = spin(r, pick(r, [f"My budget is ${budget}. I'm buying {order}.",
                                         f"I'm getting {order}, and I have ${budget} to spend.",
                                         f"Shopping list: {order}. Budget: ${budget}."]))
                return put(r, facts, rule(r))
            ask = wordings(r, build)
        else:
            ask = again(r, f"<And if I buy|What about|And for|Now:> {order}?", leads=False)
        terms = " + ".join(f"{k} * {amt(p)}" if k > 1 else amt(p) for k, p in zip(ks, ps))
        prog = f"let total = {terms}\nanswer (total: total, over_budget: total > {budget})"
        num = int(t) if t.denominator == 1 else float(dec(t, 2))
        reply = json.dumps({k1: num, k2: t > budget})
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.random() < 0.5, "second")]
        return Problem(ask=ask, program=prog, expect=f"(total: {vnum(t)}, over_budget: {'true' if t > budget else 'false'})",
                       say=[reply], obey=[("json", [k1, k2]), ("is", reply)], keep=[k1, k2], follow=nxt)

    first = rng.random() < 0.5
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, not first, "flip"))
    return p


@family("branching", 2)
def list_or_none(rng):
    """The numbers in a list divisible by d, separated by commas, or a fixed word when there are none."""
    none = pick(rng, ["none", "NONE", "no matches", "nothing"])
    d = rng.choice([3, 4, 6, 7, 8, 9, 11])

    def draw(r, some):
        while True:
            xs = r.sample(range(10, 100), r.randint(4, 7))
            hits = [x for x in xs if x % d == 0]
            if bool(hits) == some:
                return xs, hits

    def rule(r):
        N = q(none)
        return pick(r, [
            f"Which of these numbers are divisible by {d}? Separate them with commas; if there are none, reply {N}.",
            f"List the ones that {d} divides exactly, separated by commas, in the order given. If none, just say {N}.",
            f"Give me the multiples of {d} from this list, comma-separated and nothing else. Should there be none, "
            f"reply {N}.",
            f"Reply with every number here that is divisible by {d}, with commas between them, or {N} if no number is.",
            f"Unless none of them divides by {d}, list those that do, separated by commas; otherwise reply {N}.",
        ])

    def make(r, some, how="open"):
        xs, hits = draw(r, some)
        reply = ", ".join(map(str, hits)) if hits else none
        lst = ", ".join(map(str, xs))
        if how == "open":
            def build(r):
                facts = spin(r, pick(r, [f"The numbers: {lst}.", f"Here they are: {lst}.", f"My list is {lst}.",
                                         f"{lst}."]))
                return put(r, facts, rule(r))
            ask = wordings(r, build)
        else:
            ask = again(r, f"<<And this list:|What about these:|Same again with|Now:|Next list:|Try|Do the same for|And "
                           f"with these numbers:> {lst}|What if the list were {lst}?|And for {lst}?|Same question for "
                           f"{lst}.>", leads=False)
        prog = f"answer [x for x in [{lst}] where x mod {d} = 0]"
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.random() < 0.5, "second")]
        return Problem(ask=ask, program=prog, expect="[" + ", ".join(map(str, hits)) + "]", say=[reply],
                       obey=[("is", reply)], keep=[none], follow=nxt)

    first = rng.random() < 0.5
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, not first, "flip"))
    return p


# ------------------------------------------------------------------------------------------------- zero and floors

_STOCK = [("cookies", "There were {n} cookies in the jar.", "{who} ate {x}", "cookie"),
          ("tickets", "The theatre had {n} tickets left.", "{who} bought {x}", "ticket"),
          ("seats", "The bus had {n} empty seats.", "{who} took {x}", "seat"),
          ("plants", "The nursery had {n} tomato plants.", "{who} took home {x}", "plant"),
          ("balloons", "We blew up {n} balloons.", "{who} popped {x}", "balloon")]


@family("branching", 2)
def gone_or_left(rng):
    """How many are left, or a fixed text instead of 0."""
    what, start_s, take_s, one = pick(rng, _STOCK)
    gone = pick(rng, ["all gone", "ALL GONE", "none left"] + (["sold out"] if what == "tickets" else []))
    who = people(rng, 3)

    def draw(r, zero):
        while True:
            xs = [r.randint(2, 15) for _ in range(r.randint(2, 3))]
            left = 0 if zero else r.randint(1, 12)
            if left or zero:
                return sum(xs) + left, xs, left

    def rule(r):
        G = q(gone)
        return pick(r, [
            f"How many are left? If none are left, reply {G} instead of 0.",
            f"Reply with just the number left, or {G} if there are none.",
            f"How many {what} remain? Give me the number alone; should it be zero, say {G} instead.",
            f"Your reply must be the number remaining, or {G} when nothing remains.",
            f"Unless there are none left, tell me how many are left, as a bare number. If there are none, reply {G}.",
            f"In case it comes to zero, just say {G}; else just give the number left.",
        ])

    def make(r, zero, how="open"):
        n, xs, left = draw(r, zero)
        takes = and_list([take_s.format(who=w, x=x) for w, x in zip(who, xs)])
        reply = gone if left == 0 else str(left)
        if how == "open":
            def build(r):
                facts = f"{start_s.format(n=n)} {_cap(takes)}."
                return put(r, facts, rule(r))
            ask = wordings(r, build)
        else:
            ask = again(r, f"<And if there had been|What if there were|And if it started with|Suppose there were> "
                           f"{n} {what}<| to begin with>?")
        prog = f"let left = {n} - {' - '.join(map(str, xs))}\nanswer if left = 0 then \"{gone}\" else text(left)"
        nxt = [] if how == "second" else [lambda r2: make2(r2, xs, r2.random() < 0.5)]
        return Problem(ask=ask, program=prog, expect=q(reply), say=[reply], obey=[("is", reply)], keep=[gone],
                       follow=nxt)

    def make2(r, xs, zero, how="second"):
        left = 0 if zero else r.randint(1, 12)
        n = sum(xs) + left
        reply = gone if left == 0 else str(left)
        ask = again(r, f"<And if there had been|What if there were|And if it started with|Suppose there were> {n} "
                       f"{what}<| to begin with>?")
        prog = f"let left = {n} - {' - '.join(map(str, xs))}\nanswer if left = 0 then \"{gone}\" else text(left)"
        return Problem(ask=ask, program=prog, expect=q(reply), say=[reply], obey=[("is", reply)], keep=[gone])

    first = rng.random() < 0.5
    p = make(rng, first)
    xs0 = re.findall(r"\d+", p.program.splitlines()[0])[1:]
    p.follow = [lambda r2: make2(r2, [int(x) for x in xs0], not first),
                lambda r2: make2(r2, [int(x) for x in xs0], r2.random() < 0.5)]
    return p


@family("branching", 2)
def minimum_charge(rng):
    """A fare from a base and a rate per km: "minimum fare" when it falls below the minimum, otherwise the fare."""
    mn = pick(rng, ["minimum fare", "MINIMUM", "min fare", "minimum charge"])
    floor = rng.choice([5, 6, 8, 10])
    base = F(rng.choice([150, 200, 250, 300, 350]), 100)
    rate = F(rng.choice([80, 90, 100, 120, 125, 150, 175, 200]), 100)
    what = pick(rng, ["taxi", "cab", "ride", "scooter hire"])

    def draw(r, low, avoid=None):
        for tries in range(2000):
            km = F(r.randint(1, 30), 2)
            fare = base + rate * km
            if fare != floor and (fare < floor) == low and (km != avoid or tries > 200) and (fare * 100).denominator == 1:
                return km, fare
        raise ValueError("no fare in that branch")

    def rule(r):
        M = q(mn)
        return pick(r, [
            f"If the fare comes out below the ${floor} minimum, reply {M}; otherwise give the fare.",
            f"Reply with the fare<| in dollars>, unless it is under ${floor}; then reply {M}.",
            f"Should the fare be less than ${floor}, just say {M}. Otherwise tell me the fare and nothing else.",
            f"Your reply must be either the fare with its dollar sign, or {M} when the fare is below ${floor}.",
            f"There's a ${floor} minimum. In case the fare is under it, reply {M}; else reply with the fare only.",
            f"When the fare is ${floor} or more, I want just the amount; when it's less, I want {M}.",
        ])

    def make(r, low, how="open", avoid=None):
        km, fare = draw(r, low, avoid)
        reply = mn if fare < floor else "$" + amt(fare)
        if how == "open":
            def build(r):
                facts = spin(r, pick(r, [
                    f"The {what} costs {money(base)} to start plus {money(rate)} per km, and my trip is {vnum(km)} km.",
                    f"{_cap(an(vnum(km)))} {vnum(km)} km {what}: {money(base)} flat, then {money(rate)} a km.",
                    f"For a {what}, it's {money(base)} plus {money(rate)} for each km. I'm going {vnum(km)} km.",
                    f"I'm taking a {what} for {vnum(km)} km. It charges {money(base)} up front and {money(rate)} per km."]))
                return put(r, facts, rule(r), "<No other words.|Nothing else.|Just that.|||>")
            ask = wordings(r, build)
        else:
            ask = again(r, f"<And for|What about|And if the trip is|Now> {vnum(km)} km?")
        prog = f"let fare = {amt(base)} + {amt(rate)} * {vnum(km)}\nanswer if fare < {floor} then \"{mn}\" else text(fare)"
        expect = q(mn if fare < floor else vnum(fare))
        obey = [("is", reply)]
        nxt = [] if how == "second" else [lambda r2: make(r2, r2.random() < 0.5, "second", km)]
        return Problem(ask=ask, program=prog, expect=expect, say=[reply], obey=obey, keep=[mn], follow=nxt)

    first = rng.random() < 0.5
    p = make(rng, first)
    p.follow.append(lambda r2: make(r2, not first, "flip"))
    return p

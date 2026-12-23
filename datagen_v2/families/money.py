"""Money: tips, bills, discounts, tax, pay, saving, interest, exchange rates, shares and budgets."""

from __future__ import annotations

import re
from dataclasses import dataclass
from fractions import Fraction as F

from core import NAMES, Problem, an, and_list, dec, family, ident, people, pick, plural, spin, vnum

# ------------------------------------------------------------------------------------------------- helpers


@dataclass(frozen=True)
class Cur:
    sym: str     # how an amount is written: "$", "€", "£", "kr", or a code such as "CHF"
    code: str    # the ISO code Veri knows
    scale: int   # kr amounts are about ten times as large


USD, EUR, GBP, SEK = Cur("$", "USD", 1), Cur("€", "EUR", 1), Cur("£", "GBP", 1), Cur("kr", "SEK", 10)
NOK, DKK, CHF, CAD = Cur("kr", "NOK", 10), Cur("kr", "DKK", 10), Cur("CHF", "CHF", 1), Cur("CAD", "CAD", 1)


def cur(rng) -> Cur:
    return rng.choices([USD, EUR, GBP, SEK, NOK, DKK], [5, 4, 3, 1, 1, 1])[0]


def amt(x) -> str:
    """An amount as digits: 12, 12.90."""
    x = dec(x, 2)
    if x.denominator == 1:
        return str(x.numerator)
    c = abs(x * 100).numerator
    return ("-" if x < 0 else "") + f"{c // 100}.{c % 100:02d}"


def cash(x, c: Cur) -> str:
    """$12.90, €12, 245.50 kr, CHF 12.50."""
    s = amt(x)
    if c.sym == "kr":
        return f"{s} kr"
    if len(c.sym) == 3:
        return f"{c.sym} {s}"
    return f"{c.sym}{s}"


def price(rng, lo, hi, c: Cur) -> F:
    """A shop price between lo and hi (in dollars; kr scaled), with the endings shops use."""
    lo_c, hi_c = round(lo * c.scale * 100), round(hi * c.scale * 100)
    cents = rng.randint(lo_c, hi_c)
    whole = cents // 100
    s = rng.random()
    if c.sym == "kr":
        cents = whole * 100 + (0 if s < 0.6 else 50 if s < 0.8 else pick(rng, [90, 95]))
    elif s < 0.25:
        cents = whole * 100
    elif s < 0.5:
        cents = whole * 100 + 99
    elif s < 0.65:
        cents = whole * 100 + pick(rng, [49, 50, 95, 25, 75])
    return F(max(cents, 1), 100)


def round_sum(rng, lo, hi, step, c: Cur) -> F:
    """A round amount between lo and hi (in dollars; kr scaled), a multiple of step."""
    return F(rng.randint(int(lo * c.scale) // (step * c.scale), int(hi * c.scale) // (step * c.scale)) * step * c.scale)


def pct(rng, options) -> str:
    return str(pick(rng, options))


def pf(p: str) -> F:
    return F(p) / 100


def an(text: str) -> str:
    """The article before a word or a number: "an 18%", "a 15%", "an armchair"."""
    t = str(text).lstrip("$€£")
    if t[:1].isdigit():
        ip = t.split(".")[0].split("%")[0].split("-")[0].split(" ")[0]
        vowel = ip.startswith("8") or (len(ip) in (2, 5) and ip[:2] in ("11", "18"))
    else:
        vowel = t[:1].lower() in "aeiou" and not t.lower().startswith(("use", "uni", "eu"))
    return "an" if vowel else "a"


def rnd(x) -> str:
    """What Veri prints for round(x, 2)."""
    return vnum(dec(x, 2))


def r1(x) -> str:
    """What Veri prints for round(x, 1)."""
    return vnum(dec(x, 1))


def about(x, places: int = 2) -> str:
    """"about " when rounding lost something."""
    return "" if dec(x, places) == F(x) else "about "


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


def one(rng, *templates) -> str:
    """One of several templates, spun."""
    return spin(rng, rng.choice(templates))


def _lower(s: str) -> str:
    """A sentence made to go on after "So " or ", and ": its first word in lower case, unless it is "I", a name or a
    code such as VAT."""
    w = s.split(" ", 1)[0].strip(",.:;'")
    if not w or not w[0].isalpha() or w == "I" or w.startswith("I'") or w in NAMES or (len(w) > 1 and w.isupper()):
        return s
    if w.endswith("'s") and w[:-2] in NAMES:
        return s
    return s[:1].lower() + s[1:]


_POINTS_BACK = re.compile(r"\b(that|it|them|they|this|those)\b", re.I)


def says(rng, *templates) -> list[str]:
    """Every reply template, each spun once; the generator draws one. Now and then a reply opens with "So", "OK" or
    "Right"."""
    out = []
    for t in templates:
        s = spin(rng, t)
        if rng.random() < 0.3 and not s.startswith(("So ", "Then ", "OK", "Right", "Yes", "No")):
            s = pick(rng, ["So ", "OK, ", "Right, ", "Then "]) + _lower(s)
        out.append(s)
    return out


def pose(rng, facts, qs, extra=(), shuffle=True, p_extra=0.45) -> str:
    """A question from its facts: the facts (in any order) and then the question, the question first, or one of the
    whole wordings in `extra` (an "if" sentence, a request). Facts are sentences without their full stop; now and then
    the last two are joined with "and", and a question after the facts opens with "So"."""
    if extra and rng.random() < p_extra:
        return spin(rng, rng.choice(list(extra)))
    fs = [spin(rng, f) for f in facts]
    if shuffle:
        rng.shuffle(fs)
    if len(fs) >= 2 and rng.random() < 0.35 and fs[-1].split(" ", 1)[0] not in ("Or", "But", "And", "So", "Then"):
        fs[-2:] = [f"{fs[-2]}<,|> and {_lower(fs[-1])}"]
    body = " ".join(f + "." for f in fs)
    alone = [q for q in qs if not _POINTS_BACK.search(q)]  # a question asked before its facts can't say "that"
    if alone and rng.random() < 0.3:
        return spin(rng, f"{spin(rng, rng.choice(alone))} {body}")
    q = spin(rng, rng.choice(list(qs)))
    if rng.random() < 0.25 and q.split(" ", 1)[0] in ("What", "What's", "How", "Which"):
        q = "So " + _lower(q)
    return spin(rng, f"{body} {q}")


def teller(rng):
    """Who asks: (subject, possessive, object)."""
    return pick(rng, [("I", "my", "me"), ("I", "my", "me"), ("we", "our", "us")])


def names_of(who) -> str:
    return ", ".join(who[:-1]) + " and " + who[-1]


# ------------------------------------------------------------------------------------------------- tip

@family("money", 3)
def tip_on_bill(rng):
    c = cur(rng)
    bill = price(rng, 14, 260, c)
    p = pct(rng, [10, 12, 15, 18, 20, 22, 25, 12.5, 8])
    b, B = amt(bill), cash(bill, c)
    tip = dec(bill * pf(p), 2)
    T = cash(tip, c)
    I, my, me = teller(rng)
    prog = pick(rng, [f"answer round({b} * {p}%, 2)", f"let bill = {b}\nanswer round(bill * {p}%, 2)",
                      f"let bill = {b}\nlet tip = bill * {p}%\nanswer round(tip, 2)"])

    def total(r2):
        t = dec(bill * (1 + pf(p)), 2)
        tt = cash(t, c)

        def split(r3):
            n = r3.randint(2, 8)
            e = bill * (1 + pf(p)) / n
            return Problem(
                ask=one(r3, f"<And|OK, and> <split|shared> <between|among> {n} of {me}?",
                        f"What does each of {n} people pay<| of that>?",
                        f"<And|So> if {n} of {me} share it, how much <each|is that each|does each pay>?"),
                program=f"let total = {b} * (1 + {p}%)\nanswer round(total / {n}, 2)", expect=rnd(e),
                say=says(r3, f"<That's|It's> {about(e)}{cash(e, c)} each.",
                         f"Each <person|of you> pays {about(e)}{cash(e, c)}.",
                         f"{cash(e, c)} <a head|per person|each>{'' if not about(e) else ', roughly'}."))
        return Problem(
            ask=one(r2, "<So|And> what's the total with the tip?", "<And|So> <what's|what is|how much is> the bill <plus|with|including> the tip?",
                    f"What do {I} pay <altogether|in total|all in> then?", "And the total<| with the tip>?",
                    "How much is that with the tip added?"),
            program=pick(r2, [f"let bill = {b}\nanswer round(bill * (1 + {p}%), 2)", f"answer round({b} + {b} * {p}%, 2)"]),
            expect=vnum(t),
            say=says(r2, f"With the tip it's {tt}.", f"<The total|Altogether it|All in, it> comes to {tt}.",
                     f"<You pay|That's> {tt} <in all|in total|altogether>.", f"{B} plus the tip is {tt}."),
            follow=[split])

    def other(r2):
        q = pct(r2, [x for x in (5, 10, 15, 18, 20, 25, 30) if str(x) != p])
        t = dec(bill * pf(q), 2)
        return Problem(
            ask=one(r2, f"<And|What about> at {q}%?", f"What if {I} <tip|leave> {q}% instead?",
                    f"How much would {an(q)} {q}% tip be<| instead>?", f"<And|OK, and> {an(q)} {q}% tip?",
                    f"<And|What> if <it's|it were> {q}%?"),
            program=f"answer round({b} * {q}%, 2)", expect=vnum(t),
            say=says(r2, f"{cap(an(q))} {q}% tip <is|would be|comes to> {cash(t, c)}.", f"At {q}% the tip is {cash(t, c)}.",
                     f"<That|Then it> would be {cash(t, c)}."))

    def split(r2):
        n = r2.randint(2, 8)
        e = bill * (1 + pf(p)) / n
        return Problem(
            ask=one(r2, f"Split the total with the tip between {n} of {me}?", f"<And|What> if {n} of {me} share the total, tip included?",
                    f"What does each of {n} people pay, tip included?", f"<How much|What> is that each for {n} people, with the tip?"),
            program=f"let total = {b} * (1 + {p}%)\nanswer round(total / {n}, 2)", expect=rnd(e),
            say=says(r2, f"That's {about(e)}{cash(e, c)} each.", f"Each <of you|person> pays {about(e)}{cash(e, c)}.",
                     f"With the tip, it's {about(e)}{cash(e, c)} <a head|per person>."))

    ask = pose(rng,
               [f"<{cap(my)}|The> bill <came to|was|is> {B}", f"{cap(I)} <want to|would like to|plan to> <leave|tip|add> {p}%"],
               ["<How much is|What is|What's> the tip?", f"How much <do|should> {I} <leave|tip>?", "What does the tip come to?",
                "<How much|What> <is that|would that be> in tip?"],
               [f"If {my} bill <is|was|came to> {B} and {I} <leave|tip|want to leave> {p}%, <how much is the tip|what is the tip|how much do {I} leave>?",
                f"<What's|What is|How much is> {an(p)} {p}% tip on <a bill of {B}|{B}>?",
                f"<Work out|Calculate|Figure out> {an(p)} {p}% tip on <a bill of {B}|{B}><| for {me}>.",
                f"<Can|Could> you <work out|tell me> <what|how much> {an(p)} {p}% tip on {B} <is|comes to>?",
                f"{cap(I)} <want to|would like to> <leave|give> {an(p)} {p}% tip on <a bill of {B}|{B}>. <How much is that|What does that come to|How much do {I} leave>?"])
    return Problem(
        ask=ask, program=prog, expect=vnum(tip),
        say=says(rng, f"{cap(an(p))} {p}% tip <is|comes to|would be|works out to> {T}.",
                 f"<The tip is|The tip comes to|That's a tip of|You'd leave> {T}.", f"<Leave|Tip> {T}<.|, which is {p}% of {B}.>",
                 f"{p}% of {B} is {T}.", f"<That comes to|That works out to|That's> {T}<| in tip| for the tip>."),
        follow=[total, other, split], keep=["tip"],
        clarify=(spin(rng, f"<{cap(my)}|The> bill came to {B}. How much should {I} <tip|leave>?"),
                 spin(rng, "<What percentage|What percent|How many percent> would you like to <tip|leave>?"),
                 spin(rng, f"<{p}%.|{p} percent.|Let's say {p}%.>")),
    )


# ------------------------------------------------------------------------------------------------- split a bill

_SPLIT = [
    ("<The|Our> dinner bill <came to|was> {T} <for the {n} of us|and there are {n} of us>", (35, 420)),
    ("<We rented a cabin for {T} and there are {n} of us|{n} of us rented a cabin for {T}>", (180, 1400)),
    ("{n} colleagues are <chipping in|clubbing together> for a <leaving|birthday> present that costs {T}", (30, 160)),
    ("A taxi to the airport cost {T}<, shared by {n} friends| and {n} friends are sharing it>", (25, 120)),
    ("Hiring a boat for the day costs {T}<, split between {n} people| and {n} people are sharing it>", (150, 600)),
    ("<The|Our> pizza order came to {T} and {n} of us are sharing it", (25, 140)),
    ("<The|A> group ticket for {n} people costs {T}", (40, 300)),
]


@family("money", 3)
def split_bill(rng):
    c = cur(rng)
    n = rng.randint(2, 9)
    qs = ["How much does each person <pay|owe|put in>?", "What's <each person's|everyone's> share?",
          "How much <is that|does that come to> per person?", "What does <each person|everyone> <pay|owe>?"]
    if rng.random() < 0.65:
        text, (lo, hi) = pick(rng, _SPLIT)
        total = price(rng, lo, hi, c)
        t, T = amt(total), cash(total, c)
        lead = text.format(T=T, n=n)
        ask = pose(rng, [lead], qs,
                   [f"If {T} is split <evenly|equally> <between|among> {n} people, how much <does each pay|is each share|does each person pay>?",
                    f"<Split|Divide> {T} <evenly|equally> <between|among> {n} people<.|, please.>",
                    f"What's {T} <divided by {n}|split {n} ways>?",
                    f"<How much each|What's each share> if {n} people share {T}?"])
        prog = pick(rng, [f"answer round({t} / {n}, 2)", f"let total = {t}\nanswer round(total / {n}, 2)"])
        tot_expr = t
    else:
        a, b, d = price(rng, 150, 900, c), price(rng, 60, 300, c), price(rng, 30, 140, c)
        ask = pose(rng, [f"<The house|Renting the house> <costs|is> {cash(a, c)}", f"Food <comes to|is> {cash(b, c)}",
                         f"Fuel <is|comes to> {cash(d, c)}", f"There are {n} of us"],
                   ["How much is that per person?", "What does each of us pay?", "<How much|What> does each person <pay|owe>?",
                    "What's each person's share of the weekend?"],
                   [f"For a weekend away, {n} of us pay {cash(a, c)} for the house, {cash(b, c)} for food and {cash(d, c)} for fuel. <How much is that per person|What does each of us pay>?",
                    f"We're {n} people<.|, going away for the weekend.> The house costs {cash(a, c)}, food {cash(b, c)} and fuel {cash(d, c)}. What does each of us pay?",
                    f"If the house is {cash(a, c)}, food {cash(b, c)} and fuel {cash(d, c)}, what's each share for {n} people?"])
        total = a + b + d
        tot_expr = f"({amt(a)} + {amt(b)} + {amt(d)})"
        prog = pick(rng, [f"let total = {amt(a)} + {amt(b)} + {amt(d)}\nanswer round(total / {n}, 2)",
                          f"answer round(({amt(a)} + {amt(b)} + {amt(d)}) / {n}, 2)"])
    e = total / n

    def more(r2):
        m = pick(r2, [k for k in range(2, 12) if k not in (n, n - 1)])
        e2 = total / m

        def up(r3):
            k = -(-total // m)
            return Problem(
                ask=one(r3, "<And|What> if we round that up to a whole amount?", "Rounded up to the next whole <amount|number>?",
                        "<And|OK, and> if everyone pays a whole amount, rounded up?"),
                program=f"answer ceiling({tot_expr} / {m})", expect=str(k),
                say=says(r3, f"Rounded up, <that's|it's> {cash(k, c)} each.", f"Each pays {cash(k, c)}<| then>.",
                         f"<That makes it|Then it's> {cash(k, c)} <each|a head>."))
        return Problem(
            ask=one(r2, f"And if there were {m} of us?", f"What if {m} people share it?", f"<And|What if we> split <it|that> {m} ways?",
                    f"<How about|What about> {m} people?", f"And with {m} <people|of us>?"),
            program=f"answer round({tot_expr} / {m}, 2)", expect=rnd(e2),
            say=says(r2, f"Then it's {about(e2)}{cash(e2, c)} each.", f"With {m} people each pays {about(e2)}{cash(e2, c)}.",
                     f"<That|It> comes to {about(e2)}{cash(e2, c)} <a head|per person>."),
            follow=[up] if e2.denominator != 1 else [])

    def drop(r2):
        e2 = total / (n - 1)
        return Problem(
            ask=one(r2, "And if one of us drops out?", "What if one person can't come and the rest split it?",
                    "<And|What> if <one person|someone> pulls out?", "How much each if there's one fewer of us?"),
            program=f"answer round({tot_expr} / ({n} - 1), 2)", expect=rnd(e2),
            say=says(r2, f"Then the others pay {about(e2)}{cash(e2, c)} each.", f"Each of the rest pays {about(e2)}{cash(e2, c)}.",
                     f"<It goes up to|That makes it> {about(e2)}{cash(e2, c)} each."))

    return Problem(
        ask=ask, program=prog, expect=rnd(e),
        say=says(rng, f"Each person pays {about(e)}{cash(e, c)}.", f"That's {about(e)}{cash(e, c)} each.",
                 f"<Everyone's share is|Each share is|The share per person is> {about(e)}{cash(e, c)}.",
                 f"{about(e)}{cash(e, c)} <a head|per person|each>.", f"Split {n} ways, it's {about(e)}{cash(e, c)} each.",
                 f"<So|Then> each of you pays {about(e)}{cash(e, c)}.", f"It is {about(e)}{cash(e, c)} for each of the {n}.",
                 f"Each of the {n} <of you |>puts in {about(e)}{cash(e, c)}."),
        follow=[more, drop] if n >= 3 else [more],
    )


# ------------------------------------------------------------------------------------------------- discount

_ITEMS = [("winter jacket", 60, 320), ("sofa", 400, 1800), ("pair of headphones", 30, 350), ("pair of running shoes", 50, 190),
          ("floor lamp", 25, 160), ("bicycle", 250, 1400), ("coffee machine", 60, 450), ("armchair", 120, 700),
          ("electric kettle", 20, 90), ("tablet", 150, 900), ("suitcase", 45, 300), ("desk", 80, 500)]


@family("money", 3)
def discount(rng):
    c = cur(rng)
    item, lo, hi = pick(rng, _ITEMS)
    full = price(rng, lo, hi, c)
    p = pct(rng, [10, 15, 20, 25, 30, 33, 35, 40, 50, 60, 70])
    s = full * (1 - pf(p))
    fa, FA = amt(full), cash(full, c)
    A = an(item)
    prog = pick(rng, [f"answer round({fa} * (1 - {p}%), 2)", f"let price = {fa}\nanswer round(price * (1 - {p}%), 2)",
                      f"let price = {fa}\nlet off = price * {p}%\nanswer round(price - off, 2)"])

    def saved(r2):
        v = full * pf(p)
        return Problem(
            ask=one(r2, "How much do I save?", "<And|So> how much is that off?", "How much money is the discount?",
                    "What's the saving<| in money>?", "And how much <cheaper|less> is that than the full price?"),
            program=f"answer round({fa} * {p}%, 2)", expect=rnd(v),
            say=says(r2, f"You save {about(v)}{cash(v, c)}.", f"The discount is {about(v)}{cash(v, c)}.",
                     f"<That's|It's> {about(v)}{cash(v, c)} off."))

    def extra(r2):
        q = pct(r2, [5, 10, 15, 20])
        v = full * (1 - pf(p)) * (1 - pf(q))

        def total_off(r3):
            w = full - v
            return Problem(
                ask=one(r3, "So how much is that off the original price<| altogether>?", "How much do I save in total, then?",
                        "<And|What's> the total saving on the full price?"),
                program=f"let paid = {fa} * (1 - {p}%) * (1 - {q}%)\nanswer round({fa} - paid, 2)", expect=rnd(w),
                say=says(r3, f"You save {about(w)}{cash(w, c)} <in all|altogether|in total>.",
                         f"<That's|It's> {about(w)}{cash(w, c)} off the full price."))
        return Problem(
            ask=one(r2, f"And with an extra {q}% off the sale price?", f"There's another {q}% off at the till. What do I pay then?",
                    f"<What if|And if> I get a further {q}% off the sale price?", f"I have a coupon for {q}% off the sale price. <What|How much> is it then?"),
            program=f"let sale = {fa} * (1 - {p}%)\nanswer round(sale * (1 - {q}%), 2)", expect=rnd(v),
            say=says(r2, f"Then you pay {cash(v, c)}.", f"With the extra {q}% off it's {cash(v, c)}.", f"<That brings it to|It comes down to> {cash(v, c)}."),
            follow=[total_off])

    def two(r2):
        k = r2.randint(2, 4)
        v = k * full * (1 - pf(p))
        return Problem(
            ask=one(r2, f"And if I buy {k}?", f"What would {k} of them cost in the sale?", f"<How much|What> for {k} of them<| at the sale price>?"),
            program=f"answer round({k} * {fa} * (1 - {p}%), 2)", expect=rnd(v),
            say=says(r2, f"{k} would cost {cash(v, c)}.", f"That's {cash(v, c)} for {k}.", f"{k} of them come to {cash(v, c)}."))

    ask = pose(rng,
               [f"{cap(A)} {item} <costs|is|normally costs|is usually> {FA}", f"<It's|It is> {p}% off<| in the sale| this week>"],
               ["What's the sale price?", "How much do I pay?", "What does it cost <now|in the sale|after the discount>?",
                "How much is it <now|after the discount|with the discount>?"],
               [f"What does {A} {item} cost after {an(p)} {p}% discount if the normal price is {FA}?",
                f"There's {p}% off {A} {item} that normally costs {FA}. How much do I pay?",
                f"If {A} {item} <costs|is> {FA} and <it's|it is> {p}% off, <what's the sale price|how much do I pay|what does it cost>?",
                f"<Work out|Calculate> the sale price of {an(FA)} {FA} {item} with {p}% off.",
                f"How much is {A} {item} <that costs|priced at> {FA} with {p}% off?",
                f"<What's|What is> {FA} minus {p}%?"], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=rnd(s),
        say=says(rng, f"It costs {about(s)}{cash(s, c)} after the discount.", f"The sale price is {about(s)}{cash(s, c)}.",
                 f"You pay {about(s)}{cash(s, c)}.", f"With {p}% off <it's|that's> {about(s)}{cash(s, c)}.",
                 f"<It comes down to|That brings it to> {about(s)}{cash(s, c)}.", f"It is now {about(s)}{cash(s, c)}.",
                 f"So the {item} is {about(s)}{cash(s, c)} in the sale.", f"After {p}% off, you pay {about(s)}{cash(s, c)} for it."),
        follow=[saved, extra, two],
        clarify=(spin(rng, f"{cap(A)} {item} normally costs {FA}. <What's the price in the sale|How much is it in the sale>?"),
                 spin(rng, "<How big is the discount|How much off is it|What's the discount>?"), spin(rng, f"<{p}% off.|{p}%.|It's {p}% off.>")),
    )


# ------------------------------------------------------------------------------------------------- tax

@family("money", 2)
def with_tax(rng):
    c = cur(rng)
    item, lo, hi = pick(rng, _ITEMS)
    p = price(rng, lo, hi, c)
    pa, PA = amt(p), cash(p, c)
    A = an(item)
    if c is USD:
        tax, r = "sales tax", pct(rng, [4, 5, 6, 6.5, 7, 7.25, 8, 8.25, 8.875, 9.5, 10])
    else:
        tax, r = "VAT", pct(rng, [5, 7, 10, 12, 13, 19, 20, 21, 23, 25])
    if rng.random() < 0.65 or c is USD:
        v = p * (1 + pf(r))

        def amount(r2):
            t = p * pf(r)
            return Problem(
                ask=one(r2, "How much of that is tax?", f"And how much is the {tax} itself?", f"<What's|How much is> just the {tax}?",
                        f"<And|So> how much {tax} do I pay?"),
                program=f"answer round({pa} * {r}%, 2)", expect=rnd(t),
                say=says(r2, f"The {tax} is {about(t)}{cash(t, c)}.", f"{about(t)}{cash(t, c)} of it is tax.", f"<You pay|That's> {about(t)}{cash(t, c)} in {tax}."))

        def several(r2):
            k = r2.randint(2, 6)
            t = k * p * (1 + pf(r))
            return Problem(
                ask=one(r2, f"And for {k} of them?", f"What would {k} cost with tax?", f"<How much|What> do {k} come to<| with tax>?"),
                program=f"answer round({k} * {pa} * (1 + {r}%), 2)", expect=rnd(t),
                say=says(r2, f"{k} would cost {about(t)}{cash(t, c)} with tax.", f"That's {about(t)}{cash(t, c)} for {k}.",
                         f"<For|With> {k} it comes to {about(t)}{cash(t, c)}."))

        ask = pose(rng, [f"{cap(A)} {item} <is|costs> {PA} before tax", f"<The|Our> {tax} <is|rate is> {r}%"],
                   ["What's the total?", "<How much|What> do I pay<| in total| at the till>?", "What does it cost with tax?",
                    f"How much is it with the {tax}?"],
                   [f"What's {PA} plus {r}% {tax}?", f"How much will I pay for {A} {item} priced at {PA} once {r}% {tax} is added?",
                    f"If {A} {item} costs {PA} and {tax} is {r}%, <what's the total|how much do I pay>?",
                    f"<Add|Put> {r}% {tax} <on|onto> {PA}<.|, please.>", f"<Can|Could> you add {r}% {tax} to {PA}?"])
        return Problem(
            ask=ask,
            program=pick(rng, [f"answer round({pa} * (1 + {r}%), 2)", f"let price = {pa}\nlet tax = price * {r}%\nanswer round(price + tax, 2)"]),
            expect=rnd(v),
            say=says(rng, f"With {tax} it comes to {about(v)}{cash(v, c)}.", f"The total is {about(v)}{cash(v, c)}.",
                     f"You pay {about(v)}{cash(v, c)}<| in all| at the till>.", f"{PA} plus {r}% is {about(v)}{cash(v, c)}.",
                     f"<That's|It's> {about(v)}{cash(v, c)} with the {tax}."),
            follow=[amount, several], keep=[tax],
            clarify=(spin(rng, f"{cap(A)} {item} is {PA} before tax. <What's the total|How much do I pay> with {tax}?"),
                     spin(rng, f"<What's the {tax} rate|How much is the {tax}|What rate is the {tax}>?"), spin(rng, f"<{r}%.|It's {r}%.>")),
        )
    v = p / (1 + pf(r))

    def vat(r2):
        t = p - p / (1 + pf(r))
        return Problem(
            ask=one(r2, "So how much is the VAT?", "And how much of the price is VAT?", "<What's|How much is> the VAT <part|itself>?"),
            program=f"answer round({pa} - {pa} / (1 + {r}%), 2)", expect=rnd(t),
            say=says(r2, f"The VAT is {about(t)}{cash(t, c)}.", f"{about(t)}{cash(t, c)} of it is VAT.", f"<That's|It's> {about(t)}{cash(t, c)} of VAT."))

    ask = pose(rng, [f"{cap(A)} {item} costs {PA} <including|with> VAT", f"VAT <is|here is> {r}%"],
               ["What's the price without VAT?", "How much is it <before|without> VAT?", "What <is|was> the price before the VAT was added?"],
               [f"What is {PA} before VAT, if VAT is {r}%?", f"The price {PA} includes {r}% VAT. How much is it without the VAT?",
                f"If {A} {item} is {PA} with {r}% VAT, what's the price <before|without> VAT?",
                f"<Take|Remove> the {r}% VAT out of {PA}<.|, please.>"])
    return Problem(
        ask=ask, program=f"answer round({pa} / (1 + {r}%), 2)", expect=rnd(v),
        say=says(rng, f"Without VAT it's {about(v)}{cash(v, c)}.", f"The price before VAT is {about(v)}{cash(v, c)}.",
                 f"<It's|That's> {about(v)}{cash(v, c)} <before|without> VAT.", f"<Take out the VAT and it's|Without the VAT it's> {about(v)}{cash(v, c)}."),
        follow=[vat], keep=["VAT"],
    )


# ------------------------------------------------------------------------------------------------- percent change

_CHANGE = [("my rent", 500, 2400), ("a monthly bus pass", 30, 110), ("a cup of coffee", 2, 6), ("my electricity bill", 40, 260),
           ("a train ticket", 12, 140), ("my streaming plan", 6, 25), ("a loaf of bread", 1.5, 6), ("my gym membership", 20, 90),
           ("my car insurance", 300, 1500), ("a cinema ticket", 7, 20)]


@family("money", 2)
def price_change(rng):
    c = cur(rng)
    thing, lo, hi = pick(rng, _CHANGE)
    old = price(rng, lo, hi, c)
    up = rng.random() < 0.6
    k = F(rng.randint(2, 60) if up else -rng.randint(2, 45), 100)
    new = dec(old * (1 + k) * F(rng.randint(95, 105), 100), 2)
    if new == old or (new > old) != up:
        new = old + (F(1, 100) * c.scale * rng.randint(10, 300) if up else -dec(old * F(rng.randint(5, 30), 100), 2))
    o, n = amt(old), amt(new)
    O, N = cash(old, c), cash(new, c)
    v = (new - old) / old * 100 if up else (old - new) / old * 100
    word, noun = ("<went up|rose>", "increase") if up else ("<went down|fell|dropped>", "decrease")
    T = cap(thing)
    prog = pick(rng, [f"answer round(({n} - {o}) / {o} * 100, 1)" if up else f"answer round(({o} - {n}) / {o} * 100, 1)",
                      f"let old = {o}\nlet new = {n}\nanswer round(({'new - old' if up else 'old - new'}) / old * 100, 1)"])
    R = r1(v)
    ab = about(v, 1)

    def diff(r2):
        d = abs(new - old)
        return Problem(
            ask=one(r2, "And by how much in money?", "How much is that difference in money?", f"How much {'more' if up else 'less'} is that?",
                    "<And|What's> the difference in money?"),
            program=f"answer {n} - {o}" if up else f"answer {o} - {n}", expect=vnum(d),
            say=says(r2, f"It costs {cash(d, c)} {'more' if up else 'less'}.", f"That's {cash(d, c)} {'more' if up else 'less'} than before.",
                     f"The difference is {cash(d, c)}."))

    def again(r2):
        q = pct(r2, [3, 5, 8, 10, 12, 15])
        verb = "rose" if up else "fell"
        t = new * (1 + pf(q)) if up else new * (1 - pf(q))
        return Problem(
            ask=one(r2, f"And if it {verb} another {q}% from there?", f"What would it cost after a further {q}% {'rise' if up else 'drop'}?",
                    f"<And|What> if it {'goes up' if up else 'goes down'} {q}% more?"),
            program=f"answer round({n} * ({'1 + ' if up else '1 - '}{q}%), 2)", expect=rnd(t),
            say=says(r2, f"Then it would cost {about(t)}{cash(t, c)}.", f"That would make it {about(t)}{cash(t, c)}.",
                     f"<It'd be|It would be> {about(t)}{cash(t, c)}."))

    ask = pose(rng, [f"{T} used to cost {O}", f"<Now it costs|It now costs|Now it's> {N}"],
               [f"What's the percentage {noun}?", f"By <how many percent|what percent|what percentage> did it {'go up' if up else 'go down'}?",
                f"<What|How big> is the {noun} in percent?"],
               [f"The price of {thing} {word} from {O} to {N}. By <how many percent|what percent|what percentage>?",
                f"{T} {word} from {O} to {N}. What percent {noun} is that?",
                f"If {thing} {word} from {O} to {N}, <what's the percentage {noun}|by how many percent did it change>?",
                f"<Work out|Calculate|Can you work out> the percentage {noun} from {O} to {N}<.|, please.>",
                f"What's the percent change from {O} to {N}?"], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=R,
        say=says(rng, f"It {word} by {ab}{R}%.", f"That's {an(R)} {R}% {noun}<| rounded>." if not ab else f"That's about {an(R)} {R}% {noun}.",
                 f"<The {noun} is|It's {an(noun)} {noun} of> {ab}{R}%.", f"{ab}{R}%<| {'more' if up else 'less'} than before>."),
        follow=[diff, again],
    )


# ------------------------------------------------------------------------------------------------- change from a note

_SMALL = [("a sandwich", 3, 9), ("a coffee", 2, 5.5), ("a magazine", 3, 9), ("a bottle of water", 0.9, 2.5), ("a bag of apples", 2, 5),
          ("a birthday card", 2, 6), ("a box of tea", 2.5, 6), ("a bunch of flowers", 6, 25), ("a notebook", 2, 8),
          ("a pack of batteries", 4, 12), ("a phone charger", 9, 25), ("a candle", 4, 15)]


@family("money", 2)
def change_from_note(rng):
    c = cur(rng)
    k = rng.randint(2, 4)
    picked = rng.sample(_SMALL, k)
    prices = [price(rng, lo, hi, c) for _, lo, hi in picked]
    total = sum(prices)
    notes = [n * c.scale for n in (10, 20, 50, 100)] if c is not GBP else [10, 20, 50]
    if c.sym == "kr":
        notes = [100, 200, 500, 1000]
    note = min([n for n in notes if n >= total + c.scale] or [notes[-1]])
    if note < total + c.scale:
        prices = prices[:2]
        total = sum(prices)
        picked = picked[:2]
        note = min(n for n in notes if n >= total + 1)
    ch = note - total
    names = [f"{w} for {cash(p, c)}" for (w, _, _), p in zip(picked, prices)]
    lst = ", ".join(names[:-1]) + " and " + names[-1]
    terms = " + ".join(amt(p) for p in prices)
    NT = cash(note, c)
    prog = pick(rng, [f"answer {note} - ({terms})", f"let total = {terms}\nanswer {note} - total",
                      f"let paid = {note}\nlet total = {terms}\nanswer paid - total"])

    def altogether(r2):
        return Problem(
            ask=one(r2, "How much was it altogether?", "And what did it all cost?", "<What|How much> did I spend<| in total>?",
                    "What was the total, before the change?"),
            program=f"answer {terms}", expect=vnum(total),
            say=says(r2, f"It all came to {cash(total, c)}.", f"The total was {cash(total, c)}.", f"You spent {cash(total, c)}<| in all>."))

    def bigger(r2):
        n2 = pick(r2, [n for n in notes if n > note] or [note * 2])
        return Problem(
            ask=one(r2, f"And if I paid with {cash(n2, c)}?", f"What about from {cash(n2, c)}?", f"<And|What> if I <hand over|use> {cash(n2, c)} instead?"),
            program=f"answer {n2} - ({terms})", expect=vnum(n2 - total),
            say=says(r2, f"Then you get {cash(n2 - total, c)} back.", f"Your change would be {cash(n2 - total, c)}.",
                     f"<From|Out of> {cash(n2, c)} it's {cash(n2 - total, c)}."))

    ask = pose(rng, [f"I <buy|get|pick up> {lst}", f"I pay with {NT}"],
               ["How much change do I get?", "What's my change?", "<How much|What> do I get back?", "How much change <should I get|is that>?"],
               [f"How much change from {NT} if I buy {lst}?", f"I'm getting {lst}. What's my change from {NT}?",
                f"If I pay for {lst} with {NT}, <how much change do I get|what do I get back>?",
                f"<Work out|Tell me> my change from {NT} for {lst}."], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=vnum(ch),
        say=says(rng, f"Your change is {cash(ch, c)}.", f"You get {cash(ch, c)} back.", f"<That's|It's> {cash(ch, c)} in change.",
                 f"{cash(ch, c)}<.|, from {NT}.>", f"The change from {NT} is {cash(ch, c)}.",
                 f"You should get {cash(ch, c)} back.", f"So {cash(ch, c)} comes back to you.", f"It is {cash(ch, c)} in change."),
        follow=[altogether, bigger], keep=["change"],
    )


# ------------------------------------------------------------------------------------------------- unit price

# (product, pack word, unit as written, size pairs, basis in the unit, label, price per basis in dollars)
_PACKS = [
    ("coffee", "bag", "g", [(250, 500), (250, 1000), (500, 1000), (200, 750)], 100, "per 100 g", (1.2, 3.5)),
    ("rice", "bag", "kg", [(1, 5), (2, 5), (1, 2), (1, 10)], 1, "per kg", (1.5, 5)),
    ("orange juice", "carton", "L", [(1, 2), (1, 1.5), (0.5, 2)], 1, "per litre", (1.2, 4)),
    ("olive oil", "bottle", "L", [(0.5, 1), (0.75, 3), (1, 5)], 1, "per litre", (6, 16)),
    ("cat food", "pack", "g", [(400, 1200), (800, 3000), (85, 400)], 100, "per 100 g", (0.3, 1.2)),
    ("washing powder", "box", "kg", [(1, 3), (2, 5), (1.5, 4.5)], 1, "per kg", (2, 7)),
]


@family("money", 2)
def unit_price(rng):
    c = cur(rng)
    while True:
        prod, pack, unit, sizes, basis, label, (ulo, uhi) = pick(rng, _PACKS)
        s1, s2 = pick(rng, sizes)
        s1, s2 = F(str(s1)), F(str(s2))
        u = F(rng.randint(round(ulo * 100), round(uhi * 100)), 100) * c.scale
        p1 = dec(s1 / basis * u * F(rng.randint(90, 135), 100), 2) - F(1, 100)
        p2 = dec(s2 / basis * u * F(rng.randint(80, 115), 100), 2) - F(1, 100)
        q1, q2 = dec(p1 / s1 * basis, 2), dec(p2 / s2 * basis, 2)
        if p1 > 0 and p2 > 0 and abs(q1 - q2) >= F(2, 100) * c.scale:
            break
    sz = lambda s: f"{vnum(s)} {unit}"
    small, large = f"small_{pack}", f"large_{pack}"
    mul = " * 100" if basis == 100 else ""
    a1, a2 = amt(p1), amt(p2)
    prog = (f"let small = {a1} / {vnum(s1)}{mul}\nlet large = {a2} / {vnum(s2)}{mul}\n"
            f"answer ({small}: round(small, 2), {large}: round(large, 2))")
    best, bs, br, wr = ("small", s1, q1, q2) if q1 < q2 else ("large", s2, q2, q1)
    P1, P2 = cash(p1, c), cash(p2, c)

    def cheaper(r2_):
        d = abs(p1 / s1 - p2 / s2) * basis
        diff = (f"small - large" if q1 > q2 else "large - small")
        return Problem(
            ask=one(r2_, f"How much cheaper {label} is it?", f"And what's the difference {label}?", f"<By how much|How much> {label} does the better one save?",
                    f"<What is|What's> the gap between them {label}?", f"And how big is the saving {label}?"),
            program=f"let small = {a1} / {vnum(s1)}{mul}\nlet large = {a2} / {vnum(s2)}{mul}\nanswer round({diff}, 2)",
            expect=rnd(d),
            say=says(r2_, f"It's {about(d)}{cash(d, c)} {label} cheaper.", f"The difference is {about(d)}{cash(d, c)} {label}.",
                     f"<You save|That saves> {about(d)}{cash(d, c)} {label}."))

    def several(r2_):
        k = r2_.randint(2, 6)
        v = k * p1
        return Problem(
            ask=one(r2_, f"How much would {k} of the {sz(s1)} {pack}s cost?", f"And {k} small {pack}s?", f"<What|How much> do {k} of the small {pack}s come to?",
                    f"If I buy {k} of the small {pack}s, what do I pay?", f"<And|OK, and> the price of {k} small {pack}s?"),
            program=f"answer {k} * {a1}", expect=vnum(v),
            say=says(r2_, f"{k} small {pack}s cost {cash(v, c)}.", f"That's {cash(v, c)} for {k}.", f"<They|{k} of them> come to {cash(v, c)}."))

    shop = pick(rng, ["the shop", "the supermarket", "my local shop", "the market"])
    ask = pose(rng, [f"<At {shop}, {prod}|{cap(prod)}> comes in {an(sz(s1))} {sz(s1)} {pack} for {P1} <or|and> {an(sz(s2))} {sz(s2)} {pack} for {P2}",
                     f"<The|{cap(an(sz(s1)))}> {sz(s1)} {pack} of {prod} <costs|is> {P1}<,| and> the {sz(s2)} {pack} <costs|is> {P2}"][rng.random() < 0.5:][:1],
               [f"Which is cheaper {label}?", f"Which is the better deal {label}?", f"What does each cost {label}?",
                f"How do they compare {label}?", f"Which one gives me more for my money, {label}?",
                f"<What's|What is> the price {label} of each?", f"Is the small or the large {pack} cheaper {label}?"],
               [f"Which {pack} of {prod} is the better deal {label}: {sz(s1)} for {P1} or {sz(s2)} for {P2}?",
                f"Compare the price {label} of {prod}: {sz(s1)} costs {P1} and {sz(s2)} costs {P2}.",
                f"If {sz(s1)} of {prod} costs {P1} and {sz(s2)} costs {P2}, which is cheaper {label}?",
                f"<Work out|Give me|Tell me> the price {label} for {prod} at {P1} for {sz(s1)} and {P2} for {sz(s2)}.",
                f"{sz(s1)} of {prod} for {P1}, or {sz(s2)} for {P2}: <which is cheaper|which is the better buy> {label}?",
                f"<I can|We can> get {prod} as {sz(s1)} for {P1} or as {sz(s2)} for {P2}. <Which is cheaper|What does each come to> {label}?",
                f"How much is {prod} {label} if {sz(s1)} costs {P1}, and how much if {sz(s2)} costs {P2}?"], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=f"({small}: {vnum(q1)}, {large}: {vnum(q2)})",
        say=says(rng, f"The {sz(bs)} {pack} is cheaper: {cash(br, c)} {label} against {cash(wr, c)}.",
                 f"The {best} {pack} is the better deal, at {cash(br, c)} {label} instead of {cash(wr, c)}.",
                 f"<Go for|Buy> the {best} {pack}: {cash(br, c)} {label}, against {cash(wr, c)} for the other.",
                 f"{cash(br, c)} {label} for the {best} {pack}, {cash(wr, c)} for the other, so the {best} one wins.",
                 f"The small {pack} works out to {cash(q1, c)} {label} and the large one to {cash(q2, c)}.",
                 f"It is {cash(q1, c)} {label} for the small {pack} and {cash(q2, c)} for the large.",
                 f"So the {best} {pack} wins: {cash(br, c)} {label}, not {cash(wr, c)}."),
        follow=[cheaper, several],
    )


# ------------------------------------------------------------------------------------------------- shopping list

_LIST = [("loaf of bread", "loaves of bread", 1.8, 4.5), ("carton of milk", "cartons of milk", 0.9, 2.2),
         ("bag of apples", "bags of apples", 2, 5), ("bottle of olive oil", "bottles of olive oil", 4, 12),
         ("pack of pasta", "packs of pasta", 0.9, 2.8), ("jar of honey", "jars of honey", 3.5, 9),
         ("block of cheese", "blocks of cheese", 3, 8), ("notebook", "notebooks", 1.5, 6), ("pen", "pens", 0.8, 3.5),
         ("mug", "mugs", 4, 15), ("candle", "candles", 3, 12), ("T-shirt", "T-shirts", 8, 25), ("box of tea", "boxes of tea", 2.5, 6),
         ("bunch of bananas", "bunches of bananas", 1.2, 3), ("avocado", "avocados", 0.8, 2.5), ("egg carton", "egg cartons", 2, 5),
         ("bottle of wine", "bottles of wine", 6, 25), ("tin of tomatoes", "tins of tomatoes", 0.6, 2), ("onion", "onions", 0.3, 0.9)]


@family("money", 3)
def shopping_list(rng):
    c = cur(rng)
    k = rng.randint(2, 4)
    rows = []
    for one_, many, lo, hi in rng.sample(_LIST, k):
        q = rng.choices([1, 2, 3, 4, 5, 6, 8, 10, 12], [4, 5, 4, 3, 2, 2, 1, 1, 1])[0]
        rows.append((q, one_ if q == 1 else many, price(rng, lo, hi, c)))
    each = pick(rng, ["each", "apiece", "each"])
    parts = [f"{an(w)} {w} at {cash(p, c)}" if q == 1 else f"{q} {w} at {cash(p, c)} {each}" for q, w, p in rows]
    lst = ", ".join(parts[:-1]) + " and " + parts[-1]
    terms = [amt(p) if q == 1 else f"{q} * {amt(p)}" for q, w, p in rows]
    expr = " + ".join(terms)
    total = sum(q * p for q, w, p in rows)
    prog = pick(rng, [f"answer {expr}", f"answer sum([{', '.join(terms)}])"])
    TT = cash(total, c)

    def off(r2):
        d = pct(r2, [5, 10, 15, 20])
        v = total * (1 - pf(d))
        return Problem(
            ask=one(r2, f"And with {d}% off the whole lot?", f"I have {an(d)} {d}% off coupon for everything. What's the total then?",
                    f"<What|How much> is it with {d}% off<| everything>?", f"<And|What> if I get {d}% off the total?"),
            program=f"let total = {expr}\nanswer round(total * (1 - {d}%), 2)", expect=rnd(v),
            say=says(r2, f"With {d}% off it's {about(v)}{cash(v, c)}.", f"That brings it to {about(v)}{cash(v, c)}.",
                     f"<You'd pay|Then it's> {about(v)}{cash(v, c)}."))

    def enough(r2):
        b = max(1, int(total) + r2.randint(-8, 12) * c.scale)
        ok = total <= b
        return Problem(
            ask=one(r2, f"I have {cash(b, c)} on me. Is that enough?", f"Will {cash(b, c)} cover it?", f"<Is|Would> {cash(b, c)} <be |>enough?"),
            program=f"answer {expr} <= {b}", expect="true" if ok else "false",
            say=says(r2, f"Yes, {cash(b, c)} is enough." if ok else f"No, {cash(b, c)} isn't enough.",
                     "Yes, that covers it." if ok else "No, you'd be short.",
                     f"<Yes|Yep>, the total is under {cash(b, c)}." if ok else f"No, the total is over {cash(b, c)}."))

    def without(r2):
        i = r2.randrange(k)
        q, w, p = rows[i]
        rest = total - q * p
        rt = [t for j, t in enumerate(terms) if j != i]
        wname = w if q == 1 else w
        return Problem(
            ask=one(r2, f"And without the {wname}?", f"What if I leave out the {wname}?", f"<How much|What> is it if I skip the {wname}?"),
            program=f"answer {' + '.join(rt)}", expect=vnum(rest),
            say=says(r2, f"Without the {wname} it's {cash(rest, c)}.", f"Then it comes to {cash(rest, c)}.", f"<That's|You'd pay> {cash(rest, c)}."))

    ask = pose(rng, [f"I'm buying {lst}"],
               ["What's the total?", "How much is that altogether?", "What does it all come to?", "How much do I pay<| in total>?",
                "What will it cost me?"],
               [f"How much do {lst} come to?", f"Add this up for me: {lst}.", f"<What's|What is> the total for {lst}?",
                f"If I buy {lst}, <what's the total|how much do I pay|what does it come to>?",
                f"<Can|Could> you add up {lst}?"])
    return Problem(
        ask=ask, program=prog, expect=vnum(total),
        say=says(rng, f"That comes to {TT}.", f"The total is {TT}.", f"It adds up to {TT}.", f"<You pay|You'll pay> {TT}<| in all| altogether>.",
                 f"{TT} <altogether|in total|all in>.", f"It is {TT} for all of it.", f"So you need {TT}."),
        follow=[off, enough, without] if k > 2 else [off, enough],
    )


# ------------------------------------------------------------------------------------------------- hourly pay

def _rate(rng, c):
    return price(rng, 11, 48, c) if c.sym != "kr" else F(rng.randint(130, 420)) + pick(rng, [0, 0, F(1, 2)])


@family("money", 3)
def hourly_pay(rng):
    c = cur(rng)
    r = _rate(rng, c)
    R = cash(r, c)
    who = people(rng, 1)[0]
    mode = rng.choices(["simple", "shifts", "overtime"], [3, 2, 3])[0]
    clar = None
    hr = pick(rng, ["an hour", "per hour", "an hour"])
    if mode == "simple":
        h = F(rng.randint(8, 60) * 2 + pick(rng, [0, 0, 1]), 2)
        H = vnum(h)

        def week(rate):  # (pay, the lets before it, the expression)
            return rate * h, "", f"{amt(rate)} * {H}"
        ask = pose(rng, [f"I <earn|make|get paid> {R} {hr}", f"I worked {H} hours this week"],
                   ["How much did I make?", "What did I earn<| this week>?", "How much is that<| for the week>?", "What's my pay<| for the week>?"],
                   [f"How much is {H} hours of work at {R} {hr}?", f"At {R} {hr}, what do I get for {H} hours?",
                    f"If I earn {R} {hr} and work {H} hours, <how much do I make|what's my pay>?",
                    f"<Work out|Calculate> my pay for {H} hours at {R} {hr}."])
        clar = (spin(rng, f"I worked {H} hours this week. <How much did I make|What did I earn>?"),
                spin(rng, "<What's your hourly rate|How much do you earn an hour|What are you paid per hour>?"), spin(rng, f"<{R} an hour.|{R}.|{R} per hour.>"))
        lead = "You made"
    elif mode == "shifts":
        k, h = rng.randint(2, 7), F(str(pick(rng, [4, 5, 6, 7, 7.5, 8, 9, 10, 12])))
        H = vnum(h)

        def week(rate):
            return rate * k * h, f"let hours = {k} * {H}\n", f"hours * {amt(rate)}"
        ask = pose(rng, [f"{who} works {k} shifts of {H} hours<| this week>", f"{who} <is paid|earns|gets> {R} {hr}"],
                   [f"What does {who} earn?", f"How much does {who} make<| for them>?", f"<What's|What is> {who}'s pay?"],
                   [f"How much does {who} make for {k} shifts of {H} hours each, paid {R} {hr}?",
                    f"If {who} works {k} shifts of {H} hours at {R} {hr}, <what does {who} earn|how much is that>?",
                    f"{who} <did|worked> {k} {H}-hour shifts at {R} {hr}. <How much is that|What did {who} earn>?"])
        lead = f"{who} earns"
    else:
        T = F(str(pick(rng, [40, 40, 38, 37.5, 35])))
        m = F(str(pick(rng, [1.5, 1.5, 2, 1.25])))
        h = T + F(rng.randint(1, 30), 2)
        Tv, H, M = vnum(T), vnum(h), vnum(m)

        def week(rate):
            return (T * rate + (h - T) * rate * m, f"let rate = {amt(rate)}\nlet hours = {H}\n",
                    f"{Tv} * rate + (hours - {Tv}) * rate * {M}")
        ask = pose(rng, [f"{who} is paid {R} {hr} for the first {Tv} hours a week", f"<Every|Each> hour over that pays {M} times the rate",
                         f"<This week|Last week> {who} worked {H} hours"],
                   ["What's the week's pay?", f"How much does {who} <earn|get> for the week?", f"What did {who} make<| that week>?"],
                   [f"{who} is paid {R} {hr} for the first {Tv} hours a week and {M} times that for every hour over. How much for {an(H)} {H}-hour week?",
                    f"Overtime is paid at {M} times the normal rate after {Tv} hours. {who} earns {R} {hr} and worked {H} hours. What's the week's pay?",
                    f"If {who} earns {R} {hr}, with {M} times that for hours past {Tv}, what does {an(H)} {H}-hour week pay?"],
                   shuffle=False)
        lead = f"{who} gets"
    v, lets, expr = week(r)
    V = cash(v, c)

    def raise_(r2):
        r3 = r + pick(r2, [F(1, 2), 1, F(3, 2), 2, F(5, 2), 3]) * c.scale
        v3, lets3, expr3 = week(r3)
        return Problem(
            ask=one(r2, f"And at {cash(r3, c)} an hour?", f"What if the rate goes up to {cash(r3, c)}?", f"<How much|What> would it be at {cash(r3, c)} {hr}?"),
            program=f"{lets3}answer round({expr3}, 2)", expect=rnd(v3),
            say=says(r2, f"Then it's {cash(v3, c)}.", f"At {cash(r3, c)} an hour that comes to {cash(v3, c)}.", f"<That would be|It'd be> {cash(v3, c)}."))

    def weeks(r2):
        w = r2.randint(2, 8)

        def taxed(r3):
            t = pct(r3, [10, 15, 20, 22, 25, 30])
            x = w * v * (1 - pf(t))
            return Problem(
                ask=one(r3, f"And after {t}% tax?", f"How much is left after {t}% <tax|goes in tax>?", f"<What|How much> is that once {t}% tax comes off?"),
                program=f"{lets}let week = {expr}\nanswer round({w} * week * (1 - {t}%), 2)", expect=rnd(x),
                say=says(r3, f"After tax that's {about(x)}{cash(x, c)}.", f"<You keep|That leaves> {about(x)}{cash(x, c)}."))
        return Problem(
            ask=one(r2, f"And over {w} weeks like that?", f"What's that for {w} weeks?", f"<How much|What> <is that|would that be> over {w} weeks?"),
            program=f"{lets}let week = {expr}\nanswer round({w} * week, 2)", expect=rnd(w * v),
            say=says(r2, f"Over {w} weeks that's {cash(w * v, c)}.", f"{cash(w * v, c)} for {w} weeks.", f"<That adds up to|It comes to> {cash(w * v, c)}."),
            follow=[taxed])

    return Problem(
        ask=ask, program=f"{lets}answer round({expr}, 2)", expect=rnd(v),
        say=says(rng, f"{lead} {V}.", f"That comes to {V}.", f"<The pay is|The week's pay is> {V}.", f"<That's|It's> {V} for the week.",
                 f"{V}<| before tax>.", f"The total for the week is {V}.", f"So that is {V} before tax.",
                 f"It comes to {V} for {'the' if mode != 'shifts' else 'all'} {'week' if mode != 'shifts' else 'the shifts'}."),
        follow=[raise_, weeks], clarify=clar,
    )


# ------------------------------------------------------------------------------------------------- monthly and yearly

_REGULAR = [("rent", 500, 2400), ("phone plan", 10, 60), ("gym membership", 20, 90), ("streaming subscription", 6, 23),
            ("car insurance", 40, 180), ("internet bill", 25, 80), ("childcare", 300, 1500), ("parking permit", 30, 200)]


@family("money", 2)
def monthly_yearly(rng):
    c = cur(rng)
    thing, lo, hi = pick(rng, _REGULAR)
    I, my, me = teller(rng)
    if rng.random() < 0.6:
        m = price(rng, lo, hi, c)
        y = m * 12
        M = cash(m, c)

        def week(r2):
            w = m * 12 / 52
            return Problem(
                ask=one(r2, "And per week?", "What's that a week?", "<How much|What> is it <per|a> week?"),
                program=f"answer round({amt(m)} * 12 / 52, 2)", expect=rnd(w),
                say=says(r2, f"That's {about(w)}{cash(w, c)} a week.", f"{cap(about(w))}{cash(w, c)} per week.", f"<It works out to|It's> {about(w)}{cash(w, c)} weekly."))

        def rise(r2):
            q = pct(r2, [2, 3, 4, 5, 6, 8, 10])
            v = m * 12 * (1 + pf(q))
            return Problem(
                ask=one(r2, f"And if it goes up by {q}%, what's the year then?", f"What would a year cost after {an(q)} {q}% rise?",
                        f"<And|What> if the price rises {q}%?"),
                program=f"answer round({amt(m)} * 12 * (1 + {q}%), 2)", expect=rnd(v),
                say=says(r2, f"Then it's {about(v)}{cash(v, c)} a year.", f"A year would cost {about(v)}{cash(v, c)}.", f"<That makes it|It'd be> {about(v)}{cash(v, c)} a year."))

        ask = pose(rng, [f"{cap(my)} {thing} is {M} a month"],
                   ["How much is that a year?", "What's that per year?", "<What|How much> does it cost <over|in> a year?", "What's the yearly total?"],
                   [f"{cap(I)} pay {M} a month for {my} {thing}. What's that per year?",
                    f"Over a year, what does {my} {thing} at {M} a month cost?",
                    f"If {my} {thing} costs {M} a month, <how much is that a year|what's the yearly cost>?",
                    f"<Work out|Tell me> the yearly cost of {an(thing)} {thing} at {M} a month."])
        return Problem(
            ask=ask,
            program=pick(rng, [f"answer {amt(m)} * 12", f"let monthly = {amt(m)}\nanswer monthly * 12"]), expect=vnum(y),
            say=says(rng, f"That's {cash(y, c)} a year.", f"Your {thing} costs {cash(y, c)} per year.",
                     f"<Over|In> a year it comes to {cash(y, c)}.", f"{cash(y, c)} <a year|per year|annually>."),
            follow=[week, rise],
        )
    y = price(rng, lo * 12, hi * 12, c)
    m = y / 12
    Y = cash(y, c)

    def wk(r2):
        w = y / 52
        return Problem(
            ask=one(r2, "And per week?", "What's that a week?", "<How much|What> is it <per|a> week?"),
            program=f"answer round({amt(y)} / 52, 2)", expect=rnd(w),
            say=says(r2, f"That's {about(w)}{cash(w, c)} a week.", f"<It works out to|It's> {about(w)}{cash(w, c)} weekly."))

    def day(r2):
        w = y / 365
        return Problem(
            ask=one(r2, "And per day?", "What's that a day?", "<How much|What> is it <per|a> day<|, over 365 days>?"),
            program=f"answer round({amt(y)} / 365, 2)", expect=rnd(w),
            say=says(r2, f"That's {about(w)}{cash(w, c)} a day.", f"<It works out to|It's> {about(w)}{cash(w, c)} daily."))

    ask = pose(rng, [f"{cap(my)} {thing} costs {Y} a year"],
               ["How much is that per month?", "What's that a month?", "<What|How much> is it <per|a> month?", "What's the monthly cost?"],
               [f"{cap(I)} pay {Y} a year for {my} {thing}. What's that a month?",
                f"If {my} {thing} is {Y} a year, <what's that a month|how much is it monthly>?",
                f"<Work out|Tell me> the monthly cost of {an(thing)} {thing} at {Y} a year."])
    return Problem(
        ask=ask, program=pick(rng, [f"answer round({amt(y)} / 12, 2)", f"let yearly = {amt(y)}\nanswer round(yearly / 12, 2)"]), expect=rnd(m),
        say=says(rng, f"That's {about(m)}{cash(m, c)} a month.", f"It works out to {about(m)}{cash(m, c)} per month.",
                 f"<Per|Each> month <it's|that's> {about(m)}{cash(m, c)}.", f"{cap(about(m))}{cash(m, c)} monthly."),
        follow=[wk, day],
    )


# ------------------------------------------------------------------------------------------------- saving for a goal

_GOALS = [("new bike", 300, 1500), ("holiday", 800, 4000), ("laptop", 500, 2500), ("deposit on a flat", 3000, 15000),
          ("used car", 2500, 9000), ("wedding", 4000, 20000), ("new phone", 400, 1300), ("sofa", 500, 2000)]


@family("money", 3)
def saving_goal(rng):
    c = cur(rng)
    thing, lo, hi = pick(rng, _GOALS)
    goal = F(rng.randint(lo // 10, hi // 10) * 10 * c.scale)
    has = F(rng.randint(0, int(goal) // 2 // (10 * c.scale)) * 10 * c.scale) if rng.random() < 0.75 else F(0)
    per = F(pick(rng, [25, 40, 50, 60, 75, 80, 100, 120, 150, 200, 250, 300, 400, 500]) * c.scale)
    while (goal - has) / per > 60:
        per *= 2
    need = goal - has
    months = -(-need // per)
    g, h, p = amt(goal), amt(has), amt(per)
    G, PER = cash(goal, c), cash(per, c)
    if has:
        prog = pick(rng, [f"answer ceiling(({g} - {h}) / {p})", f"let still = {g} - {h}\nanswer ceiling(still / {p})"])
        have = f"<I have|I've got> {cash(has, c)} <already|saved so far>"
        rest = f"({g} - {h})"
    else:
        prog = f"answer ceiling({g} / {p})"
        have = "I'm starting from <nothing|zero>"
        rest = g

    def other(r2):
        p2 = per + pick(r2, [-50, -25, 25, 50, 100, 150]) * c.scale
        if p2 <= 0:
            p2 = per * 2
        m2 = -(-need // p2)
        return Problem(
            ask=one(r2, f"And at {cash(p2, c)} a month?", f"What if I save {cash(p2, c)} a month instead?", f"<How long|How many months> at {cash(p2, c)} a month?"),
            program=f"answer ceiling({rest} / {amt(p2)})", expect=str(m2),
            say=says(r2, f"Then it takes {plural(m2, 'month')}.", f"At {cash(p2, c)} a month it's {plural(m2, 'month')}.", f"<That's|You'd need> {plural(m2, 'month')}."))

    def by(r2):
        n = pick(r2, [6, 9, 10, 12, 18, 24, 36])
        v = need / n
        return Problem(
            ask=one(r2, f"How much a month to get there in {n} months?", f"And to reach it in {n} months?", f"<What|How much> would I need to save each month to do it in {n} months?"),
            program=f"answer round({rest} / {n}, 2)", expect=rnd(v),
            say=says(r2, f"You'd need {about(v)}{cash(v, c)} a month.", f"That's {about(v)}{cash(v, c)} a month.", f"<Save|Put away> {about(v)}{cash(v, c)} <a|each> month."))

    def left(r2):
        def last(r3):
            short = months * per - need
            return Problem(
                ask=one(r3, "And how much over the goal will I be after the last month?", "By how much do I overshoot in the last month?",
                        "<How much|What> extra will I have at the end?"),
                program=f"let months = ceiling({rest} / {p})\nanswer months * {p} - {rest}", expect=vnum(short),
                say=says(r3, f"You'll be {cash(short, c)} over.", f"<That's|It is> {cash(short, c)} more than you need.")
                if short else ["Nothing: the last month reaches it exactly.", "None, it comes out exactly."])
        return Problem(
            ask=one(r2, "How much do I still need to save?", "<And|So> how much is left to save?", "<What|How much> is still missing?"),
            program=f"answer {g} - {h}", expect=vnum(need),
            say=says(r2, f"You still need {cash(need, c)}.", f"<That's|It is> {cash(need, c)} to go.", f"{cash(need, c)} is left to save."),
            follow=[last])

    ask = pose(rng, [f"I'm saving {G} for {an(thing)} {thing}", have, f"I can put away {PER} a month"],
               ["How many months will it take?", "How long until I have it?", "<How many months|How long> <do I need|will that take>?",
                "When will I get there, in months?"],
               [f"I want {G} for {an(thing)} {thing}. {have}, and I save {PER} a month. How long until I have it?",
                f"<How many months|How long> will it take to save {G} for {an(thing)} {thing} at {PER} a month? {have}.",
                f"Saving {PER} a month, how many months until I have {G} for {an(thing)} {thing}? {have}."],
               shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=str(months),
        say=says(rng, f"It takes {plural(months, 'month')}.", f"You'll get there in {plural(months, 'month')}.",
                 f"<That's|You need> {plural(months, 'month')}.", f"After {plural(months, 'month')} you'll have it.",
                 f"{cap(plural(months, 'month'))}<| of saving>.", f"It will take {plural(months, 'month')} to get there.",
                 f"So you need to save for {plural(months, 'month')}.", f"You will have it in {plural(months, 'month')}."),
        follow=[other, by, left] if has else [other, by], keep=["month"],
        clarify=(spin(rng, f"I want {G} for {an(thing)} {thing}. {have}. How many months will it take?"),
                 spin(rng, "<How much can you save each month|How much do you put away a month|What can you save per month>?"),
                 spin(rng, f"<{PER} a month.|{PER}.|About {PER} a month.>")) if has else None,
    )


# ------------------------------------------------------------------------------------------------- interest

@family("money", 3)
def interest(rng):
    c = cur(rng)
    P = F(rng.randint(5, 500) * 100 * c.scale) if rng.random() < 0.7 else F(rng.randint(10, 400) * 50 * c.scale)
    r = pct(rng, [1.5, 2, 2.25, 2.5, 3, 3.25, 3.5, 4, 4.5, 5, 5.5, 6, 7])
    Pa, PP = amt(P), cash(P, c)
    yr = pick(rng, ["a year", "per year", "a year"])
    if rng.random() < 0.4:
        t = rng.randint(1, 10)
        v = P * pf(r) * t
        Y = plural(t, "year")

        def total(r2):
            b = P * (1 + pf(r) * t)
            return Problem(
                ask=one(r2, "And what's the balance at the end?", "So how much is there in total by then?", "<What|How much> is the total with the interest?"),
                program=f"answer round({Pa} * (1 + {r}% * {t}), 2)", expect=rnd(b),
                say=says(r2, f"The balance is {cash(b, c)}.", f"There's {cash(b, c)} in total.", f"<It comes to|That makes> {cash(b, c)}."))

        def yrs(r2):
            t2 = pick(r2, [k for k in range(1, 16) if k != t])
            v2 = P * pf(r) * t2
            return Problem(
                ask=one(r2, f"And over {plural(t2, 'year')}?", f"What about {plural(t2, 'year')}?", f"<And|How much> after {plural(t2, 'year')}?"),
                program=f"answer round({Pa} * {r}% * {t2}, 2)", expect=rnd(v2),
                say=says(r2, f"Over {plural(t2, 'year')} the interest is {cash(v2, c)}.", f"<That's|It's> {cash(v2, c)} of interest."))

        ask = pose(rng, [f"I <lend|lent> {PP} at {r}% simple interest {yr}", f"The loan runs for {Y}"],
                   ["How much interest is that?", "How much interest <do I earn|does it earn>?", "What's the interest at the end?"],
                   [f"What's the simple interest on {PP} at {r}% {yr} for {Y}?",
                    f"I lend {PP} at {r}% simple interest {yr}. How much interest after {Y}?",
                    f"How much simple interest does {PP} earn in {Y} at {r}% {yr}?",
                    f"If {PP} earns {r}% simple interest {yr}, <how much interest is that after {Y}|what's the interest over {Y}>?"])
        return Problem(
            ask=ask,
            program=pick(rng, [f"answer round({Pa} * {r}% * {t}, 2)", f"let principal = {Pa}\nanswer round(principal * {r}% * {t}, 2)"]),
            expect=rnd(v),
            say=says(rng, f"The interest is {cash(v, c)}.", f"It earns {cash(v, c)} in interest.", f"<That's|You get> {cash(v, c)} of interest.",
                     f"Over {Y}, {cash(v, c)}."),
            follow=[total, yrs], keep=["simple"],
        )
    t = rng.randint(2, 30)
    v = P * (1 + pf(r)) ** t

    def earned(r2):
        i = v - P
        return Problem(
            ask=one(r2, "How much of that is interest?", "And how much interest is that?", "<What|How much> did the interest add?"),
            program=f"answer round({Pa} * (1 + {r}%)^{t} - {Pa}, 2)", expect=rnd(i),
            say=says(r2, f"The interest is {cash(i, c)}.", f"{cash(i, c)} of it is interest.", f"<It earned|That's> {cash(i, c)} of interest."))

    def yrs(r2):
        t2 = pick(r2, [k for k in (5, 10, 15, 20, 25, 30, 40) if k != t])
        v2 = P * (1 + pf(r)) ** t2

        def gain(r3):
            i = v2 - P
            return Problem(
                ask=one(r3, "And how much of that is interest?", "How much interest is that?", "<What|How much> is the gain?"),
                program=f"answer round({Pa} * (1 + {r}%)^{t2} - {Pa}, 2)", expect=rnd(i),
                say=says(r3, f"{cash(i, c)} of it is interest.", f"The interest is {cash(i, c)}."))
        return Problem(
            ask=one(r2, f"And after {t2} years?", f"What about {t2} years?", f"<What|How much> would it be after {t2} years?"),
            program=f"answer round({Pa} * (1 + {r}%)^{t2}, 2)", expect=rnd(v2),
            say=says(r2, f"After {t2} years there's {cash(v2, c)}.", f"<It grows to|That's> {cash(v2, c)}."),
            follow=[gain])

    ask = pose(rng, [f"I put {PP} in a savings account", f"It pays {r}% {yr}, compounded <yearly|once a year|annually>"],
               [f"How much is there after {t} years?", f"What's the balance after {t} years?", f"What will it be worth in {t} years?"],
               [f"What does {PP} grow to in {t} years at {r}% interest compounded once a year?",
                f"{PP} earns {r}% {yr}, compounded annually. What's the balance after {t} years?",
                f"If I leave {PP} at {r}% compounded yearly, <how much will I have|what will there be> after {t} years?",
                f"<Work out|Calculate> {PP} after {t} years at {r}% {yr}, compounded yearly."], shuffle=False)
    return Problem(
        ask=ask,
        program=pick(rng, [f"answer round({Pa} * (1 + {r}%)^{t}, 2)", f"let start = {Pa}\nlet rate = {r}%\nanswer round(start * (1 + rate)^{t}, 2)"]),
        expect=rnd(v),
        say=says(rng, f"After {t} years there's {cash(v, c)}.", f"It grows to {cash(v, c)}.", f"<You'll have|There will be> {cash(v, c)}.",
                 f"The balance is {cash(v, c)}<| after {t} years>."),
        follow=[earned, yrs], keep=["compound"],
        clarify=(spin(rng, f"I put {PP} in a savings account, compounded yearly. How much is there after {t} years?"),
                 spin(rng, "<What's the interest rate|What rate does it pay|What's the yearly rate>?"), spin(rng, f"<{r}% a year.|{r}%.>")),
    )


# ------------------------------------------------------------------------------------------------- markup and margin

_STOCK = [("mugs", 2, 8), ("T-shirts", 4, 14), ("phone cases", 1.5, 7), ("candles", 2, 9), ("bags of coffee", 4, 11),
          ("house plants", 3, 15), ("notebooks", 1, 5), ("bike lights", 5, 18), ("scarves", 6, 20)]


@family("money", 2)
def markup_margin(rng):
    c = cur(rng)
    items, lo, hi = pick(rng, _STOCK)
    cost = price(rng, lo, hi, c)
    ca, CA = amt(cost), cash(cost, c)
    if rng.random() < 0.5:
        m = pct(rng, [20, 25, 30, 40, 50, 60, 75, 80, 100, 120, 150])
        s = cost * (1 + pf(m))

        def profit(r2):
            n = r2.randint(10, 400)
            v = n * cost * pf(m)
            return Problem(
                ask=one(r2, f"And the profit if the shop sells {n}?", f"How much profit on {n} of them?", f"<What|How much> does it make on {n}?"),
                program=f"let profit = {ca} * {m}%\nanswer round({n} * profit, 2)", expect=rnd(v),
                say=says(r2, f"The profit on {n} is {cash(v, c)}.", f"That's {cash(v, c)} profit.", f"<It makes|The shop makes> {cash(v, c)}."))

        ask = pose(rng, [f"A shop buys {items} for {CA} each", f"It marks them up {m}%"], shuffle=False,
                   qs=["What's the selling price?", "What do they sell for?", "<How much|What> does the shop charge for one?"],
                   extra=[f"What do {items} sell for if they cost the shop {CA} and the markup is {m}%?",
                    f"If {items} cost {CA} and the markup is {m}%, <what's the price|what do they sell for>?",
                    f"<Work out|Calculate> the selling price of {items} that cost {CA} with {an(m)} {m}% markup."])
        return Problem(
            ask=ask,
            program=pick(rng, [f"answer round({ca} * (1 + {m}%), 2)", f"let cost = {ca}\nanswer round(cost * (1 + {m}%), 2)"]),
            expect=rnd(s),
            say=says(rng, f"They sell for {about(s)}{cash(s, c)} each.", f"The selling price is {about(s)}{cash(s, c)}.",
                     f"<That's|It's> {about(s)}{cash(s, c)} each.", f"{CA} plus {m}% is {about(s)}{cash(s, c)}."),
            follow=[profit], keep=["markup"],
        )
    s = dec(cost * F(rng.randint(115, 300), 100), 2)
    if c.sym != "kr":
        s = F(int(s)) + pick(rng, [F(99, 100), F(1, 2), F(0)])
    else:
        s = F(int(s))
    if s <= cost:
        s = cost * 2
    sa, SA = amt(s), cash(s, c)
    v = (s - cost) / s * 100
    V = r1(v)

    def mk(r2):
        w = (s - cost) / cost * 100
        W = r1(w)
        return Problem(
            ask=one(r2, "And the markup?", "What's the markup on cost, then?", "<And|What's> the markup as a percent of cost?"),
            program=f"answer round(({sa} - {ca}) / {ca} * 100, 1)", expect=W,
            say=says(r2, f"The markup is {about(w, 1)}{W}%.", f"That's {'about ' if about(w, 1) else an(W) + ' '}{W}% markup.",
                     f"<It's|The markup comes to> {about(w, 1)}{W}%."))

    def sold(r2):
        n = r2.randint(10, 300)
        return Problem(
            ask=one(r2, f"How much profit if I sell {n}?", f"And the profit on {n} of them?", f"<What|How much> do I make on {n}?"),
            program=f"answer {n} * ({sa} - {ca})", expect=vnum(n * (s - cost)),
            say=says(r2, f"The profit on {n} is {cash(n * (s - cost), c)}.", f"That's {cash(n * (s - cost), c)} profit.", f"You make {cash(n * (s - cost), c)}."))

    ask = pose(rng, [f"I buy {items} at {CA}", f"I sell them for {SA}"],
               ["What's my profit margin?", "What margin is that?", "<What|How big> is the margin<| in percent>?"],
               [f"What's the profit margin on {items} that cost {CA} and sell for {SA}?",
                f"If I buy {items} at {CA} and sell them at {SA}, <what's my margin|what margin do I make>?",
                f"<Work out|Calculate> the margin on {items} bought for {CA} and sold for {SA}."], shuffle=False)
    return Problem(
        ask=ask,
        program=pick(rng, [f"answer round(({sa} - {ca}) / {sa} * 100, 1)", f"let profit = {sa} - {ca}\nanswer round(profit / {sa} * 100, 1)"]),
        expect=V,
        say=says(rng, f"The margin is {about(v, 1)}{V}%.", f"Your profit margin is {about(v, 1)}{V}%.", f"<That's|It's> a margin of {about(v, 1)}{V}%.",
                 f"{cap(about(v, 1))}{V}% of the price is profit.", f"It is {about(v, 1)}{V}% of the selling price.",
                 f"So you keep {about(v, 1)}{V}% of each sale."),
        follow=[mk, sold], keep=["margin"],
    )


# ------------------------------------------------------------------------------------------------- exchange rates

_NAMES = {"USD": "dollars", "EUR": "euros", "GBP": "pounds", "SEK": "Swedish kronor", "NOK": "Norwegian kroner",
          "DKK": "Danish kroner", "CHF": "Swiss francs", "CAD": "Canadian dollars"}
_CUR = {x.code: x for x in (USD, EUR, GBP, SEK, NOK, DKK, CHF, CAD)}
_PAIRS = [("USD", "EUR", 0.85, 0.95), ("EUR", "USD", 1.05, 1.18), ("GBP", "EUR", 1.12, 1.20), ("EUR", "GBP", 0.83, 0.89),
          ("EUR", "SEK", 10.9, 11.8), ("USD", "SEK", 9.5, 11), ("SEK", "EUR", 0.085, 0.093), ("EUR", "DKK", 7.44, 7.47),
          ("GBP", "USD", 1.22, 1.35), ("USD", "CAD", 1.30, 1.40), ("EUR", "CHF", 0.92, 0.98), ("NOK", "SEK", 0.95, 1.02),
          ("CHF", "EUR", 1.02, 1.09), ("EUR", "NOK", 11.3, 11.9)]


def _rate_of(rng, lo, hi) -> F:
    digits = 4 if hi < 2 else 2
    return F(rng.randint(round(lo * 10 ** digits), round(hi * 10 ** digits)), 10 ** digits)


@family("money", 3)
def convert_currency(rng):
    fc, tc, lo, hi = pick(rng, _PAIRS)
    f, t = _CUR[fc], _CUR[tc]
    rate = _rate_of(rng, lo, hi)
    a = price(rng, 20, 2000, f) if rng.random() < 0.4 else F(rng.randint(2, 200) * 10 * f.scale)
    v = a * rate
    R = vnum(rate)
    A = f"{amt(a)} {fc}"
    prog = pick(rng, [f"let got = {amt(a)} {fc} * {R} {tc}/{fc}\nanswer round(got / 1 {tc}, 2)",
                      f"let rate = {R} {tc}/{fc}\nlet got = {amt(a)} {fc} * rate\nanswer round(got / 1 {tc}, 2)"])

    def fee(r2):
        q = pct(r2, [1, 1.5, 2, 2.5, 3])
        w = v * (1 - pf(q))
        return Problem(
            ask=one(r2, f"And after {an(q)} {q}% fee?", f"The exchange takes {an(q)} {q}% fee. What do I get then?",
                    f"<What|How much> is left after {an(q)} {q}% commission?", f"<And|What> if they keep {q}% as a fee?"),
            program=f"let got = {amt(a)} {fc} * {R} {tc}/{fc} * (1 - {q}%)\nanswer round(got / 1 {tc}, 2)", expect=rnd(w),
            say=says(r2, f"After the fee you get {about(w)}{cash(w, t)}.", f"That leaves {about(w)}{cash(w, t)}.", f"<You'd get|You end up with> {about(w)}{cash(w, t)}."))

    def back(r2):
        r3 = dec(1 / rate * F(r2.randint(95, 99), 100), 4 if 1 / rate < 2 else 2)
        w = v * r3
        R3 = vnum(r3)
        return Problem(
            ask=one(r2, f"And if I change that back at {R3} {fc} per {tc}?", f"What would I get back in {fc} at {R3} {fc} per {tc}?",
                    f"<And|What> if I convert it back at {R3} {fc} <per|for each> {tc}?"),
            program=f"let got = {amt(a)} {fc} * {R} {tc}/{fc}\nlet returned = got * {R3} {fc}/{tc}\nanswer round(returned / 1 {fc}, 2)", expect=rnd(w),
            say=says(r2, f"You'd get back {about(w)}{cash(w, f)}.", f"That's {about(w)}{cash(w, f)}.", f"<Back in {fc} it's|It comes back as> {about(w)}{cash(w, f)}."))

    def more(r2):
        a2 = F(r2.randint(2, 300) * 10 * f.scale)
        w = a2 * rate
        return Problem(
            ask=one(r2, f"And {amt(a2)} {fc}?", f"What about {amt(a2)} {fc} at the same rate?", f"<And|What> if I change {amt(a2)} {fc}?"),
            program=f"let got = {amt(a2)} {fc} * {R} {tc}/{fc}\nanswer round(got / 1 {tc}, 2)", expect=rnd(w),
            say=says(r2, f"That's {about(w)}{cash(w, t)}.", f"{amt(a2)} {fc} is {about(w)}{cash(w, t)}.", f"<You get|It gives> {about(w)}{cash(w, t)}."))

    ask = pose(rng, [f"<The bank|The exchange office|My card> <gives me|gives|pays> {R} {tc} <per|for each|for every> {fc}", f"I want to change {A}"],
               [f"How much do I get in {tc}?", f"What is that in {_NAMES[tc]}?", f"<How many|How much> {_NAMES[tc]} is that?"],
               [f"How much is {A} in {tc} at {R} {tc} per {fc}?", f"Convert {A} to {_NAMES[tc]} at a rate of {R} {tc} per {fc}.",
                f"The bank gives me {R} {tc} for each {fc}. What do I get for {A}?",
                f"If the rate is {R} {tc} <per|to the> {fc}, <what is|how much is> {A} in {_NAMES[tc]}?",
                f"<Can|Could> you convert {A} to {tc} at {R} {tc} per {fc}?"])
    return Problem(
        ask=ask, program=prog, expect=rnd(v),
        say=says(rng, f"That's {about(v)}{cash(v, t)}.", f"You get {about(v)}{cash(v, t)}.", f"{A} is {about(v)}{cash(v, t)}.",
                 f"<At that rate|At {R}>, {A} <comes to|gives you> {about(v)}{cash(v, t)}.", f"It is {about(v)}{cash(v, t)}.",
                 f"So you get {about(v)}{cash(v, t)} for it.", f"In {_NAMES[tc]} that is {about(v)}{cash(v, t)}."),
        follow=[fee, back, more],
        clarify=(spin(rng, f"<How much is|What is|What's> {A} in {_NAMES[tc]}?"),
                 spin(rng, f"<What exchange rate should I use|Which rate should I use|What rate are you getting>, in {tc} per {fc}?"), spin(rng, f"<{R}.|It's {R}.|{R} {tc} per {fc}.>")),
    )


# ------------------------------------------------------------------------------------------------- unequal shares

@family("money", 2)
def unequal_shares(rng):
    c = cur(rng)
    k = rng.choices([2, 3], [3, 2])[0]
    who = people(rng, k)
    while True:
        w = [rng.randint(1, 6) for _ in range(k)]
        if len(set(w)) > 1:
            break
    mode = rng.choice(["ratio", "nights", "put"])
    if mode == "nights":
        total = price(rng, 300, 2500, c)
    elif mode == "ratio":
        total = price(rng, 40, 1500, c)
    else:
        w = [x * pick(rng, [50, 100]) * c.scale for x in w]
        total = F(sum(w)) * F(rng.randint(60, 250), 100)
        total = dec(total, 0) if rng.random() < 0.5 else dec(total, 2)
    T, TT = amt(total), cash(total, c)
    ids = [ident(n) for n in who]
    parts = " + ".join(map(str, w))
    names = names_of(who)
    ratio = ":".join(map(str, w))
    if mode == "ratio":
        thing = pick(rng, ["electricity bill", "grocery bill", "holiday rental", "garden fence", "phone bill"])
        ask = pose(rng, [f"{names} <split|share> {an(thing)} {thing} of {TT} in the ratio {ratio}"],
                   ["How much does each pay?", "What's each share?", "<How much|What> does each of them pay?"],
                   [f"How do {names} share {TT} in the ratio {ratio}?",
                    f"<Split|Divide> {TT} between {names} in the ratio {ratio}.",
                    f"If {names} split {TT} {ratio}, <what does each pay|how much is each share>?"])
    elif mode == "nights":
        stays = ", ".join(f"{n} {plural(x, 'night')}" for n, x in zip(who[:-1], w[:-1])) + f" and {who[-1]} {plural(w[-1], 'night')}"
        ask = pose(rng, [f"A cabin <cost|came to> {TT}", f"{names} split <it|the cost> by the nights they stayed: {stays}"],
                   ["What does each owe?", "How much is each share?", "<How much|What> does each of them pay?"],
                   [f"A cabin cost {TT}. {stays}, and they split the cost by nights. What does each owe?",
                    f"{names} share a cabin that cost {TT} by the nights they stayed: {stays}. How much is each share?",
                    f"If {an(TT)} {TT} cabin is shared by nights, with {stays}, <what does each pay|how much is each share>?"], shuffle=False)
    else:
        put = ", ".join(f"{n} put in {cash(x, c)}" for n, x in zip(who[:-1], w[:-1])) + f" and {who[-1]} {cash(w[-1], c)}"
        ask = pose(rng, [f"{put} to buy a market stall's stock", f"They sold it all for {TT}",
                         "They share <the money|it> in proportion to what each put in"],
                   ["How much does each get?", "What's each share?", "<What|How much> does each of them get back?"],
                   [f"{put}. The money grew to {TT}. Shared in the same proportion, what does each get?",
                    f"{put} for some stock, which sold for {TT}. Split in proportion to what each put in, <how much does each get|what's each share>?"],
                   shuffle=False)
    shares = [total * x / sum(w) for x in w]
    fields = ", ".join(f"{i}: round(total * {x} / parts, 2)" for i, x in zip(ids, w))
    prog = f"let total = {T}\nlet parts = {parts}\nanswer ({fields})"
    expect = "(" + ", ".join(f"{i}: {rnd(s)}" for i, s in zip(ids, shares)) + ")"
    verb = "gets" if mode == "put" else "pays"
    said = ", ".join(f"{n} {verb} {cash(s, c)}" for n, s in zip(who[:-1], shares[:-1])) + f" and {who[-1]} {verb} {cash(shares[-1], c)}"
    said2 = ", ".join(f"{n} {cash(s, c)}" for n, s in zip(who[:-1], shares[:-1])) + f" and {who[-1]} {cash(shares[-1], c)}"
    hi_i, lo_i = max(range(k), key=lambda i: w[i]), min(range(k), key=lambda i: w[i])

    def gap(r2):
        d = total * (w[hi_i] - w[lo_i]) / sum(w)
        return Problem(
            ask=one(r2, f"How much more does {who[hi_i]} {'get' if mode == 'put' else 'pay'} than {who[lo_i]}?",
                    f"What's the difference between {who[hi_i]}'s share and {who[lo_i]}'s?",
                    f"<And|So> how far apart are {who[hi_i]} and {who[lo_i]}?", f"By how much does {who[hi_i]}'s share beat {who[lo_i]}'s?",
                    f"What is the gap between the biggest and the smallest share?"),
            program=f"let total = {T}\nlet parts = {parts}\nanswer round(total * ({w[hi_i]} - {w[lo_i]}) / parts, 2)", expect=rnd(d),
            say=says(r2, f"{who[hi_i]} {verb} {about(d)}{cash(d, c)} more.", f"The difference is {about(d)}{cash(d, c)}.",
                     f"<That's|It's> {about(d)}{cash(d, c)} apart."))

    def single(r2):
        i = r2.randrange(k)
        s = shares[i]
        return Problem(
            ask=one(r2, f"What fraction of the total is {who[i]}'s share, in percent?", f"<And|So> what percent of it is {who[i]}'s?",
                    f"<How much|What part> of the whole is {who[i]}'s share, as a percentage?",
                    f"And {who[i]}'s share as a percent of the total?", f"If I want {who[i]}'s part in percent, what is it?"),
            program=f"answer round({w[i]} / ({parts}) * 100, 1)", expect=r1(F(w[i], sum(w)) * 100),
            say=says(r2, f"{who[i]}'s share is {about(F(w[i], sum(w)) * 100, 1)}{r1(F(w[i], sum(w)) * 100)}% of the total.",
                     f"<That's|It's> {about(F(w[i], sum(w)) * 100, 1)}{r1(F(w[i], sum(w)) * 100)}%."))

    return Problem(
        ask=ask, program=prog, expect=expect,
        say=says(rng, said + ".", f"Split that way, {said}.", f"<The shares are|Each share:> {said2}.", f"<So|That means> {said}.",
                 f"In that ratio, {said}.", f"It comes out as {said2}.", f"{who[0]}'s share is {cash(shares[0], c)}; {said}."),
        follow=[gap, single],
    )


# ------------------------------------------------------------------------------------------------- online order

_ONLINE = [("book", "books", 8, 30), ("phone case", "phone cases", 8, 30), ("pair of socks", "pairs of socks", 4, 15),
           ("board game", "board games", 18, 60), ("plant pot", "plant pots", 6, 25), ("water bottle", "water bottles", 9, 35),
           ("yoga mat", "yoga mats", 15, 50), ("desk lamp", "desk lamps", 18, 70), ("towel", "towels", 7, 25)]


@family("money", 2)
def delivery_total(rng):
    c = cur(rng)
    k = rng.randint(1, 3)
    rows = []
    for one_, many, lo, hi in rng.sample(_ONLINE, k):
        q = rng.choices([1, 2, 3, 4], [5, 3, 2, 1])[0]
        rows.append((q, one_ if q == 1 else many, price(rng, lo, hi, c)))
    parts = [f"{an(w)} {w} at {cash(p, c)}" if q == 1 else f"{q} {w} at {cash(p, c)} each" for q, w, p in rows]
    lst = parts[0] if k == 1 else ", ".join(parts[:-1]) + " and " + parts[-1]
    terms = " + ".join(amt(p) if q == 1 else f"{q} * {amt(p)}" for q, w, p in rows)
    items = sum(q * p for q, w, p in rows)
    d = pct(rng, [10, 15, 20, 25])
    fee = pick(rng, [F(299, 100), F(395, 100), F(495, 100), F(599, 100), F(799, 100), F(4), F(5)]) * c.scale
    FEE = cash(fee, c)
    v = items * (1 - pf(d)) + fee
    prog = pick(rng, [f"let items = {terms}\nlet discount = items * {d}%\nanswer round(items - discount + {amt(fee)}, 2)",
                      f"let items = {terms}\nanswer round(items * (1 - {d}%) + {amt(fee)}, 2)"])

    def nocode(r2):
        return Problem(
            ask=one(r2, "And without the discount code?", "What would it be without the code?", "<How much|What> would I pay with no discount?"),
            program=f"let items = {terms}\nanswer items + {amt(fee)}", expect=vnum(items + fee),
            say=says(r2, f"Without the code it's {cash(items + fee, c)}.", f"Then you'd pay {cash(items + fee, c)}.", f"<That's|It's> {cash(items + fee, c)} with no discount."))

    def free(r2):
        w = items * (1 - pf(d))
        return Problem(
            ask=one(r2, "What if delivery were free?", "And if I picked it up myself, with no delivery fee?", "<How much|What> is it without the delivery?"),
            program=f"let items = {terms}\nanswer round(items * (1 - {d}%), 2)", expect=rnd(w),
            say=says(r2, f"Then it's {about(w)}{cash(w, c)}.", f"Without delivery you'd pay {about(w)}{cash(w, c)}.", f"<That comes to|It's> {about(w)}{cash(w, c)}."))

    def saving(r2):
        w = items * pf(d)
        return Problem(
            ask=one(r2, "How much does the code save me?", "And what's the discount worth in money?", "<How much|What> do I save with the code?"),
            program=f"let items = {terms}\nanswer round(items * {d}%, 2)", expect=rnd(w),
            say=says(r2, f"The code saves you {about(w)}{cash(w, c)}.", f"<That's|It's> {about(w)}{cash(w, c)} off."))

    ask = pose(rng, [f"I'm ordering {lst} online", f"A discount code takes {d}% off the items", f"Delivery costs {FEE}"],
               ["What's the total?", "How much do I pay?", "<What|How much> does the order come to?", "What will I be charged?"],
               [f"My basket has {lst}. With {d}% off the items and {FEE} for delivery, how much do I pay?",
                f"If I order {lst} with {d}% off the items and {FEE} delivery, <what's the total|how much is it>?",
                f"<Work out|Calculate> my order: {lst}, {d}% off the items, {FEE} delivery."])
    return Problem(
        ask=ask, program=prog, expect=rnd(v),
        say=says(rng, f"The total is {about(v)}{cash(v, c)}.", f"You pay {about(v)}{cash(v, c)} with delivery.",
                 f"<That comes to|It comes to> {about(v)}{cash(v, c)}<| in all>.", f"With the code and delivery, it's {about(v)}{cash(v, c)}.",
                 f"It is {about(v)}{cash(v, c)} for the whole order.", f"So you pay {about(v)}{cash(v, c)} at checkout.",
                 f"{cap(about(v))}{cash(v, c)}, delivery included."),
        follow=[nocode, free, saving], keep=["delivery"],
    )


# ------------------------------------------------------------------------------------------------- budget

_FIXED = [("rent", 450, 1600), ("bills", 60, 250), ("a bus pass", 30, 100), ("phone", 10, 50), ("insurance", 20, 120),
          ("a loan payment", 80, 400), ("the gym", 15, 60)]


@family("money", 2)
def budget_left(rng):
    c = cur(rng)
    k = rng.randint(1, 3)
    costs = [(w, price(rng, lo, hi, c)) for w, lo, hi in [_FIXED[0]] + rng.sample(_FIXED[1:], k)]
    fixed = sum(p for _, p in costs)
    income = F((int(fixed) // (10 * c.scale) + rng.randint(30, 250)) * 10 * c.scale)
    IN = cash(income, c)
    left = income - fixed
    unit, n = pick(rng, [("week", 4), ("day", 30)])
    lst = ", ".join(f"{w} {cash(p, c)}" for w, p in costs[:-1]) + f" and {costs[-1][0]} {cash(costs[-1][1], c)}"
    terms = " + ".join(amt(p) for _, p in costs)
    v = left / n
    prog = pick(rng, [f"let fixed = {terms}\nlet left = {amt(income)} - fixed\nanswer round(left / {n}, 2)",
                      f"answer round(({amt(income)} - ({terms})) / {n}, 2)"])
    span = "4 weeks" if n == 4 else "30 days"

    def month(r2):
        return Problem(
            ask=one(r2, "And how much is left for the whole month?", "What's left over in the month, then?", "<How much|What> do I have left <for|in> the month?"),
            program=f"answer {amt(income)} - ({terms})", expect=vnum(left),
            say=says(r2, f"{cash(left, c)} is left for the month.", f"You have {cash(left, c)} left.", f"<That leaves|There's> {cash(left, c)} for the month."))

    def save(r2):
        s = F(pick(r2, [25, 50, 75, 100, 150, 200]) * c.scale)
        if s >= left:
            s = dec(left / 4, 0)
        w = (left - s) / n
        return Problem(
            ask=one(r2, f"If I also save {cash(s, c)} a month, what's left per {unit}?", f"And after putting {cash(s, c)} into savings?",
                    f"<What|How much> per {unit} if {cash(s, c)} goes into savings first?"),
            program=f"let fixed = {terms}\nlet left = {amt(income)} - fixed - {amt(s)}\nanswer round(left / {n}, 2)", expect=rnd(w),
            say=says(r2, f"Then you have {about(w)}{cash(w, c)} {an(unit)} {unit}.", f"That leaves {about(w)}{cash(w, c)} per {unit}.", f"<It drops to|You'd have> {about(w)}{cash(w, c)} {an(unit)} {unit}."))

    def share(r2):
        q = fixed / income * 100
        return Problem(
            ask=one(r2, "What percent of my income goes on those fixed costs?", "<And|So> how much of my pay is fixed costs, in percent?",
                    "<What|Which> share of my income do the fixed costs take?"),
            program=f"answer round(({terms}) / {amt(income)} * 100, 1)", expect=r1(q),
            say=says(r2, f"The fixed costs take {about(q, 1)}{r1(q)}% of your income.", f"<That's|It is> {about(q, 1)}{r1(q)}%.",
                     f"{cap(about(q, 1))}{r1(q)}% of what you take home."))

    ask = pose(rng, [f"I take home {IN} a month", f"I pay {lst}", f"I spread what's left over {span}"],
               [f"How much do I have per {unit}?", f"What's that per {unit}?", f"<How much|What> can I spend each {unit}?"],
               [f"My monthly income is {IN}, and my fixed costs are {lst}. How much can I spend per {unit} over {span}?",
                f"If I take home {IN} a month and pay {lst}, <how much is left per {unit}|what can I spend per {unit}> over {span}?"],
               shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=rnd(v),
        say=says(rng, f"You have {about(v)}{cash(v, c)} {an(unit)} {unit}.", f"That's {about(v)}{cash(v, c)} per {unit}.",
                 f"<Each|Every> {unit} you can spend {about(v)}{cash(v, c)}.", f"{cap(about(v))}{cash(v, c)} <a|per> {unit}.",
                 f"It is {about(v)}{cash(v, c)} for each {unit}.", f"So you have {about(v)}{cash(v, c)} to spend per {unit}.",
                 f"After the fixed costs, {about(v)}{cash(v, c)} {an(unit)} {unit}."),
        follow=[month, save, share],
    )


# ------------------------------------------------------------------------------------------------- instalments

_BIG = [("sofa", 600, 2500), ("laptop", 500, 2200), ("e-bike", 1200, 4000), ("fridge", 400, 1500), ("phone", 400, 1400),
        ("used car", 3000, 12000), ("washing machine", 350, 1100), ("piano", 1500, 6000)]


@family("money", 2)
def instalments(rng):
    c = cur(rng)
    thing, lo, hi = pick(rng, _BIG)
    P = price(rng, lo, hi, c)
    n = pick(rng, [6, 10, 12, 18, 24, 36, 48])
    Pa, PP = amt(P), cash(P, c)
    A = an(thing)
    if rng.random() < 0.5:
        D = F(rng.randint(1, 4) * int(P) // 10 // (10 * c.scale) * 10 * c.scale) or F(50 * c.scale)
        DD = cash(D, c)
        fee = pct(rng, [0, 0, 5, 8, 10, 12])
        if fee == "0":
            v = (P - D) / n
            prog = f"let rest = {Pa} - {amt(D)}\nanswer round(rest / {n}, 2)"
            ask = pose(rng, [f"{cap(A)} {thing} costs {PP}", f"I pay {DD} <down|up front>", f"The rest is spread over {n} <equal |>monthly payments"],
                       ["How much is each payment?", "How much a month?", "What's the monthly payment?"],
                       [f"I'm buying {A} {thing} for {PP} with {DD} up front and {n} equal monthly payments. How much a month?",
                        f"If I put {DD} down on {an(PP)} {PP} {thing} and pay the rest over {n} months, <what's each payment|how much is that a month>?"],
                       shuffle=False)
        else:
            v = (P - D) * (1 + pf(fee)) / n
            prog = f"let rest = ({Pa} - {amt(D)}) * (1 + {fee}%)\nanswer round(rest / {n}, 2)"
            ask = pose(rng, [f"{cap(A)} {thing} costs {PP}", f"I pay {DD} down", f"The shop adds {fee}% to the rest",
                             f"I pay that over {n} months"],
                       ["How much a month?", "What's the monthly payment?", "How much is each payment?"],
                       [f"I'm financing {A} {thing} of {PP}: {DD} down, {an(fee)} {fee}% charge on what's left, spread over {n} months. What's the monthly payment?",
                        f"If I put {DD} down on {an(PP)} {PP} {thing}, and the rest plus {fee}% is paid over {n} months, <how much is each payment|what's that a month>?"],
                       shuffle=False)

        def longer(r2):
            n2 = pick(r2, [k for k in (6, 12, 18, 24, 36, 48, 60) if k != n])
            mult = f" * (1 + {fee}%)" if fee != "0" else ""
            w = (P - D) * (1 + pf(fee)) / n2
            return Problem(
                ask=one(r2, f"And over {n2} months?", f"What if I spread it over {n2} months?", f"<How much|What> a month over {n2} months?"),
                program=f"let rest = ({Pa} - {amt(D)}){mult}\nanswer round(rest / {n2}, 2)", expect=rnd(w),
                say=says(r2, f"Then each payment is {about(w)}{cash(w, c)}.", f"Over {n2} months it's {about(w)}{cash(w, c)} a month.",
                         f"<That's|It drops to|It comes to> {about(w)}{cash(w, c)} a month."))

        def whole(r2):
            w = D + (P - D) * (1 + pf(fee))
            return Problem(
                ask=one(r2, "And what do I pay in total<|, deposit included>?", "How much is that altogether with the deposit?",
                        f"<What|How much> does the {thing} cost me in the end?"),
                program=f"answer round({amt(D)} + ({Pa} - {amt(D)}){' * (1 + ' + fee + '%)' if fee != '0' else ''}, 2)", expect=rnd(w),
                say=says(r2, f"In total you pay {about(w)}{cash(w, c)}.", f"<That's|It's> {about(w)}{cash(w, c)} altogether."))

        return Problem(
            ask=ask, program=prog, expect=rnd(v),
            say=says(rng, f"Each monthly payment is {about(v)}{cash(v, c)}.", f"You pay {about(v)}{cash(v, c)} a month.",
                     f"<That's|It's> {about(v)}{cash(v, c)} <a|per> month.", f"{n} payments of {about(v)}{cash(v, c)}."),
            follow=[longer, whole] if fee != "0" else [longer], keep=["month"],
        )
    m = dec(P / n * F(rng.randint(103, 125), 100), 2)
    if c.sym == "kr":
        m = F(int(m) + 1)
    extra = m * n - P
    ma, MM = amt(m), cash(m, c)

    def share(r2):
        w = extra / P * 100
        return Problem(
            ask=one(r2, "What's that as a percent of the cash price?", "How many percent more than the cash price is that?", "<And|So> in percent?"),
            program=f"answer round(({ma} * {n} - {Pa}) / {Pa} * 100, 1)", expect=r1(w),
            say=says(r2, f"That's {about(w, 1)}{r1(w)}% more.", f"It's {about(w, 1)}{r1(w)}% over the cash price.", f"<About|Roughly> {r1(w)}% extra." if about(w, 1) else f"Exactly {r1(w)}% extra."))

    def paid(r2):
        return Problem(
            ask=one(r2, "And how much do I pay in total that way?", "What's the total of all the payments?", "<What|How much> do the payments add up to?"),
            program=f"answer {ma} * {n}", expect=vnum(m * n),
            say=says(r2, f"All the payments add up to {cash(m * n, c)}.", f"You pay {cash(m * n, c)} in total.", f"<That's|It's> {cash(m * n, c)} altogether."))

    ask = pose(rng, [f"{cap(A)} {thing} costs {PP} <cash|if I pay at once>", f"Or I can pay {n} monthly payments of {MM}"],
               ["How much more do the payments cost?", "How much extra is paying monthly?", "<What|How much> does paying monthly add?"],
               [f"I can pay {PP} for {A} {thing} now, or {MM} a month for {n} months. How much extra is paying monthly?",
                f"If {A} {thing} is {PP} cash or {n} payments of {MM}, <how much more do the payments cost|what's the extra>?"],
               shuffle=False)
    return Problem(
        ask=ask,
        program=pick(rng, [f"answer {ma} * {n} - {Pa}", f"let monthly = {ma} * {n}\nanswer monthly - {Pa}"]),
        expect=vnum(extra),
        say=says(rng, f"Paying monthly costs {cash(extra, c)} more.", f"That's {cash(extra, c)} extra.", f"<The payments cost|You pay> {cash(extra, c)} more.",
                 f"{cash(extra, c)} more than paying cash."),
        follow=[share, paid],
    )


# ------------------------------------------------------------------------------------------------- who is asking

def person(rng):
    """(subject, possessive, s): "I", "my", "" or a name, "Ana's", "s" (the verb ending)."""
    if rng.random() < 0.5:
        return "I", "my", ""
    n = people(rng, 1)[0]
    return n, f"{n}'s", "s"


def does(s: str) -> str:
    return "does" if s else "do"


# ------------------------------------------------------------------------------------------------- progressive tax

@family("money", 2)
def progressive_tax(rng):
    c = pick(rng, [USD, EUR, GBP, USD, EUR, SEK])
    k = c.scale
    three = rng.random() < 0.6
    t1 = F(pick(rng, [8000, 10000, 12000, 12500, 15000, 20000]) * k)
    ra = pct(rng, [0, 0, 0, 5, 10])
    rb = pct(rng, [15, 20, 22, 25, 30] if ra != "0" else [10, 15, 20, 22, 25, 30])
    T1 = cash(t1, c)
    a1 = f"{amt(t1)} * {ra}% + " if ra != "0" else ""
    first = (f"the first {T1} <is tax-free|is not taxed|pays no tax>" if ra == "0"
             else f"the first {T1} is taxed at {ra}%")
    if three:
        t2 = F(pick(rng, [35000, 40000, 45000, 50000, 60000]) * k)
        rc = pct(rng, [x for x in (30, 35, 40, 45, 50) if x > int(rb)])
        T2 = cash(t2, c)
        income = F(rng.randint(int(t2) // (100 * k) + 10, int(t2) // (100 * k) + 900) * 100 * k)
        tax = t1 * pf(ra) + (t2 - t1) * pf(rb) + (income - t2) * pf(rc)
        rules = (f"{first}, income from {T1} to {T2} is taxed at {rb}%<,| and> everything above {T2} <is taxed at|at|pays> {rc}%")
        body = f"{a1}({amt(t2)} - {amt(t1)}) * {rb}% + (income - {amt(t2)}) * {rc}%"
    else:
        income = F(rng.randint(int(t1) // (100 * k) + 20, 70000 // 100) * 100 * k)
        tax = t1 * pf(ra) + (income - t1) * pf(rb)
        rules = f"{first} and everything above {T1} <is taxed at|pays> {rb}%"
        body = f"{a1}(income - {amt(t1)}) * {rb}%"
    IN = cash(income, c)
    who, whose, s = person(rng)
    prog = pick(rng, [f"let income = {amt(income)}\nlet tax = {body}\nanswer tax", f"let income = {amt(income)}\nanswer {body}"])
    X = cash(tax, c)
    yr = pick(rng, ["a year", "a year", "per year"])

    def rate(r2):
        q = tax / income * 100
        return Problem(
            ask=one(r2, "What's that as a share of the income?", "So what percent of the income goes in tax?",
                    "<And|What's> the overall tax rate, in percent?", "How much is that as a percentage of the whole income?"),
            program=f"let income = {amt(income)}\nlet tax = {body}\nanswer round(tax / income * 100, 1)", expect=r1(q),
            say=says(r2, f"That's {about(q, 1)}{r1(q)}% of the income.", f"The overall rate is {about(q, 1)}{r1(q)}%.",
                     f"<It is|It comes to> {about(q, 1)}{r1(q)}% in all."))

    def take_home(r2):
        h = income - tax

        def monthly(r3):
            m = h / 12
            return Problem(
                ask=one(r3, "And per month?", "What's that a month?", "<How much|What> is that <each|per> month?"),
                program=f"let income = {amt(income)}\nlet tax = {body}\nanswer round((income - tax) / 12, 2)", expect=rnd(m),
                say=says(r3, f"That's {about(m)}{cash(m, c)} a month.", f"<About|Roughly> {cash(m, c)} per month." if about(m) else f"{cash(m, c)} per month.",
                         f"<It works out to|It is> {about(m)}{cash(m, c)} monthly."))
        return Problem(
            ask=one(r2, "And what's left after tax?", "How much is left once the tax is paid?", f"<So|And> what {does(s)} {who} take home?",
                    "What's the income after tax, then?"),
            program=f"let income = {amt(income)}\nlet tax = {body}\nanswer income - tax", expect=vnum(h),
            say=says(r2, f"After tax that's {cash(h, c)}.", f"{cash(h, c)} is left after tax.", f"<The take-home is|Take-home pay is> {cash(h, c)}."),
            follow=[monthly])

    def more(r2):
        inc2 = income + F(pick(r2, [1000, 2000, 2500, 5000, 10000]) * k)
        tax2 = tax + (inc2 - income) * pf(rc if three else rb)
        return Problem(
            ask=one(r2, f"And on {cash(inc2, c)}?", f"What if the income were {cash(inc2, c)}?", f"<How much|What> would the tax be on {cash(inc2, c)}?"),
            program=f"let income = {amt(inc2)}\nanswer {body}", expect=vnum(tax2),
            say=says(r2, f"On {cash(inc2, c)} the tax is {cash(tax2, c)}.", f"Then it's {cash(tax2, c)}.", f"<That would be|It would be> {cash(tax2, c)}."))

    ask = pose(rng, [f"<The tax rules are:|In this tax system,|Here's how the tax works:> {rules}", f"{cap(who)} earn{s} {IN} {yr}"],
               ["How much tax is due?", f"How much tax {does(s)} {who} pay?", f"<What|How much> is the tax<| for the year>?",
                f"<What's|What is> the tax on {whose} income?"],
               [f"If {rules}, how much tax is due on an income of {IN}?",
                f"{cap(who)} earn{s} {IN} {yr}. {cap(rules)}. How much tax is that?",
                f"<Work out|Calculate> the tax on {IN} when {rules}.",
                f"How much tax on {IN}? {cap(rules)}."], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=vnum(tax),
        say=says(rng, f"The tax is {X}.", f"{cap(who) if who != 'I' else 'You'} pay{s if who != 'I' else ''} {X} in tax.",
                 f"<That comes to|That's> {X} of tax.", f"It is {X} for the year.", f"The total tax on {IN} is {X}.",
                 f"So the tax bill is {X}."),
        follow=[rate, take_home, more], keep=["tax"],
        clarify=(spin(rng, f"{cap(rules)}. How much tax {does(s)} {who} pay?"),
                 spin(rng, f"<What's|What is> the income<| for the year>?" if who != "I" else "<What's|What is> your income<| for the year>?"),
                 spin(rng, f"<{IN} a year.|{IN}.|It's {IN}.>")),
    )


# ------------------------------------------------------------------------------------------------- tip and split in one go

@family("money", 2)
def tip_and_split(rng):
    c = cur(rng)
    bill = price(rng, 30, 400, c)
    p = pct(rng, [10, 12, 15, 18, 20])
    n = rng.randint(2, 8)
    word = pick(rng, ["tip", "tip", "service charge"])
    b, B = amt(bill), cash(bill, c)
    e = bill * (1 + pf(p)) / n
    E = f"{about(e)}{cash(e, c)}"
    prog = pick(rng, [f"answer round({b} * (1 + {p}%) / {n}, 2)", f"let total = {b} * (1 + {p}%)\nanswer round(total / {n}, 2)",
                      f"let bill = {b}\nlet tip = bill * {p}%\nanswer round((bill + tip) / {n}, 2)"])

    def tip_only(r2):
        t = bill * pf(p)
        return Problem(
            ask=one(r2, f"How much is the {word} itself?", f"And the {word} on its own?", f"<What|How much> does the {word} come to?"),
            program=f"answer round({b} * {p}%, 2)", expect=rnd(t),
            say=says(r2, f"The {word} is {about(t)}{cash(t, c)}.", f"<That's|It is> {about(t)}{cash(t, c)} of {word}."))

    def one_more(r2):
        m = n + 1
        w = bill * (1 + pf(p)) / m
        if r2.random() < 0.4:
            ask, div = one(r2, "And if one more friend joins?", "What if one more person comes along?"), f"({n} + 1)"
        else:
            ask, div = one(r2, f"What if there are {m} of us?", f"<And|What about> with {m} people?"), str(m)
        return Problem(
            ask=ask, program=f"answer round({b} * (1 + {p}%) / {div}, 2)", expect=rnd(w),
            say=says(r2, f"Then it's {about(w)}{cash(w, c)} each.", f"<With {m} people|Then>, each pays {about(w)}{cash(w, c)}." if div == str(m)
                     else f"Then each pays {about(w)}{cash(w, c)}.", f"<It drops to|That makes it> {about(w)}{cash(w, c)} a head."))

    def rounded(r2):
        u = -(-(bill * (1 + pf(p))) // n)
        return Problem(
            ask=one(r2, "And if everyone rounds up to a whole amount?", "Rounded up to the next whole number?",
                    "<What|How much> is that rounded up?"),
            program=f"answer ceiling({b} * (1 + {p}%) / {n})", expect=str(u),
            say=says(r2, f"Rounded up, it's {cash(u, c)} each.", f"<Each pays|Everyone pays> {cash(u, c)}<| then>."))

    ask = pose(rng, [f"The bill <came to|is|was> {B}", f"<We want to|We'd like to|We're going to> add {an(p)} {p}% {word}", f"There are {n} of us"],
               ["How much does each of us pay?", "What's each person's share?", "<How much|What> is that per person?",
                f"What does each person pay, {word} included?"],
               [f"If {n} of us split a bill of {B} plus {an(p)} {p}% {word}, how much does each pay?",
                f"<Split|Divide> {B} plus {an(p)} {p}% {word} between {n} people<.|, please.>",
                f"{n} of us had dinner for {B}. With {an(p)} {p}% {word}, what's each share?",
                f"How much each, if {n} people share {B} and add {p}% for the {word}?"])
    return Problem(
        ask=ask, program=prog, expect=rnd(e),
        say=says(rng, f"Each person pays {E}.", f"That's {E} each.", f"With the {word}, it's {E} a head.", f"<It is|It comes to> {E} per person.",
                 f"So each of the {n} pays {E}.", f"{cap(E)} <each|apiece>, {word} included."),
        follow=[tip_only, one_more, rounded] if e.denominator != 1 else [tip_only, one_more], keep=[word],
    )


# ------------------------------------------------------------------------------------------------- sale price, then tax

@family("money", 2)
def sale_then_tax(rng):
    c = pick(rng, [USD, USD, CAD])
    item, lo, hi = pick(rng, _ITEMS)
    full = price(rng, lo, hi, c)
    d = pct(rng, [10, 15, 20, 25, 30, 40, 50])
    t = pct(rng, [5, 6, 7, 8, 8.25, 8.875, 9.5, 13])
    fa, FA = amt(full), cash(full, c)
    v = full * (1 - pf(d)) * (1 + pf(t))
    A = an(item)
    prog = pick(rng, [f"let sale = {fa} * (1 - {d}%)\nanswer round(sale * (1 + {t}%), 2)",
                      f"answer round({fa} * (1 - {d}%) * (1 + {t}%), 2)",
                      f"let price = {fa}\nlet sale = price - price * {d}%\nanswer round(sale + sale * {t}%, 2)"])

    def tax_part(r2):
        w = full * (1 - pf(d)) * pf(t)
        return Problem(
            ask=one(r2, "How much of that is tax?", "And the tax on its own?", "<What|How much> is the sales tax?",
                    "<So|And> how much tax am I paying?", "What part of the price is the tax?"),
            program=f"let sale = {fa} * (1 - {d}%)\nanswer round(sale * {t}%, 2)", expect=rnd(w),
            say=says(r2, f"The tax is {about(w)}{cash(w, c)}.", f"<That's|It is> {about(w)}{cash(w, c)} of tax."))

    def saved(r2):
        w = full * (1 + pf(t)) - v

        def pct_saved(r3):
            return Problem(
                ask=one(r3, "And what percent is that of the full price with tax?", "<So|And> as a percentage?",
                        "How many percent is that saving?"),
                program=f"let before = {fa} * (1 + {t}%)\nlet after = {fa} * (1 - {d}%) * (1 + {t}%)\nanswer (before - after) / before * 100",
                expect=vnum(F(d)),
                say=says(r3, f"Exactly {d}%: the tax doesn't change the share.", f"<It's|It is> {d}%, the same as the discount."))
        return Problem(
            ask=one(r2, "How much do I save compared with the full price plus tax?", "And how much less is that than without the sale?",
                    "<What|How much> is the saving, tax included?", "If it weren't on sale, how much more would I pay with tax?",
                    "<So|And> what does the sale save me<| in the end>?"),
            program=f"let before = {fa} * (1 + {t}%)\nlet after = {fa} * (1 - {d}%) * (1 + {t}%)\nanswer round(before - after, 2)",
            expect=rnd(w),
            say=says(r2, f"You save {about(w)}{cash(w, c)}.", f"<That's|It is> {about(w)}{cash(w, c)} less.", f"The saving is {about(w)}{cash(w, c)}."),
            follow=[pct_saved])

    ask = pose(rng, [f"{cap(A)} {item} <costs|is> {FA}", f"It's {d}% off <this week|in the sale|today>",
                     f"Sales tax of {t}% <is added|gets added> at the till"],
               ["What do I pay?", "<How much|What> is it in the end?", "What's the final price?", "How much will it cost me with tax?"],
               [f"If {A} {item} is {FA}, {d}% off, with {t}% sales tax on the sale price, what do I pay?",
                f"<Work out|Calculate> the price of {an(FA)} {FA} {item} after {d}% off and then {t}% sales tax.",
                f"What's {FA} minus {d}%, plus {t}% tax?",
                f"How much is {A} {item} at {FA} with {d}% off and {t}% sales tax?"], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=rnd(v),
        say=says(rng, f"You pay {about(v)}{cash(v, c)}.", f"The final price is {about(v)}{cash(v, c)}.",
                 f"With the discount and the tax, it's {about(v)}{cash(v, c)}.", f"<It comes to|That's> {about(v)}{cash(v, c)} at the till.",
                 f"It is {about(v)}{cash(v, c)} in the end.", f"So the {item} costs {about(v)}{cash(v, c)}."),
        follow=[tax_part, saved],
    )


# ------------------------------------------------------------------------------------------------- a pay raise

@family("money", 2)
def salary_raise(rng):
    c = cur(rng)
    monthly = rng.random() < 0.4
    if monthly:
        S = round_sum(rng, 1800, 7000, 50, c)
        per = pick(rng, ["a month", "per month", "a month"])
    else:
        S = round_sum(rng, 22000, 95000, 250, c)
        per = pick(rng, ["a year", "per year", "a year"])
    r = pct(rng, [2, 2.5, 3, 3.5, 4, 4.5, 5, 6, 7, 8, 10])
    who, whose, s = person(rng)
    SS = cash(S, c)
    v = S * (1 + pf(r))
    prog = pick(rng, [f"answer round({amt(S)} * (1 + {r}%), 2)", f"let salary = {amt(S)}\nanswer round(salary * (1 + {r}%), 2)",
                      f"let salary = {amt(S)}\nlet raise = salary * {r}%\nanswer round(salary + raise, 2)"])

    def gain(r2):
        g = S * pf(r)
        return Problem(
            ask=one(r2, "How much more is that?", "And the raise in money?", "<What|How much> is the raise itself?"),
            program=f"answer round({amt(S)} * {r}%, 2)", expect=rnd(g),
            say=says(r2, f"<That's|It is> {about(g)}{cash(g, c)} more {per}.", f"The raise is {about(g)}{cash(g, c)}."))

    def second(r2):
        q = pct(r2, [2, 3, 4, 5])
        w = S * (1 + pf(r)) * (1 + pf(q))

        def overall(r3):
            o = ((1 + pf(r)) * (1 + pf(q)) - 1) * 100
            return Problem(
                ask=one(r3, "So what's the total increase in percent?", "And how many percent is that over the two raises?",
                        "<What|How much> is that altogether, as a percentage?"),
                program=f"answer round(((1 + {r}%) * (1 + {q}%) - 1) * 100, 2)", expect=rnd(o),
                say=says(r3, f"That's {about(o)}{rnd(o)}% in all.", f"<The total rise is|Altogether it is> {about(o)}{rnd(o)}%."))
        return Problem(
            ask=one(r2, f"And if there's another {q}% raise the year after?", f"What about after a further {q}%?",
                    f"<And|What> if it goes up {q}% more next year?"),
            program=f"answer round({amt(S)} * (1 + {r}%) * (1 + {q}%), 2)", expect=rnd(w),
            say=says(r2, f"Then it's {about(w)}{cash(w, c)} {per}.", f"After both raises, {about(w)}{cash(w, c)}.",
                     f"<That makes it|It would be> {about(w)}{cash(w, c)}."),
            follow=[overall])

    fol = [gain, second]
    if not monthly:
        def month(r2):
            m = v / 12
            return Problem(
                ask=one(r2, "And per month?", "What's the new salary a month?", "<How much|What> is that <each|per> month?"),
                program=f"answer round({amt(S)} * (1 + {r}%) / 12, 2)", expect=rnd(m),
                say=says(r2, f"That's {about(m)}{cash(m, c)} a month.", f"<Per|Each> month it is {about(m)}{cash(m, c)}."))
        fol.append(month)

    ask = pose(rng, [f"{cap(who)} earn{s} {SS} {per}", f"{cap(who)} <just got|got|is getting> {an(r)} {r}% raise"],
               [f"What's the new salary?", f"How much {does(s)} {who} earn now?", f"<What|How much> is the pay after the raise?",
                f"What will {who} earn after it?"],
               [f"If {who} earn{s} {SS} {per} and get{s} {an(r)} {r}% raise, <what's the new salary|how much is that>?",
                f"<Work out|Calculate> {whose} new pay: {SS} {per} with {an(r)} {r}% raise.",
                f"After {an(r)} {r}% raise on {SS} {per}, what {does(s)} {who} earn?"], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=rnd(v),
        say=says(rng, f"The new salary is {about(v)}{cash(v, c)} {per}.", f"<That's|It is> {about(v)}{cash(v, c)} {per}.",
                 f"After the raise, {about(v)}{cash(v, c)}.", f"{SS} plus {r}% is {about(v)}{cash(v, c)}.",
                 f"So the pay goes up to {about(v)}{cash(v, c)}.", f"It comes to {about(v)}{cash(v, c)} {per} now."),
        follow=fol, keep=["raise"],
    )


# ------------------------------------------------------------------------------------------------- prices rising every year

_RISING = [("a season ticket", 300, 1200), ("a year of tuition", 2000, 12000), ("the monthly rent", 600, 2200),
           ("a bus pass", 30, 120), ("a cup of coffee", 2, 5), ("a cinema ticket", 8, 18), ("the yearly insurance", 300, 1500),
           ("a train ticket to the city", 10, 60)]


@family("money", 2)
def price_growth(rng):
    c = cur(rng)
    thing, lo, hi = pick(rng, _RISING)
    P = price(rng, lo, hi, c)
    r = pct(rng, [2, 2.5, 3, 3.5, 4, 5, 6, 7, 8])
    n = rng.randint(2, 12)
    PP = cash(P, c)
    v = P * (1 + pf(r)) ** n
    prog = pick(rng, [f"answer round({amt(P)} * (1 + {r}%)^{n}, 2)",
                      f"let price = {amt(P)}\nlet rate = {r}%\nanswer round(price * (1 + rate)^{n}, 2)"])

    def rise(r2):
        w = v - P

        def share(r3):
            q = ((1 + pf(r)) ** n - 1) * 100
            return Problem(
                ask=one(r3, "And in percent?", "How many percent is that over the whole time?", "<What|How much> is that as a percentage?"),
                program=f"answer round(((1 + {r}%)^{n} - 1) * 100, 1)", expect=r1(q),
                say=says(r3, f"That's {about(q, 1)}{r1(q)}% more.", f"<It is|It's> up {about(q, 1)}{r1(q)}% in all."))
        return Problem(
            ask=one(r2, "How much more is that than now?", "And how much has it gone up by then?", "<What|How much> is the rise in money?"),
            program=f"answer round({amt(P)} * (1 + {r}%)^{n} - {amt(P)}, 2)", expect=rnd(w),
            say=says(r2, f"It's {about(w)}{cash(w, c)} more.", f"The rise is {about(w)}{cash(w, c)}.", f"<That's|It is> {about(w)}{cash(w, c)} up on today's price."),
            follow=[share])

    def other(r2):
        m = pick(r2, [k for k in range(1, 21) if k != n])
        w = P * (1 + pf(r)) ** m
        return Problem(
            ask=one(r2, f"And after {plural(m, 'year')}?", f"What about in {plural(m, 'year')}?", f"<What|How much> would it be after {plural(m, 'year')}?"),
            program=f"answer round({amt(P)} * (1 + {r}%)^{m}, 2)", expect=rnd(w),
            say=says(r2, f"After {plural(m, 'year')} it's {about(w)}{cash(w, c)}.", f"<That's|It would be> {about(w)}{cash(w, c)}."))

    ask = pose(rng, [f"{cap(thing)} <costs|is> {PP} now", f"The price <goes up|rises|increases> {r}% <every|each> year"],
               [f"What will it cost in {n} years?", f"How much will it be after {n} years?", f"<What|How much> is it in {n} years' time?"],
               [f"If {thing} costs {PP} and the price rises {r}% a year, what will it cost in {n} years?",
                f"{cap(thing)} is {PP}. With prices up {r}% <every|each> year, how much is it after {n} years?",
                f"<Work out|Calculate> the price of {thing} in {n} years, from {PP} today, rising {r}% a year.",
                f"What does {PP} become after {n} years of {r}% yearly rises?"], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=rnd(v),
        say=says(rng, f"In {n} years it costs {about(v)}{cash(v, c)}.", f"It will be {about(v)}{cash(v, c)}.",
                 f"<That's|It comes to> {about(v)}{cash(v, c)} after {n} years.", f"After {n} years of {r}% rises, {about(v)}{cash(v, c)}.",
                 f"The price grows to {about(v)}{cash(v, c)}.", f"So expect {about(v)}{cash(v, c)}."),
        follow=[rise, other],
    )


# ------------------------------------------------------------------------------------------------- cost per use

# (thing, how it is used, uses range, price range, a single use bought separately: (word, lo, hi) or None)
_USES = [("a winter coat", "I've worn it {n} times", (20, 150), (80, 400), None),
         ("a season ski pass", "I skied {n} days", (5, 30), (300, 900), ("a day pass", 40, 70)),
         ("a year of gym membership", "I went {n} times", (30, 200), (200, 700), ("a single visit", 8, 15)),
         ("a bike", "I've ridden it {n} times", (50, 600), (300, 1500), None),
         ("a coffee machine", "I've made {n} coffees with it", (100, 900), (80, 600), ("a coffee at the café", 3, 5)),
         ("a pair of boots", "I've worn them {n} times", (30, 300), (90, 300), None),
         ("a museum year pass", "I went {n} times", (3, 25), (60, 150), ("a single ticket", 12, 25)),
         ("a monthly bus pass", "I took {n} rides", (20, 70), (40, 110), ("a single ride", 2, 4))]


@family("money", 2)
def cost_per_use(rng):
    c = cur(rng)
    thing, used, (nlo, nhi), (plo, phi), single = pick(rng, _USES)
    n = rng.randint(nlo, nhi)
    P = price(rng, plo, phi, c)
    PP = cash(P, c)
    v = P / n
    prog = pick(rng, [f"answer round({amt(P)} / {n}, 2)", f"let price = {amt(P)}\nlet uses = {n}\nanswer round(price / uses, 2)"])
    U = used.format(n=n)
    I, my, me = "I", "my", "me"

    def more(r2):
        m = n + r2.randint(5, 3 * nhi // 2)
        w = P / m
        return Problem(
            ask=one(r2, f"And if I get to {m}?", f"What about after {m} uses?", f"<What|How much> would it be per use at {m}?"),
            program=f"answer round({amt(P)} / {m}, 2)", expect=rnd(w),
            say=says(r2, f"Then it's {about(w)}{cash(w, c)} per use.", f"<At|With> {m} uses, {about(w)}{cash(w, c)} each.",
                     f"<It drops to|That brings it to> {about(w)}{cash(w, c)}."))

    fol = [more]
    if single:
        word, slo, shi = single
        sp = price(rng, slo, shi, c)
        while sp * n <= P:
            n += max(1, n // 4)
            U = used.format(n=n)
            v = P / n
            prog = pick(rng, [f"answer round({amt(P)} / {n}, 2)", f"let price = {amt(P)}\nlet uses = {n}\nanswer round(price / uses, 2)"])

        def saving(r2):
            w = sp * n - P
            return Problem(
                ask=one(r2, f"{cap(word)} costs {cash(sp, c)}. How much did I save by buying {thing}?",
                        f"If {word} is {cash(sp, c)}, how much cheaper was {thing}?",
                        f"<And|What> if I'd paid {cash(sp, c)} for {word} each time instead: how much did I save?"),
                program=f"answer {n} * {amt(sp)} - {amt(P)}", expect=vnum(w),
                say=says(r2, f"You saved {cash(w, c)}.", f"<That's|It is> {cash(w, c)} less than paying each time.",
                         f"Paying each time would have cost {cash(w, c)} more."))
        fol.append(saving)

    ask = pose(rng, [f"I bought {thing} for {PP}", U],
               ["What's the cost per use?", "How much is that per use?", "<What|How much> has each use cost me?",
                "What did each use come to?"],
               [f"{cap(thing)} cost me {PP} and {U.replace('I', 'I', 1)}. What's that per use?",
                f"If {thing} cost {PP} and {U}, <how much is each use|what's the cost per use>?",
                f"<Work out|Calculate> the cost per use: {thing} for {PP}, and {U}."], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=rnd(v),
        say=says(rng, f"That's {about(v)}{cash(v, c)} per use.", f"Each use cost {about(v)}{cash(v, c)}.",
                 f"<It works out to|It comes to> {about(v)}{cash(v, c)} a time.", f"It is {about(v)}{cash(v, c)} for each use.",
                 f"So far {about(v)}{cash(v, c)} per use.", f"{PP} over {n} uses is {about(v)}{cash(v, c)} each."),
        follow=fol,
    )


# ------------------------------------------------------------------------------------------------- paying yearly against monthly

_SUBS = [("streaming service", 6, 20), ("gym", 20, 70), ("music app", 5, 15), ("cloud storage plan", 2, 12),
         ("language app", 6, 15), ("newspaper subscription", 8, 30), ("photo editing app", 8, 25), ("parking permit", 25, 120)]


@family("money", 2)
def yearly_vs_monthly(rng):
    c = cur(rng)
    thing, lo, hi = pick(rng, _SUBS)
    m = price(rng, lo, hi, c)
    y = dec(m * 12 * F(rng.randint(70, 92), 100), 0) - (F(1, 100) if c.sym != "kr" and rng.random() < 0.4 else 0)
    save = 12 * m - y
    M, Y = cash(m, c), cash(y, c)
    prog = pick(rng, [f"answer 12 * {amt(m)} - {amt(y)}", f"let monthly = 12 * {amt(m)}\nanswer monthly - {amt(y)}"])
    tw = pick(rng, ["the", "my"])

    def pct_off(r2):
        q = save / (12 * m) * 100
        return Problem(
            ask=one(r2, "What's that as a percent?", "<And|So> how many percent cheaper is the yearly plan?", "<What|How big> is the saving in percent?"),
            program=f"let monthly = 12 * {amt(m)}\nanswer round((monthly - {amt(y)}) / monthly * 100, 1)", expect=r1(q),
            say=says(r2, f"It's {about(q, 1)}{r1(q)}% cheaper.", f"The yearly plan saves {about(q, 1)}{r1(q)}%.", f"<That's|It is> {about(q, 1)}{r1(q)}% off."))

    def per_month(r2):
        w = y / 12
        return Problem(
            ask=one(r2, "And what does the yearly plan come to per month?", "What's the yearly price a month?", "<How much|What> is the yearly plan <each|per> month?"),
            program=f"answer round({amt(y)} / 12, 2)", expect=rnd(w),
            say=says(r2, f"It's {about(w)}{cash(w, c)} a month.", f"<That works out to|That's> {about(w)}{cash(w, c)} per month."))

    def years(r2):
        k = r2.randint(2, 5)
        return Problem(
            ask=one(r2, f"And over {k} years?", f"How much over {k} years, then?", f"<What|How much> do I save in {k} years?"),
            program=f"answer {k} * (12 * {amt(m)} - {amt(y)})", expect=vnum(k * save),
            say=says(r2, f"Over {k} years you save {cash(k * save, c)}.", f"<That's|It is> {cash(k * save, c)} in {k} years."))

    ask = pose(rng, [f"{cap(tw)} {thing} is {M} a month", f"<Or|Paying for a year at once,> it's {Y} a year"],
               ["How much do I save by paying yearly?", "What's the saving if I pay for the year?",
                "<How much|What> does the yearly plan save over 12 monthly payments?"],
               [f"If {tw} {thing} costs {M} a month or {Y} a year, how much do I save by paying yearly?",
                f"How much cheaper is {Y} a year than {M} a month for {tw} {thing}?",
                f"{cap(tw)} {thing} charges {M} a month or {Y} for a whole year. What do I save by taking the year?",
                f"<Work out|Calculate> the saving on {tw} {thing}: {M} a month against {Y} a year."], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=vnum(save),
        say=says(rng, f"Paying yearly saves {cash(save, c)}.", f"You save {cash(save, c)} a year.", f"<That's|It is> {cash(save, c)} less over the year.",
                 f"The yearly plan is {cash(save, c)} cheaper.", f"So {cash(save, c)} stays in your pocket.", f"{cash(save, c)}<| a year|, every year>."),
        follow=[pct_off, per_month, years],
    )


# ------------------------------------------------------------------------------------------------- rent by room size

@family("money", 2)
def rent_by_room(rng):
    c = cur(rng)
    k = rng.choices([2, 3, 4], [3, 4, 2])[0]
    who = people(rng, k)
    while True:
        sizes = [rng.randint(7, 24) for _ in range(k)]
        if len(set(sizes)) > 1:
            break
    rent = round_sum(rng, 900, 3200, 10, c) if rng.random() < 0.7 else price(rng, 900, 3200, c)
    R = cash(rent, c)
    ids = [ident(n) for n in who]
    area = " + ".join(map(str, sizes))
    total = sum(sizes)
    rooms = ", ".join(f"{n}'s {x}" for n, x in zip(who[:-1], sizes[:-1])) + f" and {who[-1]}'s {sizes[-1]}"
    rooms2 = ", ".join(f"{n} has {x}" for n, x in zip(who[:-1], sizes[:-1])) + f" and {who[-1]} {sizes[-1]}"
    shares = [rent * x / total for x in sizes]
    fields = ", ".join(f"{i}: round(rent * {x} / area, 2)" for i, x in zip(ids, sizes))
    prog = f"let rent = {amt(rent)}\nlet area = {area}\nanswer ({fields})"
    expect = "(" + ", ".join(f"{i}: {rnd(s)}" for i, s in zip(ids, shares)) + ")"
    said = ", ".join(f"{n} {cash(s, c)}" for n, s in zip(who[:-1], shares[:-1])) + f" and {who[-1]} {cash(shares[-1], c)}"
    hi_i, lo_i = max(range(k), key=lambda i: sizes[i]), min(range(k), key=lambda i: sizes[i])

    def gap(r2):
        d = rent * (sizes[hi_i] - sizes[lo_i]) / total
        return Problem(
            ask=one(r2, f"How much more does {who[hi_i]} pay than {who[lo_i]}?", f"What's the gap between {who[hi_i]} and {who[lo_i]}?",
                    f"<And|So> by how much do {who[hi_i]}'s and {who[lo_i]}'s shares differ?", f"Is {who[hi_i]} paying a lot more than {who[lo_i]}? By how much?",
                    f"What's the difference between the biggest room's share and the smallest?"),
            program=f"let rent = {amt(rent)}\nlet area = {area}\nanswer round(rent * ({sizes[hi_i]} - {sizes[lo_i]}) / area, 2)", expect=rnd(d),
            say=says(r2, f"{who[hi_i]} pays {about(d)}{cash(d, c)} more.", f"The gap is {about(d)}{cash(d, c)}.", f"<That's|It is> {about(d)}{cash(d, c)}."))

    def bills(r2):
        i = r2.randrange(k)
        b = round_sum(r2, 60, 300, 5, c)
        w = shares[i] + b / k
        return Problem(
            ask=one(r2, f"The bills of {cash(b, c)} are split equally. What does {who[i]} pay in all?",
                    f"<And|What> if {cash(b, c)} of bills is added on top, shared equally: what is {who[i]}'s total?",
                    f"If we add {cash(b, c)} of bills, shared evenly, how much is {who[i]}'s total?",
                    f"<And|What> with {cash(b, c)} of bills split {k} ways: what's {who[i]}'s total?"),
            program=f"let rent = {amt(rent)}\nlet rooms = [{', '.join(map(str, sizes))}]\nlet area = sum(rooms)\n"
                    f"answer round(rent * {sizes[i]} / area + {amt(b)} / length(rooms), 2)", expect=rnd(w),
            say=says(r2, f"{who[i]} pays {about(w)}{cash(w, c)} in all.", f"<That's|It is> {about(w)}{cash(w, c)} for {who[i]}."))

    ask = pose(rng, [f"We <share|split> a flat with a rent of {R}", "We split <it|the rent> by the size of our rooms",
                     f"The rooms are {rooms} square metres"],
               ["How much does each of us pay?", "What's each person's share?", "<How much|What> does each person pay?",
                "What does that come to for each of us?"],
               [f"{names_of(who)} split a rent of {R} by room size: {rooms2} square metres. What does each pay?",
                f"If the rent is {R} and {rooms2} square metres, how much does each pay, shared by room size?",
                f"<Split|Divide> a rent of {R} by room size: {rooms} square metres."], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=expect,
        say=says(rng, f"{said}.", f"By room size: {said}.", f"<The shares are|It comes out as> {said}.", f"So {said}.",
                 f"In proportion to the rooms, {said}.", f"It is {said}.", f"{who[hi_i]} pays the most, {cash(shares[hi_i], c)}: {said}."),
        follow=[gap, bills],
    )


# ------------------------------------------------------------------------------------------------- commission

@family("money", 2)
def commission_pay(rng):
    c = cur(rng)
    base = round_sum(rng, 1200, 3500, 50, c)
    r = pct(rng, [2, 3, 4, 5, 6, 8, 10, 12, 15])
    sales = price(rng, 5000, 90000, c) if rng.random() < 0.3 else round_sum(rng, 5000, 90000, 10, c)
    who = people(rng, 1)[0]
    B, S = cash(base, c), cash(sales, c)
    com = sales * pf(r)
    v = base + com
    prog = pick(rng, [f"answer round({amt(base)} + {amt(sales)} * {r}%, 2)", f"let commission = {amt(sales)} * {r}%\nanswer round({amt(base)} + commission, 2)",
                      f"let base = {amt(base)}\nlet sales = {amt(sales)}\nanswer round(base + sales * {r}%, 2)"])

    def only(r2):
        return Problem(
            ask=one(r2, "How much of that is commission?", "And the commission on its own?", f"<What|How much> does {who} get in commission?"),
            program=f"answer round({amt(sales)} * {r}%, 2)", expect=rnd(com),
            say=says(r2, f"The commission is {about(com)}{cash(com, c)}.", f"{cap(about(com))}{cash(com, c)} of it is commission.",
                     f"<That's|It is> {about(com)}{cash(com, c)}."))

    def other(r2):
        s2 = round_sum(r2, 5000, 120000, 100, c)
        w = base + s2 * pf(r)
        return Problem(
            ask=one(r2, f"And if {who} sells {cash(s2, c)}?", f"What about a month with {cash(s2, c)} in sales?", f"<How much|What> on sales of {cash(s2, c)}?"),
            program=f"answer round({amt(base)} + {amt(s2)} * {r}%, 2)", expect=rnd(w),
            say=says(r2, f"Then {who} earns {about(w)}{cash(w, c)}.", f"<That's|It is> {about(w)}{cash(w, c)}.", f"On {cash(s2, c)} the pay is {about(w)}{cash(w, c)}."))

    def target(r2):
        tgt = base + round_sum(r2, 300, 4000, 50, c)
        need = (tgt - base) / pf(r)
        return Problem(
            ask=one(r2, f"How much would {who} need to sell to earn {cash(tgt, c)}?", f"What sales give {who} {cash(tgt, c)} for the month?",
                    f"<And|What> sales would make the pay {cash(tgt, c)}?"),
            program=f"answer round(({amt(tgt)} - {amt(base)}) / {r}%, 2)", expect=rnd(need),
            say=says(r2, f"{who} would need to sell {about(need)}{cash(need, c)}.", f"Sales of {about(need)}{cash(need, c)}.",
                     f"<That takes|It needs> {about(need)}{cash(need, c)} in sales."))

    ask = pose(rng, [f"{who} <earns|gets> {B} a month plus {r}% commission on <sales|everything {who} sells>",
                     f"<This month|Last month> {who} sold {S}"],
               [f"What's {who}'s pay for the month?", f"How much does {who} earn<| that month>?", f"<What|How much> is the total pay?"],
               [f"If {who} gets {B} a month plus {r}% of sales, and sells {S}, <what's the pay|how much does {who} earn>?",
                f"{who}'s pay is {B} plus {r}% commission. With {S} in sales, what does {who} earn?",
                f"<Work out|Calculate> {who}'s pay: {B} base and {r}% on {S} of sales."], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=rnd(v),
        say=says(rng, f"{who} earns {about(v)}{cash(v, c)}.", f"The pay is {about(v)}{cash(v, c)} for the month.", f"<That's|It is> {about(v)}{cash(v, c)} in all.",
                 f"With the commission, {who} gets {about(v)}{cash(v, c)}.", f"So the month pays {about(v)}{cash(v, c)}."),
        follow=[only, other, target], keep=["commission"],
        clarify=(spin(rng, f"{who} earns {B} a month plus commission, and sold {S} this month. What's the pay?"),
                 spin(rng, "<What's the commission rate|How much commission does " + who + " get|What percent is the commission>?"),
                 spin(rng, f"<{r}% of sales.|{r}%.|It's {r}%.>")),
    )


# ------------------------------------------------------------------------------------------------- a car losing value

@family("money", 2)
def car_depreciation(rng):
    c = cur(rng)
    thing = pick(rng, ["car", "car", "van", "motorbike", "camper van", "e-bike"])
    lo, hi = {"e-bike": (1500, 5000), "motorbike": (4000, 15000)}.get(thing, (12000, 48000))
    V = round_sum(rng, lo, hi, 100 if thing != "e-bike" else 10, c)
    d = pct(rng, [8, 10, 12, 15, 18, 20, 25])
    n = rng.randint(2, 8)
    VV = cash(V, c)
    v = V * (1 - pf(d)) ** n
    prog = pick(rng, [f"answer round({amt(V)} * (1 - {d}%)^{n}, 2)", f"let price = {amt(V)}\nlet rate = {d}%\nanswer round(price * (1 - rate)^{n}, 2)"])

    def lost(r2):
        w = V - v

        def share(r3):
            q = (1 - (1 - pf(d)) ** n) * 100
            return Problem(
                ask=one(r3, "And what percent of the price is that?", "<So|And> how many percent has it lost?", "<What|How much> is that in percent?"),
                program=f"answer round((1 - (1 - {d}%)^{n}) * 100, 1)", expect=r1(q),
                say=says(r3, f"It has lost {about(q, 1)}{r1(q)}% of its value.", f"<That's|It is> {about(q, 1)}{r1(q)}%."))
        return Problem(
            ask=one(r2, "How much value has it lost by then?", "And how much is that down from the price?", "<What|How much> is the loss?"),
            program=f"answer round({amt(V)} - {amt(V)} * (1 - {d}%)^{n}, 2)", expect=rnd(w),
            say=says(r2, f"It has lost {about(w)}{cash(w, c)}.", f"The loss is {about(w)}{cash(w, c)}.", f"<That's|It is> {about(w)}{cash(w, c)} less."),
            follow=[share])

    def later(r2):
        m = n + r2.randint(1, 4)
        w = V * (1 - pf(d)) ** m
        return Problem(
            ask=one(r2, f"And after {m} years?", f"What's it worth after {m} years?", f"<What|How much> would it be worth in year {m}?"),
            program=f"answer round({amt(V)} * (1 - {d}%)^{m}, 2)", expect=rnd(w),
            say=says(r2, f"After {m} years it's worth {about(w)}{cash(w, c)}.", f"<That's|It is> {about(w)}{cash(w, c)}."))

    ask = pose(rng, [f"I bought {an(thing)} {thing} for {VV}", f"It loses {d}% of its value <every|each> year"],
               [f"What's it worth after {n} years?", f"How much will it be worth in {n} years?", f"<What|How much> is it worth after {n} years?"],
               [f"{cap(an(thing))} {thing} bought for {VV} loses {d}% of its value a year. What's it worth after {n} years?",
                f"If {an(VV)} {VV} {thing} loses {d}% a year, how much is it worth after {n} years?",
                f"<Work out|Calculate> the value of {an(thing)} {thing} after {n} years: bought for {VV}, losing {d}% a year."], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=rnd(v),
        say=says(rng, f"After {n} years it's worth {about(v)}{cash(v, c)}.", f"It will be worth {about(v)}{cash(v, c)}.",
                 f"<That's|It is> {about(v)}{cash(v, c)} by then.", f"The value drops to {about(v)}{cash(v, c)}.",
                 f"So the {thing} is worth {about(v)}{cash(v, c)}.", f"{VV} falls to {about(v)}{cash(v, c)}."),
        follow=[lost, later],
        clarify=(spin(rng, f"I bought {an(thing)} {thing} for {VV}. What's it worth after {n} years?"),
                 spin(rng, "<How fast does it lose value|How much does it lose each year|What's the yearly loss in value>?"),
                 spin(rng, f"<{d}% a year.|About {d}% a year.|{d}% each year.>")),
    )


# ------------------------------------------------------------------------------------------------- price per 100 g

_GRAMS = [("chocolate", "bar", "g", [80, 125, 150, 180, 200, 250], (0.6, 2.5)), ("cheese", "pack", "g", [150, 200, 250, 300, 400, 500], (0.9, 3.5)),
          ("coffee", "bag", "g", [200, 250, 400, 500, 1000], (1, 4)), ("nuts", "bag", "g", [150, 200, 300, 500, 750], (0.8, 3)),
          ("tea", "box", "g", [50, 75, 125, 250], (1.5, 8)), ("shampoo", "bottle", "ml", [200, 250, 300, 400, 500], (0.5, 3)),
          ("olive oil", "bottle", "ml", [250, 500, 750, 1000], (0.6, 2)), ("yoghurt", "pot", "g", [150, 400, 500, 1000], (0.2, 0.9))]


@family("money", 2)
def price_per_100g(rng):
    c = cur(rng)
    prod, pack, unit, sizes, (ulo, uhi) = pick(rng, _GRAMS)
    w = pick(rng, sizes)
    u = F(rng.randint(round(ulo * 100), round(uhi * 100)), 100) * c.scale
    p = dec(w * u / 100, 1) + (F(9, 100) if c.sym != "kr" else 0)
    P = cash(p, c)
    v = p / w * 100
    label = f"per 100 {unit}"
    prog = pick(rng, [f"answer round({amt(p)} / {w} * 100, 2)", f"let price = {amt(p)}\nlet size = {w}\nanswer round(price / size * 100, 2)"])

    def per_kilo(r2):
        x = p / w * 1000
        big = "kg" if unit == "g" else "litre"
        return Problem(
            ask=one(r2, f"And per {big}?", f"What's that per {big}?", f"<How much|What> is it <for a|per> {big}?",
                    f"<And|What about> the price per {big}?", f"If I wanted a whole {big}, what would that cost?"),
            program=f"answer round({amt(p)} / {w} * 1000, 2)", expect=rnd(x),
            say=says(r2, f"That's {about(x)}{cash(x, c)} per {big}.", f"<It is|It works out to> {about(x)}{cash(x, c)} {an(big)} {big}."))

    def some(r2):
        g = pick(r2, [x for x in (50, 75, 120, 350, 600, 1500, 2000) if x != w])
        x = p / w * g
        return Problem(
            ask=one(r2, f"At that rate, what would {g} {unit} cost?", f"And {g} {unit}?", f"<How much|What> is {g} {unit} at the same price?",
                    f"<And|So> how much for {g} {unit}?", f"If I only need {g} {unit}, what's that worth?"),
            program=f"answer round({amt(p)} / {w} * {g}, 2)", expect=rnd(x),
            say=says(r2, f"{g} {unit} would cost {about(x)}{cash(x, c)}.", f"<That's|It is> {about(x)}{cash(x, c)}."))

    ask = pose(rng, [f"<{an(str(w)).capitalize()}|One> {w} {unit} {pack} of {prod} <costs|is|sells for> {P}", f"<The shop sells|I can get|There's> {an(str(w))} {w} {unit} {pack} of {prod} for {P}",
                     f"{cap(prod)} comes in {w} {unit} {pack}s at {P} <each|{an(pack)} {pack}>"][rng.randrange(3):][:1],
               [f"What's the price {label}?", f"How much is that {label}?", f"<What|How much> does it cost {label}?",
                f"What does that come to {label}?", f"What is that {label}, to compare with other brands?",
                f"Can you work out the price {label}?", f"How much am I paying {label}?"],
               [f"If {w} {unit} of {prod} costs {P}, what's the price {label}?",
                f"<Work out|Give me|Tell me> the price {label} for {prod} at {P} for {w} {unit}.",
                f"{cap(prod)}: {w} {unit} for {P}. How much is that {label}?",
                f"How much {label} is {prod} that sells at {P} for {w} {unit}?",
                f"<What's|What is> {P} for {w} {unit} of {prod}, {label}?",
                f"I want to compare prices {label}. {cap(prod)} is {P} for {w} {unit}. What is it {label}?"])
    return Problem(
        ask=ask, program=prog, expect=rnd(v),
        say=says(rng, f"That's {about(v)}{cash(v, c)} {label}.", f"It costs {about(v)}{cash(v, c)} {label}.", f"<The price is|It works out to> {about(v)}{cash(v, c)} {label}.",
                 f"It is {about(v)}{cash(v, c)} for each 100 {unit}.", f"So 100 {unit} costs {about(v)}{cash(v, c)}.", f"{cap(about(v))}{cash(v, c)} {label}."),
        follow=[per_kilo, some],
    )


# ------------------------------------------------------------------------------------------------- bulk price tiers

_BULK = [("T-shirt", "T-shirts", "a print shop", 6, 18), ("mug", "mugs", "a print shop", 4, 12), ("notebook", "notebooks", "a stationer", 2, 6),
         ("tote bag", "tote bags", "a supplier", 3, 9), ("plant pot", "plant pots", "a garden centre", 3, 10), ("cap", "caps", "a print shop", 5, 14)]


@family("money", 2)
def bulk_tiers(rng):
    c = cur(rng)
    one_, many, shop, lo, hi = pick(rng, _BULK)
    t1, t2 = pick(rng, [(10, 50), (10, 100), (12, 50), (20, 100), (25, 100), (5, 20)])
    p1 = price(rng, lo, hi, c)
    p2 = dec(p1 * F(rng.randint(80, 92), 100), 1)
    p3 = dec(p1 * F(rng.randint(65, 78), 100), 1)
    n = rng.choice([rng.randint(2, t1 - 1), rng.randint(t1, t2 - 1), rng.randint(t1, t2 - 1), rng.randint(t2, 3 * t2)])
    each = p3 if n >= t2 else p2 if n >= t1 else p1
    v = n * each
    A1, A2, A3 = cash(p1, c), cash(p2, c), cash(p3, c)
    prog = (f"let n = {n}\nlet each = if n >= {t2} then {amt(p3)} else if n >= {t1} then {amt(p2)} else {amt(p1)}\nanswer n * each")
    rules = f"{A1} each for fewer than {t1}, {A2} each for {t1} or more, and {A3} each for {t2} or more"

    def other(r2):
        m = r2.choice([k for k in (r2.randint(2, t1 - 1), r2.randint(t1, t2 - 1), r2.randint(t2, 3 * t2)) if k != n] or [n + 1])
        e2 = p3 if m >= t2 else p2 if m >= t1 else p1
        return Problem(
            ask=one(r2, f"And for {m}?", f"What if I order {m} instead?", f"<How much|What> would {m} {many} cost?",
                    f"<And|OK, and> if I <need|get> {m}?", f"What's the price of {m} of them?"),
            program=f"let n = {m}\nlet each = if n >= {t2} then {amt(p3)} else if n >= {t1} then {amt(p2)} else {amt(p1)}\nanswer n * each",
            expect=vnum(m * e2),
            say=says(r2, f"{m} cost {cash(m * e2, c)}.", f"<That's|It is> {cash(m * e2, c)} for {m}.", f"At {cash(e2, c)} each, {cash(m * e2, c)}."))

    fol = [other]
    if each != p1:
        def saving(r2):
            s = n * (p1 - each)
            return Problem(
                ask=one(r2, f"How much do I save compared with paying {A1} each?", "And how much does the bulk price save me?",
                        "<What|How much> is the saving over the full single price?", f"<And|So> what's the saving against {A1} each?",
                        "How much cheaper is that than buying them one at a time?"),
                program=f"answer {n} * {amt(p1)} - {n} * {amt(each)}", expect=vnum(s),
                say=says(r2, f"You save {cash(s, c)}.", f"<That's|It is> {cash(s, c)} less than at {A1} each."))
        fol.append(saving)

    I = pick(rng, ["I", "we"])
    ask = pose(rng, [f"{cap(shop)} <charges|sells {many} at> {rules}", f"{cap(I)} <need|want|are ordering> {n} {many}".replace("I <need|want|are ordering>", "I <need|want|am ordering>")],
               [f"What do {I} pay?", "How much is the order?", f"<What|How much> do {n} {many} cost?", "What does the order come to?",
                "How much will that be?", "What's the total for the order?", f"Can you work out the cost of {n}?"],
               [f"{cap(many)} cost {rules}. How much for {n}?",
                f"If {many} are {rules}, what do {n} cost?",
                f"<Work out|Calculate> the price of {n} {many} at {rules}.",
                f"How much are {n} {many}, if {shop} charges {rules}?",
                f"I'm ordering {n} {many}. The price is {rules}. What do I pay?",
                f"What's the bill for {n} {many}? {cap(shop)} charges {rules}."])
    return Problem(
        ask=ask, program=prog, expect=vnum(v),
        say=says(rng, f"{n} {many} cost {cash(v, c)}.", f"<That's|It is> {cash(v, c)} at {cash(each, c)} each.", f"The order comes to {cash(v, c)}.",
                 f"At {cash(each, c)} each, you pay {cash(v, c)}.", f"So the total is {cash(v, c)}.", f"{cash(v, c)} for the {n}."),
        follow=fol,
    )


# ------------------------------------------------------------------------------------------------- cashback

_SPENT = [("on groceries", 40, 260), ("on fuel", 30, 120), ("at a restaurant", 25, 140), ("on clothes", 30, 200), ("on train tickets", 15, 120),
          ("at the pharmacy", 8, 60), ("at a hardware store", 15, 180), ("online", 20, 250)]


@family("money", 2)
def cashback(rng):
    c = cur(rng)
    r = pct(rng, [0.5, 1, 1.5, 2, 3, 5])
    k = rng.randint(2, 4)
    rows = [(w, price(rng, lo, hi, c)) for w, lo, hi in rng.sample(_SPENT, k)]
    spent = sum(p for _, p in rows)
    terms = " + ".join(amt(p) for _, p in rows)
    lst = and_list([f"{cash(p, c)} {w}" for w, p in rows])
    v = spent * pf(r)
    prog = pick(rng, [f"answer round(({terms}) * {r}%, 2)", f"let spent = {terms}\nanswer round(spent * {r}%, 2)"])
    card = pick(rng, ["My card", "My credit card", "The card I use", "My bank card"])

    def total(r2):
        return Problem(
            ask=one(r2, "And how much did I spend in all?", "What's the total spending?", "<What|How much> did it all add up to?"),
            program=f"answer {terms}", expect=vnum(spent),
            say=says(r2, f"You spent {cash(spent, c)}.", f"<That's|It is> {cash(spent, c)} in all."))

    def year(r2):
        y = spent * pf(r) * 12
        return Problem(
            ask=one(r2, "And over a year, if every month is like that?", "What would that come to in 12 months?", "<How much|What> is that a year?"),
            program=f"answer round(({terms}) * {r}% * 12, 2)", expect=rnd(y),
            say=says(r2, f"Over a year that's {about(y)}{cash(y, c)}.", f"<About|Roughly> {cash(y, c)} a year." if about(y) else f"{cash(y, c)} a year."))

    def better(r2):
        q = pct(r2, [x for x in (1, 2, 3, 4, 5, 6, 8) if F(x) > F(r)])
        y = spent * pf(q)
        return Problem(
            ask=one(r2, f"And with a card that pays {q}%?", f"What if the cashback were {q}%?", f"<How much|What> would I get at {q}%?"),
            program=f"answer round(({terms}) * {q}%, 2)", expect=rnd(y),
            say=says(r2, f"At {q}% you'd get {about(y)}{cash(y, c)}.", f"<That's|It is> {about(y)}{cash(y, c)}."))

    ask = pose(rng, [f"{card} <gives|pays> {r}% cashback<| on everything>", f"This month I spent {lst}"],
               ["How much cashback do I get?", "What's my cashback?", "<How much|What> do I get back?", "What does the cashback come to?"],
               [f"With {r}% cashback, how much do I get back on {lst}?",
                f"If I spend {lst} on a card with {r}% cashback, what do I get back?",
                f"<Work out|Calculate> my {r}% cashback on {lst}."], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=rnd(v),
        say=says(rng, f"You get {about(v)}{cash(v, c)} back.", f"The cashback is {about(v)}{cash(v, c)}.", f"<That's|It is> {about(v)}{cash(v, c)} of cashback.",
                 f"{r}% of your spending is {about(v)}{cash(v, c)}.", f"So {about(v)}{cash(v, c)} comes back to you.", f"{cap(about(v))}{cash(v, c)}<| this month>."),
        follow=[total, year, better], keep=["cashback"],
        clarify=(spin(rng, f"This month I spent {lst}. How much cashback do I get?"),
                 spin(rng, "<What cashback rate does your card pay|What percent cashback do you get|What's the cashback rate>?"),
                 spin(rng, f"<{r}%.|It's {r}%.|{r}% on everything.>")),
    )


# ------------------------------------------------------------------------------------------------- profit from reselling

_RESALE = [("second-hand books", 1, 4, 3, 9), ("vinyl records", 3, 12, 8, 30), ("used phone cases", 1, 3, 4, 10),
           ("jars of homemade jam", 1.5, 3, 4, 8), ("concert T-shirts", 6, 12, 15, 30), ("houseplants", 2, 6, 6, 15),
           ("old comics", 0.5, 3, 2, 8), ("refurbished laptops", 120, 250, 220, 420)]


@family("money", 2)
def resale_profit(rng):
    c = cur(rng)
    what, blo, bhi, slo, shi = pick(rng, _RESALE)
    n = rng.randint(5, 80)
    buy = price(rng, blo, bhi, c)
    sell = price(rng, max(slo, float(buy / c.scale) * 1.2), max(shi, float(buy / c.scale) * 1.5), c)
    who, whose, s = person(rng)
    v = n * (sell - buy)
    Bu, Se = cash(buy, c), cash(sell, c)
    prog = pick(rng, [f"answer {n} * ({amt(sell)} - {amt(buy)})", f"let cost = {n} * {amt(buy)}\nlet sales = {n} * {amt(sell)}\nanswer sales - cost"])

    def part(r2):
        k = r2.randint(max(1, n // 3), n - 1)
        w = k * sell - n * buy
        return Problem(
            ask=one(r2, f"And if only {k} of them sell?", f"What if {who} only sell{s} {k}?", f"<What|How much> is the result if {k} sell?"),
            program=f"answer {k} * {amt(sell)} - {n} * {amt(buy)}", expect=vnum(w),
            say=says(r2, f"That's a profit of {cash(w, c)}." if w >= 0 else f"That's a loss of {cash(-w, c)}.",
                     f"<The profit is|Then the profit is> {cash(w, c)}." if w >= 0 else f"<Then it is|It ends up as> a loss of {cash(-w, c)}."))

    def each(r2):
        return Problem(
            ask=one(r2, "How much profit is that on each one?", "And the profit per item?", "<What|How much> does each one make?"),
            program=f"answer {amt(sell)} - {amt(buy)}", expect=vnum(sell - buy),
            say=says(r2, f"Each one makes {cash(sell - buy, c)}.", f"<That's|It is> {cash(sell - buy, c)} per item."))

    def fee(r2):
        f = pct(r2, [5, 8, 10, 12, 15])
        w = n * sell * (1 - pf(f)) - n * buy
        return Problem(
            ask=one(r2, f"And if the selling site keeps {f}% of each sale?", f"What's the profit after {an(f)} {f}% platform fee?",
                    f"<How much|What> is left if {f}% of the sales goes in fees?"),
            program=f"let sales = {n} * {amt(sell)} * (1 - {f}%)\nanswer round(sales - {n} * {amt(buy)}, 2)", expect=rnd(w),
            say=says(r2, f"After the fee the profit is {about(w)}{cash(w, c)}." if w >= 0 else f"After the fee it's a loss of {about(w)}{cash(-w, c)}.",
                     f"<That leaves|It leaves> {about(w)}{cash(w, c)}." if w >= 0 else f"That's a loss of {about(w)}{cash(-w, c)}."))

    ask = pose(rng, [f"{cap(who)} bought {n} {what} at {Bu} each", f"<They all sold|All of them sold|{cap(who) if who != 'I' else 'I'} sold them all> for {Se} each"],
               ["What's the profit?", f"How much {does(s)} {who} make?", "<What|How much> is the profit<| on the lot>?"],
               [f"If {who} buy{s} {n} {what} at {Bu} each and sell{s} them all at {Se} each, <what's the profit|how much is the profit>?",
                f"<Work out|Calculate> the profit on {n} {what} bought at {Bu} and sold at {Se} each.",
                f"How much profit on {n} {what} bought for {Bu} each and sold for {Se} each?"], shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=vnum(v),
        say=says(rng, f"The profit is {cash(v, c)}.", f"<That's|It is> {cash(v, c)} profit.", f"{cap(who) if who != 'I' else 'You'} make{s} {cash(v, c)}.",
                 f"So {cash(v, c)} is profit.", f"After paying {Bu} each, {cash(v, c)} is left over.", f"It comes to {cash(v, c)} in profit."),
        follow=[part, each, fee], keep=["profit"],
    )


# ------------------------------------------------------------------------------------------------- one person had an extra

_EXTRAS = ["a bottle of wine", "dessert", "two cocktails", "a steak instead of the set menu", "an extra pizza", "the champagne"]


@family("money", 2)
def extra_item_split(rng):
    c = cur(rng)
    n = rng.randint(3, 7)
    name = people(rng, 1)[0]
    x = price(rng, 6, 45, c)
    T = price(rng, 60, 400, c) + x
    extra = pick(rng, _EXTRAS)
    TT, X = cash(T, c), cash(x, c)
    i = ident(name)
    sh = (T - x) / n
    prog = f"let shared = ({amt(T)} - {amt(x)}) / {n}\nanswer (others: round(shared, 2), {i}: round(shared + {amt(x)}, 2))"
    expect = f"(others: {rnd(sh)}, {i}: {rnd(sh + x)})"

    def even(r2):
        w = T / n
        return Problem(
            ask=one(r2, "And if we just split it evenly?", "What would each pay with an even split?", "<How much|What> is it each if we ignore the extra?",
                    "<So|And> what if everyone pays the same?", "How much each if the whole bill is shared equally?"),
            program=f"answer round({amt(T)} / {n}, 2)", expect=rnd(w),
            say=says(r2, f"An even split is {about(w)}{cash(w, c)} each.", f"<That's|It is> {about(w)}{cash(w, c)} per person."))

    def tip(r2):
        q = pct(r2, [10, 12, 15, 20])
        w = (T - x) / n * (1 + pf(q))
        return Problem(
            ask=one(r2, f"And if everyone adds {q}% tip on their share, what do the others pay?", f"With {an(q)} {q}% tip on each share, how much do the others pay?",
                    f"What do the others pay with {an(q)} {q}% tip on top?", f"<And|What> with {q}% added for the tip, for the others?"),
            program=f"let shared = ({amt(T)} - {amt(x)}) / {n}\nanswer round(shared * (1 + {q}%), 2)", expect=rnd(w),
            say=says(r2, f"The others pay {about(w)}{cash(w, c)} each.", f"<That's|It is> {about(w)}{cash(w, c)} each for the others."))

    ask = pose(rng, [f"The bill for the {n} of us <came to|was> {TT}", f"{name} had {extra} for {X}<, which only {name} pays for| and pays for that alone>",
                     "We split the rest evenly"],
               ["What does everyone pay?", f"How much do {name} and the others each pay?", "<What|How much> does each of us owe?"],
               [f"{n} of us had dinner for {TT}. {name} had {extra} for {X} and pays for that alone; the rest is split evenly. What does each pay?",
                f"If {n} of us share {an(TT)} {TT} bill evenly, except {X} for {extra} that only {name} pays, <what does each pay|how much is each share>?"],
               shuffle=False)
    return Problem(
        ask=ask, program=prog, expect=expect,
        say=says(rng, f"The others pay {about(sh)}{cash(sh, c)} each and {name} pays {about(sh + x)}{cash(sh + x, c)}.",
                 f"{name} pays {about(sh + x)}{cash(sh + x, c)}; everyone else pays {about(sh)}{cash(sh, c)}.",
                 f"<It is|That's> {about(sh)}{cash(sh, c)} each, and {about(sh + x)}{cash(sh + x, c)} for {name}.",
                 f"So {name} owes {about(sh + x)}{cash(sh + x, c)} and the rest {about(sh)}{cash(sh, c)} each.",
                 f"With the extra, {name} pays {about(sh + x)}{cash(sh + x, c)}, the others {about(sh)}{cash(sh, c)}."),
        follow=[even, tip],
    )


# ------------------------------------------------------------------------------------------------- sharing the fuel

@family("money", 2)
def fuel_share(rng):
    c = pick(rng, [EUR, EUR, GBP, SEK, NOK, DKK])
    d = rng.randint(6, 90) * 10
    u = F(rng.randint(45, 95), 10)
    f = F(rng.randint(150, 210), 100) * c.scale if c.sym != "kr" else F(rng.randint(160, 230), 10)
    n = rng.randint(2, 5)
    U, FF = vnum(u), cash(f, c)
    litres = d * u / 100
    v = litres * f / n
    prog = pick(rng, [f"let litres = {d} * {U} / 100\nanswer round(litres * {amt(f)} / {n}, 2)",
                      f"answer round({d} * {U} / 100 * {amt(f)} / {n}, 2)"])

    def total(r2):
        w = litres * f
        return Problem(
            ask=one(r2, "And what does the fuel cost in total?", "How much is the whole fuel bill?", "<What|How much> is the fuel for the trip altogether?"),
            program=f"answer round({d} * {U} / 100 * {amt(f)}, 2)", expect=rnd(w),
            say=says(r2, f"The fuel costs {about(w)}{cash(w, c)} in total.", f"<That's|It is> {about(w)}{cash(w, c)} for the trip."))

    def back(r2):
        w = 2 * litres * f / n
        return Problem(
            ask=one(r2, "And for the return trip as well?", "What if we drive back too?", "<How much|What> each for there and back?"),
            program=f"answer round(2 * {d} * {U} / 100 * {amt(f)} / {n}, 2)", expect=rnd(w),
            say=says(r2, f"There and back, it's {about(w)}{cash(w, c)} each.", f"<That's|It is> {about(w)}{cash(w, c)} per person."))

    def used(r2):
        return Problem(
            ask=one(r2, "How many litres is that?", "And how much fuel do we use?", "<How much|What> fuel does the trip take, in litres?"),
            program=f"answer {d} * {U} / 100", expect=vnum(litres),
            say=says(r2, f"The trip takes {vnum(litres)} litres.", f"<That's|It is> {vnum(litres)} litres of fuel."))

    ask = pose(rng, [f"We're driving {d} km", f"The car uses {U} litres per 100 km", f"Fuel costs {FF} a litre",
                     f"There are {n} of us <splitting|sharing> the fuel"],
               ["How much does each of us pay for fuel?", "What's each person's share of the fuel?", "<How much|What> does the fuel cost each of us?"],
               [f"If {n} of us share the fuel for {d} km in a car that uses {U} litres per 100 km, with fuel at {FF} a litre, what does each pay?",
                f"<Work out|Calculate> the fuel cost per person: {d} km, {U} litres per 100 km, {FF} a litre, {n} people.",
                f"{cap(an(str(d)))} {d} km drive, a car that uses {U} L per 100 km and fuel at {FF} a litre: what's the share for each of {n} people?"])
    return Problem(
        ask=ask, program=prog, expect=rnd(v),
        say=says(rng, f"Each person pays {about(v)}{cash(v, c)} for fuel.", f"<That's|It is> {about(v)}{cash(v, c)} each.",
                 f"The fuel comes to {about(v)}{cash(v, c)} per person.", f"So each of the {n} puts in {about(v)}{cash(v, c)}.",
                 f"{cap(about(v))}{cash(v, c)} a head<| for the fuel>.", f"Split {n} ways, the fuel is {about(v)}{cash(v, c)} each."),
        follow=[total, back, used], keep=["fuel"],
        clarify=(spin(rng, f"We're driving {d} km in a car that uses {U} litres per 100 km, and {n} of us share the fuel. What does each pay?"),
                 spin(rng, "<What does fuel cost per litre|How much is a litre of fuel|What's the fuel price per litre>?"),
                 spin(rng, f"<{FF} a litre.|{FF}.|It's {FF} per litre.>")),
    )

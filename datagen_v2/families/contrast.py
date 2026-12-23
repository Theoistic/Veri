"""One situation, several questions: the facts stay and what is asked changes, so the program must follow the question.

A model that has only seen "600 litres, 70% full, how much is inside?" writes `600 * 70%` for every question about a
tank. Each family here draws one situation and one of its views (which facts the user gives), asks one of the questions
that view answers, and offers the others as follow-ups, so the same numbers meet different programs:

    A tank holds 600 litres and is 70% full. How much is inside?          answer 600 * 70%
    How much more can it hold?                                            answer 600 * (1 - 70%)
    It contains 420 litres and is 70% full. What is its capacity?         answer 420 / 70%
    It contains 420 litres out of 600. What percentage is full?           answer 420 / 600 * 100

What varies, by what a small model gets wrong: a relationship forwards and backwards (the part from the whole, the
whole from the part), what is used against what is left, a total against one share, what a percentage is a
percentage of, a conversion in both directions. Now and then the user also says a number the question does not need,
and after the first answer asks again with one of the conditions changed.

Every program is one plain `answer` line of at most 14 tokens (level 1, nano).
"""

from __future__ import annotations

from fractions import Fraction as F

import core
from core import Problem, an, family, pick, spin, vnum

ASIDE = 0.28  # how often the user also says a number that the question does not need


def ask_of(rng, given: str, q: str, aside: str = "") -> str:
    """The facts and the question as one text: the facts first, or now and then the question first. A number that
    does not matter comes after the facts."""
    told = f"{given} {aside}".strip()
    return spin(rng, f"{told} {q}" if rng.random() < 0.72 else f"{q} {told}")


def scene(rng, views, asides=(), revise=None):
    """A problem from one view of a situation. A view is (the facts as the user gives them, its questions); a question
    is (how it is asked first, how it is asked as a follow-up, the program, the answer as Veri prints it, the replies,
    and then, where there is one: how the answer comes about in words, a second program for the same answer).
    One question opens. What may follow: the view's other questions, one after another, or the opening question again
    with one condition changed by the family (`revise`). `asides` are sentences with a number the questions do not need. A user
    who says they were misunderstood meant one of the view's other questions (`Problem.meant`)."""
    given, questions = pick(rng, views)
    given = f"<{given}>"  # its wordings are alternatives: one is drawn
    aside = pick(rng, list(asides)) if asides and rng.random() < ASIDE else ""

    def made(j, asked, r, how="first"):
        q, f, program, value, say, *more = questions[j]
        rest = [k for k in range(len(questions)) if k != j and k not in asked]
        first = not asked and how == "first"
        p = Problem(
            ask=spin(r, q) if how == "meant" else ask_of(r, given, q, aside) if first else spin(r, f),
            program=program, expect=value if isinstance(value, str) else vnum(value), say=say,
            explain=[spin(r, more[0])] if more else [], other_way=more[1] if len(more) > 1 else "",
            follow=[] if how == "meant" else [(lambda r2, k=k: made(k, asked | {j}, r2, "follow")) for k in rest],
            meant=[] if how == "meant" else [(lambda r2, k=k: made(k, asked | {j}, r2, "meant")) for k in rest])
        if first and revise is not None:
            p.correct = lambda r2: revise(r2, j)
            p.follow.append(p.correct)
        return p

    return made(rng.randrange(len(questions)), frozenset(), rng)


def pc(x) -> str:
    return vnum(x)


# ------------------------------------------------------------------------------------------------- how full

FILL = [  # (thing, unit, verb for its size, full word, sizes to draw from)
    ("tank", "litres", "holds", "full", range(200, 2001, 20)), ("water butt", "litres", "holds", "full", range(100, 401, 20)),
    ("battery", "mAh", "stores", "charged", range(2000, 6001, 200)), ("hard drive", "GB", "holds", "full", range(240, 2001, 20)),
    ("car park", "spaces", "has", "full", range(100, 901, 20)), ("stadium", "seats", "has", "full", range(2000, 60001, 1000)),
    ("silo", "tonnes", "holds", "full", range(100, 801, 20)), ("pool", "litres", "holds", "full", range(20000, 80001, 2000)),
    ("fuel tank", "litres", "holds", "full", range(40, 121, 20)), ("warehouse", "pallets", "holds", "full", range(200, 3001, 100))]


@family("contrast", 1.4)
def how_full(rng):
    thing, unit, holds, full, sizes = pick(rng, FILL)
    c, p = pick(rng, list(sizes)), pick(rng, [5 * k for k in range(1, 20)])
    inside = F(c * p, 100)
    free = c - inside
    a = [(f"<The|A|My|Our> {thing} {holds} {c} {unit} and is {p}% {full}.|A {thing} that {holds} {c} {unit} is {p}% {full}.|"
          f"<The|My|Our> {thing} is {p}% {full}, and it {holds} {c} {unit} in all.|{p}% {full}: a {thing} that {holds} {c} {unit}.",
          [(f"<How much is <in it|inside>|How many {unit} are in it|What is in it right now|How much does it have in it now>?",
            f"<And how much is in it?|So how many {unit} are in it?|What is inside right now?|How much does that make inside?>",
            f"answer {c} * {p}%", inside,
            [f"{pc(inside)} {unit}.", f"There are {pc(inside)} {unit} in it.", f"It has {pc(inside)} {unit} in it right now.",
             f"That is {pc(inside)} {unit}.", f"{p}% of {c} is {pc(inside)} {unit}."],
            f"<It is {p}% {full}, so {p}% of the {c} {unit} are in it.|What is in it is {p}% of what it {holds}, and it {holds} {c} {unit}.>", f"answer {c} * {p} / 100"),
           (f"<How much more can it <hold|take>|How many {unit} are still free|How much room is left|What is still free in it>?",
            f"<And how much more can it take?|How much room is left?|So how many {unit} are still free?|And what is still free?|"
            f"How much more fits in?>",
            f"answer {c} * (1 - {p}%)", free,
            [f"{pc(free)} {unit} more.", f"There is room for {pc(free)} {unit} more.", f"It can take another {pc(free)} {unit}.",
             f"{pc(free)} {unit} are still free.", f"That leaves {pc(free)} {unit} of room."],
            f"<What is not {full} is still free: the whole {c} {unit} less the {p}%.|{p}% is taken, so the rest of the {c} {unit} is free.>", f"answer {c} - {c} * {p}%"),
           (f"<What percentage is still <empty|free>|How many percent of it is not {full}|What share of it is still free, in percent>?",
            f"<And what percentage is still free?|So how many percent is empty?|What percentage is left over?>",
            f"answer 100 - {p}", F(100 - p),
            [f"{100 - p}%.", f"{100 - p}% of it is still free.", f"That leaves {100 - p}%.", f"It is {100 - p}% empty."],
            f"<The part that is {full} and the part that is free make 100% together.|All of it is 100%, and {p}% is {full}.>")])]
    b = [(f"<The|A|My|Our> {thing} has {pc(inside)} {unit} in it and is {p}% {full}.|There are {pc(inside)} {unit} in <the|my|our> {thing}, "
          f"which makes it {p}% {full}.|At {p}% {full}, <the|my|our> {thing} has {pc(inside)} {unit} in it.",
          [(f"<What is its capacity|How much does it hold when it is {full}|How big is it|How many {unit} does it hold in all>?",
            f"<So what is its capacity?|And how much does it hold in all?|How big is it then?|What does it hold when it is {full}?>",
            f"answer {pc(inside)} / {p}%", F(c),
            [f"{c} {unit}.", f"It {holds} {c} {unit} in all.", f"Its capacity is {c} {unit}.", f"When it is {full} it has {c} {unit}.",
             f"That makes {c} {unit} in all."],
            f"<The {pc(inside)} {unit} are {p}% of the whole, so the whole is {pc(inside)} divided by {p}%.|{p}% of the capacity is {pc(inside)} {unit}, so I divide the {pc(inside)} by {p}%.>", f"answer {pc(inside)} * 100 / {p}"),
           (f"<How much more can it <hold|take>|How many more {unit} fit in|How much room is left>?",
            f"<And how much more fits in?|How much room is left?|So how many {unit} are still free?|And what can it still take?>",
            f"answer {pc(inside)} / {p}% - {pc(inside)}", free,
            [f"{pc(free)} {unit} more.", f"There is room for {pc(free)} {unit} more.", f"It can take another {pc(free)} {unit}.",
             f"{pc(free)} {unit} are still free."],
            f"<First the whole capacity, {pc(inside)} divided by {p}%, and then less the {pc(inside)} {unit} that are in it.|The capacity is {pc(inside)} divided by {p}%. Take off what is in it and the rest is free.>", f"answer {pc(inside)} * 100 / {p} - {pc(inside)}")])]
    d = [(f"<The|A|My|Our> {thing} has {pc(inside)} {unit} in it out of {c}.|<The|My|Our> {thing} {holds} {c} {unit}, and {pc(inside)} are in it.|"
          f"There are {pc(inside)} {unit} in a {thing} that {holds} {c}.|Of the {c} {unit} <the|my|our> {thing} {holds}, {pc(inside)} are in it.",
          [(f"<What percentage is {full}|How {full} is it, in percent|What percent of it is {full}|How many percent is that>?",
            f"<And what percentage is that?|So how {full} is it, in percent?|What percent is {full}?|How many percent does that make?>",
            f"answer {pc(inside)} / {c} * 100", F(p),
            [f"{p}%.", f"It is {p}% {full}.", f"That is {p}% of it.", f"{pc(inside)} out of {c} is {p}%."],
            f"<It is what is in it over what it {holds}, times 100 to make it a percentage.|{pc(inside)} out of {c} as a share, and times 100 for percent.>", f"answer {pc(inside)} * 100 / {c}"),
           (f"<How much more can it <hold|take>|How many {unit} are still free|How much room is left>?",
            f"<And how much more fits in?|How much room is left?|So how many {unit} are still free?|And what can it still take?>",
            f"answer {c} - {pc(inside)}", free,
            [f"{pc(free)} {unit} more.", f"There is room for {pc(free)} {unit} more.", f"It can take another {pc(free)} {unit}.",
             f"{pc(free)} {unit} are still free."],
            f"<What it {holds} less what is in it.|The room left is the {c} it {holds} minus the {pc(inside)} in it.>"),
           (f"<What percentage is still <empty|free>|How many percent of it is not {full}>?",
            f"<And what percentage is still free?|So how many percent is empty?|What percentage is left over?>",
            f"answer ({c} - {pc(inside)}) / {c} * 100", F(100 - p),
            [f"{100 - p}%.", f"{100 - p}% of it is still free.", f"That leaves {100 - p}%.", f"It is {100 - p}% empty."],
            f"<The free part is {c} - {pc(inside)}. That over the {c} it {holds}, times 100, is the percentage.|What is free, {c} - {pc(inside)}, as a share of the whole {c}, times 100 for percent.>", f"answer 100 - {pc(inside)} / {c} * 100")])]
    return scene(rng, a * 2 + b + d, [
        f"It is {rng.randint(2, 30)} years old.", f"I checked it at {rng.randint(1, 12)} o'clock.", f"It was put in {rng.randint(2, 25)} years ago.",
        f"The last check was {rng.randint(2, 28)} days ago.", f"It sits {rng.randint(2, 90)} metres from the gate."])


# ------------------------------------------------------------------------------------------------- a part gone

GONE = [  # (what there was, the unit, what happened to the part, sizes)
    ("stock", "items", "sold", "I"), ("book", "pages", "read", "I"), ("trip", "km", "driven", "we"),
    ("savings", "euros", "spent", "I"), ("bag of sweets", "sweets", "given away", "I"), ("field", "rows", "ploughed", "we"),
    ("order", "boxes", "packed", "we"), ("fence", "panels", "painted", "I"), ("course", "lessons", "done", "I")]
PARTS = [(1, 2), (1, 3), (2, 3), (1, 4), (3, 4), (1, 5), (2, 5), (3, 5), (4, 5), (1, 6), (5, 6), (3, 8), (5, 8), (3, 10), (7, 10)]


@family("contrast", 1.4)
def part_gone(rng):
    what, unit, done, who = pick(rng, GONE)
    a, b = pick(rng, PARTS)
    total = b * rng.randint(2, 60)
    gone = F(total * a, b)
    left = total - gone
    have = "have" if who in ("I", "we") else "has"
    fr = f"{a}/{b}"
    va = [(f"<The|My|Our> {what} is {total} {unit}, and {who} {have} {done} {fr} of it.|{who.capitalize() if who != 'I' else 'I'} {have} {done} {fr} of "
           f"<the|my|our> {what} of {total} {unit}.|Of the {total} {unit} in <the|my|our> {what}, {fr} are {done}.",
           [(f"<How many {unit} are {done}|How many {unit} is that|How much of it is {done}, in {unit}>?",
             f"<And how many {unit} are {done}?|So how many is that?|How many {unit} does that make?|What is {done} then?>",
             f"answer {total} * {fr}", gone,
             [f"{pc(gone)} {unit}.", f"{pc(gone)} {unit} are {done}.", f"That is {pc(gone)} {unit}.", f"{fr} of {total} is {pc(gone)} {unit}."],
            f"<{fr} of the {total} {unit} are {done}, so it is {total} times {fr}.|The part that is {done} is {fr} of the whole {total} {unit}.>", f"answer {total} / {b} * {a}" if a != 1 else f"answer {total} / {b}"),
            (f"<How many {unit} are left|How much is still to go|How many {unit} are not {done} yet|What is left>?",
             f"<And how many are left?|So what is still to go?|How many {unit} are not {done} yet?|And what is left?|How much is there still?>",
             f"answer {total} * (1 - {fr})", left,
             [f"{pc(left)} {unit}.", f"{pc(left)} {unit} are left.", f"There are {pc(left)} {unit} still to go.", f"That leaves {pc(left)} {unit}."],
            f"<{fr} are {done}, so what is left is the rest of the {total} {unit}: 1 - {fr} of them.|What is left is the whole {total} {unit} less the {fr} that are {done}.>", f"answer {total} - {total} * {fr}")])]
    vb = [(f"{who.capitalize() if who != 'I' else 'I'} {have} {done} {fr} of <the|my|our> {what}, and {pc(left)} {unit} are left.|"
           f"With {fr} of <the|my|our> {what} {done}, there are {pc(left)} {unit} left.|{pc(left)} {unit} are left after {fr} of <the|my|our> {what} "
           f"{'were' if unit != 'km' else 'was'} {done}.",
           [(f"<How many {unit} were there to begin with|How big is the whole {what}|How many {unit} is it in all|What did it start at>?",
             f"<So how many were there to begin with?|And how big is the whole {what}?|How many is that in all?|What did it start at?>",
             f"answer {pc(left)} / (1 - {fr})", F(total),
             [f"{total} {unit}.", f"There were {total} {unit} to begin with.", f"The whole {what} is {total} {unit}.", f"It started at {total} {unit}."],
            f"<The {pc(left)} {unit} that are left are the part that is not {done}, which is 1 - {fr} of the whole. So I divide by that.|With {fr} {done}, the {pc(left)} {unit} left are 1 - {fr} of the whole.>"),
            (f"<How many {unit} are {done}|How much is {done} so far, in {unit}>?",
             f"<And how many are {done}?|So how much is {done} so far?|How many {unit} does that make {done}?>",
             f"answer {pc(left)} / (1 - {fr}) - {pc(left)}", gone,
             [f"{pc(gone)} {unit}.", f"{pc(gone)} {unit} are {done}.", f"That is {pc(gone)} {unit} {done}.", f"So far {pc(gone)} {unit}."],
            f"<First the whole, {pc(left)} divided by 1 - {fr}, and then less the {pc(left)} {unit} that are left.|What is {done} is the whole minus the {pc(left)} {unit} left, and the whole is {pc(left)} divided by 1 - {fr}.>")])]
    vc = [(f"{who.capitalize() if who != 'I' else 'I'} {have} {done} {pc(gone)} {unit}, which is {fr} of <the|my|our> {what}.|"
           f"{pc(gone)} {unit} are {done}, and that is {fr} of <the|my|our> {what}.|{fr} of <the|my|our> {what} comes to {pc(gone)} {unit}, all {done}.",
           [(f"<How many {unit} is the whole {what}|How big is the {what} in all|How many {unit} are there altogether>?",
             f"<So how big is the whole {what}?|And how many is that altogether?|How many {unit} are there in all?>",
             f"answer {pc(gone)} / ({fr})", F(total),
             [f"{total} {unit}.", f"The whole {what} is {total} {unit}.", f"There are {total} {unit} altogether.", f"In all, {total} {unit}."],
            f"<The {pc(gone)} {unit} are {fr} of the whole, so the whole is {pc(gone)} divided by {fr}.|{fr} of the whole comes to {pc(gone)} {unit}, so I divide the {pc(gone)} by {fr}.>", f"answer {pc(gone)} * {b} / {a}" if a != 1 else f"answer {pc(gone)} * {b}"),
            (f"<How many {unit} are left|How much is still to go|What is left>?",
             f"<And how many are left?|So what is still to go?|How many {unit} are not {done} yet?|And what is left?>",
             f"answer {pc(gone)} / ({fr}) - {pc(gone)}", left,
             [f"{pc(left)} {unit}.", f"{pc(left)} {unit} are left.", f"There are {pc(left)} {unit} still to go.", f"That leaves {pc(left)} {unit}."],
            f"<First the whole, {pc(gone)} divided by {fr}, and then less the {pc(gone)} {unit} that are {done}.|The whole is {pc(gone)} divided by {fr}. Take off what is {done}, and the rest is left.>")])]
    return scene(rng, va * 2 + vb + vc, [
        f"It has taken {rng.randint(2, 30)} days so far.", f"I started {rng.randint(2, 12)} weeks ago.", f"This is my {pick(rng, ['2nd', '3rd', '4th'])} go at it.",
        f"It was {rng.randint(1, 35)} degrees out today."])


# ------------------------------------------------------------------------------------------------- a price cut

GOODS = ["jacket", "bike", "sofa", "laptop", "tent", "pair of boots", "guitar", "coat", "armchair", "phone", "suitcase", "lamp"]


@family("contrast", 1.3)
def price_cut(rng):
    what = pick(rng, GOODS)
    price, d = 20 * rng.randint(2, 60), pick(rng, [10, 15, 20, 25, 30, 40, 50])
    off = F(price * d, 100)
    pay = price - off
    a = "a" if not what.startswith(("a", "e", "i", "o", "u")) else "an"
    va = [(f"<{an(what).capitalize()}|The> {what} costs {price} and <is {d}% off|has {d}% off|is reduced by {d}%>.|There is {d}% off {a} {what} that costs {price}.|"
           f"{a.capitalize()} {what} priced at {price} is in the sale at {d}% off.",
           [(f"<How much do I save|What is the discount worth|How much comes off|How much is taken off>?",
             f"<And how much do I save?|So what is the discount worth?|How much comes off then?|What does that take off?>",
             f"answer {price} * {d}%", off,
             [f"{pc(off)}.", f"You save {pc(off)}.", f"The discount is worth {pc(off)}.", f"{pc(off)} comes off.", f"{d}% of {price} is {pc(off)}."],
            f"<The discount is {d}% of the price of {price}.|{d}% comes off, and {d}% of {price} is the saving.>", f"answer {price} * {d} / 100"),
            (f"<What do I pay|What is the sale price|How much is it now|What does it cost after the discount>?",
             f"<And what do I pay?|So what is the sale price?|How much is it now?|What does it cost after that?|And the price to pay?>",
             f"answer {price} * (1 - {d}%)", pay,
             [f"{pc(pay)}.", f"You pay {pc(pay)}.", f"The sale price is {pc(pay)}.", f"It costs {pc(pay)} now.", f"After the discount it is {pc(pay)}."],
            f"<With {d}% off you pay the rest of the {price}: 1 - {d}% of it.|You pay the price less the discount, so {price} times what is left after {d}%.>", f"answer {price} - {price} * {d}%")])]
    vb = [(f"<{an(what).capitalize()}|The> {what} costs {pc(pay)} after {d}% off.|With {d}% off, <{an(what)}|the> {what} comes to {pc(pay)}.|I paid {pc(pay)} for {a} {what} "
           f"that was {d}% off.",
           [(f"<What was the price before|What did it cost before the discount|What was the full price|How much was it to begin with>?",
             f"<So what was the price before?|And what did it cost at full price?|What was it to begin with?>",
             f"answer {pc(pay)} / (1 - {d}%)", F(price),
             [f"{price}.", f"It cost {price} before.", f"The full price was {price}.", f"Before the discount it was {price}."],
            f"<The {pc(pay)} is what is left after {d}% came off, so it is 1 - {d}% of the full price. I divide by that.|After {d}% off, {pc(pay)} is the remaining share of the full price, so the full price is {pc(pay)} divided by 1 - {d}%.>"),
            (f"<How much did I save|How much came off|What was the discount worth>?",
             f"<And how much did I save?|So how much came off?|What was the discount worth?>",
             f"answer {pc(pay)} / (1 - {d}%) - {pc(pay)}", off,
             [f"{pc(off)}.", f"You saved {pc(off)}.", f"{pc(off)} came off.", f"The discount was worth {pc(off)}."],
            f"<First the full price, {pc(pay)} divided by 1 - {d}%, and then less the {pc(pay)} that was paid.|The saving is the full price minus the {pc(pay)} paid, and the full price is {pc(pay)} divided by 1 - {d}%.>")])]
    vc = [(f"<{an(what).capitalize()}|The> {what} was {price} and is now {pc(pay)}.|{a.capitalize()} {what} went from {price} down to {pc(pay)}.|I paid {pc(pay)} for {a} "
           f"{what} that used to cost {price}.",
           [(f"<What percentage is off|How many percent was it reduced by|What is the discount in percent|How big is the cut, in percent>?",
             f"<And what percentage is that?|So how many percent is off?|What is the discount in percent?>",
             f"answer ({price} - {pc(pay)}) / {price} * 100", F(d),
             [f"{d}%.", f"It is {d}% off.", f"That is a cut of {d}%.", f"The discount is {d}%."],
            f"<The cut is {price} - {pc(pay)}. As a share of the old price of {price}, times 100, that is the percentage.|What came off, {price} - {pc(pay)}, over the price before, times 100 for percent.>", f"answer 100 - {pc(pay)} / {price} * 100"),
            (f"<How much is saved|How much came off|What is the difference>?",
             f"<And how much is saved?|So how much came off?|What is the difference?>",
             f"answer {price} - {pc(pay)}", off,
             [f"{pc(off)}.", f"{pc(off)} is saved.", f"{pc(off)} came off.", f"The difference is {pc(off)}."],
            f"<The price before less the price now.|{price} before and {pc(pay)} now: the difference is what came off.>")])]
    return scene(rng, va * 2 + vb + vc, [
        f"The sale ends in {rng.randint(2, 14)} days.", f"The shop is {rng.randint(2, 40)} minutes away.", f"It comes with a {rng.randint(2, 5)} year guarantee.",
        f"There were {rng.randint(2, 12)} of them left.", f"I have wanted one for {rng.randint(2, 9)} months."])


# ------------------------------------------------------------------------------------------------- a bill with a tip

@family("contrast", 1.1)
def bill_and_tip(rng):
    n, t = rng.randint(2, 8), pick(rng, [10, 15, 20, 25])
    bill = 20 * n * rng.randint(1, 6)
    tip = F(bill * t, 100)
    total = bill + tip
    each, each_bare = total / n, F(bill, n)
    where = pick(rng, ["restaurant", "cafe", "pub", "pizza place", "bistro"])
    va = [(f"The bill at the {where} is {bill} and we add a {t}% tip. There are {n} of us.|{n} of us ate at the {where}: the bill is {bill}, "
           f"and we tip {t}%.|We are {n}, the {where} bill is {bill}, and we want to leave {t}% as a tip.",
           [(f"<How much is the tip|What does the tip come to|How much do we leave as a tip>?",
             f"<And how much is the tip?|So what does the tip come to?|What do we leave as a tip?>",
             f"answer {bill} * {t}%", tip,
             [f"{pc(tip)}.", f"The tip is {pc(tip)}.", f"You leave {pc(tip)} as a tip.", f"{t}% of {bill} is {pc(tip)}."],
            f"<The tip is {t}% of the bill of {bill}.|{t}% of the {bill} on the bill goes as a tip.>", f"answer {bill} * {t} / 100"),
            (f"<What is the total with the tip|How much do we pay in all|What does it come to with the tip>?",
             f"<And the total with the tip?|So how much is it in all?|What does it come to with the tip?|And all together?>",
             f"answer {bill} * (1 + {t}%)", total,
             [f"{pc(total)}.", f"With the tip it is {pc(total)}.", f"You pay {pc(total)} in all.", f"It comes to {pc(total)}."],
            f"<The bill plus {t}% of it: that is {bill} times 1 + {t}%.|You pay the bill of {bill} and the tip of {t}% on top.>", f"answer {bill} + {bill} * {t}%"),
            (f"<How much does each of us pay, tip included|What is each person's share with the tip|How much is it each, with the tip>?",
             f"<And how much is that each?|So what does each of us pay with the tip?|What is each person's share?>",
             f"answer {bill} * (1 + {t}%) / {n}", each,
             [f"{pc(each)} each.", f"Each of you pays {pc(each)}.", f"That is {pc(each)} a head.", f"It is {pc(each)} each with the tip."],
            f"<The bill with the {t}% tip on top, shared between the {n} of you.|First the total with the tip, {bill} times 1 + {t}%, then divided by {n}.>", f"answer ({bill} + {bill} * {t}%) / {n}"),
            (f"<How much is it each before the tip|What is each person's share of the bill alone|How much each without the tip>?",
             f"<And each before the tip?|So what is it each without the tip?|What is each share of the bill alone?>",
             f"answer {bill} / {n}", each_bare,
             [f"{pc(each_bare)} each.", f"Each of you owes {pc(each_bare)} before the tip.", f"That is {pc(each_bare)} a head without the tip."],
            f"<Only the bill of {bill}, shared between {n}: the tip is left out.|Before the tip it is just {bill} divided by the {n} of you.>")])]
    vb = [(f"We paid {pc(total)} at the {where}, and that had a {t}% tip in it.|The {where} came to {pc(total)} with a {t}% tip.|"
           f"{pc(total)} in all at the {where}, {t}% tip included.",
           [(f"<What was the bill before the tip|How much was the bill alone|What did the food cost without the tip>?",
             f"<So what was the bill before the tip?|And the bill alone?|What was it without the tip?>",
             f"answer {pc(total)} / (1 + {t}%)", F(bill),
             [f"{bill}.", f"The bill was {bill} before the tip.", f"Without the tip it was {bill}.", f"The bill alone was {bill}."],
            f"<The {pc(total)} is the bill with {t}% on top, so it is 1 + {t}% of the bill. I divide by that.|The total holds the bill and a {t}% tip, so the bill is {pc(total)} divided by 1 + {t}%.>"),
            (f"<How much was the tip|What did the tip come to|How much of that was the tip>?",
             f"<And how much was the tip?|So what did the tip come to?|How much of it was the tip?>",
             f"answer {pc(total)} - {pc(total)} / (1 + {t}%)", tip,
             [f"{pc(tip)}.", f"The tip was {pc(tip)}.", f"{pc(tip)} of it was the tip.", f"You left {pc(tip)} as a tip."],
            f"<The tip is the total less the bill, and the bill is {pc(total)} divided by 1 + {t}%.|First the bill alone, {pc(total)} divided by 1 + {t}%, then the {pc(total)} minus that.>")])]
    return scene(rng, va * 2 + vb, [
        f"We waited {rng.randint(5, 40)} minutes for a table.", f"It was table {rng.randint(2, 30)}.", f"We stayed for {rng.randint(2, 4)} hours.",
        f"The place is {rng.randint(2, 30)} years old."])


# ------------------------------------------------------------------------------------------------- what the nights cost

@family("contrast", 1.1)
def nights_and_tax(rng):
    nights, people = rng.randint(2, 9), rng.randint(2, 5)
    rate = 5 * rng.randint(12, 50)
    tax = F(rng.randint(2, 12), 2)
    room, taxes = nights * rate, tax * people * nights
    total = room + taxes
    place = pick(rng, ["hotel", "guest house", "hostel", "holiday flat", "campsite", "lodge"])
    v = [(f"<The|Our> {place} is {rate} a night for {nights} nights, and there is a tax of {pc(tax)} per person per night. There are {people} of us.|"
          f"{people} of us are staying {nights} nights at a {place}: {rate} a night for the room, and a tax of {pc(tax)} per person per night.|"
          f"We booked {nights} nights at {rate} a night. On top comes a tax of {pc(tax)} a person a night, and we are {people}.",
          [(f"<What does the room cost|How much is the room alone|What do the nights cost without the tax>?",
            f"<And the room alone?|So what do the nights cost without the tax?|How much is the room by itself?>",
            f"answer {nights} * {rate}", F(room),
            [f"{room}.", f"The room is {room}.", f"The nights cost {room} without the tax.", f"{nights} nights at {rate} is {room}."],
            f"<The room is {rate} a night for {nights} nights. The tax is not part of it.|{nights} nights at {rate} each, without the tax.>"),
           (f"<How much is the tax in all|What does the tax come to|How much tax do we pay>?",
            f"<And how much is the tax?|So what does the tax come to?|How much tax is that in all?>",
            f"answer {pc(tax)} * {people} * {nights}", taxes,
            [f"{pc(taxes)}.", f"The tax comes to {pc(taxes)}.", f"You pay {pc(taxes)} in tax.", f"That is {pc(taxes)} of tax."],
            f"<The tax is {pc(tax)} for each person each night: {people} people and {nights} nights.|{pc(tax)} per person per night, times {people} people, times {nights} nights.>"),
           (f"<What is the total with the tax|How much do we pay in all|What does the stay cost, tax included>?",
            f"<And the total with the tax?|So how much is it in all?|What does the stay cost with the tax?|And all together?>",
            f"answer {nights} * {rate} + {pc(tax)} * {people} * {nights}", total,
            [f"{pc(total)}.", f"With the tax it is {pc(total)}.", f"You pay {pc(total)} in all.", f"The stay costs {pc(total)}."],
            f"<The room, {nights} nights at {rate}, plus the tax, {pc(tax)} for each of {people} people on each of the {nights} nights.|Two parts: the {nights} nights at {rate} each, and the tax of {pc(tax)} per person per night for {people} people.>"),
           (f"<How much is the room per person|What is each person's share of the room|How much does each of us pay for the room>?",
            f"<And the room per person?|So what is each share of the room?|How much is the room each?>",
            f"answer {nights} * {rate} / {people}", F(room, people),
            [f"{pc(F(room, people))} each.", f"The room is {pc(F(room, people))} a person.", f"Each of you pays {pc(F(room, people))} for the room."],
            f"<The room costs {nights} times {rate}, shared between {people} people.|The room for {nights} nights at {rate}, divided by the {people} of you.>")])]
    def revise(r2, j):
        n = pick(r2, [x for x in range(2, 12) if x != nights])
        lodging, fees = n * rate, n * people * tax
        expr, result, label = [
            (f"{n} * {rate}", lodging, "room cost"),
            (f"{pc(tax)} * {people} * {n}", fees, "tax"),
            (f"{n} * {rate} + {pc(tax)} * {people} * {n}", lodging + fees, "total including tax"),
            (f"{n} * {rate} / {people}", F(lodging, people), "room cost per person"),
        ][j]
        return Problem(ask=[f"I meant {n} nights, not {nights}.", f"Make that {n} nights."],
                       program=f"answer {expr}", expect=pc(result),
                       say=[f"For {n} nights the {label} is {pc(result)}.", f"The {label} is {pc(result)}."])

    return scene(rng, v, [
        f"Our room is on floor {rng.randint(2, 12)}.", f"The place is {rng.randint(2, 30)} km from the station.", f"Breakfast is from {rng.randint(6, 9)} o'clock.",
        f"We booked {rng.randint(2, 9)} weeks ahead."], revise=revise)


# ------------------------------------------------------------------------------------------------- what is left of a balance

@family("contrast", 1.3)
def balance_left(rng):
    thing, use, one = pick(rng, [("phone credit", "texts", "a call"), ("print card", "pages", "a binding"), ("lunch card", "coffees", "a meal"),
                                 ("game wallet", "skins", "a season pass"), ("copy budget", "copies", "a poster"),
                                 ("travel card", "rides", "a day pass")])
    n = rng.randint(3, 40)
    each = F(rng.randint(1, 30), 10)
    extra = F(rng.randint(2, 30), 2)
    used = n * each
    start = (used + extra).__ceil__() + rng.randint(1, 20)
    left = start - used - extra
    va = [(f"My {thing} was {start}. I <used|paid for> {n} {use} at {pc(each)} each and {one} that cost {pc(extra)}.|I started with {start} on my {thing}, "
           f"then {n} {use} at {pc(each)} each and {one} for {pc(extra)}.|{n} {use} at {pc(each)} each and {one} at {pc(extra)} came off my {thing} of {start}.",
           [(f"<What is left|How much is left on it|What do I still have|How much remains>?",
             f"<And what is left?|So how much is still on it?|What do I still have?|How much remains then?>",
             f"answer {start} - {n} * {pc(each)} - {pc(extra)}", left,
             [f"{pc(left)}.", f"{pc(left)} is left.", f"You still have {pc(left)}.", f"That leaves {pc(left)} on it."],
            f"<From the {start} I take the {n} {use} at {pc(each)} each and the {pc(extra)} for {one}.|The {start} you started with, less {n} times {pc(each)}, less {pc(extra)}.>"),
            (f"<How much did I spend in all|What did it all cost|How much came off in total>?",
             f"<And how much did I spend in all?|So what did it all cost?|How much came off in total?>",
             f"answer {n} * {pc(each)} + {pc(extra)}", used + extra,
             [f"{pc(used + extra)}.", f"You spent {pc(used + extra)} in all.", f"It all cost {pc(used + extra)}.", f"{pc(used + extra)} came off."],
            f"<What came off: {n} {use} at {pc(each)} each, plus {pc(extra)} for {one}.|{n} times {pc(each)} for the {use}, and {pc(extra)} on top.>"),
            (f"<How much did the {use} cost|What did the {use} alone come to|How much went on the {use}>?",
             f"<And the {use} alone?|So what did the {use} come to?|How much went on the {use}?>",
             f"answer {n} * {pc(each)}", used,
             [f"{pc(used)}.", f"The {use} cost {pc(used)}.", f"{pc(used)} went on the {use}.", f"{n} {use} at {pc(each)} is {pc(used)}."],
            f"<Only the {use}: {n} of them at {pc(each)} each.|{n} {use} at {pc(each)} each, without {one}.>")])]
    vb = [(f"After {n} {use} at {pc(each)} each and {one} that cost {pc(extra)}, I have {pc(left)} left on my {thing}.|{pc(left)} is left on my {thing} "
           f"after {n} {use} at {pc(each)} each and {one} for {pc(extra)}.",
           [(f"<What did I start with|How much was on it before|What was the {thing} to begin with>?",
             f"<So what did I start with?|And how much was on it before?|What was it to begin with?>",
             f"answer {pc(left)} + {n} * {pc(each)} + {pc(extra)}", F(start),
             [f"{start}.", f"You started with {start}.", f"There was {start} on it before.", f"It was {start} to begin with."],
            f"<What is left plus all that came off: the {pc(left)}, the {n} {use} at {pc(each)} each and the {pc(extra)}.|I add what was spent back to the {pc(left)} that is left: {n} times {pc(each)}, and {pc(extra)}.>"),
            (f"<How much did I spend in all|What did it all cost>?",
             f"<And how much did I spend in all?|So what did it all cost?|How much came off in total?>",
             f"answer {n} * {pc(each)} + {pc(extra)}", used + extra,
             [f"{pc(used + extra)}.", f"You spent {pc(used + extra)} in all.", f"It all cost {pc(used + extra)}."],
            f"<What came off: {n} {use} at {pc(each)} each, plus {pc(extra)} for {one}.|{n} times {pc(each)} for the {use}, and {pc(extra)} on top.>")])]
    return scene(rng, va * 2 + vb, [
        f"I have had the card for {rng.randint(2, 9)} years.", f"The last top-up was {rng.randint(2, 28)} days ago.", f"It runs out in {rng.randint(2, 11)} months."])


# ------------------------------------------------------------------------------------------------- topping up

@family("contrast", 1.1)
def topped_up(rng):
    thing, unit = pick(rng, [("fuel tank", "litres"), ("water tank", "litres"), ("rain barrel", "litres"), ("oil tank", "litres"),
                             ("grain bin", "kg"), ("feed hopper", "kg"), ("coffee urn", "cups")])
    b = pick(rng, [2, 3, 4, 5])
    cap = b * rng.randint(5, 60)
    before = cap // b
    add = rng.randint(1, cap - before)
    now, room = before + add, cap - before - add
    part = {2: "half", 3: "one third", 4: "one quarter", 5: "one fifth"}[b]
    v = [(f"<The|My|Our> {thing} holds {cap} {unit} and is 1/{b} full. I <put|pour> in another {add} {unit}.|<The|My|Our> {cap}-{unit[:-1] if unit.endswith('s') else unit} {thing} "
          f"is 1/{b} full, and {add} {unit} more go in.|<The|My> {thing} takes {cap} {unit}. It was 1/{b} full, then I added {add} {unit}.",
          [(f"<How much is in it now|How many {unit} are in it now|What does it hold now>?",
            f"<And how much is in it now?|So how many {unit} are in it now?|What is in it after that?>",
            f"answer {cap} / {b} + {add}", F(now),
            [f"{now} {unit}.", f"There are {now} {unit} in it now.", f"It has {now} {unit} in it after that.", f"That makes {now} {unit}."],
            f"<It was {part} full, so {cap} divided by {b} was in it, and {add} {unit} went in on top.|It held {cap} divided by {b} before, and then came {add} more.>"),
           (f"<How much more can it take now|How much room is left|How many {unit} still fit in>?",
            f"<And how much more can it take?|So how much room is left?|How many {unit} still fit in?|What is still free?>",
            f"answer {cap} - {cap} / {b} - {add}", F(room),
            [f"{room} {unit}.", f"There is room for {room} {unit} more.", f"It can take another {room} {unit}.", f"{room} {unit} still fit in."],
            f"<From the {cap} {unit} it holds I take what was in it, {cap} divided by {b}, and the {add} that went in.|The whole {cap}, less the {part} that was in it, which is {cap} divided by {b}, less the {add} added.>"),
           (f"<How much was in it before I added any|How many {unit} were in it to begin with|What did it hold before>?",
            f"<And how much was in it before?|So what was in it to begin with?|What did it hold before I added any?>",
            f"answer {cap} / {b}", F(before),
            [f"{before} {unit}.", f"There were {before} {unit} in it before.", f"It held {before} {unit} to begin with.", f"Before I added any, {before} {unit}."],
            f"<It was {part} full, so {cap} divided by {b}. What was added does not count here.|{part.capitalize()} of the {cap} {unit} it holds: {cap} divided by {b}.>")])]
    def revise(r2, j):
        # A multiple of b keeps the initial amount integral. A larger capacity always fits the addition.
        size = cap + b * r2.randint(1, 12)
        initial = size // b
        expr, value, context = [
            (f"{size} / {b} + {add}", initial + add, "in it now"),
            (f"{size} - {size} / {b} - {add}", size - initial - add, "of room left"),
            (f"{size} / {b}", initial, "in it before the addition"),
        ][j]
        return Problem(ask=[f"The capacity is {size} {unit}, not {cap}.", f"It actually holds {size} {unit} in all."],
                       program=f"answer {expr}", expect=str(value), say=[f"{value} {unit} {context}."])

    return scene(rng, v, [
        f"It is {rng.randint(2, 30)} years old.", f"That took me {rng.randint(3, 40)} minutes.", f"It stands {rng.randint(2, 60)} metres from the house."], revise=revise)


# ------------------------------------------------------------------------------------------------- each side

@family("contrast", 1.0)
def on_each_side(rng):
    skin = pick(rng, ["bar", "street", "aisle", "table"])
    if skin == "bar":
        mid, x, y = pick(rng, [10, 15, 20]), pick(rng, [5, 10, 15, 20, 25]), pick(rng, [1.25, 2.5, 5, 10])
        x, y = F(str(x)), F(str(y))
        given = (f"The bar weighs {mid} kg, and on each side there is a {pc(x)} kg plate and a {pc(y)} kg plate.|A {mid} kg bar has a {pc(x)} kg plate and a "
                 f"{pc(y)} kg plate on each side.|On each side of a {mid} kg bar I put a {pc(x)} kg plate and a {pc(y)} kg plate.")
        unit, whole, side, both = "kg", "the whole thing weigh", "one side hold", "the plates weigh without the bar"
    elif skin == "street":
        mid, x, y = rng.randint(1, 6), rng.randint(8, 40), rng.randint(2, 12)
        mid, x, y = F(mid), F(x), F(y)
        given = (f"On each side of the street there are {pc(x)} houses and {pc(y)} shops, and {pc(mid)} more buildings stand at the end.|The street has {pc(x)} houses "
                 f"and {pc(y)} shops on each side, and {pc(mid)} buildings at its end.")
        unit, whole, side, both = "buildings", "the street have in all", "one side have", "the two sides have without the end"
    elif skin == "aisle":
        mid, x, y = rng.randint(2, 8), rng.randint(10, 40), rng.randint(2, 9)
        mid, x, y = F(mid), F(x), F(y)
        given = (f"On each side of the aisle there are {pc(x)} seats downstairs and {pc(y)} in the gallery, and {pc(mid)} more seats are at the back.|The hall has "
                 f"{pc(x)} seats and {pc(y)} gallery seats on each side of the aisle, plus {pc(mid)} at the back.")
        unit, whole, side, both = "seats", "the hall have in all", "one side have", "the two sides have without the back"
    else:
        mid, x, y = rng.randint(1, 2), rng.randint(3, 12), rng.randint(1, 4)
        mid, x, y = F(mid), F(x), F(y)
        given = (f"On each side of the long table there are {pc(x)} chairs and {pc(y)} high chairs, and {pc(mid)} more chairs are at the ends.|The table has {pc(x)} chairs "
                 f"and {pc(y)} high chairs along each side, plus {pc(mid)} at the ends.")
        unit, whole, side, both = "chairs", "the table have in all", "one side have", "the two sides have without the ends"
    one, two, all_ = x + y, 2 * (x + y), mid + 2 * (x + y)
    v = [(given,
          [(f"<What does {whole}|How much does {whole}|All together, what does {whole}|What is the weight of everything>?" if unit == "kg" else
            f"<How many {unit} does {whole}|What is the number of {unit} in all|All together, how many {unit} is that|How many {unit} are there if I count everything>?",
            f"<And {whole.replace(' weigh', '').replace(' have in all', '')} all together?|So what is that in all?|And everything together?|What is the full total?>",
            f"answer {pc(mid)} + 2 * ({pc(x)} + {pc(y)})", all_,
            [f"{pc(all_)} {unit}.", f"All together {pc(all_)} {unit}.", f"That makes {pc(all_)} {unit} in all.", f"The total is {pc(all_)} {unit}."],
            f"<One side has {pc(x)} and {pc(y)}. There are 2 sides, and the {pc(mid)} comes on top.|{pc(x)} plus {pc(y)} on a side, times 2 for both sides, plus the {pc(mid)}.>"),
           (f"<What does {side}|How much does {side}|What is on one side alone|How much is there on a single side>?" if unit == "kg" else
            f"<How many {unit} does {side}|What is the number of {unit} on one side|How many {unit} are on a single side|On one side alone, how many {unit} are there>?",
            f"<And one side alone?|So what is on one side?|How much is that for one side?|What does a single side come to?>",
            f"answer {pc(x)} + {pc(y)}", one,
            [f"{pc(one)} {unit}.", f"One side has {pc(one)} {unit}.", f"That is {pc(one)} {unit} a side.", f"A single side comes to {pc(one)} {unit}."],
            f"<Only one side: its {pc(x)} and its {pc(y)}.|A single side has {pc(x)} and {pc(y)}, nothing else.>"),
           (f"<What do {both}|How much do {both}|What is on the two sides together|How much is there on both sides if I leave the rest out>?" if unit == "kg" else
            f"<How many {unit} do {both}|What is the number of {unit} on both sides together|How many {unit} are on the two sides alone|Both sides together, how many {unit} is that>?",
            f"<And both sides together?|So what do the two sides come to?|How much is that for both sides?|What is on the two sides alone?>",
            f"answer 2 * ({pc(x)} + {pc(y)})", two,
            [f"{pc(two)} {unit}.", f"The two sides have {pc(two)} {unit}.", f"Both sides together come to {pc(two)} {unit}.", f"That is {pc(two)} {unit} for the two sides."],
            f"<Each side has {pc(x)} and {pc(y)}, and there are 2 sides. What is not on a side is left out.|{pc(x)} plus {pc(y)} for one side, times 2.>")])]
    return scene(rng, v)


# ------------------------------------------------------------------------------------------------- more and fewer

@family("contrast", 1.2)
def more_and_fewer(rng):
    a, b = pick(rng, [("Ada", "Ben"), ("Mia", "Leo"), ("Omar", "Zoe"), ("Nina", "Tom"), ("Ravi", "Elsa"), ("Kai", "Lena")])
    thing = pick(rng, ["stickers", "marbles", "cards", "books", "points", "stamps", "coins", "shells"])
    x, d = rng.randint(5, 120), rng.randint(2, 40)
    y, both = x + d, 2 * x + d
    va = [(f"{a} has {x} {thing} and {b} has {d} more than {a}.|{b} has {d} more {thing} than {a}, who has {x}.|{a} has {x} {thing}. {b} has {d} more.",
           [(f"<How many does {b} have|How many {thing} has {b} got|What does {b} have>?",
             f"<And how many does {b} have?|So what has {b} got?|How many is that for {b}?|And {b}?|What about {b}?|"
             f"Then what does {b} have?|How many for {b} then?|And what is the number for {b}?>",
             f"answer {x} + {d}", F(y),
             [f"{y} {thing}.", f"{b} has {y} {thing}.", f"That makes {y} for {b}.", f"So it is {y} for {b}.",
              f"There are {y} of them with {b}.", f"{b} must have {y} then.", f"For {b} that is {y} {thing}."],
            f"<{b} has {d} more than {a}, and {a} has {x}.|{a}'s {x} plus the {d} that {b} has more.>"),
            (f"<How many do they have together|How many {thing} are there in all|What do the two of them have between them>?",
             f"<And how many together?|So what do they have between them?|How many is that in all?|And the two of them together?|"
             f"What is that added up?|And both of them?>",
             f"answer {x} + {x} + {d}", F(both),
             [f"{both} {thing}.", f"Together they have {both} {thing}.", f"Between them they have {both}.", f"That is {both} {thing} in all.",
              f"In all there are {both}.", f"The two of them have {both} {thing}."],
            f"<{a} has {x}, and {b} has {x} plus {d}.|{a}'s {x}, and then {b}'s, which is {x} and {d} more.>")])]
    vb = [(f"{a} and {b} have {both} {thing} together, and {b} has {d} more than {a}.|Together {a} and {b} have {both} {thing}. {b} has {d} more than {a}.|"
           f"{b} has {d} more {thing} than {a}, and between them they have {both}.",
           [(f"<How many does {a} have|How many {thing} has {a} got|What does {a} have>?",
             f"<And how many does {a} have?|So what has {a} got?|How many is that for {a}?|And {a}?|What about {a}?|"
             f"Then what does {a} have?|How many for {a} then?|And what is the number for {a}?>",
             f"answer ({both} - {d}) / 2", F(x),
             [f"{x} {thing}.", f"{a} has {x} {thing}.", f"That makes {x} for {a}.", f"So it is {x} for {a}.",
              f"There are {x} of them with {a}.", f"{a} must have {x} then.", f"For {a} that is {x} {thing}."],
            f"<Take the {d} extra off the {both}, and the rest is 2 equal shares. One of them is {a}'s.|Without the {d} that {b} has more, the two would have the same: half of {both} - {d}.>"),
            (f"<How many does {b} have|How many {thing} has {b} got|What does {b} have>?",
             f"<And how many does {b} have?|So what has {b} got?|How many is that for {b}?|And {b}?|What about {b}?|"
             f"Then what does {b} have?|How many for {b} then?|And what is the number for {b}?>",
             f"answer ({both} + {d}) / 2", F(y),
             [f"{y} {thing}.", f"{b} has {y} {thing}.", f"That makes {y} for {b}.", f"So it is {y} for {b}.",
              f"There are {y} of them with {b}.", f"{b} must have {y} then.", f"For {b} that is {y} {thing}."],
            f"<Add the {d} to the {both}, and it is as if both had as many as {b}: half of that.|{b} has the bigger share: half of {both} + {d}.>")])]
    vc = [(f"{b} has {y} {thing}, which is {d} more than {a} has.|{b} has {y} {thing}. That is {d} more than {a}.|{a} has {d} fewer {thing} than {b}, who has {y}.",
           [(f"<How many does {a} have|How many {thing} has {a} got|What does {a} have>?",
             f"<And how many does {a} have?|So what has {a} got?|How many is that for {a}?|And {a}?|What about {a}?|"
             f"Then what does {a} have?|How many for {a} then?|And what is the number for {a}?>",
             f"answer {y} - {d}", F(x),
             [f"{x} {thing}.", f"{a} has {x} {thing}.", f"That makes {x} for {a}.", f"So it is {x} for {a}.",
              f"There are {x} of them with {a}.", f"{a} must have {x} then.", f"For {a} that is {x} {thing}."],
            f"<{b}'s {y} is {d} more than {a} has, so {a} has {d} fewer.|{a} has {d} fewer than {b}'s {y}.>"),
            (f"<How many do they have together|How many {thing} are there in all>?",
             f"<And how many together?|So what do they have between them?|How many is that in all?|What is that added up?|And both of them?>",
             f"answer {y} + {y} - {d}", F(both),
             [f"{both} {thing}.", f"Together they have {both} {thing}.", f"Between them they have {both}.", f"That is {both} {thing} in all.",
              f"In all there are {both}.", f"The two of them have {both} {thing}."],
            f"<{b} has {y}, and {a} has {y} less {d}.|{b}'s {y}, and then {a}'s, which is {d} fewer.>")])]
    return scene(rng, va + vb + vc, [
        f"They are both {rng.randint(7, 14)} years old.", f"They have been collecting for {rng.randint(2, 6)} years.", f"They met {rng.randint(2, 9)} years ago."])


# ------------------------------------------------------------------------------------------------- how far, how long, how fast

@family("contrast", 1.2)
def far_long_fast(rng):
    who, unit, lo, hi = pick(rng, [("The train", "km", 60, 160), ("The bus", "km", 30, 90), ("Our car", "km", 50, 120), ("The cyclist", "km", 12, 30),
                                   ("The ferry", "km", 15, 40), ("The walker", "km", 3, 6), ("The plane", "km", 400, 900), ("The boat", "km", 8, 30)])
    v, t = rng.randint(lo, hi), pick(rng, [F(k, 2) for k in range(1, 17)])
    d = v * t
    low = who[0].lower() + who[1:]
    va = [(f"{who} <goes|travels|moves> at {v} {unit} an hour for {pc(t)} hours.|For {pc(t)} hours {low} keeps to {v} {unit} an hour.|{who} does {v} {unit} an hour, "
           f"and the trip takes {pc(t)} hours.",
           [(f"<How far does it go|How many {unit} is that|What distance does it cover|How long is the trip in {unit}>?",
             f"<And how far is that?|So what distance does it cover?|How many {unit} does that make?>",
             f"answer {v} * {pc(t)}", d,
             [f"{pc(d)} {unit}.", f"It covers {pc(d)} {unit}.", f"That is {pc(d)} {unit}.", f"The trip is {pc(d)} {unit} long."],
            f"<Distance is speed times time: {v} {unit} an hour for {pc(t)} hours.|{v} {unit} every hour, for {pc(t)} hours.>"),
            (f"<How far is it after half that time|How many {unit} does it cover in half the time>?",
             f"<And in half that time?|So how far after half the time?|What about half as long?>",
             f"answer {v} * {pc(t)} / 2", d / 2,
             [f"{pc(d / 2)} {unit}.", f"In half the time it covers {pc(d / 2)} {unit}.", f"Half as long gives {pc(d / 2)} {unit}."],
            f"<The whole way is {v} times {pc(t)}. Half the time gives half of that.|At the same speed, half the time is half the distance: {v} times {pc(t)}, divided by 2.>")])]
    vb = [(f"{who} has {pc(d)} {unit} to go and <does|keeps to|travels at> {v} {unit} an hour.|At {v} {unit} an hour, {low} has {pc(d)} {unit} ahead.|"
           f"The trip is {pc(d)} {unit}, and {low} does {v} {unit} an hour.",
           [(f"<How long does it take|How many hours is that|How long is the trip|What time does it need, in hours>?",
             f"<And how long does that take?|So how many hours is it?|How long is the trip then?>",
             f"answer {pc(d)} / {v}", t,
             [f"{pc(t)} hours.", f"It takes {pc(t)} hours.", f"That is {pc(t)} hours.", f"The trip needs {pc(t)} hours."],
            f"<Time is distance over speed: {pc(d)} {unit} at {v} {unit} an hour.|{pc(d)} {unit} to go, and {v} of them every hour.>")])]
    vc = [(f"{who} <covers|does|goes> {pc(d)} {unit} in {pc(t)} hours.|In {pc(t)} hours {low} covers {pc(d)} {unit}.|{pc(d)} {unit} in {pc(t)} hours: that is what {low} does.",
           [(f"<How fast is it going|What is its speed|How many {unit} an hour is that|What speed is that>?",
             f"<And how fast is that?|So what is its speed?|How many {unit} an hour does that make?>",
             f"answer {pc(d)} / {pc(t)}", F(v),
             [f"{v} {unit} an hour.", f"It goes at {v} {unit} an hour.", f"That is {v} {unit} an hour.", f"Its speed is {v} {unit} an hour."],
            f"<Speed is distance over time: {pc(d)} {unit} in {pc(t)} hours.|{pc(d)} {unit} spread over {pc(t)} hours.>"),
            (f"<How far does it get in 1 hour more|How far would it be after 1 more hour at that speed>?",
             f"<And after 1 more hour?|So how far with 1 hour more?|What if it went on for 1 more hour?>",
             f"answer {pc(d)} + {pc(d)} / {pc(t)}", d + v,
             [f"{pc(d + v)} {unit}.", f"After 1 more hour it has covered {pc(d + v)} {unit}.", f"That would be {pc(d + v)} {unit}."],
            f"<One more hour adds its speed, {pc(d)} over {pc(t)}, to the {pc(d)} {unit} it has done.|It has done {pc(d)} {unit}, and another hour at {pc(d)} divided by {pc(t)} comes on top.>")])]
    return scene(rng, va + vb + vc, [
        f"There are {rng.randint(20, 300)} people on board.", f"It left {rng.randint(3, 40)} minutes late.", f"The ticket was {rng.randint(5, 90)} euros.",
        f"It is route {rng.randint(2, 99)}."])


# ------------------------------------------------------------------------------------------------- paying and change

@family("contrast", 1.2)
def paying_and_change(rng):
    what = pick(rng, ["notebooks", "tickets", "coffees", "pens", "sandwiches", "candles", "bus passes", "plants", "mugs", "posters"])
    n, each = rng.randint(2, 12), F(rng.randint(5, 80), 4)
    cost = n * each
    paid = pick(rng, [m for m in (10, 20, 50, 100, 200, 500) if m > cost])
    change = paid - cost
    fit = int(paid // each)
    va = [(f"I buy {n} {what} at {pc(each)} each and pay with {paid}.|{n} {what} cost {pc(each)} each, and I hand over {paid}.|I pay with {paid} for {n} {what} "
           f"that are {pc(each)} each.",
           [(f"<What do the {what} cost|How much is that in all|What is the total>?",
             f"<And what do they cost in all?|So what is the total?|How much is that for the {what}?>",
             f"answer {n} * {pc(each)}", cost,
             [f"{pc(cost)}.", f"The {what} cost {pc(cost)}.", f"That is {pc(cost)} in all.", f"The total is {pc(cost)}."],
            f"<{n} {what} at {pc(each)} each.|{pc(each)} for each of the {n} {what}.>"),
            (f"<How much change do I get|What do I get back|What is my change>?",
             f"<And how much change do I get?|So what do I get back?|What is my change then?>",
             f"answer {paid} - {n} * {pc(each)}", change,
             [f"{pc(change)}.", f"You get {pc(change)} back.", f"Your change is {pc(change)}.", f"That leaves {pc(change)} in change."],
            f"<What you hand over, {paid}, less the cost of {n} {what} at {pc(each)} each.|The {paid} minus {n} times {pc(each)}.>"),
            (f"<How many {what} could I buy with the {paid}|How many of them does {paid} pay for at most>?",
             f"<And how many could I buy with the {paid}?|So how many does {paid} pay for at most?|How many would the {paid} get me?>",
             f"answer floor({paid} / {pc(each)})", F(fit),
             [f"{fit}.", f"The {paid} pays for {fit} of them.", f"You could buy {fit} {what}.", f"At most {fit}."],
            f"<How many times {pc(each)} goes into {paid}, counting whole ones only.|{paid} divided by {pc(each)}, rounded down, because you cannot buy part of one.>")])]
    vb = [(f"I got {pc(change)} back after buying {n} {what} at {pc(each)} each.|After paying for {n} {what} at {pc(each)} each, my change was {pc(change)}.|"
           f"{n} {what} at {pc(each)} each, and {pc(change)} came back as change.",
           [(f"<How much did I hand over|What did I pay with|How much did I give>?",
             f"<So how much did I hand over?|And what did I pay with?|How much did I give then?>",
             f"answer {n} * {pc(each)} + {pc(change)}", F(paid),
             [f"{paid}.", f"You handed over {paid}.", f"You paid with {paid}.", f"You gave {paid}."],
            f"<What the {what} cost, {n} times {pc(each)}, plus the {pc(change)} that came back.|You gave the cost and the change together: {n} times {pc(each)}, and {pc(change)}.>"),
            (f"<What did the {what} cost|How much was the total>?",
             f"<And what did they cost in all?|So what was the total?|How much was that for the {what}?>",
             f"answer {n} * {pc(each)}", cost,
             [f"{pc(cost)}.", f"The {what} cost {pc(cost)}.", f"That was {pc(cost)} in all."],
            f"<{n} {what} at {pc(each)} each.|{pc(each)} for each of the {n} {what}.>")])]
    return scene(rng, va * 2 + vb, [
        f"The shop is {rng.randint(2, 40)} minutes away.", f"I was served at till {rng.randint(2, 9)}.", f"I queued for {rng.randint(2, 25)} minutes."])


# ------------------------------------------------------------------------------------------------- up and down in percent

@family("contrast", 1.2)
def rise_and_fall(rng):
    what = pick(rng, ["rent", "bus fare", "membership", "electricity bill", "ticket price", "subscription", "club fee", "phone plan", "parking fee"])
    old, r = 20 * rng.randint(2, 60), pick(rng, [5, 10, 15, 20, 25, 30, 40, 50])
    up = F(old * r, 100)
    new = old + up
    va = [(f"The {what} was {old} and goes up by {r}%.|{an(what).capitalize()} {what} of {old} rises by {r}%.|{r}% is added to {an(what)} {what} of {old}.",
           [(f"<What is it now|What is the new {what}|How much is it after the rise|What does it go up to>?",
             f"<And what is it now?|So what is the new {what}?|How much is it after that?|What does it go up to?>",
             f"answer {old} * (1 + {r}%)", new,
             [f"{pc(new)}.", f"It is {pc(new)} now.", f"The new {what} is {pc(new)}.", f"It goes up to {pc(new)}."],
            f"<The old {old} plus {r}% of it: {old} times 1 + {r}%.|It keeps the {old} and gets {r}% on top.>", f"answer {old} + {old} * {r}%"),
            (f"<How much does it go up by|What is the rise worth|How much is added>?",
             f"<And how much does it go up by?|So what is the rise worth?|How much is added then?>",
             f"answer {old} * {r}%", up,
             [f"{pc(up)}.", f"It goes up by {pc(up)}.", f"The rise is worth {pc(up)}.", f"{r}% of {old} is {pc(up)}."],
            f"<The rise is {r}% of the old {old}.|{r}% of {old} is what gets added.>", f"answer {old} * {r} / 100")])]
    vb = [(f"The {what} went from {old} to {pc(new)}.|{an(what).capitalize()} {what} of {old} is now {pc(new)}.|The {what} used to be {old}, and now it is {pc(new)}.",
           [(f"<What percentage did it go up by|How many percent is the rise|What is the rise in percent|By how many percent did it rise>?",
             f"<And what percentage is that?|So how many percent did it go up?|What is the rise in percent?>",
             f"answer ({pc(new)} - {old}) / {old} * 100", F(r),
             [f"{r}%.", f"It went up by {r}%.", f"That is a rise of {r}%.", f"The rise is {r}%."],
            f"<The rise is {pc(new)} - {old}. As a share of the old {old}, times 100, that is the percentage.|What was added, {pc(new)} - {old}, over what it was before, times 100 for percent.>", f"answer {pc(new)} / {old} * 100 - 100"),
            (f"<How much did it go up by|What is the difference|How much more is it now>?",
             f"<And how much did it go up by?|So what is the difference?|How much more is it now?>",
             f"answer {pc(new)} - {old}", up,
             [f"{pc(up)}.", f"It went up by {pc(up)}.", f"The difference is {pc(up)}.", f"It is {pc(up)} more now."],
            f"<What it is now less what it was.|{pc(new)} now and {old} before: the difference is the rise.>")])]
    vc = [(f"After a rise of {r}%, the {what} is {pc(new)}.|The {what} is {pc(new)} now, {r}% more than before.|{pc(new)} is the {what} after it went up by {r}%.",
           [(f"<What was it before|What was the old {what}|How much was it before the rise>?",
             f"<So what was it before?|And what was the old {what}?|How much was it before the rise?>",
             f"answer {pc(new)} / (1 + {r}%)", F(old),
             [f"{old}.", f"It was {old} before.", f"The old {what} was {old}.", f"Before the rise it was {old}."],
            f"<The {pc(new)} is the old amount with {r}% on top, so it is 1 + {r}% of the old one. I divide by that.|{pc(new)} holds the old amount and {r}% more, so the old amount is {pc(new)} divided by 1 + {r}%.>"),
            (f"<How much did it go up by|How much was added>?",
             f"<And how much did it go up by?|So how much was added?|What was the rise worth?>",
             f"answer {pc(new)} - {pc(new)} / (1 + {r}%)", up,
             [f"{pc(up)}.", f"It went up by {pc(up)}.", f"{pc(up)} was added.", f"The rise was worth {pc(up)}."],
            f"<The rise is the {pc(new)} less the old amount, and the old amount is {pc(new)} divided by 1 + {r}%.|First the old amount, {pc(new)} divided by 1 + {r}%, then the {pc(new)} minus that.>")])]
    return scene(rng, va + vb + vc, [
        f"I have paid it for {rng.randint(2, 15)} years.", f"The letter came {rng.randint(2, 20)} days ago.", f"It is due on the {pick(rng, ['3rd', '5th', '15th', '28th'])}."])


# ------------------------------------------------------------------------------------------------- a percentage of what

@family("contrast", 1.3)
def percent_of_which(rng):
    what, a, b = pick(rng, [("points", "Ada", "Ben"), ("sales", "this month", "last month"), ("pupils", "class A", "class B"),
                            ("visitors", "Saturday", "Sunday"), ("pages", "the first book", "the second book"),
                            ("goals", "the home side", "the away side"), ("orders", "the first week", "the second week")])
    lo, hi = pick(rng, [(1, 2), (1, 4), (1, 5), (2, 5), (4, 5), (5, 8), (1, 8), (1, 10), (4, 25), (8, 25), (16, 25), (5, 16), (2, 25), (3, 4), (3, 5)])
    if (hi - lo) * 100 % lo:  # the rise in percent must come out even: 3 parts of 4 or 5 do not
        lo, hi = pick(rng, [(1, 2), (4, 5), (2, 5), (5, 8), (1, 4)])
    m = pick(rng, [k for k in range(2, 61) if (hi * k) % 5 == 0 or hi * k < 200])
    small, big = lo * m, hi * m
    x, y = F(small), F(big)
    v = [(f"<There were|We counted|I have> {small} {what} for {a} and {big} for {b}.|{a.capitalize() if a[0].islower() else a} had {small} {what}, {b} had {big}.|"
          f"{big} {what} for {b}, {small} for {a}.",
          [(f"<What percentage of {b}'s is {a}'s|{a.capitalize() if a[0].islower() else a} is what percent of {b}|How many percent of the {big} is the {small}>?",
            f"<And {a} as a percentage of {b}?|So what percent of {b} is {a}?|How many percent of the {big} is the {small}?>",
            f"answer {small} / {big} * 100", x / y * 100,
            [f"{pc(x / y * 100)}%.", f"{a.capitalize() if a[0].islower() else a} is {pc(x / y * 100)}% of {b}.",
             f"The {small} is {pc(x / y * 100)}% of the {big}.", f"That is {pc(x / y * 100)}%."],
            f"<The {small} as a share of the {big}, times 100 for percent.|The {big} is the base here, so it goes underneath: {small} over {big}, times 100.>", f"answer {small} * 100 / {big}"),
           (f"<What percentage of {a}'s is {b}'s|{b.capitalize() if b[0].islower() else b} is what percent of {a}|How many percent of the {small} is the {big}>?",
            f"<And {b} as a percentage of {a}?|So what percent of {a} is {b}?|How many percent of the {small} is the {big}?>",
            f"answer {big} / {small} * 100", y / x * 100,
            [f"{pc(y / x * 100)}%.", f"{b.capitalize() if b[0].islower() else b} is {pc(y / x * 100)}% of {a}.",
             f"The {big} is {pc(y / x * 100)}% of the {small}.", f"That is {pc(y / x * 100)}%."],
            f"<The {big} as a share of the {small}, times 100 for percent.|Here the {small} is the base, so it goes underneath: {big} over {small}, times 100.>", f"answer {big} * 100 / {small}"),
           (f"<By what percentage is {b} above {a}|How many percent more is the {big} than the {small}|{b.capitalize() if b[0].islower() else b} is how many percent more than {a}>?",
            f"<And how many percent more is {b}?|So by what percentage is {b} above {a}?|How many percent more is the {big}?>",
            f"answer ({big} - {small}) / {small} * 100", (y - x) / x * 100,
            [f"{pc((y - x) / x * 100)}%.", f"{b.capitalize() if b[0].islower() else b} is {pc((y - x) / x * 100)}% above {a}.",
             f"The {big} is {pc((y - x) / x * 100)}% more than the {small}.", f"That is {pc((y - x) / x * 100)}% more."],
            f"<How much more is {big} - {small}. It is more than the {small}, so the {small} is the base: over {small}, times 100.|The difference, {big} - {small}, as a share of the smaller one, times 100.>", f"answer {big} / {small} * 100 - 100"),
           (f"<By what percentage is {a} below {b}|How many percent less is the {small} than the {big}|{a.capitalize() if a[0].islower() else a} is how many percent less than {b}>?",
            f"<And how many percent less is {a}?|So by what percentage is {a} below {b}?|How many percent less is the {small}?>",
            f"answer ({big} - {small}) / {big} * 100", (y - x) / y * 100,
            [f"{pc((y - x) / y * 100)}%.", f"{a.capitalize() if a[0].islower() else a} is {pc((y - x) / y * 100)}% below {b}.",
             f"The {small} is {pc((y - x) / y * 100)}% less than the {big}.", f"That is {pc((y - x) / y * 100)}% less."],
            f"<How much less is {big} - {small}. It is less than the {big}, so the {big} is the base: over {big}, times 100.|The difference, {big} - {small}, as a share of the bigger one, times 100.>", f"answer 100 - {small} / {big} * 100")])]
    return scene(rng, v, [f"That was over {rng.randint(2, 12)} weeks.", f"We have kept count for {rng.randint(2, 9)} years.", f"The record is {rng.randint(500, 900)}."])


# ------------------------------------------------------------------------------------------------- a rate, both ways

RATES = [  # (one of this, is so many of that, the rate to draw, plural of this, plural of that)
    ("euro", "dollars", lambda r: F(r.randint(102, 125), 100), "euros", "dollars"), ("pound", "euros", lambda r: F(r.randint(110, 125), 100), "pounds", "euros"),
    ("cup", "ml", lambda r: F(pick(r, [240, 250])), "cups", "ml"), ("lap", "metres", lambda r: F(pick(r, [200, 250, 300, 400])), "laps", "metres"),
    ("box", "jars", lambda r: F(pick(r, [6, 8, 12, 24])), "boxes", "jars"), ("inch", "cm", lambda r: F("2.54"), "inches", "cm"),
    ("mile", "km", lambda r: F("1.6"), "miles", "km"), ("stone", "pounds", lambda r: F(14), "stone", "pounds"),
    ("roll", "metres", lambda r: F(pick(r, [5, 8, 10, 15, 25])), "rolls", "metres"), ("crate", "bottles", lambda r: F(pick(r, [12, 20, 24])), "crates", "bottles"),
    ("token", "minutes", lambda r: F(pick(r, [15, 20, 30, 45])), "tokens", "minutes"), ("sack", "kg", lambda r: F(pick(r, [20, 25, 40, 50])), "sacks", "kg")]


@family("contrast", 1.4)
def rate_both_ways(rng):
    one, that, draw, ones, thats = pick(rng, RATES)
    rate = draw(rng)
    n = rng.randint(2, 60)
    m = rng.randint(2, 60) * (1 if rate < 3 else int(rate)) + (0 if rate < 3 else rng.randint(1, int(rate) - 1) if rng.random() < 0.3 else 0)
    there, back = n * rate, core.dec(F(m) / rate, 2)
    v = [(f"<1 {one} is {pc(rate)} {thats}.|There are {pc(rate)} {thats} to 1 {one}.|For 1 {one} you get {pc(rate)} {thats}.|1 {one} makes {pc(rate)} {thats}.>",
          [(f"<How many {thats} are {n} {ones}|What are {n} {ones} in {thats}|What do {n} {ones} come to in {thats}|Turn {n} {ones} into {thats}>?",
            f"<And {n} {ones} in {thats}?|So how many {thats} are {n} {ones}?|What do {n} {ones} make in {thats}?|And the other way: {n} {ones} in {thats}?>",
            f"answer {n} * {pc(rate)}", there,
            [f"{pc(there)} {thats}.", f"{n} {ones} are {pc(there)} {thats}.", f"That is {pc(there)} {thats}.", f"It comes to {pc(there)} {thats}.",
             f"So {n} {ones} make {pc(there)} {thats}.", f"You get {pc(there)} {thats} for {n} {ones}.", f"In {thats} that is {pc(there)}.",
             f"There are {pc(there)} {thats} in {n} {ones}.", f"For {n} {ones}, {pc(there)} {thats}."],
            f"<Each {one} is {pc(rate)} {thats}, so {n} {ones} are {n} times {pc(rate)}.|From {ones} to {thats} I multiply by {pc(rate)}.>"),
           (f"<How many {ones} are {m} {thats}|What are {m} {thats} in {ones}|What do {m} {thats} come to in {ones}|Turn {m} {thats} into {ones}>?",
            f"<And {m} {thats} in {ones}?|So how many {ones} are {m} {thats}?|What do {m} {thats} make in {ones}?|And the other way: {m} {thats} in {ones}?>",
            f"answer round({m} / {pc(rate)}, 2)", back,
            [f"{pc(back)} {ones}.", f"{m} {thats} are {pc(back)} {ones}.", f"That is {pc(back)} {ones}.", f"It comes to {pc(back)} {ones}.",
             f"So {m} {thats} make {pc(back)} {ones}.", f"You get {pc(back)} {ones} for {m} {thats}.", f"In {ones} that is {pc(back)}.",
             f"For {m} {thats}, {pc(back)} {ones}, rounded."],
            f"<{pc(rate)} {thats} make one {one}, so I divide the {m} {thats} by {pc(rate)}. I rounded to 2 places.|From {thats} back to {ones} I divide by {pc(rate)}, and round to 2 places.>")])]
    def revise(r2, j):
        size = (n if j == 0 else m) + r2.randint(1, 12)
        if j == 0:
            expr, value, src, dst = f"{size} * {pc(rate)}", size * rate, ones, thats
        else:
            expr, value = f"round({size} / {pc(rate)}, 2)", core.dec(F(size) / rate, 2)
            src, dst = thats, ones
        return Problem(ask=[f"I meant {size} {src}.", f"Convert {size} {src} instead."],
                       program=f"answer {expr}", expect=pc(value), say=[f"That gives {pc(value)} {dst}."])

    return scene(rng, v, [f"I checked that {rng.randint(2, 9)} days ago.", f"That has held for {rng.randint(2, 30)} years.", f"I read it on page {rng.randint(2, 300)}."], revise=revise)

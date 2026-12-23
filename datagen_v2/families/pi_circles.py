"""Pi as a number, square roots that are not whole, and circles: the round things people measure.

A small model that never saw `pi` in a program invents a sum for "what is pi times 2?". Veri keeps `pi` exact
(`answer 2 * pi` prints "2 * pi"), so a reply that wants a decimal rounds in the program: `answer round(2 * pi, 2)`.
Every program here is one plain `answer` line of at most 14 tokens (level 1, nano), except where a diameter is halved
inside an area and where a unit is squared from a diameter (level 2).
"""

from __future__ import annotations

from decimal import Decimal, localcontext
from fractions import Fraction as F

from core import Problem, an, dec, family, pick, spin, vnum

PI = F("3.14159265358979323846264338327950288419716939937510")
UNIT_WORD = {"mm": "millimetres", "cm": "centimetres", "m": "metres", "km": "kilometres", "ft": "feet"}


def root(x) -> F:
    """The square root of x, exact enough to round."""
    x = F(x)
    with localcontext() as c:
        c.prec = 50
        return F(str((Decimal(x.numerator) / Decimal(x.denominator)).sqrt()))


def shown(x, places: int = 2) -> str:
    """x rounded as `round(x, places)` prints it."""
    return vnum(dec(x, places))


def places_words(p: int) -> str:
    """How a question names its rounding, as alternatives for `spin`."""
    s = "s" if p != 1 else ""
    return f"<to {p} decimal place{s}|rounded to {p} decimal place{s}|correct to {p} decimal place{s}|to {p} place{s}>"


def about(v: str, *extra: str) -> list[str]:
    """Replies that state a rounded value."""
    return list(extra) + [f"About {v}.", f"That's about {v}.", f"Roughly {v}.", f"It comes to about {v}.", f"{v}, rounded.",
                          f"You get about {v}.", f"It's about {v}.", f"That makes about {v}.", f"Close to {v}."]


# ------------------------------------------------------------------------------------------------- pi and roots

@family("arithmetic", 0.6)
def pi_constant(rng):
    mode = rng.choices(["times", "value", "over", "squared", "exact", "root"], [32, 16, 14, 5, 11, 22])[0]
    if mode == "times":
        k = F(rng.randint(2, 30)) if rng.random() < 0.8 else F(rng.randint(3, 39), 2)
        kt = vnum(k)
        p = 2 if rng.random() < 0.7 else pick(rng, [1, 3, 4])
        if p == 2:
            ask = spin(rng, pick(rng, [
                f"<What is|What's|How much is> <pi times {kt}|{kt} times pi|pi * {kt}|{kt} * pi|{kt} pi|pi multiplied by {kt}>?",
                f"<Work out|Calculate|Compute> <{kt} times pi|pi times {kt}|{kt} * pi><.|, please.| for me.>",
                f"<Can|Could> you <work out|tell me> <{kt} times pi|pi times {kt}><?| for me?>",
                f"<{kt} times pi|pi times {kt}|{kt} pi> <is|comes to|makes> what?",
                f"I need {kt} <times pi|pi> as a <decimal|plain number>.",
                f"<Multiply|Times> pi by {kt}<.| for me.>",
                f"What do you get <if you multiply pi by {kt}|for {kt} times pi|when pi is multiplied by {kt}>?",
                f"<Tell me|Give me> <{kt} times pi|pi times {kt}><.|, please.>",
                f"pi <times|*|x> {kt}?",
                f"How big is {kt} pi as a number?"]))
        else:
            ask = spin(rng, pick(rng, [
                f"<What is|What's> <{kt} times pi|pi times {kt}|{kt} pi> {places_words(p)}?",
                f"<Work out|Calculate> <pi times {kt}|{kt} times pi> {places_words(p)}<.|, please.>",
                f"<{kt} pi|{kt} times pi> {places_words(p)}<?|, please.>",
                f"<Give me|Tell me> <{kt} times pi|pi times {kt}> {places_words(p)}.",
                f"I need {kt} times pi {places_words(p)}."]))
        v = shown(k * PI, p)

        def other(r2, p=p):
            k2 = F(pick(r2, [n for n in range(2, 41) if n != k]))
            v2 = shown(k2 * PI, p)
            return Problem(
                ask=spin(r2, f"<And|What about|How about> <{vnum(k2)} times pi|times {vnum(k2)}|{vnum(k2)} pi|pi times {vnum(k2)}>?"),
                program=f"answer round({vnum(k2)} * pi, {p})", expect=v2,
                say=about(v2, f"{vnum(k2)} times pi is about {v2}."))

        def finer(r2):
            p2 = pick(r2, [n for n in (1, 3, 4, 5) if n != p])
            v2 = shown(k * PI, p2)
            return Problem(
                ask=spin(r2, f"<And|What about|How about|Same again> {places_words(p2)}?"),
                program=f"answer round({kt} * pi, {p2})", expect=v2,
                say=[f"{v2}.", f"To {p2} decimal place{'s' if p2 != 1 else ''}, {v2}.", f"Then it's {v2}.", f"That gives {v2}."])

        return Problem(ask=ask, program=f"answer round({kt} * pi, {p})", expect=v,
                       say=about(v, f"{kt} times pi is about {v}.", f"{kt} pi is roughly {v}."), follow=[other, finer],
                       explain=spin(rng, f"<I multiplied pi by {kt} and rounded the result.|{kt} times pi, with pi kept exact until the rounding.>"))
    if mode == "value":
        p = 2 if rng.random() < 0.45 else rng.randint(3, 8)
        if p == 2:
            ask = spin(rng, pick(rng, [
                "<What is|What's> <the value of pi|pi><?| as a number?| as a decimal?>",
                "<How much is pi|What does pi equal|What number is pi|How big is pi>?",
                "<Tell me|Give me|Remind me of> <the value of pi|pi><.|, please.>",
                "pi <is|equals> what?", "What's pi<, roughly| roughly>?", "Value of pi?",
                "<Can|Could> you <tell me|remind me> what pi is?", "I forgot what pi is<.|, can you tell me?>"]))
        else:
            ask = spin(rng, pick(rng, [
                f"<What is|What's> pi {places_words(p)}?", f"Pi {places_words(p)}<?|, please.>",
                f"<Give me|Tell me> pi {places_words(p)}.", f"How does pi go, {places_words(p)}?",
                f"I need pi {places_words(p)}.", f"<Can|Could> you give me pi {places_words(p)}?"]))
        v = shown(PI, p)

        def finer(r2):
            p2 = pick(r2, [n for n in range(3, 10) if n != p])
            v2 = shown(PI, p2)
            return Problem(ask=spin(r2, f"<And|What about|How about|Can I have it> {places_words(p2)}?"),
                           program=f"answer round(pi, {p2})", expect=v2,
                           say=[f"{v2}.", f"Then it's {v2}.", f"Pi is about {v2}.", f"That gives {v2}."])

        def doubled(r2):
            v2 = shown(2 * PI, 2)
            return Problem(ask=spin(r2, "<And|What about> <twice that|double that|2 pi|two times pi>?"),
                           program="answer round(2 * pi, 2)", expect=v2,
                           say=about(v2, f"Twice pi is about {v2}."))

        return Problem(ask=ask, program=f"answer round(pi, {p})", expect=v,
                       say=[f"Pi is about {v}.", f"About {v}.", f"Pi is roughly {v}.", f"It's about {v}.", f"{v}.",
                            f"Roughly {v}.", f"Pi comes to about {v}.", f"{v}, and it goes on without end.",
                            f"Pi starts {v}."], follow=[finer, doubled],
                       explain=spin(rng, "<Pi is the distance round a circle divided by the distance across it. It has no end, so I rounded it.|"
                                         "Pi has no last digit, so I rounded it.>"))
    if mode == "over":
        k = rng.randint(2, 12)
        p = 2 if rng.random() < 0.75 else pick(rng, [3, 4])
        tail = "" if p == 2 else " " + places_words(p)
        ask = spin(rng, pick(rng, [
            f"<What is|What's> <pi divided by {k}|pi over {k}|pi / {k}>{tail}?",
            f"<Work out|Calculate> pi <divided by|over> {k}{tail}<.|, please.>",
            f"<Divide|Split> pi by {k}{tail}<.| for me.>", f"pi <divided by|over> {k}{tail} <is|comes to> what?",
            f"<Tell me|Give me> pi <over|divided by> {k}{tail}.", f"How much is pi <over|divided by> {k}{tail}?"]
            + ([f"<What is|What's> half of pi{tail}?", f"Half of pi{tail}<?| is what?>"] if k == 2 else [])))
        v = shown(PI / k, p)

        def other(r2):
            k2 = pick(r2, [n for n in range(2, 13) if n != k])
            v2 = shown(PI / k2, p)
            return Problem(ask=spin(r2, f"<And|What about|How about> <over {k2}|divided by {k2}|pi over {k2}>?"),
                           program=f"answer round(pi / {k2}, {p})", expect=v2,
                           say=about(v2, f"Pi over {k2} is about {v2}."))

        return Problem(ask=ask, program=f"answer round(pi / {k}, {p})", expect=v,
                       say=about(v, f"Pi divided by {k} is about {v}.", f"Pi over {k} is roughly {v}."), follow=[other],
                       explain=spin(rng, f"<I divided pi by {k} and rounded the result.|Pi over {k}, with pi kept exact until the rounding.>"))
    if mode == "squared":
        v = shown(PI * PI, 2)
        return Problem(
            ask=spin(rng, pick(rng, ["<What is|What's> pi squared?", "<Work out|Calculate> pi squared<.|, please.>",
                                     "pi squared <is|comes to> what?", "Square pi<.| for me.>",
                                     "What do you get if you square pi?", "<What is|What's> pi times pi?",
                                     "How much is pi squared?", "<Tell me|Give me> pi squared."])),
            program="answer round(pi^2, 2)", expect=v, say=about(v, f"Pi squared is about {v}."),
            explain=spin(rng, "<Pi times pi, rounded.|I squared pi and rounded the result.>"))
    if mode == "exact":
        k = rng.randint(2, 20)

        def as_decimal(r2):
            v2 = shown(k * PI, 2)
            return Problem(ask=spin(r2, "<And as a decimal?|What's that as a number?|Roughly how much is that?|And rounded?>"),
                           program=f"answer round({k} * pi, 2)", expect=v2, say=about(v2))

        return Problem(
            ask=spin(rng, pick(rng, [
                f"<What is|What's> {k} <times pi|pi> <exactly|in exact form|without rounding|in terms of pi>?",
                f"<Leave|Keep> {k} times pi <exact|in terms of pi><.|, please.>",
                f"{k} times pi, <the exact value|no rounding|in terms of pi><?|.>",
                f"I want {k} pi <exactly|left in terms of pi>, not a decimal.",
                f"<Give me|Tell me> {k} times pi <exactly|without rounding it>.",
                f"<Don't round|No rounding>: what is {k} times pi?"])),
            program=f"answer {k} * pi", expect=f"{k} * pi",
            say=[f"Exactly {k} pi.", f"{k} pi, kept exact.", f"That's {k} times pi, with nothing rounded.", f"{k} pi exactly.",
                 f"It stays {k} pi.", f"In exact form, {k} pi.", f"Just {k} pi.", f"{k} times pi, left as it is."],
            follow=[as_decimal],
            explain=spin(rng, f"<Pi has no last digit, so {k} times pi is exact only while pi stays in it.|Nothing is rounded: it is {k} lots of pi.>"))
    n = pick(rng, [x for x in range(2, 300) if int(x ** 0.5) ** 2 != x])
    p = 2 if rng.random() < 0.7 else pick(rng, [1, 3])
    tail = "" if p == 2 else " " + places_words(p)
    v = shown(root(n), p)

    def other(r2):
        n2 = pick(r2, [x for x in range(2, 300) if int(x ** 0.5) ** 2 != x and x != n])
        v2 = shown(root(n2), p)
        return Problem(ask=spin(r2, f"<And|What about|How about> <the square root of {n2}|the root of {n2}|of {n2}>?"),
                       program=f"answer round(sqrt({n2}), {p})", expect=v2,
                       say=about(v2, f"The square root of {n2} is about {v2}."))

    return Problem(
        ask=spin(rng, pick(rng, [
            f"<What is|What's> the square root of {n}{tail}?", f"Square root of {n}{tail}<?|, please?>",
            f"<Work out|Find|Calculate> the square root of {n}{tail}<.|, please.>",
            f"<What|Which> number <times itself|squared> gives {n}{tail}?",
            f"I need the square root of {n}{tail}.", f"<Can|Could> you find the square root of {n}{tail}?",
            f"A square has an area of {n}. How long is each side{tail}?",
            f"<Tell me|Give me> the square root of {n}{tail}.", f"Root {n}{tail}?"])),
        program=f"answer round(sqrt({n}), {p})", expect=v,
        say=about(v, f"The square root of {n} is about {v}.", f"About {v}, since {n} is not a perfect square."),
        follow=[other],
        explain=spin(rng, f"<I took the square root of {n} and rounded the result.|The number that gives {n} when it is multiplied by itself, rounded.>"))


# ------------------------------------------------------------------------------------------------- circles

ROUND_THINGS = [  # (what, unit, smallest and largest radius)
    ("wheel", "cm", 20, 40), ("round table", "cm", 40, 90), ("pond", "m", 2, 15), ("clock face", "cm", 8, 25),
    ("pizza", "cm", 10, 25), ("trampoline", "m", 1, 3), ("flowerbed", "m", 1, 6), ("hula hoop", "cm", 35, 50),
    ("roundabout", "m", 8, 30), ("cake tin", "cm", 8, 15), ("coin", "mm", 8, 16), ("plate", "cm", 10, 16),
    ("round rug", "m", 1, 3), ("round window", "cm", 20, 60), ("paddling pool", "m", 1, 3), ("fountain", "m", 2, 8)]


def a_circle(rng):
    """A round thing, its unit, its radius and how the question gives its size: (what, unit, r, given, x)."""
    what, unit, lo, hi = pick(rng, ROUND_THINGS + [("circle", pick(rng, ["cm", "m", "mm"]), 2, 40)] * 5)
    r = F(rng.randint(lo, hi)) if rng.random() < 0.8 or lo == hi else F(rng.randint(lo * 2, hi * 2 - 1), 2)
    given = "radius" if rng.random() < 0.6 else "diameter"
    return what, unit, r, given, (r if given == "radius" else 2 * r)


def sized(what: str, unit: str, given: str, x) -> str:
    """The thing with its size, as a clause for `spin`: "a pond with a radius of 4 m"."""
    xt = f"{vnum(x)} {unit}"
    across = f"|{an(what)} {what} {xt} <across|wide>|{an(what)} {what} that is {xt} <across|wide>" if given == "diameter" else ""
    return f"<{an(what)} {what} with a {given} of {xt}|{an(what)} {what} of {given} {xt}|{an(what)} {what} whose {given} is {xt}{across}>"


def said_sized(what: str, unit: str, given: str, x) -> str:
    """The same as a sentence of its own, for `spin`: "The pond has a radius of 4 m."."""
    xt = f"{vnum(x)} {unit}"
    across = f"|<The|My|Our> {what} is {xt} <across|wide>." if given == "diameter" else ""
    return f"<<The|My|Our|A> {what} has a {given} of {xt}.|The {given} of <the|my|our> {what} is {xt}.{across}>"


@family("geometry", 1.5)
def circle_round(rng):
    what, unit, r, given, x = a_circle(rng)
    p = 2 if rng.random() < 0.75 else 1
    with_unit = rng.random() < 0.5
    tail = "" if p == 2 else " " + places_words(p)

    def round_it(x, given, p):
        u = f" {unit}" if with_unit else ""
        prog = f"answer round(2 * pi * {vnum(x)}{u}, {p})" if given == "radius" else f"answer round(pi * {vnum(x)}{u}, {p})"
        v = shown(2 * PI * x if given == "radius" else PI * x, p)
        return prog, v, v + u

    prog, v, expect = round_it(x, given, p)
    it, as_said = sized(what, unit, given, x), said_sized(what, unit, given, x)
    ask = spin(rng, pick(rng, [
        f"{as_said} <What is its circumference|How far is it round the edge|What's the distance <round|around> it|How long is its edge|"
        f"How far round is it>{tail}?",
        f"<What is|What's> the <circumference|distance round the edge> of {it}{tail}?",
        f"<Circumference|Distance round|Perimeter> of a circle<,| with> {given} {vnum(x)} {unit}{tail}?",
        f"How much <edging|ribbon|trim|rope|tape> goes <round|around> {it}{tail}?",
        f"If <the|a> {what}'s {given} is {vnum(x)} {unit}, <how far is it all the way round|what's its circumference>{tail}?",
        f"<Work out|Calculate|Find> the circumference of a circle <of|with> {given} {vnum(x)} {unit}{tail}<.|, please.>",
        f"One <full turn|lap> <round|around> {it} is how <far|long>{tail}?",
        f"I'm <walking|measuring|running a string> <round|around> {it}. How far is that{tail}?"]))

    def area(r2):
        prog2 = (f"answer round(pi * {vnum(r)}^2, 2)" if given == "radius" else f"answer round(pi * ({vnum(x)} / 2)^2, 2)")
        v2 = shown(PI * r * r, 2)
        return Problem(ask=spin(r2, "<And its area?|What about the area?|How much surface is that?|And how big is the top?|And the area inside?|"
                                    "What is the area of it?|Can you do the area too?|So how much does it cover?|How big is it then?>"),
                       program=prog2, expect=v2,
                       say=[f"About {v2} square {UNIT_WORD[unit]}.", f"The area is about {v2} {unit}².", f"It covers about {v2} square {UNIT_WORD[unit]}.",
                            f"That is about {v2} {unit}²."])

    def other(r2):
        x2 = F(pick(r2, [n for n in range(max(1, int(x) - 9), int(x) + 10) if n != x]))
        prog2, v2, e2 = round_it(x2, given, p)
        return Problem(ask=spin(r2, f"<And with a {given} of {vnum(x2)} {unit}?|What about a {given} of {vnum(x2)} {unit}?|"
                                    f"What if the {given} were {vnum(x2)} {unit}?|How about one with a {given} of {vnum(x2)} {unit}?|"
                                    f"Same again for a {given} of {vnum(x2)} {unit}?|And if its {given} is {vnum(x2)} {unit}?>"),
                       program=prog2, expect=e2,
                       say=[f"About {v2} {unit}.", f"Then it is about {v2} {unit}.", f"That one is about {v2} {unit} round.", f"That gives about {v2} {unit}."])

    return Problem(
        ask=ask, program=prog, expect=expect,
        say=[f"About {v} {unit}.", f"The circumference is about {v} {unit}.", f"It is about {v} {unit} round.", f"That is {v} {unit}, rounded.",
             f"You would need about {v} {unit} to go all the way round it.", f"So the edge is about {v} {unit} long.",
             f"Once round, that is about {v} {unit}.", f"It comes to about {v} {unit}.", f"With a {given} of {vnum(x)} {unit}, about {v} {unit}.",
             f"For that {what}, about {v} {unit}.", f"There are about {v} {unit} of edge on it.", f"Roughly {v} {unit} all the way round."],
        follow=[area, other],
        explain=spin(rng, "<The circumference is 2 times pi times the radius.|Once round a circle is 2 times pi times its radius.>" if given == "radius" else
                          "<The circumference is pi times the diameter.|Once round a circle is pi times the distance across it.>"))


@family("geometry", 1.5)
def circle_area(rng):
    what, unit, r, given, x = a_circle(rng)
    if rng.random() < 0.6:
        given, x = "radius", r
    p = 2 if rng.random() < 0.8 else 1
    with_unit = rng.random() < 0.5
    tail = "" if p == 2 else " " + places_words(p)

    def area_of(x, given, p):
        if given == "radius":
            inside = f"({vnum(x)} {unit})^2" if with_unit else f"{vnum(x)}^2"
        else:
            inside = f"({vnum(x)} {unit} / 2)^2" if with_unit else f"({vnum(x)} / 2)^2"
        rr = x if given == "radius" else x / 2
        v = shown(PI * rr * rr, p)
        return f"answer round(pi * {inside}, {p})", v, v + (f" {unit}^2" if with_unit else "")

    prog, v, expect = area_of(x, given, p)
    words = UNIT_WORD[unit]
    it, as_said = sized(what, unit, given, x), said_sized(what, unit, given, x)
    ask = spin(rng, pick(rng, [
        f"{as_said} <What is its area|How big is its area|How much <space|ground|room> does it <cover|take up>|What area does it cover>{tail}?",
        f"<What is|What's> the area of {it}{tail}?",
        f"Area of a circle<,| with> {given} {vnum(x)} {unit}{tail}?",
        f"How many square {words} <is|does> {it}<| cover>{tail}?",
        f"If <the|a> {what}'s {given} is {vnum(x)} {unit}, <how big is it|what's its area|what area is that>{tail}?",
        f"<Work out|Calculate|Find> the area of a circle <of|with> {given} {vnum(x)} {unit}{tail}<.|, please.>",
        f"How much <turf|paint|fabric|paper|cover> <do I need|would I need> for {it}{tail}?",
        f"I need the area of {it}{tail}."]))

    def round_it(r2):
        prog2 = f"answer round(2 * pi * {vnum(x)}, 2)" if given == "radius" else f"answer round(pi * {vnum(x)}, 2)"
        v2 = shown(2 * PI * r if given == "radius" else PI * x, 2)
        return Problem(ask=spin(r2, "<And the distance round it?|What about its circumference?|How far round is that?|And round the edge?|"
                                    "What is the circumference of it?|Can you do the circumference too?|So how long is its edge?|And how far is it all the way round?>"),
                       program=prog2, expect=v2,
                       say=[f"About {v2} {unit}.", f"The circumference is about {v2} {unit}.", f"It is about {v2} {unit} round.", f"That is about {v2} {unit} round the edge."])

    def other(r2, correction=False):
        x2 = F(pick(r2, [n for n in range(max(1, int(x) - 9), int(x) + 10) if n != x]))
        prog2, v2, e2 = area_of(x2, given, p)
        return Problem(ask=f"I meant a {given} of {vnum(x2)} {unit}." if correction else spin(r2, f"<And with a {given} of {vnum(x2)} {unit}?|What about a {given} of {vnum(x2)} {unit}?|"
                                    f"What if the {given} were {vnum(x2)} {unit}?|How about one with a {given} of {vnum(x2)} {unit}?|"
                                    f"Same again for a {given} of {vnum(x2)} {unit}?|And if its {given} is {vnum(x2)} {unit}?>"),
                       program=prog2, expect=e2,
                       say=[f"About {v2} square {words}.", f"Then it is about {v2} {unit}².", f"That one covers about {v2} square {words}.", f"That gives about {v2} {unit}²."])

    return Problem(
        ask=ask, program=prog, expect=expect,
        say=[f"About {v} square {words}.", f"The area is about {v} {unit}².", f"It covers about {v} square {words}.", f"That is {v} square {words}, rounded.",
             f"You would need about {v} square {words} to cover it.", f"So its area is about {v} {unit}².", f"It comes to about {v} square {words}.",
             f"With a {given} of {vnum(x)} {unit}, about {v} square {words}.", f"For that {what}, about {v} {unit}².",
             f"There are about {v} square {words} in it.", f"Roughly {v} {unit}² in all."],
        follow=[round_it, other], correct=lambda r: other(r, True),
        explain=spin(rng, "<The area of a circle is pi times the radius squared.|Pi times the radius times the radius.>" if given == "radius" else
                          "<The area is pi times the radius squared, and the radius is half the diameter.|"
                          "Half of the diameter is the radius, and the area is pi times that squared.>"))


@family("geometry", 1.2)
def circle_back(rng):
    mode = pick(rng, ["across", "across", "radius", "from_area"])
    p = 2 if rng.random() < 0.75 else 1
    tail = "" if p == 2 else " " + places_words(p)
    if mode == "from_area":
        what, unit = pick(rng, [("pond", "m"), ("flowerbed", "m"), ("round rug", "m"), ("round lawn", "m"), ("table top", "cm"),
                                ("circle", "cm"), ("circle", "m"), ("round patio", "m")])
        a = rng.randint(3, 400)
        v = shown(root(F(a) / PI), p)
        words = UNIT_WORD[unit]
        return Problem(
            ask=spin(rng, pick(rng, [
                f"<A|The|My|Our> {what} covers {a} square {words}. <What is its radius|How far is it from the middle to the edge>{tail}?",
                f"<What is|What's> the radius of {an(what)} {what} <with an area of|that covers> {a} square {words}{tail}?",
                f"A circle has an area of {a} square {words}. <What's|What is> its radius{tail}?",
                f"I want {an(what)} {what} <of|covering> {a} square {words}. What radius <is that|do I need>{tail}?",
                f"Radius of a circle with area {a} square {words}{tail}?"])),
            program=f"answer round(sqrt({a} / pi), {p})", expect=v,
            say=[f"About {v} {unit}.", f"The radius is about {v} {unit}.", f"It is about {v} {unit} from the middle to the edge.",
                 f"A radius of about {v} {unit}.", f"That needs a radius of about {v} {unit}.", f"So the radius is about {v} {unit}.",
                 f"For {a} square {words}, about {v} {unit}.", f"You would want a radius of about {v} {unit} for that.",
                 f"That is {v} {unit}, rounded.", f"It comes to a radius of about {v} {unit}."],
            follow=[lambda r2: _other_area(r2, what, unit, a, p)],
            explain=spin(rng, "<The area is pi times the radius squared, so the radius is the square root of the area over pi.|"
                              "I divided the area by pi and took the square root.>"))
    what, unit, lo, hi = pick(rng, [("tree trunk", "cm", 60, 300), ("pillar", "cm", 80, 250), ("round table", "cm", 250, 600),
                                    ("pond", "m", 10, 90), ("wheel", "cm", 120, 260), ("circle", "cm", 10, 200),
                                    ("circle", "m", 5, 100), ("barrel", "cm", 150, 260), ("roundabout", "m", 50, 200)])
    c = rng.randint(lo, hi)
    with_unit = rng.random() < 0.5
    u = f" {unit}" if with_unit else ""
    if mode == "across":
        prog, v = f"answer round({c}{u} / pi, {p})", shown(F(c) / PI, p)
        q = "<How wide is it|What's its diameter|How far is it across|How thick is it|What is its diameter>"
        of, name = "diameter", "across"
    else:
        prog, v = f"answer round({c}{u} / (2 * pi), {p})", shown(F(c) / (2 * PI), p)
        q = "<What's its radius|What is its radius|How far is it from the middle to the edge>"
        of, name = "radius", "from the middle to the edge"

    def the_other(r2):
        if mode == "across":
            prog2, v2, what2 = f"answer round({c}{u} / (2 * pi), 2)", shown(F(c) / (2 * PI), 2), "radius"
        else:
            prog2, v2, what2 = f"answer round({c}{u} / pi, 2)", shown(F(c) / PI, 2), "diameter"
        return Problem(ask=spin(r2, f"<And the {what2}?|What about the {what2}?|So what is the {what2}?|And its {what2}?|What is the {what2} of it?|"
                                    f"Can you do the {what2} too?|How big is the {what2} then?|And if I want the {what2}?>"),
                       program=prog2, expect=v2 + u,
                       say=[f"About {v2} {unit}.", f"The {what2} is about {v2} {unit}.", f"It is about {v2} {unit}.", f"That makes the {what2} about {v2} {unit}."])

    def other(r2):
        c2 = pick(r2, [n for n in range(max(2, c - 40), c + 41) if n != c])
        prog2 = f"answer round({c2}{u} / pi, {p})" if mode == "across" else f"answer round({c2}{u} / (2 * pi), {p})"
        v2 = shown(F(c2) / PI if mode == "across" else F(c2) / (2 * PI), p)
        return Problem(ask=spin(r2, f"<And if it were {c2} {unit} round?|What about one that is {c2} {unit} round?|"
                                    f"What if it measured {c2} {unit}?|How about {c2} {unit} round?|And for {c2} {unit}?|Same again with {c2} {unit}?>"),
                       program=prog2, expect=v2 + u,
                       say=[f"About {v2} {unit}.", f"Then the {of} is about {v2} {unit}.", f"That one is about {v2} {unit} {name}.", f"That gives about {v2} {unit}."])

    return Problem(
        ask=spin(rng, pick(rng, [
            f"<A|The|My|Our> {what} is {c} {unit} <round|around|in circumference>. {q}{tail}?",
            f"<A|The> {what} measures {c} {unit} <round|around> the outside. {q}{tail}?",
            f"The circumference of <a|the> {what} is {c} {unit}. {q}{tail}?",
            f"<What is|What's> the {of} of {an(what)} {what} that is {c} {unit} <round|around>{tail}?",
            f"I measured {c} {unit} <round|around> <a|the|my> {what}. {q}{tail}?",
            f"A circle with a circumference of {c} {unit}: <what's|what is> its {of}{tail}?"])),
        program=prog, expect=v + u,
        say=[f"About {v} {unit}.", f"The {of} is about {v} {unit}.", f"It is about {v} {unit} {name}.", f"That is {v} {unit}, rounded.",
             f"So the {of} is about {v} {unit}.", f"With {c} {unit} round it, about {v} {unit} {name}.", f"It comes to about {v} {unit}.",
             f"A {of} of about {v} {unit}.", f"For that {what}, about {v} {unit} {name}.", f"You would measure about {v} {unit} {name}.",
             f"Roughly {v} {unit} {name}."],
        follow=[the_other, other],
        explain=spin(rng, "<The circumference is pi times the diameter, so the diameter is the circumference over pi.|"
                          "I divided the distance round by pi.>" if mode == "across" else
                          "<The circumference is 2 times pi times the radius, so I divided it by 2 times pi.|"
                          "The distance round, divided by 2 times pi, gives the radius.>"))


def _other_area(r2, what: str, unit: str, a: int, p: int) -> Problem:
    a2 = pick(r2, [n for n in range(max(2, a - 60), a + 61) if n != a])
    v2 = shown(root(F(a2) / PI), p)
    words = UNIT_WORD[unit]
    return Problem(ask=spin(r2, f"<And for {a2} square {words}?|What about an area of {a2} square {words}?|What if it covered {a2} square {words}?|"
                                f"How about {a2} square {words}?|And if the area were {a2} square {words}?|Same again with {a2} square {words}?|"
                                f"And with {a2}?|What is the radius for {a2} square {words}?|Can you do {a2} square {words} too?|"
                                f"So what about one of {a2} square {words}?>"),
                   program=f"answer round(sqrt({a2} / pi), {p})", expect=v2,
                   say=[f"About {v2} {unit}.", f"Then the radius is about {v2} {unit}.", f"That one needs a radius of about {v2} {unit}.",
                        f"That gives about {v2} {unit}."])


@family("geometry", 0.7)
def cylinder_volume(rng):
    what, unit, rlo, rhi, hlo, hhi = pick(rng, [("tin", "cm", 3, 8, 6, 18), ("can", "cm", 3, 6, 8, 16), ("jar", "cm", 3, 7, 8, 20),
                                                ("barrel", "cm", 20, 40, 60, 110), ("water tank", "m", 1, 4, 1, 6),
                                                ("mug", "cm", 3, 5, 7, 12), ("candle", "cm", 2, 6, 8, 25),
                                                ("bucket", "cm", 12, 18, 20, 35), ("cylinder", "cm", 2, 20, 3, 40),
                                                ("pipe", "cm", 2, 10, 50, 300)])
    r, h = rng.randint(rlo, rhi), rng.randint(hlo, hhi)
    p = 2 if rng.random() < 0.8 else 1
    tail = "" if p == 2 else " " + places_words(p)
    words = UNIT_WORD[unit]
    tall = "long" if what == "pipe" else "<tall|high>"
    v = shown(PI * r * r * h, p)

    def other(r2):
        h2 = pick(r2, [n for n in range(max(1, h - 9), h + 10) if n != h])
        v2 = shown(PI * r * r * h2, p)
        return Problem(ask=spin(r2, f"<And if it were {h2} {unit} {tall}?|What about one that is {h2} {unit} {tall}?|What if the height were {h2} {unit}?|"
                                    f"How about {h2} {unit} {tall}?|Same again at {h2} {unit}?|And with a height of {h2} {unit}?>"),
                       program=f"answer round(pi * {r}^2 * {h2}, {p})", expect=v2,
                       say=[f"About {v2} cubic {words}.", f"Then it holds about {v2} cubic {words}.", f"That one is about {v2} cubic {words}.",
                            f"That gives about {v2} {unit}³."])

    def wider(r2):
        r3 = pick(r2, [n for n in range(max(1, r - 5), r + 6) if n != r])
        v2 = shown(PI * r3 * r3 * h, p)
        return Problem(ask=spin(r2, f"<And with a radius of {r3} {unit}?|What about a radius of {r3} {unit}?|What if the radius were {r3} {unit}?|"
                                    f"How about one with a radius of {r3} {unit}?|And if its radius is {r3} {unit}?|Same height, radius {r3} {unit}?>"),
                       program=f"answer round(pi * {r3}^2 * {h}, {p})", expect=v2,
                       say=[f"About {v2} cubic {words}.", f"Then it holds about {v2} cubic {words}.", f"That one is about {v2} cubic {words}.",
                            f"That gives about {v2} {unit}³."])

    return Problem(
        ask=spin(rng, pick(rng, [
            f"<A|The|My> {what} has a radius of {r} {unit} and is {h} {unit} {tall}. <What is its volume|How much does it hold|How big is it inside>{tail}?",
            f"<What is|What's> the volume of {an(what)} {what} <with a radius of|of radius> {r} {unit} and a height of {h} {unit}{tail}?",
            f"Volume of a cylinder, radius {r} {unit}, height {h} {unit}{tail}?",
            f"<A|The> {what} is {h} {unit} {tall} with a radius of {r} {unit}. How many cubic {words} is that{tail}?",
            f"<Work out|Calculate|Find> the volume of a cylinder with radius {r} {unit} and height {h} {unit}{tail}<.|, please.>",
            f"How many cubic {words} <fit in|go into> {an(what)} {what} of radius {r} {unit} that is {h} {unit} {tall}{tail}?"])),
        program=f"answer round(pi * {r}^2 * {h}, {p})", expect=v,
        say=[f"About {v} cubic {words}.", f"The volume is about {v} cubic {words}.", f"It holds about {v} cubic {words}.",
             f"That is {v} cubic {words}, rounded.", f"So its volume is about {v} {unit}³.", f"It comes to about {v} cubic {words}.",
             f"With a radius of {r} {unit} and {h} {unit} of height, about {v} cubic {words}.", f"For that {what}, about {v} {unit}³.",
             f"There are about {v} cubic {words} in it.", f"You could fit about {v} cubic {words} into it.", f"Roughly {v} {unit}³ in all."],
        follow=[other, wider],
        explain=spin(rng, f"<The volume is the area of the round end, pi times the radius squared, times the height.|"
                          f"Pi times the radius squared, times how {tall} it is.>"))

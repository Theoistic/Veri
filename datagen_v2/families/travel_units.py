"""Travel (distance, speed, time) and units (conversions and measures).

Every factor below is exact and written out here, apart from Veri's table: the answer is worked out a second way.

How Veri prints what these families answer:
  - a quantity whose number ends as a decimal: "2.5 h", "25000 cm^2", "2.7 g/cm^3"; otherwise "(4 h) / 3";
  - a quantity keeps the spelling the program used: `24 nmi / 8 kn` is "3 nmi/kn" (no simplifying), so convert with `in`;
  - `time - time` is in min, `time + duration` prints "time(9, 5)";
  - `solve [..] for [a, b]` works on plain numbers only (no units) and prints "a = 15, b = 3";
  - a record prints "(hours: 4, minutes: 14)"; `round` takes a plain number, so divide by "1 unit" first.

Helpers here that core does not have: `pose` (puts facts and a question together in one of several sentence forms),
`Who` (who moves, with the verb agreeing), and the spelling templates DW, VW, HM, UN, QW.
"""

from __future__ import annotations

import re
from fractions import Fraction as F
from math import floor

from core import CITIES, NAMES, Problem, an, dec, family, ident, money, people, pick, plural, say_time, spin, vnum

# ------------------------------------------------------------------------------------------------- helpers


def q(x, unit: str) -> str:
    """A quantity as Veri prints it: "2.5 h", or "(4 h) / 3" when the number does not end as a decimal."""
    x = F(x)
    s = vnum(x)
    return f"({x.numerator} {unit}) / {x.denominator}" if "/" in s else f"{s} {unit}"


def ends(x, places: int) -> bool:
    """x is exactly a decimal with at most `places` digits after the point."""
    return dec(x, places) == F(x)


def about(exact, shown) -> str:
    return "" if F(exact) == F(shown) else "about "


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


def dur_of(expr: str, mins) -> tuple[str, str, str, str]:
    """(program line, Veri's answer, words, "about " or "") for a duration of `mins` minutes that `expr` computes."""
    mins = F(mins)
    if mins.denominator == 1:
        if mins >= 60 and mins % 30 == 0:
            return f"{expr} in h", q(mins / 60, "h"), plural(mins / 60, "hour"), ""
        return f"{expr} in min", q(mins, "min"), plural(mins, "minute"), ""
    r = dec(mins, 0)
    wrap = f"({expr})" if any(c in expr for c in "+-") else expr
    return f"round({wrap} / 1 min)", vnum(r), plural(r, "minute"), "about "


def hm_text(mins: int) -> str:
    """"2 hours 15 minutes", "45 minutes", "3 hours" for a reply."""
    h, m = divmod(mins, 60)
    parts = ([plural(h, "hour")] if h else []) + ([plural(m, "minute")] if m else [])
    return " ".join(parts)


def hm_prog(mins: int, wrap: bool = False) -> str:
    """The same duration in Veri: "2 h + 15 min", "45 min", "3 h" (in brackets with `wrap` when it is a sum)."""
    h, m = divmod(mins, 60)
    parts = ([f"{h} h"] if h else []) + ([f"{m} min"] if m else [])
    s = " + ".join(parts)
    return f"({s})" if wrap and len(parts) > 1 else s


def HM(mins: int) -> str:
    """A duration for a question, in several spellings."""
    h, m = divmod(mins, 60)
    if h and m:
        return (f"<{plural(h, 'hour')} {plural(m, 'minute')}|{plural(h, 'hour')} and {plural(m, 'minute')}"
                f"|{h} h {m} min>")
    return f"<{plural(h, 'hour')}|{h} h>" if h else f"<{plural(m, 'minute')}|{m} min>"


def clock(rng, lo: int = 6, hi: int = 14) -> tuple[int, int]:
    return rng.randint(lo, hi), pick(rng, [0, 0, 5, 10, 15, 20, 30, 40, 45, 50])


def later(h: int, m: int, mins: int) -> tuple[int, int]:
    t = (h * 60 + m + mins) % (24 * 60)
    return t // 60, t % 60


def tval(h: int, m: int) -> str:
    return f"time({h}, {m})"


def hms_prog(total: str, secs: int) -> tuple[str, str]:
    """(answer line, Veri's answer) for a whole number of seconds held by the Veri name `total`: hours, minutes and
    seconds when there is an hour, else minutes and seconds."""
    if secs >= 3600:
        return (f"answer (hours: floor({total} / 3600), minutes: floor({total} mod 3600 / 60), seconds: {total} mod 60)",
                f"(hours: {secs // 3600}, minutes: {secs % 3600 // 60}, seconds: {secs % 60})")
    return (f"answer (minutes: floor({total} / 60), seconds: {total} mod 60)",
            f"(minutes: {secs // 60}, seconds: {secs % 60})")


def hms_words(secs: int) -> str:
    h, rest = divmod(secs, 3600)
    m, s = divmod(rest, 60)
    parts = ([plural(h, "hour")] if h else []) + ([plural(m, "minute")] if m else []) + ([plural(s, "second")] if s else [])
    return " ".join(parts) if parts else "0 seconds"


def hms_ask(h: int, m: int, s: int) -> tuple[str, str]:
    """(question words, Veri sum) for h:m:s, leaving out parts that are 0."""
    words = []
    prog = []
    for n, one, short, unit in ((h, "hour", "h", "h"), (m, "minute", "min", "min"), (s, "second", "s", "s")):
        if n:
            words.append(f"<{plural(n, one)}|{n} {short}>")
            prog.append(f"{n} {unit}")
    return " ".join(words), " + ".join(prog)


# The one sentence frame helper: facts (spun sentences, without their full stop), a direct question (without its
# question mark, as it reads in the middle of a sentence), the same question embedded ("how long it takes"), and the
# facts as one clause for an "if" sentence. One of these forms is drawn:
#   facts. Question?  |  Question? facts.  |  facts. So question?  |  Can you work out emb? facts.  |
#   facts. Could you tell me emb?  |  facts. Please work out emb.  |  facts. I'd like to know emb.  |
#   If clause, question?  |  Question if clause?
CANQ = "<Can you|Could you> <work out|tell me|figure out>"
PLEASE = "<Please work out|Work out|Tell me|Figure out|Help me work out>"
WANT = "<I want to know|I'd like to know|I need to know|I'm trying to work out>"


def pose(rng, facts, ques: str, emb: str | None = None, iff: str | None = None, shuffle: bool = True) -> str:
    fs = [spin(rng, f) for f in facts]
    if shuffle:
        rng.shuffle(fs)
    body = " ".join(cap(f) + "." for f in fs)
    qq = spin(rng, ques)
    if ques[:1].islower() or ques.startswith("<"):
        first = re.match(r"[A-Za-z']+", qq)
        if first and first.group(0) not in NAMES and first.group(0) != "I":
            qq = qq[:1].lower() + qq[1:]
    forms = ["fq", "fq", "qf", "so"] + (["can1", "can2", "please", "want"] if emb else []) + (["if", "qif"] if iff else [])
    form = pick(rng, forms)
    text = {"fq": lambda: f"{body} {cap(qq)}?",
            "qf": lambda: f"{cap(qq)}? {body}",
            "so": lambda: f"{body} <So|Then|And|OK, so> {qq}?",
            "can1": lambda: f"{CANQ} {emb}? {body}",
            "can2": lambda: f"{body} {CANQ} {emb}?",
            "please": lambda: f"{body} {PLEASE} {emb}<.|, please.>",
            "want": lambda: f"{body} {WANT} {emb}.",
            "if": lambda: f"If {iff}, {qq}?",
            "qif": lambda: f"{cap(qq)} if {iff}?"}[form]()
    return spin(rng, text)


# ways to open a reply, with different function words so that the replies differ in form
PRE = "<That's|It's|That is|It is|The answer is|So it's|That would be|That gives|That comes to|You get>"
PRE_ABOUT = "<That's about|About|It is about|That is roughly|The answer is about|So it's about|That comes to about|You get about|It works out to about>"


def asks(rng, *args, **kw) -> list[str]:
    """Two wordings of one question."""
    return [pose(rng, *args, **kw) for _ in range(2)]


def S(rng, text: str) -> str:
    return spin(rng, text)


FU_PRE = ["", "", "", "And ", "So ", "OK, and ", "Now ", "Also, ", "Then ", "One more: ", "Next: "]


def fu(rng, text: str) -> str:
    """A follow-up question, sometimes opened with a few words ("And", "So", "Now") that change nothing."""
    t = spin(rng, text)
    pre = pick(rng, FU_PRE)
    if not pre or re.match(r"(And|So|Then|Now|Also|OK)\b", t):
        return t
    first = re.match(r"[A-Za-z']+", t)
    if first and (first.group(0) in NAMES or first.group(0) in ("I", "I'd", "I'm")):
        return pre + t
    return pre + t[:1].lower() + t[1:]


# who moves, with the verb agreeing
_PAST = {"drive": "drove", "go": "went", "run": "ran", "ride": "rode", "leave": "left", "get": "got", "take": "took",
         "do": "did", "set": "set", "make": "made", "have": "had", "travel": "travelled", "swim": "swam"}


def conj(base: str, third: bool) -> str:
    w, _, rest = base.partition(" ")
    if third:
        w = {"go": "goes", "have": "has", "do": "does"}.get(w, w + ("es" if re.search(r"(s|x|z|ch|sh)$", w) else "s"))
    return w + (" " + rest if rest else "")


def past(base: str) -> str:
    w, _, rest = base.partition(" ")
    w = _PAST.get(w, w + ("d" if w.endswith("e") else "ed"))
    return w + (" " + rest if rest else "")


class Who:
    """A subject ("I", "we", "Kai", "the train") and the verbs it moves with."""

    def __init__(self, s: str, verbs=("go",)):
        self.s, self.verbs = s, list(verbs)
        self.third = s not in ("I", "we", "you")
        self.obj = {"I": "me", "we": "us"}.get(s, s)
        self.pos = {"I": "my", "we": "our", "you": "your"}.get(s, s + "'s")
        self.do = "does" if self.third else "do"
        self.was = "were" if s in ("we", "you") else "was"
        self.be = "am" if s == "I" else "are" if s in ("we", "you") else "is"

    def v(self, *bases) -> str:
        forms = list(dict.fromkeys(conj(b, self.third) for b in bases))
        return forms[0] if len(forms) == 1 else "<" + "|".join(forms) + ">"

    def p(self, *bases) -> str:
        forms = list(dict.fromkeys(past(b) for b in bases))
        return forms[0] if len(forms) == 1 else "<" + "|".join(forms) + ">"

    @property
    def go(self) -> str:
        return self.v(*self.verbs)

    @property
    def went(self) -> str:
        return self.p(*self.verbs)

    @property
    def S(self) -> str:
        return cap(self.s)

    def reply(self) -> "Who":
        """The same subject as the assistant says it: I and we become you."""
        return Who("you" if self.s in ("I", "we") else self.s, self.verbs)


ACTORS = {
    "car": [("I", ["drive"]), ("we", ["drive"]), ("NAME", ["drive"]), ("the car", ["go", "travel"])],
    "train": [("the train", ["run", "travel", "go"])],
    "bus": [("the bus", ["go", "travel"]), ("the coach", ["go", "travel"])],
    "truck": [("the truck", ["go", "travel"]), ("the lorry", ["go", "travel"])],
    "ferry": [("the ferry", ["sail", "travel"])],
    "cyclist": [("I", ["cycle", "ride"]), ("we", ["cycle", "ride"]), ("NAME", ["cycle", "ride"])],
    "runner": [("I", ["run"]), ("NAME", ["run"])],
    "hiker": [("we", ["walk", "hike"]), ("NAME", ["walk", "hike"]), ("I", ["walk", "hike"])],
}


def who(rng, veh: str) -> Who:
    s, verbs = pick(rng, ACTORS[veh])
    return Who(pick(rng, NAMES) if s == "NAME" else s, verbs)


# exact sizes, in metres, kilograms, litres, square metres and metres per second
LEN = {"km": F(1000), "m": F(1), "cm": F(1, 100), "mm": F(1, 1000), "mi": F("1609.344"), "ft": F("0.3048"),
       "inch": F("0.0254"), "yd": F("0.9144"), "nmi": F(1852), "dm": F(1, 10)}
LB = F("0.45359237")
MASS = {"kg": F(1), "g": F(1, 1000), "mg": F(1, 10 ** 6), "lb": LB, "oz": LB / 16, "st": 14 * LB, "t": F(1000)}
GAL = F("3.785411784")
IGAL = F("4.54609")
VOL = {"L": F(1), "mL": F(1, 1000), "cL": F(1, 100), "dL": F(1, 10), "us_gallon": GAL, "us_cup": GAL / 16,
       "us_fluid_ounce": GAL / 128, "us_tablespoon": GAL / 256, "us_teaspoon": GAL / 768, "imperial_gallon": IGAL,
       "imperial_pint": IGAL / 8, "us_pint": GAL / 8, "us_quart": GAL / 4, "imperial_quart": IGAL / 4}
AREA = {"m^2": F(1), "ft^2": LEN["ft"] ** 2, "ha": F(10000), "acre": F("4046.8564224"), "km^2": F(10 ** 6),
        "cm^2": F(1, 10 ** 4)}
SPEED = {"km/h": F(1000, 3600), "m/s": F(1), "mph": LEN["mi"] / 3600, "kn": F(1852, 3600)}

# (one, many) as a person writes each unit in a reply
WORDS = {"km": ("km", "km"), "m": ("metre", "metres"), "cm": ("cm", "cm"), "mm": ("mm", "mm"), "mi": ("mile", "miles"),
         "ft": ("foot", "feet"), "inch": ("inch", "inches"), "yd": ("yard", "yards"), "nmi": ("nautical mile", "nautical miles"),
         "kg": ("kg", "kg"), "g": ("g", "g"), "lb": ("pound", "pounds"), "oz": ("ounce", "ounces"),
         "st": ("stone", "stone"), "t": ("tonne", "tonnes"), "mg": ("mg", "mg"),
         "L": ("litre", "litres"), "mL": ("mL", "mL"), "cL": ("cL", "cL"), "dL": ("dL", "dL"),
         "us_gallon": ("US gallon", "US gallons"),
         "us_cup": ("cup", "cups"), "us_fluid_ounce": ("US fluid ounce", "US fluid ounces"),
         "us_tablespoon": ("tablespoon", "tablespoons"), "us_teaspoon": ("teaspoon", "teaspoons"),
         "imperial_gallon": ("imperial gallon", "imperial gallons"), "imperial_pint": ("imperial pint", "imperial pints"),
         "us_pint": ("US pint", "US pints"), "us_quart": ("US quart", "US quarts"),
         "m^2": ("square metre", "square metres"), "ft^2": ("square foot", "square feet"), "ha": ("hectare", "hectares"),
         "acre": ("acre", "acres"), "km^2": ("square kilometre", "square kilometres"), "cm^2": ("square centimetre", "square centimetres"),
         "mm^2": ("square millimetre", "square millimetres"), "cm^3": ("cm³", "cm³"), "m^3": ("cubic metre", "cubic metres"),
         "km/h": ("km/h", "km/h"), "m/s": ("m/s", "m/s"), "mph": ("mph", "mph"), "kn": ("knot", "knots")}

# the same units as a question may spell them: (one, many), alternatives in spin marks
QWORDS = {"km": ("<km|kilometre>", "<km|kilometres>"), "m": ("<m|metre>", "<m|metres>"), "cm": ("<cm|centimetre>", "<cm|centimetres>"),
          "mm": ("<mm|millimetre>", "<mm|millimetres>"), "mi": ("mile", "miles"), "ft": ("<foot|ft>", "<feet|ft>"),
          "inch": ("inch", "inches"), "yd": ("yard", "<yards|yd>"), "nmi": ("nautical mile", "nautical miles"),
          "kg": ("<kg|kilogram|kilo>", "<kg|kilograms|kilos>"), "g": ("<g|gram>", "<g|grams>"), "lb": ("<pound|lb>", "<pounds|lb>"),
          "oz": ("<ounce|oz>", "<ounces|oz>"), "st": ("stone", "stone"), "t": ("tonne", "tonnes"), "mg": ("<mg|milligram>", "<mg|milligrams>"),
          "L": ("<litre|L>", "<litres|L>"), "mL": ("<mL|millilitre>", "<mL|millilitres>"), "cL": ("<cL|centilitre>", "<cL|centilitres>"),
          "dL": ("<dL|decilitre>", "<dL|decilitres>"),
          "us_gallon": ("US gallon", "US gallons"), "us_cup": ("cup", "cups"), "us_fluid_ounce": ("US fluid ounce", "US fluid ounces"),
          "us_tablespoon": ("<tablespoon|tbsp>", "<tablespoons|tbsp>"), "us_teaspoon": ("<teaspoon|tsp>", "<teaspoons|tsp>"),
          "imperial_gallon": ("imperial gallon", "imperial gallons"), "imperial_pint": ("imperial pint", "imperial pints"),
          "us_pint": ("US pint", "US pints"), "us_quart": ("US quart", "US quarts"),
          "m^2": ("<square metre|m²>", "<square metres|m²>"), "ft^2": ("<square foot|sq ft>", "<square feet|sq ft>"),
          "ha": ("hectare", "hectares"), "acre": ("acre", "acres"), "km^2": ("<square kilometre|km²>", "<square kilometres|km²>"),
          "cm^2": ("<square centimetre|cm²>", "<square centimetres|cm²>"), "mm^2": ("<square millimetre|mm²>", "<square millimetres|mm²>"),
          "cm^3": ("<cubic centimetre|cm³>", "<cubic centimetres|cm³>"), "m^3": ("<cubic metre|m³>", "<cubic metres|m³>"),
          "km/h": ("<km/h|kilometres per hour>", "<km/h|kilometres per hour>"), "m/s": ("<m/s|metres per second>", "<m/s|metres per second>"),
          "mph": ("<mph|miles per hour>", "<mph|miles per hour>"), "kn": ("knot", "knots")}
# a unit as the thing asked for ("How many ... is that?"): words only, so the question reads well
UN = {"km": "<km|kilometres>", "m": "metres", "cm": "<cm|centimetres>", "mm": "<mm|millimetres>", "mi": "miles",
      "ft": "feet", "inch": "inches", "yd": "yards", "nmi": "nautical miles", "kg": "<kg|kilograms|kilos>",
      "g": "grams", "lb": "pounds", "oz": "ounces", "st": "stone", "t": "tonnes", "mg": "milligrams",
      "L": "litres", "mL": "<mL|millilitres>", "cL": "centilitres", "dL": "decilitres",
      "us_gallon": "US gallons", "us_cup": "cups", "us_fluid_ounce": "US fluid ounces", "us_tablespoon": "tablespoons",
      "us_teaspoon": "teaspoons", "imperial_gallon": "imperial gallons", "imperial_pint": "imperial pints",
      "us_pint": "US pints", "us_quart": "US quarts", "m^2": "square metres", "ft^2": "square feet", "ha": "hectares",
      "acre": "acres", "km^2": "square kilometres", "cm^2": "square centimetres", "mm^2": "square millimetres", "cm^3": "<cubic centimetres|cm³>",
      "m^3": "cubic metres", "km/h": "<km/h|kilometres per hour>",
      "m/s": "<m/s|metres per second>", "mph": "<mph|miles per hour>", "kn": "knots"}


def fx(x) -> F:
    """A number as an exact fraction; a float is read from its short decimal text (7.2, not 7.2000000000000002)."""
    return F(str(x)) if isinstance(x, float) else F(x)


def uw(x, unit: str) -> str:
    """"5 miles", "1 mile", "2.5 kg" for a reply."""
    x = fx(x)
    one, many_ = WORDS[unit]
    return f"{vnum(x)} {one if F(x) == 1 else many_}"


def QW(x, unit: str) -> str:
    """A quantity for a question, in the spellings people use."""
    x = fx(x)
    one, many_ = QWORDS[unit]
    return f"{vnum(x)} {one if F(x) == 1 else many_}"


def many(unit: str) -> str:
    return WORDS[unit][1]


def DW(x, u: str) -> str:
    return QW(x, u)


def VW(x, u: str) -> str:
    n = vnum(fx(x))
    return {"km/h": f"{n} <km/h|km an hour|kilometres an hour|kilometres per hour>",
            "mph": f"{n} <mph|miles an hour|miles per hour>"}[u]


# vehicles: speed range in km/h and in mph (low, high, step), and the longest trip in minutes
VEH = {"car": ((50, 130, 5), (30, 75, 5), 480), "train": ((60, 200, 10), (40, 120, 5), 480),
       "bus": ((40, 90, 5), (25, 60, 5), 360), "truck": ((50, 90, 5), (30, 60, 5), 480),
       "ferry": ((18, 45, 1), (12, 28, 1), 300), "cyclist": ((12, 32, 1), (8, 20, 1), 240),
       "runner": ((8, 16, 1), (5, 10, 1), 150), "hiker": ((3, 6, 1), (2, 4, 1), 360)}
KMU = {"d": "km", "v": "km/h", "vw": "km/h"}
TOWNS = ["Ashby", "Brookfield", "Eastwick", "Millbrook", "Northam", "Oakley", "Riverton", "Stonebridge", "Westfield",
         "Fairhaven", "Hillcrest", "Lakeview", "Pinewood", "Redcliff", "Southport", "Thornbury"]
GER = {"walk": "walking", "cycle": "cycling", "run": "running", "drive": "driving"}
MIU = {"d": "mi", "v": "mph", "vw": "mph"}


def dist_w(d, U) -> str:
    return f"{vnum(d)} km" if U["d"] == "km" else uw(d, "mi")


def trip(rng, mi: bool = False, veh: str | None = None, lo_min: int = 10):
    """(vehicle, speed, distance, minutes): a whole distance at a whole speed that takes whole minutes."""
    veh = veh or pick(rng, VEH)
    (klo, khi, ks), (mlo, mhi, ms), top = VEH[veh]
    lo, hi, step = (mlo, mhi, ms) if mi else (klo, khi, ks)
    while True:
        v = rng.randrange(lo, hi + 1, step)
        ts = [t for t in range(lo_min, top + 1, 5) if v * t % 60 == 0]
        if ts:
            t = pick(rng, ts)
            return veh, v, v * t // 60, t


def other_speed(rng, veh: str, mi: bool, d: int, not_: set) -> int:
    (klo, khi, ks), (mlo, mhi, ms), _ = VEH[veh]
    lo, hi, step = (mlo, mhi, ms) if mi else (klo, khi, ks)
    good = [v for v in range(lo, hi + 1, step) if v not in not_ and d * 60 % v == 0]
    rest = [v for v in range(lo, hi + 1, step) if v not in not_]
    return pick(rng, good) if good and rng.random() < 0.8 else pick(rng, rest)


def convert_follow(expr: str, value, frm: str, to: str, places: int = 1):
    """A follow-up: "What is that in miles?" for a distance (or speed) that `expr` computes in unit `frm`."""
    def make(r2):
        exact = F(value) * (LEN[frm] / LEN[to] if frm in LEN else SPEED[frm] / SPEED[to])
        sh = dec(exact, places)
        return Problem(
            ask=[fu(r2, f"<What is that in {UN[to]}?|And how many {UN[to]} is that?|Can you give me that in {UN[to]}?"
                       f"|And in {UN[to]}?|Convert that to {UN[to]}<, please|>.|How much is that in {UN[to]}?"
                       f"|What would that be in {UN[to]}?>")],
            program=f"answer round({expr} / 1 {to}, {places})", expect=vnum(sh),
            say=[S(r2, f"<{PRE}|It's|That comes to|That works out to|So it's> {about(exact, sh)}{uw(sh, to)}<.|, rounded.|.>")])
    return make


# ------------------------------------------------------------------------------------------------- travel

@family("travel", 3)
def time_for_distance(rng):
    mi = rng.random() < 0.3
    U = MIU if mi else KMU
    veh, v, d, t = trip(rng, mi)
    W = who(rng, veh)
    expr = f"{d} {U['d']} / {v} {U['v']}"
    line, exp, words, ab = dur_of(expr, t)
    prog = pick(rng, [f"answer {line}",
                      f"let distance = {d} {U['d']}\nlet speed = {v} {U['v']}\nanswer {dur_of('distance / speed', t)[0]}"])
    dw, vw = DW(d, U["d"]), VW(v, U["v"])
    facts = pick(rng, [[f"{W.s} {W.go} {dw} at {vw}"],
                       [f"<the trip|the route|the journey> is {dw}", f"{W.s} {W.go} at {vw}"],
                       [f"{W.s} {W.go} at <a steady|a constant|> {vw}", f"<the distance|the whole way> is {dw}"]])
    ques = (f"<how <long|much time> <does|will> <it|the trip|that> take<| {W.obj}>|what is the travel time"
            f"|what's the journey time>")
    emb = f"how <long|much time> <it takes|it will take|the trip takes|that takes><| {W.obj}>"
    iff = f"{W.s} {W.go} {dw} at {vw}"
    plain_v = f"{v} {U['vw']}"

    def faster(r2):
        v2 = other_speed(r2, veh, mi, d, {v})
        t2 = F(d * 60, v2)
        l2, e2, w2, ab2 = dur_of(f"{d} {U['d']} / {v2} {U['v']}", t2)
        v2w = VW(v2, U["v"])

        def diff(r3):
            slow, fast = (v, v2) if v2 > v else (v2, v)
            l3, e3, w3, ab3 = dur_of(f"{d} {U['d']} / {slow} {U['v']} - {d} {U['d']} / {fast} {U['v']}",
                                     F(d * 60, slow) - F(d * 60, fast))
            word = "quicker" if v2 > v else "slower"
            return Problem(
                ask=[fu(r3, f"<How much {word} is that than at {VW(v, U['v'])}?|So what's the difference between the two speeds?"
                           f"|How much time <is that|does that make> <in difference|between them>?"
                           f"|And the difference between {VW(v, U['v'])} and {v2w}?>")],
                program=f"answer {l3}", expect=e3,
                say=[S(r3, f"<The difference is|That's a difference of|It's|They differ by> {ab3}{w3}<.| in all.>")])

        return Problem(
            ask=[fu(r2, f"<And at {v2w}?|What if <it's|the speed is> {v2w}?|And if {W.s} {W.go} at {v2w}?"
                       f"|How long at {v2w} <then|instead>?|Same <trip|distance>, but at {v2w}?|What about at {v2w}?"
                       f"|Now try it at {v2w}.>")],
            program=f"answer {l2}", expect=e2,
            say=[S(r2, f"<At {v2} {U['vw']} it takes|Then it takes|That makes it|Then it's|At that speed it's> {ab2}{w2}.")],
            follow=[diff])

    def arrive(r2):
        h, m = clock(r2, 5, 23 - (t + 59) // 60)
        ah, am = later(h, m, t)
        R = W.reply()
        return Problem(
            ask=[fu(r2, f"<<If|Say> {W.s} {W.v('leave', 'set off', 'start')} at {say_time(h, m)}, <when|what time> {W.do} {W.s} "
                       f"<arrive|get there>?|And leaving at {say_time(h, m)}, what's the arrival time?"
                       f"|What time is arrival if {W.s} {W.v('leave')} at {say_time(h, m)}?"
                       f"|<Starting|Setting off> at {say_time(h, m)}, when <is arrival|{W.do} {W.s} get there>?>")],
            program=f"answer {tval(h, m)} + {expr}", expect=tval(ah, am),
            say=[S(r2, f"<{R.S} {R.v('arrive')} at|{R.S} {R.v('get')} there at|Arrival is at|That gets {R.obj} there at> "
                       f"{say_time(ah, am)}<.| on the dot.>")])

    return Problem(
        ask=asks(rng, facts, ques, emb, iff),
        program=prog, expect=exp,
        say=[S(rng, f"<It takes|That takes|It will take|The trip takes|That's|You're looking at|The trip is> {ab}{words}"
                    f"<.|, at {plain_v}.| at that speed.>")],
        follow=[faster, arrive],
        clarify=(S(rng, f"<How long does it take {W.obj} to <go|travel|cover> {dw}?|How long will {dw} take {W.obj}?"
                        f"|{W.S} {W.v('have')} {dw} to go. How long will that take?>"),
                 S(rng, "<At what speed?|What speed?|How fast is the trip?|At what speed, though?>"),
                 S(rng, f"<{vw}.|At {vw}.|{W.S} {W.go} at {vw}.>")),
    )


@family("travel", 2)
def distance_in_time(rng):
    mi = rng.random() < 0.3
    U = MIU if mi else KMU
    veh = pick(rng, VEH)
    W = who(rng, veh)
    (klo, khi, ks), (mlo, mhi, ms), top = VEH[veh]
    lo, hi, step = (mlo, mhi, ms) if mi else (klo, khi, ks)
    v = rng.randrange(lo, hi + 1, step)
    t = pick(rng, [x for x in list(range(15, top + 1, 15)) + list(range(10, min(top, 120), 5)) if ends(F(v * x, 60), 2)])
    dist = F(v * t, 60)
    prog = pick(rng, [f"answer {v} {U['v']} * {hm_prog(t, True)} in {U['d']}",
                      f"let speed = {v} {U['v']}\nlet duration = {hm_prog(t)}\nanswer speed * duration in {U['d']}"])
    other = "mi" if not mi else "km"
    hm, vw = HM(t), VW(v, U["v"])
    facts = pick(rng, [[f"{W.s} {W.go} at {vw} for {hm}"], [f"{W.s} {W.go} for {hm} at {vw}"],
                       [f"{W.s} {W.go} at <a steady|a constant|> {vw}", f"the <trip|journey> <lasts|takes> {hm}"]])
    ques = (f"<how far {W.do} {W.s} <get|go|travel>|what distance {W.do} {W.s} cover|how many {UN[U['d']]} is that"
            f"|how far is that>")
    emb = f"<how far {W.s} {W.v('get', 'go', 'travel')}|what distance {W.s} {W.v('cover')}|how far that is>"
    iff = f"{W.s} {W.go} at {vw} for {hm}"

    def longer(r2):
        t2 = pick(r2, [x for x in range(30, top + 61, 15) if x != t and ends(F(v * x, 60), 2)] or [60 if t != 60 else 120])
        d2 = F(v * t2, 60)
        return Problem(
            ask=[fu(r2, f"<And in {HM(t2)}?|How far in {HM(t2)} then?|What about {HM(t2)}?|And if <the trip lasts|it's> {HM(t2)}?"
                       f"|Same speed for {HM(t2)}: how far?|And for {HM(t2)}?>")],
            program=f"answer {v} {U['v']} * {hm_prog(t2, True)} in {U['d']}", expect=q(d2, U["d"]),
            say=[S(r2, f"<In {hm_text(t2)} it's|That's|Then it's|It comes to> {dist_w(d2, U)}<.| at the same speed.>")],
            follow=[convert_follow(f"{v} {U['v']} * {hm_prog(t2, True)}", d2, U["d"], other)])

    return Problem(
        ask=asks(rng, facts, ques, emb, iff),
        program=prog, expect=q(dist, U["d"]),
        say=[S(rng, f"<{PRE}|It comes to|The distance is|That makes|That works out to|In total that's> {dist_w(dist, U)}"
                    f"<.| in {hm_text(t)}.| at that speed.>")],
        follow=[convert_follow(f"{v} {U['v']} * {hm_prog(t, True)}", dist, U["d"], other), longer],
    )


@family("travel", 2)
def average_speed(rng):
    mi = rng.random() < 0.3
    U = MIU if mi else KMU
    veh, v, d, t = trip(rng, mi, lo_min=20)
    W = who(rng, veh)
    dw = DW(d, U["d"])
    iff = None
    if veh in ("train", "bus", "ferry", "car") and rng.random() < 0.5:
        h, m = clock(rng, 5, 23 - (t + 59) // 60)
        ah, am = later(h, m, t)
        facts = pick(rng, [[f"{W.s} {W.p('leave', 'set off')} at {say_time(h, m)} and <arrived|got in|got there> at {say_time(ah, am)}",
                            f"<the trip|the distance|the journey> <was|is> {dw}"],
                           [f"{W.s} {W.p('cover')} {dw}, <leaving|setting off> at {say_time(h, m)} and arriving at {say_time(ah, am)}"]])
        span = f"({tval(ah, am)} - {tval(h, m)})"
    else:
        hm = HM(t)
        facts = pick(rng, [[f"{W.s} {W.p('cover', *W.verbs)} {dw} in {hm}"],
                           [f"<the trip|the journey> <was|is> {dw}", f"<it took|{W.s} took|that took> {hm}"]])
        iff = f"{W.s} {W.p('cover', *W.verbs)} {dw} in {hm}"
        span = hm_prog(t, True)
    prog = pick(rng, [f"answer {d} {U['d']} / {span} in {U['v']}",
                      f"let distance = {d} {U['d']}\nlet duration = {span}\nanswer distance / duration in {U['v']}"])
    ques = (f"<what was {W.pos} average speed|what was the average speed|how fast did {W.s} go on average"
            f"|what speed did {W.s} average|what was {W.pos} speed on average>")
    emb = f"<what {W.pos} average speed was|what the average speed was|how fast {W.s} went on average>"
    other = "km/h" if mi else "mph"
    vw = f"{v} {U['vw']}"

    def farther(r2):
        d2 = pick(r2, [x for x in range(10, 4 * d + 20, 5 if d > 20 else 1) if x != d and x * 60 % v == 0] or [2 * d])
        l2, e2, w2, ab2 = dur_of(f"{d2} {U['d']} / {v} {U['v']}", F(d2 * 60, v))
        return Problem(
            ask=[fu(r2, f"<At that speed, how long would {DW(d2, U['d'])} take?|How long for {DW(d2, U['d'])} at the same speed?"
                       f"|And at the same average, how long is {DW(d2, U['d'])}?|Keeping that speed, how long would {DW(d2, U['d'])} take?"
                       f"|What about {DW(d2, U['d'])} at that speed?>")],
            program=f"answer {l2}", expect=e2,
            say=[S(r2, f"<{dist_w(d2, U)} would take|That would take|It would take|At {vw}, that's> {ab2}{w2}.")])

    return Problem(
        ask=asks(rng, facts, ques, emb, iff),
        program=prog, expect=q(v, U["v"]),
        say=[S(rng, f"<The average speed was|That's an average of|The average was|That works out to|On average that's"
                    f"|It comes to|The answer is> {vw}<.| over the trip.| for the whole trip.>")],
        follow=[convert_follow(f"{d} {U['d']} / {span}", v, U["v"], other), farther],
    )


@family("travel", 3)
def arrival_time(rng):
    mi = rng.random() < 0.25
    U = MIU if mi else KMU
    veh, v, d, t = trip(rng, mi, veh=pick(rng, ["car", "train", "bus", "cyclist", "ferry", "hiker", "car", "train"]))
    W = who(rng, veh)
    R = W.reply()
    expr = f"{d} {U['d']} / {v} {U['v']}"
    dw, vw = DW(d, U["d"]), VW(v, U["v"])
    if rng.random() < 0.3:  # the latest time to leave
        ah, am = clock(rng, 8 + (t + 59) // 60, 22)
        h, m = later(ah, am, -t)
        facts = [f"{W.s} <{W.v('need')} to|{W.v('have')} to|must> <arrive|be there> by {say_time(ah, am)}",
                 pick(rng, [f"the <trip|journey> is {dw} at {vw}", f"{W.s} {W.go} {dw} at {vw}"])]
        ques = (f"<when must {W.s} leave at the latest|what's the latest time {W.s} can <leave|set off>"
                f"|what is the latest {W.s} can leave|by what time must {W.s} set off>")
        emb = f"<when {W.s} must leave at the latest|the latest time {W.s} can <leave|set off>>"

        def buffer(r2):
            b = pick(r2, [10, 15, 20, 25, 30, 40, 45])
            bh, bm = later(h, m, -b)
            return Problem(
                ask=[fu(r2, f"<And if {W.s} {W.v('want')} {b} minutes to spare?|And with {an(b)} {b}-minute stop on the way?"
                       f"|Allowing {b} extra minutes, when then?|What if {W.s} {W.v('need')} {an(b)} {b}-minute break on the way?>")],
                program=f"answer {tval(ah, am)} - {expr} - {b} min", expect=tval(bh, bm),
                say=[S(r2, f"<<Then leave by|Then set off by> {say_time(bh, bm)}<.| at the latest.>|<Then the latest is|In that case it is> {say_time(bh, bm)}.>")])

        return Problem(
            ask=asks(rng, facts, ques, emb),
            program=pick(rng, [f"answer {tval(ah, am)} - {expr}",
                               f"let arrive = {tval(ah, am)}\nlet trip = {expr}\nanswer arrive - trip"]),
            expect=tval(h, m),
            say=[S(rng, f"<<Leave by|Set off by|{R.S} must leave by> {say_time(h, m)}<.| at the latest.>"
                        f"|<The latest is|The latest departure is|It is> {say_time(h, m)}.>")],
            follow=[buffer],
        )
    h, m = clock(rng, 5, 23 - (t + 59) // 60 - 1)
    ah, am = later(h, m, t)
    by = {"car": "drive", "train": "train ride", "bus": "bus ride", "cyclist": "ride", "ferry": "crossing", "hiker": "walk"}[veh]
    leave = W.v("leave", "set off", "start")
    facts = pick(rng, [[f"{W.s} {leave} at {say_time(h, m)}", f"{W.s} {W.go} {dw} at {vw}"],
                       [f"{W.s} {leave} at {say_time(h, m)} and {W.go} {dw} at {vw}"],
                       [f"the {by} is {dw}", f"{W.s} {W.go} at {vw}", f"{W.s} {leave} at {say_time(h, m)}"]])
    ques = f"<when|what time> <{W.do} {W.s} <arrive|get there|get in>|will {W.s} arrive>"
    emb = f"<when|what time> {W.s} <{W.v('arrive')}|will arrive|{W.v('get')} there>"
    iff = f"{W.s} {leave} at {say_time(h, m)} and {W.go} {dw} at {vw}"

    def stop(r2):
        b = pick(r2, [10, 15, 20, 25, 30, 40, 45, 60])
        bh, bm = later(h, m, t + b)
        return Problem(
            ask=[fu(r2, f"<And with {an(b)} {b}-minute stop on the way?|What if there's {an(b)} {b} minute break on the way?"
                       f"|Add {an(b)} {b}-minute stop. When then?|And if {W.s} {W.v('stop')} for {b} minutes?"
                       f"|With a break of {b} minutes, what time is arrival?>")],
            program=f"answer {tval(h, m)} + {expr} + {b} min", expect=tval(bh, bm),
            say=[S(r2, f"<Then it's|With the stop,|That makes it|Then arrival is at> {say_time(bh, bm)}.")])

    def how_long(r2):
        l2, e2, w2, ab2 = dur_of(expr, t)
        return Problem(
            ask=[fu(r2, f"<How long is the {by} itself?|So how long does the {by} take?|And how long is the {by}?"
                       f"|What's the travel time, then?|How much of that is travel time?>")],
            program=f"answer {l2}", expect=e2,
            say=[S(r2, f"<The {by} takes|It takes|That's|The travel time is> {w2}<.| exactly.>")])

    return Problem(
        ask=asks(rng, facts, ques, emb, iff),
        program=pick(rng, [f"answer {tval(h, m)} + {expr}",
                           f"let start = {tval(h, m)}\nlet trip = {expr}\nanswer start + trip"]),
        expect=tval(ah, am),
        say=[S(rng, f"<{R.S} {R.v('arrive')} at|{R.S} {R.v('get')} there at|Arrival is at|That's arrival at|{R.S} will arrive at> "
                    f"{say_time(ah, am)}<.| on the dot.>")],
        follow=[stop, how_long],
        clarify=(S(rng, f"<{W.S} {leave} at {say_time(h, m)} and {W.go} {dw}. When {W.do} {W.s} arrive?"
                        f"|If {W.s} {leave} at {say_time(h, m)} and {W.go} {dw}, what time {W.do} {W.s} get there?>"),
                 S(rng, "<At what speed?|How fast is the trip?|What speed, though?|And the speed?>"),
                 S(rng, f"<{vw}.|At {vw}.|{W.S} {W.go} at {vw}.>")),
    )


@family("travel", 2)
def two_legs(rng):
    while True:
        _, v1, d1, t1 = trip(rng, veh="car", lo_min=20)
        _, v2, d2, t2 = trip(rng, veh=pick(rng, ["car", "car", "bus"]), lo_min=15)
        if t1 + t2 <= 420:
            break
    b = pick(rng, [10, 15, 20, 25, 30, 40, 45, 60])
    h, m = clock(rng, 5, 23 - (t1 + t2 + b + 59) // 60)
    ah, am = later(h, m, t1 + t2 + b)
    road = pick(rng, [("motorway", "country roads"), ("highway", "town streets"), ("main road", "a mountain road"),
                      ("expressway", "back roads")])
    W = Who(pick(rng, ["I", "we", pick(rng, NAMES)]), ["drive"])
    R = W.reply()
    drive = f"{d1} km / {v1} km/h + {d2} km / {v2} km/h"
    prog = pick(rng, [f"let start = {tval(h, m)}\nlet driving = {drive}\nanswer start + driving + {b} min",
                      f"answer {tval(h, m)} + {drive} + {b} min"])
    k1, k2 = DW(d1, "km"), DW(d2, "km")
    s1, s2 = VW(v1, "km/h"), VW(v2, "km/h")
    brk = f"<{W.v('stop')} for {b} minutes|{W.v('take')} {an(b)} {b}-minute break|{W.v('rest')} for {b} min>"
    seq = f"{W.s} {W.v('leave', 'set off')} at {say_time(h, m)}, {W.go} {k1} on the {road[0]} at {s1}, {brk}, then {W.go} {k2} on {road[1]} at {s2}"
    body = pick(rng, [[seq],
                      [f"{W.s} {W.v('leave', 'set off')} at {say_time(h, m)}", f"first {W.s} {W.go} {k1} at {s1}",
                       f"then {W.s} {brk}", f"<after that|last of all|finally> {W.s} {W.go} {k2} at {s2}"],
                      [f"<Leaving|Setting off> at {say_time(h, m)}, {W.s} {W.go} {k1} at {s1}",
                       f"after {an(b)} {b}-minute <stop|break> {W.s} {W.go} the last {k2} at {s2}"]])
    ques = f"<when|what time> <{W.do} {W.s} <arrive|get there|reach the end>|will {W.s} arrive>"
    emb = f"<when|what time> {W.s} <{W.v('arrive')}|will arrive|{W.v('get')} there>"

    def fuel(r2):
        c = F(r2.randint(45, 95), 10)
        lit = F(d1 + d2) * c / 100
        p = F(r2.randint(140, 230), 100)
        sym, code = pick(r2, _CUR)

        def cost(r3):
            cst = dec(lit * p, 2)
            return Problem(
                ask=[fu(r3, f"<And at {sym}{vnum(p)} a litre, what does that cost?|What does that fuel cost at {sym}{vnum(p)} per litre?"
                           f"|If fuel is {sym}{vnum(p)} a litre, how much is that?|How much money is that at {sym}{vnum(p)}/L?>")],
                program=f"answer round(({d1} km + {d2} km) / 100 km * {vnum(c)} * {vnum(p)}, 2)",
                expect=vnum(cst),
                say=[S(r3, f"<{PRE}|It comes to|That costs|The fuel costs> {about(lit * p, cst)}{money(cst, sym)}<.| for the fuel.| in all.>")])

        return Problem(
            ask=[fu(r2, f"<If the car uses {vnum(c)} litres per 100 km, how much fuel is that?"
                       f"|How much fuel does that take at {vnum(c)} L per 100 km?"
                       f"|The car does {vnum(c)} L/100 km. How many litres for the whole drive?"
                       f"|At {vnum(c)} litres per 100 km, how much fuel do I burn?>")],
            program=f"answer ({d1} km + {d2} km) / 100 km * {vnum(c)}", expect=vnum(lit),
            say=[S(r2, f"<{PRE}|It takes|The drive uses|You'll burn> {vnum(lit)} litres<.| of fuel.| in all.>")],
            follow=[cost])

    def avg(r2):
        a = F((d1 + d2) * 60, t1 + t2 + b)
        r = dec(a, 1)
        return Problem(
            ask=[fu(r2, "<What's the average speed over the whole trip, break included?|And the average speed, counting the break?"
                       "|Including the stop, what's the average speed?|What average speed is that, with the break?>")],
            program=f"let driving = {drive}\nanswer round(({d1} km + {d2} km) / (driving + {b} min) / 1 km/h, 1)",
            expect=vnum(r),
            say=[S(r2, f"<The average is|That averages|It comes to|That's an average of> {about(a, r)}{vnum(r)} km/h<.|, with the break.>")])

    return Problem(
        ask=[pose(rng, body, ques, emb, shuffle=False) for _ in range(2)],
        program=prog, expect=tval(ah, am),
        say=[S(rng, f"<{R.S} {R.v('arrive')} at|{R.S} {R.v('get')} there at|Arrival is at|That gets {R.obj} there at"
                    f"|{R.S} will arrive at> {say_time(ah, am)}<.| on the dot.>")],
        follow=[fuel, avg],
    )


@family("travel", 2)
def meeting(rng):
    a, b = rng.sample(TOWNS, 2)
    what = pick(rng, [("train", "trains", 60, 160, 10), ("car", "cars", 50, 120, 5), ("cyclist", "cyclists", 12, 30, 1),
                      ("bus", "buses", 40, 90, 5)])
    veh, vehs, lo, hi, st = what
    while True:
        v1, v2 = rng.randrange(lo, hi + 1, st), rng.randrange(lo, hi + 1, st)
        t = pick(rng, list(range(15, 301, 15)))
        if v1 != v2 and t >= 30 and (v1 + v2) * t >= 1200 and (v1 + v2) * t % 60 == 0 and v1 * t % 15 == 0:
            break
    d = (v1 + v2) * t // 60
    hours = F(t, 60)
    x = v1 * hours
    fa = f"from_{ident(a)}"
    prog = pick(rng, [f"let hours = {d} km / ({v1} km/h + {v2} km/h)\nanswer (after: hours, {fa}: hours * {v1} km/h)",
                      f"let distance = {d} km\nlet closing = {v1} km/h + {v2} km/h\nlet hours = distance / closing\n"
                      f"answer (after: hours, {fa}: hours * {v1} km/h)"])
    dw, w1, w2 = DW(d, "km"), VW(v1, "km/h"), VW(v2, "km/h")
    f1 = f"<{a} and {b} are {dw} apart|it's {dw} from {a} to {b}|the <road|route> from {a} to {b} is {dw} long>"
    f2 = pick(rng, [f"<at the same time|at the same moment>, one {veh} leaves {a} for {b} at {w1} and another leaves {b} for {a} at {w2}",
                    f"two {vehs} set off towards each other at the same time, one from {a} at {w1} and one from {b} at {w2}",
                    f"{an(veh)} {veh} leaves {a} heading for {b} at {w1}, and at the same moment another leaves {b} heading for {a} at {w2}"])
    ques = (f"<when and where do they meet|after how long do they meet, and how far from {a}"
            f"|how long until they meet, and how far from {a} is that|when do they meet, and how far from {a}>")
    emb = f"<when and where they meet|when they meet and how far from {a}|how long until they meet and how far from {a} that is>"

    def at_clock(r2):
        h, m = clock(r2, 5, 23 - (t + 59) // 60)
        mh, mm = later(h, m, t)
        return Problem(
            ask=[fu(r2, f"<If both leave at {say_time(h, m)}, what time do they meet?|They both set off at {say_time(h, m)}. When do they meet?"
                       f"|Say they start at {say_time(h, m)}: what time is that?|And on the clock, if they leave at {say_time(h, m)}?>")],
            program=f"answer {tval(h, m)} + {d} km / ({v1} km/h + {v2} km/h)", expect=tval(mh, mm),
            say=[S(r2, f"<They meet at|At|That's|The {vehs} pass at> {say_time(mh, mm)}<.| exactly.>")])

    def from_b(r2):
        y = v2 * hours
        return Problem(
            ask=[fu(r2, f"<And how far is that from {b}?|How far from {b} do they meet?|And the distance from {b}?"
                       f"|What's that from the {b} end?|How far has the one from {b} gone by then?>")],
            program=f"let hours = {d} km / ({v1} km/h + {v2} km/h)\nanswer hours * {v2} km/h", expect=q(y, "km"),
            say=[S(r2, f"<They meet|It's|That's|The meeting point is> {vnum(y)} km from {b}.")])

    return Problem(
        ask=asks(rng, [f1, f2], ques, emb),
        program=prog, expect=f"(after: {q(hours, 'h')}, {fa}: {q(x, 'km')})",
        say=[S(rng, f"<<They meet after|The {vehs} meet after|They pass each other after> {plural(hours, 'hour')}, "
                    f"<{vnum(x)} km from {a}|at {vnum(x)} km from {a}>|It takes {plural(hours, 'hour')}, and they meet {vnum(x)} km from {a}|After {plural(hours, 'hour')} they meet, {vnum(x)} km out of {a}>"
                    f"<.|, if both keep to their speeds.|, as long as neither stops.>")],
        follow=[at_clock, from_b],
    )


@family("travel", 1.5)
def catch_up(rng):
    a, b = people(rng, 2)
    mode = pick(rng, [("walk", "cycle", 4, 6, 12, 25), ("cycle", "drive", 12, 22, 40, 70),
                      ("run", "cycle", 8, 12, 15, 28), ("drive", "drive", 50, 80, 70, 120)])
    va, vb, lo1, hi1, lo2, hi2 = mode
    while True:
        v1, v2 = rng.randint(lo1, hi1), rng.randint(lo2, hi2)
        k = pick(rng, [5, 10, 12, 15, 20, 25, 30, 40, 45, 60])
        if v2 > v1 and v1 * k % (v2 - v1) == 0:
            break
    t = F(v1 * k, v2 - v1)
    prog = pick(rng, [f"let head_start = {v1} km/h * {k} min\nanswer head_start / ({v2} km/h - {v1} km/h) in min",
                      f"answer {v1} km/h * {k} min / ({v2} km/h - {v1} km/h) in min"])
    w1, w2 = VW(v1, "km/h"), VW(v2, "km/h")
    A, B = Who(a), Who(b)
    body = pick(rng, [[f"{a} {A.v(va)} at {w1}", f"{k} minutes later, {b} {B.v(vb)} after {a} along the same <route|road> at {w2}"],
                      [f"{a} <sets off|leaves> and {A.v(va)} at {w1}", f"{b} leaves the same place {k} minutes later and {B.v(vb)} at {w2}"],
                      [f"{a} has {an(k)} {k}-minute head start, {GER[va]} at {w1}", f"{b} follows the same <route|road>, {GER[vb]} at {w2}"]])
    ques = (f"<how long after setting off does {b} catch up|how many minutes does {b} need to catch {a}"
            f"|how long does it take {b} to catch up|after how many minutes does {b} draw level with {a}>")
    emb = f"<how long it takes {b} to catch up|how many minutes {b} needs to catch {a}|how long {b} takes to draw level with {a}>"

    def where(r2):
        x = v2 * t / 60
        r = dec(x, 2)
        return Problem(
            ask=[fu(r2, f"<How far from the start is that?|And how far from the start does {b} catch up?|Where is that, measured from the start?"
                       f"|How many km from the start do they meet?>")],
            program=f"let catch = {v1} km/h * {k} min / ({v2} km/h - {v1} km/h)\nanswer round(catch * {v2} km/h / 1 km, 2)",
            expect=vnum(r),
            say=[S(r2, f"<{about(x, r).capitalize()}{vnum(r)} km from the start|It happens {about(x, r)}{vnum(r)} km out"
                       f"|At {about(x, r)}{vnum(r)} km from the start>.")])

    def lead(r2):
        y = F(v1 * k, 60)
        if ends(y, 2):
            pr, ex, said = f"answer {v1} km/h * {k} min in km", q(y, "km"), f"{vnum(y)} km"
        else:
            pr, ex, said = f"answer round({v1} km/h * {k} min / 1 km, 2)", vnum(dec(y, 2)), f"about {vnum(dec(y, 2))} km"
        return Problem(
            ask=[fu(r2, f"<How far ahead is {a} when {b} sets off?|What's {a}'s lead when {b} starts?|How big is the head start in km?"
                       f"|And how far has {a} gone by the time {b} leaves?>")],
            program=pr, expect=ex,
            say=[S(r2, f"<{a} is|That's|The lead is|{a} has gone> {said}<.| by then.>")])

    return Problem(
        ask=[pose(rng, body, ques, emb, shuffle=False) for _ in range(2)],
        program=prog, expect=q(t, "min"),
        say=[S(rng, f"<<{b} catches up after|{b} draws level after|It takes {b}|After|{PRE}> {plural(t, 'minute')}<.| of {GER[vb]}.>"
                    f"|<{b} needs|It takes {b}> {plural(t, 'minute')} to catch {a}<.| from setting off.>>")],
        follow=[where, lead],
    )


@family("travel", 1.5)
def round_trip_average(rng):
    veh = pick(rng, ["car", "cyclist", "boat", "truck", "bus"])
    lo, hi = {"car": (40, 120), "cyclist": (10, 30), "boat": (10, 40), "truck": (40, 90), "bus": (30, 80)}[veh]
    while True:
        v1, v2 = rng.sample(range(lo, hi + 1), 2)
        ways = [w for w in range(5, 301 if veh in ("car", "truck", "bus") else 61) if w * 60 % v1 == 0 and w * 60 % v2 == 0]
        if ways:
            break
    way = pick(rng, ways)
    avg = F(2 * v1 * v2, v1 + v2)
    if ends(avg, 1):
        prog, exp, shown = f"let way = {way} km\nanswer 2 * way / (way / {v1} km/h + way / {v2} km/h)", q(avg, "km/h"), avg
    else:
        shown = dec(avg, 1)
        prog, exp = f"let way = {way} km\nanswer round(2 * way / (way / {v1} km/h + way / {v2} km/h) / 1 km/h, 1)", vnum(shown)
    W = {"car": Who(pick(rng, ["I", "we", pick(rng, NAMES)]), ["drive"]), "cyclist": Who(pick(rng, ["I", "we", pick(rng, NAMES)]), ["cycle", "ride"]),
         "boat": Who("the boat", ["go", "travel"]), "truck": Who("the truck", ["go", "drive"]), "bus": Who("the bus", ["go", "travel"])}[veh]
    place = pick(rng, ["the coast", "the lake", "the next town", "the village", "the airport", "my parents' house", "the market"])
    w1, w2, ww = VW(v1, "km/h"), VW(v2, "km/h"), DW(way, "km")
    body = pick(rng, [[f"{W.s} {W.go} {ww} to {place} at {w1}", f"<on the way back|coming back|for the return> {W.s} {W.go} at {w2}"],
                      [f"it's {ww} to {place}", f"{W.s} {W.go} there at {w1} and back at {w2}"],
                      [f"there and back is {ww} each way", f"{W.s} {W.go} {w1} going and {w2} returning"]])
    ques = (f"<what is {W.pos} average speed for the round trip|what's the average speed over the whole trip"
            f"|what average speed is that for the round trip|how fast is that on average, there and back>")
    emb = f"<what {W.pos} average speed is for the round trip|the average speed over the whole trip>"

    def total(r2):
        mins = F(way * 60, v1) + F(way * 60, v2)
        l2, e2, w2_, ab2 = dur_of(f"{way} km / {v1} km/h + {way} km / {v2} km/h", mins)
        return Problem(
            ask=[fu(r2, "<How long does the whole round trip take?|And the total time there and back?|How much time is that in all?"
                       "|What's the total travel time?|And how long is that altogether?>")],
            program=f"answer {l2}", expect=e2,
            say=[S(r2, f"<The round trip takes|It takes|That's|Altogether it's> {ab2}{w2_}<.| in all.| there and back.>")])

    def out_only(r2):
        l2, e2, w2_, ab2 = dur_of(f"{way} km / {v1} km/h", F(way * 60, v1))
        return Problem(
            ask=[fu(r2, f"<How long is the way there?|And just the outward trip?|How long does the first leg take?|How long to {place}?>")],
            program=f"answer {l2}", expect=e2,
            say=[S(r2, f"<The way there takes|Going takes|That's|It takes> {ab2}{w2_}.")])

    return Problem(
        ask=[pose(rng, body, ques, emb, shuffle=False) for _ in range(2)],
        program=prog, expect=exp,
        say=[S(rng, f"<The average speed is|That's an average of|It averages|The average comes to|Over the round trip it's> "
                    f"{about(avg, shown)}{vnum(shown)} km/h<.|, not the plain middle of the two speeds.>")],
        follow=[total, out_only],
    )


_CUR = [("€", "EUR"), ("$", "USD"), ("£", "GBP")]


@family("travel", 2)
def fuel_cost(rng):
    sym, code = pick(rng, _CUR)
    W = Who(pick(rng, ["I", "we"]))
    if rng.random() < 0.3:  # miles per US gallon
        miles = rng.randint(20, 120) * 5
        mpg = rng.randint(18, 45)
        price = F(rng.randint(250, 520), 100)
        gal = F(miles, mpg)
        g2, c2 = dec(gal, 1), dec(gal * price, 2)
        prog = f"let gallons = {miles} / {mpg}\nanswer (gallons: round(gallons, 1), cost: round(gallons * {vnum(price)}, 2))"
        facts = [f"{W.pos} car <does|gets> {mpg} <miles per gallon|mpg>", f"<gas|fuel> is {sym}{money(price, '')} <a|per> gallon",
                 f"the <drive|trip> is {miles} miles"]
        ques = f"<how much fuel {W.do} {W.s} need, and what does it cost|how many gallons is that, and how much money>"
        emb = f"<how many gallons that takes and what it costs|how much fuel {W.s} need and what it will cost>"

        def back(r2):
            return Problem(
                ask=[fu(r2, "<And for the drive back as well?|What about there and back?|And if I drive back too?|For the round trip, then?>")],
                program=f"let gallons = 2 * {miles} / {mpg}\nanswer (gallons: round(gallons, 1), cost: round(gallons * {vnum(price)}, 2))",
                expect=f"(gallons: {vnum(dec(2 * gal, 1))}, cost: {vnum(dec(2 * gal * price, 2))})",
                say=[S(r2, f"<About|Roughly> {vnum(dec(2 * gal, 1))} gallons<,| and> {money(dec(2 * gal * price, 2), sym)} in all.")])

        return Problem(
            ask=asks(rng, facts, ques, emb),
            program=prog, expect=f"(gallons: {vnum(g2)}, cost: {vnum(c2)})",
            say=[S(rng, f"{PRE_ABOUT} {vnum(g2)} gallons<, costing|, so|, for> about {money(c2, sym)}.")],
            follow=[back],
        )
    km = rng.randint(4, 160) * 5
    c = F(rng.randint(40, 110), 10)
    price = F(rng.randint(140, 230), 100)
    lit = F(km) * c / 100
    cost = dec(lit * price, 2)
    prog = pick(rng, [f"let litres = {km} km / 100 km * {vnum(c)}\nanswer (litres: litres, cost: round(litres * {vnum(price)}, 2))",
                      f"let trip = {km} km\nlet per_100_km = {vnum(c)}\nlet price = {vnum(price)}\nlet litres = trip / 100 km * per_100_km\nanswer (litres: litres, cost: round(litres * price, 2))"])
    veh = pick(rng, ["car", "van", "camper", "car"])
    facts = [f"{W.pos} {veh} <uses|burns|needs> {vnum(c)} <litres|L> per 100 km",
             f"<fuel|petrol|diesel> <costs|is> {sym}{money(price, '')} <a|per> litre", f"the <trip|drive> is {km} km"]
    ques = (f"<how much fuel {W.do} {W.s} need, and what will it cost|how many litres is that, and how much will it cost"
            f"|how much fuel and how much money does the trip take>")
    emb = f"<how much fuel the trip takes and what it costs|how many litres {W.s} need and what they cost>"

    def price2(r2):
        p2 = F(r2.randint(140, 230), 100)
        while p2 == price:
            p2 = F(r2.randint(140, 230), 100)
        c2 = dec(lit * p2, 2)

        def both(r3):
            c3 = dec(2 * lit * p2, 2)
            return Problem(
                ask=[fu(r3, "<And there and back at that price?|What about the return trip too?|And for both ways?>")],
                program=f"answer round(2 * {km} km / 100 km * {vnum(c)} * {vnum(p2)}, 2)", expect=vnum(c3),
                say=[S(r3, f"<Both ways comes to|That's|Then it's> {about(2 * lit * p2, c3)}{money(c3, sym)}.")])

        return Problem(
            ask=[fu(r2, f"<And if fuel is {sym}{money(p2, '')} a litre?|What if the price is {sym}{money(p2, '')} per litre?"
                       f"|At {sym}{money(p2, '')} a litre instead?|Suppose fuel goes to {sym}{money(p2, '')}. What then?>")],
            program=f"answer round({km} km / 100 km * {vnum(c)} * {vnum(p2)}, 2)", expect=vnum(c2),
            say=[S(r2, f"<Then it costs|That makes it|Then it's|At that price it's> {about(lit * p2, c2)}{money(c2, sym)}.")],
            follow=[both])

    def both_ways(r2):
        return Problem(
            ask=[fu(r2, "<And for the return trip too?|How much fuel for there and back?|And if we drive back as well?"
                       "|What about the round trip?>")],
            program=f"answer 2 * {km} km / 100 km * {vnum(c)}", expect=vnum(2 * lit),
            say=[S(r2, f"<{PRE}|There and back takes|It takes|You need> {vnum(2 * lit)} litres<.| for both ways.>")])

    return Problem(
        ask=asks(rng, facts, ques, emb),
        program=prog, expect=f"(litres: {vnum(lit)}, cost: {vnum(cost)})",
        say=[S(rng, f"<You need|That's|It takes|The trip uses> {vnum(lit)} litres<, which costs|, costing|, for|, so> "
                    f"{about(lit * price, cost)}{money(cost, sym)}.")],
        follow=[price2, both_ways],
        clarify=(S(rng, f"<{cap(W.pos)} {veh} uses {vnum(c)} litres per 100 km. How much fuel do I need for {km} km, and what will it cost?"
                        f"|For {an(km)} {km} km trip at {vnum(c)} L/100 km, how much fuel and how much money?>"),
                 S(rng, "<How much does a litre of fuel cost?|What's the fuel price per litre?|What does fuel cost where you are?>"),
                 S(rng, f"<{sym}{money(price, '')}.|{sym}{money(price, '')} a litre.|It's {sym}{money(price, '')} per litre.>")),
    )


@family("travel", 1.5)
def running_pace(rng):
    d = pick(rng, [3, 4, 5, 6, 8, 10, 12, 15, 16, 20, 21])
    p = rng.randint(210, 480)
    total = p * d
    mm, ss = divmod(total, 60)
    took = (f"<{plural(mm, 'minute')} {plural(ss, 'second')}|{plural(mm, 'minute')} and {plural(ss, 'second')}|{mm} min {ss} s>"
            if ss else f"<{plural(mm, 'minute')}|{mm} min>")
    span = f"({mm} min + {ss} s)" if ss else f"{mm} min"
    W = Who(pick(rng, ["I", "I", pick(rng, NAMES)]))
    verb = pick(rng, ["walk", "run"] if p > 420 else ["run", "jog", "race"])
    pm, ps = divmod(p, 60)
    dk = f"{d} <km|kilometres>"
    ques = (f"<what was {W.pos} pace per km|what pace is that per <km|kilometre>|how long did each km take on average"
            f"|what was {W.pos} average pace per km|how many seconds per km is that>")
    emb = f"<what {W.pos} pace per km was|how long each km took on average|what pace per km that is>"
    iff = f"{W.s} {W.p(verb)} {dk} in {took}"

    def other(r2):
        d2 = pick(r2, [x for x in (3, 5, 8, 10, 15, 21, 25, 30, 42) if x != d])
        mins = F(p * d2, 60)
        r = dec(mins, 1)
        return Problem(
            ask=[fu(r2, f"<At that pace, how long would {d2} km take?|And how long for {d2} km at the same pace?"
                       f"|Keeping that pace, how long is {d2} km?|What would {d2} km take at that pace?>")],
            program=f"let pace = {span} / {d} km\nanswer round(pace * {d2} km / 1 min, 1)", expect=vnum(r),
            say=[S(r2, f"<{about(mins, r).capitalize()}{vnum(r)} minutes|It would take {about(mins, r)}{vnum(r)} minutes"
                       f"|That's {about(mins, r)}{vnum(r)} minutes>.")])

    def speed(r2):
        v = F(3600, p)
        r = dec(v, 1)
        return Problem(
            ask=[fu(r2, "<What speed is that in km/h?|And as a speed in km/h?|How fast is that in km per hour?|What's that in km/h?>")],
            program=f"answer round({d} km / {span} / 1 km/h, 1)", expect=vnum(r),
            say=[S(r2, f"<{about(v, r).capitalize()}{vnum(r)} km/h|That's {about(v, r)}{vnum(r)} km/h|It works out to {about(v, r)}{vnum(r)} km/h>.")],
            follow=[convert_follow(f"{d} km / {span}", v, "km/h", "mph")])

    return Problem(
        ask=asks(rng, [f"{W.s} {W.p(verb)} {dk} in {took}"], ques, emb, iff),
        program=(f"let pace = {span} / {d} km in s/km\nlet secs = pace / 1 s/km\n"
                 f"answer (pace: pace, minutes: secs div 60, seconds: secs mod 60)"),
        expect=f"(pace: {q(p, 's/km')}, minutes: {pm}, seconds: {ps})",
        say=[S(rng, f"<{PRE}|The pace was|It works out to|It comes to> {p} seconds per km<, which is|, or|, that is> {pm}:{ps:02d} per km.")],
        follow=[other, speed],
    )


@family("travel", 1.5)
def apart_after(rng):
    opposite = rng.random() < 0.6
    a, b = people(rng, 2)
    kinds = [("drive", "driving", 40, 110), ("cycle", "cycling", 10, 30), ("walk", "walking", 3, 6)]
    verb, how, lo, hi = pick(rng, kinds)
    v1, v2 = rng.sample(range(lo, hi + 1), 2)
    if not opposite and v1 < v2:
        v1, v2 = v2, v1
    t = pick(rng, list(range(15, 301, 15)))
    rel = v1 + v2 if opposite else v1 - v2
    x = F(rel * t, 60)
    op = "+" if opposite else "-"
    prog = pick(rng, [f"answer ({v1} km/h {op} {v2} km/h) * {hm_prog(t, True)} in km",
                      f"let gap_speed = {v1} km/h {op} {v2} km/h\nanswer gap_speed * {hm_prog(t, True)} in km"])
    dirn = "<in opposite directions|in opposite ways>" if opposite else "in the same direction"
    w1, w2 = VW(v1, "km/h"), VW(v2, "km/h")
    facts = pick(rng, [[f"{a} and {b} start from the same spot and {verb} {dirn}", f"{a} <goes|does> {w1} and {b} <goes|does> {w2}"],
                       [f"<starting together|from the same place>, {a} ({w1}) and {b} ({w2}) {verb} off {dirn}"],
                       [f"{a} {Who(a).v(verb)} at {w1}", f"{b} {Who(b).v(verb)} at {w2}", f"they set off together from the same spot, {dirn}"]])
    ques = f"<how far apart are they after {HM(t)}|what's the distance between them after {HM(t)}|after {HM(t)}, how far apart are they>"
    emb = f"<how far apart they are after {HM(t)}|the distance between them after {HM(t)}>"

    def longer(r2):
        t2 = pick(r2, [y for y in range(30, 421, 15) if y != t])
        x2 = F(rel * t2, 60)
        return Problem(
            ask=[fu(r2, f"<And after {HM(t2)}?|How far apart after {HM(t2)}?|What about after {HM(t2)}?|And {HM(t2)} in?>")],
            program=f"answer ({v1} km/h {op} {v2} km/h) * {hm_prog(t2, True)} in km", expect=q(x2, "km"),
            say=[S(r2, f"<{vnum(x2)} km apart|They're {vnum(x2)} km apart|After {hm_text(t2)} it's {vnum(x2)} km|The gap is {vnum(x2)} km>.")])

    def until(r2):
        mins = pick(r2, [y for y in range(10, 481, 5) if rel * y % 60 == 0 and y != t])
        D = rel * mins // 60
        l2, e2, w2_, ab2 = dur_of(f"{D} km / ({v1} km/h {op} {v2} km/h)", mins)
        return Problem(
            ask=[fu(r2, f"<How long until they are {D} km apart?|When are they {D} km apart?|After how long is the gap {D} km?"
                       f"|How long before they're {D} km apart?>")],
            program=f"answer {l2}", expect=e2,
            say=[S(r2, f"<After|That takes|It takes|They need> {w2_}<.| from the start.>")])

    return Problem(
        ask=asks(rng, facts, ques, emb, shuffle=False),
        program=prog, expect=q(x, "km"),
        say=[S(rng, f"<They are {vnum(x)} km apart|They're {vnum(x)} km apart|That puts them {vnum(x)} km apart|The gap is {vnum(x)} km"
                    f"|The distance between them is {vnum(x)} km>< after {hm_text(t)}|>.")],
        follow=[longer, until],
    )


@family("travel", 1.5)
def time_saved(rng):
    mi = rng.random() < 0.3
    U = MIU if mi else KMU
    veh = pick(rng, ["car", "train", "cyclist", "bus", "truck"])
    W = who(rng, veh)
    (klo, khi, ks), (mlo, mhi, ms), top = VEH[veh]
    lo, hi, step = (mlo, mhi, ms) if mi else (klo, khi, ks)
    while True:
        v1, v2 = sorted(rng.sample(range(lo, hi + 1, step), 2))
        ds = [d for d in range(5, 1000) if d * 60 % v1 == 0 and d * 60 % v2 == 0 and d * 60 // v1 <= top]
        if ds:
            break
    d = pick(rng, ds)
    saved = d * 60 // v1 - d * 60 // v2
    expr = f"{d} {U['d']} / {v1} {U['v']} - {d} {U['d']} / {v2} {U['v']}"
    l, e, w, ab = dur_of(expr, saved)
    vu = U["v"]
    prog = pick(rng, [f"answer {l}", f"let distance = {d} {U['d']}\nanswer {dur_of(f'distance / {v1} {vu} - distance / {v2} {vu}', saved)[0]}"])
    dw, w1, w2 = DW(d, U["d"]), VW(v1, U["v"]), VW(v2, U["v"])
    facts = pick(rng, [[f"the <trip|route> is {dw}", f"{W.s} usually {W.go} at {w1}"],
                       [f"{W.s} {W.go} {dw} at {w1}"]])
    ques = (f"<how much time {W.do} {W.s} save at {w2}|how much quicker is it at {w2}|how much time does {w2} save"
            f"|what's the time saved by going {w2}>")
    emb = f"<how much time {W.s} {W.v('save')} at {w2}|how much quicker it is at {w2}>"
    iff = f"{W.s} {W.go} {dw} at {w2} instead of {w1}"

    def at_fast(r2):
        l2, e2, w2_, ab2 = dur_of(f"{d} {U['d']} / {v2} {U['v']}", d * 60 // v2)
        return Problem(
            ask=[fu(r2, f"<And how long does it take at {w2}?|So what's the travel time at {w2}?|How long is the trip at {w2}, then?"
                       f"|What's the trip time at the faster speed?>")],
            program=f"answer {l2}", expect=e2,
            say=[S(r2, f"<At {v2} {U['vw']} it takes|It takes|That's|The trip takes> {w2_}.")])

    def other(r2):
        v3 = pick(r2, [v for v in range(v1 + step, hi + 1, step) if v != v2] or [v2 + step])
        mins = F(d * 60, v1) - F(d * 60, v3)
        l3, e3, w3, ab3 = dur_of(expr.replace(f"/ {v2} {U['v']}", f"/ {v3} {U['v']}"), mins)
        return Problem(
            ask=[fu(r2, f"<And going {VW(v3, U['v'])} instead of {VW(v1, U['v'])}?|How much would {VW(v3, U['v'])} save over {VW(v1, U['v'])}?"
                       f"|What about {VW(v3, U['v'])} rather than {VW(v1, U['v'])}?>")],
            program=f"answer {l3}", expect=e3,
            say=[S(r2, f"<Then you'd save|That saves|It's|That's> {ab3}{w3}<.| quicker.>")])

    return Problem(
        ask=asks(rng, facts, ques, emb, iff),
        program=prog, expect=e,
        say=[S(rng, f"<It saves|That saves|You save|It's|That's> {ab}{w}<.| over the trip.| of travel time.>")],
        follow=[at_fast, other],
    )


@family("travel", 1.5)
def current_or_wind(rng):
    if rng.random() < 0.5:  # a boat up and down a river
        boat = pick(rng, ["boat", "kayak", "canoe", "barge", "rowing boat"])
        lo, hi = (6, 14) if boat in ("kayak", "canoe", "rowing boat") else (12, 30)
        while True:
            b, c = rng.randint(lo, hi), rng.randint(1, 5)
            ds = [d for d in range(2, 80) if d * 60 % (b + c) == 0 and d * 60 % (b - c) == 0 and d * 60 // (b - c) <= 600]
            if b > c + 1 and ds:
                break
        d = pick(rng, ds)
        down, up = d * 60 // (b + c), d * 60 // (b - c)
        l, e, w, _ = dur_of("downstream + upstream", down + up)
        prog = f"let downstream = {d} km / ({b} km/h + {c} km/h)\nlet upstream = {d} km / ({b} km/h - {c} km/h)\nanswer {l}"
        bw, cw, dw = VW(b, "km/h"), VW(c, "km/h"), DW(d, "km")
        W = Who(pick(rng, [f"my {boat}", f"the {boat}", f"our {boat}"]))
        facts = [f"{W.s} <goes|does|makes> {bw} in still water", f"the <river|current> flows at {cw}"]
        ques = (f"<how long does it take to go {dw} downstream and back up again|how long is a trip {dw} downstream and back"
                f"|how long does {an(d)} {d} km run downstream and back take>")
        emb = f"<how long it takes to go {dw} downstream and back|how long a round trip of {dw} each way takes>"

        def one_way(r2):
            l2, e2, w2, _ = dur_of(f"{d} km / ({b} km/h - {c} km/h)", up)
            return Problem(
                ask=[fu(r2, "<How long is the upstream part alone?|And just the trip upstream?|How long does the way back up take?"
                           "|What about only the upstream leg?>")],
                program=f"answer {l2}", expect=e2, say=[S(r2, f"<Upstream takes|That's|It takes|The upstream leg is> {w2}.")])

        def still(r2):
            l2, e2, w2, _ = dur_of(f"2 * {d} km / {b} km/h", F(2 * d * 60, b))
            return Problem(
                ask=[fu(r2, "<And how long would the round trip take with no current at all?|What if there were no current?"
                           "|And on still water, how long?|How long with no current?>")],
                program=f"answer {l2}", expect=e2, say=[S(r2, f"<With no current,|It would take|That's|Then it's> {w2}.")])

        return Problem(
            ask=asks(rng, facts, ques, emb),
            program=prog, expect=e,
            say=[S(rng, f"<The round trip takes|It takes|That's|Altogether it's> {w}<.| there and back.| in all.>")],
            follow=[one_way, still],
        )
    plane = rng.random() < 0.5
    if plane:
        lo, hi, wl, wh, whom = 600, 900, 20, 120, pick(rng, ["plane", "jet"])
    else:
        lo, hi, wl, wh, whom = 15, 30, 3, 12, "cyclist"
    head = rng.random() < 0.6
    while True:
        v, w_ = rng.randrange(lo, hi + 1, 10 if plane else 1), rng.randrange(wl, wh + 1, 5 if plane else 1)
        g = v - w_ if head else v + w_
        ds = [d for d in range(1, 5000 if plane else 120) if d * 60 % g == 0 and 30 <= d * 60 // g <= (720 if plane else 300)]
        if ds:
            break
    d = pick(rng, ds)
    wind = "headwind" if head else "tailwind"
    op = "-" if head else "+"
    l, e, words, _ = dur_of(f"{d} km / ({v} km/h {op} {w_} km/h)", d * 60 // g)
    still = F(d * 60, v)
    l2, e2, w2, ab2 = dur_of(f"{d} km / {v} km/h", still)
    vw, ww, dw = VW(v, "km/h"), VW(w_, "km/h"), DW(d, "km")
    W = Who("the plane" if whom in ("plane", "jet") and rng.random() < 0.5 else f"{an(whom)} {whom}" if whom != "cyclist" else pick(rng, ["I", "a cyclist"]))
    air = "still air" if plane else "<still air|no wind>"
    facts = [f"{W.s} <{W.v('go')}|{W.v('do')}> {vw} in {air}", f"there's {an(w_)} {ww} {wind}"]
    ques = (f"<how long does it take to cover {dw}|how long {W.do} {W.s} take for {dw}|how long is {an(d)} {d} km trip with that {wind}"
            f"|how long does {dw} take>")
    emb = f"<how long it takes to cover {dw}|how long {dw} takes with the {wind}>"
    return Problem(
        ask=asks(rng, facts, ques, emb),
        program=f"answer {l}", expect=e,
        say=[S(rng, f"<<It takes|{PRE}|The trip takes> {words}<.| with the {wind}.>|With the {wind} it takes {words}.>")],
        follow=[lambda r2: Problem(
            ask=[fu(r2, "<And with no wind?|How long would it take with no wind at all?|What about in still air?|And if the wind dropped?>")],
            program=f"answer {l2}", expect=e2,
            say=[S(r2, f"<With no wind,|In still air it's|Then it's|It would take> {ab2}{w2}.")])],
        keep=[wind],
    )


@family("travel", 1.5)
def steps_and_stride(rng):
    a = pick(rng, NAMES)
    W = Who(pick(rng, ["I", a]))
    stride = rng.randint(55, 90)
    if rng.random() < 0.5:
        n = rng.randint(20, 250) * 100
        km = F(n * stride, 100000)
        prog = pick(rng, [f"answer {n} * {stride} cm in km", f"let stride = {stride} cm\nanswer {n} * stride in km"])
        facts = pick(rng, [[f"{W.s} <walked|took> {n} steps today", f"{W.pos} stride is {stride} <cm|centimetres>"],
                           [f"{W.s} walked {n} steps with a stride of {stride} <cm|centimetres>"]])
        ques = f"<how many kilometres is that|how far did {W.s} walk in km|how far is that in km|what distance is that in km>"
        emb = f"<how many kilometres that is|how far {W.s} walked in km>"

        def walk_time(r2):
            v = pick(r2, [4, 4.5, 5, 5.5, 6])
            mins = km * 60 / F(str(v))
            l2, e2, w2, ab2 = dur_of(f"{n} * {stride} cm / {v} km/h", mins)
            return Problem(
                ask=[fu(r2, f"<How long does that take walking at {v} km/h?|At {v} km/h, how long is that walk?"
                           f"|Walking at {v} km/h, how long did that take?|How much time is that at {v} km/h?>")],
                program=f"answer {l2}", expect=e2,
                say=[S(r2, f"<{ab2.capitalize()}{w2}|It takes {ab2}{w2}|That's {ab2}{w2} of walking>.")])

        def more(r2):
            n2 = r2.randint(20, 300) * 100
            return Problem(
                ask=[fu(r2, f"<And {n2} steps?|What about {n2} steps?|How far is {n2} steps, then?|And for {n2} steps?>")],
                program=f"answer {n2} * {stride} cm in km", expect=q(F(n2 * stride, 100000), "km"),
                say=[S(r2, f"<{PRE}|It's|{n2} steps is> {vnum(F(n2 * stride, 100000))} km.")])

        return Problem(
            ask=asks(rng, facts, ques, emb),
            program=prog, expect=q(km, "km"),
            say=[S(rng, f"<{PRE}|It comes to|That makes|It's> {vnum(km)} km<.| of walking.>")],
            follow=[walk_time, more],
            clarify=(S(rng, f"<{W.S} walked {n} steps. How many kilometres is that?|How far is {n} steps in km?>"),
                     S(rng, "<How long is a step?|What's the stride length?|How long is each step?>"),
                     S(rng, f"<{stride} cm.|It's {stride} cm.|{stride} centimetres.>")),
        )
    D = pick(rng, [1, 2, 3, 5, 8, 10, 2.5, 1.5, 4, 6, 7, 12])
    steps = -(-(F(str(D)) * 100000) // stride)
    facts = [f"{W.pos} stride is {stride} <cm|centimetres>", f"the walk is {D} <km|kilometres>"]
    ques = f"<how many steps does it take|how many steps is that|how many steps {W.do} {W.s} need>"
    emb = f"<how many steps it takes|how many steps {W.s} {W.v('need')}>"

    def stride2(r2):
        s2 = pick(r2, [x for x in range(55, 91) if x != stride])
        n2 = -(-(F(str(D)) * 100000) // s2)
        return Problem(
            ask=[fu(r2, f"<And with {an(s2)} {s2} cm stride?|What if the stride is {s2} cm?|With {s2} cm steps instead?>")],
            program=f"answer ceiling({D} km / {s2} cm)", expect=str(n2),
            say=[S(r2, f"<Then|Then it's|That makes> {n2} steps.")])

    return Problem(
        ask=asks(rng, facts, ques, emb),
        program=f"answer ceiling({D} km / {stride} cm)", expect=str(steps),
        say=[S(rng, f"<It takes|{PRE}|It comes to> {steps} steps<.|, counting the last part step.| at that stride.>")],
        follow=[stride2],
    )


@family("travel", 1.5)
def speed_needed(rng):
    mi = rng.random() < 0.25
    U = MIU if mi else KMU
    veh, v, d, t = trip(rng, mi, veh=pick(rng, ["car", "car", "bus", "cyclist", "truck", "hiker", "train"]), lo_min=30)
    W = who(rng, veh)
    R = W.reply()
    h, m = clock(rng, 5, 23 - (t + 59) // 60 - 1)
    ah, am = later(h, m, t)
    dw = DW(d, U["d"])
    du, vu = U["d"], U["v"]
    prog = pick(rng, [f"answer {d} {du} / ({tval(ah, am)} - {tval(h, m)}) in {vu}",
                      f"let distance = {d} {du}\nlet available = {tval(ah, am)} - {tval(h, m)}\nanswer distance / available in {vu}"])
    must = f"<{W.v('need')} to|{W.v('have')} to|must>"
    facts = [f"{W.s} {W.v('leave', 'set off')} at {say_time(h, m)}", f"<the trip|the journey|the route> is {dw}",
             f"{W.s} {must} <arrive|be there> by {say_time(ah, am)}"]
    ques = (f"<what average speed {W.do} {W.s} need|how fast must {W.s} go on average|what speed {W.do} {W.s} have to average"
            f"|what's the lowest average speed that gets {W.obj} there on time>")
    emb = f"<what average speed {W.s} {W.v('need')}|how fast {W.s} {W.v('need')} to go on average|what speed {W.s} {W.v('have')} to average>"
    iff = f"{W.s} {W.v('leave')} at {say_time(h, m)} and {must} cover {dw} by {say_time(ah, am)}"
    other = "km/h" if mi else "mph"

    def late(r2):
        k = pick(r2, [x for x in (5, 10, 15, 20, 30, 45) if x <= t - 15])
        nh, nm = later(h, m, k)
        exact = F(d * 60, t - k)
        if ends(exact, 1):
            pr, ex, said = f"answer {d} {du} / ({tval(ah, am)} - {tval(nh, nm)}) in {vu}", q(exact, vu), f"{vnum(exact)} {U['vw']}"
        else:
            pr, ex = f"answer round({d} {du} / ({tval(ah, am)} - {tval(nh, nm)}) / 1 {vu}, 1)", vnum(dec(exact, 1))
            said = f"about {vnum(dec(exact, 1))} {U['vw']}"
        return Problem(
            ask=[fu(r2, f"<And if {W.s} {W.v('leave')} at {say_time(nh, nm)} instead?|What if the start slips to {say_time(nh, nm)}?"
                       f"|And setting off at {say_time(nh, nm)}?|Leaving at {say_time(nh, nm)}, what speed then?>")],
            program=pr, expect=ex,
            say=[S(r2, f"<Then {R.s} {R.v('need')}|That needs|Then it's|It goes up to> {said}<.| on average.>")],
            follow=[convert_follow(f"{d} {du} / ({tval(ah, am)} - {tval(nh, nm)})", exact, vu, other)])

    def stop(r2):
        b = pick(r2, [x for x in (10, 15, 20, 30) if x <= t - 15])
        exact = F(d * 60, t - b)
        if ends(exact, 1):
            pr, ex, said = (f"answer {d} {du} / ({tval(ah, am)} - {tval(h, m)} - {b} min) in {vu}", q(exact, vu),
                            f"{vnum(exact)} {U['vw']}")
        else:
            pr, ex = f"answer round({d} {du} / ({tval(ah, am)} - {tval(h, m)} - {b} min) / 1 {vu}, 1)", vnum(dec(exact, 1))
            said = f"about {vnum(dec(exact, 1))} {U['vw']}"
        return Problem(
            ask=[fu(r2, f"<And with {an(b)} {b}-minute stop on the way?|What if {W.s} {W.v('stop')} for {b} minutes?"
                       f"|Counting a break of {b} minutes, what speed then?|And if {b} minutes go on a break?>")],
            program=pr, expect=ex,
            say=[S(r2, f"<Then the moving average has to be|Then it's|That needs|Then {R.s} {R.v('need')}> {said}<.| while moving.>")])

    return Problem(
        ask=asks(rng, facts, ques, emb, iff),
        program=prog, expect=q(v, vu),
        say=[S(rng, f"<An average of|That needs an average of|{R.S} {R.v('need')} to average|The average has to be|That's> "
                    f"{v} {U['vw']}<.| or more.| to make it.>")],
        follow=[late, stop],
        clarify=(S(rng, f"<{W.S} {W.v('leave')} at {say_time(h, m)} and the trip is {dw}. What average speed {W.do} {W.s} need?"
                        f"|The trip is {dw} and {W.s} {W.v('leave')} at {say_time(h, m)}. How fast must {W.s} go on average?>"),
                 S(rng, "<By when do you need to arrive?|What time do you have to be there?|When is the arrival deadline?>"),
                 S(rng, f"<By {say_time(ah, am)}.|{say_time(ah, am)}.|It has to be by {say_time(ah, am)}.>")),
    )


@family("travel", 1)
def laps(rng):
    kind = pick(rng, ["run", "run", "cycle", "swim", "walk"])
    L, place, lap = {"run": pick(rng, [(400, "track", "lap"), (200, "indoor track", "lap"), (800, "park loop", "lap"),
                                       (1200, "lake loop", "lap"), (500, "loop around the field", "lap")]),
                     "cycle": pick(rng, [(250, "velodrome", "lap"), (1500, "circuit", "lap"), (2500, "loop", "lap")]),
                     "swim": pick(rng, [(25, "pool", "length"), (50, "pool", "length")]),
                     "walk": pick(rng, [(600, "park path", "lap"), (1500, "lake path", "lap"), (750, "loop", "lap")])}[kind]
    ger = {"run": "running", "cycle": "cycling", "swim": "swimming", "walk": "walking"}[kind]
    W = Who(pick(rng, ["I", "I", "we", pick(rng, NAMES)]))
    R = W.reply()
    where = f"{an(L)} {L} <m|metre> {place}"
    if rng.random() < 0.55:  # a distance in laps
        while True:
            D = F(rng.randint(4, 120), 10) if kind != "swim" else F(rng.randint(2, 16), 4)
            n = D * 1000 / L
            if ends(n, 2) and n >= 2:
                break
        Dw = QW(D, "km")
        facts = pick(rng, [[f"{W.s} {W.v(kind)} on {where}", f"{W.s} <{W.v('want')} to|{W.v('plan')} to> {kind} {Dw}"],
                           [f"{W.s} <{W.v('want')} to|{W.v('plan')} to> {kind} {Dw} on {where}"]])
        ques = f"<how many {lap}s is that|how many {lap}s {W.do} {W.s} need|how many {lap}s does that take>"
        emb = f"<how many {lap}s that is|how many {lap}s {W.s} {W.v('need')}>"
        prog = pick(rng, [f"answer {vnum(D)} km / {L} m", f"let distance = {vnum(D)} km\nlet lap = {L} m\nanswer distance / lap"])

        def timed(r2):
            per_km = {"run": (240, 420), "cycle": (90, 180), "swim": (1200, 2400), "walk": (540, 780)}[kind]
            ls = max(15, r2.randint(*per_km) * L // 1000)
            mm_, ss_ = divmod(ls, 60)
            lw = (f"<{plural(mm_, 'minute')} {plural(ss_, 'second')}|{mm_} min {ss_} s>" if mm_ and ss_ else
                  f"<{plural(mm_, 'minute')}|{mm_} min>" if mm_ else f"<{plural(ss_, 'second')}|{ss_} s>")
            lp = f"({mm_} min + {ss_} s)" if mm_ and ss_ else f"{mm_} min" if mm_ else f"{ss_} s"
            mins = n * ls / 60
            l2, e2, w2, ab2 = dur_of(f"{vnum(D)} km / {L} m * {lp}", mins)
            return Problem(
                ask=[fu(r2, f"<Each {lap} takes {W.obj} {lw}. How long is that in all?|If {an(lap)} {lap} takes {lw}, how long altogether?"
                           f"|At {lw} per {lap}, how long will it take?|How long, at {lw} {an(lap)} {lap}?>")],
                program=f"answer {l2}", expect=e2,
                say=[S(r2, f"<{PRE}|It takes|Altogether it's|In all that's> {ab2}{w2}<.| of {ger}.>")])

        return Problem(
            ask=asks(rng, facts, ques, emb),
            program=prog, expect=vnum(n),
            say=[S(rng, f"<{PRE}|It takes|{R.S} {R.v('need')}|It comes to> {vnum(n)} {lap}s<.| of the {place}.>")],
            follow=[timed],
        )
    n = rng.randint(3, 60 if kind != "swim" else 80)
    dist = F(n * L, 1000)
    facts = pick(rng, [[f"{W.s} {W.p(kind)} {n} {lap}s of {where}"], [f"the {place} is {L} <m|metres>", f"{W.s} {W.p(kind)} {n} {lap}s"]])
    ques = f"<how far did {W.s} go in km|how many kilometres is that|what distance is that in km|how far is that in km>"
    emb = f"<how far {W.s} went in km|how many kilometres that is>"
    prog = pick(rng, [f"answer {n} * {L} m in km", f"let lap = {L} m\nanswer {n} * lap in km"])

    def more(r2):
        n2 = pick(r2, [x for x in range(3, 81) if x != n])
        return Problem(
            ask=[fu(r2, f"<And {n2} {lap}s?|What about {n2} {lap}s?|How far would {n2} {lap}s be?|And for {n2} {lap}s?>")],
            program=f"answer {n2} * {L} m in km", expect=q(F(n2 * L, 1000), "km"),
            say=[S(r2, f"<{PRE}|{n2} {lap}s is|It's> {vnum(F(n2 * L, 1000))} km.")],
            follow=[convert_follow(f"{n2} * {L} m", F(n2 * L, 1000), "km", "mi", 2)])

    return Problem(
        ask=asks(rng, facts, ques, emb),
        program=prog, expect=q(dist, "km"),
        say=[S(rng, f"<{PRE}|It comes to|{R.S} covered|In all that's> {vnum(dist)} km<.| in total.>")],
        follow=[more, convert_follow(f"{n} * {L} m", dist, "km", "mi", 2)],
    )


@family("travel", 1.5)
def tank_range(rng):
    W = Who(pick(rng, ["I", "we", pick(rng, NAMES)]))
    R = W.reply()
    r = rng.random()
    if r < 0.45:
        T = rng.randint(30, 80)
        c = F(rng.randint(40, 110), 10)
        rng_ = T * 100 / c
        veh = pick(rng, ["car", "van", "camper", "hatchback"])
        if ends(rng_, 0):
            prog, exp, said = f"answer {T} L / ({vnum(c)} L / 100 km) in km", q(rng_, "km"), f"{vnum(rng_)} km"
        else:
            prog, exp, said = f"answer round({T} L / ({vnum(c)} L / 100 km) / 1 km)", vnum(dec(rng_, 0)), f"about {vnum(dec(rng_, 0))} km"
        facts = [f"{W.pos} {veh} <has|comes with> {an(T)} {T} <litre|L> tank", f"it <uses|burns> {vnum(c)} <litres|L> per 100 km"]
        ques = (f"<how far can {W.s} go on a full tank|how many km does a full tank last|what's the range on a full tank"
                f"|how far does a full tank get {W.obj}>")
        emb = f"<how far {W.s} can go on a full tank|how many km a full tank lasts|what the range on a full tank is>"

        def left(r2):
            k = r2.randint(3, T - 5)
            ex2 = k * 100 / c
            if ends(ex2, 0):
                pr, e2, s2 = f"answer {k} L / ({vnum(c)} L / 100 km) in km", q(ex2, "km"), f"{vnum(ex2)} km"
            else:
                pr, e2, s2 = f"answer round({k} L / ({vnum(c)} L / 100 km) / 1 km)", vnum(dec(ex2, 0)), f"about {vnum(dec(ex2, 0))} km"
            return Problem(
                ask=[fu(r2, f"<And with only {k} litres left?|What if there are {k} litres in the tank?|How far on {k} L?"
                           f"|And with {k} litres to go?>")],
                program=pr, expect=e2,
                say=[S(r2, f"<That gets {R.obj}|That's|Then it's|{k} litres is good for> {s2}<.| before it's empty.>")])

        def trip_fuel(r2):
            D = r2.randint(5, 120) * 10
            lit = F(D) * c / 100
            return Problem(
                ask=[fu(r2, f"<How much fuel does {an(D)} {D} km trip use?|And how many litres for {D} km?|What would {D} km take in fuel?"
                           f"|For {an(D)} {D} km drive, how many litres?>")],
                program=f"answer {D} km / 100 km * {vnum(c)}", expect=vnum(lit),
                say=[S(r2, f"<{PRE}|It uses|It takes|You need> {vnum(lit)} litres<.| of fuel.>")])

        return Problem(ask=asks(rng, facts, ques, emb), program=prog, expect=exp,
                       say=[S(rng, f"<A full tank gets {R.obj}|That's|The range is|It's good for|{R.S} can go> {said}<.| on a full tank.>")],
                       follow=[left, trip_fuel])
    if r < 0.7:
        g = rng.randint(10, 26)
        mpg = rng.randint(18, 48)
        facts = [f"{W.pos} <car|truck|pickup> <has|comes with> {an(g)} {g} gallon tank", f"it <gets|does> {mpg} <miles per gallon|mpg>"]
        ques = f"<how far can {W.s} go on a full tank|how many miles does a full tank last|what's the range in miles>"
        emb = f"<how far {W.s} can go on a full tank|how many miles a full tank lasts>"

        def in_km(r2):
            ex = F(g * mpg) * LEN["mi"] / 1000
            sh = dec(ex, 0)
            return Problem(
                ask=[fu(r2, "<And in kilometres?|What is that in km?|How many km is that?|And as kilometres?>")],
                program=f"answer round({g} us_gallon * {mpg} mi/us_gallon / 1 km)", expect=vnum(sh),
                say=[S(r2, f"<{PRE_ABOUT}|It's about> {vnum(sh)} km.")])

        return Problem(ask=asks(rng, facts, ques, emb),
                       program=pick(rng, [f"answer {g} us_gallon * {mpg} mi/us_gallon", f"answer {g} * {mpg} mi"]),
                       expect=q(g * mpg, "mi"),
                       say=[S(rng, f"<A full tank gets {R.obj}|That's|The range is|It's good for> {g * mpg} miles<.| on a full tank.>")],
                       follow=[in_km])
    B = rng.randint(40, 100)
    e = F(rng.randint(130, 250), 10)
    ex = B * 100 / e
    if ends(ex, 0):
        prog, exp, said = f"answer {B} kWh / ({vnum(e)} kWh / 100 km) in km", q(ex, "km"), f"{vnum(ex)} km"
    else:
        prog, exp, said = f"answer round({B} kWh / ({vnum(e)} kWh / 100 km) / 1 km)", vnum(dec(ex, 0)), f"about {vnum(dec(ex, 0))} km"
    facts = [f"{W.pos} electric car has {an(B)} {B} kWh battery", f"it uses {vnum(e)} kWh per 100 km"]
    ques = "<how far can it go on a full charge|what's its range on a full battery|how many km does a full charge last>"
    emb = "<how far it can go on a full charge|what its range is on a full battery>"

    def part(r2):
        pc = pick(r2, [10, 20, 25, 30, 40, 50, 60, 75, 80])
        ex2 = B * F(pc, 100) * 100 / e
        sh = dec(ex2, 0)
        return Problem(
            ask=[fu(r2, f"<And from {pc}% charge?|What if the battery is at {pc}%?|How far on {pc}% of the battery?>")],
            program=f"answer round({pc}% * {B} kWh / ({vnum(e)} kWh / 100 km) / 1 km)", expect=vnum(sh),
            say=[S(r2, f"<{about(ex2, sh).capitalize()}{vnum(sh)} km|That's {about(ex2, sh)}{vnum(sh)} km|It gets {R.obj} {about(ex2, sh)}{vnum(sh)} km>.")])

    return Problem(ask=asks(rng, facts, ques, emb), program=prog, expect=exp,
                   say=[S(rng, f"<A full charge gets {R.obj}|That's|The range is|It's good for> {said}<.| on a full battery.>")],
                   follow=[part])


@family("travel", 1)
def trains_passing(rng):
    r = rng.random()
    L1 = rng.randrange(80, 401, 10)
    v1 = rng.randrange(40, 161, 5)
    if r < 0.4:  # two trains towards each other
        L2, v2 = rng.randrange(80, 401, 10), rng.randrange(40, 161, 5)
        tot, rel = L1 + L2, v1 + v2
        facts = pick(rng, [[f"{an(L1)} {L1} m train <goes|runs> at {VW(v1, 'km/h')}", f"{an(L2)} {L2} m train comes the other way at {VW(v2, 'km/h')}"],
                           ["two trains pass on parallel tracks, going opposite ways",
                            f"one is {L1} <m|metres> long and <does|goes> {VW(v1, 'km/h')}",
                            f"the other is {L2} <m|metres> long and <does|goes> {VW(v2, 'km/h')}"]])
        ques = ("<how long do they take to pass each other|how many seconds does the passing take"
                "|how long from the moment the fronts meet until the backs part>")
        emb = "<how long they take to pass each other|how many seconds the passing takes>"
        exprs = f"({L1} m + {L2} m) / ({v1} km/h + {v2} km/h)"
    elif r < 0.6:  # overtaking
        v2 = rng.randrange(40, 101, 5)
        v1 = rng.randrange(v2 + 10, v2 + 61, 5)
        L2 = rng.randrange(80, 401, 10)
        tot, rel = L1 + L2, v1 - v2
        facts = [f"{an(L1)} {L1} m train at {VW(v1, 'km/h')} overtakes {an(L2)} {L2} m train going the same way at {VW(v2, 'km/h')}"]
        ques = ("<how long does the overtaking take|how many seconds are the two trains side by side"
                "|how long from front meeting back until it's fully past>")
        emb = "<how long the overtaking takes|how many seconds it takes to get fully past>"
        exprs = f"({L1} m + {L2} m) / ({v1} km/h - {v2} km/h)"
    else:  # a bridge, tunnel or platform
        P = rng.randrange(100, 2001, 50)
        thing = pick(rng, ["bridge", "tunnel", "platform", "viaduct"])
        tot, rel = L1 + P, v1
        facts = pick(rng, [[f"{an(L1)} {L1} m train <goes|runs> at {VW(v1, 'km/h')}", f"the {thing} is {P} <m|metres> long"],
                           [f"a train {L1} <m|metres> long crosses {an(P)} {P} m {thing} at {VW(v1, 'km/h')}"]])
        ques = (f"<how long does it take to clear the {thing} completely|how many seconds from the front entering to the back leaving"
                f"|how long is some part of the train on the {thing}>")
        emb = f"<how long it takes to clear the {thing}|how many seconds the whole train needs to get past the {thing}>"
        exprs = f"({L1} m + {P} m) / {v1} km/h"
    secs = F(tot * 36, rel * 10)
    if ends(secs, 1):
        prog, exp, said = f"answer {exprs} in s", q(secs, "s"), f"{vnum(secs)} seconds"
    else:
        prog, exp, said = f"answer round({exprs} / 1 s, 1)", vnum(dec(secs, 1)), f"about {vnum(dec(secs, 1))} seconds"

    def how_far(r2):
        x = secs * v1 / F(36, 10)
        sh = dec(x, 0)
        return Problem(
            ask=[fu(r2, f"<How far does the {L1} m train go in that time?|And how many metres does the {L1} m train cover meanwhile?"
                       f"|In that time, how far does the {L1} m train travel?>")],
            program=f"answer round({exprs} * {v1} km/h / 1 m)", expect=vnum(sh),
            say=[S(r2, f"<{about(x, sh).capitalize()}{vnum(sh)} metres|It goes {about(x, sh)}{vnum(sh)} m|That's {about(x, sh)}{vnum(sh)} metres>.")])

    return Problem(ask=asks(rng, facts, ques, emb, shuffle=False), program=prog, expect=exp,
                   say=[S(rng, f"<It takes|{PRE}|It lasts|The passing takes> {said}<.| in all.| from start to finish.| for the whole thing.>")],
                   follow=[how_far, lambda r2: _train_faster(r2, exprs, v1, tot, rel)])


def _train_faster(r2, exprs: str, v1: int, tot: int, rel: int):
    k = pick(r2, [10, 15, 20, 25, 30])
    rel2 = rel + k
    ex = F(tot * 36, rel2 * 10)
    e2 = exprs.replace(f"({v1} km/h", f"({v1 + k} km/h").replace(f"/ {v1} km/h", f"/ {v1 + k} km/h")
    if ends(ex, 1):
        pr, exp, said = f"answer {e2} in s", q(ex, "s"), f"{vnum(ex)} seconds"
    else:
        pr, exp, said = f"answer round({e2} / 1 s, 1)", vnum(dec(ex, 1)), f"about {vnum(dec(ex, 1))} seconds"
    return Problem(
        ask=[fu(r2, f"<And if the {v1} km/h train went {v1 + k} km/h instead?|What if it were going {v1 + k} km/h?"
                    f"|How long at {v1 + k} km/h instead of {v1}?>")],
        program=pr, expect=exp, say=[S(r2, f"<Then it takes|{PRE}|It drops to> {said}.")])


@family("travel", 1)
def river_solve(rng):
    plane = rng.random() < 0.4
    while True:
        if plane:
            b, c = rng.randrange(400, 901, 10), rng.randrange(20, 121, 10)
            d = rng.randrange(600, 4001, 50)
        else:
            b, c = rng.randint(6, 30), rng.randint(1, 6)
            d = rng.randint(4, 90)
        if b <= 2 * c:
            continue
        t1, t2 = F(d, b + c), F(d, b - c)
        if (t1 * 2).denominator == 1 and (t2 * 2).denominator == 1 and t2 <= 10:
            break
    u, v = ("plane", "wind") if plane else ("boat", "current")
    craft = pick(rng, ["plane", "jet"]) if plane else pick(rng, ["boat", "kayak", "launch", "motorboat"])

    def hw(x):
        return "1 hour" if x == 1 else f"{vnum(x)} <hours|h>"

    dw = DW(d, "km")
    if plane:
        facts = [f"with the wind behind it, {an(craft)} {craft} flies {dw} in {hw(t1)}", f"against the same wind, the same {dw} takes {hw(t2)}"]
        ques = f"<what is the {craft}'s speed in still air, and the wind's speed|how fast is the {craft} without wind, and how strong is the wind>"
        emb = f"<the {craft}'s own speed and the wind speed|how fast the {craft} is in still air and how fast the wind blows>"
    else:
        facts = [f"{an(craft)} {craft} goes {dw} downstream in {hw(t1)}", f"the trip back upstream takes {hw(t2)}"]
        ques = f"<what is the {craft}'s speed in still water, and the current's|how fast is the {craft} in still water, and how fast is the current>"
        emb = f"<the {craft}'s speed in still water and the speed of the current|how fast the {craft} is in still water and how fast the current flows>"
    prog = pick(rng, [f"symbol {u}, {v}\nanswer solve [({u} + {v}) * {vnum(t1)} = {d}, ({u} - {v}) * {vnum(t2)} = {d}] for [{u}, {v}]",
                      f"symbol {u}, {v}\nlet with_it = {d} / {vnum(t1)}\nlet against = {d} / {vnum(t2)}\n"
                      f"answer solve [{u} + {v} = with_it, {u} - {v} = against] for [{u}, {v}]"])

    def still(r2):
        d2 = r2.randrange(100, 3001, 50) if plane else r2.randint(5, 60)
        l2, e2, w2, ab2 = dur_of(f"{d2} km / {b} km/h", F(d2 * 60, b))
        return Problem(
            ask=[fu(r2, f"<With no {v}, how long would {d2} km take?|How long for {d2} km in still {'air' if plane else 'water'}?"
                       f"|And {d2} km with no {v} at all?>")],
            program=f"answer {l2}", expect=e2,
            say=[S(r2, f"<That would take|It takes|That's> {ab2}{w2}.")])

    return Problem(ask=asks(rng, facts, ques, emb, shuffle=False), program=prog, expect=f"{u} = {b}, {v} = {c}",
                   say=[S(rng, f"<The {craft} does {b} km/h on its own and the {v} is {c} km/h|{cap(craft)}: {b} km/h, {v}: {c} km/h"
                               f"|Its own speed is {b} km/h, and the {v} adds or takes away {c} km/h"
                               f"|In still {'air' if plane else 'water'} it does {b} km/h, and the {v} is {c} km/h"
                               f"|The {v} is {c} km/h and the {craft} makes {b} km/h without it"
                               f"|So the {craft} is {b} km/h and the {v} {c} km/h|That gives {b} km/h for the {craft} and {c} km/h for the {v}"
                               f"|It is {b} km/h for the {craft}, with {c} km/h of {v}>.")],
                   follow=[still, lambda r2: _upstream(r2, b, c, plane)])


def _upstream(r2, b: int, c: int, plane: bool):
    hrs = pick(r2, [1, 2, 3, 1.5, 2.5])
    x = (b - c) * fx(hrs)
    word = "against the wind" if plane else "upstream"
    return Problem(
        ask=[fu(r2, f"<How far does it get {word} in {plural(hrs, 'hour')}?|And going {word}, how far in {hrs} h?"
                    f"|In {plural(hrs, 'hour')} {word}, what distance is that?>")],
        program=f"answer ({b} km/h - {c} km/h) * {hrs} h in km", expect=q(x, "km"),
        say=[S(r2, f"<{PRE}|It gets|It covers> {vnum(x)} km.")])


@family("travel", 1.5)
def pace_from_speed(rng):
    mi = rng.random() < 0.25
    du, vu, dname, dw1 = ("mi", "mph", "mile", "mile") if mi else ("km", "km/h", "<km|kilometre>", "km")
    W = Who(pick(rng, ["I", pick(rng, NAMES), "we"]))
    R = W.reply()
    if rng.random() < 0.5:  # speed to pace
        v = pick(rng, [5, 6, 7.5, 8, 9, 10, 12, 12.5, 15, 16, 7.2, 9.6] if not mi else [4, 5, 6, 7.5, 8, 9, 10])
        secs = int(F(3600) / F(str(v)))
        vw = VW(v, vu)
        prog = f"let secs = 1 {du} / {v} {vu} / 1 s\nanswer (minutes: floor(secs / 60), seconds: secs mod 60)"
        facts = [f"{W.s} <{W.v('run')}|{W.v('jog')}|{W.v('go')}> at {vw}"]
        ques = f"<what pace is that per {dname}|how long does each {dname} take|how many minutes per {dname} is that|what's that as a pace per {dname}>"
        emb = f"<what pace that is per {dname}|how long each {dname} takes>"
        mm_, ss_ = divmod(secs, 60)

        def race(r2):
            D = pick(r2, [3, 5, 10, 15, 21, 42] if not mi else [3, 5, 10, 13, 26])
            l2, e2, w2, ab2 = dur_of(f"{D} {du} / {v} {vu}", F(D * 60) / F(str(v)))
            return Problem(
                ask=[fu(r2, f"<At that speed, how long is {D} {'miles' if mi else 'km'}?|How long would {D} {'miles' if mi else 'km'} take?"
                           f"|And {an(D)} {D} {'mile' if mi else 'km'} race at that speed?>")],
                program=f"answer {l2}", expect=e2,
                say=[S(r2, f"<That takes|It would take|That's|It's> {ab2}{w2}.")])

        return Problem(ask=asks(rng, facts, ques, emb), program=prog,
                       expect=f"(minutes: {mm_}, seconds: {ss_})",
                       say=[S(rng, f"<{PRE}|The pace is|It works out to|Each {dw1} takes> "
                                   f"{plural(mm_, 'minute')}{' ' + plural(ss_, 'second') if ss_ else ''}<| per {dw1}>.")],
                       follow=[race])
    while True:
        p = rng.randint(200, 720) if not mi else rng.randint(330, 900)
        v = F(3600, p)
        if ends(v, 2):
            break
    mm_, ss_ = divmod(p, 60)
    pw = (f"<{plural(mm_, 'minute')} {plural(ss_, 'second')}|{mm_} min {ss_} s|{mm_}:{ss_:02d}>" if ss_ else
          f"<{plural(mm_, 'minute')}|{mm_} min>")
    pp = f"({mm_} min + {ss_} s)" if ss_ else f"{mm_} min"
    facts = [f"{W.pos} pace is {pw} per {dname}"]
    ques = f"<what speed is that in {vu}|how fast is that in {vu}|what's that as a speed|how many {'miles' if mi else 'km'} per hour is that>"
    emb = f"<what speed that is in {vu}|how fast that is in {vu}>"

    def hour(r2):
        h = pick(r2, [2, 3, 1.5, 0.5, 2.5])
        x = v * F(str(h))
        return Problem(
            ask=[fu(r2, f"<How far would {W.s} get in {h} hours at that pace?|And in {h} hours, how far is that?|How far in {h} h at that pace?>")],
            program=f"answer 1 {du} / {pp} * {h} h in {du}", expect=q(x, du),
            say=[S(r2, f"<{PRE}|{R.S} would cover|It comes to> {vnum(x)} {'miles' if mi else 'km'}.")])

    return Problem(ask=asks(rng, facts, ques, emb), program=f"answer 1 {du} / {pp} in {vu}", expect=q(v, vu),
                   say=[S(rng, f"<{PRE}|It's|The speed is|It works out to> {vnum(v)} {vu}<.| exactly.>")],
                   follow=[hour])


@family("travel", 1)
def race_splits(rng):
    while True:
        D = pick(rng, [5, 10, 10, 15, 20, 21, 30, 42, 50])
        pace = rng.randint(170, 420)
        T = pace * D // 30 * 30
        ks = [k for k in range(1, D) if T * k % D == 0]
        if ks:
            break
    k = pick(rng, ks)
    split = T * k // D
    h, rest = divmod(T, 3600)
    m, s = divmod(rest, 60)
    tw, tp = hms_ask(h, m, s)
    line, exp = hms_prog("split", split)
    W = Who(pick(rng, ["I", "I", pick(rng, NAMES)]))
    R = W.reply()
    race = pick(rng, ["race", "run", "time trial"])
    facts = [f"{W.s} <{W.v('want')} to|{W.v('plan')} to|{W.v('hope')} to> <finish|run> {an(D)} {D} km {race} in {tw}",
             f"{W.s} <{W.v('plan')} to hold|{W.v('want')} to keep> an even pace"]
    ques = (f"<what should {W.pos} time be at {k} km|what time should {W.s} pass {k} km in|when should {W.s} reach the {k} km mark"
            f"|what split should {W.s} see at {k} km>")
    emb = f"<what {W.pos} time should be at {k} km|when {W.s} should reach the {k} km mark>"
    prog = f"let split = ({tp}) / {D} km * {k} km / 1 s\n{line}"

    def per_km(r2):
        if T % D:
            ex = dec(F(T, D), 1)
            return Problem(
                ask=[fu(r2, "<And the pace per km, in seconds?|How many seconds per km is that?|What's the pace per km in seconds?>")],
                program=f"answer round(({tp}) / {D} km * 1 km / 1 s, 1)", expect=vnum(ex),
                say=[S(r2, f"<{about(F(T, D), ex).capitalize()}{vnum(ex)} seconds per km|That's {about(F(T, D), ex)}{vnum(ex)} seconds per km>.")])
        l2, e2 = hms_prog("pace", T // D)
        return Problem(
            ask=[fu(r2, "<And the pace per km?|What pace per km is that?|How long should each km take?>")],
            program=f"let pace = ({tp}) / {D} km * 1 km / 1 s\n{l2}", expect=e2,
            say=[S(r2, f"<Each km takes|That's|The pace is> {hms_words(T // D)}<.| per km.>")])

    def half(r2):
        l2, e2 = hms_prog("half", T // 2)
        return Problem(
            ask=[fu(r2, "<And at halfway?|What about the halfway split?|And at the halfway mark?|What should the time be at halfway?>")],
            program=f"let half = ({tp}) / 2 / 1 s\n{l2}", expect=e2,
            say=[S(r2, f"<At halfway it's|The halfway split is|That's|Halfway comes at> {hms_words(T // 2)}.")])

    return Problem(ask=asks(rng, facts, ques, emb), program=prog, expect=exp,
                   say=[S(rng, f"<{R.S} should reach {k} km after|The {k} km split is|At {k} km the clock should read|{PRE}|Aim for> {hms_words(split)}<.| on the clock.| at an even pace.>")],
                   follow=[per_km, half])


@family("travel", 1.5)
def three_legs(rng):
    mode = pick(rng, ["car", "car", "cyclist"])
    while True:
        legs = [trip(rng, veh=mode if mode == "cyclist" else pick(rng, ["car", "bus", "truck"]), lo_min=10)[1:] for _ in range(3)]
        tot = sum(t for _, _, t in legs)
        if tot <= (480 if mode == "car" else 300):
            break
    W = Who(pick(rng, ["I", "we", pick(rng, NAMES)]), ["drive"] if mode == "car" else ["cycle", "ride"])
    R = W.reply()
    (v1, d1, _), (v2, d2, _), (v3, d3, _) = legs
    L = [f"{DW(d, 'km')} at {VW(v, 'km/h')}" for v, d, _ in legs]
    body = pick(rng, [[f"{W.s} {W.go} {L[0]}, then {L[1]}, and finally {L[2]}"],
                      [f"<the first leg|leg one> is {L[0]}", f"<the second|leg two> is {L[1]}", f"<the last|leg three> is {L[2]}"],
                      [f"{W.pos} trip has three legs: {L[0]}, {L[1]} and {L[2]}"]])
    ques = f"<how long does the whole trip take|what's the total travel time|how long {W.do} {W.s} spend on the road|how long is that altogether>"
    emb = "<how long the whole trip takes|the total travel time>"
    expr = " + ".join(f"{d} km / {v} km/h" for v, d, _ in legs)
    l, e, w, ab = dur_of(expr, tot)
    prog = pick(rng, [f"answer {l}", f"let leg1 = {d1} km / {v1} km/h\nlet leg2 = {d2} km / {v2} km/h\nlet leg3 = {d3} km / {v3} km/h\n"
                                     f"answer {dur_of('leg1 + leg2 + leg3', tot)[0]}"])

    def avg(r2):
        a = F((d1 + d2 + d3) * 60, tot)
        sh = dec(a, 1)
        return Problem(
            ask=[fu(r2, "<What's the average speed over the whole trip?|And the average speed overall?|What does that average out to?>")],
            program=f"answer round(({d1} km + {d2} km + {d3} km) / ({expr}) / 1 km/h, 1)", expect=vnum(sh),
            say=[S(r2, f"<The average is|That's an average of|It averages> {about(a, sh)}{vnum(sh)} km/h.")])

    def arrive(r2):
        h, m = clock(r2, 6, 23 - (tot + 59) // 60)
        ah, am = later(h, m, tot)
        return Problem(
            ask=[fu(r2, f"<If {W.s} {W.v('leave')} at {say_time(h, m)}, when {W.do} {W.s} arrive?|Leaving at {say_time(h, m)}, what's the arrival time?"
                       f"|Starting at {say_time(h, m)}, what time is it at the end?>")],
            program=f"answer {tval(h, m)} + {expr}", expect=tval(ah, am),
            say=[S(r2, f"<{R.S} {R.v('arrive')} at|Arrival is at|That's> {say_time(ah, am)}.")])

    return Problem(ask=[pose(rng, body, ques, emb, shuffle=False) for _ in range(2)], program=prog, expect=e,
                   say=[S(rng, f"<It takes|The trip takes|That's|Altogether it's> {ab}{w}<.| on the road.| in all.>")],
                   follow=[avg, arrive])


@family("travel", 1)
def head_start_distance(rng):
    case = pick(rng, [("a tractor", 15, 30, "our car", "drive", 50, 90), ("my friend", 12, 20, "I", "cycle", 20, 32),
                      ("a cargo ship", 18, 30, "our ferry", "sail", 30, 45), ("a runner", 8, 11, "I", "run", 11, 16),
                      ("the bus", 40, 60, "our car", "drive", 70, 110), ("a walker", 3, 5, "a jogger", "run", 7, 11)])
    a, lo1, hi1, b, vb_, lo2, hi2 = case
    while True:
        v1, v2 = rng.randint(lo1, hi1), rng.randint(lo2, hi2)
        k = F(rng.randint(2, 40), 2) if v2 - v1 > 3 else F(rng.randint(1, 12), 2)
        if v2 <= v1:
            continue
        mins = k * 60 / (v2 - v1)
        if mins.denominator == 1 and 5 <= mins <= 300:
            break
    B = Who(b)
    R = B.reply()
    pron = "them" if a in ("my friend", "a runner", "a walker") else "it"
    facts = [f"{a} is {QW(k, 'km')} ahead<| of {B.obj}>, <going|moving> at {VW(v1, 'km/h')}",
             f"{B.s} {B.v(vb_)} after {pron} at {VW(v2, 'km/h')}"]
    ques = f"<how long until {B.s} {B.v('catch')} up|how long does it take {B.obj} to catch up|after how many minutes {B.do} {B.s} draw level>"
    emb = f"<how long it takes {B.obj} to catch up|how long until {B.s} {B.v('catch')} up>"
    expr = f"{vnum(k)} km / ({v2} km/h - {v1} km/h)"
    l, e, w, ab = dur_of(expr, mins)
    prog = pick(rng, [f"answer {l}", f"let gap = {vnum(k)} km\nlet closing = {v2} km/h - {v1} km/h\nanswer {dur_of('gap / closing', mins)[0]}"])

    def how_far(r2):
        x = mins * v2 / 60
        if ends(x, 2):
            pr, ex, said = f"answer {expr} * {v2} km/h in km", q(x, "km"), f"{vnum(x)} km"
        else:
            pr, ex, said = f"answer round({expr} * {v2} km/h / 1 km, 2)", vnum(dec(x, 2)), f"about {vnum(dec(x, 2))} km"
        return Problem(
            ask=[fu(r2, f"<How far {B.do} {B.s} travel before that?|And how far {B.do} {B.s} go in that time?|What distance is that for {B.obj}?>")],
            program=pr, expect=ex,
            say=[S(r2, f"<{R.S} {R.v('cover')}|That's|It's> {said}<.| by then.>")])

    return Problem(ask=asks(rng, facts, ques, emb, shuffle=False), program=prog, expect=e,
                   say=[S(rng, f"<It takes|{PRE}|{R.S} {R.v('catch')} up after|After> {ab}{w}<.| at those speeds.| from now.>")],
                   follow=[how_far])


# ------------------------------------------------------------------------------------------------- units

def _x(rng, lo: int, hi: int, frac: float = 0.25):
    """A number to convert: whole most of the time, sometimes with one decimal."""
    if rng.random() < frac:
        return F(rng.randint(lo * 10, hi * 10), 10)
    return F(rng.randint(lo, hi))


def conv_ask(rng, xw: str, bw: str, ctx: str | None = None, have: bool = True) -> str:
    """"How many miles is 5 km?" in many forms; with a situation that holds the number, "The race is 5 km long. What's
    that in miles?"."""
    if ctx is None:
        return S(rng, f"<How many {bw} <is|are there in> {xw}?|What is {xw} in {bw}?|What's {xw} in {bw}?"
                      f"|Convert {xw} to {bw}<.|, please.>|Change {xw} into {bw}<.|, please.>|{xw} is how many {bw}?"
                      f"|How much is {xw} in {bw}?|<Can|Could> you convert {xw} <to|into> {bw}<| for me>?"
                      f"|I need {xw} in {bw}<.|, please.>|Please convert {xw} to {bw}.|What does {xw} come to in {bw}?"
                      f"|<Quick conversion|Conversion question>: {xw} in {bw}?{f"|If I have {xw}, how many {bw} is that?" if have else ""}>")
    c = S(rng, ctx)
    return S(rng, f"<{c} <How much is that in {bw}|What is that in {bw}|What's that in {bw}|How many {bw} is that"
                  f"|Can you give me that in {bw}|What does that come to in {bw}|How many {bw} would that be>?"
                  f"|{c} <Can|Could> you <convert|change|turn> that <to|into> {bw}?|{c} I'd like that in {bw}<.|, please.>"
                  f"|In {bw}, please: {c}|{c} What would that be in {bw}?|{c} I only know {bw}. How much is it?>")


def conversion(rng, a: str, b: str, table: dict, places: int, plain: tuple, contexts=(), keep=(), x=None):
    """A conversion from unit a to unit b, asked plainly (a number in `plain`) or in a situation
    (template, low, high), with a reply in words."""
    ctx = None
    if contexts and rng.random() < 0.6:
        ctx, lo, hi = pick(rng, contexts)
    else:
        lo, hi = plain
    if x is None:
        x = _x(rng, lo, hi, 0.2)
    exact = x * table[a] / table[b]
    if ends(exact, 3):
        prog, exp, shown = pick(rng, [f"answer {vnum(x)} {a} in {b}", f"let amount = {vnum(x)} {a}\nanswer amount in {b}"]), q(exact, b), exact
    else:
        shown = dec(exact, places)
        prog, exp = pick(rng, [f"answer round({vnum(x)} {a} / 1 {b}, {places})",
                               f"let amount = {vnum(x)} {a}\nanswer round(amount / 1 {b}, {places})"]), vnum(shown)
    xq, bw = QW(x, a), UN[b]
    ask = [conv_ask(rng, xq, bw, ctx.replace("{x}", xq) if ctx else None) for _ in range(2)]
    ab = about(exact, shown)
    tail = "<.| exactly.>" if not ab else "<.|, rounded.|, give or take.>"

    def one(y, u, v):
        ex2 = y * table[u] / table[v]
        if ends(ex2, 3):
            return f"answer {vnum(y)} {u} in {v}", q(ex2, v), ex2, ex2
        return f"answer round({vnum(y)} {u} / 1 {v}, {places})", vnum(dec(ex2, places)), ex2, dec(ex2, places)

    def again(r2):
        y = x
        while y == x:
            y = _x(r2, lo, hi, 0.2)
        pr, e2, ex2, sh2 = one(y, a, b)
        yq = QW(y, a)
        return Problem(
            ask=[fu(r2, f"<And {yq}?|What about {yq}?|And how about {yq}?|Now do {yq}.|Same for {yq}?|And {yq} in {UN[b]}?>")],
            program=pr, expect=e2,
            say=[S(r2, f"<{uw(y, a)} is|That's|It's|That comes to> {about(ex2, sh2)}{uw(sh2, b)}.")])

    def back(r2):
        blo = max(1, floor(lo * table[a] / table[b]))
        bhi = max(blo + 3, floor(hi * table[a] / table[b]))
        y = _x(r2, blo, bhi, 0.1)
        pr, e2, ex2, sh2 = one(y, b, a)
        yq = QW(y, b)
        return Problem(
            ask=[fu(r2, f"<And the other way: how many {UN[a]} is {yq}?|What is {yq} in {UN[a]}?|Going back the other way, {yq} is how many {UN[a]}?"
                       f"|And {yq} back to {UN[a]}?|How about {yq} in {UN[a]}?>")],
            program=pr, expect=e2,
            say=[S(r2, f"<{uw(y, b)} is|That's|It's|That comes to> {about(ex2, sh2)}{uw(sh2, a)}.")],
            follow=[again])

    return Problem(ask=ask, program=prog, expect=exp,
                   say=[S(rng, f"<<{uw(x, a)} is|That's|It's|That comes to|That works out to|Converted, that's> "
                               f"{ab}{uw(shown, b)}|In {many(b)} that's {ab}{vnum(shown)}>{tail}")],
                   follow=[again, back], keep=list(keep))


@family("units", 2)
def km_miles(rng):
    if rng.random() < 0.5:
        x = pick(rng, [F("26.2"), F("13.1")]) if rng.random() < 0.05 else None
        return conversion(rng, "mi", "km", LEN, 2, (1, 500), [
            ("<The race is|The course is> {x} long.", 3, 100), ("The sign says the next town is {x} away.", 2, 60),
            ("<I drove|We drove|We did> {x} <today|yesterday>.", 5, 600), ("The flight was {x}.", 200, 5000),
            ("My run <was|this morning was> {x}.", 1, 15), ("The hiking trail is {x} <long|end to end>.", 2, 30),
            ("<My|Our> car has done {x} since the service.", 100, 9000), ("The bridge is {x} long.", 1, 5)], x=x)
    x = pick(rng, [F(5), F(10), F("21.1"), F("42.2")]) if rng.random() < 0.05 else None
    return conversion(rng, "km", "mi", LEN, 2, (1, 800), [
        ("The trail is {x} long.", 2, 40), ("My commute is {x} each way.", 2, 60), ("The hike was {x}.", 3, 35),
        ("The road trip is {x}.", 100, 2500), ("<I|We> cycled {x} <today|on Sunday>.", 5, 150),
        ("The marathon training plan has me running {x} this week.", 20, 90), ("The ferry crossing is {x}.", 5, 120),
        ("<My|Our> parents live {x} away.", 10, 900)], x=x)


@family("units", 2)
def kg_pounds(rng):
    r = rng.random()
    if r < 0.4:
        return conversion(rng, "lb", "kg", MASS, 1, (1, 300), [
            ("The dog weighs {x}.", 5, 120), ("The bag of flour is {x}.", 2, 50), ("The parcel weighs {x}.", 1, 70),
            ("I weigh {x}.", 90, 300), ("The barbell is loaded to {x}.", 45, 400), ("The turkey is {x}.", 8, 25),
            ("My cat weighs {x}.", 6, 20), ("The box of books is {x}.", 15, 60)])
    if r < 0.8:
        return conversion(rng, "kg", "lb", MASS, 1, (1, 150), [
            ("My suitcase weighs {x}.", 8, 32), ("The baby weighs {x}.", 3, 12), ("I weigh {x}.", 40, 140),
            ("The bike weighs {x}.", 7, 25), ("The bag of potatoes weighs {x}.", 1, 25), ("The airline allows {x} of luggage.", 15, 32),
            ("My dog weighs {x}.", 4, 60), ("The kettlebell is {x}.", 4, 32)])
    s, lb = rng.randint(6, 20), rng.randint(1, 13)
    exact = (s * 14 + lb) * LB
    r1 = dec(exact, 1)
    W = Who(pick(rng, ["I", pick(rng, NAMES), "my brother", "my mum"]))
    sw = f"<{s} stone {plural(lb, 'pound')}|{s} st {lb} lb>"
    facts = [f"{W.s} {W.v('weigh')} {sw}"]
    ques = "<how much is that in kg|what is that in kilograms|how many kilos is that|what's that in kg>"
    emb = "<how much that is in kg|what that is in kilograms>"

    def total(r2):
        return Problem(
            ask=[fu(r2, "<And in pounds only?|How many pounds is that in total?|What is that in pounds alone?|And just in pounds?>")],
            program=f"answer {s} st + {lb} lb in lb", expect=q(s * 14 + lb, "lb"),
            say=[S(r2, f"<{PRE}|It's|In pounds that's> {s * 14 + lb} pounds.")])

    return Problem(
        ask=asks(rng, facts, ques, emb),
        program=pick(rng, [f"answer round(({s} st + {lb} lb) / 1 kg, 1)", f"let weight = {s} st + {lb} lb\nanswer round(weight / 1 kg, 1)"]),
        expect=vnum(r1),
        say=[S(rng, f"<{PRE_ABOUT}|In kilograms that's about> {vnum(r1)} kg.")],
        follow=[total],
    )


@family("units", 2)
def temperature(rng):
    ctx = pick(rng, [("<The oven is set to|The recipe says to bake at|Preheat the oven to> {t}.", 140, 260, "oven"),
                     ("<It's|The forecast says it'll be|The thermometer outside reads> {t}.", -25, 42, "weather"),
                     ("The pool is {t}.", 20, 32, "pool"), ("<My temperature is|The thermometer says I'm at> {t}.", 36, 41, "fever"),
                     ("The fridge is at {t}.", 1, 8, "fridge"), ("The freezer is at {t}.", -25, -12, "freezer"),
                     ("The bath water is {t}.", 34, 45, "bath"), ("The sauna is at {t}.", 70, 100, "sauna"),
                     ("The coffee is {t}.", 55, 90, "coffee"), ("The greenhouse is at {t}.", 15, 40, "greenhouse"),
                     ("<My|The> room is at {t}.", 14, 30, "room")])
    tmpl, lo, hi, what = ctx
    if rng.random() < 0.5:  # Celsius to Fahrenheit: always a short decimal
        c = F(rng.randint(lo * 10, hi * 10), 10) if what == "fever" or rng.random() < 0.25 else F(rng.randint(lo, hi))
        f = c * F(9, 5) + 32
        tq = f"{vnum(c)} <°C|degrees Celsius|degrees C>"
        tw = f"{vnum(c)} °C"
        ask = [conv_ask(rng, tq, "<degrees Fahrenheit|°F>", pick(rng, [None, tmpl.replace('{t}', tq)]), have=False) if rng.random() < 0.6 else
               S(rng, pick(rng, [f"{tmpl.replace('{t}', tq)} <What is that in Fahrenheit?|What's that in °F?|How much is that in Fahrenheit?"
                                 f"|Can you give me that in Fahrenheit?|What would that be in Fahrenheit?>",
                                 f"<What is|What's> {tq} in <°F|Fahrenheit>?", f"Convert {tq} to Fahrenheit<.|, please.>",
                                 f"How many degrees Fahrenheit is {tq}?", f"<Can|Could> you convert {tq} to Fahrenheit?",
                                 f"In Fahrenheit, please: {tmpl.replace('{t}', tq)}"])) for _ in range(2)]

        def back(r2):
            f2 = F(r2.randint(int(32 + lo * 9 / 5), int(32 + hi * 9 / 5)))
            c2 = (f2 - 32) * F(5, 9)
            sh = dec(c2, 1)
            return Problem(
                ask=[fu(r2, f"<And what is {vnum(f2)} °F in Celsius?|How about {vnum(f2)} °F to °C?|And {vnum(f2)} °F the other way?"
                           f"|What's {vnum(f2)} degrees Fahrenheit in Celsius?>")],
                program=f"answer round(({vnum(f2)} degF - 32 degF) / 1 delta_degC, 1)", expect=vnum(sh),
                say=[S(r2, f"<{vnum(f2)} °F is|That's|It's> {about(c2, sh)}{vnum(sh)} °C.")])

        def warmer(r2):
            k = r2.randint(2, 15)
            f2 = (c + k) * F(9, 5) + 32
            return Problem(
                ask=[fu(r2, f"<And if it's {k} degrees C warmer?|What if it goes up by {k} °C?|And {k} °C higher, in Fahrenheit?>")],
                program=f"answer {vnum(c)} degC + {k} delta_degC in degF", expect=q(f2, "degF"),
                say=[S(r2, f"<Then it's|That's|It would be> {vnum(f2)} °F.")])

        return Problem(
            ask=ask, program=pick(rng, [f"answer {vnum(c)} degC in degF", f"let temp = {vnum(c)} degC\nanswer temp in degF"]),
            expect=q(f, "degF"),
            say=[S(rng, f"<<{tw} is|{PRE}> {vnum(f)} °F<.| exactly.| on the Fahrenheit scale.>|In Fahrenheit that's {vnum(f)} °F<.| exactly.>>")],
            follow=[back, warmer],
        )
    f = F(rng.randint(int(32 + lo * 9 / 5), int(32 + hi * 9 / 5))) if rng.random() < 0.8 else \
        F(rng.randint(int(320 + lo * 18), int(320 + hi * 18)), 10)
    c = (f - 32) * F(5, 9)
    tq = f"{vnum(f)} <°F|degrees Fahrenheit|degrees F>"
    tw = f"{vnum(f)} °F"
    if ends(c, 2):
        prog, exp, sh = f"answer {vnum(f)} degF in degC", q(c, "degC"), c
    else:
        sh = dec(c, 1)
        prog, exp = f"answer round(({vnum(f)} degF - 32 degF) / 1 delta_degC, 1)", vnum(sh)
    ask = [conv_ask(rng, tq, "<degrees Celsius|°C>", pick(rng, [None, tmpl.replace('{t}', tq)]), have=False) if rng.random() < 0.6 else
           S(rng, pick(rng, [f"{tmpl.replace('{t}', tq)} <What is that in Celsius?|What's that in °C?|How much is that in Celsius?"
                             f"|Can you give me that in Celsius?|What would that be in Celsius?>",
                             f"<What is|What's> {tq} in <°C|Celsius>?", f"Convert {tq} to Celsius<.|, please.>",
                             f"How many degrees Celsius is {tq}?", f"<Can|Could> you convert {tq} to Celsius?",
                             f"In Celsius, please: {tmpl.replace('{t}', tq)}"])) for _ in range(2)]

    def rise(r2):
        d = r2.randint(2, 30)
        sh2 = dec(F(d * 5, 9), 1)
        return Problem(
            ask=[fu(r2, f"<And a change of {d} °F, how much is that in °C?|How many °C is a difference of {d} °F?"
                       f"|If it rises {d} °F, how much is that in Celsius degrees?|{an(d).capitalize()} {d} degree Fahrenheit rise is how many degrees C?>")],
            program=f"answer round({d} delta_degF / 1 delta_degC, 1)", expect=vnum(sh2),
            say=[S(r2, f"<A change of {d} °F is|That's|It's> {about(F(d * 5, 9), sh2)}{vnum(sh2)} °C<.| of change.>")])

    return Problem(
        ask=ask, program=prog, expect=exp,
        say=[S(rng, f"<<{tw} is|{PRE}> {about(c, sh)}{vnum(sh)} °C<.| in Celsius.| on the Celsius scale.>|In Celsius that's {about(c, sh)}{vnum(sh)} °C.>")],
        follow=[rise],
        clarify={"oven": ("My oven dial is in Fahrenheit. What is the setting in Celsius?", "What is it set to?", f"{tw}."),
                 "weather": ("The thermometer outside shows Fahrenheit. What's that in Celsius?", "What does it read?", f"{tw}."),
                 "pool": ("The pool heater shows Fahrenheit. What's the water in Celsius?", "What does it show?", f"{tw}.")}.get(what),
    )


@family("units", 1.5)
def length_imperial(rng):
    a, b, lo, hi, places, ctx = pick(rng, [
        ("inch", "cm", 1, 100, 1, [("The TV is {x} across.", 24, 85), ("The pipe is {x} long.", 6, 60), ("The pizza is {x} wide.", 8, 18),
                                   ("The laptop screen is {x}.", 11, 17), ("My waist is {x}.", 24, 44)]),
        ("ft", "m", 1, 500, 2, [("The boat is {x} long.", 12, 80), ("The ceiling is {x} high.", 7, 14), ("The tree is {x} tall.", 6, 120),
                                ("The cliff is {x} high.", 40, 500), ("The plane is flying at {x}.", 1000, 38000)]),
        ("yd", "m", 5, 400, 1, [("The field is {x} long.", 50, 120), ("The fabric is {x} long.", 1, 12), ("The drive off the tee went {x}.", 150, 320)]),
        ("cm", "inch", 5, 200, 1, [("The shelf is {x} wide.", 30, 150), ("The board is {x} long.", 20, 240), ("The frame is {x} tall.", 10, 100)]),
        ("m", "ft", 1, 300, 1, [("The building is {x} tall.", 8, 300), ("The pool is {x} long.", 10, 50), ("The rope is {x} long.", 2, 60),
                                ("The mountain hut is at {x}.", 800, 3500)]),
        ("mm", "inch", 3, 120, 2, [("The bolt is {x} long.", 10, 120), ("The board is {x} thick.", 6, 40), ("The rainfall was {x}.", 3, 80)]),
        ("nmi", "km", 1, 300, 2, [("The crossing is {x}.", 5, 120), ("The yacht sailed {x} today.", 10, 150)]),
        ("km", "nmi", 1, 500, 2, [("The island is {x} offshore.", 3, 80), ("The ferry route is {x}.", 10, 300)])])
    return conversion(rng, a, b, LEN, places, (lo, hi), ctx)


@family("units", 1.5)
def height(rng):
    r = rng.random()
    W = Who(pick(rng, ["I", "my brother", "my daughter", "she", "he", "the player", pick(rng, NAMES), "my dad", "our son"]))
    R = W.reply()
    if r < 0.45:
        ft, inch = rng.randint(4, 6), rng.randint(0, 11)
        if rng.random() < 0.2:
            ft = rng.randint(2, 3)
        cm = (12 * ft + inch) * F(254, 100)
        hw = f"<{ft} feet {plural(inch, 'inch', 'inches')}|{ft} ft {inch} in|{ft} foot {inch}>" if inch else f"<{ft} feet|{ft} ft|{ft} foot>"
        to_m = rng.random() < 0.3
        unit = "m" if to_m else "cm"
        val = cm / 100 if to_m else cm
        facts = [f"{W.s} {W.be} {hw} tall"]
        ques = f"<how tall is that in {UN[unit]}|what is that in {UN[unit]}|what's that in {UN[unit]}|how much is that in {UN[unit]}>"
        emb = f"<how tall that is in {UN[unit]}|what that is in {UN[unit]}>"
        base = f"{ft} ft + {inch} inch" if inch else f"{ft} ft"
        other_u, other_v = ("cm", cm) if to_m else ("m", cm / 100)

        def other(r2):
            return Problem(
                ask=[fu(r2, f"<And in {UN[other_u]}?|What's that in {UN[other_u]}?|How many {UN[other_u]} is that?>")],
                program=f"answer {base} in {other_u}", expect=q(other_v, other_u),
                say=[S(r2, f"<{PRE}|It's|In {many(other_u)} that's> {vnum(other_v)} {other_u}.")])

        return Problem(
            ask=asks(rng, facts, ques, emb),
            program=f"answer {base} in {unit}", expect=q(val, unit),
            say=[S(rng, f"<{PRE}|It's|In {many(unit)} that's|That comes to> {vnum(val)} {unit}<.| exactly.>")],
            follow=[other],
        )
    if r < 0.8:
        cm = rng.randint(80, 210)
        src, prog_val, qv = ("cm", f"{cm} cm", f"{cm} <cm|centimetres>")
    else:
        mm_ = rng.randint(120, 205)
        cm = F(mm_)
        src, prog_val, qv = ("m", f"{vnum(F(mm_, 100))} m", f"{vnum(F(mm_, 100))} <m|metres>")
    total = F(cm * 100, 254)
    ft = floor(total / 12)
    inch = dec(total - 12 * ft, 1)
    if inch == 12:
        return height(rng)
    facts = [f"{W.s} {W.be} {qv} tall"]
    ques = "<what is that in feet and inches|how tall is that in feet and inches|how much is that in feet and inches>"
    emb = "<what that is in feet and inches|how tall that is in feet and inches>"
    return Problem(
        ask=asks(rng, facts, ques, emb),
        program=pick(rng, [f"let inches = {prog_val} / 1 inch\nanswer (feet: floor(inches / 12), inches: round(inches mod 12, 1))",
                           f"let height = {prog_val}\nlet inches = height / 1 inch\nanswer (feet: floor(inches / 12), inches: round(inches mod 12, 1))"]),
        expect=f"(feet: {ft}, inches: {vnum(inch)})",
        say=[S(rng, f"<{PRE}|It's|That comes to|That's about> {ft} feet {vnum(inch)} inches<.|, near enough.>")],
        follow=[lambda r2: Problem(
            ask=[fu(r2, f"<And in {'metres' if src == 'cm' else 'centimetres'}?|What's that in {'metres' if src == 'cm' else 'cm'}?"
                        f"|How many {'metres' if src == 'cm' else 'centimetres'} is that?>")],
            program=f"answer {prog_val} in {'m' if src == 'cm' else 'cm'}",
            expect=q(F(cm, 100), "m") if src == "cm" else q(cm, "cm"),
            say=[S(r2, f"{PRE} {vnum(F(cm, 100)) + ' m' if src == 'cm' else vnum(cm) + ' cm'}.")])],
    )


@family("units", 1.5)
def kitchen_measures(rng):
    item = pick(rng, ["milk", "water", "oil", "cream", "stock", "juice", "syrup", "vinegar", "buttermilk", "soy sauce", "honey",
                      "coconut milk", "olive oil", "lemon juice", "melted butter", "yoghurt"])
    W = Who(pick(rng, ["I", "we"]))
    if rng.random() < 0.7:
        unit = pick(rng, ["us_cup", "us_cup", "us_tablespoon", "us_teaspoon", "us_fluid_ounce", "us_pint"])
        x = {"us_cup": F(rng.randint(1, 24), 4), "us_tablespoon": F(rng.randint(2, 24), 2), "us_pint": F(rng.randint(1, 8), 2),
             "us_teaspoon": F(rng.randint(1, 12), 2), "us_fluid_ounce": F(rng.randint(1, 48))}[unit]
        ml = x * VOL[unit] * 1000
        places = 0 if unit in ("us_cup", "us_fluid_ounce", "us_pint") else 1
        sh = dec(ml, places)
        xq = QW(x, unit)
        prog = f"answer round({vnum(x)} {unit} / 1 mL{', 1' if places else ''})"
        facts = pick(rng, [[f"the recipe <calls for|needs|says> {xq} of {item}"], [f"{W.s} need {xq} of {item}"]])
        ques = "<how many millilitres is that|what is that in mL|how much is that in millilitres|how many mL do I measure out>"
        emb = "<how many millilitres that is|what that is in mL>"

        def scaled(r2):
            k = pick(r2, [2, 3, 4, 1.5])
            ml2 = F(str(k)) * ml
            sh2 = dec(ml2, places)
            return Problem(
                ask=[fu(r2, f"<And if I make the recipe {k} times over?|What if I need {k} times that amount?|And for {k} times the recipe?"
                           f"|Scaling the recipe by {k}, how much then?>")],
                program=f"answer round({k} * {vnum(x)} {unit} / 1 mL{', 1' if places else ''})", expect=vnum(sh2),
                say=[S(r2, f"<Then about|That's about|You'd need about> {vnum(sh2)} mL<.| of {item}.>")])

        return Problem(
            ask=asks(rng, facts, ques, emb),
            program=prog, expect=vnum(sh),
            say=[S(rng, f"<{cap(uw(x, unit))} is about|That's about|About|It's roughly> {vnum(sh)} mL<.| of {item}.>")],
            follow=[scaled],
        )
    ml = rng.randrange(50, 1001, 10)
    unit = pick(rng, ["us_cup", "us_tablespoon", "us_fluid_ounce"])
    ex = F(ml) / 1000 / VOL[unit]
    sh = dec(ex, 1)
    facts = [f"<the recipe|my recipe> <calls for|says> {ml} <mL|millilitres> of {item}", f"{W.s} only <have|use> US <measures|measuring spoons and cups>"]
    ques = f"<how many {UN[unit]} is that|what is that in {UN[unit]}|how many {UN[unit]} do I measure>"
    emb = f"<how many {UN[unit]} that is|what that is in {UN[unit]}>"
    return Problem(
        ask=asks(rng, facts, ques, emb, shuffle=False),
        program=f"answer round({ml} mL / 1 {unit}, 1)", expect=vnum(sh),
        say=[S(rng, f"<{PRE_ABOUT}|Measure out about> {vnum(sh)} {many(unit)}.")],
    )


@family("units", 1)
def litres_gallons(rng):
    gal = pick(rng, ["us_gallon", "us_gallon", "imperial_gallon", "us_quart", "imperial_pint", "us_pint"])
    keep = ["imperial" if gal.startswith("imp") else "US"]
    if rng.random() < 0.5:
        return conversion(rng, gal, "L", VOL, 2, (1, 80), [
            ("The tank holds {x}.", 10, 80), ("The bucket holds {x}.", 1, 5), ("I bought {x} of paint.", 1, 10),
            ("The car's tank takes {x}.", 8, 25), ("The jug holds {x}.", 1, 4), ("The recipe makes {x} of soup.", 1, 6)], keep)
    return conversion(rng, "L", gal, VOL, 2, (1, 400), [
        ("The fuel tank holds {x}.", 35, 90), ("The aquarium holds {x}.", 20, 400), ("I used {x} of water.", 5, 300),
        ("The water butt holds {x}.", 100, 300), ("The paint tin is {x}.", 1, 10), ("The cooler holds {x}.", 10, 60)], keep)


@family("units", 2)
def time_units(rng):
    r = rng.randint(0, 5)
    if r == 0:
        h, m = rng.randint(1, 12), rng.randint(1, 59)
        tot = 60 * h + m
        dq = f"<{plural(h, 'hour')} {plural(m, 'minute')}|{plural(h, 'hour')} and {plural(m, 'minute')}|{h} h {m} min>"
        ask = [conv_ask(rng, dq, "minutes", pick(rng, [None, f"<The film|The flight|The drive|The meeting> lasts {dq}."]))
               for _ in range(2)]
        return Problem(
            ask=ask, program=f"answer {h} h + {m} min in min", expect=q(tot, "min"),
            say=[S(rng, f"<{PRE}|It's|In minutes that's|That comes to> {tot} minutes<.| in all.>")],
            follow=[lambda r2: Problem(ask=[fu(r2, "<And in seconds?|How many seconds is that?|What's that in seconds?|And as seconds?>")],
                                       program=f"answer {h} h + {m} min in s", expect=q(tot * 60, "s"),
                                       say=[S(r2, f"<{PRE}|It's|In seconds that's> {tot * 60} seconds.")])],
        )
    if r == 1:
        m = rng.randint(61, 900)
        hrs = F(m, 60)
        if ends(hrs, 2):
            prog, exp, sh = f"answer {m} min in h", q(hrs, "h"), hrs
        else:
            sh = dec(hrs, 2)
            prog, exp = f"answer round({m} min / 1 h, 2)", vnum(sh)
        hh, mm = divmod(m, 60)
        dq = f"{m} <minutes|min>"
        ask = [conv_ask(rng, dq, "hours", pick(rng, [None, f"<The audiobook|The match|The workout|The bike ride> took {dq}."]))
               for _ in range(2)]
        return Problem(
            ask=ask, program=prog, expect=exp,
            say=[S(rng, f"<{m} minutes is|That's|It's|In hours that's> {about(hrs, sh)}{vnum(sh)} hours<.| in all.>")],
            follow=[lambda r2: Problem(ask=[fu(r2, "<And as hours and minutes?|How many whole hours and minutes is that?|In hours and minutes?>")],
                                       program=f"answer (hours: floor({m} / 60), minutes: {m} mod 60)",
                                       expect=f"(hours: {hh}, minutes: {mm})",
                                       say=[S(r2, f"<{PRE}|It's> {plural(hh, 'hour')} {plural(mm, 'minute')}.")])],
        )
    if r == 2:
        d = rng.randint(1, 30)
        unit, fac, w = pick(rng, [("h", 24, "hours"), ("min", 1440, "minutes"), ("s", 86400, "seconds")])
        dq = plural(d, "day")
        ask = [conv_ask(rng, dq, w, pick(rng, [None, f"<The trip|The festival|The course|Our holiday> lasts {dq}."])) for _ in range(2)]
        return Problem(
            ask=ask, program=f"answer {d} d in {unit}", expect=q(d * fac, unit),
            say=[S(rng, f"<{plural(d, 'day')} is|That's|It's|That comes to> {d * fac} {w}.")],
            follow=[lambda r2: (lambda d2: Problem(
                ask=[fu(r2, f"<And {plural(d2, 'day')}?|What about {plural(d2, 'day')}?|How about {plural(d2, 'day')}?>")],
                program=f"answer {d2} d in {unit}", expect=q(d2 * fac, unit),
                say=[S(r2, f"<{PRE}|It's> {d2 * fac} {w}.")]))(pick(r2, [x for x in range(1, 31) if x != d]))],
        )
    if r == 3:
        wk = rng.randint(1, 52)
        unit, fac, w = pick(rng, [("d", 7, "days"), ("h", 168, "hours"), ("min", 10080, "minutes")])
        dq = plural(wk, "week")
        ask = [conv_ask(rng, dq, w, pick(rng, [None, f"<The project|The course|The training plan> runs for {dq}."])) for _ in range(2)]
        return Problem(
            ask=ask, program=f"answer {wk} wk in {unit}", expect=q(wk * fac, unit),
            say=[S(rng, f"<{plural(wk, 'week')} is|That's|It's> {wk * fac} {w}<.| in all.>")],
        )
    if r == 4:
        s = rng.randint(61, 20000)
        unit, fac, w = pick(rng, [("min", 60, "minutes"), ("h", 3600, "hours")])
        ex = F(s, fac)
        sh = ex if ends(ex, 2) else dec(ex, 2)
        prog = f"answer {s} s in {unit}" if ends(ex, 2) else f"answer round({s} s / 1 {unit}, 2)"
        dq = f"{s} <seconds|s>"
        ask = [conv_ask(rng, dq, w, pick(rng, [None, f"<The timer shows|The stopwatch reads|The video is> {dq}."])) for _ in range(2)]
        return Problem(
            ask=ask, program=prog, expect=q(ex, unit) if ends(ex, 2) else vnum(sh),
            say=[S(rng, f"<{s} seconds is|That's|It's> {about(ex, sh)}{vnum(sh)} {w}.")],
            follow=[lambda r2: Problem(ask=[fu(r2, "<As minutes and seconds?|How many whole minutes and seconds is that?|In minutes and seconds?>")],
                                       program=f"answer (minutes: floor({s} / 60), seconds: {s} mod 60)",
                                       expect=f"(minutes: {s // 60}, seconds: {s % 60})",
                                       say=[S(r2, f"<{PRE}|It's> {plural(s // 60, 'minute')} {plural(s % 60, 'second')}.")])],
        )
    h = rng.randint(25, 1000)
    ex = F(h, 24)
    sh = ex if ends(ex, 2) else dec(ex, 2)
    dq = plural(h, "hour")
    ask = [conv_ask(rng, dq, "days", pick(rng, [None, f"<The battery lasts|The flight plus layovers took|The power cut lasted> {dq}."]))
           for _ in range(2)]
    return Problem(
        ask=ask,
        program=f"answer {h} h in d" if ends(ex, 2) else f"answer round({h} h / 1 d, 2)",
        expect=q(ex, "d") if ends(ex, 2) else vnum(sh),
        say=[S(rng, f"<{h} hours is|That's|It's> {about(ex, sh)}{vnum(sh)} days.")],
        follow=[lambda r2: Problem(ask=[fu(r2, "<In whole days and hours?|How many full days and hours is that?|As days and hours?>")],
                                   program=f"answer (days: floor({h} / 24), hours: {h} mod 24)",
                                   expect=f"(days: {h // 24}, hours: {h % 24})",
                                   say=[S(r2, f"<{PRE}|It's> {plural(h // 24, 'day')} and {plural(h % 24, 'hour')}.")])],
    )


@family("units", 1.5)
def speed_units(rng):
    a, b, lo, hi, ctx = pick(rng, [
        ("km/h", "m/s", 5, 300, [("The speed limit is {x}.", 30, 130), ("The train runs at {x}.", 80, 300), ("The wind is {x}.", 10, 90)]),
        ("m/s", "km/h", 1, 100, [("The wind is blowing at {x}.", 2, 30), ("The sprinter reaches {x}.", 7, 12), ("The lift moves at {x}.", 1, 8)]),
        ("mph", "km/h", 10, 200, [("The speed limit is {x}.", 20, 70), ("The car was doing {x}.", 25, 95), ("The pitch was clocked at {x}.", 70, 100)]),
        ("km/h", "mph", 10, 300, [("The speed limit is {x}.", 30, 130), ("The cyclist averages {x}.", 15, 40), ("The train runs at {x}.", 80, 300)]),
        ("kn", "km/h", 5, 40, [("The ship sails at {x}.", 10, 30), ("The boat makes {x}.", 5, 40), ("The wind is {x}.", 5, 35)]),
        ("m/s", "mph", 1, 60, [("The wind is blowing at {x}.", 2, 30), ("The sprinter reaches {x}.", 7, 12)]),
        ("km/h", "kn", 10, 80, [("The ferry does {x}.", 20, 60), ("The wind is forecast at {x}.", 10, 80)])])
    return conversion(rng, a, b, SPEED, 1, (lo, hi), ctx)


@family("units", 1.5)
def area_units(rng):
    if rng.random() < 0.4:  # a room in feet, the floor in square metres
        L, Wd = rng.randint(6, 30), rng.randint(6, 25)
        room = pick(rng, ["room", "bedroom", "kitchen", "garage", "office", "patio", "studio", "shed"])
        ex = L * Wd * LEN["ft"] ** 2
        sh = dec(ex, 1)
        W = Who(pick(rng, ["I", "we"]))
        facts = pick(rng, [[f"{W.pos} {room} is {L} <feet|ft> by {Wd} <feet|ft>"], [f"the {room} measures {L} ft by {Wd} ft"],
                           [f"the {room} is {L} <feet|ft> long", f"it is {Wd} <feet|ft> wide"]])
        ques = "<what is its area in square metres|how many square metres is that|what's the floor area in m²|how big is it in square metres>"
        emb = "<what its area is in square metres|how many square metres it is>"

        def flooring(r2):
            p = F(r2.randint(15, 80))
            sym = pick(r2, ["$", "€", "£"])
            cost = dec(ex * p, 2)
            return Problem(
                ask=[fu(r2, f"<Flooring costs {sym}{vnum(p)} per square metre. How much for the whole floor?"
                           f"|At {sym}{vnum(p)} a square metre, what does flooring it cost?|And at {sym}{vnum(p)}/m², what's the floor going to cost?>")],
                program=f"answer round({L} ft * {Wd} ft / 1 m^2 * {vnum(p)}, 2)", expect=vnum(cost),
                say=[S(r2, f"<It comes to|That's|The floor costs> {about(ex * p, cost)}{money(cost, sym)}.")])

        return Problem(
            ask=asks(rng, facts, ques, emb, shuffle=False),
            program=f"answer round({L} ft * {Wd} ft / 1 m^2, 1)", expect=vnum(sh),
            say=[S(rng, f"<About|That's about|It's roughly|The {room} is about> {vnum(sh)} <square metres|m²>.")],
            follow=[flooring, lambda r2: Problem(
                ask=[fu(r2, "<And in square feet?|How many square feet is it?|What's the area in square feet?>")],
                program=f"answer {L} ft * {Wd} ft", expect=q(L * Wd, "ft^2"),
                say=[S(r2, f"<{PRE}|It's> {L * Wd} square feet.")])],
        )
    a, b, lo, hi, ctx = pick(rng, [("ha", "acre", 1, 500, [("The farm covers {x}.", 20, 500), ("The park is {x}.", 2, 80), ("The vineyard is {x}.", 3, 60)]),
                                   ("acre", "ha", 1, 500, [("The ranch is {x}.", 100, 2000), ("The plot is {x}.", 1, 10), ("The forest is {x}.", 50, 900)]),
                                   ("m^2", "ft^2", 10, 300, [("The flat is {x}.", 30, 150), ("The garden is {x}.", 20, 400), ("The shop floor is {x}.", 40, 300)]),
                                   ("ft^2", "m^2", 100, 4000, [("The house is {x}.", 800, 4000), ("The office is {x}.", 300, 3000), ("The apartment is {x}.", 400, 1800)]),
                                   ("km^2", "ha", 1, 50, [("The lake covers {x}.", 1, 30), ("The island is {x}.", 1, 50)])])
    return conversion(rng, a, b, AREA, 1 if b in ("ft^2", "m^2") else 2, (lo, hi), ctx)


@family("units", 1.5)
def mixed_sum(rng):
    kind = rng.randint(0, 4)
    if kind == 0:
        a, b = F(rng.randint(1, 40)) + F(rng.randint(0, 9), 10), rng.randint(10, 990)
        tot, u, other, ow = a + F(b, 1000), "km", "m", "metres"
        aw, bw, prog = QW(a, "km"), f"{b} <m|metres>", f"answer {vnum(a)} km + {b} m"
        ctx = pick(rng, [f"I walked {aw} and then another {bw}.", f"The route is {aw} plus {bw} of path.", f"We ran {aw}, then {bw} more.",
                         f"The road is {aw} and the driveway adds {bw}."])
        conv = tot * 1000
    elif kind == 1:
        a, b = F(rng.randint(1, 20)) + F(rng.randint(0, 9), 10), rng.randint(10, 990)
        tot, u, other, ow = a + F(b, 1000), "kg", "g", "grams"
        aw, bw, prog = QW(a, "kg"), f"{b} <g|grams>", f"answer {vnum(a)} kg + {b} g"
        ctx = pick(rng, [f"I bought {aw} of potatoes and {bw} of carrots.", f"A box of {aw} and a bag of {bw} go in the post together.",
                         f"The suitcase is {aw} and I add {an(b)} {b} g bag."])
        conv = tot * 1000
    elif kind == 2:
        a, b = rng.randint(1, 10), rng.randint(50, 950)
        tot, u, other, ow = a + F(b, 1000), "L", "mL", "mL"
        aw, bw, prog = QW(a, "L"), f"{b} <mL|millilitres>", f"answer {a} L + {b} mL"
        ctx = pick(rng, [f"I pour {aw} of water into a pot and add {bw} of stock.", f"The jug has {aw} and the bottle {bw}.",
                         f"The punch is {aw} of juice plus {bw} of soda."])
        conv = tot * 1000
    elif kind == 3:
        a, b = rng.randint(1, 20), rng.randint(1, 99)
        tot, u, other, ow = a + F(b, 100), "m", "cm", "cm"
        aw, bw, prog = QW(a, "m"), f"{b} <cm|centimetres>", f"answer {a} m + {b} cm"
        ctx = pick(rng, [f"I have a board of {aw} and another of {bw}.", f"The room is {aw} long and the alcove adds {bw}.",
                         f"The curtain rail is {aw} and the extension is {bw}."])
        conv = tot * 100
    else:
        h1, m1, m2 = rng.randint(1, 5), rng.randint(5, 55), rng.randint(5, 115)
        tot = 60 * h1 + m1 + m2
        what = pick(rng, [("film", "the second one"), ("drive", "the ferry"), ("hike up", "the walk back down"),
                          ("concert", "the support act")])
        d1 = f"<{plural(h1, 'hour')} {plural(m1, 'minute')}|{h1} h {m1} min>"
        facts = [f"the {what[0]} is {d1}", f"{what[1]} is {m2} <minutes|min>"]
        return Problem(
            ask=asks(rng, facts, "<how long are they together, in minutes|how many minutes is that in all|what's the total in minutes>",
                     "<how many minutes that is altogether|the total in minutes>", shuffle=False),
            program=f"answer {h1} h + {m1} min + {m2} min in min", expect=q(tot, "min"),
            say=[S(rng, f"<Together that's|That's|It comes to|In all that's> {tot} minutes<.| altogether.>")],
            follow=[lambda r2: Problem(ask=[fu(r2, "<And as hours and minutes?|How many hours and minutes is that?|In hours and minutes?>")],
                                       program=f"answer (hours: floor({tot} / 60), minutes: {tot} mod 60)",
                                       expect=f"(hours: {tot // 60}, minutes: {tot % 60})",
                                       say=[S(r2, f"<{PRE}|It's> {plural(tot // 60, 'hour')} {plural(tot % 60, 'minute')}.")])],
        )
    ask = [S(rng, pick(rng, [f"{ctx} <How much is that in total|What's the total|How much is that altogether|What does that add up to>?",
                             f"<What is|What's> {aw} plus {bw}?", f"Add {aw} and {bw}<.|, please.>",
                             f"How much is {aw} and {bw} together?", f"{ctx} <Can|Could> you add that up?"])) for _ in range(2)]
    return Problem(
        ask=ask, program=prog, expect=q(tot, u),
        say=[S(rng, f"<{PRE}|It comes to|Together that's|In all that's> {vnum(tot)} {u}<.| in total.| altogether.>")],
        follow=[lambda r2: Problem(ask=[fu(r2, f"<And in {ow}?|How many {ow} is that?|What's that in {ow}?|And as {ow}?>")],
                                   program=f"{prog} in {other}", expect=q(conv, other),
                                   say=[S(r2, f"<{PRE}|It's|In {ow} that's> {vnum(conv)} {ow}.")])],
    )


@family("units", 1.5)
def compare_units(rng):
    pairs = [("kg", "lb", MASS, "heavier", "lighter", 1, 120), ("km", "mi", LEN, "longer", "shorter", 1, 300),
             ("m", "ft", LEN, "longer", "shorter", 1, 100), ("L", "us_gallon", VOL, "more", "less", 1, 40),
             ("km/h", "mph", SPEED, "faster", "slower", 20, 200), ("cm", "inch", LEN, "longer", "shorter", 5, 200)]
    a, b, table, more, less, lo, hi = pick(rng, pairs)
    while True:
        x = F(rng.randint(lo, hi))
        y = F(max(1, round(x * table[a] / table[b] * F(rng.randint(70, 130), 100))))
        if x * table[a] != y * table[b]:
            break
    xw, yw = uw(x, a), uw(y, b)
    xq, yq = QW(x, a), QW(y, b)
    big, small = (xw, yw) if x * table[a] > y * table[b] else (yw, xw)
    if rng.random() < 0.5:
        prog = f'answer if {vnum(x)} {a} > {vnum(y)} {b} then "{xw}" else "{yw}"'
        sense = more if more in ("heavier", "longer", "faster") else "more"
        return Problem(
            ask=[S(rng, f"<Which is {sense}: {xq} or {yq}?|What's {sense}, {xq} or {yq}?|Is {xq} or {yq} {sense}?"
                        f"|Which one is {sense}, {xq} or {yq}?|Tell me which is {sense}: {xq} or {yq}."
                        f"|Out of {xq} and {yq}, which is {sense}?|Between {xq} and {yq}, which one is {sense}?"
                        f"|I have {xq} and {yq}. Which is {sense}?|{xq} or {yq}: which is {sense}?"
                        f"|<Can|Could> you tell me which is {sense}, {xq} or {yq}?|Which is the {sense} of the two, {xq} or {yq}?"
                        f"|Here's one: {xq} against {yq}. Which is {sense}?|I can never remember. Is {xq} {sense} than {yq}, or is it the other way round?>")
                 for _ in range(2)],
            program=prog, expect=f'"{big}"',
            say=[S(rng, f"<{cap(big)} is {sense}.|{cap(big)} is {sense} than {small}.|{cap(big)} is the {sense} one.|It's {big}.>")],
            follow=[lambda r2: _by_how_much(r2, x, a, y, b, table)],
        )
    gt = x * table[a] > y * table[b]
    word = more if more != "more" else "more than"
    wt = word if word.endswith("than") else word + " than"
    return Problem(
        ask=[S(rng, f"<Is {xq} {wt} {yq}?|Is {xq} {wt} {yq} or not?|Would you say {xq} is {wt} {yq}?|Tell me: is {xq} {wt} {yq}?"
                    f"|Is it true that {xq} is {wt} {yq}?|Am I right that {xq} is {wt} {yq}?|{xq} is {wt} {yq}, right?"
                    f"|Check this for me: is {xq} {wt} {yq}?|Would {xq} be {wt} {yq}?|My friend says {xq} is {wt} {yq}. Is that so?"
                    f"|Quick check: {xq} {wt} {yq}, yes or no?|Can you check whether {xq} is {wt} {yq}?>")
             for _ in range(2)],
        program=f"answer {vnum(x)} {a} > {vnum(y)} {b}", expect="true" if gt else "false",
        say=[S(rng, f"<Yes, {xw} is {wt} {yw}.|Yes, it is.|Yes: {xw} is {wt} {yw}.>") if gt else
             S(rng, f"<No, {xw} is {less} than {yw}.|No, it's {less}.|No: {xw} is {less} than {yw}.>")],
        follow=[lambda r2: _by_how_much(r2, x, a, y, b, table)],
    )


def _by_how_much(r2, x, a, y, b, table):
    diff = abs(x * table[a] - y * table[b]) / table[a]
    sh = dec(diff, 2)
    hi, lo = (f"{vnum(x)} {a}", f"{vnum(y)} {b}") if x * table[a] > y * table[b] else (f"{vnum(y)} {b}", f"{vnum(x)} {a}")
    return Problem(
        ask=[fu(r2, f"<By how much, in {UN[a]}?|What's the difference in {UN[a]}?|How big is the gap in {UN[a]}?|And the difference, in {UN[a]}?>")],
        program=f"answer round(({hi} - {lo}) / 1 {a}, 2)", expect=vnum(sh),
        say=[S(r2, f"<The difference is|That's a difference of|It's|The gap is> {about(diff, sh)}{uw(sh, a)}.")])


@family("units", 1)
def total_weight(rng):
    items = rng.sample([("bag of rice", "g", [500, 1000]), ("bag of flour", "kg", [1, 1.5, 2, 2.5]),
                        ("jar of honey", "g", [250, 340, 450, 500]), ("tin of tomatoes", "g", [400, 800]),
                        ("bottle of juice", "kg", [1, 1.5]), ("pack of pasta", "g", [500, 1000]),
                        ("bag of potatoes", "kg", [2, 2.5, 5]), ("box of cereal", "g", [375, 500, 750]),
                        ("bag of sugar", "kg", [1, 2]), ("tub of yoghurt", "g", [500, 1000])], 3)
    chosen = [(rng.randint(1, 4), name, u, F(str(pick(rng, sizes)))) for name, u, sizes in items]
    total = sum(n * s * MASS[u] for n, _, u, s in chosen)

    def item(n, name, u, sz):
        head, rest = name.split(" ", 1)
        heads = {"box": "boxes"}.get(head, head + "s")
        return f"{an(name)} {name} ({vnum(sz)} {u})" if n == 1 else f"{n} {heads} {rest} ({vnum(sz)} {u} each)"

    text = ", ".join(item(*c) for c in chosen[:-1])
    last = item(*chosen[-1])
    expr = " + ".join(f"{vnum(sz)} {u}" if n == 1 else f"{n} * {vnum(sz)} {u}" for n, _, u, sz in chosen)
    W = Who(pick(rng, ["I", "we"]))
    facts = [f"<{W.s} {'am' if W.s == 'I' else 'are'} carrying|{W.pos} shopping is|in {W.pos} bag there's> {text} and {last}"]
    ques = "<what's the total weight in kg|how many kilograms is that altogether|how heavy is that in kg|what does it all weigh in kilos>"
    emb = "<what the total weight is in kg|how many kilograms that is altogether>"
    lim = rng.randint(3, 12)
    return Problem(
        ask=asks(rng, facts, ques, emb),
        program=pick(rng, [f"answer {expr} in kg", f"let total = {expr}\nanswer total in kg"]), expect=q(total, "kg"),
        say=[S(rng, f"<{PRE}|It comes to|The total is|Altogether that's> {vnum(total)} kg<.| in total.| altogether.>")],
        follow=[lambda r2: Problem(
            ask=[fu(r2, f"<Will it fit in a bag rated for {lim} kg?|Can a bag that holds {lim} kg take it all?|Is that under the {lim} kg limit of my bag?>")],
            program=f"answer {expr} <= {lim} kg", expect="true" if total <= lim else "false",
            say=[S(r2, f"<Yes, it's within {lim} kg.|Yes, that's under {lim} kg.>") if total <= lim else
                 S(r2, f"<No, it's more than {lim} kg.|No, that's over {lim} kg.>")]),
            lambda r2: Problem(
            ask=[fu(r2, "<And in pounds?|What's that in pounds?|How many pounds is that?|And as pounds?>")],
            program=f"answer round(({expr}) / 1 lb, 1)", expect=vnum(dec(total / LB, 1)),
            say=[S(r2, f"{PRE_ABOUT} {vnum(dec(total / LB, 1))} pounds.")])],
    )


@family("units", 1)
def box_volume(rng):
    what = pick(rng, ["fish tank", "planter", "storage box", "water tank", "bathtub", "cool box", "sandpit", "raised bed"])
    a, b, c = (rng.randint(2, 30) * 5 for _ in range(3))
    litres = F(a * b * c, 1000)
    prog = pick(rng, [f"answer {a} cm * {b} cm * {c} cm in L", f"let volume = {a} cm * {b} cm * {c} cm\nanswer volume in L"])
    bottle = pick(rng, [F("0.5"), F("1.5"), F(2), F(5), F(10)])
    fills = -(-litres // bottle)
    W = Who(pick(rng, ["I", "we"]))
    facts = pick(rng, [[f"<a|the|{W.pos}> {what} is {a} cm by {b} cm by {c} cm"], [f"<a|the|{W.pos}> {what} measures {a} × {b} × {c} cm"],
                       [f"the {what} is {a} cm long and {b} cm wide", f"it is {c} cm deep"]])
    ques = "<how many litres does it hold|how much water fits in it, in litres|what's its volume in litres|how many litres is that>"
    emb = "<how many litres it holds|what its volume is in litres>"

    def bottles(r2):
        return Problem(
            ask=[fu(r2, f"<How many {vnum(bottle)} L bottles does it take to fill it?|And how many {vnum(bottle)}-litre jugs to fill it?"
                       f"|If I fill it with {an(vnum(bottle))} {vnum(bottle)} litre jug, how many trips?>")],
            program=f"answer ceiling({a} cm * {b} cm * {c} cm / {vnum(bottle)} L)", expect=str(fills),
            say=[S(r2, f"<It takes|That's|You need> {fills}<.| of them.| fills.>")])

    def gallons(r2):
        sh = dec(litres / GAL, 2)
        return Problem(
            ask=[fu(r2, "<What is that in US gallons?|And in US gallons?|How many US gallons is that?>")],
            program=f"answer round({a} cm * {b} cm * {c} cm / 1 us_gallon, 2)", expect=vnum(sh),
            say=[S(r2, f"{PRE_ABOUT} {vnum(sh)} US gallons.")])

    return Problem(
        ask=asks(rng, facts, ques, emb, shuffle=False),
        program=prog, expect=q(litres, "L"),
        say=[S(rng, f"<It holds|{PRE}|The volume is|It takes> {uw(litres, 'L')}<.| when full.| to the brim.| of water.>")],
        follow=[bottles, gallons],
    )


@family("units", 1.5)
def fuel_economy(rng):
    W = Who(pick(rng, ["I", "we", pick(rng, NAMES)]))
    veh = pick(rng, ["car", "van", "hatchback", "camper", "pickup"])
    r = rng.random()
    if r < 0.35:  # L/100 km to mpg
        gal, gw = pick(rng, [("us_gallon", "US gallon"), ("us_gallon", "US gallon"), ("imperial_gallon", "imperial gallon")])
        c = F(rng.randint(35, 140), 10)
        ex = 100000 * VOL[gal] / (c * LEN["mi"])
        sh = dec(ex, 1)
        facts = [f"{W.pos} {veh} uses {vnum(c)} <litres per 100 km|L/100 km|litres every 100 km>"]
        ques = f"<what is that in miles per {gw}|how many miles per {gw} is that|what's that as mpg, in {gw}s>"
        emb = f"<what that is in miles per {gw}|how many miles per {gw} that is>"

        def trip(r2):
            D = r2.randint(5, 120) * 10
            lit = F(D) * c / 100
            return Problem(
                ask=[fu(r2, f"<How much fuel is that for {D} km?|And for {an(D)} {D} km trip, how many litres?|How many litres does {D} km take?>")],
                program=f"answer {D} km / 100 km * {vnum(c)}", expect=vnum(lit),
                say=[S(r2, f"<{PRE}|It takes|It uses> {vnum(lit)} litres.")])

        return Problem(ask=asks(rng, facts, ques, emb), program=f"answer round(100 km / {vnum(c)} L / 1 mi/{gal}, 1)", expect=vnum(sh),
                       say=[S(rng, f"<{PRE_ABOUT}|That works out to about> {vnum(sh)} miles per {gw}.")],
                       follow=[trip], keep=["imperial"] if gal.startswith("imp") else ["US"])
    if r < 0.7:  # mpg to L/100 km
        gal, gw = pick(rng, [("us_gallon", "US gallon"), ("us_gallon", "US gallon"), ("imperial_gallon", "imperial gallon")])
        m = rng.randint(15, 70)
        ex = 100000 * VOL[gal] / (m * LEN["mi"])
        sh = dec(ex, 1)
        facts = [f"{W.pos} {veh} <does|gets> {m} miles per {gw}"]
        ques = "<what is that in litres per 100 km|how many litres per 100 km is that|what's that in L/100 km>"
        emb = "<what that is in litres per 100 km|how many litres per 100 km that is>"

        def better(r2):
            m2 = pick(r2, [x for x in range(15, 71) if x != m])
            ex2 = 100000 * VOL[gal] / (m2 * LEN["mi"])
            return Problem(
                ask=[fu(r2, f"<And {m2} mpg?|What about {m2} miles per {gw}?|And a car that gets {m2}?>")],
                program=f"answer round(100 km / ({m2} mi/{gal}) / 1 L, 1)", expect=vnum(dec(ex2, 1)),
                say=[S(r2, f"<That's about|About|Roughly> {vnum(dec(ex2, 1))} L/100 km.")])

        return Problem(ask=asks(rng, facts, ques, emb), program=f"answer round(100 km / ({m} mi/{gal}) / 1 L, 1)", expect=vnum(sh),
                       say=[S(rng, f"<{PRE_ABOUT}|That works out to about> {vnum(sh)} <litres per 100 km|L/100 km>.")],
                       follow=[better], keep=["imperial"] if gal.startswith("imp") else ["US"])
    k = pick(rng, [8, 10, 12, 12.5, 15, 16, 20, 25, 11, 14, 18, 22])
    ex = F(100) / F(str(k))
    if ends(ex, 2):
        prog, exp, said = f"answer 100 km / ({k} km/L)", q(ex, "L"), f"{vnum(ex)} L/100 km"
    else:
        prog, exp, said = f"answer round(100 km / ({k} km/L) / 1 L, 2)", vnum(dec(ex, 2)), f"about {vnum(dec(ex, 2))} L/100 km"
    facts = [f"{W.pos} {veh} <does|goes> {k} km <per|on a> litre"]
    ques = "<how many litres per 100 km is that|what is that in L/100 km|how much fuel does it use per 100 km>"
    emb = "<how many litres per 100 km that is|what that is in L/100 km>"

    def tank(r2):
        T = r2.randint(30, 70)
        return Problem(
            ask=[fu(r2, f"<And how far on {an(T)} {T} litre tank?|How far does {an(T)} {T} L tank go?|With {T} litres, how far can it go?>")],
            program=f"answer {T} L * {k} km/L", expect=q(F(str(k)) * T, "km"),
            say=[S(r2, f"<{PRE}|It goes|It can go> {vnum(F(str(k)) * T)} km.")])

    return Problem(ask=asks(rng, facts, ques, emb), program=prog, expect=exp,
                   say=[S(rng, f"<{PRE}|It's|It uses|That works out to> {said}.")],
                   follow=[tank])


@family("units", 1.5)
def add_durations(rng):
    case = rng.randint(0, 3)
    if case == 0:  # a triathlon
        parts = [("the swim", 0, rng.randint(15, 45), rng.randint(0, 59)), ("the bike leg", rng.randint(1, 3), rng.randint(0, 59), rng.randint(0, 59)),
                 ("the run", 0, rng.randint(35, 59), rng.randint(0, 59))]
        nm = pick(rng, NAMES)
        intro = pick(rng, ["<my triathlon splits were|in my triathlon I did these times>",
                           f"<{nm}'s triathlon splits were|at the triathlon, {nm} did these times>"])
        thing = "triathlon"
    elif case == 1:  # a playlist
        n = rng.randint(3, 5)
        parts = [(f"song {i + 1}", 0, rng.randint(2, 5), rng.randint(0, 59)) for i in range(n)]
        intro, thing = "<my playlist has|the set list is> these songs", "playlist"
    elif case == 2:  # a relay
        lab = pick(rng, ["leg", "runner"])
        parts = [(f"{lab} {i + 1}", 0, rng.randint(1, 15), rng.randint(0, 59)) for i in range(4)]
        intro, thing = "<our relay team ran these legs|the four relay legs took>", "relay"
    else:  # episodes
        n = rng.randint(2, 4)
        parts = [(f"episode {i + 1}", rng.randint(0, 1), rng.randint(0, 59), rng.randint(0, 59)) for i in range(n)]
        intro, thing = "<I watched|we watched> these episodes", "binge"
    secs = sum(h * 3600 + m * 60 + s for _, h, m, s in parts)
    if secs == 0:
        return add_durations(rng)
    words, progs = [], []
    for name, h, m, s in parts:
        w, p = hms_ask(h, m, s)
        if not w:
            w, p = "0 seconds", "0 s"
        words.append(f"{name}: {w}")
        progs.append(p)
    listing = "; ".join(words)
    line, exp = hms_prog("total", secs)
    prog = f"let total = ({' + '.join(progs)}) / 1 s\n{line}"
    body = f"{intro}: {listing}"
    ques = "<how long is that altogether|what's the total time|how long is that in total|what do they add up to>"
    emb = "<how long that is altogether|the total time>"
    ask = [S(rng, pick(rng, [f"{cap(body)}. {cap(ques)}?", f"{cap(ques)}? {cap(body)}.", f"{CANQ} {emb}? {cap(body)}.",
                             f"{cap(body)}. {PLEASE} {emb}<.|, please.>", f"<Add these up|Add up these times|Total these up>: {listing}."]))
           for _ in range(2)]

    def target(r2):
        goal = (secs // 900 + 1 + r2.randint(0, 3)) * 900
        gh, gm = divmod(goal // 60, 60)
        gw = hm_text(goal // 60)
        gp = hm_prog(goal // 60, True)
        l2, e2 = hms_prog("left", goal - secs)
        return Problem(
            ask=[fu(r2, f"<How much short of {gw} is that?|How much more to make {gw}?|How far is that from {gw}?|What's left until {gw}?>")],
            program=f"let left = ({gp} - ({' + '.join(progs)})) / 1 s\n{l2}", expect=e2,
            say=[S(r2, f"<{PRE}|It's|There's> {hms_words(goal - secs)}<| to go| short>.")])

    def average(r2):
        n = len(parts)
        # the number of parts is counted by the program, not by the writer
        times = f"let times = [{', '.join(progs)}]\n"
        if secs % n:
            av = dec(F(secs, n), 1)
            return Problem(
                ask=[fu(r2, "<What's the average per part, in seconds?|And the average in seconds?|On average, how many seconds each?>")],
                program=f"{times}answer round(mean(times) / 1 s, 1)", expect=vnum(av),
                say=[S(r2, f"{PRE_ABOUT} {vnum(av)} seconds each.")])
        l2, e2 = hms_prog("each", secs // n)
        return Problem(
            ask=[fu(r2, "<And the average for each?|What's the average per part?|How long is each on average?>")],
            program=f"{times}let each = mean(times) / 1 s\n{l2}", expect=e2,
            say=[S(r2, f"<On average,|Each averages|That's> {hms_words(secs // n)}<.| each.>")])

    return Problem(ask=ask, program=prog, expect=exp,
                   say=[S(rng, f"<<{PRE}|The total is|It comes to> {hms_words(secs)}<.| altogether.>|<Altogether it's|In all that's> {hms_words(secs)}.>")],
                   follow=[target, average])


METRIC = {"length": (["mm", "cm", "m", "km"], LEN, [("The ribbon is {x} long.", "cm", 20, 900), ("The wire is {x} long.", "m", 1, 400),
                                                  ("The screw is {x} long.", "mm", 8, 120), ("The walk is {x}.", "km", 1, 25),
                                                  ("The shelf is {x} wide.", "cm", 30, 250)]),
          "mass": (["mg", "g", "kg", "t"], MASS, [("The tablet has {x} of vitamin C.", "mg", 50, 1000), ("The parcel weighs {x}.", "g", 100, 9000),
                                                 ("The lorry carries {x} of sand.", "t", 2, 40), ("The sack of rice is {x}.", "kg", 1, 50)]),
          "volume": (["mL", "cL", "dL", "L"], VOL, [("The glass holds {x}.", "cL", 15, 50), ("The bottle is {x}.", "mL", 250, 2000),
                                                   ("The recipe needs {x} of cream.", "dL", 1, 8), ("The bucket holds {x}.", "L", 2, 20)])}


@family("units", 1.5)
def metric_chain(rng):
    kind = pick(rng, list(METRIC))
    units, table, ctxs = METRIC[kind]
    if rng.random() < 0.6:  # one conversion
        if rng.random() < 0.6:
            ctx, a, lo, hi = pick(rng, ctxs)
        else:
            ctx, a = None, pick(rng, units)
            lo, hi = 1, 999
        b = pick(rng, [u for u in units if u != a])
        x = _x(rng, lo, hi, 0.3)
        val = x * table[a] / table[b]
        xq = QW(x, a)
        ask = [conv_ask(rng, xq, UN[b], ctx.replace("{x}", xq) if ctx else None) for _ in range(2)]

        def back(r2):
            c = pick(r2, [u for u in units if u not in (a, b)])
            v2 = x * table[a] / table[c]
            return Problem(
                ask=[fu(r2, f"<And in {UN[c]}?|What's that in {UN[c]}?|How many {UN[c]} is that?|And as {UN[c]}?>")],
                program=f"answer {vnum(x)} {a} in {c}", expect=q(v2, c),
                say=[S(r2, f"<{PRE}|It's|In {many(c)} that's> {vnum(v2)} {c}.")])

        return Problem(ask=ask, program=pick(rng, [f"answer {vnum(x)} {a} in {b}", f"let amount = {vnum(x)} {a}\nanswer amount in {b}"]),
                       expect=q(val, b),
                       say=[S(rng, f"<{uw(x, a)} is|That's|It's|That comes to|In {many(b)} that's> {vnum(val)} {b}<.| exactly.>")],
                       follow=[back])
    n = rng.randint(2, 3)
    i0 = rng.randint(0, len(units) - n)
    us = units[i0:i0 + n]
    rng.shuffle(us)
    xs = [_x(rng, 1, 900 if u in ("mm", "cm", "mg", "g", "mL", "cL") else 40, 0.2) for u in us]
    b = pick(rng, units)
    tot = sum(x * table[u] for x, u in zip(xs, us)) / table[b]
    qs = [QW(x, u) for x, u in zip(xs, us)]
    listing = and_list_(qs)
    expr = " + ".join(f"{vnum(x)} {u}" for x, u in zip(xs, us))
    ask = [S(rng, f"<What is {listing} altogether, in {UN[b]}?|Add {listing}. Give the answer in {UN[b]}."
                  f"|How many {UN[b]} is {listing} put together?|In {UN[b]}, what do {listing} add up to?"
                  f"|<Can|Could> you add {listing} and give it in {UN[b]}?>") for _ in range(2)]

    def other(r2):
        c = pick(r2, [u for u in units if u != b])
        v2 = tot * table[b] / table[c]
        return Problem(
            ask=[fu(r2, f"<And in {UN[c]}?|What's that in {UN[c]}?|How many {UN[c]} is that?>")],
            program=f"answer {expr} in {c}", expect=q(v2, c),
            say=[S(r2, f"<{PRE}|It's|In {many(c)} that's> {vnum(v2)} {c}.")])

    return Problem(ask=ask, program=f"answer {expr} in {b}", expect=q(tot, b),
                   say=[S(rng, f"<{PRE}|It comes to|Altogether that's|The total is> {vnum(tot)} {b}<.| in all.>")],
                   follow=[other])


def and_list_(items) -> str:
    return items[0] if len(items) == 1 else ", ".join(items[:-1]) + " and " + items[-1]


@family("units", 1)
def square_cubic(rng):
    case = rng.randint(0, 4)
    if case == 0:
        a, b = pick(rng, [("m^2", "cm^2"), ("cm^2", "m^2"), ("km^2", "m^2"), ("cm^2", "mm^2")])
        x = {"m^2": _x(rng, 1, 40, 0.4), "cm^2": F(rng.randint(5, 900) * 10) if b != "mm^2" else _x(rng, 1, 50, 0.4),
             "km^2": _x(rng, 1, 30, 0.4)}[a]
        table = {"m^2": F(1), "cm^2": F(1, 10 ** 4), "km^2": F(10 ** 6), "mm^2": F(1, 10 ** 6)}
        ctx = (pick(rng, [None, "The lake covers {x}."]) if a == "km^2" else
               pick(rng, [None, "The stamp is {x}.", "The chip is {x}."]) if b == "mm^2" else
               pick(rng, [None, "The <rug|poster|window> is {x}.", "The <garden bed|wall|tabletop> is {x}."]))
    elif case == 1:
        a, b = pick(rng, [("cm^3", "mL"), ("cm^3", "L"), ("L", "cm^3"), ("mL", "cm^3")])
        x = {"cm^3": F(rng.randint(5, 3000)), "L": _x(rng, 1, 20, 0.4), "mL": F(rng.randint(5, 900))}[a]
        table = {"cm^3": F(1, 1000), "mL": F(1, 1000), "L": F(1)}
        ctx = pick(rng, [None, "The jar holds {x}.", "The engine is {x}.", "The syringe takes {x}."])
    elif case == 2:
        a, b = pick(rng, [("m^3", "L"), ("L", "m^3")])
        x = _x(rng, 1, 30, 0.5) if a == "m^3" else F(rng.randint(50, 9000))
        table = {"m^3": F(1000), "L": F(1)}
        ctx = pick(rng, [None, "The pool holds {x} of water.", "The skip holds {x}.", "The tank holds {x}."])
    else:  # tiles
        a1, a2 = rng.randrange(10, 61, 5), rng.randrange(10, 61, 5)
        area = F(a1 * a2, 10000)
        room = _x(rng, 2, 30, 0.3)
        tiles = -(-room // area)
        W = Who(pick(rng, ["I", "we"]))
        facts = [f"each tile is {a1} cm by {a2} cm", f"the floor is {QW(room, 'm^2')}"]
        ques = f"<how many tiles {W.do} {W.s} need|how many tiles does it take to cover it|how many whole tiles are needed>"
        emb = f"<how many tiles {W.s} need|how many tiles it takes>"

        def one(r2):
            return Problem(
                ask=[fu(r2, "<What's the area of one tile in square metres?|And how big is one tile in m²?|How many square metres is one tile?>")],
                program=f"answer {a1} cm * {a2} cm in m^2", expect=q(area, "m^2"),
                say=[S(r2, f"<One tile is|That's|Each covers> {vnum(area)} m².")])

        return Problem(ask=asks(rng, facts, ques, emb, shuffle=False),
                       program=pick(rng, [f"answer ceiling({vnum(room)} m^2 / ({a1} cm * {a2} cm))",
                                          f"let tile = {a1} cm * {a2} cm\nanswer ceiling({vnum(room)} m^2 / tile)"]),
                       expect=str(tiles),
                       say=[S(rng, f"<{cap(W.reply().s)} need|It takes|That's> {tiles} tiles<.|, before any spares.>")],
                       follow=[one])
    val = x * table[a] / table[b]
    xq = f"{vnum(x)} {QWORDS[a][1] if x != 1 else QWORDS[a][0]}"
    ask = [conv_ask(rng, xq, UN[b], ctx.replace("{x}", xq) if ctx else None) for _ in range(2)]

    def again(r2):
        y = x * pick(r2, [2, 3, 5, 10]) if r2.random() < 0.5 else x + pick(r2, [1, 2, 5, 10])
        v2 = y * table[a] / table[b]
        yq = f"{vnum(y)} {QWORDS[a][1]}"
        return Problem(
            ask=[fu(r2, f"<And {yq}?|What about {yq}?|How about {yq}?>")],
            program=f"answer {vnum(y)} {a} in {b}", expect=q(v2, b),
            say=[S(r2, f"<{PRE}|It's> {vnum(v2)} {WORDS[b][1]}.")])

    return Problem(ask=ask, program=f"answer {vnum(x)} {a} in {b}", expect=q(val, b),
                   say=[S(rng, f"<{PRE}|It's|That comes to|In {WORDS[b][1]} that's> {vnum(val)} {WORDS[b][1]}<.| exactly.>")],
                   follow=[again])


@family("units", 1)
def density(rng):
    obj = pick(rng, [("a metal block", "g", "cm^3", 250, 900), ("a stone", "g", "cm^3", 220, 320), ("a piece of wood", "g", "cm^3", 40, 90),
                     ("a bottle of oil", "kg", "L", 85, 95), ("a jar of honey", "kg", "L", 135, 145), ("a tin of paint", "kg", "L", 110, 150)])
    name, mu, vu, dlo, dhi = obj
    if mu == "g":
        d = F(rng.randint(dlo, dhi), 100)
        while True:
            V = rng.randint(10, 800)
            m = d * V
            if ends(m, 1):
                break
        du = "g/cm^3"
        dw = "g/cm³"
    else:
        d = F(rng.randint(dlo, dhi), 100)
        V = pick(rng, [F("0.5"), F(1), F("1.5"), F(2), F("2.5"), F(3), F(4), F(5)])
        m = d * V
        du = "kg/L"
        dw = "kg/L"
    Vq = f"{vnum(V)} {'<cm³|cubic centimetres>' if vu == 'cm^3' else QWORDS['L'][0 if V == 1 else 1]}"
    mq = QW(m, mu)
    case = rng.randint(0, 2)
    if case == 0:
        facts = [f"{name} <weighs|has a mass of> {mq}", f"its volume is {Vq}"]
        ques = "<what is its density|how dense is it|what's the density>"
        emb = "<what its density is|how dense it is>"
        prog, exp = f"answer {vnum(m)} {mu} / {vnum(V)} {vu}", q(d, du)
        said = f"{vnum(d)} {dw}"
    elif case == 1:
        facts = [f"{name} has a density of {vnum(d)} {dw}", f"its volume is {Vq}"]
        ques = f"<how much does it weigh|what is its mass|how heavy is it>"
        emb = "<how much it weighs|what its mass is>"
        prog, exp = f"answer {vnum(d)} {du} * {vnum(V)} {vu}", q(m, mu)
        said = f"{vnum(m)} {mu}"
    else:
        facts = [f"{name} has a density of {vnum(d)} {dw}", f"it <weighs|has a mass of> {mq}"]
        ques = "<what is its volume|how much space does it take up|how big is it in volume>"
        emb = "<what its volume is|how much space it takes up>"
        prog, exp = f"answer {vnum(m)} {mu} / ({vnum(d)} {du})", q(V, vu)
        said = f"{vnum(V)} {'cm³' if vu == 'cm^3' else 'litres'}"

    def bigger(r2):
        k = pick(r2, [2, 3, 4, 5, 10])
        return Problem(
            ask=[fu(r2, f"<And {k} of them together weigh what?|What would {k} of them weigh?|How heavy are {k} of them?>")],
            program=f"answer {k} * {vnum(d)} {du} * {vnum(V)} {vu}", expect=q(k * m, mu),
            say=[S(r2, f"<They weigh|That's|Together it's> {vnum(k * m)} {mu}.")])

    return Problem(ask=asks(rng, facts, ques, emb, shuffle=False), program=prog, expect=exp,
                   say=[S(rng, f"<It's|{PRE}|It comes to> {said}<.| exactly.| for that one.| on the dot.>")], follow=[bigger, lambda r2: Problem(
                       ask=[fu(r2, "<And the density in kg/m³?|What is the density in kg per cubic metre?|How many kg per m³ is that?>")],
                       program=f"answer {vnum(d)} {du} in kg/m^3", expect=q(d * 1000, "kg/m^3"),
                       say=[S(r2, f"{PRE} {vnum(d * 1000)} kg/m³.")])])


@family("units", 1)
def price_per_weight(rng):
    sym, code = pick(rng, _CUR)
    item, plo, phi = pick(rng, [("cheese", 8, 30), ("coffee", 12, 40), ("apples", 2, 5), ("beef mince", 7, 16), ("salmon", 15, 40),
                                ("tomatoes", 2, 6), ("nuts", 10, 30), ("grapes", 3, 9), ("chicken", 5, 14), ("rice", 2, 5), ("butter", 6, 14)])
    W = Who(pick(rng, ["I", "we"]))
    case = rng.randint(0, 2)
    kgw, lbw = "<kg|kilo|kilogram>", "<pound|lb>"
    costs = "<cost|are|sell for>" if item.endswith("s") else "<costs|is|sells for>"
    if case == 0:  # per kg to per lb
        p = F(rng.randint(plo * 100, phi * 100), 100)
        ex = p * LB
        sh = dec(ex, 2)
        facts = [f"{item} {costs} {sym}{money(p, '')} <per|a> {kgw}"]
        ques = f"<what is that per pound|how much is that a pound|what's the price per pound|what does a pound cost|how much per pound is that>"
        emb = "<what that is per pound|what a pound costs|the price per pound>"
        prog = f"answer round({vnum(p)} {code}/kg * 1 lb / 1 {code}, 2)"
        said = f"{PRE_ABOUT} {money(sh, sym)} <per pound|a pound>"
        ref = (p, "kg")
    elif case == 1:  # per lb to per kg
        p = F(rng.randint(plo * 45, phi * 45), 100)
        ex = p / LB
        sh = dec(ex, 2)
        facts = [f"{item} {costs} {sym}{money(p, '')} <per|a> {lbw}"]
        ques = "<what is that per kg|how much is that a kilo|what's the price per kilogram|what does a kilo cost|how much per kg is that>"
        emb = "<what that is per kg|what a kilo costs|the price per kilogram>"
        prog = f"answer round({vnum(p)} {code}/lb * 1 kg / 1 {code}, 2)"
        said = f"{PRE_ABOUT} {money(sh, sym)} <per kg|a kilo>"
        ref = (p, "lb")
    else:  # an amount in pounds at a price per kg
        p = F(rng.randint(plo * 100, phi * 100), 100)
        w = _x(rng, 1, 6, 0.5)
        ex = w * LB * p
        sh = dec(ex, 2)
        facts = [f"{item} {costs} {sym}{money(p, '')} <per|a> {kgw}", f"{W.s} <want|need> {vnum(w)} <pounds|lb> of it"]
        ques = f"<what will that cost|how much is that|what {W.do} {W.s} pay|what does that come to>"
        emb = f"<what that will cost|how much {W.s} pay|what that comes to>"
        prog = f"answer round({vnum(w)} lb * {vnum(p)} {code}/kg / 1 {code}, 2)"
        said = f"<That's|It comes to|It costs|You pay> {about(ex, sh)}{money(sh, sym)}"
        ref = (p, "kg")

    def amount(r2):
        p0, u0 = ref
        n = _x(r2, 1, 5, 0.5)
        while n == 1:
            n = _x(r2, 1, 5, 0.5)
        c = dec(n * p0, 2)
        un = "kg" if u0 == "kg" else "pounds"
        return Problem(
            ask=[fu(r2, f"<And what do {vnum(n)} {un} cost?|How much for {vnum(n)} {un}?|So {vnum(n)} {un} would cost what?"
                        f"|What would {vnum(n)} {un} come to?|And for {vnum(n)} {un}?>")],
            program=f"answer round({vnum(n)} * {vnum(p0)}, 2)", expect=vnum(c),
            say=[S(r2, f"<{PRE}|{vnum(n)} {un} cost> {money(c, sym)}.")])

    return Problem(ask=asks(rng, facts, ques, emb), program=prog, expect=vnum(sh),
                   say=[S(rng, f"{said}<.|, rounded to the cent.>")], follow=[amount])


@family("units", 1)
def lb_oz(rng):
    case = rng.randint(0, 3)
    W = Who(pick(rng, ["I", "we"]))
    if case == 0:  # pounds and ounces to kg or g
        lb, oz = rng.randint(4, 11), rng.randint(0, 15)
        g = (lb * 16 + oz) * LB / 16 * 1000
        to_g = rng.random() < 0.5
        ex = g if to_g else g / 1000
        sh = dec(ex, 0 if to_g else 2)
        who_ = Who(pick(rng, ["the baby", "our baby", "my niece", "my nephew", "the puppy", pick(rng, NAMES)]))
        wq = f"<{plural(lb, 'pound')} {plural(oz, 'ounce')}|{lb} lb {oz} oz>" if oz else f"<{plural(lb, 'pound')}|{lb} lb>"
        u = "g" if to_g else "kg"
        facts = [pick(rng, [f"{who_.s} weighed {wq} at birth", f"{who_.s} {who_.v('weigh')} {wq}"])]
        ques = f"<what is that in {UN[u]}|how much is that in {UN[u]}|how many {UN[u]} is that|what's that in {UN[u]}>"
        emb = f"<what that is in {UN[u]}|how many {UN[u]} that is>"
        prog = f"answer round(({lb} lb + {oz} oz) / 1 {u}{'' if to_g else ', 2'})" if oz else f"answer round({lb} lb / 1 {u}{'' if to_g else ', 2'})"
        return Problem(ask=asks(rng, facts, ques, emb), program=prog, expect=vnum(sh),
                       say=[S(rng, f"{PRE_ABOUT} {vnum(sh)} {u}<.| on the scale.>")],
                       follow=[lambda r2: Problem(
                           ask=[fu(r2, "<And in ounces only?|How many ounces is that in all?|What is that in ounces?|And as ounces?>")],
                           program=f"answer {lb} lb + {oz} oz in oz" if oz else f"answer {lb} lb in oz", expect=q(lb * 16 + oz, "oz"),
                           say=[S(r2, f"{PRE} {lb * 16 + oz} ounces.")])])
    if case == 1:  # kg to pounds and ounces
        kg = F(rng.randint(20, 120), 10) if rng.random() < 0.7 else F(rng.randint(2000, 6000), 1000)
        ozs = kg / (LB / 16)
        lb = floor(ozs / 16)
        oz = dec(ozs - 16 * lb, 1)
        if oz == 16:
            return lb_oz(rng)
        who_ = Who(pick(rng, ["the baby", "our baby", "my niece", "the puppy", "the parcel", pick(rng, NAMES)]))
        facts = [f"{who_.s} {who_.v('weigh')} {QW(kg, 'kg')}"]
        ques = "<what is that in pounds and ounces|how much is that in pounds and ounces|what's that in lb and oz>"
        emb = "<what that is in pounds and ounces|how much that is in pounds and ounces>"
        return Problem(ask=asks(rng, facts, ques, emb),
                       program=f"let ounces = {vnum(kg)} kg / 1 oz\nanswer (pounds: floor(ounces / 16), ounces: round(ounces mod 16, 1))",
                       expect=f"(pounds: {lb}, ounces: {vnum(oz)})",
                       say=[S(rng, f"{PRE} {plural(lb, 'pound')} {plural(oz, 'ounce')}<.|, near enough.>")])
    if case == 2:  # ounces to grams
        oz = pick(rng, [F(x) for x in (1, 2, 3, 4, 5, 6, 8, 10, 12, 16)] + [F("0.5"), F("1.5"), F("2.5")])
        item = pick(rng, ["butter", "flour", "sugar", "chocolate", "cheese", "oats", "ground almonds"])
        ex = oz * LB / 16 * 1000
        sh = dec(ex, 0)
        oq = QW(oz, "oz")
        facts = [pick(rng, [f"the recipe <says|calls for> {oq} of {item}", f"{W.s} need {oq} of {item}"])]
        ques = "<how many grams is that|what is that in grams|how much is that in grams|what's that in g>"
        emb = "<how many grams that is|what that is in grams>"
        return Problem(ask=asks(rng, facts, ques, emb), program=f"answer round({vnum(oz)} oz / 1 g)", expect=vnum(sh),
                       say=[S(rng, f"{PRE_ABOUT} {vnum(sh)} g<.| of {item}.>")],
                       follow=[lambda r2: (lambda k: Problem(
                           ask=[fu(r2, f"<And if I make {k} batches?|What about {k} times that?|And for {k} times the recipe?|How much for {k} batches?>")],
                           program=f"answer round({k} * {vnum(oz)} oz / 1 g)", expect=vnum(dec(k * ex, 0)),
                           say=[S(r2, f"{PRE_ABOUT} {vnum(dec(k * ex, 0))} g.")]))(pick(r2, [2, 3, 4]))])
    g = rng.randrange(25, 1001, 25)
    ex = F(g, 1000) / (LB / 16)
    sh = dec(ex, 1)
    item = pick(rng, ["pasta", "rice", "butter", "cheese", "coffee", "flour"])
    facts = pick(rng, [[f"the packet of {item} is {g} <g|grams>"], [f"{W.s} have {g} <g|grams> of {item}", "the recipe is in ounces"]])
    ques = "<how many ounces is that|what is that in ounces|how much is that in oz|what's that in ounces>"
    emb = "<how many ounces that is|what that is in ounces>"
    return Problem(ask=asks(rng, facts, ques, emb), program=f"answer round({g} g / 1 oz, 1)", expect=vnum(sh),
                   say=[S(rng, f"{PRE_ABOUT} {vnum(sh)} ounces.")],
                   follow=[lambda r2: (lambda g2: Problem(
                       ask=[fu(r2, f"<And {g2} g?|What about {g2} grams?|How about {g2} g?>")],
                       program=f"answer round({g2} g / 1 oz, 1)", expect=vnum(dec(F(g2, 1000) / (LB / 16), 1)),
                       say=[S(r2, f"{PRE_ABOUT} {vnum(dec(F(g2, 1000) / (LB / 16), 1))} ounces.")]))(pick(r2, [x for x in range(25, 1001, 25) if x != g]))])


# --- END ---

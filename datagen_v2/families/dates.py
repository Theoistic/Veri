"""Dates, times of day and durations: days between dates, weekdays, ages, schedules, time zones, cooking, timesheets,
races and parking.

Every question states its own dates and times: the programs never read the clock. Dates are written the ways people
write them (`fd`); a day/month form such as "3/3/2027" only when day and month are equal. Times are written as "8:30",
"08:30", "8.30 pm" or "half past 8 in the evening" (`ft`); a 12-hour form always says which half of the day.
"""

from __future__ import annotations

import calendar
import datetime as dt
from fractions import Fraction

from core import MONTHS, WEEKDAYS, Problem, an, and_list, family, money, ordinal, people, pick, plural, say_date, \
    say_time, vnum
from core import spin as _spin

D = dt.date
KIND = "dates_times"

# ------------------------------------------------------------------------------------------------- helpers


def spin(rng, text: str) -> str:
    """core's spin, with the whole text one set of alternatives: "a|b|c" is one of a, b, c."""
    return _spin(rng, f"<{text}>")


def cap(text: str) -> str:
    if text.startswith("<"):  # a text that opens with alternatives: each of them gets its capital
        depth, start, parts = 0, 1, []
        for i, ch in enumerate(text):
            if ch == "<":
                depth += 1
            elif ch == ">":
                depth -= 1
                if depth == 0:
                    parts.append(text[start:i])
                    return "<" + "|".join(cap(p) for p in parts) + ">" + text[i + 1:]
            elif ch == "|" and depth == 1:
                parts.append(text[start:i])
                start = i + 1
        return text
    return text[:1].upper() + text[1:]


def rand_date(rng, lo: int = 1950, hi: int = 2060, maxday: int = 31) -> D:
    y, m = rng.randint(lo, hi), rng.randint(1, 12)
    d = rng.randint(1, min(maxday, calendar.monthrange(y, m)[1]))
    if (m, d) == (2, 29):
        d = 28
    return D(y, m, d)


def vd(d: D) -> str:
    """A date as Veri writes and prints it."""
    return f"date({d.year}, {d.month}, {d.day})"


def vt(h: int, m: int) -> str:
    return f"time({h}, {m})"


def wd(d: D) -> str:
    """Veri's weekday name."""
    return WEEKDAYS[d.weekday()]


def Wd(d: D) -> str:
    return wd(d).capitalize()


def us(d: D) -> str:
    return f"{MONTHS[d.month - 1]} {d.day}, {d.year}"


def anniversary(born: D, year: int) -> D:
    """`born + k years` landing in `year`, as Veri adds years: 29 February is 28 February in a common year."""
    return D(year, born.month, min(born.day, calendar.monthrange(year, born.month)[1]))


def years_between(born: D, on: D) -> int:
    """Veri's `years_between(born, on)` for on >= born: the largest k with born + k years <= on."""
    return on.year - born.year - (on < anniversary(born, on.year))


def add_months(d: D, n: int) -> D:
    y, m = divmod(d.month - 1 + n, 12)
    y += d.year
    return D(y, m + 1, min(d.day, calendar.monthrange(y, m + 1)[1]))


def hm(minutes: int) -> str:
    """"2 hours and 30 minutes" for a reply."""
    h, m = divmod(minutes, 60)
    if h and m:
        return f"{plural(h, 'hour')} and {plural(m, 'minute')}"
    return plural(h, "hour") if h else plural(m, "minute")


def hm_record(minutes: int) -> str:
    h, m = divmod(minutes, 60)
    return f"(hours: {h}, minutes: {m} min)"


def hm_prog(expr: str, name: str = "length") -> str:
    return f"let {name} = {expr}\nanswer (hours: floor({name} / 1 h), minutes: {name} mod 1 h in min)"


def tod(rng, lo: int = 0, hi: int = 23, step: int = 5) -> tuple[int, int]:
    return rng.randint(lo, hi), rng.choice(range(0, 60, step))


def plus_min(h: int, m: int, mins: int) -> tuple[int, int]:
    t = (h * 60 + m + mins) % 1440
    return divmod(t, 60)


DSTYLES = ("dmy", "dmy", "mdy", "mdy", "ody", "mody", "dmy3", "mdy3", "iso", "the", "the")


def dstyle(rng) -> str:
    """One way of writing dates, for a question that writes several."""
    return rng.choice(DSTYLES)


def fd(rng, d: D, lead: bool = False, style: str | None = None) -> str:
    """One date in one of the ways people write it. `lead`: it may open a sentence, so no "the 3rd of ..."."""
    st = style or rng.choice(DSTYLES + (("slash",) if d.day == d.month else ()))
    if st == "the" and lead:
        st = "ody"
    day, mon, y = d.day, MONTHS[d.month - 1], d.year
    return {"dmy": f"{day} {mon} {y}", "mdy": f"{mon} {day}, {y}", "ody": f"{ordinal(day)} {mon} {y}",
            "mody": f"{mon} {ordinal(day)}, {y}", "dmy3": f"{day} {mon[:3]} {y}", "mdy3": f"{mon[:3]} {day}, {y}",
            "iso": d.isoformat(), "the": f"the {ordinal(day)} of {mon} {y}", "slash": f"{day}/{d.month}/{y}"}[st]


def fdm(rng, d: D) -> str:
    """A day and a month without the year: "14 June", "June 14th"."""
    day, mon = d.day, MONTHS[d.month - 1]
    return rng.choice([f"{day} {mon}", f"{mon} {day}", f"{ordinal(day)} {mon}", f"{mon} {ordinal(day)}",
                       f"the {ordinal(day)} of {mon}"])


def fmon(rng, y: int, m: int) -> str:
    return rng.choice([f"{MONTHS[m - 1]} {y}", f"{MONTHS[m - 1]} {y}", f"{MONTHS[m - 1][:3]} {y}"])


RSTYLES = ("dmy", "dmy", "mdy", "ody", "the")


def rd(rng, d: D, wk: bool = False, style: str | None = None) -> str:
    """A date in a reply; `wk` lets it carry its weekday."""
    st = style or rng.choice(RSTYLES)
    out = fd(rng, d, style=st)
    if wk and rng.random() < 0.5 and st != "the":
        out = f"{Wd(d)}, {out}" if st == "mdy" else f"{Wd(d)} {out}"
    return out


def twelve(h: int, m: int) -> str:
    return f"{h % 12 or 12}:{m:02d} {'am' if h < 12 else 'pm'}"


def part_of_day(h: int) -> str:
    return ("in the morning" if h < 5 else "at night" if h >= 22 else "in the morning" if h < 12 else "in the afternoon" if h < 18
            else "in the evening")


TSTYLES = ("24", "24", "24", "pad", "ampm", "ampm", "dot", "words")


def tstyle(rng) -> str:
    """One way of writing times, for a question that writes several."""
    return rng.choice(TSTYLES)


def ft(rng, h: int, m: int, twelve_ok: bool = True, style: str | None = None) -> str:
    """A time of day as people write it; a 12-hour form always says am, pm or the part of the day."""
    st = style or rng.choice(TSTYLES)
    if st in ("ampm", "dot", "words") and (not twelve_ok or h == 0):
        st = "24"
    hh, ap = h % 12 or 12, "am" if h < 12 else "pm"
    if st == "words" and h != 12:
        if m == 30:
            return f"half past {hh} {part_of_day(h)}"
        if m == 15:
            return f"quarter past {hh} {part_of_day(h)}"
        if m == 0:
            return f"{hh} o'clock {part_of_day(h)}"
        if m == 45 and hh != 11 and h != 23:
            return f"quarter to {hh + 1} {part_of_day(h + 1)}"
    if st in ("words", "ampm"):
        return f"{hh}:{m:02d} {ap}" if m else rng.choice([f"{hh} {ap}", f"{hh}:00 {ap}"])
    if st == "dot":
        return f"{hh}.{m:02d} {ap}" if m else f"{hh} {ap}"
    return f"{h:02d}:{m:02d}" if st == "pad" else f"{h}:{m:02d}"


def ftv(rng, h: int, m: int) -> tuple[str, str]:
    """(a time of day as a follow-up writes it, the Veri for it): an afternoon time said on the 12-hour clock is
    written `time(2 + 12, 30)`, so the program does the conversion."""
    st = rng.choice(("24", "24", "pad", "ampm", "ampm"))
    text = ft(rng, h, m, style=st)
    if h > 12 and st == "ampm":
        return text, f"time({h - 12} + 12, {m})"
    return text, vt(h, m)


def rt(rng, h: int, m: int) -> str:
    """A time in a reply: as Veri prints it, or in the 12-hour form when its hour is the one Veri printed (1 to 12)."""
    return rng.choice([say_time(h, m), say_time(h, m), f"{h:02d}:{m:02d}", twelve(h, m) if 1 <= h <= 12 else say_time(h, m)])


def fdur(rng, minutes: int) -> tuple[str, str]:
    """(a duration as a person says it, the Veri for it)."""
    h, m = divmod(minutes, 60)
    if h == 0:
        return rng.choice([(f"{m} minutes", f"{m} min"), (f"{m} min", f"{m} min")])
    if m == 0:
        opts = [(plural(h, "hour"), f"{h} h"), (f"{h} h", f"{h} h")]
        if minutes <= 180:
            opts.append((f"{minutes} minutes", f"{minutes} min"))
        return rng.choice(opts)
    v = f"{h} h + {m} min"
    opts = [(f"{plural(h, 'hour')} and {plural(m, 'minute')}", v), (f"{plural(h, 'hour')} {plural(m, 'minute')}", v),
            (f"{h} h {m} min", v), (f"{plural(h, 'hour')} and {plural(m, 'minute')}", v)]
    if minutes < 180:
        opts.append((f"{minutes} minutes", f"{minutes} min"))
    return rng.choice(opts)


def paren(q: str) -> str:
    return f"({q})" if "+" in q else q


QWORDS = ("What", "Which", "How", "When", "Is", "Was", "Does", "Do", "Can", "Could", "Where", "Who", "Why", "Plus",
          "Same", "List", "Going", "With", "If", "Starting", "Counting", "Now", "Did", "Are", "In", "At", "For", "By")


def ask_q(rng, direct: str, emb: str) -> str:
    """A question asked straight, or as a request around its embedded form ("what date it is ...")."""
    if emb.split(" ")[0] in QWORDS + ("Whether", "On", "Who"):
        emb = emb[0].lower() + emb[1:]
    return _spin(rng, f"<{direct}|{direct}|{direct}|Can you tell me {emb}?|Could you work out {emb}?|"
                     f"Do you know {emb}?|I'd like to know {emb}.|I need to know {emb}.|Please work out {emb}.|"
                     f"Help me figure out {emb}.|Any idea {emb}?|I'm wondering {emb}.|I wonder {emb}.>")


def fask(rng, text: str) -> str:
    """A follow-up question, spun, sometimes opened with "And", "So", "OK," and the like."""
    q = spin(rng, text)
    if q.split(" ")[0].rstrip(",") in ("And", "So", "OK", "Now", "Then", "Also", "Right"):
        return q
    p = rng.choice(["", "", "", "And ", "So ", "OK, ", "Now ", "Then ", "Also, ", "Right, ", "One more: "])
    if p.strip(" ,:").lower() in q.lower().replace(",", " ").replace("?", " ").split():
        p = ""
    if p and q.split(" ")[0] in QWORDS:
        q = q[0].lower() + q[1:]
    elif p:
        p = ""
    return p + q


def says_d(rng, c: str, *extra: str) -> str:
    """A reply that gives a date."""
    C = c[:1].upper() + c[1:]
    return cap(rng.choice([f"It's {c}.", f"That's {c}.", f"It is {c}.", f"{C}.", f"So it's {c}.", f"The date is {c}.",
                       f"That would be {c}.", f"You land on {c}.", f"Then it's {c}.", f"It falls on {c}.",
                       f"That takes you to {c}.", f"On {c}.", *extra]))


def says_v(rng, c: str, *extra: str) -> str:
    """A reply that gives an amount or a length of time."""
    C = c[:1].upper() + c[1:]
    return cap(rng.choice([f"It's {c}.", f"That's {c}.", f"It is {c}.", f"{C}.", f"So it's {c}.", f"In all, {c}.",
                       f"It comes to {c}.", f"That would be {c}.", f"That makes {c}.", f"{C} in total.",
                       f"The answer is {c}.", *extra]))


def says_n(rng, c: str, *extra: str) -> str:
    """A reply that gives a count."""
    C = c[:1].upper() + c[1:]
    return cap(rng.choice([f"There are {c}.", f"That's {c}.", f"I count {c}.", f"{C} in all.", f"In total, {c}.",
                       f"So {c}.", f"{C}.", f"The answer is {c}.", f"It comes to {c}.", f"There are {c} in all.",
                       *extra]))


def says_t(rng, t: str, *extra: str) -> str:
    """A reply that gives a time of day."""
    return cap(rng.choice([f"At {t}.", f"It's {t}.", f"That's {t}.", f"So at {t}.", f"The time is {t}.",
                       f"{t}.", f"That's at {t}.", f"Then it's {t}.", f"It is {t}.",
                       f"That would be {t}.", f"At {t}, then.", f"The answer is {t}.",
                       *extra]))


def be(d: D) -> str:
    return "was" if d.year < 2020 else "will be" if d.year > 2030 else "is"


def ask_wd(rng, what: str = "that") -> str:
    return fask(rng, f"<What day of the week is {what}?|Which weekday is {what}?|What weekday is {what}?|"
                     f"Which day of the week does {what} fall on?|What weekday does {what} land on?|"
                     f"And the weekday?|And which day of the week is {what}?|Do you know what weekday {what} is?|"
                     f"Can you tell me which day of the week {what} is?|What day of the week would {what} be?|"
                     f"Is {what} a weekday or a weekend? Which day exactly?>")


def say_wd(rng, d: D, named: bool = True) -> str:
    W = Wd(d)
    alts = [f"It's {an(W)} {W}.", f"That's {an(W)} {W}.", f"{an(W).capitalize()} {W}.", f"{W}.", f"It falls on {an(W)} {W}.", f"It lands on {an(W)} {W}."]
    if named:
        alts += [f"{rd(rng, d)} {be(d)} {an(W)} {W}.", f"{rd(rng, d)} falls on {an(W)} {W}."]
    if d.weekday() >= 5:
        alts.append(f"It's {an(W)} {W}, so a weekend day.")
    else:
        alts.append(f"It's {an(W)} {W}, a weekday.")
    return cap(rng.choice(alts))


def wd_follow(d: D, what: str = "that", follow=()):
    """A follow-up: the weekday of a date the conversation just reached."""
    def f(r2):
        return Problem(ask=ask_wd(r2, pick(r2, [what, "it"]) if what == "that" else what), program=f"answer weekday({vd(d)})", expect=wd(d),
                       say=say_wd(r2, d), follow=list(follow))
    return f


def weeks_follow(gap: int, prog_gap: str):
    """A follow-up: a number of days in weeks and days."""
    w, r = divmod(gap, 7)

    def f(r2):
        rest = f" and {plural(r, 'day')}" if r else ""
        return Problem(
            ask=fask(r2, "<How many weeks and days is that?|And in weeks and days?|What is that in weeks and days?|"
                         "Can you put that in weeks and days?|How many whole weeks is that, and how many days over?|"
                         "And if I count in weeks?|So how many weeks is that?>"),
            program=f"let gap = {prog_gap}\nanswer (weeks: floor(gap / 7 days), days: gap mod 7 days)",
            expect=f"(weeks: {w}, days: {r} days)",
            say=spin(r2, f"<That's|It's|That comes to|That makes> {plural(w, 'week')}{rest}.|"
                         f"{plural(w, 'week')}{rest}.|{plural(w, 'whole week')}{rest}."))
    return f


EVENTS = ["the wedding", "the exam", "the concert", "our holiday", "the conference", "the move", "the marathon",
          "the party", "the product launch", "graduation", "the festival", "the trip to Rome", "the job interview",
          "the school play", "the tax deadline", "the reunion", "the match", "the opening night", "the race"]
STARTS = ["I signed the contract", "the project started", "I planted the seeds", "my visa was issued",
          "the loan began", "I started the course", "we moved in", "the warranty started", "my lease began",
          "I joined the gym", "the parcel was sent", "the trial began"]
DUE = ["The invoice", "The library book", "The next payment", "The follow-up visit", "My essay", "The report",
       "The deposit", "The first instalment"]
DAYNAMES = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]

# ------------------------------------------------------------------------------------------------- date arithmetic


@family(KIND, 3)
def date_after_days(rng):
    start = rand_date(rng, 1950, 2058)
    by_weeks = rng.random() < 0.3
    n = rng.randint(2, 20) if by_weeks else pick(rng, [rng.randint(2, 120), rng.randint(100, 1000), 30, 45, 60, 90, 100])
    days = 7 * n if by_weeks else n
    end = start + dt.timedelta(days)
    N = plural(n, "week" if by_weeks else "day")
    S = fd(rng, start)
    what = pick(rng, STARTS)
    due = pick(rng, DUE)
    asks = [
        ask_q(rng, spin(rng, f"<What date is|What's the date|Which date is|Which date comes> {N} <after|from> {S}?"),
              spin(rng, f"<what date is|what the date is|which date comes|which date it is> {N} <after|from> {S}")),
        spin(rng, f"{what} on {S}. ") + " " + ask_q(rng, spin(rng, f"What date is it {N} <later|after that|on>?"),
                                               spin(rng, f"what date it is {N} <later|after that|on>")),
        spin(rng, f"If {what} on {S}, <what|which> date is it {N} <later|after that>?"),
        spin(rng, f"<Counting|Starting> from {S}, <what date do I reach|which date do I land on|where do I end up> "
                  f"<after|if I go forward> {N}?"),
        spin(rng, f"<Add|Please add> {N} to {S}<. What date is that?|. Which date do I get?|, and tell me the date.>"),
        spin(rng, f"{due} is due {N} after {S}. <When is that|What's the due date|On which date is it due|"
                  f"What date is that>?"),
        spin(rng, f"{N} after {fd(rng, start, True)}: <what date is that|which date is it|what's the date>?"),
        spin(rng, f"I need the date {N} after {S}<.|, please.| for a form.>"),
    ]
    E = rd(rng, end, wk=rng.random() < 0.3)
    prog = pick(rng, [f"answer {vd(start)} + {N}", f"let start = {vd(start)}\nanswer start + {N}"])

    def other(r2):
        n2 = pick(r2, [k for k in range(2, 400) if k != n])
        e2 = start + dt.timedelta(n2)
        return Problem(
            ask=fask(r2, f"<And|What about|How about> {n2} days<?| instead?| after {fd(r2, start)}?>|"
                         f"And if it were {n2} days?|Same start, but {n2} days?"),
            program=f"answer {vd(start)} + {n2} days", expect=vd(e2),
            say=spin(r2, f"<{n2} days after {rd(r2, start)} is|That would be|Then it's|That gives> {rd(r2, e2)}."),
            follow=[wd_follow(e2)])

    def before(r2):
        e2 = start - dt.timedelta(days)
        return Problem(
            ask=fask(r2, f"<And|What about> {N} before {fd(r2, start)}?|Which date is {N} before {fd(r2, start)}?|"
                         f"And if I go back {N} instead?|Now the other way: {N} earlier?"),
            program=f"answer {vd(start)} - {N}", expect=vd(e2),
            say=spin(r2, f"<{N} before is|Going back gives|That's|Then it's> {rd(r2, e2)}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=vd(end),
        say=spin(rng, f"<{N} after {rd(rng, start)} is {E}.|It's {E}.|That's {E}.|That comes to {E}.|"
                      f"You land on {E}.|The date is {E}.|{E}.|It falls on {E}.|That takes you to {E}.>"),
        follow=[wd_follow(end), other, before] if not by_weeks else [wd_follow(end), before],
    )


@family(KIND, 2)
def date_after_months(rng):
    start = rand_date(rng, 1950, 2055, maxday=28)
    n = rng.randint(1, 30)
    end = add_months(start, n)
    mo = plural(n, "month")
    S = fd(rng, start)
    thing = pick(rng, ["the subscription", "my phone plan", "the membership", "the insurance", "the trial",
                       "the magazine order", "the software licence"])
    asks = [
        ask_q(rng, spin(rng, f"<What date is|Which date is|What's the date> {mo} <after|from> {S}?"),
              spin(rng, f"<what date is|which date is|what the date is> {mo} <after|from> {S}")),
        spin(rng, f"{thing} started on {S} and renews {mo} later. <On what date does it renew|When does it renew|"
                  f"What's the renewal date>?"),
        spin(rng, f"If I add {mo} to {S}, <what date do I get|which date is that|where do I land>?"),
        spin(rng, f"My last check-up was on {S} and the next one is {mo} later. <When is it|What date is that|"
                  f"Which date should I book>?"),
        spin(rng, f"{mo} from {S}: <what date is that|which date is it>?"),
        spin(rng, f"<Please work out the date {mo} after {S}.|Can you give me the date {mo} after {S}?>"),
        spin(rng, f"The first repayment is due {mo} after {S}. <What date is that|When is it due>?"),
    ]
    prog = pick(rng, [f"answer {vd(start)} + {mo}", f"let start = {vd(start)}\nanswer start + {mo}"])

    def years(r2):
        k = r2.randint(1, 10)
        e2 = D(start.year + k, start.month, start.day)
        Y = plural(k, "year")
        return Problem(
            ask=fask(r2, f"<And|What about> {Y} after {fd(r2, start)}?|And if it were {Y} instead?|"
                         f"How about {Y} from the same start?"),
            program=f"answer {vd(start)} + {Y}", expect=vd(e2),
            say=spin(r2, f"<That's|Then it's|That would be> {rd(r2, e2)}.|{Y} after {rd(r2, start)} is {rd(r2, e2)}."),
            follow=[wd_follow(e2)])

    def before(r2):
        e2 = add_months(start, -n)
        return Problem(
            ask=fask(r2, f"<And|What about> {mo} before {fd(r2, start)}?|And going back {mo} instead?|"
                         f"Which date is {mo} earlier?"),
            program=f"answer {vd(start)} - {mo}", expect=vd(e2),
            say=spin(r2, f"<That's|Going back gives|It's> {rd(r2, e2)}.|{mo} before is {rd(r2, e2)}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=vd(end),
        say=spin(rng, f"<{mo} after {rd(rng, start)} is|That's|It's|The date is|You get|It comes to> "
                      f"{rd(rng, end, wk=rng.random() < 0.3)}.|{rd(rng, end)}."),
        follow=[years, wd_follow(end), before],
    )


@family(KIND, 3)
def days_between(rng):
    a = rand_date(rng, 1950, 2058)
    b = a + dt.timedelta(rng.randint(3, 1500))
    if b.year > 2060:
        b = a + dt.timedelta(rng.randint(3, 300))
    gap = (b - a).days
    st = dstyle(rng)
    A, B = fd(rng, a, style=st), fd(rng, b, style=st)
    ev = pick(rng, EVENTS)
    who = people(rng, 1)[0]
    asks = [
        ask_q(rng, spin(rng, f"How many days <are there|is it> from {A} to {B}?"),
              spin(rng, f"how many days <there are|it is> from {A} to {B}")),
        ask_q(rng, spin(rng, f"How many days apart are {A} and {B}?"),
              spin(rng, f"how many days apart {A} and {B} are")),
        spin(rng, f"Counting from {A}, how many days <is it|are there> until {ev} on {B}?"),
        spin(rng, f"{who} <started|began> on {A} and <finished|stopped> on {B}. How many days <was that|is that|"
                  f"passed>?"),
        spin(rng, f"How many days <after|later than> {A} is {B}?"),
        spin(rng, f"<The gap between|The number of days between> {A} and {B}<, please.|: how many days?|?>"),
        spin(rng, f"If one date is {A} and the other is {B}, how many days <lie|are> between them?"),
        spin(rng, f"{ev} is on {B}. How many days is that after {A}?"),
    ]
    prog = pick(rng, [f"answer {vd(b)} - {vd(a)}", f"let start = {vd(a)}\nlet finish = {vd(b)}\nanswer finish - start"])
    rst = rng.choice(RSTYLES)

    def first_wd(r2):
        return Problem(ask=fask(r2, f"<And what weekday was|Which day of the week is|What weekday is> "
                                    f"{fd(r2, a)}?"),
                       program=f"answer weekday({vd(a)})", expect=wd(a), say=say_wd(r2, a))

    def wd_b(r2):
        return Problem(ask=fask(r2, f"<What weekday is|And which day of the week is|Which weekday is> {fd(r2, b)}?|"
                                    f"And {fd(r2, b)}, what day of the week is that?"),
                       program=f"answer weekday({vd(b)})", expect=wd(b), say=say_wd(r2, b), follow=[first_wd])

    return Problem(
        ask=pick(rng, asks), program=prog, expect=f"{gap} days",
        say=spin(rng, f"<There are|It's|That's|I count> {plural(gap, 'day')}<.| between them.| in all.>|"
                      f"{plural(gap, 'day')}.|From {rd(rng, a, style=rst)} to {rd(rng, b, style=rst)} is {plural(gap, 'day')}."),
        follow=[weeks_follow(gap, f"{vd(b)} - {vd(a)}"), wd_b],
    )


@family(KIND, 2)
def days_until_event(rng):
    today = rand_date(rng, 1990, 2058)
    ev = pick(rng, EVENTS)
    day = today + dt.timedelta(rng.randint(2, 400))
    gap = (day - today).days
    st = dstyle(rng)
    T, E = fd(rng, today, style=st), fd(rng, day, style=st)
    asks = [
        spin(rng, f"Today is {T}. ") + " " + ask_q(rng, f"How many days until {ev} on {E}?",
                                             f"how many days are left until {ev} on {E}"),
        spin(rng, f"{ev} is on {E} and it's {T} today. How many days <away is it|to go|do we have left>?"),
        spin(rng, f"How many days <are left|remain> until {ev} on {E}, if today is {T}?"),
        spin(rng, f"We're on {T}. {cap(ev)} falls on {E}. How long is that<, in days|> from now<?|, in days?>"),
        spin(rng, f"<If|Given that> today is {T}, how many days <do I have|are there> before {ev} on {E}?"),
        spin(rng, f"Countdown <time|question>: it's {T} and {ev} is {E}. How many days to go?"),
        spin(rng, f"{ev} is on {E}. How many days away is that from today, {T}?"),
    ]
    prog = pick(rng, [f"let today = {vd(today)}\nlet event = {vd(day)}\nanswer event - today",
                      f"answer {vd(day)} - {vd(today)}"])
    Ev = cap(ev)
    return Problem(
        ask=pick(rng, asks), program=prog, expect=f"{gap} days",
        say=spin(rng, f"{Ev} is {plural(gap, 'day')} away.|There are {plural(gap, 'day')} to go.|"
                      f"{plural(gap, 'day')} until {ev}.|<You have|We have|That leaves> {plural(gap, 'day')}.|"
                      f"<It's|That's> {plural(gap, 'day')} from {rd(rng, today)}."),
        follow=[wd_follow(day, "that"), weeks_follow(gap, f"{vd(day)} - {vd(today)}")],
        clarify=(spin(rng, f"How many days <until|are left until> {ev} on {E}?"),
                 spin(rng, "<What's today's date?|What is the date today?|What date is it today?>"),
                 spin(rng, f"<It's|Today is> {T}<.|>")),
    )


@family(KIND, 3)
def weekday_of_date(rng):
    d = rand_date(rng)
    S = fd(rng, d)
    who = people(rng, 1)[0]
    occ = pick(rng, [f"{who} was born on", "We got married on", "The shop opened on", "My grandmother was born on",
                     "The bridge opened on", f"{who}'s exam is on", "The festival starts on", "The treaty was signed on"])
    is_ = be(d)
    asks = [
        ask_q(rng, spin(rng, f"<What day of the week|Which weekday> {is_} {S}?"),
              spin(rng, f"<what day of the week|which weekday> {S} {is_}")),
        spin(rng, f"{occ} {S}. <What day of the week was that|Which weekday was it|What weekday is that>?"),
        spin(rng, f"{fd(rng, d, True)}: <what day of the week is that|which weekday is it>?"),
        spin(rng, f"On which day of the week <does|did> {S} fall?"),
        spin(rng, f"<Was|Is> {S} a weekday or a weekend day? <Which day was it exactly?|Tell me which day.>"),
        spin(rng, f"I'm filling in a form and need the weekday for {S}<.|. Which is it?>"),
    ]
    prog = pick(rng, [f"answer weekday({vd(d)})", f"let d = {vd(d)}\nanswer weekday(d)"])

    def later(r2):
        k = r2.randint(1, 30)
        if (d.month, d.day) == (2, 29):
            k = 4
        d2 = D(d.year + k, d.month, d.day)
        return Problem(
            ask=fask(r2, f"<And|What about> the same date in {d.year + k}?|And {fd(r2, d2)}?|"
                         f"Which weekday is it in {d.year + k}?"),
            program=f"answer weekday({vd(d2)})", expect=wd(d2), say=say_wd(r2, d2))

    def plus(r2):
        n = r2.randint(10, 500)
        d2 = d + dt.timedelta(n)
        return Problem(
            ask=fask(r2, f"<And what weekday is|Which day of the week is|What weekday is> {n} days <later|after that>?|"
                         f"And {n} days after {fd(r2, d)}?"),
            program=f"answer weekday({vd(d)} + {n} days)", expect=wd(d2),
            say=spin(r2, f"<{n} days later it's|It's|That's|It lands on> {an(Wd(d2))} {Wd(d2)}.|{Wd(d2)}."),
            follow=[lambda r3: Problem(ask=fask(r3, "<And what date is that?|Which date is that, then?|"
                                                    "And the date itself?>"),
                                       program=f"answer {vd(d)} + {n} days", expect=vd(d2),
                                       say=spin(r3, f"<It's|That's|The date is> {rd(r3, d2)}."))])

    return Problem(
        ask=pick(rng, asks), program=prog, expect=wd(d),
        say=say_wd(rng, d),
        follow=[later, plus],
    )


@family(KIND, 2)
def leap_year(rng):
    y = pick(rng, [rng.randint(1900, 2100), rng.randint(1582, 2999), 4 * rng.randint(400, 600),
                   100 * rng.randint(16, 30), rng.randint(1000, 9999)])
    leap = calendar.isleap(y)
    tense = "Was" if y < 2020 else "Will" if y > 2030 else "Is"
    verb = {"Was": f"Was {y}", "Will": f"Will {y} be", "Is": f"Is {y}"}[tense]
    who = people(rng, 1)[0]
    isw = {"Was": "was", "Will": "will be", "Is": "is"}[tense]
    asks = [
        ask_q(rng, f"{verb} a leap year?", f"whether {y} {isw} a leap year"),
        ask_q(rng, f"{verb} a leap year?", f"if {y} {isw} a leap year"),
        ask_q(rng, f"Is the year {y} a leap year?", f"if the year {y} is a leap year"),
        spin(rng, f"{y}: leap year or not?"),
        spin(rng, f"{who} says {y} is a leap year. ") + " " + ask_q(rng, spin(rng, "Is that <right|true|correct>?"),
                                                            spin(rng, "whether that's <right|true|correct>")),
        spin(rng, f"I'm making a calendar for {y}. ") + " " + ask_q(rng, "Is it a leap year?", "whether it's a leap year"),
        ask_q(rng, f"Does February have an extra day in {y}?", f"whether February has an extra day in {y}"),
        spin(rng, f"<Quick check|Settle this>: is {y} a leap year?"),
        spin(rng, f"Is {y} a leap year, or not?"),
    ]
    yes = "Yes" if leap else "No"

    def feb(r2):
        n = 29 if leap else 28
        return Problem(
            ask=fask(r2, f"<How many days does February have in {y}?|So how many days are in February that year?|"
                         f"And how long is February {y}?|How many days does February get, then?>"),
            program=f"answer days_in_month({y}, 2)", expect=str(n),
            say=spin(r2, f"February {y} has {n} days.|{n} days.|It has {n} days.|<That February|It> runs to {n} days."))

    def other(r2):
        y2 = pick(r2, [k for k in range(1596, 2405) if k != y] + [1700, 1800, 1900, 2000, 2100, 2400])
        l2 = calendar.isleap(y2)
        return Problem(
            ask=fask(r2, f"<And|What about> {y2}?|Is {y2} one?|And the year {y2}?|How about {y2}, is that a leap year?"),
            program=f"answer is_leap_year({y2})", expect=str(l2).lower(),
            say=spin(r2, (f"<Yes, {y2} is|{y2} is> a leap year." if l2 else
                          f"<No, {y2} is not|{y2} isn't> a leap year.") + f"|{'Yes' if l2 else 'No'}."),
            follow=[lambda r3: Problem(
                ask=fask(r3, f"<How many days are there in|How long is> {y2}?|And how many days does {y2} have?"),
                program=f"answer date({y2}, 12, 31) - date({y2}, 1, 1) + 1 day",
                expect=f"{366 if l2 else 365} days",
                say=spin(r3, f"<{y2} has|It has|That's> {366 if l2 else 365} days."))])

    return Problem(
        ask=pick(rng, asks), program=f"answer is_leap_year({y})", expect=str(leap).lower(),
        say=spin(rng, (f"<{yes}, {y} is a leap year.|{yes}, it's a leap year.|{yes}: {y} is a leap year.|"
                       f"{yes}, February gets an extra day that year.|{yes}, it is.|{yes}. {y} has a leap day.|"
                       f"{yes}, {y} is one.|It is a leap year.>" if leap else
                       f"<{yes}, {y} is not a leap year.|{yes}, it's not a leap year.|{yes}: {y} is a common year.|"
                       f"{yes}, February gets no extra day that year.|{yes}, it isn't.|{yes}. {y} is an ordinary year.|"
                       f"It is not a leap year.|{yes}, there's no leap day in {y}.>")),
        follow=[feb, other],
    )


@family(KIND, 2)
def age_on_date(rng):
    who = people(rng, 1)[0]
    born = rand_date(rng, 1950, 2015)
    if rng.random() < 0.12:  # a leap-day birthday now and then: in a common year it falls on 28 February
        born = D(rng.choice([y for y in range(1952, 2016, 4)]), 2, 29)
    on = rand_date(rng, born.year + 1, min(2060, born.year + 95))
    if rng.random() < 0.4:  # often a date near the birthday, either side
        near = rng.choice([0, 1, 1, 2, 3, 5, 10, 20]) if (born.month, born.day) == (2, 29) else rng.randint(1, 20)
        on = anniversary(born, on.year) + dt.timedelta(rng.choice([-1, 1]) * near)
    if on <= born:
        on = anniversary(born, born.year + 5)
    age = years_between(born, on)
    st = dstyle(rng)
    B, O = fd(rng, born, style=st), fd(rng, on, style=st)

    def prog(o: D) -> str:
        return pick(rng, [
            f"let born = {vd(born)}\nlet on = {vd(o)}\nanswer years_between(born, on)",
            f"answer years_between({vd(born)}, {vd(o)})"])

    asks = [
        spin(rng, f"{who} was born on {B}. ") + " " + ask_q(rng, f"How old is {who} on {O}?",
                                                      f"how old {who} is on {O}"),
        spin(rng, f"How old is {who} on {O}, if {who} was born on {B}?"),
        spin(rng, f"{who}'s date of birth is {B}. What is {who}'s age on {O}?"),
        spin(rng, f"If {who} was born on {B}, <what age is {who}|how old will {who} be> on {O}?"),
        spin(rng, f"{who}'s date of birth: {B}. Date: {O}. How old is {who}<?|, in whole years?>"),
        spin(rng, f"On {O}, how old is {who}, who was born on {B}?"),
        spin(rng, f"I need {who}'s age in whole years on {O}. {who} was born on {B}."),
    ]

    def again(r2):
        o3 = rand_date(r2, born.year + 1, min(2060, born.year + 95))
        if (born.month, born.day) == (2, 29) and r2.random() < 0.5:  # the day the leap-day birthday falls on
            o3 = anniversary(born, o3.year) + dt.timedelta(r2.choice([-1, 0, 1]))
        a3 = years_between(born, o3)
        return Problem(
            ask=fask(r2, f"<And how old on|What about on|And on> {fd(r2, o3)}?|How old is {who} on {fd(r2, o3)}?"),
            program=prog(o3), expect=str(a3),
            say=spin(r2, f"On {rd(r2, o3)} {who} is {a3}.|{a3} years old<.| on that date.>|<Then|That day> {who} is {a3}."))

    return Problem(
        ask=pick(rng, asks), program=prog(on), expect=str(age),
        say=spin(rng, f"On {rd(rng, on)} {who} is {age}.|{who} is {age} years old on that date.|{age} years old.|"
                      f"<{who} is|That makes {who}> {age}.|{age}.|{who} is {age} then.|By then {who} is {age}.|"
                      f"It's {age} years.|The age is {age}.|{who} has turned {age} by that date."),
        follow=[again, wd_follow(born, "the date of birth")],
        clarify=(spin(rng, f"How old is {who} on {O}?"),
                 spin(rng, f"<When was {who} born?|What's {who}'s date of birth?|I need {who}'s birth date. What is it?>"),
                 spin(rng, f"<On {B}.|{B}.|{who} was born on {B}.>")),
    )


# ------------------------------------------------------------------------------------------------- weekdays


@family(KIND, 2)
def next_weekday(rng):
    start = rand_date(rng, 1960, 2058)
    target = rng.randrange(7)
    ahead = (target - start.weekday() - 1) % 7 + 1
    nxt = start + dt.timedelta(ahead)
    name = WEEKDAYS[target]
    Name = DAYNAMES[target]
    S = fd(rng, start)
    asks = [
        ask_q(rng, spin(rng, f"What is the date of the first {Name} after {S}?"),
              spin(rng, f"<what date the first|which date the first> {Name} after {S} is")),
        spin(rng, f"Which date is the next {Name} after {S}?"),
        spin(rng, f"I need the first {Name} after {S}. What date is it?"),
        spin(rng, f"<Starting|Counting> from {S}, when is the <next|first> {Name}<?|, as a date?>"),
        spin(rng, f"The meeting is on the first {Name} after {S}. <What date is that|Which date should I put "
                  f"in the calendar>?"),
        spin(rng, f"If it's {S} today, what's the date of the coming {Name}, not counting today?"),
    ]
    prog = (f"let start = {vd(start)}\n"
            f"answer first([start + n * 1 day for n in 1..7 where weekday(start + n * 1 day) = {name}])")

    def after(r2):
        d2 = nxt + dt.timedelta(7)
        return Problem(
            ask=fask(r2, f"<And the {Name} after that?|What's the date of the {Name} after that one?|"
                         f"And the following {Name}?|And one week later?>"),
            program=f"answer {vd(nxt)} + 7 days", expect=vd(d2),
            say=spin(r2, f"<The {Name} after is|That's|The next one is|It's> {rd(r2, d2)}."))

    def gap(r2):
        return Problem(
            ask=fask(r2, f"<How many days from {fd(r2, start)} is that?|How many days away is it?|"
                         f"And how many days after the start is that?>"),
            program=f"answer {vd(nxt)} - {vd(start)}", expect=f"{ahead} days",
            say=spin(r2, f"<It's|That's> {plural(ahead, 'day')} later.|{plural(ahead, 'day')}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=vd(nxt),
        say=spin(rng, f"<The first {Name} after {rd(rng, start)} is|It's|That's|The next {Name} is> {rd(rng, nxt)}.|"
                      f"{Name}, {rd(rng, nxt)}.|{rd(rng, nxt)}."),
        follow=[after, gap],
    )


@family(KIND, 2)
def weekdays_in_month(rng):
    y, m = rng.randint(1950, 2060), rng.randint(1, 12)
    t = rng.randrange(7)
    name = WEEKDAYS[t]
    Name = DAYNAMES[t]
    n_days = calendar.monthrange(y, m)[1]
    hits = [k for k in range(1, n_days + 1) if D(y, m, k).weekday() == t]
    mon = MONTHS[m - 1]
    M = fmon(rng, y, m)
    gen = f"n in 1..days_in_month({y}, {m}) where weekday(date({y}, {m}, n)) = {name}"
    club = pick(rng, ["Our book club meets", "I have yoga", "The market is open", "The choir rehearses",
                      "We play football", "My piano lesson is"])
    asks = [
        ask_q(rng, spin(rng, f"<How many {Name}s are there in {M}?|How many {Name}s does {M} have?>"),
              spin(rng, f"how many {Name}s there are in {M}")),
        spin(rng, f"Count the {Name}s in {M} for me<.|, please.>"),
        ask_q(rng, f"In {M}, how many days are {Name}s?", f"how many days in {M} are {Name}s"),
        spin(rng, f"{club} every {Name}. ") + " " + ask_q(rng, spin(rng, f"How many <times|sessions> is that in {M}?"),
                                                  spin(rng, f"how many <times|sessions> that is in {M}")),
        ask_q(rng, f"How many {Name}s fall in {M}?", f"how many {Name}s fall in {M}"),
        spin(rng, f"Does {M} have four or five {Name}s?"),
        spin(rng, f"For {M}: how many {Name}s?"),
    ]

    def which(r2):
        lst = ", ".join(vd(D(y, m, k)) for k in hits)
        days = and_list(hits)
        return Problem(
            ask=fask(r2, f"<Which dates are they?|On which dates do the {Name}s fall?|And which dates are those?|"
                         f"Can you list them?|What are the dates?>"),
            program=f"answer [date({y}, {m}, n) for {gen}]", expect=f"[{lst}]",
            say=spin(r2, f"<They fall on|They're on|The dates are> {days} {mon}.|{days} {mon} {y}."))

    def other(r2):
        t2 = pick(r2, [k for k in range(7) if k != t])
        n2 = sum(1 for k in range(1, n_days + 1) if D(y, m, k).weekday() == t2)
        nm2 = WEEKDAYS[t2]
        return Problem(
            ask=fask(r2, f"<And how many|What about|And> {DAYNAMES[t2]}s?|How many {DAYNAMES[t2]}s, then?"),
            program=f"answer count n in 1..days_in_month({y}, {m}) where weekday(date({y}, {m}, n)) = {nm2}",
            expect=str(n2),
            say=spin(r2, f"{mon} {y} has {n2} {DAYNAMES[t2]}s.|{n2} of them.|<There are|That's> {n2}."),
            follow=[which_other(y, m, t2)])

    return Problem(
        ask=pick(rng, asks), program=f"answer count {gen}", expect=str(len(hits)),
        say=says_n(rng, f"{len(hits)} {Name}s", f"{mon} {y} has {len(hits)} {Name}s.", f"{len(hits)} of them.",
                   f"There are {len(hits)} {Name}s in {mon} {y}."),
        follow=[which, other],
    )


def which_other(y: int, m: int, t: int):
    hits = [k for k in range(1, calendar.monthrange(y, m)[1] + 1) if D(y, m, k).weekday() == t]

    def f(r2):
        return Problem(
            ask=fask(r2, "<Which dates are those?|And their dates?|List them, please.>"),
            program=f"answer [date({y}, {m}, n) for n in 1..days_in_month({y}, {m}) "
                    f"where weekday(date({y}, {m}, n)) = {WEEKDAYS[t]}]",
            expect="[" + ", ".join(vd(D(y, m, k)) for k in hits) + "]",
            say=spin(r2, f"<They're on|The dates are> {and_list(hits)} {MONTHS[m - 1]}."))
    return f


@family(KIND, 1.5)
def working_days_deadline(rng):
    start = rand_date(rng, 1990, 2058)
    n = rng.randint(3, 25)
    d, k = start, 0
    while k < n:
        d += dt.timedelta(1)
        if d.weekday() < 5:
            k += 1
    S = fd(rng, start)
    task = pick(rng, ["The report", "The repair", "The order", "My application", "The refund", "The delivery",
                      "The translation", "The visa decision"])
    asks = [
        spin(rng, f"{task} is due {n} working days after {S}, counting Monday to Friday only. "
                  f"<What's the due date|When is it due|Which date is that>?"),
        spin(rng, f"If I count {n} working days (Monday to Friday) from {S}, not counting that day, "
                  f"<what date do I reach|where do I land>?"),
        spin(rng, f"<Skipping weekends|Weekends don't count>: what date is {n} working days after {S}?"),
        spin(rng, f"{task} takes {n} business days, starting the day after {S}, Monday to Friday only. "
                  f"On what date is the last of those days?"),
        ask_q(rng, f"What date is {n} weekdays after {S}, leaving out Saturdays and Sundays?",
              f"what date is {n} weekdays after {S}, leaving out Saturdays and Sundays"),
    ]
    prog = (f"let start = {vd(start)}\n"
            f"let workdays = [start + n * 1 day for n in 1..60 where weekday(start + n * 1 day) != saturday "
            f"and weekday(start + n * 1 day) != sunday]\nanswer get(workdays, {n})")

    def calendar_days(r2):
        g = (d - start).days
        return Problem(
            ask=fask(r2, f"<How many calendar days after {fd(r2, start)} is that?|"
                         f"And how many days is that in total, weekends included?|"
                         f"Counting weekends too, how many days is that?>"),
            program=f"answer {vd(d)} - {vd(start)}", expect=f"{g} days",
            say=spin(r2, f"<That's|It's> {plural(g, 'day')} in all.|{plural(g, 'calendar day')}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=vd(d),
        say=spin(rng, f"<The due date is|It's|That's|You reach|It lands on> {rd(rng, d, wk=rng.random() < 0.4)}.|"
                      f"{rd(rng, d)}."),
        follow=[wd_follow(d, "the deadline"), calendar_days],
    )


# ------------------------------------------------------------------------------------------------- times of day


@family(KIND, 3)
def time_after(rng):
    h, m = tod(rng)
    what, dur, end_q, lo, hi = pick(rng, [
        ("the train leaves", "the journey takes", "<When does it arrive|What time does it get in>", 20, 600),
        ("the film starts", "it runs for", "<When does it end|What time is it over>", 80, 200),
        ("the meeting begins", "it lasts", "<When does it finish|When is it over>", 15, 180),
        ("I put the bread in the oven", "it bakes for", "<When is it ready|When do I take it out>", 20, 70),
        ("the bus departs", "the ride takes", "<When does it get in|What time does it arrive>", 10, 150),
        ("my shift starts", "it lasts", "<When does it end|What time do I finish>", 240, 600),
        ("the match kicks off", "it lasts", "<When does it finish|When is the final whistle>", 90, 130),
        ("I set off", "the walk takes", "<When do I arrive|What time do I get there>", 10, 150),
        ("the class starts", "it runs for", "<When does it end|When is it over>", 30, 120)])
    end_q = spin(rng, end_q)
    mins = pick(rng, [rng.randint(lo, hi), rng.randint(lo // 5, hi // 5) * 5, rng.randint(lo // 15 + 1, hi // 15) * 15])
    words, vq = fdur(rng, mins)
    eh, em = plus_min(h, m, mins)
    T = ft(rng, h, m)
    asks = [
        ask_q(rng, spin(rng, f"What time is it {words} after {T}?"), spin(rng, f"what time it is {words} after {T}")),
        spin(rng, f"It's {T}. What time will it be in {words}?"),
        spin(rng, f"{what} at {T} and {dur} {words}. {end_q}?"),
        spin(rng, f"If {what} at {T} and {dur} {words}, {end_q[0].lower() + end_q[1:]}?"),
        spin(rng, f"What's the time {words} <after|on from> {T}?"),
        spin(rng, f"If I start at {T} and it takes {words}, <when am I done|what time do I finish>?"),
        spin(rng, f"<Add|Please add> {words} to {T}<.| and tell me the time.|: what time is that?>"),
        spin(rng, f"{T} plus {words}: what time is that?"),
    ]
    prog = pick(rng, [f"answer {vt(h, m)} + {vq}", f"let start = {vt(h, m)}\nanswer start + {vq}"])

    def more(r2):
        k = r2.randint(5, 120)
        h2, m2 = plus_min(eh, em, k)
        return Problem(
            ask=fask(r2, f"<And {k} minutes after that?|What if I add another {k} minutes?|"
                         f"And if it runs {k} minutes over?|Plus {k} more minutes?>"),
            program=f"answer {vt(h, m)} + {vq} + {k} min", expect=vt(h2, m2),
            say=spin(r2, f"<Then it's|That makes it|It would be> {rt(r2, h2, m2)}."))

    def back(r2):
        bh, bm = plus_min(h, m, -mins)
        return Problem(
            ask=fask(r2, f"<And what time is {words} before {T}?|What about {words} earlier than {T}?|"
                         f"And going back {words} from {T}?>"),
            program=f"answer {vt(h, m)} - {paren(vq)}", expect=vt(bh, bm),
            say=spin(r2, f"<{words} before is|It's|That's> {rt(r2, bh, bm)}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=vt(eh, em),
        say=says_t(rng, rt(rng, eh, em), f"{words} after {say_time(h, m)} is {rt(rng, eh, em)}."),
        follow=[more, back],
    )


@family(KIND, 3)
def time_between(rng):
    h1, m1 = tod(rng, 5, 20)
    room = 22 * 60 + 55 - h1 * 60 - m1  # leaves an hour before midnight for a follow-up that runs over
    mins = rng.randint(5, room) if rng.random() < 0.3 else rng.randint(1, min(70, room // 5)) * 5
    h2, m2 = plus_min(h1, m1, mins)
    tst = tstyle(rng)
    a, b = ft(rng, h1, m1, style=tst), ft(rng, h2, m2, style=tst)
    x, s, e = pick(rng, [("the film", "starts", "ends"), ("the flight", "leaves", "lands"),
                         ("the meeting", "begins", "finishes"), ("the exam", "starts", "ends"),
                         ("the concert", "starts", "ends"), ("the hike", "starts", "ends"),
                         ("my shift", "begins", "ends"), ("the train", "departs", "arrives")])
    asks = [
        spin(rng, f"{x} {s} at {a} and {e} at {b}. How long is that<, in minutes|>?"),
        ask_q(rng, f"How many minutes are there from {a} to {b}?", f"how many minutes there are from {a} to {b}"),
        spin(rng, f"If {x} {s} at {a} and {e} at {b}, how long does it <take|last>?"),
        spin(rng, f"How long is it from {a} until {b}<, in minutes|>?"),
        spin(rng, f"From {a} to {b}: how many minutes is that?"),
        spin(rng, f"{x} {e} at {b}. It {s} at {a}. How many minutes <does it last|is that>?"),
        spin(rng, f"{x} {s} at {a} and {e} at {b}.") + " " +
        ask_q(rng, "How many minutes does it last?", "how many minutes it lasts"),
        ask_q(rng, f"How long is it from {a} to {b}, in minutes?", f"how long it is from {a} to {b}, in minutes"),
        spin(rng, f"Between {a} and {b}, how many minutes pass?"),
    ]
    prog = pick(rng, [f"answer {vt(h2, m2)} - {vt(h1, m1)}",
                      f"let start = {vt(h1, m1)}\nlet finish = {vt(h2, m2)}\nanswer finish - start"])

    def in_hm(r2):
        return Problem(
            ask=fask(r2, f"<How many hours and minutes is that?|And in hours and minutes?|"
                         f"Can you give that in hours and minutes?|What's that in hours and minutes?>"),
            program=hm_prog(f"{vt(h2, m2)} - {vt(h1, m1)}"), expect=hm_record(mins),
            say=spin(r2, f"<That's|It's> {hm(mins)}.|{hm(mins)}."))

    def later(r2):
        k = r2.randint(1, 12) * 5
        return Problem(
            ask=fask(r2, f"<And if it {e} {k} minutes later?|What if it runs {k} minutes over?|"
                         f"And with {k} extra minutes at the end?>"),
            program=f"answer {vt(h2, m2)} + {k} min - {vt(h1, m1)}", expect=f"{mins + k} min",
            say=spin(r2, f"<Then it takes|That makes|Then it's> {plural(mins + k, 'minute')}.|"
                         f"{plural(mins + k, 'minute')}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=f"{mins} min",
        say=says_v(rng, plural(mins, "minute"), f"It takes {plural(mins, 'minute')}.",
                   f"It lasts {plural(mins, 'minute')} from start to end."),
        follow=[in_hm, later] if mins >= 60 else [later],
    )


@family(KIND, 2)
def sleep_duration(rng):
    who = people(rng, 1)[0] if rng.random() < 0.4 else None
    bh, bm = rng.randint(20, 23), rng.choice(range(0, 60, 5))
    wh, wm = rng.randint(4, 9), rng.choice(range(0, 60, 5))
    mins = (wh * 60 + wm) - (bh * 60 + bm) + 1440
    tst = tstyle(rng)
    a, b = ft(rng, bh, bm, style=tst), ft(rng, wh, wm, style=tst)
    expr = f"{vt(wh, wm)} - {vt(bh, bm)} + 24 h"
    subj, verb, verb2, verb3, verb4 = ((who, "goes", "gets up", "falls", "wakes") if who else
                                       ("I", "go", "get up", "fall", "wake"))
    asks = [
        spin(rng, f"{subj} {verb} to bed at {a} and {verb2} at {b}. How long is that in hours and minutes?"),
        spin(rng, f"{subj} {verb} to bed at {a} and {verb2} at {b}. ") + " " +
        ask_q(rng, "How much sleep is that, in hours and minutes?",
              "how much sleep that is, in hours and minutes"),
        ask_q(rng, f"How long is it from {ft(rng, bh, bm, False)} to {b} the next morning, in hours and minutes?",
              f"how long it is from {ft(rng, bh, bm, False)} to {b} the next morning, in hours and minutes"),
        spin(rng, f"<Last night|On Friday> {subj} <went to bed|turned in> at {a} and got up at {b}. "
                  f"<How many hours and minutes of sleep was that?|What's that in hours and minutes?>"),
        spin(rng, f"If {subj} {verb3} asleep at {a} and {verb4} up at {b} the next morning, how many hours and "
                  f"minutes of sleep is that?"),
        spin(rng, f"Bed at {a}, up at {b}. How much sleep is that, in hours and minutes?"),
        spin(rng, f"How many hours and minutes <of sleep|in bed> <is it|are there> from {a} to {b} the next morning?"),
        spin(rng, f"{subj} <slept|was asleep> from {a} until {b}. How long was that, in hours and minutes?"),
        spin(rng, f"<Lights out|Asleep> at {a}, alarm at {b}: <how long is that|how much sleep do I get>, "
                  f"in hours and minutes?"),
    ]

    def mins_only(r2):
        return Problem(
            ask=fask(r2, "<And how many minutes is that in all?|What is that in minutes?|And in minutes only?>"),
            program=f"answer {expr}", expect=f"{mins} min",
            say=spin(r2, f"<That's|It's> {plural(mins, 'minute')}.|{plural(mins, 'minute')} in all."))

    def earlier(r2):
        k = r2.randint(1, 8) * 15
        m2 = mins + k
        subj2 = "I" if subj == "I" else who
        return Problem(
            ask=fask(r2, f"<And if {subj2} went to bed {k} minutes earlier?|What if bedtime were {k} minutes earlier?|"
                         f"And with bedtime moved {k} minutes earlier?>"),
            program=hm_prog(f"{vt(wh, wm)} - ({vt(bh, bm)} - {k} min) + 24 h", "slept"),
            expect=hm_record(m2),
            say=spin(r2, f"<Then it's|That would be|That gives> {hm(m2)}<.| of sleep.>"))

    who_asks = f"does {who}" if who else "do I"
    return Problem(
        ask=pick(rng, asks), program=hm_prog(expr, "slept"), expect=hm_record(mins),
        say=says_v(rng, hm(mins), f"That's {hm(mins)} of sleep.", f"{'You get' if subj == 'I' else who + ' gets'} {hm(mins)} of sleep."),
        follow=[mins_only, earlier],
        clarify=(spin(rng, f"{subj} {verb} to bed at {a}. How much sleep {who_asks} get, in hours and minutes?"),
                 "What time do you get up?" if not who else f"What time does {who} get up?",
                 spin(rng, f"<At {b}.|{b}.|{subj} {verb2} at {b}.>")),
    )


@family(KIND, 2)
def shift_end(rng):
    h, m = rng.randint(5, 22), rng.choice(range(0, 60, 15))
    work = pick(rng, [240, 360, 420, 450, 480, 510, 540, 600, 720])
    brk = pick(rng, [15, 20, 30, 45, 60])
    ww, wq = fdur(rng, work)
    eh, em = plus_min(h, m, work + brk)
    T = ft(rng, h, m)
    asks = [
        spin(rng, f"I start work at {T}, work {ww} and take {an(brk)} {brk}-minute break. What time do I finish?"),
        spin(rng, f"My shift is {ww} of work plus {an(brk)} {brk}-minute break, starting at {T}. When does it end?"),
        spin(rng, f"Starting at {T}, with {ww} of work and {an(brk)} {brk} minute break, what time will I be done?"),
        spin(rng, f"If I clock in at {T} and do {ww} of work with {an(brk)} {brk}-minute break, when do I clock out?"),
        ask_q(rng, f"When does a shift end that starts at {T} with {ww} of work and {an(brk)} {brk}-minute break?",
              f"when a shift ends that starts at {T} with {ww} of work and {an(brk)} {brk}-minute break"),
        spin(rng, f"{ww} of work, {an(brk)} {brk}-minute break, start at {T}. Finish time?"),
    ]
    prog = pick(rng, [f"let start = {vt(h, m)}\nlet work = {wq}\nlet pause = {brk} min\nanswer start + work + pause",
                      f"answer {vt(h, m)} + {wq} + {brk} min"])

    def other_break(r2):
        b2 = pick(r2, [k for k in (10, 15, 20, 30, 40, 45, 60, 90) if k != brk])
        h2, m2 = plus_min(h, m, work + b2)
        return Problem(
            ask=fask(r2, f"<And if the break is {b2} minutes?|What if I take {b2} minutes for the break instead?|"
                         f"And with {an(b2)} {b2}-minute break?>"),
            program=f"answer {vt(h, m)} + {wq} + {b2} min", expect=vt(h2, m2),
            say=spin(r2, f"<Then you finish at|You'd be done at|That moves it to> {rt(r2, h2, m2)}."))

    def start_for(r2):
        fh, fm = r2.randint(12, 23), r2.choice(range(0, 60, 15))
        sh, sm = plus_min(fh, fm, -(work + brk))
        F, vf = ftv(r2, fh, fm)
        return Problem(
            ask=fask(r2, f"<When would I have to start to finish at {F}?|What start time gets me out by {F}?|"
                         f"And to be done at {F}, when do I start?>"),
            program=f"answer {vf} - {paren(wq)} - {brk} min", expect=vt(sh, sm),
            say=spin(r2, f"<You'd have to start at|Start at|You'd begin at> {rt(r2, sh, sm)}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=vt(eh, em),
        say=says_t(rng, rt(rng, eh, em), f"You finish at {rt(rng, eh, em)}.", f"You clock out at {rt(rng, eh, em)}.",
                   f"The shift ends at {rt(rng, eh, em)}."),
        follow=[other_break, start_for],
        clarify=(spin(rng, f"I start work at {T} and work {ww}, with a break. What time do I finish?"),
                 spin(rng, "<How long is your break?|How long is the break?|And the break is how long?>"),
                 spin(rng, f"<{brk} minutes.|It's {brk} minutes.|{an(brk).capitalize()} {brk}-minute break.>")),
    )


ACTIVITIES = [("a run", 20, 75), ("a shower", 5, 20), ("breakfast", 10, 40), ("the commute", 15, 90),
              ("a meeting", 30, 120), ("lunch", 20, 60), ("homework", 30, 150), ("cooking dinner", 20, 90),
              ("a piano lesson", 30, 60), ("the gym", 45, 120), ("reading", 15, 90), ("a walk with the dog", 15, 60),
              ("laundry", 20, 75), ("a video call", 15, 90), ("grocery shopping", 20, 80), ("cleaning the kitchen", 15, 50)]


@family(KIND, 2)
def total_duration(rng):
    k = rng.randint(3, 5)
    acts = rng.sample(ACTIVITIES, k)
    mins = [rng.randint(lo // 5, hi // 5) * 5 for _, lo, hi in acts]
    pairs = [fdur(rng, x) for x in mins]
    pairs[0] = (f"{mins[0]} minutes", f"{mins[0]} min")  # Veri prints a sum in the unit of its first term
    total = sum(mins)
    listing = and_list([f"{name} takes {w}" for (name, _, _), (w, _) in zip(acts, pairs)])
    short_list = ", ".join(f"{name} {w}" for (name, _, _), (w, _) in zip(acts, pairs))
    terms = " + ".join(q for _, q in pairs)
    asks = [
        spin(rng, f"<Today|Tomorrow|On Saturday> {listing}. How many minutes is that in total?"),
        spin(rng, f"How long is all this together, in minutes: {short_list}?"),
        spin(rng, f"Add these up for me in minutes: {short_list}."),
        spin(rng, f"My plan: {short_list}. What's the total in minutes?"),
        spin(rng, f"If {listing}, how many minutes do they take <altogether|in all>?"),
        spin(rng, f"I've got {short_list}. How many minutes is that, all together?"),
    ]

    def in_hm(r2):
        return Problem(
            ask=fask(r2, "<How many hours and minutes is that?|And in hours and minutes?|"
                         "What's that in hours and minutes?|Can you put that in hours and minutes?>"),
            program=hm_prog(terms, "total"), expect=hm_record(total),
            say=spin(r2, f"<That's|It's|That comes to> {hm(total)}.|{hm(total)}."))

    def finish(r2):
        h, m = r2.randint(6, 14), r2.choice(range(0, 60, 15))
        eh, em = plus_min(h, m, total)
        T, vs = ftv(r2, h, m)
        return Problem(
            ask=fask(r2, f"<If I start at {T} and do them back to back, when am I done?|"
                         f"Starting at {T}, what time will I finish?|"
                         f"And if I begin at {T} with no gaps, when do I finish?>"),
            program=f"answer {vs} + {terms}", expect=vt(eh, em),
            say=spin(r2, f"<You'll be done at|You finish at|At> {rt(r2, eh, em)}."))

    return Problem(
        ask=pick(rng, asks), program=f"answer {terms}", expect=f"{total} min",
        say=says_v(rng, plural(total, "minute"), f"{plural(total, 'minute')} altogether."),
        follow=[in_hm, finish],
    )


@family(KIND, 2)
def first_departure(rng):
    n = rng.randint(3, 6)
    h0 = rng.randint(6, 20)
    deps = [h0 * 60 + rng.randint(0, 20)]
    for _ in range(n - 1):
        deps.append(deps[-1] + rng.randint(5, 50))
    deps = [d for d in deps if d < 23 * 60 + 50]
    walk = rng.randint(4, 30)
    leave = rng.randint(deps[0] - walk - 20, deps[-1] - walk)
    arrive = leave + walk
    catch = next(d for d in deps if d >= arrive)
    vts = ", ".join(vt(*divmod(d, 60)) for d in deps)
    pad = rng.random() < 0.3
    says = and_list([f"{d // 60:02d}:{d % 60:02d}" if pad else say_time(*divmod(d, 60)) for d in deps])
    lt = ft(rng, *divmod(leave, 60), twelve_ok=False)
    ch = say_time(*divmod(catch, 60))
    v, place = pick(rng, [("bus", "stop"), ("train", "station"), ("ferry", "pier"), ("tram", "stop")])
    vs = "ferries" if v == "ferry" else v + "s"
    tt = spin(rng, f"<The {v} leaves at {says}.|{vs} go at {says}.|There are {vs} at {says}.|Departures: {says}.|"
                   f"The timetable says {says}.|The {v} goes at {says}.>")
    ww = spin(rng, f"<I leave home at {lt} and it's {an(walk)} {walk}-minute walk to the {place}.|"
                   f"I set off at {lt}; the walk to the {place} takes {walk} minutes.|"
                   f"It takes me {walk} minutes to walk to the {place}, and I leave at {lt}.|"
                   f"I'll be out of the door at {lt}, and the {place} is {walk} minutes away on foot.|"
                   f"I start walking at {lt} and need {walk} minutes to get to the {place}.>")
    qq = pick(rng, [ask_q(rng, f"Which {v} is the first I can catch?", f"which {v} is the first I can catch"),
                    ask_q(rng, f"What's the earliest {v} I can get?", f"what the earliest {v} I can get is"),
                    ask_q(rng, f"Which one do I make?", f"which one I make"),
                    spin(rng, f"<Which|What> {v} <will I catch|can I make|should I aim for>?"),
                    spin(rng, f"Which is the first one I won't miss?")])
    asks = [f"{tt} {ww} {qq}", f"{ww} {tt} {qq}", f"{tt} {ww} {qq}",
            spin(rng, f"<Which|What> is the first {v} I can catch if I leave at {lt}, the walk to the {place} takes "
                      f"{walk} minutes, and {vs} leave at {says}?")]
    prog = f"let there = {vt(*divmod(leave, 60))} + {walk} min\nanswer first([t for t in [{vts}] where t >= there])"

    def wait(r2):
        w = catch - arrive
        return Problem(
            ask=fask(r2, f"<How long will I wait at the {place}?|And how many minutes will I have to wait?|"
                         f"How long is the wait?>"),
            program=f"let there = {vt(*divmod(leave, 60))} + {walk} min\nanswer {vt(*divmod(catch, 60))} - there",
            expect=f"{w} min",
            say=spin(r2, f"<You'll wait|That's a wait of> {plural(w, 'minute')}." if w else
                     "You won't wait at all: 0 minutes."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=vt(*divmod(catch, 60)),
        say=spin(rng, f"<The first one you can catch is|You can make|You'll catch|It's|That's|So it's|You'll get> "
                      f"the {ch}<.| {v}.>|The {ch}.|The {ch} {v} is the first you can make.|Just the {ch}.|"
                      f"It is the {ch} {v}.|Go for the {ch}."),
        follow=[wait],
    )


@family(KIND, 1.5)
def countdown(rng):
    a = rand_date(rng, 1990, 2058)
    ah, am = tod(rng, 0, 23, 5)
    mins = rng.randint(30, 140 * 12) * 5
    b_dt = dt.datetime(a.year, a.month, a.day, ah, am) + dt.timedelta(minutes=mins)
    b, bh, bm = b_dt.date(), b_dt.hour, b_dt.minute
    ev = pick(rng, ["my flight leaves", "the exam starts", "the auction closes", "the sale ends", "the concert begins",
                    "the train departs", "the deadline is", "the race starts", "the store opens"])
    st = dstyle(rng)
    A, B = fd(rng, a, style=st), fd(rng, b, style=st)
    tst = tstyle(rng)
    ta, tb = ft(rng, ah, am, style=tst), ft(rng, bh, bm, style=tst)
    expr = f"moment({vd(b)}, {vt(bh, bm)}, offset(0)) - moment({vd(a)}, {vt(ah, am)}, offset(0))"
    asks = [
        spin(rng, f"It's {ta} on {A}, and {ev} at {tb} on {B}. How many hours and minutes is that from now?"),
        spin(rng, f"Right now it is {A}, {ta}. {cap(ev)} at {tb} on {B}. How long is that in hours and minutes?"),
        ask_q(rng, f"How many hours and minutes are there from {ta} on {A} to {tb} on {B}?",
              f"how many hours and minutes there are from {ta} on {A} to {tb} on {B}"),
        spin(rng, f"{ev} at {tb} on {B}. If it's {ta} on {A} now, how long <is left|do I have>, in hours and minutes?"),
        spin(rng, f"From {A} at {ta} until {B} at {tb}: how many hours and minutes?"),
    ]

    def in_days(r2):
        d, rest = divmod(mins, 1440)
        rh, rm = divmod(rest, 60)
        return Problem(
            ask=fask(r2, "<How many whole days is that, and how much is left over?|In days, hours and minutes?|"
                         "And as days, hours and minutes?>"),
            program=f"let wait = {expr}\nanswer (days: floor(wait / 1 day), hours: floor((wait mod 1 day) / 1 h), "
                    f"minutes: wait mod 1 h in min)",
            expect=f"(days: {d}, hours: {rh}, minutes: {rm} min)",
            say=spin(r2, f"<That's|It's> {plural(d, 'day')}, {plural(rh, 'hour')} and {plural(rm, 'minute')}."))

    def in_min(r2):
        return Problem(
            ask=fask(r2, "<And in minutes only?|How many minutes is that in all?|What's that in minutes?>"),
            program=f"answer {expr} in min", expect=f"{mins} min",
            say=spin(r2, f"<That's|It's> {plural(mins, 'minute')}.|{plural(mins, 'minute')}."))

    return Problem(
        ask=pick(rng, asks), program=hm_prog(expr, "wait"), expect=hm_record(mins),
        say=says_v(rng, hm(mins), f"{hm(mins)} to go.", f"You have {hm(mins)} left."),
        follow=[in_days, in_min] if mins >= 1440 else [in_min],
    )


def utc(rng, o: int) -> str:
    return rng.choice([f"UTC{'+' if o > 0 else '-'}{abs(o)}", f"UTC {'+' if o > 0 else '-'}{abs(o)}"])


@family(KIND, 2)
def time_zones(rng):
    o1 = pick(rng, [k for k in range(-10, 13) if k])
    o2 = pick(rng, [k for k in range(-10, 13) if k and k != o1])
    d = rand_date(rng, 1990, 2058)
    h, m = rng.randint(0, 23), rng.choice(range(0, 60, 5))
    start = dt.datetime(d.year, d.month, d.day, h, m)
    Dd = fd(rng, d)
    src = f"moment({vd(d)}, {vt(h, m)}, offset({o1}))"
    T = ft(rng, h, m)
    U1, U2 = utc(rng, o1), utc(rng, o2)

    def show(x: dt.datetime) -> str:
        return f"moment({vd(x.date())}, {vt(x.hour, x.minute)}, offset({o2}))"

    if rng.random() < 0.5:  # a call
        there = start + dt.timedelta(hours=o2 - o1)
        a, b = people(rng, 2)
        asks = [
            spin(rng, f"{a} lives in {U1} and {b} in {U2}. If {a} calls at {T} on {Dd}, {a}'s time, what is the "
                      f"<time|date and time> for {b}?"),
            spin(rng, f"It's {T} on {Dd} in {U1}. What's the date and time in {U2}?"),
            ask_q(rng, f"When it is {T} on {Dd} at {U1}, what time is it at {U2}?",
                  f"what time it is at {U2} when it is {T} on {Dd} at {U1}"),
            spin(rng, f"I'm at {U1} and my friend is at {U2}. My clock says {T} on {Dd}. What does theirs say?"),
            spin(rng, f"A call is set for {T} on {Dd}, {U1}. What date and time is that in {U2}?"),
        ]

        def other_time(r2):
            h2 = r2.randint(0, 23)
            x = dt.datetime(d.year, d.month, d.day, h2, m) + dt.timedelta(hours=o2 - o1)
            return Problem(
                ask=fask(r2, f"<And if it's {say_time(h2, m)} in {utc(r2, o1)} that day?|"
                             f"What about {say_time(h2, m)} on the same day in {utc(r2, o1)}?|"
                             f"And for {say_time(h2, m)} {utc(r2, o1)} time?>"),
                program=f"answer at_offset(moment({vd(d)}, {vt(h2, m)}, offset({o1})), offset({o2}))",
                expect=show(x),
                say=spin(r2, f"<Then it's|That's> {say_time(x.hour, x.minute)} on {rd(r2, x.date())} in "
                             f"{utc(r2, o2)}."))

        return Problem(
            ask=pick(rng, asks), program=f"answer at_offset({src}, offset({o2}))", expect=show(there),
            say=spin(rng, f"<It's|That's> {say_time(there.hour, there.minute)} on {rd(rng, there.date())} "
                          f"<there|for them|in {utc(rng, o2)}>.|In {utc(rng, o2)} it's {say_time(there.hour, there.minute)}"
                          f" on {rd(rng, there.date())}."),
            follow=[other_time],
        )
    fly = rng.randint(6, 16 * 12) * 5
    fw, fq = fdur(rng, fly)
    land = start + dt.timedelta(minutes=fly) + dt.timedelta(hours=o2 - o1)
    asks = [
        spin(rng, f"My flight leaves at {T} on {Dd}, local time {U1}. It takes {fw} and lands in {U2}. What is the "
                  f"local time when I land?"),
        spin(rng, f"A plane departs at {T} on {Dd} ({U1}) and flies for {fw} to a city at {U2}. When does it "
                  f"arrive, local time?"),
        spin(rng, f"Leaving {U1} at {T} on {Dd}, flying {fw}, landing in {U2}: what's the local arrival time?"),
        spin(rng, f"If I take off at {T} on {Dd} in {U1} and the flight is {fw}, what date and time is it in {U2} "
                  f"when I land?"),
    ]

    def home_time(r2):
        x = start + dt.timedelta(minutes=fly)
        return Problem(
            ask=fask(r2, f"<And what time is that back home?|What time is it then in {utc(r2, o1)}?|"
                         f"And at home, what does the clock say?>"),
            program=f"let leaves = {src}\nanswer leaves + {fq}",
            expect=f"moment({vd(x.date())}, {vt(x.hour, x.minute)}, offset({o1}))",
            say=spin(r2, f"<Back home it's|At home it's> {say_time(x.hour, x.minute)} on {rd(r2, x.date())}."))

    return Problem(
        ask=pick(rng, asks), program=f"let leaves = {src}\nanswer at_offset(leaves + {fq}, offset({o2}))",
        expect=show(land),
        say=spin(rng, f"<You land at|It arrives at|Touchdown is at> {say_time(land.hour, land.minute)} on "
                      f"{rd(rng, land.date())}, local time.|Local time: {say_time(land.hour, land.minute)}, "
                      f"{rd(rng, land.date())}."),
        follow=[home_time],
    )


# ------------------------------------------------------------------------------------------------- more about dates


@family(KIND, 1.5)
def day_of_year(rng):
    d = rand_date(rng, 1900, 2100)
    n = d.timetuple().tm_yday
    left = (D(d.year, 12, 31) - d).days
    S = fd(rng, d)
    y = d.year
    asks = [
        ask_q(rng, spin(rng, f"<What day of the year is|Which day number of its year is> {S}?"),
              spin(rng, f"<what day of the year|which day number of the year> {S} is")),
        spin(rng, f"Counting 1 January as day 1, what day number is {S}?"),
        spin(rng, f"{fd(rng, d, True)} is day number what in {y}?"),
        spin(rng, f"If 1 January {y} is day 1, which day is {S}?"),
        spin(rng, f"How many days of {y} have passed by the end of {S}, that day included?"),
        spin(rng, f"For a log I number the days of the year from 1. <What number does {S} get|Which number is {S}>?"),
    ]
    prog = pick(rng, [f"answer ({vd(d)} - date({y}, 1, 1)) / 1 day + 1",
                      f"let d = {vd(d)}\nanswer (d - date(year(d), 1, 1)) / 1 day + 1"])

    def days_left(r2):
        return Problem(
            ask=fask(r2, f"<And how many days of {y} come after it?|How many days are left in the year after that?|"
                         f"And how many days remain in {y} after {fd(r2, d)}?>"),
            program=f"answer date({y}, 12, 31) - {vd(d)}", expect=f"{left} days",
            say=spin(r2, f"<There are|That leaves> {plural(left, 'day')}<.| after it.>|{plural(left, 'day')}."),
            follow=[lambda r3: Problem(
                ask=fask(r3, f"<And how many days until 1 January {y + 1}?|So how many days to New Year's Day "
                             f"{y + 1}?>"),
                program=f"answer date({y + 1}, 1, 1) - {vd(d)}", expect=f"{left + 1} days",
                say=spin(r3, f"<That's|It's> {plural(left + 1, 'day')}.|{plural(left + 1, 'day')}."))])

    def other(r2):
        d2 = rand_date(r2, y, y)
        n2 = d2.timetuple().tm_yday
        return Problem(
            ask=fask(r2, f"<And|What about|How about> {fd(r2, d2)}?|And which day of the year is {fd(r2, d2)}?"),
            program=f"answer ({vd(d2)} - date({y}, 1, 1)) / 1 day + 1", expect=str(n2),
            say=spin(r2, f"<That's|It's> day {n2}.|Day {n2} of {y}.|{rd(r2, d2)} is day {n2}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=str(n),
        say=says_v(rng, f"day {n}", f"It's day {n} of {y}.", f"{rd(rng, d)} is day {n} of the year.",
                   f"That's the {ordinal(n)} day of the year.", f"It is the {ordinal(n)} day of {y}."),
        follow=[days_left, other],
    )


@family(KIND, 1.5)
def age_in_days(rng):
    who = people(rng, 1)[0]
    baby = rng.random() < 0.5
    born = rand_date(rng, 1960, 2040)
    on = born + dt.timedelta(rng.randint(10, 1000) if baby else rng.randint(1000, 30000))
    if on.year > 2099:
        on = born + dt.timedelta(rng.randint(10, 1000))
    n = (on - born).days
    st = dstyle(rng)
    B, O = fd(rng, born, style=st), fd(rng, on, style=st)
    subj = pick(rng, ["our baby", "my niece", "the puppy", "my son", "my daughter"]) if baby else who
    asks = [
        spin(rng, f"{subj} was born on {B}. ") + " " + ask_q(rng, f"How many days old is {subj} on {O}?",
                                                       f"how many days old {subj} is on {O}"),
        spin(rng, f"<How many days old is {subj}|How many days old will {subj} be> on {O}, if {subj} was born on {B}?"),
        spin(rng, f"<Born on|Birthday:> {B}. How many days old on {O}?"),
        spin(rng, f"If someone was born on {B}, how many days old are they on {O}?"),
        spin(rng, f"On {O}, how many days has {subj} been alive? <Birth date|Born>: {B}."),
    ]
    prog = pick(rng, [f"answer {vd(on)} - {vd(born)}", f"let born = {vd(born)}\nanswer {vd(on)} - born"])

    def ten_k(r2):
        k = pick(r2, [1000, 5000, 10000, 20000, 25000] if not baby else [100, 500, 1000, 2000])
        d2 = born + dt.timedelta(k)
        return Problem(
            ask=fask(r2, f"<On what date is {subj} {k} days old?|When does {subj} turn {k} days old?|"
                         f"And which date is day {k}?>"),
            program=f"answer {vd(born)} + {k} days", expect=vd(d2),
            say=spin(r2, f"<That's|It's|On> {rd(r2, d2)}.|{subj} is {k} days old on {rd(r2, d2)}."),
            follow=[wd_follow(d2)])

    return Problem(
        ask=pick(rng, asks), program=prog, expect=f"{n} days",
        say=says_v(rng, plural(n, "day"), f"{subj} is {plural(n, 'day')} old.", f"That's {plural(n, 'day')} old."),
        follow=[weeks_follow(n, f"{vd(on)} - {vd(born)}"), ten_k],
        clarify=(spin(rng, f"How many days old is {subj} on {O}?"),
                 spin(rng, f"<When was {subj} born?|What's the birth date?|And the date of birth is?>"),
                 spin(rng, f"<On {B}.|{B}.>")),
    )


@family(KIND, 1)
def half_birthday(rng):
    who = people(rng, 1)[0]
    bd = rand_date(rng, 1990, 2060, maxday=28)
    half = add_months(bd, 6)
    S = fd(rng, bd)
    asks = [
        spin(rng, f"{who}'s birthday this year is on {S}. A half-birthday is 6 months after it. "
                  f"<When is it|What date is that>?"),
        spin(rng, f"We celebrate half-birthdays 6 months after the birthday. {who}'s birthday is {S}. "
                  f"<What date is the half-birthday|When do we celebrate>?"),
        ask_q(rng, f"What date is 6 months after {who}'s birthday on {S}?",
              f"what date is 6 months after {who}'s birthday on {S}"),
        spin(rng, f"If {who} has a birthday on {S}, on which date is the half-birthday, 6 months later?"),
        spin(rng, f"Half-birthday question: birthday {S}, plus 6 months. Which date?"),
    ]
    prog = pick(rng, [f"answer {vd(bd)} + 6 months", f"let birthday = {vd(bd)}\nanswer birthday + 6 months"])

    def gap(r2):
        g = (half - bd).days
        return Problem(
            ask=fask(r2, "<And how many days after the birthday is that?|How many days apart are they?|"
                         "How many days is that from the birthday?>"),
            program=f"answer {vd(bd)} + 6 months - {vd(bd)}", expect=f"{g} days",
            say=spin(r2, f"<It's|That's> {plural(g, 'day')} later.|{plural(g, 'day')}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=vd(half),
        say=spin(rng, f"<The half-birthday is on|It's|That's|{who}'s half-birthday is> "
                      f"{rd(rng, half, wk=rng.random() < 0.3)}.|{rd(rng, half)}."),
        follow=[wd_follow(half, "the half-birthday"), gap],
    )


@family(KIND, 1.5)
def years_months_between(rng):
    a = rand_date(rng, 1960, 2040, maxday=28)
    b = rand_date(rng, a.year, min(2060, a.year + 40), maxday=28)
    if b <= a:
        b = D(a.year + rng.randint(1, 20), rng.randint(1, 12), rng.randint(1, 28))
    total = (b.year - a.year) * 12 + b.month - a.month - (b.day < a.day)
    st = dstyle(rng)
    A, B = fd(rng, a, style=st), fd(rng, b, style=st)
    what = pick(rng, [("I started at the company on", "How long have I worked there"),
                      ("We moved into the flat on", "How long did we live there"),
                      ("The tree was planted on", "How old is the tree"),
                      ("My lease began on", "How long have I rented")])
    asks = [
        ask_q(rng, f"How many whole years and months are there from {A} to {B}?",
              f"how many whole years and months there are from {A} to {B}"),
        spin(rng, f"{what[0]} {A}. {what[1]} on {B}, in whole years and months?"),
        spin(rng, f"In whole years and months, how long is it from {A} until {B}?"),
        spin(rng, f"From {A} to {B}: how many full years and full months is that?"),
        spin(rng, f"If I count whole months only, how many years and months lie between {A} and {B}?"),
    ]
    prog = (f"let a = {vd(a)}\nlet b = {vd(b)}\n"
            f"let m = months_between(a, b)\n"
            f"answer (years: m div 12, months: m mod 12)")
    Y, Mo = divmod(total, 12)

    def months(r2):
        return Problem(
            ask=fask(r2, "<And in whole months only?|How many whole months is that in all?|"
                         "What is that in months?>"),
            program=f"answer months_between({vd(a)}, {vd(b)})",
            expect=str(total),
            say=spin(r2, f"<That's|It's> {plural(total, 'whole month')}.|{plural(total, 'month')}."))

    def days(r2):
        g = (b - a).days
        return Problem(
            ask=fask(r2, "<And how many days exactly?|How many days is that?|And counted in days?>"),
            program=f"answer {vd(b)} - {vd(a)}", expect=f"{g} days",
            say=spin(r2, f"<That's|It's> {plural(g, 'day')}.|{plural(g, 'day')}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=f"(years: {Y}, months: {Mo})",
        say=says_v(rng, f"{plural(Y, 'year')} and {plural(Mo, 'month')}",
                   f"{plural(Y, 'year')} and {plural(Mo, 'month')}, counting whole months."),
        follow=[months, days],
    )


@family(KIND, 1.5)
def paydays(rng):
    start = rand_date(rng, 1990, 2058)
    every = pick(rng, [7, 14, 14, 14, 28])
    k = rng.randint(2, 4)
    dates = [start + dt.timedelta(every * i) for i in range(1, k + 1)]
    S = fd(rng, start)
    who = people(rng, 1)[0]
    asks = [
        spin(rng, f"I get paid every {every} days. My last payday was {S}. What are the next {k} paydays?"),
        spin(rng, f"{who} is paid every {every} days, and was last paid on {S}. Which dates are the next {k} "
                  f"paydays?"),
        ask_q(rng, f"If payday is every {every} days and the last one was {S}, what are the next {k}?",
              f"what the next {k} paydays are, if payday is every {every} days and the last one was {S}"),
        spin(rng, f"Paydays come every {every} days; the last one was {S}. List the next {k}."),
        spin(rng, f"My pay comes every {every} days. The last time was {S}. When are the next {k} paydays?"),
        spin(rng, f"I was paid on {S}, and I'm paid every {every} days. ") + " " +
        ask_q(rng, f"What are my next {k} paydays?", f"what my next {k} paydays are"),
        spin(rng, f"With a payday every {every} days and the last one on {S}, which {k} dates come next?"),
    ]
    prog = pick(rng, [f"answer [{vd(start)} + n * {every} days for n in 1..{k}]",
                      f"let last = {vd(start)}\nanswer [last + n * {every} days for n in 1..{k}]"])
    rst = rng.choice(RSTYLES)
    listed = and_list([rd(rng, d, style=rst) for d in dates])

    def tenth(r2):
        j = r2.randint(5, 26)
        d2 = start + dt.timedelta(every * j)
        return Problem(
            ask=fask(r2, f"<And the {ordinal(j)} payday after {fd(r2, start)}?|When is the {ordinal(j)} one?|"
                         f"Which date is payday number {j}?>"),
            program=f"answer {vd(start)} + {j} * {every} days", expect=vd(d2),
            say=spin(r2, f"<It's|That's|Payday {j} is> {rd(r2, d2)}."),
            follow=[wd_follow(d2)])

    return Problem(
        ask=pick(rng, asks), program=prog, expect="[" + ", ".join(vd(d) for d in dates) + "]",
        say=spin(rng, f"<The next {k} paydays are|They're|You're paid on> {listed}.|{listed}."),
        follow=[wd_follow(dates[0], "those days" if every % 7 == 0 else "the first one"), tenth],
        clarify=(spin(rng, f"I get paid every {every} days. What are my next {k} paydays?"),
                 spin(rng, "<When was your last payday?|What date were you last paid?>"),
                 spin(rng, f"<On {S}.|{S}.|It was {S}.>")),
    )


@family(KIND, 1.5)
def nth_weekday(rng):
    y, m = rng.randint(1950, 2060), rng.randint(1, 12)
    t = rng.randrange(7)
    k = rng.randint(0, 4)  # 0: the last one
    name, Name = WEEKDAYS[t], DAYNAMES[t]
    hits = [d for d in range(1, calendar.monthrange(y, m)[1] + 1) if D(y, m, d).weekday() == t]
    day = D(y, m, hits[-1] if k == 0 else hits[k - 1])
    nth = "last" if k == 0 else "first" if k == 1 else ordinal(k)
    M = fmon(rng, y, m)
    lst = f"[date({y}, {m}, n) for n in 1..days_in_month({y}, {m}) where weekday(date({y}, {m}, n)) = {name}]"
    prog = (f"answer last({lst})" if k == 0 else f"answer first({lst})" if k == 1 else f"answer get({lst}, {k})")
    club = pick(rng, ["The book club meets", "The market is held", "Our team meets", "The council sits",
                      "The repair café opens"])
    asks = [
        ask_q(rng, f"What is the date of the {nth} {Name} <of|in> {M}?",
              f"what the date of the {nth} {Name} <of|in> {M} is"),
        spin(rng, f"{club} on the {nth} {Name} of each month. <What date is that in {M}|When is it in {M}>?"),
        spin(rng, f"Which date is the {nth} {Name} in {M}?"),
        spin(rng, f"In {M}, <on which date does|when does> the {nth} {Name} fall?"),
        spin(rng, f"I need the {nth} {Name} of {M} as a date<.|, please.>"),
    ]

    def next_month(r2):
        y2, m2 = (y + 1, 1) if m == 12 else (y, m + 1)
        h2 = [d for d in range(1, calendar.monthrange(y2, m2)[1] + 1) if D(y2, m2, d).weekday() == t]
        d2 = D(y2, m2, h2[-1] if k == 0 else h2[k - 1])
        l2 = lst.replace(f"({y}, {m}", f"({y} + 1, 1" if m == 12 else f"({y2}, {m2}")
        p2 = f"answer last({l2})" if k == 0 else f"answer first({l2})" if k == 1 else f"answer get({l2}, {k})"
        return Problem(
            ask=fask(r2, f"<And in {fmon(r2, y2, m2)}?|What about {fmon(r2, y2, m2)}?|And the month after?>"),
            program=p2, expect=vd(d2),
            say=spin(r2, f"<In {MONTHS[m2 - 1]} it's|That one is|It's> {rd(r2, d2)}."))

    def count(r2):
        return Problem(
            ask=fask(r2, f"<How many {Name}s does {M} have?|And how many {Name}s are there that month?>"),
            program=f"answer count n in 1..days_in_month({y}, {m}) where weekday(date({y}, {m}, n)) = {name}",
            expect=str(len(hits)),
            say=spin(r2, f"<It has|There are> {len(hits)}.|{len(hits)} {Name}s."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=vd(day),
        say=spin(rng, f"<The {nth} {Name} of {MONTHS[m - 1]} {y} is|It's|That's|It falls on> {rd(rng, day)}.|"
                      f"{Name} {say_date(day)}.|{rd(rng, day)}."),
        follow=[next_month, count],
    )


@family(KIND, 1.5)
def last_day_of_month(rng):
    y, m = rng.randint(1900, 2100), rng.randint(1, 12)
    n = calendar.monthrange(y, m)[1]
    last = D(y, m, n)
    M = fmon(rng, y, m)
    asks = [
        ask_q(rng, f"What is the date of the last day of {M}?", f"what the date of the last day of {M} is"),
        ask_q(rng, f"Which date is the final day of {M}?", f"which date is the final day of {M}"),
        ask_q(rng, f"On what date does {M} end?", f"on what date {M} ends"),
        spin(rng, f"<Rent|The bill|My card payment> is due on the last day of each month. ") + " " +
        ask_q(rng, f"What date is that in {M}?", f"what date that is in {M}"),
        spin(rng, f"The offer runs until the end of {M}. <What's the last date it's valid?|"
                  f"Until which date exactly?|Which date is that?>"),
        spin(rng, f"I need the month-end date for {M}<.|, please.>"),
        spin(rng, f"{M} ends on which date?"),
    ]
    prog = pick(rng, [f"answer date({y}, {m}, days_in_month({y}, {m}))", f"answer date({y}, {m}, 1) + 1 month - 1 day"])

    def length(r2):
        return Problem(
            ask=fask(r2, "<And how many days does that month have?|So how long is the month?|"
                         "How many days are in it?>"),
            program=f"answer days_in_month({y}, {m})", expect=str(n),
            say=spin(r2, f"<It has|That month has> {n} days.|{n} days."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=vd(last),
        say=spin(rng, f"<The last day of {MONTHS[m - 1]} {y} is|It's|That's|It ends on> {rd(rng, last)}.|"
                      f"{rd(rng, last, wk=True)}."),
        follow=[wd_follow(last, "that"), length],
    )


@family(KIND, 1.5)
def weekend_days(rng):
    a = rand_date(rng, 1990, 2058)
    b = a + dt.timedelta(rng.randint(6, 120))
    n = (b - a).days
    we = sum(1 for i in range(n + 1) if (a + dt.timedelta(i)).weekday() >= 5)
    st = dstyle(rng)
    A, B = fd(rng, a, style=st), fd(rng, b, style=st)
    asks = [
        ask_q(rng, f"How many weekend days (Saturdays and Sundays) are there from {A} to {B}, both included?",
              f"how many weekend days (Saturdays and Sundays) there are from {A} to {B}, both included"),
        spin(rng, f"My trip runs from {A} to {B}, both days included. How many Saturdays and Sundays does it cover?"),
        spin(rng, f"Counting {A} and {B} themselves, how many days between them fall on a Saturday or Sunday?"),
        spin(rng, f"How many weekend days are in the period {A} to {B}, inclusive?"),
        spin(rng, f"From {A} through {B} (both counted), how many days are Saturdays or Sundays?"),
    ]
    prog = (f"let a = {vd(a)}\nlet b = {vd(b)}\n"
            f"answer count n in 0..(b - a) / 1 day where weekday(a + n * 1 day) = saturday "
            f"or weekday(a + n * 1 day) = sunday")

    def workdays(r2):
        return Problem(
            ask=fask(r2, "<And how many weekdays, Monday to Friday?|How many working days, then?|"
                         "And Monday to Friday?>"),
            program=(f"let a = {vd(a)}\nlet b = {vd(b)}\n"
                     f"answer count n in 0..(b - a) / 1 day where weekday(a + n * 1 day) != saturday "
                     f"and weekday(a + n * 1 day) != sunday"),
            expect=str(n + 1 - we),
            say=spin(r2, f"<There are|That's> {n + 1 - we} weekdays.|{n + 1 - we}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=str(we),
        say=says_n(rng, plural(we, "weekend day"), f"It covers {plural(we, 'weekend day')}.", f"{we} of them."),
        follow=[workdays, wd_follow(a, "the first day")],
    )


@family(KIND, 1.5)
def birthday_weekday(rng):
    who = people(rng, 1)[0]
    bd = rand_date(rng, 2000, 2000)
    y = rng.randint(1990, 2080)
    d = D(y, bd.month, bd.day)
    S = fdm(rng, d)
    asks = [
        ask_q(rng, f"{who}'s birthday is {S}. What day of the week is it in {y}?",
              f"what day of the week {who}'s birthday, {S}, falls on in {y}"),
        spin(rng, f"In {y}, which weekday is {who}'s birthday? It's on {S}."),
        spin(rng, f"My birthday is {S}. What day of the week <is it|will it be|was it> in {y}?"),
        spin(rng, f"Which day of the week does {S} fall on in {y}?"),
        spin(rng, f"I want to plan a party for {who}'s birthday on {S}, {y}. What weekday is that?"),
        spin(rng, f"{who} was born on {S}. ") + " " +
        ask_q(rng, f"What day of the week is the birthday in {y}?", f"what day of the week the birthday is in {y}"),
        spin(rng, f"On which weekday does {who}'s birthday, {S}, fall in {y}?"),
    ]
    prog = pick(rng, [f"answer weekday({vd(d)})", f"let birthday = {vd(d)}\nanswer weekday(birthday)"])

    def next_sat(r2):
        t = pick(r2, [5, 6, 4])
        yy = next(k for k in range(y + 1, y + 31) if D(k, d.month, d.day).weekday() == t)
        return Problem(
            ask=fask(r2, f"<After {y}, in which year does it next fall on {an(DAYNAMES[t])} {DAYNAMES[t]}?|"
                         f"When is the next year it's on {an(DAYNAMES[t])} {DAYNAMES[t]}?>"),
            program=(f"answer first([y for y in {y} + 1..{y} + 30 "
                     f"where weekday(date(y, {d.month}, {d.day})) = {WEEKDAYS[t]}])"),
            expect=str(yy),
            say=spin(r2, f"<In {yy}.|{yy}.|The next one is in {yy}.>"))

    def other(r2):
        y2 = pick(r2, [k for k in range(1990, 2081) if k != y])
        d2 = D(y2, d.month, d.day)
        return Problem(
            ask=fask(r2, f"<And in {y2}?|What about {y2}?|And the year {y2}?>"),
            program=f"answer weekday({vd(d2)})", expect=wd(d2), say=say_wd(r2, d2, named=False))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=wd(d),
        say=say_wd(rng, d), follow=[next_sat, other],
    )


@family(KIND, 1)
def leap_years_between(rng):
    a = rng.randint(1500, 2300)
    b = a + rng.randint(10, 400)
    n = sum(1 for y in range(a, b + 1) if calendar.isleap(y))
    asks = [
        ask_q(rng, f"How many leap years are there from {a} to {b}, both included?",
              f"how many leap years there are from {a} to {b}, both included"),
        ask_q(rng, f"How many leap years are there from {a} to {b}, both included?",
              f"how many leap years there are from {a} to {b}, both included"),
        spin(rng, f"Counting {a} and {b} themselves, how many leap years <lie between them|are there>?"),
        ask_q(rng, f"From {a} through {b}, how many years are leap years?",
              f"how many years from {a} through {b} are leap years"),
        ask_q(rng, f"How many leap years fall in the years {a} to {b} inclusive?",
              f"how many leap years fall in the years {a} to {b} inclusive"),
        spin(rng, f"Between {a} and {b}, ends included, how many leap years are there?"),
        spin(rng, f"<I'm|We're> counting leap years from {a} to {b}, both ends included. <How many are there?|"
                  f"What do I get?|How many should I find?>"),
        spin(rng, f"Leap years in {a}–{b} (inclusive): how many?"),
        ask_q(rng, f"Between {a} and {b}, ends included, how many leap years are there?",
              f"how many leap years there are between {a} and {b}, ends included"),
        spin(rng, f"If I list every year from {a} to {b}, both included, how many of them are leap years?"),
    ]
    prog = pick(rng, [f"answer count y in {a}..{b} where is_leap_year(y)",
                      f"answer length([y for y in {a}..{b} where is_leap_year(y)])"])

    def first_one(r2):
        f = next(y for y in range(a, b + 1) if calendar.isleap(y))
        return Problem(
            ask=fask(r2, "<Which is the first one?|And the first leap year in that range?|What's the earliest one?>"),
            program=f"answer first([y for y in {a}..{b} where is_leap_year(y)])", expect=str(f),
            say=spin(r2, f"<The first is|It's> {f}.|{f}."))

    def centuries(r2):
        c = sum(1 for y in range(a, b + 1) if y % 100 == 0)
        cl = sum(1 for y in range(a, b + 1) if y % 100 == 0 and calendar.isleap(y))
        return Problem(
            ask=fask(r2, "<How many of the century years in that range are leap years?|"
                         "And how many century years in there are leap years?>"),
            program=f"answer count y in {a}..{b} where y mod 100 = 0 and is_leap_year(y)", expect=str(cl),
            say=spin(r2, f"<{cl} of them.|{cl}.|Just {cl}.>" if cl else "<None of them.|None: 0.>"))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=str(n),
        say=says_n(rng, plural(n, "leap year"), f"{n} of those years are leap years."),
        follow=[first_one, centuries],
    )


# ------------------------------------------------------------------------------------------------- more about times


@family(KIND, 1.5)
def start_from_end(rng):
    eh, em = rng.randint(8, 23), rng.choice(range(0, 60, 5))
    mins = rng.randint(4, 60) * 5
    words, vq = fdur(rng, mins)
    sh, sm = plus_min(eh, em, -mins)
    E = ft(rng, eh, em)
    thing, ends, ended, start = pick(rng, [("the meeting", "ends", "ended", "start"),
                                           ("the film", "finishes", "finished", "start"),
                                           ("the concert", "ends", "ended", "start"),
                                           ("the exam", "ends", "ended", "begin"),
                                           ("the webinar", "finishes", "finished", "start")])
    asks = [
        spin(rng, f"{thing} {ended} at {E} after <running|lasting> {words}. When did it {start}?"),
        spin(rng, f"I want to arrive by {E} and the drive takes {words}. ") + " " +
        ask_q(rng, "When must I leave?", "when I must leave"),
        spin(rng, f"If {thing} lasts {words} and {ends} at {E}, what time does it {start}?"),
        spin(rng, f"{thing} {ends} at {E} and lasts {words}. ") + " " +
        ask_q(rng, f"When does it {start}?", f"when it {start}s"),
        spin(rng, f"Ending at {E}, lasting {words}: what was the start time?"),
        spin(rng, f"<To be finished|To be done> by {E} with a job that takes {words}, when do I have to start?"),
        spin(rng, f"{thing} <lasted|ran for> {words} and {ended} at {E}.") + " " +
        ask_q(rng, f"What time did it {start}?", f"what time {thing} {'began' if start == 'begin' else 'started'}"),
        spin(rng, f"My train gets in at {E} after a journey of {words}.") + " " +
        ask_q(rng, "When did it leave?", "when it left"),
    ]
    prog = pick(rng, [f"answer {vt(eh, em)} - {paren(vq)}", f"let finish = {vt(eh, em)}\nanswer finish - {paren(vq)}"])

    def longer(r2):
        k = r2.randint(1, 8) * 5
        h2, m2 = plus_min(sh, sm, -k)
        return Problem(
            ask=fask(r2, f"<And if it took {k} minutes longer?|What if it were {k} minutes longer?|"
                         f"And with {k} more minutes?>"),
            program=f"answer {vt(eh, em)} - {paren(vq)} - {k} min", expect=vt(h2, m2),
            say=spin(r2, f"<Then it starts at|Then it's|Start at|That moves the start to> {rt(r2, h2, m2)}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=vt(sh, sm),
        say=says_t(rng, rt(rng, sh, sm), f"The start time is {rt(rng, sh, sm)}.",
                   f"Working back from {say_time(eh, em)} gives {rt(rng, sh, sm)}."),
        follow=[longer],
    )


DISHES = [("the roast", 60, 180), ("the turkey", 150, 300), ("the lasagne", 40, 75), ("the leg of lamb", 90, 240),
          ("the pork shoulder", 180, 360), ("the chicken", 60, 120), ("the brisket", 180, 360), ("the ham", 90, 240)]


@family(KIND, 1.5)
def cooking_backwards(rng):
    th, tm = rng.randint(17, 20), rng.choice([0, 15, 30, 45])
    dish, lo, hi = pick(rng, DISHES)
    cook = rng.randint(lo // 5, hi // 5) * 5
    rest = pick(rng, [10, 15, 20, 30])
    cw, cq = fdur(rng, cook)
    ih, im = plus_min(th, tm, -(cook + rest))
    T = ft(rng, th, tm)
    asks = [
        spin(rng, f"Dinner is at {T}. {cap(dish)} takes {cw} in the oven and then rests for {rest} minutes. "
                  f"When does it go in?"),
        spin(rng, f"{dish} needs {cw} to cook and {rest} minutes to rest, and we eat at {T}. "
                  f"What time should it go in the oven?"),
        spin(rng, f"If we want to eat at {T}, and {dish} cooks for {cw} and rests {rest} minutes, when do I put "
                  f"it in?"),
        ask_q(rng, f"When does {dish} go in the oven if it cooks for {cw}, rests {rest} minutes, and dinner is at {T}?",
              f"when {dish} goes in the oven if it cooks for {cw}, rests {rest} minutes, and dinner is at {T}"),
        spin(rng, f"Working backwards from dinner at {T}: {cw} of cooking, then {rest} minutes resting. "
                  f"Oven time?"),
    ]
    prog = pick(rng, [f"answer {vt(th, tm)} - {paren(cq)} - {rest} min",
                      f"let dinner = {vt(th, tm)}\nlet cook = {cq}\nlet rest = {rest} min\nanswer dinner - cook - rest"])

    def prep(r2, k=0):  # k: dinner moved this many minutes later by the question before
        p = pick(r2, [10, 15, 20, 25, 30, 40])
        h2, m2 = plus_min(ih, im, k - p)
        moved = f" + {k} min" if k else ""
        return Problem(
            ask=fask(r2, f"<And I need {p} minutes to prepare it first. When do I start?|"
                         f"With {p} minutes of prep before that, when do I begin?>"),
            program=f"answer {vt(th, tm)}{moved} - {paren(cq)} - {rest} min - {p} min", expect=vt(h2, m2),
            say=spin(r2, f"<Start at|Begin prep at|Then start at> {rt(r2, h2, m2)}."))

    def later(r2):
        k = pick(r2, [15, 30, 45, 60])
        h2, m2 = plus_min(ih, im, k)
        return Problem(
            ask=fask(r2, f"<What if dinner moves {k} minutes later?|And if we eat {k} minutes later?>"),
            program=f"answer {vt(th, tm)} + {k} min - {paren(cq)} - {rest} min", expect=vt(h2, m2),
            say=spin(r2, f"<Then it goes in at|Put it in at> {rt(r2, h2, m2)}."),
            follow=[lambda r3: prep(r3, k)])

    return Problem(
        ask=pick(rng, asks), program=prog, expect=vt(ih, im),
        say=says_t(rng, rt(rng, ih, im), f"Put it in at {rt(rng, ih, im)}.", f"It goes in at {rt(rng, ih, im)}.",
                   f"In the oven by {rt(rng, ih, im)}."),
        follow=[prep, later],
        clarify=(spin(rng, f"{dish} takes {cw} in the oven and rests {rest} minutes. When does it go in?"),
                 spin(rng, "<What time do you want to eat?|When is dinner?|What time is dinner?>"),
                 spin(rng, f"<At {T}.|{T}.|Dinner is at {T}.>")),
    )


@family(KIND, 1.5)
def episodes_end(rng):
    many, one, lo, hi, verb, ctx = pick(rng, [
        ("episodes", "episode", 20, 60, "<watch|binge>", "<a series|a box set|the new season>"),
        ("laps", "lap", 3, 12, "<run|swim|ride>", "<the track|the pool|the circuit>"),
        ("lessons", "lesson", 30, 50, "<teach|have>", "<the timetable|the course|the school day>"),
        ("games", "game", 8, 25, "<play|referee>", "<the tournament|the chess club|the league night>")])
    n = rng.randint(2, 8)
    L = rng.randint(lo, hi)
    h, m = rng.randint(7, 20), rng.choice(range(0, 60, 5))
    eh, em = plus_min(h, m, n * L)
    T = ft(rng, h, m)
    end_mode = rng.random() < 0.6
    if end_mode:
        asks = [
            spin(rng, f"I'm going to {verb} {n} {many} of {L} minutes back to back, starting at {T}. ") + " " +
            ask_q(rng, spin(rng, "<When will I finish?|What time will I be done?|When does the last one end?>"),
                  spin(rng, "<when I will finish|what time I'll be done|when the last one ends>")),
            spin(rng, f"Starting at {T}, {n} {many} of {L} minutes each, no breaks. What time do I finish?"),
            ask_q(rng, f"What time is it after {n} {many} of {L} minutes, starting at {T}?",
                  f"what time it is after {n} {many} of {L} minutes, starting at {T}"),
            spin(rng, f"Each {one} <takes|lasts> {L} minutes. If I start at {T} and {verb} {n}, "
                      f"<when am I done|what time is it at the end>?"),
            spin(rng, f"{n} {many}, {L} minutes each, from {T}: end time?"),
            spin(rng, f"For {ctx} I {verb} {n} {many}, each {L} minutes long, from {T} with no breaks. ") + " " +
            ask_q(rng, "When do I finish?", "when I finish"),
            ask_q(rng, f"If {n} {many} of {L} minutes start at {T}, when does the last one end?",
                  f"when the last of {n} {many} of {L} minutes ends, if they start at {T}"),
        ]
        prog = pick(rng, [f"answer {vt(h, m)} + {n} * {L} min",
                          f"let start = {vt(h, m)}\nlet each = {L} min\nanswer start + {n} * each"])
        expect = vt(eh, em)
        t = rt(rng, eh, em)
        say = says_t(rng, t, f"You'll finish at {t}.", f"You're done at {t}.", f"The last one ends at {t}.")
    else:
        asks = [
            spin(rng, f"How long are {n} {many} of {L} minutes each, in minutes?"),
            spin(rng, f"Each {one} is {L} minutes. ") + " " + ask_q(rng, f"How many minutes do {n} of them take?",
                                                             f"how many minutes {n} of them take"),
            ask_q(rng, f"How many minutes do {n} {many} of {L} minutes take?",
                  f"how many minutes {n} {many} of {L} minutes take"),
            spin(rng, f"{n} {many}, {L} minutes each: total time in minutes?"),
            spin(rng, f"For {ctx} I {verb} {n} {many} of {L} minutes. ") + " " +
            ask_q(rng, "How many minutes is that in total?", "how many minutes that is in total"),
            spin(rng, f"If I {verb} {n} {many} and each one is {L} minutes, how many minutes <is that|does it take>?"),
        ]
        prog = pick(rng, [f"answer {n} * {L} min", f"let each = {L} min\nanswer {n} * each"])
        expect = f"{n * L} min"
        say = says_v(rng, plural(n * L, "minute"), f"They take {plural(n * L, 'minute')}.")

    def in_hm(r2):
        return Problem(
            ask=fask(r2, "<How long is that in hours and minutes?|And in hours and minutes?|"
                         "What's the total in hours and minutes?>"),
            program=hm_prog(f"{n} * {L} min", "total"), expect=hm_record(n * L),
            say=spin(r2, f"<That's|It's> {hm(n * L)}.|{hm(n * L)}."))

    def breaks(r2):
        b = pick(r2, [5, 10, 15])
        h2, m2 = plus_min(h, m, n * L + (n - 1) * b)
        if end_mode:  # the start was given, and the program above holds it
            vs = vt(h, m)
            ask = fask(r2, f"<And with {an(b)} {b}-minute break between {many}?|"
                           f"If I rest {b} minutes between {many}, when do I finish?|"
                           f"Same start, but with {an(b)} {b}-minute break between {many}?>")
        else:
            T2, vs = ftv(r2, h, m)
            ask = fask(r2, f"<And with {an(b)} {b}-minute break between {many}, starting at {T2}?|"
                           f"If I start at {T2} and rest {b} minutes between {many}, when do I finish?>")
        return Problem(
            ask=ask,
            program=f"answer {vs} + {n} * {L} min + ({n} - 1) * {b} min", expect=vt(h2, m2),
            say=spin(r2, f"<Then you finish at|That ends at|You're done at> {rt(r2, h2, m2)}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=expect, say=say,
        follow=[in_hm, breaks] if n * L >= 60 else [breaks],
    )


@family(KIND, 1.5)
def timesheet(rng):
    k = rng.randint(3, 5)
    first = rng.randint(0, 5 - k)
    days = DAYNAMES[first:first + k]
    shifts = []
    for _ in days:
        s = rng.randint(28, 40) * 15
        e = s + rng.randint(16, 40) * 15
        shifts.append((s, e))
    total = sum(e - s for s, e in shifts)
    pad = rng.random() < 0.4
    sep = pick(rng, [" to ", "–", " until "])

    def t(x):
        return f"{x // 60:02d}:{x % 60:02d}" if pad else say_time(*divmod(x, 60))
    rows = [f"{day} {t(s)}{sep}{t(e)}" for day, (s, e) in zip(days, shifts)]
    listing = pick(rng, [", ".join(rows), and_list(rows), "; ".join(rows)])
    terms = [f"{vt(*divmod(e, 60))} - {vt(*divmod(s, 60))}" for s, e in shifts]
    asks = [
        spin(rng, f"My hours this week: {listing}. How many hours and minutes did I work in total?"),
        spin(rng, f"Add up my timesheet in hours and minutes: {listing}."),
        spin(rng, f"I worked {listing}. What's my total, in hours and minutes?"),
        spin(rng, f"How many hours and minutes is this week's timesheet? {listing}."),
        spin(rng, f"Timesheet check, no breaks to take off: {listing}. Total hours and minutes?"),
    ]
    prog = pick(rng, [f"let total = " + " + ".join(f"({x})" for x in terms) +
                      "\nanswer (hours: floor(total / 1 h), minutes: total mod 1 h in min)",
                      f"let shifts = [{', '.join(terms)}]\nlet total = sum(shifts)\n"
                      f"answer (hours: floor(total / 1 h), minutes: total mod 1 h in min)"])
    tot = f"let total = sum([{', '.join(terms)}])"

    def pay(r2):
        sign, code = pick(r2, [("€", "EUR"), ("$", "USD"), ("£", "GBP")])
        rate = r2.randint(12, 40)
        p = Fraction(total, 60) * rate
        return Problem(
            ask=fask(r2, f"<At {sign}{rate} an hour, what do I earn for that?|I'm paid {sign}{rate} per hour. "
                         f"How much is that?|And the pay at {sign}{rate} an hour?>"),
            program=f"{tot}\nanswer total / 1 h * {rate} {code}", expect=f"{vnum(p)} {code}",
            say=spin(r2, f"<That's|You earn|It comes to> {money(p, sign)}.|{money(p, sign)}."))

    def short(r2):
        goal = pick(r2, [g for g in (30, 35, 37.5, 38, 40) if g * 60 > total] or [total // 60 + 2])
        diff = Fraction(int(goal * 60) - total, 60)
        return Problem(
            ask=fask(r2, f"<How many hours short of {vnum(goal)} hours is that?|And how far am I from {vnum(goal)} "
                         f"hours?|How much more to reach {vnum(goal)} hours?>"),
            program=f"{tot}\nanswer {vnum(goal)} h - total", expect=f"{vnum(diff)} h",
            say=spin(r2, f"<You're|That's> {vnum(diff)} hours short.|{vnum(diff)} hours."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=hm_record(total),
        say=says_v(rng, hm(total), f"You worked {hm(total)}.", f"It adds up to {hm(total)}."),
        follow=[pay, short],
    )


@family(KIND, 1.5)
def race_gap(rng):
    a, b = people(rng, 2)
    race, lo, hi = pick(rng, [("marathon", 7500, 16000), ("half marathon", 3700, 8000), ("cross-country race", 1700, 3900),
                              ("triathlon", 7000, 14000)])
    t1 = rng.randint(lo, hi)
    t2 = t1 + rng.randint(5, 900)

    def say_t(x):
        h, r = divmod(x, 3600)
        mm, ss = divmod(r, 60)
        return f"{h}:{mm:02d}:{ss:02d}" if h else f"{mm}:{ss:02d}"

    def v_t(x):
        h, r = divmod(x, 3600)
        mm, ss = divmod(r, 60)
        return " + ".join(p for p in ([f"{h} h"] if h else []) + [f"{mm} min", f"{ss} s"])
    gap = t2 - t1
    whole = f"({v_t(t2)}) - ({v_t(t1)}) in s"
    secs = gap < 120 or rng.random() < 0.4
    unit = "in seconds" if secs else "in minutes and seconds"
    T1, T2 = say_t(t1), say_t(t2)
    facts = pick(rng, [f"{a} ran the {race} in {T1} and {b} in {T2}.",
                       f"In the {race}, {b} finished in {T2} and {a} in {T1}.",
                       f"{a}'s {race} time was {T1}; {b}'s was {T2}.",
                       f"Results of the {race}: {a} {T1}, {b} {T2}."])
    asks = [
        f"{facts} " + ask_q(rng, f"How far behind was {b}, {unit}?", f"how far behind {b} was, {unit}"),
        f"{facts} " + ask_q(rng, f"What was the gap, {unit}?", f"what the gap was, {unit}"),
        f"{facts} " + spin(rng, f"<By how much did {a} win|How much faster was {a}>, {unit}?"),
        ask_q(rng, f"What's the gap between {T1} and {T2}, {unit}?", f"what the gap between {T1} and {T2} is, {unit}"),
        spin(rng, f"Two finishing times: {T1} and {T2}. How much faster was the first, {unit}?"),
        spin(rng, f"By how much did {a} ({T1}) beat {b} ({T2}) in the {race}, {unit}?"),
        spin(rng, f"If {a} finished the {race} in {T1} and {b} in {T2}, how big was the gap {unit}?"),
    ]
    if secs:
        prog = pick(rng, [f"answer {whole}", f"let {a.lower()} = {v_t(t1)}\nlet {b.lower()} = {v_t(t2)}\n"
                                             f"answer {b.lower()} - {a.lower()} in s"])
        expect = f"{gap} s"
        say = says_v(rng, plural(gap, "second"), f"{b} was {plural(gap, 'second')} behind.",
                     f"{a} won by {plural(gap, 'second')}.")
    else:
        prog = f"let gap = {whole}\nanswer (minutes: floor(gap / 1 min), seconds: gap mod 1 min in s)"
        mm, ss = divmod(gap, 60)
        expect = f"(minutes: {mm}, seconds: {ss} s)"
        say = says_v(rng, f"{plural(mm, 'minute')} and {plural(ss, 'second')}",
                     f"{b} was {plural(mm, 'minute')} and {plural(ss, 'second')} behind.",
                     f"{a} won by {plural(mm, 'minute')} and {plural(ss, 'second')}.")

    def total_s(r2):
        return Problem(
            ask=fask(r2, f"<What was {a}'s time in seconds?|And {a}'s time in seconds only?|"
                         f"How many seconds is {say_t(t1)}?>"),
            program=f"answer {v_t(t1)} in s", expect=f"{t1} s",
            say=spin(r2, f"<That's|It's> {t1} seconds.|{t1} s."))

    def third(r2):
        t3 = t2 + r2.randint(10, 400)
        c = pick(r2, [p for p in people(r2, 4) if p not in (a, b)])
        g3 = t3 - t1
        return Problem(
            ask=fask(r2, f"<And {c} came in at {say_t(t3)}. How far behind {a}, in seconds?|"
                         f"{c} finished in {say_t(t3)}. Gap to {a} in seconds?>"),
            program=f"answer ({v_t(t3)}) - ({v_t(t1)}) in s", expect=f"{g3} s",
            say=spin(r2, f"<{c} was|That's> {plural(g3, 'second')} behind.|{plural(g3, 'second')}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=expect, say=say,
        follow=[total_s, third],
    )


@family(KIND, 1.5)
def parking_fee(rng):
    h1, m1 = rng.randint(6, 14), rng.choice(range(0, 60, 5))
    mins = rng.randint(8, 120) * 5
    if mins % 60 == 0:
        mins += 5
    h2, m2 = plus_min(h1, m1, mins)
    if h2 * 60 + m2 <= h1 * 60 + m1:
        h2, m2 = 23, 55
        mins = h2 * 60 + m2 - h1 * 60 - m1
    sign, code = pick(rng, [("€", "EUR"), ("$", "USD"), ("£", "GBP")])
    rate = Fraction(pick(rng, [1, 1.5, 2, 2.5, 3, 3.5, 4, 1.2, 1.8]))
    rate = Fraction(rate).limit_denominator(10)
    hours = -(-mins // 60)
    fee = hours * rate
    R = money(rate, sign)
    tst = tstyle(rng)
    A, B = ft(rng, h1, m1, style=tst), ft(rng, h2, m2, style=tst)
    asks = [
        spin(rng, f"Parking costs {R} per started hour. I parked from {A} to {B}. How much do I pay?"),
        spin(rng, f"I left the car at {A} and picked it up at {B}. Every hour or part of an hour costs {R}. "
                  f"What's the fee?"),
        ask_q(rng, f"What does parking from {A} to {B} cost at {R} for each started hour?",
              f"what parking from {A} to {B} costs at {R} for each started hour"),
        spin(rng, f"The car park charges {R} an hour, and any part of an hour counts as a full hour. In at {A}, "
                  f"out at {B}. How much?"),
        spin(rng, f"If I park at {A}, leave at {B}, and pay {R} per started hour, what's the total?"),
        spin(rng, f"<Parking is|The garage charges> {R} for every hour or part of one. ") + " " +
        ask_q(rng, f"What do I owe for {A} to {B}?", f"what I owe for {A} to {B}"),
        spin(rng, f"I was in the car park from {A} until {B}. ") + " " +
        ask_q(rng, f"At {R} per started hour, how much is that?", f"how much that is at {R} per started hour"),
        ask_q(rng, f"How much is parking from {A} to {B} if each hour, even a started one, costs {R}?",
              f"how much parking from {A} to {B} is if each hour, even a started one, costs {R}"),
    ]
    rv = vnum(rate)
    prog = pick(rng, [f"answer ceiling(({vt(h2, m2)} - {vt(h1, m1)}) / 1 h) * {rv} {code}",
                      f"let parked = {vt(h2, m2)} - {vt(h1, m1)}\nanswer ceiling(parked / 1 h) * {rv} {code}"])

    def daily_cap(r2):
        c = max(1, int(fee) - r2.randint(1, 3)) if fee > 2 else int(fee) + 5
        paid = min(fee, Fraction(c))
        return Problem(
            ask=fask(r2, f"<And if there's a daily maximum of {money(c, sign)}?|What if the most they charge in a day "
                         f"is {money(c, sign)}?>"),
            program=f"answer min(ceiling(({vt(h2, m2)} - {vt(h1, m1)}) / 1 h) * {rv} {code}, {c} {code})",
            expect=f"{vnum(paid)} {code}",
            say=spin(r2, f"<Then you pay|That makes it|It's> {money(paid, sign)}."))

    def how_long(r2):
        return Problem(
            ask=fask(r2, "<How long was I parked, in minutes?|And how many minutes was that?|"
                         "How many minutes was the car there?>"),
            program=f"answer {vt(h2, m2)} - {vt(h1, m1)}", expect=f"{mins} min",
            say=spin(r2, f"<That's|You were parked> {plural(mins, 'minute')}.|{plural(mins, 'minute')}."))

    return Problem(
        ask=pick(rng, asks), program=prog, expect=f"{vnum(fee)} {code}",
        say=says_v(rng, money(fee, sign), f"You pay {money(fee, sign)}.", f"The fee is {money(fee, sign)}.",
                   f"That's {money(fee, sign)} for the whole stay.",
                   f"You owe {money(fee, sign)}."),
        follow=[daily_cap, how_long],
        clarify=(spin(rng, f"I parked from {A} to {B}. How much do I pay?"),
                 spin(rng, "<What's the rate?|How much does the car park charge?|What does it cost per hour?>"),
                 spin(rng, f"<{R} per started hour.|It's {R} for every hour or part of one.>")),
    )

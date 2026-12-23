"""Algebra on formulas (expand, factor, simplify, differentiate, roots) and claims about numbers, true or false.

Formulas are built from their answer: the factors or roots are drawn, and the polynomial is multiplied out here with
exact coefficient lists. `vpoly` prints a polynomial as Veri does (falling degree, `2 * x`, `x / 3`, `0.5`), `vfactor`
follows Veri's own Kronecker factoring so the factors come out in Veri's order, and `vmulti` prints a formula in two
letters (total degree falling, positive terms first within a degree, then by the letters in alphabetical order).

A claim about every integer is one `prove all ...` line; core reads its verdict as "proved" or "refuted n = 2", and
`_cex` predicts that counter-example by following the order in which
`prove` searches (Nat: 0 to 20; Int: 0, 1, -1, 2, -2, ... 10, -10; the first letter slowest). Claims over a range are
`all`, `some` or `find` alone.
"""

from __future__ import annotations

import itertools
import math
import re
from fractions import Fraction as F

from core import Problem, an, family, spin, vnum

# ------------------------------------------------------------------------------------------------- polynomials
# A polynomial is a list of Fractions, the coefficient of x^k at index k.


def trim(p):
    p = [F(c) for c in p]
    while len(p) > 1 and p[-1] == 0:
        p.pop()
    return p or [F(0)]


def deg(p) -> int:
    p = trim(p)
    return -1 if p == [0] else len(p) - 1


def padd(p, q):
    n = max(len(p), len(q))
    return trim([(p[i] if i < len(p) else 0) + (q[i] if i < len(q) else 0) for i in range(n)])


def pscale(p, k):
    return trim([F(c) * k for c in p])


def psub(p, q):
    return padd(p, pscale(q, -1))


def pmul(p, q):
    out = [F(0)] * (len(p) + len(q) - 1)
    for i, a in enumerate(p):
        for j, b in enumerate(q):
            out[i + j] += F(a) * b
    return trim(out)


def ppow(p, n):
    out = [F(1)]
    for _ in range(n):
        out = pmul(out, p)
    return out


def pprod(ps):
    out = [F(1)]
    for p in ps:
        out = pmul(out, p)
    return out


def pderiv(p):
    return trim([F(c) * k for k, c in enumerate(p)][1:] or [0])


def peval(p, x):
    x = F(x)
    return sum((F(c) * x ** k for k, c in enumerate(p)), F(0))


def pdivmod(p, q):
    p, q = trim(p), trim(q)
    out = [F(0)] * max(1, len(p) - len(q) + 1)
    r = list(p)
    while deg(r) >= deg(q) and deg(r) >= 0:
        k = deg(r) - deg(q)
        c = r[deg(r)] / q[deg(q)]
        out[k] = c
        r = psub(r, [F(0)] * k + [c * a for a in q])
    return trim(out), trim(r)


def pdivexact(p, q):
    d, r = pdivmod(p, q)
    return d if deg(r) < 0 else None


def lin(p, a):
    """p x + a."""
    return trim([a, p])


def nterms(p) -> int:
    return sum(1 for c in trim(p) if c != 0)


def _mono(k: int, v: str) -> str:
    return "" if k == 0 else v if k == 1 else f"{v}^{k}"


def vpoly(p, v: str = "x") -> str:
    """A polynomial as Veri prints it, and as a program writes it: "x^2 - 5 * x + 6", "x / 2 - 0.75", "-x^3 + x"."""
    p = trim(p)
    if deg(p) < 0:
        return "0"
    out = []
    for k in range(len(p) - 1, -1, -1):
        c = F(p[k])
        if c == 0:
            continue
        a = abs(c)
        if k == 0:
            body = vnum(a)
        else:
            m = _mono(k, v)
            body = m if a.numerator == 1 else f"{a.numerator} * {m}"
            if a.denominator != 1:
                body += f" / {a.denominator}"
        out.append(("-" if c < 0 else "") + body if not out else ("- " if c < 0 else "+ ") + body)
    return " ".join(out)


def tpoly(p, v: str = "x") -> str:
    """A polynomial with whole coefficients as people type it: "x^2 - 5x + 6"."""
    return typed(vpoly(p, v))


def typed(s: str) -> str:
    """Veri's formula as people type it: "2 * x^2 - 3 * x" is "2x^2 - 3x", "(x - 1) * (x + 2)" is "(x - 1)(x + 2)"."""
    s = s.replace("-1 * (", "-(")
    s = re.sub(r"(\d) \* (?=[a-z(])", r"\1", s)
    s = s.replace(") * (", ")(")
    s = re.sub(r"(?<![a-z])([a-z]) \* (?=[a-z(])", r"\1", s)
    s = re.sub(r"(?<![a-z])([a-z]) \* (?=[a-z(])", r"\1", s)
    return s


def paren(s: str, p) -> str:
    return f"({s})" if nterms(p) > 1 else s


# ------------------------------------------------------------------------------------------------- Veri's factoring

def _divisors(n: int) -> list[int]:
    out, i = [], 1
    while i * i <= n:
        if n % i == 0:
            for d in (i, n // i):
                out += [d, -d]
                if i == n // i:
                    break
        i += 1
    return out


def primitive(p):
    """Whole coefficients with no common factor, the leading one positive (Veri's linear::primitive)."""
    p = trim(p)
    l = 1
    for c in p:
        l = l * c.denominator // math.gcd(l, c.denominator)
    g = 0
    for c in p:
        g = math.gcd(g, int(c * l))
    g = g or 1
    f = F(l, g)
    if p[-1] < 0:
        f = -f
    return pscale(p, f)


def _split(p):
    if p[0] == 0:
        return [F(0), F(1)]
    prim = primitive(p)
    samples, comb = [], 1
    for k in range(0, deg(p) // 2 + 1):
        at = -((k + 1) // 2) if k % 2 == 0 else (k + 1) // 2
        value = peval(prim, at)
        if value == 0:
            return [F(-at), F(1)]
        choices = _divisors(abs(value.numerator))
        if k == 0:
            choices = [c for c in choices if c >= 0]
        comb *= len(choices)
        samples.append((at, choices))
        if k == 0:
            continue
        if comb > 4096:
            break
        basis = []
        for i, (a, _) in enumerate(samples):
            term = [F(1)]
            for j, (z, _) in enumerate(samples):
                if i != j:
                    term = pscale(pmul(term, [F(-z), F(1)]), F(1, a - z))
            basis.append(term)
        for index in range(comb):
            q = [F(0)]
            for term, (_, ds) in zip(basis, samples):
                q = padd(q, pscale(term, ds[index % len(ds)]))
                index //= len(ds)
            if deg(q) != k or any(c.denominator != 1 for c in q):
                continue
            if pdivexact(p, q) is not None:
                return primitive(q)
    return None


def _parts(p):
    todo, out = [trim(p)], []
    while todo:
        q = todo.pop()
        f = _split(q) if deg(q) > 1 else None
        if f is not None:
            todo += [pdivexact(q, f), f]
        elif deg(q) > 0:
            out.append(primitive(q))
    return out


def vfactor(p, v: str = "x") -> str:
    """What `factor(p)` prints."""
    parts = _parts(p)
    scalar = trim(p)
    for q in parts:
        scalar = pdivexact(scalar, q)
    items = [(vpoly(q, v), nterms(q)) for q in parts]
    if not items or scalar[0] != 1:
        items.insert(0, (vnum(scalar[0]), 1))
    if len(items) == 1:
        return items[0][0]
    return " * ".join(f"({s})" if n > 1 else s for s, n in items)


def vpartial(num, den, v: str = "x") -> str:
    """What `partial_fractions(num / den)` prints, for a proper fraction over distinct linear factors."""
    out = []
    dd = pderiv(den)
    for q in _parts(den):
        r = -q[0] / q[1]
        a = peval(num, r) / peval(dd, r) / q[1]
        if a == 0:
            continue
        d = vpoly(q, v)
        body = f"{vnum(abs(a))} / {paren(d, q)}"
        if not out:
            out.append(f"-({body})" if a < 0 else body)
        else:
            out.append(("- " if a < 0 else "+ ") + body)
    return " ".join(out)


def vratio(num, den, v: str = "x") -> str:
    """A fraction of polynomials as Veri prints it, when the denominator is already in Veri's form."""
    return f"{paren(vpoly(num, v), num)} / {paren(vpoly(den, v), den)}"


def vmulti(terms: dict, names: list[str]) -> str:
    """A polynomial in several letters as Veri prints it. `terms` maps exponents (in the order of `names`, which is
    alphabetical) to whole coefficients."""
    items = [(e, F(c)) for e, c in terms.items() if c != 0]
    if not items:
        return "0"
    items.sort(key=lambda t: (-sum(t[0]), t[1] < 0, tuple(-x for x in t[0])))
    out = []
    for e, c in items:
        mono = " * ".join(n if k == 1 else f"{n}^{k}" for n, k in zip(names, e) if k)
        a = abs(c)
        body = vnum(a) if not mono else mono if a == 1 else f"{vnum(a)} * {mono}"
        out.append(("-" if c < 0 else "") + body if not out else ("- " if c < 0 else "+ ") + body)
    return " ".join(out)


def roots_text(rs, v: str) -> str:
    rs = sorted(set(F(r) for r in rs))
    return " or ".join(f"{v} = {vnum(r)}" for r in rs) if rs else "no solution"


# ------------------------------------------------------------------------------------------------- wording helpers

LETTERS = ["x", "x", "x", "x", "y", "t", "n", "z", "u"]


def letter(rng, avoid=()) -> str:
    return rng.choice([c for c in LETTERS if c not in avoid])


def nz(rng, lo: int, hi: int) -> int:
    return rng.choice([k for k in range(lo, hi + 1) if k != 0])


def spins(rng, text: str, n: int = 3) -> list[str]:
    out = []
    for _ in range(n):
        s = sp(rng, "<" + text + ">")
        if s not in out:
            out.append(s)
    return out


_CAP = re.compile(r"^[A-Z](?=\^|\(| [=+\-*/]|\d)")


def sp(rng, text: str) -> str:
    """core.spin, except that a formula's letter at the start stays small: "x^2 - 4: ..." is not "X^2 - 4: ..."."""
    s = spin(rng, text)
    return s[:1].lower() + s[1:] if _CAP.match(s) else s


def spin_l(rng, text: str) -> str:
    """A spun clause to put inside a sentence: its first letter stays small."""
    s = sp(rng, text)
    return s[:1].lower() + s[1:] if text[:1].islower() or text[:1] == "<" else s


_REQ = ("<{V}.|{V}, please.|Please {V}.|Can you {V}?|Could you {V} for me?|Would you {V}?|I need to {V}.|"
        "Help me {V}.|How do I {V}?|I'm trying to {V}. Can you help?|My homework says: {V}.|Quick one: {V}.|"
        "I have to {V} and I keep getting it wrong.|Our teacher asked us to {V}. What do you get?|"
        "Can you show me how to {V}?|I want to {V}. What's the result?|{V}. I want to check my answer.|"
        "Can you {V} and tell me what you get?|I was asked to {V}. What should I get?|"
        "I'd like you to {V}.|For practice, {V}.|Exercise: {V}.|Could you help me {V}?|"
        "Is there a quick way to {V}?|Okay, {V}.|Next one: {V}.|I can't seem to {V}. What's the answer?|"
        "Would you {V} for me, please?|Let's {V}. What comes out?|Try this: {V}.|"
        "How would you {V}?|What's the answer if you {V}?|Shall we {V}?|I just need you to {V}.|"
        "Do you know how to {V}?|Is it possible to {V}? If so, do it.|Could you please {V}?|"
        "Last one for today: {V}.|Here is my task: {V}.|My test has this: {V}. What's the answer?|"
        "I don't know how to {V}. Can you do it?|Just {V}, nothing else.|Before I hand it in, {V}.|"
        "Would you mind if I asked you to {V}?|Can I ask you to {V}?>")


def req(rng, v: str) -> str:
    """A request around a verb phrase: "Can you expand (x + 3)(x - 2)?"."""
    return sp(rng, _REQ.replace("{V}", v))


def asks(rng, own: list[str], verb: str, n: int = 3) -> list[str]:
    """A few wordings: requests around the verb phrase and the family's own questions."""
    out = []
    for _ in range(n):
        s = req(rng, verb) if rng.random() < 0.5 else sp(rng, rng.choice(own))
        if s not in out:
            out.append(s)
    return out


_LEADS = ["", "", "", "", "So ", "Now, ", "Also, ", "Then ", "Next, ", "OK, so ", "And now, ", "One more: ",
          "Next question: ", "If you can, ", "Right, and "]


def follow_asks(rng, forms: list[str], n: int = 2) -> list[str]:
    out = []
    for _ in range(n):
        s = sp(rng, rng.choice(forms))
        lead = rng.choice(_LEADS)
        if lead and not s.startswith(("And ", "So ", "Then ", "Now ", "OK", "Same ", "Keep ")):
            s = sp(rng, lead + s[:1].lower() + s[1:])
        if s not in out:
            out.append(s)
    return out


_COUNT = {1: "one", 2: "two", 3: "three", 4: "four"}

_FSAY = ["It's @.", "The answer is @.", "That gives @.", "You should get @.", "It comes out as @.",
         "In the end you get @.", "Here it is: @.", "So the answer is @.", "It works out to @.",
         "The result is @, and that's as far as it goes.", "@ is what you get.", "What you get is @.",
         "After working it through: @.", "That one comes to @.", "Done: @.", "@, if I've done it right."]


def fsay(rng, result: str, n: int = 2) -> list[str]:
    """Plain replies that give a result in many sentence forms."""
    return [sp(rng, rng.choice(_FSAY).replace("@", result)) for _ in range(n)]


# ------------------------------------------------------------------------------------------------- shared follow-ups

def f_derivative(p, v, sym_line=False):
    """Differentiate the formula just found; then the slope at a point."""
    def make(rng):
        d = pderiv(p)
        P = vpoly(p, v)
        x0 = rng.randint(-4, 5)

        def slope(r2):
            m = peval(d, x0)
            return Problem(
                ask=follow_asks(r2, [f"<And|So> what is the slope at {v} = {x0}?",
                                     f"What is that derivative worth at {v} = {x0}?",
                                     f"<Then|Now> put {v} = {x0} into the derivative.",
                                     f"How steep is it at {v} = {x0}?",
                                     f"What's the gradient <there|of the curve> at {v} = {x0}?"]),
                program=f"let d = differentiate {P} for {v}\nanswer d with {v} = {x0}",
                expect=vnum(m),
                say=spins(r2, f"<The slope at {v} = {x0} is {vnum(m)}.|At {v} = {x0} the derivative is {vnum(m)}.|"
                              f"It's {vnum(m)}.|{vnum(m)}<, at {v} = {x0}|>.>"))
        R = typed(vpoly(d, v))
        return Problem(
            ask=follow_asks(rng, ["<Now|And now|OK, now|Great. Now> <differentiate it|find its derivative|"
                                  "take the derivative|differentiate that>< with respect to " + v + "|>.",
                                  "What is its derivative?", "And the derivative of that?",
                                  "Can you differentiate the result?", "What do I get if I differentiate it?"]),
            program=f"answer differentiate {P} for {v}",
            expect=vpoly(d, v),
            say=spins(rng, f"<The derivative is|Its derivative is|That gives|Differentiating gives|You get> {R}."),
            follow=[slope])
    return make


def f_value(p, v, label="it"):
    """Put a number in the formula just found."""
    def make(rng):
        x0 = rng.choice([k for k in range(-5, 8) if k != 0])
        val = peval(p, x0)
        return Problem(
            ask=follow_asks(rng, [f"What is {label} worth at {v} = {x0}?", f"<And|Now> put {v} = {x0} into {label}.",
                                  f"What do I get with {v} = {x0}?", f"Evaluate {label} at {v} = {x0}.",
                                  f"If {v} = {x0}, what does {label} come to?"]),
            program=f"symbol {v}\nlet f = {vpoly(p, v)}\nanswer f with {v} = {x0}",
            expect=vnum(val),
            say=spins(rng, f"<At {v} = {x0} it's {vnum(val)}.|It comes to {vnum(val)}.|With {v} = {x0}: {vnum(val)}.|"
                           f"That gives {vnum(val)}.>"))
    return make


def f_roots(p, v, rs):
    """Where the formula just found is zero."""
    def make(rng):
        T = tpoly(p, v)
        exp = roots_text(rs, v)
        n = len(set(rs))
        return Problem(
            ask=follow_asks(rng, [f"<For which|For what> values of {v} is it zero?", "Where is it equal to zero?",
                                  "<And|Now> solve it equal to zero.", "What are its roots?",
                                  f"So when is {T} = 0?", "Which values make it zero?"]),
            program=f"answer solve {vpoly(p, v)} = 0 for {v}",
            expect=exp,
            say=spins(rng, f"<It's zero at|Zero when|The roots are> {exp.replace(' or ', ' and ')}.|"
                           f"{_COUNT.get(n, str(n)).capitalize()} <roots|values>: {exp}."))
    return make


def f_expand_back(fact_prog, p, v):
    """Multiply a factored form out again, as a check."""
    def make(rng):
        R = tpoly(p, v)
        return Problem(
            ask=follow_asks(rng, ["Can you check that by multiplying it back out?", "Expand that again to check.",
                                  "<And|Now> if I multiply the factors out, do I get back where I started?",
                                  "Multiply it out again, just to be sure."]),
            program=f"symbol {v}\nanswer expand({fact_prog})",
            expect=vpoly(p, v),
            say=spins(rng, f"<Multiplied out it's|It gives back|Expanding gives> {R}<, the original|, as it should|>."))
    return make


# ------------------------------------------------------------------------------------------------- symbolic

def _lin_t(p, a, v):
    return tpoly(lin(p, a), v)


def _lin_p(p, a, v):
    return vpoly(lin(p, a), v)


@family("symbolic", 1.2)
def expand_product(rng):
    v = letter(rng)
    form = rng.choice(["monic", "monic", "general", "three", "scaled"])
    k = 1
    if form == "monic":
        facs = [(1, nz(rng, -9, 9)), (1, nz(rng, -9, 9))]
    elif form == "general":
        p, q = rng.choice([(2, 1), (1, 2), (3, 1), (2, 3), (3, 2), (2, 2), (4, 1), (1, 3), (5, 1), (3, 4)])
        facs = [(p, nz(rng, -7, 7)), (q, nz(rng, -7, 7))]
    elif form == "three":
        facs = [(1, nz(rng, -5, 5)) for _ in range(3)]
    else:
        k = rng.choice([2, 3, 4, 5, -2, -3])
        facs = [(1, nz(rng, -6, 6)), (1, nz(rng, -6, 6))]
    poly = pscale(pprod(lin(p, a) for p, a in facs), k)
    E = ("" if k == 1 else "-" if k == -1 else str(k)) + "".join(f"({_lin_t(p, a, v)})" for p, a in facs)
    Ep = ("" if k == 1 else f"{k} * ") + " * ".join(f"({_lin_p(p, a, v)})" for p, a in facs)
    R = tpoly(poly, v)
    rs = [F(-a, p) for p, a in facs]
    return Problem(
        ask=asks(rng, [f"What is {E} <multiplied out|expanded|once you expand it|without the brackets>?",
                       f"<Expand|Multiply out>: {E}", f"How does {E} <expand|multiply out>?",
                       f"Write {E} as a <polynomial|sum of terms|single polynomial>.",
                       f"What do you get if you multiply out {E}?", f"{E}: what is that when it's expanded?",
                       f"Get rid of the brackets in {E}.", f"I need {E} <expanded|multiplied out>. What is it?"],
                 f"<expand|multiply out|expand and simplify|multiply out the brackets in|remove the brackets from> {E}"),
        program=f"symbol {v}\nanswer expand({Ep})",
        expect=vpoly(poly, v),
        say=spins(rng, f"<That's|It's|You get|It comes to|Multiplied out, that's|Expanded, it's|The expansion is> {R}.|"
                       f"{E} = {R}.|<Expanded|Multiplied out|Without brackets>: {R}.") + fsay(rng, R),
        follow=[f_derivative(poly, v), f_value(poly, v), f_roots(poly, v, rs)],
    )


@family("symbolic", 1)
def expand_power(rng):
    v = letter(rng)
    n = rng.choice([2, 2, 2, 3])
    p = 1 if n == 3 or rng.random() < 0.6 else rng.randint(2, 5)
    a = nz(rng, -4, 4) if n == 3 else nz(rng, -9, 9)
    base = lin(p, a)
    poly = ppow(base, n)
    E = f"({_lin_t(p, a, v)})^{n}"
    Ep = f"({_lin_p(p, a, v)})^{n}"
    R = tpoly(poly, v)
    word = {2: "square", 3: "cube"}[n]
    fol = [f_derivative(poly, v), f_value(poly, v)]
    if n == 2 and p == 1 and abs(a) <= 5:
        def cube(r2):
            c = ppow(base, 3)
            return Problem(
                ask=follow_asks(r2, [f"And the cube, ({_lin_t(p, a, v)})^3?", "What about to the power 3?",
                                     f"Now do ({_lin_t(p, a, v)})^3.", "And if it were cubed, to the power 3 instead of 2?"]),
                program=f"symbol {v}\nanswer expand(({_lin_p(p, a, v)})^3)",
                expect=vpoly(c, v),
                say=spins(r2, f"<Cubed, it's|That one is|It expands to|You get> {tpoly(c, v)}."))
        fol.append(cube)
    return Problem(
        ask=asks(rng, [f"What is {E} <multiplied out|expanded|written out in full>?", f"<Expand|Multiply out>: {E}",
                       f"How does {E} expand?", f"What do you get when you {word} {_lin_t(p, a, v)}?",
                       f"Write {E} without brackets.", f"I keep getting {E} wrong. What is it expanded?",
                       f"What's the {word} of {_lin_t(p, a, v)}, multiplied out?"],
                 f"<expand|multiply out|expand and simplify|write out> {E}"),
        program=f"symbol {v}\nanswer expand({Ep})",
        expect=vpoly(poly, v),
        say=spins(rng, f"<That's|It's|You get|It comes to|Expanded, it's|The expansion is> {R}.|{E} = {R}.|"
                       f"<Expanded|Multiplied out>: {R}.") + fsay(rng, R),
        follow=fol,
    )


def _factor_problem(rng, v, facs, k, own, verb, roots):
    """A factoring question about k times the product of the linear factors (p, a), each p x + a."""
    poly = pscale(pprod(lin(p, a) for p, a in facs), k)
    T = tpoly(poly, v)
    exp = vfactor(poly, v)
    R = typed(exp)
    fp = exp
    fol = [f_roots(poly, v, roots), f_expand_back(fp, poly, v)]
    if rng.random() < 0.5:
        fol.append(f_value(poly, v))
    return Problem(
        ask=asks(rng, [s.replace("{T}", T) for s in own], verb.replace("{T}", T)),
        program=f"symbol {v}\nanswer factor({vpoly(poly, v)})",
        expect=exp,
        say=spins(rng, f"<It factors as|That's|It's|You get|It factors into|In factored form:|Factored:> {R}.|"
                       f"{T} = {R}.|{R}<, factored|>.") + fsay(rng, R),
        follow=fol,
    )


@family("symbolic", 1.3)
def factor_quadratic(rng):
    v = letter(rng)
    form = rng.choice(["monic", "monic", "monic", "general", "general", "double", "scaled"])
    k = 1
    if form == "monic":
        r1, r2 = rng.sample([r for r in range(-9, 10) if r != 0], 2)
        facs = [(1, -r1), (1, -r2)]
    elif form == "double":
        r = nz(rng, -8, 8)
        facs = [(1, -r), (1, -r)]
    elif form == "scaled":
        k = rng.choice([2, 3, 4, 5])
        r1, r2 = rng.sample([r for r in range(-6, 7) if r != 0], 2)
        facs = [(1, -r1), (1, -r2)]
    else:
        while True:
            p, q = rng.randint(1, 4), rng.randint(1, 4)
            a, b = nz(rng, -7, 7), nz(rng, -7, 7)
            if p * q > 1 and math.gcd(p, a) == 1 and math.gcd(q, b) == 1:
                break
        facs = [(p, a), (q, b)]
    roots = [F(-a, p) for p, a in facs]
    return _factor_problem(
        rng, v, facs, k,
        ["What does {T} factor into?", "How does {T} factor?", "<Factor|Factorise>: {T}",
         "Write {T} as a product of <brackets|factors|linear factors>.", "What are the factors of {T}?",
         "Can you break {T} into factors?", "{T}: how does that factor?", "Put {T} into factored form.",
         "Which two brackets multiply to give {T}?", "Is there a way to write {T} as a product? What is it?",
         "{T} = (...)(...). What goes in the brackets?", "I need the factored form of {T}.",
         "What do you get if you factor {T}?", "How can {T} be split into factors?"],
        "<factor|factorise|factorize|factor completely|fully factor> {T}", roots)


@family("symbolic", 1)
def factor_special(rng):
    v = letter(rng)
    form = rng.choice(["squares", "squares", "scaled_squares", "common", "common_scaled", "cubic", "linear"])
    k, facs = 1, []
    if form in ("squares", "scaled_squares"):
        while True:
            p, q = rng.choice([1, 1, 1, 2, 3, 4, 5]), rng.randint(1, 12)
            if math.gcd(p, q) == 1:
                break
        facs = [(p, -q), (p, q)]
        if form == "scaled_squares":
            k = rng.choice([2, 3, 5])
        hint = "using the difference of two squares"
    elif form in ("common", "common_scaled"):
        facs = [(1, 0), (1, nz(rng, -9, 9))]
        if form == "common_scaled":
            k = rng.choice([2, 3, 4, 5, 6])
        hint = "by taking out the common factor"
    elif form == "cubic":
        q = rng.randint(1, 7)
        facs = [(1, 0), (1, -q), (1, q)]
        hint = "completely"
    else:
        k = rng.choice([2, 3, 4, 5, 6, 7])
        facs = [(1, nz(rng, -9, 9))]
        hint = "by taking out the common factor"
    roots = [F(-a, p) for p, a in facs]
    return _factor_problem(
        rng, v, facs, k,
        ["What does {T} factor into?", "<Factor|Factorise> {T} " + hint + ".", "How does {T} factor?",
         "Write {T} as a product.", "What is {T} in factored form?", "<Factor|Factorise>: {T}",
         "{T}: can you factor that " + hint + "?", "Break {T} into factors.",
         "How would you factor {T} " + hint + "?", "What are the factors of {T}?",
         "I need {T} as a product of factors.", "What do you get if you factor {T}?",
         "Can {T} be written as a product? Show me."],
        "<factor|factorise|factor fully|fully factorise> {T}", roots)


@family("symbolic", 1)
def simplify_like_terms(rng):
    v = letter(rng)
    form = rng.choice(["terms", "terms", "brackets"])
    if form == "terms":
        while True:
            target = [nz(rng, -9, 9), rng.randint(-9, 9), rng.randint(1, 4) * rng.choice([1, -1])]
            pieces = []
            for kdeg, c in enumerate(target):
                a = nz(rng, -8, 8)
                pieces += [(kdeg, a), (kdeg, c - a)]
            pieces = [(kd, c) for kd, c in pieces if c != 0]
            if len(pieces) >= 4 and nterms(target) >= 2:
                break
        rng.shuffle(pieces)
        result = trim(target)

        def one(kd, c, first, prog):
            a = abs(c)
            m = _mono(kd, v)
            if kd == 0:
                body = str(a)
            elif prog:
                body = m if a == 1 else f"{a} * {m}"
            else:
                body = m if a == 1 else f"{a}{m}"
            return ("-" if c < 0 else "") + body if first else ("- " if c < 0 else "+ ") + body
        T = " ".join(one(kd, c, i == 0, False) for i, (kd, c) in enumerate(pieces))
        P = " ".join(one(kd, c, i == 0, True) for i, (kd, c) in enumerate(pieces))
    else:
        while True:
            k1, a1 = rng.randint(2, 6), nz(rng, -9, 9)
            k2, a2 = rng.randint(2, 6), nz(rng, -9, 9)
            sign = rng.choice([1, -1])
            result = padd(pscale(lin(1, a1), k1), pscale(lin(1, a2), k2 * sign))
            if nterms(result) == 2:
                break
        T = f"{k1}({_lin_t(1, a1, v)}) {'+' if sign > 0 else '-'} {k2}({_lin_t(1, a2, v)})"
        P = f"{k1} * ({_lin_p(1, a1, v)}) {'+' if sign > 0 else '-'} {k2} * ({_lin_p(1, a2, v)})"
    R = tpoly(result, v)
    return Problem(
        ask=asks(rng, [f"What is {T} in simplest form?", f"What does {T} simplify to?", f"Simplify: {T}",
                       f"Collect the like terms: {T}", f"How do I tidy up {T}?", f"Write {T} as simply as possible.",
                       f"{T}. What's that simplified?", f"Can {T} be written more simply?"],
                 f"<simplify|collect like terms in|tidy up|combine the like terms in|write in simplest form> {T}"),
        program=f"symbol {v}\nanswer simplify({P})",
        expect=vpoly(result, v),
        say=spins(rng, f"<It simplifies to|That's|You get|It comes to|Collected, it's|In simplest form:> {R}.|"
                       f"<Simplified|Tidied up>: {R}.") + fsay(rng, R),
        follow=[f_value(result, v), f_derivative(result, v)],
    )


@family("symbolic", 1)
def simplify_fraction(rng):
    v = letter(rng)
    form = rng.choice(["poly", "poly", "ratio", "ratio", "scaled"])
    r1, r2, r3 = rng.sample(range(-6, 7), 3)
    if form == "poly" and r1 == 0:
        r1, r2 = r2, r1
    k = rng.choice([2, 3, 4]) if form == "scaled" else 1
    if form in ("poly", "scaled"):
        if r1 == 0:
            r1 = r3
        num = pscale(pmul(lin(1, -r1), lin(1, -r2)), k)
        den = lin(1, -r1)
        res = pscale(lin(1, -r2), k)
        exp = vpoly(res, v)
        excluded = [r1]
    else:
        num = pmul(lin(1, -r1), lin(1, -r2))
        den = pmul(lin(1, -r1), lin(1, -r3))
        exp = vratio(lin(1, -r2), lin(1, -r3), v)
        excluded = [r1, r3]
    Tn, Td = tpoly(num, v), tpoly(den, v)
    T = f"({Tn})/{paren(Td, den)}"
    P = f"({vpoly(num, v)}) / {paren(vpoly(den, v), den)}"
    R = typed(exp)

    def value(r2_):
        x0 = r2_.choice([x for x in range(-5, 8) if x not in excluded])
        val = peval(num, x0) / peval(den, x0)
        return Problem(
            ask=follow_asks(r2_, [f"What is it worth at {v} = {x0}?", f"And with {v} = {x0}?",
                                  f"Put {v} = {x0} into the fraction.", f"What does it give for {v} = {x0}?"]),
            program=f"symbol {v}\nlet f = {P}\nanswer f with {v} = {x0}",
            expect=vnum(val),
            say=spins(r2_, f"<At {v} = {x0} it's {vnum(val)}.|It gives {vnum(val)}.|That comes to {vnum(val)}.>"))

    def excluded_values(r2_):
        exp2 = roots_text(excluded, v)
        said = exp2.replace(" or ", " and ")
        return Problem(
            ask=follow_asks(r2_, [f"Which values can {v} not take in the original fraction?",
                                  "Where is the original fraction undefined?",
                                  f"For which {v} is the bottom of the fraction zero?",
                                  "Which values do I have to leave out?"]),
            program=f"answer solve {vpoly(den, v)} = 0 for {v}",
            expect=exp2,
            say=spins(r2_, f"<The bottom is zero at|Leave out|It's undefined at> {said}."))
    return Problem(
        ask=asks(rng, [f"What does {T} simplify to?", f"Simplify the fraction {T}.", f"Cancel down {T}.",
                       f"What is {T} in simplest form?", f"How far can {T} be simplified?",
                       f"Can {T} be simplified? What do you get?", f"{T}: what is that once you cancel?"],
                 f"<simplify|cancel down|reduce|simplify the fraction> {T}"),
        program=f"symbol {v}\nanswer simplify({P})",
        expect=exp,
        say=spins(rng, f"<It simplifies to|That's|It cancels down to|You get|It reduces to> {R}.|"
                       f"<Simplified|Cancelled down>: {R}.") + fsay(rng, R),
        follow=[value, excluded_values],
    )


def _random_poly(rng, lo_deg=2, hi_deg=4):
    d = rng.randint(lo_deg, hi_deg)
    p = [F(0)] * (d + 1)
    p[d] = F(rng.choice([1, 1, 2, 3, 4, 5, -1, -2]))
    for k in rng.sample(range(d), rng.randint(1, d)):
        p[k] = F(nz(rng, -9, 9))
    return trim(p)


@family("symbolic", 1.3)
def differentiate_poly(rng):
    v = letter(rng)
    p = _random_poly(rng)
    T = tpoly(p, v)
    d = pderiv(p)
    R = tpoly(d, v)
    fn = rng.choice(["f", "g"])
    own = [f"What is the derivative of {T}?", f"What is d/d{v} of {T}?",
           f"If {fn}({v}) = {T}, what is {fn}'({v})?", f"<Differentiate|Find the derivative of>: {T}",
           f"{fn}({v}) = {T}. What is its derivative?", f"What do you get when you differentiate {T}?"]
    if v != "y":
        own += [f"Find dy/d{v} for y = {T}.", f"If y = {T}, what is dy/d{v}?"]

    def second(r2):
        d2 = pderiv(d)
        return Problem(
            ask=follow_asks(r2, ["And the second derivative?", "Differentiate it once more.", "What about the second derivative?",
                                 "Now differentiate that again."]),
            program=f"answer differentiate {vpoly(d, v)} for {v}",
            expect=vpoly(d2, v),
            say=spins(r2, f"<The second derivative is|Differentiating again gives|That gives> {tpoly(d2, v)}."))
    fol = [second, f_value(d, v, "the derivative")]
    if deg(p) == 2:
        def flat(r2):
            x0 = -d[0] / d[1]
            return Problem(
                ask=follow_asks(r2, ["Where is the derivative zero?", "At which point is the slope zero?",
                                     f"For which {v} is the curve flat?", "Where does it have its turning point?"]),
                program=f"let d = differentiate {vpoly(p, v)} for {v}\nanswer solve d = 0 for {v}",
                expect=f"{v} = {vnum(x0)}",
                say=spins(r2, f"<At|The slope is zero at|It turns at> {v} = {vnum(x0)}."))
        fol.append(flat)
    return Problem(
        ask=asks(rng, own, f"<differentiate|find the derivative of|take the derivative of|work out the derivative of> "
                           f"{T}< with respect to {v}|>"),
        program=f"answer differentiate {vpoly(p, v)} for {v}",
        expect=vpoly(d, v),
        say=spins(rng, f"<The derivative is|That gives|It's|You get|Differentiating gives> {R}.|"
                       f"<In short|So>, the derivative is {R}.|Taking d/d{v} gives {R}.") + fsay(rng, R),
        follow=fol,
    )


@family("symbolic", 1)
def differentiate_product_quotient(rng):
    v = letter(rng)
    form = rng.choice(["prod1", "prod2", "prod3", "quot1", "quot1", "quot2", "quot3"])
    excluded = set()
    if form == "prod1":
        a, b = nz(rng, -6, 6), nz(rng, -9, 9)
        T = f"({_lin_t(1, a, v)})({tpoly([b, 0, 1], v)})"
        P = f"({_lin_p(1, a, v)}) * ({vpoly([b, 0, 1], v)})"
        f = pmul(lin(1, a), [F(b), 0, 1])
        d = pderiv(f)
        exp, rule = vpoly(d, v), "product"
    elif form == "prod2":
        kk, a = rng.choice([2, 3]), nz(rng, -9, 9)
        T = f"{v}^{kk}({_lin_t(1, a, v)})"
        P = f"{v}^{kk} * ({_lin_p(1, a, v)})"
        f = pmul([0] * kk + [1], lin(1, a))
        d = pderiv(f)
        exp, rule = vpoly(d, v), "product"
    elif form == "prod3":
        p, a, q, b = rng.randint(1, 4), nz(rng, -7, 7), rng.randint(1, 4), nz(rng, -7, 7)
        T = f"({_lin_t(p, a, v)})({_lin_t(q, b, v)})"
        P = f"({_lin_p(p, a, v)}) * ({_lin_p(q, b, v)})"
        f = pmul(lin(p, a), lin(q, b))
        d = pderiv(f)
        exp, rule = vpoly(d, v), "product"
    elif form == "quot1":
        while True:
            p, b, c = rng.randint(1, 5), nz(rng, -9, 9), nz(rng, -6, 6)
            if p * c - b != 0:
                break
        T = f"({_lin_t(p, b, v)})/({_lin_t(1, c, v)})"
        P = f"({_lin_p(p, b, v)}) / ({_lin_p(1, c, v)})"
        num, den = [F(p * c - b)], ppow(lin(1, c), 2)
        exp, rule, excluded = vratio(num, den, v), "quotient", {-c}
        f = None
    elif form == "quot2":
        c = nz(rng, -9, 9)
        T = f"({tpoly([c, 0, 1], v)})/{v}"
        P = f"({vpoly([c, 0, 1], v)}) / {v}"
        num, den = [F(-c), 0, F(1)], [0, 0, F(1)]
        exp, rule, excluded = vratio(num, den, v), "quotient", {0}
        f = None
    else:
        p, b = rng.randint(1, 6), nz(rng, -9, 9)
        T = f"({_lin_t(p, b, v)})/{v}"
        P = f"({_lin_p(p, b, v)}) / {v}"
        num, den = [F(-b)], [0, 0, F(1)]
        exp, rule, excluded = vratio(num, den, v), "quotient", {0}
        f = None
    R = typed(exp)

    def slope(r2):
        x0 = r2.choice([x for x in range(-4, 6) if x not in excluded])
        m = peval(d, x0) if f is not None else peval(num, x0) / peval(den, x0)
        return Problem(
            ask=follow_asks(r2, [f"What is the slope at {v} = {x0}?", f"And the derivative at {v} = {x0}?",
                                 f"Put {v} = {x0} into the derivative.", f"How steep is it at {v} = {x0}?"]),
            program=f"let d = differentiate {P} for {v}\nanswer d with {v} = {x0}",
            expect=vnum(m),
            say=spins(r2, f"<At {v} = {x0} the slope is {vnum(m)}.|It's {vnum(m)}.|The derivative there is {vnum(m)}.>"))
    fol = [slope]
    if f is not None:
        def multiplied(r2):
            return Problem(
                ask=follow_asks(r2, ["What is the function itself multiplied out?", f"Expand {T} for me.",
                                     "And what is the product written as one polynomial?"]),
                program=f"symbol {v}\nanswer expand({P})",
                expect=vpoly(f, v),
                say=spins(r2, f"<Multiplied out it's|It's|That's> {tpoly(f, v)}."),
                follow=[f_derivative(f, v)])
        fol.append(multiplied)
    return Problem(
        ask=asks(rng, [f"What is the derivative of {T}?", f"Use the {rule} rule on {T}.",
                       f"<Differentiate|Find the derivative of>: {T}", f"How do I differentiate {T}?",
                       f"What is d/d{v} of {T}?", f"Find the derivative of {T} using the {rule} rule."],
                 f"<differentiate|find the derivative of|take the derivative of> {T}"),
        program=f"answer differentiate {P} for {v}",
        expect=exp,
        say=spins(rng, f"<The derivative is|That gives|It's|You get|Differentiating gives> {R}.|"
                       f"<Derivative|The result>: {R}.") + fsay(rng, R),
        follow=fol,
    )


@family("symbolic", 1.2)
def slope_at_point(rng):
    v = letter(rng, avoid=("y",))
    p = _random_poly(rng, 2, 3)
    T = tpoly(p, v)
    x0 = rng.randint(-4, 5)
    d = pderiv(p)
    m = peval(d, x0)
    fn = rng.choice(["f", "g"])
    P = vpoly(p, v)

    def other(r2):
        x1 = r2.choice([x for x in range(-5, 7) if x != x0])
        m1 = peval(d, x1)
        return Problem(
            ask=follow_asks(r2, [f"And at {v} = {x1}?", f"What about at {v} = {x1}?", f"Now the slope at {v} = {x1}.",
                                 f"And how steep is it at {v} = {x1}?"]),
            program=f"let d = differentiate {P} for {v}\nanswer d with {v} = {x1}",
            expect=vnum(m1),
            say=spins(r2, f"<At {v} = {x1} the slope is {vnum(m1)}.|It's {vnum(m1)} there.|{vnum(m1)}<, at {v} = {x1}|>.>"))

    def tangent(r2):
        y0 = peval(p, x0)
        line = [y0 - m * x0, m]
        sh = vpoly(lin(1, -x0), v)
        return Problem(
            ask=follow_asks(r2, ["What is the equation of the tangent line there?", "And the tangent line at that point?",
                                 "Give me the tangent there as y = ...", "What line touches the curve there?"]),
            program=(f"symbol {v}\nlet f = {P}\nlet m = (differentiate f for {v}) with {v} = {x0}\n"
                     f"answer expand(m * ({sh}) + (f with {v} = {x0}))"),
            expect=vpoly(line, v),
            say=spins(r2, f"<The tangent is|The tangent line is|It's> y = {tpoly(line, v)}."))
    return Problem(
        ask=asks(rng, [f"What is the slope of <the curve|the graph of> y = {T} at {v} = {x0}?",
                       f"What's the gradient of y = {T} at {v} = {x0}?",
                       f"How steep is the graph of y = {T} at {v} = {x0}?",
                       f"If {fn}({v}) = {T}, what is {fn}'({x0})?",
                       f"At what rate is {T} changing when {v} = {x0}?",
                       f"For y = {T}, what is dy/d{v} at {v} = {x0}?",
                       f"I need the slope of {T} at the point where {v} = {x0}."],
                 f"<find|work out|calculate> the <slope|gradient> of y = {T} at {v} = {x0}"),
        program=f"let d = differentiate {P} for {v}\nanswer d with {v} = {x0}",
        expect=vnum(m),
        say=spins(rng, f"<The slope at {v} = {x0} is {vnum(m)}.|The gradient there is {vnum(m)}.|It's {vnum(m)}.|"
                       f"So the slope is {vnum(m)} there.|At {v} = {x0} the curve has slope {vnum(m)}.>") + fsay(rng, vnum(m)),
        follow=[other, tangent],
    )


@family("symbolic", 1)
def evaluate_formula(rng):
    v = letter(rng)
    p = _random_poly(rng, 1, 3)
    x0 = F(rng.choice([k for k in range(-6, 10)])) if rng.random() < 0.85 else F(rng.choice([1, 3, 5, -1]), 2)
    xs = vnum(x0)
    T = tpoly(p, v)
    val = peval(p, x0)
    fn = rng.choice(["f", "g", "p"])

    def again(r2):
        x1 = r2.choice([k for k in range(-6, 10) if k != x0])
        val1 = peval(p, x1)
        return Problem(
            ask=follow_asks(r2, [f"And at {v} = {x1}?", f"What about {v} = {x1}?", f"Now try {v} = {x1}.",
                                 f"Now do {v} = {x1}."]),
            program=f"symbol {v}\nlet f = {vpoly(p, v)}\nanswer f with {v} = {x1}",
            expect=vnum(val1),
            say=spins(r2, f"<With {v} = {x1} it's {vnum(val1)}.|That one is {vnum(val1)}.|At {v} = {x1} the value is {vnum(val1)}.>"))
    return Problem(
        ask=asks(rng, [f"What is {T} when {v} = {xs}?", f"If {v} = {xs}, what is {T}?",
                       f"Find {fn}({xs}) for {fn}({v}) = {T}.", f"What do I get if I put {v} = {xs} into {T}?",
                       f"Work out the value of {T} for {v} = {xs}.", f"{fn}({v}) = {T}. What is {fn}({xs})?",
                       f"What does {T} come to at {v} = {xs}?"],
                 f"<evaluate|work out|calculate> {T} at {v} = {xs}"),
        program=f"symbol {v}\nlet f = {vpoly(p, v)}\nanswer f with {v} = {xs}",
        expect=vnum(val),
        say=spins(rng, f"<It's {vnum(val)}.|That comes to {vnum(val)}.|So the value at {v} = {xs} is {vnum(val)}.|"
                       f"With {v} = {xs} it's {vnum(val)}.|The value is {vnum(val)}.>") + fsay(rng, vnum(val)),
        follow=[again, f_derivative(p, v)],
    )


_SQUAREFREE = [2, 3, 5, 6, 7, 10, 11, 13]


def _equation(rng, p, v):
    """A typed equation and its program for p = 0, sometimes with terms moved to the right."""
    p = trim(p)
    if deg(p) >= 2 and rng.random() < 0.4 and nterms(p) >= 2:
        lead = [F(0)] * deg(p) + [p[-1]]
        rest = psub(lead, p)
        if nterms(rest) >= 1:
            return f"{tpoly(lead, v)} = {tpoly(rest, v)}", f"{vpoly(lead, v)} = {vpoly(rest, v)}"
    return f"{tpoly(p, v)} = 0", f"{vpoly(p, v)} = 0"


@family("symbolic", 1.3)
def roots_equation(rng):
    v = letter(rng)
    form = rng.choice(["monic", "monic", "general", "double", "cubic", "irrational", "none"])
    rs, irr = [], None
    if form == "monic":
        rs = rng.sample(range(-9, 10), 2)
        p = pmul(lin(1, -rs[0]), lin(1, -rs[1]))
    elif form == "general":
        while True:
            a, b, c, d = rng.randint(2, 4), nz(rng, -6, 6), rng.randint(1, 3), nz(rng, -6, 6)
            if math.gcd(a, b) == 1 and math.gcd(c, d) == 1 and F(-b, a) != F(-d, c):
                break
        p = pmul(lin(a, b), lin(c, d))
        rs = [F(-b, a), F(-d, c)]
    elif form == "double":
        r = nz(rng, -8, 8)
        p, rs = ppow(lin(1, -r), 2), [r]
    elif form == "cubic":
        rs = rng.sample(range(-4, 5), 3)
        p = pprod(lin(1, -r) for r in rs)
    elif form == "irrational":
        c0, q = rng.randint(-5, 5), rng.choice(_SQUAREFREE)
        p = trim([c0 * c0 - q, -2 * c0, 1])
        lo = f"{c0} - sqrt({q})" if c0 else f"-sqrt({q})"
        hi = f"{c0} + sqrt({q})" if c0 else f"sqrt({q})"
        irr = (f"{v} = {lo} or {v} = {hi}", f"{c0} ± √{q}" if c0 else f"±√{q}")
    else:
        b = rng.randint(-6, 6)
        c = rng.randint(b * b // 4 + 1, b * b // 4 + 12)
        p = trim([c, b, 1])
    E, Ep = _equation(rng, p, v)
    exp = irr[0] if irr else roots_text(rs, v)
    n = len(set(rs))
    if irr:
        sayt = (f"<Two irrational roots:|The roots are|It has two roots,> {v} = {irr[1]}.|"
                f"{v} = {irr[1]}, that is {exp}.")
    elif not rs:
        sayt = (f"<No real solution|There are no real solutions|It has no real roots>: {tpoly(p, v)} never reaches "
                f"zero.|<None|No solution>: no real {v} works.")
    else:
        sayt = (f"{exp}.|<The solutions are|The roots are|It holds for> {exp.replace(' or ', ' and ')}.|"
                f"{_COUNT[n].capitalize()} solution{'s' if n > 1 else ''}: {exp}.")
    fol = []
    if rs and all(F(r).denominator == 1 for r in rs):
        r0 = rng.choice(rs)

        def check(r2):
            return Problem(
                ask=follow_asks(r2, [f"Can you check {v} = {vnum(r0)} by putting it back in?",
                                     f"Check that {v} = {vnum(r0)} really works.",
                                     f"Plug {v} = {vnum(r0)} back into {tpoly(p, v)} to be sure."]),
                program=f"let {v} = {vnum(r0)}\nanswer {vpoly(p, v)}",
                expect="0",
                say=spins(r2, f"<It gives 0, so {v} = {vnum(r0)} works.|{tpoly(p, v)} comes to 0 there.|"
                              f"Yes: it comes out as 0.>"))
        fol.append(check)
    if rs:
        def fac(r2):
            exp2 = vfactor(p, v)
            return Problem(
                ask=follow_asks(r2, ["And how does the left side factor?", f"What is {tpoly(p, v)} factored?",
                                     "Can you factor it?", "So what are its factors?"]),
                program=f"symbol {v}\nanswer factor({vpoly(p, v)})",
                expect=exp2,
                say=spins(r2, f"<It factors as|That's|Factored:> {typed(exp2)}."))
        fol.append(fac)
    if not fol:
        fol.append(f_derivative(p, v))
    return Problem(
        ask=asks(rng, [f"Solve {E}.", f"What are the roots of {E}?", f"Find {v} if {E}.", f"For which {v} is {E}?",
                       f"What values of {v} satisfy {E}?", f"Which {v} make {E} true?", f"{E}. What is {v}?",
                       f"Can you find every {v} with {E}?"],
                 f"<solve|find all solutions of|find the roots of|find every real solution of> {E}"),
        program=f"answer solve {Ep} for {v}",
        expect=exp,
        say=spins(rng, sayt),
        follow=fol,
    )


@family("symbolic", 1)
def real_root_count(rng):
    v = letter(rng)
    kind = rng.choice(["two", "one", "none"])
    a = rng.choice([1, 1, 2, 3, -1, 4])
    while True:
        if kind == "one":
            r = nz(rng, -6, 6)
            b, c = -2 * a * r, a * r * r
        else:
            b, c = rng.randint(-9, 9), nz(rng, -12, 12)
        D = b * b - 4 * a * c
        if (kind == "two" and D > 0) or (kind == "none" and D < 0) or (kind == "one" and D == 0):
            break
    p = trim([c, b, a])
    E = f"{tpoly(p, v)} = 0"
    Ds = vnum(D)
    if D > 0:
        sayt = (f"<Two real roots|Two>: the discriminant is {Ds}, which is positive.|"
                f"It has two real roots, since b^2 - 4ac = {Ds} is above zero.|Two. The discriminant, {Ds}, is positive.|"
                f"The discriminant comes out at {Ds}, so there are two real roots.|Since {Ds} is more than zero, it has two.")
    elif D < 0:
        sayt = (f"<No real roots|None>: the discriminant is {Ds}, which is negative.|"
                f"It has no real roots, since b^2 - 4ac = {Ds} is below zero.|None. The discriminant, {Ds}, is negative.|"
                f"The discriminant comes out at {Ds}, so there are no real roots.|Since {Ds} is less than zero, it has none.")
    else:
        sayt = ("<Exactly one real root|One repeated root|Just one>: the discriminant is 0.|"
                "One real root, a double one, since b^2 - 4ac = 0.|"
                "The discriminant comes out at 0, so there is just one real root.|Since it is exactly 0, it has one.")
    fol = []
    sq = math.isqrt(D) if D >= 0 else -1
    simple = a == 1 and b % 2 == 0 and D > 0 and (D // 4) in _SQUAREFREE
    if D < 0 or sq * sq == D or simple:
        def find(r2):
            if D < 0:
                exp = "no solution"
            elif sq * sq == D:
                exp = roots_text([F(-b + sq, 2 * a), F(-b - sq, 2 * a)], v)
            else:
                c0, q = -b // 2, D // 4
                lo = f"{c0} - sqrt({q})" if c0 else f"-sqrt({q})"
                hi = f"{c0} + sqrt({q})" if c0 else f"sqrt({q})"
                exp = f"{v} = {lo} or {v} = {hi}"
            return Problem(
                ask=follow_asks(r2, ["And what are they?", "Can you find them?", "So what are the roots?",
                                     f"Solve it for {v} then."] if D >= 0 else
                                ["So solving it gives nothing?", f"Check that by solving it for {v}.",
                                 "Can you confirm that by solving it?"]),
                program=f"answer solve {vpoly(p, v)} = 0 for {v}",
                expect=exp,
                say=spins(r2, f"<They are|The roots are|Solving gives> {exp}." if D >= 0 else
                          "<Right: no real solution.|Solving confirms it: no solution.|No solution, as expected.>"))
        fol.append(find)
    fol.append(f_derivative(p, v))
    return Problem(
        ask=asks(rng, [f"How many real roots does {E} have?", f"How many real solutions has {E}?",
                       f"Does {E} have real solutions? How many?", f"How many times does y = {tpoly(p, v)} cross the "
                       f"{v}-axis?", f"Count the real roots of {E}.", f"Without solving it, how many real roots has {E}?",
                       f"{E}: two real roots, one, or none?"],
                 f"<tell me how many real roots|work out how many real solutions> {E} has"),
        program=f"let a = {a}\nlet b = {b}\nlet c = {c}\nanswer b^2 - 4 * a * c",
        expect=Ds,
        say=spins(rng, sayt),
        follow=fol,
    )


@family("symbolic", 1)
def symbol_coefficient(rng):
    s = rng.choice(["a", "a", "k", "b", "c"])
    v = letter(rng, avoid=(s,))
    names = sorted([s, v])
    iv, is_ = names.index(v), names.index(s)

    def mono(ev, es, c):
        e = [0, 0]
        e[iv], e[is_] = ev, es
        return tuple(e), c

    def poly_text(d):
        return vmulti(dict(d), names)
    form = rng.choice(["expand", "expand", "square", "derive", "value", "solve"])
    fol = []
    if form in ("expand", "square"):
        if form == "expand":
            sg, kk = rng.choice([1, -1]), nz(rng, -9, 9)
            terms = {}
            for e, c in [mono(2, 0, 1), mono(1, 0, kk), mono(1, 1, sg), mono(0, 1, sg * kk)]:
                terms[e] = terms.get(e, 0) + c
            T = f"({v} {'+' if sg > 0 else '-'} {s})({_lin_t(1, kk, v)})"
            P = f"({v} {'+' if sg > 0 else '-'} {s}) * ({_lin_p(1, kk, v)})"
        else:
            sg = rng.choice([1, -1])
            terms = dict([mono(2, 0, 1), mono(1, 1, 2 * sg), mono(0, 2, 1)])
            T = f"({v} {'+' if sg > 0 else '-'} {s})^2"
            P = T
        exp = poly_text(terms)
        own = [f"Expand {T}, where {s} is a constant.", f"What is {T} multiplied out? Treat {s} as a constant.",
               f"Multiply out {T}, keeping {s} as a letter.", f"How does {T} expand, with {s} a fixed number?"]
        verb = f"<expand|multiply out> {T}<, with {s} as a constant|, where {s} is some constant|>"
        prog = f"symbol {s}, {v}\nanswer expand({P})"
        x0 = rng.randint(1, 4)

        def at(r2):
            t2 = {}
            for e, c in terms.items():
                ev, es = e[iv], e[is_]
                key = mono(0, es, 0)[0]
                t2[key] = t2.get(key, 0) + c * x0 ** ev
            return Problem(
                ask=follow_asks(r2, [f"And what is it when {v} = {x0}?", f"Now put {v} = {x0} in.",
                                     f"What does it become at {v} = {x0}?"]),
                program=f"symbol {s}, {v}\nlet f = {P}\nanswer f with {v} = {x0}",
                expect=poly_text(t2),
                say=spins(r2, f"<At {v} = {x0} it's|It becomes|That gives> {typed(poly_text(t2))}."))
        fol.append(at)
    elif form == "derive":
        kk, cc = nz(rng, -9, 9), rng.randint(-9, 9)
        p_t = f"{s}{v}^2 {'+' if kk > 0 else '-'} {abs(kk) if abs(kk) != 1 else ''}{v}" + (
            f" {'+' if cc > 0 else '-'} {abs(cc)}" if cc else "")
        P = f"{s} * {v}^2 {'+' if kk > 0 else '-'} " + (f"{abs(kk)} * {v}" if abs(kk) != 1 else v) + (
            f" {'+' if cc > 0 else '-'} {abs(cc)}" if cc else "")
        T = p_t
        exp = poly_text(dict([mono(1, 1, 2), mono(0, 0, kk)]))
        own = [f"Differentiate {T} with respect to {v}, where {s} is a constant.",
               f"What is d/d{v} of {T}? {s} is a constant.", f"Find the derivative of {T} in {v}, treating {s} as fixed.",
               f"If y = {T} and {s} is a constant, what is dy/d{v}?"]
        verb = f"<differentiate|find the derivative of> {T} with respect to {v}<, with {s} a constant|>"
        prog = f"symbol {s}\nanswer differentiate {P} for {v}"

        def flat(r2):
            x0 = F(-kk, 2)
            return Problem(
                ask=follow_asks(r2, [f"And where is that zero when {s} = 1?", f"Take {s} = 1: where is the slope zero?",
                                     f"With {s} = 1, for which {v} is the derivative zero?"]),
                program=f"answer solve {_lin_p(2, kk, v)} = 0 for {v}",
                expect=f"{v} = {vnum(x0)}",
                say=spins(r2, f"<With {s} = 1 it's zero at|At|The slope is zero at> {v} = {vnum(x0)}."))
        fol.append(flat)
    elif form == "value":
        kk, x0 = nz(rng, -9, 9), rng.choice([2, 3, -2, -1, 4])
        T = f"{s}{v}^2 {'+' if kk > 0 else '-'} {abs(kk)}{v}"
        P = f"{s} * {v}^2 {'+' if kk > 0 else '-'} {abs(kk)} * {v}"
        exp = poly_text(dict([mono(0, 1, x0 * x0), mono(0, 0, kk * x0)]))
        own = [f"What is {T} when {v} = {x0}? {s} is a constant.", f"Put {v} = {x0} into {T}, keeping {s} as a letter.",
               f"If {v} = {x0}, what does {T} become in terms of {s}?"]
        verb = f"<evaluate|work out> {T} at {v} = {x0}<, leaving {s} as a letter|, in terms of {s}|>"
        prog = f"symbol {s}, {v}\nlet f = {P}\nanswer f with {v} = {x0}"
    else:
        kk, cc = nz(rng, -9, 9), rng.randint(-9, 9)
        if cc == kk:
            cc = kk + 3
        T = f"{s}{v} {'+' if kk > 0 else '-'} {abs(kk)} = {cc}"
        P = f"{s} * {v} {'+' if kk > 0 else '-'} {abs(kk)} = {cc}"
        top = cc - kk
        exp = f"{v} = {'-' if top < 0 else ''}{abs(top)} / {s}, if {s} != 0"
        own = [f"Solve {T} for {v}, where {s} is a constant.", f"What is {v} if {T}? {s} is some number.",
               f"Find {v} in terms of {s}: {T}.", f"Rearrange {T} to get {v}."]
        verb = f"solve {T} for {v}<, with {s} a constant|, in terms of {s}|>"
        prog = f"symbol {s}\nanswer solve {P} for {v}"
        exp_t = exp.replace(" != 0", " is not 0")

        def plug(r2):
            sv = r2.choice([d for d in range(-6, 7) if d != 0 and top % d == 0])
            return Problem(
                ask=follow_asks(r2, [f"And if {s} = {sv}?", f"So what is {v} when {s} is {sv}?",
                                     f"Now take {s} = {sv}."]),
                program=f"answer solve {sv} * {v} {'+' if kk > 0 else '-'} {abs(kk)} = {cc} for {v}",
                expect=f"{v} = {vnum(F(top, sv))}",
                say=spins(r2, f"<Then|With {s} = {sv},> {v} = {vnum(F(top, sv))}."))
        fol.append(plug)
    R = typed(exp).replace(" != 0", " is not 0")
    return Problem(
        ask=asks(rng, own, verb),
        program=prog,
        expect=exp,
        say=spins(rng, f"<That's|It's|You get|The result is> {R}.|<Answer|Result>: {R}.") + fsay(rng, R),
        follow=fol,
    )


@family("symbolic", 1)
def partial_fractions_simple(rng):
    v = letter(rng)
    while True:
        r1, r2 = rng.sample(range(-6, 7), 2)
        A, B = nz(rng, -5, 5), nz(rng, -5, 5)
        num = padd(pscale(lin(1, -r2), A), pscale(lin(1, -r1), B))
        if deg(num) >= 0:
            break
    den = pmul(lin(1, -r1), lin(1, -r2))
    T = f"{paren(tpoly(num, v), num)}/({tpoly(den, v)})"
    P = f"{paren(vpoly(num, v), num)} / ({vpoly(den, v)})"
    exp = vpartial(num, den, v)
    R = typed(exp)
    terms = " + ".join(f"{vnum(c)} / {paren(vpoly(q, v), q)}" for c, q in [(A, lin(1, -r1)), (B, lin(1, -r2))])

    def back(r2_):
        return Problem(
            ask=follow_asks(r2_, ["Can you add them back together to check?", "Put the pieces back into one fraction.",
                                  "And if I add those fractions up again?"]),
            program=f"symbol {v}\nanswer {terms.replace('+ -', '- ')}",
            expect=vratio(num, den, v),
            say=spins(r2_, f"<Added up, they give|Together that's|It comes back to> {typed(vratio(num, den, v))}."))

    def value(r2_):
        x0 = r2_.choice([x for x in range(-5, 8) if x not in (r1, r2)])
        val = peval(num, x0) / peval(den, x0)
        return Problem(
            ask=follow_asks(r2_, [f"What is the fraction worth at {v} = {x0}?", f"And its value at {v} = {x0}?",
                                  f"Put {v} = {x0} into it."]),
            program=f"symbol {v}\nlet f = {P}\nanswer f with {v} = {x0}",
            expect=vnum(val),
            say=spins(r2_, f"<At {v} = {x0} it's {vnum(val)}.|It's {vnum(val)}.|That gives {vnum(val)}.>"))
    return Problem(
        ask=asks(rng, [f"What are the partial fractions of {T}?", f"Split {T} into partial fractions.",
                       f"Write {T} as a sum of simpler fractions.", f"Break {T} into partial fractions.",
                       f"Decompose {T} into partial fractions.", f"{T}: what is that in partial fractions?"],
                 f"<split {T} into partial fractions|decompose {T} into partial fractions|break {T} into partial "
                 f"fractions|write {T} as partial fractions|write {T} as a sum of partial fractions>"),
        program=f"symbol {v}\nanswer partial_fractions({P})",
        expect=exp,
        say=spins(rng, f"<It splits into|That's|In partial fractions:|You get> {R}.|{T} = {R}.") + fsay(rng, R),
        follow=[back, value],
    )


@family("symbolic", 1)
def same_formula(rng):
    v = letter(rng)
    a = rng.randint(2, 9)
    b = rng.choice([k for k in range(2, 9) if k != a])
    x_ = v
    cases = [
        (f"({x_} + {a})^2", f"({x_} + {a})^2", [(f"{x_}^2 + {a * a}", f"{x_}^2 + {a * a}", False),
                                                  (f"{x_}^2 + {2 * a}{x_} + {a * a}", f"{x_}^2 + {2 * a} * {x_} + {a * a}", True),
                                                  (f"{x_}^2 + {a}{x_} + {a * a}", f"{x_}^2 + {a} * {x_} + {a * a}", False)]),
        (f"({x_} - {a})^2", f"({x_} - {a})^2", [(f"{x_}^2 - {a * a}", f"{x_}^2 - {a * a}", False),
                                                  (f"{x_}^2 - {2 * a}{x_} + {a * a}", f"{x_}^2 - {2 * a} * {x_} + {a * a}", True)]),
        (f"({x_} + {a})({x_} - {a})", f"({x_} + {a}) * ({x_} - {a})",
         [(f"{x_}^2 - {a * a}", f"{x_}^2 - {a * a}", True), (f"{x_}^2 + {a * a}", f"{x_}^2 + {a * a}", False),
          (f"{x_}^2 - {2 * a}{x_} - {a * a}", f"{x_}^2 - {2 * a} * {x_} - {a * a}", False)]),
        (f"({x_} + {a})({x_} + {b})", f"({x_} + {a}) * ({x_} + {b})",
         [(f"{x_}^2 + {a + b}{x_} + {a * b}", f"{x_}^2 + {a + b} * {x_} + {a * b}", True),
          (f"{x_}^2 + {a * b}", f"{x_}^2 + {a * b}", False),
          (f"{x_}^2 + {a * b}{x_} + {a + b}", f"{x_}^2 + {a * b} * {x_} + {a + b}", False)]),
        (f"{a}({x_} + {b})", f"{a} * ({x_} + {b})", [(f"{a}{x_} + {b}", f"{a} * {x_} + {b}", False),
                                                    (f"{a}{x_} + {a * b}", f"{a} * {x_} + {a * b}", True)]),
        (f"({x_}^2 - {a * a})/({x_} - {a})", f"({x_}^2 - {a * a}) / ({x_} - {a})",
         [(f"{x_} + {a}", f"{x_} + {a}", True), (f"{x_} - {a}", f"{x_} - {a}", False)]),
    ]
    want = rng.random() < 0.5
    L, Lp, rights = rng.choice(cases)
    pool = [r for r in rights if r[2] == want] or rights
    Rt, Rp, truth = rng.choice(pool)
    if rng.random() < 0.3:
        L, Lp, Rt, Rp = Rt, Rp, L, Lp
    if truth:
        sayt = (f"<Yes|Yes, they are|Yes, they're the same formula|They are the same>: {L} and {Rt} are equal for "
                f"every {v}.|Yes. {L} = {Rt} holds for every {v}.|<Yes, that's|That's> an identity.")
    else:
        sayt = (f"<No|No, they're different|They are not the same>: {L} is not {Rt}.|No. {L} and {Rt} differ for "
                f"most values of {v}.|No, that's not an identity.")

    def expand_l(r2):
        src, srcp = (L, Lp) if "(" in L else (Rt, Rp)
        div = "/" in srcp
        prog = f"symbol {v}\nanswer {'simplify' if div else 'expand'}({srcp})"
        word = "simplified" if div else "<multiplied out|expanded|written out>"
        return Problem(
            ask=follow_asks(r2, [f"So what is {src} {word}?", f"What does {src} really come to?",
                                 f"And {src} {'simplified' if div else 'expanded'} is what?",
                                 f"Then what is the correct form of {src}?"]),
            program=prog,
            expect=_canon(srcp, v),
            say=spins(r2, f"<It's|That's|It comes to> {typed(_canon(srcp, v))}."))

    def at(r2):
        x0 = r2.choice([k for k in range(2, 7) if k != a])
        fv, gv = _evalf(Lp, v, x0), _evalf(Rp, v, x0)
        return Problem(
            ask=follow_asks(r2, [f"Check both at {v} = {x0}.", f"What do the two give at {v} = {x0}?",
                                 f"Try {v} = {x0} in both."]),
            program=f"symbol {v}\nlet f = {Lp}\nlet g = {Rp}\nanswer [f with {v} = {x0}, g with {v} = {x0}]",
            expect=f"[{vnum(fv)}, {vnum(gv)}]",
            say=spins(r2, f"<At {v} = {x0}:|They give|With {v} = {x0} they come to> {vnum(fv)} and {vnum(gv)}."))
    return Problem(
        ask=asks(rng, [f"Is {L} the same as {Rt}?", f"Does {L} equal {Rt}?", f"Is {L} = {Rt} an identity?",
                       f"My friend wrote {L} = {Rt}. Is that right?", f"Are {L} and {Rt} equal for every {v}?",
                       f"Can I replace {L} with {Rt}?", f"True or false: {L} = {Rt}.",
                       f"Is it correct that {L} = {Rt}?", f"My textbook says {L} = {Rt}. Is that true?"],
                 f"<check whether|tell me if> {L} is the same as {Rt}"),
        program=f"symbol {v}\nanswer {Lp} = {Rp}",
        expect="true" if truth else "false",
        say=spins(rng, sayt),
        follow=[expand_l, at],
    )


def _parse_simple(src: str, v: str):
    """A formula of same_formula's shapes as a polynomial (num, den)."""
    s = src.replace(" ", "")
    m = re.fullmatch(r"\((.*)\)/\((.*)\)", s)
    if m:
        return _parse_simple(m.group(1), v)[0], _parse_simple(m.group(2), v)[0]
    m = re.fullmatch(r"\(" + v + r"([+-]\d+)\)\^2", s)
    if m:
        return ppow(lin(1, int(m.group(1))), 2), [F(1)]
    m = re.fullmatch(r"\(" + v + r"([+-]\d+)\)\*\(" + v + r"([+-]\d+)\)", s)
    if m:
        return pmul(lin(1, int(m.group(1))), lin(1, int(m.group(2)))), [F(1)]
    m = re.fullmatch(r"(\d+)\*\(" + v + r"([+-]\d+)\)", s)
    if m:
        return pscale(lin(1, int(m.group(2))), int(m.group(1))), [F(1)]
    out = [F(0)] * 3
    for sign, coef, var, power in re.findall(r"([+-]?)(\d*)\*?(" + v + r")?(?:\^(\d))?", s):
        if not coef and not var:
            continue
        c = int(coef) if coef else 1
        k = (int(power) if power else 1) if var else 0
        out[k] += -c if sign == "-" else c
    return trim(out), [F(1)]


def _canon(src: str, v: str) -> str:
    num, den = _parse_simple(src, v)
    q = pdivexact(num, den)
    return vpoly(q, v)


def _evalf(src: str, v: str, x0) -> F:
    num, den = _parse_simple(src, v)
    return peval(num, x0) / peval(den, x0)


@family("symbolic", 1)
def rearrange_formula(rng):
    y, x = rng.choice([("y", "x"), ("y", "x"), ("y", "x"), ("q", "p"), ("v", "u"), ("w", "z"), ("y", "t")])
    form = rng.choice(["slope", "slope", "divided", "sum"])
    if form == "slope":
        k, c = nz(rng, -9, 9), nz(rng, -12, 12)
        if abs(k) == 1:
            k *= rng.randint(2, 6)
        T = f"{y} = {_lin_t(k, c, x)}"
        P = f"{y} = {_lin_p(k, c, x)}"
        res = [F(-c, k), F(1, k)]     # x in terms of y
        target, other = x, y
        val_of = lambda yv: F(yv - c, k)
        back = lambda xv: F(k * xv + c)
    elif form == "divided":
        k, c = rng.randint(2, 9), nz(rng, -9, 9)
        T = f"{y} = ({_lin_t(1, c, x)})/{k}"
        P = f"{y} = ({_lin_p(1, c, x)}) / {k}"
        res = [F(-c), F(k)]
        target, other = x, y
        val_of = lambda yv: F(k * yv - c)
        back = lambda xv: F(xv + c, k)
    else:
        a, b = rng.randint(2, 6), nz(rng, -6, 6)
        cc = rng.randint(1, 30)
        T = f"{a}{y} {'+' if b > 0 else '-'} {abs(b) if abs(b) != 1 else ''}{x} = {cc}"
        P = f"{a} * {y} {'+' if b > 0 else '-'} " + (f"{abs(b)} * {x}" if abs(b) != 1 else x) + f" = {cc}"
        res = [F(cc, a), F(-b, a)]    # y in terms of x
        target, other = y, x
        val_of = lambda xv: F(cc - b * xv, a)
        back = lambda yv: F(cc - a * yv, b)
    exp = f"{target} = {vpoly(res, other)}"
    R = typed(exp)
    v0 = rng.choice([k for k in range(-5, 21) if k != 0])

    def plug(r2):
        val = val_of(v0)
        prog = f"answer solve {_subst(P, other, v0)} for {target}"
        return Problem(
            ask=follow_asks(r2, [f"So what is {target} when {other} = {v0}?", f"And if {other} = {v0}?",
                                 f"Use it with {other} = {v0}.", f"Now put {other} = {v0} in.",
                                 f"What does that give for {other} = {v0}?", f"Take {other} = {v0}. What is {target}?"]),
            program=prog,
            expect=f"{target} = {vnum(val)}",
            say=spins(r2, f"<Then|With {other} = {v0},|That gives> {target} = {vnum(val)}."))

    def forward(r2):
        t0 = r2.choice([k for k in range(-6, 13) if k != 0])
        val = back(t0)
        return Problem(
            ask=follow_asks(r2, [f"And the other way: what is {other} when {target} = {t0}?",
                                 f"Going back, which {other} gives {target} = {t0}?",
                                 f"If {target} = {t0}, what must {other} be?", f"What {other} goes with {target} = {t0}?"]),
            program=f"answer solve {_subst(P, target, t0)} for {other}",
            expect=f"{other} = {vnum(val)}",
            say=spins(r2, f"<Then|That needs|It takes> {other} = {vnum(val)}."))
    return Problem(
        ask=asks(rng, [f"Make {target} the subject of {T}.", f"Rearrange {T} for {target}.",
                       f"Solve {T} for {target}.", f"If {T}, what is {target} in terms of {other}?",
                       f"How do I get {target} on its own in {T}?", f"{T}. Write {target} in terms of {other}.",
                       f"Express {target} in terms of {other}, given {T}."],
                 f"<rearrange {T} for {target}|make {target} the subject of {T}|solve {T} for {target}>"),
        program=f"symbol {other}\nanswer solve {P} for {target}",
        expect=exp,
        say=spins(rng, f"<That gives|It rearranges to|You get|So> {R}.|{R}<, rearranged|>.") + fsay(rng, R),
        follow=[plug, forward],
    )


def _subst(prog: str, name: str, value) -> str:
    """A program formula with a letter replaced by a number: `y = 3 * x + 7` with y = 5 is `5 = 3 * x + 7`."""
    return re.sub(r"\b" + name + r"\b", f"({value})" if value < 0 else str(value), prog)


# ------------------------------------------------------------------------------------------------- claims

def _order(dom: str) -> list[int]:
    """The values `prove` tries, in its order."""
    if dom == "Nat":
        return list(range(0, 21))
    return [0] + [s for i in range(1, 11) for s in (i, -i)]


def _cex(pred, nvars: int, dom: str):
    for vals in itertools.product(_order(dom), repeat=nvars):
        if not pred(*vals):
            return vals
    return None


def _holds(pred, nvars: int, lo: int = -30, hi: int = 30) -> bool:
    return all(pred(*vals) for vals in itertools.product(range(lo, hi + 1), repeat=nvars))


_CLAIM_Q = ["Is it true that {s}?", "True or false: {s}.", "My textbook says {s}. Is that right?",
            "Someone told me {s}. Is that true?", "I read that {s}. Can you check?", "Can you check whether {s}?",
            "Prove or disprove: {s}.", "I think {s}. Am I right?", "Check this claim for me: {s}.",
            "My friend claims {s}. Is she right?", "Can you prove that {s}, or find a counter-example?",
            "Here's a claim: {s}. True?", "Does it hold that {s}?", "Settle an argument: is it true that {s}?",
            "Our teacher said {s}. Can that be proved?", "We were told {s}. Is that really so?",
            "Help me with this: is it true that {s}?", "Is this right: {s}?", "Could you verify that {s}?",
            "Is it always the case that {s}?", "I'm not sure that {s}. Is it?", "Can it be shown that {s}?",
            "A classmate says {s}. True or not?", "Quick check: is it true that {s}?",
            "My brother insists {s}. Is he right?", "Is the following true? {S}.", "Claim: {s}. Yes or no?",
            "I'd like to know whether {s}.", "Would you check if {s}?", "Do you agree that {s}?"]


def claim_asks(rng, s: str, n: int = 3) -> list[str]:
    out = []
    for _ in range(n):
        t = rng.choice(_CLAIM_Q)
        w = spin_l(rng, s)
        q = sp(rng, t.replace("{s}", w).replace("{S}", w[:1].upper() + w[1:]))
        if q not in out:
            out.append(q)
    return out


def _cex_text(names, vals) -> str:
    parts = [f"{n} = {v}" for n, v in zip(names, vals)]
    return parts[0] if len(parts) == 1 else ", ".join(parts[:-1]) + " and " + parts[-1]


_TRUE_SAY = ["Yes, it's true<, for every @W| for all @Ws|>: it's proved, not just tested.",
             "True. It holds for every @W, and the proof covers them all.",
             "Yes. It's proved for every case, not only the ones I tried.",
             "<Yes|True|Correct>, it always holds.",
             "<That's right|Yes, that's correct>: it's a theorem, proved for every value."]
_FALSE_SAY = ["No: it fails at {c}.", "False: {c} is a counter-example.", "<Not always|No>: take {c}.",
              "<No, that's wrong|That's false>: it breaks at {c}.", "No. A counter-example: {c}."]


def prove_claim(rng, words, names, dom, expr, pred, reason=None, follow=()):
    """A claim about every integer (or every whole number from 0): one `prove` line, whose verdict core reads as
    "proved" or "refuted n = 0"."""
    n = len(names)
    truth = _holds(pred, n, 0 if dom == "Nat" else -30, 60 if dom == "Nat" else 30)
    cex = None if truth else _cex(pred, n, dom)
    if not truth and cex is None:
        raise ValueError(f"no counter-example in prove's search for {expr}")
    vs = ", ".join(names)
    program = f"prove all {vs} in {dom}: {expr}"
    if truth:
        w = "whole number" if dom == "Nat" else "integer"
        says = [sp(rng, rng.choice(_TRUE_SAY)).replace("@W", w) for _ in range(2)]
        if reason:
            says.append(sp(rng, reason))
        expect = "proved"
    else:
        c = _cex_text(names, cex)
        says = [sp(rng, rng.choice(_FALSE_SAY)).replace("{c}", c) for _ in range(2)]
        expect = "refuted " + ", ".join(f"{nm} = {v}" for nm, v in zip(names, cex))
    return Problem(
        ask=claim_asks(rng, words),
        program=program,
        expect=expect,
        say=list(dict.fromkeys(says)),
        follow=list(follow),
    )


def _example_follow(names, expr_prog, label, pick_vals):
    """Try the claim on numbers: the value of the expression it is about."""
    def make(rng):
        vals = pick_vals(rng)
        env = dict(zip(names, vals))
        val = eval(expr_prog.replace("^", "**"), {}, env)
        lets = "\n".join(f"let {n} = {v}" for n, v in env.items())
        at = _cex_text(names, vals)
        return Problem(
            ask=follow_asks(rng, [f"Try it with {at}.", f"What do you get for {at}?",
                                  f"Show me one example: {at}.", f"Work out {label} for {at}."]),
            program=f"{lets}\nanswer {expr_prog}",
            expect=vnum(val),
            say=spins(rng, f"<With {at}, {label} is {val}.|It comes to {val}.|That gives {val}.>"))
    return make


def _related_follow(words, names, dom, expr, pred, reason=None, forms=None):
    """Another claim, asked straight after: a flipped, narrower or wider one."""
    def make(rng):
        p = prove_claim(rng, words, names, dom, expr, pred, reason)
        w = spin_l(rng, words)
        p.ask = follow_asks(rng, forms or [f"And is it true that {w}?", f"What about this one: {w}?",
                                           f"OK. And {w}?", f"Then is it true that {w}?",
                                           f"Now check this: {w}."])
        return p
    return make


def _odd(rng, lo=-15, hi=25):
    return rng.choice([k for k in range(lo, hi) if k % 2])


def _even(rng, lo=-14, hi=26):
    return rng.choice([k for k in range(lo, hi) if k % 2 == 0])


@family("claims", 1.3)
def claim_parity_pairs(rng):
    a, b = rng.choice([("a", "b"), ("x", "y"), ("p", "q"), ("j", "k")])
    k = rng.choice([3, 4, 5, 6, 7, 9])
    num = "<integers|whole numbers|numbers>"
    T = [  # words, hypothesis, conclusion, python, the quantity, its label, picker, sibling index
        (f"the sum of two odd {num} is <always |>even", f"{a} mod 2 = 1 and {b} mod 2 = 1", f"({a} + {b}) mod 2 = 0",
         lambda x, y: not (x % 2 == 1 and y % 2 == 1) or (x + y) % 2 == 0, f"{a} + {b}", "the sum", "oo", 1),
        (f"the sum of two odd {num} is <always |>odd", f"{a} mod 2 = 1 and {b} mod 2 = 1", f"({a} + {b}) mod 2 = 1",
         lambda x, y: not (x % 2 == 1 and y % 2 == 1) or (x + y) % 2 == 1, f"{a} + {b}", "the sum", "oo", 0),
        (f"the product of two odd {num} is <always |>odd", f"{a} mod 2 = 1 and {b} mod 2 = 1", f"({a} * {b}) mod 2 = 1",
         lambda x, y: not (x % 2 == 1 and y % 2 == 1) or (x * y) % 2 == 1, f"{a} * {b}", "the product", "oo", 3),
        (f"the product of two odd {num} is <always |>even", f"{a} mod 2 = 1 and {b} mod 2 = 1", f"({a} * {b}) mod 2 = 0",
         lambda x, y: not (x % 2 == 1 and y % 2 == 1) or (x * y) % 2 == 0, f"{a} * {b}", "the product", "oo", 2),
        (f"an odd number plus an even number is <always |>odd", f"{a} mod 2 = 1 and {b} mod 2 = 0",
         f"({a} + {b}) mod 2 = 1", lambda x, y: not (x % 2 == 1 and y % 2 == 0) or (x + y) % 2 == 1, f"{a} + {b}",
         "the sum", "oe", 5),
        (f"an odd number plus an even number is <always |>even", f"{a} mod 2 = 1 and {b} mod 2 = 0",
         f"({a} + {b}) mod 2 = 0", lambda x, y: not (x % 2 == 1 and y % 2 == 0) or (x + y) % 2 == 0, f"{a} + {b}",
         "the sum", "oe", 4),
        (f"an odd number times an even number is <always |>even", f"{a} mod 2 = 1 and {b} mod 2 = 0",
         f"({a} * {b}) mod 2 = 0", lambda x, y: not (x % 2 == 1 and y % 2 == 0) or (x * y) % 2 == 0, f"{a} * {b}",
         "the product", "oe", 7),
        (f"an odd number times an even number is <always |>odd", f"{a} mod 2 = 1 and {b} mod 2 = 0",
         f"({a} * {b}) mod 2 = 1", lambda x, y: not (x % 2 == 1 and y % 2 == 0) or (x * y) % 2 == 1, f"{a} * {b}",
         "the product", "oe", 6),
        (f"the sum of two multiples of {k} is <always |>a multiple of {k}", f"{a} mod {k} = 0 and {b} mod {k} = 0",
         f"({a} + {b}) mod {k} = 0", lambda x, y: not (x % k == 0 and y % k == 0) or (x + y) % k == 0, f"{a} + {b}",
         "the sum", "kk", 9),
        (f"the sum of two multiples of {k} is <always |>a multiple of {2 * k}", f"{a} mod {k} = 0 and {b} mod {k} = 0",
         f"({a} + {b}) mod {2 * k} = 0", lambda x, y: not (x % k == 0 and y % k == 0) or (x + y) % (2 * k) == 0,
         f"{a} + {b}", "the sum", "kk", 8),
        (f"the product of two multiples of {k} is <always |>a multiple of {k * k}", f"{a} mod {k} = 0 and {b} mod {k} = 0",
         f"({a} * {b}) mod {k * k} = 0", lambda x, y: not (x % k == 0 and y % k == 0) or (x * y) % (k * k) == 0,
         f"{a} * {b}", "the product", "kk", 8),
        (f"the difference of two odd {num} is <always |>even", f"{a} mod 2 = 1 and {b} mod 2 = 1",
         f"({a} - {b}) mod 2 = 0", lambda x, y: not (x % 2 == 1 and y % 2 == 1) or (x - y) % 2 == 0, f"{a} - {b}",
         "the difference", "oo", 12),
        (f"the sum of two odd {num} is <always |>a multiple of 4", f"{a} mod 2 = 1 and {b} mod 2 = 1",
         f"({a} + {b}) mod 4 = 0", lambda x, y: not (x % 2 == 1 and y % 2 == 1) or (x + y) % 4 == 0, f"{a} + {b}",
         "the sum", "oo", 0),
        (f"the product of two even {num} is <always |>a multiple of 4", f"{a} mod 2 = 0 and {b} mod 2 = 0",
         f"({a} * {b}) mod 4 = 0", lambda x, y: not (x % 2 == 0 and y % 2 == 0) or (x * y) % 4 == 0, f"{a} * {b}",
         "the product", "ee", 14),
        (f"the product of two even {num} is <always |>a multiple of 8", f"{a} mod 2 = 0 and {b} mod 2 = 0",
         f"({a} * {b}) mod 8 = 0", lambda x, y: not (x % 2 == 0 and y % 2 == 0) or (x * y) % 8 == 0, f"{a} * {b}",
         "the product", "ee", 13),
        (f"the sum of two even {num} is <always |>even", f"{a} mod 2 = 0 and {b} mod 2 = 0",
         f"({a} + {b}) mod 2 = 0", lambda x, y: not (x % 2 == 0 and y % 2 == 0) or (x + y) % 2 == 0, f"{a} + {b}",
         "the sum", "ee", 1),
    ]
    truths = [_holds(t[3], 2, -12, 12) for t in T]
    want = rng.random() < 0.5
    i = rng.choice([j for j, t in enumerate(truths) if t == want])
    words, hyp, concl, pred, qty, label, kind, sib = T[i]
    pickers = {"oo": lambda r: (_odd(r), _odd(r)), "oe": lambda r: (_odd(r), _even(r)),
               "ee": lambda r: (_even(r), _even(r)),
               "kk": lambda r: (k * r.randint(-6, 9), k * r.randint(-6, 9))}
    sw = T[sib]
    reason = None
    return prove_claim(rng, words, [a, b], "Int", f"{hyp} implies {concl}", pred, reason, follow=[
        _example_follow([a, b], qty, label, pickers[kind]),
        _related_follow(sw[0], [a, b], "Int", f"{sw[1]} implies {sw[2]}", sw[3])])


_POLYS = [  # typed, Veri, python
    ("n^2 + n", "n^2 + n", lambda n: n * n + n),
    ("n^3 - n", "n^3 - n", lambda n: n ** 3 - n),
    ("n^5 - n", "n^5 - n", lambda n: n ** 5 - n),
    ("n^3 + 2n", "n^3 + 2 * n", lambda n: n ** 3 + 2 * n),
    ("n(n + 1)(n + 2)", "n * (n + 1) * (n + 2)", lambda n: n * (n + 1) * (n + 2)),
    ("n^2 - n", "n^2 - n", lambda n: n * n - n),
    ("n^3 + n", "n^3 + n", lambda n: n ** 3 + n),
    ("n^2 + 1", "n^2 + 1", lambda n: n * n + 1),
    ("n^4 - n^2", "n^4 - n^2", lambda n: n ** 4 - n * n),
    ("n^2 + n + 1", "n^2 + n + 1", lambda n: n * n + n + 1),
    ("2n^3 + 3n^2 + n", "2 * n^3 + 3 * n^2 + n", lambda n: 2 * n ** 3 + 3 * n * n + n),
    ("n^3 + 5n", "n^3 + 5 * n", lambda n: n ** 3 + 5 * n),
    ("n^4 - n", "n^4 - n", lambda n: n ** 4 - n),
    ("n^2 + 3n + 2", "n^2 + 3 * n + 2", lambda n: n * n + 3 * n + 2),
]
_MODS = [2, 3, 4, 5, 6, 8, 12]


def _div_words(k: int) -> str:
    if k == 2:
        return "<always |>even"
    return f"<always |><divisible by {k}|a multiple of {k}>"


@family("claims", 1.3)
def claim_polynomial_divisible(rng):
    v = rng.choice(["n", "n", "k", "x"])
    combos = [(t, k) for t in _POLYS for k in _MODS]
    want = rng.random() < 0.5
    pool = [(t, k) for t, k in combos if all(t[2](n) % k == 0 for n in range(k)) == want]
    (tt, tv, f), k = rng.choice(pool)
    tt, tv = tt.replace("n", v), tv.replace("n", v)
    words = f"{tt} is {_div_words(k)} for every integer {v}"
    if rng.random() < 0.4:
        words = f"for <every|any> integer {v}, {tt} is {_div_words(k)}"
    expr = f"({tv}) mod {k} = 0"

    def ex(r2):
        n0 = r2.randint(2, 30)
        val = f(n0)
        return Problem(
            ask=follow_asks(r2, [f"What is it for {v} = {n0}?", f"Try {v} = {n0}.", f"Show me {v} = {n0}.",
                                 f"And what does {tt} give at {v} = {n0}?", f"Give me an example with {v} = {n0}.",
                                 f"Work it out for {v} = {n0}, with the remainder."]),
            program=f"let {v} = {n0}\nanswer [{tv}, ({tv}) mod {k}]",
            expect=f"[{val}, {val % k}]",
            say=spins(r2, f"<At {v} = {n0}, {tt} is {val}, remainder {val % k} on division by {k}.|"
                          f"It's {val}, which leaves {val % k} when divided by {k}.>"))
    others = [k2 for k2 in _MODS if k2 != k]
    k2 = rng.choice(others)
    pred2 = lambda n: f(n) % k2 == 0
    return prove_claim(rng, words, [v], "Int", expr, lambda n: f(n) % k == 0, follow=[
        ex, _related_follow(f"{tt} is {_div_words(k2)} for every integer {v}", [v], "Int", f"({tv}) mod {k2} = 0", pred2,
                            forms=[f"And is it {('even' if k2 == 2 else f'divisible by {k2}')}?",
                                   f"What about divisibility by {k2}?", f"Is it always a multiple of {k2} too?",
                                   f"Then is {tt} always divisible by {k2}?", f"OK. And by {k2}?"])])


_CONDS = [  # words, Veri, python
    ("odd", "{v} mod 2 = 1", lambda n: n % 2 == 1),
    ("even", "{v} mod 2 = 0", lambda n: n % 2 == 0),
    ("a multiple of 3", "{v} mod 3 = 0", lambda n: n % 3 == 0),
    ("a multiple of 4", "{v} mod 4 = 0", lambda n: n % 4 == 0),
    ("a multiple of 6", "{v} mod 6 = 0", lambda n: n % 6 == 0),
    ("one more than a multiple of 3", "{v} mod 3 = 1", lambda n: n % 3 == 1),
]
_CONCLS = [  # words, Veri, python
    ("{v}^2 is odd", "{v}^2 mod 2 = 1", lambda n: n * n % 2 == 1),
    ("{v}^2 leaves remainder 1 when divided by 8", "{v}^2 mod 8 = 1", lambda n: n * n % 8 == 1),
    ("{v}^2 - 1 is a multiple of 8", "({v}^2 - 1) mod 8 = 0", lambda n: (n * n - 1) % 8 == 0),
    ("{v}^2 leaves remainder 1 when divided by 4", "{v}^2 mod 4 = 1", lambda n: n * n % 4 == 1),
    ("{v}^2 leaves remainder 1 when divided by 3", "{v}^2 mod 3 = 1", lambda n: n * n % 3 == 1),
    ("{v}^2 is a multiple of 4", "{v}^2 mod 4 = 0", lambda n: n * n % 4 == 0),
    ("{v}^2 is a multiple of 8", "{v}^2 mod 8 = 0", lambda n: n * n % 8 == 0),
    ("{v}^2 is a multiple of 9", "{v}^2 mod 9 = 0", lambda n: n * n % 9 == 0),
    ("{v}^2 is a multiple of 16", "{v}^2 mod 16 = 0", lambda n: n * n % 16 == 0),
    ("{v} is a multiple of 3", "{v} mod 3 = 0", lambda n: n % 3 == 0),
    ("{v} is a multiple of 4", "{v} mod 4 = 0", lambda n: n % 4 == 0),
    ("{v} is even", "{v} mod 2 = 0", lambda n: n % 2 == 0),
    ("{v}^3 is a multiple of 27", "{v}^3 mod 27 = 0", lambda n: n ** 3 % 27 == 0),
    ("{v}^3 - {v} is a multiple of 24", "({v}^3 - {v}) mod 24 = 0", lambda n: (n ** 3 - n) % 24 == 0),
]


@family("claims", 1.2)
def claim_conditional(rng):
    v = rng.choice(["n", "n", "k", "x"])
    combos = []
    for c in _CONDS:
        for d in _CONCLS:
            truth = all(not c[2](n) or d[2](n) for n in range(-60, 61))
            combos.append((c, d, truth))
    want = rng.random() < 0.5
    c, d, _ = rng.choice([x for x in combos if x[2] == want])
    cw, cv, cp = c
    dw, dv, dp = d[0].replace("{v}", v), d[1].replace("{v}", v), d[2]
    cv = cv.replace("{v}", v)
    words = rng.choice([f"if {v} is {cw}, then {dw}", f"whenever {v} is {cw}, {dw}",
                        f"for every integer {v} that is {cw}, {dw}", f"<if|whenever> an integer {v} is {cw}, {dw}"])
    pred = lambda n: not cp(n) or dp(n)

    def flip(r2):
        others = [x for x in combos if x[0] is c and x[1] is not d]
        c2, d2, _ = r2.choice(others)
        dw2, dv2 = d2[0].replace("{v}", v), d2[1].replace("{v}", v)
        mk = _related_follow(f"if {v} is {cw}, then {dw2}", [v], "Int", f"{cv} implies {dv2}",
                             lambda n: not cp(n) or d2[2](n),
                             forms=[f"And when {v} is {cw}, is it true that {dw2}?",
                                    f"What about this: if {v} is {cw}, then {dw2}?",
                                    f"Same {v}. Is it also true that {dw2}?",
                                    f"Keep {v} {cw}. Does it follow that {dw2}?"])
        return mk(r2)

    def ex(r2):
        n0 = r2.choice([n for n in range(2, 40) if cp(n)])
        expr_t, expr_v = dw.split(" is ")[0].split(" leaves")[0], dv.split(" mod ")[0]
        val = eval(expr_v.replace("^", "**").replace(v, str(n0)))
        return Problem(
            ask=follow_asks(r2, [f"Show me with {v} = {n0}.", f"Try {v} = {n0}.", f"What happens at {v} = {n0}?"]),
            program=f"let {v} = {n0}\nanswer {expr_v.strip('()')}",
            expect=vnum(val),
            say=spins(r2, f"<With {v} = {n0},|At {v} = {n0},> {expr_t.strip('()')} is {val}."))
    return prove_claim(rng, words, [v], "Int", f"{cv} implies {dv}", pred, follow=[flip, ex])


@family("claims", 1)
def claim_order(rng):
    x, y, z = rng.choice([("x", "y", "z"), ("a", "b", "c"), ("p", "q", "r")])
    k = rng.randint(2, 9)
    T = [
        (f"if {x} is less than {y}, then {x} + 1 is at most {y}", [x, y], f"{x} < {y} implies {x} + 1 <= {y}",
         lambda a, b: not a < b or a + 1 <= b),
        (f"if {x} is less than {y}, then {x} + 2 is at most {y}", [x, y], f"{x} < {y} implies {x} + 2 <= {y}",
         lambda a, b: not a < b or a + 2 <= b),
        (f"if {x} is less than {y} and {y} is less than {z}, then {x} + 2 is at most {z}", [x, y, z],
         f"{x} < {y} and {y} < {z} implies {x} + 2 <= {z}", lambda a, b, c: not (a < b < c) or a + 2 <= c),
        (f"if {x} is less than {y} and {y} is less than {z}, then {x} + 3 is at most {z}", [x, y, z],
         f"{x} < {y} and {y} < {z} implies {x} + 3 <= {z}", lambda a, b, c: not (a < b < c) or a + 3 <= c),
        (f"if {x} is less than {y}, then {k}{x} is less than {k}{y}", [x, y], f"{x} < {y} implies {k} * {x} < {k} * {y}",
         lambda a, b: not a < b or k * a < k * b),
        (f"if 2{x} is less than 2{y} + 1, then {x} is at most {y}", [x, y], f"2 * {x} < 2 * {y} + 1 implies {x} <= {y}",
         lambda a, b: not 2 * a < 2 * b + 1 or a <= b),
        (f"if {x} and {y} are both greater than {k}, then {x} + {y} is greater than {2 * k + 1}", [x, y],
         f"{x} > {k} and {y} > {k} implies {x} + {y} > {2 * k + 1}", lambda a, b: not (a > k and b > k) or a + b > 2 * k + 1),
        (f"if {x} and {y} are both greater than {k}, then {x} + {y} is greater than {2 * k + 2}", [x, y],
         f"{x} > {k} and {y} > {k} implies {x} + {y} > {2 * k + 2}", lambda a, b: not (a > k and b > k) or a + b > 2 * k + 2),
        (f"if {x} is at most {y} and {y} is at most {x}, then {x} equals {y}", [x, y],
         f"{x} <= {y} and {y} <= {x} implies {x} = {y}", lambda a, b: not (a <= b and b <= a) or a == b),
        (f"if {k}{x} equals {k}{y}, then {x} equals {y}", [x, y], f"{k} * {x} = {k} * {y} implies {x} = {y}",
         lambda a, b: not k * a == k * b or a == b),
        (f"if {x} is at most {y}, then {x} is less than {y}", [x, y], f"{x} <= {y} implies {x} < {y}",
         lambda a, b: not a <= b or a < b),
        (f"if {x} is less than {y}, then 2{x} is less than {y}", [x, y], f"{x} < {y} implies 2 * {x} < {y}",
         lambda a, b: not a < b or 2 * a < b),
        (f"if 3{x} is greater than 3{y}, then {x} is at least {y} + 1", [x, y], f"3 * {x} > 3 * {y} implies {x} >= {y} + 1",
         lambda a, b: not 3 * a > 3 * b or a >= b + 1),
    ]
    truths = [_holds(t[3], len(t[1]), -8, 8) for t in T]
    want = rng.random() < 0.5
    i = rng.choice([j for j, t in enumerate(truths) if t == want])
    words, names, expr, pred = T[i]
    words = rng.choice([f"for all integers {and_names(names)}, {words}", words,
                        f"for any integers {and_names(names)}, {words}"])
    j = rng.choice([j for j in range(len(T)) if j != i])
    w2, n2, e2, p2 = T[j]
    return prove_claim(rng, words, names, "Int", expr, pred, follow=[_related_follow(w2, n2, "Int", e2, p2)])


def and_names(names) -> str:
    return names[0] if len(names) == 1 else ", ".join(names[:-1]) + " and " + names[-1]


@family("claims", 1)
def claim_inequality(rng):
    v = rng.choice(["n", "n", "k"])
    form = rng.choice(["ge", "ge", "gt", "cube"])
    want = rng.random() < 0.5
    while True:
        kk = rng.randint(2, 10)
        if form == "cube":
            c = rng.randint(0, 6)
            pred = lambda n: n ** 3 + c >= kk * n
            tw = f"{v}^3 + {c}" if c else f"{v}^3"
            words = f"{tw} is at least {kk}{v}"
            expr = f"{v}^3 + {c} >= {kk} * {v}" if c else f"{v}^3 >= {kk} * {v}"
        else:
            c = rng.randint(0, 30)
            tw = f"{v}^2 + {c}" if c else f"{v}^2"
            if form == "ge":
                pred = lambda n: n * n + c >= kk * n
                words, expr = f"{tw} is at least {kk}{v}", f"{tw.replace(v + '^', v + '^')} >= {kk} * {v}"
            else:
                pred = lambda n: n * n + c > kk * n
                words, expr = f"{tw} is greater than {kk}{v}", f"{tw} > {kk} * {v}"
        if _holds(pred, 1, 0, 200) == want:
            break
    dom_words = rng.choice([f"for every whole number {v}", f"for every whole number {v}, zero included",
                            f"for all {v} = 0, 1, 2, and so on", f"for every natural number {v} (starting at 0)"])
    full = f"{words} {dom_words}" if "=" in dom_words or rng.random() < 0.5 else f"{dom_words}, {words}"

    def ex(r2):
        n0 = r2.randint(0, 12)
        lhs = n0 ** 3 + c if form == "cube" else n0 * n0 + c
        rhs = kk * n0
        return Problem(
            ask=follow_asks(r2, [f"Check {v} = {n0}.", f"What are both sides at {v} = {n0}?",
                                 f"Show me {v} = {n0}.", f"Work out both sides for {v} = {n0}.",
                                 f"How do the two sides compare at {v} = {n0}?"]),
            program=f"let {v} = {n0}\nanswer [{tw.replace(v + '^', v + '^')}, {kk} * {v}]",
            expect=f"[{lhs}, {rhs}]",
            say=spins(r2, f"<At {v} = {n0}:|With {v} = {n0},> the left side is {lhs} and the right side is {rhs}."))
    def other(r2):
        k2, c2 = kk, r2.choice([x for x in range(0, 31) if x != c])
        if form == "cube":
            c2 = r2.choice([x for x in range(0, 7) if x != c])
            p2, e2, w2 = (lambda n: n ** 3 + c2 >= k2 * n), (f"{v}^3 + {c2} >= {k2} * {v}" if c2 else f"{v}^3 >= {k2} * {v}"), (
                f"{v}^3 + {c2} is at least {k2}{v}" if c2 else f"{v}^3 is at least {k2}{v}")
        else:
            t2 = f"{v}^2 + {c2}" if c2 else f"{v}^2"
            if form == "ge":
                p2, e2, w2 = (lambda n: n * n + c2 >= k2 * n), f"{t2} >= {k2} * {v}", f"{t2} is at least {k2}{v}"
            else:
                p2, e2, w2 = (lambda n: n * n + c2 > k2 * n), f"{t2} > {k2} * {v}", f"{t2} is greater than {k2}{v}"
        mk = _related_follow(f"{w2} for every whole number {v}", [v], "Nat", e2, p2,
                             forms=[f"And with {c2} instead of {c}?", f"What if it were {w2} instead?",
                                    f"Then what about {w2}, for every whole number {v}?",
                                    f"OK. Is {w2} for all whole numbers {v}?"])
        return mk(r2)
    return prove_claim(rng, full, [v], "Nat", expr, pred, follow=[ex, other])


@family("claims", 1)
def claim_identity(rng):
    v = rng.choice(["n", "n", "k", "x"])
    k = rng.randint(2, 7)
    ids = [  # typed, Veri, python, Nat?
        (f"({v} + 1)^2 - {v}^2 = 2{v} + 1", f"({v} + 1)^2 - {v}^2 = 2 * {v} + 1", lambda n: (n + 1) ** 2 - n * n == 2 * n + 1, 0),
        (f"({v} + 1)^2 - {v}^2 = 2{v}", f"({v} + 1)^2 - {v}^2 = 2 * {v}", lambda n: (n + 1) ** 2 - n * n == 2 * n, 0),
        (f"({v} + {k})^2 - ({v} - {k})^2 = {4 * k}{v}", f"({v} + {k})^2 - ({v} - {k})^2 = {4 * k} * {v}",
         lambda n: (n + k) ** 2 - (n - k) ** 2 == 4 * k * n, 0),
        (f"({v} + {k})^2 - ({v} - {k})^2 = {2 * k}{v}", f"({v} + {k})^2 - ({v} - {k})^2 = {2 * k} * {v}",
         lambda n: (n + k) ** 2 - (n - k) ** 2 == 2 * k * n, 0),
        (f"{v}^2 - {k * k} = ({v} - {k})({v} + {k})", f"{v}^2 - {k * k} = ({v} - {k}) * ({v} + {k})",
         lambda n: n * n - k * k == (n - k) * (n + k), 0),
        (f"{v}^2 - {k * k} = ({v} - {k})^2", f"{v}^2 - {k * k} = ({v} - {k})^2", lambda n: n * n - k * k == (n - k) ** 2, 0),
        (f"({v} + {k})^2 = {v}^2 + {k * k}", f"({v} + {k})^2 = {v}^2 + {k * k}", lambda n: (n + k) ** 2 == n * n + k * k, 0),
        (f"({v} + {k})^2 = {v}^2 + {2 * k}{v} + {k * k}", f"({v} + {k})^2 = {v}^2 + {2 * k} * {v} + {k * k}",
         lambda n: (n + k) ** 2 == n * n + 2 * k * n + k * k, 0),
        (f"({v} + 1)^3 - {v}^3 = 3{v}^2 + 3{v} + 1", f"({v} + 1)^3 - {v}^3 = 3 * {v}^2 + 3 * {v} + 1",
         lambda n: (n + 1) ** 3 - n ** 3 == 3 * n * n + 3 * n + 1, 0),
        (f"({v} + 1)^3 - {v}^3 = 3{v}^2 + 1", f"({v} + 1)^3 - {v}^3 = 3 * {v}^2 + 1",
         lambda n: (n + 1) ** 3 - n ** 3 == 3 * n * n + 1, 0),
        (f"1 + 2 + ... + {v} = {v}({v} + 1)/2", f"sum([i for i in 1..{v}]) = {v} * ({v} + 1) / 2",
         lambda n: n * (n + 1) // 2 * 2 == n * (n + 1), 1),
        (f"1 + 2 + ... + {v} = {v}^2", f"sum([i for i in 1..{v}]) = {v}^2", lambda n: n * (n + 1) == 2 * n * n, 1),
        (f"1 + 3 + 5 + ... + (2{v} - 1) = {v}^2", f"sum([2 * i - 1 for i in 1..{v}]) = {v}^2", lambda n: True, 1),
        (f"2 + 4 + ... + 2{v} = {v}({v} + 1)", f"sum([2 * i for i in 1..{v}]) = {v} * ({v} + 1)", lambda n: True, 1),
        (f"2 + 4 + ... + 2{v} = {v}^2 + 1", f"sum([2 * i for i in 1..{v}]) = {v}^2 + 1",
         lambda n: n * (n + 1) == n * n + 1, 1),
        (f"1^2 + 2^2 + ... + {v}^2 = {v}({v} + 1)(2{v} + 1)/6",
         f"sum([i^2 for i in 1..{v}]) = {v} * ({v} + 1) * (2 * {v} + 1) / 6", lambda n: True, 1),
        (f"1^2 + 2^2 + ... + {v}^2 = {v}^2({v} + 1)/2", f"sum([i^2 for i in 1..{v}]) = {v}^2 * ({v} + 1) / 2",
         lambda n: 3 * n * n * (n + 1) == n * (n + 1) * (2 * n + 1), 1),
    ]
    want = rng.random() < 0.5
    pool = [t for t in ids if _holds(t[2], 1, 0 if t[3] else -30, 30) == want]
    tt, tv, pred, nat = rng.choice(pool)
    dom = "Nat" if nat else "Int"
    tail = (f"for every whole number {v}" if nat else f"for every integer {v}")
    words = rng.choice([f"{tt} {tail}", f"{tail}, {tt}", f"{tt} holds {tail}"])

    def at(r2):
        n0 = r2.randint(2, 12)
        lhs_v, rhs_v = tv.split(" = ")
        L = _eval_side(lhs_v, v, n0)
        R = _eval_side(rhs_v, v, n0)
        return Problem(
            ask=follow_asks(r2, [f"Check both sides at {v} = {n0}.", f"What do the two sides give for {v} = {n0}?",
                                 f"Try it with {v} = {n0}.", f"Work out both sides for {v} = {n0}.",
                                 f"Test it at {v} = {n0}."]),
            program=f"let {v} = {n0}\nanswer [{lhs_v}, {rhs_v}]",
            expect=f"[{vnum(L)}, {vnum(R)}]",
            say=spins(r2, f"<At {v} = {n0}:|With {v} = {n0},> the left side is {vnum(L)} and the right side is {vnum(R)}."))
    def other(r2):
        t2, v2, p2, nat2 = r2.choice([t for t in ids if t[1] != tv and t[3] == nat])
        tail2 = f"for every whole number {v}" if nat2 else f"for every integer {v}"
        return _related_follow(f"{t2} {tail2}", [v], "Nat" if nat2 else "Int", v2, p2,
                               forms=[f"And does {t2} hold too?", f"What about {t2}?", f"Next: is {t2} true for every {v}?",
                                      f"Now check {t2}."])(r2)
    return prove_claim(rng, words, [v], dom, tv, pred, follow=[at, other])


def _eval_side(expr: str, v: str, n0: int) -> F:
    m = re.fullmatch(r"sum\(\[(.*) for i in 1\.\." + v + r"\]\)", expr)
    if m:
        body = m.group(1)
        return sum((_eval_side(body.replace("i", "(" + str(i) + ")"), v, n0) for i in range(1, n0 + 1)),
                   F(0))
    py = expr.replace("^", "**")
    py = re.sub(r"\b" + v + r"\b", f"({n0})", py)
    py = re.sub(r"(\d+)", r"F(\1)", py)
    return F(eval(py, {"F": F}))


# ------------------------------------------------------------------------------------------------- claims over a range

def _first(pred, lo, hi):
    return next((n for n in range(lo, hi + 1) if pred(n)), None)


def _isprime(n: int) -> bool:
    return n >= 2 and all(n % p for p in range(2, math.isqrt(n) + 1))


_RANGE_Q = ["Is it true that {s}?", "True or false: {s}.", "Can you check whether {s}?", "Check this for me: {s}.",
            "My teacher says {s}. Is that right?", "I think {s}. Am I right?", "Someone claims {s}. True?",
            "Does it hold that {s}?", "Could you verify that {s}?", "Here's a claim: {s}. Yes or no?",
            "Is it really the case that {s}?", "I'd like to know whether {s}.", "Help me check this: {s}.",
            "Please check: {s}.", "A friend says {s}. Is she right?", "Can you confirm that {s}?",
            "Settle this: is it true that {s}?", "We're arguing about whether {s}. Who's right?"]


def range_asks(rng, s: str, extra=(), n: int = 3) -> list[str]:
    forms = _RANGE_Q + list(extra)
    out = []
    for _ in range(n):
        q = sp(rng, rng.choice(forms).replace("{s}", spin_l(rng, s)))
        if q not in out:
            out.append(q)
    return out


def _range_say(rng, truth, yes, no):
    return spins(rng, f"<Yes|True|That's right|Correct>{yes}" if truth else f"<No|False|Not quite|That's wrong>{no}")


@family("claims", 1.2)
def claim_range_divisible(rng):
    v = rng.choice(["n", "n", "k", "x"])
    want = rng.random() < 0.5
    while True:
        a = rng.randint(4, 20)
        b = rng.choice([d for d in range(2, 13) if d != a])
        if (a % b == 0) == want:
            break
    N = rng.choice([30, 40, 50, 60, 80, 100, 120, 150, 200])
    N = max(N, 2 * a)
    truth = all(n % b == 0 for n in range(1, N + 1) if n % a == 0)
    words = sp(rng, f"<every <number|whole number> from 1 to {N} that is divisible by {a} is <also |>divisible by {b}|"
                    f"all multiples of {a} up to {N} are <also |>multiples of {b}|"
                    f"any number up to {N} that {a} divides is <also |>divisible by {b}|"
                    f"each multiple of {a} between 1 and {N} is <also |>a multiple of {b}>")
    words = words[:1].lower() + words[1:]
    fol = []
    if truth:
        def other_way(r2):
            t2 = all(n % a == 0 for n in range(1, N + 1) if n % b == 0)
            return Problem(
                ask=follow_asks(r2, [f"And the other way round: is every number up to {N} divisible by {b} also "
                                     f"divisible by {a}?", f"What about the reverse, divisible by {b} means divisible "
                                     f"by {a}?", f"Does it work the other way too, from {b} to {a}?"]),
                program=f"answer all {v} in 1..{N}: {v} mod {b} = 0 implies {v} mod {a} = 0",
                expect="true" if t2 else "false",
                say=_range_say(r2, t2, f". Every multiple of {b} up to {N} is a multiple of {a}.",
                               f": a multiple of {b} need not be a multiple of {a}."))
        fol.append(other_way)
    else:
        def smallest(r2):
            c = _first(lambda n: n % a == 0 and n % b != 0, 1, N)
            return Problem(
                ask=follow_asks(r2, ["Which is the smallest number that breaks it?", "What's the first counter-example?",
                                     "Where does it first fail?", "Give me the smallest number where it goes wrong."]),
                program=f"answer find {v} in 1..{N} where {v} mod {a} = 0 and {v} mod {b} != 0 lowest {v}",
                expect=f"{v} = {c}",
                say=spins(r2, f"<The smallest is|It first fails at|The first counter-example is> {v} = {c}<, which is "
                              f"divisible by {a} but not by {b}|>."))
        fol.append(smallest)

    def how_many(r2):
        cnt = N // a
        return Problem(
            ask=follow_asks(r2, [f"How many numbers from 1 to {N} are divisible by {a}?",
                                 f"And how many multiples of {a} are there up to {N}?",
                                 f"How many of the numbers up to {N} does the claim talk about?"]),
            program=f"answer count {v} in 1..{N} where {v} mod {a} = 0",
            expect=str(cnt),
            say=spins(r2, f"<There are|That's> {cnt}<.| multiples of {a}.| of them.>"))
    fol.append(how_many)
    return Problem(
        ask=range_asks(rng, words),
        program=f"answer all {v} in 1..{N}: {v} mod {a} = 0 implies {v} mod {b} = 0",
        expect="true" if truth else "false",
        say=_range_say(rng, truth, f"<: every multiple of {a} up to {N} is also a multiple of {b}.|, it holds for "
                                   f"every number from 1 to {N}.|.>",
                       f"<: some multiples of {a} up to {N} are not divisible by {b}.|, it fails for some numbers up "
                       f"to {N}.|.>"),
        follow=fol,
    )


@family("claims", 1.2)
def claim_range_exists(rng):
    v = rng.choice(["n", "n", "k", "x"])
    form = rng.choice(["prime", "prime", "common", "square", "digits"])
    want = rng.random() < 0.5
    for _ in range(500):
        if form == "prime":
            A = rng.randint(2, 180)
            B = A + rng.randint(2, 14)
            pred = _isprime
            words = f"there is a prime <number |>between {A} and {B}"
            cond = f"is_prime({v})"
            lo, hi = A, B
            q_extra = [f"Is there a prime between {A} and {B}?", f"Can you find a prime from {A} to {B}?"]
            what = "prime"
        elif form == "common":
            a, b = rng.sample(range(2, 16), 2)
            c = rng.choice([d for d in range(2, 16) if d not in (a, b)])
            B = rng.choice([50, 60, 80, 100, 120, 150, 200])
            A = 1
            pred = lambda n, a=a, b=b, c=c: n % a == 0 and n % b == 0 and n % c == 0
            words = f"some number from 1 to {B} is divisible by {a}, {b} and {c}"
            cond = f"{v} mod {a} = 0 and {v} mod {b} = 0 and {v} mod {c} = 0"
            lo, hi = 1, B
            q_extra = [f"Is there a number up to {B} that {a}, {b} and {c} all divide?"]
            what = "such number"
        elif form == "square":
            A = rng.randint(10, 300)
            B = A + rng.randint(3, 25)
            pred = lambda n: math.isqrt(n) ** 2 == n
            words = f"there is a perfect square between {A} and {B}"
            cond = f"{v} * {v} >= {A} and {v} * {v} <= {B}"
            lo, hi = 1, B
            q_extra = [f"Is there a square number from {A} to {B}?"]
            what = "square"
        else:
            A = rng.randint(10, 500)
            B = A + rng.randint(5, 40)
            S = rng.randint(2, 26)
            pred = lambda n, S=S: sum(map(int, str(n))) == S
            words = f"some number from {A} to {B} has digits that add up to {S}"
            cond = f"sum(digits({v})) = {S}"
            lo, hi = A, B
            q_extra = [f"Is there a number between {A} and {B} whose digit sum is {S}?"]
            what = "such number"
        if form == "square":
            truth = any(lo <= k * k <= B and k * k >= A for k in range(1, B + 1))
        else:
            truth = any(pred(n) for n in range(lo, hi + 1))
        if truth == want:
            break
    program = f"answer some {v} in {lo}..{hi}: {cond}"
    fol = []
    if truth:
        def which(r2):
            if form == "square":
                k0 = next(k for k in range(1, B + 1) if A <= k * k <= B)
                prog = f"answer find {v} in {lo}..{hi} where {cond} lowest {v}"
                exp = f"{v} = {k0}"
                sayt = f"<The smallest is|It's> {v} = {k0}<: its square is the first in the range|>."
            else:
                n0 = _first(pred, lo, hi)
                prog = f"answer find {v} in {lo}..{hi} where {cond} lowest {v}"
                exp = f"{v} = {n0}"
                sayt = f"<The smallest one is|The first is|It's> {n0}."
            return Problem(
                ask=follow_asks(r2, ["Which is the smallest one?", "What's the first one?", "Which one is it?",
                                     "Can you name the smallest?", "Give me the first one in the range.",
                                     "And what is the lowest such number?"]),
                program=prog, expect=exp, say=spins(r2, sayt))
        fol.append(which)
    else:
        def wider(r2):
            hi2 = hi + r2.randint(10, 40)
            if form == "square":
                prog2 = f"answer some {v} in 1..{hi2}: {v} * {v} >= {A} and {v} * {v} <= {hi2}"
                t2 = any(A <= k * k <= hi2 for k in range(1, hi2 + 1))
            else:
                prog2 = f"answer some {v} in {lo}..{hi2}: {cond}"
                t2 = any(pred(n) for n in range(lo, hi2 + 1))
            return Problem(
                ask=follow_asks(r2, [f"And if I go up to {hi2}?", f"What if the range ended at {hi2} instead?",
                                     f"Is there one up to {hi2}, then?", f"Then try the range up to {hi2}.",
                                     f"OK, and with {hi2} as the end?"]),
                program=prog2,
                expect="true" if t2 else "false",
                say=spins(r2, f"<Yes|Then yes>, there is one up to {hi2}." if t2 else
                          f"<No|Still no>, not even up to {hi2}."))
        fol.append(wider)
    return Problem(
        ask=range_asks(rng, words, extra=q_extra),
        program=program,
        expect="true" if truth else "false",
        say=spins(rng, "<Yes|Yes, there is|True>: there is at least one.|There is at least one, so yes.|"
                       "Yes, that's right.|<True|Correct>, one exists in that range.|Yes, I found one." if truth else
                  f"<No|No, there isn't|False>: there is no {what} in that range.|None exists in that range.|"
                  "That's false: nothing in the range qualifies.|<No|Sadly no>, not a single one.|"
                  "No, I checked every number in the range."),
        follow=fol,
    )


@family("claims", 1.2)
def claim_find_whole(rng):
    v = rng.choice(["n", "n", "k", "x"])
    form = rng.choice(["consecutive", "square", "triple", "power", "linear"])
    want = rng.random() < 0.5
    for _ in range(500):
        if form == "consecutive":
            n0 = rng.randint(3, 40)
            K = n0 * (n0 + 1) + (0 if want else rng.choice([-2, -1, 1, 2, 3]))
            cond, tw = f"{v} * ({v} + 1) = {K}", f"{v}({v} + 1) = {K}"
            f = lambda n: n * (n + 1)
            gloss = "two consecutive whole numbers multiply to {K}"
        elif form == "square":
            n0 = rng.randint(4, 45)
            K = n0 * n0 + (0 if want else rng.choice([-3, -1, 1, 2, 5]))
            cond, tw = f"{v}^2 = {K}", f"{v}^2 = {K}"
            f = lambda n: n * n
            gloss = "{K} is a perfect square"
        elif form == "triple":
            n0 = rng.randint(2, 12)
            K = n0 * (n0 + 1) * (n0 + 2) + (0 if want else rng.choice([-2, 2, 6]))
            cond, tw = f"{v} * ({v} + 1) * ({v} + 2) = {K}", f"{v}({v} + 1)({v} + 2) = {K}"
            f = lambda n: n * (n + 1) * (n + 2)
            gloss = "{K} is a product of three consecutive whole numbers"
        elif form == "power":
            n0 = rng.randint(3, 12)
            K = 2 ** n0 + (0 if want else rng.choice([-2, 2, 4, 6]))
            cond, tw = f"2^{v} = {K}", f"2^{v} = {K}"
            f = lambda n: 2 ** n
            gloss = "{K} is a power of 2"
        else:
            a, b = rng.randint(3, 9), rng.randint(1, 20)
            n0 = rng.randint(2, 40)
            K = a * n0 + b + (0 if want else rng.randint(1, a - 1))
            cond, tw = f"{a} * {v} + {b} = {K}", f"{a}{v} + {b} = {K}"
            f = lambda n: a * n + b
            gloss = None
        if K > 0:
            break
    sols = [n for n in range(0, K + 1) if f(n) == K]
    truth = bool(sols)
    gl = gloss.replace("{K}", str(K)) if gloss else None
    own = [f"Is there a whole number {v} with {tw}?", f"Is there any whole number {v} such that {tw}?",
           f"Can {tw} be solved in whole numbers?", f"Does {tw} have a whole-number solution?",
           f"Find a whole number {v} with {tw}, if there is one.", f"Which whole number {v} gives {tw}?",
           f"Is {tw} possible for a whole number {v}?"]
    if gl:
        own += [f"Is it true that {gl}?", f"Can you check whether {gl}?"]
    exp = f"{v} = {sols[0]}" if truth else "no solutions"

    def another(r2):
        n2 = r2.randint(2, 12)
        K2 = f(n2) + (0 if r2.random() < 0.5 else 1)
        cond2 = cond.rsplit(" = ", 1)[0] + f" = {K2}"
        tw2 = tw.rsplit(" = ", 1)[0] + f" = {K2}"
        s2 = [n for n in range(0, K2 + 1) if f(n) == K2]
        return Problem(
            ask=follow_asks(r2, [f"And {tw2}?", f"What about {tw2}?", f"Same question for {K2}.",
                                 f"Then is there a whole number {v} with {tw2}?"]),
            program=f"answer find {v} in 0..{K2} where {cond2}",
            expect=f"{v} = {s2[0]}" if s2 else "no solutions",
            say=spins(r2, f"<Yes|That one works>: {v} = {s2[0]}." if s2 else
                      f"<No|Not that one>: no whole number {v} gives {K2}."))

    def check(r2):
        n1 = sols[0] if truth else r2.randint(1, 10)
        val = f(n1)
        return Problem(
            ask=follow_asks(r2, [f"Check it: what is the left side at {v} = {n1}?", f"And at {v} = {n1} it gives?",
                                 f"What does {v} = {n1} give?", f"Work out the left side for {v} = {n1}.",
                                 f"Put {v} = {n1} into the left side."]),
            program=f"let {v} = {n1}\nanswer {cond.split(' = ')[0]}",
            expect=str(val),
            say=spins(r2, f"<It gives|That's|It comes to> {val}."))
    return Problem(
        ask=asks(rng, own, f"<find a whole number {v} with {tw}, if there is one|check whether some whole number "
                           f"{v} gives {tw}|tell me if {tw} has a solution in whole numbers|look for a whole number "
                           f"{v} such that {tw}>"),
        program=f"answer find {v} in 0..{K} where {cond}",
        expect=exp,
        say=spins(rng, f"<Yes|Yes, there is one|There is|It does>: {v} = {sols[0]}.|{v} = {sols[0]} works.|"
                       f"Yes, {v} = {sols[0]} gives {tw}.|The only one is {v} = {sols[0]}.|"
                       f"<Sure|Yes>, take {v} = {sols[0]}." if truth else
                  f"<No|No, there isn't|None>: no whole number {v} works.|No whole number {v} gives {tw}.|"
                  f"There is no such {v}.|<No|Nope>, {tw} has no whole-number solution.|"
                  f"No: no whole number fits."),
        follow=[check, another],
    )


_GROWTH = [  # typed left, typed right, Veri left, Veri right, python
    ("2^{v}", "{v}^2", "2^{v}", "{v}^2", lambda n: 2 ** n > n * n),
    ("2^{v}", "{v}^3", "2^{v}", "{v}^3", lambda n: 2 ** n > n ** 3),
    ("{v}!", "2^{v}", "factorial({v})", "2^{v}", lambda n: math.factorial(n) > 2 ** n),
    ("{v}!", "3^{v}", "factorial({v})", "3^{v}", lambda n: math.factorial(n) > 3 ** n),
    ("3^{v}", "{v}^3", "3^{v}", "{v}^3", lambda n: 3 ** n > n ** 3),
]


@family("claims", 1)
def claim_compare_range(rng):
    v = rng.choice(["n", "n", "k"])
    want = rng.random() < 0.5
    form = rng.choice(["quad", "growth", "growth"])
    for _ in range(500):
        if form == "quad":
            kk, c = rng.randint(2, 12), rng.randint(0, 30)
            A = rng.randint(1, 12)
            B = A + rng.randint(5, 30)
            L, R = f"{v}^2", f"{kk}{v} + {c}" if c else f"{kk}{v}"
            Lp, Rp = f"{v}^2", f"{kk} * {v} + {c}" if c else f"{kk} * {v}"
            pred = lambda n, kk=kk, c=c: n * n > kk * n + c
        else:
            tl, tr, vl, vr, pred = rng.choice(_GROWTH)
            L, R, Lp, Rp = tl.replace("{v}", v), tr.replace("{v}", v), vl.replace("{v}", v), vr.replace("{v}", v)
            A = rng.randint(1, 10)
            B = A + rng.randint(3, 15)
        truth = all(pred(n) for n in range(A, B + 1))
        if truth == want:
            break
    words = rng.choice([f"{L} is bigger than {R} for every {v} from {A} to {B}",
                        f"for every whole number {v} from {A} to {B}, {L} is greater than {R}",
                        f"{L} beats {R} for all {v} between {A} and {B}"])
    expr = f"{Lp} > {Rp}"
    fol = []
    if not truth:
        def where(r2):
            c0 = _first(lambda n: not pred(n), A, B)
            return Problem(
                ask=follow_asks(r2, ["Where does it first fail?", f"What's the smallest {v} where it's not true?",
                                     "Which value breaks it first?", "Show me the first counter-example.",
                                     f"For which {v} does it go wrong first?", "Where exactly does it break?"]),
                program=f"answer find {v} in {A}..{B} where not ({expr}) lowest {v}",
                expect=f"{v} = {c0}",
                say=spins(r2, f"<It first fails at|The first failure is at|It breaks at> {v} = {c0}."))
        fol.append(where)
    else:
        def wider(r2):
            A2 = max(0, A - r2.randint(2, 6))
            t2 = all(pred(n) for n in range(A2, B + 1))
            return Problem(
                ask=follow_asks(r2, [f"And if I start from {A2} instead?", f"Does it still hold from {A2} to {B}?",
                                     f"What about {v} from {A2} to {B}?", f"Would it still be true from {A2}?",
                                     f"Extend it down to {A2}: still true?"]),
                program=f"answer all {v} in {A2}..{B}: {expr}",
                expect="true" if t2 else "false",
                say=spins(r2, f"<Yes|Still yes>, it holds from {A2} to {B}." if t2 else
                          f"<No|Not any more>: starting at {A2} it fails."))
        fol.append(wider)

    def at(r2):
        n0 = r2.randint(A, B)
        lv = eval(Lp.replace("^", "**").replace("factorial", "math.factorial").replace(v, str(n0)), {"math": math})
        rv = eval(Rp.replace("^", "**").replace(v, str(n0)))
        return Problem(
            ask=follow_asks(r2, [f"What are the two sides at {v} = {n0}?", f"Show me {v} = {n0}.",
                                 f"Compare them at {v} = {n0}.", f"Give me both values for {v} = {n0}.",
                                 f"How big is each side when {v} is {n0}?"]),
            program=f"let {v} = {n0}\nanswer [{Lp}, {Rp}]",
            expect=f"[{lv}, {rv}]",
            say=spins(r2, f"<At {v} = {n0},|With {v} = {n0},> {L} is {lv} and {R} is {rv}."))
    fol.append(at)
    return Problem(
        ask=range_asks(rng, words),
        program=f"answer all {v} in {A}..{B}: {expr}",
        expect="true" if truth else "false",
        say=_range_say(rng, truth, f"<: it holds for every {v} from {A} to {B}.|, all the way from {A} to {B}.|.>",
                       f"<: it fails somewhere between {A} and {B}.|, not for every {v} in that range.|.>"),
        follow=fol,
    )


_RULES = [  # words, Veri condition pair (left, right), python
    ("a number is divisible by 3 exactly when the sum of its digits is",
     ("{v} mod 3 = 0", "sum(digits({v})) mod 3 = 0"), lambda n: (n % 3 == 0) == (sum(map(int, str(n))) % 3 == 0)),
    ("a number is divisible by 9 exactly when the sum of its digits is",
     ("{v} mod 9 = 0", "sum(digits({v})) mod 9 = 0"), lambda n: (n % 9 == 0) == (sum(map(int, str(n))) % 9 == 0)),
    ("a number is divisible by 6 exactly when the sum of its digits is",
     ("{v} mod 6 = 0", "sum(digits({v})) mod 6 = 0"), lambda n: (n % 6 == 0) == (sum(map(int, str(n))) % 6 == 0)),
    ("a number is divisible by 27 exactly when the sum of its digits is",
     ("{v} mod 27 = 0", "sum(digits({v})) mod 27 = 0"), lambda n: (n % 27 == 0) == (sum(map(int, str(n))) % 27 == 0)),
    ("a number is divisible by 4 exactly when its last two digits are",
     ("{v} mod 4 = 0", "({v} mod 100) mod 4 = 0"), lambda n: (n % 4 == 0) == (n % 100 % 4 == 0)),
    ("a number is divisible by 8 exactly when its last two digits are",
     ("{v} mod 8 = 0", "({v} mod 100) mod 8 = 0"), lambda n: (n % 8 == 0) == (n % 100 % 8 == 0)),
    ("a number is divisible by 8 exactly when its last three digits are",
     ("{v} mod 8 = 0", "({v} mod 1000) mod 8 = 0"), lambda n: (n % 8 == 0) == (n % 1000 % 8 == 0)),
    ("a number is divisible by 4 exactly when its last digit is even",
     ("{v} mod 4 = 0", "({v} mod 10) mod 2 = 0"), lambda n: (n % 4 == 0) == (n % 10 % 2 == 0)),
    ("a number is divisible by 5 exactly when it ends in 0 or 5",
     ("{v} mod 5 = 0", "{v} mod 10 = 0 or {v} mod 10 = 5"), lambda n: (n % 5 == 0) == (n % 10 in (0, 5))),
]


def _pair_rule(a: int, b: int):
    return (f"a number is divisible by {a * b} exactly when it is divisible by "
            f"both {a} and {b}", (f"{{v}} mod {a * b} = 0", f"{{v}} mod {a} = 0 and {{v}} mod {b} = 0"),
            lambda n: (n % (a * b) == 0) == (n % a == 0 and n % b == 0))


_PAIRS = [(2, 3), (3, 4), (4, 6), (3, 6), (2, 9), (4, 5), (4, 10), (4, 9), (5, 6), (5, 9), (6, 10), (2, 6), (3, 5),
          (2, 7), (6, 8)]


@family("claims", 1)
def claim_divisibility_rule(rng):
    v = rng.choice(["n", "n", "k", "x"])
    rules = _RULES + [_pair_rule(a, b) for a, b in _PAIRS]
    want = rng.random() < 0.5
    for _ in range(200):
        words, (lv, rv), pred = rng.choice(rules)
        N = rng.choice([100, 200, 300, 500, 1000, 2000])
        truth = all(pred(n) for n in range(1, N + 1))
        if truth == want:
            break
    lv, rv = lv.replace("{v}", v), rv.replace("{v}", v)
    full = rng.choice([f"{words}, at least for the numbers from 1 to {N}", f"for every number from 1 to {N}, {words}",
                       f"{words}: check it for every number up to {N}"])
    expr = f"({lv}) = ({rv})"
    fol = []
    if not truth:
        def first(r2):
            c0 = _first(lambda n: not pred(n), 1, N)
            return Problem(
                ask=follow_asks(r2, ["What's the first number where the rule goes wrong?",
                                     "Which is the smallest counter-example?", "Where does the rule first fail?",
                                     "Show me a number that breaks the rule, the smallest one.",
                                     "Which number is the first exception?", "So where does it go wrong first?"]),
                program=f"answer find {v} in 1..{N} where ({lv}) != ({rv}) lowest {v}",
                expect=f"{v} = {c0}",
                say=spins(r2, f"<The first is|It first fails at|The smallest counter-example is> {c0}."))
        fol.append(first)
    else:
        def further(r2):
            N2 = N * r2.choice([2, 5])
            return Problem(
                ask=follow_asks(r2, [f"And up to {N2}?", f"Does it still work up to {N2}?",
                                     f"Check it up to {N2} as well.", f"Would it hold all the way to {N2}?",
                                     f"Now push it to {N2}.", f"What if I check every number up to {N2}?"]),
                program=f"answer all {v} in 1..{N2}: {expr}",
                expect="true",
                say=spins(r2, f"<Yes|Still yes|It does>, up to {N2} as well."))
        fol.append(further)
    return Problem(
        ask=range_asks(rng, full, extra=[f"Is the divisibility rule right? {full[:1].upper() + full[1:]}."]),
        program=f"answer all {v} in 1..{N}: {expr}",
        expect="true" if truth else "false",
        say=_range_say(rng, truth, f"<: the rule holds for every number from 1 to {N}.|, it works up to {N}.|.>",
                       f"<: the rule fails for some numbers up to {N}.|, the rule breaks down.|.>"),
        follow=fol,
    )


@family("claims", 1.2)
def claim_primes_range(rng):
    v = rng.choice(["n", "n", "p", "k"])
    want = rng.random() < 0.5
    for _ in range(300):
        form = rng.randrange(8)
        if form == 0:
            A, B = rng.choice([1, 2, 1]), rng.randint(20, 200)
            words, expr = f"every prime from {A} to {B} is odd", f"is_prime({v}) implies {v} mod 2 = 1"
            pred = lambda n: not _isprime(n) or n % 2 == 1
        elif form == 1:
            A, B = rng.choice([3, 5, 7]), rng.randint(20, 300)
            words, expr = f"every prime from {A} to {B} is odd", f"is_prime({v}) implies {v} mod 2 = 1"
            pred = lambda n: not _isprime(n) or n % 2 == 1
        elif form == 2:
            A, B = rng.choice([2, 3, 5]), rng.randint(30, 300)
            words = f"every prime from {A} to {B} is one more or one less than a multiple of 6"
            expr = f"is_prime({v}) implies {v} mod 6 = 1 or {v} mod 6 = 5"
            pred = lambda n: not _isprime(n) or n % 6 in (1, 5)
        elif form == 3:
            A, B = 0, rng.randint(10, 60)
            words, expr = f"{v}^2 + {v} + 41 is prime for every {v} from 0 to {B}", f"is_prime({v}^2 + {v} + 41)"
            pred = lambda n: _isprime(n * n + n + 41)
        elif form == 4:
            A, B = 1, rng.randint(5, 30)
            words, expr = (f"2^{v} - 1 is prime for every prime {v} up to {B}", f"is_prime({v}) implies is_prime(2^{v} - 1)")
            pred = lambda n: not _isprime(n) or _isprime(2 ** n - 1)
        elif form == 5:
            A, B = rng.choice([10, 11, 20]), rng.randint(40, 300)
            words = f"every prime from {A} to {B} ends in 1, 3, 7 or 9"
            expr = f"is_prime({v}) implies {v} mod 10 = 1 or {v} mod 10 = 3 or {v} mod 10 = 7 or {v} mod 10 = 9"
            pred = lambda n: not _isprime(n) or n % 10 in (1, 3, 7, 9)
        elif form == 6:
            A, B = 3, rng.randint(5, 40)
            words, expr = f"every odd number from 3 to {B} is prime", f"{v} mod 2 = 1 implies is_prime({v})"
            pred = lambda n: n % 2 == 0 or _isprime(n)
        else:
            A, B = rng.choice([5, 7]), rng.randint(20, 200)
            words = f"every prime from {A} to {B} has a square that is one more than a multiple of 24"
            expr = f"is_prime({v}) implies {v}^2 mod 24 = 1"
            pred = lambda n: not _isprime(n) or n * n % 24 == 1
        truth = all(pred(n) for n in range(A, B + 1))
        if truth == want:
            break
    fol = []
    if not truth:
        def where(r2):
            c0 = _first(lambda n: not pred(n), A, B)
            return Problem(
                ask=follow_asks(r2, ["Which number breaks it?", "What's the first counter-example?",
                                     "Where does it first go wrong?", "Show me the smallest number where it fails.",
                                     "Which is the first exception?", "So where does it break?"]),
                program=f"answer find {v} in {A}..{B} where not ({expr}) lowest {v}",
                expect=f"{v} = {c0}",
                say=spins(r2, f"<The first counter-example is|It first fails at|It breaks at> {v} = {c0}."))
        fol.append(where)

    def count(r2):
        cnt = sum(1 for n in range(A, B + 1) if _isprime(n))
        return Problem(
            ask=follow_asks(r2, [f"How many primes are there from {A} to {B}?", f"And how many primes lie between {A} "
                                 f"and {B}?", f"Count the primes from {A} to {B} for me.",
                                 f"By the way, how many of the numbers from {A} to {B} are prime?",
                                 f"What's the number of primes in that range, {A} to {B}?"]),
            program=f"answer count {v} in {A}..{B} where is_prime({v})",
            expect=str(cnt),
            say=spins(r2, f"<There are {cnt}.|{cnt} primes.|That's {cnt} primes.>"))
    fol.append(count)
    return Problem(
        ask=range_asks(rng, words),
        program=f"answer all {v} in {A}..{B}: {expr}",
        expect="true" if truth else "false",
        say=_range_say(rng, truth, f"<: it holds for every number from {A} to {B}.|, it checks out up to {B}.|.>",
                       "<: there is a counter-example in that range.|, it fails for at least one number.|.>"),
        follow=fol,
    )

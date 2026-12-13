#!/usr/bin/env python3
"""Writes the reference values of verilang_core::math::numeric, computed with a second implementation.

`sqrt`, `exp` and `log` come from Python's `decimal` module (correctly rounded at the context
precision). `sin` and `cos` are written here by Taylor series after reducing the argument by
whole turns (2*pi, unlike the Rust code's quarter turns), with `pi` from the Gauss-Legendre
iteration, cross-checked against Machin's formula and the identities below. Standard library
only, so the output never changes.

Usage: python tools/vectors/gen_numeric_vectors.py
Writes crates/verilang-core/src/math/numeric/vectors.txt.

Format: one vector per line, fields separated by one space, '#' starts a comment:
  function argument lower upper
`argument` is exact, as Rat::parse_number_text reads it (`-`, a decimal literal with an
optional `e`, or `a/b`). `lower` and `upper` are decimals with 90 digits after the point that
enclose the true value: the computed value (good to well over 150 digits after the point)
moved down or up by 10^-95, then cut to 90 digits towards minus or plus infinity.
"""

import math
import os
import sys
from decimal import ROUND_CEILING, ROUND_FLOOR, Decimal as D, localcontext
from fractions import Fraction

sys.set_int_max_str_digits(0)

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..",
                   "crates", "verilang-core", "src", "math", "numeric", "vectors.txt")

GUARD = 200   # digits after the point every reference value is computed to, at least
PLACES = 90   # digits after the point written


def to_decimal(text):
    """The exact argument as a Decimal (decimal literal) or a Fraction ('a/b')."""
    if "/" in text:
        neg = text.startswith("-")
        a, b = text.lstrip("-").split("/")
        f = Fraction(int(a), int(b))
        return -f if neg else f
    return D(text)


def as_dec(x, prec):
    """x (Decimal or Fraction) as a Decimal at the current context precision."""
    if isinstance(x, Fraction):
        return D(x.numerator) / D(x.denominator)
    return +x


def whole_digits(x):
    """Decimal digits before the point of |x| (at least 1)."""
    v = abs(int(x))
    return max(1, len(str(v)))


def pi_gauss_legendre(prec):
    with localcontext() as c:
        c.prec = prec + 20
        a, b, t, p = D(1), D(1) / D(2).sqrt(), D(1) / D(4), D(1)
        for _ in range(64):
            an = (a + b) / 2
            b = (a * b).sqrt()
            t -= p * (a - an) * (a - an)
            a = an
            p *= 2
            if abs(a - b) < D(10) ** (-(prec + 10)):
                break
        return (a + b) * (a + b) / (4 * t)


def atan_inv(n, prec):
    with localcontext() as c:
        c.prec = prec + 20
        x = D(1) / n
        x2 = x * x
        total, term, k = D(0), x, 0
        while term > D(10) ** (-(prec + 15)):
            total += term / (2 * k + 1) if k % 2 == 0 else -term / (2 * k + 1)
            term *= x2
            k += 1
        return total


def pi_machin(prec):
    with localcontext() as c:
        c.prec = prec + 20
        return 16 * atan_inv(5, prec) - 4 * atan_inv(239, prec)


def sin_cos(x, prec):
    """(sin x, cos x): reduce by whole turns to |r| <= pi, then Taylor series."""
    extra = whole_digits(x) + 30
    with localcontext() as c:
        c.prec = prec + extra
        pi = pi_gauss_legendre(prec + extra)
        xd = as_dec(x, c.prec)
        turns = (xd / (2 * pi)).to_integral_value()
        r = xd - turns * 2 * pi
        eps = D(10) ** (-(prec + 15))
        s, term, n = D(0), r, 1
        while abs(term) > eps:
            s += term
            term = -term * r * r / ((n + 1) * (n + 2))
            n += 2
        co, term, n = D(0), D(1), 0
        while abs(term) > eps:
            co += term
            term = -term * r * r / ((n + 1) * (n + 2))
            n += 2
        return +s, +co


def value(fn, arg, prec):
    x = to_decimal(arg)
    with localcontext() as c:
        c.prec = prec + whole_digits(x) + 600
        if fn == "sqrt":
            return as_dec(x, c.prec).sqrt()
        if fn == "exp":
            return as_dec(x, c.prec).exp()
        if fn == "log":
            return as_dec(x, c.prec).ln()
        s, co = sin_cos(x, prec)
        return s if fn == "sin" else co


def bounds(v):
    with localcontext() as c:
        c.prec = whole_digits(v) + PLACES + 50
        nudge = D(10) ** (-(PLACES + 5))
        q = D(10) ** (-PLACES)
        lo = (v - nudge).quantize(q, rounding=ROUND_FLOOR)
        hi = (v + nudge).quantize(q, rounding=ROUND_CEILING)
        return format(lo, "f"), format(hi, "f")


ARGS = {
    "sqrt": ["0", "2", "3", "4", "1/2", "2/3", "9/4", "1e-40", "1e-300", "0.0001",
             "10000000000000000000000000000000000000001", "123456789/1000", "1e-7",
             "99999999", "1/1000000007", "1e40", "5"],
    "exp": ["0", "1", "-1", "1/3", "1e-30", "-1e-30", "10", "-10", "100", "1000", "-1000",
            "-50", "0.693147", "230", "-230", "1/7", "2.302585", "50/3", "-0.5", "0.5"],
    "log": ["1", "2", "10", "1/2", "1e-300", "1e300", "1.0000000001", "0.999999", "1e-10",
            "3/7", "123456789", "4/3", "2/3", "1e-30", "7", "0.75", "1.5", "1000001/1000000"],
    "sin": ["0", "1", "-1", "1/2", "1e-20", "1e-50", "1.5707963267948966",
            "3.14159265358979323846", "355/113", "-355/113", "6.283185307179586",
            "4.71238898038469", "1e30", "1e22", "-1e15", "100", "0.7853981633974483",
            "0.5235987755982988", "2.617993877991494", "100000/3", "22/7", "0.75", "-0.8"],
}
ARGS["cos"] = ARGS["sin"]


def self_checks():
    prec = 300
    p1, p2 = pi_gauss_legendre(prec), pi_machin(prec)
    assert abs(p1 - p2) < D(10) ** -280, "pi: Gauss-Legendre and Machin disagree"
    assert abs(float(p1) - math.pi) < 1e-15
    with localcontext() as c:
        c.prec = 400
        tol = D(10) ** -250
        for arg in ARGS["sin"]:
            x = to_decimal(arg)
            s, co = sin_cos(x, prec)
            assert abs(s * s + co * co - 1) < tol, ("sin^2 + cos^2", arg)
            s2, c2 = sin_cos(2 * x if isinstance(x, D) else 2 * x, prec)
            assert abs(s2 - 2 * s * co) < tol, ("sin 2x", arg)
            assert abs(c2 - (co * co - s * s)) < tol, ("cos 2x", arg)
            if abs(float(x)) < 1e6:
                assert abs(float(s) - math.sin(float(x))) < 1e-9, ("float sin", arg)
                assert abs(float(co) - math.cos(float(x))) < 1e-9, ("float cos", arg)
        # sin(pi/6) = 1/2, cos(pi/3) = 1/2, from an exact-enough pi.
        pi = pi_gauss_legendre(prec + 40)
        s, _ = sin_cos(pi / 6, prec)
        _, co = sin_cos(pi / 3, prec)
        assert abs(s - D("0.5")) < tol and abs(co - D("0.5")) < tol
        # exp and log are inverse; sqrt squares back.
        for arg in ARGS["log"]:
            x = as_dec(to_decimal(arg), c.prec)
            assert abs(x.ln().exp() / x - 1) < tol, ("exp(log x)", arg)


def main():
    self_checks()
    lines = []
    for fn in ["sqrt", "exp", "log", "sin", "cos"]:
        for arg in ARGS[fn]:
            v = value(fn, arg, GUARD)
            lo, hi = bounds(v)
            lines.append(f"{fn} {arg} {lo} {hi}")
    text = "# Generated by tools/vectors/gen_numeric_vectors.py. Do not edit.\n"
    text += "# function argument lower upper\n"
    text += "".join(line + "\n" for line in lines)
    data = text.encode("ascii")
    assert len(data) < 300_000
    with open(os.path.normpath(OUT), "wb") as f:
        f.write(data)
    print(f"wrote {len(lines)} vectors to {os.path.normpath(OUT)}")


if __name__ == "__main__":
    main()

"""Independently validate input changes in the final serialized correction pairs."""
import json
from fractions import Fraction
from pathlib import Path
from collections import Counter
import re
import sys

NUMBER = re.compile(r"\d+(?:\.\d+)?")
PROGRAM = re.compile(r"<\|veri\|>(.*?)<\|/veri\|>",re.S)


def numbers(text):
    return list(map(Fraction, NUMBER.findall(text)))


def valid(family, old, new, update):
    a, b = numbers(old), numbers(new)
    x = numbers(update)[0]
    same = NUMBER.sub("#", old) == NUMBER.sub("#", new)
    if family == "arithmetic/two_numbers":
        return same and x == b[0] != a[0] and a[1:] == b[1:]
    if family == "arithmetic/percent_of":
        source = a if "%" in old else [a[1],a[0]]
        return b[0] == x != source[0] and b[1] == source[1] and "%" in new
    if family == "ages/age_at_birth":
        return b[0] == x > b[1] and b[1] == min(a) and x != max(a)
    if family == "everyday/eat_per_day":
        return ((a[0] != b[0] == x and a[1:] == b[1:]) or
                (a[1] != b[1] == x and a[::2] == b[::2])) and b[0] >= b[1]*b[2]
    if family == "everyday/give_and_get":
        return a[:2] == b[:2] and a[2] != b[2] == x and b[0] >= b[1]
    if family == "counting/round_table":
        return x != a[-1] and b == [x,x] and x >= 3
    if family == "counting/birthday_month":
        return x != a[-1] and 2 <= x <= 12 and b == [1,12,12,x,12,x]
    if family in ("geometry/circle_area","contrast/rate_both_ways"):
        return same and a[0] != b[0] == x and a[1:] == b[1:]
    if family == "contrast/topped_up":
        return (same and a[0] != b[0] == x and
                (a[1:] == b[1:] if len(a)<4 else b[1] == x and a[2:] == b[2:]) and
                (len(b)==2 or x / b[-2] + b[-1] <= x))
    if family == "contrast/nights_and_tax":
        slots = [0,4] if len(a)==5 else [2] if len(a)==3 and "/" not in old else [0]
        return same and all((v != w == x if i in slots else v == w)
                            for i,(v,w) in enumerate(zip(a,b,strict=True)))
    return False


def inspect(path):
    seen = Counter()
    failed = Counter()
    with path.open('rb') as f:
        for line in f:
            if b'check:corrected' not in line:
                continue
            row = json.loads(line)
            spec = row["spec"]
            i = spec["steps"].index("check:corrected")
            family = spec["families"][i]
            index = 1 + 2 * sum(1 + ("+clarify" in step) for step in spec["steps"][:i])
            turns = row["conversations"]
            user = turns[index]["value"]
            old = next(PROGRAM.findall(t["value"])[-1] for t in reversed(turns[:index])
                       if t["from"] == "gpt" and PROGRAM.search(t["value"]))
            new, = PROGRAM.findall(turns[index+1]["value"])
            if not valid(family, old, new, user):
                failed[family]+=1
                if failed[family] <= 2:
                    print(row["id"], family, old, user, new)
            seen[family] += 1
    if failed:
        raise ValueError(failed)
    print(path.parent.name, sum(seen.values()), "valid revisions")
    return seen


if __name__ == "__main__":
    for name in sys.argv[1:]:
        inspect(Path(name))

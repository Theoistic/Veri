"""Puzzles on a board or a grid, and small games and scores.

Every grid is drawn at random and solved here in Python: by backtracking (sudoku, Latin squares, queens), by a
breadth-first search that tries its moves in the order the Veri `search` does and compares whole states as it does
(knights, mazes, counters), or by counting. A question that asks for "the" answer is redrawn until it has exactly
one. A grid is written in the question as rows of text on their own lines; the sentences around it are spun, the rows
are not. None of this asks Veri: `gen.py check` compares these answers with what Veri prints.
"""

from __future__ import annotations

import itertools
from collections import deque
from fractions import Fraction
from functools import lru_cache
from math import comb

from core import Problem, an, and_list, dec, family, money, ordinal, people, pick, plural, spin, vnum

# ------------------------------------------------------------------------------------------------- helpers


def _v(x) -> str:
    """A value as Veri prints it: texts quoted, lists in brackets, true and false."""
    if isinstance(x, bool):
        return "true" if x else "false"
    if isinstance(x, str):
        return f'"{x}"'
    if isinstance(x, (list, tuple)):
        return "[" + ", ".join(_v(y) for y in x) + "]"
    return vnum(x)


def _cap(s: str) -> str:
    return s[:1].upper() + s[1:]


def _board(rng, rows, intro: str, legend: str, question: str) -> str:
    """A question around a grid: the spun sentences, and the rows on their own lines as written."""
    grid = "\n".join(rows)
    i, l, q = spin(rng, intro), spin(rng, legend) if legend else "", spin(rng, question)
    k = rng.randrange(3)
    if k == 0:
        return f"{i} {l}".strip() + f"\n{grid}\n{q}"
    if k == 1:
        return f"{i}\n{grid}\n" + f"{l} {q}".strip()
    return f"{q} {i} {l}".strip() + f"\n{grid}"


def _cell(r: int, c: int) -> str:
    """A spin text naming a cell by row (from the top) and column (from the left)."""
    return f"<row {r}, column {c}|row {r} and column {c}|the {ordinal(c)} cell of row {r}>"


def _at(r: int, c: int) -> str:
    """A spin text naming a square by row and column, after "the square ..." has not been said."""
    return f"<the square in row {r}, column {c}|the square at row {r}, column {c}|the {ordinal(c)} square of row {r}>"


RC = "<Rows count from the top and columns from the left.|Rows are numbered from the top, columns from the left.|" \
     "Row 1 is the top row and column 1 the left column.|>"

FILES = "abcdefgh"


def _sq(c: int, r: int) -> str:
    return FILES[c - 1] + str(r)


def _bfs(start, succ, goal):
    """The states of the first path Veri's `search` finds: level by level, moves in the order given, every state
    compared whole and never visited twice, the goal tested when a state is taken. None when there is none."""
    parent = {start: None}
    q = deque([start])
    while q:
        s = q.popleft()
        if goal(s):
            path = []
            while s is not None:
                path.append(s)
                s = parent[s]
            return path[::-1]
        for t in succ(s):
            if t not in parent:
                parent[t] = s
                q.append(t)
    return None


def _shortest_count(start, succ, goal):
    """Fewest moves to a goal, and how many different shortest paths there are (states without labels)."""
    dist, cnt, layer, d = {start: 0}, {start: 1}, [start], 0
    while layer:
        hits = [x for x in layer if goal(x)]
        if hits:
            return d, sum(cnt[x] for x in hits)
        nxt = {}
        for x in layer:
            for y in succ(x):
                if y in dist:
                    continue
                nxt[y] = nxt.get(y, 0) + cnt[x]
        d += 1
        for y, k in nxt.items():
            dist[y], cnt[y] = d, k
        layer = list(nxt)
    return None, 0


def _usd(x) -> str:
    """An amount of dollars as a reply says it: "$2.50", or "about $2.17" for 13/6."""
    v = vnum(abs(x))
    return f"${v}" if "/" not in v else f"about ${float(dec(abs(x), 2)):.2f}"


def _times(n: int) -> str:
    return plural(n, "time")


# ------------------------------------------------------------------------------------------------- Latin squares, sudoku


def _groups(n: int, box: bool) -> list[list[int]]:
    rows = [[r * n + c for c in range(n)] for r in range(n)]
    cols = [[r * n + c for r in range(n)] for c in range(n)]
    gs = rows + cols
    if box:
        for br in (0, 2):
            for bc in (0, 2):
                gs.append([(br + i) * n + bc + j for i in range(2) for j in range(2)])
    return gs


def _count(cells: list[int], n: int, groups, limit: int) -> list[list[int]]:
    """Fillings of the blanks (0) with 1..n, distinct in every group; up to `limit` of them."""
    of = [[g for g in groups if i in g] for i in range(n * n)]
    out, cells = [], list(cells)

    def go():
        if len(out) >= limit:
            return
        best, opts = None, None
        for i, v in enumerate(cells):
            if v == 0:
                used = {cells[j] for g in of[i] for j in g}
                o = [x for x in range(1, n + 1) if x not in used]
                if best is None or len(o) < len(opts):
                    best, opts = i, o
                    if not o:
                        return
        if best is None:
            out.append(list(cells))
            return
        for x in opts:
            cells[best] = x
            go()
            cells[best] = 0
            if len(out) >= limit:
                return

    for g in groups:  # a clue twice in a group has no filling
        vals = [cells[i] for i in g if cells[i]]
        if len(vals) != len(set(vals)):
            return []
    go()
    return out


def _latin_full(rng, n: int, box: bool) -> list[int]:
    if box:
        base = [[1, 2, 3, 4], [3, 4, 1, 2], [2, 1, 4, 3], [4, 3, 2, 1]]
        bands = rng.sample([0, 1], 2)
        rows = [b * 2 + i for b in bands for i in rng.sample([0, 1], 2)]
        stacks = rng.sample([0, 1], 2)
        cols = [b * 2 + i for b in stacks for i in rng.sample([0, 1], 2)]
    else:
        base = [[(r + c) % n + 1 for c in range(n)] for r in range(n)]
        rows, cols = rng.sample(range(n), n), rng.sample(range(n), n)
    d = rng.sample(range(1, n + 1), n)
    g = [[d[base[r][c] - 1] for c in cols] for r in rows]
    if rng.random() < 0.5:
        g = [list(x) for x in zip(*g)]
    return [x for row in g for x in row]


def _puzzle(rng, full, n, groups, extra):
    """Clues taken away from a full grid while the filling stays unique; then a few put back."""
    puz = list(full)
    order = list(range(n * n))
    rng.shuffle(order)
    gone = []
    for i in order:
        v, puz[i] = puz[i], 0
        if len(_count(puz, n, groups, 2)) != 1:
            puz[i] = v
        else:
            gone.append(i)
    for i in rng.sample(gone, min(extra, len(gone) - 1)):
        puz[i] = full[i]
    return puz


def _rows(cells, n):
    return [cells[r * n:(r + 1) * n] for r in range(n)]


def _latin_prog(puz, n, box, tail="answer [reshape(a, {n}) for a in assignments(options, groups, 2)]"):
    groups = "cells + transpose(cells) + blocks(cells, 2, 2)" if box else "cells + transpose(cells)"
    return (f"let board = {_v(_rows(puz, n))}\n"
            f"let cells = reshape(1..{n * n}, {n})\n"
            f"let groups = {groups}\n"
            f"let options = [if x = 0 then 1..{n} else [x] for x in flatten(board)]\n" + tail.format(n=n))


_BLANKS = [("0", "<0 means|0 marks|A 0 is|Each 0 is> <an empty|a blank|an open> <cell|square>."),
           (".", "<A dot|Each dot|Every dot> <is|marks|stands for> <an empty|a blank|a missing> <cell|square|number>."),
           ("_", "<An underscore|Each _|A _> <is|marks> <an empty|a blank> <cell|square>.")]


def _show(puz, n, blank):
    return [" ".join(blank if x == 0 else str(x) for x in row) for row in _rows(puz, n)]


def _say_rows(rng, rows, unique: bool):
    rs = [" ".join(map(str, r)) for r in rows]
    tail = "<, and it is the only solution|, and no other filling works|; the solver found no second one|>" if unique else ""
    return [spin(rng, f"<The solved grid|The solution|The finished grid>, row by row: "
                      f"{' / '.join(rs)}{tail}."),
            spin(rng, f"<Here it is|Done|Solved|This is it>: {'; '.join(rs)}{tail}."),
            spin(rng, "<Row by row|From the top row down|Top to bottom>: " + ", then ".join(rs) + f"{tail}."),
            spin(rng, f"<It fills in as|It comes out as|The rows read> {' | '.join(rs)}<.|, top to bottom.>")]


def _count_say(rng, k, what="filling"):
    if k == 0:
        return [spin(rng, "<Then|In that case> there would be no <solution|way to fill it> at all<.|: the clues clash.>"),
                spin(rng, "<None|No filling works|Not a single one>: <the solver finds none|it can't be done|the clues contradict each other>.")]
    if k == 1:
        return [spin(rng, f"<Still|Then still|Just> 1 {what}<.|: it stays unique.>"),
                spin(rng, f"<It stays|It would still be> unique: <exactly|just> 1 {what}.")]
    return [spin(rng, f"<Then|In that case> there <would be|are> {k} <{what}s|ways to fill it|solutions>."),
            spin(rng, f"{k} <{what}s|solutions|different fillings>, <so it's no longer unique|so the answer stops being unique|not just one>."),
            spin(rng, f"<It opens up to|That allows|That gives> {k} <solutions|{what}s>.")]


def _latin_family(rng, n, box):
    groups = _groups(n, box)
    full = _latin_full(rng, n, box)
    puz = _puzzle(rng, full, n, groups, rng.choice([0, 0, 1, 2]))
    blank, legend = pick(rng, _BLANKS)
    rows = _show(puz, n, blank)
    sol = _rows(full, n)
    if box:
        intro = (f"<Here is|Here's|I have|This is> <a|a small|a mini|a little> {n}x{n} sudoku<.|:>",
                 f"<My <niece|son|daughter|nephew>|My little brother|A friend> <gave me|brought home|sent me> {an(n)} {n}x{n} sudoku<.|:>",
                 f"<A|One> {n}x{n} sudoku from <a puzzle book|the newspaper|a kids' magazine|an app><.|:>")
        rule = (f"<Every row, every column and each 2x2 box holds 1 to {n} exactly once.|"
                f"Each row, column and 2x2 box must contain 1, 2, 3 and 4 once.|"
                f"The usual rules: no digit twice in a row, a column or a 2x2 box.|>")
        q = ("<What is the solution?|What's the solved grid?|How does it fill in?|Can you solve it?|"
             "Please solve it.|What does the finished grid look like?|Fill it in for me, please.>")
    else:
        intro = (f"<Here is|Here's|I have|This is> <a|an unfinished|a partly filled> {n}x{n} Latin square<.|:>",
                 f"<A|One> {n}x{n} Latin square <to complete|with some numbers missing|still has gaps><.|:>",
                 f"<I'm stuck on|Help me with|I need to finish> {an(n)} {n}x{n} Latin square<.|:>")
        rule = (f"<Every row and every column holds 1 to {n} exactly once.|"
                f"Each number from 1 to {n} appears once in each row and once in each column.|"
                f"No number may repeat in a row or a column, and only 1 to {n} are used.>")
        q = ("<What is the completed square?|How does it fill in?|Can you complete it?|Please fill in the gaps.|"
             "What does the finished square look like?|What are the missing numbers, row by row?>")
    ask = _board(rng, rows, pick(rng, intro), legend + " " + rule, q)
    prog = _latin_prog(puz, n, box)
    blanks = [i for i in range(n * n) if puz[i] == 0]
    clues = [i for i in range(n * n) if puz[i] != 0]
    name = "sudoku" if box else "square"

    def unique(r2):
        return Problem(
            ask=[spin(r2, "<Is that the only solution?|Is the solution unique?|Could it be filled in any other way?|"
                          "Is there just one way to fill it?|Can there be a second solution?|Is it the only answer?>")],
            program=_latin_prog(puz, n, box, "answer length(assignments(options, groups, 10))"), expect="1",
            say=[spin(r2, "<Yes|Yes, it is>: <the solver finds|there is> <exactly|just> 1 <filling|solution>."),
                 spin(r2, "<It's unique|Only one|Just the one>: <asking for up to 10 solutions gives 1|the count is 1|1 solution and no other>.")])

    def one_cell(r2):
        i = pick(r2, blanks)
        r, c = i // n + 1, i % n + 1
        where = _cell(r, c)
        if (r, c) == (1, 1):
            where = "<the top left corner|the top left cell|the top left square>"
        elif (r, c) == (1, n):
            where = "<the top right corner|the top right cell>"
        elif (r, c) == (n, 1):
            where = "<the bottom left corner|the bottom left cell>"
        elif (r, c) == (n, n):
            where = "<the bottom right corner|the bottom right cell>"
        v = full[i]
        return Problem(
            ask=[spin(r2, f"<What goes in|Which number goes in|What number is in|And what's in> {where}?"),
                 spin(r2, f"<Just tell me|I only need> {where}<.|, please.>")],
            program=_latin_prog(puz, n, box, f"answer get(get(reshape(first(assignments(options, groups, 1)), {n}), {r}), {c})"),
            expect=str(v),
            say=[spin(r2, f"<A|It's a|That cell takes a|The answer there is> {v}."),
                 spin(r2, f"{v} goes <there|in that cell|in that square>.")])

    def drop(r2):
        opts = []
        for i in clues:
            p2 = list(puz)
            p2[i] = 0
            k = len(_count(p2, n, groups, 50))
            if k < 50:
                opts.append((i, p2, k))
        if not opts:
            return unique(r2)
        i, p2, k = pick(r2, opts)
        r, c = i // n + 1, i % n + 1
        f = Problem(
            ask=[spin(r2, f"<What if|Suppose> the {puz[i]} in {_cell(r, c)} <weren't there|were blank|were rubbed out>. "
                          f"How many <solutions|ways to fill the {name}|fillings> <would there be|are there then>?"),
                 spin(r2, f"<And without|And if we removed|Without> the {puz[i]} in {_cell(r, c)}, how many <solutions|ways to fill it> <are there|would there be>?")],
            program=_latin_prog(p2, n, box, "answer length(assignments(options, groups, 50))"), expect=str(k),
            say=_count_say(r2, k))
        return f

    def change(r2):
        i = pick(r2, clues)
        w = pick(r2, [x for x in range(1, n + 1) if x != puz[i]])
        p2 = list(puz)
        p2[i] = w
        k = len(_count(p2, n, groups, 50))
        r, c = i // n + 1, i % n + 1
        return Problem(
            ask=[spin(r2, f"<And if|What if|Suppose> the {puz[i]} in {_cell(r, c)} were {an(w)} {w} instead<.|?> "
                          f"<How many solutions then?|How many ways to fill it would there be?|How many fillings work then?>")],
            program=_latin_prog(p2, n, box, "answer length(assignments(options, groups, 50))"), expect=str(k),
            say=_count_say(r2, k))

    return Problem(ask=[ask], program=prog, expect=_v([sol]), say=_say_rows(rng, sol, True),
                   follow=[unique, one_cell, rng.choice([drop, change])])


@family("grids", 3)
def sudoku4(rng):
    return _latin_family(rng, 4, True)


@family("grids", 2)
def latin_square(rng):
    return _latin_family(rng, rng.choice([3, 4, 4, 5]), False)


@family("grids", 2)
def grid_valid(rng):
    box = rng.random() < 0.5
    n = 4 if box else rng.choice([3, 4, 5])
    groups = _groups(n, box)
    g = _latin_full(rng, n, box)
    how = rng.choice(["ok", "ok", "swap", "change"])
    if how == "swap":
        r = rng.randrange(n)
        a, b = rng.sample(range(n), 2)
        g[r * n + a], g[r * n + b] = g[r * n + b], g[r * n + a]
    elif how == "change":
        i = rng.randrange(n * n)
        g[i] = pick(rng, [x for x in range(1, n + 1) if x != g[i]])
    ok = all(len({g[i] for i in gr}) == n for gr in groups)
    rows = _rows(g, n)
    shown = [" ".join(map(str, r)) for r in rows]
    what = "sudoku" if box else "Latin square"
    if box:
        intro = (f"<Someone|My friend|My <son|daughter>|A student> filled in {an(n)} {n}x{n} sudoku<.|:>",
                 f"<Here is|Here's|This is> a <finished|completed|filled> {n}x{n} sudoku<.|:>",
                 f"<I finished|I filled in|I completed> {an(n)} {n}x{n} sudoku<.|:>")
        legend = (f"<Every row, column and 2x2 box should hold 1 to {n} once.|"
                  f"The rule is that each row, each column and each 2x2 box has 1, 2, 3 and 4 exactly once.|"
                  f"No digit may repeat in a row, a column or a 2x2 box.|>")
        q = (f"<Is it valid?|Is it correct?|Did they get it right?|Is it a valid sudoku?|Does it follow the rules?|"
             f"Check it for me, please: is it right?>")
    else:
        intro = (f"<Here is|Here's|This is> {an(n)} {n}x{n} grid<.|:>",
                 f"<Someone|A student|My friend> wrote out {an(n)} {n}x{n} grid<.|:>",
                 f"<I made|I wrote down|I filled in> {an(n)} {n}x{n} grid<.|:>")
        legend = (f"<In a Latin square every row and every column holds 1 to {n} exactly once.|"
                  f"A Latin square uses each of 1 to {n} once in every row and once in every column.|"
                  f"For a Latin square, no number may repeat in a row or a column.>")
        q = ("<Is it a Latin square?|Is it a valid Latin square?|Does it count as a Latin square?|"
             "Is it really a Latin square?|Does it pass as a Latin square?>")
    ask = _board(rng, shown, pick(rng, intro), legend, q)
    gs = "g + transpose(g) + blocks(g, 2, 2)" if box else "g + transpose(g)"
    prog = f"let g = {_v(rows)}\nanswer all group in {gs}: distinct(group)"
    if ok:
        say = [spin(rng, f"<Yes|Yes, it is|It is>: <every row and column|each row and each column{', and each box,' if box else ''}> "
                         f"<holds|has> <each number|every number|each digit> once."),
               spin(rng, f"<Valid|It's valid|It checks out|That's a correct {what}>: <no repeats anywhere|nothing repeats|no line has a repeat>."),
               spin(rng, f"<Yes, it's a valid {what}|Correct|Yes, all good>.")]
    else:
        say = [spin(rng, f"<No|No, it isn't|It isn't>: <some|at least one> <row|line> or column{' or box' if box else ''} <repeats a number|has a number twice>."),
               spin(rng, f"<Not valid|It's not valid|That's not a correct {what}>: <a number repeats|something repeats|there's a repeat> <somewhere|in one of the lines>."),
               spin(rng, "<No|Not quite|Nope>, <it breaks the rules|it fails the check>.")]

    def lines(kind):
        def f(r2):
            if kind == "row":
                bad = [r + 1 for r in range(n) if len(set(rows[r])) < n]
                expr = "get(g, i)"
            elif kind == "column":
                bad = [c + 1 for c in range(n) if len({rows[r][c] for r in range(n)}) < n]
                expr = "get(transpose(g), i)"
            else:
                bl = [[g[i] for i in gr] for gr in groups[2 * n:]]
                bad = [k + 1 for k in range(4) if len(set(bl[k])) < 4]
                expr = "get(blocks(g, 2, 2), i)"
            m = 4 if kind == "box" else n
            num = ("<numbered in reading order|numbered left to right, top to bottom|numbered 1 to 4 in reading order>" if kind == "box" else
                   "<counted from the top|numbered from the top>" if kind == "row" else "<counted from the left|numbered from the left>")
            s = "s" if len(bad) > 1 else ""
            if bad:
                said = and_list(bad)
                sy = [spin(r2, f"<Only|Just|> {kind}{s} {said}<.| <has|have> a repeat.>".replace("<has|have>", "have" if s else "has")),
                      spin(r2, f"<A repeat shows up in|The trouble is in|The repeats are in> {kind}{s} {said}.")]
            else:
                sy = [spin(r2, f"<None of them|No {kind} at all|Not one {kind}>: <every|each> {kind} <is fine|holds each number once>."),
                      spin(r2, f"<None|No {kind}s>; <they're all fine|the {kind}s are all correct>.")]
            return Problem(
                ask=[spin(r2, f"<Which|And which> {kind}s<, if any,| (if any)|> <have|contain> a repeated number? ({_cap(kind)}s {num}.)"),
                     spin(r2, f"<Which|In which> {kind}s<, if any,|> <does a number repeat|is there a repeat>? (<{_cap(kind)}s are {num}.|{_cap(kind)}s {num}.>)")],
                program=f"let g = {_v(rows)}\nanswer [i for i in 1..{m} where not distinct({expr})]",
                expect=_v(bad), say=sy)
        return f

    follows = [lines("row"), lines("column")] + ([lines("box")] if box else [])
    return Problem(ask=[ask], program=prog, expect=_v(ok), say=say, follow=rng.sample(follows, 2))


# ------------------------------------------------------------------------------------------------- queens


@lru_cache(maxsize=None)
def _queens(n: int) -> tuple:
    """Every placement of n queens, as the column of the queen in each row, in the order of permutations(1..n)."""
    return tuple(p for p in itertools.permutations(range(1, n + 1))
                 if all(abs(p[i] - p[j]) != i - j for i in range(n) for j in range(i)))


_SAFE = "all i in 2..{n}: all j in 1..(i - 1): abs(get(p, i) - get(p, j)) != i - j"


@family("grids", 2)
def queens_count(rng):
    n = rng.choice([4, 5, 6, 7])
    sols = _queens(n)
    cond = _SAFE.format(n=n)

    def prog(m, extra=""):
        return f"answer count p in permutations(1..{m}) where {_SAFE.format(n=m)}{extra}"

    ask = spin(rng, pick(rng, [
        f"<In how many ways|How many ways> can <you place|I put|one place> {n} queens on {an(n)} {n}x{n} <board|chessboard> so that no two <attack|threaten> each other?",
        f"<How many|Count the> <ways|placements|arrangements> of {n} <non-attacking|peaceful> queens on {an(n)} {n}x{n} board<.|?| are there?>",
        f"<The|A> {n}-queens <puzzle|problem>: {n} queens on {an(n)} {n}x{n} board, no two in the same row, column or diagonal. <How many solutions are there?|How many ways are there to do it?|In how many ways can it be done?>",
        f"<I want to|Suppose I|If I> place {n} queens on {an(n)} {n}x{n} <board|chessboard> with no two <attacking|in line>. <How many ways are there?|How many arrangements work?|In how many ways can I do it?>",
        f"<Chess puzzle|Board puzzle|Puzzle>: <put|place> {n} queens on {an(n)} {n}x{n} board <so|such> that none <can take|attacks> another. <How many ways|How many solutions> <are there|exist>?",
        f"<My teacher asked|We were asked|Our homework asks> how many ways there are to <place|put> {n} queens on {an(n)} {n}x{n} board <with no two attacking each other|so that they are all safe>. <What's the answer?|Can you work it out?|How many are there?>",
        f"<How many|Count how many> {n}x{n} boards with {n} queens <have no two queens on the same row, column or diagonal|are safe for every queen><?|.>"]))
    k = len(sols)
    say = [spin(rng, f"<There are|I count|That gives|It comes to> {k} <ways|placements|arrangements|solutions>."),
           spin(rng, f"{k} <ways|placements|solutions><.|, counting mirror images and rotations as different.| in all.>"),
           spin(rng, f"<Exactly|Just|In all,|Altogether,> {k}<.| ways.| placements work.>"),
           spin(rng, f"<The count is|The answer is> {k}<.| for {n} queens.>")]

    def other(r2):
        m = pick(r2, [x for x in (4, 5, 6, 7) if x != n])
        km = len(_queens(m))
        return Problem(
            ask=[spin(r2, f"<And|What about|And how many> on {an(m)} {m}x{m} board<?| with {m} queens?>"),
                 spin(r2, f"<And for|Now for|Same question for> {m} queens on {m}x{m}<?|.>")],
            program=prog(m), expect=str(km),
            say=[spin(r2, f"<On|For> {m}x{m} there are {km}<.| placements.| ways.>"),
                 spin(r2, f"{km} <then|for {m} queens>.")])

    def corner(r2):
        kc = sum(1 for p in sols if p[0] in (1, n) or p[-1] in (1, n))
        return Problem(
            ask=[spin(r2, "<How many of those|And how many of them|Of those, how many> <have|put> a queen in a corner<?| square?>")],
            program=prog(n, f" and ([1, {n}] contains get(p, 1) or [1, {n}] contains get(p, {n}))"), expect=str(kc),
            say=[spin(r2, f"{kc} of them<.| do.| have a corner queen.>") if kc else
                 spin(r2, "<None of them|Not one|Zero>: <no|none of the> placement<s|> <puts|use> a queen in a corner."),
                 spin(r2, f"<There are|I count> {kc}<.| with a corner queen.>")])

    def show(r2):
        lst = [list(p) for p in sols]
        return Problem(
            ask=[spin(r2, "<Show me|List|Can you list> them<.|, please.|?> <Give the column of the queen in each row.|"
                          "For each one, give the queen's column row by row.|Row by row, which column?>")],
            program=f"answer [p for p in permutations(1..{n}) where {cond}]", expect=_v(lst),
            say=[spin(r2, "<Row by row|From the top row down>, the queens' columns are " + " and ".join(" ".join(map(str, p)) for p in lst) + "."),
                 spin(r2, "<Here they are|They are>: " + "; ".join(", ".join(map(str, p)) for p in lst) + "<.| (the column in each row).>")])

    fol = [other, corner] + ([show] if n in (4, 6) else [])
    return Problem(ask=[ask], program=prog(n), expect=str(k), say=say, follow=fol)


@family("grids", 2)
def queens_complete(rng):
    n = rng.choice([5, 6, 6, 7, 7])
    sols = _queens(n)
    while True:
        p = pick(rng, sols)
        order = rng.sample(range(n), n)
        fixed = [0] * n
        for i in order:
            fixed[i] = p[i]
            fits = [q for q in sols if all(f == 0 or f == x for f, x in zip(fixed, q))]
            if len(fits) == 1:
                break
        if sum(1 for f in fixed if f) <= n - 2:
            break
    rows = ["".join("Q" if fixed[r] == c else "." for c in range(1, n + 1)) for r in range(n)]
    sol = ["".join("Q" if p[r] == c else "." for c in range(1, n + 1)) for r in range(n)]
    k = sum(1 for f in fixed if f)
    ask = _board(rng, rows,
                 pick(rng, [f"<I've|I have> put {plural(k, 'queen')} on {an(n)} {n}x{n} board<.|:>",
                            f"<Here is|Here's> {an(n)} {n}x{n} board with {plural(k, 'queen')} already on it<.|:>",
                            f"<A|My> {n}-queens puzzle has {plural(k, 'queen')} <placed|fixed> <already|from the start><.|:>"]),
                 "<Q is a queen and a dot an empty square.|A Q marks a queen, a dot an empty square.|Q means a queen; dots are empty.>",
                 pick(rng, [f"<Where do the other queens go|How do I place the rest> so that <no two queens attack each other|all {n} queens are safe>?",
                            f"<Complete|Finish> the board with {n} queens in all, no two <attacking|in the same row, column or diagonal>.",
                            f"<Add|Place> the remaining queens so that every row holds one and no two <attack|threaten> each other. <What does the board look like?|Show the board.|What is the full board?>"]))
    fx = _v(fixed)
    body = (f"[q for q in permutations(1..{n}) where all i in 1..{n}: (get(fixed, i) = 0 or get(q, i) = get(fixed, i)) "
            f"and (all j in 1..(i - 1): abs(get(q, i) - get(q, j)) != i - j)]")
    prog = (f"let fixed = {fx}\nlet p = first({body})\n"
            f'answer [join([if c = get(p, r) then "Q" else "." for c in 1..{n}], "") for r in 1..{n}]')
    say = [spin(rng, "<The full board|The finished board>, <top to bottom|row by row>, is " + " / ".join(sol) + "<, one queen per row.|, with a queen in every row.>"),
           spin(rng, "<From the top row down|Row by row>, the rows read " + ", ".join(sol) + " <in that order.|and no two queens attack.>"),
           spin(rng, "<Here it is|Solved>, top row first: " + "; ".join(sol) + "; <that's the only way.|nothing else fits.>")]

    def where(r2):
        rr = pick(r2, [i + 1 for i in range(n) if not fixed[i]])
        return Problem(
            ask=[spin(r2, f"<Which column|In which column|What column> is the queen in row {rr}<?|, counting from the left?>"),
                 spin(r2, f"<And the queen in row {rr}: which column?|Row {rr}: which column is its queen in?>")],
            program=f"let fixed = {fx}\nlet p = first({body})\nanswer get(p, {rr})", expect=str(p[rr - 1]),
            say=[spin(r2, f"<Column|In column> {p[rr - 1]}<.|, from the left.>"),
                 spin(r2, f"<It's in|The queen in row {rr} sits in> column {p[rr - 1]}.")])

    def without(r2):
        i = pick(r2, [i for i in range(n) if fixed[i]])
        f2 = list(fixed)
        f2[i] = 0
        kk = sum(1 for q in sols if all(f == 0 or f == x for f, x in zip(f2, q)))
        return Problem(
            ask=[spin(r2, f"<And if|What if|Suppose> the queen in row {i + 1} <weren't there|were taken off|were removed>: how many <ways|solutions|boards> <would work|are there|would there be>?"),
                 spin(r2, f"<Without|And without> the queen in row {i + 1}, how many <solutions are there|ways to finish the board are there>?")],
            program=f"let fixed = {_v(f2)}\nanswer count q in permutations(1..{n}) where all i in 1..{n}: (get(fixed, i) = 0 or get(q, i) = get(fixed, i)) "
                    f"and (all j in 1..(i - 1): abs(get(q, i) - get(q, j)) != i - j)",
            expect=str(kk), say=_count_say(r2, kk, "way"))

    return Problem(ask=[ask], program=prog, expect=_v(sol), say=say, follow=[where, without])


# ------------------------------------------------------------------------------------------------- knights and pieces


def _knight_path(n, a, b):
    def succ(s):
        return [(x, y) for x in range(1, n + 1) for y in range(1, n + 1) if (x - s[0]) ** 2 + (y - s[1]) ** 2 == 5]
    return _bfs(a, succ, lambda s: s == b)


def _knight_prog(n, a, b, tail):
    return (f"let path = search s from (c: {a[0]}, r: {a[1]}) until s = (c: {b[0]}, r: {b[1]}): "
            f"[(c: x, r: y) for x in 1..{n}, y in 1..{n} where (x - s.c)^2 + (y - s.r)^2 = 5]\n" + tail)


def _board_words(n):
    return (f"<columns|files> a to {FILES[n - 1]}< from left to right| left to right|>, <rows|ranks> 1 to {n}< from the bottom| bottom to top|>")


@family("grids", 2)
def knight_moves(rng):
    n = rng.choice([5, 6, 7, 8])
    while True:
        a = (rng.randint(1, n), rng.randint(1, n))
        b = (rng.randint(1, n), rng.randint(1, n))
        if a != b and abs(a[0] - b[0]) + abs(a[1] - b[1]) >= 2:
            break
    path = _knight_path(n, a, b)
    d = len(path) - 1
    A, B = _sq(*a), _sq(*b)
    ask = spin(rng, pick(rng, [
        f"<On|Take> {an(n)} {n}x{n} board <with|that has> {_board_words(n)}. <What is the fewest number of moves|How many moves at least does it take|What's the smallest number of moves> for a knight <to get|to go> from {A} to {B}?",
        f"A knight stands on {A} of {an(n)} {n}x{n} board ({_board_words(n)}). <How many moves does it need to reach|In how few moves can it reach|How quickly can it get to> {B}?",
        f"<I have|There's> a knight on {A} and <want|need> it on {B}. The board is {n}x{n}, {_board_words(n)}. <What's the minimum number of moves?|How many moves at least?|What's the fewest moves it can do it in?>",
        f"<Fewest|Minimum> knight moves from {A} to {B} on {an(n)} {n}x{n} board? <Columns are a to {FILES[n - 1]} and rows 1 to {n}.|The files are a to {FILES[n - 1]}, the ranks 1 to {n}.>"]))
    say = [spin(rng, f"<It takes|The knight needs|That's> {plural(d, 'move')}<.| at least.| and no fewer.>"),
           spin(rng, f"<At least|A minimum of|No fewer than> {plural(d, 'move')}<.| from {A} to {B}.>"),
           spin(rng, f"{_cap(plural(d, 'move'))}: <nothing shorter works|there's no quicker way|that's the minimum>.")]

    def route(r2):
        names = [_sq(*s) for s in path]
        return Problem(
            ask=[spin(r2, "<Which squares does it pass through?|What's the route?|Which way should it go?|Show me the moves.|"
                          "Which squares does it land on?>")],
            program=_knight_prog(n, a, b, f'answer [join([get("{FILES[:n]}", s.c), text(s.r)], "") for s in path]'),
            expect=_v(names),
            say=[spin(r2, "<One shortest route|A shortest way|One way>: " + " to ".join(names) + "."),
                 spin(r2, "<It can go|Go|The knight goes> " + ", ".join(names) + "<.|, in that order.>")])

    def other(r2):
        while True:
            c = (r2.randint(1, n), r2.randint(1, n))
            if c not in (a, b):
                break
        d2 = len(_knight_path(n, a, c)) - 1
        return Problem(
            ask=[spin(r2, f"<And|What about> from {A} to {_sq(*c)}?"),
                 spin(r2, f"<And if the target were|Same knight, but going to> {_sq(*c)}<?|: how many moves?>")],
            program=_knight_prog(n, a, c, "answer length(path) - 1"), expect=str(d2),
            say=[spin(r2, f"<That one takes|Then it's> {plural(d2, 'move')}."),
                 spin(r2, f"{_cap(plural(d2, 'move'))} <to {_sq(*c)}|for that one>.")])

    return Problem(ask=[ask], program=_knight_prog(n, a, b, "answer length(path) - 1"), expect=str(d),
                   say=say, follow=[route, other])


_PIECES = {
    "knight": ("(x - f)^2 + (y - r)^2 = 5", lambda x, y, f, r: (x - f) ** 2 + (y - r) ** 2 == 5),
    "king": ("max(abs(x - f), abs(y - r)) = 1", lambda x, y, f, r: max(abs(x - f), abs(y - r)) == 1),
    "rook": ("(x = f or y = r) and not (x = f and y = r)", lambda x, y, f, r: (x == f) != (y == r)),
    "bishop": ("abs(x - f) = abs(y - r) and x != f", lambda x, y, f, r: abs(x - f) == abs(y - r) and x != f),
    "queen": ("(x = f or y = r or abs(x - f) = abs(y - r)) and not (x = f and y = r)",
              lambda x, y, f, r: (x == f or y == r or abs(x - f) == abs(y - r)) and not (x == f and y == r)),
}


def _reach(piece, n, f, r):
    t = _PIECES[piece][1]
    return [_sq(x, y) for x in range(1, n + 1) for y in range(1, n + 1) if t(x, y, f, r)]


def _reach_prog(piece, n, f, r, listing):
    head = f"let f = {f}  -- {FILES[f - 1]}\nlet r = {r}\n"
    cond = _PIECES[piece][0]
    if listing:
        return head + f'answer [join([get("{FILES[:n]}", x), text(y)], "") for x in 1..{n}, y in 1..{n} where {cond}]'
    return head + f"answer count x in 1..{n}, y in 1..{n} where {cond}"


@family("grids", 2)
def piece_reach(rng):
    n = rng.choice([5, 6, 8, 8])
    piece = pick(rng, list(_PIECES))
    f, r = rng.randint(1, n), rng.randint(1, n)
    sqs = _reach(piece, n, f, r)
    listing = len(sqs) <= 9 and rng.random() < 0.7
    S = _sq(f, r)
    board = "<chessboard|board>" if n == 8 else f"{n}x{n} board"
    note = "" if n == 8 else f" (<columns|files> a to {FILES[n - 1]}, <rows|ranks> 1 to {n})"
    q = (f"<Which squares|What squares> can <it|the {piece}> <reach|move to|get to> in one move?" if listing else
         f"<How many squares|How many different squares> can <it|the {piece}> <reach|move to|get to> in one move?")
    q1 = q.replace("<it|the {piece}>".format(piece=piece), f"{an(piece)} {piece} on {S}")
    ask = spin(rng, pick(rng, [
        f"<A|There's a|I have a> {piece} <on|standing on> {S} of an empty {board}{note}. {q}",
        f"<On an empty|Take an empty> {board}{note}<,|:> <a|one> {piece} <sits|stands> on {S}. {q}",
        f"{q1} <The board is|It's> an <otherwise |>empty {board}{note}.",
        f"<Quick chess question|Chess question|Board question>: <a lone|one> {piece} on {S}, empty {board}{note}. {q}"]))
    if listing:
        say = [spin(rng, f"<From {S} it can reach|It can go to|The {piece} reaches> {and_list(sqs)}."),
               spin(rng, f"<The squares are|These|Its moves go to> {', '.join(sqs)}<.| in one move.>"),
               spin(rng, f"<One move takes it to|In one move it reaches> {and_list(sqs)}.")]
        expect = _v(sqs)
    else:
        k = len(sqs)
        say = [spin(rng, f"<It can reach|The {piece} reaches|That's> {plural(k, 'square')}<.| in one move.>"),
               spin(rng, f"{_cap(plural(k, 'square'))} <from {S}|in one move|are in reach>."),
               spin(rng, f"<In one move, {plural(k, 'square')}.|{k} of them.>")]
        expect = str(k)

    def other_piece(r2):
        p2 = pick(r2, [p for p in _PIECES if p != piece])
        s2 = _reach(p2, n, f, r)
        lst = len(s2) <= 9 and listing
        sy = ([spin(r2, f"<{an(p2).capitalize()} {p2} on {S} reaches|Then|For the {p2}:> {and_list(s2)}.")] if lst else
              [spin(r2, f"<{an(p2).capitalize()} {p2} on {S} reaches|Then it's|For the {p2},> {plural(len(s2), 'square')}.")])
        return Problem(
            ask=[spin(r2, f"<And|What about|And if it were> {an(p2)} {p2} <on the same square|on {S}|instead>?"),
                 spin(r2, f"<Same square|Same spot>, but {an(p2)} {p2}<?|: {'which squares' if lst else 'how many squares'}?>")],
            program=_reach_prog(p2, n, f, r, lst), expect=_v(s2) if lst else str(len(s2)),
            say=sy + [spin(r2, f"<For|With> {an(p2)} {p2}: " + (", ".join(s2) if lst else plural(len(s2), "square")) + ".")])

    def how_many(r2):
        k = len(sqs)
        return Problem(
            ask=[spin(r2, "<How many squares is that?|So how many is that?|How many squares in all?|Count them for me.>")],
            program=_reach_prog(piece, n, f, r, False), expect=str(k),
            say=[spin(r2, f"<That's|In all,> {plural(k, 'square')}."), spin(r2, f"{_cap(plural(k, 'square'))}<.| in total.>")])

    def moved(r2):
        while True:
            f2, rr2 = r2.randint(1, n), r2.randint(1, n)
            if (f2, rr2) != (f, r):
                break
        s2 = _reach(piece, n, f2, rr2)
        lst = len(s2) <= 9 and listing
        return Problem(
            ask=[spin(r2, f"<And from|What about from|And if it stood on> {_sq(f2, rr2)}?")],
            program=_reach_prog(piece, n, f2, rr2, lst), expect=_v(s2) if lst else str(len(s2)),
            say=[spin(r2, f"<From {_sq(f2, rr2)}|Then> it <reaches|can reach> " + (and_list(s2) if lst else plural(len(s2), "square")) + "."),
                 spin(r2, f"{_sq(f2, rr2)}: " + (", ".join(s2) if lst else plural(len(s2), "square")) + ".")])

    return Problem(ask=[ask], program=_reach_prog(piece, n, f, r, listing), expect=expect, say=say,
                   follow=[other_piece, how_many if listing else moved, moved] if listing else [other_piece, moved])


@family("grids", 1)
def square_colour(rng):
    f, r = rng.randint(1, 8), rng.randint(1, 8)
    S = _sq(f, r)
    col = "dark" if (f + r) % 2 == 0 else "light"
    two = rng.random() < 0.35
    a1 = "<a1 is a dark square|a1, the bottom left corner, is dark|the corner square a1 is dark>"
    if two:
        while True:
            f2, r2_ = rng.randint(1, 8), rng.randint(1, 8)
            if (f2, r2_) != (f, r):
                break
        T = _sq(f2, r2_)
        same = (f + r) % 2 == (f2 + r2_) % 2
        ask = spin(rng, pick(rng, [
            f"<Are {S} and {T}|Is it true that {S} and {T} are> the same colour on a chessboard<?|, given that {a1}?>",
            f"On a chessboard ({a1}), <do {S} and {T} have the same colour|are {S} and {T} the same colour>?",
            f"<Chess question|Quick one>: {a1}. <Are {S} and {T} the same colour?|Do {S} and {T} share a colour?>"]))
        prog = (f"let f1 = {f}  -- {FILES[f - 1]}\nlet r1 = {r}\nlet f2 = {f2}  -- {FILES[f2 - 1]}\nlet r2 = {r2_}\n"
                f"answer (f1 + r1) mod 2 = (f2 + r2) mod 2")
        expect = _v(same)
        say = [spin(rng, f"<Yes|Yes, they are>: <both are|they're both> {col}.") if same else
               spin(rng, f"<No|No, they aren't>: {S} is {col} and {T} is {'light' if col == 'dark' else 'dark'}."),
               spin(rng, "<Same colour.|They match.|Yes, the same.>" if same else "<Different colours.|They differ.|No, different colours.>")]
    else:
        ask = spin(rng, pick(rng, [
            f"<What colour is {S} on a chessboard?|Which colour is {S} on a chessboard?|Is {S} on a chessboard light or dark?> <Remember that|Note that|Keep in mind that> {a1}.",
            f"On a chessboard, {a1}. <What colour is {S}?|Is {S} light or dark?|Which colour is the square {S}?>",
            f"<Chess question|Quick one|Help me out>: <is {S} light or dark|what colour is {S}>? <I know|We know> {a1}.",
            f"<If|Given that> {a1}, <what colour is {S}?|is {S} light or dark?>"]))
        prog = f"let file = {f}  -- {FILES[f - 1]}\nlet rank = {r}\nanswer if (file + rank) mod 2 = 0 then \"dark\" else \"light\""
        expect = _v(col)
        say = [spin(rng, f"{S} is <a |>{col}<| square>."), spin(rng, f"<It's|That one's> {col}."),
               spin(rng, f"<{_cap(col)}.|{_cap(col)}: {S} is {col}.>")]

    def another(r2):
        g, h = r2.randint(1, 8), r2.randint(1, 8)
        c2 = "dark" if (g + h) % 2 == 0 else "light"
        return Problem(
            ask=[spin(r2, f"<And|What about|And what colour is> {_sq(g, h)}?")],
            program=f"let file = {g}  -- {FILES[g - 1]}\nlet rank = {h}\nanswer if (file + rank) mod 2 = 0 then \"dark\" else \"light\"",
            expect=_v(c2), say=[spin(r2, f"{_sq(g, h)} is {c2}."), spin(r2, f"<{_cap(c2)}.|That one's {c2}.>")])

    def on_line(r2):
        if r2.random() < 0.5:
            k = r2.randint(1, 8)
            return Problem(
                ask=[spin(r2, f"<How many|And how many> dark squares <are on rank {k}|does rank {k} have|are there on rank {k}>?")],
                program=f"answer count file in 1..8 where (file + {k}) mod 2 = 0", expect="4",
                say=[spin(r2, "<There are|Exactly|It has> 4<.| dark squares.>"), spin(r2, "4, <half of the 8|half the rank>.")])
        return Problem(
            ask=[spin(r2, "<How many dark squares does the whole board have?|And how many dark squares are there on the whole board?|How many dark squares in total?>")],
            program="answer count file in 1..8, rank in 1..8 where (file + rank) mod 2 = 0", expect="32",
            say=[spin(r2, "<There are|The board has> 32<.| dark squares.>"), spin(r2, "32, <half the board|half of the squares>.")])

    return Problem(ask=[ask], program=prog, expect=expect, say=say, follow=[another, on_line])


# ------------------------------------------------------------------------------------------------- mazes and routes

_DIRS = [("up", "down", "left", "right"), ("north", "south", "west", "east")]


def _maze_draw(rng):
    while True:
        H, W = rng.randint(3, 5), rng.randint(4, 7)
        wall = [[rng.random() < 0.3 for _ in range(W)] for _ in range(H)]
        open_ = [(r, c) for r in range(H) for c in range(W) if not wall[r][c]]
        if len(open_) < 6:
            continue
        s, g = rng.sample(open_, 2)
        if abs(s[0] - g[0]) + abs(s[1] - g[1]) < 3:
            continue
        grid = [["#"] * (W + 2)] + [["#"] + ["#" if wall[r][c] else "." for c in range(W)] + ["#"] for r in range(H)] + [["#"] * (W + 2)]
        S, G = (s[0] + 2, s[1] + 2), (g[0] + 2, g[1] + 2)
        grid[S[0] - 1][S[1] - 1] = "S"
        grid[G[0] - 1][G[1] - 1] = "G"
        rows = ["".join(r) for r in grid]
        d, k = _maze_len(rows, S, G)
        if d is not None and d >= 3:
            return rows, S, G, d, k


def _maze_succ(rows):
    def succ(p):
        r, c = p
        return [q for q in ((r - 1, c), (r + 1, c), (r, c - 1), (r, c + 1)) if rows[q[0] - 1][q[1] - 1] != "#"]
    return succ


def _maze_len(rows, S, G):
    return _shortest_count(S, _maze_succ(rows), lambda p: p == G)


_DELTA = {0: (-1, 0), 1: (1, 0), 2: (0, -1), 3: (0, 1)}


def _maze_moves(rows, S, G, names, order):
    def succ(s):
        out = []
        for i in order:
            dr, dc = _DELTA[i]
            t = (names[i], s[1] + dr, s[2] + dc)
            if rows[t[1] - 1][t[2] - 1] != "#":
                out.append(t)
        return out
    path = _bfs(("", S[0], S[1]), succ, lambda s: (s[1], s[2]) == G)
    return [s[0] for s in path[1:]]


def _maze_prog(rows, S, G, names, order, moves: bool):
    rec = {0: "r: s.r - 1, c: s.c", 1: "r: s.r + 1, c: s.c", 2: "r: s.r, c: s.c - 1", 3: "r: s.r, c: s.c + 1"}
    if moves:
        opts = ", ".join(f'(did: "{names[i]}", {rec[i]})' for i in order)
        start, tail = f'(did: "", r: {S[0]}, c: {S[1]})', 'answer [s.did for s in path where s.did != ""]'
    else:
        opts = ", ".join(f"({rec[i]})" for i in order)
        start, tail = f"(r: {S[0]}, c: {S[1]})", "answer length(path) - 1"
    return (f"let maze = {_v(rows)}\n"
            f"let path = search s from {start} until s.r = {G[0]} and s.c = {G[1]}: "
            f"[t for t in [{opts}] where get(get(maze, t.r), t.c) != \"#\"]\n" + tail)


@family("grids", 3)
def maze(rng):
    while True:
        rows, S, G, d, k = _maze_draw(rng)
        moves = rng.random() < 0.6
        if not moves or k == 1:
            break
    names = pick(rng, _DIRS)
    order = list(range(4))
    rng.shuffle(order)
    ws = and_list(names, "or")
    intro = pick(rng, ["<Here is|Here's|This is> a <small |little |>maze<.|:>",
                       "<I drew|I made|My kid drew> a maze<.|:>",
                       "<A|One> maze, <row by row|as rows of text|drawn in text><.|:>",
                       "<Look at|Take|Consider> this maze<.|:>"])
    legend = (f"<# is a wall, a dot is open floor, S is the start and G the goal.|"
              f"Walls are #, open squares are dots, S marks the start and G the goal.|"
              f"S is where I start, G is where I need to get, # are walls and dots are free squares.> "
              f"<You can step {ws}, one square at a time.|Each step goes {ws} by one square.|Moves are one square {ws}.>")
    if moves:
        q = (f"<What is the shortest way from S to G?|How do I get from S to G in the fewest steps?|"
             f"Which moves take me from S to G fastest?|Give me the shortest list of moves from S to G.|"
             f"What's the quickest route from S to G, step by step?>")
    else:
        q = ("<How many steps is the shortest way from S to G?|What's the fewest number of steps from S to G?|"
             "How short can the walk from S to G be?|How many steps does it take at least to get from S to G?>")
    ask = _board(rng, rows, intro, legend, q)
    mv = _maze_moves(rows, S, G, names, order)
    if moves:
        expect = _v(mv)
        say = [spin(rng, f"<Go|Walk|Take these steps:|The way is> {', '.join(mv)}<.| and you're at G.>"),
               spin(rng, f"<The shortest way|The quickest route|Fastest> is {', '.join(mv)}<.|, the only shortest one.>"),
               spin(rng, f"<From S|Starting at S>: {', '.join(mv)}<.|, which ends on G.>")]
    else:
        expect = str(d)
        say = [spin(rng, f"<It takes|The shortest way takes|That's> {plural(d, 'step')}<.| at least.>"),
               spin(rng, f"{_cap(plural(d, 'step'))}<.|; nothing shorter gets there.|, and no shorter walk exists.>"),
               spin(rng, f"<At least|A minimum of> {plural(d, 'step')}.")]

    def length(r2):
        return Problem(
            ask=[spin(r2, "<How many steps is that?|So how many steps?|How long is that walk?|How many moves is that?>")],
            program=_maze_prog(rows, S, G, names, order, False), expect=str(d),
            say=[spin(r2, f"<That's|It's> {plural(d, 'step')}."), spin(r2, f"{_cap(plural(d, 'step'))}<.| in all.>")])

    def the_moves(r2):
        if k != 1:
            return length(r2)
        return Problem(
            ask=[spin(r2, "<Which way do I go?|What are the moves?|And the actual route?|Which moves, in order?>")],
            program=_maze_prog(rows, S, G, names, order, True), expect=_v(mv),
            say=[spin(r2, f"<Go|Walk> {', '.join(mv)}."), spin(r2, f"<The route|The moves>: {', '.join(mv)}.")])

    def knock(r2):
        inner = [(r, c) for r in range(2, len(rows)) for c in range(2, len(rows[0])) if rows[r - 1][c - 1] == "#"]
        if not inner:
            return length(r2)
        best = []
        for (r, c) in inner:
            rr = [list(x) for x in rows]
            rr[r - 1][c - 1] = "."
            rr = ["".join(x) for x in rr]
            best.append(((r, c), _maze_len(rr, S, G)[0], rr))
        shorter = [b for b in best if b[1] < d]
        (r, c), d2, rr = pick(r2, shorter if shorter and r2.random() < 0.7 else best)
        return Problem(
            ask=[spin(r2, f"<What if|And if|Suppose> the wall at row {r}, column {c} <were knocked down|weren't there|were opened up>? "
                          f"<How many steps then?|How short is the way then?|What's the fewest steps then?> "
                          f"<(Count rows and columns as drawn, walls included.)|(Rows and columns counted as drawn, from the top left.)>")],
            program=_maze_prog(rr, S, G, names, order, False), expect=str(d2),
            say=[spin(r2, f"<Then it takes|Then it's|That makes it> {plural(d2, 'step')}<.| at least.>"),
                 spin(r2, f"{_cap(plural(d2, 'step'))}" + ("<, shorter than before.|; it helps.>" if d2 < d else "<; it doesn't help.|, no shorter than before.>"))])

    return Problem(ask=[ask], program=_maze_prog(rows, S, G, names, order, moves), expect=expect, say=say,
                   follow=[length if moves else the_moves, knock])


def _routes(R, C, blocked):
    w = [[0] * (C + 1) for _ in range(R + 1)]
    for r in range(1, R + 1):
        for c in range(1, C + 1):
            if (r, c) in blocked:
                w[r][c] = 0
            elif (r, c) == (1, 1):
                w[r][c] = 1
            else:
                w[r][c] = w[r - 1][c] + w[r][c - 1]
    return w[R][C]


def _routes_prog(R, C, blocked):
    bl = _v([list(b) for b in sorted(blocked)])
    return (f"define ways(r: Int, c: Int) gives Int =\n"
            f"  if r < 1 or c < 1 or {bl} contains [r, c] then 0\n"
            f"  else if r = 1 and c = 1 then 1\n"
            f"  else ways(r - 1, c) + ways(r, c - 1)\n"
            f"answer ways({R}, {C})")


@family("grids", 2)
def grid_routes(rng):
    while True:
        R, C = rng.randint(3, 5), rng.randint(3, 6)
        cells = [(r, c) for r in range(1, R + 1) for c in range(1, C + 1) if (r, c) not in ((1, 1), (R, C))]
        blocked = set(rng.sample(cells, rng.randint(1, min(4, len(cells) // 3))))
        k = _routes(R, C, blocked)
        if k >= 2:
            break
    rows = ["".join("#" if (r, c) in blocked else "." for c in range(1, C + 1)) for r in range(1, R + 1)]
    who = pick(rng, ["a robot", "an ant", "a little car", "a mouse", "a token"])
    intro = pick(rng, [f"<Here is|Here's> a grid of {R} rows and {C} columns<.|:>",
                       f"{_cap(who)} <walks|moves|crawls> on <this|a> {R}x{C} grid<.|:>",
                       f"<A|One> {R} by {C} grid<.|, row by row:>"])
    legend = (f"<# is a blocked square and a dot an open one.|Squares marked # are blocked; dots are open.|A # can't be entered; a dot can.> "
              f"{_cap(who)} starts in the top left square and <must reach|has to get to> the bottom right one. "
              f"<Each step goes one square right or one square down.|It only ever moves right or down, one square at a time.|Its moves go right or down only.>")
    q = ("<How many different routes are there from the top left to the bottom right?|How many routes lead from the top left corner to the bottom right one?|"
         f"In how many ways can {who} get from start to goal?|Count the possible routes from corner to corner.|How many paths lead from start to goal?>")
    ask = _board(rng, rows, intro, legend, q)
    say = [spin(rng, f"<There are|I count|That gives> {plural(k, 'route')}<.| from corner to corner.>"),
           spin(rng, f"<It can get there in|It has> {k} <different ways|ways>."),
           spin(rng, f"{_cap(plural(k, 'route'))}<.| avoid the blocked squares.| in all.>"),
           spin(rng, f"<In all,|Altogether,> {k} <routes|ways|paths>.")]

    def open_grid(r2):
        k2 = comb(R + C - 2, R - 1)
        return Problem(
            ask=[spin(r2, "<And with no blocked squares?|What if nothing were blocked?|And on an empty grid?|How many if all squares were open?>")],
            program=f"let down = {R} - 1\nlet right = {C} - 1\nanswer binomial(down + right, down)", expect=str(k2),
            say=[spin(r2, f"<Then|With nothing blocked> there would be {plural(k2, 'route')}."),
                 spin(r2, f"{_cap(plural(k2, 'route'))}: <one for each way to choose which steps go down|every route is a choice of which steps go down>.")])

    def block_more(r2):
        free = [x for x in cells if x not in blocked]
        r, c = pick(r2, free)
        b2 = blocked | {(r, c)}
        k2 = _routes(R, C, b2)
        return Problem(
            ask=[spin(r2, f"<And if|What if|Suppose> {_at(r, c)} were blocked too<?|. How many routes then?> {RC}")],
            program=_routes_prog(R, C, b2), expect=str(k2),
            say=[spin(r2, f"<Then|That leaves> {plural(k2, 'route')}<.| in all.>") if k2 else
                 spin(r2, "<Then there's no route at all.|Then it can't get through: 0 routes.|None: that cuts every route.>"),
                 spin(r2, f"{_cap(plural(k2, 'route'))}<.| then.>")])

    return Problem(ask=[ask], program=_routes_prog(R, C, blocked), expect=str(k), say=say,
                   follow=[open_grid, block_more])


# ------------------------------------------------------------------------------------------------- regions, mines, life

_LANDS = [("#", ".", "land", "water", "island", "<an island map|a map of islands|a sea chart>"),
          ("X", ".", "forest", "field", "forest", "<a map of woods|a forest map|a map of a park>"),
          ("#", ".", "ink", "blank paper", "blot", "<a sheet with ink blots|a page with ink blots>"),
          ("+", ".", "weeds", "lawn", "patch", "<a lawn with weeds|a garden map>")]


def _regions(rows, mark):
    R, C = len(rows), len(rows[0])
    seen, out = {}, []
    for r in range(R):
        for c in range(C):
            if rows[r][c] == mark and (r, c) not in seen:
                comp, st = [], [(r, c)]
                seen[(r, c)] = len(out)
                while st:
                    a, b = st.pop()
                    comp.append((a, b))
                    for x, y in ((a - 1, b), (a + 1, b), (a, b - 1), (a, b + 1)):
                        if 0 <= x < R and 0 <= y < C and rows[x][y] == mark and (x, y) not in seen:
                            seen[(x, y)] = len(out)
                            st.append((x, y))
                out.append(comp)
    return seen, out


def _region_head(rows, mark):
    R, C = len(rows), len(rows[0])
    return (f"let g = {_v(rows)}\n"
            f"let cells = [10 * r + c for r in 1..{R}, c in 1..{C} where get(get(g, r), c) = \"{mark}\"]\n"
            f"let edges = [[a, b] for a in cells, b in cells where abs(a - b) = 1 or abs(a - b) = 10]\n")


@family("grids", 2)
def region_size(rng):
    mark, emp, what, other, piece, setting = pick(rng, _LANDS)
    while True:
        R, C = rng.randint(4, 5), rng.randint(5, 6)
        rows = ["".join(mark if rng.random() < 0.45 else emp for _ in range(C)) for _ in range(R)]
        seen, comps = _regions(rows, mark)
        if 2 <= len(comps) and sum(len(x) for x in comps) <= 16:
            break
    cell = pick(rng, list(seen))
    size = len(comps[seen[cell]])
    r, c = cell[0] + 1, cell[1] + 1
    intro = pick(rng, [f"<Here is|Here's|This is> {setting}<.|:>", f"<I drew|I sketched|I have> {setting}<.|:>"])
    legend = (f"<{mark} is {what} and a dot is {other}.|Each {mark} is {what}, each dot is {other}.|{mark} means {what}; dots mean {other}.> "
              f"<Squares belong together when they share a side, not just a corner.|Two squares touch only if they share an edge; corners don't count.|"
              f"Only side neighbours connect, not diagonal ones.> {RC}")
    q = (f"<How many squares are in|How big is|What's the size of> the {piece} that <includes|contains|covers> {_at(r, c)}<?|, in squares?>")
    ask = _board(rng, rows, intro, legend, q)
    prog = _region_head(rows, mark) + f"answer count q in cells where q = {10 * r + c} or reachable(edges, {10 * r + c}, q)"
    say = [spin(rng, f"<That {piece} has|It's|It covers> {plural(size, 'square')}<.| in all.>"),
           spin(rng, f"{_cap(plural(size, 'square'))}<.| make up that {piece}.| are joined to it.>"),
           spin(rng, f"<That {piece}|It> <is {size} squares big|has {size} squares>.")]

    def how_many(r2):
        return Problem(
            ask=[spin(r2, f"<How many|And how many> separate {piece}s are there<?| on the map?| in all?>"),
                 spin(r2, f"<Count the|Can you count the> {piece}s<.|?| for me.>")],
            program=_region_head(rows, mark) + "answer count q in cells where all p in cells: p >= q or not reachable(edges, p, q)",
            expect=str(len(comps)),
            say=[spin(r2, f"<There are|I count> {len(comps)}<.| of them.| separate {piece}s.>"),
                 spin(r2, f"{len(comps)} <in all|altogether|separate ones>.")])

    def biggest(r2):
        b = max(len(x) for x in comps)
        return Problem(
            ask=[spin(r2, f"<How big is the biggest {piece}?|And the largest {piece}: how many squares?|What's the size of the largest {piece}?>")],
            program=_region_head(rows, mark) + "answer max([(count q in cells where q = p or reachable(edges, p, q)) for p in cells])",
            expect=str(b),
            say=[spin(r2, f"<The biggest|The largest> has {plural(b, 'square')}."), spin(r2, f"{_cap(plural(b, 'square'))}<.| for the largest.>")])

    return Problem(ask=[ask], program=prog, expect=str(size), say=say, follow=[how_many, biggest])


def _mines_prog(rows, r, c):
    R, C = len(rows), len(rows[0])
    return (f"let g = {_v(rows)}\n"
            f"answer count i in 1..{R}, j in 1..{C} where abs(i - {r}) <= 1 and abs(j - {c}) <= 1 and get(get(g, i), j) = \"*\"")


def _mines_at(rows, r, c):
    return sum(1 for i in range(len(rows)) for j in range(len(rows[0]))
               if abs(i + 1 - r) <= 1 and abs(j + 1 - c) <= 1 and rows[i][j] == "*")


@family("grids", 2)
def minesweeper(rng):
    while True:
        R, C = rng.randint(4, 5), rng.randint(4, 6)
        rows = ["".join("*" if rng.random() < 0.22 else "." for _ in range(C)) for _ in range(R)]
        free = [(i + 1, j + 1) for i in range(R) for j in range(C) if rows[i][j] == "."]
        if sum(x.count("*") for x in rows) >= 3 and len(free) >= 4:
            break
    r, c = pick(rng, free)
    k = _mines_at(rows, r, c)
    intro = pick(rng, ["<Here is|Here's> a <small |>minesweeper <board|field|grid><.|:>",
                       "<I'm playing|We're playing> minesweeper<.|, and here are the mines:>",
                       "<A|One> minesweeper field with the mines shown<.|:>"])
    legend = f"<* is a mine and a dot is a safe square.|A * marks a mine; dots are safe.|Mines are *, everything else is safe.> {RC}"
    q = (f"<How many mines touch|How many mines are next to|What number would show on|How many mines surround> {_at(r, c)}<?|, counting diagonal neighbours?>")
    ask = _board(rng, rows, intro, legend, q)
    say = [spin(rng, f"<It touches|That square has|It would show> {plural(k, 'mine')}<.| around it.>") if k else
           spin(rng, "<No mines at all|None|Zero mines> <touch it|around it>; it would show 0<.| (a blank).>"),
           spin(rng, f"<The number there is|It shows|That square gets> {k}."),
           spin(rng, f"{_cap(plural(k, 'mine'))}<.| next to it.| in the eight squares around it.>")]

    def other(r2):
        r3, c3 = pick(r2, [x for x in free if x != (r, c)])
        k3 = _mines_at(rows, r3, c3)
        return Problem(
            ask=[spin(r2, f"<And|What about> {_at(r3, c3)}?")],
            program=_mines_prog(rows, r3, c3), expect=str(k3),
            say=[spin(r2, f"<That one has|It touches|There,> {plural(k3, 'mine')}."), spin(r2, f"<It shows|Number> {k3}<.| there.>")])

    def zeros(r2):
        z = sum(1 for (i, j) in free if _mines_at(rows, i, j) == 0)
        return Problem(
            ask=[spin(r2, "<How many safe squares touch no mine at all?|And how many safe squares would show 0?|How many safe squares have no mine next to them?>")],
            program=(f"let g = {_v(rows)}\nanswer count r in 1..{R}, c in 1..{C} where get(get(g, r), c) != \"*\" and "
                     f"(count i in 1..{R}, j in 1..{C} where abs(i - r) <= 1 and abs(j - c) <= 1 and get(get(g, i), j) = \"*\") = 0"),
            expect=str(z),
            say=[spin(r2, f"{_cap(plural(z, 'square'))}<.| touch no mine.>") if z else spin(r2, "<None|Not one|0>: every safe square touches a mine."),
                 spin(r2, f"<There are|I count> {z}<.| such squares.>")])

    def total(r2):
        t = sum(x.count("*") for x in rows)
        return Problem(
            ask=[spin(r2, "<How many mines are there in all?|And how many mines in total?|How many mines does the board hold?>")],
            program=f"let g = {_v(rows)}\nanswer occurrences(join(g, \"\"), \"*\")", expect=str(t),
            say=[spin(r2, f"<There are|The board has> {plural(t, 'mine')}."), spin(r2, f"{t} <mines|in all>.")])

    return Problem(ask=[ask], program=_mines_prog(rows, r, c), expect=str(k), say=say,
                   follow=rng.sample([other, zeros, total], 2))


_LINES3 = [[1, 2, 3], [4, 5, 6], [7, 8, 9], [1, 4, 7], [2, 5, 8], [3, 6, 9], [1, 5, 9], [3, 5, 7]]


def _ttt_winners(b):
    return [p for p in "XO" if any(all(b[i - 1] == p for i in l) for l in _LINES3)]


@family("grids", 2)
def tictactoe(rng):
    b = ["."] * 9
    p = "X"
    while True:
        i = pick(rng, [k for k in range(9) if b[k] == "."])
        b[i] = p
        if _ttt_winners(b) or "." not in b:
            break
        p = "O" if p == "X" else "X"
    w = _ttt_winners(b)
    rows = ["".join(b[0:3]), "".join(b[3:6]), "".join(b[6:9])]
    intro = pick(rng, ["<Here is|Here's> how a game of tic-tac-toe ended<.|:>",
                       "<My <son|daughter|friend> and I|We> played tic-tac-toe<.|, and this is the final board:>",
                       "<A|The> finished tic-tac-toe board<.|:>",
                       "<This is|Here's> the last position of a noughts and crosses game<.|:>"])
    legend = "<A dot is an empty square.|Dots are empty squares.|A dot means nobody played there.|>" if "." in b else ""
    q = "<Who won?|Who won, if anyone?|Did anyone get three in a row?|Who got three in a row, if anyone?|Is there a winner?>"
    ask = _board(rng, rows, intro, legend, q)
    prog = (f"let board = {_v(rows)}\nlet cells = join(board, \"\")\n"
            f"let lines = {_v(_LINES3)}\n"
            f"answer [p for p in [\"X\", \"O\"] where some l in lines: all i in l: get(cells, i) = p]")
    if w:
        say = [spin(rng, f"{w[0]} <won|wins>: <it has|it got> three in a row."),
               spin(rng, f"<The winner is|It's> {w[0]}<.|, with three in a line.>"),
               spin(rng, f"{w[0]}<.| took it.| has a full line.>")]
    else:
        say = [spin(rng, "<Nobody won|No one won|Neither player won>: <it's a draw|no line is complete>."),
               spin(rng, "<A draw|It's a tie>: <nobody|neither X nor O> has three in a row."),
               spin(rng, "<No winner|Nobody>; <the board is full with no line|it ended in a draw>.")]

    def count(r2):
        who = pick(r2, "XO")
        k = b.count(who)
        return Problem(
            ask=[spin(r2, f"<How many|And how many> {who}s are on the board<?| in all?>"),
                 spin(r2, f"<How many moves did {who} make?|How many times did {who} play?|So how often did {who} move?>"),
                 spin(r2, f"<Count the {who}s for me.|Can you count the {who}s?|What's the number of {who}s on it?>")],
            program=f"let board = {_v(rows)}\nanswer occurrences(join(board, \"\"), \"{who}\")", expect=str(k),
            say=[spin(r2, f"{_cap(plural(k, 'mark'))} for {who}<.| on the board.>"),
                 spin(r2, f"{who} <played|made> {plural(k, 'move')}."), spin(r2, f"<There are|I count> {k}.")])

    def corner(r2):
        k = sum(1 for i in (0, 2, 6, 8) if b[i] != ".")
        return Problem(
            ask=[spin(r2, "<How many of the four corners|How many corner squares> <are taken|are filled|have a mark in them>?"),
                 spin(r2, "<And the corners: how many are used?|Of the four corners, how many hold an X or an O?|Are the corners full? How many are taken?>")],
            program=f"let board = {_v(rows)}\nlet cells = join(board, \"\")\nanswer count i in [1, 3, 7, 9] where get(cells, i) != \".\"",
            expect=str(k),
            say=[spin(r2, f"{k} of <them|the four corners>."), spin(r2, f"<There are|I count> {k} taken<.| corners.>")])

    return Problem(ask=[ask], program=prog, expect=_v(w), say=say, follow=[count, corner])


def _life_step(rows):
    R, C = len(rows), len(rows[0])
    live = {(r, c) for r in range(R) for c in range(C) if rows[r][c] == "#"}
    out = []
    for r in range(R):
        line = ""
        for c in range(C):
            n = sum(1 for (a, b) in live if (a, b) != (r, c) and abs(a - r) <= 1 and abs(b - c) <= 1)
            line += "#" if n == 3 or (n == 2 and (r, c) in live) else "."
        out.append(line)
    return out


def _life_head(rows):
    R, C = len(rows), len(rows[0])
    return (f"let g = {_v(rows)}\n"
            f"let live = [[r, c] for r in 1..{R}, c in 1..{C} where get(get(g, r), c) = \"#\"]\n")


@family("grids", 2)
def life_step(rng):
    while True:
        R = rng.randint(4, 6)
        C = rng.randint(4, 6)
        rows = ["".join("#" if rng.random() < 0.35 else "." for _ in range(C)) for _ in range(R)]
        nxt = _life_step(rows)
        if 3 <= sum(x.count("#") for x in rows) and sum(x.count("#") for x in nxt) >= 1 and nxt != rows:
            break
    R, C = len(rows), len(rows[0])
    k = sum(x.count("#") for x in nxt)
    show = rng.random() < 0.45
    intro = pick(rng, ["<Here is|Here's> a <small |>Game of Life grid<.|:>",
                       "<In|Take> Conway's Game of Life<,|:> <this is the start|here is a start position><.|:>",
                       "<A|One> Game of Life board<.|, row by row:>"])
    legend = ("<# is a live cell and a dot a dead one.|Live cells are #, dead ones are dots.|A # is alive, a dot is dead.> "
              "<Usual rules|The rules>: <a live cell with 2 or 3 live neighbours stays alive, a dead cell with exactly 3 comes alive, and every other cell is dead next step.|"
              "a cell is alive next step if it has 3 live neighbours, or 2 and is alive now; otherwise it's dead.> "
              "<Neighbours include diagonals, and everything beyond the edge is dead.|The 8 surrounding cells count, and outside the grid all cells are dead.>")
    if show:
        q = "<What does the grid look like after one step?|Show me the next generation.|What's the grid one step later?|Draw the grid after one step.>"
        expect = _v(nxt)
        prog = (_life_head(rows) + f"define n(p: List of Int, live: List of List of Int) gives Int =\n"
                f"  count q in live where q != p and abs(get(q, 1) - get(p, 1)) <= 1 and abs(get(q, 2) - get(p, 2)) <= 1\n"
                f"answer [join([if n([r, c], live) = 3 or (n([r, c], live) = 2 and live contains [r, c]) then \"#\" else \".\" for c in 1..{C}], \"\") for r in 1..{R}]")
        say = [spin(rng, "<After one step|One step later|In the next generation> the rows are " + " / ".join(nxt) + "<, top to bottom.|, from the top down.>"),
               spin(rng, "<It becomes|The new grid is|You get> " + ", ".join(nxt) + " <from the top row down.|in that order.>"),
               spin(rng, "<Here it is|Next step>, top row first: " + "; ".join(nxt) + "; <# is alive.|dots are dead.>")]
    else:
        q = "<How many cells are alive after one step?|How many live cells are there one step later?|After one generation, how many cells are alive?|How many cells live in the next generation?>"
        expect = str(k)
        prog = (_life_head(rows) + f"let k = [(p: [r, c], n: count q in live where q != [r, c] and abs(get(q, 1) - r) <= 1 and abs(get(q, 2) - c) <= 1) for r in 1..{R}, c in 1..{C}]\n"
                "answer count x in k where x.n = 3 or (x.n = 2 and live contains x.p)")
        say = [spin(rng, f"<After one step|Next generation|One step later>, {plural(k, 'cell')} <is|are> alive.".replace("1 cell are", "1 cell is").replace("cells is", "cells are")),
               spin(rng, f"{_cap(plural(k, 'live cell'))}<.| after one step.>"),
               spin(rng, f"<There will be|You'll have> {plural(k, 'live cell')}.")]
    ask = _board(rng, rows, intro, legend, q)

    def other(r2):
        if show:
            return Problem(
                ask=[spin(r2, "<How many cells are alive then?|So how many live cells is that?|How many are alive now?>"),
                     spin(r2, "<Count the live cells in it.|And the number of live cells?|What's the count of live cells after that step?>")],
                program=_life_head(rows) + f"let k = [(p: [r, c], n: count q in live where q != [r, c] and abs(get(q, 1) - r) <= 1 and abs(get(q, 2) - c) <= 1) for r in 1..{R}, c in 1..{C}]\n"
                        "answer count x in k where x.n = 3 or (x.n = 2 and live contains x.p)",
                expect=str(k), say=[spin(r2, f"<That's|It's> {plural(k, 'live cell')}."), spin(r2, f"{k} <are alive|alive>.")])
        return Problem(
            ask=[spin(r2, "<What does the grid look like then?|Show me that grid.|Can you draw the new grid?>"),
                 spin(r2, "<And which cells are they? Show the grid.|Draw it for me, row by row.|What are the rows after the step?>")],
            program=(_life_head(rows) + f"define n(p: List of Int, live: List of List of Int) gives Int =\n"
                     f"  count q in live where q != p and abs(get(q, 1) - get(p, 1)) <= 1 and abs(get(q, 2) - get(p, 2)) <= 1\n"
                     f"answer [join([if n([r, c], live) = 3 or (n([r, c], live) = 2 and live contains [r, c]) then \"#\" else \".\" for c in 1..{C}], \"\") for r in 1..{R}]"),
            expect=_v(nxt), say=[spin(r2, "<Row by row|Top to bottom> it reads " + " / ".join(nxt) + " <after the step.|one step on.>"),
                                 spin(r2, "<The rows are|It's> " + ", ".join(nxt) + " <from the top.|in order.>")])

    def now(r2):
        k0 = sum(x.count("#") for x in rows)
        return Problem(
            ask=[spin(r2, "<And how many are alive now, before the step?|How many live cells does it start with?|How many were alive at the start?>"),
                 spin(r2, "<Compare that with the start: how many live cells were there?|And at the beginning, how many cells live?>")],
            program=f"let g = {_v(rows)}\nanswer occurrences(join(g, \"\"), \"#\")", expect=str(k0),
            say=[spin(r2, f"<It starts with|At the start there are> {plural(k0, 'live cell')}."), spin(r2, f"{k0}<.| at the start.>")])

    return Problem(ask=[ask], program=prog, expect=expect, say=say, follow=[other, now])


# ------------------------------------------------------------------------------------------------- numbers in grids


@family("grids", 2)
def missing_numbers(rng):
    n = rng.choice([3, 3, 4])
    g = [[rng.randint(1, 9) for _ in range(n)] for _ in range(n)]
    (r1, r2_), (c1, c2) = rng.sample(range(n), 2), rng.sample(range(n), 2)
    u, w = pick(rng, [("x", "y"), ("a", "b"), ("p", "q")])
    rows_t = [sum(r) for r in g]
    cols_t = [sum(g[r][c] for r in range(n)) for c in range(n)]
    shown = []
    for r in range(n):
        cells = [u if (r, c) == (r1, c1) else w if (r, c) == (r2_, c2) else str(g[r][c]) for c in range(n)]
        shown.append(" ".join(cells) + f" | {rows_t[r]}")
    shown.append(" ".join(str(x) for x in cols_t))
    intro = pick(rng, [f"<Here is|Here's> {an(n)} {n}x{n} grid with two numbers hidden<.|:>",
                       f"In this {n}x{n} number grid, two numbers are missing<.|:>",
                       f"<A|One> {n}x{n} grid<,| of numbers,> with {u} and {w} unknown<.|:>"])
    legend = ("<The number after the bar is the total of that row, and the last line gives the total of each column.|"
              "Each row ends with its total after the bar, and the bottom line holds the column totals.|"
              "Row totals follow the bar; the last line lists the column totals.>")
    q = f"<What are {u} and {w}?|Find {u} and {w}.|Which numbers are {u} and {w}?|What numbers do {u} and {w} stand for?>"
    ask = _board(rng, shown, intro, legend, q)

    def term(r, c):
        return u if (r, c) == (r1, c1) else w if (r, c) == (r2_, c2) else str(g[r][c])
    eqs = [" + ".join(term(r1, c) for c in range(n)) + f" = {rows_t[r1]}",
           " + ".join(term(r, c2) for r in range(n)) + f" = {cols_t[c2]}"]
    if rng.random() < 0.5:
        eqs = [" + ".join(term(r2_, c) for c in range(n)) + f" = {rows_t[r2_]}",
               " + ".join(term(r, c1) for r in range(n)) + f" = {cols_t[c1]}"]
    top = max(rows_t + cols_t)
    prog = f"answer find {u}, {w} in 0..{top} where {eqs[0]} and {eqs[1]}"
    # the two equations hold for exactly one pair: each names one unknown, or both with the other already fixed
    sols = [(a, b) for a in range(top + 1) for b in range(top + 1)
            if all(eval(e.replace("=", "==").replace(u, str(a)).replace(w, str(b))) for e in eqs)]
    if len(sols) != 1:
        return missing_numbers(rng)
    a, b = g[r1][c1], g[r2_][c2]
    say = [spin(rng, f"{u} = {a} and {w} = {b}."), spin(rng, f"<{u} is {a} and {w} is {b}.|So {u} = {a}, {w} = {b}.>"),
           spin(rng, f"<The hidden numbers are|They are> {a} <for {u}|({u})> and {b} <for {w}|({w})>.")]
    full = [[g[r][c] for c in range(n)] for r in range(n)]
    allv = ", ".join(str(full[r][c]) for r in range(n) for c in range(n))

    def total(r3):
        t = sum(rows_t)
        return Problem(
            ask=[spin(r3, "<What do all the numbers in the grid add up to?|And the total of the whole grid?|What's the sum of every number in the grid?>"),
                 spin(r3, "<If I add up the whole grid, what do I get?|Add every number in the grid together for me.|How much is the grid worth in total?>")],
            program=f"answer {' + '.join(map(str, rows_t))}", expect=str(t),
            say=[spin(r3, f"<They add up to|The grid totals|All together:> {t}."), spin(r3, f"{t}, <the sum of the row totals|adding the row totals>.")])

    def largest(r3):
        m = max(max(r) for r in full)
        return Problem(
            ask=[spin(r3, "<Which is the largest number in the grid now?|What's the biggest number in the filled grid?|And the largest number in the grid?>"),
                 spin(r3, "<Now that it's filled in, which number is the biggest?|With {u} and {w} filled in, what's the largest number?>".format(u=u, w=w))],
            program=f"answer max([{allv}])", expect=str(m),
            say=[spin(r3, f"<The largest is|It's> {m}."), spin(r3, f"{m}<.| is the biggest.>")])

    return Problem(ask=[ask], program=prog, expect=f"{u} = {a}, {w} = {b}", say=say, follow=[total, largest])


def _spiral(g):
    g = [list(r) for r in g]
    out = []
    while g:
        out += g[0]
        g = [list(x) for x in zip(*g[1:])][::-1]
    return out


_SPIRAL = ("let s = repeat s from (g: g, out: []) until length(s.g) = 0: "
           "(g: reverse(transpose([get(s.g, i) for i in 2..length(s.g)])), out: s.out + first(s.g))\n")


@family("grids", 2)
def grid_reading(rng):
    R, C = rng.randint(3, 4), rng.randint(3, 5)
    mode = pick(rng, ["spiral", "spiral", "anti", "diag", "adiag", "columns"])
    if mode in ("diag", "adiag"):
        C = R
    g = [[rng.randint(1, 30) for _ in range(C)] for _ in range(R)]
    shown = [" ".join(map(str, r)) for r in g]
    intro = pick(rng, [f"<Here is|Here's> a grid of numbers, {R} rows by {C} columns<.|:>",
                       f"<Take|Look at> this {R}x{C} grid<.|:>", f"<I have|I wrote> {an(R)} {R}x{C} grid of numbers<.|:>"])
    gl = f"let g = {_v(g)}\n"
    if mode == "spiral":
        val = _spiral(g)
        q = ("<Read it in a clockwise spiral|Read the numbers in a spiral, clockwise,> <from the top left corner|starting at the top left>, "
             "<going right first|along the top row first>. <What order do the numbers come in?|What's the list?|Which numbers, in order?>")
        prog, expect = gl + _SPIRAL + "answer s.out", _v(val)
    elif mode == "anti":
        val = _spiral([list(x) for x in zip(*g)])
        q = ("<Read it in an anticlockwise spiral|Read the numbers in a spiral, counter-clockwise,> <from the top left corner|starting at the top left>, "
             "<going down first|down the left column first>. <What order do the numbers come in?|What's the list?|Which numbers, in order?>")
        prog, expect = f"let g = transpose({_v(g)})\n" + _SPIRAL + "answer s.out", _v(val)
    elif mode == "columns":
        val = [g[r][c] for c in range(C) for r in range(R)]
        q = ("<Read it column by column|Read the columns one after another>, <each from top to bottom|top to bottom>, "
             "<starting with the left column|left column first>. <What's the list?|What order do the numbers come in?>")
        prog, expect = gl + "answer flatten(transpose(g))", _v(val)
    elif mode == "diag":
        val = sum(g[i][i] for i in range(R))
        q = "<What do the numbers on the diagonal from the top left to the bottom right add up to?|What's the sum of the main diagonal, top left to bottom right?|Add up the diagonal from top left to bottom right.>"
        prog, expect = gl + f"answer sum([get(get(g, i), i) for i in 1..{R}])", str(val)
    else:
        val = sum(g[i][R - 1 - i] for i in range(R))
        q = "<What do the numbers on the diagonal from the top right to the bottom left add up to?|What's the sum of the other diagonal, top right to bottom left?|Add up the diagonal from top right to bottom left.>"
        prog, expect = gl + f"answer sum([get(get(g, i), {R} + 1 - i) for i in 1..{R}])", str(val)
    ask = _board(rng, shown, intro, "", q)
    if isinstance(val, list):
        say = [spin(rng, f"<In that order|The order is|They come out as>: {', '.join(map(str, val))}."),
               spin(rng, f"<Reading that way|That way round> you get {', '.join(map(str, val))}."),
               spin(rng, f"{', '.join(map(str, val))}<.| in that order.>")]
    else:
        say = [spin(rng, f"<They add up to|The diagonal sums to|The total is> {val}."), spin(rng, f"{val}<.| for that diagonal.>"),
               spin(rng, f"<That diagonal adds up to|Its sum is> {val}.")]

    def kth(r3):
        k = r3.randint(2, len(val) - 1)
        return Problem(
            ask=[spin(r3, f"<What is|Which number is> the {ordinal(k)} <number|one> in that order?"),
                 spin(r3, f"<And the|What's the> {ordinal(k)} number <read that way|in that list>?")],
            program=prog.replace("answer s.out", f"answer get(s.out, {k})").replace("answer flatten(transpose(g))", f"answer get(flatten(transpose(g)), {k})"),
            expect=str(val[k - 1]),
            say=[spin(r3, f"<It's|That's> {val[k - 1]}."), spin(r3, f"<The {ordinal(k)} is|Number {k} is> {val[k - 1]}.")])

    def total(r3):
        t = sum(sum(r) for r in g)
        return Problem(
            ask=[spin(r3, "<And what do all the numbers add up to?|What's the sum of the whole grid?|What is the total of every number in it?>")],
            program=gl + "answer sum(flatten(g))", expect=str(t),
            say=[spin(r3, f"<They add up to|The total is|All together:> {t}."), spin(r3, f"{t}<.| in all.>")])

    def other_diag(r3):
        if mode == "diag":
            v2 = sum(g[i][R - 1 - i] for i in range(R))
            p2 = gl + f"answer sum([get(get(g, i), {R} + 1 - i) for i in 1..{R}])"
        else:
            v2 = sum(g[i][i] for i in range(R))
            p2 = gl + f"answer sum([get(get(g, i), i) for i in 1..{R}])"
        return Problem(
            ask=[spin(r3, "<And the other diagonal?|What about the other diagonal?|And the sum of the other diagonal?>")],
            program=p2, expect=str(v2),
            say=[spin(r3, f"<The other one adds up to|That one sums to|It comes to> {v2}."), spin(r3, f"{v2}<.| for the other diagonal.>")])

    fol = [kth, total] if isinstance(val, list) else [other_diag, total]
    return Problem(ask=[ask], program=prog, expect=expect, say=say, follow=fol)


# ------------------------------------------------------------------------------------------------- games: take-away


def _wins(n, moves, misere=False):
    """Whether the player to move wins with m left, for every m up to n; moves are the amounts one may take."""
    w = [False] * (n + 1)
    for m in range(n + 1):
        if m == 0:
            w[m] = misere
        else:
            w[m] = any(t <= m and not w[m - t] for t in moves)
    return w


def _nim_prog(k, misere, tail):
    if misere:
        return f"define wins(n: Int) gives Bool = n = 0 or (some t in 1..min({k}, n): not wins(n - t))\n" + tail
    return f"define wins(n: Int) gives Bool = some t in 1..min({k}, n): not wins(n - t)\n" + tail


@family("games", 3)
def nim_pile(rng):
    k = rng.randint(2, 5)
    n = rng.randint(8, 35)
    misere = rng.random() < 0.3
    moves = list(range(1, k + 1))
    w = _wins(n, moves, misere)
    good = [t for t in moves if t <= n and not w[n - t]]
    mode = "move" if good and rng.random() < 0.6 else "can"
    a, b = people(rng, 2)
    rule = ("<the one who takes the last one loses|whoever takes the last one loses|taking the last one loses>" if misere else
            "<the one who takes the last one wins|whoever takes the last one wins|taking the last one wins>")
    things, heap, one = pick(rng, [("stones", "pile", "stone"), ("matches", "heap", "match"), ("coins", "stack", "coin"),
                                   ("counters", "pile", "counter")])
    setup = pick(rng, [
        f"<There are|We start with> {n} {things} in {an(heap)} {heap}. {a} and {b} take turns removing 1 to {k} {things}, and {rule}.",
        f"{a} and {b} play a game with {an(heap)} {heap} of {n} {things}: on each turn a player takes <between 1 and {k}|at least 1 and at most {k}>, and {rule}.",
        f"<Game|Take-away game>: {n} {things}, two players, and each turn you take from 1 up to {k} {things}; {rule}."])
    if mode == "move":
        q = (f"<{a} goes first. How many should {a} take to be sure of winning?|{a} moves first: how many {things} should {a} take first to win?|"
             f"What first move wins for {a}, who starts?>")
        expect = _v(good)
        say = [spin(rng, f"{a} should take {plural(good[0], one, things)}<.| and can then always win.>"),
               spin(rng, f"<Take|Start by taking> {good[0]}<.|: that leaves {b} in a losing position.>"),
               spin(rng, f"<The winning first move is|The only winning start is> to take {good[0]}."),
               spin(rng, f"<{good[0]}|Exactly {good[0]}>, <and then keep the remainder right|then answer every move well>.")]
        if rng.random() < 0.35:
            prog = f"answer [{n} mod ({k} + 1)]" if not misere else f"answer [({n} - 1) mod ({k} + 1)]"
        else:
            prog = _nim_prog(k, misere, f"answer [t for t in 1..{k} where t <= {n} and not wins({n} - t)]")
    else:
        q = (f"<{a} goes first. Can {a} force a win?|If {a} starts, can {a} always win?|Does the first player, {a}, have a winning strategy?|"
             f"{a} starts: is it a win for {a} with perfect play?>")
        expect = _v(w[n])
        prog = _nim_prog(k, misere, f"answer wins({n})")
        say = ([spin(rng, f"<Yes|Yes, {a} can>: <with the right moves|playing well> {a} always wins."),
                spin(rng, f"<Yes|It's a win for {a}>: {a} can leave {b} a losing {heap} every turn.")] if w[n] else
               [spin(rng, f"<No|No, {a} can't>: <if {b} plays well|with perfect play from {b}>, {b} wins."),
                spin(rng, f"<No|It's a loss for {a}>: {n} is a losing start for the player to move.")])
        say.append(spin(rng, "<Yes.|Yes, the first player wins.|It's a first-player win.>" if w[n] else
                        "<No.|No, the second player wins.|It's a second-player win.>"))
    ask = spin(rng, f"{setup} {q}")

    def other_n(r2):
        m = pick(r2, [x for x in range(8, 36) if x != n])
        wm = _wins(m, moves, misere)
        return Problem(
            ask=[spin(r2, f"<And with|What about|And if there were> {m} {things}<?| instead?| at the start?>"),
                 spin(r2, f"<Same game, but|Same rules, but> starting from {m}<: can {a} win?|. Does the first player win?>")],
            program=_nim_prog(k, misere, f"answer wins({m})"), expect=_v(wm[m]),
            say=[spin(r2, f"<Then|With {m}> the first player <wins|can force a win>." if wm[m] else
                          f"<Then|With {m}> the first player <loses|can't force a win>."),
                 spin(r2, "<Yes, a first-player win.|Yes, whoever starts wins.>" if wm[m] else "<No, a second-player win.|No, whoever starts loses.>")])

    def losing(r2):
        top = r2.choice([12, 15, 20])
        ww = _wins(top, moves, misere)
        ls = [m for m in range(1, top + 1) if not ww[m]]
        return Problem(
            ask=[spin(r2, f"<Which {heap} sizes from 1 to {top} are losing for the player to move?|For which numbers from 1 to {top} does the player to move lose?|"
                          f"List the losing starts up to {top}.|Up to {top}, which starting sizes lose for whoever moves first?>")],
            program=_nim_prog(k, misere, f"answer [n for n in 1..{top} where not wins(n)]"), expect=_v(ls),
            say=[spin(r2, f"<The losing ones are|Losing:|You lose with> {', '.join(map(str, ls))}<.| to move.>"),
                 spin(r2, f"{and_list(ls)}<.| are the losing sizes.>")])

    return Problem(ask=[ask], program=prog, expect=expect, say=say, follow=[other_n, losing])


def _sub_prog(ml, tail):
    return f"define wins(n: Int) gives Bool = some t in {ml}: t <= n and not wins(n - t)\n" + tail


@family("games", 2)
def subtraction_game(rng):
    sets = [[1, 3, 4], [2, 3], [1, 4], [1, 2, 5], [2, 5], [1, 3], [3, 4], [1, 4, 6], [2, 3, 7]]
    while True:
        moves = pick(rng, sets)
        n = rng.randint(7, 30)
        w = _wins(n, moves)
        good = [t for t in moves if t <= n and not w[n - t]]
        if w[n] or rng.random() < 0.4:
            break
    a, b = people(rng, 2)
    ml = _v(moves)
    allowed = and_list(moves, "or")
    tok = pick(rng, ["tokens", "chips", "stones", "beads"])
    setup = pick(rng, [
        f"<A pile has|There are> {n} {tok}. {a} and {b} take turns, and a turn removes exactly {allowed} of them. "
        f"<Whoever cannot move loses.|A player who can't make a move loses.|If you can't move, you lose.>",
        f"{a} and {b} play a take-away game starting with {n} {tok}: each turn you remove {allowed}, never more than are left, "
        f"and <the player who can't move loses|you lose when you can't move>.",
        f"<Subtraction game|A game>: start at {n}, players take turns subtracting {allowed} (without going below 0), and "
        f"<the player who can't move loses|whoever is stuck loses>."])
    if rng.random() < 0.6:
        q = (f"<{a} goes first. Which first moves win for {a}?|{a} starts: which amounts can {a} take first and still be sure to win?|"
             f"What are {a}'s winning first moves, if {a} starts?>")
        prog = _sub_prog(ml, f"answer [t for t in {ml} where t <= {n} and not wins({n} - t)]")
        expect = _v(good)
        if good:
            say = [spin(rng, f"<{a} should take|Winning first moves: take|{a} wins by taking> {and_list(good, 'or')}<.| and then playing well.>"),
                   spin(rng, f"<Taking|Removing> {and_list(good, 'or')} <wins|leaves {b} in a losing spot>."),
                   spin(rng, f"{_cap(and_list(good, 'or'))}<.| wins for {a}.>")]
        else:
            say = [spin(rng, f"<None|No first move wins>: <whatever {a} does|any move {a} makes>, {b} can win."),
                   spin(rng, f"<None of them|Nothing>; {n} is a losing start for {a}."),
                   spin(rng, "<There isn't one.|No winning move exists.>")]
    else:
        q = f"<{a} goes first. Can {a} force a win?|Is the first player, {a}, sure to win with best play?|If {a} starts, can {a} always win?>"
        prog = _sub_prog(ml, f"answer wins({n})")
        expect = _v(w[n])
        say = ([spin(rng, f"<Yes|{a} can>: {a} can always win with best play."), spin(rng, f"<Yes, {a} wins|It's {a}'s game>."),
                spin(rng, "<Yes.|Yes, the first player wins.>")] if w[n] else
               [spin(rng, f"<No|Not {a}>: with best play {b} wins."), spin(rng, f"<No, {b} wins|It's {b}'s game>."),
                spin(rng, "<No.|No, the second player wins.>")])
    ask = spin(rng, f"{setup} {q}")

    def other(r2):
        m = pick(r2, [x for x in range(7, 31) if x != n])
        wm = _wins(m, moves)
        return Problem(
            ask=[spin(r2, f"<And starting from|What about|And with> {m}<?| instead?>"),
                 spin(r2, f"<Same moves, but|Same game, but> from {m}<: does the first player win?|. Can whoever starts win?>"),
                 spin(r2, f"<Suppose the pile starts at {m}.|Now start with {m}.> <Is that a win for the first player?|Who wins with best play: the starter?>")],
            program=_sub_prog(ml, f"answer wins({m})"), expect=_v(wm[m]),
            say=[spin(r2, "<Then the first player wins.|Then whoever starts wins.>") if wm[m] else
                 spin(r2, "<Then the first player loses.|Then whoever starts loses.>"),
                 spin(r2, "<Yes, a first-player win.|A win for whoever starts.>" if wm[m] else "<No, a second-player win.|A loss for whoever starts.>")])

    def losing(r2):
        top = r2.choice([10, 12, 15])
        ww = _wins(top, moves)
        ls = [m for m in range(0, top + 1) if not ww[m]]
        return Problem(
            ask=[spin(r2, f"<Which numbers from 0 to {top} are losing for the player to move?|List the losing positions from 0 to {top}.|"
                          f"From 0 up to {top}, where does the player to move lose?|Which counts from 0 to {top} lose for the player whose turn it is?>"),
                 spin(r2, f"<If it's your turn, which sizes from 0 to {top} mean you lose?|Up to {top}, which positions should you avoid leaving yourself?>")],
            program=_sub_prog(ml, f"answer [n for n in 0..{top} where not wins(n)]"), expect=_v(ls),
            say=[spin(r2, f"<The losing positions are|Losing:> {', '.join(map(str, ls))}."), spin(r2, f"{and_list(ls)}<.| lose for the player to move.>")])

    return Problem(ask=[ask], program=prog, expect=expect, say=say, follow=[other, losing])


def _counter_ops(add, mul, add2):
    ops = [(f"add {add}", lambda x: x + add, f"s.n + {add}"),
           ("double" if mul == 2 else "triple", lambda x: x * mul, f"s.n * {mul}")]
    if add2:
        ops.append((f"add {add2}", lambda x: x + add2, f"s.n + {add2}"))
    return ops


def _counter_head(ops, s0, t):
    opts = ", ".join(f'(did: "{lab}", n: {ex})' for lab, _, ex in ops)
    return f'let path = search s from (did: "", n: {s0}) until s.n = {t}: [m for m in [{opts}] where m.n <= {t}]\n'


def _counter_len(ops, s0, t):
    return _shortest_count(s0, lambda x: [f(x) for _, f, _ in ops if f(x) <= t], lambda x: x == t)[0]


@family("games", 3)
def counter_game(rng):
    while True:
        s0, add, mul = rng.randint(1, 6), rng.randint(2, 7), rng.choice([2, 2, 3])
        add2 = rng.randint(1, 3) if rng.random() < 0.4 else None
        if add2 == add:
            continue
        t = rng.randint(15, 60)
        ops = _counter_ops(add, mul, add2)
        rng.shuffle(ops)
        d = _counter_len(ops, s0, t)
        if d is not None and d >= 3:
            break
    path = _bfs(("", s0), lambda s: [(lab, f(s[1])) for lab, f, _ in ops if f(s[1]) <= t], lambda s: s[1] == t)
    mv = [s[0] for s in path[1:]]
    btns = and_list([f'"{lab}"' for lab, _, _ in ops])
    bor = and_list([f'"{lab}"' for lab, _, _ in ops], "or")
    dev = pick(rng, ["counter", "calculator", "display", "toy robot's screen"])
    ask = spin(rng, pick(rng, [
        f"<My|A|Our> {dev} <starts at|is set to|reads> {s0}, and <the only buttons are|its buttons are|I can only press> {btns}. "
        f"<If I want to reach|To get to|For the {dev} to show> {t}, <how many presses do I need at least|what's the smallest number of presses|how few presses will do>?",
        f"<I want to|I'd like to|I need to> turn {s0} into {t} <with as few presses as possible|in the fewest steps>. <The buttons are {btns}.|Each step is one of {bor}.> "
        f"<How many presses is that?|What's the least number of presses?|How many steps does it take?>",
        f"<Each turn|On every move> you <may|can> press {bor}. Starting from {s0}, how many presses <are needed|does it take> to <hit|reach> exactly {t}?",
        f"{an(dev).capitalize()} {dev} shows {s0}. <It has|There are> buttons {btns}<.|, and nothing else.> "
        f"<What is the fewest number of presses to reach exactly {t}?|How many presses at least to get to {t}?|What's the minimum number of button presses to show {t}?>",
        f"<Starting from|I start at> {s0}, <and each move is|and I can press> {bor}. <How many moves at least does it take to reach|What's the fewest moves to get to|In how few presses can I reach> {t}?",
        f"<Puzzle|Button puzzle>: get from {s0} to {t} using the buttons {btns}. <What's the fewest presses?|How few presses can do it?|What's the smallest number of presses?>"]))
    head = _counter_head(ops, s0, t)
    say = [spin(rng, f"<It takes|You need|That's> {plural(d, 'press')}<.| at least.>"),
           spin(rng, f"{_cap(plural(d, 'press'))}<.|; no shorter sequence exists.|, and nothing shorter works.>"),
           spin(rng, f"<At least|A minimum of> {plural(d, 'press')}."),
           spin(rng, f"<The fewest is|The minimum is|You can do it in> {d}<.| presses.| and no fewer.>")]

    def which(r2):
        return Problem(
            ask=[spin(r2, "<Which buttons, in order?|What do I press?|Which presses get there?|Show me the presses.|What's the sequence?>")],
            program=head + 'answer [s.did for s in path where s.did != ""]', expect=_v(mv),
            say=[spin(r2, f"<Press|One shortest way:|Go> {', '.join(mv)}."),
                 spin(r2, f"<In order|The presses>: {', then '.join(mv)}<.| and you're there.>")])

    def other(r2):
        for _ in range(60):
            t2 = r2.randint(15, 60)
            d2 = _counter_len(ops, s0, t2)
            if t2 != t and d2 is not None:
                break
        else:
            return which(r2)
        return Problem(
            ask=[spin(r2, f"<And to reach|What about|And for> {t2}<?| instead?>"), spin(r2, f"<Same buttons, but the target is {t2}.|Now aim for {t2}.> <How many presses?|What's the fewest?>")],
            program=_counter_head(ops, s0, t2) + "answer length(path) - 1", expect=str(d2),
            say=[spin(r2, f"<That takes|Then it's> {plural(d2, 'press')}."), spin(r2, f"{_cap(plural(d2, 'press'))}<.| for {t2}.>")])

    return Problem(ask=[ask], program=head + "answer length(path) - 1", expect=str(d), say=say, follow=[which, other])


# ------------------------------------------------------------------------------------------------- games: scores

_LETTERS = dict(A=1, B=3, C=3, D=2, E=1, F=4, G=2, H=4, I=1, J=8, K=5, L=1, M=3, N=1, O=1, P=3, Q=10, R=1, S=1, T=1,
                U=1, V=4, W=4, X=8, Y=4, Z=10)
_WORDS = ["QUIZ", "JAZZ", "FOX", "WAX", "KING", "HOUSE", "PLANET", "BRIDGE", "JUMPY", "ZEBRA", "MOVIE", "QUEEN",
          "CLOCK", "PIZZA", "GARDEN", "WINDOW", "OXYGEN", "BANJO", "KAYAK", "FJORD", "VIOLIN", "PUZZLE", "HAPPY",
          "SPHINX", "JOKER", "WHISK", "CRAZY", "MAGIC", "TOWER", "GLOVE"]


def _word_prog(word, bonus):
    letters = sorted(set(word), key=word.index)
    vals = "{" + ", ".join(f'"{l}": {_LETTERS[l]}' for l in letters) + "}"
    base = f'sum([get(v, ch) for ch in "{word}"])'
    expr = {"dw": f"2 * {base}", "tw": f"3 * {base}", "dl": f'{base} + get(v, "{bonus[1]}")',
            "tl": f'{base} + 2 * get(v, "{bonus[1]}")'}.get(bonus[0], base)
    return f"let v = {vals}\nanswer {expr}"


def _word_score(word, bonus):
    s = sum(_LETTERS[c] for c in word)
    extra = _LETTERS[bonus[1]] if bonus[1] else 0
    return {"dw": 2 * s, "tw": 3 * s, "dl": s + extra, "tl": s + 2 * extra}.get(bonus[0], s)


@family("games", 2)
def word_score(rng):
    while True:
        word = pick(rng, _WORDS)
        kind = pick(rng, ["none", "none", "dw", "tw", "dl", "tl"])
        pos = rng.randrange(len(word))
        if kind not in ("dl", "tl") or word.count(word[pos]) == 1:
            break
    letters = sorted(set(word), key=word.index)
    bonus = (kind, word[pos] if kind in ("dl", "tl") else None)
    score = _word_score(word, bonus)
    values = ", ".join(f"{l} = {_LETTERS[l]}" for l in letters)
    btxt = {"none": "",
            "dw": "<{w} is on a double word square.|{w} lands on a double word score.|{w} covers a double word square.>",
            "tw": "<{w} is on a triple word square.|{w} lands on a triple word score.|{w} covers a triple word square.>",
            "dl": f"<The {ordinal(pos + 1)} letter, {word[pos]}, is on a double letter square.|The {word[pos]} sits on a double letter square.>",
            "tl": f"<The {ordinal(pos + 1)} letter, {word[pos]}, is on a triple letter square.|The {word[pos]} sits on a triple letter square.>"}[kind]
    bt1 = btxt.replace("{w}", "It")
    bt2 = btxt.replace("{w}", "The word")
    ask = spin(rng, pick(rng, [
        f"<In a word game|In my word game|In a Scrabble-like game>, the letters are worth: {values}. <I played|I put down|My word is> {word}. {bt1} "
        f"<What does it score?|How many points is it worth?|How many points do I get?>",
        f"<Letter values|The tiles are worth>: {values}. <What's the score of|How many points for|Score the word> {word}<?|, please?> {bt2}",
        f"<How many points is|What is the score of|Work out the points for> {word} <if|when> {values}? {bt2}"]))
    prog = _word_prog(word, bonus)
    say = [spin(rng, f"{word} <scores|is worth|gets you> {plural(score, 'point')}<.| with the bonus.>" if kind != "none" else
                     f"{word} <scores|is worth|gets you> {plural(score, 'point')}."),
           spin(rng, f"<That's|It comes to|You get> {plural(score, 'point')}<.| for {word}.>"),
           spin(rng, f"{_cap(plural(score, 'point'))}<.| in total.>")]

    def bonus_change(r2):
        if kind in ("dw", "tw"):
            s2 = _word_score(word, ("none", None))
            return Problem(
                ask=[spin(r2, "<And without the bonus square?|What would it score on a plain square?|And with no bonus at all?|How much without the word bonus?>")],
                program=_word_prog(word, ("none", None)), expect=str(s2),
                say=[spin(r2, f"<Without it|Plain|On a plain square>, {plural(s2, 'point')}."), spin(r2, f"{_cap(plural(s2, 'point'))}<.| without the bonus.>")])
        if kind == "none":
            s2, prog2 = _word_score(word, ("tw", None)), _word_prog(word, ("tw", None))
            what = "<on a triple word square|on a triple word score>"
        else:
            s2, prog2 = 2 * score, _word_prog(word, bonus).replace("answer ", "answer 2 * (", 1) + ")"
            what = "<with a double word square as well|with a double word score on top>"
        return Problem(
            ask=[spin(r2, f"<And|What would it score|How much would it be> {what}?"), spin(r2, f"<What about|And if it were> {what}?".replace("if it were with", "with"))],
            program=prog2, expect=str(s2),
            say=[spin(r2, f"<Then|That makes it> {plural(s2, 'point')}."), spin(r2, f"{_cap(plural(s2, 'point'))}<.| then.>")])

    def other(r2):
        w2 = pick(r2, [w for w in _WORDS if w != word])
        new = [l for l in sorted(set(w2), key=w2.index) if l not in letters]
        s2 = sum(_LETTERS[c] for c in w2)
        extra = (" <with|where> " + ", ".join(f"{l} = {_LETTERS[l]}" for l in new)) if new else ""
        return Problem(
            ask=[spin(r2, f"<And|What about|How many for> {w2}{extra}, <on a plain square|with no bonus>?"),
                 spin(r2, f"<Now score|And score> {w2}{extra}<, no bonus squares.|, on plain squares.>")],
            program=_word_prog(w2, ("none", None)), expect=str(s2),
            say=[spin(r2, f"{w2} <scores|is worth> {plural(s2, 'point')}."), spin(r2, f"<That's|It's> {plural(s2, 'point')}.")])

    return Problem(ask=[ask], program=prog, expect=str(score), say=say, follow=[bonus_change, other])


def _darts(fields, k, ordered, s):
    return [c for c in itertools.product(fields, repeat=k)
            if sum(c) == s and (ordered or list(c) == sorted(c))]


def _darts_prog(fields, k, ordered, s, word="count"):
    vs = ["a", "b", "c"][:k]
    cond = [] if ordered else [f"{vs[i]} <= {vs[i + 1]}" for i in range(k - 1)]
    cond.append(" + ".join(vs) + f" = {s}")
    return f"answer {word} {', '.join(vs)} in {_v(fields)} where " + " and ".join(cond)


@family("games", 2)
def darts(rng):
    while True:
        fields = sorted(rng.sample([1, 2, 3, 5, 6, 8, 10, 12, 15, 20, 25, 40, 50], rng.randint(4, 6)))
        k = rng.choice([2, 3, 3])
        ordered = rng.random() < 0.4
        s = sum(rng.choice(fields) for _ in range(k))
        ways = _darts(fields, k, ordered, s)
        if 2 <= len(ways) <= 12:
            break
    fl = and_list(fields)
    order = ("<The order matters: a different first dart counts as a different way.|Order counts: the same scores in another order are a different way.|"
             "Count the darts in the order they're thrown.>" if ordered else
             "<The order doesn't matter.|Order doesn't count: the same scores in another order are the same way.|Only which fields are hit matters, not the order.>")
    ask = spin(rng, pick(rng, [
        f"<In a darts game|On a toy dartboard|On our dartboard> the only fields are {fl}. <In how many ways can|How many ways can> {k} darts score exactly {s}? "
        f"{order} <A field can be hit more than once.|Repeats are allowed.>",
        f"<Each dart scores|A dart lands on> {and_list(fields, 'or')}<.| points.> <How many ways are there to score|How many ways to make> {s} with {k} darts? {order} "
        f"<The same field may be hit again.|A field can be used twice.>",
        f"<I throw|You throw> {k} darts at a board with fields {fl}, <every dart hits a field|no misses>, and fields may repeat. {order} "
        f"<How many ways give a total of exactly {s}?|In how many ways can the total be {s}?>"]))
    n = len(ways)
    say = [spin(rng, f"<There are|I count|That's> {plural(n, 'way')}<.| to make {s}.>"),
           spin(rng, f"{_cap(plural(n, 'way'))}<.| in all.| with {k} darts.>"),
           spin(rng, f"<Exactly|In all,|Altogether,> {n}."),
           spin(rng, f"<The count is|The number of ways is> {n}<.| for a total of {s}.>")]
    plain = _darts(fields, k, False, s)

    def flip(r2):
        w2 = _darts(fields, k, not ordered, s)
        return Problem(
            ask=[spin(r2, "<And if the order did matter?|What if order counts?|And counting different orders separately?>" if not ordered else
                          "<And if the order didn't matter?|What if order doesn't count?|And not caring about the order?>")],
            program=_darts_prog(fields, k, not ordered, s), expect=str(len(w2)),
            say=[spin(r2, f"<Then|That gives> {plural(len(w2), 'way')}."), spin(r2, f"{_cap(plural(len(w2), 'way'))}<.| then.>")])

    def listing(r2):
        vs = ["a", "b", "c"][:k]
        exp = "; ".join(", ".join(f"{v} = {x}" for v, x in zip(vs, c)) for c in plain)
        combos = [" + ".join(map(str, c)) for c in plain]
        return Problem(
            ask=[spin(r2, "<List them|Which are they|Show me the combinations|What are they>, <ignoring order|order aside|smallest dart first>?"),
                 spin(r2, "<Can you list the combinations, ignoring order?|Which combinations are they, not counting order?>")],
            program=_darts_prog(fields, k, False, s, "find"), expect=exp,
            say=[spin(r2, f"<They are|The combinations:> {and_list(combos)}."), spin(r2, f"{', '.join(combos)}<.| are the ones.>")])

    return Problem(ask=[ask], program=_darts_prog(fields, k, ordered, s), expect=str(n), say=say,
                   follow=[flip] + ([listing] if len(plain) <= 6 else []))


def _bowl_score(rolls, frames=10):
    i, t = 0, 0
    for _ in range(frames):
        if rolls[i] == 10:
            t += 10 + rolls[i + 1] + rolls[i + 2]
            i += 1
        elif rolls[i] + rolls[i + 1] == 10:
            t += 10 + rolls[i + 2]
            i += 2
        else:
            t += rolls[i] + rolls[i + 1]
            i += 2
    return t


def _bowl_prog(rolls, frames=10):
    return (f"let rolls = {_v(rolls)}\n"
            f"define score(r: List of Int, i: Int, f: Int) gives Int =\n"
            f"  if f > {frames} then 0\n"
            f"  else if get(r, i) = 10 then 10 + get(r, i + 1) + get(r, i + 2) + score(r, i + 1, f + 1)\n"
            f"  else if get(r, i) + get(r, i + 1) = 10 then 10 + get(r, i + 2) + score(r, i + 2, f + 1)\n"
            f"  else get(r, i) + get(r, i + 1) + score(r, i + 2, f + 1)\n"
            f"answer score(rolls, 1, 1)")


@family("games", 2)
def bowling(rng):
    rolls = []
    for f in range(10):
        a = 10 if rng.random() < 0.22 else rng.randint(0, 9)
        rolls.append(a)
        if a < 10:
            b = 10 - a if rng.random() < 0.3 else rng.randint(0, 9 - a)
            rolls.append(b)
            if f == 9 and a + b == 10:
                rolls.append(rng.randint(0, 10))
        elif f == 9:
            b = 10 if rng.random() < 0.2 else rng.randint(0, 9)
            rolls.append(b)
            rolls.append(rng.randint(0, 10) if b == 10 else rng.randint(0, 10 - b))
    score = _bowl_score(rolls)
    who = pick(rng, people(rng, 1) + ["I", "my dad", "my friend", "our captain"])
    rs = ", ".join(map(str, rolls))
    rules = ("<A strike (all 10 pins on the first roll of a frame) scores 10 plus the next two rolls; a spare (10 pins in two rolls) scores 10 plus the next roll; "
             "any other frame scores its pins.|Usual ten-pin scoring: a strike gets the next two rolls as a bonus, a spare the next roll, and an open frame just its pins.|"
             "Scoring: strike = 10 + next two rolls, spare = 10 + next roll, any other frame = the pins knocked down.>")
    ask = spin(rng, pick(rng, [
        f"<In a game of bowling|At bowling>, {who} knocked down these pins, roll by roll: {rs}. {rules} <What was the final score?|What's the total score?|How many points is that?>",
        f"<Here are|These are> the rolls of a 10-frame bowling game: {rs}. {rules} <What does the game score?|What's the final score?|Add it up for me.>",
        f"{rules} <What does a game score with the rolls {rs}?|Score this bowling game, with the rolls {rs}.|What's the total for these rolls: {rs}?>"]))
    say = [spin(rng, f"<The final score is|It comes to|That's a score of> {score}."),
           spin(rng, f"{score} <points|in total|for the game>."),
           spin(rng, f"<A total of|Final:> {score}<.| points.>"),
           spin(rng, f"<With the bonuses added in|Counting every strike and spare bonus|After all 10 frames>, <the game scores|it's> {score}.")]

    def after(r2):
        k = r2.randint(3, 7)
        s2 = _bowl_score(rolls, k)
        return Problem(
            ask=[spin(r2, f"<What was the score after|And the score after|What was the running total after> {k} frames?"),
                 spin(r2, f"<How many points after|Where did it stand after> the first {k} frames?"),
                 spin(r2, f"<Just the first {k} frames: what did they add up to?|If the game had stopped after frame {k}, what would the score be?>")],
            program=_bowl_prog(rolls, k), expect=str(s2),
            say=[spin(r2, f"<After {k} frames it was|It stood at> {s2}."), spin(r2, f"{s2} <after {k} frames|at that point>.")])

    def perfect(r2):
        return Problem(
            ask=[spin(r2, "<And what would a perfect game score?|What's the most anyone can score?|What if every roll had been a strike?>"),
                 spin(r2, "<For comparison, how much is a perfect game?|And with twelve strikes in a row?|How many points would all strikes give?>")],
            program=_bowl_prog([10] * 12), expect="300",
            say=[spin(r2, "<A perfect game scores|The maximum is|Twelve strikes give> 300."), spin(r2, "300<.|, the maximum.>")])

    return Problem(ask=[ask], program=_bowl_prog(rolls), expect=str(score), say=say, follow=[after, perfect])


@family("games", 2)
def quiz_score(rng):
    while True:
        n = rng.randint(3, 5)
        plus = rng.choice([2, 3, 5, 10])
        minus = rng.choice([0, 1, 2])
        right = [rng.randint(2, 10) for _ in range(n)]
        wrong = [rng.randint(0, 5) for _ in range(n)]
        joker = rng.randint(1, n) if rng.random() < 0.5 else 0
        per = [plus * r - minus * w for r, w in zip(right, wrong)]
        if per.count(max(per)) == 1:
            break
    total = sum(per) + (per[joker - 1] if joker else 0)
    team = pick(rng, ["our team", "my team", "the Owls", "my quiz team"])
    lines = "; ".join(f"round {i + 1}: {right[i]} right, {wrong[i]} wrong" for i in range(n))
    if minus:
        rule = (f"<Each right answer is worth {plus} points and each wrong one costs {minus}.|"
                f"<We get|You get> {plus} points per correct answer and lose {minus} per wrong one.>")
    else:
        rule = (f"<Each right answer is worth {plus} points and wrong ones cost nothing.|"
                f"<We get|You get> {plus} points per correct answer, and nothing is taken off for wrong ones.>")
    jk = (f" <Round {joker} was the joker round, so it counts double.|The joker was played on round {joker}, which doubles that round's points.>"
          if joker else "")
    ask = spin(rng, pick(rng, [
        f"<At a pub quiz|In a quiz>, {team} <had|got> these results: {lines}. {rule}{jk} <What was the total score?|How many points was that in all?|What's the final score?>",
        f"{rule}{jk} <The rounds went|The results were>: {lines}. <What's the total?|How many points is that?|Add up the score.>",
        f"<Quiz scores|Quiz night>: {lines}. {rule}{jk} <What's the total?|How many points altogether?>"]))
    jw = f"(if i = {joker} then 2 else 1) * " if joker else ""
    pen = f" - {minus} * get(wrong, i)" if minus else ""
    head = f"let right = {_v(right)}\nlet wrong = {_v(wrong)}\n"
    prog = head + f"answer sum([{jw}({plus} * get(right, i){pen}) for i in 1..{n}])"
    say = [spin(rng, f"<The total is|That's|It comes to> {plural(total, 'point')}."),
           spin(rng, f"{_cap(plural(total, 'point'))}<.| in all.| altogether.| for the night.>"),
           spin(rng, f"<The team scored|Final score:|You finish on> {total}<.| points.>"),
           spin(rng, f"<Adding up the rounds|With every round added up|After all {n} rounds>, <you have|the score is> {total}.")]
    best = per.index(max(per)) + 1

    def best_round(r2):
        return Problem(
            ask=[spin(r2, "<Which round scored the most points, before any doubling?|What was the best round, without the joker?|Which round was best on its own?>"
                          if joker else "<Which round scored the most points?|What was the best round?|Which round was best?>")],
            program=head + f"answer find i in 1..{n} highest {plus} * get(right, i){pen}",
            expect=f"i = {best}",
            say=[spin(r2, f"<Round {best}.|It was round {best}.|Round {best} was best.>"), spin(r2, f"<The best round was|Best:> round {best}.")])

    def penalty(r2):
        if minus:
            t2 = sum(plus * r for r in right) + (plus * right[joker - 1] if joker else 0)
            q, pen2 = "<And if wrong answers cost nothing?|What if there were no penalty for wrong answers?|And without the minus points?>", ""
        else:
            t2 = total - sum(wrong) - (wrong[joker - 1] if joker else 0)
            q, pen2 = "<And what if each wrong answer cost 1 point?|What if wrong answers cost a point each?>", " - get(wrong, i)"
        return Problem(
            ask=[spin(r2, q)],
            program=head + f"answer sum([{jw}({plus} * get(right, i){pen2}) for i in 1..{n}])", expect=str(t2),
            say=[spin(r2, f"<Then it would be|That gives|Then> {plural(t2, 'point')}."), spin(r2, f"{t2}<.| points then.>")])

    return Problem(ask=[ask], program=prog, expect=str(total), say=say, follow=[best_round, penalty])


_TEAMS = ["Lions", "Tigers", "Owls", "Foxes", "Hawks", "Bears", "Wolves", "Eagles", "Sharks", "Rovers", "Comets", "Rangers"]


@family("games", 2)
def league_table(rng):
    while True:
        n = rng.randint(4, 5)
        names = rng.sample(_TEAMS, n)
        rec = [(rng.randint(0, 8), rng.randint(0, 5), rng.randint(0, 6)) for _ in range(n)]
        pts = [3 * w + d for w, d, _ in rec]
        if pts.count(max(pts)) == 1:
            break
    top = names[pts.index(max(pts))]
    table = "; ".join(f"{t}: {w} won, {d} drawn, {l} lost" for t, (w, d, l) in zip(names, rec))
    rule = "<A win is worth 3 points, a draw 1 and a loss 0.|3 points for a win, 1 for a draw, none for a loss.|Wins give 3 points and draws 1.>"
    q = "<Who is top of the table?|Which team has the most points?|Who leads the league?|Which team is first?>"
    ask = spin(rng, pick(rng, [
        f"<Here is|Here's> our <football|five-a-side|hockey> league so far: {table}. {rule} {q}",
        f"{rule} <The teams stand like this|Results so far>: {table}. {q}",
        f"{q} <The records are|Results>: {table}. {rule}"]))
    recs = ", ".join(f'(name: "{t}", w: {w}, d: {d})' for t, (w, d, l) in zip(names, rec))
    head = f"let teams = [{recs}]\n"
    prog = head + "answer [t.name for t in teams where 3 * t.w + t.d = max([3 * u.w + u.d for u in teams])]"
    say = [spin(rng, f"<The {top} are top|The {top} lead the table|The {top} are first>."),
           spin(rng, f"<No one has more points than the {top}|Nobody beats the {top}>: they're <top|first>."),
           spin(rng, f"<The {top}|It's the {top}><.|, with the most points.>"),
           spin(rng, f"<Top of the table:|Leading:> the {top}.")]

    def points(r2):
        i = r2.randrange(n)
        return Problem(
            ask=[spin(r2, f"<How many points do the {names[i]} have?|And the {names[i]}: how many points?|What's the points total of the {names[i]}?>"),
                 spin(r2, f"<What about the {names[i]}?|And where are the {names[i]}?> <How many points is that?|What's their total?>")],
            program=head + f"answer [3 * t.w + t.d for t in teams where t.name = \"{names[i]}\"]", expect=_v([pts[i]]),
            say=[spin(r2, f"<The {names[i]} have|They have> {plural(pts[i], 'point')}."), spin(r2, f"{_cap(plural(pts[i], 'point'))}<.| for the {names[i]}.>")])

    def two_points(r2):
        p2 = [2 * w + d for w, d, _ in rec]
        tops = [t for t, p in zip(names, p2) if p == max(p2)]
        tl = and_list([f"the {t}" for t in tops])
        return Problem(
            ask=[spin(r2, "<And if a win were only worth 2 points?|What if wins gave 2 points instead of 3?|Under the old rule, 2 points for a win, who's top?>"),
                 spin(r2, "<Who would lead with 2 points for a win and 1 for a draw?|Suppose a win counted 2, not 3. Who's first then?>")],
            program=head + "answer [t.name for t in teams where 2 * t.w + t.d = max([2 * u.w + u.d for u in teams])]", expect=_v(tops),
            say=[spin(r2, f"<Then|With 2 points for a win,> {tl} <would be top|would lead>." if len(tops) == 1 else
                          f"<Then|With 2 points for a win,> {tl} <would share the top|would tie for first>."),
                 spin(r2, f"{_cap(tl)}<.| then.>")])

    def table_all(r2):
        out = "[" + ", ".join(f'(name: "{t}", points: {p})' for t, p in zip(names, pts)) + "]"
        return Problem(
            ask=[spin(r2, "<What are all the points totals?|Give me every team's points.|How many points does each team have?>"),
                 spin(r2, "<List the points for every team.|And the full table, with points?|Can you give each team's total?>")],
            program=head + "answer [(name: t.name, points: 3 * t.w + t.d) for t in teams]", expect=out,
            say=[spin(r2, "<Points:|The totals:> " + ", ".join(f"{t} {p}" for t, p in zip(names, pts)) + "."),
                 spin(r2, "<In the order you gave|As listed>: " + "; ".join(f"{t} {p}" for t, p in zip(names, pts)) + ".")])

    return Problem(ask=[ask], program=prog, expect=_v([top]), say=say, follow=[points, two_points, table_all])


_RPS = {"rock": "scissors", "paper": "rock", "scissors": "paper"}
_BEATS = '{"rock": "scissors", "paper": "rock", "scissors": "paper"}'


@family("games", 2)
def rock_paper_scissors(rng):
    a, b = people(rng, 2)
    n = rng.randint(5, 9)
    xa = [pick(rng, list(_RPS)) for _ in range(n)]
    xb = [pick(rng, list(_RPS)) for _ in range(n)]
    wa = sum(1 for x, y in zip(xa, xb) if _RPS[x] == y)
    wb = sum(1 for x, y in zip(xa, xb) if _RPS[y] == x)
    va, vb = a.lower(), b.lower()
    if rng.random() < 0.5:
        listing = f"{a} played {', '.join(xa)}; {b} played {', '.join(xb)}"
    else:
        listing = (f"<Round by round, with {a}'s throw first|With {a}'s throw first in each round|Round by round, {a} first>: "
                   + "; ".join(f"{x} against {y}" for x, y in zip(xa, xb)))
    rule = "<Rock beats scissors, scissors beat paper and paper beats rock.|Usual rules: rock blunts scissors, scissors cut paper, paper covers rock.|>"
    ask = spin(rng, pick(rng, [
        f"{a} and {b} played {n} rounds of rock-paper-scissors. {listing}. {rule} <Who won more rounds?|How many rounds did each win?|Who came out ahead?>",
        f"<Rock-paper-scissors|We watched rock-paper-scissors>, {n} rounds between {a} and {b}. {listing}. {rule} <How many rounds did each of them win?|Who won more rounds?>",
        f"<Who won more rounds|How many rounds did each player win> in this rock-paper-scissors match between {a} and {b}? {listing}. {rule}"]))
    head = f"let {va} = {_v(xa)}\nlet {vb} = {_v(xb)}\n"
    prog = head + (f"let beats = {_BEATS}\n"
                   f"answer ({va}: count i in 1..{n} where get(beats, get({va}, i)) = get({vb}, i), "
                   f"{vb}: count i in 1..{n} where get(beats, get({vb}, i)) = get({va}, i))")
    res = f"{a} won {plural(wa, 'round')} and {b} {plural(wb, 'round')}"
    verdict = f"so {a} <wins|takes it>" if wa > wb else f"so {b} <wins|takes it>" if wb > wa else "<so it's a tie|so they're level>"
    say = [spin(rng, f"{res}, {verdict}."), spin(rng, f"<{a}: {wa}, {b}: {wb}|{a} {wa}, {b} {wb}>; {verdict}."),
           spin(rng, f"<Rounds won|Wins>: {a} {wa}, {b} {wb}<.|; the rest were draws.>")]

    def draws(r2):
        k = sum(1 for x, y in zip(xa, xb) if x == y)
        return Problem(
            ask=[spin(r2, "<How many rounds were draws?|And how many rounds were tied?|How many ended in a draw?>"),
                 spin(r2, "<In how many rounds did they throw the same thing?|Were there any draws? How many?|Count the tied rounds.>")],
            program=head + f"answer count i in 1..{n} where get({va}, i) = get({vb}, i)", expect=str(k),
            say=[spin(r2, f"{_cap(plural(k, 'round'))} {'was a draw' if k == 1 else 'were draws'}.") if k else
                 spin(r2, "<None|No rounds were draws>."),
                 spin(r2, f"<There were|I count> {k}<.| draws.>")])

    def rocks(r2):
        who, xs, v = (a, xa, va) if r2.random() < 0.5 else (b, xb, vb)
        k = xs.count("rock")
        return Problem(
            ask=[spin(r2, f"<How many times did {who} play rock?|How often did {who} pick rock?|And {who}: how many rocks?>"),
                 spin(r2, f"<In how many rounds did {who} throw rock?|Did {who} like rock? How many times was it?|Count {who}'s rocks.>")],
            program=f"let {v} = {_v(xs)}\nanswer count i in 1..{n} where get({v}, i) = \"rock\"", expect=str(k),
            say=[spin(r2, f"{who} played rock {_times(k)}."), spin(r2, f"<{_cap(_times(k))}.|In {k} of the {n} rounds.>")])

    return Problem(ask=[ask], program=prog, expect=f"({va}: {wa}, {vb}: {wb})", say=say, follow=[draws, rocks])


def _to_cents(name, expr, x):
    """The program's last lines and what Veri prints: an amount that has no end in decimals is also printed rounded to
    cents, so a reply that says it in dollars and cents says what Veri printed."""
    if "/" not in vnum(x):
        return f"answer {expr}", vnum(x)
    return (f"let {name} = {expr}\nanswer (exact: {name}, dollars: round({name}, 2))",
            f"(exact: {vnum(x)}, dollars: {vnum(dec(x, 2))})")


@family("games", 2)
def expected_winnings(rng):
    while True:
        fee = rng.randint(1, 5)
        prize = [0] * 6
        for f in rng.sample(range(6), rng.randint(1, 3)):
            prize[f] = rng.choice([2, 3, 4, 5, 6, 8, 10, 12])
        ev = Fraction(sum(prize), 6) - fee
        if ev != 0:
            break
    pays = and_list([f"${prize[i]} for {an(i + 1)} {i + 1}" for i in range(6) if prize[i]])
    ask = spin(rng, pick(rng, [
        f"<At a fair|At a school fete|In a game at a party>, you pay ${fee} to roll one die<. You win|, and you win|, and you get> {pays}<.|; anything else wins nothing.> "
        f"<What are the expected winnings per game, after paying?|On average, how much do you win or lose per game?|What's the average gain per play, counting the ${fee}?>",
        f"<A dice game|A game>: it costs ${fee} to play, you roll a fair die and get {pays}, nothing otherwise. "
        f"<What's my expected profit per game?|How much do I win or lose on average each game?|What's the expected value of one game, fee included?>",
        f"<Is this game worth it?|Should I play this?> <Pay|It costs> ${fee}, roll a die, win {pays}. <What's the average result per game, after the fee?|What do I expect to win per game, net of the fee?>"]))
    tail, shown = _to_cents("net", f"sum(prize) / 6 - {fee}", ev)
    prog = f"let prize = {_v(prize)}  -- for 1 to 6\n" + tail
    v = vnum(ev)
    a = money(abs(ev))[1:]
    abt = "<about |roughly |>" if "/" in v else ""
    if ev < 0:
        say = [spin(rng, f"<You lose|Expect to lose> {abt}${a} <per game|each game|a game> on average."),
               spin(rng, f"<The expected result is|It averages out at> {abt}-${a} per game<.|: a losing game.|, so it's not worth it.>"),
               spin(rng, f"<A loss of|Minus> {abt}${a} per game, on average.")]
    else:
        say = [spin(rng, f"<You win|Expect to win> {abt}${a} <per game|each game|a game> on average."),
               spin(rng, f"<The expected result is|It averages out at> {abt}${a} per game<.|: worth playing.>"),
               spin(rng, f"<A gain of|Plus> {abt}${a} per game, on average.")]

    def fair(r2):
        f2 = Fraction(sum(prize), 6)
        return Problem(
            ask=[spin(r2, "<What fee would make the game fair?|What should it cost to break even on average?|At what price would it be a fair game?>"),
                 spin(r2, "<If the game were fair, what would it cost?|How much should the fee be so nobody wins on average?>")],
            program=f"let prize = {_v(prize)}\n" + _to_cents("fee", "sum(prize) / 6", f2)[0], expect=_to_cents("fee", "", f2)[1],
            say=[spin(r2, f"<A fee of|It should cost> {_usd(f2)}<.| to be fair.>"), spin(r2, f"{_cap(_usd(f2))}: <that's the average prize|the average win per roll>.")])

    def many(r2):
        g = r2.choice([10, 20, 30, 60, 100])
        t = g * ev
        return Problem(
            ask=[spin(r2, f"<And over {g} games?|What about if I play {g} times?|How much over {g} games, on average?>"),
                 spin(r2, f"<If I played it {g} times, where would I end up on average?|Over a whole evening of {g} games, what should I expect?>")],
            program=f"let prize = {_v(prize)}\n" + _to_cents("net", f"{g} * (sum(prize) / 6 - {fee})", t)[0],
            expect=_to_cents("net", "", t)[1],
            say=[spin(r2, f"<On average|Expect> {'a loss of' if t < 0 else 'a gain of'} {_usd(t)}<.| over {g} games.>"),
                 spin(r2, f"{vnum(t)} dollars <in total|over the {g} games>, on average.")])

    return Problem(ask=[ask], program=prog, expect=shown, say=say, follow=[fair, many])


_CARDS = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"]
_FACES = {"A": 1, "J": 10, "Q": 10, "K": 10}


def _hand(cards):
    t = sum(cards)
    return t + 10 if 1 in cards and t + 10 <= 21 else t


def _hand_prog(vals, tail="answer if cards contains 1 and total + 10 <= 21 then total + 10 else total"):
    return f"let cards = {_v(vals)}\nlet total = sum(cards)\n" + tail


def _card_word(c):
    return {"A": "ace", "J": "jack", "Q": "queen", "K": "king"}.get(c, c)


@family("games", 2)
def card_hand(rng):
    k = rng.randint(2, 4)
    shown = [pick(rng, _CARDS) for _ in range(k)]
    vals = [_FACES.get(c) or int(c) for c in shown]
    tot = _hand(vals)
    rule = ("<Number cards count their number, J, Q and K count 10, and an ace counts 11 unless that would take the hand over 21, then 1.|"
            "Face cards are 10, number cards their value, and an ace is 1 or 11, whichever is better without going over 21.|"
            "Usual blackjack values: J, Q, K are 10; an ace is 11 if that doesn't bust the hand, otherwise 1.>")
    hand = and_list(shown)
    ask = spin(rng, pick(rng, [
        f"<In blackjack|Playing blackjack>, I hold {hand}. {rule} <What's my total?|What does my hand count?|What is the hand worth?>",
        f"{rule} <My hand is|I have> {hand}. <What's the best total?|What's the hand's value?|What does it add up to?>",
        f"<What is|What's> {hand} worth in blackjack? {rule}"]))
    bust = tot > 21
    say = [spin(rng, f"<Your hand is worth|That's|The hand counts> {tot}" + ("<: bust.|, over 21: bust.>" if bust else "."),),
           spin(rng, f"{tot}<.| in total.>" + (" <That's bust.|Bust, I'm afraid.>" if bust else "")),
           spin(rng, f"<The total is|It adds up to> {tot}" + ("<, which is bust.|: bust.>" if bust else "<.|, not bust.>"))]

    def draw(r2):
        c = pick(r2, _CARDS)
        v2 = vals + [_FACES.get(c) or int(c)]
        t2 = _hand(v2)
        cw = _card_word(c)
        return Problem(
            ask=[spin(r2, f"<And if I draw|What if I take|And after drawing> {an(cw)} {cw}<?|, what's the total?>")],
            program=_hand_prog(v2), expect=str(t2),
            say=[spin(r2, f"<Then it's|Then the hand is worth|That makes> {t2}" + ("<: bust.|, which is bust.>" if t2 > 21 else ".")),
                 spin(r2, f"{t2}" + ("<, bust.|: over 21.>" if t2 > 21 else "<.| then.>"))])

    def is_bust(r2):
        return Problem(
            ask=[spin(r2, "<Am I bust?|Is that over 21?|Have I gone bust?|So am I over 21?>")],
            program=_hand_prog(vals, "answer (if cards contains 1 and total + 10 <= 21 then total + 10 else total) > 21"),
            expect=_v(bust),
            say=[spin(r2, "<Yes|Yes, you're bust>: the hand is over 21." if bust else "<No|Not bust>: the hand is not over 21."),
                 spin(r2, "<Yes, bust.|I'm afraid so.>" if bust else "<No, you're fine.|No, still in the game.>")])

    return Problem(ask=[ask], program=_hand_prog(vals), expect=str(tot), say=say, follow=[draw, is_bust])


@family("games", 2)
def high_scores(rng):
    n = rng.randint(4, 7)
    names = people(rng, n)
    pts = rng.sample(range(50, 990, 5), n) if rng.random() < 0.5 else rng.sample(range(1000, 9999), n)
    order = [x for _, x in sorted(zip(pts, names), reverse=True)]
    table = ", ".join(f"{x} {p}" for x, p in zip(names, pts))
    game = pick(rng, ["arcade game", "pinball machine", "video game", "phone game", "quiz app"])
    intro = spin(rng, pick(rng, [f"<These are|Here are> the scores on our {game}: {table}.",
                                  f"<Our|The> {game} <high-score table|scoreboard> is a mess: {table}.",
                                  f"<We|My friends and I> played {an(game)} {game} <tonight|last night|at the weekend>, and the scores were {table}.",
                                  f"<Scores|Results> from <the|our> {game}: {table}.",
                                  f"{len(names)} of us <played|tried> the {game}. <Scores|Points>: {table}."]))
    q = spin(rng, pick(rng, ["<Sort them from highest to lowest.|Sort the names from the highest score to the lowest.>",
                             "<Who is first, second and so on, highest score first?|Who comes first, who second, and so on?>",
                             "<What's the ranking, best first?|What is the ranking from the top?>",
                             "<Can you put them in order, highest first?|Could you rank them for me, best score first?>",
                             "<List the names from the highest score down.|Give me the names in order of score, top first.>",
                             "<Who's on top, and what's the order after that?|In what order do they finish, best to worst?>"]))
    ask = f"{intro} {q}" if rng.random() < 0.7 else f"{q} {intro}"
    recs = "{" + ", ".join(f'"{x}": {p}' for x, p in zip(names, pts)) + "}"
    head = f"let scores = {recs}\nlet ranked = [x for p in reverse(sort(values(scores))), x in keys(scores) where get(scores, x) = p]\n"
    say = [spin(rng, f"<From the top|Highest first|Best to worst>: {', '.join(order)}."),
           spin(rng, f"{order[0]} <is first|leads|tops the table>, then {and_list(order[1:])}."),
           spin(rng, f"<First comes|At the top is> {order[0]}, <and last is|with> {order[-1]} <at the bottom|last>; <in between|between them>: {', '.join(order[1:-1])}."),
           spin(rng, f"<The ranking is|In order>: {', '.join(order)}<.| (highest first).>")]

    def place(r2):
        k = r2.randint(2, min(4, n))
        return Problem(
            ask=[spin(r2, f"<Who is|Who's> {ordinal(k)}<?| on the table?>"), spin(r2, f"<And who came|Who finished> {ordinal(k)}?"),
                 spin(r2, f"<Which name is in {ordinal(k)} place?|And in {ordinal(k)} place there is who?|Tell me just the {ordinal(k)} name on the list.>")],
            program=head + f"answer get(ranked, {k})", expect=_v(order[k - 1]),
            say=[spin(r2, f"{order[k - 1]} is {ordinal(k)}."), spin(r2, f"<It's|That's> {order[k - 1]}<.| in {ordinal(k)} place.>")])

    def gap(r2):
        s = sorted(pts, reverse=True)
        return Problem(
            ask=[spin(r2, "<How far ahead is the leader?|By how much does the top score beat the second?|What's the gap between first and second?>"),
                 spin(r2, "<How many points separate the top two?|If the runner-up wants to catch the leader, how many points short are they?>")],
            program=f"let scores = {recs}\nlet top = reverse(sort(values(scores)))\nanswer get(top, 1) - get(top, 2)", expect=str(s[0] - s[1]),
            say=[spin(r2, f"<The leader is|{order[0]} is> {plural(s[0] - s[1], 'point')} ahead."), spin(r2, f"<A gap of|By> {plural(s[0] - s[1], 'point')}.")])

    return Problem(ask=[ask], program=head + "answer ranked", expect=_v(order), say=say, follow=[place, gap])

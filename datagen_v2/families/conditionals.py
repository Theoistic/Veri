"""Conditionals: reasoning with if/then statements, and working out what a rule with conditions gives."""

from __future__ import annotations

import itertools
import re
from fractions import Fraction as F

from core import NAMES, SHOP, Problem, an, and_list, family, money, people, pick, plural, spin, vnum

# ------------------------------------------------------------------------------------------------- helpers


def _tf(b) -> str:
    return "true" if b else "false"


def _cap(s: str) -> str:
    return s[:1].upper() + s[1:]


_FOLLOW_LEADS = "<|||||||OK.|Thanks.|Got it.|Right.|Hmm.|One more thing.|Now this.>"


def _asks(rng, text: str, n: int = 3) -> list[str]:
    """A follow-up's wordings, now and then after a few words that change nothing."""
    out = []
    for _ in range(n):
        q, lead = spin(rng, text), spin(rng, _FOLLOW_LEADS)
        out.append(f"{lead} {q}" if lead else q)
    return out


def _says(rng, text: str, n: int = 6) -> list[str]:
    return [spin(rng, text) for _ in range(n)]


def _vl(xs) -> str:
    """A list as Veri prints it."""
    return "[" + ", ".join(f'"{x}"' if isinstance(x, str) else _tf(x) if isinstance(x, bool) else vnum(x) for x in xs) + "]"


# ------------------------------------------------------------------------------------------------- statements
# An atom is (Veri name, the clause when true, the clause when false); {X} is a person.

_PAIRS = [
    (("rain", "it rains", "it doesn't rain"), ("cancelled", "the match is called off", "the match isn't called off")),
    (("test", "there is a test on Friday", "there is no test on Friday"), ("revise", "{X} revises on Thursday", "{X} doesn't revise on Thursday")),
    (("sale", "the shop has a sale", "the shop has no sale"), ("queue", "there is a queue outside", "there is no queue outside")),
    (("goal", "{X} scores", "{X} doesn't score"), ("wins", "the team wins", "the team doesn't win")),
    (("delayed", "the train is delayed", "the train isn't delayed"), ("missed", "{X} misses the connection", "{X} doesn't miss the connection")),
    (("oven", "the oven is hot", "the oven isn't hot"), ("bake", "the bread goes in", "the bread doesn't go in")),
    (("frost", "there is frost tonight", "there is no frost tonight"), ("covered", "{X} covers the tomatoes", "{X} doesn't cover the tomatoes")),
    (("report", "the report is finished", "the report isn't finished"), ("sent", "{X} sends it to the client", "{X} doesn't send it to the client")),
    (("six", "{X} rolls a six", "{X} doesn't roll a six"), ("again", "{X} rolls again", "{X} doesn't roll again")),
    (("bark", "the dog barks", "the dog doesn't bark"), ("door", "someone is at the door", "nobody is at the door")),
    (("hungry", "the cat is hungry", "the cat isn't hungry"), ("meows", "the cat meows", "the cat doesn't meow")),
    (("power", "the power is out", "the power isn't out"), ("dark", "the hall is dark", "the hall isn't dark")),
    (("late", "{X} is late for school", "{X} isn't late for school"), ("note", "{X} needs a note", "{X} doesn't need a note")),
    (("passport", "{X} has a passport", "{X} has no passport"), ("board", "{X} can board the plane", "{X} can't board the plane")),
    (("milk", "we're out of milk", "we aren't out of milk"), ("shop", "{X} goes to the shop", "{X} doesn't go to the shop")),
    (("sunny", "it is sunny", "it isn't sunny"), ("picnic", "we have a picnic", "we don't have a picnic")),
    (("dry", "the soil is dry", "the soil isn't dry"), ("water", "{X} waters the beds", "{X} doesn't water the beds")),
    (("helmet", "{X} wears a helmet", "{X} doesn't wear a helmet"), ("ride", "{X} may ride the bike", "{X} may not ride the bike")),
    (("snow", "it snows", "it doesn't snow"), ("closed", "the school is closed", "the school is open")),
    (("receipt", "{X} has the receipt", "{X} doesn't have the receipt"), ("refund", "{X} gets a refund", "{X} doesn't get a refund")),
]


def _draw_pair(rng):
    """Two atoms with the people filled in."""
    X = pick(rng, NAMES)
    return [(v, y.replace("{X}", X), n.replace("{X}", X)) for v, y, n in pick(rng, _PAIRS)]


def _lt(atom, pos) -> str:
    return atom[1] if pos else atom[2]


def _lv(atom, pos) -> str:
    return atom[0] if pos else f"(not {atom[0]})"


def _models(atoms):
    return [dict(zip([a[0] for a in atoms], bs)) for bs in itertools.product([True, False], repeat=len(atoms))]


def _judge(atoms, tests, target):
    """(follows, possible) of a test over the cases that fit every test in `tests`."""
    fit = [m for m in _models(atoms) if all(t(m) for t in tests)]
    return all(target(m) for m in fit), any(target(m) for m in fit)


def _note(atoms) -> str:
    return "-- " + "; ".join(f"{a[0]}: {a[1]}" for a in atoms) + "\n"


def _logic_prog(atoms, prems, target, mode) -> str:
    """prems: Veri texts; target: Veri text; mode: follows, possible or both."""
    bs = ", ".join(a[0] for a in atoms) + " in [true, false]"
    pv = " and ".join(prems)
    fol = f"all {bs}: ({pv}) implies {target}"
    pos = f"some {bs}: {pv} and {target}"
    body = ("answer " + fol if mode == "follows" else "answer " + pos if mode == "possible"
            else f"answer (follows: {fol},\n  possible: {pos})")
    return _note(atoms) + body if len(_note(atoms) + body) <= 600 else body


def _expect(mode, fo, po) -> str:
    return _tf(fo) if mode == "follows" else _tf(po) if mode == "possible" else f"(follows: {_tf(fo)}, possible: {_tf(po)})"


_Q = {"follows": ["Does it follow that {t}?", "Can we be sure that {t}?", "Must it be true that {t}?",
                  "Is it certain that {t}?", "So {t}: is that certain?", "<Tell me|Say> whether it follows that {t}.",
                  "Do we know for sure that {t}?"],
      "possible": ["Could it be that {t}?", "Is it possible that {t}?", "Can it still be that {t}?",
                   "Is there any way that {t}?", "Might it be that {t}?"],
      "both": ["Must it be that {t}, or is it only possible?", "Is it certain that {t}? Is it at least possible?",
               "Does it follow that {t}, and could it be so?", "Can we be sure that {t}, or might it go either way?",
               "Is \"{t}\" certain, possible, or ruled out?"]}


def _question(rng, mode, t) -> str:
    return spin(rng, pick(rng, _Q[mode]).format(t=t))


def _verdict(rng, mode, fo, po, t, why) -> list[str]:
    """The reply to a follows / possible / both question about the clause t, with a reason (no stop)."""
    w = f": {why}." if why else "."
    if mode == "follows":
        if fo:
            return _says(rng, f"<Yes|Yes, it follows|Yes, that's certain>{w}", 3) + _says(rng, f"Yes, {t}<|, for sure>{w}", 2)
        return _says(rng, f"<No|No, it doesn't follow|No, we can't be sure>{w}", 3) + _says(rng, f"Not for certain{w}", 2)
    if mode == "possible":
        if po:
            return _says(rng, f"<Yes|Yes, it could|Yes, that's possible>{w}", 5)
        return _says(rng, f"<No|No, it can't be|No, that's ruled out>{w}", 3) + _says(rng, f"<It can't be|There's no way>{w}", 2)
    if fo:
        return _says(rng, f"It <follows|is certain>, so it is possible too{w}", 4)
    if po:
        return (_says(rng, f"<We can't tell|It may or may not be so|It's possible, but not certain>{w}", 3)
                + _says(rng, f"<It doesn't follow, but it's possible|Not certain, only possible>{w}", 3))
    return _says(rng, f"<It's ruled out|It's impossible>{w}", 4)


_IF_FORMS = ["if {a}, {b}", "if {a}, then {b}", "whenever {a}, {b}", "{b} if {a}", "{b} whenever {a}",
             "{b} every time {a}"]


def _if_text(rng, a, b) -> str:
    return pick(rng, _IF_FORMS).format(a=a, b=b)


def _rule_sentence(rng, rule) -> str:
    return spin(rng, pick(rng, [f"{_cap(rule)}.", f"{_cap(rule)}.", f"<We know|I know|It's a rule|Everyone agrees> that {rule}.",
                                f"<Rule|The rule|Here's the rule>: {rule}.", f"<Suppose|Assume|Say> that {rule}.",
                                f"I was told that {rule}."]))


def _fact_sentence(rng, text) -> str:
    return spin(rng, pick(rng, [f"{_cap(text)}.", f"{_cap(text)}.", f"We know that {text}.", f"It turns out that {text}.",
                                f"<This time|Now|Today>, {text}.", f"As it happens, {text}.", f"I can see that {text}."]))


def _compose(rng, sentences, q, shuffle_from=1) -> str:
    """The facts (the first `shuffle_from` kept first) and the question in one of several orders."""
    head, rest = sentences[:shuffle_from], sentences[shuffle_from:]
    rng.shuffle(rest)
    body = head + rest
    r = rng.random()
    intro = spin(rng, "<||||Logic question.|A quick one.|Think about this.|Here's a puzzle.>")
    if r < 0.25:
        text = spin(rng, f"{q} <Here's what I know|What I know|The facts>:") + " " + " ".join(body)
    else:
        text = " ".join(body) + " " + q
    return (intro + " " + text).strip()


# ------------------------------------------------------------------------------------------------- one rule, one fact


def _why(kind, a, b, f) -> str:
    """Why a one-way rule a -> b with fact f settles (or does not settle) the question; a, b, f are clauses."""
    return {"mp": f"{f}, and the rule says that then {b}",
            "mt": f"if it were true that {a}, it would also be true that {b}, and it isn't",
            "ac": f"the rule only says what happens when {a}, and it can be true that {b} without that",
            "da": f"the rule only says what happens when {a}; when {f}, it leaves open whether {b}"}[kind]


def _classify(a, b, f):
    """a, b, f: (atom index, polarity) for the rule a -> b and the fact f."""
    if f == a:
        return "mp"
    if f == (b[0], not b[1]):
        return "mt"
    if f == b:
        return "ac"
    return "da"


def _one_rule(rng, atoms, a, b, f, t, determined_flip=True):
    """A problem: rule a -> b, fact f, question about literal t. All are (atom index, polarity).
    Returns (program, expect, mode, fo, po, t, why) with t perhaps turned round for balance."""
    rule = (f"({_lv(atoms[a[0]], a[1])} implies {_lv(atoms[b[0]], b[1])})",
            lambda m: (not m[atoms[a[0]][0]] == a[1]) or m[atoms[b[0]][0]] == b[1])
    prog, expect, mode, fo, po, tt = _settle(rng, atoms, [rule], [f], t, determined_flip)
    txt = lambda l: _lt(atoms[l[0]], l[1])  # noqa: E731
    why = _why(_classify(a, b, f), txt(a), txt(b), txt(f))
    return prog, expect, mode, fo, po, tt, why


def _settle(rng, atoms, rules, facts, t, flip=True, mode=None):
    """rules: (Veri, test); facts and t: (atom index, polarity). A determined question is asked half the time about
    the opposite clause, so yes and no come equally. Returns (program, expect, mode, follows, possible, t's text)."""
    lit_test = lambda l: (lambda m: m[atoms[l[0]][0]] == l[1])  # noqa: E731
    tests = [r[1] for r in rules] + [lit_test(f) for f in facts]
    fo, po = _judge(atoms, tests, lit_test(t))
    if fo == po and flip and rng.random() < 0.5:
        t = (t[0], not t[1])
        fo, po = not po, not fo
    mode = mode or ("both" if fo != po else ("follows" if fo else "possible"))
    prems = [r[0] for r in rules] + [_lv(atoms[f[0]], f[1]) for f in facts]
    prog = _logic_prog(atoms, prems, _lv(atoms[t[0]], t[1]), mode)
    return prog, _expect(mode, fo, po), mode, fo, po, _lt(atoms[t[0]], t[1])


_KINDS = {"mp": ((0, True), (1, True)), "mt": ((1, False), (0, True)), "ac": ((1, True), (0, True)),
          "da": ((0, False), (1, False))}  # fact, target for the rule 0 -> 1


def _rule_fact(rng, kind):
    atoms = _draw_pair(rng)
    a, b = (0, True), (1, True)
    f, t = _KINDS[kind]
    rule = _if_text(rng, atoms[0][1], atoms[1][1])
    prog, expect, mode, fo, po, tt, why = _one_rule(rng, atoms, a, b, f, t)
    fact = _lt(atoms[f[0]], f[1])
    ask = _compose(rng, [_rule_sentence(rng, rule), _fact_sentence(rng, fact)], _question(rng, mode, tt))

    def other_fact(r):
        k2 = pick(r, [k for k in _KINDS if k != kind])
        f2, t2 = _KINDS[k2]
        p2, e2, m2, fo2, po2, tt2, why2 = _one_rule(r, atoms, a, b, f2, t2)
        fact2 = _lt(atoms[f2[0]], f2[1])
        return Problem(ask=_asks(r, f"<<Suppose instead|Say instead|Now suppose> that {fact2}.|And if we knew instead that {fact2}?|What if we knew that {fact2} instead?> " + _question(r, m2, tt2)),
                       program=p2, expect=e2, say=_verdict(r, m2, fo2, po2, tt2, why2))

    def reversed_rule(r):
        rule2 = _if_text(r, atoms[1][1], atoms[0][1])
        p2, e2, m2, fo2, po2, tt2, why2 = _one_rule(r, atoms, b, a, f, t)
        q2 = _question(r, m2, tt2)
        return Problem(ask=_asks(r, f"<And if|What if> the rule <were|was> the other way round: {rule2}? <With the same fact,|Still knowing that {fact},> "
                                    + q2[:1].lower() + q2[1:]),
                       program=p2, expect=e2, say=_verdict(r, m2, fo2, po2, tt2, why2))

    return Problem(ask=ask, program=prog, expect=expect, say=_verdict(rng, mode, fo, po, tt, why),
                   follow=[other_fact, reversed_rule])


@family("conditionals", 3)
def rule_then_fact(rng):
    """If P then Q; P. So Q."""
    return _rule_fact(rng, "mp")


@family("conditionals", 3)
def rule_not_result(rng):
    """If P then Q; not Q. So not P."""
    return _rule_fact(rng, "mt")


@family("conditionals", 2)
def result_without_cause(rng):
    """If P then Q; Q. P is open."""
    return _rule_fact(rng, "ac")


@family("conditionals", 2)
def cause_absent(rng):
    """If P then Q; not P. Q is open."""
    return _rule_fact(rng, "da")


# ------------------------------------------------------------------------------------------------- rules with a threshold


@family("conditionals", 2)
def free_shipping(rng):
    """A charge that applies only below a threshold."""
    limit = rng.choice([30, 40, 50, 60, 75, 100])
    fee = rng.choice([4, 5, 6, 7, 8, 9])

    def make(r, order, again=False):
        total = order if order >= limit else order + fee
        program = f"let order = {order}\nanswer if order >= {limit} then order else order + {fee}"
        if again:
            ask = spin(r, f"<And|What about|And what> <if the order <is|were|comes to>|for an order of|with an order of> ${order}<?| instead?>")
        else:
            rule = pick(r, [
                f"<Shipping|Delivery> is free <if|when> <the|an> order is ${limit} or more<, otherwise| and otherwise> it costs ${fee}",
                f"<If|When> an order is ${limit} or more, <shipping|delivery> is free<; if not,|. Otherwise| and if it is less,> it costs ${fee}",
                f"<A shop|An online store|A bookshop> charges ${fee} for <shipping|delivery> unless the order <is|comes to> ${limit} or more",
                f"<Orders|Baskets> of ${limit} or more ship free, and <anything|any order> below that pays ${fee} for <shipping|delivery>",
            ])
            q = pick(r, [f"My order <is|comes to> ${order}. <What do I pay in total|How much do I pay altogether|What is my total>?",
                         f"What <is the total|do I pay> for an order of ${order}?",
                         f"I'm ordering ${order} of <books|tea|art supplies|parts>. What's the total with <shipping|delivery>?"])
            ask = spin(r, f"{rule}. {q}")
        if order >= limit:
            say = [spin(r, f"<${total}|You pay ${total}|The total is ${total}>: <the order reaches|${order} is not below> ${limit}, so <shipping|delivery> is free."),
                   spin(r, f"${total}. <Shipping|Delivery> is free <at|from> ${limit}<.| and up.>")]
        else:
            say = [spin(r, f"<${total}|You pay ${total}|The total is ${total}>: ${order} is <under|below> ${limit}, so the ${fee} <charge|fee> <applies|is added>."),
                   spin(r, f"${total}, <which is|that is> ${order} plus ${fee} <shipping|delivery>.")]
        others = [o for o in range(limit - 25, limit + 30) if o != order and o > 5]
        return Problem(ask=ask, program=program, expect=str(total), say=say,
                       follow=[] if again else [lambda r2: make(r2, r2.choice(others), True),
                                                lambda r2: make(r2, limit, True)])

    return make(rng, rng.randint(max(6, limit - 25), limit + 30))


# ------------------------------------------------------------------------------------------------- chains of rules

_CHAINS = [
    [("storm", "there is a storm", "there is no storm"), ("ferry", "the ferry is cancelled", "the ferry isn't cancelled"),
     ("stuck", "the teacher is stuck on the island", "the teacher isn't stuck on the island"),
     ("sub", "a substitute takes the class", "no substitute takes the class"),
     ("quiz", "the quiz is put off", "the quiz isn't put off"), ("free", "{X} has a free evening", "{X} doesn't have a free evening"),
     ("calls", "the teacher phones the school", "the teacher doesn't phone the school")],
    [("flour", "we have flour", "we have no flour"), ("bread", "{X} bakes bread", "{X} doesn't bake bread"),
     ("smell", "the kitchen smells of bread", "the kitchen doesn't smell of bread"),
     ("guests", "the guests stay for lunch", "the guests don't stay for lunch"),
     ("dishes", "there are lots of dishes", "there aren't many dishes"), ("late", "{X} goes to bed late", "{X} doesn't go to bed late"),
     ("butter", "we run out of butter", "we don't run out of butter")],
    [("trains", "{X} trains every day", "{X} doesn't train every day"), ("fit", "{X} is fit", "{X} isn't fit"),
     ("picked", "{X} is picked for the team", "{X} isn't picked for the team"),
     ("travels", "{X} travels to the final", "{X} doesn't travel to the final"),
     ("misses", "{X} misses the family dinner", "{X} doesn't miss the family dinner"),
     ("cake", "{Y} saves {X} some cake", "{Y} doesn't save {X} any cake"),
     ("boots", "{X} needs new boots", "{X} doesn't need new boots")],
    [("strike", "the pilots strike", "the pilots don't strike"), ("flight", "the flight is cancelled", "the flight isn't cancelled"),
     ("train", "we take the night train", "we don't take the night train"),
     ("sleeper", "we book a sleeper cabin", "we don't book a sleeper cabin"),
     ("rested", "we arrive rested", "we don't arrive rested"),
     ("museum", "we visit the museum on the first day", "we don't visit the museum on the first day"),
     ("refund", "we get a refund", "we don't get a refund")],
    [("sun", "the summer is hot", "the summer isn't hot"), ("dry", "the lawn dries out", "the lawn doesn't dry out"),
     ("hose", "{X} uses the hose", "{X} doesn't use the hose"), ("bill", "the water bill goes up", "the water bill doesn't go up"),
     ("budget", "we cut the holiday budget", "we don't cut the holiday budget"), ("camping", "we go camping", "we don't go camping"),
     ("bees", "the bees stay away", "the bees don't stay away")],
    [("server", "the server crashes", "the server doesn't crash"), ("orders", "orders are lost", "no orders are lost"),
     ("complaints", "customers complain", "customers don't complain"),
     ("meeting", "the boss calls a meeting", "the boss doesn't call a meeting"),
     ("lunch", "{X} skips lunch", "{X} doesn't skip lunch"), ("grumpy", "{X} is grumpy all afternoon", "{X} isn't grumpy all afternoon"),
     ("report", "{X} writes a report", "{X} doesn't write a report")],
    [("six", "{X} rolls a six", "{X} doesn't roll a six"), ("castle", "{X} reaches the castle", "{X} doesn't reach the castle"),
     ("key", "{X} gets the gold key", "{X} doesn't get the gold key"),
     ("door", "{X} opens the secret door", "{X} doesn't open the secret door"),
     ("treasure", "{X} finds the treasure", "{X} doesn't find the treasure"), ("wins", "{X} wins the game", "{X} doesn't win the game"),
     ("cheer", "{Y} cheers", "{Y} doesn't cheer")],
    [("walk", "the dog misses its walk", "the dog doesn't miss its walk"), ("restless", "the dog is restless", "the dog isn't restless"),
     ("chews", "the dog chews a shoe", "the dog doesn't chew a shoe"), ("new", "{X} buys new shoes", "{X} doesn't buy new shoes"),
     ("broke", "{X} is short of money", "{X} isn't short of money"), ("cinema", "{X} skips the cinema", "{X} doesn't skip the cinema"),
     ("vet", "{X} calls the vet", "{X} doesn't call the vet")],
]


def _imp(atoms, i, j):
    """The rule atom i -> atom j: (Veri, test, text)."""
    return (f"({atoms[i][0]} implies {atoms[j][0]})", lambda m, a=atoms[i][0], b=atoms[j][0]: (not m[a]) or m[b])


@family("conditionals", 3)
def chain_of_rules(rng):
    X, Y = people(rng, 2)
    chain = [(v, y.replace("{X}", X).replace("{Y}", Y), n.replace("{X}", X).replace("{Y}", Y)) for v, y, n in pick(rng, _CHAINS)]
    k = rng.choice([3, 3, 4, 4, 5])
    atoms = chain[:k + 1]
    links = [(i, i + 1) for i in range(k)]
    if rng.random() < 0.4:
        atoms = atoms + [chain[6]]
        links.append((rng.randint(1, k - 1), k + 1))
    order = links[:]
    rng.shuffle(order)
    texts = {l: _if_text(rng, atoms[l[0]][1], atoms[l[1]][1]) for l in links}
    first, last = 0, k
    way = pick(rng, ["forward", "back", "wrong_forward", "wrong_back"])
    fact, target = {"forward": ((first, True), (last, True)), "back": ((last, False), (first, False)),
                    "wrong_forward": ((first, False), (last, False)), "wrong_back": ((last, True), (first, True))}[way]

    def solve(r, ls, fact, target):
        rules = [_imp(atoms, i, j) for i, j in ls]
        prog, expect, mode, fo, po, tt = _settle(r, atoms, rules, [fact], target, flip=False, mode="follows")
        return prog, expect, fo, tt

    def reply(r, fo, fact, tt, ls):
        ft = _lt(atoms[fact[0]], fact[1])
        steps = [atoms[i][1] for i in range(k + 1)]
        whole = all((i, i + 1) in ls for i in range(k))
        if fo and fact[1]:
            return _says(r, f"<Yes|Yes, it follows>: {ft}, <and the rules lead on step by step|and the rules carry that along|so one rule leads to the next>: " + ", so ".join(steps[1:]) + ".", 3) + \
                _says(r, f"Yes. <Following the chain|Step by step> from \"{steps[0]}\", we end at \"{steps[-1]}\".", 3)
        if fo:
            return _says(r, f"<Yes|Yes, it follows>: if {steps[0]}, the rules would lead all the way to \"{steps[-1]}\", and that isn't so.", 3) + \
                _says(r, f"Yes. <Working backwards|Going back along the chain>, each step must be false, right back to the start.", 3)
        if not whole:
            return _says(r, f"<No|No, not any more>: <a link is missing|the chain is broken>, so nothing carries \"{ft}\" through to the end.", 6)
        if fact[1]:
            return _says(r, f"<No|No, it doesn't follow>: the rules only lead <from|forward from> \"{steps[0]}\" towards \"{steps[-1]}\", not back.", 3) + \
                _says(r, f"No. {_cap(ft)}, but <that could have other causes|nothing in the rules leads back from it>.", 3)
        return _says(r, f"<No|No, it doesn't follow>: the rules only say what happens if {steps[0]}; <without it, they leave the rest open|they don't say what happens otherwise>.", 3) + \
            _says(r, f"No. The chain starts with {steps[0]}, and when that is false, the rules say nothing about the rest.", 3)

    prog, expect, fo, tt = solve(rng, links, fact, target)
    rs = [_cap(texts[l]) + "." for l in order]
    if rng.random() < 0.4:
        rules_s = spin(rng, "<Here are the rules|The rules|Some rules|Rules>:") + "\n" + "\n".join(rs) + "\n"
    else:
        rules_s = " ".join(rs)
    fs = _fact_sentence(rng, _lt(atoms[fact[0]], fact[1]))
    q = _question(rng, "follows", tt)
    ask = spin(rng, pick(rng, ["<|||Take these as true.|Here's a chain of rules.>", "<Suppose all of this holds.|We know these things.>"])) + " " + \
        (f"{rules_s} {fs} {q}" if rng.random() < 0.7 else f"{q} {rules_s} {fs}")
    ask = spin(rng, ask) if "\n" not in ask else re.sub(r"\n ", "\n", ask.strip())

    def other_end(r):
        w2 = {"forward": "wrong_back", "back": "wrong_forward", "wrong_forward": "back", "wrong_back": "forward"}[way]
        f2, t2 = {"forward": ((first, True), (last, True)), "back": ((last, False), (first, False)),
                  "wrong_forward": ((first, False), (last, False)), "wrong_back": ((last, True), (first, True))}[w2]
        p2, e2, fo2, tt2 = solve(r, links, f2, t2)
        return Problem(ask=_asks(r, f"<And if|What if> <instead|this time> we knew that {_lt(atoms[f2[0]], f2[1])}? <Would it follow that|Could we be sure that> {tt2}?"),
                       program=p2, expect=e2, say=reply(r, fo2, f2, tt2, links))

    def drop(r):
        gone = r.choice(links[:k])
        rest = [l for l in links if l != gone]
        p2, e2, fo2, tt2 = solve(r, rest, fact, target)
        return Problem(ask=_asks(r, f"<And if|What if> we didn't know that {texts[gone]}? <Would it still follow|Could we still be sure>?"),
                       program=p2, expect=e2, say=reply(r, fo2, fact, tt2, rest))

    return Problem(ask=ask, program=prog, expect=expect, say=reply(rng, fo, fact, tt, links), follow=[other_end, drop])


# ------------------------------------------------------------------------------------------------- reading a rule

_OC = [  # (outcome, condition)
    (("ride", "{X} may ride the bike", "{X} may not ride the bike"), ("helmet", "{X} wears a helmet", "{X} doesn't wear a helmet")),
    (("board", "{X} can board the train", "{X} can't board the train"), ("ticket", "{X} has a ticket", "{X} has no ticket")),
    (("enter", "{X} gets into the club", "{X} doesn't get into the club"), ("member", "{X} is a member", "{X} isn't a member")),
    (("dessert", "{X} gets dessert", "{X} doesn't get dessert"), ("dinner", "{X} finishes dinner", "{X} doesn't finish dinner")),
    (("swim", "the children swim", "the children don't swim"), ("guard", "a lifeguard is on duty", "no lifeguard is on duty")),
    (("login", "{X} can log in", "{X} can't log in"), ("password", "{X} knows the password", "{X} doesn't know the password")),
    (("borrow", "{X} borrows the book", "{X} doesn't borrow the book"), ("card", "{X} has a library card", "{X} has no library card")),
    (("outside", "{X} plays outside", "{X} doesn't play outside"), ("homework", "{X} has done the homework", "{X} hasn't done the homework")),
    (("starts", "the car starts", "the car doesn't start"), ("battery", "the battery is charged", "the battery isn't charged")),
    (("blooms", "the rose blooms", "the rose doesn't bloom"), ("pruned", "the rose was pruned", "the rose wasn't pruned")),
    (("discount", "{X} gets the discount", "{X} doesn't get the discount"), ("student", "{X} shows a student card", "{X} doesn't show a student card")),
    (("walk", "we walk the dog", "we don't walk the dog"), ("dry", "it is dry outside", "it isn't dry outside")),
    (("bonus", "{X} gets a bonus", "{X} doesn't get a bonus"), ("target", "{X} meets the target", "{X} doesn't meet the target")),
    (("extra", "{X} gets an extra turn", "{X} doesn't get an extra turn"), ("double", "{X} rolls a double", "{X} doesn't roll a double")),
]

_UNLESS = [  # (exception, what happens otherwise)
    (("rain", "it rains", "it doesn't rain"), ("outside", "we eat outside", "we don't eat outside")),
    (("cold", "{X} has a cold", "{X} doesn't have a cold"), ("swims", "{X} goes swimming", "{X} doesn't go swimming")),
    (("busy", "the shop is busy", "the shop isn't busy"), ("quick", "{X} is served quickly", "{X} isn't served quickly")),
    (("jammed", "the printer jams", "the printer doesn't jam"), ("ready", "the tickets are ready", "the tickets aren't ready")),
    (("cancelled", "the ferry is cancelled", "the ferry isn't cancelled"), ("island", "we reach the island today", "we don't reach the island today")),
    (("oversleeps", "{X} oversleeps", "{X} doesn't oversleep"), ("early", "{X} catches the early bus", "{X} doesn't catch the early bus")),
    (("broken", "the oven breaks", "the oven doesn't break"), ("cake", "the cake is ready by lunch", "the cake isn't ready by lunch")),
    (("muddy", "the dog is muddy", "the dog isn't muddy"), ("sofa", "the dog sleeps on the sofa", "the dog doesn't sleep on the sofa")),
    (("down", "the wifi is down", "the wifi isn't down"), ("online", "the class meets online", "the class doesn't meet online")),
    (("storm", "there's a storm", "there's no storm"), ("fair", "the fair opens", "the fair doesn't open")),
    (("puncture", "{X} gets a puncture", "{X} doesn't get a puncture"), ("cycles", "{X} cycles to work", "{X} doesn't cycle to work")),
    (("injured", "{X} is injured", "{X} isn't injured"), ("plays", "{X} plays on Saturday", "{X} doesn't play on Saturday")),
]


def _atoms_of(rng, pool):
    X = pick(rng, NAMES)
    return [(v, y.replace("{X}", X), n.replace("{X}", X)) for v, y, n in pick(rng, pool)]


def _spec(atoms, kind, text):
    """A rule over atoms 0 and 1: (text, Veri, test, why(fact) -> reason). kinds: 01 (0 -> 1), 10 (1 -> 0), iff,
    unless (not 0 -> 1)."""
    v0, v1 = atoms[0][0], atoms[1][0]
    if kind == "iff":
        why = lambda f, t: (f"the rule works both ways, so \"{atoms[0][1]}\" and \"{atoms[1][1]}\" are both true or both false"  # noqa: E731
                            f"<|, and here {f}>")
        return text, f"({v0} = {v1})", lambda m: m[v0] == m[v1], why
    a, b = {"01": ((0, True), (1, True)), "10": ((1, True), (0, True)), "unless": ((0, False), (1, True)),
            "c_no": ((1, True), (0, False))}[kind]
    veri = f"({_lv(atoms[a[0]], a[1])} implies {_lv(atoms[b[0]], b[1])})"
    test = lambda m: (not m[atoms[a[0]][0]] == a[1]) or m[atoms[b[0]][0]] == b[1]  # noqa: E731
    ta, tb = _lt(atoms[a[0]], a[1]), _lt(atoms[b[0]], b[1])

    def why(f, t):
        fl = next(l for l in _LITS if _lt(atoms[l[0]], l[1]) == f)
        k = _classify(a, b, fl)
        means = f"<it means|the rule means|that means> \"if {ta}, then {tb}\""
        return means + {"mp": f", and {f}", "mt": f", and {f}",
                        "ac": f"; knowing that {f} doesn't settle whether {atoms[a[0]][1]}",
                        "da": f", which says nothing about what happens when {f}"}[k]
    return text, veri, test, why


def _read_problem(r, atoms, spec, fact, flip=True):
    text, veri, test, why = spec
    other = 1 - fact[0]
    prog, expect, mode, fo, po, tt = _settle(r, atoms, [(veri, test)], [fact], (other, True), flip)
    ft = _lt(atoms[fact[0]], fact[1])
    w = spin(r, why(ft, tt))
    return prog, expect, mode, fo, po, tt, ft, w[:1].lower() + w[1:]


_LITS = [(0, True), (0, False), (1, True), (1, False)]


def _reading_family(rng, atoms, forms, alt_forms, lead):
    """forms / alt_forms: (template over {o} {c}, kind); the follow-up asks with a form from alt_forms."""
    o, c = atoms[0][1], atoms[1][1]
    names = dict(o=o, c=c, no=atoms[0][2], nc=atoms[1][2])
    tmpl, kind = pick(rng, forms)
    spec = _spec(atoms, kind, tmpl.format(**names))
    fact = pick(rng, _LITS)
    prog, expect, mode, fo, po, tt, ft, why = _read_problem(rng, atoms, spec, fact)
    rule_s = spin(rng, pick(rng, [f"{_cap(spec[0])}.", f"{lead} {spec[0]}.", f"<The rule is|Rule>: {spec[0]}.",
                                  f"\"{_cap(spec[0])}.\" That's the rule."]))
    ask = _compose(rng, [rule_s, _fact_sentence(rng, ft)], _question(rng, mode, tt))

    def other_form(r):
        t2, k2 = pick(r, [f for f in alt_forms if f[0] != tmpl])
        s2 = _spec(atoms, k2, t2.format(**names))
        p2, e2, m2, fo2, po2, tt2, ft2, why2 = _read_problem(r, atoms, s2, fact)
        return Problem(ask=_asks(r, f"<And if|What if> the rule said \"{s2[0]}\" instead? " + _question(r, m2, tt2)),
                       program=p2, expect=e2, say=_verdict(r, m2, fo2, po2, tt2, why2))

    def other_fact(r):
        f2 = pick(r, [l for l in _LITS if l != fact])
        p2, e2, m2, fo2, po2, tt2, ft2, why2 = _read_problem(r, atoms, spec, f2)
        return Problem(ask=_asks(r, f"<<Suppose instead|Say instead|Now suppose> that {ft2}.|And if we knew instead that {ft2}?|"
                                    f"What if {ft2} instead?> " + _question(r, m2, tt2)),
                       program=p2, expect=e2, say=_verdict(r, m2, fo2, po2, tt2, why2))

    return Problem(ask=ask, program=prog, expect=expect, say=_verdict(rng, mode, fo, po, tt, why),
                   follow=[other_form, other_fact])


_ONLY_IF = [("{o} only if {c}", "01"), ("{o} only when {c}", "01")]
_IF_READ = [("{o} if {c}", "10"), ("{o} whenever {c}", "10"), ("{o} provided that {c}", "10"), ("{o} as long as {c}", "10")]


@family("conditionals", 3)
def only_if_reading(rng):
    atoms = _atoms_of(rng, _OC)
    forms = _ONLY_IF if rng.random() < 0.55 else _IF_READ
    return _reading_family(rng, atoms, forms, _ONLY_IF + _IF_READ, "<The rule|The notice|The sign> says that")


@family("conditionals", 3)
def unless_reading(rng):
    atoms = _atoms_of(rng, _UNLESS)
    forms = [("unless {o}, {c}", "unless"), ("{c} unless {o}", "unless"), ("{c}, unless {o}", "unless")]
    alt = [("if {no}, {c}", "unless"), ("{c} only if {no}", "c_no")]
    return _reading_family(rng, atoms, forms, alt, "<We agreed|The plan is|I was told> that")


@family("conditionals", 2)
def exactly_when(rng):
    atoms = _atoms_of(rng, _OC)
    iff = [("{o} if and only if {c}", "iff"), ("{o} exactly when {c}", "iff"), ("{o} when {c}, and only then", "iff")]
    one = [("{o} if {c}", "10"), ("{o} only if {c}", "01")]
    first, alt = (iff, one) if rng.random() < 0.5 else (one, iff)
    return _reading_family(rng, atoms, first, alt, "<The rule|The notice|The sign> says that")


# ------------------------------------------------------------------------------------------------- promises

_PROMISES = [
    ("{P} told {X}", "if you tidy your room, I'll take you to the park", "{X} tidied the room", "{X} didn't tidy the room",
     "{P} took {X} to the park", "{P} didn't take {X} to the park", "{P}"),
    ("{X}'s boss, {P}, said", "if you finish the report by Friday, you can take Monday off", "{X} finished the report by Friday",
     "{X} didn't finish the report by Friday", "{X} got Monday off", "{X} didn't get Monday off", "{P}"),
    ("Coach {P} told {X}", "if you score today, I'll buy you an ice cream", "{X} scored", "{X} didn't score",
     "{P} bought {X} an ice cream", "{P} didn't buy {X} an ice cream", "the coach"),
    ("{P} promised {X}", "if you water my plants while I'm away, I'll bring you a present", "{X} watered the plants",
     "{X} didn't water the plants", "{P} brought {X} a present", "{P} didn't bring {X} a present", "{P}"),
    ("An online shop promised {X}", "if your parcel arrives late, we'll refund the postage", "the parcel arrived late",
     "the parcel arrived on time", "the shop refunded the postage", "the shop didn't refund the postage", "the shop"),
    ("{P} said to {X}", "if you walk the dog, you can choose the film tonight", "{X} walked the dog", "{X} didn't walk the dog",
     "{X} chose the film", "{X} didn't get to choose the film", "{P}"),
    ("{P} promised {X}", "if it rains tomorrow, I'll drive you to school", "it rained", "it didn't rain",
     "{P} drove {X} to school", "{P} didn't drive {X} to school", "{P}"),
    ("The garden centre told {X}", "if the tree dies within a year, we'll replace it", "the tree died within a year",
     "the tree didn't die", "the garden centre replaced it", "the garden centre didn't replace it", "the garden centre"),
    ("{P} told the class", "if everyone hands in the homework, there will be no test on Friday", "everyone handed in the homework",
     "not everyone handed in the homework", "there was no test on Friday", "there was a test on Friday", "{P}"),
    ("The game shop told {X}", "if you bring back your old console, you get money off the new one", "{X} brought back the old console",
     "{X} didn't bring back the old console", "{X} got money off", "{X} didn't get money off", "the shop"),
]


@family("conditionals", 3)
def promise_kept(rng):
    P, X = people(rng, 2)
    who, promise, dy, dn, gy, gn, by = [s.replace("{P}", P).replace("{X}", X) for s in pick(rng, _PROMISES)]
    case = (True, False) if rng.random() < 0.45 else pick(rng, [(True, True), (False, True), (False, False)])
    ask_broken = rng.random() < 0.5

    def facts(d, g):
        return (dy if d else dn), (gy if g else gn)

    def reply(r, d, g, broken_q):
        fd, fg = facts(d, g)
        broken = d and not g
        head = ("<Yes|Yes, it was broken>" if broken else "<No|No, it wasn't broken>") if broken_q else \
            ("<Yes|Yes, it was kept>" if not broken else "<No|No, it was broken>")
        why = {(True, False): f"{fd}, <and yet|but> {fg}<.|; that's the one case the promise rules out.>",
               (True, True): f"{fd}, and {fg}, just as promised.",
               (False, True): f"the promise only says what happens if <the condition is met|the first part comes true>; {fd}, so {fg[0].lower() + fg[1:]} doesn't break it.",
               (False, False): f"{fd}, so the promise never came into play."}[(d, g)]
        return _says(r, f"{head}: {why}", 4) + _says(r, f"{_cap(why)} So {'it was broken' if broken else 'it was kept'}.", 2)

    def prog(d, g, broken_q):
        return (f"-- did: {dy}; got: {gy}\nlet did = {_tf(d)}\nlet got = {_tf(g)}\n"
                + ("answer not (did implies got)" if broken_q else "answer did implies got"))

    def expect(d, g, broken_q):
        return _tf((d and not g) if broken_q else (not d or g))

    fd, fg = facts(*case)
    q = pick(rng, [f"Did {by} break the promise?", f"Was the promise broken?", f"Did {by} keep the promise?",
                   f"Was the promise kept?", f"Can {X} say the promise was broken?", f"Did {by} keep their word?"])
    broken_q = "broken" in q
    story = pick(rng, [f"{fd}, and {fg}.", f"In the end, {fd} and {fg}.", f"What happened: {fd}, and {fg}.",
                       f"{_cap(fd)}. {_cap(fg)}."])
    told = spin(rng, pick(rng, [f"{who}: \"{_cap(promise)}.\"", f"{who}, \"{_cap(promise)}.\"", f"\"{_cap(promise)},\" was what {by} said to {X}."]))
    ask = spin(rng, pick(rng, [f"{told} {_cap(story)} {q}", f"{q} {told} {_cap(story)}",
                                f"<Here's what happened.|A question about a promise.> {told} {_cap(story)} {q}"]))

    def change(r):
        d2, g2 = pick(r, [c for c in [(True, False), (True, True), (False, True), (False, False)] if c != case])
        fd2, fg2 = facts(d2, g2)
        bq = r.random() < 0.5
        q2 = "Was it broken then?" if bq else "Was it kept then?"
        return Problem(ask=_asks(r, f"<And if|What if|Suppose instead> {fd2} and {fg2}? {q2}"), program=prog(d2, g2, bq),
                       expect=expect(d2, g2, bq), say=reply(r, d2, g2, bq))

    def which(r):
        return Problem(ask=_asks(r, "<So in which case would the promise be broken?|When exactly would it count as broken?|"
                                    "Which outcome breaks a promise like that?>"),
                       program=f"-- did: {dy}; got: {gy}\nanswer find did, got in [true, false] where not (did implies got)",
                       expect="did = true, got = false",
                       say=_says(r, f"<Only one case|Just one|Only this>: {dy} <and|but> {gn}<.|; every other outcome keeps it.>", 4))

    return Problem(ask=ask, program=prog(*case, broken_q), expect=expect(*case, broken_q),
                   say=reply(rng, *case, broken_q), follow=[change, which])


# ------------------------------------------------------------------------------------------------- spotting a slip

_FORMS4 = {"mp": ((0, True), (1, True)), "mt": ((1, False), (0, False)), "ac": ((1, True), (0, True)),
           "da": ((0, False), (1, False))}  # premise fact, conclusion, for the rule 0 -> 1


def _slip_say(r, kind, atoms, N):
    a, na, b, nb = atoms[0][1], atoms[0][2], atoms[1][1], atoms[1][2]
    if kind == "mp":
        return _says(r, f"<Yes|Yes, it's sound>: the rule says that if {a}, {b}, and we're told that {a}.", 3) + \
            _says(r, "<Yes, that's valid|It's valid>: it's the rule applied straight on.", 2)
    if kind == "mt":
        return _says(r, f"<Yes|Yes, it's sound>: if {a}, then {b}; <since|as> {nb}, it can't be that {a}.", 3) + \
            _says(r, "<Yes, that's valid|It's valid>: <if the result is missing, the cause must be missing too|no result, so no cause>.", 2)
    if kind == "ac":
        return _says(r, f"<No|No, it isn't sound>: <that turns the rule round|that's reading the rule backwards>. The rule says what follows if {a}, but it can be that {b} for <another reason|some other reason>.", 3) + \
            _says(r, f"No. {N} <reasons backwards|has the rule the wrong way round>: knowing the result doesn't tell us the cause.", 2)
    return _says(r, f"<No|No, it isn't sound>: the rule only says what happens if {a}. When {na}, it says nothing, so it can still be that {b}.", 3) + \
        _says(r, f"No. {N} <assumes|takes it> that <no cause means no result|without the first part the second can't happen>, but the rule doesn't say that.", 2)


@family("conditionals", 3)
def spot_the_slip(rng):
    atoms = _draw_pair(rng)
    N = pick(rng, [n for n in NAMES if n not in " ".join(a[1] for a in atoms)])
    kind = pick(rng, ["mp", "mt"]) if rng.random() < 0.5 else pick(rng, ["ac", "da"])

    def parts(k):
        f, c = _FORMS4[k]
        return _lt(atoms[f[0]], f[1]), _lt(atoms[c[0]], c[1]), f, c

    def prog(k):
        f, c = _FORMS4[k]
        return (_note(atoms) + f"answer all {atoms[0][0]}, {atoms[1][0]} in [true, false]: "
                f"(({atoms[0][0]} implies {atoms[1][0]}) and {_lv(atoms[f[0]], f[1])}) implies {_lv(atoms[c[0]], c[1])}")

    fact, concl, _, _ = parts(kind)
    rule = _if_text(rng, atoms[0][1], atoms[1][1])
    speech = pick(rng, [f"\"{_cap(rule)}. {_cap(fact)}, so {concl}.\"", f"\"{_cap(fact)}. And {rule}. So {concl}.\"",
                        f"\"{_cap(rule)}, and {fact}. That means {concl}.\""])
    who = pick(rng, [f"{N} says:", f"{N} reasons like this:", f"{N} argues:", f"My friend {N} said:", f"{N} wrote:"])
    q = pick(rng, [f"Is {N}'s reasoning sound?", f"Is that valid?", f"Does {N}'s conclusion follow?",
                   f"Is {N} right to conclude that?", f"Is this good reasoning?", f"Does {N} reason correctly?"])
    valid = kind in ("mp", "mt")
    expect = _tf(valid)
    say = _slip_say(rng, kind, atoms, N)
    ask = spin(rng, pick(rng, [f"{who} {speech} {q}", f"{q} {who} {speech}", f"<Check this reasoning.|Logic check.> {who} {speech} {q}"]))

    def other(r):
        k2 = pick(r, [k for k in _FORMS4 if (k in ("mp", "mt")) != valid])
        f2, c2, _, _ = parts(k2)
        return Problem(ask=_asks(r, f"<And if|What if> {N} had said instead: \"{_cap(f2)}, so {c2}\"? <Sound?|Would that be valid?|Would that follow?>"),
                       program=prog(k2), expect=_tf(k2 in ("mp", "mt")), say=_slip_say(r, k2, atoms, N))

    def possible(r):
        f, c = _FORMS4[kind]
        fo, po = _judge(atoms, [lambda m: (not m[atoms[0][0]]) or m[atoms[1][0]], lambda m: m[atoms[f[0]][0]] == f[1]],
                        lambda m: m[atoms[c[0]][0]] == c[1])
        return Problem(ask=_asks(r, f"<But|And> is it at least possible that {concl}?"),
                       program=_logic_prog(atoms, [f"({atoms[0][0]} implies {atoms[1][0]})", _lv(atoms[f[0]], f[1])],
                                           _lv(atoms[c[0]], c[1]), "possible"),
                       expect=_tf(po), say=_verdict(r, "possible", fo, po, concl, "it fits both the rule and the fact"))

    return Problem(ask=ask, program=prog(kind), expect=expect, say=say, follow=[other, possible])


# ------------------------------------------------------------------------------------------------- small worlds of yes/no choices

_WORLDS = {
    "guests": dict(items="people", intro="<Who comes to the party?|Some friends are invited to dinner.|We're planning a party.>",
                   yes="{x} comes", no="{x} doesn't come", never="{x} and {y} never both come",
                   least="at least one of {x} and {y} comes", same="{x} and {y} come together or not at all",
                   what="arrangements", unit="arrangement", q="<Who comes?|Who's coming, and who isn't?|Who will be there?>", one="who comes"),
    "team": dict(items="people", intro="<A coach is picking players.|The team for Saturday is being picked.|We're choosing who plays.>",
                 yes="{x} plays", no="{x} sits out", never="{x} and {y} never both play",
                 least="at least one of {x} and {y} plays", same="{x} and {y} either both play or both sit out",
                 what="line-ups", unit="line-up", q="<Who plays?|Who's in the team, and who sits out?|Who's playing?>", one="who plays"),
    "switches": dict(items=["red", "green", "blue", "yellow", "white"], intro="<A panel has some switches.|There's a board of light switches.|A machine has a row of switches.>",
                     yes="the {x} switch is on", no="the {x} switch is off", never="the {x} and {y} switches are never both on",
                     least="at least one of the {x} and {y} switches is on", same="the {x} and {y} switches are either both on or both off",
                     what="settings", unit="setting", q="<Which switches are on?|Which are on and which are off?|What's the setting of each switch?>", one="which switches are on"),
    "pizza": dict(items=["olives", "ham", "mushrooms", "peppers", "onions", "pineapple"], intro="<We're ordering a pizza.|Choosing pizza toppings.|A pizza is being made.>",
                  yes="the pizza has {x}", no="the pizza has no {x}", never="the pizza never has both {x} and {y}",
                  least="the pizza has {x} or {y}, or both", same="the pizza has both {x} and {y} or neither",
                  what="pizzas", unit="pizza", q="<Which toppings does the pizza have?|What's on the pizza?|Which toppings go on?>", one="which toppings go on"),
    "packing": dict(items=["tent", "stove", "rope", "torch", "kettle", "blanket"], intro="<We're packing for a trip.|Packing the car for camping.|What goes in the bag?>",
                    yes="we pack the {x}", no="we don't pack the {x}", never="we never pack both the {x} and the {y}",
                    least="we pack the {x} or the {y}, or both", same="we pack both the {x} and the {y} or neither",
                    what="ways to pack it", unit="way to pack", q="<What do we pack?|What goes in, and what stays home?|What ends up in the bag?>", one="what we pack"),
    "garden": dict(items=["mint", "basil", "beans", "peas", "kale", "leeks"], intro="<We're planning the vegetable bed.|What do we plant this spring?|Planning a small garden.>",
                   yes="we plant {x}", no="we don't plant {x}", never="we never plant both {x} and {y}",
                   least="we plant {x} or {y}, or both", same="we plant both {x} and {y} or neither",
                   what="plans", unit="plan", q="<What do we plant?|Which of them do we plant?|What goes in the bed?>", one="what we plant"),
}


def _world(rng, k, kinds=None):
    """A world of k yes/no choices: (spec, names, atoms)."""
    w = _WORLDS[pick(rng, kinds or list(_WORLDS))]
    names = people(rng, k) if w["items"] == "people" else rng.sample(w["items"], k)
    atoms = [(_ident(n), w["yes"].format(x=n), w["no"].format(x=n)) for n in names]
    return w, names, atoms


def _ident(name: str) -> str:
    return re.sub(r"[^a-z0-9]+", "_", name.lower()).strip("_")


def _statement(rng, w, names, atoms, i, j, kind=None):
    """A statement between choices i and j: (text, Veri, test)."""
    kind = kind or pick(rng, ["if", "if", "if", "never", "least", "same"])
    vi, vj = atoms[i][0], atoms[j][0]
    if kind == "if":
        pi, pj = rng.random() < 0.8, rng.random() < 0.6
        text = _if_text(rng, _lt(atoms[i], pi), _lt(atoms[j], pj))
        return text, f"({_lv(atoms[i], pi)} implies {_lv(atoms[j], pj)})", \
            lambda m: (m[vi] != pi) or (m[vj] == pj)
    if kind == "never":
        return w["never"].format(x=names[i], y=names[j]), f"not ({vi} and {vj})", lambda m: not (m[vi] and m[vj])
    if kind == "least":
        return w["least"].format(x=names[i], y=names[j]), f"({vi} or {vj})", lambda m: m[vi] or m[vj]
    return w["same"].format(x=names[i], y=names[j]), f"({vi} = {vj})", lambda m: m[vi] == m[vj]


def _fact(atoms, i, pos):
    v = atoms[i][0]
    return _lt(atoms[i], pos), _lv(atoms[i], pos), lambda m: m[v] == pos


def _fits(atoms, stmts):
    return [m for m in _models(atoms) if all(s[2](m) for s in stmts)]


def _listing(rng, stmts, numbered=None) -> str:
    texts = [_cap(s[0]) + "." for s in stmts]
    numbered = rng.random() < 0.4 if numbered is None else numbered
    if numbered:
        return "\n" + "\n".join(f"{k}. {t}" for k, t in enumerate(texts, 1)) + "\n"
    return " ".join(texts)


def _solution(atoms, m) -> str:
    return ", ".join(f"{a[0]} = {_tf(m[a[0]])}" for a in atoms)


def _describe(atoms, m) -> str:
    return and_list([_lt(a, m[a[0]]) for a in atoms])


@family("conditionals", 2)
def can_all_hold(rng):
    want = rng.random() < 0.5
    while True:
        w, names, atoms = _world(rng, 3)
        n = rng.choice([3, 4])
        stmts = []
        for _ in range(n):
            if rng.random() < 0.25 and not any(st[1].count(" ") < 2 for st in stmts):
                i = rng.randrange(3)
                stmts.append(_fact(atoms, i, rng.random() < 0.6))
            else:
                i, j = rng.sample(range(3), 2)
                stmts.append(_statement(rng, w, names, atoms, i, j))
        if len({s[0] for s in stmts}) < n:
            continue
        fit = _fits(atoms, stmts)
        if bool(fit) == want and len(fit) <= 3:
            break
    bs = ", ".join(a[0] for a in atoms) + " in [true, false]"
    cond = " and ".join(s[1] for s in stmts)
    prog = f"answer some {bs}: {cond}"
    lst = _listing(rng, stmts)
    q = pick(rng, ["Can all of these be true at once?", "Can these statements all hold together?",
                   "Is there any way all of them are true?", "Do these fit together, or do they contradict each other?",
                   "Can every one of these be true at the same time?", "Is this set of statements consistent?"])
    intro = spin(rng, w["intro"])
    ask = (f"{intro} {lst} {q}" if rng.random() < 0.6 else f"{q} {lst}").strip()
    ask = re.sub(r" *\n *", "\n", re.sub(r" +", " ", ask))
    if want:
        say = _says(rng, "<Yes|Yes, they can>: at least one <case|way things could go> fits all of them<.|, so they don't contradict each other.>", 4) + \
            _says(rng, "<Yes, they're consistent|They fit together>: <there's a case|some case> where every one holds.", 2)
    else:
        say = _says(rng, "<No|No, they can't>: <whichever way you try|in every case>, at least one of them fails.", 4) + \
            _says(rng, "<They contradict each other|They don't fit together>: no case makes all of them true.", 2)

    def example(r):
        sols = "; ".join(_solution(atoms, m) for m in fit)
        many = len(fit) > 1
        return Problem(ask=_asks(r, "<Give me a case where they all hold.|What would such a case look like?|Show me one way it could be.|Which case fits them all?>"),
                       program=f"answer find {bs}\n  where {cond}", expect=sols,
                       say=_says(r, f"<{'One way' if many else 'The only way'}|{'For example' if many else 'Only this'}>: {_describe(atoms, fit[0])}.", 3)
                       + ([spin(r, f"There are {len(fit)} ways; one is that {_describe(atoms, fit[0])}.")] if many else
                          [spin(r, f"Just one case fits: {_describe(atoms, fit[0])}.")]))

    def drop(r):
        k = r.randrange(n)
        rest = stmts[:k] + stmts[k + 1:]
        ok = bool(_fits(atoms, rest))
        return Problem(ask=_asks(r, f"<And if we dropped|What if we left out|Without> the statement that {stmts[k][0]}<, could the rest all be true|? Could the others all hold>?"),
                       program=f"answer some {bs}: " + " and ".join(s[1] for s in rest), expect=_tf(ok),
                       say=_says(r, "<Yes|Yes, then they can>: <some case fits the rest|the others fit together>." if ok else
                                 "<No|Still no>: the others <contradict each other on their own|still can't all hold>.", 4))

    return Problem(ask=ask, program=prog, expect=_tf(want), say=say, follow=[example] if want else [drop])


def _units(w, n) -> str:
    one = w["unit"]
    many = "ways to pack" if one == "way to pack" else one + "s"
    return plural(n, one, many)


@family("conditionals", 2)
def count_allowed(rng):
    while True:
        k = rng.choice([3, 3, 4])
        w, names, atoms = _world(rng, k)
        pairs = list(itertools.combinations(range(k), 2))
        stmts = [_statement(rng, w, names, atoms, *(rng.sample(p, 2))) for p in rng.sample(pairs, rng.choice([2, 3]))]
        if len({s[0] for s in stmts}) < len(stmts):
            continue
        n = len(_fits(atoms, stmts))
        if 1 <= n < 2 ** k:
            break
    bs = ", ".join(a[0] for a in atoms) + " in [true, false]"

    def prog(st):
        return f"answer count {bs}\n  where " + "\n    and ".join(s[1] for s in st)

    def reply(r, m, rest=""):
        u = _units(w, m)
        are, fit = ("is", "fits") if m == 1 else ("are", "fit")
        return _says(r, f"<{_cap(u)}|There {are} {u}|{m} in all|{_cap(u)} {are} allowed>{rest}.", 4) + \
            _says(r, f"<Only|Just|Exactly> {u} {fit} <the rules|every rule>.", 2)

    items = (f"the {and_list(names)} switches" if w["unit"] == "setting" else
             and_list(["the " + x for x in names]) if w["unit"] == "way to pack" else and_list(names))
    lst = _listing(rng, stmts)
    what = w["what"]
    q = pick(rng, [f"How many {what} are allowed?", f"How many different {what} follow all the rules?",
                   f"In how many ways can it go?", f"Count the {what} that break none of the rules.",
                   f"How many {what} are possible?"])
    head = spin(rng, w["intro"]) + " " + spin(rng, f"<The choices are about|It's about|We're deciding on> {items}.")
    rules_lead = spin(rng, "<The rules:|Rules:|There are some rules.|We have these rules:>")
    ask = f"{head} {rules_lead} {lst} {q}" if rng.random() < 0.7 else f"{q} {head} {rules_lead} {lst}"
    ask = re.sub(r" *\n *", "\n", re.sub(r" +", " ", ask)).strip()
    n = len(_fits(atoms, stmts))

    def fixed(r):
        i = r.randrange(k)
        pos = r.random() < 0.5
        f = _fact(atoms, i, pos)
        m = len(_fits(atoms, stmts + [f]))
        return Problem(ask=_asks(r, f"<And if|What if> we know that {f[0]}? How many then?"),
                       program=prog(stmts + [f]), expect=str(m),
                       say=reply(r, m) if m else _says(r, "<None|Not one>: the rules don't allow that at all.", 3))

    def extra(r):
        while True:
            i, j = r.sample(range(k), 2)
            s2 = _statement(r, w, names, atoms, i, j)
            if s2[0] not in [s[0] for s in stmts]:
                break
        m = len(_fits(atoms, stmts + [s2]))
        return Problem(ask=_asks(r, f"<And if we add the rule|What if there's one more rule|Add one more rule> that {s2[0]}<.|?> How many <are left|then>?"),
                       program=prog(stmts + [s2]), expect=str(m),
                       say=reply(r, m) if m else _says(r, "<None|Not one>: with that rule added, nothing fits.", 3))

    return Problem(ask=ask, program=prog(stmts), expect=str(n), say=reply(rng, n), follow=[fixed, extra])


@family("conditionals", 2)
def who_must_come(rng):
    while True:
        k = rng.choice([3, 3, 4])
        w, names, atoms = _world(rng, k)
        stmts = []
        for _ in range(8):
            if rng.random() < 0.25 and sum(st[1].count(" ") < 2 for st in stmts) < 1:
                stmts.append(_fact(atoms, rng.randrange(k), rng.random() < 0.6))
            else:
                stmts.append(_statement(rng, w, names, atoms, *rng.sample(range(k), 2)))
            if len({s[0] for s in stmts}) < len(stmts):
                stmts.pop()
            fit = _fits(atoms, stmts)
            if len(fit) <= 1:
                break
        if len(fit) == 1 and len(stmts) <= 5:
            break
    m = fit[0]
    bs = ", ".join(a[0] for a in atoms) + " in [true, false]"
    cond = "\n    and ".join(s[1] for s in stmts)
    prog = f"answer find {bs}\n  where {cond}"
    lst = _listing(rng, stmts)
    q = spin(rng, w["q"])
    head = spin(rng, w["intro"])
    ask = f"{head} {lst} {q}" if rng.random() < 0.7 else f"{q} {head} {lst}"
    ask = re.sub(r" *\n *", "\n", re.sub(r" +", " ", ask)).strip()
    say = _says(rng, f"<Only one way fits|Everything is fixed|It all comes out one way>: {_describe(atoms, m)}.", 4) + \
        _says(rng, f"{_cap(_describe(atoms, m))}<.|; that's the only case that fits.>", 2)

    def drop(r):
        i = r.randrange(len(stmts))
        rest = stmts[:i] + stmts[i + 1:]
        n2 = len(_fits(atoms, rest))
        return Problem(ask=_asks(r, f"<And if we didn't know|What if nobody had told us|Without the rule> that {stmts[i][0]}<, how many| — how many> {w['what']} would fit?"),
                       program=f"answer count {bs}\n  where " + "\n    and ".join(s[1] for s in rest), expect=str(n2),
                       say=_says(r, f"<{_cap(_units(w, n2))}|Then {_units(w, n2)}> would fit<.| instead of just one.>", 4) if n2 > 1 else
                       _says(r, "<Still just one|Still only 1>: <the other rules fix it on their own|that rule wasn't needed>.", 4))

    return Problem(ask=ask, program=prog, expect=_solution(atoms, m), say=say, follow=[drop])


# ------------------------------------------------------------------------------------------------- the same rule in other words

_SAME = {  # text over p, q, np, nq; Veri over P, Q; test
    "conv": ("if {q}, then {p}", "({Q} implies {P})", lambda p, q: (not q) or p),
    "inv": ("if {np}, then {nq}", "((not {P}) implies (not {Q}))", lambda p, q: p or not q),
    "contra": ("if {nq}, then {np}", "((not {Q}) implies (not {P}))", lambda p, q: q or not p),
    "or": ("{np}, or {q}, or both", "((not {P}) or {Q})", lambda p, q: (not p) or q),
    "and": ("{p} and {q}", "({P} and {Q})", lambda p, q: p and q),
    "onlyif": ("{p} only if {q}", "({P} implies {Q})", lambda p, q: (not p) or q),
    "qonlyif": ("{q} only if {p}", "({Q} implies {P})", lambda p, q: (not q) or p),
}
_SAME_WHY = {"conv": "turns the rule round, which changes the meaning",
             "inv": "denies both parts without turning it round, which changes the meaning",
             "contra": "turns it round and denies both parts, which keeps the meaning",
             "or": "says the same: the only case the rule rules out is {p} with {nq}",
             "and": "claims both happen, which the rule never says",
             "onlyif": "is the same rule with \"only if\"", "qonlyif": "puts \"only if\" the wrong way round"}


def _same_cases(p, q, k1, k2=None):
    """Whether form k1 agrees with the rule (or with form k2) in every case."""
    f1 = _SAME[k1][2]
    f2 = _SAME[k2][2] if k2 else (lambda a, b: (not a) or b)
    return all(f1(a, b) == f2(a, b) for a, b in itertools.product([True, False], repeat=2))


@family("conditionals", 2)
def same_meaning(rng):
    atoms = _draw_pair(rng)
    (P, p, np_), (Q, q, nq) = atoms
    keys = ["conv", "inv", "contra"] if rng.random() < 0.55 else rng.sample(list(_SAME), rng.choice([3, 4]))
    rng.shuffle(keys)
    labels = "abcd"[:len(keys)]
    fill = dict(p=p, q=q, np=np_, nq=nq, P=P, Q=Q)
    texts = {lab: _cap(_SAME[k][0].format(**fill)) for lab, k in zip(labels, keys)}
    good = [lab for lab, k in zip(labels, keys) if _same_cases(p, q, k)]
    rule = f"if {p}, then {q}"

    def eqv(k):
        return f"({P} implies {Q}) = {_SAME[k][1].format(**fill)}"

    prog = (_note(atoms) + "answer (" + ",\n  ".join(f"{lab}: all {P}, {Q} in [true, false]: {eqv(k)}" for lab, k in zip(labels, keys)) + ")")
    expect = "(" + ", ".join(f"{lab}: {_tf(lab in good)}" for lab in labels) + ")"
    if rng.random() < 0.5:
        opts = "\n" + "\n".join(f"({lab}) {texts[lab]}." for lab in labels) + "\n"
    else:
        opts = " " + " ".join(f"({lab}) {texts[lab]}." for lab in labels) + " "
    q1 = pick(rng, [f"Which of these says the same as \"{_cap(rule)}\"?", f"Which of these means the same as the rule \"{_cap(rule)}\"?",
                    f"\"{_cap(rule)}.\" Which of the following say exactly the same thing?",
                    f"Take the rule \"{_cap(rule)}.\" Which of these is just another way of saying it?"])
    ask = (f"{q1}{opts}" if rng.random() < 0.6 else f"<Here are some sentences.|Look at these.>{opts}{q1}").strip()
    ask = re.sub(r" *\n *", "\n", spin(rng, ask) if "\n" not in ask else ask.replace("<Here are some sentences.|Look at these.>", pick(rng, ["Here are some sentences.", "Look at these."])))
    bad = [lab for lab in labels if lab not in good]
    k_of = dict(zip(labels, keys))
    why_bad = f"({bad[0]}) {_SAME_WHY[k_of[bad[0]]].format(**fill)}" if bad else ""
    if not good:
        say = _says(rng, f"<None of them|Not one of them> <does|says the same>: {why_bad}<.|, and the others change the meaning too.>", 4)
    elif len(good) == 1:
        g = good[0]
        say = _says(rng, f"<Only|Just> ({g})<.|: it {_SAME_WHY[k_of[g]].format(**fill)}.>", 3) + \
            _says(rng, f"({g}) does<.|; {why_bad}.>" if bad else f"({g}) does.", 3)
    else:
        say = _says(rng, f"{and_list(['(' + g + ')' for g in good])} <do|say the same>" + (f"<.|; {why_bad}.>" if bad else "."), 6)

    def pair(r):
        l1, l2 = r.sample(labels, 2)
        same = _same_cases(p, q, k_of[l1], k_of[l2])
        f1, f2 = _SAME[k_of[l1]][1].format(**fill), _SAME[k_of[l2]][1].format(**fill)
        return Problem(ask=_asks(r, f"<And do|Do> ({l1}) and ({l2}) say the same as each other?"),
                       program=_note(atoms) + f"answer all {P}, {Q} in [true, false]: {f1} = {f2}", expect=_tf(same),
                       say=_says(r, "<Yes|Yes, they do>: they are true in exactly the same cases." if same else
                                 "<No|No, they don't>: there is a case where one holds and the other doesn't.", 4))

    def onlyif(r):
        k = pick(r, ["onlyif", "qonlyif"])
        t = _SAME[k][0].format(**fill)
        same = _same_cases(p, q, k)
        return Problem(ask=_asks(r, f"<And what about|What about|And> \"{_cap(t)}\"? <Same as the rule?|Does that say the same as the rule?>"),
                       program=_note(atoms) + f"answer all {P}, {Q} in [true, false]: {eqv(k)}", expect=_tf(same),
                       say=_says(r, f"<Yes|Yes, it does>: it {_SAME_WHY[k].format(**fill)}." if same else
                                 f"<No|No, it doesn't>: it {_SAME_WHY[k].format(**fill)}.", 4))

    return Problem(ask=ask, program=prog, expect=expect, say=say, follow=[pair, onlyif])


# ------------------------------------------------------------------------------------------------- applying a rule to cases

# (rule with {t}, field, op, threshold range, value range, unit word, flag, row text when the flag is set / not set,
#  who: "people" or a list of things, how a breaker is described)
_BREAK = [
    ("<Anyone|Every climber> under {t} must wear a helmet on the climbing wall", "age", "<", (10, 16), (6, 30), "",
     "helmet", "{n} is {v} and wears a helmet", "{n} is {v} and has no helmet", "people", "under {t} with no helmet"),
    ("<Any bag|Every suitcase> over {t} kg costs a fee<, and the fee must be paid at the desk|>", "kg", ">", (15, 23), (8, 30), "kg",
     "paid", "{n}'s bag weighs {v} kg and {n} paid the fee", "{n}'s bag weighs {v} kg and {n} didn't pay the fee", "people",
     "over {t} kg without paying"),
    ("<Anyone who keeps|If you keep> a library book more than {t} days<, you| must> pay a fine", "days", ">", (14, 28), (3, 40), "",
     "fined", "{n} kept the book {v} days and paid the fine", "{n} kept the book {v} days and paid no fine", "people",
     "over {t} days with no fine paid"),
    ("Any dog over {t} kg must be on a lead in the park", "kg", ">", (10, 25), (4, 40), "kg",
     "lead", "{n} weighs {v} kg and is on a lead", "{n} weighs {v} kg and runs free", ["Rex", "Bella", "Max", "Luna", "Bruno", "Daisy", "Pip"],
     "over {t} kg and off the lead"),
    ("<Anyone who works|If you work> more than {t} hours in a day<, you| must> take a break", "hours", ">", (5, 8), (3, 12), "",
     "rest", "{n} worked {v} hours and took a break", "{n} worked {v} hours and took no break", "people",
     "over {t} hours with no break"),
    ("Pupils under {t} need a signed form for the trip", "age", "<", (12, 16), (9, 18), "",
     "form", "{n} is {v} and brought a signed form", "{n} is {v} and has no signed form", "people", "under {t} with no form"),
    ("Any plant taller than {t} cm must be staked", "cm", ">", (40, 90), (20, 140), "cm",
     "staked", "the {n} is {v} cm tall and is staked", "the {n} is {v} cm tall and isn't staked",
     ["tomato", "sunflower", "dahlia", "foxglove", "lupin", "hollyhock", "bean"], "over {t} cm and not staked"),
    ("Any jar opened more than {t} days ago must be thrown out", "days", ">", (5, 14), (1, 25), "",
     "gone", "the {n} was opened {v} days ago and has been thrown out", "the {n} was opened {v} days ago and is still in the fridge",
     ["jam", "pesto", "mustard", "salsa", "chutney", "mayonnaise"], "opened over {t} days ago and still kept"),
    ("Any player who scores more than {t} points moves up a table", "points", ">", (20, 40), (5, 60), "",
     "moved", "{n} scored {v} points and moved up", "{n} scored {v} points and stayed put", "people",
     "over {t} points but didn't move up"),
]


@family("conditionals", 3)
def rule_breakers(rng):
    rule, fld, op, (tlo, thi), (vlo, vhi), unit, flag, ry, rn, who, desc = pick(rng, _BREAK)
    t = rng.randint(tlo, thi)
    k = rng.randint(4, 6)
    names = people(rng, k) if who == "people" else rng.sample(who, k)
    cond = (lambda v, t=t: v < t) if op == "<" else (lambda v, t=t: v > t)
    rows = []
    spread = max(3, (vhi - vlo) // 3)
    for n in names:
        v = max(2, t + pick(rng, [-1, 1]) * rng.randint(1, spread))
        f = rng.random() < (0.6 if cond(v) else 0.5)
        rows.append((n, v, f))

    def breakers(t2):
        c = (lambda v: v < t2) if op == "<" else (lambda v: v > t2)
        return [n for n, v, f in rows if c(v) and not f]

    def prog(t2, tail):
        recs = ",\n  ".join(f'(name: "{n}", {fld}: {v}, {flag}: {_tf(f)})' for n, v, f in rows)
        return f"let rows = [\n  {recs}\n]\n" + tail.format(c=f"r.{fld} {op} {t2} implies r.{flag}")

    def text_rows():
        lines = [(ry if f else rn).replace("{n}", n).replace("{v}", str(v)) for n, v, f in rows]
        return [_cap(l) + "." for l in lines]

    def name_of(n):
        return n if n[:1].isupper() else f"the {n}"

    def reply(r, bs, t2):
        d = desc.replace("{t}", str(t2))
        if not bs:
            return _says(r, "<Nobody|No one|None of them> <breaks it|breaks the rule>.", 3) + _says(r, "<Everyone|All of them> <keeps|keep> to the rule.", 1) + \
                _says(r, "None: <the rule is kept by all of them|every case fits the rule>.", 2)
        nm = and_list([name_of(n) for n in bs])
        verb = "breaks" if len(bs) == 1 else "break"
        return _says(r, f"<{_cap(nm)} {verb} it|{_cap(nm)} {verb} the rule|Only {nm}>: {'that is' if len(bs) == 1 else 'each is'} {d}.", 4) + \
            _says(r, f"{_cap(nm)}<.|, being {d}.>", 2)

    lines = text_rows()
    rule_s = spin(rng, f"<The rule|Rule|Here's the rule>: {rule.replace('{t}', str(t))}.") if rng.random() < 0.5 else \
        spin(rng, _cap(rule.replace("{t}", str(t))) + ".")
    q = pick(rng, ["Who breaks the rule?", "Which of them break the rule?", "Who isn't following the rule?",
                   "Who is breaking it?", "Is anyone breaking the rule? Who?"])
    if who != "people":
        q = q.replace("Who breaks", "Which ones break").replace("Who isn't", "Which aren't").replace("Who is breaking", "Which are breaking") \
            .replace("Is anyone", "Is any").replace("? Who?", "? Which?").replace("Which aren't following", "Which ones aren't following")
    if rng.random() < 0.4:
        body = rule_s + "\n" + "\n".join(lines) + "\n"
    else:
        body = rule_s + " " + " ".join(lines) + " "
    ask = body + q if rng.random() < 0.7 else q + " " + body.strip()
    ask = re.sub(r" *\n *", "\n", ask)
    bs = breakers(t)

    def new_limit(r):
        t2 = t + pick(r, [-3, -2, 2, 3, 5])
        b2 = breakers(t2)
        lim = rule.replace("{t}", str(t2))
        return Problem(ask=_asks(r, f"<And if the limit were {t2}|What if the rule said {t2}|And with {t2} as the limit><?| instead?>"),
                       program=prog(t2, "answer [r.name for r in rows where not ({c})]"), expect=_vl(b2), say=reply(r, b2, t2))

    def count_ok(r):
        n_ok = k - len(bs)
        return Problem(ask=_asks(r, "<And how many keep to the rule?|How many of them follow it?|So how many are fine?>"),
                       program=prog(t, "answer count r in rows where {c}"), expect=str(n_ok),
                       say=_says(r, f"<{n_ok} of them|{n_ok}> <keep to it|follow it|are fine>.", 4))

    return Problem(ask=ask, program=prog(t, "answer [r.name for r in rows where not ({c})]"), expect=_vl(bs),
                   say=reply(rng, bs, t), follow=[new_limit, count_ok])


def _num_side(op, t, big):
    """A number on one side of t, and the Veri test of it."""
    def make(rng):
        v = t + rng.randint(1, 9) if big else max(1, t - rng.randint(1, 9))
        return v, f"[{v} {op} {t}]"
    return make


# rule, labels (letters or names), the four kinds of card: (text, Veri list of what the hidden-or-shown part may be),
# and why a card that shows the first part or lacks the second must be checked
def _check_settings(rng):
    t = rng.randint(2, 6)
    w = rng.choice([16, 18, 21])
    return [
        (f"every parcel over {t} kg must have a green label", "Parcel", "letters",
         {"cy": (f"Parcel {{n}} weighs {{v}} kg, but its label is hidden", ">", t, True, "cond"),
          "cn": (f"Parcel {{n}} weighs {{v}} kg, but its label is hidden", ">", t, False, "cond"),
          "ry": ("Parcel {n} has a green label, but its weight isn't shown", None), "rn": ("Parcel {n} has a white label, but its weight isn't shown", None)},
         f"a heavy parcel might have no green label, and a parcel without one might weigh over {t} kg"),
        (f"anyone drinking wine at the party must be at least {w}", "", "people",
         {"cy": ("{n} is drinking wine", None), "cn": ("{n} is drinking juice", None),
          "ry": ("{n} is {v}", ">=", w, True, "res"), "rn": ("{n} is {v}", ">=", w, False, "res")},
         f"a wine drinker might be under {w}, and someone under {w} might be drinking wine"),
        ("every bike out after dark must have a light", "Bike", "letters",
         {"cy": ("Bike {n} is out after dark", None), "cn": ("Bike {n} is only used in daylight", None),
          "ry": ("Bike {n} has a light", None), "rn": ("Bike {n} has no light", None)},
         "a bike out after dark might have no light, and a bike with no light might be out after dark"),
        ("every book that leaves the reading room must be stamped", "Book", "letters",
         {"cy": ("Book {n} has left the reading room", None), "cn": ("Book {n} is still in the reading room", None),
          "ry": ("Book {n} is stamped", None), "rn": ("Book {n} isn't stamped", None)},
         "a book that left might be unstamped, and an unstamped one might have left"),
        ("every dish with nuts in it must have a red sticker", "", ["curry", "salad", "cake", "soup", "pie", "stew"],
         {"cy": ("the {n} has nuts in it", None), "cn": ("the {n} has no nuts", None),
          "ry": ("the {n} has a red sticker", None), "rn": ("the {n} has no sticker", None)},
         "a dish with nuts might lack the sticker, and a dish without a sticker might have nuts"),
        ("every cat that goes outdoors must be chipped", "", ["Mog", "Smudge", "Tigger", "Misty", "Pebbles", "Ginger"],
         {"cy": ("{n} goes outdoors", None), "cn": ("{n} stays indoors", None),
          "ry": ("{n} is chipped", None), "rn": ("{n} isn't chipped", None)},
         "an outdoor cat might not be chipped, and a cat with no chip might go outdoors"),
        ("everyone playing on Saturday must have paid the club fee", "", "people",
         {"cy": ("{n} is playing on Saturday", None), "cn": ("{n} isn't playing on Saturday", None),
          "ry": ("{n} has paid the fee", None), "rn": ("{n} hasn't paid the fee", None)},
         "a player might not have paid, and someone who hasn't paid might be playing"),
        ("everyone flying abroad must carry a passport", "", "people",
         {"cy": ("{n} is flying abroad", None), "cn": ("{n} is flying within the country", None),
          "ry": ("{n} has a passport", None), "rn": ("{n} has no passport", None)},
         "someone flying abroad might have no passport, and someone without one might be flying abroad"),
    ]


@family("conditionals", 2)
def what_to_check(rng):
    rule, prefix, labels, kinds, why = pick(rng, _check_settings(rng))
    order = ["cy", "cn", "ry", "rn"] + rng.sample(["cy", "cn", "ry", "rn"], rng.choice([0, 0, 1] if isinstance(labels, list) else [0, 0, 1, 2]))
    rng.shuffle(order)
    n = len(order)
    names = ([chr(65 + i) for i in range(n)] if labels == "letters" else people(rng, n) if labels == "people"
             else rng.sample(labels, n))
    cards = []  # (label, text, cond list, res list, must check)
    for nm, k in zip(names, order):
        spec = kinds[k]
        text = spec[0].replace("{n}", nm)
        hidden = "[true, false]"
        if spec[1] is None:
            shown = "[true]" if k in ("cy", "ry") else "[false]"
        else:
            _, op, t0, big, _side = spec
            v = t0 + rng.randint(1, 9) if big else max(1, t0 - rng.randint(1, 9))
            if op == ">=":
                v = t0 + rng.randint(0, 30) if big else t0 - rng.randint(1, 6)
            text = text.replace("{v}", str(v))
            shown = f"[{v} {op} {t0}]"
        cond, res = (shown, hidden) if k in ("cy", "cn") else (hidden, shown)
        cards.append((nm, text, cond, res, k in ("cy", "rn")))
    must = [c[0] for c in cards if c[4]]
    lab = (lambda x: f"{prefix} {x}") if prefix else (lambda x: f"the {x}" if x[:1].islower() else x)

    def prog(cs):
        recs = ",\n  ".join(f'(name: "{c[0]}", cond: {c[2]}, res: {c[3]})' for c in cs)
        return (f"-- cond: the first part of the rule; res: the second; [true, false] where it can't be seen\n"
                f"let items = [\n  {recs}\n]\nanswer [r.name for r in items where some c in r.cond, s in r.res: c and not s]")

    lines = [_cap(c[1]) + "." for c in cards]
    plain = rule.replace("must have", "has").replace("must be", "is")
    rule_s = spin(rng, pick(rng, [f"<The rule is|Rule|The rule>: {rule}.", f"<We have to make sure|I have to check|We need to be sure> that {plain}."]))
    see = spin(rng, "<For each one I can see only one thing.|You only get to see one fact about each.|Each one shows just one fact.>")
    q = spin(rng, pick(rng, ["Which ones do I need to check to be sure the rule is kept?",
                             "Which of them must be looked at more closely to be sure?",
                             "To be certain nobody breaks the rule, which do we have to check?",
                             "Which ones could be breaking the rule, so that I must check them?",
                             "What is the least I have to check to be sure, and which ones?"]))
    if rng.random() < 0.5:
        ask = f"{rule_s} {see}\n" + "\n".join(lines) + f"\n{q}"
    else:
        ask = f"{q} {rule_s} {see} " + " ".join(lines)
    names_must = and_list([lab(x) for x in must])
    say = _says(rng, f"<Just|Only> {names_must}<.|: {why}.>", 3) + \
        _says(rng, f"{_cap(names_must)}: <those are the only ones that could break it|the others can't break the rule whatever is hidden>.", 3)

    def why_not(r):
        safe = [c for c in cards if not c[4]]
        c = pick(r, safe)
        return Problem(ask=_asks(r, f"<Why not|And what about|Don't I need to check> {lab(c[0])}?"),
                       program=f"-- {lab(c[0])}: {c[1]}\nanswer some c in {c[2]}, s in {c[3]}: c and not s", expect="false",
                       say=_says(r, f"<There's no need|No need to>: <whatever is hidden|whatever the other fact is>, {lab(c[0])} can't break the rule<.|, because {c[1].split(", but")[0]}.>", 4))

    def one_more(r):
        k = pick(r, ["cy", "cn", "ry", "rn"])
        spec = kinds[k]
        extra = "Z" if labels == "letters" else ("Kim" if labels == "people" else
                                                [x for x in labels if x not in names][0])
        text = spec[0].replace("{n}", extra)
        if spec[1] is None:
            shown = "[true]" if k in ("cy", "ry") else "[false]"
        else:
            _, op, t0, big, _side = spec
            v = t0 + 2 if big else max(1, t0 - 2)
            text = text.replace("{v}", str(v))
            shown = f"[{v} {op} {t0}]"
        cond, res = (shown, "[true, false]") if k in ("cy", "cn") else ("[true, false]", shown)
        need = k in ("cy", "rn")
        return Problem(ask=_asks(r, f"<And if there were one more:|What about one more:|Add one more:> {text}. <Would I need to check it?|Must it be checked?|Check it or not?>"),
                       program=f"answer some c in {cond}, s in {res}: c and not s", expect=_tf(need),
                       say=_says(r, "<Yes|Yes, check it>: it could break the rule." if need else
                                 "<No|No need>: it can't break the rule whatever is hidden.", 4))

    return Problem(ask=ask, program=prog(cards), expect=_vl(must), say=say, follow=[why_not, one_more])


# ------------------------------------------------------------------------------------------------- conditions with and / or / not

# A field is (name, column, lo, hi) for a number or (name, column) for yes/no. `fact` says a value about {n};
# `alt` says another value in a question ("And if Ana {alt}?"). {A}, {B} are the drawn limits.
_ENTRY = [
    dict(rule=["<You may go in|Entry is allowed> if you are {A} or over and have a ticket, or if you are on the staff",
               "<Anyone|People> {A} or over with a ticket may go in, and so may staff of any age"],
         P=lambda r: dict(A=pick(r, [16, 18, 21])), fields=[("age", "Age", 12, 30), ("ticket", "Ticket"), ("staff", "Staff")],
         veri="({x}age >= {A} and {x}ticket) or {x}staff", test=lambda v, P: (v["age"] >= P["A"] and v["ticket"]) or v["staff"],
         fact={"age": "{n} is {v}", "ticket": ("{n} has a ticket", "{n} has no ticket"), "staff": ("{n} is on the staff", "{n} isn't on the staff")},
         alt={"age": "were {v}", "ticket": ("had a ticket", "had no ticket"), "staff": ("were on the staff", "weren't on the staff")},
         yes="may go in", ok="<May {n} go in|Can {n} get in|Is {n} allowed in>?", who="<Who may go in|Who gets in|Which of them are allowed in>?",
         many="<How many of them may go in|How many get in>?", setting="<At the concert hall:|A notice at the door says:|At the club:>"),
    dict(rule=["Riders must be at least {A} cm tall, or at least {B} cm if an adult rides with them",
               "<You can ride|The ride is open to you> if you are {A} cm or taller, or {B} cm or taller with an adult"],
         P=lambda r: (lambda a: dict(A=a, B=a - pick(r, [10, 15, 20])))(pick(r, [120, 130, 140])),
         fields=[("height", "Height (cm)", 95, 150), ("adult", "With an adult")],
         veri="{x}height >= {A} or ({x}height >= {B} and {x}adult)", test=lambda v, P: v["height"] >= P["A"] or (v["height"] >= P["B"] and v["adult"]),
         fact={"height": "{n} is {v} cm tall", "adult": ("{n} has an adult with them", "{n} is on their own")},
         alt={"height": "were {v} cm tall", "adult": ("had an adult along", "were on their own")},
         yes="may ride", ok="<May {n} ride|Can {n} go on the ride|Is {n} allowed on>?", who="<Who may ride|Which of them can go on the ride>?",
         many="<How many of them may ride|How many can go on>?", setting="<At the fair:|A sign by the roller coaster says:|Theme park rule:>"),
    dict(rule=["You pass if you score at least {A} and hand in the project, or if you score at least {B} on its own",
               "A score of {B} or more passes, and so does a score of {A} or more with the project handed in"],
         P=lambda r: (lambda a: dict(A=a, B=a + pick(r, [20, 25, 30])))(pick(r, [40, 50, 60])),
         fields=[("score", "Score", 30, 95), ("project", "Project in")],
         veri="({x}score >= {A} and {x}project) or {x}score >= {B}", test=lambda v, P: (v["score"] >= P["A"] and v["project"]) or v["score"] >= P["B"],
         fact={"score": "{n} scored {v}", "project": ("{n} handed in the project", "{n} didn't hand in the project")},
         alt={"score": "had scored {v}", "project": ("had handed in the project", "hadn't handed in the project")},
         yes="passes", ok="<Does {n} pass|Has {n} passed|Is it a pass for {n}>?", who="<Who passes|Which of them pass>?",
         many="<How many pass|How many of them passed>?", setting="<The course rule:|For the course:|The teacher's rule:>"),
    dict(rule=["Students and anyone {A} or over get the discount, but not on Saturdays",
               "<The discount is for|You get the discount if you are> a student or {A} or over, except on a Saturday"],
         P=lambda r: dict(A=pick(r, [60, 65, 70])), fields=[("age", "Age", 18, 85), ("student", "Student"), ("on_saturday", "Shops on Saturday")],
         veri="({x}student or {x}age >= {A}) and not {x}on_saturday", test=lambda v, P: (v["student"] or v["age"] >= P["A"]) and not v["on_saturday"],
         fact={"age": "{n} is {v}", "student": ("{n} is a student", "{n} isn't a student"), "on_saturday": ("{n} shops on a Saturday", "{n} shops on a Tuesday")},
         alt={"age": "were {v}", "student": ("were a student", "weren't a student"), "on_saturday": ("shopped on a Saturday", "shopped on a Tuesday")},
         yes="gets the discount", ok="<Does {n} get the discount|Is {n} due the discount|Can {n} have the discount>?",
         who="<Who gets the discount|Which of them get the discount>?", many="<How many get the discount|How many of them qualify>?",
         setting="<At the cinema:|The museum's rule:|A shop's rule:>"),
    dict(rule=["Children may use the deep end if they are {A} or older and either can swim or have an adult with them",
               "<The deep end is open to|You may use the deep end if you are> children of {A} or over who can swim or who have an adult with them"],
         P=lambda r: dict(A=pick(r, [7, 8, 10])), fields=[("age", "Age", 4, 13), ("swims", "Can swim"), ("adult", "With an adult")],
         veri="{x}age >= {A} and ({x}swims or {x}adult)", test=lambda v, P: v["age"] >= P["A"] and (v["swims"] or v["adult"]),
         fact={"age": "{n} is {v}", "swims": ("{n} can swim", "{n} can't swim"), "adult": ("{n} has an adult there", "{n} has no adult there")},
         alt={"age": "were {v}", "swims": ("could swim", "couldn't swim"), "adult": ("had an adult there", "had no adult there")},
         yes="may use the deep end", ok="<May {n} use the deep end|Can {n} go in the deep end|Is {n} allowed in the deep end>?",
         who="<Who may use the deep end|Which children can go in the deep end>?", many="<How many may use the deep end|How many can go in the deep end>?",
         setting="<At the pool:|A sign at the pool says:|Swimming pool rule:>"),
    dict(rule=["Delivery is free for orders of ${A} or more, or for members if the order is at least ${B}",
               "<You get free delivery|Delivery costs nothing> if you spend ${A} or more, or ${B} or more as a member"],
         P=lambda r: (lambda a: dict(A=a, B=a // 2))(pick(r, [40, 50, 60, 80])), fields=[("order", "Order ($)", 10, 90), ("member", "Member")],
         veri="{x}order >= {A} or ({x}member and {x}order >= {B})", test=lambda v, P: v["order"] >= P["A"] or (v["member"] and v["order"] >= P["B"]),
         fact={"order": "{n}'s order is ${v}", "member": ("{n} is a member", "{n} isn't a member")},
         alt={"order": "ordered ${v} instead", "member": ("were a member", "weren't a member")},
         yes="gets free delivery", ok="<Does {n} get free delivery|Is delivery free for {n}|Does {n} pay nothing for delivery>?",
         who="<Who gets free delivery|Which orders ship free>?", many="<How many get free delivery|How many of the orders ship free>?",
         setting="<An online shop says:|At the bookshop:|The store's rule:>"),
    dict(rule=["You can borrow the club camera if you are a member and have paid the deposit, unless you returned something late this year",
               "Members who have paid the deposit may borrow the camera, as long as they have no late return this year"],
         P=lambda r: dict(), fields=[("member", "Member"), ("deposit", "Deposit paid"), ("late", "Late return")],
         veri="{x}member and {x}deposit and not {x}late", test=lambda v, P: v["member"] and v["deposit"] and not v["late"],
         fact={"member": ("{n} is a member", "{n} isn't a member"), "deposit": ("{n} has paid the deposit", "{n} hasn't paid the deposit"),
               "late": ("{n} returned a lens late this year", "{n} has no late returns")},
         alt={"member": ("were a member", "weren't a member"), "deposit": ("had paid the deposit", "hadn't paid the deposit"),
              "late": ("had a late return", "had no late returns")},
         yes="may borrow the camera", ok="<May {n} borrow the camera|Can {n} take the camera out|Is {n} allowed to borrow it>?",
         who="<Who may borrow the camera|Which of them can borrow it>?", many="<How many may borrow the camera|How many of them can borrow it>?",
         setting="<At the photo club:|The club's rule:|The camera club says:>"),
    dict(rule=["A player is picked if they came to at least {A} training sessions and aren't injured, or if they are the captain",
               "<The coach picks|The team takes> anyone who came to {A} or more sessions and is fit, and always the captain"],
         P=lambda r: dict(A=pick(r, [6, 8, 10])), fields=[("sessions", "Sessions", 2, 14), ("injured", "Injured"), ("captain", "Captain")],
         veri="({x}sessions >= {A} and not {x}injured) or {x}captain", test=lambda v, P: (v["sessions"] >= P["A"] and not v["injured"]) or v["captain"],
         fact={"sessions": "{n} came to {v} sessions", "injured": ("{n} is injured", "{n} is fit"), "captain": ("{n} is the captain", "{n} isn't the captain")},
         alt={"sessions": "had come to {v} sessions", "injured": ("were injured", "were fit"), "captain": ("were the captain", "weren't the captain")},
         yes="is picked", ok="<Is {n} picked|Does {n} make the team|Will {n} be picked>?", who="<Who is picked|Which of them make the team>?",
         many="<How many are picked|How many make the team>?", setting="<For Saturday's match:|The coach's rule:|Team selection:>"),
]


def _entry_draw(rng, st, P, want=None):
    """One person's values, near the limits; drawn again until the verdict is `want` (when given)."""
    for _ in range(200):
        v = {}
        for f in st["fields"]:
            if len(f) == 4:
                lims = [x for x in P.values()] or [(f[2] + f[3]) // 2]
                base = pick(rng, lims) if rng.random() < 0.8 else rng.randint(f[2], f[3])
                v[f[0]] = max(f[2] // 2 + 1, base + rng.randint(-6, 6))
            else:
                v[f[0]] = rng.random() < 0.5
        if want is None or st["test"](v, P) == want:
            return v
    return v


def _entry_fill(text, P):
    for k, x in P.items():
        text = text.replace("{" + k + "}", str(x))
    return text


def _entry_veri(st, P, x):
    return _entry_fill(st["veri"].replace("{x}", x), P)


def _fact_text(st, f, val, n):
    t = st["fact"][f]
    return (t.replace("{v}", str(val)) if isinstance(t, str) else t[0] if val else t[1]).replace("{n}", n)


@family("conditionals", 3)
def may_enter(rng):
    st = pick(rng, _ENTRY)
    P = st["P"](rng)
    n = pick(rng, NAMES)
    v = _entry_draw(rng, st, P, rng.random() < 0.5)
    rule = _entry_fill(spin(rng, pick(rng, st["rule"])), P)

    def prog(vals):
        lets = "\n".join(f"let {k} = {_tf(x) if isinstance(x, bool) else x}" for k, x in vals.items())
        return lets + "\nanswer " + _entry_veri(st, P, "")

    def reply(r, vals):
        ok = st["test"](vals, P)
        fs = [_fact_text(st, f[0], vals[f[0]], n) for f in st["fields"]]
        facts = and_list([fs[0]] + [x[len(n) + 1:] if x.startswith(n + " ") else x for x in fs[1:]])
        y = st["yes"]
        neg = y.replace("may ", "may not ").replace("can ", "can't ") if y.startswith(("may", "can")) else \
            {"passes": "doesn't pass", "gets the discount": "doesn't get the discount", "gets free delivery": "doesn't get free delivery",
             "is picked": "isn't picked"}.get(y, "doesn't qualify")
        if ok:
            return _says(r, f"<Yes|Yes, {n} {y}>: {facts}<.|, and that meets the rule.>", 4) + _says(r, f"{_cap(n)} {y}<.|: the rule is met.>", 2)
        return _says(r, f"<No|No, {n} {neg}>: {facts}<.|, which doesn't meet the rule.>", 4) + _says(r, f"{_cap(n)} {neg}<.|: the rule isn't met.>", 2)

    facts = [_cap(_fact_text(st, f[0], v[f[0]], n)) + "." for f in st["fields"]]
    rng.shuffle(facts)
    q = spin(rng, st["ok"].replace("{n}", n))
    head = spin(rng, st["setting"])
    form = rng.random()
    if form < 0.45:
        ask = f"{head} {_cap(rule)}. {' '.join(facts)} {q}"
    elif form < 0.75:
        ask = f"{_cap(rule)}. {' '.join(facts)} {q}"
    else:
        ask = f"{q} {' '.join(facts)} <The rule is|The rule says|Here's the rule>: {rule}."
    ask = spin(rng, ask)

    def change(r, vals0, not_field=None):
        f = pick(r, [g for g in st["fields"] if g[0] != not_field])
        vals = dict(vals0)
        if len(f) == 4:
            vals[f[0]] = vals0[f[0]] + pick(r, [-5, -3, -2, 2, 3, 5])
            vals[f[0]] = max(1, vals[f[0]])
            what = st["alt"][f[0]].replace("{v}", str(vals[f[0]]))
        else:
            vals[f[0]] = not vals0[f[0]]
            what = st["alt"][f[0]][0 if vals[f[0]] else 1]
        return vals, what, f[0]

    def follow1(r):
        vals, what, f1 = change(r, v)

        def follow2(r2):
            vals2, what2, _ = change(r2, vals, f1)
            return Problem(ask=_asks(r2, f"<And if, on top of that, {n} {what2}?|And if, besides that, {n} {what2}?|What if, in addition, {n} {what2}?>"),
                           program=prog(vals2), expect=_tf(st["test"](vals2, P)), say=reply(r2, vals2))
        return Problem(ask=_asks(r, f"<And if|What if|Suppose instead that> {n} {what}?"), program=prog(vals),
                       expect=_tf(st["test"](vals, P)), say=reply(r, vals), follow=[follow2])

    return Problem(ask=ask, program=prog(v), expect=_tf(st["test"](v, P)), say=reply(rng, v), follow=[follow1, follow1])


@family("conditionals", 2)
def who_qualifies(rng):
    st = pick(rng, _ENTRY)
    P = st["P"](rng)
    k = rng.randint(4, 6)
    names = people(rng, k)
    rows = [_entry_draw(rng, st, P, rng.random() < 0.5) for _ in names]
    flds = st["fields"]

    def cell(f, x):
        return str(x) if len(f) == 4 else ("yes" if x else "no")

    cols = ["Name"] + [f[1] for f in flds]
    table = [cols] + [[n] + [cell(f, r[f[0]]) for f in flds] for n, r in zip(names, rows)]
    widths = [max(len(t[i]) for t in table) for i in range(len(cols))]
    sep = pick(rng, ["  ", " | ", ", "])
    if sep == ", ":
        lines = [", ".join(t) for t in table]
    else:
        lines = [sep.join(c.ljust(w) for c, w in zip(t, widths)).rstrip() for t in table]
    block = "\n".join(lines)

    def prog(P2, tail):
        recs = ",\n  ".join("(name: \"" + n + "\", " + ", ".join(f"{f[0]}: {_tf(r[f[0]]) if len(f) == 2 else r[f[0]]}" for f in flds) + ")"
                            for n, r in zip(names, rows))
        return f"let rows = [\n  {recs}\n]\n" + tail.replace("{c}", _entry_veri(st, P2, "r."))

    def who(P2):
        return [n for n, r in zip(names, rows) if st["test"](r, P2)]

    rule = _entry_fill(spin(rng, pick(rng, st["rule"])), P)
    count_first = rng.random() < 0.4
    q = spin(rng, st["many"] if count_first else st["who"])
    head = spin(rng, pick(rng, ["<Here's the list.|Here is the list:|The list:|Our records:>", "<I have this table.|Here's my table:>"]))
    if rng.random() < 0.6:
        ask = f"{_cap(rule)}. {head}\n{block}\n{q}"
    else:
        ask = f"{q} {_cap(rule)}.\n{block}"
    yes = st["yes"]

    def say_list(r, ws):
        if not ws:
            return _says(r, "<Nobody|No one|None of them> <does|qualifies|meets the rule>.", 4)
        verb = yes if len(ws) == 1 else {"may go in": "may go in", "may ride": "may ride", "passes": "pass", "gets the discount": "get the discount",
                                         "may use the deep end": "may use the deep end", "gets free delivery": "get free delivery",
                                         "may borrow the camera": "may borrow the camera", "is picked": "are picked"}[yes]
        return _says(r, f"<{and_list(ws)} {verb}.|{and_list(ws)}<.|: the others don't meet the rule.>|<Only|Just> {and_list(ws)}.>", 6)

    def say_count(r, m):
        if m == k:
            return _says(r, "<All of them|Every one of them><.|: everyone meets the rule.>", 6)
        return _says(r, f"<{m} of them|{m}|{m} in all><.|, going by the rule.>" if m else "<None of them|Not one>.", 6)

    ws = who(P)
    tail_list, tail_count = "answer [r.name for r in rows where {c}]", "answer count r in rows where {c}"

    def other_q(r):
        if count_first:
            return Problem(ask=_asks(r, "<Which ones?|And who are they?|Who exactly?>"), program=prog(P, tail_list),
                           expect=_vl(ws), say=say_list(r, ws))
        return Problem(ask=_asks(r, "<So how many is that?|And how many is that in all?|How many is that?>"), program=prog(P, tail_count),
                       expect=str(len(ws)), say=say_count(r, len(ws)))

    def new_limit(r):
        if not P:
            return other_q(r)
        key = pick(r, sorted(P))
        P2 = dict(P)
        P2[key] = P[key] + pick(r, [-4, -2, 2, 4]) * (5 if P[key] >= 40 else 1)
        w2 = who(P2)
        return Problem(ask=_asks(r, f"<And if|What if> the {P[key]} in the rule <were|became> {P2[key]}? <Who then?|Who would it be then?>"),
                       program=prog(P2, tail_list), expect=_vl(w2), say=say_list(r, w2))

    return Problem(ask=ask, program=prog(P, tail_count if count_first else tail_list),
                   expect=str(len(ws)) if count_first else _vl(ws),
                   say=say_count(rng, len(ws)) if count_first else say_list(rng, ws), follow=[other_q, new_limit],
                   )


# ------------------------------------------------------------------------------------------------- prices by cases

_DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]


def _clock(rng, lo, hi):
    return rng.randint(lo, hi), pick(rng, [0, 15, 30, 45, 10, 50])


def _hm(h, m) -> str:
    return f"{h}:{m:02d}"


def _fares(rng, which):
    """Rules with a condition inside a condition: (rule, draw a case, the case in words, Veri lets, Veri expression,
    price, the question)."""
    hi, mid, lo = sorted(rng.sample(range(2, 15), 3), reverse=True)
    K = rng.choice([12, 14, 16])
    A, B, C = [(hi, mid, lo), (mid, hi, lo), (lo, mid, hi), (mid, hi, lo), (hi, mid, lo), (mid, hi, lo)][which]
    H = rng.choice([[8, 9, 10], [10, 12], [17, 18], [12], [15, 16], [12]][which])
    day_time = lambda r: dict(day=pick(r, _DAYS), hm=_clock(r, 6, 21))  # noqa: E731
    weekend = lambda c: c["day"] in ("Saturday", "Sunday")  # noqa: E731
    early = lambda c: c["hm"] < (H, 0)  # noqa: E731
    lets_dt = lambda c: f"let day = {c['day'].lower()}\nlet t = time({c['hm'][0]}, {c['hm'][1]})"  # noqa: E731
    return [
        (f"<On weekdays|From Monday to Friday>, a bus ride costs ${A} before {H}:00 and ${B} after that; at weekends it is ${C}",
         day_time, lambda c: f"on a {c['day']} at {_hm(*c['hm'])}", lets_dt,
         f"if day = saturday or day = sunday then {C} else if t < time({H}, 0) then {A} else {B}",
         lambda c: C if weekend(c) else A if early(c) else B, "<What does the ride cost|How much is the fare|What's the fare>"),
        (f"At the launderette, a wash costs ${C} on weekdays; at weekends it is ${A} before {H}:00 and ${B} from then on",
         day_time, lambda c: f"on a {c['day']} at {_hm(*c['hm'])}", lets_dt,
         f"if day = saturday or day = sunday then (if t < time({H}, 0) then {A} else {B}) else {C}",
         lambda c: (A if early(c) else B) if weekend(c) else C, "<What does a wash cost|How much is one wash|What do I pay for a wash>"),
        (f"At the gym, members pay ${A} for a class before {H}:00 and ${B} from {H}:00 on; non-members pay ${C} at any time",
         lambda r: dict(member=r.random() < 0.5, hm=_clock(r, 6, 21)),
         lambda c: f"as {'a member' if c['member'] else 'a non-member'} at {_hm(*c['hm'])}",
         lambda c: f"let member = {_tf(c['member'])}\nlet t = time({c['hm'][0]}, {c['hm'][1]})",
         f"if member then (if t < time({H}, 0) then {A} else {B}) else {C}",
         lambda c: (A if early(c) else B) if c["member"] else C, "<What does a class cost|How much is a class|What do I pay for a class>"),
        (f"At the cinema, anyone under {K} pays ${C} on any day; older people pay ${A} on Tuesdays and ${B} on other days",
         lambda r: dict(age=r.randint(K - 5, K + 25), day=pick(r, _DAYS)),
         lambda c: f"for someone aged {c['age']} on a {c['day']}",
         lambda c: f"let age = {c['age']}\nlet day = {c['day'].lower()}",
         f"if age < {K} then {C} else if day = tuesday then {A} else {B}",
         lambda c: C if c["age"] < K else A if c["day"] == "Tuesday" else B, "<What does a ticket cost|How much is a ticket|What's the price>"),
        (f"At the museum, residents pay ${C}; visitors pay ${A}, or ${B} if they arrive at {H}:00 or later",
         lambda r: dict(resident=r.random() < 0.4, hm=_clock(r, 8, 20)),
         lambda c: f"for {'a resident' if c['resident'] else 'a visitor'} arriving at {_hm(*c['hm'])}",
         lambda c: f"let resident = {_tf(c['resident'])}\nlet t = time({c['hm'][0]}, {c['hm'][1]})",
         f"if resident then {C} else if t >= time({H}, 0) then {B} else {A}",
         lambda c: C if c["resident"] else B if c["hm"] >= (H, 0) else A, "<What does entry cost|How much is a ticket|What's the entry price>"),
        (f"Pool rule: children under {K} pay ${C}; adults pay ${A} on weekdays and ${B} at weekends",
         lambda r: dict(age=r.randint(K - 6, K + 30), day=pick(r, _DAYS)),
         lambda c: f"for someone aged {c['age']} on a {c['day']}",
         lambda c: f"let age = {c['age']}\nlet day = {c['day'].lower()}",
         f"if age < {K} then {C} else if day = saturday or day = sunday then {B} else {A}",
         lambda c: C if c["age"] < K else B if c["day"] in ("Saturday", "Sunday") else A, "<What does a swim cost|How much is a swim|What's the price of a swim>"),
    ]


@family("conditionals", 3)
def nested_fare(rng):
    which = rng.randrange(6)
    rule, draw, words, lets, expr, price, what = _fares(rng, which)[which]
    case = draw(rng)
    p = price(case)
    q = spin(rng, f"{what} {words(case)}?")
    ask = spin(rng, pick(rng, [f"{rule}. {q}", f"{_cap(rule)}. {q}", f"{q} <The rule is|Here's how it works|The price list says>: {rule}.",
                               f"<Prices:|Here's the price rule.> {_cap(rule)}. {q}"]))

    def reply(r, c, pr):
        return _says(r, f"<${pr}|It's ${pr}|That comes to ${pr}|You pay ${pr}><.| {words(c)}.>", 6)

    def again(r):
        c2 = draw(r)
        for _ in range(20):
            if price(c2) != p:
                break
            c2 = draw(r)
        p2 = price(c2)
        return Problem(ask=_asks(r, f"<And|What about|And how much> {words(c2)}?"), program=lets(c2) + f"\nanswer {expr}",
                       expect=str(p2), say=reply(r, c2, p2))

    return Problem(ask=ask, program=lets(case) + f"\nanswer {expr}", expect=str(p), say=reply(rng, case, p), follow=[again, again])


_VENUES = ["the zoo", "the swimming pool", "the museum", "the aquarium", "the theme park", "the science centre",
           "the ice rink", "the botanical garden"]


@family("conditionals", 3)
def age_bands(rng):
    a1 = rng.choice([3, 4, 5, 6])
    a2 = rng.choice([11, 12, 13, 15, 17])
    a3 = rng.choice([60, 62, 65, 67, 70])
    p0, p1, p2, p3 = rng.choice([0, 0, 1, 2]), rng.randint(3, 8), rng.randint(9, 20), None
    p3 = rng.randint(p1, p2 - 1)
    venue = pick(rng, _VENUES)

    def price(a):
        return p0 if a < a1 else p1 if a <= a2 else p2 if a <= a3 - 1 else p3

    free = "free" if p0 == 0 else f"${p0}"
    bands = pick(rng, [
        f"under {a1}: {free}; {a1} to {a2}: ${p1}; {a2 + 1} to {a3 - 1}: ${p2}; {a3} and over: ${p3}",
        f"children under {a1} go {'free' if p0 == 0 else 'for $' + str(p0)}, ages {a1} to {a2} pay ${p1}, people {a3} or older pay ${p3}, and everyone else pays ${p2}",
        f"${p1} for ages {a1} to {a2}, ${p2} for ages {a2 + 1} to {a3 - 1}, ${p3} for anyone {a3} or over, and {free if p0 else 'nothing'} for under-{a1}s",
    ])
    define = (f"define price(age: Int) gives Int =\n  if age < {a1} then {p0}\n  else if age <= {a2} then {p1}\n"
              f"  else if age < {a3} then {p2}\n  else {p3}")
    k = rng.randint(3, 5)
    ages = sorted([rng.randint(2, 80) for _ in range(k)], reverse=True)
    total = sum(price(a) for a in ages)
    group = pick(rng, [f"We are {k} people, aged {and_list([str(a) for a in ages])}.",
                       f"<Our group|My family> is {and_list([str(a) for a in ages])} years old.",
                       f"The ages in our group are {and_list([str(a) for a in ages])}."])
    q = spin(rng, pick(rng, ["<How much do we pay altogether|What's the total|What do we pay in all>?",
                             "What do the tickets come to?", "How much will it cost for all of us?"]))
    ask = spin(rng, pick(rng, [f"<Tickets for|Prices at> {venue}: {bands}. {group} {q}",
                               f"{group} <At|For> {venue} the prices are: {bands}. {q}",
                               f"{q} {group} <Tickets for|Prices at> {venue}: {bands}."]))
    prog = define + f"\nanswer sum([price(a) for a in {_vl(ages)}])"
    say = _says(rng, f"<${total}|${total} altogether|${total} in all|That's ${total}><.|: " +
                " + ".join(f"${price(a)}" for a in ages) + ".>", 3) + \
        _says(rng, f"<Altogether you pay ${total}.|The tickets come to ${total}.|It comes to ${total} for all of you.|"
                   f"That's ${total} for the whole group.|You'll pay ${total} in total.|For all of you it's ${total}.>", 4)

    def one(r):
        a = r.randint(2, 85)
        pr = price(a)
        return Problem(ask=_asks(r, f"<And for someone aged {a}?|What does {an(a)} {a}-year-old pay?|And how much is it at age {a}?>"),
                       program=define + f"\nanswer price({a})", expect=str(pr),
                       say=_says(r, f"<${pr}|It's ${pr}|{_cap(an(a))} {a}-year-old pays ${pr}>." if pr else "<Nothing|It's free>: under-" + str(a1) + "s go free.", 4))

    def extra(r):
        a = r.randint(2, 85)
        t2 = total + price(a)
        return Problem(ask=_asks(r, f"<And if someone aged {a} joins us?|What if we bring {an(a)} {a}-year-old too?|Add one more person, aged {a}. New total?>"),
                       program=prog.replace(f"{_vl(ages)}", _vl(ages + [a])), expect=str(t2),
                       say=_says(r, f"<${t2}|Then it's ${t2}|${t2} altogether><.| with them.>", 4))

    return Problem(ask=ask, program=prog, expect=str(total), say=say, follow=[one, extra])


def _lin(a, b, x="x") -> str:
    """a*x + b as people write it."""
    head = x if a == 1 else f"-{x}" if a == -1 else f"{a}{x}"
    return head if b == 0 else f"{head} + {b}" if b > 0 else f"{head} - {-b}"


def _lin_v(a, b, x="x") -> str:
    head = x if a == 1 else f"-{x}" if a == -1 else f"{a} * {x}"
    return head if b == 0 else f"{head} + {b}" if b > 0 else f"{head} - {-b}"


@family("conditionals", 2)
def piecewise_value(rng):
    c1 = rng.randint(-2, 5)
    c2 = c1 + rng.randint(3, 8)
    pieces = [(rng.choice([1, 2, 3, -1]), rng.randint(-5, 9)) for _ in range(3)]
    def f(x):
        a, b = pieces[0] if x < c1 else pieces[1] if x <= c2 else pieces[2]
        return a * x + b
    name = pick(rng, ["f", "g", "h"])
    define = (f"define {name}(x: Int) gives Int =\n  if x < {c1} then {_lin_v(*pieces[0])}\n"
              f"  else if x <= {c2} then {_lin_v(*pieces[1])}\n  else {_lin_v(*pieces[2])}")
    if rng.random() < 0.55:
        desc = pick(rng, [
            f"{name}(x) = {_lin(*pieces[0])} when x < {c1}, {_lin(*pieces[1])} when {c1} <= x <= {c2}, and {_lin(*pieces[2])} when x > {c2}",
            f"{name}(x) is {_lin(*pieces[0])} for x below {c1}, {_lin(*pieces[1])} for x from {c1} to {c2}, and {_lin(*pieces[2])} for x above {c2}",
            f"{name}(x) = {_lin(*pieces[0])} if x < {c1}; {_lin(*pieces[1])} if {c1} <= x <= {c2}; {_lin(*pieces[2])} if x > {c2}"])
        lead = pick(rng, ["A function is given by cases:", "Take the function", "Define", "Here's a function given in pieces:", "Let",
                          "Suppose", "We are told that", "In my homework,", "Say"])
        intro = f"{lead} {desc}."
    else:
        lines = [f"  {_lin(*pieces[0])}   if x < {c1}", f"  {_lin(*pieces[1])}   if {c1} <= x <= {c2}", f"  {_lin(*pieces[2])}   if x > {c2}"]
        intro = pick(rng, [f"The function {name} is defined like this:", f"Let {name} be", f"Here's {name}(x):", f"The function {name} comes in three pieces:",
                           f"My teacher gave us this function:", f"We have a function {name} with three cases:", f"Look at this function:"]) + "\n" + "\n".join(lines) + "\n"
    pts = sorted(rng.sample(range(c1 - 4, c2 + 6), rng.choice([2, 3])))
    total_q = rng.random() < 0.4
    vals = [f(x) for x in pts]
    calls = ", ".join(f"{name}({x})" for x in pts)
    if total_q:
        expr = " + ".join(f"{name}({x})" for x in pts)
        q = pick(rng, [f"What is {expr}?", f"Work out {expr}.", f"Find {expr}.", f"What do you get for {expr}?",
                       f"Can you add up {expr} for me?", f"How much is {expr}?", f"What's the value of {expr}?"])
        prog = define + f"\nanswer (values: [{calls}], total: {expr})"
        expect = f"(values: {_vl(vals)}, total: {sum(vals)})"
        parts = " + ".join(f"{v}" if v >= 0 else f"({v})" for v in vals)
        say = [f"It's {sum(vals)}.", f"{sum(vals)}.", f"The sum is {sum(vals)}.", f"It's {sum(vals)}: {parts}.",
               f"{expr} = {sum(vals)}.", f"That comes to {sum(vals)}."]
    else:
        lst = and_list([f"{name}({x})" for x in pts])
        q = pick(rng, [f"What are {lst}?", f"Work out {lst}.", f"Find {lst}.", f"What values do {lst} have?", f"I need {lst}.",
                       f"Can you evaluate {lst}?", f"What do {lst} come to?", f"Tell me the values of {lst}."])
        prog = define + f"\nanswer [{calls}]"
        expect = _vl(vals)
        eqs = and_list([f"{name}({x}) = {v}" for x, v in zip(pts, vals)])
        say = [f"{eqs}.", f"They are {and_list([str(v) for v in vals])}.", f"{eqs}, in that order.",
               f"In order: {', '.join(str(v) for v in vals)}."]
    ask = f"{intro} {q}" if "\n" not in intro else intro + q
    if rng.random() < 0.3:
        ask = pick(rng, ["Quick maths question. ", "Piecewise function question. ", ""]) + ask

    def at(r):
        x = r.choice([c1 - 1, c1, c2, c2 + 1, r.randint(c1 - 6, c2 + 8)])
        v = f(x)
        piece = f"below {c1}" if x < c1 else f"above {c2}" if x > c2 else f"from {c1} to {c2}"
        return Problem(ask=_asks(r, f"<And {name}({x})?|What about {name}({x})?|And at x = {x}?|Now {name}({x}).|And what is {name}({x})?|"
                                    f"What does it give for x = {x}?|And if x is {x}?|Same function, x = {x}?>"),
                       program=define + f"\nanswer {name}({x})", expect=str(v),
                       say=[f"{name}({x}) = {v}.", f"It's {v}.", f"{v}, using the piece for x {piece}.",
                            f"{name}({x}) is {v}: {x} falls in the piece for x {piece}."])

    return Problem(ask=ask, program=prog, expect=expect, say=say, follow=[at, at])


# ------------------------------------------------------------------------------------------------- a fee that starts late, with a cap

_LATE = [  # thing, unit, how it's said, grace range, fee range, cap multiple
    ("a library book", "day", "{X} returns a library book {dd} late", (2, 7), (1, 3), (5, 10)),
    ("a hired car", "day", "{X} brings a hired car back {dd} late", (1, 2), (20, 40), (3, 6)),
    ("a rented tool", "day", "{X} returns a rented drill {dd} late", (1, 3), (4, 9), (4, 8)),
    ("a hired bike", "hour", "{X} brings a hired bike back {dd} late", (1, 2), (3, 6), (4, 8)),
    ("a costume", "day", "{X} returns a hired costume {dd} late", (2, 4), (5, 10), (3, 6)),
    ("a kayak", "hour", "{X} brings a kayak back {dd} late", (1, 1), (8, 15), (3, 5)),
    ("a board game", "day", "{X} returns a board game to the café {dd} late", (3, 5), (1, 2), (6, 10)),
]


@family("conditionals", 2)
def late_fee_rule(rng):
    thing, unit, how, (glo, ghi), (flo, fhi), (clo, chi) = pick(rng, _LATE)
    D, Fe = rng.randint(glo, ghi), rng.randint(flo, fhi)
    C = Fe * rng.randint(clo, chi)
    X = pick(rng, NAMES)

    def fee(d):
        return 0 if d <= D else min(C, Fe * (d - D))

    word = f"{unit}s_charged"

    def prog(d):
        return (f"let late = {d}\nlet {word} = if late <= {D} then 0 else late - {D}\n"
                f"answer ({word}: {word}, uncapped: {Fe} * {word}, fee: min({C}, {Fe} * {word}))")

    def expect(d):
        c = max(0, d - D)
        return f"({word}: {c}, uncapped: {Fe * c}, fee: {fee(d)})"

    def reply(r, d):
        f = fee(d)
        u = plural(d, unit)
        if f == 0:
            return _says(r, f"<Nothing|No fee|$0>: {u} late is within the {plural(D, unit)} <that are free|of grace>.", 4)
        if f == C:
            return _says(r, f"<${C}|The cap, ${C}|${C}, the most it can be>: {plural(d - D, unit)} at ${Fe} would be ${Fe * (d - D)}, <but the fee stops at|which is over the cap of> ${C}.", 4)
        return _says(r, f"<${f}|The fee is ${f}|That's ${f}>: <the first {plural(D, unit)} are free, then|after {plural(D, unit)} free,> {plural(d - D, unit)} at ${Fe}.", 4)

    d = rng.choice([rng.randint(1, D), rng.randint(D + 1, D + C // Fe), rng.randint(D + C // Fe + 1, D + C // Fe + 8),
                    rng.randint(D + 1, D + C // Fe)])
    rule = pick(rng, [
        f"The first {plural(D, unit)} late are free; after that, the fee is ${Fe} per {unit}, up to ${C} at most",
        f"There's no charge for up to {plural(D, unit)} late. After that it's ${Fe} for each extra {unit}, but never more than ${C}",
        f"Late returns cost ${Fe} {an(unit)} {unit}, but only for the time after the first {plural(D, unit)}, and the fee is capped at ${C}",
    ])
    q = spin(rng, "<What does {X} pay|What's the fee|How much is the late fee|What is {X} charged>?").replace("{X}", X)
    ask = spin(rng, pick(rng, [f"<For|With> {thing}: {rule}. {_cap(how.format(X=X, dd=plural(d, unit)))}. {q}",
                               f"{_cap(how.format(X=X, dd=plural(d, unit)))}. The rule: {rule}. {q}",
                               f"{q} {_cap(how.format(X=X, dd=plural(d, unit)))}, and the rule is: {rule}."]))

    def other(r, d0):
        d2 = r.choice([D, D + 1, D + C // Fe + r.randint(1, 6), r.randint(1, D + C // Fe + 5)])
        if d2 == d0:
            d2 += 1
        return Problem(ask=_asks(r, f"<And if it were|What if it had been|And for> {plural(d2, unit)} late?"), program=prog(d2),
                       expect=expect(d2), say=reply(r, d2))

    return Problem(ask=ask, program=prog(d), expect=expect(d), say=reply(rng, d),
                   follow=[lambda r: other(r, d), lambda r: other(r, d)])


# ------------------------------------------------------------------------------------------------- a rule applied again and again

def _step_rules(rng):
    a = rng.choice([1, 3, 5, 7])
    T, s = rng.choice([20, 30, 40, 50]), rng.choice([7, 9, 11, 13])
    b = rng.choice([1, 2, 4, 5])
    return [
        ("if the number is even, halve it; if it is odd, multiply it by 3 and add 1", "n mod 2 = 0", "n div 2", "3 * n + 1",
         lambda n: n // 2 if n % 2 == 0 else 3 * n + 1),
        (f"if the number is even, halve it; otherwise add {a}", "n mod 2 = 0", "n div 2", f"n + {a}",
         lambda n: n // 2 if n % 2 == 0 else n + a),
        (f"if the number is over {T}, take away {s}; otherwise double it", f"n > {T}", f"n - {s}", "2 * n",
         lambda n: n - s if n > T else 2 * n),
        (f"if the number is a multiple of 3, divide it by 3; otherwise add {b}", "n mod 3 = 0", "n div 3", f"n + {b}",
         lambda n: n // 3 if n % 3 == 0 else n + b),
        (f"if the number is below {T}, multiply it by 3; otherwise take away {s}", f"n < {T}", "3 * n", f"n - {s}",
         lambda n: 3 * n if n < T else n - s),
    ]


@family("conditionals", 2)
def halve_or_triple(rng):
    rule, cond, yes, no, f = pick(rng, _step_rules(rng))
    S, K = rng.randint(3, 40), rng.randint(3, 7)

    def run(s0, k):
        seq = [s0]
        for _ in range(k):
            seq.append(f(seq[-1]))
        return seq

    def prog(s0, k):
        return f"answer repeat n from {s0} for step in 1..{k}: if {cond} then {yes} else {no}"

    def path_prog(s0, k):
        return (f"define step_of(n: Int) gives Int = if {cond} then {yes} else {no}\n"
                f"answer repeat xs from [{s0}] for step in 1..{k}: xs + [step_of(last(xs))]")

    seq = run(S, K)
    who = pick(rng, ["<The rule is|Here's the rule|Rule>:", "A number machine works like this:", "We play a number game:", "In a puzzle, each step is:"])
    q = pick(rng, [f"Start at {S} and apply it {K} times. What do you get?", f"Starting from {S}, what is the number after {K} steps?",
                   f"If I start with {S}, where am I after {K} steps?", f"What does {S} become after {K} rounds?",
                   f"Starting at {S}, which numbers come up in {K} steps?", f"Write out the numbers from {S} for {K} steps."])
    ask = spin(rng, pick(rng, [f"{who} {rule}. {q}", f"{q} {who} {rule}."]))
    say = _says(rng, f"<{seq[-1]}|You get {seq[-1]}|It's {seq[-1]}|After {K} steps it's {seq[-1]}><.|: " + " → ".join(map(str, seq)) + ".>", 4) + \
        _says(rng, f"<The number goes|Step by step it goes> " + ", ".join(map(str, seq)) + f"<, so it ends at {seq[-1]}.|.>", 2) + \
        _says(rng, f"<It lands on {seq[-1]}.|You end up with {seq[-1]}.|{seq[-1]} is where it ends.|The answer is {seq[-1]}.>", 2)

    def more(r):
        k2 = K + r.randint(1, 4)
        s2 = run(S, k2)
        return Problem(ask=_asks(r, f"<And after {k2} steps?|What about after {k2} rounds?|Keep going: where is it after {k2} steps?>"),
                       program=prog(S, k2), expect=str(s2[-1]),
                       say=_says(r, f"<{s2[-1]}|It's {s2[-1]}|After {k2} steps, {s2[-1]}>.", 4))

    def start(r):
        S2 = r.randint(3, 40)
        s2 = run(S2, K)
        return Problem(ask=_asks(r, f"<And starting from {S2}?|What if I start at {S2} instead?|Same number of steps from {S2}?>"),
                       program=prog(S2, K), expect=str(s2[-1]),
                       say=_says(r, f"<{s2[-1]}|It ends at {s2[-1]}|From {S2} you get {s2[-1]}>.", 4))

    return Problem(ask=ask, program=path_prog(S, K), expect=_vl(seq), say=say, follow=[more, start])


# ------------------------------------------------------------------------------------------------- counting with words

_WORDS = [("clap", "stomp"), ("beep", "boop"), ("jump", "spin"), ("ding", "dong"), ("hop", "skip"), ("snap", "clap"),
          ("buzz", "hum"), ("ping", "pong")]


@family("conditionals", 2)
def clap_or_stomp(rng):
    w1, w2 = pick(rng, _WORDS)
    a, b = pick(rng, [(x, y) for x in range(3, 8) for y in range(3, 8) if x % y and y % x])
    both = pick(rng, [f"{w1}-{w2}", f"{w1} {w2}", f"{w1} and {w2}"])
    rule = pick(rng, [
        f"for a multiple of {a} you say \"{w1}\", for a multiple of {b} you say \"{w2}\", for a multiple of both you say \"{both}\", and otherwise you say the number",
        f"multiples of {a} are replaced by \"{w1}\", multiples of {b} by \"{w2}\", and numbers that are multiples of both by \"{both}\"; every other number is said as it is",
    ])
    game = pick(rng, ["We count from 1 in a circle", "In a counting game, players count up from 1", "Kids count aloud from 1",
                      "A robot counts up from 1"])

    def word(k):
        return both if k % a == 0 and k % b == 0 else w1 if k % a == 0 else w2 if k % b == 0 else str(k)

    def say_prog(k):
        return (f"let k = {k}\nanswer if k mod {a} = 0 and k mod {b} = 0 then \"{both}\" else if k mod {a} = 0 then \"{w1}\"\n"
                f"  else if k mod {b} = 0 then \"{w2}\" else text(k)")

    def at(r, k, lead=""):
        w = word(k)
        return Problem(ask=_asks(r, lead or f"<And at {k}?|What about {k}?|And what's said at {k}?>"), program=say_prog(k), expect=f'"{w}"',
                       say=_says(r, f"<At {k} you say \"{w}\".|\"{w}\".|You say \"{w}\" at {k}.>" if w != str(k) else
                                 f"<Just the number: {k}.|You simply say {k}.|{k}, since it's a multiple of neither.>", 4))

    mode = pick(rng, ["at", "at", "plain"])
    if mode == "at":
        k = rng.choice([a * b * rng.randint(1, 3), a * rng.randint(1, 9), b * rng.randint(1, 9), rng.randint(1, 60)])
        q = pick(rng, [f"What is said at {k}?", f"What does the player who reaches {k} say?", f"What do you say for {k}?"])
        ask = spin(rng, f"{game}: {rule}. {q}")
        p = at(rng, k)
        p.ask = [ask]
        p.follow = [lambda r: at(r, r.choice([a * b, a * b * 2, r.randint(1, 50)])),
                    lambda r: at(r, r.randint(1, 60))]
        return p
    N = rng.randint(20, 60)
    plain = sum(1 for k in range(1, N + 1) if k % a and k % b)
    q = pick(rng, [f"From 1 to {N}, how many numbers are just said as numbers?", f"Counting up to {N}, how many times is a plain number said?",
                   f"If we count to {N}, how many numbers are said as they are?"])
    ask = spin(rng, f"{game}: {rule}. {q}")
    prog = f"answer count k in 1..{N} where k mod {a} != 0 and k mod {b} != 0"

    def both_count(r):
        m = sum(1 for k in range(1, N + 1) if k % a == 0 and k % b == 0)
        return Problem(ask=_asks(r, f"<And how many times is \"{both}\" said?|How many \"{both}\"s are there up to {N}?>"),
                       program=f"answer count k in 1..{N} where k mod {a} = 0 and k mod {b} = 0", expect=str(m),
                       say=_says(r, f"<{m}|{plural(m, 'time')}|\"{both}\" comes {plural(m, 'time')}>.", 4))

    return Problem(ask=ask, program=prog, expect=str(plain),
                   say=_says(rng, f"<{plain}|{plain} of them|{plain} numbers><.| are said plainly.| are said as they are.>", 6),
                   follow=[both_count, lambda r: at(r, r.randint(1, N))])


# ------------------------------------------------------------------------------------------------- a switch with memory

_SWITCHES = [  # device, measured, unit, on when (below/above), lo, hi
    ("heater", "temperature", "degrees", "below", (15, 19), (20, 23)),
    ("fan", "temperature", "degrees", "above", (19, 22), (24, 28)),
    ("pump", "water level in the tank", "cm", "below", (20, 40), (60, 80)),
    ("dehumidifier", "humidity", "percent", "above", (40, 50), (60, 70)),
    ("greenhouse vent", "temperature", "degrees", "above", (18, 22), (26, 30)),
    ("aquarium heater", "water temperature", "degrees", "below", (22, 24), (26, 27)),
]


@family("conditionals", 2)
def heater_switch(rng):
    dev, what, unit, way, (llo, lhi), (hlo, hhi) = pick(rng, _SWITCHES)
    lo, hi = rng.randint(llo, lhi), rng.randint(hlo, hhi)
    n = rng.randint(5, 8)
    reads = [rng.randint(lo - 3, hi + 3) for _ in range(n)]
    start = rng.random() < 0.3
    on_word = "open" if "vent" in dev else "on"
    off_word = "closed" if "vent" in dev else "off"

    def step(on, t):
        if way == "below":
            return True if t < lo else False if t > hi else on
        return True if t > hi else False if t < lo else on

    def run(rs):
        on, c = start, 0
        for t in rs:
            on = step(on, t)
            c += on
        return on, c

    cond = (f"if t < {lo} then true else if t > {hi} then false else on" if way == "below"
            else f"if t > {hi} then true else if t < {lo} then false else on")
    define = f"define switch(on: Bool, t: Int) gives Bool = {cond}"

    def prog(rs, count):
        if count:
            return (define + f"\nlet run = repeat s from (on: {_tf(start)}, n: 0) for t in {_vl(rs)}:\n"
                    f"  (on: switch(s.on, t), n: s.n + (if switch(s.on, t) then 1 else 0))\nanswer run.n")
        return define + f"\nanswer repeat on from {_tf(start)} for t in {_vl(rs)}: switch(on, t)"

    if way == "below":
        rule = pick(rng, [f"The {dev} turns {on_word} when the {what} drops below {lo} {unit} and {off_word} when it goes above {hi} {unit}; in between, it stays as it was",
                          f"The {dev} switches {on_word} below {lo} {unit}, switches {off_word} above {hi} {unit}, and otherwise keeps its state"])
    else:
        rule = pick(rng, [f"The {dev} turns {on_word} when the {what} goes above {hi} {unit} and {off_word} when it drops below {lo} {unit}; in between, it stays as it was",
                          f"The {dev} switches {on_word} above {hi} {unit}, switches {off_word} below {lo} {unit}, and otherwise keeps its state"])
    st = f"It starts {on_word if start else off_word}."
    rlist = ", ".join(map(str, reads))
    count_q = rng.random() < 0.4
    end_on, c = run(reads)
    q = (pick(rng, [f"For how many of the readings is it {on_word}?", f"After how many readings is the {dev} {on_word}? Count them.",
                    f"How many readings leave it {on_word}?"]) if count_q else
         pick(rng, [f"Is it {on_word} after the last reading?", f"Is the {dev} {on_word} at the end?", f"Is it {on_word} or {off_word} at the end?"]))
    label = {"heater": "temperature readings", "fan": "temperature readings", "pump": "water-level readings from the tank",
             "dehumidifier": "humidity readings", "greenhouse vent": "temperature readings in the greenhouse",
             "aquarium heater": "water-temperature readings"}[dev]
    ask = spin(rng, pick(rng, [f"{rule}. {st} The {label} are {rlist}. {q}",
                               f"The {label}, in order, are {rlist}. {rule}. {st} {q}",
                               f"{q} {rule}. {st} Readings: {rlist}."]))

    def end_reply(r, e):
        return _says(r, f"<{'Yes' if e else 'No'}|{'Yes, it is' if e else 'No, it is ' + off_word}>: <after the last reading it's|it ends up> {on_word if e else off_word}.", 4) \
            if "or" not in q else _says(r, f"<It's {on_word if e else off_word}|{_cap(on_word if e else off_word)}> at the end.", 4)

    def count_reply(r, k):
        return _says(r, f"<{k}|{k} of them|For {plural(k, 'reading')}>.", 4)

    def more(r):
        extra = r.randint(lo - 3, hi + 3)
        rs = reads + [extra]
        e2, c2 = run(rs)
        if count_q:
            return Problem(ask=_asks(r, f"<And if one more reading of {extra} came in?|Add a reading of {extra}. How many now?>"),
                           program=prog(rs, True), expect=str(c2), say=count_reply(r, c2))
        return Problem(ask=_asks(r, f"<And after one more reading of {extra}?|Then the next reading is {extra}. {_cap(on_word)} or {off_word} now?>"),
                       program=prog(rs, False), expect=_tf(e2),
                       say=_says(r, f"<It's {on_word if e2 else off_word}|{_cap(on_word if e2 else off_word)}><.| after that.>", 4))

    if count_q:
        return Problem(ask=ask, program=prog(reads, True), expect=str(c), say=count_reply(rng, c), follow=[more])
    return Problem(ask=ask, program=prog(reads, False), expect=_tf(end_on), say=end_reply(rng, end_on), follow=[more])


# ------------------------------------------------------------------------------------------------- k out of n

_VOTES = [  # thing, sensors, what is read, compare, range of the limit, unit
    ("the smoke alarm sounds", "smoke sensors", "read above", ">", (40, 70), ""),
    ("the flood alarm goes off", "water sensors", "show more than", ">", (5, 20), " cm"),
    ("the dive passes", "judges", "give it", ">=", (5, 7), " points or more"),
    ("the batch is rejected", "sample bags", "weigh less than", "<", (480, 500), " g"),
    ("a frost warning goes out", "thermometers", "read below", "<", (0, 3), " degrees"),
    ("the bridge is closed", "wind gauges", "show more than", ">", (60, 90), " km/h"),
]


@family("conditionals", 2)
def alarm_votes(rng):
    what, sensors, verb, op, (tlo, thi), unit = pick(rng, _VOTES)
    T = rng.randint(tlo, thi)
    n = rng.choice([3, 3, 4, 5])
    k = rng.randint(2, n - 1) if n > 3 else 2
    spread = max(3, T // 5)
    test = {">": lambda x: x > T, ">=": lambda x: x >= T, "<": lambda x: x < T}[op]
    want = rng.random() < 0.5
    for _ in range(100):
        reads = [max(0, T + rng.randint(-spread, spread)) for _ in range(n)]
        if (sum(map(test, reads)) >= k) == want:
            break
    if op == ">=" and unit == " points or more":
        reads = [min(10, x) for x in reads]
    hits = sum(map(test, reads))
    rule = f"if at least {k} of the {n} {sensors} {verb} {T}{unit}, {what}"
    rl = and_list([f"{x}{'' if op == '>=' else unit}" for x in reads])
    q = pick(rng, [f"<Does that happen here|Is that the outcome|Does it happen this time>?",
                   f"With these readings, <is the rule triggered|does the rule kick in>?"])
    ask = spin(rng, pick(rng, [f"<The rule|Rule>: {rule}. The readings are {rl}. {q}",
                               f"<The readings are|Here are the readings:|We got> {rl}. {_cap(rule)}. {q}",
                               f"{_cap(rule)}. <Today|This time|Right now> the readings are {rl}. {q}"]))

    def prog(rs, kk):
        return f"let readings = {_vl(rs)}\nlet hits = count x in readings where x {op} {T}\nanswer (hits: hits, triggered: hits >= {kk})"

    def expect(rs, kk):
        h = sum(map(test, rs))
        return f"(hits: {h}, triggered: {_tf(h >= kk)})"

    def reply(r, rs, kk):
        h = sum(map(test, rs))
        ok = h >= kk
        hs = "none of them" if h == 0 else f"{h} of them"
        return _says(r, f"<{'Yes' if ok else 'No'}>: {hs} <{'meets' if h == 1 else 'meet'} the mark|{'counts' if h == 1 else 'count'}>, and {kk} are needed.", 3) + \
            _says(r, f"<{'Yes' if ok else 'No'}, {'since' if ok else 'because'} {hs} <{'meets' if h == 1 else 'meet'} the mark|{'counts' if h == 1 else 'count'}>|{_cap(hs)} <{'meets' if h == 1 else 'meet'} the mark|{'counts' if h == 1 else 'count'}>, so {'yes' if ok else 'no'}>.", 3)

    def change(r):
        i = r.randrange(n)
        rs = list(reads)
        old = rs[i]
        rs[i] = T + (spread if not test(old) else -spread) if op != "<" else T + (-spread if not test(old) else spread)
        rs[i] = max(0, rs[i])
        return Problem(ask=_asks(r, f"<And if the reading of {old} had been {rs[i]}?|What if {old} were {rs[i]} instead?>"),
                       program=prog(rs, k), expect=expect(rs, k), say=reply(r, rs, k))

    def need_more(r):
        k2 = k + 1 if k < n else k - 1
        return Problem(ask=_asks(r, f"<And if the rule needed {k2} of them|What if {k2} were needed instead>?"),
                       program=prog(reads, k2), expect=expect(reads, k2), say=reply(r, reads, k2))

    return Problem(ask=ask, program=prog(reads, k), expect=expect(reads, k), say=reply(rng, reads, k),
                   follow=[change, need_more])


# ------------------------------------------------------------------------------------------------- opening hours on a date

_PLACES = ["the library", "the bakery", "the pharmacy", "the post office", "the museum", "the bike shop", "the café",
           "the town pool", "the hardware store", "the flower shop"]


@family("conditionals", 3)
def opening_hours(rng):
    import datetime as dt
    place = pick(rng, _PLACES)
    h1, h2 = rng.choice([8, 9, 10]), rng.choice([16, 17, 18])
    h3, h4 = rng.choice([9, 10]), rng.choice([13, 14, 15])
    sun = rng.random() < 0.3
    h5, h6 = 11, rng.choice([15, 16])

    def open_at(d, h, m):
        wd = d.weekday()
        t = (h, m)
        if wd == 6:
            return sun and (h5, 0) <= t < (h6, 0)
        if wd == 5:
            return (h3, 0) <= t < (h4, 0)
        return (h1, 0) <= t < (h2, 0)

    def draw(r, want):
        for _ in range(200):
            d = dt.date(r.choice([2026, 2027, 2028]), r.randint(1, 12), r.randint(1, 28))
            h, m = r.randint(7, 19), pick(r, [0, 15, 30, 45, 10, 50])
            if want is None or open_at(d, h, m) == want:
                return d, h, m
        return d, h, m

    sun_txt = f"{h5}:00 to {h6}:00 on Sundays" if sun else "closed on Sundays"
    sun_v = f"t >= time({h5}, 0) and t < time({h6}, 0)" if sun else "false"
    hours = pick(rng, [f"{h1}:00 to {h2}:00 on weekdays, {h3}:00 to {h4}:00 on Saturdays, and {sun_txt}",
                       f"Monday to Friday {h1}:00-{h2}:00, Saturday {h3}:00-{h4}:00, {'Sunday ' + str(h5) + ':00-' + str(h6) + ':00' if sun else 'Sunday closed'}"])

    def prog(d, h, m):
        return (f"let day = weekday(date({d.year}, {d.month}, {d.day}))\nlet t = time({h}, {m})\n"
                f"answer if day = sunday then {sun_v}\n  else if day = saturday then t >= time({h3}, 0) and t < time({h4}, 0)\n"
                f"  else t >= time({h1}, 0) and t < time({h2}, 0)")

    def reply(r, d, h, m):
        ok = open_at(d, h, m)
        wd = _DAYS[d.weekday()]
        span = (f"{h5}:00 to {h6}:00" if sun else None) if wd == "Sunday" else f"{h3}:00 to {h4}:00" if wd == "Saturday" else f"{h1}:00 to {h2}:00"
        why = (f"that's a Sunday, and it's closed on Sundays" if span is None else
               f"that's a {wd}, and on {'that day' if wd in ('Saturday', 'Sunday') else 'weekdays'} it's open {span}")
        return _says(r, f"<{'Yes' if ok else 'No'}|{'Yes, it' + chr(39) + 's open' if ok else 'No, it' + chr(39) + 's closed'}>: {why}.", 4) + \
            _says(r, f"{'Open' if ok else 'Closed'}<.|: {why}.>", 2)

    d, h, m = draw(rng, rng.random() < 0.5)
    when = pick(rng, [f"on {d.day} {MONTHS_[d.month - 1]} {d.year} at {_hm(h, m)}", f"at {_hm(h, m)} on {d.day} {MONTHS_[d.month - 1]} {d.year}"])
    q = pick(rng, [f"Is it open {when}?", f"Will it be open {when}?", f"Can I go there {when}?", f"Is {place} open {when}?"])
    ask = spin(rng, pick(rng, [f"{_cap(place)} is open {hours}. {q}", f"<Opening hours for|Hours at> {place}: {hours}. {q}",
                               f"Is {place} open {when}? <Its|The> hours are {hours}."]))

    def same_day(r):
        h2_, m2 = r.randint(7, 19), pick(r, [0, 30, 15, 45])
        return Problem(ask=_asks(r, f"<And at {_hm(h2_, m2)} that day?|What about {_hm(h2_, m2)} on the same day?>"),
                       program=prog(d, h2_, m2), expect=_tf(open_at(d, h2_, m2)), say=reply(r, d, h2_, m2))

    def other_day(r):
        d2, h2_, m2 = draw(r, not open_at(d, h, m))
        return Problem(ask=_asks(r, f"<And on {d2.day} {MONTHS_[d2.month - 1]} {d2.year} at {_hm(h2_, m2)}?|What about {_hm(h2_, m2)} on {d2.day} {MONTHS_[d2.month - 1]} {d2.year}?>"),
                       program=prog(d2, h2_, m2), expect=_tf(open_at(d2, h2_, m2)), say=reply(r, d2, h2_, m2))

    return Problem(ask=ask, program=prog(d, h, m), expect=_tf(open_at(d, h, m)), say=reply(rng, d, h, m), follow=[same_day, other_day])


MONTHS_ = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]


# ------------------------------------------------------------------------------------------------- a rule, an exception, and an exception to it

# (base is allowed?, rule, exception, exception to it, the question, yes / no for the exception, yes / no for its exception,
#  Veri names, what is allowed)
_EXC = [
    (True, "Dogs are welcome in the park", "but not in the playground", "unless they are guide dogs",
     "May {X}'s dog go there?", ("{X}'s dog is in the playground", "{X}'s dog is on the lawn"),
     ("it is a guide dog", "it is a pet"), ("playground", "guide")),
    (False, "Eating is not allowed in the library", "except in the café corner", "and even there, not hot food",
     "Is {X} allowed to eat there?", ("{X} is in the café corner", "{X} is at a reading desk"),
     ("{X}'s food is hot", "{X} has a cold sandwich"), ("corner", "hot")),
    (True, "Staff can work from home on any day", "except Mondays", "unless they have a note from the manager",
     "Can {X} work from home?", ("it's a Monday", "it's a Wednesday"), ("{X} has a note from the manager", "{X} has no note"),
     ("monday_", "note")),
    (False, "Pupils may not leave school at lunch", "except older pupils in the last year", "but not those on detention",
     "May {X} leave at lunch?", ("{X} is in the last year", "{X} is in the second year"), ("{X} is on detention", "{X} isn't on detention"),
     ("last_year", "detention")),
    (True, "Every ticket includes one free bag", "except the cheapest fares", "unless you are a frequent flyer",
     "Does {X} get a free bag?", ("{X} has one of the cheapest fares", "{X} has a standard fare"),
     ("{X} is a frequent flyer", "{X} isn't a frequent flyer"), ("cheap", "flyer")),
    (False, "No ball games on the lawn", "except at weekends", "and never while the grass is wet",
     "Can {X} play football on the lawn?", ("it's a Saturday", "it's a Thursday"), ("the grass is wet", "the grass is dry"),
     ("weekend", "wet")),
    (True, "Shop returns are always accepted", "except for sale items", "unless the item is faulty",
     "Can {X} return it?", ("{X} bought it in the sale", "{X} paid full price"), ("it is faulty", "it works fine"),
     ("sale", "faulty")),
    (False, "Phones must stay in bags during the exam", "except for students who need them for a medical app",
     "but they still have to be on silent", "Is {X}'s phone allowed out?",
     ("{X} needs a medical app", "{X} doesn't need any app"), ("the phone has its sound on", "the phone is on silent"),
     ("medical", "sound")),
]


@family("conditionals", 2)
def exception_rule(rng):
    base, rule, exc, exc2, q, ft, gt, (ve, vg) = pick(rng, _EXC)
    X = pick(rng, NAMES)
    ft = tuple(x.replace("{X}", X) for x in ft)
    gt = tuple(x.replace("{X}", X) for x in gt)
    q = q.replace("{X}", X)
    # allowed: base unless the exception holds; in the exception, the second exception turns it back
    # base True:  if e then g else true        base False: if e then not g else false
    second_turns_back = exc2.startswith("unless")

    def prog(e, g):
        if base and second_turns_back:
            expr = f"if {ve} then {vg} else true"
        elif base:
            expr = f"if {ve} then not {vg} else true"
        elif second_turns_back:
            expr = f"if {ve} then {vg} else false"
        else:
            expr = f"if {ve} then not {vg} else false"
        return f"let {ve} = {_tf(e)}\nlet {vg} = {_tf(g)}\nanswer {expr}"

    e, g = rng.random() < 0.65, rng.random() < 0.5
    ok = _allowed(base, second_turns_back, e, g)
    facts = [_cap(ft[0 if e else 1]) + ".", _cap(gt[0 if g else 1]) + "."]
    full = f"{rule}, {exc}, {exc2}."
    ask = spin(rng, pick(rng, [f"{full} {' '.join(facts)} {q}", f"<The rule|Here's the rule>: {full[0].lower() + full[1:]} {' '.join(facts)} {q}",
                               f"{q} {full} {' '.join(facts)}", f"<A notice says|The sign says>: \"{full}\" {' '.join(facts)} {q}"]))

    def reply(r, e2, g2):
        ok2 = _allowed(base, second_turns_back, e2, g2)
        f1 = ft[0 if e2 else 1]
        if not e2:
            why = f"{f1}, so the exception doesn't <apply|come in>"
        elif g2:
            why = f"{f1}, so the exception applies, but {gt[0]}, and the last part of the rule covers that"
        else:
            why = f"{f1}, so the exception applies, and the last part <doesn't come in|doesn't change that>, since {gt[1]}"
        return _says(r, f"<{'Yes' if ok2 else 'No'}>: {why}.", 4) + _says(r, f"{'Yes' if ok2 else 'No'}<.|; {why}.>", 2)

    def flip(r, which):
        e2, g2 = (not e, g) if which == 0 else (e, not g)
        what = ft[0 if e2 else 1] if which == 0 else gt[0 if g2 else 1]
        return Problem(ask=_asks(r, f"<And if|What if> {what}?"), program=prog(e2, g2), expect=_tf(_allowed(base, second_turns_back, e2, g2)),
                       say=reply(r, e2, g2))

    return Problem(ask=ask, program=prog(e, g), expect=_tf(ok), say=reply(rng, e, g),
                   follow=[lambda r: flip(r, 0), lambda r: flip(r, 1)])


def _allowed(base, back, e, g):
    if not e:
        return base
    if base:
        return g if back else not g
    return g if back else not g


# ------------------------------------------------------------------------------------------------- tracing code

def _code(rng):
    """(python-like lines, plain lines, Veri lines over x ending in an answer, the value for x)."""
    kind = pick(rng, ["nested", "chain", "seq"])
    A, B, C, D, E = rng.randint(5, 20), rng.randint(1, 9), rng.randint(2, 5), 0, rng.randint(2, 9)
    m = rng.choice([2, 3])
    if kind == "nested":
        py = [f"if x > {A}:", f"    if x % {m} == 0:", f"        y = x // {m}", "    else:", f"        y = x + {B}", "else:",
              f"    y = {C} * x", "print(y)"]
        pl = [f"IF x > {A} THEN", f"    IF x mod {m} = 0 THEN", f"        y = x div {m}", "    ELSE", f"        y = x + {B}",
              "    END IF", "ELSE", f"    y = {C} * x", "END IF", "OUTPUT y"]
        ve = [f"answer if x > {A} then (if x mod {m} = 0 then x div {m} else x + {B}) else {C} * x"]
        fn = lambda x: (x // m if x % m == 0 else x + B) if x > A else C * x  # noqa: E731
    elif kind == "chain":
        D = A + rng.randint(4, 12)
        py = [f"if x < {A}:", f"    y = x + {B}", f"elif x < {D}:", f"    y = x * {C}", "else:", f"    y = x - {E}", "print(y)"]
        pl = [f"IF x < {A} THEN", f"    y = x + {B}", f"ELSE IF x < {D} THEN", f"    y = x * {C}", "ELSE", f"    y = x - {E}", "END IF", "OUTPUT y"]
        ve = [f"answer if x < {A} then x + {B} else if x < {D} then x * {C} else x - {E}"]
        fn = lambda x: x + B if x < A else x * C if x < D else x - E  # noqa: E731
    else:
        py = ["y = x", f"if y > {A}:", f"    y = y - {B}", f"if y % {m} == 0:", f"    y = y + {C}", "print(y)"]
        pl = ["y = x", f"IF y > {A} THEN y = y - {B}", f"IF y mod {m} = 0 THEN y = y + {C}", "OUTPUT y"]
        ve = [f"let y1 = if x > {A} then x - {B} else x", f"answer if y1 mod {m} = 0 then y1 + {C} else y1"]

        def fn(x):
            y = x - B if x > A else x
            return y + C if y % m == 0 else y
    return py, pl, ve, fn, (A, D)


@family("conditionals", 2)
def trace_code(rng):
    py, pl, ve, fn, (A, D) = _code(rng)
    lines = py if rng.random() < 0.55 else pl
    x = rng.choice([A - rng.randint(1, 4), A, A + rng.randint(1, 6), (D or A) + rng.randint(0, 5), rng.randint(1, 30)])
    x = max(1, x)
    block = "\n".join(lines)
    q = pick(rng, [f"What does it print for x = {x}?", f"If x is {x}, what is the output?", f"What comes out when x = {x}?",
                   f"Run it in your head with x = {x}. What's printed?", f"What is y at the end if x starts as {x}?"])
    lead = pick(rng, ["Here's some code:", "Look at this pseudo-code:", "My program does this:", "Trace this:",
                      "A short piece of code:", "From my homework:"])
    ask = f"{lead}\n{block}\n{q}" if rng.random() < 0.7 else f"{q}\n{block}"

    def prog(xx):
        return f"let x = {xx}\n" + "\n".join(ve)

    def reply(r, xx):
        v = fn(xx)
        return _says(r, f"<It prints {v}.|{v}.|The output is {v}.|The value of y ends up as {v}, so it prints {v}.|For x = {xx} it gives {v}.|"
                        f"You get {v}.|The code outputs {v}.|With x = {xx}, the output is {v}.|It gives {v} for that input.|That run ends with y = {v}.>", 6)

    def other(r):
        x2 = max(1, r.choice([A, A + 1, A - 1, (D or A) + 1, r.randint(1, 40)]))
        return Problem(ask=_asks(r, f"<And for x = {x2}?|What about x = {x2}?|And if x is {x2}?|Same code, x = {x2}?>"),
                       program=prog(x2), expect=str(fn(x2)), say=reply(r, x2))

    return Problem(ask=ask, program=prog(x), expect=str(fn(x)), say=reply(rng, x), follow=[other, other])


# ------------------------------------------------------------------------------------------------- two rules, and their order

def _order_rules(rng):
    """(first rule, second rule, Veri for each step over v, Python for each step, the noun, money?)"""
    P = rng.choice([10, 15, 20, 25])
    L1 = rng.choice([40, 50, 60, 80])
    L2 = L1 + rng.choice([5, 10, 15])
    D = rng.choice([4, 5, 6, 8])
    G = rng.choice([100, 150, 200])
    Bn = rng.choice([20, 30, 50])
    V = rng.choice([5, 10])
    return pick(rng, [
        (f"take {P}% off if the total is over ${L1}", f"add ${D} delivery if what's left is under ${L2}",
         (f"if v > {L1} then v - {P}% * v else v", f"if v < {L2} then v + {D} else v"),
         (lambda v: v - F(P, 100) * v if v > L1 else v, lambda v: v + D if v < L2 else v), "total", True,
         rng.randint(L1 - 15, L2 + 20)),
        (f"double the points if the score is at least {G}", f"add a bonus of {Bn} if the points are under {2 * G}",
         (f"if v >= {G} then 2 * v else v", f"if v < {2 * G} then v + {Bn} else v"),
         (lambda v: 2 * v if v >= G else v, lambda v: v + Bn if v < 2 * G else v), "score", False,
         rng.randint(G - 40, G + 60)),
        (f"take ${V} off with the voucher if the bill is ${L1} or more", f"add a {P}% service charge if the bill is then over ${L1 - V}",
         (f"if v >= {L1} then v - {V} else v", f"if v > {L1 - V} then v + {P}% * v else v"),
         (lambda v: v - V if v >= L1 else v, lambda v: v + F(P, 100) * v if v > L1 - V else v), "bill", True,
         rng.randint(L1 - 12, L1 + 12)),
    ])


@family("conditionals", 2)
def two_rules_order(rng):
    r1, r2, (v1, v2), (f1, f2), noun, cash, start = pick(rng, [_order_rules(rng)])
    amount = (lambda x: money(x)) if cash else (lambda x: vnum(x))

    def prog(s, first, second):
        return (f"let start = {s}\nlet after = {first.replace('v', 'start')}\n"
                f"answer (after_first: after, final: {second.replace('v', 'after')})")

    def rec(s, a, b):
        return f"(after_first: {vnum(a(s))}, final: {vnum(b(a(s)))})"

    def result(s, a, b):
        return b(a(s))

    res = result(start, f1, f2)
    sv = amount(start)
    for _ in range(30):
        if result(start, f1, f2) != result(start, f2, f1) or rng.random() < 0.2:
            break
        start = start + rng.choice([-9, -5, 5, 9])
    res = result(start, f1, f2)
    sv = amount(start)
    q = pick(rng, [f"<What do I pay|What's the final {noun}>?" if cash else "What's the final score?",
                   "What's the final amount?" if cash else "What does it end up as?",
                   f"How much is it in the end?" if cash else "What is the score after both rules?",
                   f"What do we end up with?", f"Where does that leave the {noun}?", f"Work out the final {noun}, please."])
    ask = spin(rng, pick(rng, [f"<First|Step one:> {r1}; then {r2}. The {noun} starts at {sv}. {q}",
                               f"The {noun} is {sv}. <The rules, in order|Two rules apply, in this order>: first {r1}, then {r2}. {q}",
                               f"{q} The {noun} is {sv}; first {r1}, and after that {r2}.",
                               f"<There are two rules.|Two rules, one after the other.> First, {r1}. Second, {r2}. <If|When> the {noun} is {sv}, <what is the result|what comes out at the end|what do you get>?",
                               f"<We|I> have a {noun} of {sv}. The rule is to {r1}, and then to {r2}. {q}",
                               f"Apply these in order to a {noun} of {sv}: (1) {r1}; (2) {r2}. {q}"]))
    mid = f1(start)
    say = _says(rng, f"<{amount(res)}|It comes to {amount(res)}|The final {noun} is {amount(res)}><.|: after the first rule it's {amount(mid)}, then the second rule gives {amount(res)}.>", 4) + \
        _says(rng, f"<In the end it's {amount(res)}.|You end up with {amount(res)}.|That leaves {amount(res)}.|The first rule makes it {amount(mid)}, and the second makes it {amount(res)}.|"
                   f"After both rules: {amount(res)}.>", 3)

    def swapped(r):
        sw = result(start, f2, f1)
        mid2 = f2(start)
        same = sw == res
        return Problem(ask=_asks(r, "<And if the two rules were applied the other way round?|What if the second rule came first?|And in the opposite order?>"),
                       program=prog(start, v2, v1), expect=rec(start, f2, f1),
                       say=_says(r, f"<{amount(sw)}|Then it's {amount(sw)}><.|: {amount(mid2)} after the first step, then {amount(sw)}.>" +
                                 (" <The same, this time.|The order makes no difference here.>" if same else
                                  " <So the order matters.|Different, so the order matters.>"), 4))

    def other(r):
        s2 = start + r.choice([-12, -7, -4, 4, 7, 12])
        rr = result(s2, f1, f2)
        return Problem(ask=_asks(r, f"<And if the {noun} were {amount(s2)}?|What about a {noun} of {amount(s2)}?|And starting from {amount(s2)}?>"),
                       program=prog(s2, v1, v2), expect=rec(s2, f1, f2),
                       say=_says(r, f"<{amount(rr)}|It comes to {amount(rr)}|Then the final {noun} is {amount(rr)}>.", 4))

    return Problem(ask=ask, program=prog(start, v1, v2), expect=rec(start, f1, f2), say=say, follow=[swapped, other])

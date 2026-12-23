"""Rebuild affected conversations from the R2 release. Keep untouched rows byte-for-byte."""
import argparse
from collections import Counter
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import random
import subprocess
from types import SimpleNamespace

import gen
import core
_runner = core.run_veri
import free
core.run_veri = _runner


def holdouts(folder):
    questions, ids = set(), set()
    for stem in ["dev300", "f4_in", "g4_in"]:
        with (folder / (stem + ".jsonl")).open(encoding="utf8") as f:
            for line in f:
                row = json.loads(line)
                questions.add(normal(row["messages"][1]["content"]))
                ids.add(row["id"].split("~")[0])
    with (gen.DATA / "free/test.jsonl").open(encoding="utf8") as f:
        for line in f:
            ids.update(json.loads(line)["spec"]["items"])
    return questions, ids


def normal(q):
    return " ".join(q.lower().split())


@lru_cache(None)
def held(item):
    return free.Item(*item.split("/", 1)).held


def overlaps(row, questions, ids):
    return (normal(row["conversations"][1]["value"]) in questions
            or any(i in ids or held(i) for i in row["spec"].get("items", [])))


def affected(row):
    spec = row["spec"]
    steps = spec.get("steps", [])
    if "check:corrected" in steps:
        return "corrected"
    if any(s.startswith("check:") for s in steps):
        return "check"
    if any(s == "follow" and f.startswith("contrast/") for s, f in zip(steps, spec.get("families", []))):
        return "contrast"
    return ""


def key(row):
    return sha256(gen.same_key(row).encode()).digest()


def install_batch(proc):
    """Use Veri's streaming interface for plain results. Leave rich outputs and lookup setup to run."""
    run = core.run_veri

    @lru_cache(maxsize=30000)
    def evaluate(prog, setup=""):
        if not setup and "lookup(" not in prog:
            proc.stdin.write(json.dumps(prog.strip()) + "\n")
            proc.stdin.flush()
            response = json.loads(proc.stdout.readline())
            if (response["ok"] and response["answer"] and not response["checks"] and not response["proves"]
                    and response["evidence"]["kind"] == "computed" and not response["tool_log"]):
                text = "answer: " + response["answer"]["text"] + "\nevidence: computed"
                if len(text) <= core.MAX_RESULT_CHARS:
                    return text
        return run(prog, setup)
    gen.run_veri = core.run_veri = evaluate


# Selectable families for deliberate input revisions. No arbitrary number substitution.
SOURCES = [
    ("arithmetic", "two_numbers"), ("arithmetic", "percent_of"), ("ages", "age_at_birth"),
    ("everyday", "eat_per_day"), ("everyday", "give_and_get"), ("counting", "round_table"),
    ("counting", "birthday_month"), ("geometry", "circle_area"), ("contrast", "nights_and_tax"),
    ("contrast", "topped_up"), ("contrast", "rate_both_ways"),
]


def correction_example(args, idx):
    """Keep a numeric revision in each replaced correction slot. A separate question can set the level."""
    rng = random.Random(f"{args.seed}:{idx}:corrected")
    turns = [{"from": "system", "value": gen.SYSTEM}]
    steps, families = [], []

    def add(step, problem, question, reply):
        steps.append(step)
        families.append(problem.kind + "/" + problem.family)
        turns.extend([{"from": "human", "value": question}, {"from": "gpt", "value": reply}])

    for _ in range(40):
        p = core.draw(rng, *rng.choice(SOURCES))
        if core.problem_level(p) > args.level or core.verify(p):
            continue
        ask = rng.choice(p.ask)
        reply = gen.veri_turn(rng, p)
        pairs = gen.check_exchange(rng, p, ask, ask + " " + reply, args.level, "corrected")
        if pairs and pairs[-1][0] == "check:corrected":
            break
    else:
        raise ValueError("no eligible correction")
    add("open", p, ask, reply)
    if rng.random() < 0.25:
        add("check:misread", p, core.spin(rng, gen.MISREAD), core.spin(rng, gen.ASK_BACK))
    for step, q, a in pairs:
        add(step, p, q, a)
    if core.problem_level(p) < args.level:
        for _ in range(40):
            other = gen.draw_level(rng, args.level, True)
            if other.obey or other.holds or other.docs is not None or core.verify(other):
                continue
            add("switch", other, rng.choice(gen.BRIDGES) + " " + rng.choice(other.ask), gen.veri_turn(rng, other))
            turns[-2]["value"] = turns[-2]["value"].strip()
            break
        else:
            raise ValueError("no appropriate final question")
    spec = dict(exchanges=len(steps), steps=steps, families=families, typing="clean", wording=["plain"]*len(steps), level=args.level)
    row = dict(id=f"v2-{args.seed}-{idx:08d}", voice=False, strand="compute", spec=spec, conversations=turns)
    spec["levels"] = core.record_levels(row)
    return row


def check_row(row, level, totals):
    spec = row["spec"]
    levels = core.record_levels(row)
    if spec["levels"] != levels or max(levels, default=1) != level or spec["level"] != level:
        raise ValueError("level mismatch " + row["id"])
    previous = []
    given = ""
    for step, family, rules, users, replies in core.by_step(row):
        for q, a in zip(users, replies, strict=True):
            given += " " + q
            programs = [p for p, _ in gen._BLOCK.findall(a)]
            if step.startswith("check:"):
                if step == "check:corrected" and (len(programs) != 1 or tuple(family.split("/")) not in SOURCES):
                    raise ValueError("unexpected correction " + row["id"])
                if step in ("check:sure", "check:wrong", "check:other") and programs and previous == programs:
                    raise ValueError("repeated program " + row["id"])
                if step == "check:stop" and (programs or a != row["conversations"][-1]["value"]):
                    raise ValueError("stop continued " + row["id"])
                if "--" in gen._BLOCK.sub("", a):
                    raise ValueError("comment in reply " + row["id"])
                totals[step] += 1
            if core.unprinted(gen._BLOCK.sub("", a), given + " " + " ".join(" ".join(x) for x in gen._BLOCK.findall(a))):
                raise ValueError("unsupported number " + row["id"])
            given += " " + a
            previous = programs


def rebuild(level, inputs, dest):
    name = f"level{level}_{core.LEVELS[level-1]}"
    src = gen.DATA / (name + "_r2") / "scripts.jsonl"
    folder = dest / (name + "_r3")
    folder.mkdir(exist_ok=False, parents=True)
    questions, ids = holdouts(inputs)
    totals, reasons = Counter(), Counter()
    seen, tasks = set(), []
    args = SimpleNamespace(level=level, seed=300+level, kind=None, family=None, file=None, reword=0, system=gen.SYSTEM)
    if gen.BROKEN:
        raise RuntimeError(gen.BROKEN)
    h = sha256()
    with src.open("rb") as f:
        for n, line in enumerate(f, 1):
            h.update(line)
            row = json.loads(line)
            cause = "overlap" if overlaps(row, questions, ids) else affected(row)
            if cause:
                tasks.append((n, cause, int(row["id"].rsplit("-",1)[1])))
                reasons[cause] += 1
            else:
                seen.add(key(row))
    if n != 400000 or len(seen) + len(tasks) != n:
        raise ValueError("unexpected size or duplicate")
    print(name, "replacing", len(tasks), dict(reasons), flush=True)
    gen.level_profile()
    print(name, "family profile ready", flush=True)
    rejects = Counter()
    counter = 1000000
    with (folder / "regenerated.jsonl").open("xb") as new, (folder / "indices.txt").open("x") as indices:
        for done, (pos, cause, old) in enumerate(tasks,1):
            for attempt in range(100):
                if attempt == 0 and cause in ("check", "contrast"):
                    idx = old
                    replay = SimpleNamespace(**vars(args))
                    replay.seed = 200 + level
                    try:
                        record, why = gen.build(idx, replay, None)
                    except (ValueError, IndexError, TypeError, ZeroDivisionError) as error:
                        rejects[type(error).__name__] += 1
                        continue
                else:
                    counter += 1
                    if cause == "corrected":
                        try:
                            record = correction_example(args, counter)
                        except (ValueError, IndexError, TypeError, ZeroDivisionError) as error:
                            rejects[type(error).__name__] += 1
                            continue
                    else:
                        try:
                            record, why = gen.build(counter, args, None)
                        except (ValueError, IndexError, TypeError, ZeroDivisionError) as error:
                            rejects[type(error).__name__] += 1
                            continue
                if record is None or overlaps(record, questions, ids) or key(record) in seen:
                    continue
                if attempt == 0 and cause in ("check", "contrast"):
                    record["id"] = f"v2-{args.seed}-{idx:08d}"
                counted = Counter()
                try:
                    check_row(record, level, counted)
                except ValueError as error:
                    rejects[str(error).rsplit(" ", 1)[0]] += 1
                    continue
                totals.update(counted)
                seen.add(key(record))
                new.write((json.dumps(record,ensure_ascii=False)+"\n").encode())
                print(pos, file=indices)
                break
            else:
                raise ValueError(f"unable to replace {pos}")
            if done == 100 or done % 2000 == 0:
                print(name, done, "/", len(tasks), flush=True)
    if len(seen)!=400000:
        raise ValueError("deduplication failed")
    out = folder / "scripts.jsonl"
    h2, written = sha256(), sha256()
    with src.open("rb") as f, (folder/"regenerated.jsonl").open("rb") as new, out.open("xb") as merged:
        pending = iter(tasks)
        slot = next(pending,None)
        for i,line in enumerate(f,1):
            h2.update(line)
            if slot and i == slot[0]:
                line = next(new)
                slot = next(pending,None)
            merged.write(line)
            written.update(line)
        if slot or new.readline() or h.digest()!=h2.digest():
            raise ValueError("input changed during rebuild")
    info = dict(source_sha256=h.hexdigest(), sha256=written.hexdigest(), conversations=len(seen),
                regenerated=len(tasks), reasons=reasons, checks=totals, rejected=rejects)
    (folder/"rebuild.json").write_text(json.dumps(info,indent=2)+"\n",encoding="utf8")
    print(name, info, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("level", type=int, choices=range(1,6))
    parser.add_argument("--inputs", type=Path, required=True, help="AweMod evaluation inputs directory")
    parser.add_argument("--out", type=Path, required=True, help="fresh staging root")
    ns = parser.parse_args()
    with subprocess.Popen([core.VERI_EXE,"batch","--no-clock"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf8") as worker:
        install_batch(worker)
        rebuild(ns.level, ns.inputs, ns.out)

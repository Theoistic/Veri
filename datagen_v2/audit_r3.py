"""Check the release against the inputs, the holdouts, and Bantam's own Veri."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import re
import subprocess
from pathlib import Path
import time
from rebuild import gen, core, holdouts, overlaps, affected, key, check_row


def require(ok, detail):
    if not ok:
        raise ValueError(detail)


def audit(folder, inputs, bantam):
    info = json.loads((folder / "rebuild.json").read_text(encoding="utf8"))
    level = int(folder.name[5])
    original = gen.DATA / folder.name.replace("_r3", "_r2") / "scripts.jsonl"
    changed = folder/"regenerated.jsonl"
    result = folder/"veri.json"
    if not result.exists():
        subprocess.run([bantam, "veri", "--check", changed, "--report", result, "--show", "5"], check=True)
    report = json.loads(result.read_text(encoding="utf8"))
    require(report["conversations"] == info["regenerated"] and report["differ"] == 0, report)
    counts, kinds, actions = Counter(), Counter(), Counter()
    warnings = Counter()
    examples = []
    seen, unique = set(), set()
    questions, blocked = holdouts(inputs)
    h, h2 = sha256(), sha256()
    # Check provenance byte-for-byte. Recheck levels, current family invariants, and lints
    # on regenerated rows. Retained R2 lines already passed the previous execution checks.
    with original.open("rb") as old, (folder / "scripts.jsonl").open("rb") as new, changed.open("rb") as edits:
        for pos, (a,b) in enumerate(zip(old, new, strict=True),1):
            h.update(a)
            h2.update(b)
            row = json.loads(b)
            spec = row["spec"]
            rid = row["id"]
            require(not overlaps(row,questions,blocked), rid)
            require(spec["level"] == level and max(spec["levels"],default=1) == level, rid)
            digest = key(row)
            require(rid not in seen and digest not in unique, rid)
            seen.add(rid)
            unique.add(digest)
            counts["total"] += 1
            counts["programs"] += b.count(b"<|veri|>")
            if a == b:
                require(not affected(row), rid)
                continue
            require(b == next(edits), rid)
            counts["rebuilt"] += 1
            check_row(row,level,actions)
            steps = spec.get("steps",[])
            if any(s.startswith("check:") for s in steps):
                counts["checked_conversations"] += 1
            for step, fam, rules, users, replies in core.by_step(row):
                if rules:
                    require(not core.obeys(gen._BLOCK.sub("",replies[-1]), rules), rid)
                if not step.startswith("check:"):
                    continue
                body = gen._BLOCK.sub("",replies[-1])
                if step == "check:corrected":
                    kinds[fam] += 1
                if step in ("check:wrong", "check:sure", "check:other"):
                    counts["challenges"] += 1
                    if "<|veri|>" in replies[-1]:
                        counts["alternate_program"] += 1
                for name,pattern,where in gen.FAULTS:
                    if where != "user" and re.search(pattern,body):
                        warnings[name] += 1
                        if warnings[name] <= 4:
                            examples.append([name,rid,body[:240]])
        require(not edits.readline(), "extra generated rows")
    require(h.hexdigest() == info["source_sha256"] and h2.hexdigest() == info["sha256"], "hash")
    require(counts["total"] == 400000 and counts["rebuilt"] == info["regenerated"], counts)
    require(actions == Counter(info["checks"]), actions)
    audit = dict(counts=counts, corrected_families=kinds, actions=actions, warnings=warnings, examples=examples,
                 sha256=h2.hexdigest(), program_matches=report["same"], lookups=report["lookup_programs_not_run"])
    (folder/"audit.json").write_text(json.dumps(audit,indent=2,ensure_ascii=False)+"\n", encoding="utf8")
    print(folder.name,counts, warnings,flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--bantam", type=Path, required=True)
    parser.add_argument("--inputs", type=Path, required=True)
    parser.add_argument("--wait",action="store_true")
    args = parser.parse_args()
    while True:
        targets = [p.parent for p in args.root.glob("level*_r3/rebuild.json")]
        for path in targets:
            if not (path/"audit.json").exists():
                audit(path,args.inputs,args.bantam)
        if len(targets) == 5 or not args.wait:
            break
        time.sleep(6)

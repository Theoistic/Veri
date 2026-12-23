"""Publish verified R3 files. The final pass tidies correction prefixes and singular day wording."""
from collections import Counter
from hashlib import sha256
from pathlib import Path
import argparse
import json
import re

from rebuild import core, gen, key
from audit_r3 import require


def polish(row, stats):
    users = [c for c in row["conversations"] if c["from"] == "human"]
    # Clarifications may contain multiple exchanges, so walk the step boundaries.
    offset = 0
    changed = False
    for step, _, _, questions, _ in core.by_step(row):
        if step == "check:corrected":
            require(len(questions) == 1 and offset > 0, row["id"])
            user = users[offset]
            old = user["value"]
            require(old == questions[0], row["id"])
            new = gen.tidy_correction(old)
            if old != new:
                require(new and core.numbers(old) == core.numbers(new), row["id"])
                require(gen.tidy_correction(new) == new, row["id"])
                stats["prefixes_tidied"] += 1
                user["value"] = new
                changed = True
        offset += len(questions)
    require(offset == len(users) or (offset + 1 == len(users) and users[offset]["value"] in {t for t, _ in gen.THANKS}), row["id"])
    return changed


def publish(stage):
    info = json.loads((stage / "rebuild.json").read_text("utf8"))
    audit = json.loads((stage / "audit.json").read_text("utf8"))
    report = json.loads((stage / "veri.json").read_text("utf8"))
    require(info["sha256"] == audit["sha256"] and report["differ"] == 0, stage)
    require(report["same"] == audit["program_matches"] and
            report["conversations"] == info["regenerated"] == audit["counts"]["rebuilt"], stage)
    path = gen.DATA / stage.name
    temp = path.with_name("." + path.name + ".pending")
    require(not path.exists(), path)
    temp.mkdir(exist_ok=False)
    before, after = sha256(), sha256()
    stats = Counter()
    seen = set()
    output = temp / "scripts.jsonl"
    with (stage / "scripts.jsonl").open("rb") as src, output.open("xb") as out:
        for line in src:
            before.update(line)
            row = json.loads(line)
            if "check:corrected" in row["spec"].get("steps", []) and polish(row,stats):
                line = (json.dumps(row,ensure_ascii=False) + "\n").encode()
            if b"1 days" in line and b"check:" in line:
                for step, _, _, _, replies in core.by_step(row):
                    if step.startswith("check:") and "<|veri|>" not in replies[-1]:
                        words = re.sub(r"(?<![\d.,/:-])1 days\b", "1 day", replies[-1])
                        if words != replies[-1]:
                            turns = [c for c in row["conversations"] if c["from"] == "gpt" and c["value"] == replies[-1]]
                            require(len(turns) == 1 and core.numbers(words) == core.numbers(replies[-1]),row["id"])
                            turns[0]["value"] = words
                            stats["day_wording_tidied"] += 1
                            line = (json.dumps(row,ensure_ascii=False) + "\n").encode()
            ident = key(row)
            require(ident not in seen, "duplicate after cleanup " + row["id"])
            seen.add(ident)
            out.write(line)
            after.update(line)
    require(before.hexdigest() == info["sha256"] and len(seen) == 400000, stage)
    with output.open("rb") as f:
        check = sha256()
        for part in iter(lambda: f.read(1024*1024), b""):
            check.update(part)
        require(check.digest() == after.digest(), "write failed")
    manifest = dict(sha256=after.hexdigest(), source_r2_sha256=info["source_sha256"],
                    verified_staging_sha256=before.hexdigest(), regenerated=info["regenerated"],
                    causes=info["reasons"], **stats, counts=audit["counts"],
                    actions=audit["actions"], corrected_families=audit["corrected_families"],
                    reexecuted_matches=report["same"], reexecuted_mismatches=report["differ"],
                    generated_lookups_not_reexecuted=report["lookup_programs_not_run"],
                    check_reply_lint=audit["warnings"])
    (temp/"manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf8")
    temp.rename(path)
    print(path, len(seen), stats, after.hexdigest(),flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage",type=Path,nargs="+")
    for folder in parser.parse_args().stage:
        publish(folder)

"""Offline evaluation. Only Veri programs run, never model-generated Python."""
import argparse
import json
import os
from collections import Counter
from pathlib import Path
from statistics import median
import subprocess

ROOT = Path(__file__).resolve().parents[1]
CASES = Path(__file__).with_name("cases.jsonl")
VERI = ROOT / "target/release" / ("veri.exe" if os.name == "nt" else "veri")
MODES = ("direct", "python", "veri", "grammar")


def read(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]


def invoke(binary, command, source):
    run = subprocess.run([binary, command, "--json", "-"], input=source,
                         capture_output=True, encoding="utf-8", timeout=10)
    if run.returncode not in (0, 1):
        raise RuntimeError(run.stderr or "interpreter stopped")
    return json.loads(run.stdout)


def grade(case, mode, output, binary):
    if mode in ("direct", "python"):
        answer = output.strip()
    else:
        try:
            check = invoke(binary, "check", output)
            if not check["ok"]:
                return "check_error"
            result = invoke(binary, "run", output)
        except subprocess.TimeoutExpired:
            return "timeout"
        if not result["ok"]:
            return "runtime_error"
        evidence = result["evidence"]
        if evidence["kind"] == "unknown":
            return "unknown"
        if evidence.get("complete") is False:
            return "partial"
        answer = (result["answer"] or {}).get("text", "")
        if case["evidence"] in ("proved", "refuted"):
            if len(result["proves"]) != 1 or any(p.get("observed") for p in result["proves"]):
                return "unsupported"
            answer = result["proves"][0]["result"]
        if answer == case["expected"] and evidence["kind"] != case["evidence"]:
            return "unsupported"
    if answer.lower() == "unknown":
        return "unknown"
    return "correct" if answer == case["expected"] else "wrong"


def score(cases, mode, records, binary):
    by_id = {r["id"]: r for r in records}
    if len(by_id) != len(records) or set(by_id) - {c["id"] for c in cases}:
        raise ValueError("duplicate or unknown question")
    first, final = Counter(), Counter()
    details = {}
    for case in cases:
        row = by_id.get(case["id"])
        status = grade(case, mode, row["output"], binary) if row else "missing"
        first[status] += 1
        if row and "repair" in row and status != "correct":
            status = grade(case, mode, row["repair"], binary)
        final[status] += 1
        details[case["id"]] = status
    metrics = {}
    for key in ("latency_ms", "tokens"):
        values = [r[key] for r in records if key in r]
        if values:
            metrics[key] = {"median": median(values), "samples": len(values)}
    return {"mode": mode, "questions": len(cases), "first": first, "final": final,
            "repaired": final["correct"] - first["correct"], **metrics, "details": details}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=VERI)
    parser.add_argument("--cases", type=Path, default=CASES)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--reference", action="store_true")
    group.add_argument("--questions", action="store_true")
    group.add_argument("--predictions", type=Path)
    args = parser.parse_args()
    cases = read(args.cases)
    if args.questions:
        for c in cases:
            print(json.dumps({k: c[k] for k in ("id", "question")}))
        return
    if args.reference:
        rows = [{"id": c["id"], "output": c["source"]} for c in cases]
        report = score(cases, "reference", rows, args.binary)
        print(json.dumps(report, indent=2))
        if report["first"]["correct"] != len(cases):
            raise SystemExit(1)
        return
    records = read(args.predictions)
    if any(r["mode"] not in MODES for r in records):
        raise ValueError("invalid mode")
    for mode in MODES:
        print(json.dumps(score(cases, mode, [r for r in records if r["mode"] == mode], args.binary)))


if __name__ == "__main__":
    main()

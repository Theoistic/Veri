"""Compare equivalent models with the same release interpreter and inputs."""
import json
import re
import subprocess
from statistics import median
from time import perf_counter

from score import ROOT, VERI


def source(name):
    return (ROOT / "examples/puzzles" / (name+".veri")).read_text(encoding="utf8")


def expanded_sudoku(program):
    board = json.loads(re.search(r"let board = (\[.*?\n\])", program, re.S)[1])
    cells = [[f"r{i+1}c{j+1}" for j in range(9)] for i in range(9)]
    flat = sum(cells, [])
    groups = cells + list(zip(*cells))
    groups += [[cells[r+i][c+j] for i in range(3) for j in range(3)]
               for r in range(0, 9, 3) for c in range(0, 9, 3)]
    rules = [f"{x} = {v}" for x, v in zip(flat, sum(board, [])) if v]
    rules += ["distinct(" + ", ".join(group) + ")" for group in groups]
    return "answer find " + ", ".join(flat) + " in 1..9\n  where " + "\n    and ".join(rules)


def measure(name, program):
    elapsed = []
    for _ in range(5):
        start = perf_counter()
        result = subprocess.run([VERI, "run", "--json", "--steps", "20000000", "-"],
                                input=program, capture_output=True, encoding="utf8", check=True, timeout=30)
        elapsed.append((perf_counter()-start)*1000)
    report = json.loads(result.stdout)
    assert report["ok"]
    print(f"{name:26} {report['steps_used']:10,} steps {median(elapsed):8.2f} ms")
    return report["answer"]["value"]["items"]


if __name__ == "__main__":
    for name in ["sudoku", "sudoku-hard"]:
        original = measure(name+" find", expanded_sudoku(source(name)))
        groups = measure(name+" assignments", source(name))
        assert len(original) == len(groups) == 1
        assert [field["value"] for field in original[0]["fields"]] == [
            digit for row in groups[0]["items"] for digit in row["items"]]
    for n in [4, 5]:
        search = measure(f"Hanoi {n} search", source("hanoi").replace("n = 4", f"n = {n}"))
        direct = measure(f"Hanoi {n} direct", source("hanoi-direct").replace("n = 10", f"n = {n}"))
        assert search == direct and len(search) == 2**n

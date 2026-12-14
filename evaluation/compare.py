"""Local, bounded four-mode pilot using llama-server and ChatML models.

Never execute generated Python. Interpret a small arithmetic expression subset.
Run this with a separate questions file, before consulting the answer key.
"""
import argparse
import ast
import json
import operator
import re

from score import VERI, invoke
from pathlib import Path
from time import perf_counter
import urllib.request

OPS = {ast.Add: operator.add, ast.Sub: operator.sub, ast.Mult: operator.mul,
       ast.Div: operator.truediv, ast.FloorDiv: operator.floordiv,
       ast.Mod: operator.mod, ast.Pow: operator.pow}


def arithmetic(source):
    def visit(node):
        if isinstance(node, ast.Constant) and type(node.value) in (int, float):
            value = node.value
        elif isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
            value = -visit(node.operand)
        elif isinstance(node, ast.BinOp) and type(node.op) in OPS:
            a, b = visit(node.left), visit(node.right)
            if isinstance(node.op, ast.Pow) and (type(b) is not int or not 0 <= b <= 12):
                raise ValueError()
            value = OPS[type(node.op)](a, b)
        else:
            raise ValueError()
        if not abs(value) <= 10**30:
            raise ValueError()
        return value
    if len(source) > 500:
        raise ValueError()
    value = visit(ast.parse(source.strip(), mode="eval").body)
    return str(int(value) if int(value) == value else value)


def predict(port, question, mode):
    instructions = {
        "direct": "Respond with only the final integer. Example: 14",
        "python": "Write only one Python arithmetic expression. Use numbers and + - * / // ** % only. Example: 2 * (3 + 4)",
        "veri": "Write only a Veri program. Start with answer and use numbers and + - * / div mod ^. Example: answer 2 * (3 + 4)",
    }
    instruction = instructions["veri" if mode == "grammar" else mode]
    prompt = f"<|im_start|>system\n{instruction}<|im_end|>\n<|im_start|>user\n{question}<|im_end|>\n<|im_start|>assistant\n"
    demo = {"direct":"24", "python":"8 * 3", "veri":"answer 8 * 3", "grammar":"answer 8 * 3"}[mode]
    prompt = prompt.replace(question, "How many wheels on 8 tricycles?<|im_end|>\n<|im_start|>assistant\n"+demo+"<|im_end|>\n<|im_start|>user\n"+question)
    request = dict(prompt=prompt, temperature=0, n_predict=48, seed=42,
                   stop=["<|im_end|>", "\n"], cache_prompt=False)
    if mode == "grammar":
        request["grammar"] = (Path(__file__).with_name("arithmetic.gbnf")).read_text(encoding="utf8")
    start = perf_counter()
    payload = json.dumps(request).encode()
    url = f"http://127.0.0.1:{port}/completion"
    with urllib.request.urlopen(urllib.request.Request(url, payload, {"Content-Type":"application/json"}), timeout=45) as response:
        result = json.load(response)
    raw = result["content"].strip()
    output = raw
    if mode == "python":
        try:
            output = arithmetic(raw)
        except (ValueError, SyntaxError, ArithmeticError, RecursionError):
            output = "invalid expression"
    return dict(mode=mode, output=output, raw=raw, tokens=result["tokens_predicted"],
                latency_ms=round((perf_counter()-start)*1000, 1))


def retry_if_invalid(port, question, row, binary):
    # Format and runtime feedback only. Never use the expected answer.
    mode, output = row["mode"], row["output"]
    if mode == "direct":
        invalid = not re.fullmatch(r"-?[0-9]+", output)
    elif mode == "python":
        invalid = output == "invalid expression"
    else:
        result = invoke(binary, "run", output)
        invalid = not result["ok"] or (result.get("answer") or {}).get("value", {}).get("type") != "number"
    if invalid:
        retry = predict(port, question + " Your last response was invalid: " + row["raw"]
                        + " Try again. Follow the required format exactly.", mode)
        row.update(repair=retry["output"], repair_raw=retry["raw"],
                   repair_tokens=retry["tokens"], repair_latency_ms=retry["latency_ms"])
        for key in ("tokens", "latency_ms"):
            row[key] = round(row[key] + retry[key], 1)
    return row


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("questions", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--port", type=int, default=8080)
    parser.add_argument("--binary", type=Path, default=VERI)
    parser.add_argument("--repair", action="store_true")
    args = parser.parse_args()
    questions = [json.loads(line) for line in args.questions.read_text(encoding="utf8").splitlines()]
    with args.output.open("x", encoding="utf8") as out:
        for q in questions:
            for mode in ("direct", "python", "veri", "grammar"):
                result = predict(args.port, q["question"], mode)
                if args.repair:
                    retry_if_invalid(args.port, q["question"], result, args.binary)
                print(json.dumps(dict(id=q["id"], **result)), file=out, flush=True)

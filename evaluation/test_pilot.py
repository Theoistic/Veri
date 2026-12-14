import unittest
from unittest.mock import patch

from compare import arithmetic, retry_if_invalid
from score import CASES, MODES, read


class Pilot(unittest.TestCase):
    def test_expression_subset(self):
        self.assertEqual(arithmetic("2*(3+5)**2//4"), "32")
        for invalid in ("print(1)", "True", "[4][0]", "abs(-1)", "2**999999", "1e999", "1"*501):
            with self.assertRaises(ValueError, msg=invalid):
                arithmetic(invalid)

    def test_datasets(self):
        reference = read(CASES)
        self.assertGreaterEqual(len(reference), 100)
        pilot = read(CASES.with_name("pilot.jsonl"))
        for field in ("id", "question"):
            self.assertEqual(len({r[field] for r in reference + pilot}), len(reference + pilot))
        ids = {r["id"] for r in pilot}
        for model in ("smol135", "smol360"):
            records = read(CASES.parent / "results" / (model + ".jsonl"))
            self.assertEqual(len(records), len(ids)*len(MODES))
            self.assertEqual({(r["id"], r["mode"]) for r in records},
                             {(q, mode) for q in ids for mode in MODES})
            for row in records:
                self.assertGreater(row["latency_ms"], 0)
                self.assertGreaterEqual(row["tokens"], row.get("repair_tokens", 0))

    @patch("compare.predict")
    def test_retry_only_invalid_format(self, predict):
        row = dict(mode="direct", raw="7", output="7", tokens=1, latency_ms=2)
        retry_if_invalid(0, "What is 1 + 1?", row, None)
        predict.assert_not_called()
        predict.return_value = dict(output="2", raw="2", tokens=1, latency_ms=3)
        row.update(output="two", raw="two")
        retry_if_invalid(0, "What is 1 + 1?", row, None)
        self.assertEqual((row["repair"], row["tokens"], row["latency_ms"]), ("2", 2, 5))

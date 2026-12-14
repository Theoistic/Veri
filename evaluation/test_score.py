import unittest
from unittest.mock import patch
from score import CASES, read, score


class OfflineScoring(unittest.TestCase):
    def test_denominator_and_repair(self):
        cases = read(CASES)
        result = score(cases, "direct", [{"id": "decimal", "output": "0.4", "repair": "0.3"}], None)
        self.assertEqual(result["first"]["wrong"], 1)
        self.assertEqual(result["repaired"], 1)
        self.assertEqual(result["final"]["missing"], len(cases) - 1)

    @patch("score.invoke")
    def test_partial_is_never_complete(self, invoke):
        invoke.side_effect = [{"ok": True}, {"ok": True, "evidence": {"kind": "solved", "complete": False}}]
        result = score(read(CASES), "veri", [{"id": "sqrt", "output": "answer 6"}], None)
        self.assertEqual(result["final"]["partial"], 1)

    def test_duplicate_attempts(self):
        with self.assertRaises(ValueError):
            score(read(CASES), "direct", [{"id": "decimal"}] * 2, None)

"""Regression tests for the correction contract and the examples that prompted R3."""
from fractions import Fraction
from math import factorial, perm
import random
import re
import unittest

import gen
import core
from rebuild import SOURCES


class CorrectionTests(unittest.TestCase):
    def test_correction_phrasing(self):
        for raw, clean in [
            ("Correction: got it. There are actually 8 players.", "Correction: there are actually 8 players."),
            ("Wait, oK, I meant 12 people.", "Wait, I meant 12 people."),
            ("Actually, there are actually 4 players.", "Actually, there are 4 players."),
            ("Great, there are actually 8 children.", "There are actually 8 children."),
            ("I meant 3.5 litres.", "I meant 3.5 litres."),
        ]:
            self.assertEqual(gen.tidy_correction(raw), clean)
            self.assertEqual(gen.tidy_correction(clean), clean)

    def test_stop(self):
        rng = random.Random(54)
        p = core.draw(rng, "arithmetic", "two_numbers")
        turns = gen.check_turns(rng,p,p.ask[0],1,"stop",p.expect)
        self.assertEqual(len(turns),1)
        self.assertEqual(turns[0][0],"check:stop")
        self.assertNotIn("<|veri|>",turns[0][2])

    def test_piecewise_lint(self):
        fam = "conditionals/piecewise_value"
        expr = "x < -3, -3 <= x <= 8, x > 8"
        self.assertNotRegex(gen.lint_body(fam, "user", expr), gen.FAULTS[0][1])
        self.assertRegex(gen.lint_body(fam, "user", expr + " <one|two>"), gen.FAULTS[0][1])
        self.assertRegex(gen.lint_body(fam, "reply", "<one>"), gen.FAULTS[0][1])

    def test_singular_day(self):
        p = core.Problem(["How many days?"], "answer date(1966,10,30) - date(1966,10,29)", "1 days", ["One day."])
        text = gen.explained(random.Random(3), p, p.expect)
        self.assertIn("1 day", text)
        self.assertNotIn("1 days", text)
        self.assertEqual(p.expect, "1 days")

    def test_ineligible(self):
        r = random.Random(15)
        p = core.draw(r, "symbolic", "real_root_count")
        self.assertIsNone(gen.corrected(r, p, p.ask[0], None))
        p = core.Problem(["How many?"], "answer 12 - 4", "8", ["8."])
        self.assertIsNone(gen.corrected(r, p, "12 and 4", None))
        for prog, expect in [("answer 12 - 5", "6"), ("answer 12 - 9", "3"),
                             ("let a = 5\nanswer 12 - a", "7")]:
            p.correct = lambda r: core.Problem(["I meant 5."], prog, expect, [expect + "."])
            self.assertIsNone(gen.corrected(r, p, "12 and 4", 1))

    def test_family_contract(self):
        self.assertFalse(gen.BROKEN)
        for kind, name in SOURCES:
            with self.subTest(name=name):
                r = random.Random(name)
                for _ in range(10):
                    p = core.draw(r, kind, name)
                    self.assertEqual(core.verify(p), "")
                    q = gen.corrected(r, p, p.ask[0], None)
                    self.assertIsNotNone(q, p.ask)
                    self.assertNotEqual(p.program, q.program)
                    self.assertEqual(core.verify(q, True), "")
                    reply = gen.veri_turn(r, p)
                    old = core.answer_text(core.result(p.program))
                    turns = gen.check_turns(r, p, p.ask[0], None, "corrected", old)
                    self.assertEqual([s for s, _, _ in turns], ["check:corrected"])
                    self.assertEqual(gen.unsound(turns, p.ask[0] + " " + reply, None, old), "")
                    for how in ("wrong", "sure", "other"):
                        reviewed = gen.check_exchange(r, p, p.ask[0], p.ask[0]+" "+reply, None, how)
                        for step, _, a in reviewed:
                            if step in ("check:sure", "check:wrong", "check:other"):
                                self.assertNotIn(p.program, [t for t, _ in gen._BLOCK.findall(a)])

    def test_changed_counts(self):
        rng = random.Random(12)
        for name in ["birthday_month", "round_table"]:
            p = core.draw(rng, "counting", name)
            for _ in range(20):
                q = p.correct(rng)
                n = int(re.search(r"\d+", q.ask[0]).group())
                if name == "birthday_month":
                    self.assertIn(f"12 - {n}", q.program)
                    self.assertIn(f"12^{n}", q.program)
                    self.assertEqual(Fraction(q.expect), 1 - Fraction(perm(12,n), 12**n))
                else:
                    self.assertEqual(int(q.expect), factorial(n-1))

    def test_feasible_revisions(self):
        rng = random.Random(18)
        for kind, family in [("ages","age_at_birth"), ("everyday","eat_per_day"), ("contrast","topped_up")]:
            for _ in range(150):
                p = core.draw(rng, kind, family)
                q = p.correct(rng)
                self.assertGreaterEqual(int(q.expect), 0)
                if family == "topped_up":
                    self.assertLessEqual(int(q.expect), int(re.search(r"\d+", q.ask[0]).group()))

    def test_unsupported_contrast(self):
        p = core.draw(random.Random(41), "contrast", "how_full")
        self.assertIsNone(p.correct)
        self.assertEqual(len(p.follow), len(p.meant))
        self.assertGreater(len(p.meant), 0)


if __name__ == "__main__":
    unittest.main()

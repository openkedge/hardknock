# SPDX-License-Identifier: Apache-2.0
import unittest
from unittest.mock import patch

from analysis import paired, totals
from bench import PROJECTS, PROTOCOL, choose, directive, operation
from run import inputs, verify


class Qualification(unittest.TestCase):
    def test_freeze_and_mutation(self):
        verify()
        changed = inputs()
        changed["fixtures/qualification/protocol.json"] = "stale"
        with patch("run.inputs", return_value=changed), self.assertRaises(RuntimeError):
            verify()

    def test_partitions(self):
        cases = PROTOCOL["conditions"]
        self.assertEqual(len({r["id"] for r in cases}), 11)
        self.assertEqual(cases[-1]["id"], "contradiction")
        for partition, expected in (("development", 2), ("evaluation", 6)):
            self.assertEqual(len([p for p in PROJECTS if p["partition"] == partition]), expected)

    def test_reader_is_bounded_by_action_vocabulary(self):
        text = directive("make", "make build")
        self.assertEqual(choose(text, "make lint"), "make lint")
        self.assertEqual(choose(text, "make"), "make build")
        with self.assertRaises(ValueError):
            operation(PROJECTS[0], "untrusted")

    def test_cluster_weight_and_unresolved_pairs(self):
        def record(project, scoped, other):
            return dict(project=project, arms=dict(
                scoped=dict(passed=scoped, status="completed"),
                notes=dict(passed=other, status="completed")))
        items = [record("a", True, False)] * 30 + [record("b", False, True)]
        items.append(dict(project="c", arms=dict(scoped=dict(status="interrupted"),
                                               notes=dict(status="inconclusive"))))
        score = paired(items, "notes", "passed", "project")
        self.assertEqual((score["delta"], score["clusters"], score["pairs"]), (0, 2, 31))
        self.assertIsNone(totals([], "notes")["completion"]["rate"])


if __name__ == "__main__":
    unittest.main()

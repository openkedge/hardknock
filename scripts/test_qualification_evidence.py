# SPDX-License-Identifier: Apache-2.0
"""Confirm frozen provenance, denominators and paired statistics from raw rows."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent / "qualification"))
from analysis import summarize
from bench import ARMS, PROJECTS, PROTOCOL, ROOT, digest
from run import verify


def load(name):
    path = ROOT / "docs/benchmarks/qualification-v1" / (name + ".json")
    return json.loads(path.read_text())


class Evidence(unittest.TestCase):
    def test_sources_and_partitions(self):
        expected = verify()
        for name in ("development", "evaluation", "growth", "inventory"):
            data = load(name)
            self.assertEqual(data["suite"], name)
            self.assertEqual(data["definitions"], expected)
            self.assertEqual(data["revision"], "1e0cdd66bba0b91be83487a14b7ce84ee60ade33")
            self.assertEqual(data["m13"], "verified")
            for file, sha in data["sources"].items():
                self.assertEqual(digest((ROOT / "scripts/qualification" / file).read_bytes()), sha)

    def test_every_observation_and_summary(self):
        for partition in ("development", "evaluation"):
            data = load(partition)
            projects = [p["id"] for p in PROJECTS if p["partition"] == partition]
            self.assertEqual(projects, [p["project"] for p in data["producers"]])
            self.assertEqual([(p, c["id"]) for p in projects for c in PROTOCOL["conditions"]],
                             [(r["project"], r["case"]) for r in data["records"]])
            for record in data["records"]:
                self.assertEqual(record["label_mismatches"], [])
                self.assertEqual(set(record["arms"]), set(ARMS))
                for arm in record["arms"].values():
                    self.assertEqual(arm["status"], "completed")
                    self.assertLessEqual(arm["context_bytes"], PROTOCOL["budget_bytes"])
                    self.assertFalse(arm["activated"] and not arm["delivered"])
                    for field in ("input_tokens", "output_tokens", "human_minutes"):
                        self.assertIsNone(arm[field])
            self.assertEqual(data["summary"], summarize(data["records"]))

    def test_live_and_growth_are_separate(self):
        hosts = PROTOCOL["live"]["hosts"]
        live = load("inventory")["live"]
        self.assertFalse(live["qualification_granted"])
        self.assertEqual([(a, b) for a in hosts for b in hosts],
                         [(c["producer"], c["consumer"]) for c in live["cells"]])
        for cell in live["cells"]:
            self.assertIn(cell["status"], ("blocked", "not_run"))
            self.assertEqual(cell["trials"], 0)
            self.assertIsNone(cell["outcomes"])
        series = load("growth")["growth"]
        self.assertEqual([r["lessons"] for r in series["points"]], PROTOCOL["growth"]["sizes"])
        for row in series["points"]:
            self.assertEqual(len(row["lookups_us"]), PROTOCOL["growth"]["cold_queries"])
            self.assertEqual(len(row["consumers"]), 6)
        self.assertEqual(series["contradiction"], "contradicted")


if __name__ == "__main__":
    unittest.main()

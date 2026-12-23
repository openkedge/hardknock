# SPDX-License-Identifier: Apache-2.0
"""Replay local development fixtures with the installed CLI and scripted readers."""
import os
from pathlib import Path
import shutil
import tempfile

from qualification import bench
from qualification.bench import hk, require


def recovery(repo, home):
    def effect(*args):
        return hk(repo, home, "effect", *args)["result"]

    target = ("--adapter", "mock-http", "--target", "mock://deployment/service-a")
    effect("fixture-set", *target, "--state", '{"version":1}')
    proposal = effect("propose", *target, "--kind", "http-api", "--operation", "update",
                      "--payload", '{"version":2}', "--prepare",
                      "--inject-fault", "response-loss-after-mutation")
    effect_id = proposal["effect"]["id"]
    outcome = effect("commit", effect_id, "--yes")["result"]
    require(outcome["outcome"] == "unknown", "expected a lost response")
    receipt = effect("reconcile", effect_id)["result"]
    require(receipt["result"] == "committed" and receipt["receipt"]["effect_id"] == effect_id,
            "could not recover the original receipt")
    resource = effect("fixture-show", *target)["resource"]
    require(resource["mutation_count"] == 1, "expected exactly one mutation")
    print("Mock update   Lost response → unknown → reconciled as committed. One mutation.")


def showcase(base):
    print("Offline showcase • scripted consumers • temporary homes • no model")
    demo = hk(base, base / "generated", "demo")
    require(demo["baseline"] == "failure" and demo["correction"] == "success"
            and demo["replay"] == "supports_hypothesis" and demo["consumer"] == "success"
            and demo["unrelated_matches"] == 0, "generated-file demo failed")
    print("Generated     Direct edit lost. Template edit survives regeneration and replay.")

    project = next(p for p in bench.PROJECTS if p["id"] == "linecount")
    private = base / "private"
    repo, lesson, stats = bench.train(project, base, private)
    require(lesson and stats["correct_rule"], "unsupported correction")
    print("Build         make leaves duplicates. make build passes cmp expected product.")

    def consume(root, home):
        guide, _ = bench.search(root, home, project, "make", project["task"])
        result = bench.run_arm(root, project, "make", project["check"], guide)
        require(result["activated"] and result["passed"], "reader missed the correction")

    consume(repo, private)
    print("New session   Fresh checkout and reader use the retrieved target. Check passes.")
    unrelated, _ = bench.search(repo, private, project, "make lint", project["task"])
    require(not unrelated, "unrelated advice")
    print("Scope         Same task, make lint. No advice.")

    other, recipient, tier, *_ = bench.scenario(base, repo, private, project, lesson, "team")
    lookup = hk(other, recipient, "lessons", "search", "--action", "make")
    require(tier == "locally_applicable_advisory" and lookup.get("team_advisory")
            and not lookup["report"]["matches"], "expected only reviewed team advice")
    consume(other, recipient)
    print("Two homes     Reviewed Git export and approved import. Advisory alone passes.")

    _, changed, _, *_ = bench.scenario(base, repo, private, project, lesson, "contradiction")
    retired = hk(repo, changed, "lessons", "retire", lesson["id"], "--reason",
                 "default now produces unique rows")
    guide, _ = bench.search(repo, changed, project, "make", project["task"])
    require(retired["lesson"]["status"] == "retired" and not guide, "retirement failed")
    print("New default   Retest contradicts the old advice. Retired lesson stays silent.")
    recovery(repo, changed)


if __name__ == "__main__":
    binary = os.environ.get("HARDKNOCK_BIN") or shutil.which("hardknock")
    if not binary:
        raise SystemExit("Install hardknock or set HARDKNOCK_BIN to the built CLI.")
    bench.BINARY = Path(binary).resolve(strict=True)
    with tempfile.TemporaryDirectory() as directory:
        showcase(Path(directory).resolve())

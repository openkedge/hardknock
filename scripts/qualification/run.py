#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Run the frozen M17 protocol against a locally built Hardknock binary."""
import argparse
import json
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

from analysis import summarize
from bench import (BINARY, ENV, INPUT, PROJECTS, PROTOCOL, ROOT, digest, git,
                   growth, measure, missing, require)


def inputs():
    paths = sorted(p for p in INPUT.rglob("*") if p.is_file())
    require(not any(p.is_symlink() for p in INPUT.rglob("*")), "no symlinked inputs")
    return {str(p.relative_to(ROOT)): digest(p.read_bytes()) for p in paths}


def verify():
    lock = json.loads((ROOT / "scripts/qualification/freeze.json").read_text())
    require(lock == inputs(), "definition digest mismatch, comparison refused")
    original = json.loads((INPUT / "historical.json").read_text())
    for name, expected in original["sha256"].items():
        if name.startswith(("docs/", "fixtures/")):
            require(digest((ROOT / name).read_bytes()) == expected, "historical drift")
    require(len({p["domain"] for p in PROJECTS}) == len(PROJECTS), "repeated domain")
    return digest(json.dumps(lock, sort_keys=True).encode())


def history():
    original = json.loads((INPUT / "historical.json").read_text())
    commit = original["commit"]
    present = subprocess.run(["git", "cat-file", "-e", commit], cwd=ROOT,
                             env=dict(ENV, GIT_NO_LAZY_FETCH="1"), capture_output=True)
    if present.returncode:
        return "historical source unavailable in local clone"
    for path, expected in original["sha256"].items():
        blob = subprocess.check_output(["git", "show", commit + ":" + path], cwd=ROOT,
                                       env=dict(ENV, GIT_NO_LAZY_FETCH="1"))
        require(digest(blob) == expected, "historical source drift")
    return "verified"


def inventory():
    """Local handshake only. No login checks, model turns or credentials."""
    tools = {name: shutil.which(name) for name in PROTOCOL["live"]["hosts"]}
    handshake = None
    if tools["codex"]:
        with tempfile.TemporaryDirectory() as temp:
            isolated = Path(temp)
            (isolated / "codex").mkdir()
            try:
                result = subprocess.run(
                    [BINARY, "--json", "integrate", "codex", "check", "--executable",
                     str(Path(tools["codex"]).absolute())], cwd=temp, timeout=45,
                    capture_output=True, env=dict(ENV, HOME=temp, CODEX_HOME=str(isolated / "codex"),
                                                  HARDKNOCK_HOME=str(isolated / "hk")))
                data = json.loads(result.stdout)
                handshake = {k: data[k] for k in ("external_version", "conformance_status",
                             "approval_schema_verified", "schema_verified", "supported")}
            except (subprocess.SubprocessError, ValueError, KeyError, OSError):
                handshake = {"supported": None}
    cells = []
    for source in tools:
        for dest in tools:
            missing = sorted(host for host in {source, dest} if not tools[host])
            cells.append(dict(producer=source, consumer=dest, missing=missing,
                              status="blocked" if missing else "not_run",
                              reason="missing_executable" if missing else "requires_live_authorization",
                              conditions=[c["id"] for c in PROTOCOL["conditions"]],
                              trials=0, interrupted=0, inconclusive=0, model=None,
                              input_tokens=None, output_tokens=None, outcomes=None))
    return dict(codex_handshake=handshake, cells=cells, qualification_granted=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", choices=("development", "evaluation", "growth", "inventory", "verify"))
    suite = parser.parse_args().suite
    result = dict(schema="hardknock.qualification.v1", suite=suite, definitions=verify(),
                  m13=history(), revision=git(ROOT, "rev-parse", "HEAD").decode(),
                  platform=platform.system(), arch=platform.machine(), python=platform.python_version(),
                  sources={p.name: digest(p.read_bytes()) for p in sorted(Path(__file__).parent.glob("*.py"))})
    if suite != "verify":
        result["binary_sha256"] = digest(BINARY.read_bytes())
    if suite == "inventory":
        result["live"] = inventory()
    elif suite == "growth":
        result["growth"] = growth()
    elif suite in ("development", "evaluation"):
        rows, producers = [], []
        for project in PROJECTS:
            if project["partition"] != suite:
                continue
            print(f"Running {suite} project {project['id']}", file=sys.stderr)
            try:
                producer, cases = measure(project, len(producers))
            except (subprocess.TimeoutExpired, RuntimeError, OSError) as error:
                # A setup failure invalidates the entire project block. Keep
                # all its planned rows without assigning any task outcome.
                status = ("interrupted" if isinstance(error, subprocess.TimeoutExpired)
                          else "blocked" if isinstance(error, OSError) else "inconclusive")
                print(f"{project['id']}: {status}: {error}", file=sys.stderr)
                producer = dict(project=project["id"], status=status, supported=None)
                cases = [dict(project=project["id"], family=project["kind"], case=c["id"],
                              arms={a: missing(status) for a in PROTOCOL["arms"]})
                         for c in PROTOCOL["conditions"]]
            producers.append(producer)
            rows.extend(cases)
        result.update(producers=producers, records=rows, summary=summarize(rows))
        result["complete"] = all(arm["status"] == "completed"
                                 for r in rows for arm in r["arms"].values())
    json.dump(result, sys.stdout, indent=2, sort_keys=True, allow_nan=False)
    print()
    if not result.get("complete", True):
        sys.exit(1)


if __name__ == "__main__":
    main()

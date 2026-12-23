# SPDX-License-Identifier: Apache-2.0
"""Check an installed preview in disposable user homes. No live agents or daemons."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from time import perf_counter

from qualification.bench import ENV, commit, git, require


def check_agent(base, agent, binary, missing_manifest):
    user = base / agent
    tools = user / "bin"
    repo = user / "repo"
    ledger = user / ".hardknock"
    for path in (user, tools, repo, user / ("." + agent)):
        path.mkdir(mode=0o700)
    (tools / agent).symlink_to(shutil.which("true", path=ENV["PATH"]))
    (repo / "Makefile").write_text("test:\n\t@true\n")
    git(repo, "init", "--template=", "-q")
    commit(repo)
    env = dict(ENV, HOME=str(user), PATH=f'{tools}:{ENV["PATH"]}')
    timings = {}
    exits = {}
    diagnostics = {}

    def run(name, *args):
        begin = perf_counter()
        result = subprocess.run([binary, "--json", *args], cwd=repo, env=env, timeout=60,
                                stdin=subprocess.DEVNULL, capture_output=True)
        timings[name] = round((perf_counter() - begin) * 1000)
        exits[name] = result.returncode
        maintenance = name in ("connect", "upgrade")
        expected_exit = (2 if missing_manifest else 1) if maintenance else 0
        require(result.returncode == expected_exit,
                f"{name} expected exit {expected_exit}, got {result.returncode}")
        value = json.loads(result.stdout)
        if maintenance:
            report = value["result"]["health"]["report"]
            diagnostics[name] = {c["id"]: c["status"] for c in report["checks"]
                                 if c["status"] != "passed"}
            # A source install has no managed release receipt, live host or running Bridge.
            expected = {"filesystem.configuration": "unavailable",
                        "release.managed_integrity": "warning",
                        "bridge.liveness": "warning",
                        "integrations.compatibility": "unavailable"}
            integrity = next(c for c in report["checks"] if c["id"] == "release.managed_integrity")
            if missing_manifest:
                expected["release.managed_integrity"] = "unavailable"
                require(integrity["required"] and integrity["details"]["installation"] == "managed",
                        "missing manifest did not block readiness")
            else:
                require(integrity["details"]["installation"] == "source_build",
                        "expected checkout build")
            require(not report["strict_ready"] and report["exit_code"] == result.returncode
                    and integrity["status"] == expected[integrity["id"]] and
                    diagnostics[name].items() <= expected.items(),
                    f"unexpected {name} health: {diagnostics[name]}")
        return value

    def state(name):
        rows = run(name, "connections")["result"]["agents"]
        return next(row["state"] for row in rows if row["agent"] == agent)

    args = ("--agent", agent)
    run("init", "init")
    run("preview", "connect", *args, "--dry-run")
    require(state("before") == "disconnected", "preview installed an adapter")
    run("connect", "connect", *args, "--mode", "ci")
    require(run("status", "status")["counts"]["learning"]["sessions"] == 0,
            "unexpected session in a fresh home")
    expected = "runner configured" if agent == "codex" else "adapter installed"
    require(state("connected") == expected, "connection missing")
    upgrade = run("upgrade", "upgrade", *args, "--mode", "ci")["result"]
    require(upgrade["recovery_point"]["label"] == "pre-upgrade"
            and state("upgraded") == expected, "upgrade lost recovery point or connection")
    run("disconnect", "disconnect")
    require(state("after") == "disconnected" and (ledger / "hardknock.db").is_file()
            and not (ledger / "setup/manifest-v1.json").exists(), "incorrect removal")
    require(not git(repo, "status", "--porcelain"), "installation modified the project")
    return dict(fixture=agent, mode="ci", state=expected, ms=timings, exits=exits,
                diagnostics=diagnostics)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--expect-missing-manifest", action="store_true",
                        help="negative control for a Cargo install under bin/ without release assets")
    options = parser.parse_args()
    cli = os.environ.get("HARDKNOCK_BIN") or shutil.which("hardknock")
    if not cli:
        raise SystemExit("Install hardknock or set HARDKNOCK_BIN to the built CLI.")
    with tempfile.TemporaryDirectory() as directory:
        for host in ("claude", "codex"):
            result = check_agent(Path(directory).resolve(), host, Path(cli).resolve(),
                                 options.expect_missing_manifest)
            print(json.dumps(result))

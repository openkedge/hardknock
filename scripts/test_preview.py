# SPDX-License-Identifier: Apache-2.0
"""Check an installed preview in disposable user homes. No live agents or daemons."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from time import perf_counter

from qualification.bench import ENV, commit, git, require


def check_agent(base, agent, binary):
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
        require(result.returncode in ((0, 1) if name in ("connect", "upgrade") else (0,)),
                f"{name} exited {result.returncode}: {result.stderr[-300:]!r}")
        value = json.loads(result.stdout)
        if name in ("connect", "upgrade"):
            report = value["result"]["health"]["report"]
            diagnostics[name] = {c["id"]: c["status"] for c in report["checks"]
                                 if c["status"] != "passed"}
            # A source install has no managed release receipt, live host or running Bridge.
            expected = {"filesystem.configuration": "unavailable",
                        "release.managed_integrity": "warning",
                        "bridge.liveness": "warning",
                        "integrations.compatibility": "unavailable"}
            require(report["exit_code"] == result.returncode and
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
    cli = os.environ.get("HARDKNOCK_BIN") or shutil.which("hardknock")
    if not cli:
        raise SystemExit("Install hardknock or set HARDKNOCK_BIN to the built CLI.")
    with tempfile.TemporaryDirectory() as directory:
        for host in ("claude", "codex"):
            print(json.dumps(check_agent(Path(directory).resolve(), host, Path(cli).resolve())))

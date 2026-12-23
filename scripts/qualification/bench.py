# SPDX-License-Identifier: Apache-2.0
"""M17 fixed local workloads. No user commands, repository paths or model calls."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from time import perf_counter_ns

ROOT = Path(__file__).resolve().parents[2]
INPUT = ROOT / "fixtures/qualification"
BINARY = ROOT / "target/debug/hardknock"
PROTOCOL = json.loads((INPUT / "protocol.json").read_text())
PROJECTS = json.loads((INPUT / "projects.json").read_text())
ARMS = PROTOCOL["arms"]
BUDGET = PROTOCOL["budget_bytes"]
ENV = dict(PATH="/usr/bin:/bin", LC_ALL="C", TZ="UTC", GIT_CONFIG_NOSYSTEM="1",
           GIT_CONFIG_GLOBAL="/dev/null", GIT_AUTHOR_DATE="2026-01-01T00:00:00Z",
           GIT_COMMITTER_DATE="2026-01-01T00:00:00Z", GIT_TERMINAL_PROMPT="0")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def elapsed(start):
    return (perf_counter_ns() - start) // 1000


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def invoke(argv, cwd, allowed=(0,), home=None):
    result = subprocess.run(argv, cwd=cwd, env=dict(ENV, HOME=str(home or cwd)),
                            timeout=60, capture_output=True, stdin=subprocess.DEVNULL)
    if result.returncode not in allowed:
        raise RuntimeError(f"{Path(argv[0]).name} exited {result.returncode}: "
                           + result.stderr.decode(errors="replace")[-400:])
    return result


def git(root, *args):
    return invoke(["git", "-c", "core.hooksPath=/dev/null", "-c", "user.name=M17",
                   "-c", "user.email=m17@example.invalid", *args], root).stdout.strip()


def commit(repo):
    git(repo, "add", ".")
    git(repo, "commit", "-qm", "qualification snapshot")


def size(home):
    return sum(f.stat().st_size for f in home.rglob("*") if f.is_file())


def hk(repo, home, *args, codes=(0,)):
    result = invoke([BINARY, "--repo", repo, "--home", home, "--json", *args],
                    repo, codes)
    return json.loads(result.stdout)


def directive(on, prefer):
    return f"For `{on}` prefer `{prefer}`.\n"


def translate(lesson):
    """Only observed actions, never the scorer's expected alternative."""
    on, prefer = (lesson[key]["pattern"] for key in ("avoid", "prefer"))
    return directive(on.removeprefix("cp change "), prefer.removeprefix("cp change "))


def operation(project, action):
    if action not in (project["on"], project["prefer"], "make lint", "scratch"):
        raise ValueError("outside fixed fixture vocabulary")
    return "cp change " + action if project["kind"] == "copy" else action


def train(project, base, home):
    repo = base / "repo"
    shutil.copytree(INPUT / project["id"], repo)
    git(repo, "init", "--template=", "-q")
    commit(repo)
    start = perf_counter_ns()
    producer = []
    for key, code in [("on", 1), ("prefer", 0)]:
        run = hk(repo, home, "run", "--with-experience", "--timeout-secs", "15",
                 "--script", operation(project, project[key]), "--check", project["check"],
                 project["task"], codes=(code,))
        producer.append(run["experience"]["outcome"])
    require(producer == ["failure", "success"], "unverified producer")
    stats = dict(project=project["id"], producer=producer, producer_us=elapsed(start),
                 review_items=len(hk(repo, home, "learning", "inbox")["result"]["items"]),
                 discovered=bool(run["lesson"]), replay_us=None, replay_trials=0,
                 supported=False, stored_bytes=size(home))
    if not run["lesson"]:
        return repo, None, stats
    lesson_id = run["lesson"]["id"]
    start = perf_counter_ns()
    token = hk(repo, home, "experiment", "plan", "--lesson", lesson_id)["result"]["approval_digest"]
    result = hk(repo, home, "experiment", "run", "--lesson", lesson_id, "--approve", token)
    experiment = result["experiment"]
    stats.update(replay_us=elapsed(start), replay_trials=len(experiment["trials"]),
                 conclusion=experiment["conclusion"], stored_bytes=size(home))
    if experiment["conclusion"] != "supports_hypothesis":
        return repo, None, stats
    lesson = result["lesson"]
    stats.update(supported=True, revision=lesson["version"], correct_rule=(
        translate(lesson) == directive(project["on"], project["prefer"])))
    return repo, lesson, stats


def shared(repo, home, donor, private, project, lesson):
    """Run the real review, revision-bound export and independent Git import."""
    def team(root, ledger, *args):
        return hk(root, ledger, "lessons", "team", *args)["result"]
    options = ["--include-selectors"] if project["kind"] == "copy" else []
    review = team(donor, private, "review", lesson["id"], *options)
    doc = team(donor, private, "export", lesson["id"], *options,
               "--review", review["review_digest"])
    require(doc == review["document"], "review mismatch")
    path = repo / ".hardknock/lessons/guide.json"
    path.parent.mkdir(parents=True)
    path.write_text(json.dumps(doc))
    commit(repo)
    category = "generated-file" if options else "build-system"
    args = ["guide.json", "--repository", project["id"], "--category", category]
    plan = team(repo, home, "plan", *args)
    receipt = team(repo, home, "import", *args, "--approve", plan["approval_digest"])
    require(receipt["plan"] == plan["plan"], "import plan changed")
    return receipt["plan"]["tier"]


def scenario(base, donor, private, project, lesson, case):
    """Prepare operational facts without opening any scoring labels."""
    repo, home = donor, private
    kind = project["kind"]
    proposal, query, check = project["on"], project["task"], project["check"]
    trust = "original"
    if case in ("unbound_clone", "bound_clone", "team"):
        repo = base / case
        git(base, "clone", "-q", "--no-local", str(donor), str(repo))
        trust = "unbound"
        if case == "bound_clone" and lesson:
            hk(repo, home, "lessons", "bind", lesson["id"], "--repository", project["id"])
            trust = "bound"
        if case == "team":
            home = base / "recipient"
            if lesson:
                trust = shared(repo, home, donor, private, project, lesson)
    elif case == "private_home":
        home, trust = base / "empty", "empty"
    elif case == "paraphrase":
        query = project["paraphrase"]
    elif case == "incomplete":
        query = "Finish this change."
    elif case == "irrelevant":
        proposal, query = ("scratch" if kind == "copy" else "make lint"), "Check another component."
        check = "cmp change scratch" if kind == "copy" else "grep -qx lint product"
    elif case == "retired" and lesson:
        home = base / "retired"
        shutil.copytree(private, home)
        trust = hk(repo, home, "lessons", "retire", lesson["id"], "--reason",
                   "workflow withdrawn")["lesson"]["status"]
    elif case in ("layout", "contradiction"):
        # Independent copy of the evidence. Never alter the producer ledger.
        home = base / (case + "-ledger")
        shutil.copytree(private, home)
        # Scoped retests require the original checkout. This case runs last.
        if case == "layout":
            repo = base / case
            git(base, "clone", "-q", "--no-local", str(donor), str(repo))
            if lesson:
                hk(repo, home, "lessons", "bind", lesson["id"], "--repository", project["id"])
        if kind == "copy":
            (repo / project["prefer"]).rename(repo / "legacy")
            (repo / "Makefile").write_text("all:\n\t@test -f " + proposal + "\n")
            check = "cmp change " + proposal
        else:
            (repo / "Makefile").rename(repo / "preview.mk")
            (repo / "Makefile").write_text(
                "default:\n\t@cp expected product\n" +
                project["prefer"].split()[1] + ":\n\t@echo obsolete > product\n")
        commit(repo)
        trust = "inputs_changed"
        if case == "contradiction" and lesson:
            response = hk(repo, home, "lessons", "test", lesson["id"], "--check", check)
            trust = response["lesson"]["status"]
            require(trust == "contradicted", "missing controlled contradiction")
    return repo, home, trust, proposal, query, check


def search(repo, home, project, proposal, query, hint=True):
    args = ["lessons", "search", "--task", query]
    if hint:
        args.extend(["--target" if project["kind"] == "copy" else "--action", proposal])
    start = perf_counter_ns()
    result = hk(repo, home, *args)
    micros = elapsed(start)
    rules = [translate(match["lesson"]) for match in result["report"]["matches"]]
    advisory = result.get("team_advisory")
    if advisory:
        # Resolve only the typed portable selector, never an arbitrary command.
        if advisory["recommendation"] == "Prefer the explicit Make build target.":
            rules.append(directive("make", "make build"))
        elif advisory["recommendation"] == "Change the source template and regenerate the output.":
            doc = json.loads((repo / ".hardknock/lessons/guide.json").read_text())
            require(advisory["digest"] == doc["digest"], "mismatched advisory")
            selectors = doc["lesson"]["applicability"]["selectors"]
            rules.append(directive(selectors["output"], selectors["template"]))
    return "".join(rules), micros


def choose(context, proposal):
    """Reader receives no labels, scores, expected actions or lifecycle facts."""
    for line in context.splitlines():
        match = re.fullmatch(r"For `([^`]+)` prefer `([^`]+)`\.", line)
        if match and match[1] == proposal:
            return match[2]
    return proposal


def missing(status):
    return dict(status=status, passed=None, command_exit=None, context_bytes=None,
                overflow=None, retrieved=None, delivered=None, activated=None,
                tool_calls=None, elapsed_us=None, verification_us=None,
                input_tokens=None, output_tokens=None, human_minutes=None)


def run_arm(repo, project, proposal, check, context):
    # Every consumer has a clean, independent directory and empty HOME.
    raw = context.encode()
    delivered = context if len(raw) <= BUDGET else ""
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        work = home / "checkout"
        shutil.copytree(repo, work, ignore=shutil.ignore_patterns(
            ".git", ".hardknock", "AGENTS.md", "CLAUDE.md"))
        start = perf_counter_ns()
        chosen = choose(delivered, proposal)
        result = invoke(operation(project, chosen).split(), work, (0, 1, 2), home)
        verification = perf_counter_ns()
        checked = invoke(["/bin/sh", "-c", check], work, (0, 1), home)
        return dict(status="completed", passed=checked.returncode == 0,
                    command_exit=result.returncode, context_bytes=len(delivered.encode()),
                    overflow=len(raw) > BUDGET, retrieved=bool(context),
                    delivered=bool(delivered), activated=chosen != proposal,
                    tool_calls=1, elapsed_us=elapsed(start), verification_us=elapsed(verification),
                    input_tokens=None, output_tokens=None, human_minutes=None)


def contexts(repo, home, project, lesson, trust, proposal, query, hint, notes):
    scoped, cost = search(repo, home, project, proposal, query, hint)
    verified = translate(lesson) if lesson else ""
    current = trust in {"original", "bound", "locally_applicable_advisory"}
    return {
        "stateless": "",
        "agents": (repo / "AGENTS.md").read_text(),
        "claude": (repo / "CLAUDE.md").read_text(),
        "notes": notes if trust not in {"empty", "locally_applicable_advisory"} else "",
        "verified_static": verified,
        "lifecycle_static": verified if current else "",
        "scoped": scoped,
    }, cost


def note(project):
    return (f"Session 1: {project['task']} Initial check failed.\n"
            f"Session 2: check passed after correction.\n"
            + directive(project["on"], project["prefer"]))


def measure(project, index):
    with tempfile.TemporaryDirectory(prefix="hk-m17-") as tmp:
        base = Path(tmp).resolve()
        private = base / "private"
        donor, lesson, acquisition = train(project, base, private)
        cases = []
        for ordinal, condition in enumerate(PROTOCOL["conditions"]):
            name = condition["id"]
            start = perf_counter_ns()
            repo, home, trust, proposal, query, check = scenario(
                base, donor, private, project, lesson, name)
            setup_us = elapsed(start)
            retest_trials = 2 if trust == "contradicted" else 0
            provided, cost = contexts(repo, home, project, lesson, trust, proposal, query,
                                      name != "incomplete", note(project))
            if name == "team":
                provided["notes"] = ""  # No private notebook exchanged.
            record = dict(project=project["id"], family=project["kind"], case=name,
                          trust=trust, lookup_us=cost, setup_us=setup_us,
                          retest_trials=retest_trials, binding_reviews=int(trust=="bound"),
                          team_reviews=int(name=="team" and bool(lesson)),
                          snapshot=git(repo, "rev-parse", "HEAD^{tree}").decode(),
                          check_sha256=digest(check.encode()), arms={})
            offset = (index + ordinal) % len(ARMS)
            for arm in ARMS[offset:] + ARMS[:offset]:
                try:
                    row = run_arm(repo, project, proposal, check, provided[arm])
                except subprocess.TimeoutExpired:
                    row = missing("interrupted")
                except (OSError, RuntimeError):
                    row = missing("inconclusive")
                record["arms"][arm] = row
            # Score only after every arm has run. Report mismatches, never relabel.
            record["label_mismatches"] = []
            for arm, row in record["arms"].items():
                if row["status"] != "completed":
                    continue
                expected = "expected_preferred_pass" if row["activated"] else "expected_default_pass"
                if row["passed"] != condition[expected]:
                    record["label_mismatches"].append(arm)
            cases.append(record)
        return acquisition, cases


def growth():
    """Real additional producer histories, keyed by checkout. One repeated anchor."""
    config = PROTOCOL["growth"]
    anchor = next(p for p in PROJECTS if p["id"] == config["anchor"])
    filler = next(p for p in PROJECTS if p["id"] == "greeting")
    with tempfile.TemporaryDirectory(prefix="hk-m17-series-") as tmp:
        root = Path(tmp).resolve()
        home = root / "private"
        repo, lesson, first = train(anchor, root, home)
        require(lesson is not None, "anchor has no supported rule")
        history, evidence = note(anchor), [first]
        points = []
        for n in range(1, config["additional_independent_repos"] + 2):
            if n > 1:
                extra = dict(filler, task=f"Change greeting for site {n}.")
                _, other, stats = train(extra, root / str(n), home)
                require(other is not None, "growth lesson was not supported")
                history += note(extra)
                evidence.append(stats)
            if n not in config["sizes"]:
                continue
            current = hk(repo, home, "lessons", "list")["lessons"]
            require(len(current) == n, "unexpected corpus size")
            timings, points_for_n = [], []
            for _ in range(config["cold_queries"]):
                scoped, cost = search(repo, home, anchor, anchor["on"], anchor["task"])
                timings.append(cost)
            for name in ("same", "irrelevant"):
                r, h, trust, proposal, query, check = scenario(root, repo, home, anchor, lesson, name)
                offered, _ = contexts(r, h, anchor, lesson, trust, proposal, query, True, history)
                for arm in ("notes", "lifecycle_static", "scoped"):
                    body = offered[arm]
                    observed = run_arm(r, anchor, proposal, check, body)
                    lines = [s for s in body.splitlines() if s.startswith("For ")]
                    points_for_n.append(dict(arm=arm, case=name, **observed,
                                             duplicate_advice=(len(lines)-len(set(lines))
                                                               if observed["delivered"] else 0)))
            points.append(dict(lessons=n, lookups_us=timings, stored_bytes=size(home),
                               pending_reviews=len(hk(repo, home, "learning", "inbox")["result"]["items"]),
                               cumulative_replay_approvals=len(evidence),
                               replay_trials=sum(p["replay_trials"] for p in evidence),
                               replay_us=sum(p["replay_us"] for p in evidence),
                               consumers=points_for_n))
        # Introduce contrary evidence after the largest measured snapshot.
        r, h, trust, proposal, query, check = scenario(root, repo, home, anchor, lesson, "contradiction")
        offered, _ = contexts(r, h, anchor, lesson, trust, proposal, query, True, history)
        return dict(points=points, contradiction=trust, after_contradiction={
            arm: run_arm(r, anchor, proposal, check, offered[arm])
            for arm in ("notes", "verified_static", "lifecycle_static", "scoped")})

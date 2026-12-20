# Share a correction through Git

Use `hardknock lessons team` when someone else should be able to retrieve
a reviewed correction without copying your private home. The author reviews
the export, the team reviews a Git diff, and each recipient approves a
specific document in a specific checkout. All three choices are separate.
The workflow runs offline without an account.

## Try it with two clones

Use Bash, Git, Make, Python 3 and an installed `hardknock`. Run the blocks in
order in one shell. This creates a disposable project and keeps both
private homes outside Git. The commands and checks run on your host.
Git worktrees share host access, credentials and network access.

### 1. Discover the correction in Alice's clone

```bash
demo=$(mktemp -d)
git init -q "$demo/seed"
cd "$demo/seed"
printf 'default:\n\t@echo draft > result\nbuild:\n\t@echo ready > result\n' > Makefile
git add Makefile
git -c user.name=Demo -c user.email=demo@example.invalid commit -qm 'Build targets'
git clone -q --no-local "$demo/seed" "$demo/alice"
cd "$demo/alice"
export HARDKNOCK_HOME="$demo/private-a"
hardknock init
# The first run should fail the check and exit 1.
hardknock run --with-experience --script make --check 'grep -qx ready result' 'Build project' || test "$?" -eq 1
hardknock --json run --with-experience --script 'make build' --check 'grep -qx ready result' 'Build project' > "$demo/run.json"
field() { python3 -c 'import json, sys; print(json.load(sys.stdin)[sys.argv[1]])' "$1"; }
id=$(python3 -c 'import json, sys; print(json.load(sys.stdin)["lesson"]["id"])' < "$demo/run.json")
hardknock lessons explain "$id"
hardknock experiment plan --lesson "$id" | tee "$demo/trial.json"
```

### 2. Test the correction and inspect the public document

Review the two scripts, checkout, check and limits above. Proceed only if
you trust the commands. The first digest approves this local comparison.

```bash
hardknock experiment run --lesson "$id" --approve "$(field approval_digest < "$demo/trial.json")"
hardknock lessons team review "$id" | tee "$demo/review.json"
```

The document shows a Make proposal and a preference for the explicit
build target. Check the revision, scope and privacy of the document. The
next digest selects the exact projection you just reviewed.

```bash
mkdir -p .hardknock/lessons
hardknock lessons team export "$id" --review "$(field review_digest < "$demo/review.json")" > .hardknock/lessons/build.json
git add .hardknock/lessons/build.json
git diff --cached
```

### 3. Review the Git change and switch to Bob's clone

In a shared repository use the normal code review process. Here a local
commit and clone stand in for that process. Only the exported document
travels with Git.

```bash
git -c user.name=Demo -c user.email=demo@example.invalid commit -qm 'Share build guidance'
git clone -q --no-local "$demo/alice" "$demo/bob"
cd "$demo/bob"
export HARDKNOCK_HOME="$demo/private-b"
hardknock init
hardknock lessons search --action make
hardknock lessons team inspect build.json
hardknock lessons team plan build.json --repository billing --category build-system | tee "$demo/import.json"
```

The first search should be empty. Inspect the proposed root, commit,
origin digest, category, document, prior approval and resulting tier.
The plan displays private paths. Keep it outside the repository.

### 4. Approve, retrieve, and withdraw

```bash
hardknock lessons team import build.json --repository billing --category build-system --approve "$(field approval_digest < "$demo/import.json")"
hardknock lessons team list
hardknock lessons search --action make
hardknock lessons search --action 'make clean'
team_id=$(python3 -c 'import json, sys; print(json.load(sys.stdin)["lesson"]["id"])' < .hardknock/lessons/build.json)
```

Only the first action should receive a team advisory. In this disposable
example simulate contrary evidence, then remove the local approval.

```bash
hardknock lessons team feedback "$team_id" contradicted | tee "$demo/feedback.json"
hardknock lessons search --action make
hardknock lessons team revoke "$team_id"
hardknock lessons team list
```

## What crosses the boundary

The v2 document uses a closed vocabulary. It carries an opaque logical ID,
revision, supersession range, exact proposed operation, fixed advisory
text, required mechanism, a digest of platform, shell and project marker
facts, an author-reported evidence class, validity and revalidation
conditions, and a content digest. The recipient validates the vocabulary
and recomputes the digest. A digest identifies content. It cannot identify
an authorized reviewer.

Commands, checks, raw evidence IDs, logs, task text, private paths, agent
identities and trust decisions stay private. Generated filenames are
withheld by default. **Only** use `--include-selectors` on both
`team review` and `team export` after deciding to share both relative
paths. Review them for sensitive names. An omitted pair cannot activate.
Legacy `lessons export` v1 remains available for human review. It lacks
the required v2 predicates and cannot activate through this workflow.

The recipient supplies a private repository label and one category.
Add `--source DIGEST` to both plan and import to require a known origin
digest obtained independently. A matching URL alone grants nothing.
The private approval pins the canonical root, HEAD, origin state, filename,
exact file bytes and document revision. A changed snapshot or file needs
another plan. A newer revision supersedes an older one only after import.
Rollbacks, changed content under the same revision, and reuse of a revoked
revision are rejected. Remove the file in Git to withdraw it for other
checkouts once they update. Offline clones cannot receive instant revocation.

## How applicability is decided

| Category | Local evidence and limits |
| --- | --- |
| `build-system` | The exact failed command family, its project marker and a Makefile declaring a build target |
| `package-manager` | The exact failed installer family, a pnpm workspace packages declaration and a lockfile for a frozen install |
| `generated-file` | An exact edit target, both regular files, and a Make rule with the output depending on its template and a direct copy recipe |

These are bounded structural checks. They do not evaluate Make, invoke
package managers or prove arbitrary generators. Missing facts, unsupported
versions and unrelated operations abstain. Adapter-reported tool versions
cannot establish an independent version requirement. Export declines a
source whose version constraints cannot be projected. Inspect a fresh plan
after a fact change. No commands come from the document.

Use `--json lessons search --action make` or `--target generated/widget.py`.
Team advice appears separately in `team_advisory`. A structured Bridge
context request can carry the same action. A native interceptible proposal
can receive an advisory after the runtime checks. Task text alone never
activates one. Local corrections take precedence. Incompatible preferences
abstain. The workflow respects disabled learning, context limits and local
prohibitions or approval gates. It creates no grants, credentials,
delegations or effects. Live model transfer remains unqualified.

## Evidence, feedback and revocation

Schema 35 stores approvals and observations in the private home. Use
`lessons team list` from the checkout to inspect them.

| Tier | Meaning |
| --- | --- |
| `imported_advisory` | Reviewed without enough matching facts. Review again to bind. |
| `locally_applicable_advisory` | Local facts matched at review and still match. The author's reported trial supplies no local verification. |
| `locally_replay_supported` | The user linked an independent, matching, controlled local correction. |
| `contradicted` | Local contrary feedback stops delivery for this revision. |
| `stale` | The approval, binding or supporting evidence changed, or the user reported a scope problem. |
| `revoked` | The local decision was withdrawn. History is retained. |

To contribute support, independently discover and replay the same correction
in the receiving checkout. Use `hardknock lessons team feedback "$team_id"
independently-supported --lesson "$local_id"`. The local lesson must be active
and match the snapshot, facts and proposed alternative. A copied assertion
cannot substitute for the trial. Repeated references to the same source
experience count once. Other outcomes are `contradicted`,
`no-longer-applicable` and `needs-narrowing`. They are user reports.

Share only the `contribution` object from the feedback result after review.
It contains a schema, team ID, revision, document digest, outcome and opaque
source reference. Save it as a separate JSON file under
`.hardknock/lessons/`. Use `hardknock lessons team observations build.json
first.json forwarded.json` to inspect reports for that exact revision.
Repeated copies collapse into one. Distinct reported sources do not prove
independence. External reports never modify local evidence or activation.

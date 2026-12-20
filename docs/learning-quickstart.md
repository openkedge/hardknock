# Learn from a correction

Run `hardknock demo` for an isolated walkthrough. To inspect the evidence
yourself, use the following small project with Hardknock on your PATH.
It requires Git, a POSIX shell and Make. Use trusted commands only.
Worktrees share the host filesystem, credentials and network.

```bash
trial=$(mktemp -d)
export HARDKNOCK_HOME="$trial/private"
mkdir "$trial/project"
cd "$trial/project"
git init -q
printf 'default:\n\t@echo draft > result\nbuild:\n\t@echo ready > result\n' > Makefile
git add Makefile
git -c user.name=Demo -c user.email=demo@example.invalid commit -qm 'Build targets'
hardknock init

# The first check intentionally fails and returns 1.
hardknock run --with-experience --script make --check 'grep -qx ready result' 'Build project'
hardknock run --with-experience --script 'make build' --check 'grep -qx ready result' 'Build project'
hardknock lessons list
```

Use the candidate ID printed by the second run. Inspect both commands and
the source check before authorizing their replay.

```bash
id='lesson-REPLACE-WITH-ID'
hardknock lessons explain "$id"
hardknock experiment plan --lesson "$id"
# Inspect the complete plan and copy its approval_digest.
approval='REPLACE-WITH-APPROVAL-DIGEST'
hardknock experiment run --lesson "$id" --approve "$approval"
hardknock lessons search --action make
hardknock lessons search --action 'make clean'
```

Only the first search should recommend the build target. A check failure in
the baseline and a pass in the alternative support the lesson. A reversed
result contradicts it. A tie stays inconclusive. Revalidate with
`hardknock lessons test "$id" --check 'grep -qx ready result'` after changes.

For automatic Bridge observations, follow the [quiet learning guide](quiet-learning.md)
to approve a local verifier, review candidates or suppress a recurring pattern.

## How discovery works

Both script runs must opt into experience. The Bridge also considers clean,
versioned repository-root sessions with one completed shell action and
locally configured checks. For example, in the private home’s `config.toml`
use the canonical workspace path.

```toml
[bridge.evaluators]
"/absolute/path/to/project" = ["grep -qx ready result"]
```

A successful evaluation is compared with the previous attempt for the
same task and repository among the last 128 records. The snapshot, markers, checks, environment
fingerprint and replay timeout must agree. Use a fresh clean session for
each single-action comparison. For multiple attempts inside one session,
see [learning episodes](learning-episodes.md). An inherited environment is only partially observed.
Bridge replay reconstructs both actions under the controlled environment.
Its PATH is `/usr/bin:/bin`. Tools installed elsewhere may be unavailable.

| Observation | Candidate | Fresh-session match |
| --- | --- | --- |
| A simple copy or redirect changes only the destination from generated output to a same-stem template | Edit the template | Exact failed action or generated path in a task or file operation |
| npm or Yarn install fails in a pnpm workspace, then pnpm install passes | Use pnpm | Exact failed action or same task |
| A direct build fails, then `make build` passes in a Makefile project | Use the project build target | Exact failed action or same task |

Use `hardknock lessons search --target generated/client.py` to inspect a
specific edit. [Structural retrieval](structural-retrieval.md) requires
generator evidence or a reviewed mapping before recommending a template.
An explicit unrelated proposed action overrides task text. The detectors
abstain on unrecognized pairs, compound commands and missing checks.
The native adapter reports the action. Hardknock observes the check.
Neither authorizes a replay. MCP's `success` is a self-report and the
evaluated outcome stays inconclusive without checks.

## Share a reviewed advisory

```bash
hardknock lessons review "$id"
# After reviewing the preview, supply its review_digest.
digest='REPLACE-WITH-REVIEW-DIGEST'
mkdir -p .hardknock/lessons
hardknock lessons export "$id" --review "$digest" > .hardknock/lessons/build.json
git diff --no-index /dev/null .hardknock/lessons/build.json
```

Use a new filename. Shell redirection truncates existing files before the
command runs. Review and export use a digest bound to the ID, revision and
document. It records which preview you selected and provides no proof of
reviewer identity. A new revision or different format needs a new review.
Only active, experimentally supported detected corrections can be exported.
The projection uses fixed language and omits shell scripts, filenames,
agent identities, raw logs, repository paths and private evidence IDs.
This v1 team JSON is for people to review in Git. For opt-in consumption
in a different clone, use the [v2 team workflow](team-learning.md). Hardknock never executes or
automatically trusts files from a checkout. Keep the private ledger outside Git.

For KedgeSpec, repeat both commands with `--format kedgespec`. Save the
default stdout as `governance.yaml` and run `kedgespec validate governance.yaml`.
The generated v0.8 document contains one advisory tenet. Bind
`lesson_applies` to the relevant repository and action, and its preference
fact to an independent observation in the receiving policy. Use a separate
unit or merge tenets explicitly when exporting multiple lessons of one type.
Global `--json` wraps the document in the CLI response's `result` field.

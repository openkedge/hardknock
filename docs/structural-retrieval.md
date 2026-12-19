# Structural retrieval

Use the same private home for the original lesson and its consumer. A correction
can advise an agent about an available action. It grants no permission to
execute a command, change policy, approve an effect or commit a change.

## Inspect a decision

```sh
hardknock lessons search --task 'Refresh generated/client.py'
hardknock --json lessons search --target generated/client.py
hardknock --json lessons search --task 'Build the project' --action 'make clean'
```

`report.matches` includes the lesson revision, matched signals, scope, source
mapping when applicable, evidence status, freshness, score and recommendation.
`report.excluded` identifies rejected lessons and the failed gate or budget.
`--include-candidates` is for inspection. Bridge recommendations exclude them.

1. **Check scope.** The original repository root, working directory, Git
   snapshot, platform, required markers and available source version facts
   constrain a correction. An explicit binding can select a different root
   and snapshot. The predicate evaluator distinguishes true, false and
   unknown. A missing required fact prevents activation. A proposal takes
   precedence over task text. The matcher accepts a single edit target or
   one supported command family.
2. **Check evidence.** Require active local support, a supporting latest trial
   and fresh or aging evidence. Contradiction, quarantine, disablement, stale
   evidence and retirement exclude automatic advice. A generated-file name
   alone is insufficient. Require a replayed edit followed by the observed
   source-to-output copy, a verifier beginning with that exact copy, or an
   explicitly reviewed mapping. A passing check of the template alone cannot
   establish a generator.
3. **Rank and limit.** Scope specificity, action or task relevance, heuristic
   confidence and freshness determine the score. Confidence contributes more
   when the agent specifies its action. Evidence count, required markers and
   stable IDs resolve ties. Confidence is a proxy for usefulness. No measured
   time savings or independent sample count is implied. Group recommendations
   by output or operation and suppress conflicting alternatives before
   applying count and size limits.

Task-only generated-file queries recognize a single exact path embedded in
different wording. Build and installation advice requires the original task
digest or an explicit matching command. The command parser recognizes only
listed token sequences, allowing spaces and tabs between tokens. Different
targets, remove and clean operations, extra flags, pipelines and arbitrary
programs never inherit another command's match.

## Review another checkout

Bindings are local decisions in schema 33 under `HARDKNOCK_HOME`. They do not
travel in team exports. Review both files and their generation relationship
in the destination before selecting that checkout.

```sh
hardknock lessons explain "$lesson_id"
hardknock --repo "$clone" lessons bind "$lesson_id" --repository payments
hardknock --repo "$clone" lessons search --target generated/client.py

# Use a reviewed source and output after a rename.
hardknock --repo "$clone" lessons bind "$lesson_id" --repository payments \
  --component app --target app/client.py --template app/client.in
hardknock --repo "$clone" lessons search --target app/client.py
hardknock --repo "$clone" lessons unbind "$lesson_id"
```

The private logical name associates one lesson with reviewed checkouts. The
binding pins the current lesson revision, canonical checkout, commit and
local origin state. Missing origin is a distinct allowed state at review.
A changed, added or removed origin invalidates the binding at refresh. Only a
digest of the URL is stored. The destination must contain the source commit
in its history and preserve the reviewed file blobs. Each required marker,
template and target is a bounded regular file. Equal bytes alone cannot
create a binding. A component requires an explicit target inside it.

Clones, moved checkouts, worktrees and forks each need an explicit review.
A shared remote, matching directory name or repository-supplied metadata
cannot opt in. A shallow clone without the required history abstains.
Review again after a revision, snapshot, origin or mapping change.
`--tool pnpm=9` additionally requires that exact version fact. Adapter
version claims can narrow scope and never grant authority. A CLI query
without a required version fact abstains. Binding projects new selectors
for retrieval only. The original experiment still targets its original
checkout. Unbinding removes the extra scope. Original scope continues to
apply at its own root and snapshot.

## MCP

`hardknock_query_context` accepts task-only requests and an optional `action`.
The following are example tool arguments.

```json
{"task":"Refresh the SDK","action":{"operation":"edit","component":"app","target":"app/client.py"}}
```

```json
{"action":{"operation":"command","family":"npm_install","tool":"npm"}}
```

The tool schema enumerates command families. Targets must be simple relative
paths with no traversal. Components must contain the target. Tool identity
must agree with the family. The hints supply no executable program, file read,
approval or effect API. Context refresh reloads the local evidence cache.
Pre-action scoring uses the captured session and cache without filesystem
or database access. Changes between observations may require fresh context.
No matcher can detect every concurrent change or prove the truth of a host
report.

## Local limits and conformance

The following private configuration shows the defaults.

```toml
[development]
max_lessons = 5
max_redundant_lessons = 0
max_conflicting_groups = 1

[bridge]
max_context_lessons = 5
max_context_bytes = 32768
```

The retrieval budget uses serialized match bytes. Bridge also checks the
rendered context and briefs. Allow up to two additional identical suggestions
per group. Conflicting groups are always excluded. If more groups conflict
than the configured limit, suppress all corrections for that query.
Setting the conflict limit to zero therefore suppresses corrections on
any conflict.

Run the deterministic labels with the following command.

```sh
cargo test --locked --all-features --test corrections labeled_structural_retrieval -- --nocapture
```

The local run yielded 10 true positives and 19 true negatives in 29 cases.
Precision and recall were 100%, false activation was 0% of negative cases,
and abstention was 65.5% of all queries. No case marked as a hard scope
violation activated. Serialized matches averaged about 854 bytes per query
including abstentions. Temporary checkout names affect byte counts.
This excludes fixed protocol text, rejected rows and tokenization overhead.
The suite covers paraphrases, fresh caches, explicit overrides, duplicate
and conflicting evidence, reviewed renames, sibling components, similar
repositories, worktrees, clones, remote drift, versions, markers and
unrelated commands. These results apply only to these local fixtures.

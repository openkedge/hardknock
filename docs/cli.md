# CLI reference

## First run

`hardknock demo` runs a checked generated-file example in temporary storage.
`hardknock benchmark transfer` adds a stateless consumer and a second
repository as controls. Both ignore `--home` and `--repo`.

From a clean committed project, `hardknock init` initializes the private
ledger and shows host detection, suggested checks and measured counts. `connect` aliases `setup`, `lessons` aliases
`lesson`, and `lessons explain` aliases `lesson show`.
See the [correction walkthrough](learning-quickstart.md) for
`lessons review`, `lessons export` and KedgeSpec output. See
[KedgeFlow](kedgeflow.md) for `effect kedgeflow`.

## Transfer evaluation

```text
hardknock benchmark transfer
hardknock benchmark transfer --suite deterministic
hardknock benchmark transfer --suite held-out
hardknock benchmark transfer --suite action-aware
hardknock benchmark transfer --suite live [--live-evidence FILE]
hardknock benchmark transfer --report
```

The original command retains the single-task result. See the
[experience transfer evaluation](experience-transfer-evaluation.md)
for the four-arm offline suites, combined JSON report and live evidence
format. The live option inventories executable availability and can score
separately collected observations. It never starts an agent.
The [action-aware suite](action-aware-retrieval.md) pairs task-only and
operation-aware queries on both earlier partitions and a new structural corpus.

## Quiet learning

```text
hardknock connections
hardknock disconnect [--dry-run]
hardknock learning mode off|observe|suggest|verified
hardknock learning verify --check CHECK [--check CHECK]... [--approve DIGEST]
hardknock learning revoke
hardknock learning inbox
hardknock learning dismiss|suppress|restore LESSON
hardknock learning snooze LESSON [--days DAYS]
hardknock episodes list|candidates
hardknock episodes explain EPISODE
hardknock lessons search --target FILE [--component DIR]
hardknock lessons search --task TASK [--component DIR] [--active-file FILE]...
hardknock lessons search --action COMMAND
hardknock lessons bind LESSON --repository NAME [--target FILE --template FILE] [--component DIR] [--tool NAME=VERSION]
hardknock lessons unbind LESSON
hardknock experiment plan --lesson LESSON
hardknock experiment run --lesson LESSON [--approve DIGEST]
```

See [quiet learning](quiet-learning.md) for consent and review, [learning
episodes](learning-episodes.md) for episode classifications and [structural
retrieval](structural-retrieval.md) for private mappings. A verification
digest approves future checks in the live checkout. A trial digest matches
the exact reviewed comparison requested by the user. The two are independent.

## Team learning through Git

```text
hardknock lessons team review LESSON [--include-selectors]
hardknock lessons team export LESSON [--include-selectors] --review DIGEST
hardknock lessons team inspect FILE
hardknock lessons team plan FILE --repository NAME --category CATEGORY [--source DIGEST]
hardknock lessons team import FILE --repository NAME --category CATEGORY [--source DIGEST] --approve DIGEST
hardknock lessons team list
hardknock lessons team feedback TEAM_ID OUTCOME [--lesson LOCAL_ID]
hardknock lessons team observations FILE REPORT...
hardknock lessons team revoke TEAM_ID
```

Use plain filenames under `.hardknock/lessons/`. The [two-clone
walkthrough](team-learning.md) covers the v2 schema, categories, feedback
and local trust. The original v1 export remains available for human review.

## Installation and lifecycle

```text
hardknock setup [--agent auto|none|claude|codex|hermes|openclaw]...
  [--mode workstation|ci] [--non-interactive] [--dry-run] [--start]
hardknock upgrade [setup options]
hardknock repair [setup options]
hardknock uninstall [--non-interactive] [--dry-run] [--remove-data]
```

Setup resolves a complete plan before mutation. The JSON result includes host
and agent detection, migration state, every managed path, recovery-point
status, service-manager results, strict doctor output, and the private
transaction journal. Setup and repair create an initial recovery point when no
verified managed backup exists. Upgrade always creates or confirms a
pre-migration recovery boundary before refreshing adapters and services.

`--agent auto` installs adapters only for detected hosts during initial setup.
Upgrade and repair reuse the agents recorded by the prior managed setup.
Codex uses its app-server integration and owns no hook file. Workstation mode
plans a `systemd --user` unit or launchd agent; CI mode records the on-demand
Bridge command. `--start` uses the native manager when available and falls back
to bounded detached startup.

Setup refuses symlinked, ambiguously owned, shared-writable, oversized, or
unmanaged conflicting files. Mutating setup operations take a bounded
transaction lock. A failed transaction restores a snapshotted adapter,
service, or setup-manifest file only while its post-write fingerprint still
matches; concurrent changes are preserved and reported for manual recovery.
Recovery backups and a completed database migration remain available rather
than being destructively undone. Uninstall removes only exact managed content,
restarts a previously running Bridge if a later removal step fails, and retains
the evidence home unless `--remove-data` is supplied with a valid matching
setup manifest.

## Generic MCP integration

```text
hardknock integration manifest
hardknock mcp serve --stdio --workspace PATH
```

`integration` is an alias for `integrate`. `integration manifest` prints the
versioned, bounded generic-agent contract: runtime command, stdio transport,
MCP protocol version, tools, capabilities, security exclusions, healthcheck,
and declared platform support. It does not start the Bridge or create agent
state.

`mcp serve` reserves stdin and stdout for newline-delimited MCP JSON-RPC. The
required `--stdio` flag makes the transport choice explicit.
`--workspace PATH` binds context and configured evaluators to an existing
workspace; use an absolute path in agent-host configuration. The process uses
the selected `--home` or `HARDKNOCK_HOME` and routes tool calls through the
authenticated local Bridge.

The current generic contract advertises MCP protocol `2026-07-28` with preview
stability. It exposes exactly three bounded tools:

| Tool | Purpose | State boundary |
| --- | --- | --- |
| `hardknock_query_context` | Retrieve scoped local context. | May omit `hardknock_session_id` to create a session; returns the new handle. |
| `hardknock_record_outcome` | Record a bounded run outcome as local evidence. | Requires `hardknock_session_id`. |
| `hardknock_experiment_status` | Poll bounded progress for an experiment started through a separately authorized native or CLI path. | Requires `hardknock_session_id` and `experiment_id`. |

MCP requests are stateless across subprocesses. Preserve the
`hardknock_session_id` returned by `hardknock_query_context` and send it with
every later stateful tool call. Reused handles are accepted only for an active
`mcp` session in the same canonical workspace. The server accepts at most 32
concurrent requests and honors `notifications/cancelled` by suppressing the
cancelled response. The MCP surface excludes approval grants,
external-effect commits, command execution, and filesystem execution. Generic
experiment creation is deferred until an isolated provider can be enforced.

## V0.17 experience abstraction

```text
hardknock pattern list
hardknock pattern show <pattern-id>
hardknock pattern candidates
hardknock pattern explain <pattern-id>

hardknock abstract list
hardknock abstract show <abstract-id>
hardknock abstract propose
hardknock abstract test-transfer <abstract-id> [--target-tag TAG] [--negative-control]
hardknock abstract validate <abstract-id>
hardknock abstract boundary <abstract-id>
hardknock abstract history <abstract-id>
hardknock abstract impact <abstract-id>
hardknock abstract benchmark

hardknock federate export --abstract-knowledge <abstract-id> [--output FILE | --dry-run]
```

Candidate discovery is deterministic and uses typed shared structure, not
statement similarity. Discovery persists stable candidate identities but does
not promote them. `test-transfer` persists a held-out hypothesis and emits
an equivalent-start baseline/transfer plan for the existing Experiment engine;
it does not execute invented candidates or grant authority. `validate` applies
the promotion policy to already recorded transfer evidence and may promote,
defer, reject, or create a narrower revision plus exceptions.

Abstract Constraints and AntiPatterns require negative controls. Federation
exports only locally validated abstractions and imports them as advisory
objects. See [experience abstraction](experience-abstraction.md).

## V0.13 epistemic evidence

```text
hardknock epistemic create --kind strategy-preference --statement TEXT [scope flags]
hardknock epistemic report <evidence-path.json>
hardknock epistemic show <claim-id>
hardknock epistemic diversity <claim-id>
hardknock epistemic graph <claim-id>
hardknock epistemic gaps <claim-id>
hardknock epistemic challenge <claim-id>
hardknock epistemic compare <path-a> <path-b>
hardknock epistemic domains <claim-id>
hardknock epistemic echoes <claim-id>

hardknock lesson impact <lesson-id>
hardknock lesson quarantine <lesson-id> --reason TEXT
hardknock lesson restore <lesson-id> --reason TEXT
```

`report` accepts one bounded regular JSON file containing an `EvidencePath`.
The context fingerprint is recomputed from observable dependencies before the
immutable record is stored. `challenge` emits a bounded plan; it does not run
agents or experiments. `graph` and `domains` describe known dependency overlap,
not causal proof or mathematical independence.

Quarantine is non-destructive. A quarantined Lesson remains inspectable and in
historical provenance but is excluded from automatic retrieval. Restore is an
append-only activation event and requires a reason.

The optional `epistemic-diversity-basic-v1` assurance profile requires a
controlled experiment and at least `MODERATE` known evidence diversity in
addition to the existing behavioral, freshness, and contradiction gates.

## V0.12 adaptive runtime control

```text
hardknock runtime status
hardknock runtime audit [--limit 100]
hardknock runtime gaps
hardknock runtime policy
hardknock runtime benchmark

hardknock decision list [--limit 100]
hardknock decision show <decision-id>
hardknock decision replay <decision-id> [--policy developer|balanced|conservative]
hardknock decision simulate --scenario <scenario.json> [--policy PROFILE] [--no-record]
hardknock decision simulate --action <shell> [--risk LEVEL] [--knowledge STATE] [--testable] [--no-record]
hardknock decision compare --scenario <scenario.json> [--policies balanced,conservative]
hardknock decision feedback <decision-id> --outcome OUTCOME [--experience ID] [--agent-disagreed]
hardknock why --decision <decision-id>
hardknock run --runtime-mode observe|advise|adaptive|governed [existing run options]
```

Risk levels are `informational`, `low`, `medium`, `high`, and `critical`. Simulation knowledge values are `supported`, `contradicted`, `stale`, `unknown`, and `out-of-scope`. Feedback outcomes are `successful`, `failed`, `avoided-failure`, `unnecessary-intervention`, and `inconclusive`.

Simulation records a decision unless `--no-record` is supplied. Compare is read-only and never executes or persists a proposed action. Replay uses current local evidence and policy, writes a new decision, and never mutates the original. Runtime benchmark executes deterministic in-memory scenarios without a network or external model.

Configuration defaults to advisory control with balanced policy and suggested experiments:

```toml
[runtime]
mode = "advise"
policy = "balanced"

[runtime.experiment]
mode = "suggest"
```

In adaptive and governed direct runs, a non-`ACT` decision prevents the task command from starting. Observe and advise expose the decision without using it as a direct-run execution gate. `ACT` still passes through ordinary capability, sandbox, Effect, and approval enforcement. See [runtime control](runtime-control.md).

## Behavioral contracts and assurance

```text
hardknock contract list
hardknock contract show <id-or-name>
hardknock contract validate <id-or-file>
hardknock contract history <id-or-name>
hardknock contract diff <id-or-name> --from 1 --to 2
hardknock contract register .hardknock/contracts/deploy.toml --skill deploy

hardknock skill certify deploy --profile basic-behavior-v1 --dry-run
hardknock skill certify deploy --profile resilience-basic-v1

hardknock assurance show deploy
hardknock assurance gaps deploy --profile resilience-basic-v1
hardknock assurance history deploy
hardknock assurance diff <certificate-a> <certificate-b>
hardknock assurance export deploy --profile basic-behavior-v1 --output deploy.hkcert
hardknock assurance verify deploy.hkcert
hardknock assurance revoke <certificate-id> --reason "critical regression"
```

`contract validate FILE` is read-only. `contract register` creates a new
immutable revision and binding. `skill certify --dry-run` never persists a
manifest or certificate. A non-dry run persists only when the recommendation
is `eligible`; blocked and additional-evidence results use distinct exit codes.
Certification never runs curriculum trials or commits effects automatically.

## Capability-isolated execution (V0.9)

```text
hardknock capability list
hardknock capability show <profile>
hardknock capability validate <json-or-toml>
hardknock capability explain <reality-id> --request '<CapabilityRequest JSON>'
hardknock capability explain <micro-sandbox-id>
hardknock capability audit [--reality <id>]
hardknock capability diff <left-profile> <right-profile>
hardknock capability revoke --reality <id> <network|process|credentials|effects>
hardknock capability benchmark [--output <json>]

hardknock --repo <repo> reality create --provider container [--profile coding-offline] [--image <reference>]
hardknock reality inspect <id>
hardknock reality execute <id> -- <argv...>
hardknock reality freeze <id>

hardknock --repo <repo> run --provider container [--capabilities <profile>] [--image <reference>] <agent options> <task>
```

Container runs default to `coding-offline` and `debian:bookworm-slim`. Git worktrees reject `--capabilities`/`--image` because they cannot enforce the manifest. A container run records one isolated Experience; V0.9 rejects `--retry-with-experience` and a non-default retry count because retry/reflection subprocesses are not yet routed through the execution proxy.

`reality inspect` reports provider security claims, manifest hash/revision, image digest, runtime metadata, running processes, pending Effects, credentials, violations, network policy, and diff. `freeze` stops new process execution, revokes token/credentials, prevents new Effect preparation, and preserves inspection state. Resume is not implemented.

Inside a container image that includes the separate `hk-effect` binary, `hk-effect propose`, `hk-effect status`, and `hk-effect discard` use `/run/hardknock/bridge.sock` and the Reality token. The default Debian image does not bundle Hardknock. There is deliberately no `hk-effect commit`. Bridge must be running to publish the per-Reality relay. See [capabilities](capabilities.md) and [container Realities](container-realities.md).

## Governed effects (V0.8)

```text
hardknock effect list [--reality <id>]
hardknock effect show <effect-id>
hardknock effect propose --kind <kind> --operation <operation> --target <scheme-uri> [--payload <json>] [--reality <id>] [--prepare]
hardknock effect prepare <effect-id>
hardknock effect commit <effect-id> [--yes | --authorization-file <json>]
hardknock effect discard <effect-id>
hardknock effect compensate <effect-id> --yes
hardknock effect reconcile <effect-id>
hardknock effect capabilities
hardknock effect orphans
hardknock effect cleanup
hardknock effect plan-create --effect <id>... [--dependency BEFORE:AFTER] [--compensate-on-failure]
hardknock effect plan-commit <plan-id> --yes
hardknock benchmark transactional-effects [--output <json>]
```

`propose --prepare` is a convenience for two guarded lifecycle operations, not commit. Mock fixture setup is available through `effect fixture-set` and `effect fixture-show`; `--inject-fault` is limited to deterministic adapters. `reality show` includes effect counts, and `reality discard` refuses to remove the worktree if attached effect cleanup is incomplete.

Human output includes an explicit “prepared only” message. JSON retains the complete Effect, preview, receipts, and event stream. See [effects](effects.md).

## V0.7 federation

```text
peer list | add --name NAME --public-key FILE | show PEER | trust PEER | block PEER | remove PEER
federate status
federate export (--lesson ID | --skill NAME | --reflex ID | --abstract-knowledge ID | --external ID) [--output FILE | --dry-run]
federate import FILE
federate test FEDERATED_ID [--check SCRIPT ...]
federate promote FEDERATED_ID --experience EXPERIENCE_ID
federate publish OBJECT --target DIRECTORY [--namespace team/NAME] [--dry-run]
federate search [--kind KIND] [--marker MARKER]
federate search --repository DIRECTORY [--producer NODE] [--task-family FAMILY] [--marker MARKER]
federate backlog | audit | compare LEFT RIGHT
provenance OBJECT
conflict list | show ID | test ID [--check SCRIPT ...]
profile federation
benchmark federation [--output FILE]
```

Export requires explicit publication and refuses overwrite. `--dry-run` returns the complete redacted, signed payload without writing or publishing it. Raw artifacts remain excluded; `--include-artifacts` is deliberately refused in this version. Import rejects invalid signatures, hash/ID mismatches, unsafe paths, bad references, excessive depth, and oversized files. A bundle from an unknown signing key is surfaced as `unknown_key`; add its public key as a peer to establish a local administrative relationship.

Import creates new `federated-<uuid>` IDs while retaining origin node/object/bundle mappings. External items remain advisory. `federate test` is an explicit request to execute the imported Lesson's baseline and alternative as trusted local shell candidates in Git worktrees; the normal isolation warning applies. A supporting test reaches `locally_supported`. Only a separate later successful Experience in a compatible context can be supplied to `promote` for `locally_validated`.

`lesson search --include-federated` appends separately labeled external candidates after local results. Federated evidence never outranks local validated evidence in the combined display. Remote Reflexes show requested and effective behavior separately; effective behavior is always `ADVISE` on import.

## V0.5 curriculum

```text
curriculum plan (--skill NAME | --task-family NAME) [--profile resilience-basic] [--budget 5] [--replicate]
curriculum run ID
curriculum list | show ID | why ID | report ID | cancel ID
skill harden NAME [--profile PROFILE] [--budget N] [--replicate]
skill package NAME [--profile PROFILE]
task-family register NAME --experience ID [--experience ID ...]
task-family list | show NAME
```

Planning creates no Realities. `harden` explicitly plans and runs. JSON uses `event: curriculum` and a typed `result`; full plans retain policy explanations, engine/evidence references, coverage/maturity before/after, reservations and recorded usage. Normal `skill show` displays the package; `skill list` retains the registered Skill status plus latest derived metadata. `--budget` counts curriculum trial slots, with controls/response arms additionally charged to Reality and agent-run limits. An exact replication is allowed with `--replicate`; all other policy gates remain in force.

Exit codes: planned/completed 0, partially completed 3, cancelled 5; rejected input/policy errors use 2. A tested failure can be a completed, useful curriculum observation. Cancellation is a request; inspect terminal status for cleanup confirmation. [Complete configuration, demo and benchmark](curriculum.md).

## V0.4 strategy experiments

`hardknock try [QUESTION] --candidate NAME=STRATEGY --candidate NAME=STRATEGY --check COMMAND` runs shell alternatives; `--agent NAME` interprets them as task prompts. `--session ID` uses the active native Bridge contract. Budget flags are `--budget-realities`, `--budget-agent-runs`, `--budget-duration` (`500ms`, `30s`, `5m`), and shell-only `--max-commands-per-reality`. Optional tie breakers are `--minimize-diff-size` and `--minimize-duration`; `--allow-network` declares advisory intent, not isolation.

Inspection adds `experiment list --agent`, `experiment show`, `why --experiment`, `experiment replay [--all | --candidate NAME]`, `experiment fork --candidate NAME=STRATEGY`, `experiment cancel`, `reality tree`, and `reality export ID --patch PATH`. Export refuses overwrite and never applies changes. No `reality commit`/adopt command is provided.

New experiment responses use `event: experimentation` and a tagged `result`. A completed experiment exits 0 even if candidates fail or tie; inspect each evaluator outcome. Rejected/failed experiments exit 2, cancelled experiments 5. `experiment list` retains legacy `experiments` and adds `strategy_experiments`; legacy `show` JSON is preserved. Human progress goes to stderr; JSON output remains one final result. See [the runnable guide](agent-experiments.md) for examples, configuration, and safety boundaries.

The first empirical transfer loop is implemented for Linux/macOS. Build from source with stable Rust, Git, and a C compiler:

```bash
cargo build --locked
./target/debug/hardknock --help
```

Below, `hardknock` means the built binary on PATH or its absolute path. Use a committed repository without staged, unstaged, or untracked changes. Hardknock does not stash, commit, or reset the source checkout. Ignored files are not copied; submodules are unsupported.

## Run and evaluate

Choose exactly one adapter:

```bash
# Opaque agent: task is substituted into one literal argv element.
hardknock --repo /path/to/repo run \
  --agent-command 'my-agent --prompt {task}' \
  --check 'make lint' --check 'make test' 'fix the build'

# Explicit script: eligible for manual counterfactual replay.
hardknock run --script './fix.sh' --check './test.sh' 'fix the build'

# Local fixture: failed evaluation triggers deterministic reflection + two trials.
hardknock run --agent test-agent --check './test.sh' 'upgrade dependencies'
```

Initialize the fixture as described in [experiments.md](experiments.md#run-the-offline-demo). `test-agent` requires its marker at the Git repository root. It simulates package-manager behavior without installing npm/pnpm or downloading anything.

`--agent-command` uses shell quoting only to split argv. Exactly one complete argument must be `{task}`; substitution occurs afterward. No implicit shell expansion takes place. An explicit template such as `sh -c '{task}'` intentionally treats the task as shell code. Generic agents inherit the environment and cannot be replayed automatically.

`--script` and checks use `/bin/sh -c`. The script is executed verbatim; the task string is a recorded goal, **not** substituted into the script. Scripted runs use the controlled environment documented in [experiments.md](experiments.md#equivalence-and-limits). All adapters are noninteractive with stdin closed. Native adapters use the separate integration commands below; `run --agent claude` is not a supported shorthand.

| Flag | Behavior |
| --- | --- |
| `--agent-command TEMPLATE` | Opaque executable/argv adapter |
| `--script SCRIPT` | Explicit replayable shell script |
| `--agent test-agent` | Deterministic fixture adapter and automatic experimental comparison |
| `--check SCRIPT` | Required shell check; repeat to run several in order |
| `--timeout-secs N` | Per agent/check process deadline; default 300, range 1–86400 |
| `--keep` | Retain task-attempt Realities; experiment trials are still discarded |
| `--with-experience` | Opt into context files and discover corrections between comparable checked scripts |
| `--no-experience` | Disable advice, fixture reflection and retries; audit matches measure repeated mistakes |
| `--retry-with-experience` | Opt into fresh-state retries with applicable supported Lessons |
| `--experience-budget N` | Cap additional paired experiment trials plus retries; initial task is outside this budget |
| `--max-retries N` | Budget 0–10, default 1; only active with the retry flag |
| `--action SCRIPT` | Proposed action for relevance; repeatable |
| `--min-relevance N` | Retrieval minimum, default 0.50 |
| `--recommend-threshold N` | Delivery threshold, default 0.70 |
| `--strong-threshold N` | Strong relevance threshold, default 0.85 |

All required checks must pass. An agent exiting zero does not establish task success. A failed agent with passing checks can have a successful task evaluation. No checks means `inconclusive`; the CLI preserves its historical process-based exit code in that case. Normal failed checks do not skip later checks; timeouts or cancellation do.

Output identifies process result, evaluation, Experience, applications, repeated mistakes, and artifacts. Delivered advice appears on stderr before execution. The fixture reports any new hypothesis/trials, updated Lesson and retry results. Counterfactual support does not change the original task result: without `--retry-with-experience`, that failed run exits 1. With retries, the final attempt determines the exit code; original evidence stays unchanged. `--keep` retains each task attempt, not experiment trials.

```bash
hardknock run --agent test-agent --check './test.sh' \
  --retry-with-experience --max-retries 1 'upgrade dependencies'
```

Timeout, interruption, inconclusive evaluation, or missing applicable advice do not trigger automatic retries. Failed evaluated tasks retry within the explicit budget. Experiment trials are additional executions, not counted as retries. `--no-experience` conflicts with advice/retry flags. See [retrieval](retrieval.md).

## Evidence and Lesson inspection

```bash
hardknock execution list
hardknock execution show exec-<uuid>
hardknock experience list
hardknock experience show exp-<uuid>
hardknock lesson list
hardknock lesson show lesson-<uuid>
hardknock experiment list
hardknock experiment show experiment-<uuid>
```

Use full IDs returned by the CLI. Executions are raw process records. Experiences include evaluation, context, failure signatures, and durable artifact references. Lesson details include the source Experience, hypothesis ID/provider, scope, evidence IDs, confidence, and revision. Experiment details include both actions, trials, Reality/Experience IDs, state, and conclusion. JSON detail responses retain the complete typed record.

## Manual hypotheses and experiments

```bash
hardknock lesson propose \
  --experience exp-<uuid> \
  --claim 'The baseline script may create conflicting state in this repository' \
  --avoid './agent-script.sh baseline' \
  --prefer './agent-script.sh alternative'

hardknock experiment run --lesson lesson-<uuid>
```

Propose does not execute anything. It creates a scoped Candidate at confidence 0.42. Run reconstructs the source Experience's starting commit and uses its original checks/deadlines. `--avoid` must match the **entire** recorded script after trimming outer whitespace; `--prefer` replaces that script. No interception of commands inside an opaque live agent is attempted. Unsupported replay conditions fail clearly before trials begin.

The CLI does not accept arbitrary Lesson statuses or confidence values. An inconclusive comparison exits 3; support or contradiction exits 0 because the investigation completed. The Lesson's status conveys which conclusion was reached.

## Search, retest, retirement, and explanation

```bash
hardknock lesson search --repo /path/to/B --action 'npm install'
hardknock lesson search --include-candidates --action './agent-script.sh baseline'
hardknock lesson test lesson-<uuid> --repo /path/to/related-fixture
hardknock lesson test lesson-<uuid> --repo /path/to/repo \
  --check './test.sh' --task 'revalidate after a dependency change'
hardknock lesson retire lesson-<uuid> --reason 'superseded after dependency change'
hardknock lesson list --include-retired
hardknock why
hardknock why --experience exp-<uuid>
hardknock status
```

Search accepts the same relevance thresholds as run and explains matches/exclusions. Task text (`--task`) is recorded but not scored. Candidates are debugging results only and are never injected.

`lesson test` makes a new paired Experiment in the target snapshot using the explicit avoid/prefer scripts. Scope must match. Supplied checks take precedence; fixture repositories default to `./test.sh`, while others require `--check`. A supporting retest alone is not an observed application and cannot validate. A controlled contradiction lowers confidence and excludes the Lesson from default retrieval. Retesting retired Lessons is refused.

Retirement accepts an optional reason and records time/reason in a new revision, preserving evidence. Repeating retirement returns the existing revision without replacing its reason. Retired Lessons need `--include-retired` for listing and are never injected.

`why` selects the latest applied influence, falling back to the latest Experience if none exists. It distinguishes `Observed` from `SelfReported`, shows context, action, Lesson revision at use, current status/confidence, origin and experiments. `--experience` selects a specific run, including ignored/control cases. `status` reports counts, not a benchmark. All support `--json`.

## Reality management

```bash
hardknock reality create
hardknock reality create --provider container --profile coding-offline
hardknock reality list
hardknock reality show r-<uuid>
hardknock reality inspect r-<uuid>
hardknock reality execute r-<uuid> -- /bin/sh -lc 'make test'
hardknock reality freeze r-<uuid>
hardknock reality fork r-<uuid>
hardknock reality diff r-<uuid>
hardknock reality discard r-<uuid>
hardknock reality cleanup
```

Create uses `--repo`; subsequent operations use persisted repository references. Fork recreates the original commit, not the parent's modifications. Diff includes tracked/nonignored files against that commit, with patch bytes in human mode and an artifact reference in JSON mode. Saved diffs remain available after disposal.

Discard removes the selected provider resources while retaining records/artifacts, and refuses active leases or unsafe paths. For a container it also removes its internal network, token, relay, credentials, and underlying managed worktree. Cleanup removes unlocked automatic-run orphans, skipping manual, kept, or capture-failure Realities. Stop abandoned commands before cleanup; escaped descendants and external effects cannot be undone.

## Global flags and JSON

| Flag | Behavior |
| --- | --- |
| `--repo PATH` | Source Git repository; default current directory |
| `--home PATH` | Dedicated storage directory outside the source; overrides `HARDKNOCK_HOME` |
| `--json` | One JSON result on stdout; newline-delimited JSON diagnostics on stderr |
| `--quiet` | Suppress stdout, not warnings/errors; conflicts with JSON and verbose |
| `--verbose` | Debug tracing on stderr; does not dump argv/environment |
| `--no-emoji` | Remove emoji from human output |

Global flags can precede or follow subcommands. `--help` and `--version` remain text. Child logs are captured to files, never mixed into CLI stdout. Runtime/usage errors leave stdout empty and emit an `error` object on stderr:

```json
{"event":"error","message":"Record exp-… not found","exit_code":2}
```

The existing single-result JSON contract is preserved, rather than introducing a streaming stdout protocol. `run_completed` retains `execution`/`reality`, `experience`, nullable `lesson` and `experiment`, and adds `retries`, `retry_stop_reason`, and `interrupted`. Each retry carries its own execution, Reality, and Experience. Other events include `experience(s)`, `lesson(s)`, `experiment(s)`, `experiment_completed`, `execution(s)`, `reality`, `realities`, `reality_diff`, and `cleanup_completed`. Parentheses here denote singular/plural event names, not literal syntax. New result events are `lesson_search`, `why`, and `status`. Diagnostics include `isolation_warning`, `relevant_experience` (before execution), `error`, and optional structured tracing.

On partial experiment runtime failure, inspect `experiment list/show` and `experience list`: evidence may have been persisted even though stdout contains no success response. The error identifies the Experiment and any retained Reality. Schemas remain pre-alpha and may evolve through migrations.

## Storage

```text
~/.hardknock/
├── hardknock.db
├── artifacts/
│   ├── transient/                 # bounded disposable scratch artifacts
│   └── exp-<uuid>/
│       ├── agent/{stdout.log,stderr.log}
│       ├── check-0/{stdout.log,stderr.log}
│       ├── check-1/{stdout.log,stderr.log}
│       ├── agent.diff.patch
│       ├── diff.patch
│       ├── context.md / context.json  # when experience enabled
│       ├── agent-usage.json            # valid opaque-agent report
│       ├── execution.json
│       └── metadata.json
├── realities/
├── fixtures/                      # versioned bundled sources for replay
├── backups/                       # verified automatic migration backups
├── locks/
└── logs/
    └── bridge{,.1,.2,.3,.4}.jsonl
```

Each original run and trial has its own Experience artifact directory. Existing `exec-<uuid>` directories remain readable. Hash references retain the fields `blake3`/`bytes` and add `kind`. The final diff includes check effects; the agent diff does not. The Experience mirror is not self-hashed.

The data directory is owner-only and SQLite is owner read/write; WAL/SHM sidecars may appear. Detached Bridge diagnostics retain one 1 MiB active JSONL file and four 1 MiB archives; foreground tracing goes to stderr. Bridge/native capture adds bounded redaction and `config.toml`; generic runner logs are not retroactively sanitized. Tasks, scripts, and logs can contain secrets; review before sharing.

Operational commands:

```bash
hardknock doctor --strict
hardknock migration dry-run
hardknock backup /new/path/to/backup
hardknock --home /original/home restore --verify /path/to/backup
hardknock storage status
hardknock storage check-capacity --bytes 1048576 --files 16
hardknock storage prune
hardknock storage prune --apply
```

Backups contain the database and artifacts with verified manifests. Restore
requires the original recorded home path and a missing or empty target.
Storage limits count every artifact while pruning only regular files below
`artifacts/transient/`; retained Experience evidence is protected. See the
[production operations guide](operations.md) for migration, retention,
service, diagnostics, and recovery details.

## Exit codes and cancellation

| Code | Meaning |
| --- | --- |
| `0` | Management succeeded, checks passed, or a classified experiment completed; with no checks, agent exited zero |
| `1` | Task evaluation failed/timed out; with no checks, agent failed/timed out; strict doctor reports degraded readiness |
| `2` | Usage or runtime/internal failure; strict doctor reports not-ready findings |
| `3` | Explicit experiment completed inconclusively |
| `4` | Reserved for future policy/invariant failures |
| `5` | Intervention required, invalid replay conditions, active lease, SIGINT/SIGTERM interruption |
| `6` | Reserved for future candidate selection |

Cancellation terminates the active process group, records available evidence, and skips pending work. Normal failures, timeouts, and interruptions clean up. Capture/storage failures preserve the affected Reality. SIGKILL/power loss can leave running Experiments and orphan worktrees; automatic experiment resumption is deferred.

## Deferred commands

Autonomous skill synthesis and universal action interception remain deferred. V0.12 intercepts actions reported through the native Bridge and gates direct `hardknock run`; it does not transparently intercept arbitrary shell, syscall, or external API activity. `try` and `benchmark longitudinal` are implemented; see [agent experiments](agent-experiments.md) and [persistent development](development.md). Native integration commands remain a preview with live acceptance pending. The generic adapter has a tested context-file contract; see [agent integration](agent-integration.md).

## V0.10 tools and attestations

```bash
hardknock tool list [--include-disabled]
hardknock tool show NAME_OR_ID
hardknock tool verify NAME_OR_ID
hardknock tool validate hardknock-tool.toml
hardknock tool register hardknock-tool.toml
hardknock tool disable NAME_OR_ID
hardknock tool audit [--sandbox ID]
hardknock tool benchmark [--output FILE]
hardknock tool run NAME [--reality ID] [--runtime container|host]
hardknock tool run NAME --explain-capabilities [--reality ID]
hardknock capability explain MICRO_SANDBOX_ID
hardknock attestation list
hardknock attestation show ID
hardknock attestation verify ID
hardknock attestation replay ID
```

The default runtime is a disposable container and does not silently downgrade.
`--runtime host` requires `--allow-host-fallback` and records `Observed`,
non-isolated evidence. Attestation replay reports when the original input was
not retained because only its hash is available.

## V0.2 resilience commands

```text
chaos run --fixture KIND --profile PROFILE [--trials N] [--max-duration SECONDS]
chaos run --agent test-agent --check SCRIPT --perturb CONDITION TASK
chaos run --command SCRIPT --check SCRIPT --perturb CONDITION TASK
chaos run --skill NAME_OR_ID --perturb-sweep delay=0,100,500,1000,2000
chaos list | show ID | report ID
envelope list | show ID
reflex list | show ID | test ID [--perturb CONDITION] | enable ID | disable ID
recovery list | show ID | test ID
skill list | show NAME_OR_ID | register NAME --experience ID
```

Kinds: `retry-resilience`, `stale-credential`, `config-drift`. Profiles: `latency`, `command-failure`, `config-drift`, `credential`. Conditions: `delay:100ms`, `command-failure:once|N|always`, `env:KEY=VALUE`, `file:relative-path=content`. Repeat `--perturb` for separate campaign trials; in `reflex test`, repeated values form one compound paired condition. Read [the chaos guide](chaos.md) for defaults, limits, exact behavior, JSON events, and exit semantics. Bundle mode uses a managed fixture source, not `--repo`.

`why` additionally explains historical Reflex match → Lesson → chaos Trial → source Experience, including scope, precursor, confidence, and test-only/active status. `status` includes new resource counts. Resilience commands emit `event: resilience` with a typed `result`; campaign progress is NDJSON on stderr, leaving stdout as one final object. Fixture action logs are in `agent-N/`, rather than the single-process `agent/` directory.

## V0.3 Bridge and integrations

```bash
hardknock bridge start [--foreground] [--tcp PORT]
hardknock bridge status
hardknock bridge sessions
hardknock bridge inspect hk-s-<id>
hardknock bridge stop
hardknock integration manifest
hardknock mcp serve --stdio --workspace /absolute/project
hardknock integrate list
hardknock integrate doctor
hardknock agent capabilities
hardknock events tail [--follow] [--after SEQUENCE]
hardknock integrate claude install [--config /absolute/settings.json]
hardknock integrate claude uninstall
hardknock integrate hermes install [--config /absolute/plugin-directory]
hardknock integrate openclaw install [--config /absolute/plugin-directory]
hardknock integrate codex check [--executable /path/to/codex] [--allow-untested]
hardknock --repo /path/to/project integrate codex run [--resume THREAD] 'task'
```

Brackets indicate optional arguments. Integration commands return JSON even without `--json`. `doctor` verifies managed files, Bridge reachability, local configuration, and Codex version/schema/initialization if installed; it does not claim native plugin enablement. Codex run returns a queued recording ID; task evaluation completes asynchronously. Poll `run_status` with `bridge call` or inspect event telemetry. Successful submission is not successful evaluation.

`integration-event --agent claude` consumes one native hook payload on stdin. `bridge call` consumes one authenticated-transport payload without credentials in input. `hardknock-test-adapter` accepts JSONL events with `HARDKNOCK_HOME` set; all session/action/run IDs remain explicit. See the [integration guide](integrations.md) for configuration, privacy and exact capability limits.

For Codex, a version other than the fixture-tested version may proceed with a
warning only when its generated core App Server schemas contain the required
fields and initialization succeeds. This status does not claim approval-schema
compatibility; unsupported inbound requests fail closed. `--allow-untested`
acknowledges that warning and does not bypass schema checks.

## V0.6 development commands

```text
profile show | rebuild | snapshot | gaps [--agent KIND | --task-family NAME | --shared]
  [--agent-version VERSION] [--model MODEL] [--since DATE|30d | --last-days N | --last-experiences N]
profile history [--agent KIND | --task-family NAME | --shared]
profile compare [subject flags] --from DATE_OR_SNAPSHOT --to DATE_OR_SNAPSHOT
profile export [profile flags] --output NEW_JSON_FILE
growth [subject flags]
timeline [--skill NAME | --lesson ID] [--agent KIND] [--since DATE|30d] [--limit N]
episode start NAME [subject flags] | finish ID | list
experience health [subject flags] | maintain [subject flags]
revalidation list | run ID
lesson history ID
skill history NAME | revise NAME --experience ID
skill package NAME [--profile PROFILE]
skill package history NAME | diff NAME --from N --to N
skill package export NAME [--revision N] --output NEW_JSON_FILE
benchmark longitudinal [--output NEW_JSON_FILE] | list
doctor
```

The global `--repo` selects the default Repository subject. Agent subjects default to the whole local store. Health/maintain need a clean repository context; read-only profile/history commands do not. JSON uses `event: development` with a `result.kind` discriminator. `doctor` is local evidence/database health; `integrate doctor` still diagnoses native integrations. [Full semantics and examples](development.md).
## Experience economics (V0.16)

```bash
hardknock explore plan --budget-trials 8 --max-agent-runs 3
hardknock explore run [portfolio-<uuid>]
hardknock explore status
hardknock explore show opportunity-<uuid>
hardknock explore why opportunity-<uuid>
hardknock explore report
hardknock explore history [portfolio-<uuid>]
hardknock explore replay portfolio-<uuid>
hardknock explore benchmark
hardknock experience debt
```

`plan` persists an explainable reservation plan and never executes a trial.
`run` marks reservations active and emits typed plans for the existing learning
engines; it does not create a second experiment implementation. `replay`
recomputes without mutating the original revision. Use `--json` for the complete
value vector, costs, saturation state, and selection/deferral reasons.

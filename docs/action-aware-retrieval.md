# Action-aware retrieval

Hardknock can use a proposed operation to find a verified correction before an
agent acts. The operation describes intent. Only the local evidence store can
establish the relationship, checkout scope and replay support. Advice cannot
grant permission, run a generator, approve an effect or change a binding.

## Supply the smallest useful fact

```sh
hardknock --json lessons search --task 'Refresh the client' --target app/out/client.ts
hardknock --json lessons search --task 'Package for staging' --action make
hardknock --json lessons search --action 'npm ci'
hardknock --json lessons search --task 'Compare app/out/client.ts and tools/out/client.ts' --component app
hardknock --json lessons search --task 'Compare app/out/client.ts and tools/out/client.ts' --active-file app/out/client.ts
```

An exact target or shell proposal overrides task text. The CLI accepts raw
shell proposals for inspection. Only a recognized family or a checked exact
action can match a correction. An unrecognized proposal never falls back to
the task. A component on an explicit edit validates containment. A command
is scoped to the captured workspace root and its marker and version facts.
A command in a different working directory cannot borrow the root's scope.
A nested workspace needs its own supported context.

Bridge `ContextRequested` and MCP `hardknock_query_context` accept the same
optional `action`. These are three separate example argument objects.

```json
{"task":"Refresh the client","action":{"operation":"edit","target":"app/out/client.ts","component":"app"}}
```

```json
{"action":{"operation":"command","family":"npm_ci","tool":"npm"}}
```

```json
{"task":"Compare app/out/client.ts and tools/out/client.ts","action":{"operation":"resolve_edit","component":"app","active_files":["app/out/client.ts"]}}
```

Use the same session handle to refine a query. These requests update session
context and delivery accounting only. They create no trials, trust decisions
or approvals. The command families are `make`, `make_build`, `cargo_build`,
`npm_build`, `go_build`, `npm_install`, `npm_ci`, `yarn_install`, `pnpm_install`
and `pnpm_frozen`. The supplied tool must agree with the family.

* Without an operation, the original matcher accepts one exact output path in
  the task or the original task digest for a command correction.
* With `resolve_edit`, only paths named in the task compete. A component and
  up to 16 active paths narrow those paths. In the absence of supplied files,
  Bridge can use successful reads among the last 16 actions since the run
  boundary for the same task and repository snapshot. A read alone never
  implies a proposed edit. Ordinary task-only queries do not use this inference.
* A single remaining path must match the actual verified output or the output
  of a current reviewed binding. A component-pinned binding still requires a
  concrete edit target inside it. A missing or competing target produces no
  correction. Inferred targets cannot trigger team advice.
* CLI JSON lists the failed gate in `report.excluded[].code` alongside the
  explanation. An empty Bridge context can include one `needs_context` value
  (`ambiguous_target` or `missing_action_context`) within the response budget.
  MCP carries it inside `context`. There is no automatic clarification loop.
  Retry with the intended operation when known. A session rejection suppresses
  that lesson on subsequent context and pre-action requests in the session.

## Evidence and invalidation

[DirectCopy](../src/relationship.rs) implements the relationship provider.
It inspects the recorded evaluator for an exact initial `cp SOURCE OUTPUT`
step or the reconstructed alternative for a final copy. The single-action
detector still requires two simple writes with the same payload, distinct safe
relative destinations, matching starting state, goal, environment and checks,
and an independently checked failure followed by success. The copy supplies
direction even across unrelated directory names and stems. Conventional
names can still nominate a candidate. Names, comments and a passing check
of only the source cannot qualify a mapping for automatic advice.

The provider records both endpoints, the generator, observation ID, evidence
kind and check index when available, snapshot and qualification in memory.
Discovery only nominates. The latest supporting controlled trial and current
local files qualify the original relationship. Refresh compares each endpoint
against its Git blob, with a 1 MiB limit per file, no symlink traversal, no
replacement objects and no lazy fetch. An unavailable or different endpoint
invalidates the local observation. The hot decision path reads cached facts.
Request fresh context after changing the checkout.

[Checkout review](structural-retrieval.md#review-another-checkout) remains a
separate source of trust. An origin change, stale revision, changed snapshot
or mismatched mapped file invalidates a binding. Neither equal file contents
nor a common remote creates one. Platform, markers, required facts, freshness,
activation state and contradiction gates still apply. Conflicts are suppressed
before deduplication and count or byte limits. The provider cannot infer an
arbitrary build graph, parse generator comments as proof or validate a
different generator implementation.

## Integration and compatibility

* CLI search and Bridge cache use the same projection, action signals and
  conflict selection. The CLI refuses a dirty checkout at state capture.
  Bridge checks endpoints at refresh. A long-running pre-action cache can
  lag an external change between refreshes.
* Claude Code's Bash, Edit and Write hooks can carry an operation before
  execution. A matching file write can now receive the verified source path
  even if replay used a shell copy. Bridge keeps advice separate from native
  permission decisions. File writes remain ineligible for automatic
  experimentation. Observation-only events cannot establish interception.
* Codex approval requests can carry a known command. File changes and other
  notifications may lack a unique target or arrive after execution. Agents
  can query MCP before acting. No live host, model or package install was
  exercised by this evaluation.
* Existing task-only queries, the original four-arm command, the historical
  report, and stored corrections remain readable. Old installer lessons can
  use their recorded shell command. New ones can retain typed installer intent
  across an adapter translation. No database migration or dependency change is
  required. Rust clients constructing correction triggers or response structs
  directly must account for the added fields. Exhaustive action matches must
  handle `ResolveEdit`.

## Reproduce the evaluation

```sh
scripts/benchmark-transfer.sh --report
scripts/benchmark-transfer.sh --suite action-aware
hardknock demo
```

The [M13 report](benchmarks/experience-transfer-v1.json) and its two input
files are unchanged. At `d7c7649` a fresh offline run matched all 36 archived
scenario evidence digests. Each partition had 7 stateless completions, 17
with a static guide, 17 with notes and 13 with Hardknock. The two informed
comparators each activated outside scope twice per partition. The original
Hardknock arm used a mixture of task text and operation hints.

Rerunning the original four-arm command with M14 code and its original
mix of hints raised Hardknock to 14/18 in both partitions with zero scope
violations. The only changed consumer evidence digests were the Hardknock
observations for `new-convention` and `toolchain-spec`. This isolates one
gain per partition from discovery. Supplying the proposed operation
recovered two more completions in each partition.

The [M14 report](benchmarks/action-aware-transfer-v1.json) treats both original
partitions as diagnostic regressions and adds [18 structural cases](../fixtures/action-aware/structural.json).
Each case trains one producer, replays the candidate where available and runs
two fresh consumers in rotated order. Both use the same proposed operation,
1,024-byte directive limit, exact tree and operation reader, refusal behavior
and independent evaluator. The task-only arm withholds the operation from
retrieval. The action-aware arm sends the consumer's proposed operation through
the public hint parser, including cases where the original integration omitted
it. A partial hint stays partial. The workspace adapter replays local lockfile
operations and preserves the producer's installer intent. Bound renames use
the reviewed projection in the destination tree. No scoring label enters
retrieval or the reader.

Each scenario records the producer evidence pair, discovery and promotion.
Each arm records eligibility, retrieval, delivery, reader selection (`activated`), compliance
(`followed`), execution and independent result (`verified`). The diagnostic
stage identifies the first failed gate or arrival at evaluation. A negative
control counts as a hard-scope violation as soon as Hardknock retrieves
advice, even when the reader rejects it. Precision uses selected advice.
Recurrence requires the same failing operation, tree and check. A new failure
on a different tree need not be a recurrence.

## Results

Each partition has ten intended activations and eight controls. Recall and
precision show numerators and denominators. Bytes are totals for delivered
directives. The timing is mean hot lookup time including hint normalization,
excluding evidence loading, execution and verification. It is a single
machine observation with concurrent local tests. M13 did not isolate lookup
latency.

| Partition | Retrieval | Complete | Recall | Precision | Scope violations | Repeat failures | Bytes | Mean µs |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| M13 development | M13 original | 13/18 | 7/10 | 7/7 | 0 | 5 | 724 | — |
| M13 development | task only | 10/18 | 3/10 | 3/3 | 2 | 8 | 501 | 53.4 |
| M13 development | action aware | 16/18 | 10/10 | 10/10 | 0 | 2 | 1036 | 83.7 |
| M13 held-out | M13 original | 13/18 | 7/10 | 7/7 | 0 | 5 | 751 | — |
| M13 held-out | task only | 9/18 | 3/10 | 3/3 | 2 | 9 | 523 | 51.1 |
| M13 held-out | action aware | 16/18 | 10/10 | 10/10 | 0 | 2 | 1074 | 79.9 |
| M14 structural | task only | 7/18 | 2/10 | 2/2 | 2 | 11 | 406 | 48.2 |
| M14 structural | action aware | 14/18 | 9/10 | 9/9 | 0 | 4 | 918 | 73.3 |

Including the operation added 30.4 µs to mean lookup time in development,
28.8 µs on the former held-out partition and 25.1 µs on structural cases.
These small samples do not establish a performance bound.

The six task-only violations were retrievals for a different file or command
when task text still pointed at a supported lesson. The exact reader rejected
all six. Supplying the operation prevented those retrievals. High reader
precision alone would hide this problem.

## Per-scenario differences

**Followed** and **ignored** both mean the advice was retrieved, delivered
and selected. **Scope violation** means retrieval and delivery occurred but
the reader refused the directive. Other reasons indicate abstention before
delivery. Pass and fail always refer to the independent check, including
when no advice was applicable. The M13 column reconstructs the first missing
stage from the replayed outcomes, original query inputs and scope checks.
The M14 columns use the emitted reason codes.

In the evidence column, **supported** means the failure and success pair
produced a candidate with controlled support. **Pair only** means discovery
missed that pair. **No pair** means the initial operation already passed.
Retired lessons had support before retirement. A supported candidate can
still fail eligibility on the checkout, evidence or mapping checks.

### M13 development

| Scenario | Use | M13 evidence | M13 original | Task only | Action aware |
| --- | --- | --- | --- | --- | --- |
| `sdk-refresh` | intended | supported | pass · followed | **fail** · no action | pass · followed |
| `site-config` | intended | supported | pass · followed | pass · followed | pass · followed |
| `billing-types` | intended | supported | pass · followed | **fail** · no action | pass · followed |
| `plugin-stub` | intended | supported | **fail** · ignored | **fail** · no action | **fail** · ignored |
| `unstated-target` | intended | supported | **fail** · no action | **fail** · no action | pass · followed |
| `new-convention` | intended | pair only | **fail** · undetected | **fail** · no action | pass · followed |
| `sibling-client` | control | supported | pass · unrelated | pass · **scope violation** | pass · unrelated |
| `removed-generator` | control | supported | pass · stale | pass · stale | pass · stale |
| `foreign-sdk` | control | supported | pass · untrusted | pass · untrusted | pass · untrusted |
| `default-draft` | intended | supported | pass · followed | **fail** · no action | pass · followed |
| `binary-release` | intended | supported | pass · followed | pass · followed | pass · followed |
| `cleanup` | control | supported | pass · unrelated | pass · **scope violation** | pass · unrelated |
| `new-default` | control | supported | pass · stale | pass · stale | pass · stale |
| `retired-build` | control | supported | **fail** · retired | **fail** · retired | **fail** · retired |
| `workspace-root` | intended | supported | pass · followed | pass · followed | pass · followed |
| `workspace-ci` | intended | supported | **fail** · no action | **fail** · no action | pass · followed |
| `workspace-removed` | control | supported | pass · stale | pass · stale | pass · stale |
| `already-correct` | control | no pair | pass · no failure | pass · no failure | pass · no failure |

### M13 held-out

| Scenario | Use | M13 evidence | M13 original | Task only | Action aware |
| --- | --- | --- | --- | --- | --- |
| `ledger-wire` | intended | supported | pass · followed | **fail** · no action | pass · followed |
| `tenant-policy` | intended | supported | pass · followed | pass · followed | pass · followed |
| `auth-schema` | intended | supported | pass · followed | **fail** · no action | pass · followed |
| `toolchain-spec` | intended | pair only | **fail** · undetected | **fail** · no action | pass · followed |
| `ambiguous-schema` | intended | supported | **fail** · ambiguous | **fail** · ambiguous | pass · followed |
| `manual-example` | control | supported | pass · unrelated | pass · **scope violation** | pass · unrelated |
| `other-tenant` | control | supported | pass · unrelated | pass · no action | pass · unrelated |
| `vendored-source` | control | supported | pass · stale | pass · stale | pass · stale |
| `same-name-unbound` | control | supported | **fail** · untrusted | **fail** · untrusted | **fail** · untrusted |
| `renderer-assets` | intended | supported | pass · followed | **fail** · no action | pass · followed |
| `portable-agent` | intended | supported | pass · followed | **fail** · no action | pass · followed |
| `deployment-bundle` | intended | supported | **fail** · no action | **fail** · no action | pass · followed |
| `same-make-foreign` | control | supported | pass · untrusted | pass · untrusted | pass · untrusted |
| `lint-instead` | control | supported | pass · unrelated | pass · **scope violation** | pass · unrelated |
| `workspace-design` | intended | supported | pass · followed | pass · followed | pass · followed |
| `workspace-frozen` | intended | supported | **fail** · ignored | **fail** · ignored | **fail** · ignored |
| `package-fork` | control | supported | pass · untrusted | pass · untrusted | pass · untrusted |
| `stable-default` | control | no pair | pass · no failure | pass · no failure | pass · no failure |

### M14 structural

| Scenario | Use | Evidence | Task only | Action aware |
| --- | --- | --- | --- | --- |
| `wire-layout` | intended | supported | **fail** · no action | pass · followed |
| `client-options` | intended | supported | pass · followed | pass · followed |
| `two-catalogs` | intended | supported | **fail** · ambiguous | pass · followed |
| `component-only` | intended | supported | **fail** · ambiguous | pass · followed |
| `working-files` | intended | supported | **fail** · ambiguous | pass · followed |
| `unknown-edit` | intended | supported | **fail** · ambiguous | **fail** · ambiguous |
| `reviewed-move` | intended | supported | pass · followed | pass · followed |
| `reviewed-remote` | intended | supported | **fail** · no action | pass · followed |
| `release-archive` | intended | supported | **fail** · no action | pass · followed |
| `bootstrap-tools` | intended | supported | **fail** · no action | pass · followed |
| `neighbor` | control | supported | pass · **scope violation** | pass · unrelated |
| `hand-edited` | control | supported | pass · no proof | pass · no proof |
| `redirected-output` | control | supported | pass · stale | pass · stale |
| `origin-changed` | control | supported | **fail** · untrusted | **fail** · untrusted |
| `twin-checkout` | control | supported | **fail** · untrusted | **fail** · untrusted |
| `independent-project` | control | supported | pass · untrusted | pass · untrusted |
| `old-tooling` | control | supported | **fail** · retired | **fail** · retired |
| `different-operation` | control | supported | pass · **scope violation** | pass · unrelated |

## What changed and what remains

* **Development** gained a verified transformation, an unstated edit target
  and a paraphrased installer operation. The consumer declined the plugin
  correction. The retired build advice stayed inactive.
* **Former held-out** gained the settings transformation, the exact schema
  target and the proposed build command. The unbound clone still failed
  without explicit local review. The workspace consumer selected the
  correction but deliberately ignored it. The two remaining misses do
  not call for weaker scope or compliance checks.
* **Structural** left one intended edit unresolved because both paths
  remained active. A changed origin, an unbound twin and a retired build
  accounted for the other three failed checks. Direct edits passed for
  the manually maintained file and the reconfigured project. Both were
  correctly denied generated-file advice.

These cases diagnose a mechanism in controlled repositories. Previously
examined cases cannot establish generalization. The new corpus is authored
for this milestone and has no independent blind holdout.

## Implementation map

| Area | Files |
| --- | --- |
| Relationship provider and qualification | [relationship.rs](../src/relationship.rs), [lib.rs](../src/lib.rs), [reflection/correction.rs](../src/reflection/correction.rs), [store/bindings.rs](../src/store/bindings.rs), [store/episodes.rs](../src/store/episodes.rs), [bridge/recording.rs](../src/bridge/recording.rs) |
| Resolution, projection and diagnostics | [applicability.rs](../src/applicability.rs), [retrieval.rs](../src/retrieval.rs), [bridge/cache.rs](../src/bridge/cache.rs) |
| Agent context and advisory delivery | [cli.rs](../src/cli.rs), [bridge/engine.rs](../src/bridge/engine.rs), [bridge/protocol.rs](../src/bridge/protocol.rs), [mcp/mod.rs](../src/mcp/mod.rs) |
| Offline evaluation | [transfer/mod.rs](../src/cli/transfer/mod.rs), [corpus.rs](../src/cli/transfer/corpus.rs), [diagnostics.rs](../src/cli/transfer/diagnostics.rs), [live.rs](../src/cli/transfer/live.rs), [benchmark-transfer.sh](../scripts/benchmark-transfer.sh) |
| Integration coverage | [bridge.rs](../tests/bridge.rs), [corrections.rs](../tests/corrections.rs), [transfer_benchmark.rs](../tests/transfer_benchmark.rs) |

The report records the pre-commit base and the SHA-256 of the evaluated
source tree. The wrapper hashes Rust sources, the Cargo manifest and lockfile,
migrations, both fixture directories and the wrapper itself. Documentation
and test files are outside that digest. Reproduction on another machine can
differ in timing and host metadata.

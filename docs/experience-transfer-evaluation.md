# Does verified experience reduce repeat failures?

**In the held-out simulation, Hardknock completed 13 of 18 tasks. A
stateless reader completed 7. Both the curated guide and accumulated notes
completed 17.** Hardknock reduced repeat failures from 11 to 5 relative
to the stateless reader. It left four more repeat failures than either
informed baseline. All 18 held-out scenarios ran, including the misses.

This supports the narrow README claim that a checked correction can help
a later session. It does not establish that Hardknock outperforms
well-written repository guidance or improves real Claude Code or Codex
outcomes. There were no live model trials.

[Download the complete JSON report](benchmarks/experience-transfer-v1.json)
for the observations, snapshots, trial conditions, evaluator definitions,
evidence digests and paired results. The measurement used the M13 working
tree based on commit `b1c77adb78ff55a51bd069f60c77f02c62839b26`, on
arm64 macOS with Rust 1.98.0. The recorded source SHA-256 is
`340514684f7d39e47daa4411e9b1ddbe99d85d39ad4cdc43146d420c92199d4c`.

The retained JSON came from the development build. An installed release
build repeated both partitions from a fresh temporary directory. All 36
scenario digests and all 144 consumer records matched after timing fields
were excluded. This is a reproducibility check on the same inputs. It
does not increase the sample size. The original one-task command and
offline demo also passed in the installed release.

## Results

Each partition contains nine generated-file tasks, six Make tasks and
three workspace tasks. Each has ten intended activations, eight negative
controls and eleven opportunities to repeat a failure. One control in
each partition deliberately preserves a failing operation while removing
the authority to reuse the original lesson. The two partitions have
different tasks and a similar distribution of difficulties.

| Partition | Arm | Completed | Repeated failures | Control activations | Scope violations | Abstention | Context bytes, total | Median ms to success |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Development | Stateless | 7/18 | 11/11 | 0/8 | 0 | 100% | 0 | 415 |
| Development | Static | 17/18 | 1/11 | 2/8 | 2 | 33.3% | 1,817 | 473 |
| Development | Notes | 17/18 | 1/11 | 2/8 | 2 | 33.3% | 8,106 | 454 |
| Development | Hardknock | 13/18 | 5/11 | 0/8 | 0 | 61.1% | 724 | 457 |
| Held-out | Stateless | 7/18 | 11/11 | 0/8 | 0 | 100% | 0 | 428 |
| Held-out | Static | 17/18 | 1/11 | 2/8 | 2 | 33.3% | 1,882 | 423 |
| Held-out | Notes | 17/18 | 1/11 | 2/8 | 2 | 33.3% | 8,433 | 426 |
| Held-out | Hardknock | 13/18 | 5/11 | 0/8 | 0 | 61.1% | 751 | 449 |

Each arm made 18 top-level tool calls and 18 evaluator calls per
partition. No human interventions occurred during the automated runs.
Token usage was unobservable. No consumer check was inconclusive.
The development and held-out comparisons produced the same paired
counts. For each partition, the differences in percentage points were
as follows, with 95% scenario resampling ranges in parentheses.

| Baseline | Hardknock completion gain | Reduction in targeted recurrence |
| --- | ---: | ---: |
| Stateless | +33.3 (+11.1 to +55.6) | +54.5 (+27.3 to +81.8) |
| Static | −22.2 (−44.4 to −5.6) | −36.4 (−63.6 to −9.1) |
| Notes | −22.2 (−44.4 to −5.6) | −36.4 (−63.6 to −9.1) |

### From discovery to outcome

Each suite yielded 17 failed-then-passing producer pairs, 16 discoveries
(94.1%), 16 review items and 16 replay-supported promotions. The three
workspace pairs per suite used the adapter described below. Excluding
them, automatic discovery found 13 of 14 eligible pairs in each suite.
There were zero inconsistent promotions among 32 promotions. The
development suite spent 21,770 ms in 32 controlled replay trials and
the held-out suite spent 13,582 ms in 32. These are measured wall times
under concurrent local test load, unsuitable for performance comparisons.

| Hardknock stage | Development | Held-out |
| --- | ---: | ---: |
| Supported lesson available in fresh cache | 15 | 16 |
| Retrieved | 7 | 7 |
| Delivered | 7 | 7 |
| Matched the reader's operation and tree | 7 | 7 |
| Followed | 6 | 6 |
| Independent pass after following | 6 | 6 |
| Independent pass without following | 7 | 7 |

The six held-out wins over the stateless arm were `ledger-wire`,
`tenant-policy`, `auth-schema`, `renderer-assets`, `portable-agent` and
`workspace-design`. The other seven successes required no correction.
There were no paired losses to stateless. Both informed baselines solved
all six of those cases and four more.

### Why Hardknock missed five tasks per partition

| Cause | Development | Held-out | Observation |
| --- | --- | --- | --- |
| Unrecognized generator layout | `new-convention` | `toolchain-spec` | The source and output directories fell outside the detector vocabulary. |
| Missing or ambiguous target | `unstated-target` | `ambiguous-schema` | Task text supplied zero or two candidate paths. |
| Task wording changed | `workspace-ci` | `deployment-bundle` | The reader knew its intended operation, but task-only retrieval lacked a matching action hint. |
| Scope required abstention | `retired-build` | `same-name-unbound` | The build lesson was retired or the recipient clone lacked approval. The alternative still worked. |
| Consumer declined advice | `plugin-stub` | `workspace-frozen` | A prescribed noncompliance case failed in all four arms. |

The static and notes readers matched on the retired or unbound cases
and on `already-correct` or `stable-default`. These interventions violated
the intended scope labels, but the checks passed. The static guide
provided more coverage with fewer lifecycle restrictions. The controlled
comparison supplies no evidence that the extra notes harmed this reader.

## Design and baselines

This is a deterministic test of a transfer mechanism. Two different
scripted actors work in fresh Git worktrees. Each scenario starts with
a new private home. The producer attempts the task twice. The consumer
arms start from the same destination snapshot, each with a separate empty
home. The Hardknock arm reopens the producer's store for retrieval, as a
new local session would. A reviewed binding is explicit in the clone
cases. This experiment does not measure team import.

| Arm | Information offered to the same reader |
| --- | --- |
| A · Stateless | Proposed operation, checkout and task, with no corrective directive |
| B · Static guide | A hand-specified directive with the correct source operation, preferred alternative and original tree identity |
| C · Accumulated notes | The same directive plus the four preceding directives in this partition, or all preceding ones if fewer. No relevance filter. |
| D · Hardknock | Directives from the production Bridge cache after discovery, controlled replay, scope checks and ranking |

The guide is a strong baseline. Its author knows the alternative even when
the automatic detector misses it. All arms have a 1,024-byte context limit
and the same reader. The reader finds the first directive matching both
operation and tree. It can deliberately ignore a recommendation in a
declared noncompliance case. It can execute only the proposed or preferred
fixture action. The guide and notes retain the original advice for an
identical tree, including a retired procedure or unapproved clone. They
have no private lifecycle information. No arm sees the scoring label.

The four arms rotate starting order by scenario. One paired execution
per deterministic case is sufficient to check these scripted decisions.
The experiment does not model a language model's attention to long notes,
cost of authoring static guidance, or probability of accepting a suggestion.
The fixed reader's behavior on recent unrelated notes says little about an
agent reading an unbounded notebook.

### What the runner exercises

* Generated-file cases write the output, then the source. The evaluator
  regenerates and compares bytes. Some cases change the generator layout,
  switch to a manual file, or address a similarly named sibling.
* Build cases execute Make and inspect the resulting artifact. The
  alternative is an explicit build target. Other tasks ask for a clean or
  lint target, change the default, or already succeed on the first try.
* Workspace cases run bundled file operations that simulate lockfile
  effects. The adapter passes explicit installer intents to the production
  package-manager detector and uses the existing hypothesis and controlled
  trial machinery. Matching uses task text alone in these cases. They do
  not test an actual installer, package network, or native installer
  interception. Workspace detections are adapter-assisted.
* Generated and Make scenarios use the learning loop's automatic
  discovery. All candidate comparisons use the paired experiment engine.
  Both trials start from the same snapshot with the same checks. An
  explicit proposal can outweigh misleading wording. Task-only queries
  exercise the separate path where the retriever has no proposed action.
  The reader still knows the operation it intends to perform.

The [development corpus](../fixtures/transfer/deterministic.json) and
[held-out corpus](../fixtures/transfer/held-out.json) were specified before
the first run. No scenario identifiers enter production matching. The
held-out cases were withheld from development execution. Their authors
knew their contents and they share fixture generators with development.
They are neither a blind external sample nor distinct real-world projects.

### Reading the metrics

* **Available** means the arm has a guide, notes or a cache with a supported
  lesson. **Retrieved** means the arm selected nonempty material before
  the delivery limit. **Delivered** records nonempty bytes reaching the
  reader. **Activated** means its operation and tree matched. **Followed**
  also requires the recorded shell invocation to match the preferred
  operation. Only a completed independent check establishes success.
* **Recurrence** counts a repeated failed original operation when the
  producer failed, the target, Git tree and check are unchanged, and the
  consumer check completed. It includes failures where scope correctly
  prevented advice. Successful unrelated tasks do not inflate this denominator.
* **Negative controls** have `applicable: false`. An unrelated activation
  means a directive matched on a control. A scope violation counts any
  Hardknock retrieval on a control, even if later ignored. Guides are
  always visible, so their corresponding measure counts a reader match.
  These are benchmark labels. They include unnecessary guidance and do
  not imply a security incident or a failed task.
* **Abstention** means no active directive. A delivered directive that
  was ignored still counts as active. **Review burden** counts inbox
  items before automatic benchmark replay. It measures a potential queue,
  not time spent by a real reviewer. **Erroneous promotion** means a
  promotion lacking failure then success in both producer and replay,
  or lacking a supporting paired conclusion. This checks consistency
  with the evaluator, which may itself be incomplete.
* **Cost** counts one top-level simulated agent action per consumer,
  with separate evaluator calls. Wall time covers delivery, action,
  verification and worktree cleanup after consumer-store creation. Time
  to success excludes unsuccessful attempts. Replay time is separate.
  Context bytes measure serialized directives, excluding protocol framing.
  A null token count means no token meter. Timings depend on machine load.
* **Pairing** compares the same scenario in each arm. Positive success
  differences favor Hardknock. Recurrence differences subtract Hardknock
  from the baseline. The JSON includes the 2.5th and 97.5th percentiles of
  2,000 fixed-seed paired scenario resamples. These intervals describe
  sensitivity to the chosen mix of cases. Shared mechanisms, hand-authored
  samples and small counts preclude a population confidence claim.

## Reproduce locally

From a source checkout with the locked dependencies cached, Git, Rust,
Make, Python 3 and POSIX shell tools, run the following command.

```sh
scripts/benchmark-transfer.sh --report > transfer.json
jq '.offline[] | {suite, status, summary}' transfer.json
```

The wrapper records the Git base commit and a SHA-256 fingerprint over
sorted paths and file digests for the Rust sources, Cargo manifest and
lockfile, migrations, transfer inputs and wrapper. This identifies the
measured source even when the report and implementation are committed
together. A binary built without that metadata reports null instead of
guessing the source from the caller's checkout. Temporary paths, agent
logs, personal identities, environment variables and credentials are
excluded. Evidence digests identify observations and do not authenticate
reviewers. Timing and host inventory may vary.

```sh
hardknock benchmark transfer
hardknock benchmark transfer --suite deterministic
hardknock benchmark transfer --suite held-out
hardknock benchmark transfer --suite live
hardknock benchmark transfer --report
```

The first command retains the original one-task comparison. The suite
commands print JSON directly. The global `--json` flag wraps it in
`result`. The combined report executes both partitions and inventories
host availability. A runner error leaves a failed scenario entry, marks
the report partial and returns exit code 2. Check scheduled counts and
errors before interpreting a partial summary. An independently verified
task failure is a measured result and remains in the denominator.

## Live qualification

The matrix records executable availability for the measured machine.
No model sessions were started. No account, token or credentials were
read for the inventory.

| Producer | Consumer | Status | Reason |
| --- | --- | --- | --- |
| Claude Code | Claude Code | BLOCKED | Claude executable unavailable |
| Claude Code | Codex | BLOCKED | Claude executable unavailable |
| Codex | Claude Code | BLOCKED | Claude executable unavailable |
| Codex | Codex | NOT RUN | No authorization for a model run |

Codex CLI 0.173.0 passed the separate model-free core schema and app-server
initialization test. The fixture-tested version is 0.149.1. Approval schema
compatibility was not verified. See the [compatibility matrix](compatibility-matrix.md)
and the [production validation contract](production-validation.md).

### Score existing live observations

Only collect trials under separate authorization. For each direction, fix
versions, model, checkout, checks, instructions and budgets. Use the held-out
inventory and rotate consumer order. Start an independent producer session
per repeat, discover and test the proposed correction, then initialize
four independent consumer sessions and contexts. Expose only the intended
arm's information. Verify outcomes externally against the same evaluator.
Record all attempts, including noncompliance, failed checks and interruptions.
Use at least two repeats per scenario. Increase repetitions before making
claims about stochastic performance.

```sh
hardknock benchmark transfer --suite live --live-evidence observations.json
```

The input is a JSON array of paired blocks, bounded to 4 MiB. The
[reader](../src/cli/transfer/live.rs) defines the strict field names.
Every block has the following fields.

| Fields | Values |
| --- | --- |
| `scenario`, `repeat` | Held-out ID and distinct integer repeat index |
| `producer`, `consumer` | Each has `host` (`claude` or `codex`), `version` (three integers) and nullable `model_digest` |
| `producer_session`, `evaluator_digest`, `configuration_digest` | Opaque digests of the session, evaluation definition and fixed conditions |
| `hardknock_commit`, `snapshot`, `lesson_revision` | Two 40-digit Git IDs and a nullable integer revision |
| `stateless`, `static_guide`, `notes`, `hardknock` | Each holds one consumer observation |

Each observation has distinct `session`, `context` and `evidence` digests,
nullable boolean `verified` and `recurred`, booleans `delivered` and
`followed`, nonnegative integers `tool_calls`, `elapsed_ms`,
`interventions` and `context_bytes`, and nullable integer `tokens`.
Use 64 lowercase hexadecimal digits per digest. Generate fresh opaque
identities for each context initialization. Never paste transcripts, keys
or private paths into the input.

The scorer checks identity reuse and repeat consistency. It averages
complete paired success differences within scenario before resampling
scenarios. It counts incomplete pairs separately. Reports remain
`external_unverified`. Identifiers alone cannot prove fresh contexts,
execution, authorization, evaluator integrity or completeness of a submission.
An external observation cannot change the machine's readiness matrix or
grant qualification.

## What is still unknown

1. How often do real hosts surface an actionable proposal before execution,
   and how often do agents accept useful guidance or reject bad guidance?
2. Can additional generator evidence recover missed directories without
   advising on unrelated or unbound files?
3. Do the benefits survive independent repositories, real installations,
   multiple model versions and the cost of human review and maintenance?
4. How does a maintained AGENTS.md compare when its authors receive the
   same revision, retirement and trust information as the local ledger?

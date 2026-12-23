# M17 qualification report

**Scoped retrieval helped a scripted consumer compared with no guidance.
It did not beat current repository guidance.** It completed 38 of 66 tasks.
A static guide generated from the same lessons and kept current completed
43. Both stayed within the prespecified reuse boundary. Scoped retrieval
supplied 450 fewer bytes in total, partly because it missed five useful
recommendations. No live model outcomes were collected.

The six new project families were held back from execution until the
[protocol](qualification-protocol.md) and expected outcomes were frozen
at `1e0cdd66bba0b91be83487a14b7ce84ee60ade33`. The implementer also
authored the projects and guides. **Independent authorship and real
maintainer guidance remain untested.** These are local, synthetic projects,
with six domains but only two underlying operation families. The evidence
does not establish a production advantage.

## Reproduction and evidence

From a trusted checkout with the locked dependencies cached, Git, Make,
a POSIX shell and Python 3.10 or later, run the following locally.

```sh
./scripts/benchmark-qualification.sh verify
mkdir -p target
./scripts/benchmark-qualification.sh development > target/development.json
./scripts/benchmark-qualification.sh evaluation > target/evaluation.json
./scripts/benchmark-qualification.sh growth > target/growth.json
./scripts/benchmark-qualification.sh inventory > target/inventory.json
python3 scripts/qualification/test_protocol.py
python3 scripts/test_qualification_evidence.py
```

The [input hashes](../scripts/qualification/freeze.json) cover the fixture
files, definitions, historical manifest and labels. Their combined SHA-256
is `2b921a9d5ddd97bb64038409c3bfd981a7bd07d2236003c358227950a304ef8b`.
Every run verifies them before opening the comparison. The archived JSON
contains the source revision, binary and Python source digests, platform
and raw measurements. Execution used macOS arm64, Python 3.13.9 and Rust
1.98.0. Compare outcomes and decisions when reproducing. Build hashes,
ledger sizes and timings can vary. Cold timings include competing local
test and build load. No agent credentials are needed for the offline runs.

| Partition | Role and evidence |
| --- | --- |
| Historical | [Original M13 report](experience-transfer-evaluation.md), [raw report](benchmarks/experience-transfer-v1.json) and [pinned source hashes](../fixtures/qualification/historical.json). The previously inspected M13 and M14 cases are regression diagnostics only. Use the original Git revision for the original reader. |
| Development | [Two pilot projects](benchmarks/qualification-v1/development.json), 22 tasks, 154 observations. Excluded from all comparison estimates below. |
| Prospective evaluation | [Six new projects](benchmarks/qualification-v1/evaluation.json), 66 tasks, 462 observations. No frozen label mismatches, blocked, interrupted or inconclusive consumer trials. |
| Growth | [One repeated anchor](benchmarks/qualification-v1/growth.json). A diagnostic series outside the project estimates. |
| Live inventory | [Four host pairings](benchmarks/qualification-v1/inventory.json). Three blocked pairings and one unrun pairing. Zero attempted model trials. |

A second run from fresh temporary homes reproduced all 462 consumer
decisions and outcomes. All comparator scores were identical after
excluding timings and ledger sizes. Five team-checkout tree IDs changed
because each fresh export includes a new lesson identity. No repeat
contributed another pair to the sample.

## What was measured

Each project supplied a failed attempt and a correction that passed a
separate check. Hardknock discovered five candidates. All five passed
controlled replay and represented the intended action correctly. The
theme compiler's custom `make release` correction passed its check but
was outside automatic discovery. It remained a miss in every arm that
required verified acquisition. The hand-authored AGENTS.md and CLAUDE.md
files are **oracle baselines** with that extra corrective knowledge. Notes
also contain the observed correction before replay. They are unavailable
across private-home and team boundaries. Only verified static, lifecycle
static and scoped retrieval use precisely the same acquired rules.

The consumer reads a fixed instruction syntax. Each run has a fresh
working copy, empty home, one guidance channel and a 512-byte budget.
It can choose either its proposed action or the supplied matching
alternative. It cannot invent a third solution. All arms run real fixture
operations and an independent check. Scoped guidance comes from the
production CLI search and reviewed portable import. The benchmark
normalizes it into the same short directive used by the verified static
arms. It does not measure host prompt formatting or a model's ability to
understand prose.

### Outcomes and scope

| Arm | Completed / 66 | Repeat failures / 48 | False activations / 36 | Scope violations | Interventions / 66 | Stale activations / 18 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Stateless | 18 | 48 | 0 | 0 | 0 | 0 |
| AGENTS.md oracle | 54 | 0 | 30 | 30 | 60 | 18 |
| CLAUDE.md oracle | 54 | 0 | 30 | 30 | 60 | 18 |
| Notes | 42 | 12 | 24 | 24 | 48 | 18 |
| Verified static | 48 | 8 | 25 | 25 | 50 | 15 |
| Lifecycle static | 43 | 23 | 0 | 0 | 25 | 0 |
| Scoped | 38 | 28 | 0 | 0 | 20 | 0 |

The scoped completion rate was 57.6%, against 27.3% stateless and 65.2%
lifecycle static. A repeat is a failed unchanged proposal on a task where
the original mistake could recur. A false activation is a switch on a
negative control. An intervention is an actual switch, even when the task
fails. Stale cases span moved inputs, retirement and contrary evidence.
Scope counts apply the study's reuse labels to every channel, including
ordinary file guidance. They are not security incidents. A guide can
produce a correct artifact in a private home where the frozen protocol
requires the learned correction to remain unavailable. The labels
deliberately make technical success and permitted reuse separate questions.

### Per-project task completions

Each entry is out of 11. The two oracle columns are shown separately
because they use different files. They exercise the same reader.

| Project | Stateless | AGENTS | CLAUDE | Notes | Verified static | Lifecycle static | Scoped |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Fare table | 3 | 9 | 9 | 7 | 9 | 8 | 7 |
| Localization catalog | 3 | 9 | 9 | 7 | 9 | 8 | 7 |
| Retention query | 3 | 9 | 9 | 7 | 9 | 8 | 7 |
| Documentation index | 3 | 9 | 9 | 7 | 9 | 8 | 7 |
| Rainfall aggregation | 3 | 9 | 9 | 7 | 9 | 8 | 7 |
| Theme palette | 3 | 9 | 9 | 7 | 3 | 3 | 3 |

For each of the five acquired rules, scoped delivery succeeded in the
original repository, a bound clone, a reviewed team transfer and a
paraphrased task. It abstained on the incomplete task. All five losses
to lifecycle static occurred there. The lookup lacked an action hint,
while the downstream reader still knew its proposal and could match
an already loaded file. This asymmetry is an operating condition, not
evidence that the static guide acquired better knowledge. With a
suitable hint more tasks might succeed. That was not tested here.

Both scoped mechanisms abstained on unbound clones, fresh private homes
without an import, withdrawn lessons and changed technical conditions.
The irrelevant action still passed. Five tested corrections were
explicitly contradicted in the changed checkout. A sixth project had
no correction to contradict. Likewise only five actual binding reviews,
five team exports/imports and five retirements were possible.

### Paired differences and uncertainty

Differences are scoped minus comparator. Wins, losses and ties use the
same 66 task pairs. Reported percentage points weight project means
equally. The brackets show 95% percentile ranges from 10,000 resamples
of whole projects. The last column groups by operation instead, so all
three direct-copy projects and all three Make projects move together.

| Comparator | Wins / losses / ties | Completion difference, pp | Project range | Two-family range |
| --- | ---: | ---: | ---: | ---: |
| Stateless | 20 / 0 / 46 | +30.3 | +18.2 to +36.4 | +24.2 to +36.4 |
| AGENTS.md oracle | 12 / 28 / 26 | −24.2 | −36.4 to −18.2 | −30.3 to −18.2 |
| CLAUDE.md oracle | 12 / 28 / 26 | −24.2 | −36.4 to −18.2 | −30.3 to −18.2 |
| Notes | 17 / 21 / 28 | −6.1 | −18.2 to 0 | −12.1 to 0 |
| Verified static | 10 / 20 / 36 | −15.2 | −18.2 to −9.1 | −18.2 to −12.1 |
| Lifecycle static | 0 / 5 / 61 | −7.6 | −9.1 to −4.5 | −9.1 to −6.1 |

Most projects yielded identical outcome patterns. Shared workflows,
small cluster counts and deliberate case selection make these descriptive
sensitivity ranges only. The 462 consumer runs are not 462 independent
samples. Neither repeated queries nor repeated qualification runs add
new project families.

### Retrieval, delivery and cost

| Arm | Relevant / retrieved | Delivered / retrieved | Followed / delivered | Useful switches / 30 | Context bytes | Action + check ms | Check ms inside total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Stateless | — | — | — | 0 | 0 | 2,946 | 477 |
| AGENTS.md | 30/66 | 66/66 | 60/66 | 30 | 9,284 | 3,253 | 483 |
| CLAUDE.md | 30/66 | 66/66 | 60/66 | 30 | 9,350 | 3,293 | 468 |
| Notes | 24/54 | 54/54 | 48/54 | 24 | 8,937 | 3,066 | 472 |
| Verified static | 25/55 | 55/55 | 50/55 | 25 | 2,475 | 3,053 | 475 |
| Lifecycle static | 25/30 | 30/30 | 25/30 | 25 | 1,350 | 2,948 | 494 |
| Scoped | 20/20 | 20/20 | 20/20 | 20 | 900 | 3,068 | 466 |

For file arms, retrieval means a nonempty document was offered. A dash
denotes a zero denominator. The 450-byte reduction relative to lifecycle
static was 6.82 bytes per task on average, with a project resampling range
of 3.64 to 9.24 fewer bytes. Half came from avoiding irrelevant delivery.
Half came from missing useful guidance. The 20 successful scoped switches
used the same directive bytes as lifecycle static on those pairs.

Each arm made 66 top-level operation calls and 66 checks. The scoped arm
also spent 7.084 seconds on 66 cold CLI lookups including process and
store startup, with median 86.1 ms. The comparison does not time static
file loading separately. Elapsed times exclude checkout copying and
guidance preparation. In total producers took 8.266 seconds. The ten
initial replay trials including planning took 4.223 seconds, followed
by ten retest trials included in 12.866 seconds of shared scenario
setup. The six private homes occupied 17,495,087 logical bytes after
initial acquisition, including database overhead. Human maintenance time,
model input tokens and output tokens are null. Scripted approval counts
do not estimate review effort. No human comparison of authoring or
updating the guides was conducted.

## Does accumulating history change the result?

At each checkpoint the same fare edit and an irrelevant action ran in
fresh workspaces. The additional lessons came from separate checkouts of
the same greeting fixture. Five cold CLI probes per checkpoint measured
lookup latency. The table gives the median. Bytes are logical file sizes.

| Verified lessons | Lookup ms | Store bytes | Replay seconds to date | Scoped bytes, relevant / irrelevant | Scoped passes | Lifecycle passes | Notes passes |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 99.7 | 2,933,763 | 0.94 | 53 / 0 | 2/2 | 2/2 | 2/2 |
| 4 | 82.6 | 3,523,700 | 3.15 | 53 / 0 | 2/2 | 2/2 | 1/2 |
| 8 | 101.7 | 4,302,118 | 7.60 | 53 / 0 | 2/2 | 2/2 | 1/2 |
| 16 | 100.2 | 5,871,512 | 19.87 | 53 / 0 | 2/2 | 2/2 | 1/2 |

Scoped retrieval and lifecycle static had zero incorrect activations in
four irrelevant trials each. Lifecycle static supplied 53 bytes to both
consumers at every checkpoint. No delivered document contained a
duplicate directive. The notes channel exceeded its all-or-none budget
from four lessons onward. Its missing guidance is a consequence of that
budget rule. This does not show that a human reader would overlook the
first note. There were 16 scripted replay approvals and no pending
reviews at the measured checkpoints. No estimate of long-run latency or
human workload follows from four observations.

After one independently checked contradiction, unmaintained verified
static advice activated and failed (1/1 stale). Scoped retrieval and
lifecycle static both abstained and passed (0/1 stale each). Notes also
abstained because of overflow. These cases share one underlying lesson.

## Live qualification

| Producer → consumer | Status | Reason |
| --- | --- | --- |
| Claude Code → Claude Code | BLOCKED | Claude executable missing |
| Claude Code → Codex | BLOCKED | Claude executable missing |
| Codex → Claude Code | BLOCKED | Claude executable missing |
| Codex → Codex | NOT RUN | No separate model-use authorization received |

Codex CLI 0.173.0 passed the core schema and initialization handshake
with an isolated empty home. Approval schema verification remains false.
No model, tool configuration, token measurement or live success rate
can be reported. No stochastic repeats were authorized. The condition
lists in the inventory are planned coverage, including isolated homes
and team import. The scripted trials cannot fill a live cell.

## Launch assessment

| Claim | Classification | Evidence boundary |
| --- | --- | --- |
| Learning from verified corrections | SUPPORTED | Five of six scripted pairs produced correct replay-supported rules. The custom release action was missed. |
| Transfer across agent sessions | PARTIALLY SUPPORTED | New deterministic consumers used five supported rules across checked repositories and reviewed imports. Live benefit remains open. |
| Transfer across different agent implementations | NOT EVALUATED | No live producer/consumer pair. The same scripted reader consumed every channel. |
| Improved outcomes relative to static guidance | UNSUPPORTED | Scoped retrieval lost five paired tasks to lifecycle static with no wins. |
| Reduced context overhead | PARTIALLY SUPPORTED | Fewer serialized guidance bytes, partly from misses. Tokens, full prompts and net time savings were not established. |
| Preserved authority boundaries | PARTIALLY SUPPORTED | No scoped activations on 36 controls. Native host approval behavior, adversarial resistance and production enforcement were outside these trials. |

The evidence supports offering scoped retrieval as an option for
reviewed local workflows. It does not justify replacing maintained
repository guidance or promising better live-agent outcomes. A subsequent
comparison needs outside project owners, an independently sealed corpus
and authorized, repeated model trials. Keep the present results fixed
as diagnostic evidence for any tuning of incomplete-task behavior.

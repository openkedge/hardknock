# Learning episodes

A learning episode connects a bounded sequence of Bridge attempts to the
Experiences that recorded them. It answers two separate questions. What changed
between checks? Does repeating the change from a clean starting point support
the explanation?

## Observe and inspect

Use a disposable, trusted Git checkout with two tracked files, for example
`spec/model.in` and `sdk/client.py`, both containing `old`. Configure the
independent evaluator in the private home, using the canonical checkout path.

```toml
[bridge.evaluators]
"/absolute/path/to/checkout" = ["grep -qx new spec/model.in && cmp spec/model.in sdk/client.py"]
```

For this private configuration, use a stable task. Report the actions
and close each attempt with a distinct `RunCompleted`. Let recording finish
before changing the workspace again.

| Attempt | Observed sequence | Local check |
| --- | --- | --- |
| First | Read the output, then `echo new > sdk/client.py` | Fails because the input still contains `old` |
| Next | Inspect the input, then `echo new > spec/model.in` and `cp spec/model.in sdk/client.py` | Passes with matching tracked files |

The second checkpoint links the two attempts. The adapter can report either
success or failure. Only the configured evaluator supplies verification.
A host without explicit or [native checkpoints](#native-checkpoints)
cannot establish both observations. A test command in an action log alone
cannot create a checkpoint.

```sh
hardknock episodes list
hardknock --json episodes candidates
hardknock --json episodes explain "$episode_id"
hardknock lessons explain "$lesson_id"
```

Inspect the lesson, both scripts and the evaluator before explicitly requesting
`hardknock experiment run --lesson "$lesson_id"`. The existing paired
experiment reconstructs the direct write and the ordered edit and copy in
separate Realities from the same Git snapshot. Worktrees share the host
filesystem and network. Run only trusted checks and commands. The controlled
environment can differ from the adapter's inherited environment. No discovery
step executes captured commands, approves effects or commits external changes.

## Read the evidence

| Classification | Meaning |
| --- | --- |
| `observed` | An attempt was recorded. A failure can await a correction. A missing check leaves success unknown. |
| `candidate` | Independent checks and comparable observations support testing a specific explanation. A file-write event without a reconstruction recipe remains inspectable with `no_replay_recipe`. |
| `replay_supported` | The linked lesson has supporting controlled trial evidence. The original attempt failed and the alternative passed under the same criteria. |
| `contradicted` | The controlled baseline passed and the alternative failed. The observation remains available. |
| `inconclusive` | Attribution was unsafe or replay failed to distinguish the arms. Inspect the reason and original Experiences. |

The episode ID derives from the session and terminal Experience. The report
shows session and task digests, Experience references, the starting tree,
state and criteria digests, action order, policy restrictions, reported
outcomes, verification and the linked lesson. Raw commands, repository paths,
check output and host identities stay out of this projection. List views scan
the latest 128 matching records. The existing singular `episode` command
continues to handle development windows.

## Boundaries and abstentions

* A segment begins at a clean, versioned repository root. It can span at most
  eight checkpoints including the passing attempt. Contiguous repeated
  failures must describe the same change and state. A pass ends the segment.
  To begin independent work in the same session, return to a clean checkout
  and request fresh context before the next action.
* An attempt accepts at most 32 actions and eight changed tracked files of
  at most 1 MiB each. Component-wise file opens reject symlinks and nonregular
  files. Staging, new files, deletions, unrelated writes, inconsistent output
  bytes and visible mutations by the evaluator prevent attribution.
* A generated-file sequence must show the same simple write redirected to
  the source, followed by a copy to the original output. The resulting bytes
  must match the failed edit. Paths need no naming convention. Native writes
  without a script cannot supply executable patches. The existing Make and
  pnpm detectors also accept normalized command pairs around observations
  when no unexplained tracked changes occur.
* Missing results, unknown operations, external effects, blocked or
  approval-dependent actions, interrupted runs, redacted criteria, changed
  task or environment, simultaneous proposals and overlapping recorded work
  cause abstention. Identical actions and state with opposite outcomes are
  treated as transient. Agent identities describe reporting sessions only.
  The protocol cannot reliably identify a human behind an edit or infer
  nested delegation. Separate sessions never merge into one episode.
* Snapshots cover visible Git changes, selected markers and recorded runtime
  facts. Ignored files, external state, races between samples and invisible
  writers can confound an attempt. Replay can expose those differences.
  A completed observation does not prove causation in a different environment.

## Storage and recovery

Schema 32 adds immutable episode rows. Schema 33 adds private local bindings. The existing
upgrade path backs up older populated homes. Old Experiences remain unchanged
and receive no speculative backfill. Older action records deserialize without
proposal metadata and cannot establish a missing boundary. The run, Experience,
episode and any hypothesis and candidate commit in one SQLite transaction.
Duplicate completion events reuse the run. Recovery keeps interrupted work
without a committed Experience out of discovery. Later classifications follow
the linked lesson and its trials without changing the episode row.

See [structural retrieval](structural-retrieval.md) for fresh sessions and
reviewed checkout mappings.

## Native checkpoints

With digest approval, the last listed check doubles as an exact root-level
command trigger. An independently evaluated checkpoint can follow work
without Stop or an extra prompt. The approved list runs again, so choose
fast, repeatable checks. An identical final boundary reuses the last run.
The private session persists observation state across Bridge restarts.
Duplicate completions do not spend another checkpoint. Nested writers,
overlap, unmatched completions, interruptions, changed HEAD, unrelated
visible edits, inconsistent check outcomes or stale approval preclude
reliable attribution. Start a fresh clean session after a gap.

For Claude Write and whole-file Edit, compare content digests against
tracked files. A reproducible copy hypothesis requires a unique, previously
read, unchanged committed input matching the result. The hypothesis is a
reconstruction. It does not identify the writer. Partial patches and
unknown human edits cannot establish that provenance. Native checkpoints
omit workspace patches. Existing private command and evaluator records may
still contain sensitive data. Keep the private home outside Git.

Build and package-manager pairs use the existing narrow command vocabulary.
Ignored products can affect checks, and Git snapshots cannot identify
invisible edits or every concurrent writer. No replay runs without explicit
review. The package fixture does not qualify networked installations.

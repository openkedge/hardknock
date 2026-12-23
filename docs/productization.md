# Developer learning plan

This sequence tracks product readiness separately from the research milestones.
M9 through M13 build on 9079dc2. M14 builds on d7c7649. Preserve the Rust ledger,
paired trials, activation controls and effect lifecycle. Keep private data
in HARDKNOCK_HOME.

| Priority | Step | Acceptance test |
| --- | --- | --- |
| P0 | M0 • build reliability | Check signed and unsigned stat fields, interrupted installer recovery, and repeated Claude install/removal. Require both CI platforms, MSRV, package install, and strict lint before tagging. |
| P0 | M1 • first run | Run an offline demo from an installed binary outside a checkout. Verify the packaged commands and release evidence before publishing signed binaries. |
| P0 | M2 • correction discovery | Match a failed and a corrected action with independent checks in the same scope. Store candidates with provenance. Require controlled replay for support. Abstain on ambiguous input. |
| P0 | M3 • fresh sessions | Retrieve a supported lesson for the relevant action or target through CLI and Bridge. Suppress unrelated actions, paths, and repositories. |
| P0 | M4 • host qualification | Exercise both directions of Claude Code and Codex transfer on disposable projects. Record versions, traces, check results and negative controls. Keep live compatibility pending until those runs pass. |
| P1 | M5 • team review | Preview the portable projection, bind consent to its exact revision, exclude private evidence and inactive lessons, and verify a Git diff before sharing. |
| P1 | M6 • KedgeSpec | Validate advisory tenets against the local authoring schema. Require an explicit fact binding in the receiving policy. |
| P1 | M7 • KedgeFlow | Validate a frozen handoff against the receiving protocol. Require independent signing, admission, issuance, dispatch and reconciliation before claiming protected execution. Never convert local authorization into a remote grant. |
| P1 | M8 • transfer | Compare a fresh consumer with a stateless run and an unrelated negative control, then repeat with real hosts. Report failures and false positives as well as successes. |
| P0 | M9 • learning episodes | Segment independently checked Bridge attempts, inspect abstentions and compare replay arms in three repository layouts. |
| P0 | M10 • structural retrieval | Require explicit checkout review, bounded advice and zero hard-scope activations on the local negative controls. |
| P0 | M11 • quiet learning | Connect a managed host, approve trusted verification, consolidate review items and reverse setup without losing evidence. |
| P0 | M12 • team learning | Review a portable advisory across two private homes and clones. Require explicit approval, local facts, scoped delivery and revocation. |
| P0 | M13 • empirical evaluation | Compare four arms on separate development and held-out tasks. Report measured outcomes, scope misses, costs and live qualification status. |
| P0 | M14 • action-aware retrieval | Verify copy relationships across layouts, resolve scoped operations consistently and compare action-aware and task-only delivery on positive and negative controls. |

Release gates use the [existing runbook](release-candidate-runbook.md) and
[production validation](production-validation.md). Passing a local fixture
does not qualify a live host, confer execution authority, or publish a release.

## Implementation checkpoint

- **M0 and M1.** The installer test keeps the original inode allocated.
  The setup fixture covers both a missing host and a detected executable.
  Timestamp checks accept signed and unsigned platform fields and reject
  invalid values. The package CI job runs the installed demo. Hosted Linux,
  minimum-version and pinned-toolchain results are still required. Publication
  requires a signed release tag and the existing protected workflow.
- **M2 and M3.** [Checked corrections](learning-quickstart.md) are available
  in opted-in scripts and single-action Bridge runs. Discovery never replays
  a native action on its own. Add more detectors only after measuring
  false matches and abstentions in ordinary projects.
- **M4.** Local Codex CLI 0.173.0 passed core schema and initialization checks.
  Its live smoke requested approval and was recorded as interrupted. Claude
  Code was unavailable. Neither result qualifies live cross-host transfer.
  The Bridge integration suite covers simulated transfer in both directions.
- **M5 and M6.** Team export is a reviewed advisory for Git. KedgeSpec export
  produces a v0.8 document for validation and explicit fact binding. Automatic
  import of repository-supplied commands is outside this workflow.
- **M7.** The [offline handoff](kedgeflow.md) maps a prepared effect to a
  v0.9 proposal payload. Protected execution and external receipt verification
  still require an independent receiving service.
- **M8.** `hardknock benchmark transfer` compares one task per simulated arm.
  Capture results with `--json`. Track repeat failure, unrelated-file matches
  and cross-repository matches separately. This case tests the mechanism.
  It cannot estimate how often agents improve in real repositories.
- **M9.** [Learning episodes](learning-episodes.md) link recorded checkpoints,
  typed observations and optional controlled reconstruction. Three tracked
  copy workflows passed locally. M15 adds native boundaries for eligible sessions.
  Arbitrary patches, unobserved writers and human or nested actor attribution
  remain unqualified.
- **M10.** [Structural retrieval](structural-retrieval.md) applies the same
  required evidence and conflict checks in CLI and Bridge retrieval. The
  labeled suite covers 29 cases with zero hard-scope violations. Explicit
  local bindings cover reviewed clones, worktrees and byte-preserving
  renames. General generators, live cross-agent benefit and automatic team
  import remain unqualified.
- **M11.** [Quiet learning](quiet-learning.md) adds private modes, check
  approvals, grouped review and trial previews. A temporary home and
  simulated Claude executable exercise the two-command connection path.
  Host compatibility and comparative live qualification remain separate work.
- **M12.** [Team learning](team-learning.md) separates a reviewed Git
  document from checkout-specific trust. The offline test covers an
  independently replayed correction, Bridge delivery, negative controls,
  changed revisions, contradiction and withdrawal. Reported observations
  cannot promote another checkout's evidence.
- **M13.** The [paired transfer evaluation](experience-transfer-evaluation.md)
  records 36 scenarios and four simulated arms. On held-out tasks the
  scoped reader beat stateless recall and trailed both informed baselines.
  Cross-host model qualification remains open.
- **M14.** [Action-aware retrieval](action-aware-retrieval.md) recovered
  three completions on the previously examined M13 held-out cases (16/18).
  The new structural corpus scored 14/18. Action-aware retrieval had zero
  hard-scope violations across all 54 cases. Task-only retrieval had six.
  These are offline diagnostic runs. Arbitrary generators, unobserved
  operations and live-agent benefit remain unqualified.

- **M15.** [Native checkpoints](learning-episodes.md#native-checkpoints)
  add intermediate attempts to the two managed adapters with digest-approved
  checks. See [qualification](compatibility-matrix.md#native-learning-qualification-m15)
  and [onboarding measurements](quiet-learning.md#fixture-measurements).
- **M16.** [Counterfactual learning](counterfactual-learning.md) compares
  six retention strategies in 12 controlled sequences. Revalidation and
  context invalidation each completed 11 tasks. These observations are
  isolated from ordinary learning and confer no execution authority.
- **M17.** The [frozen comparison](independent-evaluation.md) recorded
  38/66 scoped completions and 43/66 with lifecycle-aware static guidance.
  Independent authorship and live model qualification remain open.

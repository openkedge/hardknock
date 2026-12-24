# Hardknock

**Stop AI agents from repeating the same mistakes.**

An agent edits a generated client. The next build erases the change.
Hardknock records the failed check, tests the correction and gives a fresh
session advice when the same work comes up again.

| In the offline demo | What happens |
| --- | --- |
| First attempt | Editing `generated/client.py` fails after regeneration. |
| Verified correction | Editing `templates/client.j2` passes. Replaying both attempts from the same commit confirms the difference. |
| Fresh session | A scripted consumer gets the template hint and passes the check. Asking about `other.py` returns no advice. |

Keep lasting rules in **AGENTS.md**. Hardknock adds evidence about what
worked, where it applies and when the advice should stop. A lesson can
never override mandatory rules or grant permission to act.

<p align="center">
  <img src="hardknock-murph.png" alt="Murph, the Hardknock axolotl, holding a wrench and an experiment checklist" width="200">
</p>

## Try it

Use a trusted checkout of this pre-release source on macOS or glibc Linux.
You need Git, Rust and Cargo (Rust 1.89 minimum), and a C compiler.
The checkout pins a toolchain. The first build may download it and
dependencies. With both cached, add `--offline` to the build command.

```sh
preview="$HOME/.local/share/hardknock-preview"
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --bins --target-dir "$preview"
export PATH="$preview/debug:$PATH"
hardknock demo
```

Keep this dedicated build directory while connected. Repeat the PATH
export with the same preview path in new shells. The demo itself runs
offline in a disposable project without an agent, account or API key.
Look for a failed baseline, a supported correction and a successful consumer.
[Run seven local examples](docs/showcase.md) to see team transfer, stale
advice and recovery after a lost response.

## Connect your agent

In a trusted, clean Git project with at least one commit and your agent
installed, choose one setup. Add `--dry-run` to `connect` to preview changes.
The default manages a user service. Add `--mode ci` for an on-demand Bridge.

**Claude Code** uses managed hooks.

```sh
hardknock init
hardknock connect --agent claude
hardknock status
```

**Codex** uses its App Server through the Hardknock runner.

```sh
hardknock init
hardknock connect --agent codex
hardknock status
```

Launch a Codex task with `hardknock integrate codex run 'TASK'`. Other
Codex sessions run independently. Use `hardknock connections` to check
configuration. Setup can report degraded health even after installing
files. Inspect `hardknock doctor --strict` before relying on the integration.

Review the checks suggested by `init`. For example, preview a Rust check
with `hardknock learning verify --check 'cargo test'` and follow the
[approval steps](docs/quiet-learning.md). An agent's success report alone
cannot verify a correction. Inspect `hardknock learning inbox` and review
the [paired experiment](docs/learning-quickstart.md) before approving replay.

## Privacy and control

- The ledger and artifacts live outside the checkout in `~/.hardknock`
  by default. Treat them as sensitive. The selected host can receive
  advice. Review exactly what you export for [team sharing](docs/team-learning.md).
  Each recipient approves imports separately.
- Worktrees share host files, credentials and network access. Run trusted
  checks only. [Managed effects](docs/effects.md) require explicit commit.
  Hardknock cannot intercept arbitrary external calls.
- Pause correction learning with `hardknock learning mode off`. To update,
  repeat the build from reviewed source, then run `hardknock upgrade` with
  the same agent and mode. To remove, run `hardknock disconnect` before
  removing the dedicated build directory and PATH entry. This keeps the
  ledger and backups. See [source build diagnostics](docs/showcase.md#source-build-diagnostics).

## How much does it help?

In [66 scripted tasks](docs/independent-evaluation.md), scoped advice
completed **38**, compared with **18** without guidance and **43** with a
static guide kept current from the same lessons. Scoped advice used 450
fewer bytes in total, partly because it missed five useful recommendations.
The implementer wrote the six synthetic projects and guides. Live-agent
improvement and independent replication remain unverified.

The [historical benchmark](docs/experience-transfer-evaluation.md) recorded
13 of 18 successes with Hardknock, 7 without guidance and 17 with a curated
guide. The [action-aware rerun](docs/action-aware-retrieval.md) reached
16 on those same tasks. These are regression examples.

## What it covers

Hardknock is one modular Rust crate with SQLite metadata, local artifacts, Git worktree Realities, and an authenticated local Bridge. The following guides cover local workflows.

| Area | What it does | Start here |
| --- | --- | --- |
| Experience and experiments | Capture evaluated runs, compare alternatives, retrieve scoped Lessons, and test transfer | [Experience model](docs/experience-model.md) · [Experiments](docs/experiments.md) |
| Resilience and learning | Run controlled chaos and recovery trials; plan bounded curricula and experience budgets | [Chaos](docs/chaos.md) · [Curriculum](docs/curriculum.md) · [Economics](docs/experience-economics.md) |
| Runtime decisions | Use evidence for advice, abstention, prevention, and inspectable decisions | [Runtime control](docs/runtime-control.md) · [Predictive experience](docs/predictive-experience.md) |
| Execution and effects | Declare capabilities, run portable tools, stage supported external effects, and require explicit commit | [Execution boundary](docs/execution-boundary.md) · [Effects](docs/effects.md) |
| Shared knowledge | Integrate agents, federate signed evidence, resolve scoped knowledge, and coordinate bounded teams | [Integrations](docs/integrations.md) · [Federation](docs/federation.md) · [Knowledge resolution](docs/knowledge-resolution.md) · [Team governance](docs/team-governance.md) |

The [documentation index](docs/README.md) groups the full guides, design details, benchmarks, and implementation reports. The [architecture](docs/architecture.md) explains component boundaries. The [roadmap](docs/roadmap.md) describes the longer direction.

## Preview limits

The source preview is for trusted local projects. Claude Code, Codex,
Hermes and OpenClaw have fixture coverage. Live acceptance and public
binary qualification are pending. See [preview readiness](docs/release-readiness.md), [integration setup](docs/integrations.md),
[compatibility and MCP](docs/compatibility-matrix.md), [operations](docs/operations.md)
and [release verification](docs/release-verification.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for a working detector, tests and
contribution guidance. Hardknock is licensed under [Apache-2.0](LICENSE).
See [NOTICE](NOTICE).

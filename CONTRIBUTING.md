# Contributing

Hardknock is a pre-release Rust CLI for evidence-backed agent experience. The
V0.22 checkpoint is being hardened for a scoped 1.0 release; live cross-agent
acceptance is still pending. Start with the
[documentation index](docs/README.md), [architecture](docs/architecture.md),
and [production progress](docs/production-progress.md) before extending the
interfaces.

## Development

Use Linux or macOS, Git, a C compiler for bundled SQLite, and Rust 1.89 or
newer. `rust-toolchain.toml` pins the release toolchain and its rustfmt and
Clippy components; `Cargo.lock` pins dependencies.

```bash
cargo build --locked
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
```

For a quick end-to-end check that the CLI works, run `scripts/demo.sh`.

While iterating, run only the targets you touched — for example
`cargo test --test experiment_bridge` or `cargo test reconciliation`. Before
submitting, run the full suite the way CI does, single-threaded:

```bash
cargo test --locked --all-targets --all-features -- --test-threads=1
```

The suite is authoritative single-threaded: tests exercise real processes,
sockets, and worktrees, so parallel runs can contend for shared resources.

Tests create temporary Git repositories and private data directories. They exercise real processes, SQLite, worktrees, process failure, deadlines, and signal cleanup. Native adapter tests also require Python 3.11+ and Node.js 20+. They do not require an LLM, paid API, external database, npm, pnpm, or an installed external agent. Dependency downloads are needed for the first Cargo build; the tests themselves are offline.

## Your first detector

Run the [compiled example](examples/correction_detector.rs) in this checkout.

```sh
cargo run --locked --example correction_detector
cargo test --locked --example correction_detector
cargo test --locked --test corrections -- --test-threads=1
```

`PreviewBuild` implements `CorrectionDetector::detect`. Given a Makefile,
it recognizes exactly the change from `make preview` to `make build` and
returns the existing `BuildSystem` candidate. It abstains for a missing
marker, an unrelated target, an unchanged command or a compound script.
It never runs the strings. The example is deliberately unregistered.

For a production change, start in [correction.rs](src/reflection/correction.rs).
Add a statically compiled detector to the list in `discover`. Keep the
same-state, goal, environment and evaluator checks and abstain on ambiguity.
Test the discovery path in [corrections.rs](tests/corrections.rs). Require
review and supporting replay before delivery. Check that action parsing and
retrieval recognize the exact proposal, keep other targets silent, and
retest after a marker changes. A new category needs its own applicability
and portability review. Never load detectors from checkout scripts.

## Other contributions

- **Structural relationships.** Implement `RelationshipProvider::observe`
  alongside [DirectCopy](src/relationship.rs). Return the observed source,
  output, snapshot and evidence. Inspect bounded data without executing
  project generators. Test a changed endpoint, a symlink and a different
  clone against the [qualification rules](docs/structural-retrieval.md).
- **Evaluation scenarios.** Start with a new development fixture outside
  the frozen corpora. Include its license and origin, a clean starting
  snapshot, failing and corrected actions, a task-independent check of the
  result and an unrelated proposal. Record the underlying lesson and project
  family for pairing. Freeze new evaluation labels and hashes before runs.
  Keep [M13](docs/experience-transfer-evaluation.md) and
  [M17](docs/qualification-protocol.md) intact. Run
  `python3 scripts/qualification/test_protocol.py` to check the protocol.
- **Framework adapters.** Follow the [integration contract](docs/integrations.md)
  and the [built-in adapters](integrations/). Map host events to bounded
  Bridge requests with explicit session IDs. Document supported versions,
  permissions and uninstall behavior. Test malformed input, missing approval,
  timeout and disconnect with a fake host. Run
  `sh scripts/test_integration_conformance.sh` and `cargo test --locked --test integrations -- --test-threads=1`.
  Record live compatibility only from separately authorized runs.
- **Sanitized examples.** Use synthetic inputs. Inspect
  `hardknock lessons team review "$id"` before a [digest-bound export](docs/team-learning.md).
  Check the diff for paths, prompts, identifiers and secrets. Share only
  the reviewed portable document. Keep private ledgers, transcripts and
  raw checks local. Test independent recipient approval and rejection of
  a modified document in `tests/team_review.rs`.
- **Negative controls.** Pair each success with a nearby case that must
  abstain. For example, keep the task and repository identical and replace
  `make` with `make lint`. Assert zero matches and no side effects. Also
  exercise a retired lesson and a mandatory denial. A passing task alone
  cannot detect inappropriate advice.

## Changes and evidence

Keep changes small and scoped to a milestone. Preserve the distinction between Reality, execution, Experience, and Lesson. Add tests for behavioral changes, especially failure and cleanup paths. Never turn a process exit code into a task-success assertion without an evaluator.

Add new migrations instead of editing an already released schema. Keep stdout machine readable in JSON mode, and keep internal logs on stderr. Do not log inherited environment variables or add production credentials to fixtures. Document any new execution authority or isolation limitation.

Before proposing a learning feature, specify the control, expected observation, scope, and evidence that would contradict the hypothesis. Do not add a vector store or distributed service to solve a problem deterministic local code can address.

## License

Hardknock is licensed under the [Apache License, Version 2.0](LICENSE). Contributions are covered by its contribution terms in Section 5.

Use `SPDX-License-Identifier: Apache-2.0` in the appropriate comment syntax for new original source files. Preserve the existing licenses and attribution notices of third-party material.

[NOTICE](NOTICE) currently identifies the project and its license; it is not a complete dependency attribution inventory. Before distributing releases, review included third-party components and preserve their required license texts and notices. Update NOTICE with applicable attribution notices as needed; do not use it to add license terms.

# M18 developer preview readiness

**CONDITIONAL GO for a local source preview. NO-GO for public binaries.**
Limit the preview to developers running trusted projects and offline
fixtures who can review commands and tolerate degraded strict health.
The demo works without a model or service. Native host acceptance and
production operation remain open. Keep mandatory instructions in place.

## What was assessed

- Source commit `845b3dc61ad33c02259ed3ace58c12bc2bbddb7c`,
  Git tree `92cfb920d8d41e50d1abd266a10915ed3216b7b3`, package
  `0.22.0-dev.1`, Cargo registry publication disabled. The evidence
  write-up follows the tested source in a separate documentation commit.
- Local session on 23–24 December 2026 UTC, macOS 26.5.2 on Apple silicon,
  Git 2.50.1, Python 3.13, Node 25.2.1. The available Rust and Cargo were
  1.98.0. The release pin remains 1.98.1 and the minimum remains 1.89.
- **CI for this source is unknown.** The GitHub push workflow for the
  older [tracking revision](https://github.com/openkedge/hardknock/commit/d7c764904ef6abdbbe52d5057fe152cd3e80d410)
  completed successfully. The local changes have no hosted results.
  No push, tag, upload, release or environment change was made.

| Declared release target | Required hosted runner | M18 local coverage |
| --- | --- | --- |
| `aarch64-apple-darwin` | `macos-15` | Same architecture, different OS version, source only |
| `x86_64-apple-darwin` | `macos-15-intel` | None |
| `x86_64-unknown-linux-gnu` | `ubuntu-24.04` | None |
| `aarch64-unknown-linux-gnu` | `ubuntu-24.04-arm` | None |

Support is scoped to a single local user or dedicated CI on macOS and
glibc Linux. Windows and other target combinations are outside this scope.

## Installation and demo evidence

From a Git archive of the source above, use the [README](../README.md#try-it)
commands with `--offline`, an empty HOME, a fresh dedicated target directory
and an existing Cargo registry cache. Use a direct toolchain on PATH when
reproducing the local compiler deviation. Run the demo outside the checkout,
then run [both checks](showcase.md) from the source directory.

| Measurement | Wall time |
| --- | ---: |
| Locked offline development build of both binaries | 72.653 s |
| Installed CLI demo | 9.839 s |
| Build through demo, including launch overhead | **82.493 s** |
| Seven-example showcase, including its own demo | 5.241 s |

The repeat build succeeded. The temporary preview directory was removed
after disconnection. The earlier run at `8395d9e` took 79.283 seconds
through the demo. Only the Bridge soak harness and its tests changed
between these measurements.

These are single machine timings with other tests in progress. The Apple
linker reported a temporary-directory fallback to `/tmp` in the isolated
environment. Provisioning, checkout, downloads, permission review, reading
time and live agent setup are excluded. The five-minute objective was met
for this cached setup. The 30-second comprehension goal needs user testing.

The demo verified a failed generated-file edit, a passing template edit,
paired replay, fresh consumer success and zero unrelated matches. The
showcase also verified the Make correction, a reviewed Git import across
two private homes, abstention on lint, retirement after contrary evidence
and recovery of a mock receipt after response loss with one mutation.
The consumers and approvals are scripted. These examples are development
fixtures and add no benchmark observations.

### Installation boundaries

1. **Checkout build.** Both host fixtures used disposable homes with inert
   executables. Workstation connection was previewed only. On-demand
   `connect` and same-version `upgrade` wrote the expected configuration
   and returned **1**. Strict health warned about source integrity and an
   inactive Bridge. Optional configuration was absent and the Claude
   fixture also lacked live compatibility. `status` succeeded, the upgrade
   created a pre-upgrade recovery point, and disconnect removed managed
   setup while retaining the database and leaving Git clean.
2. **Cargo install.** The optimized installation contained exactly
   `hardknock` and `hk-effect`. Versions, demo, showcase, forced reinstall
   and Cargo removal were checked. A Cargo prefix under `bin/` triggers
   the managed-layout guard without supplying an installer manifest.
   Both fixtures therefore returned **2** on connection and upgrade.
   This blocks strict readiness even when adapter files exist. The
   [negative control](../scripts/test_preview.py) requires this failure.
   Never create a substitute manifest. The README uses a dedicated build
   directory for development.
3. **Binary bootstrap.** Local installer fixtures covered integrity errors,
   version collisions, upgrades, rollback, interrupted transactions, locks
   and profile preservation. They do not establish a working public
   download, native service lifecycle or upgrade between published versions.

## First-use review

These are workflow observations. No participant study was conducted.

| Developer | Expected friction | Observed in this review |
| --- | --- | --- |
| Claude Code | Reviewing hook changes and trusting a project check | The hook fixture reported `adapter installed`. Init, on-demand connect and status took 853 ms, upgrade 664 ms and disconnect 242 ms. No real Claude executable. |
| Codex | Starting tasks through the managed runner and checking approval support | The fixture reported `runner configured`. Init, on-demand connect and status took 788 ms, upgrade 557 ms and disconnect 201 ms. A separate model-free check of Codex 0.173.0 disconnected with a nonexistent Codex home. With an empty private directory it passed initialization and core schema checks. Approval schema verification was false. |
| Open-source maintainer | Keeping shared guidance current and reviewing exports | Export review, approved import and independent use passed. The recipient had no private match. Human review time is unknown. |
| SRE | Interpreting a nonzero setup result and investigating an unknown effect | Both strict outcomes above reproduced. The local mock recovered without retry. The short Bridge restart probe passed with incomplete container coverage. |
| Enterprise platform engineer | Requiring a trusted distribution, controlled execution and auditable approvals | Strict health rejected the missing release manifest. No hosted control review, container checks or enterprise deployment occurred. |

Claude Code, Codex and generic MCP still require live acceptance.
Hermes and OpenClaw remain previews. No live producer/consumer pair was
qualified. See the [compatibility matrix](compatibility-matrix.md).

The timing sums include only the three named CLI operations. They exclude
preview, connection inspection, review and login.

## Evidence for developer claims

In the [frozen M17 comparison](independent-evaluation.md), completions
were 38/66 for scoped advice, 18/66 for stateless and 43/66 for static
guidance maintained from the same verified lessons. Scoped and
maintained static guidance each had zero activations on 36 negative
controls. Scoped advice
delivered 900 versus 1,350 bytes and missed five useful recommendations.
The synthetic projects and guides shared an author. There were only two
underlying action families. These results support a local demonstration
and leave live improvement and superiority over maintained guidance open.
The [original M13 results](experience-transfer-evaluation.md) remain
historical regression evidence.

## Local gates

| Gate | Outcome and limits |
| --- | --- |
| Formatting, all-target and all-feature check, Clippy and rustdoc with warnings denied, doc tests | Passed locally with 1.98.0. The detector example ran and its two tests passed. |
| All features and targets, one test thread | Rerun at the assessed commit passed 761, failed 0 and ignored 6 opt-in tests. The first pass had 760 successes and one timeout in `manager_descendants_cannot_hold_capture_pipes_open`. Five isolated retries passed. No timeout or assertion was relaxed. Two consecutive clean candidate passes remain outstanding. |
| Default-feature integration manifest, setup, storage, Bridge capacity, integrations and security | 74 passed, 2 opt-in tests ignored. These overlap the full suite. |
| Package and install | Locked offline package verification passed with 770 files. Default install excluded the test adapter. |
| Installer recovery and integrity | 79/79 with `/bin/sh` and 79/79 with `/bin/dash` on this Mac. These repeat the same cases. |
| Python checks | Release metadata (2), packaging (6), fail-closed evidence verification, service templates (7), qualification evidence (3), protocol (4), frozen digest verification and Bridge harness (24) passed. |
| Real CLI Bridge smoke | Five seconds. Restart, ended-session identity, completed run and seven inventory probes checked. Container resources unavailable. Docker and Podman were absent. |
| External gates | Pinned Rust, MSRV, cargo-deny, RustSec, hosted CI, protected publication and external acceptance remain outstanding. |

The first real Bridge probe found a harness assumption that completed
sessions remain listed. The Bridge evicts them. The harness now requires
an idle runtime and inspects the same persisted session by ID before and
after restart. Tests reject a different ID and loss of the end marker.
A short smoke run provides no 24-hour soak evidence.

Reproduce the [repository gates](production-validation.md#reproducible-repository-gates)
and the [package job](../.github/workflows/ci.yml) on the candidate.
The additional local checks used these commands with cached dependencies.

```sh
cargo test --offline --locked --all-features --doc
cargo test --offline --locked --example correction_detector
python3 scripts/test_qualification_evidence.py
python3 scripts/qualification/test_protocol.py
./scripts/benchmark-qualification.sh verify
python3 scripts/bridge_soak.py target/release/hardknock --duration-seconds 5 --poll-interval-seconds 0.1
```

## Remaining release actions

The audit covered [CI](../.github/workflows/ci.yml), the protected
[release workflow](../.github/workflows/release.yml), [bootstrap](../scripts/install.sh),
[canonical verification](release-verification.md), [runbook](release-candidate-runbook.md)
and [validation contract](production-validation.md). The three operator
code blocks moved intact from the README. No new distribution channel
was introduced. The protected workflow and dependency policy are unchanged.

**Before a first binary candidate**

1. Resolve local deviations, obtain review and green hosted checks for
   the actual source, including MSRV, pinned Rust, cargo-deny licenses,
   bans and sources, and RustSec. Freeze a clean stable-form `X.Y.Z`
   package, lockfile, notices, compatibility contracts and support policy.
   The local checkpoint and development version do not qualify.
2. An authorized operator and independent reviewer must verify immutable
   releases, enforced default-branch review and deletion/force-push
   protection, no-bypass tag rulesets, and separate candidate and stable
   environments with disjoint direct-user reviewers, self-review prevention,
   exact branch policies and separate control and publication credentials.
3. With separate authorization, sign and verify an annotated `vX.Y.Z-rc.N`
   tag at the protected default-branch tip. Dispatch the trusted workflow
   with that exact promotion commit. Require both serial passes on each OS,
   byte-identical rebuilds, installer jobs, archives, SHA-256 checks,
   CycloneDX SBOM, license inventory, provenance and publication attestations.
   Verify immutable assets and signed source bindings with the documented
   GitHub CLI 2.97.0+ procedure. A tag push alone cannot publish.

**Before stable promotion**

Verify fresh installs without Rust on all four hosted targets. Collect
native launchd and systemd user lifecycle, recovery, upgrade, rollback,
restore and removal receipts. Require live integration acceptance, rootless
Docker and Podman checks and an uninterrupted 24-hour release-binary soak
on each OS. Record redacted, hash-bound evidence and independent review
within the runbook time windows. Only the template exists locally.
Verify the record and promote exactly the immutable candidate bytes through
the protected stable workflow after authorization. Any source or contract
change requires a new candidate.

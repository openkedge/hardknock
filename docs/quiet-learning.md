# Quiet learning

Hardknock can record an agent's work through the local Bridge and offer
checked corrections in later sessions. The user chooses which project
checks may execute and whether to test a candidate. No service account or
hosted model is required for the offline demo.

## First run

Install from a source checkout with `cargo install --locked --path .`.
Ensure the installation directory is on PATH. On a trusted machine with
your agent installed, change to a clean Git project with a commit.

```sh
hardknock init
hardknock connect --agent claude
```

For Codex use `hardknock connect --agent codex` instead of the second
command. The default workstation setup manages a user service. Add
`--mode ci` to keep the Bridge on demand, or `--dry-run` to preview the
managed changes. Claude uses hooks. Codex integration applies to work
launched through `hardknock integrate codex run 'TASK'`. Restart the
host or request fresh context when changing learning settings.

The default private directory is `~/.hardknock`. Use `--home` or
`HARDKNOCK_HOME` only to select a different private directory. Keep it
outside the project. Schema 34 adds private learning settings, verifier
approvals and review preferences. Upgrades preserve the ledger and use
the existing migration backup mechanism.

| Stage | Previous journey | Current journey |
| --- | --- | --- |
| Initialize | Open the ledger and interpret raw counts | Rerun `init` safely to see markers, available hosts, review counts and verification status |
| Connect | Use managed setup and inspect a detailed JSON receipt | Use the existing `connect` alias and a concise receipt. Use `--json` for details |
| Verify | Find the canonical path and edit the private evaluator table | Preview a check, inspect it and approve its digest once per trusted configuration |
| Find useful work | Search the complete lesson history | Open a grouped inbox and defer recurring patterns |
| Compare | Inspect scripts individually and run the experiment | Inspect the paired plan and bind execution to its digest |
| Diagnose or remove | Inspect individual adapters and setup metadata | Use `connections`, `doctor --strict`, `repair` and `disconnect` |

The local onboarding test uses two commands after installation to initialize
and connect a simulated Claude executable in on-demand mode. An independent
check adds one approval command if `init` already displays the sole preview,
or two commands for a custom preview and approval. With an eligible correction
already observed, the reviewed path to a supported lesson adds three more,
inbox, plan and approved run. A fresh session can then retrieve the lesson
without a search command. These counts exclude the agent's own work and
assume successful verification. They measure the fixture workflow only.

## Approve verification

Initialization reads known markers and suggests possible commands. It never
runs a suggested check. A repository's own configuration cannot enable a
Bridge evaluator. Inspect any scripts and project code the proposed check
will run. For example, in a Rust project use the following commands.

```sh
hardknock learning verify --check 'cargo test'
# Review the printed plan and supply its approval_digest.
hardknock learning verify --check 'cargo test' --approve "$digest"
```

Use repeated `--check` options in the same order for multiple checks.
Approval covers the canonical project root, HEAD, named project markers and
lockfiles, check text and order, shell digest and evaluator timeout.
Plan v2 also binds the search path, resolved simple command executables,
direct local programs and simple interpreter script arguments. Older
approvals require review. Shell pipelines, indirect scripts and transitive
dependencies are outside this fingerprint. Review the complete invocation. The
Bridge checks those facts before verification. An unavailable or changed
fact leaves the outcome unknown. Inspect with `hardknock init` on a clean
checkout and review again when appropriate. Withdraw consent from the
project root with `hardknock learning revoke`. Existing private
`[bridge.evaluators]` entries remain a separate, explicit administrator
configuration. Remove a legacy entry from the private file before using
digest-based approval for that project.

**Trust boundary.** Approved checks run in the live checkout with inherited
host access, including potentially modified source files, tools and
dependencies. Marker checks cannot establish the safety of all transitive
inputs. Only approve checks in a workspace you trust. Changes to ordinary
working files do not trigger repeated approval. Approval never enables
automatic replay of the adapter's commands.

## Choose a mode

Use `hardknock learning mode observe` or another mode from the table. Modes
apply across one private home and govern the correction workflow. Existing
explicit experiments, independent mandatory controls, advanced fixture
workflows and the underlying Bridge audit trail keep their own controls.

| Mode | Bridge checks | Episodes | Private correction candidates | Automatic supported correction advice |
| --- | --- | --- | --- | --- |
| `off` | Skipped | No | No | No |
| `observe` | Approved checks | Observations only | No | No |
| `suggest` | Approved checks | Yes | Yes | No |
| `verified` | Approved checks | Yes | Yes | Yes, subject to scope and freshness |

The default is `verified` for compatibility. Without a configured evaluator
an adapter's report alone cannot establish a passing check. Off preserves
prior records. Use `disconnect` to remove the managed integration. Session
caches refresh on a new session or context request.

## Review only useful corrections

```sh
hardknock status
hardknock learning inbox
hardknock lessons explain "$id"
hardknock experiment plan --lesson "$id"
# Review the snapshot, both scripts, checks, capabilities and limits.
hardknock experiment run --lesson "$id" --approve "$digest"
```

The trial plan uses stable operation data and excludes random trial IDs.
A mismatched digest, changed checkout, changed lesson revision, changed
verification configuration or changed controlled environment prevents
approved execution. Git worktrees share the host network and credentials.
Only run trusted operations. The existing advanced `experiment run --lesson`
without a digest remains an explicit direct execution request. Neither
workflow grants external effect authority.

The inbox groups candidates by exact scope, detector and alternative
actions. It recognizes distinct checks and environment facts. Repeating an
identical failure alone creates no review item. Repeating a candidate with
the same evidence leaves one item. History, rejected outcomes and
contradictions remain inspectable with `lessons history` and
`episodes explain`.

| Intent | Command |
| --- | --- |
| Hide the evidence already reviewed | `hardknock learning dismiss "$id"` |
| Defer a pattern | `hardknock learning snooze "$id" --days 7` |
| Hide a pattern even if new evidence arrives | `hardknock learning suppress "$id"` |
| Remove an inbox filter | `hardknock learning restore "$id"` |
| Retire a lesson | `hardknock lessons retire "$id" --reason 'obsolete'` |
| Test against today's checkout | `hardknock lessons test "$id" --check 'cargo test'` |

Dismissal, suppression and snoozing affect the review queue only. A new
check or environment can reopen a dismissal. Retirement and quarantine
govern a lesson's eligibility for delivery. Use `--json status` to inspect
recorded session, event, episode, pattern and lesson counts separately.
Delivered applications, observed use and passing checks after observed use
measure different events. None measures how many failures were prevented.

## Diagnose and disconnect

`hardknock connections` reads managed receipts, hook state, executable paths
and the presence of a recovery directory. It creates no ledger, resumes no
transaction and launches no agent. A missing executable requires installing
the host or correcting PATH. Use `hardknock doctor --strict` for the full
report. A warning can leave setup installed with exit code 1. Missing
prerequisites can yield exit code 2. Check the receipt before retrying.
Use `hardknock repair` to recover interrupted setup. Repeat installation
preserves unrelated hooks and avoids duplicate managed entries.
`hardknock disconnect --dry-run` previews removal of all managed adapters
and the service. `hardknock disconnect` applies it and keeps the ledger.

The developer remains responsible for host installation and compatibility,
granting setup and verification consent, reviewing trials, deciding whether
to apply advice, revalidating changed projects and separately authorizing
external effects. Live Claude and Codex transfer remains unqualified.

## Fixture measurements

One local run of `cargo test --all-features --test onboarding --test native_learning -- --nocapture --test-threads=1`
measured 726 ms for init and on-demand connection to a simulated Claude
executable (two commands, no evaluator approval). In a separate approved
ten-action fixture the first checked episode appeared 424 ms after session
start and the lesson had replay support at 1,916 ms, including a Bridge
restart and automated review. There were two explicit approvals across
the full path, one for verification and one for replay. This session
produced one review item, zero unexpected or duplicate items and one
delivery on a fresh consumer. These are single fixture timings without
human deliberation, installation or model latency.

Use `status` to inspect connection, verifier, most recent session here,
and home-wide counts. Checked Bridge failures exclude replay trials.
Retrieval and delivery counts reflect recorded Bridge decisions, without
proof that a model read them. Repeated correction advice in an unchanged
session is suppressed. Policy decisions remain in force. Inspect
`episodes list`, `lessons list` and `lessons explain ID` before inferring
anything from a subsequent pass. It cannot establish a prevented failure.

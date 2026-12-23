# Seven offline examples

Start with the [source build](../README.md#try-it). From that trusted
checkout, with Git, Make, Python 3.10+ and standard POSIX tools available,
run the following commands. The scripts look for the installed CLI on PATH.
To select a specific build, export `HARDKNOCK_BIN` with its absolute path.

```sh
hardknock demo
python3 scripts/showcase.py
python3 scripts/test_preview.py
```

The [showcase](../scripts/showcase.py) stops on a mismatch. It runs real
CLI commands, checks, experiments and Git operations. Consumers are scripts.
There are no model calls. Git repositories, private data homes and mock
state are disposable. The harness approves only fixed fixture plans and a
single mock update. Review the checkout before running it. Do not reuse
automatic approvals in a real project.

| Example | What to look for |
| --- | --- |
| Generated client | Regeneration erases a direct edit. The template edit survives and both alternatives replay from one snapshot. |
| Build target | The [sample counter](../fixtures/qualification/linecount/Makefile) must count distinct rows. Plain `make` copies duplicates. `make build` passes `cmp expected product`. |
| Fresh session | A fresh CLI call retrieves the verified correction from the same ledger. A scripted reader with an empty home applies it in a clean copy and the independent check passes. |
| Unrelated action | Keep the same task but propose `make lint`. The lookup returns no guidance. |
| Separate private homes | Export the reviewed lesson, commit the portable document in a clone and approve its import there. The recipient gets only a team advisory. A fresh reader follows it and passes. |
| Retirement | In a copy of the ledger, retest after the default target starts producing the correct result and the alternative becomes obsolete. The result is contradicted. Explicitly retire it and confirm silence. |
| Unknown outcome | A local mock loses its response after applying an update. A missing reply leaves the outcome unknown. Reconcile by effect ID to recover the receipt. The mutation count stays at one. |

The [development fixture helpers](../scripts/qualification/bench.py) allow
only fixed reader actions. The showcase uses the development partition.
Its output adds no evaluation samples. For manual steps see the
[Make walkthrough](learning-quickstart.md), [team workflow](team-learning.md)
and [commit semantics](commit-semantics.md).

## Check the installation

The [preview test](../scripts/test_preview.py) creates two empty user homes.
It uses inert host executables, previews workstation connection without
applying it and exercises on-demand setup, status, same-version upgrade
with a recovery point and disconnect. It checks the connection state,
ledger retention and a clean project, then prints timings in milliseconds,
exit codes and any degraded checks. It never starts a user service.

## Source build diagnostics

In this fixture strict health returns 1 after files have been installed.
The test accepts only enumerated diagnostics for the absent optional config,
source build, inactive Bridge and unqualified host. Unexpected checks fail
the test. In a real installation inspect `hardknock doctor --strict` and
[operations](operations.md) before proceeding. A configured runner or
installed hook alone says nothing about live model behavior.

A separate negative control covers Cargo installation under `bin/`.
Hardknock requires the managed manifest in that layout. Cargo installs only
the binaries, so strict health returns **2** even if setup wrote files.
Use `python3 scripts/test_preview.py --expect-missing-manifest` only to
test that failure in a disposable Cargo install. The test requires the
managed check to block readiness. Never fabricate a manifest or treat that
result as a verified release. If you already used Cargo install, disconnect
before running `cargo uninstall hardknock` with the matching Cargo root.

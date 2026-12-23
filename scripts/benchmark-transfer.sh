#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Rebuild from this checkout so an unrelated caller repository cannot
# silently supply the benchmark's build provenance.
set -eu
cd "$(dirname "$0")/.."
HARDKNOCK_BUILD_COMMIT=$(git rev-parse --verify HEAD)
HARDKNOCK_BUILD_SOURCE_SHA256=$(python3 - <<'PY'
import hashlib
from pathlib import Path

files = [Path(p) for p in ("Cargo.lock", "Cargo.toml", "scripts/benchmark-transfer.sh")]
for root in ("src", "migrations", "fixtures/transfer", "fixtures/action-aware"):
    files.extend(p for p in Path(root).rglob("*") if p.is_file())
digest = hashlib.sha256()
for path in sorted(files):
    digest.update(str(path).encode() + b"\0" + hashlib.sha256(path.read_bytes()).digest())
print(digest.hexdigest())
PY
)
export HARDKNOCK_BUILD_COMMIT HARDKNOCK_BUILD_SOURCE_SHA256
exec cargo run --locked --offline --bin hardknock -- benchmark transfer "$@"

#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target"
if [ "${1:-}" != verify ]; then
    cargo build --offline --locked --bin hardknock --all-features
fi
exec python3 scripts/qualification/run.py "$@"

#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Only a fixed test is run. No workspace, action or policy is accepted as input.
set -eu
cd "$(dirname "$0")/.."
output=$(cargo test --locked --offline --all-features --test discretion longitudinal_discretion -- --ignored --exact --nocapture)
printf '%s\n' "$output" | python3 -c '
import json
import sys

reports = [json.loads(line.removeprefix("M16_REPORT ")) for line in sys.stdin
           if line.startswith("M16_REPORT ")]
if len(reports) != 1:
    sys.exit("Expected exactly one M16 report")
print(json.dumps(reports[0], indent=2, sort_keys=True))
'

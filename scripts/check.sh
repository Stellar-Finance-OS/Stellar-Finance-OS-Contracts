#!/usr/bin/env bash
# The "done" gate from AGENTS.md rule 6: merge guard, fmt, clippy (deny
# warnings), tests.
set -euo pipefail
cd "$(dirname "$0")/.."

./scripts/check-conflict-markers.sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test

#!/usr/bin/env bash
# Fast dev-profile run (dependencies are already cached/optimised on this machine).
# Use `cargo run --release` or `./scripts/run.sh --release` for a release build.
set -euo pipefail
cd "$(dirname "$0")/.."
exec cargo run "$@"

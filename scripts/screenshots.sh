#!/usr/bin/env bash
# Regenerate docs/shots/*.png using the debug-only built-in screenshot harness.
set -euo pipefail
cd "$(dirname "$0")/.."
rm -rf docs/shots
VELEHO_AUTOSHOT=1 cargo run

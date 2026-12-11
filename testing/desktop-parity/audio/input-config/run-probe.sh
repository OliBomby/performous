#!/usr/bin/env bash
set -euo pipefail
repo=$(git rev-parse --show-toplevel)
if [[ -f /tmp/performous-rust/verify-env ]]; then source /tmp/performous-rust/verify-env; fi
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
rustc --edition=2024 "$repo/testing/desktop-parity/audio/input-config/probe.rs" -o "$tmp/probe"
"$tmp/probe"

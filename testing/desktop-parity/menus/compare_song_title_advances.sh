#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
source /tmp/performous-rust/verify-env
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/performous-port-target}"

# The first command compares the pinned original Pango placement against its
# checked-in capture. The Rust test exercises the production title advance
# quantizer with the same Droid Sans Mono font and source-derived 3x scale.
python3 "$repo_root/testing/desktop-parity/menus/probe_song_title_font.py"
(cd "$repo_root/rust" && cargo test --offline --locked --release --bin performous singing_title_advances_round_at_configured_offscreen_scale)

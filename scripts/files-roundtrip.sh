#!/usr/bin/env bash
# The gate for attachments (milestone B). A real server on a real socket: a PNG and a PDF go up over the upload route,
# the socket carries a SendFile for each, the File frame carries the same sha256, both downloads return the exact bytes,
# and the two refusals (25 MB + 1 byte, and text/html) are asserted as failures. Exits non-zero if any of that fails.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
cargo test -p koko-server --test files -- --nocapture

#!/usr/bin/env bash
# Run this before every push. CI is the second opinion, never the first: a non-exhaustive match in a crate you were not
# editing (a new protocol variant, say) compiles in the crate you were editing and breaks the workspace, and a branch
# that has already been called done should never be the thing that discovers it.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
echo "== cargo build --workspace"
cargo build --workspace
echo "== cargo check --workspace --all-targets"
cargo check --workspace --all-targets
echo "pre-push ok"

#!/bin/bash
# Build and run the C smoke test against the words-core static library.
# Run `cargo build` in the workspace (rust/) first so libwords_core.a exists.
# All paths are relative to this script, so it works from any CWD.
set -eu

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
RUST_DIR="$(cd "$SCRIPT_DIR/../../.." && pwd)"   # the rust/ workspace
REPO_ROOT="$(cd "$RUST_DIR/.." && pwd)"
INCLUDE="$RUST_DIR/words-core/include"
LIBDIR="$RUST_DIR/target/debug"

if [ ! -f "$LIBDIR/libwords_core.a" ]; then
    echo "build.sh: $LIBDIR/libwords_core.a not found; run 'cargo build' in $RUST_DIR first" >&2
    exit 1
fi

# Link the static archive by path (so the static lib is used, not the .so).
cc "$SCRIPT_DIR/smoke.c" -I "$INCLUDE" \
    "$LIBDIR/libwords_core.a" -lpthread -ldl -lm \
    -o "$SCRIPT_DIR/smoke"

# Pass the repo root as the datadir so the data files are found.
"$SCRIPT_DIR/smoke" "$REPO_ROOT" "${1:-multa}"

#!/bin/env bash

# Format the Rust port (rustfmt). The Ada sources are upstream-maintained and are
# not reformatted here. Runs in the container (repo mounted at /whitakers-words) or
# on the host from the repo root.

if [ -d /whitakers-words/rust ]; then
  cd /whitakers-words/rust
elif [ -d rust ]; then
  cd rust
else
  echo "format.sh: no rust/ directory found" >&2
  exit 1
fi

cargo fmt --all

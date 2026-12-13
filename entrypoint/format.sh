#!/bin/env bash

# Format the Rust port (rustfmt), then the tracked Markdown (mdformat; settings in
# .mdformat.toml). The Ada sources are upstream-maintained and are not reformatted
# here. Runs in the container (repo mounted at /whitakers-words) or on the host from
# the repo root.
#
# Every step runs, so one pass reports all the red, and the script fails if any did.

if [ -d /whitakers-words/rust ]; then
  cd /whitakers-words
elif [ ! -d rust ]; then
  echo "format.sh: run it from the repository root" >&2
  exit 1
fi

status=0
(cd rust && cargo fmt --all) || status=1
bash entrypoint/format-markdown.sh || status=1
exit $status

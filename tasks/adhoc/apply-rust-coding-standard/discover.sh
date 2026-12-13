#!/bin/bash
# Discover the standard's review-only gaps in rust/ (no lint covers them).
# Run from the repo root; writes snapshots to data/ next to this script.
cd "$(dirname "$0")/../../.." || exit 1
data=tasks/adhoc/apply-rust-coding-standard/data
mkdir -p "$data"
src=(rust/words-core/src rust/words-core/tests rust/words/src)
# let bindings with no type: `let x =`, `let mut x =`, `let (a, b) =`.
rg -n --no-heading '^\s*let (mut )?([a-z_][a-z0-9_]*|\([^)]*\)) =' "${src[@]}" > "$data/unannotated-lets.txt"
# turbofish collect/parse where a binding could carry the type.
rg -n --no-heading 'let [^:]*= .*::<' "${src[@]}" > "$data/turbofish-lets.txt"
# unsafe blocks and their preceding line (for SAFETY comments).
rg -n --no-heading -B1 'unsafe \{' "${src[@]}" > "$data/unsafe-blocks.txt"
# get_ prefixes, for_each, + string concatenation, glob imports, bare bool literals as args.
rg -n --no-heading 'fn get_|\.for_each\(|use [a-z_:]*::\*;' "${src[@]}" > "$data/naming-and-imports.txt"
rg -n --no-heading '\((true|false)\)|, (true|false)[,)]' "${src[@]}" > "$data/bool-args.txt"
rg -n --no-heading '&Vec<|&String\b|&Box<|&Option<' "${src[@]}" > "$data/borrowed-forms.txt"
rg -n --no-heading '\.clone\(\)' "${src[@]}" > "$data/clones.txt"
for f in "$data"/*.txt; do printf '%6d %s\n' "$(wc -l < "$f")" "$f"; done

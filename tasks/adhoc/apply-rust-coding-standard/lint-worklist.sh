#!/bin/bash
# List, per lint, how many sites the Rust coding standard's lint-checkable
# rules flag in rust/. Run in the container from the repo root:
#   make shell-exec CMD="bash tasks/adhoc/apply-rust-coding-standard/lint-worklist.sh"
# Writes the full clippy output to rust/target/standard-lints.txt.
cd "$(dirname "$0")/../../../rust" || exit 1
rustc --version
rustfmt --version
cargo clippy --all-targets --message-format=short -- \
    -W missing_docs -W unsafe_op_in_unsafe_fn -W rust_2018_idioms \
    -W clippy::must_use_candidate -W clippy::missing_panics_doc \
    -W clippy::missing_errors_doc -W clippy::items_after_statements \
    -W clippy::undocumented_unsafe_blocks -W clippy::unwrap_used \
    -W clippy::shadow_unrelated -W clippy::needless_pass_by_value \
    -W clippy::let_and_return -W clippy::fn_params_excessive_bools \
    > target/standard-lints.txt 2>&1
grep -o 'warning: .*\[\?' target/standard-lints.txt | grep -o '#\[warn([a-z_:]*)\]\|`-W [a-z_:-]*`' | sort | uniq -c
grep -E '^[a-z].*: warning' target/standard-lints.txt | sed -E 's/^[^ ]+ warning: //' | sort | uniq -c | sort -rn | head -40

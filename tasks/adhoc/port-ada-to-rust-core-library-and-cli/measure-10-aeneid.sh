#!/bin/bash
# Measure the Rust CLI against the fixtures: the number of differing lines
# ('-'/'+' lines of a unified diff) for 10_aeneid, and PASS/FAIL for the
# others. Run in the container from the repo root:
#   make shell-exec CMD="bash tasks/adhoc/port-ada-to-rust-core-library-and-cli/measure-10-aeneid.sh"
# Leaves the trimmed Rust output and the diff in rust/target/oracle/.
cd "$(dirname "$0")/../../.." || exit 1
out=rust/target/oracle
mkdir -p "$out"
(cd rust && cargo build -q --release -p words) || exit 1
rust/target/release/words < test/10_aeneid/input.txt \
    | sed -f test/ignore-top-and-tail > "$out/rust10.txt"
diff -Z -u --strip-trailing-cr "$out/rust10.txt" test/10_aeneid/expected.txt > "$out/diff10.txt"
echo "10_aeneid differing lines: $(grep -c '^[-+][^-+]\|^[-+]$' "$out/diff10.txt")"
status=0
for fixture in 05_multusque 20_ius 30_qualdupes 40_english; do
    if rust/target/release/words < "test/$fixture/input.txt" | sed -f test/ignore-top-and-tail \
        | diff -Z -q --strip-trailing-cr - "test/$fixture/expected.txt" > /dev/null; then
        echo "$fixture PASS"
    else
        echo "$fixture FAIL"
        status=1
    fi
done
exit "$status"

#!/bin/bash
# Write rust/words-core/tests/sweep/<word>.txt from the Ada (bin/words must be
# built: make ada-build), with the CR the Ada leaves on meaning lines removed,
# and report whether the Rust CLI prints the same. Run in the container:
#   make shell-exec CMD="bash tasks/adhoc/port-latin-output-trimming/capture-sweep-cases.sh"
cd "$(dirname "$0")/../../.." || exit 1
(cd rust && cargo build -q --release -p words) || exit 1
status=0
for word in gentis manis aequatis venis lustrat; do
    case_file="rust/words-core/tests/sweep/$word.txt"
    bin/words "$word" | tr -d '\r' > "$case_file"
    if rust/target/release/words "$word" | cmp -s - "$case_file"; then
        echo "$word same"
    else
        echo "$word DIFF"
        status=1
    fi
done
exit "$status"

set -e
cd /whitakers-words/
# No args -> interactive shell. Args (a `-c '...'` payload from `make shell-exec`
# or the delegating targets) -> run them after setup, in a fresh bash not under -e.
exec bash "$@"

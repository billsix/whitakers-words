# Remove `-it` from the batch `make` targets that run a container

**Created:** 2026-11-13 (William Emerison Six <billsix@gmail.com>). **Done:** 2026-12-13.

The maintainer asked, across all their projects, that batch `make` targets stop passing `-it`
(interactive + TTY) to `podman run`: without a terminal (CI, cron, an agent, `< /dev/null`) the
flag makes the run fail or warn ("the input device is not a TTY"), and the pty merges stderr into
stdout.

A scan of the tracked Makefile found one batch target with the flag, `format`; `-it` was removed
from it. `shell` kept `-it` because it is interactive. The maintainer also decided (2026-11-13)
that long-running GUI and server targets keep `-it`: without `-t`, Ctrl-C reaches only the
container's PID 1, which ignores SIGINT unless it installs a handler. This project has no such
targets.

Verified 2026-12-13: after the change, only `shell` carries `-it`, and `make format < /dev/null | cat`
exited 0 with no TTY warning and changed no files. No README or `CLAUDE.md` text quoted the recipe.

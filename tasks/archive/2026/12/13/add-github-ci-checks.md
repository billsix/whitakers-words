# Add GitHub Actions checks for the Rust port, as thin wrappers over the Makefile

**Status:** done, 2026-12-13 (William Emerison Six <billsix@gmail.com> asked for it and
left the calls to discretion; every decision is logged below)

`.github/workflows/checks.yml` was added, modelled on
github.com/billsix/geometricalgebra and
github.com/billsix/Programming3DComputerGraphics. Each job checks out the repository and
runs `make` targets, which build the image (docker on the `ubuntu-latest` runner,
through `CONTAINER_CMD`) and run the gate inside it. Until this, CI built only the Ada;
the Rust port, its doctests and the C ABI were not checked on push.

## What was done

- **`checks.yml`**, on every push and pull request, three jobs:
  - `format`: `make check-format` (rustfmt and mdformat, then `git diff --exit-code`);
  - `rust`: `make check` (fmt `--check`, clippy `-D warnings` with the workspace lints,
    `cargo test` with the 44 doctests), then `make c-smoke` (the C ABI linked from C);
  - `test`: `make test` (the Ada build and its five fixtures, then the Rust tests).
- **`Makefile`**: the contract's `check-format: format` + `git diff --exit-code`, and
  `ci-local`, which runs the vendored `tools/ci_local.py` (`CACHED=1` keeps the layer
  cache).
- **`tools/ci_local.py`**, vendored byte-identical (mode 755) from
  github.com/billsix/runClaudeInContainer `tasks/reference/ci_local.py`, which
  Programming3DComputerGraphics's copy also matches.
- **`CLAUDE.md`**: the CI paragraph now names the three workflows and `make ci-local`.

## Decisions

(Under the maintainer's "use your discretion", 2026-12-13.)

- **Checks only, no release workflow.** The models' release jobs publish a book or a
  package; this project publishes neither.
- **`actions/checkout@v5`**, as the models pin it.
- **Upstream's `ci.yml` and `build-platforms.yml` (github.com/mk270/whitakers-words) are
  untouched.** They build the Ada natively on Linux, macOS and Windows, which
  `checks.yml` does not replace.
- **`ci-local` does not skip upstream's jobs.** `ci_local.py` runs their
  `make -f ada.mk` steps on the host, and the sandbox has gnat and gprbuild, so they are
  verified too. A host without gnat would see those two jobs fail; `CLAUDE.md` says so.
- **`format` is its own job**, not a step of `rust`, so a formatting slip shows apart
  from a test failure, as in the models.

## Verification

`make ci-local` on 2026-12-13, every image built without the layer cache:

```
PASS     build-platforms.yml:build-linux   (apt, checksum and package steps not make commands)
NOT RUN  build-platforms.yml:build-windows (runs on windows-latest)
PASS     checks.yml:format
PASS     checks.yml:rust
PASS     checks.yml:test
PASS     ci.yml:build                      (apt steps not make commands)
```

Not verified here: upstream's macOS and Windows jobs, and the docker path on the GitHub
runner (`ci-local` ran podman). The first push of this branch to github.com is that
check.

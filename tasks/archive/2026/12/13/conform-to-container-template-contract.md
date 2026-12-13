# Conform the Dockerfile, Makefile and entrypoint to the container-template contract

**Status:** done, 2026-12-13 (William Emerison Six <billsix@gmail.com> asked for it and
left the calls to discretion; every decision is logged below)

The repository's `Dockerfile`, `Makefile`, `entrypoint/` and ignore files were compared
against the maintainer's container-per-project template contract
(github.com/billsix/dotfiles `.ai-coding-conventions.personal.template.md`, with
github.com/billsix/geometricalgebra and github.com/billsix/Programming3DComputerGraphics
as the conformant examples). Eight differences were accidental and were fixed; six are
deliberate and are recorded below. The two CI-facing targets the contract also names
(`check-format`, `ci-local`) were done in
`tasks/archive/2026/12/13/add-github-ci-checks.md`.

## Fixed

1. **Fedora 44 → 45** (`FROM registry.fedoraproject.org/fedora:45`; `CLAUDE.md` and the
   Dockerfile comment too). The new image has rustc 1.100, GNAT 16.2 and gprbuild 26, so
   the workspace `rust-version` moved from 1.99 to 1.100. That keeps the MSRV rule from
   `tasks/archive/2026/12/13/apply-rust-coding-standard.md`: the toolchain in the image,
   the only one the code is tested on.
2. **`01-install-base.sh` is bind-mounted** into the `RUN` that executes it instead of
   being `COPY`'d (one mount, no relabel option).
3. **`shell-exec`** has no prerequisites. It tests that the image exists
   (`REQUIRE_IMAGE`), guards an empty invocation in make (so `CMD` may hold `|` and
   `"`), and takes `SCRIPT=<repo-relative path>` as well as `CMD=` through
   `SHELL_EXEC_ARGS`.
4. **`TMUX_MOUNT` and `GITCONFIG_MOUNT`** in `FILES_TO_MOUNT`, with the `readlink -f`
   idiom.
5. **`help`** pads target names to 30 columns.
6. **Markdown is formatted by mdformat at 88 columns.**
   - `entrypoint/install-mdformat.sh`, `mdformat-requirements.txt`, `format-markdown.sh`
     and `.mdformat.toml` were copied from geometricalgebra.
   - A bind-mounted `RUN` installs mdformat into `/opt/mdformat`.
   - `format.sh` ends with the Markdown step.
   - `.mdformat.toml` excludes the upstream `README.md`.
   - The first `make format` rewrapped `CLAUDE.md` and every task and reference doc (26
     files).
   - mdformat joins consecutive lines into one paragraph, so it had merged the
     `**Status:**` / `**Priority:**` / … header lines of the four open task docs. Those
     headers now have one field per paragraph, as geometricalgebra's task docs do.
7. **`format.sh` accumulates its exit status** across the rustfmt and mdformat steps. It
   now runs from the repository root, inside the container or on the host.
8. **`.dockerignore`**, an allowlist of the four files the build reads. The context
   otherwise holds `rust/target/`, which grows to gigabytes, plus the Ada build output.

## Deliberate, kept

- **No `ENTRYPOINT`**: every target passes `--entrypoint /bin/bash` (a contract
  variant).
- **No build at image time.** The image holds the toolchains. The project's own source
  is built from the bind mount at run time (the contract's "live source"). The workspace
  has no third-party crates to fetch. No image `RUN` gates on tests, so the "build
  everything at image creation" rule does not apply: it exists to keep compile time out
  of test gates.
- **No feature flags or `MINIMAL_IMAGE`:** nothing in the image is optional. That leaves
  one install script and no `ARG`s, which the contract counts as conformance.
- **`shell: image`** stays. The contract sets no prerequisite rule for `shell`.
- **No Emacs config and no format-on-exit hook:** both are optional tiers.
- **The `in_container` helper** shared by the delegating targets is project structure,
  not a contract item.

## Notes for the contract owner

- **The canonical mdformat files and `ci_local.py` were not in the mounted
  runClaudeInContainer checkout.** That checkout's newest commit is 2026-12-02. The
  mdformat files came from geometricalgebra, after `cmp` showed they match
  Programming3DComputerGraphics.
- **geometricalgebra's `tools/ci_local.py` has drifted from the canonical.** Its ruff
  gate reformatted three wrapped calls, so it differs from Programming3DComputerGraphics
  and from runClaudeInContainer `tasks/reference/ci_local.py`, which match each other.
- **`REQUIRE_IMAGE` uses `$(CONTAINER_CMD) image exists`,** which is podman-only; Docker
  has no `image exists` subcommand. Under docker, `shell-exec` would report the image
  missing. No CI job here uses `shell-exec`.

## Verification

- `make image` built the Fedora 45 image (nested podman, about 25 minutes, mostly
  package downloads).
- On it, these all passed:
  - `make check`: fmt, clippy `-D warnings`, 3 unit tests, 44 doctests, the integration
    tests;
  - `make c-smoke`;
  - `make test`: the five Ada fixtures, then the Rust tests;
  - `make format`: a second run changed nothing.

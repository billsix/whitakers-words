# Conform the Dockerfile, Makefile and entrypoint to the container-template contract

**Status:** in progress
**Priority:** 3 **Difficulty:** 3
**Created:** 2026-12-13 (William Emerison Six <billsix@gmail.com>)
**Next:** `tasks/add-github-ci-checks.md` (its `check-format` and `ci-local` targets are
defined there, on top of this task's Makefile)

## BLUF

Compare this repository's `Dockerfile`, `Makefile`, `entrypoint/` and ignore files against the
maintainer's container-per-project template contract, list every difference, and fix the
accidental ones (deliberate variations are kept and recorded). Done means every item below is
fixed or recorded as deliberate, and `make image`, `make check`, `make c-smoke`, `make test`
and `make format` pass on the conformed files.

## Context (read first)

- The contract: github.com/billsix/dotfiles `.ai-coding-conventions.personal.template.md`
  ("Makefile contract", "Dockerfile contract", "Host-agnostic setup", "entrypoint contract",
  "Quick conformance check"). Its rationale and the `shell-exec` worked example:
  github.com/billsix/runClaudeInContainer `tasks/reference/shell-exec-and-container-template.md`.
  Conformant examples: github.com/billsix/geometricalgebra and
  github.com/billsix/Programming3DComputerGraphics.
- This project's files: `Dockerfile` (28 lines), `Makefile` (115 lines, with an `in_container`
  helper the delegating targets share), `entrypoint/{01-install-base.sh,format.sh,shell.sh}`,
  `entrypoint/dotfiles/.extrabashrc`, `.gitignore`.
- `.github/workflows/{ci.yml,build-platforms.yml}` and `README.md` are upstream's
  (github.com/mk270/whitakers-words); they are not this task's to change.

## Differences found (2026-12-13)

Accidental (to fix):

1. **Base image is Fedora 44**; the contract's invariant is `fedora:45`. `CLAUDE.md` and the
   Dockerfile comment say 44 too.
2. **`01-install-base.sh` is `COPY`'d** into the image; build-only scripts are bind-mounted
   into the `RUN` that runs them (one `--mount=type=bind` per script, no relabel option).
3. **`shell-exec` depends on `image`** and has no `SCRIPT=` form. The contract: no
   prerequisites, a `$(REQUIRE_IMAGE)` test that the image exists, the empty-invocation guard
   tested by make (`$(if $(strip $(SCRIPT)$(CMD)),,$(error …))`), and
   `SHELL_EXEC_ARGS = -c 'cd $(REPO_MOUNT) && $(if $(CMD),$(CMD),exec bash $(SCRIPT))'`.
4. **No conditional host-config mounts** (`TMUX_MOUNT`, `GITCONFIG_MOUNT`) in
   `FILES_TO_MOUNT`.
5. **`help` pads target names to 16 columns**; the contract's one-liner uses 30.
6. **Markdown is not formatted.** The contract has every project run mdformat at 88 columns:
   `entrypoint/install-mdformat.sh`, `mdformat-requirements.txt`, `format-markdown.sh` and the
   root `.mdformat.toml` copied byte-identical from github.com/billsix/runClaudeInContainer,
   installed by one bind-mounted `RUN`, and `format.sh` ending with
   `bash entrypoint/format-markdown.sh || status=1`. Upstream-authored Markdown goes in the
   toml's `exclude`.
7. **`format.sh` would mask a failed step** once it runs two tools; it needs the
   `status=0; … || status=1; exit $status` shape.
8. **No `.dockerignore`**, although the build context holds large untracked trees
   (`rust/target/` reaches gigabytes; `obj/`, `lib/`, `bin/`, the `*.GEN` cache).

Deliberate, kept:

- **No `ENTRYPOINT`;** every target passes `--entrypoint /bin/bash` (a contract variant).
- **No build at image time.** The image carries the toolchains only. The project's own source
  is built from the bind mount at run time (the "live source" half of the contract), the Rust
  workspace has no third-party crates to fetch, and no image `RUN` gates on tests, so the
  "build everything at image creation" rule (which protects test gates from compile time) does
  not apply.
- **No feature flags or `MINIMAL_IMAGE`:** nothing in the image is optional, so there is one
  install script and no `ARG`s (conformance, per the contract).
- **`shell: image`** stays: the contract states no prerequisite rule for `shell`, and the
  interactive shell rebuilding first is what `make shell` has always done here.
- **No Emacs config, no format-on-exit hook:** both are optional tiers.
- **The `in_container` helper** for the delegating targets is project-local structure, not a
  contract item.

Belongs to `tasks/add-github-ci-checks.md`, not here: `check-format` and `ci-local` (the
contract's CI-facing targets).

## Plan

1. Dockerfile: `fedora:45`; bind-mount `01-install-base.sh`; one bind-mounted `RUN` for
   mdformat.
2. Makefile: `shell-exec` per the contract, `REQUIRE_IMAGE`, `TMUX_MOUNT`/`GITCONFIG_MOUNT`,
   `help` width 30, mount `format-markdown.sh`.
3. Copy the four mdformat files byte-identical; `format.sh` accumulates status and runs it.
4. `.dockerignore` as an allowlist of the files the build reads.
5. Rebuild the image, run every gate, run `make format` (it will reflow this repository's own
   Markdown once), update `CLAUDE.md`.

## Decisions

(Under the maintainer's "use your discretion", 2026-12-13.)

- The upstream `.github/workflows/*` stay untouched; this project's own CI goes in a new file
  (next task).
- `README.md` is upstream-authored (github.com/mk270/whitakers-words), so it goes in
  `.mdformat.toml`'s `exclude`; `CLAUDE.md` and `tasks/**` are this fork's and are formatted.
